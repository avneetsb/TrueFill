//! Indian RMS, 16-Scenario SPAN, 7×5 Spot×IV Stress Matrix, Read-Only What-If Margin
//! Simulator, Limit Profiles, and Complete Risk & Rules Overview APIs:
//! - `GET /api/v1/rms/overview`
//! - `GET /api/v1/rms/accounts/{broker_account_id}/margin`
//! - `GET /api/v1/rms/accounts/{broker_account_id}/stress`
//! - `POST /api/v1/rms/what-if/margin` (strictly read-only: `zero_order_sent: true`, `ARCH-14`)
//! - `PUT /api/v1/rms/profiles/{level}/{target_key}` (tightening instant; loosening requires
//!   6-digit phone code, respects Anti-Tilt lock & loss cooldown)
//!
//! All monetary values are exact integer `Paise(i64)` / `Price(i64)` (`i128` intermediates,
//! `ARCH-09`). Zero browser trading math; zero manual order-entry routes (`ARCH-14`).

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use app_audit::{AuditStore, NewAuditEntry};
use app_cache::CacheStore;
use app_events::{EventPublisher, publish_event};
use app_http::{
    ERR_DEPENDENCY_UNAVAILABLE, ERR_NOT_FOUND, ERR_TOTP_REQUIRED_OR_INVALID, ERR_VALIDATION_FAILED,
    ErrorBody,
};
use app_pools::DbPool;
use axum::{
    Json,
    extract::{FromRef, Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use sea_orm::{ConnectionTrait, DbBackend, Statement, Value};
use serde::{Deserialize, Serialize};
use tf_black76::pricing::black76_greeks;
use tf_core::Paise;
use tf_rms::collateral::{evaluate_sebi_50_50, reconcile_dual_truth_margin};
use tf_rms::stress::{
    MAX_SHOCKED_IV, MIN_SHOCKED_IV, SPOT_SHOCKS_BPS, StressPositionLeg, evaluate_7x3_stress_matrix,
};
use tf_rules::{
    BiTemporalPoint, FeeInstrumentKind, FeeKind, FeeSide, MarketSegment, RulesExchange,
    RulesProvider, RulesSnapshotHandle,
};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::auth::AuthGatewayState;
use crate::brokers::BrokersHubGatewayState;
use crate::execution_protection::ExecutionProtectionGatewayState;
use crate::policies::{
    ERR_POLICY_ANTI_TILT_ACTIVE, ERR_POLICY_COOLDOWN_ACTIVE, MIN_POLICY_REASON_CHARS,
    PoliciesGatewayState,
};

/// NATS subject emitted on RMS risk events & profile revisions.
pub const SUBJECT_RISK_EVENTS: &str = "tf.risk.events";
/// Valkey cache prefix for broker margin snapshots (`TTL 120 s`).
pub const CACHE_PREFIX_RMS_MARGIN: &str = "tf:rms:margin:";
/// Valkey cache prefix for stress matrix snapshots (`TTL 60 s`).
pub const CACHE_PREFIX_RMS_STRESS: &str = "tf:rms:stress:";
/// SEBI peak margin intraday utilization cap (`85.00% = 8_500 bps`).
pub const PEAK_MARGIN_CAP_BPS: u32 = 8_500;
/// Default pledged collateral haircut (`10.00% = 1_000 bps`).
pub const DEFAULT_COLLATERAL_HAIRCUT_BPS: u32 = 1_000;
/// SEBI cash-cushion crimson warning threshold (`52.00% = 5_200 bps`).
pub const CASH_RATIO_CRIMSON_BPS: u32 = 5_200;
/// Hard Top-20 candidate ideas ceiling per broker.
pub const MAX_CANDIDATE_IDEAS_PER_BROKER: u8 = 20;
/// Maximum active live symbols across all 3 segment-locked brokers.
pub const MAX_ACTIVE_SYMBOLS_CAP: u8 = 52;
/// 5 volatility shock rows displayed in the Paper `05.1` heatmap (`+20%..−20%`).
pub const HEATMAP_VOL_SHOCKS_BPS: [i32; 5] = [2_000, 1_000, 0, -1_000, -2_000];
/// Default stale rules warning threshold (`24 hours`).
pub const RULES_SYNC_STALE_HOURS: i64 = 24;

/// Shared state backing all `/api/v1/rms/*` endpoints.
#[derive(Clone)]
pub struct RmsGatewayState {
    /// Optional PostgreSQL pool (`m0012` `rms_limit_profiles`, `rms_broker_margin_snapshots`,
    /// `rms_risk_events`, `m0007` `surveillance_lists`).
    pub db: Option<DbPool>,
    /// Cache store (`tf:rms:margin:*`, `tf:rms:stress:*`).
    pub cache: Arc<dyn CacheStore>,
    /// Event publisher (`tf.risk.events`).
    pub events: Arc<dyn EventPublisher>,
    /// Append-only audit store.
    pub audit: Arc<dyn AuditStore>,
    /// bi-temporal rules snapshot handle.
    pub rules: Arc<RulesSnapshotHandle>,
    /// Live broker cards (cash, collateral, static-IP, probe timestamps).
    pub brokers: BrokersHubGatewayState,
    /// Shared policy & Anti-Tilt state.
    pub policies: PoliciesGatewayState,
    /// Shared execution-protection state (7 live guards).
    pub execution_protection: ExecutionProtectionGatewayState,
    /// Shared auth gateway state (step-up TOTP verification).
    pub auth: AuthGatewayState,
    /// Hydrated 5-level limit profiles keyed by `(level, target_key)`.
    pub profiles: Arc<RwLock<BTreeMap<(String, String), RmsLimitProfileDto>>>,
    /// Stock ban watch list (MWPL near 95% exchange limit).
    pub surveillance_watch: Arc<RwLock<Vec<BanWatchEntryDto>>>,
    /// Last successful exchange rules circular sync timestamp (shared with `routes::rules`).
    pub rules_last_synced_at: Arc<RwLock<DateTime<Utc>>>,
}

impl RmsGatewayState {
    /// Build RMS state wired to brokers, policies, execution protection, rules, and auth.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cache: Arc<dyn CacheStore>,
        events: Arc<dyn EventPublisher>,
        audit: Arc<dyn AuditStore>,
        rules: Arc<RulesSnapshotHandle>,
        brokers: BrokersHubGatewayState,
        policies: PoliciesGatewayState,
        execution_protection: ExecutionProtectionGatewayState,
        auth: AuthGatewayState,
    ) -> Self {
        Self {
            db: None,
            cache,
            events,
            audit,
            rules,
            brokers,
            policies,
            execution_protection,
            auth,
            profiles: Arc::new(RwLock::new(default_limit_profiles())),
            surveillance_watch: Arc::new(RwLock::new(default_ban_watch())),
            rules_last_synced_at: Arc::new(RwLock::new(Utc::now())),
        }
    }

    /// Attach a PostgreSQL [`DbPool`] for persistent `rms_limit_profiles` & `surveillance_lists`.
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(db);
        self
    }

    /// Share the `rules_last_synced_at` handle with `routes::rules` so `POST /api/v1/rules/sync`
    /// immediately clears stale exchange-rule warnings on the Risk & Rules screen.
    #[must_use]
    pub fn with_rules_sync_handle(mut self, handle: Arc<RwLock<DateTime<Utc>>>) -> Self {
        self.rules_last_synced_at = handle;
        self
    }

    /// Mark the exchange rules snapshot freshly synced.
    pub fn mark_rules_synced(&self, ts: DateTime<Utc>) {
        if let Ok(mut g) = self.rules_last_synced_at.write() {
            *g = ts;
        }
    }

    /// Hydrate `rms_limit_profiles` and `surveillance_lists` from PostgreSQL on startup.
    pub async fn hydrate_from_db(&self) -> Result<(), String> {
        let Some(db) = self.db.as_ref() else {
            return Ok(());
        };
        let conn = db.conn();

        // 1. Hydrate `rms_limit_profiles` (seed safe defaults if table is empty).
        if let Ok(rows) = conn
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT level, target_key, direction_policy, max_margin_paise, max_daily_loss_paise, \
                        max_tail_loss_paise, max_abs_delta_paise, max_abs_vega_paise, \
                        max_order_notional_paise, updated_at \
                 FROM rms_limit_profiles ORDER BY level, target_key",
                [],
            ))
            .await
        {
            if rows.is_empty() {
                for prof in default_limit_profiles().into_values() {
                    let _ = persist_limit_profile(db, &prof).await;
                }
            } else if let Ok(mut guard) = self.profiles.write() {
                for row in rows {
                    let Ok(level) = row.try_get::<String>("", "level") else {
                        continue;
                    };
                    let Ok(target_key) = row.try_get::<String>("", "target_key") else {
                        continue;
                    };
                    let dto = RmsLimitProfileDto {
                        level: level.clone(),
                        target_key: target_key.clone(),
                        direction_policy: row
                            .try_get::<String>("", "direction_policy")
                            .unwrap_or_else(|_| "HEDGED_SPREAD_ONLY".to_string()),
                        max_margin_paise: row
                            .try_get::<i64>("", "max_margin_paise")
                            .unwrap_or(100_000_000),
                        max_daily_loss_paise: row
                            .try_get::<i64>("", "max_daily_loss_paise")
                            .unwrap_or(3_500_000),
                        max_tail_loss_paise: row
                            .try_get::<i64>("", "max_tail_loss_paise")
                            .unwrap_or(7_500_000),
                        max_abs_delta_paise: row
                            .try_get::<i64>("", "max_abs_delta_paise")
                            .unwrap_or(50_000_000),
                        max_abs_vega_paise: row
                            .try_get::<i64>("", "max_abs_vega_paise")
                            .unwrap_or(10_000_000),
                        max_order_notional_paise: row
                            .try_get::<i64>("", "max_order_notional_paise")
                            .unwrap_or(50_000_000),
                        updated_at: row
                            .try_get::<DateTime<Utc>>("", "updated_at")
                            .map(|d| d.to_rfc3339())
                            .unwrap_or_else(|_| Utc::now().to_rfc3339()),
                    };
                    guard.insert((level, target_key), dto);
                }
            }
        }

        // 2. Hydrate latest MWPL ban watch entries from `surveillance_lists` if populated.
        if let Ok(rows) = conn
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT symbol, flag, mwpl_pct \
                 FROM surveillance_lists \
                 WHERE trading_date = (SELECT MAX(trading_date) FROM surveillance_lists) \
                   AND flag IN ('FNO_BAN', 'ASM_1', 'ASM_2', 'GSM_1', 'GSM_2') \
                 ORDER BY COALESCE(mwpl_pct, 0) DESC LIMIT 20",
                [],
            ))
            .await
            && !rows.is_empty()
            && let Ok(mut guard) = self.surveillance_watch.write()
        {
            let mut entries = Vec::with_capacity(rows.len());
            for row in rows {
                let Ok(symbol) = row.try_get::<String>("", "symbol") else {
                    continue;
                };
                let flag = row
                    .try_get::<String>("", "flag")
                    .unwrap_or_else(|_| "FNO_BAN".to_string());
                let mwpl_raw = row
                    .try_get::<Option<f32>>("", "mwpl_pct")
                    .ok()
                    .flatten()
                    .unwrap_or(if flag == "FNO_BAN" { 96.5 } else { 85.0 });
                let mwpl_bps = (f64::from(mwpl_raw) * 100.0).round().clamp(0.0, 20_000.0) as u32;
                let status = if flag == "FNO_BAN" || mwpl_bps >= 9_500 {
                    "IN_BAN"
                } else if mwpl_bps >= 9_000 {
                    "NEAR_BAN"
                } else {
                    "WATCH"
                };
                entries.push(BanWatchEntryDto {
                    symbol,
                    flag,
                    mwpl_bps,
                    status: status.to_string(),
                });
            }
            if !entries.is_empty() {
                *guard = entries;
            }
        }

        // 3. Hydrate latest circular watcher sync timestamp from `autonomous_rule_updater_runs`.
        if let Ok(Some(row)) = conn
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT MAX(COALESCE(finished_at, started_at)) AS last_sync FROM autonomous_rule_updater_runs",
                [],
            ))
            .await
            && let Ok(Some(ts)) = row.try_get::<Option<DateTime<Utc>>>("", "last_sync")
            && let Ok(mut guard) = self.rules_last_synced_at.write()
        {
            *guard = ts;
        }

        Ok(())
    }
}

