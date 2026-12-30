//! C11 Lane 2 job orchestrating TrueFill's 4 circular watchers (`#15` NSE, `#16` BSE, `#17` MCX,
//! `#18` SEBI -> `18` total external updaters, `tf-p1-f14-t5`), staging SHA-256 diffs as
//! `STAGED_REVIEW` and emitting redacted C12 `P1` operator alerts.

use app_core::{AppError, AppResult};
use app_jobs::{JobContext, JobHandler};
use async_trait::async_trait;
use tf_lakehouse::updaters::circular_watchers::{
    CircularWatcherId, evaluate_circular_watcher_payload,
};

/// C11 Lane 2 job handler running autonomous regulatory circular watchers (`c10.rule_updater_watch`).
#[derive(Default)]
pub struct RuleUpdaterWatchJobHandler;

#[async_trait]
impl JobHandler for RuleUpdaterWatchJobHandler {
    fn kind(&self) -> &str {
        "c10.rule_updater_watch"
    }

    async fn execute(
        &self,
        ctx: JobContext,
        payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let feed = payload
            .get("feed_source")
            .and_then(|v| v.as_str())
            .unwrap_or("NSE");
        let watcher = match feed {
            "NSE" => CircularWatcherId::NseCircular,
            "BSE" => CircularWatcherId::BseCircular,
            "MCX" => CircularWatcherId::McxCircular,
            "SEBI" => CircularWatcherId::SebiCircular,
            other => {
                return Err(AppError::Validation(format!(
                    "unsupported circular watcher feed_source '{other}'"
                )));
            }
        };
        let circular_ref = payload
            .get("circular_ref")
            .and_then(|v| v.as_str())
            .unwrap_or("circular_check");
        let raw_body = payload
            .get("payload_text")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let res =
            evaluate_circular_watcher_payload(watcher, circular_ref, raw_body.as_bytes(), None);

        ctx.report_progress(100, "circular watcher SHA-256 evaluation completed")
            .await?;

        Ok(serde_json::json!({
            "updater_id": watcher.updater_id(),
            "feed_source": watcher.feed_source(),
            "outcome": res.outcome,
            "staged_diff_count": res.staged_events.len(),
            "alert_emitted": res.p1_alert.is_some(),
            "live_ledger_mutated": res.live_ledger_mutated,
        }))
    }
}
