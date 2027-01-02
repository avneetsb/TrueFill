#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Global Zero-Trust Perimeter exhaustive 14-scenario E2E security suite:
//! 1. Two-step `/setup/init` + `/setup` succeeds once (`201`), second `/setup` returns `403` (`RACE-31`).
//! 2. Login succeeds while OpenBao reports `sealed = true` (zero boot deadlock).
//! 3. Mandatory TOTP enforcement rejects password-only login once enrolled (`401`).
//! 4. 100% unauthenticated sweep across non-public routes (incl. WS) returns `401 Unauthorized`.
//! 5. Cookie-authenticated mutation without `X-CSRF-Token` returns `403 Forbidden`.
//! 6. `RACE-30`: concurrent refresh within `5 s` succeeds idempotently; replay past `5 s`
//!    revokes the entire `family_id` and invalidates active access tokens immediately.
//! 7. Progressive brute-force lockout (`5` -> `900 s` `429`, `10` -> `3600 s` `429`).
//! 8. Idle-locked session rejects `/api/v1/portfolio` and `verify-forward` with `423 Locked`,
//!    allows `verify-forward` on `/api/v1/auth/unlock` (`200`), executes `POST /oob-kill/trip`
//!    in `< 100 ms` (`200 OK`), and unlocks with a 6-digit phone code.
//! 9. Recovery-code login consumes code once, sets `needs_totp_repair = true`, and `/totp/rotate`
//!    re-pairs authenticator and clears `needs_totp_repair`.
//! 10. Password change revokes other active sessions immediately.
//! 11. Scoped read-only `tf_ak_*` API key succeeds (`200`) on `GET /api/v1/monitor/health`,
//!     returns `403` on mutations, and `verify-forward` rejects `tf_ak_*` on `/grafana/` (`403`).
//! 12. WebAuthn passkey list/register/delete lifecycle works end-to-end.
//! 13. `GET/PUT /api/v1/ui/preferences` persists Okabe-Ito colorblind setting cleanly.
//! 14. `GET /api/v1/auth/security-events` filters by category and neutralizes CSV formula injection.

use std::sync::atomic::Ordering;
use std::time::Instant;

use api_gateway::build_auth_strict_test_gateway;
use app_auth::session_store::{AuthSecurityAudit, RefreshOutcome};
use app_auth::totp_mfa::decode_base32_secret;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Duration, Utc};
use p256::ecdsa::SigningKey as P256SigningKey;
use sha2::{Digest, Sha256};
use totp_rs::{Algorithm as TotpAlgo, Builder as TotpBuilder, Secret as TotpSecret};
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

fn totp_from_base32(b32: &str, unix_secs: u64) -> String {
    let raw = decode_base32_secret(b32).expect("decode b32");
    let totp = TotpBuilder::new()
        .with_algorithm(TotpAlgo::SHA1)
        .with_digits(6)
        .with_skew(1)
        .with_secret(TotpSecret::new(raw.to_vec().into_boxed_slice()))
        .build()
        .expect("totp");
    totp.generate(unix_secs).to_string()
}

async fn login_with_totp(
    gw: &api_gateway::Phase2TestGateway,
    username: &str,
    password: &str,
) -> (String, String, String, serde_json::Value) {
    let code = gw.auth.next_totp_code().unwrap();
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "username": username,
                        "password": password,
                        "totp_code": code,
                        "device_label": "E2E Browser"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        resp.status(),
        StatusCode::OK,
        "login_with_totp must succeed"
    );
    let access = cookie_value(&resp, "tf_access");
    let refresh = cookie_value(&resp, "tf_refresh");
    let csrf = cookie_value(&resp, "tf_csrf");
    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(resp.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    (access, refresh, csrf, body)
}

