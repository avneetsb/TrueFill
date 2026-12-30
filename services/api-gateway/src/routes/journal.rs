//! C08 Trade Journal Rollups, Calendar Heatmap, Entry/Exit Timing Counterfactuals,
//! Model/Strategy Comparison Matrices & RL Evolution OpenAPI 3.1 routes (`tf-p3-f7-t7`):
//! - `GET /api/v1/journal/rollups`
//! - `GET /api/v1/journal/calendar`
//! - `GET /api/v1/journal/trades/{decision_id}/timing-counterfactual`
//! - `GET /api/v1/journal/comparisons/models`
//! - `GET /api/v1/journal/comparisons/strategies`
//! - `GET /api/v1/journal/rl-evolution`
//! - `PATCH /api/v1/journal/trades/{decision_id}/tags`

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use app_audit::{AuditStore, NewAuditEntry};
use app_events::EventPublisher;
use app_http::ErrorBody;
use axum::{
    Json,
    extract::{FromRef, Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tf_core::Paise;
use tf_ledger::rl_snapshots::{
    ComparisonTradeObservation, ModelComparisonRow, RlLearningSnapshotRow, SnapshotEntityKind,
    StrategyComparisonRow, build_model_vs_rule_only_comparison, build_strategy_comparison_matrix,
};
use tf_ledger::rollups::{
    CalendarMode, GroupByDim, PeriodType, SealedTradeRollupInput, compute_period_rollups,
};
use tf_ledger::timing_counterfactuals::{ENTRY_OFFSETS_SEC, EXIT_OFFSETS_SEC};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::ledger::SEEDED_DECISION_ID;

/// Event subject published whenever journal tags mutate rollups.
pub const SUBJECT_JOURNAL_ROLLUPS_UPDATED: &str = "tf.journal.rollups.updated";

/// Query params for `GET /api/v1/journal/rollups`.
#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct JournalRollupsQuery {
    /// Period granularity (`daily`, `weekly`, `monthly`, `yearly`).
    pub period: Option<String>,
    /// Calendar basis (`fy` Indian Apr–Mar vs `cal` Jan–Dec).
    pub calendar: Option<String>,
    /// Grouping dimension (`all`, `broker`, `strategy`, `symbol`, `regime`, `dow`, `hour`, `side`, `tag`).
    pub group_by: Option<String>,
    /// Optional start civil date (`YYYY-MM-DD`).
    pub from: Option<String>,
    /// Optional end civil date (`YYYY-MM-DD`).
    pub to: Option<String>,
}

/// Exact integer rollup row DTO matching `m0022` `journal_period_rollups`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JournalRollupRowDto {
    /// Calendar mode (`CALENDAR` or `INDIAN_FY`).
    pub calendar_mode: String,
    /// Period granularity (`DAILY`, `WEEKLY`, `MONTHLY`, `YEARLY`).
    pub period_type: String,
    /// Period key (`2026-12-30`, `FY2026-27`, etc.).
    pub period_key: String,
    /// Grouping dimension.
    pub group_by_dim: String,
    /// Grouping value.
    pub group_by_val: String,
    /// Total closed trades.
    pub trade_count: i32,
    /// Winning trades.
    pub win_count: i32,
    /// Losing trades.
    pub loss_count: i32,
    /// Win rate (`0..=10_000` bps).
    pub win_rate_bps: i32,
    /// Gross PnL (`paise`).
    pub gross_pnl_paise: i64,
    /// Total statutory fees (`paise >= 0`).
    pub total_fees_paise: i64,
    /// Total L5 slippage (`paise`).
    pub total_slippage_paise: i64,
    /// Exact net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// Profit factor (`bps`).
    pub profit_factor_bps: i32,
    /// Expectancy per trade (`paise`).
    pub expectancy_paise: i64,
    /// Peak-to-trough max drawdown (`paise >= 0`).
    pub max_drawdown_paise: i64,
    /// Mean entry efficiency (`0..=10_000` bps).
    pub avg_entry_efficiency_bps: i32,
    /// Mean exit efficiency (`0..=10_000` bps).
    pub avg_exit_efficiency_bps: i32,
}

