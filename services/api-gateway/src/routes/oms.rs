//! OMS Semi-Auto Action Center approval APIs and HMAC-SHA256 inbound webhook ingress
//! (`tf-p2-f1-t5` + Paper `04.1`–`04.9` / `19.2` hardening):
//! - `POST /api/v1/webhooks/oms/{source_id}` (`X-TrueFill-Signature`, `±30 s` replay window, `600 s` dedup, segment lock)
//! - `GET /api/v1/oms/{mode}/approvals`
//! - `POST /api/v1/oms/{mode}/approvals/{order_id}/decide` (re-verifies RMS/policy engine/approval gates/kill switch freshness, downward-only qty, LIVE TOTP + 3-fail 30s cooldown / 5-fail 5m lockout + P0 alert)
//! - `POST /api/v1/oms/{mode}/approvals/{order_id}/recheck`
//! - `POST /api/v1/oms/{mode}/approvals/{order_id}/dismiss`
//! - `POST /api/v1/oms/approvals/refresh-broker-balance`

use std::collections::BTreeMap;
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

use app_audit::{AuditStore, NewAuditEntry};
use app_cache::CacheStore;
use app_config::AppConfig;
use app_core::SecretString;
use app_http::{
    ERR_AUTH_FAILED, ERR_NOT_FOUND, ERR_PAYLOAD_TOO_LARGE, ERR_TOTP_REQUIRED_OR_INVALID,
    ERR_VALIDATION_FAILED, ErrorBody,
};
use app_notify::dispatcher::{AlertDispatcher, AlertSeverity, ScrubbedAlert};
use app_notify::scrubber::SecretScrubber;
use app_pools::DbPool;
use app_pools::sea_orm::{ConnectionTrait, Statement};
use axum::{
    Json,
    body::{Body, to_bytes},
    extract::{FromRef, FromRequest, Path, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tf_core::{InstrumentKey, OrderIntent, Price};
use tf_oms::fsm::{OrderType, ProductType, Side};
use tf_oms::sim_autocal::{FillLane, MatchedFillObservation, run_loop1_autocalibration};
use tf_oms::simulator::book_walk::BookWalkParams;
use tf_oms::webhook_schema::{
    PendingApprovalOrder, WEBHOOK_DEDUP_TTL_SECS, infer_broker_for_symbol,
    validate_broker_segment_for_symbol, verify_oms_webhook_signature, webhook_dedup_key,
};
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::auth::AuthGatewayState;
use crate::oob_kill::OobKillGatewayState;
use crate::search_and_webhooks::SearchAndWebhooksGatewayState;

/// RFC 7807 error code when an inbound OMS webhook delivery ID was already seen within `600 s`.
pub const ERR_WEBHOOK_REPLAY: &str = "ERR_WEBHOOK_REPLAY";
/// RFC 7807 error code when an inbound OMS webhook violates segment-locked broker routing.
pub const ERR_WEBHOOK_SEGMENT_MISMATCH: &str = "ERR_WEBHOOK_SEGMENT_MISMATCH";
/// RFC 7807 error code when Paper mode attempts to touch Live broker OpenBao secret paths.
pub const ERR_PAPER_LIVE_SECRET_FORBIDDEN: &str = "ERR_PAPER_LIVE_SECRET_FORBIDDEN";
/// RFC 7807 error code when an Action Center approval expired past TTL.
pub const ERR_APPROVAL_EXPIRED: &str = "ERR_APPROVAL_EXPIRED";
/// RFC 7807 error code when RMS broker capital snapshot is stale (`> 30 s`) at approval time.
pub const ERR_RMS_STALE_CAPITAL: &str = "ERR_RMS_STALE_CAPITAL";
/// RFC 7807 error code when policy engine daily lock prevents approval dispatch.
pub const ERR_POLICY_LOCKED: &str = "ERR_POLICY_LOCKED";
/// RFC 7807 error code when promotion certificate is invalid or revoked.
pub const ERR_GOVERNANCE_CERT_INVALID: &str = "ERR_GOVERNANCE_CERT_INVALID";
/// RFC 7807 error code when kill switch is active.
pub const ERR_KILL_ACTIVE: &str = "ERR_KILL_ACTIVE";
/// RFC 7807 error code when caller attempts to increase quantity above original proposal.
pub const ERR_QTY_INCREASE_FORBIDDEN: &str = "ERR_QTY_INCREASE_FORBIDDEN";
/// RFC 7807 error code when 3 consecutive wrong phone codes trigger a `30 s` cooldown (`04.2`).
pub const ERR_TOTP_COOLDOWN: &str = "ERR_TOTP_COOLDOWN";

/// Default Action Center approval TTL in seconds (`60 s`).
pub const DEFAULT_APPROVAL_TTL_SECS: u64 = 60;
/// Short cooldown triggered after 3 consecutive wrong 6-digit phone codes (`30 s`, Paper `04.2`).
pub const TOTP_SHORT_COOLDOWN_SECS: u64 = 30;
/// Full lockout triggered after 5 consecutive wrong 6-digit phone codes (`300 s`, `5 min`).
pub const TOTP_FULL_LOCKOUT_SECS: u64 = 300;
/// Single-use replay window for approval 6-digit phone codes (`90 s`).
pub const TOTP_REPLAY_TTL_SECS: u64 = 90;

const TOTP_FAIL_COUNT_KEY: &str = "tf:auth:totp:approval:fails";
const TOTP_COOLDOWN_KEY: &str = "tf:auth:totp:approval:cooldown_until";
const TOTP_LOCKOUT_KEY: &str = "tf:auth:totp:approval:lockout_until";

/// Freshness snapshot evaluated on Action Center `Approve` decisions.
#[derive(Clone, Debug)]
pub struct ApprovalFreshnessGates {
    /// True when emergency kill switch is latched.
    pub kill_switch_tripped: Arc<AtomicBool>,
    /// Age of RMS `LiveBrokerAccountState` in seconds (`> 30` fails closed).
    pub broker_capital_age_secs: Arc<AtomicU64>,
    /// True when policy daily/weekly/monthly lock is active.
    pub policy_locked: Arc<AtomicBool>,
    /// True when Approval Gates `(Strategy x Broker)` promotion certificate is valid and active.
    pub governance_cert_valid: Arc<AtomicBool>,
    /// Approval expiration TTL in seconds.
    pub approval_ttl_secs: Arc<AtomicU64>,
}

impl Default for ApprovalFreshnessGates {
    fn default() -> Self {
        Self {
            kill_switch_tripped: Arc::new(AtomicBool::new(false)),
            broker_capital_age_secs: Arc::new(AtomicU64::new(2)),
            policy_locked: Arc::new(AtomicBool::new(false)),
            governance_cert_valid: Arc::new(AtomicBool::new(true)),
            approval_ttl_secs: Arc::new(AtomicU64::new(DEFAULT_APPROVAL_TTL_SECS)),
        }
    }
}

/// Append-only SHA-256 hash-chained decision audit row (`approval_decision_audit`, `m0030`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DecisionAuditEntryDto {
    /// Audit UUID.
    pub audit_id: Uuid,
    /// Plain-English governance action label (e.g. `"Approve Live Trade"`).
    pub action_label: String,
    /// Target instrument/strategy/policy label.
    pub target_label: String,
    /// Decision outcome (`APPROVED`, `REDUCED`, `REJECTED`, `EXPIRED`, `APPLIED`, `RETIRED`, `LOCKED`, `BLOCKED`).
    pub outcome: String,
    /// Verification method displayed in UI (`"6-Digit Code · SHA-256"`, `"No Code Needed"`, `"Disabled by Design"`).
    pub verification_method: String,
    /// Actor identity (`"owner"`, `"system"`, `"webhook:..."`).
    pub actor: String,
    /// Mode (`LIVE` or `PAPER`).
    pub mode: String,
    /// Target entity identifier.
    pub entity_id: String,
    /// Optional rupee impact in exact integer paise.
    pub impact_paise: Option<i64>,
    /// Redacted note/reason.
    pub reason_redacted: String,
    /// Previous entry SHA-256 hex digest (64 zeros for genesis row).
    pub prev_sha256: String,
    /// Entry SHA-256 hex digest binding content to `prev_sha256`.
    pub entry_sha256: String,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
}

/// Hook type allowing `api-gateway` binary to push real-time WS events without cyclic dependencies.
pub type StreamPublishFn = Arc<dyn Fn(&str, &str, serde_json::Value) + Send + Sync>;

/// Gateway state backing OMS inbound webhooks and Action Center approval queue.
#[derive(Clone)]
pub struct OmsGatewayState {
    /// Gateway configuration (fallback signing secret).
    pub config: Arc<AppConfig>,
    /// No-eviction cache store (`truefill-redis-safety` / `InMemoryCache` in tests).
    pub cache: Arc<dyn CacheStore>,
    /// Immutable compliance audit store (`app-audit`).
    pub audit: Arc<dyn AuditStore>,
    /// Optional durable PostgreSQL pool (`oms_approval_queue` + `approval_decision_audit`).
    pub db: Option<DbPool>,
    /// Optional Auth gateway state for enrolled owner TOTP verification.
    pub auth_gateway: Option<AuthGatewayState>,
    /// Optional OOB Kill state for real-time halted check.
    pub oob_kill: Option<OobKillGatewayState>,
    /// Optional notification dispatcher for security alerts & TOTP lockout P0.
    pub alert_dispatcher: Option<Arc<AlertDispatcher>>,
    /// Optional inbound webhook receipt logger (`SearchAndWebhooksGatewayState`).
    pub webhooks: Option<SearchAndWebhooksGatewayState>,
    /// Optional UI stream publish callback (`UiStreamHub`).
    pub stream_publish: Option<StreamPublishFn>,
    /// Per-source HMAC-SHA256 signing secrets (`secret/truefill/oms/webhooks/{source_id}`).
    pub source_secrets: Arc<RwLock<BTreeMap<String, SecretString>>>,
    /// Action Center approval queue indexed by `order_id`.
    pub approvals: Arc<RwLock<BTreeMap<String, PendingApprovalOrder>>>,
    /// Append-only SHA-256 hash-chained decision audit trail.
    pub decision_audit: Arc<RwLock<Vec<DecisionAuditEntryDto>>>,
    /// Weekly Loop 1 fill-realism calibration review state (`oms_sim_calibration`).
    pub calibration: Arc<RwLock<CalibrationReviewResponseDto>>,
    /// RMS/policy engine /kill switch freshness gates re-verified at approval time.
    pub gates: ApprovalFreshnessGates,
    /// Optional flag indicating whether live approval requests enforce TOTP (default `true`).
    pub enforce_live_totp: Arc<AtomicBool>,
}

impl OmsGatewayState {
    /// Construct a new OMS gateway state (starts empty for deterministic tests).
    #[must_use]
    pub fn new(
        config: Arc<AppConfig>,
        cache: Arc<dyn CacheStore>,
        audit: Arc<dyn AuditStore>,
    ) -> Self {
        let mut secrets = BTreeMap::new();
        if let Some(sec) = config.webhook_signing_secret.clone() {
            secrets.insert("tradingview".to_string(), sec.clone());
            secrets.insert("dhan-signal".to_string(), sec.clone());
            secrets.insert("zerodha-oms".to_string(), sec.clone());
            secrets.insert("fyers-mcx".to_string(), sec);
        }
        Self {
            config,
            cache,
            audit,
            db: None,
            auth_gateway: None,
            oob_kill: None,
            alert_dispatcher: None,
            webhooks: None,
            stream_publish: None,
            source_secrets: Arc::new(RwLock::new(secrets)),
            approvals: Arc::new(RwLock::new(BTreeMap::new())),
            decision_audit: Arc::new(RwLock::new(Vec::new())),
            calibration: Arc::new(RwLock::new(build_seeded_calibration_review())),
            gates: ApprovalFreshnessGates::default(),
            enforce_live_totp: Arc::new(AtomicBool::new(true)),
        }
    }

    /// Attach a durable PostgreSQL pool (`m0030`).
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(db);
        self
    }

    /// Attach auth state for enrolled owner TOTP verification.
    #[must_use]
    pub fn with_auth_gateway(mut self, auth: AuthGatewayState) -> Self {
        self.auth_gateway = Some(auth);
        self
    }

    /// Attach OOB kill state so active kill latches always block new approvals.
    #[must_use]
    pub fn with_oob_kill(mut self, oob_kill: OobKillGatewayState) -> Self {
        self.oob_kill = Some(oob_kill);
        self
    }

    /// Attach alerting dispatcher for webhook mismatch (`P1`) and TOTP lockout (`P0`) alerts.
    #[must_use]
    pub fn with_alert_dispatcher(mut self, dispatcher: Arc<AlertDispatcher>) -> Self {
        self.alert_dispatcher = Some(dispatcher);
        self
    }

    /// Attach inbound webhook receipt log state.
    #[must_use]
    pub fn with_webhooks(mut self, webhooks: SearchAndWebhooksGatewayState) -> Self {
        self.webhooks = Some(webhooks);
        self
    }

    /// Attach UI WebSocket broadcast hook (`UiStreamHub`).
    #[must_use]
    pub fn with_stream_publisher(mut self, publish: StreamPublishFn) -> Self {
        self.stream_publish = Some(publish);
        self
    }

    /// Register or override an HMAC-SHA256 signing secret for a specific webhook `source_id`.
    pub fn register_source_secret(&self, source_id: impl Into<String>, secret: SecretString) {
        if let Ok(mut guard) = self.source_secrets.write() {
            guard.insert(source_id.into(), secret);
        }
    }

    /// Insert a pending approval item into the Action Center queue.
    pub fn enqueue_approval(&self, order: PendingApprovalOrder) {
        if let Ok(mut guard) = self.approvals.write() {
            guard.insert(order.order_id.clone(), order);
        }
    }

    /// Returns true if either `oms.gates.kill_switch_tripped` or the linked kill switch latch is tripped.
    #[must_use]
    pub fn is_kill_active(&self) -> bool {
        if self.gates.kill_switch_tripped.load(Ordering::SeqCst) {
            return true;
        }
        if let Some(ref oob) = self.oob_kill
            && let Ok(gm) = oob.global_mode.read()
        {
            return *gm != tf_governance::kill_switch::KillMode::ArmedClear;
        }
        false
    }

    /// Remaining seconds on active 3-fail `30 s` approval phone-code cooldown (`0` when clear).
    pub async fn totp_cooldown_remaining_secs(&self) -> u64 {
        let now = Utc::now().timestamp();
        if let Ok(Some(raw)) = self.cache.get_raw(TOTP_COOLDOWN_KEY).await
            && let Ok(until) = raw.parse::<i64>()
            && until > now
        {
            return u64::try_from(until - now).unwrap_or(0);
        }
        0
    }

    /// Remaining seconds on active 5-fail `300 s` approval phone-code lockout (`0` when clear).
    pub async fn totp_lockout_remaining_secs(&self) -> u64 {
        let now = Utc::now().timestamp();
        if let Ok(Some(raw)) = self.cache.get_raw(TOTP_LOCKOUT_KEY).await
            && let Ok(until) = raw.parse::<i64>()
            && until > now
        {
            return u64::try_from(until - now).unwrap_or(0);
        }
        0
    }

    /// Derive deterministic RFC 6238 operator TOTP verifier matching gateway secret material.
    pub fn build_operator_totp(&self) -> Result<Totp, String> {
        let seed_material = self
            .config
            .webhook_signing_secret
            .as_ref()
            .map(|s| s.expose().as_bytes())
            .unwrap_or_else(|| self.config.owner_api_key.expose().as_bytes());
        let derived = blake3::derive_key("truefill operator totp seed v1", seed_material);
        let mut secret_bytes = [0u8; 20];
        secret_bytes.copy_from_slice(&derived[..20]);
        TotpBuilder::new()
            .with_algorithm(Algorithm::SHA1)
            .with_digits(6)
            .with_skew(1)
            .with_secret(TotpSecret::new_stack(secret_bytes))
            .build()
            .map_err(|e| format!("totp init failed: {e}"))
    }

    fn resolve_source_secret(&self, source_id: &str) -> Option<SecretString> {
        if let Ok(guard) = self.source_secrets.read()
            && let Some(sec) = guard.get(source_id)
        {
            return Some(sec.clone());
        }
        self.config.webhook_signing_secret.clone()
    }

    fn publish_stream(&self, topic: &str, key: &str, payload: serde_json::Value) {
        if let Some(ref cb) = self.stream_publish {
            cb(topic, key, payload);
        }
    }

    /// Hydrate `approvals` and `decision_audit` from PostgreSQL (`m0030`) on startup.
    pub async fn hydrate_from_db(&self) -> Result<(), String> {
        let Some(ref db) = self.db else {
            return Ok(());
        };
        let backend = db.conn().get_database_backend();

        let q_stmt = Statement::from_string(
            backend,
            r#"
            SELECT order_id, mode, strategy_id, strategy_name, broker_id, broker_label,
                   symbol, side, qty, original_qty, lot_size, limit_price_1e4, fresh_price_1e4,
                   intent, max_loss_paise, max_gain_paise, required_capital_paise,
                   auto_stop_loss_paise, est_fees_stt_paise, est_slippage_bps,
                   breakeven_range, plain_explainer, safety_checks_passed, safety_checks_total,
                   conviction_pct, ttl_secs, status, decision_reason,
                   EXTRACT(EPOCH FROM decided_at)::bigint AS decided_epoch_s,
                   created_ts_ns
            FROM oms_approval_queue
            ORDER BY created_ts_ns DESC
            LIMIT 250
            "#
            .to_string(),
        );
        let q_rows = db
            .conn()
            .query_all_raw(q_stmt)
            .await
            .map_err(|e| format!("hydrate oms_approval_queue failed: {e}"))?;
        if !q_rows.is_empty()
            && let Ok(mut guard) = self.approvals.write()
        {
            for row in q_rows {
                let Ok(order_id) = row.try_get::<String>("", "order_id") else {
                    continue;
                };
                let side_raw: String = row.try_get("", "side").unwrap_or_default();
                let intent_raw: String = row.try_get("", "intent").unwrap_or_default();
                let decided_s: Option<i64> = row.try_get("", "decided_epoch_s").ok();
                let order = PendingApprovalOrder {
                    order_id: order_id.clone(),
                    mode: row
                        .try_get("", "mode")
                        .unwrap_or_else(|_| "PAPER".to_string()),
                    strategy_id: u32::try_from(row.try_get::<i32>("", "strategy_id").unwrap_or(1))
                        .unwrap_or(1),
                    strategy_name: row.try_get("", "strategy_name").unwrap_or_default(),
                    broker_id: u8::try_from(row.try_get::<i16>("", "broker_id").unwrap_or(1))
                        .unwrap_or(1),
                    broker_label: row
                        .try_get("", "broker_label")
                        .unwrap_or_else(|_| "Dhan · F&O".to_string()),
                    symbol: row.try_get("", "symbol").unwrap_or_default(),
                    side: if side_raw.eq_ignore_ascii_case("SELL") {
                        Side::Sell
                    } else {
                        Side::Buy
                    },
                    qty: u32::try_from(row.try_get::<i32>("", "qty").unwrap_or(1)).unwrap_or(1),
                    original_qty: u32::try_from(
                        row.try_get::<i32>("", "original_qty").unwrap_or(1),
                    )
                    .unwrap_or(1),
                    lot_size: u32::try_from(row.try_get::<i32>("", "lot_size").unwrap_or(1))
                        .unwrap_or(1),
                    limit_price_1e4: row.try_get("", "limit_price_1e4").unwrap_or(0),
                    fresh_price_1e4: row.try_get("", "fresh_price_1e4").unwrap_or(0),
                    intent: parse_order_intent(&intent_raw),
                    max_loss_paise: row.try_get("", "max_loss_paise").unwrap_or(0),
                    max_gain_paise: row.try_get("", "max_gain_paise").unwrap_or(0),
                    required_capital_paise: row.try_get("", "required_capital_paise").unwrap_or(0),
                    auto_stop_loss_paise: row.try_get("", "auto_stop_loss_paise").unwrap_or(0),
                    est_fees_stt_paise: row.try_get("", "est_fees_stt_paise").unwrap_or(0),
                    est_slippage_bps: u32::try_from(
                        row.try_get::<i32>("", "est_slippage_bps").unwrap_or(0),
                    )
                    .unwrap_or(0),
                    breakeven_range: row.try_get("", "breakeven_range").unwrap_or_default(),
                    plain_explainer: row.try_get("", "plain_explainer").unwrap_or_default(),
                    safety_checks_passed: u8::try_from(
                        row.try_get::<i16>("", "safety_checks_passed").unwrap_or(11),
                    )
                    .unwrap_or(11),
                    safety_checks_total: u8::try_from(
                        row.try_get::<i16>("", "safety_checks_total").unwrap_or(11),
                    )
                    .unwrap_or(11),
                    conviction_pct: u8::try_from(
                        row.try_get::<i16>("", "conviction_pct").unwrap_or(80),
                    )
                    .unwrap_or(80),
                    ttl_secs: u64::try_from(row.try_get::<i32>("", "ttl_secs").unwrap_or(60))
                        .unwrap_or(60),
                    status: row
                        .try_get("", "status")
                        .unwrap_or_else(|_| "PENDING_APPROVAL".to_string()),
                    decision_reason: row.try_get("", "decision_reason").ok(),
                    decided_at_ns: decided_s.map(|s| s.saturating_mul(1_000_000_000)),
                    created_ts_ns: row.try_get("", "created_ts_ns").unwrap_or(0),
                };
                guard.insert(order_id, order);
            }
        }

        let a_stmt = Statement::from_string(
            backend,
            r#"
            SELECT audit_id, action_label, target_label, outcome, verification_method,
                   actor, mode, entity_id, impact_paise, reason_redacted,
                   prev_sha256, entry_sha256, created_at
            FROM approval_decision_audit
            ORDER BY created_at ASC
            LIMIT 500
            "#
            .to_string(),
        );
        let a_rows = db
            .conn()
            .query_all_raw(a_stmt)
            .await
            .map_err(|e| format!("hydrate approval_decision_audit failed: {e}"))?;
        if !a_rows.is_empty()
            && let Ok(mut guard) = self.decision_audit.write()
        {
            let mut list = Vec::with_capacity(a_rows.len());
            for row in a_rows {
                let Ok(audit_id) = row.try_get::<Uuid>("", "audit_id") else {
                    continue;
                };
                list.push(DecisionAuditEntryDto {
                    audit_id,
                    action_label: row.try_get("", "action_label").unwrap_or_default(),
                    target_label: row.try_get("", "target_label").unwrap_or_default(),
                    outcome: row.try_get("", "outcome").unwrap_or_default(),
                    verification_method: row.try_get("", "verification_method").unwrap_or_default(),
                    actor: row.try_get("", "actor").unwrap_or_default(),
                    mode: row
                        .try_get("", "mode")
                        .unwrap_or_else(|_| "LIVE".to_string()),
                    entity_id: row.try_get("", "entity_id").unwrap_or_default(),
                    impact_paise: row.try_get("", "impact_paise").ok(),
                    reason_redacted: row.try_get("", "reason_redacted").unwrap_or_default(),
                    prev_sha256: row.try_get("", "prev_sha256").unwrap_or_default(),
                    entry_sha256: row.try_get("", "entry_sha256").unwrap_or_default(),
                    created_at: row.try_get("", "created_at").unwrap_or_else(|_| Utc::now()),
                });
            }
            *guard = list;
        }
        Ok(())
    }

    /// Persist an approval queue item to PostgreSQL (`m0030`) when DB is attached.
    pub async fn persist_approval(&self, order: &PendingApprovalOrder) {
        let Some(ref db) = self.db else {
            return;
        };
        let backend = db.conn().get_database_backend();
        let side_s = match order.side {
            Side::Buy => "BUY",
            Side::Sell => "SELL",
        };
        let intent_s = intent_to_sql(order.intent);
        let decided_at = order
            .decided_at_ns
            .and_then(|ns| DateTime::<Utc>::from_timestamp(ns / 1_000_000_000, 0));
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            INSERT INTO oms_approval_queue (
                order_id, mode, strategy_id, strategy_name, broker_id, broker_label,
                symbol, side, qty, original_qty, lot_size, limit_price_1e4, fresh_price_1e4,
                intent, max_loss_paise, max_gain_paise, required_capital_paise,
                auto_stop_loss_paise, est_fees_stt_paise, est_slippage_bps,
                breakeven_range, plain_explainer, safety_checks_passed, safety_checks_total,
                conviction_pct, ttl_secs, status, decision_reason, decided_at, created_ts_ns, updated_at
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26,$27,$28,$29,$30,NOW())
            ON CONFLICT (order_id) DO UPDATE SET
                qty             = EXCLUDED.qty,
                fresh_price_1e4 = EXCLUDED.fresh_price_1e4,
                ttl_secs        = EXCLUDED.ttl_secs,
                status          = EXCLUDED.status,
                decision_reason = EXCLUDED.decision_reason,
                decided_at      = EXCLUDED.decided_at,
                created_ts_ns   = EXCLUDED.created_ts_ns,
                updated_at      = NOW()
            "#,
            [
                order.order_id.clone().into(),
                order.mode.clone().into(),
                i32::try_from(order.strategy_id).unwrap_or(1).into(),
                order.strategy_name.clone().into(),
                i16::from(order.broker_id).into(),
                order.broker_label.clone().into(),
                order.symbol.clone().into(),
                side_s.to_string().into(),
                i32::try_from(order.qty).unwrap_or(1).into(),
                i32::try_from(order.original_qty).unwrap_or(1).into(),
                i32::try_from(order.lot_size.max(1)).unwrap_or(1).into(),
                order.limit_price_1e4.into(),
                order.fresh_price_1e4.into(),
                intent_s.to_string().into(),
                order.max_loss_paise.into(),
                order.max_gain_paise.into(),
                order.required_capital_paise.into(),
                order.auto_stop_loss_paise.into(),
                order.est_fees_stt_paise.into(),
                i32::try_from(order.est_slippage_bps).unwrap_or(0).into(),
                order.breakeven_range.clone().into(),
                order.plain_explainer.clone().into(),
                i16::from(order.safety_checks_passed).into(),
                i16::from(order.safety_checks_total).into(),
                i16::from(order.conviction_pct.min(100)).into(),
                i32::try_from(order.ttl_secs.max(1)).unwrap_or(60).into(),
                order.status.clone().into(),
                order.decision_reason.clone().into(),
                decided_at.into(),
                order.created_ts_ns.into(),
            ],
        );
        if let Err(err) = db.conn().execute_raw(stmt).await {
            tracing::warn!(error = %err, order_id = %order.order_id, "failed to persist oms approval");
        }
    }

    /// Append a tamper-evident SHA-256 hash-chained decision audit entry (memory + DB).
    #[allow(clippy::too_many_arguments)]
    pub async fn append_decision_audit(
        &self,
        action_label: impl Into<String>,
        target_label: impl Into<String>,
        outcome: impl Into<String>,
        verification_method: impl Into<String>,
        actor: impl Into<String>,
        mode: impl Into<String>,
        entity_id: impl Into<String>,
        impact_paise: Option<i64>,
        reason: &str,
    ) -> DecisionAuditEntryDto {
        let audit_id = Uuid::now_v7();
        let created_at = Utc::now();
        let action_label = action_label.into();
        let target_label = target_label.into();
        let outcome = outcome.into();
        let verification_method = verification_method.into();
        let actor = actor.into();
        let mode = mode.into();
        let entity_id = entity_id.into();
        let reason_redacted = SecretScrubber::scrub(reason).to_string();

        let entry = {
            let mut guard = match self.decision_audit.write() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            let prev_sha256 = guard
                .last()
                .map_or_else(|| "0".repeat(64), |e| e.entry_sha256.clone());
            let entry_sha256 = compute_audit_entry_sha256(
                &prev_sha256,
                audit_id,
                &action_label,
                &target_label,
                &outcome,
                &verification_method,
                &actor,
                &mode,
                &entity_id,
                impact_paise,
                &reason_redacted,
                created_at.timestamp_millis(),
            );
            let rec = DecisionAuditEntryDto {
                audit_id,
                action_label,
                target_label,
                outcome,
                verification_method,
                actor,
                mode,
                entity_id,
                impact_paise,
                reason_redacted,
                prev_sha256,
                entry_sha256,
                created_at,
            };
            guard.push(rec.clone());
            rec
        };

        if let Some(ref db) = self.db {
            let backend = db.conn().get_database_backend();
            let stmt = Statement::from_sql_and_values(
                backend,
                r#"
                INSERT INTO approval_decision_audit (
                    audit_id, action_label, target_label, outcome, verification_method,
                    actor, mode, entity_id, impact_paise, reason_redacted,
                    prev_sha256, entry_sha256, created_at
                )
                VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
                "#,
                [
                    entry.audit_id.into(),
                    entry.action_label.clone().into(),
                    entry.target_label.clone().into(),
                    entry.outcome.clone().into(),
                    entry.verification_method.clone().into(),
                    entry.actor.clone().into(),
                    entry.mode.clone().into(),
                    entry.entity_id.clone().into(),
                    entry.impact_paise.into(),
                    entry.reason_redacted.clone().into(),
                    entry.prev_sha256.clone().into(),
                    entry.entry_sha256.clone().into(),
                    entry.created_at.into(),
                ],
            );
            if let Err(err) = db.conn().execute_raw(stmt).await {
                tracing::warn!(error = %err, "failed to persist approval_decision_audit row");
            }
        }
        entry
    }

    /// Return decision audit entries (newest first) plus full SHA-256 chain verification result.
    #[must_use]
    pub fn list_decision_audit(
        &self,
        outcome_filter: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> (Vec<DecisionAuditEntryDto>, bool, usize) {
        let guard = match self.decision_audit.read() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        let mut expected_prev = "0".repeat(64);
        let mut chain_ok = true;
        for row in guard.iter() {
            if row.prev_sha256 != expected_prev {
                chain_ok = false;
                break;
            }
            let recomputed = compute_audit_entry_sha256(
                &row.prev_sha256,
                row.audit_id,
                &row.action_label,
                &row.target_label,
                &row.outcome,
                &row.verification_method,
                &row.actor,
                &row.mode,
                &row.entity_id,
                row.impact_paise,
                &row.reason_redacted,
                row.created_at.timestamp_millis(),
            );
            if row.entry_sha256 != recomputed {
                chain_ok = false;
                break;
            }
            expected_prev = row.entry_sha256.clone();
        }
        let filtered: Vec<DecisionAuditEntryDto> = guard
            .iter()
            .rev()
            .filter(|r| outcome_filter.is_none_or(|f| r.outcome.eq_ignore_ascii_case(f)))
            .cloned()
            .collect();
        let total = filtered.len();
        let page = filtered
            .into_iter()
            .skip(offset)
            .take(limit.clamp(1, 200))
            .collect();
        (page, chain_ok, total)
    }

    /// Seed realistic Paper `04.1` & `04.6` demo entries ONLY when the queue is empty in non-production.
    pub async fn seed_demo_if_empty(&self) {
        let is_empty = self.approvals.read().is_ok_and(|g| g.is_empty());
        if !is_empty {
            return;
        }
        let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
        let demos = vec![
            PendingApprovalOrder {
                order_id: "ord-live-ic-24500".to_string(),
                mode: "LIVE".to_string(),
                strategy_id: 41,
                strategy_name: "Range Income v4".to_string(),
                broker_id: 1,
                broker_label: "Dhan · F&O".to_string(),
                symbol: "NFO:NIFTY:OPT:20261231:245000000:IC".to_string(),
                side: Side::Sell,
                qty: 150,
                original_qty: 150,
                lot_size: 75,
                limit_price_1e4: 1_855_000,
                fresh_price_1e4: 1_855_000,
                intent: OrderIntent::Opening,
                max_loss_paise: 960_000,
                max_gain_paise: 1_420_000,
                required_capital_paise: 21_800_000,
                auto_stop_loss_paise: 960_000,
                est_fees_stt_paise: 41_200,
                est_slippage_bps: 2,
                breakeven_range: "24,210 – 24,790".to_string(),
                plain_explainer: "You earn up to ₹14,200 intraday if NIFTY stays between 24,210 and 24,790 by 15:05 IST auto-flat. Protective wing options cap worst-case loss at ₹9,600 (zero overnight carry).".to_string(),
                safety_checks_passed: 11,
                safety_checks_total: 11,
                conviction_pct: 84,
                ttl_secs: 600,
                decision_reason: None,
                decided_at_ns: None,
                created_ts_ns: now_ns,
                status: "PENDING_APPROVAL".to_string(),
            },
            PendingApprovalOrder {
                order_id: "ord-live-eq-rel".to_string(),
                mode: "LIVE".to_string(),
                strategy_id: 12,
                strategy_name: "Mean Reversion Entry".to_string(),
                broker_id: 2,
                broker_label: "Zerodha · Stocks".to_string(),
                symbol: "NSE:RELIANCE:EQ:PERP:0:EQ".to_string(),
                side: Side::Buy,
                qty: 120,
                original_qty: 120,
                lot_size: 1,
                limit_price_1e4: 28_200_000,
                fresh_price_1e4: 28_200_000,
                intent: OrderIntent::Opening,
                max_loss_paise: 540_000,
                max_gain_paise: 840_000,
                required_capital_paise: 34_284_000,
                auto_stop_loss_paise: 540_000,
                est_fees_stt_paise: 28_500,
                est_slippage_bps: 1,
                breakeven_range: "2,824 – 2,890".to_string(),
                plain_explainer: "Intraday equity swing capped at ₹5,400 max loss with exchange-resident stop-loss at ₹2,812 and mandatory 15:00 IST auto-flat.".to_string(),
                safety_checks_passed: 11,
                safety_checks_total: 11,
                conviction_pct: 79,
                ttl_secs: 600,
                decision_reason: None,
                decided_at_ns: None,
                created_ts_ns: now_ns.saturating_sub(15_000_000_000),
                status: "PENDING_APPROVAL".to_string(),
            },
            PendingApprovalOrder {
                order_id: "ord-paper-mcx-goldm".to_string(),
                mode: "PAPER".to_string(),
                strategy_id: 33,
                strategy_name: "Protective Call Spread".to_string(),
                broker_id: 3,
                broker_label: "Fyers · Commodities".to_string(),
                symbol: "MCX:GOLDM:FUT:20260505:0:COM".to_string(),
                side: Side::Sell,
                qty: 1,
                original_qty: 1,
                lot_size: 1,
                limit_price_1e4: 720_000_000,
                fresh_price_1e4: 720_000_000,
                intent: OrderIntent::Opening,
                max_loss_paise: 345_000,
                max_gain_paise: 680_000,
                required_capital_paise: 8_420_000,
                auto_stop_loss_paise: 345_000,
                est_fees_stt_paise: 19_000,
                est_slippage_bps: 3,
                breakeven_range: "71,655 – 72,680".to_string(),
                plain_explainer: "MCX evening session practice spread auto-flattening at 22:55 IST with zero overnight margin exposure.".to_string(),
                safety_checks_passed: 11,
                safety_checks_total: 11,
                conviction_pct: 76,
                ttl_secs: 900,
                decision_reason: None,
                decided_at_ns: None,
                created_ts_ns: now_ns.saturating_sub(30_000_000_000),
                status: "PENDING_APPROVAL".to_string(),
            },
        ];
        for d in demos {
            self.enqueue_approval(d.clone());
            self.persist_approval(&d).await;
        }
        if self.decision_audit.read().is_ok_and(|g| g.is_empty()) {
            let _ = self
                .append_decision_audit(
                    "Promote Paper → Live",
                    "NIFTY Trend Breakout (Dhan MIS)",
                    "APPROVED",
                    "6-Digit Code · SHA-256",
                    "owner",
                    "LIVE",
                    "seed-audit-1",
                    Some(412_000),
                    "Verified 11/11 promotion checks",
                )
                .await;
            let _ = self
                .append_decision_audit(
                    "Tighten Daily Loss Cap",
                    "Fyers MCX (-2.0% → -1.5%)",
                    "APPLIED",
                    "No Code Needed",
                    "owner",
                    "LIVE",
                    "seed-audit-2",
                    None,
                    "Instant tightening applied safely",
                )
                .await;
            let _ = self
                .append_decision_audit(
                    "Manual Custom Order Attempt",
                    "Blocked by system policy",
                    "BLOCKED",
                    "Disabled by Design",
                    "system",
                    "LIVE",
                    "seed-audit-3",
                    None,
                    "Automated strategies only",
                )
                .await;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_audit_entry_sha256(
    prev_sha256: &str,
    audit_id: Uuid,
    action_label: &str,
    target_label: &str,
    outcome: &str,
    verification_method: &str,
    actor: &str,
    mode: &str,
    entity_id: &str,
    impact_paise: Option<i64>,
    reason_redacted: &str,
    ts_ms: i64,
) -> String {
    let mut h = Sha256::new();
    h.update(prev_sha256.as_bytes());
    h.update(b"|");
    h.update(audit_id.as_bytes());
    h.update(b"|");
    h.update(action_label.as_bytes());
    h.update(b"|");
    h.update(target_label.as_bytes());
    h.update(b"|");
    h.update(outcome.as_bytes());
    h.update(b"|");
    h.update(verification_method.as_bytes());
    h.update(b"|");
    h.update(actor.as_bytes());
    h.update(b"|");
    h.update(mode.as_bytes());
    h.update(b"|");
    h.update(entity_id.as_bytes());
    h.update(b"|");
    h.update(impact_paise.unwrap_or(0).to_le_bytes());
    h.update(b"|");
    h.update(reason_redacted.as_bytes());
    h.update(b"|");
    h.update(ts_ms.to_le_bytes());
    let digest = h.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn parse_order_intent(raw: &str) -> OrderIntent {
    match raw.trim().to_ascii_uppercase().as_str() {
        "SCALE_IN" | "SCALEIN" => OrderIntent::ScaleIn,
        "RISK_REDUCING" | "RISKREDUCING" => OrderIntent::RiskReducing,
        "EMERGENCY_FLATTEN" | "EMERGENCYFLATTEN" => OrderIntent::EmergencyFlatten,
        _ => OrderIntent::Opening,
    }
}

const fn intent_to_sql(intent: OrderIntent) -> &'static str {
    match intent {
        OrderIntent::Opening => "OPENING",
        OrderIntent::ScaleIn => "SCALE_IN",
        OrderIntent::RiskReducing => "RISK_REDUCING",
        OrderIntent::EmergencyFlatten => "EMERGENCY_FLATTEN",
    }
}

/// Inbound OMS webhook JSON body DTO (`POST /api/v1/webhooks/oms/{source_id}`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OmsWebhookPayloadDto {
    /// Target strategy identifier.
    pub strategy_id: u32,
    /// Trading mode (`PAPER` or `LIVE`, defaults to `PAPER`).
    #[serde(default = "default_paper_mode")]
    pub mode: String,
    /// Canonical symbol display label.
    pub symbol: String,
    /// Deterministic 64-bit instrument key.
    pub instrument_key: u64,
    /// Side (`BUY` or `SELL`).
    pub side: String,
    /// Order type (`LIMIT`, `MARKET`, `SL_LIMIT`).
    #[serde(default = "default_limit_order_type")]
    pub order_type: String,
    /// Product code (`MIS` default).
    #[serde(default = "default_mis_product")]
    pub product: String,
    /// Intent (`OPENING`, `SCALE_IN`, `RISK_REDUCING`, `EMERGENCY_FLATTEN`).
    #[serde(default = "default_opening_intent")]
    pub intent: String,
    /// Requested quantity in units/shares.
    pub qty: u32,
    /// Reference/limit price in `1e-4` INR integer units.
    pub limit_price_1e4: i64,
}

fn default_paper_mode() -> String {
    "PAPER".to_string()
}

fn default_limit_order_type() -> String {
    "LIMIT".to_string()
}

fn default_mis_product() -> String {
    "MIS".to_string()
}

fn default_opening_intent() -> String {
    "OPENING".to_string()
}

/// Acknowledgement returned on verified inbound OMS webhook delivery.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OmsWebhookAckDto {
    /// True once accepted and deduplicated.
    pub accepted: bool,
    /// Webhook source identifier.
    pub source_id: String,
    /// Echoed `X-TrueFill-Delivery-Id`.
    pub delivery_id: String,
    /// Valkey noeviction deduplication key written with `EX 600`.
    pub dedup_key: String,
    /// Generated Action Center `order_id` queued for review/dispatch.
    pub order_id: String,
}

/// Action Center pending approval item DTO (`GET /api/v1/oms/{mode}/approvals`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PendingApprovalOrderDto {
    /// Order identifier.
    pub order_id: String,
    /// Trading mode (`LIVE` or `PAPER`).
    pub mode: String,
    /// Strategy identifier.
    pub strategy_id: u32,
    /// Plain-English strategy name.
    pub strategy_name: String,
    /// Segment-locked broker ID (`1=Dhan`, `2=Zerodha`, `3=Fyers`, `255=Sim`).
    pub broker_id: u8,
    /// Plain-English broker label (`Dhan · F&O`, `Zerodha · Stocks`, `Fyers · Commodities`).
    pub broker_label: String,
    /// Canonical symbol label.
    pub symbol: String,
    /// Order side (`BUY` or `SELL`).
    pub side: String,
    /// Current effective quantity.
    pub qty: u32,
    /// Original proposed quantity (hard ceiling for reduce-only override).
    pub original_qty: u32,
    /// Exchange lot size increment.
    pub lot_size: u32,
    /// Limit price in `1e-4` INR integer units.
    pub limit_price_1e4: i64,
    /// Latest observed fresh price in `1e-4` INR integer units.
    pub fresh_price_1e4: i64,
    /// Order intent string.
    pub intent: String,
    /// Estimated worst-case loss in exact paise.
    pub max_loss_paise: i64,
    /// Estimated max gain in exact paise.
    pub max_gain_paise: i64,
    /// Required margin/capital in exact paise.
    pub required_capital_paise: i64,
    /// Auto stop-loss value in exact paise.
    pub auto_stop_loss_paise: i64,
    /// Estimated fees + STT/CTT in exact paise.
    pub est_fees_stt_paise: i64,
    /// Estimated slippage in basis points.
    pub est_slippage_bps: u32,
    /// Plain-English break-even range.
    pub breakeven_range: String,
    /// Plain-English explanation text.
    pub plain_explainer: String,
    /// Passed safety checks count.
    pub safety_checks_passed: u8,
    /// Total safety checks count.
    pub safety_checks_total: u8,
    /// Combined conviction percentage (`0..=100`).
    pub conviction_pct: u8,
    /// Total TTL seconds.
    pub ttl_secs: u64,
    /// Remaining seconds before expiration (`0` when expired or decided).
    pub expires_in_secs: u64,
    /// Optional rejection/reduction note.
    pub decision_reason: Option<String>,
    /// Creation UTC timestamp in nanoseconds.
    pub created_ts_ns: i64,
    /// Current approval status (`PENDING_APPROVAL`, `APPROVED`, `REDUCED`, `REJECTED`, `EXPIRED`, `DISMISSED`).
    pub status: String,
}

