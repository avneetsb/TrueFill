//! Decision Ledger Gold Offline-RL Parquet Trajectory Exporter (`tf-p3-f7-t2`).
//!
//! Writes Arrow `60.x` / Parquet `60.x` Zstd-3 immutable partitions (`row_group = 65_536`) to
//! `gold/rl_trajectories/strategy={strategy_id}/date={YYYY-MM-DD}/traj-{blake3_8}.parquet`
//! computing `Reward_RL = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps)`, excluding
//! `coverage_pct < 98.0%` and `FULL_SYNTH=4`, rejecting `NaN`/`Inf` tensors, and blocking
//! `manifest.json` seal whenever `skipped_fraction < 0.05`.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow::array::{
    ArrayRef, BooleanArray, FixedSizeListArray, Float32Array, Int64Array, StringArray, UInt8Array,
    UInt32Array,
};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use parquet::arrow::ArrowWriter;
use parquet::basic::{Compression, ZstdLevel};
use parquet::file::properties::WriterProperties;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::similarity::EMBEDDING_DIM;

/// Exact minimum data coverage floor (`98.0%`).
pub const RL_MIN_COVERAGE_PCT: f32 = 98.0;
/// Excluded full-synthetic provenance code (`FULL_SYNTH = 4`).
pub const PROVENANCE_FULL_SYNTH: i16 = 4;
/// Minimum stratified skipped-signal fraction (`5.0%`, matching ML runtime).
pub const MIN_SKIPPED_FRACTION: f64 = 0.05;
/// Canonical Parquet row group size (`65_536` transitions).
pub const RL_ROW_GROUP_SIZE: usize = 65_536;
/// Alert code emitted on `P2` when skipped-signal fraction falls below `5%`.
pub const ALERT_LEDGER_RL_LOW_SKIPPED_FRACTION: &str = "LEDGER_RL_LOW_SKIPPED_FRACTION";

/// Errors raised by Gold RL Parquet export.
#[derive(Debug, Error)]
pub enum RlPackError {
    /// Non-finite float (`NaN` or `Inf`) found in `state_vec` or `next_state_vec`.
    #[error("non-finite float rejected in RL transition '{episode_id}' step {step_idx}")]
    NonFiniteTensor {
        /// Episode ID.
        episode_id: String,
        /// Step index.
        step_idx: u32,
    },
    /// No eligible transitions survived coverage & provenance filters.
    #[error("no eligible RL transitions after filtering")]
    EmptyDataset,
    /// Skipped-signal fraction below `5%` blocks `manifest.json` seal + emits `P2`.
    #[error(
        "skipped_fraction {actual:.4} < required {required:.2}; manifest seal blocked (emit P2)"
    )]
    InsufficientSkippedSignals {
        /// Observed skipped fraction.
        actual: f64,
        /// Required floor (`0.05`).
        required: f64,
    },
    /// Arrow/Parquet encoding failure.
    #[error("parquet/arrow export error: {0}")]
    Parquet(String),
    /// Filesystem IO failure.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    /// Unsafe path segment rejected (path traversal protection).
    #[error("invalid RL export path segment: {0}")]
    InvalidPath(String),
}

/// Raw transition candidate handed to the Gold RL exporter.
#[derive(Clone, Debug, PartialEq)]
pub struct RlTransitionInput {
    /// Episode / decision identifier.
    pub episode_id: String,
    /// Step index within episode.
    pub step_idx: u32,
    /// UTC epoch nanoseconds.
    pub ts_ns: i64,
    /// 64D current state vector (must be strictly finite).
    pub state_vec: [f32; EMBEDDING_DIM],
    /// Discrete action ID (`0` = skip, `1..` = enter/manage/exit).
    pub action_id: u8,
    /// Net return (`bps`) used to compute `Reward_RL`.
    pub net_ret_bps: f32,
    /// Adverse excursion (`bps >= 0`).
    pub mae_bps: f32,
    /// Post-exit regret (`bps >= 0`).
    pub regret_bps: f32,
    /// 64D next state vector (must be strictly finite).
    pub next_state_vec: [f32; EMBEDDING_DIM],
    /// Episode terminal flag.
    pub done: bool,
    /// Bar coverage percentage (`< 98.0` -> `EXCLUDED_LOW_COVERAGE`).
    pub coverage_pct: f32,
    /// Provenance code (`4` = `FULL_SYNTH` excluded).
    pub provenance_code: i16,
    /// True if transition originated from a skipped signal (`taken == false`).
    pub is_skipped_signal: bool,
}

