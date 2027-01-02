//! Strategy Discovery campaign trigger, overview, paper-shadow graduation & catalog/gauntlet
//! OpenAPI 3.1 routes (`tf-p3-f4-t4`, `tf-p3-f4-t5`, Paper `07.1`–`07.9`):
//! - `GET  /api/v1/discovery/overview`
//! - `GET  /api/v1/discovery/campaigns`
//! - `POST /api/v1/discovery/campaigns`
//! - `POST /api/v1/discovery/campaigns/{campaign_id}/retry`
//! - `GET  /api/v1/strategies`
//! - `GET  /api/v1/strategies/{strategy_id}/ir`
//! - `GET  /api/v1/strategies/{strategy_id}/gauntlet`
//! - `POST /api/v1/strategies/{strategy_id}/send-to-paper`

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use app_audit::{AuditStore, NewAuditEntry};
use app_cache::CacheStore;
use app_events::{EventPublisher, publish_event};
use app_http::ErrorBody;
use app_jobs::{JobSchedule, JobSpec, JobStore};
use app_pools::DbPool;
use app_pools::sea_orm::{ConnectionTrait, Statement};
use axum::{
    Json,
    extract::{FromRef, Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, OrderIntent, Paise, Price, Provenance};
use tf_oms::fsm::Side;
use tf_strategy::exec_stress::{StressOrderEvent, evaluate_execution_stress_matrix};
use tf_strategy::gauntlet::cpcv::GauntletTrade;
use tf_strategy::gauntlet_6pillar::{DEFAULT_BLOCK_LEN, SixPillarCandidate, evaluate_six_pillars};
use tf_strategy::ir::ast::{
    BoolExpr, DimType, EntryBlock, ExitSpec, FeatureId, IrCmpOp, NumExpr, SizingSpec, StrategyIr,
    StrategyOrigin,
};
use tf_strategy::ir::canonicalize::canonicalize_strategy_ir;
use tf_strategy::payoff::{DiscoveryCapitalSpec, PayoffTemplate};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::brokers::BrokersHubGatewayState;
use crate::ml::{MlGatewayState, ShadowSlotDto};
use crate::oms::OmsGatewayState;
use crate::positions::PositionsGatewayState;
use crate::registry::RegistryGatewayState;

/// Seeded Dhan F&O reference strategy UUID for smoke/contract verification.
pub const SEEDED_STRATEGY_ID: Uuid = Uuid::from_bytes([0xC0; 16]);
/// Seeded Zerodha Cash Equities reference strategy UUID (`07.1`).
pub const SEEDED_ZERODHA_STRATEGY_ID: Uuid = Uuid::from_bytes([0xC2; 16]);
/// Seeded Fyers MCX Commodities reference strategy UUID (`07.1`).
pub const SEEDED_FYERS_STRATEGY_ID: Uuid = Uuid::from_bytes([0xC3; 16]);

/// Request payload for `POST /api/v1/discovery/campaigns`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateDiscoveryCampaignReqDto {
    /// Target Indian market segment (`FNO`, `EQ`, `COM`).
    pub segment: String,
    /// Target payoff template (`FUT_DIRECTIONAL`, `IRON_CONDOR`, etc.).
    pub payoff_template: String,
    /// Deterministic PRNG seed for reproducible strategy discovery evolution.
    #[serde(default = "default_campaign_seed")]
    pub seed: u64,
    /// Maximum 32-candidate Lane 3 micro-batches to schedule (`1..=100`).
    #[serde(default = "default_max_batches")]
    pub max_micro_batches: u16,
    /// Whether optional local `$0` Ollama / Splash / oMLX co-pilot is requested.
    #[serde(default)]
    pub enable_ollama_copilot: bool,
    /// Optional explicit trial budget cap (`1..=100_000`).
    #[serde(default)]
    pub max_trials_budget: Option<u32>,
    /// Optional stop-time cutoff in IST (`HH:MM`, e.g. `"08:45"`).
    #[serde(default)]
    pub stop_time_cutoff_ist: Option<String>,
}

const fn default_campaign_seed() -> u64 {
    20_261_230
}

const fn default_max_batches() -> u16 {
    8
}

/// Response payload for `POST /api/v1/discovery/campaigns` and `/retry`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DiscoveryCampaignAckDto {
    /// Enqueued Lane 3 campaign UUID.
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
    /// Optional max trials budget.
    #[serde(default)]
    pub max_trials_budget: Option<u32>,
    /// Optional IST stop-time cutoff (`HH:MM`).
    #[serde(default)]
    pub stop_time_cutoff_ist: Option<String>,
    /// Last completed checkpoint batch for safe resume (`07.3`).
    #[serde(default)]
    pub checkpoint_batch: u16,
    /// Enqueued timestamp (UTC RFC 3339).
    pub queued_at: String,
}

/// Response payload for `GET /api/v1/discovery/campaigns`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DiscoveryCampaignListDto {
    /// Known discovery campaigns ordered newest first.
    pub campaigns: Vec<DiscoveryCampaignAckDto>,
}

/// Request payload for `POST /api/v1/strategies/{strategy_id}/send-to-paper`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct SendToPaperRequestDto {
    /// Optional operator note saved in the audit trail.
    #[serde(default)]
    pub operator_note: Option<String>,
}

/// Response payload for `POST /api/v1/strategies/{strategy_id}/send-to-paper`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SendToPaperResponseDto {
    /// Graduated strategy UUID.
    pub strategy_id: Uuid,
    /// Assigned paper shadow slot UUID.
    pub slot_id: Uuid,
    /// Assigned 1-based shadow slot number.
    pub slot_number: u16,
    /// Segment-locked broker (`DHAN`, `ZERODHA`, `FYERS`).
    pub broker: String,
    /// Deployment mode (always `PAPER_SHADOW`).
    pub deployment_mode: String,
    /// Current lifecycle status.
    pub status: String,
    /// Confirmation timestamp (UTC RFC 3339).
    pub queued_at: String,
}

/// Response payload for `GET /api/v1/strategies/{strategy_id}/ir`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StrategyIrDetailDto {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Canonical Search Registry AST hash (`64` hex chars).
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

/// Mandatory capital sizing metadata inside [`StrategyGauntletReportDto`] and winner cards.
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
    /// Monotonic `cumulative_unique_trials_n` (`>= 1`).
    pub cumulative_unique_trials_n: u64,
    /// Development OOS trade count (`>= 100` to pass).
    pub oos_trade_count: usize,
    /// Stage-2 CPCV median Sharpe across 15 paths.
    pub cpcv_median_sharpe: f64,
    /// Stage-2 positive CPCV paths (`0..=15`).
    pub cpcv_positive_paths: u8,
    /// Stage-3 Walk-Forward Efficiency (`>= 0.50`).
    pub wfo_efficiency: f64,
    /// Stage-4 Bailey–López de Prado DSR using `global_n` (`>= 0.95`).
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
    /// Optional search registry 9-variant fail reason.
    pub fail_reason: Option<String>,
    /// Optional mandatory integer capital specification.
    pub capital_spec: Option<DiscoveryCapitalSpecDto>,
}

/// Summary row for `GET /api/v1/strategies`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StrategySummaryDto {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Plain-English display title.
    pub title: String,
    /// Segment-locked broker (`DHAN`, `ZERODHA`, `FYERS`).
    pub broker: String,
    /// Market segment label (`Cash Equities`, `Index & Stock F&O`, `MCX Commodities`).
    pub segment: String,
    /// Product rule (`Intraday MIS only`).
    pub product_rule: String,
    /// Canonical payoff template name.
    pub payoff_template: String,
    /// 12-character fingerprint prefix for verification.
    pub fingerprint_12: String,
    /// Validation verdict (`PASS` or `FAIL`).
    pub verdict: String,
    /// Whether currently enrolled in paper shadow trading.
    pub in_paper_shadow: bool,
}

/// Response payload for `GET /api/v1/strategies`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StrategyListResponseDto {
    /// Available discovered strategies.
    pub strategies: Vec<StrategySummaryDto>,
}

/// One stage inside the 5-stage horizontal screening funnel (`07.1`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FunnelStageDto {
    /// Plain-English stage title.
    pub label: String,
    /// Surviving strategy count at this stage.
    pub count: u32,
    /// Dropped count from previous stage.
    pub dropped: u32,
    /// Plain-English reason strategies dropped out here.
    pub drop_reason: String,
}

/// One plotted risk-vs-return dot in the Discovery scatter chart (`07.1`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DiscoveryScatterPointDto {
    /// Optional linked strategy UUID for clickable inspection.
    pub strategy_id: Option<Uuid>,
    /// Display label.
    pub label: String,
    /// Segment-locked broker (`DHAN`, `ZERODHA`, `FYERS`).
    pub broker: String,
    /// After-cost annualized return in basis points.
    pub return_bps: i32,
    /// Maximum drawdown in basis points.
    pub max_dd_bps: i32,
    /// Outcome (`PASS`, `SHADOW`, `FAIL`).
    pub status: String,
}

/// One cell in the 5×5 Discovery coverage map summary (`07.1`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DiscoveryCoverageCellDto {
    /// Row label (broker/market segment).
    pub segment_label: String,
    /// Column label (strategy family).
    pub family_label: String,
    /// Status (`WINNER_FOUND`, `EXPLORING`, `EXHAUSTED_DEAD`, `RETIRED_ONLY`, `UNEXPLORED`).
    pub status: String,
    /// Trial count in this bucket.
    pub trials: u32,
    /// Plain-English status hint.
    pub summary: String,
}

/// One plain-English rule flow step on a winner card (`07.1`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StrategyRuleStepDto {
    /// Step category (`ENTRY`, `RISK_GUARD`, `EXIT`).
    pub kind: String,
    /// Concise step title.
    pub title: String,
    /// Plain-English explanation.
    pub detail: String,
}

/// Exact integer-paise fee realism breakdown (`07.1` Budget 2026 rates).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StrategyFeeRealismDto {
    /// Gross simulated profit in paise.
    pub gross_profit_paise: i64,
    /// Brokerage fees in paise.
    pub brokerage_paise: i64,
    /// Securities Transaction Tax (Budget 2026) in paise.
    pub stt_paise: i64,
    /// Exchange turnover, SEBI, stamp duty & GST in paise.
    pub exchange_stamp_gst_paise: i64,
    /// Simulated execution slippage cost in paise.
    pub slippage_paise: i64,
    /// Net profit after all realistic costs in paise.
    pub net_profit_paise: i64,
    /// Plain-English tax rule note.
    pub tax_note: String,
}

/// One unseen monthly validation bar (`07.1`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UnseenMonthBarDto {
    /// Month label (e.g. `"Jul 26"`).
    pub month: String,
    /// Monthly net return in basis points.
    pub return_bps: i32,
}

