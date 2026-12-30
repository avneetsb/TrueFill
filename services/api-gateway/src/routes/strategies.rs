//! C04 Strategy Discovery campaign trigger & catalog/gauntlet inspection OpenAPI 3.1 routes
//! (`tf-p3-f4-t4`, `tf-p3-f4-t5`):
//! - `POST /api/v1/discovery/campaigns`
//! - `GET /api/v1/strategies/{strategy_id}/ir`
//! - `GET /api/v1/strategies/{strategy_id}/gauntlet`

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use app_audit::{AuditStore, NewAuditEntry};
use app_http::ErrorBody;
use axum::{
    Json,
    extract::{FromRef, Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, Paise};
use tf_strategy::ir::ast::{
    BoolExpr, DimType, EntryBlock, ExitSpec, FeatureId, IrCmpOp, NumExpr, SizingSpec, StrategyIr,
    StrategyOrigin,
};
use tf_strategy::ir::canonicalize::canonicalize_strategy_ir;
use tf_strategy::payoff::{DiscoveryCapitalSpec, PayoffTemplate};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// Seeded reference strategy UUID for smoke/contract verification.
pub const SEEDED_STRATEGY_ID: Uuid = Uuid::from_bytes([0xC0; 16]);

/// Request payload for `POST /api/v1/discovery/campaigns`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateDiscoveryCampaignReqDto {
    /// Target Indian market segment (`FNO`, `EQ`, `COM`).
    pub segment: String,
    /// Target payoff template (`FUT_DIRECTIONAL`, `IRON_CONDOR`, etc.).
    pub payoff_template: String,
    /// Deterministic PRNG seed for reproducible C04 evolution.
    #[serde(default = "default_campaign_seed")]
    pub seed: u64,
    /// Maximum 32-candidate Lane 3 micro-batches to schedule (`1..=100`).
    #[serde(default = "default_max_batches")]
    pub max_micro_batches: u16,
    /// Whether optional local `$0` Ollama co-pilot is requested when host RAM `>= 64 GiB`.
    #[serde(default)]
    pub enable_ollama_copilot: bool,
}

const fn default_campaign_seed() -> u64 {
    20_261_230
}

const fn default_max_batches() -> u16 {
    8
}

/// Response payload for `POST /api/v1/discovery/campaigns`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DiscoveryCampaignAckDto {
    /// Enqueued C11 Lane 3 campaign UUID.
    pub campaign_id: Uuid,
    /// Target segment (`FNO`, `EQ`, `COM`).
    pub segment: String,
    /// Target payoff template.
    pub payoff_template: String,
    /// Initial lifecycle state (`QUEUED_LANE_3`).
    pub status: String,
    /// Enforced micro-batch size (`32`).
    pub micro_batch_size: u16,
    /// Max micro-batches scheduled.
    pub max_micro_batches: u16,
    /// Enqueued timestamp (UTC RFC 3339).
    pub queued_at: String,
}

/// Response payload for `GET /api/v1/strategies/{strategy_id}/ir`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StrategyIrDetailDto {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Canonical C14 AST hash (`64` hex chars).
    pub canonical_ast_hex: String,
    /// Schema version (`1`).
    pub ir_version: u16,
    /// Origin (`EVOLUTION`, `LLM`, `MANUAL`).
    pub origin: String,
    /// Payoff template (`FUT_DIRECTIONAL`, `IRON_CONDOR`, etc.).
    pub payoff_template: String,
    /// Semantic AST node count (`1..=40`).
    pub ast_node_count: usize,
    /// Full canonical `StrategyIr` JSON document.
    pub ir_json: serde_json::Value,
}

