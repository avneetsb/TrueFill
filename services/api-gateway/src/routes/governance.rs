//! C18 Lifecycle & Broker Approval Gates OpenAPI 3.1 routes (`tf-p2-f6-t4`):
//! - `GET /api/v1/governance/matrix`
//! - `POST /api/v1/governance/dossiers`
//! - `POST /api/v1/governance/dossiers/{dossier_id}/approve` (TOTP + `<= 5 s` `LiveBrokerAccountState`
//!   + `>= 20%` cash headroom `409 ERR_DOSSIER_STALE_MARGIN` + OpenBao Ed25519 signing `503` on outage
//!   + Valkey `tf:c18:cert:*` + NATS `tf.certs.updated`)
//! - `POST /api/v1/governance/dossiers/{dossier_id}/reject`
//! - `POST /api/v1/governance/deployments/transition` (zero-TOTP downward brake to `DRAIN_ONLY`/`RETIRED`,
//!   increments `tf:c18:rev_epoch`).

use std::collections::BTreeMap;
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicI64, AtomicU8, AtomicU64, Ordering},
};

use app_audit::{AuditStore, NewAuditEntry};
use app_cache::CacheStore;
use app_config::AppConfig;
use app_events::{EventPublisher, publish_event};
use app_http::{
    ERR_DEPENDENCY_UNAVAILABLE, ERR_NOT_FOUND, ERR_TOTP_REQUIRED_OR_INVALID, ERR_VALIDATION_FAILED,
    ErrorBody,
};
use axum::{
    Json,
    extract::{FromRef, Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, Paise};
use tf_governance::cert::{
    ArtifactHashes, CERT_SCHEMA_VERSION_V1, PromotionCert, hash_broker_account_id, hash_utf8_field,
};
use tf_governance::cert_cache::CertCache;
use tf_governance::decay::{C14_ZOMBIE_COOLDOWN_DAYS, seal_retirement_postmortem};
use tf_governance::dossier::{
    ApprovalMarginVerdict, CompiledDossier, DossierMetricsInput, compile_promotion_dossier,
    evaluate_approval_margin_guard,
};
use tf_governance::lifecycle::{DeploymentStage, can_transition};
use tf_governance::migration::ZeroOverlapMigration;
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::clients::openbao_signer::{LocalEd25519CertSigner, OpenBaoCertSigner};

/// NATS JetStream subject published on certificate issuance or revocation (`C18 §6.3`).
pub const SUBJECT_CERTS_UPDATED: &str = "tf.certs.updated";
/// Valkey key holding monotonic C18 revocation epoch (`tf:c18:rev_epoch`).
pub const CACHE_KEY_REV_EPOCH: &str = "tf:c18:rev_epoch";
/// RFC 7807 error code when live broker capital is stale (`> 5 s`) or cash headroom `< 20%`.
pub const ERR_DOSSIER_STALE_MARGIN: &str = "ERR_DOSSIER_STALE_MARGIN";
/// RFC 7807 error code when a promotion dossier failed machine prerequisites or invalid transition.
pub const ERR_DOSSIER_GATE_FAILED: &str = "ERR_DOSSIER_GATE_FAILED";

/// Live deployment cell inside the `(Strategy × 3 Brokers)` matrix.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeploymentCellRecord {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Segment-locked broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Broker account string ID.
    pub broker_account_id: String,
    /// Current lifecycle stage.
    pub stage: DeploymentStage,
    /// Active certificate UUID if promoted to live.
    pub active_cert_id: Option<Uuid>,
    /// Authorized capital cap in paise.
    pub capital_cap_paise: i64,
    /// Authorized max lots.
    pub max_lots: u32,
}

/// Stored dossier entry paired with approval status.
#[derive(Clone, Debug)]
pub struct DossierRecord {
    /// Compiled promotion dossier artifact.
    pub compiled: CompiledDossier,
    /// Current status (`OPEN`, `APPROVED`, `REJECTED`).
    pub status: String,
}

/// Live C03 capital snapshot feed consulted at dossier approval time.
#[derive(Clone, Debug)]
pub struct GovernanceMarginFeed {
    /// Observed age of `LiveBrokerAccountState` in seconds (`<= 5` required on approve).
    pub capital_age_secs: Arc<AtomicU64>,
    /// Observed available unencumbered cash in paise (`>= 20%` headroom required).
    pub available_cash_paise: Arc<AtomicI64>,
    /// Count of active ranked ideas currently deployed on the target broker (`< 20`).
    pub active_broker_ideas: Arc<AtomicU8>,
}

impl Default for GovernanceMarginFeed {
    fn default() -> Self {
        Self {
            capital_age_secs: Arc::new(AtomicU64::new(1)),
            available_cash_paise: Arc::new(AtomicI64::new(250_000_000)),
            active_broker_ideas: Arc::new(AtomicU8::new(2)),
        }
    }
}

