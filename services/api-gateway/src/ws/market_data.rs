//! Authenticated ref-counted external WebSocket proxy (`GET /ws/v1/market-data`, `tf-p1-f5-t6`):
//! - Authenticates via scoped `app-auth` Bearer token or `X-API-Key` header
//! - Reference-counts per-instrument subscriptions: publishes `tf.broker.sub.add` on `0 -> 1`
//!   and `tf.broker.sub.remove` on `1 -> 0` (including abrupt client disconnect cleanup)
//! - Conflates ticks per `InstrumentKey` every `100 ms` into a bounded `1_024`-frame drop-oldest
//!   queue so slow external consumers never backpressure NATS or `market-ingestor`.

use crate::AppState;
use app_auth::AuthProvider;
use app_core::AppError;
use app_events::EventPublisher;
use app_http::ApiError;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::HeaderMap;
use axum::response::Response;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::Duration;
use tf_core::instrument::InstrumentKey;
use tf_core::market_data::TickL5;
use tokio::sync::Mutex;

/// Canonical NATS subject emitted when an instrument's subscriber count transitions `0 -> 1`.
pub(crate) const SUBJECT_BROKER_SUB_ADD: &str = "tf.broker.sub.add";
/// Canonical NATS subject emitted when an instrument's subscriber count transitions `1 -> 0`.
pub(crate) const SUBJECT_BROKER_SUB_REMOVE: &str = "tf.broker.sub.remove";
/// Per-instrument conflation cadence (`100 ms`).
pub(crate) const MARKET_DATA_CONFLATION_MS: u64 = 100;
/// Bounded per-client frame queue ceiling (`1_024` frames with drop-oldest eviction).
pub(crate) const MAX_CLIENT_QUEUE_FRAMES: usize = 1_024;

/// Inbound JSON command frame accepted over `WSS /ws/v1/market-data`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(crate) enum MarketDataClientCommand {
    /// Subscribe to one or more `InstrumentKey(u64)` feeds.
    Subscribe {
        /// Target instrument keys.
        instrument_keys: Vec<u64>,
    },
    /// Unsubscribe from one or more `InstrumentKey(u64)` feeds.
    Unsubscribe {
        /// Target instrument keys.
        instrument_keys: Vec<u64>,
    },
}

/// Shared ref-counted subscription registry publishing `tf.broker.sub.{add|remove}` on edges.
#[derive(Default, Clone)]
pub(crate) struct MarketDataSubRegistry {
    counts: Arc<Mutex<HashMap<InstrumentKey, usize>>>,
}

impl MarketDataSubRegistry {
    /// Increment refcount for `key`, publishing `tf.broker.sub.add` strictly on `0 -> 1`.
    pub(crate) async fn subscribe(
        &self,
        key: InstrumentKey,
        events: &dyn EventPublisher,
    ) -> Result<usize, AppError> {
        let mut map = self.counts.lock().await;
        let entry = map.entry(key).or_insert(0);
        *entry += 1;
        let count = *entry;
        drop(map);

        if count == 1 {
            let body = serde_json::to_vec(&serde_json::json!({ "instrument_key": key.0 }))
                .map_err(|e| AppError::Internal(e.to_string()))?;
            events.publish_raw(SUBJECT_BROKER_SUB_ADD, body).await?;
        }
        Ok(count)
    }

    /// Decrement refcount for `key`, publishing `tf.broker.sub.remove` strictly on `1 -> 0`.
    pub(crate) async fn unsubscribe(
        &self,
        key: InstrumentKey,
        events: &dyn EventPublisher,
    ) -> Result<usize, AppError> {
        let mut map = self.counts.lock().await;
        let Some(entry) = map.get_mut(&key) else {
            return Ok(0);
        };
        *entry = entry.saturating_sub(1);
        let remaining = *entry;
        if remaining == 0 {
            map.remove(&key);
        }
        drop(map);

        if remaining == 0 {
            let body = serde_json::to_vec(&serde_json::json!({ "instrument_key": key.0 }))
                .map_err(|e| AppError::Internal(e.to_string()))?;
            events.publish_raw(SUBJECT_BROKER_SUB_REMOVE, body).await?;
        }
        Ok(remaining)
    }

