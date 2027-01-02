//! Stale-lease reaper (`idx_jobs_stale_lease`), capped full-jitter exponential backoff,
//! 3-crash unchanged-checkpoint `poison_pill = TRUE` DLQ quarantine, and recurring
//! `COALESCE_LATEST` vs `RUN_EACH` schedule recovery (Scaffold Seam `S7`).

use crate::checkpoint::CheckpointCursor;
use crate::worker::{
    CatchUpPolicy, InMemoryWorkflowJobStore, PriorityLane, SeaOrmWorkflowJobStore, WorkflowJobState,
};
use app_core::{AppError, AppResult};
use async_trait::async_trait;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use sea_orm::{ConnectionTrait, FromQueryResult, Statement, TransactionTrait};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Consecutive crashes without checkpoint advancement before quarantining as a poison pill.
pub const POISON_PILL_CRASH_THRESHOLD: i16 = 3;

/// Maximum exponential retry backoff ceiling in seconds (`5 min`).
pub const MAX_BACKOFF_SECS: u64 = 300;

/// Dead-letter queue entry matching `m0010` `job_dlq`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DlqRecord {
    /// DLQ entry UUID.
    pub dlq_id: Uuid,
    /// Quarantined job UUID.
    pub job_id: Uuid,
    /// Handler kind.
    pub job_kind: String,
    /// Priority lane.
    pub lane: PriorityLane,
    /// Original payload JSON.
    pub payload_json: serde_json::Value,
    /// Last persisted checkpoint JSON, if any.
    pub last_checkpoint: Option<serde_json::Value>,
    /// Short failure classification.
    pub failure_reason: String,
    /// Detailed error trace/summary.
    pub error_stack: String,
    /// Attempts executed prior to quarantine.
    pub attempts_made: i16,
    /// `true` when quarantined for `>= 3` crashes without checkpoint progress.
    pub poison_pill: bool,
    /// Quarantine timestamp (UTC).
    pub quarantined_at: DateTime<Utc>,
}

/// Summary counters returned by [`WorkflowReaperStore::reap_stale_leases`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReapSummary {
    /// Stale jobs re-queued into `RETRYING` with backoff.
    pub requeued: u64,
    /// Stale jobs quarantined into `job_dlq` (`poison_pill = true` or max attempts exhausted).
    pub quarantined_dlq: u64,
    /// Recurring `interval`/`cron` jobs reset honoring `COALESCE_LATEST` vs `RUN_EACH`.
    pub recurring_reset: u64,
}

/// Compute capped full-jitter exponential backoff in seconds (`[1 ..= min(300, 2^attempt)]`).
#[must_use]
pub fn compute_full_jitter_backoff_secs(attempt: i16, jitter_seed: u64) -> u64 {
    let exp = u32::try_from(attempt.clamp(1, 10)).unwrap_or(1);
    let cap = 2_u64.saturating_pow(exp).min(MAX_BACKOFF_SECS);
    // SplitMix64 mixing step for deterministic, uniform full jitter without RNG I/O.
    let mut z = jitter_seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    let mixed = z ^ (z >> 31);
    1 + (mixed % cap.max(1))
}

/// Determine whether a newly observed checkpoint strictly advances past the prior crash checkpoint.
#[must_use]
pub fn checkpoint_advanced(
    prev: Option<&serde_json::Value>,
    curr: Option<&serde_json::Value>,
) -> bool {
    match (prev, curr) {
        (None, Some(_)) => true,
        (Some(p), Some(c)) => {
            if let (Ok(cp0), Ok(cp1)) = (
                CheckpointCursor::from_json(p),
                CheckpointCursor::from_json(c),
            ) {
                cp1.advances_past(&cp0)
            } else {
                p != c
            }
        }
        _ => false,
    }
}

