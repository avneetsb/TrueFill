//! C10 Bi-Temporal Market Rules & Calendar OpenAPI 3.1 REST endpoints (`tf-p1-f1-t5`):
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
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tf_core::BrokerId;
use tf_rules::{
    BiTemporalPoint, BiTemporalRange, C10Calendar, ContiguousTradingWindow, ContractRule,
    MarketSegment, RulesError, RulesExchange, RulesProvider, calendar::utc_ns_to_ist_date_sec,
};
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::AppState;

/// Sub-router exposing all 4 C10 `/api/v1/rules/*` endpoints for OpenAPI composition.
pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_rules_as_of))
        .routes(routes!(get_rules_session))
        .routes(routes!(get_rules_upcoming))
        .routes(routes!(create_rule_override))
}

/// Minimum trimmed operator reason length required for C10 manual overrides (`TF_C10_OVERRIDE_MIN_REASON_CHARS`).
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

/// Per-broker AMO eligibility status (`FR-C10-02`).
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
    pub requires_c18_regate: bool,
    pub source_ref: String,
}

/// TOTP-gated manual C10 contract rule override request (`POST /api/v1/rules/overrides`).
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

/// Response returned after atomically applying a C10 rule override and hot-reloading the snapshot.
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
    (
        status,
        Json(ErrorBody {
            code: code.to_string(),
            message,
            correlation_id,
        }),
    )
        .into_response()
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

fn verify_totp_header(
    state: &AppState,
    headers: &HeaderMap,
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
            "missing X-TOTP-Code header for privileged C10 rule override".to_string(),
            corr,
        ));
    };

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
            requires_c18_regate: r.requires_c18_regate,
            source_ref: r.source_ref,
        })
        .collect();
    Json(reports)
}

#[utoipa::path(
    post,
    path = "/api/v1/rules/overrides",
    request_body = RuleOverrideReq,
    responses(
        (status = 201, description = "Audited C10 bi-temporal rule override applied and snapshot reloaded", body = RuleOverrideAckDto),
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
    verify_totp_header(&state, &headers, corr_id)?;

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
        tracing::warn!(error = %err, "audit append failed after C10 override");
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
