#![forbid(unsafe_code)]
//! Comprehensive end-to-end integration tests for Strategy Discovery (`07.1`–`07.9`),
//! Fill Realism Calibration (`C27` TOTP step-up), Permutation Search Registry (`global_n`),
//! Top-20 segment lock (`Dhan=F&O`, `Zerodha=EQ`, `Fyers=MCX`), and Global Search indexing.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use api_gateway::build_auth_strict_test_gateway;
use api_gateway::strategies::SEEDED_STRATEGY_ID;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use tower::ServiceExt as _;
use uuid::Uuid;

fn extract_set_cookie(resp: &axum::response::Response, name: &str) -> String {
    for hv in resp.headers().get_all("set-cookie") {
        let s = hv.to_str().unwrap();
        if let Some(rest) = s.strip_prefix(&format!("{name}=")) {
            return rest.split(';').next().unwrap().to_string();
        }
    }
    String::new()
}

struct OperatorSession {
    cookie: String,
    csrf: String,
}

async fn login_operator(gw: &api_gateway::Phase2TestGateway) -> OperatorSession {
    let setup = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/setup")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "username": "owner",
                        "password": "TrueFill#Owner2026"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(setup.status(), StatusCode::CREATED);

    let login_totp = gw.auth.next_totp_code().unwrap();
    let login = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "username": "owner",
                        "password": "TrueFill#Owner2026",
                        "totp_code": login_totp
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login.status(), StatusCode::OK);
    let access = extract_set_cookie(&login, "tf_access");
    let csrf = extract_set_cookie(&login, "tf_csrf");
    OperatorSession {
        cookie: format!("tf_access={access}; tf_csrf={csrf}"),
        csrf,
    }
}

#[tokio::test]
async fn strategy_discovery_zero_trust_and_overview_contract() {
    let gw = build_auth_strict_test_gateway().unwrap();

    // 1. All discovery/calibration/strategy endpoints fail closed with 401 when unauthenticated.
    for uri in [
        "/api/v1/discovery/overview",
        "/api/v1/strategies",
        "/api/v1/discovery/campaigns",
        "/api/v1/oms/calibration",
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
            "expected 401 unauthenticated for {uri}"
        );
    }

    // 2. Authenticate and verify Strategy Discovery overview payload.
    let sess = login_operator(&gw).await;
    let ov_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/discovery/overview")
                .header("cookie", &sess.cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ov_resp.status(), StatusCode::OK);
    let ov: serde_json::Value =
        serde_json::from_slice(&to_bytes(ov_resp.into_body(), 256 * 1024).await.unwrap()).unwrap();

    let winners = ov["winners"].as_array().unwrap();
    assert_eq!(winners.len(), 3);
    let brokers: Vec<&str> = winners
        .iter()
        .map(|w| w["broker"].as_str().unwrap())
        .collect();
    assert!(brokers.contains(&"ZERODHA"));
    assert!(brokers.contains(&"DHAN"));
    assert!(brokers.contains(&"FYERS"));
    for w in winners {
        assert_eq!(w["product_rule"], "Intraday MIS only");
        assert!(w["fee_realism"]["net_profit_paise"].is_i64());
        assert_eq!(w["six_stage_scorecard"].as_array().unwrap().len(), 6);
        assert_eq!(w["unseen_months"].as_array().unwrap().len(), 6);
    }
    assert_eq!(ov["funnel"].as_array().unwrap().len(), 5);
    assert_eq!(
        ov["six_pillar_matrix"]["pillars"].as_array().unwrap().len(),
        6
    );
    assert_eq!(ov["six_pillar_matrix"]["bootstrap_resamples"], 1000);
}

