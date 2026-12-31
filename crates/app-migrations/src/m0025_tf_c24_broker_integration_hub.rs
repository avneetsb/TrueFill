//! m0025: C24 Broker Integration Hub & Auth Console schema (12 additive non-secret columns on
//! `broker_accounts` + 4 metadata/audit tables, < 3.0 MB/yr, zero plaintext credentials).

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
-- 12 additive non-secret columns on m0008 broker_accounts (safe defaults, zero breaking changes)
ALTER TABLE broker_accounts
    ADD COLUMN IF NOT EXISTS provider_slug          TEXT NOT NULL DEFAULT 'dhan',
    ADD COLUMN IF NOT EXISTS display_name           TEXT NOT NULL DEFAULT 'TrueFill Broker',
    ADD COLUMN IF NOT EXISTS execution_mode         TEXT NOT NULL DEFAULT 'PAPER'
        CHECK (execution_mode IN ('PAPER', 'LIVE_DISABLED', 'LIVE_ARMED')),
    ADD COLUMN IF NOT EXISTS vault_kv_version       INT NOT NULL DEFAULT 0 CHECK (vault_kv_version >= 0),
    ADD COLUMN IF NOT EXISTS credentials_masked_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS client_id_masked       TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS token_issued_at        TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS token_expires_at       TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS auth_state             TEXT NOT NULL DEFAULT 'UNCONFIGURED',
    ADD COLUMN IF NOT EXISTS last_probe_status      TEXT NOT NULL DEFAULT 'UNKNOWN',
    ADD COLUMN IF NOT EXISTS last_probe_at          TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS static_ip_verified     BOOLEAN NOT NULL DEFAULT FALSE;

-- 1. Short-lived 300s single-use CSRF/PKCE OAuth states (never stores plaintext state or tokens)
CREATE TABLE IF NOT EXISTS broker_oauth_states (
    state_sha256        BYTEA PRIMARY KEY,
    broker_account_id   UUID NOT NULL REFERENCES broker_accounts(broker_account_id) ON DELETE CASCADE,
    pkce_verifier_enc   BYTEA NOT NULL,
    operator_session_id UUID NOT NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at          TIMESTAMPTZ NOT NULL,
    consumed_at         TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_broker_oauth_states_expires
    ON broker_oauth_states (expires_at);

-- 2. Historical strictly read-only 8-point broker capability probes
CREATE TABLE IF NOT EXISTS broker_capability_probes (
    probe_id          UUID PRIMARY KEY,
    broker_account_id UUID NOT NULL REFERENCES broker_accounts(broker_account_id) ON DELETE CASCADE,
    overall_status    TEXT NOT NULL CHECK (overall_status IN ('PASS', 'WARN', 'FAIL')),
    checks_json       JSONB NOT NULL DEFAULT '[]'::jsonb,
    latency_ms        INT NOT NULL DEFAULT 0 CHECK (latency_ms >= 0),
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_broker_capability_probes_acct_created
    ON broker_capability_probes (broker_account_id, created_at DESC);

-- 3. Dual-source SEBI static egress IPv4 consensus checks (HG-02)
CREATE TABLE IF NOT EXISTS broker_egress_ip_checks (
    check_id           UUID PRIMARY KEY,
    observed_ipv4      INET NOT NULL,
    expected_sebi_ipv4 INET NOT NULL,
    source_a_ip        INET NOT NULL,
    source_b_ip        INET NOT NULL,
    is_match           BOOLEAN NOT NULL DEFAULT FALSE,
    checked_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_broker_egress_ip_checks_time
    ON broker_egress_ip_checks (checked_at DESC);

-- 4. Append-only redacted broker auth & credential lifecycle audit log
CREATE TABLE IF NOT EXISTS broker_auth_audit_events (
    event_id          BIGSERIAL PRIMARY KEY,
    broker_account_id UUID REFERENCES broker_accounts(broker_account_id) ON DELETE SET NULL,
    action            TEXT NOT NULL,
    actor_session_id  UUID,
    result_code       TEXT NOT NULL,
    detail_redacted   TEXT NOT NULL DEFAULT '',
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_broker_auth_audit_events_created
    ON broker_auth_audit_events (created_at DESC);

-- Least-privilege 4-role RBAC (idempotent Phase 5 role aliases + m0020 roles)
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

GRANT SELECT, INSERT, UPDATE, DELETE ON broker_oauth_states, broker_capability_probes, broker_egress_ip_checks
    TO tf_live_rw, tf_live_role;
GRANT SELECT, INSERT ON broker_auth_audit_events TO tf_live_rw, tf_live_role;
REVOKE UPDATE, DELETE ON broker_auth_audit_events FROM tf_live_rw, tf_live_role, tf_paper_rw, tf_paper_role;
GRANT SELECT ON broker_capability_probes, broker_egress_ip_checks TO tf_paper_rw, tf_paper_role;

REVOKE ALL ON broker_oauth_states, broker_capability_probes, broker_egress_ip_checks, broker_auth_audit_events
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
DROP TABLE IF EXISTS broker_auth_audit_events;
DROP TABLE IF EXISTS broker_egress_ip_checks;
DROP TABLE IF EXISTS broker_capability_probes;
DROP TABLE IF EXISTS broker_oauth_states;

ALTER TABLE broker_accounts
    DROP COLUMN IF EXISTS static_ip_verified,
    DROP COLUMN IF EXISTS last_probe_at,
    DROP COLUMN IF EXISTS last_probe_status,
    DROP COLUMN IF EXISTS auth_state,
    DROP COLUMN IF EXISTS token_expires_at,
    DROP COLUMN IF EXISTS token_issued_at,
    DROP COLUMN IF EXISTS client_id_masked,
    DROP COLUMN IF EXISTS credentials_masked_json,
    DROP COLUMN IF EXISTS vault_kv_version,
    DROP COLUMN IF EXISTS execution_mode,
    DROP COLUMN IF EXISTS display_name,
    DROP COLUMN IF EXISTS provider_slug;
"#,
            )
            .await?;
        Ok(())
    }
}