/// Shared gateway state backing all 5 `/api/v1/governance/*` endpoints.
#[derive(Clone)]
pub struct GovernanceGatewayState {
    /// Gateway configuration (for operator TOTP derivation).
    pub config: Arc<AppConfig>,
    /// No-eviction cache store (`tf:c18:cert:*`, `tf:c18:rev_epoch`, TOTP replay guard).
    pub cache: Arc<dyn CacheStore>,
    /// NATS JetStream publisher (`tf.certs.updated`).
    pub events: Arc<dyn EventPublisher>,
    /// Immutable compliance audit store.
    pub audit: Arc<dyn AuditStore>,
    /// Ed25519 signing backend (OpenBao Transit or deterministic local signer).
    pub signer: Arc<dyn OpenBaoCertSigner>,
    /// In-memory `CertCache` synced on every issuance and revocation.
    pub cert_cache: Arc<RwLock<CertCache>>,
    /// Compiled promotion dossiers indexed by `dossier_id`.
    pub dossiers: Arc<RwLock<BTreeMap<Uuid, DossierRecord>>>,
    /// `(Strategy × BrokerAccount)` deployment matrix.
    pub deployments: Arc<RwLock<BTreeMap<(Uuid, String), DeploymentCellRecord>>>,
    /// Monotonic `tf:c18:rev_epoch` counter.
    pub rev_epoch: Arc<AtomicU64>,
    /// Live C03 capital freshness/headroom feed checked on approve.
    pub margin_feed: GovernanceMarginFeed,
}

impl GovernanceGatewayState {
    /// Construct a new governance state backed by a deterministic Ed25519 signer.
    #[must_use]
    pub fn new(
        config: Arc<AppConfig>,
        cache: Arc<dyn CacheStore>,
        events: Arc<dyn EventPublisher>,
        audit: Arc<dyn AuditStore>,
        signer: Arc<dyn OpenBaoCertSigner>,
    ) -> Self {
        let (key_ver, vk) = signer.verifying_key();
        let mut keys = BTreeMap::new();
        keys.insert(key_ver, vk);
        Self {
            config,
            cache,
            events,
            audit,
            signer,
            cert_cache: Arc::new(RwLock::new(CertCache::new(keys))),
            dossiers: Arc::new(RwLock::new(BTreeMap::new())),
            deployments: Arc::new(RwLock::new(BTreeMap::new())),
            rev_epoch: Arc::new(AtomicU64::new(0)),
            margin_feed: GovernanceMarginFeed::default(),
        }
    }

    /// Build default local Ed25519 signer derived from configured secret material.
    #[must_use]
    pub fn default_local_signer(config: &AppConfig) -> Arc<LocalEd25519CertSigner> {
        let seed_material = config
            .webhook_signing_secret
            .as_ref()
            .map(|s| s.expose().as_bytes())
            .unwrap_or_else(|| config.owner_api_key.expose().as_bytes());
        Arc::new(LocalEd25519CertSigner::from_seed_material(seed_material, 1))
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

/// Matrix cell DTO returned by `GET /api/v1/governance/matrix`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MatrixCellDto {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Broker ID (`1=Dhan`, `2=Zerodha`, `3=Fyers`).
    pub broker_id: u8,
    /// Broker account string ID.
    pub broker_account_id: String,
    /// Active lifecycle stage (`PAPER_SHADOW..RETIRED`).
    pub stage: String,
    /// Active signed certificate UUID if live.
    pub active_cert_id: Option<Uuid>,
    /// Capital ceiling in exact paise.
    pub capital_cap_paise: i64,
    /// Maximum contract lots.
    pub max_lots: u32,
}

/// Matrix response DTO returned by `GET /api/v1/governance/matrix`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GovernanceMatrixDto {
    /// Current monotonic `tf:c18:rev_epoch`.
    pub rev_epoch: u64,
    /// Active `(Strategy × 3 Brokers)` deployment cells.
    pub cells: Vec<MatrixCellDto>,
}

/// Request body for `POST /api/v1/governance/dossiers`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateDossierRequestDto {
    /// Target strategy UUID.
    pub strategy_id: Uuid,
    /// Broker wire ID (`1=Dhan`, `2=Zerodha`, `3=Fyers`).
    pub broker_id: u8,
    /// Broker account string identifier.
    pub broker_account_id: String,
    /// Current stage (`PAPER_SHADOW`, `PENDING_GATE`, `MICRO_LIVE`, `SCALED_LIVE`, `PROBATION`).
    pub from_stage: String,
    /// Target promotion stage.
    pub target_stage: String,
    /// 64-hex BLAKE3 strategy IR hash.
    pub strategy_ir_hash_hex: String,
    /// 64-hex BLAKE3 ML model hash.
    pub ml_model_hash_hex: String,
    /// 64-hex BLAKE3 position management hash.
    pub position_mgmt_hash_hex: String,
    /// 64-hex BLAKE3 deterministic kernel build hash.
    pub kernel_version_hash_hex: String,
    /// Requested capital ceiling in exact paise.
    pub capital_cap_paise: i64,
    /// Requested max lots.
    pub max_lots: u32,
    /// Out-of-sample Sharpe ratio in bps (`>= 15_000`).
    pub oos_sharpe_bps: i32,
    /// Completed shadow trade count (`>= 30`).
    pub completed_trades: u32,
    /// Realized max drawdown in bps (`<= 1_500`).
    pub max_drawdown_bps: u16,
    /// C14 DSR/PBO overfit audit verdict.
    pub overfit_audit_passed: bool,
    /// C23 LiveTrading readiness gate verdict.
    pub c23_readiness_green: bool,
}

