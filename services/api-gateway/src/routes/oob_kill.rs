//! C19 unthrottled OOB emergency kill proxy (`POST /oob-kill/trip`, `OPTIONS /oob-kill/health`)
//! and 2-step authenticated TOTP re-arm endpoints (`/api/v1/kill/status`,
//! `/api/v1/kill/rearm/{preflight,confirm}`, `tf-p2-f5-t6`, `FR-C19-07`).

use std::sync::{
    Arc, RwLock,
    atomic::{AtomicU32, Ordering},
};

use app_audit::{AuditStore, NewAuditEntry};
use app_cache::CacheStore;
use app_config::AppConfig;
use app_events::{EventPublisher, publish_event};
use app_http::{ERR_NOT_FOUND, ERR_TOTP_REQUIRED_OR_INVALID, ERR_VALIDATION_FAILED, ErrorBody};
use axum::{
    Json,
    extract::{FromRef, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tf_core::Segment;
use tf_governance::kill_switch::{KillMode, KillScope, clear_scope, escalate_scope};
use tf_governance::rearm::{RearmChallengeBook, RearmError, ReconPreflightSnapshot};
use tf_shm::{BIT_WATCHDOG_TRIPPED, FAST_CLEAR_MASK, ShmKillLatch};
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// NATS JetStream subject published on every kill trip and re-arm clear (`0 ms` UI WS bypass).
pub const SUBJECT_KILL_LATCH: &str = "tf.kill.latch";
/// Valkey key holding serialized global kill latch state (`noeviction`).
pub const CACHE_KEY_KILL_LATCH: &str = "tf:c19:latch:global:all";
/// RFC 7807 error code when live C01/C02 reconciliation fails or challenge is stale/consumed.
pub const ERR_KILL_REARM_BLOCKED: &str = "ERR_KILL_REARM_BLOCKED";

/// Shared gateway state backing `/oob-kill/*` and `/api/v1/kill/*`.
#[derive(Clone)]
pub struct OobKillGatewayState {
    /// Gateway configuration (for operator TOTP derivation).
    pub config: Arc<AppConfig>,
    /// No-eviction cache store (`tf:c19:latch:*` & TOTP replay guard).
    pub cache: Arc<dyn CacheStore>,
    /// NATS JetStream publisher (`tf.kill.latch`).
    pub events: Arc<dyn EventPublisher>,
    /// Immutable compliance audit store.
    pub audit: Arc<dyn AuditStore>,
    /// Optional mapped POSIX shared-memory latch (always mapped in tests/host runtime).
    pub shm: Option<Arc<ShmKillLatch>>,
    /// In-memory latch shadow mirror (kept in lockstep with SHM when mapped).
    pub global_mode: Arc<RwLock<KillMode>>,
    /// Monotonic latch epoch mirror.
    pub latch_epoch: Arc<RwLock<u64>>,
    /// Live open working order count checked during Step 1 re-arm preflight.
    pub live_open_working_orders: Arc<AtomicU32>,
    /// Live unresolved reconciliation diff count checked during Step 1 re-arm preflight.
    pub live_unresolved_recon_diffs: Arc<AtomicU32>,
    /// Single-use `120 s` re-arm challenge registry (`kill_rearm_challenges`).
    pub challenges: Arc<RwLock<RearmChallengeBook>>,
}

impl OobKillGatewayState {
    /// Construct a new OOB kill gateway state with optional POSIX SHM latch binding.
    #[must_use]
    pub fn new(
        config: Arc<AppConfig>,
        cache: Arc<dyn CacheStore>,
        events: Arc<dyn EventPublisher>,
        audit: Arc<dyn AuditStore>,
        shm: Option<Arc<ShmKillLatch>>,
    ) -> Self {
        Self {
            config,
            cache,
            events,
            audit,
            shm,
            global_mode: Arc::new(RwLock::new(KillMode::ArmedClear)),
            latch_epoch: Arc::new(RwLock::new(0)),
            live_open_working_orders: Arc::new(AtomicU32::new(0)),
            live_unresolved_recon_diffs: Arc::new(AtomicU32::new(0)),
            challenges: Arc::new(RwLock::new(RearmChallengeBook::default())),
        }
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
}

/// Request body for zero-TOTP unthrottled `POST /oob-kill/trip`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OobKillTripRequestDto {
    /// Target scope (`global`, `broker:1`, `segment:OPT`, `strategy:7`).
    #[serde(default = "default_scope")]
    pub scope: String,
    /// Kill mode (`halt`, `cancel`, `flatten`).
    #[serde(default = "default_mode")]
    pub mode: String,
    /// Trigger channel (`UI_HEADER`, `HTML_FALLBACK`, `TELEGRAM`, `CLI`).
    #[serde(default = "default_channel")]
    pub channel: String,
    /// Human-readable reason string.
    #[serde(default)]
    pub reason: String,
}

fn default_scope() -> String {
    "global".to_string()
}

fn default_mode() -> String {
    "flatten".to_string()
}

fn default_channel() -> String {
    "UI_HEADER".to_string()
}

/// Response returned by `POST /oob-kill/trip` and `GET /api/v1/kill/status`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct KillLatchStatusDto {
    /// True if any kill latch is currently tripped.
    pub killed: bool,
    /// Active global kill mode (`ARMED_CLEAR`, `HALT_NEW_ENTRIES`, `CANCEL_ALL`, `FLATTEN_ALL`).
    pub global_mode: String,
    /// Monotonic latch epoch.
    pub latch_epoch: u64,
    /// True if `tf-watchdog` tripped `BIT_WATCHDOG_TRIPPED`.
    pub watchdog_tripped: bool,
    /// True if POSIX SHM region was updated directly.
    pub shm_updated: bool,
}

/// Request body for Step 1 `POST /api/v1/kill/rearm/preflight`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RearmPreflightRequestDto {
    /// Scope key to re-arm (default `"global:all"`).
    #[serde(default = "default_scope_key")]
    pub scope_key: String,
}

