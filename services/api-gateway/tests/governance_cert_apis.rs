//! Integration tests for Lifecycle & Broker Approval Gates OpenAPI 3.1 endpoints
//! (`tf-p2-f6-t4`): dossier compilation, TOTP-gated margin/OpenBao approval, rejection,
//! `(Strategy × 3 Brokers)` matrix, and zero-TOTP downward brake revocation.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::atomic::Ordering;

use api_gateway::build_phase2_test_gateway;
use api_gateway::governance::{
    ERR_DOSSIER_GATE_FAILED, ERR_DOSSIER_STALE_MARGIN, SUBJECT_CERTS_UPDATED,
};
use app_http::ERR_DEPENDENCY_UNAVAILABLE;
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use chrono::Utc;
use tf_core::{OrderIntent, Paise};
use tf_governance::cert::{ArtifactHashes, hash_broker_account_id};
use tf_governance::cert_cache::{CertAuthDecision, CertDenyReason};
use tower::ServiceExt as _;
use uuid::Uuid;

async fn read_json(resp: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .expect("read body");
    serde_json::from_slice(&bytes).expect("parse json")
}

fn hex_fill(byte: u8) -> String {
    let mut s = String::with_capacity(64);
    for _ in 0..32 {
        use std::fmt::Write as _;
        let _ = write!(s, "{byte:02x}");
    }
    s
}

fn sample_dossier_payload(strategy_id: Uuid, broker_account_id: &str) -> serde_json::Value {
    serde_json::json!({
        "strategy_id": strategy_id,
        "broker_id": 1,
        "broker_account_id": broker_account_id,
        "from_stage": "PENDING_GATE",
        "target_stage": "MICRO_LIVE",
        "strategy_ir_hash_hex": hex_fill(0x11),
        "ml_model_hash_hex": hex_fill(0x22),
        "position_mgmt_hash_hex": hex_fill(0x33),
        "kernel_version_hash_hex": hex_fill(0x44),
        "capital_cap_paise": 50_000_000_i64,
        "max_lots": 4,
        "oos_sharpe_bps": 21_500,
        "completed_trades": 48,
        "max_drawdown_bps": 650,
        "overfit_audit_passed": true,
        "readiness_green": true
    })
}

async fn create_dossier(
    app: &axum::Router,
    api_key: &str,
    strategy_id: Uuid,
    broker_account_id: &str,
) -> String {
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/governance/dossiers")
                .header("x-api-key", api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    sample_dossier_payload(strategy_id, broker_account_id).to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(resp.status(), StatusCode::CREATED);
    let body = read_json(resp).await;
    assert_eq!(body["machine_checks_passed"], true);
    assert!(
        !body["checks"].as_array().expect("checks array").is_empty(),
        "checks breakdown must be populated"
    );
    body["dossier_id"].as_str().expect("dossier_id").to_string()
}

#[tokio::test]
async fn approve_rejects_stale_margin_low_headroom_top20_cap_and_openbao_503() {
    let gw = build_phase2_test_gateway().expect("test gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();
    let strategy_id = Uuid::now_v7();
    let dossier_id = create_dossier(&gw.app, &api_key, strategy_id, "DHAN-FNO-01").await;

    let totp = gw.governance.build_operator_totp().expect("totp");
    let now_sec = u64::try_from(Utc::now().timestamp().max(60)).unwrap_or(60);
    let code_prev = totp.generate(now_sec.saturating_sub(30)).to_string();
    let code_curr = totp.generate(now_sec).to_string();
    let code_next = totp.generate(now_sec + 30).to_string();

    // 1. Stale LiveBrokerAccountState (> 5 s) -> 409 ERR_DOSSIER_STALE_MARGIN.
    gw.governance
        .margin_feed
        .capital_age_secs
        .store(9, Ordering::SeqCst);
    let stale_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/governance/dossiers/{dossier_id}/approve"))
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code_prev)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"operator_notes":"stale check"}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(stale_resp.status(), StatusCode::CONFLICT);
    assert_eq!(
        read_json(stale_resp).await["code"],
        ERR_DOSSIER_STALE_MARGIN
    );

    // 2. Insufficient cash headroom (< 20%) -> 409 ERR_DOSSIER_STALE_MARGIN.
    gw.governance
        .margin_feed
        .capital_age_secs
        .store(1, Ordering::SeqCst);
    gw.governance
        .margin_feed
        .available_cash_paise
        .store(55_000_000, Ordering::SeqCst); // 5M / 55M = 9% < 20%
    let low_cash = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/governance/dossiers/{dossier_id}/approve"))
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code_curr)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"operator_notes":"low headroom check"}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(low_cash.status(), StatusCode::CONFLICT);
    assert_eq!(read_json(low_cash).await["code"], ERR_DOSSIER_STALE_MARGIN);

    // 3. MAX_CANDIDATE_IDEAS_PER_BROKER = 20 cap reached -> 409 ERR_DOSSIER_GATE_FAILED.
    gw.governance
        .margin_feed
        .available_cash_paise
        .store(250_000_000, Ordering::SeqCst);
    gw.governance
        .margin_feed
        .active_broker_ideas
        .store(20, Ordering::SeqCst);
    let cap_hit = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/governance/dossiers/{dossier_id}/approve"))
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code_next)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"operator_notes":"top20 cap check"}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(cap_hit.status(), StatusCode::CONFLICT);
    assert_eq!(read_json(cap_hit).await["code"], ERR_DOSSIER_GATE_FAILED);

    // 4. Simulated OpenBao Transit outage on fresh gateway -> 503 ERR_DEPENDENCY_UNAVAILABLE.
    let gw_outage = build_phase2_test_gateway().expect("outage gateway");
    let api_key_o = gw_outage.config.owner_api_key.expose().to_string();
    let d_outage = create_dossier(&gw_outage.app, &api_key_o, strategy_id, "DHAN-FNO-01").await;
    gw_outage.local_signer.set_available(false);
    let totp_o = gw_outage.governance.build_operator_totp().expect("totp");
    let code_o = totp_o.generate(now_sec).to_string();
    let outage_resp = gw_outage
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/governance/dossiers/{d_outage}/approve"))
                .header("x-api-key", &api_key_o)
                .header("x-totp-code", &code_o)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"operator_notes":"openbao outage check"}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(outage_resp.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        read_json(outage_resp).await["code"],
        ERR_DEPENDENCY_UNAVAILABLE
    );
}

