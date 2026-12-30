//! C05 Triple-Barrier dataset contract (`PRE-C05-01`) and López de Prado concurrency uniqueness
//! weights `w_i = 1 / mean_concurrency_i` (`tf-p4-f1-t2`).

use serde::{Deserialize, Serialize};

use crate::{MlError, STATE_DIM};

/// Required dataset origin tag enforcing `PRE-C05-01` (training strictly from `C09_RECORD_L5`).
pub const REQUIRED_DATASET_ORIGIN: &str = "C09_RECORD_L5";

/// Immutable manifest header attached to a C05 Triple-Barrier Parquet training snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TripleBarrierManifest {
    /// Origin string — MUST equal [`REQUIRED_DATASET_ORIGIN`].
    pub dataset_origin: String,
    /// 32-byte BLAKE3 snapshot digest.
    pub dataset_snapshot_hash: [u8; 32],
    /// 32-byte BLAKE3 feature-schema digest.
    pub feature_schema_hash: [u8; 32],
    /// Row count included in the snapshot.
    pub row_count: usize,
}

/// Single labeled Triple-Barrier training sample generated from `C09_RECORD_L5`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TripleBarrierRow {
    /// Signal entry timestamp (`ns` UTC).
    pub entry_ts_ns: i64,
    /// Barrier exit timestamp (`ns` UTC, strictly `>= entry_ts_ns`).
    pub exit_ts_ns: i64,
    /// Canonical `64`-feature state vector (`build_state_vec_64`).
    pub features: Vec<f32>,
    /// Meta-label target (`1.0` if base signal succeeded net of costs, `0.0` otherwise).
    pub meta_label: f64,
    /// Realized net return in basis points.
    pub realized_net_bps: f64,
    /// Maximum Adverse Excursion (`>= 0`, basis points).
    pub mae_bps: f64,
    /// Maximum Favorable Excursion (`>= 0`, basis points).
    pub mfe_bps: f64,
}

/// Verified Triple-Barrier dataset ready for `forust-ml 0.8.1` training.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TripleBarrierDataset {
    /// Dataset provenance & schema manifest.
    pub manifest: TripleBarrierManifest,
    /// Validated training rows.
    pub rows: Vec<TripleBarrierRow>,
}

/// Enforce `PRE-C05-01` dataset provenance and row integrity before any GBDT fit.
pub fn validate_triple_barrier_dataset(dataset: &TripleBarrierDataset) -> Result<(), MlError> {
    if dataset.manifest.dataset_origin != REQUIRED_DATASET_ORIGIN {
        return Err(MlError::InvalidDatasetOrigin(
            dataset.manifest.dataset_origin.clone(),
        ));
    }
    if dataset.rows.is_empty() {
        return Err(MlError::Validation(
            "triple-barrier dataset must contain at least 1 row".to_string(),
        ));
    }
    for (idx, row) in dataset.rows.iter().enumerate() {
        if row.features.len() != STATE_DIM {
            return Err(MlError::Validation(format!(
                "row {idx} feature dim {} != expected {STATE_DIM}",
                row.features.len()
            )));
        }
        if row.exit_ts_ns < row.entry_ts_ns {
            return Err(MlError::Validation(format!(
                "row {idx} exit_ts_ns < entry_ts_ns (non-causal barrier)"
            )));
        }
        if !row.meta_label.is_finite()
            || !row.realized_net_bps.is_finite()
            || !row.mae_bps.is_finite()
            || !row.mfe_bps.is_finite()
        {
            return Err(MlError::Validation(format!(
                "row {idx} contains non-finite label/excursion value"
            )));
        }
    }
    Ok(())
}

/// Compute average uniqueness sample weights `w_i = 1 / mean_concurrency_i` over overlapping
/// trade lifespans `[entry_ts_ns, exit_ts_ns]` so clustered concurrent bars are down-weighted.
#[must_use]
pub fn compute_concurrency_weights(rows: &[TripleBarrierRow]) -> Vec<f64> {
    if rows.is_empty() {
        return Vec::new();
    }
    let mut weights = Vec::with_capacity(rows.len());
    for (i, ri) in rows.iter().enumerate() {
        let mut overlap_count = 0_usize;
        for (j, rj) in rows.iter().enumerate() {
            if i == j || (rj.entry_ts_ns <= ri.exit_ts_ns && rj.exit_ts_ns >= ri.entry_ts_ns) {
                overlap_count += 1;
            }
        }
        let denom = (overlap_count.max(1)) as f64;
        weights.push(1.0 / denom);
    }
    // Normalize so mean sample weight is 1.0 (preserving effective learning rate).
    let sum: f64 = weights.iter().sum();
    if sum > 0.0 {
        let scale = (weights.len() as f64) / sum;
        for w in &mut weights {
            *w *= scale;
        }
    }
    weights
}

/// Pack row-major `STATE_DIM` features into column-major `Vec<f64>` required by `forust_ml::Matrix`.
pub fn pack_column_major_f64(rows: &[TripleBarrierRow]) -> Result<Vec<f64>, MlError> {
    if rows.is_empty() {
        return Err(MlError::Validation(
            "cannot pack empty dataset into column-major matrix".to_string(),
        ));
    }
    let n = rows.len();
    let mut col_major = vec![0.0_f64; n * STATE_DIM];
    for (r_idx, row) in rows.iter().enumerate() {
        if row.features.len() != STATE_DIM {
            return Err(MlError::Validation(format!(
                "row {r_idx} feature count {} != {STATE_DIM}",
                row.features.len()
            )));
        }
        for (c_idx, &v) in row.features.iter().enumerate() {
            col_major[c_idx * n + r_idx] = f64::from(v);
        }
    }
    Ok(col_major)
}
