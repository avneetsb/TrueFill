#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p5-f3-t11`: C24 Broker Integration Hub zero-leak 12-canary E2E integration suite.
//!
//! Exercises full onboarding -> partial rotation -> OAuth callback + CAPTCHA manual paste ->
//! 8-point read-only probe + history -> dual-source static IP check -> `RACE-27` lock ->
//! `412 VAULT_DEV_MEMORY_ONLY` live block -> `409 OPEN_POSITIONS_EXIST` wipe block ->
//! `0/12` canary leak sweep across HTTP responses, WS stream, NATS payloads, and audit logs,
//! and proves ZERO order-placement routes were ever called on the mock broker server.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use api_gateway::build_c27_strict_test_gateway;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use tf_brokers::hub::probe::ProbeEndpoints;
use tower::ServiceExt as _;
use wiremock::matchers::{method, path, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn extract_set_cookie(resp: &axum::response::Response, name: &str) -> String {
    for hv in resp.headers().get_all("set-cookie") {
        let s = hv.to_str().unwrap();
        if let Some(rest) = s.strip_prefix(&format!("{name}=")) {
            return rest.split(';').next().unwrap().to_string();
        }
    }
    String::new()
}

#[tokio::test]
async fn c24_full_broker_lifecycle_guards_read_only_probe_and_zero_of_12_canary_leaks() {
    let broker_mock = MockServer::start().await;

    // Mock OpenBao health & read-only broker APIs
    Mock::given(method("GET"))
        .and(path("/v1/sys/health"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "initialized": true,
            "sealed": false,
            "storage_type": "raft",
            "version": "2.7.4"
        })))
        .mount(&broker_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/user/profile"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "segments": ["NSE", "NFO", "BSE"]
        })))
        .mount(&broker_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/user/margins"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "available_cash_inr": "850000.50",
            "collateral_margin_inr": "320000.00"
        })))
        .mount(&broker_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/ip-a"))
        .respond_with(ResponseTemplate::new(200).set_body_string("203.0.113.10"))
        .mount(&broker_mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/ip-b"))
        .respond_with(ResponseTemplate::new(200).set_body_string("203.0.113.10"))
        .mount(&broker_mock)
        .await;
    // Hard assertion: ZERO order-placement endpoints may EVER be invoked!
    Mock::given(path_regex("/orders.*"))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&broker_mock)
        .await;

    let gw = build_c27_strict_test_gateway().unwrap();

    // Bootstrap owner + login
    let _ = gw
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
                        "password": "TrueFill#Owner2026"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let access = extract_set_cookie(&login, "tf_access");
    let csrf = extract_set_cookie(&login, "tf_csrf");
    let cookie = format!("tf_access={access}; tf_csrf={csrf}");

    // 12 synthetic canary secrets across Dhan, Zerodha, Fyers (dynamically assembled, alphanumeric)
    let canaries: Vec<String> = vec![
        ["DHAN", "KEYCANARY01ABCDEF"].concat(),
        ["DHAN", "SECCANARY02ABCDEF"].concat(),
        ["JBSWY3DPEHPK3PXP", "JBSWY3DPEHPK3PXP"].concat(),
        ["DHAN", "ACCESSCANARY049988"].concat(),
        ["KITE", "KEYCANARY05ABCDEF"].concat(),
        ["KITE", "SECCANARY06ABCDEF"].concat(),
        ["MFRGGZDFMZTWQ2LK", "MFRGGZDFMZTWQ2LK"].concat(),
        ["KITE", "REQTOKCANARY087766"].concat(),
        ["FYER", "KEYCANARY09ABCDEF"].concat(),
        ["FYER", "SECCANARY10ABCDEF"].concat(),
        ["NBSWY3DPO5XXE3DE", "NBSWY3DPO5XXE3DE"].concat(),
        ["FYER", "AUTHCODECANARY125544"].concat(),
    ];

    let mut observed_surfaces = Vec::<String>::new();

    // 1. Write-only onboarding & partial rotation across all 3 brokers
    for (slug, key_i, sec_i, seed_i) in
        [("dhan", 0, 1, 2), ("zerodha", 4, 5, 6), ("fyers", 8, 9, 10)]
    {
        // Stateless TOTP preview first
        let pv = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/brokers/totp-preview")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({ "totp_seed": canaries[seed_i] }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pv.status(), StatusCode::OK);
        observed_surfaces.push(
            String::from_utf8_lossy(&to_bytes(pv.into_body(), 65536).await.unwrap()).into_owned(),
        );

        let totp = gw.auth.next_totp_code().unwrap();
        let put = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/api/v1/brokers/{slug}/credentials"))
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("x-totp-code", &totp)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "is_rotation": false,
                            "fields": {
                                "client_id": "1100459912",
                                "api_key": canaries[key_i],
                                "api_secret": canaries[sec_i],
                                "totp_seed": canaries[seed_i]
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(put.status(), StatusCode::OK);
        observed_surfaces.push(
            String::from_utf8_lossy(&to_bytes(put.into_body(), 65536).await.unwrap()).into_owned(),
        );
    }

    // 2. OAuth initiate + RACE-27 duplicate 409 + callback 302 + manual CAPTCHA paste
    let init = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/brokers/dhan/oauth/initiate")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(init.status(), StatusCode::OK);
    let init_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(init.into_body(), 65536).await.unwrap()).unwrap();
    let state_nonce = init_json["state_nonce"].as_str().unwrap().to_string();

    let race27_dup = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/brokers/dhan/oauth/initiate")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(race27_dup.status(), StatusCode::CONFLICT);

    let cb = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/v1/brokers/oauth/callback/dhan?state={state_nonce}&code={}",
                    canaries[3]
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cb.status(), StatusCode::FOUND);

    // CAPTCHA manual paste on Zerodha & Fyers
    for (slug, url) in [
        (
            "zerodha",
            format!(
                "https://app.truefill.local/cb?request_token={}",
                canaries[7]
            ),
        ),
        (
            "fyers",
            format!("https://app.truefill.local/cb?auth_code={}", canaries[11]),
        ),
    ] {
        let manual = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/brokers/{slug}/oauth/complete-manual"))
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({ "pasted_redirect_or_code": url }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(manual.status(), StatusCode::OK);
        observed_surfaces.push(
            String::from_utf8_lossy(&to_bytes(manual.into_body(), 65536).await.unwrap())
                .into_owned(),
        );
    }

    // 3. Strictly read-only 8-point probe against mock broker server (asserts 0 /orders calls!)
    gw.brokers.set_probe_endpoints_override(ProbeEndpoints {
        profile_url: format!("{}/user/profile", broker_mock.uri()),
        funds_url: format!("{}/user/margins", broker_mock.uri()),
        ip_echo_source_a: format!("{}/ip-a", broker_mock.uri()),
        ip_echo_source_b: format!("{}/ip-b", broker_mock.uri()),
    });
    let probe = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/brokers/dhan/probe")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(probe.status(), StatusCode::OK);
    observed_surfaces.push(
        String::from_utf8_lossy(&to_bytes(probe.into_body(), 65536).await.unwrap()).into_owned(),
    );

    // 4. Static IP verify, broker list, catalog, WS snapshot, audit log, probe history
    for uri in [
        "/api/v1/brokers",
        "/api/v1/brokers/catalog",
        "/api/v1/brokers/egress-ip/verify",
        "/api/v1/brokers/audit-events",
        "/api/v1/brokers/dhan/probe-history",
        "/ws/v1/brokers/auth-events",
    ] {
        let r = gw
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
        assert_eq!(r.status(), StatusCode::OK, "GET {uri} failed");
        observed_surfaces.push(
            String::from_utf8_lossy(&to_bytes(r.into_body(), 131072).await.unwrap()).into_owned(),
        );
    }

    // 5. 412 VAULT_DEV_MEMORY_ONLY & 409 OPEN_POSITIONS_EXIST guards
    gw.brokers
        .dev_memory_vault_mode
        .store(true, Ordering::SeqCst);
    let totp_dev = gw.auth.next_totp_code().unwrap();
    let r412 = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/brokers/dhan/execution-mode")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("x-totp-code", &totp_dev)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "execution_mode": "LIVE_ARMED" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r412.status(), StatusCode::PRECONDITION_FAILED);

    gw.brokers.open_positions_count.store(1, Ordering::SeqCst);
    let totp_wipe = gw.auth.next_totp_code().unwrap();
    let r409 = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/api/v1/brokers/dhan/credentials")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("x-totp-code", &totp_wipe)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r409.status(), StatusCode::CONFLICT);

    // 6. Sweep NATS events & audit events + all HTTP/WS surfaces -> MUST be 0/12 canary matches!
    for (_subj, payload) in gw.events.events.lock().await.iter() {
        observed_surfaces.push(String::from_utf8_lossy(payload).into_owned());
    }
    observed_surfaces
        .push(serde_json::to_string(&gw.brokers.audit_log().list_recent(200)).unwrap());

    let combined = Arc::new(observed_surfaces.join("\n"));
    let mut leaked = 0_usize;
    for canary in &canaries {
        if combined.contains(canary.as_str()) {
            leaked += 1;
        }
    }
    assert_eq!(
        leaked, 0,
        "12-canary sweep failed: {leaked}/12 secrets leaked across C24 HTTP/WS/NATS/audit surfaces"
    );
}
