#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p5-f2-t01`: Verify `m0026` C25 secret vault non-secret metadata migration, 5-domain catalog
//! pre-seed, append-only `vault_lifecycle_events`, zero secret columns, and `tf_autofactory_ro` denial.

const M0026_SRC: &str = include_str!("../src/m0026_tf_c25_vault_manager.rs");

#[test]
fn m0026_c25_vault_metadata_schema_rbac_and_down_order_verified() {
    let up = M0026_SRC.split("async fn down(").next().unwrap_or("");
    for required in [
        "CREATE TABLE IF NOT EXISTS vault_secret_catalog_meta",
        "CHECK (domain IN ('broker', 'alerting', 'backup', 'internal', 'tls'))",
        "openbao_path           TEXT NOT NULL UNIQUE",
        "masked_preview         TEXT NOT NULL DEFAULT ''",
        "fingerprint_hmac       TEXT NOT NULL DEFAULT ''",
        "CREATE TABLE IF NOT EXISTS vault_lifecycle_events",
        "CREATE TABLE IF NOT EXISTS vault_snapshot_runs",
        "cipher_algo    TEXT NOT NULL DEFAULT 'xchacha20poly1305'",
        "('broker_dhan',",
        "('broker_zerodha',",
        "('broker_fyers',",
        "('alert_telegram',",
        "('alert_smtp',",
        "('backup_rclone',",
        "('internal_auth_signing',",
        "('tls_transit_signer',",
        "REVOKE UPDATE, DELETE ON vault_lifecycle_events",
        "GRANT SELECT ON vault_secret_catalog_meta TO tf_paper_rw",
        "FROM tf_autofactory_ro, tf_autofactory_role, tf_research_ro",
    ] {
        assert!(
            up.contains(required),
            "missing m0026 DDL fragment: {required}"
        );
    }

    // Ensure zero plaintext secret columns exist in m0026
    for forbidden in [
        "secret_value",
        "api_secret",
        "access_token",
        "totp_seed",
        "private_key",
    ] {
        assert!(
            !up.to_ascii_lowercase().contains(forbidden),
            "forbidden secret column `{forbidden}` found in m0026"
        );
    }

    let down = M0026_SRC.split("async fn down(").nth(1).unwrap_or("");
    let snap_pos = down
        .find("DROP TABLE IF EXISTS vault_snapshot_runs;")
        .unwrap();
    let ev_pos = down
        .find("DROP TABLE IF EXISTS vault_lifecycle_events;")
        .unwrap();
    let meta_pos = down
        .find("DROP TABLE IF EXISTS vault_secret_catalog_meta;")
        .unwrap();
    assert!(snap_pos < meta_pos && ev_pos < meta_pos);
}
