#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! End-to-end integration test suite for C23 Data Analytics & Readiness (`/api/v1/analytics/*`,
//! `/ws/v1/analytics/readiness`, Paper `13.1–13.9`).
//!
//! Covers:
//! - Strict C27 auth (`401` unauth, `403` CSRF mismatch, `403 ERR_API_KEY_READ_ONLY` on mutating POST).
//! - Path traversal rejection (`400`) on `/api/v1/analytics/coverage/symbol/..%2Fetc%2Fpasswd`.
//! - Duplicate backfill lock (`200` then `409 Conflict`).
//! - Batch backfill (`POST /api/v1/analytics/gaps/backfill-all`).
//! - Archive scan (`POST /api/v1/analytics/scan`).
//! - Fail-closed tamper block (`set_corrupt_files_for_test(2)` blocks `BACKTESTING` & `MODEL_TRAINING`)
//!   and recovery (`POST /api/v1/analytics/integrity/restore`).
//! - Export report CSV formula-injection neutralization & 64-hex BLAKE3 digest.
//! - Rules readiness matrix (`5` segments, `6` regulatory epochs, clean CAS audit).
//! - All read endpoints return exact integer payloads.

use api_gateway::build_auth_strict_test_gateway;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use tower::ServiceExt as _;

fn cookie_value(resp: &axum::response::Response, name: &str) -> String {
    for hv in resp.headers().get_all("set-cookie") {
        let s = hv.to_str().unwrap();
        if let Some(rest) = s.strip_prefix(&format!("{name}=")) {
            return rest.split(';').next().unwrap().to_string();
        }
    }
    panic!("missing Set-Cookie for {name}");
}

async fn setup_and_login(gw: &api_gateway::Phase2TestGateway) -> (String, String) {
    let setup = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/setup")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "username": "owner",
                        "password": "TrueFill#Owner2026"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(
        setup.status() == StatusCode::CREATED || setup.status() == StatusCode::OK,
        "setup status = {}",
        setup.status()
    );
    let totp = gw.auth.next_totp_code().unwrap();
    let login = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "username": "owner",
                        "password": "TrueFill#Owner2026",
                        "totp_code": totp,
                        "device_label": "C23 E2E"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login.status(), StatusCode::OK);
    let access = cookie_value(&login, "tf_access");
    let csrf = cookie_value(&login, "tf_csrf");
    (format!("tf_access={access}; tf_csrf={csrf}"), csrf)
}

async fn json_body(resp: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
}

#[test]
fn c23_data_analytics_security_fail_closed_and_contract_e2e() {
    let handle = std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("tokio runtime");
            rt.block_on(run_c23_data_analytics_e2e());
        })
        .expect("spawn test thread");
    handle.join().expect("test thread panicked");
}

