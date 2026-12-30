//! Zero-allocation Big-Endian packed Zerodha Kite v3 WebSocket binary decoder (`tf-p1-f5-t2`):
//! handles `<= 1 B` keepalive heartbeats, `8 B` LTP, `44 B` Quote, and `184 B` Full Mode packets,
//! with `checked_mul(100)` paise -> `1e-4` INR scaling for EQ/FNO/MCX and divisor `1` for CDS.

use crate::{BrokerWireError, ZERODHA_FULL_PACKET_BYTES, decode_zerodha_full_184_be};
use std::collections::HashMap;
use tf_core::broker::BrokerId;
use tf_core::instrument::InstrumentKey;
use tf_core::market_data::{DepthLevel, FLAG_CROSSED, FLAG_PARTIAL_L5, Provenance, TickL5};

/// Zerodha Kite v3 LTP-only packet byte length.
pub const ZERODHA_LTP_PACKET_BYTES: usize = 8;
/// Zerodha Kite v3 Quote-only packet byte length.
pub const ZERODHA_QUOTE_PACKET_BYTES: usize = 44;

/// Token mapping metadata for one Zerodha `instrument_token`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZerodhaTokenMeta {
    /// Canonical TrueFill instrument key.
    pub instrument_key: InstrumentKey,
    /// `true` for CDS currency contracts whose wire integer is already `1e-4` INR (scale factor `1`);
    /// `false` for EQ/FNO/MCX paise wire integers (scale factor `100`).
    pub is_cds: bool,
}

/// Pre-indexed Big-Endian packed Zerodha Kite v3 binary frame decoder.
#[derive(Debug, Default, Clone)]
pub struct ZerodhaBinaryDecoder {
    token_map: HashMap<u32, ZerodhaTokenMeta>,
}

impl ZerodhaBinaryDecoder {
    /// Construct a decoder from an immutable `instrument_token -> ZerodhaTokenMeta` map.
    #[must_use]
    pub fn new(token_map: HashMap<u32, ZerodhaTokenMeta>) -> Self {
        Self { token_map }
    }

    /// Register one Zerodha `instrument_token` mapping.
    pub fn register(&mut self, instrument_token: u32, key: InstrumentKey, is_cds: bool) {
        self.token_map.insert(
            instrument_token,
            ZerodhaTokenMeta {
                instrument_key: key,
                is_cds,
            },
        );
    }

    /// Unpack a multi-packet Big-Endian Zerodha Kite v3 binary frame, invoking `on_tick` for each
    /// decoded packet written into the reusable `scratch` [`TickL5`] slot (zero heap allocations).
    ///
    /// Frames with `len <= 1` are keepalive heartbeats and return `Ok(0)`.
    pub fn decode_packed_frame<F>(
        &self,
        frame: &[u8],
        recv_ts_ns: i64,
        seq_base: u64,
        scratch: &mut TickL5,
        mut on_tick: F,
    ) -> Result<usize, BrokerWireError>
    where
        F: FnMut(&TickL5),
    {
        if frame.len() <= 1 {
            return Ok(0);
        }
        if frame.len() < 2 {
            return Err(BrokerWireError::InvalidFrameLength {
                expected: 2,
                actual: frame.len(),
            });
        }

        let packet_count = usize::from(u16::from_be_bytes([frame[0], frame[1]]));
        let mut cursor = 2_usize;
        let mut decoded = 0_usize;

        for idx in 0..packet_count {
            if cursor + 2 > frame.len() {
                return Err(BrokerWireError::InvalidFrameLength {
                    expected: cursor + 2,
                    actual: frame.len(),
                });
            }
            let pkt_len = usize::from(u16::from_be_bytes([frame[cursor], frame[cursor + 1]]));
            cursor += 2;
            if cursor + pkt_len > frame.len() {
                return Err(BrokerWireError::InvalidFrameLength {
                    expected: cursor + pkt_len,
                    actual: frame.len(),
                });
            }
            let pkt = &frame[cursor..cursor + pkt_len];
            cursor += pkt_len;

            if pkt.len() < 4 {
                return Err(BrokerWireError::InvalidFrameLength {
                    expected: ZERODHA_LTP_PACKET_BYTES,
                    actual: pkt.len(),
                });
            }
            let token = u32::from_be_bytes([pkt[0], pkt[1], pkt[2], pkt[3]]);
            let Some(&meta) = self.token_map.get(&token) else {
                continue;
            };
            let seq_no = seq_base.saturating_add(idx as u64);

            match pkt_len {
                ZERODHA_FULL_PACKET_BYTES => {
                    if meta.is_cds {
                        decode_zerodha_full_184_be_scaled(
                            pkt,
                            meta.instrument_key,
                            1,
                            recv_ts_ns,
                            seq_no,
                            scratch,
                        )?;
                    } else {
                        decode_zerodha_full_184_be(
                            pkt,
                            meta.instrument_key,
                            recv_ts_ns,
                            seq_no,
                            scratch,
                        )?;
                    }
                }
                ZERODHA_QUOTE_PACKET_BYTES => {
                    decode_zerodha_quote_44_be(
                        pkt,
                        meta.instrument_key,
                        if meta.is_cds { 1 } else { 100 },
                        recv_ts_ns,
                        seq_no,
                        scratch,
                    )?;
                }
                ZERODHA_LTP_PACKET_BYTES => {
                    decode_zerodha_ltp_8_be(
                        pkt,
                        meta.instrument_key,
                        if meta.is_cds { 1 } else { 100 },
                        recv_ts_ns,
                        seq_no,
                        scratch,
                    )?;
                }
                other => {
                    return Err(BrokerWireError::InvalidFrameLength {
                        expected: ZERODHA_FULL_PACKET_BYTES,
                        actual: other,
                    });
                }
            }
            on_tick(scratch);
            decoded += 1;
        }

        Ok(decoded)
    }
}

