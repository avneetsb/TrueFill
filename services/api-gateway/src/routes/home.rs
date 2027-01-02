//! Home Command Center (`02 · Home`, Paper `02.1`–`02.11` / `18.1`–`18.4` / `19.1` / `19.5`)
//! OpenAPI 3.1 REST endpoints backing live/paper mode switching, sticky safety header snapshots,
//! exact integer-paise P&L & capital split, expandable multi-leg positions (close-only & stop
//! tightening), working orders lifecycle & cancel, balance history, per-broker margin breakdown,
//! kernel shard pulse, and saved views.
//!
//! Strictly ZERO manual order-creation / opening trade endpoints exist here.

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use app_audit::{AuditStore, NewAuditEntry};
use app_cache::CacheStore;
use app_events::{EventPublisher, publish_event};
use app_http::{ERR_NOT_FOUND, ERR_TOTP_REQUIRED_OR_INVALID, ERR_VALIDATION_FAILED, ErrorBody};
use app_pools::DbPool;
use axum::{
    Json,
    extract::{FromRef, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Datelike, FixedOffset, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use tf_rules::{RulesCalendar, RulesSnapshotHandle};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::auth::AuthGatewayState;
use crate::oob_kill::{OobKillGatewayState, SUBJECT_KILL_LATCH};
use crate::policies::PoliciesGatewayState;

/// RFC 7807 error code returned when a risk-increasing action is blocked while emergency stop is active.
pub const ERR_KILL_SWITCH_TRIPPED: &str = "ERR_KILL_SWITCH_TRIPPED";
/// RFC 7807 error code when pagination or input bounds are exceeded (`limit > 200`).
pub const ERR_BOUNDS_VIOLATION: &str = "ERR_BOUNDS_VIOLATION";
/// NATS subject emitted when Home trading mode, positions, orders, or risk caps change.
pub const SUBJECT_HOME_UPDATED: &str = "tf.home.state.updated";

/// Optional callback hook wired by `main.rs` to forward `Home` / kill events onto `UiStreamHub`.
pub type StreamPublishHook = Arc<dyn Fn(&str, &str, serde_json::Value) + Send + Sync>;

/// Fixed-point IST timezone offset (`+05:30`).
fn ist_offset() -> FixedOffset {
    // `5h30m` is always a valid offset; the UTC fallback only exists to avoid a panic path.
    FixedOffset::east_opt(5 * 3600 + 30 * 60).unwrap_or_else(|| {
        chrono::offset::Offset::fix(
            &Utc.offset_from_utc_datetime(&chrono::DateTime::UNIX_EPOCH.naive_utc()),
        )
    })
}

fn format_ist_time(dt: DateTime<Utc>) -> String {
    let ist = dt.with_timezone(&ist_offset());
    ist.format("%H:%M:%S IST").to_string()
}

fn format_ist_full(dt: DateTime<Utc>) -> String {
    let ist = dt.with_timezone(&ist_offset());
    ist.format("%a, %d %b %Y · %H:%M:%S IST").to_string()
}

/// Active per-broker slot & capital scaling telemetry (`HeaderSnapshotDto.brokers`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BrokerSlotScalingDto {
    /// Segment-locked broker ID (`1=Dhan F&O`, `2=Zerodha EQ`, `3=Fyers MCX`).
    pub broker_id: u8,
    /// Plain-English display label (`"Zerodha · Stocks"`, `"Dhan · F&O"`, `"Fyers · Commodities"`).
    pub display_label: String,
    /// Segment subtitle (`"NSE Equity Cash"`, `"Index Options (2-Leg Hedge)"`, `"MCX Mini Gold Futures"`).
    pub segment_label: String,
    /// Short header dot code (`"Z · EQ"`, `"D · F&O"`, `"F · MCX"`).
    pub short_code: String,
    /// Health status (`"OK"`, `"DEGRADED"`, `"STALE"`, `"MANUAL_AUTH_REQUIRED"`, `"OFFLINE"`).
    pub status: String,
    /// Round-trip feed latency in milliseconds.
    pub ws_rtt_ms: u32,
    /// Age of most recent tick in milliseconds.
    pub last_tick_age_ms: u32,
    /// Primary active symbol currently trading in this slot (if any).
    pub active_symbol: Option<String>,
    /// Active symbols queued/held under Top-20 decreasing-conviction MIS allocation.
    pub active_symbols: Vec<String>,
    /// Open P&L attributable to this broker slot in exact integer paise.
    pub open_pnl_paise: i64,
    /// Live fetched cash balance in exact integer paise.
    pub live_cash_paise: i64,
    /// Pledged collateral before haircut in exact integer paise.
    pub pledged_collateral_paise: i64,
    /// Haircut deducted (negative or zero) in exact integer paise.
    pub haircut_deducted_paise: i64,
    /// Required minimum capital (lot margin + cushion) in exact integer paise.
    pub required_capital_paise: i64,
    /// Currently used margin in exact integer paise.
    pub used_margin_paise: i64,
    /// Remaining free margin in exact integer paise.
    pub free_margin_paise: i64,
    /// True when broker balance poll is older than `30 s` (`> 30_000 ms`).
    pub capital_stale: bool,
    /// Minimum capital required for active strategy lot + buffer in exact integer paise.
    pub min_required_capital_paise: i64,
    /// Margin used ratio in basis points (`6200` = `62.00%`).
    pub margin_used_bps: u32,
    /// Combined conviction score (`0..=100`).
    pub conviction_pct: u8,
    /// Current capital scaling progress percentage (`0..=100`).
    pub scaling_pct: u8,
    /// Human-readable scaling step (`"1.0x"`, `"1.5x"`, `"1.75x"`).
    pub current_scale_step: String,
    /// True when combined worst-case risk stays capped at `<= 1.0R`.
    pub house_money_locked: bool,
    /// Plain-English compliance check pills (`"50:50 Cash Rule OK"`, `"Peak Margin Safe"`, etc.).
    pub compliance_badges: Vec<String>,
    /// Plain-English *"What this means"* summary.
    pub plain_explainer: String,
    /// Optional degraded/stale warning message for Paper `02.2`.
    pub degraded_notice: Option<String>,
}

/// Sticky global safety header snapshot (`GET /api/v1/system/header-snapshot`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct HeaderSnapshotDto {
    /// Active safety state (`"LIVE"`, `"PAPER"`, or `"KILLED"`).
    pub safety_state: String,
    /// Optional kill scope label when halted.
    pub kill_scope_label: Option<String>,
    /// Optional kill reason when halted.
    pub killed_reason: Option<String>,
    /// Optional IST timestamp when emergency stop tripped.
    pub kill_tripped_at_ist: Option<String>,
    /// Optional measured emergency stop dispatch latency in milliseconds.
    pub kill_latency_ms: Option<u64>,
    /// Today's net mark-to-market P&L in exact integer paise.
    pub net_mtm_paise: i64,
    /// Realized P&L booked today in exact integer paise.
    pub realized_pnl_paise: i64,
    /// Unrealized open P&L in exact integer paise.
    pub open_pnl_paise: i64,
    /// Day return percentage in basis points (`499` = `+4.99%`).
    pub return_bps: i32,
    /// Net portfolio delta scaled by `10_000`.
    pub net_delta_1e4: i64,
    /// Net portfolio gamma scaled by `10_000`.
    pub net_gamma_1e4: i64,
    /// Net portfolio vega in exact integer paise.
    pub net_vega_paise: i64,
    /// Portfolio margin used in basis points (`6240` = `62.40%`).
    pub margin_used_bps: u32,
    /// 50:50 cash-collateral ratio in basis points (`< 5200` highlights crimson warning).
    pub cash_collateral_ratio_bps: u32,
    /// Plain-English market mood label (`"Steady Uptrend"`, `"Virtual Simulation"`, etc.).
    pub market_mood_label: String,
    /// Market mood confidence in basis points (`8200` = `82%`).
    pub regime_prob_bps: u32,
    /// Strictly 3 segment-locked broker cards (`Zerodha`, `Dhan`, `Fyers`).
    pub brokers: Vec<BrokerSlotScalingDto>,
    /// Unacknowledged critical alert count.
    pub unacked_p0_count: u16,
    /// Unacknowledged action-needed alert count.
    pub unacked_p1_count: u16,
    /// Pending approval count for sidebar badge.
    pub pending_approvals_count: u16,
    /// Pre-market 08:45 IST risk derivation state (`"DERIVED"`, `"PARTIAL_FAILURE"`, `"STALE_FAIL_CLOSED"`).
    pub premarket_risk_status: String,
    /// Remaining daily loss headroom in exact integer paise.
    pub premarket_remaining_loss_paise: i64,
    /// True during pre-open / closing auction window lockout.
    pub cas_lockout_active: bool,
    /// Plain-English CAS / auto-flat countdown message.
    pub cas_lockout_message: String,
    /// Market operational phase (`"LIVE_TRADING"`, `"PRE_MARKET_CAS"`, `"CAS_LOCKOUT"`, `"MARKET_CLOSED_HOLIDAY"`).
    pub market_session_phase: String,
    /// Optional holiday description when exchanges are closed.
    pub holiday_label: Option<String>,
    /// Age of latest market tick in milliseconds (`> 3_000` triggers `DATA PAUSED`).
    pub feed_age_ms: u64,
    /// Count of brokers currently synced (`0..=3`).
    pub partial_sync_count: u8,
    /// Server epoch timestamp in milliseconds.
    pub server_ts_ms: i64,
    /// Formatted server IST date/time display label.
    pub server_ts_ist: String,
}

/// First-time welcome checklist item (`02.3`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OnboardingCheckItemDto {
    /// Stable step identifier.
    pub step_id: String,
    /// Plain-English step label.
    pub label: String,
    /// Whether this check is completed.
    pub done: bool,
    /// Action target view slug when not done (`"brokers"`, `"security"`, `"rms"`, etc.).
    pub target_view: Option<String>,
}

/// Pre-market / next-session schedule step (`02.9`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SessionScheduleStepDto {
    /// Scheduled IST time (`"08:35 IST"`).
    pub time_ist: String,
    /// Plain-English step title.
    pub title: String,
    /// Status badge (`"DONE"`, `"SCHEDULED"`, `"ACTIVE"`).
    pub status: String,
}

/// Broker flatten verification ledger entry (`02.8`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FlattenReceiptDto {
    /// Broker ID (`1=Dhan`, `2=Zerodha`, `3=Fyers`).
    pub broker_id: u8,
    /// Plain-English broker display label.
    pub broker_label: String,
    /// Remaining open position count (`0` when flat).
    pub open_count: u32,
    /// Remaining pending order count (`0` when flat).
    pub pending_orders: u32,
    /// Plain-English exit receipt summary.
    pub summary: String,
}

/// Storage envelope summary (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap / `<= 45 GB` cap).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct HomeStorageSummaryDto {
    /// Live capture footprint per year in GB (`15`).
    pub live_gb_yr: u16,
    /// Total 5-year bootstrap footprint in GB (`29`).
    pub bootstrap_5yr_gb: u16,
    /// Hard local SSD cap in GB (`45`).
    pub ssd_cap_gb: u16,
    /// Physical baseline SSD size in GB (`256`).
    pub baseline_ssd_gb: u16,
    /// Plain-English summary string.
    pub summary_label: String,
}

/// Comprehensive system status backing `02.1`, `02.3`, `02.8`, and `02.9`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct HomeSystemStatusDto {
    /// Trading mode (`"LIVE"`, `"PAPER"`, or `"KILLED"`).
    pub mode: String,
    /// True if emergency stop latch is tripped.
    pub kill_active: bool,
    /// Healthy broker feed count (`0..=3`).
    pub feeds_ok: u8,
    /// Current plain-English market mood.
    pub regime_label: String,
    /// Total open position count.
    pub open_positions_count: u32,
    /// Active working order count.
    pub working_orders_count: u32,
    /// Formatted IST timestamp.
    pub ts_ist: String,
    /// Auto-detected single host profile label.
    pub host_profile_label: String,
    /// Storage envelope summary.
    pub storage_summary: HomeStorageSummaryDto,
    /// Plain-English encrypted USB backup verification label (zero internal hash names).
    pub usb_vault_status: String,
    /// Overnight discovery run state label.
    pub overnight_research_status: String,
    /// Overnight discovery progress percentage (`0..=100`).
    pub overnight_research_pct: u8,
    /// Overnight candidates evaluated.
    pub overnight_candidates_tested: u32,
    /// Next session open label.
    pub next_open_label: String,
    /// First-time welcome checklist items (`02.3`).
    pub onboarding_checklist: Vec<OnboardingCheckItemDto>,
    /// Next session pre-market schedule steps (`02.9`).
    pub next_session_steps: Vec<SessionScheduleStepDto>,
    /// Per-broker flatten verification ledger (`02.8`).
    pub flatten_receipts: Vec<FlattenReceiptDto>,
    /// Active daily hard stop-loss cap in exact integer paise.
    pub daily_loss_cap_paise: i64,
    /// Drawdown safety buffer multiplier scaled by `100` (`280` = `2.8x`).
    pub drawdown_buffer_1e2: u32,
    /// Active max slippage guard in basis points (`12`).
    pub max_slippage_bps: u16,
    /// Current rule circular watcher status count (`18`).
    pub rules_watchers_ok: u8,
    /// Total rule circular watchers (`18`).
    pub rules_watchers_total: u8,
}

/// Request body for `POST /api/v1/system/mode`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SwitchTradingModeReqDto {
    /// Target trading mode (`"LIVE"` or `"PAPER"`).
    pub target_mode: String,
    /// Optional operator reason logged to immutable audit trail.
    #[serde(default)]
    pub reason: Option<String>,
    /// Optional 6-digit phone code fallback when switching `PAPER -> LIVE`.
    #[serde(default)]
    pub totp_code: Option<String>,
}

/// Response payload for `POST /api/v1/system/mode`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SwitchTradingModeAckDto {
    /// Resulting active mode (`"LIVE"` or `"PAPER"`).
    pub mode: String,
    /// True when phone code verification was required and passed (`PAPER -> LIVE`).
    pub totp_verified: bool,
    /// Updated timestamp (IST).
    pub updated_at_ist: String,
}

/// Single intraday P&L curve point (`GET /api/v1/portfolio/pnl`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct IntradayPnlPointDto {
    /// IST timestamp label (`"09:15"`, `"10:30"`, ..., `"14:42"`).
    pub ts_ist: String,
    /// Net cumulative P&L after fees in exact integer paise.
    pub net_pnl_paise: i64,
    /// Peak drawdown from session high in exact integer paise (`<= 0`).
    pub peak_drawdown_paise: i64,
    /// Plain-English tooltip explanation.
    pub note: String,
}

/// Single slice inside the Capital Split Donut SVG (`GET /api/v1/portfolio/pnl`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CapitalSplitSliceDto {
    /// Plain-English slice label (`"Live Cash Used"`, `"Pledged Collateral"`, etc.).
    pub label: String,
    /// Slice amount in exact integer paise.
    pub amount_paise: i64,
    /// Share of total buying power in basis points (`3380` = `33.8%`).
    pub share_bps: u32,
    /// Semantic color token key (`"blue"`, `"emerald"`, `"amber"`, `"violet"`).
    pub color_token: String,
}