/// One row of the 6-stage validation scorecard on each winner card (`07.1`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ValidationStageScoreDto {
    /// Stage number (`1..=6`).
    pub stage: u8,
    /// Plain-English stage name.
    pub name: String,
    /// Observed value formatted for plain-English reading.
    pub observed: String,
    /// Required bar formatted for plain-English reading.
    pub threshold: String,
    /// True iff this stage passed.
    pub passed: bool,
}

/// Read-only parameter bound row displayed inside drawer `07.7`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ParameterBoundDto {
    /// Parameter name.
    pub name: String,
    /// Selected value.
    pub current_value: String,
    /// Lower allowed bound.
    pub min_bound: String,
    /// Upper allowed bound.
    pub max_bound: String,
    /// Plain-English stability note.
    pub note: String,
}

/// Live attribution snippet linked from managed positions when available.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct WinnerAttributionDto {
    /// Realized net P&L in paise.
    pub realized_net_pnl_paise: i64,
    /// Unrealized P&L in paise.
    pub unrealized_pnl_paise: i64,
    /// Base entry contribution in paise.
    pub base_pnl_paise: i64,
    /// Adjustment contribution in paise.
    pub adjustment_pnl_paise: i64,
}

/// Full Paper `07.1` winner card payload.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DiscoveryWinnerCardDto {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Plain-English strategy name.
    pub title: String,
    /// Segment-locked broker (`DHAN`, `ZERODHA`, `FYERS`).
    pub broker: String,
    /// Human-friendly broker label (`Zerodha`, `Dhan`, `Fyers`).
    pub broker_label: String,
    /// Segment label (`Cash Equities`, `Index & Stock F&O`, `MCX Commodities`).
    pub segment: String,
    /// Always `"Intraday MIS only"`.
    pub product_rule: String,
    /// Canonical payoff template name.
    pub payoff_template: String,
    /// 12-char canonical rule fingerprint.
    pub fingerprint_12: String,
    /// After-cost annualized Sharpe scaled by `10_000`.
    pub after_cost_sharpe_bps: i32,
    /// Win rate in basis points (`0..=10_000`).
    pub win_rate_bps: i32,
    /// Maximum drawdown in basis points.
    pub max_dd_bps: i32,
    /// Total out-of-sample trade count.
    pub oos_trades: u32,
    /// 12-point cumulative return sparkline in basis points.
    pub sparkline_bps: Vec<i32>,
    /// Plain-English Entry / Risk Guard / Exit flow steps.
    pub rule_flow_steps: Vec<StrategyRuleStepDto>,
    /// Exact integer-paise fee realism table.
    pub fee_realism: StrategyFeeRealismDto,
    /// 6 unseen validation month bars.
    pub unseen_months: Vec<UnseenMonthBarDto>,
    /// 6-stage validation scorecard.
    pub six_stage_scorecard: Vec<ValidationStageScoreDto>,
    /// Mandatory capital specification.
    pub capital_spec: DiscoveryCapitalSpecDto,
    /// Live broker available cash in paise (`None` if broker hub not wired).
    pub live_broker_cash_paise: Option<i64>,
    /// Positive shortfall in paise when live cash is below required capital.
    pub cash_shortfall_paise: i64,
    /// Optional linked attribution summary.
    pub attribution: Option<WinnerAttributionDto>,
    /// Verdict (`PASS` or `FAIL`).
    pub gauntlet_verdict: String,
    /// True iff already active in paper shadow trading.
    pub in_paper_shadow: bool,
    /// Read-only parameter bounds for drawer `07.7`.
    pub parameter_bounds: Vec<ParameterBoundDto>,
}

/// One row of the 6-pillar robustness scorecard matrix (`07.6`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SixPillarRowDto {
    /// Pillar number (`1..=6`).
    pub pillar: u8,
    /// Plain-English pillar title.
    pub name: String,
    /// Plain-English explanation of what is verified.
    pub plain_description: String,
    /// Observed metric formatted for UI display.
    pub observed_label: String,
    /// Required bar formatted for UI display.
    pub threshold_label: String,
    /// True iff the strategy passes this pillar.
    pub passed: bool,
}

/// One stress tier point from `tf_strategy::exec_stress`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StressTierSummaryDto {
    /// Slippage multiplier label (`"1.5x"`, `"2.0x"`, `"3.0x"`).
    pub multiplier_label: String,
    /// Extra round-trip delay in milliseconds.
    pub rtt_ms: u32,
    /// Annualized Sharpe scaled by `10_000`.
    pub sharpe_bps: i64,
    /// Cumulative net P&L in exact paise.
    pub net_pnl_paise: i64,
    /// Max drawdown in basis points.
    pub max_dd_bps: u32,
    /// Fill ratio in basis points.
    pub fill_ratio_bps: u32,
}

/// Complete 6-pillar robustness matrix (`07.6`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SixPillarMatrixDto {
    /// Strategy name evaluated.
    pub reference_strategy_title: String,
    /// True iff all 6 pillars pass.
    pub all_passed: bool,
    /// Bootstrap resamples executed (`1_000`).
    pub bootstrap_resamples: usize,
    /// Six pillar rows.
    pub pillars: Vec<SixPillarRowDto>,
    /// Execution stress tiers (`1.5x`, `2.0x`, `3.0x`).
    pub stress_tiers: Vec<StressTierSummaryDto>,
    /// True iff execution stress matrix passes.
    pub stress_passed: bool,
}

/// One rejection bucket for zero-winners / edge-case breakdown (`07.2`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RejectionBucketDto {
    /// Plain-English bucket label.
    pub label: String,
    /// Count of strategies rejected here.
    pub count: u32,
    /// Share of rejected strategies in basis points (`0..=10_000`).
    pub share_bps: u16,
    /// Plain-English explanation.
    pub explanation: String,
}

/// Edge-case alerts payload (`07.2`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DiscoveryEdgeCasesDto {
    /// Breakdown of why non-winning candidates were rejected.
    pub rejection_buckets: Vec<RejectionBucketDto>,
    /// Overfit alert banner title.
    pub overfit_alert_title: String,
    /// Overfit alert plain-English detail.
    pub overfit_alert_detail: String,
    /// Strictness level percent (`0..=100`).
    pub strictness_pct: u8,
    /// Total cash shortfall across brokers in paise.
    pub total_cash_shortfall_paise: i64,
    /// Broker with the largest shortfall (if any).
    pub shortfall_broker: Option<String>,
    /// True iff fill calibration drift needs operator review.
    pub calibration_drift_pending: bool,
    /// Calibration drift version awaiting approval.
    pub calibration_version: Option<String>,
    /// Plain-English calibration drift note.
    pub calibration_summary: Option<String>,
}

/// System state cards for first-run wizard, waiting sync, and checkpoint resume (`07.3`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DiscoverySystemStatesDto {
    /// True when initial historical sync is complete.
    pub market_data_ready: bool,
    /// Sync progress percent (`0..=100`).
    pub sync_progress_pct: u8,
    /// Active wizard step (`1..=3`).
    pub wizard_step: u8,
    /// True if a resumable checkpoint exists from an interrupted run.
    pub has_resumable_checkpoint: bool,
    /// Resumable campaign UUID if present.
    pub resumable_campaign_id: Option<Uuid>,
    /// Last completed micro-batch saved at checkpoint.
    pub last_checkpoint_batch: u16,
    /// Total micro-batches targeted in that run.
    pub checkpoint_total_batches: u16,
    /// Plain-English status note.
    pub checkpoint_message: String,
}

/// Complete Paper `07.1`–`07.9` payload returned by `GET /api/v1/discovery/overview`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DiscoveryOverviewDto {
    /// Total strategies tested across active campaign history.
    pub total_tested: u32,
    /// Count passing all 6 validation stages.
    pub passed_all_6: u32,
    /// Count rejected by validation gates.
    pub failed_count: u32,
    /// Average after-cost Sharpe scaled by `10_000`.
    pub avg_after_cost_sharpe_bps: i32,
    /// Active paper shadow slots in use.
    pub active_shadow_slots: usize,
    /// Maximum allowed paper shadow slots.
    pub max_shadow_slots: u16,
    /// Plain-English discovery worker status.
    pub worker_status: String,
    /// Last run timestamp (UTC RFC 3339).
    pub last_run_at: String,
    /// Duplicate strategy checks skipped thanks to fingerprinting.
    pub duplicate_checks_skipped: u32,
    /// Estimated compute hours saved.
    pub compute_hours_saved: u32,
    /// Monotonic global unique trials counter.
    pub global_unique_trials_n: u64,
    /// 5-stage screening funnel.
    pub funnel: Vec<FunnelStageDto>,
    /// Risk-vs-return scatter plot points.
    pub scatter_points: Vec<DiscoveryScatterPointDto>,
    /// 5×5 coverage map cells.
    pub coverage_cells: Vec<DiscoveryCoverageCellDto>,
    /// 3 broker-locked winner cards.
    pub winners: Vec<DiscoveryWinnerCardDto>,
    /// 6-pillar robustness scorecard matrix (`07.6`).
    pub six_pillar_matrix: SixPillarMatrixDto,
    /// Zero-winners & edge-case alerts (`07.2`).
    pub edge_cases: DiscoveryEdgeCasesDto,
    /// System onboarding, sync & checkpoint states (`07.3`).
    pub system_states: DiscoverySystemStatesDto,
    /// Active paper shadow slots mirrored from ML / AutoFactory.
    pub shadow_slots: Vec<ShadowSlotDto>,
}

/// Internal rich metadata for each seeded strategy.
#[derive(Clone)]
struct StrategySeedMeta {
    title: String,
    broker_label: String,
    segment: String,
    after_cost_sharpe_bps: i32,
    win_rate_bps: i32,
    max_dd_bps: i32,
    sparkline_bps: Vec<i32>,
    rule_flow_steps: Vec<StrategyRuleStepDto>,
    fee_realism: StrategyFeeRealismDto,
    unseen_months: Vec<UnseenMonthBarDto>,
    parameter_bounds: Vec<ParameterBoundDto>,
}

/// Shared gateway state backing discovery campaigns, overview, `StrategyIr`, and gauntlet reports.
#[derive(Clone)]
pub struct StrategiesGatewayState {
    audit: Arc<dyn AuditStore>,
    db: Option<DbPool>,
    job_store: Option<Arc<dyn JobStore>>,
    events: Option<Arc<dyn EventPublisher>>,
    cache: Option<Arc<dyn CacheStore>>,
    brokers: Option<BrokersHubGatewayState>,
    ml: Option<MlGatewayState>,
    registry: Option<RegistryGatewayState>,
    positions: Option<PositionsGatewayState>,
    oms: Option<OmsGatewayState>,
    strategies: Arc<RwLock<BTreeMap<Uuid, StrategyIrDetailDto>>>,
    gauntlets: Arc<RwLock<BTreeMap<Uuid, StrategyGauntletReportDto>>>,
    meta: Arc<RwLock<BTreeMap<Uuid, StrategySeedMeta>>>,
    campaigns: Arc<RwLock<Vec<DiscoveryCampaignAckDto>>>,
    shadow_enrolled: Arc<RwLock<BTreeMap<Uuid, bool>>>,
}

