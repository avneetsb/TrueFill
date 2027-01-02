#![allow(missing_docs)]
//! C22 Dynamic Universe Screener OpenAPI 3.1 REST endpoints (`Paper 12.1`–`12.9`):
//! - `GET  /api/v1/screener/universe`
//! - `GET  /api/v1/screener/scores`
//! - `GET  /api/v1/screener/runs`
//! - `POST /api/v1/screener/runs`
//! - `POST /api/v1/screener/pins` (TOTP step-up + `422 HARD_DISQUALIFIER_NON_OVERRIDABLE`)
//! - `DELETE /api/v1/screener/pins/{key}` (TOTP step-up + `409 ERR_PIN_PROTECTED` / `queue_after_exit`)
//! - `POST /api/v1/screener/exclude` (TOTP-free fail-safe tighten + `409 ERR_PIN_PROTECTED`)
//! - `DELETE /api/v1/screener/exclude/{key}`
//! - `GET  /api/v1/screener/tier-budgets`
//! - `GET  /api/v1/screener/excluded`
//! - `GET  /api/v1/screener/fno-history` (backed by `tf_rules::seeds`)
//! - `PUT  /api/v1/screener/weights` (TOTP step-up + integer sum == 10_000 bps)
//! - `POST /api/v1/screener/swaps/{swap_id}/decide` (TOTP step-up + idempotency)

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

use app_audit::{AuditStore, NewAuditEntry};
use app_auth::AuthPrincipal;
use app_cache::CacheStore;
use app_events::EventPublisher;
use app_http::{ERR_NOT_FOUND, ERR_PIN_PROTECTED, ERR_VALIDATION_FAILED, ErrorBody};
use app_pools::DbPool;
use axum::{
    Extension, Json,
    extract::{FromRef, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tf_core::instrument::InstrumentKey;
use tf_rules::seeds::fo_eligibility_2021_2026::{
    fo_membership_intervals_2021_2026, sebi_fo_thresholds_as_of,
};
use tf_rules::seeds::lot_sizes_2021_2026::lot_size_rules_2021_2026;
use tf_screener::UniverseTier;
use tf_screener::allocator::{
    IncumbentMember, PinReason, SwapPreviewMeta, TierBudget, allocate_universe_tiers,
    compute_weekly_swap_preview, plan_emergency_disk_squeeze,
};
use tf_screener::dag::{SUBJECT_UNIVERSE_UPDATED, VALKEY_ACTIVE_UNIVERSE_KEY};
use tf_screener::scorer::{
    FactorWeightsBps, FourPillarWeightsBps, SevenFactorBps, score_and_rank_candidates,
};
use tokio::sync::RwLock;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::auth::AuthGatewayState;
use crate::screener_pg::ScreenerPgRepo;

/// Error code emitted when attempting to pin a symbol blocked by a hard disqualifier (`EC-C22-11`).
pub const ERR_HARD_DISQUALIFIER_NON_OVERRIDABLE: &str = "HARD_DISQUALIFIER_NON_OVERRIDABLE";

/// Sub-router exposing `/api/v1/screener/*` generically over gateway state `S`.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    ScreenerGatewayState: FromRef<S>,
    AuthGatewayState: FromRef<S>,
    Arc<dyn AuditStore>: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_screener_universe))
        .routes(routes!(get_screener_scores))
        .routes(routes!(list_screener_runs))
        .routes(routes!(trigger_screener_run))
        .routes(routes!(pin_screener_symbol))
        .routes(routes!(unpin_screener_symbol))
        .routes(routes!(exclude_screener_symbol))
        .routes(routes!(clear_screener_exclude))
        .routes(routes!(get_screener_tier_budgets))
        .routes(routes!(get_screener_excluded))
        .routes(routes!(get_screener_fno_history))
        .routes(routes!(update_screener_weights))
        .routes(routes!(decide_screener_swap))
}

/// Seven-factor integer bps breakdown serialized without floating-point math.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerFactorsDto {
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

/// Plain-English 4-pillar score breakdown (`Paper 12.1` & `12.4`, integer bps `0..=10_000`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FourPillarScoreDto {
    pub liquidity_bps: i32,
    pub volatility_bps: i32,
    pub tight_spreads_bps: i32,
    pub clean_trend_bps: i32,
}

/// Scoring weights configuration (both 4-pillar & derived 7-factor integer bps).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerWeightsDto {
    pub liquidity_bps: i32,
    pub volatility_bps: i32,
    pub tight_spreads_bps: i32,
    pub clean_trend_bps: i32,
    pub applies_at_label: String,
    pub seven_factor_sum_bps: i64,
}

/// Broker segment card shown at the top of Paper `12.1`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerBrokerCardDto {
    pub broker_key: String,
    pub display_name: String,
    pub top_picks_count: usize,
    pub top20_queue_label: String,
    pub active_trade_symbol: String,
    pub available_cash_paise: i64,
    pub can_fund: bool,
    pub daily_data_bytes: u64,
    pub updated_ago_secs: u64,
    pub description: String,
}

/// Selection funnel counters (`Paper 12.1`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerFunnelDto {
    pub market_universe_count: usize,
    pub active_top20_cap: usize,
    pub active_tier_a_count: usize,
    pub watchlist_backup_count: usize,
    pub excluded_count: usize,
}

/// Storage budget telemetry aligned with `ADR-C13-07` (`~15 GB/yr` live, `~29 GB` 5-yr, `45 GB` cap).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerStorageBudgetDto {
    pub live_annual_mb: u64,
    pub five_yr_bootstrap_mb: u64,
    pub ssd_cap_mb: u64,
    pub current_five_yr_used_mb: u64,
    pub projected_annual_mb: u64,
    pub trim_guard_active: bool,
    pub raw_buffer_days: u16,
    pub losing_trials_ttl_days: u16,
    pub outer_wing_aged_days: u16,
    pub tier_b_aged_days: u16,
}

/// Queued weekly Saturday `09:00 IST` swap proposal (`Paper 12.2`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerQueuedSwapDto {
    pub swap_id: String,
    pub broker_segment: String,
    pub out_canonical_id: String,
    pub out_symbol_short: String,
    pub out_score_bps: i32,
    pub in_canonical_id: String,
    pub in_symbol_short: String,
    pub in_score_bps: i32,
    pub score_gain_bps: i32,
    pub daily_bytes_delta: i64,
    pub out_has_open_position: bool,
    pub out_reason: String,
    pub in_reason: String,
    pub decision_status: String,
}

/// Active review guard row (`Paper 12.2`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerReviewGuardDto {
    pub guard_id: String,
    pub guard_name: String,
    pub status_label: String,
    pub severity: String,
    pub protection_summary: String,
    pub last_checked_ist: String,
}

/// Active universe member with exact integer composite score, pin/lock state, and disk metrics.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerMemberDto {
    pub canonical_id: String,
    pub instrument_key: u64,
    pub symbol_short: String,
    pub subtitle: String,
    pub rank: usize,
    pub broker_segment: String,
    pub tier: String,
    pub composite_score_bps: i32,
    pub pin_reason: String,
    pub system_protected: bool,
    pub pending_demotion: bool,
    pub pending_approval_lock: bool,
    pub manual_excluded: bool,
    pub dwell_days: u32,
    pub turnover_20d_paise: i64,
    pub median_spread_bps: i32,
    pub spread_vs_market_pct_bps: i32,
    pub slippage_savings_paise: i64,
    pub win_rate_bps: i32,
    pub est_daily_bytes: u64,
    pub est_five_yr_bytes: u64,
    pub lot_margin_paise: i64,
    pub broker_free_cash_paise: i64,
    pub can_fund: bool,
    pub open_position_summary: Option<String>,
    pub slot_status_label: String,
    pub plain_explainer: String,
    pub monthly_win_history: Vec<i8>,
    pub backup_age_days: u16,
    pub backup_compacted_180d: bool,
    pub four_pillar_bps: FourPillarScoreDto,
}

/// Active dynamic universe snapshot (`GET /api/v1/screener/universe`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerUniverseDto {
    pub run_id: Uuid,
    pub universe_hash: String,
    pub updated_at: String,
    pub universe_status: String,
    pub next_review_ist: String,
    pub next_review_countdown: String,
    pub tier_a_used: usize,
    pub tier_a_cap: usize,
    pub tier_b_used: usize,
    pub tier_b_cap: usize,
    pub tier_c_used: usize,
    pub tier_c_cap: usize,
    pub pinned_saturation_warn: bool,
    pub broker_cards: Vec<ScreenerBrokerCardDto>,
    pub funnel: ScreenerFunnelDto,
    pub storage_budget: ScreenerStorageBudgetDto,
    pub weights: ScreenerWeightsDto,
    pub queued_swaps: Vec<ScreenerQueuedSwapDto>,
    pub review_guards: Vec<ScreenerReviewGuardDto>,
    pub members: Vec<ScreenerMemberDto>,
}

/// Query parameters for `GET /api/v1/screener/universe`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct ScreenerUniverseQuery {
    pub tier: Option<String>,
    pub broker: Option<String>,
    pub pinned_only: Option<bool>,
    pub search: Option<String>,
}

/// Query parameters for `GET /api/v1/screener/scores`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct ScreenerScoresQuery {
    /// Optional historical screener run UUID (defaults to latest active run).
    pub run_id: Option<Uuid>,
    pub underlying: Option<String>,
    pub min_score: Option<i32>,
    pub limit: Option<usize>,
}

/// Scored candidate breakdown row (`GET /api/v1/screener/scores`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerScoreRowDto {
    pub canonical_id: String,
    pub symbol_short: String,
    pub instrument_key: u64,
    pub composite_score_bps: i32,
    pub tie_break_hash: u64,
    pub factors: ScreenerFactorsDto,
    pub four_pillar_bps: FourPillarScoreDto,
    pub disqualifier_reason: Option<String>,
}

/// Complete 7-factor score breakdown response.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerScoresDto {
    pub run_id: Uuid,
    pub scores: Vec<ScreenerScoreRowDto>,
}

/// Audit header row returned by `GET /api/v1/screener/runs`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerRunHistoryItemDto {
    pub run_id: Uuid,
    pub run_kind: String,
    pub as_of_date: String,
    pub universe_hash: String,
    pub evaluated_symbols: usize,
    pub disqualified_count: usize,
    pub tier_a_used: usize,
    pub tier_b_used: usize,
    pub tier_c_used: usize,
    pub est_daily_bytes: u64,
    pub status: String,
    pub created_at: String,
}

/// Query params for `GET /api/v1/screener/runs`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct ScreenerRunsQuery {
    pub limit: Option<usize>,
}

/// Optional request body for `POST /api/v1/screener/runs`.
#[derive(Debug, Default, Clone, Deserialize, ToSchema)]
pub struct TriggerScreenerRunRequest {
    /// `DAILY_EOD`, `WEEKLY_REBALANCE`, `MANUAL_DRY_RUN`, or `EMERGENCY_DISK_SQUEEZE`.
    pub run_kind: Option<String>,
    /// Optional target Tier-B cap when triggering `EMERGENCY_DISK_SQUEEZE`.
    pub target_tier_b_cap: Option<usize>,
}

/// Manual rerun acknowledgment (`POST /api/v1/screener/runs`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerRunAckDto {
    pub run_id: Uuid,
    pub run_kind: String,
    pub universe_hash: String,
    pub evaluated_symbols: usize,
    pub tier_a_used: usize,
    pub tier_b_used: usize,
    pub tier_c_used: usize,
    pub demoted_from_tier_b: Vec<String>,
}

/// Request body to add an explicit operator pin (`POST /api/v1/screener/pins`).
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct PinSymbolRequest {
    /// Canonical instrument ID (e.g. `NSE:SBIN:EQ:PERP:0:EQ`).
    pub canonical_id: String,
    /// Plain-English note explaining why the symbol is pinned.
    #[serde(default)]
    pub note: String,
}

/// Query params for `DELETE /api/v1/screener/pins/{key}`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct UnpinQuery {
    /// When `true`, queues `pending_demotion = true` on system-protected symbols instead of `409`.
    pub queue_after_exit: Option<bool>,
}

/// Pin/unpin response payload.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerPinAckDto {
    pub canonical_id: String,
    pub instrument_key: u64,
    pub pin_reason: String,
    pub pending_demotion: bool,
    pub universe_hash: String,
}

/// Request body for `POST /api/v1/screener/exclude` (fail-safe tightening, TOTP-free).
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ExcludeSymbolRequest {
    /// Canonical instrument ID.
    pub canonical_id: String,
    /// Plain-English reason for exclusion (`1..=500` chars).
    pub reason: String,
    /// When `true` on an open-position symbol, keeps exit feeds live via `pending_demotion`.
    #[serde(default)]
    pub queue_after_exit: bool,
}

/// Response payload for exclude / clear-exclude operations.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerExcludeAckDto {
    pub canonical_id: String,
    pub instrument_key: u64,
    pub manual_excluded: bool,
    pub pending_demotion: bool,
    pub universe_hash: String,
}

/// Per-symbol 5-year disk footprint row (`Paper 12.7`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SymbolDiskFootprintDto {
    pub canonical_id: String,
    pub symbol_short: String,
    pub broker_segment: String,
    pub tier: String,
    pub est_daily_bytes: u64,
    pub est_five_yr_bytes: u64,
    pub pin_reason: String,
    pub system_protected: bool,
    pub open_position_summary: Option<String>,
}

