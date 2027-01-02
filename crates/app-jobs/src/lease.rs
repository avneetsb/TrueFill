//! Fenced `lease_token` checkpoint commits, finalization, and periodic `touch_lease`
//! heartbeat renewal (`90 s` TTL, `30 s` pulse) preventing zombie-worker state overwrites.

use crate::checkpoint::{CheckpointCursor, CheckpointError};
use crate::worker::{InMemoryWorkflowJobStore, SeaOrmWorkflowJobStore, WorkflowJobState};
use async_trait::async_trait;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use sea_orm::{FromQueryResult, Statement};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use tokio::sync::watch;
use uuid::Uuid;

/// Default lease TTL in seconds (`workflow.lease.ttl_secs = 90`).
pub const DEFAULT_LEASE_TTL_SECS: i32 = 90;

/// Default heartbeat renewal cadence (`workflow.lease.heartbeat_interval_secs = 30`, `<= 1/3` TTL).
pub const DEFAULT_HEARTBEAT_INTERVAL_SECS: u64 = 30;

/// Lease renewal timing configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeaseConfig {
    /// Lease TTL in seconds.
    pub ttl_secs: i32,
    /// Heartbeat pulse cadence.
    pub heartbeat_interval: Duration,
}

impl Default for LeaseConfig {
    fn default() -> Self {
        Self {
            ttl_secs: DEFAULT_LEASE_TTL_SECS,
            heartbeat_interval: Duration::from_secs(DEFAULT_HEARTBEAT_INTERVAL_SECS),
        }
    }
}

/// Cooperative control flags returned on every fenced checkpoint commit or heartbeat pulse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeaseFlags {
    /// `true` when Lane 3 preemption or operator pause has been requested.
    pub pause_requested: bool,
    /// `true` when operator cancellation has been requested.
    pub cancel_requested: bool,
}

/// Typed errors emitted by fenced lease operations.
#[derive(Debug, Error)]
pub enum LeaseError {
    /// Zero rows matched `WHERE job_id = $1 AND state = 'RUNNING' AND lease_token = $expected`.
    /// Caller MUST abort immediately without writing downstream side effects.
    #[error("stale lease fence token {expected_token} for job {job_id}")]
    StaleFenceToken {
        /// Target job UUID.
        job_id: Uuid,
        /// Stale token held by the zombie worker.
        expected_token: i64,
    },
    /// Checkpoint payload failed schema or size validation.
    #[error("invalid checkpoint cursor: {0}")]
    Checkpoint(#[from] CheckpointError),
    /// Backing store error.
    #[error("lease store error: {0}")]
    Store(String),
}

/// Fenced `lease_token` persistence port (`Seam S7`).
#[async_trait]
pub trait FencedLeaseStore: Send + Sync {
    /// Atomically persist `checkpoint` and renew lease strictly when `lease_token` matches.
    async fn commit_checkpoint(
        &self,
        job_id: Uuid,
        lease_token: i64,
        checkpoint: &CheckpointCursor,
        progress_bps: u16,
        ttl_secs: i32,
    ) -> Result<LeaseFlags, LeaseError>;

    /// Renew `lease_expires_at = NOW() + ttl_secs` strictly when `lease_token` matches.
    async fn touch_lease(
        &self,
        job_id: Uuid,
        lease_token: i64,
        ttl_secs: i32,
    ) -> Result<LeaseFlags, LeaseError>;

    /// Finalize a running job as `SUCCEEDED` (or `CANCELLED` if cancelled mid-flight)
    /// strictly when `lease_token` matches.
    async fn complete_job(
        &self,
        job_id: Uuid,
        lease_token: i64,
    ) -> Result<WorkflowJobState, LeaseError>;