/// Manifest sealed alongside immutable Gold RL Parquet partition (`manifest.json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RlTrajectoryManifest {
    /// Strategy identifier.
    pub strategy_id: String,
    /// Partition date (`YYYY-MM-DD`).
    pub partition_date: String,
    /// Relative Parquet filename (`traj-{blake3_8}.parquet`).
    pub parquet_file: String,
    /// Full BLAKE3 hex checksum of written Parquet bytes.
    pub blake3_hex: String,
    /// Eligible transitions written.
    pub transition_count: usize,
    /// Skipped transitions included.
    pub skipped_count: usize,
    /// Skipped fraction (`>= 0.05`).
    pub skipped_fraction: f64,
    /// Transitions dropped due to `coverage_pct < 98.0`.
    pub excluded_low_coverage: usize,
    /// Transitions dropped due to `FULL_SYNTH = 4`.
    pub excluded_full_synth: usize,
}

/// Compute exact Decision Ledger Offline-RL reward:
/// `Reward_RL = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0.0, regret_bps)`.
#[inline]
#[must_use]
pub fn compute_reward_rl(net_ret_bps: f32, mae_bps: f32, regret_bps: f32) -> f32 {
    net_ret_bps - 0.50 * mae_bps - 0.25 * regret_bps.max(0.0)
}

/// Canonical 10-column Arrow `Schema` for Gold RL Parquet partitions.
#[must_use]
pub fn rl_trajectory_schema() -> Arc<Schema> {
    let item_field = Arc::new(Field::new("item", DataType::Float32, false));
    Arc::new(Schema::new(vec![
        Field::new("episode_id", DataType::Utf8, false),
        Field::new("step_idx", DataType::UInt32, false),
        Field::new("ts_ns", DataType::Int64, false),
        Field::new(
            "state_vec",
            DataType::FixedSizeList(Arc::clone(&item_field), EMBEDDING_DIM as i32),
            false,
        ),
        Field::new("action_id", DataType::UInt8, false),
        Field::new("reward_f32", DataType::Float32, false),
        Field::new(
            "next_state_vec",
            DataType::FixedSizeList(item_field, EMBEDDING_DIM as i32),
            false,
        ),
        Field::new("done", DataType::Boolean, false),
        Field::new("regret_f32", DataType::Float32, false),
        Field::new("coverage_pct", DataType::Float32, false),
    ]))
}

fn validate_and_filter(
    inputs: &[RlTransitionInput],
) -> Result<(Vec<&RlTransitionInput>, usize, usize, usize), RlPackError> {
    let mut kept = Vec::with_capacity(inputs.len());
    let mut excluded_low_coverage = 0_usize;
    let mut excluded_full_synth = 0_usize;
    let mut skipped_count = 0_usize;

    for row in inputs {
        if !row.state_vec.iter().all(|v| v.is_finite())
            || !row.next_state_vec.iter().all(|v| v.is_finite())
            || !row.net_ret_bps.is_finite()
            || !row.mae_bps.is_finite()
            || !row.regret_bps.is_finite()
            || !row.coverage_pct.is_finite()
        {
            return Err(RlPackError::NonFiniteTensor {
                episode_id: row.episode_id.clone(),
                step_idx: row.step_idx,
            });
        }
        if row.provenance_code == PROVENANCE_FULL_SYNTH {
            excluded_full_synth += 1;
            continue;
        }
        if row.coverage_pct < RL_MIN_COVERAGE_PCT {
            excluded_low_coverage += 1;
            continue;
        }
        if row.is_skipped_signal {
            skipped_count += 1;
        }
        kept.push(row);
    }

    if kept.is_empty() {
        return Err(RlPackError::EmptyDataset);
    }
    let skipped_fraction = (skipped_count as f64) / (kept.len() as f64);
    if skipped_fraction < MIN_SKIPPED_FRACTION {
        return Err(RlPackError::InsufficientSkippedSignals {
            actual: skipped_fraction,
            required: MIN_SKIPPED_FRACTION,
        });
    }
    Ok((
        kept,
        skipped_count,
        excluded_low_coverage,
        excluded_full_synth,
    ))
}

fn validate_safe_segment(raw: &str, label: &str) -> Result<(), RlPackError> {
    if raw.is_empty() || raw.len() > 64 {
        return Err(RlPackError::InvalidPath(format!(
            "{label} must be 1..=64 characters"
        )));
    }
    if raw.contains("..") || raw.contains('/') || raw.contains('\\') {
        return Err(RlPackError::InvalidPath(format!(
            "{label} contains forbidden traversal characters"
        )));
    }
    if !raw
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(RlPackError::InvalidPath(format!(
            "{label} contains disallowed characters"
        )));
    }
    Ok(())
}

fn validate_iso_date_segment(raw: &str) -> Result<(), RlPackError> {
    let bytes = raw.as_bytes();
    let valid = bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[0..4].iter().all(u8::is_ascii_digit)
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..10].iter().all(u8::is_ascii_digit);
    if !valid {
        return Err(RlPackError::InvalidPath(
            "partition_date must be YYYY-MM-DD".to_string(),
        ));
    }
    Ok(())
}

