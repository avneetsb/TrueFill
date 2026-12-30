//! C16 User Constraints & Anti-Tilt Policy Engine OpenAPI 3.1 routes (`tf-p2-f3-t5`):
//! - `GET /api/v1/policies/active`
//! - `GET /api/v1/policies/runtime-state`
//! - `POST /api/v1/policies/dry-run`
//! - `PUT /api/v1/policies/activate` (TOTP-verified, `250 ms` fail-closed C10 session probe,
//!   `409 ERR_C16_ANTI_TILT_ACTIVE` / `202` schedule, `503` on Postgres outage without NATS emit,
//!   immediate NATS `tf.policy.updated` broadcast on tightening).

use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use app_audit::{AuditStore, NewAuditEntry};
use app_cache::CacheStore;
use app_config::AppConfig;
use app_events::{EventPublisher, publish_event};
use app_http::{
    ERR_DEPENDENCY_UNAVAILABLE, ERR_TOTP_REQUIRED_OR_INVALID, ERR_VALIDATION_FAILED, ErrorBody,
};
use app_notify::dispatcher::{C12Dispatcher, C12Severity, ScrubbedAlert};
use axum::{
    Json,
    extract::{FromRef, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tf_constraints::{
    DecisionRecordSource, EmptyDecisionRecordSource, PolicyRuntimeState, PolicySet,
    RmsBaselinePolicy, is_loosening, run_policy_dry_run,
};
use tf_rules::{C10Calendar, RulesSnapshotHandle};
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// NATS JetStream subject published on immediate active policy updates (`C16 §6.3`).
pub const SUBJECT_POLICY_UPDATED: &str = "tf.policy.updated";
/// Valkey key holding serialized active `PolicySet` (`C16 §6.3`).
pub const CACHE_KEY_POLICY_ACTIVE: &str = "tf:c16:policy:active";
/// RFC 7807 error code returned when Anti-Tilt rejects mid-session loosening (`C16 FR-C16-05`).
pub const ERR_C16_ANTI_TILT_ACTIVE: &str = "ERR_C16_ANTI_TILT_ACTIVE";
/// Minimum operator justification length for policy changes (`C16 §6.3`).
pub const MIN_POLICY_REASON_CHARS: usize = 8;
/// C10 exchange session probe timeout (`250 ms`, failing closed to `OPEN`, `PRE-C16-03`).
pub const C10_SESSION_PROBE_TIMEOUT_MS: u64 = 250;

/// Session-open probe strategy (production queries C10 `RulesSnapshotHandle`; tests may simulate
/// open, closed, or `> 250 ms` timeout fail-closed behavior).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionProbeMode {
    /// Query live C10 `RulesSnapshotHandle::active_session_state(now_ns)`.
    LiveC10,
    /// Force session open (simulating active Indian market hours).
    ForcedOpen,
    /// Force session closed (simulating post-close / weekend maintenance window).
    ForcedClosed,
    /// Simulate slow C10 probe exceeding `250 ms` deadline (must fail closed to `OPEN`).
    SimulatedDelayMs(u64),
}

/// Shared gateway state backing all 4 `/api/v1/policies/*` endpoints.
#[derive(Clone)]
pub struct PoliciesGatewayState {
    /// Gateway configuration (for TOTP key derivation).
    pub config: Arc<AppConfig>,
    /// No-eviction cache store (`tf:c16:policy:active` and TOTP replay protection).
    pub cache: Arc<dyn CacheStore>,
    /// NATS JetStream event publisher (`tf.policy.updated`).
    pub events: Arc<dyn EventPublisher>,
    /// Immutable compliance audit store.
    pub audit: Arc<dyn AuditStore>,
    /// C10 bi-temporal rules snapshot handle.
    pub rules: Arc<RulesSnapshotHandle>,
    /// C12 alert dispatcher for Anti-Tilt rejection alerts.
    pub c12_dispatcher: Arc<C12Dispatcher>,
    /// Active validated `PolicySet`.
    pub active_policy: Arc<RwLock<PolicySet>>,
    /// Optional scheduled next-session `PolicySet`.
    pub scheduled_policy: Arc<RwLock<Option<PolicySet>>>,
    /// Current runtime counter snapshot.
    pub runtime_state: Arc<RwLock<PolicyRuntimeState>>,
    /// Historical C08 decision source (`EmptyDecisionRecordSource` until Phase 3 `m0016` lands).
    pub decision_source: Arc<RwLock<Arc<dyn DecisionRecordSource>>>,
    /// PostgreSQL persistence availability flag (`false` fails closed with `503` and zero NATS emit).
    pub db_available: Arc<AtomicBool>,
    /// Exchange session probe behavior.
    pub session_probe: Arc<RwLock<SessionProbeMode>>,
}

impl PoliciesGatewayState {
    /// Initialize policy state with the default validated v1 Trading Constitution.
    #[must_use]
    pub fn new(
        config: Arc<AppConfig>,
        cache: Arc<dyn CacheStore>,
        events: Arc<dyn EventPublisher>,
        audit: Arc<dyn AuditStore>,
        rules: Arc<RulesSnapshotHandle>,
        c12_dispatcher: Arc<C12Dispatcher>,
    ) -> Self {
        Self {
            config,
            cache,
            events,
            audit,
            rules,
            c12_dispatcher,
            active_policy: Arc::new(RwLock::new(PolicySet::default_constitution())),
            scheduled_policy: Arc::new(RwLock::new(None)),
            runtime_state: Arc::new(RwLock::new(PolicyRuntimeState::default())),
            decision_source: Arc::new(RwLock::new(Arc::new(EmptyDecisionRecordSource))),
            db_available: Arc::new(AtomicBool::new(true)),
            session_probe: Arc::new(RwLock::new(SessionProbeMode::LiveC10)),
        }
    }

    /// Replace the historical decision record source (used by Phase 3 C08 wiring and tests).
    pub fn set_decision_source(&self, source: Arc<dyn DecisionRecordSource>) {
        if let Ok(mut guard) = self.decision_source.write() {
            *guard = source;
        }
    }

    /// Configure the exchange session probe mode (e.g., `ForcedOpen`, `ForcedClosed`, `SimulatedDelayMs`).
    pub fn set_session_probe_mode(&self, mode: SessionProbeMode) {
        if let Ok(mut guard) = self.session_probe.write() {
            *guard = mode;
        }
    }

    /// Toggle simulated/observed PostgreSQL availability (`false` -> `503` with zero NATS emit).
    pub fn set_db_available(&self, available: bool) {
        self.db_available.store(available, Ordering::SeqCst);
    }

    /// Derive the deterministic operator TOTP verifier matching `routes::rules::build_operator_totp`.
    pub fn build_operator_totp(&self) -> Result<Totp, String> {
        let seed_material = self
            .config
            .webhook_signing_secret
            .as_ref()
            .map(|s| s.expose().as_bytes())
            .unwrap_or_else(|| self.config.owner_api_key.expose().as_bytes());
        let key = blake3::keyed_hash(b"TRUEFILL_OPERATOR_TOTP_SEED_V1!!", seed_material);
        let mut secret_bytes = [0u8; 20];
        secret_bytes.copy_from_slice(&key.as_bytes()[..20]);
        TotpBuilder::new()
            .with_algorithm(Algorithm::SHA1)
            .with_digits(6)
            .with_skew(1)
            .with_secret(TotpSecret::new_stack(secret_bytes))
            .build()
            .map_err(|e| format!("totp init failed: {e}"))
    }

    async fn is_market_open_fail_closed(&self) -> bool {
        let mode = self
            .session_probe
            .read()
            .map(|g| *g)
            .unwrap_or(SessionProbeMode::LiveC10);

        let probe_fut = async {
            match mode {
                SessionProbeMode::ForcedOpen => true,
                SessionProbeMode::ForcedClosed => false,
                SessionProbeMode::SimulatedDelayMs(ms) => {
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    false
                }
                SessionProbeMode::LiveC10 => {
                    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
                    let snap = self.rules.load();
                    snap.active_session_state(now_ns).any_live_exchange_active
                }
            }
        };

        // Fail closed (`true` = OPEN) if C10 session lookup exceeds 250 ms (`PRE-C16-03`).
        tokio::time::timeout(
            Duration::from_millis(C10_SESSION_PROBE_TIMEOUT_MS),
            probe_fut,
        )
        .await
        .unwrap_or(true)
    }
}

fn hex_32(bytes: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// OpenAPI schema for `GET /api/v1/policies/active`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ActivePolicyResponseDto {
    /// Active monotonic policy version.
    pub version: u64,
    /// Schema version (`1`).
    pub schema_version: u16,
    /// Anti-Tilt lock status.
    pub anti_tilt_enabled: bool,
    /// Canonical 64-hex BLAKE3 `policy_hash`.
    pub policy_hash_hex: String,
    /// Full serialized `PolicySet` JSON document.
    pub policy: serde_json::Value,
    /// Optional scheduled next-session `PolicySet` JSON document.
    pub scheduled_next_session: Option<serde_json::Value>,
}

/// OpenAPI schema for `GET /api/v1/policies/runtime-state`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PolicyRuntimeStateDto {
    /// Intraday realized loss in paise.
    pub realized_loss_paise: i64,
    /// Intraday MTM loss in paise.
    pub mtm_loss_paise: i64,
    /// Rolling weekly loss in paise.
    pub weekly_loss_paise: i64,
    /// Calendar monthly loss in paise.
    pub monthly_loss_paise: i64,
    /// Peak equity high-watermark in paise.
    pub peak_equity_paise: i64,
    /// Current live equity in paise.
    pub current_equity_paise: i64,
    /// Current trailing drawdown in bps.
    pub trailing_drawdown_bps: u16,
    /// Opening entries recorded today.
    pub entries_today: u16,
    /// Total non-exit orders recorded today.
    pub total_orders_today: u16,
    /// Currently open distinct positions.
    pub open_positions: u16,
    /// Current consecutive closed losing trades.
    pub consec_losses: u8,
    /// Daily cool-off triggers hit.
    pub cooloff_triggers: u8,
    /// Cool-off expiry UTC timestamp in nanoseconds (`0` = inactive).
    pub cooloff_until_ns: i64,
    /// True when locked until end of trading day.
    pub locked_until_eod: bool,
    /// Derived lock state label (`Active`, `CoolOffPaused`, `DailyLocked`, `WeeklyLocked`, `MonthlyLocked`).
    pub lock_state: String,
}

