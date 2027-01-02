# TrueFill Background Jobs & C11 Resumable Scheduler (`crates/app-jobs`)

`crates/app-jobs` provides TrueFill's durable, pure-Rust **hexagonal (Ports & Adapters)** engine for long-running asynchronous tasks and recurring scheduled jobs (`once`, `interval`, `cron`) with `FOR UPDATE SKIP LOCKED`, monotonic lease heartbeats, stale-lock recovery, and clean `SIGTERM` shutdown. In Phase 1, Component **C11** extends `app-jobs` with checkpoint cursors, fenced lease tokens, DAG edges, DLQ inspection, and strict 3-lane execution priority (see [spec/components/C11_resumable_job_workflow_engine.md](spec/components/C11_resumable_job_workflow_engine.md) and [spec/pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md](spec/pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md)).

## Job Lifecycle State Machine

```mermaid
stateDiagram-v2
  [*] --> pending: enqueue(JobSpec)
  pending --> running: claim_due (FOR UPDATE SKIP LOCKED + registry.kinds)
  running --> succeeded: handler Ok(output)
  running --> pending: transient error (attempts < max_attempts, backoff)
  running --> failed: attempts >= max_attempts (DLQ)
  running --> pending: recover_stale_running (crash timeout)
  pending --> cancelled: cancel(id)
  running --> cancelled: cancel_requested + cooperative stop
  succeeded --> pending: interval / cron next_run_at
  succeeded --> [*]
  failed --> [*]
  cancelled --> [*]
```

## Architecture & Durability Guarantees

- **Domain & Ports:** `JobSpec`, `JobRecord`, `JobRunRecord`, `JobStatus`, `JobSchedule`, `JobStore` (`claim_due` filtered strictly by `&self.registry.kinds()`, `touch_lease`, `recover_stale_running`), and `JobHandler`.
- **Adapters:** `SeaOrmJobStore` (PostgreSQL 17 via `app_pools::DbPool`) and `InMemoryJobStore` (fast unit tests).
- **Engine:** `JobEngine::spawn_scheduler` executes jobs via `app_pools::AsyncTaskPool` with permit-bounded claiming, `JoinSet` tracking, graceful 25s in-flight drain, startup + periodic stale recovery, exponential backoff (`2^attempt` seconds capped at 300s), transactional live cancellation checks (`SELECT cancel_requested FOR UPDATE`), OpenTelemetry spans (`job.execute`), and Prometheus metrics.
- **Built-In System Jobs (`truefill-event-worker`):**
  - `sys.ensure_partitions` — pre-creates current + next 2 monthly `telemetry_events_YYYY_MM` partitions and prunes expired partitions per `TELEMETRY_RETENTION_DAYS`.
  - `sys.refresh_olap_views` — refreshes `telemetry_hourly_summary` concurrently.
  - `sys.purge_expired_trash` — daily cleanup of expired 30-day soft-delete rows.
  - `sys.weekly_maintenance` — weekly 7-day platform health digest via `app-notify`.
- **TrueFill Domain Lanes & Scheduled DAGs (C11, Phases 1–4):**
  - **Lane 1 (Critical Market & Risk, `truefill-event-worker`):** `07:30 IST` + hourly 18-source rules/circular watcher, `08:45:00 IST` `sys.premarket_risk_derive`, `15:05`/`15:00`/`22:55 IST` mandatory intraday `MIS` auto-flat guards.
  - **Lane 2 (EOD Lakehouse, Analytics & Tax, `truefill-event-worker`):** `16:45 IST` C22 screener, nightly Bronze -> Silver Parquet compaction, `02:00 IST` encrypted `rclone crypt` backup, `02:45`/`08:40 IST` C23 readiness analytics, nightly C21 FY tax recomputation, and Sunday `make restore-drill`.
  - **Lane 3 (Heavy Research & ML, `tf-research-worker` E-cores + Metal):** Hard-preempted by `08:45 IST` every trading day so P-cores stay 100% dedicated to live execution.
- **Production API (`truefill-api-gateway`):** `GET/POST /api/v1/jobs`, `POST /api/v1/jobs/{id}/cancel`, `GET /api/v1/jobs/{id}/runs`.

## Database Tables (`m0005` + Planned `m0010`)

- `background_jobs` & `job_runs` (`m0005_create_jobs_tables.rs`) — active foundation job definitions, schedules, progress (`0..=100`), attempts, cancellation flags, and per-attempt run history.
- `job_dag_runs`, `jobs`, `job_dag_edges`, `job_dlq` (`m0010_tf_workflow_jobs_and_alerts.rs`) — planned C11 DAG & checkpoint tables.

## Prometheus Metrics

- `jobs_enqueued_total{kind}`
- `jobs_completed_total{kind}`
- `jobs_failed_total{kind}`
- `jobs_active`
- `job_duration_seconds{kind}`