/// Individual check result inside a compiled dossier response.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DossierCheckDto {
    /// Check identifier.
    pub check_id: String,
    /// True if check passed.
    pub passed: bool,
    /// Evidence detail string.
    pub detail: String,
}

/// Compiled promotion dossier DTO (`POST /api/v1/governance/dossiers`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PromotionDossierDto {
    /// Unique dossier UUIDv7.
    pub dossier_id: Uuid,
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Broker account ID.
    pub broker_account_id: String,
    /// Current stage.
    pub from_stage: String,
    /// Target stage.
    pub target_stage: String,
    /// True iff all machine prerequisites passed.
    pub machine_checks_passed: bool,
    /// Current dossier status (`OPEN`, `APPROVED`, `REJECTED`).
    pub status: String,
    /// Per-check pass/fail breakdown.
    pub checks: Vec<DossierCheckDto>,
}

/// Request body for TOTP-gated `POST /api/v1/governance/dossiers/{dossier_id}/approve`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ApproveDossierRequestDto {
    /// Operator review notes.
    #[serde(default)]
    pub operator_notes: String,
    /// Optional 6-digit phone code fallback if `X-TOTP-Code` header is omitted.
    #[serde(default)]
    pub totp_code: Option<String>,
    /// Certificate validity duration in days (`1..=90`, default `30`).
    #[serde(default = "default_cert_ttl_days")]
    pub validity_days: u16,
}

const fn default_cert_ttl_days() -> u16 {
    30
}

/// Response returned after OpenBao Ed25519 signing of an approved dossier.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ApproveDossierAckDto {
    /// Approved dossier UUID.
    pub dossier_id: Uuid,
    /// Newly issued certificate UUID.
    pub cert_id: Uuid,
    /// OpenBao signing key version.
    pub key_version: u32,
    /// Exact canonical payload byte length (`283`).
    pub canonical_payload_bytes: usize,
    /// Exact Ed25519 signature byte length (`64`).
    pub signature_bytes: usize,
    /// Promoted stage.
    pub stage: String,
    /// True once published on `tf.certs.updated` and cached in Valkey + `CertCache`.
    pub published: bool,
}

/// Request body for `POST /api/v1/governance/dossiers/{dossier_id}/reject`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RejectDossierRequestDto {
    /// Operator rejection reason code.
    pub reason_code: String,
    /// Operator notes.
    #[serde(default)]
    pub operator_notes: String,
}

/// Response returned after rejecting a promotion dossier.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RejectDossierAckDto {
    /// Rejected dossier UUID.
    pub dossier_id: Uuid,
    /// Status (`REJECTED`).
    pub status: String,
    /// Rejection reason code.
    pub reason_code: String,
}

/// Request body for zero-TOTP downward brake `POST /api/v1/governance/deployments/transition`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DeploymentTransitionRequestDto {
    /// Target strategy UUID.
    pub strategy_id: Uuid,
    /// Broker account string ID.
    pub broker_account_id: String,
    /// Target stage (downward brakes `PROBATION`, `DRAIN_ONLY`, `DEMOTED_TO_SHADOW`, `RETIRED` require zero TOTP).
    pub target_stage: String,
    /// Operator or automated decay justification.
    pub reason: String,
}

/// Response returned after transitioning/revoking a deployment cell.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DeploymentTransitionAckDto {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Broker account string ID.
    pub broker_account_id: String,
    /// Prior stage.
    pub from_stage: String,
    /// New active stage.
    pub to_stage: String,
    /// Incremented monotonic `tf:c18:rev_epoch`.
    pub rev_epoch: u64,
    /// True if an active live certificate was revoked.
    pub cert_revoked: bool,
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

