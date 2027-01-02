//! Integration tests for kill switch unthrottled OOB emergency kill proxy and 2-step authenticated
//! TOTP re-arm (`tf-p2-f5-t6`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::atomic::Ordering;

use api_gateway::build_phase2_test_gateway;
use api_gateway::oob_kill::{ERR_KILL_REARM_BLOCKED, SUBJECT_KILL_LATCH};
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use chrono::Utc;
use tf_shm::FAST_CLEAR_MASK;
use tower::ServiceExt as _;

async fn read_json(resp: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .expect("read body");
    serde_json::from_slice(&bytes).expect("parse json")
}

#[tokio::test]
async fn oob_kill_trip_health_status_and_dirty_recon_preflight() {
    let gw = build_phase2_test_gateway().expect("test gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();

    // 1. Zero-auth OPTIONS /oob-kill/health -> 204 No Content.
    let health = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("OPTIONS")
                .uri("/oob-kill/health")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(health.status(), StatusCode::NO_CONTENT);

    // 2. Zero-auth, zero-TOTP POST /oob-kill/trip flips SHM immediately & publishes tf.kill.latch.
    let trip_body = serde_json::json!({
        "scope": "global",
        "mode": "flatten",
        "channel": "UI_HEADER",
        "reason": "operator emergency panic test"
    })
    .to_string();
    let trip = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oob-kill/trip")
                .header("content-type", "application/json")
                .body(Body::from(trip_body))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(trip.status(), StatusCode::OK);
    let trip_json = read_json(trip).await;
    assert_eq!(trip_json["killed"], true);
    assert_eq!(trip_json["global_mode"], "FLATTEN_ALL");
    assert_eq!(trip_json["shm_updated"], true);
    assert_ne!(gw.shm_latch.read_bitmap() & FAST_CLEAR_MASK, 0);

    {
        let evs = gw.events.events.lock().await;
        assert!(
            evs.iter().any(|(subj, _)| subj == SUBJECT_KILL_LATCH),
            "expected tf.kill.latch event on trip"
        );
    }

    // 3. GET /api/v1/kill/status reports FLATTEN_ALL.
    let status = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/kill/status")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(status.status(), StatusCode::OK);
    let status_json = read_json(status).await;
    assert_eq!(status_json["killed"], true);
    assert_eq!(status_json["global_mode"], "FLATTEN_ALL");

    // 4. Dirty live reconciliation blocks Step 1 preflight with 409 ERR_KILL_REARM_BLOCKED.
    gw.oob_kill
        .live_open_working_orders
        .store(2, Ordering::SeqCst);
    let dirty_pre = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/kill/rearm/preflight")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"scope_key":"global:all"}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(dirty_pre.status(), StatusCode::CONFLICT);
    assert_eq!(read_json(dirty_pre).await["code"], ERR_KILL_REARM_BLOCKED);
}

#[tokio::test]
async fn rearm_confirm_enforces_totp_reason_len_and_single_use_challenge() {
    let gw = build_phase2_test_gateway().expect("test gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();

    // Trip global latch first.
    let trip = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oob-kill/trip")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"scope":"global","mode":"flatten","channel":"HTML_FALLBACK","reason":"pre-rearm trip"}"#,
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(trip.status(), StatusCode::OK);
    assert_ne!(gw.shm_latch.read_bitmap() & FAST_CLEAR_MASK, 0);

    // Step 1 preflight with clean recon (0 open orders, 0 diffs) returns 200 challenge.
    let pre = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/kill/rearm/preflight")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"scope_key":"global:all"}"#))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(pre.status(), StatusCode::OK);
    let pre_json = read_json(pre).await;
    let challenge_id = pre_json["rearm_challenge_id"]
        .as_str()
        .expect("challenge id")
        .to_string();
    let recon_hash = pre_json["recon_snapshot_hash_hex"]
        .as_str()
        .expect("hash hex")
        .to_string();
    assert_eq!(recon_hash.len(), 64);

    // Missing X-TOTP-Code -> 401 Unauthorized.
    let missing_totp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/kill/rearm/confirm")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "rearm_challenge_id": challenge_id,
                        "recon_snapshot_hash_hex": recon_hash,
                        "reason": "Broker reconciliation verified clean by operator"
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(missing_totp.status(), StatusCode::UNAUTHORIZED);

    let totp = gw.oob_kill.build_operator_totp().expect("totp");
    let now_sec = u64::try_from(Utc::now().timestamp().max(60)).unwrap_or(60);
    let code_prev = totp.generate(now_sec.saturating_sub(30)).to_string();
    let code_curr = totp.generate(now_sec).to_string();
    let code_next = totp.generate(now_sec + 30).to_string();

    // Valid TOTP + too-short reason (< 12 chars) -> 422 Unprocessable Entity.
    let short_reason = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/kill/rearm/confirm")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code_prev)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "rearm_challenge_id": challenge_id,
                        "recon_snapshot_hash_hex": recon_hash,
                        "reason": "too short"
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(short_reason.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Replaying exact same TOTP code in same 30s window -> 403 Forbidden.
    let replay_totp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/kill/rearm/confirm")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code_prev)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "rearm_challenge_id": challenge_id,
                        "recon_snapshot_hash_hex": recon_hash,
                        "reason": "Broker reconciliation verified clean by operator"
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(replay_totp.status(), StatusCode::FORBIDDEN);

    // Valid fresh TOTP + >= 12-char reason -> 200 OK, SHM cleared, ARMED_CLEAR, tf.kill.latch published.
    let confirm = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/kill/rearm/confirm")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code_curr)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "rearm_challenge_id": challenge_id,
                        "recon_snapshot_hash_hex": recon_hash,
                        "reason": "Broker reconciliation verified clean by operator"
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(confirm.status(), StatusCode::OK);
    let confirm_json = read_json(confirm).await;
    assert_eq!(confirm_json["rearmed"], true);
    assert_eq!(confirm_json["global_mode"], "ARMED_CLEAR");
    assert_eq!(gw.shm_latch.read_bitmap() & FAST_CLEAR_MASK, 0);

    // Replaying the already-consumed single-use challenge ID with another valid TOTP -> 409 Conflict.
    let replay_challenge = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/kill/rearm/confirm")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code_next)
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "rearm_challenge_id": challenge_id,
                        "recon_snapshot_hash_hex": recon_hash,
                        "reason": "Second attempt with consumed challenge token"
                    })
                    .to_string(),
                ))
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(replay_challenge.status(), StatusCode::CONFLICT);
    assert_eq!(
        read_json(replay_challenge).await["code"],
        ERR_KILL_REARM_BLOCKED
    );
}
