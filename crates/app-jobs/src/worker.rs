//! lane-aware `FOR UPDATE SKIP LOCKED` worker claiming filtered strictly by
//! `&JobRegistry::kinds()` (Scaffold Seam `S7`).

use crate::JobRegistry;
use app_core::{AppError, AppResult};
use app_pools::DbPool;
use async_trait::async_trait;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use sea_orm::{ConnectionTrait, FromQueryResult, Statement};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

/// Execution priority lane governing concurrency quotas and live-market preemption.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(i16)]
pub enum PriorityLane {
    /// Lane 1: Critical ops — never auto-paused (`max_workers = 4`, `max_retries = 5`).
    CriticalOps = 1,
    /// Lane 2: Market lifecycle — session-orchestrated (`max_workers = 6`, `max_retries = 5`).
    MarketLifecycle = 2,
    /// Lane 3: Heavy research — auto-paused during live market (`max_workers = 2`, `max_retries = 3`).
    HeavyResearch = 3,
}

impl PriorityLane {
    /// Smallint representation matching `m0010` `jobs.lane`.
    #[must_use]
    pub const fn as_i16(self) -> i16 {
        self as i16
    }

    /// Reconstruct from `m0010` `jobs.lane` integer.
    #[must_use]
    pub const fn from_i16(raw: i16) -> Option<Self> {
        match raw {
            1 => Some(Self::CriticalOps),
            2 => Some(Self::MarketLifecycle),
            3 => Some(Self::HeavyResearch),
            _ => None,
        }
    }
}

/// Lifecycle state stored in `m0010` `jobs.state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WorkflowJobState {
    /// Ready for claim once `run_after <= NOW()`.
    Queued,
    /// Blocked on upstream DAG parent jobs.
    WaitingDeps,
    /// Actively leased by a worker holding `lease_token`.
    Running,
    /// Cooperatively paused with flushed checkpoint.
    Paused,
    /// Scheduled for retry after transient error or stale lease.
    Retrying,
    /// Completed successfully.
    Succeeded,
    /// Quarantined into `job_dlq`.
    DeadLetter,
    /// Cooperatively or immediately cancelled.
    Cancelled,
    /// Skipped because the target exchange date is a `FULL_HOLIDAY`.
    SkippedHoliday,
}

impl WorkflowJobState {
    /// Exact SQL `CHECK` constraint token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "QUEUED",
            Self::WaitingDeps => "WAITING_DEPS",
            Self::Running => "RUNNING",
            Self::Paused => "PAUSED",
            Self::Retrying => "RETRYING",
            Self::Succeeded => "SUCCEEDED",
            Self::DeadLetter => "DEAD_LETTER",
            Self::Cancelled => "CANCELLED",
            Self::SkippedHoliday => "SKIPPED_HOLIDAY",
        }
    }

    /// Parse SQL state token.
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        match raw {
            "WAITING_DEPS" => Self::WaitingDeps,
            "RUNNING" => Self::Running,
            "PAUSED" => Self::Paused,
            "RETRYING" => Self::Retrying,
            "SUCCEEDED" => Self::Succeeded,
            "DEAD_LETTER" => Self::DeadLetter,
            "CANCELLED" => Self::Cancelled,
            "SKIPPED_HOLIDAY" => Self::SkippedHoliday,
            _ => Self::Queued,
        }
    }

    /// Returns `true` when the job has reached a terminal state.
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Succeeded | Self::DeadLetter | Self::Cancelled | Self::SkippedHoliday
        )
    }
}

/// Recovery strategy for recurring jobs that missed runs during downtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CatchUpPolicy {
    /// Collapse missed invocations into a single latest execution.
    CoalesceLatest,
    /// Replay every missed scheduled invocation sequentially.
    RunEach,
}

impl CatchUpPolicy {
    /// Exact SQL string representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CoalesceLatest => "COALESCE_LATEST",
            Self::RunEach => "RUN_EACH",
        }
    }

    /// Parse SQL string representation.
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        match raw {
            "RUN_EACH" => Self::RunEach,
            _ => Self::CoalesceLatest,
        }
    }
}

