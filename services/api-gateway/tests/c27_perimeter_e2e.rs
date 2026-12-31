#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p5-f1-t13`: C27 Global Zero-Trust Perimeter 7-scenario E2E security suite:
//! 1. Singleton `/setup` succeeds once (`201`), second `/setup` returns `403` (`RACE-31`).
//! 2. Login succeeds while OpenBao reports `sealed = true` (`ADR-C27-02` zero boot deadlock).
//! 3. 100% unauthenticated sweep across non-public routes returns `401 Unauthorized`.
//! 4. Cookie-authenticated mutation without `X-CSRF-Token` returns `403 Forbidden`.
//! 5. `RACE-30`: concurrent refresh within `5 s` succeeds idempotently; replay past `5 s`
//!    revokes the entire `family_id` and invalidates active access tokens immediately.
//! 6. Idle-locked session rejects `/api/v1/portfolio` with `423 Locked` while `POST /oob-kill/trip`
//!    completes in `< 100 ms` (`200 OK`).
//! 7. Scoped read-only `tf_ak_*` API key succeeds (`200`) on `GET /api/v1/monitor/health` and gets
//!    `403 Forbidden` on any mutating route.

use std::sync::atomic::Ordering;
use std::time::Instant;

use api_gateway::build_c27_strict_test_gateway;
use app_auth::session_store::RefreshOutcome;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use chrono::{Duration, Utc};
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

#[tokio::test]
async fn c27_zero_trust_perimeter_all_7_security_scenarios() {
    let gw = build_c27_strict_test_gateway().expect("strict c27 gateway");
    // Explicitly mark OpenBao sealed BEFORE setup & login (ADR-C27-02)
    gw.auth.openbao_sealed_flag.store(true, Ordering::SeqCst);

    // 1. First-run /setup succeeds once; second /setup -> 403 RACE-31
    let setup_payload = r#"{"username":"solo_owner","password":"TrueFill#2026Secure"}"#;
    let setup1 = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/setup")
                .header("content-type", "application/json")
                .body(Body::from(setup_payload))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(setup1.status(), StatusCode::CREATED);

    let setup2 = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/setup")
                .header("content-type", "application/json")
                .body(Body::from(setup_payload))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(setup2.status(), StatusCode::FORBIDDEN);

    // 2. Login succeeds while OpenBao is sealed (ADR-C27-02)
    let login_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"username":"solo_owner","password":"TrueFill#2026Secure"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_resp.status(), StatusCode::OK);
    let access_tok = cookie_value(&login_resp, "tf_access");
    let refresh_tok = cookie_value(&login_resp, "tf_refresh");
    let csrf_tok = cookie_value(&login_resp, "tf_csrf");
    let login_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(login_resp.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    assert_eq!(login_json["vault_sealed"], true);
    let cookie_hdr =
        format!("tf_access={access_tok}; tf_refresh={refresh_tok}; tf_csrf={csrf_tok}");

    // 3. Unauthenticated sweep across non-public API routes returns 100% 401
    for protected_path in [
        "/api/v1/auth/me",
        "/api/v1/auth/sessions",
        "/api/v1/auth/api-keys",
        "/api/v1/auth/security-events",
        "/api/v1/vault/health",
        "/api/v1/vault/secrets",
        "/api/v1/vault/policies",
        "/api/v1/portfolio",
        "/api/v1/monitor/health",
        "/api/v1/regime/state",
        "/api/v1/risk/premarket-plan",
        "/api/v1/allocation/top20-queue",
    ] {
        let r = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(protected_path)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            r.status(),
            StatusCode::UNAUTHORIZED,
            "expected 401 on unauthenticated {protected_path}"
        );
    }

    // 4. Mutation without X-CSRF-Token returns 403
    let missing_csrf = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/lock")
                .header("cookie", &cookie_hdr)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing_csrf.status(), StatusCode::FORBIDDEN);

    // 5. RACE-30: two refreshes within 5s succeed; replaying old token at t + 6s revokes family!
    let t_rot = Utc::now();
    let r1 = gw
        .auth
        .sessions
        .rotate_refresh(&refresh_tok, "127.0.0.1", t_rot)
        .await
        .unwrap();
    let new_bundle = match r1 {
        RefreshOutcome::Rotated(b) => b,
        RefreshOutcome::ReuseAttackFamilyRevoked { .. } => {
            panic!("unexpected revoke on first rotate")
        }
    };
    let r_grace = gw
        .auth
        .sessions
        .rotate_refresh(&refresh_tok, "127.0.0.1", t_rot + Duration::seconds(2))
        .await
        .unwrap();
    assert!(matches!(r_grace, RefreshOutcome::Rotated(ref b) if b.grace_reused));

    let r_replay = gw
        .auth
        .sessions
        .rotate_refresh(&refresh_tok, "198.51.100.99", t_rot + Duration::seconds(6))
        .await
        .unwrap();
    assert!(matches!(
        r_replay,
        RefreshOutcome::ReuseAttackFamilyRevoked {
            sessions_revoked: 1,
            ..
        }
    ));
    // Revoked family's latest access token is immediately rejected with 401
    let revoked_check = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/portfolio")
                .header(
                    "cookie",
                    format!("tf_access={}", new_bundle.access_token.expose()),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(revoked_check.status(), StatusCode::UNAUTHORIZED);

    // Sign back in for scenarios 6 & 7
    let login2 = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"username":"solo_owner","password":"TrueFill#2026Secure"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login2.status(), StatusCode::OK);
    let access2 = cookie_value(&login2, "tf_access");
    let csrf2 = cookie_value(&login2, "tf_csrf");
    let cookie2 = format!("tf_access={access2}; tf_csrf={csrf2}");

    // Mint a scoped read:metrics API key BEFORE locking
    let totp_code = gw.auth.next_totp_code().unwrap();
    let create_key = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/api-keys")
                .header("cookie", &cookie2)
                .header("x-csrf-token", &csrf2)
                .header("x-totp-code", &totp_code)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"label":"Monitor","scopes":["read:metrics"]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_key.status(), StatusCode::CREATED);
    let key_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(create_key.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    let raw_api_key = key_json["plaintext_token"].as_str().unwrap().to_string();

    // 6. Lock session -> /api/v1/portfolio returns 423 Locked, while POST /oob-kill/trip < 100ms!
    let lock_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/lock")
                .header("cookie", &cookie2)
                .header("x-csrf-token", &csrf2)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(lock_r.status(), StatusCode::OK);

    let locked_port = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/portfolio")
                .header("cookie", &cookie2)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(locked_port.status(), StatusCode::LOCKED);

    let t_start = Instant::now();
    let kill_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oob-kill/trip")
                .header("cookie", &cookie2)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"scope":"GLOBAL","reason":"locked_session_drill"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let elapsed_ms = t_start.elapsed().as_millis();
    assert_eq!(kill_r.status(), StatusCode::OK);
    assert!(
        elapsed_ms < 100,
        "Emergency Stop while idle-locked took {elapsed_ms}ms (>= 100ms SLA)"
    );

    // 7. Scoped read-only API key succeeds on GET /api/v1/monitor/health (200) and gets 403 on write!
    let key_read = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/monitor/health")
                .header("authorization", format!("Bearer {raw_api_key}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(key_read.status(), StatusCode::OK);

    let key_write = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/vault/seal")
                .header("authorization", format!("Bearer {raw_api_key}"))
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(key_write.status(), StatusCode::FORBIDDEN);
}
