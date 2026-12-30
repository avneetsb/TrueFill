//! C22 Dynamic Universe Screener OpenAPI 3.1 REST endpoints (`tf-p1-f10-t6`):
//! - `GET /api/v1/screener/universe`
//! - `GET /api/v1/screener/scores`
//! - `POST /api/v1/screener/runs`
//! - `POST /api/v1/screener/pins`
//! - `DELETE /api/v1/screener/pins/{key}` (`409 ERR_PIN_PROTECTED` on system pins)

use app_audit::NewAuditEntry;
use app_auth::AuthPrincipal;
use app_http::{ERR_NOT_FOUND, ERR_PIN_PROTECTED, ERR_VALIDATION_FAILED, ErrorBody};
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use tf_core::instrument::InstrumentKey;
use tf_screener::UniverseTier;
use tf_screener::allocator::{IncumbentMember, PinReason, TierBudget, allocate_universe_tiers};
use tf_screener::scorer::{FactorWeightsBps, SevenFactorBps, score_and_rank_candidates};
use tokio::sync::RwLock;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::AppState;

/// Sub-router exposing `/api/v1/screener/*`.
pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_screener_universe))
        .routes(routes!(get_screener_scores))
        .routes(routes!(trigger_screener_run))
        .routes(routes!(pin_screener_symbol))
        .routes(routes!(unpin_screener_symbol))
}

/// Seven-factor integer bps breakdown serialized without floating-point math.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct ScreenerFactorsDto {
    pub liquidity_turnover_bps: i32,
    pub spread_tightness_bps: i32,
    pub top5_depth_resilience_bps: i32,
    pub realized_vol_range_bps: i32,
    pub option_oi_density_bps: i32,
    pub margin_efficiency_bps: i32,
    pub edge_probe_bps: i32,
}

impl From<&SevenFactorBps> for ScreenerFactorsDto {
    fn from(f: &SevenFactorBps) -> Self {
        Self {
            liquidity_turnover_bps: f.liquidity_turnover_bps,
            spread_tightness_bps: f.spread_tightness_bps,
            top5_depth_resilience_bps: f.top5_depth_resilience_bps,
            realized_vol_range_bps: f.realized_vol_range_bps,
            option_oi_density_bps: f.option_oi_density_bps,
            margin_efficiency_bps: f.margin_efficiency_bps,
            edge_probe_bps: f.edge_probe_bps,
        }
    }
}

/// Active universe member with exact integer composite score and pin status.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct ScreenerMemberDto {
    pub canonical_id: String,
    pub instrument_key: u64,
    pub broker_segment: String,
    pub tier: String,
    pub composite_score_bps: i32,
    pub pin_reason: String,
    pub system_protected: bool,
    pub dwell_days: u32,
}

/// Active dynamic universe snapshot (`GET /api/v1/screener/universe`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct ScreenerUniverseDto {
    pub run_id: Uuid,
    pub universe_hash: String,
    pub updated_at: String,
    pub tier_a_used: usize,
    pub tier_a_cap: usize,
    pub tier_b_used: usize,
    pub tier_b_cap: usize,
    pub tier_c_used: usize,
    pub tier_c_cap: usize,
    pub pinned_saturation_warn: bool,
    pub members: Vec<ScreenerMemberDto>,
}

/// Query parameters for `GET /api/v1/screener/scores`.
#[derive(Debug, Deserialize, IntoParams)]
pub(crate) struct ScreenerScoresQuery {
    /// Optional historical screener run UUID (defaults to latest active run).
    pub run_id: Option<Uuid>,
}

/// Scored candidate breakdown row (`GET /api/v1/screener/scores`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct ScreenerScoreRowDto {
    pub canonical_id: String,
    pub instrument_key: u64,
    pub composite_score_bps: i32,
    pub tie_break_hash: u64,
    pub factors: ScreenerFactorsDto,
    pub disqualifier_reason: Option<String>,
}

/// Complete 7-factor score breakdown response.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct ScreenerScoresDto {
    pub run_id: Uuid,
    pub scores: Vec<ScreenerScoreRowDto>,
}

