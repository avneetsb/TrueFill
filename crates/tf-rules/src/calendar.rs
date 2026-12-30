//! Per-segment Indian exchange calendars (`NSE`, `BSE`, `MCX`), automatic US-DST MCX evening
//! close transitions (`23:30 IST` EDT vs `23:55 IST` EST, `2020–2030`), Muhurat and multi-slot
//! Special Saturday DR windows, and per-broker AMO eligibility with configurable safety buffers.

use chrono::{Datelike, NaiveDate, NaiveTime, TimeZone, Timelike, Utc};
use serde::{Deserialize, Serialize};
use tf_core::BrokerId;
use tf_core::time::{IstTimestamp, TradingDate, mcx_close_ist};

use crate::lookup::BiTemporalRange;
use crate::{MarketSegment, RulesError, RulesExchange};

/// Fixed IST offset (`UTC+05:30 = +19_800 s`).
pub const IST_OFFSET_SECS: i64 = 5 * 3_600 + 30 * 60;
/// Nanoseconds per second.
pub const NS_PER_SEC: i64 = 1_000_000_000;
/// Default safety guard before NSE/BSE EQ pre-open random close (`09:06:55 IST`).
pub const DEFAULT_PREOPEN_GUARD_SEC: u32 = 5;
/// Default broker AMO cutoff safety buffer (`120 s`).
pub const DEFAULT_AMO_SAFETY_BUFFER_SEC: u32 = 120;

/// Exact Indian exchange session phase (`FR-C10-01`).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SessionPhase {
    /// Exchange closed (weekend or full holiday).
    Holiday = 0,
    /// Pre-market prep window (`09:00–09:15 IST` for F&O).
    PreMarketPrep = 1,
    /// Equity pre-open order entry (`09:00:00–09:07:00 IST`, orders blocked after `09:06:55`).
    PreOpenEntry = 2,
    /// Equity pre-open random close (`09:07:00–09:08:00 IST`).
    PreOpenRandomClose = 3,
    /// Equity pre-open equilibrium order matching (`09:08:00–09:12:00 IST`).
    PreOpenMatch = 4,
    /// Equity pre-open buffer (`09:12:00–09:15:00 IST`).
    PreOpenBuffer = 5,
    /// Continuous live trading session.
    Continuous = 6,
    /// MIS square-off warning window (`15:10 IST` NSE/BSE, `close - 25m` MCX).
    MisWarning = 7,
    /// MIS hard cutoff window (`15:15–15:20 IST` NSE/BSE, `close - 15m` MCX).
    MisCutoff = 8,
    /// Equity closing price calculation (`15:30–15:40 IST`).
    CloseCalc = 9,
    /// Equity post-close fixed-price session (`15:40–16:00 IST`).
    ClosingSession = 10,
    /// Exchange post-close settlement window.
    PostClose = 11,
    /// After-Market Order (AMO) acceptance window.
    AmoWindow = 12,
}

/// Holiday or special session classification matching `m0007` `market_holidays.session_type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HolidaySessionType {
    /// Exchange completely closed for the entire date.
    FullHoliday,
    /// Morning session closed; MCX evening (`17:00–close`) open.
    MorningClosedEveningOpen,
    /// Shortened trading session defined by explicit `SessionSlot`s.
    HalfDay,
    /// Diwali Muhurat trading slot(s).
    Muhurat,
    /// Special Saturday (Union Budget or Disaster Recovery live switchover) with 1+ slots.
    SpecialOpen,
    /// Clearing settlement holiday (markets open; certain brokers disable EQ AMO).
    SettlementHoliday,
}

/// Explicit intraday slot override (`market_session_slots`, IST seconds since midnight).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SessionSlot {
    /// 1-based slot index (supports multi-slot Saturday DR sessions).
    pub slot_index: u8,
    /// Optional pre-open start in IST seconds since midnight.
    pub pre_open_ist_sec: Option<u32>,
    /// Continuous open in IST seconds since midnight.
    pub open_ist_sec: u32,
    /// MIS warning in IST seconds since midnight.
    pub mis_warn_ist_sec: u32,
    /// MIS cutoff in IST seconds since midnight.
    pub mis_cutoff_ist_sec: u32,
    /// Continuous close in IST seconds since midnight.
    pub close_ist_sec: u32,
}

/// Bi-temporal market holiday / special-session record (`market_holidays`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketHoliday {
    /// Exchange covered by this record.
    pub exchange: RulesExchange,
    /// Segment covered by this record.
    pub segment: MarketSegment,
    /// Civil IST trading date (`YYYYMMDD` integer for deterministic sorting).
    pub trading_date_yyyymmdd: u32,
    /// Session classification.
    pub session_type: HolidaySessionType,
    /// Explicit session slots (used for `Muhurat`, `SpecialOpen`, `HalfDay`).
    pub slots: Vec<SessionSlot>,
    /// Knowledge interval `[known_from, known_until)` in UTC ns.
    pub known_range: BiTemporalRange,
    /// Exchange circular reference.
    pub source_ref: String,
}

/// Per-broker bi-temporal AMO and MIS cutoff configuration (`broker_session_windows`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerSessionWindow {
    /// Owning broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`, `Sim=255`).
    pub broker_id: BrokerId,
    /// Exchange covered.
    pub exchange: RulesExchange,
    /// Segment covered.
    pub segment: MarketSegment,
    /// AMO window open time (IST seconds since midnight; may exceed `amo_close_ist_sec` overnight).
    pub amo_open_ist_sec: u32,
    /// AMO window close time (IST seconds since midnight).
    pub amo_close_ist_sec: u32,
    /// Broker MIS auto-square-off cutoff (IST seconds since midnight).
    pub mis_cutoff_ist_sec: u32,
    /// Whether this broker accepts AMOs on settlement holidays.
    pub allow_settlement_holiday: bool,
    /// Effective interval `[valid_from, valid_until)` in UTC ns.
    pub valid_range: BiTemporalRange,
    /// Knowledge interval `[known_from, known_until)` in UTC ns.
    pub known_range: BiTemporalRange,
    /// Source reference.
    pub source_ref: String,
}

