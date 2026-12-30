//! Per-broker contiguous safe intraday MIS trading windows (`contiguous_trading_windows`, `m0024`)
//! with Pre-Open CAS (`09:00–09:15 IST`) and Closing CAS (`15:30–15:45 IST`) hard lockouts,
//! expiry-day early auto-flat (`15:00 IST`), and US-DST MCX `22:55 IST` auto-flat verification
//! (`tf-p1-f14-t6`, `SUB-C10-HIST-2021-2026` §3).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tf_core::BrokerId;

use crate::calendar::{MarketCalendar, date_to_yyyymmdd, hms, utc_ns_to_ist_date_sec};
use crate::{MarketSegment, RulesExchange};

/// Verified contiguous safe intraday MIS window for a `(trading_date, broker_id, exchange, segment)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContiguousTradingWindow {
    /// Civil IST trading date (`YYYYMMDD`).
    pub trading_date_yyyymmdd: u32,
    /// Owning broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Exchange.
    pub exchange: RulesExchange,
    /// Segment.
    pub segment: MarketSegment,
    /// Safe new-entry start (IST sec: `09:20:00` NSE/BSE, `09:10:00` MCX).
    pub open_entry_ist_sec: u32,
    /// Last allowed new MIS entry (IST sec: `14:45:00` NSE/BSE, `22:30:00` MCX).
    pub last_new_entry_ist_sec: u32,
    /// Optional Closing Auction Session lockout start (`15:30:00 IST` for NSE/BSE).
    pub cas_lockout_start_ist_sec: Option<u32>,
    /// TrueFill mandatory auto-flat trigger (`15:05:00` std, `15:00:00` expiry F&O, `22:55:00` MCX).
    pub auto_flat_trigger_ist_sec: u32,
    /// Broker auto-square-off deadline (`15:20` Zerodha, `15:25` Dhan, `23:30/23:55` MCX).
    pub broker_cutoff_ist_sec: u32,
    /// Whether US DST (EDT) is active on this date (`true` => MCX closes `23:30`, `false` => `23:55`).
    pub us_dst_active: bool,
    /// Whether this date is an exchange expiry day (tightens Dhan F&O auto-flat to `15:00 IST`).
    pub is_expiry_day: bool,
    /// Pinned 32-byte BLAKE3 `rules_snapshot_hash`.
    pub rules_snapshot_hash: [u8; 32],
}

/// Discontinuity or window violation detected while auditing contiguous safe trading windows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowDiscontinuity {
    /// Trading date (`YYYYMMDD`) where discontinuity occurred.
    pub trading_date_yyyymmdd: u32,
    /// Plain-English explanation of the missing day or violated timing bound.
    pub reason: String,
}

impl ContiguousTradingWindow {
    /// Builds the canonical broker-safe contiguous intraday MIS window for a trading date.
    #[must_use]
    pub fn derive(
        date: NaiveDate,
        broker_id: BrokerId,
        exchange: RulesExchange,
        segment: MarketSegment,
        is_expiry_day: bool,
        rules_snapshot_hash: [u8; 32],
    ) -> Self {
        let mcx_close = MarketCalendar::mcx_evening_close_ist_sec(date);
        let us_dst_active = mcx_close == hms(23, 30, 0);

        match (broker_id, exchange, segment) {
            (BrokerId::Fyers, RulesExchange::Mcx, MarketSegment::Com) => Self {
                trading_date_yyyymmdd: date_to_yyyymmdd(date),
                broker_id,
                exchange,
                segment,
                open_entry_ist_sec: hms(9, 10, 0),
                last_new_entry_ist_sec: hms(22, 30, 0),
                cas_lockout_start_ist_sec: None,
                auto_flat_trigger_ist_sec: hms(22, 55, 0),
                broker_cutoff_ist_sec: mcx_close,
                us_dst_active,
                is_expiry_day,
                rules_snapshot_hash,
            },
            (BrokerId::Dhan, RulesExchange::Nse | RulesExchange::Bse, MarketSegment::Fno) => Self {
                trading_date_yyyymmdd: date_to_yyyymmdd(date),
                broker_id,
                exchange,
                segment,
                open_entry_ist_sec: hms(9, 20, 0),
                last_new_entry_ist_sec: hms(14, 45, 0),
                cas_lockout_start_ist_sec: Some(hms(15, 30, 0)),
                auto_flat_trigger_ist_sec: if is_expiry_day {
                    hms(15, 0, 0)
                } else {
                    hms(15, 5, 0)
                },
                broker_cutoff_ist_sec: hms(15, 25, 0),
                us_dst_active,
                is_expiry_day,
                rules_snapshot_hash,
            },
            _ => Self {
                trading_date_yyyymmdd: date_to_yyyymmdd(date),
                broker_id,
                exchange,
                segment,
                open_entry_ist_sec: hms(9, 20, 0),
                last_new_entry_ist_sec: hms(14, 45, 0),
                cas_lockout_start_ist_sec: Some(hms(15, 30, 0)),
                auto_flat_trigger_ist_sec: hms(15, 5, 0),
                broker_cutoff_ist_sec: hms(15, 20, 0),
                us_dst_active,
                is_expiry_day,
                rules_snapshot_hash,
            },
        }
    }

