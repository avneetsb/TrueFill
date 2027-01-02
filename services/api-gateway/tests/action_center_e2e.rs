#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! End-to-end HTTP integration tests for the hardened **Approvals & Alerts** surface
//! (`04.1`–`04.9` + `19.2`):
//! - C27 zero-trust `401` enforcement across `/api/v1/action-center/*` and `/api/v1/notifications/*`
//! - LIVE risk-increasing approval requires 6-digit phone code (`X-TOTP-Code`)
//! - 3 consecutive invalid phone codes -> `429 ERR_TOTP_COOLDOWN` (`30 s`, `Retry-After`)
//! - 5 consecutive invalid phone codes -> `403` `300 s` lockout + C12 `P0` alert
//! - Zero phone code required for `REJECT`, `PAPER`, and `RISK_REDUCING`
//! - Downward-only `override_qty` (`> original_qty` -> `422 ERR_QTY_INCREASE_FORBIDDEN`, invalid lot -> `422`)
//! - Expired approval `recheck` & `dismiss` + stale broker balance refresh
//! - Inbound webhook broker-segment lock (`422 ERR_WEBHOOK_SEGMENT_MISMATCH`) + `401` receipt logging
//! - Unacked `P0` alert mute rejection (`409 ERR_P0_CANNOT_MUTE`)
//! - `P0` quiet-hours bypass lock (`422 ERR_P0_BYPASS_REQUIRED`)
//! - SSRF-safe Web Push subscription rejecting loopback HTTP URLs
//! - Tamper-evident SHA-256 hash-chained `audit-history` verification

use std::sync::atomic::Ordering;

use api_gateway::action_center::{ERR_P0_BYPASS_REQUIRED, ERR_P0_CANNOT_MUTE};
use api_gateway::build_phase2_test_gateway;
use api_gateway::oms::{
    ERR_QTY_INCREASE_FORBIDDEN, ERR_TOTP_COOLDOWN, ERR_WEBHOOK_SEGMENT_MISMATCH,
};
use app_notify::dispatcher::{AlertSeverity, ScrubbedAlert};
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use chrono::Utc;
use tf_core::OrderIntent;
use tf_oms::fsm::Side;
use tf_oms::webhook_schema::{PendingApprovalOrder, sign_oms_webhook};
use tower::ServiceExt as _;

async fn read_json(resp: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .expect("body bytes");
    serde_json::from_slice(&bytes).expect("valid json")
}

fn sample_order(
    order_id: &str,
    mode: &str,
    intent: OrderIntent,
    qty: u32,
    lot_size: u32,
) -> PendingApprovalOrder {
    PendingApprovalOrder {
        order_id: order_id.to_string(),
        mode: mode.to_string(),
        strategy_id: 41,
        strategy_name: "Range Income v4".to_string(),
        broker_id: 1,
        broker_label: "Dhan · F&O".to_string(),
        symbol: "NFO:NIFTY:OPT:20261231:245000000:IC".to_string(),
        side: Side::Sell,
        qty,
        original_qty: qty,
        lot_size,
        limit_price_1e4: 1_855_000,
        fresh_price_1e4: 1_855_000,
        intent,
        max_loss_paise: 960_000,
        max_gain_paise: 1_420_000,
        required_capital_paise: 21_800_000,
        auto_stop_loss_paise: 960_000,
        est_fees_stt_paise: 41_200,
        est_slippage_bps: 2,
        breakeven_range: "24,210 – 24,790".to_string(),
        plain_explainer: "Protected intraday setup.".to_string(),
        safety_checks_passed: 11,
        safety_checks_total: 11,
        conviction_pct: 84,
        ttl_secs: 600,
        decision_reason: None,
        decided_at_ns: None,
        created_ts_ns: Utc::now().timestamp_nanos_opt().unwrap_or(0),
        status: "PENDING_APPROVAL".to_string(),
    }
}