fn scale_be_i32(raw: i32, mult: i64) -> Result<i64, BrokerWireError> {
    if raw < 0 {
        return Err(BrokerWireError::InvalidPrice);
    }
    i64::from(raw)
        .checked_mul(mult)
        .ok_or(BrokerWireError::InvalidPrice)
}

fn decode_zerodha_ltp_8_be(
    pkt: &[u8],
    inst_key: InstrumentKey,
    mult: i64,
    recv_ts_ns: i64,
    seq_no: u64,
    out: &mut TickL5,
) -> Result<(), BrokerWireError> {
    let raw_ltp = i32::from_be_bytes([pkt[4], pkt[5], pkt[6], pkt[7]]);
    if raw_ltp <= 0 {
        return Err(BrokerWireError::InvalidPrice);
    }
    let ltp = scale_be_i32(raw_ltp, mult)?;
    *out = TickL5 {
        instrument_key: inst_key.0,
        exchange_ts_ns: recv_ts_ns,
        recv_ts_ns,
        agg_out_ts_ns: recv_ts_ns,
        ltp,
        flags: FLAG_PARTIAL_L5,
        broker_id: BrokerId::Zerodha as u8,
        provenance: Provenance::LiveReal as u8,
        seq_no,
        ..TickL5::default()
    };
    Ok(())
}

fn decode_zerodha_quote_44_be(
    pkt: &[u8],
    inst_key: InstrumentKey,
    mult: i64,
    recv_ts_ns: i64,
    seq_no: u64,
    out: &mut TickL5,
) -> Result<(), BrokerWireError> {
    let raw_ltp = i32::from_be_bytes([pkt[4], pkt[5], pkt[6], pkt[7]]);
    if raw_ltp <= 0 {
        return Err(BrokerWireError::InvalidPrice);
    }
    let ltp = scale_be_i32(raw_ltp, mult)?;
    let ltq = u32::from_be_bytes([pkt[8], pkt[9], pkt[10], pkt[11]]);
    let raw_atp = i32::from_be_bytes([pkt[12], pkt[13], pkt[14], pkt[15]]).max(0);
    let atp = scale_be_i32(raw_atp, mult)?;
    let volume = u64::from(u32::from_be_bytes([pkt[16], pkt[17], pkt[18], pkt[19]]));
    let total_buy_qty = u32::from_be_bytes([pkt[20], pkt[21], pkt[22], pkt[23]]);
    let total_sell_qty = u32::from_be_bytes([pkt[24], pkt[25], pkt[26], pkt[27]]);

    *out = TickL5 {
        instrument_key: inst_key.0,
        exchange_ts_ns: recv_ts_ns,
        recv_ts_ns,
        agg_out_ts_ns: recv_ts_ns,
        ltp,
        atp,
        volume,
        ltq,
        total_buy_qty,
        total_sell_qty,
        flags: FLAG_PARTIAL_L5,
        broker_id: BrokerId::Zerodha as u8,
        provenance: Provenance::LiveReal as u8,
        seq_no,
        ..TickL5::default()
    };
    Ok(())
}

