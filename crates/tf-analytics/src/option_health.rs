//! Option-chain `ATM ± 10` strike completeness & book-quality analyzer (`tf-p1-f12-t5`).

use chrono::NaiveDate;

use crate::dto::{CoverageBps, OptionChainHealthRow};

/// Minimum `ATM ± 10` strike coverage (`9_500 bps` = `95.0%`) before emitting C12 `P1` alert.
pub const MIN_OPTION_CHAIN_COVERAGE_BPS: u16 = 9_500;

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

/// Analyze `ATM ± 10` CE+PE completeness (`42` expected contracts: `21` strikes × `{CE, PE}`),
/// returning `(OptionChainHealthRow, emit_p1_alert)`.
#[must_use]
pub fn analyze_option_chain_health(
    trade_date: NaiveDate,
    underlying_key: &str,
    expiry_date: NaiveDate,
    samples: &[OptionStrikeSample],
) -> (OptionChainHealthRow, bool) {
    let expected: u32 = 42; // 21 strikes (-10..=+10) * 2 (CE + PE)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_missing_atm_pm10_wings_and_crossed_books() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 30).expect("day");
        let exp = NaiveDate::from_ymd_opt(2026, 12, 31).expect("exp");

        // Full 42 contracts healthy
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

        // Missing 4 outer wings + 1 crossed book + 1 missing OI -> coverage 38/42 = 9047 bps (< 9500 -> P1 alert!)
        let mut degraded = full[..38].to_vec();
        degraded[0].bid_1e4 = degraded[0].ask_1e4;
        degraded[1].oi = 0;
        let (bad_row, alert_bad) = analyze_option_chain_health(day, "NIFTY", exp, &degraded);
        assert_eq!(bad_row.atm_pm10_present, 38);
        assert_eq!(bad_row.strike_coverage_bps, 9_047);
        assert_eq!(bad_row.crossed_book_count, 1);
        assert_eq!(bad_row.missing_oi_count, 1);
        assert!(alert_bad);
    }
}