#[tokio::test]
async fn approve_signs_283b_cert_updates_matrix_rejects_and_downward_brake_revokes() {
    let gw = build_phase2_test_gateway().expect("test gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();
    let strategy_id = Uuid::now_v7();
    let acct = "DHAN-FNO-LIVE";
    let dossier_id = create_dossier(&gw.app, &api_key, strategy_id, acct).await;

    let totp = gw.governance.build_operator_totp().expect("totp");
    let now_sec = u64::try_from(Utc::now().timestamp().max(60)).unwrap_or(60);
    let code = totp.generate(now_sec).to_string();

    // 1. Approve with valid TOTP + healthy margin + healthy signer -> 200 OK, 283B/64B cert.
    let approve = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/governance/dossiers/{dossier_id}/approve"))
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"operator_notes":"Verified OOS Sharpe & live cash","validity_days":30}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(approve.status(), StatusCode::OK);
    let ack = read_json(approve).await;
    assert_eq!(ack["canonical_payload_bytes"], 283);
    assert_eq!(ack["signature_bytes"], 64);
    assert_eq!(ack["stage"], "MICRO_LIVE");
    assert_eq!(ack["published"], true);
    let cert_id = ack["cert_id"].as_str().expect("cert_id").to_string();

    // Verify CertCache authorizes live opening immediately.
    let artifacts = ArtifactHashes {
        strategy_ir_hash: [0x11; 32],
        ml_model_hash: [0x22; 32],
        position_mgmt_hash: [0x33; 32],
        kernel_version_hash: [0x44; 32],
    };
    let acct_hash = hash_broker_account_id(acct);
    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    {
        let cc = gw.governance.cert_cache.read().expect("cert cache read");
        assert!(
            matches!(
                cc.authorize(
                    strategy_id,
                    &acct_hash,
                    &artifacts,
                    OrderIntent::Opening,
                    Paise(10_000_000),
                    2,
                    now_ns,
                ),
                CertAuthDecision::Allow { .. }
            ),
            "approved certificate must immediately authorize live orders in CertCache"
        );
    }

    // Verify tf.certs.updated published.
    {
        let evs = gw.events.events.lock().await;
        assert!(
            evs.iter().any(|(subj, _)| subj == SUBJECT_CERTS_UPDATED),
            "expected tf.certs.updated NATS publication"
        );
    }

    // 2. GET /api/v1/governance/matrix reflects MICRO_LIVE cell with active_cert_id.
    let matrix = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/governance/matrix")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(matrix.status(), StatusCode::OK);
    let matrix_json = read_json(matrix).await;
    let cells = matrix_json["cells"].as_array().expect("cells");
    assert_eq!(cells.len(), 1);
    assert_eq!(cells[0]["stage"], "MICRO_LIVE");
    assert_eq!(cells[0]["active_cert_id"], cert_id);

    // 3. Reject a second compiled dossier -> 200 REJECTED.
    let d2 = create_dossier(&gw.app, &api_key, Uuid::now_v7(), "FYERS-MCX-01").await;
    let rej = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/governance/dossiers/{d2}/reject"))
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"reason_code":"OPERATOR_CONCERN","operator_notes":"Hold for next expiry"}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(rej.status(), StatusCode::OK);
    assert_eq!(read_json(rej).await["status"], "REJECTED");

    // 4. Zero-TOTP downward brake to DRAIN_ONLY revokes cert & increments rev_epoch to 1.
    let brake = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/governance/deployments/transition")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "strategy_id": strategy_id,
                        "broker_account_id": acct,
                        "target_stage": "DRAIN_ONLY",
                        "reason": "Drawdown drift detected"
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(brake.status(), StatusCode::OK);
    let brake_json = read_json(brake).await;
    assert_eq!(brake_json["from_stage"], "MICRO_LIVE");
    assert_eq!(brake_json["to_stage"], "DRAIN_ONLY");
    assert_eq!(brake_json["cert_revoked"], true);
    assert_eq!(brake_json["rev_epoch"], 1);

    // CertCache must now reject live opening after revocation!
    {
        let cc = gw.governance.cert_cache.read().expect("cert cache read");
        assert!(
            matches!(
                cc.authorize(
                    strategy_id,
                    &acct_hash,
                    &artifacts,
                    OrderIntent::Opening,
                    Paise(10_000_000),
                    2,
                    now_ns,
                ),
                CertAuthDecision::Deny(
                    CertDenyReason::RevokedCertificate | CertDenyReason::MissingCertificate
                )
            ),
            "revoked certificate must be blocked immediately in CertCache"
        );
    }
}