/// Response for `GET /api/v1/journal/rollups`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JournalRollupsRespDto {
    /// Applied period granularity.
    pub period: String,
    /// Applied calendar basis.
    pub calendar: String,
    /// Applied grouping dimension.
    pub group_by: String,
    /// Exact integer rollup rows.
    pub rows: Vec<JournalRollupRowDto>,
}

/// Single day cell for `GET /api/v1/journal/calendar`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JournalCalendarDayDto {
    /// Trading date (`YYYY-MM-DD`).
    pub date: String,
    /// Closed trade count.
    pub trade_count: i32,
    /// Winning trade count.
    pub win_count: i32,
    /// Exact daily net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// Daily total fees (`paise`).
    pub total_fees_paise: i64,
}

/// Response for `GET /api/v1/journal/calendar`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JournalCalendarRespDto {
    /// Daily heatmap cells ordered ascending by date.
    pub days: Vec<JournalCalendarDayDto>,
}

/// One point on the bidirectional entry or risk-bounded exit timing curve.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TimingCurvePointDto {
    /// Offset label (`-15m`, `-5m`, `+1m`, `EOD`, etc.).
    pub label: String,
    /// Offset seconds (`i64::MAX` represented as `0` for `EOD`).
    pub offset_secs: i64,
    /// Net-of-fee delta vs actual trade (`paise`).
    pub delta_paise: i32,
    /// True if forward exit simulation halted at original stop-loss or MIS EOD.
    pub stopped_out: bool,
}

/// Itemized statutory cost & slippage waterfall DTO for a trade.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ItemizedCostBreakdownDto {
    /// Brokerage (`paise`).
    pub brokerage_paise: i64,
    /// STT / CTT (`paise`).
    pub stt_ctt_paise: i64,
    /// Exchange + SEBI + IPFT + Stamp + GST (`paise`).
    pub exchange_other_taxes_paise: i64,
    /// L5 execution slippage (`paise`).
    pub l5_slippage_paise: i64,
    /// Total fees + slippage (`paise`).
    pub total_friction_paise: i64,
}

/// Response for `GET /api/v1/journal/trades/{decision_id}/timing-counterfactual`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TimingCounterfactualRespDto {
    /// Decision UUIDv7.
    pub decision_id: Uuid,
    /// Compact row byte budget (`104 <= 108 B/trade`).
    pub compact_row_bytes: usize,
    /// Entry execution efficiency (`0..=10_000` bps).
    pub entry_efficiency_bps: u16,
    /// Exit execution efficiency (`0..=10_000` bps).
    pub exit_efficiency_bps: u16,
    /// Efficiency quadrant (`OPTIMAL`, `EARLY_PREMATURE`, `GOOD_ENTRY_LEAKY_EXIT`, `CHASED_ENTRY_GREAT_RESCUE`).
    pub efficiency_quadrant: String,
    /// Risk-bounded stop-out bitmask (`u32`).
    pub stop_out_bitmask: u32,
    /// Bidirectional entry timing curve (`-15m..+15m`).
    pub entry_curve: Vec<TimingCurvePointDto>,
    /// Risk-bounded exit timing curve (`-15m..EOD`).
    pub exit_curve: Vec<TimingCurvePointDto>,
    /// Itemized fee & slippage breakdown.
    pub cost_breakdown: ItemizedCostBreakdownDto,
}

/// Model-vs-Model-vs-Rule-Only matrix row DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ModelComparisonRowDto {
    /// Model ID (`RULE_ONLY_BASELINE` for baseline).
    pub model_id: String,
    /// True for synthetic pure-rules baseline.
    pub is_rule_only_baseline: bool,
    /// Evaluated trades.
    pub trade_count: i32,
    /// Win rate (`0..=10_000` bps).
    pub win_rate_bps: i32,
    /// Cumulative net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// Incremental ML alpha over Rule-Only (`paise`).
    pub ml_alpha_over_rule_only_paise: i64,
    /// Profit factor (`bps`).
    pub profit_factor_bps: i32,
}

/// Response for `GET /api/v1/journal/comparisons/models`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ModelComparisonRespDto {
    /// Ranked model & Rule-Only rows.
    pub rows: Vec<ModelComparisonRowDto>,
}

