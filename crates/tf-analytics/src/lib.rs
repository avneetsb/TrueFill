#![forbid(unsafe_code)]
//! TrueFill C23 historical & live data analytics, coverage, gap classification,
//! and 4-stage fail-closed pipeline readiness gates (`#![forbid(unsafe_code)]`).
//!
//! Specification: `docs/components/C23_historical_live_data_analytics.md` (`m0022`).

use serde::{Deserialize, Serialize};
use thiserror::Error;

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

/// Error returned by C23 data analytics evaluations.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AnalyticsError {
    /// Coverage percentage basis points fell outside `0..=10_000`.
    #[error("coverage_bps out of range (expected 0..=10000, got {0})")]
    InvalidCoverageBps(u32),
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