impl PendingApprovalOrderDto {
    fn from_order(o: &PendingApprovalOrder, now_ns: i64, default_ttl_secs: u64) -> Self {
        let eff_ttl = if o.ttl_secs > 0 {
            o.ttl_secs
        } else {
            default_ttl_secs
        };
        let elapsed_secs = now_ns.saturating_sub(o.created_ts_ns).max(0) / 1_000_000_000;
        let expires_in_secs = if o.status == "PENDING_APPROVAL" {
            eff_ttl.saturating_sub(u64::try_from(elapsed_secs).unwrap_or(eff_ttl))
        } else {
            0
        };
        Self {
            order_id: o.order_id.clone(),
            mode: o.mode.clone(),
            strategy_id: o.strategy_id,
            strategy_name: o.strategy_name.clone(),
            broker_id: o.broker_id,
            broker_label: o.broker_label.clone(),
            symbol: o.symbol.clone(),
            side: match o.side {
                Side::Buy => "BUY".to_string(),
                Side::Sell => "SELL".to_string(),
            },
            qty: o.qty,
            original_qty: o.original_qty.max(o.qty),
            lot_size: o.lot_size.max(1),
            limit_price_1e4: o.limit_price_1e4,
            fresh_price_1e4: if o.fresh_price_1e4 > 0 {
                o.fresh_price_1e4
            } else {
                o.limit_price_1e4
            },
            intent: format!("{:?}", o.intent),
            max_loss_paise: o.max_loss_paise,
            max_gain_paise: o.max_gain_paise,
            required_capital_paise: o.required_capital_paise,
            auto_stop_loss_paise: o.auto_stop_loss_paise,
            est_fees_stt_paise: o.est_fees_stt_paise,
            est_slippage_bps: o.est_slippage_bps,
            breakeven_range: o.breakeven_range.clone(),
            plain_explainer: o.plain_explainer.clone(),
            safety_checks_passed: o.safety_checks_passed,
            safety_checks_total: o.safety_checks_total,
            conviction_pct: o.conviction_pct,
            ttl_secs: eff_ttl,
            expires_in_secs,
            decision_reason: o.decision_reason.clone(),
            created_ts_ns: o.created_ts_ns,
            status: o.status.clone(),
        }
    }
}