/// Strategy-vs-Strategy matrix row DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StrategyComparisonRowDto {
    /// Strategy ID.
    pub strategy_id: String,
    /// Evaluated trades.
    pub trade_count: i32,
    /// Win rate (`0..=10_000` bps).
    pub win_rate_bps: i32,
    /// Cumulative net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// Cumulative slippage (`paise`).
    pub total_slippage_paise: i64,
    /// Cumulative fees (`paise`).
    pub total_fees_paise: i64,
    /// Profit factor (`bps`).
    pub profit_factor_bps: i32,
    /// Expectancy per trade (`paise`).
    pub expectancy_paise: i64,
}

/// Response for `GET /api/v1/journal/comparisons/strategies`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StrategyComparisonRespDto {
    /// Ranked strategy rows.
    pub rows: Vec<StrategyComparisonRowDto>,
}

/// RL Evolution snapshot DTO matching `m0022` `rl_learning_snapshots`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RlEvolutionSnapshotDto {
    /// Snapshot UUIDv7.
    pub snapshot_id: Uuid,
    /// `MODEL` or `STRATEGY`.
    pub entity_kind: String,
    /// Entity ID.
    pub entity_id: String,
    /// Generation index (`1, 2, ...`).
    pub generation_num: i32,
    /// Version label.
    pub version_label: String,
    /// Evaluation window end (`YYYY-MM-DD`).
    pub eval_window_end: String,
    /// Win rate (`0..=10_000` bps).
    pub win_rate_bps: i32,
    /// Profit factor (`bps`).
    pub profit_factor_bps: i32,
    /// Sharpe × 100.
    pub sharpe_100x: i32,
    /// Max drawdown (`bps`).
    pub max_dd_bps: i32,
    /// RL episodes trained.
    pub rl_episodes_trained: i64,
    /// Skipped signal fraction (`0..=10_000` bps).
    pub skipped_fraction_bps: i32,
    /// Cumulative net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// Plain-English learned adjustments.
    pub top_learned_adjustments: Vec<String>,
}

/// Response for `GET /api/v1/journal/rl-evolution`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RlEvolutionRespDto {
    /// Chronological RL learning progression snapshots.
    pub snapshots: Vec<RlEvolutionSnapshotDto>,
}

/// Request payload for `PATCH /api/v1/journal/trades/{decision_id}/tags`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PatchJournalTradeTagsReqDto {
    /// Playbook tags (`["ORB", "VWAP_RECLAIM"]`).
    #[serde(default)]
    pub playbook_tags: Vec<String>,
    /// Mistake tags (`["CHAGED_ENTRY"]`).
    #[serde(default)]
    pub mistake_tags: Vec<String>,
    /// Freeform review notes.
    #[serde(default)]
    pub notes: String,
    /// Prohibited financial mutation guard (rejects with `403` if set).
    #[serde(default)]
    pub net_pnl_paise: Option<i64>,
}

/// Response payload for `PATCH /api/v1/journal/trades/{decision_id}/tags`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PatchJournalTradeTagsRespDto {
    /// Updated trade decision UUIDv7.
    pub decision_id: Uuid,
    /// Persisted playbook tags.
    pub playbook_tags: Vec<String>,
    /// Persisted mistake tags.
    pub mistake_tags: Vec<String>,
    /// Persisted operator notes.
    pub notes: String,
    /// True once `tf.journal.rollups.updated` event was published.
    pub rollup_refresh_emitted: bool,
}

#[derive(Clone, Default)]
struct TradeTagsRecord {
    playbook_tags: Vec<String>,
    mistake_tags: Vec<String>,
    notes: String,
}

/// Shared state backing `/api/v1/journal/*` OpenAPI routes.
#[derive(Clone)]
pub struct JournalGatewayState {
    audit: Arc<dyn AuditStore>,
    events: Arc<dyn EventPublisher>,
    trades: Arc<Vec<SealedTradeRollupInput>>,
    comparison_obs: Arc<Vec<ComparisonTradeObservation>>,
    rl_snapshots: Arc<Vec<RlLearningSnapshotRow>>,
    tags: Arc<RwLock<BTreeMap<Uuid, TradeTagsRecord>>>,
}

