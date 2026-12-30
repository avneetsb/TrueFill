//! m0010: C11 resumable fenced-lease job/DAG engine and C12 P0 direct-fire alerting tables (9 tables).

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"
CREATE TABLE IF NOT EXISTS job_dag_runs (
    dag_run_id   UUID PRIMARY KEY,
    dag_name     TEXT NOT NULL,
    trading_date DATE NOT NULL,
    exchange     TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX', 'ALL')),
    state        TEXT NOT NULL CHECK (state IN (
        'PENDING','RUNNING','PAUSED','SKIPPED_HOLIDAY','DEGRADED_SUCCEEDED','SUCCEEDED','FAILED','CANCELLED'
    )),
    triggered_by TEXT NOT NULL,
    started_at   TIMESTAMPTZ,
    finished_at  TIMESTAMPTZ,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (dag_name, trading_date, exchange)
);

CREATE TABLE IF NOT EXISTS jobs (
    job_id                 UUID PRIMARY KEY,
    job_kind               TEXT NOT NULL,
    lane                   SMALLINT NOT NULL CHECK (lane IN (1, 2, 3)),
    state                  TEXT NOT NULL CHECK (state IN (
        'QUEUED','WAITING_DEPS','RUNNING','PAUSED','RETRYING',
        'SUCCEEDED','DEAD_LETTER','CANCELLED','SKIPPED_HOLIDAY'
    )),
    dag_run_id             UUID REFERENCES job_dag_runs(dag_run_id) ON DELETE CASCADE,
    node_key               TEXT,
    idempotency_key        TEXT NOT NULL UNIQUE,
    payload_json           JSONB NOT NULL,
    checkpoint_json        JSONB,
    progress_pct           NUMERIC(5,2) NOT NULL DEFAULT 0.00 CHECK (progress_pct >= 0.00 AND progress_pct <= 100.00),
    market_trigger_spec    TEXT,
    catch_up_policy        TEXT NOT NULL DEFAULT 'COALESCE_LATEST' CHECK (catch_up_policy IN ('COALESCE_LATEST', 'RUN_EACH')),
    attempt                SMALLINT NOT NULL DEFAULT 0 CHECK (attempt >= 0),
    max_attempts           SMALLINT NOT NULL CHECK (max_attempts BETWEEN 1 AND 10),
    consecutive_crashes    SMALLINT NOT NULL DEFAULT 0 CHECK (consecutive_crashes >= 0),
    pause_requested        BOOLEAN NOT NULL DEFAULT FALSE,
    cancel_requested       BOOLEAN NOT NULL DEFAULT FALSE,
    requires_nvme_headroom BOOLEAN NOT NULL DEFAULT FALSE,
    run_after              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    worker_id              TEXT,
    lease_token            BIGINT NOT NULL DEFAULT 0,
    heartbeat_at           TIMESTAMPTZ,
    lease_expires_at       TIMESTAMPTZ,
    last_error             TEXT,
    created_at             TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_jobs_claim_lane_run_after
    ON jobs (lane ASC, run_after ASC, created_at ASC)
    WHERE state IN ('QUEUED', 'RETRYING');

CREATE INDEX IF NOT EXISTS idx_jobs_stale_lease
    ON jobs (lease_expires_at ASC)
    WHERE state = 'RUNNING';

CREATE INDEX IF NOT EXISTS idx_jobs_dag_run
    ON jobs (dag_run_id, node_key)
    WHERE dag_run_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS job_dag_edges (
    dag_run_id     UUID NOT NULL REFERENCES job_dag_runs(dag_run_id) ON DELETE CASCADE,
    parent_job_id  UUID NOT NULL REFERENCES jobs(job_id) ON DELETE CASCADE,
    child_job_id   UUID NOT NULL REFERENCES jobs(job_id) ON DELETE CASCADE,
    failure_policy TEXT NOT NULL CHECK (failure_policy IN ('HARD_BLOCK', 'DEGRADED_CONTINUE')),
    PRIMARY KEY (dag_run_id, parent_job_id, child_job_id),
    CHECK (parent_job_id <> child_job_id)
);

CREATE TABLE IF NOT EXISTS job_dlq (
    dlq_id          UUID PRIMARY KEY,
    job_id          UUID NOT NULL UNIQUE REFERENCES jobs(job_id),
    job_kind        TEXT NOT NULL,
    lane            SMALLINT NOT NULL CHECK (lane IN (1, 2, 3)),
    payload_json    JSONB NOT NULL,
    last_checkpoint JSONB,
    failure_reason  TEXT NOT NULL,
    error_stack     TEXT NOT NULL,
    attempts_made   SMALLINT NOT NULL,
    poison_pill     BOOLEAN NOT NULL DEFAULT FALSE,
    replayed_job_id UUID REFERENCES jobs(job_id),
    replayed_at     TIMESTAMPTZ,
    quarantined_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_job_dlq_unreplayed
    ON job_dlq (quarantined_at DESC) WHERE replayed_at IS NULL;

CREATE TABLE IF NOT EXISTS notifications (
    notif_id            UUID PRIMARY KEY,
    event_code          TEXT NOT NULL,
    source_component    TEXT NOT NULL,
    severity            SMALLINT NOT NULL CHECK (severity IN (0, 1, 2, 3)),
    group_key           TEXT,
    bypass_quiet_hours  BOOLEAN NOT NULL DEFAULT FALSE,
    title_redacted      TEXT NOT NULL,
    body_md_redacted    TEXT NOT NULL,
    linked_entity_type  TEXT,
    linked_entity_id    TEXT,
    deep_link_path      TEXT,
    state               TEXT NOT NULL CHECK (state IN (
        'PENDING','COALESCING','DISPATCHED','ESCALATING',
        'ACKED','SUPPRESSED_QUIET','FAILED_EXHAUSTED'
    )),
    coalesced_count     INT NOT NULL DEFAULT 1 CHECK (coalesced_count >= 1),
    escalation_repeats  SMALLINT NOT NULL DEFAULT 0 CHECK (escalation_repeats >= 0),
    next_escalation_at  TIMESTAMPTZ,
    acked_at            TIMESTAMPTZ,
    acked_by            TEXT,
    emitted_at          TIMESTAMPTZ NOT NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_notifications_active_p0
    ON notifications (next_escalation_at ASC)
    WHERE severity = 0 AND state = 'ESCALATING';

CREATE INDEX IF NOT EXISTS idx_notifications_recent
    ON notifications (created_at DESC, severity ASC);

CREATE TABLE IF NOT EXISTS notification_deliveries (
    delivery_id     UUID PRIMARY KEY,
    notif_id        UUID NOT NULL REFERENCES notifications(notif_id) ON DELETE CASCADE,
    channel         TEXT NOT NULL CHECK (channel IN (
        'TELEGRAM','PWA_PUSH','NTFY','EMAIL_SMTP','DISCORD','SLACK','OUTBOUND_WEBHOOK'
    )),
    attempt         SMALLINT NOT NULL CHECK (attempt >= 1),
    is_failover     BOOLEAN NOT NULL DEFAULT FALSE,
    status          TEXT NOT NULL CHECK (status IN ('SENT','TIMEOUT','RATE_LIMITED','HTTP_ERROR','PERMANENT_FAIL')),
    provider_msg_id TEXT,
    latency_ms      INT NOT NULL CHECK (latency_ms >= 0),
    error_redacted  TEXT,
    sent_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_notif_deliveries_notif
    ON notification_deliveries (notif_id, sent_at DESC);

CREATE TABLE IF NOT EXISTS notification_routes (
    route_id           UUID PRIMARY KEY,
    severity           SMALLINT NOT NULL CHECK (severity IN (0, 1, 2, 3)),
    event_code_pattern TEXT NOT NULL DEFAULT '*',
    primary_channels   TEXT[] NOT NULL CHECK (array_length(primary_channels, 1) >= 1),
    backup_channels    TEXT[] NOT NULL DEFAULT '{}',
    enabled            BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (severity, event_code_pattern)
);

CREATE TABLE IF NOT EXISTS notification_nonces (
    nonce_id          UUID PRIMARY KEY,
    action_type       TEXT NOT NULL CHECK (action_type IN ('APPROVE','REJECT')),
    target_request_id UUID NOT NULL,
    hmac_digest       BYTEA NOT NULL,
    expires_at        TIMESTAMPTZ NOT NULL,
    consumed_at       TIMESTAMPTZ,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_notif_nonces_expiry
    ON notification_nonces (expires_at) WHERE consumed_at IS NULL;

CREATE TABLE IF NOT EXISTS notification_digest_buffer (
    buffer_id     UUID PRIMARY KEY,
    digest_bucket TEXT NOT NULL CHECK (digest_bucket IN ('MORNING_DEFERRED','WEEKLY_DIGEST')),
    notif_id      UUID NOT NULL REFERENCES notifications(notif_id) ON DELETE CASCADE,
    flushed_at    TIMESTAMPTZ,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
                "#,
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"
DROP TABLE IF EXISTS notification_digest_buffer;
DROP TABLE IF EXISTS notification_nonces;
DROP TABLE IF EXISTS notification_routes;
DROP TABLE IF EXISTS notification_deliveries;
DROP TABLE IF EXISTS notifications;
DROP TABLE IF EXISTS job_dlq;
DROP TABLE IF EXISTS job_dag_edges;
DROP TABLE IF EXISTS jobs;
DROP TABLE IF EXISTS job_dag_runs;
                "#,
            )
            .await?;
        Ok(())
    }
}
