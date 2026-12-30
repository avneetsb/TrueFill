//! Multi-broker L5 market-data aggregator (`tf-p1-f5-t3`):
//! - `50 ms` cross-broker deduplication keeping lowest `exchange_ts_ns` (or highest broker health score)
//! - Quality flags (`FLAG_CROSSED`, `FLAG_OUTLIER`, `FLAG_PARTIAL_L5`, `FLAG_CLOCK_SKEW`)
//! - Monotonic per-instrument `seq_no` assignment and `> 2 s` broker silence health decay
//! - Deterministic `BACKFILL_SYNTH (3)` gap synthesis via `tf-black76` SVI + `ChaCha8Rng`
//!   seeded from BLAKE3, strictly never overwriting `LIVE_REAL (1)` or `HIST_REAL (2)`.

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use std::collections::HashMap;
use tf_black76::{SviParams, black76_price_f64};
use tf_core::broker::BrokerId;
use tf_core::instrument::InstrumentKey;
use tf_core::market_data::{
    DepthLevel, FLAG_CLOCK_SKEW, FLAG_CROSSED, FLAG_OUTLIER, FLAG_PARTIAL_L5, Provenance, TickL5,
};

/// Cross-broker duplicate suppression window (`50 ms` in nanoseconds).
pub const DEDUP_WINDOW_NS: i64 = 50_000_000;
/// Maximum allowed clock skew between `exchange_ts_ns` and `recv_ts_ns` (`1_000 ms`).
pub const MAX_CLOCK_SKEW_NS: i64 = 1_000_000_000;
/// Silence threshold after which a broker's health score decays (`2_000 ms`).
pub const STALE_SILENCE_THRESHOLD_NS: i64 = 2_000_000_000;
/// Default outlier jump threshold (`1_000 bps = 10%` single-tick jump vs previous valid LTP).
pub const OUTLIER_JUMP_BPS: i128 = 1_000;

/// Inputs required to synthesize arbitrage-free `BACKFILL_SYNTH (3)` L5 ticks for an all-broker gap.
#[derive(Debug, Clone, Copy)]
pub struct SynthBackfillSpec {
    /// Target option or futures instrument key.
    pub instrument_key: InstrumentKey,
    /// Gap start timestamp (UTC ns, inclusive).
    pub gap_start_ns: i64,
    /// Gap end timestamp (UTC ns, inclusive).
    pub gap_end_ns: i64,
    /// Step cadence in nanoseconds (e.g. `1_000_000_000` for 1 s).
    pub step_ns: i64,
    /// Underlying forward price `F` in INR.
    pub forward: f64,
    /// Option strike `K` in INR.
    pub strike: f64,
    /// Time to expiry in years `T`.
    pub time_years: f64,
    /// Risk-free rate `r` (e.g. `0.068`).
    pub rate: f64,
    /// `true` for Call (`CE`), `false` for Put (`PE`).
    pub is_call: bool,
    /// Arbitrage-free calibrated Gatheral SVI smile parameters.
    pub svi: SviParams,
    /// Tick size in `1e-4` INR (`500` = `₹0.05`).
    pub tick_size_1e4: i64,
}

/// Decision returned by [`MultiBrokerL5Aggregator::ingest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub enum AggregatorDecision {
    /// Tick accepted, quality-annotated, and stamped with monotonic `seq_no`.
    Accepted(TickL5),
    /// Identical tick suppressed within the `50 ms` cross-broker dedup window.
    Deduplicated,
    /// Candidate dropped because an equal/higher provenance rank already occupies that timestamp.
    LowerProvenanceIgnored,
}

#[derive(Debug, Clone)]
struct DedupKey {
    ltp: i64,
    volume: u64,
    oi: u64,
    best_bid: i64,
    best_ask: i64,
}

#[derive(Debug, Clone)]
struct InstrumentState {
    next_seq_no: u64,
    last_valid_ltp: i64,
    last_exchange_ts_ns: i64,
    last_provenance: u8,
    last_broker: u8,
    last_dedup: Option<(DedupKey, i64)>,
}

