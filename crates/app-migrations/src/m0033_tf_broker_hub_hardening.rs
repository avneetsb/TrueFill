//! m0033: Broker Integration Hub operational hardening (additive non-secret columns on
//! `broker_accounts` and `broker_capability_probes`, expanded `vault_secret_path` check
//! allowing canonical `secret/truefill/brokers/%`, immutable append-only trigger on
//! `broker_auth_audit_events`, sequence/table grants, and targeted lookup indexes).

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
-- 1. Additive non-secret operational telemetry columns on broker_accounts (zero plaintext secrets)
ALTER TABLE broker_accounts
    ADD COLUMN IF NOT EXISTS available_cash_paise    BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS collateral_margin_paise BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS funds_updated_at        TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS symbols_synced_count    INT NOT NULL DEFAULT 0 CHECK (symbols_synced_count >= 0),
    ADD COLUMN IF NOT EXISTS symbols_synced_at       TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS last_latency_ms         INT NOT NULL DEFAULT 0 CHECK (last_latency_ms >= 0),
    ADD COLUMN IF NOT EXISTS rate_limit_used_pct     SMALLINT NOT NULL DEFAULT 0 CHECK (rate_limit_used_pct BETWEEN 0 AND 100),
    ADD COLUMN IF NOT EXISTS rate_limit_strikes      SMALLINT NOT NULL DEFAULT 0 CHECK (rate_limit_strikes >= 0),
    ADD COLUMN IF NOT EXISTS backfill_paused         BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS capabilities_json       JSONB NOT NULL DEFAULT '{}'::jsonb;

-- 2. Additive non-secret funds & segment snapshots on broker_capability_probes
ALTER TABLE broker_capability_probes
    ADD COLUMN IF NOT EXISTS available_cash_paise    BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS collateral_margin_paise BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS verified_segments       JSONB NOT NULL DEFAULT '[]'::jsonb;

-- 3. Safely expand vault_secret_path CHECK to accept both legacy broker/brokers and canonical brokers paths
DO $$
DECLARE
    c_name TEXT;
BEGIN
    FOR c_name IN
        SELECT conname
        FROM pg_constraint
        WHERE conrelid = 'broker_accounts'::regclass
          AND contype = 'c'
          AND pg_get_constraintdef(oid) LIKE '%vault_secret_path%'
    LOOP
        EXECUTE format('ALTER TABLE broker_accounts DROP CONSTRAINT IF EXISTS %I', c_name);
    END LOOP;
    ALTER TABLE broker_accounts
        ADD CONSTRAINT broker_accounts_vault_secret_path_chk
        CHECK (
            vault_secret_path LIKE 'secret/truefill/broker/brokers/%'
            OR vault_secret_path LIKE 'secret/truefill/brokers/%'
        );
END $$;

-- 4. Immutable append-only trigger on broker_auth_audit_events (matches m0029 auth pattern)
CREATE OR REPLACE FUNCTION tf_forbid_broker_auth_audit_mutation() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'broker_auth_audit_events is strictly append-only (broker hub immutable audit log)';
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_broker_auth_audit_events_immutable ON broker_auth_audit_events;
CREATE TRIGGER trg_broker_auth_audit_events_immutable
    BEFORE UPDATE OR DELETE ON broker_auth_audit_events
    FOR EACH ROW EXECUTE FUNCTION tf_forbid_broker_auth_audit_mutation();

-- 5. Least-privilege grants for non-superuser live roles
GRANT USAGE, SELECT ON SEQUENCE broker_auth_audit_events_event_id_seq TO tf_live_rw, tf_live_role;
GRANT SELECT, INSERT, UPDATE ON broker_accounts TO tf_live_rw, tf_live_role;

-- 6. Targeted indexes for slug lookups and per-broker audit timelines
CREATE UNIQUE INDEX IF NOT EXISTS idx_broker_accounts_provider_slug
    ON broker_accounts (provider_slug)
    WHERE provider_slug IN ('dhan', 'zerodha', 'fyers');

CREATE INDEX IF NOT EXISTS idx_broker_auth_audit_events_acct_created
    ON broker_auth_audit_events (broker_account_id, created_at DESC);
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
DROP INDEX IF EXISTS idx_broker_auth_audit_events_acct_created;
DROP INDEX IF EXISTS idx_broker_accounts_provider_slug;

DROP TRIGGER IF EXISTS trg_broker_auth_audit_events_immutable ON broker_auth_audit_events;
DROP FUNCTION IF EXISTS tf_forbid_broker_auth_audit_mutation();

ALTER TABLE broker_accounts
    DROP CONSTRAINT IF EXISTS broker_accounts_vault_secret_path_chk;

ALTER TABLE broker_capability_probes
    DROP COLUMN IF EXISTS verified_segments,
    DROP COLUMN IF EXISTS collateral_margin_paise,
    DROP COLUMN IF EXISTS available_cash_paise;

ALTER TABLE broker_accounts
    DROP COLUMN IF EXISTS capabilities_json,
    DROP COLUMN IF EXISTS backfill_paused,
    DROP COLUMN IF EXISTS rate_limit_strikes,
    DROP COLUMN IF EXISTS rate_limit_used_pct,
    DROP COLUMN IF EXISTS last_latency_ms,
    DROP COLUMN IF EXISTS symbols_synced_at,
    DROP COLUMN IF EXISTS symbols_synced_count,
    DROP COLUMN IF EXISTS funds_updated_at,
    DROP COLUMN IF EXISTS collateral_margin_paise,
    DROP COLUMN IF EXISTS available_cash_paise;
"#,
            )
            .await?;
        Ok(())
    }
}
