#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! HTTP integration tests for OMS HMAC-SHA256 webhook ingress (`±30 s` replay window,
//! `600 s` `tf:oms:webhook:seen:*` dedup) and Semi-Auto Action Center approval APIs (`tf-p2-f1-t5`).

use std::sync::atomic::Ordering;

use api_gateway::build_phase2_test_gateway;
use api_gateway::oms::{
    ERR_GOVERNANCE_CERT_INVALID, ERR_KILL_ACTIVE, ERR_PAPER_LIVE_SECRET_FORBIDDEN,
    ERR_POLICY_LOCKED, ERR_RMS_STALE_CAPITAL, ERR_WEBHOOK_REPLAY,
};
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use chrono::Utc;
use tf_oms::webhook_schema::sign_oms_webhook;
use tower::ServiceExt as _;

async fn read_json(resp: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .expect("body bytes");
    serde_json::from_slice(&bytes).expect("valid json")
}

#[tokio::test]
async fn oms_webhook_hmac_replay_window_and_600s_dedup() {
    let gw = build_phase2_test_gateway().expect("phase2 test gateway");
    let secret = gw
        .config
        .webhook_signing_secret
        .as_ref()
        .expect("webhook secret")
        .expose()
        .as_bytes()
        .to_vec();
    let now = Utc::now().timestamp();
    let body = serde_json::json!({
        "strategy_id": 11,
        "mode": "PAPER",
        "symbol": "NFO:NIFTY:OPT:20261231:245000000:CE",
        "instrument_key": 9001,
        "side": "BUY",
        "order_type": "LIMIT",
        "product": "MIS",
        "intent": "OPENING",
        "qty": 75,
        "limit_price_1e4": 2_050_000
    })
    .to_string();

    // 1. Stale timestamp (> 30 s) rejected with HTTP 401.
    let stale_ts = now - 35;
    let stale_sig = sign_oms_webhook(&secret, stale_ts, body.as_bytes());
    let stale_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/webhooks/oms/tradingview")
                .header("content-type", "application/json")
                .header("x-truefill-timestamp", stale_ts.to_string())
                .header("x-truefill-signature", &stale_sig)
                .header("x-truefill-delivery-id", "deliv-stale-1")
                .body(Body::from(body.clone()))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(stale_resp.status(), StatusCode::UNAUTHORIZED);

    // 2. Bad HMAC signature rejected with HTTP 401.
    let bad_sig_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/webhooks/oms/tradingview")
                .header("content-type", "application/json")
                .header("x-truefill-timestamp", now.to_string())
                .header("x-truefill-signature", "deadbeef")
                .header("x-truefill-delivery-id", "deliv-bad-sig")
                .body(Body::from(body.clone()))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(bad_sig_resp.status(), StatusCode::UNAUTHORIZED);

    // 3. Valid signature + fresh timestamp accepted with HTTP 202 and canonical dedup key.
    let valid_sig = sign_oms_webhook(&secret, now, body.as_bytes());
    let ok_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/webhooks/oms/tradingview")
                .header("content-type", "application/json")
                .header("x-truefill-timestamp", now.to_string())
                .header("x-truefill-signature", format!("sha256={valid_sig}"))
                .header("x-truefill-delivery-id", "deliv-001")
                .body(Body::from(body.clone()))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(ok_resp.status(), StatusCode::ACCEPTED);
    let ack = read_json(ok_resp).await;
    assert_eq!(ack["accepted"], true);
    assert_eq!(
        ack["dedup_key"],
        "tf:oms:webhook:seen:tradingview:deliv-001"
    );
    let order_id = ack["order_id"].as_str().expect("order_id").to_string();

    // 4. Replaying identical X-TrueFill-Delivery-Id within 600 s returns HTTP 409.
    let dup_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/webhooks/oms/tradingview")
                .header("content-type", "application/json")
                .header("x-truefill-timestamp", now.to_string())
                .header("x-truefill-signature", &valid_sig)
                .header("x-truefill-delivery-id", "deliv-001")
                .body(Body::from(body))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(dup_resp.status(), StatusCode::CONFLICT);
    assert_eq!(read_json(dup_resp).await["code"], ERR_WEBHOOK_REPLAY);

    // 5. GET /api/v1/oms/PAPER/approvals lists the newly queued order.
    let api_key = gw.config.owner_api_key.expose().to_string();
    let list_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/oms/PAPER/approvals")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(list_resp.status(), StatusCode::OK);
    let list_json = read_json(list_resp).await;
    assert!(
        list_json
            .as_array()
            .is_some_and(|arr| arr.iter().any(|o| o["order_id"] == order_id))
    );
}

