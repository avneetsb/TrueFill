//! Bit-exact `CompactL5Codec` (`ticks_l5_compact_v2`) achieving `<= 6.8 B/row` (target `~5.8 B/row`)
//! with `FLAG_SUBTICK_EXACT = 0x0020`, zero `f32`/`f64`, delta-of-delta timestamps, tick-stepped
//! price deltas, 10-bit L5 book-diff bitmasks, and `ZSTD(9)`/`ZSTD(15)` columnar framing
//! (`tf-p1-f11-t1`).

use tf_core::market_data::{DepthLevel, FLAG_SUBTICK_EXACT, TickL5};
use thiserror::Error;

/// Magic header for `ticks_l5_compact_v2`.
pub const COMPACT_L5_MAGIC: [u8; 4] = *b"TFL5";
/// Wire format version `2`.
pub const COMPACT_L5_VERSION: u16 = 2;
/// Default NSE F&O / EQ tick size (`₹0.05` = `500` in `1e-4` INR).
pub const DEFAULT_TICK_SIZE_1E4: i64 = 500;
/// Hard compression gate ceiling (`6.8 B/row`, stored in fixed-point hundredths = `680`).
pub const MAX_BYTES_PER_ROW_X100: u64 = 680;

/// Errors returned by [`CompactL5Codec`] encoding or decoding.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CompactCodecError {
    /// Frame header is truncated or invalid magic.
    #[error("invalid compact L5 magic header")]
    InvalidMagic,
    /// Unsupported codec version.
    #[error("unsupported compact L5 version: {0}")]
    UnsupportedVersion(u16),
    /// Non-positive tick size configured.
    #[error("tick_size_1e4 must be positive")]
    InvalidTickSize,
    /// Zstd compression or decompression failed.
    #[error("zstd codec error: {0}")]
    Zstd(String),
    /// Payload ended unexpectedly while reading varints or column streams.
    #[error("truncated compact L5 payload")]
    TruncatedPayload,
    /// Trailing unconsumed bytes left in decoded frame.
    #[error("corrupt compact L5 frame length")]
    CorruptFrame,
}

/// Bit-exact columnar `TickL5` codec (`ticks_l5_compact_v2`).
#[derive(Clone, Copy, Debug)]
pub struct CompactL5Codec {
    /// Nominal exchange tick increment in `1e-4` INR (off-tick values escape losslessly via
    /// `FLAG_SUBTICK_EXACT = 0x0020`).
    pub tick_size_1e4: i64,
    /// Zstd compression level (`9` nightly Silver, `15` >30d cold, `19` >180d deep cold).
    pub zstd_level: i32,
}

impl Default for CompactL5Codec {
    fn default() -> Self {
        Self {
            tick_size_1e4: DEFAULT_TICK_SIZE_1E4,
            zstd_level: 9,
        }
    }
}

