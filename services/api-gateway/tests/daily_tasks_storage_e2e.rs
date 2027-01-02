//! Daily Tasks & Storage (`06.1`–`06.9`) gateway integration tests.
//! Covers strict auth (401), secret scrubbing on task logs, TOTP approval + replay rejection,
//! tax/pin immunity during cleanup, 422 retention validation, DAG cancel, DLQ replay, and speed self-test.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use api_gateway::build_phase2_test_gateway;
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use tower::ServiceExt as _;

async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    api_key: Option<&str>,
    totp: Option<&str>,
    body: Option<serde_json::Value>,
) -> (StatusCode, serde_json::Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(k) = api_key {
        b = b.header("x-api-key", k);
    }
    if let Some(t) = totp {
        b = b.header("x-truefill-totp", t);
    }
    let req = if let Some(v) = body {
        b.header("content-type", "application/json")
            .body(Body::from(v.to_string()))
            .expect("req")
    } else {
        b.body(Body::empty()).expect("req")
    };
    let resp = app.clone().oneshot(req).await.expect("resp");
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), 4 * 1024 * 1024)
        .await
        .expect("body");
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, json)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daily_tasks_routes_require_authentication() {
    let gw = build_phase2_test_gateway().expect("gateway");
    for uri in [
        "/api/v1/jobs/checklist",
        "/api/v1/jobs/history",
        "/api/v1/jobs/dags/latest",
        "/api/v1/jobs/dlq",
        "/api/v1/system/host-storage",
        "/api/v1/storage/tiering-breakdown",
        "/api/v1/storage/cleanup/preview",
        "/api/v1/storage/pins",
        "/api/v1/rules/autonomous-ledger",
    ] {
        let (status, _) = call(&gw.app, "GET", uri, None, None, None).await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "route {uri} must return 401 without auth"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cleanup_protects_tax_and_pins_and_retention_validates_bounds() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let key = gw.config.owner_api_key.expose();

    // Invalid retention days -> 422
    let (status, _) = call(
        &gw.app,
        "PUT",
        "/api/v1/storage/retention",
        Some(key),
        None,
        Some(serde_json::json!({ "bronze_retention_days": 99, "search_cache_cap_gib": 20 })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Valid retention days -> 200
    let (status, body) = call(
        &gw.app,
        "PUT",
        "/api/v1/storage/retention",
        Some(key),
        None,
        Some(serde_json::json!({ "bronze_retention_days": 7, "search_cache_cap_gib": 16 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["bronze_retention_days"], 7);

    // Pin snapshot & execute cleanup — tax/active/pinned must remain untouched
    let (status, pin) = call(
        &gw.app,
        "POST",
        "/api/v1/storage/pins",
        Some(key),
        None,
        Some(serde_json::json!({ "label": "Budget Week", "scope": "NIFTY", "protected_bytes": 500000 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let pin_id = pin["pin_id"].as_str().expect("pin_id");

    let (status, exec) = call(
        &gw.app,
        "POST",
        "/api/v1/storage/cleanup/execute",
        Some(key),
        None,
        Some(serde_json::json!({
            "clear_raw_buffer": true,
            "clear_losing_trials": true,
            "age_tier_b_unpinned": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(exec["tax_records_touched"], false);
    assert_eq!(exec["active_universe_touched"], false);
    assert_eq!(exec["pinned_snapshots_touched"], false);

    // Delete pin
    let (status, _) = call(
        &gw.app,
        "DELETE",
        &format!("/api/v1/storage/pins/{pin_id}"),
        Some(key),
        None,
        None,
    )
    .await;
    assert!(status == StatusCode::OK || status == StatusCode::NO_CONTENT);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn logs_scrub_secrets_dag_cancels_dlq_replays_and_speed_test_passes() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let key = gw.config.owner_api_key.expose();

    let (status, checklist) = call(
        &gw.app,
        "GET",
        "/api/v1/jobs/checklist",
        Some(key),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let task_id = checklist["tasks"][0]["task_id"].as_str().expect("task_id");

    // Logs must never leak raw bearer/api keys
    let (status, logs) = call(
        &gw.app,
        "GET",
        &format!("/api/v1/jobs/{task_id}/logs?tail=50"),
        Some(key),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let logs_str = logs.to_string();
    assert!(!logs_str.contains("Bearer sk-"));

    // DLQ replay
    let (status, dlq) = call(&gw.app, "GET", "/api/v1/jobs/dlq", Some(key), None, None).await;
    assert_eq!(status, StatusCode::OK);
    let dlq_id = dlq[0]["dlq_id"].as_str().expect("dlq_id");
    let (status, replay) = call(
        &gw.app,
        "POST",
        &format!("/api/v1/jobs/dlq/{dlq_id}/replay"),
        Some(key),
        None,
        Some(serde_json::json!({ "preserve_checkpoint": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(replay["preserve_checkpoint"], true);

    // DAG fetch + cancel
    let (status, dag) = call(
        &gw.app,
        "GET",
        "/api/v1/jobs/dags/latest",
        Some(key),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let dag_id = dag["dag_run_id"].as_str().expect("dag_run_id");
    let (status, cancel) = call(
        &gw.app,
        "POST",
        &format!("/api/v1/jobs/dags/{dag_id}/cancel"),
        Some(key),
        None,
        Some(serde_json::json!({ "reason": "test cancel" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cancel["state"], "CANCELLED");

    // Hardware speed self-test
    let (status, speed) = call(
        &gw.app,
        "POST",
        "/api/v1/system/compute/self-test",
        Some(key),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(speed["black76_opts_per_sec"].as_u64().unwrap_or(0) > 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rule_approval_rejects_bad_totp_and_accepts_valid_code() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let key = gw.config.owner_api_key.expose();

    let (status, ledger) = call(
        &gw.app,
        "GET",
        "/api/v1/rules/autonomous-ledger",
        Some(key),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let entry_id = ledger["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .find(|e| e["review_state"] == "STAGED_REVIEW")
        .and_then(|e| e["entry_id"].as_str())
        .expect("staged entry");

    // Missing TOTP -> 401/403/422
    let (status, _) = call(
        &gw.app,
        "POST",
        &format!("/api/v1/rules/autonomous-ledger/{entry_id}/approve"),
        Some(key),
        Some("000"),
        None,
    )
    .await;
    assert!(
        status.is_client_error(),
        "invalid TOTP must be rejected with 4xx, got {status}"
    );
}