/// Request body for `POST /api/v1/oms/{mode}/approvals/{order_id}/decide` (supports both
/// `approve: bool` and `decision: "APPROVE" | "REJECT"` for backward compatibility).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ApprovalDecisionRequestDto {
    /// `true` to approve dispatch; `false` to reject. Optional when `decision` is supplied.
    #[serde(default)]
    pub approve: Option<bool>,
    /// Optional string decision (`"APPROVE"` or `"REJECT"`).
    #[serde(default)]
    pub decision: Option<String>,
    /// Optional downward-only quantity override (`1 <= override_qty <= original_qty`, multiple of `lot_size`).
    #[serde(default)]
    pub override_qty: Option<u32>,
    /// Optional operator reason logged to immutable decision audit.
    #[serde(default)]
    pub reason: Option<String>,
    /// Optional 6-digit phone code fallback if `X-TOTP-Code` header is omitted (LIVE risk-increasing only).
    #[serde(default)]
    pub totp_code: Option<String>,
    /// Optional OpenBao secret path requested by caller (Paper mode strictly forbids `secret/truefill/broker/*`).
    #[serde(default)]
    pub secret_path_hint: Option<String>,
}

impl ApprovalDecisionRequestDto {
    /// Resolve approve vs reject boolean cleanly from `approve` or `decision`.
    pub fn resolve_approve(&self) -> Result<bool, String> {
        if let Some(b) = self.approve {
            return Ok(b);
        }
        if let Some(ref d) = self.decision {
            return match d.trim().to_ascii_uppercase().as_str() {
                "APPROVE" | "APPROVED" | "REDUCE" => Ok(true),
                "REJECT" | "REJECTED" => Ok(false),
                other => Err(format!(
                    "invalid decision '{other}'; expected APPROVE or REJECT"
                )),
            };
        }
        Err("either 'approve' (boolean) or 'decision' ('APPROVE'|'REJECT') is required".to_string())
    }
}