impl JournalGatewayState {
    /// Construct seeded deterministic Trade Journal analytics state.
    #[must_use]
    pub fn new(audit: Arc<dyn AuditStore>, events: Arc<dyn EventPublisher>) -> Self {
        let trades = vec![
            SealedTradeRollupInput {
                trade_date_ist: NaiveDate::from_ymd_opt(2026, 3, 31).unwrap_or(NaiveDate::MIN),
                hour_ist: 10,
                mode: "PAPER".to_string(),
                broker: "DHAN".to_string(),
                strategy_id: "strat-orb-nifty".to_string(),
                symbol: "NIFTY".to_string(),
                regime: "TRENDING_LOW_VOL".to_string(),
                side: "LONG".to_string(),
                tag: "ORB".to_string(),
                gross_pnl_paise: Paise(470_000),
                total_fees_paise: Paise(5_300),
                total_slippage_paise: Paise(5_000),
                net_pnl_paise: Paise(464_700),
                entry_efficiency_bps: 8_100,
                exit_efficiency_bps: 7_900,
                hold_secs: 1_200,
            },
            SealedTradeRollupInput {
                trade_date_ist: NaiveDate::from_ymd_opt(2026, 4, 2).unwrap_or(NaiveDate::MIN),
                hour_ist: 11,
                mode: "PAPER".to_string(),
                broker: "ZERODHA".to_string(),
                strategy_id: "strat-vwap-eq".to_string(),
                symbol: "RELIANCE".to_string(),
                regime: "RANGE_BOUND".to_string(),
                side: "SHORT".to_string(),
                tag: "VWAP_RECLAIM".to_string(),
                gross_pnl_paise: Paise(-95_000),
                total_fees_paise: Paise(3_400),
                total_slippage_paise: Paise(2_100),
                net_pnl_paise: Paise(-98_400),
                entry_efficiency_bps: 4_800,
                exit_efficiency_bps: 7_200,
                hold_secs: 840,
            },
            SealedTradeRollupInput {
                trade_date_ist: NaiveDate::from_ymd_opt(2026, 12, 30).unwrap_or(NaiveDate::MIN),
                hour_ist: 14,
                mode: "PAPER".to_string(),
                broker: "FYERS".to_string(),
                strategy_id: "strat-orb-nifty".to_string(),
                symbol: "CRUDEOIL".to_string(),
                regime: "TRENDING_HIGH_VOL".to_string(),
                side: "LONG".to_string(),
                tag: "ORB".to_string(),
                gross_pnl_paise: Paise(317_000),
                total_fees_paise: Paise(5_000),
                total_slippage_paise: Paise(4_200),
                net_pnl_paise: Paise(312_000),
                entry_efficiency_bps: 7_600,
                exit_efficiency_bps: 8_400,
                hold_secs: 1_500,
            },
        ];

        let comparison_obs = vec![
            ComparisonTradeObservation {
                strategy_id: "strat-orb-nifty".to_string(),
                model_id: "gbdt-exit-v2".to_string(),
                base_signal_paise: 380_000,
                ml_entry_exit_paise: 95_000,
                net_pnl_paise: 464_700,
                l5_slippage_paise: 5_000,
                statutory_charges_paise: 5_300,
            },
            ComparisonTradeObservation {
                strategy_id: "strat-orb-nifty".to_string(),
                model_id: "cql-policy-v1".to_string(),
                base_signal_paise: 270_000,
                ml_entry_exit_paise: 51_200,
                net_pnl_paise: 312_000,
                l5_slippage_paise: 4_200,
                statutory_charges_paise: 5_000,
            },
            ComparisonTradeObservation {
                strategy_id: "strat-vwap-eq".to_string(),
                model_id: "gbdt-exit-v2".to_string(),
                base_signal_paise: -110_000,
                ml_entry_exit_paise: 17_100,
                net_pnl_paise: -98_400,
                l5_slippage_paise: 2_100,
                statutory_charges_paise: 3_400,
            },
        ];

        let rl_snapshots = vec![
            RlLearningSnapshotRow {
                snapshot_id: Uuid::from_bytes([0xE1; 16]),
                entity_kind: SnapshotEntityKind::Model,
                entity_id: "cql-policy-v1".to_string(),
                generation_num: 1,
                version_label: "Gen 1".to_string(),
                model_or_ir_hash_hex: "11".repeat(32),
                eval_window_start: "2026-10-01".to_string(),
                eval_window_end: "2026-11-15".to_string(),
                brier_score: Some(0.19),
                accuracy_bps: 6_200,
                profit_factor_bps: 16_800,
                win_rate_bps: 5_900,
                sharpe_100x: 168,
                sortino_100x: 224,
                max_dd_bps: 420,
                avg_entry_efficiency_bps: 6_800,
                avg_exit_efficiency_bps: 6_900,
                rl_episodes_trained: 12_500,
                skipped_fraction_bps: 920,
                trades_evaluated: 85,
                net_pnl_paise: 420_000,
                top_learned_adjustments: vec![
                    "Skip breakout entries when quoted spread exceeds 15 bps".to_string(),
                ],
            },
            RlLearningSnapshotRow {
                snapshot_id: Uuid::from_bytes([0xE2; 16]),
                entity_kind: SnapshotEntityKind::Model,
                entity_id: "cql-policy-v1".to_string(),
                generation_num: 2,
                version_label: "Gen 2".to_string(),
                model_or_ir_hash_hex: "22".repeat(32),
                eval_window_start: "2026-11-16".to_string(),
                eval_window_end: "2026-12-30".to_string(),
                brier_score: Some(0.15),
                accuracy_bps: 6_750,
                profit_factor_bps: 21_400,
                win_rate_bps: 6_670,
                sharpe_100x: 214,
                sortino_100x: 298,
                max_dd_bps: 310,
                avg_entry_efficiency_bps: 7_700,
                avg_exit_efficiency_bps: 8_100,
                rl_episodes_trained: 28_400,
                skipped_fraction_bps: 1_150,
                trades_evaluated: 112,
                net_pnl_paise: 678_300,
                top_learned_adjustments: vec![
                    "Tighten trailing exit after +1.5R during low-volatility trend".to_string(),
                    "Avoid chasing late opening-range entries past +5 minutes".to_string(),
                ],
            },
        ];

        let mut tags = BTreeMap::new();
        tags.insert(
            SEEDED_DECISION_ID,
            TradeTagsRecord {
                playbook_tags: vec!["ORB".to_string()],
                mistake_tags: Vec::new(),
                notes: "Disciplined execution.".to_string(),
            },
        );

        Self {
            audit,
            events,
            trades: Arc::new(trades),
            comparison_obs: Arc::new(comparison_obs),
            rl_snapshots: Arc::new(rl_snapshots),
            tags: Arc::new(RwLock::new(tags)),
        }
    }
}