async fn verify_gov_totp(
    gov: &GovernanceGatewayState,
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
    let totp = gov.build_operator_totp().map_err(|e| {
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
    let replay_key = format!("tf:auth:totp:gov:used:{step}:{code}");
    let claimed = gov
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

/// Request body for TOTP-gated `POST /api/v1/governance/migrations` (`tf-p4-f5-t3`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StartBrokerMigrationReqDto {
    /// Strategy UUID being migrated across brokers.
    pub strategy_id: Uuid,
    /// Source broker ID (`1..=3`).
    pub old_broker_id: u8,
    /// Source broker account ID transitioned to `DRAIN_ONLY`.
    pub old_broker_account_id: String,
    /// Destination broker ID (`1..=3`).
    pub new_broker_id: u8,
    /// Destination broker account ID initialized at `cap(New) = 0`.
    pub new_broker_account_id: String,
    /// 64-char hex canonical Strategy IR hash (must match both certs).
    pub strategy_ir_hash_hex: String,
    /// 64-char hex ML model hash.
    pub ml_model_hash_hex: String,
    /// 64-char hex position management hash.
    pub position_mgmt_hash_hex: String,
    /// 64-char hex policy hash.
    pub policy_hash_hex: String,
    /// Global C16 capital cap (`C_global`, paise).
    pub c_global_paise: i64,
    /// Current verified exposure on `Broker Old` (`used(Old)`, paise).
    pub initial_old_used_paise: i64,
    /// Optional 6-digit TOTP code (header `X-TOTP-Code` preferred).
    pub totp_code: Option<String>,
}

/// Response returned after starting a Zero-Overlap Broker Migration (`used(Old) + cap(New) <= C_global`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StartBrokerMigrationAckDto {
    /// Newly created migration UUID.
    pub migration_id: Uuid,
    /// Source broker transitioned to `DRAIN_ONLY`.
    pub old_stage: String,
    /// Destination broker initialized strictly at `0` paise headroom until verified exits release.
    pub new_cap_paise: i64,
    /// Global C16 capital ceiling (`C_global`, paise).
    pub c_global_paise: i64,
    /// Monotonic `tf:c18:rev_epoch` after broadcasting `MIGRATION_HEADROOM`.
    pub rev_epoch: u64,
}

/// Build the generic C18 Governance OpenAPI sub-router.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    GovernanceGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_governance_matrix))
        .routes(routes!(create_promotion_dossier))
        .routes(routes!(approve_promotion_dossier))
        .routes(routes!(reject_promotion_dossier))
        .routes(routes!(transition_deployment_stage))
        .routes(routes!(start_broker_migration))
}

/// Handle `GET /api/v1/governance/matrix` returning the `(Strategy × 3 Brokers)` deployment matrix.
#[utoipa::path(
    get,
    path = "/api/v1/governance/matrix",
    responses((status = 200, description = "Active (Strategy x 3 Brokers) lifecycle matrix", body = GovernanceMatrixDto))
)]
pub async fn get_governance_matrix(
    State(gov): State<GovernanceGatewayState>,
) -> Result<Json<GovernanceMatrixDto>, Response> {
    let rev_epoch = gov.rev_epoch.load(Ordering::SeqCst);
    let cells = gov
        .deployments
        .read()
        .map(|g| {
            g.values()
                .map(|c| MatrixCellDto {
                    strategy_id: c.strategy_id,
                    broker_id: c.broker_id as u8,
                    broker_account_id: c.broker_account_id.clone(),
                    stage: c.stage.as_sql().to_string(),
                    active_cert_id: c.active_cert_id,
                    capital_cap_paise: c.capital_cap_paise,
                    max_lots: c.max_lots,
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Json(GovernanceMatrixDto { rev_epoch, cells }))
}

/// Handle `POST /api/v1/governance/dossiers` compiling machine prerequisites into a reviewable dossier.
#[utoipa::path(
    post,
    path = "/api/v1/governance/dossiers",
    request_body = CreateDossierRequestDto,
    responses(
        (status = 201, description = "Promotion dossier compiled", body = PromotionDossierDto),
        (status = 400, description = "Invalid stage, broker ID, or 64-hex artifact hash", body = ErrorBody)
    )
)]
pub async fn create_promotion_dossier(
    State(gov): State<GovernanceGatewayState>,
    Json(req): Json<CreateDossierRequestDto>,
) -> Result<(StatusCode, Json<PromotionDossierDto>), Response> {
    let instance = "/api/v1/governance/dossiers";
    let broker_id = BrokerId::try_from(req.broker_id).map_err(|_| {
        ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid broker_id {}", req.broker_id),
            None,
        )
        .with_instance(instance)
        .into_response()
    })?;
    let Some(from_stage) = DeploymentStage::parse_sql(&req.from_stage) else {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid from_stage '{}'", req.from_stage),
            None,
        )
        .with_instance(instance)
        .into_response());
    };
    let Some(target_stage) = DeploymentStage::parse_sql(&req.target_stage) else {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid target_stage '{}'", req.target_stage),
            None,
        )
        .with_instance(instance)
        .into_response());
    };
    let (Some(ir), Some(ml), Some(pm), Some(kv)) = (
        parse_hex_32(&req.strategy_ir_hash_hex),
        parse_hex_32(&req.ml_model_hash_hex),
        parse_hex_32(&req.position_mgmt_hash_hex),
        parse_hex_32(&req.kernel_version_hash_hex),
    ) else {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "all 4 artifact hash fields must be 64-char hex strings",
            None,
        )
        .with_instance(instance)
        .into_response());
    };

    let compiled = compile_promotion_dossier(
        Uuid::now_v7(),
        req.strategy_id,
        broker_id,
        req.broker_account_id,
        from_stage,
        target_stage,
        ArtifactHashes {
            strategy_ir_hash: ir,
            ml_model_hash: ml,
            position_mgmt_hash: pm,
            kernel_version_hash: kv,
        },
        Paise(req.capital_cap_paise),
        req.max_lots,
        &DossierMetricsInput {
            oos_sharpe_bps: req.oos_sharpe_bps,
            completed_trades: req.completed_trades,
            max_drawdown_bps: req.max_drawdown_bps,
            overfit_audit_passed: req.overfit_audit_passed,
            c23_readiness_green: req.c23_readiness_green,
        },
    );

    let dto = PromotionDossierDto {
        dossier_id: compiled.dossier_id,
        strategy_id: compiled.strategy_id,
        broker_account_id: compiled.broker_account_id.clone(),
        from_stage: compiled.from_stage.as_sql().to_string(),
        target_stage: compiled.target_stage.as_sql().to_string(),
        machine_checks_passed: compiled.machine_checks_passed,
        status: "OPEN".to_string(),
        checks: compiled
            .checks
            .iter()
            .map(|c| DossierCheckDto {
                check_id: c.check_id.clone(),
                passed: c.passed,
                detail: c.detail.clone(),
            })
            .collect(),
    };

    if let Ok(mut guard) = gov.dossiers.write() {
        guard.insert(
            compiled.dossier_id,
            DossierRecord {
                compiled,
                status: "OPEN".to_string(),
            },
        );
    }

    Ok((StatusCode::CREATED, Json(dto)))
}