/// Port for stale-lease reaping and DLQ inspection.
#[async_trait]
pub trait WorkflowReaperStore: Send + Sync {
    /// Scan `state = 'RUNNING' AND lease_expires_at < now` and requeue, quarantine, or reset
    /// recurring jobs atomically.
    async fn reap_stale_leases(&self, now: DateTime<Utc>) -> AppResult<ReapSummary>;

    /// List unreplayed dead-letter queue entries.
    async fn list_dlq(&self) -> AppResult<Vec<DlqRecord>>;
}

#[derive(Debug, FromQueryResult)]
struct StaleJobRow {
    job_id: Uuid,
    job_kind: String,
    lane: i16,
    payload_json: serde_json::Value,
    checkpoint_json: Option<serde_json::Value>,
    market_trigger_spec: Option<String>,
    catch_up_policy: String,
    attempt: i16,
    max_attempts: i16,
    consecutive_crashes: i16,
    run_after: DateTime<Utc>,
}

#[derive(Debug, FromQueryResult)]
struct DlqDbRow {
    dlq_id: Uuid,
    job_id: Uuid,
    job_kind: String,
    lane: i16,
    payload_json: serde_json::Value,
    last_checkpoint: Option<serde_json::Value>,
    failure_reason: String,
    error_stack: String,
    attempts_made: i16,
    poison_pill: bool,
    quarantined_at: DateTime<Utc>,
}