/// Reason an AMO order is ineligible at a given timestamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AmoRejectReason {
    /// Inside exchange pre-open / opening blackout (`08:55–09:15 IST`) or live continuous hours.
    BlackoutWindow,
    /// Within configured `TF_C10_AMO_SAFETY_BUFFER_SEC` of broker AMO cutoff.
    SafetyBufferGuard,
    /// Broker disables AMOs on clearing settlement holidays.
    SettlementHoliday,
    /// No configured broker window exists for `(broker_id, exchange, segment)`.
    UnconfiguredWindow,
}

/// Result of evaluating per-broker AMO eligibility (`FR-C10-02`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AmoEligibility {
    /// Whether AMO submission is safely allowed right now.
    pub allowed: bool,
    /// UTC nanosecond timestamp when the current or next AMO window opens.
    pub window_opens_ns: i64,
    /// UTC nanosecond timestamp of the buffered safe cutoff (`amo_close - safety_buffer`).
    pub safe_cutoff_ns: i64,
    /// Deterministic rejection reason when `allowed == false`.
    pub rejection_reason: Option<AmoRejectReason>,
}

/// Trigger specification used by C11 Market-Calendar Cron DSL (`C10Calendar::next_fire_utc`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketTriggerSpec {
    /// Target exchange.
    pub exchange: RulesExchange,
    /// Target segment.
    pub segment: MarketSegment,
    /// IST wall-clock time-of-day in seconds since midnight (e.g. `08:30:00 = 30_600`).
    pub ist_sec_of_day: u32,
    /// If `true`, only fires on open trading days (skips weekends and `FullHoliday`).
    pub trading_days_only: bool,
}

/// Snapshot of all 6 independent Indian exchange-segment session states at one instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveSessionState {
    /// `NSE:EQ` session phase.
    pub nse_eq: SessionPhase,
    /// `NSE:FNO` session phase.
    pub nse_fno: SessionPhase,
    /// `BSE:EQ` session phase.
    pub bse_eq: SessionPhase,
    /// `BSE:FNO` session phase.
    pub bse_fno: SessionPhase,
    /// `MCX:COM` session phase (US-DST aware).
    pub mcx_com: SessionPhase,
    /// `MCX:AGRI` session phase (fixed `17:00 IST` close).
    pub mcx_agri: SessionPhase,
    /// MCX evening close for this IST trading date (`84_600` = `23:30` EDT or `86_100` = `23:55` EST).
    pub mcx_close_ist_sec: u32,
    /// `true` whenever any exchange segment is in `PreOpen*`, `Continuous`, `MisWarning`, or `MisCutoff`.
    pub any_live_exchange_active: bool,
    /// Drives C12 P2/P3 quiet-hours suppression (`22:00–07:00 IST` when no live exchange active).
    pub is_quiet_hours: bool,
    /// Next session phase transition timestamp in UTC nanoseconds.
    pub next_transition_ns: i64,
}

/// Calendar facade consumed by C11 (Cron DSL, Lane 3 preemption) and C12 (quiet hours).
pub trait C10Calendar: Send + Sync {
    /// Verifies holiday calendar coverage covers `[from, to]` (`PRE-C10-04`).
    fn verify_coverage(&self, from: NaiveDate, to: NaiveDate) -> Result<(), RulesError>;

    /// Computes next UTC nanosecond trigger matching `spec` strictly after `after_ns`.
    fn next_fire_utc(
        &self,
        spec: &MarketTriggerSpec,
        after_ns: i64,
    ) -> Result<Option<i64>, RulesError>;

    /// Evaluates active session states across all 6 Indian `(exchange, segment)` pairs at `now_ns`.
    fn active_session_state(&self, now_ns: i64) -> ActiveSessionState;
}

/// Pure, deterministic Indian exchange calendar (`NSE`, `BSE`, `MCX`) with US-DST resolution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketCalendar {
    /// Sorted holiday & special-session records.
    pub holidays: Vec<MarketHoliday>,
    /// Sorted per-broker AMO and MIS windows.
    pub broker_windows: Vec<BrokerSessionWindow>,
    /// Maximum civil date (`YYYYMMDD`) verified covered by loaded holiday circulars.
    pub max_covered_yyyymmdd: u32,
    /// Configurable AMO cutoff safety buffer in seconds (`TF_C10_AMO_SAFETY_BUFFER_SEC`).
    pub amo_safety_buffer_sec: u32,
    /// Configurable EQ pre-open cutoff guard in seconds (`TF_C10_PREOPEN_ORDER_CUTOFF_GUARD_SEC`).
    pub preopen_guard_sec: u32,
}

impl Default for MarketCalendar {
    fn default() -> Self {
        Self::with_default_broker_windows(20301231)
    }
}

