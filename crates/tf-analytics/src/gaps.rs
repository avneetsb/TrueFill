//! C10 holiday-aware gap classifier & BLAKE3-deduplicated C11 Lane 2 backfill trigger
//! (`tf-p1-f12-t4`).

use std::collections::BTreeSet;

use chrono::NaiveDate;
use tf_core::instrument::InstrumentKey;
use tf_rules::calendar::{hms, utc_ns_to_ist_date_sec};
use tf_rules::{MarketCalendar, MarketSegment, RulesExchange};
use uuid::Uuid;

use crate::dto::{GapClass, GapRecord};

/// Threshold separating `ShortBrokerDrop` (`<= 5 min`) from `SustainedOutage` (`> 5 min`).
pub const SHORT_BROKER_DROP_MAX_NS: i64 = 5 * 60 * 1_000_000_000;

/// Raw missing interval emitted by coverage comparison before C10 holiday/session classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DetectedGapInput {
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Exchange owning the instrument.
    pub exchange: RulesExchange,
    /// Market segment (`EQ`, `FNO`, `COM`, `AGRI`).
    pub segment: MarketSegment,
    /// Inclusive gap start (UTC ns).
    pub gap_start_ts_ns: i64,
    /// Exclusive gap end (UTC ns).
    pub gap_end_ts_ns: i64,
    /// `true` if broker WebSocket reported connected throughout the gap (`SilentFeedStall`).
    pub socket_connected_during_gap: bool,
}

/// Deterministic BLAKE3 idempotency key for C11 backfill deduplication over
/// `(instrument_key, gap_start_ts_ns, gap_end_ts_ns)`.
#[must_use]
pub fn compute_gap_backfill_key(
    instrument_key: InstrumentKey,
    gap_start_ts_ns: i64,
    gap_end_ts_ns: i64,
) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"TF_C23_GAP_BACKFILL_V1\0");
    h.update(&instrument_key.0.to_le_bytes());
    h.update(&gap_start_ts_ns.to_le_bytes());
    h.update(&gap_end_ts_ns.to_le_bytes());
    h.finalize().to_hex().to_string()
}

fn is_within_continuous_session(
    exchange: RulesExchange,
    segment: MarketSegment,
    date: NaiveDate,
    ist_sec: u32,
) -> bool {
    match (exchange, segment) {
        (RulesExchange::Nse | RulesExchange::Bse, MarketSegment::Eq | MarketSegment::Fno) => {
            (hms(9, 15, 0)..hms(15, 30, 0)).contains(&ist_sec)
        }
        (RulesExchange::Mcx, MarketSegment::Com) => {
            let close = MarketCalendar::mcx_evening_close_ist_sec(date);
            (hms(9, 0, 0)..close).contains(&ist_sec)
        }
        (RulesExchange::Mcx, MarketSegment::Agri) => {
            (hms(9, 0, 0)..hms(17, 0, 0)).contains(&ist_sec)
        }
        _ => (hms(9, 15, 0)..hms(15, 30, 0)).contains(&ist_sec),
    }
}

/// Classify a detected missing interval against C10 exchange calendars & US-DST MCX sessions.
#[must_use]
pub fn classify_gap(calendar: &MarketCalendar, input: DetectedGapInput) -> GapRecord {
    let (trade_date, start_ist_sec) = utc_ns_to_ist_date_sec(input.gap_start_ts_ns);
    let idem_key = compute_gap_backfill_key(
        input.instrument_key,
        input.gap_start_ts_ns,
        input.gap_end_ts_ns,
    );

    if !calendar.is_trading_day(input.exchange, input.segment, trade_date, i64::MAX - 1) {
        return GapRecord {
            gap_id: Uuid::now_v7(),
            trade_date,
            instrument_key: input.instrument_key,
            gap_start_ts_ns: input.gap_start_ts_ns,
            gap_end_ts_ns: input.gap_end_ts_ns,
            gap_class: GapClass::ExchangeHoliday,
            holiday_exempt: true,
            backfill_idempotency_key: idem_key,
            status: "EXEMPT".to_string(),
        };
    }

    if !is_within_continuous_session(input.exchange, input.segment, trade_date, start_ist_sec) {
        return GapRecord {
            gap_id: Uuid::now_v7(),
            trade_date,
            instrument_key: input.instrument_key,
            gap_start_ts_ns: input.gap_start_ts_ns,
            gap_end_ts_ns: input.gap_end_ts_ns,
            gap_class: GapClass::SessionClosed,
            holiday_exempt: true,
            backfill_idempotency_key: idem_key,
            status: "EXEMPT".to_string(),
        };
    }

    let duration_ns = input.gap_end_ts_ns.saturating_sub(input.gap_start_ts_ns);
    let gap_class = if input.socket_connected_during_gap {
        GapClass::SilentFeedStall
    } else if duration_ns <= SHORT_BROKER_DROP_MAX_NS {
        GapClass::ShortBrokerDrop
    } else {
        GapClass::SustainedOutage
    };

    GapRecord {
        gap_id: Uuid::now_v7(),
        trade_date,
        instrument_key: input.instrument_key,
        gap_start_ts_ns: input.gap_start_ts_ns,
        gap_end_ts_ns: input.gap_end_ts_ns,
        gap_class,
        holiday_exempt: false,
        backfill_idempotency_key: idem_key,
        status: "OPEN".to_string(),
    }
}