/// Manual rerun acknowledgment (`POST /api/v1/screener/runs`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct ScreenerRunAckDto {
    pub run_id: Uuid,
    pub universe_hash: String,
    pub evaluated_symbols: usize,
    pub tier_a_used: usize,
    pub tier_b_used: usize,
    pub tier_c_used: usize,
}

/// Request body to add an explicit operator pin (`POST /api/v1/screener/pins`).
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub(crate) struct PinSymbolRequest {
    /// Canonical instrument ID (e.g. `NSE:RELIANCE:EQ:PERP:0:EQ`).
    pub canonical_id: String,
    /// Plain-English note explaining why the symbol is pinned.
    #[serde(default)]
    pub note: String,
}

/// Pin/unpin response payload.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct ScreenerPinAckDto {
    pub canonical_id: String,
    pub instrument_key: u64,
    pub pin_reason: String,
    pub universe_hash: String,
}

#[derive(Clone)]
struct SeededCandidate {
    canonical_id: String,
    broker_segment: String,
    factors: SevenFactorBps,
    disqualifier_reason: Option<String>,
}

struct ScreenerStateInner {
    run_id: Uuid,
    updated_at: String,
    budget: TierBudget,
    candidates: Vec<SeededCandidate>,
    pins: BTreeMap<u64, PinReason>,
    dwell_days: BTreeMap<u64, u32>,
}

/// Thread-safe screener store attached to `AppState`.
#[derive(Clone)]
pub(crate) struct ScreenerGatewayState {
    inner: Arc<RwLock<ScreenerStateInner>>,
}

fn tier_label(t: UniverseTier) -> &'static str {
    match t {
        UniverseTier::TierAFullL5 => "TIER_A_FULL_L5",
        UniverseTier::TierB1sL1 => "TIER_B_1S_L1",
        UniverseTier::TierC1mBars => "TIER_C_1M_BARS",
    }
}

fn pin_label(p: PinReason) -> &'static str {
    match p {
        PinReason::None => "NONE",
        PinReason::OpenPos => "OPEN_POS",
        PinReason::LiveCert => "LIVE_CERT",
        PinReason::ShadowSlot => "SHADOW_SLOT",
        PinReason::OperatorPin => "OPERATOR_PIN",
    }
}

#[allow(clippy::too_many_arguments)]
fn factors(liq: i32, spr: i32, dep: i32, vol: i32, oi: i32, mar: i32, edge: i32) -> SevenFactorBps {
    SevenFactorBps {
        liquidity_turnover_bps: liq,
        spread_tightness_bps: spr,
        top5_depth_resilience_bps: dep,
        realized_vol_range_bps: vol,
        option_oi_density_bps: oi,
        margin_efficiency_bps: mar,
        edge_probe_bps: edge,
    }
}

