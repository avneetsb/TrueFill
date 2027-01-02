//! Strictly integer-exact DTOs shared across data readiness coverage scanning, gap classification,
//! option-chain health, feed-quality monitoring, readiness gating, CLI, and REST (`tf-p1-f12-t2`).

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use tf_core::BrokerId;
use tf_core::instrument::InstrumentKey;
use uuid::Uuid;

use crate::error::AnalyticsError;

/// Maximum valid integer basis-point percentage (`100.00% = 10_000 bps`).
pub const MAX_BPS: u16 = 10_000;

/// Validated integer basis-point ratio (`0..=10_000`, zero floats).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct CoverageBps(pub u16);

impl CoverageBps {
    /// Construct a validated `CoverageBps`, returning `Err` if `raw > 10_000`.
    pub const fn new(raw: u16) -> Result<Self, AnalyticsError> {
        if raw > MAX_BPS {
            return Err(AnalyticsError::InvalidCoverageBps(raw as u32));
        }
        Ok(Self(raw))
    }

    /// Compute exact clamped `covered * 10_000 / expected` in `0..=10_000` bps.
    #[must_use]
    pub const fn from_ratio(covered: u64, expected: u64) -> Self {
        if expected == 0 {
            return Self(MAX_BPS);
        }
        let num = if covered > expected {
            expected
        } else {
            covered
        };
        let bps = ((num as u128 * 10_000) / expected as u128) as u16;
        if bps > MAX_BPS {
            Self(MAX_BPS)
        } else {
            Self(bps)
        }
    }
}

/// Daily coverage summary row mirroring `m0022` `data_coverage_daily` (`0` duplicated ticks).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverageDailyRow {
    /// Civil trading date.
    pub trade_date: NaiveDate,
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Universe tier (`TIER_A_FULL_L5`, `TIER_B_1S_L1`, `TIER_C_1M_BARS`).
    pub tier: String,
    /// Lakehouse layer (`BRONZE`, `SILVER`, `GOLD`).
    pub layer: String,
    /// Expected 1-minute session buckets.
    pub expected_buckets: u32,
    /// Captured 1-minute session buckets.
    pub captured_buckets: u32,
    /// Exact integer coverage ratio (`0..=10_000` bps).
    pub coverage_bps: u16,
    /// Rows with `LIVE_REAL (1)` provenance.
    pub live_real_rows: u64,
    /// Rows with `HIST_REAL (2)` provenance.
    pub hist_real_rows: u64,
    /// Rows with `BACKFILL_SYNTH (3)` provenance.
    pub backfill_synth_rows: u64,
    /// Rows with `FULL_SYNTH (4)` provenance.
    pub full_synth_rows: u64,
    /// Compressed Parquet byte size on disk.
    pub bytes_compressed: u64,
    /// 32-byte BLAKE3 digest of the Parquet footer metadata.
    pub footer_hash: [u8; 32],
}

/// Classification of a detected missing-data interval (`m0022` `data_coverage_gaps`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GapClass {
    /// Official market rules exchange holiday (exempt from alerts & backfill).
    ExchangeHoliday,
    /// Outside exchange continuous session hours (exempt from alerts & backfill).
    SessionClosed,
    /// Brief live-session broker drop (`<= 5 min`, recoverable via job engine backfill).
    ShortBrokerDrop,
    /// Sustained live-session outage (`> 5 min`, recoverable via job engine backfill).
    SustainedOutage,
    /// Socket connected but zero ticks emitted during continuous trading (recoverable + alert).
    SilentFeedStall,
    /// Backfill job already enqueued and awaiting completion.
    BackfillPending,
    /// Unrecoverable historical gap after retry exhaustion.
    Unrecoverable,
}

/// Classified coverage gap row (`m0022` `data_coverage_gaps`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GapRecord {
    /// Unique gap identifier.
    pub gap_id: Uuid,
    /// Civil trading date.
    pub trade_date: NaiveDate,
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Gap start (UTC ns).
    pub gap_start_ts_ns: i64,
    /// Gap end (UTC ns).
    pub gap_end_ts_ns: i64,
    /// Classified gap category.
    pub gap_class: GapClass,
    /// `true` for holidays or outside-session windows (never fires alerts or backfill jobs).
    pub holiday_exempt: bool,
    /// Deterministic BLAKE3 idempotency key for job engine backfill deduplication (hex).
    pub backfill_idempotency_key: String,
    /// Current lifecycle status (`OPEN`, `EXEMPT`, `BACKFILL_QUEUED`, `RESOLVED`).
    pub status: String,
}

/// Daily `ATM ± 10` option-chain completeness row (`m0022` `option_chain_health_daily`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptionChainHealthRow {
    /// Civil trading date.
    pub trade_date: NaiveDate,
    /// Underlying key (e.g. `NIFTY`, `BANKNIFTY`).
    pub underlying_key: String,
    /// Option expiry date.
    pub expiry_date: NaiveDate,
    /// Expected `ATM ± 10` CE+PE strike contracts (`42` typical).
    pub atm_pm10_expected: u32,
    /// Present `ATM ± 10` CE+PE strike contracts.
    pub atm_pm10_present: u32,
    /// Strike completeness ratio in integer bps (`0..=10_000`).
    pub strike_coverage_bps: u16,
    /// Strikes missing valid OI.
    pub missing_oi_count: u32,
    /// Strikes exhibiting crossed top-of-book (`bid_1 >= ask_1`).
    pub crossed_book_count: u32,
    /// Black-76 / SVI IV solver failures.
    pub iv_solver_fail_count: u32,
}

