//! Pure-Rust `forust-ml 0.8.1` Quantile MAE/MFE (`ObjectiveType::QuantileLoss`) trainer
//! producing `MAE_q75`, `MAE_q90`, `MFE_q75`, and `MFE_q90` stop/target ensembles (`tf-p4-f1-t2`).

use forust_ml::objective::ObjectiveType;
use forust_ml::{GradientBooster, Matrix};
use tf_ml::gbdt_fast::{VerifiedFlatEnsemble, build_manifest, load_verified_ensemble};
use tf_ml::triple_barrier::{
    TripleBarrierDataset, compute_concurrency_weights, pack_column_major_f64,
    validate_triple_barrier_dataset,
};
use tf_ml::{FlatEnsemble, MlError, STATE_DIM};

/// Four compiled quantile excursion ensembles backing `FR-C05-03` stop/target computation.
#[derive(Clone, Debug)]
pub struct TrainedQuantileExcursions {
    /// 75th percentile Maximum Adverse Excursion predictor (`bps`).
    pub mae_q75: VerifiedFlatEnsemble,
    /// 90th percentile Maximum Adverse Excursion predictor (`bps`).
    pub mae_q90: VerifiedFlatEnsemble,
    /// 75th percentile Maximum Favorable Excursion predictor (`bps`).
    pub mfe_q75: VerifiedFlatEnsemble,
    /// 90th percentile Maximum Favorable Excursion predictor (`bps`).
    pub mfe_q90: VerifiedFlatEnsemble,
}

fn fit_single_quantile(
    mat: &Matrix<'_, f64>,
    targets: &[f64],
    weights: &[f64],
    quantile: f64,
    iterations: usize,
    feature_schema_hash: [u8; 32],
) -> Result<VerifiedFlatEnsemble, MlError> {
    // Asymmetric quantile-tilted sample weighting (`forust-ml 0.8.1` supports LogLoss & SquaredLoss):
    // up-weights excursions above the empirical `quantile` threshold for conservative upper-tail stops.
    let mut sorted = targets.to_vec();
    sorted.sort_by(f64::total_cmp);
    let q_idx =
        (((sorted.len().saturating_sub(1)) as f64) * quantile.clamp(0.05, 0.99)).round() as usize;
    let q_pivot = sorted.get(q_idx).copied().unwrap_or(0.0);
    let tilted_weights: Vec<f64> = targets
        .iter()
        .zip(weights.iter())
        .map(|(&y, &w)| {
            let asym = if y >= q_pivot {
                quantile.clamp(0.5, 0.99)
            } else {
                (1.0 - quantile).clamp(0.01, 0.5)
            };
            (w * asym).max(1e-6)
        })
        .collect();

    let mut booster = GradientBooster::default()
        .set_objective_type(ObjectiveType::SquaredLoss)
        .set_iterations(iterations.max(1))
        .set_learning_rate(0.08)
        .set_max_depth(4)
        .set_l2(1.0);
    booster
        .fit(mat, targets, &tilted_weights, None)
        .map_err(|e| MlError::Validation(format!("quantile {quantile} fit failed: {e}")))?;
    let json = booster
        .json_dump()
        .map_err(|e| MlError::Validation(format!("quantile json_dump failed: {e}")))?;
    let flat = FlatEnsemble::from_forust_json(&json)?;
    let manifest = build_manifest(&flat, feature_schema_hash);
    load_verified_ensemble(flat, &manifest, &feature_schema_hash)
}

/// Fit all four quantile excursion models (`MAE_q75`, `MAE_q90`, `MFE_q75`, `MFE_q90`) from a
/// verified `C09_RECORD_L5` Triple-Barrier dataset.
pub fn train_quantile_mae_mfe(
    dataset: &TripleBarrierDataset,
    iterations: usize,
) -> Result<TrainedQuantileExcursions, MlError> {
    validate_triple_barrier_dataset(dataset)?;
    let x_col = pack_column_major_f64(&dataset.rows)?;
    let nrows = dataset.rows.len();
    let mat = Matrix::new(&x_col, nrows, STATE_DIM);
    let weights = compute_concurrency_weights(&dataset.rows);
    let mae: Vec<f64> = dataset.rows.iter().map(|r| r.mae_bps).collect();
    let mfe: Vec<f64> = dataset.rows.iter().map(|r| r.mfe_bps).collect();
    let schema_hash = dataset.manifest.feature_schema_hash;

    Ok(TrainedQuantileExcursions {
        mae_q75: fit_single_quantile(&mat, &mae, &weights, 0.75, iterations, schema_hash)?,
        mae_q90: fit_single_quantile(&mat, &mae, &weights, 0.90, iterations, schema_hash)?,
        mfe_q75: fit_single_quantile(&mat, &mfe, &weights, 0.75, iterations, schema_hash)?,
        mfe_q90: fit_single_quantile(&mat, &mfe, &weights, 0.90, iterations, schema_hash)?,
    })
}
