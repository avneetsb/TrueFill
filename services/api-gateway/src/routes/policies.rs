//! User Constraints & Anti-Tilt Policy Engine OpenAPI 3.1 routes (`tf-p2-f3-t5`):
//! - `GET /api/v1/policies/active`
//! - `GET /api/v1/policies/runtime-state`
//! - `POST /api/v1/policies/dry-run`
//! - `PUT /api/v1/policies/activate` (TOTP-verified, `250 ms` fail-closed market rules session probe,
//!   `409 ERR_POLICY_ANTI_TILT_ACTIVE` / `202` schedule, `503` on Postgres outage without NATS emit,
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
use app_notify::dispatcher::{AlertDispatcher, AlertSeverity, ScrubbedAlert};
use app_pools::DbPool;
use app_pools::sea_orm::{ConnectionTrait, DbBackend, Statement, TransactionTrait, Value};
use axum::{
    Json,
    extract::{FromRef, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tf_constraints::{
    DecisionRecordSource, EmptyDecisionRecordSource, PolicyRuntimeState, PolicySet,
    RmsBaselinePolicy, is_loosening, run_policy_dry_run,
};
use tf_rules::{RulesCalendar, RulesSnapshotHandle};
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// NATS JetStream subject published on immediate active policy updates.
pub const SUBJECT_POLICY_UPDATED: &str = "tf.policy.updated";
/// Valkey key holding serialized active `PolicySet`.
pub const CACHE_KEY_POLICY_ACTIVE: &str = "tf:policy:active";
/// RFC 7807 error code returned when Anti-Tilt rejects mid-session loosening (`policy engine).
pub const ERR_POLICY_ANTI_TILT_ACTIVE: &str = "ERR_POLICY_ANTI_TILT_ACTIVE";
/// RFC 7807 error code returned when loosening is attempted during an active loss cooldown.
pub const ERR_POLICY_COOLDOWN_ACTIVE: &str = "ERR_POLICY_COOLDOWN_ACTIVE";
/// Minimum operator justification length for policy changes.
pub const MIN_POLICY_REASON_CHARS: usize = 8;
/// Market rules exchange session probe timeout (`250 ms`, failing closed to `OPEN`).
pub const RULES_SESSION_PROBE_TIMEOUT_MS: u64 = 250;

/// Session-open probe strategy (production queries Market Rules `RulesSnapshotHandle`; tests may simulate
/// open, closed, or `> 250 ms` timeout fail-closed behavior).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionProbeMode {
    /// Query live Market Rules `RulesSnapshotHandle::active_session_state(now_ns)`.
    LiveRules,
    /// Force session open (simulating active Indian market hours).
    ForcedOpen,
    /// Force session closed (simulating post-close / weekend maintenance window).
    ForcedClosed,
    /// Simulate slow market rules probe exceeding `250 ms` deadline (must fail closed to `OPEN`).
    SimulatedDelayMs(u64),
}

/// Shared gateway state backing all `/api/v1/policies/*` endpoints.
#[derive(Clone)]
pub struct PoliciesGatewayState {
    /// Gateway configuration (for TOTP key derivation fallback when no auth owner is enrolled).
    pub config: Arc<AppConfig>,
    /// No-eviction cache store (`tf:policy:active` and TOTP replay protection).
    pub cache: Arc<dyn CacheStore>,
    /// NATS JetStream event publisher (`tf.policy.updated`).
    pub events: Arc<dyn EventPublisher>,
    /// Immutable compliance audit store.
    pub audit: Arc<dyn AuditStore>,
    /// bi-temporal rules snapshot handle.
    pub rules: Arc<RulesSnapshotHandle>,
    /// alert dispatcher for Anti-Tilt rejection alerts.
    pub alert_dispatcher: Arc<AlertDispatcher>,
    /// Active validated `PolicySet`.
    pub active_policy: Arc<RwLock<PolicySet>>,
    /// Optional scheduled next-session `PolicySet`.
    pub scheduled_policy: Arc<RwLock<Option<PolicySet>>>,
    /// Current runtime counter snapshot.
    pub runtime_state: Arc<RwLock<PolicyRuntimeState>>,
    /// Historical decision ledger decision source (`EmptyDecisionRecordSource` until Phase 3 `m0016` lands).
    pub decision_source: Arc<RwLock<Arc<dyn DecisionRecordSource>>>,
    /// Append-only change log mirror (`policy_change_log` hydrated from PostgreSQL).
    pub change_history: Arc<RwLock<Vec<PolicyChangeLogDto>>>,
    /// Optional PostgreSQL pool for persistent `user_policies` / `policy_change_log`.
    pub db: Option<DbPool>,
    /// Optional auth gateway state for unified enrolled-owner step-up TOTP verification.
    pub auth_gateway: Option<crate::auth::AuthGatewayState>,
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
        alert_dispatcher: Arc<AlertDispatcher>,
    ) -> Self {
        Self {
            config,
            cache,
            events,
            audit,
            rules,
            alert_dispatcher,
            active_policy: Arc::new(RwLock::new(PolicySet::default_constitution())),
            scheduled_policy: Arc::new(RwLock::new(None)),
            runtime_state: Arc::new(RwLock::new(PolicyRuntimeState::default())),
            decision_source: Arc::new(RwLock::new(Arc::new(EmptyDecisionRecordSource))),
            change_history: Arc::new(RwLock::new(Vec::new())),
            db: None,
            auth_gateway: None,
            db_available: Arc::new(AtomicBool::new(true)),
            session_probe: Arc::new(RwLock::new(SessionProbeMode::LiveRules)),
        }
    }

    /// Attach a PostgreSQL [`DbPool`] for persistent `user_policies` & `policy_change_log`.
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(db);
        self
    }

    /// Attach [`crate::auth::AuthGatewayState`] so enrolled operators verify real authenticator codes.
    #[must_use]
    pub fn with_auth_gateway(mut self, auth: crate::auth::AuthGatewayState) -> Self {
        self.auth_gateway = Some(auth);
        self
    }

    /// Hydrate active policy, scheduled policy, runtime counters, and change log from PostgreSQL.
    /// Seeds `PolicySet::default_constitution()` as `version = 1` when `user_policies` is empty.
    pub async fn hydrate_from_db(&self) -> Result<(), String> {
        let Some(db) = self.db.as_ref() else {
            return Ok(());
        };
        let conn = db.conn();

        // 1. Load active policy (or seed v1 default constitution).
        let active_row = conn
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT version, policy_json FROM user_policies WHERE status = 'ACTIVE' ORDER BY version DESC LIMIT 1",
                [],
            ))
            .await
            .map_err(|e| format!("failed to query active user_policies: {e}"))?;

        if let Some(row) = active_row {
            if let Ok(json_val) = row.try_get::<serde_json::Value>("", "policy_json")
                && let Ok(parsed) = serde_json::from_value::<PolicySet>(json_val)
                && let Ok(mut guard) = self.active_policy.write()
            {
                *guard = parsed;
            }
        } else {
            let seed = PolicySet::default_constitution();
            let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
            let policy_json = serde_json::to_value(&seed)
                .map_err(|e| format!("failed to serialize default policy: {e}"))?;
            conn.execute_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "INSERT INTO user_policies (version, schema_version, status, anti_tilt_enabled, policy_json, policy_hash, effective_from_ns, created_by) \
                 VALUES ($1, $2, 'ACTIVE', $3, $4, $5, $6, 'system') \
                 ON CONFLICT (version) DO NOTHING",
                [
                    Value::from(seed.version as i64),
                    Value::from(seed.schema_version as i16),
                    Value::from(seed.anti_tilt_enabled),
                    Value::from(policy_json),
                    Value::from(seed.policy_hash.to_vec()),
                    Value::from(now_ns),
                ],
            ))
            .await
            .map_err(|e| format!("failed to seed default user_policies: {e}"))?;
            if let Ok(mut guard) = self.active_policy.write() {
                *guard = seed;
            }
        }

        // 2. Load optional scheduled next-session policy.
        if let Ok(Some(row)) = conn
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT policy_json FROM user_policies WHERE status = 'SCHEDULED_NEXT_SESSION' ORDER BY version DESC LIMIT 1",
                [],
            ))
            .await
            && let Ok(json_val) = row.try_get::<serde_json::Value>("", "policy_json")
            && let Ok(parsed) = serde_json::from_value::<PolicySet>(json_val)
            && let Ok(mut guard) = self.scheduled_policy.write()
        {
            *guard = Some(parsed);
        }

        // 3. Load latest global runtime state if present.
        if let Ok(Some(row)) = conn
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT realized_loss_paise, mtm_loss_paise, weekly_loss_paise, monthly_loss_paise, \
                        peak_equity_paise, entries_today, total_orders_today, consec_losses, \
                        cooloff_triggers, cooloff_until_ns, locked_until_eod \
                 FROM policy_runtime_state \
                 WHERE scope_type = 'GLOBAL' AND scope_id = 'GLOBAL' \
                 ORDER BY trading_date DESC LIMIT 1",
                [],
            ))
            .await
            && let Ok(mut st) = self.runtime_state.write()
        {
            if let Ok(v) = row.try_get::<i64>("", "realized_loss_paise") {
                st.realized_loss_paise = tf_core::Paise(v);
            }
            if let Ok(v) = row.try_get::<i64>("", "mtm_loss_paise") {
                st.mtm_loss_paise = tf_core::Paise(v);
            }
            if let Ok(v) = row.try_get::<i64>("", "weekly_loss_paise") {
                st.weekly_loss_paise = tf_core::Paise(v);
            }
            if let Ok(v) = row.try_get::<i64>("", "monthly_loss_paise") {
                st.monthly_loss_paise = tf_core::Paise(v);
            }
            if let Ok(v) = row.try_get::<i64>("", "peak_equity_paise") {
                st.peak_equity_paise = tf_core::Paise(v);
            }
            if let Ok(v) = row.try_get::<i32>("", "entries_today") {
                st.entries_today = u16::try_from(v.max(0)).unwrap_or(0);
            }
            if let Ok(v) = row.try_get::<i32>("", "total_orders_today") {
                st.total_orders_today = u16::try_from(v.max(0)).unwrap_or(0);
            }
            if let Ok(v) = row.try_get::<i16>("", "consec_losses") {
                st.consec_losses = u8::try_from(v.max(0)).unwrap_or(0);
            }
            if let Ok(v) = row.try_get::<i16>("", "cooloff_triggers") {
                st.cooloff_triggers = u8::try_from(v.max(0)).unwrap_or(0);
            }
            if let Ok(v) = row.try_get::<i64>("", "cooloff_until_ns") {
                st.cooloff_until_ns = v;
            }
            if let Ok(v) = row.try_get::<bool>("", "locked_until_eod") {
                st.locked_until_eod = v;
            }
        }

        // 4. Load recent change log rows.
        if let Ok(rows) = conn
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT change_id, from_version, to_version, is_loosening, violations_json, \
                        reason, market_open_at_req, outcome, approved_by, totp_verified, created_at \
                 FROM policy_change_log \
                 ORDER BY created_at DESC LIMIT 200",
                [],
            ))
            .await
        {
            let mut items = Vec::with_capacity(rows.len());
            for row in rows {
                let change_id = row
                    .try_get::<Uuid>("", "change_id")
                    .map(|u| u.to_string())
                    .unwrap_or_default();
                let from_version = row
                    .try_get::<Option<i64>>("", "from_version")
                    .ok()
                    .flatten()
                    .map(|v| v.max(0) as u64);
                let to_version = row
                    .try_get::<i64>("", "to_version")
                    .map(|v| v.max(0) as u64)
                    .unwrap_or(1);
                let is_loosening_flag = row.try_get::<bool>("", "is_loosening").unwrap_or(false);
                let violations_json = row
                    .try_get::<serde_json::Value>("", "violations_json")
                    .unwrap_or_else(|_| serde_json::json!([]));
                let violations_count = violations_json.as_array().map_or(0, Vec::len);
                let reason = row.try_get::<String>("", "reason").unwrap_or_default();
                let market_open_at_req = row
                    .try_get::<bool>("", "market_open_at_req")
                    .unwrap_or(false);
                let outcome = row.try_get::<String>("", "outcome").unwrap_or_default();
                let approved_by = row
                    .try_get::<String>("", "approved_by")
                    .unwrap_or_else(|_| "owner".to_string());
                let totp_verified = row.try_get::<bool>("", "totp_verified").unwrap_or(false);
                let created_at = row
                    .try_get::<DateTime<Utc>>("", "created_at")
                    .map(|dt| dt.to_rfc3339())
                    .unwrap_or_else(|_| Utc::now().to_rfc3339());
                items.push(PolicyChangeLogDto {
                    change_id,
                    from_version,
                    to_version,
                    is_loosening: is_loosening_flag,
                    violations_count,
                    reason,
                    market_open_at_req,
                    outcome,
                    approved_by,
                    totp_verified,
                    created_at,
                });
            }
            if let Ok(mut guard) = self.change_history.write() {
                *guard = items;
            }
        }

        Ok(())
    }

    /// Replace the historical decision record source (used by Phase 3 decision ledger wiring and tests).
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
            .unwrap_or(SessionProbeMode::LiveRules);

        let probe_fut = async {
            match mode {
                SessionProbeMode::ForcedOpen => true,
                SessionProbeMode::ForcedClosed => false,
                SessionProbeMode::SimulatedDelayMs(ms) => {
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    false
                }
                SessionProbeMode::LiveRules => {
                    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
                    let snap = self.rules.load();
                    snap.active_session_state(now_ns).any_live_exchange_active
                }
            }
        };

        // Fail closed (`true` = OPEN) if market rules session lookup exceeds 250 ms.
        tokio::time::timeout(
            Duration::from_millis(RULES_SESSION_PROBE_TIMEOUT_MS),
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
    #[schema(value_type = Object)]
    pub candidate: PolicySet,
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
    #[schema(value_type = Object)]
    pub candidate: PolicySet,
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

/// One immutable audit record from `policy_change_log` (`GET /api/v1/policies/history`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PolicyChangeLogDto {
    /// Change record UUID.
    pub change_id: String,
    /// Previous policy version.
    pub from_version: Option<u64>,
    /// Target policy version.
    pub to_version: u64,
    /// True when this change relaxed one or more safety caps.
    pub is_loosening: bool,
    /// Number of fields loosened.
    pub violations_count: usize,
    /// Operator audit reason.
    pub reason: String,
    /// True when market session was open (or probe timed out fail-closed).
    pub market_open_at_req: bool,
    /// Outcome (`APPLIED_IMMEDIATE`, `SCHEDULED`, `REJECTED_ANTI_TILT`).
    pub outcome: String,
    /// Actor who submitted the change.
    pub approved_by: String,
    /// True iff a 6-digit phone code was verified.
    pub totp_verified: bool,
    /// Creation timestamp (RFC 3339 UTC).
    pub created_at: String,
}

