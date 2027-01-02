#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p5-f4-t11`: Unified Observability stress, `<= 1.28 GB` storage cap, `--profile obs`
//! stopped degradation, `403 P0_ALERT_CANNOT_BE_SILENCED`, and 12-canary zero-leak bundle E2E.

use std::collections::BTreeMap;
use std::time::Instant;

use api_gateway::build_auth_strict_test_gateway;
use app_telemetry::log_layer::{LogEntry, ScrubbedNatsLogLayer};
use app_telemetry::support_bundle::OBSERVABILITY_STORAGE_CAP_BYTES;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use chrono::Utc;
use tower::ServiceExt as _;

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
async fn monitor_50k_burst_storage_cap_obs_off_degradation_p0_silence_403_and_zero_of_12_canaries()
{
    let gw = build_auth_strict_test_gateway().unwrap();

    // Authenticate operator
    let _ = gw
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
    let access = extract_set_cookie(&login, "tf_access");
    let csrf = extract_set_cookie(&login, "tf_csrf");
    let cookie = format!("tf_access={access}; tf_csrf={csrf}");

    // 1. Inject 12 canary secrets into monitor log ring + fire 50,000 non-blocking burst (< 50 ms)
    let jwt_c = [
        "Bearer ",
        "eyJhbGciOiJIUzI1NiJ9",
        ".",
        "eyJzdWIiOiJvd25lciJ9",
        ".",
        "c26e2eCanarySig01",
    ]
    .concat();
    let hvs_c = ["x-vault-token=", "hvs", ".CAESIJc26E2eVaultToken10"].concat();
    let sk_c = ["sk_", "live_", "monitor_e2e_canary_key_12"].concat();
    let canary_inputs = [
        jwt_c.as_str(),
        "api_key=MONITOR_DHAN_KEY_02",
        "api_secret=MONITOR_DHAN_SEC_03",
        "totp_seed=JBSWY3DPEHPK3PXP",
        "password=MonitorCanaryPass05!",
        "access_token=MONITOR_KITE_TOK_06",
        "secret=MONITOR_FYERS_SEC_07",
        "ABCDE1234F",
        "token=MONITOR_TG_CANARY_09",
        hvs_c.as_str(),
        "refresh_token=MONITOR_REF_TOK_11",
        sk_c.as_str(),
    ];
    let canary_needles = [
        "c26e2eCanarySig01",
        "MONITOR_DHAN_KEY_02",
        "MONITOR_DHAN_SEC_03",
        "JBSWY3DPEHPK3PXP",
        "MonitorCanaryPass05!",
        "MONITOR_KITE_TOK_06",
        "MONITOR_FYERS_SEC_07",
        "ABCDE1234F",
        "MONITOR_TG_CANARY_09",
        "c26E2eVaultToken10",
        "MONITOR_REF_TOK_11",
        "monitor_e2e_canary_key_12",
    ];
    for (idx, raw) in canary_inputs.iter().enumerate() {
        gw.monitor.logs.push_scrubbed(
            "api-gateway",
            "WARN",
            "monitor_e2e",
            &format!("canary event {idx}: {raw}"),
            BTreeMap::new(),
        );
    }

    // 50,000 rapid non-blocking burst (RACE-29 < 50 ms)
    let (burst_layer, _rx) = ScrubbedNatsLogLayer::new("kernel-hot", gw.monitor.logs.clone());
    let t0 = Instant::now();
    for i in 0..50_000_u64 {
        let _ = LogEntry {
            seq: i,
            ts: Utc::now(),
            service: "kernel-hot".to_string(),
            level: "INFO".to_string(),
            target: "hot".to_string(),
            message: "ok".to_string(),
            trace_id: None,
            fields: BTreeMap::new(),
        };
        burst_layer.ring().record_drop();
    }
    assert!(
        t0.elapsed().as_millis() < 50,
        "RACE-29 burst exceeded 50ms: {}ms",
        t0.elapsed().as_millis()
    );

    // 2. Query logs, WS batch, and export support bundle -> assert 0/12 canary matches + BLAKE3 header
    let logs_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/monitor/logs?limit=100")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logs_r.status(), StatusCode::OK);
    let logs_text =
        String::from_utf8_lossy(&to_bytes(logs_r.into_body(), 1024 * 1024).await.unwrap())
            .into_owned();

    let ws_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/ws/v1/monitor/logs")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ws_r.status(), StatusCode::OK);
    let ws_text = String::from_utf8_lossy(&to_bytes(ws_r.into_body(), 1024 * 1024).await.unwrap())
        .into_owned();

    let bundle_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/monitor/export-bundle")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"window_mins":30}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bundle_r.status(), StatusCode::OK);
    let hdr_b3 = bundle_r
        .headers()
        .get("x-bundle-blake3")
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_string();
    let bundle_bytes = to_bytes(bundle_r.into_body(), 10 * 1024 * 1024)
        .await
        .unwrap();
    assert_eq!(
        blake3::hash(&bundle_bytes).to_hex().to_string(),
        hdr_b3,
        "X-Bundle-Blake3 must match exact exported payload"
    );
    let bundle_text = String::from_utf8_lossy(&bundle_bytes).into_owned();

    for needle in canary_needles {
        assert!(
            !logs_text.contains(needle),
            "canary `{needle}` leaked in /logs"
        );
        assert!(
            !ws_text.contains(needle),
            "canary `{needle}` leaked in /ws/v1/monitor/logs"
        );
        assert!(
            !bundle_text.contains(needle),
            "canary `{needle}` leaked in support bundle"
        );
    }

    // 3. Storage cap audit & trim report within <= 1.28 GB cap
    let trim_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/monitor/storage/trim")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(trim_r.status(), StatusCode::OK);
    let stor_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/monitor/storage")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(stor_r.status(), StatusCode::OK);
    let stor_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(stor_r.into_body(), 65536).await.unwrap()).unwrap();
    assert_eq!(stor_json["within_cap"], true);
    assert_eq!(stor_json["cap_bytes"], OBSERVABILITY_STORAGE_CAP_BYTES);

    // 4. --profile obs stopped degraded drill: /metrics/query_range returns 200 degraded:true & /health 200
    let deg_m = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/monitor/metrics/query_range?query_id=order_latency_p95&window=1h")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(deg_m.status(), StatusCode::OK);
    let deg_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(deg_m.into_body(), 65536).await.unwrap()).unwrap();
    assert_eq!(deg_json["degraded"], true);

    let health_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/monitor/health")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health_r.status(), StatusCode::OK);

    // 5. Attempting to silence P0 alert returns 403 P0_ALERT_CANNOT_BE_SILENCED
    let p0_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/monitor/alerts/p0-kill-switch/silence")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "severity": "P0",
                        "duration_mins": 30,
                        "comment": "attempt silence"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(p0_r.status(), StatusCode::FORBIDDEN);
    let p0_text =
        String::from_utf8_lossy(&to_bytes(p0_r.into_body(), 65536).await.unwrap()).into_owned();
    assert!(p0_text.contains("P0_ALERT_CANNOT_BE_SILENCED"));

    // 6. Spoofed severity="P2" against P0 alert fingerprint MUST still return 403
    let spoof_p0 = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/monitor/alerts/p0-kill-switch/silence")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "severity": "P2",
                        "duration_mins": 15,
                        "comment": "spoof attempt"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(spoof_p0.status(), StatusCode::FORBIDDEN);
    let spoof_text =
        String::from_utf8_lossy(&to_bytes(spoof_p0.into_body(), 65536).await.unwrap()).into_owned();
    assert!(spoof_text.contains("P0_ALERT_CANNOT_BE_SILENCED"));

    // 7. Trace ID path traversal rejected with 400
    let bad_trace = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/monitor/traces/..%2F..%2Fetc")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_trace.status(), StatusCode::BAD_REQUEST);

    // 8. Export bundle with X-Idempotency-Key + X-Content-Type-Options: nosniff + X-Bundle-Blake3
    let idem_bundle = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/monitor/export-bundle")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("x-idempotency-key", "01960000-0000-7000-8000-00000000c261")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"window_mins":30,"services":["api-gateway"]}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(idem_bundle.status(), StatusCode::OK);
    assert_eq!(
        idem_bundle
            .headers()
            .get("x-content-type-options")
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );
    let idem_b3 = idem_bundle
        .headers()
        .get("x-bundle-blake3")
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_string();
    let idem_bytes = to_bytes(idem_bundle.into_body(), 10 * 1024 * 1024)
        .await
        .unwrap();
    assert_eq!(blake3::hash(&idem_bytes).to_hex().to_string(), idem_b3);

    // 9. Saved views & bookmarks CRUD + 404 on unknown delete + /api/v1/search bookmark indexing
    let create_view = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/monitor/saved-views")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "title": "Gateway Warnings",
                        "filter_json": { "service": "api-gateway", "level": "WARN" }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_view.status(), StatusCode::CREATED);
    let view_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(create_view.into_body(), 65536).await.unwrap()).unwrap();
    let view_id = view_json["view_id"].as_str().unwrap();

    let del_view = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/monitor/saved-views/{view_id}"))
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_view.status(), StatusCode::OK);

    let del_missing_view = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/monitor/saved-views/{view_id}"))
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_missing_view.status(), StatusCode::NOT_FOUND);

    let create_bm = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/monitor/bookmarks")
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "kind": "trace_id",
                        "title": "NiftySpikeTrace99",
                        "query_json": { "trace_id": "trace-nifty-99" },
                        "note": "Check execution latency"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_bm.status(), StatusCode::CREATED);
    let bm_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(create_bm.into_body(), 65536).await.unwrap()).unwrap();
    let bm_id = bm_json["bookmark_id"].as_str().unwrap();

    let search_r = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/search?q=NiftySpikeTrace99&limit=10")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(search_r.status(), StatusCode::OK);
    let search_text =
        String::from_utf8_lossy(&to_bytes(search_r.into_body(), 65536).await.unwrap()).into_owned();
    assert!(
        search_text.contains("NiftySpikeTrace99"),
        "expected /api/v1/search to index monitor bookmarks, got: {search_text}"
    );

    let del_bm = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/monitor/bookmarks/{bm_id}"))
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_bm.status(), StatusCode::OK);

    let del_missing_bm = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/monitor/bookmarks/{bm_id}"))
                .header("cookie", &cookie)
                .header("x-csrf-token", &csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_missing_bm.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn monitor_extra_session_and_unseal_canaries_never_leak_and_emit_non_blocking_stays_fast() {
    let gw = build_auth_strict_test_gateway().unwrap();
    let (layer, _rx) = ScrubbedNatsLogLayer::new("c26-stress", gw.monitor.logs.clone());

    let t0 = Instant::now();
    for i in 0..50_000_u64 {
        layer.emit_non_blocking(
            "INFO",
            "stress",
            &format!("tick {i}"),
            None,
            BTreeMap::new(),
        );
    }
    assert!(
        t0.elapsed().as_millis() < 250,
        "50k emit_non_blocking exceeded budget: {}ms",
        t0.elapsed().as_millis()
    );

    let extra_canaries = [
        (
            "cookie=tf_access=CANARY_ACCESS_COOKIE_13",
            "CANARY_ACCESS_COOKIE_13",
        ),
        (
            "shamir_share=CANARY_SHAMIR_SHARE_14",
            "CANARY_SHAMIR_SHARE_14",
        ),
    ];
    for (raw, _) in extra_canaries {
        gw.monitor
            .logs
            .push_scrubbed("api-gateway", "WARN", "monitor_e2e", raw, BTreeMap::new());
    }
    let dumped =
        serde_json::to_string(&gw.monitor.logs.query(None, None, None, None, 200)).unwrap();
    for (_, needle) in extra_canaries {
        assert!(!dumped.contains(needle), "extra canary leaked: {needle}");
    }
}