    /// Finalize a failed attempt as `RETRYING` (when `retry_at` is `Some`) or `DEAD_LETTER`
    /// strictly when `lease_token` matches.
    async fn fail_job(
        &self,
        job_id: Uuid,
        lease_token: i64,
        error: &str,
        retry_at: Option<DateTime<Utc>>,
    ) -> Result<WorkflowJobState, LeaseError>;
}

#[derive(Debug, FromQueryResult)]
struct FencedFlagsRow {
    pause_requested: bool,
    cancel_requested: bool,
}

#[derive(Debug, FromQueryResult)]
struct FencedStateRow {
    state: String,
}

/// Canonical fenced checkpoint commit SQL.
pub const FENCED_CHECKPOINT_SQL: &str = r#"
UPDATE jobs
SET checkpoint_json  = $2::JSONB,
    progress_pct     = ($3::INT)::NUMERIC(5,2) / 100.0,
    heartbeat_at     = NOW(),
    lease_expires_at = NOW() + make_interval(secs => $4::INT),
    updated_at       = NOW()
WHERE job_id = $1::UUID
  AND state = 'RUNNING'
  AND lease_token = $5::BIGINT
RETURNING pause_requested, cancel_requested
"#;

/// Canonical fenced lease renewal SQL (`touch_lease`).
pub const FENCED_TOUCH_LEASE_SQL: &str = r#"
UPDATE jobs
SET heartbeat_at     = NOW(),
    lease_expires_at = NOW() + make_interval(secs => $2::INT),
    updated_at       = NOW()
WHERE job_id = $1::UUID
  AND state = 'RUNNING'
  AND lease_token = $3::BIGINT
RETURNING pause_requested, cancel_requested
"#;

#[async_trait]
impl FencedLeaseStore for SeaOrmWorkflowJobStore {
    async fn commit_checkpoint(
        &self,
        job_id: Uuid,
        lease_token: i64,
        checkpoint: &CheckpointCursor,
        progress_bps: u16,
        ttl_secs: i32,
    ) -> Result<LeaseFlags, LeaseError> {
        let json = checkpoint.to_bounded_json()?;
        let clamped_bps = i32::from(progress_bps.min(10_000));
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            FENCED_CHECKPOINT_SQL,
            [
                job_id.into(),
                json.into(),
                clamped_bps.into(),
                ttl_secs.max(1).into(),
                lease_token.into(),
            ],
        );
        let row = FencedFlagsRow::find_by_statement(stmt)
            .one(self.db.conn())
            .await
            .map_err(|e| LeaseError::Store(format!("commit_checkpoint failed: {e}")))?;
        let Some(flags) = row else {
            return Err(LeaseError::StaleFenceToken {
                job_id,
                expected_token: lease_token,
            });
        };
        Ok(LeaseFlags {
            pause_requested: flags.pause_requested,
            cancel_requested: flags.cancel_requested,
        })
    }

    async fn touch_lease(
        &self,
        job_id: Uuid,
        lease_token: i64,
        ttl_secs: i32,
    ) -> Result<LeaseFlags, LeaseError> {
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            FENCED_TOUCH_LEASE_SQL,
            [job_id.into(), ttl_secs.max(1).into(), lease_token.into()],
        );
        let row = FencedFlagsRow::find_by_statement(stmt)
            .one(self.db.conn())
            .await
            .map_err(|e| LeaseError::Store(format!("touch_lease failed: {e}")))?;
        let Some(flags) = row else {
            return Err(LeaseError::StaleFenceToken {
                job_id,
                expected_token: lease_token,
            });
        };
        Ok(LeaseFlags {
            pause_requested: flags.pause_requested,
            cancel_requested: flags.cancel_requested,
        })
    }

    async fn complete_job(
        &self,
        job_id: Uuid,
        lease_token: i64,
    ) -> Result<WorkflowJobState, LeaseError> {
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            UPDATE jobs
            SET state            = CASE WHEN cancel_requested THEN 'CANCELLED' ELSE 'SUCCEEDED' END,
                progress_pct     = 100.00,
                consecutive_crashes = 0,
                lease_expires_at = NULL,
                updated_at       = NOW()
            WHERE job_id = $1::UUID
              AND state = 'RUNNING'
              AND lease_token = $2::BIGINT
            RETURNING state
            "#,
            [job_id.into(), lease_token.into()],
        );
        let row = FencedStateRow::find_by_statement(stmt)
            .one(self.db.conn())
            .await
            .map_err(|e| LeaseError::Store(format!("complete_job failed: {e}")))?;
        let Some(res) = row else {
            return Err(LeaseError::StaleFenceToken {
                job_id,
                expected_token: lease_token,
            });
        };
        Ok(WorkflowJobState::parse(&res.state))
    }

    async fn fail_job(
        &self,
        job_id: Uuid,
        lease_token: i64,
        error: &str,
        retry_at: Option<DateTime<Utc>>,
    ) -> Result<WorkflowJobState, LeaseError> {
        let backend = self.db.conn().get_database_backend();
        let next_state = if retry_at.is_some() {
            WorkflowJobState::Retrying.as_str()
        } else {
            WorkflowJobState::DeadLetter.as_str()
        };
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            UPDATE jobs
            SET state            = CASE WHEN cancel_requested THEN 'CANCELLED' ELSE $3::TEXT END,
                last_error       = $4::TEXT,
                run_after        = COALESCE($5::TIMESTAMPTZ, run_after),
                lease_expires_at = NULL,
                updated_at       = NOW()
            WHERE job_id = $1::UUID
              AND state = 'RUNNING'
              AND lease_token = $2::BIGINT
            RETURNING state
            "#,
            [
                job_id.into(),
                lease_token.into(),
                next_state.into(),
                error.to_string().into(),
                retry_at.into(),
            ],
        );
        let row = FencedStateRow::find_by_statement(stmt)
            .one(self.db.conn())
            .await
            .map_err(|e| LeaseError::Store(format!("fail_job failed: {e}")))?;
        let Some(res) = row else {
            return Err(LeaseError::StaleFenceToken {
                job_id,
                expected_token: lease_token,
            });
        };
        Ok(WorkflowJobState::parse(&res.state))
    }
}

