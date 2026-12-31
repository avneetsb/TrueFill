#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p5-f1-t01`: Verify `m0028` C27 global auth migration: 6 tables, `RACE-31` singleton owner
//! guard, `ADR-C27-05` `ui_operator_preferences` FK binding, read-only API key scope CHECK,
//! append-only `auth_security_events`, and `tf_autofactory_ro` / `tf_research_ro` REVOKE ALL.

const M0028_SRC: &str = include_str!("../src/m0028_tf_c27_global_auth_sessions.rs");

#[test]
fn m0028_c27_global_auth_schema_singleton_scopes_and_rbac_verified() {
    let up = M0028_SRC.split("async fn down(").next().unwrap_or("");
    for required in [
        "CREATE TABLE IF NOT EXISTS operator_accounts",
        "singleton_guard     BOOLEAN NOT NULL DEFAULT TRUE CHECK (singleton_guard = TRUE) UNIQUE",
        "totp_secret_enc     BYTEA NOT NULL",
        "last_totp_step      BIGINT NOT NULL DEFAULT 0",
        "fk_ui_operator_preferences_operator_account",
        "CREATE TABLE IF NOT EXISTS operator_passkeys",
        "CREATE TABLE IF NOT EXISTS operator_sessions",
        "prev_refresh_token_hash BYTEA",
        "prev_token_grace_until  TIMESTAMPTZ",
        "CREATE TABLE IF NOT EXISTS operator_recovery_codes",
        "CREATE TABLE IF NOT EXISTS operator_api_keys",
        "scopes <@ ARRAY['read:overview','read:logs','read:metrics','read:portfolio','read:tax']",
        "CREATE TABLE IF NOT EXISTS auth_security_events",
        "REVOKE UPDATE, DELETE ON auth_security_events",
        "FROM tf_autofactory_ro, tf_autofactory_role, tf_research_ro",
    ] {
        assert!(
            up.contains(required),
            "missing m0028 DDL fragment: {required}"
        );
    }

    let down = M0028_SRC.split("async fn down(").nth(1).unwrap_or("");
    let fk_pos = down
        .find("DROP CONSTRAINT IF EXISTS fk_ui_operator_preferences_operator_account")
        .unwrap();
    let acct_pos = down
        .find("DROP TABLE IF EXISTS operator_accounts;")
        .unwrap();
    let ev_pos = down
        .find("DROP TABLE IF EXISTS auth_security_events;")
        .unwrap();
    let keys_pos = down
        .find("DROP TABLE IF EXISTS operator_api_keys;")
        .unwrap();
    let sess_pos = down
        .find("DROP TABLE IF EXISTS operator_sessions;")
        .unwrap();
    assert!(fk_pos < acct_pos && ev_pos < acct_pos && keys_pos < acct_pos && sess_pos < acct_pos);
}
