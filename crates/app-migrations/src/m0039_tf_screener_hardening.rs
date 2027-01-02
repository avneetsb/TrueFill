//! m0039: Dynamic Universe Screener hardening — additive weight/swap JSONB columns on
//! `screener_tier_budgets`, UI display/disk/approval-lock metadata on `active_universe_members`,
//! targeted manual-exclude index, and guarded least-privilege RBAC tightening (0 new tables).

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
ALTER TABLE screener_tier_budgets
    ADD COLUMN IF NOT EXISTS weights_json JSONB NOT NULL DEFAULT '{"liquidity_bps":3500,"volatility_bps":2500,"tight_spreads_bps":2000,"clean_trend_bps":2000}'::jsonb;

ALTER TABLE screener_tier_budgets
    ADD COLUMN IF NOT EXISTS swap_decisions_json JSONB NOT NULL DEFAULT '{}'::jsonb;

ALTER TABLE active_universe_members
    ADD COLUMN IF NOT EXISTS canonical_id TEXT;

ALTER TABLE active_universe_members
    ADD COLUMN IF NOT EXISTS broker_segment TEXT;

ALTER TABLE active_universe_members
    ADD COLUMN IF NOT EXISTS five_yr_bytes BIGINT NOT NULL DEFAULT 0 CHECK (five_yr_bytes >= 0);

ALTER TABLE active_universe_members
    ADD COLUMN IF NOT EXISTS pending_approval_lock BOOLEAN NOT NULL DEFAULT FALSE;

CREATE INDEX IF NOT EXISTS idx_active_universe_manual_excluded
    ON active_universe_members (manual_excluded)
    WHERE manual_excluded = TRUE;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_role') THEN
        GRANT SELECT, INSERT, UPDATE, DELETE ON active_universe_members TO tf_live_role;
        GRANT SELECT, INSERT, UPDATE ON screener_runs, screener_scores, screener_tier_budgets TO tf_live_role;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_rw') THEN
        GRANT SELECT, INSERT, UPDATE, DELETE ON active_universe_members TO tf_live_rw;
        GRANT SELECT, INSERT, UPDATE ON screener_runs, screener_scores, screener_tier_budgets TO tf_live_rw;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_autofactory_role') THEN
        REVOKE INSERT, UPDATE, DELETE ON screener_runs, screener_scores, active_universe_members,
            screener_tier_budgets, host_runtime_profiles, host_session_locks FROM tf_autofactory_role;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_autofactory_ro') THEN
        REVOKE INSERT, UPDATE, DELETE ON screener_runs, screener_scores, active_universe_members,
            screener_tier_budgets, host_runtime_profiles, host_session_locks FROM tf_autofactory_ro;
    END IF;
END
$$;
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
DROP INDEX IF EXISTS idx_active_universe_manual_excluded;
ALTER TABLE active_universe_members DROP COLUMN IF EXISTS pending_approval_lock;
ALTER TABLE active_universe_members DROP COLUMN IF EXISTS five_yr_bytes;
ALTER TABLE active_universe_members DROP COLUMN IF EXISTS broker_segment;
ALTER TABLE active_universe_members DROP COLUMN IF EXISTS canonical_id;
ALTER TABLE screener_tier_budgets DROP COLUMN IF EXISTS swap_decisions_json;
ALTER TABLE screener_tier_budgets DROP COLUMN IF EXISTS weights_json;
"#,
            )
            .await?;
        Ok(())
    }
}
