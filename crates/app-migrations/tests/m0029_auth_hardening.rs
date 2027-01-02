#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Verify `m0029` auth hardening migration: additive columns (`needs_totp_repair`,
//! `auth_method`), immutable audit trigger, sequence/delete grants, lookup indexes, and clean down().

const M0029_SRC: &str = include_str!("../src/m0029_tf_auth_hardening.rs");

#[test]
fn m0029_auth_hardening_ddl_and_reversibility_verified() {
    let up = M0029_SRC.split("async fn down(").next().unwrap_or("");
    for required in [
        "ADD COLUMN IF NOT EXISTS needs_totp_repair BOOLEAN NOT NULL DEFAULT FALSE",
        "ADD COLUMN IF NOT EXISTS auth_method TEXT NOT NULL DEFAULT 'password_totp'",
        "CREATE OR REPLACE FUNCTION tf_forbid_auth_security_events_mutation()",
        "CREATE TRIGGER trg_auth_security_events_immutable",
        "BEFORE UPDATE OR DELETE ON auth_security_events",
        "GRANT USAGE, SELECT ON SEQUENCE auth_security_events_event_id_seq TO tf_live_rw, tf_live_role",
        "GRANT DELETE ON operator_passkeys, operator_recovery_codes TO tf_live_rw, tf_live_role",
        "idx_auth_security_events_type_created",
        "idx_operator_sessions_operator_active",
        "idx_operator_api_keys_operator",
    ] {
        assert!(
            up.contains(required),
            "missing m0029 up() DDL fragment: {required}"
        );
    }

    let down = M0029_SRC.split("async fn down(").nth(1).unwrap_or("");
    for required in [
        "DROP INDEX IF EXISTS idx_operator_api_keys_operator",
        "DROP INDEX IF EXISTS idx_operator_sessions_operator_active",
        "DROP INDEX IF EXISTS idx_auth_security_events_type_created",
        "DROP TRIGGER IF EXISTS trg_auth_security_events_immutable ON auth_security_events",
        "DROP FUNCTION IF EXISTS tf_forbid_auth_security_events_mutation()",
        "DROP COLUMN IF EXISTS auth_method",
        "DROP COLUMN IF EXISTS needs_totp_repair",
    ] {
        assert!(
            down.contains(required),
            "missing m0029 down() DDL fragment: {required}"
        );
    }
}