/// OpenAPI schema for `POST /api/v1/policies/dry-run`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PolicyDryRunRequestDto {
    /// Candidate `PolicySet` v1 JSON object.
    pub candidate: serde_json::Value,
    /// Historical lookback horizon in trading days (`[1..=365]`, defaults to `30`).
    #[serde(default = "default_dry_run_lookback_days")]
    pub lookback_days: u16,
}

fn default_dry_run_lookback_days() -> u16 {
    30
}

/// Single Anti-Tilt loosening violation DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LooseningViolationDto {
    /// Scope label.
    pub scope: String,
    /// Field path.
    pub field_path: String,
    /// Prior stricter value.
    pub old_value: String,
    /// Candidate looser value.
    pub new_value: String,
}

/// Anti-Tilt loosening report DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LooseningReportDto {
    /// True if candidate relaxes any field relative to active policy.
    pub is_loosening: bool,
    /// Exhaustive list of loosening violations.
    pub violations: Vec<LooseningViolationDto>,
}

/// Shadowed child-override warning DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ShadowedRuleWarningDto {
    /// Child scope label.
    pub scope: String,
    /// Field path.
    pub field_path: String,
    /// Declared value in child scope.
    pub declared_value: String,
    /// Effective value imposed by `global`.
    pub effective_value: String,
    /// Shadowing parent layer.
    pub shadowed_by: String,
}

