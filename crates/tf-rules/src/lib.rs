#![forbid(unsafe_code)]
//! TrueFill C10 bi-temporal Indian market calendar, contract specifications, statutory fees,
//! tax rules, corporate action adjustments, surveillance exclusions, 2021–2026 historical
//! rules corpus, contiguous safe MIS windows, and immutable `< 100 ns` `Arc<RulesSnapshot>`.
//!
//! Zero `unsafe_code`, zero `HashMap`/`HashSet`, zero ambient wall-clock reads (`ARCH-01`),
//! and strictly exact integer fixed-point arithmetic (`Price`/`Paise`/`i128`, `ARCH-09`).

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Per-segment NSE/BSE/MCX session calendar, US-DST MCX switch, and per-broker AMO windows.
pub mod calendar;
/// Pure-Rust bounded exchange circular PDF draft extractor (`DRAFT_REVIEW`, human-gated).
pub mod circular_pdf;
/// Per-broker contiguous safe intraday MIS trading windows and CAS lockout verification.
pub mod contiguous_windows;
/// Pure-integer corporate action strike, lot, price, and demerger cost-basis adjustments.
pub mod corp_actions;
/// Point-in-time PCA, T2T, ASM, GSM, F&O ban, and short-MIS eligibility exclusion checker.
pub mod exclusions;
/// Bi-temporal half-open interval types, contract/fee/tax/surveillance/lineage lookups.
pub mod lookup;
/// Verified 2021–2026+ Indian historical rules seeds (lot sizes, expiries, fees, F&O eligibility).
pub mod seeds;
/// Immutable sorted `Arc<RulesSnapshot>`, canonical BLAKE3 hash, `ArcSwap`, and Circular Radar.
pub mod snapshot;

pub use calendar::{
    ActiveSessionState, AmoEligibility, AmoRejectReason, BrokerSessionWindow, C10Calendar,
    HolidaySessionType, MarketCalendar, MarketHoliday, MarketTriggerSpec, SessionPhase,
    SessionSlot, verify_us_dst_mcx_2020_2030,
};
pub use contiguous_windows::{
    ContiguousTradingWindow, WindowDiscontinuity, verify_contiguous_windows,
};
pub use corp_actions::{
    CorporateActionAdjustment, CorporateActionRecord, CorporateActionType, adjust_corporate_action,
    is_extraordinary_dividend,
};
pub use exclusions::{ExclusionChecker, ExclusionReason, TradeDirection};
pub use lookup::{
    BiTemporalPoint, BiTemporalRange, ContractRule, FeeInstrumentKind, FeeKind, FeeSchedule,
    FeeScheduleEntry, FeeSide, GrandfatheredFmv, McxTenderSchedule, SttExerciseBase,
    SurveillanceEntry, SurveillanceFlag, SymbolLineage, TaxRuleEntry, TaxRuleKind, TaxRuleScope,
    TaxRuleSet, verify_fee_schedule_continuity, verify_tax_rule_continuity,
};
pub use snapshot::{
    CircularImpactReport, RadarMilestone, RulesProvider, RulesSnapshot, RulesSnapshotBuilder,
    RulesSnapshotHandle,
};

/// Canonical exchange identifier for C10 rules ledgers (`m0007` / `m0024`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RulesExchange {
    /// National Stock Exchange of India (`NSE` / `NFO`).
    Nse,
    /// Bombay Stock Exchange (`BSE` / `BFO`).
    Bse,
    /// Multi Commodity Exchange of India (`MCX`).
    Mcx,
}

impl RulesExchange {
    /// Canonical uppercase exchange code matching PostgreSQL `CHECK` constraints.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Nse => "NSE",
            Self::Bse => "BSE",
            Self::Mcx => "MCX",
        }
    }

    /// Maps a Layer-0 [`tf_core::Exchange`] onto its parent [`RulesExchange`].
    #[must_use]
    pub const fn from_core(ex: tf_core::Exchange) -> Self {
        match ex {
            tf_core::Exchange::Nse | tf_core::Exchange::Nfo => Self::Nse,
            tf_core::Exchange::Bse | tf_core::Exchange::Bfo => Self::Bse,
            tf_core::Exchange::Mcx => Self::Mcx,
        }
    }
}

/// Independent market calendar / rule segment matching `m0007` `segment` enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MarketSegment {
    /// Cash equities (`EQ`).
    Eq,
    /// Equity futures & options (`FNO`).
    Fno,
    /// MCX non-agri commodities (bullion, energy, base metals).
    Com,
    /// MCX agricultural commodities (fixed `17:00 IST` close year-round).
    Agri,
}

impl MarketSegment {
    /// Canonical uppercase segment code matching PostgreSQL `CHECK` constraints.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Eq => "EQ",
            Self::Fno => "FNO",
            Self::Com => "COM",
            Self::Agri => "AGRI",
        }
    }

    /// Maps a Layer-0 [`tf_core::Segment`] onto a C10 [`MarketSegment`].
    #[must_use]
    pub const fn from_core(seg: tf_core::Segment) -> Self {
        match seg {
            tf_core::Segment::Eq => Self::Eq,
            tf_core::Segment::Fut | tf_core::Segment::Opt => Self::Fno,
            tf_core::Segment::Com => Self::Com,
        }
    }
}

/// Typed errors emitted by C10 bi-temporal rules validation, lookups, and snapshot compilation.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum RulesError {
    /// Invalid half-open interval (`end <= start`).
    #[error("invalid half-open bi-temporal interval [{start_ns}, {end_ns})")]
    InvalidInterval {
        /// Inclusive interval start (UTC ns).
        start_ns: i64,
        /// Exclusive interval end (UTC ns).
        end_ns: i64,
    },
    /// Conflicting overlapping bi-temporal rule rejected (mirrors PostgreSQL `SQLSTATE 23P01`).
    #[error("bi-temporal overlap rejected in {table}: {detail}")]
    OverlapRejected {
        /// Owning C10 rule table or domain.
        table: &'static str,
        /// Key and conflicting interval explanation.
        detail: String,
    },
    /// Missing statutory fee schedule coverage for requested segment/timestamp (`PRE-C10-05`).
    #[error("missing statutory fee schedule for {exchange:?}:{segment:?} at {ts_ns}")]
    MissingFeeSchedule {
        /// Exchange queried.
        exchange: RulesExchange,
        /// Segment queried.
        segment: MarketSegment,
        /// Effective timestamp (UTC ns).
        ts_ns: i64,
    },
    /// Missing income tax rule window for requested date or FY (`PRE-C10-05` / `PRE-C21-01`).
    #[error("missing income tax rule window: {0}")]
    MissingTaxRuleWindow(String),
    /// Calendar horizon coverage gap (`PRE-C10-04`).
    #[error("calendar coverage gap: {0}")]
    CalendarCoverageGap(String),
    /// US-DST MCX boot self-test failure (`PRE-C10-02`).
    #[error("US-DST MCX timezone self-test failed: {0}")]
    TimezoneSelfTestFailed(String),
    /// Invalid corporate action ratio or demerger cost split basis points.
    #[error("invalid corporate action parameters: {0}")]
    InvalidCorporateAction(String),
    /// Underlying `tf_core::time` error.
    #[error("time conversion error: {0}")]
    Time(#[from] tf_core::TimeError),
}

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-rules"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_and_enums() {
        assert_eq!(crate_name(), "tf-rules");
        assert_eq!(
            RulesExchange::from_core(tf_core::Exchange::Nfo),
            RulesExchange::Nse
        );
        assert_eq!(
            MarketSegment::from_core(tf_core::Segment::Opt),
            MarketSegment::Fno
        );
    }
}
