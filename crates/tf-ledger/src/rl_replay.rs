//! Decision Ledger Unified Weighted Offline RL Replay Buffer (`tf-p4-f10-t1`, `m0023` `rl_replay_manifests`).
//!
//! Assembles transition tuples with fixed provenance weights (`LIVE = 10_000 bps`,
//! `PAPER = 6_500 bps`, `JOURNAL_CF = 4_000 bps`), mandates `>= 5%` (`>= 500 bps`) skipped-signal
//! representation (`LedgerError::InsufficientSkippedSignals`), and seals immutable Parquet files
//! with `blake3 1.8.9`.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow::array::{
    ArrayRef, BooleanArray, FixedSizeListArray, Float32Array, Int32Array, Int64Array, UInt8Array,
    UInt16Array,
};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use parquet::arrow::ArrowWriter;
use parquet::basic::{Compression, ZstdLevel};
use parquet::file::properties::WriterProperties;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::similarity::EMBEDDING_DIM;

/// Fixed provenance weight for real `LIVE` transitions (`1.00 = 10_000 bps`).
pub const WEIGHT_LIVE_BPS: u16 = 10_000;
/// Fixed provenance weight for `PAPER` transitions (`0.65 = 6_500 bps`).
pub const WEIGHT_PAPER_BPS: u16 = 6_500;
/// Fixed provenance weight for `JOURNAL_CF` post-exit counterfactual transitions (`0.40 = 4_000 bps`).
pub const WEIGHT_JOURNAL_CF_BPS: u16 = 4_000;
/// Minimum mandatory skipped-signal share (`5.00% = 500 bps`; matches `m0023` CHECK constraint).
pub const MIN_SKIPPED_SHARE_BPS: i32 = 500;
/// Canonical reward formula identifier persisted in `rl_replay_manifests`.
pub const REWARD_FORMULA_VERSION: &str = "V1_CVAR_MAE_REGRET";

/// Provenance source class of an offline RL replay transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReplaySource {
    /// Live production fill/decision (`10_000 bps`).
    Live,
    /// Paper shard fill/decision (`6_500 bps`).
    Paper,
    /// Post-exit / skipped counterfactual trajectory (`4_000 bps`).
    JournalCf,
}

impl ReplaySource {
    /// Returns canonical fixed source weight in basis points (`10_000`, `6_500`, `4_000`).
    #[must_use]
    pub const fn weight_bps(self) -> u16 {
        match self {
            Self::Live => WEIGHT_LIVE_BPS,
            Self::Paper => WEIGHT_PAPER_BPS,
            Self::JournalCf => WEIGHT_JOURNAL_CF_BPS,
        }
    }
}

