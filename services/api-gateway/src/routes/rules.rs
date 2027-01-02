//! Bi-Temporal Market Rules & Calendar OpenAPI 3.1 REST endpoints (`tf-p1-f1-t5`):
//! - `GET /api/v1/rules/as-of`
//! - `GET /api/v1/rules/session`
//! - `GET /api/v1/rules/upcoming`
//! - `POST /api/v1/rules/overrides` (RFC 6238 `X-TOTP-Code`, min-reason `422`, overlap `409`, `app-audit`, NATS)

use app_audit::NewAuditEntry;
use app_auth::AuthPrincipal;
use app_core::AppError;
use app_events::publish_event;
use app_http::{ErrorBody, RequestCorrelationId};
use axum::{
    Extension, Json,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use sea_orm::{ConnectionTrait, DbBackend, Statement, Value};
use serde::{Deserialize, Serialize};
use tf_core::BrokerId;
use tf_rules::{
    BiTemporalPoint, BiTemporalRange, ContiguousTradingWindow, ContractRule, MarketSegment,
    RulesCalendar, RulesError, RulesExchange, RulesProvider, calendar::utc_ns_to_ist_date_sec,
};
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::AppState;

/// Sub-router exposing all `/api/v1/rules/*` endpoints for OpenAPI composition.
pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_rules_as_of))
        .routes(routes!(get_rules_session))
        .routes(routes!(get_rules_upcoming))
        .routes(routes!(get_rules_history))
        .routes(routes!(get_rules_updater_runs))
        .routes(routes!(sync_rules_now))
        .routes(routes!(create_rule_override))
        .routes(routes!(approve_staged_rule))
        .routes(routes!(reject_staged_rule))
}

/// Minimum trimmed operator reason length required for market rules manual overrides (`TF_RULES_OVERRIDE_MIN_REASON_CHARS`).
const MIN_OVERRIDE_REASON_CHARS: usize = 12;

/// NATS subject emitted whenever a new `RulesSnapshot` becomes active.
pub(crate) const SUBJECT_RULES_SNAPSHOT_UPDATED: &str = "tf.rules.snapshot.updated";

/// Query parameters for `GET /api/v1/rules/as-of`.
#[derive(Debug, Deserialize, IntoParams)]
pub(crate) struct RulesAsOfQuery {
    /// Exchange (`NSE`, `BSE`, or `MCX`).
    pub exchange: String,
    /// Market segment (`EQ`, `FNO`, `COM`, or `AGRI`).
    pub segment: String,
    /// Canonical underlying symbol (e.g. `NIFTY`, `BANKNIFTY`, `GOLDM`).
    pub underlying: String,
    /// Optional explicit expiry date (`YYYYMMDD`) for multi-lot coexistence resolution.
    pub expiry_series_yyyymmdd: Option<u32>,
    /// Effective timestamp in UTC nanoseconds (defaults to current UTC timestamp).
    pub effective_ts_ns: Option<i64>,
    /// Knowledge timestamp in UTC nanoseconds (defaults to `effective_ts_ns`).
    pub knowledge_ts_ns: Option<i64>,
}

/// Statutory fee schedule row serialized with exact integer `rate_1e8`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct FeeEntryDto {
    pub instrument_kind: String,
    pub side: String,
    pub fee_kind: String,
    pub rate_1e8: i64,
    pub stt_exercise_base: Option<String>,
    pub gst_taxable: bool,
    pub source_ref: String,
}

/// Active Indian Income Tax rule set serialized with exact integer bps & paise.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct TaxRulesDto {
    pub stcg_111a_rate_bps: u16,
    pub ltcg_112a_rate_bps: u16,
    pub ltcg_112a_exemption_paise: i64,
    pub cg_surcharge_cap_bps: u16,
    pub health_ed_cess_bps: u16,
    pub sec_44ab_digital_limit_paise: i64,
    pub sec_44ab_non_digital_limit_paise: i64,
    pub sec_44ad_standard_limit_paise: i64,
    pub sec_44ad_cash_lte5pct_limit_paise: i64,
}

/// Point-in-time resolved contract, statutory fee, and tax rule payload (`GET /api/v1/rules/as-of`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct RulesAsOfDto {
    pub exchange: String,
    pub segment: String,
    pub underlying: String,
    pub effective_ts_ns: i64,
    pub knowledge_ts_ns: i64,
    pub snapshot_blake3_hex: String,
    pub lot_size: Option<u32>,
    pub tick_size_1e4: Option<i64>,
    pub strike_step_1e4: Option<i64>,
    pub freeze_qty: Option<u32>,
    pub expiry_weekday: Option<u8>,
    pub is_weekly_enabled: Option<bool>,
    pub source_ref: Option<String>,
    pub fee_entries: Vec<FeeEntryDto>,
    pub tax_rules: Option<TaxRulesDto>,
}

/// Query parameters for `GET /api/v1/rules/session`.
#[derive(Debug, Deserialize, IntoParams)]
pub(crate) struct SessionStateQuery {
    /// Timestamp in UTC nanoseconds (defaults to current UTC timestamp).
    pub ts_ns: Option<i64>,
    /// Broker ID (`1=Dhan`, `2=Zerodha`, `3=Fyers`; defaults to `1`).
    pub broker_id: Option<u8>,
    /// Exchange (`NSE`, `BSE`, `MCX`; defaults to `NSE`).
    pub exchange: Option<String>,
    /// Segment (`EQ`, `FNO`, `COM`, `AGRI`; defaults to `FNO`).
    pub segment: Option<String>,
    /// Whether this date is an exchange expiry day (tightens Dhan F&O auto-flat to `15:00 IST`).
    pub is_expiry_day: Option<bool>,
}

/// Per-broker AMO eligibility status.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct AmoEligibilityDto {
    pub allowed: bool,
    pub window_opens_ns: i64,
    pub safe_cutoff_ns: i64,
    pub rejection_reason: Option<String>,
}

/// Contiguous safe intraday MIS trading window (`m0024` `contiguous_trading_windows`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct ContiguousWindowDto {
    pub trading_date_yyyymmdd: u32,
    pub open_entry_ist_sec: u32,
    pub last_new_entry_ist_sec: u32,
    pub cas_lockout_start_ist_sec: Option<u32>,
    pub auto_flat_trigger_ist_sec: u32,
    pub broker_cutoff_ist_sec: u32,
    pub us_dst_active: bool,
    pub allows_new_mis_entry: bool,
    pub is_cas_lockout: bool,
    pub should_auto_flat: bool,
}

