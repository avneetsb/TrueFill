//! Authenticated UI WebSocket stream proxy (`GET /ws/v1/stream`, `tf-p1-f8-t5`):
//! - Authenticates via `HttpOnly` session cookie (or Bearer / `X-API-Key` for CLI tooling)
//! - Conflates non-safety market/broker/job updates every `150 ms` (configurable `50..=1_000 ms`)
//!   keyed by `(topic, key)` into a bounded `1_024`-frame drop-oldest outbound queue
//! - Delivers safety topics `tf.kill.latch` and `tf.alerts.ack` **immediately (`0 ms` bypass)**
//!   ahead of conflated buckets
//! - Tags every emitted frame with a strictly monotonic `seq: u64` so the browser detects dropped
//!   bursts and triggers snapshot resync.

use crate::AppState;
use app_auth::session_store::ACCESS_COOKIE_NAME;
use app_auth::{AuthProvider, SESSION_COOKIE_NAME};
use app_core::AppError;
use app_http::{ApiError, ErrorBody};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Extension, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;
use tokio::sync::{broadcast, mpsc};
use uuid::Uuid;

/// Default UI stream conflation cadence (`150 ms`).
pub(crate) const DEFAULT_STREAM_CONFLATION_MS: u64 = 150;
/// Minimum permitted operator-configured conflation cadence (`50 ms`).
pub(crate) const MIN_STREAM_CONFLATION_MS: u64 = 50;
/// Maximum permitted operator-configured conflation cadence (`1_000 ms`).
pub(crate) const MAX_STREAM_CONFLATION_MS: u64 = 1_000;
/// Bounded per-client outbound frame queue ceiling (`1_024` frames with drop-oldest eviction).
pub(crate) const MAX_STREAM_QUEUE_FRAMES: usize = 1_024;

/// Safety topic bypassing `150 ms` conflation (`0 ms` immediate dispatch).
pub(crate) const TOPIC_KILL_LATCH: &str = "tf.kill.latch";
/// Alert acknowledgement topic bypassing `150 ms` conflation (`0 ms` immediate dispatch).
pub(crate) const TOPIC_ALERTS_ACK: &str = "tf.alerts.ack";
/// Periodic heartbeat interval keeping the browser's `3,000 ms` stale watchdog green (`1,000 ms`).
pub(crate) const STREAM_HEARTBEAT_MS: u64 = 1_000;
/// Maximum subscribed topics allowed per WebSocket client (`WS_ERR_TOPIC_LIMIT`).
pub(crate) const MAX_TOPICS_PER_CLIENT: usize = 500;
/// Error code emitted on invalid inbound topic syntax.
pub(crate) const WS_ERR_BAD_TOPIC: &str = "WS_ERR_BAD_TOPIC";

/// Validates inbound topic strings (`1..=128` safe ASCII chars, no whitespace/control chars).
#[must_use]
pub(crate) fn is_valid_topic(topic: &str) -> bool {
    let len = topic.len();
    len >= 1
        && len <= 128
        && topic
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'*' | b':'))
}

/// Returns `true` if `topic` passes the client's subscription filter.
/// Safety topics (`tf.kill.latch`, `tf.alerts.ack`, `tf.certs.updated`) ALWAYS pass.
#[must_use]
pub(crate) fn topic_matches_filter(
    filters: &std::collections::BTreeSet<String>,
    topic: &str,
) -> bool {
    if is_priority_safety_topic(topic) || filters.is_empty() {
        return true;
    }
    filters.iter().any(|pat| {
        if let Some(prefix) = pat.strip_suffix(".*") {
            topic == prefix || topic.starts_with(&format!("{prefix}."))
        } else if let Some(prefix) = pat.strip_suffix('*') {
            topic.starts_with(prefix)
        } else {
            topic == pat
        }
    })
}

/// Inbound WebSocket command frame accepted from the browser cockpit.
#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
pub(crate) enum WsClientCommand {
    Subscribe {
        topics: Vec<String>,
        #[allow(dead_code)]
        conflation_ms: Option<u64>,
    },
    Unsubscribe {
        topics: Vec<String>,
    },
    Ping {
        #[allow(dead_code)]
        client_ts_ms: Option<i64>,
    },
}
/// P0 critical alert emission topic bypassing `150 ms` conflation (`0 ms` immediate dispatch).
pub(crate) const TOPIC_ALERTS_P0: &str = "tf.alerts.emit.p0";
/// certificate issuance/revocation topic bypassing `150 ms` conflation (`0 ms` immediate dispatch).
pub(crate) const TOPIC_CERTS_UPDATED: &str = "tf.certs.updated";