/// Errors raised when validating or sealing the decision ledger unified weighted offline RL replay buffer.
#[derive(Debug, Error)]
pub enum LedgerError {
    /// Manifest rejected because skipped-signal representation fell below `500 bps` (`5%`).
    #[error("skipped_share_bps {actual_bps} < required {required_bps} (5%)")]
    InsufficientSkippedSignals {
        /// Observed skipped share in bps.
        actual_bps: i32,
        /// Minimum floor (`500`).
        required_bps: i32,
    },
    /// No transitions provided.
    #[error("cannot seal empty offline RL replay manifest")]
    EmptyReplayBuffer,
    /// Non-finite value rejected in state or next_state tensor.
    #[error("non-finite float in replay transition {transition_idx}")]
    NonFiniteState {
        /// Transition index.
        transition_idx: usize,
    },
    /// Propensity outside valid `(0, 10_000]` bps bounds.
    #[error("invalid propensity_bps {propensity_bps} in transition {transition_idx}")]
    InvalidPropensity {
        /// Transition index.
        transition_idx: usize,
        /// Observed propensity.
        propensity_bps: u16,
    },
    /// Parquet / Arrow serialization failure.
    #[error("parquet write failure: {0}")]
    Parquet(String),
    /// Filesystem IO failure.
    #[error("io failure: {0}")]
    Io(#[from] std::io::Error),
}

/// One transition tuple in the unified weighted offline RL replay buffer.
#[derive(Clone, Debug, PartialEq)]
pub struct WeightedReplayTransition {
    /// 64D state embedding (strictly finite).
    pub state: [f32; EMBEDDING_DIM],
    /// Discrete action id (`0` = skip, `1..=5` = enter/manage/exit).
    pub action: u8,
    /// Net return after statutory charges & slippage in integer bps.
    pub reward_net_cost_bps: i32,
    /// Tail-risk CVaR penalty term in integer bps (`>= 0`).
    pub cvar_tail_penalty_bps: i32,
    /// 64D next state embedding (strictly finite).
    pub next_state: [f32; EMBEDDING_DIM],
    /// Episode terminal flag.
    pub done: bool,
    /// Provenance source determining fixed `source_weight_bps`.
    pub source: ReplaySource,
    /// Behavior-policy action propensity in bps (`1..=10_000`) for unbiased DR-OPE.
    pub propensity_bps: u16,
    /// Canonical regime id (`0..=4`).
    pub regime_id: u8,
    /// True iff this tuple represents a skipped candidate signal (`action == 0` / counterfactual).
    pub is_skipped_signal: bool,
}

impl WeightedReplayTransition {
    /// Fixed provenance weight (`LIVE=10_000`, `PAPER=6_500`, `JOURNAL_CF=4_000` bps).
    #[must_use]
    pub const fn source_weight_bps(&self) -> u16 {
        self.source.weight_bps()
    }
}

/// Immutable manifest metadata persisted into `m0023` `rl_replay_manifests`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RlReplayManifestRecord {
    /// Manifest UUID.
    pub manifest_id: Uuid,
    /// 32-byte BLAKE3 snapshot hash of written Parquet bytes.
    pub dataset_snapshot_hash: [u8; 32],
    /// 32-byte BLAKE3 feature schema hash.
    pub feature_schema_hash: [u8; 32],
    /// Count of `LIVE` transitions.
    pub live_rows: i64,
    /// Count of `PAPER` transitions.
    pub paper_rows: i64,
    /// Count of `JOURNAL_CF` transitions.
    pub counterfactual_rows: i64,
    /// Count of skipped-signal transitions.
    pub skipped_rows: i64,
    /// Exact skipped share in bps (`>= 500`).
    pub skipped_fraction_bps: i32,
    /// Fixed `LIVE` weight (`10_000` bps = `1.00`).
    pub weight_live_bps: u16,
    /// Fixed `PAPER` weight (`6_500` bps = `0.65`).
    pub weight_paper_bps: u16,
    /// Fixed `JOURNAL_CF` weight (`4_000` bps = `0.40`).
    pub weight_counterfactual_bps: u16,
    /// Reward formula version tag.
    pub reward_formula_version: String,
    /// 64-char BLAKE3 hex digest of the sealed Parquet dataset.
    pub manifest_blake3_hex: String,
    /// Path to sealed immutable Parquet file.
    pub parquet_path: PathBuf,
}

