//! `candle-core 0.11.1` / `candle-nn 0.11.1` CQL Offline RL trainer wrapper inside `ml-service`
//! (`tf-p4-f2-t1`), enforcing `PRE-C05-05` manifest checks and `< 1e-4` Metal-vs-CPU parity.

use tf_ml::MlError;
use tf_ml::cql::{
    CqlTrainSummary, RlTrajectoryManifest, RlTransition, train_cql_on_device,
    verify_cql_metal_cpu_parity,
};
use tf_ml::select_device;

/// Execute CQL Offline RL training on the active hardware accelerator (`Metal` on Apple Silicon,
/// `Cpu` on Linux CI) and return both the summary and verified CPU parity delta (`< 1e-4`).
pub fn run_cql_training_job(
    manifest: &RlTrajectoryManifest,
    transitions: &[RlTransition],
    steps: usize,
) -> Result<(CqlTrainSummary, f32), MlError> {
    let device = select_device();
    let summary = train_cql_on_device(manifest, transitions, steps, &device)?;
    let parity_diff = verify_cql_metal_cpu_parity(manifest, transitions, steps)?;
    if parity_diff >= 1e-4 {
        return Err(MlError::Validation(format!(
            "CQL Metal-vs-CPU parity diff {parity_diff:.3e} >= 1e-4"
        )));
    }
    Ok((summary, parity_diff))
}
