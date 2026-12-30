#![forbid(unsafe_code)]
//! TrueFill C23 historical & live data analytics, zero-copy Parquet footer coverage scanning,
//! C10 holiday-aware gap classification, `ATM ± 10` option-chain & `Float16` saturation monitoring,
//! 4-stage fail-closed pipeline readiness gates, and C11 `02:45`/`08:40 IST` DAGs (`m0022`).

use serde::{Deserialize, Serialize};

/// Bounded integer configuration validator (`tf-p1-f12-t2`).
pub mod config;
/// C11 Lane 2 `02:45 IST` & `08:40 IST` analytics DAG handlers (`tf-p1-f12-t7`).
pub mod dag;
/// Core integer-exact DTOs (`CoverageDailyRow`, `GapRecord`, `ReadinessSnapshot`, `tf-p1-f12-t2`).
pub mod dto;
/// Typed C23 analytics errors (`tf-p1-f12-t2`).
pub mod error;
/// Per-broker feed-quality & `Float16` saturation monitor (`tf-p1-f12-t5`).
pub mod feed_quality;
/// C10 holiday/US-DST-aware gap classifier & deduplicated C11 backfill trigger (`tf-p1-f12-t4`).
pub mod gaps;
/// `ATM ± 10` option-chain completeness & crossed-book analyzer (`tf-p1-f12-t5`).
pub mod option_health;
/// 4-stage fail-closed readiness evaluator & TTL-bounded Valkey cache (`tf-p1-f12-t6`).
pub mod readiness;
/// Zero-copy Parquet `FileMetaData` footer & manifest coverage scanner (`tf-p1-f12-t3`).
pub mod scanner;

pub use error::AnalyticsError;

/// Fail-closed 4-stage pipeline readiness stage defined by C23.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReadinessStage {
    /// Stage 1: Historical Parquet coverage & completeness gate.
    HistoricalCoverage,
    /// Stage 2: Option chain ATM ± 10 & Float16 saturation health gate.
    OptionChainHealth,
    /// Stage 3: Live feed quality & anomaly budget gate.
    LiveFeedQuality,
    /// Stage 4: Pre-market combined readiness sign-off gate.
    PreMarketCombined,
}

/// Gate verdict emitted by a C23 pipeline readiness check.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GateVerdict {
    /// All stage thresholds passed cleanly.
    Pass,
    /// Degraded warning; paper execution may continue with operator visibility.
    Warn,
    /// Fail-closed block; live execution and promotion are halted.
    Block,
}

/// Minimal readiness gate evaluation record for a single pipeline stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageReadiness {
    /// Evaluated C23 readiness stage.
    pub stage: ReadinessStage,
    /// Observed coverage ratio in integer basis points (`0..=10_000`).
    pub coverage_bps: u32,
    /// Resulting fail-closed gate verdict.
    pub verdict: GateVerdict,
}

impl StageReadiness {
    /// Evaluates a stage against explicit pass and warn basis-point floors.
    ///
    /// # Errors
    /// Returns [`AnalyticsError::InvalidCoverageBps`] when `coverage_bps > 10_000`.
    pub const fn evaluate(
        stage: ReadinessStage,
        coverage_bps: u32,
        pass_floor_bps: u32,
        warn_floor_bps: u32,
    ) -> Result<Self, AnalyticsError> {
        if coverage_bps > 10_000 {
            return Err(AnalyticsError::InvalidCoverageBps(coverage_bps));
        }
        let verdict = if coverage_bps >= pass_floor_bps {
            GateVerdict::Pass
        } else if coverage_bps >= warn_floor_bps {
            GateVerdict::Warn
        } else {
            GateVerdict::Block
        };
        Ok(Self {
            stage,
            coverage_bps,
            verdict,
        })
    }
}

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-analytics"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analytics_stage_readiness_fail_closed() {
        assert_eq!(crate_name(), "tf-analytics");
        let pass =
            StageReadiness::evaluate(ReadinessStage::HistoricalCoverage, 9_950, 9_900, 9_500);
        assert_eq!(pass.map(|r| r.verdict), Ok(GateVerdict::Pass));
        let block =
            StageReadiness::evaluate(ReadinessStage::OptionChainHealth, 9_100, 9_900, 9_500);
        assert_eq!(block.map(|r| r.verdict), Ok(GateVerdict::Block));
        assert!(
            StageReadiness::evaluate(ReadinessStage::LiveFeedQuality, 10_001, 9_900, 9_500)
                .is_err()
        );
    }
}