/// Consolidated multi-broker L5 tick deduplicator, failover tracker, and `BACKFILL_SYNTH` generator.
#[derive(Debug, Default)]
pub struct MultiBrokerL5Aggregator {
    instruments: HashMap<InstrumentKey, InstrumentState>,
    broker_health: HashMap<u8, u16>, // scaled 0..=10_000 (10_000 = 100.00%)
    broker_last_seen_ns: HashMap<u8, i64>,
}

impl MultiBrokerL5Aggregator {
    /// Construct a new aggregator with full initial health (`10_000` = `100.0%`) for Dhan, Zerodha, Fyers.
    #[must_use]
    pub fn new() -> Self {
        let mut broker_health = HashMap::new();
        broker_health.insert(BrokerId::Dhan as u8, 10_000);
        broker_health.insert(BrokerId::Zerodha as u8, 10_000);
        broker_health.insert(BrokerId::Fyers as u8, 10_000);
        Self {
            instruments: HashMap::new(),
            broker_health,
            broker_last_seen_ns: HashMap::new(),
        }
    }

    /// Set a broker's health score (`0..=10_000`).
    pub fn set_broker_health(&mut self, broker: BrokerId, score_bps: u16) {
        self.broker_health
            .insert(broker as u8, score_bps.min(10_000));
    }

    /// Read a broker's current health score (`0..=10_000`).
    #[must_use]
    pub fn broker_health(&self, broker: BrokerId) -> u16 {
        self.broker_health
            .get(&(broker as u8))
            .copied()
            .unwrap_or(5_000)
    }

    /// Decay health scores for brokers silent longer than `STALE_SILENCE_THRESHOLD_NS` (`2 s`).
    pub fn evaluate_stale_brokers(&mut self, now_ns: i64) -> Vec<BrokerId> {
        let mut decayed = Vec::new();
        for (&broker_byte, &last_ns) in &self.broker_last_seen_ns {
            if now_ns.saturating_sub(last_ns) > STALE_SILENCE_THRESHOLD_NS {
                let entry = self.broker_health.entry(broker_byte).or_insert(10_000);
                *entry = entry.saturating_sub(2_000);
                if let Ok(b) = BrokerId::try_from(broker_byte) {
                    decayed.push(b);
                }
            }
        }
        decayed
    }