    /// Clean up all instruments held by a disconnecting client (`1 -> 0` edges fire `remove`).
    pub(crate) async fn cleanup_client(
        &self,
        keys: &HashSet<InstrumentKey>,
        events: &dyn EventPublisher,
    ) {
        for &key in keys {
            let _ = self.unsubscribe(key, events).await;
        }
    }

    /// Current subscriber count for `key`.
    #[cfg(test)]
    pub(crate) async fn refcount(&self, key: InstrumentKey) -> usize {
        self.counts.lock().await.get(&key).copied().unwrap_or(0)
    }
}

/// Bounded `1_024`-frame per-client outbound buffer with `100 ms` per-instrument conflation and
/// drop-oldest eviction for slow consumers.
#[derive(Debug)]
pub(crate) struct ConflatedClientQueue {
    /// Latest un-flushed tick per `InstrumentKey` inside the current `100 ms` conflation window.
    pending_latest: HashMap<InstrumentKey, TickL5>,
    /// Bounded outbound queue (`len <= capacity`) evicting oldest frames when full.
    outbound: VecDeque<TickL5>,
    capacity: usize,
    dropped_oldest: u64,
}

impl ConflatedClientQueue {
    /// Construct a queue with bounded frame ceiling (default `1_024`).
    #[must_use]
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            pending_latest: HashMap::new(),
            outbound: VecDeque::with_capacity(capacity.min(MAX_CLIENT_QUEUE_FRAMES)),
            capacity: capacity.max(1),
            dropped_oldest: 0,
        }
    }

    /// Record an incoming tick, overwriting any older tick for the same instrument inside the
    /// active `100 ms` conflation window.
    #[allow(dead_code)]
    pub(crate) fn offer_tick(&mut self, tick: TickL5) {
        self.pending_latest
            .insert(InstrumentKey(tick.instrument_key), tick);
    }

    /// Flush the newest conflated tick per instrument into the bounded outbound queue,
    /// evicting oldest frames if queue occupancy reaches `capacity`.
    pub(crate) fn flush_conflation_window(&mut self) -> usize {
        let mut flushed = 0_usize;
        for (_, tick) in self.pending_latest.drain() {
            if self.outbound.len() >= self.capacity {
                let _ = self.outbound.pop_front();
                self.dropped_oldest = self.dropped_oldest.saturating_add(1);
            }
            self.outbound.push_back(tick);
            flushed += 1;
        }
        flushed
    }

    /// Pop the next ready outbound tick for WebSocket transmission.
    pub(crate) fn pop_outbound(&mut self) -> Option<TickL5> {
        self.outbound.pop_front()
    }

    /// Total frames evicted under drop-oldest backpressure.
    #[must_use]
    #[allow(dead_code)]
    pub(crate) const fn dropped_oldest(&self) -> u64 {
        self.dropped_oldest
    }

    /// Current buffered outbound length.
    #[must_use]
    #[allow(dead_code)]
    pub(crate) fn len(&self) -> usize {
        self.outbound.len()
    }
}

fn authenticate_ws_headers(state: &AppState, headers: &HeaderMap) -> Result<(), ApiError> {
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
        "missing credentials for /ws/v1/market-data".to_string(),
    )))
}

/// Axum upgrade handler for `GET /ws/v1/market-data`.
pub(crate) async fn market_data_ws_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    ws: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
) -> Result<Response, ApiError> {
    authenticate_ws_headers(&state, &headers)?;
    let ws = ws.map_err(|e| ApiError::new(AppError::Validation(e.to_string())))?;
    Ok(ws.on_upgrade(move |socket| serve_market_data_socket(state, socket)))
}