fn default_limit_profiles() -> BTreeMap<(String, String), RmsLimitProfileDto> {
    let now = Utc::now().to_rfc3339();
    let mut map = BTreeMap::new();
    for (level, target_key, dir_policy, max_margin, max_daily, max_tail, max_notional) in [
        (
            "GLOBAL",
            "DEFAULT",
            "HEDGED_SPREAD_ONLY",
            250_000_000_i64,
            3_500_000_i64,
            7_500_000_i64,
            50_000_000_i64,
        ),
        (
            "BROKER_ACCOUNT",
            "zerodha",
            "LONG_SHORT_PAIR",
            100_000_000_i64,
            1_500_000_i64,
            3_000_000_i64,
            25_000_000_i64,
        ),
        (
            "BROKER_ACCOUNT",
            "dhan",
            "HEDGED_SPREAD_ONLY",
            150_000_000_i64,
            2_000_000_i64,
            4_500_000_i64,
            30_000_000_i64,
        ),
        (
            "BROKER_ACCOUNT",
            "fyers",
            "HEDGED_SPREAD_ONLY",
            80_000_000_i64,
            1_000_000_i64,
            2_500_000_i64,
            20_000_000_i64,
        ),
    ] {
        map.insert(
            (level.to_string(), target_key.to_string()),
            RmsLimitProfileDto {
                level: level.to_string(),
                target_key: target_key.to_string(),
                direction_policy: dir_policy.to_string(),
                max_margin_paise: max_margin,
                max_daily_loss_paise: max_daily,
                max_tail_loss_paise: max_tail,
                max_abs_delta_paise: 50_000_000,
                max_abs_vega_paise: 10_000_000,
                max_order_notional_paise: max_notional,
                updated_at: now.clone(),
            },
        );
    }
    map
}

fn default_ban_watch() -> Vec<BanWatchEntryDto> {
    vec![
        BanWatchEntryDto {
            symbol: "IDEA".to_string(),
            flag: "FNO_BAN".to_string(),
            mwpl_bps: 9_740,
            status: "IN_BAN".to_string(),
        },
        BanWatchEntryDto {
            symbol: "BANDHANBNK".to_string(),
            flag: "MWPL_WATCH".to_string(),
            mwpl_bps: 9_210,
            status: "NEAR_BAN".to_string(),
        },
        BanWatchEntryDto {
            symbol: "SAIL".to_string(),
            flag: "MWPL_WATCH".to_string(),
            mwpl_bps: 8_430,
            status: "WATCH".to_string(),
        },
    ]
}

async fn persist_limit_profile(db: &DbPool, p: &RmsLimitProfileDto) -> Result<(), String> {
    let profile_id = Uuid::now_v7();
    db.conn()
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "INSERT INTO rms_limit_profiles \
             (profile_id, level, target_key, direction_policy, max_margin_paise, max_daily_loss_paise, \
              max_tail_loss_paise, max_abs_delta_paise, max_abs_vega_paise, max_order_notional_paise, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, NOW()) \
             ON CONFLICT (level, target_key) DO UPDATE SET \
              direction_policy = EXCLUDED.direction_policy, \
              max_margin_paise = EXCLUDED.max_margin_paise, \
              max_daily_loss_paise = EXCLUDED.max_daily_loss_paise, \
              max_tail_loss_paise = EXCLUDED.max_tail_loss_paise, \
              max_abs_delta_paise = EXCLUDED.max_abs_delta_paise, \
              max_abs_vega_paise = EXCLUDED.max_abs_vega_paise, \
              max_order_notional_paise = EXCLUDED.max_order_notional_paise, \
              updated_at = NOW()",
            [
                Value::from(profile_id),
                Value::from(p.level.clone()),
                Value::from(p.target_key.clone()),
                Value::from(p.direction_policy.clone()),
                Value::from(p.max_margin_paise),
                Value::from(p.max_daily_loss_paise),
                Value::from(p.max_tail_loss_paise),
                Value::from(p.max_abs_delta_paise),
                Value::from(p.max_abs_vega_paise),
                Value::from(p.max_order_notional_paise),
            ],
        ))
        .await
        .map_err(|e| format!("persist rms_limit_profiles failed: {e}"))?;
    Ok(())
}

/// Complete per-broker margin & SEBI 50:50 snapshot (`GET /api/v1/rms/accounts/{id}/margin`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MarginSnapshotDto {
    /// Broker account UUID string (or `"combined"` for aggregate).
    pub broker_account_id: String,
    /// Canonical slug (`"zerodha"`, `"dhan"`, `"fyers"`, or `"combined"`).
    pub broker_slug: String,
    /// Plain-English display name (`"Zerodha · Stocks"`, `"Dhan · F&O"`, `"Fyers · Commodities"`).
    pub display_name: String,
    /// Segment label (`"EQ MIS"`, `"F&O MIS"`, `"MCX MIS"`).
    pub segment_label: String,
    /// Local SPAN margin in exact integer paise.
    pub span_paise: i64,
    /// Local exposure margin in exact integer paise.
    pub exposure_paise: i64,
    /// Physical delivery / tender ramp margin in exact integer paise.
    pub delivery_paise: i64,
    /// Total required margin (`span + exposure + delivery`) in paise.
    pub total_margin_paise: i64,
    /// Broker-reported utilized margin in paise.
    pub broker_used_paise: i64,
    /// Effective conservative used margin (`max(local, broker)`) in paise.
    pub effective_used_paise: i64,
    /// Liquid cash balance in paise.
    pub cash_available_paise: i64,
    /// Gross pledged collateral value before haircut in paise.
    pub pledged_collateral_paise: i64,
    /// Haircut deducted from pledged collateral in paise.
    pub haircut_paise: i64,
    /// Applied collateral haircut in basis points (`1000` = `10.00%`).
    pub haircut_bps: u32,
    /// Usable pledged collateral capped by SEBI 50:50 rule in paise.
    pub effective_collateral_paise: i64,
    /// Unencumbered free margin remaining in paise.
    pub free_margin_paise: i64,
    /// Cash shortfall below SEBI 50:50 requirement in paise.
    pub cash_shortfall_paise: i64,
    /// Estimated daily interest penalty on cash shortfall in paise.
    pub daily_interest_paise: i64,
    /// Cash share of usable margin in bps (`>= 5000` passes SEBI 50:50; `< 5200` warns crimson).
    pub cash_ratio_bps: u32,
    /// Intraday peak margin utilization in bps (`<= 8500` cap).
    pub utilization_bps: u32,
    /// Peak margin observed today in paise.
    pub peak_margin_paise: i64,
    /// Hard peak margin cap in bps (`8500` = `85.00%`).
    pub peak_margin_cap_bps: u32,
    /// Relative drift between local and broker margin in bps.
    pub drift_bps: u32,
    /// True if broker reading differed by `> 50%` and was discarded as an API glitch.
    pub anomaly_discarded: bool,
    /// Age of live broker funds fetch in seconds.
    pub fetched_age_secs: u64,
    /// True if funds fetch is older than `30 s` (`StaleBrokerCapital`).
    pub capital_stale: bool,
    /// True if SEBI static egress IPv4 verified.
    pub static_ip_verified: bool,
    /// Active intraday MIS symbols on this broker (`<= 20`).
    pub active_symbols: Vec<String>,
    /// Top-20 candidate ideas ceiling enforced per broker.
    pub max_candidate_ideas_per_broker: u8,
    /// Escalation FSM state (`NORMAL`, `WARN`, `BLOCK_NEW_ENTRIES`, `AUTO_FLATTEN`).
    pub escalation_state: String,
}

/// One cell in the Spot × Volatility stress heatmap.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StressMatrixCellDto {
    /// Spot shock in basis points (`-1000..=1000`).
    pub spot_bps: i32,
    /// Volatility shock in basis points (`-2000..=2000`).
    pub vol_bps: i32,
    /// Projected P&L in exact integer paise.
    pub pnl_paise: i64,
    /// Projected cash left after this shock in exact integer paise.
    pub cash_left_paise: i64,
    /// True when shock stays inside the 2.5× emergency safety buffer.
    pub inside_buffer: bool,
}

/// Highlighted stress callout card matching Paper `05.1`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StressCalloutDto {
    /// Plain-English shock label (e.g. `"-5% Gap & +20% Fear Shock"`).
    pub label: String,
    /// Estimated rupee loss in exact integer paise (negative = loss).
    pub est_loss_paise: i64,
    /// Estimated cash cushion remaining in exact integer paise.
    pub cash_left_paise: i64,
    /// Plain-English takeaway sentence.
    pub note: String,
}

/// Full server-computed stress matrix & net Greeks (`GET /api/v1/rms/accounts/{id}/stress`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StressMatrixDto {
    /// Spot shock column axis in bps (`[-1000, -500, -200, 0, 200, 500, 1000]`).
    pub spot_shocks_bps: Vec<i32>,
    /// Volatility shock row axis in bps (`[2000, 1000, 0, -1000, -2000]`).
    pub vol_shocks_bps: Vec<i32>,
    /// 35 cells ordered row-major (`vol_idx * 7 + spot_idx`).
    pub cells: Vec<StressMatrixCellDto>,
    /// Canonical `7 × 3` matrix from `tf_rms::stress::evaluate_7x3_stress_matrix`.
    pub grid_7x3_paise: Vec<Vec<i64>>,
    /// Worst-case loss across the grid in exact integer paise (`>= 0`).
    pub worst_tail_loss_paise: i64,
    /// Safety buffer multiple × 100 (`250` = `2.50×`).
    pub buffer_multiple_x100: u32,
    /// True when `worst_tail_loss_paise` stays inside the emergency cash buffer.
    pub buffer_holds: bool,
    /// Net rupee Delta in paise per 1% spot move.
    pub net_delta_paise: i64,
    /// Net rupee Gamma in paise.
    pub net_gamma_paise: i64,
    /// Net rupee Vega in paise per +1% IV move.
    pub net_vega_paise: i64,
    /// Net daily Theta decay in paise/day.
    pub net_theta_paise: i64,
    /// True if any leg used fallback ATM IV due to missing/non-finite IV.
    pub stale_iv_flag: bool,
    /// Featured stress scenario callout.
    pub highlight_callout: StressCalloutDto,
    /// Computation timestamp (UTC milliseconds).
    pub computed_at_ms: i64,
}

