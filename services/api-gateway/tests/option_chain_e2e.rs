#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! End-to-end HTTP + C27 zero-trust tests for Option Chain, Catalog, Payoff Preview,
//! and Lakehouse Quality endpoints (`services/api-gateway/src/routes/option_chain.rs`).

use api_gateway::option_chain::OptionChainGatewayState;
use api_gateway::{build_auth_strict_test_gateway, build_phase2_test_gateway};
use app_auth::api_keys::ApiKeyScope;
use app_auth::totp_mfa::decode_base32_secret;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use chrono::Utc;
use serde_json::{Value, json};
use totp_rs::{Algorithm as TotpAlgo, Builder as TotpBuilder, Secret as TotpSecret};
use tower::ServiceExt as _;

async fn read_json(resp: axum::response::Response) -> Value {
    let bytes = axum::body::to_bytes(resp.into_body(), 10 * 1024 * 1024)
        .await
        .expect("read body");
    serde_json::from_slice(&bytes).expect("valid json")
}

async fn login_cookie_pair(gw: &api_gateway::Phase2TestGateway) -> (String, String) {
    let init_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/setup/init")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"username":"owner"}"#))
                .expect("init req"),
        )
        .await
        .expect("init resp");
    assert_eq!(init_resp.status(), StatusCode::OK);
    let init_json = read_json(init_resp).await;
    let setup_token = init_json["setup_token"].as_str().unwrap().to_string();
    let totp_secret = init_json["totp_base32"].as_str().unwrap().to_string();
    let secret_bytes = decode_base32_secret(&totp_secret).expect("b32");
    let totp = TotpBuilder::new()
        .with_algorithm(TotpAlgo::SHA1)
        .with_digits(6)
        .with_skew(1)
        .with_secret(TotpSecret::new(secret_bytes.to_vec().into_boxed_slice()))
        .build()
        .expect("totp");
    let totp_code = totp.generate(Utc::now().timestamp() as u64).to_string();

    let setup_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/setup")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "setup_token": setup_token,
                        "username": "owner",
                        "password": "StrongOperatorPassword!2026",
                        "totp_code": totp_code
                    })
                    .to_string(),
                ))
                .expect("setup req"),
        )
        .await
        .expect("setup resp");
    assert!(
        setup_resp.status() == StatusCode::OK || setup_resp.status() == StatusCode::CREATED,
        "unexpected setup status: {}",
        setup_resp.status()
    );
    let mut cookies = Vec::new();
    let mut csrf = String::new();
    for val in setup_resp.headers().get_all("set-cookie") {
        let s = val.to_str().unwrap();
        let pair = s.split(';').next().unwrap();
        if let Some(tok) = pair.strip_prefix("tf_csrf=") {
            csrf = tok.to_string();
        }
        cookies.push(pair.to_string());
    }
    (cookies.join("; "), csrf)
}