/// Daily broker feed-quality & `Float16` numeric saturation rollup (`m0022` `feed_quality_anomalies_daily`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedQualityRow {
    /// Civil trading date.
    pub trade_date: NaiveDate,
    /// Segment-locked broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Segment tag (`FNO`, `EQ`, `MCX`).
    pub segment: String,
    /// Median decode latency (microseconds).
    pub decode_p50_us: u32,
    /// 99th-percentile decode latency (microseconds).
    pub decode_p99_us: u32,
    /// WebSocket reconnect count during session.
    pub reconnect_count: u32,
    /// Exchange sequence gap count.
    pub seq_gap_count: u32,
    /// Count of `Float16` overflow/Inf/NaN saturation clips on non-monetary analytics columns.
    pub float16_sat_count: u32,
    /// Count of outlier price clamps applied.
    pub outlier_clamp_count: u32,
}

/// Machine-readable check result inside a 4-stage readiness evaluation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateCheckResult {
    /// Stable machine key (e.g. `silver_coverage_bps`, `float16_saturation_clips`).
    pub check_key: String,
    /// `true` iff this check passed.
    pub passed: bool,
    /// Human-readable required threshold (e.g. `>= 95.0%`).
    pub required_display: String,
    /// Human-readable observed value (e.g. `99.6%`).
    pub actual_display: String,
    /// `true` for hard fail-closed checks; `false` for soft warnings.
    pub blocking: bool,
}

/// Four downstream pipeline stages gated fail-closed by (`m0022` `pipeline_readiness_gates`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PipelineStage {
    /// Stage 1: Historical Backtesting.
    Backtesting,
    /// Stage 2: ML / Regime Model Training.
    ModelTraining,
    /// Stage 3: Paper / Practice Trading.
    PaperTrading,
    /// Stage 4: Live Real-Money Trading.
    LiveTrading,
}

impl PipelineStage {
    /// All four stages in strict dependency order.
    pub const ALL: [Self; 4] = [
        Self::Backtesting,
        Self::ModelTraining,
        Self::PaperTrading,
        Self::LiveTrading,
    ];

    /// Valkey cache key (`tf:readiness:{stage}`).
    #[must_use]
    pub const fn valkey_key(self) -> &'static str {
        match self {
            Self::Backtesting => "tf:readiness:backtesting",
            Self::ModelTraining => "tf:readiness:model_training",
            Self::PaperTrading => "tf:readiness:paper_trading",
            Self::LiveTrading => "tf:readiness:live_trading",
        }
    }

    /// Canonical SQL enum value matching `m0022` `pipeline_readiness_gates.stage`.
    #[must_use]
    pub const fn as_sql(self) -> &'static str {
        match self {
            Self::Backtesting => "BACKTESTING",
            Self::ModelTraining => "MODEL_TRAINING",
            Self::PaperTrading => "PAPER_TRADING",
            Self::LiveTrading => "LIVE_TRADING",
        }
    }
}

/// Fail-closed verdict returned by the 4-stage readiness evaluator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReadinessVerdict {
    /// All stage criteria satisfied cleanly.
    Pass,
    /// Soft degradation warning (non-blocking).
    Warn,
    /// Hard fail-closed block (downstream stage MUST NOT proceed).
    FailClosed,
}

impl ReadinessVerdict {
    /// Canonical SQL enum value matching `m0022` `pipeline_readiness_gates.status`.
    #[must_use]
    pub const fn as_sql(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Warn => "WARN",
            Self::FailClosed => "BLOCKED",
        }
    }
}

/// Immutable evaluation record persisted to `pipeline_readiness_gates` & cached in Valkey.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadinessSnapshot {
    /// Unique evaluation ID.
    pub eval_id: Uuid,
    /// Stage evaluated.
    pub stage: PipelineStage,
    /// Fail-closed verdict.
    pub verdict: ReadinessVerdict,
    /// Representative integer coverage bps (`0..=10_000`) for display & progress bars.
    #[serde(default)]
    pub coverage_bps: u16,
    /// Machine-readable per-check results.
    #[serde(default)]
    pub checks: Vec<GateCheckResult>,
    /// Machine-readable blocking reasons (empty when `Pass`).
    pub blocking_reasons: Vec<String>,
    /// Evaluation timestamp.
    pub evaluated_at: DateTime<Utc>,
    /// Strict expiry timestamp (expired snapshots evaluate as `FailClosed`).
    pub expires_at: DateTime<Utc>,
    /// 32-byte BLAKE3 coverage snapshot digest.
    pub snapshot_hash: [u8; 32],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_bps_bounds_and_stage_keys() {
        assert_eq!(CoverageBps::new(9_850).expect("valid").0, 9_850);
        assert!(CoverageBps::new(10_001).is_err());
        assert_eq!(CoverageBps::from_ratio(375, 375).0, 10_000);
        assert_eq!(CoverageBps::from_ratio(400, 375).0, 10_000);
        assert_eq!(CoverageBps::from_ratio(368, 375).0, 9_813);
        assert_eq!(
            PipelineStage::LiveTrading.valkey_key(),
            "tf:readiness:live_trading"
        );
        assert_eq!(ReadinessVerdict::FailClosed.as_sql(), "BLOCKED");
    }
}