/// Response payload for `GET /api/v1/screener/tier-budgets` (`Paper 12.7`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerTierBudgetsDto {
    pub tier_a_used: usize,
    pub tier_a_cap: usize,
    pub tier_b_used: usize,
    pub tier_b_cap: usize,
    pub tier_c_used: usize,
    pub tier_c_cap: usize,
    pub storage_budget: ScreenerStorageBudgetDto,
    pub per_symbol_disk: Vec<SymbolDiskFootprintDto>,
}

/// Excluded / blocked instrument row (`GET /api/v1/screener/excluded`, `Paper 12.5`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerExcludedItemDto {
    pub symbol: String,
    pub canonical_id: Option<String>,
    pub category: String,
    pub reason_code: String,
    pub segment: String,
    pub block_severity: String,
    pub effective_at_ist: String,
    pub plain_english_reason: String,
    pub operator_removable: bool,
}

/// Query params for `GET /api/v1/screener/excluded`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct ScreenerExcludedQuery {
    pub reason: Option<String>,
    pub search: Option<String>,
}

/// Response payload for `GET /api/v1/screener/excluded`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerExcludedRespDto {
    pub total: usize,
    pub hard_blocks: usize,
    pub temp_bans: usize,
    pub manual_excludes: usize,
    pub shortable_eq_callout: String,
    pub items: Vec<ScreenerExcludedItemDto>,
}

/// SEBI Aug 30, 2024 F&O eligibility thresholds summary (`Paper 12.6`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SebiThresholdEraDto {
    pub era_label: String,
    pub mqsos_paise: i64,
    pub mwpl_paise: i64,
    pub addv_paise: i64,
    pub psf_review_day: u8,
}

/// Historical index / MCX lot-size transition row (`Paper 12.6`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LotTransitionRowDto {
    pub label: String,
    pub exchange: String,
    pub era_1: String,
    pub era_2: String,
    pub era_3: String,
    pub expiry_cadence: String,
    pub rule_count: usize,
}

/// Point-in-time F&O stock membership interval row (`Paper 12.6`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FoMembershipEventDto {
    pub symbol: String,
    pub isin: String,
    pub exchange: String,
    pub circular_ref: String,
    pub exit_reason: Option<String>,
}

/// Query params for `GET /api/v1/screener/fno-history`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct FnoHistoryQuery {
    pub underlying: Option<String>,
}

/// Response payload for `GET /api/v1/screener/fno-history`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerFnoHistoryRespDto {
    pub pre_aug_2024: SebiThresholdEraDto,
    pub post_aug_2024: SebiThresholdEraDto,
    pub lot_transitions: Vec<LotTransitionRowDto>,
    pub membership_events: Vec<FoMembershipEventDto>,
    pub multi_lot_callout: String,
}

/// Request body for `PUT /api/v1/screener/weights`.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct UpdateWeightsRequest {
    pub liquidity_bps: i32,
    pub volatility_bps: i32,
    pub tight_spreads_bps: i32,
    pub clean_trend_bps: i32,
}

/// Response payload for `PUT /api/v1/screener/weights`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScreenerWeightsAckDto {
    pub weights: ScreenerWeightsDto,
    pub affected_swaps: Vec<ScreenerQueuedSwapDto>,
    pub universe_hash: String,
}

/// Request body for `POST /api/v1/screener/swaps/{swap_id}/decide`.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct DecideSwapRequest {
    /// `"APPROVE_FOR_SATURDAY"` or `"KEEP_INCUMBENT"`.
    pub decision: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone)]
struct SeededCandidate {
    canonical_id: String,
    symbol_short: String,
    subtitle: String,
    broker_segment: String,
    segment_class: &'static str,
    factors: SevenFactorBps,
    turnover_20d_paise: i64,
    median_spread_bps: i32,
    spread_vs_market_pct_bps: i32,
    slippage_savings_paise: i64,
    win_rate_bps: i32,
    est_daily_bytes: u64,
    est_five_yr_bytes: u64,
    lot_margin_paise: i64,
    broker_free_cash_paise: i64,
    backup_age_days: u16,
    monthly_win_history: Vec<i8>,
    plain_explainer: String,
    disqualifier_reason: Option<String>,
}

struct ScreenerStateInner {
    run_id: Uuid,
    updated_at: String,
    budget: TierBudget,
    weights: FourPillarWeightsBps,
    candidates: Vec<SeededCandidate>,
    pins: BTreeMap<u64, PinReason>,
    pending_demotions: BTreeSet<u64>,
    pending_approval_locks: BTreeSet<u64>,
    manual_excludes: BTreeMap<u64, String>,
    open_positions: BTreeMap<u64, String>,
    dwell_days: BTreeMap<u64, u32>,
    swap_decisions: BTreeMap<String, String>,
    run_history: Vec<ScreenerRunHistoryItemDto>,
    idempotency_keys: BTreeSet<String>,
    trim_guard_active: bool,
    raw_buffer_days: u16,
}

