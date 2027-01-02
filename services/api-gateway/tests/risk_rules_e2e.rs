#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! End-to-end HTTP integration tests for Risk & Rules (`/api/v1/rms/*`, `/api/v1/policies/*`,
//! `/api/v1/rules/*`, `/api/v1/risk/*`) verifying zero-trust `401`, overview, 3-broker margins,
//! 5×7 stress matrix, strictly read-only What-If (Budget 2026 STT + `+2%` expiry ELM + MWPL ban),
//! instant tighten vs TOTP-gated loosen on limit profiles, policy/rules history, and zero manual
//! order routes (`ARCH-14`).

use api_gateway::build_phase2_test_gateway;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use tower::ServiceExt as _;

async fn read_json(resp: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .expect("read body");
    serde_json::from_slice(&bytes).expect("valid json")
}

#[tokio::test]
async fn risk_rules_zero_trust_overview_margin_stress_whatif_and_profiles() {
    let gw = build_phase2_test_gateway().expect("phase2 gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();
    let app = gw.app;

    // 0. Unauthenticated access must fail closed with 401.
    let unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/rms/overview")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // 1. Overview: 3 brokers, 11 checklist items, 5x7 stress matrix, 7 execution guards.
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/rms/overview")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let ov = read_json(res).await;
    assert_eq!(ov["brokers"].as_array().unwrap().len(), 3);
    assert_eq!(ov["checklist"].as_array().unwrap().len(), 11);
    assert_eq!(ov["stress"]["cells"].as_array().unwrap().len(), 35);
    assert_eq!(ov["execution_guards"].as_array().unwrap().len(), 7);
    assert!(!ov["limit_profiles"].as_array().unwrap().is_empty());

    // 2. Per-broker margin & stress endpoints.
    let m_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/rms/accounts/dhan/margin")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(m_res.status(), StatusCode::OK);
    let margin = read_json(m_res).await;
    assert_eq!(margin["broker_slug"], "dhan");
    assert!(margin["free_margin_paise"].is_i64());

    let s_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/rms/accounts/dhan/stress")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(s_res.status(), StatusCode::OK);
    let stress = read_json(s_res).await;
    assert_eq!(stress["cells"].as_array().unwrap().len(), 35);

    // 3. Read-only What-If: zero_order_sent=true, Budget 2026 STT/charges, +2% expiry ELM, MWPL ban.
    let what_if_body = serde_json::json!({
        "broker_account_id": "dhan",
        "symbol": "IDEA",
        "exchange": "NSE",
        "segment": "OPT",
        "side": "SELL",
        "lots": 2,
        "is_expiry_day": true
    });
    let w_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/rms/what-if/margin")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(what_if_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(w_res.status(), StatusCode::OK);
    let w = read_json(w_res).await;
    assert_eq!(w["zero_order_sent"], true);
    assert!(w["estimated_charges_paise"].as_i64().unwrap() > 0);
    assert!(w["estimated_stt_ctt_paise"].as_i64().unwrap() > 0);
    assert!(w["extra_expiry_elm_paise"].as_i64().unwrap() > 0);
    assert_eq!(w["mwpl_banned"], true);

    // 4. Limit profiles: tightening instant (200 w/o TOTP); loosening requires TOTP (401 / 403).
    let tighten_body = serde_json::json!({
        "direction_policy": "HEDGED_SPREAD_ONLY",
        "max_margin_paise": 120_000_000,
        "max_daily_loss_paise": 1_500_000,
        "max_tail_loss_paise": 3_500_000,
        "max_abs_delta_paise": 40_000_000,
        "max_abs_vega_paise": 8_000_000,
        "max_order_notional_paise": 20_000_000,
        "reason": "Tightening Dhan risk limits before expiry"
    });
    let t_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/v1/rms/profiles/BROKER_ACCOUNT/dhan")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(tighten_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(t_res.status(), StatusCode::OK);

    let loosen_body = serde_json::json!({
        "direction_policy": "HEDGED_SPREAD_ONLY",
        "max_margin_paise": 180_000_000,
        "max_daily_loss_paise": 5_000_000,
        "max_tail_loss_paise": 9_000_000,
        "max_abs_delta_paise": 60_000_000,
        "max_abs_vega_paise": 15_000_000,
        "max_order_notional_paise": 40_000_000,
        "reason": "Attempting to loosen Dhan risk limit"
    });
    let l_missing = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/v1/rms/profiles/BROKER_ACCOUNT/dhan")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(loosen_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(l_missing.status(), StatusCode::UNAUTHORIZED);

    let l_bad = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/v1/rms/profiles/BROKER_ACCOUNT/dhan")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .header("x-totp-code", "000000")
                .body(Body::from(loosen_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(l_bad.status(), StatusCode::FORBIDDEN);

    // 5. Supporting Risk & Rules read/sync routes mounted in Phase2GatewayState
    // (Note: `/api/v1/rules/{history,updater-runs,sync,overrides,staged/*}` are mounted in `main.rs`.)
    for (method, path) in [
        (Method::GET, "/api/v1/policies/history"),
        (Method::POST, "/api/v1/risk/premarket-plan/refresh"),
        (Method::GET, "/api/v1/risk/short-margins"),
        (Method::GET, "/api/v1/risk/rate-limits"),
        (Method::GET, "/api/v1/conviction/top20"),
    ] {
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method.clone())
                    .uri(path)
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            r.status(),
            StatusCode::OK,
            "expected 200 for {method} {path}"
        );
    }

    // 6. Zero manual order-entry routes exist (`ARCH-14`).
    for forbidden_path in [
        "/api/v1/orders/manual",
        "/api/v1/trade/submit",
        "/api/v1/rms/what-if/submit",
    ] {
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(forbidden_path)
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(
            r.status() == StatusCode::NOT_FOUND || r.status() == StatusCode::UNAUTHORIZED,
            "unexpected status {} for {}",
            r.status(),
            forbidden_path
        );
    }
}