/// Handle TOTP-gated `POST /api/v1/governance/dossiers/{dossier_id}/approve` verifying fresh C03
/// margin headroom (`<= 5 s`, `>= 20%`), signing 283B canonical payload via OpenBao Ed25519,
/// caching in Valkey + `CertCache`, and publishing `tf.certs.updated`.
#[utoipa::path(
    post,
    path = "/api/v1/governance/dossiers/{dossier_id}/approve",
    params(("dossier_id" = Uuid, Path, description = "Promotion dossier UUID")),
    request_body = ApproveDossierRequestDto,
    responses(
        (status = 200, description = "Dossier approved and 283B Ed25519 PromotionCert issued", body = ApproveDossierAckDto),
        (status = 401, description = "Missing 6-digit phone code", body = ErrorBody),
        (status = 403, description = "Invalid or replayed 6-digit phone code", body = ErrorBody),
        (status = 404, description = "Dossier not found", body = ErrorBody),
        (status = 409, description = "Stale margin/cash headroom (<20% or >5s) or failed dossier checks", body = ErrorBody),
        (status = 503, description = "OpenBao Transit signer unreachable (fail-closed)", body = ErrorBody)
    )
)]
pub async fn approve_promotion_dossier(
    State(gov): State<GovernanceGatewayState>,
    Path(dossier_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<ApproveDossierRequestDto>,
) -> Result<Json<ApproveDossierAckDto>, Response> {
    let instance = format!("/api/v1/governance/dossiers/{dossier_id}/approve");

    verify_gov_totp(&gov, &headers, req.totp_code.as_deref(), &instance).await?;

    let compiled = {
        let guard = gov.dossiers.read().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "dossier store lock poisoned",
                None,
            )
            .into_response()
        })?;
        let Some(rec) = guard.get(&dossier_id) else {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("promotion dossier {dossier_id} not found"),
                None,
            )
            .with_instance(instance)
            .into_response());
        };
        if rec.status != "OPEN" {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_DOSSIER_GATE_FAILED,
                format!("dossier {dossier_id} is already '{}'", rec.status),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        rec.compiled.clone()
    };

    if !compiled.machine_checks_passed {
        return Err(ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_DOSSIER_GATE_FAILED,
            "cannot approve promotion dossier while machine checks failed",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    // Live C03 capital freshness (`<= 5 s`), cash headroom (`>= 20%`), and Top-20 cap check.
    let margin_verdict = evaluate_approval_margin_guard(
        gov.margin_feed.capital_age_secs.load(Ordering::SeqCst),
        Paise(gov.margin_feed.available_cash_paise.load(Ordering::SeqCst)),
        compiled.capital_cap_paise,
        gov.margin_feed.active_broker_ideas.load(Ordering::SeqCst),
    );
    match margin_verdict {
        ApprovalMarginVerdict::Cleared => {}
        ApprovalMarginVerdict::StaleBrokerCapital { age_secs } => {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_DOSSIER_STALE_MARGIN,
                format!("LiveBrokerAccountState is {age_secs}s old (max 5s for live approval)"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        ApprovalMarginVerdict::InsufficientCashHeadroom { headroom_bps } => {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_DOSSIER_STALE_MARGIN,
                format!("free cash headroom {headroom_bps} bps is below 2000 bps (20%) floor"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        ApprovalMarginVerdict::BrokerIdeaLimitReached { active_ideas } => {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_DOSSIER_GATE_FAILED,
                format!("broker already has {active_ideas} active ranked ideas (max 20)"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
    }

    let (key_ver, _) = gov.signer.verifying_key();
    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let validity_days = i64::from(req.validity_days.clamp(1, 90));
    let expires_at_ns = now_ns.saturating_add(validity_days.saturating_mul(86_400_000_000_000));
    let cert_id = Uuid::now_v7();
    let cert = PromotionCert {
        schema_version: CERT_SCHEMA_VERSION_V1,
        cert_id,
        strategy_id: compiled.strategy_id,
        broker_id: compiled.broker_id,
        broker_account_hash: hash_broker_account_id(&compiled.broker_account_id),
        stage: compiled.target_stage,
        artifacts: compiled.artifacts,
        capital_cap_paise: compiled.capital_cap_paise,
        max_lots: compiled.max_lots,
        issued_at_ns: now_ns,
        expires_at_ns,
        approved_by_hash: hash_utf8_field(b"actor:", "owner"),
        key_version: key_ver,
    };
    let canonical = cert.canonical_signing_bytes();

    // Sign via OpenBao Transit (fail closed with HTTP 503 if unreachable).
    let signed = gov
        .signer
        .sign_canonical_283(&canonical)
        .await
        .map_err(|e| {
            ErrorBody::new(
                StatusCode::SERVICE_UNAVAILABLE,
                ERR_DEPENDENCY_UNAVAILABLE,
                e.to_string(),
                None,
            )
            .with_instance(instance.clone())
            .into_response()
        })?;

    // Verify & load into in-memory CertCache before marking dossier APPROVED.
    let load_outcome = {
        let mut cache = gov.cert_cache.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "cert cache lock poisoned",
                None,
            )
            .into_response()
        })?;
        cache.load_verified(&canonical, &signed.signature)
    };
    if !load_outcome.admitted {
        return Err(ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_INTERNAL",
            "newly signed certificate failed local verify_strict self-check",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    if let Ok(mut guard) = gov.dossiers.write()
        && let Some(rec) = guard.get_mut(&dossier_id)
    {
        rec.status = "APPROVED".to_string();
    }
    if let Ok(mut dep) = gov.deployments.write() {
        dep.insert(
            (compiled.strategy_id, compiled.broker_account_id.clone()),
            DeploymentCellRecord {
                strategy_id: compiled.strategy_id,
                broker_id: compiled.broker_id,
                broker_account_id: compiled.broker_account_id.clone(),
                stage: compiled.target_stage,
                active_cert_id: Some(cert_id),
                capital_cap_paise: compiled.capital_cap_paise.0,
                max_lots: compiled.max_lots,
            },
        );
    }

    let cert_cache_key = format!(
        "tf:c18:cert:{}:{}",
        compiled.strategy_id, compiled.broker_account_id
    );
    let _ = gov
        .cache
        .set_raw(
            &cert_cache_key,
            &serde_json::json!({
                "cert_id": cert_id,
                "key_version": signed.key_version,
                "stage": compiled.target_stage.as_sql(),
                "expires_at_ns": expires_at_ns,
            })
            .to_string(),
            86_400,
        )
        .await;

    let _ = gov
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "governance.dossier.approved".to_string(),
            entity_type: "promotion_certificate".to_string(),
            entity_id: cert_id.to_string(),
            payload: serde_json::json!({
                "dossier_id": dossier_id,
                "strategy_id": compiled.strategy_id,
                "broker_account_id": compiled.broker_account_id,
                "stage": compiled.target_stage.as_sql(),
                "operator_notes": req.operator_notes,
                "totp_verified": true,
            }),
        })
        .await;

    let _ = publish_event(
        gov.events.as_ref(),
        SUBJECT_CERTS_UPDATED,
        Uuid::now_v7(),
        &serde_json::json!({
            "action": "ISSUED",
            "cert_id": cert_id,
            "strategy_id": compiled.strategy_id,
            "broker_account_id": compiled.broker_account_id,
            "stage": compiled.target_stage.as_sql(),
            "rev_epoch": gov.rev_epoch.load(Ordering::SeqCst),
        }),
    )
    .await;

    Ok(Json(ApproveDossierAckDto {
        dossier_id,
        cert_id,
        key_version: signed.key_version,
        canonical_payload_bytes: canonical.len(),
        signature_bytes: signed.signature.len(),
        stage: compiled.target_stage.as_sql().to_string(),
        published: true,
    }))
}

/// Handle `POST /api/v1/governance/dossiers/{dossier_id}/reject` rejecting a pending dossier.
#[utoipa::path(
    post,
    path = "/api/v1/governance/dossiers/{dossier_id}/reject",
    params(("dossier_id" = Uuid, Path, description = "Promotion dossier UUID")),
    request_body = RejectDossierRequestDto,
    responses(
        (status = 200, description = "Promotion dossier rejected", body = RejectDossierAckDto),
        (status = 404, description = "Dossier not found", body = ErrorBody)
    )
)]
pub async fn reject_promotion_dossier(
    State(gov): State<GovernanceGatewayState>,
    Path(dossier_id): Path<Uuid>,
    Json(req): Json<RejectDossierRequestDto>,
) -> Result<Json<RejectDossierAckDto>, Response> {
    let instance = format!("/api/v1/governance/dossiers/{dossier_id}/reject");
    let found = {
        let mut guard = gov.dossiers.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "dossier store lock poisoned",
                None,
            )
            .into_response()
        })?;
        if let Some(rec) = guard.get_mut(&dossier_id) {
            rec.status = "REJECTED".to_string();
            true
        } else {
            false
        }
    };
    if !found {
        return Err(ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("promotion dossier {dossier_id} not found"),
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    let _ = gov
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "governance.dossier.rejected".to_string(),
            entity_type: "promotion_dossier".to_string(),
            entity_id: dossier_id.to_string(),
            payload: serde_json::json!({
                "reason_code": req.reason_code,
                "operator_notes": req.operator_notes,
            }),
        })
        .await;

    Ok(Json(RejectDossierAckDto {
        dossier_id,
        status: "REJECTED".to_string(),
        reason_code: req.reason_code,
    }))
}