#[async_trait]
impl FencedLeaseStore for InMemoryWorkflowJobStore {
    async fn commit_checkpoint(
        &self,
        job_id: Uuid,
        lease_token: i64,
        checkpoint: &CheckpointCursor,
        progress_bps: u16,
        ttl_secs: i32,
    ) -> Result<LeaseFlags, LeaseError> {
        let json = checkpoint.to_bounded_json()?;
        let mut map = self.jobs.write().await;
        let Some(job) = map.get_mut(&job_id) else {
            return Err(LeaseError::StaleFenceToken {
                job_id,
                expected_token: lease_token,
            });
        };
        if job.state != WorkflowJobState::Running || job.lease_token != lease_token {
            return Err(LeaseError::StaleFenceToken {
                job_id,
                expected_token: lease_token,
            });
        }
        let now = Utc::now();
        job.checkpoint_json = Some(json);
        job.progress_bps = progress_bps.min(10_000);
        job.heartbeat_at = Some(now);
        job.lease_expires_at = Some(now + ChronoDuration::seconds(i64::from(ttl_secs.max(1))));
        job.updated_at = now;
        Ok(LeaseFlags {
            pause_requested: job.pause_requested,
            cancel_requested: job.cancel_requested,
        })
    }

    async fn touch_lease(
        &self,
        job_id: Uuid,
        lease_token: i64,
        ttl_secs: i32,
    ) -> Result<LeaseFlags, LeaseError> {
        let mut map = self.jobs.write().await;
        let Some(job) = map.get_mut(&job_id) else {
            return Err(LeaseError::StaleFenceToken {
                job_id,
                expected_token: lease_token,
            });
        };
        if job.state != WorkflowJobState::Running || job.lease_token != lease_token {
            return Err(LeaseError::StaleFenceToken {
                job_id,
                expected_token: lease_token,
            });
        }
        let now = Utc::now();
        job.heartbeat_at = Some(now);
        job.lease_expires_at = Some(now + ChronoDuration::seconds(i64::from(ttl_secs.max(1))));
        job.updated_at = now;
        Ok(LeaseFlags {
            pause_requested: job.pause_requested,
            cancel_requested: job.cancel_requested,
        })
    }

    async fn complete_job(
        &self,
        job_id: Uuid,
        lease_token: i64,
    ) -> Result<WorkflowJobState, LeaseError> {
        let mut map = self.jobs.write().await;
        let Some(job) = map.get_mut(&job_id) else {
            return Err(LeaseError::StaleFenceToken {
                job_id,
                expected_token: lease_token,
            });
        };
        if job.state != WorkflowJobState::Running || job.lease_token != lease_token {
            return Err(LeaseError::StaleFenceToken {
                job_id,
                expected_token: lease_token,
            });
        }
        job.state = if job.cancel_requested {
            WorkflowJobState::Cancelled
        } else {
            WorkflowJobState::Succeeded
        };
        job.progress_bps = 10_000;
        job.consecutive_crashes = 0;
        job.lease_expires_at = None;
        job.updated_at = Utc::now();
        Ok(job.state)
    }

    async fn fail_job(
        &self,
        job_id: Uuid,
        lease_token: i64,
        error: &str,
        retry_at: Option<DateTime<Utc>>,
    ) -> Result<WorkflowJobState, LeaseError> {
        let mut map = self.jobs.write().await;
        let Some(job) = map.get_mut(&job_id) else {
            return Err(LeaseError::StaleFenceToken {
                job_id,
                expected_token: lease_token,
            });
        };
        if job.state != WorkflowJobState::Running || job.lease_token != lease_token {
            return Err(LeaseError::StaleFenceToken {
                job_id,
                expected_token: lease_token,
            });
        }
        job.state = if job.cancel_requested {
            WorkflowJobState::Cancelled
        } else if let Some(next_at) = retry_at {
            job.run_after = next_at;
            WorkflowJobState::Retrying
        } else {
            WorkflowJobState::DeadLetter
        };
        job.last_error = Some(error.to_string());
        job.lease_expires_at = None;
        job.updated_at = Utc::now();
        Ok(job.state)
    }
}