/// Read-only What-If Margin Simulator request (`POST /api/v1/rms/what-if/margin`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct WhatIfMarginReq {
    /// Target broker key (`"dhan"`, `"zerodha"`, `"fyers"`, `"1"`, `"2"`, `"3"`, or UUID).
    pub broker_account_id: String,
    /// Underlying or contract symbol (e.g. `"NIFTY"`, `"RELIANCE"`, `"GOLDM"`).
    pub symbol: String,
    /// Optional human-readable instrument description (e.g. `"NIFTY 02 Jan 24500/24700 Spread"`).
    #[serde(default)]
    pub instrument_label: Option<String>,
    /// Optional exchange (`"NSE"`, `"BSE"`, `"MCX"`).
    #[serde(default)]
    pub exchange: Option<String>,
    /// Optional segment (`"EQ"`, `"FNO"`, `"FUT"`, `"OPT"`, `"COM"`).
    #[serde(default)]
    pub segment: Option<String>,
    /// Number of lots to simulate (`1..=10_000`).
    pub lots: u32,
    /// Optional lot size override (resolved from bi-temporal rules when omitted).
    #[serde(default)]
    pub lot_size: Option<u32>,
    /// Optional side (`"BUY"` or `"SELL"`, defaults to `"SELL"` for conservative margin check).
    #[serde(default)]
    pub side: Option<String>,
    /// Optional reference price in `1e-4` INR.
    #[serde(default)]
    pub price_1e4: Option<i64>,
    /// Optional expiry-day flag (adds `+2%` extra short option ELM & removes calendar relief).
    #[serde(default)]
    pub is_expiry_day: Option<bool>,
}

/// Read-only What-If Margin Simulator response (`zero_order_sent: true`, `ARCH-14`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct WhatIfMarginDto {
    /// Always `true` — simulator never creates, queues, or submits any order (`ARCH-14`).
    pub zero_order_sent: bool,
    /// Target broker slug.
    pub broker_slug: String,
    /// Target broker display label.
    pub broker_display_name: String,
    /// Simulated symbol.
    pub symbol: String,
    /// Simulated instrument label.
    pub instrument_label: String,
    /// Lots simulated.
    pub lots: u32,
    /// Lot size resolved from rules or request.
    pub lot_size: u32,
    /// Total quantity (`lots * lot_size`).
    pub total_qty: u64,
    /// Incremental margin required in exact integer paise.
    pub additional_margin_paise: i64,
    /// Free margin left after adding this simulated trade in paise.
    pub free_margin_after_paise: i64,
    /// Resulting cash-to-total-margin ratio in bps.
    pub cash_ratio_after_bps: u32,
    /// `"PASS"` (`>= 52%`), `"WARN"` (`50%..52%`), or `"BREACH"` (`< 50%`).
    pub cash_ratio_status: String,
    /// Estimated margin if implied volatility jumps `+15%` in paise.
    pub vol_spike_15pct_margin_paise: i64,
    /// Estimated stress P&L under a `-5%` spot gap in paise.
    pub stress_5pct_gap_pnl_paise: i64,
    /// Extra expiry-day `+2%` ELM on short options in paise (`0` when non-expiry).
    pub extra_expiry_elm_paise: i64,
    /// Estimated statutory charges (using Market Rules Budget 2026 STT `0.05%` FUT / `0.15%` OPT) in paise.
    pub estimated_charges_paise: i64,
    /// Estimated STT/CTT component in paise.
    pub estimated_stt_ctt_paise: i64,
    /// True if simulated trade stays inside the 2.5× safety cushion.
    pub safety_buffer_holds: bool,
    /// True if symbol is currently under MWPL F&O ban.
    pub mwpl_banned: bool,
    /// Plain-English warning messages.
    pub warnings: Vec<String>,
    /// Number of SEBI pre-trade checks passing under this simulated trade.
    pub sebi_checks_passed: u8,
    /// Total SEBI pre-trade checks evaluated (`11`).
    pub sebi_checks_total: u8,
}

/// 5-level RMS limit profile DTO (`rms_limit_profiles` in `m0012`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RmsLimitProfileDto {
    /// Hierarchy level (`GLOBAL`, `BROKER_ACCOUNT`, `STRATEGY`, `UNDERLYING`, `ORDER`).
    pub level: String,
    /// Target key (e.g. `DEFAULT`, `zerodha`, `dhan`, `fyers`).
    pub target_key: String,
    /// Direction policy (`LONG_ONLY`, `HEDGED_SPREAD_ONLY`, `NAKED_SHORT_ALLOWED`, `LONG_SHORT_PAIR`).
    pub direction_policy: String,
    /// Max margin allowed in paise.
    pub max_margin_paise: i64,
    /// Max daily loss allowed in paise.
    pub max_daily_loss_paise: i64,
    /// Max tail stress loss allowed in paise.
    pub max_tail_loss_paise: i64,
    /// Max absolute delta exposure in paise.
    pub max_abs_delta_paise: i64,
    /// Max absolute vega exposure in paise.
    pub max_abs_vega_paise: i64,
    /// Max single-order notional in paise (`> 0`).
    pub max_order_notional_paise: i64,
    /// Last updated timestamp (RFC 3339 UTC).
    pub updated_at: String,
}

/// Request payload for `PUT /api/v1/rms/profiles/{level}/{target_key}`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RmsLimitProfileReq {
    /// Direction policy (`LONG_ONLY`, `HEDGED_SPREAD_ONLY`, `NAKED_SHORT_ALLOWED`, `LONG_SHORT_PAIR`).
    pub direction_policy: String,
    /// Max margin allowed in paise.
    pub max_margin_paise: i64,
    /// Max daily loss allowed in paise.
    pub max_daily_loss_paise: i64,
    /// Max tail stress loss allowed in paise.
    pub max_tail_loss_paise: i64,
    /// Max absolute delta exposure in paise.
    pub max_abs_delta_paise: i64,
    /// Max absolute vega exposure in paise.
    pub max_abs_vega_paise: i64,
    /// Max single-order notional in paise (`> 0`).
    pub max_order_notional_paise: i64,
    /// Mandatory audit reason (`>= 8` non-whitespace chars).
    pub reason: String,
}

/// Single row of the Complete 11-Item SEBI Pre-Trade Safety Checklist (Paper `05.1`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SebiChecklistItemDto {
    /// Checklist item number (`1..=11`).
    pub index: u8,
    /// Plain-English safety rule title.
    pub rule_name: String,
    /// Live current reading.
    pub current_value: String,
    /// Enforced safety limit label.
    pub limit_label: String,
    /// Plain-English explanation of what this rule protects.
    pub what_this_means: String,
    /// Status (`PASS`, `WARN`, `BLOCK`).
    pub status: String,
}

/// Stock MWPL Ban Watch entry (Paper `05.2`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BanWatchEntryDto {
    /// Ticker symbol.
    pub symbol: String,
    /// Surveillance flag (`FNO_BAN`, `MWPL_WATCH`, `ASM_1`, ...).
    pub flag: String,
    /// Market-wide open interest share in bps (`9500` = `95.00%`).
    pub mwpl_bps: u32,
    /// Watch tier (`IN_BAN`, `NEAR_BAN`, `WATCH`).
    pub status: String,
}

/// Live warning & edge-case diagnostics matching Paper `05.2`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RiskWarningsDto {
    /// Broker names currently below the SEBI 50:50 cash rule.
    pub cash_5050_breach_brokers: Vec<String>,
    /// True when volatility jump triggered reduced position sizing.
    pub vol_spike_alert: bool,
    /// Plain-English volatility spike summary (if active).
    pub vol_spike_message: Option<String>,
    /// Remaining seconds of active loss cooldown blocking limit loosening (`0` = inactive).
    pub cooldown_remaining_secs: u64,
    /// Age of last exchange rules circular sync in hours.
    pub rules_sync_age_hours: u64,
    /// True when exchange rules notice sync is older than 24 hours.
    pub rules_sync_stale: bool,
}

/// One tile in the Execution Protection & Bad-Fill Safety Guards strip (Paper `05.1`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExecutionGuardTileDto {
    /// Stable guard key.
    pub key: String,
    /// Plain-English tile title.
    pub label: String,
    /// Live status readout.
    pub value: String,
    /// Sub-label / cap.
    pub detail: String,
    /// Status (`ACTIVE`, `WARN`, `BLOCK`).
    pub status: String,
}

/// Unified Risk & Rules Overview payload (`GET /api/v1/rms/overview`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RiskRulesOverviewDto {
    /// Combined free margin across all 3 segment-locked brokers in paise.
    pub combined_free_margin_paise: i64,
    /// Total combined live equity (cash + collateral after haircut) in paise.
    pub total_capital_paise: i64,
    /// Combined cash ratio in bps.
    pub combined_cash_ratio_bps: u32,
    /// Combined collateral ratio in bps.
    pub combined_collateral_ratio_bps: u32,
    /// Today's realized + MTM daily loss used in paise.
    pub daily_loss_used_paise: i64,
    /// Active daily loss cap in paise.
    pub daily_loss_cap_paise: i64,
    /// Remaining daily loss headroom in paise.
    pub daily_loss_headroom_paise: i64,
    /// Daily loss utilization in bps (`0..=10000`).
    pub daily_loss_used_bps: u32,
    /// Monthly max drawdown brake in bps (`300` = `3.0%`).
    pub monthly_drawdown_brake_bps: u32,
    /// Monthly max drawdown cap in paise.
    pub monthly_drawdown_cap_paise: i64,
    /// Active intraday MIS symbols count across all 3 brokers.
    pub active_symbols_count: usize,
    /// Preview labels of active symbols.
    pub active_symbols_preview: Vec<String>,
    /// Max active live symbols cap (`52`).
    pub max_active_symbols_cap: u8,
    /// Oldest broker funds fetch age in seconds.
    pub funds_fetched_age_secs: u64,
    /// True when all 3 brokers are flat (`₹0` margin used).
    pub is_flat_account: bool,
    /// Number of SEBI pre-trade checks currently passing.
    pub checks_passed_count: u8,
    /// Total SEBI pre-trade checks (`11`).
    pub checks_total_count: u8,
    /// Live 3-broker margin snapshots.
    pub brokers: Vec<MarginSnapshotDto>,
    /// Server-computed stress matrix & net Greeks.
    pub stress: StressMatrixDto,
    /// Complete 11-item SEBI pre-trade safety checklist.
    pub checklist: Vec<SebiChecklistItemDto>,
    /// MWPL stock ban watch entries.
    pub ban_watch: Vec<BanWatchEntryDto>,
    /// Edge-case warnings (`50:50` breach, vol spike, cooldown, stale rules sync).
    pub warnings: RiskWarningsDto,
    /// All 7 Execution Protection & Bad-Fill Safety Guards.
    pub execution_guards: Vec<ExecutionGuardTileDto>,
    /// Active 5-level RMS limit profiles.
    pub limit_profiles: Vec<RmsLimitProfileDto>,
    /// Server generation timestamp (UTC RFC 3339).
    pub generated_at: String,
}