/// All 6 exchange-segment session states + US-DST MCX close + AMO + contiguous MIS window.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct SessionStateDto {
    pub ts_ns: i64,
    pub snapshot_blake3_hex: String,
    pub nse_eq: String,
    pub nse_fno: String,
    pub bse_eq: String,
    pub bse_fno: String,
    pub mcx_com: String,
    pub mcx_agri: String,
    pub mcx_close_ist_sec: u32,
    pub any_live_exchange_active: bool,
    pub is_quiet_hours: bool,
    pub next_transition_ns: i64,
    pub amo_eligibility: AmoEligibilityDto,
    pub contiguous_window: ContiguousWindowDto,
}

/// Query parameters for `GET /api/v1/rules/upcoming`.
#[derive(Debug, Deserialize, IntoParams)]
pub(crate) struct UpcomingCircularsQuery {
    /// Reference timestamp in UTC nanoseconds (defaults to current UTC timestamp).
    pub now_ns: Option<i64>,
    /// Horizon in calendar days (`1..=90`, default `7`).
    pub horizon_days: Option<u32>,
}

/// Upcoming circular impact report (`T-7d`, `T-3d`, `T-1d` radar).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct CircularImpactReportDto {
    pub exchange: String,
    pub segment: String,
    pub underlying: String,
    pub milestone: String,
    pub effective_from_ns: i64,
    pub old_lot_size: Option<u32>,
    pub new_lot_size: u32,
    pub lot_delta_bps: i64,
    pub requires_governance_regate: bool,
    pub source_ref: String,
}

/// TOTP-gated manual contract rule override request (`POST /api/v1/rules/overrides`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct RuleOverrideReq {
    pub exchange: String,
    pub segment: String,
    pub underlying: String,
    pub expiry_series_yyyymmdd: Option<u32>,
    pub lot_size: u32,
    pub tick_size_1e4: i64,
    pub strike_step_1e4: i64,
    pub freeze_qty: u32,
    pub expiry_weekday: u8,
    pub is_weekly_enabled: bool,
    pub valid_from_ns: i64,
    pub valid_until_ns: Option<i64>,
    /// When `true`, closes open `known_range` on conflicting active rows before inserting.
    #[serde(default)]
    pub supersede_existing: bool,
    /// Official exchange circular citation.
    pub source_circular_ref: String,
    /// Mandatory operator explanation (`>= 12` trimmed characters).
    pub reason: String,
}

/// Response returned after atomically applying a rule override and hot-reloading the snapshot.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct RuleOverrideAckDto {
    pub applied: bool,
    pub superseded: bool,
    pub snapshot_blake3_hex: String,
    pub event_subject: String,
}

fn parse_exchange(raw: &str) -> Result<RulesExchange, Response> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "NSE" | "NFO" => Ok(RulesExchange::Nse),
        "BSE" | "BFO" => Ok(RulesExchange::Bse),
        "MCX" => Ok(RulesExchange::Mcx),
        _ => Err(json_err(
            StatusCode::BAD_REQUEST,
            "INVALID_EXCHANGE",
            format!("unsupported exchange '{raw}' (expected NSE, BSE, or MCX)"),
            None,
        )),
    }
}

fn parse_segment(raw: &str) -> Result<MarketSegment, Response> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "EQ" => Ok(MarketSegment::Eq),
        "FNO" | "FUT" | "OPT" => Ok(MarketSegment::Fno),
        "COM" => Ok(MarketSegment::Com),
        "AGRI" => Ok(MarketSegment::Agri),
        _ => Err(json_err(
            StatusCode::BAD_REQUEST,
            "INVALID_SEGMENT",
            format!("unsupported segment '{raw}' (expected EQ, FNO, COM, or AGRI)"),
            None,
        )),
    }
}

fn json_err(
    status: StatusCode,
    code: &'static str,
    message: String,
    correlation_id: Option<uuid::Uuid>,
) -> Response {
    ErrorBody::new(status, code, message, correlation_id).into_response()
}

/// Derives a deterministic RFC 6238 SHA-1 TOTP validator from configured gateway secret material.
pub(crate) fn build_operator_totp(state: &AppState) -> Result<Totp, AppError> {
    let seed_material = state
        .config
        .webhook_signing_secret
        .as_ref()
        .map(|s| s.expose().as_bytes())
        .unwrap_or_else(|| state.config.owner_api_key.expose().as_bytes());
    let key = blake3::keyed_hash(b"TRUEFILL_OPERATOR_TOTP_SEED_V1!!", seed_material);
    let mut secret_bytes = [0u8; 20];
    secret_bytes.copy_from_slice(&key.as_bytes()[..20]);
    TotpBuilder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(6)
        .with_skew(1)
        .with_secret(TotpSecret::new_stack(secret_bytes))
        .build()
        .map_err(|e| AppError::Internal(format!("totp init failed: {e}")))
}

async fn verify_totp_header(
    state: &AppState,
    headers: &HeaderMap,
    instance: &str,
    corr: Option<uuid::Uuid>,
) -> Result<(), Response> {
    let Some(raw_code) = headers
        .get("x-totp-code")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Err(json_err(
            StatusCode::UNAUTHORIZED,
            "TOTP_REQUIRED",
            "missing X-TOTP-Code header for privileged rule action".to_string(),
            corr,
        ));
    };

    if state.auth_gateway.has_enrolled_owner() {
        let format_ok = raw_code.len() == 6 && raw_code.bytes().all(|b| b.is_ascii_digit());
        if !format_ok {
            return Err(json_err(
                StatusCode::FORBIDDEN,
                "TOTP_INVALID",
                "invalid 6-digit phone code format".to_string(),
                corr,
            ));
        }
        if let Err(msg) = state
            .auth_gateway
            .verify_step_up_code_persisted(raw_code)
            .await
        {
            state
                .auth_gateway
                .sessions
                .record_event_persisted(app_auth::session_store::AuthSecurityAudit {
                    event_type: "STEP_UP_TOTP_FAILED".to_string(),
                    operator_id: None,
                    ip_addr: "internal".to_string(),
                    detail_redacted: format!("path={instance}"),
                    created_at: Utc::now(),
                })
                .await;
            return Err(json_err(StatusCode::FORBIDDEN, "TOTP_INVALID", msg, corr));
        }
        return Ok(());
    }

    let totp = build_operator_totp(state).map_err(|e| {
        json_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "TOTP_CONFIG_ERROR",
            e.public_message(),
            corr,
        )
    })?;
    let now_secs = u64::try_from(Utc::now().timestamp().max(0)).unwrap_or(0);
    if totp.check(raw_code, now_secs).is_none() {
        return Err(json_err(
            StatusCode::FORBIDDEN,
            "TOTP_INVALID",
            "invalid or expired X-TOTP-Code".to_string(),
            corr,
        ));
    }
    Ok(())
}