impl MarketCalendar {
    /// Constructs a baseline calendar populated with canonical Dhan/Zerodha/Fyers AMO windows.
    #[must_use]
    pub fn with_default_broker_windows(max_covered_yyyymmdd: u32) -> Self {
        let all_time = BiTemporalRange::unbounded_from(0);
        let mut broker_windows = Vec::new();
        for ex in [RulesExchange::Nse, RulesExchange::Bse] {
            // Dhan (1): 15:45 - 08:57 EQ & FNO, MIS 15:20
            for seg in [MarketSegment::Eq, MarketSegment::Fno] {
                broker_windows.push(BrokerSessionWindow {
                    broker_id: BrokerId::Dhan,
                    exchange: ex,
                    segment: seg,
                    amo_open_ist_sec: hms(15, 45, 0),
                    amo_close_ist_sec: hms(8, 57, 0),
                    mis_cutoff_ist_sec: hms(15, 20, 0),
                    allow_settlement_holiday: true,
                    valid_range: all_time,
                    known_range: all_time,
                    source_ref: "C10_BASELINE_DHAN".to_string(),
                });
            }
            // Zerodha (2): EQ 15:45-08:57 (closed settlement holiday), FNO 15:45-09:10, MIS 15:20
            broker_windows.push(BrokerSessionWindow {
                broker_id: BrokerId::Zerodha,
                exchange: ex,
                segment: MarketSegment::Eq,
                amo_open_ist_sec: hms(15, 45, 0),
                amo_close_ist_sec: hms(8, 57, 0),
                mis_cutoff_ist_sec: hms(15, 20, 0),
                allow_settlement_holiday: false,
                valid_range: all_time,
                known_range: all_time,
                source_ref: "C10_BASELINE_ZERODHA_EQ".to_string(),
            });
            broker_windows.push(BrokerSessionWindow {
                broker_id: BrokerId::Zerodha,
                exchange: ex,
                segment: MarketSegment::Fno,
                amo_open_ist_sec: hms(15, 45, 0),
                amo_close_ist_sec: hms(9, 10, 0),
                mis_cutoff_ist_sec: hms(15, 20, 0),
                allow_settlement_holiday: true,
                valid_range: all_time,
                known_range: all_time,
                source_ref: "C10_BASELINE_ZERODHA_FNO".to_string(),
            });
            // Fyers (3): 16:00 - 08:55, MIS 15:15
            for seg in [MarketSegment::Eq, MarketSegment::Fno] {
                broker_windows.push(BrokerSessionWindow {
                    broker_id: BrokerId::Fyers,
                    exchange: ex,
                    segment: seg,
                    amo_open_ist_sec: hms(16, 0, 0),
                    amo_close_ist_sec: hms(8, 55, 0),
                    mis_cutoff_ist_sec: hms(15, 15, 0),
                    allow_settlement_holiday: false,
                    valid_range: all_time,
                    known_range: all_time,
                    source_ref: "C10_BASELINE_FYERS".to_string(),
                });
            }
        }
        // MCX COM AMO windows
        broker_windows.push(BrokerSessionWindow {
            broker_id: BrokerId::Fyers,
            exchange: RulesExchange::Mcx,
            segment: MarketSegment::Com,
            amo_open_ist_sec: hms(0, 0, 0),
            amo_close_ist_sec: hms(8, 55, 0),
            mis_cutoff_ist_sec: hms(23, 0, 0),
            allow_settlement_holiday: true,
            valid_range: all_time,
            known_range: all_time,
            source_ref: "C10_BASELINE_FYERS_MCX".to_string(),
        });
        broker_windows.push(BrokerSessionWindow {
            broker_id: BrokerId::Dhan,
            exchange: RulesExchange::Mcx,
            segment: MarketSegment::Com,
            amo_open_ist_sec: hms(23, 35, 0),
            amo_close_ist_sec: hms(8, 57, 0),
            mis_cutoff_ist_sec: hms(23, 15, 0),
            allow_settlement_holiday: true,
            valid_range: all_time,
            known_range: all_time,
            source_ref: "C10_BASELINE_DHAN_MCX".to_string(),
        });
        broker_windows.push(BrokerSessionWindow {
            broker_id: BrokerId::Zerodha,
            exchange: RulesExchange::Mcx,
            segment: MarketSegment::Com,
            amo_open_ist_sec: hms(23, 35, 0),
            amo_close_ist_sec: hms(8, 57, 0),
            mis_cutoff_ist_sec: hms(23, 15, 0),
            allow_settlement_holiday: true,
            valid_range: all_time,
            known_range: all_time,
            source_ref: "C10_BASELINE_ZERODHA_MCX".to_string(),
        });

        Self {
            holidays: Vec::new(),
            broker_windows,
            max_covered_yyyymmdd,
            amo_safety_buffer_sec: DEFAULT_AMO_SAFETY_BUFFER_SEC,
            preopen_guard_sec: DEFAULT_PREOPEN_GUARD_SEC,
        }
    }

    /// Computes MCX non-agri evening close in IST seconds since midnight (`84_600` = `23:30` EDT
    /// during US DST, `86_100` = `23:55` EST during US Standard Time) via `tf_core::time`.
    #[must_use]
    pub fn mcx_evening_close_ist_sec(date: NaiveDate) -> u32 {
        let td = TradingDate::new(date.year() as i16, date.month() as u8, date.day() as u8);
        if let Ok(td) = td
            && let Ok(close_ts) = mcx_close_ist(td)
            && let Ok((h, m, s)) = close_ts.ist_hms()
        {
            return hms(u32::from(h), u32::from(m), u32::from(s));
        }
        // Conservative fallback (earlier 23:30 IST close) if date outside jiff range.
        hms(23, 30, 0)
    }

    /// Finds the active holiday/special-session entry for `(exchange, segment, date)` as known at `knowledge_ts_ns`.
    #[must_use]
    pub fn holiday_as_of(
        &self,
        exchange: RulesExchange,
        segment: MarketSegment,
        date: NaiveDate,
        knowledge_ts_ns: i64,
    ) -> Option<&MarketHoliday> {
        let ymd = date_to_yyyymmdd(date);
        self.holidays.iter().find(|h| {
            h.exchange == exchange
                && h.segment == segment
                && h.trading_date_yyyymmdd == ymd
                && h.known_range.contains(knowledge_ts_ns)
        })
    }

    /// Returns `true` if `(exchange, segment)` has at least one open continuous trading slot on `date`.
    #[must_use]
    pub fn is_trading_day(
        &self,
        exchange: RulesExchange,
        segment: MarketSegment,
        date: NaiveDate,
        knowledge_ts_ns: i64,
    ) -> bool {
        if let Some(hol) = self.holiday_as_of(exchange, segment, date, knowledge_ts_ns) {
            return match hol.session_type {
                HolidaySessionType::FullHoliday => false,
                HolidaySessionType::MorningClosedEveningOpen => {
                    exchange == RulesExchange::Mcx && segment == MarketSegment::Com
                }
                HolidaySessionType::HalfDay
                | HolidaySessionType::Muhurat
                | HolidaySessionType::SpecialOpen
                | HolidaySessionType::SettlementHoliday => true,
            };
        }
        !matches!(date.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun)
    }

