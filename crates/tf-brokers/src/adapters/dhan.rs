//! Zero-allocation Little-Endian Dhan HQ v2 binary WebSocket decoder (`tf-p1-f5-t1`):
//! - `code = 8` Full Mode (`162 B`, reuses [`crate::decode_dhan_full_162_le`])
//! - `code = 41` (Bid) / `code = 51` (Ask) 20-Depth Mode (`332 B`, top-5 slice in O(1))
//! - `code = 50` graceful server disconnect notification

use crate::{
    BrokerWireError, DHAN_FULL_PACKET_BYTES, DHAN_FULL_RESPONSE_CODE, decode_dhan_full_162_le,
};
use std::collections::HashMap;
use tf_core::broker::BrokerId;
use tf_core::instrument::InstrumentKey;
use tf_core::market_data::{DepthLevel, FLAG_CROSSED, FLAG_PARTIAL_L5, Provenance, TickL5};

/// Exact byte length of Dhan HQ v2 20-Depth binary packet (`12 B` header + `20 * 16 B`).
pub const DHAN_DEPTH20_PACKET_BYTES: usize = 332;
/// Dhan 20-Depth bid side response code.
pub const DHAN_DEPTH20_BID_CODE: u8 = 41;
/// Dhan 20-Depth ask side response code.
pub const DHAN_DEPTH20_ASK_CODE: u8 = 51;
/// Dhan WebSocket disconnect notification code.
pub const DHAN_DISCONNECT_CODE: u8 = 50;

/// Outcome of decoding a single Dhan HQ v2 binary WebSocket frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DhanFrameEvent {
    /// Decoded a `162 B` Full Mode tick directly into `&mut TickL5`.
    FullTick {
        /// Resolved canonical instrument key.
        instrument_key: InstrumentKey,
    },
    /// Updated either the top-5 bid (`41`) or top-5 ask (`51`) ladder from a `332 B` 20-Depth frame.
    Depth20SideUpdated {
        /// Resolved canonical instrument key.
        instrument_key: InstrumentKey,
        /// `true` for bid side (`41`), `false` for ask side (`51`).
        is_bid_side: bool,
        /// Wire sequence/reserved counter (`bytes 8..12`).
        wire_seq: u32,
    },
    /// Server sent a `code = 50` disconnect packet with reason code.
    Disconnected {
        /// Dhan disconnect reason code (`i16 LE`).
        reason_code: i16,
    },
}

/// Pre-indexed `(exch_seg, security_id) -> InstrumentKey` Dhan binary decoder (zero hot-path allocs).
#[derive(Debug, Default, Clone)]
pub struct DhanBinaryDecoder {
    token_map: HashMap<(u8, u32), InstrumentKey>,
}

impl DhanBinaryDecoder {
    /// Construct a decoder from an immutable `(exch_seg, security_id) -> InstrumentKey` table.
    #[must_use]
    pub fn new(token_map: HashMap<(u8, u32), InstrumentKey>) -> Self {
        Self { token_map }
    }

    /// Insert one `(exch_seg, security_id)` mapping during startup/master refresh.
    pub fn register(&mut self, exch_seg: u8, security_id: u32, key: InstrumentKey) {
        self.token_map.insert((exch_seg, security_id), key);
    }

    /// Resolve `(exch_seg, security_id)` in O(1) without allocating.
    #[inline]
    #[must_use]
    pub fn lookup(&self, exch_seg: u8, security_id: u32) -> Option<InstrumentKey> {
        self.token_map.get(&(exch_seg, security_id)).copied()
    }

