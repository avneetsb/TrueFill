#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f2-t4`: Integration tests for `/api/v1/ml/*`, `/api/v1/regime/state`, and
//! `/api/v1/autofactory/*` (including TOTP `401 ERR_TOTP_REQUIRED_OR_INVALID` enforcement on
//! `clear-fallback`, `422 ERR_BOUNDS_VIOLATION` on config patch, and independent autonomy toggle).

use api_gateway::build_phase2_test_gateway;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use tower::ServiceExt as _;
use uuid::Uuid;

#[tokio::test]
async fn ml_scorecard_drift_totp_clear_fallback_regime_and_autofactory_routes() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();
    let strat_id = Uuid::from_bytes([0x11; 16]);

    // 1. GET /api/v1/ml/models/{strategy_id}
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/ml/models/{strat_id}"))
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let models = json["models"].as_array().unwrap();
    assert_eq!(models.len(), 2);
    let degraded_hash = models
        .iter()
        .find(|m| m["health_state"] == "FALLBACK_DEGRADED")
        .unwrap()["ml_model_hash"]
        .as_str()
        .unwrap()
        .to_string();

    // 2. GET /api/v1/ml/drift/{ml_model_hash}
    let drift_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/ml/drift/{degraded_hash}"))
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(drift_resp.status(), StatusCode::OK);
    let drift_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(drift_resp.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    assert_eq!(drift_json["baseline_bins"].as_array().unwrap().len(), 10);
    assert_eq!(drift_json["health_state"], "FALLBACK_DEGRADED");

    // 3. POST clear-fallback WITHOUT X-TOTP-Code -> 401 ERR_TOTP_REQUIRED_OR_INVALID
    let unauth_clear = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/ml/models/{degraded_hash}/clear-fallback"))
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"reason":"verified retraining complete"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_clear.status(), StatusCode::UNAUTHORIZED);
    let err_json: serde_json::Value = serde_json::from_slice(
        &to_bytes(unauth_clear.into_body(), 1024 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(err_json["code"], "ERR_TOTP_REQUIRED_OR_INVALID");

    // 4. POST clear-fallback WITH valid TOTP -> 200 OK + HEALTHY + audit logged
    let totp = gw.governance.build_operator_totp().unwrap();
    let code = totp.generate_current().to_string();
    let ok_clear = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/ml/models/{degraded_hash}/clear-fallback"))
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"reason":"verified retraining complete"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_clear.status(), StatusCode::OK);
    let ack: serde_json::Value =
        serde_json::from_slice(&to_bytes(ok_clear.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    assert_eq!(ack["health_state"], "HEALTHY");
    assert_eq!(ack["latch_cleared"], true);

    // 5. GET /api/v1/regime/state
    let reg_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/regime/state")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg_resp.status(), StatusCode::OK);
    let reg_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(reg_resp.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    assert_eq!(reg_json["macro_probs"].as_array().unwrap().len(), 6);
    assert_eq!(reg_json["intraday_probs"].as_array().unwrap().len(), 4);

    // 6. PATCH /api/v1/autofactory/config out of bounds -> 422 ERR_BOUNDS_VIOLATION
    let bad_patch = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/v1/autofactory/config")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"autonomy_enabled":false,"max_trials_per_night":50,"max_gpu_hours":6.0,"max_llm_usd_per_day":0.0,"preempt_before_open_ist":"08:40","max_shadow_slots":10,"min_shadow_days":10,"min_shadow_trades":30,"ablation_min_sharpe_lift":0.10}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_patch.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 7. POST /api/v1/autofactory/toggle toggles autonomy independently of kill switch
    let toggle_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/autofactory/toggle")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"autonomy_enabled":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(toggle_resp.status(), StatusCode::OK);
    let t_json: serde_json::Value = serde_json::from_slice(
        &to_bytes(toggle_resp.into_body(), 1024 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(t_json["autonomy_enabled"], true);
    assert_eq!(t_json["kill_switch_affected"], false);
}
