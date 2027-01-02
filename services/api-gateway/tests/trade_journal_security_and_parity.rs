#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Security, RBAC scope, immutability, formula-injection, RFC 7807 error & parity tests
//! for the Trade Journal (`08.1`–`08.17`), Decision Ledger, and RL Evolution routes.

use api_gateway::ledger::SEEDED_DECISION_ID;
use api_gateway::{build_auth_strict_test_gateway, build_phase2_test_gateway};
use app_auth::api_keys::ApiKeyScope;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use chrono::Utc;
use tower::ServiceExt;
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

#[tokio::test]
async fn ledger_and_rl_require_read_portfolio_scope_not_read_overview() {
    let gw = build_auth_strict_test_gateway().expect("auth-strict gateway");
    let now = Utc::now();

    let op_id = Uuid::now_v7();
    let overview_secret = gw
        .auth
        .api_keys
        .create_api_key(
            op_id,
            "overview-only",
            vec![ApiKeyScope::ReadOverview],
            Some(now + chrono::Duration::days(30)),
            now,
        )
        .expect("issue overview key")
        .plaintext_token
        .expose()
        .to_string();
    let portfolio_secret = gw
        .auth
        .api_keys
        .create_api_key(
            op_id,
            "portfolio-reader",
            vec![ApiKeyScope::ReadPortfolio],
            Some(now + chrono::Duration::days(30)),
            now,
        )
        .expect("issue portfolio key")
        .plaintext_token
        .expose()
        .to_string();

    for uri in [
        "/api/v1/ledger/decisions",
        "/api/v1/rl/closed-loop/status",
        "/api/v1/journal/rollups",
    ] {
        // ReadOverview key MUST be rejected with 403 Forbidden
        let r_forbidden = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(uri)
                    .header("x-api-key", &overview_secret)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            r_forbidden.status(),
            StatusCode::FORBIDDEN,
            "ReadOverview key must get 403 on {uri}"
        );

        // ReadPortfolio key MUST be accepted with 200 OK
        let r_ok = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(uri)
                    .header("x-api-key", &portfolio_secret)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            r_ok.status(),
            StatusCode::OK,
            "ReadPortfolio key must get 200 on {uri}"
        );
    }

    // Scoped API keys are strictly read-only on tag mutations (403)
    let r_mut = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/journal/trades/{SEEDED_DECISION_ID}/tags"))
                .header("x-api-key", &portfolio_secret)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"playbook_tags":["ORB"]}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_mut.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn ledger_and_journal_immutability_validation_alias_routes_search_and_csv_download() {
    let gw = build_phase2_test_gateway().expect("test gateway");
    let key = gw.config.owner_api_key.expose();

    // 1. Validation & RFC 7807 error envelopes
    let r_limit = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/ledger/decisions?limit=201")
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_limit.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let r_bad_cursor = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/ledger/decisions?cursor=not-a-uuid")
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_bad_cursor.status(), StatusCode::BAD_REQUEST);

    let missing_id = Uuid::nil();
    let r_404 = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/ledger/decisions/{missing_id}/replay"))
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_404.status(), StatusCode::NOT_FOUND);
    let ctype = r_404
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        ctype.contains("application/problem+json") || ctype.contains("application/json"),
        "unexpected content-type: {ctype}"
    );

    // 2. Financial column immutability (403) and unknown fields (400) on both PATCH routes
    for path in [
        format!("/api/v1/ledger/decisions/{SEEDED_DECISION_ID}/tags"),
        format!("/api/v1/journal/trades/{SEEDED_DECISION_ID}/tags"),
    ] {
        for field in ["net_pnl_paise", "gross_pnl_paise", "total_fees_paise"] {
            let r_fin = gw
                .app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::PATCH)
                        .uri(&path)
                        .header("x-api-key", key)
                        .header("content-type", "application/json")
                        .body(Body::from(format!(r#"{{"{field}":12345}}"#)))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(
                r_fin.status(),
                StatusCode::FORBIDDEN,
                "{field} must be immutable on {path}"
            );
        }

        let r_unk = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PATCH)
                    .uri(&path)
                    .header("x-api-key", key)
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"bogus_field":"x"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            r_unk.status(),
            StatusCode::BAD_REQUEST,
            "unknown field must return 400 on {path}"
        );
    }

    // 3. Tag with formula-injection characters is rejected at ingress (400), and valid tags export cleanly via CSV download
    let r_tag_bad = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!(
                    "/api/v1/ledger/decisions/{SEEDED_DECISION_ID}/tags"
                ))
                .header("x-api-key", key)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"operator_tags":["=SUM(A1:A2)","clean"],"operator_notes":"+CMD|' /C calc'!A0"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_tag_bad.status(), StatusCode::BAD_REQUEST);

    let r_tag = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!(
                    "/api/v1/ledger/decisions/{SEEDED_DECISION_ID}/tags"
                ))
                .header("x-api-key", key)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"operator_tags":["clean-breakout","orb"],"operator_notes":"Reviewed clean fill"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_tag.status(), StatusCode::OK);

    let r_exp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/ledger/exports")
                .header("x-api-key", key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"format":"CSV","mode_filter":"ALL"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_exp.status(), StatusCode::OK);
    let exp_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(r_exp.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    let export_id = exp_json["export_id"].as_str().unwrap();
    assert_eq!(exp_json["sha256_hex"].as_str().unwrap().len(), 64);

    let r_dl = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/ledger/exports/{export_id}/download"))
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_dl.status(), StatusCode::OK);
    let csv_body = String::from_utf8(
        to_bytes(r_dl.into_body(), 1024 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(
        csv_body.contains("decision_id") && csv_body.contains("clean-breakout"),
        "expected CSV export header and tag content: {csv_body}"
    );

    // 4. All 5 alias routes + summary + leaks-and-reconciliation + resync + search hits
    for uri in [
        "/api/v1/journal/periods/monthly",
        "/api/v1/journal/group-by/broker",
        &format!("/api/v1/journal/trades/{SEEDED_DECISION_ID}/counterfactuals"),
        "/api/v1/journal/model-vs-strategy",
        "/api/v1/journal/rl-learnings",
        "/api/v1/journal/analytics/summary",
        "/api/v1/journal/leaks-and-reconciliation",
    ] {
        let r = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(uri)
                    .header("x-api-key", key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK, "GET {uri} must return 200");
    }

    let r_resync = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/journal/reconciliation/resync")
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_resync.status(), StatusCode::OK);

    let r_search = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/search?q=NIFTY")
                .header("x-api-key", key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_search.status(), StatusCode::OK);
    let search_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(r_search.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    let hits = search_json["hits"].as_array().unwrap();
    assert!(
        hits.iter().any(|h| h["category"] == "trade_journal"),
        "expected trade_journal hit in /api/v1/search?q=NIFTY, got {hits:?}"
    );

    // Silence unused helper warning if cookie checks are expanded later
    let _ = extract_set_cookie;
}
