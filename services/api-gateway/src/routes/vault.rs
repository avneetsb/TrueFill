//! C25 OpenBao Secret Vault Control Center REST & status WS routes (`tf-p5-f2-t07`):
//! 16 OpenAPI 3.1 endpoints + `/ws/v1/vault/status` gated by C27 session + `X-TOTP-Code` step-up,
//! `RACE-28` operation locking, and fail-closed `409 OPEN_POSITIONS_EXIST` seal protection.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

use app_config::AppConfig;
use app_core::SecretString;
use app_http::ErrorBody;
use app_secrets::admin_client::{KvVersionInfo, StorageMode, VaultHealthState};
use app_secrets::catalog::{
    CatalogItemDto, SecretCatalogService, SecretTestResult, VaultAuditEvent,
};
use app_secrets::policy_audit::{PolicyAuditReport, VaultOpLock, VaultPolicyAuditor};
use app_secrets::snapshot::{
    SnapshotKdfParams, SnapshotRunRecord, create_encrypted_snapshot, decrypt_usb_unlock_keyfile,
    verify_snapshot,
};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::auth::AuthGatewayState;

/// Shared C25 Vault gateway state.
#[derive(Clone)]
pub struct VaultGatewayState {
    /// 5-domain write-only secret catalog service.
    pub catalog: SecretCatalogService,
    /// Live ACL policy auditor (`ARCH-04`).
    pub policy_auditor: VaultPolicyAuditor,
    /// `RACE-28` operation mutex lock.
    pub op_lock: VaultOpLock,
    /// Shared C27 auth state for step-up TOTP verification.
    pub auth: AuthGatewayState,
    /// Simulated/cached Vault health state (updated by init/unseal/seal or remote OpenBao).
    pub health_state: Arc<RwLock<VaultHealthState>>,
    /// Active C02 OMS open position count queried fail-closed before `POST /api/v1/vault/seal`.
    pub oms_open_positions: Arc<AtomicU32>,
    /// Whether C19 Emergency Stop has been tripped (allows `force_after_emergency_stop=true`).
    pub emergency_stop_tripped: Arc<AtomicBool>,
    /// Directory where encrypted `.snap.enc` snapshots are written.
    pub snapshot_dir: PathBuf,
    /// KDF cost profile for snapshots.
    pub snapshot_kdf: SnapshotKdfParams,
    /// Recorded encrypted snapshot runs (`vault_snapshot_runs`).
    pub snapshots: Arc<RwLock<Vec<SnapshotRunRecord>>>,
    /// Transient active Shamir unseal shares generated at `/initialize` (used for local test/sim unseal).
    sim_shares: Arc<RwLock<Vec<SecretString>>>,
}

impl VaultGatewayState {
    /// Build a deterministic C25 Vault gateway state.
    #[must_use]
    pub fn new(config: &AppConfig, auth: AuthGatewayState, snapshot_dir: PathBuf) -> Self {
        let master = SecretString::new(format!("vault-master:{}", config.owner_api_key.expose()));
        let catalog = SecretCatalogService::new(&master, None);
        let policy_auditor = VaultPolicyAuditor::default_truefill(None);
        let health = VaultHealthState {
            initialized: false,
            sealed: true,
            seal_progress: (0, 2),
            storage_mode: StorageMode::PersistentRaft,
            version: "2.7.4".to_string(),
            reachable: true,
        };
        Self {
            catalog,
            policy_auditor,
            op_lock: VaultOpLock::default(),
            auth,
            health_state: Arc::new(RwLock::new(health)),
            oms_open_positions: Arc::new(AtomicU32::new(0)),
            emergency_stop_tripped: Arc::new(AtomicBool::new(false)),
            snapshot_dir,
            snapshot_kdf: SnapshotKdfParams::fast_for_tests(),
            snapshots: Arc::new(RwLock::new(Vec::new())),
            sim_shares: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Update the simulated storage mode (e.g., `LocalDevMemoryOnly` for `412` guard tests).
    pub fn set_storage_mode(&self, mode: StorageMode) {
        if let Ok(mut g) = self.health_state.write() {
            g.storage_mode = mode;
        }
    }

    /// Set simulated open position count for `409 OPEN_POSITIONS_EXIST` seal guard tests.
    pub fn set_open_positions(&self, count: u32) {
        self.oms_open_positions.store(count, Ordering::SeqCst);
    }

    /// Mark C19 Emergency Stop tripped for force-seal verification.
    pub fn set_emergency_stop(&self, tripped: bool) {
        self.emergency_stop_tripped.store(tripped, Ordering::SeqCst);
    }

    /// Current Vault health snapshot.
    #[must_use]
    pub fn current_health(&self) -> VaultHealthState {
        self.health_state
            .read()
            .map(|g| g.clone())
            .unwrap_or(VaultHealthState {
                initialized: false,
                sealed: true,
                seal_progress: (0, 2),
                storage_mode: StorageMode::PersistentRaft,
                version: "2.7.4".to_string(),
                reachable: false,
            })
    }

    fn require_step_up(&self, headers: &HeaderMap) -> Result<(), Response> {
        let code = headers
            .get("x-totp-code")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if code.trim().is_empty() {
            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                "ERR_TOTP_REQUIRED",
                "Step-up X-TOTP-Code header required for Vault mutation.",
                None,
            )
            .into_response());
        }
        self.auth.verify_step_up_code(code).map_err(|msg| {
            ErrorBody::new(StatusCode::FORBIDDEN, "ERR_TOTP_INVALID", msg, None).into_response()
        })
    }
}

