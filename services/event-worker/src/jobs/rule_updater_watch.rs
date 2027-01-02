//! Lane 2 job orchestrating TrueFill's 4 circular watchers (`#15` NSE, `#16` BSE, `#17` MCX,
//! `#18` SEBI -> `18` total external updaters, `tf-p1-f14-t5`), staging SHA-256 diffs as
//! `STAGED_REVIEW` and emitting redacted `P1` operator alerts.

use app_core::{AppError, AppResult};
use app_jobs::{JobContext, JobHandler};
use app_pools::DbPool;
use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{ConnectionTrait, DbBackend, Statement, Value};
use tf_lakehouse::updaters::circular_watchers::{
    CircularWatcherId, evaluate_circular_watcher_payload,
};
use uuid::Uuid;

/// Lane 2 job handler running autonomous regulatory circular watchers (`rule_updater_watch`).
#[derive(Default)]
pub struct RuleUpdaterWatchJobHandler {
    db: Option<DbPool>,
}

impl RuleUpdaterWatchJobHandler {
    /// Attach a PostgreSQL [`DbPool`] to persist runs into `autonomous_rule_updater_runs`.
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(db);
        self
    }
}

#[async_trait]
impl JobHandler for RuleUpdaterWatchJobHandler {
    fn kind(&self) -> &str {
        "rule_updater_watch"
    }

    async fn execute(
        &self,
        ctx: JobContext,
        payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let started_at = Utc::now();
        let feed = payload
            .get("feed_source")
            .and_then(|v| v.as_str())
            .unwrap_or("NSE");
        let (watcher, watcher_source) = match feed {
            "NSE" => (CircularWatcherId::NseCircular, "NSE_CIRCULAR_RSS"),
            "BSE" => (CircularWatcherId::BseCircular, "BSE_NOTICE_BOARD"),
            "MCX" => (CircularWatcherId::McxCircular, "MCX_CIRCULAR_FEED"),
            "SEBI" => (CircularWatcherId::SebiCircular, "SEBI_MARGIN_WATCHER"),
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

        if let Some(db) = self.db.as_ref() {
            let finished_at = Utc::now();
            let _ = db
                .conn()
                .execute_raw(Statement::from_sql_and_values(
                    DbBackend::Postgres,
                    "INSERT INTO autonomous_rule_updater_runs \
                     (run_id, watcher_source, trigger_kind, http_status, items_fetched, \
                      new_drafts_created, run_status, started_at, finished_at) \
                     VALUES ($1, $2, 'HOURLY_POLL', 200, 1, $3, 'OK', $4, $5)",
                    [
                        Value::from(Uuid::now_v7()),
                        Value::from(watcher_source.to_string()),
                        Value::from(res.staged_events.len() as i32),
                        Value::from(started_at),
                        Value::from(finished_at),
                    ],
                ))
                .await;
        }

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
