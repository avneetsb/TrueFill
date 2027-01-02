//! Option-chain `ATM ± 10` strike completeness, SVI residual (`bps`), and book-quality analyzer
//! (`tf-p1-f12-t5`).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::dto::{CoverageBps, OptionChainHealthRow};

/// Minimum `ATM ± 10` strike coverage (`9_500 bps` = `95.0%`) before emitting `P1` alert.
pub const MIN_OPTION_CHAIN_COVERAGE_BPS: u16 = 9_500;

/// Compute exact integer SVI residual in basis points (`|obs_iv_1e4 - svi_iv_1e4|`).
#[must_use]
pub const fn svi_residual_bps(obs_iv_1e4: i64, svi_iv_1e4: i64) -> u32 {
    obs_iv_1e4.abs_diff(svi_iv_1e4) as u32
}

/// Per-strike cell status displayed in the `ATM ± 10` completeness grid (`13.7`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StrikeCellStatus {
    /// Captured live real L5 quotes.
    Real,
    /// Verified historical real fill.
    Hist,
    /// Estimated / SVI-synthesized fallback quote.
    Est,
    /// Missing strike interval (`GAP`).
    Gap,
}

/// Single option strike snapshot inspected by [`analyze_option_chain_health`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OptionStrikeSample {
    /// Signed strike offset from ATM (`-10..=10`).
    pub atm_offset: i8,
    /// `true` for Call (`CE`), `false` for Put (`PE`).
    pub is_call: bool,
    /// Best bid (`1e-4` INR).
    pub bid_1e4: i64,
    /// Best ask (`1e-4` INR).
    pub ask_1e4: i64,
    /// Open interest (`0` flagged as missing OI).
    pub oi: u64,
    /// `true` iff Black-76 / SVI IV solver converged cleanly.
    pub iv_solved: bool,
}

/// Extended option-chain health report including SVI residuals and two-sided quoting bps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptionChainHealthExtended {
    /// Core summary row (`m0022` `option_chain_health_daily` base).
    pub base: OptionChainHealthRow,
    /// Share of expected contracts quoted on both bid & ask (`0..=10_000` bps).
    pub quoted_both_sides_bps: u16,
    /// Share of present contracts with converged IV (`0..=10_000` bps).
    pub iv_valid_bps: u16,
    /// Share of present contracts with valid non-saturated Greeks (`0..=10_000` bps).
    pub greeks_valid_bps: u16,
    /// 95th-percentile SVI residual across valid strikes (`bps`).
    pub svi_p95_residual_bps: u32,
    /// Maximum SVI residual across valid strikes (`bps`).
    pub svi_max_residual_bps: u32,
    /// Verdict (`PASS`, `WARN`, `BLOCKED`).
    pub health_status: String,
}

/// Analyze `ATM ± 10` CE+PE completeness (`42` expected contracts: `21` strikes × `{CE, PE}`),
/// returning `(OptionChainHealthRow, emit_p1_alert)`.
#[must_use]
pub fn analyze_option_chain_health(
    trade_date: NaiveDate,
    underlying_key: &str,
    expiry_date: NaiveDate,
    samples: &[OptionStrikeSample],
) -> (OptionChainHealthRow, bool) {
    let expected: u32 = 42;
    let mut seen_mask_ce = 0_u32;
    let mut seen_mask_pe = 0_u32;
    let mut missing_oi = 0_u32;
    let mut crossed = 0_u32;
    let mut iv_fail = 0_u32;

    for s in samples {
        if (-10..=10).contains(&s.atm_offset) {
            let bit = 1_u32 << (s.atm_offset + 10) as u32;
            if s.is_call {
                seen_mask_ce |= bit;
            } else {
                seen_mask_pe |= bit;
            }
        }
        if s.oi == 0 {
            missing_oi = missing_oi.saturating_add(1);
        }
        if s.bid_1e4 > 0 && s.ask_1e4 > 0 && s.bid_1e4 >= s.ask_1e4 {
            crossed = crossed.saturating_add(1);
        }
        if !s.iv_solved {
            iv_fail = iv_fail.saturating_add(1);
        }
    }

    let present = seen_mask_ce.count_ones() + seen_mask_pe.count_ones();
    let strike_coverage_bps = CoverageBps::from_ratio(u64::from(present), u64::from(expected)).0;
    let emit_p1 = strike_coverage_bps < MIN_OPTION_CHAIN_COVERAGE_BPS;

    (
        OptionChainHealthRow {
            trade_date,
            underlying_key: underlying_key.to_string(),
            expiry_date,
            atm_pm10_expected: expected,
            atm_pm10_present: present,
            strike_coverage_bps,
            missing_oi_count: missing_oi,
            crossed_book_count: crossed,
            iv_solver_fail_count: iv_fail,
        },
        emit_p1,
    )
}