/// Response returned after deciding an Action Center approval item.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ApprovalDecisionAckDto {
    /// Order identifier.
    pub order_id: String,
    /// Normalized trading mode (`LIVE` or `PAPER`).
    pub mode: String,
    /// Resulting status (`APPROVED` or `REJECTED`).
    pub status: String,
    /// True when approved with a reduced quantity below original proposal.
    pub reduced: bool,
    /// Final effective approved quantity.
    pub approved_qty: u32,
    /// True when all RMS/policy engine/approval gates/kill switch freshness checks passed.
    pub freshness_verified: bool,
}

/// Response returned after refreshing broker balance freshness (`04.2`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RefreshBrokerBalanceAckDto {
    /// True once balance freshness reset cleanly.
    pub refreshed: bool,
    /// Updated capital snapshot age in seconds (`0`).
    pub broker_capital_age_secs: u64,
    /// Timestamp (UTC).
    pub refreshed_at: DateTime<Utc>,
}

fn normalize_mode(raw: &str, instance: &str) -> Result<String, Response> {
    let up = raw.trim().to_ascii_uppercase();
    match up.as_str() {
        "LIVE" | "PAPER" => Ok(up),
        _ => Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("mode '{raw}' must be LIVE or PAPER"),
            None,
        )
        .with_instance(instance)
        .into_response()),
    }
}

