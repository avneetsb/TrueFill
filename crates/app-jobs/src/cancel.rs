//! Transactional `SELECT ... FOR UPDATE` job cancellation with atomic `app-audit` logging
//! (Scaffold Seam `S7`).

use crate::worker::{InMemoryWorkflowJobStore, SeaOrmWorkflowJobStore, WorkflowJobState};
use app_audit::{AuditStore, NewAuditEntry, SeaOrmAuditStore};
use app_core::{AppError, AppResult};
use async_trait::async_trait;
use chrono::Utc;
use sea_orm::{ConnectionTrait, FromQueryResult, Statement, TransactionTrait};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Outcome of a transactional job cancellation request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CancelOutcome {
    /// Target job UUID.
    pub job_id: Uuid,
    /// State prior to cancellation.
    pub previous_state: WorkflowJobState,
    /// Resulting state (`Cancelled` if queued/paused/retrying; `Running` if cooperatively flagged).
    pub new_state: WorkflowJobState,
    /// `true` when the job transitioned directly to `CANCELLED`; `false` when `cancel_requested`
    /// was set on an in-flight `RUNNING` job or the job was already terminal.
    pub immediate_cancelled: bool,
    /// Immutable `app-audit` entry UUID recorded inside the cancellation flow.
    pub audit_entry_id: Uuid,
}

/// Port for transactional job cancellation with `SELECT ... FOR UPDATE` locking.
#[async_trait]
pub trait WorkflowCancelStore: Send + Sync {
    /// Lock the target job row `FOR UPDATE`, update its state or `cancel_requested` flag, and
    /// append an immutable `app-audit` entry atomically.
    async fn cancel_job_transactional(
        &self,
        job_id: Uuid,
        actor: &str,
        reason: &str,
        audit: &dyn AuditStore,
    ) -> AppResult<CancelOutcome>;
}

#[derive(Debug, FromQueryResult)]
struct LockedCancelRow {
    state: String,
    lease_token: i64,
}

#[async_trait]
impl WorkflowCancelStore for SeaOrmWorkflowJobStore {
    async fn cancel_job_transactional(
        &self,
        job_id: Uuid,
        actor: &str,
        reason: &str,
        _audit: &dyn AuditStore,
    ) -> AppResult<CancelOutcome> {
        let backend = self.db.conn().get_database_backend();
        let tx =
            self.db.conn().begin().await.map_err(|e| {
                AppError::Database(format!("begin job engine cancel tx failed: {e}"))
            })?;

        let lock_stmt = Statement::from_sql_and_values(
            backend,
            "SELECT state, lease_token FROM jobs WHERE job_id = $1::UUID FOR UPDATE",
            [job_id.into()],
        );
        let row = LockedCancelRow::find_by_statement(lock_stmt)
            .one(&tx)
            .await
            .map_err(|e| AppError::Database(format!("lock job for cancel failed: {e}")))?
            .ok_or_else(|| AppError::NotFound(format!("job {job_id} not found")))?;

        let previous_state = WorkflowJobState::parse(&row.state);
        let (new_state, immediate_cancelled) = match previous_state {
            WorkflowJobState::Queued
            | WorkflowJobState::WaitingDeps
            | WorkflowJobState::Paused
            | WorkflowJobState::Retrying => {
                let upd = Statement::from_sql_and_values(
                    backend,
                    "UPDATE jobs SET state = 'CANCELLED', cancel_requested = TRUE, updated_at = NOW() WHERE job_id = $1::UUID",
                    [job_id.into()],
                );
                tx.execute_raw(upd)
                    .await
                    .map_err(|e| AppError::Database(format!("immediate cancel job failed: {e}")))?;
                (WorkflowJobState::Cancelled, true)
            }
            WorkflowJobState::Running => {
                let upd = Statement::from_sql_and_values(
                    backend,
                    "UPDATE jobs SET cancel_requested = TRUE, updated_at = NOW() WHERE job_id = $1::UUID",
                    [job_id.into()],
                );
                tx.execute_raw(upd).await.map_err(|e| {
                    AppError::Database(format!("flag cancel_requested failed: {e}"))
                })?;
                (WorkflowJobState::Running, false)
            }
            terminal => (terminal, false),
        };

        let audit_entry = SeaOrmAuditStore::append_audit_with_conn(
            &tx,
            NewAuditEntry {
                actor: actor.to_string(),
                action: "workflow.job.cancel".to_string(),
                entity_type: "workflow_job".to_string(),
                entity_id: job_id.to_string(),
                payload: serde_json::json!({
                    "previous_state": previous_state.as_str(),
                    "new_state": new_state.as_str(),
                    "lease_token": row.lease_token,
                    "immediate_cancelled": immediate_cancelled,
                    "reason": reason,
                }),
            },
        )
        .await?;

        tx.commit()
            .await
            .map_err(|e| AppError::Database(format!("commit job engine cancel tx failed: {e}")))?;

        Ok(CancelOutcome {
            job_id,
            previous_state,
            new_state,
            immediate_cancelled,
            audit_entry_id: audit_entry.id,
        })
    }
}