#[tokio::test]
async fn dossier_has_11_checks_and_get_list_and_detail_work() {
    let gw = build_phase2_test_gateway().expect("test gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();
    let strategy_id = Uuid::now_v7();
    let dossier_id = create_dossier(&gw.app, &api_key, strategy_id, "DHAN-FNO-01").await;

    let list_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/governance/dossiers")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(list_resp.status(), StatusCode::OK);
    let list_json = read_json(list_resp).await;
    assert_eq!(list_json.as_array().expect("dossiers array").len(), 1);

    let detail_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/governance/dossiers/{dossier_id}"))
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(detail_resp.status(), StatusCode::OK);
    let detail = read_json(detail_resp).await;
    assert_eq!(detail["checks"].as_array().expect("checks").len(), 11);
}

#[tokio::test]
async fn rules_tighten_without_totp_loosen_requires_totp_and_retire_blocks_open_positions() {
    let gw = build_phase2_test_gateway().expect("test gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();

    let get_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/governance/rules")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(get_resp.status(), StatusCode::OK);
    let current = read_json(get_resp).await;
    let base_days = current["min_practice_days"].as_u64().expect("days");

    // Tighten: raise min_practice_days -> 200 OK without TOTP.
    let mut tightened = current.clone();
    tightened["min_practice_days"] = serde_json::json!(base_days + 5);
    let tighten_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/governance/rules")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(tightened.to_string()))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(tighten_resp.status(), StatusCode::OK);
    let tighten_json = read_json(tighten_resp).await;
    assert_eq!(tighten_json["loosened"], false);
    assert_eq!(tighten_json["required_totp"], false);

    // Loosen without TOTP -> 401/403 rejected.
    let mut loosened = tightened.clone();
    loosened["min_practice_days"] = serde_json::json!(base_days.saturating_sub(1).max(1));
    let loosen_denied = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/governance/rules")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(loosened.to_string()))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert!(
        loosen_denied.status() == StatusCode::UNAUTHORIZED
            || loosen_denied.status() == StatusCode::FORBIDDEN,
        "loosening rules without TOTP must be rejected, got {}",
        loosen_denied.status()
    );

    // Loosen with valid TOTP -> 200 OK.
    let totp = gw.governance.build_operator_totp().expect("totp");
    let now_sec = u64::try_from(Utc::now().timestamp().max(60)).unwrap_or(60);
    let code = totp.generate(now_sec).to_string();
    let loosen_ok = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/governance/rules")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code)
                .header("content-type", "application/json")
                .body(Body::from(loosened.to_string()))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(loosen_ok.status(), StatusCode::OK);
    assert_eq!(read_json(loosen_ok).await["loosened"], true);

    // Cash recheck, retired list, and history list all return 200 OK.
    let recheck = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/governance/cash-recheck")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(recheck.status(), StatusCode::OK);
    assert!(read_json(recheck).await["broker_slots"].is_array());

    let retired = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/governance/retired")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(retired.status(), StatusCode::OK);

    let history = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/governance/history")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(history.status(), StatusCode::OK);
}

#[tokio::test]
async fn totp_lockout_after_five_failures_and_open_positions_block_retire() {
    let gw = build_phase2_test_gateway().expect("test gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();
    let strategy_id = Uuid::now_v7();
    let acct = "DHAN-FNO-LOCK";
    let dossier_id = create_dossier(&gw.app, &api_key, strategy_id, acct).await;

    // 5 bad codes trigger lockout.
    for _ in 0..5 {
        let resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/governance/dossiers/{dossier_id}/approve"))
                    .header("x-api-key", &api_key)
                    .header("x-totp-code", "000000")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"operator_notes":"bad totp"}"#))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert!(
            resp.status() == StatusCode::UNAUTHORIZED
                || resp.status() == StatusCode::FORBIDDEN
                || resp.status() == StatusCode::TOO_MANY_REQUESTS,
            "expected auth failure or lockout, got {}",
            resp.status()
        );
    }

    // Even a valid code immediately after 5 failures must be locked out.
    let totp = gw.governance.build_operator_totp().expect("totp");
    let now_sec = u64::try_from(Utc::now().timestamp().max(60)).unwrap_or(60);
    let valid_code = totp.generate(now_sec).to_string();
    let locked_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/governance/dossiers/{dossier_id}/approve"))
                .header("x-api-key", &api_key)
                .header("x-totp-code", &valid_code)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"operator_notes":"should be locked"}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert!(
        locked_resp.status() == StatusCode::TOO_MANY_REQUESTS
            || locked_resp.status() == StatusCode::FORBIDDEN
    );

    // Promote on a fresh gateway and confirm open positions block direct RETIRED.
    let gw2 = build_phase2_test_gateway().expect("test gateway 2");
    let key2 = gw2.config.owner_api_key.expose().to_string();
    let s2 = Uuid::now_v7();
    let a2 = "DHAN-FNO-OPEN";
    let d2 = create_dossier(&gw2.app, &key2, s2, a2).await;
    let totp2 = gw2.governance.build_operator_totp().expect("totp2");
    let code2 = totp2.generate(now_sec).to_string();
    let app_resp = gw2
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/governance/dossiers/{d2}/approve"))
                .header("x-api-key", &key2)
                .header("x-totp-code", &code2)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"operator_notes":"approve for retire test"}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(app_resp.status(), StatusCode::OK);

    // Simulate 1 open position on the deployment cell.
    {
        let mut cells = gw2.governance.deployments.write().expect("cells write");
        if let Some(cell) = cells.get_mut(&(s2, a2.to_string())) {
            cell.open_positions_count = 1;
        }
    }
    let retire_blocked = gw2
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/governance/deployments/transition")
                .header("x-api-key", &key2)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "strategy_id": s2,
                        "broker_account_id": a2,
                        "target_stage": "RETIRED",
                        "reason": "Retire while open"
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(retire_blocked.status(), StatusCode::CONFLICT);
    assert_eq!(
        read_json(retire_blocked).await["code"],
        api_gateway::governance::ERR_OPEN_POSITIONS_BLOCK_RETIRE
    );
}

