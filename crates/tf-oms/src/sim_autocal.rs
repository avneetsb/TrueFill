//! Loop 1 Sim-to-Paper-to-Live Auto-Calibrator (`tf-p3-f9-t4`, `ARCH-01` pure deterministic).
//!
//! Compares simulated L5 fills against Paper and Live fills across matched `(symbol_bucket,
//! time_bucket)` cohorts, computing bounded weekly parameter updates (`<= 15%` max shift per
//! week) with two-sample Kolmogorov-Smirnov (`KS`) diagnostics, before/after BLAKE3 provenance,
//! and a C12 `P2` drift digest. Halts auto-apply when live fills `< 30`, falling back cleanly
//! to the conservative `1.5×` slippage floor.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::simulator::book_walk::BookWalkParams;

/// Minimum matched live fills required before emitting a bounded weekly calibration step (`30`).
pub const MIN_LOOP1_LIVE_FILLS: usize = 30;
/// Maximum allowed relative weekly parameter shift (`<= 15%` = `0.15`).
pub const MAX_WEEKLY_PARAM_SHIFT: f64 = 0.15;
/// Conservative fallback multiplier when live fill samples `< 30` (`1.5×`).
pub const CONSERVATIVE_FALLBACK_MULT: f64 = 1.5;

/// Execution venue / fidelity lane of an observed fill sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FillLane {
    /// Offline C02 L5 simulator fill.
    Sim,
    /// C02 Paper-mode fill against live market feeds.
    Paper,
    /// Real-money broker execution fill.
    Live,
}

/// Matched fill observation in exact integer bps / ms.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchedFillObservation {
    /// Symbol/liquidity bucket (e.g. `"NIFTY_OPT_ATM"`, `"RELIANCE_EQ"`).
    pub symbol_bucket: String,
    /// Intraday time bucket (e.g. `"0915_1000"`, `"1430_1515"`).
    pub time_bucket: String,
    /// Execution lane (`Sim`, `Paper`, `Live`).
    pub lane: FillLane,
    /// Realized signed slippage in integer basis points.
    pub slippage_bps: i32,
    /// Observed passive queue-fill probability in basis points (`0..=10_000`).
    pub queue_fill_prob_bps: u16,
    /// Observed partial-fill rate in basis points (`0..=10_000`).
    pub partial_fill_rate_bps: u16,
    /// Observed broker round-trip time in milliseconds.
    pub rtt_ms: u32,
}

/// Per-bucket matched cohort summary (`Sim` vs `Paper` vs `Live`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BucketDriftSummary {
    /// Symbol bucket key.
    pub symbol_bucket: String,
    /// Intraday time bucket key.
    pub time_bucket: String,
    /// Simulated fill count.
    pub sim_count: usize,
    /// Paper fill count.
    pub paper_count: usize,
    /// Live fill count.
    pub live_count: usize,
    /// Median `Live - Sim` slippage delta in integer bps.
    pub live_minus_sim_median_bps: i32,
    /// Median live RTT in ms.
    pub live_median_rtt_ms: u32,
}

/// Status of a weekly Loop 1 calibration run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Loop1CalibrationStatus {
    /// `>= 30` live fills: bounded `<= 15%` human-reviewable update targeting `oms_sim_calibration`.
    PendingReviewBoundedUpdate,
    /// `< 30` live fills: auto-apply halted; conservative `1.5×` slippage floor applied.
    ConservativeFloor15x,
}