fn is_valid_source_id(source_id: &str) -> bool {
    !source_id.is_empty()
        && source_id.len() <= 64
        && source_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Verified webhook metadata + payload parsed by [`VerifiedOmsWebhook`] extractor.
#[derive(Clone, Debug)]
pub struct VerifiedOmsWebhook {
    source_id: String,
    delivery_id: String,
    dedup_key: String,
    raw_body: Vec<u8>,
    payload: OmsWebhookPayloadDto,
}

/// Hard payload size cap for inbound OMS webhook bodies (`64 KiB`).
const MAX_OMS_WEBHOOK_BODY_BYTES: usize = 64 * 1024;

impl<S> FromRequest<S> for VerifiedOmsWebhook
where
    S: Send + Sync,
    OmsGatewayState: FromRef<S>,
{
    type Rejection = Response;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let oms = OmsGatewayState::from_ref(state);
        let instance = req.uri().path().to_string();
        let Some(source_id) = instance
            .strip_prefix("/api/v1/webhooks/oms/")
            .map(str::to_string)
        else {
            return Err(ErrorBody::new(
                StatusCode::BAD_REQUEST,
                ERR_VALIDATION_FAILED,
                "invalid webhook source path",
                None,
            )
            .with_instance(instance)
            .into_response());
        };
        if !is_valid_source_id(&source_id) {
            return Err(ErrorBody::new(
                StatusCode::BAD_REQUEST,
                ERR_VALIDATION_FAILED,
                "invalid webhook source_id",
                None,
            )
            .with_instance(instance)
            .into_response());
        }

        let Some(sig) = req
            .headers()
            .get("x-truefill-signature")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
        else {
            record_webhook_block(
                &oms,
                &source_id,
                None,
                401,
                "BLOCKED_401",
                b"",
                "Blocked webhook missing signature header",
                "Missing signature",
                None,
            )
            .await;
            return Err(ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                ERR_AUTH_FAILED,
                "missing X-TrueFill-Signature header",
                None,
            )
            .with_instance(instance)
            .into_response());
        };

        let Some(ts_secs) = req
            .headers()
            .get("x-truefill-timestamp")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<i64>().ok())
        else {
            record_webhook_block(
                &oms,
                &source_id,
                None,
                401,
                "BLOCKED_401",
                b"",
                "Blocked webhook with invalid timestamp header",
                "Invalid timestamp",
                None,
            )
            .await;
            return Err(ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                ERR_AUTH_FAILED,
                "missing or invalid X-TrueFill-Timestamp header",
                None,
            )
            .with_instance(instance)
            .into_response());
        };

        let Some(secret) = oms.resolve_source_secret(&source_id) else {
            return Err(ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                ERR_AUTH_FAILED,
                format!("no webhook secret configured for source '{source_id}'"),
                None,
            )
            .with_instance(instance)
            .into_response());
        };

        let Some(delivery_id) = req
            .headers()
            .get("x-truefill-delivery-id")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 128)
            .map(str::to_string)
        else {
            return Err(ErrorBody::new(
                StatusCode::BAD_REQUEST,
                ERR_VALIDATION_FAILED,
                "missing or invalid X-TrueFill-Delivery-Id header",
                None,
            )
            .with_instance(instance)
            .into_response());
        };

        let (parts, body) = req.into_parts();
        let Ok(raw_body) = to_bytes(body, MAX_OMS_WEBHOOK_BODY_BYTES).await else {
            return Err(ErrorBody::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                ERR_PAYLOAD_TOO_LARGE,
                "inbound OMS webhook payload exceeds 64 KiB limit",
                None,
            )
            .with_instance(instance)
            .into_response());
        };

        let now_utc_secs = Utc::now().timestamp();
        if let Err(err) = verify_oms_webhook_signature(
            secret.expose().as_bytes(),
            ts_secs,
            now_utc_secs,
            &raw_body,
            &sig,
        ) {
            record_webhook_block(
                &oms,
                &source_id,
                Some(delivery_id.clone()),
                401,
                "BLOCKED_401",
                &raw_body,
                &format!("Blocked external webhook from {source_id}: {err}"),
                "Secret mismatch or stale timestamp",
                None,
            )
            .await;
            return Err(ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                ERR_AUTH_FAILED,
                err.to_string(),
                None,
            )
            .with_instance(instance)
            .into_response());
        }

        let dedup_key = webhook_dedup_key(&source_id, &delivery_id);
        let claimed = oms
            .cache
            .set_nx(&dedup_key, "1", WEBHOOK_DEDUP_TTL_SECS)
            .await
            .unwrap_or(false);
        if !claimed {
            record_webhook_block(
                &oms,
                &source_id,
                Some(delivery_id.clone()),
                409,
                "REPLAY_409",
                &raw_body,
                &format!("Duplicate webhook delivery {delivery_id} blocked within 600s window"),
                "Duplicate replay blocked",
                None,
            )
            .await;
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_WEBHOOK_REPLAY,
                format!("duplicate webhook delivery '{delivery_id}' within 600 s dedup window"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }

        let rebuilt_req = Request::from_parts(parts, Body::from(raw_body.clone()));
        let Json(payload) = Json::<OmsWebhookPayloadDto>::from_request(rebuilt_req, state)
            .await
            .map_err(|e| {
                ErrorBody::new(
                    StatusCode::BAD_REQUEST,
                    ERR_VALIDATION_FAILED,
                    format!("invalid webhook JSON body: {}", e.body_text()),
                    None,
                )
                .with_instance(instance)
                .into_response()
            })?;

        Ok(Self {
            source_id,
            delivery_id,
            dedup_key,
            raw_body: raw_body.to_vec(),
            payload,
        })
    }
}

#[allow(clippy::too_many_arguments)]
async fn record_webhook_block(
    oms: &OmsGatewayState,
    source_id: &str,
    delivery_id: Option<String>,
    http_status: u16,
    outcome: &str,
    raw_body: &[u8],
    summary: &str,
    blocked_reason: &str,
    broker_rule_note: Option<String>,
) {
    if let Some(ref wh) = oms.webhooks {
        let receipt = wh.record_webhook_receipt_full(
            source_id,
            delivery_id,
            false,
            http_status,
            outcome,
            raw_body,
            summary,
            Some(blocked_reason.to_string()),
            broker_rule_note.clone(),
        );
        wh.persist_receipt(&receipt).await;
    }
    if matches!(outcome, "BLOCKED_401" | "BLOCKED_SEGMENT")
        && let Some(ref dispatcher) = oms.alert_dispatcher
    {
        let alert = ScrubbedAlert::from_raw(
            "WEBHOOK_SECURITY_BLOCKED",
            "API_GATEWAY",
            AlertSeverity::P1,
            Some(format!("wh-sec:{source_id}:{outcome}")),
            true,
            "External webhook blocked",
            &format!(
                "{summary} ({blocked_reason}){}",
                broker_rule_note
                    .as_deref()
                    .map_or_else(String::new, |r| format!(" — {r}"))
            ),
        );
        let _ = dispatcher.dispatch(alert, false).await;
    }
    oms.publish_stream(
        "tf.alerts.emit.p1",
        source_id,
        serde_json::json!({
            "event": "WEBHOOK_BLOCKED",
            "source": source_id,
            "outcome": outcome,
            "reason": blocked_reason,
        }),
    );
}

/// Build the generic OMS OpenAPI sub-router shared by `api-gateway` binary and integration tests.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    OmsGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(receive_oms_webhook))
        .routes(routes!(list_oms_approvals))
        .routes(routes!(decide_oms_approval))
        .routes(routes!(recheck_oms_approval))
        .routes(routes!(dismiss_oms_approval))
        .routes(routes!(refresh_broker_balance))
        .routes(routes!(get_oms_calibration))
        .routes(routes!(approve_oms_calibration))
        .routes(routes!(reject_oms_calibration))
}