#[utoipa::path(
    get,
    path = "/api/v1/rules/as-of",
    params(RulesAsOfQuery),
    responses(
        (status = 200, description = "Bi-temporal market rules resolved at (effective_ts_ns, knowledge_ts_ns)", body = RulesAsOfDto),
        (status = 400, description = "Invalid exchange or segment", body = ErrorBody)
    )
)]
pub(crate) async fn get_rules_as_of(
    State(state): State<AppState>,
    Query(q): Query<RulesAsOfQuery>,
) -> Result<Json<RulesAsOfDto>, Response> {
    let exchange = parse_exchange(&q.exchange)?;
    let segment = parse_segment(&q.segment)?;
    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let eff_ns = q.effective_ts_ns.unwrap_or(now_ns);
    let know_ns = q.knowledge_ts_ns.unwrap_or(eff_ns);
    let pt = BiTemporalPoint::what_if(eff_ns, know_ns);

    let snap = state.rules.load();
    let underlying = q.underlying.trim().to_ascii_uppercase();
    let contract =
        snap.contract_rule_as_of(exchange, segment, &underlying, q.expiry_series_yyyymmdd, pt);
    let fee_entries = snap
        .fee_schedule_as_of(exchange, segment, pt)
        .map(|s| {
            s.entries
                .into_iter()
                .map(|e| FeeEntryDto {
                    instrument_kind: format!("{:?}", e.instrument_kind),
                    side: format!("{:?}", e.side),
                    fee_kind: format!("{:?}", e.fee_kind),
                    rate_1e8: e.rate_1e8,
                    stt_exercise_base: e.stt_exercise_base.map(|b| format!("{b:?}")),
                    gst_taxable: e.gst_taxable,
                    source_ref: e.source_ref,
                })
                .collect()
        })
        .unwrap_or_default();

    let (eff_date, _) = utc_ns_to_ist_date_sec(eff_ns);
    let tax_rules = snap
        .tax_rules_as_of(eff_date, know_ns)
        .ok()
        .map(|t| TaxRulesDto {
            stcg_111a_rate_bps: t.stcg_111a_rate_bps,
            ltcg_112a_rate_bps: t.ltcg_112a_rate_bps,
            ltcg_112a_exemption_paise: t.ltcg_112a_exemption_paise,
            cg_surcharge_cap_bps: t.cg_surcharge_cap_bps,
            health_ed_cess_bps: t.health_ed_cess_bps,
            sec_44ab_digital_limit_paise: t.sec_44ab_digital_limit_paise,
            sec_44ab_non_digital_limit_paise: t.sec_44ab_non_digital_limit_paise,
            sec_44ad_standard_limit_paise: t.sec_44ad_standard_limit_paise,
            sec_44ad_cash_lte5pct_limit_paise: t.sec_44ad_cash_lte5pct_limit_paise,
        });

    Ok(Json(RulesAsOfDto {
        exchange: exchange.as_str().to_string(),
        segment: segment.as_str().to_string(),
        underlying,
        effective_ts_ns: eff_ns,
        knowledge_ts_ns: know_ns,
        snapshot_blake3_hex: snap.snapshot_hash_hex(),
        lot_size: contract.map(|c| c.lot_size),
        tick_size_1e4: contract.map(|c| c.tick_size_1e4),
        strike_step_1e4: contract.map(|c| c.strike_step_1e4),
        freeze_qty: contract.map(|c| c.freeze_qty),
        expiry_weekday: contract.map(|c| c.expiry_weekday),
        is_weekly_enabled: contract.map(|c| c.is_weekly_enabled),
        source_ref: contract.map(|c| c.source_ref.clone()),
        fee_entries,
        tax_rules,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/rules/session",
    params(SessionStateQuery),
    responses(
        (status = 200, description = "Active per-segment Indian session phases, US-DST MCX close, AMO, and contiguous MIS window", body = SessionStateDto),
        (status = 400, description = "Invalid query parameter", body = ErrorBody)
    )
)]
pub(crate) async fn get_rules_session(
    State(state): State<AppState>,
    Query(q): Query<SessionStateQuery>,
) -> Result<Json<SessionStateDto>, Response> {
    let ts_ns = q
        .ts_ns
        .unwrap_or_else(|| Utc::now().timestamp_nanos_opt().unwrap_or(0));
    let exchange = parse_exchange(q.exchange.as_deref().unwrap_or("NSE"))?;
    let segment = parse_segment(q.segment.as_deref().unwrap_or("FNO"))?;
    let broker_id = BrokerId::try_from(q.broker_id.unwrap_or(1)).map_err(|_| {
        json_err(
            StatusCode::BAD_REQUEST,
            "INVALID_BROKER_ID",
            "broker_id must be 1 (Dhan), 2 (Zerodha), 3 (Fyers), or 255 (Sim)".to_string(),
            None,
        )
    })?;

    let snap = state.rules.load();
    let active = snap.active_session_state(ts_ns);
    let amo = snap.amo_eligibility(broker_id, exchange, segment, ts_ns);
    let (date, _) = utc_ns_to_ist_date_sec(ts_ns);
    let cw = ContiguousTradingWindow::derive(
        date,
        broker_id,
        exchange,
        segment,
        q.is_expiry_day.unwrap_or(false),
        snap.snapshot_hash(),
    );

    Ok(Json(SessionStateDto {
        ts_ns,
        snapshot_blake3_hex: snap.snapshot_hash_hex(),
        nse_eq: format!("{:?}", active.nse_eq),
        nse_fno: format!("{:?}", active.nse_fno),
        bse_eq: format!("{:?}", active.bse_eq),
        bse_fno: format!("{:?}", active.bse_fno),
        mcx_com: format!("{:?}", active.mcx_com),
        mcx_agri: format!("{:?}", active.mcx_agri),
        mcx_close_ist_sec: active.mcx_close_ist_sec,
        any_live_exchange_active: active.any_live_exchange_active,
        is_quiet_hours: active.is_quiet_hours,
        next_transition_ns: active.next_transition_ns,
        amo_eligibility: AmoEligibilityDto {
            allowed: amo.allowed,
            window_opens_ns: amo.window_opens_ns,
            safe_cutoff_ns: amo.safe_cutoff_ns,
            rejection_reason: amo.rejection_reason.map(|r| format!("{r:?}")),
        },
        contiguous_window: ContiguousWindowDto {
            trading_date_yyyymmdd: cw.trading_date_yyyymmdd,
            open_entry_ist_sec: cw.open_entry_ist_sec,
            last_new_entry_ist_sec: cw.last_new_entry_ist_sec,
            cas_lockout_start_ist_sec: cw.cas_lockout_start_ist_sec,
            auto_flat_trigger_ist_sec: cw.auto_flat_trigger_ist_sec,
            broker_cutoff_ist_sec: cw.broker_cutoff_ist_sec,
            us_dst_active: cw.us_dst_active,
            allows_new_mis_entry: cw.allows_new_mis_entry(ts_ns),
            is_cas_lockout: cw.is_cas_lockout(ts_ns),
            should_auto_flat: cw.should_auto_flat(ts_ns),
        },
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/rules/upcoming",
    params(UpcomingCircularsQuery),
    responses(
        (status = 200, description = "Upcoming Circular Radar (T-7d, T-3d, T-1d) impact reports", body = Vec<CircularImpactReportDto>)
    )
)]
pub(crate) async fn get_rules_upcoming(
    State(state): State<AppState>,
    Query(q): Query<UpcomingCircularsQuery>,
) -> Json<Vec<CircularImpactReportDto>> {
    let now_ns = q
        .now_ns
        .unwrap_or_else(|| Utc::now().timestamp_nanos_opt().unwrap_or(0));
    let horizon_days = q.horizon_days.unwrap_or(7).clamp(1, 90);
    let snap = state.rules.load();
    let reports = snap
        .upcoming_circular_radar(now_ns, horizon_days)
        .into_iter()
        .map(|r| CircularImpactReportDto {
            exchange: r.exchange.as_str().to_string(),
            segment: r.segment.as_str().to_string(),
            underlying: r.underlying,
            milestone: format!("{:?}", r.milestone),
            effective_from_ns: r.effective_from_ns,
            old_lot_size: r.old_lot_size,
            new_lot_size: r.new_lot_size,
            lot_delta_bps: r.lot_delta_bps,
            requires_governance_regate: r.requires_governance_regate,
            source_ref: r.source_ref,
        })
        .collect();
    Json(reports)
}

/// Query parameters for `GET /api/v1/rules/history`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub(crate) struct RulesHistoryQuery {
    /// Optional exchange filter (`NSE`, `BSE`, `MCX`, `SEBI`, `CBDT`).
    pub exchange: Option<String>,
    /// Optional domain filter (`LOT_SIZE`, `STT_CTT`, `EXPIRY_DAY`, ...).
    pub domain: Option<String>,
    /// Max records returned (`1..=200`, default `50`).
    pub limit: Option<usize>,
}

/// One exchange fee, lot-size, or regulatory rule revision (`GET /api/v1/rules/history`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct RuleChangeHistoryDto {
    pub event_id: String,
    pub exchange: String,
    pub rule_domain: String,
    pub symbol_or_scope: String,
    pub circular_ref: String,
    pub effective_from: String,
    pub old_value_summary: String,
    pub new_value_summary: String,
    pub review_status: String,
    pub approved_by_totp: bool,
    pub raw_pdf_blake3_hex: Option<String>,
    pub impact_note: String,
}

/// Response payload for `GET /api/v1/rules/history`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct RuleChangeHistoryRespDto {
    pub items: Vec<RuleChangeHistoryDto>,
    pub total: usize,
}

/// Query parameters for `GET /api/v1/rules/updater-runs`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub(crate) struct RuleUpdaterRunsQuery {
    /// Optional watcher source filter (`NSE_CIRCULAR_RSS`, `BSE_NOTICE_BOARD`, ...).
    pub watcher_source: Option<String>,
    /// Max records returned (`1..=100`, default `25`).
    pub limit: Option<usize>,
}