/// Impacted historical decision summary DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ImpactedDecisionDto {
    /// Decision identifier.
    pub decision_id: String,
    /// Instrument label.
    pub instrument: String,
    /// Baseline outcome.
    pub old_outcome: String,
    /// Candidate outcome.
    pub new_outcome: String,
    /// Realized PnL in paise.
    pub realized_pnl_paise: i64,
}

/// OpenAPI schema for `POST /api/v1/policies/dry-run` response.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PolicyDryRunReportDto {
    /// Unique dry-run report UUIDv7.
    pub dry_run_id: String,
    /// Active baseline policy version.
    pub baseline_version: u64,
    /// Candidate policy version.
    pub candidate_version: u64,
    /// Lookback horizon in trading days.
    pub lookback_days: u16,
    /// Executed historical trades analyzed.
    pub executed_trades_analyzed: u32,
    /// Skipped historical signals analyzed.
    pub skipped_signals_analyzed: u32,
    /// Executed trades newly blocked under candidate.
    pub trades_newly_blocked: u32,
    /// Executed trades newly clamped under candidate.
    pub trades_newly_clamped: u32,
    /// Executed trades newly routed to Action Center.
    pub trades_newly_queued_approval: u32,
    /// Skipped signals newly allowed under candidate.
    pub skipped_signals_newly_allowed: u32,
    /// Exact projected net PnL delta in paise.
    pub projected_net_pnl_delta_paise: i64,
    /// Anti-Tilt loosening comparison report.
    pub loosening_report: LooseningReportDto,
    /// Shadowed override diagnostics.
    pub shadowed_warnings: Vec<ShadowedRuleWarningDto>,
    /// Up to 25 top impacted historical decisions.
    pub top_impacted_decisions: Vec<ImpactedDecisionDto>,
}

