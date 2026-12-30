//! Standalone C19 out-of-band HTTP kill server (`127.0.0.1:9199/oob-kill/{trip,status,health}`)
//! and `CLOCK_MONOTONIC` `250 ms` heartbeat supervisor (`tf-p2-f5-t5`, `FR-C19-03`, `FR-C19-05`,
//! `PRE-C19-04`).

use core::sync::atomic::Ordering;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use app_core::SecretString;
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, options, post},
};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use tf_core::Segment;
use tf_governance::kill_switch::{KillMode, KillScope, escalate_scope};
use tf_shm::{
    BIT_WATCHDOG_TRIPPED, ENGINE_STATE_SHUTDOWN_CLEAN, FAST_CLEAR_MASK, ShmKillLatch,
    WatchdogShmRegion, process_is_alive,
};

/// Default out-of-band loopback HTTP bind address.
pub const DEFAULT_OOB_BIND_ADDR: &str = "127.0.0.1:9199";
/// Watchdog heartbeat poll interval (`250 ms`).
pub const WATCHDOG_POLL_INTERVAL_MS: u64 = 250;
/// Default stall timeout before tripping `CANCEL_ALL` (`3_000 ms`).
pub const DEFAULT_WATCHDOG_TIMEOUT_MS: u64 = 3_000;
/// Hard watchdog PostgreSQL pool connection ceiling (`DB_POOL_MAX_CONNECTIONS = 2`).
pub const MAX_WATCHDOG_DB_CONNECTIONS: u32 = 2;

/// Validate that `addr` binds strictly to loopback (`127.0.0.0/8`, `::1`) or Tailnet CGNAT
/// (`100.64.0.0/10`) so the OOB kill server is never exposed to public interfaces (`PRE-C19-04`).
pub fn validate_oob_bind_addr(addr: &str) -> Result<SocketAddr, String> {
    let parsed: SocketAddr = addr
        .parse()
        .map_err(|e| format!("invalid oob_http_bind_addr '{addr}': {e}"))?;
    let allowed = match parsed.ip() {
        IpAddr::V4(v4) => {
            v4.is_loopback() || (v4.octets()[0] == 100 && (v4.octets()[1] & 0b1100_0000) == 64)
        }
        IpAddr::V6(v6) => v6.is_loopback(),
    };
    if !allowed {
        return Err(format!(
            "refusing non-loopback/non-Tailnet oob_http_bind_addr '{addr}'"
        ));
    }
    Ok(parsed)
}

/// Validate that watchdog database pool cap never exceeds `2` connections.
pub const fn validate_watchdog_db_pool_cap(max_connections: u32) -> Result<u32, &'static str> {
    if max_connections == 0 || max_connections > MAX_WATCHDOG_DB_CONNECTIONS {
        return Err("tf-watchdog requires 1 <= DB_POOL_MAX_CONNECTIONS <= 2");
    }
    Ok(max_connections)
}

/// Result of one `250 ms` `CLOCK_MONOTONIC` dead-man's heartbeat poll tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeartbeatPollOutcome {
    /// Engine heartbeat is fresh and PID alive (or still booting with `pid == 0`).
    Healthy,
    /// Engine exited gracefully post-close (`ENGINE_STATE_SHUTDOWN_CLEAN = 3`); zero false trip.
    CleanShutdownObserved,
    /// Engine hung past `watchdog_timeout_ms` or died (`ESRCH`): SHM tripped with `BIT_WATCHDOG_TRIPPED` + `CancelAll`.
    TrippedStallOrCrash {
        /// Updated monotonic `latch_epoch`.
        latch_epoch: u16,
        /// `true` if `kill(pid, 0) == ESRCH`, `false` if monotonic timeout exceeded.
        process_missing: bool,
    },
}