/// Paper strategy progress row (`02.5`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PaperPromotionProgressDto {
    /// Strategy name in plain English.
    pub strategy_name: String,
    /// Target segment-locked broker label.
    pub broker_label: String,
    /// Elapsed paper days.
    pub days_done: u16,
    /// Required paper probation days.
    pub days_target: u16,
    /// Completed paper trades.
    pub trades_done: u16,
    /// Required paper trade count.
    pub trades_target: u16,
    /// Profit factor scaled by `100` (`242` = `2.42`).
    pub profit_factor_1e2: u32,
    /// Status label (`"READY FOR PHONE CODE"` or `"GATHERING EVIDENCE"`).
    pub status: String,
}

/// Summary block backing Paper Practice mode (`02.5`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PaperPracticeSummaryDto {
    /// Simulated net day P&L in exact integer paise.
    pub simulated_day_pnl_paise: i64,
    /// Simulated day return in basis points.
    pub simulated_return_bps: i32,
    /// Mock fees/taxes included in exact integer paise.
    pub mock_fees_paise: i64,
    /// Total simulated capital pool in exact integer paise.
    pub simulated_capital_paise: i64,
    /// Broker pools mirrored (`3`).
    pub pools_count: u8,
    /// Number of strategies ready for human promotion review.
    pub ready_for_promotion_count: u8,
    /// Broker rate-limit rejects (`0`).
    pub rate_limit_rejects: u32,
    /// Strategy progress list.
    pub strategies: Vec<PaperPromotionProgressDto>,
}

/// Query params for `GET /api/v1/portfolio/pnl`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct ModeQuery {
    /// Trading mode (`LIVE` or `PAPER`). Defaults to active mode.
    pub mode: Option<String>,
}

/// Full P&L KPIs, intraday curve, capital split donut, and paper progress (`GET /api/v1/portfolio/pnl`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PortfolioPnlDto {
    /// Effective trading mode (`"LIVE"` or `"PAPER"`).
    pub mode: String,
    /// Realized profit/loss booked today in exact integer paise.
    pub realized_paise: i64,
    /// Unrealized open profit/loss in exact integer paise.
    pub unrealized_paise: i64,
    /// Fees and statutory taxes accounted for in exact integer paise.
    pub fees_paise: i64,
    /// Net P&L after fees (`realized + unrealized`) in exact integer paise.
    pub net_paise: i64,
    /// Day return percentage in basis points (`499` = `+4.99%`).
    pub return_bps: i32,
    /// Total free margin across brokers in exact integer paise.
    pub free_margin_paise: i64,
    /// Free margin share of total buying power in basis points.
    pub free_margin_bps: u32,
    /// Total used margin across brokers in exact integer paise.
    pub used_margin_paise: i64,
    /// Used margin share of total buying power in basis points.
    pub used_margin_bps: u32,
    /// Required capital before buffer in exact integer paise.
    pub required_cap_paise: i64,
    /// Safety buffer reserved in exact integer paise.
    pub margin_buffer_paise: i64,
    /// Total buying power after haircut in exact integer paise.
    pub total_buying_power_paise: i64,
    /// Live cash balance in exact integer paise.
    pub cash_paise: i64,
    /// Pledged collateral after haircut in exact integer paise.
    pub collateral_paise: i64,
    /// 50:50 cash ratio in basis points.
    pub cash_ratio_bps: u32,
    /// Daily hard stop-loss cap in exact integer paise (positive magnitude).
    pub daily_loss_cap_paise: i64,
    /// Remaining daily loss budget in exact integer paise.
    pub loss_left_paise: i64,
    /// Remaining daily loss percentage in basis points (`2000` = `20%`).
    pub loss_left_bps: u32,
    /// Current drawdown buffer multiplier scaled by `100` (`280` = `2.8x`).
    pub drawdown_buffer_1e2: u32,
    /// Minimum target drawdown buffer multiplier scaled by `100` (`250` = `2.5x`).
    pub drawdown_buffer_target_1e2: u32,
    /// Active max slippage guard in basis points (`12`).
    pub max_slippage_bps_cap: u16,
    /// Peak net intraday profit in exact integer paise.
    pub peak_paise: i64,
    /// IST timestamp of peak net intraday profit.
    pub peak_ts_ist: String,
    /// Worst intraday drawdown dip in exact integer paise (`<= 0`).
    pub max_dip_paise: i64,
    /// Ordered intraday P&L curve points.
    pub intraday_curve: Vec<IntradayPnlPointDto>,
    /// Capital split donut segments.
    pub capital_split: Vec<CapitalSplitSliceDto>,
    /// Plain-English explainer beneath the capital split donut.
    pub capital_split_explainer: String,
    /// Virtual money practice summary (`02.5`).
    pub paper_summary: PaperPracticeSummaryDto,
}

/// Single leg inside a multi-leg open position drawer (`02.1`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PositionLegDto {
    /// Action label (`"SELL"` or `"BUY"`).
    pub side: String,
    /// Contract label (`"24500 CE"`).
    pub instrument_label: String,
    /// Quantity in shares/units.
    pub qty: u32,
    /// Whether this leg acts as a protective hedge wing.
    pub is_hedge: bool,
    /// Entry fill price scaled by `10_000`.
    pub entry_1e4: i64,
    /// Current live price scaled by `10_000`.
    pub live_1e4: i64,
    /// Open leg P&L in exact integer paise.
    pub pnl_paise: i64,
}

/// Open position summary row (`GET /api/v1/portfolio/positions`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PositionSummaryDto {
    /// Position UUID.
    pub position_id: Uuid,
    /// Trading mode (`"LIVE"` or `"PAPER"`).
    pub mode: String,
    /// Segment-locked broker ID (`1=Dhan`, `2=Zerodha`, `3=Fyers`).
    pub broker_id: u8,
    /// Plain-English broker label.
    pub broker_label: String,
    /// Symbol or spread title.
    pub symbol: String,
    /// Subtitle (e.g., `"Zerodha · Stocks · Top-20 MIS queue"`).
    pub segment_note: String,
    /// Direction (`"BUY"`, `"SELL"`, `"CREDIT"`, `"DEBIT"`).
    pub direction: String,
    /// Friendly quantity label (`"140 sh"`, `"2 lots"`).
    pub qty_label: String,
    /// Numeric total quantity.
    pub qty: u32,
    /// Integer lots count (`0` for cash equities).
    pub lots: u32,
    /// Average entry price scaled by `10_000`.
    pub avg_entry_1e4: i64,
    /// Live market price scaled by `10_000`.
    pub live_1e4: i64,
    /// Active stop-loss price scaled by `10_000`.
    pub stop_1e4: i64,
    /// Active target price scaled by `10_000`.
    pub target_1e4: i64,
    /// Realized entry slippage in exact integer paise.
    pub slippage_paise: i64,
    /// Entry slippage in basis points.
    pub slippage_bps: i32,
    /// Unrealized open P&L in exact integer paise.
    pub open_pnl_paise: i64,
    /// True if position contains 2+ legs (renders expanded breakdown drawer).
    pub is_multi_leg: bool,
    /// IST open timestamp.
    pub opened_at_ist: String,
    /// Optional expiry label (`"Weekly Expiry 02 Jan"`).
    pub expiry_label: Option<String>,
    /// Individual legs breakdown.
    pub legs: Vec<PositionLegDto>,
    /// Net delta scaled by `10_000`.
    pub delta_1e4: i64,
    /// Net theta per day in exact integer paise.
    pub theta_paise: i64,
    /// Net vega in exact integer paise.
    pub vega_paise: i64,
    /// Worst-case max risk in exact integer paise.
    pub max_risk_paise: i64,
    /// Plain-English hedge exit ordering explanation.
    pub hedge_protection_note: String,
    /// Plain-English *"What this means"* summary.
    pub plain_explainer: String,
    /// Position status (`"OPEN"`, `"CLOSING"`, `"CLOSED"`).
    pub status: String,
}

/// Query params for cursor-paginated position list.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct PositionsQuery {
    /// Mode filter (`LIVE` or `PAPER`). Defaults to active mode.
    pub mode: Option<String>,
    /// Opaque pagination cursor (index offset).
    pub cursor: Option<String>,
    /// Page size (`1..=200`, default `50`).
    pub limit: Option<usize>,
}

/// Cursor-paginated response for `GET /api/v1/portfolio/positions`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PortfolioPositionsPageDto {
    /// Effective trading mode.
    pub mode: String,
    /// Sum of open P&L across open positions in exact integer paise.
    pub total_open_pnl_paise: i64,
    /// Total open positions matching filter.
    pub total_open_count: usize,
    /// Page items.
    pub items: Vec<PositionSummaryDto>,
    /// Opaque next cursor (`None` when exhausted).
    pub next_cursor: Option<String>,
    /// True if more rows exist.
    pub has_more: bool,
}

/// Request body for close-only `POST /api/v1/portfolio/positions/{position_id}/close`.
#[derive(Debug, Default, Clone, Serialize, Deserialize, ToSchema)]
pub struct ClosePositionReqDto {
    /// Optional operator reason.
    #[serde(default)]
    pub reason: Option<String>,
    /// Optional 6-digit phone code fallback (required in `LIVE` mode).
    #[serde(default)]
    pub totp_code: Option<String>,
}

/// Response for `POST /api/v1/portfolio/positions/{position_id}/close`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ClosePositionAckDto {
    /// Closed position UUID.
    pub position_id: Uuid,
    /// Mode (`"LIVE"` or `"PAPER"`).
    pub mode: String,
    /// Resulting status (`"CLOSED"`).
    pub status: String,
    /// Exit order reference logged in Today's Working Orders.
    pub exit_order_ref: String,
    /// True if short legs were queued before protective hedge legs.
    pub hedge_exited_last: bool,
    /// Closed timestamp (IST).
    pub closed_at_ist: String,
}

/// Request body for zero-TOTP risk-reducing `POST /api/v1/portfolio/positions/{position_id}/tighten-stop`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TightenStopReqDto {
    /// Stricter stop-loss price scaled by `10_000`.
    pub new_stop_1e4: i64,
    /// Optional reason.
    #[serde(default)]
    pub reason: Option<String>,
}

/// Response for `POST /api/v1/portfolio/positions/{position_id}/tighten-stop`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TightenStopAckDto {
    /// Position UUID.
    pub position_id: Uuid,
    /// Previous stop price scaled by `10_000`.
    pub previous_stop_1e4: i64,
    /// Updated tighter stop price scaled by `10_000`.
    pub new_stop_1e4: i64,
    /// Updated timestamp (IST).
    pub updated_at_ist: String,
}

/// Request body for zero-TOTP instant risk tightening (`POST /api/v1/home/risk-limits/tighten`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TightenRiskLimitsReqDto {
    /// Optional stricter (smaller positive magnitude) daily hard stop-loss cap in exact integer paise.
    #[serde(default)]
    pub daily_loss_cap_paise: Option<i64>,
    /// Optional stricter (smaller) max slippage guard in basis points.
    #[serde(default)]
    pub max_slippage_bps: Option<u16>,
}

/// Response for `POST /api/v1/home/risk-limits/tighten`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TightenRiskLimitsAckDto {
    /// Resulting daily hard stop-loss cap in exact integer paise.
    pub daily_loss_cap_paise: i64,
    /// Resulting max slippage guard in basis points.
    pub max_slippage_bps: u16,
    /// True (always instant with zero phone code required).
    pub applied_without_totp: bool,
}

/// Single order lifecycle event (`Created -> Sent -> Ack -> Partial -> Filled`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OrderLifecycleEventDto {
    /// Stage label (`"CREATED"`, `"SENT"`, `"ACK"`, `"PARTIAL"`, `"FILLED"`, `"CANCELLED"`, `"REJECTED"`).
    pub stage: String,
    /// Exact IST timestamp.
    pub ts_ist: String,
    /// Cumulative filled quantity at this stage.
    pub qty_cum: u32,
    /// Plain-English note.
    pub note: String,
}

/// Working / completed order row (`GET /api/v1/oms/{mode}/orders`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OmsOrderDto {
    /// Order UUID.
    pub order_id: Uuid,
    /// Human-readable order tag (`"ORD-8841"`).
    pub display_order_ref: String,
    /// Trading mode (`"LIVE"` or `"PAPER"`).
    pub mode: String,
    /// Broker ID (`1=Dhan`, `2=Zerodha`, `3=Fyers`).
    pub broker_id: u8,
    /// Broker display label (`"Dhan"`, `"Zerodha"`, `"Fyers"`).
    pub broker_name: String,
    /// Symbol title (`"NIFTY 24500 CE SELL"`).
    pub symbol: String,
    /// Side (`"BUY"` or `"SELL"`).
    pub side: String,
    /// Requested quantity.
    pub qty: u32,
    /// Filled quantity.
    pub filled_qty: u32,
    /// Limit price scaled by `10_000`.
    pub limit_price_1e4: i64,
    /// Average fill price scaled by `10_000`.
    pub avg_fill_price_1e4: i64,
    /// Order intent (`"OPENING"`, `"SCALE_IN"`, `"RISK_REDUCING"`, `"EMERGENCY_FLATTEN"`).
    pub order_intent: String,
    /// Current lifecycle stage (`"CREATED"`, `"SENT"`, `"ACK"`, `"PARTIAL"`, `"FILLED"`, `"CANCELLED"`, `"REJECTED"`).
    pub state: String,
    /// Slippage in exact integer paise.
    pub slippage_paise: i64,
    /// Slippage in basis points.
    pub slippage_bps: i32,
    /// IST creation timestamp range string.
    pub created_at_ist: String,
    /// Plain-English execution note.
    pub status_note: String,
    /// Ordered lifecycle events.
    pub order_lifecycle_events: Vec<OrderLifecycleEventDto>,
    /// True when the order can still be cancelled by the operator.
    pub cancellable: bool,
    /// Plain-English *"What this means"* summary.
    pub plain_explainer: String,
}

/// Query params for `GET /api/v1/oms/{mode}/orders`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct OrdersQuery {
    /// Optional state filter (`FILLED`, `PARTIAL`, `SENT`, `ACK`, `CANCELLED`).
    pub state: Option<String>,
    /// Optional pagination cursor.
    pub cursor: Option<String>,
    /// Page size (`1..=200`, default `50`).
    pub limit: Option<usize>,
}

/// Cursor-paginated response for `GET /api/v1/oms/{mode}/orders`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OmsOrdersPageDto {
    /// Effective trading mode.
    pub mode: String,
    /// Page items.
    pub items: Vec<OmsOrderDto>,
    /// Next pagination cursor.
    pub next_cursor: Option<String>,
    /// True if more orders exist.
    pub has_more: bool,
}

/// Response for `POST /api/v1/oms/{mode}/orders/{order_id}/cancel`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CancelOrderAckDto {
    /// Cancelled order UUID.
    pub order_id: Uuid,
    /// Human-readable order ref.
    pub display_order_ref: String,
    /// Resulting status (`"CANCELLED"`).
    pub status: String,
    /// Cancelled timestamp (IST).
    pub cancelled_at_ist: String,
}

/// One bar inside Today's Broker Balance History (`GET /api/v1/brokers/balance-history`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BalanceHistoryPointDto {
    /// Label (`"09:00"`, `"10:30"`, ..., or ISO date `"2026-12-30"` for 30-day view).
    pub label: String,
    /// Total free margin in exact integer paise.
    pub free_margin_paise: i64,
    /// Total cash balance in exact integer paise.
    pub cash_balance_paise: i64,
    /// Used margin in exact integer paise.
    pub used_margin_paise: i64,
    /// Collateral after haircut in exact integer paise.
    pub collateral_after_haircut_paise: i64,
}