/// Validates transitions, enforces `skipped_share_bps >= 500`, writes a Zstd-compressed Parquet
/// file under `out_dir`, seals it via `blake3 1.8.9`, and returns the `rl_replay_manifests` record.
///
/// # Errors
/// Returns [`LedgerError`] if the buffer is empty, contains non-finite floats or invalid
/// propensities, has `< 5%` skipped signals, or fails Parquet serialization.
pub fn seal_weighted_replay_manifest(
    transitions: &[WeightedReplayTransition],
    feature_schema_hash: [u8; 32],
    out_dir: &Path,
) -> Result<RlReplayManifestRecord, LedgerError> {
    if transitions.is_empty() {
        return Err(LedgerError::EmptyReplayBuffer);
    }

    let mut live_rows = 0_i64;
    let mut paper_rows = 0_i64;
    let mut cf_rows = 0_i64;
    let mut skipped_rows = 0_i64;

    for (idx, t) in transitions.iter().enumerate() {
        if !t.state.iter().all(|v| v.is_finite()) || !t.next_state.iter().all(|v| v.is_finite()) {
            return Err(LedgerError::NonFiniteState {
                transition_idx: idx,
            });
        }
        if t.propensity_bps == 0 || t.propensity_bps > 10_000 {
            return Err(LedgerError::InvalidPropensity {
                transition_idx: idx,
                propensity_bps: t.propensity_bps,
            });
        }
        match t.source {
            ReplaySource::Live => live_rows += 1,
            ReplaySource::Paper => paper_rows += 1,
            ReplaySource::JournalCf => cf_rows += 1,
        }
        if t.is_skipped_signal {
            skipped_rows += 1;
        }
    }

    let total = transitions.len() as i64;
    let skipped_fraction_bps = i32::try_from((skipped_rows * 10_000) / total).unwrap_or(0);
    if skipped_fraction_bps < MIN_SKIPPED_SHARE_BPS {
        return Err(LedgerError::InsufficientSkippedSignals {
            actual_bps: skipped_fraction_bps,
            required_bps: MIN_SKIPPED_SHARE_BPS,
        });
    }

    std::fs::create_dir_all(out_dir)?;
    let tmp_path = out_dir.join(format!("replay_tmp_{}.parquet", Uuid::now_v7()));
    write_replay_parquet(transitions, &tmp_path)?;

    let bytes = std::fs::read(&tmp_path)?;
    let digest = blake3::hash(&bytes);
    let blake3_hex = digest.to_hex().to_string();
    let final_path = out_dir.join(format!("rl_replay_{}.parquet", &blake3_hex[..12]));
    std::fs::rename(&tmp_path, &final_path)?;

    Ok(RlReplayManifestRecord {
        manifest_id: Uuid::now_v7(),
        dataset_snapshot_hash: *digest.as_bytes(),
        feature_schema_hash,
        live_rows,
        paper_rows,
        counterfactual_rows: cf_rows,
        skipped_rows,
        skipped_fraction_bps,
        weight_live_bps: WEIGHT_LIVE_BPS,
        weight_paper_bps: WEIGHT_PAPER_BPS,
        weight_counterfactual_bps: WEIGHT_JOURNAL_CF_BPS,
        reward_formula_version: REWARD_FORMULA_VERSION.to_owned(),
        manifest_blake3_hex: blake3_hex,
        parquet_path: final_path,
    })
}