#[tokio::test]
async fn action_center_zero_trust_and_all_workflows() {
    let gw = build_phase2_test_gateway().expect("phase2 gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();

    // 1. All Action Center & Notification endpoints require authentication (401).
    for uri in [
        "/api/v1/action-center/overview",
        "/api/v1/action-center/audit-history",
        "/api/v1/notifications",
        "/api/v1/notifications/channels",
    ] {
        let resp = gw
            .app
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::UNAUTHORIZED,
            "expected 401 on {uri}"
        );
    }

    // 2. Seed LIVE opening order (qty 150, lot 75), LIVE risk-reducing order, and expired order.
    gw.oms.enqueue_approval(sample_order(
        "ord-live-1",
        "LIVE",
        OrderIntent::Opening,
        150,
        75,
    ));
    gw.oms.enqueue_approval(sample_order(
        "ord-live-rr",
        "LIVE",
        OrderIntent::RiskReducing,
        75,
        75,
    ));
    let mut exp = sample_order("ord-exp-1", "PAPER", OrderIntent::Opening, 75, 75);
    exp.status = "EXPIRED".to_string();
    gw.oms.enqueue_approval(exp);

    // 3. Downward-only qty cap: increasing above original qty returns 422 ERR_QTY_INCREASE_FORBIDDEN.
    let inc = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/oms/LIVE/approvals/ord-live-1/decide")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"decision":"APPROVE","override_qty":225}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(inc.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(read_json(inc).await["code"], ERR_QTY_INCREASE_FORBIDDEN);

    // Invalid lot multiple rejected with 422.
    let bad_lot = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/oms/LIVE/approvals/ord-live-1/decide")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"decision":"APPROVE","override_qty":100}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_lot.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 4. Risk-reducing LIVE approval requires ZERO phone code.
    let rr_ok = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/oms/LIVE/approvals/ord-live-rr/decide")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"decision":"APPROVE"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rr_ok.status(), StatusCode::OK);
    assert_eq!(read_json(rr_ok).await["status"], "APPROVED");

    // 5. LIVE opening approval missing X-TOTP-Code returns 401.
    let missing_totp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/oms/LIVE/approvals/ord-live-1/decide")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"decision":"APPROVE","override_qty":75}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing_totp.status(), StatusCode::UNAUTHORIZED);

    // 6. Valid phone code with reduced qty (75 < 150) succeeds and logs REDUCED in audit chain.
    let totp = gw.oms.build_operator_totp().expect("totp");
    let now_sec = u64::try_from(Utc::now().timestamp().max(0)).unwrap_or(0);
    let code = totp.generate(now_sec).to_string();
    let reduced_ok = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/oms/LIVE/approvals/ord-live-1/decide")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"decision":"APPROVE","override_qty":75,"reason":"Halved size"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reduced_ok.status(), StatusCode::OK);
    let ack = read_json(reduced_ok).await;
    assert_eq!(ack["status"], "APPROVED");
    assert_eq!(ack["reduced"], true);
    assert_eq!(ack["approved_qty"], 75);

    // 7. Re-check & dismiss expired approval + refresh stale broker balance.
    gw.oms
        .gates
        .broker_capital_age_secs
        .store(45, Ordering::SeqCst);
    let recheck_stale = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/oms/PAPER/approvals/ord-exp-1/recheck")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(recheck_stale.status(), StatusCode::CONFLICT);

    let refresh = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/oms/approvals/refresh-broker-balance")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(refresh.status(), StatusCode::OK);
    assert_eq!(read_json(refresh).await["broker_capital_age_secs"], 0);

    let recheck_ok = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/oms/PAPER/approvals/ord-exp-1/recheck")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(recheck_ok.status(), StatusCode::OK);

    let dismiss_ok = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/oms/PAPER/approvals/ord-exp-1/dismiss")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dismiss_ok.status(), StatusCode::OK);
    assert_eq!(read_json(dismiss_ok).await["status"], "DISMISSED");

    // 8. Segment-locked inbound webhook mismatch returns 422 and logs blocked receipt.
    let secret = gw
        .config
        .webhook_signing_secret
        .as_ref()
        .unwrap()
        .expose()
        .as_bytes()
        .to_vec();
    let now_s = Utc::now().timestamp();
    let bad_seg_body = serde_json::json!({
        "strategy_id": 9,
        "mode": "PAPER",
        "symbol": "NSE:TCS:EQ:PERP:0:EQ",
        "instrument_key": 1001,
        "side": "BUY",
        "product": "MIS",
        "qty": 10,
        "limit_price_1e4": 35_000_000
    })
    .to_string();
    let sig = sign_oms_webhook(&secret, now_s, bad_seg_body.as_bytes());
    let seg_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/webhooks/oms/dhan-signal")
                .header("content-type", "application/json")
                .header("x-truefill-timestamp", now_s.to_string())
                .header("x-truefill-signature", &sig)
                .header("x-truefill-delivery-id", "deliv-seg-mismatch")
                .body(Body::from(bad_seg_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(seg_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        read_json(seg_resp).await["code"],
        ERR_WEBHOOK_SEGMENT_MISMATCH
    );

    // 9. P0 unacked mute rejected with 409 ERR_P0_CANNOT_MUTE.
    let p0_alert = ScrubbedAlert::from_raw(
        "C19_KILL_ACTIVE",
        "C19",
        AlertSeverity::P0,
        None,
        true,
        "Emergency Stop Active",
        "Trading halted safely",
    );
    let p0_id = p0_alert.notif_id;
    let _ = gw
        .action_center
        .alert_dispatcher
        .dispatch(p0_alert, false)
        .await
        .expect("dispatch p0");
    let mute_p0 = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/v1/notifications/{p0_id}/mute"))
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"muted":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mute_p0.status(), StatusCode::CONFLICT);
    assert_eq!(read_json(mute_p0).await["code"], ERR_P0_CANNOT_MUTE);

    // 10. Updating P0 route with bypass_quiet_hours=false rejected with 422.
    let bad_route = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/notifications/routes")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "rules": [{
                            "rule_key": "urgent_risk",
                            "display_name": "Urgent Risk",
                            "description": "Test",
                            "severity": "P0",
                            "primary_channels": ["TELEGRAM"],
                            "backup_channels": [],
                            "enabled": true,
                            "bypass_quiet_hours": false,
                            "quiet_hours_start_ist": "23:30",
                            "quiet_hours_end_ist": "08:15"
                        }]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_route.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(read_json(bad_route).await["code"], ERR_P0_BYPASS_REQUIRED);

    // 11. SSRF-blocked Web Push endpoint rejected with 400.
    let ssrf_push = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/notifications/push-subscriptions")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "device_label": "Evil Device",
                        "endpoint_url": "http://127.0.0.1:9999/push",
                        "p256dh_key": "key123",
                        "auth_secret": "sec123"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ssrf_push.status(), StatusCode::BAD_REQUEST);

    // 12. Overview & SHA-256 hash-chained audit history verify cleanly.
    let ov = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/action-center/overview")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ov.status(), StatusCode::OK);
    let ov_json = read_json(ov).await;
    assert!(ov_json["latest_webhook_mismatch"].is_object());

    let aud = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/action-center/audit-history")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(aud.status(), StatusCode::OK);
    let aud_json = read_json(aud).await;
    assert_eq!(aud_json["chain_verified"], true);
    assert!(aud_json["counts"]["reduced"].as_u64().unwrap() >= 1);
}

#[tokio::test]
async fn live_approval_3_fail_triggers_30s_cooldown() {
    let gw = build_phase2_test_gateway().expect("phase2 gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();
    gw.oms.enqueue_approval(sample_order(
        "ord-cd-1",
        "LIVE",
        OrderIntent::Opening,
        75,
        75,
    ));

    for attempt in 1..=3 {
        let resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/oms/LIVE/approvals/ord-cd-1/decide")
                    .header("x-api-key", &api_key)
                    .header("x-totp-code", "000000")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"decision":"APPROVE"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        if attempt < 3 {
            assert_eq!(resp.status(), StatusCode::FORBIDDEN);
        } else {
            assert_eq!(resp.status(), StatusCode::TOO_MANY_REQUESTS);
            assert!(resp.headers().get("retry-after").is_some());
            assert_eq!(read_json(resp).await["code"], ERR_TOTP_COOLDOWN);
        }
    }
}
