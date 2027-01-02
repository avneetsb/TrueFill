# ADR-0047: Extend Native `app-jobs` (Postgres `SKIP LOCKED`) Over External Orchestrator

- **Original ID:** `ADR-C11-01`
- **Status:** Proposed
- **Component:** [C11 Jobs](../spec/components/C11_resumable_job_workflow_engine.md)
- **Owning Spec Section:** [`ADR-C11-01` — Extend Native `app-jobs` (Postgres `SKIP LOCKED`) Over External Orchestrator](../spec/components/C11_resumable_job_workflow_engine.md#adr-c11-01--extend-native-app-jobs-postgres-skip-locked-over-external-orchestrator)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (Pending User Review)
- **Context:** External workflow systems (Temporal, Apache Airflow, Prefect, Celery+RabbitMQ) introduce multiple extra databases, Python/Go runtime dependencies, and complex cluster operations that conflict with TrueFill's lean single-host pure-Rust architecture.
- **Decision:** Extend `rust-app-scaffold`'s existing `crates/app-jobs` with typed `CheckpointCursor` persistence, DAG parent/child tables, Indian Market-Calendar Cron DSL, and 3 Priority Lanes backed directly by PostgreSQL 17 `FOR UPDATE SKIP LOCKED`.
- **Alternatives Considered:** Temporal Server (rejected: heavy operational footprint and extra persistence layer); raw Tokio background tasks without Postgres state (rejected: zero crash persistence or DAG visibility).
- **Consequences:** Zero extra infrastructure containers, single ACID transaction boundary between application state and job checkpoints, and direct reuse of the scaffold's `JobsView` React component.