/// Returns `true` for priority safety topics that MUST bypass the `150 ms` conflation bucket.
#[must_use]
pub(crate) fn is_priority_safety_topic(topic: &str) -> bool {
    topic == TOPIC_KILL_LATCH
        || topic == TOPIC_ALERTS_ACK
        || topic == TOPIC_ALERTS_P0
        || topic == TOPIC_CERTS_UPDATED
}

/// Optional query parameters on `GET /ws/v1/stream`.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct StreamQuery {
    /// Operator-configured conflation interval in milliseconds (clamped to `50..=1_000 ms`).
    pub conflation_ms: Option<u64>,
}

/// Raw inbound stream event fanned in from NATS Core (`tf.ticks.l5.*`, `tf.broker.health.*`,
/// `tf.jobs.events`, `tf.kill.latch`, `tf.alerts.ack`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StreamEvent {
    /// Canonical NATS subject / topic name.
    pub topic: String,
    /// Conflation bucket key (e.g. `instrument_key`, `broker_id`, or `job_id`).
    pub key: String,
    /// Serialized JSON payload (integer monetary values only).
    pub payload: serde_json::Value,
    /// Server ingestion timestamp in UTC milliseconds.
    pub ts_ms: i64,
}

/// Outbound WebSocket envelope emitted to the UI with strictly monotonic `seq`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StreamFrame {
    /// Strictly monotonic per-connection sequence number (`1, 2, 3, ...`).
    pub seq: u64,
    /// `true` when delivered via the `0 ms` immediate safety priority channel.
    pub priority: bool,
    /// Canonical NATS topic.
    pub topic: String,
    /// Conflation key.
    pub key: String,
    /// Event payload.
    pub payload: serde_json::Value,
    /// Server emission timestamp in UTC milliseconds.
    pub ts_ms: i64,
    /// Cumulative dropped-oldest frame count if the client fell behind `1_024` frames.
    pub dropped_oldest: u64,
}

/// Shared broadcast hub allowing gateway routes and NATS subscribers to fan events into `/ws/v1/stream`.
#[derive(Clone)]
pub(crate) struct UiStreamHub {
    priority_tx: broadcast::Sender<StreamEvent>,
    normal_tx: broadcast::Sender<StreamEvent>,
}

impl Default for UiStreamHub {
    fn default() -> Self {
        let (priority_tx, _) = broadcast::channel(256);
        let (normal_tx, _) = broadcast::channel(MAX_STREAM_QUEUE_FRAMES);
        Self {
            priority_tx,
            normal_tx,
        }
    }
}

impl UiStreamHub {
    /// Publish an event onto the appropriate lane (`0 ms` priority vs `150 ms` conflated).
    pub(crate) fn publish(&self, event: StreamEvent) {
        if is_priority_safety_topic(&event.topic) {
            let _ = self.priority_tx.send(event);
        } else {
            let _ = self.normal_tx.send(event);
        }
    }

    /// Subscribe to both priority (`0 ms`) and normal (`150 ms`) channels.
    #[must_use]
    pub(crate) fn subscribe(
        &self,
    ) -> (
        broadcast::Receiver<StreamEvent>,
        broadcast::Receiver<StreamEvent>,
    ) {
        (self.priority_tx.subscribe(), self.normal_tx.subscribe())
    }
}

/// Per-connection bounded conflation queue with `0 ms` priority bypass and monotonic `seq`.
#[derive(Debug)]
pub(crate) struct StreamConflationQueue {
    pending: BTreeMap<(String, String), StreamEvent>,
    outbound: VecDeque<StreamFrame>,
    capacity: usize,
    next_seq: u64,
    dropped_oldest: u64,
}