    /// Evaluates the exact [`SessionPhase`] for `(exchange, segment)` at `utc_ts_ns`.
    #[must_use]
    pub fn session_phase(
        &self,
        exchange: RulesExchange,
        segment: MarketSegment,
        utc_ts_ns: i64,
        knowledge_ts_ns: i64,
    ) -> SessionPhase {
        let (date, sec) = utc_ns_to_ist_date_sec(utc_ts_ns);
        let hol = self.holiday_as_of(exchange, segment, date, knowledge_ts_ns);

        if let Some(h) = hol {
            match h.session_type {
                HolidaySessionType::FullHoliday => return SessionPhase::Holiday,
                HolidaySessionType::Muhurat
                | HolidaySessionType::SpecialOpen
                | HolidaySessionType::HalfDay => {
                    return eval_explicit_slots(&h.slots, sec);
                }
                HolidaySessionType::MorningClosedEveningOpen => {
                    if exchange == RulesExchange::Mcx && segment == MarketSegment::Com {
                        let close = Self::mcx_evening_close_ist_sec(date);
                        return eval_mcx_evening_only(sec, close);
                    }
                    return SessionPhase::Holiday;
                }
                HolidaySessionType::SettlementHoliday => {
                    // Normal trading session; AMO check inspects settlement holiday separately.
                }
            }
        } else if matches!(date.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun) {
            return SessionPhase::Holiday;
        }

        match (exchange, segment) {
            (RulesExchange::Nse | RulesExchange::Bse, MarketSegment::Eq) => eval_eq_regular(sec),
            (RulesExchange::Nse | RulesExchange::Bse, MarketSegment::Fno) => eval_fno_regular(sec),
            (RulesExchange::Mcx, MarketSegment::Com) => {
                let close = Self::mcx_evening_close_ist_sec(date);
                eval_mcx_com_regular(sec, close)
            }
            (RulesExchange::Mcx, MarketSegment::Agri) => eval_mcx_agri_regular(sec),
            _ => SessionPhase::Holiday,
        }
    }

    /// Returns `true` if new EQ pre-open order entry is permitted (strictly before `09:07:00 - guard`).
    #[must_use]
    pub fn preopen_order_entry_allowed(
        &self,
        exchange: RulesExchange,
        segment: MarketSegment,
        utc_ts_ns: i64,
        knowledge_ts_ns: i64,
    ) -> bool {
        if segment != MarketSegment::Eq {
            return false;
        }
        let phase = self.session_phase(exchange, segment, utc_ts_ns, knowledge_ts_ns);
        if phase != SessionPhase::PreOpenEntry {
            return false;
        }
        let (_, sec) = utc_ns_to_ist_date_sec(utc_ts_ns);
        let cutoff = hms(9, 7, 0).saturating_sub(self.preopen_guard_sec);
        sec < cutoff
    }

    /// Evaluates per-broker AMO eligibility with safety buffer (`FR-C10-02`).
    #[must_use]
    pub fn amo_eligibility(
        &self,
        broker_id: BrokerId,
        exchange: RulesExchange,
        segment: MarketSegment,
        utc_ts_ns: i64,
        knowledge_ts_ns: i64,
    ) -> AmoEligibility {
        let Some(win) = self.broker_windows.iter().find(|w| {
            w.broker_id == broker_id
                && w.exchange == exchange
                && w.segment == segment
                && w.valid_range.contains(utc_ts_ns)
                && w.known_range.contains(knowledge_ts_ns)
        }) else {
            return AmoEligibility {
                allowed: false,
                window_opens_ns: utc_ts_ns,
                safe_cutoff_ns: utc_ts_ns,
                rejection_reason: Some(AmoRejectReason::UnconfiguredWindow),
            };
        };

        let (date, sec) = utc_ns_to_ist_date_sec(utc_ts_ns);
        let is_settle_hol = self
            .holiday_as_of(exchange, segment, date, knowledge_ts_ns)
            .is_some_and(|h| h.session_type == HolidaySessionType::SettlementHoliday);
        let safe_close_sec = win
            .amo_close_ist_sec
            .saturating_sub(self.amo_safety_buffer_sec);

        let midnight_utc_ns = ist_date_sec_to_utc_ns(date, 0);
        let opens_ns = midnight_utc_ns + i64::from(win.amo_open_ist_sec) * NS_PER_SEC;
        let next_day_offset =
            if win.amo_open_ist_sec > win.amo_close_ist_sec && sec >= win.amo_open_ist_sec {
                86_400 * NS_PER_SEC
            } else {
                0
            };
        let safe_cutoff_ns =
            midnight_utc_ns + next_day_offset + i64::from(safe_close_sec) * NS_PER_SEC;

        if is_settle_hol && !win.allow_settlement_holiday {
            return AmoEligibility {
                allowed: false,
                window_opens_ns: opens_ns,
                safe_cutoff_ns,
                rejection_reason: Some(AmoRejectReason::SettlementHoliday),
            };
        }

        let in_raw_window = if win.amo_open_ist_sec <= win.amo_close_ist_sec {
            sec >= win.amo_open_ist_sec && sec < win.amo_close_ist_sec
        } else {
            sec >= win.amo_open_ist_sec || sec < win.amo_close_ist_sec
        };

        if !in_raw_window {
            return AmoEligibility {
                allowed: false,
                window_opens_ns: opens_ns,
                safe_cutoff_ns,
                rejection_reason: Some(AmoRejectReason::BlackoutWindow),
            };
        }

        // Reject within safety buffer before amo_close_ist_sec (equality at safe_close_sec rejected).
        let in_safety_guard = sec >= safe_close_sec && sec < win.amo_close_ist_sec;
        if in_safety_guard {
            return AmoEligibility {
                allowed: false,
                window_opens_ns: opens_ns,
                safe_cutoff_ns,
                rejection_reason: Some(AmoRejectReason::SafetyBufferGuard),
            };
        }

        AmoEligibility {
            allowed: true,
            window_opens_ns: opens_ns,
            safe_cutoff_ns,
            rejection_reason: None,
        }
    }