/// Request body for `PUT /api/v1/policies/activate`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ActivatePolicyRequestDto {
    /// Candidate `PolicySet` v1 JSON object.
    pub candidate: serde_json::Value,
    /// Mandatory operator reason (`>= 8` non-whitespace characters).
    pub reason: String,
    /// Optional 6-digit authenticator code (fallback if `X-TOTP-Code` header is omitted).
    #[serde(default)]
    pub totp_code: Option<String>,
    /// When `true` and Anti-Tilt blocks mid-session loosening, schedule for next session (`202 Accepted`).
    #[serde(default)]
    pub schedule_if_anti_tilt: bool,
}

/// Response body returned on `200 OK` (applied) or `202 Accepted` (scheduled next session).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ActivatePolicyAckDto {
    /// Outcome (`APPLIED_IMMEDIATE` or `SCHEDULED`).
    pub outcome: String,
    /// Candidate policy version.
    pub version: u64,
    /// Canonical 64-hex BLAKE3 `policy_hash`.
    pub policy_hash_hex: String,
    /// True when `tf.policy.updated` was broadcast immediately over NATS.
    pub nats_broadcast: bool,
    /// Loosening comparison report.
    pub loosening_report: LooseningReportDto,
    /// Shadowed override warnings.
    pub shadowed_warnings: Vec<ShadowedRuleWarningDto>,
}

async fn verify_policy_totp(
    pol: &PoliciesGatewayState,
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
            "missing 6-digit phone code (X-TOTP-Code header or totp_code field)",
            None,
        )
        .with_instance(instance)
        .into_response());
    };

    let format_ok = code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit());
    let totp = pol.build_operator_totp().map_err(|e| {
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
    if !format_ok || totp.check(code, now_sec).is_none() {
        return Err(ErrorBody::new(
            StatusCode::FORBIDDEN,
            ERR_TOTP_REQUIRED_OR_INVALID,
            "invalid or expired 6-digit phone code",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    // Single-use replay check within the active 30 s step.
    let step = now_sec / 30;
    let replay_key = format!("tf:auth:totp:policy:used:{step}:{code}");
    let claimed = pol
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

/// Build the generic C16 Policies OpenAPI sub-router shared by `api-gateway` binary and integration tests.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    PoliciesGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_active_policy))
        .routes(routes!(get_policy_runtime_state))
        .routes(routes!(dry_run_policy))
        .routes(routes!(activate_policy))
}

/// Handle `GET /api/v1/policies/active` returning the active `PolicySet` and scheduled version.
#[utoipa::path(
    get,
    path = "/api/v1/policies/active",
    responses(
        (status = 200, description = "Active C16 PolicySet and optional scheduled next-session version", body = ActivePolicyResponseDto)
    )
)]
pub async fn get_active_policy(
    State(pol): State<PoliciesGatewayState>,
) -> Result<Json<ActivePolicyResponseDto>, Response> {
    let active = pol
        .active_policy
        .read()
        .map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "active policy lock poisoned",
                None,
            )
            .into_response()
        })?
        .clone();
    let scheduled = pol
        .scheduled_policy
        .read()
        .ok()
        .and_then(|g| g.clone())
        .and_then(|p| serde_json::to_value(p).ok());
    let policy_json = serde_json::to_value(&active).unwrap_or(serde_json::Value::Null);

    Ok(Json(ActivePolicyResponseDto {
        version: active.version,
        schema_version: active.schema_version,
        anti_tilt_enabled: active.anti_tilt_enabled,
        policy_hash_hex: hex_32(&active.policy_hash),
        policy: policy_json,
        scheduled_next_session: scheduled,
    }))
}