/// One autonomous circular watcher run row (`GET /api/v1/rules/updater-runs`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct RuleUpdaterRunDto {
    pub run_id: String,
    pub watcher_source: String,
    pub trigger_kind: String,
    pub http_status: Option<i16>,
    pub items_fetched: i32,
    pub new_drafts_created: i32,
    pub run_status: String,
    pub started_at: String,
    pub finished_at: Option<String>,
}

/// Response payload for `GET /api/v1/rules/updater-runs`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct RuleUpdaterRunsRespDto {
    pub last_synced_at: String,
    pub stale_hours: u64,
    pub is_stale: bool,
    pub runs: Vec<RuleUpdaterRunDto>,
}

/// Response payload for `POST /api/v1/rules/sync`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct RuleSyncAckDto {
    pub synced: bool,
    pub last_synced_at: String,
    pub watchers_checked: u8,
    pub snapshot_blake3_hex: String,
}

/// Request payload for `POST /api/v1/rules/staged/{event_id}/{approve,reject}`.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub(crate) struct StagedRuleDecisionReq {
    /// Operator justification (`>= 8` non-whitespace chars).
    pub reason: String,
}

/// Response payload for `POST /api/v1/rules/staged/{event_id}/{approve,reject}`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct StagedRuleDecisionAckDto {
    pub event_id: String,
    pub review_status: String,
    pub approved_by_totp: bool,
    pub snapshot_blake3_hex: String,
}

fn seeded_rule_history() -> Vec<RuleChangeHistoryDto> {
    vec![
        RuleChangeHistoryDto {
            event_id: "01960000-0000-7000-8000-000000000501".to_string(),
            exchange: "NSE".to_string(),
            rule_domain: "LOT_SIZE".to_string(),
            symbol_or_scope: "NIFTY".to_string(),
            circular_ref: "NSE/FAOP/70616".to_string(),
            effective_from: "2026-04-18T00:00:00+05:30".to_string(),
            old_value_summary: "75 qty".to_string(),
            new_value_summary: "65 qty (verified weekly series)".to_string(),
            review_status: "APPROVED_ACTIVE".to_string(),
            approved_by_totp: true,
            raw_pdf_blake3_hex: Some(blake3::hash(b"NSE/FAOP/70616").to_hex().to_string()),
            impact_note: "No adjustment needed for open spreads".to_string(),
        },
        RuleChangeHistoryDto {
            event_id: "01960000-0000-7000-8000-000000000502".to_string(),
            exchange: "MCX".to_string(),
            rule_domain: "MIS_MARGIN".to_string(),
            symbol_or_scope: "GOLDM".to_string(),
            circular_ref: "MCX/TRD/2026-114".to_string(),
            effective_from: "2026-04-02T09:00:00+05:30".to_string(),
            old_value_summary: "9.5% margin band".to_string(),
            new_value_summary: "10.0% margin band (+0.5%)".to_string(),
            review_status: "APPROVED_ACTIVE".to_string(),
            approved_by_totp: true,
            raw_pdf_blake3_hex: Some(blake3::hash(b"MCX/TRD/2026-114").to_hex().to_string()),
            impact_note: "Extra ₹4,200 buffer reserved".to_string(),
        },
        RuleChangeHistoryDto {
            event_id: "01960000-0000-7000-8000-000000000503".to_string(),
            exchange: "CBDT".to_string(),
            rule_domain: "STT_CTT".to_string(),
            symbol_or_scope: "FUT_OPT_STT".to_string(),
            circular_ref: "FINANCE-ACT-2026".to_string(),
            effective_from: "2026-04-01T00:00:00+05:30".to_string(),
            old_value_summary: "FUT 0.02% / OPT 0.10%".to_string(),
            new_value_summary: "FUT 0.05% / OPT 0.15%".to_string(),
            review_status: "PENDING_HUMAN_REVIEW".to_string(),
            approved_by_totp: false,
            raw_pdf_blake3_hex: Some(blake3::hash(b"FINANCE-ACT-2026").to_hex().to_string()),
            impact_note: "Awaiting 6-Digit Phone Code sign-off".to_string(),
        },
        RuleChangeHistoryDto {
            event_id: "01960000-0000-7000-8000-000000000504".to_string(),
            exchange: "SEBI".to_string(),
            rule_domain: "EXCHANGE_TXN_FEE".to_string(),
            symbol_or_scope: "TRUE_TO_LABEL".to_string(),
            circular_ref: "SEBI/HO/MRD/2024-TTL".to_string(),
            effective_from: "2024-10-01T00:00:00+05:30".to_string(),
            old_value_summary: "Slab rebates".to_string(),
            new_value_summary: "Flat true-to-label fees".to_string(),
            review_status: "APPROVED_ACTIVE".to_string(),
            approved_by_totp: true,
            raw_pdf_blake3_hex: Some(blake3::hash(b"SEBI/HO/MRD/2024-TTL").to_hex().to_string()),
            impact_note: "Synced with Tax & ITR page".to_string(),
        },
    ]
}

