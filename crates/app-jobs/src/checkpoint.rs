//! Versioned tagged [`CheckpointCursor`] schemas for all 8 long-running TrueFill job types
//! with strict `#[serde(deny_unknown_fields)]`, bounded JSON size (`<= 65_536` bytes), and
//! monotonic progress checks used by the job engine poison-pill reaper.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentKey, Paise};
use thiserror::Error;
use uuid::Uuid;

/// Current schema version stamped on every [`CheckpointCursor`] payload.
pub const CHECKPOINT_SCHEMA_VERSION: u16 = 1;

/// Maximum permitted serialized checkpoint JSON payload size in bytes (`64 KiB`).
pub const MAX_CHECKPOINT_JSON_BYTES: usize = 65_536;

/// Validation or serialization error produced when encoding/decoding a [`CheckpointCursor`].
#[derive(Debug, Error)]
pub enum CheckpointError {
    /// Cursor carries an unsupported `schema_version`.
    #[error("unsupported checkpoint schema_version {found}; expected {expected}")]
    UnsupportedSchemaVersion {
        /// Schema version found in the cursor.
        found: u16,
        /// Schema version expected by this binary.
        expected: u16,
    },
    /// Serialized checkpoint JSON exceeds [`MAX_CHECKPOINT_JSON_BYTES`].
    #[error("checkpoint JSON size {actual} bytes exceeds maximum {max} bytes")]
    PayloadTooLarge {
        /// Serialized byte length.
        actual: usize,
        /// Configured ceiling.
        max: usize,
    },
    /// JSON serialization or deserialization failed.
    #[error("checkpoint JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Medallion data-lake compaction tier referenced by [`CheckpointCursor::Compaction`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MedallionTier {
    /// Raw append-only broker capture tier.
    Bronze,
    /// Deduplicated, schema-normalized tick & chain tier.
    Silver,
    /// Derived feature/label/summary tier.
    Gold,
}

/// Versioned resumable checkpoint cursor covering all 8 long-running TrueFill job types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "job_type", rename_all = "snake_case", deny_unknown_fields)]
pub enum CheckpointCursor {
    /// 1. Broker gateway/Data Pipeline Historical L5 & Option-Chain Backfill.
    Backfill {
        /// Schema version (`1`).
        schema_version: u16,
        /// Source broker identifier.
        broker: BrokerId,
        /// Target instrument key.
        instrument: InstrumentKey,
        /// Last fully persisted civil trading date.
        last_completed_date: NaiveDate,
        /// Last persisted UTC nanosecond event timestamp.
        last_event_ts_ns: i64,
        /// Cumulative rows persisted.
        rows_written: u64,
    },
    /// 2. Medallion Bronze -> Silver -> Gold Parquet Compaction.
    Compaction {
        /// Schema version (`1`).
        schema_version: u16,
        /// Medallion tier being compacted.
        tier: MedallionTier,
        /// Target partition date.
        partition_date: NaiveDate,
        /// Last compacted Parquet object key/filename.
        last_parquet_file: String,
        /// Cumulative files compacted.
        files_compacted: u32,
        /// Cumulative output bytes written.
        bytes_written: u64,
    },
    /// 3. OMS Walk-Forward & Parameter Optimization Sweep.
    BacktestOptSweep {
        /// Schema version (`1`).
        schema_version: u16,
        /// Optimization study identifier.
        study_id: Uuid,
        /// Completed trial cursor index.
        trial_cursor: u64,
        /// Total trials scheduled in study.
        total_trials: u64,
        /// Best trial identifier observed so far.
        best_trial_id: Option<u64>,
        /// Best Sharpe ratio scaled by `10_000`.
        best_sharpe_1e4: i64,
    },
    /// 4. Automated Strategy Discovery Evolutionary Search.
    StrategyDiscovery {
        /// Schema version (`1`).
        schema_version: u16,
        /// Discovery campaign identifier.
        campaign_id: Uuid,
        /// Current evolutionary generation index.
        generation: u32,
        /// Completed candidate index within generation.
        candidate_cursor: u64,
        /// Total candidates in generation.
        total_candidates: u64,
        /// Number of candidates passing the verification gauntlet.
        passed_gauntlet: u32,
        /// Monotonic global trial counter snapshot for DSR adjustment.
        global_trial_n_snapshot: u64,
    },
    /// 5. ML / Meta-Labeling / Offline RL Model Training.
    MlTraining {
        /// Schema version (`1`).
        schema_version: u16,
        /// Model family identifier (e.g. `gbdt_meta`, `rl_exit`).
        model_family: String,
        /// Zero-based purged cross-validation fold index.
        fold_idx: u16,
        /// Total cross-validation folds.
        total_folds: u16,
        /// Completed training epoch.
        epoch: u32,
        /// Best validation Brier score scaled by `1_000_000`.
        best_val_brier_1e6: i64,
        /// Atomic staging path for intermediate weights.
        temp_weights_path: String,
    },
    /// 6. Decision Ledger Post-Exit Counterfactual Horizon Evaluator (`+5m..Expiry`).
    LedgerPostExit {
        /// Schema version (`1`).
        schema_version: u16,
        /// Last evaluated decision identifier.
        last_decision_id: Uuid,
        /// Counterfactual horizon label (e.g. `+5m`, `+30m`, `EXPIRY`).
        horizon_code: String,
        /// Decisions evaluated so far.
        processed_decisions: u64,
        /// Total decisions scheduled in batch.
        total_decisions: u64,
    },
    /// 7. 7-Stage Autonomous Alpha Loop (AutoFactory).
    AutoFactory {
        /// Schema version (`1`).
        schema_version: u16,
        /// Overnight AutoFactory campaign identifier.
        campaign_id: Uuid,
        /// Current stage number (`1..=7`).
        stage_num: u8,
        /// Completed item cursor within stage.
        stage_item_cursor: u64,
        /// Survivors advancing out of screening/gauntlet.
        survivors_count: u32,
        /// Strategies promoted to `PAPER_SHADOW`.
        shadow_promoted_count: u32,
    },
    /// 8. Tax Engine Multi-Broker Financial Year Tax Reconciliation & FIFO Rebuild.
    TaxReconcile {
        /// Schema version (`1`).
        schema_version: u16,
        /// PAN legal entity UUID.
        pan_entity_id: Uuid,
        /// Indian financial year label (e.g. `FY2026-27`).
        fy_label: String,
        /// Broker being reconciled.
        broker: BrokerId,
        /// Last reconciled monotonic fill sequence number.
        last_fill_seq: i64,
        /// Cumulative reconciled value in exact integer paise.
        reconciled_paise: Paise,
        /// Count of contract-note discrepancy records flagged.
        diff_records_flagged: u32,
    },
}

