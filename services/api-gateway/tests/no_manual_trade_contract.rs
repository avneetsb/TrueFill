#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f11-t1`: Zero-manual-trade OpenAPI & HTTP contract test (`ADR-UI-06`, `ARCH-14`),
//! plus verification of all 9 new read-only UI permutation endpoints.

use std::path::PathBuf;

use api_gateway::build_phase2_test_gateway;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use tower::ServiceExt as _;

#[tokio::test]
async fn no_manual_trade_contract_and_all_permutation_read_routes_pass() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();

    // 1. Inspect exported OpenAPI 3.1 contract: ZERO manual order / quick-trade paths!
    let spec_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../contracts/openapi/api-gateway.json");
    let spec_text = std::fs::read_to_string(&spec_path).expect("openapi spec must exist");
    let spec: serde_json::Value = serde_json::from_str(&spec_text).expect("valid openapi json");
    let paths = spec["paths"].as_object().expect("paths object");

    let forbidden_fragments = [
        "manual-order",
        "orders/manual",
        "place-manual",
        "quick-trade",
        "manual_order",
    ];
    for path in paths.keys() {
        let lower = path.to_ascii_lowercase();
        for bad in forbidden_fragments {
            assert!(
                !lower.contains(bad),
                "ARCH-14 / ADR-UI-06 violation: forbidden manual trade path `{path}` found in OpenAPI spec"
            );
        }
    }

    // 2. Live HTTP POST /api/v1/orders/manual MUST be strictly rejected (404/405)!
    for forbidden_uri in [
        "/api/v1/orders/manual",
        "/api/v1/orders/place-manual",
        "/api/v1/quick-trade",
    ] {
        let resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(forbidden_uri)
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"symbol":"NIFTY","qty":75,"side":"BUY"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(
            resp.status() == StatusCode::NOT_FOUND
                || resp.status() == StatusCode::METHOD_NOT_ALLOWED,
            "expected 404/405 on {forbidden_uri}, got {}",
            resp.status()
        );
    }

    // 3. Verify all 9 new read-only UI permutation endpoints return 200 OK with typed JSON!
    for uri in [
        "/api/v1/risk/premarket-plan",
        "/api/v1/allocation/top20-queue",
        "/api/v1/rules/contiguous-windows",
        "/api/v1/rates/governor-audit",
        "/api/v1/rules/autonomous-ledger",
        "/api/v1/analytics/coverage-5yr",
        "/api/v1/screener/exclusions-history",
        "/api/v1/tax/speculative-breakdown",
        "/api/v1/tax/ais-tis-reconciliation",
    ] {
        let resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "GET {uri} failed");
        let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
        let val: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert!(val.is_object(), "GET {uri} must return JSON object");
    }
}