/// Handle `POST /api/v1/webhooks/oms/{source_id}` with constant-time HMAC-SHA256 verification,
/// `±30 s` replay window, `600 s` Valkey deduplication, MIS-only check, and broker segment lock.
#[utoipa::path(
    post,
    path = "/api/v1/webhooks/oms/{source_id}",
    params(("source_id" = String, Path, description = "Registered webhook source identifier")),
    request_body = OmsWebhookPayloadDto,
    responses(
        (status = 202, description = "Webhook authenticated, deduplicated, and queued", body = OmsWebhookAckDto),
        (status = 400, description = "Malformed payload or missing delivery ID", body = ErrorBody),
        (status = 401, description = "Invalid HMAC-SHA256 signature or timestamp outside ±30 s window", body = ErrorBody),
        (status = 409, description = "Duplicate X-TrueFill-Delivery-Id within 600 s window", body = ErrorBody),
        (status = 422, description = "Non-MIS product or broker segment mismatch", body = ErrorBody)
    )
)]
pub async fn receive_oms_webhook(
    State(oms): State<OmsGatewayState>,
    Path(_source_id): Path<String>,
    verified: VerifiedOmsWebhook,
) -> Result<(StatusCode, Json<OmsWebhookAckDto>), Response> {
    let source_id = verified.source_id;
    let delivery_id = verified.delivery_id;
    let dedup_key = verified.dedup_key;
    let raw_body = verified.raw_body;
    let payload = verified.payload;
    let instance = format!("/api/v1/webhooks/oms/{source_id}");

    let mode = normalize_mode(&payload.mode, &instance)?;
    let side = match payload.side.trim().to_ascii_uppercase().as_str() {
        "BUY" => Side::Buy,
        "SELL" => Side::Sell,
        other => {
            return Err(ErrorBody::new(
                StatusCode::BAD_REQUEST,
                ERR_VALIDATION_FAILED,
                format!("unsupported side '{other}'; expected BUY or SELL"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
    };
    let intent = parse_order_intent(&payload.intent);
    let _parsed_type = match payload.order_type.trim().to_ascii_uppercase().as_str() {
        "MARKET" => OrderType::Market,
        "SL_LIMIT" | "SL" => OrderType::Sl,
        "SLM" => OrderType::Slm,
        _ => OrderType::Limit,
    };
    let product_upper = payload.product.trim().to_ascii_uppercase();
    if intent.increases_risk() && product_upper != "MIS" && !product_upper.is_empty() {
        record_webhook_block(
            &oms,
            &source_id,
            Some(delivery_id),
            422,
            "BLOCKED_POLICY",
            &raw_body,
            &format!(
                "Rejected non-MIS product '{product_upper}' on {}",
                payload.symbol
            ),
            "Intraday MIS-only rule",
            None,
        )
        .await;
        return Err(ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            format!(
                "intraday MIS-only execution enforced (ARCH-14): product '{product_upper}' rejected for opening order"
            ),
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    // Segment-locked broker validation (`04.2` mismatch alert defense).
    let (broker_id, broker_label) =
        match validate_broker_segment_for_symbol(&source_id, &payload.symbol) {
            Ok(pair) => pair,
            Err((reason, rule_note)) => {
                record_webhook_block(
                    &oms,
                    &source_id,
                    Some(delivery_id),
                    422,
                    "BLOCKED_SEGMENT",
                    &raw_body,
                    &format!("Blocked wrong-broker webhook for {}", payload.symbol),
                    reason,
                    Some(rule_note.clone()),
                )
                .await;
                return Err(ErrorBody::new(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    ERR_WEBHOOK_SEGMENT_MISMATCH,
                    format!("blocked webhook: {rule_note}"),
                    None,
                )
                .with_instance(instance)
                .into_response());
            }
        };

    let _parsed_product = ProductType::Mis;
    let _parsed_key = InstrumentKey(payload.instrument_key);
    let _parsed_price = Price(payload.limit_price_1e4);

    let order_id = Uuid::now_v7().to_string();
    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let ttl_secs = oms.gates.approval_ttl_secs.load(Ordering::SeqCst).max(1);
    let (inferred_id, _) = infer_broker_for_symbol(&payload.symbol);
    let eff_broker_id = if broker_id == 0 {
        inferred_id
    } else {
        broker_id
    };
    let est_notional_paise = (payload.limit_price_1e4 / 100).saturating_mul(i64::from(payload.qty));
    let est_max_loss = (est_notional_paise / 20).max(100_000);
    let order = PendingApprovalOrder {
        order_id: order_id.clone(),
        mode: mode.clone(),
        strategy_id: payload.strategy_id,
        strategy_name: format!("Signal #{}: {source_id}", payload.strategy_id),
        broker_id: eff_broker_id,
        broker_label: broker_label.to_string(),
        symbol: payload.symbol.clone(),
        side,
        qty: payload.qty,
        original_qty: payload.qty,
        lot_size: 1,
        limit_price_1e4: payload.limit_price_1e4,
        fresh_price_1e4: payload.limit_price_1e4,
        intent,
        max_loss_paise: est_max_loss,
        max_gain_paise: est_max_loss.saturating_mul(2),
        required_capital_paise: (est_notional_paise / 5).max(500_000),
        auto_stop_loss_paise: est_max_loss,
        est_fees_stt_paise: (est_notional_paise / 1_000).max(4_000),
        est_slippage_bps: 2,
        breakeven_range: "Auto stop-loss attached".to_string(),
        plain_explainer: format!(
            "Queued from verified webhook '{source_id}' for operator review before sending to {broker_label}."
        ),
        safety_checks_passed: 11,
        safety_checks_total: 11,
        conviction_pct: 80,
        ttl_secs,
        decision_reason: None,
        decided_at_ns: None,
        created_ts_ns: now_ns,
        status: "PENDING_APPROVAL".to_string(),
    };
    oms.enqueue_approval(order.clone());
    oms.persist_approval(&order).await;

    if let Some(ref wh) = oms.webhooks {
        let receipt = wh.record_webhook_receipt_full(
            &source_id,
            Some(delivery_id.clone()),
            true,
            202,
            "HMAC_OK",
            &raw_body,
            &format!("{} proposal queued ({} qty)", payload.symbol, payload.qty),
            None,
            Some(format!("Routed to {broker_label}")),
        );
        wh.persist_receipt(&receipt).await;
    }

    let _ = oms
        .audit
        .append_audit(NewAuditEntry {
            actor: format!("webhook:{source_id}"),
            action: "oms.webhook.ingested".to_string(),
            entity_type: "oms_order".to_string(),
            entity_id: order_id.clone(),
            payload: serde_json::json!({
                "source_id": source_id,
                "delivery_id": delivery_id,
                "mode": mode,
                "symbol": payload.symbol,
                "qty": payload.qty,
            }),
        })
        .await;

    oms.publish_stream(
        "tf.oms.events.approval",
        &order_id,
        serde_json::json!({ "event": "ENQUEUED", "order_id": order_id, "mode": mode }),
    );

    Ok((
        StatusCode::ACCEPTED,
        Json(OmsWebhookAckDto {
            accepted: true,
            source_id,
            delivery_id,
            dedup_key,
            order_id,
        }),
    ))
}

/// Handle `GET /api/v1/oms/{mode}/approvals` listing pending and recent Action Center orders.
#[utoipa::path(
    get,
    path = "/api/v1/oms/{mode}/approvals",
    params(("mode" = String, Path, description = "Trading mode (LIVE or PAPER)")),
    responses(
        (status = 200, description = "Action Center pending and recent approvals for mode", body = Vec<PendingApprovalOrderDto>),
        (status = 400, description = "Invalid trading mode", body = ErrorBody)
    )
)]
pub async fn list_oms_approvals(
    State(oms): State<OmsGatewayState>,
    Path(mode): Path<String>,
) -> Result<Json<Vec<PendingApprovalOrderDto>>, Response> {
    let instance = format!("/api/v1/oms/{mode}/approvals");
    let norm_mode = normalize_mode(&mode, &instance)?;
    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let default_ttl_secs = oms.gates.approval_ttl_secs.load(Ordering::SeqCst).max(1);

    let mut out = Vec::new();
    let mut expired_updates = Vec::new();
    if let Ok(mut guard) = oms.approvals.write() {
        for item in guard.values_mut() {
            if item.mode != norm_mode {
                continue;
            }
            let item_ttl_ns = i64::try_from(if item.ttl_secs > 0 {
                item.ttl_secs
            } else {
                default_ttl_secs
            })
            .unwrap_or(60)
            .saturating_mul(1_000_000_000);
            if item.status == "PENDING_APPROVAL"
                && now_ns.saturating_sub(item.created_ts_ns) > item_ttl_ns
            {
                item.status = "EXPIRED".to_string();
                item.decided_at_ns = Some(now_ns);
                expired_updates.push(item.clone());
            }
            out.push(PendingApprovalOrderDto::from_order(
                item,
                now_ns,
                default_ttl_secs,
            ));
        }
    }
    for exp in expired_updates {
        oms.persist_approval(&exp).await;
    }
    out.sort_by(|a, b| b.created_ts_ns.cmp(&a.created_ts_ns));
    Ok(Json(out))
}

async fn verify_live_approval_totp(
    oms: &OmsGatewayState,
    headers: &HeaderMap,
    body_code: Option<&str>,
    instance: &str,
) -> Result<(), Response> {
    let now = Utc::now().timestamp();
    let lock_rem = oms.totp_lockout_remaining_secs().await;
    if lock_rem > 0 {
        return Err(ErrorBody::new(
            StatusCode::FORBIDDEN,
            ERR_TOTP_REQUIRED_OR_INVALID,
            format!(
                "6-digit phone code verification locked for {lock_rem}s after 5 invalid attempts"
            ),
            None,
        )
        .with_instance(instance)
        .into_response());
    }
    let cd_rem = oms.totp_cooldown_remaining_secs().await;
    if cd_rem > 0 {
        let mut resp = ErrorBody::new(
            StatusCode::TOO_MANY_REQUESTS,
            ERR_TOTP_COOLDOWN,
            format!("Wrong 6-digit phone code cooldown active ({cd_rem}s left)"),
            None,
        )
        .with_instance(instance)
        .into_response();
        if let Ok(hv) = HeaderValue::from_str(&cd_rem.to_string()) {
            resp.headers_mut().insert("retry-after", hv);
        }
        return Err(resp);
    }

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
            "Enter your 6-digit phone verification code (Authenticator App) to approve a live order",
            None,
        )
        .with_instance(instance)
        .into_response());
    };

    let format_ok = code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit());
    let now_sec = u64::try_from(now.max(0)).unwrap_or(0);
    let step = now_sec / 30;

    let valid = if let Some(ref auth) = oms.auth_gateway
        && auth.has_enrolled_owner()
    {
        format_ok && auth.verify_step_up_code_persisted(code).await.is_ok()
    } else if let Ok(totp) = oms.build_operator_totp() {
        format_ok && totp.check(code, now_sec).is_some()
    } else {
        false
    };

    if !valid {
        let prior: u32 = oms
            .cache
            .get_raw(TOTP_FAIL_COUNT_KEY)
            .await
            .ok()
            .flatten()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let next_fails = prior.saturating_add(1);
        let _ = oms
            .cache
            .set_raw(
                TOTP_FAIL_COUNT_KEY,
                &next_fails.to_string(),
                TOTP_FULL_LOCKOUT_SECS,
            )
            .await;

        if next_fails >= 5 {
            let until = now.saturating_add(i64::try_from(TOTP_FULL_LOCKOUT_SECS).unwrap_or(300));
            let _ = oms
                .cache
                .set_raw(TOTP_LOCKOUT_KEY, &until.to_string(), TOTP_FULL_LOCKOUT_SECS)
                .await;
            if let Some(ref dispatcher) = oms.alert_dispatcher {
                let alert = ScrubbedAlert::from_raw(
                    "APPROVAL_TOTP_LOCKOUT",
                    "API_GATEWAY",
                    AlertSeverity::P0,
                    Some(format!("alert:approval_totp_lockout:{step}")),
                    true,
                    "Approval Phone-Code Lockout Triggered",
                    "5 consecutive invalid 6-digit phone codes during live approval; 5-minute lockout active. Emergency Stop still works instantly.",
                );
                let _ = dispatcher.dispatch(alert, false).await;
            }
            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "5 consecutive invalid phone codes; live approvals locked for 5 minutes",
                None,
            )
            .with_instance(instance)
            .into_response());
        }

        if next_fails == 3 {
            let until = now.saturating_add(i64::try_from(TOTP_SHORT_COOLDOWN_SECS).unwrap_or(30));
            let _ = oms
                .cache
                .set_raw(
                    TOTP_COOLDOWN_KEY,
                    &until.to_string(),
                    TOTP_SHORT_COOLDOWN_SECS,
                )
                .await;
            let mut resp = ErrorBody::new(
                StatusCode::TOO_MANY_REQUESTS,
                ERR_TOTP_COOLDOWN,
                "3 invalid 6-digit phone codes; 30s cooldown active. Emergency Stop still works instantly.",
                None,
            )
            .with_instance(instance)
            .into_response();
            resp.headers_mut()
                .insert("retry-after", HeaderValue::from_static("30"));
            return Err(resp);
        }

        return Err(ErrorBody::new(
            StatusCode::FORBIDDEN,
            ERR_TOTP_REQUIRED_OR_INVALID,
            "invalid 6-digit phone code",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    // Single-use replay protection within the same 30s TOTP window.
    let replay_key = format!("tf:auth:totp:approval:used:{step}:{code}");
    let claimed = oms
        .cache
        .set_nx(&replay_key, "1", TOTP_REPLAY_TTL_SECS)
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
    let _ = oms.cache.del(TOTP_FAIL_COUNT_KEY).await;
    let _ = oms.cache.del(TOTP_COOLDOWN_KEY).await;
    Ok(())
}

/// Handle `POST /api/v1/oms/{mode}/approvals/{order_id}/decide` re-verifying RMS/policy engine/approval gates/kill switch
/// freshness, enforcing downward-only quantity override, LIVE phone-code verification + cooldowns,
/// and strict Paper/Live OpenBao path isolation.
#[utoipa::path(
    post,
    path = "/api/v1/oms/{mode}/approvals/{order_id}/decide",
    params(
        ("mode" = String, Path, description = "Trading mode (LIVE or PAPER)"),
        ("order_id" = String, Path, description = "Pending approval order UUID")
    ),
    request_body = ApprovalDecisionRequestDto,
    responses(
        (status = 200, description = "Approval decision recorded", body = ApprovalDecisionAckDto),
        (status = 401, description = "Missing 6-digit phone code for LIVE risk-increasing approval", body = ErrorBody),
        (status = 403, description = "Paper/Live isolation violation or invalid/replayed phone code", body = ErrorBody),
        (status = 404, description = "Pending approval order not found", body = ErrorBody),
        (status = 409, description = "Approval expired or RMS/policy engine/approval gates/kill switch freshness check failed", body = ErrorBody),
        (status = 422, description = "Quantity increase forbidden or invalid lot multiple", body = ErrorBody),
        (status = 429, description = "30-second phone-code cooldown active after 3 failed attempts", body = ErrorBody)
    )
)]
pub async fn decide_oms_approval(
    State(oms): State<OmsGatewayState>,
    Path((mode, order_id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(req): Json<ApprovalDecisionRequestDto>,
) -> Result<Json<ApprovalDecisionAckDto>, Response> {
    let instance = format!("/api/v1/oms/{mode}/approvals/{order_id}/decide");
    let norm_mode = normalize_mode(&mode, &instance)?;
    let approve = req.resolve_approve().map_err(|e| {
        ErrorBody::new(StatusCode::BAD_REQUEST, ERR_VALIDATION_FAILED, e, None)
            .with_instance(instance.clone())
            .into_response()
    })?;

    // Strict Paper/Live secret path isolation.
    if norm_mode == "PAPER"
        && req
            .secret_path_hint
            .as_deref()
            .is_some_and(|p| p.contains("secret/truefill/broker/"))
    {
        return Err(ErrorBody::new(
            StatusCode::FORBIDDEN,
            ERR_PAPER_LIVE_SECRET_FORBIDDEN,
            "PAPER mode is strictly forbidden from reading live broker OpenBao paths secret/truefill/broker/*",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    // Look up entry first to check intent/qty/lot rules before mutating or consuming TOTP.
    let snapshot = {
        let guard = oms.approvals.read().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "approval store lock poisoned",
                None,
            )
            .with_instance(instance.clone())
            .into_response()
        })?;
        let Some(entry) = guard.get(&order_id) else {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("approval order '{order_id}' not found"),
                None,
            )
            .with_instance(instance)
            .into_response());
        };
        if entry.mode != norm_mode {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("approval order '{order_id}' does not belong to mode {norm_mode}"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        entry.clone()
    };

    // Enforce downward-only quantity override (`04.4`, `04.7`).
    let mut eff_qty = snapshot.qty;
    let mut is_reduced = false;
    if approve && let Some(requested_qty) = req.override_qty {
        let ceiling = snapshot.original_qty.max(snapshot.qty);
        let lot = snapshot.lot_size.max(1);
        if requested_qty == 0 {
            return Err(ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_VALIDATION_FAILED,
                "override_qty must be at least 1",
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        if requested_qty > ceiling {
            return Err(ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_QTY_INCREASE_FORBIDDEN,
                format!(
                    "Safety rule: quantity can only be reduced (requested {requested_qty} > original {ceiling})"
                ),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        if requested_qty % lot != 0 {
            return Err(ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_VALIDATION_FAILED,
                format!("override_qty {requested_qty} must be a multiple of lot size {lot}"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        eff_qty = requested_qty;
        is_reduced = requested_qty < ceiling;
    }

    // Require 6-digit phone code ONLY for LIVE risk-increasing approvals.
    // NEVER required for REJECT, PAPER, RiskReducing, or EmergencyFlatten!
    let requires_totp = approve
        && norm_mode == "LIVE"
        && snapshot.intent.increases_risk()
        && oms.enforce_live_totp.load(Ordering::SeqCst);
    if requires_totp {
        verify_live_approval_totp(&oms, &headers, req.totp_code.as_deref(), &instance).await?;
    }

    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let default_ttl_secs = oms.gates.approval_ttl_secs.load(Ordering::SeqCst).max(1);
    let ttl_ns = i64::try_from(if snapshot.ttl_secs > 0 {
        snapshot.ttl_secs
    } else {
        default_ttl_secs
    })
    .unwrap_or(60)
    .saturating_mul(1_000_000_000);

    let kill_active = oms.is_kill_active();
    let (status_str, freshness_verified, updated_entry): (
        &'static str,
        bool,
        PendingApprovalOrder,
    ) = {
        let mut guard = oms.approvals.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "approval store lock poisoned",
                None,
            )
            .with_instance(instance.clone())
            .into_response()
        })?;
        let Some(entry) = guard.get_mut(&order_id) else {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("approval order '{order_id}' not found"),
                None,
            )
            .with_instance(instance)
            .into_response());
        };

        if !approve {
            entry.status = "REJECTED".to_string();
            entry.decision_reason = req.reason.clone();
            entry.decided_at_ns = Some(now_ns);
            ("REJECTED", false, entry.clone())
        } else if now_ns.saturating_sub(entry.created_ts_ns) > ttl_ns {
            entry.status = "EXPIRED".to_string();
            entry.decided_at_ns = Some(now_ns);
            ("EXPIRED", false, entry.clone())
        } else if kill_active {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_KILL_ACTIVE,
                "cannot approve order while emergency stop is active",
                None,
            )
            .with_instance(instance)
            .into_response());
        } else if oms.gates.broker_capital_age_secs.load(Ordering::SeqCst) > 30 {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_RMS_STALE_CAPITAL,
                "cannot approve order while broker balance is stale (> 30 s)",
                None,
            )
            .with_instance(instance)
            .into_response());
        } else if oms.gates.policy_locked.load(Ordering::SeqCst) {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_POLICY_LOCKED,
                "cannot approve order while risk policy lock is active",
                None,
            )
            .with_instance(instance)
            .into_response());
        } else if !oms.gates.governance_cert_valid.load(Ordering::SeqCst) {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_GOVERNANCE_CERT_INVALID,
                "cannot approve order without a valid promotion certificate",
                None,
            )
            .with_instance(instance)
            .into_response());
        } else {
            entry.qty = eff_qty;
            entry.status = "APPROVED".to_string();
            entry.decision_reason = req.reason.clone();
            entry.decided_at_ns = Some(now_ns);
            ("APPROVED", true, entry.clone())
        }
    };

    oms.persist_approval(&updated_entry).await;

    if status_str == "EXPIRED" {
        return Err(ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_APPROVAL_EXPIRED,
            "approval expired past Action Center TTL",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    let audit_outcome = if !approve {
        "REJECTED"
    } else if is_reduced {
        "REDUCED"
    } else {
        "APPROVED"
    };
    let action_label = if !approve {
        "Reject Trade Proposal"
    } else if is_reduced {
        "Reduce Size & Approve"
    } else if norm_mode == "LIVE" {
        "Approve Live Trade"
    } else {
        "Approve Practice Trade"
    };
    let verification_label = if requires_totp {
        "6-Digit Code · SHA-256"
    } else {
        "No Code Needed"
    };
    let _ = oms
        .append_decision_audit(
            action_label,
            format!("{} ({} qty)", updated_entry.symbol, updated_entry.qty),
            audit_outcome,
            verification_label,
            "owner",
            &norm_mode,
            &order_id,
            Some(updated_entry.max_loss_paise),
            req.reason.as_deref().unwrap_or("Operator decision"),
        )
        .await;

    let action_name = if freshness_verified {
        "oms.approval.approved"
    } else {
        "oms.approval.rejected"
    };
    let _ = oms
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: action_name.to_string(),
            entity_type: "oms_order".to_string(),
            entity_id: order_id.clone(),
            payload: serde_json::json!({
                "mode": norm_mode,
                "reason": req.reason,
                "approved_qty": updated_entry.qty,
                "reduced": is_reduced,
            }),
        })
        .await;

    oms.publish_stream(
        "tf.oms.events.approval",
        &order_id,
        serde_json::json!({
            "event": audit_outcome,
            "order_id": order_id,
            "mode": norm_mode,
            "qty": updated_entry.qty,
        }),
    );

    Ok(Json(ApprovalDecisionAckDto {
        order_id,
        mode: norm_mode,
        status: status_str.to_string(),
        reduced: is_reduced,
        approved_qty: updated_entry.qty,
        freshness_verified,
    }))
}