fn verify_within_root(root: &Path, target: &Path) -> Result<(), RlPackError> {
    let root_canon = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    if let Some(ancestor) = target.ancestors().find(|p| p.exists()) {
        let anc_canon = ancestor.canonicalize()?;
        if !anc_canon.starts_with(&root_canon) {
            return Err(RlPackError::InvalidPath(
                "resolved export path escapes base_dir".to_string(),
            ));
        }
    }
    Ok(())
}

/// Build an Arrow [`RecordBatch`] from validated transitions (zero-copy Metal-ready layout).
pub fn build_rl_record_batch(rows: &[&RlTransitionInput]) -> Result<RecordBatch, RlPackError> {
    let n = rows.len();
    let schema = rl_trajectory_schema();
    let item_field = Arc::new(Field::new("item", DataType::Float32, false));

    let episode_ids = StringArray::from_iter_values(rows.iter().map(|r| r.episode_id.as_str()));
    let step_idxs = UInt32Array::from_iter_values(rows.iter().map(|r| r.step_idx));
    let ts_ns = Int64Array::from_iter_values(rows.iter().map(|r| r.ts_ns));
    let action_ids = UInt8Array::from_iter_values(rows.iter().map(|r| r.action_id));
    let rewards = Float32Array::from_iter_values(
        rows.iter()
            .map(|r| compute_reward_rl(r.net_ret_bps, r.mae_bps, r.regret_bps)),
    );
    let dones = BooleanArray::from_iter(rows.iter().map(|r| Some(r.done)));
    let regrets = Float32Array::from_iter_values(rows.iter().map(|r| r.regret_bps));
    let coverages = Float32Array::from_iter_values(rows.iter().map(|r| r.coverage_pct));

    let mut state_flat = Vec::with_capacity(n * EMBEDDING_DIM);
    let mut next_flat = Vec::with_capacity(n * EMBEDDING_DIM);
    for r in rows {
        state_flat.extend_from_slice(&r.state_vec);
        next_flat.extend_from_slice(&r.next_state_vec);
    }
    let state_list = FixedSizeListArray::try_new(
        Arc::clone(&item_field),
        EMBEDDING_DIM as i32,
        Arc::new(Float32Array::from(state_flat)) as ArrayRef,
        None,
    )
    .map_err(|e| RlPackError::Parquet(e.to_string()))?;
    let next_list = FixedSizeListArray::try_new(
        item_field,
        EMBEDDING_DIM as i32,
        Arc::new(Float32Array::from(next_flat)) as ArrayRef,
        None,
    )
    .map_err(|e| RlPackError::Parquet(e.to_string()))?;

    RecordBatch::try_new(
        schema,
        vec![
            Arc::new(episode_ids),
            Arc::new(step_idxs),
            Arc::new(ts_ns),
            Arc::new(state_list),
            Arc::new(action_ids),
            Arc::new(rewards),
            Arc::new(next_list),
            Arc::new(dones),
            Arc::new(regrets),
            Arc::new(coverages),
        ],
    )
    .map_err(|e| RlPackError::Parquet(e.to_string()))
}