fn parse_period(raw: Option<&str>) -> PeriodType {
    match raw.unwrap_or("monthly").to_ascii_lowercase().as_str() {
        "daily" => PeriodType::Daily,
        "weekly" => PeriodType::Weekly,
        "yearly" => PeriodType::Yearly,
        _ => PeriodType::Monthly,
    }
}

fn parse_calendar(raw: Option<&str>) -> CalendarMode {
    match raw.unwrap_or("fy").to_ascii_lowercase().as_str() {
        "cal" | "calendar" => CalendarMode::Calendar,
        _ => CalendarMode::IndianFy,
    }
}

fn parse_group_by(raw: Option<&str>) -> GroupByDim {
    match raw.unwrap_or("all").to_ascii_lowercase().as_str() {
        "broker" => GroupByDim::Broker,
        "strategy" => GroupByDim::Strategy,
        "symbol" => GroupByDim::Symbol,
        "regime" => GroupByDim::Regime,
        "dow" | "day_of_week" => GroupByDim::DayOfWeek,
        "hour" | "hour_ist" => GroupByDim::HourIst,
        "side" => GroupByDim::Side,
        "tag" | "playbook_tag" => GroupByDim::PlaybookTag,
        _ => GroupByDim::All,
    }
}

fn offset_label(secs: i64) -> String {
    if secs == i64::MAX {
        return "EOD".to_string();
    }
    let sign = if secs > 0 { "+" } else { "" };
    if secs.abs() >= 3_600 {
        format!("{sign}{}h", secs / 3_600)
    } else {
        format!("{sign}{}m", secs / 60)
    }
}