#[async_trait]
impl WorkflowReaperStore for SeaOrmWorkflowJobStore {
    async fn reap_stale_leases(&self, now: DateTime<Utc>) -> AppResult<ReapSummary> {
        let backend = self.db.conn().get_database_backend();
        let tx =
            self.db.conn().begin().await.map_err(|e| {
                AppError::Database(format!("begin reap_stale_leases tx failed: {e}"))
            })?;

        let select_stmt = Statement::from_sql_and_values(
            backend,
            r#"
            SELECT job_id, job_kind, lane, payload_json, checkpoint_json,
                   market_trigger_spec, catch_up_policy, attempt, max_attempts,
                   consecutive_crashes, run_after
            FROM jobs
            WHERE state = 'RUNNING'
              AND lease_expires_at < $1::TIMESTAMPTZ
            ORDER BY lease_expires_at ASC
            FOR UPDATE SKIP LOCKED
            "#,
            [now.into()],
        );
        let stale_rows = StaleJobRow::find_by_statement(select_stmt)
            .all(&tx)
            .await
            .map_err(|e| AppError::Database(format!("select stale jobs failed: {e}")))?;

        let mut summary = ReapSummary::default();
        for row in stale_rows {
            let next_crashes = row.consecutive_crashes.saturating_add(1);
            let is_poison = next_crashes >= POISON_PILL_CRASH_THRESHOLD;
            let exhausted = row.attempt >= row.max_attempts;

            if row.market_trigger_spec.is_some() && !is_poison {
                let policy = CatchUpPolicy::parse(&row.catch_up_policy);
                let next_run = match policy {
                    CatchUpPolicy::CoalesceLatest => now,
                    CatchUpPolicy::RunEach => row.run_after + ChronoDuration::seconds(60),
                };
                let reset_stmt = Statement::from_sql_and_values(
                    backend,
                    r#"
                    UPDATE jobs
                    SET state = 'QUEUED',
                        attempt = 0,
                        consecutive_crashes = $2,
                        worker_id = NULL,
                        lease_expires_at = NULL,
                        run_after = $3::TIMESTAMPTZ,
                        last_error = 'stale recurring lease recovered',
                        updated_at = $4::TIMESTAMPTZ
                    WHERE job_id = $1::UUID
                    "#,
                    [
                        row.job_id.into(),
                        next_crashes.into(),
                        next_run.into(),
                        now.into(),
                    ],
                );
                tx.execute_raw(reset_stmt)
                    .await
                    .map_err(|e| AppError::Database(format!("reset recurring job failed: {e}")))?;
                summary.recurring_reset += 1;
                continue;
            }

            if is_poison || exhausted {
                let reason = if is_poison {
                    "poison_pill: 3 consecutive crashes without checkpoint advancement"
                } else {
                    "max_attempts exhausted after stale lease"
                };
                let upd_stmt = Statement::from_sql_and_values(
                    backend,
                    r#"
                    UPDATE jobs
                    SET state = 'DEAD_LETTER',
                        consecutive_crashes = $2,
                        worker_id = NULL,
                        lease_expires_at = NULL,
                        last_error = $3,
                        updated_at = $4::TIMESTAMPTZ
                    WHERE job_id = $1::UUID
                    "#,
                    [
                        row.job_id.into(),
                        next_crashes.into(),
                        reason.into(),
                        now.into(),
                    ],
                );
                tx.execute_raw(upd_stmt).await.map_err(|e| {
                    AppError::Database(format!("dead-letter stale job failed: {e}"))
                })?;

                let dlq_stmt = Statement::from_sql_and_values(
                    backend,
                    r#"
                    INSERT INTO job_dlq (
                        dlq_id, job_id, job_kind, lane, payload_json, last_checkpoint,
                        failure_reason, error_stack, attempts_made, poison_pill, quarantined_at
                    )
                    VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
                    ON CONFLICT (job_id) DO NOTHING
                    "#,
                    [
                        Uuid::now_v7().into(),
                        row.job_id.into(),
                        row.job_kind.into(),
                        row.lane.into(),
                        row.payload_json.into(),
                        row.checkpoint_json.into(),
                        reason.into(),
                        reason.into(),
                        row.attempt.into(),
                        is_poison.into(),
                        now.into(),
                    ],
                );
                tx.execute_raw(dlq_stmt)
                    .await
                    .map_err(|e| AppError::Database(format!("insert job_dlq failed: {e}")))?;
                summary.quarantined_dlq += 1;
            } else {
                let seed =
                    u64::from_le_bytes(row.job_id.as_bytes()[0..8].try_into().unwrap_or([0_u8; 8]))
                        ^ u64::try_from(row.attempt.max(0)).unwrap_or(0);
                let backoff = compute_full_jitter_backoff_secs(row.attempt, seed);
                let retry_at = now + ChronoDuration::seconds(i64::try_from(backoff).unwrap_or(1));
                let requeue_stmt = Statement::from_sql_and_values(
                    backend,
                    r#"
                    UPDATE jobs
                    SET state = 'RETRYING',
                        consecutive_crashes = $2,
                        worker_id = NULL,
                        lease_expires_at = NULL,
                        run_after = $3::TIMESTAMPTZ,
                        last_error = 'lease expired; requeued by reaper',
                        updated_at = $4::TIMESTAMPTZ
                    WHERE job_id = $1::UUID
                    "#,
                    [
                        row.job_id.into(),
                        next_crashes.into(),
                        retry_at.into(),
                        now.into(),
                    ],
                );
                tx.execute_raw(requeue_stmt)
                    .await
                    .map_err(|e| AppError::Database(format!("requeue stale job failed: {e}")))?;
                summary.requeued += 1;
            }
        }

        tx.commit()
            .await
            .map_err(|e| AppError::Database(format!("commit reap_stale_leases tx failed: {e}")))?;
        Ok(summary)
    }

    async fn list_dlq(&self) -> AppResult<Vec<DlqRecord>> {
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_string(
            backend,
            "SELECT dlq_id, job_id, job_kind, lane, payload_json, last_checkpoint, \
             failure_reason, error_stack, attempts_made, poison_pill, quarantined_at \
             FROM job_dlq WHERE replayed_at IS NULL ORDER BY quarantined_at DESC"
                .to_string(),
        );
        let rows = DlqDbRow::find_by_statement(stmt)
            .all(self.db.conn())
            .await
            .map_err(|e| AppError::Database(format!("list job_dlq failed: {e}")))?;
        Ok(rows
            .into_iter()
            .map(|r| DlqRecord {
                dlq_id: r.dlq_id,
                job_id: r.job_id,
                job_kind: r.job_kind,
                lane: PriorityLane::from_i16(r.lane).unwrap_or(PriorityLane::MarketLifecycle),
                payload_json: r.payload_json,
                last_checkpoint: r.last_checkpoint,
                failure_reason: r.failure_reason,
                error_stack: r.error_stack,
                attempts_made: r.attempts_made,
                poison_pill: r.poison_pill,
                quarantined_at: r.quarantined_at,
            })
            .collect())
    }
}

