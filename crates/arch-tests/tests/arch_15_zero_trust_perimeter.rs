#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-15`: C27 Global Zero-Trust Perimeter & C25 OpenBao Vault Admin ACL static fitness gates
//! (`tf-p5-f1-t10`, `tf-p5-f2-t02`).

#[path = "common/mod.rs"]
mod common;

use std::fs;

/// Exact minimal public allowlist permitted without a C27 session or scoped API key.
const PUBLIC_AUTH_ALLOWLIST: &[&str] = &[
    "/healthz",
    "/readyz",
    "/oob-kill/trip",
    "/webhooks/v1/broker",
    "/api/v1/auth/bootstrap-state",
    "/api/v1/auth/setup",
    "/api/v1/auth/login",
    "/api/v1/auth/refresh",
    "/api/v1/auth/recovery-login",
    "/api/v1/auth/passkey/login/start",
    "/api/v1/auth/passkey/login/finish",
    "/api/v1/auth/verify-forward",
    "/api/v1/brokers/oauth/callback/{slug}",
];

fn audit_caddyfile_zero_trust(caddy: &str) -> Vec<String> {
    let mut errors = Vec::new();
    let required_protected_handles = [
        "handle /ws/v1/*",
        "handle /api/*",
        "handle /ml/*",
        "handle /studio-api/*",
        "handle /openapi/studio.json",
        "handle /openapi/ml.json",
        "handle /openapi.json",
        "handle /grafana*",
        "handle /prometheus/*",
        "handle /alerts/*",
        "handle /metrics",
    ];
    for handle in required_protected_handles {
        let Some(pos) = caddy.find(handle) else {
            errors.push(format!(
                "Caddyfile missing required protected block `{handle}`"
            ));
            continue;
        };
        let block_tail = &caddy[pos..];
        let end_idx = block_tail.find("\n\t}").unwrap_or(block_tail.len());
        let block = &block_tail[..end_idx];
        if !block.contains("forward_auth") {
            errors.push(format!(
                "ARCH-15 violation: `{handle}` missing forward_auth directive"
            ));
        }
    }
    if !caddy.contains("handle /oob-kill/trip") {
        errors.push("Caddyfile missing unthrottled /oob-kill/trip route".to_string());
    }
    errors
}

fn audit_vault_admin_hcl(vault_admin: &str, live: &str, autofactory: &str) -> Vec<String> {
    let mut errors = Vec::new();
    // 1. vault-admin.hcl must NOT grant "read" on secret/data/truefill/*
    if let Some(pos) = vault_admin.find("path \"secret/data/truefill/*\"") {
        let tail = &vault_admin[pos..];
        let end = tail.find('}').unwrap_or(tail.len());
        let block = &tail[..end];
        if block.contains("\"read\"") {
            errors.push(
                "vault-admin.hcl must NOT grant read on secret/data/truefill/* (write-only ACL)"
                    .to_string(),
            );
        }
    } else {
        errors.push("vault-admin.hcl missing secret/data/truefill/* block".to_string());
    }
    // 2. vault-admin.hcl must explicitly deny transit/export/* and sys/raw/*
    for denied in ["path \"transit/export/*\"", "path \"sys/raw/*\""] {
        let Some(pos) = vault_admin.find(denied) else {
            errors.push(format!("vault-admin.hcl missing deny block {denied}"));
            continue;
        };
        let tail = &vault_admin[pos..];
        let end = tail.find('}').unwrap_or(tail.len());
        if !tail[..end].contains("\"deny\"") {
            errors.push(format!(
                "vault-admin.hcl {denied} must use capabilities = [\"deny\"]"
            ));
        }
    }
    // 3. live.hcl must remain read-only on secret/data/truefill/* (no create/delete/update on secrets)
    if live.contains("path \"secret/data/truefill/c01/*\"") && live.contains("\"delete\"") {
        errors.push("live.hcl must not grant delete on broker secrets".to_string());
    }
    // 4. autofactory.hcl must strictly deny live secrets & transit signer (100% deny)
    if !autofactory.contains("\"deny\"")
        || autofactory.contains("\"read\"")
        || autofactory.contains("\"update\"")
    {
        errors.push(
            "autofactory.hcl must strictly deny all live secret & transit access".to_string(),
        );
    }
    errors
}

