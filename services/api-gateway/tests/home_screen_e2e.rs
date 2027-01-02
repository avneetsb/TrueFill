//! Home screen (`02 · Home`) HTTP integration tests: auth, read models, practice-mode position
//! actions, live-mode phone-code gate and emergency-stop propagation into the header snapshot.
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
    body: Option<serde_json::Value>,
) -> (StatusCode, serde_json::Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(k) = api_key {
        b = b.header("x-api-key", k);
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
async fn home_routes_require_authentication() {
    let gw = build_phase2_test_gateway().expect("gateway");
    for uri in [
        "/api/v1/system/header-snapshot",
        "/api/v1/system/status",
        "/api/v1/portfolio/pnl",
        "/api/v1/portfolio/positions",
        "/api/v1/oms/PAPER/orders",
    ] {
        let (status, _) = call(&gw.app, "GET", uri, None, None).await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "{uri} must be deny-by-default"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn home_read_models_return_integer_paise_and_three_segment_locked_brokers() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let key = gw.config.owner_api_key.expose().to_string();

    let (s, snap) = call(
        &gw.app,
        "GET",
        "/api/v1/system/header-snapshot",
        Some(&key),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let brokers = snap["brokers"].as_array().expect("brokers");
    let mut ids: Vec<i64> = brokers
        .iter()
        .filter_map(|b| b["broker_id"].as_i64())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, vec![1, 2, 3], "exactly Dhan, Zerodha and Fyers");
    assert!(snap["net_mtm_paise"].is_i64());
    assert!(snap["feed_age_ms"].is_u64() || snap["feed_age_ms"].is_i64());

    let (s, status) = call(&gw.app, "GET", "/api/v1/system/status", Some(&key), None).await;
    assert_eq!(s, StatusCode::OK);
    let storage = &status["storage_summary"];
    assert!(storage["ssd_cap_gb"].is_number());

    let (s, pnl) = call(&gw.app, "GET", "/api/v1/portfolio/pnl", Some(&key), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(pnl["net_paise"].is_i64());
    let share_total: i64 = pnl["capital_split"]
        .as_array()
        .expect("split")
        .iter()
        .filter_map(|x| x["share_bps"].as_i64())
        .sum();
    assert!(
        share_total <= 10_000,
        "capital split shares must not exceed 100%"
    );

    let (s, orders) = call(&gw.app, "GET", "/api/v1/oms/PAPER/orders", Some(&key), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(orders["items"].is_array());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn going_live_needs_a_phone_code_and_practice_positions_can_be_closed() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let key = gw.config.owner_api_key.expose().to_string();

    let (s, _) = call(
        &gw.app,
        "POST",
        "/api/v1/system/mode",
        Some(&key),
        Some(serde_json::json!({"target_mode": "PAPER"})),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    let (s, _) = call(
        &gw.app,
        "POST",
        "/api/v1/system/mode",
        Some(&key),
        Some(serde_json::json!({"target_mode": "LIVE"})),
    )
    .await;
    assert!(
        s == StatusCode::UNAUTHORIZED || s == StatusCode::FORBIDDEN,
        "switching to live without a phone code must be rejected, got {s}"
    );

    let (s, _) = call(
        &gw.app,
        "POST",
        "/api/v1/system/mode",
        Some(&key),
        Some(serde_json::json!({"target_mode": "SIDEWAYS"})),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    let (s, page) = call(
        &gw.app,
        "GET",
        "/api/v1/portfolio/positions",
        Some(&key),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let items = page["items"].as_array().expect("items");
    assert!(!items.is_empty(), "seeded practice positions expected");
    let id = items[0]["position_id"].as_str().expect("id").to_string();

    let (s, ack) = call(
        &gw.app,
        "POST",
        &format!("/api/v1/portfolio/positions/{id}/close"),
        Some(&key),
        Some(serde_json::json!({"reason": "test close"})),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{ack}");
    assert_eq!(ack["status"], "CLOSED");

    let (_, page2) = call(
        &gw.app,
        "GET",
        "/api/v1/portfolio/positions",
        Some(&key),
        None,
    )
    .await;
    let still_open = page2["items"]
        .as_array()
        .expect("items")
        .iter()
        .any(|p| p["position_id"].as_str() == Some(id.as_str()));
    assert!(!still_open, "closed position must leave the open list");

    // Closing again is a clean 404, never a second exit order.
    let (s, _) = call(
        &gw.app,
        "POST",
        &format!("/api/v1/portfolio/positions/{id}/close"),
        Some(&key),
        Some(serde_json::json!({})),
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn emergency_stop_is_reflected_in_the_header_snapshot_immediately() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let key = gw.config.owner_api_key.expose().to_string();

    let (s, _) = call(
        &gw.app,
        "POST",
        "/oob-kill/trip",
        None,
        Some(serde_json::json!({"scope": "global", "mode": "halt", "channel": "UI_HEADER", "reason": "home e2e"})),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    let (s, snap) = call(
        &gw.app,
        "GET",
        "/api/v1/system/header-snapshot",
        Some(&key),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(snap["safety_state"], "KILLED");

    // Live mode cannot be re-entered while stopped.
    let (s, _) = call(
        &gw.app,
        "POST",
        "/api/v1/system/mode",
        Some(&key),
        Some(serde_json::json!({"target_mode": "LIVE"})),
    )
    .await;
    assert_eq!(s, StatusCode::LOCKED);
}
