#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p5-f3-t01`: Verify `m0025` C24 broker integration hub migration (12 additive non-secret
//! columns on `broker_accounts`, 4 metadata tables, append-only audit log, zero secret columns,
//! `tf_autofactory_ro` denial, and clean `down()` rollback).

const M0025_SRC: &str = include_str!("../src/m0025_tf_c24_broker_integration_hub.rs");

#[test]
fn m0025_c24_broker_hub_schema_rbac_and_down_order_verified() {
    let up = M0025_SRC.split("async fn down(").next().unwrap_or("");
    for required in [
        "ALTER TABLE broker_accounts",
        "provider_slug",
        "display_name",
        "execution_mode",
        "vault_kv_version",
        "credentials_masked_json",
        "client_id_masked",
        "token_issued_at",
        "token_expires_at",
        "auth_state",
        "last_probe_status",
        "last_probe_at",
        "static_ip_verified",
        "CREATE TABLE IF NOT EXISTS broker_oauth_states",
        "state_sha256",
        "pkce_verifier_enc",
        "CREATE TABLE IF NOT EXISTS broker_capability_probes",
        "CREATE TABLE IF NOT EXISTS broker_egress_ip_checks",
        "CREATE TABLE IF NOT EXISTS broker_auth_audit_events",
        "REVOKE UPDATE, DELETE ON broker_auth_audit_events",
        "FROM tf_autofactory_ro, tf_autofactory_role, tf_research_ro",
    ] {
        assert!(
            up.contains(required),
            "missing m0025 DDL fragment: {required}"
        );
    }

    // Zero plaintext credential, TOTP seed, or access token columns in m0025
    for forbidden in [
        "access_token",
        "api_secret",
        "totp_seed",
        "totp_secret",
        "plaintext_secret",
        "password",
    ] {
        assert!(
            !up.to_ascii_lowercase().contains(forbidden),
            "forbidden secret column `{forbidden}` found in m0025"
        );
    }

    // Zero destructive DDL above down()
    assert!(!up.contains("DROP TABLE") && !up.contains("TRUNCATE "));

    let down = M0025_SRC.split("async fn down(").nth(1).unwrap_or("");
    let audit_pos = down
        .find("DROP TABLE IF EXISTS broker_auth_audit_events;")
        .unwrap();
    let oauth_pos = down
        .find("DROP TABLE IF EXISTS broker_oauth_states;")
        .unwrap();
    let alter_pos = down.find("ALTER TABLE broker_accounts").unwrap();
    assert!(audit_pos < alter_pos && oauth_pos < alter_pos);
}