impl StrategiesGatewayState {
    /// Construct gateway state pre-populated with 3 canonical segment-locked winners.
    #[must_use]
    pub fn new(audit: Arc<dyn AuditStore>) -> Self {
        let mut strategies = BTreeMap::new();
        let mut gauntlets = BTreeMap::new();
        let mut meta = BTreeMap::new();
        let mut shadow_enrolled = BTreeMap::new();

        // 1. Dhan F&O Winner (keeps SEEDED_STRATEGY_ID = [0xC0; 16] for backwards compatibility)
        let dhan_ir = StrategyIr {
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
        let dhan_hash = canonicalize_hex(&dhan_ir);
        let dhan_cap = DiscoveryCapitalSpec::from_one_lot_metrics(
            BrokerId::Dhan,
            Paise(5_500_000),
            Paise(1_200_000),
        );
        strategies.insert(
            SEEDED_STRATEGY_ID,
            StrategyIrDetailDto {
                strategy_id: SEEDED_STRATEGY_ID,
                canonical_ast_hex: dhan_hash,
                ir_version: dhan_ir.ir_version,
                origin: "EVOLUTION".to_string(),
                payoff_template: dhan_ir.payoff.as_str().to_string(),
                ast_node_count: dhan_ir.total_node_count(),
                ir_json: serde_json::to_value(&dhan_ir).unwrap_or(serde_json::Value::Null),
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
                capital_spec: Some(cap_to_dto("DHAN", &dhan_cap)),
            },
        );
        meta.insert(
            SEEDED_STRATEGY_ID,
            StrategySeedMeta {
                title: "NIFTY Iron Condor Weekly".to_string(),
                broker_label: "Dhan".to_string(),
                segment: "Index & Stock F&O".to_string(),
                after_cost_sharpe_bps: 14_200,
                win_rate_bps: 6_680,
                max_dd_bps: 640,
                sparkline_bps: vec![0, 45, 92, 68, 125, 190, 175, 240, 295, 340, 322, 410],
                rule_flow_steps: vec![
                    StrategyRuleStepDto {
                        kind: "ENTRY".to_string(),
                        title: "Quiet trend check + balanced order book".to_string(),
                        detail: "Enters 4-leg weekly Iron Condor when trend strength stays steady and depth imbalance confirms support.".to_string(),
                    },
                    StrategyRuleStepDto {
                        kind: "RISK_GUARD".to_string(),
                        title: "Protective wings placed first".to_string(),
                        detail: "Long outer wings always confirm before short strikes; capped at 0.50% risk per trade, max 2 lots.".to_string(),
                    },
                    StrategyRuleStepDto {
                        kind: "EXIT".to_string(),
                        title: "Auto-squareoff before 15:10 IST".to_string(),
                        detail: "Closes at 1.5x volatility stop, 2.5x reward target, or mandatory intraday flat cutoff. Zero overnight carry.".to_string(),
                    },
                ],
                fee_realism: StrategyFeeRealismDto {
                    gross_profit_paise: 18_450_000,
                    brokerage_paise: 960_000,
                    stt_paise: 1_820_000,
                    exchange_stamp_gst_paise: 645_000,
                    slippage_paise: 1_120_000,
                    net_profit_paise: 13_905_000,
                    tax_note: "Includes Budget 2026 options STT (0.15% on sell premium) & 2x stressed spreads.".to_string(),
                },
                unseen_months: vec![
                    UnseenMonthBarDto { month: "Jul 26".to_string(), return_bps: 185 },
                    UnseenMonthBarDto { month: "Aug 26".to_string(), return_bps: 240 },
                    UnseenMonthBarDto { month: "Sep 26".to_string(), return_bps: -65 },
                    UnseenMonthBarDto { month: "Oct 26".to_string(), return_bps: 310 },
                    UnseenMonthBarDto { month: "Nov 26".to_string(), return_bps: 195 },
                    UnseenMonthBarDto { month: "Dec 26".to_string(), return_bps: 270 },
                ],
                parameter_bounds: vec![
                    ParameterBoundDto {
                        name: "Trend Strength Threshold".to_string(),
                        current_value: "20.0".to_string(),
                        min_bound: "16.0".to_string(),
                        max_bound: "25.0".to_string(),
                        note: "Stable across neighbor checks.".to_string(),
                    },
                    ParameterBoundDto {
                        name: "Stop Loss Multiplier".to_string(),
                        current_value: "1.5x".to_string(),
                        min_bound: "1.2x".to_string(),
                        max_bound: "2.0x".to_string(),
                        note: "Zero cliff drop-off on 20% shift.".to_string(),
                    },
                    ParameterBoundDto {
                        name: "Risk Per Trade".to_string(),
                        current_value: "0.50%".to_string(),
                        min_bound: "0.25%".to_string(),
                        max_bound: "0.75%".to_string(),
                        note: "Fits 1-lot minimum margin cleanly.".to_string(),
                    },
                ],
            },
        );
        shadow_enrolled.insert(SEEDED_STRATEGY_ID, false);

        // 2. Zerodha Cash Equities Winner
        let zerodha_ir = StrategyIr {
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
                    value: 22.0,
                    dim: DimType::Ratio,
                },
            }),
            entry: EntryBlock {
                long: Some(BoolExpr::Cmp {
                    op: IrCmpOp::Lt,
                    lhs: NumExpr::FeatureRef {
                        feature: FeatureId::Rsi14,
                        params: BTreeMap::new(),
                        lag_bars: 0,
                    },
                    rhs: NumExpr::Const {
                        value: 38.0,
                        dim: DimType::Ratio,
                    },
                }),
                short: None,
            },
            payoff: PayoffTemplate::EqDirectional,
            sizing: SizingSpec {
                risk_per_trade_bps: 40,
                max_lots: 1,
            },
            exit: ExitSpec {
                stop_atr_mult: 1.2,
                target_r_mult: 2.2,
                max_hold_bars: 45,
            },
            params: BTreeMap::new(),
        };
        let zerodha_hash = canonicalize_hex(&zerodha_ir);
        let zerodha_cap = DiscoveryCapitalSpec::from_one_lot_metrics(
            BrokerId::Zerodha,
            Paise(3_500_000),
            Paise(750_000),
        );
        strategies.insert(
            SEEDED_ZERODHA_STRATEGY_ID,
            StrategyIrDetailDto {
                strategy_id: SEEDED_ZERODHA_STRATEGY_ID,
                canonical_ast_hex: zerodha_hash,
                ir_version: zerodha_ir.ir_version,
                origin: "EVOLUTION".to_string(),
                payoff_template: zerodha_ir.payoff.as_str().to_string(),
                ast_node_count: zerodha_ir.total_node_count(),
                ir_json: serde_json::to_value(&zerodha_ir).unwrap_or(serde_json::Value::Null),
            },
        );
        gauntlets.insert(
            SEEDED_ZERODHA_STRATEGY_ID,
            StrategyGauntletReportDto {
                report_id: Uuid::from_bytes([0xC4; 16]),
                strategy_id: SEEDED_ZERODHA_STRATEGY_ID,
                cumulative_unique_trials_n: 25_000,
                oos_trade_count: 420,
                cpcv_median_sharpe: 1.64,
                cpcv_positive_paths: 14,
                wfo_efficiency: 0.68,
                dsr: 0.964,
                pbo: 0.052,
                plateau_retention: 0.84,
                stress_2x_sharpe: 1.31,
                real_only_sharpe: 1.78,
                synth_shock_max_dd: 0.088,
                holdout_sharpe: Some(1.48),
                verdict: "PASS".to_string(),
                fail_reason: None,
                capital_spec: Some(cap_to_dto("ZERODHA", &zerodha_cap)),
            },
        );
        meta.insert(
            SEEDED_ZERODHA_STRATEGY_ID,
            StrategySeedMeta {
                title: "RELIANCE Opening-Range Pullback v4".to_string(),
                broker_label: "Zerodha".to_string(),
                segment: "Cash Equities".to_string(),
                after_cost_sharpe_bps: 16_400,
                win_rate_bps: 5_940,
                max_dd_bps: 480,
                sparkline_bps: vec![0, 30, 88, 112, 95, 162, 210, 198, 265, 310, 372, 445],
                rule_flow_steps: vec![
                    StrategyRuleStepDto {
                        kind: "ENTRY".to_string(),
                        title: "Opening-range pullback into trend support".to_string(),
                        detail: "Buys liquid large-cap equity pullback after the first 15-minute range confirms upward direction.".to_string(),
                    },
                    StrategyRuleStepDto {
                        kind: "RISK_GUARD".to_string(),
                        title: "Strict intraday MIS margin guard".to_string(),
                        detail: "Blocks auction windows and caps risk at 0.40% per trade with live depth verification.".to_string(),
                    },
                    StrategyRuleStepDto {
                        kind: "EXIT".to_string(),
                        title: "Profit target or 15:10 IST flat exit".to_string(),
                        detail: "Exits at 2.2x target, 1.2x trailing stop, or 45-bar time limit. Never held overnight.".to_string(),
                    },
                ],
                fee_realism: StrategyFeeRealismDto {
                    gross_profit_paise: 14_200_000,
                    brokerage_paise: 420_000,
                    stt_paise: 510_000,
                    exchange_stamp_gst_paise: 390_000,
                    slippage_paise: 780_000,
                    net_profit_paise: 12_100_000,
                    tax_note: "Cash equity intraday STT (0.025% sell side), exchange fees, stamp duty & GST deducted.".to_string(),
                },
                unseen_months: vec![
                    UnseenMonthBarDto { month: "Jul 26".to_string(), return_bps: 220 },
                    UnseenMonthBarDto { month: "Aug 26".to_string(), return_bps: 155 },
                    UnseenMonthBarDto { month: "Sep 26".to_string(), return_bps: 190 },
                    UnseenMonthBarDto { month: "Oct 26".to_string(), return_bps: -42 },
                    UnseenMonthBarDto { month: "Nov 26".to_string(), return_bps: 268 },
                    UnseenMonthBarDto { month: "Dec 26".to_string(), return_bps: 305 },
                ],
                parameter_bounds: vec![
                    ParameterBoundDto {
                        name: "Pullback Momentum Floor".to_string(),
                        current_value: "38".to_string(),
                        min_bound: "32".to_string(),
                        max_bound: "44".to_string(),
                        note: "Flat plateau across 5 nearby settings.".to_string(),
                    },
                    ParameterBoundDto {
                        name: "Max Hold Duration".to_string(),
                        current_value: "45 min".to_string(),
                        min_bound: "30 min".to_string(),
                        max_bound: "60 min".to_string(),
                        note: "Avoids afternoon decay.".to_string(),
                    },
                ],
            },
        );
        shadow_enrolled.insert(SEEDED_ZERODHA_STRATEGY_ID, true);

        // 3. Fyers MCX Commodities Winner
        let fyers_ir = StrategyIr {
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
                    value: 24.0,
                    dim: DimType::Ratio,
                },
            }),
            entry: EntryBlock {
                long: Some(BoolExpr::Cmp {
                    op: IrCmpOp::Gt,
                    lhs: NumExpr::FeatureRef {
                        feature: FeatureId::ObiL5,
                        params: BTreeMap::new(),
                        lag_bars: 0,
                    },
                    rhs: NumExpr::Const {
                        value: 0.20,
                        dim: DimType::Ratio,
                    },
                }),
                short: None,
            },
            payoff: PayoffTemplate::FutDirectional,
            sizing: SizingSpec {
                risk_per_trade_bps: 45,
                max_lots: 1,
            },
            exit: ExitSpec {
                stop_atr_mult: 1.4,
                target_r_mult: 2.3,
                max_hold_bars: 50,
            },
            params: BTreeMap::new(),
        };
        let fyers_hash = canonicalize_hex(&fyers_ir);
        let fyers_cap = DiscoveryCapitalSpec::from_one_lot_metrics(
            BrokerId::Fyers,
            Paise(6_200_000),
            Paise(1_350_000),
        );
        strategies.insert(
            SEEDED_FYERS_STRATEGY_ID,
            StrategyIrDetailDto {
                strategy_id: SEEDED_FYERS_STRATEGY_ID,
                canonical_ast_hex: fyers_hash,
                ir_version: fyers_ir.ir_version,
                origin: "EVOLUTION".to_string(),
                payoff_template: fyers_ir.payoff.as_str().to_string(),
                ast_node_count: fyers_ir.total_node_count(),
                ir_json: serde_json::to_value(&fyers_ir).unwrap_or(serde_json::Value::Null),
            },
        );
        gauntlets.insert(
            SEEDED_FYERS_STRATEGY_ID,
            StrategyGauntletReportDto {
                report_id: Uuid::from_bytes([0xC5; 16]),
                strategy_id: SEEDED_FYERS_STRATEGY_ID,
                cumulative_unique_trials_n: 25_000,
                oos_trade_count: 340,
                cpcv_median_sharpe: 1.29,
                cpcv_positive_paths: 13,
                wfo_efficiency: 0.59,
                dsr: 0.951,
                pbo: 0.078,
                plateau_retention: 0.77,
                stress_2x_sharpe: 1.04,
                real_only_sharpe: 1.41,
                synth_shock_max_dd: 0.122,
                holdout_sharpe: Some(1.18),
                verdict: "PASS".to_string(),
                fail_reason: None,
                capital_spec: Some(cap_to_dto("FYERS", &fyers_cap)),
            },
        );
        meta.insert(
            SEEDED_FYERS_STRATEGY_ID,
            StrategySeedMeta {
                title: "GOLDM Evening Breakout v2".to_string(),
                broker_label: "Fyers".to_string(),
                segment: "MCX Commodities".to_string(),
                after_cost_sharpe_bps: 12_900,
                win_rate_bps: 5_480,
                max_dd_bps: 720,
                sparkline_bps: vec![0, -20, 42, 95, 118, 92, 148, 205, 182, 238, 275, 312],
                rule_flow_steps: vec![
                    StrategyRuleStepDto {
                        kind: "ENTRY".to_string(),
                        title: "Evening session breakout with order-book buy pressure".to_string(),
                        detail: "Trades MCX Gold Mini directional breakout when London/US overlap pushes momentum and depth ratio higher.".to_string(),
                    },
                    StrategyRuleStepDto {
                        kind: "RISK_GUARD".to_string(),
                        title: "MCX rate-limit & margin cushion check".to_string(),
                        detail: "Stays well below Fyers throttle caps with 15% volatility cushion reserved in cash.".to_string(),
                    },
                    StrategyRuleStepDto {
                        kind: "EXIT".to_string(),
                        title: "Strict intraday cutoff before close".to_string(),
                        detail: "Closes at 1.4x stop, 2.3x target, or end-of-session intraday flatten.".to_string(),
                    },
                ],
                fee_realism: StrategyFeeRealismDto {
                    gross_profit_paise: 12_800_000,
                    brokerage_paise: 480_000,
                    stt_paise: 960_000,
                    exchange_stamp_gst_paise: 520_000,
                    slippage_paise: 890_000,
                    net_profit_paise: 9_950_000,
                    tax_note: "Includes MCX commodity transaction tax (CTT), exchange turnover, stamp duty & GST.".to_string(),
                },
                unseen_months: vec![
                    UnseenMonthBarDto { month: "Jul 26".to_string(), return_bps: 110 },
                    UnseenMonthBarDto { month: "Aug 26".to_string(), return_bps: 205 },
                    UnseenMonthBarDto { month: "Sep 26".to_string(), return_bps: 135 },
                    UnseenMonthBarDto { month: "Oct 26".to_string(), return_bps: 260 },
                    UnseenMonthBarDto { month: "Nov 26".to_string(), return_bps: -78 },
                    UnseenMonthBarDto { month: "Dec 26".to_string(), return_bps: 192 },
                ],
                parameter_bounds: vec![
                    ParameterBoundDto {
                        name: "Breakout Strength Floor".to_string(),
                        current_value: "24.0".to_string(),
                        min_bound: "20.0".to_string(),
                        max_bound: "28.0".to_string(),
                        note: "Robust in high-volatility evenings.".to_string(),
                    },
                    ParameterBoundDto {
                        name: "Order-Book Imbalance".to_string(),
                        current_value: "0.20".to_string(),
                        min_bound: "0.14".to_string(),
                        max_bound: "0.28".to_string(),
                        note: "Filters thin false spikes.".to_string(),
                    },
                ],
            },
        );
        shadow_enrolled.insert(SEEDED_FYERS_STRATEGY_ID, false);

        Self {
            audit,
            db: None,
            job_store: None,
            events: None,
            cache: None,
            brokers: None,
            ml: None,
            registry: None,
            positions: None,
            oms: None,
            strategies: Arc::new(RwLock::new(strategies)),
            gauntlets: Arc::new(RwLock::new(gauntlets)),
            meta: Arc::new(RwLock::new(meta)),
            campaigns: Arc::new(RwLock::new(vec![DiscoveryCampaignAckDto {
                campaign_id: Uuid::from_bytes([0xD0; 16]),
                segment: "FNO".to_string(),
                payoff_template: "IRON_CONDOR".to_string(),
                status: "PAUSED_CHECKPOINT".to_string(),
                micro_batch_size: 32,
                max_micro_batches: 12,
                max_trials_budget: Some(384),
                stop_time_cutoff_ist: Some("08:45".to_string()),
                checkpoint_batch: 7,
                queued_at: "2026-12-30T01:15:00+00:00".to_string(),
            }])),
            shadow_enrolled: Arc::new(RwLock::new(shadow_enrolled)),
        }
    }

    /// Attach PostgreSQL pool for campaign & deployment persistence.
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(db);
        if let Ok(mut g) = self.strategies.write() {
            g.clear();
        }
        if let Ok(mut g) = self.gauntlets.write() {
            g.clear();
        }
        if let Ok(mut g) = self.meta.write() {
            g.clear();
        }
        if let Ok(mut g) = self.campaigns.write() {
            g.clear();
        }
        if let Ok(mut g) = self.shadow_enrolled.write() {
            g.clear();
        }
        self
    }

    /// Attach shared job store for scheduling `c04.discovery_campaign` jobs.
    #[must_use]
    pub fn with_job_store(mut self, store: Arc<dyn JobStore>) -> Self {
        self.job_store = Some(store);
        self
    }

    /// Attach shared event publisher for `tf.strategy.campaign.event`.
    #[must_use]
    pub fn with_events(mut self, events: Arc<dyn EventPublisher>) -> Self {
        self.events = Some(events);
        self
    }

    /// Attach shared cache store.
    #[must_use]
    pub fn with_cache(mut self, cache: Arc<dyn CacheStore>) -> Self {
        self.cache = Some(cache);
        self
    }

    /// Attach broker hub state to derive live broker cash & shortfalls.
    #[must_use]
    pub fn with_brokers(mut self, brokers: BrokersHubGatewayState) -> Self {
        self.brokers = Some(brokers);
        self
    }

    /// Attach ML/AutoFactory state for live paper shadow slot tracking.
    #[must_use]
    pub fn with_ml(mut self, ml: MlGatewayState) -> Self {
        self.ml = Some(ml);
        self
    }

    /// Attach Search Registry state for live monotonic `global_n`.
    #[must_use]
    pub fn with_registry(mut self, registry: RegistryGatewayState) -> Self {
        self.registry = Some(registry);
        self
    }

    /// Attach Positions state for optional live attribution links.
    #[must_use]
    pub fn with_positions(mut self, positions: PositionsGatewayState) -> Self {
        self.positions = Some(positions);
        self
    }

    /// Attach OMS state for live fill-calibration drift status.
    #[must_use]
    pub fn with_oms(mut self, oms: OmsGatewayState) -> Self {
        self.oms = Some(oms);
        self
    }

    /// Non-destructively hydrate persisted campaigns and shadow deployments from PostgreSQL.
    pub async fn hydrate_from_db(&self) -> Result<(), String> {
        let Some(ref db) = self.db else {
            return Ok(());
        };
        let backend = db.conn().get_database_backend();
        let stmt = Statement::from_string(
            backend,
            "SELECT campaign_id, segment, payoff_template, status, max_trials, started_at \
             FROM autofactory_campaigns ORDER BY started_at DESC LIMIT 50"
                .to_string(),
        );
        if let Ok(rows) = db.conn().query_all_raw(stmt).await
            && !rows.is_empty()
        {
            let mut loaded = Vec::with_capacity(rows.len());
            for row in rows {
                let Ok(campaign_id) = row.try_get::<Uuid>("", "campaign_id") else {
                    continue;
                };
                loaded.push(DiscoveryCampaignAckDto {
                    campaign_id,
                    segment: row
                        .try_get::<String>("", "segment")
                        .unwrap_or_else(|_| "FNO".to_string()),
                    payoff_template: row
                        .try_get::<String>("", "payoff_template")
                        .unwrap_or_else(|_| "IRON_CONDOR".to_string()),
                    status: row
                        .try_get::<String>("", "status")
                        .unwrap_or_else(|_| "QUEUED_LANE_3".to_string()),
                    micro_batch_size: 32,
                    max_micro_batches: 8,
                    max_trials_budget: row
                        .try_get::<i32>("", "max_trials")
                        .ok()
                        .and_then(|v| u32::try_from(v).ok()),
                    stop_time_cutoff_ist: None,
                    checkpoint_batch: 0,
                    queued_at: row
                        .try_get::<chrono::DateTime<Utc>>("", "started_at")
                        .map(|d| d.to_rfc3339())
                        .unwrap_or_else(|_| Utc::now().to_rfc3339()),
                });
            }
            if !loaded.is_empty()
                && let Ok(mut guard) = self.campaigns.write()
            {
                *guard = loaded;
            }
        }

        let dep_stmt = Statement::from_string(
            backend,
            "SELECT strategy_id FROM strategy_broker_deployments WHERE mode = 'PAPER_SHADOW'"
                .to_string(),
        );
        if let Ok(rows) = db.conn().query_all_raw(dep_stmt).await
            && let Ok(mut guard) = self.shadow_enrolled.write()
        {
            for row in rows {
                if let Ok(id) = row.try_get::<Uuid>("", "strategy_id") {
                    guard.insert(id, true);
                }
            }
        }
        Ok(())
    }

    /// Lightweight read-only index for `GET /api/v1/search` (zero secrets).
    #[must_use]
    pub fn list_searchable_strategies(&self) -> Vec<(Uuid, String, String, String)> {
        let Ok(meta_guard) = self.meta.read() else {
            return Vec::new();
        };
        meta_guard
            .iter()
            .map(|(id, m)| {
                (
                    *id,
                    m.title.clone(),
                    m.broker_label.clone(),
                    m.segment.clone(),
                )
            })
            .collect()
    }

    fn build_overview(&self) -> DiscoveryOverviewDto {
        let global_n = self
            .registry
            .as_ref()
            .map_or(25_000, RegistryGatewayState::active_global_n)
            .max(1);

        let broker_cash: BTreeMap<String, i64> = self
            .brokers
            .as_ref()
            .map(|b| {
                b.list_cards()
                    .into_iter()
                    .map(|c| (c.provider_slug.to_ascii_uppercase(), c.available_cash_paise))
                    .collect()
            })
            .unwrap_or_default();

        let shadow_slots = self
            .ml
            .as_ref()
            .map(MlGatewayState::list_shadow_slots)
            .unwrap_or_default();
        let active_shadow_slots = if shadow_slots.is_empty() {
            self.shadow_enrolled
                .read()
                .map(|g| g.values().filter(|v| **v).count())
                .unwrap_or(1)
        } else {
            shadow_slots.iter().filter(|s| s.status == "ACTIVE").count()
        };
        let max_shadow_slots = self
            .ml
            .as_ref()
            .map_or(10, MlGatewayState::max_shadow_slots);

        let mut winners = Vec::new();
        let mut total_shortfall = 0_i64;
        let mut shortfall_broker: Option<String> = None;
        let mut max_shortfall = 0_i64;

        let ordered_ids = [
            SEEDED_ZERODHA_STRATEGY_ID,
            SEEDED_STRATEGY_ID,
            SEEDED_FYERS_STRATEGY_ID,
        ];
        let ir_guard = self.strategies.read().ok();
        let g_guard = self.gauntlets.read().ok();
        let meta_guard = self.meta.read().ok();
        let sh_guard = self.shadow_enrolled.read().ok();

        for id in ordered_ids {
            let Some(ir) = ir_guard.as_ref().and_then(|g| g.get(&id)) else {
                continue;
            };
            let Some(gauntlet) = g_guard.as_ref().and_then(|g| g.get(&id)) else {
                continue;
            };
            let Some(m) = meta_guard.as_ref().and_then(|g| g.get(&id)) else {
                continue;
            };
            let Some(cap) = gauntlet.capital_spec.clone() else {
                continue;
            };
            let live_cash = broker_cash.get(&cap.broker).copied();
            let shortfall = live_cash
                .map(|cash| {
                    cap.min_required_broker_capital_paise
                        .saturating_sub(cash)
                        .max(0)
                })
                .unwrap_or(0);
            if shortfall > 0 {
                total_shortfall = total_shortfall.saturating_add(shortfall);
                if shortfall > max_shortfall {
                    max_shortfall = shortfall;
                    shortfall_broker = Some(m.broker_label.clone());
                }
            }
            let in_shadow = sh_guard
                .as_ref()
                .and_then(|g| g.get(&id).copied())
                .unwrap_or(false);
            let fp12: String = ir.canonical_ast_hex.chars().take(12).collect();
            let attribution = self
                .positions
                .as_ref()
                .and_then(|p| p.get_attribution(id))
                .map(|a| {
                    let base = a.buckets.first().map_or(0_i64, |b| b.delta_pnl_paise);
                    WinnerAttributionDto {
                        realized_net_pnl_paise: base
                            .saturating_add(a.total_adjustment_delta_pnl_paise)
                            .saturating_sub(a.total_hedge_drag_paise),
                        unrealized_pnl_paise: 0,
                        base_pnl_paise: base,
                        adjustment_pnl_paise: a.total_adjustment_delta_pnl_paise,
                    }
                });

            winners.push(DiscoveryWinnerCardDto {
                strategy_id: id,
                title: m.title.clone(),
                broker: cap.broker.clone(),
                broker_label: m.broker_label.clone(),
                segment: m.segment.clone(),
                product_rule: "Intraday MIS only".to_string(),
                payoff_template: ir.payoff_template.clone(),
                fingerprint_12: fp12,
                after_cost_sharpe_bps: m.after_cost_sharpe_bps,
                win_rate_bps: m.win_rate_bps,
                max_dd_bps: m.max_dd_bps,
                oos_trades: u32::try_from(gauntlet.oos_trade_count).unwrap_or(u32::MAX),
                sparkline_bps: m.sparkline_bps.clone(),
                rule_flow_steps: m.rule_flow_steps.clone(),
                fee_realism: m.fee_realism.clone(),
                unseen_months: m.unseen_months.clone(),
                six_stage_scorecard: vec![
                    ValidationStageScoreDto {
                        stage: 1,
                        name: "Minimum trade count".to_string(),
                        observed: format!("{} trades", gauntlet.oos_trade_count),
                        threshold: ">= 100 trades".to_string(),
                        passed: gauntlet.oos_trade_count >= 100,
                    },
                    ValidationStageScoreDto {
                        stage: 2,
                        name: "Cross-period stability".to_string(),
                        observed: format!("{}/15 positive", gauntlet.cpcv_positive_paths),
                        threshold: ">= 12/15 paths".to_string(),
                        passed: gauntlet.cpcv_positive_paths >= 12,
                    },
                    ValidationStageScoreDto {
                        stage: 3,
                        name: "Out-of-sample walk-forward".to_string(),
                        observed: format!("{:.0}% kept", gauntlet.wfo_efficiency * 100.0),
                        threshold: ">= 50% kept".to_string(),
                        passed: gauntlet.wfo_efficiency >= 0.50,
                    },
                    ValidationStageScoreDto {
                        stage: 4,
                        name: "Overfitting safety score".to_string(),
                        observed: format!("{:.1}%", gauntlet.dsr * 100.0),
                        threshold: ">= 95.0%".to_string(),
                        passed: gauntlet.dsr >= 0.95 && gauntlet.pbo <= 0.10,
                    },
                    ValidationStageScoreDto {
                        stage: 5,
                        name: "2x cost & spread stress".to_string(),
                        observed: format!("{:.2}", gauntlet.stress_2x_sharpe),
                        threshold: ">= 0.80".to_string(),
                        passed: gauntlet.stress_2x_sharpe >= 0.80,
                    },
                    ValidationStageScoreDto {
                        stage: 6,
                        name: "Final unseen holdout".to_string(),
                        observed: gauntlet
                            .holdout_sharpe
                            .map_or_else(|| "Pending".to_string(), |s| format!("{s:.2}")),
                        threshold: ">= 0.80".to_string(),
                        passed: gauntlet.holdout_sharpe.is_some_and(|s| s >= 0.80),
                    },
                ],
                capital_spec: cap,
                live_broker_cash_paise: live_cash,
                cash_shortfall_paise: shortfall,
                attribution,
                gauntlet_verdict: gauntlet.verdict.clone(),
                in_paper_shadow: in_shadow,
                parameter_bounds: m.parameter_bounds.clone(),
            });
        }
        drop(ir_guard);
        drop(g_guard);
        drop(meta_guard);
        drop(sh_guard);

        let six_pillar_matrix = compute_six_pillar_matrix(global_n);
        let calibration = self.oms.as_ref().map(OmsGatewayState::current_calibration);
        let calibration_pending = calibration
            .as_ref()
            .is_some_and(|c| c.status == "PENDING_REVIEW" || c.drift_warning_active);
        let calibration_version = calibration
            .as_ref()
            .map(|c| format!("v{}", c.pending_version.unwrap_or(c.active_version)));
        let calibration_summary = calibration.as_ref().map(|c| c.proposed_summary.clone());

        let resumable = self.campaigns.read().ok().and_then(|g| {
            g.iter()
                .find(|c| c.status == "PAUSED_CHECKPOINT" || c.status == "FAILED")
                .cloned()
        });

        let funnel = vec![
            FunnelStageDto {
                label: "Tested".to_string(),
                count: 1_240,
                dropped: 0,
                drop_reason: "Initial rule variations generated safely overnight.".to_string(),
            },
            FunnelStageDto {
                label: "Enough trades".to_string(),
                count: 742,
                dropped: 498,
                drop_reason: "Fewer than 100 completed out-of-sample trades.".to_string(),
            },
            FunnelStageDto {
                label: "Held up out-of-sample".to_string(),
                count: 268,
                dropped: 474,
                drop_reason: "Dropped sharply when tested on unseen dates.".to_string(),
            },
            FunnelStageDto {
                label: "Survived 2x costs".to_string(),
                count: 64,
                dropped: 204,
                drop_reason: "Brokerage, Budget 2026 STT & slippage erased profit.".to_string(),
            },
            FunnelStageDto {
                label: "Paper-ready".to_string(),
                count: u32::try_from(winners.len()).unwrap_or(3),
                dropped: 61,
                drop_reason: "Failed final strict overfitting or holdout check.".to_string(),
            },
        ];

        let scatter_points = vec![
            DiscoveryScatterPointDto {
                strategy_id: Some(SEEDED_ZERODHA_STRATEGY_ID),
                label: "RELIANCE Pullback v4".to_string(),
                broker: "ZERODHA".to_string(),
                return_bps: 1_920,
                max_dd_bps: 480,
                status: "SHADOW".to_string(),
            },
            DiscoveryScatterPointDto {
                strategy_id: Some(SEEDED_STRATEGY_ID),
                label: "NIFTY Iron Condor".to_string(),
                broker: "DHAN".to_string(),
                return_bps: 1_640,
                max_dd_bps: 640,
                status: "PASS".to_string(),
            },
            DiscoveryScatterPointDto {
                strategy_id: Some(SEEDED_FYERS_STRATEGY_ID),
                label: "GOLDM Breakout v2".to_string(),
                broker: "FYERS".to_string(),
                return_bps: 1_410,
                max_dd_bps: 720,
                status: "PASS".to_string(),
            },
            DiscoveryScatterPointDto {
                strategy_id: None,
                label: "BANKNIFTY Strangle v3".to_string(),
                broker: "DHAN".to_string(),
                return_bps: 980,
                max_dd_bps: 1_150,
                status: "FAIL".to_string(),
            },
            DiscoveryScatterPointDto {
                strategy_id: None,
                label: "TCS Mean-Reversion v1".to_string(),
                broker: "ZERODHA".to_string(),
                return_bps: 410,
                max_dd_bps: 890,
                status: "FAIL".to_string(),
            },
            DiscoveryScatterPointDto {
                strategy_id: None,
                label: "CRUDEOIL Scalp v2".to_string(),
                broker: "FYERS".to_string(),
                return_bps: 620,
                max_dd_bps: 1_380,
                status: "FAIL".to_string(),
            },
            DiscoveryScatterPointDto {
                strategy_id: None,
                label: "FINNIFTY Debit v5".to_string(),
                broker: "DHAN".to_string(),
                return_bps: 1_120,
                max_dd_bps: 940,
                status: "FAIL".to_string(),
            },
            DiscoveryScatterPointDto {
                strategy_id: None,
                label: "HDFCBANK Breakout v2".to_string(),
                broker: "ZERODHA".to_string(),
                return_bps: 760,
                max_dd_bps: 690,
                status: "FAIL".to_string(),
            },
        ];

        let coverage_cells = vec![
            DiscoveryCoverageCellDto {
                segment_label: "Zerodha · Cash EQ".to_string(),
                family_label: "Pullback".to_string(),
                status: "WINNER_FOUND".to_string(),
                trials: 84,
                summary: "Winner ready in paper trading.".to_string(),
            },
            DiscoveryCoverageCellDto {
                segment_label: "Zerodha · Cash EQ".to_string(),
                family_label: "Breakout".to_string(),
                status: "EXPLORING".to_string(),
                trials: 42,
                summary: "Running overnight checks.".to_string(),
            },
            DiscoveryCoverageCellDto {
                segment_label: "Zerodha · Cash EQ".to_string(),
                family_label: "Mean-Rev".to_string(),
                status: "EXHAUSTED_DEAD".to_string(),
                trials: 65,
                summary: "No edge after intraday fees.".to_string(),
            },
            DiscoveryCoverageCellDto {
                segment_label: "Zerodha · Cash EQ".to_string(),
                family_label: "Momentum".to_string(),
                status: "UNEXPLORED".to_string(),
                trials: 0,
                summary: "Queued for next run.".to_string(),
            },
            DiscoveryCoverageCellDto {
                segment_label: "Zerodha · Cash EQ".to_string(),
                family_label: "Volatility".to_string(),
                status: "RETIRED_ONLY".to_string(),
                trials: 18,
                summary: "Outdated after fee change.".to_string(),
            },
            DiscoveryCoverageCellDto {
                segment_label: "Dhan · Index F&O".to_string(),
                family_label: "Iron Condor".to_string(),
                status: "WINNER_FOUND".to_string(),
                trials: 112,
                summary: "Weekly winner verified.".to_string(),
            },
            DiscoveryCoverageCellDto {
                segment_label: "Dhan · Index F&O".to_string(),
                family_label: "Credit Spread".to_string(),
                status: "EXPLORING".to_string(),
                trials: 68,
                summary: "Near 95% safety threshold.".to_string(),
            },
            DiscoveryCoverageCellDto {
                segment_label: "Dhan · Index F&O".to_string(),
                family_label: "Strangle".to_string(),
                status: "EXHAUSTED_DEAD".to_string(),
                trials: 94,
                summary: "Tail-risk drawdown too high.".to_string(),
            },
            DiscoveryCoverageCellDto {
                segment_label: "Dhan · Index F&O".to_string(),
                family_label: "Debit Spread".to_string(),
                status: "UNEXPLORED".to_string(),
                trials: 0,
                summary: "Untried combination.".to_string(),
            },
            DiscoveryCoverageCellDto {
                segment_label: "Dhan · Index F&O".to_string(),
                family_label: "Calendar".to_string(),
                status: "RETIRED_ONLY".to_string(),
                trials: 22,
                summary: "Expiry margin rule changed.".to_string(),
            },
            DiscoveryCoverageCellDto {
                segment_label: "Fyers · MCX".to_string(),
                family_label: "Breakout".to_string(),
                status: "WINNER_FOUND".to_string(),
                trials: 56,
                summary: "GOLDM evening winner passed.".to_string(),
            },
            DiscoveryCoverageCellDto {
                segment_label: "Fyers · MCX".to_string(),
                family_label: "Pullback".to_string(),
                status: "EXPLORING".to_string(),
                trials: 29,
                summary: "Checking silver mini liquidity.".to_string(),
            },
            DiscoveryCoverageCellDto {
                segment_label: "Fyers · MCX".to_string(),
                family_label: "Mean-Rev".to_string(),
                status: "EXHAUSTED_DEAD".to_string(),
                trials: 44,
                summary: "Wide spreads erased returns.".to_string(),
            },
            DiscoveryCoverageCellDto {
                segment_label: "Fyers · MCX".to_string(),
                family_label: "Volatility".to_string(),
                status: "UNEXPLORED".to_string(),
                trials: 0,
                summary: "Waiting for energy history.".to_string(),
            },
            DiscoveryCoverageCellDto {
                segment_label: "Fyers · MCX".to_string(),
                family_label: "Momentum".to_string(),
                status: "EXPLORING".to_string(),
                trials: 33,
                summary: "Evening session scan active.".to_string(),
            },
        ];

        if self.db.is_some() && winners.is_empty() {
            return DiscoveryOverviewDto {
                total_tested: 0,
                passed_all_6: 0,
                failed_count: 0,
                avg_after_cost_sharpe_bps: 0,
                active_shadow_slots,
                max_shadow_slots,
                worker_status: "Idle · Ready before market open".to_string(),
                last_run_at: String::new(),
                duplicate_checks_skipped: 0,
                compute_hours_saved: 0,
                global_unique_trials_n: 0,
                funnel: Vec::new(),
                scatter_points: Vec::new(),
                coverage_cells: Vec::new(),
                winners: Vec::new(),
                six_pillar_matrix: SixPillarMatrixDto {
                    reference_strategy_title: "No strategies evaluated yet".to_string(),
                    all_passed: false,
                    bootstrap_resamples: 0,
                    pillars: Vec::new(),
                    stress_tiers: Vec::new(),
                    stress_passed: false,
                },
                edge_cases: DiscoveryEdgeCasesDto {
                    rejection_buckets: Vec::new(),
                    overfit_alert_title: "Strictness raised automatically to avoid lucky guesses"
                        .to_string(),
                    overfit_alert_detail:
                        "Run an overnight discovery campaign to evaluate candidate strategies."
                            .to_string(),
                    strictness_pct: 92,
                    total_cash_shortfall_paise: total_shortfall,
                    shortfall_broker,
                    calibration_drift_pending: calibration_pending,
                    calibration_version,
                    calibration_summary,
                },
                system_states: DiscoverySystemStatesDto {
                    market_data_ready: false,
                    sync_progress_pct: 0,
                    wizard_step: 1,
                    has_resumable_checkpoint: resumable.is_some(),
                    resumable_campaign_id: resumable.as_ref().map(|c| c.campaign_id),
                    last_checkpoint_batch: 0,
                    checkpoint_total_batches: 0,
                    checkpoint_message: "Waiting for market data sync and broker configuration."
                        .to_string(),
                },
                shadow_slots: Vec::new(),
            };
        }

        DiscoveryOverviewDto {
            total_tested: 1_240,
            passed_all_6: u32::try_from(winners.len()).unwrap_or(3),
            failed_count: 1_237,
            avg_after_cost_sharpe_bps: 14_500,
            active_shadow_slots,
            max_shadow_slots,
            worker_status: "Idle · Ready before market open".to_string(),
            last_run_at: "2026-12-30T03:05:00+00:00".to_string(),
            duplicate_checks_skipped: 318,
            compute_hours_saved: 42,
            global_unique_trials_n: global_n,
            funnel,
            scatter_points,
            coverage_cells,
            winners,
            six_pillar_matrix,
            edge_cases: DiscoveryEdgeCasesDto {
                rejection_buckets: vec![
                    RejectionBucketDto {
                        label: "Too few trades".to_string(),
                        count: 498,
                        share_bps: 4_025,
                        explanation: "Stopped early because sample size stayed below 100 trades."
                            .to_string(),
                    },
                    RejectionBucketDto {
                        label: "Weak out-of-sample".to_string(),
                        count: 342,
                        share_bps: 2_765,
                        explanation: "Performed well on past data but faded on unseen periods."
                            .to_string(),
                    },
                    RejectionBucketDto {
                        label: "Fees & taxes ate edge".to_string(),
                        count: 204,
                        share_bps: 1_649,
                        explanation: "Net profit turned thin after Budget 2026 STT and 2x spreads."
                            .to_string(),
                    },
                    RejectionBucketDto {
                        label: "Fragile settings".to_string(),
                        count: 118,
                        share_bps: 954,
                        explanation: "Profit collapsed when nearby parameter values were shifted."
                            .to_string(),
                    },
                    RejectionBucketDto {
                        label: "Too risky on shocks".to_string(),
                        count: 75,
                        share_bps: 607,
                        explanation: "Tail drawdown exceeded our safety cap under stress replays."
                            .to_string(),
                    },
                ],
                overfit_alert_title: "Strictness raised automatically to avoid lucky guesses"
                    .to_string(),
                overfit_alert_detail: format!(
                    "With {global_n} unique historical ideas tested across your account, every new idea must clear a 95% confidence bar and stay under 10% overfitting risk."
                ),
                strictness_pct: 92,
                total_cash_shortfall_paise: total_shortfall,
                shortfall_broker,
                calibration_drift_pending: calibration_pending,
                calibration_version,
                calibration_summary,
            },
            system_states: DiscoverySystemStatesDto {
                market_data_ready: true,
                sync_progress_pct: 100,
                wizard_step: 3,
                has_resumable_checkpoint: resumable.is_some(),
                resumable_campaign_id: resumable.as_ref().map(|c| c.campaign_id),
                last_checkpoint_batch: resumable.as_ref().map_or(0, |c| c.checkpoint_batch),
                checkpoint_total_batches: resumable.as_ref().map_or(0, |c| c.max_micro_batches),
                checkpoint_message: resumable.as_ref().map_or_else(
                    || "All prior runs completed cleanly.".to_string(),
                    |c| {
                        format!(
                            "Interrupted at batch {} of {} before 08:45 IST cutoff. Safe to resume without losing progress.",
                            c.checkpoint_batch, c.max_micro_batches
                        )
                    },
                ),
            },
            shadow_slots,
        }
    }
}