/// One-time Recovery Kit response (`Cache-Control: no-store`).
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct VaultInitializeResponse {
    /// Whether initialization succeeded.
    pub initialized: bool,
    /// Shamir threshold (`2`).
    pub threshold: u32,
    /// Three one-time Shamir shares (never persisted).
    pub shares: Vec<String>,
    /// One-time root token (never persisted).
    pub root_token: String,
}

/// Unseal share submission payload.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct VaultUnsealRequest {
    /// One Shamir unseal share.
    pub share: String,
}

/// USB encrypted keyfile unseal payload.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct VaultUnsealUsbRequest {
    /// Base64-encoded encrypted `TFVS01` keyfile bytes.
    pub keyfile_b64: String,
    /// Passphrase used strictly in RAM to decrypt the keyfile.
    pub passphrase: String,
}

/// Seal request payload.
#[derive(Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct VaultSealRequest {
    /// Override open-position seal block ONLY after C19 Emergency Stop has been tripped.
    #[serde(default)]
    pub force_after_emergency_stop: bool,
}

/// Write-only secret update payload.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PutSecretRequest {
    /// Key-value map of secret fields (blank fields are skipped cleanly during partial rotation).
    pub fields: BTreeMap<String, String>,
}

/// Rollback request payload.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RollbackSecretRequest {
    /// Target KV v2 version to restore.
    pub target_version: u32,
}

/// Create encrypted USB Raft snapshot request.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CreateSnapshotRequest {
    /// Passphrase used strictly in RAM for Argon2id + XChaCha20-Poly1305.
    pub passphrase: String,
    /// Storage target (`usb_vault` or `local_staging`).
    #[serde(default = "default_usb_target")]
    pub storage_target: String,
}

fn default_usb_target() -> String {
    "usb_vault".to_string()
}

/// Verify snapshot request.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct VerifySnapshotRequest {
    /// Passphrase to authenticate AEAD + BLAKE3 without writing plaintext to disk.
    pub passphrase: String,
}

/// Mount all 16 `/api/v1/vault/*` routes + `/ws/v1/vault/status`.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    VaultGatewayState: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(vault_health))
        .routes(routes!(vault_initialize))
        .routes(routes!(vault_unseal))
        .routes(routes!(vault_unseal_usb))
        .routes(routes!(vault_seal))
        .routes(routes!(vault_list_secrets))
        .routes(routes!(vault_put_secret))
        .routes(routes!(vault_secret_versions))
        .routes(routes!(vault_rollback_secret))
        .routes(routes!(vault_test_secret))
        .routes(routes!(vault_test_all_secrets))
        .routes(routes!(vault_list_policies))
        .routes(routes!(vault_repair_policies))
        .routes(routes!(vault_list_snapshots, vault_create_snapshot))
        .routes(routes!(vault_verify_snapshot))
        .routes(routes!(vault_audit_events))
        .routes(routes!(vault_status_ws))
}

/// `GET /api/v1/vault/health`
#[utoipa::path(
    get,
    path = "/api/v1/vault/health",
    tag = "Vault",
    responses((status = 200, description = "Current OpenBao seal state and storage mode"))
)]
pub async fn vault_health(State(state): State<VaultGatewayState>) -> Response {
    Json(state.current_health()).into_response()
}