fn decode_zerodha_full_184_be_scaled(
    pkt: &[u8],
    inst_key: InstrumentKey,
    mult: i64,
    recv_ts_ns: i64,
    seq_no: u64,
    out: &mut TickL5,
) -> Result<(), BrokerWireError> {
    let raw_ltp = i32::from_be_bytes([pkt[4], pkt[5], pkt[6], pkt[7]]);
    if raw_ltp <= 0 {
        return Err(BrokerWireError::InvalidPrice);
    }
    let ltp = scale_be_i32(raw_ltp, mult)?;
    let ltq = u32::from_be_bytes([pkt[8], pkt[9], pkt[10], pkt[11]]);
    let atp = scale_be_i32(
        i32::from_be_bytes([pkt[12], pkt[13], pkt[14], pkt[15]]).max(0),
        mult,
    )?;
    let volume = u64::from(u32::from_be_bytes([pkt[16], pkt[17], pkt[18], pkt[19]]));
    let total_buy_qty = u32::from_be_bytes([pkt[20], pkt[21], pkt[22], pkt[23]]);
    let total_sell_qty = u32::from_be_bytes([pkt[24], pkt[25], pkt[26], pkt[27]]);
    let last_trade_ts = u32::from_be_bytes([pkt[44], pkt[45], pkt[46], pkt[47]]);
    let oi = u64::from(u32::from_be_bytes([pkt[48], pkt[49], pkt[50], pkt[51]]));
    let exch_ts = u32::from_be_bytes([pkt[60], pkt[61], pkt[62], pkt[63]]);
    let chosen_sec = if exch_ts != 0 { exch_ts } else { last_trade_ts };
    let exchange_ts_ns = if chosen_sec == 0 {
        recv_ts_ns
    } else {
        i64::from(chosen_sec).saturating_mul(1_000_000_000)
    };

    let mut bids = [DepthLevel::default(); 5];
    let mut asks = [DepthLevel::default(); 5];
    for i in 0..5 {
        let b_off = 64 + i * 12;
        bids[i] = DepthLevel {
            price: scale_be_i32(
                i32::from_be_bytes([
                    pkt[b_off + 4],
                    pkt[b_off + 5],
                    pkt[b_off + 6],
                    pkt[b_off + 7],
                ])
                .max(0),
                mult,
            )?,
            qty: u32::from_be_bytes([pkt[b_off], pkt[b_off + 1], pkt[b_off + 2], pkt[b_off + 3]]),
            orders: u16::from_be_bytes([pkt[b_off + 8], pkt[b_off + 9]]),
            _pad: 0,
        };
        let a_off = 124 + i * 12;
        asks[i] = DepthLevel {
            price: scale_be_i32(
                i32::from_be_bytes([
                    pkt[a_off + 4],
                    pkt[a_off + 5],
                    pkt[a_off + 6],
                    pkt[a_off + 7],
                ])
                .max(0),
                mult,
            )?,
            qty: u32::from_be_bytes([pkt[a_off], pkt[a_off + 1], pkt[a_off + 2], pkt[a_off + 3]]),
            orders: u16::from_be_bytes([pkt[a_off + 8], pkt[a_off + 9]]),
            _pad: 0,
        };
    }

    let mut flags = 0u16;
    if bids[0].price > 0 && asks[0].price > 0 && bids[0].price >= asks[0].price {
        flags |= FLAG_CROSSED;
    }
    let b_pop = bids.iter().filter(|l| l.price > 0 && l.qty > 0).count();
    let a_pop = asks.iter().filter(|l| l.price > 0 && l.qty > 0).count();
    if b_pop < 5 || a_pop < 5 {
        flags |= FLAG_PARTIAL_L5;
    }

    *out = TickL5 {
        instrument_key: inst_key.0,
        exchange_ts_ns,
        recv_ts_ns,
        agg_out_ts_ns: recv_ts_ns,
        ltp,
        atp,
        volume,
        oi,
        ltq,
        total_buy_qty,
        total_sell_qty,
        flags,
        broker_id: BrokerId::Zerodha as u8,
        provenance: Provenance::LiveReal as u8,
        seq_no,
        _reserved: [0u8; 8],
        bids,
        asks,
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_full_184(token: u32, raw_ltp: i32) -> [u8; 184] {
        let mut pkt = [0u8; 184];
        pkt[0..4].copy_from_slice(&token.to_be_bytes());
        pkt[4..8].copy_from_slice(&raw_ltp.to_be_bytes());
        pkt[8..12].copy_from_slice(&50_u32.to_be_bytes());
        pkt[12..16].copy_from_slice(&(raw_ltp - 5).to_be_bytes());
        pkt[16..20].copy_from_slice(&900_000_u32.to_be_bytes());
        pkt[20..24].copy_from_slice(&40_000_u32.to_be_bytes());
        pkt[24..28].copy_from_slice(&35_000_u32.to_be_bytes());
        pkt[48..52].copy_from_slice(&120_000_u32.to_be_bytes());
        pkt[60..64].copy_from_slice(&1_735_000_010_u32.to_be_bytes());
        for i in 0..5 {
            let b_off = 64 + i * 12;
            pkt[b_off..b_off + 4].copy_from_slice(&(200 + i as u32 * 10).to_be_bytes());
            pkt[b_off + 4..b_off + 8]
                .copy_from_slice(&(raw_ltp - 5 * (i as i32 + 1)).to_be_bytes());
            pkt[b_off + 8..b_off + 10].copy_from_slice(&(3 + i as u16).to_be_bytes());

            let a_off = 124 + i * 12;
            pkt[a_off..a_off + 4].copy_from_slice(&(210 + i as u32 * 10).to_be_bytes());
            pkt[a_off + 4..a_off + 8]
                .copy_from_slice(&(raw_ltp + 5 * (i as i32 + 1)).to_be_bytes());
            pkt[a_off + 8..a_off + 10].copy_from_slice(&(4 + i as u16).to_be_bytes());
        }
        pkt
    }

    #[test]
    fn decode_be_packed_184_and_cds_scale() {
        let mut dec = ZerodhaBinaryDecoder::default();
        let eq_key = InstrumentKey(101);
        let cds_key = InstrumentKey(202);
        let ltp_key = InstrumentKey(303);
        dec.register(738_561, eq_key, false); // RELIANCE EQ (paise * 100 -> 1e-4)
        dec.register(49_999, cds_key, true); // USDINR CDS (already 1e-4 -> * 1)
        dec.register(256_265, ltp_key, false); // NIFTY 50 LTP-only

        // 1-byte keepalive heartbeat returns 0 ticks cleanly.
        let mut scratch = TickL5::default();
        let hb_count = dec
            .decode_packed_frame(&[0u8], 100, 1, &mut scratch, |_| {})
            .expect("heartbeat ok");
        assert_eq!(hb_count, 0);

        // Pack 3 packets: 184 B EQ Full (₹1285.50 = 128_550 paise), 184 B CDS Full (₹84.2525 = 842_525 1e-4), 8 B LTP.
        let eq_pkt = build_full_184(738_561, 128_550);
        let cds_pkt = build_full_184(49_999, 842_525);
        let mut ltp_pkt = [0u8; 8];
        ltp_pkt[0..4].copy_from_slice(&256_265_u32.to_be_bytes());
        ltp_pkt[4..8].copy_from_slice(&2_450_025_i32.to_be_bytes());

        let mut frame = Vec::new();
        frame.extend_from_slice(&3_u16.to_be_bytes());
        frame.extend_from_slice(&(eq_pkt.len() as u16).to_be_bytes());
        frame.extend_from_slice(&eq_pkt);
        frame.extend_from_slice(&(cds_pkt.len() as u16).to_be_bytes());
        frame.extend_from_slice(&cds_pkt);
        frame.extend_from_slice(&(ltp_pkt.len() as u16).to_be_bytes());
        frame.extend_from_slice(&ltp_pkt);

        let mut emitted = Vec::new();
        let count = dec
            .decode_packed_frame(&frame, 1_735_000_010_500_000_000, 10, &mut scratch, |t| {
                emitted.push(*t);
            })
            .expect("packed decode");
        assert_eq!(count, 3);
        assert_eq!(emitted.len(), 3);

        // EQ paise * 100 -> 1e-4 INR
        assert_eq!(emitted[0].instrument_key, eq_key.0);
        assert_eq!(emitted[0].ltp, 12_855_000);
        assert_eq!(emitted[0].bids[0].price, 12_854_500);
        assert_eq!(emitted[0].asks[0].price, 12_855_500);
        assert_eq!(emitted[0].broker_id, BrokerId::Zerodha as u8);
        assert_eq!(emitted[0].flags, 0);

        // CDS already in 1e-4 INR -> * 1 (NOT * 100!)
        assert_eq!(emitted[1].instrument_key, cds_key.0);
        assert_eq!(emitted[1].ltp, 842_525);
        assert_eq!(emitted[1].bids[0].price, 842_520);

        // 8 B LTP-only marks FLAG_PARTIAL_L5
        assert_eq!(emitted[2].instrument_key, ltp_key.0);
        assert_eq!(emitted[2].ltp, 245_002_500);
        assert_eq!(emitted[2].flags & FLAG_PARTIAL_L5, FLAG_PARTIAL_L5);
    }
}