impl StreamConflationQueue {
    /// Construct a queue with bounded capacity (`1_024` default).
    #[must_use]
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            pending: BTreeMap::new(),
            outbound: VecDeque::with_capacity(capacity.min(MAX_STREAM_QUEUE_FRAMES)),
            capacity: capacity.max(1),
            next_seq: 0,
            dropped_oldest: 0,
        }
    }

    fn alloc_seq(&mut self) -> u64 {
        self.next_seq = self.next_seq.saturating_add(1);
        self.next_seq
    }

    /// Emit a priority safety frame (`tf.kill.latch` / `tf.alerts.ack`) immediately (`0 ms`).
    pub(crate) fn make_priority_frame(&mut self, ev: StreamEvent) -> StreamFrame {
        let seq = self.alloc_seq();
        StreamFrame {
            seq,
            priority: true,
            topic: ev.topic,
            key: ev.key,
            payload: ev.payload,
            ts_ms: ev.ts_ms,
            dropped_oldest: self.dropped_oldest,
        }
    }

    /// Buffer a non-safety event into the active `150 ms` conflation map keyed by `(topic, key)`.
    pub(crate) fn offer_conflated(&mut self, ev: StreamEvent) {
        self.pending.insert((ev.topic.clone(), ev.key.clone()), ev);
    }

    /// Flush conflated `(topic, key)` entries into the bounded `1_024`-frame drop-oldest queue.
    pub(crate) fn flush_conflated(&mut self) -> usize {
        let mut flushed = 0_usize;
        let drained: Vec<StreamEvent> = std::mem::take(&mut self.pending).into_values().collect();
        for ev in drained {
            if self.outbound.len() >= self.capacity {
                let _ = self.outbound.pop_front();
                self.dropped_oldest = self.dropped_oldest.saturating_add(1);
            }
            let seq = self.alloc_seq();
            self.outbound.push_back(StreamFrame {
                seq,
                priority: false,
                topic: ev.topic,
                key: ev.key,
                payload: ev.payload,
                ts_ms: ev.ts_ms,
                dropped_oldest: self.dropped_oldest,
            });
            flushed += 1;
        }
        flushed
    }

    /// Pop the next conflated frame ready for socket emission.
    pub(crate) fn pop_outbound(&mut self) -> Option<StreamFrame> {
        self.outbound.pop_front()
    }
}

fn extract_named_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get("cookie")?.to_str().ok()?;
    for pair in raw.split(';') {
        let trimmed = pair.trim();
        if let Some((k, v)) = trimmed.split_once('=')
            && k.trim() == name
        {
            return Some(v.trim().to_string());
        }
    }
    None
}