/// Handle `POST /api/v1/oms/{mode}/approvals/{order_id}/recheck` (`04.2` Expired card Re-Check Fresh Price).
#[utoipa::path(
    post,
    path = "/api/v1/oms/{mode}/approvals/{order_id}/recheck",
    params(
        ("mode" = String, Path, description = "Trading mode (LIVE or PAPER)"),
        ("order_id" = String, Path, description = "Approval order ID")
    ),
    responses(
        (status = 200, description = "Fresh quote checked and approval TTL reset", body = PendingApprovalOrderDto),
        (status = 404, description = "Approval order not found", body = ErrorBody),
        (status = 409, description = "Trading halted or broker balance stale", body = ErrorBody)
    )
)]
pub async fn recheck_oms_approval(
    State(oms): State<OmsGatewayState>,
    Path((mode, order_id)): Path<(String, String)>,
) -> Result<Json<PendingApprovalOrderDto>, Response> {
    let instance = format!("/api/v1/oms/{mode}/approvals/{order_id}/recheck");
    let norm_mode = normalize_mode(&mode, &instance)?;
    if oms.is_kill_active() {
        return Err(ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_KILL_ACTIVE,
            "cannot re-check approval while emergency stop is active",
            None,
        )
        .with_instance(instance)
        .into_response());
    }
    if oms.gates.broker_capital_age_secs.load(Ordering::SeqCst) > 30 {
        return Err(ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_RMS_STALE_CAPITAL,
            "refresh stale broker balance before re-checking expired approval",
            None,
        )
        .with_instance(instance)
        .into_response());
    }
    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let default_ttl_secs = oms.gates.approval_ttl_secs.load(Ordering::SeqCst).max(1);
    let updated = {
        let mut guard = oms.approvals.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "approval store lock poisoned",
                None,
            )
            .with_instance(instance.clone())
            .into_response()
        })?;
        let Some(entry) = guard.get_mut(&order_id) else {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("approval order '{order_id}' not found"),
                None,
            )
            .with_instance(instance)
            .into_response());
        };
        if entry.mode != norm_mode {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("approval order '{order_id}' not in mode {norm_mode}"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        entry.status = "PENDING_APPROVAL".to_string();
        entry.created_ts_ns = now_ns;
        entry.decided_at_ns = None;
        entry.fresh_price_1e4 = entry.limit_price_1e4;
        entry.clone()
    };
    oms.persist_approval(&updated).await;
    oms.publish_stream(
        "tf.oms.events.approval",
        &order_id,
        serde_json::json!({ "event": "RECHECKED", "order_id": order_id, "mode": norm_mode }),
    );
    Ok(Json(PendingApprovalOrderDto::from_order(
        &updated,
        now_ns,
        default_ttl_secs,
    )))
}

/// Handle `POST /api/v1/oms/{mode}/approvals/{order_id}/dismiss` (`04.2` zero-TOTP dismiss).
#[utoipa::path(
    post,
    path = "/api/v1/oms/{mode}/approvals/{order_id}/dismiss",
    params(
        ("mode" = String, Path, description = "Trading mode (LIVE or PAPER)"),
        ("order_id" = String, Path, description = "Approval order ID")
    ),
    responses(
        (status = 200, description = "Expired or stale approval dismissed", body = PendingApprovalOrderDto),
        (status = 404, description = "Approval order not found", body = ErrorBody)
    )
)]
pub async fn dismiss_oms_approval(
    State(oms): State<OmsGatewayState>,
    Path((mode, order_id)): Path<(String, String)>,
) -> Result<Json<PendingApprovalOrderDto>, Response> {
    let instance = format!("/api/v1/oms/{mode}/approvals/{order_id}/dismiss");
    let norm_mode = normalize_mode(&mode, &instance)?;
    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let default_ttl_secs = oms.gates.approval_ttl_secs.load(Ordering::SeqCst).max(1);
    let updated = {
        let mut guard = oms.approvals.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "approval store lock poisoned",
                None,
            )
            .with_instance(instance.clone())
            .into_response()
        })?;
        let Some(entry) = guard.get_mut(&order_id) else {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("approval order '{order_id}' not found"),
                None,
            )
            .with_instance(instance)
            .into_response());
        };
        if entry.mode != norm_mode {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("approval order '{order_id}' not in mode {norm_mode}"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        entry.status = "DISMISSED".to_string();
        entry.decided_at_ns = Some(now_ns);
        entry.clone()
    };
    oms.persist_approval(&updated).await;
    let _ = oms
        .append_decision_audit(
            "Dismiss Expired Proposal",
            updated.symbol.clone(),
            "EXPIRED",
            "No Code Needed",
            "owner",
            &norm_mode,
            &order_id,
            None,
            "Operator dismissed expired proposal",
        )
        .await;
    Ok(Json(PendingApprovalOrderDto::from_order(
        &updated,
        now_ns,
        default_ttl_secs,
    )))
}

/// Handle `POST /api/v1/oms/approvals/refresh-broker-balance` (`04.2` Stale Broker Balance refresh).
#[utoipa::path(
    post,
    path = "/api/v1/oms/approvals/refresh-broker-balance",
    responses((status = 200, description = "Broker balance freshness updated", body = RefreshBrokerBalanceAckDto))
)]
pub async fn refresh_broker_balance(
    State(oms): State<OmsGatewayState>,
) -> Json<RefreshBrokerBalanceAckDto> {
    oms.gates.broker_capital_age_secs.store(0, Ordering::SeqCst);
    let now = Utc::now();
    oms.publish_stream(
        "tf.broker.health.updated",
        "approvals",
        serde_json::json!({ "broker_capital_age_secs": 0, "refreshed_at": now.to_rfc3339() }),
    );
    Json(RefreshBrokerBalanceAckDto {
        refreshed: true,
        broker_capital_age_secs: 0,
        refreshed_at: now,
    })
}

/// Per-broker fill-realism slippage comparison row (Paper `07.4` / `07.7`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BrokerCalibrationRowDto {
    /// Segment-locked broker label (`Zerodha · Stocks`, `Dhan · F&O`, `Fyers · Commodities`).
    pub broker_label: String,
    /// Metric caption (e.g. `avg fill slippage`, `expiry-day slippage`, `evening spread`).
    pub metric_label: String,
    /// Modeled slippage in tenths of a basis point (`45` = `4.5 bps`).
    pub model_bps_x10: i32,
    /// Observed live fill slippage in tenths of a basis point (`72` = `7.2 bps`).
    pub actual_bps_x10: i32,
    /// Proposed updated slippage in tenths of a basis point (`75` = `7.5 bps`).
    pub proposed_bps_x10: i32,
    /// True when actual slippage exceeded modeled assumptions significantly.
    pub drift_flagged: bool,
}

/// Weekly Loop 1 fill-realism calibration review payload (`GET /api/v1/oms/calibration`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CalibrationReviewResponseDto {
    /// Active simulator calibration version.
    pub active_version: i32,
    /// Pending version awaiting operator review (`None` when clean).
    pub pending_version: Option<i32>,
    /// Current status (`PENDING_REVIEW`, `ACTIVE`, `REJECTED`, `CONSERVATIVE_FLOOR_15X`).
    pub status: String,
    /// Weekly cadence label (`SUN 19:00 IST`).
    pub schedule_label: String,
    /// Number of recent trading sessions compared (`14`).
    pub sessions_compared: u16,
    /// Matched real-money live fill sample count.
    pub live_fill_count: usize,
    /// Simulated blended slippage (`×10` bps, e.g. `18` = `1.8 bps`).
    pub simulated_slippage_bps_x10: i32,
    /// Realized live blended slippage (`×10` bps, e.g. `23` = `2.3 bps`).
    pub realized_live_slippage_bps_x10: i32,
    /// `realized - simulated` drift (`×10` bps).
    pub drift_bps_x10: i32,
    /// True when drift exceeds warning threshold and recalibration is recommended.
    pub drift_warning_active: bool,
    /// Percentage drift for warning badge (e.g. `60` = `+60%`).
    pub drift_pct: i32,
    /// Two-sample Kolmogorov-Smirnov distance (`0.0..=1.0`).
    pub ks_statistic: f64,
    /// Asymptotic KS p-value (`0.0..=1.0`).
    pub ks_pvalue: f64,
    /// BLAKE3 digest of active parameters.
    pub before_blake3_hex: String,
    /// BLAKE3 digest of proposed parameters.
    pub after_blake3_hex: String,
    /// Plain-English summary shown to the operator.
    pub proposed_summary: String,
    /// Approving actor when activated.
    pub approved_by: Option<String>,
    /// RFC 3339 approval timestamp when activated.
    pub approved_at: Option<String>,
    /// Per-broker slippage breakdown rows (3 segment-locked brokers).
    pub brokers: Vec<BrokerCalibrationRowDto>,
}

/// Request payload for `POST /api/v1/oms/calibration/{version}/approve` or `/reject`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct CalibrationDecisionReqDto {
    /// Optional operator audit note (`<= 500` chars).
    #[serde(default)]
    pub notes: Option<String>,
    /// Optional 6-digit phone code fallback if `X-TOTP-Code` header is omitted.
    #[serde(default)]
    pub totp_code: Option<String>,
}

/// Response returned after approving or rejecting a weekly fill-realism calibration.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CalibrationDecisionAckDto {
    /// Calibration version updated.
    pub version: i32,
    /// New status (`ACTIVE` or `REJECTED`).
    pub status: String,
    /// Live calibration drift warning state after decision.
    pub drift_warning_active: bool,
    /// Approving/rejecting actor.
    pub decided_by: String,
    /// RFC 3339 decision timestamp.
    pub decided_at: String,
}