/// Mandatory capital sizing metadata inside [`StrategyGauntletReportDto`].
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DiscoveryCapitalSpecDto {
    /// Segment-locked broker (`DHAN`, `ZERODHA`, `FYERS`).
    pub broker: String,
    /// 1-lot SPAN + Exposure margin in exact paise.
    pub min_lot_margin_paise: i64,
    /// SEBI 50:50 cash-collateral floor in exact paise.
    pub min_cash_component_paise: i64,
    /// Recommended drawdown buffer (`>= 2.5 × max_dd_1_lot`) in exact paise.
    pub recommended_drawdown_buffer_paise: i64,
    /// Total minimum broker capital required in exact paise.
    pub min_required_broker_capital_paise: i64,
    /// Incremental scaling step margin in exact paise.
    pub scaling_step_margin_paise: i64,
}

/// Response payload for `GET /api/v1/strategies/{strategy_id}/gauntlet`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StrategyGauntletReportDto {
    /// Report UUID.
    pub report_id: Uuid,
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Monotonic C14 `cumulative_unique_trials_n` (`>= 1`).
    pub cumulative_unique_trials_n: u64,
    /// Development OOS trade count (`>= 100` to pass).
    pub oos_trade_count: usize,
    /// Stage-2 CPCV median Sharpe across 15 paths.
    pub cpcv_median_sharpe: f64,
    /// Stage-2 positive CPCV paths (`0..=15`).
    pub cpcv_positive_paths: u8,
    /// Stage-3 Walk-Forward Efficiency (`>= 0.50`).
    pub wfo_efficiency: f64,
    /// Stage-4 Bailey–López de Prado DSR using C14 `global_n` (`>= 0.95`).
    pub dsr: f64,
    /// Stage-4 CSCV PBO (`<= 0.10`).
    pub pbo: f64,
    /// Stage-5a parameter plateau retention (`>= 0.70`).
    pub plateau_retention: f64,
    /// Stage-5b `2×` Budget 2026 cost/latency stress Sharpe (`>= 0.80`).
    pub stress_2x_sharpe: f64,
    /// Stage-6a real-only provenance Sharpe (`>= 0.80`).
    pub real_only_sharpe: f64,
    /// Stage-6b worst Black-76 synthetic shock drawdown (`<= 0.15`).
    pub synth_shock_max_dd: f64,
    /// Stage-6c single-shot holdout Sharpe (`>= 0.80`).
    pub holdout_sharpe: Option<f64>,
    /// Verdict (`PASS` or `FAIL`).
    pub verdict: String,
    /// Optional C14 9-variant fail reason.
    pub fail_reason: Option<String>,
    /// Optional mandatory integer capital specification.
    pub capital_spec: Option<DiscoveryCapitalSpecDto>,
}

/// Shared gateway state backing C04 discovery campaigns, `StrategyIr`, and gauntlet reports.
#[derive(Clone)]
pub struct StrategiesGatewayState {
    audit: Arc<dyn AuditStore>,
    strategies: Arc<RwLock<BTreeMap<Uuid, StrategyIrDetailDto>>>,
    gauntlets: Arc<RwLock<BTreeMap<Uuid, StrategyGauntletReportDto>>>,
    campaigns: Arc<RwLock<Vec<DiscoveryCampaignAckDto>>>,
}