/// Response payload for `GET /api/v1/policies/history`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PolicyHistoryRespDto {
    /// Recent change log entries (newest first).
    pub items: Vec<PolicyChangeLogDto>,
    /// Total returned entries.
    pub total: usize,
}

/// Query params for `GET /api/v1/policies/history`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct PolicyHistoryQuery {
    /// Maximum entries to return (`1..=200`, default `50`).
    pub limit: Option<usize>,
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
    if !format_ok {
        return Err(ErrorBody::new(
            StatusCode::FORBIDDEN,
            ERR_TOTP_REQUIRED_OR_INVALID,
            "invalid 6-digit phone code format",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    // Prefer enrolled auth owner Authenticator App code when available.
    if let Some(auth) = pol.auth_gateway.as_ref()
        && auth.has_enrolled_owner()
    {
        if let Err(msg) = auth.verify_step_up_code_persisted(code).await {
            auth.sessions
                .record_event_persisted(app_auth::session_store::AuthSecurityAudit {
                    event_type: "STEP_UP_TOTP_FAILED".to_string(),
                    operator_id: None,
                    ip_addr: "internal".to_string(),
                    detail_redacted: format!("path={instance}"),
                    created_at: Utc::now(),
                })
                .await;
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

/// Build the generic Policies OpenAPI sub-router shared by `api-gateway` binary and integration tests.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    PoliciesGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_active_policy))
        .routes(routes!(get_policy_runtime_state))
        .routes(routes!(get_policy_history))
        .routes(routes!(dry_run_policy))
        .routes(routes!(activate_policy))
}

/// Handle `GET /api/v1/policies/history` returning recent append-only policy change log entries.
#[utoipa::path(
    get,
    path = "/api/v1/policies/history",
    params(PolicyHistoryQuery),
    responses(
        (status = 200, description = "Append-only policy change log entries (newest first)", body = PolicyHistoryRespDto)
    )
)]
pub async fn get_policy_history(
    State(pol): State<PoliciesGatewayState>,
    Query(query): Query<PolicyHistoryQuery>,
) -> Json<PolicyHistoryRespDto> {
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let items: Vec<PolicyChangeLogDto> = pol
        .change_history
        .read()
        .map(|g| g.iter().take(limit).cloned().collect())
        .unwrap_or_default();
    let total = items.len();
    Json(PolicyHistoryRespDto { items, total })
}

#[allow(clippy::too_many_arguments)]
async fn persist_policy_change(
    pol: &PoliciesGatewayState,
    from_version: u64,
    candidate: &PolicySet,
    is_loosening_flag: bool,
    violations_json: &serde_json::Value,
    reason: &str,
    market_open_at_req: bool,
    outcome: &str,
    totp_verified: bool,
) -> Result<PolicyChangeLogDto, String> {
    let now = Utc::now();
    let now_ns = now.timestamp_nanos_opt().unwrap_or(0);
    let change_id = Uuid::now_v7();
    let violations_count = violations_json.as_array().map_or(0, Vec::len);

    if let Some(db) = pol.db.as_ref() {
        let tx = db
            .conn()
            .begin()
            .await
            .map_err(|e| format!("begin policy tx failed: {e}"))?;

        let policy_json = serde_json::to_value(candidate)
            .map_err(|e| format!("serialize candidate policy failed: {e}"))?;
        let diff_json = serde_json::json!({
            "from_version": from_version,
            "to_version": candidate.version,
            "is_loosening": is_loosening_flag,
            "violations_count": violations_count,
        });

        // Pick next safe monotonic DB version when caller re-uses an existing version for DRAFT/new rows.
        let mut persisted_version = candidate.version as i64;
        if outcome == "APPLIED_IMMEDIATE" {
            tx.execute_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "UPDATE user_policies SET status = 'SUPERSEDED' WHERE status = 'ACTIVE'",
                [],
            ))
            .await
            .map_err(|e| format!("supersede active policy failed: {e}"))?;
            tx.execute_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "INSERT INTO user_policies (version, schema_version, status, anti_tilt_enabled, policy_json, policy_hash, effective_from_ns, created_by) \
                 VALUES ($1, $2, 'ACTIVE', $3, $4, $5, $6, 'owner') \
                 ON CONFLICT (version) DO UPDATE SET status = 'ACTIVE', anti_tilt_enabled = EXCLUDED.anti_tilt_enabled, \
                 policy_json = EXCLUDED.policy_json, policy_hash = EXCLUDED.policy_hash, effective_from_ns = EXCLUDED.effective_from_ns",
                [
                    Value::from(persisted_version),
                    Value::from(candidate.schema_version as i16),
                    Value::from(candidate.anti_tilt_enabled),
                    Value::from(policy_json),
                    Value::from(candidate.policy_hash.to_vec()),
                    Value::from(now_ns),
                ],
            ))
            .await
            .map_err(|e| format!("insert active policy failed: {e}"))?;
        } else if outcome == "SCHEDULED" {
            tx.execute_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "UPDATE user_policies SET status = 'SUPERSEDED' WHERE status = 'SCHEDULED_NEXT_SESSION'",
                [],
            ))
            .await
            .map_err(|e| format!("supersede scheduled policy failed: {e}"))?;
            tx.execute_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "INSERT INTO user_policies (version, schema_version, status, anti_tilt_enabled, policy_json, policy_hash, effective_from_ns, created_by) \
                 VALUES ($1, $2, 'SCHEDULED_NEXT_SESSION', $3, $4, $5, $6, 'owner') \
                 ON CONFLICT (version) DO UPDATE SET status = 'SCHEDULED_NEXT_SESSION', anti_tilt_enabled = EXCLUDED.anti_tilt_enabled, \
                 policy_json = EXCLUDED.policy_json, policy_hash = EXCLUDED.policy_hash, effective_from_ns = EXCLUDED.effective_from_ns",
                [
                    Value::from(persisted_version),
                    Value::from(candidate.schema_version as i16),
                    Value::from(candidate.anti_tilt_enabled),
                    Value::from(policy_json),
                    Value::from(candidate.policy_hash.to_vec()),
                    Value::from(now_ns),
                ],
            ))
            .await
            .map_err(|e| format!("insert scheduled policy failed: {e}"))?;
        } else {
            // REJECTED_ANTI_TILT: ensure FK target exists in user_policies as DRAFT without clobbering ACTIVE.
            let inserted = tx
                .execute_raw(Statement::from_sql_and_values(
                    DbBackend::Postgres,
                    "INSERT INTO user_policies (version, schema_version, status, anti_tilt_enabled, policy_json, policy_hash, effective_from_ns, created_by) \
                     VALUES ($1, $2, 'DRAFT', $3, $4, $5, $6, 'owner') \
                     ON CONFLICT (version) DO NOTHING",
                    [
                        Value::from(persisted_version),
                        Value::from(candidate.schema_version as i16),
                        Value::from(candidate.anti_tilt_enabled),
                        Value::from(policy_json),
                        Value::from(candidate.policy_hash.to_vec()),
                        Value::from(now_ns),
                    ],
                ))
                .await;
            if inserted.is_err() {
                persisted_version = from_version as i64;
            }
        }

        tx.execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "INSERT INTO policy_change_log \
             (change_id, from_version, to_version, is_loosening, violations_json, diff_json, reason, market_open_at_req, outcome, approved_by, totp_verified) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'owner', $10)",
            [
                Value::from(change_id),
                Value::from(from_version as i64),
                Value::from(persisted_version),
                Value::from(is_loosening_flag),
                Value::from(violations_json.clone()),
                Value::from(diff_json),
                Value::from(reason.trim().to_string()),
                Value::from(market_open_at_req),
                Value::from(outcome.to_string()),
                Value::from(totp_verified),
            ],
        ))
        .await
        .map_err(|e| format!("insert policy_change_log failed: {e}"))?;

        tx.commit()
            .await
            .map_err(|e| format!("commit policy tx failed: {e}"))?;
    }

    let dto = PolicyChangeLogDto {
        change_id: change_id.to_string(),
        from_version: Some(from_version),
        to_version: candidate.version,
        is_loosening: is_loosening_flag,
        violations_count,
        reason: reason.trim().to_string(),
        market_open_at_req,
        outcome: outcome.to_string(),
        approved_by: "owner".to_string(),
        totp_verified,
        created_at: now.to_rfc3339(),
    };
    if let Ok(mut guard) = pol.change_history.write() {
        guard.insert(0, dto.clone());
        if guard.len() > 200 {
            guard.truncate(200);
        }
    }
    Ok(dto)
}

