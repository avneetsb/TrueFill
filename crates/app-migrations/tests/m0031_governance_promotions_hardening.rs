#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Static contract tests for `m0031_tf_governance_promotions_hardening`: singleton promotion rules,
//! zero-overlap migration CHECK constraint, immutability triggers, and RBAC revokes.

const SRC: &str = include_str!("../src/m0031_tf_governance_promotions_hardening.rs");

#[test]
fn m0031_enforces_singleton_rules_zero_overlap_check_immutability_and_rbac() {
    assert!(SRC.contains("CREATE TABLE IF NOT EXISTS governance_promotion_rules"));
    assert!(SRC.contains("CHECK (singleton_id = 1)"));
    assert!(SRC.contains("CREATE TABLE IF NOT EXISTS governance_broker_migrations"));
    assert!(SRC.contains("CHECK (old_used_paise + new_cap_paise <= c_global_paise)"));
    assert!(SRC.contains("CHECK (old_broker_account_id <> new_broker_account_id)"));

    for trig in [
        "trg_promotion_certificates_immutable",
        "trg_cert_revocations_immutable",
        "trg_retirement_postmortems_immutable",
    ] {
        assert!(SRC.contains(trig), "missing immutability trigger {trig}");
    }

    for role in ["tf_autofactory_role", "tf_autofactory_ro", "tf_paper_role"] {
        assert!(
            SRC.contains(&format!("FROM {role}")),
            "missing REVOKE ALL FROM {role}"
        );
    }

    let down = SRC.split("async fn down(").nth(1).expect("down() required");
    assert!(down.contains("DROP TABLE IF EXISTS governance_broker_migrations;"));
    assert!(down.contains("DROP TABLE IF EXISTS governance_promotion_rules;"));
    assert!(down.contains("DROP FUNCTION IF EXISTS tf_forbid_governance_immutable_mutation();"));
}
