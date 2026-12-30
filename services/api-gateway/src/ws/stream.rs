//! Authenticated UI WebSocket stream proxy (`GET /ws/v1/stream`, `tf-p1-f8-t5`, `ADR-UI-01`):
//! - Authenticates via `HttpOnly` session cookie (or Bearer / `X-API-Key` for CLI tooling)
//! - Conflates non-safety market/broker/job updates every `150 ms` (configurable `50..=1_000 ms`)
//!   keyed by `(topic, key)` into a bounded `1_024`-frame drop-oldest outbound queue
//! - Delivers safety topics `tf.kill.latch` and `tf.alerts.ack` **immediately (`0 ms` bypass)**
//!   ahead of conflated buckets
//! - Tags every emitted frame with a strictly monotonic `seq: u64` so the browser detects dropped
//!   bursts and triggers snapshot resync.

use crate::AppState;
use app_auth::{AuthProvider, SESSION_COOKIE_NAME};
use app_core::AppError;
use app_http::ApiError;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;
use tokio::sync::{broadcast, mpsc};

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

/// Returns `true` for priority safety topics that MUST bypass the `150 ms` conflation bucket.
#[must_use]
pub(crate) fn is_priority_safety_topic(topic: &str) -> bool {
    topic == TOPIC_KILL_LATCH || topic == TOPIC_ALERTS_ACK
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

fn extract_cookie_token(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get("cookie")?.to_str().ok()?;
    for pair in raw.split(';') {
        let trimmed = pair.trim();
        if let Some((k, v)) = trimmed.split_once('=')
            && k.trim() == SESSION_COOKIE_NAME
        {
            return Some(v.trim().to_string());
        }
    }
    None
}

fn authenticate_stream_headers(state: &AppState, headers: &HeaderMap) -> Result<(), ApiError> {
    if let Some(cookie) = extract_cookie_token(headers) {
        state.auth.verify_session(&cookie)?;
        return Ok(());
    }
    if let Some(key) = headers.get("x-api-key").and_then(|v| v.to_str().ok()) {
        state.auth.verify_api_key(key)?;
        return Ok(());
    }
    if let Some(authz) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        if let Some(bearer) = authz.strip_prefix("Bearer ") {
            state.auth.verify_session(bearer)?;
            return Ok(());
        }
        if let Some(key) = authz.strip_prefix("ApiKey ") {
            state.auth.verify_api_key(key)?;
            return Ok(());
        }
    }
    Err(ApiError::new(AppError::Unauthorized(
        "missing credentials for /ws/v1/stream".to_string(),
    )))
}

/// Axum upgrade handler for `GET /ws/v1/stream`.
pub(crate) async fn ui_stream_ws_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<StreamQuery>,
    ws: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
) -> Result<Response, ApiError> {
    authenticate_stream_headers(&state, &headers)?;
    let conflation_ms = query
        .conflation_ms
        .unwrap_or(DEFAULT_STREAM_CONFLATION_MS)
        .clamp(MIN_STREAM_CONFLATION_MS, MAX_STREAM_CONFLATION_MS);
    let ws = ws.map_err(|e| ApiError::new(AppError::Validation(e.to_string())))?;
    Ok(ws.on_upgrade(move |socket| serve_ui_stream_socket(state, socket, conflation_ms)))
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

async fn serve_ui_stream_socket(state: AppState, mut socket: WebSocket, conflation_ms: u64) {
    let (priority_rx, normal_rx) = state.ui_stream_hub.subscribe();
    let (out_tx, mut out_rx) = mpsc::channel::<StreamFrame>(MAX_STREAM_QUEUE_FRAMES);

    let pump = tokio::spawn(pump_stream_events(
        priority_rx,
        normal_rx,
        conflation_ms,
        out_tx,
    ));

    loop {
        tokio::select! {
            maybe_frame = out_rx.recv() => {
                let Some(frame) = maybe_frame else { break; };
                if let Ok(text) = serde_json::to_string(&frame)
                    && socket.send(Message::Text(text.into())).await.is_err()
                {
                    break;
                }
            }
            maybe_msg = socket.recv() => {
                match maybe_msg {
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
}