#[tokio::test]
async fn option_chain_rules_svi_gex_payoff_and_lakehouse_work() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();

    // 1. Standard NIFTY chain (21 rows ATM+-10) + alias parity
    let chain = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/instruments/chain?exchange=NSE&underlying=NIFTY&expiry=2026-12-31&strikes_around_atm=10")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(chain.status(), StatusCode::OK);
    let j = read_json(chain).await;
    assert_eq!(j["rows"].as_array().map(Vec::len), Some(21));
    assert_eq!(j["svi"]["arbitrage_free"], true);
    assert!(j["dealer_gex"]["call_wall_strike_1e4"].is_i64());
    assert!(j["dealer_gex"]["put_wall_strike_1e4"].is_i64());
    assert_eq!(j["rule_meta"]["product_type"], "MIS");
    assert_eq!(j["rule_meta"]["calendar_spread_benefit_paise"], 0);

    let alias = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/brokers/option-chain?exchange=NSE&underlying=NIFTY&expiry=2026-12-31")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(alias.status(), StatusCode::OK);

    // 2. Historical as_of_date lot-size check: 2024-06-01 (lot 25) vs 2026-06-01 (lot 65)
    let r2024 = read_json(
        gw.app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/instruments/chain?exchange=NSE&underlying=NIFTY&expiry=2024-06-27&as_of_date=2024-06-01")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(r2024["rule_meta"]["lot_size"], 25);

    let r2026 = read_json(
        gw.app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/instruments/chain?exchange=NSE&underlying=NIFTY&expiry=2026-06-30&as_of_date=2026-06-01")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(r2026["rule_meta"]["lot_size"], 65);
    assert_eq!(r2026["rule_meta"]["stt_opt_sell_bps"], 15);

    // 3. Expiry-day +2% ELM & zero calendar-spread benefit
    let expiry_day = read_json(
        gw.app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/instruments/chain?exchange=NSE&underlying=NIFTY&expiry=2026-06-30&as_of_date=2026-06-30")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(expiry_day["rule_meta"]["expiry_elm_active"], true);
    assert_eq!(expiry_day["rule_meta"]["expiry_elm_bps"], 200);
    assert!(
        expiry_day["rule_meta"]["expiry_elm_addon_paise"]
            .as_i64()
            .unwrap()
            > 0
    );
    assert_eq!(expiry_day["rule_meta"]["calendar_spread_benefit_paise"], 0);

    // 4. Holiday simulation returns empty rows + HOLIDAY session phase
    let hol = read_json(
        gw.app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/instruments/chain?exchange=NSE&underlying=NIFTY&simulate_holiday=true")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(hol["rows"].as_array().map(Vec::len), Some(0));
    assert_eq!(hol["rule_meta"]["session_phase"], "HOLIDAY");

    // 5. Catalog lists 11 active underlyings and excludes agri contracts
    let cat = read_json(
        gw.app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/instruments/chain/catalog")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(cat["items"].as_array().map(Vec::len), Some(11));

    // 6. Payoff preview uses Budget 2026 STT (0.15%) for NSE and CTT (0.05%) for MCX
    let preview_nse = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/instruments/chain/payoff-preview")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "exchange": "NSE",
                        "underlying": "NIFTY",
                        "expiry": "2026-06-30",
                        "as_of_date": "2026-06-15",
                        "legs": [
                            { "option_type": "CE", "side": "SELL", "strike_1e4": 245000000, "lots": 1, "premium_1e4": 2000000 },
                            { "option_type": "CE", "side": "BUY", "strike_1e4": 247000000, "lots": 1, "premium_1e4": 800000 }
                        ]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(preview_nse.status(), StatusCode::OK);
    let pn = read_json(preview_nse).await;
    assert_eq!(pn["read_only_simulation"], true);
    assert_eq!(pn["hedge_first_required"], true);
    assert_eq!(pn["calendar_spread_benefit_paise"], 0);
    // Sell turnover = 200 * 65 = ₹13,000 = 1_300_000 paise -> 0.15% STT = 1_950 paise
    assert_eq!(pn["charges"]["stt_or_ctt_paise"], 1_950);

    let preview_mcx = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/instruments/chain/payoff-preview")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "exchange": "MCX",
                        "underlying": "CRUDEOILM",
                        "expiry": "2026-06-19",
                        "as_of_date": "2026-06-05",
                        "legs": [
                            { "option_type": "PE", "side": "SELL", "strike_1e4": 61500000, "lots": 1, "premium_1e4": 2000000 }
                        ]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(preview_mcx.status(), StatusCode::OK);
    let pm = read_json(preview_mcx).await;
    assert_eq!(pm["charges"]["stt_or_ctt_label"], "CTT (0.05% sell)");

    // 7. Validation errors (COTTON excluded, invalid strikes, invalid hash)
    let cotton = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/instruments/chain?exchange=MCX&underlying=COTTON")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cotton.status(), StatusCode::BAD_REQUEST);
    assert_eq!(read_json(cotton).await["code"], "ERR_AGRI_EXCLUDED");

    let bad_strikes = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/instruments/chain?strikes_around_atm=0")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_strikes.status(), StatusCode::BAD_REQUEST);

    // 8. Lakehouse quality + snapshot verify (valid & malformed hash)
    let q_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/lakehouse/quality")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(q_resp.status(), StatusCode::OK);
    let seeded_hash = OptionChainGatewayState::seeded_snapshot_hash();
    let v_ok = read_json(
        gw.app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/lakehouse/snapshots/{seeded_hash}/verify"))
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(v_ok["verified"], true);
    assert_eq!(v_ok["tamper_check_label"], "Tamper check passed");

    let v_bad = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/lakehouse/snapshots/not-a-hash/verify")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(v_bad.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn c27_strict_zero_trust_protects_option_chain_routes() {
    let gw = build_auth_strict_test_gateway().expect("strict gw");

    // 1. Unauthenticated returns 401
    let unauth = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/instruments/chain")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // 2. Scoped tf_ak_* API key can GET chain but is blocked with 403 ERR_API_KEY_READ_ONLY on POST payoff-preview
    let created = gw
        .auth
        .api_keys
        .create_api_key(
            uuid::Uuid::now_v7(),
            "readonly-probe",
            vec![ApiKeyScope::ReadOverview],
            None,
            Utc::now(),
        )
        .expect("create api key");
    let get_ok = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/instruments/chain")
                .header(
                    "authorization",
                    format!("Bearer {}", created.plaintext_token.expose()),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(get_ok.status(), StatusCode::OK);

    let post_denied = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/instruments/chain/payoff-preview")
                .header(
                    "authorization",
                    format!("Bearer {}", created.plaintext_token.expose()),
                )
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"exchange":"NSE","underlying":"NIFTY","expiry":"2026-12-31","legs":[]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(post_denied.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        read_json(post_denied).await["code"],
        "ERR_API_KEY_READ_ONLY"
    );

    // 3. Cookie session POST without X-CSRF-Token returns 403 ERR_CSRF_INVALID
    let (cookie, csrf) = login_cookie_pair(&gw).await;
    let no_csrf = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/instruments/chain/payoff-preview")
                .header("cookie", &cookie)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "exchange": "NSE",
                        "underlying": "NIFTY",
                        "expiry": "2026-12-31",
                        "legs": [{ "option_type": "CE", "side": "BUY", "strike_1e4": 245000000, "lots": 1 }]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(no_csrf.status(), StatusCode::FORBIDDEN);
    assert_eq!(read_json(no_csrf).await["code"], "ERR_CSRF_INVALID");

    // 4. With valid X-CSRF-Token returns 200
    let with_csrf = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/instruments/chain/payoff-preview")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "exchange": "NSE",
                        "underlying": "NIFTY",
                        "expiry": "2026-12-31",
                        "legs": [{ "option_type": "CE", "side": "BUY", "strike_1e4": 245000000, "lots": 1 }]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(with_csrf.status(), StatusCode::OK);
}