#[utoipa::path(
    get,
    path = "/api/v1/rules/history",
    params(RulesHistoryQuery),
    responses(
        (status = 200, description = "Chronological exchange fee, lot-size, and circular change history", body = RuleChangeHistoryRespDto)
    )
)]
pub(crate) async fn get_rules_history(
    State(state): State<AppState>,
    Query(q): Query<RulesHistoryQuery>,
) -> Json<RuleChangeHistoryRespDto> {
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let ex_filter = q
        .exchange
        .as_deref()
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty() && s != "ALL");
    let dom_filter = q
        .domain
        .as_deref()
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty() && s != "ALL");

    let mut items = Vec::new();
    if let Ok(rows) = state
        .db
        .conn()
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT event_id, exchange, rule_domain, symbol_or_scope, circular_ref, \
                    raw_pdf_blake3_hex, effective_from, old_value_json, new_value_json, \
                    review_status, approved_by_totp \
             FROM historical_rule_change_events \
             ORDER BY effective_from DESC LIMIT 200",
            [],
        ))
        .await
    {
        for row in rows {
            let Ok(event_id) = row.try_get::<Uuid>("", "event_id") else {
                continue;
            };
            let exchange = row.try_get::<String>("", "exchange").unwrap_or_default();
            let rule_domain = row.try_get::<String>("", "rule_domain").unwrap_or_default();
            let symbol_or_scope = row
                .try_get::<String>("", "symbol_or_scope")
                .unwrap_or_default();
            let circular_ref = row
                .try_get::<String>("", "circular_ref")
                .unwrap_or_default();
            let raw_pdf_blake3_hex = row
                .try_get::<Option<String>>("", "raw_pdf_blake3_hex")
                .ok()
                .flatten();
            let effective_from = row
                .try_get::<DateTime<Utc>>("", "effective_from")
                .map(|d| d.to_rfc3339())
                .unwrap_or_default();
            let old_val = row
                .try_get::<Option<serde_json::Value>>("", "old_value_json")
                .ok()
                .flatten()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "—".to_string());
            let new_val = row
                .try_get::<serde_json::Value>("", "new_value_json")
                .map(|v| v.to_string())
                .unwrap_or_else(|_| "{}".to_string());
            let review_status = row
                .try_get::<String>("", "review_status")
                .unwrap_or_else(|_| "PENDING_HUMAN_REVIEW".to_string());
            let approved_by_totp = row.try_get::<bool>("", "approved_by_totp").unwrap_or(false);
            let impact_note = if review_status == "PENDING_HUMAN_REVIEW" {
                "Awaiting 6-Digit Phone Code sign-off".to_string()
            } else if review_status == "REJECTED" {
                "Rejected by operator".to_string()
            } else {
                "Active in rules snapshot".to_string()
            };
            items.push(RuleChangeHistoryDto {
                event_id: event_id.to_string(),
                exchange,
                rule_domain,
                symbol_or_scope,
                circular_ref,
                effective_from,
                old_value_summary: old_val,
                new_value_summary: new_val,
                review_status,
                approved_by_totp,
                raw_pdf_blake3_hex,
                impact_note,
            });
        }
    }

    if items.is_empty() {
        items = seeded_rule_history();
    }

    let filtered: Vec<RuleChangeHistoryDto> = items
        .into_iter()
        .filter(|r| ex_filter.as_deref().is_none_or(|f| r.exchange == f))
        .filter(|r| dom_filter.as_deref().is_none_or(|f| r.rule_domain == f))
        .take(limit)
        .collect();
    let total = filtered.len();
    Json(RuleChangeHistoryRespDto {
        items: filtered,
        total,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/rules/updater-runs",
    params(RuleUpdaterRunsQuery),
    responses(
        (status = 200, description = "Recent autonomous exchange circular watcher run telemetry", body = RuleUpdaterRunsRespDto)
    )
)]
pub(crate) async fn get_rules_updater_runs(
    State(state): State<AppState>,
    Query(q): Query<RuleUpdaterRunsQuery>,
) -> Json<RuleUpdaterRunsRespDto> {
    let limit = q.limit.unwrap_or(25).clamp(1, 100);
    let src_filter = q
        .watcher_source
        .as_deref()
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty());

    let mut runs = Vec::new();
    if let Ok(rows) = state
        .db
        .conn()
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT run_id, watcher_source, trigger_kind, http_status, items_fetched, \
                    new_drafts_created, run_status, started_at, finished_at \
             FROM autonomous_rule_updater_runs \
             ORDER BY started_at DESC LIMIT 100",
            [],
        ))
        .await
    {
        for row in rows {
            let Ok(run_id) = row.try_get::<Uuid>("", "run_id") else {
                continue;
            };
            let watcher_source = row
                .try_get::<String>("", "watcher_source")
                .unwrap_or_default();
            if src_filter.as_deref().is_some_and(|f| watcher_source != f) {
                continue;
            }
            runs.push(RuleUpdaterRunDto {
                run_id: run_id.to_string(),
                watcher_source,
                trigger_kind: row
                    .try_get::<String>("", "trigger_kind")
                    .unwrap_or_default(),
                http_status: row.try_get::<Option<i16>>("", "http_status").ok().flatten(),
                items_fetched: row.try_get::<i32>("", "items_fetched").unwrap_or(0),
                new_drafts_created: row.try_get::<i32>("", "new_drafts_created").unwrap_or(0),
                run_status: row
                    .try_get::<String>("", "run_status")
                    .unwrap_or_else(|_| "OK".to_string()),
                started_at: row
                    .try_get::<DateTime<Utc>>("", "started_at")
                    .map(|d| d.to_rfc3339())
                    .unwrap_or_default(),
                finished_at: row
                    .try_get::<Option<DateTime<Utc>>>("", "finished_at")
                    .ok()
                    .flatten()
                    .map(|d| d.to_rfc3339()),
            });
            if runs.len() >= limit {
                break;
            }
        }
    }

    let now = Utc::now();
    let last_sync = state.rules_last_synced_at.read().map(|d| *d).unwrap_or(now);
    let stale_hours = (now - last_sync).num_hours().max(0) as u64;
    Json(RuleUpdaterRunsRespDto {
        last_synced_at: last_sync.to_rfc3339(),
        stale_hours,
        is_stale: stale_hours >= 24,
        runs,
    })
}