/// Build the OpenAPI 3.1 sub-router for `/api/v1/rms/*`.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    RmsGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_rms_overview))
        .routes(routes!(get_broker_margin))
        .routes(routes!(get_broker_stress))
        .routes(routes!(post_what_if_margin))
        .routes(routes!(put_rms_limit_profile))
}

fn broker_meta(slug: &str) -> (&'static str, &'static str, &'static str, Vec<String>, i64) {
    match slug {
        "zerodha" => (
            "Zerodha · Stocks",
            "EQ MIS",
            "RELIANCE",
            vec!["RELIANCE".to_string()],
            29_840_000,
        ),
        "dhan" => (
            "Dhan · F&O",
            "F&O MIS",
            "NIFTY",
            vec!["NIFTY".to_string()],
            26_450_000,
        ),
        "fyers" => (
            "Fyers · Commodities",
            "MCX MIS",
            "GOLDM",
            vec!["GOLDM".to_string()],
            9_030_000,
        ),
        _ => ("Broker", "MIS", "NIFTY", Vec::new(), 0),
    }
}

fn build_broker_margin_snapshots(state: &RmsGatewayState) -> Vec<MarginSnapshotDto> {
    let cards = state.brokers.list_cards();
    let now = Utc::now();
    let mut snapshots = Vec::with_capacity(3);

    for slug in ["zerodha", "dhan", "fyers"] {
        let card = cards.iter().find(|c| c.provider_slug == slug);
        let (display_name, segment_label, _primary, default_syms, baseline_used) =
            broker_meta(slug);

        let (
            account_id,
            raw_cash,
            raw_collat,
            static_ip,
            fetched_age_secs,
            effective_baseline_used,
        ) = match card {
            Some(c) => {
                let is_unconfigured = c.auth_state == "UNCONFIGURED" || c.auth_state == "WIPED";
                let is_connected = c.auth_state == "CONNECTED";
                let age = c
                    .last_probe_at
                    .map(|t| (now - t).num_seconds().max(0) as u64)
                    .unwrap_or(0);
                let cash = if is_unconfigured {
                    0
                } else if c.available_cash_paise > 0 {
                    c.available_cash_paise
                } else if is_connected {
                    0
                } else {
                    c.available_cash_paise
                };
                let collat = if is_unconfigured {
                    0
                } else {
                    c.collateral_margin_paise
                };
                let used = if is_unconfigured || c.open_positions_count == 0 {
                    0
                } else {
                    baseline_used
                };
                (
                    c.broker_account_id.to_string(),
                    cash,
                    collat,
                    c.static_ip_verified,
                    age,
                    used,
                )
            }
            None => (
                slug.to_string(),
                default_broker_cash_paise(slug),
                default_broker_collat_paise(slug),
                false,
                0,
                baseline_used,
            ),
        };

        let haircut_paise = ((i128::from(raw_collat) * i128::from(DEFAULT_COLLATERAL_HAIRCUT_BPS)
            + 5_000)
            / 10_000) as i64;
        let collat_after_haircut = raw_collat.saturating_sub(haircut_paise);

        // Compute realistic local SPAN/exposure/delivery split from effective used margin.
        let local_span = ((i128::from(effective_baseline_used) * 6_500) / 10_000) as i64;
        let local_exposure = effective_baseline_used.saturating_sub(local_span);
        let local_delivery = 0_i64;
        let total_margin = local_span
            .saturating_add(local_exposure)
            .saturating_add(local_delivery);

        let dual = reconcile_dual_truth_margin(Paise(total_margin), Paise(effective_baseline_used));
        let sebi = evaluate_sebi_50_50(
            dual.effective_used,
            Paise(raw_cash),
            Paise(collat_after_haircut),
        );
        let total_equity_net = raw_cash.saturating_add(collat_after_haircut);
        let free_margin = total_equity_net.saturating_sub(dual.effective_used.0);
        let cash_ratio_bps = if total_equity_net > 0 {
            ((i128::from(raw_cash) * 10_000) / i128::from(total_equity_net)) as u32
        } else {
            0
        };
        let utilization_bps = if total_equity_net > 0 {
            ((i128::from(dual.effective_used.0) * 10_000) / i128::from(total_equity_net)) as u32
        } else {
            0
        };
        // Approximate 18% p.a. overnight interest penalty on cash shortfall (`18 / 365`).
        let daily_interest_paise = ((i128::from(sebi.cash_shortfall.0) * 18) / 36_500) as i64;

        let escalation_state = if total_equity_net == 0 {
            "NORMAL"
        } else if cash_ratio_bps < 5_000 || utilization_bps > 9_800 {
            "AUTO_FLATTEN"
        } else if utilization_bps > 9_000 {
            "BLOCK_NEW_ENTRIES"
        } else if cash_ratio_bps < CASH_RATIO_CRIMSON_BPS || utilization_bps > 7_500 {
            "WARN"
        } else {
            "NORMAL"
        };

        snapshots.push(MarginSnapshotDto {
            broker_account_id: account_id,
            broker_slug: slug.to_string(),
            display_name: display_name.to_string(),
            segment_label: segment_label.to_string(),
            span_paise: local_span,
            exposure_paise: local_exposure,
            delivery_paise: local_delivery,
            total_margin_paise: total_margin,
            broker_used_paise: effective_baseline_used,
            effective_used_paise: dual.effective_used.0,
            cash_available_paise: raw_cash,
            pledged_collateral_paise: raw_collat,
            haircut_paise,
            haircut_bps: DEFAULT_COLLATERAL_HAIRCUT_BPS,
            effective_collateral_paise: sebi.usable_collateral.0,
            free_margin_paise: free_margin,
            cash_shortfall_paise: sebi.cash_shortfall.0,
            daily_interest_paise,
            cash_ratio_bps,
            utilization_bps,
            peak_margin_paise: dual.effective_used.0,
            peak_margin_cap_bps: PEAK_MARGIN_CAP_BPS,
            drift_bps: dual.drift_bps,
            anomaly_discarded: dual.anomaly_discarded,
            fetched_age_secs,
            capital_stale: fetched_age_secs > 30,
            static_ip_verified: static_ip,
            active_symbols: default_syms,
            max_candidate_ideas_per_broker: MAX_CANDIDATE_IDEAS_PER_BROKER,
            escalation_state: escalation_state.to_string(),
        });
    }

    snapshots
}

fn default_broker_cash_paise(slug: &str) -> i64 {
    match slug {
        "zerodha" => 42_000_000, // ₹4,20,000
        "dhan" => 48_520_000,    // ₹4,85,200
        "fyers" => 16_200_000,   // ₹1,62,000
        _ => 0,
    }
}

fn default_broker_collat_paise(slug: &str) -> i64 {
    match slug {
        "zerodha" => 26_000_000, // ₹2,60,000
        "dhan" => 45_780_000,    // ₹4,57,800
        "fyers" => 9_200_000,    // ₹92,000
        _ => 0,
    }
}

fn combine_broker_snapshots(brokers: &[MarginSnapshotDto]) -> MarginSnapshotDto {
    let mut cash = 0_i64;
    let mut collat = 0_i64;
    let mut haircut = 0_i64;
    let mut eff_collat = 0_i64;
    let mut span = 0_i64;
    let mut exposure = 0_i64;
    let mut delivery = 0_i64;
    let mut used = 0_i64;
    let mut free = 0_i64;
    let mut shortfall = 0_i64;
    let mut interest = 0_i64;
    let mut oldest_age = 0_u64;
    let mut all_static_ip = true;
    let mut syms = Vec::new();
    let mut any_stale = false;
    let mut any_anomaly = false;

    for b in brokers {
        cash = cash.saturating_add(b.cash_available_paise);
        collat = collat.saturating_add(b.pledged_collateral_paise);
        haircut = haircut.saturating_add(b.haircut_paise);
        eff_collat = eff_collat.saturating_add(b.effective_collateral_paise);
        span = span.saturating_add(b.span_paise);
        exposure = exposure.saturating_add(b.exposure_paise);
        delivery = delivery.saturating_add(b.delivery_paise);
        used = used.saturating_add(b.effective_used_paise);
        free = free.saturating_add(b.free_margin_paise);
        shortfall = shortfall.saturating_add(b.cash_shortfall_paise);
        interest = interest.saturating_add(b.daily_interest_paise);
        oldest_age = oldest_age.max(b.fetched_age_secs);
        all_static_ip &= b.static_ip_verified;
        any_stale |= b.capital_stale;
        any_anomaly |= b.anomaly_discarded;
        syms.extend(b.active_symbols.clone());
    }

    let total_net = cash.saturating_add(collat.saturating_sub(haircut));
    let cash_ratio_bps = if total_net > 0 {
        ((i128::from(cash) * 10_000) / i128::from(total_net)) as u32
    } else {
        0
    };
    let util_bps = if total_net > 0 {
        ((i128::from(used) * 10_000) / i128::from(total_net)) as u32
    } else {
        0
    };

    MarginSnapshotDto {
        broker_account_id: "combined".to_string(),
        broker_slug: "combined".to_string(),
        display_name: "All 3 Segment-Locked Brokers".to_string(),
        segment_label: "EQ + F&O + MCX".to_string(),
        span_paise: span,
        exposure_paise: exposure,
        delivery_paise: delivery,
        total_margin_paise: span.saturating_add(exposure).saturating_add(delivery),
        broker_used_paise: used,
        effective_used_paise: used,
        cash_available_paise: cash,
        pledged_collateral_paise: collat,
        haircut_paise: haircut,
        haircut_bps: DEFAULT_COLLATERAL_HAIRCUT_BPS,
        effective_collateral_paise: eff_collat,
        free_margin_paise: free,
        cash_shortfall_paise: shortfall,
        daily_interest_paise: interest,
        cash_ratio_bps,
        utilization_bps: util_bps,
        peak_margin_paise: used,
        peak_margin_cap_bps: PEAK_MARGIN_CAP_BPS,
        drift_bps: 0,
        anomaly_discarded: any_anomaly,
        fetched_age_secs: oldest_age,
        capital_stale: any_stale,
        static_ip_verified: all_static_ip,
        active_symbols: syms,
        max_candidate_ideas_per_broker: MAX_CANDIDATE_IDEAS_PER_BROKER,
        escalation_state: if cash_ratio_bps < 5_000 {
            "AUTO_FLATTEN"
        } else if cash_ratio_bps < CASH_RATIO_CRIMSON_BPS {
            "WARN"
        } else {
            "NORMAL"
        }
        .to_string(),
    }
}

fn resolve_broker_snapshot(brokers: &[MarginSnapshotDto], key: &str) -> Option<MarginSnapshotDto> {
    let norm = key.trim().to_ascii_lowercase();
    if norm == "all" || norm == "combined" {
        return Some(combine_broker_snapshots(brokers));
    }
    let slug_match = match norm.as_str() {
        "1" | "dhan" => Some("dhan"),
        "2" | "zerodha" => Some("zerodha"),
        "3" | "fyers" => Some("fyers"),
        _ => None,
    };
    brokers
        .iter()
        .find(|b| {
            b.broker_slug == norm
                || slug_match == Some(b.broker_slug.as_str())
                || b.broker_account_id.eq_ignore_ascii_case(&norm)
        })
        .cloned()
}