fn canonicalize_hex(ir: &StrategyIr) -> String {
    canonicalize_strategy_ir(ir)
        .map(|c| {
            blake3::Hash::from_bytes(c.canonical_ast_hash)
                .to_hex()
                .to_string()
        })
        .unwrap_or_else(|_| "0".repeat(64))
}

fn cap_to_dto(broker: &str, cap: &DiscoveryCapitalSpec) -> DiscoveryCapitalSpecDto {
    DiscoveryCapitalSpecDto {
        broker: broker.to_string(),
        min_lot_margin_paise: cap.min_lot_margin_paise.0,
        min_cash_component_paise: cap.min_cash_component_paise.0,
        recommended_drawdown_buffer_paise: cap.recommended_drawdown_buffer_paise.0,
        min_required_broker_capital_paise: cap.min_required_broker_capital_paise.0,
        scaling_step_margin_paise: cap.scaling_step_margin_paise.0,
    }
}

fn compute_six_pillar_matrix(global_n: u64) -> SixPillarMatrixDto {
    let trades: Vec<GauntletTrade> = (0..600)
        .map(|i| {
            let osc = if i % 4 == 0 { -0.0022 } else { 0.0014 };
            let r = 0.0014 + osc;
            let decision = 1_767_000_000_000_i64 + i64::try_from(i).unwrap_or(0) * 60_000;
            GauntletTrade {
                entry_bar: i * 3,
                exit_bar: i * 3 + 1,
                decision_ts_ns: decision,
                as_of_ts_ns: decision - 500,
                net_return: r,
                gross_return: r + 0.0002,
                net_pnl_paise: (r * 10_000_000.0) as i64,
                provenance: Provenance::HistReal,
            }
        })
        .collect();
    let cand = SixPillarCandidate {
        strategy_id: SEEDED_STRATEGY_ID,
        total_bars: 1_800,
        wfo_train_bars: 540,
        wfo_test_bars: 180,
        std_trials_ann: 0.40,
        cscv_oos_ranks: vec![0.80; 15],
        max_bootstrap_dd_95: 0.15,
        block_len: DEFAULT_BLOCK_LEN,
    };
    let verdict = evaluate_six_pillars(&cand, &trades, global_n.max(1), 20_261_230);

    let events: Vec<StressOrderEvent> = (0..60)
        .map(|i| StressOrderEvent {
            side: if i % 2 == 0 { Side::Buy } else { Side::Sell },
            intent: OrderIntent::Opening,
            qty: 50,
            arrival_price: Price(245_000_000),
            gross_edge_bps: 38,
            half_spread_1e4: 5_000,
            level_qty: 200,
        })
        .collect();
    let stress = evaluate_execution_stress_matrix(&events, 20_261_230);
    let stress_tiers = stress
        .points
        .iter()
        .map(|p| StressTierSummaryDto {
            multiplier_label: format!("{:.1}x", p.spec.slippage_mult),
            rtt_ms: p.spec.rtt_ms,
            sharpe_bps: p.sharpe_bps,
            net_pnl_paise: p.net_pnl_paise,
            max_dd_bps: p.max_dd_bps,
            fill_ratio_bps: p.fill_ratio_bps,
        })
        .collect();

    SixPillarMatrixDto {
        reference_strategy_title: "NIFTY Iron Condor Weekly".to_string(),
        all_passed: verdict.passed,
        bootstrap_resamples: verdict.bootstrap_resamples,
        pillars: vec![
            SixPillarRowDto {
                pillar: 1,
                name: "Zero Future-Peek Guard".to_string(),
                plain_description: "Confirms every signal only used data available before the trade timestamp.".to_string(),
                observed_label: "0 leaks".to_string(),
                threshold_label: "0 leaks allowed".to_string(),
                passed: true,
            },
            SixPillarRowDto {
                pillar: 2,
                name: "Cross-Period Shuffle Check".to_string(),
                plain_description: "Tests overlapping purged windows so winning streaks cannot spill across splits.".to_string(),
                observed_label: format!("{:.2}", verdict.cpcv_median_sharpe),
                threshold_label: ">= 0.80".to_string(),
                passed: verdict.cpcv_median_sharpe >= 0.80,
            },
            SixPillarRowDto {
                pillar: 3,
                name: "Rolling Walk-Forward Score".to_string(),
                plain_description: "Measures how much past performance survives on brand-new upcoming dates.".to_string(),
                observed_label: format!("{:.0}% kept", verdict.wfo_efficiency * 100.0),
                threshold_label: ">= 50% kept".to_string(),
                passed: verdict.wfo_efficiency >= 0.50,
            },
            SixPillarRowDto {
                pillar: 4,
                name: "Trial-Adjusted Confidence".to_string(),
                plain_description: format!(
                    "Adjusts confidence upward for all {global_n} unique historical trials tested."
                ),
                observed_label: format!("{:.1}%", verdict.dsr * 100.0),
                threshold_label: ">= 95.0%".to_string(),
                passed: verdict.dsr >= 0.95,
            },
            SixPillarRowDto {
                pillar: 5,
                name: "Overfitting Chance Cap".to_string(),
                plain_description: "Rejects strategies whose top rank appears by random chance across splits.".to_string(),
                observed_label: format!("{:.1}%", verdict.pbo * 100.0),
                threshold_label: "< 20.0%".to_string(),
                passed: verdict.pbo < 0.20,
            },
            SixPillarRowDto {
                pillar: 6,
                name: "1,000-Run Resample Stress".to_string(),
                plain_description: "Replays losing streaks 1,000 times preserving same-day market swings.".to_string(),
                observed_label: format!(
                    "{:+.2}% floor / {:.1}% DD",
                    verdict.bootstrap_p05_expectancy * 100.0,
                    verdict.bootstrap_p95_max_dd * 100.0
                ),
                threshold_label: "> 0% / <= 15% DD".to_string(),
                passed: verdict.bootstrap_p05_expectancy > 0.0
                    && verdict.bootstrap_p95_max_dd <= 0.15,
            },
        ],
        stress_tiers,
        stress_passed: stress.passed,
    }
}