    /// Ingest a decoded [`TickL5`], applying provenance ranking, `50 ms` cross-broker dedup,
    /// quality flags, and monotonic per-instrument `seq_no`.
    pub fn ingest(&mut self, mut tick: TickL5, now_ns: i64) -> AggregatorDecision {
        self.broker_last_seen_ns.insert(tick.broker_id, now_ns);
        let key = InstrumentKey(tick.instrument_key);
        let incoming_health = self
            .broker_health
            .get(&tick.broker_id)
            .copied()
            .unwrap_or(5_000);

        // Enforce canonical provenance ranking: LIVE_REAL (1) > HIST_REAL (2) > BACKFILL_SYNTH (3) > FULL_SYNTH (4).
        if let Some(st) = self.instruments.get(&key) {
            if tick.provenance > st.last_provenance && tick.exchange_ts_ns <= st.last_exchange_ts_ns
            {
                return AggregatorDecision::LowerProvenanceIgnored;
            }
            if let Some((ref prev_key, prev_exch_ts)) = st.last_dedup {
                let same_snapshot = prev_key.ltp == tick.ltp
                    && prev_key.volume == tick.volume
                    && prev_key.oi == tick.oi
                    && prev_key.best_bid == tick.bids[0].price
                    && prev_key.best_ask == tick.asks[0].price;
                let within_50ms = (tick.exchange_ts_ns - prev_exch_ts).abs() <= DEDUP_WINDOW_NS;
                if same_snapshot && within_50ms {
                    let prev_health = self
                        .broker_health
                        .get(&st.last_broker)
                        .copied()
                        .unwrap_or(5_000);
                    // Suppress unless strictly earlier exchange_ts or tie with healthier broker.
                    let strictly_better = tick.exchange_ts_ns < prev_exch_ts
                        || (tick.exchange_ts_ns == prev_exch_ts && incoming_health > prev_health);
                    if !strictly_better {
                        return AggregatorDecision::Deduplicated;
                    }
                }
            }
        }

        // Annotate quality flags (`CROSSED`, `OUTLIER`, `PARTIAL_L5`, `CLOCK_SKEW`).
        let mut flags =
            tick.flags & !(FLAG_CROSSED | FLAG_OUTLIER | FLAG_PARTIAL_L5 | FLAG_CLOCK_SKEW);
        if tick.bids[0].price > 0
            && tick.asks[0].price > 0
            && tick.bids[0].price >= tick.asks[0].price
        {
            flags |= FLAG_CROSSED;
        }
        let b_pop = tick
            .bids
            .iter()
            .filter(|l| l.price > 0 && l.qty > 0)
            .count();
        let a_pop = tick
            .asks
            .iter()
            .filter(|l| l.price > 0 && l.qty > 0)
            .count();
        if b_pop < 5 || a_pop < 5 {
            flags |= FLAG_PARTIAL_L5;
        }
        if (tick.recv_ts_ns - tick.exchange_ts_ns).abs() > MAX_CLOCK_SKEW_NS {
            flags |= FLAG_CLOCK_SKEW;
        }
        if let Some(st) = self.instruments.get(&key)
            && st.last_valid_ltp > 0
        {
            let diff = (i128::from(tick.ltp) - i128::from(st.last_valid_ltp)).abs();
            let jump_bps = diff.saturating_mul(10_000) / i128::from(st.last_valid_ltp);
            if jump_bps > OUTLIER_JUMP_BPS {
                flags |= FLAG_OUTLIER;
            }
        }
        tick.flags = flags;
        tick.agg_out_ts_ns = now_ns.max(tick.recv_ts_ns);

        let entry = self
            .instruments
            .entry(key)
            .or_insert_with(|| InstrumentState {
                next_seq_no: 1,
                last_valid_ltp: tick.ltp,
                last_exchange_ts_ns: tick.exchange_ts_ns,
                last_provenance: tick.provenance,
                last_broker: tick.broker_id,
                last_dedup: None,
            });

        tick.seq_no = entry.next_seq_no;
        entry.next_seq_no = entry.next_seq_no.saturating_add(1);
        if (flags & FLAG_OUTLIER) == 0 && tick.ltp > 0 {
            entry.last_valid_ltp = tick.ltp;
        }
        if tick.exchange_ts_ns >= entry.last_exchange_ts_ns {
            entry.last_exchange_ts_ns = tick.exchange_ts_ns;
            entry.last_provenance = tick.provenance;
        }
        entry.last_broker = tick.broker_id;
        entry.last_dedup = Some((
            DedupKey {
                ltp: tick.ltp,
                volume: tick.volume,
                oi: tick.oi,
                best_bid: tick.bids[0].price,
                best_ask: tick.asks[0].price,
            },
            tick.exchange_ts_ns,
        ));

        AggregatorDecision::Accepted(tick)
    }

    /// Synthesize deterministic arbitrage-free `BACKFILL_SYNTH (3)` L5 ticks via `tf-black76` SVI
    /// across `[gap_start_ns, gap_end_ns]`, skipping any timestamp already covered by a real tick.
    pub fn synthesize_backfill_gap(
        &mut self,
        spec: &SynthBackfillSpec,
    ) -> Result<Vec<TickL5>, tf_black76::SviError> {
        spec.svi.validate()?;
        let step = spec.step_ns.max(1_000_000);
        let tick_sz = spec.tick_size_1e4.max(1);

        // Deterministic ChaCha8Rng seeded from BLAKE3("TF_BRIDGE_V1\0" || inst_key || start || end).
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"TF_BRIDGE_V1\0");
        hasher.update(&spec.instrument_key.0.to_le_bytes());
        hasher.update(&spec.gap_start_ns.to_le_bytes());
        hasher.update(&spec.gap_end_ns.to_le_bytes());
        let seed_bytes = *hasher.finalize().as_bytes();
        let mut rng = ChaCha8Rng::from_seed(seed_bytes);