/// Handle `GET /api/v1/policies/runtime-state` returning live intraday/weekly/monthly counters.
#[utoipa::path(
    get,
    path = "/api/v1/policies/runtime-state",
    responses(
        (status = 200, description = "Live intraday/weekly/monthly C16 policy counters and lock state", body = PolicyRuntimeStateDto)
    )
)]
pub async fn get_policy_runtime_state(
    State(pol): State<PoliciesGatewayState>,
) -> Result<Json<PolicyRuntimeStateDto>, Response> {
    let active = pol
        .active_policy
        .read()
        .map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "active policy lock poisoned",
                None,
            )
            .into_response()
        })?
        .clone();
    let st = pol
        .runtime_state
        .read()
        .map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "runtime state lock poisoned",
                None,
            )
            .into_response()
        })?
        .clone();
    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let lock_state = format!("{:?}", st.lock_state(&active.global.risk, now_ns));

    Ok(Json(PolicyRuntimeStateDto {
        realized_loss_paise: st.realized_loss_paise.0,
        mtm_loss_paise: st.mtm_loss_paise.0,
        weekly_loss_paise: st.weekly_loss_paise.0,
        monthly_loss_paise: st.monthly_loss_paise.0,
        peak_equity_paise: st.peak_equity_paise.0,
        current_equity_paise: st.current_equity_paise.0,
        trailing_drawdown_bps: st.trailing_drawdown_bps(),
        entries_today: st.entries_today,
        total_orders_today: st.total_orders_today,
        open_positions: st.open_positions,
        consec_losses: st.consec_losses,
        cooloff_triggers: st.cooloff_triggers,
        cooloff_until_ns: st.cooloff_until_ns,
        locked_until_eod: st.locked_until_eod,
        lock_state,
    }))
}

/// Handle `POST /api/v1/policies/dry-run` simulating a candidate `PolicySet` over `[1..=365]` days.
#[utoipa::path(
    post,
    path = "/api/v1/policies/dry-run",
    request_body = PolicyDryRunRequestDto,
    responses(
        (status = 200, description = "Historical dry-run simulation diff report", body = PolicyDryRunReportDto),
        (status = 400, description = "Invalid candidate policy or lookback_days outside [1..=365]", body = ErrorBody)
    )
)]
pub async fn dry_run_policy(
    State(pol): State<PoliciesGatewayState>,
    Json(req): Json<PolicyDryRunRequestDto>,
) -> Result<Json<PolicyDryRunReportDto>, Response> {
    let instance = "/api/v1/policies/dry-run";
    let candidate: PolicySet = serde_json::from_value(req.candidate).map_err(|e| {
        ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid candidate PolicySet JSON: {e}"),
            None,
        )
        .with_instance(instance)
        .into_response()
    })?;
    let active = pol
        .active_policy
        .read()
        .map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "active policy lock poisoned",
                None,
            )
            .into_response()
        })?
        .clone();
    let source = pol
        .decision_source
        .read()
        .map(|g| Arc::clone(&*g))
        .unwrap_or_else(|_| Arc::new(EmptyDecisionRecordSource));

    let rep = run_policy_dry_run(
        &active,
        &candidate,
        &RmsBaselinePolicy::default(),
        req.lookback_days,
        source.as_ref(),
    )
    .map_err(|e| {
        ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            e.to_string(),
            None,
        )
        .with_instance(instance)
        .into_response()
    })?;

    Ok(Json(PolicyDryRunReportDto {
        dry_run_id: Uuid::now_v7().to_string(),
        baseline_version: rep.baseline_version,
        candidate_version: rep.candidate_version,
        lookback_days: rep.lookback_days,
        executed_trades_analyzed: rep.executed_trades_analyzed,
        skipped_signals_analyzed: rep.skipped_signals_analyzed,
        trades_newly_blocked: rep.trades_newly_blocked,
        trades_newly_clamped: rep.trades_newly_clamped,
        trades_newly_queued_approval: rep.trades_newly_queued_approval,
        skipped_signals_newly_allowed: rep.skipped_signals_newly_allowed,
        projected_net_pnl_delta_paise: rep.projected_net_pnl_delta_paise.0,
        loosening_report: LooseningReportDto {
            is_loosening: rep.loosening_report.is_loosening,
            violations: rep
                .loosening_report
                .violations
                .into_iter()
                .map(|v| LooseningViolationDto {
                    scope: v.scope,
                    field_path: v.field_path,
                    old_value: v.old_value,
                    new_value: v.new_value,
                })
                .collect(),
        },
        shadowed_warnings: rep
            .shadowed_warnings
            .into_iter()
            .map(|w| ShadowedRuleWarningDto {
                scope: w.scope,
                field_path: w.field_path,
                declared_value: w.declared_value,
                effective_value: w.effective_value,
                shadowed_by: w.shadowed_by,
            })
            .collect(),
        top_impacted_decisions: rep
            .top_impacted_decisions
            .into_iter()
            .map(|d| ImpactedDecisionDto {
                decision_id: d.decision_id,
                instrument: d.instrument,
                old_outcome: d.old_outcome,
                new_outcome: d.new_outcome,
                realized_pnl_paise: d.realized_pnl_paise.0,
            })
            .collect(),
    }))
}