#[async_trait]
impl WorkflowReaperStore for InMemoryWorkflowJobStore {
    async fn reap_stale_leases(&self, now: DateTime<Utc>) -> AppResult<ReapSummary> {
        let mut map = self.jobs.write().await;
        let mut dlq = self.dlq.write().await;
        let mut summary = ReapSummary::default();

        for job in map.values_mut() {
            let is_stale = job.state == WorkflowJobState::Running
                && job.lease_expires_at.is_some_and(|exp| exp < now);
            if !is_stale {
                continue;
            }

            let advanced = checkpoint_advanced(
                job.last_crash_checkpoint_json.as_ref(),
                job.checkpoint_json.as_ref(),
            );
            let next_crashes = if advanced {
                1
            } else {
                job.consecutive_crashes.saturating_add(1)
            };
            job.consecutive_crashes = next_crashes;
            job.last_crash_checkpoint_json = job.checkpoint_json.clone();

            let is_poison = next_crashes >= POISON_PILL_CRASH_THRESHOLD;
            let exhausted = job.attempt >= job.max_attempts;

            if job.market_trigger_spec.is_some() && !is_poison {
                job.state = WorkflowJobState::Queued;
                job.attempt = 0;
                job.worker_id = None;
                job.lease_expires_at = None;
                job.run_after = match job.catch_up_policy {
                    CatchUpPolicy::CoalesceLatest => now,
                    CatchUpPolicy::RunEach => job.run_after + ChronoDuration::seconds(60),
                };
                job.last_error = Some("stale recurring lease recovered".to_string());
                job.updated_at = now;
                summary.recurring_reset += 1;
                continue;
            }

            if is_poison || exhausted {
                let reason = if is_poison {
                    "poison_pill: 3 consecutive crashes without checkpoint advancement"
                } else {
                    "max_attempts exhausted after stale lease"
                };
                job.state = WorkflowJobState::DeadLetter;
                job.worker_id = None;
                job.lease_expires_at = None;
                job.last_error = Some(reason.to_string());
                job.updated_at = now;
                if !dlq.iter().any(|d| d.job_id == job.job_id) {
                    dlq.push(DlqRecord {
                        dlq_id: Uuid::now_v7(),
                        job_id: job.job_id,
                        job_kind: job.job_kind.clone(),
                        lane: job.lane,
                        payload_json: job.payload_json.clone(),
                        last_checkpoint: job.checkpoint_json.clone(),
                        failure_reason: reason.to_string(),
                        error_stack: reason.to_string(),
                        attempts_made: job.attempt,
                        poison_pill: is_poison,
                        quarantined_at: now,
                    });
                }
                summary.quarantined_dlq += 1;
            } else {
                let seed =
                    u64::from_le_bytes(job.job_id.as_bytes()[0..8].try_into().unwrap_or([0_u8; 8]))
                        ^ u64::try_from(job.attempt.max(0)).unwrap_or(0);
                let backoff = compute_full_jitter_backoff_secs(job.attempt, seed);
                job.state = WorkflowJobState::Retrying;
                job.worker_id = None;
                job.lease_expires_at = None;
                job.run_after = now + ChronoDuration::seconds(i64::try_from(backoff).unwrap_or(1));
                job.last_error = Some("lease expired; requeued by reaper".to_string());
                job.updated_at = now;
                summary.requeued += 1;
            }
        }

        Ok(summary)
    }

