//! SEBI 4-snapshot intraday peak-margin simulator (`<= 85%` cap, `50/100/500 bps` penalty slabs,
//! deterministic Kernel Stream 2 `ChaCha8Rng` sampling, `tf-p2-f2-t4`).

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use tf_core::Paise;

/// Hard TrueFill intraday peak-margin utilization cap (`85% = 8_500 bps`).
pub const MAX_PEAK_MARGIN_UTIL_BPS: u32 = 8_500;
/// Number of random SEBI exchange peak-margin snapshots per session.
pub const SEBI_PEAK_SNAPSHOTS_PER_DAY: usize = 4;

/// Deterministic SEBI intraday peak-margin snapshot result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeakMarginEvaluation {
    /// Four deterministic session snapshot timestamps (UTC ns).
    pub snapshot_ts_ns: [i64; SEBI_PEAK_SNAPSHOTS_PER_DAY],
    /// Maximum margin used across all 4 snapshots.
    pub peak_margin_used: Paise,
    /// Peak utilization in basis points (`0..=10_000+`).
    pub peak_util_bps: u32,
    /// Shortfall above available funds (`0` when compliant).
    pub shortfall: Paise,
    /// SEBI penalty rate slab (`0`, `50`, `100`, or `500` bps).
    pub penalty_slab_bps: u16,
    /// Estimated SEBI shortfall penalty in exact paise.
    pub estimated_penalty: Paise,
    /// True when `peak_util_bps <= 8_500` and `shortfall == 0`.
    pub within_85pct_cap: bool,
}

/// Sample 4 sorted deterministic SEBI snapshot timestamps within `[session_start_ns, session_end_ns]`
/// using `ChaCha8Rng` seeded from `(seed ^ trading_date_yyyymmdd)`.
#[must_use]
pub fn sample_four_peak_snapshots(
    seed: u64,
    trading_date_yyyymmdd: u32,
    session_start_ns: i64,
    session_end_ns: i64,
) -> [i64; SEBI_PEAK_SNAPSHOTS_PER_DAY] {
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ u64::from(trading_date_yyyymmdd));
    let span = session_end_ns.saturating_sub(session_start_ns).max(4);
    let quarter = span / 4;
    let mut out = [session_start_ns; SEBI_PEAK_SNAPSHOTS_PER_DAY];
    for (i, slot) in out.iter_mut().enumerate() {
        let base = session_start_ns.saturating_add(quarter.saturating_mul(i as i64));
        let jitter = (rng.next_u64() % (quarter.max(1) as u64)) as i64;
        *slot = base.saturating_add(jitter).min(session_end_ns);
    }
    out.sort_unstable();
    out
}

/// Determine SEBI shortfall penalty slab (`50 / 100 / 500 bps`) based on shortfall amount and
/// consecutive/monthly repeat count.
#[must_use]
pub const fn sebi_penalty_slab_bps(shortfall: Paise, monthly_repeat_breaches: u8) -> u16 {
    if shortfall.0 <= 0 {
        return 0;
    }
    // >= 3 consecutive days or > 5 breaches in a month -> 500 bps (5.0%) penalty.
    if monthly_repeat_breaches >= 3 {
        return 500;
    }
    // Shortfall < ₹1,00,000 (10_000_000 paise) -> 50 bps (0.5%); >= ₹1L -> 100 bps (1.0%).
    if shortfall.0 < 10_000_000 { 50 } else { 100 }
}

/// Evaluate peak margin across the 4 sampled intraday used-margin observations.
#[must_use]
pub fn evaluate_peak_margin(
    snapshot_ts_ns: [i64; SEBI_PEAK_SNAPSHOTS_PER_DAY],
    used_at_snapshots: [Paise; SEBI_PEAK_SNAPSHOTS_PER_DAY],
    available_funds: Paise,
    monthly_repeat_breaches: u8,
) -> PeakMarginEvaluation {
    let peak = used_at_snapshots
        .iter()
        .map(|p| p.0.max(0))
        .max()
        .unwrap_or(0);
    let avail = available_funds.0.max(0);
    let peak_util_bps = if avail == 0 {
        if peak == 0 { 0 } else { 10_000 }
    } else {
        ((peak as u128 * 10_000) / avail as u128) as u32
    };
    let shortfall = Paise(peak.saturating_sub(avail).max(0));
    let penalty_slab_bps = sebi_penalty_slab_bps(shortfall, monthly_repeat_breaches);
    let estimated_penalty =
        Paise(((shortfall.0 as i128 * i128::from(penalty_slab_bps) + 5_000) / 10_000) as i64);
    PeakMarginEvaluation {
        snapshot_ts_ns,
        peak_margin_used: Paise(peak),
        peak_util_bps,
        shortfall,
        penalty_slab_bps,
        estimated_penalty,
        within_85pct_cap: shortfall.0 == 0 && peak_util_bps <= MAX_PEAK_MARGIN_UTIL_BPS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_four_snapshots_and_sebi_50_100_500_bps_slabs() {
        let s1 = sample_four_peak_snapshots(20_261_230, 20261230, 1_000, 23_500);
        let s2 = sample_four_peak_snapshots(20_261_230, 20261230, 1_000, 23_500);
        assert_eq!(s1, s2);
        assert!(s1[0] <= s1[1] && s1[1] <= s1[2] && s1[2] <= s1[3]);

        let ok = evaluate_peak_margin(
            s1,
            [
                Paise(5_000_000),
                Paise(8_000_000),
                Paise(7_000_000),
                Paise(6_000_000),
            ],
            Paise(10_000_000),
            0,
        );
        assert!(ok.within_85pct_cap);
        assert_eq!(ok.penalty_slab_bps, 0);

        let small_short = evaluate_peak_margin(
            s1,
            [
                Paise(10_500_000),
                Paise(8_000_000),
                Paise(7_000_000),
                Paise(6_000_000),
            ],
            Paise(10_000_000),
            0,
        );
        assert_eq!(small_short.penalty_slab_bps, 50);

        let large_short = evaluate_peak_margin(
            s1,
            [
                Paise(25_000_000),
                Paise(8_000_000),
                Paise(7_000_000),
                Paise(6_000_000),
            ],
            Paise(10_000_000),
            0,
        );
        assert_eq!(large_short.penalty_slab_bps, 100);

        let repeat_short = evaluate_peak_margin(
            s1,
            [
                Paise(25_000_000),
                Paise(8_000_000),
                Paise(7_000_000),
                Paise(6_000_000),
            ],
            Paise(10_000_000),
            3,
        );
        assert_eq!(repeat_short.penalty_slab_bps, 500);
    }
}
