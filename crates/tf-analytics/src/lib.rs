#![forbid(unsafe_code)]
//! TrueFill data readiness historical & live data analytics, zero-copy Parquet footer coverage scanning,
//! Market rules holiday-aware gap classification, `ATM ± 10` option-chain & `Float16` saturation monitoring,
//! 4-stage fail-closed pipeline readiness gates, storage/5-yr rules matrix, read-only export,
//! PostgreSQL 17 persistence, and job engine `02:45`/`08:40 IST` DAGs (`m0022`).

use serde::{Deserialize, Serialize};

/// Bounded integer configuration validator (`[analytics]`, `tf-p1-f12-t2`).
pub mod config;
/// Market rules-anchored session duration & largest-remainder 5-bucket provenance math.
pub mod coverage;
/// Lane 2 `02:45 IST`, `08:40 IST`, and gap backfill DAG handlers (`tf-p1-f12-t7`).
pub mod dag;
/// Core integer-exact DTOs (`CoverageDailyRow`, `GapRecord`, `ReadinessSnapshot`, `tf-p1-f12-t2`).
pub mod dto;
/// Typed analytics errors (`tf-p1-f12-t2`).
pub mod error;
/// Deterministic read-only JSON/CSV audit report export with BLAKE3 digest.
pub mod export;
/// Per-broker feed-quality, cross-broker divergence & `Float16` saturation monitor (`tf-p1-f12-t5`).
pub mod feed_quality;
/// Market rules holiday/US-DST-aware gap classifier & deduplicated job engine backfill trigger (`tf-p1-f12-t4`).
pub mod gaps;
/// `ATM ± 10` option-chain completeness, SVI residual & crossed-book analyzer (`tf-p1-f12-t5`).
pub mod option_health;
/// 4-stage fail-closed readiness evaluator & TTL-bounded Valkey cache (`tf-p1-f12-t6`).
pub mod readiness;
/// PostgreSQL 17 (`m0022`) repository & NATS JetStream event emitters (§6`).
pub mod repo;
/// Zero-copy Parquet `FileMetaData` footer & manifest coverage scanner (`tf-p1-f12-t3`).
pub mod scanner;
/// Storage budget (`~15 GB/yr`, `~29 GB` 5-yr, `< 15 MB/yr` PG) & `2021–2026+` rules matrix.
pub mod storage_health;

pub use error::AnalyticsError;

/// Fail-closed 4-stage pipeline readiness stage defined by data readiness.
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

/// Gate verdict emitted by a pipeline readiness check.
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
    /// Evaluated readiness stage.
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