#[tokio::test]
async fn action_center_decide_enforces_freshness_and_paper_secret_isolation() {
    let gw = build_phase2_test_gateway().expect("phase2 test gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();
    let secret = gw
        .config
        .webhook_signing_secret
        .as_ref()
        .expect("webhook secret")
        .expose()
        .as_bytes()
        .to_vec();
    let now = Utc::now().timestamp();
    let body = serde_json::json!({
        "strategy_id": 22,
        "mode": "PAPER",
        "symbol": "NFO:NIFTY:FUT:20270128:0:FUT",
        "instrument_key": 7777,
        "side": "BUY",
        "qty": 50,
        "limit_price_1e4": 14_500_000
    })
    .to_string();
    let sig = sign_oms_webhook(&secret, now, body.as_bytes());
    let created = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/webhooks/oms/dhan-signal")
                .header("content-type", "application/json")
                .header("x-truefill-timestamp", now.to_string())
                .header("x-truefill-signature", &sig)
                .header("x-truefill-delivery-id", "deliv-decide-1")
                .body(Body::from(body))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(created.status(), StatusCode::ACCEPTED);
    let order_id = read_json(created).await["order_id"]
        .as_str()
        .expect("order_id")
        .to_string();

    // 1. Paper mode MUST reject any attempt referencing Live secret/truefill/broker/*.
    let paper_iso = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/oms/PAPER/approvals/{order_id}/decide"))
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"approve":true,"secret_path_hint":"secret/truefill/broker/dhan"}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(paper_iso.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        read_json(paper_iso).await["code"],
        ERR_PAPER_LIVE_SECRET_FORBIDDEN
    );

    // 2. kill switch active -> Approve rejected with 409 ERR_KILL_ACTIVE.
    gw.oms
        .gates
        .kill_switch_tripped
        .store(true, Ordering::SeqCst);
    let kill_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/oms/PAPER/approvals/{order_id}/decide"))
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"approve":true}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(kill_resp.status(), StatusCode::CONFLICT);
    assert_eq!(read_json(kill_resp).await["code"], ERR_KILL_ACTIVE);
    gw.oms
        .gates
        .kill_switch_tripped
        .store(false, Ordering::SeqCst);

    // 3. RMS stale broker capital (> 30 s) -> 409 ERR_RMS_STALE_CAPITAL.
    gw.oms
        .gates
        .broker_capital_age_secs
        .store(45, Ordering::SeqCst);
    let stale_cap = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/oms/PAPER/approvals/{order_id}/decide"))
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"approve":true}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(stale_cap.status(), StatusCode::CONFLICT);
    assert_eq!(read_json(stale_cap).await["code"], ERR_RMS_STALE_CAPITAL);
    gw.oms
        .gates
        .broker_capital_age_secs
        .store(2, Ordering::SeqCst);

    // 4. policy lock -> 409 ERR_POLICY_LOCKED; invalid cert -> 409 ERR_GOVERNANCE_CERT_INVALID.
    gw.oms.gates.policy_locked.store(true, Ordering::SeqCst);
    let policy_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/oms/PAPER/approvals/{order_id}/decide"))
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"approve":true}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(policy_resp.status(), StatusCode::CONFLICT);
    assert_eq!(read_json(policy_resp).await["code"], ERR_POLICY_LOCKED);
    gw.oms.gates.policy_locked.store(false, Ordering::SeqCst);

    gw.oms
        .gates
        .governance_cert_valid
        .store(false, Ordering::SeqCst);
    let governance_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/oms/PAPER/approvals/{order_id}/decide"))
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"approve":true}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(governance_resp.status(), StatusCode::CONFLICT);
    assert_eq!(
        read_json(governance_resp).await["code"],
        ERR_GOVERNANCE_CERT_INVALID
    );
    gw.oms
        .gates
        .governance_cert_valid
        .store(true, Ordering::SeqCst);

    // 5. All RMS/policy engine /kill switch gates fresh -> 200 OK APPROVED!
    let ok_approve = gw
        .app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/oms/PAPER/approvals/{order_id}/decide"))
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"approve":true,"reason":"verified book liquidity"}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(ok_approve.status(), StatusCode::OK);
    let ack = read_json(ok_approve).await;
    assert_eq!(ack["status"], "APPROVED");
    assert_eq!(ack["freshness_verified"], true);
}