/// Full job record mapping `m0010` `jobs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowJobRecord {
    /// Primary UUIDv7 identifier.
    pub job_id: Uuid,
    /// Registered handler kind string.
    pub job_kind: String,
    /// Priority execution lane (`1`, `2`, or `3`).
    pub lane: PriorityLane,
    /// Current lifecycle state.
    pub state: WorkflowJobState,
    /// Optional parent DAG run UUID.
    pub dag_run_id: Option<Uuid>,
    /// Optional node key inside the DAG.
    pub node_key: Option<String>,
    /// Unique idempotency key preventing duplicate enqueues.
    pub idempotency_key: String,
    /// Structured JSON input payload.
    pub payload_json: serde_json::Value,
    /// Latest fenced [`crate::checkpoint::CheckpointCursor`] JSON.
    pub checkpoint_json: Option<serde_json::Value>,
    /// Progress in hundredths of a percent (`0..=10_000`, corresponding to `0.00..=100.00`).
    pub progress_bps: u16,
    /// Optional Market-Calendar Cron DSL expression.
    pub market_trigger_spec: Option<String>,
    /// Missed-schedule catch-up behavior.
    pub catch_up_policy: CatchUpPolicy,
    /// 1-based execution attempt count.
    pub attempt: i16,
    /// Maximum retry attempts (`1..=10`).
    pub max_attempts: i16,
    /// Consecutive crashes observed without advancing `checkpoint_json`.
    pub consecutive_crashes: i16,
    /// Last checkpoint observed when a crash occurred (in-memory poison-pill tracking).
    pub last_crash_checkpoint_json: Option<serde_json::Value>,
    /// Cooperative pause flag (preemption or operator).
    pub pause_requested: bool,
    /// Cooperative cancellation flag.
    pub cancel_requested: bool,
    /// When `true`, claiming is skipped if NVMe free space is below `15.0%`.
    pub requires_nvme_headroom: bool,
    /// Earliest UTC instant when the job becomes claimable.
    pub run_after: DateTime<Utc>,
    /// Currently leasing worker identifier.
    pub worker_id: Option<String>,
    /// Monotonically incremented fence token (`lease_token = prev + 1` on each claim).
    pub lease_token: i64,
    /// Latest lease heartbeat timestamp.
    pub heartbeat_at: Option<DateTime<Utc>>,
    /// Lease expiry deadline (`NOW() + lease_secs`).
    pub lease_expires_at: Option<DateTime<Utc>>,
    /// Last error summary.
    pub last_error: Option<String>,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
    /// Last mutation timestamp (UTC).
    pub updated_at: DateTime<Utc>,
}

/// Specification for inserting a new job into `jobs`.
#[derive(Debug, Clone)]
pub struct NewWorkflowJobSpec {
    /// Handler kind string.
    pub job_kind: String,
    /// Execution priority lane.
    pub lane: PriorityLane,
    /// Optional initial state (defaults to [`WorkflowJobState::Queued`]).
    pub initial_state: WorkflowJobState,
    /// Optional DAG run ID.
    pub dag_run_id: Option<Uuid>,
    /// Optional DAG node key.
    pub node_key: Option<String>,
    /// Unique idempotency key.
    pub idempotency_key: String,
    /// Structured JSON payload.
    pub payload_json: serde_json::Value,
    /// Optional market trigger DSL string (for recurring schedules).
    pub market_trigger_spec: Option<String>,
    /// Catch-up policy for recurring schedules.
    pub catch_up_policy: CatchUpPolicy,
    /// Maximum attempts (`1..=10`).
    pub max_attempts: i16,
    /// Whether claiming requires NVMe free-space headroom (`>= 15%`).
    pub requires_nvme_headroom: bool,
    /// Earliest eligible execution timestamp.
    pub run_after: DateTime<Utc>,
}

/// Parameters controlling a single `FOR UPDATE SKIP LOCKED` claim poll.
#[derive(Debug, Clone)]
pub struct WorkflowClaimRequest {
    /// Lanes serviced by this worker binary.
    pub lanes: Vec<PriorityLane>,
    /// Unique worker instance identifier.
    pub worker_id: String,
    /// Lease TTL in seconds (default `90`).
    pub lease_secs: i32,
    /// When `true`, jobs with `requires_nvme_headroom = true` are skipped.
    pub nvme_low_space_guard_active: bool,
}