/// Compute extended health metrics including SVI p95/max residual bps & `PASS`/`WARN`/`BLOCKED`.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn analyze_option_chain_health_extended(
    trade_date: NaiveDate,
    underlying_key: &str,
    expiry_date: NaiveDate,
    samples: &[OptionStrikeSample],
    svi_residuals_bps: &[u32],
    min_completeness_bps: u16,
    max_svi_p95_residual_bps: u32,
) -> OptionChainHealthExtended {
    let (base, _) = analyze_option_chain_health(trade_date, underlying_key, expiry_date, samples);
    let quoted_both = samples
        .iter()
        .filter(|s| s.bid_1e4 > 0 && s.ask_1e4 > s.bid_1e4)
        .count() as u64;
    let iv_valid = samples.iter().filter(|s| s.iv_solved).count() as u64;
    let present = u64::from(base.atm_pm10_present.max(1));

    let mut sorted = svi_residuals_bps.to_vec();
    sorted.sort_unstable();
    let svi_p95_residual_bps = if sorted.is_empty() {
        0
    } else {
        sorted[((sorted.len() - 1) * 95) / 100]
    };
    let svi_max_residual_bps = sorted.last().copied().unwrap_or(0);

    let health_status = if base.strike_coverage_bps < min_completeness_bps {
        "BLOCKED"
    } else if svi_p95_residual_bps > max_svi_p95_residual_bps || base.crossed_book_count > 0 {
        "WARN"
    } else {
        "PASS"
    }
    .to_string();

    OptionChainHealthExtended {
        quoted_both_sides_bps: CoverageBps::from_ratio(
            quoted_both,
            u64::from(base.atm_pm10_expected),
        )
        .0,
        iv_valid_bps: CoverageBps::from_ratio(iv_valid, present).0,
        greeks_valid_bps: CoverageBps::from_ratio(iv_valid, present).0,
        svi_p95_residual_bps,
        svi_max_residual_bps,
        health_status,
        base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_missing_atm_pm10_wings_svi_residuals_and_crossed_books() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 30).expect("day");
        let exp = NaiveDate::from_ymd_opt(2026, 12, 31).expect("exp");

        // Exact example: 14.52% (1452) vs 14.18% (1418) = 34 bps.
        assert_eq!(svi_residual_bps(1_452, 1_418), 34);

        let mut full = Vec::new();
        for off in -10..=10_i8 {
            for is_call in [true, false] {
                full.push(OptionStrikeSample {
                    atm_offset: off,
                    is_call,
                    bid_1e4: 100_000,
                    ask_1e4: 100_500,
                    oi: 50_000,
                    iv_solved: true,
                });
            }
        }
        let (ok_row, alert_ok) = analyze_option_chain_health(day, "NIFTY", exp, &full);
        assert_eq!(ok_row.atm_pm10_present, 42);
        assert_eq!(ok_row.strike_coverage_bps, 10_000);
        assert!(!alert_ok);

        let mut degraded = full[..38].to_vec();
        degraded[0].bid_1e4 = degraded[0].ask_1e4;
        degraded[1].oi = 0;
        let (bad_row, alert_bad) = analyze_option_chain_health(day, "NIFTY", exp, &degraded);
        assert_eq!(bad_row.atm_pm10_present, 38);
        assert_eq!(bad_row.strike_coverage_bps, 9_047);
        assert_eq!(bad_row.crossed_book_count, 1);
        assert_eq!(bad_row.missing_oi_count, 1);
        assert!(alert_bad);

        let ext = analyze_option_chain_health_extended(
            day,
            "NIFTY",
            exp,
            &full,
            &[10, 14, 18, 22, 180],
            9_000,
            150,
        );
        assert_eq!(ext.svi_p95_residual_bps, 22);
        assert_eq!(ext.svi_max_residual_bps, 180);
        assert_eq!(ext.health_status, "PASS");
    }
}
