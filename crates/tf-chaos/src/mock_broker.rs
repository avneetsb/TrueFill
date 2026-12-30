//! Loopback-Only Scriptable 3-Broker Mock Server (`Dhan=1`, `Zerodha=2`, `Fyers=3`)
//! (`tf-p2-f8-t2`, `FR-C20-02`).
//!
//! Binds strictly to `127.0.0.1` (default ports `19101..19103` or ephemeral `127.0.0.1:0` in
//! parallel tests), verified through [`LoopbackOnlyEndpoint`], exposing `/orders`,
//! `/order_book`, `/cancel`, `/funds`, and `/auth` endpoints driven by [`FaultScript`].

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use tf_core::BrokerId;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use crate::fault_script::{FaultAction, FaultScript};
use crate::loopback_guard::LoopbackOnlyEndpoint;

/// Order placed into the loopback mock broker book.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MockBrokerOrderRequest {
    /// Bijective 18-char alphanumeric `broker_tag`.
    pub broker_tag: String,
    /// Symbol / instrument identifier.
    pub symbol: String,
    /// Order side (`BUY` / `SELL`).
    pub side: String,
    /// Order type (`LIMIT`, `SL`, `MARKET`).
    pub order_type: String,
    /// Product code (`MIS`).
    pub product: String,
    /// Requested quantity.
    pub qty: u32,
    /// Limit price in `1e-4` INR.
    pub limit_price_1e4: i64,
}

/// Persisted order entry inside the mock exchange book.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MockBookEntry {
    /// Exchange-assigned mock broker order ID.
    pub broker_order_id: String,
    /// 18-char `broker_tag` matched during `AMBIGUOUS` reconciliation.
    pub broker_tag: String,
    /// Symbol.
    pub symbol: String,
    /// Side.
    pub side: String,
    /// Order type.
    pub order_type: String,
    /// Total qty.
    pub qty: u32,
    /// Filled qty.
    pub filled_qty: u32,
    /// Status (`OPEN`, `FILLED`, `CANCELLED`, `REJECTED`).
    pub status: String,
    /// Limit price in `1e-4` INR.
    pub limit_price_1e4: i64,
}

/// Shared mutable mock broker ledger & fault script state.
#[derive(Debug, Default)]
pub struct MockBrokerInner {
    /// Scripted faults popped FIFO on `/orders` requests.
    pub script: FaultScript,
    /// Accepted orders on the mock exchange book.
    pub order_book: Vec<MockBookEntry>,
    /// Total inbound `/orders` HTTP calls received.
    pub total_order_requests: u64,
    /// Total inbound `/cancel` calls received.
    pub total_cancel_requests: u64,
    /// True when `/auth` should return `401 Unauthorized` (Drill 11).
    pub auth_fail_401: bool,
    /// Simulated funds staleness override in seconds (Drill 13).
    pub funds_stale_secs: u64,
    /// Next mock broker order sequence.
    pub next_order_seq: u64,
}