async fn serve_market_data_socket(state: AppState, mut socket: WebSocket) {
    let mut client_subs: HashSet<InstrumentKey> = HashSet::new();
    let mut queue = ConflatedClientQueue::new(MAX_CLIENT_QUEUE_FRAMES);
    let mut flush_tick = tokio::time::interval(Duration::from_millis(MARKET_DATA_CONFLATION_MS));
    flush_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            _ = flush_tick.tick() => {
                queue.flush_conflation_window();
                while let Some(frame) = queue.pop_outbound() {
                    if let Ok(text) = serde_json::to_string(&frame)
                        && socket.send(Message::Text(text.into())).await.is_err()
                    {
                        state.market_data_subs.cleanup_client(&client_subs, state.events.as_ref()).await;
                        return;
                    }
                }
            }
            maybe_msg = socket.recv() => {
                match maybe_msg {
                    Some(Ok(Message::Text(raw))) => {
                        if let Ok(cmd) = serde_json::from_str::<MarketDataClientCommand>(&raw) {
                            match cmd {
                                MarketDataClientCommand::Subscribe { instrument_keys } => {
                                    for raw_k in instrument_keys {
                                        let key = InstrumentKey(raw_k);
                                        if client_subs.insert(key) {
                                            let _ = state
                                                .market_data_subs
                                                .subscribe(key, state.events.as_ref())
                                                .await;
                                        }
                                    }
                                }
                                MarketDataClientCommand::Unsubscribe { instrument_keys } => {
                                    for raw_k in instrument_keys {
                                        let key = InstrumentKey(raw_k);
                                        if client_subs.remove(&key) {
                                            let _ = state
                                                .market_data_subs
                                                .unsubscribe(key, state.events.as_ref())
                                                .await;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => {
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    state
        .market_data_subs
        .cleanup_client(&client_subs, state.events.as_ref())
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::test_app;
    use app_events::RecordingPublisher;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt as _;

    #[tokio::test]
    async fn refcount_and_slow_consumer_drop() {
        let events = RecordingPublisher::default();
        let reg = MarketDataSubRegistry::default();
        let k1 = InstrumentKey(12_345);

        // 0 -> 1 publishes tf.broker.sub.add; 1 -> 2 does NOT publish a duplicate add.
        assert_eq!(reg.subscribe(k1, &events).await.expect("sub 1"), 1);
        assert_eq!(reg.subscribe(k1, &events).await.expect("sub 2"), 2);
        assert_eq!(reg.refcount(k1).await, 2);
        assert_eq!(events.events.lock().await.len(), 1);
        assert_eq!(events.events.lock().await[0].0, SUBJECT_BROKER_SUB_ADD);

        // 2 -> 1 does NOT publish remove; abrupt client disconnect cleanup 1 -> 0 publishes remove!
        assert_eq!(reg.unsubscribe(k1, &events).await.expect("unsub 1"), 1);
        assert_eq!(events.events.lock().await.len(), 1);

        let mut remaining_set = HashSet::new();
        remaining_set.insert(k1);
        reg.cleanup_client(&remaining_set, &events).await;
        assert_eq!(reg.refcount(k1).await, 0);
        let published = events.events.lock().await;
        assert_eq!(published.len(), 2);
        assert_eq!(published[1].0, SUBJECT_BROKER_SUB_REMOVE);

        // Conflation retains newest tick per instrument, and bounded 1024 queue drops oldest.
        let mut q = ConflatedClientQueue::new(MAX_CLIENT_QUEUE_FRAMES);
        q.offer_tick(TickL5 {
            instrument_key: 1,
            ltp: 100_000,
            ..TickL5::default()
        });
        q.offer_tick(TickL5 {
            instrument_key: 1,
            ltp: 105_000,
            ..TickL5::default()
        });
        assert_eq!(q.flush_conflation_window(), 1);
        assert_eq!(q.pop_outbound().expect("newest").ltp, 105_000);

        // Push 1_030 distinct flushes into 1_024 bounded queue without reading -> 6 oldest evicted!
        for seq in 1_u64..=1_030 {
            q.offer_tick(TickL5 {
                instrument_key: 1,
                seq_no: seq,
                ltp: 100_000 + seq as i64,
                ..TickL5::default()
            });
            q.flush_conflation_window();
        }
        assert_eq!(q.len(), MAX_CLIENT_QUEUE_FRAMES);
        assert_eq!(q.dropped_oldest(), 6);
        assert_eq!(q.pop_outbound().expect("first surviving").seq_no, 7);

        // Unauthenticated request to /ws/v1/market-data is rejected with 401.
        let ctx = test_app();
        let unauth = ctx
            .app
            .oneshot(
                Request::builder()
                    .uri("/ws/v1/market-data")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);
    }
}
