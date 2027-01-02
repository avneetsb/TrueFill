//! Managed Position tranches & adjustment P&L attribution OpenAPI 3.1 routes (`tf-p3-f5-t5`):
//! - `GET /api/v1/positions/{position_id}/tranches`
//! - `GET /api/v1/positions/{position_id}/attribution`

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use app_http::ErrorBody;
use axum::{
    Json,
    extract::{FromRef, Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use tf_position::spec::PositionMgmtSpec;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// Seeded reference managed position UUID for smoke/contract verification.
pub const SEEDED_POSITION_ID: Uuid = Uuid::from_bytes([0xC7; 16]);

/// Single filled tranche DTO inside [`ManagedPositionTranchesDto`].
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PositionTrancheDto {
    /// Tranche sequence number (`1..=5`).
    pub tranche_no: u8,
    /// Entry fill price (`1e-4` INR).
    pub entry_price_1e4: i64,
    /// Integer lots held.
    pub lots: u32,
    /// Units per lot.
    pub lot_size: u32,
    /// Whether this tranche was an opted-in grid add.
    pub is_grid_add: bool,
}

/// Response payload for `GET /api/v1/positions/{position_id}/tranches`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ManagedPositionTranchesDto {
    /// Managed position UUID.
    pub position_id: Uuid,
    /// Owning strategy UUID.
    pub strategy_id: Uuid,
    /// Canonical Position Manager `PositionMgmtSpec` BLAKE3 hex digest.
    pub spec_hash_hex: String,
    /// Lifecycle state (`OPEN`, `SCALING_OUT`, `CONVERTED_FREE`, `CLOSED`).
    pub state: String,
    /// Initial `1.0R` loss budget in exact integer paise (`> 0`).
    pub initial_1r_paise: i64,
    /// Combined stop-loss price (`1e-4` INR).
    pub combined_stop_1e4: i64,
    /// Current worst-case locked risk in exact paise (`<= initial_1r_paise`).
    pub locked_risk_paise: i64,
    /// Cumulative realized partial P&L in exact paise.
    pub realized_partial_pnl_paise: i64,
    /// Exchange stop-lock confirmation status.
    pub stop_lock_confirmed: bool,
    /// Active tranches.
    pub tranches: Vec<PositionTrancheDto>,
    /// Options roll count (`0..=3`).
    pub roll_count: u8,
}

/// Per-action attribution bucket for decision ledger/position manager performance diagnostics.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdjustmentAttributionBucketDto {
    /// Position manager action tag (`ADD_TRANCHE`, `SCALE_OUT`, `MOVE_STOP`, `ROLL_EXPIRY`, `CONVERT_FREE_SPREAD`, `DELTA_HEDGE`).
    pub action_type: String,
    /// Count of executed events of this type.
    pub event_count: u32,
    /// Cumulative delta P&L contribution in exact integer paise.
    pub delta_pnl_paise: i64,
    /// Cumulative RMS estimated/realized execution costs in exact integer paise.
    pub est_cost_paise: i64,
}

/// Response payload for `GET /api/v1/positions/{position_id}/attribution`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PositionAdjustmentAttributionDto {
    /// Managed position UUID.
    pub position_id: Uuid,
    /// Cumulative net P&L impact across all position manager adjustments in exact paise.
    pub total_adjustment_delta_pnl_paise: i64,
    /// Cumulative hedge-drag (`DELTA_HEDGE`) cost in exact paise.
    pub total_hedge_drag_paise: i64,
    /// Per-action attribution breakdown.
    pub buckets: Vec<AdjustmentAttributionBucketDto>,
}

/// Shared gateway state backing managed position tranches and attribution routes.
#[derive(Clone)]
pub struct PositionsGatewayState {
    tranches: Arc<RwLock<BTreeMap<Uuid, ManagedPositionTranchesDto>>>,
    attributions: Arc<RwLock<BTreeMap<Uuid, PositionAdjustmentAttributionDto>>>,
}

impl Default for PositionsGatewayState {
    fn default() -> Self {
        Self::new()
    }
}