    /// Decode a Dhan binary WebSocket frame directly into `out` with **zero heap allocations**.
    pub fn decode_frame(
        &self,
        frame: &[u8],
        recv_ts_ns: i64,
        seq_no: u64,
        out: &mut TickL5,
    ) -> Result<DhanFrameEvent, BrokerWireError> {
        if frame.len() < 8 {
            return Err(BrokerWireError::InvalidFrameLength {
                expected: DHAN_FULL_PACKET_BYTES,
                actual: frame.len(),
            });
        }

        // Check disconnect (`code = 50` at offset 0).
        if frame[0] == DHAN_DISCONNECT_CODE {
            let reason_code = if frame.len() >= 10 {
                i16::from_le_bytes([frame[8], frame[9]])
            } else {
                0
            };
            return Ok(DhanFrameEvent::Disconnected { reason_code });
        }

        // 162 B Full Mode (`code = 8` at byte 0).
        if frame.len() == DHAN_FULL_PACKET_BYTES && frame[0] == DHAN_FULL_RESPONSE_CODE {
            let exch_seg = frame[3];
            let sec_id = u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]);
            let key = self
                .lookup(exch_seg, sec_id)
                .ok_or(BrokerWireError::InvalidResponseCode(exch_seg))?;
            decode_dhan_full_162_le(frame, key, recv_ts_ns, seq_no, out)?;
            return Ok(DhanFrameEvent::FullTick {
                instrument_key: key,
            });
        }

        // 332 B 20-Depth Mode (`msg_len = 332` at 0..2, `code = 41|51` at byte 2).
        if frame.len() == DHAN_DEPTH20_PACKET_BYTES {
            let msg_len = i16::from_le_bytes([frame[0], frame[1]]);
            if usize::try_from(msg_len).ok() != Some(DHAN_DEPTH20_PACKET_BYTES) {
                return Err(BrokerWireError::InvalidFrameLength {
                    expected: DHAN_DEPTH20_PACKET_BYTES,
                    actual: usize::try_from(msg_len).unwrap_or(0),
                });
            }
            let code = frame[2];
            let is_bid_side = match code {
                DHAN_DEPTH20_BID_CODE => true,
                DHAN_DEPTH20_ASK_CODE => false,
                other => return Err(BrokerWireError::InvalidResponseCode(other)),
            };
            let exch_seg = frame[3];
            let sec_id = u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]);
            let key = self
                .lookup(exch_seg, sec_id)
                .ok_or(BrokerWireError::InvalidResponseCode(exch_seg))?;
            let wire_seq = u32::from_le_bytes([frame[8], frame[9], frame[10], frame[11]]);

            decode_dhan_depth20_332_le(frame, key, recv_ts_ns, seq_no, out)?;
            return Ok(DhanFrameEvent::Depth20SideUpdated {
                instrument_key: key,
                is_bid_side,
                wire_seq,
            });
        }

        metrics::counter!("tf_broker_decode_errors_total", "broker" => "dhan").increment(1);
        Err(BrokerWireError::InvalidFrameLength {
            expected: DHAN_FULL_PACKET_BYTES,
            actual: frame.len(),
        })
    }
}