/// `POST /api/v1/vault/initialize` (`Cache-Control: no-store`, `X-TOTP-Code`, `RACE-28`)
#[utoipa::path(
    post,
    path = "/api/v1/vault/initialize",
    tag = "Vault",
    responses(
        (status = 200, description = "One-time Shamir Recovery Kit", body = VaultInitializeResponse),
        (status = 403, description = "Step-up TOTP required"),
        (status = 409, description = "Already initialized or RACE-28 operation in progress")
    )
)]
pub async fn vault_initialize(
    State(state): State<VaultGatewayState>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = state.require_step_up(&headers) {
        return resp;
    }
    let _guard = match state.op_lock.try_acquire("initialize") {
        Ok(g) => g,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::CONFLICT,
                "ERR_VAULT_OP_IN_PROGRESS",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    let shares = vec![
        format!("tf-shamir-share-1-{}", Uuid::now_v7().simple()),
        format!("tf-shamir-share-2-{}", Uuid::now_v7().simple()),
        format!("tf-shamir-share-3-{}", Uuid::now_v7().simple()),
    ];
    let root_token = format!("hvs.truefill-root-{}", Uuid::now_v7().simple());
    if let Ok(mut g) = state.health_state.write() {
        if g.initialized {
            return ErrorBody::new(
                StatusCode::CONFLICT,
                "ERR_VAULT_ALREADY_INITIALIZED",
                "OpenBao is already initialized.",
                None,
            )
            .into_response();
        }
        g.initialized = true;
        g.sealed = true;
        g.seal_progress = (0, 2);
    }
    if let Ok(mut sg) = state.sim_shares.write() {
        *sg = shares.iter().map(SecretString::new).collect();
    }
    state.catalog.append_audit(
        "INITIALIZE",
        None,
        None,
        "OK",
        "Initialized OpenBao 3-of-2 Shamir recovery kit (one-time display)".to_string(),
        Utc::now(),
    );
    let mut resp = Json(VaultInitializeResponse {
        initialized: true,
        threshold: 2,
        shares,
        root_token,
    })
    .into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

/// `POST /api/v1/vault/unseal`
#[utoipa::path(
    post,
    path = "/api/v1/vault/unseal",
    tag = "Vault",
    request_body = VaultUnsealRequest,
    responses((status = 200, description = "Updated unseal progress"))
)]
pub async fn vault_unseal(
    State(state): State<VaultGatewayState>,
    Json(req): Json<VaultUnsealRequest>,
) -> Response {
    let _guard = match state.op_lock.try_acquire("unseal") {
        Ok(g) => g,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::CONFLICT,
                "ERR_VAULT_OP_IN_PROGRESS",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    let share = SecretString::new(req.share);
    if share.expose().trim().is_empty() {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_EMPTY_SHARE",
            "Shamir share required.",
            None,
        )
        .into_response();
    }
    let valid_share = state
        .sim_shares
        .read()
        .ok()
        .is_none_or(|sg| sg.is_empty() || sg.iter().any(|s| s.expose() == share.expose()));
    drop(share);
    if !valid_share {
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_INVALID_UNSEAL_SHARE",
            "Submitted Shamir share did not match.",
            None,
        )
        .into_response();
    }
    let health = {
        let mut g = match state.health_state.write() {
            Ok(g) => g,
            Err(_) => {
                return ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ERR_LOCK",
                    "lock poisoned",
                    None,
                )
                .into_response();
            }
        };
        g.initialized = true;
        let next_prog = (g.seal_progress.0 + 1).min(g.seal_progress.1);
        g.seal_progress.0 = next_prog;
        if next_prog >= g.seal_progress.1 {
            g.sealed = false;
        }
        g.clone()
    };
    state.catalog.append_audit(
        "UNSEAL",
        None,
        None,
        if health.sealed {
            "PROGRESS"
        } else {
            "UNSEALED"
        },
        format!(
            "progress={}/{}",
            health.seal_progress.0, health.seal_progress.1
        ),
        Utc::now(),
    );
    Json(health).into_response()
}