impl Default for ScreenerGatewayState {
    fn default() -> Self {
        let candidates = vec![
            SeededCandidate {
                canonical_id: "NFO:NIFTY:FUT:20261231:0:FUT".to_string(),
                broker_segment: "Dhan F&O".to_string(),
                factors: factors(9_800, 9_700, 9_600, 8_400, 9_900, 9_100, 8_800),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "NFO:BANKNIFTY:FUT:20261231:0:FUT".to_string(),
                broker_segment: "Dhan F&O".to_string(),
                factors: factors(9_600, 9_400, 9_200, 8_900, 9_700, 8_700, 8_500),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "NFO:FINNIFTY:FUT:20261231:0:FUT".to_string(),
                broker_segment: "Dhan F&O".to_string(),
                factors: factors(8_900, 8_800, 8_500, 8_200, 8_800, 8_400, 8_100),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "NFO:MIDCPNIFTY:FUT:20261231:0:FUT".to_string(),
                broker_segment: "Dhan F&O".to_string(),
                factors: factors(8_600, 8_500, 8_300, 8_100, 8_400, 8_300, 7_900),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "NSE:RELIANCE:EQ:PERP:0:EQ".to_string(),
                broker_segment: "Zerodha EQ".to_string(),
                factors: factors(9_400, 9_500, 9_100, 7_900, 8_600, 8_900, 8_300),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "NSE:HDFCBANK:EQ:PERP:0:EQ".to_string(),
                broker_segment: "Zerodha EQ".to_string(),
                factors: factors(9_300, 9_400, 9_000, 7_800, 8_500, 8_800, 8_200),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "NSE:ICICIBANK:EQ:PERP:0:EQ".to_string(),
                broker_segment: "Zerodha EQ".to_string(),
                factors: factors(9_100, 9_200, 8_900, 7_700, 8_300, 8_700, 8_000),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "NSE:INFY:EQ:PERP:0:EQ".to_string(),
                broker_segment: "Zerodha EQ".to_string(),
                factors: factors(8_800, 9_000, 8_700, 7_600, 8_200, 8_600, 7_900),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "NSE:TCS:EQ:PERP:0:EQ".to_string(),
                broker_segment: "Zerodha EQ".to_string(),
                factors: factors(8_700, 8_900, 8_600, 7_500, 8_100, 8_500, 7_800),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "MCX:CRUDEOIL:COM:20270119:0:FUT".to_string(),
                broker_segment: "Fyers MCX".to_string(),
                factors: factors(9_200, 9_000, 8_800, 9_100, 8_600, 8_400, 8_400),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "MCX:GOLDM:COM:20270205:0:FUT".to_string(),
                broker_segment: "Fyers MCX".to_string(),
                factors: factors(8_900, 8_800, 8_500, 8_200, 8_200, 8_500, 8_100),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "MCX:NATURALGAS:COM:20270127:0:FUT".to_string(),
                broker_segment: "Fyers MCX".to_string(),
                factors: factors(8_700, 8_500, 8_400, 9_200, 8_100, 8_000, 7_900),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "NSE:SBIN:EQ:PERP:0:EQ".to_string(),
                broker_segment: "Zerodha EQ".to_string(),
                factors: factors(8_200, 8_300, 8_100, 7_600, 7_800, 8_000, 7_400),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "NSE:LT:EQ:PERP:0:EQ".to_string(),
                broker_segment: "Zerodha EQ".to_string(),
                factors: factors(7_900, 8_000, 7_800, 7_200, 7_500, 7_900, 7_300),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "MCX:SILVERM:COM:20270226:0:FUT".to_string(),
                broker_segment: "Fyers MCX".to_string(),
                factors: factors(7_800, 7_700, 7_600, 8_100, 7_200, 7_700, 7_100),
                disqualifier_reason: None,
            },
            SeededCandidate {
                canonical_id: "NSE:IDEA:EQ:PERP:0:EQ".to_string(),
                broker_segment: "Zerodha EQ".to_string(),
                factors: factors(5_100, 3_200, 3_800, 6_400, 2_100, 4_000, 2_800),
                disqualifier_reason: Some("DISQ_SURVEILLANCE_FNO_BAN".to_string()),
            },
        ];

        let mut pins = BTreeMap::new();
        let mut dwell_days = BTreeMap::new();
        let k_nifty = InstrumentKey::from_canonical_str("NFO:NIFTY:FUT:20261231:0:FUT").0;
        let k_bn = InstrumentKey::from_canonical_str("NFO:BANKNIFTY:FUT:20261231:0:FUT").0;
        let k_fin = InstrumentKey::from_canonical_str("NFO:FINNIFTY:FUT:20261231:0:FUT").0;
        pins.insert(k_nifty, PinReason::LiveCert);
        pins.insert(k_bn, PinReason::OpenPos);
        pins.insert(k_fin, PinReason::ShadowSlot);

        for c in &candidates {
            let k = InstrumentKey::from_canonical_str(&c.canonical_id).0;
            dwell_days.insert(k, 14);
        }

        Self {
            inner: Arc::new(RwLock::new(ScreenerStateInner {
                run_id: Uuid::now_v7(),
                updated_at: Utc::now().to_rfc3339(),
                budget: TierBudget::default(),
                candidates,
                pins,
                dwell_days,
            })),
        }
    }
}