#[async_trait]
impl WorkflowCancelStore for InMemoryWorkflowJobStore {
    async fn cancel_job_transactional(
        &self,
        job_id: Uuid,
        actor: &str,
        reason: &str,
        audit: &dyn AuditStore,
    ) -> AppResult<CancelOutcome> {
        let mut map = self.jobs.write().await;
        let Some(job) = map.get_mut(&job_id) else {
            return Err(AppError::NotFound(format!("job {job_id} not found")));
        };
        let previous_state = job.state;
        let lease_token = job.lease_token;
        let now = Utc::now();

        let (new_state, immediate_cancelled) = match previous_state {
            WorkflowJobState::Queued
            | WorkflowJobState::WaitingDeps
            | WorkflowJobState::Paused
            | WorkflowJobState::Retrying => {
                job.state = WorkflowJobState::Cancelled;
                job.cancel_requested = true;
                job.updated_at = now;
                (WorkflowJobState::Cancelled, true)
            }
            WorkflowJobState::Running => {
                job.cancel_requested = true;
                job.updated_at = now;
                (WorkflowJobState::Running, false)
            }
            terminal => (terminal, false),
        };
        drop(map);

        let audit_entry = audit
            .append_audit(NewAuditEntry {
                actor: actor.to_string(),
                action: "workflow.job.cancel".to_string(),
                entity_type: "workflow_job".to_string(),
                entity_id: job_id.to_string(),
                payload: serde_json::json!({
                    "previous_state": previous_state.as_str(),
                    "new_state": new_state.as_str(),
                    "lease_token": lease_token,
                    "immediate_cancelled": immediate_cancelled,
                    "reason": reason,
                }),
            })
            .await?;

        Ok(CancelOutcome {
            job_id,
            previous_state,
            new_state,
            immediate_cancelled,
            audit_entry_id: audit_entry.id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lease::FencedLeaseStore;
    use crate::worker::{
        CatchUpPolicy, NewWorkflowJobSpec, PriorityLane, WorkflowClaimRequest, WorkflowJobStore,
    };
    use app_audit::InMemoryAuditStore;
    use chrono::Duration as ChronoDuration;

    fn make_spec(key: &str) -> NewWorkflowJobSpec {
        NewWorkflowJobSpec {
            job_kind: "lakehouse.backfill".to_string(),
            lane: PriorityLane::MarketLifecycle,
            initial_state: WorkflowJobState::Queued,
            dag_run_id: None,
            node_key: None,
            idempotency_key: key.to_string(),
            payload_json: serde_json::json!({}),
            market_trigger_spec: None,
            catch_up_policy: CatchUpPolicy::CoalesceLatest,
            max_attempts: 5,
            requires_nvme_headroom: false,
            run_after: Utc::now() - ChronoDuration::seconds(5),
        }
    }

    #[tokio::test]
    async fn queued_cancels_immediately_and_running_flags_cooperatively_with_audit() {
        let store = InMemoryWorkflowJobStore::default();
        let audit = InMemoryAuditStore::default();

        // 1. Queued job transitions directly to CANCELLED and cannot be claimed afterwards.
        let queued = store
            .enqueue_workflow(make_spec("cancel-queued"))
            .await
            .expect("enqueue queued");
        let out_q = store
            .cancel_job_transactional(queued.job_id, "owner", "operator abort", &audit)
            .await
            .expect("cancel queued");
        assert_eq!(out_q.previous_state, WorkflowJobState::Queued);
        assert_eq!(out_q.new_state, WorkflowJobState::Cancelled);
        assert!(out_q.immediate_cancelled);

        // 2. Running job sets cancel_requested = true; finalization respects cancellation.
        let running = store
            .enqueue_workflow(make_spec("cancel-running"))
            .await
            .expect("enqueue running");
        let req = WorkflowClaimRequest {
            lanes: vec![PriorityLane::MarketLifecycle],
            worker_id: "w-1".to_string(),
            lease_secs: 90,
            nvme_low_space_guard_active: false,
        };
        let claimed = store
            .claim_next_workflow(&req, &["lakehouse.backfill".to_string()], Utc::now())
            .await
            .expect("claim")
            .expect("claimed");
        assert_eq!(claimed.job_id, running.job_id);

        let out_r = store
            .cancel_job_transactional(running.job_id, "owner", "stop mid-run", &audit)
            .await
            .expect("cancel running");
        assert_eq!(out_r.previous_state, WorkflowJobState::Running);
        assert_eq!(out_r.new_state, WorkflowJobState::Running);
        assert!(!out_r.immediate_cancelled);

        let flags = store
            .touch_lease(running.job_id, claimed.lease_token, 90)
            .await
            .expect("touch");
        assert!(flags.cancel_requested);

        let final_state = store
            .complete_job(running.job_id, claimed.lease_token)
            .await
            .expect("complete");
        assert_eq!(final_state, WorkflowJobState::Cancelled);

        // Both cancellations wrote immutable audit records.
        let logs = audit
            .list_audit(10, Some("workflow_job"))
            .await
            .expect("audit");
        assert_eq!(logs.len(), 2);
    }
}