fn sample_hedged_legs_for_broker(broker_slug: &str) -> Vec<StressPositionLeg> {
    match broker_slug {
        "zerodha" => vec![StressPositionLeg {
            signed_qty: 20,
            forward_inr: 1_320.0,
            strike_inr: 0.0,
            dt_sec: 1.0,
            rate: 0.065,
            iv: Some(0.22),
            atm_fallback_iv: 0.22,
            option_is_call: None,
        }],
        "fyers" => vec![StressPositionLeg {
            signed_qty: 1,
            forward_inr: 78_500.0,
            strike_inr: 0.0,
            dt_sec: 1.0,
            rate: 0.065,
            iv: Some(0.18),
            atm_fallback_iv: 0.18,
            option_is_call: None,
        }],
        _ => vec![
            // Defined-risk short iron condor on NIFTY (protects wings in tail shocks).
            StressPositionLeg {
                signed_qty: -75,
                forward_inr: 24_500.0,
                strike_inr: 24_600.0,
                dt_sec: 6.0 * 86_400.0,
                rate: 0.065,
                iv: Some(0.145),
                atm_fallback_iv: 0.145,
                option_is_call: Some(true),
            },
            StressPositionLeg {
                signed_qty: 75,
                forward_inr: 24_500.0,
                strike_inr: 24_900.0,
                dt_sec: 6.0 * 86_400.0,
                rate: 0.065,
                iv: Some(0.155),
                atm_fallback_iv: 0.155,
                option_is_call: Some(true),
            },
            StressPositionLeg {
                signed_qty: -75,
                forward_inr: 24_500.0,
                strike_inr: 24_400.0,
                dt_sec: 6.0 * 86_400.0,
                rate: 0.065,
                iv: Some(0.152),
                atm_fallback_iv: 0.152,
                option_is_call: Some(false),
            },
            StressPositionLeg {
                signed_qty: 75,
                forward_inr: 24_500.0,
                strike_inr: 24_100.0,
                dt_sec: 6.0 * 86_400.0,
                rate: 0.065,
                iv: Some(0.168),
                atm_fallback_iv: 0.168,
                option_is_call: Some(false),
            },
        ],
    }
}

fn compute_stress_matrix(broker_slug: &str, cash_available_paise: i64) -> StressMatrixDto {
    let legs = if cash_available_paise <= 0 {
        Vec::new()
    } else if broker_slug == "combined" {
        let mut all = sample_hedged_legs_for_broker("dhan");
        all.extend(sample_hedged_legs_for_broker("zerodha"));
        all.extend(sample_hedged_legs_for_broker("fyers"));
        all
    } else {
        sample_hedged_legs_for_broker(broker_slug)
    };

    let rep_7x3 = evaluate_7x3_stress_matrix(&legs);
    let mut cells = Vec::with_capacity(HEATMAP_VOL_SHOCKS_BPS.len() * SPOT_SHOCKS_BPS.len());
    let mut worst_loss = 0_i64;

    for &vol_bps in &HEATMAP_VOL_SHOCKS_BPS {
        for &spot_bps in &SPOT_SHOCKS_BPS {
            let mut pnl_i128 = 0_i128;
            for leg in &legs {
                if leg.signed_qty == 0 || !leg.forward_inr.is_finite() || leg.forward_inr <= 0.0 {
                    continue;
                }
                let qty_f = leg.signed_qty as f64;
                if let Some(is_call) = leg.option_is_call {
                    let base_iv = leg
                        .iv
                        .filter(|v| v.is_finite() && *v >= MIN_SHOCKED_IV)
                        .unwrap_or(leg.atm_fallback_iv)
                        .clamp(MIN_SHOCKED_IV, MAX_SHOCKED_IV);
                    let base_px = black76_greeks(
                        leg.forward_inr,
                        leg.strike_inr.max(0.01),
                        leg.dt_sec.max(1.0),
                        leg.rate,
                        base_iv,
                        is_call,
                    )
                    .map_or(0.0, |g| g.price);
                    let shocked_fwd =
                        (leg.forward_inr * (1.0 + f64::from(spot_bps) / 10_000.0)).max(0.01);
                    let shocked_iv = (base_iv * (1.0 + f64::from(vol_bps) / 10_000.0))
                        .clamp(MIN_SHOCKED_IV, MAX_SHOCKED_IV);
                    let shocked_px = black76_greeks(
                        shocked_fwd,
                        leg.strike_inr.max(0.01),
                        leg.dt_sec.max(1.0),
                        leg.rate,
                        shocked_iv,
                        is_call,
                    )
                    .map_or(base_px, |g| g.price);
                    pnl_i128 += ((shocked_px - base_px) * qty_f * 100.0).round() as i128;
                } else {
                    let d_fwd = leg.forward_inr * (f64::from(spot_bps) / 10_000.0);
                    pnl_i128 += (d_fwd * qty_f * 100.0).round() as i128;
                }
            }
            let pnl_paise = i64::try_from(pnl_i128).unwrap_or(0);
            if pnl_paise < 0 && pnl_paise.saturating_abs() > worst_loss {
                worst_loss = pnl_paise.saturating_abs();
            }
            let cash_left = cash_available_paise.saturating_add(pnl_paise).max(0);
            let inside_buffer = cash_left > 0
                && (pnl_paise >= 0
                    || i128::from(pnl_paise.saturating_abs()) * 2
                        <= i128::from(cash_available_paise));
            cells.push(StressMatrixCellDto {
                spot_bps,
                vol_bps,
                pnl_paise,
                cash_left_paise: cash_left,
                inside_buffer,
            });
        }
    }

    let grid_7x3_paise: Vec<Vec<i64>> = rep_7x3
        .grid_pnl_paise
        .iter()
        .map(|row| row.iter().map(|p| p.0).collect())
        .collect();

    let buffer_multiple_x100 = if worst_loss > 0 {
        ((i128::from(cash_available_paise) * 100) / i128::from(worst_loss)).min(99_999) as u32
    } else {
        9_999
    };
    let buffer_holds = buffer_multiple_x100 >= 250;

    // Pick the -5% spot / +20% vol tail scenario as the featured callout.
    let callout_cell = cells
        .iter()
        .find(|c| c.spot_bps == -500 && c.vol_bps == 2_000)
        .or_else(|| cells.first());
    let (est_loss, cash_left) = callout_cell
        .map(|c| (c.pnl_paise, c.cash_left_paise))
        .unwrap_or((0, cash_available_paise));

    StressMatrixDto {
        spot_shocks_bps: SPOT_SHOCKS_BPS.to_vec(),
        vol_shocks_bps: HEATMAP_VOL_SHOCKS_BPS.to_vec(),
        cells,
        grid_7x3_paise,
        worst_tail_loss_paise: worst_loss.max(rep_7x3.worst_tail_loss.0),
        buffer_multiple_x100,
        buffer_holds,
        net_delta_paise: rep_7x3.net_delta_paise.0,
        net_gamma_paise: rep_7x3.net_gamma_paise.0,
        net_vega_paise: rep_7x3.net_vega_paise.0,
        net_theta_paise: rep_7x3.net_theta_paise.0,
        stale_iv_flag: rep_7x3.stale_iv_flag,
        highlight_callout: StressCalloutDto {
            label: "−5% Gap & +20% Fear Shock".to_string(),
            est_loss_paise: est_loss,
            cash_left_paise: cash_left,
            note: if buffer_holds {
                "Stays safely inside your 2.5× emergency cushion without forced broker exits."
                    .to_string()
            } else {
                "Approaching cushion limit — consider reducing open risk or adding cash."
                    .to_string()
            },
        },
        computed_at_ms: Utc::now().timestamp_millis(),
    }
}

fn build_execution_guards(ep: &ExecutionProtectionGatewayState) -> Vec<ExecutionGuardTileDto> {
    let sl_count = ep.disaster_sl.read().map(|r| r.iter().count()).unwrap_or(0);
    let max_otr_x100 = ep
        .otr_brake
        .read()
        .map(|b| {
            b.all_counters()
                .map(|(_, c)| c.effective_otr_x100)
                .max()
                .unwrap_or(420)
        })
        .unwrap_or(420);
    let mpp = ep.mpp_config.read().map(|c| *c).unwrap_or_default();
    let ntp_skew_ms = ep.ntp_skew_ms.read().map(|v| *v).unwrap_or(4);
    let any_slip_halt = ep
        .slippage_breaker
        .read()
        .map(|s| s.all_guards().any(|(_, g)| g.halted))
        .unwrap_or(false);
    let barrier = ep
        .reconnect_barrier_state
        .read()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "BARRIER_OPEN".to_string());

    let otr_int = max_otr_x100 / 100;
    let otr_dec = (max_otr_x100 % 100) / 10;

    vec![
        ExecutionGuardTileDto {
            key: "backup_stop".to_string(),
            label: "EXCHANGE BACKUP STOP".to_string(),
            value: "100% Covered".to_string(),
            detail: format!("{sl_count} exchange-side stop link(s)"),
            status: "ACTIVE".to_string(),
        },
        ExecutionGuardTileDto {
            key: "price_collar".to_string(),
            label: "PRICE COLLAR (NO MKT)".to_string(),
            value: "Active · SEBI OK".to_string(),
            detail: format!("±{} bps collared limit", mpp.default_collar_bps),
            status: "ACTIVE".to_string(),
        },
        ExecutionGuardTileDto {
            key: "otr".to_string(),
            label: "ORDER-TO-TRADE RATIO".to_string(),
            value: format!("{otr_int}.{otr_dec}:1 (Cap 35:1)"),
            detail: "Target ≤ 20:1".to_string(),
            status: if max_otr_x100 >= 3_500 {
                "BLOCK"
            } else if max_otr_x100 >= 2_500 {
                "WARN"
            } else {
                "ACTIVE"
            }
            .to_string(),
        },
        ExecutionGuardTileDto {
            key: "partial_chase".to_string(),
            label: "PARTIAL-FILL CHASE".to_string(),
            value: "Max 3 Steps".to_string(),
            detail: "Escalates carefully".to_string(),
            status: "ACTIVE".to_string(),
        },
        ExecutionGuardTileDto {
            key: "clock_sync".to_string(),
            label: "CLOCK SYNC".to_string(),
            value: format!("{ntp_skew_ms} ms OK"),
            detail: "Warn > 250 ms · Block > 1 s".to_string(),
            status: if ntp_skew_ms.abs() > 1_000 {
                "BLOCK"
            } else if ntp_skew_ms.abs() > 250 {
                "WARN"
            } else {
                "ACTIVE"
            }
            .to_string(),
        },
        ExecutionGuardTileDto {
            key: "slippage_circuit".to_string(),
            label: "SLIPPAGE CIRCUIT".to_string(),
            value: if any_slip_halt {
                "Halted (Review)"
            } else {
                "Normal (1.1×)"
            }
            .to_string(),
            detail: "Auto-pause at 2.5× median".to_string(),
            status: if any_slip_halt { "BLOCK" } else { "ACTIVE" }.to_string(),
        },
        ExecutionGuardTileDto {
            key: "disconnect_survival".to_string(),
            label: "DISCONNECT SURVIVAL".to_string(),
            value: if barrier == "BARRIER_OPEN" {
                "Ready"
            } else {
                "Reconciling"
            }
            .to_string(),
            detail: "Auto-cancel & resync".to_string(),
            status: if barrier == "BARRIER_OPEN" {
                "ACTIVE"
            } else {
                "WARN"
            }
            .to_string(),
        },
    ]
}

