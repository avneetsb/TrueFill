//! Typed errors emitted by C23 data analytics, coverage scanning, and readiness gates.

use thiserror::Error;

/// Error returned by C23 data analytics evaluations and configuration checks.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AnalyticsError {
    /// Coverage percentage basis points fell outside `0..=10_000`.
    #[error("coverage_bps out of range (expected 0..=10000, got {0})")]
    InvalidCoverageBps(u32),
    /// Invalid configuration threshold value.
    #[error("invalid analytics configuration: {0}")]
    InvalidConfig(String),
    /// Parquet footer read or manifest inspection failure.
    #[error("parquet footer scan error: {0}")]
    ScanFailed(String),
    /// Underlying cache/job store error (always fails closed on readiness evaluation).
    #[error("analytics store error: {0}")]
    Store(String),
}
