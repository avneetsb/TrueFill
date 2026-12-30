//! Weekend C11 Lane 2 DAG closing Loop 1 (Sim-to-Paper-to-Live fill auto-calibration,
//! `tf-p3-f9-t4`) targeting `oms_sim_calibration` with `<= 15%/wk` step clamp and C12 `P2` digest.

use app_core::{AppError, AppResult};
use app_jobs::{JobContext, JobHandler};
use async_trait::async_trait;
use tf_oms::sim_autocal::{MatchedFillObservation, run_loop1_autocalibration};
use tf_oms::simulator::book_walk::BookWalkParams;

/// Canonical C11 job kind for Loop 1 weekly Sim-to-Paper-to-Live calibration.
pub const JOB_LOOP1_SIM_AUTOCAL: &str = "c02.loop1_sim_autocal";

/// Weekend C11 Lane 2 handler executing Loop 1 calibration and emitting C12 `P2` drift summary.
#[derive(Default)]
pub struct Loop1SimCalibratorDagHandler;

#[async_trait]
impl JobHandler for Loop1SimCalibratorDagHandler {
    fn kind(&self) -> &str {
        JOB_LOOP1_SIM_AUTOCAL
    }

    async fn execute(
        &self,
        ctx: JobContext,
        payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let current: BookWalkParams = payload
            .get("current_params")
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        let observations: Vec<MatchedFillObservation> = payload
            .get("observations")
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();

        let report = run_loop1_autocalibration(current, &observations);
        ctx.report_progress(100, &report.c12_p2_digest).await?;
        serde_json::to_value(&report)
            .map_err(|e| AppError::Internal(format!("serialize loop1 report failed: {e}")))
    }
}
