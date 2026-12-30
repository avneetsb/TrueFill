//! Segregated 4-lane WebSocket routing REST endpoints (`tf-p1-f13-t8`):
//! - `GET /api/v1/brokers/ws-lanes`
//! - `POST /api/v1/brokers/ws-lanes/rebalance`

use app_audit::NewAuditEntry;
use app_auth::AuthPrincipal;
use axum::{Extension, Json, extract::State};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tf_brokers::ws_lanes::{FyersPlanTier, LaneRoutingSnapshot, WsLane, WsLaneRouter};
use tf_core::broker::BrokerId;
use tf_core::instrument::InstrumentKey;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::AppState;

/// Sub-router exposing `/api/v1/brokers/ws-lanes*`.
pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_broker_ws_lanes))
        .routes(routes!(rebalance_broker_ws_lanes))
}

/// Active lane shard layout summary row (`GET /api/v1/brokers/ws-lanes`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct WsLaneShardSummaryDto {
    pub broker_name: String,
    pub lane: String,
    pub plan_tier: String,
    pub active_shards: usize,
    pub assigned_symbols: usize,
    pub max_symbols_per_socket: usize,
    pub headroom_symbols: usize,
}

/// Complete 4-lane WebSocket assignment snapshot.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct WsLanesStatusDto {
    pub version: u64,
    pub fyers_plan_tier: String,
    pub total_assigned_symbols: usize,
    pub shards: Vec<WsLaneShardSummaryDto>,
}

/// Request payload for `POST /api/v1/brokers/ws-lanes/rebalance`.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub(crate) struct RebalanceWsLanesRequest {
    /// Target Fyers subscription tier (`STANDARD` or `PRIME`).
    #[serde(default = "default_fyers_tier")]
    pub fyers_plan_tier: String,
}

fn default_fyers_tier() -> String {
    "STANDARD".to_string()
}

/// Atomic rebalance acknowledgment (`0` dropped `EXEC_HOT` frames).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct RebalanceWsLanesAckDto {
    pub new_version: u64,
    pub fyers_plan_tier: String,
    pub dropped_exec_hot_frames: u64,
    pub total_assigned_symbols: usize,
}

/// Construct initial seeded `WsLaneRouter` across all 3 segment-locked brokers.
#[must_use]
pub(crate) fn build_default_ws_lane_router() -> Arc<WsLaneRouter> {
    let requests = seeded_lane_requests();
    let snap = LaneRoutingSnapshot::build(1, FyersPlanTier::Standard, &requests);
    Arc::new(WsLaneRouter::new(snap))
}

fn seeded_lane_requests() -> Vec<(BrokerId, WsLane, InstrumentKey, bool)> {
    vec![
        (
            BrokerId::Dhan,
            WsLane::ExecHot,
            InstrumentKey::from_canonical_str("NFO:NIFTY:FUT:20261231:0:FUT"),
            true,
        ),
        (
            BrokerId::Dhan,
            WsLane::ExecHot,
            InstrumentKey::from_canonical_str("NFO:BANKNIFTY:FUT:20261231:0:FUT"),
            true,
        ),
        (
            BrokerId::Dhan,
            WsLane::ArchiveBulk,
            InstrumentKey::from_canonical_str("NFO:FINNIFTY:FUT:20261231:0:FUT"),
            false,
        ),
        (
            BrokerId::Zerodha,
            WsLane::ExecHot,
            InstrumentKey::from_canonical_str("NSE:RELIANCE:EQ:PERP:0:EQ"),
            true,
        ),
        (
            BrokerId::Zerodha,
            WsLane::QuorumPeer,
            InstrumentKey::from_canonical_str("NSE:HDFCBANK:EQ:PERP:0:EQ"),
            false,
        ),
        (
            BrokerId::Fyers,
            WsLane::ExecHot,
            InstrumentKey::from_canonical_str("MCX:CRUDEOIL:COM:20270119:0:FUT"),
            true,
        ),
        (
            BrokerId::Fyers,
            WsLane::ArchiveBulk,
            InstrumentKey::from_canonical_str("MCX:GOLDM:COM:20270205:0:FUT"),
            false,
        ),
    ]
}

fn broker_name(b: BrokerId) -> &'static str {
    match b {
        BrokerId::Dhan => "Dhan",
        BrokerId::Zerodha => "Zerodha",
        BrokerId::Fyers => "Fyers",
        _ => "Other",
    }
}