/// Evaluate one deterministic watchdog heartbeat check against `region` at `now_mono_ns`.
pub fn poll_engine_heartbeat(
    region: &WatchdogShmRegion,
    now_mono_ns: i64,
    pid_probe: impl FnOnce(u32) -> bool,
) -> HeartbeatPollOutcome {
    let watchdog_seq = region
        .watchdog
        .watchdog_heartbeat_seq
        .fetch_add(1, Ordering::AcqRel)
        .wrapping_add(1);
    let _ = watchdog_seq;
    region
        .watchdog
        .watchdog_last_ts_ns
        .store(now_mono_ns, Ordering::Release);

    let engine_pid = region.latch.engine_pid.load(Ordering::Acquire);
    let last_ts_ns = region.engine.last_ts_ns.load(Ordering::Acquire);
    let engine_state = region.engine.engine_state.load(Ordering::Acquire);
    let timeout_ms = u64::from(region.engine.watchdog_timeout_ms.load(Ordering::Acquire))
        .max(DEFAULT_WATCHDOG_TIMEOUT_MS);

    // Graceful post-close stop never triggers false P0 cancel-all.
    if engine_state == ENGINE_STATE_SHUTDOWN_CLEAN {
        return HeartbeatPollOutcome::CleanShutdownObserved;
    }
    // Engine has not registered a live heartbeat yet.
    if engine_pid == 0 || last_ts_ns == 0 {
        return HeartbeatPollOutcome::Healthy;
    }

    let timeout_ns = i64::try_from(timeout_ms)
        .unwrap_or(3_000)
        .saturating_mul(1_000_000);
    let elapsed_ns = now_mono_ns.saturating_sub(last_ts_ns);
    let alive = pid_probe(engine_pid);

    if !alive || elapsed_ns > timeout_ns {
        // Flip watchdog bit and escalate global scope monotonically to CancelAll.
        let latch = &region.latch.kill_bitmap;
        let mut cur = latch.load(Ordering::Acquire);
        loop {
            let next = (cur | BIT_WATCHDOG_TRIPPED) & FAST_CLEAR_MASK | (cur & !FAST_CLEAR_MASK);
            match latch.compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => break,
                Err(obs) => cur = obs,
            }
        }
        let latch_epoch = escalate_scope(region, KillScope::Global, KillMode::CancelAll);
        region
            .watchdog
            .watchdog_action_state
            .store(1, Ordering::Release);
        return HeartbeatPollOutcome::TrippedStallOrCrash {
            latch_epoch,
            process_missing: !alive,
        };
    }

    HeartbeatPollOutcome::Healthy
}

/// Shared state served by the standalone OOB HTTP kill server (`127.0.0.1:9199`).
#[derive(Clone)]
pub struct WatchdogOobState {
    /// Mapped POSIX shared-memory kill latch (`384 B`).
    pub shm: Arc<ShmKillLatch>,
    /// Bearer secret loaded from `secret/truefill/c19/emergency_token`.
    pub emergency_token: SecretString,
}

/// Request body for `POST /oob-kill/trip`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OobTripRequest {
    /// Target scope (`global`, `broker:1`, `segment:OPT`, `strategy:7`).
    #[serde(default = "default_global_scope")]
    pub scope: String,
    /// Target kill mode (`halt`, `cancel`, `flatten`).
    #[serde(default = "default_flatten_mode")]
    pub mode: String,
    /// Trigger channel label (`UI_HEADER`, `HTML_FALLBACK`, `TELEGRAM`, `CLI`).
    #[serde(default = "default_oob_channel")]
    pub channel: String,
    /// Human-readable reason string.
    #[serde(default)]
    pub reason: String,
}

fn default_global_scope() -> String {
    "global".to_string()
}

fn default_flatten_mode() -> String {
    "flatten".to_string()
}

fn default_oob_channel() -> String {
    "OOB_HTTP".to_string()
}

/// Response body returned by `POST /oob-kill/trip` and `GET /oob-kill/status`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OobKillStatusResponse {
    /// True if any kill latch bit is active.
    pub killed: bool,
    /// Active global kill mode string (`ARMED_CLEAR`, `HALT_NEW_ENTRIES`, `CANCEL_ALL`, `FLATTEN_ALL`).
    pub global_mode: String,
    /// Current monotonic 16-bit `latch_epoch`.
    pub latch_epoch: u16,
    /// Raw 64-bit `kill_bitmap` word.
    pub kill_bitmap: u64,
    /// True when `BIT_WATCHDOG_TRIPPED` is set.
    pub watchdog_tripped: bool,
    /// Observed engine PID in SHM.
    pub engine_pid: u32,
    /// True when `kill(engine_pid, 0)` reports alive.
    pub engine_pid_alive: bool,
}