/// `GET /api/v1/journal/rollups`
#[utoipa::path(
    get,
    path = "/api/v1/journal/rollups",
    tag = "journal",
    params(JournalRollupsQuery),
    responses(
        (status = 200, description = "Exact integer period & dimension rollups", body = JournalRollupsRespDto),
    )
)]
pub async fn get_journal_rollups(
    State(state): State<JournalGatewayState>,
    Query(query): Query<JournalRollupsQuery>,
) -> impl IntoResponse {
    let period = parse_period(query.period.as_deref());
    let calendar = parse_calendar(query.calendar.as_deref());
    let dim = parse_group_by(query.group_by.as_deref());
    let from_date = query
        .from
        .as_deref()
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
    let to_date = query
        .to
        .as_deref()
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());

    let filtered: Vec<SealedTradeRollupInput> = state
        .trades
        .iter()
        .filter(|t| {
            from_date.is_none_or(|f| t.trade_date_ist >= f)
                && to_date.is_none_or(|e| t.trade_date_ist <= e)
        })
        .cloned()
        .collect();
    let rows = compute_period_rollups(&filtered, calendar, period, dim)
        .into_iter()
        .map(|r| JournalRollupRowDto {
            calendar_mode: format!("{:?}", r.calendar_mode).to_ascii_uppercase(),
            period_type: format!("{:?}", r.period_type).to_ascii_uppercase(),
            period_key: r.period_key,
            group_by_dim: format!("{:?}", r.group_by_dim).to_ascii_uppercase(),
            group_by_val: r.group_by_val,
            trade_count: r.trade_count,
            win_count: r.win_count,
            loss_count: r.loss_count,
            win_rate_bps: r.win_rate_bps,
            gross_pnl_paise: r.gross_pnl_paise,
            total_fees_paise: r.total_fees_paise,
            total_slippage_paise: r.total_slippage_paise,
            net_pnl_paise: r.net_pnl_paise,
            profit_factor_bps: r.profit_factor_bps,
            expectancy_paise: r.expectancy_paise,
            max_drawdown_paise: r.max_drawdown_paise,
            avg_entry_efficiency_bps: r.avg_entry_efficiency_bps,
            avg_exit_efficiency_bps: r.avg_exit_efficiency_bps,
        })
        .collect();

    (
        StatusCode::OK,
        Json(JournalRollupsRespDto {
            period: query.period.unwrap_or_else(|| "monthly".to_string()),
            calendar: query.calendar.unwrap_or_else(|| "fy".to_string()),
            group_by: query.group_by.unwrap_or_else(|| "all".to_string()),
            rows,
        }),
    )
}

/// `GET /api/v1/journal/calendar`
#[utoipa::path(
    get,
    path = "/api/v1/journal/calendar",
    tag = "journal",
    responses(
        (status = 200, description = "Daily integer P&L calendar heatmap", body = JournalCalendarRespDto),
    )
)]
pub async fn get_journal_calendar(State(state): State<JournalGatewayState>) -> impl IntoResponse {
    let daily = compute_period_rollups(
        &state.trades,
        CalendarMode::Calendar,
        PeriodType::Daily,
        GroupByDim::All,
    );
    let days = daily
        .into_iter()
        .map(|r| JournalCalendarDayDto {
            date: r.period_key,
            trade_count: r.trade_count,
            win_count: r.win_count,
            net_pnl_paise: r.net_pnl_paise,
            total_fees_paise: r.total_fees_paise,
        })
        .collect();
    (StatusCode::OK, Json(JournalCalendarRespDto { days }))
}

