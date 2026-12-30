#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f4-t5`: Verify all four Triple-Wall live isolation controls blocking C17 AutoFactory
//! from live brokers, `tf-shm`, Ed25519 cert signing, and live tax tables:
//! 1. Cargo compile-time wall (`ARCH-04`: zero `tf-brokers`, `tf-shm`, `tf-governance`, `tf-chaos`)
//! 2. PostgreSQL `tf_autofactory_role` REVOKE ALL in `m0020`
//! 3. NATS `tf_autofactory_nats` ACL denies in `infra/nats/autofactory.acl`
//! 4. OpenBao `infra/openbao/policies/autofactory.hcl` explicit denies

use std::fs;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn triple_wall_isolation_verified_across_cargo_postgres_nats_and_openbao() {
    let root = repo_root();

    // 1. Cargo manifest isolation (zero live broker, SHM, governance signer, or chaos edges)
    let cargo_toml = fs::read_to_string(root.join("services/research-worker/Cargo.toml")).unwrap();
    for forbidden in [
        "tf-brokers",
        "tf-shm",
        "tf-governance",
        "tf-chaos",
        "ed25519-dalek",
    ] {
        assert!(
            !cargo_toml.contains(forbidden),
            "Triple-Wall violation: research-worker Cargo.toml references {forbidden}"
        );
    }

    // 2. PostgreSQL tf_autofactory_role REVOKE ALL in m0020
    let m0020 = fs::read_to_string(
        root.join("crates/app-migrations/src/m0020_tf_c20_chaos_ui_and_sql_roles.rs"),
    )
    .unwrap();
    assert!(m0020.contains("GRANT SELECT, INSERT ON promotion_dossiers TO tf_autofactory_role;"));
    assert!(m0020.contains("REVOKE ALL ON\n    promotion_certificates, cert_revocations,\n    oms_orders, oms_fills, oms_baskets,\n    kill_switch_state, kill_rearm_challenges,\n    tax_trade_fills, tax_fy_snapshots\n    FROM tf_autofactory_role;"));

    // 3. NATS tf_autofactory_nats ACL explicit publish denies
    let nats_acl = fs::read_to_string(root.join("infra/nats/autofactory.acl")).unwrap();
    for denied in [
        "tf.oms.events.live",
        "tf.oms.live.>",
        "tf.governance.cert.sign",
        "tf.broker.updates.>",
        "tf.ledger.tax.live_fills",
    ] {
        assert!(
            nats_acl.contains(denied),
            "NATS autofactory.acl missing deny for {denied}"
        );
    }

    // 4. OpenBao autofactory.hcl explicit denies
    let hcl = fs::read_to_string(root.join("infra/openbao/policies/autofactory.hcl")).unwrap();
    for denied in [
        "secret/truefill/c01/*",
        "transit/keys/truefill-cert-signer",
        "transit/sign/truefill-cert-signer",
    ] {
        assert!(
            hcl.contains(denied),
            "OpenBao autofactory.hcl missing deny for {denied}"
        );
    }
    assert!(hcl.contains("capabilities = [\"deny\"]"));
}