#[tokio::test]
async fn migration_initializes_new_broker_at_zero_headroom_and_lists_migrations() {
    let gw = build_phase2_test_gateway().expect("test gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();
    let strategy_id = Uuid::now_v7();
    let old_acct = "DHAN-FNO-OLD";
    let new_acct = "ZERODHA-EQ-NEW";
    let d_id = create_dossier(&gw.app, &api_key, strategy_id, old_acct).await;

    let totp = gw.governance.build_operator_totp().expect("totp");
    let now_sec = u64::try_from(Utc::now().timestamp().max(60)).unwrap_or(60);
    let code_approve = totp.generate(now_sec).to_string();
    let code_migrate = totp.generate(now_sec + 30).to_string();

    let approve = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/governance/dossiers/{d_id}/approve"))
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code_approve)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"operator_notes":"approve before migration"}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(approve.status(), StatusCode::OK);

    let mig_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/governance/migrations")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code_migrate)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "strategy_id": strategy_id,
                        "old_broker_id": 1,
                        "old_broker_account_id": old_acct,
                        "new_broker_id": 2,
                        "new_broker_account_id": new_acct,
                        "strategy_ir_hash_hex": hex_fill(0x11),
                        "ml_model_hash_hex": hex_fill(0x22),
                        "position_mgmt_hash_hex": hex_fill(0x33),
                        "policy_hash_hex": hex_fill(0x44),
                        "c_global_paise": 50_000_000_i64,
                        "initial_old_used_paise": 50_000_000_i64
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(mig_resp.status(), StatusCode::OK);
    let mig_json = read_json(mig_resp).await;
    assert_eq!(mig_json["new_cap_paise"], 0);
    assert_eq!(mig_json["old_stage"], "DRAIN_ONLY");

    let list_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/governance/migrations")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(list_resp.status(), StatusCode::OK);
    assert_eq!(
        read_json(list_resp).await.as_array().expect("migs").len(),
        1
    );
}