impl PositionsGatewayState {
    /// Construct gateway state pre-populated with a House-Money reference position.
    #[must_use]
    pub fn new() -> Self {
        let mut tranches = BTreeMap::new();
        let mut attributions = BTreeMap::new();
        let spec_hash_hex = PositionMgmtSpec::default()
            .canonical_spec_hash()
            .map(|h| blake3::Hash::from_bytes(h).to_hex().to_string())
            .unwrap_or_else(|_| "0".repeat(64));

        tranches.insert(
            SEEDED_POSITION_ID,
            ManagedPositionTranchesDto {
                position_id: SEEDED_POSITION_ID,
                strategy_id: Uuid::from_bytes([0xC0; 16]),
                spec_hash_hex,
                state: "SCALING_OUT".to_string(),
                initial_1r_paise: 1_000_000,
                combined_stop_1e4: 10_200_000,
                locked_risk_paise: 455_000,
                realized_partial_pnl_paise: 520_000,
                stop_lock_confirmed: true,
                tranches: vec![
                    PositionTrancheDto {
                        tranche_no: 1,
                        entry_price_1e4: 10_000_000,
                        lots: 2,
                        lot_size: 25,
                        is_grid_add: false,
                    },
                    PositionTrancheDto {
                        tranche_no: 2,
                        entry_price_1e4: 11_500_000,
                        lots: 1,
                        lot_size: 25,
                        is_grid_add: false,
                    },
                ],
                roll_count: 0,
            },
        );

        attributions.insert(
            SEEDED_POSITION_ID,
            PositionAdjustmentAttributionDto {
                position_id: SEEDED_POSITION_ID,
                total_adjustment_delta_pnl_paise: 615_000,
                total_hedge_drag_paise: 12_500,
                buckets: vec![
                    AdjustmentAttributionBucketDto {
                        action_type: "ADD_TRANCHE".to_string(),
                        event_count: 1,
                        delta_pnl_paise: 110_000,
                        est_cost_paise: 5_000,
                    },
                    AdjustmentAttributionBucketDto {
                        action_type: "SCALE_OUT".to_string(),
                        event_count: 1,
                        delta_pnl_paise: 520_000,
                        est_cost_paise: 4_500,
                    },
                    AdjustmentAttributionBucketDto {
                        action_type: "DELTA_HEDGE".to_string(),
                        event_count: 1,
                        delta_pnl_paise: -15_000,
                        est_cost_paise: 12_500,
                    },
                ],
            },
        );

        Self {
            tranches: Arc::new(RwLock::new(tranches)),
            attributions: Arc::new(RwLock::new(attributions)),
        }
    }

    /// Read attribution summary for a managed position if present.
    #[must_use]
    pub fn get_attribution(&self, position_id: Uuid) -> Option<PositionAdjustmentAttributionDto> {
        self.attributions
            .read()
            .ok()
            .and_then(|g| g.get(&position_id).cloned())
    }
}

/// OpenAPI 3.1 router exposing `/api/v1/positions/{position_id}/{tranches,attribution}`.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    PositionsGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_position_tranches))
        .routes(routes!(get_position_attribution))
}

#[utoipa::path(
    get,
    path = "/api/v1/positions/{position_id}/tranches",
    tag = "positions",
    params(
        ("position_id" = Uuid, Path, description = "Managed position UUID")
    ),
    responses(
        (status = 200, description = "Managed position tranches & House-Money risk lock", body = ManagedPositionTranchesDto),
        (status = 404, description = "Managed position not found", body = ErrorBody)
    )
)]
async fn get_position_tranches(
    State(state): State<PositionsGatewayState>,
    Path(position_id): Path<Uuid>,
) -> impl IntoResponse {
    let found = state
        .tranches
        .read()
        .ok()
        .and_then(|g| g.get(&position_id).cloned());
    match found {
        Some(dto) => (StatusCode::OK, Json(dto)).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(ErrorBody::new(
                StatusCode::NOT_FOUND,
                "managed position not found",
                "position_not_found",
                None,
            )),
        )
            .into_response(),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/positions/{position_id}/attribution",
    tag = "positions",
    params(
        ("position_id" = Uuid, Path, description = "Managed position UUID")
    ),
    responses(
        (status = 200, description = "Position manager adjustment & hedge-drag P&L attribution", body = PositionAdjustmentAttributionDto),
        (status = 404, description = "Position attribution not found", body = ErrorBody)
    )
)]
async fn get_position_attribution(
    State(state): State<PositionsGatewayState>,
    Path(position_id): Path<Uuid>,
) -> impl IntoResponse {
    let found = state
        .attributions
        .read()
        .ok()
        .and_then(|g| g.get(&position_id).cloned());
    match found {
        Some(dto) => (StatusCode::OK, Json(dto)).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(ErrorBody::new(
                StatusCode::NOT_FOUND,
                "position attribution not found",
                "attribution_not_found",
                None,
            )),
        )
            .into_response(),
    }
}