fn write_replay_parquet(
    transitions: &[WeightedReplayTransition],
    path: &Path,
) -> Result<(), LedgerError> {
    let dim = i32::try_from(EMBEDDING_DIM).unwrap_or(64);
    let elem_field = Arc::new(Field::new("item", DataType::Float32, false));
    let schema = Arc::new(Schema::new(vec![
        Field::new(
            "state",
            DataType::FixedSizeList(elem_field.clone(), dim),
            false,
        ),
        Field::new("action", DataType::UInt8, false),
        Field::new("reward_net_cost_bps", DataType::Int32, false),
        Field::new("cvar_tail_penalty_bps", DataType::Int32, false),
        Field::new(
            "next_state",
            DataType::FixedSizeList(elem_field.clone(), dim),
            false,
        ),
        Field::new("done", DataType::Boolean, false),
        Field::new("source_weight_bps", DataType::UInt16, false),
        Field::new("propensity_bps", DataType::UInt16, false),
        Field::new("regime_id", DataType::UInt8, false),
        Field::new("is_skipped_signal", DataType::Boolean, false),
        Field::new("seq_idx", DataType::Int64, false),
    ]));

    let mut flat_s = Vec::with_capacity(transitions.len() * EMBEDDING_DIM);
    let mut flat_ns = Vec::with_capacity(transitions.len() * EMBEDDING_DIM);
    let mut actions = Vec::with_capacity(transitions.len());
    let mut rewards = Vec::with_capacity(transitions.len());
    let mut cvars = Vec::with_capacity(transitions.len());
    let mut dones = Vec::with_capacity(transitions.len());
    let mut weights = Vec::with_capacity(transitions.len());
    let mut props = Vec::with_capacity(transitions.len());
    let mut regimes = Vec::with_capacity(transitions.len());
    let mut skipped = Vec::with_capacity(transitions.len());
    let mut seqs = Vec::with_capacity(transitions.len());

    for (idx, t) in transitions.iter().enumerate() {
        flat_s.extend_from_slice(&t.state);
        flat_ns.extend_from_slice(&t.next_state);
        actions.push(t.action);
        rewards.push(t.reward_net_cost_bps);
        cvars.push(t.cvar_tail_penalty_bps);
        dones.push(t.done);
        weights.push(t.source_weight_bps());
        props.push(t.propensity_bps);
        regimes.push(t.regime_id);
        skipped.push(t.is_skipped_signal);
        seqs.push(idx as i64);
    }

    let s_list = FixedSizeListArray::try_new(
        elem_field.clone(),
        dim,
        Arc::new(Float32Array::from(flat_s)) as ArrayRef,
        None,
    )
    .map_err(|e| LedgerError::Parquet(e.to_string()))?;
    let ns_list = FixedSizeListArray::try_new(
        elem_field,
        dim,
        Arc::new(Float32Array::from(flat_ns)) as ArrayRef,
        None,
    )
    .map_err(|e| LedgerError::Parquet(e.to_string()))?;

    let batch = RecordBatch::try_new(
        schema.clone(),
        vec![
            Arc::new(s_list),
            Arc::new(UInt8Array::from(actions)),
            Arc::new(Int32Array::from(rewards)),
            Arc::new(Int32Array::from(cvars)),
            Arc::new(ns_list),
            Arc::new(BooleanArray::from(dones)),
            Arc::new(UInt16Array::from(weights)),
            Arc::new(UInt16Array::from(props)),
            Arc::new(UInt8Array::from(regimes)),
            Arc::new(BooleanArray::from(skipped)),
            Arc::new(Int64Array::from(seqs)),
        ],
    )
    .map_err(|e| LedgerError::Parquet(e.to_string()))?;

    let file = File::create(path)?;
    let props_w = WriterProperties::builder()
        .set_compression(Compression::ZSTD(
            ZstdLevel::try_new(3).map_err(|e| LedgerError::Parquet(e.to_string()))?,
        ))
        .build();
    let mut writer = ArrowWriter::try_new(file, schema, Some(props_w))
        .map_err(|e| LedgerError::Parquet(e.to_string()))?;
    writer
        .write(&batch)
        .map_err(|e| LedgerError::Parquet(e.to_string()))?;
    writer
        .close()
        .map_err(|e| LedgerError::Parquet(e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_transition(source: ReplaySource, skipped: bool, reward: i32) -> WeightedReplayTransition {
        WeightedReplayTransition {
            state: [0.25_f32; EMBEDDING_DIM],
            action: if skipped { 0 } else { 1 },
            reward_net_cost_bps: reward,
            cvar_tail_penalty_bps: 40,
            next_state: [0.30_f32; EMBEDDING_DIM],
            done: true,
            source,
            propensity_bps: 5_000,
            regime_id: 0,
            is_skipped_signal: skipped,
        }
    }

    #[test]
    fn enforces_5pct_skipped_floor_and_seals_weighted_blake3_parquet() {
        let dir = std::env::temp_dir().join(format!("tf_rl_replay_{}", Uuid::now_v7()));
        let schema_hash = [0xAB_u8; 32];

        // 25 transitions with 1 skipped (4% = 400 bps < 500 bps) -> MUST FAIL!
        let mut too_few_skipped: Vec<WeightedReplayTransition> = (0..24)
            .map(|_| mk_transition(ReplaySource::Live, false, 120))
            .collect();
        too_few_skipped.push(mk_transition(ReplaySource::JournalCf, true, -30));
        let err = seal_weighted_replay_manifest(&too_few_skipped, schema_hash, &dir).unwrap_err();
        assert!(matches!(
            err,
            LedgerError::InsufficientSkippedSignals {
                actual_bps: 400,
                required_bps: 500
            }
        ));

        // 20 transitions: 10 LIVE, 6 PAPER, 4 JOURNAL_CF (2 skipped = 10% = 1000 bps >= 500 bps)
        let mut valid = Vec::new();
        for _ in 0..10 {
            valid.push(mk_transition(ReplaySource::Live, false, 150));
        }
        for _ in 0..6 {
            valid.push(mk_transition(ReplaySource::Paper, false, 95));
        }
        for i in 0..4 {
            valid.push(mk_transition(ReplaySource::JournalCf, i < 2, -25));
        }

        let manifest = seal_weighted_replay_manifest(&valid, schema_hash, &dir).unwrap();
        assert_eq!(manifest.live_rows, 10);
        assert_eq!(manifest.paper_rows, 6);
        assert_eq!(manifest.counterfactual_rows, 4);
        assert_eq!(manifest.skipped_rows, 2);
        assert_eq!(manifest.skipped_fraction_bps, 1_000);
        assert_eq!(manifest.weight_live_bps, 10_000);
        assert_eq!(manifest.weight_paper_bps, 6_500);
        assert_eq!(manifest.weight_counterfactual_bps, 4_000);
        assert_eq!(manifest.manifest_blake3_hex.len(), 64);
        assert!(manifest.parquet_path.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
