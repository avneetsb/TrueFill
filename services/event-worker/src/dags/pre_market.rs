//! `DAG_PRE_MARKET_READINESS` (`08:30 IST`) handler wired into `event-worker` (`tf-p1-f2-t6`).

use app_core::AppResult;
use app_jobs::dag::{DagScheduleDecision, build_pre_market_readiness_dag, evaluate_dag_schedule};
use app_jobs::{JobContext, JobHandler};
use async_trait::async_trait;
use chrono::Utc;
use tf_rules::calendar::MarketCalendar;

/// Executes or holiday-skips the daily `DAG_PRE_MARKET_READINESS` workflow.
#[derive(Default)]
pub struct PreMarketReadinessDagHandler {
    calendar: MarketCalendar,
}

#[async_trait]
impl JobHandler for PreMarketReadinessDagHandler {
    fn kind(&self) -> &str {
        "tf.dag.pre_market_readiness"
    }

    async fn execute(
        &self,
        ctx: JobContext,
        _payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let dag = build_pre_market_readiness_dag();
        let today = Utc::now().date_naive();
        let decision = evaluate_dag_schedule(&dag, &self.calendar, today)
            .map_err(|e| app_core::AppError::Validation(e.to_string()))?;

        match decision {
            DagScheduleDecision::SkippedHoliday(notice) => {
                ctx.report_progress(100, "full holiday: skipped pre-market DAG")
                    .await?;
                Ok(serde_json::json!({
                    "dag_name": dag.dag_name,
                    "state": "SKIPPED_HOLIDAY",
                    "event_code": notice.event_code,
                    "severity": notice.severity,
                    "trading_date": notice.trading_date.to_string(),
                }))
            }
            DagScheduleDecision::Execute {
                topological_order,
                trigger_ist_sec,
            } => {
                ctx.report_progress(100, "pre-market DAG plan validated and queued")
                    .await?;
                Ok(serde_json::json!({
                    "dag_name": dag.dag_name,
                    "state": "RUNNING",
                    "trigger_ist_sec": trigger_ist_sec,
                    "nodes": topological_order,
                }))
            }
        }
    }
}
