#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Verify `m0033` Broker Hub hardening migration: additive non-secret operational columns,
//! `vault_secret_path` constraint expansion, immutable `broker_auth_audit_events` trigger,
//! least-privilege grants, zero secret columns, and clean `down()` rollback.

const M0033_SRC: &str = include_str!("../src/m0033_tf_broker_hub_hardening.rs");

#[test]
fn m0033_broker_hub_hardening_ddl_and_reversibility_verified() {
    let up = M0033_SRC.split("async fn down(").next().unwrap_or("");
    for required in [
        "available_cash_paise",
        "collateral_margin_paise",
        "funds_updated_at",
        "symbols_synced_count",
        "symbols_synced_at",
        "last_latency_ms",
        "rate_limit_used_pct",
        "rate_limit_strikes",
        "backfill_paused",
        "capabilities_json",
        "verified_segments",
        "secret/truefill/brokers/%",
        "secret/truefill/broker/brokers/%",
        "tf_forbid_broker_auth_audit_mutation",
        "trg_broker_auth_audit_events_immutable",
        "BEFORE UPDATE OR DELETE ON broker_auth_audit_events",
        "GRANT USAGE, SELECT ON SEQUENCE broker_auth_audit_events_event_id_seq",
        "GRANT SELECT, INSERT, UPDATE ON broker_accounts",
        "idx_broker_accounts_provider_slug",
        "idx_broker_auth_audit_events_acct_created",
    ] {
        assert!(
            up.contains(required),
            "missing m0033 up() DDL fragment: {required}"
        );
    }

    // Zero plaintext secret columns in m0033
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
            "forbidden secret column `{forbidden}` found in m0033"
        );
    }

    // Zero table drops or truncates in up()
    assert!(!up.contains("DROP TABLE") && !up.contains("TRUNCATE "));

    let down = M0033_SRC.split("async fn down(").nth(1).unwrap_or("");
    for required_down in [
        "DROP INDEX IF EXISTS idx_broker_auth_audit_events_acct_created;",
        "DROP INDEX IF EXISTS idx_broker_accounts_provider_slug;",
        "DROP TRIGGER IF EXISTS trg_broker_auth_audit_events_immutable",
        "DROP FUNCTION IF EXISTS tf_forbid_broker_auth_audit_mutation();",
        "DROP COLUMN IF EXISTS capabilities_json",
        "DROP COLUMN IF EXISTS available_cash_paise",
        "DROP COLUMN IF EXISTS verified_segments",
    ] {
        assert!(
            down.contains(required_down),
            "missing m0033 down() DDL fragment: {required_down}"
        );
    }
}
