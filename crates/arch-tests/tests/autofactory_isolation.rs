#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-04`: AutoFactory isolation from live brokers and cert signer (`tf-p0-f3-t2`).

#[path = "common/mod.rs"]
mod common;

use std::fs;

fn check_autofactory_hcl(hcl: &str) -> Vec<&'static str> {
    let mut missing = Vec::new();
    for path in [
        "secret/truefill/broker/*",
        "transit/keys/truefill-cert-signer",
    ] {
        if !hcl.contains(path) {
            missing.push(path);
        }
    }
    if !hcl.contains("capabilities = [\"deny\"]") {
        missing.push("capabilities = [\"deny\"]");
    }
    missing
}

#[test]
fn arch_04_autofactory_isolated_from_live_secrets_and_brokers() {
    let root = common::workspace_root();
    let hcl_path = root.join("infra/openbao/policies/autofactory.hcl");
    let hcl = fs::read_to_string(&hcl_path).expect("autofactory.hcl must exist");
    let missing = check_autofactory_hcl(&hcl);
    assert!(
        missing.is_empty(),
        "ARCH-04: autofactory.hcl missing explicit denies: {missing:?}"
    );

    let rw_dir = root.join("services/research-worker");
    if rw_dir.exists() {
        let manifest = fs::read_to_string(rw_dir.join("Cargo.toml")).unwrap();
        let deps = common::normal_and_build_deps(&manifest);
        assert!(
            !deps.iter().any(|d| d == "tf-brokers"),
            "ARCH-04: research-worker must not depend on tf-brokers"
        );
        let mut files = Vec::new();
        common::collect_rs_files(&rw_dir.join("src"), &mut files);
        for f in files {
            let src = fs::read_to_string(&f).unwrap();
            for forbidden in [
                "LiveBrokerRouter",
                "OpenBaoCertSigner",
                "BrokerExecutionVenue::Live",
            ] {
                assert!(
                    !src.contains(forbidden),
                    "ARCH-04: {} references {forbidden}",
                    f.display()
                );
            }
        }
    }
}

#[test]
fn arch_04_negative_fixture_detects_missing_deny() {
    assert!(!check_autofactory_hcl("path \"secret/*\" { capabilities = [\"read\"] }").is_empty());
}
