#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! HTTP integration tests for Policy Engine dry-run, runtime-state, TOTP-verified activation,
//! Anti-Tilt `409`/`202`, `250 ms` fail-closed market rules session probe, Postgres `503` fail-closed,
//! and immediate NATS `tf.policy.updated` tightening broadcast (`tf-p2-f3-t5`).

use std::sync::Arc;

use api_gateway::build_phase2_test_gateway;
use api_gateway::policies::{
    ERR_POLICY_ANTI_TILT_ACTIVE, SUBJECT_POLICY_UPDATED, SessionProbeMode,
};
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use chrono::Utc;
use tf_constraints::{HistoricalDecisionRow, InMemoryDecisionRecordSource, PolicySet};
use tf_core::{BrokerId, OrderIntent, Paise, Price, Segment};
use tower::ServiceExt as _;

async fn read_json(resp: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .expect("body bytes");
    serde_json::from_slice(&bytes).expect("valid json")
}

/// Generate a valid TOTP code in the current or adjacent 30s skew step so consecutive single-use
/// test activations within the same second never collide on the same 6-digit code.
fn fresh_totp_code(gw: &api_gateway::Phase2TestGateway, step_offset: i64) -> String {
    let totp = gw.policies.build_operator_totp().expect("totp");
    let now_sec = Utc::now().timestamp() + (step_offset * 30);
    totp.generate(u64::try_from(now_sec.max(0)).unwrap_or(0))
        .to_string()
}