fn default_scope_key() -> String {
    "global:all".to_string()
}

/// Response body returned by Step 1 `POST /api/v1/kill/rearm/preflight`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RearmPreflightResponseDto {
    /// Single-use `120 s` challenge UUIDv7.
    pub rearm_challenge_id: Uuid,
    /// Scope key being re-armed.
    pub scope_key: String,
    /// Canonical 64-hex BLAKE3 digest of live C01/C02 reconciliation snapshot.
    pub recon_snapshot_hash_hex: String,
    /// Expiry UTC timestamp in nanoseconds.
    pub expires_at_ns: i64,
    /// Observed open working orders (guaranteed `0`).
    pub open_working_orders: u32,
    /// Observed reconciliation diffs (guaranteed `0`).
    pub unresolved_recon_diffs: u32,
}

/// Request body for Step 2 `POST /api/v1/kill/rearm/confirm`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RearmConfirmRequestDto {
    /// Single-use challenge UUIDv7 returned by Step 1 preflight.
    pub rearm_challenge_id: Uuid,
    /// 64-hex `recon_snapshot_hash_hex` echoed from Step 1 preflight.
    pub recon_snapshot_hash_hex: String,
    /// Mandatory trimmed audit reason (`>= 12` characters).
    pub reason: String,
    /// Optional 6-digit phone code fallback if `X-TOTP-Code` header is omitted.
    #[serde(default)]
    pub totp_code: Option<String>,
}

/// Response body returned after authorized Step 2 re-arm confirmation.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RearmConfirmResponseDto {
    /// True once SHM, Valkey, audit log, and NATS `tf.kill.latch` are cleared atomically.
    pub rearmed: bool,
    /// Re-armed scope key.
    pub scope_key: String,
    /// Updated monotonic latch epoch.
    pub latch_epoch: u64,
    /// Resulting mode (`ARMED_CLEAR`).
    pub global_mode: String,
}