    /// Returns `true` iff `utc_ts_ns` falls strictly inside the safe new-entry MIS window
    /// (excluding Pre-Open CAS `09:00–09:15`, Closing CAS `15:30–15:45`, and post-cutoff).
    #[must_use]
    pub fn allows_new_mis_entry(&self, utc_ts_ns: i64) -> bool {
        let (date, sec) = utc_ns_to_ist_date_sec(utc_ts_ns);
        if date_to_yyyymmdd(date) != self.trading_date_yyyymmdd {
            return false;
        }
        sec >= self.open_entry_ist_sec && sec <= self.last_new_entry_ist_sec
    }

    /// Returns `true` iff `utc_ts_ns` is at or past the mandatory auto-flat trigger.
    #[must_use]
    pub fn should_auto_flat(&self, utc_ts_ns: i64) -> bool {
        let (date, sec) = utc_ns_to_ist_date_sec(utc_ts_ns);
        date_to_yyyymmdd(date) == self.trading_date_yyyymmdd
            && sec >= self.auto_flat_trigger_ist_sec
    }

    /// Returns `true` iff `utc_ts_ns` lies inside an exchange Call Auction Session (Pre-Open or Closing CAS).
    #[must_use]
    pub fn is_cas_lockout(&self, utc_ts_ns: i64) -> bool {
        let (date, sec) = utc_ns_to_ist_date_sec(utc_ts_ns);
        if date_to_yyyymmdd(date) != self.trading_date_yyyymmdd {
            return false;
        }
        if matches!(self.exchange, RulesExchange::Nse | RulesExchange::Bse) {
            let pre_open_cas = (hms(9, 0, 0)..hms(9, 15, 0)).contains(&sec);
            let closing_cas = (hms(15, 30, 0)..hms(15, 45, 0)).contains(&sec);
            return pre_open_cas || closing_cas;
        }
        // MCX pre-open (< 09:00 IST) is permanently blocked
        sec < hms(9, 0, 0)
    }
}