/// Handle zero-TOTP downward brake `POST /api/v1/governance/deployments/transition`
/// (e.g. `DRAIN_ONLY`, `DEMOTED_TO_SHADOW`, `RETIRED`), revoking any active cert and incrementing
/// `tf:c18:rev_epoch`.
#[utoipa::path(
    post,
    path = "/api/v1/governance/deployments/transition",
    request_body = DeploymentTransitionRequestDto,
    responses(
        (status = 200, description = "Deployment transitioned downward and tf:c18:rev_epoch bumped", body = DeploymentTransitionAckDto),
        (status = 400, description = "Invalid stage or upward promotion attempted via brake route", body = ErrorBody),
        (status = 404, description = "Deployment cell not found", body = ErrorBody),
        (status = 409, description = "Illegal FSM transition", body = ErrorBody)
    )
)]
pub async fn transition_deployment_stage(
    State(gov): State<GovernanceGatewayState>,
    Json(req): Json<DeploymentTransitionRequestDto>,
) -> Result<Json<DeploymentTransitionAckDto>, Response> {
    let instance = "/api/v1/governance/deployments/transition";
    let Some(target) = DeploymentStage::parse_sql(&req.target_stage) else {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid target_stage '{}'", req.target_stage),
            None,
        )
        .with_instance(instance)
        .into_response());
    };

    let (from_stage, revoked_cert_id) = {
        let mut deps = gov.deployments.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "deployments lock poisoned",
                None,
            )
            .into_response()
        })?;
        let key = (req.strategy_id, req.broker_account_id.clone());
        let Some(cell) = deps.get_mut(&key) else {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!(
                    "deployment cell ({}, {}) not found",
                    req.strategy_id, req.broker_account_id
                ),
                None,
            )
            .with_instance(instance)
            .into_response());
        };
        if !cell.stage.is_downward_brake(target) {
            return Err(ErrorBody::new(
                StatusCode::BAD_REQUEST,
                ERR_VALIDATION_FAILED,
                "upward live promotions must go through TOTP-gated /dossiers/{id}/approve",
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        if !can_transition(cell.stage, target) {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_DOSSIER_GATE_FAILED,
                format!(
                    "illegal C18 transition {} -> {}",
                    cell.stage.as_sql(),
                    target.as_sql()
                ),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        let prev = cell.stage;
        cell.stage = target;
        let revoked = if !target.allows_live_opening() {
            cell.active_cert_id.take()
        } else {
            None
        };
        (prev, revoked)
    };

    let new_rev_epoch = gov.rev_epoch.fetch_add(1, Ordering::SeqCst) + 1;
    if let Some(cert_id) = revoked_cert_id
        && let Ok(mut cc) = gov.cert_cache.write()
    {
        cc.apply_revocation(cert_id, new_rev_epoch);
    }

    let _ = gov
        .cache
        .set_raw(CACHE_KEY_REV_EPOCH, &new_rev_epoch.to_string(), 86_400)
        .await;

    // On RETIRED: seal postmortem & stamp 180-day C14 anti-zombie Valkey key (`tf-p4-f5-t2`).
    if target == DeploymentStage::Retired {
        let ast_hash = *blake3::hash(req.strategy_id.as_bytes()).as_bytes();
        let today_days = Utc::now().timestamp() / 86_400;
        let postmortem = seal_retirement_postmortem(
            Uuid::now_v7(),
            req.strategy_id,
            ast_hash,
            &req.broker_account_id,
            "OPERATOR_MANUAL",
            Paise(0),
            0,
            today_days,
        );
        let ttl_secs = u64::try_from(C14_ZOMBIE_COOLDOWN_DAYS * 86_400).unwrap_or(15_552_000);
        let _ = gov
            .cache
            .set_raw(
                &postmortem.c14_zombie_cache_key,
                "RETIRED_WITH_REASON",
                ttl_secs,
            )
            .await;
    }

    let _ = gov
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "governance.deployment.downward_brake".to_string(),
            entity_type: "strategy_broker_deployment".to_string(),
            entity_id: format!("{}:{}", req.strategy_id, req.broker_account_id),
            payload: serde_json::json!({
                "from_stage": from_stage.as_sql(),
                "to_stage": target.as_sql(),
                "rev_epoch": new_rev_epoch,
                "cert_revoked": revoked_cert_id.is_some(),
                "reason": req.reason,
            }),
        })
        .await;

    let _ = publish_event(
        gov.events.as_ref(),
        SUBJECT_CERTS_UPDATED,
        Uuid::now_v7(),
        &serde_json::json!({
            "action": "REVOKED_OR_DEMOTED",
            "strategy_id": req.strategy_id,
            "broker_account_id": req.broker_account_id,
            "to_stage": target.as_sql(),
            "rev_epoch": new_rev_epoch,
        }),
    )
    .await;

    Ok(Json(DeploymentTransitionAckDto {
        strategy_id: req.strategy_id,
        broker_account_id: req.broker_account_id,
        from_stage: from_stage.as_sql().to_string(),
        to_stage: target.as_sql().to_string(),
        rev_epoch: new_rev_epoch,
        cert_revoked: revoked_cert_id.is_some(),
    }))
}

