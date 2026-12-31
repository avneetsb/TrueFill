//! m0027: C26 Unified Observability, Logs & Monitoring Console metadata schema
//! (3 metadata-only tables, < 2.0 MB/yr, ZERO raw log lines or raw timeseries stored in PostgreSQL).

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
-- 1. Operator saved log/metric filter views
CREATE TABLE IF NOT EXISTS monitor_saved_views (
    view_id     UUID PRIMARY KEY,
    title       TEXT NOT NULL CHECK (char_length(title) BETWEEN 1 AND 120),
    filter_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 2. Operator incident investigation bookmarks (log filter, trace_id, or metric window)
CREATE TABLE IF NOT EXISTS monitor_incident_bookmarks (
    bookmark_id UUID PRIMARY KEY,
    kind        TEXT NOT NULL CHECK (kind IN ('log_filter', 'trace_id', 'metric_window')),
    title       TEXT NOT NULL CHECK (char_length(title) BETWEEN 1 AND 160),
    query_json  JSONB NOT NULL DEFAULT '{}'::jsonb,
    note        TEXT NOT NULL DEFAULT '',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_monitor_incident_bookmarks_created
    ON monitor_incident_bookmarks (created_at DESC);

-- 3. Permanent <= 1.28 GB (1,374,389,534 B) observability disk budget audit ledger
CREATE TABLE IF NOT EXISTS monitor_storage_audits (
    audit_id           BIGSERIAL PRIMARY KEY,
    prometheus_bytes   BIGINT NOT NULL DEFAULT 0 CHECK (prometheus_bytes >= 0),
    nats_tf_logs_bytes BIGINT NOT NULL DEFAULT 0 CHECK (nats_tf_logs_bytes >= 0),
    zstd_archive_bytes BIGINT NOT NULL DEFAULT 0 CHECK (zstd_archive_bytes >= 0),
    tempo_bytes        BIGINT NOT NULL DEFAULT 0 CHECK (tempo_bytes >= 0),
    total_bytes        BIGINT NOT NULL DEFAULT 0 CHECK (total_bytes >= 0),
    cap_bytes          BIGINT NOT NULL DEFAULT 1374389534 CHECK (cap_bytes > 0),
    within_cap         BOOLEAN NOT NULL DEFAULT TRUE,
    audited_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_monitor_storage_audits_audited
    ON monitor_storage_audits (audited_at DESC);

-- Least-privilege 4-role RBAC
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_rw') THEN
        CREATE ROLE tf_live_rw NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_paper_rw') THEN
        CREATE ROLE tf_paper_rw NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_autofactory_ro') THEN
        CREATE ROLE tf_autofactory_ro NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_research_ro') THEN
        CREATE ROLE tf_research_ro NOLOGIN;
    END IF;
END $$;

GRANT SELECT, INSERT, UPDATE, DELETE
    ON monitor_saved_views, monitor_incident_bookmarks, monitor_storage_audits
    TO tf_live_rw, tf_live_role;
GRANT SELECT ON monitor_saved_views, monitor_incident_bookmarks, monitor_storage_audits
    TO tf_paper_rw, tf_paper_role;
REVOKE ALL ON monitor_saved_views, monitor_incident_bookmarks, monitor_storage_audits
    FROM tf_autofactory_ro, tf_autofactory_role, tf_research_ro;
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
DROP TABLE IF EXISTS monitor_storage_audits;
DROP TABLE IF EXISTS monitor_incident_bookmarks;
DROP TABLE IF EXISTS monitor_saved_views;
"#,
            )
            .await?;
        Ok(())
    }
}