/// Handle `PUT /api/v1/policies/activate` enforcing TOTP, `250 ms` fail-closed C10 session check,
/// Anti-Tilt `409`/`202`, Postgres `503` fail-closed, and immediate NATS `tf.policy.updated` emit.
#[utoipa::path(
    put,
    path = "/api/v1/policies/activate",
    request_body = ActivatePolicyRequestDto,
    responses(
        (status = 200, description = "Policy activated immediately and broadcast on tf.policy.updated", body = ActivatePolicyAckDto),
        (status = 202, description = "Loosening scheduled for next trading session under Anti-Tilt", body = ActivatePolicyAckDto),
        (status = 400, description = "Invalid candidate policy or reason shorter than 8 chars", body = ErrorBody),
        (status = 401, description = "Missing 6-digit phone code", body = ErrorBody),
        (status = 403, description = "Invalid or replayed 6-digit phone code", body = ErrorBody),
        (status = 409, description = "Anti-Tilt rejected mid-session policy loosening (ERR_C16_ANTI_TILT_ACTIVE)", body = ErrorBody),
        (status = 503, description = "PostgreSQL unavailable — fail-closed without emitting tf.policy.updated", body = ErrorBody)
    )
)]
pub async fn activate_policy(
    State(pol): State<PoliciesGatewayState>,
    headers: HeaderMap,
    Json(req): Json<ActivatePolicyRequestDto>,
) -> Result<(StatusCode, Json<ActivatePolicyAckDto>), Response> {
    let instance = "/api/v1/policies/activate";

    verify_policy_totp(&pol, &headers, req.totp_code.as_deref(), instance).await?;

    if req.reason.trim().len() < MIN_POLICY_REASON_CHARS {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("reason must be at least {MIN_POLICY_REASON_CHARS} non-whitespace characters"),
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    let candidate: PolicySet = serde_json::from_value(req.candidate).map_err(|e| {
        ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid candidate PolicySet JSON: {e}"),
            None,
        )
        .with_instance(instance)
        .into_response()
    })?;

    let shadowed = candidate.validate().map_err(|e| {
        ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            e.to_string(),
            None,
        )
        .with_instance(instance)
        .into_response()
    })?;

    // Fail closed with HTTP 503 on Postgres outage WITHOUT emitting `tf.policy.updated` (`RACE-16`).
    if !pol.db_available.load(Ordering::SeqCst) {
        return Err(ErrorBody::new(
            StatusCode::SERVICE_UNAVAILABLE,
            ERR_DEPENDENCY_UNAVAILABLE,
            "PostgreSQL unavailable: policy edit rejected fail-closed; active in-memory table unchanged",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    let active = pol
        .active_policy
        .read()
        .map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "active policy lock poisoned",
                None,
            )
            .into_response()
        })?
        .clone();

    let loosening = is_loosening(&active, &candidate);
    let market_open = pol.is_market_open_fail_closed().await;
    let hash_hex = hex_32(&candidate.policy_hash);

    let loosening_dto = LooseningReportDto {
        is_loosening: loosening.is_loosening,
        violations: loosening
            .violations
            .iter()
            .map(|v| LooseningViolationDto {
                scope: v.scope.clone(),
                field_path: v.field_path.clone(),
                old_value: v.old_value.clone(),
                new_value: v.new_value.clone(),
            })
            .collect(),
    };
    let shadowed_dto: Vec<ShadowedRuleWarningDto> = shadowed
        .into_iter()
        .map(|w| ShadowedRuleWarningDto {
            scope: w.scope,
            field_path: w.field_path,
            declared_value: w.declared_value,
            effective_value: w.effective_value,
            shadowed_by: w.shadowed_by,
        })
        .collect();

    if active.anti_tilt_enabled && market_open && loosening.is_loosening {
        if req.schedule_if_anti_tilt {
            if let Ok(mut guard) = pol.scheduled_policy.write() {
                *guard = Some(candidate.clone());
            }
            let _ = pol
                .audit
                .append_audit(NewAuditEntry {
                    actor: "owner".to_string(),
                    action: "policy.scheduled_next_session".to_string(),
                    entity_type: "user_policy".to_string(),
                    entity_id: candidate.version.to_string(),
                    payload: serde_json::json!({
                        "outcome": "SCHEDULED",
                        "reason": req.reason,
                        "policy_hash_hex": hash_hex,
                        "market_open_at_req": true,
                        "violations": loosening.violations.len(),
                    }),
                })
                .await;
            return Ok((
                StatusCode::ACCEPTED,
                Json(ActivatePolicyAckDto {
                    outcome: "SCHEDULED".to_string(),
                    version: candidate.version,
                    policy_hash_hex: hash_hex,
                    nats_broadcast: false,
                    loosening_report: loosening_dto,
                    shadowed_warnings: shadowed_dto,
                }),
            ));
        }

        let _ = pol
            .audit
            .append_audit(NewAuditEntry {
                actor: "owner".to_string(),
                action: "policy.rejected_anti_tilt".to_string(),
                entity_type: "user_policy".to_string(),
                entity_id: candidate.version.to_string(),
                payload: serde_json::json!({
                    "outcome": "REJECTED_ANTI_TILT",
                    "reason": req.reason,
                    "policy_hash_hex": hash_hex,
                    "violations": loosening.violations.len(),
                }),
            })
            .await;

        let alert = ScrubbedAlert::from_raw(
            "C16_ANTI_TILT_REJECTED",
            "C16_POLICY",
            C12Severity::P1,
            Some(format!("c12:anti_tilt:v{}", candidate.version)),
            false,
            "Mid-Session Risk Loosening Blocked by Anti-Tilt",
            &format!(
                "Rejected {} loosening field(s) while market session is active (or C10 probe timed out).",
                loosening.violations.len()
            ),
        );
        let _ = pol.c12_dispatcher.dispatch(alert, false).await;

        return Err(ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_C16_ANTI_TILT_ACTIVE,
            format!(
                "Anti-Tilt Lock blocked mid-session loosening ({} violation(s)); tighten immediately or schedule for next session",
                loosening.violations.len()
            ),
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    // Immediate activation (tightening or off-hours): swap in-memory, cache in Valkey, audit,
    // and publish `tf.policy.updated` over NATS immediately!
    if let Ok(mut guard) = pol.active_policy.write() {
        *guard = candidate.clone();
    }
    if let Ok(raw_json) = serde_json::to_string(&candidate) {
        let _ = pol
            .cache
            .set_raw(CACHE_KEY_POLICY_ACTIVE, &raw_json, 86_400)
            .await;
    }
    let _ = pol
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "policy.activated".to_string(),
            entity_type: "user_policy".to_string(),
            entity_id: candidate.version.to_string(),
            payload: serde_json::json!({
                "outcome": "APPLIED_IMMEDIATE",
                "reason": req.reason,
                "policy_hash_hex": hash_hex,
                "is_loosening": loosening.is_loosening,
                "market_open_at_req": market_open,
            }),
        })
        .await;

    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let _ = publish_event(
        pol.events.as_ref(),
        SUBJECT_POLICY_UPDATED,
        Uuid::now_v7(),
        &serde_json::json!({
            "version": candidate.version,
            "policy_hash": hash_hex,
            "effective_from_ns": now_ns,
            "is_tightening": !loosening.is_loosening,
        }),
    )
    .await;

    Ok((
        StatusCode::OK,
        Json(ActivatePolicyAckDto {
            outcome: "APPLIED_IMMEDIATE".to_string(),
            version: candidate.version,
            policy_hash_hex: hash_hex,
            nats_broadcast: true,
            loosening_report: loosening_dto,
            shadowed_warnings: shadowed_dto,
        }),
    ))
}
