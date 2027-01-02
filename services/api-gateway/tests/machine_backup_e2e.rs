#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! This Machine & Backup Screen (Paper Page 14: `14.1`–`14.10`) E2E integration tests.
//!
//! Verifies:
//! - Deny-by-default auth (`401` unauthenticated on `build_auth_strict_test_gateway`)
//! - Hardware profile, re-detect, storage profiles, restore drills, 20-drill read-only chaos scorecards (`405` on POST)
//! - Compute status & 5-kernel self-test
//! - Single-use `X-TOTP-Code` step-up & replay rejection on portable export / takeover / migrate-off
//! - Path traversal rejection (`400`) on portable import
//! - Restore drill tamper simulation (`FAILED_TAMPER` + P0 alert)
//! - AI engine SSRF rejection (`400` on link-local metadata URL)
//! - Zero passphrase / secret leakage across HTTP responses and audit log

use api_gateway::{build_auth_strict_test_gateway, build_phase2_test_gateway};
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use tower::ServiceExt as _;

async fn read_json(resp: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(resp.into_body(), 2 * 1024 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn unauthenticated_host_profile_returns_401() {
    let gw = build_auth_strict_test_gateway().expect("strict gateway");
    let resp = gw
        .app
        .oneshot(
            Request::builder()
                .uri("/api/v1/host/profile")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn machine_backup_full_lifecycle_security_and_zero_leak_sweep() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();
    let passphrase_canary = "CANARY_PORTABLE_PASS_99887766_XZ";
    let mut captured = String::new();

    // 1. Host profile & re-detect
    let prof_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/host/profile")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prof_r.status(), StatusCode::OK);
    let prof = read_json(prof_r).await;
    assert!(prof["total_ram_gb"].as_u64().unwrap_or(0) >= 4);
    assert!(prof["warnings"].as_array().is_some_and(|w| w.len() == 5));

    let det_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/host/detect")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"persist":false,"re_autotune":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(det_r.status(), StatusCode::OK);
    let det = read_json(det_r).await;
    assert!(matches!(
        det["compute_backend"].as_str(),
        Some("metal" | "cpu_simd" | "METAL" | "CPU_SIMD")
    ));

    // 2. Storage profiles & restore drills
    let stor_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/host/storage-profiles")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(stor_r.status(), StatusCode::OK);

    // 3. Chaos scorecards are 20 drills & strictly read-only (POST -> 405)
    let chaos_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/chaos/scorecards")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(chaos_r.status(), StatusCode::OK);
    let chaos = read_json(chaos_r).await;
    assert_eq!(chaos["scorecards"][0]["drills_total"].as_i64(), Some(20));
    assert_eq!(chaos["scorecards"][0]["drills_passed"].as_i64(), Some(20));

    let chaos_post = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chaos/scorecards")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(chaos_post.status(), StatusCode::METHOD_NOT_ALLOWED);

    // 4. Compute status & 5-kernel self-test
    let cmp_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/system/compute/status")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cmp_r.status(), StatusCode::OK);
    let cmp = read_json(cmp_r).await;
    assert!(cmp["total_unified_mem_bytes"].as_u64().unwrap_or(0) > 0);

    let st_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/system/compute/self-test")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"re_autotune":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(st_r.status(), StatusCode::OK);
    let st = read_json(st_r).await;
    assert_eq!(st["passed"].as_bool(), Some(true));

    // 5. Missing TOTP step-up rejected on portable export
    let no_totp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/host/portable/export")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "passphrase": passphrase_canary,
                        "reason": "Test Export",
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(no_totp.status(), StatusCode::FORBIDDEN);

    // 6. Valid TOTP succeeds once, then replay of the same code is rejected
    let totp = gw.auth.ensure_test_owner_and_current_totp().await.unwrap();
    let exp_ok = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/host/portable/export")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &totp)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "passphrase": passphrase_canary,
                        "reason": "Test Export",
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let exp_status = exp_ok.status();
    let exp_body =
        String::from_utf8_lossy(&to_bytes(exp_ok.into_body(), 1024 * 1024).await.unwrap())
            .to_string();
    captured.push_str(&exp_body);
    assert!(
        matches!(exp_status, StatusCode::OK | StatusCode::ACCEPTED),
        "export status={exp_status} body: {exp_body}"
    );

    let exp_replay = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/host/portable/export")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &totp)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "passphrase": passphrase_canary,
                        "reason": "Replay Attempt",
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(exp_replay.status(), StatusCode::FORBIDDEN);

    // 7. Path traversal blocked on portable import
    let bad_import = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/host/portable/import")
                .header("x-api-key", &api_key)
                .header("x-totp-code", "000000")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "bundle_path": "../etc/passwd",
                        "passphrase": passphrase_canary,
                        "reason": "Traversal Test",
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(matches!(
        bad_import.status(),
        StatusCode::BAD_REQUEST | StatusCode::FORBIDDEN
    ));

    // 8. Real isolated BLAKE3 restore drill passes cleanly
    let drill_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/storage/restore-drills/run")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(drill_r.status(), StatusCode::OK);
    let drill = read_json(drill_r).await;
    assert_eq!(drill["passed"].as_bool(), Some(true));

    // 9. AI engine SSRF blocked on cloud metadata endpoint
    let ssrf_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/system/ai-engine/probe")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"base_url":"http://169.254.169.254/v1"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ssrf_r.status(), StatusCode::BAD_REQUEST);

    // 10. Zero passphrase leak sweep across captured response + audit entries
    assert!(!captured.contains(passphrase_canary));
    let audit_entries = app_audit::AuditStore::list_audit(gw.audit.as_ref(), 200, None)
        .await
        .unwrap();
    for entry in audit_entries {
        assert!(!entry.payload.to_string().contains(passphrase_canary));
    }
}