impl StrategiesGatewayState {
    /// Construct gateway state pre-populated with a canonical type-checked reference strategy.
    #[must_use]
    pub fn new(audit: Arc<dyn AuditStore>) -> Self {
        let mut strategies = BTreeMap::new();
        let mut gauntlets = BTreeMap::new();

        let seed_ir = StrategyIr {
            ir_version: 1,
            origin: StrategyOrigin::Evolution,
            regime_filter: Some(BoolExpr::Cmp {
                op: IrCmpOp::Gt,
                lhs: NumExpr::FeatureRef {
                    feature: FeatureId::Adx14,
                    params: BTreeMap::new(),
                    lag_bars: 0,
                },
                rhs: NumExpr::Const {
                    value: 20.0,
                    dim: DimType::Ratio,
                },
            }),
            entry: EntryBlock {
                long: Some(BoolExpr::And(vec![
                    BoolExpr::Cmp {
                        op: IrCmpOp::Lt,
                        lhs: NumExpr::FeatureRef {
                            feature: FeatureId::Rsi14,
                            params: BTreeMap::new(),
                            lag_bars: 0,
                        },
                        rhs: NumExpr::Const {
                            value: 32.0,
                            dim: DimType::Ratio,
                        },
                    },
                    BoolExpr::Cmp {
                        op: IrCmpOp::Gt,
                        lhs: NumExpr::FeatureRef {
                            feature: FeatureId::ObiL5,
                            params: BTreeMap::new(),
                            lag_bars: 0,
                        },
                        rhs: NumExpr::Const {
                            value: 0.25,
                            dim: DimType::Ratio,
                        },
                    },
                ])),
                short: None,
            },
            payoff: PayoffTemplate::IronCondor,
            sizing: SizingSpec {
                risk_per_trade_bps: 50,
                max_lots: 2,
            },
            exit: ExitSpec {
                stop_atr_mult: 1.5,
                target_r_mult: 2.5,
                max_hold_bars: 60,
            },
            params: BTreeMap::new(),
        };
        let canonical_ast_hex = canonicalize_strategy_ir(&seed_ir)
            .map(|c| {
                blake3::Hash::from_bytes(c.canonical_ast_hash)
                    .to_hex()
                    .to_string()
            })
            .unwrap_or_else(|_| "0".repeat(64));
        let cap = DiscoveryCapitalSpec::from_one_lot_metrics(
            BrokerId::Dhan,
            Paise(5_500_000),
            Paise(1_200_000),
        );

        strategies.insert(
            SEEDED_STRATEGY_ID,
            StrategyIrDetailDto {
                strategy_id: SEEDED_STRATEGY_ID,
                canonical_ast_hex,
                ir_version: seed_ir.ir_version,
                origin: "EVOLUTION".to_string(),
                payoff_template: seed_ir.payoff.as_str().to_string(),
                ast_node_count: seed_ir.total_node_count(),
                ir_json: serde_json::to_value(&seed_ir).unwrap_or(serde_json::Value::Null),
            },
        );
        gauntlets.insert(
            SEEDED_STRATEGY_ID,
            StrategyGauntletReportDto {
                report_id: Uuid::from_bytes([0xC1; 16]),
                strategy_id: SEEDED_STRATEGY_ID,
                cumulative_unique_trials_n: 25_000,
                oos_trade_count: 600,
                cpcv_median_sharpe: 1.42,
                cpcv_positive_paths: 14,
                wfo_efficiency: 0.625,
                dsr: 0.9563,
                pbo: 0.0667,
                plateau_retention: 0.80,
                stress_2x_sharpe: 1.18,
                real_only_sharpe: 1.62,
                synth_shock_max_dd: 0.114,
                holdout_sharpe: Some(1.34),
                verdict: "PASS".to_string(),
                fail_reason: None,
                capital_spec: Some(DiscoveryCapitalSpecDto {
                    broker: "DHAN".to_string(),
                    min_lot_margin_paise: cap.min_lot_margin_paise.0,
                    min_cash_component_paise: cap.min_cash_component_paise.0,
                    recommended_drawdown_buffer_paise: cap.recommended_drawdown_buffer_paise.0,
                    min_required_broker_capital_paise: cap.min_required_broker_capital_paise.0,
                    scaling_step_margin_paise: cap.scaling_step_margin_paise.0,
                }),
            },
        );

        Self {
            audit,
            strategies: Arc::new(RwLock::new(strategies)),
            gauntlets: Arc::new(RwLock::new(gauntlets)),
            campaigns: Arc::new(RwLock::new(Vec::new())),
        }
    }
}

/// OpenAPI 3.1 router exposing C04 discovery campaign & strategy inspection endpoints.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    StrategiesGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(create_discovery_campaign))
        .routes(routes!(get_strategy_ir))
        .routes(routes!(get_strategy_gauntlet))
}