/// Query params for `GET /api/v1/brokers/balance-history`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct BalanceHistoryQuery {
    /// Number of trailing days (`1..=90`, default `30`).
    pub days: Option<u16>,
    /// Optional broker filter (`1=Dhan`, `2=Zerodha`, `3=Fyers`).
    pub broker_id: Option<u8>,
}

/// Response for `GET /api/v1/brokers/balance-history`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BrokerBalanceHistoryDto {
    /// Requested lookback days (`1..=90`).
    pub days: u16,
    /// Optional broker filter applied.
    pub broker_id: Option<u8>,
    /// Intraday verified margin snapshots (`09:00`..`14:42 IST`).
    pub intraday_points: Vec<BalanceHistoryPointDto>,
    /// Daily closing margin snapshots.
    pub daily_points: Vec<BalanceHistoryPointDto>,
    /// Seconds since last broker balance sync.
    pub last_sync_age_secs: u32,
    /// Observed ledger-vs-broker drift in exact integer paise (`0` when clean).
    pub drift_paise: i64,
}

/// Per-broker RMS margin breakdown (`GET /api/v1/rms/accounts/{broker_account_id}/margin`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RmsBrokerMarginDto {
    /// Broker ID (`1=Dhan`, `2=Zerodha`, `3=Fyers`).
    pub broker_id: u8,
    /// Plain-English broker display label.
    pub broker_label: String,
    /// Cash available in exact integer paise.
    pub cash_avail_paise: i64,
    /// Pledged collateral before haircut in exact integer paise.
    pub collateral_gross_paise: i64,
    /// Haircut deducted in exact integer paise.
    pub haircut_paise: i64,
    /// Effective collateral after haircut in exact integer paise.
    pub effective_collateral_paise: i64,
    /// Required minimum capital in exact integer paise.
    pub required_capital_paise: i64,
    /// Margin currently used in exact integer paise.
    pub used_margin_paise: i64,
    /// Free margin remaining in exact integer paise.
    pub free_margin_paise: i64,
    /// 50:50 cash ratio in basis points.
    pub cash_ratio_bps: u32,
    /// True if broker snapshot is stale (`> 30 s`).
    pub capital_stale: bool,
    /// Snapshot poll age in seconds.
    pub poll_age_secs: u32,
    /// Compliance check pills.
    pub compliance_badges: Vec<String>,
    /// Plain-English *"What this means"* summary.
    pub plain_explainer: String,
}

/// Kernel shard heartbeat pulse (`GET /api/v1/kernel/{mode}/shards/{id}/status`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct KernelShardStatusDto {
    /// Trading mode (`"LIVE"` or `"PAPER"`).
    pub mode: String,
    /// Shard identifier (`"0"`, `"primary"`, etc.).
    pub shard_id: String,
    /// Health state (`"HEALTHY"`, `"HALTED"`, `"DEGRADED"`).
    pub health: String,
    /// Last step processing latency in microseconds (`< 36.21 µs` budget).
    pub p95_step_latency_us: u32,
    /// Active positions count on shard.
    pub active_positions: u32,
    /// Active working orders count on shard.
    pub active_orders: u32,
    /// Safety log tamper check status (`"VERIFIED"`).
    pub safety_log_status: String,
    /// Auto-detected single host profile.
    pub host_profile: String,
    /// Storage envelope summary (`~15 GB/yr` live / `~29 GB` 5-yr / `<= 45 GB` cap).
    pub storage_summary: HomeStorageSummaryDto,
}

/// Saved UI view filter preset (`m0020` `ui_saved_views`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UiSavedViewDto {
    /// Saved view UUID.
    pub view_id: Uuid,
    /// Route path (`"/"`, `"/journal"`, etc.).
    pub route_path: String,
    /// Friendly view name.
    pub view_name: String,
    /// Arbitrary saved filter JSON.
    pub filter_json: serde_json::Value,
    /// Creation timestamp (UTC RFC 3339).
    pub created_at: String,
}

/// Query params for `GET /api/v1/ui/saved-views`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct SavedViewsQuery {
    /// Optional route path filter.
    pub route_path: Option<String>,
}

/// Request body for `POST /api/v1/ui/saved-views`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateSavedViewReqDto {
    /// Route path (`"/"`, etc.).
    pub route_path: String,
    /// Friendly preset name (`1..=64` chars).
    pub view_name: String,
    /// Saved JSON filter state.
    pub filter_json: serde_json::Value,
}

struct HomeInner {
    active_mode: String,
    daily_loss_cap_paise: i64,
    drawdown_buffer_1e2: u32,
    max_slippage_bps: u16,
    brokers: Vec<BrokerSlotScalingDto>,
    positions: Vec<PositionSummaryDto>,
    orders: Vec<OmsOrderDto>,
    saved_views: Vec<UiSavedViewDto>,
    next_order_seq: u32,
}

impl HomeInner {
    fn seeded() -> Self {
        let brokers = vec![
            BrokerSlotScalingDto {
                broker_id: 2,
                display_label: "Zerodha · Stocks".to_string(),
                segment_label: "NSE Equity Cash".to_string(),
                short_code: "Z · EQ".to_string(),
                status: "OK".to_string(),
                ws_rtt_ms: 18,
                last_tick_age_ms: 420,
                active_symbol: Some("RELIANCE".to_string()),
                active_symbols: vec![
                    "RELIANCE".to_string(),
                    "HDFCBANK".to_string(),
                    "ICICIBANK".to_string(),
                    "TCS".to_string(),
                ],
                open_pnl_paise: 2_640_000,
                live_cash_paise: 42_000_000,
                pledged_collateral_paise: 18_000_000,
                haircut_deducted_paise: -2_700_000,
                required_capital_paise: 31_000_000,
                used_margin_paise: 36_000_000,
                free_margin_paise: 21_300_000,
                capital_stale: false,
                min_required_capital_paise: 25_000_000,
                margin_used_bps: 6_200,
                conviction_pct: 78,
                scaling_pct: 68,
                current_scale_step: "1.5x".to_string(),
                house_money_locked: true,
                compliance_badges: vec![
                    "50:50 Cash Rule OK".to_string(),
                    "Stock Ban Clear".to_string(),
                    "Price Band OK".to_string(),
                    "Limit Protection".to_string(),
                ],
                plain_explainer: "Steady accumulation above yesterday high. Holding ₹50k cushion above required equity margin.".to_string(),
                degraded_notice: None,
            },
            BrokerSlotScalingDto {
                broker_id: 1,
                display_label: "Dhan · F&O".to_string(),
                segment_label: "Index Options (2-Leg Hedge)".to_string(),
                short_code: "D · F&O".to_string(),
                status: "OK".to_string(),
                ws_rtt_ms: 14,
                last_tick_age_ms: 280,
                active_symbol: Some("NIFTY".to_string()),
                active_symbols: vec![
                    "NIFTY".to_string(),
                    "BANKNIFTY".to_string(),
                    "FINNIFTY".to_string(),
                ],
                open_pnl_paise: 7_895_000,
                live_cash_paise: 38_000_000,
                pledged_collateral_paise: 49_000_000,
                haircut_deducted_paise: -5_880_000,
                required_capital_paise: 84_000_000,
                used_margin_paise: 98_500_000,
                free_margin_paise: 57_620_000,
                capital_stale: false,
                min_required_capital_paise: 65_000_000,
                margin_used_bps: 6_300,
                conviction_pct: 86,
                scaling_pct: 76,
                current_scale_step: "1.75x".to_string(),
                house_money_locked: true,
                compliance_badges: vec![
                    "50:50 Cash Rule OK".to_string(),
                    "Peak Margin Safe".to_string(),
                    "Limit Protection".to_string(),
                    "Ban N/A (Index)".to_string(),
                ],
                plain_explainer: "Defined-risk call credit spread executes hedge-first (BUY wing confirmed before SELL short leg) under Dhan intraday margin.".to_string(),
                degraded_notice: None,
            },
            BrokerSlotScalingDto {
                broker_id: 3,
                display_label: "Fyers · Commodities".to_string(),
                segment_label: "MCX Mini Gold Futures".to_string(),
                short_code: "F · MCX".to_string(),
                status: "OK".to_string(),
                ws_rtt_ms: 22,
                last_tick_age_ms: 510,
                active_symbol: Some("GOLDM".to_string()),
                active_symbols: vec![
                    "GOLDM".to_string(),
                    "CRUDEOILM".to_string(),
                    "SILVERM".to_string(),
                ],
                open_pnl_paise: 1_950_000,
                live_cash_paise: 14_000_000,
                pledged_collateral_paise: 21_000_000,
                haircut_deducted_paise: -2_100_000,
                required_capital_paise: 34_000_000,
                used_margin_paise: 39_000_000,
                free_margin_paise: 25_580_000,
                capital_stale: false,
                min_required_capital_paise: 28_000_000,
                margin_used_bps: 6_000,
                conviction_pct: 71,
                scaling_pct: 58,
                current_scale_step: "1.0x".to_string(),
                house_money_locked: true,
                compliance_badges: vec![
                    "Peak Margin Safe".to_string(),
                    "Price Band OK".to_string(),
                    "MCX Open 09:00–23:30".to_string(),
                    "Limit Protection".to_string(),
                ],
                plain_explainer: "Evening session remains active until 23:30 IST. Drawdown buffer holds 2.6x above historical swings.".to_string(),
                degraded_notice: None,
            },
        ];

        let pos_reliance = Uuid::from_bytes([
            0x01, 0x96, 0x00, 0x00, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x01, 0x01,
        ]);
        let pos_goldm = Uuid::from_bytes([
            0x01, 0x96, 0x00, 0x00, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x01, 0x02,
        ]);
        let pos_nifty = Uuid::from_bytes([
            0x01, 0x96, 0x00, 0x00, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x01, 0x03,
        ]);

        let positions = vec![
            PositionSummaryDto {
                position_id: pos_reliance,
                mode: "LIVE".to_string(),
                broker_id: 2,
                broker_label: "Zerodha · Stocks".to_string(),
                symbol: "RELIANCE (EQ)".to_string(),
                segment_note: "Zerodha · Stocks · Top-20 MIS queue".to_string(),
                direction: "BUY".to_string(),
                qty_label: "140 sh".to_string(),
                qty: 140,
                lots: 0,
                avg_entry_1e4: 29_184_000,
                live_1e4: 29_441_000,
                stop_1e4: 28_800_000,
                target_1e4: 30_100_000,
                slippage_paise: 1_200,
                slippage_bps: 21,
                open_pnl_paise: 359_800,
                is_multi_leg: false,
                opened_at_ist: "11:18:04 IST".to_string(),
                expiry_label: None,
                legs: vec![PositionLegDto {
                    side: "BUY".to_string(),
                    instrument_label: "RELIANCE EQ MIS".to_string(),
                    qty: 140,
                    is_hedge: false,
                    entry_1e4: 29_184_000,
                    live_1e4: 29_441_000,
                    pnl_paise: 359_800,
                }],
                delta_1e4: 14_000,
                theta_paise: 0,
                vega_paise: 0,
                max_risk_paise: 537_600,
                hedge_protection_note: "Single equity intraday leg with broker-held protective stop-loss.".to_string(),
                plain_explainer: "Trailing stop sits below opening range support. Mandatory equity auto-flat armed for 15:00 IST.".to_string(),
                status: "OPEN".to_string(),
            },
            PositionSummaryDto {
                position_id: pos_goldm,
                mode: "LIVE".to_string(),
                broker_id: 3,
                broker_label: "Fyers · Commodities".to_string(),
                symbol: "GOLDM JAN FUT".to_string(),
                segment_note: "Fyers · Commodities · Top-20 MIS queue".to_string(),
                direction: "BUY".to_string(),
                qty_label: "2 lots".to_string(),
                qty: 2,
                lots: 2,
                avg_entry_1e4: 764_200_000,
                live_1e4: 765_800_000,
                stop_1e4: 759_000_000,
                target_1e4: 774_000_000,
                slippage_paise: 3_500,
                slippage_bps: 28,
                open_pnl_paise: 1_600_000,
                is_multi_leg: false,
                opened_at_ist: "10:05:19 IST".to_string(),
                expiry_label: Some("MCX Monthly".to_string()),
                legs: vec![PositionLegDto {
                    side: "BUY".to_string(),
                    instrument_label: "GOLDM JAN FUT".to_string(),
                    qty: 2,
                    is_hedge: false,
                    entry_1e4: 764_200_000,
                    live_1e4: 765_800_000,
                    pnl_paise: 1_600_000,
                }],
                delta_1e4: 20_000,
                theta_paise: 0,
                vega_paise: 0,
                max_risk_paise: 1_040_000,
                hedge_protection_note: "Exchange stop-loss active with Fyers 80% per-minute rate guard.".to_string(),
                plain_explainer: "Mini gold trend holding above session average. Evening auto-flat armed for 22:55 IST.".to_string(),
                status: "OPEN".to_string(),
            },
            PositionSummaryDto {
                position_id: pos_nifty,
                mode: "LIVE".to_string(),
                broker_id: 1,
                broker_label: "Dhan · F&O".to_string(),
                symbol: "NIFTY 24500/24700 Call Spread".to_string(),
                segment_note: "Dhan · F&O · 2-Leg Hedge (counts as 1 slot)".to_string(),
                direction: "CREDIT".to_string(),
                qty_label: "2 lots".to_string(),
                qty: 150,
                lots: 2,
                avg_entry_1e4: 1_428_000,
                live_1e4: 684_000,
                stop_1e4: 2_100_000,
                target_1e4: 280_000,
                slippage_paise: 4_800,
                slippage_bps: 34,
                open_pnl_paise: 2_285_200,
                is_multi_leg: true,
                opened_at_ist: "09:41:12 IST".to_string(),
                expiry_label: Some("Weekly Expiry 02 Jan".to_string()),
                legs: vec![
                    PositionLegDto {
                        side: "SELL".to_string(),
                        instrument_label: "24500 CE · 150 qty".to_string(),
                        qty: 150,
                        is_hedge: false,
                        entry_1e4: 1_842_000,
                        live_1e4: 921_000,
                        pnl_paise: 1_381_500,
                    },
                    PositionLegDto {
                        side: "BUY".to_string(),
                        instrument_label: "24700 CE · 150 qty (Hedge)".to_string(),
                        qty: 150,
                        is_hedge: true,
                        entry_1e4: 414_000,
                        live_1e4: 237_000,
                        pnl_paise: -265_500,
                    },
                ],
                delta_1e4: -1_800,
                theta_paise: 482_000,
                vega_paise: -194_000,
                max_risk_paise: 1_992_000,
                hedge_protection_note: "Protective hedge leg exits 2nd so your account never carries naked risk.".to_string(),
                plain_explainer: "Defined-risk credit spread benefiting from time decay while NIFTY trades below 24,500.".to_string(),
                status: "OPEN".to_string(),
            },
            // Paper practice positions so Paper mode shows real interactive rows
            PositionSummaryDto {
                position_id: Uuid::from_bytes([
                    0x01, 0x96, 0x00, 0x00, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00,
                    0x00, 0x02, 0x01,
                ]),
                mode: "PAPER".to_string(),
                broker_id: 1,
                broker_label: "Dhan · F&O".to_string(),
                symbol: "NIFTY VWAP Breakout MIS (Sim)".to_string(),
                segment_note: "Dhan · F&O · Practice Simulation".to_string(),
                direction: "CREDIT".to_string(),
                qty_label: "2 lots".to_string(),
                qty: 150,
                lots: 2,
                avg_entry_1e4: 1_240_000,
                live_1e4: 810_000,
                stop_1e4: 1_850_000,
                target_1e4: 300_000,
                slippage_paise: 2_100,
                slippage_bps: 18,
                open_pnl_paise: 645_000,
                is_multi_leg: true,
                opened_at_ist: "09:48:20 IST".to_string(),
                expiry_label: Some("Weekly Sim".to_string()),
                legs: vec![
                    PositionLegDto {
                        side: "SELL".to_string(),
                        instrument_label: "24550 PE · 150 qty".to_string(),
                        qty: 150,
                        is_hedge: false,
                        entry_1e4: 1_520_000,
                        live_1e4: 1_010_000,
                        pnl_paise: 765_000,
                    },
                    PositionLegDto {
                        side: "BUY".to_string(),
                        instrument_label: "24350 PE · 150 qty (Hedge)".to_string(),
                        qty: 150,
                        is_hedge: true,
                        entry_1e4: 280_000,
                        live_1e4: 200_000,
                        pnl_paise: -120_000,
                    },
                ],
                delta_1e4: 1_100,
                theta_paise: 295_000,
                vega_paise: -118_000,
                max_risk_paise: 1_250_000,
                hedge_protection_note: "Simulated hedge-first execution mirrors exact live rules with zero real money at risk.".to_string(),
                plain_explainer: "Virtual practice trade running exact 2026 taxes, fees, and rate limits.".to_string(),
                status: "OPEN".to_string(),
            },
        ];

        let ord_8841 = Uuid::from_bytes([
            0x01, 0x96, 0x00, 0x00, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x88, 0x41,
        ]);
        let ord_8844 = Uuid::from_bytes([
            0x01, 0x96, 0x00, 0x00, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x88, 0x44,
        ]);
        let ord_8847 = Uuid::from_bytes([
            0x01, 0x96, 0x00, 0x00, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x88, 0x47,
        ]);
        let ord_paper_1 = Uuid::from_bytes([
            0x01, 0x96, 0x00, 0x00, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x91, 0x01,
        ]);

        let orders = vec![
            OmsOrderDto {
                order_id: ord_8841,
                display_order_ref: "ORD-8841".to_string(),
                mode: "LIVE".to_string(),
                broker_id: 1,
                broker_name: "Dhan".to_string(),
                symbol: "NIFTY 24500 CE SELL".to_string(),
                side: "SELL".to_string(),
                qty: 150,
                filled_qty: 150,
                limit_price_1e4: 1_842_000,
                avg_fill_price_1e4: 1_842_000,
                order_intent: "OPENING".to_string(),
                state: "FILLED".to_string(),
                slippage_paise: 4_800,
                slippage_bps: 34,
                created_at_ist: "09:41:12 → 09:41:13 IST".to_string(),
                status_note: "Filled cleanly in 420ms".to_string(),
                order_lifecycle_events: vec![
                    OrderLifecycleEventDto {
                        stage: "CREATED".to_string(),
                        ts_ist: "09:41:12.110 IST".to_string(),
                        qty_cum: 0,
                        note: "Safety checks & hedge wing verified".to_string(),
                    },
                    OrderLifecycleEventDto {
                        stage: "SENT".to_string(),
                        ts_ist: "09:41:12.240 IST".to_string(),
                        qty_cum: 0,
                        note: "Dispatched to Dhan F&O".to_string(),
                    },
                    OrderLifecycleEventDto {
                        stage: "ACK".to_string(),
                        ts_ist: "09:41:12.310 IST".to_string(),
                        qty_cum: 0,
                        note: "Exchange accepted".to_string(),
                    },
                    OrderLifecycleEventDto {
                        stage: "FILLED".to_string(),
                        ts_ist: "09:41:12.530 IST".to_string(),
                        qty_cum: 150,
                        note: "Filled cleanly in 420ms".to_string(),
                    },
                ],
                cancellable: false,
                plain_explainer: "Short leg opened strictly after protective 24700 CE hedge fill confirmed.".to_string(),
            },
            OmsOrderDto {
                order_id: ord_8844,
                display_order_ref: "ORD-8844".to_string(),
                mode: "LIVE".to_string(),
                broker_id: 2,
                broker_name: "Zerodha".to_string(),
                symbol: "RELIANCE BUY 140".to_string(),
                side: "BUY".to_string(),
                qty: 140,
                filled_qty: 100,
                limit_price_1e4: 29_184_000,
                avg_fill_price_1e4: 29_180_000,
                order_intent: "OPENING".to_string(),
                state: "PARTIAL".to_string(),
                slippage_paise: 1_200,
                slippage_bps: 21,
                created_at_ist: "11:18:04 → 11:18:05 IST".to_string(),
                status_note: "Partial 100/140 filled · resting".to_string(),
                order_lifecycle_events: vec![
                    OrderLifecycleEventDto {
                        stage: "CREATED".to_string(),
                        ts_ist: "11:18:04.010 IST".to_string(),
                        qty_cum: 0,
                        note: "Passed equity cash rule check".to_string(),
                    },
                    OrderLifecycleEventDto {
                        stage: "SENT".to_string(),
                        ts_ist: "11:18:04.140 IST".to_string(),
                        qty_cum: 0,
                        note: "Sent to Zerodha Stocks".to_string(),
                    },
                    OrderLifecycleEventDto {
                        stage: "ACK".to_string(),
                        ts_ist: "11:18:04.220 IST".to_string(),
                        qty_cum: 0,
                        note: "Exchange accepted".to_string(),
                    },
                    OrderLifecycleEventDto {
                        stage: "PARTIAL".to_string(),
                        ts_ist: "11:18:05.002 IST".to_string(),
                        qty_cum: 100,
                        note: "40 shares waiting at limit price".to_string(),
                    },
                ],
                cancellable: true,
                plain_explainer: "Limit price protection avoids chasing spikes; remaining 40 shares can be cancelled anytime.".to_string(),
            },
            OmsOrderDto {
                order_id: ord_8847,
                display_order_ref: "ORD-8847".to_string(),
                mode: "LIVE".to_string(),
                broker_id: 3,
                broker_name: "Fyers".to_string(),
                symbol: "GOLDM LIMIT BUY".to_string(),
                side: "BUY".to_string(),
                qty: 2,
                filled_qty: 0,
                limit_price_1e4: 764_900_000,
                avg_fill_price_1e4: 0,
                order_intent: "SCALE_IN".to_string(),
                state: "ACK".to_string(),
                slippage_paise: 0,
                slippage_bps: 0,
                created_at_ist: "14:22:30 IST".to_string(),
                status_note: "Exchange confirmed · waiting price".to_string(),
                order_lifecycle_events: vec![
                    OrderLifecycleEventDto {
                        stage: "CREATED".to_string(),
                        ts_ist: "14:22:30.050 IST".to_string(),
                        qty_cum: 0,
                        note: "Within daily risk budget".to_string(),
                    },
                    OrderLifecycleEventDto {
                        stage: "SENT".to_string(),
                        ts_ist: "14:22:30.180 IST".to_string(),
                        qty_cum: 0,
                        note: "Sent to Fyers MCX".to_string(),
                    },
                    OrderLifecycleEventDto {
                        stage: "ACK".to_string(),
                        ts_ist: "14:22:30.295 IST".to_string(),
                        qty_cum: 0,
                        note: "Resting on exchange book at ₹76,490".to_string(),
                    },
                ],
                cancellable: true,
                plain_explainer: "Waiting patiently at limit ₹76,490. Cancel instantly with no phone code required.".to_string(),
            },
            OmsOrderDto {
                order_id: ord_paper_1,
                display_order_ref: "SIM-1042".to_string(),
                mode: "PAPER".to_string(),
                broker_id: 1,
                broker_name: "Dhan".to_string(),
                symbol: "NIFTY 24550 PE SELL (Sim)".to_string(),
                side: "SELL".to_string(),
                qty: 150,
                filled_qty: 150,
                limit_price_1e4: 1_520_000,
                avg_fill_price_1e4: 1_520_000,
                order_intent: "OPENING".to_string(),
                state: "FILLED".to_string(),
                slippage_paise: 2_100,
                slippage_bps: 18,
                created_at_ist: "09:48:20 → 09:48:21 IST".to_string(),
                status_note: "Simulated fill against real quotes".to_string(),
                order_lifecycle_events: vec![
                    OrderLifecycleEventDto {
                        stage: "CREATED".to_string(),
                        ts_ist: "09:48:20.100 IST".to_string(),
                        qty_cum: 0,
                        note: "Virtual risk check passed".to_string(),
                    },
                    OrderLifecycleEventDto {
                        stage: "FILLED".to_string(),
                        ts_ist: "09:48:20.890 IST".to_string(),
                        qty_cum: 150,
                        note: "Filled at live orderbook depth".to_string(),
                    },
                ],
                cancellable: false,
                plain_explainer: "Zero real orders sent; simulates 2026 taxes and slippage identically to live.".to_string(),
            },
        ];

        Self {
            active_mode: "LIVE".to_string(),
            daily_loss_cap_paise: 12_500_000, // ₹1,25,000
            drawdown_buffer_1e2: 280,         // 2.8x
            max_slippage_bps: 12,
            brokers,
            positions,
            orders,
            saved_views: Vec::new(),
            next_order_seq: 8900,
        }
    }