/// Thread-safe screener store attached to `AppState` and `Phase2GatewayState`.
#[derive(Clone)]
pub struct ScreenerGatewayState {
    inner: Arc<RwLock<ScreenerStateInner>>,
    pg: Option<ScreenerPgRepo>,
    cache: Option<Arc<dyn CacheStore>>,
    events: Option<Arc<dyn EventPublisher>>,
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

fn split_canonical(canonical: &str) -> (&str, &str) {
    let mut parts = canonical.split(':');
    let ex = parts.next().unwrap_or("NSE");
    let ex_norm = match ex {
        "NFO" | "NSE" => "NSE",
        "BFO" | "BSE" => "BSE",
        "MCX" => "MCX",
        _ => "NSE",
    };
    let sym = parts.next().unwrap_or(canonical);
    (ex_norm, sym)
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

fn four_pillars_from_seven(f: &SevenFactorBps) -> FourPillarScoreDto {
    let liq = (i64::from(f.liquidity_turnover_bps)
        + i64::from(f.top5_depth_resilience_bps)
        + i64::from(f.option_oi_density_bps))
        / 3;
    let vol = (i64::from(f.realized_vol_range_bps) + i64::from(f.margin_efficiency_bps)) / 2;
    FourPillarScoreDto {
        liquidity_bps: liq as i32,
        volatility_bps: vol as i32,
        tight_spreads_bps: f.spread_tightness_bps,
        clean_trend_bps: f.edge_probe_bps,
    }
}

fn broker_cash_for_segment(seg: &str) -> i64 {
    if seg.contains("Dhan") {
        48_200_000 // ₹4,82,000
    } else if seg.contains("Zerodha") {
        61_540_000 // ₹6,15,400
    } else {
        34_000_000 // ₹3,40,000
    }
}

#[allow(clippy::too_many_arguments)]
fn mk_candidate(
    canonical_id: &str,
    symbol_short: &str,
    subtitle: &str,
    broker_segment: &str,
    segment_class: &'static str,
    base_score: i32,
    turnover_cr: i64,
    spread_bps: i32,
    win_rate_bps: i32,
    daily_mb_x10: u64,
    five_yr_gb_x10: u64,
    lot_margin_rupees: i64,
    backup_age_days: u16,
    explainer: &str,
    disq: Option<&str>,
) -> SeededCandidate {
    let f = factors(
        (base_score + 180).clamp(0, 10_000),
        (10_000 - spread_bps * 180).clamp(2_500, 9_900),
        (base_score - 80).clamp(0, 10_000),
        (base_score - 120).clamp(0, 10_000),
        (base_score + 60).clamp(0, 10_000),
        (base_score - 40).clamp(0, 10_000),
        (base_score - 180).clamp(0, 10_000),
    );
    SeededCandidate {
        canonical_id: canonical_id.to_string(),
        symbol_short: symbol_short.to_string(),
        subtitle: subtitle.to_string(),
        broker_segment: broker_segment.to_string(),
        segment_class,
        factors: f,
        turnover_20d_paise: turnover_cr * 1_000_000_000, // 1 Cr = 10^7 INR = 10^9 paise
        median_spread_bps: spread_bps,
        spread_vs_market_pct_bps: (10_000 - spread_bps * 300).clamp(1_000, 8_200),
        slippage_savings_paise: (21_000 - i64::from(spread_bps) * 2_000).max(2_000),
        win_rate_bps,
        est_daily_bytes: daily_mb_x10 * 100_000,
        est_five_yr_bytes: five_yr_gb_x10 * 100_000_000,
        lot_margin_paise: lot_margin_rupees * 100,
        broker_free_cash_paise: broker_cash_for_segment(broker_segment),
        backup_age_days,
        monthly_win_history: vec![1, 1, -1, 1, 1, 1, -1, 1, 1, 0, 1, 1],
        plain_explainer: explainer.to_string(),
        disqualifier_reason: disq.map(ToOwned::to_owned),
    }
}

fn seeded_candidates() -> Vec<SeededCandidate> {
    vec![
        // --- 12 Tier-A Active Picks (4 Dhan F&O + 5 Zerodha Stocks + 3 Fyers MCX) ---
        mk_candidate(
            "NFO:NIFTY:FUT:20261231:0:FUT",
            "NIFTY 50",
            "Index Options · Lot 65",
            "Dhan · F&O",
            "CORE_INDEX",
            9_400,
            42_800,
            1,
            6_420,
            68,
            38,
            114_500,
            45,
            "NIFTY 50 is India's easiest option market to enter and exit cleanly. Huge volume keeps trading costs tiny even during fast news moves.",
            None,
        ),
        mk_candidate(
            "NFO:BANKNIFTY:FUT:20261231:0:FUT",
            "BANKNIFTY",
            "Bank Index Options · Lot 30",
            "Dhan · F&O",
            "CORE_INDEX",
            9_100,
            29_400,
            1,
            6_150,
            64,
            32,
            162_400,
            40,
            "Deep institutional banking liquidity with strong intraday range; lot margin is continuously checked against free cash.",
            None,
        ),
        mk_candidate(
            "NSE:RELIANCE:EQ:PERP:0:EQ",
            "RELIANCE",
            "Energy & Telecom · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            8_900,
            2_180,
            2,
            6_080,
            41,
            9,
            88_000,
            32,
            "Benchmark large-cap cash equity with tight spreads and consistent intraday trend follow-through.",
            None,
        ),
        mk_candidate(
            "NSE:HDFCBANK:EQ:PERP:0:EQ",
            "HDFCBANK",
            "Private Banking · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            8_600,
            1_940,
            2,
            5_940,
            38,
            8,
            79_000,
            30,
            "High index weight and tight bid-ask depth keep execution slippage near minimum across the session.",
            None,
        ),
        mk_candidate(
            "MCX:GOLDM:COM:20270205:0:FUT",
            "GOLDM",
            "Gold Mini Futures · MCX",
            "Fyers · Commodities",
            "MCX_COMMODITY",
            8_400,
            4_620,
            2,
            5_890,
            45,
            11,
            92_000,
            28,
            "Non-agri precious metal contract with smooth evening session liquidity through 23:00 IST.",
            None,
        ),
        mk_candidate(
            "NSE:ICICIBANK:EQ:PERP:0:EQ",
            "ICICIBANK",
            "Private Banking · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            8_200,
            1_510,
            2,
            5_760,
            36,
            8,
            72_000,
            35,
            "Active institutional participation and reliable mean-reversion structure during calm regimes.",
            None,
        ),
        mk_candidate(
            "NFO:FINNIFTY:FUT:20261231:0:FUT",
            "FINNIFTY",
            "Financial Index Options · Lot 60",
            "Dhan · F&O",
            "CORE_INDEX",
            8_100,
            11_200,
            2,
            5_680,
            60,
            26,
            108_000,
            50,
            "Financial services index offering clean option chain depth across ATM ± 8 strikes.",
            None,
        ),
        mk_candidate(
            "MCX:SILVERM:COM:20270226:0:FUT",
            "SILVERM",
            "Silver Mini Futures · MCX",
            "Fyers · Commodities",
            "MCX_COMMODITY",
            7_900,
            3_190,
            3,
            5_610,
            41,
            10,
            118_000,
            48,
            "Mini silver contract fits solo account sizing cleanly while tracking global bullion moves.",
            None,
        ),
        mk_candidate(
            "NSE:INFY:EQ:PERP:0:EQ",
            "INFY",
            "IT Services · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            7_700,
            1_120,
            3,
            5_540,
            36,
            8,
            65_000,
            55,
            "Liquid IT bellwether with clean gap behavior and low adverse selection.",
            None,
        ),
        mk_candidate(
            "NFO:MIDCPNIFTY:FUT:20261231:0:FUT",
            "MIDCPNIFTY",
            "Midcap Index Options · Lot 120",
            "Dhan · F&O",
            "CORE_INDEX",
            7_600,
            7_840,
            3,
            5_490,
            56,
            22,
            96_000,
            60,
            "Midcap index alternative with lower margin than BANKNIFTY when capital cushion tightens.",
            None,
        ),
        mk_candidate(
            "MCX:CRUDEOIL:COM:20270119:0:FUT",
            "CRUDEOIL",
            "Crude Oil Futures · MCX",
            "Fyers · Commodities",
            "MCX_COMMODITY",
            7_500,
            5_410,
            3,
            5_420,
            38,
            12,
            142_000,
            42,
            "Strong evening volatility driven by global inventory releases; non-agri contract only.",
            None,
        ),
        mk_candidate(
            "NSE:TCS:EQ:PERP:0:EQ",
            "TCS",
            "IT Services · Swap Queued",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            7_400,
            980,
            5,
            5_130,
            31,
            7,
            68_000,
            70,
            "Narrow sideways chop lowered 30-day win rate. Queued for Saturday swap to TATAMOTORS.",
            None,
        ),
        // --- 30 Tier-B Watchlist Backups (12 Zerodha + 10 Dhan + 8 Fyers) ---
        mk_candidate(
            "NSE:TATAMOTORS:EQ:PERP:0:EQ",
            "TATAMOTORS",
            "Auto · Promote Ready",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            8_600,
            1_890,
            2,
            6_120,
            35,
            8,
            62_000,
            62,
            "Stronger daily movement, tighter spreads, and higher fill quality than TCS.",
            None,
        ),
        mk_candidate(
            "NSE:BHARTIARTL:EQ:PERP:0:EQ",
            "BHARTIARTL",
            "Telecom · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            7_300,
            920,
            3,
            5_400,
            29,
            6,
            58_000,
            142,
            "Watchlist backup with steady trend clarity.",
            None,
        ),
        mk_candidate(
            "NSE:LT:EQ:PERP:0:EQ",
            "LT",
            "Infra · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            7_200,
            860,
            3,
            5_350,
            28,
            6,
            61_000,
            164,
            "Watchlist backup kept in 1s summary tier.",
            None,
        ),
        mk_candidate(
            "NSE:SBIN:EQ:PERP:0:EQ",
            "SBIN",
            "PSU Bank · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            7_100,
            1_100,
            3,
            5_300,
            28,
            6,
            54_000,
            188,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "NSE:AXISBANK:EQ:PERP:0:EQ",
            "AXISBANK",
            "Private Bank · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            7_050,
            840,
            3,
            5_260,
            27,
            5,
            52_000,
            195,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "NSE:KOTAKBANK:EQ:PERP:0:EQ",
            "KOTAKBANK",
            "Private Bank · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            7_000,
            810,
            4,
            5_210,
            26,
            5,
            51_000,
            204,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "NSE:BAJFINANCE:EQ:PERP:0:EQ",
            "BAJFINANCE",
            "NBFC · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            6_950,
            790,
            4,
            5_180,
            26,
            5,
            64_000,
            212,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "NSE:MARUTI:EQ:PERP:0:EQ",
            "MARUTI",
            "Auto · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            6_920,
            760,
            4,
            5_150,
            25,
            5,
            69_000,
            220,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "NSE:SUNPHARMA:EQ:PERP:0:EQ",
            "SUNPHARMA",
            "Pharma · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            6_900,
            730,
            4,
            5_120,
            24,
            5,
            53_000,
            228,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "NSE:TITAN:EQ:PERP:0:EQ",
            "TITAN",
            "Consumer · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            6_880,
            710,
            4,
            5_090,
            24,
            5,
            57_000,
            236,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "NSE:HINDUNILVR:EQ:PERP:0:EQ",
            "HINDUNILVR",
            "FMCG · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            6_850,
            690,
            4,
            5_060,
            23,
            4,
            49_000,
            245,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "NSE:ITC:EQ:PERP:0:EQ",
            "ITC",
            "FMCG · Cash",
            "Zerodha · Stocks",
            "NSE_STOCK_EQ_FNO",
            6_800,
            680,
            4,
            5_040,
            22,
            4,
            41_000,
            252,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        // 10 Dhan F&O backups
        mk_candidate(
            "BFO:BANKEX:FUT:20261231:0:FUT",
            "BANKEX",
            "BSE Bank Index · Lot 30",
            "Dhan · F&O",
            "CORE_INDEX",
            7_300,
            5_200,
            3,
            5_380,
            44,
            14,
            112_000,
            118,
            "BSE bank index backup chain.",
            None,
        ),
        mk_candidate(
            "BFO:SENSEX:FUT:20261231:0:FUT",
            "SENSEX FUT",
            "BSE Sensex Index · Lot 20",
            "Dhan · F&O",
            "CORE_INDEX",
            7_200,
            6_400,
            3,
            5_340,
            46,
            15,
            128_000,
            131,
            "Thursday weekly BSE index backup.",
            None,
        ),
        mk_candidate(
            "NFO:RELIANCE:FUT:20261231:0:FUT",
            "RELIANCE FUT",
            "Stock Future · NSE",
            "Dhan · F&O",
            "NSE_STOCK_EQ_FNO",
            7_000,
            1_900,
            3,
            5_240,
            33,
            9,
            112_000,
            155,
            "Single-stock F&O backup.",
            None,
        ),
        mk_candidate(
            "NFO:TCS:FUT:20261231:0:FUT",
            "TCS FUT",
            "Stock Future · NSE",
            "Dhan · F&O",
            "NSE_STOCK_EQ_FNO",
            6_900,
            1_450,
            4,
            5_190,
            31,
            8,
            108_000,
            184,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "NFO:HDFCBANK:FUT:20261231:0:FUT",
            "HDFCBANK FUT",
            "Stock Future · NSE",
            "Dhan · F&O",
            "NSE_STOCK_EQ_FNO",
            6_850,
            1_620,
            4,
            5_160,
            30,
            8,
            106_000,
            192,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "NFO:ICICIBANK:FUT:20261231:0:FUT",
            "ICICIBANK FUT",
            "Stock Future · NSE",
            "Dhan · F&O",
            "NSE_STOCK_EQ_FNO",
            6_800,
            1_380,
            4,
            5_120,
            29,
            7,
            102_000,
            198,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "NFO:INFY:FUT:20261231:0:FUT",
            "INFY FUT",
            "Stock Future · NSE",
            "Dhan · F&O",
            "NSE_STOCK_EQ_FNO",
            6_750,
            1_240,
            4,
            5_080,
            28,
            7,
            98_000,
            206,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "NFO:SBIN:FUT:20261231:0:FUT",
            "SBIN FUT",
            "Stock Future · NSE",
            "Dhan · F&O",
            "NSE_STOCK_EQ_FNO",
            6_700,
            1_190,
            4,
            5_050,
            27,
            7,
            94_000,
            214,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "NFO:LT:FUT:20261231:0:FUT",
            "LT FUT",
            "Stock Future · NSE",
            "Dhan · F&O",
            "NSE_STOCK_EQ_FNO",
            6_650,
            1_100,
            4,
            5_020,
            26,
            6,
            99_000,
            224,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "NFO:TATAMOTORS:FUT:20261231:0:FUT",
            "TATAMOTORS FUT",
            "Stock Future · NSE",
            "Dhan · F&O",
            "NSE_STOCK_EQ_FNO",
            6_600,
            1_050,
            4,
            4_990,
            25,
            6,
            96_000,
            238,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        // 8 Fyers MCX Non-Agri backups
        mk_candidate(
            "MCX:NATURALGAS:COM:20270127:0:FUT",
            "NATURALGAS",
            "Energy · MCX",
            "Fyers · Commodities",
            "MCX_COMMODITY",
            7_200,
            2_800,
            3,
            5_360,
            36,
            9,
            108_000,
            95,
            "High-velocity energy contract backup.",
            None,
        ),
        mk_candidate(
            "MCX:COPPER:COM:20270130:0:FUT",
            "COPPER",
            "Base Metal · MCX",
            "Fyers · Commodities",
            "MCX_COMMODITY",
            6_900,
            1_650,
            4,
            5_180,
            32,
            7,
            114_000,
            171,
            "Industrial metal backup contract.",
            None,
        ),
        mk_candidate(
            "MCX:ZINC:COM:20270130:0:FUT",
            "ZINC",
            "Base Metal · MCX",
            "Fyers · Commodities",
            "MCX_COMMODITY",
            6_700,
            1_180,
            4,
            5_080,
            28,
            6,
            92_000,
            190,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "MCX:ALUMINIUM:COM:20270130:0:FUT",
            "ALUMINIUM",
            "Base Metal · MCX",
            "Fyers · Commodities",
            "MCX_COMMODITY",
            6_600,
            980,
            5,
            5_010,
            26,
            6,
            86_000,
            202,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "MCX:LEAD:COM:20270130:0:FUT",
            "LEAD",
            "Base Metal · MCX",
            "Fyers · Commodities",
            "MCX_COMMODITY",
            6_500,
            860,
            5,
            4_960,
            24,
            5,
            81_000,
            215,
            "Auto-compacted backup older than 180d.",
            None,
        ),
        mk_candidate(
            "MCX:GOLD:COM:20270205:0:FUT",
            "GOLD",
            "Bullion · MCX",
            "Fyers · Commodities",
            "MCX_COMMODITY",
            6_450,
            2_100,
            4,
            4_920,
            28,
            6,
            290_000,
            228,
            "Full gold lot exceeds solo margin comfort; GOLDM preferred.",
            None,
        ),
        mk_candidate(
            "MCX:SILVER:COM:20270305:0:FUT",
            "SILVER",
            "Bullion · MCX",
            "Fyers · Commodities",
            "MCX_COMMODITY",
            6_400,
            1_900,
            4,
            4_890,
            27,
            6,
            275_000,
            240,
            "Full silver lot backup; SILVERM preferred.",
            None,
        ),
        mk_candidate(
            "MCX:CRUDEOILM:COM:20270119:0:FUT",
            "CRUDEOILM",
            "Energy Mini · MCX",
            "Fyers · Commodities",
            "MCX_COMMODITY",
            6_350,
            1_450,
            4,
            4_850,
            26,
            6,
            48_000,
            250,
            "Mini crude energy contract backup.",
            None,
        ),
        // --- Disqualified regulatory / liquidity / surveillance candidates (non-overridable 422) ---
        mk_candidate(
            "NSE:SAMPLE-PCA-1:EQ:PERP:0:EQ",
            "SAMPLE-PCA-1",
            "Periodic Call Auction (PCA)",
            "Zerodha · Stocks",
            "CASH_EQUITY_ONLY",
            1_200,
            4,
            85,
            2_000,
            0,
            0,
            50_000,
            0,
            "No continuous stream — permanent exclusion.",
            Some("PCA_RESTRICTED"),
        ),
        mk_candidate(
            "NSE:SAMPLE-T2T-2:EQ:PERP:0:EQ",
            "SAMPLE-T2T-2",
            "Trade-to-Trade (BE Series)",
            "Zerodha · Stocks",
            "CASH_EQUITY_ONLY",
            1_500,
            6,
            64,
            2_200,
            0,
            0,
            50_000,
            0,
            "No intraday MIS allowed by exchange.",
            Some("T2T_SEGMENT"),
        ),
        mk_candidate(
            "NSE:IDEA:EQ:PERP:0:EQ",
            "IDEA",
            "F&O MWPL Ban (>95% OI)",
            "Dhan · F&O",
            "NSE_STOCK_EQ_FNO",
            3_100,
            420,
            38,
            3_400,
            0,
            0,
            110_000,
            0,
            "Daily ban list auto-synced 07:30 IST.",
            Some("DISQ_SURVEILLANCE_FNO_BAN"),
        ),
        mk_candidate(
            "NSE:SAIL:EQ:PERP:0:EQ",
            "SAIL",
            "F&O MWPL Ban (>95% OI)",
            "Dhan · F&O",
            "NSE_STOCK_EQ_FNO",
            4_200,
            580,
            22,
            4_100,
            0,
            0,
            130_000,
            0,
            "NSE market-wide position limit crossed 95% (Ban List).",
            Some("DISQ_SURVEILLANCE_FNO_BAN"),
        ),
        mk_candidate(
            "NSE:SAMPLE-ASM-4:EQ:PERP:0:EQ",
            "SAMPLE-ASM-4",
            "ASM Stage II / GSM",
            "Zerodha · Stocks",
            "CASH_EQUITY_ONLY",
            1_800,
            12,
            52,
            2_800,
            0,
            0,
            80_000,
            0,
            "High surveillance & abnormal margin.",
            Some("ASM_STAGE_ACTIVE"),
        ),
        mk_candidate(
            "MCX:KAPAS:COM:20270228:0:FUT",
            "KAPAS / COTTON",
            "MCX Agricultural Contract",
            "Fyers · Commodities",
            "MCX_COMMODITY",
            1_400,
            9,
            48,
            2_500,
            0,
            0,
            60_000,
            0,
            "Early 17:00 IST close & thin liquidity.",
            Some("MCX_AGRI_EXCLUDED"),
        ),
        mk_candidate(
            "NSE:ZEEL:EQ:PERP:0:EQ",
            "ZEEL",
            "Low Liquidity / Post-Aug 2024 Exit",
            "Zerodha · Stocks",
            "CASH_EQUITY_ONLY",
            4_900,
            8,
            29,
            3_800,
            0,
            0,
            45_000,
            0,
            "20-day avg turnover fell to ₹8.4 Cr (below safety floor).",
            Some("LOW_MEDIAN_TURNOVER_20D"),
        ),
    ]
}

fn build_default_inner() -> ScreenerStateInner {
    let candidates = seeded_candidates();
    let mut pins = BTreeMap::new();
    let mut open_positions = BTreeMap::new();
    let mut pending_approval_locks = BTreeSet::new();
    let mut dwell_days = BTreeMap::new();

    let k_nifty = InstrumentKey::from_canonical_str("NFO:NIFTY:FUT:20261231:0:FUT").0;
    let k_reliance = InstrumentKey::from_canonical_str("NSE:RELIANCE:EQ:PERP:0:EQ").0;
    let k_goldm = InstrumentKey::from_canonical_str("MCX:GOLDM:COM:20270205:0:FUT").0;
    let k_finnifty = InstrumentKey::from_canonical_str("NFO:FINNIFTY:FUT:20261231:0:FUT").0;

    pins.insert(k_nifty, PinReason::OpenPos);
    open_positions.insert(
        k_nifty,
        "1 open live position (65 qty, +₹4,820)".to_string(),
    );

    pins.insert(k_reliance, PinReason::OpenPos);
    open_positions.insert(
        k_reliance,
        "1 open live position (340 shares, +₹3,098)".to_string(),
    );
    pending_approval_locks.insert(k_reliance);

    pins.insert(k_goldm, PinReason::LiveCert);
    pins.insert(k_finnifty, PinReason::ShadowSlot);

    for c in &candidates {
        let k = InstrumentKey::from_canonical_str(&c.canonical_id).0;
        dwell_days.insert(k, if c.symbol_short == "TCS" { 12 } else { 14 });
    }

    let run_id = Uuid::now_v7();
    let now = Utc::now().to_rfc3339();
    ScreenerStateInner {
        run_id,
        updated_at: now.clone(),
        budget: TierBudget::default(),
        weights: FourPillarWeightsBps::default(),
        candidates,
        pins,
        pending_demotions: BTreeSet::new(),
        pending_approval_locks,
        manual_excludes: BTreeMap::new(),
        open_positions,
        dwell_days,
        swap_decisions: BTreeMap::new(),
        run_history: vec![ScreenerRunHistoryItemDto {
            run_id,
            run_kind: "DAILY_EOD".to_string(),
            as_of_date: Utc::now().date_naive().to_string(),
            universe_hash: "initial-seeded".to_string(),
            evaluated_symbols: 49,
            disqualified_count: 7,
            tier_a_used: 12,
            tier_b_used: 30,
            tier_c_used: 0,
            est_daily_bytes: 55_400_000,
            status: "COMPLETED".to_string(),
            created_at: now,
        }],
        idempotency_keys: BTreeSet::new(),
        trim_guard_active: true,
        raw_buffer_days: 14,
    }
}

impl Default for ScreenerGatewayState {
    fn default() -> Self {
        Self {
            inner: Arc::new(RwLock::new(build_default_inner())),
            pg: None,
            cache: None,
            events: None,
        }
    }
}

impl ScreenerGatewayState {
    /// Wire PostgreSQL persistence (`m0021` + `m0039`), Valkey cache, and NATS event bus.
    #[must_use]
    pub fn with_infra(
        mut self,
        db: DbPool,
        cache: Arc<dyn CacheStore>,
        events: Arc<dyn EventPublisher>,
    ) -> Self {
        self.pg = Some(ScreenerPgRepo::new(db));
        self.cache = Some(cache);
        self.events = Some(events);
        self
    }

    /// Attach Valkey/in-memory cache without PostgreSQL (used in zero-network gateway tests).
    #[must_use]
    pub fn with_cache(mut self, cache: Arc<dyn CacheStore>) -> Self {
        self.cache = Some(cache);
        self
    }

    /// Attach NATS/recording event publisher without PostgreSQL (used in zero-network tests).
    #[must_use]
    pub fn with_events(mut self, events: Arc<dyn EventPublisher>) -> Self {
        self.events = Some(events);
        self
    }

    /// Hydrate persisted weights, swap decisions, pins, manual excludes, and run history from PG.
    pub async fn hydrate_from_db(&self) -> Result<(), String> {
        let Some(pg) = &self.pg else {
            return Ok(());
        };
        pg.ensure_default_budget_row()
            .await
            .map_err(|e| e.to_string())?;
        let weights = pg.load_weights().await.map_err(|e| e.to_string())?;
        let decisions = pg.load_swap_decisions().await.map_err(|e| e.to_string())?;
        let members = pg.load_active_members().await.map_err(|e| e.to_string())?;
        let runs = pg.list_runs(25).await.map_err(|e| e.to_string())?;

        let mut guard = self.inner.write().await;
        if let Some(w) = weights
            && w.validate().is_ok()
        {
            guard.weights = w;
        }
        if !decisions.is_empty() {
            guard.swap_decisions = decisions;
        }
        if !runs.is_empty() {
            guard.run_history = runs
                .into_iter()
                .map(|r| ScreenerRunHistoryItemDto {
                    run_id: r.run_id,
                    run_kind: r.run_kind,
                    as_of_date: r.as_of_date.to_string(),
                    universe_hash: r
                        .universe_snapshot_hash
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect(),
                    evaluated_symbols: r.candidates_evaluated.max(0) as usize,
                    disqualified_count: r.disqualified_count.max(0) as usize,
                    tier_a_used: r.tier_a_count.max(0) as usize,
                    tier_b_used: r.tier_b_count.max(0) as usize,
                    tier_c_used: r.tier_c_count.max(0) as usize,
                    est_daily_bytes: r.est_daily_bytes.max(0) as u64,
                    status: r.status,
                    created_at: r.created_at.to_rfc3339(),
                })
                .collect();
        } else {
            guard.run_history.clear();
        }
        if members.is_empty() {
            // Live DB has no screener run yet: clear seeded sample candidates, pins & swaps.
            guard.candidates.clear();
            guard.pins.clear();
            guard.open_positions.clear();
            guard.pending_approval_locks.clear();
            guard.pending_demotions.clear();
            guard.manual_excludes.clear();
            guard.dwell_days.clear();
        }
        for row in members {
            let Some(cid) = row.canonical_id else {
                continue;
            };
            let key = InstrumentKey::from_canonical_str(&cid).0;
            if let Some(pr) = row.pinned_reason.as_deref() {
                let parsed = match pr {
                    "OPEN_POSITION" | "OPEN_POS" => PinReason::OpenPos,
                    "ACTIVE_CERT" | "LIVE_CERT" => PinReason::LiveCert,
                    "PAPER_SHADOW" | "SHADOW_SLOT" => PinReason::ShadowSlot,
                    "OPERATOR_PIN" => PinReason::OperatorPin,
                    _ => PinReason::None,
                };
                if parsed.is_pinned() {
                    guard.pins.insert(key, parsed);
                }
            }
            if row.pending_demotion {
                guard.pending_demotions.insert(key);
            }
            if row.manual_excluded {
                guard.manual_excludes.insert(
                    key,
                    row.override_reason
                        .unwrap_or_else(|| "Manually excluded by operator".to_string()),
                );
            }
            if row.pending_approval_lock {
                guard.pending_approval_locks.insert(key);
            }
        }
        Ok(())
    }

    async fn publish_snapshot_best_effort(&self, snap: &ScreenerUniverseDto) {
        if let Ok(json) = serde_json::to_string(snap) {
            if let Some(cache) = &self.cache {
                let _ = cache
                    .set_raw(VALKEY_ACTIVE_UNIVERSE_KEY, &json, 7 * 86_400)
                    .await;
            }
            if let Some(events) = &self.events {
                let _ = events
                    .publish_raw(SUBJECT_UNIVERSE_UPDATED, json.into_bytes())
                    .await;
            }
        }
    }

    fn snapshot_from_inner(inner: &ScreenerStateInner) -> (ScreenerUniverseDto, [u8; 32]) {
        let seven_weights: FactorWeightsBps = inner.weights.to_seven_factor_weights();
        let cand_map: BTreeMap<u64, &SeededCandidate> = inner
            .candidates
            .iter()
            .map(|c| (InstrumentKey::from_canonical_str(&c.canonical_id).0, c))
            .collect();

        let eligible: Vec<(String, SevenFactorBps)> = inner
            .candidates
            .iter()
            .filter(|c| {
                let k = InstrumentKey::from_canonical_str(&c.canonical_id).0;
                c.disqualifier_reason.is_none()
                    && (!inner.manual_excludes.contains_key(&k)
                        || inner.pending_demotions.contains(&k))
            })
            .map(|c| (c.canonical_id.clone(), c.factors.clone()))
            .collect();
        let ranked = score_and_rank_candidates(&eligible, seven_weights);

        // Pin incumbents strictly mirror canonical 12 Tier-A symbols or explicit pins.
        let tier_a_seed_keys: BTreeSet<u64> = inner
            .candidates
            .iter()
            .take(12)
            .map(|c| InstrumentKey::from_canonical_str(&c.canonical_id).0)
            .collect();

        let incumbents: Vec<IncumbentMember> = inner
            .candidates
            .iter()
            .filter(|c| c.disqualifier_reason.is_none())
            .map(|c| {
                let key = InstrumentKey::from_canonical_str(&c.canonical_id);
                let pin_reason = inner.pins.get(&key.0).copied().unwrap_or(PinReason::None);
                let dwell = inner.dwell_days.get(&key.0).copied().unwrap_or(1);
                let current_tier = if pin_reason.is_pinned() || tier_a_seed_keys.contains(&key.0) {
                    UniverseTier::TierAFullL5
                } else {
                    UniverseTier::TierB1sL1
                };
                IncumbentMember {
                    canonical_id: c.canonical_id.clone(),
                    instrument_key: key,
                    current_tier,
                    dwell_days: dwell,
                    pin_reason,
                }
            })
            .collect();

        let plan = allocate_universe_tiers(&ranked, &incumbents, inner.budget);

        let mut swap_meta = BTreeMap::new();
        for c in &inner.candidates {
            let k = InstrumentKey::from_canonical_str(&c.canonical_id).0;
            swap_meta.insert(
                c.canonical_id.clone(),
                SwapPreviewMeta {
                    canonical_id: c.canonical_id.clone(),
                    broker_segment: c.broker_segment.clone(),
                    est_daily_bytes: c.est_daily_bytes,
                    has_open_position: inner.open_positions.contains_key(&k),
                },
            );
        }
        let queued_raw = compute_weekly_swap_preview(&plan, &swap_meta, 300);
        let queued_swaps: Vec<ScreenerQueuedSwapDto> = queued_raw
            .into_iter()
            .map(|s| {
                let out_c = cand_map.get(&InstrumentKey::from_canonical_str(&s.out_canonical_id).0);
                let in_c = cand_map.get(&InstrumentKey::from_canonical_str(&s.in_canonical_id).0);
                let out_short = out_c
                    .map_or(s.out_canonical_id.as_str(), |c| c.symbol_short.as_str())
                    .to_string();
                let in_short = in_c
                    .map_or(s.in_canonical_id.as_str(), |c| c.symbol_short.as_str())
                    .to_string();
                let swap_id = format!(
                    "swap-{}-{}",
                    out_short.to_ascii_lowercase().replace(' ', "-"),
                    in_short.to_ascii_lowercase().replace(' ', "-")
                );
                let decision_status = inner
                    .swap_decisions
                    .get(&swap_id)
                    .cloned()
                    .unwrap_or_else(|| "QUEUED_FOR_SATURDAY".to_string());
                ScreenerQueuedSwapDto {
                    swap_id,
                    broker_segment: s.broker_segment,
                    out_canonical_id: s.out_canonical_id,
                    out_symbol_short: out_short,
                    out_score_bps: s.out_score_bps,
                    in_canonical_id: s.in_canonical_id,
                    in_symbol_short: in_short,
                    in_score_bps: s.in_score_bps,
                    score_gain_bps: s.score_gain_bps,
                    daily_bytes_delta: s.daily_bytes_delta,
                    out_has_open_position: s.out_has_open_position,
                    out_reason: "Narrow sideways chop lowered win rate over the last 30 days."
                        .to_string(),
                    in_reason: "Stronger daily movement, tighter spreads, higher fill quality."
                        .to_string(),
                    decision_status,
                }
            })
            .collect();

        let mut hasher = blake3::Hasher::new();
        hasher.update(b"TF_UNIVERSE_SNAPSHOT_V1\0");

        let mut dhan_bytes = 0u64;
        let mut zerodha_bytes = 0u64;
        let mut fyers_bytes = 0u64;
        let mut dhan_cnt = 0usize;
        let mut zerodha_cnt = 0usize;
        let mut fyers_cnt = 0usize;

        let members: Vec<ScreenerMemberDto> = plan
            .members
            .iter()
            .enumerate()
            .map(|(idx, m)| {
                hasher.update(&m.instrument_key.0.to_le_bytes());
                hasher.update(&[m.tier as u8]);
                hasher.update(&[m.pin_reason as u8]);
                let c = cand_map.get(&m.instrument_key.0);
                let seg = c.map_or("Zerodha · Stocks", |x| x.broker_segment.as_str());
                let daily_b = c.map_or(3_000_000, |x| x.est_daily_bytes);
                let five_yr_b = c.map_or(700_000_000, |x| x.est_five_yr_bytes);
                if m.tier == UniverseTier::TierAFullL5 {
                    if seg.contains("Dhan") {
                        dhan_bytes += daily_b;
                        dhan_cnt += 1;
                    } else if seg.contains("Zerodha") {
                        zerodha_bytes += daily_b;
                        zerodha_cnt += 1;
                    } else {
                        fyers_bytes += daily_b;
                        fyers_cnt += 1;
                    }
                }
                let open_pos = inner.open_positions.get(&m.instrument_key.0).cloned();
                let pending_demotion = inner.pending_demotions.contains(&m.instrument_key.0);
                let pending_approval_lock =
                    inner.pending_approval_locks.contains(&m.instrument_key.0);
                let manual_excluded = inner.manual_excludes.contains_key(&m.instrument_key.0);
                let system_protected = m.pin_reason.is_system_protected() || pending_approval_lock;
                let lot_margin = c.map_or(0, |x| x.lot_margin_paise);
                let free_cash = c.map_or(0, |x| x.broker_free_cash_paise);
                let is_swap_out = queued_swaps
                    .iter()
                    .any(|s| s.out_canonical_id == m.canonical_id);
                let slot_status_label = if pending_demotion {
                    "PENDING DEMOTION".to_string()
                } else if is_swap_out {
                    "OUT -> CHALLENGER".to_string()
                } else if m.pin_reason == PinReason::OpenPos {
                    "PINNED · OPEN TRADE".to_string()
                } else if m.pin_reason == PinReason::LiveCert {
                    "PINNED · LIVE CERT".to_string()
                } else if m.pin_reason == PinReason::ShadowSlot {
                    "PINNED · SHADOW".to_string()
                } else if m.pin_reason == PinReason::OperatorPin {
                    "PINNED BY YOU".to_string()
                } else if m.tier == UniverseTier::TierAFullL5 {
                    "READY · STANDBY".to_string()
                } else {
                    "BACKUP WATCHLIST".to_string()
                };
                let four = c.map_or(
                    FourPillarScoreDto {
                        liquidity_bps: m.composite_score_bps,
                        volatility_bps: m.composite_score_bps,
                        tight_spreads_bps: m.composite_score_bps,
                        clean_trend_bps: m.composite_score_bps,
                    },
                    |x| four_pillars_from_seven(&x.factors),
                );
                let age_days = c.map_or(0, |x| x.backup_age_days);
                ScreenerMemberDto {
                    canonical_id: m.canonical_id.clone(),
                    instrument_key: m.instrument_key.0,
                    symbol_short: c
                        .map_or_else(|| m.canonical_id.clone(), |x| x.symbol_short.clone()),
                    subtitle: c.map_or_else(String::new, |x| x.subtitle.clone()),
                    rank: idx + 1,
                    broker_segment: seg.to_string(),
                    tier: tier_label(m.tier).to_string(),
                    composite_score_bps: m.composite_score_bps,
                    pin_reason: pin_label(m.pin_reason).to_string(),
                    system_protected,
                    pending_demotion,
                    pending_approval_lock,
                    manual_excluded,
                    dwell_days: m.dwell_days,
                    turnover_20d_paise: c.map_or(0, |x| x.turnover_20d_paise),
                    median_spread_bps: c.map_or(0, |x| x.median_spread_bps),
                    spread_vs_market_pct_bps: c.map_or(0, |x| x.spread_vs_market_pct_bps),
                    slippage_savings_paise: c.map_or(0, |x| x.slippage_savings_paise),
                    win_rate_bps: c.map_or(0, |x| x.win_rate_bps),
                    est_daily_bytes: daily_b,
                    est_five_yr_bytes: five_yr_b,
                    lot_margin_paise: lot_margin,
                    broker_free_cash_paise: free_cash,
                    can_fund: free_cash >= lot_margin,
                    open_position_summary: open_pos,
                    slot_status_label,
                    plain_explainer: c.map_or_else(String::new, |x| x.plain_explainer.clone()),
                    monthly_win_history: c.map_or_else(Vec::new, |x| x.monthly_win_history.clone()),
                    backup_age_days: age_days,
                    backup_compacted_180d: age_days > 180,
                    four_pillar_bps: four,
                }
            })
            .collect();

        let excluded_count = inner
            .candidates
            .iter()
            .filter(|c| {
                let k = InstrumentKey::from_canonical_str(&c.canonical_id).0;
                c.disqualifier_reason.is_some() || inner.manual_excludes.contains_key(&k)
            })
            .count();

        let digest = hasher.finalize();
        let mut raw_hash = [0u8; 32];
        raw_hash.copy_from_slice(digest.as_bytes());

        let dto = ScreenerUniverseDto {
            run_id: inner.run_id,
            universe_hash: digest.to_hex().to_string(),
            updated_at: inner.updated_at.clone(),
            universe_status: if members.is_empty() {
                "FIRST_TIME_EMPTY".to_string()
            } else {
                "ACTIVE_LOCKED".to_string()
            },
            next_review_ist: "Sat 09:00 IST".to_string(),
            next_review_countdown: "IN 2d 18h".to_string(),
            tier_a_used: plan.tier_a_count,
            tier_a_cap: inner.budget.tier_a_cap,
            tier_b_used: plan.tier_b_count,
            tier_b_cap: inner.budget.tier_b_cap,
            tier_c_used: plan.tier_c_count,
            tier_c_cap: inner.budget.tier_c_cap,
            pinned_saturation_warn: plan.emit_p1_pinned_saturation,
            broker_cards: vec![
                ScreenerBrokerCardDto {
                    broker_key: "dhan".to_string(),
                    display_name: "Dhan · F&O".to_string(),
                    top_picks_count: dhan_cnt,
                    top20_queue_label: "Top-20 Queue".to_string(),
                    active_trade_symbol: "NIFTY 50".to_string(),
                    available_cash_paise: 48_200_000,
                    can_fund: true,
                    daily_data_bytes: dhan_bytes,
                    updated_ago_secs: 4,
                    description: "Index & stock options/futures ONLY route through Dhan (MIS intraday). Up to 20 ranked conviction ideas allocated by live funds.".to_string(),
                },
                ScreenerBrokerCardDto {
                    broker_key: "zerodha".to_string(),
                    display_name: "Zerodha · Stocks".to_string(),
                    top_picks_count: zerodha_cnt,
                    top20_queue_label: "Top-20 Queue".to_string(),
                    active_trade_symbol: "RELIANCE".to_string(),
                    available_cash_paise: 61_540_000,
                    can_fund: true,
                    daily_data_bytes: zerodha_bytes,
                    updated_ago_secs: 4,
                    description: "NSE cash stocks ONLY route through Zerodha. Keeps tax records clean and broker risk isolated.".to_string(),
                },
                ScreenerBrokerCardDto {
                    broker_key: "fyers".to_string(),
                    display_name: "Fyers · Commodities".to_string(),
                    top_picks_count: fyers_cnt,
                    top20_queue_label: "Top-20 Queue".to_string(),
                    active_trade_symbol: "GOLDM".to_string(),
                    available_cash_paise: 34_000_000,
                    can_fund: true,
                    daily_data_bytes: fyers_bytes,
                    updated_ago_secs: 4,
                    description: "MCX metals & energy ONLY route through Fyers. Evening session tracked through 23:00 IST.".to_string(),
                },
            ],
            funnel: ScreenerFunnelDto {
                market_universe_count: 2_418,
                active_top20_cap: 52,
                active_tier_a_count: plan.tier_a_count,
                watchlist_backup_count: plan.tier_b_count,
                excluded_count,
            },
            storage_budget: ScreenerStorageBudgetDto {
                live_annual_mb: 15_000,
                five_yr_bootstrap_mb: 29_000,
                ssd_cap_mb: 45_000,
                current_five_yr_used_mb: 28_400,
                projected_annual_mb: if inner.trim_guard_active { 14_800 } else { 16_200 },
                trim_guard_active: inner.trim_guard_active,
                raw_buffer_days: inner.raw_buffer_days,
                losing_trials_ttl_days: 90,
                outer_wing_aged_days: 90,
                tier_b_aged_days: 180,
            },
            weights: ScreenerWeightsDto {
                liquidity_bps: inner.weights.liquidity_bps,
                volatility_bps: inner.weights.volatility_bps,
                tight_spreads_bps: inner.weights.tight_spreads_bps,
                clean_trend_bps: inner.weights.clean_trend_bps,
                applies_at_label: "Saturday 09:00 IST".to_string(),
                seven_factor_sum_bps: seven_weights.sum(),
            },
            queued_swaps,
            review_guards: vec![
                ScreenerReviewGuardDto {
                    guard_id: "weekly-swap".to_string(),
                    guard_name: "Weekly Swap Queue".to_string(),
                    status_label: "1 QUEUED".to_string(),
                    severity: "info".to_string(),
                    protection_summary: "Holds TCS -> TATAMOTORS until Saturday 09:00 IST".to_string(),
                    last_checked_ist: "Thu 14:22:08".to_string(),
                },
                ScreenerReviewGuardDto {
                    guard_id: "low-liquidity".to_string(),
                    guard_name: "Low Liquidity Drop".to_string(),
                    status_label: "ZEEL REMOVED".to_string(),
                    severity: "warn".to_string(),
                    protection_summary: "Blocks symbols below ₹50 Cr avg daily turnover (EQ) / safety floor".to_string(),
                    last_checked_ist: "Thu 09:20:00".to_string(),
                },
                ScreenerReviewGuardDto {
                    guard_id: "stock-ban".to_string(),
                    guard_name: "Exchange Stock Ban".to_string(),
                    status_label: "SAIL PAUSED".to_string(),
                    severity: "danger".to_string(),
                    protection_summary: "Prevents new F&O entries on NSE MWPL >95% ban list".to_string(),
                    last_checked_ist: "Thu 08:30:02".to_string(),
                },
                ScreenerReviewGuardDto {
                    guard_id: "storage-trim".to_string(),
                    guard_name: "Storage Trim Guard".to_string(),
                    status_label: if inner.trim_guard_active {
                        format!("TRIMMED TO {}d", inner.raw_buffer_days)
                    } else {
                        "MONITORING".to_string()
                    },
                    severity: "warn".to_string(),
                    protection_summary: "Cleans >90d losing trials to stay strictly under 45 GB cap".to_string(),
                    last_checked_ist: "Thu 02:15:11".to_string(),
                },
                ScreenerReviewGuardDto {
                    guard_id: "cash-lot-size".to_string(),
                    guard_name: "Broker Cash vs Lot Size".to_string(),
                    status_label: "CHECKED".to_string(),
                    severity: "ok".to_string(),
                    protection_summary: "Requires 100% free cash cushion before activating a lot".to_string(),
                    last_checked_ist: "Thu 14:22:04".to_string(),
                },
            ],
            members,
        };
        (dto, raw_hash)
    }

    /// Return searchable symbol titles for `Cmd+K` global command palette (`GET /api/v1/search`).
    pub async fn search_symbols(
        &self,
        needle: &str,
        limit: usize,
    ) -> Vec<(String, String, String)> {
        let guard = self.inner.read().await;
        let q = needle.trim().to_ascii_lowercase();
        guard
            .candidates
            .iter()
            .filter(|c| {
                c.disqualifier_reason.is_none()
                    && (q.is_empty()
                        || c.symbol_short.to_ascii_lowercase().contains(&q)
                        || c.canonical_id.to_ascii_lowercase().contains(&q)
                        || c.broker_segment.to_ascii_lowercase().contains(&q))
            })
            .take(limit)
            .map(|c| {
                (
                    c.symbol_short.clone(),
                    format!("{} · {}", c.broker_segment, c.subtitle),
                    "symbol_picker".to_string(),
                )
            })
            .collect()
    }
}

fn require_totp_step_up(auth: &AuthGatewayState, headers: &HeaderMap) -> Result<(), Response> {
    let code = headers
        .get("x-totp-code")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if code.trim().is_empty() {
        return Err(ErrorBody::new(
            StatusCode::FORBIDDEN,
            "ERR_TOTP_REQUIRED",
            "6-digit phone code (X-TOTP-Code) required for this Symbol Picker change.",
            None,
        )
        .into_response());
    }
    auth.verify_step_up_code(code).map_err(|msg| {
        ErrorBody::new(StatusCode::FORBIDDEN, "ERR_TOTP_INVALID", msg, None).into_response()
    })
}

fn actor_name(ext_principal: Option<Extension<AuthPrincipal>>) -> String {
    ext_principal
        .map(|Extension(p)| p.subject)
        .unwrap_or_else(|| "operator".to_string())
}

#[utoipa::path(
    get,
    path = "/api/v1/screener/universe",
    params(ScreenerUniverseQuery),
    responses((status = 200, description = "Active screened universe tiers, broker cards, funnel, storage & pinned symbols", body = ScreenerUniverseDto))
)]
async fn get_screener_universe<S>(
    State(state): State<S>,
    Query(query): Query<ScreenerUniverseQuery>,
) -> Json<ScreenerUniverseDto>
where
    ScreenerGatewayState: FromRef<S>,
{
    let screener = ScreenerGatewayState::from_ref(&state);
    let guard = screener.inner.read().await;
    let (mut dto, _) = ScreenerGatewayState::snapshot_from_inner(&guard);
    if query.tier.is_some()
        || query.broker.is_some()
        || query.pinned_only == Some(true)
        || query.search.is_some()
    {
        let tier_f = query.tier.as_deref().map(str::to_ascii_uppercase);
        let broker_f = query.broker.as_deref().map(str::to_ascii_lowercase);
        let search_f = query
            .search
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());
        dto.members.retain(|m| {
            let tier_ok = tier_f
                .as_deref()
                .is_none_or(|t| m.tier.to_ascii_uppercase().contains(t));
            let broker_ok = broker_f
                .as_deref()
                .is_none_or(|b| m.broker_segment.to_ascii_lowercase().contains(b));
            let pin_ok = query.pinned_only != Some(true) || m.pin_reason != "NONE";
            let search_ok = search_f.as_deref().is_none_or(|q| {
                m.symbol_short.to_ascii_lowercase().contains(q)
                    || m.canonical_id.to_ascii_lowercase().contains(q)
                    || m.subtitle.to_ascii_lowercase().contains(q)
            });
            tier_ok && broker_ok && pin_ok && search_ok
        });
    }
    Json(dto)
}

#[utoipa::path(
    get,
    path = "/api/v1/screener/scores",
    params(ScreenerScoresQuery),
    responses((status = 200, description = "Seven-factor integer bps score breakdown", body = ScreenerScoresDto))
)]
async fn get_screener_scores<S>(
    State(state): State<S>,
    Query(query): Query<ScreenerScoresQuery>,
) -> Json<ScreenerScoresDto>
where
    ScreenerGatewayState: FromRef<S>,
{
    let screener = ScreenerGatewayState::from_ref(&state);
    let guard = screener.inner.read().await;
    let raw: Vec<(String, SevenFactorBps)> = guard
        .candidates
        .iter()
        .map(|c| (c.canonical_id.clone(), c.factors.clone()))
        .collect();
    let ranked = score_and_rank_candidates(&raw, guard.weights.to_seven_factor_weights());
    let cand_map: BTreeMap<u64, &SeededCandidate> = guard
        .candidates
        .iter()
        .map(|c| (InstrumentKey::from_canonical_str(&c.canonical_id).0, c))
        .collect();
    let u_filter = query
        .underlying
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let min_s = query.min_score.unwrap_or(0);
    let limit = query.limit.unwrap_or(200).clamp(1, 200);

    let scores = ranked
        .iter()
        .filter(|r| {
            let score_ok = r.composite_score_bps >= min_s;
            let u_ok = u_filter.as_deref().is_none_or(|q| {
                r.canonical_id.to_ascii_lowercase().contains(q)
                    || cand_map
                        .get(&r.instrument_key.0)
                        .is_some_and(|c| c.symbol_short.to_ascii_lowercase().contains(q))
            });
            score_ok && u_ok
        })
        .take(limit)
        .map(|r| {
            let c = cand_map.get(&r.instrument_key.0);
            ScreenerScoreRowDto {
                canonical_id: r.canonical_id.clone(),
                symbol_short: c.map_or_else(|| r.canonical_id.clone(), |x| x.symbol_short.clone()),
                instrument_key: r.instrument_key.0,
                composite_score_bps: r.composite_score_bps,
                tie_break_hash: r.tie_break_hash,
                factors: ScreenerFactorsDto::from(&r.factors),
                four_pillar_bps: four_pillars_from_seven(&r.factors),
                disqualifier_reason: c.and_then(|x| {
                    x.disqualifier_reason.clone().or_else(|| {
                        guard
                            .manual_excludes
                            .contains_key(&r.instrument_key.0)
                            .then(|| "MANUAL_EXCLUDE".to_string())
                    })
                }),
            }
        })
        .collect();
    Json(ScreenerScoresDto {
        run_id: query.run_id.unwrap_or(guard.run_id),
        scores,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/screener/runs",
    params(ScreenerRunsQuery),
    responses((status = 200, description = "Recent screener run audit history", body = Vec<ScreenerRunHistoryItemDto>))
)]
async fn list_screener_runs<S>(
    State(state): State<S>,
    Query(query): Query<ScreenerRunsQuery>,
) -> Json<Vec<ScreenerRunHistoryItemDto>>
where
    ScreenerGatewayState: FromRef<S>,
{
    let screener = ScreenerGatewayState::from_ref(&state);
    let guard = screener.inner.read().await;
    let limit = query.limit.unwrap_or(20).clamp(1, 100);
    Json(guard.run_history.iter().take(limit).cloned().collect())
}

#[utoipa::path(
    post,
    path = "/api/v1/screener/runs",
    request_body = Option<TriggerScreenerRunRequest>,
    responses((status = 200, description = "Manual universe scoring rerun or disk squeeze completed", body = ScreenerRunAckDto))
)]
async fn trigger_screener_run<S>(
    State(state): State<S>,
    ext_principal: Option<Extension<AuthPrincipal>>,
    headers: HeaderMap,
    body: Option<Json<TriggerScreenerRunRequest>>,
) -> Response
where
    ScreenerGatewayState: FromRef<S>,
    Arc<dyn AuditStore>: FromRef<S>,
{
    let started = Instant::now();
    let screener = ScreenerGatewayState::from_ref(&state);
    let audit = Arc::<dyn AuditStore>::from_ref(&state);
    let actor = actor_name(ext_principal);
    let req = body.map(|Json(b)| b).unwrap_or_default();
    let run_kind = req
        .run_kind
        .as_deref()
        .unwrap_or("MANUAL_DRY_RUN")
        .trim()
        .to_ascii_uppercase();
    if !matches!(
        run_kind.as_str(),
        "DAILY_EOD" | "WEEKLY_REBALANCE" | "MANUAL_DRY_RUN" | "EMERGENCY_DISK_SQUEEZE"
    ) {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "run_kind must be DAILY_EOD, WEEKLY_REBALANCE, MANUAL_DRY_RUN, or EMERGENCY_DISK_SQUEEZE",
            None,
        )
        .into_response();
    }

    let idem_key = headers
        .get("x-idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let (ack, snap, raw_hash, disq_cnt, pinned_cnt) = {
        let mut guard = screener.inner.write().await;
        if let Some(ref k) = idem_key
            && !guard.idempotency_keys.insert(k.clone())
        {
            let (cur, _) = ScreenerGatewayState::snapshot_from_inner(&guard);
            return Json(ScreenerRunAckDto {
                run_id: cur.run_id,
                run_kind,
                universe_hash: cur.universe_hash,
                evaluated_symbols: guard.candidates.len(),
                tier_a_used: cur.tier_a_used,
                tier_b_used: cur.tier_b_used,
                tier_c_used: cur.tier_c_used,
                demoted_from_tier_b: Vec::new(),
            })
            .into_response();
        }
        guard.run_id = Uuid::now_v7();
        guard.updated_at = Utc::now().to_rfc3339();
        let mut demoted = Vec::new();
        if run_kind == "EMERGENCY_DISK_SQUEEZE" {
            let target_b = req.target_tier_b_cap.unwrap_or(18).clamp(4, 30);
            guard.budget.tier_b_cap = target_b;
            guard.trim_guard_active = true;
            guard.raw_buffer_days = 7;
            let raw: Vec<(String, SevenFactorBps)> = guard
                .candidates
                .iter()
                .filter(|c| c.disqualifier_reason.is_none())
                .map(|c| (c.canonical_id.clone(), c.factors.clone()))
                .collect();
            let ranked = score_and_rank_candidates(&raw, guard.weights.to_seven_factor_weights());
            let inc: Vec<IncumbentMember> = guard
                .candidates
                .iter()
                .filter(|c| c.disqualifier_reason.is_none())
                .map(|c| {
                    let key = InstrumentKey::from_canonical_str(&c.canonical_id);
                    IncumbentMember {
                        canonical_id: c.canonical_id.clone(),
                        instrument_key: key,
                        current_tier: UniverseTier::TierB1sL1,
                        dwell_days: 14,
                        pin_reason: guard.pins.get(&key.0).copied().unwrap_or(PinReason::None),
                    }
                })
                .collect();
            let plan = allocate_universe_tiers(&ranked, &inc, guard.budget);
            demoted = plan_emergency_disk_squeeze(&plan, target_b).demoted_from_tier_b;
        }

        let (snap, raw_hash) = ScreenerGatewayState::snapshot_from_inner(&guard);
        let total = guard.candidates.len();
        let disq = guard
            .candidates
            .iter()
            .filter(|c| c.disqualifier_reason.is_some())
            .count();
        let pinned = guard.pins.len();
        let daily_bytes: u64 = snap
            .members
            .iter()
            .filter(|m| m.tier == "TIER_A_FULL_L5")
            .map(|m| m.est_daily_bytes)
            .sum();
        guard.run_history.insert(
            0,
            ScreenerRunHistoryItemDto {
                run_id: snap.run_id,
                run_kind: run_kind.clone(),
                as_of_date: Utc::now().date_naive().to_string(),
                universe_hash: snap.universe_hash.clone(),
                evaluated_symbols: total,
                disqualified_count: disq,
                tier_a_used: snap.tier_a_used,
                tier_b_used: snap.tier_b_used,
                tier_c_used: snap.tier_c_used,
                est_daily_bytes: daily_bytes,
                status: "COMPLETED".to_string(),
                created_at: snap.updated_at.clone(),
            },
        );
        guard.run_history.truncate(50);
        let ack = ScreenerRunAckDto {
            run_id: snap.run_id,
            run_kind: run_kind.clone(),
            universe_hash: snap.universe_hash.clone(),
            evaluated_symbols: total,
            tier_a_used: snap.tier_a_used,
            tier_b_used: snap.tier_b_used,
            tier_c_used: snap.tier_c_used,
            demoted_from_tier_b: demoted,
        };
        (ack, snap, raw_hash, disq, pinned)
    };

    if let Some(pg) = &screener.pg {
        let daily_bytes: i64 = snap
            .members
            .iter()
            .filter(|m| m.tier == "TIER_A_FULL_L5")
            .map(|m| i64::try_from(m.est_daily_bytes).unwrap_or(0))
            .sum();
        let _ = pg
            .insert_run(
                ack.run_id,
                &run_kind,
                Utc::now().date_naive(),
                raw_hash,
                ack.evaluated_symbols as i32,
                disq_cnt as i32,
                ack.tier_a_used as i32,
                ack.tier_b_used as i32,
                ack.tier_c_used as i32,
                pinned_cnt as i32,
                daily_bytes,
                "COMPLETED",
                started.elapsed().as_millis() as i32,
            )
            .await;
    }
    screener.publish_snapshot_best_effort(&snap).await;

    let _ = audit
        .append_audit(NewAuditEntry {
            actor,
            action: "screener.run.triggered".to_string(),
            entity_type: "screener_run".to_string(),
            entity_id: ack.run_id.to_string(),
            payload: serde_json::json!({
                "run_kind": ack.run_kind,
                "universe_hash": ack.universe_hash,
                "evaluated_symbols": ack.evaluated_symbols,
            }),
        })
        .await;
    Json(ack).into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/screener/pins",
    request_body = PinSymbolRequest,
    responses(
        (status = 200, description = "Symbol pinned via OPERATOR_PIN", body = ScreenerPinAckDto),
        (status = 400, description = "Invalid symbol", body = ErrorBody),
        (status = 403, description = "Missing or invalid X-TOTP-Code", body = ErrorBody),
        (status = 404, description = "Unknown symbol", body = ErrorBody),
        (status = 422, description = "Hard disqualifier cannot be overridden by operator pin", body = ErrorBody)
    )
)]
async fn pin_screener_symbol<S>(
    State(state): State<S>,
    ext_principal: Option<Extension<AuthPrincipal>>,
    headers: HeaderMap,
    Json(req): Json<PinSymbolRequest>,
) -> Response
where
    ScreenerGatewayState: FromRef<S>,
    AuthGatewayState: FromRef<S>,
    Arc<dyn AuditStore>: FromRef<S>,
{
    let screener = ScreenerGatewayState::from_ref(&state);
    let auth = AuthGatewayState::from_ref(&state);
    let audit = Arc::<dyn AuditStore>::from_ref(&state);
    let actor = actor_name(ext_principal);

    if let Err(resp) = require_totp_step_up(&auth, &headers) {
        return resp;
    }

    let canonical = req.canonical_id.trim();
    if canonical.is_empty() || canonical.len() > 96 || req.note.len() > 500 {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "canonical_id must be 1..=96 chars and note <= 500 chars",
            None,
        )
        .into_response();
    }
    let key = InstrumentKey::from_canonical_str(canonical).0;
    let (ack, snap, seg_class, seg_label, score_bps, daily_b, five_yr_b) = {
        let mut guard = screener.inner.write().await;
        let Some(cand) = guard
            .candidates
            .iter()
            .find(|c| InstrumentKey::from_canonical_str(&c.canonical_id).0 == key)
            .cloned()
        else {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("symbol '{canonical}' is not in the active screener catalog"),
                None,
            )
            .into_response();
        };

        // FR-C22-07 / EC-C22-11: HARD disqualifiers are NEVER overridable via manual pin!
        if let Some(reason) = &cand.disqualifier_reason {
            drop(guard);
            let _ = audit
                .append_audit(NewAuditEntry {
                    actor,
                    action: "screener.symbol.pin_denied".to_string(),
                    entity_type: "screener_pin".to_string(),
                    entity_id: canonical.to_string(),
                    payload: serde_json::json!({
                        "reason": reason,
                        "code": ERR_HARD_DISQUALIFIER_NON_OVERRIDABLE,
                    }),
                })
                .await;
            return ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_HARD_DISQUALIFIER_NON_OVERRIDABLE,
                format!(
                    "Cannot pin {}: blocked by hard regulatory or liquidity rule ({reason}).",
                    cand.symbol_short
                ),
                None,
            )
            .into_response();
        }

        let existing = guard.pins.get(&key).copied().unwrap_or(PinReason::None);
        let final_pin = if existing.is_system_protected() {
            existing
        } else {
            guard.pins.insert(key, PinReason::OperatorPin);
            guard.manual_excludes.remove(&key);
            guard.pending_demotions.remove(&key);
            PinReason::OperatorPin
        };
        let (snap, _) = ScreenerGatewayState::snapshot_from_inner(&guard);
        let ack = ScreenerPinAckDto {
            canonical_id: canonical.to_string(),
            instrument_key: key,
            pin_reason: pin_label(final_pin).to_string(),
            pending_demotion: guard.pending_demotions.contains(&key),
            universe_hash: snap.universe_hash.clone(),
        };
        (
            ack,
            snap,
            cand.segment_class,
            cand.broker_segment,
            cand.factors.liquidity_turnover_bps,
            cand.est_daily_bytes,
            cand.est_five_yr_bytes,
        )
    };

    if let Some(pg) = &screener.pg {
        let (ex, sym) = split_canonical(&ack.canonical_id);
        let _ = pg
            .upsert_member(
                ex,
                sym,
                &ack.canonical_id,
                &seg_label,
                seg_class,
                "TIER_A_FULL_L5",
                8,
                "OPERATOR_PIN",
                score_bps,
                1,
                Some("OPERATOR_PIN"),
                false,
                false,
                Some(&actor),
                Some(req.note.as_str()),
                i64::try_from(daily_b).unwrap_or(0),
                i64::try_from(five_yr_b).unwrap_or(0),
                false,
                snap.run_id,
            )
            .await;
    }
    screener.publish_snapshot_best_effort(&snap).await;

    let _ = audit
        .append_audit(NewAuditEntry {
            actor,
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
    params(
        ("key" = String, Path, description = "Numeric InstrumentKey or canonical symbol ID"),
        UnpinQuery
    ),
    responses(
        (status = 200, description = "OPERATOR_PIN removed or queued after exit", body = ScreenerPinAckDto),
        (status = 403, description = "Missing or invalid X-TOTP-Code", body = ErrorBody),
        (status = 404, description = "Symbol not pinned", body = ErrorBody),
        (status = 409, description = "System-protected pin cannot be removed while active risk exists", body = ErrorBody)
    )
)]
async fn unpin_screener_symbol<S>(
    State(state): State<S>,
    ext_principal: Option<Extension<AuthPrincipal>>,
    headers: HeaderMap,
    Path(raw_key): Path<String>,
    Query(query): Query<UnpinQuery>,
) -> Response
where
    ScreenerGatewayState: FromRef<S>,
    AuthGatewayState: FromRef<S>,
    Arc<dyn AuditStore>: FromRef<S>,
{
    let screener = ScreenerGatewayState::from_ref(&state);
    let auth = AuthGatewayState::from_ref(&state);
    let audit = Arc::<dyn AuditStore>::from_ref(&state);
    let actor = actor_name(ext_principal);

    if let Err(resp) = require_totp_step_up(&auth, &headers) {
        return resp;
    }

    let key = raw_key
        .trim()
        .parse::<u64>()
        .unwrap_or_else(|_| InstrumentKey::from_canonical_str(raw_key.trim()).0);
    let queue_after_exit = query.queue_after_exit.unwrap_or(false);

    let (ack, snap, queued_mode) = {
        let mut guard = screener.inner.write().await;
        let current = guard.pins.get(&key).copied().unwrap_or(PinReason::None);
        let has_approval_lock = guard.pending_approval_locks.contains(&key);
        let protected = current.is_system_protected() || has_approval_lock;

        if protected && !queue_after_exit {
            let detail = guard.open_positions.get(&key).cloned().unwrap_or_else(|| {
                format!(
                    "protected by {}; close position or revoke approval first",
                    pin_label(current)
                )
            });
            return ErrorBody::new(StatusCode::CONFLICT, ERR_PIN_PROTECTED, detail, None)
                .with_instance(format!("/api/v1/screener/pins/{raw_key}"))
                .into_response();
        }
        if !current.is_pinned() && !has_approval_lock {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                "symbol does not have an active operator pin",
                None,
            )
            .into_response();
        }

        let canonical = guard
            .candidates
            .iter()
            .find(|c| InstrumentKey::from_canonical_str(&c.canonical_id).0 == key)
            .map_or_else(|| raw_key.clone(), |c| c.canonical_id.clone());

        let pending_demotion = if protected && queue_after_exit {
            guard.pending_demotions.insert(key);
            true
        } else {
            guard.pins.remove(&key);
            guard.pending_demotions.remove(&key);
            false
        };
        let (snap, _) = ScreenerGatewayState::snapshot_from_inner(&guard);
        let ack = ScreenerPinAckDto {
            canonical_id: canonical,
            instrument_key: key,
            pin_reason: if pending_demotion {
                pin_label(current).to_string()
            } else {
                "NONE".to_string()
            },
            pending_demotion,
            universe_hash: snap.universe_hash.clone(),
        };
        (ack, snap, pending_demotion)
    };

    screener.publish_snapshot_best_effort(&snap).await;

    let _ = audit
        .append_audit(NewAuditEntry {
            actor,
            action: if queued_mode {
                "screener.symbol.unpin_queued_after_exit".to_string()
            } else {
                "screener.symbol.unpinned".to_string()
            },
            entity_type: "screener_pin".to_string(),
            entity_id: ack.canonical_id.clone(),
            payload: serde_json::json!({
                "instrument_key": ack.instrument_key,
                "pending_demotion": ack.pending_demotion,
            }),
        })
        .await;
    Json(ack).into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/screener/exclude",
    request_body = ExcludeSymbolRequest,
    responses(
        (status = 200, description = "Symbol excluded (fail-safe tightening, TOTP-free)", body = ScreenerExcludeAckDto),
        (status = 400, description = "Invalid input", body = ErrorBody),
        (status = 404, description = "Unknown symbol", body = ErrorBody),
        (status = 409, description = "Open position or approval lock prevents immediate exclusion", body = ErrorBody)
    )
)]
async fn exclude_screener_symbol<S>(
    State(state): State<S>,
    ext_principal: Option<Extension<AuthPrincipal>>,
    Json(req): Json<ExcludeSymbolRequest>,
) -> Response
where
    ScreenerGatewayState: FromRef<S>,
    Arc<dyn AuditStore>: FromRef<S>,
{
    let screener = ScreenerGatewayState::from_ref(&state);
    let audit = Arc::<dyn AuditStore>::from_ref(&state);
    let actor = actor_name(ext_principal);
    let canonical = req.canonical_id.trim();
    let reason = req.reason.trim();
    if canonical.is_empty() || canonical.len() > 96 || reason.is_empty() || reason.len() > 500 {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "canonical_id (1..=96) and reason (1..=500) are required",
            None,
        )
        .into_response();
    }

    let key = InstrumentKey::from_canonical_str(canonical).0;
    let (ack, snap, seg_class, seg_label, score_bps, daily_b, five_yr_b, has_appr) = {
        let mut guard = screener.inner.write().await;
        let Some(cand) = guard
            .candidates
            .iter()
            .find(|c| InstrumentKey::from_canonical_str(&c.canonical_id).0 == key)
            .cloned()
        else {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("symbol '{canonical}' not found"),
                None,
            )
            .into_response();
        };

        let pin = guard.pins.get(&key).copied().unwrap_or(PinReason::None);
        let has_appr = guard.pending_approval_locks.contains(&key);
        let locked = pin.is_system_protected() || has_appr;
        if locked && !req.queue_after_exit {
            let msg = guard.open_positions.get(&key).cloned().unwrap_or_else(|| {
                format!(
                    "{} holds an active lock and cannot be excluded until flat.",
                    cand.symbol_short
                )
            });
            return ErrorBody::new(StatusCode::CONFLICT, ERR_PIN_PROTECTED, msg, None)
                .into_response();
        }

        guard.manual_excludes.insert(key, reason.to_string());
        let pending_demotion = if locked && req.queue_after_exit {
            guard.pending_demotions.insert(key);
            true
        } else {
            guard.pins.remove(&key);
            guard.pending_demotions.remove(&key);
            false
        };
        let (snap, _) = ScreenerGatewayState::snapshot_from_inner(&guard);
        let ack = ScreenerExcludeAckDto {
            canonical_id: cand.canonical_id.clone(),
            instrument_key: key,
            manual_excluded: true,
            pending_demotion,
            universe_hash: snap.universe_hash.clone(),
        };
        (
            ack,
            snap,
            cand.segment_class,
            cand.broker_segment,
            cand.factors.liquidity_turnover_bps,
            cand.est_daily_bytes,
            cand.est_five_yr_bytes,
            has_appr,
        )
    };

    if let Some(pg) = &screener.pg {
        let (ex, sym) = split_canonical(&ack.canonical_id);
        let _ = pg
            .upsert_member(
                ex,
                sym,
                &ack.canonical_id,
                &seg_label,
                seg_class,
                "TIER_C_1M_BARS",
                0,
                "SCORE_PROMOTION",
                score_bps,
                0,
                ack.pending_demotion.then_some("OPEN_POSITION"),
                ack.pending_demotion,
                true,
                Some(&actor),
                Some(reason),
                i64::try_from(daily_b).unwrap_or(0),
                i64::try_from(five_yr_b).unwrap_or(0),
                has_appr,
                snap.run_id,
            )
            .await;
    }
    screener.publish_snapshot_best_effort(&snap).await;

    let _ = audit
        .append_audit(NewAuditEntry {
            actor,
            action: "screener.symbol.excluded".to_string(),
            entity_type: "screener_exclude".to_string(),
            entity_id: ack.canonical_id.clone(),
            payload: serde_json::json!({
                "reason": reason,
                "pending_demotion": ack.pending_demotion,
            }),
        })
        .await;
    Json(ack).into_response()
}

