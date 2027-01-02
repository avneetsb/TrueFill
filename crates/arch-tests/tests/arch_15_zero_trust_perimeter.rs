#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `ARCH-15`: Global Zero-Trust Perimeter & OpenBao Vault Admin ACL static fitness gates
//! (`tf-p5-f1-t10`, `tf-p5-f2-t02`).

#[path = "common/mod.rs"]
mod common;

use std::fs;

/// Exact minimal public allowlist permitted without a session or scoped API key.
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
    if live.contains("path \"secret/data/truefill/broker/*\"") && live.contains("\"delete\"") {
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

fn audit_broker_hub_hcl(broker_hcl: &str, live: &str, autofactory: &str) -> Vec<String> {
    let mut errors = Vec::new();
    if let Some(pos) = broker_hcl.find("path \"secret/data/truefill/brokers/*\"") {
        let tail = &broker_hcl[pos..];
        let end = tail.find('}').unwrap_or(tail.len());
        let block = &tail[..end];
        if block.contains("\"read\"") {
            errors.push(
                "broker-hub-writer.hcl must NOT grant read on secret/data/truefill/brokers/*"
                    .to_string(),
            );
        }
        for cap in ["\"create\"", "\"update\"", "\"patch\"", "\"delete\""] {
            if !block.contains(cap) {
                errors.push(format!("broker-hub-writer.hcl missing capability {cap}"));
            }
        }
    } else {
        errors
            .push("broker-hub-writer.hcl missing secret/data/truefill/brokers/* block".to_string());
    }
    for forbidden in [
        "path \"secret/data/truefill/alerting/*\"",
        "path \"secret/data/truefill/backup/*\"",
        "path \"secret/data/truefill/internal/*\"",
        "path \"transit/*\"",
    ] {
        let Some(pos) = broker_hcl.find(forbidden) else {
            errors.push(format!(
                "broker-hub-writer.hcl missing explicit deny block {forbidden}"
            ));
            continue;
        };
        let tail = &broker_hcl[pos..];
        let end = tail.find('}').unwrap_or(tail.len());
        if !tail[..end].contains("\"deny\"") {
            errors.push(format!(
                "broker-hub-writer.hcl {forbidden} must use capabilities = [\"deny\"]"
            ));
        }
    }
    if live.contains("secret/data/truefill/brokers/*") && live.contains("\"delete\"") {
        errors.push("live.hcl must remain strictly read-only for broker credentials".to_string());
    }
    if !autofactory.contains("\"deny\"") || autofactory.contains("\"read\"") {
        errors.push("autofactory.hcl must strictly deny broker secret reads".to_string());
    }
    errors
}

#[test]
fn openbao_broker_hub_policy_enforces_write_only_and_isolation() {
    let root = common::workspace_root();
    let dir = root.join("infra/openbao/policies");
    let broker_hcl = fs::read_to_string(dir.join("broker-hub-writer.hcl")).unwrap();
    let live = fs::read_to_string(dir.join("live.hcl")).unwrap();
    let autofactory = fs::read_to_string(dir.join("autofactory.hcl")).unwrap();
    let errs = audit_broker_hub_hcl(&broker_hcl, &live, &autofactory);
    assert!(
        errs.is_empty(),
        "OpenBao broker-hub-writer policy violations:\n{}",
        errs.join("\n")
    );
    // Negative fixture: granting read fails loudly
    let bad = "path \"secret/data/truefill/brokers/*\" { capabilities = [\"read\", \"create\"] }";
    assert!(!audit_broker_hub_hcl(bad, &live, &autofactory).is_empty());
}

#[test]
fn envoy_egress_allows_c10_circular_watchers_with_default_deny() {
    let root = common::workspace_root();
    let envoy = fs::read_to_string(root.join("infra/egress/envoy.yaml")).unwrap();
    for host in [
        "nsearchives.nseindia.com",
        "api.bseindia.com",
        "www.sebi.gov.in",
        "www.mcxindia.com",
    ] {
        assert!(
            envoy.contains(&format!("\"{host}\"")) && envoy.contains(&format!("\"{host}:443\"")),
            "infra/egress/envoy.yaml missing C10 circular watcher host {host}"
        );
    }
    assert!(
        envoy.contains("name: default_deny") && envoy.contains("status: 403"),
        "infra/egress/envoy.yaml must retain default_deny 403 rule"
    );
}

#[test]
fn observability_storage_caps_enforce_1_28gb_prometheus_tempo_and_grafana_sso() {
    let root = common::workspace_root();
    let compose = fs::read_to_string(root.join("compose.yaml")).unwrap();
    let tempo = fs::read_to_string(root.join("infra/observability/tempo/tempo.yaml")).unwrap();

    assert!(
        compose.contains("--storage.tsdb.retention.time=14d"),
        "compose.yaml Prometheus missing --storage.tsdb.retention.time=14d"
    );
    assert!(
        compose.contains("--storage.tsdb.retention.size=512MB"),
        "compose.yaml Prometheus missing --storage.tsdb.retention.size=512MB"
    );
    assert!(
        compose.contains("GF_AUTH_PROXY_ENABLED: \"true\""),
        "compose.yaml Grafana missing GF_AUTH_PROXY_ENABLED"
    );
    assert!(
        compose.contains("GF_AUTH_PROXY_HEADER_NAME: \"X-TrueFill-Operator\""),
        "compose.yaml Grafana missing GF_AUTH_PROXY_HEADER_NAME"
    );
    assert!(
        compose.contains("GF_USERS_ALLOW_SIGN_UP: \"false\""),
        "compose.yaml Grafana missing GF_USERS_ALLOW_SIGN_UP"
    );
    assert!(
        tempo.contains("block_retention: 168h"),
        "tempo.yaml missing compactor.compaction.block_retention: 168h"
    );
    assert!(
        compose.contains("GF_AUTH_DISABLE_LOGIN_FORM: \"true\""),
        "compose.yaml Grafana must disable fallback local login form"
    );
    let grafana_pos = compose.find("\n  grafana:").expect("grafana block");
    assert!(
        compose[grafana_pos..].contains("cap_drop:"),
        "compose.yaml Grafana must drop Linux capabilities"
    );
}

#[test]
fn arch_15_caddy_prod_headers_pwa_openbao_sealed_and_cli_hardening() {
    let root = common::workspace_root();
    let caddy_dev = fs::read_to_string(root.join("infra/ingress/Caddyfile")).unwrap();
    let caddy_prod = fs::read_to_string(root.join("infra/ingress/Caddyfile.prod")).unwrap();

    for (name, caddy) in [("Caddyfile", &caddy_dev), ("Caddyfile.prod", &caddy_prod)] {
        assert!(
            caddy.contains("request_header -X-TrueFill-Operator")
                && caddy.contains("request_header -X-TrueFill-Session-Id"),
            "{name} must strip untrusted spoofed X-TrueFill-* headers"
        );
        assert!(
            caddy.contains("handle /api/v1/auth/verify-forward")
                && caddy.contains("respond \"Forbidden\" 403"),
            "{name} must block external access to /api/v1/auth/verify-forward with 403"
        );
        assert!(
            caddy.contains("handle /internal/*"),
            "{name} must block external access to /internal/* with 403"
        );
        assert!(
            !caddy.contains("handle /api/v1/auth/passkey/*"),
            "{name} must NOT expose wildcard /api/v1/auth/passkey/* publicly"
        );
        assert!(
            caddy.contains("handle /api/v1/auth/passkey/login/*"),
            "{name} must expose only /api/v1/auth/passkey/login/* publicly"
        );
        for hdr in [
            "Content-Security-Policy",
            "Permissions-Policy",
            "Cross-Origin-Opener-Policy",
            "Strict-Transport-Security",
            "X-Frame-Options \"DENY\"",
            "X-Content-Type-Options \"nosniff\"",
        ] {
            assert!(
                caddy.contains(hdr),
                "{name} missing required security header {hdr}"
            );
        }
    }

    // Caddyfile.prod must also gate every protected route with forward_auth (no /studio-api/ or /demo/)
    for handle in [
        "handle /ws/v1/*",
        "handle /api/*",
        "handle /ml/*",
        "handle /openapi/ml.json",
        "handle /openapi.json",
        "handle /grafana*",
        "handle /prometheus/*",
        "handle /alerts/*",
        "handle /metrics",
    ] {
        let pos = caddy_prod
            .find(handle)
            .unwrap_or_else(|| panic!("Caddyfile.prod missing {handle}"));
        let tail = &caddy_prod[pos..];
        let end = tail.find("\n\t}").unwrap_or(tail.len());
        assert!(
            tail[..end].contains("forward_auth"),
            "Caddyfile.prod `{handle}` missing literal forward_auth"
        );
    }

    // PWA service worker must never cache auth, WebSocket, kill-switch, or webhook responses
    let sw = fs::read_to_string(root.join("ui/public/sw.js")).unwrap();
    for prefix in [
        "\"/api/\"",
        "\"/ws/\"",
        "\"/oob-kill/\"",
        "\"/auth/\"",
        "\"/webhooks/\"",
    ] {
        assert!(
            sw.contains(prefix),
            "ui/public/sw.js missing bypass prefix {prefix}"
        );
    }

    // compose.prod.yaml OpenBao healthcheck must accept exit 0 (active) OR 2 (sealed)
    let compose_prod = fs::read_to_string(root.join("compose.prod.yaml")).unwrap();
    assert!(
        compose_prod.contains("-eq 2"),
        "compose.prod.yaml OpenBao healthcheck must accept sealed exit code 2"
    );

    // tf-cli auth must never define a --password CLI flag
    let cli_auth = fs::read_to_string(root.join("bins/tf-cli/src/auth.rs")).unwrap();
    let cli_enum_end = cli_auth
        .find("/// Redacted session")
        .unwrap_or(cli_auth.len());
    assert!(
        !cli_auth[..cli_enum_end].contains("password:"),
        "bins/tf-cli/src/auth.rs AuthSubcommand must never accept password flags"
    );

    // /api/v1/ledger and /api/v1/rl must require ReadPortfolio (not ReadOverview)
    let zero_trust =
        fs::read_to_string(root.join("services/api-gateway/src/middleware/zero_trust.rs")).unwrap();
    assert!(
        zero_trust.contains("/api/v1/ledger") && zero_trust.contains("/api/v1/rl"),
        "zero_trust.rs must explicitly scope /api/v1/ledger and /api/v1/rl to ReadPortfolio"
    );
}

#[test]
fn c25_vault_policy_parity_docker_hardening_cli_and_worker_schedules() {
    let root = common::workspace_root();

    // 1. VaultPolicyAuditor::default_truefill must embed canonical repo HCL via include_str!
    let policy_audit =
        fs::read_to_string(root.join("crates/app-secrets/src/policy_audit.rs")).unwrap();
    for name in [
        "autofactory.hcl",
        "live.hcl",
        "paper.hcl",
        "watchdog.hcl",
        "backup.hcl",
        "broker-hub-writer.hcl",
        "vault-admin.hcl",
    ] {
        assert!(
            policy_audit.contains(&format!("infra/openbao/policies/{name}")),
            "VaultPolicyAuditor::default_truefill must embed canonical {name}"
        );
    }

    // 2. compose.yaml & compose.prod.yaml must drop ALL caps, mount policies, accept exit 2, and mount blobs_data on event-worker
    let compose = fs::read_to_string(root.join("compose.yaml")).unwrap();
    let compose_prod = fs::read_to_string(root.join("compose.prod.yaml")).unwrap();
    for (label, text) in [
        ("compose.yaml", &compose),
        ("compose.prod.yaml", &compose_prod),
    ] {
        assert!(
            text.contains("./infra/openbao/policies:/openbao/policies:ro"),
            "{label} OpenBao must mount ./infra/openbao/policies:ro"
        );
        assert!(
            text.contains("VAULT_SNAPSHOT_DIR:") && text.contains("VAULT_USB_MOUNT_DIR:"),
            "{label} must pass VAULT_SNAPSHOT_DIR and VAULT_USB_MOUNT_DIR"
        );
        assert!(
            text.contains("-eq 2"),
            "{label} OpenBao healthcheck must accept sealed exit code 2"
        );
    }
    let ew_pos = compose_prod
        .find("\n  event-worker:")
        .expect("event-worker in compose.prod.yaml");
    let ew_tail = &compose_prod[ew_pos..];
    let ew_end = ew_tail.find("\n  ml-service:").unwrap_or(ew_tail.len());
    assert!(
        ew_tail[..ew_end].contains("blobs_data:/data/blobs"),
        "compose.prod.yaml event-worker must mount blobs_data:/data/blobs for read_only snapshot staging"
    );

    // 3. bins/tf-cli/src/vault.rs must never expose secret CLI flags
    let cli_vault = fs::read_to_string(root.join("bins/tf-cli/src/vault.rs")).unwrap();
    let enum_end = cli_vault
        .find("/// Redacted JSON")
        .unwrap_or(cli_vault.len());
    for forbidden_flag in ["share:", "passphrase:", "root_token:"] {
        assert!(
            !cli_vault[..enum_end].contains(forbidden_flag),
            "VaultSubcommand must never expose CLI flag field `{forbidden_flag}`"
        );
    }

    // 4. event-worker main.rs must seed both nightly backup & pre-market hygiene cron jobs
    let ew_main = fs::read_to_string(root.join("services/event-worker/src/main.rs")).unwrap();
    assert!(
        ew_main.contains("JOB_VAULT_USB_BACKUP") && ew_main.contains("JOB_VAULT_HYGIENE_AUDIT"),
        "event-worker must schedule both sys.vault_usb_backup and sys.vault_hygiene_audit"
    );
}

#[test]
fn broker_hub_envoy_openbao_cli_and_ws_origin_invariants() {
    let root = common::workspace_root();

    // 1. Envoy egress allowlist includes all 3 brokers + dual-source IP echo + default_deny 403
    let envoy = fs::read_to_string(root.join("infra/egress/envoy.yaml")).unwrap();
    for host in [
        "api.dhan.co",
        "api.kite.trade",
        "api-t1.fyers.in",
        "api.ipify.org",
        "ifconfig.me",
        "default_deny",
        "status: 403",
    ] {
        assert!(
            envoy.contains(host),
            "infra/egress/envoy.yaml missing required Broker Hub entry `{host}`"
        );
    }

    // 2. paper.hcl explicitly denies secret/data/truefill/brokers/*
    let paper_hcl = fs::read_to_string(root.join("infra/openbao/policies/paper.hcl")).unwrap();
    assert!(
        paper_hcl.contains("secret/data/truefill/brokers/*")
            && paper_hcl.contains("capabilities = [\"deny\"]"),
        "infra/openbao/policies/paper.hcl must explicitly deny secret/data/truefill/brokers/*"
    );

    // 3. tf-cli brokers must never accept secret/token/password CLI flags
    let cli_brokers = fs::read_to_string(root.join("bins/tf-cli/src/brokers.rs")).unwrap();
    let enum_end = cli_brokers
        .find("/// Machine-readable CLI output")
        .unwrap_or(cli_brokers.len());
    let enum_src = &cli_brokers[..enum_end];
    for forbidden in [
        "password:",
        "api_secret:",
        "api_key:",
        "totp_seed:",
        "access_token:",
    ] {
        assert!(
            !enum_src.contains(forbidden),
            "bins/tf-cli/src/brokers.rs BrokersSubcommand must never accept `{forbidden}` CLI flag"
        );
    }
}

#[test]
fn c26_observability_storage_caps_and_cli_hygiene() {
    let root = common::workspace_root();
    let compose = fs::read_to_string(root.join("compose.yaml")).unwrap();
    let compose_prod = fs::read_to_string(root.join("compose.prod.yaml")).unwrap();
    for (name, content) in [
        ("compose.yaml", compose.as_str()),
        ("compose.prod.yaml", compose_prod.as_str()),
    ] {
        assert!(
            content.contains("log_archive_data:/data/log-archive"),
            "{name} must mount log_archive_data:/data/log-archive"
        );
        assert!(
            content.contains("tempo_data:/var/tempo:ro"),
            "{name} must mount tempo_data:/var/tempo:ro"
        );
    }

    let dockerfile = fs::read_to_string(root.join("infra/docker/Dockerfile.rust")).unwrap();
    assert!(
        dockerfile.contains("/data/log-archive"),
        "infra/docker/Dockerfile.rust must create /data/log-archive owned by appuser"
    );

    let alerts =
        fs::read_to_string(root.join("infra/observability/prometheus/alerts.yml")).unwrap();
    for alert in [
        "ObservabilityStorageNearCap",
        "ObservabilityStorageCritical",
        "LogLayerDroppedEvents",
    ] {
        assert!(
            alerts.contains(alert),
            "infra/observability/prometheus/alerts.yml missing required C26 alert {alert}"
        );
    }

    let cli_monitor = fs::read_to_string(root.join("bins/tf-cli/src/monitor.rs")).unwrap();
    let cli_enum_end = cli_monitor.find("/// Execute").unwrap_or(cli_monitor.len());
    for forbidden_flag in ["--api-key", "--cookie", "--token", "--password"] {
        assert!(
            !cli_monitor[..cli_enum_end].contains(forbidden_flag),
            "bins/tf-cli/src/monitor.rs must never accept secret CLI flag {forbidden_flag}"
        );
    }
}