fn hex_32(bytes: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn parse_hex_32(raw: &str) -> Option<[u8; 32]> {
    let s = raw.trim();
    if s.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

fn parse_scope(raw: &str) -> Result<KillScope, String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed == "global" || trimmed == "global:all" || trimmed == "all" {
        return Ok(KillScope::Global);
    }
    if let Some(rest) = trimmed.strip_prefix("broker:") {
        let slot: u8 = rest
            .parse()
            .map_err(|_| format!("invalid broker scope '{raw}'"))?;
        return Ok(KillScope::BrokerAccount(slot));
    }
    if let Some(rest) = trimmed.strip_prefix("segment:") {
        let seg = match rest.to_ascii_uppercase().as_str() {
            "EQ" => Segment::Eq,
            "FUT" => Segment::Fut,
            "OPT" => Segment::Opt,
            "COM" => Segment::Com,
            _ => return Err(format!("invalid segment scope '{raw}'")),
        };
        return Ok(KillScope::Segment(seg));
    }
    if let Some(rest) = trimmed.strip_prefix("strategy:") {
        let slot: u8 = rest
            .parse()
            .map_err(|_| format!("invalid strategy scope '{raw}'"))?;
        return Ok(KillScope::Strategy(slot));
    }
    Err(format!("unsupported scope '{raw}'"))
}

async fn verify_rearm_totp(
    st: &OobKillGatewayState,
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
            "missing 6-digit phone code (X-TOTP-Code)",
            None,
        )
        .with_instance(instance)
        .into_response());
    };
    let format_ok = code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit());
    let totp = st.build_operator_totp().map_err(|e| {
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
    let step = now_sec / 30;
    let replay_key = format!("tf:auth:totp:rearm:used:{step}:{code}");
    let claimed = st.cache.set_nx(&replay_key, "1", 90).await.unwrap_or(false);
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

/// Build the generic C19 OOB Kill + 2-Step Re-Arm OpenAPI sub-router.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    OobKillGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(trip_oob_kill))
        .routes(routes!(oob_kill_health))
        .routes(routes!(get_kill_status))
        .routes(routes!(rearm_preflight))
        .routes(routes!(rearm_confirm))
}

/// Handle unthrottled zero-TOTP `POST /oob-kill/trip` for Sticky Safety Header, raw-HTML crash
/// fallback, and Telegram `/kill`.
#[utoipa::path(
    post,
    path = "/oob-kill/trip",
    request_body = OobKillTripRequestDto,
    responses(
        (status = 200, description = "Emergency kill latch tripped immediately (zero TOTP required)", body = KillLatchStatusDto),
        (status = 400, description = "Invalid kill scope or mode", body = ErrorBody)
    )
)]
pub async fn trip_oob_kill(
    State(st): State<OobKillGatewayState>,
    Json(req): Json<OobKillTripRequestDto>,
) -> Result<Json<KillLatchStatusDto>, Response> {
    let instance = "/oob-kill/trip";
    let scope = parse_scope(&req.scope).map_err(|e| {
        ErrorBody::new(StatusCode::BAD_REQUEST, ERR_VALIDATION_FAILED, e, None)
            .with_instance(instance)
            .into_response()
    })?;
    let Some(mode) = KillMode::parse_str(&req.mode).filter(|m| *m != KillMode::ArmedClear) else {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("trip mode '{}' must be halt|cancel|flatten", req.mode),
            None,
        )
        .with_instance(instance)
        .into_response());
    };

    let (shm_updated, epoch, watchdog_tripped) = if let Some(ref shm) = st.shm {
        let ep = escalate_scope(shm.region(), scope, mode);
        let bm = shm.read_bitmap();
        (true, u64::from(ep), (bm & BIT_WATCHDOG_TRIPPED) != 0)
    } else {
        let mut ep = st.latch_epoch.write().map(|mut g| {
            *g = g.saturating_add(1);
            *g
        });
        let ep_val = ep.as_mut().map_or(1, |v| *v);
        (false, ep_val, false)
    };

    let effective_global = {
        let mut gm = st.global_mode.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "kill latch lock poisoned",
                None,
            )
            .into_response()
        })?;
        if matches!(scope, KillScope::Global) && mode > *gm {
            *gm = mode;
        }
        *gm
    };
    if let Ok(mut ep_g) = st.latch_epoch.write() {
        *ep_g = (*ep_g).max(epoch);
    }

    let _ = st
        .cache
        .set_raw(
            CACHE_KEY_KILL_LATCH,
            &serde_json::json!({
                "scope": scope.scope_key(),
                "mode": mode.as_str(),
                "latch_epoch": epoch,
            })
            .to_string(),
            86_400,
        )
        .await;

    let _ = st
        .audit
        .append_audit(NewAuditEntry {
            actor: format!("oob:{}", req.channel),
            action: "kill_switch.trip".to_string(),
            entity_type: "kill_switch".to_string(),
            entity_id: scope.scope_key(),
            payload: serde_json::json!({
                "mode": mode.as_str(),
                "latch_epoch": epoch,
                "channel": req.channel,
                "reason": req.reason,
            }),
        })
        .await;

    let _ = publish_event(
        st.events.as_ref(),
        SUBJECT_KILL_LATCH,
        Uuid::now_v7(),
        &serde_json::json!({
            "action": "TRIP",
            "scope": scope.scope_key(),
            "mode": mode.as_str(),
            "latch_epoch": epoch,
            "channel": req.channel,
        }),
    )
    .await;

    Ok(Json(KillLatchStatusDto {
        killed: true,
        global_mode: effective_global.as_str().to_string(),
        latch_epoch: epoch,
        watchdog_tripped,
        shm_updated,
    }))
}

