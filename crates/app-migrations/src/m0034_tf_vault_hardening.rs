//! m0034: OpenBao Secret Vault hardening (additive JSONB metadata columns for field masks,
//! version history, and non-secret metadata; snapshot pruned count; append-only immutability
//! trigger on `vault_lifecycle_events`; sequence grant for non-superuser live roles; and action index).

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
ALTER TABLE vault_secret_catalog_meta
    ADD COLUMN IF NOT EXISTS field_masks JSONB NOT NULL DEFAULT '{}'::jsonb;

ALTER TABLE vault_secret_catalog_meta
    ADD COLUMN IF NOT EXISTS version_history JSONB NOT NULL DEFAULT '[]'::jsonb;

ALTER TABLE vault_secret_catalog_meta
    ADD COLUMN IF NOT EXISTS non_secret_meta JSONB NOT NULL DEFAULT '{}'::jsonb;

ALTER TABLE vault_snapshot_runs
    ADD COLUMN IF NOT EXISTS pruned_count INT NOT NULL DEFAULT 0;

CREATE OR REPLACE FUNCTION tf_forbid_vault_lifecycle_events_mutation() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'vault_lifecycle_events is strictly append-only (vault immutable audit log)';
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_vault_lifecycle_events_immutable ON vault_lifecycle_events;
CREATE TRIGGER trg_vault_lifecycle_events_immutable
    BEFORE UPDATE OR DELETE ON vault_lifecycle_events
    FOR EACH ROW EXECUTE FUNCTION tf_forbid_vault_lifecycle_events_mutation();

GRANT USAGE, SELECT ON SEQUENCE vault_lifecycle_events_event_id_seq TO tf_live_rw, tf_live_role;

CREATE INDEX IF NOT EXISTS idx_vault_lifecycle_events_action_created
    ON vault_lifecycle_events (action, created_at DESC);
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
DROP INDEX IF EXISTS idx_vault_lifecycle_events_action_created;
DROP TRIGGER IF EXISTS trg_vault_lifecycle_events_immutable ON vault_lifecycle_events;
DROP FUNCTION IF EXISTS tf_forbid_vault_lifecycle_events_mutation();
ALTER TABLE vault_snapshot_runs DROP COLUMN IF EXISTS pruned_count;
ALTER TABLE vault_secret_catalog_meta DROP COLUMN IF EXISTS non_secret_meta;
ALTER TABLE vault_secret_catalog_meta DROP COLUMN IF EXISTS version_history;
ALTER TABLE vault_secret_catalog_meta DROP COLUMN IF EXISTS field_masks;
"#,
            )
            .await?;
        Ok(())
    }
}
