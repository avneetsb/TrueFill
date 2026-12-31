#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f10-t6`: Integration test for `POST /api/v1/rl/rollback/{policy_id}` verifying
//! CSRF enforcement, `< 100 ms` atomic rollback of new-entry routing, `RACE-24` draining count,
//! `app-audit` trail, and C12 P1 alert publication.

use std::time::Instant;

use api_gateway::build_phase2_test_gateway;
use api_gateway::rl_closed_loop::{RlClosedLoopGatewayState, SUBJECT_RL_POLICY_ROLLBACK};
use app_audit::AuditStore;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use tower::ServiceExt as _;

#[tokio::test]
async fn rl_rollback_flips_routing_under_100ms_audits_and_emits_c12_p1_alert() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();
    let baseline_id = RlClosedLoopGatewayState::default_baseline_policy_id();

    // Missing CSRF token -> 403 Forbidden
    let no_csrf = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/rl/rollback/{baseline_id}"))
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"reason":"revert to safe baseline"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(no_csrf.status(), StatusCode::FORBIDDEN);

    // Valid rollback with X-CSRF-Token -> < 100 ms atomic switch + audit + C12 P1 alert!
    let t0 = Instant::now();
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/rl/rollback/{baseline_id}"))
                .header("x-api-key", &api_key)
                .header("x-csrf-token", "csrf-operator-token-01")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"reason":"live slippage spike revert"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    let elapsed_ms = t0.elapsed().as_millis();
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(
        elapsed_ms < 100,
        "rollback took {elapsed_ms} ms (>= 100 ms)"
    );

    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(resp.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    assert_eq!(body["to_policy_id"], baseline_id.to_string());
    assert_eq!(body["draining_open_campaigns"], 1);
    assert_eq!(body["c12_p1_alert_code"], "C05_RL_POLICY_ROLLBACK");

    let audits = gw.audit.list_audit(50, None).await.unwrap();
    assert!(audits.iter().any(|a| a.action == "rl.policy.rollback"));

    let published = gw.events.events.lock().await;
    assert!(
        published
            .iter()
            .any(|(subj, _)| subj == SUBJECT_RL_POLICY_ROLLBACK)
    );
}