    /// Computes next session boundary UTC nanosecond timestamp strictly after `utc_ts_ns`.
    #[must_use]
    pub fn next_transition_ns(
        &self,
        exchange: RulesExchange,
        segment: MarketSegment,
        utc_ts_ns: i64,
        knowledge_ts_ns: i64,
    ) -> i64 {
        let (date, sec) = utc_ns_to_ist_date_sec(utc_ts_ns);
        let boundaries = self.day_boundaries_ist_sec(exchange, segment, date, knowledge_ts_ns);
        for b in boundaries {
            if b > sec {
                return ist_date_sec_to_utc_ns(date, b);
            }
        }
        // Next calendar day's first boundary
        if let Some(next_day) = date.succ_opt() {
            let next_bounds =
                self.day_boundaries_ist_sec(exchange, segment, next_day, knowledge_ts_ns);
            if let Some(&first) = next_bounds.first() {
                return ist_date_sec_to_utc_ns(next_day, first);
            }
            return ist_date_sec_to_utc_ns(next_day, 0);
        }
        utc_ts_ns + 86_400 * NS_PER_SEC
    }

    fn day_boundaries_ist_sec(
        &self,
        exchange: RulesExchange,
        segment: MarketSegment,
        date: NaiveDate,
        knowledge_ts_ns: i64,
    ) -> Vec<u32> {
        if let Some(h) = self.holiday_as_of(exchange, segment, date, knowledge_ts_ns) {
            match h.session_type {
                HolidaySessionType::FullHoliday => return Vec::new(),
                HolidaySessionType::Muhurat
                | HolidaySessionType::SpecialOpen
                | HolidaySessionType::HalfDay => {
                    let mut out = Vec::new();
                    for s in &h.slots {
                        if let Some(pre) = s.pre_open_ist_sec {
                            out.push(pre);
                        }
                        out.push(s.open_ist_sec);
                        out.push(s.mis_warn_ist_sec);
                        out.push(s.mis_cutoff_ist_sec);
                        out.push(s.close_ist_sec);
                    }
                    out.sort_unstable();
                    out.dedup();
                    return out;
                }
                HolidaySessionType::MorningClosedEveningOpen => {
                    if exchange == RulesExchange::Mcx && segment == MarketSegment::Com {
                        let close = Self::mcx_evening_close_ist_sec(date);
                        return vec![hms(17, 0, 0), close - 25 * 60, close - 15 * 60, close];
                    }
                    return Vec::new();
                }
                HolidaySessionType::SettlementHoliday => {}
            }
        } else if matches!(date.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun) {
            return Vec::new();
        }
        match (exchange, segment) {
            (RulesExchange::Nse | RulesExchange::Bse, MarketSegment::Eq) => vec![
                hms(9, 0, 0),
                hms(9, 7, 0),
                hms(9, 8, 0),
                hms(9, 12, 0),
                hms(9, 15, 0),
                hms(15, 10, 0),
                hms(15, 15, 0),
                hms(15, 30, 0),
                hms(15, 40, 0),
                hms(16, 0, 0),
            ],
            (RulesExchange::Nse | RulesExchange::Bse, MarketSegment::Fno) => vec![
                hms(9, 0, 0),
                hms(9, 15, 0),
                hms(15, 10, 0),
                hms(15, 15, 0),
                hms(15, 30, 0),
                hms(16, 0, 0),
            ],
            (RulesExchange::Mcx, MarketSegment::Com) => {
                let close = Self::mcx_evening_close_ist_sec(date);
                vec![
                    hms(9, 0, 0),
                    hms(17, 0, 0),
                    close - 25 * 60,
                    close - 15 * 60,
                    close,
                ]
            }
            (RulesExchange::Mcx, MarketSegment::Agri) => {
                vec![hms(9, 0, 0), hms(16, 35, 0), hms(16, 45, 0), hms(17, 0, 0)]
            }
            _ => Vec::new(),
        }
    }
}

impl C10Calendar for MarketCalendar {
    fn verify_coverage(&self, from: NaiveDate, to: NaiveDate) -> Result<(), RulesError> {
        if to < from {
            return Err(RulesError::CalendarCoverageGap(format!(
                "invalid coverage range {from}..{to}"
            )));
        }
        let target = date_to_yyyymmdd(to);
        if self.max_covered_yyyymmdd < target {
            return Err(RulesError::CalendarCoverageGap(format!(
                "calendar horizon {} < required {}",
                self.max_covered_yyyymmdd, target
            )));
        }
        Ok(())
    }

    fn next_fire_utc(
        &self,
        spec: &MarketTriggerSpec,
        after_ns: i64,
    ) -> Result<Option<i64>, RulesError> {
        let (mut date, _) = utc_ns_to_ist_date_sec(after_ns);
        for _ in 0..370 {
            let open_ok = !spec.trading_days_only
                || self.is_trading_day(spec.exchange, spec.segment, date, after_ns);
            if open_ok {
                let candidate = ist_date_sec_to_utc_ns(date, spec.ist_sec_of_day);
                if candidate > after_ns {
                    return Ok(Some(candidate));
                }
            }
            let Some(next) = date.succ_opt() else {
                break;
            };
            date = next;
        }
        Ok(None)
    }

    fn active_session_state(&self, now_ns: i64) -> ActiveSessionState {
        let (date, sec) = utc_ns_to_ist_date_sec(now_ns);
        let nse_eq = self.session_phase(RulesExchange::Nse, MarketSegment::Eq, now_ns, now_ns);
        let nse_fno = self.session_phase(RulesExchange::Nse, MarketSegment::Fno, now_ns, now_ns);
        let bse_eq = self.session_phase(RulesExchange::Bse, MarketSegment::Eq, now_ns, now_ns);
        let bse_fno = self.session_phase(RulesExchange::Bse, MarketSegment::Fno, now_ns, now_ns);
        let mcx_com = self.session_phase(RulesExchange::Mcx, MarketSegment::Com, now_ns, now_ns);
        let mcx_agri = self.session_phase(RulesExchange::Mcx, MarketSegment::Agri, now_ns, now_ns);
        let mcx_close_ist_sec = Self::mcx_evening_close_ist_sec(date);

        let phases = [nse_eq, nse_fno, bse_eq, bse_fno, mcx_com, mcx_agri];
        let any_live_exchange_active = phases.iter().any(|p| is_live_phase(*p));
        let is_quiet_hours =
            !any_live_exchange_active && !(hms(7, 0, 0)..hms(22, 0, 0)).contains(&sec);

        let pairs = [
            (RulesExchange::Nse, MarketSegment::Eq),
            (RulesExchange::Nse, MarketSegment::Fno),
            (RulesExchange::Bse, MarketSegment::Eq),
            (RulesExchange::Bse, MarketSegment::Fno),
            (RulesExchange::Mcx, MarketSegment::Com),
            (RulesExchange::Mcx, MarketSegment::Agri),
        ];
        let next_transition_ns = pairs
            .iter()
            .map(|&(ex, seg)| self.next_transition_ns(ex, seg, now_ns, now_ns))
            .min()
            .unwrap_or(now_ns + 60 * NS_PER_SEC);

        ActiveSessionState {
            nse_eq,
            nse_fno,
            bse_eq,
            bse_fno,
            mcx_com,
            mcx_agri,
            mcx_close_ist_sec,
            any_live_exchange_active,
            is_quiet_hours,
            next_transition_ns,
        }
    }
}