impl CheckpointCursor {
    /// Return the embedded `schema_version` of this cursor.
    #[must_use]
    pub const fn schema_version(&self) -> u16 {
        match self {
            Self::Backfill { schema_version, .. }
            | Self::Compaction { schema_version, .. }
            | Self::BacktestOptSweep { schema_version, .. }
            | Self::StrategyDiscovery { schema_version, .. }
            | Self::MlTraining { schema_version, .. }
            | Self::LedgerPostExit { schema_version, .. }
            | Self::AutoFactory { schema_version, .. }
            | Self::TaxReconcile { schema_version, .. } => *schema_version,
        }
    }

    /// Validate schema version and encode into bounded JSON (`<= 65_536` bytes).
    pub fn to_bounded_json(&self) -> Result<serde_json::Value, CheckpointError> {
        let ver = self.schema_version();
        if ver != CHECKPOINT_SCHEMA_VERSION {
            return Err(CheckpointError::UnsupportedSchemaVersion {
                found: ver,
                expected: CHECKPOINT_SCHEMA_VERSION,
            });
        }
        let bytes = serde_json::to_vec(self)?;
        if bytes.len() > MAX_CHECKPOINT_JSON_BYTES {
            return Err(CheckpointError::PayloadTooLarge {
                actual: bytes.len(),
                max: MAX_CHECKPOINT_JSON_BYTES,
            });
        }
        Ok(serde_json::from_slice(&bytes)?)
    }

    /// Strictly deserialize and validate a persisted checkpoint JSON payload.
    pub fn from_json(value: &serde_json::Value) -> Result<Self, CheckpointError> {
        let bytes = serde_json::to_vec(value)?;
        if bytes.len() > MAX_CHECKPOINT_JSON_BYTES {
            return Err(CheckpointError::PayloadTooLarge {
                actual: bytes.len(),
                max: MAX_CHECKPOINT_JSON_BYTES,
            });
        }
        let cursor: Self = serde_json::from_slice(&bytes)?;
        let ver = cursor.schema_version();
        if ver != CHECKPOINT_SCHEMA_VERSION {
            return Err(CheckpointError::UnsupportedSchemaVersion {
                found: ver,
                expected: CHECKPOINT_SCHEMA_VERSION,
            });
        }
        Ok(cursor)
    }

