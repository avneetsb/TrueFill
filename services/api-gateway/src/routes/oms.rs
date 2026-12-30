//! C02 OMS Semi-Auto Action Center approval APIs and HMAC-SHA256 inbound webhook ingress
//! (`tf-p2-f1-t5`):
//! - `POST /api/v1/webhooks/oms/{source_id}` (`X-TrueFill-Signature`, `±30 s` replay window, `600 s` dedup)
//! - `GET /api/v1/oms/{mode}/approvals`
//! - `POST /api/v1/oms/{mode}/approvals/{order_id}/decide` (re-verifies C03/C16/C18/C19 freshness; blocks Paper access to `secret/truefill/c01/*`)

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
    ERR_AUTH_FAILED, ERR_NOT_FOUND, ERR_PAYLOAD_TOO_LARGE, ERR_VALIDATION_FAILED, ErrorBody,
};
use axum::{
    Json,
    body::{Body, to_bytes},
    extract::{FromRef, FromRequest, Path, Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tf_core::{InstrumentKey, OrderIntent, Price};
use tf_oms::fsm::{OrderType, ProductType, Side};
use tf_oms::webhook_schema::{
    PendingApprovalOrder, WEBHOOK_DEDUP_TTL_SECS, verify_oms_webhook_signature, webhook_dedup_key,
};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// RFC 7807 error code when an inbound OMS webhook delivery ID was already seen within `600 s`.
pub const ERR_WEBHOOK_REPLAY: &str = "ERR_WEBHOOK_REPLAY";
/// RFC 7807 error code when Paper mode attempts to touch Live broker OpenBao secret paths.
pub const ERR_PAPER_LIVE_SECRET_FORBIDDEN: &str = "ERR_PAPER_LIVE_SECRET_FORBIDDEN";
/// RFC 7807 error code when an Action Center approval expired past TTL.
pub const ERR_APPROVAL_EXPIRED: &str = "ERR_APPROVAL_EXPIRED";
/// RFC 7807 error code when C03 broker capital snapshot is stale (`> 30 s`) at approval time.
pub const ERR_C03_STALE_CAPITAL: &str = "ERR_C03_STALE_CAPITAL";
/// RFC 7807 error code when C16 daily lock prevents approval dispatch.
pub const ERR_C16_POLICY_LOCKED: &str = "ERR_C16_POLICY_LOCKED";
/// RFC 7807 error code when C18 promotion certificate is invalid or revoked.
pub const ERR_C18_CERT_INVALID: &str = "ERR_C18_CERT_INVALID";
/// RFC 7807 error code when C19 kill switch is active.
pub const ERR_C19_KILL_ACTIVE: &str = "ERR_C19_KILL_ACTIVE";

/// Default Action Center approval TTL in seconds (`60 s`).
pub const DEFAULT_APPROVAL_TTL_SECS: u64 = 60;

/// Freshness snapshot evaluated on Action Center `Approve` decisions.
#[derive(Clone, Debug)]
pub struct ApprovalFreshnessGates {
    /// True when C19 emergency kill switch is latched.
    pub kill_switch_tripped: Arc<AtomicBool>,
    /// Age of C03 `LiveBrokerAccountState` in seconds (`> 30` fails closed).
    pub broker_capital_age_secs: Arc<AtomicU64>,
    /// True when C16 policy daily/weekly/monthly lock is active.
    pub c16_policy_locked: Arc<AtomicBool>,
    /// True when C18 `(Strategy x Broker)` promotion certificate is valid and active.
    pub c18_cert_valid: Arc<AtomicBool>,
    /// Approval expiration TTL in seconds.
    pub approval_ttl_secs: Arc<AtomicU64>,
}

impl Default for ApprovalFreshnessGates {
    fn default() -> Self {
        Self {
            kill_switch_tripped: Arc::new(AtomicBool::new(false)),
            broker_capital_age_secs: Arc::new(AtomicU64::new(2)),
            c16_policy_locked: Arc::new(AtomicBool::new(false)),
            c18_cert_valid: Arc::new(AtomicBool::new(true)),
            approval_ttl_secs: Arc::new(AtomicU64::new(DEFAULT_APPROVAL_TTL_SECS)),
        }
    }
}

/// Gateway state backing C02 OMS inbound webhooks and Action Center approval queue.
#[derive(Clone)]
pub struct OmsGatewayState {
    /// Gateway configuration (fallback signing secret).
    pub config: Arc<AppConfig>,
    /// No-eviction cache store (`truefill-redis-safety` / `InMemoryCache` in tests).
    pub cache: Arc<dyn CacheStore>,
    /// Immutable compliance audit store (`app-audit`).
    pub audit: Arc<dyn AuditStore>,
    /// Per-source HMAC-SHA256 signing secrets (`secret/truefill/c02/webhooks/{source_id}`).
    pub source_secrets: Arc<RwLock<BTreeMap<String, SecretString>>>,
    /// Action Center approval queue indexed by `order_id`.
    pub approvals: Arc<RwLock<BTreeMap<String, PendingApprovalOrder>>>,
    /// C03/C16/C18/C19 freshness gates re-verified at approval time.
    pub gates: ApprovalFreshnessGates,
}

impl OmsGatewayState {
    /// Construct a new OMS gateway state with default Paper/Live seed approval items.
    #[must_use]
    pub fn new(
        config: Arc<AppConfig>,
        cache: Arc<dyn CacheStore>,
        audit: Arc<dyn AuditStore>,
    ) -> Self {
        let mut secrets = BTreeMap::new();
        if let Some(sec) = config.webhook_signing_secret.clone() {
            secrets.insert("tradingview".to_string(), sec.clone());
            secrets.insert("dhan-signal".to_string(), sec);
        }
        Self {
            config,
            cache,
            audit,
            source_secrets: Arc::new(RwLock::new(secrets)),
            approvals: Arc::new(RwLock::new(BTreeMap::new())),
            gates: ApprovalFreshnessGates::default(),
        }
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

    fn resolve_source_secret(&self, source_id: &str) -> Option<SecretString> {
        if let Ok(guard) = self.source_secrets.read()
            && let Some(sec) = guard.get(source_id)
        {
            return Some(sec.clone());
        }
        self.config.webhook_signing_secret.clone()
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
    /// Canonical symbol label.
    pub symbol: String,
    /// Order side (`BUY` or `SELL`).
    pub side: String,
    /// Requested quantity.
    pub qty: u32,
    /// Limit price in `1e-4` INR integer units.
    pub limit_price_1e4: i64,
    /// Order intent string.
    pub intent: String,
    /// Creation UTC timestamp in nanoseconds.
    pub created_ts_ns: i64,
    /// Current approval status (`PENDING_APPROVAL`, `APPROVED`, `REJECTED`, `EXPIRED`).
    pub status: String,
}

impl From<&PendingApprovalOrder> for PendingApprovalOrderDto {
    fn from(o: &PendingApprovalOrder) -> Self {
        Self {
            order_id: o.order_id.clone(),
            mode: o.mode.clone(),
            strategy_id: o.strategy_id,
            symbol: o.symbol.clone(),
            side: match o.side {
                Side::Buy => "BUY".to_string(),
                Side::Sell => "SELL".to_string(),
            },
            qty: o.qty,
            limit_price_1e4: o.limit_price_1e4,
            intent: format!("{:?}", o.intent),
            created_ts_ns: o.created_ts_ns,
            status: o.status.clone(),
        }
    }
}

/// Request body for `POST /api/v1/oms/{mode}/approvals/{order_id}/decide`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ApprovalDecisionRequestDto {
    /// `true` to approve dispatch (re-verifying C03/C16/C18/C19 freshness); `false` to reject.
    pub approve: bool,
    /// Optional operator reason logged to `app-audit`.
    #[serde(default)]
    pub reason: Option<String>,
    /// Optional OpenBao secret path requested by caller (Paper mode strictly forbids `secret/truefill/c01/*`).
    #[serde(default)]
    pub secret_path_hint: Option<String>,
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
    /// True when all C03/C16/C18/C19 freshness checks passed.
    pub freshness_verified: bool,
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
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_WEBHOOK_REPLAY,
                format!("duplicate webhook delivery '{delivery_id}' within 600 s dedup window"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }

        let rebuilt_req = Request::from_parts(parts, Body::from(raw_body));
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
            payload,
        })
    }
}