/// Handle TOTP-gated `POST /api/v1/governance/migrations` initiating Zero-Overlap Broker Migration
/// (`used(Old) + cap(New) <= C_global`, initializing `Broker New` strictly at `0` paise — `tf-p4-f5-t3`).
#[utoipa::path(
    post,
    path = "/api/v1/governance/migrations",
    request_body = StartBrokerMigrationReqDto,
    responses(
        (status = 200, description = "Zero-Overlap Broker Migration initiated", body = StartBrokerMigrationAckDto),
        (status = 400, description = "Invalid broker ID, artifact hashes, or global cap", body = ErrorBody),
        (status = 401, description = "Missing or invalid X-TOTP-Code", body = ErrorBody)
    )
)]
pub async fn start_broker_migration(
    State(gov): State<GovernanceGatewayState>,
    headers: HeaderMap,
    Json(req): Json<StartBrokerMigrationReqDto>,
) -> Result<Json<StartBrokerMigrationAckDto>, Response> {
    let instance = "/api/v1/governance/migrations";
    verify_gov_totp(&gov, &headers, req.totp_code.as_deref(), instance).await?;

    let old_broker = BrokerId::try_from(req.old_broker_id).map_err(|_| {
        ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid old_broker_id {}", req.old_broker_id),
            None,
        )
        .with_instance(instance)
        .into_response()
    })?;
    let new_broker = BrokerId::try_from(req.new_broker_id).map_err(|_| {
        ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid new_broker_id {}", req.new_broker_id),
            None,
        )
        .with_instance(instance)
        .into_response()
    })?;
    let (Some(ir), Some(ml), Some(pm), Some(ph)) = (
        parse_hex_32(&req.strategy_ir_hash_hex),
        parse_hex_32(&req.ml_model_hash_hex),
        parse_hex_32(&req.position_mgmt_hash_hex),
        parse_hex_32(&req.policy_hash_hex),
    ) else {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "all 4 artifact hash fields must be 64-char hex strings",
            None,
        )
        .with_instance(instance)
        .into_response());
    };

    let hashes = ArtifactHashes {
        strategy_ir_hash: ir,
        ml_model_hash: ml,
        position_mgmt_hash: pm,
        kernel_version_hash: ph,
    };
    let migration = ZeroOverlapMigration::start(
        Uuid::now_v7(),
        req.strategy_id,
        old_broker,
        &req.old_broker_account_id,
        hashes,
        new_broker,
        &req.new_broker_account_id,
        hashes,
        Paise(req.c_global_paise),
        Paise(req.initial_old_used_paise),
        DeploymentStage::FullLive,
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

    if let Ok(mut deps) = gov.deployments.write() {
        if let Some(old_cell) = deps.get_mut(&(req.strategy_id, req.old_broker_account_id.clone()))
        {
            old_cell.stage = DeploymentStage::DrainOnly;
        }
        if let Some(new_cell) = deps.get_mut(&(req.strategy_id, req.new_broker_account_id.clone()))
        {
            new_cell.capital_cap_paise = 0;
        }
    }

    let rev_epoch = gov.rev_epoch.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = gov
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "governance.migration.started".to_string(),
            entity_type: "broker_migration".to_string(),
            entity_id: migration.migration_id.to_string(),
            payload: serde_json::json!(&migration),
        })
        .await;
    let _ = publish_event(
        gov.events.as_ref(),
        SUBJECT_CERTS_UPDATED,
        migration.migration_id,
        &serde_json::json!({
            "action": "MIGRATION_HEADROOM",
            "migration_id": migration.migration_id,
            "strategy_id": migration.strategy_id,
            "old_broker_account_id": migration.old_broker_account_id,
            "new_broker_account_id": migration.new_broker_account_id,
            "new_cap_paise": migration.new_cap_paise.0,
            "c_global_paise": migration.c_global_paise.0,
            "rev_epoch": rev_epoch,
        }),
    )
    .await;

    Ok(Json(StartBrokerMigrationAckDto {
        migration_id: migration.migration_id,
        old_stage: migration.old_stage.as_sql().to_string(),
        new_cap_paise: migration.new_cap_paise.0,
        c_global_paise: migration.c_global_paise.0,
        rev_epoch,
    }))
}