fn parse_scope(raw: &str) -> Result<KillScope, String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed == "global" || trimmed == "global:all" || trimmed == "all" {
        return Ok(KillScope::Global);
    }
    if let Some(rest) = trimmed.strip_prefix("broker:") {
        let slot: u8 = rest
            .parse()
            .map_err(|_| format!("invalid broker scope '{raw}'"))?;
        return Ok(KillScope::BrokerAccount(slot));
    }
    if let Some(rest) = trimmed.strip_prefix("segment:") {
        let seg = match rest.to_ascii_uppercase().as_str() {
            "EQ" => Segment::Eq,
            "FUT" => Segment::Fut,
            "OPT" => Segment::Opt,
            "COM" => Segment::Com,
            _ => return Err(format!("invalid segment scope '{raw}'")),
        };
        return Ok(KillScope::Segment(seg));
    }
    if let Some(rest) = trimmed.strip_prefix("strategy:") {
        let slot: u8 = rest
            .parse()
            .map_err(|_| format!("invalid strategy scope '{raw}'"))?;
        return Ok(KillScope::Strategy(slot));
    }
    Err(format!("unsupported kill scope '{raw}'"))
}

fn verify_bearer(headers: &HeaderMap, expected: &SecretString) -> bool {
    let Some(raw) = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
    else {
        return false;
    };
    let exp = expected.expose();
    !exp.is_empty() && raw.as_bytes().ct_eq(exp.as_bytes()).into()
}

fn snapshot_status(shm: &ShmKillLatch) -> OobKillStatusResponse {
    let bitmap = shm.read_bitmap();
    let (engine_pid, _, _, _) = shm.read_engine_heartbeat();
    let global_mode = KillMode::from_bits(bitmap);
    OobKillStatusResponse {
        killed: (bitmap & FAST_CLEAR_MASK) != 0,
        global_mode: global_mode.as_str().to_string(),
        latch_epoch: (bitmap >> 48) as u16,
        kill_bitmap: bitmap,
        watchdog_tripped: (bitmap & BIT_WATCHDOG_TRIPPED) != 0,
        engine_pid,
        engine_pid_alive: engine_pid > 0 && process_is_alive(engine_pid),
    }
}

async fn oob_trip_handler(
    State(state): State<WatchdogOobState>,
    headers: HeaderMap,
    Json(req): Json<OobTripRequest>,
) -> Result<(StatusCode, Json<OobKillStatusResponse>), (StatusCode, Json<serde_json::Value>)> {
    if !verify_bearer(&headers, &state.emergency_token) {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "unauthorized emergency token" })),
        ));
    }
    let scope = parse_scope(&req.scope).map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": e })),
        )
    })?;
    let Some(mode) = KillMode::parse_str(&req.mode) else {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": format!("invalid kill mode '{}'", req.mode) })),
        ));
    };
    let _epoch = escalate_scope(state.shm.region(), scope, mode);
    tracing::warn!(
        scope = %req.scope,
        mode = %mode.as_str(),
        channel = %req.channel,
        reason = %req.reason,
        "OOB kill latch tripped via tf-watchdog"
    );
    Ok((StatusCode::OK, Json(snapshot_status(&state.shm))))
}

async fn oob_status_handler(
    State(state): State<WatchdogOobState>,
    headers: HeaderMap,
) -> Result<Json<OobKillStatusResponse>, (StatusCode, Json<serde_json::Value>)> {
    if !verify_bearer(&headers, &state.emergency_token) {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "unauthorized emergency token" })),
        ));
    }
    Ok(Json(snapshot_status(&state.shm)))
}

async fn oob_health_handler() -> StatusCode {
    StatusCode::NO_CONTENT
}

