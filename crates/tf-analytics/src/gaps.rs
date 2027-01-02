//! Market rules holiday-aware gap classifier, `m0022`-aligned gap taxonomy (`GapKind`, `GapSeverity`,
//! `BackfillStrategy`, `BackfillStatus`), and Valkey-locked deduplicated Lane 2 backfill
//! dispatcher (`tf-p1-f12-t4`).

use std::collections::BTreeSet;

use app_cache::CacheStore;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tf_core::instrument::InstrumentKey;
use tf_rules::calendar::{hms, utc_ns_to_ist_date_sec};
use tf_rules::{MarketCalendar, MarketSegment, RulesExchange};
use uuid::Uuid;

use crate::dto::{GapClass, GapRecord};
use crate::error::AnalyticsError;

/// Threshold separating `ShortBrokerDrop` (`<= 5 min`) from `SustainedOutage` (`> 5 min`).
pub const SHORT_BROKER_DROP_MAX_NS: i64 = 5 * 60 * 1_000_000_000;
/// Atomic Valkey backfill lock TTL (`1_800 s` = `30 min`).
pub const BACKFILL_LOCK_TTL_SECS: u64 = 1_800;

/// Exact 10-value gap taxonomy matching `m0022` `data_coverage_gaps.gap_kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GapKind {
    /// Broker WebSocket disconnect during live continuous session.
    BrokerWsDisconnect,
    /// Historical REST fetch rate-limited (`429`).
    RestRateLimited,
    /// Official exchange feed halt.
    ExchangeFeedHalt,
    /// Extended partial-session outage (`> 5 min`).
    PartialSessionOutage,
    /// Missing end-of-day Bhavcopy file.
    MissingBhavcopy,
    /// Missing option-chain snapshot or wing strikes.
    MissingOptionChain,
    /// Corrupt Parquet footer or BLAKE3 manifest checksum mismatch (`P0`).
    CorruptParquetChecksum,
    /// Orphaned `_staging/` temporary file detected.
    StagingOrphanDetected,
    /// Ticks dropped due to excessive exchange-vs-local clock skew.
    ClockSkewDropped,
    /// Unadjusted corporate action detected in series.
    CorpActionUnadjusted,
}

impl GapKind {
    /// Exact SQL `CHECK` enum value.
    #[must_use]
    pub const fn as_sql(self) -> &'static str {
        match self {
            Self::BrokerWsDisconnect => "BROKER_WS_DISCONNECT",
            Self::RestRateLimited => "REST_RATE_LIMITED",
            Self::ExchangeFeedHalt => "EXCHANGE_FEED_HALT",
            Self::PartialSessionOutage => "PARTIAL_SESSION_OUTAGE",
            Self::MissingBhavcopy => "MISSING_BHAVCOPY",
            Self::MissingOptionChain => "MISSING_OPTION_CHAIN",
            Self::CorruptParquetChecksum => "CORRUPT_PARQUET_CHECKSUM",
            Self::StagingOrphanDetected => "STAGING_ORPHAN_DETECTED",
            Self::ClockSkewDropped => "CLOCK_SKEW_DROPPED",
            Self::CorpActionUnadjusted => "CORP_ACTION_UNADJUSTED",
        }
    }
}

/// Gap severity level matching `m0022` `data_coverage_gaps.severity`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GapSeverity {
    /// Critical blocking gap (`LIVE_TRADING` & `MODEL_TRAINING` halted).
    P0,
    /// High-priority gap requiring backfill.
    P1,
    /// Minor non-blocking gap.
    P2,
    /// Informational / holiday-exempt notice.
    Info,
}

impl GapSeverity {
    /// Exact SQL `CHECK` enum value.
    #[must_use]
    pub const fn as_sql(self) -> &'static str {
        match self {
            Self::P0 => "P0",
            Self::P1 => "P1",
            Self::P2 => "P2",
            Self::Info => "INFO",
        }
    }
}

/// Remediation strategy matching `m0022` `data_coverage_gaps.backfill_strategy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BackfillStrategy {
    /// Broker official historical REST API backfill.
    BrokerRest,
    /// Official exchange end-of-day Bhavcopy import.
    ExchangeEod,
    /// Deterministic SVI synthetic gap descriptor.
    SviSynthDescriptor,
    /// Operator manual archive restore/import.
    ManualImport,
    /// No backfill required.
    None,
}

impl BackfillStrategy {
    /// Exact SQL `CHECK` enum value.
    #[must_use]
    pub const fn as_sql(self) -> &'static str {
        match self {
            Self::BrokerRest => "BROKER_REST",
            Self::ExchangeEod => "EXCHANGE_EOD",
            Self::SviSynthDescriptor => "SVI_SYNTH_DESCRIPTOR",
            Self::ManualImport => "MANUAL_IMPORT",
            Self::None => "NONE",
        }
    }
}

/// Gap lifecycle status matching `m0022` `data_coverage_gaps.backfill_status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BackfillStatus {
    /// Open and awaiting backfill.
    Open,
    /// Queued in Lane 2.
    Queued,
    /// Currently downloading/verifying.
    Running,
    /// Resolved with real broker/exchange history.
    ResolvedReal,
    /// Resolved with synthetic SVI descriptor.
    ResolvedSynth,
    /// Ignored because exchange halted/closed.
    IgnoredExchangeHalt,
    /// Last backfill attempt failed (eligible for retry).
    Failed,
}

impl BackfillStatus {
    /// Exact SQL `CHECK` enum value.
    #[must_use]
    pub const fn as_sql(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Queued => "QUEUED",
            Self::Running => "RUNNING",
            Self::ResolvedReal => "RESOLVED_REAL",
            Self::ResolvedSynth => "RESOLVED_SYNTH",
            Self::IgnoredExchangeHalt => "IGNORED_EXCHANGE_HALT",
            Self::Failed => "FAILED",
        }
    }
}