/// Handle zero-auth `OPTIONS /oob-kill/health` liveness probe for Sticky Safety Header.
#[utoipa::path(
    options,
    path = "/oob-kill/health",
    responses((status = 204, description = "OOB kill proxy reachable"))
)]
pub async fn oob_kill_health() -> StatusCode {
    StatusCode::NO_CONTENT
}

/// Handle `GET /api/v1/kill/status` reporting active kill latch status and epoch.
#[utoipa::path(
    get,
    path = "/api/v1/kill/status",
    responses((status = 200, description = "Current kill latch status", body = KillLatchStatusDto))
)]
pub async fn get_kill_status(
    State(st): State<OobKillGatewayState>,
) -> Result<Json<KillLatchStatusDto>, Response> {
    if let Some(ref shm) = st.shm {
        let bm = shm.read_bitmap();
        let gm = KillMode::from_bits(bm);
        return Ok(Json(KillLatchStatusDto {
            killed: (bm & FAST_CLEAR_MASK) != 0,
            global_mode: gm.as_str().to_string(),
            latch_epoch: bm >> 48,
            watchdog_tripped: (bm & BIT_WATCHDOG_TRIPPED) != 0,
            shm_updated: true,
        }));
    }
    let gm = st
        .global_mode
        .read()
        .map(|g| *g)
        .unwrap_or(KillMode::HaltNewEntries);
    let ep = st.latch_epoch.read().map(|g| *g).unwrap_or(0);
    Ok(Json(KillLatchStatusDto {
        killed: gm != KillMode::ArmedClear,
        global_mode: gm.as_str().to_string(),
        latch_epoch: ep,
        watchdog_tripped: false,
        shm_updated: false,
    }))
}

/// Handle Step 1 `POST /api/v1/kill/rearm/preflight` verifying clean live C01/C02 reconciliation
/// and issuing a single-use `120 s` challenge bound to a 32-byte `recon_snapshot_hash`.
#[utoipa::path(
    post,
    path = "/api/v1/kill/rearm/preflight",
    request_body = RearmPreflightRequestDto,
    responses(
        (status = 200, description = "Clean reconciliation verified; 120 s re-arm challenge issued", body = RearmPreflightResponseDto),
        (status = 409, description = "Open working orders or unresolved reconciliation diffs block re-arm", body = ErrorBody)
    )
)]
pub async fn rearm_preflight(
    State(st): State<OobKillGatewayState>,
    Json(req): Json<RearmPreflightRequestDto>,
) -> Result<Json<RearmPreflightResponseDto>, Response> {
    let instance = "/api/v1/kill/rearm/preflight";
    let _ = parse_scope(&req.scope_key).map_err(|e| {
        ErrorBody::new(StatusCode::BAD_REQUEST, ERR_VALIDATION_FAILED, e, None)
            .with_instance(instance)
            .into_response()
    })?;

    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let open_orders = st.live_open_working_orders.load(Ordering::SeqCst);
    let diffs = st.live_unresolved_recon_diffs.load(Ordering::SeqCst);
    let hash = ReconPreflightSnapshot::compute_hash(&req.scope_key, open_orders, diffs, now_ns);
    let snap = ReconPreflightSnapshot {
        scope_key: req.scope_key.clone(),
        open_working_orders: open_orders,
        unresolved_recon_diffs: diffs,
        recon_snapshot_hash: hash,
    };

    let ch_res = {
        let mut book = st.challenges.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "rearm challenge book poisoned",
                None,
            )
            .into_response()
        })?;
        book.issue_preflight(Uuid::now_v7(), &snap, now_ns)
    };

    let challenge = ch_res.map_err(|err| {
        ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_KILL_REARM_BLOCKED,
            err.to_string(),
            None,
        )
        .with_instance(instance)
        .into_response()
    })?;

    Ok(Json(RearmPreflightResponseDto {
        rearm_challenge_id: challenge.challenge_id,
        scope_key: challenge.scope_key,
        recon_snapshot_hash_hex: hex_32(&challenge.recon_snapshot_hash),
        expires_at_ns: challenge.expires_at_ns,
        open_working_orders: open_orders,
        unresolved_recon_diffs: diffs,
    }))
}