/// Store port for `m0010` lane-aware job claiming and enqueueing.
#[async_trait]
pub trait WorkflowJobStore: Send + Sync {
    /// Insert a new job row (enforcing unique `idempotency_key`).
    async fn enqueue_workflow(&self, spec: NewWorkflowJobSpec) -> AppResult<WorkflowJobRecord>;

    /// Fetch a job by ID.
    async fn get_workflow(&self, job_id: Uuid) -> AppResult<Option<WorkflowJobRecord>>;

    /// Atomically claim the highest-priority eligible job matching `kinds` (`Seam S7`).
    ///
    /// MUST return `Ok(None)` immediately with zero DB mutation when `kinds.is_empty()`.
    async fn claim_next_workflow(
        &self,
        req: &WorkflowClaimRequest,
        kinds: &[String],
        now: DateTime<Utc>,
    ) -> AppResult<Option<WorkflowJobRecord>>;

    /// Mark `pause_requested = true` on all active/queued jobs in `lane`.
    async fn request_pause_lane(&self, lane: PriorityLane) -> AppResult<u64>;
}

/// PostgreSQL adapter operating on `m0010` `jobs`, `job_dlq`, and `job_dag_*` tables.
#[derive(Clone)]
pub struct SeaOrmWorkflowJobStore {
    pub(crate) db: DbPool,
}

impl SeaOrmWorkflowJobStore {
    /// Create a PostgreSQL-backed job store over the centralized [`DbPool`].
    #[must_use]
    pub fn new(db: DbPool) -> Self {
        Self { db }
    }
}

