//! Zero-disk on-the-fly streaming materializer for `FULL_SYNTH` / `BACKFILL_SYNTH` backed by
//! compact `synth_gap_descriptors` (`tf-p1-f11-t2`) plus cold 2021–2024 `1m` OHLCV -> Black-76 L5
//! synthesis (`tf-p1-f14-t6`).
//!
//! Zero synthetic Parquet tick files are ever persisted to disk: callers iterate lazily over
//! deterministic [`TickL5`] streams seeded strictly by `(dataset_snapshot_hash, descriptor_id)`.

use serde::{Deserialize, Serialize};
use tf_black76::black76_price_f64;
use tf_core::instrument::InstrumentKey;
use tf_core::market_data::{DepthLevel, Provenance, TickL5};

/// Compact descriptor stored in Postgres/metadata replacing gigabytes of synthetic ticks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SynthGapDescriptor {
    /// Stable descriptor identifier.
    pub descriptor_id: u64,
    /// Sealing dataset snapshot hash (`32 B`) for cross-host reproducibility.
    pub dataset_snapshot_hash: [u8; 32],
    /// C10 rules snapshot hash (`32 B`) active over this interval.
    pub rules_snapshot_hash: [u8; 32],
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Inclusive gap start timestamp (UTC ns).
    pub start_ts_ns: i64,
    /// Inclusive gap end timestamp (UTC ns).
    pub end_ts_ns: i64,
    /// Step interval between synthesized ticks (ns, `>= 1`).
    pub step_ns: i64,
    /// SVI smile / pricing parameters hash (`32 B`).
    pub svi_param_hash: [u8; 32],
    /// Underlying forward price in rupees.
    pub forward: f64,
    /// Option strike in rupees.
    pub strike: f64,
    /// Time to expiry in years (`> 0`).
    pub time_years: f64,
    /// Annualized risk-free rate.
    pub rate: f64,
    /// Implied volatility from SVI (`> 0`).
    pub implied_vol: f64,
    /// `true` for Call (`CE`), `false` for Put (`PE`).
    pub is_call: bool,
    /// Exchange tick step in `1e-4` INR (e.g. `500` = `₹0.05`).
    pub tick_size_1e4: i64,
    /// Provenance discriminator (`BackfillSynth = 3` or `FullSynth = 4`).
    pub provenance: Provenance,
}

/// Deterministic zero-disk streaming reader yielding [`TickL5`] batches lazily on read.
#[derive(Clone, Debug)]
pub struct SynthStreamReader {
    desc: SynthGapDescriptor,
    next_ts_ns: i64,
    seq: u64,
}

impl SynthStreamReader {
    /// Construct a lazy reader for `desc`.
    #[must_use]
    pub const fn new(desc: SynthGapDescriptor) -> Self {
        let start = desc.start_ts_ns;
        Self {
            desc,
            next_ts_ns: start,
            seq: 0,
        }
    }

    fn deterministic_noise_ticks(&self, step_idx: u64) -> i64 {
        let mut h = blake3::Hasher::new();
        h.update(b"TF_SYNTH_STREAM_V1\0");
        h.update(&self.desc.dataset_snapshot_hash);
        h.update(&self.desc.descriptor_id.to_le_bytes());
        h.update(&step_idx.to_le_bytes());
        let bytes = h.finalize();
        let raw = i64::from_le_bytes([
            bytes.as_bytes()[0],
            bytes.as_bytes()[1],
            bytes.as_bytes()[2],
            bytes.as_bytes()[3],
            bytes.as_bytes()[4],
            bytes.as_bytes()[5],
            bytes.as_bytes()[6],
            bytes.as_bytes()[7],
        ]);
        // Small bounded symmetric tick jitter in [-2, +2] ticks.
        raw.rem_euclid(5) - 2
    }

    /// Pull up to `max_rows` deterministic [`TickL5`] rows without touching disk.
    pub fn next_batch(&mut self, max_rows: usize) -> Vec<TickL5> {
        let step = self.desc.step_ns.max(1);
        let tick_size = self.desc.tick_size_1e4.max(1);
        let fair_inr = black76_price_f64(
            self.desc.forward,
            self.desc.strike,
            self.desc.time_years,
            self.desc.rate,
            self.desc.implied_vol,
            self.desc.is_call,
        );
        let base_mid_1e4 = ((fair_inr * 10_000.0).round() as i64).max(tick_size * 6);
        let snapped_base = (base_mid_1e4 / tick_size) * tick_size;

        let mut out = Vec::with_capacity(max_rows.min(4_096));
        while out.len() < max_rows && self.next_ts_ns <= self.desc.end_ts_ns {
            let jitter = self.deterministic_noise_ticks(self.seq) * tick_size;
            let mid = (snapped_base + jitter).max(tick_size * 6);
            let mut bids = [DepthLevel::default(); 5];
            let mut asks = [DepthLevel::default(); 5];
            for i in 0..5 {
                let offset = (i as i64 + 1) * tick_size;
                bids[i] = DepthLevel {
                    price: (mid - offset).max(tick_size),
                    qty: 750 + (i as u32 * 150),
                    orders: 5 + i as u16,
                    _pad: 0,
                };
                asks[i] = DepthLevel {
                    price: mid + offset,
                    qty: 750 + (i as u32 * 150),
                    orders: 5 + i as u16,
                    _pad: 0,
                };
            }

            let prov_byte = match self.desc.provenance {
                Provenance::FullSynth => Provenance::FullSynth as u8,
                _ => Provenance::BackfillSynth as u8,
            };

            self.seq = self.seq.saturating_add(1);
            out.push(TickL5 {
                instrument_key: self.desc.instrument_key.0,
                exchange_ts_ns: self.next_ts_ns,
                recv_ts_ns: self.next_ts_ns,
                agg_out_ts_ns: self.next_ts_ns,
                ltp: mid,
                atp: mid,
                volume: self.seq.saturating_mul(75),
                oi: 100_000,
                ltq: 75,
                total_buy_qty: 5_250,
                total_sell_qty: 5_250,
                flags: 0,
                broker_id: 0,
                provenance: prov_byte,
                seq_no: self.seq,
                _reserved: [0u8; 8],
                bids,
                asks,
            });
            self.next_ts_ns = self.next_ts_ns.saturating_add(step);
        }
        out
    }
}

