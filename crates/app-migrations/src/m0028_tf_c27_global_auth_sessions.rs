//! m0028: C27 Global Auth, Sessions & Zero-Trust Perimeter schema (6 tables, < 2.0 MB/yr, RACE-31 singleton guard).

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
CREATE TABLE IF NOT EXISTS operator_accounts (
    operator_id         UUID PRIMARY KEY,
    singleton_guard     BOOLEAN NOT NULL DEFAULT TRUE CHECK (singleton_guard = TRUE) UNIQUE,
    username            TEXT NOT NULL UNIQUE CHECK (char_length(username) BETWEEN 3 AND 64),
    password_phc        TEXT NOT NULL,
    totp_secret_enc     BYTEA NOT NULL,
    totp_enabled        BOOLEAN NOT NULL DEFAULT TRUE,
    last_totp_step      BIGINT NOT NULL DEFAULT 0,
    idle_lock_minutes   INT NOT NULL DEFAULT 15 CHECK (idle_lock_minutes BETWEEN 1 AND 240),
    max_session_hours   INT NOT NULL DEFAULT 12 CHECK (max_session_hours BETWEEN 1 AND 24),
    failed_login_count  INT NOT NULL DEFAULT 0 CHECK (failed_login_count >= 0),
    locked_until        TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- ADR-C27-05: Bind existing ui_operator_preferences (including colorblind_palette) to operator_accounts
DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'fk_ui_operator_preferences_operator_account'
    ) THEN
        ALTER TABLE ui_operator_preferences
            ADD CONSTRAINT fk_ui_operator_preferences_operator_account
            FOREIGN KEY (operator_id) REFERENCES operator_accounts(operator_id)
            ON DELETE CASCADE NOT VALID;
    END IF;
END $$;

CREATE TABLE IF NOT EXISTS operator_passkeys (
    credential_id   BYTEA PRIMARY KEY,
    operator_id     UUID NOT NULL REFERENCES operator_accounts(operator_id) ON DELETE CASCADE,
    label           TEXT NOT NULL,
    cose_public_key BYTEA NOT NULL,
    sign_count      BIGINT NOT NULL DEFAULT 0 CHECK (sign_count >= 0),
    transports      TEXT[] NOT NULL DEFAULT ARRAY['internal'],
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_used_at    TIMESTAMPTZ
);

CREATE TABLE IF NOT EXISTS operator_sessions (
    session_id              UUID PRIMARY KEY,
    family_id               UUID NOT NULL,
    operator_id             UUID NOT NULL REFERENCES operator_accounts(operator_id) ON DELETE CASCADE,
    refresh_token_hash      BYTEA NOT NULL UNIQUE,
    prev_refresh_token_hash BYTEA,
    prev_token_grace_until  TIMESTAMPTZ,
    device_label            TEXT NOT NULL DEFAULT 'Unknown Browser',
    user_agent_short        TEXT NOT NULL DEFAULT '',
    ip_addr                 INET NOT NULL,
    is_locked               BOOLEAN NOT NULL DEFAULT FALSE,
    last_seen_at            TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at              TIMESTAMPTZ NOT NULL,
    revoked_at              TIMESTAMPTZ,
    revoke_reason           TEXT
);

CREATE INDEX IF NOT EXISTS idx_operator_sessions_family_id
    ON operator_sessions (family_id);
CREATE INDEX IF NOT EXISTS idx_operator_sessions_prev_hash
    ON operator_sessions (prev_refresh_token_hash)
    WHERE prev_refresh_token_hash IS NOT NULL;

CREATE TABLE IF NOT EXISTS operator_recovery_codes (
    code_id     UUID PRIMARY KEY,
    operator_id UUID NOT NULL REFERENCES operator_accounts(operator_id) ON DELETE CASCADE,
    code_phc    TEXT NOT NULL,
    used_at     TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS operator_api_keys (
    key_id       UUID PRIMARY KEY,
    operator_id  UUID NOT NULL REFERENCES operator_accounts(operator_id) ON DELETE CASCADE,
    label        TEXT NOT NULL,
    key_prefix   TEXT NOT NULL,
    key_hash     BYTEA NOT NULL UNIQUE,
    scopes       TEXT[] NOT NULL CHECK (
        cardinality(scopes) > 0
        AND scopes <@ ARRAY['read:overview','read:logs','read:metrics','read:portfolio','read:tax']
    ),
    expires_at   TIMESTAMPTZ,
    last_used_at TIMESTAMPTZ,
    revoked_at   TIMESTAMPTZ,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS auth_security_events (
    event_id        BIGSERIAL PRIMARY KEY,
    operator_id     UUID REFERENCES operator_accounts(operator_id) ON DELETE SET NULL,
    event_type      TEXT NOT NULL,
    ip_addr         INET,
    detail_redacted TEXT NOT NULL DEFAULT '',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_auth_security_events_created_at
    ON auth_security_events (created_at DESC);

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

GRANT SELECT, INSERT, UPDATE ON
    operator_accounts, operator_passkeys, operator_sessions, operator_recovery_codes, operator_api_keys
    TO tf_live_rw, tf_live_role;
GRANT SELECT, INSERT ON auth_security_events TO tf_live_rw, tf_live_role;
REVOKE UPDATE, DELETE ON auth_security_events FROM PUBLIC, tf_live_rw, tf_live_role, tf_paper_rw, tf_paper_role;

REVOKE ALL ON
    operator_accounts, operator_passkeys, operator_sessions,
    operator_recovery_codes, operator_api_keys, auth_security_events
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
ALTER TABLE ui_operator_preferences
    DROP CONSTRAINT IF EXISTS fk_ui_operator_preferences_operator_account;
DROP TABLE IF EXISTS auth_security_events;
DROP TABLE IF EXISTS operator_api_keys;
DROP TABLE IF EXISTS operator_recovery_codes;
DROP TABLE IF EXISTS operator_sessions;
DROP TABLE IF EXISTS operator_passkeys;
DROP TABLE IF EXISTS operator_accounts;
"#,
            )
            .await?;
        Ok(())
    }
}