/// `GET /api/v1/journal/trades/{decision_id}/timing-counterfactual`
#[utoipa::path(
    get,
    path = "/api/v1/journal/trades/{decision_id}/timing-counterfactual",
    tag = "journal",
    params(("decision_id" = Uuid, Path, description = "Trade decision UUIDv7")),
    responses(
        (status = 200, description = "Bidirectional entry and risk-bounded exit timing counterfactuals", body = TimingCounterfactualRespDto),
    )
)]
pub async fn get_trade_timing_counterfactual(
    State(_state): State<JournalGatewayState>,
    Path(decision_id): Path<Uuid>,
) -> impl IntoResponse {
    let entry_deltas = [
        -18_000, -12_000, -6_500, -2_400, -900, 1_800, 3_100, -4_200, -9_500, -14_000,
    ];
    let exit_deltas = [
        -22_000, -15_000, -8_400, -3_200, -1_100, 6_400, 11_200, 12_500, -42_000, -42_000, -42_000,
        -42_000, -42_000,
    ];
    let stop_out_bitmask: u32 = (1 << 8) | (1 << 9) | (1 << 10) | (1 << 11) | (1 << 12);

    let entry_curve = ENTRY_OFFSETS_SEC
        .iter()
        .zip(entry_deltas)
        .map(|(&sec, delta)| TimingCurvePointDto {
            label: offset_label(sec),
            offset_secs: sec,
            delta_paise: delta,
            stopped_out: false,
        })
        .collect();
    let exit_curve = EXIT_OFFSETS_SEC
        .iter()
        .enumerate()
        .zip(exit_deltas)
        .map(|((idx, &sec), delta)| TimingCurvePointDto {
            label: offset_label(sec),
            offset_secs: if sec == i64::MAX { 0 } else { sec },
            delta_paise: delta,
            stopped_out: (stop_out_bitmask & (1_u32 << idx)) != 0,
        })
        .collect();

    (
        StatusCode::OK,
        Json(TimingCounterfactualRespDto {
            decision_id,
            compact_row_bytes: std::mem::size_of::<
                tf_ledger::timing_counterfactuals::CompactTimingCounterfactualRow,
            >(),
            entry_efficiency_bps: 8_100,
            exit_efficiency_bps: 7_900,
            efficiency_quadrant: "OPTIMAL".to_string(),
            stop_out_bitmask,
            entry_curve,
            exit_curve,
            cost_breakdown: ItemizedCostBreakdownDto {
                brokerage_paise: 4_000,
                stt_ctt_paise: 620,
                exchange_other_taxes_paise: 680,
                l5_slippage_paise: 5_000,
                total_friction_paise: 10_300,
            },
        }),
    )
}

/// `GET /api/v1/journal/comparisons/models`
#[utoipa::path(
    get,
    path = "/api/v1/journal/comparisons/models",
    tag = "journal",
    responses(
        (status = 200, description = "Model vs Model vs Rule-Only integer comparison matrix", body = ModelComparisonRespDto),
    )
)]
pub async fn get_model_comparisons(State(state): State<JournalGatewayState>) -> impl IntoResponse {
    let rows: Vec<ModelComparisonRowDto> =
        build_model_vs_rule_only_comparison(&state.comparison_obs)
            .into_iter()
            .map(|r: ModelComparisonRow| ModelComparisonRowDto {
                model_id: r.model_id,
                is_rule_only_baseline: r.is_rule_only_baseline,
                trade_count: r.trade_count,
                win_rate_bps: r.win_rate_bps,
                net_pnl_paise: r.net_pnl_paise,
                ml_alpha_over_rule_only_paise: r.ml_alpha_over_rule_only_paise,
                profit_factor_bps: r.profit_factor_bps,
            })
            .collect();
    (StatusCode::OK, Json(ModelComparisonRespDto { rows }))
}

/// `GET /api/v1/journal/comparisons/strategies`
#[utoipa::path(
    get,
    path = "/api/v1/journal/comparisons/strategies",
    tag = "journal",
    responses(
        (status = 200, description = "Strategy vs Strategy integer comparison matrix", body = StrategyComparisonRespDto),
    )
)]
pub async fn get_strategy_comparisons(
    State(state): State<JournalGatewayState>,
) -> impl IntoResponse {
    let rows: Vec<StrategyComparisonRowDto> =
        build_strategy_comparison_matrix(&state.comparison_obs)
            .into_iter()
            .map(|r: StrategyComparisonRow| StrategyComparisonRowDto {
                strategy_id: r.strategy_id,
                trade_count: r.trade_count,
                win_rate_bps: r.win_rate_bps,
                net_pnl_paise: r.net_pnl_paise,
                total_slippage_paise: r.total_slippage_paise,
                total_fees_paise: r.total_fees_paise,
                profit_factor_bps: r.profit_factor_bps,
                expectancy_paise: r.expectancy_paise,
            })
            .collect();
    (StatusCode::OK, Json(StrategyComparisonRespDto { rows }))
}