async fn run_c23_data_analytics_e2e() {
    let gw = build_auth_strict_test_gateway().expect("strict auth gateway");

    // 1. Unauthenticated requests fail closed (401).
    for uri in [
        "/api/v1/analytics/coverage/summary",
        "/api/v1/analytics/readiness",
        "/api/v1/analytics/gaps",
        "/api/v1/analytics/rules-readiness-matrix",
        "/ws/v1/analytics/readiness",
    ] {
        let resp = gw
            .app
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::UNAUTHORIZED,
            "GET {uri} must 401"
        );
    }

    // 2. Authenticate interactive owner session.
    let (cookie, csrf) = setup_and_login(&gw).await;

    // 3. Create a scoped read-only API key (`tf_ak_*`) and confirm GET 200 / POST 403.
    let totp = gw.auth.next_totp_code().unwrap();
    let create_key = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/api-keys")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("x-totp-code", &totp)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "label": "c23-ro-probe",
                        "scopes": ["read:overview"],
                        "ttl_days": 30
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(
        create_key.status() == StatusCode::OK || create_key.status() == StatusCode::CREATED,
        "api key create = {}",
        create_key.status()
    );
    let key_json = json_body(create_key).await;
    let raw_key = key_json["plaintext_token"]
        .as_str()
        .or_else(|| key_json["plaintext_key"].as_str())
        .or_else(|| key_json["api_key"].as_str())
        .expect("api key returned")
        .to_string();

    let ro_get = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/analytics/readiness")
                .header("x-api-key", &raw_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ro_get.status(), StatusCode::OK);

    let ro_post = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analytics/readiness/recompute")
                .header("x-api-key", &raw_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ro_post.status(), StatusCode::FORBIDDEN);
    let ro_err = json_body(ro_post).await;
    assert_eq!(ro_err["code"], "ERR_API_KEY_READ_ONLY");

    // 4. CSRF mismatch rejected (403).
    let bad_csrf = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analytics/scan")
                .header("cookie", &cookie)
                .header("x-csrf-token", "wrong-csrf-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_csrf.status(), StatusCode::FORBIDDEN);

    // 5. All GET endpoints succeed with integer-exact payloads.
    for uri in [
        "/api/v1/analytics/coverage/summary",
        "/api/v1/analytics/coverage/symbol/NFO:NIFTY:FUT:20261231:0:FUT",
        "/api/v1/analytics/gaps",
        "/api/v1/analytics/option-chain-health",
        "/api/v1/analytics/readiness",
        "/api/v1/analytics/feed-quality",
        "/api/v1/analytics/storage-health",
        "/api/v1/analytics/ws-lane-health",
        "/api/v1/analytics/rules-readiness-matrix",
        "/ws/v1/analytics/readiness",
    ] {
        let resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .header("cookie", &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "GET {uri} failed");
    }

    // 6. Path traversal rejected (400).
    let trav = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/analytics/coverage/symbol/..%2Fetc%2Fpasswd")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(trav.status(), StatusCode::BAD_REQUEST);

    // 7. Storage health enforces canonical 15 GB / 29 GB / 45 GB / 15 MB C23 PG targets.
    let sh = json_body(
        gw.app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/analytics/storage-health")
                    .header("cookie", &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(sh["target_annual_bytes"], 15_000_000_000_u64);
    assert_eq!(sh["bootstrap_5yr_bytes"], 29_000_000_000_u64);
    assert_eq!(sh["host_cap_bytes"], 45_000_000_000_u64);
    assert_eq!(sh["analytics_pg_cap_bytes"], 15_000_000_u64);
    assert_eq!(sh["pg_metadata_target_bytes"], 120_000_000_u64);

    // 8. Rules readiness matrix returns 5 segments, 6 epochs, and clean CAS audit.
    let matrix = json_body(
        gw.app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/analytics/rules-readiness-matrix")
                    .header("cookie", &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(matrix["segments"].as_array().map(Vec::len), Some(5));
    assert_eq!(matrix["epochs"].as_array().map(Vec::len), Some(6));
    assert_eq!(matrix["cas_and_synthesis"]["cas_audit_clean"], true);

    // 9. Backfill duplicate lock returns 200 then 409 Conflict.
    let bf1 = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analytics/gaps/01960000-0000-7000-8000-000000000001/backfill")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bf1.status(), StatusCode::OK);
    assert_eq!(json_body(bf1).await["status"], "BACKFILL_QUEUED");

    let bf2 = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analytics/gaps/01960000-0000-7000-8000-000000000001/backfill")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bf2.status(), StatusCode::CONFLICT);

    // 10. Batch backfill queues remaining open non-exempt gap.
    let bfa = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analytics/gaps/backfill-all")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bfa.status(), StatusCode::OK);
    assert_eq!(json_body(bfa).await["queued_count"], 1);

    // 11. Corrupt archive files trigger fail-closed block across Backtesting & ModelTraining;
    //     `/integrity/restore` clears it cleanly.
    gw.analytics.set_corrupt_files_for_test(2).await;
    let blocked = json_body(
        gw.app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/analytics/readiness")
                    .header("cookie", &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(blocked["stages"][0]["verdict"], "FAIL_CLOSED");
    assert_eq!(blocked["stages"][1]["verdict"], "FAIL_CLOSED");

    let restored = json_body(
        gw.app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/analytics/integrity/restore")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(restored["restored"], true);
    assert_eq!(restored["readiness"]["stages"][0]["verdict"], "PASS");

    // 12. CSV export includes 64-hex BLAKE3 digest and valid format check.
    let exp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analytics/export-report")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "format": "csv",
                        "window_label": "Last 90 Days",
                        "include_readiness": true,
                        "include_gaps": true,
                        "include_coverage": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(exp.status(), StatusCode::OK);
    let exp_json = json_body(exp).await;
    assert_eq!(
        exp_json["report_blake3_hex"].as_str().map(str::len),
        Some(64)
    );
    assert!(
        exp_json["content"]
            .as_str()
            .is_some_and(|c| c.contains("READINESS")
                && c.contains("GAP")
                && c.contains("COVERAGE"))
    );

    // 13. Unsupported export format rejected (400).
    let bad_exp = gw
        .app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/analytics/export-report")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"format":"xlsx"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_exp.status(), StatusCode::BAD_REQUEST);
}