/// Map a [`GapClass`] to canonical `m0022` `(GapKind, GapSeverity, BackfillStrategy)`.
#[must_use]
pub const fn map_gap_class_to_m0022(
    class: GapClass,
    is_corrupt: bool,
) -> (GapKind, GapSeverity, BackfillStrategy) {
    if is_corrupt {
        return (
            GapKind::CorruptParquetChecksum,
            GapSeverity::P0,
            BackfillStrategy::ManualImport,
        );
    }
    match class {
        GapClass::ExchangeHoliday | GapClass::SessionClosed => (
            GapKind::ExchangeFeedHalt,
            GapSeverity::Info,
            BackfillStrategy::None,
        ),
        GapClass::ShortBrokerDrop => (
            GapKind::BrokerWsDisconnect,
            GapSeverity::P2,
            BackfillStrategy::BrokerRest,
        ),
        GapClass::SustainedOutage => (
            GapKind::PartialSessionOutage,
            GapSeverity::P1,
            BackfillStrategy::BrokerRest,
        ),
        GapClass::SilentFeedStall => (
            GapKind::BrokerWsDisconnect,
            GapSeverity::P0,
            BackfillStrategy::BrokerRest,
        ),
        GapClass::BackfillPending => (
            GapKind::BrokerWsDisconnect,
            GapSeverity::P2,
            BackfillStrategy::BrokerRest,
        ),
        GapClass::Unrecoverable => (
            GapKind::PartialSessionOutage,
            GapSeverity::P1,
            BackfillStrategy::SviSynthDescriptor,
        ),
    }
}

/// Raw missing interval emitted by coverage comparison before market rules holiday/session classification.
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

/// Deterministic BLAKE3 idempotency key for job engine backfill deduplication over
/// `(instrument_key, gap_start_ts_ns, gap_end_ts_ns)`.
#[must_use]
pub fn compute_gap_backfill_key(
    instrument_key: InstrumentKey,
    gap_start_ts_ns: i64,
    gap_end_ts_ns: i64,
) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"TF_ANALYTICS_GAP_BACKFILL_V1\0");
    h.update(&instrument_key.0.to_le_bytes());
    h.update(&gap_start_ts_ns.to_le_bytes());
    h.update(&gap_end_ts_ns.to_le_bytes());
    h.finalize().to_hex().to_string()
}

/// Canonical Valkey key guarding concurrent backfills for `gap_id`.
#[must_use]
pub fn backfill_lock_key(gap_id: Uuid) -> String {
    format!("tf:analytics:backfill_lock:{gap_id}")
}

/// Atomically claim the Valkey backfill lock (`SET NX EX 1800`) for `gap_id`.
/// Returns `Ok(true)` if acquired, `Ok(false)` if another backfill already holds the lock.
pub async fn acquire_backfill_lock(
    cache: &dyn CacheStore,
    gap_id: Uuid,
    job_id: Uuid,
) -> Result<bool, AnalyticsError> {
    cache
        .set_nx(
            &backfill_lock_key(gap_id),
            &job_id.to_string(),
            BACKFILL_LOCK_TTL_SECS,
        )
        .await
        .map_err(|e| AnalyticsError::Store(e.to_string()))
}

/// Release the Valkey backfill lock once a job completes or fails.
pub async fn release_backfill_lock(
    cache: &dyn CacheStore,
    gap_id: Uuid,
) -> Result<(), AnalyticsError> {
    cache
        .del(&backfill_lock_key(gap_id))
        .await
        .map_err(|e| AnalyticsError::Store(e.to_string()))
}

/// Returns `true` iff interval duration meets or exceeds `min_gap_detect_secs` (micro-jitter ignored).
#[must_use]
pub const fn meets_min_gap_threshold(duration_secs: u64, min_gap_detect_secs: u32) -> bool {
    duration_secs >= min_gap_detect_secs as u64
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

/// Classify a detected missing interval against exchange calendars & US-DST MCX sessions.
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

/// Idempotent Lane 2 backfill dispatcher suppressing duplicate backfill storms via BLAKE3 keys.
#[derive(Default)]
pub struct BackfillTriggerDispatcher {
    enqueued_keys: BTreeSet<String>,
}

impl BackfillTriggerDispatcher {
    /// Enqueue a recoverable non-exempt gap once, returning `true` iff a new job was emitted.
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
    use app_cache::InMemoryCache;
    use tf_rules::calendar::{HolidaySessionType, MarketHoliday, ist_date_sec_to_utc_ns};
    use tf_rules::lookup::BiTemporalRange;

    #[tokio::test]
    async fn holiday_exemption_us_dst_mcx_classification_and_dedup_backfill() {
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
        assert!(!dispatcher.enqueue_if_recoverable(&mut mcx_winter));
        assert!(dispatcher.enqueue_if_recoverable(&mut stall));
        assert_eq!(dispatcher.enqueued_count(), 2);

        // Valkey atomic lock rejects concurrent caller.
        let cache = InMemoryCache::default();
        let gid = Uuid::now_v7();
        assert!(
            acquire_backfill_lock(&cache, gid, Uuid::now_v7())
                .await
                .expect("lock1")
        );
        assert!(
            !acquire_backfill_lock(&cache, gid, Uuid::now_v7())
                .await
                .expect("lock2 contended")
        );
        release_backfill_lock(&cache, gid).await.expect("unlock");
        assert!(
            acquire_backfill_lock(&cache, gid, Uuid::now_v7())
                .await
                .expect("reacquire")
        );
        assert!(!meets_min_gap_threshold(45, 60));
        assert!(meets_min_gap_threshold(60, 60));
    }
}
