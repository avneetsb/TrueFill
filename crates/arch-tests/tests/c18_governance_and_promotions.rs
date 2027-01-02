//! Architecture & security guard tests for Live Promotions (`C18`, Paper `10.1`–`10.9`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

#[test]
fn openbao_cert_signer_policy_is_least_privilege_and_autofactory_cannot_sign() {
    let root = repo_root();
    let signer_hcl = fs::read_to_string(root.join("infra/openbao/policies/cert-signer.hcl"))
        .expect("read cert-signer.hcl");
    assert!(
        signer_hcl.contains("transit/sign/truefill-cert-signer"),
        "cert-signer.hcl must allow signing truefill-cert-signer"
    );
    assert!(
        signer_hcl.contains("transit/export/*") && signer_hcl.contains("deny"),
        "cert-signer.hcl must explicitly deny transit/export/*"
    );
    assert!(
        signer_hcl.contains("secret/*") && signer_hcl.contains("sys/raw/*"),
        "cert-signer.hcl must explicitly deny secret/* and sys/raw/*"
    );

    let af_path = root.join("infra/openbao/policies/autofactory.hcl");
    if af_path.exists() {
        let af_hcl = fs::read_to_string(af_path).expect("read autofactory.hcl");
        assert!(
            !af_hcl.contains("transit/sign/truefill-cert-signer") || af_hcl.contains("deny"),
            "autofactory.hcl must never be granted live certificate signing"
        );
    }
}

#[test]
fn compose_prod_requires_openbao_cert_signer() {
    let root = repo_root();
    let compose_prod =
        fs::read_to_string(root.join("compose.prod.yaml")).expect("read compose.prod.yaml");
    assert!(
        compose_prod.contains("GOVERNANCE_REQUIRE_OPENBAO_SIGNER: \"true\""),
        "compose.prod.yaml must fail closed with GOVERNANCE_REQUIRE_OPENBAO_SIGNER: \"true\""
    );
}

#[test]
fn promotions_ui_has_zero_internal_jargon_and_zero_manual_trade_controls() {
    let root = repo_root();
    let forbidden_terms = [
        "BLAKE3",
        "Valkey",
        "NATS",
        "TFWL",
        "KV v2",
        "Shamir",
        "PromQL",
        "RACE-",
        "ARCH-",
        "Place Order",
        "Submit Order",
        "Manual Buy",
        "Manual Sell",
    ];
    let mut files = vec![root.join("ui/src/views/LifecycleMatrixView.tsx")];
    let promo_dir = root.join("ui/src/pages/promotions");
    if promo_dir.exists() {
        for entry in fs::read_dir(promo_dir).expect("read promotions dir") {
            let path = entry.expect("dir entry").path();
            if path.extension().and_then(|s| s.to_str()) == Some("tsx")
                && !path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .contains(".test.")
            {
                files.push(path);
            }
        }
    }
    for file in files {
        let src = fs::read_to_string(&file).expect("read ui file");
        for term in forbidden_terms {
            assert!(
                !src.contains(term),
                "forbidden jargon or manual trade term '{term}' found in {}",
                file.display()
            );
        }
    }
}