/// Handle to a live loopback-bound mock broker HTTP server (`Drop` terminates server cleanly).
pub struct LoopbackMockBroker {
    /// Simulated broker identity (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Verified loopback endpoint (`http://127.0.0.1:<port>`).
    pub endpoint: LoopbackOnlyEndpoint,
    /// Shared inspectable mock state.
    pub state: Arc<Mutex<MockBrokerInner>>,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

impl Drop for LoopbackMockBroker {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

impl LoopbackMockBroker {
    /// Spawn a loopback-only mock broker bound strictly to `127.0.0.1:<port>` (`0` for ephemeral).
    pub async fn spawn(
        broker_id: BrokerId,
        port: u16,
        script: FaultScript,
    ) -> Result<Self, String> {
        let bind_addr = SocketAddr::from(([127, 0, 0, 1], port));
        let listener = TcpListener::bind(bind_addr)
            .await
            .map_err(|e| format!("failed to bind loopback mock broker on {bind_addr}: {e}"))?;
        let local_addr = listener
            .local_addr()
            .map_err(|e| format!("local_addr failed: {e}"))?;
        let endpoint = LoopbackOnlyEndpoint::parse_and_resolve(&format!(
            "http://127.0.0.1:{}",
            local_addr.port()
        ))
        .map_err(|e| e.to_string())?;

        let state = Arc::new(Mutex::new(MockBrokerInner {
            script,
            order_book: Vec::new(),
            total_order_requests: 0,
            total_cancel_requests: 0,
            auth_fail_401: false,
            funds_stale_secs: 0,
            next_order_seq: 1,
        }));

        let app = Router::new()
            .route("/orders", post(handle_place_order))
            .route("/order_book", get(handle_order_book))
            .route("/cancel", post(handle_cancel_all))
            .route("/auth", post(handle_auth))
            .with_state(Arc::clone(&state));

        let (tx, rx) = oneshot::channel();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = rx.await;
                })
                .await;
        });

        Ok(Self {
            broker_id,
            endpoint,
            state,
            shutdown_tx: Some(tx),
        })
    }

    /// Snapshot of all orders currently accepted in the mock exchange book.
    #[must_use]
    pub fn snapshot_order_book(&self) -> Vec<MockBookEntry> {
        self.state
            .lock()
            .map(|g| g.order_book.clone())
            .unwrap_or_default()
    }

    /// Find an accepted order by its exact 18-char `broker_tag` (Drill 04 reconciliation).
    #[must_use]
    pub fn find_by_broker_tag(&self, broker_tag: &str) -> Option<MockBookEntry> {
        self.state.lock().ok().and_then(|g| {
            g.order_book
                .iter()
                .find(|o| o.broker_tag == broker_tag)
                .cloned()
        })
    }

    /// Process a direct in-process order placement against the same deterministic fault script
    /// (used by sub-millisecond deterministic drills while retaining full HTTP mock parity).
    pub fn submit_order_sync(
        &self,
        req: MockBrokerOrderRequest,
    ) -> (StatusCode, serde_json::Value) {
        process_order_request(&self.state, req)
    }

    /// Cancel all open orders in the mock book (e.g. watchdog deadman cancel).
    pub fn cancel_all_open_sync(&self) -> usize {
        let Ok(mut guard) = self.state.lock() else {
            return 0;
        };
        guard.total_cancel_requests += 1;
        let mut count = 0;
        for entry in &mut guard.order_book {
            if entry.status == "OPEN" {
                entry.status = "CANCELLED".to_string();
                count += 1;
            }
        }
        count
    }

    /// Evaluate `/auth` against current `auth_fail_401` fault flag (Drill 11).
    #[must_use]
    pub fn check_auth_sync(&self) -> StatusCode {
        let fail = self.state.lock().map(|g| g.auth_fail_401).unwrap_or(false);
        if fail {
            StatusCode::UNAUTHORIZED
        } else {
            StatusCode::OK
        }
    }
}

fn process_order_request(
    state: &Arc<Mutex<MockBrokerInner>>,
    req: MockBrokerOrderRequest,
) -> (StatusCode, serde_json::Value) {
    let Ok(mut guard) = state.lock() else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            serde_json::json!({ "error": "lock_poisoned" }),
        );
    };
    guard.total_order_requests += 1;

    if let Some(action) = guard.script.pop_next() {
        match action {
            FaultAction::HttpStatus { status, code } => {
                let sc = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
                return (sc, serde_json::json!({ "error": code }));
            }
            FaultAction::RejectMarketOrder if req.order_type.eq_ignore_ascii_case("MARKET") => {
                return (
                    StatusCode::BAD_REQUEST,
                    serde_json::json!({ "error": "ERR_ILLIQUID_MARKET_BLOCKED" }),
                );
            }
            FaultAction::DropTcpAfterAccept => {
                // Accept order on mock exchange book first, then return 504 Gateway Timeout!
                let seq = guard.next_order_seq;
                guard.next_order_seq += 1;
                let id = format!("MOCK-ORD-{seq:06}");
                guard.order_book.push(MockBookEntry {
                    broker_order_id: id,
                    broker_tag: req.broker_tag,
                    symbol: req.symbol,
                    side: req.side,
                    order_type: req.order_type,
                    qty: req.qty,
                    filled_qty: req.qty,
                    status: "FILLED".to_string(),
                    limit_price_1e4: req.limit_price_1e4,
                });
                return (
                    StatusCode::GATEWAY_TIMEOUT,
                    serde_json::json!({ "error": "DROP_TCP_AFTER_ACCEPT_504" }),
                );
            }
            FaultAction::PartialFillThenReject { filled_qty, reason } => {
                let seq = guard.next_order_seq;
                guard.next_order_seq += 1;
                let id = format!("MOCK-ORD-{seq:06}");
                let fill = filled_qty.min(req.qty);
                guard.order_book.push(MockBookEntry {
                    broker_order_id: id.clone(),
                    broker_tag: req.broker_tag,
                    symbol: req.symbol,
                    side: req.side,
                    order_type: req.order_type,
                    qty: req.qty,
                    filled_qty: fill,
                    status: "PARTIAL_REJECTED".to_string(),
                    limit_price_1e4: req.limit_price_1e4,
                });
                return (
                    StatusCode::OK,
                    serde_json::json!({
                        "broker_order_id": id,
                        "filled_qty": fill,
                        "remainder_rejected": reason,
                    }),
                );
            }
            _ => {}
        }
    }

    let seq = guard.next_order_seq;
    guard.next_order_seq += 1;
    let id = format!("MOCK-ORD-{seq:06}");
    guard.order_book.push(MockBookEntry {
        broker_order_id: id.clone(),
        broker_tag: req.broker_tag,
        symbol: req.symbol,
        side: req.side,
        order_type: req.order_type,
        qty: req.qty,
        filled_qty: req.qty,
        status: "FILLED".to_string(),
        limit_price_1e4: req.limit_price_1e4,
    });
    (
        StatusCode::OK,
        serde_json::json!({ "broker_order_id": id, "status": "FILLED" }),
    )
}