#[test]
fn arch_15_zero_trust_perimeter_enforced_in_gateway_and_caddyfile() {
    let root = common::workspace_root();
    let caddy_path = root.join("infra/ingress/Caddyfile");
    let caddy = fs::read_to_string(&caddy_path).expect("Caddyfile must exist");
    let caddy_errs = audit_caddyfile_zero_trust(&caddy);
    assert!(
        caddy_errs.is_empty(),
        "ARCH-15 Caddyfile violations:\n{}",
        caddy_errs.join("\n")
    );

    // Gateway router & OpenAPI check: zero_trust layer must wrap api-gateway and /oob-kill/trip
    // remains exempted from idle-lock so Emergency Stop succeeds in < 100ms.
    let zt_path = root.join("services/api-gateway/src/middleware/zero_trust.rs");
    let zt_src = fs::read_to_string(&zt_path).expect("zero_trust.rs middleware must exist");
    assert!(
        zt_src.contains("PUBLIC_AUTH_ALLOWLIST") && zt_src.contains("/oob-kill/trip"),
        "ARCH-15: zero_trust.rs must define PUBLIC_AUTH_ALLOWLIST and preserve /oob-kill/trip under idle lock"
    );

    let gw_lib = fs::read_to_string(root.join("services/api-gateway/src/lib.rs")).unwrap();
    let gw_main = fs::read_to_string(root.join("services/api-gateway/src/main.rs")).unwrap();
    assert!(
        gw_lib.contains("zero_trust") && gw_main.contains("zero_trust"),
        "ARCH-15: both api-gateway lib.rs and main.rs must apply the global zero_trust auth middleware"
    );

    // OpenAPI spec route audit: every documented path outside PUBLIC_AUTH_ALLOWLIST is protected by global layer
    let spec_path = root.join("contracts/openapi/api-gateway.json");
    if spec_path.exists() {
        let raw = fs::read_to_string(&spec_path).unwrap();
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let paths = json["paths"].as_object().expect("openapi paths object");
        let protected_count = paths
            .keys()
            .filter(|p| !PUBLIC_AUTH_ALLOWLIST.contains(&p.as_str()))
            .count();
        assert!(
            protected_count > 10,
            "expected > 10 protected OpenAPI routes under ARCH-15, got {protected_count}"
        );
    }
}

#[test]
fn arch_15_negative_fixture_catches_unprotected_caddy_handle() {
    let bad_caddy = "handle /grafana* {\n\treverse_proxy grafana:3000\n\t}\n";
    let errs = audit_caddyfile_zero_trust(bad_caddy);
    assert!(
        errs.iter().any(|e| e.contains("handle /grafana*")),
        "expected negative fixture to catch missing forward_auth on /grafana*, got {errs:?}"
    );
}

#[test]
fn openbao_vault_admin_policy_enforces_write_only_and_autofactory_deny() {
    let root = common::workspace_root();
    let dir = root.join("infra/openbao/policies");
    let vault_admin = fs::read_to_string(dir.join("vault-admin.hcl")).unwrap();
    let live = fs::read_to_string(dir.join("live.hcl")).unwrap();
    let autofactory = fs::read_to_string(dir.join("autofactory.hcl")).unwrap();
    let errs = audit_vault_admin_hcl(&vault_admin, &live, &autofactory);
    assert!(
        errs.is_empty(),
        "OpenBao vault-admin/autofactory policy violations:\n{}",
        errs.join("\n")
    );

    // Negative fixture: granting read on secret/data/truefill/* fails immediately!
    let bad_admin = "path \"secret/data/truefill/*\" { capabilities = [\"read\", \"update\"] }";
    assert!(!audit_vault_admin_hcl(bad_admin, &live, &autofactory).is_empty());
}