/// Boot self-test `PRE-C10-02`: asserts exact US spring-forward (`23:30 IST` EDT) and fall-back
/// (`23:55 IST` EST) transitions across every year from `2020` through `2030`.
///
/// # Errors
/// Returns [`RulesError::TimezoneSelfTestFailed`] if bundled IANA `America/New_York` rules
/// disagree with expected US DST second-Sunday-of-March / first-Sunday-of-November transitions.
pub fn verify_us_dst_mcx_2020_2030() -> Result<(), RulesError> {
    for year in 2020..=2030 {
        let spring = nth_weekday_of_month(year, 3, chrono::Weekday::Sun, 2).ok_or_else(|| {
            RulesError::TimezoneSelfTestFailed(format!("missing March 2nd Sunday for {year}"))
        })?;
        let fall = nth_weekday_of_month(year, 11, chrono::Weekday::Sun, 1).ok_or_else(|| {
            RulesError::TimezoneSelfTestFailed(format!("missing Nov 1st Sunday for {year}"))
        })?;

        let day_before_spring = spring.pred_opt().ok_or_else(|| {
            RulesError::TimezoneSelfTestFailed(format!("pred date failed for {spring}"))
        })?;
        let day_after_spring = spring.succ_opt().ok_or_else(|| {
            RulesError::TimezoneSelfTestFailed(format!("succ date failed for {spring}"))
        })?;
        let day_before_fall = fall.pred_opt().ok_or_else(|| {
            RulesError::TimezoneSelfTestFailed(format!("pred date failed for {fall}"))
        })?;
        let day_after_fall = fall.succ_opt().ok_or_else(|| {
            RulesError::TimezoneSelfTestFailed(format!("succ date failed for {fall}"))
        })?;

        if MarketCalendar::mcx_evening_close_ist_sec(day_before_spring) != hms(23, 55, 0) {
            return Err(RulesError::TimezoneSelfTestFailed(format!(
                "{day_before_spring} expected 23:55 IST (EST)"
            )));
        }
        if MarketCalendar::mcx_evening_close_ist_sec(day_after_spring) != hms(23, 30, 0) {
            return Err(RulesError::TimezoneSelfTestFailed(format!(
                "{day_after_spring} expected 23:30 IST (EDT)"
            )));
        }
        if MarketCalendar::mcx_evening_close_ist_sec(day_before_fall) != hms(23, 30, 0) {
            return Err(RulesError::TimezoneSelfTestFailed(format!(
                "{day_before_fall} expected 23:30 IST (EDT)"
            )));
        }
        if MarketCalendar::mcx_evening_close_ist_sec(day_after_fall) != hms(23, 55, 0) {
            return Err(RulesError::TimezoneSelfTestFailed(format!(
                "{day_after_fall} expected 23:55 IST (EST)"
            )));
        }
    }
    Ok(())
}

/// Converts `(hour, minute, second)` into seconds since midnight.
#[inline]
#[must_use]
pub const fn hms(h: u32, m: u32, s: u32) -> u32 {
    h * 3_600 + m * 60 + s
}

/// Converts `NaiveDate` to compact `YYYYMMDD` integer.
#[inline]
#[must_use]
pub fn date_to_yyyymmdd(d: NaiveDate) -> u32 {
    (d.year() as u32) * 10_000 + d.month() * 100 + d.day()
}

/// Converts IST `(date, sec_of_day)` into UTC nanoseconds.
#[must_use]
pub fn ist_date_sec_to_utc_ns(date: NaiveDate, ist_sec_of_day: u32) -> i64 {
    let clamped = ist_sec_of_day.min(86_399);
    let h = clamped / 3_600;
    let m = (clamped % 3_600) / 60;
    let s = clamped % 60;
    let time = NaiveTime::from_hms_opt(h, m, s).unwrap_or(NaiveTime::MIN);
    let naive_ist = date.and_time(time);
    let utc_secs = naive_ist.and_utc().timestamp() - IST_OFFSET_SECS;
    utc_secs.saturating_mul(NS_PER_SEC)
}

/// Converts UTC nanoseconds into IST `(NaiveDate, sec_of_day)`.
#[must_use]
pub fn utc_ns_to_ist_date_sec(utc_ts_ns: i64) -> (NaiveDate, u32) {
    let utc_secs = utc_ts_ns.div_euclid(NS_PER_SEC);
    let ist_secs = utc_secs + IST_OFFSET_SECS;
    let dt = Utc
        .timestamp_opt(ist_secs, 0)
        .single()
        .unwrap_or(chrono::DateTime::UNIX_EPOCH);
    let t = dt.time();
    let sec = t.hour() * 3_600 + t.minute() * 60 + t.second();
    (dt.date_naive(), sec)
}

/// Returns `true` when `phase` represents active pre-open or continuous market trading.
#[inline]
#[must_use]
pub const fn is_live_phase(phase: SessionPhase) -> bool {
    matches!(
        phase,
        SessionPhase::PreOpenEntry
            | SessionPhase::PreOpenRandomClose
            | SessionPhase::PreOpenMatch
            | SessionPhase::PreOpenBuffer
            | SessionPhase::Continuous
            | SessionPhase::MisWarning
            | SessionPhase::MisCutoff
    )
}