#[utoipa::path(
    post,
    path = "/api/v1/discovery/campaigns",
    tag = "strategies",
    request_body = CreateDiscoveryCampaignReqDto,
    responses(
        (status = 202, description = "C04 Lane 3 discovery campaign queued", body = DiscoveryCampaignAckDto),
        (status = 400, description = "Invalid segment or payoff template", body = ErrorBody)
    )
)]
async fn create_discovery_campaign(
    State(state): State<StrategiesGatewayState>,
    Json(req): Json<CreateDiscoveryCampaignReqDto>,
) -> impl IntoResponse {
    let seg = req.segment.trim().to_ascii_uppercase();
    if !matches!(seg.as_str(), "FNO" | "EQ" | "COM") {
        return (
            StatusCode::BAD_REQUEST,
            Json(ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "segment must be one of FNO, EQ, COM",
                "invalid_segment",
                None,
            )),
        )
            .into_response();
    }
    let payoff = req.payoff_template.trim().to_ascii_uppercase();
    if !PayoffTemplate::ALL.iter().any(|p| p.as_str() == payoff) {
        return (
            StatusCode::BAD_REQUEST,
            Json(ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "payoff_template must match one of the 8 canonical C04 PayoffTemplates",
                "invalid_payoff_template",
                None,
            )),
        )
            .into_response();
    }

    let ack = DiscoveryCampaignAckDto {
        campaign_id: Uuid::now_v7(),
        segment: seg,
        payoff_template: payoff,
        status: "QUEUED_LANE_3".to_string(),
        micro_batch_size: 32,
        max_micro_batches: req.max_micro_batches.clamp(1, 100),
        queued_at: Utc::now().to_rfc3339(),
    };
    if let Ok(mut list) = state.campaigns.write() {
        list.push(ack.clone());
    }
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "operator".to_string(),
            action: "c04.discovery_campaign.queued".to_string(),
            entity_type: "discovery_campaign".to_string(),
            entity_id: ack.campaign_id.to_string(),
            payload: serde_json::to_value(&ack).unwrap_or(serde_json::Value::Null),
        })
        .await;

    (StatusCode::ACCEPTED, Json(ack)).into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/strategies/{strategy_id}/ir",
    tag = "strategies",
    params(
        ("strategy_id" = Uuid, Path, description = "Strategy UUID")
    ),
    responses(
        (status = 200, description = "Canonical StrategyIr AST and C14 digest", body = StrategyIrDetailDto),
        (status = 404, description = "Strategy not found", body = ErrorBody)
    )
)]
async fn get_strategy_ir(
    State(state): State<StrategiesGatewayState>,
    Path(strategy_id): Path<Uuid>,
) -> impl IntoResponse {
    let found = state
        .strategies
        .read()
        .ok()
        .and_then(|g| g.get(&strategy_id).cloned());
    match found {
        Some(dto) => (StatusCode::OK, Json(dto)).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(ErrorBody::new(
                StatusCode::NOT_FOUND,
                "strategy IR not found",
                "strategy_not_found",
                None,
            )),
        )
            .into_response(),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/strategies/{strategy_id}/gauntlet",
    tag = "strategies",
    params(
        ("strategy_id" = Uuid, Path, description = "Strategy UUID")
    ),
    responses(
        (status = 200, description = "Six-stage anti-overfitting gauntlet report", body = StrategyGauntletReportDto),
        (status = 404, description = "Gauntlet report not found", body = ErrorBody)
    )
)]
async fn get_strategy_gauntlet(
    State(state): State<StrategiesGatewayState>,
    Path(strategy_id): Path<Uuid>,
) -> impl IntoResponse {
    let found = state
        .gauntlets
        .read()
        .ok()
        .and_then(|g| g.get(&strategy_id).cloned());
    match found {
        Some(dto) => (StatusCode::OK, Json(dto)).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(ErrorBody::new(
                StatusCode::NOT_FOUND,
                "gauntlet report not found",
                "gauntlet_not_found",
                None,
            )),
        )
            .into_response(),
    }
}