/// Idempotent C11 Lane 2 backfill dispatcher suppressing duplicate backfill storms via BLAKE3 keys.
#[derive(Default)]
pub struct BackfillTriggerDispatcher {
    enqueued_keys: BTreeSet<String>,
}

impl BackfillTriggerDispatcher {
    /// Enqueue a recoverable non-exempt gap once, returning `true` iff a new C11 job was emitted.
    pub fn enqueue_if_recoverable(&mut self, gap: &mut GapRecord) -> bool {
        if gap.holiday_exempt {
            return false;
        }
        let recoverable = matches!(
            gap.gap_class,
            GapClass::ShortBrokerDrop | GapClass::SustainedOutage | GapClass::SilentFeedStall
        );
        if !recoverable {
            return false;
        }
        if self
            .enqueued_keys
            .insert(gap.backfill_idempotency_key.clone())
        {
            gap.status = "BACKFILL_QUEUED".to_string();
            true
        } else {
            false
        }
    }

    /// Number of unique backfill jobs enqueued.
    #[must_use]
    pub fn enqueued_count(&self) -> usize {
        self.enqueued_keys.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_rules::calendar::{HolidaySessionType, MarketHoliday, ist_date_sec_to_utc_ns};
    use tf_rules::lookup::BiTemporalRange;

    #[test]
    fn holiday_exemption_us_dst_mcx_classification_and_dedup_backfill() {
        let mut cal = MarketCalendar::default();
        let republic_day = NaiveDate::from_ymd_opt(2026, 1, 26).expect("day");
        cal.holidays.push(MarketHoliday {
            trading_date_yyyymmdd: 20260126,
            exchange: RulesExchange::Nse,
            segment: MarketSegment::Fno,
            session_type: HolidaySessionType::FullHoliday,
            slots: Vec::new(),
            known_range: BiTemporalRange::unbounded_from(0),
            source_ref: "NSE/HOL/2026".to_string(),
        });

        // 1. NSE holiday -> ExchangeHoliday, holiday_exempt = true, zero backfill enqueued!
        let mut hol_gap = classify_gap(
            &cal,
            DetectedGapInput {
                instrument_key: InstrumentKey(1),
                exchange: RulesExchange::Nse,
                segment: MarketSegment::Fno,
                gap_start_ts_ns: ist_date_sec_to_utc_ns(republic_day, hms(10, 0, 0)),
                gap_end_ts_ns: ist_date_sec_to_utc_ns(republic_day, hms(10, 10, 0)),
                socket_connected_during_gap: false,
            },
        );
        assert_eq!(hol_gap.gap_class, GapClass::ExchangeHoliday);
        assert!(hol_gap.holiday_exempt);

        let mut dispatcher = BackfillTriggerDispatcher::default();
        assert!(!dispatcher.enqueue_if_recoverable(&mut hol_gap));

        // 2. US-DST MCX 23:40 IST: in Summer EDT (close 23:30) -> SessionClosed; in Winter EST (close 23:55) -> live gap!
        let summer = NaiveDate::from_ymd_opt(2026, 7, 15).expect("summer");
        let winter = NaiveDate::from_ymd_opt(2026, 1, 15).expect("winter");
        let mcx_summer = classify_gap(
            &cal,
            DetectedGapInput {
                instrument_key: InstrumentKey(2),
                exchange: RulesExchange::Mcx,
                segment: MarketSegment::Com,
                gap_start_ts_ns: ist_date_sec_to_utc_ns(summer, hms(23, 40, 0)),
                gap_end_ts_ns: ist_date_sec_to_utc_ns(summer, hms(23, 42, 0)),
                socket_connected_during_gap: false,
            },
        );
        assert_eq!(mcx_summer.gap_class, GapClass::SessionClosed);
        assert!(mcx_summer.holiday_exempt);

        let mut mcx_winter = classify_gap(
            &cal,
            DetectedGapInput {
                instrument_key: InstrumentKey(2),
                exchange: RulesExchange::Mcx,
                segment: MarketSegment::Com,
                gap_start_ts_ns: ist_date_sec_to_utc_ns(winter, hms(23, 40, 0)),
                gap_end_ts_ns: ist_date_sec_to_utc_ns(winter, hms(23, 42, 0)),
                socket_connected_during_gap: false,
            },
        );
        assert_eq!(mcx_winter.gap_class, GapClass::ShortBrokerDrop);
        assert!(!mcx_winter.holiday_exempt);

        // 3. SilentFeedStall when socket stayed connected; duplicate enqueue suppressed!
        let mut stall = classify_gap(
            &cal,
            DetectedGapInput {
                instrument_key: InstrumentKey(3),
                exchange: RulesExchange::Nse,
                segment: MarketSegment::Fno,
                gap_start_ts_ns: ist_date_sec_to_utc_ns(winter, hms(11, 0, 0)),
                gap_end_ts_ns: ist_date_sec_to_utc_ns(winter, hms(11, 2, 0)),
                socket_connected_during_gap: true,
            },
        );
        assert_eq!(stall.gap_class, GapClass::SilentFeedStall);
        assert!(dispatcher.enqueue_if_recoverable(&mut mcx_winter));
        assert!(!dispatcher.enqueue_if_recoverable(&mut mcx_winter)); // deduplicated!
        assert!(dispatcher.enqueue_if_recoverable(&mut stall));
        assert_eq!(dispatcher.enqueued_count(), 2);
    }
}