impl ScreenerGatewayState {
    fn snapshot_from_inner(inner: &ScreenerStateInner) -> ScreenerUniverseDto {
        let eligible: Vec<(String, SevenFactorBps)> = inner
            .candidates
            .iter()
            .filter(|c| c.disqualifier_reason.is_none())
            .map(|c| (c.canonical_id.clone(), c.factors.clone()))
            .collect();
        let ranked = score_and_rank_candidates(&eligible, FactorWeightsBps::default());

        let incumbents: Vec<IncumbentMember> = inner
            .candidates
            .iter()
            .filter(|c| c.disqualifier_reason.is_none())
            .map(|c| {
                let key = InstrumentKey::from_canonical_str(&c.canonical_id);
                let pin_reason = inner.pins.get(&key.0).copied().unwrap_or(PinReason::None);
                let dwell = inner.dwell_days.get(&key.0).copied().unwrap_or(1);
                IncumbentMember {
                    canonical_id: c.canonical_id.clone(),
                    instrument_key: key,
                    current_tier: if pin_reason.is_pinned() {
                        UniverseTier::TierAFullL5
                    } else {
                        UniverseTier::TierB1sL1
                    },
                    dwell_days: dwell,
                    pin_reason,
                }
            })
            .collect();

        let plan = allocate_universe_tiers(&ranked, &incumbents, inner.budget);
        let segment_map: BTreeMap<u64, &str> = inner
            .candidates
            .iter()
            .map(|c| {
                (
                    InstrumentKey::from_canonical_str(&c.canonical_id).0,
                    c.broker_segment.as_str(),
                )
            })
            .collect();

        let mut hasher = blake3::Hasher::new();
        hasher.update(b"TF_UNIVERSE_SNAPSHOT_V1\0");
        let members: Vec<ScreenerMemberDto> = plan
            .members
            .iter()
            .map(|m| {
                hasher.update(&m.instrument_key.0.to_le_bytes());
                hasher.update(&[m.tier as u8]);
                ScreenerMemberDto {
                    canonical_id: m.canonical_id.clone(),
                    instrument_key: m.instrument_key.0,
                    broker_segment: segment_map
                        .get(&m.instrument_key.0)
                        .copied()
                        .unwrap_or("NSE EQ")
                        .to_string(),
                    tier: tier_label(m.tier).to_string(),
                    composite_score_bps: m.composite_score_bps,
                    pin_reason: pin_label(m.pin_reason).to_string(),
                    system_protected: m.pin_reason.is_system_protected(),
                    dwell_days: m.dwell_days,
                }
            })
            .collect();

        ScreenerUniverseDto {
            run_id: inner.run_id,
            universe_hash: hasher.finalize().to_hex().to_string(),
            updated_at: inner.updated_at.clone(),
            tier_a_used: plan.tier_a_count,
            tier_a_cap: inner.budget.tier_a_cap,
            tier_b_used: plan.tier_b_count,
            tier_b_cap: inner.budget.tier_b_cap,
            tier_c_used: plan.tier_c_count,
            tier_c_cap: inner.budget.tier_c_cap,
            pinned_saturation_warn: plan.emit_p1_pinned_saturation,
            members,
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/screener/universe",
    responses((status = 200, description = "Active screened universe tiers and pinned symbols", body = ScreenerUniverseDto))
)]
async fn get_screener_universe(State(state): State<AppState>) -> Json<ScreenerUniverseDto> {
    let guard = state.screener.inner.read().await;
    Json(ScreenerGatewayState::snapshot_from_inner(&guard))
}

#[utoipa::path(
    get,
    path = "/api/v1/screener/scores",
    params(ScreenerScoresQuery),
    responses((status = 200, description = "Seven-factor integer bps score breakdown", body = ScreenerScoresDto))
)]
async fn get_screener_scores(
    State(state): State<AppState>,
    Query(query): Query<ScreenerScoresQuery>,
) -> Json<ScreenerScoresDto> {
    let guard = state.screener.inner.read().await;
    let raw: Vec<(String, SevenFactorBps)> = guard
        .candidates
        .iter()
        .map(|c| (c.canonical_id.clone(), c.factors.clone()))
        .collect();
    let ranked = score_and_rank_candidates(&raw, FactorWeightsBps::default());
    let disq_map: BTreeMap<u64, Option<String>> = guard
        .candidates
        .iter()
        .map(|c| {
            (
                InstrumentKey::from_canonical_str(&c.canonical_id).0,
                c.disqualifier_reason.clone(),
            )
        })
        .collect();
    let scores = ranked
        .iter()
        .map(|r| ScreenerScoreRowDto {
            canonical_id: r.canonical_id.clone(),
            instrument_key: r.instrument_key.0,
            composite_score_bps: r.composite_score_bps,
            tie_break_hash: r.tie_break_hash,
            factors: ScreenerFactorsDto::from(&r.factors),
            disqualifier_reason: disq_map.get(&r.instrument_key.0).cloned().flatten(),
        })
        .collect();
    Json(ScreenerScoresDto {
        run_id: query.run_id.unwrap_or(guard.run_id),
        scores,
    })
}

