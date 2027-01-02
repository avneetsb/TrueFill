//! Pure-integer coverage & largest-remainder 5-bucket provenance calculator.
//!
//! Strictly anchored to exchange calendars (zero hardcoded static holiday assumptions,
//! zero floating-point rounding drift).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tf_rules::calendar::{HolidaySessionType, hms};
use tf_rules::{MarketCalendar, MarketSegment, RulesExchange};

/// Exact 5-bucket provenance mix in basis points (`sum == 10_000` invariant guaranteed).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvenanceMixBps {
    /// `LIVE_REAL = 1` (live WebSocket ticks captured in-session).
    pub live_real_bps: i32,
    /// `HIST_REAL = 2` (verified exchange Bhavcopy / broker historical REST).
    pub hist_real_bps: i32,
    /// `BACKFILL_SYNTH = 3` (deterministic synthetic gap patch).
    pub backfill_synth_bps: i32,
    /// `FULL_SYNTH = 4` (fully synthesized option-chain window).
    pub full_synth_bps: i32,
    /// `MISSING = 0` (uncovered expected session seconds).
    pub missing_bps: i32,
}

impl ProvenanceMixBps {
    /// Sum of all 5 buckets (must equal `10_000`).
    #[must_use]
    pub const fn sum(self) -> i32 {
        self.live_real_bps
            + self.hist_real_bps
            + self.backfill_synth_bps
            + self.full_synth_bps
            + self.missing_bps
    }

    /// Combined real provenance share (`LIVE_REAL + HIST_REAL`).
    #[must_use]
    pub const fn real_share_bps(self) -> i32 {
        self.live_real_bps + self.hist_real_bps
    }

    /// Largest-remainder integer apportionment guaranteeing exact `sum == 10_000`.
    ///
    /// Tie-break priority is intentionally conservative: `(MISSING, FULL_SYNTH, BACKFILL_SYNTH,
    /// HIST_REAL, LIVE_REAL)` so rounding dust never inflates `LIVE_REAL`.
    #[must_use]
    pub fn from_seconds(
        expected_secs: u64,
        live_real_secs: u64,
        hist_real_secs: u64,
        backfill_synth_secs: u64,
        full_synth_secs: u64,
    ) -> Self {
        if expected_secs == 0 {
            return Self {
                live_real_bps: 0,
                hist_real_bps: 0,
                backfill_synth_bps: 0,
                full_synth_bps: 0,
                missing_bps: 10_000,
            };
        }

        // Clamp covered buckets so their total never exceeds expected_secs.
        let mut remaining = expected_secs;
        let s_live = live_real_secs.min(remaining);
        remaining = remaining.saturating_sub(s_live);
        let s_hist = hist_real_secs.min(remaining);
        remaining = remaining.saturating_sub(s_hist);
        let s_bf = backfill_synth_secs.min(remaining);
        remaining = remaining.saturating_sub(s_bf);
        let s_full = full_synth_secs.min(remaining);
        let s_miss = remaining.saturating_sub(s_full);

        // Priority order (lower number wins tie): MISSING=0, FULL=1, BACKFILL=2, HIST=3, LIVE=4.
        let e = u128::from(expected_secs);
        let raw = [
            (0usize, s_miss, 0u8),
            (1usize, s_full, 1u8),
            (2usize, s_bf, 2u8),
            (3usize, s_hist, 3u8),
            (4usize, s_live, 4u8),
        ];

        let mut quotients = [0i32; 5];
        let mut remainders = [(0u128, 0u8, 0usize); 5];
        let mut q_sum = 0i32;

        for (i, &(idx, secs, prio)) in raw.iter().enumerate() {
            let scaled = u128::from(secs) * 10_000;
            let q = (scaled / e) as i32;
            let r = scaled % e;
            quotients[idx] = q;
            remainders[i] = (r, prio, idx);
            q_sum += q;
        }

        let deficit = (10_000 - q_sum).max(0) as usize;
        // Sort by remainder DESC, then conservative priority ASC.
        remainders.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        for &(_, _, idx) in remainders.iter().take(deficit) {
            quotients[idx] += 1;
        }

        Self {
            missing_bps: quotients[0],
            full_synth_bps: quotients[1],
            backfill_synth_bps: quotients[2],
            hist_real_bps: quotients[3],
            live_real_bps: quotients[4],
        }
    }
}