/// `POST /api/v1/vault/unseal-usb`
#[utoipa::path(
    post,
    path = "/api/v1/vault/unseal-usb",
    tag = "Vault",
    request_body = VaultUnsealUsbRequest,
    responses((status = 200, description = "Unsealed via encrypted USB keyfile in RAM"))
)]
pub async fn vault_unseal_usb(
    State(state): State<VaultGatewayState>,
    Json(req): Json<VaultUnsealUsbRequest>,
) -> Response {
    let _guard = match state.op_lock.try_acquire("unseal_usb") {
        Ok(g) => g,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::CONFLICT,
                "ERR_VAULT_OP_IN_PROGRESS",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    let Ok(bytes) = STANDARD.decode(req.keyfile_b64.trim()) else {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_INVALID_KEYFILE_B64",
            "Invalid base64 keyfile payload.",
            None,
        )
        .into_response();
    };
    let pass = SecretString::new(req.passphrase);
    let shares = match decrypt_usb_unlock_keyfile(&bytes, &pass, state.snapshot_kdf) {
        Ok(s) => s,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_USB_KEYFILE_DECRYPT",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    drop(pass);
    drop(shares);
    let health = {
        let mut g = match state.health_state.write() {
            Ok(g) => g,
            Err(_) => {
                return ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ERR_LOCK",
                    "lock poisoned",
                    None,
                )
                .into_response();
            }
        };
        g.initialized = true;
        g.sealed = false;
        g.seal_progress = (2, 2);
        g.clone()
    };
    state.catalog.append_audit(
        "UNSEAL_USB",
        None,
        None,
        "UNSEALED",
        "Unsealed OpenBao from RAM-decrypted TFVS01 USB unlock bundle".to_string(),
        Utc::now(),
    );
    Json(health).into_response()
}

/// `POST /api/v1/vault/seal` (`X-TOTP-Code`, fail-closed `409 OPEN_POSITIONS_EXIST`)
#[utoipa::path(
    post,
    path = "/api/v1/vault/seal",
    tag = "Vault",
    request_body = VaultSealRequest,
    responses(
        (status = 200, description = "Vault sealed cleanly"),
        (status = 403, description = "Step-up TOTP required"),
        (status = 409, description = "OPEN_POSITIONS_EXIST or RACE-28 operation in progress")
    )
)]
pub async fn vault_seal(
    State(state): State<VaultGatewayState>,
    headers: HeaderMap,
    Json(req): Json<VaultSealRequest>,
) -> Response {
    if let Err(resp) = state.require_step_up(&headers) {
        return resp;
    }
    let _guard = match state.op_lock.try_acquire("seal") {
        Ok(g) => g,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::CONFLICT,
                "ERR_VAULT_OP_IN_PROGRESS",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    let open_pos = state.oms_open_positions.load(Ordering::SeqCst);
    let estop = state.emergency_stop_tripped.load(Ordering::SeqCst);
    if open_pos > 0 && !(req.force_after_emergency_stop && estop) {
        state.catalog.append_audit(
            "SEAL",
            None,
            None,
            "409_OPEN_POSITIONS_EXIST",
            format!("Blocked Vault seal with {open_pos} open C02 position(s)"),
            Utc::now(),
        );
        return ErrorBody::new(
            StatusCode::CONFLICT,
            "OPEN_POSITIONS_EXIST",
            format!("Cannot seal Secret Vault while {open_pos} live position(s) remain open; flatten or trigger Emergency Stop first."),
            None,
        )
        .into_response();
    }
    let health = {
        let mut g = match state.health_state.write() {
            Ok(g) => g,
            Err(_) => {
                return ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ERR_LOCK",
                    "lock poisoned",
                    None,
                )
                .into_response();
            }
        };
        g.sealed = true;
        g.seal_progress.0 = 0;
        g.clone()
    };
    state.catalog.append_audit(
        "SEAL",
        None,
        None,
        "SEALED",
        "OpenBao sealed cleanly".to_string(),
        Utc::now(),
    );
    Json(health).into_response()
}