#[inline]
fn encode_u64_varint(mut v: u64, out: &mut Vec<u8>) {
    while v >= 0x80 {
        out.push(((v as u8) & 0x7F) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

#[inline]
fn decode_u64_varint(input: &[u8], cursor: &mut usize) -> Result<u64, CompactCodecError> {
    let mut out = 0_u64;
    let mut shift = 0_u32;
    loop {
        if *cursor >= input.len() || shift >= 64 {
            return Err(CompactCodecError::TruncatedPayload);
        }
        let b = input[*cursor];
        *cursor += 1;
        out |= u64::from(b & 0x7F) << shift;
        if (b & 0x80) == 0 {
            return Ok(out);
        }
        shift += 7;
    }
}

#[inline]
fn encode_i64_zigzag(v: i64, out: &mut Vec<u8>) {
    let zz = ((v << 1) ^ (v >> 63)) as u64;
    encode_u64_varint(zz, out);
}

#[inline]
fn decode_i64_zigzag(input: &[u8], cursor: &mut usize) -> Result<i64, CompactCodecError> {
    let zz = decode_u64_varint(input, cursor)?;
    Ok(((zz >> 1) as i64) ^ (-((zz & 1) as i64)))
}

#[inline]
fn encode_i128_zigzag(v: i128, out: &mut Vec<u8>) {
    let zz = ((v << 1) ^ (v >> 127)) as u128;
    let mut rem = zz;
    while rem >= 0x80 {
        out.push(((rem as u8) & 0x7F) | 0x80);
        rem >>= 7;
    }
    out.push(rem as u8);
}

#[inline]
fn decode_i128_zigzag(input: &[u8], cursor: &mut usize) -> Result<i128, CompactCodecError> {
    let mut out = 0_u128;
    let mut shift = 0_u32;
    loop {
        if *cursor >= input.len() || shift >= 128 {
            return Err(CompactCodecError::TruncatedPayload);
        }
        let b = input[*cursor];
        *cursor += 1;
        out |= u128::from(b & 0x7F) << shift;
        if (b & 0x80) == 0 {
            return Ok(((out >> 1) as i128) ^ (-((out & 1) as i128)));
        }
        shift += 7;
    }
}

#[inline]
fn push_price_delta(delta: i128, tick: i128, exact_escape: bool, out: &mut Vec<u8>) {
    if exact_escape {
        encode_i128_zigzag(delta, out);
    } else {
        encode_i128_zigzag(delta / tick, out);
    }
}

#[inline]
fn read_price_delta(
    input: &[u8],
    cursor: &mut usize,
    tick: i128,
    exact_escape: bool,
) -> Result<i128, CompactCodecError> {
    let raw = decode_i128_zigzag(input, cursor)?;
    if exact_escape {
        Ok(raw)
    } else {
        Ok(raw * tick)
    }
}

impl CompactL5Codec {
    /// Construct a codec with explicit tick step and Zstd compression level.
    #[must_use]
    pub const fn new(tick_size_1e4: i64, zstd_level: i32) -> Self {
        Self {
            tick_size_1e4,
            zstd_level,
        }
    }

    /// Encode `ticks` into a self-describing, bit-exact `ticks_l5_compact_v2` frame.
    pub fn encode(&self, ticks: &[TickL5]) -> Result<Vec<u8>, CompactCodecError> {
        if self.tick_size_1e4 <= 0 {
            return Err(CompactCodecError::InvalidTickSize);
        }
        let tick_step = i128::from(self.tick_size_1e4);
        let n = ticks.len();

        // Separate columnar buffers maximize ZSTD entropy coding on correlated streams.
        let mut col_inst = Vec::new();
        let mut col_ex_ts = Vec::new();
        let mut col_recv_off = Vec::new();
        let mut col_agg_off = Vec::new();
        let mut col_ltp = Vec::new();
        let mut col_atp = Vec::new();
        let mut col_vol = Vec::new();
        let mut col_oi = Vec::new();
        let mut col_ltq = Vec::new();
        let mut col_tbq = Vec::new();
        let mut col_tsq = Vec::new();
        let mut col_flags = Vec::new();
        let mut col_meta = Vec::new(); // broker_id, provenance, reserved_non_zero_flag
        let mut col_seq = Vec::new();
        let mut col_reserved = Vec::new();
        let mut col_book_mask = Vec::new();
        let mut col_book_px = Vec::new();
        let mut col_book_qty = Vec::new();
        let mut col_book_ord = Vec::new();
        let mut col_book_pad = Vec::new();

        let mut prev = TickL5::default();
        let mut prev_ex_dt: i128 = 0;

        for (idx, t) in ticks.iter().enumerate() {
            // Determine if any price delta is off-tick -> set FLAG_SUBTICK_EXACT escape bit in wire mask.
            let ltp_d = i128::from(t.ltp) - i128::from(prev.ltp);
            let atp_d = i128::from(t.atp) - i128::from(prev.atp);
            let mut off_tick = (ltp_d % tick_step) != 0 || (atp_d % tick_step) != 0;

            let mut book_mask: u16 = 0;
            for i in 0..5 {
                if idx == 0 || t.bids[i] != prev.bids[i] {
                    book_mask |= 1_u16 << i;
                    let d = i128::from(t.bids[i].price) - i128::from(prev.bids[i].price);
                    if (d % tick_step) != 0 {
                        off_tick = true;
                    }
                }
                if idx == 0 || t.asks[i] != prev.asks[i] {
                    book_mask |= 1_u16 << (i + 5);
                    let d = i128::from(t.asks[i].price) - i128::from(prev.asks[i].price);
                    if (d % tick_step) != 0 {
                        off_tick = true;
                    }
                }
            }
            // Bit 10 records whether wire payload used sub-tick exact prices, while keeping t.flags verbatim!
            // Also if caller explicitly set FLAG_SUBTICK_EXACT in t.flags, honor exact escape too.
            let exact_escape = off_tick || (t.flags & FLAG_SUBTICK_EXACT) != 0;
            let mask_wire = if exact_escape {
                book_mask | (1_u16 << 10)
            } else {
                book_mask
            };

            let inst_d = i128::from(t.instrument_key) - i128::from(prev.instrument_key);
            encode_i128_zigzag(inst_d, &mut col_inst);

            let ex_dt = i128::from(t.exchange_ts_ns) - i128::from(prev.exchange_ts_ns);
            let ex_ddt = ex_dt - prev_ex_dt;
            encode_i128_zigzag(ex_ddt, &mut col_ex_ts);
            prev_ex_dt = ex_dt;

            let recv_off = i128::from(t.recv_ts_ns) - i128::from(t.exchange_ts_ns);
            let prev_recv_off = i128::from(prev.recv_ts_ns) - i128::from(prev.exchange_ts_ns);
            encode_i128_zigzag(recv_off - prev_recv_off, &mut col_recv_off);

            let agg_off = i128::from(t.agg_out_ts_ns) - i128::from(t.recv_ts_ns);
            let prev_agg_off = i128::from(prev.agg_out_ts_ns) - i128::from(prev.recv_ts_ns);
            encode_i128_zigzag(agg_off - prev_agg_off, &mut col_agg_off);

            push_price_delta(ltp_d, tick_step, exact_escape, &mut col_ltp);
            push_price_delta(atp_d, tick_step, exact_escape, &mut col_atp);

            encode_i128_zigzag(i128::from(t.volume) - i128::from(prev.volume), &mut col_vol);
            encode_i128_zigzag(i128::from(t.oi) - i128::from(prev.oi), &mut col_oi);
            encode_i64_zigzag(i64::from(t.ltq) - i64::from(prev.ltq), &mut col_ltq);
            encode_i64_zigzag(
                i64::from(t.total_buy_qty) - i64::from(prev.total_buy_qty),
                &mut col_tbq,
            );
            encode_i64_zigzag(
                i64::from(t.total_sell_qty) - i64::from(prev.total_sell_qty),
                &mut col_tsq,
            );
            encode_u64_varint(u64::from(t.flags ^ prev.flags), &mut col_flags);

            let has_reserved = t._reserved != [0u8; 8];
            col_meta.push(t.broker_id);
            col_meta.push(t.provenance);
            col_meta.push(u8::from(has_reserved));
            if has_reserved {
                col_reserved.extend_from_slice(&t._reserved);
            }

            let seq_d = i128::from(t.seq_no) - i128::from(prev.seq_no) - 1;
            encode_i128_zigzag(seq_d, &mut col_seq);

            encode_u64_varint(u64::from(mask_wire), &mut col_book_mask);
            for i in 0..5 {
                if (book_mask & (1_u16 << i)) != 0 {
                    let cur = t.bids[i];
                    let old = prev.bids[i];
                    push_price_delta(
                        i128::from(cur.price) - i128::from(old.price),
                        tick_step,
                        exact_escape,
                        &mut col_book_px,
                    );
                    encode_i64_zigzag(i64::from(cur.qty) - i64::from(old.qty), &mut col_book_qty);
                    encode_i64_zigzag(
                        i64::from(cur.orders) - i64::from(old.orders),
                        &mut col_book_ord,
                    );
                    encode_u64_varint(u64::from(cur._pad ^ old._pad), &mut col_book_pad);
                }
            }
            for i in 0..5 {
                if (book_mask & (1_u16 << (i + 5))) != 0 {
                    let cur = t.asks[i];
                    let old = prev.asks[i];
                    push_price_delta(
                        i128::from(cur.price) - i128::from(old.price),
                        tick_step,
                        exact_escape,
                        &mut col_book_px,
                    );
                    encode_i64_zigzag(i64::from(cur.qty) - i64::from(old.qty), &mut col_book_qty);
                    encode_i64_zigzag(
                        i64::from(cur.orders) - i64::from(old.orders),
                        &mut col_book_ord,
                    );
                    encode_u64_varint(u64::from(cur._pad ^ old._pad), &mut col_book_pad);
                }
            }
            prev = *t;
        }

        let columns: [&[u8]; 20] = [
            &col_inst,
            &col_ex_ts,
            &col_recv_off,
            &col_agg_off,
            &col_ltp,
            &col_atp,
            &col_vol,
            &col_oi,
            &col_ltq,
            &col_tbq,
            &col_tsq,
            &col_flags,
            &col_meta,
            &col_seq,
            &col_reserved,
            &col_book_mask,
            &col_book_px,
            &col_book_qty,
            &col_book_ord,
            &col_book_pad,
        ];
        let total_uncompressed: usize = columns.iter().map(|c| c.len() + 8).sum();
        let mut raw = Vec::with_capacity(total_uncompressed);
        for col in columns {
            encode_u64_varint(col.len() as u64, &mut raw);
            raw.extend_from_slice(col);
        }

        let compressed = zstd::bulk::compress(&raw, self.zstd_level)
            .map_err(|e| CompactCodecError::Zstd(e.to_string()))?;

        // Header: 4B magic + 2B version + 8B tick_size + 4B row_count + 4B raw_len + compressed
        let mut frame = Vec::with_capacity(22 + compressed.len());
        frame.extend_from_slice(&COMPACT_L5_MAGIC);
        frame.extend_from_slice(&COMPACT_L5_VERSION.to_le_bytes());
        frame.extend_from_slice(&self.tick_size_1e4.to_le_bytes());
        frame.extend_from_slice(&(n as u32).to_le_bytes());
        frame.extend_from_slice(&(raw.len() as u32).to_le_bytes());
        frame.extend_from_slice(&compressed);
        Ok(frame)
    }

    /// Decode a `ticks_l5_compact_v2` frame back into bit-exact [`TickL5`] rows.
    pub fn decode(&self, frame: &[u8]) -> Result<Vec<TickL5>, CompactCodecError> {
        if frame.len() < 22 {
            return Err(CompactCodecError::InvalidMagic);
        }
        if frame[0..4] != COMPACT_L5_MAGIC {
            return Err(CompactCodecError::InvalidMagic);
        }
        let version = u16::from_le_bytes([frame[4], frame[5]]);
        if version != COMPACT_L5_VERSION {
            return Err(CompactCodecError::UnsupportedVersion(version));
        }
        let tick_size_1e4 = i64::from_le_bytes([
            frame[6], frame[7], frame[8], frame[9], frame[10], frame[11], frame[12], frame[13],
        ]);
        if tick_size_1e4 <= 0 {
            return Err(CompactCodecError::InvalidTickSize);
        }
        let tick_step = i128::from(tick_size_1e4);
        let row_count = u32::from_le_bytes([frame[14], frame[15], frame[16], frame[17]]) as usize;
        let raw_len = u32::from_le_bytes([frame[18], frame[19], frame[20], frame[21]]) as usize;

        let raw = zstd::bulk::decompress(&frame[22..], raw_len)
            .map_err(|e| CompactCodecError::Zstd(e.to_string()))?;
        if raw.len() != raw_len {
            return Err(CompactCodecError::CorruptFrame);
        }

        let mut cursor = 0_usize;
        let mut cols: [&[u8]; 20] = [&[]; 20];
        for col_slot in &mut cols {
            let len = decode_u64_varint(&raw, &mut cursor)? as usize;
            if cursor.saturating_add(len) > raw.len() {
                return Err(CompactCodecError::TruncatedPayload);
            }
            *col_slot = &raw[cursor..cursor + len];
            cursor += len;
        }
        if cursor != raw.len() {
            return Err(CompactCodecError::CorruptFrame);
        }

        let mut c = [0_usize; 20];
        let mut out = Vec::with_capacity(row_count);
        let mut prev = TickL5::default();
        let mut prev_ex_dt: i128 = 0;

        for _ in 0..row_count {
            let mask_wire = decode_u64_varint(cols[15], &mut c[15])? as u16;
            let exact_escape = (mask_wire & (1_u16 << 10)) != 0;
            let book_mask = mask_wire & 0x03FF;

            let inst_d = decode_i128_zigzag(cols[0], &mut c[0])?;
            let instrument_key = (i128::from(prev.instrument_key) + inst_d) as u64;

            let ex_ddt = decode_i128_zigzag(cols[1], &mut c[1])?;
            let ex_dt = prev_ex_dt + ex_ddt;
            let exchange_ts_ns = (i128::from(prev.exchange_ts_ns) + ex_dt) as i64;
            prev_ex_dt = ex_dt;

            let prev_recv_off = i128::from(prev.recv_ts_ns) - i128::from(prev.exchange_ts_ns);
            let recv_off = prev_recv_off + decode_i128_zigzag(cols[2], &mut c[2])?;
            let recv_ts_ns = (i128::from(exchange_ts_ns) + recv_off) as i64;

            let prev_agg_off = i128::from(prev.agg_out_ts_ns) - i128::from(prev.recv_ts_ns);
            let agg_off = prev_agg_off + decode_i128_zigzag(cols[3], &mut c[3])?;
            let agg_out_ts_ns = (i128::from(recv_ts_ns) + agg_off) as i64;

            let ltp_d = read_price_delta(cols[4], &mut c[4], tick_step, exact_escape)?;
            let ltp = (i128::from(prev.ltp) + ltp_d) as i64;
            let atp_d = read_price_delta(cols[5], &mut c[5], tick_step, exact_escape)?;
            let atp = (i128::from(prev.atp) + atp_d) as i64;

            let volume = (i128::from(prev.volume) + decode_i128_zigzag(cols[6], &mut c[6])?) as u64;
            let oi = (i128::from(prev.oi) + decode_i128_zigzag(cols[7], &mut c[7])?) as u64;
            let ltq = (i64::from(prev.ltq) + decode_i64_zigzag(cols[8], &mut c[8])?) as u32;
            let total_buy_qty =
                (i64::from(prev.total_buy_qty) + decode_i64_zigzag(cols[9], &mut c[9])?) as u32;
            let total_sell_qty =
                (i64::from(prev.total_sell_qty) + decode_i64_zigzag(cols[10], &mut c[10])?) as u32;
            let flags = prev.flags ^ (decode_u64_varint(cols[11], &mut c[11])? as u16);

            if c[12] + 3 > cols[12].len() {
                return Err(CompactCodecError::TruncatedPayload);
            }
            let broker_id = cols[12][c[12]];
            let provenance = cols[12][c[12] + 1];
            let has_reserved = cols[12][c[12] + 2] != 0;
            c[12] += 3;

            let mut reserved = [0u8; 8];
            if has_reserved {
                if c[14] + 8 > cols[14].len() {
                    return Err(CompactCodecError::TruncatedPayload);
                }
                reserved.copy_from_slice(&cols[14][c[14]..c[14] + 8]);
                c[14] += 8;
            }

            let seq_d = decode_i128_zigzag(cols[13], &mut c[13])?;
            let seq_no = (i128::from(prev.seq_no) + 1 + seq_d) as u64;

            let mut bids = prev.bids;
            let mut asks = prev.asks;
            for (i, slot) in bids.iter_mut().enumerate() {
                if (book_mask & (1_u16 << i)) != 0 {
                    let old = prev.bids[i];
                    let px_d = read_price_delta(cols[16], &mut c[16], tick_step, exact_escape)?;
                    let qty_d = decode_i64_zigzag(cols[17], &mut c[17])?;
                    let ord_d = decode_i64_zigzag(cols[18], &mut c[18])?;
                    let pad_x = decode_u64_varint(cols[19], &mut c[19])? as u16;
                    *slot = DepthLevel {
                        price: (i128::from(old.price) + px_d) as i64,
                        qty: (i64::from(old.qty) + qty_d) as u32,
                        orders: (i64::from(old.orders) + ord_d) as u16,
                        _pad: old._pad ^ pad_x,
                    };
                }
            }
            for (i, slot) in asks.iter_mut().enumerate() {
                if (book_mask & (1_u16 << (i + 5))) != 0 {
                    let old = prev.asks[i];
                    let px_d = read_price_delta(cols[16], &mut c[16], tick_step, exact_escape)?;
                    let qty_d = decode_i64_zigzag(cols[17], &mut c[17])?;
                    let ord_d = decode_i64_zigzag(cols[18], &mut c[18])?;
                    let pad_x = decode_u64_varint(cols[19], &mut c[19])? as u16;
                    *slot = DepthLevel {
                        price: (i128::from(old.price) + px_d) as i64,
                        qty: (i64::from(old.qty) + qty_d) as u32,
                        orders: (i64::from(old.orders) + ord_d) as u16,
                        _pad: old._pad ^ pad_x,
                    };
                }
            }

            let tick = TickL5 {
                instrument_key,
                exchange_ts_ns,
                recv_ts_ns,
                agg_out_ts_ns,
                ltp,
                atp,
                volume,
                oi,
                ltq,
                total_buy_qty,
                total_sell_qty,
                flags,
                broker_id,
                provenance,
                seq_no,
                _reserved: reserved,
                bids,
                asks,
            };
            prev = tick;
            out.push(tick);
        }

        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use tf_core::market_data::{FLAG_CROSSED, FLAG_OUTLIER, Provenance};

    fn realistic_nifty_stream(count: usize) -> Vec<TickL5> {
        let mut out = Vec::with_capacity(count);
        let mut ts = 1_735_000_000_000_000_000_i64;
        let mut ltp = 1_850_000_i64; // ₹185.00
        let mut vol = 500_000_u64;
        let mut oi = 2_400_000_u64;
        let mut bids = [DepthLevel::default(); 5];
        let mut asks = [DepthLevel::default(); 5];
        for i in 0..5 {
            bids[i] = DepthLevel {
                price: ltp - (i as i64 + 1) * 500,
                qty: 750 + (i as u32 * 150),
                orders: 12 + i as u16,
                _pad: 0,
            };
            asks[i] = DepthLevel {
                price: ltp + (i as i64 + 1) * 500,
                qty: 750 + (i as u32 * 150),
                orders: 11 + i as u16,
                _pad: 0,
            };
        }

        for i in 0..count {
            ts += 50_000_000; // 50 ms cadence
            if i % 8 == 0 {
                let step = if (i / 8) % 2 == 0 { 500 } else { -500 };
                ltp += step;
                bids[0].price = ltp - 500;
                asks[0].price = ltp + 500;
            }
            if i % 4 == 0 {
                vol += 75;
                bids[0].qty = 750 + ((i % 16) as u32 * 75);
            }
            if i % 100 == 0 {
                oi += 75;
            }
            out.push(TickL5 {
                instrument_key: 0x1122_3344_5566_7788,
                exchange_ts_ns: ts,
                recv_ts_ns: ts + 1_200_000,
                agg_out_ts_ns: ts + 1_250_000,
                ltp,
                atp: 1_845_000,
                volume: vol,
                oi,
                ltq: 75,
                total_buy_qty: 4_500,
                total_sell_qty: 4_500,
                flags: 0,
                broker_id: 1,
                provenance: Provenance::LiveReal as u8,
                seq_no: i as u64 + 1,
                _reserved: [0u8; 8],
                bids,
                asks,
            });
        }
        out
    }

    #[test]
    fn roundtrip_100k_and_ratio() {
        let codec = CompactL5Codec::new(DEFAULT_TICK_SIZE_1E4, 15);
        let mut ticks = realistic_nifty_stream(100_000);
        // Inject exact off-tick sub-tick price, crossed flag, outlier flag, and explicit FLAG_SUBTICK_EXACT
        ticks[17].ltp += 13; // off-tick ₹0.0013
        ticks[17].flags |= FLAG_SUBTICK_EXACT | FLAG_OUTLIER;
        ticks[17].bids[0].price += 7;
        ticks[42].flags |= FLAG_CROSSED;
        ticks[42].bids[0].price = ticks[42].asks[0].price;

        let encoded = codec.encode(&ticks).expect("encode 100k");
        let decoded = codec.decode(&encoded).expect("decode 100k");
        assert_eq!(decoded.len(), ticks.len());
        assert_eq!(decoded, ticks, "must be 100% bit-exact over 100,000 ticks");

        // Fixed-point bytes/row * 100 check (<= 6.80 B/row = 680).
        let bytes_per_row_x100 = (encoded.len() as u64 * 100) / (ticks.len() as u64);
        assert!(
            bytes_per_row_x100 <= MAX_BYTES_PER_ROW_X100,
            "compressed size exceeded 6.80 B/row: {}.{:02} B/row ({} bytes for {} rows)",
            bytes_per_row_x100 / 100,
            bytes_per_row_x100 % 100,
            encoded.len(),
            ticks.len()
        );

        // Corrupt magic and version must fail cleanly.
        assert_eq!(codec.decode(b"BAD!"), Err(CompactCodecError::InvalidMagic));
        let mut bad_ver = encoded.clone();
        bad_ver[4] = 99;
        assert!(matches!(
            codec.decode(&bad_ver),
            Err(CompactCodecError::UnsupportedVersion(_))
        ));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]
        #[test]
        fn proptest_arbitrary_subtick_and_flags_bit_exact(
            ltp_off in -5_000_i64..5_000_i64,
            subtick in 0_i64..500_i64,
            flags in 0_u16..=0x003F_u16,
            qty in 0_u32..100_000_u32,
            orders in 0_u16..1_000_u16,
        ) {
            let codec = CompactL5Codec::default();
            let base = TickL5 {
                instrument_key: 99,
                exchange_ts_ns: 1_700_000_000_000_000_000,
                recv_ts_ns: 1_700_000_000_001_000_000,
                agg_out_ts_ns: 1_700_000_000_001_100_000,
                ltp: 1_000_000 + ltp_off + subtick,
                atp: 999_500 + subtick,
                volume: 12_345,
                oi: 67_890,
                ltq: qty,
                total_buy_qty: qty.saturating_mul(2),
                total_sell_qty: qty.saturating_mul(3),
                flags,
                broker_id: 2,
                provenance: Provenance::HistReal as u8,
                seq_no: 7,
                _reserved: [0u8; 8],
                bids: [DepthLevel { price: 999_000 + subtick, qty, orders, _pad: 0 }; 5],
                asks: [DepthLevel { price: 1_001_000 + subtick, qty, orders, _pad: 0 }; 5],
            };
            let ticks = vec![base, TickL5 { seq_no: 8, ltp: base.ltp + 1, ..base }];
            let enc = codec.encode(&ticks).expect("encode");
            let dec = codec.decode(&enc).expect("decode");
            prop_assert_eq!(dec, ticks);
        }
    }
}
