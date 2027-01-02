//! Typed errors emitted by data analytics, coverage scanning, and readiness gates.

use thiserror::Error;

/// Error returned by data analytics evaluations and configuration checks.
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
    /// Footer scan deferred because a Tier-B aging lock or `_staging/` write is active.
    #[error("scan deferred while partition lock active: {0}")]
    ScanDeferred(String),
    /// Export format or request validation error.
    #[error("invalid export request: {0}")]
    InvalidExport(String),
    /// Concurrent backfill lock already held.
    #[error("backfill already in progress for gap {gap_id}")]
    BackfillLocked {
        /// Contended gap UUID.
        gap_id: String,
    },
    /// Underlying cache/DB/event store error (always fails closed on readiness evaluation).
    #[error("analytics store error: {0}")]
    Store(String),
}
