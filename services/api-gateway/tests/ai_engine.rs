#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Integration tests for host-native Local AI Engine (`Splash` & `oMLX`) read, SSRF-safe probe,
//! and audited config mutation routes (`tf-p3-f10-t3`).

use api_gateway::ai_engine::{LocalAiEngineConfigDto, ProbeAiEngineRespDto};
use api_gateway::build_phase2_test_gateway;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use tower::ServiceExt;

async fn read_json<T: serde::de::DeserializeOwned>(resp: axum::response::Response) -> T {
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).expect("valid json")
}

#[tokio::test]
async fn ai_engine_get_put_audited_and_probe_enforces_ssrf_allowlist_with_graceful_fallback() {
    let gw = build_phase2_test_gateway().expect("test gateway");
    let key = gw.config.owner_api_key.expose();

    // 1. GET /api/v1/system/ai-engine
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/system/ai-engine")
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let cfg: LocalAiEngineConfigDto = read_json(resp).await;
    assert!(cfg.pure_rust_fallback_active);
    assert!(!cfg.live_order_access);
    assert_eq!(cfg.recommended_tiers.len(), 3);

    // 2. PUT /api/v1/system/ai-engine -> Splash + Qwen3.6-35B-A3B-6bit (audited)
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/v1/system/ai-engine")
                .header("x-api-key", key)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"preset":"splash","base_url":"http://127.0.0.1:8000/v1","model":"mlx-community/Qwen3.6-35B-A3B-6bit","strip_thinking":true,"strict_json_schema":true}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let updated: LocalAiEngineConfigDto = read_json(resp).await;
    assert_eq!(updated.preset, "splash");
    assert_eq!(updated.model, "mlx-community/Qwen3.6-35B-A3B-6bit");

    // 3. POST /api/v1/system/ai-engine/probe rejects external SSRF hosts with HTTP 400
    let resp_ssrf = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/system/ai-engine/probe")
                .header("x-api-key", key)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"preset":"openai_compatible","base_url":"http://169.254.169.254/latest/meta-data"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_ssrf.status(), StatusCode::BAD_REQUEST);

    // 4. POST /api/v1/system/ai-engine/probe on disabled returns 200 OK with reachable=false & pure-Rust fallback ready
    let resp_off = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/system/ai-engine/probe")
                .header("x-api-key", key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"preset":"disabled"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_off.status(), StatusCode::OK);
    let probe: ProbeAiEngineRespDto = read_json(resp_off).await;
    assert!(!probe.reachable);
    assert!(probe.pure_rust_fallback_ready);
}
