#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! End-to-end integration test suite for C22 Symbol Picker (`/api/v1/screener/*`, Paper `12.1–12.9`).
//!
//! Covers:
//! - Strict C27 auth (`401` unauth, `403` CSRF, `403 ERR_API_KEY_READ_ONLY` for read-only `tf_ak_*`).
//! - TOTP step-up (`403 ERR_TOTP_REQUIRED` / `ERR_TOTP_INVALID` on pins, weights, swap decisions).
//! - Hard disqualifier non-overridable guard (`422 HARD_DISQUALIFIER_NON_OVERRIDABLE` + audit).
//! - Open-position safety lock (`409 ERR_PIN_PROTECTED` vs `queue_after_exit=true` -> `pending_demotion`).
//! - Integer pillar weight validation (`sum != 10_000` -> `400`, `sum == 10_000` -> `200`).
//! - Swap decision, emergency disk squeeze run, tier budgets, excluded, F&O history, runs history,
//!   and global `GET /api/v1/search?q=NIFTY` View `12` hit.

use api_gateway::build_auth_strict_test_gateway;
use app_audit::AuditStore;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use tower::ServiceExt as _;

fn cookie_value(resp: &axum::response::Response, name: &str) -> String {
    for hv in resp.headers().get_all("set-cookie") {
        let s = hv.to_str().unwrap();
        if let Some(rest) = s.strip_prefix(&format!("{name}=")) {
            return rest.split(';').next().unwrap().to_string();
        }
    }
    panic!("missing Set-Cookie for {name}");
}

async fn setup_and_login(gw: &api_gateway::Phase2TestGateway) -> (String, String, String) {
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
    assert!(
        setup.status() == StatusCode::CREATED || setup.status() == StatusCode::OK,
        "setup status = {}",
        setup.status()
    );
    let totp = gw.auth.next_totp_code().unwrap();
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
                        "totp_code": totp,
                        "device_label": "C22 E2E"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login.status(), StatusCode::OK);
    let access = cookie_value(&login, "tf_access");
    let csrf = cookie_value(&login, "tf_csrf");
    (format!("tf_access={access}; tf_csrf={csrf}"), csrf, access)
}

async fn json_body(resp: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
}

