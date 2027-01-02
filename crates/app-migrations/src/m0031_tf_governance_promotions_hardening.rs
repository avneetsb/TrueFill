//! m0031: Live Promotions hardening (singleton promotion rules, zero-overlap broker
//! migrations table, additive UI display columns, append-only immutability triggers, indexes,
//! and strict least-privilege RBAC grants/revokes).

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
ALTER TABLE strategy_broker_deployments
    ADD COLUMN IF NOT EXISTS strategy_name TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS symbol TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS max_lots INTEGER NOT NULL DEFAULT 1 CHECK (max_lots >= 1),
    ADD COLUMN IF NOT EXISTS open_positions_count INTEGER NOT NULL DEFAULT 0 CHECK (open_positions_count >= 0),
    ADD COLUMN IF NOT EXISTS pnl_30d_paise BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS live_trading_days INTEGER NOT NULL DEFAULT 0 CHECK (live_trading_days >= 0),
    ADD COLUMN IF NOT EXISTS pending_resize_json JSONB NOT NULL DEFAULT '{}'::jsonb;

ALTER TABLE promotion_dossiers
    ADD COLUMN IF NOT EXISTS strategy_name TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS expires_at TIMESTAMPTZ NOT NULL DEFAULT (now() + interval '7 days');

CREATE TABLE IF NOT EXISTS governance_promotion_rules (
    singleton_id                 SMALLINT PRIMARY KEY DEFAULT 1 CHECK (singleton_id = 1),
    min_practice_days            SMALLINT NOT NULL DEFAULT 10 CHECK (min_practice_days BETWEEN 5 AND 90),
    min_completed_trades         INTEGER NOT NULL DEFAULT 30 CHECK (min_completed_trades BETWEEN 10 AND 1000),
    max_drawdown_bps             INTEGER NOT NULL DEFAULT 800 CHECK (max_drawdown_bps BETWEEN 100 AND 2500),
    max_slippage_drift_bps       INTEGER NOT NULL DEFAULT 2500 CHECK (max_slippage_drift_bps BETWEEN 500 AND 10000),
    max_win_rate_drift_bps       INTEGER NOT NULL DEFAULT 800 CHECK (max_win_rate_drift_bps BETWEEN 100 AND 2500),
    max_portfolio_corr_bps       INTEGER NOT NULL DEFAULT 6500 CHECK (max_portfolio_corr_bps BETWEEN 1000 AND 9500),
    min_cash_headroom_bps        INTEGER NOT NULL DEFAULT 2000 CHECK (min_cash_headroom_bps BETWEEN 500 AND 8000),
    min_cash_buffer_multiple_bps INTEGER NOT NULL DEFAULT 25000 CHECK (min_cash_buffer_multiple_bps BETWEEN 15000 AND 50000),
    watchlist_auto_halve_dip_bps INTEGER NOT NULL DEFAULT 600 CHECK (watchlist_auto_halve_dip_bps BETWEEN 200 AND 2000),
    retirement_cooldown_days     INTEGER NOT NULL DEFAULT 180 CHECK (retirement_cooldown_days BETWEEN 14 AND 3650),
    updated_at                   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by                   TEXT NOT NULL DEFAULT 'system_bootstrap'
);

INSERT INTO governance_promotion_rules (singleton_id, updated_by)
VALUES (1, 'system_bootstrap')
ON CONFLICT (singleton_id) DO NOTHING;

CREATE TABLE IF NOT EXISTS governance_broker_migrations (
    migration_id          UUID PRIMARY KEY,
    strategy_id           UUID NOT NULL,
    strategy_name         TEXT NOT NULL DEFAULT '',
    old_broker_id         SMALLINT NOT NULL CHECK (old_broker_id IN (1, 2, 3)),
    old_broker_account_id TEXT NOT NULL,
    new_broker_id         SMALLINT NOT NULL CHECK (new_broker_id IN (1, 2, 3)),
    new_broker_account_id TEXT NOT NULL,
    c_global_paise        BIGINT NOT NULL CHECK (c_global_paise > 0),
    old_used_paise        BIGINT NOT NULL CHECK (old_used_paise >= 0),
    new_cap_paise         BIGINT NOT NULL DEFAULT 0 CHECK (new_cap_paise >= 0),
    new_used_paise        BIGINT NOT NULL DEFAULT 0 CHECK (new_used_paise >= 0),
    status                TEXT NOT NULL CHECK (status IN ('ACTIVE','COMPLETED','CANCELLED')),
    artifact_hashes_json  JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at          TIMESTAMPTZ,
    CHECK (old_broker_account_id <> new_broker_account_id),
    CHECK (old_used_paise + new_cap_paise <= c_global_paise)
);

