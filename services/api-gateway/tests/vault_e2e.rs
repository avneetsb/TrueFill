#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p5-f2-t11`: OpenBao Secret Vault Control Center E2E lifecycle, `RACE-28` lock contention,
//! `RACE-32` interrupted USB `.tmp` recovery, `409 OPEN_POSITIONS_EXIST` seal guard, and 12-canary
//! `0/12` zero-leak sweep across HTTP responses, WS payload, audit log, and snapshot metadata.

use api_gateway::build_phase2_test_gateway;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use tower::ServiceExt as _;

#[test]
fn vault_lifecycle_race28_409_seal_guard_and_12_canary_zero_leak_sweep() {
    let handle = std::thread::Builder::new()
        .name("vault-e2e-test".to_string())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(vault_lifecycle_inner());
        })
        .unwrap();
    handle.join().unwrap();
}

async fn vault_lifecycle_inner() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();
    let mut captured_outputs = String::new();

    // 12 unique secret canaries across all 5 domains + snapshot passphrase
    let canaries = [
        "CANARY_DHAN_KEY_01_A9F2",
        "CANARY_DHAN_SEC_02_B8E1",
        "CANARY_ZERO_KEY_03_C7D0",
        "CANARY_ZERO_SEC_04_D6C9",
        "CANARY_FYERS_KEY_05_E5B8",
        "CANARY_FYERS_SEC_06_F4A7",
        "CANARY_TG_BOT_07_1396",
        "CANARY_SMTP_PASS_08_2285",
        "CANARY_RCLONE_09_3174",
        "CANARY_AUTH_SIGN_10_4063",
        "CANARY_TRANSIT_11_5952",
        "CANARY_SNAP_PASS_12_6841",
    ];

    let totp1 = gw.auth.ensure_test_owner_and_current_totp().await.unwrap();

    // 1. Initialize -> 200 + Cache-Control: no-store
    let init_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/vault/initialize")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &totp1)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(init_r.status(), StatusCode::OK);
    assert_eq!(init_r.headers().get("cache-control").unwrap(), "no-store");
    let init_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(init_r.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    let shares = init_json["shares"].as_array().unwrap();
    assert_eq!(shares.len(), 3);

    // 2. Unseal 1/2 -> reset -> verify progress reset -> unseal 1/2 -> 2/2
    let first_share = shares[0].as_str().unwrap();
    let u1 = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/vault/unseal")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"share": first_share}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(u1.status(), StatusCode::OK);
    assert_eq!(u1.headers().get("cache-control").unwrap(), "no-store");
    let u1_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(u1.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    assert_eq!(u1_json["seal_progress"][0].as_u64().unwrap_or(0), 1);

    let reset_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/vault/unseal/reset")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reset_r.status(), StatusCode::OK);
    assert_eq!(reset_r.headers().get("cache-control").unwrap(), "no-store");
    let reset_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(reset_r.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    assert_eq!(reset_json["seal_progress"][0].as_u64().unwrap_or(99), 0);

    for share in shares.iter().take(2) {
        let u = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/vault/unseal")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({"share": share.as_str().unwrap()}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(u.status(), StatusCode::OK);
        assert_eq!(u.headers().get("cache-control").unwrap(), "no-store");
        captured_outputs.push_str(&String::from_utf8_lossy(
            &to_bytes(u.into_body(), 1024 * 1024).await.unwrap(),
        ));
    }
    assert!(!gw.vault.current_health().sealed);

    // 3. Write-only PUT across all 5 domains with canaries 01..11
    let puts = [
        (
            "broker_dhan",
            serde_json::json!({"fields":{"api_key":canaries[0],"api_secret":canaries[1]}}),
        ),
        (
            "broker_zerodha",
            serde_json::json!({"fields":{"api_key":canaries[2],"api_secret":canaries[3]}}),
        ),
        (
            "broker_fyers",
            serde_json::json!({"fields":{"api_key":canaries[4],"api_secret":canaries[5]}}),
        ),
        (
            "alert_telegram",
            serde_json::json!({"fields":{"bot_token":canaries[6]}}),
        ),
        (
            "alert_smtp",
            serde_json::json!({"fields":{"password":canaries[7]}}),
        ),
        (
            "backup_rclone",
            serde_json::json!({"fields":{"passphrase":canaries[8]}}),
        ),
        (
            "internal_auth_signing",
            serde_json::json!({"fields":{"key":canaries[9]}}),
        ),
        (
            "tls_transit_signer",
            serde_json::json!({"fields":{"key":canaries[10]}}),
        ),
    ];
    for (id, payload) in puts {
        let code = gw.auth.next_totp_code().unwrap();
        let r = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/api/v1/vault/secrets/{id}"))
                    .header("x-api-key", &api_key)
                    .header("x-totp-code", &code)
                    .header("content-type", "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        captured_outputs.push_str(&String::from_utf8_lossy(
            &to_bytes(r.into_body(), 1024 * 1024).await.unwrap(),
        ));
    }

    // 4. Partial rotation on broker_dhan + rollback to version 1
    let rot_code = gw.auth.next_totp_code().unwrap();
    let rot = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/vault/secrets/broker_dhan")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &rot_code)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"fields":{"api_key":"","api_secret":"ROTATED_DHAN_SEC_9999"}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rot.status(), StatusCode::OK);

    let rb_code = gw.auth.next_totp_code().unwrap();
    let rb = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/vault/secrets/broker_dhan/rollback")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &rb_code)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"target_version":1}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rb.status(), StatusCode::OK);
    captured_outputs.push_str(&String::from_utf8_lossy(
        &to_bytes(rb.into_body(), 1024 * 1024).await.unwrap(),
    ));

    // 5. Create encrypted USB Raft snapshot (canary 12) + verify + RACE-32 stale .tmp check
    let _ = std::fs::create_dir_all(&gw.vault.snapshot_dir);
    let stale_tmp = gw.vault.snapshot_dir.join("interrupted.snap.enc.tmp");
    let _ = std::fs::write(&stale_tmp, b"partial-write");
    let snap_code = gw.auth.next_totp_code().unwrap();
    let snap_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/vault/snapshots")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &snap_code)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"passphrase": canaries[11], "storage_target": "usb_vault"})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(snap_r.status(), StatusCode::OK);
    assert!(!stale_tmp.exists(), "RACE-32 stale .tmp should be cleaned");
    let snap_bytes = to_bytes(snap_r.into_body(), 1024 * 1024).await.unwrap();
    captured_outputs.push_str(&String::from_utf8_lossy(&snap_bytes));
    let snap_json: serde_json::Value = serde_json::from_slice(&snap_bytes).unwrap();
    let snap_id = snap_json["snapshot_id"].as_str().unwrap();

    let ver_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/vault/snapshots/{snap_id}/verify"))
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"passphrase": canaries[11]}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ver_r.status(), StatusCode::OK);
    captured_outputs.push_str(&String::from_utf8_lossy(
        &to_bytes(ver_r.into_body(), 1024 * 1024).await.unwrap(),
    ));

    // 6. RACE-28 lock contention -> holding op_lock rejects seal cleanly with 409
    {
        let _held = gw.vault.op_lock.try_acquire("snapshot").unwrap();
        let c = gw.auth.next_totp_code().unwrap();
        let contended = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/vault/seal")
                    .header("x-api-key", &api_key)
                    .header("x-totp-code", &c)
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(contended.status(), StatusCode::CONFLICT);
    }

    // 7. Open OMS position blocks seal with 409 OPEN_POSITIONS_EXIST
    gw.vault.set_open_positions(1);
    let seal_blocked_code = gw.auth.next_totp_code().unwrap();
    let seal_blocked = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/vault/seal")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &seal_blocked_code)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"force_after_emergency_stop":false}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(seal_blocked.status(), StatusCode::CONFLICT);

    // 8. Query all read endpoints & WS payload -> scan for 0/12 canary leakage!
    for uri in [
        "/api/v1/vault/health",
        "/api/v1/vault/secrets",
        "/api/v1/vault/secrets/broker_dhan/versions",
        "/api/v1/vault/policies",
        "/api/v1/vault/snapshots",
        "/api/v1/vault/audit-events",
        "/ws/v1/vault/status",
    ] {
        let r = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK, "failed GET {uri}");
        captured_outputs.push_str(&String::from_utf8_lossy(
            &to_bytes(r.into_body(), 1024 * 1024).await.unwrap(),
        ));
    }

    for (idx, canary) in canaries.iter().enumerate() {
        assert!(
            !captured_outputs.contains(canary),
            "SECURITY LEAK: canary #{idx} (`{canary}`) appeared in Vault API/WS/audit outputs!"
        );
    }
    let _ = std::fs::remove_dir_all(&gw.vault.snapshot_dir);
}