#[derive(Debug, FromQueryResult)]
struct WorkflowJobDbRow {
    job_id: Uuid,
    job_kind: String,
    lane: i16,
    state: String,
    dag_run_id: Option<Uuid>,
    node_key: Option<String>,
    idempotency_key: String,
    payload_json: serde_json::Value,
    checkpoint_json: Option<serde_json::Value>,
    progress_bps: i32,
    market_trigger_spec: Option<String>,
    catch_up_policy: String,
    attempt: i16,
    max_attempts: i16,
    consecutive_crashes: i16,
    pause_requested: bool,
    cancel_requested: bool,
    requires_nvme_headroom: bool,
    run_after: DateTime<Utc>,
    worker_id: Option<String>,
    lease_token: i64,
    heartbeat_at: Option<DateTime<Utc>>,
    lease_expires_at: Option<DateTime<Utc>>,
    last_error: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<WorkflowJobDbRow> for WorkflowJobRecord {
    fn from(r: WorkflowJobDbRow) -> Self {
        Self {
            job_id: r.job_id,
            job_kind: r.job_kind,
            lane: PriorityLane::from_i16(r.lane).unwrap_or(PriorityLane::MarketLifecycle),
            state: WorkflowJobState::parse(&r.state),
            dag_run_id: r.dag_run_id,
            node_key: r.node_key,
            idempotency_key: r.idempotency_key,
            payload_json: r.payload_json,
            checkpoint_json: r.checkpoint_json,
            progress_bps: u16::try_from(r.progress_bps.clamp(0, 10_000)).unwrap_or(0),
            market_trigger_spec: r.market_trigger_spec,
            catch_up_policy: CatchUpPolicy::parse(&r.catch_up_policy),
            attempt: r.attempt,
            max_attempts: r.max_attempts,
            consecutive_crashes: r.consecutive_crashes,
            last_crash_checkpoint_json: None,
            pause_requested: r.pause_requested,
            cancel_requested: r.cancel_requested,
            requires_nvme_headroom: r.requires_nvme_headroom,
            run_after: r.run_after,
            worker_id: r.worker_id,
            lease_token: r.lease_token,
            heartbeat_at: r.heartbeat_at,
            lease_expires_at: r.lease_expires_at,
            last_error: r.last_error,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

/// Canonical `FOR UPDATE SKIP LOCKED` claim SQL filtered by `job_kind = ANY($5::TEXT[])`.
pub const WORKFLOW_CLAIM_NEXT_SQL: &str = r#"
WITH candidate AS (
    SELECT job_id
    FROM jobs
    WHERE lane = ANY($1::SMALLINT[])
      AND state IN ('QUEUED', 'RETRYING')
      AND pause_requested = FALSE
      AND cancel_requested = FALSE
      AND job_kind = ANY($5::TEXT[])
      AND run_after <= $6::TIMESTAMPTZ
      AND ($2::BOOLEAN = FALSE OR requires_nvme_headroom = FALSE)
    ORDER BY lane ASC, run_after ASC, created_at ASC
    FOR UPDATE SKIP LOCKED
    LIMIT 1
)
UPDATE jobs j
SET state            = 'RUNNING',
    attempt          = j.attempt + 1,
    worker_id        = $3::TEXT,
    lease_token      = j.lease_token + 1,
    heartbeat_at     = $6::TIMESTAMPTZ,
    lease_expires_at = $6::TIMESTAMPTZ + make_interval(secs => $4::INT),
    updated_at       = $6::TIMESTAMPTZ
FROM candidate
WHERE j.job_id = candidate.job_id
RETURNING
    j.job_id,
    j.job_kind,
    j.lane,
    j.state,
    j.dag_run_id,
    j.node_key,
    j.idempotency_key,
    j.payload_json,
    j.checkpoint_json,
    (j.progress_pct * 100)::INT AS progress_bps,
    j.market_trigger_spec,
    j.catch_up_policy,
    j.attempt,
    j.max_attempts,
    j.consecutive_crashes,
    j.pause_requested,
    j.cancel_requested,
    j.requires_nvme_headroom,
    j.run_after,
    j.worker_id,
    j.lease_token,
    j.heartbeat_at,
    j.lease_expires_at,
    j.last_error,
    j.created_at,
    j.updated_at
"#;

#[async_trait]
impl WorkflowJobStore for SeaOrmWorkflowJobStore {
    async fn enqueue_workflow(&self, spec: NewWorkflowJobSpec) -> AppResult<WorkflowJobRecord> {
        let job_id = Uuid::now_v7();
        let max_attempts = spec.max_attempts.clamp(1, 10);
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            INSERT INTO jobs (
                job_id, job_kind, lane, state, dag_run_id, node_key, idempotency_key,
                payload_json, market_trigger_spec, catch_up_policy, max_attempts,
                requires_nvme_headroom, run_after
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
            RETURNING
                job_id, job_kind, lane, state, dag_run_id, node_key, idempotency_key,
                payload_json, checkpoint_json, (progress_pct * 100)::INT AS progress_bps,
                market_trigger_spec, catch_up_policy, attempt, max_attempts, consecutive_crashes,
                pause_requested, cancel_requested, requires_nvme_headroom, run_after, worker_id,
                lease_token, heartbeat_at, lease_expires_at, last_error, created_at, updated_at
            "#,
            [
                job_id.into(),
                spec.job_kind.into(),
                spec.lane.as_i16().into(),
                spec.initial_state.as_str().into(),
                spec.dag_run_id.into(),
                spec.node_key.into(),
                spec.idempotency_key.into(),
                spec.payload_json.into(),
                spec.market_trigger_spec.into(),
                spec.catch_up_policy.as_str().into(),
                max_attempts.into(),
                spec.requires_nvme_headroom.into(),
                spec.run_after.into(),
            ],
        );
        let row = WorkflowJobDbRow::find_by_statement(stmt)
            .one(self.db.conn())
            .await
            .map_err(|e| AppError::Database(format!("enqueue job failed: {e}")))?
            .ok_or_else(|| AppError::Database("enqueue job returned empty row".to_string()))?;
        Ok(row.into())
    }

    async fn get_workflow(&self, job_id: Uuid) -> AppResult<Option<WorkflowJobRecord>> {
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            SELECT
                job_id, job_kind, lane, state, dag_run_id, node_key, idempotency_key,
                payload_json, checkpoint_json, (progress_pct * 100)::INT AS progress_bps,
                market_trigger_spec, catch_up_policy, attempt, max_attempts, consecutive_crashes,
                pause_requested, cancel_requested, requires_nvme_headroom, run_after, worker_id,
                lease_token, heartbeat_at, lease_expires_at, last_error, created_at, updated_at
            FROM jobs
            WHERE job_id = $1
            "#,
            [job_id.into()],
        );
        let row = WorkflowJobDbRow::find_by_statement(stmt)
            .one(self.db.conn())
            .await
            .map_err(|e| AppError::Database(format!("get job failed: {e}")))?;
        Ok(row.map(Into::into))
    }

    async fn claim_next_workflow(
        &self,
        req: &WorkflowClaimRequest,
        kinds: &[String],
        now: DateTime<Utc>,
    ) -> AppResult<Option<WorkflowJobRecord>> {
        if kinds.is_empty() || req.lanes.is_empty() {
            return Ok(None);
        }
        let lane_ids: Vec<i16> = req.lanes.iter().map(|l| l.as_i16()).collect();
        let lease_secs = req.lease_secs.max(1);
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            WORKFLOW_CLAIM_NEXT_SQL,
            [
                lane_ids.into(),
                req.nvme_low_space_guard_active.into(),
                req.worker_id.clone().into(),
                lease_secs.into(),
                kinds.to_vec().into(),
                now.into(),
            ],
        );
        let row = WorkflowJobDbRow::find_by_statement(stmt)
            .one(self.db.conn())
            .await
            .map_err(|e| AppError::Database(format!("claim job failed: {e}")))?;
        Ok(row.map(Into::into))
    }

    async fn request_pause_lane(&self, lane: PriorityLane) -> AppResult<u64> {
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            UPDATE jobs
            SET pause_requested = TRUE, updated_at = NOW()
            WHERE lane = $1
              AND state IN ('QUEUED', 'RETRYING', 'RUNNING')
              AND pause_requested = FALSE
            "#,
            [lane.as_i16().into()],
        );
        let res = self
            .db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("pause lane failed: {e}")))?;
        Ok(res.rows_affected())
    }
}