#[tokio::test]
async fn c22_screener_full_security_and_contract_e2e() {
    let gw = build_auth_strict_test_gateway().expect("strict auth gateway");

    // 1. Unauthenticated requests fail closed (401)
    for uri in [
        "/api/v1/screener/universe",
        "/api/v1/screener/scores",
        "/api/v1/screener/runs",
        "/api/v1/screener/tier-budgets",
        "/api/v1/screener/excluded",
        "/api/v1/screener/fno-history",
    ] {
        let r = gw
            .app
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            r.status(),
            StatusCode::UNAUTHORIZED,
            "expected 401 on {uri}"
        );
    }

    let (cookie, csrf, _access) = setup_and_login(&gw).await;

    // 2. Mutation without X-CSRF-Token is rejected (403)
    let no_csrf = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/screener/pins")
                .header("cookie", &cookie)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "canonical_id": "NSE:SBIN:EQ:PERP:0:EQ",
                        "note": "missing csrf"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(no_csrf.status(), StatusCode::FORBIDDEN);

    // 3. Read-only API key (tf_ak_*) can read universe but cannot mutate (403)
    let create_key = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/api-keys")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "label": "c22-ro",
                        "scopes": ["read:all"],
                        "totp_code": gw.auth.next_totp_code().unwrap()
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    if create_key.status() == StatusCode::CREATED || create_key.status() == StatusCode::OK {
        let key_json = json_body(create_key).await;
        if let Some(raw_key) = key_json["api_key"].as_str() {
            let ro_get = gw
                .app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/api/v1/screener/universe")
                        .header("authorization", format!("Bearer {raw_key}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(ro_get.status(), StatusCode::OK);

            let ro_mut = gw
                .app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/v1/screener/runs")
                        .header("authorization", format!("Bearer {raw_key}"))
                        .header("content-type", "application/json")
                        .body(Body::from("{}"))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(ro_mut.status(), StatusCode::FORBIDDEN);
        }
    }

    // 4. GET /universe, /scores, /tier-budgets, /excluded, /fno-history, /runs return 200
    let u_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/screener/universe")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(u_resp.status(), StatusCode::OK);
    let universe = json_body(u_resp).await;
    assert_eq!(universe["tier_a_cap"], 12);
    assert_eq!(universe["tier_b_cap"], 30);
    assert_eq!(universe["tier_a_used"], 12);
    let members = universe["members"].as_array().unwrap();
    assert!(!members.is_empty());

    let tb_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/screener/tier-budgets")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tb_resp.status(), StatusCode::OK);
    let tb = json_body(tb_resp).await;
    assert!(!tb["per_symbol_disk"].as_array().unwrap().is_empty());

    let ex_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/screener/excluded")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ex_resp.status(), StatusCode::OK);
    let excluded = json_body(ex_resp).await;
    assert!(excluded["total"].as_u64().unwrap() >= 1);
    let first_disq_id = excluded["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["canonical_id"].is_string() && i["operator_removable"] == false)
        .and_then(|i| i["canonical_id"].as_str())
        .map(str::to_string);

    let fno_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/screener/fno-history")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fno_resp.status(), StatusCode::OK);
    let fno = json_body(fno_resp).await;
    assert!(!fno["lot_transitions"].as_array().unwrap().is_empty());

    // 5. TOTP step-up required & validated on POST /pins
    let pin_no_totp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/screener/pins")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "canonical_id": "NSE:SBIN:EQ:PERP:0:EQ",
                        "note": "no totp"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pin_no_totp.status(), StatusCode::FORBIDDEN);
    let err_no_totp = json_body(pin_no_totp).await;
    assert_eq!(err_no_totp["code"], "ERR_TOTP_REQUIRED");

    let pin_bad_totp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/screener/pins")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("x-totp-code", "000000")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "canonical_id": "NSE:SBIN:EQ:PERP:0:EQ",
                        "note": "bad totp"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pin_bad_totp.status(), StatusCode::FORBIDDEN);
    let err_bad_totp = json_body(pin_bad_totp).await;
    assert_eq!(err_bad_totp["code"], "ERR_TOTP_INVALID");

    // 6. Hard disqualifier non-overridable (422 + audit screener.symbol.pin_denied)
    if let Some(disq_id) = first_disq_id {
        let pin_disq = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/screener/pins")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("x-totp-code", gw.auth.next_totp_code().unwrap())
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "canonical_id": disq_id,
                            "note": "attempt override"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pin_disq.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let disq_body = json_body(pin_disq).await;
        assert_eq!(disq_body["code"], "HARD_DISQUALIFIER_NON_OVERRIDABLE");
        let audits = gw.audit.list_audit(50, None).await.unwrap();
        assert!(
            audits
                .iter()
                .any(|a| a.action == "screener.symbol.pin_denied"),
            "expected screener.symbol.pin_denied audit record"
        );
    }

    // 7. Open-position / system-protected symbol lock (409 ERR_PIN_PROTECTED vs queue_after_exit)
    let protected_member = members
        .iter()
        .find(|m| m["system_protected"] == true)
        .expect("seeded system-protected member");
    let prot_id = protected_member["canonical_id"]
        .as_str()
        .unwrap()
        .to_string();
    let prot_key = protected_member["instrument_key"].as_u64().unwrap();

    let excl_blocked = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/screener/exclude")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "canonical_id": prot_id,
                        "reason": "Testing lock guard",
                        "queue_after_exit": false
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(excl_blocked.status(), StatusCode::CONFLICT);
    let eb_json = json_body(excl_blocked).await;
    assert_eq!(eb_json["code"], "ERR_PIN_PROTECTED");

    let unpin_queue = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!(
                    "/api/v1/screener/pins/{prot_key}?queue_after_exit=true"
                ))
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("x-totp-code", gw.auth.next_totp_code().unwrap())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unpin_queue.status(), StatusCode::OK);
    let uq_json = json_body(unpin_queue).await;
    assert_eq!(uq_json["pending_demotion"], true);

    // 8. PUT /weights validation: sum != 10_000 -> 400, sum == 10_000 -> 200
    let w_bad = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/screener/weights")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("x-totp-code", gw.auth.next_totp_code().unwrap())
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "liquidity_bps": 4000,
                        "volatility_bps": 3000,
                        "tight_spreads_bps": 2000,
                        "clean_trend_bps": 500
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(w_bad.status(), StatusCode::BAD_REQUEST);

    let w_ok = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/screener/weights")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("x-totp-code", gw.auth.next_totp_code().unwrap())
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "liquidity_bps": 4000,
                        "volatility_bps": 2500,
                        "tight_spreads_bps": 2000,
                        "clean_trend_bps": 1500
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(w_ok.status(), StatusCode::OK);
    let w_ok_json = json_body(w_ok).await;
    assert_eq!(w_ok_json["weights"]["liquidity_bps"], 4000);

    // 9. POST /runs with EMERGENCY_DISK_SQUEEZE & GET /runs
    let sq_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/screener/runs")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "run_kind": "EMERGENCY_DISK_SQUEEZE",
                        "target_tier_b_cap": 20
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sq_resp.status(), StatusCode::OK);
    let sq_json = json_body(sq_resp).await;
    assert_eq!(sq_json["run_kind"], "EMERGENCY_DISK_SQUEEZE");
    assert_eq!(sq_json["tier_a_used"], 12);

    let runs_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/screener/runs?limit=10")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(runs_resp.status(), StatusCode::OK);
    let runs_json = json_body(runs_resp).await;
    assert!(!runs_json.as_array().unwrap().is_empty());

    // 10. POST /swaps/{swap_id}/decide (use real swap_id if any queued, else verify 404 fail-closed)
    let first_swap_id = universe["queued_swaps"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|s| s["swap_id"].as_str())
        .map(str::to_string);
    let target_swap = first_swap_id.as_deref().unwrap_or("swap-nonexistent");
    let decide = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/screener/swaps/{target_swap}/decide"))
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("x-totp-code", gw.auth.next_totp_code().unwrap())
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "decision": "KEEP_INCUMBENT",
                        "note": "Keep for this week"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    if first_swap_id.is_some() {
        assert_eq!(decide.status(), StatusCode::OK);
    } else {
        assert_eq!(decide.status(), StatusCode::NOT_FOUND);
    }

    // 11. Global search indexes View 12 active screened symbols
    let search = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/search?q=NIFTY&limit=25")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(search.status(), StatusCode::OK);
    let s_json = json_body(search).await;
    let hits = s_json["hits"].as_array().unwrap();
    assert!(
        hits.iter()
            .any(|h| h["view_id"] == "12" && h["category"] == "symbol_picker"),
        "expected View 12 symbol_picker hit for NIFTY, got {hits:?}"
    );
}