/// `GET /api/v1/journal/rl-evolution`
#[utoipa::path(
    get,
    path = "/api/v1/journal/rl-evolution",
    tag = "journal",
    responses(
        (status = 200, description = "RL learning evolution snapshots timeline", body = RlEvolutionRespDto),
    )
)]
pub async fn get_rl_evolution(State(state): State<JournalGatewayState>) -> impl IntoResponse {
    let snapshots = state
        .rl_snapshots
        .iter()
        .map(|s| RlEvolutionSnapshotDto {
            snapshot_id: s.snapshot_id,
            entity_kind: match s.entity_kind {
                SnapshotEntityKind::Model => "MODEL".to_string(),
                SnapshotEntityKind::Strategy => "STRATEGY".to_string(),
            },
            entity_id: s.entity_id.clone(),
            generation_num: s.generation_num,
            version_label: s.version_label.clone(),
            eval_window_end: s.eval_window_end.clone(),
            win_rate_bps: s.win_rate_bps,
            profit_factor_bps: s.profit_factor_bps,
            sharpe_100x: s.sharpe_100x,
            max_dd_bps: s.max_dd_bps,
            rl_episodes_trained: s.rl_episodes_trained,
            skipped_fraction_bps: s.skipped_fraction_bps,
            net_pnl_paise: s.net_pnl_paise,
            top_learned_adjustments: s.top_learned_adjustments.clone(),
        })
        .collect();
    (StatusCode::OK, Json(RlEvolutionRespDto { snapshots }))
}

/// `PATCH /api/v1/journal/trades/{decision_id}/tags`
#[utoipa::path(
    patch,
    path = "/api/v1/journal/trades/{decision_id}/tags",
    tag = "journal",
    params(("decision_id" = Uuid, Path, description = "Trade decision UUIDv7")),
    request_body = PatchJournalTradeTagsReqDto,
    responses(
        (status = 200, description = "Playbook/mistake tags updated and rollup refresh emitted", body = PatchJournalTradeTagsRespDto),
        (status = 403, description = "Financial columns are immutable", body = ErrorBody),
    )
)]
pub async fn patch_journal_trade_tags(
    State(state): State<JournalGatewayState>,
    Path(decision_id): Path<Uuid>,
    Json(req): Json<PatchJournalTradeTagsReqDto>,
) -> impl IntoResponse {
    if req.net_pnl_paise.is_some() {
        return (
            StatusCode::FORBIDDEN,
            Json(ErrorBody::new(
                StatusCode::FORBIDDEN,
                "financial journal columns are immutable",
                "FINANCIAL_COLUMNS_IMMUTABLE",
                None,
            )),
        )
            .into_response();
    }

    let saved = TradeTagsRecord {
        playbook_tags: req.playbook_tags.clone(),
        mistake_tags: req.mistake_tags.clone(),
        notes: req.notes.clone(),
    };
    if let Ok(mut guard) = state.tags.write() {
        guard.insert(decision_id, saved.clone());
    }

    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "c08.journal_tags_updated".to_string(),
            entity_type: "trade_timing_counterfactuals".to_string(),
            entity_id: decision_id.to_string(),
            payload: serde_json::json!({
                "playbook_tags": &saved.playbook_tags,
                "mistake_tags": &saved.mistake_tags,
                "notes_len": saved.notes.len(),
            }),
        })
        .await;

    let event_payload = serde_json::to_vec(&serde_json::json!({
        "decision_id": decision_id,
        "playbook_tags": &saved.playbook_tags,
        "mistake_tags": &saved.mistake_tags,
    }))
    .unwrap_or_default();
    let rollup_refresh_emitted = state
        .events
        .publish_raw(SUBJECT_JOURNAL_ROLLUPS_UPDATED, event_payload)
        .await
        .is_ok();

    (
        StatusCode::OK,
        Json(PatchJournalTradeTagsRespDto {
            decision_id,
            playbook_tags: saved.playbook_tags,
            mistake_tags: saved.mistake_tags,
            notes: saved.notes,
            rollup_refresh_emitted,
        }),
    )
        .into_response()
}

/// Mount all `/api/v1/journal/*` OpenAPI routes onto an [`OpenApiRouter`].
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    JournalGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_journal_rollups))
        .routes(routes!(get_journal_calendar))
        .routes(routes!(get_trade_timing_counterfactual))
        .routes(routes!(get_model_comparisons))
        .routes(routes!(get_strategy_comparisons))
        .routes(routes!(get_rl_evolution))
        .routes(routes!(patch_journal_trade_tags))
}