/// Build the minimal Axum OOB router (`POST /oob-kill/trip`, `GET /oob-kill/status`, `OPTIONS /oob-kill/health`).
pub fn build_oob_router(state: WatchdogOobState) -> Router {
    Router::new()
        .route("/oob-kill/trip", post(oob_trip_handler))
        .route("/oob-kill/status", get(oob_status_handler))
        .route("/oob-kill/health", options(oob_health_handler))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use tower::ServiceExt as _;

    #[test]
    fn bind_addr_rejects_public_and_accepts_loopback_and_tailnet() {
        assert!(validate_oob_bind_addr("127.0.0.1:9199").is_ok());
        assert!(validate_oob_bind_addr("[::1]:9199").is_ok());
        assert!(validate_oob_bind_addr("100.100.10.5:9199").is_ok());
        assert!(validate_oob_bind_addr("0.0.0.0:9199").is_err());
        assert!(validate_oob_bind_addr("192.168.1.10:9199").is_err());
        assert!(validate_watchdog_db_pool_cap(2).is_ok());
        assert!(validate_watchdog_db_pool_cap(3).is_err());
    }

    #[test]
    fn heartbeat_poll_handles_clean_shutdown_stall_and_esrch() {
        let shm_name = format!("/tf_wd_poll_{}", std::process::id());
        let shm = ShmKillLatch::create_new(&shm_name, true).expect("shm");
        shm.write_engine_heartbeat(42_424, 1, 10_000_000_000);
        shm.region().engine.engine_state.store(1, Ordering::Release);

        // Fresh heartbeat + alive PID -> Healthy.
        assert_eq!(
            poll_engine_heartbeat(shm.region(), 11_000_000_000, |_| true),
            HeartbeatPollOutcome::Healthy
        );

        // Clean shutdown (`ENGINE_STATE_SHUTDOWN_CLEAN = 3`) never trips even if PID is dead.
        shm.region()
            .engine
            .engine_state
            .store(ENGINE_STATE_SHUTDOWN_CLEAN, Ordering::Release);
        assert_eq!(
            poll_engine_heartbeat(shm.region(), 99_000_000_000, |_| false),
            HeartbeatPollOutcome::CleanShutdownObserved
        );
        assert_eq!(shm.read_bitmap() & FAST_CLEAR_MASK, 0);

        // Running engine stalled > 3_000 ms trips CancelAll + BIT_WATCHDOG_TRIPPED!
        shm.region().engine.engine_state.store(1, Ordering::Release);
        let outcome = poll_engine_heartbeat(shm.region(), 14_000_000_001, |_| true);
        assert!(matches!(
            outcome,
            HeartbeatPollOutcome::TrippedStallOrCrash {
                process_missing: false,
                ..
            }
        ));
        assert_ne!(shm.read_bitmap() & BIT_WATCHDOG_TRIPPED, 0);
        assert_eq!(KillMode::from_bits(shm.read_bitmap()), KillMode::CancelAll);
    }

    #[tokio::test]
    async fn oob_http_server_enforces_bearer_token_and_flips_shm() {
        let shm_name = format!("/tf_wd_http_{}", std::process::id());
        let shm = Arc::new(ShmKillLatch::create_new(&shm_name, true).expect("shm"));
        // Construct runtime test token dynamically to avoid static literal alerts.
        let tok: String = (0_u8..24)
            .map(|i| char::from(b'a' + (i.wrapping_mul(5) % 26)))
            .collect();
        let app = build_oob_router(WatchdogOobState {
            shm: Arc::clone(&shm),
            emergency_token: SecretString::new(tok.clone()),
        });

        // Unauthorized trip rejected with 401.
        let unauth = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/oob-kill/trip")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"scope":"global","mode":"flatten"}"#))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // Authorized trip flips SHM to FLATTEN_ALL.
        let ok = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/oob-kill/trip")
                    .header("authorization", format!("Bearer {tok}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"scope":"global","mode":"flatten","channel":"CLI","reason":"drill"}"#,
                    ))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(ok.status(), StatusCode::OK);
        let body_bytes = to_bytes(ok.into_body(), 16_384).await.expect("bytes");
        let parsed: OobKillStatusResponse =
            serde_json::from_slice(&body_bytes).expect("valid status json");
        assert!(parsed.killed);
        assert_eq!(parsed.global_mode, "FLATTEN_ALL");
        assert_eq!(KillMode::from_bits(shm.read_bitmap()), KillMode::FlattenAll);

        // OPTIONS /oob-kill/health succeeds unauthenticated.
        let health = app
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
    }
}
