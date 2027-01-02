#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Verify `m0030` Approvals & Alerts hardening migration: additive columns on `notifications` and
//! `notification_routes`, 3 new float-free tables (`oms_approval_queue`, `approval_decision_audit`,
//! `inbound_webhook_receipts`), immutable audit trigger, least-privilege RBAC, and clean `down()`.

const M0030_SRC: &str = include_str!("../src/m0030_tf_approvals_alerts_hardening.rs");

#[test]
fn m0030_approvals_alerts_ddl_immutable_trigger_rbac_and_float_free() {
    let up = M0030_SRC.split("async fn down(").next().unwrap_or("");
    let down = M0030_SRC.split("async fn down(").nth(1).unwrap_or("");

    assert!(!up.contains("DROP TABLE") && !up.contains("TRUNCATE "));

    for required_up in [
        "ADD COLUMN IF NOT EXISTS muted BOOLEAN NOT NULL DEFAULT FALSE",
        "ADD COLUMN IF NOT EXISTS broker_channel TEXT NOT NULL DEFAULT 'All Brokers'",
        "ADD COLUMN IF NOT EXISTS plain_category TEXT NOT NULL DEFAULT 'HEADS_UP'",
        "ADD COLUMN IF NOT EXISTS rule_key TEXT",
        "ADD COLUMN IF NOT EXISTS quiet_hours_start_ist TEXT NOT NULL DEFAULT '23:30'",
        "ADD COLUMN IF NOT EXISTS quiet_hours_end_ist TEXT NOT NULL DEFAULT '08:15'",
        "CREATE TABLE IF NOT EXISTS oms_approval_queue",
        "CREATE TABLE IF NOT EXISTS approval_decision_audit",
        "CREATE TABLE IF NOT EXISTS inbound_webhook_receipts",
        "max_loss_paise         BIGINT",
        "required_capital_paise BIGINT",
        "est_fees_stt_paise     BIGINT",
        "limit_price_1e4        BIGINT",
        "CREATE TRIGGER trg_approval_decision_audit_immutable",
        "BEFORE UPDATE OR DELETE ON approval_decision_audit",
        "idx_oms_approval_queue_mode_status_created",
        "idx_approval_decision_audit_created",
        "idx_inbound_webhook_receipts_received_source",
        "idx_notifications_muted_acked_emitted",
        "REVOKE UPDATE, DELETE ON approval_decision_audit",
        "REVOKE ALL ON oms_approval_queue, approval_decision_audit, inbound_webhook_receipts",
        "tf_autofactory_ro",
        "tf_live_rw",
    ] {
        assert!(
            up.contains(required_up),
            "missing m0030 up() DDL fragment: {required_up}"
        );
    }

    // Strictly zero floating-point monetary types in m0030 schema DDL.
    let upper_up = up.to_ascii_uppercase();
    for bad_float in ["DOUBLE PRECISION", " REAL", " FLOAT", "FLOAT4", "FLOAT8"] {
        assert!(
            !upper_up.contains(bad_float),
            "m0030 must not use floating-point SQL type `{bad_float}`"
        );
    }

    for required_down in [
        "DROP TRIGGER IF EXISTS trg_approval_decision_audit_immutable ON approval_decision_audit;",
        "DROP FUNCTION IF EXISTS tf_forbid_approval_decision_audit_mutation();",
        "DROP INDEX IF EXISTS idx_notifications_muted_acked_emitted;",
        "DROP INDEX IF EXISTS idx_inbound_webhook_receipts_received_source;",
        "DROP INDEX IF EXISTS idx_approval_decision_audit_created;",
        "DROP INDEX IF EXISTS idx_oms_approval_queue_mode_status_created;",
        "DROP TABLE IF EXISTS inbound_webhook_receipts;",
        "DROP TABLE IF EXISTS approval_decision_audit;",
        "DROP TABLE IF EXISTS oms_approval_queue;",
        "DROP COLUMN IF EXISTS quiet_hours_end_ist",
        "DROP COLUMN IF EXISTS plain_category",
        "DROP COLUMN IF EXISTS muted",
    ] {
        assert!(
            down.contains(required_down),
            "missing m0030 down() DDL fragment: {required_down}"
        );
    }
}