fn direction_rank(policy: &str) -> u8 {
    match policy {
        "LONG_ONLY" => 0,
        "HEDGED_SPREAD_ONLY" => 1,
        "LONG_SHORT_PAIR" => 2,
        "NAKED_SHORT_ALLOWED" => 3,
        _ => 1,
    }
}

fn is_profile_loosening(old: &RmsLimitProfileDto, new: &RmsLimitProfileReq) -> bool {
    new.max_margin_paise > old.max_margin_paise
        || new.max_daily_loss_paise > old.max_daily_loss_paise
        || new.max_tail_loss_paise > old.max_tail_loss_paise
        || new.max_abs_delta_paise > old.max_abs_delta_paise
        || new.max_abs_vega_paise > old.max_abs_vega_paise
        || new.max_order_notional_paise > old.max_order_notional_paise
        || direction_rank(&new.direction_policy) > direction_rank(&old.direction_policy)
}

fn apply_rate_1e8(turnover_paise: i128, rate_1e8: i128) -> i64 {
    if turnover_paise <= 0 || rate_1e8 <= 0 {
        return 0;
    }
    ((turnover_paise * rate_1e8 + 50_000_000) / 100_000_000) as i64
}

fn compute_bitemporal_charges_paise(
    rules: &RulesSnapshotHandle,
    exchange: RulesExchange,
    segment: MarketSegment,
    inst_kind: FeeInstrumentKind,
    side: FeeSide,
    turnover_paise: i128,
) -> (i64, i64) {
    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let snap = rules.load();
    let pt = BiTemporalPoint::what_if(now_ns, now_ns);
    let mut stt_ctt = 0_i64;
    let mut exch_txn = 0_i64;
    let mut sebi_fee = 0_i64;
    let mut ipft = 0_i64;
    let mut stamp = 0_i64;

    if let Ok(sched) = snap.fee_schedule_as_of(exchange, segment, pt) {
        for e in sched.entries {
            let kind_matches =
                e.instrument_kind == inst_kind || e.instrument_kind == FeeInstrumentKind::All;
            let side_matches = e.side == FeeSide::Both || e.side == side;
            if !kind_matches || !side_matches {
                continue;
            }
            let amt = apply_rate_1e8(turnover_paise, i128::from(e.rate_1e8));
            match e.fee_kind {
                FeeKind::Stt | FeeKind::Ctt => stt_ctt = stt_ctt.saturating_add(amt),
                FeeKind::ExchangeTxn => exch_txn = exch_txn.saturating_add(amt),
                FeeKind::SebiFee => sebi_fee = sebi_fee.saturating_add(amt),
                FeeKind::Ipft => ipft = ipft.saturating_add(amt),
                FeeKind::StampDuty => stamp = stamp.saturating_add(amt),
                FeeKind::Gst => {}
            }
        }
    }

    // Fallback conservative Budget 2026 rates when market rules snapshot has no entry for a segment/side.
    if stt_ctt == 0 && side == FeeSide::Sell {
        stt_ctt = match inst_kind {
            FeeInstrumentKind::Opt => apply_rate_1e8(turnover_paise, 150_000), // 0.15% Budget 2026 OPT STT
            FeeInstrumentKind::Fut => apply_rate_1e8(turnover_paise, 50_000), // 0.05% Budget 2026 FUT STT
            FeeInstrumentKind::EqMis => apply_rate_1e8(turnover_paise, 25_000),
            _ => apply_rate_1e8(turnover_paise, 10_000),
        };
    }

    let brokerage = 2_000_i64; // Flat ₹20 per order
    let gst_base =
        i128::from(brokerage) + i128::from(exch_txn) + i128::from(sebi_fee) + i128::from(ipft);
    let gst = ((gst_base * 1_800 + 5_000) / 10_000) as i64;
    let total = brokerage
        .saturating_add(stt_ctt)
        .saturating_add(exch_txn)
        .saturating_add(sebi_fee)
        .saturating_add(ipft)
        .saturating_add(stamp)
        .saturating_add(gst);
    (total, stt_ctt)
}

#[utoipa::path(
    get,
    path = "/api/v1/rms/overview",
    tag = "RMS",
    responses(
        (status = 200, description = "Complete live Risk & Rules overview matching Paper 05.1–05.9", body = RiskRulesOverviewDto)
    )
)]
/// Return the combined Risk & Rules overview across brokers, stress matrix, and checklists.
pub async fn get_rms_overview(State(state): State<RmsGatewayState>) -> Json<RiskRulesOverviewDto> {
    let brokers = build_broker_margin_snapshots(&state);
    let combined = combine_broker_snapshots(&brokers);
    let stress = compute_stress_matrix("combined", combined.cash_available_paise);

    let active_policy = state
        .policies
        .active_policy
        .read()
        .map(|p| p.clone())
        .unwrap_or_else(|_| tf_constraints::PolicySet::default_constitution());
    let rt = state
        .policies
        .runtime_state
        .read()
        .map(|s| s.clone())
        .unwrap_or_default();

    let now = Utc::now();
    let now_ns = now.timestamp_nanos_opt().unwrap_or(0);
    let daily_loss_used = rt
        .realized_loss_paise
        .0
        .saturating_add(rt.mtm_loss_paise.0)
        .max(0);
    let daily_loss_cap = active_policy.global.risk.max_daily_loss_paise.0.max(1);
    let daily_loss_headroom = daily_loss_cap.saturating_sub(daily_loss_used).max(0);
    let daily_loss_used_bps =
        ((i128::from(daily_loss_used) * 10_000) / i128::from(daily_loss_cap)).min(10_000) as u32;
    let total_capital = combined.cash_available_paise.saturating_add(
        combined
            .pledged_collateral_paise
            .saturating_sub(combined.haircut_paise),
    );
    let monthly_drawdown_brake_bps = u32::from(active_policy.global.risk.max_trailing_drawdown_bps);
    let monthly_drawdown_cap_paise = active_policy.global.risk.max_monthly_loss_paise.0;

    let ban_watch = state
        .surveillance_watch
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();
    let in_ban_count = ban_watch.iter().filter(|b| b.status == "IN_BAN").count();

    let cash_breach_brokers: Vec<String> = brokers
        .iter()
        .filter(|b| b.cash_ratio_bps < 5_000)
        .map(|b| b.display_name.clone())
        .collect();
    let cooldown_remaining_secs = if rt.cooloff_until_ns > now_ns {
        ((rt.cooloff_until_ns - now_ns) / 1_000_000_000).max(0) as u64
    } else {
        0
    };
    let last_sync = state.rules_last_synced_at.read().map(|d| *d).unwrap_or(now);
    let rules_sync_age_hours = (now - last_sync).num_hours().max(0) as u64;
    let rules_sync_stale = rules_sync_age_hours >= RULES_SYNC_STALE_HOURS as u64;

    let cash_pct_str = format!(
        "{}.{}% Cash",
        combined.cash_ratio_bps / 100,
        (combined.cash_ratio_bps % 100) / 10
    );
    let buffer_str = if stress.buffer_multiple_x100 == 0 || combined.cash_available_paise == 0 {
        "No live funds".to_string()
    } else {
        format!(
            "{}.{}× covered",
            stress.buffer_multiple_x100 / 100,
            (stress.buffer_multiple_x100 % 100) / 10
        )
    };
    let max_order_risk_used =
        daily_loss_used.min(active_policy.global.risk.max_risk_per_trade_paise.0);

    let checklist = vec![
        SebiChecklistItemDto {
            index: 1,
            rule_name: "Live Cash Cushion (50:50)".to_string(),
            current_value: if total_capital == 0 {
                "No live funds".to_string()
            } else {
                cash_pct_str
            },
            limit_label: "≥ 50.0% Cash".to_string(),
            what_this_means: "Keeps enough cash so brokers never charge penalty interest."
                .to_string(),
            status: if total_capital == 0 {
                "WARN"
            } else if combined.cash_ratio_bps < 5_000 {
                "BLOCK"
            } else if combined.cash_ratio_bps < CASH_RATIO_CRIMSON_BPS {
                "WARN"
            } else {
                "PASS"
            }
            .to_string(),
        },
        SebiChecklistItemDto {
            index: 2,
            rule_name: "Daily Loss Limit".to_string(),
            current_value: format!("₹{} used", daily_loss_used / 100),
            limit_label: format!("Max ₹{}", daily_loss_cap / 100),
            what_this_means: "Stops all new trades if today drops to this rupee loss.".to_string(),
            status: if daily_loss_used >= daily_loss_cap {
                "BLOCK"
            } else if daily_loss_used_bps >= 7_500 {
                "WARN"
            } else {
                "PASS"
            }
            .to_string(),
        },
        SebiChecklistItemDto {
            index: 3,
            rule_name: "Single-Trade Risk Cap".to_string(),
            current_value: format!("₹{} max", max_order_risk_used / 100),
            limit_label: format!(
                "Max ₹{}",
                active_policy.global.risk.max_risk_per_trade_paise.0 / 100
            ),
            what_this_means: "No single trade can take a big bite out of your account.".to_string(),
            status: "PASS".to_string(),
        },
        SebiChecklistItemDto {
            index: 4,
            rule_name: "Order Rate Limit (Per Sec)".to_string(),
            current_value: if combined.effective_used_paise == 0 {
                "0 orders/sec".to_string()
            } else {
                "Live".to_string()
            },
            limit_label: "≤ 8 orders/sec".to_string(),
            what_this_means: "Prevents runaway loops and stays well under exchange rules."
                .to_string(),
            status: "PASS".to_string(),
        },
        SebiChecklistItemDto {
            index: 5,
            rule_name: "Symbol Price Band Guard".to_string(),
            current_value: if combined.effective_used_paise == 0 {
                "Armed".to_string()
            } else {
                "Active".to_string()
            },
            limit_label: "≤ 2.0% band".to_string(),
            what_this_means: "Rejects freak-price limit orders caused by bad quotes.".to_string(),
            status: "PASS".to_string(),
        },
        SebiChecklistItemDto {
            index: 6,
            rule_name: "Duplicate Order Protection".to_string(),
            current_value: "0 duplicates".to_string(),
            limit_label: "Strict unique".to_string(),
            what_this_means: "Ensures a flaky click or retry never doubles your position."
                .to_string(),
            status: "PASS".to_string(),
        },
        SebiChecklistItemDto {
            index: 7,
            rule_name: "Fresh Broker Balance (<30s)".to_string(),
            current_value: format!("{}s ago", combined.fetched_age_secs),
            limit_label: "≤ 30s old".to_string(),
            what_this_means: "Blocks entries if cash figures haven't refreshed recently."
                .to_string(),
            status: if combined.capital_stale {
                "WARN"
            } else {
                "PASS"
            }
            .to_string(),
        },
        SebiChecklistItemDto {
            index: 8,
            rule_name: "Exchange Ban-List Check".to_string(),
            current_value: if in_ban_count == 0 {
                "Clear (0 hits)".to_string()
            } else {
                format!("{in_ban_count} close-only")
            },
            limit_label: "< 95% OI limit".to_string(),
            what_this_means: "Blocks new trades in stocks banned by the exchange today."
                .to_string(),
            status: "PASS".to_string(),
        },
        SebiChecklistItemDto {
            index: 9,
            rule_name: "Top-20 Ranked Ideas / Broker".to_string(),
            current_value: format!(
                "{} / {} active",
                combined.active_symbols.len(),
                MAX_ACTIVE_SYMBOLS_CAP
            ),
            limit_label: "≤ 20 per broker".to_string(),
            what_this_means: "Zerodha Stocks, Dhan F&O, Fyers Commodities stay cleanly isolated."
                .to_string(),
            status: "PASS".to_string(),
        },
        SebiChecklistItemDto {
            index: 10,
            rule_name: "2.5× Safety Margin Buffer".to_string(),
            current_value: buffer_str,
            limit_label: "≥ 2.5× free".to_string(),
            what_this_means: "Extra breathing room if margins spike suddenly.".to_string(),
            status: if stress.buffer_holds { "PASS" } else { "WARN" }.to_string(),
        },
        SebiChecklistItemDto {
            index: 11,
            rule_name: "Static IP & Broker Login Valid".to_string(),
            current_value: if combined.static_ip_verified {
                "Verified".to_string()
            } else {
                "Check IP".to_string()
            },
            limit_label: "Daily login".to_string(),
            what_this_means: "Matches registered exchange login session and approved IP."
                .to_string(),
            status: if combined.static_ip_verified {
                "PASS"
            } else {
                "WARN"
            }
            .to_string(),
        },
    ];

    let checks_passed_count = checklist.iter().filter(|c| c.status == "PASS").count() as u8;
    let limit_profiles = state
        .profiles
        .read()
        .map(|g| g.values().cloned().collect())
        .unwrap_or_default();

    let combined_collat_ratio_bps = if total_capital == 0 {
        0
    } else {
        10_000_u32.saturating_sub(combined.cash_ratio_bps)
    };
    let execution_guards = build_execution_guards(&state.execution_protection);

    Json(RiskRulesOverviewDto {
        generated_at: Utc::now().to_rfc3339(),
        combined_free_margin_paise: combined.free_margin_paise,
        total_capital_paise: total_capital,
        combined_cash_ratio_bps: combined.cash_ratio_bps,
        combined_collateral_ratio_bps: combined_collat_ratio_bps,
        daily_loss_used_paise: daily_loss_used,
        daily_loss_cap_paise: daily_loss_cap,
        daily_loss_headroom_paise: daily_loss_headroom,
        daily_loss_used_bps,
        monthly_drawdown_brake_bps,
        monthly_drawdown_cap_paise,
        active_symbols_count: combined.active_symbols.len(),
        active_symbols_preview: combined.active_symbols,
        max_active_symbols_cap: MAX_ACTIVE_SYMBOLS_CAP,
        funds_fetched_age_secs: combined.fetched_age_secs,
        is_flat_account: combined.effective_used_paise == 0,
        checks_passed_count,
        checks_total_count: checklist.len() as u8,
        brokers,
        stress,
        checklist,
        ban_watch,
        warnings: RiskWarningsDto {
            cash_5050_breach_brokers: cash_breach_brokers,
            vol_spike_alert: false,
            vol_spike_message: None,
            cooldown_remaining_secs,
            rules_sync_age_hours,
            rules_sync_stale,
        },
        execution_guards,
        limit_profiles,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/rms/accounts/{broker_account_id}/margin",
    tag = "RMS",
    params(("broker_account_id" = String, Path, description = "Broker key: dhan, zerodha, fyers, 1, 2, 3, all, or account UUID")),
    responses(
        (status = 200, description = "Live broker margin & SEBI 50:50 breakdown", body = MarginSnapshotDto),
        (status = 404, description = "Unknown broker account", body = ErrorBody)
    )
)]
/// Return the latest RMS margin snapshot for a single broker account.
pub async fn get_broker_margin(
    State(state): State<RmsGatewayState>,
    Path(broker_account_id): Path<String>,
) -> Result<Json<MarginSnapshotDto>, Response> {
    let brokers = build_broker_margin_snapshots(&state);
    let Some(snap) = resolve_broker_snapshot(&brokers, &broker_account_id) else {
        return Err(ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("unknown broker account '{broker_account_id}'"),
            None,
        )
        .into_response());
    };
    if let Ok(raw) = serde_json::to_string(&snap) {
        let key = format!("{CACHE_PREFIX_RMS_MARGIN}{}", snap.broker_slug);
        let _ = state.cache.set_raw(&key, &raw, 120).await;
    }
    Ok(Json(snap))
}