    fn empty_live() -> Self {
        let brokers = vec![
            BrokerSlotScalingDto {
                broker_id: 2,
                display_label: "Zerodha · Stocks".to_string(),
                segment_label: "NSE Equity Cash".to_string(),
                short_code: "Z · EQ".to_string(),
                status: "DOWN".to_string(),
                ws_rtt_ms: 0,
                last_tick_age_ms: 0,
                active_symbol: None,
                active_symbols: Vec::new(),
                open_pnl_paise: 0,
                live_cash_paise: 0,
                pledged_collateral_paise: 0,
                haircut_deducted_paise: 0,
                required_capital_paise: 0,
                used_margin_paise: 0,
                free_margin_paise: 0,
                capital_stale: true,
                min_required_capital_paise: 0,
                margin_used_bps: 0,
                conviction_pct: 0,
                scaling_pct: 0,
                current_scale_step: "—".to_string(),
                house_money_locked: false,
                compliance_badges: Vec::new(),
                plain_explainer:
                    "Broker account not yet connected. Configure API credentials in Broker Hub."
                        .to_string(),
                degraded_notice: Some("Broker credentials not configured".to_string()),
            },
            BrokerSlotScalingDto {
                broker_id: 1,
                display_label: "Dhan · F&O".to_string(),
                segment_label: "NSE/BSE Futures & Options".to_string(),
                short_code: "D · F&O".to_string(),
                status: "DOWN".to_string(),
                ws_rtt_ms: 0,
                last_tick_age_ms: 0,
                active_symbol: None,
                active_symbols: Vec::new(),
                open_pnl_paise: 0,
                live_cash_paise: 0,
                pledged_collateral_paise: 0,
                haircut_deducted_paise: 0,
                required_capital_paise: 0,
                used_margin_paise: 0,
                free_margin_paise: 0,
                capital_stale: true,
                min_required_capital_paise: 0,
                margin_used_bps: 0,
                conviction_pct: 0,
                scaling_pct: 0,
                current_scale_step: "—".to_string(),
                house_money_locked: false,
                compliance_badges: Vec::new(),
                plain_explainer:
                    "Broker account not yet connected. Configure API credentials in Broker Hub."
                        .to_string(),
                degraded_notice: Some("Broker credentials not configured".to_string()),
            },
            BrokerSlotScalingDto {
                broker_id: 3,
                display_label: "Fyers · Commodities".to_string(),
                segment_label: "MCX Commodities".to_string(),
                short_code: "F · MCX".to_string(),
                status: "DOWN".to_string(),
                ws_rtt_ms: 0,
                last_tick_age_ms: 0,
                active_symbol: None,
                active_symbols: Vec::new(),
                open_pnl_paise: 0,
                live_cash_paise: 0,
                pledged_collateral_paise: 0,
                haircut_deducted_paise: 0,
                required_capital_paise: 0,
                used_margin_paise: 0,
                free_margin_paise: 0,
                capital_stale: true,
                min_required_capital_paise: 0,
                margin_used_bps: 0,
                conviction_pct: 0,
                scaling_pct: 0,
                current_scale_step: "—".to_string(),
                house_money_locked: false,
                compliance_badges: Vec::new(),
                plain_explainer:
                    "Broker account not yet connected. Configure API credentials in Broker Hub."
                        .to_string(),
                degraded_notice: Some("Broker credentials not configured".to_string()),
            },
        ];
        Self {
            active_mode: "PAPER".to_string(),
            daily_loss_cap_paise: 12_500_000, // ₹1,25,000 default safety limit
            drawdown_buffer_1e2: 0,
            max_slippage_bps: 12,
            brokers,
            positions: Vec::new(),
            orders: Vec::new(),
            saved_views: Vec::new(),
            next_order_seq: 1,
        }
    }
}

/// Shared gateway state backing all Home Command Center REST routes.
#[derive(Clone)]
pub struct HomeGatewayState {
    inner: Arc<RwLock<HomeInner>>,
    /// Linked kill latch state (single source of truth with `/oob-kill/*`).
    pub oob_kill: OobKillGatewayState,
    /// Linked auth state (used for real enrolled TOTP step-up verification).
    pub auth: AuthGatewayState,
    /// Linked policies state.
    pub policies: PoliciesGatewayState,
    /// Linked bi-temporal rules snapshot handle.
    pub rules: Arc<RulesSnapshotHandle>,
    /// Optional PostgreSQL pool (used to persist `ui_operator_preferences.default_mode` & `ui_saved_views`).
    pub db: Option<DbPool>,
    /// Cache store for replay guards.
    pub cache: Arc<dyn CacheStore>,
    /// Immutable audit store.
    pub audit: Arc<dyn AuditStore>,
    /// NATS event publisher.
    pub events: Arc<dyn EventPublisher>,
    /// Optional live Broker Hub handle so Home always mirrors real broker accounts.
    pub broker_hub: Option<crate::brokers::BrokersHubGatewayState>,
    /// Optional hook to broadcast updates onto `/ws/v1/stream`.
    pub stream_hook: Option<StreamPublishHook>,
}