/// Build the generic C02 OMS OpenAPI sub-router shared by `api-gateway` binary and integration tests.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    OmsGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(receive_oms_webhook))
        .routes(routes!(list_oms_approvals))
        .routes(routes!(decide_oms_approval))
}

/// Handle `POST /api/v1/webhooks/oms/{source_id}` with constant-time HMAC-SHA256 verification,
/// `±30 s` replay window, and `600 s` Valkey deduplication.
#[utoipa::path(
    post,
    path = "/api/v1/webhooks/oms/{source_id}",
    params(("source_id" = String, Path, description = "Registered webhook source identifier")),
    request_body = OmsWebhookPayloadDto,
    responses(
        (status = 202, description = "Webhook authenticated, deduplicated, and queued", body = OmsWebhookAckDto),
        (status = 400, description = "Malformed payload or missing delivery ID", body = ErrorBody),
        (status = 401, description = "Invalid HMAC-SHA256 signature or timestamp outside ±30 s window", body = ErrorBody),
        (status = 409, description = "Duplicate X-TrueFill-Delivery-Id within 600 s window", body = ErrorBody)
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
    let intent = match payload.intent.trim().to_ascii_uppercase().as_str() {
        "OPENING" => OrderIntent::Opening,
        "SCALE_IN" => OrderIntent::ScaleIn,
        "RISK_REDUCING" => OrderIntent::RiskReducing,
        "EMERGENCY_FLATTEN" => OrderIntent::EmergencyFlatten,
        _ => OrderIntent::Opening,
    };
    let _parsed_type = match payload.order_type.trim().to_ascii_uppercase().as_str() {
        "MARKET" => OrderType::Market,
        "SL_LIMIT" | "SL" => OrderType::Sl,
        "SLM" => OrderType::Slm,
        _ => OrderType::Limit,
    };
    let product_upper = payload.product.trim().to_ascii_uppercase();
    if intent.increases_risk() && product_upper != "MIS" && !product_upper.is_empty() {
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
    let _parsed_product = ProductType::Mis;
    let _parsed_key = InstrumentKey(payload.instrument_key);
    let _parsed_price = Price(payload.limit_price_1e4);

    let order_id = Uuid::now_v7().to_string();
    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    oms.enqueue_approval(PendingApprovalOrder {
        order_id: order_id.clone(),
        mode: mode.clone(),
        strategy_id: payload.strategy_id,
        symbol: payload.symbol.clone(),
        side,
        qty: payload.qty,
        limit_price_1e4: payload.limit_price_1e4,
        intent,
        created_ts_ns: now_ns,
        status: "PENDING_APPROVAL".to_string(),
    });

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

    Ok((
        StatusCode::ACCEPTED,
        Json(OmsWebhookAckDto {
            accepted: true,
            source_id,
            delivery_id: delivery_id.to_string(),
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
    let ttl_ns = i64::try_from(oms.gates.approval_ttl_secs.load(Ordering::SeqCst))
        .unwrap_or(60)
        .saturating_mul(1_000_000_000);

    let mut out = Vec::new();
    if let Ok(mut guard) = oms.approvals.write() {
        for item in guard.values_mut() {
            if item.mode != norm_mode {
                continue;
            }
            if item.status == "PENDING_APPROVAL"
                && now_ns.saturating_sub(item.created_ts_ns) > ttl_ns
            {
                item.status = "EXPIRED".to_string();
            }
            out.push(PendingApprovalOrderDto::from(&*item));
        }
    }
    Ok(Json(out))
}

/// Handle `POST /api/v1/oms/{mode}/approvals/{order_id}/decide` re-verifying C03/C16/C18/C19
/// freshness on approval and enforcing strict Paper/Live OpenBao path isolation.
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
        (status = 403, description = "Paper mode forbidden from accessing Live secret/truefill/c01/* paths", body = ErrorBody),
        (status = 404, description = "Pending approval order not found", body = ErrorBody),
        (status = 409, description = "Approval expired or C03/C16/C18/C19 freshness check failed", body = ErrorBody)
    )
)]
pub async fn decide_oms_approval(
    State(oms): State<OmsGatewayState>,
    Path((mode, order_id)): Path<(String, String)>,
    Json(req): Json<ApprovalDecisionRequestDto>,
) -> Result<Json<ApprovalDecisionAckDto>, Response> {
    let instance = format!("/api/v1/oms/{mode}/approvals/{order_id}/decide");
    let norm_mode = normalize_mode(&mode, &instance)?;

    // Strict Paper/Live secret path isolation (`PRE-C02-04`).
    if norm_mode == "PAPER"
        && req
            .secret_path_hint
            .as_deref()
            .is_some_and(|p| p.contains("secret/truefill/c01/"))
    {
        return Err(ErrorBody::new(
            StatusCode::FORBIDDEN,
            ERR_PAPER_LIVE_SECRET_FORBIDDEN,
            "PAPER mode is strictly forbidden from reading live broker OpenBao paths secret/truefill/c01/*",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let ttl_ns = i64::try_from(oms.gates.approval_ttl_secs.load(Ordering::SeqCst))
        .unwrap_or(60)
        .saturating_mul(1_000_000_000);

    let decision_outcome: Result<(&'static str, bool), Response> = {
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
                format!("approval order '{order_id}' does not belong to mode {norm_mode}"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }

        if !req.approve {
            entry.status = "REJECTED".to_string();
            Ok(("REJECTED", false))
        } else if now_ns.saturating_sub(entry.created_ts_ns) > ttl_ns {
            entry.status = "EXPIRED".to_string();
            Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_APPROVAL_EXPIRED,
                "approval expired past Action Center TTL",
                None,
            )
            .with_instance(instance)
            .into_response())
        } else if oms.gates.kill_switch_tripped.load(Ordering::SeqCst) {
            Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_C19_KILL_ACTIVE,
                "cannot approve order while C19 emergency stop is active",
                None,
            )
            .with_instance(instance)
            .into_response())
        } else if oms.gates.broker_capital_age_secs.load(Ordering::SeqCst) > 30 {
            Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_C03_STALE_CAPITAL,
                "cannot approve order while C03 LiveBrokerAccountState is stale (> 30 s)",
                None,
            )
            .with_instance(instance)
            .into_response())
        } else if oms.gates.c16_policy_locked.load(Ordering::SeqCst) {
            Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_C16_POLICY_LOCKED,
                "cannot approve order while C16 risk policy lock is active",
                None,
            )
            .with_instance(instance)
            .into_response())
        } else if !oms.gates.c18_cert_valid.load(Ordering::SeqCst) {
            Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_C18_CERT_INVALID,
                "cannot approve order without a valid C18 PromotionCert",
                None,
            )
            .with_instance(instance)
            .into_response())
        } else {
            entry.status = "APPROVED".to_string();
            Ok(("APPROVED", true))
        }
    };

    let (status_str, freshness_verified) = decision_outcome?;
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
            payload: serde_json::json!({ "mode": norm_mode, "reason": req.reason }),
        })
        .await;

    Ok(Json(ApprovalDecisionAckDto {
        order_id,
        mode: norm_mode,
        status: status_str.to_string(),
        freshness_verified,
    }))
}