#[tokio::test]
async fn policies_active_runtime_state_and_dry_run_exact_paise_diff() {
    let gw = build_phase2_test_gateway().expect("phase2 test gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();

    // 1. GET /api/v1/policies/active returns default constitution v1.
    let active_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/policies/active")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(active_resp.status(), StatusCode::OK);
    let active_json = read_json(active_resp).await;
    assert_eq!(active_json["version"], 1);
    assert_eq!(active_json["anti_tilt_enabled"], true);
    assert_eq!(
        active_json["policy_hash_hex"].as_str().map(str::len),
        Some(64)
    );

    // 2. GET /api/v1/policies/runtime-state returns clean initial counters.
    let rt_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/policies/runtime-state")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(rt_resp.status(), StatusCode::OK);
    let rt_json = read_json(rt_resp).await;
    assert_eq!(rt_json["lock_state"], "Active");
    assert_eq!(rt_json["entries_today"], 0);

    // 3. Seed historical decision ledger decisions and run POST /api/v1/policies/dry-run.
    gw.policies
        .set_decision_source(Arc::new(InMemoryDecisionRecordSource {
            rows: vec![
                HistoricalDecisionRow {
                    decision_id: "dec-loss-wide-spread".to_string(),
                    days_ago: 3,
                    strategy_id: 1,
                    broker_id: BrokerId::Dhan,
                    segment: Segment::Opt,
                    instrument_label: "NFO:NIFTY:OPT:20261231:245000000:CE".to_string(),
                    underlying_symbol: "NIFTY".to_string(),
                    intent: OrderIntent::Opening,
                    qty: 75,
                    lot_size: 75,
                    limit_price: Price(2_000_000),
                    risk_per_unit_paise: Paise(5_000),
                    current_open_pos_qty: 0,
                    l5_bid0: Price(1_996_000),
                    l5_ask0: Price(2_000_000), // 20 bps spread
                    l5_opposing_top5_qty: 2_000,
                    projected_free_cash_bps: 4_000,
                    ist_sec_of_day: 36_000,
                    conviction_bps: 8_200,
                    pairwise_corr_bps: 4_000,
                    ts_ns: 1_798_600_000_000_000_000,
                    was_executed: true,
                    realized_pnl_paise: Paise(-225_000),
                },
                HistoricalDecisionRow {
                    decision_id: "dec-win-tight-spread".to_string(),
                    days_ago: 4,
                    strategy_id: 1,
                    broker_id: BrokerId::Dhan,
                    segment: Segment::Opt,
                    instrument_label: "NFO:NIFTY:OPT:20261231:245000000:PE".to_string(),
                    underlying_symbol: "NIFTY".to_string(),
                    intent: OrderIntent::Opening,
                    qty: 75,
                    lot_size: 75,
                    limit_price: Price(2_000_000),
                    risk_per_unit_paise: Paise(5_000),
                    current_open_pos_qty: 0,
                    l5_bid0: Price(1_999_500),
                    l5_ask0: Price(2_000_500), // 5 bps spread
                    l5_opposing_top5_qty: 2_000,
                    projected_free_cash_bps: 4_000,
                    ist_sec_of_day: 36_000,
                    conviction_bps: 8_200,
                    pairwise_corr_bps: 4_000,
                    ts_ns: 1_798_600_000_000_000_001,
                    was_executed: true,
                    realized_pnl_paise: Paise(180_000),
                },
            ],
        }));

    let mut tighter = PolicySet::default_constitution();
    tighter.version = 2;
    tighter.global.behavior.max_l5_spread_bps = 10;
    let mut shadowed_strat = tighter.global.clone();
    shadowed_strat.capital.max_strategy_allocation_paise = Paise(95_000_000);
    tighter.by_strategy.insert(7, shadowed_strat);
    tighter = tighter.with_computed_hash();

    let dry_body = serde_json::json!({
        "candidate": tighter,
        "lookback_days": 30
    })
    .to_string();
    let dry_resp = gw
        .app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/policies/dry-run")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(dry_body))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(dry_resp.status(), StatusCode::OK);
    let dry_json = read_json(dry_resp).await;
    assert_eq!(dry_json["executed_trades_analyzed"], 2);
    assert_eq!(dry_json["trades_newly_blocked"], 1);
    assert_eq!(dry_json["projected_net_pnl_delta_paise"], 225_000);
    assert_eq!(dry_json["loosening_report"]["is_loosening"], false);
    assert_eq!(
        dry_json["shadowed_warnings"].as_array().map(Vec::len),
        Some(1)
    );
}

#[tokio::test]
async fn policy_activate_enforces_totp_anti_tilt_timeout_503_and_nats_tightening() {
    let gw = build_phase2_test_gateway().expect("phase2 test gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();
    let base = PolicySet::default_constitution();

    // Candidate loosening daily loss limit (`5_000_000 -> 8_000_000`).
    let mut looser = base.clone();
    looser.version = 2;
    looser.global.risk.max_daily_loss_paise = Paise(8_000_000);
    looser = looser.with_computed_hash();

    // 1. Missing X-TOTP-Code -> HTTP 401.
    let no_totp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/policies/activate")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "candidate": looser,
                        "reason": "attempting mid-session loosening",
                        "schedule_if_anti_tilt": false
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(no_totp.status(), StatusCode::UNAUTHORIZED);

    // 2. Simulated market rules timeout (> 250 ms) fails closed to OPEN -> HTTP 409 ERR_POLICY_ANTI_TILT_ACTIVE!
    gw.policies
        .set_session_probe_mode(SessionProbeMode::SimulatedDelayMs(350));
    let totp_0 = fresh_totp_code(&gw, 0);
    let timeout_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/policies/activate")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &totp_0)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "candidate": looser,
                        "reason": "raise daily cap while rules slow",
                        "schedule_if_anti_tilt": false
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(timeout_resp.status(), StatusCode::CONFLICT);
    assert_eq!(
        read_json(timeout_resp).await["code"],
        ERR_POLICY_ANTI_TILT_ACTIVE
    );

    // 3. Mid-session loosening with `schedule_if_anti_tilt = true` -> HTTP 202 SCHEDULED (no NATS emit).
    gw.policies
        .set_session_probe_mode(SessionProbeMode::ForcedOpen);
    let totp_1 = fresh_totp_code(&gw, -1);
    let sched_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/policies/activate")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &totp_1)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "candidate": looser,
                        "reason": "schedule raised daily cap for tomorrow",
                        "schedule_if_anti_tilt": true
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(sched_resp.status(), StatusCode::ACCEPTED);
    let sched_json = read_json(sched_resp).await;
    assert_eq!(sched_json["outcome"], "SCHEDULED");
    assert_eq!(sched_json["nats_broadcast"], false);
    assert!(gw.events.events.lock().await.is_empty());

    // 4. Postgres outage (`db_available = false`) -> HTTP 503 with ZERO `tf.policy.updated` NATS emit!
    let mut tighter = base.clone();
    tighter.version = 3;
    tighter.global.risk.max_daily_loss_paise = Paise(3_000_000);
    tighter = tighter.with_computed_hash();

    gw.policies.set_db_available(false);
    let totp_2 = fresh_totp_code(&gw, 1);
    let pg_down_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/policies/activate")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &totp_2)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "candidate": tighter,
                        "reason": "tighten loss cap during outage test",
                        "schedule_if_anti_tilt": false
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(pg_down_resp.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(
        gw.events.events.lock().await.is_empty(),
        "Postgres outage MUST NOT emit tf.policy.updated"
    );

    // 5. Postgres restored -> mid-session tightening activates IMMEDIATELY (200 OK) and emits `tf.policy.updated`!
    gw.policies.set_db_available(true);
    // Clear single-use cache for reuse of step_offset=0 in this tight test loop.
    let _ = gw
        .policies
        .cache
        .del(&format!(
            "tf:auth:totp:policy:used:{}:{totp_0}",
            Utc::now().timestamp() / 30
        ))
        .await;
    let tight_resp = gw
        .app
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/policies/activate")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &totp_0)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "candidate": tighter,
                        "reason": "tighten daily loss cap immediately mid-session",
                        "schedule_if_anti_tilt": false
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(tight_resp.status(), StatusCode::OK);
    let tight_json = read_json(tight_resp).await;
    assert_eq!(tight_json["outcome"], "APPLIED_IMMEDIATE");
    assert_eq!(tight_json["nats_broadcast"], true);

    let published = gw.events.events.lock().await;
    assert_eq!(published.len(), 1);
    assert_eq!(published[0].0, SUBJECT_POLICY_UPDATED);
}