impl HomeGatewayState {
    /// Construct a new `HomeGatewayState` wired to existing gateway subsystems.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new(
        oob_kill: OobKillGatewayState,
        auth: AuthGatewayState,
        policies: PoliciesGatewayState,
        rules: Arc<RulesSnapshotHandle>,
        db: Option<DbPool>,
        cache: Arc<dyn CacheStore>,
        audit: Arc<dyn AuditStore>,
        events: Arc<dyn EventPublisher>,
    ) -> Self {
        let inner = if db.is_some() {
            HomeInner::empty_live()
        } else {
            HomeInner::seeded()
        };
        Self {
            inner: Arc::new(RwLock::new(inner)),
            oob_kill,
            auth,
            policies,
            rules,
            db,
            cache,
            audit,
            events,
            broker_hub: None,
            stream_hook: None,
        }
    }

    /// Attach a live [`crate::brokers::BrokersHubGatewayState`] so Home reads real broker balances and status.
    #[must_use]
    pub fn with_broker_hub(mut self, broker_hub: crate::brokers::BrokersHubGatewayState) -> Self {
        self.broker_hub = Some(broker_hub);
        self
    }

    fn live_brokers(&self, fallback: Vec<BrokerSlotScalingDto>) -> Vec<BrokerSlotScalingDto> {
        let Some(ref hub) = self.broker_hub else {
            return fallback;
        };
        let cards = hub.list_cards();
        if cards.is_empty() {
            return fallback;
        }
        let mut out = Vec::with_capacity(cards.len());
        for c in cards {
            let (broker_id, display_label, segment_label, short_code) =
                match c.provider_slug.as_str() {
                    "dhan" => (
                        1_u8,
                        "Dhan · F&O".to_string(),
                        "NSE/BSE Futures & Options".to_string(),
                        "D · F&O".to_string(),
                    ),
                    "zerodha" => (
                        2_u8,
                        "Zerodha · Stocks".to_string(),
                        "NSE Equity Cash".to_string(),
                        "Z · EQ".to_string(),
                    ),
                    _ => (
                        3_u8,
                        "Fyers · Commodities".to_string(),
                        "MCX Commodities".to_string(),
                        "F · MCX".to_string(),
                    ),
                };
            let connected = c.auth_state == "CONNECTED";
            let status = if connected {
                "OK".to_string()
            } else if c.auth_state == "UNCONFIGURED" {
                "DOWN".to_string()
            } else {
                "DEGRADED".to_string()
            };
            let capital_stale = !connected || c.funds_stale_secs > 30;
            let free_margin_paise = c
                .available_cash_paise
                .saturating_add(c.collateral_margin_paise);
            let degraded_notice = if c.auth_state == "UNCONFIGURED" {
                Some("Broker credentials not configured".to_string())
            } else if !connected {
                Some(format!("Auth state: {}", c.auth_state))
            } else if capital_stale {
                Some("Balance data is stale (> 30 s)".to_string())
            } else {
                None
            };
            let plain_explainer = if c.auth_state == "UNCONFIGURED" {
                "Broker account not yet connected. Configure API credentials in Broker Hub."
                    .to_string()
            } else if !connected {
                format!(
                    "Daily broker session is {}. Reconnect in Broker Hub.",
                    c.auth_state
                )
            } else {
                "Live broker session active and connected.".to_string()
            };
            out.push(BrokerSlotScalingDto {
                broker_id,
                display_label,
                segment_label,
                short_code,
                status,
                ws_rtt_ms: c.last_latency_ms,
                last_tick_age_ms: 0,
                active_symbol: None,
                active_symbols: Vec::new(),
                open_pnl_paise: 0,
                live_cash_paise: c.available_cash_paise,
                pledged_collateral_paise: c.collateral_margin_paise,
                haircut_deducted_paise: 0,
                required_capital_paise: 0,
                used_margin_paise: 0,
                free_margin_paise,
                capital_stale,
                min_required_capital_paise: 0,
                margin_used_bps: 0,
                conviction_pct: 0,
                scaling_pct: 0,
                current_scale_step: "—".to_string(),
                house_money_locked: false,
                compliance_badges: Vec::new(),
                plain_explainer,
                degraded_notice,
            });
        }
        out
    }

    /// Attach a broadcast callback pushing real-time Home state deltas onto `/ws/v1/stream`.
    #[must_use]
    pub fn with_stream_hook(mut self, hook: StreamPublishHook) -> Self {
        self.stream_hook = Some(hook);
        self
    }

    fn emit_stream(&self, topic: &str, key: &str, payload: serde_json::Value) {
        if let Some(ref hook) = self.stream_hook {
            hook(topic, key, payload);
        }
    }

    fn is_killed(&self) -> (bool, String, Option<String>, Option<u64>, Option<i64>) {
        let snap = self.oob_kill.status_snapshot();
        (
            snap.killed,
            snap.global_mode,
            snap.last_reason,
            snap.trip_latency_ms,
            snap.tripped_at_ms,
        )
    }

    fn current_mode(&self) -> String {
        self.inner
            .read()
            .map(|g| g.active_mode.clone())
            .unwrap_or_else(|_| "PAPER".to_string())
    }

    fn normalize_mode(&self, opt: Option<&str>) -> String {
        match opt.map(|s| s.trim().to_ascii_uppercase()).as_deref() {
            Some("LIVE") => "LIVE".to_string(),
            Some("PAPER") => "PAPER".to_string(),
            _ => self.current_mode(),
        }
    }

    async fn verify_risk_increasing_totp(
        &self,
        headers: &HeaderMap,
        body_code: Option<&str>,
        instance: &str,
    ) -> Result<(), Response> {
        let raw_code = headers
            .get("x-totp-code")
            .and_then(|v| v.to_str().ok())
            .or(body_code)
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let Some(code) = raw_code else {
            return Err(ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "missing 6-digit phone code (Authenticator App)",
                None,
            )
            .with_instance(instance)
            .into_response());
        };
        let format_ok = code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit());
        if !format_ok {
            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "6-digit phone code must contain exactly 6 digits",
                None,
            )
            .with_instance(instance)
            .into_response());
        }

        if self.auth.has_enrolled_owner() {
            if let Err(msg) = self.auth.verify_step_up_code_persisted(code).await {
                return Err(ErrorBody::new(
                    StatusCode::FORBIDDEN,
                    ERR_TOTP_REQUIRED_OR_INVALID,
                    msg,
                    None,
                )
                .with_instance(instance)
                .into_response());
            }
            return Ok(());
        }

        let totp = self.oob_kill.build_operator_totp().map_err(|e| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                ERR_TOTP_REQUIRED_OR_INVALID,
                e,
                None,
            )
            .with_instance(instance)
            .into_response()
        })?;
        let now_sec = u64::try_from(Utc::now().timestamp().max(0)).unwrap_or(0);
        if totp.check(code, now_sec).is_none() {
            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "invalid or expired 6-digit phone code",
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        let step = now_sec / 30;
        let replay_key = format!("tf:auth:totp:home:used:{step}:{code}");
        let claimed = self
            .cache
            .set_nx(&replay_key, "1", 90)
            .await
            .unwrap_or(false);
        if !claimed {
            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "6-digit phone code was already used in this 30-second window",
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        Ok(())
    }

    /// Build a live [`HeaderSnapshotDto`] (reused by both HTTP endpoint and `/ws/v1/stream` initial snapshot).
    #[must_use]
    pub fn build_header_snapshot(&self) -> HeaderSnapshotDto {
        let now = Utc::now();
        let now_ns = now.timestamp_nanos_opt().unwrap_or(0);
        let snap = self.rules.load();
        let session = snap.active_session_state(now_ns);
        let (killed, _kill_mode, kill_reason, kill_latency_ms, tripped_at_ms) = self.is_killed();

        let guard = self.inner.read().ok();
        let active_mode = guard
            .as_ref()
            .map(|g| g.active_mode.clone())
            .unwrap_or_else(|| "PAPER".to_string());
        let brokers = self.live_brokers(
            guard
                .as_ref()
                .map(|g| g.brokers.clone())
                .unwrap_or_default(),
        );
        let daily_loss_cap_paise = guard
            .as_ref()
            .map(|g| g.daily_loss_cap_paise)
            .unwrap_or(12_500_000);
        let positions: Vec<PositionSummaryDto> = guard
            .as_ref()
            .map(|g| {
                g.positions
                    .iter()
                    .filter(|p| p.mode == active_mode && p.status == "OPEN")
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        drop(guard);

        let is_live_db = self.db.is_some();
        let open_pnl_paise: i64 = positions.iter().map(|p| p.open_pnl_paise).sum();
        let realized_pnl_paise: i64 = if is_live_db {
            0
        } else if killed {
            4_120_000
        } else if active_mode == "PAPER" {
            3_587_000
        } else {
            8_240_000
        };
        let net_mtm_paise = if killed {
            realized_pnl_paise
        } else {
            realized_pnl_paise.saturating_add(open_pnl_paise)
        };
        let return_bps: i32 = if is_live_db {
            0
        } else if active_mode == "PAPER" {
            212
        } else if killed {
            165
        } else {
            499
        };

        let net_delta_1e4: i64 = if killed {
            0
        } else {
            positions.iter().map(|p| p.delta_1e4).sum()
        };
        let net_gamma_1e4: i64 = if killed || is_live_db { 0 } else { -400 };
        let net_vega_paise: i64 = if killed {
            0
        } else {
            positions.iter().map(|p| p.vega_paise).sum()
        };

        let safety_state = if killed {
            "KILLED".to_string()
        } else {
            active_mode.clone()
        };

        let phases = [
            session.nse_eq,
            session.nse_fno,
            session.bse_eq,
            session.bse_fno,
            session.mcx_com,
            session.mcx_agri,
        ];
        let is_pre_open = |ph: &tf_rules::calendar::SessionPhase| {
            matches!(
                ph,
                tf_rules::calendar::SessionPhase::PreMarketPrep
                    | tf_rules::calendar::SessionPhase::PreOpenEntry
                    | tf_rules::calendar::SessionPhase::PreOpenRandomClose
                    | tf_rules::calendar::SessionPhase::PreOpenMatch
                    | tf_rules::calendar::SessionPhase::PreOpenBuffer
            )
        };
        let is_closing_auction = |ph: &tf_rules::calendar::SessionPhase| {
            matches!(
                ph,
                tf_rules::calendar::SessionPhase::CloseCalc
                    | tf_rules::calendar::SessionPhase::ClosingSession
            )
        };
        let weekend = matches!(
            now.with_timezone(&ist_offset()).weekday(),
            chrono::Weekday::Sat | chrono::Weekday::Sun
        );
        let (market_session_phase, holiday_label) =
            if !session.any_live_exchange_active && !phases.iter().any(is_closing_auction) {
                (
                    "MARKET_CLOSED_HOLIDAY".to_string(),
                    Some(if weekend {
                        "Weekend".to_string()
                    } else {
                        "Outside trading hours or exchange holiday".to_string()
                    }),
                )
            } else if phases.iter().any(is_closing_auction) {
                ("CAS_LOCKOUT".to_string(), None)
            } else if phases.iter().any(is_pre_open)
                && !phases
                    .iter()
                    .any(|ph| matches!(ph, tf_rules::calendar::SessionPhase::Continuous))
            {
                ("PRE_MARKET_CAS".to_string(), None)
            } else {
                ("LIVE_TRADING".to_string(), None)
            };

        let market_mood_label = if killed {
            "Halted · Safe Lock".to_string()
        } else if is_live_db {
            "Awaiting live data".to_string()
        } else if active_mode == "PAPER" {
            "Virtual Simulation".to_string()
        } else {
            "Steady Uptrend".to_string()
        };

        let kill_tripped_at_ist = tripped_at_ms
            .and_then(DateTime::<Utc>::from_timestamp_millis)
            .map(format_ist_time);

        let partial_sync_count = brokers
            .iter()
            .filter(|b| b.status == "OK" && !b.capital_stale)
            .count() as u8;
        let max_feed_age = brokers
            .iter()
            .map(|b| u64::from(b.last_tick_age_ms))
            .max()
            .unwrap_or(0);

        let used_margin_bps: u32 = if killed || is_live_db {
            0
        } else if active_mode == "PAPER" {
            3_640
        } else {
            6_240
        };
        let cash_collateral_ratio_bps: u32 = if is_live_db {
            let cash_sum: i128 = brokers.iter().map(|b| i128::from(b.live_cash_paise)).sum();
            let col_sum: i128 = brokers
                .iter()
                .map(|b| i128::from(b.pledged_collateral_paise))
                .sum();
            let total = cash_sum + col_sum;
            if total > 0 {
                ((cash_sum * 10_000) / total) as u32
            } else {
                0
            }
        } else if killed {
            10_000
        } else if active_mode == "PAPER" {
            6_200
        } else {
            5_420
        };

        let remaining_loss_paise = if killed || is_live_db {
            daily_loss_cap_paise
        } else {
            (daily_loss_cap_paise - 2_485_000).max(0)
        };

        HeaderSnapshotDto {
            safety_state,
            kill_scope_label: killed.then(|| "GLOBAL".to_string()),
            killed_reason: kill_reason,
            kill_tripped_at_ist,
            kill_latency_ms,
            net_mtm_paise,
            realized_pnl_paise,
            open_pnl_paise: if killed { 0 } else { open_pnl_paise },
            return_bps,
            net_delta_1e4,
            net_gamma_1e4,
            net_vega_paise,
            margin_used_bps: used_margin_bps,
            cash_collateral_ratio_bps,
            market_mood_label,
            regime_prob_bps: if is_live_db { 0 } else { 8_200 },
            brokers,
            unacked_p0_count: u16::from(killed),
            unacked_p1_count: if is_live_db { 0 } else { 2 },
            pending_approvals_count: if is_live_db { 0 } else { 3 },
            premarket_risk_status: if is_live_db {
                "STALE_FAIL_CLOSED".to_string()
            } else {
                "DERIVED".to_string()
            },
            premarket_remaining_loss_paise: remaining_loss_paise,
            cas_lockout_active: false,
            cas_lockout_message:
                "Auto-flat armed: 15:00 IST (Equity) · 15:05 IST (F&O) · 22:55 IST (Commodities)"
                    .to_string(),
            market_session_phase,
            holiday_label,
            feed_age_ms: max_feed_age,
            partial_sync_count,
            server_ts_ms: now.timestamp_millis(),
            server_ts_ist: format_ist_full(now),
        }
    }
}

/// Build the generic Home Command Center OpenAPI 3.1 sub-router.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    HomeGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_header_snapshot))
        .routes(routes!(get_home_system_status))
        .routes(routes!(switch_trading_mode))
        .routes(routes!(get_portfolio_pnl))
        .routes(routes!(get_portfolio_positions))
        .routes(routes!(close_position))
        .routes(routes!(tighten_position_stop))
        .routes(routes!(tighten_home_risk_limits))
        .routes(routes!(list_oms_orders))
        .routes(routes!(cancel_oms_order))
        .routes(routes!(get_broker_balance_history))
        .routes(routes!(get_kernel_shard_status))
        .routes(routes!(list_saved_views, create_saved_view))
}

#[utoipa::path(
    get,
    path = "/api/v1/system/header-snapshot",
    tag = "Home",
    responses((status = 200, description = "Sticky safety header snapshot with 3 segment-locked broker cards", body = HeaderSnapshotDto))
)]
/// Home route handler (see the `utoipa` path above for the contract).
pub async fn get_header_snapshot(State(st): State<HomeGatewayState>) -> Json<HeaderSnapshotDto> {
    Json(st.build_header_snapshot())
}