async fn authenticate_stream_request(
    state: &AppState,
    headers: &HeaderMap,
    ext_op: Option<&api_gateway::zero_trust::AuthenticatedOperator>,
) -> Result<(Option<Uuid>, Option<Uuid>), Response> {
    if !state.auth_gateway.verify_ws_origin(headers) {
        return Err(ErrorBody::new(
            StatusCode::FORBIDDEN,
            "ERR_CSWSH_ORIGIN",
            "Cross-origin WebSocket upgrade rejected.",
            None,
        )
        .into_response());
    }
    if let Some(op) = ext_op {
        if op.is_locked {
            return Err(ErrorBody::new(
                StatusCode::LOCKED,
                "ERR_SESSION_LOCKED",
                "Session is idle-locked; unlock before connecting stream.",
                None,
            )
            .into_response());
        }
        return Ok((op.session_id, op.family_id));
    }
    if let Some(access_tok) = extract_named_cookie(headers, ACCESS_COOKIE_NAME) {
        match state
            .auth_gateway
            .sessions
            .verify_access(&access_tok, Utc::now())
            .await
        {
            Ok((claims, is_locked)) => {
                if is_locked {
                    return Err(ErrorBody::new(
                        StatusCode::LOCKED,
                        "ERR_SESSION_LOCKED",
                        "Session is idle-locked; unlock before connecting stream.",
                        None,
                    )
                    .into_response());
                }
                return Ok((Some(claims.session_id), Some(claims.family_id)));
            }
            Err(_) => {
                return Err(ErrorBody::new(
                    StatusCode::UNAUTHORIZED,
                    "ERR_UNAUTHORIZED",
                    "invalid or revoked session for /ws/v1/stream",
                    None,
                )
                .into_response());
            }
        }
    }
    if let Some(cookie) = extract_named_cookie(headers, SESSION_COOKIE_NAME) {
        state
            .auth
            .verify_session(&cookie)
            .map_err(|e| ApiError::new(e).into_response())?;
        return Ok((None, None));
    }
    if let Some(key) = headers.get("x-api-key").and_then(|v| v.to_str().ok()) {
        if key.starts_with("tf_ak_") {
            state
                .auth_gateway
                .api_keys
                .verify_bearer_key(
                    key,
                    app_auth::api_keys::ApiKeyScope::ReadOverview,
                    Utc::now(),
                )
                .map_err(|e| {
                    ErrorBody::new(StatusCode::UNAUTHORIZED, "ERR_API_KEY", e.to_string(), None)
                        .into_response()
                })?;
            return Ok((None, None));
        }
        state
            .auth
            .verify_api_key(key)
            .map_err(|e| ApiError::new(e).into_response())?;
        return Ok((None, None));
    }
    if let Some(authz) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        if let Some(bearer) = authz.strip_prefix("Bearer ") {
            if bearer.starts_with("tf_ak_") {
                state
                    .auth_gateway
                    .api_keys
                    .verify_bearer_key(
                        bearer,
                        app_auth::api_keys::ApiKeyScope::ReadOverview,
                        Utc::now(),
                    )
                    .map_err(|e| {
                        ErrorBody::new(StatusCode::UNAUTHORIZED, "ERR_API_KEY", e.to_string(), None)
                            .into_response()
                    })?;
                return Ok((None, None));
            }
            if state.auth.verify_session(bearer).is_ok() {
                return Ok((None, None));
            }
            if let Ok((claims, is_locked)) = state
                .auth_gateway
                .sessions
                .verify_access(bearer, Utc::now())
                .await
            {
                if is_locked {
                    return Err(ErrorBody::new(
                        StatusCode::LOCKED,
                        "ERR_SESSION_LOCKED",
                        "Session is idle-locked.",
                        None,
                    )
                    .into_response());
                }
                return Ok((Some(claims.session_id), Some(claims.family_id)));
            }
        }
        if let Some(key) = authz.strip_prefix("ApiKey ") {
            state
                .auth
                .verify_api_key(key)
                .map_err(|e| ApiError::new(e).into_response())?;
            return Ok((None, None));
        }
    }
    Err(ApiError::new(AppError::Unauthorized(
        "missing credentials for /ws/v1/stream".to_string(),
    ))
    .into_response())
}

/// Axum upgrade handler for `GET /ws/v1/stream`.
pub(crate) async fn ui_stream_ws_handler(
    State(state): State<AppState>,
    ext_op: Option<Extension<api_gateway::zero_trust::AuthenticatedOperator>>,
    headers: HeaderMap,
    Query(query): Query<StreamQuery>,
    ws: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
) -> Result<Response, Response> {
    let (session_id, family_id) =
        authenticate_stream_request(&state, &headers, ext_op.as_ref().map(|e| &e.0)).await?;
    let conflation_ms = query
        .conflation_ms
        .unwrap_or(DEFAULT_STREAM_CONFLATION_MS)
        .clamp(MIN_STREAM_CONFLATION_MS, MAX_STREAM_CONFLATION_MS);
    let ws = ws.map_err(|e| ApiError::new(AppError::Validation(e.to_string())).into_response())?;
    Ok(ws.on_upgrade(move |socket| {
        serve_ui_stream_socket(state, socket, conflation_ms, session_id, family_id)
    }))
}

