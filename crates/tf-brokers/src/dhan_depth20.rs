//! Dhan 20-Depth WebSocket adapter (`wss://depth-api-feed.dhan.co/twentydepth`, `tf-p1-f13-t3`):
//! enforces the `50`-symbol subscription cap, projects 20 bid/ask levels cleanly into `256 B TickL5`
//! (top-5 levels), and preserves aggregated outer-book (`levels 5..19`) liquidity imbalance metadata.

use crate::BrokerWireError;
use crate::adapters::dhan::{
    DHAN_DEPTH20_ASK_CODE, DHAN_DEPTH20_BID_CODE, DHAN_DEPTH20_PACKET_BYTES,
    decode_dhan_depth20_332_le,
};
use std::collections::HashSet;
use tf_core::instrument::InstrumentKey;
use tf_core::market_data::TickL5;
use thiserror::Error;

/// Canonical Dhan 20-Depth WebSocket endpoint (strictly routed via Envoy allowlist).
pub const DHAN_DEPTH20_WS_URL: &str = "wss://depth-api-feed.dhan.co/twentydepth";

/// Hard broker subscription ceiling on Dhan 20-Depth socket (`50` symbols).
pub const DHAN_DEPTH20_MAX_SYMBOLS: usize = 50;

/// Errors returned by [`DhanDepth20Session`].
#[derive(Debug, Error)]
pub enum Depth20Error {
    /// Subscription request exceeds Dhan's 50-symbol 20-depth cap.
    #[error("dhan 20-depth subscription count {requested} exceeds max {max}")]
    SubscriptionCapExceeded {
        /// Requested total symbols.
        requested: usize,
        /// Hard ceiling (`50`).
        max: usize,
    },
    /// Underlying wire decode failed.
    #[error("wire decode error: {0}")]
    Wire(#[from] BrokerWireError),
}

/// Aggregated outer-book (`levels 5..19`) depth imbalance metadata alongside top-5 `TickL5`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OuterDepthImbalance {
    /// Total displayed quantity across outer bid levels `5..19`.
    pub outer_bid_qty: u64,
    /// Total displayed quantity across outer ask levels `5..19`.
    pub outer_ask_qty: u64,
    /// Signed imbalance in basis points (`-10_000..=+10_000`).
    pub outer_imbalance_bps: i32,
}

/// Stateful Dhan 20-Depth subscription & decoder controller.
#[derive(Debug, Default)]
pub struct DhanDepth20Session {
    subscribed: HashSet<InstrumentKey>,
    outer_bid_qty: u64,
    outer_ask_qty: u64,
}

impl DhanDepth20Session {
    /// Subscribe `keys`, enforcing Dhan's strict `<= 50`-symbol limit.
    pub fn subscribe(&mut self, keys: &[InstrumentKey]) -> Result<usize, Depth20Error> {
        let mut next = self.subscribed.clone();
        for &k in keys {
            next.insert(k);
        }
        if next.len() > DHAN_DEPTH20_MAX_SYMBOLS {
            return Err(Depth20Error::SubscriptionCapExceeded {
                requested: next.len(),
                max: DHAN_DEPTH20_MAX_SYMBOLS,
            });
        }
        self.subscribed = next;
        Ok(self.subscribed.len())
    }

    /// Decode a `332 B` Dhan 20-Depth frame directly into `out` (`TickL5` top-5) and compute
    /// aggregated outer-depth (`levels 5..19`) imbalance with zero heap allocations.
    pub fn decode_with_outer_imbalance(
        &mut self,
        frame: &[u8],
        inst_key: InstrumentKey,
        recv_ts_ns: i64,
        seq_no: u64,
        out: &mut TickL5,
    ) -> Result<OuterDepthImbalance, Depth20Error> {
        decode_dhan_depth20_332_le(frame, inst_key, recv_ts_ns, seq_no, out)?;

        // Sum levels 5..19 quantities (`bytes 92..332`) in fixed-size registers (0 heap allocs).
        let mut outer_qty = 0_u64;
        for i in 5..20 {
            let off = 12 + i * 16;
            if off + 12 <= DHAN_DEPTH20_PACKET_BYTES {
                let qty = u32::from_le_bytes([
                    frame[off + 8],
                    frame[off + 9],
                    frame[off + 10],
                    frame[off + 11],
                ]);
                outer_qty = outer_qty.saturating_add(u64::from(qty));
            }
        }
        match frame[2] {
            DHAN_DEPTH20_BID_CODE => self.outer_bid_qty = outer_qty,
            DHAN_DEPTH20_ASK_CODE => self.outer_ask_qty = outer_qty,
            _ => {}
        }

        let total = self.outer_bid_qty.saturating_add(self.outer_ask_qty);
        let imbalance_bps = if total == 0 {
            0
        } else {
            let num = (i128::from(self.outer_bid_qty) - i128::from(self.outer_ask_qty))
                .saturating_mul(10_000);
            i32::try_from(num / i128::from(total)).unwrap_or(0)
        };

        Ok(OuterDepthImbalance {
            outer_bid_qty: self.outer_bid_qty,
            outer_ask_qty: self.outer_ask_qty,
            outer_imbalance_bps: imbalance_bps,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_depth20_frame(code: u8, base_px: f64, step: f64, outer_qty_each: u32) -> [u8; 332] {
        let mut pkt = [0u8; 332];
        pkt[0..2].copy_from_slice(&332_i16.to_le_bytes());
        pkt[2] = code;
        pkt[3] = 2;
        pkt[4..8].copy_from_slice(&52_175_u32.to_le_bytes());
        for i in 0..20 {
            let off = 12 + i * 16;
            let px = base_px + step * (i as f64);
            let qty = if i < 5 { 100 } else { outer_qty_each };
            pkt[off..off + 8].copy_from_slice(&px.to_le_bytes());
            pkt[off + 8..off + 12].copy_from_slice(&qty.to_le_bytes());
            pkt[off + 12..off + 16].copy_from_slice(&3_u32.to_le_bytes());
        }
        pkt
    }

    #[test]
    fn enforces_50_symbol_cap_and_projects_top5_plus_outer_imbalance() {
        let mut sess = DhanDepth20Session::default();
        let fifty: Vec<InstrumentKey> = (1..=50).map(InstrumentKey).collect();
        assert_eq!(sess.subscribe(&fifty).expect("50 ok"), 50);
        assert!(matches!(
            sess.subscribe(&[InstrumentKey(51)]),
            Err(Depth20Error::SubscriptionCapExceeded {
                requested: 51,
                max: 50
            })
        ));

        let mut tick = TickL5::default();
        let bid_frame = make_depth20_frame(DHAN_DEPTH20_BID_CODE, 24_500.0, -0.05, 300);
        let ask_frame = make_depth20_frame(DHAN_DEPTH20_ASK_CODE, 24_500.5, 0.05, 100);

        let _ = sess
            .decode_with_outer_imbalance(&bid_frame, InstrumentKey(1), 1_000, 1, &mut tick)
            .expect("bid ok");
        let imb = sess
            .decode_with_outer_imbalance(&ask_frame, InstrumentKey(1), 2_000, 2, &mut tick)
            .expect("ask ok");

        assert_eq!(tick.bids[0].price, 245_000_000);
        assert_eq!(tick.asks[0].price, 245_005_000);
        assert_eq!(imb.outer_bid_qty, 15 * 300);
        assert_eq!(imb.outer_ask_qty, 15 * 100);
        assert_eq!(imb.outer_imbalance_bps, 5_000); // (4500 - 1500) / 6000 = +0.50 = +5000 bps
    }
}