/// Zero-allocation decoder for Dhan HQ v2 `332 B` 20-Depth LE frames (`code = 41` Bid / `51` Ask).
///
/// Decodes top-5 levels (`bytes 12..92`) into `out.bids` or `out.asks` and skips levels `5..19`
/// (`bytes 92..332`) in O(1) without iterating or allocating.
pub fn decode_dhan_depth20_332_le(
    frame: &[u8],
    inst_key: InstrumentKey,
    recv_ts_ns: i64,
    seq_no: u64,
    out: &mut TickL5,
) -> Result<(), BrokerWireError> {
    if frame.len() != DHAN_DEPTH20_PACKET_BYTES {
        return Err(BrokerWireError::InvalidFrameLength {
            expected: DHAN_DEPTH20_PACKET_BYTES,
            actual: frame.len(),
        });
    }
    let msg_len = i16::from_le_bytes([frame[0], frame[1]]);
    if usize::try_from(msg_len).ok() != Some(DHAN_DEPTH20_PACKET_BYTES) {
        return Err(BrokerWireError::InvalidFrameLength {
            expected: DHAN_DEPTH20_PACKET_BYTES,
            actual: usize::try_from(msg_len).unwrap_or(0),
        });
    }
    let code = frame[2];
    let is_bid = match code {
        DHAN_DEPTH20_BID_CODE => true,
        DHAN_DEPTH20_ASK_CODE => false,
        other => return Err(BrokerWireError::InvalidResponseCode(other)),
    };

    let mut levels = [DepthLevel::default(); 5];
    for (i, dst) in levels.iter_mut().enumerate() {
        let base = 12 + i * 16;
        let px_f64 = f64::from_le_bytes([
            frame[base],
            frame[base + 1],
            frame[base + 2],
            frame[base + 3],
            frame[base + 4],
            frame[base + 5],
            frame[base + 6],
            frame[base + 7],
        ]);
        if !px_f64.is_finite() || px_f64 < 0.0 {
            return Err(BrokerWireError::InvalidPrice);
        }
        let scaled = (px_f64 * 10_000.0).round();
        if !scaled.is_finite() || scaled < 0.0 || scaled > (i64::MAX as f64) {
            return Err(BrokerWireError::InvalidPrice);
        }
        let qty = u32::from_le_bytes([
            frame[base + 8],
            frame[base + 9],
            frame[base + 10],
            frame[base + 11],
        ]);
        let orders_u32 = u32::from_le_bytes([
            frame[base + 12],
            frame[base + 13],
            frame[base + 14],
            frame[base + 15],
        ]);
        *dst = DepthLevel {
            price: scaled as i64,
            qty,
            orders: u16::try_from(orders_u32).unwrap_or(u16::MAX),
            _pad: 0,
        };
    }

    out.instrument_key = inst_key.0;
    out.recv_ts_ns = recv_ts_ns;
    out.agg_out_ts_ns = recv_ts_ns;
    if out.exchange_ts_ns == 0 {
        out.exchange_ts_ns = recv_ts_ns;
    }
    out.broker_id = BrokerId::Dhan as u8;
    out.provenance = Provenance::LiveReal as u8;
    out.seq_no = seq_no;

    if is_bid {
        out.bids = levels;
        if out.ltp <= 0 && levels[0].price > 0 {
            out.ltp = levels[0].price;
        }
    } else {
        out.asks = levels;
        if out.ltp <= 0 && levels[0].price > 0 {
            out.ltp = levels[0].price;
        }
    }

    let mut flags = 0u16;
    if out.bids[0].price > 0 && out.asks[0].price > 0 && out.bids[0].price >= out.asks[0].price {
        flags |= FLAG_CROSSED;
    }
    let b_pop = out.bids.iter().filter(|l| l.price > 0 && l.qty > 0).count();
    let a_pop = out.asks.iter().filter(|l| l.price > 0 && l.qty > 0).count();
    if b_pop < 5 || a_pop < 5 {
        flags |= FLAG_PARTIAL_L5;
    }
    out.flags = flags;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_dhan_full_162(exch_seg: u8, sec_id: u32, ltp: f32) -> [u8; 162] {
        let mut pkt = [0u8; 162];
        pkt[0] = DHAN_FULL_RESPONSE_CODE;
        pkt[1..3].copy_from_slice(&(162_i16).to_le_bytes());
        pkt[3] = exch_seg;
        pkt[4..8].copy_from_slice(&sec_id.to_le_bytes());
        pkt[8..12].copy_from_slice(&ltp.to_le_bytes());
        pkt[12..14].copy_from_slice(&75_i16.to_le_bytes());
        pkt[14..18].copy_from_slice(&1_735_000_000_u32.to_le_bytes());
        pkt[18..22].copy_from_slice(&(ltp - 0.10).to_le_bytes());
        pkt[22..26].copy_from_slice(&125_000_u32.to_le_bytes());
        pkt[26..30].copy_from_slice(&10_000_u32.to_le_bytes());
        pkt[30..34].copy_from_slice(&12_000_u32.to_le_bytes());
        pkt[34..38].copy_from_slice(&500_000_u32.to_le_bytes());
        for i in 0..5 {
            let base = 62 + i * 20;
            pkt[base..base + 4].copy_from_slice(&(100 + i as i32 * 50).to_le_bytes());
            pkt[base + 4..base + 8].copy_from_slice(&(110 + i as i32 * 50).to_le_bytes());
            pkt[base + 8..base + 10].copy_from_slice(&(5 + i as i16).to_le_bytes());
            pkt[base + 10..base + 12].copy_from_slice(&(6 + i as i16).to_le_bytes());
            let bid = ltp - 0.05 * (i as f32 + 1.0);
            let ask = ltp + 0.05 * (i as f32 + 1.0);
            pkt[base + 12..base + 16].copy_from_slice(&bid.to_le_bytes());
            pkt[base + 16..base + 20].copy_from_slice(&ask.to_le_bytes());
        }
        pkt
    }

    fn build_dhan_depth20_332(
        code: u8,
        exch_seg: u8,
        sec_id: u32,
        wire_seq: u32,
        base_px: f64,
        step: f64,
    ) -> [u8; 332] {
        let mut pkt = [0u8; 332];
        pkt[0..2].copy_from_slice(&(332_i16).to_le_bytes());
        pkt[2] = code;
        pkt[3] = exch_seg;
        pkt[4..8].copy_from_slice(&sec_id.to_le_bytes());
        pkt[8..12].copy_from_slice(&wire_seq.to_le_bytes());
        for i in 0..20 {
            let off = 12 + i * 16;
            let px = base_px + step * (i as f64);
            pkt[off..off + 8].copy_from_slice(&px.to_le_bytes());
            pkt[off + 8..off + 12].copy_from_slice(&(250 + i as u32 * 25).to_le_bytes());
            pkt[off + 12..off + 16].copy_from_slice(&(4 + i as u32).to_le_bytes());
        }
        pkt
    }

    #[test]
    fn decode_full_162_and_depth_332_zero_alloc() {
        let mut dec = DhanBinaryDecoder::default();
        let key = InstrumentKey(0xDEAD_BEEF_0000_0001);
        dec.register(2, 52_175, key);

        let full_pkt = build_dhan_full_162(2, 52_175, 24_510.25);
        let bid_pkt =
            build_dhan_depth20_332(DHAN_DEPTH20_BID_CODE, 2, 52_175, 10, 24_510.00, -0.05);
        let ask_pkt = build_dhan_depth20_332(DHAN_DEPTH20_ASK_CODE, 2, 52_175, 11, 24_510.50, 0.05);

        let mut tick = TickL5::default();
        let ev1 = dec
            .decode_frame(&full_pkt, 1_735_000_000_500_000_000, 1, &mut tick)
            .expect("full decode");
        assert_eq!(
            ev1,
            DhanFrameEvent::FullTick {
                instrument_key: key
            }
        );
        assert_eq!(tick.instrument_key, key.0);
        assert_eq!(tick.ltp, 245_102_500);
        assert_eq!(tick.broker_id, BrokerId::Dhan as u8);
        assert_eq!(tick.provenance, Provenance::LiveReal as u8);
        assert_eq!(tick.flags, 0);

        let ev2 = dec
            .decode_frame(&bid_pkt, 1_735_000_001_000_000_000, 2, &mut tick)
            .expect("bid 20-depth decode");
        assert_eq!(
            ev2,
            DhanFrameEvent::Depth20SideUpdated {
                instrument_key: key,
                is_bid_side: true,
                wire_seq: 10
            }
        );
        assert_eq!(tick.bids[0].price, 245_100_000);
        assert_eq!(tick.bids[4].price, 245_098_000);
        assert_eq!(tick.bids[0].qty, 250);

        let ev3 = dec
            .decode_frame(&ask_pkt, 1_735_000_001_001_000_000, 3, &mut tick)
            .expect("ask 20-depth decode");
        assert_eq!(
            ev3,
            DhanFrameEvent::Depth20SideUpdated {
                instrument_key: key,
                is_bid_side: false,
                wire_seq: 11
            }
        );
        assert_eq!(tick.asks[0].price, 245_105_000);
        assert_eq!(tick.asks[4].price, 245_107_000);
        assert_eq!(tick.flags, 0);

        // NaN LTP is rejected cleanly without panicking.
        let bad_full = build_dhan_full_162(2, 52_175, f32::NAN);
        assert!(matches!(
            dec.decode_frame(&bad_full, 100, 4, &mut tick),
            Err(BrokerWireError::InvalidPrice)
        ));

        // Disconnect code=50 returns Disconnected cleanly.
        let mut disc = [0u8; 10];
        disc[0] = DHAN_DISCONNECT_CODE;
        disc[8..10].copy_from_slice(&805_i16.to_le_bytes());
        assert_eq!(
            dec.decode_frame(&disc, 100, 5, &mut tick).expect("disc"),
            DhanFrameEvent::Disconnected { reason_code: 805 }
        );
    }
}