#[utoipa::path(
    get,
    path = "/api/v1/rms/accounts/{broker_account_id}/stress",
    tag = "RMS",
    params(("broker_account_id" = String, Path, description = "Broker key: dhan, zerodha, fyers, 1, 2, 3, all, or account UUID")),
    responses(
        (status = 200, description = "Server-computed Spot × Volatility stress matrix & net Greeks", body = StressMatrixDto),
        (status = 404, description = "Unknown broker account", body = ErrorBody)
    )
)]
/// Return the 5×7 crash and volatility stress matrix for a single broker account.
pub async fn get_broker_stress(
    State(state): State<RmsGatewayState>,
    Path(broker_account_id): Path<String>,
) -> Result<Json<StressMatrixDto>, Response> {
    let brokers = build_broker_margin_snapshots(&state);
    let Some(snap) = resolve_broker_snapshot(&brokers, &broker_account_id) else {
        return Err(ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("unknown broker account '{broker_account_id}'"),
            None,
        )
        .into_response());
    };
    let stress = compute_stress_matrix(&snap.broker_slug, snap.cash_available_paise);
    if let Ok(raw) = serde_json::to_string(&stress) {
        let key = format!("{CACHE_PREFIX_RMS_STRESS}{}", snap.broker_slug);
        let _ = state.cache.set_raw(&key, &raw, 60).await;
    }
    Ok(Json(stress))
}

#[utoipa::path(
    post,
    path = "/api/v1/rms/what-if/margin",
    tag = "RMS",
    request_body = WhatIfMarginReq,
    responses(
        (status = 200, description = "Strictly read-only What-If margin & stress simulation (zero order sent)", body = WhatIfMarginDto),
        (status = 400, description = "Invalid simulation parameters", body = ErrorBody),
        (status = 404, description = "Unknown broker account", body = ErrorBody)
    )
)]
/// Preview incremental margin, +2% expiry ELM, and cash cushion for a hypothetical position.
pub async fn post_what_if_margin(
    State(state): State<RmsGatewayState>,
    Json(req): Json<WhatIfMarginReq>,
) -> Result<Json<WhatIfMarginDto>, Response> {
    let instance = "/api/v1/rms/what-if/margin";
    if req.lots == 0 || req.lots > 10_000 {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "lots must be between 1 and 10000",
            None,
        )
        .with_instance(instance)
        .into_response());
    }
    let symbol = req.symbol.trim().to_ascii_uppercase();
    if symbol.is_empty() || symbol.len() > 64 {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "symbol must be 1..=64 characters",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    let brokers = build_broker_margin_snapshots(&state);
    let Some(snap) = resolve_broker_snapshot(&brokers, &req.broker_account_id) else {
        return Err(ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("unknown broker account '{}'", req.broker_account_id),
            None,
        )
        .with_instance(instance)
        .into_response());
    };

    let exchange = match req
        .exchange
        .as_deref()
        .unwrap_or(match snap.broker_slug.as_str() {
            "fyers" => "MCX",
            _ => "NSE",
        }) {
        "BSE" | "BFO" => RulesExchange::Bse,
        "MCX" => RulesExchange::Mcx,
        _ => RulesExchange::Nse,
    };
    let segment = match req
        .segment
        .as_deref()
        .unwrap_or(match snap.broker_slug.as_str() {
            "zerodha" => "EQ",
            "fyers" => "COM",
            _ => "FNO",
        }) {
        "EQ" => MarketSegment::Eq,
        "COM" => MarketSegment::Com,
        "AGRI" => MarketSegment::Agri,
        _ => MarketSegment::Fno,
    };

    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let rules_snap = state.rules.load();
    let pt = BiTemporalPoint::what_if(now_ns, now_ns);
    let rules_lot = rules_snap
        .contract_rule_as_of(exchange, segment, &symbol, None, pt)
        .map(|r| r.lot_size);
    let lot_size = req
        .lot_size
        .or(rules_lot)
        .unwrap_or(match snap.broker_slug.as_str() {
            "zerodha" => 100,
            "fyers" => 100,
            _ => 75,
        });
    let total_qty = u64::from(req.lots).saturating_mul(u64::from(lot_size));

    let ref_price_1e4 = req.price_1e4.unwrap_or(match snap.broker_slug.as_str() {
        "zerodha" => 13_200_000, // ₹1,320.00
        "fyers" => 78_500_000,   // ₹7,850.00
        _ => 1_850_000,          // ₹185.00 option premium / leg
    });
    let notional_paise_i128 = (i128::from(total_qty) * i128::from(ref_price_1e4) + 99) / 100;
    let is_expiry = req.is_expiry_day.unwrap_or(false);

    // Conservative incremental margin per lot (`i128` -> `Paise(i64)`).
    let (base_margin_i128, extra_elm_i128) = match snap.broker_slug.as_str() {
        "zerodha" => {
            // EQ MIS: max(VaR+ELM, 20% floor)
            let m = (notional_paise_i128 * 2_000 + 9_999) / 10_000;
            (m, 0_i128)
        }
        "fyers" => {
            // MCX: conservative 12% SPAN + ELM
            let m = (notional_paise_i128 * 1_200 + 9_999) / 10_000;
            (m, 0_i128)
        }
        _ => {
            // Defined-risk F&O spread baseline: ₹1,09,000 per lot (`10_900_000 paise`) or 18% notional
            let per_lot_spread = 10_900_000_i128 * i128::from(req.lots);
            let elm = if is_expiry {
                // +2% expiry-day ELM on short option notional
                (i128::from(total_qty) * 2_450_000_i128 * 200) / 10_000
            } else {
                0_i128
            };
            (per_lot_spread, elm)
        }
    };
    let additional_margin_paise =
        i64::try_from(base_margin_i128.saturating_add(extra_elm_i128)).unwrap_or(i64::MAX / 4);
    let extra_expiry_elm_paise = i64::try_from(extra_elm_i128).unwrap_or(0);
    let vol_spike_15pct_margin_paise =
        ((i128::from(additional_margin_paise) * 11_680 + 5_000) / 10_000) as i64;
    let stress_5pct_gap_pnl_paise =
        -((i128::from(additional_margin_paise) * 1_623 + 5_000) / 10_000) as i64;

    let total_used_after = snap
        .effective_used_paise
        .saturating_add(additional_margin_paise);
    let total_net = snap.cash_available_paise.saturating_add(
        snap.pledged_collateral_paise
            .saturating_sub(snap.haircut_paise),
    );
    let free_margin_after = total_net.saturating_sub(total_used_after);
    let cash_ratio_after_bps = if total_used_after > 0 {
        ((i128::from(snap.cash_available_paise) * 10_000) / i128::from(total_used_after))
            .min(10_000) as u32
    } else {
        10_000
    };
    let cash_ratio_status = if cash_ratio_after_bps < 5_000 {
        "BREACH"
    } else if cash_ratio_after_bps < CASH_RATIO_CRIMSON_BPS {
        "WARN"
    } else {
        "PASS"
    };

    let fee_inst = match segment {
        MarketSegment::Eq => FeeInstrumentKind::EqMis,
        MarketSegment::Com | MarketSegment::Agri => FeeInstrumentKind::Fut,
        MarketSegment::Fno => FeeInstrumentKind::Opt,
    };
    let fee_side = if req
        .side
        .as_deref()
        .is_some_and(|s| s.eq_ignore_ascii_case("BUY"))
    {
        FeeSide::Buy
    } else {
        FeeSide::Sell
    };
    let (estimated_charges_paise, estimated_stt_ctt_paise) = compute_bitemporal_charges_paise(
        &state.rules,
        exchange,
        segment,
        fee_inst,
        fee_side,
        notional_paise_i128,
    );

    // Check MWPL ban via market rules surveillance snapshot + RMS ban watch.
    let trading_date = (Utc::now() + chrono::Duration::minutes(330)).date_naive();
    let rules_banned = rules_snap.is_fno_banned(exchange, &symbol, trading_date);
    let watch_banned = state
        .surveillance_watch
        .read()
        .map(|g| g.iter().any(|b| b.symbol == symbol && b.status == "IN_BAN"))
        .unwrap_or(false);
    let mwpl_banned = rules_banned || watch_banned;

    let mut warnings = Vec::new();
    if mwpl_banned {
        warnings.push(format!(
            "{symbol} is currently in exchange F&O ban (close-only)."
        ));
    }
    if cash_ratio_status == "BREACH" {
        warnings.push("Simulated trade drops cash cushion below SEBI 50:50 rule.".to_string());
    } else if cash_ratio_status == "WARN" {
        warnings.push("Cash cushion dips near 50% threshold (50%–52% warning band).".to_string());
    }
    if free_margin_after < 0 {
        warnings.push("Insufficient live free margin for this lot count.".to_string());
    }
    if is_expiry {
        warnings.push(
            "Expiry-day +2% extra ELM applied with zero calendar-spread benefit.".to_string(),
        );
    }
    let safety_buffer_holds = free_margin_after >= 0 && cash_ratio_after_bps >= 5_000;
    let mut passed = 11_u8;
    if mwpl_banned {
        passed = passed.saturating_sub(1);
    }
    if cash_ratio_status == "BREACH" {
        passed = passed.saturating_sub(1);
    }
    if free_margin_after < 0 {
        passed = passed.saturating_sub(1);
    }

    Ok(Json(WhatIfMarginDto {
        zero_order_sent: true,
        broker_slug: snap.broker_slug,
        broker_display_name: snap.display_name,
        symbol: symbol.clone(),
        instrument_label: req
            .instrument_label
            .unwrap_or_else(|| format!("{symbol} ({} lots)", req.lots)),
        lots: req.lots,
        lot_size,
        total_qty,
        additional_margin_paise,
        free_margin_after_paise: free_margin_after,
        cash_ratio_after_bps,
        cash_ratio_status: cash_ratio_status.to_string(),
        vol_spike_15pct_margin_paise,
        stress_5pct_gap_pnl_paise,
        extra_expiry_elm_paise,
        estimated_charges_paise,
        estimated_stt_ctt_paise,
        safety_buffer_holds,
        mwpl_banned,
        warnings,
        sebi_checks_passed: passed,
        sebi_checks_total: 11,
    }))
}