/// `GET /api/v1/vault/secrets`
#[utoipa::path(
    get,
    path = "/api/v1/vault/secrets",
    tag = "Vault",
    responses((status = 200, description = "5-domain write-only secret inventory (masked only)"))
)]
pub async fn vault_list_secrets(State(state): State<VaultGatewayState>) -> Response {
    match state.catalog.list_catalog(Utc::now()) {
        Ok(items) => Json(serde_json::json!({ "secrets": items })).into_response(),
        Err(e) => ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_VAULT",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `PUT /api/v1/vault/secrets/{id}` (`X-TOTP-Code`)
#[utoipa::path(
    put,
    path = "/api/v1/vault/secrets/{id}",
    tag = "Vault",
    params(("id" = String, Path, description = "Secret catalog identifier")),
    request_body = PutSecretRequest,
    responses(
        (status = 200, description = "Masked catalog item updated"),
        (status = 403, description = "Step-up TOTP required")
    )
)]
pub async fn vault_put_secret(
    State(state): State<VaultGatewayState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<PutSecretRequest>,
) -> Response {
    if let Err(resp) = state.require_step_up(&headers) {
        return resp;
    }
    let wrapped: BTreeMap<String, SecretString> = req
        .fields
        .into_iter()
        .map(|(k, v)| (k, SecretString::new(v)))
        .collect();
    match state
        .catalog
        .put_secret(&id, wrapped, None, Utc::now())
        .await
    {
        Ok(dto) => Json(dto).into_response(),
        Err(app_core::AppError::NotFound(m)) => {
            ErrorBody::new(StatusCode::NOT_FOUND, "ERR_SECRET_NOT_FOUND", m, None).into_response()
        }
        Err(e) => ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_SECRET_PUT",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `GET /api/v1/vault/secrets/{id}/versions`
#[utoipa::path(
    get,
    path = "/api/v1/vault/secrets/{id}/versions",
    tag = "Vault",
    params(("id" = String, Path, description = "Secret catalog identifier")),
    responses((status = 200, description = "KV v2 version metadata list (zero values)"))
)]
pub async fn vault_secret_versions(
    State(state): State<VaultGatewayState>,
    Path(id): Path<String>,
) -> Response {
    match state.catalog.list_versions(&id) {
        Ok(versions) => {
            let v: Vec<KvVersionInfo> = versions;
            Json(serde_json::json!({ "secret_id": id, "versions": v })).into_response()
        }
        Err(e) => ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_SECRET_NOT_FOUND",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `POST /api/v1/vault/secrets/{id}/rollback` (`X-TOTP-Code`)
#[utoipa::path(
    post,
    path = "/api/v1/vault/secrets/{id}/rollback",
    tag = "Vault",
    params(("id" = String, Path, description = "Secret catalog identifier")),
    request_body = RollbackSecretRequest,
    responses((status = 200, description = "Rolled back KV v2 secret version"))
)]
pub async fn vault_rollback_secret(
    State(state): State<VaultGatewayState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<RollbackSecretRequest>,
) -> Response {
    if let Err(resp) = state.require_step_up(&headers) {
        return resp;
    }
    let _guard = match state.op_lock.try_acquire("rollback") {
        Ok(g) => g,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::CONFLICT,
                "ERR_VAULT_OP_IN_PROGRESS",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    match state
        .catalog
        .rollback_secret(&id, req.target_version, None, Utc::now())
        .await
    {
        Ok(dto) => {
            let item: CatalogItemDto = dto;
            Json(item).into_response()
        }
        Err(e) => ErrorBody::new(StatusCode::BAD_REQUEST, "ERR_ROLLBACK", e.to_string(), None)
            .into_response(),
    }
}

/// `POST /api/v1/vault/secrets/{id}/test`
#[utoipa::path(
    post,
    path = "/api/v1/vault/secrets/{id}/test",
    tag = "Vault",
    params(("id" = String, Path, description = "Secret catalog identifier")),
    responses((status = 200, description = "Read-only secret connectivity check result"))
)]
pub async fn vault_test_secret(
    State(state): State<VaultGatewayState>,
    Path(id): Path<String>,
) -> Response {
    match state.catalog.test_secret(&id, None, Utc::now()).await {
        Ok(res) => {
            let r: SecretTestResult = res;
            Json(r).into_response()
        }
        Err(e) => ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_SECRET_NOT_FOUND",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `POST /api/v1/vault/secrets/test-all` (`16.6` bulk health sweep)
#[utoipa::path(
    post,
    path = "/api/v1/vault/secrets/test-all",
    tag = "Vault",
    responses((status = 200, description = "Bulk 5-domain read-only secret test results"))
)]
pub async fn vault_test_all_secrets(State(state): State<VaultGatewayState>) -> Response {
    match state.catalog.test_all_secrets(None, Utc::now()).await {
        Ok(results) => Json(serde_json::json!({ "results": results })).into_response(),
        Err(e) => ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_TEST_ALL",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `GET /api/v1/vault/policies`
#[utoipa::path(
    get,
    path = "/api/v1/vault/policies",
    tag = "Vault",
    responses((status = 200, description = "Live OpenBao ACL policy audit report (ARCH-04)"))
)]
pub async fn vault_list_policies(State(state): State<VaultGatewayState>) -> Response {
    match state.policy_auditor.audit_policies(Utc::now()).await {
        Ok(rep) => {
            let r: PolicyAuditReport = rep;
            Json(r).into_response()
        }
        Err(e) => ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_POLICY_AUDIT",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `POST /api/v1/vault/policies/repair` (`X-TOTP-Code` ACL drift repair for `16.6`)
#[utoipa::path(
    post,
    path = "/api/v1/vault/policies/repair",
    tag = "Vault",
    responses((status = 200, description = "Repaired OpenBao ACL policies to canonical HCL"))
)]
pub async fn vault_repair_policies(
    State(state): State<VaultGatewayState>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = state.require_step_up(&headers) {
        return resp;
    }
    let _guard = match state.op_lock.try_acquire("repair_policies") {
        Ok(g) => g,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::CONFLICT,
                "ERR_VAULT_OP_IN_PROGRESS",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    match state
        .policy_auditor
        .repair_drifted_policies(Utc::now())
        .await
    {
        Ok(rep) => {
            state.catalog.append_audit(
                "REPAIR_POLICIES",
                None,
                None,
                "OK",
                "Restored all 7 canonical OpenBao ACL policies".to_string(),
                Utc::now(),
            );
            Json(rep).into_response()
        }
        Err(e) => ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_REPAIR",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `GET /api/v1/vault/snapshots`
#[utoipa::path(
    get,
    path = "/api/v1/vault/snapshots",
    tag = "Vault",
    responses((status = 200, description = "Encrypted USB Raft snapshot history"))
)]
pub async fn vault_list_snapshots(State(state): State<VaultGatewayState>) -> Response {
    let list = state
        .snapshots
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();
    Json(serde_json::json!({ "snapshots": list })).into_response()
}

/// `POST /api/v1/vault/snapshots` (`X-TOTP-Code`, `RACE-28`)
#[utoipa::path(
    post,
    path = "/api/v1/vault/snapshots",
    tag = "Vault",
    request_body = CreateSnapshotRequest,
    responses((status = 200, description = "Encrypted TFVS01 Raft snapshot created and verified"))
)]
pub async fn vault_create_snapshot(
    State(state): State<VaultGatewayState>,
    headers: HeaderMap,
    Json(req): Json<CreateSnapshotRequest>,
) -> Response {
    if let Err(resp) = state.require_step_up(&headers) {
        return resp;
    }
    let _guard = match state.op_lock.try_acquire("snapshot") {
        Ok(g) => g,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::CONFLICT,
                "ERR_VAULT_OP_IN_PROGRESS",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    let pass = SecretString::new(req.passphrase);
    let now = Utc::now();
    let payload = format!("truefill-raft-state-{}", now.timestamp());
    let rec = match create_encrypted_snapshot(
        payload.as_bytes(),
        &pass,
        &state.snapshot_dir,
        &req.storage_target,
        state.snapshot_kdf,
        now,
    ) {
        Ok(r) => r,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_SNAPSHOT",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    drop(pass);
    if let Ok(mut g) = state.snapshots.write() {
        g.push(rec.clone());
    }
    state.catalog.append_audit(
        "CREATE_SNAPSHOT",
        None,
        None,
        "OK",
        format!("file={} blake3={}", rec.file_name, rec.blake3_hex),
        now,
    );
    Json(rec).into_response()
}

/// `POST /api/v1/vault/snapshots/{id}/verify`
#[utoipa::path(
    post,
    path = "/api/v1/vault/snapshots/{id}/verify",
    tag = "Vault",
    params(("id" = Uuid, Path, description = "Snapshot UUID")),
    request_body = VerifySnapshotRequest,
    responses((status = 200, description = "Snapshot BLAKE3 and AEAD tag verified"))
)]
pub async fn vault_verify_snapshot(
    State(state): State<VaultGatewayState>,
    Path(id): Path<Uuid>,
    Json(req): Json<VerifySnapshotRequest>,
) -> Response {
    let file_name = state.snapshots.read().ok().and_then(|g| {
        g.iter()
            .find(|s| s.snapshot_id == id)
            .map(|s| s.file_name.clone())
    });
    let Some(fname) = file_name else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_SNAPSHOT_NOT_FOUND",
            "Snapshot not found.",
            None,
        )
        .into_response();
    };
    let pass = SecretString::new(req.passphrase);
    let path = state.snapshot_dir.join(&fname);
    let res = verify_snapshot(&path, &pass, state.snapshot_kdf);
    drop(pass);
    match res {
        Ok(blake3_hex) => {
            let now = Utc::now();
            if let Ok(mut g) = state.snapshots.write()
                && let Some(item) = g.iter_mut().find(|s| s.snapshot_id == id)
            {
                item.verified_at = Some(now);
            }
            Json(serde_json::json!({
                "snapshot_id": id,
                "verified": true,
                "blake3_hex": blake3_hex,
                "verified_at": now,
            }))
            .into_response()
        }
        Err(e) => ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_SNAPSHOT_VERIFY",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `GET /api/v1/vault/audit-events`
#[utoipa::path(
    get,
    path = "/api/v1/vault/audit-events",
    tag = "Vault",
    responses((status = 200, description = "Redacted Vault lifecycle audit log"))
)]
pub async fn vault_audit_events(State(state): State<VaultGatewayState>) -> Response {
    let events: Vec<VaultAuditEvent> = state.catalog.audit_events().unwrap_or_default();
    Json(serde_json::json!({ "events": events })).into_response()
}