/// Deterministic in-memory job engine store mirroring exact `m0010` SQL semantics for unit tests.
#[derive(Default, Clone)]
pub struct InMemoryWorkflowJobStore {
    pub(crate) jobs: Arc<RwLock<HashMap<Uuid, WorkflowJobRecord>>>,
    pub(crate) dlq: Arc<RwLock<Vec<crate::reaper::DlqRecord>>>,
}

impl InMemoryWorkflowJobStore {
    /// Force-expire a running job's lease timestamp in unit tests.
    pub async fn set_lease_expires_at(&self, job_id: Uuid, expires_at: DateTime<Utc>) {
        let mut map = self.jobs.write().await;
        if let Some(job) = map.get_mut(&job_id) {
            job.lease_expires_at = Some(expires_at);
        }
    }

    /// Directly mark a job as paused (used in preemption tests simulating cooperative flush).
    pub async fn mark_paused(&self, job_id: Uuid) {
        let mut map = self.jobs.write().await;
        if let Some(job) = map.get_mut(&job_id) {
            job.state = WorkflowJobState::Paused;
            job.updated_at = Utc::now();
        }
    }

    /// Revoke an active lease token (used after `SIGKILL` preemption escalation).
    pub async fn revoke_lease(&self, job_id: Uuid) -> Option<i64> {
        let mut map = self.jobs.write().await;
        let job = map.get_mut(&job_id)?;
        job.lease_token += 1;
        job.state = WorkflowJobState::Paused;
        job.worker_id = None;
        job.lease_expires_at = None;
        job.updated_at = Utc::now();
        Some(job.lease_token)
    }
}