fn eval_eq_regular(sec: u32) -> SessionPhase {
    if sec < hms(9, 0, 0) {
        SessionPhase::AmoWindow
    } else if sec < hms(9, 7, 0) {
        SessionPhase::PreOpenEntry
    } else if sec < hms(9, 8, 0) {
        SessionPhase::PreOpenRandomClose
    } else if sec < hms(9, 12, 0) {
        SessionPhase::PreOpenMatch
    } else if sec < hms(9, 15, 0) {
        SessionPhase::PreOpenBuffer
    } else if sec < hms(15, 10, 0) {
        SessionPhase::Continuous
    } else if sec < hms(15, 15, 0) {
        SessionPhase::MisWarning
    } else if sec < hms(15, 30, 0) {
        SessionPhase::MisCutoff
    } else if sec < hms(15, 40, 0) {
        SessionPhase::CloseCalc
    } else if sec < hms(16, 0, 0) {
        SessionPhase::ClosingSession
    } else {
        SessionPhase::PostClose
    }
}

fn eval_fno_regular(sec: u32) -> SessionPhase {
    if sec < hms(9, 0, 0) {
        SessionPhase::AmoWindow
    } else if sec < hms(9, 15, 0) {
        SessionPhase::PreMarketPrep
    } else if sec < hms(15, 10, 0) {
        SessionPhase::Continuous
    } else if sec < hms(15, 15, 0) {
        SessionPhase::MisWarning
    } else if sec < hms(15, 30, 0) {
        SessionPhase::MisCutoff
    } else {
        SessionPhase::PostClose
    }
}

fn eval_mcx_com_regular(sec: u32, close_sec: u32) -> SessionPhase {
    let mis_warn = close_sec.saturating_sub(25 * 60);
    let mis_cutoff = close_sec.saturating_sub(15 * 60);
    if sec < hms(9, 0, 0) {
        SessionPhase::AmoWindow
    } else if sec < mis_warn {
        SessionPhase::Continuous
    } else if sec < mis_cutoff {
        SessionPhase::MisWarning
    } else if sec < close_sec {
        SessionPhase::MisCutoff
    } else {
        SessionPhase::PostClose
    }
}

fn eval_mcx_evening_only(sec: u32, close_sec: u32) -> SessionPhase {
    let mis_warn = close_sec.saturating_sub(25 * 60);
    let mis_cutoff = close_sec.saturating_sub(15 * 60);
    if sec < hms(17, 0, 0) {
        SessionPhase::Holiday
    } else if sec < mis_warn {
        SessionPhase::Continuous
    } else if sec < mis_cutoff {
        SessionPhase::MisWarning
    } else if sec < close_sec {
        SessionPhase::MisCutoff
    } else {
        SessionPhase::PostClose
    }
}

fn eval_mcx_agri_regular(sec: u32) -> SessionPhase {
    if sec < hms(9, 0, 0) {
        SessionPhase::AmoWindow
    } else if sec < hms(16, 35, 0) {
        SessionPhase::Continuous
    } else if sec < hms(16, 45, 0) {
        SessionPhase::MisWarning
    } else if sec < hms(17, 0, 0) {
        SessionPhase::MisCutoff
    } else {
        SessionPhase::PostClose
    }
}

fn eval_explicit_slots(slots: &[SessionSlot], sec: u32) -> SessionPhase {
    for slot in slots {
        if let Some(pre) = slot.pre_open_ist_sec
            && sec >= pre
            && sec < slot.open_ist_sec
        {
            return SessionPhase::PreOpenEntry;
        }
        if sec >= slot.open_ist_sec && sec < slot.mis_warn_ist_sec {
            return SessionPhase::Continuous;
        }
        if sec >= slot.mis_warn_ist_sec && sec < slot.mis_cutoff_ist_sec {
            return SessionPhase::MisWarning;
        }
        if sec >= slot.mis_cutoff_ist_sec && sec < slot.close_ist_sec {
            return SessionPhase::MisCutoff;
        }
    }
    SessionPhase::Holiday
}

fn nth_weekday_of_month(
    year: i32,
    month: u32,
    weekday: chrono::Weekday,
    nth: u32,
) -> Option<NaiveDate> {
    let first = NaiveDate::from_ymd_opt(year, month, 1)?;
    let offset = (weekday.num_days_from_monday() + 7 - first.weekday().num_days_from_monday()) % 7;
    let day = 1 + offset + 7 * (nth - 1);
    NaiveDate::from_ymd_opt(year, month, day)
}