        let k_log = (spec.strike / spec.forward).ln();
        let sigma = spec
            .svi
            .implied_vol(k_log, spec.time_years)
            .clamp(0.01, 4.0);
        let theo = black76_price_f64(
            spec.forward,
            spec.strike,
            spec.time_years,
            spec.rate,
            sigma,
            spec.is_call,
        );
        let base_price_1e4 = ((theo * 10_000.0).round() as i64).max(tick_sz);

        let mut out = Vec::new();
        let mut ts = spec.gap_start_ns;
        while ts <= spec.gap_end_ns {
            let jitter_ticks = i64::from((rng.next_u32() % 3) as i32 - 1);
            let raw_ltp = (base_price_1e4 + jitter_ticks * tick_sz).max(tick_sz);
            let snapped_ltp = (raw_ltp / tick_sz) * tick_sz;

            let mut bids = [DepthLevel::default(); 5];
            let mut asks = [DepthLevel::default(); 5];
            for i in 0..5 {
                let offset = (i as i64 + 1) * tick_sz;
                bids[i] = DepthLevel {
                    price: (snapped_ltp - offset).max(tick_sz),
                    qty: 50 * (i as u32 + 1),
                    orders: 2 + i as u16,
                    _pad: 0,
                };
                asks[i] = DepthLevel {
                    price: snapped_ltp + offset,
                    qty: 50 * (i as u32 + 1),
                    orders: 2 + i as u16,
                    _pad: 0,
                };
            }

            let candidate = TickL5 {
                instrument_key: spec.instrument_key.0,
                exchange_ts_ns: ts,
                recv_ts_ns: ts,
                agg_out_ts_ns: ts,
                ltp: snapped_ltp,
                atp: snapped_ltp,
                volume: 0,
                oi: 0,
                ltq: 50,
                total_buy_qty: 750,
                total_sell_qty: 750,
                flags: 0,
                broker_id: BrokerId::Sim as u8,
                provenance: Provenance::BackfillSynth as u8,
                seq_no: 0,
                _reserved: [0u8; 8],
                bids,
                asks,
            };

            if let AggregatorDecision::Accepted(accepted) = self.ingest(candidate, ts) {
                out.push(accepted);
            }
            ts = ts.saturating_add(step);
        }

        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tick(broker: BrokerId, key: u64, exch_ts: i64, recv_ts: i64, ltp: i64) -> TickL5 {
        let mut bids = [DepthLevel::default(); 5];
        let mut asks = [DepthLevel::default(); 5];
        for i in 0..5 {
            bids[i] = DepthLevel {
                price: ltp - 500 * (i as i64 + 1),
                qty: 100,
                orders: 2,
                _pad: 0,
            };
            asks[i] = DepthLevel {
                price: ltp + 500 * (i as i64 + 1),
                qty: 100,
                orders: 2,
                _pad: 0,
            };
        }
        TickL5 {
            instrument_key: key,
            exchange_ts_ns: exch_ts,
            recv_ts_ns: recv_ts,
            agg_out_ts_ns: recv_ts,
            ltp,
            atp: ltp,
            volume: 10_000,
            oi: 50_000,
            ltq: 75,
            total_buy_qty: 500,
            total_sell_qty: 500,
            flags: 0,
            broker_id: broker as u8,
            provenance: Provenance::LiveReal as u8,
            seq_no: 0,
            _reserved: [0u8; 8],
            bids,
            asks,
        }
    }