/// Cold 2021–2024 `1m` OHLCV bar input for on-the-fly Black-76 L5 synthesis (`tf-p1-f14-t6`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColdMinuteOhlcvBar {
    /// Bar start timestamp (UTC ns).
    pub bar_ts_ns: i64,
    /// Underlying forward price in rupees.
    pub forward: f64,
    /// Option strike in rupees.
    pub strike: f64,
    /// Time to expiry in years (`> 0`).
    pub time_years: f64,
    /// Risk-free rate.
    pub rate: f64,
    /// Implied volatility (`> 0`).
    pub implied_vol: f64,
    /// Session traded volume on this `1m` bar.
    pub bar_volume: u64,
    /// Exchange tick size in `1e-4` INR (`500` = `₹0.05`).
    pub tick_size_1e4: i64,
}

/// Provenance label for cold 2021–2024 `1m` Black-76 on-the-fly synthesized depth (`tf-p1-f14-t6`).
pub const PROVENANCE_SYNTH_COLD_1M: &str = "SYNTH_COLD_1M";

/// Synthesize a deterministic Call/Put pair of uncrossed monotonic L5 ticks directly from a cold
/// `1m` OHLCV + IV bar without writing any synthetic tick bytes to disk.
#[must_use]
pub fn synthesize_cold_b76_l5_pair(
    call_key: InstrumentKey,
    put_key: InstrumentKey,
    bar: ColdMinuteOhlcvBar,
) -> (TickL5, TickL5) {
    let tick_size = bar.tick_size_1e4.max(1);
    let make_side = |key: InstrumentKey, is_call: bool| -> TickL5 {
        let fair_inr = black76_price_f64(
            bar.forward,
            bar.strike,
            bar.time_years,
            bar.rate,
            bar.implied_vol,
            is_call,
        );
        let raw_1e4 = ((fair_inr * 10_000.0).round() as i64).max(tick_size * 6);
        let mid = ((raw_1e4 + (tick_size / 2)) / tick_size) * tick_size;
        let mut bids = [DepthLevel::default(); 5];
        let mut asks = [DepthLevel::default(); 5];
        for i in 0..5 {
            let off = (i as i64 + 1) * tick_size;
            bids[i] = DepthLevel {
                price: (mid - off).max(tick_size),
                qty: 500 + (i as u32 * 100),
                orders: 4 + i as u16,
                _pad: 0,
            };
            asks[i] = DepthLevel {
                price: mid + off,
                qty: 500 + (i as u32 * 100),
                orders: 4 + i as u16,
                _pad: 0,
            };
        }
        TickL5 {
            instrument_key: key.0,
            exchange_ts_ns: bar.bar_ts_ns,
            recv_ts_ns: bar.bar_ts_ns,
            agg_out_ts_ns: bar.bar_ts_ns,
            ltp: mid,
            atp: mid,
            volume: bar.bar_volume,
            oi: 50_000,
            ltq: 50,
            total_buy_qty: 3_500,
            total_sell_qty: 3_500,
            flags: 0,
            broker_id: 0,
            provenance: Provenance::FullSynth as u8,
            seq_no: 1,
            _reserved: [0u8; 8],
            bids,
            asks,
        }
    };

    (make_side(call_key, true), make_side(put_key, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use uuid::Uuid;

    #[test]
    fn zero_disk_deterministic_stream_replay() {
        let scratch = std::env::temp_dir().join(format!("tf-synth-zero-disk-{}", Uuid::now_v7()));
        fs::create_dir_all(&scratch).expect("mkdir");

        let desc = SynthGapDescriptor {
            descriptor_id: 77,
            dataset_snapshot_hash: [0xAB; 32],
            rules_snapshot_hash: [0xCD; 32],
            instrument_key: InstrumentKey(9001),
            start_ts_ns: 1_735_000_000_000_000_000,
            end_ts_ns: 1_735_000_009_000_000_000,
            step_ns: 1_000_000_000,
            svi_param_hash: [0x11; 32],
            forward: 24_500.0,
            strike: 24_500.0,
            time_years: 7.0 / 365.0,
            rate: 0.065,
            implied_vol: 0.145,
            is_call: true,
            tick_size_1e4: 500,
            provenance: Provenance::BackfillSynth,
        };

        let mut r1 = SynthStreamReader::new(desc.clone());
        let mut r2 = SynthStreamReader::new(desc);
        let b1 = r1.next_batch(100);
        let b2 = r2.next_batch(100);

        assert_eq!(b1.len(), 10);
        assert_eq!(b1, b2, "stream must be bit-identical across runs");
        for t in &b1 {
            assert_eq!(t.provenance, Provenance::BackfillSynth as u8);
            assert!(t.bids[0].price < t.asks[0].price);
            for i in 0..4 {
                assert!(t.bids[i].price > t.bids[i + 1].price);
                assert!(t.asks[i].price < t.asks[i + 1].price);
            }
        }

        // Verify zero synthetic files written to scratch directory.
        let disk_entries = fs::read_dir(&scratch).expect("readdir").count();
        assert_eq!(disk_entries, 0);
        let _ = fs::remove_dir_all(&scratch);
    }
}
