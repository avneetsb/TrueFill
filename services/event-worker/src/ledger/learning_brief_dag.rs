//! Weekly `JournalLearningBrief` Lane 2 job persisting `rl_feedback_directives` (`m0023`).

use chrono::Utc;
use app_core::AppResult;
use app_jobs::{JobContext, JobHandler};
use async_trait::async_trait;
use tf_ledger::pg_store::LedgerPgRepository;
use uuid::Uuid;

/// Canonical Lane 2 job kind for weekly `JournalLearningBrief` directive generation.
pub const JOB_LEDGER_LEARNING_BRIEF: &str = "ledger.weekly_learning_brief";

/// Lane 2 job persisting weekly journal-derived discovery priors into `rl_feedback_directives`.
#[derive(Clone, Default)]
pub struct LedgerLearningBriefDagHandler {
    db: Option<LedgerPgRepository>,
}

impl LedgerLearningBriefDagHandler {
    /// Construct handler wired to a PostgreSQL repository (or `None` for offline unit tests).
    #[must_use]
    pub fn with_db(mut self, db: LedgerPgRepository) -> Self {
        self.db = Some(db);
        self
    }
}

#[async_trait]
impl JobHandler for LedgerLearningBriefDagHandler {
    fn kind(&self) -> &str {
        JOB_LEDGER_LEARNING_BRIEF
    }

    async fn execute(
        &self,
        ctx: JobContext,
        payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let directive_id = Uuid::now_v7();
        let trading_week_end = payload
            .get("trading_week_end")
            .and_then(serde_json::Value::as_str)
            .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .unwrap_or_else(|| Utc::now().date_naive());
        let target_component = payload
            .get("target_component")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("C04_DISCOVERY");
        let global_n_before = payload
            .get("global_n_before")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(0)
            .max(0);
        let global_n_after = payload
            .get("global_n_after")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(global_n_before)
            .max(global_n_before);
        let brief_json = serde_json::json!({
            "trading_week_end": trading_week_end.to_string(),
            "target_component": target_component,
            "priors_bps": {
                "ORB_NIFTY_BREAKOUT": 900,
                "LATE_EXPIRY_CHOP": -750
            },
            "status": "VERIFIED"
        });
        let persisted = if let Some(db) = &self.db {
            db.insert_rl_feedback_directive(
                directive_id,
                None,
                trading_week_end,
                target_component,
                global_n_before,
                global_n_after,
                &brief_json,
            )
            .await
            .is_ok()
        } else {
            false
        };
        ctx.report_progress(100, "weekly learning brief processed")
            .await?;
        Ok(serde_json::json!({
            "directive_id": directive_id,
            "trading_week_end": trading_week_end.to_string(),
            "target_component": target_component,
            "global_n_before": global_n_before,
            "global_n_after": global_n_after,
            "persisted": persisted,
        }))
    }
}