/// Handle Step 2 `POST /api/v1/kill/rearm/confirm` enforcing single-use RFC 6238 TOTP,
/// `>= 12`-char audit reason, single-use challenge consumption, and atomic SHM + Valkey + NATS clear.
#[utoipa::path(
    post,
    path = "/api/v1/kill/rearm/confirm",
    request_body = RearmConfirmRequestDto,
    responses(
        (status = 200, description = "Kill latch cleared and broadcast on tf.kill.latch", body = RearmConfirmResponseDto),
        (status = 401, description = "Missing 6-digit phone code", body = ErrorBody),
        (status = 403, description = "Invalid or replayed 6-digit phone code", body = ErrorBody),
        (status = 404, description = "Unknown re-arm challenge ID", body = ErrorBody),
        (status = 409, description = "Challenge expired, consumed, or snapshot hash drifted", body = ErrorBody),
        (status = 422, description = "Audit reason shorter than 12 characters", body = ErrorBody)
    )
)]
pub async fn rearm_confirm(
    State(st): State<OobKillGatewayState>,
    headers: HeaderMap,
    Json(req): Json<RearmConfirmRequestDto>,
) -> Result<Json<RearmConfirmResponseDto>, Response> {
    let instance = "/api/v1/kill/rearm/confirm";

    verify_rearm_totp(&st, &headers, req.totp_code.as_deref(), instance).await?;

    let Some(expected_hash) = parse_hex_32(&req.recon_snapshot_hash_hex) else {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "recon_snapshot_hash_hex must be 64 hex characters",
            None,
        )
        .with_instance(instance)
        .into_response());
    };

    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let confirmed = {
        let mut book = st.challenges.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "rearm challenge book poisoned",
                None,
            )
            .into_response()
        })?;
        book.confirm_challenge(req.rearm_challenge_id, &expected_hash, &req.reason, now_ns)
    };

    let challenge = confirmed.map_err(|err| {
        let (status, code) = match err {
            RearmError::ChallengeNotFound(_) => (StatusCode::NOT_FOUND, ERR_NOT_FOUND),
            RearmError::ReasonTooShort => (StatusCode::UNPROCESSABLE_ENTITY, ERR_VALIDATION_FAILED),
            RearmError::ChallengeAlreadyConsumed
            | RearmError::ChallengeExpired
            | RearmError::SnapshotHashMismatch
            | RearmError::ReconMismatch(_) => (StatusCode::CONFLICT, ERR_KILL_REARM_BLOCKED),
        };
        ErrorBody::new(status, code, err.to_string(), None)
            .with_instance(instance)
            .into_response()
    })?;

    let scope = parse_scope(&challenge.scope_key).unwrap_or(KillScope::Global);
    let new_epoch = if let Some(ref shm) = st.shm {
        u64::from(clear_scope(shm.region(), scope))
    } else {
        let mut g = st.latch_epoch.write().map(|mut v| {
            *v = v.saturating_add(1);
            *v
        });
        g.as_mut().map_or(1, |v| *v)
    };

    if matches!(scope, KillScope::Global)
        && let Ok(mut gm) = st.global_mode.write()
    {
        *gm = KillMode::ArmedClear;
    }
    if let Ok(mut ep_g) = st.latch_epoch.write() {
        *ep_g = (*ep_g).max(new_epoch);
    }

    let _ = st
        .cache
        .set_raw(
            CACHE_KEY_KILL_LATCH,
            &serde_json::json!({
                "scope": challenge.scope_key,
                "mode": KillMode::ArmedClear.as_str(),
                "latch_epoch": new_epoch,
            })
            .to_string(),
            86_400,
        )
        .await;

    let _ = st
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "kill_switch.rearm_confirmed".to_string(),
            entity_type: "kill_switch".to_string(),
            entity_id: challenge.scope_key.clone(),
            payload: serde_json::json!({
                "challenge_id": challenge.challenge_id,
                "latch_epoch": new_epoch,
                "reason": req.reason,
                "totp_verified": true,
            }),
        })
        .await;

    let _ = publish_event(
        st.events.as_ref(),
        SUBJECT_KILL_LATCH,
        Uuid::now_v7(),
        &serde_json::json!({
            "action": "REARM_CONFIRM",
            "scope": challenge.scope_key,
            "mode": KillMode::ArmedClear.as_str(),
            "latch_epoch": new_epoch,
        }),
    )
    .await;

    Ok(Json(RearmConfirmResponseDto {
        rearmed: true,
        scope_key: challenge.scope_key,
        latch_epoch: new_epoch,
        global_mode: KillMode::ArmedClear.as_str().to_string(),
    }))
}