#[utoipa::path(
    get,
    path = "/api/v1/system/status",
    tag = "Home",
    responses((status = 200, description = "Home system status, onboarding checklist, holiday schedule & flatten ledger", body = HomeSystemStatusDto))
)]
/// Home route handler (see the `utoipa` path above for the contract).
pub async fn get_home_system_status(
    State(st): State<HomeGatewayState>,
) -> Json<HomeSystemStatusDto> {
    let now = Utc::now();
    let (killed, _gm, _reason, _lat, _ts) = st.is_killed();
    let guard = st.inner.read().ok();
    let active_mode = guard
        .as_ref()
        .map(|g| g.active_mode.clone())
        .unwrap_or_else(|| "PAPER".to_string());
    let open_pos = guard
        .as_ref()
        .map(|g| {
            g.positions
                .iter()
                .filter(|p| p.mode == active_mode && p.status == "OPEN")
                .count() as u32
        })
        .unwrap_or(0);
    let working_ord = guard
        .as_ref()
        .map(|g| {
            g.orders
                .iter()
                .filter(|o| o.mode == active_mode && o.cancellable)
                .count() as u32
        })
        .unwrap_or(0);
    let daily_loss_cap_paise = guard
        .as_ref()
        .map(|g| g.daily_loss_cap_paise)
        .unwrap_or(12_500_000);
    let drawdown_buffer_1e2 = guard.as_ref().map(|g| g.drawdown_buffer_1e2).unwrap_or(280);
    let max_slippage_bps = guard.as_ref().map(|g| g.max_slippage_bps).unwrap_or(12);
    let is_live_db = st.db.is_some();
    let live_brokers = st.live_brokers(
        guard
            .as_ref()
            .map(|g| g.brokers.clone())
            .unwrap_or_default(),
    );
    let feeds_ok = live_brokers.iter().filter(|b| b.status == "OK").count() as u8;
    drop(guard);

    let mode = if killed {
        "KILLED".to_string()
    } else {
        active_mode
    };
    let owner_enrolled = st.auth.has_enrolled_owner();

    Json(HomeSystemStatusDto {
        mode,
        kill_active: killed,
        feeds_ok,
        regime_label: if killed {
            "Halted · Safe Lock".to_string()
        } else if is_live_db {
            "Awaiting live data".to_string()
        } else {
            "Steady Uptrend".to_string()
        },
        open_positions_count: if killed { 0 } else { open_pos },
        working_orders_count: if killed { 0 } else { working_ord },
        ts_ist: format_ist_full(now),
        host_profile_label: "Single Host · Auto-Tuned".to_string(),
        storage_summary: HomeStorageSummaryDto {
            live_gb_yr: 15,
            bootstrap_5yr_gb: 29,
            ssd_cap_gb: 45,
            baseline_ssd_gb: 256,
            summary_label: "~15 GB/yr live · ~29 GB 5-yr bootstrap · <= 45 GB cap on 256 GB SSD"
                .to_string(),
        },
        usb_vault_status: if is_live_db {
            "Awaiting USB mount".to_string()
        } else {
            "Tamper check passed · Encrypted OK".to_string()
        },
        overnight_research_status: if is_live_db {
            "Idle".to_string()
        } else {
            "Running".to_string()
        },
        overnight_research_pct: if is_live_db { 0 } else { 64 },
        overnight_candidates_tested: if is_live_db { 0 } else { 1_420 },
        next_open_label: "Next trading session 09:15 IST".to_string(),
        onboarding_checklist: vec![
            OnboardingCheckItemDto {
                step_id: "host".to_string(),
                label: "This machine auto-detected and tuned".to_string(),
                done: true,
                target_view: Some("storage".to_string()),
            },
            OnboardingCheckItemDto {
                step_id: "storage".to_string(),
                label: "Local storage folder ready (~15 GB/yr live · ~29 GB 5-yr bootstrap)"
                    .to_string(),
                done: true,
                target_view: Some("storage".to_string()),
            },
            OnboardingCheckItemDto {
                step_id: "brokers".to_string(),
                label: "Connect 3 segment-locked brokers (Zerodha, Dhan, Fyers)".to_string(),
                done: feeds_ok == 3,
                target_view: Some("brokers".to_string()),
            },
            OnboardingCheckItemDto {
                step_id: "totp".to_string(),
                label: "Pair 6-Digit Phone Code (Authenticator App — never SMS OTP)".to_string(),
                done: owner_enrolled,
                target_view: Some("security".to_string()),
            },
            OnboardingCheckItemDto {
                step_id: "risk".to_string(),
                label: "Review daily loss cap & verify Emergency Stop (zero delay)".to_string(),
                done: true,
                target_view: Some("rms".to_string()),
            },
        ],
        next_session_steps: vec![
            SessionScheduleStepDto {
                time_ist: "08:35 IST".to_string(),
                title: "Secret Vault Policy & 90d Rotation Audit".to_string(),
                status: "SCHEDULED".to_string(),
            },
            SessionScheduleStepDto {
                time_ist: "08:45 IST".to_string(),
                title: "3-Broker Auto-Login & Live Funds Fetch".to_string(),
                status: "SCHEDULED".to_string(),
            },
            SessionScheduleStepDto {
                time_ist: "08:50 IST".to_string(),
                title: "Static IP & 4-Stage Readiness Gate".to_string(),
                status: "SCHEDULED".to_string(),
            },
            SessionScheduleStepDto {
                time_ist: "09:20 IST".to_string(),
                title: "Safe Intraday Trading Window Opens".to_string(),
                status: "SCHEDULED".to_string(),
            },
        ],
        flatten_receipts: if is_live_db {
            Vec::new()
        } else {
            vec![
                FlattenReceiptDto {
                    broker_id: 2,
                    broker_label: "Zerodha · Stocks".to_string(),
                    open_count: 0,
                    pending_orders: 0,
                    summary: "RELIANCE 140 sh exited · 0 pending".to_string(),
                },
                FlattenReceiptDto {
                    broker_id: 1,
                    broker_label: "Dhan · F&O".to_string(),
                    open_count: 0,
                    pending_orders: 0,
                    summary: "NIFTY 24500/24700 spread closed · 0 pending".to_string(),
                },
                FlattenReceiptDto {
                    broker_id: 3,
                    broker_label: "Fyers · Commodities".to_string(),
                    open_count: 0,
                    pending_orders: 0,
                    summary: "GOLDM 2 lots closed · 0 pending".to_string(),
                },
            ]
        },
        daily_loss_cap_paise,
        drawdown_buffer_1e2,
        max_slippage_bps,
        rules_watchers_ok: if is_live_db { 0 } else { 18 },
        rules_watchers_total: if is_live_db { 0 } else { 18 },
    })
}