/// Converts a `tf_core::time::IstTimestamp` to UTC nanoseconds.
#[inline]
#[must_use]
pub const fn ist_timestamp_ns(ts: IstTimestamp) -> i64 {
    ts.as_unix_ns()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn us_dst_mcx_2020_2030() {
        verify_us_dst_mcx_2020_2030().expect("2020-2030 US-DST transitions must match");

        let cal = MarketCalendar::default();
        // Summer EDT date: 2026-07-15 -> MCX closes at 23:30 IST (23:20 is MisCutoff, 23:35 is PostClose)
        let summer = NaiveDate::from_ymd_opt(2026, 7, 15).expect("date");
        assert_eq!(
            MarketCalendar::mcx_evening_close_ist_sec(summer),
            hms(23, 30, 0)
        );
        let t_2320 = ist_date_sec_to_utc_ns(summer, hms(23, 20, 0));
        let t_2335 = ist_date_sec_to_utc_ns(summer, hms(23, 35, 0));
        assert_eq!(
            cal.session_phase(RulesExchange::Mcx, MarketSegment::Com, t_2320, t_2320),
            SessionPhase::MisCutoff
        );
        assert_eq!(
            cal.session_phase(RulesExchange::Mcx, MarketSegment::Com, t_2335, t_2335),
            SessionPhase::PostClose
        );

        // Winter EST date: 2026-01-15 -> MCX closes at 23:55 IST (23:35 is MisWarning, 23:45 is MisCutoff)
        let winter = NaiveDate::from_ymd_opt(2026, 1, 15).expect("date");
        assert_eq!(
            MarketCalendar::mcx_evening_close_ist_sec(winter),
            hms(23, 55, 0)
        );
        let w_2335 = ist_date_sec_to_utc_ns(winter, hms(23, 35, 0));
        let w_2345 = ist_date_sec_to_utc_ns(winter, hms(23, 45, 0));
        assert_eq!(
            cal.session_phase(RulesExchange::Mcx, MarketSegment::Com, w_2335, w_2335),
            SessionPhase::MisWarning
        );
        assert_eq!(
            cal.session_phase(RulesExchange::Mcx, MarketSegment::Com, w_2345, w_2345),
            SessionPhase::MisCutoff
        );
    }

    #[test]
    fn muhurat_saturday_dr_and_split_holiday_mcx_evening() {
        let mut cal = MarketCalendar::default();
        // Multi-slot Special Saturday DR switchover (2026-05-16 is Saturday)
        let sat = NaiveDate::from_ymd_opt(2026, 5, 16).expect("sat");
        cal.holidays.push(MarketHoliday {
            exchange: RulesExchange::Nse,
            segment: MarketSegment::Fno,
            trading_date_yyyymmdd: date_to_yyyymmdd(sat),
            session_type: HolidaySessionType::SpecialOpen,
            slots: vec![
                SessionSlot {
                    slot_index: 1,
                    pre_open_ist_sec: None,
                    open_ist_sec: hms(9, 15, 0),
                    mis_warn_ist_sec: hms(9, 45, 0),
                    mis_cutoff_ist_sec: hms(9, 50, 0),
                    close_ist_sec: hms(10, 0, 0),
                },
                SessionSlot {
                    slot_index: 2,
                    pre_open_ist_sec: None,
                    open_ist_sec: hms(11, 30, 0),
                    mis_warn_ist_sec: hms(12, 10, 0),
                    mis_cutoff_ist_sec: hms(12, 15, 0),
                    close_ist_sec: hms(12, 30, 0),
                },
            ],
            known_range: BiTemporalRange::unbounded_from(0),
            source_ref: "NSE_DR_TEST".to_string(),
        });

        let slot1_open = ist_date_sec_to_utc_ns(sat, hms(9, 20, 0));
        let gap = ist_date_sec_to_utc_ns(sat, hms(10, 30, 0));
        let slot2_open = ist_date_sec_to_utc_ns(sat, hms(11, 45, 0));
        assert_eq!(
            cal.session_phase(
                RulesExchange::Nse,
                MarketSegment::Fno,
                slot1_open,
                slot1_open
            ),
            SessionPhase::Continuous
        );
        assert_eq!(
            cal.session_phase(RulesExchange::Nse, MarketSegment::Fno, gap, gap),
            SessionPhase::Holiday
        );
        assert_eq!(
            cal.session_phase(
                RulesExchange::Nse,
                MarketSegment::Fno,
                slot2_open,
                slot2_open
            ),
            SessionPhase::Continuous
        );

        // Morning closed / Evening open on MCX
        let diwali = NaiveDate::from_ymd_opt(2026, 11, 9).expect("diwali");
        cal.holidays.push(MarketHoliday {
            exchange: RulesExchange::Mcx,
            segment: MarketSegment::Com,
            trading_date_yyyymmdd: date_to_yyyymmdd(diwali),
            session_type: HolidaySessionType::MorningClosedEveningOpen,
            slots: Vec::new(),
            known_range: BiTemporalRange::unbounded_from(0),
            source_ref: "MCX_SPLIT".to_string(),
        });
        let mcx_morn = ist_date_sec_to_utc_ns(diwali, hms(10, 0, 0));
        let mcx_eve = ist_date_sec_to_utc_ns(diwali, hms(18, 0, 0));
        assert_eq!(
            cal.session_phase(RulesExchange::Mcx, MarketSegment::Com, mcx_morn, mcx_morn),
            SessionPhase::Holiday
        );
        assert_eq!(
            cal.session_phase(RulesExchange::Mcx, MarketSegment::Com, mcx_eve, mcx_eve),
            SessionPhase::Continuous
        );
    }

    #[test]
    fn amo_safety_buffer_and_preopen_guard_enforced() {
        let cal = MarketCalendar::default();
        let day = NaiveDate::from_ymd_opt(2026, 6, 10).expect("day");

        // Zerodha EQ AMO closes at 08:57:00 IST -> 120s safety buffer rejects 08:55:00..08:57:00
        let ok_amo = ist_date_sec_to_utc_ns(day, hms(8, 54, 59));
        let guarded_amo = ist_date_sec_to_utc_ns(day, hms(8, 55, 0));
        let blackout = ist_date_sec_to_utc_ns(day, hms(9, 2, 0));

        assert!(
            cal.amo_eligibility(
                BrokerId::Zerodha,
                RulesExchange::Nse,
                MarketSegment::Eq,
                ok_amo,
                ok_amo
            )
            .allowed
        );
        assert_eq!(
            cal.amo_eligibility(
                BrokerId::Zerodha,
                RulesExchange::Nse,
                MarketSegment::Eq,
                guarded_amo,
                guarded_amo
            )
            .rejection_reason,
            Some(AmoRejectReason::SafetyBufferGuard)
        );
        assert_eq!(
            cal.amo_eligibility(
                BrokerId::Zerodha,
                RulesExchange::Nse,
                MarketSegment::Eq,
                blackout,
                blackout
            )
            .rejection_reason,
            Some(AmoRejectReason::BlackoutWindow)
        );

        // Pre-open guard blocks orders at 09:06:55 IST
        let pre_ok = ist_date_sec_to_utc_ns(day, hms(9, 6, 54));
        let pre_blocked = ist_date_sec_to_utc_ns(day, hms(9, 6, 55));
        assert!(cal.preopen_order_entry_allowed(
            RulesExchange::Nse,
            MarketSegment::Eq,
            pre_ok,
            pre_ok
        ));
        assert!(!cal.preopen_order_entry_allowed(
            RulesExchange::Nse,
            MarketSegment::Eq,
            pre_blocked,
            pre_blocked
        ));
    }
}