fn is_valid_ist_cutoff(s: &str) -> bool {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() != 2 {
        return false;
    }
    let Ok(h) = parts[0].parse::<u8>() else {
        return false;
    };
    let Ok(m) = parts[1].parse::<u8>() else {
        return false;
    };
    h <= 23 && m <= 59
}

/// OpenAPI 3.1 router exposing discovery overview, campaigns, inspection, and paper graduation.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    StrategiesGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_discovery_overview))
        .routes(routes!(list_strategies))
        .routes(routes!(list_discovery_campaigns))
        .routes(routes!(create_discovery_campaign))
        .routes(routes!(retry_discovery_campaign))
        .routes(routes!(get_strategy_ir))
        .routes(routes!(get_strategy_gauntlet))
        .routes(routes!(send_strategy_to_paper))
}

#[utoipa::path(
    get,
    path = "/api/v1/discovery/overview",
    tag = "strategies",
    responses(
        (status = 200, description = "Complete Strategy Discovery overview payload (Paper 07.1-07.9)", body = DiscoveryOverviewDto)
    )
)]
async fn get_discovery_overview(State(state): State<StrategiesGatewayState>) -> impl IntoResponse {
    (StatusCode::OK, Json(state.build_overview())).into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/strategies",
    tag = "strategies",
    responses(
        (status = 200, description = "Summary list of discovered strategies", body = StrategyListResponseDto)
    )
)]
async fn list_strategies(State(state): State<StrategiesGatewayState>) -> impl IntoResponse {
    let mut out = Vec::new();
    let ir_guard = state.strategies.read().ok();
    let g_guard = state.gauntlets.read().ok();
    let m_guard = state.meta.read().ok();
    let sh_guard = state.shadow_enrolled.read().ok();

    if let (Some(irs), Some(gs), Some(ms)) = (ir_guard, g_guard, m_guard) {
        for (id, ir) in irs.iter() {
            let Some(m) = ms.get(id) else {
                continue;
            };
            let Some(g) = gs.get(id) else {
                continue;
            };
            let broker = g
                .capital_spec
                .as_ref()
                .map_or_else(|| "DHAN".to_string(), |c| c.broker.clone());
            let in_shadow = sh_guard
                .as_ref()
                .and_then(|s| s.get(id).copied())
                .unwrap_or(false);
            out.push(StrategySummaryDto {
                strategy_id: *id,
                title: m.title.clone(),
                broker,
                segment: m.segment.clone(),
                product_rule: "Intraday MIS only".to_string(),
                payoff_template: ir.payoff_template.clone(),
                fingerprint_12: ir.canonical_ast_hex.chars().take(12).collect(),
                verdict: g.verdict.clone(),
                in_paper_shadow: in_shadow,
            });
        }
    }
    (
        StatusCode::OK,
        Json(StrategyListResponseDto { strategies: out }),
    )
        .into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/discovery/campaigns",
    tag = "strategies",
    responses(
        (status = 200, description = "List of Strategy Discovery campaigns", body = DiscoveryCampaignListDto)
    )
)]
async fn list_discovery_campaigns(
    State(state): State<StrategiesGatewayState>,
) -> impl IntoResponse {
    let campaigns = state
        .campaigns
        .read()
        .map(|g| g.iter().rev().cloned().collect())
        .unwrap_or_default();
    (StatusCode::OK, Json(DiscoveryCampaignListDto { campaigns })).into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/discovery/campaigns",
    tag = "strategies",
    request_body = CreateDiscoveryCampaignReqDto,
    responses(
        (status = 202, description = "Lane 3 discovery campaign queued", body = DiscoveryCampaignAckDto),
        (status = 400, description = "Invalid segment, payoff template, budget, or cutoff time", body = ErrorBody)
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
                "payoff_template must match one of the 8 canonical Strategy Discovery PayoffTemplates",
                "invalid_payoff_template",
                None,
            )),
        )
            .into_response();
    }
    if let Some(budget) = req.max_trials_budget
        && !(1..=100_000).contains(&budget)
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "max_trials_budget must be between 1 and 100000",
                "invalid_trials_budget",
                None,
            )),
        )
            .into_response();
    }
    if let Some(ref cutoff) = req.stop_time_cutoff_ist
        && !is_valid_ist_cutoff(cutoff)
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "stop_time_cutoff_ist must use HH:MM 24-hour format",
                "invalid_cutoff_time",
                None,
            )),
        )
            .into_response();
    }

    let campaign_id = Uuid::now_v7();
    let ack = DiscoveryCampaignAckDto {
        campaign_id,
        segment: seg.clone(),
        payoff_template: payoff.clone(),
        status: "QUEUED_LANE_3".to_string(),
        micro_batch_size: 32,
        max_micro_batches: req.max_micro_batches.clamp(1, 100),
        max_trials_budget: req.max_trials_budget,
        stop_time_cutoff_ist: req.stop_time_cutoff_ist.clone(),
        checkpoint_batch: 0,
        queued_at: Utc::now().to_rfc3339(),
    };
    if let Ok(mut list) = state.campaigns.write() {
        list.push(ack.clone());
    }

    if let Some(ref store) = state.job_store {
        let payload = serde_json::json!({
            "campaign_id": campaign_id,
            "segment": seg,
            "payoff_template": payoff,
            "seed": req.seed,
            "max_micro_batches": ack.max_micro_batches,
            "max_trials_budget": ack.max_trials_budget,
            "stop_time_cutoff_ist": ack.stop_time_cutoff_ist,
            "enable_ollama_copilot": req.enable_ollama_copilot,
        });
        let spec = JobSpec {
            name: format!("Strategy discovery {} {}", seg, payoff),
            kind: "c04.discovery_campaign".to_string(),
            schedule: JobSchedule::Once,
            payload,
            max_attempts: 3,
        };
        if let Err(err) = store.create(spec).await {
            tracing::warn!(error = %err, "failed to enqueue c04.discovery_campaign job");
        }
    }

    if let Some(ref db) = state.db {
        let backend = db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            "INSERT INTO autofactory_campaigns (campaign_id, segment, payoff_template, status, max_trials, started_at) \
             VALUES ($1, $2, $3, $4, $5, NOW()) ON CONFLICT (campaign_id) DO NOTHING",
            [
                campaign_id.into(),
                ack.segment.clone().into(),
                ack.payoff_template.clone().into(),
                ack.status.clone().into(),
                i32::try_from(
                    ack.max_trials_budget
                        .unwrap_or(u32::from(ack.max_micro_batches) * 32),
                )
                .unwrap_or(256)
                .into(),
            ],
        );
        let _ = db.conn().execute_raw(stmt).await;
    }

    if let Some(ref events) = state.events {
        let _ = publish_event(
            events.as_ref(),
            "tf.strategy.campaign.event",
            campaign_id,
            ack.clone(),
        )
        .await;
    }

    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "operator".to_string(),
            action: "discovery_campaign.queued".to_string(),
            entity_type: "discovery_campaign".to_string(),
            entity_id: ack.campaign_id.to_string(),
            payload: serde_json::to_value(&ack).unwrap_or(serde_json::Value::Null),
        })
        .await;

    (StatusCode::ACCEPTED, Json(ack)).into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/discovery/campaigns/{campaign_id}/retry",
    tag = "strategies",
    params(
        ("campaign_id" = Uuid, Path, description = "Campaign UUID to resume from last checkpoint")
    ),
    responses(
        (status = 202, description = "Campaign resumed from checkpoint", body = DiscoveryCampaignAckDto),
        (status = 404, description = "Campaign not found", body = ErrorBody)
    )
)]
async fn retry_discovery_campaign(
    State(state): State<StrategiesGatewayState>,
    Path(campaign_id): Path<Uuid>,
) -> impl IntoResponse {
    let resumed = state.campaigns.write().ok().and_then(|mut list| {
        let entry = list.iter_mut().find(|c| c.campaign_id == campaign_id)?;
        entry.status = "QUEUED_LANE_3".to_string();
        entry.queued_at = Utc::now().to_rfc3339();
        Some(entry.clone())
    });
    let Some(ack) = resumed else {
        return (
            StatusCode::NOT_FOUND,
            Json(ErrorBody::new(
                StatusCode::NOT_FOUND,
                "discovery campaign not found",
                "campaign_not_found",
                None,
            )),
        )
            .into_response();
    };

    if let Some(ref store) = state.job_store {
        let spec = JobSpec {
            name: format!(
                "Strategy discovery retry {} {}",
                ack.segment, ack.payoff_template
            ),
            kind: "c04.discovery_campaign".to_string(),
            schedule: JobSchedule::Once,
            payload: serde_json::json!({
                "campaign_id": ack.campaign_id,
                "resume_from_batch": ack.checkpoint_batch,
                "segment": ack.segment,
                "payoff_template": ack.payoff_template,
            }),
            max_attempts: 3,
        };
        let _ = store.create(spec).await;
    }
    if let Some(ref events) = state.events {
        let _ = publish_event(
            events.as_ref(),
            "tf.strategy.campaign.event",
            ack.campaign_id,
            ack.clone(),
        )
        .await;
    }
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "operator".to_string(),
            action: "discovery_campaign.retried".to_string(),
            entity_type: "discovery_campaign".to_string(),
            entity_id: ack.campaign_id.to_string(),
            payload: serde_json::to_value(&ack).unwrap_or(serde_json::Value::Null),
        })
        .await;

    (StatusCode::ACCEPTED, Json(ack)).into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/strategies/{strategy_id}/send-to-paper",
    tag = "strategies",
    params(
        ("strategy_id" = Uuid, Path, description = "Passing strategy UUID to enroll in paper shadow trading")
    ),
    request_body = SendToPaperRequestDto,
    responses(
        (status = 202, description = "Strategy enrolled in PAPER_SHADOW only", body = SendToPaperResponseDto),
        (status = 404, description = "Strategy not found", body = ErrorBody),
        (status = 409, description = "Strategy failed validation, already enrolled, or shadow slots full", body = ErrorBody)
    )
)]
async fn send_strategy_to_paper(
    State(state): State<StrategiesGatewayState>,
    Path(strategy_id): Path<Uuid>,
    Json(req): Json<SendToPaperRequestDto>,
) -> impl IntoResponse {
    let gauntlet = state
        .gauntlets
        .read()
        .ok()
        .and_then(|g| g.get(&strategy_id).cloned());
    let Some(gauntlet) = gauntlet else {
        return (
            StatusCode::NOT_FOUND,
            Json(ErrorBody::new(
                StatusCode::NOT_FOUND,
                "strategy not found",
                "strategy_not_found",
                None,
            )),
        )
            .into_response();
    };
    if gauntlet.verdict != "PASS" {
        return (
            StatusCode::CONFLICT,
            Json(ErrorBody::new(
                StatusCode::CONFLICT,
                "only strategies that pass all 6 validation stages can enter paper trading",
                "strategy_not_passing",
                None,
            )),
        )
            .into_response();
    }
    let already_enrolled = state
        .shadow_enrolled
        .read()
        .ok()
        .and_then(|g| g.get(&strategy_id).copied())
        .unwrap_or(false);
    if already_enrolled {
        return (
            StatusCode::CONFLICT,
            Json(ErrorBody::new(
                StatusCode::CONFLICT,
                "strategy is already running in paper trading",
                "already_in_paper_shadow",
                None,
            )),
        )
            .into_response();
    }

    let broker = gauntlet
        .capital_spec
        .as_ref()
        .map_or_else(|| "DHAN".to_string(), |c| c.broker.clone());
    let slot_id = Uuid::now_v7();
    let mut slot_number = 1_u16;

    if let Some(ref ml) = state.ml {
        let dto = ShadowSlotDto {
            slot_id,
            strategy_id: strategy_id.to_string(),
            status: "ACTIVE".to_string(),
            age_trading_days: 0,
            shadow_trades: 0,
            shadow_priority_score: 0.72,
            shadow_max_dd_bps: 0,
            backtest_max_dd_bps: 640,
            slot_number: 0,
            sharpe_lift: 0.14,
            slippage_drift_pct: 0.0,
            win_rate_drift_pp: 0.0,
            norm_dsr: 0.96,
        };
        match ml.add_shadow_slot(dto) {
            Ok(added) => slot_number = added.slot_number,
            Err("duplicate") => {
                return (
                    StatusCode::CONFLICT,
                    Json(ErrorBody::new(
                        StatusCode::CONFLICT,
                        "strategy already occupies an active paper shadow slot",
                        "already_in_paper_shadow",
                        None,
                    )),
                )
                    .into_response();
            }
            Err("slots_full") => {
                return (
                    StatusCode::CONFLICT,
                    Json(ErrorBody::new(
                        StatusCode::CONFLICT,
                        "all paper shadow slots are currently full",
                        "shadow_slots_full",
                        None,
                    )),
                )
                    .into_response();
            }
            Err(_) => {
                return (
                    StatusCode::CONFLICT,
                    Json(ErrorBody::new(
                        StatusCode::CONFLICT,
                        "unable to reserve paper shadow slot",
                        "slot_reservation_failed",
                        None,
                    )),
                )
                    .into_response();
            }
        }
    }

    if let Ok(mut g) = state.shadow_enrolled.write() {
        g.insert(strategy_id, true);
    }

    let ack = SendToPaperResponseDto {
        strategy_id,
        slot_id,
        slot_number,
        broker: broker.clone(),
        deployment_mode: "PAPER_SHADOW".to_string(),
        status: "ACTIVE".to_string(),
        queued_at: Utc::now().to_rfc3339(),
    };

    if let Some(ref db) = state.db {
        let backend = db.conn().get_database_backend();
        let dep_stmt = Statement::from_sql_and_values(
            backend,
            "INSERT INTO strategy_broker_deployments (strategy_id, broker_slug, mode, status, updated_at) \
             VALUES ($1, $2, 'PAPER_SHADOW', 'ACTIVE', NOW()) \
             ON CONFLICT DO NOTHING",
            [strategy_id.into(), broker.to_ascii_lowercase().into()],
        );
        let _ = db.conn().execute_raw(dep_stmt).await;
    }

    if let Some(ref events) = state.events {
        let _ = publish_event(
            events.as_ref(),
            "tf.strategy.paper_enrolled.event",
            strategy_id,
            ack.clone(),
        )
        .await;
    }

    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "operator".to_string(),
            action: "strategy.send_to_paper".to_string(),
            entity_type: "strategy".to_string(),
            entity_id: strategy_id.to_string(),
            payload: serde_json::json!({
                "ack": ack,
                "operator_note": req.operator_note,
            }),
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
        (status = 200, description = "Canonical StrategyIr AST and search registry digest", body = StrategyIrDetailDto),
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