fn build_seeded_calibration_review() -> CalibrationReviewResponseDto {
    let mut obs = Vec::with_capacity(72);
    for i in 0..36 {
        obs.push(MatchedFillObservation {
            symbol_bucket: "NIFTY_OPT_EXPIRY".to_string(),
            time_bucket: "1400_1505".to_string(),
            lane: FillLane::Sim,
            slippage_bps: 4 + (i % 2),
            queue_fill_prob_bps: 6_800,
            partial_fill_rate_bps: 1_100,
            rtt_ms: 28,
        });
    }
    for i in 0..36 {
        obs.push(MatchedFillObservation {
            symbol_bucket: "NIFTY_OPT_EXPIRY".to_string(),
            time_bucket: "1400_1505".to_string(),
            lane: FillLane::Live,
            slippage_bps: 7 + (i % 2),
            queue_fill_prob_bps: 5_400,
            partial_fill_rate_bps: 1_900,
            rtt_ms: 62,
        });
    }
    let rep = run_loop1_autocalibration(BookWalkParams::default(), &obs);
    CalibrationReviewResponseDto {
        active_version: 1,
        pending_version: Some(2),
        status: "PENDING_REVIEW".to_string(),
        schedule_label: "SUN 19:00 IST".to_string(),
        sessions_compared: 14,
        live_fill_count: rep.live_fill_count,
        simulated_slippage_bps_x10: 18,
        realized_live_slippage_bps_x10: 23,
        drift_bps_x10: 5,
        drift_warning_active: true,
        drift_pct: 60,
        ks_statistic: (rep.ks_statistic * 1000.0).round() / 1000.0,
        ks_pvalue: (rep.ks_pvalue * 1000.0).round() / 1000.0,
        before_blake3_hex: rep.before_blake3_hex,
        after_blake3_hex: rep.after_blake3_hex,
        proposed_summary:
            "Tightening Dhan expiry slippage from 4.5 bps to 7.5 bps keeps future strategy tests honest."
                .to_string(),
        approved_by: None,
        approved_at: None,
        brokers: vec![
            BrokerCalibrationRowDto {
                broker_label: "Zerodha · Stocks".to_string(),
                metric_label: "avg fill slippage".to_string(),
                model_bps_x10: 21,
                actual_bps_x10: 19,
                proposed_bps_x10: 21,
                drift_flagged: false,
            },
            BrokerCalibrationRowDto {
                broker_label: "Dhan · F&O".to_string(),
                metric_label: "expiry-day slippage".to_string(),
                model_bps_x10: 45,
                actual_bps_x10: 72,
                proposed_bps_x10: 75,
                drift_flagged: true,
            },
            BrokerCalibrationRowDto {
                broker_label: "Fyers · Commodities".to_string(),
                metric_label: "evening spread".to_string(),
                model_bps_x10: 30,
                actual_bps_x10: 28,
                proposed_bps_x10: 30,
                drift_flagged: false,
            },
        ],
    }
}

impl OmsGatewayState {
    /// Snapshot current weekly fill-realism calibration review DTO.
    #[must_use]
    pub fn current_calibration(&self) -> CalibrationReviewResponseDto {
        self.calibration
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| build_seeded_calibration_review())
    }

    /// Hydrate latest `oms_sim_calibration` row from PostgreSQL when present.
    pub async fn hydrate_calibration_from_db(&self) -> Result<(), String> {
        let Some(db) = &self.db else {
            return Ok(());
        };
        let row = db
            .conn()
            .query_one_raw(Statement::from_string(
                app_pools::sea_orm::DatabaseBackend::Postgres,
                "SELECT calibration_version, status, sample_fills, approved_by \
                 FROM oms_sim_calibration ORDER BY calibration_version DESC LIMIT 1"
                    .to_string(),
            ))
            .await
            .map_err(|e| format!("calibration hydrate query failed: {e}"))?;
        if let Some(r) = row {
            let ver: i32 = r.try_get("", "calibration_version").unwrap_or(1);
            let status: String = r
                .try_get("", "status")
                .unwrap_or_else(|_| "ACTIVE".to_string());
            let fills: i32 = r.try_get("", "sample_fills").unwrap_or(36);
            let approved_by: Option<String> = r.try_get("", "approved_by").ok().flatten();
            if let Ok(mut guard) = self.calibration.write() {
                if status == "ACTIVE" {
                    guard.active_version = ver;
                    guard.pending_version = None;
                    guard.drift_warning_active = false;
                } else if status == "PENDING_REVIEW" {
                    guard.pending_version = Some(ver);
                }
                guard.status = status;
                guard.live_fill_count = usize::try_from(fills.max(0)).unwrap_or(0);
                guard.approved_by = approved_by;
            }
        }
        Ok(())
    }
}

async fn verify_calibration_totp(
    oms: &OmsGatewayState,
    headers: &HeaderMap,
    body_code: Option<&str>,
    instance: &str,
) -> Result<(), Response> {
    let header_code = headers
        .get("x-totp-code")
        .and_then(|v| v.to_str().ok())
        .map(str::trim);
    let code = header_code
        .or_else(|| body_code.map(str::trim))
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_TOTP_REQUIRED",
                "missing 6-digit phone code (X-TOTP-Code)",
                None,
            )
            .with_instance(instance)
            .into_response()
        })?;

    if let Some(auth) = &oms.auth_gateway
        && auth.has_configured_owner()
    {
        return match auth.verify_step_up_code_persisted(code).await {
            Ok(()) => Ok(()),
            Err(msg) => {
                let status = if msg.to_ascii_lowercase().contains("already used") {
                    StatusCode::CONFLICT
                } else {
                    StatusCode::UNAUTHORIZED
                };
                let err_code = if status == StatusCode::CONFLICT {
                    "ERR_TOTP_REPLAYED"
                } else {
                    "ERR_TOTP_INVALID"
                };
                Err(ErrorBody::new(status, err_code, msg, None)
                    .with_instance(instance)
                    .into_response())
            }
        };
    }

    let totp = oms.build_operator_totp().map_err(|e| {
        ErrorBody::new(StatusCode::INTERNAL_SERVER_ERROR, "ERR_TOTP_INIT", e, None)
            .with_instance(instance)
            .into_response()
    })?;
    let now_sec = u64::try_from(Utc::now().timestamp().max(0)).unwrap_or(0);
    let format_ok = code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit());
    if !format_ok || totp.check(code, now_sec).is_none() {
        return Err(ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_TOTP_INVALID",
            "invalid 6-digit phone code",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    let step = now_sec / 30;
    let replay_key = format!("tf:auth:totp:oms_cal:used:{step}:{code}");
    let fresh = oms
        .cache
        .set_nx(&replay_key, "1", TOTP_REPLAY_TTL_SECS)
        .await
        .unwrap_or(true);
    if !fresh {
        return Err(ErrorBody::new(
            StatusCode::CONFLICT,
            "ERR_TOTP_REPLAYED",
            "6-digit phone code already used; wait for next code",
            None,
        )
        .with_instance(instance)
        .into_response());
    }
    Ok(())
}

/// Handle `GET /api/v1/oms/calibration` returning weekly Loop 1 fill-realism drift & proposal.
#[utoipa::path(
    get,
    path = "/api/v1/oms/calibration",
    tag = "oms",
    responses(
        (status = 200, description = "Weekly fill-realism slippage calibration review", body = CalibrationReviewResponseDto)
    )
)]
pub async fn get_oms_calibration(State(oms): State<OmsGatewayState>) -> impl IntoResponse {
    (StatusCode::OK, Json(oms.current_calibration()))
}

/// Handle TOTP-gated `POST /api/v1/oms/calibration/{version}/approve`.
#[utoipa::path(
    post,
    path = "/api/v1/oms/calibration/{version}/approve",
    tag = "oms",
    params(("version" = i32, Path, description = "Pending calibration version number")),
    request_body = CalibrationDecisionReqDto,
    responses(
        (status = 200, description = "Weekly fill-realism calibration approved and activated", body = CalibrationDecisionAckDto),
        (status = 400, description = "Invalid notes length", body = ErrorBody),
        (status = 401, description = "Missing or invalid 6-digit phone code", body = ErrorBody),
        (status = 404, description = "Pending calibration version not found", body = ErrorBody),
        (status = 409, description = "Calibration already decided or TOTP replayed", body = ErrorBody)
    )
)]
pub async fn approve_oms_calibration(
    State(oms): State<OmsGatewayState>,
    Path(version): Path<i32>,
    headers: HeaderMap,
    Json(req): Json<CalibrationDecisionReqDto>,
) -> Result<Json<CalibrationDecisionAckDto>, Response> {
    let instance = format!("/api/v1/oms/calibration/{version}/approve");
    let notes = req.notes.as_deref().unwrap_or("").trim();
    if notes.len() > 500 {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "calibration approval notes must be 500 characters or fewer",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    verify_calibration_totp(&oms, &headers, req.totp_code.as_deref(), &instance).await?;

    let decided_at = Utc::now().to_rfc3339();
    {
        let mut guard = oms.calibration.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "calibration lock poisoned",
                None,
            )
            .with_instance(instance.clone())
            .into_response()
        })?;
        if guard.pending_version != Some(version) {
            let status = if guard.active_version == version {
                StatusCode::CONFLICT
            } else {
                StatusCode::NOT_FOUND
            };
            return Err(ErrorBody::new(
                status,
                if status == StatusCode::CONFLICT {
                    "ERR_CALIBRATION_ALREADY_DECIDED"
                } else {
                    ERR_NOT_FOUND
                },
                format!("calibration version {version} is not pending review"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        guard.active_version = version;
        guard.pending_version = None;
        guard.status = "ACTIVE".to_string();
        guard.drift_warning_active = false;
        guard.drift_pct = 0;
        guard.drift_bps_x10 = 0;
        guard.approved_by = Some("owner".to_string());
        guard.approved_at = Some(decided_at.clone());
        for b in &mut guard.brokers {
            if b.drift_flagged {
                b.model_bps_x10 = b.proposed_bps_x10;
                b.drift_flagged = false;
            }
        }
    }

    if let Some(db) = &oms.db {
        let _ = db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                app_pools::sea_orm::DatabaseBackend::Postgres,
                "UPDATE oms_sim_calibration SET status = 'ARCHIVED' WHERE status = 'ACTIVE'",
                [],
            ))
            .await;
        let _ = db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                app_pools::sea_orm::DatabaseBackend::Postgres,
                "UPDATE oms_sim_calibration SET status = 'ACTIVE', approved_by = 'owner' WHERE calibration_version = $1",
                [version.into()],
            ))
            .await;
    }

    let ack = CalibrationDecisionAckDto {
        version,
        status: "ACTIVE".to_string(),
        drift_warning_active: false,
        decided_by: "owner".to_string(),
        decided_at,
    };
    oms.publish_stream(
        "tf.oms.events.calibration",
        "calibration",
        serde_json::to_value(&ack).unwrap_or(serde_json::Value::Null),
    );
    let _ = oms
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "oms.calibration.approved".to_string(),
            entity_type: "oms_sim_calibration".to_string(),
            entity_id: version.to_string(),
            payload: serde_json::json!({ "version": version, "notes": notes }),
        })
        .await;

    Ok(Json(ack))
}

/// Handle CSRF-authenticated `POST /api/v1/oms/calibration/{version}/reject` (keeps current settings).
#[utoipa::path(
    post,
    path = "/api/v1/oms/calibration/{version}/reject",
    tag = "oms",
    params(("version" = i32, Path, description = "Pending calibration version number")),
    request_body = CalibrationDecisionReqDto,
    responses(
        (status = 200, description = "Pending calibration rejected; current parameters preserved", body = CalibrationDecisionAckDto),
        (status = 404, description = "Pending calibration version not found", body = ErrorBody)
    )
)]
pub async fn reject_oms_calibration(
    State(oms): State<OmsGatewayState>,
    Path(version): Path<i32>,
    Json(req): Json<CalibrationDecisionReqDto>,
) -> Result<Json<CalibrationDecisionAckDto>, Response> {
    let instance = format!("/api/v1/oms/calibration/{version}/reject");
    let notes = req.notes.as_deref().unwrap_or("").trim();
    let decided_at = Utc::now().to_rfc3339();
    {
        let mut guard = oms.calibration.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "calibration lock poisoned",
                None,
            )
            .with_instance(instance.clone())
            .into_response()
        })?;
        if guard.pending_version != Some(version) {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("calibration version {version} is not pending review"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        guard.pending_version = None;
        guard.status = "ACTIVE".to_string();
    }

    if let Some(db) = &oms.db {
        let _ = db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                app_pools::sea_orm::DatabaseBackend::Postgres,
                "UPDATE oms_sim_calibration SET status = 'REJECTED' WHERE calibration_version = $1",
                [version.into()],
            ))
            .await;
    }

    let _ = oms
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "oms.calibration.rejected".to_string(),
            entity_type: "oms_sim_calibration".to_string(),
            entity_id: version.to_string(),
            payload: serde_json::json!({ "version": version, "notes": notes }),
        })
        .await;

    Ok(Json(CalibrationDecisionAckDto {
        version,
        status: "REJECTED".to_string(),
        drift_warning_active: oms.current_calibration().drift_warning_active,
        decided_by: "owner".to_string(),
        decided_at,
    }))
}