#[test]
fn vault_usb_recovery_kit_roundtrip_rate_limit_keyfile_cap_and_cswsh_rejection() {
    let handle = std::thread::Builder::new()
        .name("vault-security-e2e".to_string())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(vault_security_e2e_inner());
        })
        .unwrap();
    handle.join().unwrap();
}

async fn vault_security_e2e_inner() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();
    let totp = gw.auth.ensure_test_owner_and_current_totp().await.unwrap();

    // Initialize to get 3 valid shares
    let init_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/vault/initialize")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &totp)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(init_r.status(), StatusCode::OK);
    let init_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(init_r.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    let shares: Vec<String> = init_json["shares"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(shares.len(), 3);

    // 1. GET /api/v1/vault/usb-status returns 200 + Cache-Control: no-store
    let usb_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/vault/usb-status")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(usb_r.status(), StatusCode::OK);
    assert_eq!(usb_r.headers().get("cache-control").unwrap(), "no-store");

    // 2. POST /api/v1/vault/recovery-kit/usb -> generates encrypted kit
    let kit_pass = "StrongVaultRecoveryPass!2026";
    let kit_code = gw.auth.next_totp_code().unwrap();
    let kit_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/vault/recovery-kit/usb")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &kit_code)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "shares": shares,
                        "passphrase": kit_pass,
                        "write_to_usb": false
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(kit_r.status(), StatusCode::OK);
    assert_eq!(kit_r.headers().get("cache-control").unwrap(), "no-store");
    let kit_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(kit_r.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    let kit_b64 = kit_json["kit_b64"].as_str().unwrap();
    assert!(!kit_b64.is_empty());

    // 3. POST /api/v1/vault/unseal-usb with the exported kit unseals the vault
    let unseal_usb_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/vault/unseal-usb")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "keyfile_b64": kit_b64,
                        "passphrase": kit_pass
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unseal_usb_r.status(), StatusCode::OK);
    assert_eq!(
        unseal_usb_r.headers().get("cache-control").unwrap(),
        "no-store"
    );
    assert!(!gw.vault.current_health().sealed);

    // 4. Oversized keyfile_b64 (> 256 KiB) rejected with 400 ERR_KEYFILE_TOO_LARGE
    let oversized_b64 = "A".repeat((256 * 1024 * 4 / 3) + 128);
    let big_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/vault/unseal-usb")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "keyfile_b64": oversized_b64,
                        "passphrase": kit_pass
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(big_r.status(), StatusCode::BAD_REQUEST);
    let big_body = to_bytes(big_r.into_body(), 1024 * 1024).await.unwrap();
    assert!(String::from_utf8_lossy(&big_body).contains("ERR_KEYFILE_TOO_LARGE"));

    // 5. CSWSH cross-origin check on GET /ws/v1/vault/status rejects evil Origin with 403
    let cswsh_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/ws/v1/vault/status")
                .header("x-api-key", &api_key)
                .header("origin", "https://evil.example.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cswsh_r.status(), StatusCode::FORBIDDEN);
    assert_eq!(cswsh_r.headers().get("cache-control").unwrap(), "no-store");

    // 6. Rate limiting on POST /api/v1/vault/unseal (10/min) returns 429 + Retry-After
    let mut saw_429 = false;
    for _ in 0..12 {
        let rl_r = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/vault/unseal")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({"share": shares[0]}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rl_r.headers().get("cache-control").unwrap(), "no-store");
        if rl_r.status() == StatusCode::TOO_MANY_REQUESTS {
            assert!(
                rl_r.headers().get("retry-after").is_some(),
                "429 response must include Retry-After header"
            );
            saw_429 = true;
            break;
        }
    }
    assert!(saw_429, "expected 429 Too Many Requests after 10/min burst");

    let _ = std::fs::remove_dir_all(&gw.vault.snapshot_dir);
}