    /// Returns `true` strictly when `self` represents forward monotonic progress over `prev`.
    ///
    /// Used by `reaper.rs` to distinguish productive crash-resume progress from poison-pill
    /// crash loops (`3` consecutive crashes without advancing `checkpoint_json`).
    #[must_use]
    pub fn advances_past(&self, prev: &Self) -> bool {
        match (self, prev) {
            (
                Self::Backfill {
                    last_completed_date: d1,
                    last_event_ts_ns: t1,
                    rows_written: r1,
                    ..
                },
                Self::Backfill {
                    last_completed_date: d0,
                    last_event_ts_ns: t0,
                    rows_written: r0,
                    ..
                },
            ) => (*d1, *t1, *r1) > (*d0, *t0, *r0),
            (
                Self::Compaction {
                    tier: t1,
                    partition_date: d1,
                    files_compacted: f1,
                    bytes_written: b1,
                    ..
                },
                Self::Compaction {
                    tier: t0,
                    partition_date: d0,
                    files_compacted: f0,
                    bytes_written: b0,
                    ..
                },
            ) => (*t1, *d1, *f1, *b1) > (*t0, *d0, *f0, *b0),
            (
                Self::BacktestOptSweep {
                    trial_cursor: c1, ..
                },
                Self::BacktestOptSweep {
                    trial_cursor: c0, ..
                },
            ) => c1 > c0,
            (
                Self::StrategyDiscovery {
                    generation: g1,
                    candidate_cursor: c1,
                    global_trial_n_snapshot: n1,
                    ..
                },
                Self::StrategyDiscovery {
                    generation: g0,
                    candidate_cursor: c0,
                    global_trial_n_snapshot: n0,
                    ..
                },
            ) => (*g1, *c1, *n1) > (*g0, *c0, *n0),
            (
                Self::MlTraining {
                    fold_idx: f1,
                    epoch: e1,
                    ..
                },
                Self::MlTraining {
                    fold_idx: f0,
                    epoch: e0,
                    ..
                },
            ) => (*f1, *e1) > (*f0, *e0),
            (
                Self::LedgerPostExit {
                    processed_decisions: p1,
                    ..
                },
                Self::LedgerPostExit {
                    processed_decisions: p0,
                    ..
                },
            ) => p1 > p0,
            (
                Self::AutoFactory {
                    stage_num: s1,
                    stage_item_cursor: c1,
                    ..
                },
                Self::AutoFactory {
                    stage_num: s0,
                    stage_item_cursor: c0,
                    ..
                },
            ) => (*s1, *c1) > (*s0, *c0),
            (
                Self::TaxReconcile {
                    last_fill_seq: s1, ..
                },
                Self::TaxReconcile {
                    last_fill_seq: s0, ..
                },
            ) => s1 > s0,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_variants_roundtrip() {
        let d1 = NaiveDate::from_ymd_opt(2026, 4, 15).expect("valid date");
        let d2 = NaiveDate::from_ymd_opt(2026, 4, 16).expect("valid date");

        let variants: Vec<(CheckpointCursor, CheckpointCursor)> = vec![
            (
                CheckpointCursor::Backfill {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    broker: BrokerId::Dhan,
                    instrument: InstrumentKey(1001),
                    last_completed_date: d1,
                    last_event_ts_ns: 1_700_000_000_000,
                    rows_written: 10_000,
                },
                CheckpointCursor::Backfill {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    broker: BrokerId::Dhan,
                    instrument: InstrumentKey(1001),
                    last_completed_date: d2,
                    last_event_ts_ns: 1_700_086_400_000,
                    rows_written: 22_000,
                },
            ),
            (
                CheckpointCursor::Compaction {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    tier: MedallionTier::Bronze,
                    partition_date: d1,
                    last_parquet_file: "part-0001.parquet".to_string(),
                    files_compacted: 1,
                    bytes_written: 4096,
                },
                CheckpointCursor::Compaction {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    tier: MedallionTier::Silver,
                    partition_date: d1,
                    last_parquet_file: "part-0002.parquet".to_string(),
                    files_compacted: 2,
                    bytes_written: 8192,
                },
            ),
            (
                CheckpointCursor::BacktestOptSweep {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    study_id: Uuid::now_v7(),
                    trial_cursor: 10,
                    total_trials: 100,
                    best_trial_id: Some(7),
                    best_sharpe_1e4: 18_500,
                },
                CheckpointCursor::BacktestOptSweep {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    study_id: Uuid::now_v7(),
                    trial_cursor: 11,
                    total_trials: 100,
                    best_trial_id: Some(11),
                    best_sharpe_1e4: 19_200,
                },
            ),
            (
                CheckpointCursor::StrategyDiscovery {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    campaign_id: Uuid::now_v7(),
                    generation: 2,
                    candidate_cursor: 50,
                    total_candidates: 200,
                    passed_gauntlet: 3,
                    global_trial_n_snapshot: 450,
                },
                CheckpointCursor::StrategyDiscovery {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    campaign_id: Uuid::now_v7(),
                    generation: 2,
                    candidate_cursor: 51,
                    total_candidates: 200,
                    passed_gauntlet: 3,
                    global_trial_n_snapshot: 451,
                },
            ),
            (
                CheckpointCursor::MlTraining {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    model_family: "gbdt_meta".to_string(),
                    fold_idx: 1,
                    total_folds: 5,
                    epoch: 12,
                    best_val_brier_1e6: 185_000,
                    temp_weights_path: "/tmp/stage-fold1.bin".to_string(),
                },
                CheckpointCursor::MlTraining {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    model_family: "gbdt_meta".to_string(),
                    fold_idx: 1,
                    total_folds: 5,
                    epoch: 13,
                    best_val_brier_1e6: 181_000,
                    temp_weights_path: "/tmp/stage-fold1.bin".to_string(),
                },
            ),
            (
                CheckpointCursor::LedgerPostExit {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    last_decision_id: Uuid::now_v7(),
                    horizon_code: "+5m".to_string(),
                    processed_decisions: 120,
                    total_decisions: 500,
                },
                CheckpointCursor::LedgerPostExit {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    last_decision_id: Uuid::now_v7(),
                    horizon_code: "+15m".to_string(),
                    processed_decisions: 121,
                    total_decisions: 500,
                },
            ),
            (
                CheckpointCursor::AutoFactory {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    campaign_id: Uuid::now_v7(),
                    stage_num: 3,
                    stage_item_cursor: 10,
                    survivors_count: 4,
                    shadow_promoted_count: 0,
                },
                CheckpointCursor::AutoFactory {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    campaign_id: Uuid::now_v7(),
                    stage_num: 4,
                    stage_item_cursor: 0,
                    survivors_count: 4,
                    shadow_promoted_count: 1,
                },
            ),
            (
                CheckpointCursor::TaxReconcile {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    pan_entity_id: Uuid::now_v7(),
                    fy_label: "FY2026-27".to_string(),
                    broker: BrokerId::Zerodha,
                    last_fill_seq: 900,
                    reconciled_paise: Paise(12_500_000),
                    diff_records_flagged: 0,
                },
                CheckpointCursor::TaxReconcile {
                    schema_version: CHECKPOINT_SCHEMA_VERSION,
                    pan_entity_id: Uuid::now_v7(),
                    fy_label: "FY2026-27".to_string(),
                    broker: BrokerId::Zerodha,
                    last_fill_seq: 901,
                    reconciled_paise: Paise(12_650_000),
                    diff_records_flagged: 0,
                },
            ),
        ];

        assert_eq!(variants.len(), 8);
        for (prev, next) in &variants {
            let encoded = prev.to_bounded_json().expect("encode prev");
            let decoded = CheckpointCursor::from_json(&encoded).expect("decode prev");
            assert_eq!(&decoded, prev);
            assert!(next.advances_past(prev), "expected forward advance");
            assert!(!prev.advances_past(prev), "identical cursor cannot advance");
            assert!(
                !prev.advances_past(next),
                "regressed cursor cannot advance past next"
            );

            // Reject unknown field strictly (`deny_unknown_fields`).
            let mut mutated = encoded.clone();
            mutated
                .as_object_mut()
                .expect("object")
                .insert("unexpected_drift_field".to_string(), serde_json::json!(42));
            assert!(
                CheckpointCursor::from_json(&mutated).is_err(),
                "unknown field must be rejected"
            );
        }

        // Reject oversized checkpoint payload (> 65_536 bytes).
        let huge = CheckpointCursor::Compaction {
            schema_version: CHECKPOINT_SCHEMA_VERSION,
            tier: MedallionTier::Gold,
            partition_date: d1,
            last_parquet_file: "x".repeat(MAX_CHECKPOINT_JSON_BYTES + 16),
            files_compacted: 1,
            bytes_written: 1,
        };
        assert!(matches!(
            huge.to_bounded_json(),
            Err(CheckpointError::PayloadTooLarge { .. })
        ));
    }
}