/// Complete Loop 1 weekly auto-calibration report targeting `oms_sim_calibration` & C12 `P2` digest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Loop1CalibrationReport {
    /// Calibration disposition (`PENDING_REVIEW_BOUNDED_UPDATE` or `CONSERVATIVE_FLOOR_15X`).
    pub status: Loop1CalibrationStatus,
    /// Baseline parameters before calibration.
    pub before_params: BookWalkParams,
    /// Proposed bounded parameters (`<= 15%` weekly shift, or conservative `1.5×` floor).
    pub after_params: BookWalkParams,
    /// Canonical BLAKE3 hex digest of `before_params`.
    pub before_blake3_hex: String,
    /// Canonical BLAKE3 hex digest of `after_params`.
    pub after_blake3_hex: String,
    /// Total matched live fills evaluated.
    pub live_fill_count: usize,
    /// Overall median `Live - Sim` slippage drift in integer bps.
    pub sim_vs_live_median_delta_bps: i32,
    /// Two-sample Kolmogorov-Smirnov (`KS`) distance `D in [0, 1]` between Sim & Live slippage.
    pub ks_statistic: f64,
    /// Asymptotic KS goodness-of-fit p-value `in [0, 1]`.
    pub ks_pvalue: f64,
    /// Per `(symbol_bucket, time_bucket)` drift summaries (`BTreeMap`-ordered).
    pub buckets: Vec<BucketDriftSummary>,
    /// Human-readable C12 `P2` digest notification message.
    pub c12_p2_digest: String,
}

fn median_i32(vals: &[i32]) -> i32 {
    if vals.is_empty() {
        return 0;
    }
    let mut s = vals.to_vec();
    s.sort_unstable();
    let mid = s.len() / 2;
    if s.len() % 2 == 1 {
        s[mid]
    } else {
        (i64::from(s[mid - 1]) + i64::from(s[mid])) as i32 / 2
    }
}

fn median_u32(vals: &[u32]) -> u32 {
    if vals.is_empty() {
        return 0;
    }
    let mut s = vals.to_vec();
    s.sort_unstable();
    s[s.len() / 2]
}

/// Exact deterministic two-sample Kolmogorov-Smirnov statistic `D` and asymptotic p-value.
#[must_use]
pub fn two_sample_ks_i32(sample_a: &[i32], sample_b: &[i32]) -> (f64, f64) {
    if sample_a.is_empty() || sample_b.is_empty() {
        return (0.0, 1.0);
    }
    let mut a = sample_a.to_vec();
    let mut b = sample_b.to_vec();
    a.sort_unstable();
    b.sort_unstable();

    let na = a.len() as f64;
    let nb = b.len() as f64;
    let mut ia = 0usize;
    let mut ib = 0usize;
    let mut d_max = 0.0_f64;

    while ia < a.len() && ib < b.len() {
        let val = a[ia].min(b[ib]);
        while ia < a.len() && a[ia] == val {
            ia += 1;
        }
        while ib < b.len() && b[ib] == val {
            ib += 1;
        }
        let diff = ((ia as f64) / na - (ib as f64) / nb).abs();
        if diff > d_max {
            d_max = diff;
        }
    }

    let n_eff = (na * nb) / (na + nb);
    let en = n_eff.sqrt();
    let lambda = (en + 0.12 + 0.11 / en.max(1e-6)) * d_max;
    // Standard Kolmogorov tail approximation: 2 * sum_{k=1..6} (-1)^{k-1} exp(-2 k^2 lambda^2)
    let mut p_val = 0.0;
    if lambda <= 1e-9 {
        p_val = 1.0;
    } else {
        for k in 1..=6 {
            let kf = f64::from(k);
            let term = (-2.0 * kf * kf * lambda * lambda).exp();
            if k % 2 == 1 {
                p_val += 2.0 * term;
            } else {
                p_val -= 2.0 * term;
            }
        }
    }
    (d_max.clamp(0.0, 1.0), p_val.clamp(0.0, 1.0))
}

fn clamp_weekly_15pct(current: f64, raw_next: f64, min_bound: f64, max_bound: f64) -> f64 {
    let lo = current * (1.0 - MAX_WEEKLY_PARAM_SHIFT);
    let hi = current * (1.0 + MAX_WEEKLY_PARAM_SHIFT);
    raw_next.clamp(lo, hi).clamp(min_bound, max_bound)
}

fn params_digest_hex(p: &BookWalkParams) -> String {
    let json = serde_json::to_string(p).unwrap_or_default();
    blake3::hash(json.as_bytes()).to_hex().to_string()
}

