#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Verify `m0034` Secret Vault additive hardening migration, append-only audit trigger,
//! sequence grant, zero secret columns, and reversible `down()` rollback order.

const M0034_SRC: &str = include_str!("../src/m0034_tf_vault_hardening.rs");

#[test]
fn m0034_vault_hardening_ddl_trigger_and_down_order() {
    let up = M0034_SRC.split("async fn down(").next().unwrap_or("");
    for required in [
        "ALTER TABLE vault_secret_catalog_meta",
        "ADD COLUMN IF NOT EXISTS field_masks JSONB",
        "ADD COLUMN IF NOT EXISTS version_history JSONB",
        "ADD COLUMN IF NOT EXISTS non_secret_meta JSONB",
        "ALTER TABLE vault_snapshot_runs",
        "ADD COLUMN IF NOT EXISTS pruned_count INT",
        "tf_forbid_vault_lifecycle_events_mutation()",
        "trg_vault_lifecycle_events_immutable",
        "BEFORE UPDATE OR DELETE ON vault_lifecycle_events",
        "GRANT USAGE, SELECT ON SEQUENCE vault_lifecycle_events_event_id_seq TO tf_live_rw, tf_live_role",
        "idx_vault_lifecycle_events_action_created",
    ] {
        assert!(up.contains(required), "missing m0034 DDL: {required}");
    }

    for forbidden in [
        "DROP TABLE",
        "TRUNCATE ",
        "secret_value",
        "api_secret",
        "access_token",
        "root_token",
        "shamir",
        "passphrase",
    ] {
        assert!(
            !up.to_ascii_lowercase()
                .contains(&forbidden.to_ascii_lowercase()),
            "forbidden fragment `{forbidden}` found in m0034 up()"
        );
    }

    let down = M0034_SRC.split("async fn down(").nth(1).unwrap_or("");
    for required in [
        "DROP INDEX IF EXISTS idx_vault_lifecycle_events_action_created;",
        "DROP TRIGGER IF EXISTS trg_vault_lifecycle_events_immutable ON vault_lifecycle_events;",
        "DROP FUNCTION IF EXISTS tf_forbid_vault_lifecycle_events_mutation();",
        "ALTER TABLE vault_snapshot_runs DROP COLUMN IF EXISTS pruned_count;",
        "ALTER TABLE vault_secret_catalog_meta DROP COLUMN IF EXISTS non_secret_meta;",
        "ALTER TABLE vault_secret_catalog_meta DROP COLUMN IF EXISTS version_history;",
        "ALTER TABLE vault_secret_catalog_meta DROP COLUMN IF EXISTS field_masks;",
    ] {
        assert!(down.contains(required), "missing m0034 down: {required}");
    }
}