#[async_trait]
impl WorkflowJobStore for InMemoryWorkflowJobStore {
    async fn enqueue_workflow(&self, spec: NewWorkflowJobSpec) -> AppResult<WorkflowJobRecord> {
        let mut map = self.jobs.write().await;
        if map
            .values()
            .any(|j| j.idempotency_key == spec.idempotency_key)
        {
            return Err(AppError::Conflict(format!(
                "duplicate idempotency_key '{}'",
                spec.idempotency_key
            )));
        }
        let now = Utc::now();
        let rec = WorkflowJobRecord {
            job_id: Uuid::now_v7(),
            job_kind: spec.job_kind,
            lane: spec.lane,
            state: spec.initial_state,
            dag_run_id: spec.dag_run_id,
            node_key: spec.node_key,
            idempotency_key: spec.idempotency_key,
            payload_json: spec.payload_json,
            checkpoint_json: None,
            progress_bps: 0,
            market_trigger_spec: spec.market_trigger_spec,
            catch_up_policy: spec.catch_up_policy,
            attempt: 0,
            max_attempts: spec.max_attempts.clamp(1, 10),
            consecutive_crashes: 0,
            last_crash_checkpoint_json: None,
            pause_requested: false,
            cancel_requested: false,
            requires_nvme_headroom: spec.requires_nvme_headroom,
            run_after: spec.run_after,
            worker_id: None,
            lease_token: 0,
            heartbeat_at: None,
            lease_expires_at: None,
            last_error: None,
            created_at: now,
            updated_at: now,
        };
        map.insert(rec.job_id, rec.clone());
        Ok(rec)
    }

    async fn get_workflow(&self, job_id: Uuid) -> AppResult<Option<WorkflowJobRecord>> {
        Ok(self.jobs.read().await.get(&job_id).cloned())
    }

    async fn claim_next_workflow(
        &self,
        req: &WorkflowClaimRequest,
        kinds: &[String],
        now: DateTime<Utc>,
    ) -> AppResult<Option<WorkflowJobRecord>> {
        if kinds.is_empty() || req.lanes.is_empty() {
            return Ok(None);
        }
        let mut map = self.jobs.write().await;
        let candidate_id = map
            .values()
            .filter(|j| {
                req.lanes.contains(&j.lane)
                    && matches!(
                        j.state,
                        WorkflowJobState::Queued | WorkflowJobState::Retrying
                    )
                    && !j.pause_requested
                    && !j.cancel_requested
                    && kinds.iter().any(|k| k == &j.job_kind)
                    && j.run_after <= now
                    && (!req.nvme_low_space_guard_active || !j.requires_nvme_headroom)
            })
            .min_by_key(|j| (j.lane, j.run_after, j.created_at, j.job_id))
            .map(|j| j.job_id);

        let Some(job_id) = candidate_id else {
            return Ok(None);
        };
        let Some(job) = map.get_mut(&job_id) else {
            return Ok(None);
        };
        let ttl = i64::from(req.lease_secs.max(1));
        job.state = WorkflowJobState::Running;
        job.attempt += 1;
        job.worker_id = Some(req.worker_id.clone());
        job.lease_token += 1;
        job.heartbeat_at = Some(now);
        job.lease_expires_at = Some(now + ChronoDuration::seconds(ttl));
        job.updated_at = now;
        Ok(Some(job.clone()))
    }

    async fn request_pause_lane(&self, lane: PriorityLane) -> AppResult<u64> {
        let mut map = self.jobs.write().await;
        let mut count = 0_u64;
        let now = Utc::now();
        for job in map.values_mut() {
            if job.lane == lane
                && matches!(
                    job.state,
                    WorkflowJobState::Queued
                        | WorkflowJobState::Retrying
                        | WorkflowJobState::Running
                )
                && !job.pause_requested
            {
                job.pause_requested = true;
                job.updated_at = now;
                count += 1;
            }
        }
        Ok(count)
    }
}

/// Worker claim helper binding [`WorkflowJobStore`] to a service's [`JobRegistry`].
pub struct WorkflowWorker<S> {
    store: Arc<S>,
}

impl<S: WorkflowJobStore> WorkflowWorker<S> {
    /// Construct a new worker over `store`.
    #[must_use]
    pub fn new(store: Arc<S>) -> Self {
        Self { store }
    }