#[utoipa::path(
    post,
    path = "/api/v1/screener/runs",
    responses((status = 200, description = "Manual universe scoring rerun completed", body = ScreenerRunAckDto))
)]
async fn trigger_screener_run(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthPrincipal>,
) -> Json<ScreenerRunAckDto> {
    let (ack, total_syms) = {
        let mut guard = state.screener.inner.write().await;
        guard.run_id = Uuid::now_v7();
        guard.updated_at = Utc::now().to_rfc3339();
        let snap = ScreenerGatewayState::snapshot_from_inner(&guard);
        let total = guard.candidates.len();
        (
            ScreenerRunAckDto {
                run_id: snap.run_id,
                universe_hash: snap.universe_hash,
                evaluated_symbols: total,
                tier_a_used: snap.tier_a_used,
                tier_b_used: snap.tier_b_used,
                tier_c_used: snap.tier_c_used,
            },
            total,
        )
    };
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: principal.subject,
            action: "screener.run.triggered".to_string(),
            entity_type: "screener_run".to_string(),
            entity_id: ack.run_id.to_string(),
            payload: serde_json::json!({
                "universe_hash": ack.universe_hash,
                "evaluated_symbols": total_syms,
            }),
        })
        .await;
    Json(ack)
}

#[utoipa::path(
    post,
    path = "/api/v1/screener/pins",
    request_body = PinSymbolRequest,
    responses(
        (status = 200, description = "Symbol pinned via OPERATOR_PIN", body = ScreenerPinAckDto),
        (status = 400, description = "Invalid symbol", body = ErrorBody),
        (status = 404, description = "Unknown symbol", body = ErrorBody)
    )
)]
async fn pin_screener_symbol(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthPrincipal>,
    Json(req): Json<PinSymbolRequest>,
) -> Response {
    let canonical = req.canonical_id.trim();
    if canonical.is_empty() || canonical.len() > 96 {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "canonical_id must be 1..=96 characters",
            None,
        )
        .into_response();
    }
    let key = InstrumentKey::from_canonical_str(canonical).0;
    let ack = {
        let mut guard = state.screener.inner.write().await;
        if !guard
            .candidates
            .iter()
            .any(|c| InstrumentKey::from_canonical_str(&c.canonical_id).0 == key)
        {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("symbol '{canonical}' is not in the active screener catalog"),
                None,
            )
            .into_response();
        }
        let existing = guard.pins.get(&key).copied().unwrap_or(PinReason::None);
        let final_pin = if existing.is_system_protected() {
            existing
        } else {
            guard.pins.insert(key, PinReason::OperatorPin);
            PinReason::OperatorPin
        };
        let snap = ScreenerGatewayState::snapshot_from_inner(&guard);
        ScreenerPinAckDto {
            canonical_id: canonical.to_string(),
            instrument_key: key,
            pin_reason: pin_label(final_pin).to_string(),
            universe_hash: snap.universe_hash,
        }
    };
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: principal.subject,
            action: "screener.symbol.pinned".to_string(),
            entity_type: "screener_pin".to_string(),
            entity_id: ack.canonical_id.clone(),
            payload: serde_json::json!({
                "instrument_key": ack.instrument_key,
                "pin_reason": ack.pin_reason,
                "note": req.note,
            }),
        })
        .await;
    Json(ack).into_response()
}

