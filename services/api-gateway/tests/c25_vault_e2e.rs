#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p5-f2-t11`: C25 OpenBao Secret Vault Control Center E2E lifecycle, `RACE-28` lock contention,
//! `RACE-32` interrupted USB `.tmp` recovery, `409 OPEN_POSITIONS_EXIST` seal guard, and 12-canary
//! `0/12` zero-leak sweep across HTTP responses, WS payload, audit log, and snapshot metadata.

use api_gateway::build_phase2_test_gateway;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use tower::ServiceExt as _;

#[tokio::test]
async fn c25_vault_lifecycle_race28_409_seal_guard_and_12_canary_zero_leak_sweep() {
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

    // 2. Unseal 1/2 -> 2/2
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

    // 7. Open C02 position blocks seal with 409 OPEN_POSITIONS_EXIST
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
            "SECURITY LEAK: canary #{idx} (`{canary}`) appeared in C25 API/WS/audit outputs!"
        );
    }
    let _ = std::fs::remove_dir_all(&gw.vault.snapshot_dir);
}