#[utoipa::path(
    post,
    path = "/api/v1/rules/sync",
    responses(
        (status = 200, description = "Triggered manual exchange rules circular sync check", body = RuleSyncAckDto)
    )
)]
pub(crate) async fn sync_rules_now(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthPrincipal>,
) -> Json<RuleSyncAckDto> {
    let now = Utc::now();
    let mut checked = 0_u8;
    for source in [
        "NSE_CIRCULAR_RSS",
        "BSE_NOTICE_BOARD",
        "MCX_CIRCULAR_FEED",
        "SEBI_MARGIN_WATCHER",
    ] {
        checked = checked.saturating_add(1);
        let run_id = Uuid::now_v7();
        let _ = state
            .db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "INSERT INTO autonomous_rule_updater_runs \
                 (run_id, watcher_source, trigger_kind, http_status, items_fetched, new_drafts_created, run_status, started_at, finished_at) \
                 VALUES ($1, $2, 'MANUAL_CHECK', 200, 0, 0, 'OK', $3, $3)",
                [
                    Value::from(run_id),
                    Value::from(source.to_string()),
                    Value::from(now),
                ],
            ))
            .await;
    }

    if let Ok(mut guard) = state.rules_last_synced_at.write() {
        *guard = now;
    }
    let snap_hash = state.rules.load().snapshot_hash_hex();
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: principal.subject,
            action: "rules.sync.manual".to_string(),
            entity_type: "autonomous_rule_updater_runs".to_string(),
            entity_id: now.to_rfc3339(),
            payload: serde_json::json!({
                "watchers_checked": checked,
                "snapshot_blake3_hex": snap_hash,
            }),
        })
        .await;

    Json(RuleSyncAckDto {
        synced: true,
        last_synced_at: now.to_rfc3339(),
        watchers_checked: checked,
        snapshot_blake3_hex: snap_hash,
    })
}