/// Handle `GET /api/v1/policies/active` returning the active `PolicySet` and scheduled version.
#[utoipa::path(
    get,
    path = "/api/v1/policies/active",
    responses(
        (status = 200, description = "Active Policy Engine PolicySet and optional scheduled next-session version", body = ActivePolicyResponseDto)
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
        (status = 200, description = "Live intraday/weekly/monthly policy counters and lock state", body = PolicyRuntimeStateDto)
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
    let candidate = req.candidate;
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

/// Handle `PUT /api/v1/policies/activate` enforcing TOTP, `250 ms` fail-closed market rules session check,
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
        (status = 409, description = "Anti-Tilt rejected mid-session policy loosening (ERR_POLICY_ANTI_TILT_ACTIVE)", body = ErrorBody),
        (status = 503, description = "PostgreSQL unavailable — fail-closed without emitting tf.policy.updated", body = ErrorBody)
    )
)]
pub async fn activate_policy(
    State(pol): State<PoliciesGatewayState>,
    headers: HeaderMap,
    Json(req): Json<ActivatePolicyRequestDto>,
) -> Result<(StatusCode, Json<ActivatePolicyAckDto>), Response> {
    let instance = "/api/v1/policies/activate";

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

    let candidate = req.candidate;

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

    // Loosening ALWAYS requires a 6-digit phone code; tightening is instant without a code
    // (if the caller optionally supplied an X-TOTP-Code/totp_code on tightening, verify it).
    let caller_supplied_totp = headers
        .get("x-totp-code")
        .and_then(|v| v.to_str().ok())
        .or(req.totp_code.as_deref())
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    let mut totp_verified = false;
    if loosening.is_loosening || caller_supplied_totp {
        verify_policy_totp(&pol, &headers, req.totp_code.as_deref(), instance).await?;
        totp_verified = true;
    }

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

    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let cooloff_until_ns = pol
        .runtime_state
        .read()
        .map(|s| s.cooloff_until_ns)
        .unwrap_or(0);

    let market_open = pol.is_market_open_fail_closed().await;
    let hash_hex = hex_32(&candidate.policy_hash);
    let violations_json =
        serde_json::to_value(&loosening.violations).unwrap_or_else(|_| serde_json::json!([]));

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

    // Block immediate loosening during an active loss cooldown (unless scheduled for next session).
    if loosening.is_loosening && cooloff_until_ns > now_ns && !req.schedule_if_anti_tilt {
        let rem_secs = (cooloff_until_ns - now_ns) / 1_000_000_000;
        let _ = persist_policy_change(
            &pol,
            active.version,
            &candidate,
            true,
            &violations_json,
            &req.reason,
            market_open,
            "REJECTED_ANTI_TILT",
            totp_verified,
        )
        .await;
        return Err(ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_POLICY_COOLDOWN_ACTIVE,
            format!(
                "Loosening blocked during active loss cooldown ({rem_secs}s remaining). Lowering limits still works instantly, or schedule for next session."
            ),
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    if active.anti_tilt_enabled && market_open && loosening.is_loosening {
        if req.schedule_if_anti_tilt {
            if let Err(err) = persist_policy_change(
                &pol,
                active.version,
                &candidate,
                true,
                &violations_json,
                &req.reason,
                true,
                "SCHEDULED",
                totp_verified,
            )
            .await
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
                        "totp_verified": totp_verified,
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

        let _ = persist_policy_change(
            &pol,
            active.version,
            &candidate,
            true,
            &violations_json,
            &req.reason,
            true,
            "REJECTED_ANTI_TILT",
            totp_verified,
        )
        .await;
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
                    "totp_verified": totp_verified,
                }),
            })
            .await;

        let alert = ScrubbedAlert::from_raw(
            "POLICY_ANTI_TILT_REJECTED",
            "POLICY_ENGINE",
            AlertSeverity::P1,
            Some(format!("alert:anti_tilt:v{}", candidate.version)),
            false,
            "Mid-Session Risk Loosening Blocked by Anti-Tilt",
            &format!(
                "Rejected {} loosening field(s) while market session is active (or market rules probe timed out).",
                loosening.violations.len()
            ),
        );
        let _ = pol.alert_dispatcher.dispatch(alert, false).await;

        return Err(ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_POLICY_ANTI_TILT_ACTIVE,
            format!(
                "Anti-Tilt Lock blocked mid-session loosening ({} violation(s)); tighten immediately or schedule for next session",
                loosening.violations.len()
            ),
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    // Persist in PostgreSQL BEFORE swapping in-memory state or emitting `tf.policy.updated`.
    if let Err(err) = persist_policy_change(
        &pol,
        active.version,
        &candidate,
        loosening.is_loosening,
        &violations_json,
        &req.reason,
        market_open,
        "APPLIED_IMMEDIATE",
        totp_verified,
    )
    .await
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
                "totp_verified": totp_verified,
            }),
        })
        .await;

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