async fn handle_place_order(
    State(state): State<Arc<Mutex<MockBrokerInner>>>,
    Json(req): Json<MockBrokerOrderRequest>,
) -> impl IntoResponse {
    let (status, body) = process_order_request(&state, req);
    (status, Json(body))
}

async fn handle_order_book(State(state): State<Arc<Mutex<MockBrokerInner>>>) -> impl IntoResponse {
    let book = state
        .lock()
        .map(|g| g.order_book.clone())
        .unwrap_or_default();
    (StatusCode::OK, Json(book))
}

async fn handle_cancel_all(State(state): State<Arc<Mutex<MockBrokerInner>>>) -> impl IntoResponse {
    let cancelled = state
        .lock()
        .map(|mut g| {
            g.total_cancel_requests += 1;
            let mut n = 0usize;
            for o in &mut g.order_book {
                if o.status == "OPEN" {
                    o.status = "CANCELLED".to_string();
                    n += 1;
                }
            }
            n
        })
        .unwrap_or(0);
    (
        StatusCode::OK,
        Json(serde_json::json!({ "cancelled": cancelled })),
    )
}

async fn handle_auth(State(state): State<Arc<Mutex<MockBrokerInner>>>) -> impl IntoResponse {
    let fail = state.lock().map(|g| g.auth_fail_401).unwrap_or(false);
    if fail {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "INVALID_TOTP" })),
        )
    } else {
        (StatusCode::OK, Json(serde_json::json!({ "status": "OK" })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mock_broker_binds_loopback_executes_faults_and_reconciles_broker_tag() {
        let script = FaultScript::from_actions([
            FaultAction::HttpStatus {
                status: 500,
                code: "ERR_500".to_string(),
            },
            FaultAction::DropTcpAfterAccept,
        ]);
        let broker = LoopbackMockBroker::spawn(BrokerId::Fyers, 0, script)
            .await
            .expect("spawn loopback mock");
        assert!(broker.endpoint.socket_addr().ip().is_loopback());

        let req = MockBrokerOrderRequest {
            broker_tag: "TFL204560100000001".to_string(),
            symbol: "NFO:NIFTY:FUT:20261231:0:FUT".to_string(),
            side: "BUY".to_string(),
            order_type: "LIMIT".to_string(),
            product: "MIS".to_string(),
            qty: 75,
            limit_price_1e4: 243_500_000,
        };

        // Call 1: HTTP 500 (not added to book).
        let (s1, _) = broker.submit_order_sync(req.clone());
        assert_eq!(s1, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(broker.snapshot_order_book().is_empty());

        // Call 2: DropTcpAfterAccept -> returns 504 AFTER accepting in exchange book!
        let (s2, _) = broker.submit_order_sync(req);
        assert_eq!(s2, StatusCode::GATEWAY_TIMEOUT);
        let found = broker
            .find_by_broker_tag("TFL204560100000001")
            .expect("accepted order must be discoverable via 18-char broker_tag");
        assert_eq!(found.filled_qty, 75);
        assert_eq!(broker.snapshot_order_book().len(), 1);
    }
}
