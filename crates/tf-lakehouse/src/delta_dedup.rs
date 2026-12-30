//! Lossless `DeltaTickDedup` (`tf-p1-f13-t6`): coalesces consecutive identical unchanged L5 book
//! frames into compact run-length spans `(first_ts_ns, last_ts_ns, repeat_count, timestamps)`
//! while preserving every price, size, volume, OI, or flag delta verbatim (`encode -> decode == original`).

use serde::{Deserialize, Serialize};
use tf_core::market_data::TickL5;

/// Single run-length-deduplicated `TickL5` record preserving exact lossless replay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DedupTickRun {
    /// Representative full `TickL5` frame at the start of the run.
    pub base_tick: TickL5,
    /// First exchange timestamp in this unchanged run (`base_tick.exchange_ts_ns`).
    pub first_ts_ns: i64,
    /// Last exchange timestamp in this unchanged run.
    pub last_ts_ns: i64,
    /// Number of consecutive identical book/trade snapshots coalesced (`>= 1`).
    pub repeat_count: u32,
    /// Compact per-repeat timing/sequence deltas `(ex_ts_delta_ns, recv_off_ns, agg_off_ns, seq_delta)`
    /// for exact lossless reconstruction of every individual original frame.
    pub repeat_deltas: Vec<(i64, i64, i64, u64)>,
}

/// Returns `true` iff two ticks have identical market-state content (same instrument, LTP, ATP,
/// volume, OI, LTQ, total buy/sell qty, flags, broker, provenance, reserved, and all 5 bid/ask levels).
#[must_use]
pub fn same_book_and_trade_state(a: &TickL5, b: &TickL5) -> bool {
    a.instrument_key == b.instrument_key
        && a.ltp == b.ltp
        && a.atp == b.atp
        && a.volume == b.volume
        && a.oi == b.oi
        && a.ltq == b.ltq
        && a.total_buy_qty == b.total_buy_qty
        && a.total_sell_qty == b.total_sell_qty
        && a.flags == b.flags
        && a.broker_id == b.broker_id
        && a.provenance == b.provenance
        && a._reserved == b._reserved
        && a.bids == b.bids
        && a.asks == b.asks
}

/// Lossless `DeltaTickDedup` encoder/decoder coalescing consecutive unchanged L5 frames.
#[derive(Clone, Copy, Debug, Default)]
pub struct DeltaTickDedup;

impl DeltaTickDedup {
    /// Coalesce consecutive unchanged `TickL5` frames without losing any price/size/OI/trade delta.
    #[must_use]
    pub fn encode(ticks: &[TickL5]) -> Vec<DedupTickRun> {
        let mut runs: Vec<DedupTickRun> = Vec::new();
        for &tick in ticks {
            if let Some(last) = runs.last_mut()
                && same_book_and_trade_state(&last.base_tick, &tick)
            {
                let ex_delta = tick.exchange_ts_ns.saturating_sub(last.last_ts_ns);
                let recv_off = tick.recv_ts_ns.saturating_sub(tick.exchange_ts_ns);
                let agg_off = tick.agg_out_ts_ns.saturating_sub(tick.recv_ts_ns);
                let prev_seq = last
                    .repeat_deltas
                    .last()
                    .map(|(_, _, _, s)| *s)
                    .unwrap_or(last.base_tick.seq_no);
                let seq_delta = tick.seq_no.saturating_sub(prev_seq);
                last.last_ts_ns = tick.exchange_ts_ns;
                last.repeat_count = last.repeat_count.saturating_add(1);
                last.repeat_deltas
                    .push((ex_delta, recv_off, agg_off, prev_seq + seq_delta));
                continue;
            }
            runs.push(DedupTickRun {
                base_tick: tick,
                first_ts_ns: tick.exchange_ts_ns,
                last_ts_ns: tick.exchange_ts_ns,
                repeat_count: 1,
                repeat_deltas: Vec::new(),
            });
        }
        runs
    }

    /// Reconstruct the exact original `TickL5` stream bit-for-bit from deduplicated runs.
    #[must_use]
    pub fn decode(runs: &[DedupTickRun]) -> Vec<TickL5> {
        let total: usize = runs.iter().map(|r| r.repeat_count as usize).sum();
        let mut out = Vec::with_capacity(total);
        for run in runs {
            out.push(run.base_tick);
            let mut prev_ts = run.first_ts_ns;
            for &(ex_delta, recv_off, agg_off, seq_no) in &run.repeat_deltas {
                let ex_ts = prev_ts.saturating_add(ex_delta);
                let recv_ts = ex_ts.saturating_add(recv_off);
                let agg_ts = recv_ts.saturating_add(agg_off);
                prev_ts = ex_ts;
                let mut t = run.base_tick;
                t.exchange_ts_ns = ex_ts;
                t.recv_ts_ns = recv_ts;
                t.agg_out_ts_ns = agg_ts;
                t.seq_no = seq_no;
                out.push(t);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::market_data::{DepthLevel, Provenance};

    #[test]
    fn lossless_roundtrip_and_unchanged_coalescing() {
        let mut base = TickL5 {
            instrument_key: 88,
            exchange_ts_ns: 1_735_000_000_000_000_000,
            recv_ts_ns: 1_735_000_000_001_000_000,
            agg_out_ts_ns: 1_735_000_000_001_200_000,
            ltp: 1_850_000,
            volume: 10_000,
            oi: 500_000,
            broker_id: 1,
            provenance: Provenance::LiveReal as u8,
            seq_no: 1,
            ..TickL5::default()
        };
        base.bids[0] = DepthLevel {
            price: 1_849_500,
            qty: 750,
            orders: 10,
            _pad: 0,
        };
        base.asks[0] = DepthLevel {
            price: 1_850_500,
            qty: 750,
            orders: 10,
            _pad: 0,
        };

        let mut stream = Vec::new();
        // 5 identical heartbeats with advancing timestamps
        for i in 0..5_u64 {
            let mut t = base;
            t.exchange_ts_ns += i as i64 * 100_000_000;
            t.recv_ts_ns = t.exchange_ts_ns + 1_000_000;
            t.agg_out_ts_ns = t.recv_ts_ns + 200_000;
            t.seq_no = i + 1;
            stream.push(t);
        }
        // Trade/volume change breaks the run immediately
        let mut trade = stream[4];
        trade.exchange_ts_ns += 100_000_000;
        trade.recv_ts_ns = trade.exchange_ts_ns + 1_000_000;
        trade.agg_out_ts_ns = trade.recv_ts_ns + 200_000;
        trade.volume += 75;
        trade.ltq = 75;
        trade.seq_no = 6;
        stream.push(trade);
        // 3 identical post-trade ticks
        for j in 1..=3_u64 {
            let mut t = trade;
            t.exchange_ts_ns += j as i64 * 100_000_000;
            t.recv_ts_ns = t.exchange_ts_ns + 1_000_000;
            t.agg_out_ts_ns = t.recv_ts_ns + 200_000;
            t.seq_no = 6 + j;
            stream.push(t);
        }

        let runs = DeltaTickDedup::encode(&stream);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].repeat_count, 5);
        assert_eq!(runs[1].repeat_count, 4);
        assert_eq!(runs[0].first_ts_ns, stream[0].exchange_ts_ns);
        assert_eq!(runs[0].last_ts_ns, stream[4].exchange_ts_ns);

        let decoded = DeltaTickDedup::decode(&runs);
        assert_eq!(decoded, stream, "DeltaTickDedup must be 100% bit-exact");
    }
}