/// Reason why the scoped heartbeat loop triggered cooperative worker abort.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeartbeatAbortReason {
    /// Fence token was invalidated by a newer lease holder.
    StaleFenceToken,
    /// Operator or preemption supervisor requested cooperative pause.
    PauseRequested,
    /// Operator requested cancellation.
    CancelRequested,
}

/// Scoped handle returned by [`spawn_fenced_heartbeat`].
pub struct FencedHeartbeatHandle {
    /// Watch receiver transitioning to `Some(reason)` when the worker MUST abort cooperatively.
    pub abort_rx: watch::Receiver<Option<HeartbeatAbortReason>>,
    stop_tx: watch::Sender<bool>,
    task: tokio::task::JoinHandle<()>,
}

impl FencedHeartbeatHandle {
    /// Stop and join the background heartbeat loop cleanly.
    pub async fn stop(self) {
        let _ = self.stop_tx.send(true);
        let _ = self.task.await;
    }
}

/// Spawn a scoped background task pulsing `touch_lease` every `config.heartbeat_interval`
/// (`30 s` default for `90 s` TTL) and signaling cooperative abort on `StaleFenceToken`,
/// `pause_requested`, or `cancel_requested`.
pub fn spawn_fenced_heartbeat<S: FencedLeaseStore + 'static>(
    store: Arc<S>,
    job_id: Uuid,
    lease_token: i64,
    config: LeaseConfig,
) -> FencedHeartbeatHandle {
    let (abort_tx, abort_rx) = watch::channel(None);
    let (stop_tx, mut stop_rx) = watch::channel(false);
    let pulse = config.heartbeat_interval.max(Duration::from_millis(5));
    let ttl_secs = config.ttl_secs.max(1);

    let task = tokio::spawn(async move {
        let mut ticker = tokio::time::interval(pulse);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        // Consume immediate zero-delay tick so first pulse fires after one interval.
        ticker.tick().await;
        loop {
            tokio::select! {
                _ = stop_rx.changed() => {
                    if *stop_rx.borrow() {
                        break;
                    }
                }
                _ = ticker.tick() => {
                    match store.touch_lease(job_id, lease_token, ttl_secs).await {
                        Ok(flags) => {
                            if flags.cancel_requested {
                                let _ = abort_tx.send(Some(HeartbeatAbortReason::CancelRequested));
                                break;
                            }
                            if flags.pause_requested {
                                let _ = abort_tx.send(Some(HeartbeatAbortReason::PauseRequested));
                                break;
                            }
                        }
                        Err(LeaseError::StaleFenceToken { .. }) => {
                            let _ = abort_tx.send(Some(HeartbeatAbortReason::StaleFenceToken));
                            break;
                        }
                        Err(err) => {
                            tracing::warn!(
                                job_id = %job_id,
                                lease_token,
                                error = %err,
                                "transient error during fenced lease heartbeat"
                            );
                        }
                    }
                }
            }
        }
    });

    FencedHeartbeatHandle {
        abort_rx,
        stop_tx,
        task,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checkpoint::CHECKPOINT_SCHEMA_VERSION;
    use crate::reaper::WorkflowReaperStore;
    use crate::worker::{
        CatchUpPolicy, NewWorkflowJobSpec, PriorityLane, WorkflowClaimRequest, WorkflowJobStore,
    };

    #[tokio::test]
    async fn stale_fence_token_aborts() {
        let store = Arc::new(InMemoryWorkflowJobStore::default());
        let now = Utc::now();
        let job = store
            .enqueue_workflow(NewWorkflowJobSpec {
                job_kind: "discovery".to_string(),
                lane: PriorityLane::HeavyResearch,
                initial_state: WorkflowJobState::Queued,
                dag_run_id: None,
                node_key: None,
                idempotency_key: "fenced-lease-test".to_string(),
                payload_json: serde_json::json!({}),
                market_trigger_spec: None,
                catch_up_policy: CatchUpPolicy::CoalesceLatest,
                max_attempts: 5,
                requires_nvme_headroom: false,
                run_after: now - ChronoDuration::seconds(1),
            })
            .await
            .expect("enqueue");

        let kinds = vec!["discovery".to_string()];
        let req_a = WorkflowClaimRequest {
            lanes: vec![PriorityLane::HeavyResearch],
            worker_id: "worker-a".to_string(),
            lease_secs: 90,
            nvme_low_space_guard_active: false,
        };
        let claimed_a = store
            .claim_next_workflow(&req_a, &kinds, now)
            .await
            .expect("claim a")
            .expect("job a");
        assert_eq!(claimed_a.lease_token, 1);

        // Start fast-pulsing heartbeat for Worker A.
        let mut hb_a = spawn_fenced_heartbeat(
            Arc::clone(&store),
            job.job_id,
            claimed_a.lease_token,
            LeaseConfig {
                ttl_secs: 90,
                heartbeat_interval: Duration::from_millis(10),
            },
        );

        // Worker A commits checkpoint 1 cleanly.
        let cp1 = CheckpointCursor::StrategyDiscovery {
            schema_version: CHECKPOINT_SCHEMA_VERSION,
            campaign_id: Uuid::now_v7(),
            generation: 1,
            candidate_cursor: 10,
            total_candidates: 100,
            passed_gauntlet: 1,
            global_trial_n_snapshot: 10,
        };
        store
            .commit_checkpoint(job.job_id, claimed_a.lease_token, &cp1, 1000, 90)
            .await
            .expect("cp1 succeeds");

        // Simulate Worker A stall -> lease expires -> reaper requeues -> Worker B re-claims (token = 2).
        store
            .set_lease_expires_at(job.job_id, now - ChronoDuration::seconds(120))
            .await;
        let reaped = store.reap_stale_leases(now).await.expect("reap");
        assert_eq!(reaped.requeued, 1);

        let req_b = WorkflowClaimRequest {
            lanes: vec![PriorityLane::HeavyResearch],
            worker_id: "worker-b".to_string(),
            lease_secs: 90,
            nvme_low_space_guard_active: false,
        };
        let claimed_b = store
            .claim_next_workflow(&req_b, &kinds, now + ChronoDuration::seconds(600))
            .await
            .expect("claim b")
            .expect("job b");
        assert_eq!(claimed_b.lease_token, 2);

        let cp2 = CheckpointCursor::StrategyDiscovery {
            schema_version: CHECKPOINT_SCHEMA_VERSION,
            campaign_id: Uuid::now_v7(),
            generation: 1,
            candidate_cursor: 25,
            total_candidates: 100,
            passed_gauntlet: 2,
            global_trial_n_snapshot: 25,
        };
        store
            .commit_checkpoint(job.job_id, claimed_b.lease_token, &cp2, 2500, 90)
            .await
            .expect("worker b checkpoint succeeds");

        // Zombie Worker A tries to commit stale checkpoint with token 1 -> StaleFenceToken!
        let stale_cp = CheckpointCursor::StrategyDiscovery {
            schema_version: CHECKPOINT_SCHEMA_VERSION,
            campaign_id: Uuid::now_v7(),
            generation: 1,
            candidate_cursor: 11,
            total_candidates: 100,
            passed_gauntlet: 1,
            global_trial_n_snapshot: 11,
        };
        assert!(matches!(
            store
                .commit_checkpoint(job.job_id, claimed_a.lease_token, &stale_cp, 1100, 90)
                .await,
            Err(LeaseError::StaleFenceToken {
                expected_token: 1,
                ..
            })
        ));
        assert!(matches!(
            store.complete_job(job.job_id, claimed_a.lease_token).await,
            Err(LeaseError::StaleFenceToken {
                expected_token: 1,
                ..
            })
        ));

        // Heartbeat loop for Worker A detects StaleFenceToken and fires cooperative abort.
        let abort_reason = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if let Some(reason) = *hb_a.abort_rx.borrow() {
                    return reason;
                }
                if hb_a.abort_rx.changed().await.is_err() {
                    return HeartbeatAbortReason::StaleFenceToken;
                }
            }
        })
        .await
        .expect("heartbeat abort signal");
        assert_eq!(abort_reason, HeartbeatAbortReason::StaleFenceToken);
        hb_a.stop().await;

        // Verify Worker B's checkpoint was NOT overwritten by Worker A.
        let persisted = store
            .get_workflow(job.job_id)
            .await
            .expect("get")
            .expect("exists");
        assert_eq!(persisted.lease_token, 2);
        assert_eq!(persisted.progress_bps, 2500);
        let decoded = CheckpointCursor::from_json(
            persisted.checkpoint_json.as_ref().expect("checkpoint json"),
        )
        .expect("decode");
        assert_eq!(decoded, cp2);
    }
}