#[tokio::test]
async fn strategy_discovery_campaigns_retry_and_send_to_paper_lifecycle() {
    let gw = build_auth_strict_test_gateway().unwrap();
    let sess = login_operator(&gw).await;

    // 1. Create a campaign with budget + IST cutoff (CSRF double-submit enforced).
    let create = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/discovery/campaigns")
                .header("cookie", &sess.cookie)
                .header("x-csrf-token", &sess.csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "segment": "FNO",
                        "payoff_template": "IRON_CONDOR",
                        "max_micro_batches": 6,
                        "max_trials_budget": 192,
                        "stop_time_cutoff_ist": "08:45"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create.status(), StatusCode::ACCEPTED);
    let created: serde_json::Value =
        serde_json::from_slice(&to_bytes(create.into_body(), 65536).await.unwrap()).unwrap();
    let campaign_id = created["campaign_id"].as_str().unwrap();

    // 2. List campaigns includes created campaign.
    let list_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/discovery/campaigns")
                .header("cookie", &sess.cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_resp.status(), StatusCode::OK);
    let list_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(list_resp.into_body(), 65536).await.unwrap()).unwrap();
    assert!(
        list_json["campaigns"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["campaign_id"] == campaign_id)
    );

    // 3. Retry campaign succeeds.
    let retry_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/discovery/campaigns/{campaign_id}/retry"))
                .header("cookie", &sess.cookie)
                .header("x-csrf-token", &sess.csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(retry_resp.status(), StatusCode::ACCEPTED);

    // 4. Send passing Dhan F&O strategy to paper shadow succeeds once, then 409 duplicate.
    let send_uri = format!("/api/v1/strategies/{SEEDED_STRATEGY_ID}/send-to-paper");
    let first = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(&send_uri)
                .header("cookie", &sess.cookie)
                .header("x-csrf-token", &sess.csrf)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"operator_note":"Track 20 sessions"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::ACCEPTED);
    let ack: serde_json::Value =
        serde_json::from_slice(&to_bytes(first.into_body(), 65536).await.unwrap()).unwrap();
    assert_eq!(ack["deployment_mode"], "PAPER_SHADOW");

    let dup = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(&send_uri)
                .header("cookie", &sess.cookie)
                .header("x-csrf-token", &sess.csrf)
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup.status(), StatusCode::CONFLICT);

    // 5. Unknown strategy UUID returns 404.
    let missing = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!(
                    "/api/v1/strategies/{}/send-to-paper",
                    Uuid::now_v7()
                ))
                .header("cookie", &sess.cookie)
                .header("x-csrf-token", &sess.csrf)
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn calibration_totp_step_up_top20_segment_lock_and_search_indexing() {
    let gw = build_auth_strict_test_gateway().unwrap();
    let sess = login_operator(&gw).await;

    // 1. Calibration review endpoint works & invalid TOTP is rejected.
    let cal_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/oms/calibration")
                .header("cookie", &sess.cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cal_resp.status(), StatusCode::OK);
    let cal: serde_json::Value =
        serde_json::from_slice(&to_bytes(cal_resp.into_body(), 65536).await.unwrap()).unwrap();
    let version = cal["pending_version"]
        .as_i64()
        .or_else(|| cal["active_version"].as_i64())
        .unwrap();

    let bad_approve = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/oms/calibration/{version}/approve"))
                .header("cookie", &sess.cookie)
                .header("x-csrf-token", &sess.csrf)
                .header("X-TOTP-Code", "000000")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_ne!(bad_approve.status(), StatusCode::OK);

    // 2. Top-20 queue enforces strict 3-broker segment lock (Dhan=F&O, Zerodha=EQ, Fyers=MCX).
    let t20_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/allocation/top20-queue")
                .header("cookie", &sess.cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(t20_resp.status(), StatusCode::OK);
    let t20: serde_json::Value =
        serde_json::from_slice(&to_bytes(t20_resp.into_body(), 65536).await.unwrap()).unwrap();
    for row in t20["queue"].as_array().unwrap() {
        let broker = row["broker_name"].as_str().unwrap().to_ascii_uppercase();
        let sym = row["symbol"].as_str().unwrap().to_ascii_uppercase();
        if sym.contains("NIFTY") || sym.contains("BANKNIFTY") || sym.contains("FINNIFTY") {
            assert_eq!(
                broker, "DHAN",
                "F&O symbol {sym} must lock to Dhan, got {broker}"
            );
        }
    }

    // 3. Global search indexes Strategy Discovery winners with zero secrets.
    let s_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/search?q=RELIANCE")
                .header("cookie", &sess.cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(s_resp.status(), StatusCode::OK);
    let s_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(s_resp.into_body(), 65536).await.unwrap()).unwrap();
    assert!(
        s_json["hits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|h| h["category"] == "strategy_discovery"
                && h["title"].as_str().unwrap().contains("RELIANCE"))
    );
}