    #[test]
    fn dedup_50ms_failover_and_backfill_synth() {
        let mut agg = MultiBrokerL5Aggregator::new();
        let t0 = 1_735_000_000_000_000_000_i64;

        // 1. Dhan tick accepted with seq_no = 1; identical Zerodha tick 20 ms later deduplicated.
        let t_dhan = sample_tick(BrokerId::Dhan, 777, t0, t0 + 5_000_000, 1_960_000);
        let r1 = agg.ingest(t_dhan, t0 + 6_000_000);
        let a1 = match r1 {
            AggregatorDecision::Accepted(t) => t,
            other => {
                assert!(
                    matches!(other, AggregatorDecision::Accepted(_)),
                    "expected accepted"
                );
                return;
            }
        };
        assert_eq!(a1.seq_no, 1);
        assert_eq!(a1.flags, 0);

        let t_zerodha_dup = sample_tick(
            BrokerId::Zerodha,
            777,
            t0 + 20_000_000,
            t0 + 25_000_000,
            1_960_000,
        );
        assert_eq!(
            agg.ingest(t_zerodha_dup, t0 + 26_000_000),
            AggregatorDecision::Deduplicated
        );

        // 2. Zerodha stays active at t0 + 2.4 s while Dhan is silent > 2 s -> Dhan decays!
        let fresh_z = sample_tick(
            BrokerId::Zerodha,
            777,
            t0 + 2_400_000_000,
            t0 + 2_401_000_000,
            1_961_000,
        );
        assert!(matches!(
            agg.ingest(fresh_z, t0 + 2_402_000_000),
            AggregatorDecision::Accepted(_)
        ));
        let decayed = agg.evaluate_stale_brokers(t0 + 2_500_000_000);
        assert!(decayed.contains(&BrokerId::Dhan));
        assert!(!decayed.contains(&BrokerId::Zerodha));
        assert!(agg.broker_health(BrokerId::Dhan) < agg.broker_health(BrokerId::Zerodha));

        // 3. Outlier & clock-skew flags set cleanly on anomalous tick.
        let outlier = sample_tick(
            BrokerId::Zerodha,
            777,
            t0 + 2_600_000_000,
            t0 + 5_000_000_000,
            2_500_000, // > 10% jump
        );
        let a2 = match agg.ingest(outlier, t0 + 5_000_000_000) {
            AggregatorDecision::Accepted(t) => t,
            other => {
                assert!(
                    matches!(other, AggregatorDecision::Accepted(_)),
                    "expected flagged accept"
                );
                return;
            }
        };
        assert_eq!(a2.seq_no, 3);
        assert_ne!(a2.flags & FLAG_OUTLIER, 0);
        assert_ne!(a2.flags & FLAG_CLOCK_SKEW, 0);

        // 4. BACKFILL_SYNTH NEVER overwrites existing LIVE_REAL timestamp (t0), and synthesizes
        // future gap timestamps with Provenance::BackfillSynth (3).
        let synth_past = SynthBackfillSpec {
            instrument_key: InstrumentKey(777),
            gap_start_ns: t0,
            gap_end_ns: t0,
            step_ns: 1_000_000_000,
            forward: 24_500.0,
            strike: 24_500.0,
            time_years: 7.0 / 365.0,
            rate: 0.068,
            is_call: true,
            svi: SviParams {
                a: 0.00038,
                b: 0.012,
                rho: -0.35,
                m: 0.005,
                sigma: 0.04,
            },
            tick_size_1e4: 500,
        };
        let blocked = agg.synthesize_backfill_gap(&synth_past).expect("svi valid");
        assert!(
            blocked.is_empty(),
            "BACKFILL_SYNTH must never overwrite existing LIVE_REAL"
        );

        let synth_future = SynthBackfillSpec {
            gap_start_ns: t0 + 10_000_000_000,
            gap_end_ns: t0 + 12_000_000_000,
            ..synth_past
        };
        let generated = agg
            .synthesize_backfill_gap(&synth_future)
            .expect("future backfill");
        assert_eq!(generated.len(), 3);
        for tick in &generated {
            assert_eq!(tick.provenance, Provenance::BackfillSynth as u8);
            assert!(tick.ltp > 0);
            assert_eq!(tick.flags & FLAG_CROSSED, 0);
        }
    }
}
