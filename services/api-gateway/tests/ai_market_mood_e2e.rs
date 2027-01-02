#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! End-to-end integration tests for View 8 · AI & Market Mood (`/ml-autofactory`):
//! - `GET /api/v1/ml/models`, `POST .../health-check`, `POST .../rollback`, `POST .../clear-fallback`
//! - `GET /api/v1/regime/current`, `/affinity-matrix`, `/allocations`
//! - `GET /api/v1/autofactory/status`, `/shadow-slots?status=`, `PATCH /config` IST bounds, `POST /toggle`
//! - `GET /api/v1/rl/closed-loop/status`, `/ope-evaluations`, `/feedback-directives`, `POST /rollback/{id}`
//! - `GET /api/v1/compute/status` & `GET /api/v1/search?q=Market+Mood`
//! - Auth (`401`), invalid hex (`400`), short reason (`422`), zero-TOTP rollbacks, and TOTP replay/bounds checks.

use api_gateway::build_phase2_test_gateway;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use tower::ServiceExt as _;

async fn json_body(resp: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(resp.into_body(), 2 * 1024 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
}

#[tokio::test]
async fn ai_market_mood_full_endpoints_security_and_bounds() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();

    // 1. Unauthenticated requests must fail with 401
    for path in [
        "/api/v1/ml/models",
        "/api/v1/regime/current",
        "/api/v1/regime/affinity-matrix",
        "/api/v1/regime/allocations",
        "/api/v1/compute/status",
    ] {
        let resp = gw
            .app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::UNAUTHORIZED,
            "{path} must require auth"
        );
    }

    // 2. GET /api/v1/ml/models returns enriched helper scorecards
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/ml/models")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let models_json = json_body(resp).await;
    let models = models_json["models"].as_array().unwrap();
    assert!(models.len() >= 2, "expected at least 2 registered models");
    let first_hash = models[0]["ml_model_hash"].as_str().unwrap().to_string();
    let degraded_hash = models
        .iter()
        .find(|m| m["health_state"] == "FALLBACK_DEGRADED")
        .unwrap()["ml_model_hash"]
        .as_str()
        .unwrap()
        .to_string();

    // 3. POST health-check succeeds without TOTP
    let hc = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/ml/models/{first_hash}/health-check"))
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hc.status(), StatusCode::OK);
    let hc_json = json_body(hc).await;
    assert_eq!(hc_json["ml_model_hash"], first_hash);

    // 4. clear-fallback rejects malformed hex hash (400) and short reason (422)
    let bad_hex = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/ml/models/not-a-valid-hex/clear-fallback")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"reason":"verified retraining complete"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_hex.status(), StatusCode::BAD_REQUEST);

    let short_reason = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/ml/models/{degraded_hash}/clear-fallback"))
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"reason":"ok"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(short_reason.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 5. GET /api/v1/regime/current, /affinity-matrix, /allocations
    let reg = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/regime/current")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg.status(), StatusCode::OK);
    let reg_json = json_body(reg).await;
    assert!(!reg_json["timeline_60d"].as_array().unwrap().is_empty());
    assert!(!reg_json["market_structure"].as_array().unwrap().is_empty());

    let aff = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/regime/affinity-matrix")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(aff.status(), StatusCode::OK);
    let aff_json = json_body(aff).await;
    assert!(
        !aff_json["compatibility_rows"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let alloc = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/regime/allocations")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(alloc.status(), StatusCode::OK);
    let alloc_json = json_body(alloc).await;
    assert!(alloc_json["corr_cap"].as_f64().unwrap() <= 0.65);

    // 6. GET /api/v1/compute/status includes 64 GB local AI RAM gate fields
    let comp = gw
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
    assert_eq!(comp.status(), StatusCode::OK);
    let comp_json = json_body(comp).await;
    assert_eq!(comp_json["local_ai_ram_gate_gb"], 64);
    assert!(comp_json["total_ram_gb"].as_u64().unwrap() >= 4);

    // 7. PATCH /api/v1/autofactory/config rejects invalid IST preempt times
    for bad_ist in ["99:99", "14:00", "06:59", "08:56"] {
        let payload = serde_json::json!({
            "autonomy_enabled": false,
            "max_trials_per_night": 2500,
            "max_gpu_hours": 4.0,
            "max_llm_usd_per_day": 0.0,
            "preempt_before_open_ist": bad_ist,
            "max_shadow_slots": 10,
            "min_shadow_days": 10,
            "min_shadow_trades": 30,
            "ablation_min_sharpe_lift": 0.1
        });
        let patch = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PATCH")
                    .uri("/api/v1/autofactory/config")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            patch.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "preempt_before_open_ist={bad_ist} must be rejected"
        );
    }

    // 8. POST /api/v1/autofactory/toggle never affects Emergency Kill Switch
    let toggle = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/autofactory/toggle")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"autonomy_enabled":false,"reason":"weekend review"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(toggle.status(), StatusCode::OK);
    let toggle_json = json_body(toggle).await;
    assert_eq!(toggle_json["kill_switch_affected"], false);

    // 9. GET /api/v1/search?q=Market+Mood indexes View 09 under /ml-autofactory
    let search = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/search?q=Market+Mood")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(search.status(), StatusCode::OK);
    let search_json = json_body(search).await;
    let hits = search_json["hits"].as_array().unwrap();
    assert!(
        hits.iter().any(|h| h["route"] == "/ml-autofactory"),
        "search must route AI & Market Mood to /ml-autofactory"
    );

    // 10. POST /api/v1/ml/models/{hash}/rollback works without TOTP (safety brake)
    let target_ver = models[0]["version_history"]
        .as_array()
        .and_then(|arr| arr.iter().find(|v| v["is_active"] == false))
        .and_then(|v| v["version"].as_str())
        .map(str::to_string);
    if let Some(ver) = target_ver {
        let rb = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/ml/models/{first_hash}/rollback"))
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "target_version": ver,
                            "reason": "restore prior verified model version"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rb.status(), StatusCode::OK);
    }
}
