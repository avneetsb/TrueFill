//! Pure-Rust `forust-ml 0.8.1` Meta-Label GBDT trainer (`ObjectiveType::{LogLoss, SquaredLoss}`,
//! `save_booster`/`load_booster`, column-major `Matrix`, concurrency uniqueness weights, and
//! `PRE-C05-01` dataset origin guard — `tf-p4-f1-t2`).

use std::path::Path;

use forust_ml::objective::ObjectiveType;
use forust_ml::{GradientBooster, Matrix};
use serde::{Deserialize, Serialize};
use tf_ml::gbdt_fast::{
    FlatEnsembleManifest, VerifiedFlatEnsemble, build_manifest, load_verified_ensemble,
};
use tf_ml::triple_barrier::{
    TripleBarrierDataset, compute_concurrency_weights, pack_column_major_f64,
    validate_triple_barrier_dataset,
};
use tf_ml::{FlatEnsemble, MlError, STATE_DIM};

/// Training hyperparameters for [`train_meta_gbdt`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MetaGbdtConfig {
    /// Boosting iterations (trees).
    pub iterations: usize,
    /// Learning rate.
    pub learning_rate: f32,
    /// Maximum tree depth.
    pub max_depth: usize,
    /// L2 leaf regularization.
    pub l2: f32,
    /// Objective family (`true` = `LogLoss` meta-labeling, `false` = `SquaredLoss` bps regression).
    pub binary_meta_label: bool,
}

impl Default for MetaGbdtConfig {
    fn default() -> Self {
        Self {
            iterations: 20,
            learning_rate: 0.08,
            max_depth: 4,
            l2: 1.0,
            binary_meta_label: true,
        }
    }
}

/// Output artifact emitted by [`train_meta_gbdt`].
#[derive(Clone, Debug)]
pub struct TrainedMetaGbdt {
    /// Verified zero-allocation `16 B FlatTreeNode` compiled ensemble.
    pub compiled: VerifiedFlatEnsemble,
    /// Signed manifest (`ml_model_hash` + `feature_schema_hash`).
    pub manifest: FlatEnsembleManifest,
    /// Serialized `forust-ml` JSON booster string for persistence (`save_booster`/`load_booster`).
    pub booster_json: String,
}

/// Train a deterministic `forust-ml 0.8.1` GBDT over a `C09_RECORD_L5` Triple-Barrier dataset
/// weighted by concurrency uniqueness `w_i = 1 / mean_concurrency_i`.
pub fn train_meta_gbdt(
    dataset: &TripleBarrierDataset,
    cfg: &MetaGbdtConfig,
) -> Result<TrainedMetaGbdt, MlError> {
    validate_triple_barrier_dataset(dataset)?;
    let x_col = pack_column_major_f64(&dataset.rows)?;
    let nrows = dataset.rows.len();
    let mat = Matrix::new(&x_col, nrows, STATE_DIM);

    let y: Vec<f64> = if cfg.binary_meta_label {
        dataset.rows.iter().map(|r| r.meta_label).collect()
    } else {
        dataset.rows.iter().map(|r| r.realized_net_bps).collect()
    };
    let sample_weights = compute_concurrency_weights(&dataset.rows);

    let objective = if cfg.binary_meta_label {
        ObjectiveType::LogLoss
    } else {
        ObjectiveType::SquaredLoss
    };

    let mut booster = GradientBooster::default()
        .set_objective_type(objective)
        .set_iterations(cfg.iterations.max(1))
        .set_learning_rate(cfg.learning_rate)
        .set_max_depth(cfg.max_depth.clamp(1, 8))
        .set_l2(cfg.l2.max(0.0));

    booster
        .fit(&mat, &y, &sample_weights, None)
        .map_err(|e| MlError::Validation(format!("forust-ml fit failed: {e}")))?;

    let booster_json = booster
        .json_dump()
        .map_err(|e| MlError::Validation(format!("forust-ml json_dump failed: {e}")))?;
    let flat = FlatEnsemble::from_forust_json(&booster_json)?;
    let manifest = build_manifest(&flat, dataset.manifest.feature_schema_hash);
    let compiled = load_verified_ensemble(flat, &manifest, &dataset.manifest.feature_schema_hash)?;

    Ok(TrainedMetaGbdt {
        compiled,
        manifest,
        booster_json,
    })
}

/// Persist and verify round-trip reload of a trained `forust-ml 0.8.1` booster via
/// `save_booster` / `load_booster`.
pub fn save_and_reload_booster(
    booster: &GradientBooster,
    path: &Path,
) -> Result<GradientBooster, MlError> {
    let path_str = path
        .to_str()
        .ok_or_else(|| MlError::Validation("non-UTF-8 booster path".to_string()))?;
    booster
        .save_booster(path_str)
        .map_err(|e| MlError::Validation(format!("save_booster failed: {e}")))?;
    GradientBooster::load_booster(path_str)
        .map_err(|e| MlError::Validation(format!("load_booster failed: {e}")))
}
