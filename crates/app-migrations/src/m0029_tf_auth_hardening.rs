//! m0029: Global Auth & Security hardening (additive columns, immutable audit trigger,
//! sequence & delete grants for non-superuser live roles, and targeted lookup indexes).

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
ALTER TABLE operator_accounts
    ADD COLUMN IF NOT EXISTS needs_totp_repair BOOLEAN NOT NULL DEFAULT FALSE;

ALTER TABLE operator_sessions
    ADD COLUMN IF NOT EXISTS auth_method TEXT NOT NULL DEFAULT 'password_totp';

CREATE OR REPLACE FUNCTION tf_forbid_auth_security_events_mutation() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'auth_security_events is strictly append-only (auth immutable audit log)';
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_auth_security_events_immutable ON auth_security_events;
CREATE TRIGGER trg_auth_security_events_immutable
    BEFORE UPDATE OR DELETE ON auth_security_events
    FOR EACH ROW EXECUTE FUNCTION tf_forbid_auth_security_events_mutation();

GRANT USAGE, SELECT ON SEQUENCE auth_security_events_event_id_seq TO tf_live_rw, tf_live_role;
GRANT DELETE ON operator_passkeys, operator_recovery_codes TO tf_live_rw, tf_live_role;

CREATE INDEX IF NOT EXISTS idx_auth_security_events_type_created
    ON auth_security_events (event_type, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_operator_sessions_operator_active
    ON operator_sessions (operator_id, revoked_at)
    WHERE revoked_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_operator_api_keys_operator
    ON operator_api_keys (operator_id, revoked_at);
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
DROP INDEX IF EXISTS idx_operator_api_keys_operator;
DROP INDEX IF EXISTS idx_operator_sessions_operator_active;
DROP INDEX IF EXISTS idx_auth_security_events_type_created;
DROP TRIGGER IF EXISTS trg_auth_security_events_immutable ON auth_security_events;
DROP FUNCTION IF EXISTS tf_forbid_auth_security_events_mutation();
ALTER TABLE operator_sessions DROP COLUMN IF EXISTS auth_method;
ALTER TABLE operator_accounts DROP COLUMN IF EXISTS needs_totp_repair;
"#,
            )
            .await?;
        Ok(())
    }
}