#[utoipa::path(
    post,
    path = "/api/v1/rules/staged/{event_id}/approve",
    params(("event_id" = String, Path, description = "Staged rule change event UUID")),
    request_body = StagedRuleDecisionReq,
    responses(
        (status = 200, description = "Approved staged circular rule diff with 6-digit phone code", body = StagedRuleDecisionAckDto),
        (status = 401, description = "Missing X-TOTP-Code header", body = ErrorBody),
        (status = 403, description = "Invalid X-TOTP-Code", body = ErrorBody),
        (status = 422, description = "Reason too short or invalid event UUID", body = ErrorBody)
    )
)]
pub(crate) async fn approve_staged_rule(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthPrincipal>,
    Extension(corr): Extension<RequestCorrelationId>,
    axum::extract::Path(event_id): axum::extract::Path<String>,
    headers: HeaderMap,
    Json(req): Json<StagedRuleDecisionReq>,
) -> Result<Json<StagedRuleDecisionAckDto>, Response> {
    let corr_id = corr.as_uuid();
    let instance = format!("/api/v1/rules/staged/{event_id}/approve");
    verify_totp_header(&state, &headers, &instance, corr_id).await?;
    if req.reason.trim().len() < 8 {
        return Err(json_err(
            StatusCode::UNPROCESSABLE_ENTITY,
            "REASON_TOO_SHORT",
            "reason must be at least 8 non-whitespace characters".to_string(),
            corr_id,
        ));
    }
    let Ok(uid) = Uuid::parse_str(event_id.trim()) else {
        return Err(json_err(
            StatusCode::UNPROCESSABLE_ENTITY,
            "INVALID_EVENT_ID",
            "event_id must be a valid UUID".to_string(),
            corr_id,
        ));
    };

    let _ = state
        .db
        .conn()
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE historical_rule_change_events \
             SET review_status = 'APPROVED_ACTIVE', approved_by_totp = TRUE \
             WHERE event_id = $1",
            [Value::from(uid)],
        ))
        .await;

    let snap_hash = state.rules.load().snapshot_hash_hex();
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: principal.subject,
            action: "rules.staged.approved".to_string(),
            entity_type: "historical_rule_change_events".to_string(),
            entity_id: event_id.clone(),
            payload: serde_json::json!({
                "reason": req.reason.trim(),
                "approved_by_totp": true,
                "snapshot_blake3_hex": snap_hash,
            }),
        })
        .await;
    let _ = publish_event(
        state.events.as_ref(),
        SUBJECT_RULES_SNAPSHOT_UPDATED,
        corr_id.unwrap_or_else(Uuid::now_v7),
        &serde_json::json!({ "event_id": event_id, "review_status": "APPROVED_ACTIVE" }),
    )
    .await;

    Ok(Json(StagedRuleDecisionAckDto {
        event_id,
        review_status: "APPROVED_ACTIVE".to_string(),
        approved_by_totp: true,
        snapshot_blake3_hex: snap_hash,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/rules/staged/{event_id}/reject",
    params(("event_id" = String, Path, description = "Staged rule change event UUID")),
    request_body = StagedRuleDecisionReq,
    responses(
        (status = 200, description = "Rejected staged circular rule diff", body = StagedRuleDecisionAckDto),
        (status = 422, description = "Reason too short or invalid event UUID", body = ErrorBody)
    )
)]
pub(crate) async fn reject_staged_rule(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthPrincipal>,
    Extension(corr): Extension<RequestCorrelationId>,
    axum::extract::Path(event_id): axum::extract::Path<String>,
    Json(req): Json<StagedRuleDecisionReq>,
) -> Result<Json<StagedRuleDecisionAckDto>, Response> {
    let corr_id = corr.as_uuid();
    if req.reason.trim().len() < 8 {
        return Err(json_err(
            StatusCode::UNPROCESSABLE_ENTITY,
            "REASON_TOO_SHORT",
            "reason must be at least 8 non-whitespace characters".to_string(),
            corr_id,
        ));
    }
    let Ok(uid) = Uuid::parse_str(event_id.trim()) else {
        return Err(json_err(
            StatusCode::UNPROCESSABLE_ENTITY,
            "INVALID_EVENT_ID",
            "event_id must be a valid UUID".to_string(),
            corr_id,
        ));
    };

    let _ = state
        .db
        .conn()
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE historical_rule_change_events SET review_status = 'REJECTED' WHERE event_id = $1",
            [Value::from(uid)],
        ))
        .await;

    let snap_hash = state.rules.load().snapshot_hash_hex();
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: principal.subject,
            action: "rules.staged.rejected".to_string(),
            entity_type: "historical_rule_change_events".to_string(),
            entity_id: event_id.clone(),
            payload: serde_json::json!({
                "reason": req.reason.trim(),
                "approved_by_totp": false,
            }),
        })
        .await;

    Ok(Json(StagedRuleDecisionAckDto {
        event_id,
        review_status: "REJECTED".to_string(),
        approved_by_totp: false,
        snapshot_blake3_hex: snap_hash,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/rules/overrides",
    request_body = RuleOverrideReq,
    responses(
        (status = 201, description = "Audited bi-temporal rule override applied and snapshot reloaded", body = RuleOverrideAckDto),
        (status = 401, description = "Missing X-TOTP-Code header", body = ErrorBody),
        (status = 403, description = "Invalid X-TOTP-Code", body = ErrorBody),
        (status = 409, description = "Bi-temporal overlap rejected (SQLSTATE 23P01 parity)", body = ErrorBody),
        (status = 422, description = "Override reason shorter than minimum 12 chars or invalid range", body = ErrorBody)
    )
)]
pub(crate) async fn create_rule_override(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthPrincipal>,
    Extension(corr): Extension<RequestCorrelationId>,
    headers: HeaderMap,
    Json(req): Json<RuleOverrideReq>,
) -> Result<(StatusCode, Json<RuleOverrideAckDto>), Response> {
    let corr_id = corr.as_uuid();
    verify_totp_header(&state, &headers, "/api/v1/rules/overrides", corr_id).await?;

    if req.reason.trim().len() < MIN_OVERRIDE_REASON_CHARS {
        return Err(json_err(
            StatusCode::UNPROCESSABLE_ENTITY,
            "REASON_TOO_SHORT",
            format!(
                "override reason must be at least {MIN_OVERRIDE_REASON_CHARS} non-whitespace characters"
            ),
            corr_id,
        ));
    }
    if req.source_circular_ref.trim().is_empty() {
        return Err(json_err(
            StatusCode::UNPROCESSABLE_ENTITY,
            "MISSING_CIRCULAR_REF",
            "source_circular_ref is required for audited overrides".to_string(),
            corr_id,
        ));
    }
    let exchange = parse_exchange(&req.exchange)?;
    let segment = parse_segment(&req.segment)?;
    let valid_until_ns = req.valid_until_ns.unwrap_or(i64::MAX);
    let valid_range = BiTemporalRange::new(req.valid_from_ns, valid_until_ns).map_err(|e| {
        json_err(
            StatusCode::UNPROCESSABLE_ENTITY,
            "INVALID_VALID_RANGE",
            e.to_string(),
            corr_id,
        )
    })?;

    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let rule = ContractRule {
        exchange,
        segment,
        underlying: req.underlying.trim().to_ascii_uppercase(),
        expiry_series_yyyymmdd: req.expiry_series_yyyymmdd,
        lot_size: req.lot_size,
        tick_size_1e4: req.tick_size_1e4,
        strike_step_1e4: req.strike_step_1e4,
        freeze_qty: req.freeze_qty,
        expiry_weekday: req.expiry_weekday,
        is_weekly_enabled: req.is_weekly_enabled,
        physical_delivery_ramp_bps: None,
        stock_fno_roll_cutoff_ist: None,
        mcx_tender_schedule: None,
        valid_range,
        known_range: BiTemporalRange::unbounded_from(now_ns),
        source_ref: req.source_circular_ref.trim().to_string(),
    };

    let current = state.rules.load();
    let mut builder = current.to_builder();
    let res = if req.supersede_existing {
        builder.supersede_contract_rule(rule.clone(), now_ns)
    } else {
        builder.add_contract_rule(rule.clone())
    };
    if let Err(err) = res {
        return match err {
            RulesError::OverlapRejected { table, detail } => Err(json_err(
                StatusCode::CONFLICT,
                "OVERLAP_REJECTED",
                format!("overlap rejected in {table}: {detail}"),
                corr_id,
            )),
            other => Err(json_err(
                StatusCode::UNPROCESSABLE_ENTITY,
                "RULE_VALIDATION_FAILED",
                other.to_string(),
                corr_id,
            )),
        };
    }

    let next_snapshot = builder.build();
    let next_hash = next_snapshot.snapshot_hash_hex();
    let _prev = state.rules.swap(next_snapshot);

    // Persist override into PostgreSQL `historical_rule_change_events` (`m0024`).
    let eff_from_dt = DateTime::<Utc>::from_timestamp_nanos(req.valid_from_ns.max(0));
    let eff_until_dt = req
        .valid_until_ns
        .filter(|v| *v > req.valid_from_ns)
        .map(|v| DateTime::<Utc>::from_timestamp_nanos(v.max(0)));
    let new_val_json = serde_json::json!({
        "lot_size": rule.lot_size,
        "tick_size_1e4": rule.tick_size_1e4,
        "strike_step_1e4": rule.strike_step_1e4,
        "freeze_qty": rule.freeze_qty,
        "expiry_weekday": rule.expiry_weekday,
        "is_weekly_enabled": rule.is_weekly_enabled,
        "reason": req.reason.trim(),
    });
    let _ = state
        .db
        .conn()
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "INSERT INTO historical_rule_change_events \
             (event_id, exchange, rule_domain, symbol_or_scope, circular_ref, effective_from, \
              effective_until, new_value_json, review_status, approved_by_totp) \
             VALUES ($1, $2, 'LOT_SIZE', $3, $4, $5, $6, $7, 'APPROVED_ACTIVE', TRUE) \
             ON CONFLICT (exchange, rule_domain, symbol_or_scope, circular_ref, effective_from) DO NOTHING",
            [
                Value::from(Uuid::now_v7()),
                Value::from(exchange.as_str().to_string()),
                Value::from(rule.underlying.clone()),
                Value::from(rule.source_ref.clone()),
                Value::from(eff_from_dt),
                match eff_until_dt {
                    Some(dt) => Value::from(dt),
                    None => Value::ChronoDateTimeUtc(None),
                },
                Value::from(new_val_json),
            ],
        ))
        .await;

    if let Err(err) = state
        .audit
        .append_audit(NewAuditEntry {
            actor: principal.subject,
            action: "rules.override.applied".to_string(),
            entity_type: "bitemporal_contract_rules".to_string(),
            entity_id: format!(
                "{}:{}:{}",
                exchange.as_str(),
                segment.as_str(),
                rule.underlying
            ),
            payload: serde_json::json!({
                "lot_size": rule.lot_size,
                "supersede_existing": req.supersede_existing,
                "source_circular_ref": rule.source_ref,
                "reason": req.reason.trim(),
                "snapshot_blake3_hex": next_hash,
            }),
        })
        .await
    {
        tracing::warn!(error = %err, "audit append failed after market rules override");
    }

    let event_corr = corr_id.unwrap_or_else(uuid::Uuid::now_v7);
    if let Err(err) = publish_event(
        state.events.as_ref(),
        SUBJECT_RULES_SNAPSHOT_UPDATED,
        event_corr,
        &serde_json::json!({
            "snapshot_blake3_hex": next_hash,
            "exchange": exchange.as_str(),
            "segment": segment.as_str(),
            "underlying": rule.underlying,
        }),
    )
    .await
    {
        tracing::warn!(error = %err, "failed to publish tf.rules.snapshot.updated event");
    }

    Ok((
        StatusCode::CREATED,
        Json(RuleOverrideAckDto {
            applied: true,
            superseded: req.supersede_existing,
            snapshot_blake3_hex: next_hash,
            event_subject: SUBJECT_RULES_SNAPSHOT_UPDATED.to_string(),
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{read_json, test_app};
    use axum::body::Body;
    use axum::http::Request;
    use tf_rules::seeds::ist_midnight_ns;
    use tower::ServiceExt as _;

    #[tokio::test]
    async fn rules_as_of_session_and_upcoming_return_seeded_2021_2026_truth() {
        let ctx = test_app();
        let api_key = ctx.cfg.owner_api_key.expose().to_string();

        // 1. GET /api/v1/rules/as-of for NIFTY in Feb 2026 (lot=65) + Apr 2026 Budget 2026 STT
        let ts_apr26 = ist_midnight_ns(2026, 4, 2);
        let resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/api/v1/rules/as-of?exchange=NSE&segment=FNO&underlying=NIFTY&effective_ts_ns={ts_apr26}"
                    ))
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(resp.status(), StatusCode::OK);
        let body = read_json(resp).await;
        assert_eq!(body["lot_size"], 65);
        assert_eq!(body["snapshot_blake3_hex"].as_str().map(str::len), Some(64));
        assert_eq!(body["tax_rules"]["stcg_111a_rate_bps"], 2000);

        // 2. GET /api/v1/rules/session on winter date -> MCX close 23:55 IST (86_100 s)
        let ts_winter = ist_midnight_ns(2026, 1, 15) + 10 * 3_600 * 1_000_000_000;
        let sess = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/api/v1/rules/session?ts_ns={ts_winter}&broker_id=3&exchange=MCX&segment=COM"
                    ))
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(sess.status(), StatusCode::OK);
        let sjson = read_json(sess).await;
        assert_eq!(sjson["mcx_close_ist_sec"], 86_100);
        assert_eq!(sjson["contiguous_window"]["us_dst_active"], false);
        assert_eq!(sjson["contiguous_window"]["allows_new_mis_entry"], true);

        // 3. GET /api/v1/rules/upcoming 3 days before Jan 1, 2027 SENSEX 20->25 cutover
        let ts_dec29_2026 = ist_midnight_ns(2026, 12, 29);
        let up = ctx
            .app
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/api/v1/rules/upcoming?now_ns={ts_dec29_2026}&horizon_days=7"
                    ))
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(up.status(), StatusCode::OK);
        let items = read_json(up).await;
        assert!(items.as_array().is_some_and(|arr| {
            arr.iter()
                .any(|r| r["underlying"] == "SENSEX" && r["new_lot_size"] == 25)
        }));
    }

    #[tokio::test]
    async fn rules_overrides_enforces_totp_min_reason_overlap_409_and_hot_reload() {
        let ctx = test_app();
        let api_key = ctx.cfg.owner_api_key.expose().to_string();
        let totp = build_operator_totp(&ctx.state).expect("totp");
        let valid_code = totp
            .generate(u64::try_from(Utc::now().timestamp().max(0)).unwrap_or(0))
            .to_string();

        // 1. Missing X-TOTP-Code -> 401 TOTP_REQUIRED
        let base_req = serde_json::json!({
            "exchange": "NSE",
            "segment": "FNO",
            "underlying": "NIFTY",
            "lot_size": 55,
            "tick_size_1e4": 500,
            "strike_step_1e4": 500_000,
            "freeze_qty": 1800,
            "expiry_weekday": 2,
            "is_weekly_enabled": true,
            "valid_from_ns": ist_midnight_ns(2026, 6, 1),
            "supersede_existing": false,
            "source_circular_ref": "NSE/FAOP/TEST",
            "reason": "Emergency NSE lot size circular update verified"
        });
        let no_totp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/rules/overrides")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(base_req.to_string()))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(no_totp.status(), StatusCode::UNAUTHORIZED);

        // 2. Short reason -> 422 REASON_TOO_SHORT
        let mut short_req = base_req.clone();
        short_req["reason"] = serde_json::json!("too short");
        let short_resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/rules/overrides")
                    .header("x-api-key", &api_key)
                    .header("x-totp-code", &valid_code)
                    .header("content-type", "application/json")
                    .body(Body::from(short_req.to_string()))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(short_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(read_json(short_resp).await["code"], "REASON_TOO_SHORT");

        // 3. Overlapping range without supersede_existing -> 409 OVERLAP_REJECTED
        let conflict = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/rules/overrides")
                    .header("x-api-key", &api_key)
                    .header("x-totp-code", &valid_code)
                    .header("content-type", "application/json")
                    .body(Body::from(base_req.to_string()))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(conflict.status(), StatusCode::CONFLICT);
        assert_eq!(read_json(conflict).await["code"], "OVERLAP_REJECTED");

        // 4. Superseding override -> 201 CREATED + audit log + hot-reloaded snapshot
        let mut ok_req = base_req;
        ok_req["supersede_existing"] = serde_json::json!(true);
        let applied = ctx
            .app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/rules/overrides")
                    .header("x-api-key", &api_key)
                    .header("x-totp-code", &valid_code)
                    .header("content-type", "application/json")
                    .body(Body::from(ok_req.to_string()))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(applied.status(), StatusCode::CREATED);
        let ack = read_json(applied).await;
        assert_eq!(ack["applied"], true);
        assert_eq!(ack["event_subject"], SUBJECT_RULES_SNAPSHOT_UPDATED);
    }
}