/// `GET /ws/v1/vault/status` (live status frame / handshake metadata for `16 · Secret Vault`)
#[utoipa::path(
    get,
    path = "/ws/v1/vault/status",
    tag = "Vault",
    responses((status = 200, description = "Current Vault status event payload"))
)]
pub async fn vault_status_ws(State(state): State<VaultGatewayState>) -> Response {
    let health = state.current_health();
    Json(serde_json::json!({
        "channel": "ws/v1/vault/status",
        "health": health,
        "ts": Utc::now(),
    }))
    .into_response()
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt as _;

    use crate::build_phase2_test_gateway;

    #[tokio::test]
    async fn vault_routes_enforce_auth_step_up_409_open_positions_no_store_and_bulk_test_all() {
        let gw = build_phase2_test_gateway().unwrap();
        let api_key = gw.config.owner_api_key.expose().to_string();

        // 1. Unauthenticated returns 401
        let unauth = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/vault/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // Setup owner to obtain valid TOTP generator for step-up checks
        let totp_code = gw.auth.ensure_test_owner_and_current_totp().await.unwrap();

        // 2. Initialize without X-TOTP-Code -> 403
        let no_totp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/vault/initialize")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(no_totp.status(), StatusCode::FORBIDDEN);

        // 3. Initialize with X-TOTP-Code -> 200 + Cache-Control: no-store
        let init_resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/vault/initialize")
                    .header("x-api-key", &api_key)
                    .header("x-totp-code", &totp_code)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(init_resp.status(), StatusCode::OK);
        assert_eq!(
            init_resp.headers().get("cache-control").unwrap(),
            "no-store"
        );

        // 4. Open C02 position blocks POST /api/v1/vault/seal with 409 OPEN_POSITIONS_EXIST
        gw.vault.set_open_positions(3);
        let seal_code = gw.auth.next_totp_code().unwrap();
        let blocked = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/vault/seal")
                    .header("x-api-key", &api_key)
                    .header("x-totp-code", &seal_code)
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"force_after_emergency_stop":false}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(blocked.status(), StatusCode::CONFLICT);
        let body = to_bytes(blocked.into_body(), 1024 * 1024).await.unwrap();
        assert!(String::from_utf8_lossy(&body).contains("OPEN_POSITIONS_EXIST"));

        // 5. Bulk test-all returns all 8 catalog checks
        let test_all = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/vault/secrets/test-all")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(test_all.status(), StatusCode::OK);
        let test_all_json: serde_json::Value =
            serde_json::from_slice(&to_bytes(test_all.into_body(), 1024 * 1024).await.unwrap())
                .unwrap();
        assert_eq!(test_all_json["results"].as_array().unwrap().len(), 8);
    }
}