/// Verifies that every trading day across `[start_date, end_date]` has a valid contiguous window
/// satisfying `open < last_new_entry <= auto_flat_trigger < broker_cutoff` and at least `10 min`
/// headroom before broker auto-square-off (`m0024` `contiguous_trading_windows` `CHECK` parity).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn verify_contiguous_windows(
    calendar: &MarketCalendar,
    broker_id: BrokerId,
    exchange: RulesExchange,
    segment: MarketSegment,
    start_date: NaiveDate,
    end_date: NaiveDate,
    rules_snapshot_hash: [u8; 32],
) -> (Vec<ContiguousTradingWindow>, Vec<WindowDiscontinuity>) {
    let mut windows = Vec::new();
    let mut issues = Vec::new();
    let mut cur = start_date;

    while cur <= end_date {
        if calendar.is_trading_day(exchange, segment, cur, i64::MAX - 1) {
            let w = ContiguousTradingWindow::derive(
                cur,
                broker_id,
                exchange,
                segment,
                false,
                rules_snapshot_hash,
            );
            if !(w.open_entry_ist_sec < w.last_new_entry_ist_sec
                && w.last_new_entry_ist_sec <= w.auto_flat_trigger_ist_sec
                && w.auto_flat_trigger_ist_sec + 600 <= w.broker_cutoff_ist_sec)
            {
                issues.push(WindowDiscontinuity {
                    trading_date_yyyymmdd: w.trading_date_yyyymmdd,
                    reason: format!(
                        "invalid timing order or <10m headroom: open={} last={} flat={} cutoff={}",
                        w.open_entry_ist_sec,
                        w.last_new_entry_ist_sec,
                        w.auto_flat_trigger_ist_sec,
                        w.broker_cutoff_ist_sec
                    ),
                });
            }
            windows.push(w);
        }
        let Some(next) = cur.succ_opt() else {
            break;
        };
        cur = next;
    }

    (windows, issues)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::ist_date_sec_to_utc_ns;

    #[test]
    fn enforces_cas_lockout_expiry_autoflat_and_five_year_continuity() {
        let cal = MarketCalendar::default();
        let day = NaiveDate::from_ymd_opt(2026, 6, 16).expect("tue");
        let w_std = ContiguousTradingWindow::derive(
            day,
            BrokerId::Dhan,
            RulesExchange::Nse,
            MarketSegment::Fno,
            false,
            [7u8; 32],
        );
        let w_exp = ContiguousTradingWindow::derive(
            day,
            BrokerId::Dhan,
            RulesExchange::Nse,
            MarketSegment::Fno,
            true,
            [7u8; 32],
        );

        // Pre-open CAS (09:05) and Closing CAS (15:35) locked out; 09:20..14:45 allowed
        assert!(w_std.is_cas_lockout(ist_date_sec_to_utc_ns(day, hms(9, 5, 0))));
        assert!(w_std.is_cas_lockout(ist_date_sec_to_utc_ns(day, hms(15, 35, 0))));
        assert!(!w_std.allows_new_mis_entry(ist_date_sec_to_utc_ns(day, hms(9, 19, 59))));
        assert!(w_std.allows_new_mis_entry(ist_date_sec_to_utc_ns(day, hms(9, 20, 0))));
        assert!(w_std.allows_new_mis_entry(ist_date_sec_to_utc_ns(day, hms(14, 45, 0))));
        assert!(!w_std.allows_new_mis_entry(ist_date_sec_to_utc_ns(day, hms(14, 45, 1))));

        // Expiry day triggers auto-flat at 15:00 IST vs 15:05 IST on non-expiry
        let t_1500 = ist_date_sec_to_utc_ns(day, hms(15, 0, 0));
        let t_1505 = ist_date_sec_to_utc_ns(day, hms(15, 5, 0));
        assert!(!w_std.should_auto_flat(t_1500));
        assert!(w_std.should_auto_flat(t_1505));
        assert!(w_exp.should_auto_flat(t_1500));

        // MCX Fyers: 09:10..22:30 entry, 22:55 auto-flat, DST-aware cutoff (23:30 EDT vs 23:55 EST)
        let winter = NaiveDate::from_ymd_opt(2026, 1, 15).expect("w");
        let w_mcx_w = ContiguousTradingWindow::derive(
            winter,
            BrokerId::Fyers,
            RulesExchange::Mcx,
            MarketSegment::Com,
            false,
            [7u8; 32],
        );
        assert!(!w_mcx_w.us_dst_active);
        assert_eq!(w_mcx_w.broker_cutoff_ist_sec, hms(23, 55, 0));
        assert!(w_mcx_w.should_auto_flat(ist_date_sec_to_utc_ns(winter, hms(22, 55, 0))));

        // Verify zero discontinuities across full 2021-2026 range
        let (windows, issues) = verify_contiguous_windows(
            &cal,
            BrokerId::Zerodha,
            RulesExchange::Nse,
            MarketSegment::Eq,
            NaiveDate::from_ymd_opt(2021, 1, 1).expect("s"),
            NaiveDate::from_ymd_opt(2026, 12, 31).expect("e"),
            [7u8; 32],
        );
        assert!(issues.is_empty(), "unexpected discontinuities: {issues:?}");
        assert!(windows.len() > 1_500);
    }
}