#[derive(Default)]
struct BucketAccumulator {
    sim_slippage_bps: Vec<i32>,
    paper_slippage_bps: Vec<i32>,
    live_slippage_bps: Vec<i32>,
    live_rtt_ms: Vec<u32>,
}

/// Run weekly Loop 1 Sim-to-Paper-to-Live auto-calibration across matched fill observations.
#[must_use]
pub fn run_loop1_autocalibration(
    current: BookWalkParams,
    observations: &[MatchedFillObservation],
) -> Loop1CalibrationReport {
    let before_blake3_hex = params_digest_hex(&current);
    let mut by_bucket: BTreeMap<(String, String), BucketAccumulator> = BTreeMap::new();
    let mut all_sim_slip = Vec::new();
    let mut all_live_slip = Vec::new();

    for obs in observations {
        let entry = by_bucket
            .entry((obs.symbol_bucket.clone(), obs.time_bucket.clone()))
            .or_default();
        match obs.lane {
            FillLane::Sim => {
                entry.sim_slippage_bps.push(obs.slippage_bps);
                all_sim_slip.push(obs.slippage_bps);
            }
            FillLane::Paper => {
                entry.paper_slippage_bps.push(obs.slippage_bps);
            }
            FillLane::Live => {
                entry.live_slippage_bps.push(obs.slippage_bps);
                entry.live_rtt_ms.push(obs.rtt_ms);
                all_live_slip.push(obs.slippage_bps);
            }
        }
    }

    let mut buckets = Vec::with_capacity(by_bucket.len());
    for ((sym, tb), acc) in by_bucket {
        let sim_med = median_i32(&acc.sim_slippage_bps);
        let live_med = median_i32(&acc.live_slippage_bps);
        let sim_v = acc.sim_slippage_bps;
        let paper_v = acc.paper_slippage_bps;
        let live_v = acc.live_slippage_bps;
        let rtt_v = acc.live_rtt_ms;
        buckets.push(BucketDriftSummary {
            symbol_bucket: sym,
            time_bucket: tb,
            sim_count: sim_v.len(),
            paper_count: paper_v.len(),
            live_count: live_v.len(),
            live_minus_sim_median_bps: live_med.saturating_sub(sim_med),
            live_median_rtt_ms: median_u32(&rtt_v),
        });
    }

    let live_fill_count = all_live_slip.len();
    let sim_vs_live_median_delta_bps =
        median_i32(&all_live_slip).saturating_sub(median_i32(&all_sim_slip));
    let (ks_statistic, ks_pvalue) = two_sample_ks_i32(&all_sim_slip, &all_live_slip);

    let (status, after_params) = if live_fill_count < MIN_LOOP1_LIVE_FILLS {
        // Halt auto-apply and return conservative 1.5x floor!
        let conservative = BookWalkParams {
            alpha_liq: (current.alpha_liq / CONSERVATIVE_FALLBACK_MULT).clamp(0.10, 1.0),
            overflow_base_bps: (current.overflow_base_bps * CONSERVATIVE_FALLBACK_MULT)
                .clamp(1.0, 100.0),
            overflow_k: (current.overflow_k * CONSERVATIVE_FALLBACK_MULT).clamp(1.0, 200.0),
            overflow_gamma: current.overflow_gamma,
            max_overflow_slippage_bps: current.max_overflow_slippage_bps,
        };
        (Loop1CalibrationStatus::ConservativeFloor15x, conservative)
    } else {
        // Strictly clamp every parameter shift to <= 15% per week!
        let delta = f64::from(sim_vs_live_median_delta_bps);
        let bounded = BookWalkParams {
            alpha_liq: clamp_weekly_15pct(
                current.alpha_liq,
                current.alpha_liq * (1.0 - delta * 0.01),
                0.10,
                1.0,
            ),
            overflow_base_bps: clamp_weekly_15pct(
                current.overflow_base_bps,
                current.overflow_base_bps + delta * 0.40,
                1.0,
                100.0,
            ),
            overflow_k: clamp_weekly_15pct(
                current.overflow_k,
                current.overflow_k + delta * 0.40,
                1.0,
                200.0,
            ),
            overflow_gamma: current.overflow_gamma,
            max_overflow_slippage_bps: current.max_overflow_slippage_bps,
        };
        (Loop1CalibrationStatus::PendingReviewBoundedUpdate, bounded)
    };

    let after_blake3_hex = params_digest_hex(&after_params);
    let c12_p2_digest = format!(
        "P2 Loop1 Sim-vs-Live Digest: status={status:?}, live_fills={live_fill_count}, median_delta_bps={sim_vs_live_median_delta_bps}, ks_d={ks_statistic:.3}, ks_p={ks_pvalue:.3}"
    );

    Loop1CalibrationReport {
        status,
        before_params: current,
        after_params,
        before_blake3_hex,
        after_blake3_hex,
        live_fill_count,
        sim_vs_live_median_delta_bps,
        ks_statistic,
        ks_pvalue,
        buckets,
        c12_p2_digest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_obs(
        sim_cnt: usize,
        live_cnt: usize,
        live_slip_bps: i32,
    ) -> Vec<MatchedFillObservation> {
        let mut out = Vec::with_capacity(sim_cnt + live_cnt);
        for i in 0..sim_cnt {
            out.push(MatchedFillObservation {
                symbol_bucket: "NIFTY_OPT_ATM".to_string(),
                time_bucket: "0930_1030".to_string(),
                lane: FillLane::Sim,
                slippage_bps: 4 + (i % 3) as i32,
                queue_fill_prob_bps: 6_500,
                partial_fill_rate_bps: 1_200,
                rtt_ms: 25,
            });
        }
        for i in 0..live_cnt {
            out.push(MatchedFillObservation {
                symbol_bucket: "NIFTY_OPT_ATM".to_string(),
                time_bucket: "0930_1030".to_string(),
                lane: FillLane::Live,
                slippage_bps: live_slip_bps + (i % 3) as i32,
                queue_fill_prob_bps: 5_200,
                partial_fill_rate_bps: 2_100,
                rtt_ms: 68,
            });
        }
        out
    }

    #[test]
    fn loop1_enforces_30_live_fill_floor_and_15pct_weekly_step_clamp() {
        let base = BookWalkParams::default();

        // 1. Fewer than 30 live fills -> halts auto-apply and falls back to conservative 1.5x floor!
        let few = make_obs(40, 29, 12);
        let rep_few = run_loop1_autocalibration(base, &few);
        assert_eq!(rep_few.status, Loop1CalibrationStatus::ConservativeFloor15x);
        assert_eq!(rep_few.live_fill_count, 29);
        assert!(
            (rep_few.after_params.overflow_base_bps - base.overflow_base_bps * 1.5).abs() < 1e-6
        );
        assert!(rep_few.c12_p2_digest.contains("P2 Loop1"));

        // 2. >= 30 live fills with extreme outlier live slippage (+300 bps) -> strictly clamped <= 15%/wk!
        let extreme = make_obs(40, 35, 300);
        let rep_ext = run_loop1_autocalibration(base, &extreme);
        assert_eq!(
            rep_ext.status,
            Loop1CalibrationStatus::PendingReviewBoundedUpdate
        );
        assert!(rep_ext.after_params.alpha_liq >= base.alpha_liq * 0.85 - 1e-9);
        assert!(rep_ext.after_params.overflow_base_bps <= base.overflow_base_bps * 1.15 + 1e-9);
        assert!(rep_ext.after_params.overflow_k <= base.overflow_k * 1.15 + 1e-9);
        assert!(rep_ext.ks_statistic > 0.9);
        assert_eq!(rep_ext.before_blake3_hex.len(), 64);
        assert_eq!(rep_ext.after_blake3_hex.len(), 64);
        assert_ne!(rep_ext.before_blake3_hex, rep_ext.after_blake3_hex);
    }
}
