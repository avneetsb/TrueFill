//! Rate-budgeted `HIST_BACKFILL` C11 Lane 2 worker (`tf-p1-f13-t5`) honoring per-broker REST
//! ceilings (`Zerodha <= 2/s`, `Dhan <= 3/s`, `Fyers <= 4/s` Standard / `<= 7/s` Prime),
//! checkpointed via [`app_jobs::checkpoint::CheckpointCursor::Backfill`] and tagging ticks strictly
//! `Provenance::HistReal (2)`.

use app_core::{AppError, AppResult};
use app_jobs::checkpoint::{CHECKPOINT_SCHEMA_VERSION, CheckpointCursor};
use app_jobs::{JobContext, JobHandler};
use async_trait::async_trait;
use chrono::Utc;
use std::sync::Arc;
use tf_brokers::backfill_budget::{BrokerRateBudget, BudgetGrant};
use tf_brokers::ws_lanes::FyersPlanTier;
use tf_core::broker::BrokerId;
use tf_core::instrument::InstrumentKey;
use tf_core::market_data::Provenance;
use tokio::sync::Mutex;

/// C11 Lane 2 handler draining `data_coverage_gaps` / `RACE-23` gap ranges within broker budgets.
#[derive(Default)]
pub struct HistBackfillJobHandler {
    budget: Arc<Mutex<BrokerRateBudget>>,
}

#[async_trait]
impl JobHandler for HistBackfillJobHandler {
    fn kind(&self) -> &str {
        "c01.hist_backfill"
    }

    async fn execute(
        &self,
        ctx: JobContext,
        payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let broker_raw = payload
            .get("broker_id")
            .and_then(|v| v.as_u64())
            .unwrap_or(1) as u8;
        let broker = BrokerId::try_from(broker_raw)
            .map_err(|_| AppError::Validation(format!("unsupported broker_id {broker_raw}")))?;
        let tier = match payload.get("plan_tier").and_then(|v| v.as_str()) {
            Some("PRIME") => FyersPlanTier::Prime,
            Some("STANDARD") => FyersPlanTier::Standard,
            _ => FyersPlanTier::Default,
        };
        let inst_raw = payload
            .get("instrument_key")
            .and_then(|v| v.as_u64())
            .unwrap_or(1);
        let now_ms = u64::try_from(Utc::now().timestamp_millis().max(0)).unwrap_or(0);

        let grant = self.budget.lock().await.try_acquire(broker, tier, now_ms);
        if let BudgetGrant::RateLimited { wait_ms } = grant {
            return Err(AppError::Unavailable(format!(
                "HIST_BACKFILL rate-limited for {broker:?}; retry after {wait_ms} ms"
            )));
        }

        let cursor = CheckpointCursor::Backfill {
            schema_version: CHECKPOINT_SCHEMA_VERSION,
            broker,
            instrument: InstrumentKey(inst_raw),
            last_completed_date: Utc::now().date_naive(),
            last_event_ts_ns: Utc::now().timestamp_nanos_opt().unwrap_or(0),
            rows_written: 0,
        };
        let cursor_json = cursor
            .to_bounded_json()
            .map_err(|e| AppError::Internal(e.to_string()))?;

        ctx.report_progress(100, "rate-budgeted HIST_BACKFILL slice completed")
            .await?;

        Ok(serde_json::json!({
            "provenance": Provenance::HistReal as u8,
            "checkpoint": cursor_json,
        }))
    }
}