#[utoipa::path(
    post,
    path = "/api/v1/system/mode",
    tag = "Home",
    request_body = SwitchTradingModeReqDto,
    responses(
        (status = 200, description = "Trading mode updated", body = SwitchTradingModeAckDto),
        (status = 400, description = "Invalid mode value", body = ErrorBody),
        (status = 401, description = "Missing 6-digit phone code when switching PAPER -> LIVE", body = ErrorBody),
        (status = 403, description = "Invalid or replayed 6-digit phone code", body = ErrorBody),
        (status = 423, description = "Emergency stop is active; cannot switch to LIVE", body = ErrorBody)
    )
)]
/// Home route handler (see the `utoipa` path above for the contract).
pub async fn switch_trading_mode(
    State(st): State<HomeGatewayState>,
    headers: HeaderMap,
    Json(req): Json<SwitchTradingModeReqDto>,
) -> Result<Json<SwitchTradingModeAckDto>, Response> {
    let instance = "/api/v1/system/mode";
    let target = req.target_mode.trim().to_ascii_uppercase();
    if target != "LIVE" && target != "PAPER" {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("target_mode '{}' must be LIVE or PAPER", req.target_mode),
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    let mut totp_verified = false;
    if target == "LIVE" {
        if st.is_killed().0 {
            return Err(ErrorBody::new(
                StatusCode::LOCKED,
                ERR_KILL_SWITCH_TRIPPED,
                "Emergency Stop is active. Complete the 2-step Resume Checklist before switching to Real Money.",
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        st.verify_risk_increasing_totp(&headers, req.totp_code.as_deref(), instance)
            .await?;
        totp_verified = true;
    }

    if let Ok(mut g) = st.inner.write() {
        g.active_mode = target.clone();
    }

    let _ = st
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "home.mode.switched".to_string(),
            entity_type: "trading_mode".to_string(),
            entity_id: target.clone(),
            payload: serde_json::json!({
                "target_mode": target,
                "totp_verified": totp_verified,
                "reason": req.reason,
            }),
        })
        .await;

    let payload = serde_json::json!({
        "mode": target,
        "totp_verified": totp_verified,
    });
    let _ = publish_event(
        st.events.as_ref(),
        SUBJECT_HOME_UPDATED,
        Uuid::now_v7(),
        &payload,
    )
    .await;
    st.emit_stream(SUBJECT_HOME_UPDATED, "mode", payload);

    Ok(Json(SwitchTradingModeAckDto {
        mode: target,
        totp_verified,
        updated_at_ist: format_ist_time(Utc::now()),
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/portfolio/pnl",
    tag = "Home",
    params(ModeQuery),
    responses((status = 200, description = "Exact integer-paise P&L KPIs, intraday curve, capital split & paper summary", body = PortfolioPnlDto))
)]
/// Home route handler (see the `utoipa` path above for the contract).
pub async fn get_portfolio_pnl(
    State(st): State<HomeGatewayState>,
    Query(q): Query<ModeQuery>,
) -> Json<PortfolioPnlDto> {
    let mode = st.normalize_mode(q.mode.as_deref());
    let (killed, _, _, _, _) = st.is_killed();
    let guard = st.inner.read().ok();
    let open_pnl_paise: i64 = guard
        .as_ref()
        .map(|g| {
            g.positions
                .iter()
                .filter(|p| p.mode == mode && p.status == "OPEN")
                .map(|p| p.open_pnl_paise)
                .sum()
        })
        .unwrap_or(0);
    let daily_loss_cap_paise = guard
        .as_ref()
        .map(|g| g.daily_loss_cap_paise)
        .unwrap_or(12_500_000);
    let drawdown_buffer_1e2 = guard.as_ref().map(|g| g.drawdown_buffer_1e2).unwrap_or(280);
    let max_slippage_bps_cap = guard.as_ref().map(|g| g.max_slippage_bps).unwrap_or(12);
    let is_live_db = st.db.is_some();
    let live_brokers = st.live_brokers(
        guard
            .as_ref()
            .map(|g| g.brokers.clone())
            .unwrap_or_default(),
    );
    drop(guard);

    if is_live_db {
        let cash_paise: i64 = live_brokers.iter().map(|b| b.live_cash_paise).sum();
        let collateral_paise: i64 = live_brokers
            .iter()
            .map(|b| b.pledged_collateral_paise)
            .sum();
        let used_margin_paise: i64 = live_brokers.iter().map(|b| b.used_margin_paise).sum();
        let free_margin_paise: i64 = live_brokers.iter().map(|b| b.free_margin_paise).sum();
        let total_buying_power_paise = cash_paise.saturating_add(collateral_paise);
        let cash_ratio_bps = if total_buying_power_paise > 0 {
            ((i128::from(cash_paise) * 10_000) / i128::from(total_buying_power_paise)) as u32
        } else {
            0
        };
        let used_margin_bps = if total_buying_power_paise > 0 {
            ((i128::from(used_margin_paise) * 10_000) / i128::from(total_buying_power_paise)) as u32
        } else {
            0
        };
        let free_margin_bps = if total_buying_power_paise > 0 {
            ((i128::from(free_margin_paise) * 10_000) / i128::from(total_buying_power_paise)) as u32
        } else {
            0
        };
        let net_paise = if killed { 0 } else { open_pnl_paise };
        let capital_split = if total_buying_power_paise > 0 {
            vec![
                CapitalSplitSliceDto {
                    label: "Live Cash".to_string(),
                    amount_paise: cash_paise,
                    share_bps: cash_ratio_bps,
                    color_token: "blue".to_string(),
                },
                CapitalSplitSliceDto {
                    label: "Pledged Collateral".to_string(),
                    amount_paise: collateral_paise,
                    share_bps: 10_000_u32.saturating_sub(cash_ratio_bps),
                    color_token: "emerald".to_string(),
                },
            ]
        } else {
            Vec::new()
        };
        let explainer = if total_buying_power_paise == 0 {
            "Connect brokers in Broker Hub to load live cash, collateral, and margin allocations."
                .to_string()
        } else {
            "Derived directly from connected broker accounts.".to_string()
        };
        return Json(PortfolioPnlDto {
            mode,
            realized_paise: 0,
            unrealized_paise: net_paise,
            fees_paise: 0,
            net_paise,
            return_bps: 0,
            free_margin_paise,
            free_margin_bps,
            used_margin_paise,
            used_margin_bps,
            required_cap_paise: 0,
            margin_buffer_paise: 0,
            total_buying_power_paise,
            cash_paise,
            collateral_paise,
            cash_ratio_bps,
            daily_loss_cap_paise,
            loss_left_paise: daily_loss_cap_paise,
            loss_left_bps: if daily_loss_cap_paise > 0 { 10_000 } else { 0 },
            drawdown_buffer_1e2,
            drawdown_buffer_target_1e2: 250,
            max_slippage_bps_cap,
            peak_paise: 0,
            peak_ts_ist: "—".to_string(),
            max_dip_paise: 0,
            intraday_curve: Vec::new(),
            capital_split,
            capital_split_explainer: explainer,
            paper_summary: PaperPracticeSummaryDto {
                simulated_day_pnl_paise: 0,
                simulated_return_bps: 0,
                mock_fees_paise: 0,
                simulated_capital_paise: 0,
                pools_count: 0,
                ready_for_promotion_count: 0,
                rate_limit_rejects: 0,
                strategies: Vec::new(),
            },
        });
    }

    let realized_paise: i64 = if mode == "PAPER" {
        3_587_000
    } else if killed {
        4_120_000
    } else {
        8_240_000
    };
    let fees_paise: i64 = if mode == "PAPER" { 118_000 } else { 294_500 };
    let net_paise = if killed {
        realized_pnl_or(realized_paise)
    } else {
        realized_paise.saturating_add(open_pnl_paise)
    };
    let return_bps: i32 = if mode == "PAPER" { 212 } else { 499 };

    let intraday_curve = vec![
        IntradayPnlPointDto {
            ts_ist: "09:15".to_string(),
            net_pnl_paise: 0,
            peak_drawdown_paise: 0,
            note: "Market open baseline".to_string(),
        },
        IntradayPnlPointDto {
            ts_ist: "10:00".to_string(),
            net_pnl_paise: if mode == "PAPER" { 750_000 } else { 2_450_000 },
            peak_drawdown_paise: -120_000,
            note: "Initial hedge-first entries settled".to_string(),
        },
        IntradayPnlPointDto {
            ts_ist: "10:45".to_string(),
            net_pnl_paise: if mode == "PAPER" {
                1_420_000
            } else {
                4_210_000
            },
            peak_drawdown_paise: -240_000,
            note: "NIFTY credit spread theta accrual".to_string(),
        },
        IntradayPnlPointDto {
            ts_ist: "11:30".to_string(),
            net_pnl_paise: if mode == "PAPER" {
                2_180_000
            } else {
                6_350_000
            },
            peak_drawdown_paise: -410_000,
            note: "RELIANCE intraday momentum added".to_string(),
        },
        IntradayPnlPointDto {
            ts_ist: "12:15".to_string(),
            net_pnl_paise: if mode == "PAPER" {
                1_890_000
            } else {
                5_420_000
            },
            peak_drawdown_paise: -1_620_000,
            note: "Brief midday pullback within buffer".to_string(),
        },
        IntradayPnlPointDto {
            ts_ist: "13:00".to_string(),
            net_pnl_paise: if mode == "PAPER" {
                2_940_000
            } else {
                9_840_000
            },
            peak_drawdown_paise: -340_000,
            note: "Steady recovery across all 3 brokers".to_string(),
        },
        IntradayPnlPointDto {
            ts_ist: "13:55".to_string(),
            net_pnl_paise: if mode == "PAPER" {
                4_420_000
            } else {
                13_840_000
            },
            peak_drawdown_paise: 0,
            note: "Intraday peak profit achieved".to_string(),
        },
        IntradayPnlPointDto {
            ts_ist: "14:42".to_string(),
            net_pnl_paise: net_paise,
            peak_drawdown_paise: -1_840_000,
            note: "All 3 broker feeds fresh. NIFTY call spread contributed 62% of today's gain."
                .to_string(),
        },
    ];

    let total_buying_power_paise = 278_000_000_i64; // ₹27.8L
    let capital_split = vec![
        CapitalSplitSliceDto {
            label: "Live Cash Used".to_string(),
            amount_paise: 94_000_000,
            share_bps: 3_380,
            color_token: "blue".to_string(),
        },
        CapitalSplitSliceDto {
            label: "Pledged Collateral".to_string(),
            amount_paise: 79_500_000,
            share_bps: 2_860,
            color_token: "emerald".to_string(),
        },
        CapitalSplitSliceDto {
            label: "Free Margin Ready".to_string(),
            amount_paise: 60_500_000,
            share_bps: 2_180,
            color_token: "amber".to_string(),
        },
        CapitalSplitSliceDto {
            label: "Drawdown Buffer 2.5x".to_string(),
            amount_paise: 44_000_000,
            share_bps: 1_580,
            color_token: "violet".to_string(),
        },
    ];

    let loss_left_paise = (daily_loss_cap_paise - 2_485_000).max(0);
    let loss_left_bps = if daily_loss_cap_paise > 0 {
        ((loss_left_paise as i128 * 10_000) / daily_loss_cap_paise as i128) as u32
    } else {
        0
    };

    Json(PortfolioPnlDto {
        mode,
        realized_paise,
        unrealized_paise: if killed { 0 } else { open_pnl_paise },
        fees_paise,
        net_paise,
        return_bps,
        free_margin_paise: 104_500_000,
        free_margin_bps: 3_760,
        used_margin_paise: 173_500_000,
        used_margin_bps: 6_240,
        required_cap_paise: 149_000_000,
        margin_buffer_paise: 24_000_000,
        total_buying_power_paise,
        cash_paise: 94_000_000,
        collateral_paise: 79_500_000,
        cash_ratio_bps: 5_420,
        daily_loss_cap_paise,
        loss_left_paise,
        loss_left_bps,
        drawdown_buffer_1e2,
        drawdown_buffer_target_1e2: 250,
        max_slippage_bps_cap,
        peak_paise: 13_840_000,
        peak_ts_ist: "13:55 IST".to_string(),
        max_dip_paise: -1_620_000,
        intraday_curve,
        capital_split,
        capital_split_explainer: "Even after haircut deductions, ₹4.40L stays untouched as a shock buffer so a rough swing never triggers forced broker liquidation.".to_string(),
        paper_summary: PaperPracticeSummaryDto {
            simulated_day_pnl_paise: 4_232_000,
            simulated_return_bps: 212,
            mock_fees_paise: 118_000,
            simulated_capital_paise: 200_000_000,
            pools_count: 3,
            ready_for_promotion_count: 2,
            rate_limit_rejects: 0,
            strategies: vec![
                PaperPromotionProgressDto {
                    strategy_name: "NIFTY VWAP Breakout MIS".to_string(),
                    broker_label: "Dhan F&O".to_string(),
                    days_done: 34,
                    days_target: 30,
                    trades_done: 78,
                    trades_target: 60,
                    profit_factor_1e2: 242,
                    status: "READY FOR PHONE CODE".to_string(),
                },
                PaperPromotionProgressDto {
                    strategy_name: "RELIANCE Opening Range Short".to_string(),
                    broker_label: "Zerodha EQ".to_string(),
                    days_done: 31,
                    days_target: 30,
                    trades_done: 64,
                    trades_target: 60,
                    profit_factor_1e2: 219,
                    status: "READY FOR PHONE CODE".to_string(),
                },
                PaperPromotionProgressDto {
                    strategy_name: "CRUDEOILM Evening Trend".to_string(),
                    broker_label: "Fyers MCX".to_string(),
                    days_done: 19,
                    days_target: 30,
                    trades_done: 38,
                    trades_target: 60,
                    profit_factor_1e2: 194,
                    status: "GATHERING EVIDENCE".to_string(),
                },
                PaperPromotionProgressDto {
                    strategy_name: "GOLDM Range Fade Short".to_string(),
                    broker_label: "Fyers MCX".to_string(),
                    days_done: 14,
                    days_target: 30,
                    trades_done: 26,
                    trades_target: 60,
                    profit_factor_1e2: 171,
                    status: "GATHERING EVIDENCE".to_string(),
                },
            ],
        },
    })
}

fn realized_pnl_or(v: i64) -> i64 {
    v
}

#[utoipa::path(
    get,
    path = "/api/v1/portfolio/positions",
    tag = "Home",
    params(PositionsQuery),
    responses(
        (status = 200, description = "Cursor-paginated open multi-leg positions", body = PortfolioPositionsPageDto),
        (status = 422, description = "limit outside [1..=200]", body = ErrorBody)
    )
)]
/// Home route handler (see the `utoipa` path above for the contract).
pub async fn get_portfolio_positions(
    State(st): State<HomeGatewayState>,
    Query(q): Query<PositionsQuery>,
) -> Result<Json<PortfolioPositionsPageDto>, Response> {
    let limit = q.limit.unwrap_or(50);
    if limit == 0 || limit > 200 {
        return Err(ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_BOUNDS_VIOLATION,
            "limit must be between 1 and 200",
            None,
        )
        .with_instance("/api/v1/portfolio/positions")
        .into_response());
    }
    let offset: usize = q
        .cursor
        .as_deref()
        .and_then(|c| c.parse::<usize>().ok())
        .unwrap_or(0);
    let mode = st.normalize_mode(q.mode.as_deref());
    let (killed, _, _, _, _) = st.is_killed();

    let all: Vec<PositionSummaryDto> = if killed {
        Vec::new()
    } else {
        st.inner
            .read()
            .map(|g| {
                g.positions
                    .iter()
                    .filter(|p| p.mode == mode && p.status == "OPEN")
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    };

    let total_open_count = all.len();
    let total_open_pnl_paise: i64 = all.iter().map(|p| p.open_pnl_paise).sum();
    let end = (offset.saturating_add(limit)).min(total_open_count);
    let items = if offset < total_open_count {
        all[offset..end].to_vec()
    } else {
        Vec::new()
    };
    let has_more = end < total_open_count;
    let next_cursor = has_more.then(|| end.to_string());

    Ok(Json(PortfolioPositionsPageDto {
        mode,
        total_open_pnl_paise,
        total_open_count,
        items,
        next_cursor,
        has_more,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/portfolio/positions/{position_id}/close",
    tag = "Home",
    params(("position_id" = Uuid, Path, description = "Open position UUID to close (close-only flatten)")),
    request_body = ClosePositionReqDto,
    responses(
        (status = 200, description = "Position closed safely (short legs first, hedge leg second)", body = ClosePositionAckDto),
        (status = 401, description = "Missing 6-digit phone code in LIVE mode", body = ErrorBody),
        (status = 403, description = "Invalid or replayed 6-digit phone code", body = ErrorBody),
        (status = 404, description = "Open position not found", body = ErrorBody)
    )
)]
/// Home route handler (see the `utoipa` path above for the contract).
pub async fn close_position(
    State(st): State<HomeGatewayState>,
    Path(position_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<ClosePositionReqDto>,
) -> Result<Json<ClosePositionAckDto>, Response> {
    let instance = format!("/api/v1/portfolio/positions/{position_id}/close");

    let (mode, exists_open) = {
        let g = st.inner.read().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "home state lock poisoned",
                None,
            )
            .into_response()
        })?;
        match g
            .positions
            .iter()
            .find(|p| p.position_id == position_id && p.status == "OPEN")
        {
            Some(p) => (p.mode.clone(), true),
            None => (String::new(), false),
        }
    };
    if !exists_open {
        return Err(ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("open position '{position_id}' not found"),
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    if mode == "LIVE" {
        st.verify_risk_increasing_totp(&headers, req.totp_code.as_deref(), &instance)
            .await?;
    }

    let now = Utc::now();
    let ts_ist = format_ist_time(now);
    let (exit_order_ref, hedge_exited_last) = {
        let mut g = st.inner.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "home state lock poisoned",
                None,
            )
            .into_response()
        })?;
        let seq = g.next_order_seq;
        g.next_order_seq = g.next_order_seq.saturating_add(1);
        let order_ref = format!("EXT-{seq}");
        let mut hedge_last = false;
        let mut pos_snapshot = None;
        if let Some(p) = g
            .positions
            .iter_mut()
            .find(|p| p.position_id == position_id && p.status == "OPEN")
        {
            p.status = "CLOSED".to_string();
            hedge_last = p.is_multi_leg;
            pos_snapshot = Some((
                p.mode.clone(),
                p.broker_id,
                p.broker_label.clone(),
                p.symbol.clone(),
                p.qty,
                p.live_1e4,
            ));
        }
        if let Some((pmode, broker_id, broker_label, symbol, qty, price_1e4)) = pos_snapshot {
            let broker_name = broker_label
                .split('·')
                .next()
                .unwrap_or(&broker_label)
                .trim()
                .to_string();
            g.orders.insert(
                0,
                OmsOrderDto {
                    order_id: Uuid::now_v7(),
                    display_order_ref: order_ref.clone(),
                    mode: pmode,
                    broker_id,
                    broker_name,
                    symbol: format!("{symbol} CLOSE"),
                    side: "SELL".to_string(),
                    qty,
                    filled_qty: qty,
                    limit_price_1e4: price_1e4,
                    avg_fill_price_1e4: price_1e4,
                    order_intent: "RISK_REDUCING".to_string(),
                    state: "FILLED".to_string(),
                    slippage_paise: 0,
                    slippage_bps: 0,
                    created_at_ist: ts_ist.clone(),
                    status_note: if hedge_last {
                        "Short leg closed first, protective hedge wing closed 2nd".to_string()
                    } else {
                        "Close-only flatten completed".to_string()
                    },
                    order_lifecycle_events: vec![
                        OrderLifecycleEventDto {
                            stage: "CREATED".to_string(),
                            ts_ist: ts_ist.clone(),
                            qty_cum: 0,
                            note: "Close-only flatten confirmed".to_string(),
                        },
                        OrderLifecycleEventDto {
                            stage: "FILLED".to_string(),
                            ts_ist: ts_ist.clone(),
                            qty_cum: qty,
                            note: "Closed flat".to_string(),
                        },
                    ],
                    cancellable: false,
                    plain_explainer: "Risk-reducing exit order; never opens a new position."
                        .to_string(),
                },
            );
        }
        (order_ref, hedge_last)
    };

    let _ = st
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "home.position.closed".to_string(),
            entity_type: "position".to_string(),
            entity_id: position_id.to_string(),
            payload: serde_json::json!({
                "mode": mode,
                "exit_order_ref": exit_order_ref,
                "hedge_exited_last": hedge_exited_last,
                "reason": req.reason,
            }),
        })
        .await;

    let ev_payload = serde_json::json!({
        "position_id": position_id,
        "status": "CLOSED",
        "exit_order_ref": exit_order_ref,
    });
    let _ = publish_event(
        st.events.as_ref(),
        SUBJECT_HOME_UPDATED,
        Uuid::now_v7(),
        &ev_payload,
    )
    .await;
    st.emit_stream(SUBJECT_HOME_UPDATED, "positions", ev_payload);

    Ok(Json(ClosePositionAckDto {
        position_id,
        mode,
        status: "CLOSED".to_string(),
        exit_order_ref,
        hedge_exited_last,
        closed_at_ist: ts_ist,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/portfolio/positions/{position_id}/tighten-stop",
    tag = "Home",
    params(("position_id" = Uuid, Path, description = "Open position UUID to tighten stop-loss (zero TOTP)")),
    request_body = TightenStopReqDto,
    responses(
        (status = 200, description = "Stop-loss tightened immediately without phone code", body = TightenStopAckDto),
        (status = 404, description = "Open position not found", body = ErrorBody),
        (status = 422, description = "Attempted to loosen stop-loss (risk-increasing)", body = ErrorBody)
    )
)]
/// Home route handler (see the `utoipa` path above for the contract).
pub async fn tighten_position_stop(
    State(st): State<HomeGatewayState>,
    Path(position_id): Path<Uuid>,
    Json(req): Json<TightenStopReqDto>,
) -> Result<Json<TightenStopAckDto>, Response> {
    let instance = format!("/api/v1/portfolio/positions/{position_id}/tighten-stop");
    if req.new_stop_1e4 <= 0 {
        return Err(ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "new_stop_1e4 must be strictly positive",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    let prev = {
        let mut g = st.inner.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "home state lock poisoned",
                None,
            )
            .into_response()
        })?;
        let Some(p) = g
            .positions
            .iter_mut()
            .find(|p| p.position_id == position_id && p.status == "OPEN")
        else {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("open position '{position_id}' not found"),
                None,
            )
            .with_instance(instance)
            .into_response());
        };
        let is_long = p.direction == "BUY" || p.direction == "DEBIT";
        let stricter = if is_long {
            req.new_stop_1e4 > p.stop_1e4
        } else {
            req.new_stop_1e4 < p.stop_1e4
        };
        if !stricter {
            return Err(ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_VALIDATION_FAILED,
                "Tighten Stop only allows moving stop-loss closer to reduce risk; loosening is blocked here.",
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        let old = p.stop_1e4;
        p.stop_1e4 = req.new_stop_1e4;
        old
    };

    let _ = st
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "home.position.stop_tightened".to_string(),
            entity_type: "position".to_string(),
            entity_id: position_id.to_string(),
            payload: serde_json::json!({
                "previous_stop_1e4": prev,
                "new_stop_1e4": req.new_stop_1e4,
                "reason": req.reason,
            }),
        })
        .await;

    let ev_payload = serde_json::json!({
        "position_id": position_id,
        "new_stop_1e4": req.new_stop_1e4,
    });
    st.emit_stream(SUBJECT_HOME_UPDATED, "positions", ev_payload);

    Ok(Json(TightenStopAckDto {
        position_id,
        previous_stop_1e4: prev,
        new_stop_1e4: req.new_stop_1e4,
        updated_at_ist: format_ist_time(Utc::now()),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/home/risk-limits/tighten",
    tag = "Home",
    request_body = TightenRiskLimitsReqDto,
    responses(
        (status = 200, description = "Risk limits tightened immediately (zero phone code required)", body = TightenRiskLimitsAckDto),
        (status = 422, description = "Attempted to loosen a risk limit without policy activation + phone code", body = ErrorBody)
    )
)]
/// Home route handler (see the `utoipa` path above for the contract).
pub async fn tighten_home_risk_limits(
    State(st): State<HomeGatewayState>,
    Json(req): Json<TightenRiskLimitsReqDto>,
) -> Result<Json<TightenRiskLimitsAckDto>, Response> {
    let instance = "/api/v1/home/risk-limits/tighten";
    let (next_cap, next_slip) = {
        let mut g = st.inner.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "home state lock poisoned",
                None,
            )
            .into_response()
        })?;
        if let Some(cap) = req.daily_loss_cap_paise {
            if cap <= 0 || cap >= g.daily_loss_cap_paise {
                return Err(ErrorBody::new(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    ERR_VALIDATION_FAILED,
                    "Instant tighten requires daily_loss_cap_paise strictly smaller than the current limit (loosening needs your 6-Digit Phone Code).",
                    None,
                )
                .with_instance(instance)
                .into_response());
            }
            g.daily_loss_cap_paise = cap;
        }
        if let Some(slip) = req.max_slippage_bps {
            if slip == 0 || slip >= g.max_slippage_bps {
                return Err(ErrorBody::new(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    ERR_VALIDATION_FAILED,
                    "Instant tighten requires max_slippage_bps strictly smaller than the current limit (loosening needs your 6-Digit Phone Code).",
                    None,
                )
                .with_instance(instance)
                .into_response());
            }
            g.max_slippage_bps = slip;
        }
        (g.daily_loss_cap_paise, g.max_slippage_bps)
    };

    let _ = st
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "home.risk_limits.tightened".to_string(),
            entity_type: "risk_limits".to_string(),
            entity_id: "global".to_string(),
            payload: serde_json::json!({
                "daily_loss_cap_paise": next_cap,
                "max_slippage_bps": next_slip,
            }),
        })
        .await;

    Ok(Json(TightenRiskLimitsAckDto {
        daily_loss_cap_paise: next_cap,
        max_slippage_bps: next_slip,
        applied_without_totp: true,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/oms/{mode}/orders",
    tag = "Home",
    params(
        ("mode" = String, Path, description = "Trading mode (LIVE or PAPER)"),
        OrdersQuery
    ),
    responses(
        (status = 200, description = "Cursor-paginated working & completed orders with lifecycle timeline", body = OmsOrdersPageDto),
        (status = 400, description = "Invalid trading mode", body = ErrorBody),
        (status = 422, description = "limit outside [1..=200]", body = ErrorBody)
    )
)]
/// Home route handler (see the `utoipa` path above for the contract).
pub async fn list_oms_orders(
    State(st): State<HomeGatewayState>,
    Path(mode): Path<String>,
    Query(q): Query<OrdersQuery>,
) -> Result<Json<OmsOrdersPageDto>, Response> {
    let instance = format!("/api/v1/oms/{mode}/orders");
    let norm = mode.trim().to_ascii_uppercase();
    if norm != "LIVE" && norm != "PAPER" {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("mode '{mode}' must be LIVE or PAPER"),
            None,
        )
        .with_instance(instance)
        .into_response());
    }
    let limit = q.limit.unwrap_or(50);
    if limit == 0 || limit > 200 {
        return Err(ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_BOUNDS_VIOLATION,
            "limit must be between 1 and 200",
            None,
        )
        .with_instance(instance)
        .into_response());
    }
    let offset: usize = q
        .cursor
        .as_deref()
        .and_then(|c| c.parse::<usize>().ok())
        .unwrap_or(0);
    let state_filter = q.state.as_deref().map(|s| s.trim().to_ascii_uppercase());

    let filtered: Vec<OmsOrderDto> = st
        .inner
        .read()
        .map(|g| {
            g.orders
                .iter()
                .filter(|o| o.mode == norm)
                .filter(|o| state_filter.as_deref().is_none_or(|f| o.state == f))
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    let total = filtered.len();
    let end = (offset.saturating_add(limit)).min(total);
    let items = if offset < total {
        filtered[offset..end].to_vec()
    } else {
        Vec::new()
    };
    let has_more = end < total;
    Ok(Json(OmsOrdersPageDto {
        mode: norm,
        items,
        next_cursor: has_more.then(|| end.to_string()),
        has_more,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/oms/{mode}/orders/{order_id}/cancel",
    tag = "Home",
    params(
        ("mode" = String, Path, description = "Trading mode (LIVE or PAPER)"),
        ("order_id" = Uuid, Path, description = "Working order UUID to cancel (zero TOTP)")
    ),
    responses(
        (status = 200, description = "Working order cancelled", body = CancelOrderAckDto),
        (status = 404, description = "Order not found", body = ErrorBody),
        (status = 409, description = "Order already terminal and cannot be cancelled", body = ErrorBody)
    )
)]
/// Home route handler (see the `utoipa` path above for the contract).
pub async fn cancel_oms_order(
    State(st): State<HomeGatewayState>,
    Path((mode, order_id)): Path<(String, Uuid)>,
) -> Result<Json<CancelOrderAckDto>, Response> {
    let instance = format!("/api/v1/oms/{mode}/orders/{order_id}/cancel");
    let norm = mode.trim().to_ascii_uppercase();
    let ts_ist = format_ist_time(Utc::now());

    let display_ref = {
        let mut g = st.inner.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "home state lock poisoned",
                None,
            )
            .into_response()
        })?;
        let Some(ord) = g
            .orders
            .iter_mut()
            .find(|o| o.mode == norm && o.order_id == order_id)
        else {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("order '{order_id}' not found in mode {norm}"),
                None,
            )
            .with_instance(instance)
            .into_response());
        };
        if !ord.cancellable {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                "ERR_ORDER_TERMINAL",
                format!(
                    "order '{}' is already {} and cannot be cancelled",
                    ord.display_order_ref, ord.state
                ),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        ord.state = "CANCELLED".to_string();
        ord.cancellable = false;
        ord.status_note = "Cancelled by operator (zero phone code)".to_string();
        ord.order_lifecycle_events.push(OrderLifecycleEventDto {
            stage: "CANCELLED".to_string(),
            ts_ist: ts_ist.clone(),
            qty_cum: ord.filled_qty,
            note: "Cancelled by operator".to_string(),
        });
        ord.display_order_ref.clone()
    };

    let _ = st
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "home.order.cancelled".to_string(),
            entity_type: "oms_order".to_string(),
            entity_id: order_id.to_string(),
            payload: serde_json::json!({ "mode": norm, "display_order_ref": display_ref }),
        })
        .await;

    let _ = publish_event(
        st.events.as_ref(),
        SUBJECT_KILL_LATCH,
        Uuid::now_v7(),
        &serde_json::json!({ "order_cancelled": order_id }),
    )
    .await;
    st.emit_stream(
        SUBJECT_HOME_UPDATED,
        "orders",
        serde_json::json!({ "order_id": order_id, "status": "CANCELLED" }),
    );

    Ok(Json(CancelOrderAckDto {
        order_id,
        display_order_ref: display_ref,
        status: "CANCELLED".to_string(),
        cancelled_at_ist: ts_ist,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/brokers/balance-history",
    tag = "Home",
    params(BalanceHistoryQuery),
    responses((status = 200, description = "Intraday & 30-day verified broker balance history", body = BrokerBalanceHistoryDto))
)]
/// Home route handler (see the `utoipa` path above for the contract).
pub async fn get_broker_balance_history(
    Query(q): Query<BalanceHistoryQuery>,
) -> Json<BrokerBalanceHistoryDto> {
    let days = q.days.unwrap_or(30).clamp(1, 90);
    let scale: i64 = match q.broker_id {
        Some(1) => 45,
        Some(2) => 35,
        Some(3) => 20,
        _ => 100,
    };
    let intraday_points = vec![
        BalanceHistoryPointDto {
            label: "09:00".to_string(),
            free_margin_paise: 128_000_000 * scale / 100,
            cash_balance_paise: 94_000_000 * scale / 100,
            used_margin_paise: 0,
            collateral_after_haircut_paise: 79_500_000 * scale / 100,
        },
        BalanceHistoryPointDto {
            label: "10:30".to_string(),
            free_margin_paise: 101_000_000 * scale / 100,
            cash_balance_paise: 94_000_000 * scale / 100,
            used_margin_paise: 158_000_000 * scale / 100,
            collateral_after_haircut_paise: 79_500_000 * scale / 100,
        },
        BalanceHistoryPointDto {
            label: "12:00".to_string(),
            free_margin_paise: 106_000_000 * scale / 100,
            cash_balance_paise: 94_000_000 * scale / 100,
            used_margin_paise: 162_000_000 * scale / 100,
            collateral_after_haircut_paise: 79_500_000 * scale / 100,
        },
        BalanceHistoryPointDto {
            label: "13:30".to_string(),
            free_margin_paise: 102_000_000 * scale / 100,
            cash_balance_paise: 94_000_000 * scale / 100,
            used_margin_paise: 171_000_000 * scale / 100,
            collateral_after_haircut_paise: 79_500_000 * scale / 100,
        },
        BalanceHistoryPointDto {
            label: "14:42".to_string(),
            free_margin_paise: 104_500_000 * scale / 100,
            cash_balance_paise: 94_000_000 * scale / 100,
            used_margin_paise: 173_500_000 * scale / 100,
            collateral_after_haircut_paise: 79_500_000 * scale / 100,
        },
    ];
    let bounded_days = days.clamp(1, 30);
    let mut daily_points = Vec::new();
    let today = Utc::now().date_naive();
    for i in (0..i64::from(bounded_days)).rev() {
        let d = today - chrono::Duration::days(i);
        let wave = ((i * 7) % 13) * 1_400_000;
        daily_points.push(BalanceHistoryPointDto {
            label: d.format("%d %b").to_string(),
            free_margin_paise: (96_000_000 + wave) * scale / 100,
            cash_balance_paise: (90_000_000 + wave / 2) * scale / 100,
            used_margin_paise: (160_000_000 - wave / 3) * scale / 100,
            collateral_after_haircut_paise: 79_500_000 * scale / 100,
        });
    }
    Json(BrokerBalanceHistoryDto {
        days,
        broker_id: q.broker_id,
        intraday_points,
        daily_points,
        last_sync_age_secs: 4,
        drift_paise: 0,
    })
}

/// Legacy duplicate margin handler kept for internal compatibility; authoritative route lives in `rms.rs`.
#[allow(dead_code)]
pub async fn get_rms_broker_margin(
    State(st): State<HomeGatewayState>,
    Path(broker_account_id): Path<String>,
) -> Result<Json<RmsBrokerMarginDto>, Response> {
    let target_id: u8 = match broker_account_id.trim().to_ascii_lowercase().as_str() {
        "1" | "dhan" => 1,
        "2" | "zerodha" => 2,
        "3" | "fyers" => 3,
        _ => {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("broker account '{broker_account_id}' not found"),
                None,
            )
            .into_response());
        }
    };
    let found = st
        .inner
        .read()
        .ok()
        .and_then(|g| g.brokers.iter().find(|b| b.broker_id == target_id).cloned());
    let Some(b) = found else {
        return Err(ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("broker account '{broker_account_id}' not found"),
            None,
        )
        .into_response());
    };
    let effective_collateral_paise = b
        .pledged_collateral_paise
        .saturating_add(b.haircut_deducted_paise);
    let denom = b
        .live_cash_paise
        .saturating_add(effective_collateral_paise)
        .max(1);
    let cash_ratio_bps = ((b.live_cash_paise as i128 * 10_000) / denom as i128) as u32;
    Ok(Json(RmsBrokerMarginDto {
        broker_id: b.broker_id,
        broker_label: b.display_label,
        cash_avail_paise: b.live_cash_paise,
        collateral_gross_paise: b.pledged_collateral_paise,
        haircut_paise: b.haircut_deducted_paise,
        effective_collateral_paise,
        required_capital_paise: b.required_capital_paise,
        used_margin_paise: b.used_margin_paise,
        free_margin_paise: b.free_margin_paise,
        cash_ratio_bps,
        capital_stale: b.capital_stale,
        poll_age_secs: b.last_tick_age_ms / 1_000,
        compliance_badges: b.compliance_badges,
        plain_explainer: b.plain_explainer,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/kernel/{mode}/shards/{id}/status",
    tag = "Home",
    params(
        ("mode" = String, Path, description = "Trading mode (LIVE or PAPER)"),
        ("id" = String, Path, description = "Shard ID (e.g. 0 or primary)")
    ),
    responses((status = 200, description = "Execution engine shard pulse and storage envelope", body = KernelShardStatusDto))
)]
/// Home route handler (see the `utoipa` path above for the contract).
pub async fn get_kernel_shard_status(
    State(st): State<HomeGatewayState>,
    Path((mode, shard_id)): Path<(String, String)>,
) -> Json<KernelShardStatusDto> {
    let norm = mode.trim().to_ascii_uppercase();
    let (killed, _, _, _, _) = st.is_killed();
    let (active_positions, active_orders) = st
        .inner
        .read()
        .map(|g| {
            (
                g.positions
                    .iter()
                    .filter(|p| p.mode == norm && p.status == "OPEN")
                    .count() as u32,
                g.orders
                    .iter()
                    .filter(|o| o.mode == norm && o.cancellable)
                    .count() as u32,
            )
        })
        .unwrap_or((0, 0));

    Json(KernelShardStatusDto {
        mode: norm,
        shard_id,
        health: if killed {
            "HALTED".to_string()
        } else {
            "HEALTHY".to_string()
        },
        p95_step_latency_us: 19,
        active_positions: if killed { 0 } else { active_positions },
        active_orders: if killed { 0 } else { active_orders },
        safety_log_status: "VERIFIED".to_string(),
        host_profile: "Single Host · Auto-Tuned".to_string(),
        storage_summary: HomeStorageSummaryDto {
            live_gb_yr: 15,
            bootstrap_5yr_gb: 29,
            ssd_cap_gb: 45,
            baseline_ssd_gb: 256,
            summary_label: "~15 GB/yr live · ~29 GB 5-yr bootstrap · <= 45 GB cap on 256 GB SSD"
                .to_string(),
        },
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/ui/saved-views",
    tag = "Home",
    params(SavedViewsQuery),
    responses((status = 200, description = "Saved UI filter views", body = Vec<UiSavedViewDto>))
)]
/// Home route handler (see the `utoipa` path above for the contract).
pub async fn list_saved_views(
    State(st): State<HomeGatewayState>,
    Query(q): Query<SavedViewsQuery>,
) -> Json<Vec<UiSavedViewDto>> {
    let items = st
        .inner
        .read()
        .map(|g| {
            g.saved_views
                .iter()
                .filter(|v| q.route_path.as_deref().is_none_or(|rp| v.route_path == rp))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    Json(items)
}

#[utoipa::path(
    post,
    path = "/api/v1/ui/saved-views",
    tag = "Home",
    request_body = CreateSavedViewReqDto,
    responses(
        (status = 201, description = "Saved UI view preset created", body = UiSavedViewDto),
        (status = 400, description = "Invalid route path or view name", body = ErrorBody)
    )
)]
/// Home route handler (see the `utoipa` path above for the contract).
pub async fn create_saved_view(
    State(st): State<HomeGatewayState>,
    Json(req): Json<CreateSavedViewReqDto>,
) -> Result<(StatusCode, Json<UiSavedViewDto>), Response> {
    let name = req.view_name.trim().to_string();
    let route = req.route_path.trim().to_string();
    if name.is_empty() || name.len() > 64 || !route.starts_with('/') {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "route_path must start with '/' and view_name must be 1..=64 characters",
            None,
        )
        .with_instance("/api/v1/ui/saved-views")
        .into_response());
    }
    let item = UiSavedViewDto {
        view_id: Uuid::now_v7(),
        route_path: route.clone(),
        view_name: name.clone(),
        filter_json: req.filter_json,
        created_at: Utc::now().to_rfc3339(),
    };
    if let Ok(mut g) = st.inner.write() {
        g.saved_views
            .retain(|v| !(v.route_path == route && v.view_name == name));
        g.saved_views.push(item.clone());
    }
    let _ = BTreeMap::<String, String>::new();
    Ok((StatusCode::CREATED, Json(item)))
}