    async fn list_dlq(&self) -> AppResult<Vec<DlqRecord>> {
        Ok(self.dlq.read().await.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checkpoint::CHECKPOINT_SCHEMA_VERSION;
    use crate::lease::FencedLeaseStore;
    use crate::worker::{NewWorkflowJobSpec, WorkflowClaimRequest, WorkflowJobStore};

    fn claim_req() -> WorkflowClaimRequest {
        WorkflowClaimRequest {
            lanes: vec![PriorityLane::MarketLifecycle],
            worker_id: "w-reap".to_string(),
            lease_secs: 90,
            nvme_low_space_guard_active: false,
        }
    }

    #[tokio::test]
    async fn poison_pill_quarantines_after_three_crashes_without_checkpoint_progress() {
        let store = InMemoryWorkflowJobStore::default();
        let mut now = Utc::now();
        let job = store
            .enqueue_workflow(NewWorkflowJobSpec {
                job_kind: "lakehouse.compact".to_string(),
                lane: PriorityLane::MarketLifecycle,
                initial_state: WorkflowJobState::Queued,
                dag_run_id: None,
                node_key: None,
                idempotency_key: "poison-pill-test".to_string(),
                payload_json: serde_json::json!({}),
                market_trigger_spec: None,
                catch_up_policy: CatchUpPolicy::CoalesceLatest,
                max_attempts: 5,
                requires_nvme_headroom: false,
                run_after: now - ChronoDuration::seconds(1),
            })
            .await
            .expect("enqueue");

        let kinds = vec!["lakehouse.compact".to_string()];

        // Crash 1 & Crash 2 -> requeued with backoff.
        for crash_num in 1..=2 {
            let claimed = store
                .claim_next_workflow(&claim_req(), &kinds, now)
                .await
                .expect("claim")
                .expect("claimed");
            assert_eq!(claimed.attempt, crash_num);
            store
                .set_lease_expires_at(job.job_id, now - ChronoDuration::seconds(10))
                .await;
            let res = store.reap_stale_leases(now).await.expect("reap");
            assert_eq!(res.requeued, 1);
            assert_eq!(res.quarantined_dlq, 0);
            now += ChronoDuration::seconds(400);
        }

        // Crash 3 with still-unchanged checkpoint -> quarantined into DLQ with poison_pill = true.
        let claimed3 = store
            .claim_next_workflow(&claim_req(), &kinds, now)
            .await
            .expect("claim 3")
            .expect("claimed 3");
        assert_eq!(claimed3.attempt, 3);
        store
            .set_lease_expires_at(job.job_id, now - ChronoDuration::seconds(10))
            .await;
        let res3 = store.reap_stale_leases(now).await.expect("reap 3");
        assert_eq!(res3.quarantined_dlq, 1);

        let dlq = store.list_dlq().await.expect("dlq");
        assert_eq!(dlq.len(), 1);
        assert_eq!(dlq[0].job_id, job.job_id);
        assert!(dlq[0].poison_pill);
    }

    #[tokio::test]
    async fn advancing_checkpoint_resets_crash_streak_and_recurring_honors_catchup_policy() {
        let store = InMemoryWorkflowJobStore::default();
        let mut now = Utc::now();

        // 1. Job that advances its checkpoint survives > 3 crashes without poison pill.
        let prog = store
            .enqueue_workflow(NewWorkflowJobSpec {
                job_kind: "ledger.post_exit".to_string(),
                lane: PriorityLane::MarketLifecycle,
                initial_state: WorkflowJobState::Queued,
                dag_run_id: None,
                node_key: None,
                idempotency_key: "advancing-cp".to_string(),
                payload_json: serde_json::json!({}),
                market_trigger_spec: None,
                catch_up_policy: CatchUpPolicy::CoalesceLatest,
                max_attempts: 6,
                requires_nvme_headroom: false,
                run_after: now - ChronoDuration::seconds(1),
            })
            .await
            .expect("enqueue");

        for step in 1_u64..=4 {
            let claimed = store
                .claim_next_workflow(&claim_req(), &["ledger.post_exit".to_string()], now)
                .await
                .expect("claim")
                .expect("claimed");
            let cursor = CheckpointCursor::LedgerPostExit {
                schema_version: CHECKPOINT_SCHEMA_VERSION,
                last_decision_id: Uuid::now_v7(),
                horizon_code: "+5m".to_string(),
                processed_decisions: step * 10,
                total_decisions: 100,
            };
            store
                .commit_checkpoint(prog.job_id, claimed.lease_token, &cursor, 1000, 90)
                .await
                .expect("commit");
            store
                .set_lease_expires_at(prog.job_id, now - ChronoDuration::seconds(5))
                .await;
            let res = store.reap_stale_leases(now).await.expect("reap");
            assert_eq!(res.requeued, 1);
            assert_eq!(res.quarantined_dlq, 0);
            now += ChronoDuration::seconds(400);
        }

        // 2. Recurring stale jobs reset according to COALESCE_LATEST vs RUN_EACH.
        let stale_anchor = now - ChronoDuration::minutes(30);
        let coalesce = store
            .enqueue_workflow(NewWorkflowJobSpec {
                job_kind: "sys.recurring".to_string(),
                lane: PriorityLane::MarketLifecycle,
                initial_state: WorkflowJobState::Queued,
                dag_run_id: None,
                node_key: None,
                idempotency_key: "rec-coalesce".to_string(),
                payload_json: serde_json::json!({}),
                market_trigger_spec: Some(
                    "NSE_OPEN-45m;TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE;CATCHUP=COALESCE_LATEST"
                        .to_string(),
                ),
                catch_up_policy: CatchUpPolicy::CoalesceLatest,
                max_attempts: 5,
                requires_nvme_headroom: false,
                run_after: stale_anchor,
            })
            .await
            .expect("enqueue coalesce");
        let run_each = store
            .enqueue_workflow(NewWorkflowJobSpec {
                job_kind: "sys.recurring".to_string(),
                lane: PriorityLane::MarketLifecycle,
                initial_state: WorkflowJobState::Queued,
                dag_run_id: None,
                node_key: None,
                idempotency_key: "rec-runeach".to_string(),
                payload_json: serde_json::json!({}),
                market_trigger_spec: Some("FIXED_IST(02:45);CATCHUP=RUN_EACH".to_string()),
                catch_up_policy: CatchUpPolicy::RunEach,
                max_attempts: 5,
                requires_nvme_headroom: false,
                run_after: stale_anchor,
            })
            .await
            .expect("enqueue run_each");

        let kinds = vec!["sys.recurring".to_string()];
        let _ = store
            .claim_next_workflow(&claim_req(), &kinds, now)
            .await
            .expect("c1");
        let _ = store
            .claim_next_workflow(&claim_req(), &kinds, now)
            .await
            .expect("c2");
        store
            .set_lease_expires_at(coalesce.job_id, now - ChronoDuration::seconds(5))
            .await;
        store
            .set_lease_expires_at(run_each.job_id, now - ChronoDuration::seconds(5))
            .await;

        let summary = store.reap_stale_leases(now).await.expect("reap recurring");
        assert_eq!(summary.recurring_reset, 2);

        let c_after = store
            .get_workflow(coalesce.job_id)
            .await
            .expect("get")
            .expect("exists");
        let r_after = store
            .get_workflow(run_each.job_id)
            .await
            .expect("get")
            .expect("exists");
        assert_eq!(c_after.state, WorkflowJobState::Queued);
        assert_eq!(c_after.run_after, now);
        assert_eq!(r_after.state, WorkflowJobState::Queued);
        assert_eq!(
            r_after.run_after,
            stale_anchor + ChronoDuration::seconds(60)
        );
    }
}