/// Export immutable Zstd-3 Gold RL Parquet partition and sealed `manifest.json` under
/// `<base_dir>/gold/rl_trajectories/strategy=<strategy_id>/date=<partition_date>/`.
pub fn export_gold_rl_parquet(
    base_dir: impl AsRef<Path>,
    strategy_id: &str,
    partition_date: &str,
    inputs: &[RlTransitionInput],
) -> Result<(PathBuf, RlTrajectoryManifest), RlPackError> {
    let (kept, skipped_count, excluded_low_coverage, excluded_full_synth) =
        validate_and_filter(inputs)?;
    let batch = build_rl_record_batch(&kept)?;
    let schema = rl_trajectory_schema();

    let props = WriterProperties::builder()
        .set_compression(Compression::ZSTD(
            ZstdLevel::try_new(3).map_err(|e| RlPackError::Parquet(e.to_string()))?,
        ))
        .set_max_row_group_row_count(Some(RL_ROW_GROUP_SIZE))
        .build();

    let mut parquet_bytes = Vec::new();
    {
        let mut writer = ArrowWriter::try_new(&mut parquet_bytes, schema, Some(props))
            .map_err(|e| RlPackError::Parquet(e.to_string()))?;
        writer
            .write(&batch)
            .map_err(|e| RlPackError::Parquet(e.to_string()))?;
        writer
            .close()
            .map_err(|e| RlPackError::Parquet(e.to_string()))?;
    }

    let hash_hex = blake3::hash(&parquet_bytes).to_hex().to_string();
    let short_hash = &hash_hex[..8];
    validate_safe_segment(strategy_id, "strategy_id")?;
    validate_iso_date_segment(partition_date)?;
    let dir = base_dir
        .as_ref()
        .join("gold")
        .join("rl_trajectories")
        .join(format!("strategy={strategy_id}"))
        .join(format!("date={partition_date}"));
    verify_within_root(base_dir.as_ref(), &dir)?;
    std::fs::create_dir_all(&dir)?;

    let parquet_file = format!("traj-{short_hash}.parquet");
    let parquet_path = dir.join(&parquet_file);
    std::fs::write(&parquet_path, &parquet_bytes)?;

    let manifest = RlTrajectoryManifest {
        strategy_id: strategy_id.to_string(),
        partition_date: partition_date.to_string(),
        parquet_file,
        blake3_hex: hash_hex,
        transition_count: kept.len(),
        skipped_count,
        skipped_fraction: (skipped_count as f64) / (kept.len() as f64),
        excluded_low_coverage,
        excluded_full_synth,
    };
    let manifest_path = dir.join("manifest.json");
    let mut mf = File::create(&manifest_path)?;
    serde_json::to_writer_pretty(&mut mf, &manifest)
        .map_err(|e| RlPackError::Parquet(e.to_string()))?;

    Ok((parquet_path, manifest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_row(idx: u32, skipped: bool, cov: f32, prov: i16) -> RlTransitionInput {
        let mut s = [0.0_f32; EMBEDDING_DIM];
        s[0] = 0.7;
        s[1] = 0.7;
        let mut ns = [0.0_f32; EMBEDDING_DIM];
        ns[0] = 0.6;
        ns[1] = 0.8;
        RlTransitionInput {
            episode_id: format!("ep-{idx}"),
            step_idx: idx,
            ts_ns: 1_767_100_000_000_000_000 + i64::from(idx),
            state_vec: s,
            action_id: if skipped { 0 } else { 1 },
            net_ret_bps: 42.0,
            mae_bps: 10.0,
            regret_bps: 8.0,
            next_state_vec: ns,
            done: true,
            coverage_pct: cov,
            provenance_code: prov,
            is_skipped_signal: skipped,
        }
    }

    #[test]
    fn rl_pack_writes_zstd3_parquet_enforces_reward_coverage_skipped_and_finite_guards() {
        assert!((compute_reward_rl(42.0, 10.0, 8.0) - 35.0).abs() < 1e-5);

        let dir = std::env::temp_dir().join(format!("tf-ledger-rl-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&dir).expect("tempdir");
        let mut rows = Vec::new();
        for i in 0..100_u32 {
            rows.push(sample_row(i, i < 10, 99.5, 1)); // 10% skipped
        }
        rows.push(sample_row(101, false, 95.0, 1)); // excluded low coverage
        rows.push(sample_row(102, false, 99.9, PROVENANCE_FULL_SYNTH)); // excluded FULL_SYNTH

        let (path, manifest) = export_gold_rl_parquet(&dir, "strat-rl-1", "2026-12-30", &rows)
            .expect("export parquet");
        assert!(path.exists());
        assert!(
            path.to_string_lossy()
                .contains("gold/rl_trajectories/strategy=strat-rl-1/date=2026-12-30/traj-")
        );
        assert_eq!(manifest.transition_count, 100);
        assert_eq!(manifest.skipped_count, 10);
        assert_eq!(manifest.excluded_low_coverage, 1);
        assert_eq!(manifest.excluded_full_synth, 1);
        assert!(manifest.skipped_fraction >= 0.05);

        // < 5% skipped blocks manifest seal
        let low_skip: Vec<_> = (0..100_u32)
            .map(|i| sample_row(i, i < 2, 99.5, 1))
            .collect();
        assert!(matches!(
            export_gold_rl_parquet(&dir, "strat-rl-1", "2026-12-30", &low_skip),
            Err(RlPackError::InsufficientSkippedSignals { .. })
        ));

        // NaN tensor rejected
        let mut bad = sample_row(0, true, 99.5, 1);
        bad.state_vec[3] = f32::NAN;
        assert!(matches!(
            export_gold_rl_parquet(&dir, "strat-rl-1", "2026-12-30", &[bad]),
            Err(RlPackError::NonFiniteTensor { .. })
        ));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(validate_safe_segment("../etc", "strategy_id").is_err());
        assert!(validate_safe_segment("strat/evil", "strategy_id").is_err());
        assert!(validate_iso_date_segment("2026-12-30").is_ok());
        assert!(validate_iso_date_segment("2026/12/30").is_err());
        assert!(validate_iso_date_segment("../../tmp").is_err());
    }
}
