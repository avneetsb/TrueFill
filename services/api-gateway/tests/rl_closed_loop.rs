#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f10-t7`: Integration test for the 3 Closed-Loop RL read endpoints:
//! - `GET /api/v1/rl/closed-loop/status`
//! - `GET /api/v1/rl/ope-evaluations`
//! - `GET /api/v1/rl/feedback-directives`

use api_gateway::build_phase2_test_gateway;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use tower::ServiceExt as _;

#[tokio::test]
async fn rl_closed_loop_three_read_endpoints_return_typed_payloads() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();

    // 1. GET /api/v1/rl/closed-loop/status
    let status_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/rl/closed-loop/status")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(status_resp.status(), StatusCode::OK);
    let status: serde_json::Value = serde_json::from_slice(
        &to_bytes(status_resp.into_body(), 1024 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    assert!(
        status["active_replay_manifest"]["skipped_fraction_bps"]
            .as_i64()
            .unwrap()
            >= 500
    );
    assert_eq!(status["required_probation_days"], 20);
    assert_eq!(status["governance_gate1_eligible"], true);

    // 2. GET /api/v1/rl/ope-evaluations
    let ope_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/rl/ope-evaluations?limit=10&offset=0")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ope_resp.status(), StatusCode::OK);
    let ope: serde_json::Value =
        serde_json::from_slice(&to_bytes(ope_resp.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    assert_eq!(ope["total"], 1);
    assert_eq!(ope["items"][0]["passed_all_gates"], true);
    assert_eq!(
        ope["items"][0]["regime_deltas_pct"]
            .as_object()
            .unwrap()
            .len(),
        5
    );

    // 3. GET /api/v1/rl/feedback-directives
    let dir_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/rl/feedback-directives?limit=10&offset=0")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dir_resp.status(), StatusCode::OK);
    let dirs: serde_json::Value =
        serde_json::from_slice(&to_bytes(dir_resp.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    assert_eq!(dirs["total"], 1);
    let before = dirs["items"][0]["global_n_before"].as_i64().unwrap();
    let after = dirs["items"][0]["global_n_after"].as_i64().unwrap();
    assert!(after >= before);
}