/// Compute exact expected continuous session duration in seconds anchored to calendars
///. Holidays and weekends return `0`.
#[must_use]
pub fn expected_session_secs(
    calendar: &MarketCalendar,
    exchange: RulesExchange,
    segment: MarketSegment,
    date: NaiveDate,
    knowledge_ts_ns: i64,
) -> u32 {
    if !calendar.is_trading_day(exchange, segment, date, knowledge_ts_ns) {
        return 0;
    }

    if let Some(hol) = calendar.holiday_as_of(exchange, segment, date, knowledge_ts_ns) {
        match hol.session_type {
            HolidaySessionType::FullHoliday => return 0,
            HolidaySessionType::Muhurat
            | HolidaySessionType::SpecialOpen
            | HolidaySessionType::HalfDay => {
                return hol
                    .slots
                    .iter()
                    .map(|s| s.close_ist_sec.saturating_sub(s.open_ist_sec))
                    .sum();
            }
            HolidaySessionType::MorningClosedEveningOpen => {
                if exchange == RulesExchange::Mcx && segment == MarketSegment::Com {
                    let close = MarketCalendar::mcx_evening_close_ist_sec(date);
                    return close.saturating_sub(hms(17, 0, 0));
                }
                return 0;
            }
            HolidaySessionType::SettlementHoliday => {}
        }
    }

    match (exchange, segment) {
        (RulesExchange::Nse | RulesExchange::Bse, MarketSegment::Eq | MarketSegment::Fno) => {
            hms(15, 30, 0).saturating_sub(hms(9, 15, 0)) // 22_500 s
        }
        (RulesExchange::Mcx, MarketSegment::Com) => {
            let close = MarketCalendar::mcx_evening_close_ist_sec(date);
            close.saturating_sub(hms(9, 0, 0)) // 52_200 s (EDT) or 53_700 s (EST)
        }
        (RulesExchange::Mcx, MarketSegment::Agri) => {
            hms(17, 0, 0).saturating_sub(hms(9, 0, 0)) // 28_800 s
        }
        _ => hms(15, 30, 0).saturating_sub(hms(9, 15, 0)),
    }
}