    /// Claim the next eligible job strictly among `&registry.kinds()`.
    pub async fn claim_next(
        &self,
        registry: &JobRegistry,
        req: &WorkflowClaimRequest,
        now: DateTime<Utc>,
    ) -> AppResult<Option<WorkflowJobRecord>> {
        let kinds = registry.kinds();
        if kinds.is_empty() {
            return Ok(None);
        }
        self.store.claim_next_workflow(req, &kinds, now).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{JobContext, JobHandler};

    struct DummyHandler(&'static str);

    #[async_trait]
    impl JobHandler for DummyHandler {
        fn kind(&self) -> &str {
            self.0
        }

        async fn execute(
            &self,
            _ctx: JobContext,
            _payload: serde_json::Value,
        ) -> AppResult<serde_json::Value> {
            Ok(serde_json::json!({"ok": true}))
        }
    }

    fn base_spec(kind: &str, key: &str, lane: PriorityLane, nvme: bool) -> NewWorkflowJobSpec {
        NewWorkflowJobSpec {
            job_kind: kind.to_string(),
            lane,
            initial_state: WorkflowJobState::Queued,
            dag_run_id: None,
            node_key: None,
            idempotency_key: key.to_string(),
            payload_json: serde_json::json!({}),
            market_trigger_spec: None,
            catch_up_policy: CatchUpPolicy::CoalesceLatest,
            max_attempts: 5,
            requires_nvme_headroom: nvme,
            run_after: Utc::now() - ChronoDuration::seconds(5),
        }
    }

    #[tokio::test]
    async fn claims_only_registered_kinds() {
        let store = Arc::new(InMemoryWorkflowJobStore::default());
        let worker = WorkflowWorker::new(Arc::clone(&store));
        let now = Utc::now();

        let unknown = store
            .enqueue_workflow(base_spec(
                "research.gpu_train",
                "k-unknown",
                PriorityLane::CriticalOps,
                false,
            ))
            .await
            .expect("enqueue unknown");
        let known = store
            .enqueue_workflow(base_spec(
                "lakehouse.compact_silver",
                "k-known",
                PriorityLane::MarketLifecycle,
                false,
            ))
            .await
            .expect("enqueue known");
        let nvme_heavy = store
            .enqueue_workflow(base_spec(
                "lakehouse.compact_silver",
                "k-nvme",
                PriorityLane::CriticalOps,
                true,
            ))
            .await
            .expect("enqueue nvme");

        // Empty registry returns None immediately without mutating rows.
        let empty_registry = JobRegistry::new();
        let req = WorkflowClaimRequest {
            lanes: vec![PriorityLane::CriticalOps, PriorityLane::MarketLifecycle],
            worker_id: "event-worker-1".to_string(),
            lease_secs: 90,
            nvme_low_space_guard_active: true,
        };
        assert!(
            worker
                .claim_next(&empty_registry, &req, now)
                .await
                .expect("empty claim")
                .is_none()
        );

        let mut registry = JobRegistry::new();
        registry.register(Arc::new(DummyHandler("lakehouse.compact_silver")));

        // With NVMe guard active, unknown kind (Lane 1) and nvme_heavy (Lane 1) are both skipped;
        // only the registered non-NVMe job is claimed.
        let claimed = worker
            .claim_next(&registry, &req, now)
            .await
            .expect("claim ok")
            .expect("claimed known job");
        assert_eq!(claimed.job_id, known.job_id);
        assert_eq!(claimed.job_kind, "lakehouse.compact_silver");
        assert_eq!(claimed.attempt, 1);
        assert_eq!(claimed.lease_token, 1);
        assert_eq!(claimed.state, WorkflowJobState::Running);

        // Unknown job was never touched and still has attempt == 0, lease_token == 0.
        let untouched = store
            .get_workflow(unknown.job_id)
            .await
            .expect("get unknown")
            .expect("exists");
        assert_eq!(untouched.state, WorkflowJobState::Queued);
        assert_eq!(untouched.attempt, 0);
        assert_eq!(untouched.lease_token, 0);

        // NVMe-guarded job remains queued until guard clears.
        let nvme_still_queued = store
            .get_workflow(nvme_heavy.job_id)
            .await
            .expect("get nvme")
            .expect("exists");
        assert_eq!(nvme_still_queued.state, WorkflowJobState::Queued);
        assert_eq!(nvme_still_queued.attempt, 0);

        // Verify SQL query contains the required Seam S7 kind filter.
        assert!(WORKFLOW_CLAIM_NEXT_SQL.contains("job_kind = ANY($5::TEXT[])"));
        assert!(WORKFLOW_CLAIM_NEXT_SQL.contains("FOR UPDATE SKIP LOCKED"));
    }
}