CREATE OR REPLACE FUNCTION tf_forbid_governance_immutable_mutation() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'governance table % is strictly append-only (tamper protection)', TG_TABLE_NAME;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_promotion_certificates_immutable ON promotion_certificates;
CREATE TRIGGER trg_promotion_certificates_immutable
    BEFORE UPDATE OR DELETE ON promotion_certificates
    FOR EACH ROW EXECUTE FUNCTION tf_forbid_governance_immutable_mutation();

DROP TRIGGER IF EXISTS trg_cert_revocations_immutable ON cert_revocations;
CREATE TRIGGER trg_cert_revocations_immutable
    BEFORE UPDATE OR DELETE ON cert_revocations
    FOR EACH ROW EXECUTE FUNCTION tf_forbid_governance_immutable_mutation();

DROP TRIGGER IF EXISTS trg_retirement_postmortems_immutable ON retirement_postmortems;
CREATE TRIGGER trg_retirement_postmortems_immutable
    BEFORE UPDATE OR DELETE ON retirement_postmortems
    FOR EACH ROW EXECUTE FUNCTION tf_forbid_governance_immutable_mutation();

CREATE INDEX IF NOT EXISTS idx_promotion_dossiers_status_created
    ON promotion_dossiers (status, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_promotion_certs_strat_acct_exp
    ON promotion_certificates (strategy_id, broker_account_id, expires_at_ns DESC);
CREATE INDEX IF NOT EXISTS idx_deployments_stage
    ON strategy_broker_deployments (stage);
CREATE INDEX IF NOT EXISTS idx_retirement_postmortems_sealed
    ON retirement_postmortems (sealed_at DESC);
CREATE INDEX IF NOT EXISTS idx_broker_migrations_status
    ON governance_broker_migrations (status, created_at DESC);

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_role') THEN
        GRANT SELECT, INSERT, UPDATE ON governance_promotion_rules, governance_broker_migrations TO tf_live_role;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_rw') THEN
        GRANT SELECT, INSERT, UPDATE ON governance_promotion_rules, governance_broker_migrations TO tf_live_rw;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_autofactory_role') THEN
        REVOKE ALL ON governance_promotion_rules, governance_broker_migrations, promotion_certificates, cert_revocations, retirement_postmortems FROM tf_autofactory_role;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_autofactory_ro') THEN
        REVOKE ALL ON governance_promotion_rules, governance_broker_migrations, promotion_certificates, cert_revocations, retirement_postmortems FROM tf_autofactory_ro;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_paper_role') THEN
        REVOKE ALL ON governance_promotion_rules, governance_broker_migrations, promotion_certificates, cert_revocations, retirement_postmortems FROM tf_paper_role;
    END IF;
END $$;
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
DROP INDEX IF EXISTS idx_broker_migrations_status;
DROP INDEX IF EXISTS idx_retirement_postmortems_sealed;
DROP INDEX IF EXISTS idx_deployments_stage;
DROP INDEX IF EXISTS idx_promotion_certs_strat_acct_exp;
DROP INDEX IF EXISTS idx_promotion_dossiers_status_created;

DROP TRIGGER IF EXISTS trg_retirement_postmortems_immutable ON retirement_postmortems;
DROP TRIGGER IF EXISTS trg_cert_revocations_immutable ON cert_revocations;
DROP TRIGGER IF EXISTS trg_promotion_certificates_immutable ON promotion_certificates;
DROP FUNCTION IF EXISTS tf_forbid_governance_immutable_mutation();

DROP TABLE IF EXISTS governance_broker_migrations;
DROP TABLE IF EXISTS governance_promotion_rules;

ALTER TABLE promotion_dossiers
    DROP COLUMN IF EXISTS expires_at,
    DROP COLUMN IF EXISTS strategy_name;

ALTER TABLE strategy_broker_deployments
    DROP COLUMN IF EXISTS pending_resize_json,
    DROP COLUMN IF EXISTS live_trading_days,
    DROP COLUMN IF EXISTS pnl_30d_paise,
    DROP COLUMN IF EXISTS open_positions_count,
    DROP COLUMN IF EXISTS max_lots,
    DROP COLUMN IF EXISTS symbol,
    DROP COLUMN IF EXISTS strategy_name;
                "#,
            )
            .await?;
        Ok(())
    }
}