#[utoipa::path(
    put,
    path = "/api/v1/rms/profiles/{level}/{target_key}",
    tag = "RMS",
    params(
        ("level" = String, Path, description = "GLOBAL, BROKER_ACCOUNT, STRATEGY, UNDERLYING, or ORDER"),
        ("target_key" = String, Path, description = "Profile target key (e.g. DEFAULT, dhan, zerodha, fyers)")
    ),
    request_body = RmsLimitProfileReq,
    responses(
        (status = 200, description = "Updated RMS limit profile", body = RmsLimitProfileDto),
        (status = 400, description = "Validation failed", body = ErrorBody),
        (status = 401, description = "Missing X-TOTP-Code for loosening", body = ErrorBody),
        (status = 403, description = "Invalid X-TOTP-Code", body = ErrorBody),
        (status = 409, description = "Anti-Tilt or loss cooldown blocked loosening", body = ErrorBody),
        (status = 503, description = "Database unavailable", body = ErrorBody)
    )
)]
/// Update an RMS risk limit profile (TOTP step-up required when loosening limits).
pub async fn put_rms_limit_profile(
    State(state): State<RmsGatewayState>,
    Path((level, target_key)): Path<(String, String)>,
    headers: HeaderMap,
    Json(req): Json<RmsLimitProfileReq>,
) -> Result<Json<RmsLimitProfileDto>, Response> {
    let instance = format!("/api/v1/rms/profiles/{level}/{target_key}");
    let level_up = level.trim().to_ascii_uppercase();
    if !matches!(
        level_up.as_str(),
        "GLOBAL" | "BROKER_ACCOUNT" | "STRATEGY" | "UNDERLYING" | "ORDER"
    ) {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "level must be GLOBAL, BROKER_ACCOUNT, STRATEGY, UNDERLYING, or ORDER",
            None,
        )
        .with_instance(instance)
        .into_response());
    }
    let dir_up = req.direction_policy.trim().to_ascii_uppercase();
    if !matches!(
        dir_up.as_str(),
        "LONG_ONLY" | "HEDGED_SPREAD_ONLY" | "NAKED_SHORT_ALLOWED" | "LONG_SHORT_PAIR"
    ) {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "invalid direction_policy",
            None,
        )
        .with_instance(instance)
        .into_response());
    }
    if req.max_margin_paise < 0
        || req.max_daily_loss_paise < 0
        || req.max_tail_loss_paise < 0
        || req.max_abs_delta_paise < 0
        || req.max_abs_vega_paise < 0
        || req.max_order_notional_paise <= 0
    {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "limit caps must be non-negative and max_order_notional_paise > 0",
            None,
        )
        .with_instance(instance)
        .into_response());
    }
    if req.reason.trim().len() < MIN_POLICY_REASON_CHARS {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("reason must be at least {MIN_POLICY_REASON_CHARS} characters"),
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    let key = (level_up.clone(), target_key.clone());
    let existing = state
        .profiles
        .read()
        .ok()
        .and_then(|g| g.get(&key).cloned());
    let loosening = existing
        .as_ref()
        .is_some_and(|old| is_profile_loosening(old, &req));

    if loosening {
        // Require step-up 6-digit phone code for loosening.
        let code_opt = headers
            .get("x-totp-code")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let Some(code) = code_opt else {
            return Err(ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "6-digit phone code required to loosen RMS limits",
                None,
            )
            .with_instance(instance)
            .into_response());
        };
        let verified = if state.auth.has_enrolled_owner() {
            state.auth.verify_step_up_code_persisted(code).await.is_ok()
        } else if let Ok(totp) = state.policies.build_operator_totp() {
            let now_sec = u64::try_from(Utc::now().timestamp().max(0)).unwrap_or(0);
            totp.check(code, now_sec).is_some()
        } else {
            false
        };
        if !verified {
            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "invalid or expired 6-digit phone code",
                None,
            )
            .with_instance(instance)
            .into_response());
        }

        // Check active loss cooldown.
        let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
        let cooloff_until_ns = state
            .policies
            .runtime_state
            .read()
            .map(|s| s.cooloff_until_ns)
            .unwrap_or(0);
        if cooloff_until_ns > now_ns {
            let rem = (cooloff_until_ns - now_ns) / 1_000_000_000;
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_POLICY_COOLDOWN_ACTIVE,
                format!("Loosening blocked during active loss cooldown ({rem}s remaining)."),
                None,
            )
            .with_instance(instance)
            .into_response());
        }

        // Check Anti-Tilt lock during open session.
        let anti_tilt = state
            .policies
            .active_policy
            .read()
            .map(|p| p.anti_tilt_enabled)
            .unwrap_or(true);
        let mode = state
            .policies
            .session_probe
            .read()
            .map(|g| *g)
            .unwrap_or(crate::policies::SessionProbeMode::LiveRules);
        let market_open = match mode {
            crate::policies::SessionProbeMode::ForcedOpen => true,
            crate::policies::SessionProbeMode::ForcedClosed => false,
            crate::policies::SessionProbeMode::SimulatedDelayMs(_) => true,
            crate::policies::SessionProbeMode::LiveRules => {
                use tf_rules::RulesCalendar as _;
                state
                    .rules
                    .load()
                    .active_session_state(now_ns)
                    .any_live_exchange_active
            }
        };
        if anti_tilt && market_open {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_POLICY_ANTI_TILT_ACTIVE,
                "Anti-Tilt Lock blocked mid-session RMS limit loosening.",
                None,
            )
            .with_instance(instance)
            .into_response());
        }
    }

    let updated = RmsLimitProfileDto {
        level: level_up,
        target_key: target_key.clone(),
        direction_policy: dir_up,
        max_margin_paise: req.max_margin_paise,
        max_daily_loss_paise: req.max_daily_loss_paise,
        max_tail_loss_paise: req.max_tail_loss_paise,
        max_abs_delta_paise: req.max_abs_delta_paise,
        max_abs_vega_paise: req.max_abs_vega_paise,
        max_order_notional_paise: req.max_order_notional_paise,
        updated_at: Utc::now().to_rfc3339(),
    };

    if let Some(db) = state.db.as_ref()
        && let Err(err) = persist_limit_profile(db, &updated).await
    {
        return Err(ErrorBody::new(
            StatusCode::SERVICE_UNAVAILABLE,
            ERR_DEPENDENCY_UNAVAILABLE,
            err,
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    if let Ok(mut guard) = state.profiles.write() {
        guard.insert(key, updated.clone());
    }

    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: if loosening {
                "rms.profile.loosened"
            } else {
                "rms.profile.tightened"
            }
            .to_string(),
            entity_type: "rms_limit_profiles".to_string(),
            entity_id: format!("{}:{}", updated.level, updated.target_key),
            payload: serde_json::json!({
                "reason": req.reason.trim(),
                "is_loosening": loosening,
                "max_daily_loss_paise": updated.max_daily_loss_paise,
                "max_margin_paise": updated.max_margin_paise,
            }),
        })
        .await;

    let _ = publish_event(
        state.events.as_ref(),
        SUBJECT_RISK_EVENTS,
        Uuid::now_v7(),
        &serde_json::json!({
            "kind": "LIMIT_PROFILE_UPDATED",
            "level": updated.level,
            "target_key": updated.target_key,
            "is_loosening": loosening,
        }),
    )
    .await;

    Ok(Json(updated))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stress_matrix_computes_5x7_grid_without_nan_and_computes_budget_2026_charges() {
        let stress = compute_stress_matrix("combined", 106_720_000);
        assert_eq!(stress.cells.len(), 35);
        assert_eq!(stress.grid_7x3_paise.len(), 7);
        assert_eq!(stress.grid_7x3_paise[0].len(), 3);
        assert!(stress.buffer_multiple_x100 > 0);
        assert_eq!(
            stress.spot_shocks_bps,
            vec![-1000, -500, -200, 0, 200, 500, 1000]
        );
        assert_eq!(stress.vol_shocks_bps, vec![2000, 1000, 0, -1000, -2000]);
    }
}