/// Compute exact integer coverage basis points `floor(present * 10_000 / expected)` clamped
/// to `0..=10_000`. Non-trading days (`expected == 0`) return `10_000`.
#[must_use]
pub const fn compute_coverage_bps(present_secs: u32, expected_session_secs: u32) -> u16 {
    if expected_session_secs == 0 {
        return 10_000;
    }
    let clamped = if present_secs > expected_session_secs {
        expected_session_secs
    } else {
        present_secs
    };
    ((clamped as u128 * 10_000) / expected_session_secs as u128) as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_rules::calendar::{MarketHoliday, SessionSlot};
    use tf_rules::lookup::BiTemporalRange;

    #[test]
    fn largest_remainder_provenance_sums_exact_10000_and_biases_conservatively() {
        // Equal 3-way split on prime denominator 3: 3333.33.. each -> tie-break gives +1 to MISSING (not LIVE_REAL).
        let mix = ProvenanceMixBps::from_seconds(3, 1, 1, 0, 0);
        assert_eq!(mix.sum(), 10_000);
        assert_eq!(mix.missing_bps, 3_334);
        assert_eq!(mix.hist_real_bps, 3_333);
        assert_eq!(mix.live_real_bps, 3_333);

        // Typical trading day with 22_500 s.
        let day_mix = ProvenanceMixBps::from_seconds(22_500, 16_650, 5_625, 180, 0);
        assert_eq!(day_mix.sum(), 10_000);
        assert_eq!(day_mix.real_share_bps(), 9_900);

        // Over-covered inputs are clamped cleanly.
        let clamped = ProvenanceMixBps::from_seconds(100, 200, 50, 0, 0);
        assert_eq!(clamped.sum(), 10_000);
        assert_eq!(clamped.live_real_bps, 10_000);
        assert_eq!(clamped.missing_bps, 0);
    }

    #[test]
    fn expected_session_secs_handles_regular_us_dst_muhurat_and_holidays() {
        let mut cal = MarketCalendar::default();
        let hol_date = NaiveDate::from_ymd_opt(2026, 1, 26).expect("hol");
        let muhurat_date = NaiveDate::from_ymd_opt(2026, 11, 8).expect("muhurat");
        let split_mcx = NaiveDate::from_ymd_opt(2026, 3, 4).expect("split");

        cal.holidays.push(MarketHoliday {
            exchange: RulesExchange::Nse,
            segment: MarketSegment::Fno,
            trading_date_yyyymmdd: 20260126,
            session_type: HolidaySessionType::FullHoliday,
            slots: Vec::new(),
            known_range: BiTemporalRange::unbounded_from(0),
            source_ref: "NSE/HOL/2026".to_string(),
        });
        cal.holidays.push(MarketHoliday {
            exchange: RulesExchange::Nse,
            segment: MarketSegment::Eq,
            trading_date_yyyymmdd: 20261108,
            session_type: HolidaySessionType::Muhurat,
            slots: vec![SessionSlot {
                slot_index: 1,
                pre_open_ist_sec: None,
                open_ist_sec: hms(18, 0, 0),
                mis_warn_ist_sec: hms(18, 50, 0),
                mis_cutoff_ist_sec: hms(18, 55, 0),
                close_ist_sec: hms(19, 0, 0),
            }],
            known_range: BiTemporalRange::unbounded_from(0),
            source_ref: "NSE/MUH/2026".to_string(),
        });
        cal.holidays.push(MarketHoliday {
            exchange: RulesExchange::Mcx,
            segment: MarketSegment::Com,
            trading_date_yyyymmdd: 20260304,
            session_type: HolidaySessionType::MorningClosedEveningOpen,
            slots: Vec::new(),
            known_range: BiTemporalRange::unbounded_from(0),
            source_ref: "MCX/HOL/2026".to_string(),
        });

        let wed = NaiveDate::from_ymd_opt(2026, 1, 14).expect("wed");
        let summer = NaiveDate::from_ymd_opt(2026, 7, 15).expect("summer");
        let sun = NaiveDate::from_ymd_opt(2026, 12, 27).expect("sun");

        assert_eq!(
            expected_session_secs(
                &cal,
                RulesExchange::Nse,
                MarketSegment::Fno,
                wed,
                i64::MAX - 1
            ),
            22_500
        );
        assert_eq!(
            expected_session_secs(
                &cal,
                RulesExchange::Mcx,
                MarketSegment::Com,
                summer,
                i64::MAX - 1
            ),
            52_200
        );
        assert_eq!(
            expected_session_secs(
                &cal,
                RulesExchange::Mcx,
                MarketSegment::Com,
                wed,
                i64::MAX - 1
            ),
            53_700
        );
        assert_eq!(
            expected_session_secs(
                &cal,
                RulesExchange::Mcx,
                MarketSegment::Agri,
                wed,
                i64::MAX - 1
            ),
            28_800
        );
        assert_eq!(
            expected_session_secs(
                &cal,
                RulesExchange::Nse,
                MarketSegment::Fno,
                hol_date,
                i64::MAX - 1
            ),
            0
        );
        assert_eq!(
            expected_session_secs(
                &cal,
                RulesExchange::Nse,
                MarketSegment::Fno,
                sun,
                i64::MAX - 1
            ),
            0
        );
        assert_eq!(
            expected_session_secs(
                &cal,
                RulesExchange::Nse,
                MarketSegment::Eq,
                muhurat_date,
                i64::MAX - 1
            ),
            3_600
        );
        // EST March 4: 17:00 to 23:55 = 24_900 s
        assert_eq!(
            expected_session_secs(
                &cal,
                RulesExchange::Mcx,
                MarketSegment::Com,
                split_mcx,
                i64::MAX - 1
            ),
            24_900
        );
        assert_eq!(compute_coverage_bps(22_275, 22_500), 9_900);
        assert_eq!(compute_coverage_bps(25_000, 22_500), 10_000);
        assert_eq!(compute_coverage_bps(0, 0), 10_000);
    }
}