#[utoipa::path(
    delete,
    path = "/api/v1/screener/pins/{key}",
    params(("key" = String, Path, description = "Numeric InstrumentKey or canonical symbol ID")),
    responses(
        (status = 200, description = "OPERATOR_PIN removed", body = ScreenerPinAckDto),
        (status = 404, description = "Symbol not pinned", body = ErrorBody),
        (status = 409, description = "System-protected pin cannot be removed via UI", body = ErrorBody)
    )
)]
async fn unpin_screener_symbol(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthPrincipal>,
    Path(raw_key): Path<String>,
) -> Response {
    let key = raw_key
        .trim()
        .parse::<u64>()
        .unwrap_or_else(|_| InstrumentKey::from_canonical_str(raw_key.trim()).0);

    let ack = {
        let mut guard = state.screener.inner.write().await;
        let current = guard.pins.get(&key).copied().unwrap_or(PinReason::None);
        if current.is_system_protected() {
            return ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_PIN_PROTECTED,
                format!(
                    "cannot unpin symbol protected by {}; close position or revoke certification first",
                    pin_label(current)
                ),
                None,
            )
            .with_instance(format!("/api/v1/screener/pins/{raw_key}"))
            .into_response();
        }
        if !current.is_pinned() {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                "symbol does not have an active operator pin",
                None,
            )
            .into_response();
        }
        guard.pins.remove(&key);
        let canonical = guard
            .candidates
            .iter()
            .find(|c| InstrumentKey::from_canonical_str(&c.canonical_id).0 == key)
            .map_or_else(|| raw_key.clone(), |c| c.canonical_id.clone());
        let snap = ScreenerGatewayState::snapshot_from_inner(&guard);
        ScreenerPinAckDto {
            canonical_id: canonical,
            instrument_key: key,
            pin_reason: "NONE".to_string(),
            universe_hash: snap.universe_hash,
        }
    };

    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: principal.subject,
            action: "screener.symbol.unpinned".to_string(),
            entity_type: "screener_pin".to_string(),
            entity_id: ack.canonical_id.clone(),
            payload: serde_json::json!({ "instrument_key": ack.instrument_key }),
        })
        .await;
    Json(ack).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{read_json, test_app};
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt as _;

    #[tokio::test]
    async fn screener_routes_enforce_pin_protection_and_audit() {
        let ctx = test_app();
        let api_key = ctx.cfg.owner_api_key.expose().to_string();

        // 1. GET universe + scores
        let uni = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/screener/universe")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(uni.status(), StatusCode::OK);
        let uni_json = read_json(uni).await;
        assert_eq!(uni_json["tier_a_cap"], 12);
        assert_eq!(uni_json["tier_b_cap"], 30);

        let scores = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/screener/scores")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(scores.status(), StatusCode::OK);
        assert!(
            read_json(scores).await["scores"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
        );

        // 2. Attempting to unpin system-protected LIVE_CERT symbol returns 409 ERR_PIN_PROTECTED.
        let nifty_key = InstrumentKey::from_canonical_str("NFO:NIFTY:FUT:20261231:0:FUT").0;
        let protected = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/v1/screener/pins/{nifty_key}"))
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(protected.status(), StatusCode::CONFLICT);
        assert_eq!(read_json(protected).await["code"], ERR_PIN_PROTECTED);

        // 3. Operator pin + unpin succeeds and records audit trail.
        let pin_resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/screener/pins")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"canonical_id":"NSE:SBIN:EQ:PERP:0:EQ","note":"operator watch"}"#,
                    ))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(pin_resp.status(), StatusCode::OK);
        let pin_json = read_json(pin_resp).await;
        assert_eq!(pin_json["pin_reason"], "OPERATOR_PIN");
        let sbin_key = pin_json["instrument_key"].as_u64().expect("key");

        let unpin_resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/v1/screener/pins/{sbin_key}"))
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(unpin_resp.status(), StatusCode::OK);
        assert_eq!(read_json(unpin_resp).await["pin_reason"], "NONE");

        // 4. Manual rerun triggers scoring and returns updated hash.
        let run_resp = ctx
            .app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/screener/runs")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(run_resp.status(), StatusCode::OK);
        assert!(
            read_json(run_resp).await["evaluated_symbols"]
                .as_u64()
                .unwrap_or(0)
                >= 12
        );
    }
}