#[utoipa::path(
    delete,
    path = "/api/v1/screener/exclude/{key}",
    params(("key" = String, Path, description = "Numeric InstrumentKey or canonical symbol ID")),
    responses(
        (status = 200, description = "Operator manual exclusion removed", body = ScreenerExcludeAckDto),
        (status = 404, description = "No manual exclusion active", body = ErrorBody)
    )
)]
async fn clear_screener_exclude<S>(
    State(state): State<S>,
    ext_principal: Option<Extension<AuthPrincipal>>,
    Path(raw_key): Path<String>,
) -> Response
where
    ScreenerGatewayState: FromRef<S>,
    Arc<dyn AuditStore>: FromRef<S>,
{
    let screener = ScreenerGatewayState::from_ref(&state);
    let audit = Arc::<dyn AuditStore>::from_ref(&state);
    let actor = actor_name(ext_principal);
    let key = raw_key
        .trim()
        .parse::<u64>()
        .unwrap_or_else(|_| InstrumentKey::from_canonical_str(raw_key.trim()).0);

    let (ack, snap) = {
        let mut guard = screener.inner.write().await;
        if guard.manual_excludes.remove(&key).is_none() {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                "symbol does not have an active operator exclusion",
                None,
            )
            .into_response();
        }
        guard.pending_demotions.remove(&key);
        let canonical = guard
            .candidates
            .iter()
            .find(|c| InstrumentKey::from_canonical_str(&c.canonical_id).0 == key)
            .map_or_else(|| raw_key.clone(), |c| c.canonical_id.clone());
        let (snap, _) = ScreenerGatewayState::snapshot_from_inner(&guard);
        let ack = ScreenerExcludeAckDto {
            canonical_id: canonical,
            instrument_key: key,
            manual_excluded: false,
            pending_demotion: false,
            universe_hash: snap.universe_hash.clone(),
        };
        (ack, snap)
    };
    screener.publish_snapshot_best_effort(&snap).await;

    let _ = audit
        .append_audit(NewAuditEntry {
            actor,
            action: "screener.symbol.exclude_cleared".to_string(),
            entity_type: "screener_exclude".to_string(),
            entity_id: ack.canonical_id.clone(),
            payload: serde_json::json!({ "instrument_key": ack.instrument_key }),
        })
        .await;
    Json(ack).into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/screener/tier-budgets",
    responses((status = 200, description = "Tier counts, storage budget and per-symbol 5-year disk footprint", body = ScreenerTierBudgetsDto))
)]
async fn get_screener_tier_budgets<S>(State(state): State<S>) -> Json<ScreenerTierBudgetsDto>
where
    ScreenerGatewayState: FromRef<S>,
{
    let screener = ScreenerGatewayState::from_ref(&state);
    let guard = screener.inner.read().await;
    let (dto, _) = ScreenerGatewayState::snapshot_from_inner(&guard);
    let per_symbol_disk = dto
        .members
        .iter()
        .map(|m| SymbolDiskFootprintDto {
            canonical_id: m.canonical_id.clone(),
            symbol_short: m.symbol_short.clone(),
            broker_segment: m.broker_segment.clone(),
            tier: m.tier.clone(),
            est_daily_bytes: m.est_daily_bytes,
            est_five_yr_bytes: m.est_five_yr_bytes,
            pin_reason: m.pin_reason.clone(),
            system_protected: m.system_protected,
            open_position_summary: m.open_position_summary.clone(),
        })
        .collect();
    Json(ScreenerTierBudgetsDto {
        tier_a_used: dto.tier_a_used,
        tier_a_cap: dto.tier_a_cap,
        tier_b_used: dto.tier_b_used,
        tier_b_cap: dto.tier_b_cap,
        tier_c_used: dto.tier_c_used,
        tier_c_cap: dto.tier_c_cap,
        storage_budget: dto.storage_budget,
        per_symbol_disk,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/screener/excluded",
    params(ScreenerExcludedQuery),
    responses((status = 200, description = "Excluded and blocked instruments (PCA/T2T/ASM/GSM/MCX Agri/F&O Ban/Manual)", body = ScreenerExcludedRespDto))
)]
async fn get_screener_excluded<S>(
    State(state): State<S>,
    Query(query): Query<ScreenerExcludedQuery>,
) -> Json<ScreenerExcludedRespDto>
where
    ScreenerGatewayState: FromRef<S>,
{
    let screener = ScreenerGatewayState::from_ref(&state);
    let guard = screener.inner.read().await;
    let mut items = Vec::new();
    for c in &guard.candidates {
        if let Some(reason) = &c.disqualifier_reason {
            let (category, severity) = match reason.as_str() {
                "PCA_RESTRICTED" => ("Periodic Call Auction (PCA)", "HARD_BLOCK"),
                "T2T_SEGMENT" => ("Trade-to-Trade (BE Series)", "HARD_BLOCK"),
                "ASM_STAGE_ACTIVE" => ("ASM Stage II / GSM", "HARD_BLOCK"),
                "MCX_AGRI_EXCLUDED" => ("MCX Agricultural Contract", "HARD_BLOCK"),
                "DISQ_SURVEILLANCE_FNO_BAN" => ("F&O MWPL Ban (>95% OI)", "TEMP_BAN"),
                "LOW_MEDIAN_TURNOVER_20D" => ("Low Liquidity (<Floor)", "TEMP_BAN"),
                _ => ("Regulatory Filter", "HARD_BLOCK"),
            };
            items.push(ScreenerExcludedItemDto {
                symbol: c.symbol_short.clone(),
                canonical_id: Some(c.canonical_id.clone()),
                category: category.to_string(),
                reason_code: reason.clone(),
                segment: c.broker_segment.clone(),
                block_severity: severity.to_string(),
                effective_at_ist: "2026-12-30 07:30 IST".to_string(),
                plain_english_reason: c.plain_explainer.clone(),
                operator_removable: false,
            });
        }
    }
    for (k, reason) in &guard.manual_excludes {
        if let Some(c) = guard
            .candidates
            .iter()
            .find(|x| InstrumentKey::from_canonical_str(&x.canonical_id).0 == *k)
        {
            items.push(ScreenerExcludedItemDto {
                symbol: c.symbol_short.clone(),
                canonical_id: Some(c.canonical_id.clone()),
                category: "Operator Manual Exclude".to_string(),
                reason_code: "MANUAL_EXCLUDE".to_string(),
                segment: c.broker_segment.clone(),
                block_severity: "OPERATOR_EXCLUDE".to_string(),
                effective_at_ist: Utc::now().format("%Y-%m-%d %H:%M IST").to_string(),
                plain_english_reason: reason.clone(),
                operator_removable: true,
            });
        }
    }

    let r_filter = query
        .reason
        .as_deref()
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty() && s != "ALL");
    let s_filter = query
        .search
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    items.retain(|it| {
        let r_ok = r_filter.as_deref().is_none_or(|f| {
            it.reason_code.to_ascii_uppercase().contains(f)
                || it.category.to_ascii_uppercase().contains(f)
                || it.block_severity.to_ascii_uppercase().contains(f)
        });
        let s_ok = s_filter.as_deref().is_none_or(|q| {
            it.symbol.to_ascii_lowercase().contains(q)
                || it.plain_english_reason.to_ascii_lowercase().contains(q)
        });
        r_ok && s_ok
    });

    let hard_blocks = items
        .iter()
        .filter(|i| i.block_severity == "HARD_BLOCK")
        .count();
    let temp_bans = items
        .iter()
        .filter(|i| i.block_severity == "TEMP_BAN")
        .count();
    let manual_excludes = items
        .iter()
        .filter(|i| i.block_severity == "OPERATOR_EXCLUDE")
        .count();

    Json(ScreenerExcludedRespDto {
        total: items.len(),
        hard_blocks,
        temp_bans,
        manual_excludes,
        shortable_eq_callout: "On Zerodha MIS, intraday short entries are allowed strictly on approved liquid non-PCA equities and auto-flatten by 15:10 IST to avoid NSE's 20% auction penalty.".to_string(),
        items,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/screener/fno-history",
    params(FnoHistoryQuery),
    responses((status = 200, description = "2021-2026 F&O lot-size transitions, SEBI thresholds & point-in-time membership", body = ScreenerFnoHistoryRespDto))
)]
async fn get_screener_fno_history(
    Query(query): Query<FnoHistoryQuery>,
) -> Json<ScreenerFnoHistoryRespDto> {
    let pre = sebi_fo_thresholds_as_of(tf_rules::seeds::ist_midnight_ns(2024, 1, 1));
    let post = sebi_fo_thresholds_as_of(tf_rules::seeds::ist_midnight_ns(2024, 9, 1));

    let all_lots = lot_size_rules_2021_2026().unwrap_or_default();
    let count_for = |sym: &str| all_lots.iter().filter(|r| r.underlying == sym).count();

    let mut lot_transitions = vec![
        LotTransitionRowDto {
            label: "NIFTY (NSE Index)".to_string(),
            exchange: "NSE".to_string(),
            era_1: "50 -> 25 (Apr 24)".to_string(),
            era_2: "25 -> 75 (Nov 24)".to_string(),
            era_3: "75 -> 65 (Dec 25)".to_string(),
            expiry_cadence: "Tue Weekly/Monthly".to_string(),
            rule_count: count_for("NIFTY"),
        },
        LotTransitionRowDto {
            label: "BANKNIFTY (NSE)".to_string(),
            exchange: "NSE".to_string(),
            era_1: "25 -> 15 (Jul 23)".to_string(),
            era_2: "15 -> 30 (Nov 24)".to_string(),
            era_3: "30 -> 35 -> 30 (2025)".to_string(),
            expiry_cadence: "Monthly Only (Tue)".to_string(),
            rule_count: count_for("BANKNIFTY"),
        },
        LotTransitionRowDto {
            label: "FINNIFTY (NSE)".to_string(),
            exchange: "NSE".to_string(),
            era_1: "40 -> 25 (Aug 24)".to_string(),
            era_2: "25 -> 65 (Nov 24)".to_string(),
            era_3: "65 -> 60 (Dec 25)".to_string(),
            expiry_cadence: "Monthly Only (Tue)".to_string(),
            rule_count: count_for("FINNIFTY"),
        },
        LotTransitionRowDto {
            label: "MIDCPNIFTY (NSE)".to_string(),
            exchange: "NSE".to_string(),
            era_1: "75 -> 50".to_string(),
            era_2: "50 -> 120 (Nov 24)".to_string(),
            era_3: "120 -> 140 -> 120 (2025)".to_string(),
            expiry_cadence: "Monthly Only (Tue)".to_string(),
            rule_count: count_for("MIDCPNIFTY"),
        },
        LotTransitionRowDto {
            label: "SENSEX (BSE Index)".to_string(),
            exchange: "BSE".to_string(),
            era_1: "10 (2023-24)".to_string(),
            era_2: "10 -> 20 (Nov 24)".to_string(),
            era_3: "20 -> 25 (Jan 27+)".to_string(),
            expiry_cadence: "Thu Weekly/Monthly".to_string(),
            rule_count: count_for("SENSEX"),
        },
        LotTransitionRowDto {
            label: "MCX GOLDM / CRUDEOILM".to_string(),
            exchange: "MCX".to_string(),
            era_1: "100g / 10 BBL".to_string(),
            era_2: "Stable".to_string(),
            era_3: "SILVERM 5kg · NG Mini 250".to_string(),
            expiry_cadence: "Non-Agri 09:00-23:00".to_string(),
            rule_count: count_for("GOLDM") + count_for("CRUDEOILM"),
        },
    ];

    let mut membership_events: Vec<FoMembershipEventDto> = fo_membership_intervals_2021_2026()
        .unwrap_or_default()
        .into_iter()
        .map(|m| FoMembershipEventDto {
            symbol: m.symbol,
            isin: m.isin,
            exchange: format!("{:?}", m.exchange).to_ascii_uppercase(),
            circular_ref: m.circular_ref,
            exit_reason: m.exit_reason,
        })
        .collect();

    if let Some(u) = query
        .underlying
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
    {
        lot_transitions.retain(|r| r.label.to_ascii_lowercase().contains(&u));
        membership_events.retain(|m| m.symbol.to_ascii_lowercase().contains(&u));
    }

    Json(ScreenerFnoHistoryRespDto {
        pre_aug_2024: SebiThresholdEraDto {
            era_label: "Pre-Aug 2024 Baseline".to_string(),
            mqsos_paise: pre.mqsos_paise,
            mwpl_paise: pre.mwpl_paise,
            addv_paise: pre.addv_paise,
            psf_review_day: pre.psf_review_day_of_month,
        },
        post_aug_2024: SebiThresholdEraDto {
            era_label: "Aug 30, 2024 SEBI Revision".to_string(),
            mqsos_paise: post.mqsos_paise,
            mwpl_paise: post.mwpl_paise,
            addv_paise: post.addv_paise,
            psf_review_day: post.psf_review_day_of_month,
        },
        lot_transitions,
        membership_events,
        multi_lot_callout: "When exchanges raise or lower lot sizes, existing expiries keep their old lot size until expiry while new expiries carry the new lot size. Backtests replay both simultaneously without errors.".to_string(),
    })
}

#[utoipa::path(
    put,
    path = "/api/v1/screener/weights",
    request_body = UpdateWeightsRequest,
    responses(
        (status = 200, description = "Balanced scoring weights saved for Saturday 09:00 IST review", body = ScreenerWeightsAckDto),
        (status = 400, description = "Weights must sum to exactly 10000 bps (100%)", body = ErrorBody),
        (status = 403, description = "Missing or invalid X-TOTP-Code", body = ErrorBody)
    )
)]
async fn update_screener_weights<S>(
    State(state): State<S>,
    ext_principal: Option<Extension<AuthPrincipal>>,
    headers: HeaderMap,
    Json(req): Json<UpdateWeightsRequest>,
) -> Response
where
    ScreenerGatewayState: FromRef<S>,
    AuthGatewayState: FromRef<S>,
    Arc<dyn AuditStore>: FromRef<S>,
{
    let screener = ScreenerGatewayState::from_ref(&state);
    let auth = AuthGatewayState::from_ref(&state);
    let audit = Arc::<dyn AuditStore>::from_ref(&state);
    let actor = actor_name(ext_principal);

    if let Err(resp) = require_totp_step_up(&auth, &headers) {
        return resp;
    }

    let next_weights = FourPillarWeightsBps {
        liquidity_bps: req.liquidity_bps,
        volatility_bps: req.volatility_bps,
        tight_spreads_bps: req.tight_spreads_bps,
        clean_trend_bps: req.clean_trend_bps,
    };
    if let Err(msg) = next_weights.validate() {
        return ErrorBody::new(StatusCode::BAD_REQUEST, ERR_VALIDATION_FAILED, msg, None)
            .into_response();
    }

    let (ack, snap) = {
        let mut guard = screener.inner.write().await;
        guard.weights = next_weights;
        guard.updated_at = Utc::now().to_rfc3339();
        let (snap, _) = ScreenerGatewayState::snapshot_from_inner(&guard);
        let ack = ScreenerWeightsAckDto {
            weights: snap.weights.clone(),
            affected_swaps: snap.queued_swaps.clone(),
            universe_hash: snap.universe_hash.clone(),
        };
        (ack, snap)
    };

    if let Some(pg) = &screener.pg {
        let _ = pg.save_weights(next_weights).await;
    }
    screener.publish_snapshot_best_effort(&snap).await;

    let _ = audit
        .append_audit(NewAuditEntry {
            actor,
            action: "screener.weights.updated".to_string(),
            entity_type: "screener_weights".to_string(),
            entity_id: "STANDARD_512G".to_string(),
            payload: serde_json::json!({
                "liquidity_bps": next_weights.liquidity_bps,
                "volatility_bps": next_weights.volatility_bps,
                "tight_spreads_bps": next_weights.tight_spreads_bps,
                "clean_trend_bps": next_weights.clean_trend_bps,
            }),
        })
        .await;
    Json(ack).into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/screener/swaps/{swap_id}/decide",
    params(("swap_id" = String, Path, description = "Queued Saturday swap identifier")),
    request_body = DecideSwapRequest,
    responses(
        (status = 200, description = "Saturday swap decision recorded", body = ScreenerQueuedSwapDto),
        (status = 400, description = "Invalid decision", body = ErrorBody),
        (status = 403, description = "Missing or invalid X-TOTP-Code", body = ErrorBody),
        (status = 404, description = "Queued swap not found", body = ErrorBody)
    )
)]
async fn decide_screener_swap<S>(
    State(state): State<S>,
    ext_principal: Option<Extension<AuthPrincipal>>,
    headers: HeaderMap,
    Path(swap_id): Path<String>,
    Json(req): Json<DecideSwapRequest>,
) -> Response
where
    ScreenerGatewayState: FromRef<S>,
    AuthGatewayState: FromRef<S>,
    Arc<dyn AuditStore>: FromRef<S>,
{
    let screener = ScreenerGatewayState::from_ref(&state);
    let auth = AuthGatewayState::from_ref(&state);
    let audit = Arc::<dyn AuditStore>::from_ref(&state);
    let actor = actor_name(ext_principal);

    if let Err(resp) = require_totp_step_up(&auth, &headers) {
        return resp;
    }

    let decision = req.decision.trim().to_ascii_uppercase();
    if !matches!(decision.as_str(), "APPROVE_FOR_SATURDAY" | "KEEP_INCUMBENT") {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "decision must be APPROVE_FOR_SATURDAY or KEEP_INCUMBENT",
            None,
        )
        .into_response();
    }

    let (swap_dto, all_decisions) = {
        let mut guard = screener.inner.write().await;
        let (snap_before, _) = ScreenerGatewayState::snapshot_from_inner(&guard);
        if !snap_before
            .queued_swaps
            .iter()
            .any(|s| s.swap_id == swap_id)
        {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("queued swap '{swap_id}' not found"),
                None,
            )
            .into_response();
        }
        guard
            .swap_decisions
            .insert(swap_id.clone(), decision.clone());
        let (snap_after, _) = ScreenerGatewayState::snapshot_from_inner(&guard);
        let Some(found) = snap_after
            .queued_swaps
            .into_iter()
            .find(|s| s.swap_id == swap_id)
        else {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("queued swap '{swap_id}' disappeared"),
                None,
            )
            .into_response();
        };
        (found, guard.swap_decisions.clone())
    };

    if let Some(pg) = &screener.pg {
        let _ = pg.save_swap_decisions(&all_decisions).await;
    }

    let _ = audit
        .append_audit(NewAuditEntry {
            actor,
            action: "screener.swap.decided".to_string(),
            entity_type: "screener_swap".to_string(),
            entity_id: swap_id,
            payload: serde_json::json!({ "decision": decision, "note": req.note }),
        })
        .await;
    Json(swap_dto).into_response()
}