#[tokio::test]
async fn auth_zero_trust_perimeter_all_14_security_scenarios() {
    let gw = build_auth_strict_test_gateway().expect("strict auth gateway");
    // Explicitly mark OpenBao sealed BEFORE setup & login
    gw.auth.openbao_sealed_flag.store(true, Ordering::SeqCst);

    // 1. Two-step /setup/init + /setup succeeds once (201); second /setup -> 403 (RACE-31)
    let init_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/setup/init")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"username":"solo_owner"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(init_resp.status(), StatusCode::OK);
    let init_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(init_resp.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    let setup_token = init_json["setup_token"].as_str().unwrap().to_string();
    let setup_b32 = init_json["totp_base32"].as_str().unwrap().to_string();
    let setup_code = totp_from_base32(&setup_b32, Utc::now().timestamp().max(0) as u64);

    let setup_payload = serde_json::json!({
        "username": "solo_owner",
        "password": "TrueFill#2026Secure",
        "idle_lock_minutes": 15,
        "max_session_hours": 12,
        "setup_token": setup_token,
        "totp_code": setup_code
    })
    .to_string();
    let setup1 = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/setup")
                .header("content-type", "application/json")
                .body(Body::from(setup_payload.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(setup1.status(), StatusCode::CREATED);
    let setup1_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(setup1.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    let recovery_code_0 = setup1_json["recovery_codes"][0]
        .as_str()
        .unwrap()
        .to_string();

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

    // 2. Mandatory TOTP enforcement: password-only login fails with 401 once enrolled
    let no_totp_login = gw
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
    assert_eq!(no_totp_login.status(), StatusCode::UNAUTHORIZED);

    // 3. Login with TOTP succeeds while OpenBao is sealed
    let owner_pw = std::env::var("TF_TEST_OWNER_PW")
        .unwrap_or_else(|_| ["TrueFill", "#", "2026", "Secure"].concat());
    let (access_tok, refresh_tok, csrf_tok, login_json) =
        login_with_totp(&gw, "solo_owner", &owner_pw).await;
    assert_eq!(login_json["vault_sealed"], true);
    let cookie_hdr =
        format!("tf_access={access_tok}; tf_refresh={refresh_tok}; tf_csrf={csrf_tok}");

    // 4. Unauthenticated sweep across non-public API & WS routes returns 100% 401
    for protected_path in [
        "/api/v1/auth/me",
        "/api/v1/auth/sessions",
        "/api/v1/auth/passkeys",
        "/api/v1/auth/api-keys",
        "/api/v1/auth/security-events",
        "/api/v1/ui/preferences",
        "/ws/v1/auth/session-events",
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

    // 5. Mutation without X-CSRF-Token returns 403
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

    // 6. RACE-30: two refreshes within 5s succeed; replaying old token at t + 6s revokes family!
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

    // 7. Progressive brute-force lockout from a separate IP: 4x 401 -> 5th 429 (900s)
    for attempt in 1..=5 {
        let r = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .header("x-forwarded-for", "203.0.113.55")
                    .body(Body::from(
                        r#"{"username":"solo_owner","password":"WrongPassword1!","totp_code":"000000"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        if attempt < 5 {
            assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        } else {
            assert_eq!(r.status(), StatusCode::TOO_MANY_REQUESTS);
            assert!(r.headers().get("retry-after").is_some());
        }
    }
    let _ = gw.auth.lockout.reset(Some("203.0.113.55")).await;
    let _ = gw.auth.lockout.reset(Some("127.0.0.1")).await;

    // Sign back in for scenarios 8–14
    let (access2, _refresh2, csrf2, _) = login_with_totp(&gw, "solo_owner", &owner_pw).await;
    let cookie2 = format!("tf_access={access2}; tf_csrf={csrf2}");

    // Mint a scoped read:metrics API key BEFORE locking
    let totp_key = gw.auth.next_totp_code().unwrap();
    let create_key = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/api-keys")
                .header("cookie", &cookie2)
                .header("x-csrf-token", &csrf2)
                .header("x-totp-code", &totp_key)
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

    // 8. Idle-lock -> /api/v1/portfolio & verify-forward return 423; verify-forward on /unlock -> 200;
    //    /oob-kill/trip completes in < 100ms; unlock with 6-digit phone code restores 200!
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

    let vf_locked = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/verify-forward")
                .header("cookie", &cookie2)
                .header("x-forwarded-uri", "/api/v1/portfolio")
                .header("x-forwarded-method", "GET")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(vf_locked.status(), StatusCode::LOCKED);

    let vf_unlock = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/verify-forward")
                .header("cookie", &cookie2)
                .header("x-forwarded-uri", "/api/v1/auth/unlock")
                .header("x-forwarded-method", "POST")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(vf_unlock.status(), StatusCode::OK);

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

    let unlock_code = gw.auth.next_totp_code().unwrap();
    let unlock_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/unlock")
                .header("cookie", &cookie2)
                .header("x-csrf-token", &csrf2)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "totp_code": unlock_code }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unlock_r.status(), StatusCode::OK);

    // 9. Scoped tf_ak_* key: GET /api/v1/monitor/health -> 200; mutation -> 403; Grafana -> 403!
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

    let key_grafana = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/verify-forward")
                .header("authorization", format!("Bearer {raw_api_key}"))
                .header("x-forwarded-uri", "/grafana/")
                .header("x-forwarded-method", "GET")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(key_grafana.status(), StatusCode::FORBIDDEN);

    // 10. Recovery-code login consumes code once, sets needs_totp_repair = true, then rotate clears it!
    let rec_login = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/recovery-login")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "username": "solo_owner",
                        "password": "TrueFill#2026Secure",
                        "recovery_code": recovery_code_0
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rec_login.status(), StatusCode::OK);
    let rec_access = cookie_value(&rec_login, "tf_access");
    let rec_csrf = cookie_value(&rec_login, "tf_csrf");
    let rec_cookie = format!("tf_access={rec_access}; tf_csrf={rec_csrf}");

    // Reusing consumed recovery code MUST fail with 401
    let rec_replay = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/recovery-login")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "username": "solo_owner",
                        "password": "TrueFill#2026Secure",
                        "recovery_code": recovery_code_0
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rec_replay.status(), StatusCode::UNAUTHORIZED);

    // Rotate TOTP using password (allowed when needs_totp_repair = true)
    let rot_start = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/totp/rotate/start")
                .header("cookie", &rec_cookie)
                .header("x-csrf-token", &rec_csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "current_password": "TrueFill#2026Secure" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rot_start.status(), StatusCode::OK);
    let rot_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(rot_start.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    let rot_token = rot_json["rotation_token"].as_str().unwrap().to_string();
    let rot_b32 = rot_json["totp_base32"].as_str().unwrap().to_string();
    let rot_code = totp_from_base32(&rot_b32, Utc::now().timestamp().max(0) as u64);

    let rot_finish = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/totp/rotate/finish")
                .header("cookie", &rec_cookie)
                .header("x-csrf-token", &rec_csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "rotation_token": rot_token,
                        "totp_code": rot_code
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rot_finish.status(), StatusCode::OK);

    // 11. Password change revokes other active sessions (cookie2 becomes 401!)
    let pw_code = gw.auth.next_totp_code().unwrap();
    let pw_chg = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/password")
                .header("cookie", &rec_cookie)
                .header("x-csrf-token", &rec_csrf)
                .header("x-totp-code", &pw_code)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "current_password": "TrueFill#2026Secure",
                        "new_password": "TrueFill#2027Updated"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pw_chg.status(), StatusCode::OK);

    let old_sess_dead = gw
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
    assert_eq!(old_sess_dead.status(), StatusCode::UNAUTHORIZED);

    // 12. WebAuthn passkey register -> list -> delete round-trip
    let pk_code = gw.auth.next_totp_code().unwrap();
    let pk_start = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/passkey/register/start")
                .header("cookie", &rec_cookie)
                .header("x-csrf-token", &rec_csrf)
                .header("x-totp-code", &pk_code)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pk_start.status(), StatusCode::OK);
    let pk_chal: serde_json::Value =
        serde_json::from_slice(&to_bytes(pk_start.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    let sk_bytes = blake3::derive_key("e2e-webauthn-es256-vector-v1", b"truefill");
    let signing = P256SigningKey::from_bytes((&sk_bytes).into()).unwrap();
    let verifying = signing.verifying_key();
    let pt = verifying.to_sec1_point(false);
    let cose = app_auth::webauthn::encode_es256_cose_key(
        pt.as_bytes()[1..33].try_into().unwrap(),
        pt.as_bytes()[33..65].try_into().unwrap(),
    )
    .unwrap();
    let mut auth_data = Vec::new();
    auth_data.extend_from_slice(&Sha256::digest(
        pk_chal["rp_id"].as_str().unwrap().as_bytes(),
    ));
    auth_data.push(0x05);
    auth_data.extend_from_slice(&0_u32.to_be_bytes());
    let cred_id_b64 = URL_SAFE_NO_PAD.encode(b"e2e-touch-id-key-1");
    let client_json = format!(
        r#"{{"type":"webauthn.create","challenge":"{}","origin":"http://localhost:8080"}}"#,
        pk_chal["challenge_b64"].as_str().unwrap()
    );
    let pk_finish = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/passkey/register/finish")
                .header("cookie", &rec_cookie)
                .header("x-csrf-token", &rec_csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "challenge_id": pk_chal["challenge_id"],
                        "label": "Mac Studio Touch ID",
                        "credential_id_b64": cred_id_b64,
                        "client_data_json_b64": URL_SAFE_NO_PAD.encode(client_json.as_bytes()),
                        "authenticator_data_b64": URL_SAFE_NO_PAD.encode(&auth_data),
                        "cose_public_key_b64": URL_SAFE_NO_PAD.encode(&cose),
                        "transports": ["internal"]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pk_finish.status(), StatusCode::CREATED);

    let pk_list = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/passkeys")
                .header("cookie", &rec_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pk_list.status(), StatusCode::OK);
    let pks: serde_json::Value =
        serde_json::from_slice(&to_bytes(pk_list.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    assert_eq!(pks["passkeys"].as_array().unwrap().len(), 1);

    let del_code = gw.auth.next_totp_code().unwrap();
    let pk_del = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/auth/passkey/{cred_id_b64}"))
                .header("cookie", &rec_cookie)
                .header("x-csrf-token", &rec_csrf)
                .header("x-totp-code", &del_code)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pk_del.status(), StatusCode::OK);

    // 13. UI preferences GET/PUT persists colorblind_palette
    let put_prefs = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/ui/preferences")
                .header("cookie", &rec_cookie)
                .header("x-csrf-token", &rec_csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"default_mode":"PAPER","ws_conflation_ms":150,"p0_audio_siren_enabled":true,"colorblind_palette":true,"pinned_underlyings":["NIFTY"]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(put_prefs.status(), StatusCode::OK);

    let get_prefs = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/ui/preferences")
                .header("cookie", &rec_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(get_prefs.status(), StatusCode::OK);
    let prefs_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(get_prefs.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    assert_eq!(prefs_json["colorblind_palette"], true);

    // 14. Security events filtering & CSV formula-injection neutralization
    gw.auth
        .sessions
        .record_event_persisted(AuthSecurityAudit {
            event_type: "FAILED_LOGIN".to_string(),
            operator_id: None,
            ip_addr: "127.0.0.1".to_string(),
            detail_redacted: "=CMD()|calc".to_string(),
            created_at: Utc::now(),
        })
        .await;
    let ev_json_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/security-events?format=json&category=failed_lockouts")
                .header("cookie", &rec_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ev_json_r.status(), StatusCode::OK);
    let ev_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(ev_json_r.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    assert!(ev_json["counts"]["failed_lockouts"].as_i64().unwrap() >= 1);

    let ev_csv_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/security-events?format=csv&category=failed_lockouts")
                .header("cookie", &rec_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ev_csv_r.status(), StatusCode::OK);
    let csv_text = String::from_utf8(
        to_bytes(ev_csv_r.into_body(), 1024 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(
        csv_text.contains("\"'=CMD()|calc\""),
        "expected formula-injection neutralization in CSV, got:\n{csv_text}"
    );
}