/// Pump priority (`0 ms`) and conflated (`conflation_ms`) events into an outbound channel.
pub(crate) async fn pump_stream_events(
    mut priority_rx: broadcast::Receiver<StreamEvent>,
    mut normal_rx: broadcast::Receiver<StreamEvent>,
    conflation_ms: u64,
    out_tx: mpsc::Sender<StreamFrame>,
) {
    let mut queue = StreamConflationQueue::new(MAX_STREAM_QUEUE_FRAMES);
    let mut tick = tokio::time::interval(Duration::from_millis(conflation_ms));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    // Consume the immediate first tick so normal events wait one full conflation window.
    let _ = tick.tick().await;

    loop {
        tokio::select! {
            biased;
            prio = priority_rx.recv() => {
                match prio {
                    Ok(ev) => {
                        let frame = queue.make_priority_frame(ev);
                        if out_tx.send(frame).await.is_err() {
                            return;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => return,
                }
            }
            norm = normal_rx.recv() => {
                match norm {
                    Ok(ev) => {
                        if is_priority_safety_topic(&ev.topic) {
                            let frame = queue.make_priority_frame(ev);
                            if out_tx.send(frame).await.is_err() {
                                return;
                            }
                        } else {
                            queue.offer_conflated(ev);
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => return,
                }
            }
            _ = tick.tick() => {
                queue.flush_conflated();
                while let Some(frame) = queue.pop_outbound() {
                    if out_tx.send(frame).await.is_err() {
                        return;
                    }
                }
            }
        }
    }
}

async fn serve_ui_stream_socket(
    state: AppState,
    mut socket: WebSocket,
    conflation_ms: u64,
    session_id: Option<Uuid>,
    family_id: Option<Uuid>,
) {
    let (priority_rx, normal_rx) = state.ui_stream_hub.subscribe();
    let mut auth_ev_rx = state.auth_gateway.subscribe_session_events();
    let (out_tx, mut out_rx) = mpsc::channel::<StreamFrame>(MAX_STREAM_QUEUE_FRAMES);

    let pump = tokio::spawn(pump_stream_events(
        priority_rx,
        normal_rx,
        conflation_ms,
        out_tx,
    ));

    // Send immediate initial Snapshot so SafetyHeader & Home hydrate in zero wait ticks.
    let initial_snapshot = state.home.build_header_snapshot();
    if let Ok(text) = serde_json::to_string(&serde_json::json!({
        "type": "Snapshot",
        "seq": 0,
        "priority": true,
        "topic": "sys.header_snapshot",
        "key": "global",
        "payload": initial_snapshot,
        "ts_ms": Utc::now().timestamp_millis(),
    })) {
        let _ = socket.send(Message::Text(text.into())).await;
    }

    let mut heartbeat = tokio::time::interval(Duration::from_millis(STREAM_HEARTBEAT_MS));
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let _ = heartbeat.tick().await;
    let mut subscribed: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                if let Ok(text) = serde_json::to_string(&serde_json::json!({
                    "type": "Heartbeat",
                    "server_ts_ms": Utc::now().timestamp_millis(),
                    "active_topics": subscribed.len(),
                })) && socket.send(Message::Text(text.into())).await.is_err() {
                    break;
                }
            }
            ev_res = auth_ev_rx.recv() => {
                if let Ok(ev) = ev_res {
                    let revoked_self = match ev.event_type.as_str() {
                        "SESSION_REVOKED" => session_id.is_some() && ev.session_id == session_id,
                        "FAMILY_REVOKED" => family_id.is_some() && ev.family_id == family_id,
                        "SESSIONS_REVOKED_OTHERS" => session_id.is_some() && ev.session_id != session_id,
                        _ => false,
                    };
                    if revoked_self {
                        let _ = socket.send(Message::Close(None)).await;
                        break;
                    }
                }
            }
            maybe_frame = out_rx.recv() => {
                let Some(frame) = maybe_frame else { break; };
                if !topic_matches_filter(&subscribed, &frame.topic) {
                    continue;
                }
                if let Ok(text) = serde_json::to_string(&frame)
                    && socket.send(Message::Text(text.into())).await.is_err()
                {
                    break;
                }
            }
            maybe_msg = socket.recv() => {
                match maybe_msg {
                    Some(Ok(Message::Text(raw))) => {
                        if let Ok(cmd) = serde_json::from_str::<WsClientCommand>(&raw) {
                            match cmd {
                                WsClientCommand::Subscribe { topics, .. } => {
                                    if let Some(bad) = topics.iter().find(|t| !is_valid_topic(t)) {
                                        if let Ok(err_txt) = serde_json::to_string(&serde_json::json!({
                                            "type": "Error",
                                            "code": WS_ERR_BAD_TOPIC,
                                            "message": format!("Invalid topic pattern '{bad}'."),
                                        })) {
                                            let _ = socket.send(Message::Text(err_txt.into())).await;
                                        }
                                    } else if subscribed.len().saturating_add(topics.len()) > MAX_TOPICS_PER_CLIENT {
                                        if let Ok(err_txt) = serde_json::to_string(&serde_json::json!({
                                            "type": "Error",
                                            "code": "WS_ERR_TOPIC_LIMIT",
                                            "message": "Maximum 500 topics per WebSocket client exceeded.",
                                        })) {
                                            let _ = socket.send(Message::Text(err_txt.into())).await;
                                        }
                                    } else {
                                        for t in topics {
                                            subscribed.insert(t);
                                        }
                                    }
                                }
                                WsClientCommand::Unsubscribe { topics } => {
                                    for t in topics {
                                        subscribed.remove(&t);
                                    }
                                }
                                WsClientCommand::Ping { .. } => {
                                    if let Ok(hb) = serde_json::to_string(&serde_json::json!({
                                        "type": "Heartbeat",
                                        "server_ts_ms": Utc::now().timestamp_millis(),
                                        "active_topics": subscribed.len(),
                                    })) {
                                        let _ = socket.send(Message::Text(hb.into())).await;
                                    }
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        let _ = socket.send(Message::Pong(payload)).await;
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }

    pump.abort();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::test_app;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use std::time::Instant;
    use tower::ServiceExt as _;

    #[tokio::test]
    async fn kill_latch_bypasses_150ms_conflation() {
        let hub = UiStreamHub::default();
        let (prio_rx, norm_rx) = hub.subscribe();
        let (out_tx, mut out_rx) = mpsc::channel(64);

        let pump = tokio::spawn(pump_stream_events(
            prio_rx,
            norm_rx,
            DEFAULT_STREAM_CONFLATION_MS,
            out_tx,
        ));

        // Publish two normal market tick updates for the same key (should conflate & wait 150 ms).
        hub.publish(StreamEvent {
            topic: "tf.ticks.l5.1001".to_string(),
            key: "1001".to_string(),
            payload: serde_json::json!({ "ltp_1e4": 245_000_000 }),
            ts_ms: 1_700_000_000_001,
        });
        hub.publish(StreamEvent {
            topic: "tf.ticks.l5.1001".to_string(),
            key: "1001".to_string(),
            payload: serde_json::json!({ "ltp_1e4": 245_050_000 }),
            ts_ms: 1_700_000_000_002,
        });

        // Immediately publish a safety kill-latch event: MUST arrive well ahead of 150 ms!
        let start = Instant::now();
        hub.publish(StreamEvent {
            topic: TOPIC_KILL_LATCH.to_string(),
            key: "global".to_string(),
            payload: serde_json::json!({ "latched": true, "reason": "MANUAL_PANIC" }),
            ts_ms: 1_700_000_000_003,
        });

        let first = tokio::time::timeout(Duration::from_millis(80), out_rx.recv())
            .await
            .expect("kill latch must arrive immediately (< 80 ms)")
            .expect("frame");
        let elapsed_ms = start.elapsed().as_millis();
        assert!(
            elapsed_ms < 80,
            "kill latch must bypass 150 ms conflation, got {elapsed_ms} ms"
        );
        assert!(first.priority);
        assert_eq!(first.topic, TOPIC_KILL_LATCH);
        assert_eq!(first.seq, 1);

        // Next frame after the 150 ms conflation tick must be the newest conflated tick with seq == 2.
        let second = tokio::time::timeout(Duration::from_millis(350), out_rx.recv())
            .await
            .expect("conflated tick arrives on 150 ms tick")
            .expect("frame");
        assert!(!second.priority);
        assert_eq!(second.topic, "tf.ticks.l5.1001");
        assert_eq!(second.payload["ltp_1e4"], 245_050_000);
        assert_eq!(second.seq, 2);

        pump.abort();

        // Unauthenticated GET /ws/v1/stream returns 401.
        let ctx = test_app();
        let unauth = ctx
            .app
            .oneshot(
                Request::builder()
                    .uri("/ws/v1/stream")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn topic_validation_prefix_filter_and_safety_bypass() {
        let mut filters = std::collections::BTreeSet::new();
        assert!(topic_matches_filter(&filters, "tf.ticks.l5.NIFTY"));
        assert!(!is_valid_topic("bad topic!"));
        assert!(!is_valid_topic(""));
        assert!(is_valid_topic("tf.ticks.l5.*"));

        filters.insert("tf.ticks.l5.*".to_string());
        assert!(topic_matches_filter(&filters, "tf.ticks.l5.NIFTY"));
        assert!(!topic_matches_filter(&filters, "tf.jobs.events"));
        assert!(topic_matches_filter(&filters, TOPIC_KILL_LATCH));
        assert!(topic_matches_filter(&filters, TOPIC_ALERTS_ACK));
        assert!(topic_matches_filter(&filters, TOPIC_CERTS_UPDATED));
    }
}