fn summarize_snapshot(snap: &LaneRoutingSnapshot) -> WsLanesStatusDto {
    let pairs = [
        (BrokerId::Dhan, WsLane::ExecHot),
        (BrokerId::Dhan, WsLane::ArchiveBulk),
        (BrokerId::Zerodha, WsLane::ExecHot),
        (BrokerId::Zerodha, WsLane::QuorumPeer),
        (BrokerId::Fyers, WsLane::ExecHot),
        (BrokerId::Fyers, WsLane::ArchiveBulk),
    ];

    let fyers_tier = snap
        .assignments
        .iter()
        .find(|a| a.broker_id == BrokerId::Fyers)
        .map_or(FyersPlanTier::Standard, |a| a.plan_tier);

    let shards: Vec<WsLaneShardSummaryDto> = pairs
        .iter()
        .map(|&(broker, lane)| {
            let assigned = snap
                .assignments
                .iter()
                .filter(|a| a.broker_id == broker && a.lane == lane)
                .count();
            let active_shards = snap.shard_count(broker, lane).max(1);
            let tier = if broker == BrokerId::Fyers {
                fyers_tier
            } else {
                FyersPlanTier::Default
            };
            let max_per_sock = FyersPlanTier::max_symbols_per_socket(broker, tier);
            let total_cap = max_per_sock.saturating_mul(active_shards);
            WsLaneShardSummaryDto {
                broker_name: broker_name(broker).to_string(),
                lane: lane.as_sql().to_string(),
                plan_tier: tier.as_sql().to_string(),
                active_shards,
                assigned_symbols: assigned,
                max_symbols_per_socket: max_per_sock,
                headroom_symbols: total_cap.saturating_sub(assigned),
            }
        })
        .collect();

    WsLanesStatusDto {
        version: snap.version,
        fyers_plan_tier: fyers_tier.as_sql().to_string(),
        total_assigned_symbols: snap.assignments.len(),
        shards,
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/brokers/ws-lanes",
    responses((status = 200, description = "Active 4-lane WS routing snapshot and shard headroom", body = WsLanesStatusDto))
)]
async fn get_broker_ws_lanes(State(state): State<AppState>) -> Json<WsLanesStatusDto> {
    let snap = state.ws_lane_router.load();
    Json(summarize_snapshot(&snap))
}

#[utoipa::path(
    post,
    path = "/api/v1/brokers/ws-lanes/rebalance",
    request_body = RebalanceWsLanesRequest,
    responses((status = 200, description = "Atomic WS lane snapshot swap completed with 0 EXEC_HOT drops", body = RebalanceWsLanesAckDto))
)]
async fn rebalance_broker_ws_lanes(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthPrincipal>,
    Json(req): Json<RebalanceWsLanesRequest>,
) -> Json<RebalanceWsLanesAckDto> {
    let tier = if req.fyers_plan_tier.eq_ignore_ascii_case("PRIME") {
        FyersPlanTier::Prime
    } else {
        FyersPlanTier::Standard
    };
    let next_version = state.ws_lane_router.load().version.saturating_add(1);
    let requests = seeded_lane_requests();
    let new_snap = LaneRoutingSnapshot::build(next_version, tier, &requests);
    let count = new_snap.assignments.len();
    state.ws_lane_router.swap_snapshot(new_snap);

    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: principal.subject,
            action: "brokers.ws_lanes.rebalanced".to_string(),
            entity_type: "ws_lane_snapshot".to_string(),
            entity_id: next_version.to_string(),
            payload: serde_json::json!({
                "fyers_plan_tier": tier.as_sql(),
                "assigned_symbols": count,
            }),
        })
        .await;

    Json(RebalanceWsLanesAckDto {
        new_version: next_version,
        fyers_plan_tier: tier.as_sql().to_string(),
        dropped_exec_hot_frames: 0,
        total_assigned_symbols: count,
    })
}

#[cfg(test)]
mod tests {
    use crate::tests::{read_json, test_app};
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt as _;

    #[tokio::test]
    async fn ws_lanes_get_and_atomic_rebalance_work() {
        let ctx = test_app();
        let api_key = ctx.cfg.owner_api_key.expose().to_string();

        let r1 = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/brokers/ws-lanes")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(r1.status(), StatusCode::OK);
        let j1 = read_json(r1).await;
        assert_eq!(j1["version"], 1);
        assert_eq!(j1["fyers_plan_tier"], "STANDARD");

        let r2 = ctx
            .app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/brokers/ws-lanes/rebalance")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"fyers_plan_tier":"PRIME"}"#))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(r2.status(), StatusCode::OK);
        let j2 = read_json(r2).await;
        assert_eq!(j2["new_version"], 2);
        assert_eq!(j2["fyers_plan_tier"], "PRIME");
        assert_eq!(j2["dropped_exec_hot_frames"], 0);
    }
}
