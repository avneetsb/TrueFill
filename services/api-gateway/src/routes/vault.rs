//! OpenBao Secret Vault Control Center REST & status WS routes (`tf-p5-f2-t07`):
//! 19 OpenAPI 3.1 endpoints + live `/ws/v1/vault/status` WebSocket stream gated by C27 session,
//! `X-TOTP-Code` step-up, `subtle::ConstantTimeEq`, `app_resilience::RateLimiter` (429),
//! `RACE-28` operation locking, `Cache-Control: no-store` on every response, and fail-closed
//! `409 OPEN_POSITIONS_EXIST` seal protection.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, AtomicU32, Ordering},
};
use std::time::Duration;

use app_config::AppConfig;
use app_core::{AppResult, SecretString};
use app_http::ErrorBody;
use app_resilience::RateLimiter;
use app_secrets::admin_client::{KvVersionInfo, OpenBaoAdminClient, StorageMode, VaultHealthState};
use app_secrets::catalog::{
    CatalogItemDto, SecretCatalogService, SecretTestResult, VaultAuditEvent,
};
use app_secrets::pg_store::VaultPgRepository;
use app_secrets::policy_audit::{PolicyAuditReport, VaultOpLock, VaultPolicyAuditor};
use app_secrets::snapshot::{
    MAX_KEYFILE_BYTES, SnapshotKdfParams, SnapshotRunRecord, UsbVaultStatus,
    create_encrypted_recovery_kit_in_ram, create_encrypted_snapshot, decrypt_usb_unlock_keyfile,
    inspect_usb_mount, verify_snapshot_in_dir, write_recovery_kit_to_usb,
};
use axum::Json;
use axum::extract::ws::{
    Message, WebSocket, WebSocketUpgrade, rejection::WebSocketUpgradeRejection,
};
use axum::extract::{Extension, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use tf_governance::kill_switch::KillMode;
use tokio::sync::broadcast;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::auth::AuthGatewayState;
use crate::oms::OmsGatewayState;
use crate::oob_kill::OobKillGatewayState;
use crate::zero_trust::AuthenticatedOperator;

/// Live WebSocket event broadcast on every Vault state mutation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultStatusWsEvent {
    /// Event verb (`HEALTH_UPDATED`, `SECRET_UPDATED`, `POLICIES_UPDATED`, `SNAPSHOT_UPDATED`).
    pub event_type: String,
    /// Current Vault health snapshot.
    pub health: VaultHealthState,
    /// Current live open position count.
    pub open_positions_count: u32,
    /// Whether emergency stop is currently tripped.
    pub emergency_stop_active: bool,
    /// UTC timestamp.
    pub ts: DateTime<Utc>,
}

/// Shared Vault gateway state.
#[derive(Clone)]
pub struct VaultGatewayState {
    /// 5-domain write-only secret catalog service.
    pub catalog: SecretCatalogService,
    /// Live ACL policy auditor (`ARCH-04`).
    pub policy_auditor: VaultPolicyAuditor,
    /// `RACE-28` operation mutex lock.
    pub op_lock: VaultOpLock,
    /// Shared auth state for step-up TOTP verification and WS origin checks.
    pub auth: AuthGatewayState,
    /// Simulated/cached Vault health state (updated by init/unseal/seal or remote OpenBao).
    pub health_state: Arc<RwLock<VaultHealthState>>,
    /// Active OMS open position count queried fail-closed before `POST /api/v1/vault/seal`.
    pub oms_open_positions: Arc<AtomicU32>,
    /// Whether Kill Switch Emergency Stop has been tripped (allows `force_after_emergency_stop=true`).
    pub emergency_stop_tripped: Arc<AtomicBool>,
    /// Directory where local-staging `.snap.enc` snapshots are written.
    pub snapshot_dir: PathBuf,
    /// External USB Vault mount directory (`VAULT_USB_MOUNT_DIR`).
    pub usb_mount_dir: PathBuf,
    /// KDF cost profile for snapshots.
    pub snapshot_kdf: SnapshotKdfParams,
    /// Recorded encrypted snapshot runs (`vault_snapshot_runs`).
    pub snapshots: Arc<RwLock<Vec<SnapshotRunRecord>>>,
    /// Optional live OpenBao admin HTTP client (strictly via `HttpClientPool`).
    pub admin: Option<OpenBaoAdminClient>,
    /// Optional durable PostgreSQL non-secret metadata repository (`m0026` + `m0034`).
    pub pg: Option<VaultPgRepository>,
    /// Optional live `OobKillGatewayState` for Emergency Stop force-seal checks.
    pub oob_kill: Option<OobKillGatewayState>,
    /// Optional live `OmsGatewayState` for kill-switch state checks (boxed to break type cycle).
    pub oms: Option<Box<OmsGatewayState>>,
    /// Bounded brute-force rate limiter for unseal/verify endpoints (`10 req/min`).
    pub unseal_limiter: RateLimiter,
    /// Broadcast channel for real-time `/ws/v1/vault/status` frames.
    status_tx: broadcast::Sender<VaultStatusWsEvent>,
    /// Transient active Shamir unseal shares generated at `/initialize` (used for local test/sim unseal).
    sim_shares: Arc<RwLock<Vec<SecretString>>>,
}

impl VaultGatewayState {
    /// Build a deterministic in-memory Vault gateway state for unit/E2E tests.
    #[must_use]
    pub fn new(config: &AppConfig, auth: AuthGatewayState, snapshot_dir: PathBuf) -> Self {
        let master = SecretString::new(format!("vault-master:{}", config.owner_api_key.expose()));
        let catalog = SecretCatalogService::new(&master, None);
        let policy_auditor = VaultPolicyAuditor::default_truefill(None);
        let health = VaultHealthState {
            initialized: false,
            sealed: true,
            seal_progress: (0, 2),
            total_shares: 3,
            storage_mode: StorageMode::PersistentRaft,
            version: "2.7.4".to_string(),
            cluster_name: None,
            reachable: true,
        };
        let (status_tx, _) = broadcast::channel(128);
        Self {
            catalog,
            policy_auditor,
            op_lock: VaultOpLock::default(),
            auth,
            health_state: Arc::new(RwLock::new(health)),
            oms_open_positions: Arc::new(AtomicU32::new(0)),
            emergency_stop_tripped: Arc::new(AtomicBool::new(false)),
            usb_mount_dir: snapshot_dir.clone(),
            snapshot_dir,
            snapshot_kdf: SnapshotKdfParams::fast_for_tests(),
            snapshots: Arc::new(RwLock::new(Vec::new())),
            admin: None,
            pg: None,
            oob_kill: None,
            oms: None,
            unseal_limiter: RateLimiter::new(10, Duration::from_secs(60)),
            status_tx,
            sim_shares: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Build a production/live Vault gateway state backed by OpenBao, PostgreSQL, and live OMS/kill-switch handles.
    #[must_use]
    pub fn with_live_backends(
        config: &AppConfig,
        auth: AuthGatewayState,
        admin: OpenBaoAdminClient,
        pg: VaultPgRepository,
        oob_kill: Option<OobKillGatewayState>,
        oms: Option<OmsGatewayState>,
    ) -> Self {
        let master = SecretString::new(format!("vault-master:{}", config.owner_api_key.expose()));
        let catalog = SecretCatalogService::new(&master, Some(admin.clone())).with_pg(pg.clone());
        let policy_auditor = VaultPolicyAuditor::default_truefill(Some(admin.clone()));
        let health = VaultHealthState {
            initialized: false,
            sealed: true,
            seal_progress: (0, 2),
            total_shares: 3,
            storage_mode: StorageMode::PersistentRaft,
            version: "2.7.4".to_string(),
            cluster_name: None,
            reachable: false,
        };
        let (status_tx, _) = broadcast::channel(128);
        let snapshot_kdf = if config.is_production() || config.is_staging() {
            SnapshotKdfParams::default()
        } else {
            SnapshotKdfParams::default()
        };
        Self {
            catalog,
            policy_auditor,
            op_lock: VaultOpLock::default(),
            auth,
            health_state: Arc::new(RwLock::new(health)),
            oms_open_positions: Arc::new(AtomicU32::new(0)),
            emergency_stop_tripped: Arc::new(AtomicBool::new(false)),
            snapshot_dir: PathBuf::from(&config.vault_snapshot_dir),
            usb_mount_dir: PathBuf::from(&config.vault_usb_mount_dir),
            snapshot_kdf,
            snapshots: Arc::new(RwLock::new(Vec::new())),
            admin: Some(admin),
            pg: Some(pg),
            oob_kill,
            oms: oms.map(Box::new),
            unseal_limiter: RateLimiter::new(10, Duration::from_secs(60)),
            status_tx,
            sim_shares: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Hydrate non-secret catalog metadata, audit history, and snapshots from PostgreSQL on startup.
    pub async fn hydrate_from_db(&self) -> AppResult<usize> {
        let catalog_count = self.catalog.hydrate_from_db().await?;
        if let Some(pg) = &self.pg
            && let Ok(db_snaps) = pg.list_snapshot_runs(100).await
            && let Ok(mut sg) = self.snapshots.write()
        {
            *sg = db_snaps;
        }
        let _ = self.refresh_health_live().await;
        Ok(catalog_count)
    }

    /// Update the simulated storage mode (e.g., `LocalDevMemoryOnly` for `412` guard tests).
    pub fn set_storage_mode(&self, mode: StorageMode) {
        if let Ok(mut g) = self.health_state.write() {
            g.storage_mode = mode;
        }
        self.broadcast_status("HEALTH_UPDATED");
    }

    /// Set simulated open position count for `409 OPEN_POSITIONS_EXIST` seal guard tests.
    pub fn set_open_positions(&self, count: u32) {
        self.oms_open_positions.store(count, Ordering::SeqCst);
    }

    /// Mark Kill Switch Emergency Stop tripped for force-seal verification.
    pub fn set_emergency_stop(&self, tripped: bool) {
        self.emergency_stop_tripped.store(tripped, Ordering::SeqCst);
        self.broadcast_status("HEALTH_UPDATED");
    }

    /// Compute effective open position count.
    #[must_use]
    pub fn effective_open_positions(&self) -> u32 {
        self.oms_open_positions.load(Ordering::SeqCst)
    }

    /// Return true if Emergency Stop is tripped via local flag, `OobKillGatewayState`, or `OmsGatewayState`.
    #[must_use]
    pub fn is_emergency_stop_active(&self) -> bool {
        if self.emergency_stop_tripped.load(Ordering::SeqCst) {
            return true;
        }
        if let Some(oob) = &self.oob_kill
            && oob
                .global_mode
                .read()
                .map(|m| *m != KillMode::ArmedClear)
                .unwrap_or(false)
        {
            return true;
        }
        if let Some(oms) = &self.oms
            && oms.gates.kill_switch_tripped.load(Ordering::SeqCst)
        {
            return true;
        }
        false
    }

    /// Refresh health from live OpenBao when connected, updating cached state and auth seal flag.
    pub async fn refresh_health_live(&self) -> VaultHealthState {
        if let Some(admin) = &self.admin
            && let Ok(h) = admin.health().await
        {
            self.auth
                .openbao_sealed_flag
                .store(h.sealed || !h.reachable, Ordering::SeqCst);
            if let Ok(mut g) = self.health_state.write() {
                *g = h.clone();
            }
            return h;
        }
        self.current_health()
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
                total_shares: 3,
                storage_mode: StorageMode::PersistentRaft,
                version: "2.7.4".to_string(),
                cluster_name: None,
                reachable: false,
            })
    }

    /// Broadcast a live Vault status update to connected `/ws/v1/vault/status` clients.
    pub fn broadcast_status(&self, event_type: &str) {
        let ev = VaultStatusWsEvent {
            event_type: event_type.to_string(),
            health: self.current_health(),
            open_positions_count: self.effective_open_positions(),
            emergency_stop_active: self.is_emergency_stop_active(),
            ts: Utc::now(),
        };
        let _ = self.status_tx.send(ev);
    }

    fn require_step_up(&self, headers: &HeaderMap) -> Result<(), Response> {
        let code = headers
            .get("x-totp-code")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if code.trim().is_empty() {
            return Err(with_no_store(
                ErrorBody::new(
                    StatusCode::FORBIDDEN,
                    "ERR_TOTP_REQUIRED",
                    "Step-up X-TOTP-Code header required for Vault mutation.",
                    None,
                )
                .into_response(),
            ));
        }
        self.auth.verify_step_up_code(code).map_err(|msg| {
            with_no_store(
                ErrorBody::new(StatusCode::FORBIDDEN, "ERR_TOTP_INVALID", msg, None)
                    .into_response(),
            )
        })
    }

    async fn check_rate_limit(&self, bucket: &str) -> Result<(), Response> {
        if self.unseal_limiter.check(bucket).await.is_err() {
            let mut resp = ErrorBody::new(
                StatusCode::TOO_MANY_REQUESTS,
                "ERR_RATE_LIMITED",
                "Too many attempts; please wait before retrying.",
                None,
            )
            .into_response();
            resp.headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
            return Err(with_no_store(resp));
        }
        Ok(())
    }

    fn resolve_snapshot_target_dir(&self, storage_target: &str) -> Result<PathBuf, Response> {
        match storage_target {
            "local_staging" => Ok(self.snapshot_dir.clone()),
            "usb_vault" => {
                if self.usb_mount_dir == self.snapshot_dir {
                    return Ok(self.snapshot_dir.clone());
                }
                if self.usb_mount_dir.exists() && self.usb_mount_dir.is_dir() {
                    Ok(self.usb_mount_dir.clone())
                } else {
                    Err(with_no_store(
                        ErrorBody::new(
                            StatusCode::PRECONDITION_FAILED,
                            "ERR_USB_NOT_MOUNTED",
                            format!(
                                "Encrypted USB Vault drive is not mounted at {}. Connect USB or select Local Staging.",
                                self.usb_mount_dir.display()
                            ),
                            None,
                        )
                        .into_response(),
                    ))
                }
            }
            other => Err(with_no_store(
                ErrorBody::new(
                    StatusCode::BAD_REQUEST,
                    "ERR_INVALID_STORAGE_TARGET",
                    format!("Unsupported storage_target '{other}'; expected 'usb_vault' or 'local_staging'."),
                    None,
                )
                .into_response(),
            )),
        }
    }
}

fn with_no_store(mut resp: Response) -> Response {
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

fn actor_session_from_ext(ext: &Option<Extension<AuthenticatedOperator>>) -> Option<Uuid> {
    ext.as_ref().and_then(|e| e.0.session_id)
}

fn rate_limit_key(headers: &HeaderMap, action: &str) -> String {
    let ip = headers
        .get("x-forwarded-for")
        .or_else(|| headers.get("x-real-ip"))
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(str::trim)
        .unwrap_or("local");
    format!("vault:{action}:{ip}")
}

/// Vault health response including live open-position & emergency-stop seal guard state.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct VaultHealthResponse {
    /// Whether OpenBao has been initialized.
    pub initialized: bool,
    /// Whether OpenBao is currently sealed.
    pub sealed: bool,
    /// Current unseal progress `[submitted, threshold]`.
    pub seal_progress: (u32, u32),
    /// Total Shamir shares configured (`3` default).
    pub total_shares: u32,
    /// Backing storage mode (`PersistentRaft` vs `LocalDevMemoryOnly`).
    pub storage_mode: String,
    /// OpenBao server version.
    pub version: String,
    /// Optional cluster name.
    pub cluster_name: Option<String>,
    /// Whether OpenBao is reachable.
    pub reachable: bool,
    /// Active open position count (blocks seal unless emergency stop is active).
    pub open_positions_count: u32,
    /// True if Emergency Stop has been tripped.
    pub emergency_stop_active: bool,
}

impl VaultHealthResponse {
    fn from_state(
        h: VaultHealthState,
        open_positions_count: u32,
        emergency_stop_active: bool,
    ) -> Self {
        let storage_mode = match h.storage_mode {
            StorageMode::PersistentRaft => "PersistentRaft",
            StorageMode::LocalDevMemoryOnly => "LocalDevMemoryOnly",
        }
        .to_string();
        Self {
            initialized: h.initialized,
            sealed: h.sealed,
            seal_progress: h.seal_progress,
            total_shares: h.total_shares,
            storage_mode,
            version: h.version,
            cluster_name: h.cluster_name,
            reachable: h.reachable,
            open_positions_count,
            emergency_stop_active,
        }
    }
}

fn serialize_secret_once<S: serde::Serializer>(
    secret: &SecretString,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(secret.expose())
}

/// One-time Recovery Kit response (`Cache-Control: no-store`).
/// `Debug` redacts `root_token` via [`SecretString`]; JSON emits it exactly once for offline backup.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct VaultInitializeResponse {
    /// Whether initialization succeeded.
    pub initialized: bool,
    /// Shamir threshold (`2`).
    pub threshold: u32,
    /// Three one-time Shamir shares (never persisted).
    pub shares: Vec<String>,
    /// One-time root token (never persisted; redacted in `Debug`).
    #[schema(value_type = String)]
    #[serde(serialize_with = "serialize_secret_once")]
    pub root_token: SecretString,
}

/// Unseal share submission payload (`SecretString`, never re-serialized).
#[derive(Debug, Deserialize, ToSchema)]
pub struct VaultUnsealRequest {
    /// One Shamir unseal share.
    #[schema(value_type = String)]
    pub share: SecretString,
}

/// USB encrypted keyfile unseal payload.
#[derive(Debug, Deserialize, ToSchema)]
pub struct VaultUnsealUsbRequest {
    /// Base64-encoded encrypted `TFVS01` keyfile bytes (`<= 256 KiB`).
    pub keyfile_b64: String,
    /// Passphrase used strictly in RAM to decrypt the keyfile.
    #[schema(value_type = String)]
    pub passphrase: SecretString,
}

/// Seal request payload.
#[derive(Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct VaultSealRequest {
    /// Override open-position seal block ONLY after Kill Switch Emergency Stop has been tripped.
    #[serde(default)]
    pub force_after_emergency_stop: bool,
}

/// Write-only secret update payload (`SecretString` values, never re-serialized).
#[derive(Debug, Deserialize, ToSchema)]
pub struct PutSecretRequest {
    /// Key-value map of secret fields (blank fields are skipped cleanly during partial rotation).
    #[schema(value_type = BTreeMap<String, String>)]
    pub fields: BTreeMap<String, SecretString>,
    /// Optional non-secret ancillary metadata (e.g., Telegram `chat_id`, SMTP `host` / `port`).
    #[serde(default)]
    pub non_secret_meta: BTreeMap<String, String>,
}

/// Rollback request payload.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RollbackSecretRequest {
    /// Target KV v2 version to restore.
    pub target_version: u32,
}

/// Create encrypted USB Raft snapshot request.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateSnapshotRequest {
    /// Passphrase used strictly in RAM for Argon2id + XChaCha20-Poly1305 (`>= 8` chars).
    #[schema(value_type = String)]
    pub passphrase: SecretString,
    /// Storage target (`usb_vault` or `local_staging`).
    #[serde(default = "default_usb_target")]
    pub storage_target: String,
}

fn default_usb_target() -> String {
    "usb_vault".to_string()
}

/// Verify snapshot request.
#[derive(Debug, Deserialize, ToSchema)]
pub struct VerifySnapshotRequest {
    /// Passphrase to authenticate AEAD + BLAKE3 without writing plaintext to disk.
    #[schema(value_type = String)]
    pub passphrase: SecretString,
}

/// Encrypted USB recovery kit export request (`X-TOTP-Code`, `Cache-Control: no-store`).
#[derive(Debug, Deserialize, ToSchema)]
pub struct ExportRecoveryKitRequest {
    /// Recovery unlock shares to seal inside the `TFVS01` keyfile.
    #[schema(value_type = Vec<String>)]
    pub shares: Vec<SecretString>,
    /// Optional one-time root token stored as an encrypted comment inside the bundle.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub root_token: Option<SecretString>,
    /// Passphrase used strictly in RAM for Argon2id + XChaCha20-Poly1305 (`>= 8` chars).
    #[schema(value_type = String)]
    pub passphrase: SecretString,
    /// When true, atomically writes `truefill-recovery-kit.key.enc` to mounted USB Vault.
    #[serde(default = "default_true")]
    pub write_to_usb: bool,
}

fn default_true() -> bool {
    true
}

/// Encrypted USB recovery kit export response (zero plaintext shares or tokens).
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ExportRecoveryKitResponse {
    /// Encrypted keyfile basename.
    pub file_name: String,
    /// 64-char BLAKE3 integrity digest.
    pub blake3_hex: String,
    /// Encrypted envelope byte length.
    pub size_bytes: u64,
    /// Base64-encoded encrypted `TFVS01` envelope for browser download.
    pub kit_b64: String,
    /// True if written directly to the mounted USB Vault directory.
    pub saved_to_usb: bool,
}

/// Snapshot verification response.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct VaultVerifySnapshotResponse {
    /// Snapshot UUID.
    pub snapshot_id: Uuid,
    /// True when BLAKE3 + AEAD tag passed.
    pub verified: bool,
    /// 64-char BLAKE3 digest.
    pub blake3_hex: String,
    /// Verification timestamp (UTC).
    pub verified_at: DateTime<Utc>,
}

/// USB Vault mount status response DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct VaultUsbStatusResponse {
    /// True if USB mount directory exists.
    pub mounted: bool,
    /// True if USB mount directory appears writable.
    pub writable: bool,
    /// Configured mount path.
    pub mount_path: String,
    /// Number of retained `.snap.enc` snapshots on USB.
    pub snapshot_count: usize,
    /// Combined byte size of snapshots.
    pub total_bytes: u64,
    /// True if an encrypted `*.key.enc` recovery keyfile is present.
    pub keyfile_detected: bool,
}

impl From<UsbVaultStatus> for VaultUsbStatusResponse {
    fn from(s: UsbVaultStatus) -> Self {
        Self {
            mounted: s.mounted,
            writable: s.writable,
            mount_path: s.mount_path,
            snapshot_count: s.snapshot_count,
            total_bytes: s.total_bytes,
            keyfile_detected: s.keyfile_detected,
        }
    }
}

/// Query params for `GET /api/v1/vault/audit-events`.
#[derive(Debug, Default, Deserialize)]
pub struct VaultAuditQuery {
    /// Optional action filter (e.g., `PUT_SECRET`, `SEAL`, `UNSEAL`).
    pub action: Option<String>,
    /// Max records returned (`1..=500`, default `100`).
    pub limit: Option<usize>,
}

/// Mount all 19 `/api/v1/vault/*` routes + `/ws/v1/vault/status`.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    VaultGatewayState: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(vault_health))
        .routes(routes!(vault_initialize))
        .routes(routes!(vault_unseal))
        .routes(routes!(vault_unseal_reset))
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
        .routes(routes!(vault_usb_status))
        .routes(routes!(vault_export_recovery_kit_usb))
        .routes(routes!(vault_audit_events))
        .routes(routes!(vault_status_ws))
}

/// `GET /api/v1/vault/health`
#[utoipa::path(
    get,
    path = "/api/v1/vault/health",
    tag = "Vault",
    responses((status = 200, description = "Current OpenBao seal state and storage mode", body = VaultHealthResponse))
)]
pub async fn vault_health(State(state): State<VaultGatewayState>) -> Response {
    let health = state.refresh_health_live().await;
    with_no_store(
        Json(VaultHealthResponse::from_state(
            health,
            state.effective_open_positions(),
            state.is_emergency_stop_active(),
        ))
        .into_response(),
    )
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
    ext_op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = state.require_step_up(&headers) {
        return resp;
    }
    let _guard = match state.op_lock.try_acquire("initialize") {
        Ok(g) => g,
        Err(e) => {
            return with_no_store(
                ErrorBody::new(
                    StatusCode::CONFLICT,
                    "ERR_VAULT_OP_IN_PROGRESS",
                    e.to_string(),
                    None,
                )
                .into_response(),
            );
        }
    };
    let actor = actor_session_from_ext(&ext_op);

    let (shares, root_token, threshold) = if let Some(admin) = &state.admin {
        let cur = state.refresh_health_live().await;
        if cur.initialized {
            return with_no_store(
                ErrorBody::new(
                    StatusCode::CONFLICT,
                    "ERR_VAULT_ALREADY_INITIALIZED",
                    "Secret Vault is already initialized.",
                    None,
                )
                .into_response(),
            );
        }
        match admin.initialize(3, 2).await {
            Ok(kit) => {
                let s = kit.shares.iter().map(|v| v.expose().to_string()).collect();
                let rt = kit.root_token.expose().to_string();
                let t = kit.threshold;
                if let Ok(mut g) = state.health_state.write() {
                    g.initialized = true;
                    g.sealed = true;
                    g.seal_progress = (0, t);
                    g.total_shares = 3;
                    g.reachable = true;
                }
                (s, rt, t)
            }
            Err(e) => {
                return with_no_store(
                    ErrorBody::new(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "ERR_VAULT_INIT_FAILED",
                        e.to_string(),
                        None,
                    )
                    .into_response(),
                );
            }
        }
    } else {
        if let Ok(mut g) = state.health_state.write() {
            if g.initialized {
                return with_no_store(
                    ErrorBody::new(
                        StatusCode::CONFLICT,
                        "ERR_VAULT_ALREADY_INITIALIZED",
                        "Secret Vault is already initialized.",
                        None,
                    )
                    .into_response(),
                );
            }
            g.initialized = true;
            g.sealed = true;
            g.seal_progress = (0, 2);
            g.total_shares = 3;
        }
        let shares = vec![
            format!("tf-shamir-share-1-{}", Uuid::now_v7().simple()),
            format!("tf-shamir-share-2-{}", Uuid::now_v7().simple()),
            format!("tf-shamir-share-3-{}", Uuid::now_v7().simple()),
        ];
        let root_token = format!("hvs.truefill-root-{}", Uuid::now_v7().simple());
        if let Ok(mut sg) = state.sim_shares.write() {
            *sg = shares.iter().map(SecretString::new).collect();
        }
        (shares, root_token, 2)
    };

    state.auth.openbao_sealed_flag.store(true, Ordering::SeqCst);
    state
        .catalog
        .append_audit_async(
            "INITIALIZE",
            None,
            actor,
            "OK",
            "Initialized OpenBao 3-of-2 recovery kit (one-time display)".to_string(),
            Utc::now(),
        )
        .await;
    state.broadcast_status("HEALTH_UPDATED");

    with_no_store(
        Json(VaultInitializeResponse {
            initialized: true,
            threshold,
            shares,
            root_token: SecretString::new(root_token),
        })
        .into_response(),
    )
}

/// `POST /api/v1/vault/unseal` (rate-limited, `ConstantTimeEq`, `RACE-28`)
#[utoipa::path(
    post,
    path = "/api/v1/vault/unseal",
    tag = "Vault",
    request_body = VaultUnsealRequest,
    responses(
        (status = 200, description = "Updated unseal progress", body = VaultHealthResponse),
        (status = 429, description = "Rate limited")
    )
)]
pub async fn vault_unseal(
    State(state): State<VaultGatewayState>,
    ext_op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
    Json(req): Json<VaultUnsealRequest>,
) -> Response {
    if let Err(resp) = state
        .check_rate_limit(&rate_limit_key(&headers, "unseal"))
        .await
    {
        return resp;
    }
    let _guard = match state.op_lock.try_acquire("unseal") {
        Ok(g) => g,
        Err(e) => {
            return with_no_store(
                ErrorBody::new(
                    StatusCode::CONFLICT,
                    "ERR_VAULT_OP_IN_PROGRESS",
                    e.to_string(),
                    None,
                )
                .into_response(),
            );
        }
    };
    let share = req.share;
    if share.expose().trim().is_empty() {
        return with_no_store(
            ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "ERR_EMPTY_SHARE",
                "Recovery key share required.",
                None,
            )
            .into_response(),
        );
    }

    let actor = actor_session_from_ext(&ext_op);
    let health = if let Some(admin) = &state.admin {
        match admin.submit_unseal_share(share).await {
            Ok(prog) => {
                let h = if let Ok(mut g) = state.health_state.write() {
                    g.initialized = true;
                    g.sealed = prog.sealed;
                    g.seal_progress = (prog.progress, prog.threshold);
                    g.reachable = true;
                    g.clone()
                } else {
                    state.current_health()
                };
                h
            }
            Err(e) => {
                return with_no_store(
                    ErrorBody::new(
                        StatusCode::UNAUTHORIZED,
                        "ERR_INVALID_UNSEAL_SHARE",
                        e.to_string(),
                        None,
                    )
                    .into_response(),
                );
            }
        }
    } else {
        let presented = share.expose().trim().as_bytes();
        let valid_share = state.sim_shares.read().ok().is_none_or(|sg| {
            sg.is_empty()
                || sg.iter().any(|s| {
                    let expected = s.expose().trim().as_bytes();
                    expected.len() == presented.len() && bool::from(expected.ct_eq(presented))
                })
        });
        drop(share);
        if !valid_share {
            return with_no_store(
                ErrorBody::new(
                    StatusCode::UNAUTHORIZED,
                    "ERR_INVALID_UNSEAL_SHARE",
                    "Submitted recovery key share did not match.",
                    None,
                )
                .into_response(),
            );
        }
        let mut g = match state.health_state.write() {
            Ok(g) => g,
            Err(_) => {
                return with_no_store(
                    ErrorBody::new(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "ERR_LOCK",
                        "lock poisoned",
                        None,
                    )
                    .into_response(),
                );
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

    state
        .auth
        .openbao_sealed_flag
        .store(health.sealed, Ordering::SeqCst);
    state
        .catalog
        .append_audit_async(
            "UNSEAL",
            None,
            actor,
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
        )
        .await;
    state.broadcast_status("HEALTH_UPDATED");

    with_no_store(
        Json(VaultHealthResponse::from_state(
            health,
            state.effective_open_positions(),
            state.is_emergency_stop_active(),
        ))
        .into_response(),
    )
}

/// `POST /api/v1/vault/unseal/reset` (`RACE-28` locked)
#[utoipa::path(
    post,
    path = "/api/v1/vault/unseal/reset",
    tag = "Vault",
    responses((status = 200, description = "Unseal progress reset to 0", body = VaultHealthResponse))
)]
pub async fn vault_unseal_reset(
    State(state): State<VaultGatewayState>,
    ext_op: Option<Extension<AuthenticatedOperator>>,
) -> Response {
    let _guard = match state.op_lock.try_acquire("unseal_reset") {
        Ok(g) => g,
        Err(e) => {
            return with_no_store(
                ErrorBody::new(
                    StatusCode::CONFLICT,
                    "ERR_VAULT_OP_IN_PROGRESS",
                    e.to_string(),
                    None,
                )
                .into_response(),
            );
        }
    };
    let health = if let Some(admin) = &state.admin {
        match admin.reset_unseal_progress().await {
            Ok(prog) => {
                if let Ok(mut g) = state.health_state.write() {
                    g.sealed = prog.sealed;
                    g.seal_progress = (prog.progress, prog.threshold);
                    g.clone()
                } else {
                    state.current_health()
                }
            }
            Err(e) => {
                return with_no_store(
                    ErrorBody::new(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "ERR_UNSEAL_RESET",
                        e.to_string(),
                        None,
                    )
                    .into_response(),
                );
            }
        }
    } else if let Ok(mut g) = state.health_state.write() {
        g.seal_progress.0 = 0;
        g.clone()
    } else {
        state.current_health()
    };

    state
        .catalog
        .append_audit_async(
            "UNSEAL_RESET",
            None,
            actor_session_from_ext(&ext_op),
            "OK",
            "Reset partial unlock progress to 0".to_string(),
            Utc::now(),
        )
        .await;
    state.broadcast_status("HEALTH_UPDATED");

    with_no_store(
        Json(VaultHealthResponse::from_state(
            health,
            state.effective_open_positions(),
            state.is_emergency_stop_active(),
        ))
        .into_response(),
    )
}

/// `POST /api/v1/vault/unseal-usb` (rate-limited, `<= 256 KiB` cap, RAM-only decrypt)
#[utoipa::path(
    post,
    path = "/api/v1/vault/unseal-usb",
    tag = "Vault",
    request_body = VaultUnsealUsbRequest,
    responses(
        (status = 200, description = "Unsealed via encrypted USB keyfile in RAM", body = VaultHealthResponse),
        (status = 429, description = "Rate limited")
    )
)]
pub async fn vault_unseal_usb(
    State(state): State<VaultGatewayState>,
    ext_op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
    Json(req): Json<VaultUnsealUsbRequest>,
) -> Response {
    if let Err(resp) = state
        .check_rate_limit(&rate_limit_key(&headers, "unseal_usb"))
        .await
    {
        return resp;
    }
    let _guard = match state.op_lock.try_acquire("unseal_usb") {
        Ok(g) => g,
        Err(e) => {
            return with_no_store(
                ErrorBody::new(
                    StatusCode::CONFLICT,
                    "ERR_VAULT_OP_IN_PROGRESS",
                    e.to_string(),
                    None,
                )
                .into_response(),
            );
        }
    };
    let trimmed_b64 = req.keyfile_b64.trim();
    // Pre-decode base64 size cap (~4/3 expansion + slack)
    if trimmed_b64.len() > (MAX_KEYFILE_BYTES * 4 / 3) + 64 {
        return with_no_store(
            ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "ERR_KEYFILE_TOO_LARGE",
                "Encrypted USB keyfile exceeds maximum allowed size (256 KiB).",
                None,
            )
            .into_response(),
        );
    }
    let Ok(bytes) = STANDARD.decode(trimmed_b64) else {
        return with_no_store(
            ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "ERR_INVALID_KEYFILE_B64",
                "Invalid base64 keyfile payload.",
                None,
            )
            .into_response(),
        );
    };
    if bytes.len() > MAX_KEYFILE_BYTES {
        return with_no_store(
            ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "ERR_KEYFILE_TOO_LARGE",
                "Decoded USB keyfile exceeds maximum allowed size (256 KiB).",
                None,
            )
            .into_response(),
        );
    }
    let pass = req.passphrase;
    let shares = match decrypt_usb_unlock_keyfile(&bytes, &pass, state.snapshot_kdf) {
        Ok(s) => s,
        Err(e) => {
            return with_no_store(
                ErrorBody::new(
                    StatusCode::UNAUTHORIZED,
                    "ERR_USB_KEYFILE_DECRYPT",
                    e.to_string(),
                    None,
                )
                .into_response(),
            );
        }
    };
    drop(pass);

    let health = if let Some(admin) = &state.admin {
        let mut last_health = state.current_health();
        for share in shares {
            match admin.submit_unseal_share(share).await {
                Ok(prog) => {
                    if let Ok(mut g) = state.health_state.write() {
                        g.initialized = true;
                        g.sealed = prog.sealed;
                        g.seal_progress = (prog.progress, prog.threshold);
                        g.reachable = true;
                        last_health = g.clone();
                    }
                    if !prog.sealed {
                        break;
                    }
                }
                Err(e) => {
                    return with_no_store(
                        ErrorBody::new(
                            StatusCode::UNAUTHORIZED,
                            "ERR_USB_KEYFILE_SHARE_REJECTED",
                            e.to_string(),
                            None,
                        )
                        .into_response(),
                    );
                }
            }
        }
        last_health
    } else {
        drop(shares);
        let mut g = match state.health_state.write() {
            Ok(g) => g,
            Err(_) => {
                return with_no_store(
                    ErrorBody::new(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "ERR_LOCK",
                        "lock poisoned",
                        None,
                    )
                    .into_response(),
                );
            }
        };
        g.initialized = true;
        g.sealed = false;
        g.seal_progress = (g.seal_progress.1, g.seal_progress.1);
        g.clone()
    };

    state
        .auth
        .openbao_sealed_flag
        .store(health.sealed, Ordering::SeqCst);
    state
        .catalog
        .append_audit_async(
            "UNSEAL_USB",
            None,
            actor_session_from_ext(&ext_op),
            if health.sealed {
                "PROGRESS"
            } else {
                "UNSEALED"
            },
            "Unsealed OpenBao from RAM-decrypted TFVS01 USB unlock bundle".to_string(),
            Utc::now(),
        )
        .await;
    state.broadcast_status("HEALTH_UPDATED");

    with_no_store(
        Json(VaultHealthResponse::from_state(
            health,
            state.effective_open_positions(),
            state.is_emergency_stop_active(),
        ))
        .into_response(),
    )
}

/// `POST /api/v1/vault/seal` (`X-TOTP-Code`, fail-closed `409 OPEN_POSITIONS_EXIST`)
#[utoipa::path(
    post,
    path = "/api/v1/vault/seal",
    tag = "Vault",
    request_body = VaultSealRequest,
    responses(
        (status = 200, description = "Vault sealed cleanly", body = VaultHealthResponse),
        (status = 403, description = "Step-up TOTP required"),
        (status = 409, description = "OPEN_POSITIONS_EXIST or RACE-28 operation in progress")
    )
)]
pub async fn vault_seal(
    State(state): State<VaultGatewayState>,
    ext_op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
    Json(req): Json<VaultSealRequest>,
) -> Response {
    if let Err(resp) = state.require_step_up(&headers) {
        return resp;
    }
    let _guard = match state.op_lock.try_acquire("seal") {
        Ok(g) => g,
        Err(e) => {
            return with_no_store(
                ErrorBody::new(
                    StatusCode::CONFLICT,
                    "ERR_VAULT_OP_IN_PROGRESS",
                    e.to_string(),
                    None,
                )
                .into_response(),
            );
        }
    };
    let actor = actor_session_from_ext(&ext_op);
    let open_pos = state.effective_open_positions();
    let estop = state.is_emergency_stop_active();
    if open_pos > 0 && !(req.force_after_emergency_stop && estop) {
        state
            .catalog
            .append_audit_async(
                "SEAL",
                None,
                actor,
                "409_OPEN_POSITIONS_EXIST",
                format!("Blocked Vault seal with {open_pos} open position(s)"),
                Utc::now(),
            )
            .await;
        return with_no_store(
            ErrorBody::new(
                StatusCode::CONFLICT,
                "OPEN_POSITIONS_EXIST",
                format!("Cannot seal Secret Vault while {open_pos} live position(s) remain open; flatten or trigger Emergency Stop first."),
                None,
            )
            .into_response(),
        );
    }

    if let Some(admin) = &state.admin
        && let Err(e) = admin.seal().await
    {
        return with_no_store(
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_VAULT_SEAL_FAILED",
                e.to_string(),
                None,
            )
            .into_response(),
        );
    }

    let health = {
        let mut g = match state.health_state.write() {
            Ok(g) => g,
            Err(_) => {
                return with_no_store(
                    ErrorBody::new(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "ERR_LOCK",
                        "lock poisoned",
                        None,
                    )
                    .into_response(),
                );
            }
        };
        g.sealed = true;
        g.seal_progress.0 = 0;
        g.clone()
    };
    state.auth.openbao_sealed_flag.store(true, Ordering::SeqCst);
    state
        .catalog
        .append_audit_async(
            "SEAL",
            None,
            actor,
            "SEALED",
            if req.force_after_emergency_stop {
                "OpenBao sealed after Emergency Stop override".to_string()
            } else {
                "OpenBao sealed cleanly".to_string()
            },
            Utc::now(),
        )
        .await;
    state.broadcast_status("HEALTH_UPDATED");

    with_no_store(Json(VaultHealthResponse::from_state(health, open_pos, estop)).into_response())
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
        Ok(items) => with_no_store(Json(serde_json::json!({ "secrets": items })).into_response()),
        Err(e) => with_no_store(
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_VAULT",
                e.to_string(),
                None,
            )
            .into_response(),
        ),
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
    ext_op: Option<Extension<AuthenticatedOperator>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<PutSecretRequest>,
) -> Response {
    if let Err(resp) = state.require_step_up(&headers) {
        return resp;
    }
    let actor = actor_session_from_ext(&ext_op);
    match state
        .catalog
        .put_secret_with_meta(&id, req.fields, req.non_secret_meta, actor, Utc::now())
        .await
    {
        Ok(dto) => {
            state.broadcast_status("SECRET_UPDATED");
            with_no_store(Json(dto).into_response())
        }
        Err(app_core::AppError::NotFound(m)) => with_no_store(
            ErrorBody::new(StatusCode::NOT_FOUND, "ERR_SECRET_NOT_FOUND", m, None).into_response(),
        ),
        Err(e) => with_no_store(
            ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "ERR_SECRET_PUT",
                e.to_string(),
                None,
            )
            .into_response(),
        ),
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
    match state.catalog.list_versions_live(&id).await {
        Ok(versions) => {
            let v: Vec<KvVersionInfo> = versions;
            with_no_store(
                Json(serde_json::json!({ "secret_id": id, "versions": v })).into_response(),
            )
        }
        Err(e) => with_no_store(
            ErrorBody::new(
                StatusCode::NOT_FOUND,
                "ERR_SECRET_NOT_FOUND",
                e.to_string(),
                None,
            )
            .into_response(),
        ),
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
    ext_op: Option<Extension<AuthenticatedOperator>>,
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
            return with_no_store(
                ErrorBody::new(
                    StatusCode::CONFLICT,
                    "ERR_VAULT_OP_IN_PROGRESS",
                    e.to_string(),
                    None,
                )
                .into_response(),
            );
        }
    };
    match state
        .catalog
        .rollback_secret(
            &id,
            req.target_version,
            actor_session_from_ext(&ext_op),
            Utc::now(),
        )
        .await
    {
        Ok(dto) => {
            let item: CatalogItemDto = dto;
            state.broadcast_status("SECRET_UPDATED");
            with_no_store(Json(item).into_response())
        }
        Err(e) => with_no_store(
            ErrorBody::new(StatusCode::BAD_REQUEST, "ERR_ROLLBACK", e.to_string(), None)
                .into_response(),
        ),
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
    ext_op: Option<Extension<AuthenticatedOperator>>,
    Path(id): Path<String>,
) -> Response {
    match state
        .catalog
        .test_secret(&id, actor_session_from_ext(&ext_op), Utc::now())
        .await
    {
        Ok(res) => {
            let r: SecretTestResult = res;
            state.broadcast_status("SECRET_UPDATED");
            with_no_store(Json(r).into_response())
        }
        Err(e) => with_no_store(
            ErrorBody::new(
                StatusCode::NOT_FOUND,
                "ERR_SECRET_NOT_FOUND",
                e.to_string(),
                None,
            )
            .into_response(),
        ),
    }
}

/// `POST /api/v1/vault/secrets/test-all` (`16.6` bulk health sweep)
#[utoipa::path(
    post,
    path = "/api/v1/vault/secrets/test-all",
    tag = "Vault",
    responses((status = 200, description = "Bulk 5-domain read-only secret test results"))
)]
pub async fn vault_test_all_secrets(
    State(state): State<VaultGatewayState>,
    ext_op: Option<Extension<AuthenticatedOperator>>,
) -> Response {
    match state
        .catalog
        .test_all_secrets(actor_session_from_ext(&ext_op), Utc::now())
        .await
    {
        Ok(results) => {
            state.broadcast_status("SECRET_UPDATED");
            with_no_store(Json(serde_json::json!({ "results": results })).into_response())
        }
        Err(e) => with_no_store(
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_TEST_ALL",
                e.to_string(),
                None,
            )
            .into_response(),
        ),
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
            with_no_store(Json(r).into_response())
        }
        Err(app_core::AppError::Unavailable(m)) => with_no_store(
            ErrorBody::new(StatusCode::SERVICE_UNAVAILABLE, "VAULT_SEALED", m, None)
                .into_response(),
        ),
        Err(e) => with_no_store(
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_POLICY_AUDIT",
                e.to_string(),
                None,
            )
            .into_response(),
        ),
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
    ext_op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = state.require_step_up(&headers) {
        return resp;
    }
    let _guard = match state.op_lock.try_acquire("repair_policies") {
        Ok(g) => g,
        Err(e) => {
            return with_no_store(
                ErrorBody::new(
                    StatusCode::CONFLICT,
                    "ERR_VAULT_OP_IN_PROGRESS",
                    e.to_string(),
                    None,
                )
                .into_response(),
            );
        }
    };
    match state
        .policy_auditor
        .repair_drifted_policies(Utc::now())
        .await
    {
        Ok(rep) => {
            state
                .catalog
                .append_audit_async(
                    "REPAIR_POLICIES",
                    None,
                    actor_session_from_ext(&ext_op),
                    "OK",
                    "Restored all 7 canonical OpenBao ACL policies".to_string(),
                    Utc::now(),
                )
                .await;
            state.broadcast_status("POLICIES_UPDATED");
            with_no_store(Json(rep).into_response())
        }
        Err(e) => with_no_store(
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_REPAIR",
                e.to_string(),
                None,
            )
            .into_response(),
        ),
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
    with_no_store(Json(serde_json::json!({ "snapshots": list })).into_response())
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
    ext_op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
    Json(req): Json<CreateSnapshotRequest>,
) -> Response {
    if let Err(resp) = state.require_step_up(&headers) {
        return resp;
    }
    if req.passphrase.expose().trim().len() < 8 {
        return with_no_store(
            ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "ERR_WEAK_PASSPHRASE",
                "Snapshot passphrase must be at least 8 characters.",
                None,
            )
            .into_response(),
        );
    }
    let target_dir = match state.resolve_snapshot_target_dir(&req.storage_target) {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    let _guard = match state.op_lock.try_acquire("snapshot") {
        Ok(g) => g,
        Err(e) => {
            return with_no_store(
                ErrorBody::new(
                    StatusCode::CONFLICT,
                    "ERR_VAULT_OP_IN_PROGRESS",
                    e.to_string(),
                    None,
                )
                .into_response(),
            );
        }
    };

    let now = Utc::now();
    let raft_bytes = if let Some(admin) = &state.admin {
        match admin.download_raft_snapshot().await {
            Ok(b) => b,
            Err(app_core::AppError::Forbidden(m)) => {
                return with_no_store(
                    ErrorBody::new(
                        StatusCode::PRECONDITION_FAILED,
                        "VAULT_DEV_MEMORY_ONLY",
                        m,
                        None,
                    )
                    .into_response(),
                );
            }
            Err(e) => {
                return with_no_store(
                    ErrorBody::new(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "ERR_RAFT_SNAPSHOT",
                        e.to_string(),
                        None,
                    )
                    .into_response(),
                );
            }
        }
    } else {
        format!("truefill-raft-state-{}", now.timestamp()).into_bytes()
    };

    let pass = req.passphrase;
    let rec = match create_encrypted_snapshot(
        &raft_bytes,
        &pass,
        &target_dir,
        &req.storage_target,
        state.snapshot_kdf,
        now,
    ) {
        Ok(r) => r,
        Err(e) => {
            return with_no_store(
                ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ERR_SNAPSHOT",
                    e.to_string(),
                    None,
                )
                .into_response(),
            );
        }
    };
    drop(pass);

    if let Some(pg) = &state.pg
        && let Err(e) = pg.insert_snapshot_run(&rec).await
    {
        tracing::warn!(error = %e, "failed persisting vault snapshot metadata");
    }
    if let Ok(mut g) = state.snapshots.write() {
        g.push(rec.clone());
    }
    state
        .catalog
        .append_audit_async(
            "CREATE_SNAPSHOT",
            None,
            actor_session_from_ext(&ext_op),
            "OK",
            format!(
                "target={} file={} blake3={}",
                req.storage_target, rec.file_name, rec.blake3_hex
            ),
            now,
        )
        .await;
    state.broadcast_status("SNAPSHOT_UPDATED");
    with_no_store(Json(rec).into_response())
}

/// `POST /api/v1/vault/snapshots/{id}/verify` (rate-limited, path-traversal safe)
#[utoipa::path(
    post,
    path = "/api/v1/vault/snapshots/{id}/verify",
    tag = "Vault",
    params(("id" = Uuid, Path, description = "Snapshot UUID")),
    request_body = VerifySnapshotRequest,
    responses(
        (status = 200, description = "Snapshot BLAKE3 and AEAD tag verified", body = VaultVerifySnapshotResponse),
        (status = 429, description = "Rate limited")
    )
)]
pub async fn vault_verify_snapshot(
    State(state): State<VaultGatewayState>,
    ext_op: Option<Extension<AuthenticatedOperator>>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<VerifySnapshotRequest>,
) -> Response {
    if let Err(resp) = state
        .check_rate_limit(&rate_limit_key(&headers, "verify_snapshot"))
        .await
    {
        return resp;
    }
    let found = state.snapshots.read().ok().and_then(|g| {
        g.iter()
            .find(|s| s.snapshot_id == id)
            .map(|s| (s.file_name.clone(), s.storage_target.clone()))
    });
    let Some((fname, target)) = found else {
        return with_no_store(
            ErrorBody::new(
                StatusCode::NOT_FOUND,
                "ERR_SNAPSHOT_NOT_FOUND",
                "Snapshot not found.",
                None,
            )
            .into_response(),
        );
    };
    let dir = if target == "local_staging" || state.usb_mount_dir == state.snapshot_dir {
        state.snapshot_dir.clone()
    } else {
        state.usb_mount_dir.clone()
    };
    let pass = req.passphrase;
    let res = verify_snapshot_in_dir(&dir, &fname, &pass, state.snapshot_kdf);
    drop(pass);
    match res {
        Ok(blake3_hex) => {
            let now = Utc::now();
            if let Some(pg) = &state.pg
                && let Err(e) = pg.mark_snapshot_verified(id, now).await
            {
                tracing::warn!(error = %e, "failed updating snapshot verified_at");
            }
            if let Ok(mut g) = state.snapshots.write()
                && let Some(item) = g.iter_mut().find(|s| s.snapshot_id == id)
            {
                item.verified_at = Some(now);
            }
            state
                .catalog
                .append_audit_async(
                    "VERIFY_SNAPSHOT",
                    None,
                    actor_session_from_ext(&ext_op),
                    "OK",
                    format!("file={fname} blake3={blake3_hex}"),
                    now,
                )
                .await;
            state.broadcast_status("SNAPSHOT_UPDATED");
            with_no_store(
                Json(VaultVerifySnapshotResponse {
                    snapshot_id: id,
                    verified: true,
                    blake3_hex,
                    verified_at: now,
                })
                .into_response(),
            )
        }
        Err(e) => with_no_store(
            ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_SNAPSHOT_VERIFY",
                e.to_string(),
                None,
            )
            .into_response(),
        ),
    }
}

/// `GET /api/v1/vault/usb-status`
#[utoipa::path(
    get,
    path = "/api/v1/vault/usb-status",
    tag = "Vault",
    responses((status = 200, description = "USB encrypted Vault mount status", body = VaultUsbStatusResponse))
)]
pub async fn vault_usb_status(State(state): State<VaultGatewayState>) -> Response {
    let status: VaultUsbStatusResponse = inspect_usb_mount(&state.usb_mount_dir).into();
    with_no_store(Json(status).into_response())
}

/// `POST /api/v1/vault/recovery-kit/usb` (`X-TOTP-Code`, `Cache-Control: no-store`)
#[utoipa::path(
    post,
    path = "/api/v1/vault/recovery-kit/usb",
    tag = "Vault",
    request_body = ExportRecoveryKitRequest,
    responses(
        (status = 200, description = "Encrypted TFVS01 recovery kit generated", body = ExportRecoveryKitResponse),
        (status = 403, description = "Step-up TOTP required")
    )
)]
pub async fn vault_export_recovery_kit_usb(
    State(state): State<VaultGatewayState>,
    ext_op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
    Json(req): Json<ExportRecoveryKitRequest>,
) -> Response {
    if let Err(resp) = state.require_step_up(&headers) {
        return resp;
    }
    let root_tok = req.root_token.unwrap_or_else(|| SecretString::new(""));
    let (kit_bytes, blake3_hex) = match create_encrypted_recovery_kit_in_ram(
        &req.shares,
        &root_tok,
        &req.passphrase,
        state.snapshot_kdf,
    ) {
        Ok(res) => res,
        Err(e) => {
            return with_no_store(
                ErrorBody::new(
                    StatusCode::BAD_REQUEST,
                    "ERR_RECOVERY_KIT",
                    e.to_string(),
                    None,
                )
                .into_response(),
            );
        }
    };
    drop(root_tok);

    let mut saved_to_usb = false;
    if req.write_to_usb {
        match write_recovery_kit_to_usb(&state.usb_mount_dir, &kit_bytes) {
            Ok(_) => saved_to_usb = true,
            Err(e) => {
                tracing::warn!(error = %e, "USB recovery kit write skipped; returning downloadable bundle");
            }
        }
    }

    let size_bytes = kit_bytes.len() as u64;
    let kit_b64 = STANDARD.encode(&kit_bytes);
    state
        .catalog
        .append_audit_async(
            "EXPORT_RECOVERY_KIT",
            None,
            actor_session_from_ext(&ext_op),
            "OK",
            format!("saved_to_usb={saved_to_usb} blake3={blake3_hex}"),
            Utc::now(),
        )
        .await;

    with_no_store(
        Json(ExportRecoveryKitResponse {
            file_name: app_secrets::snapshot::USB_RECOVERY_KIT_FILENAME.to_string(),
            blake3_hex,
            size_bytes,
            kit_b64,
            saved_to_usb,
        })
        .into_response(),
    )
}

/// `GET /api/v1/vault/audit-events`
#[utoipa::path(
    get,
    path = "/api/v1/vault/audit-events",
    tag = "Vault",
    responses((status = 200, description = "Redacted Vault lifecycle audit log"))
)]
pub async fn vault_audit_events(
    State(state): State<VaultGatewayState>,
    Query(q): Query<VaultAuditQuery>,
) -> Response {
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    let action_filter = q
        .action
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"));
    let mut events: Vec<VaultAuditEvent> = if let Some(pg) = &state.pg {
        pg.list_lifecycle_events(limit as i64, action_filter)
            .await
            .unwrap_or_else(|_| state.catalog.audit_events().unwrap_or_default())
    } else {
        state.catalog.audit_events().unwrap_or_default()
    };
    if let Some(af) = action_filter {
        events.retain(|e| e.action.eq_ignore_ascii_case(af));
    }
    if events.len() > limit {
        events.truncate(limit);
    }
    with_no_store(Json(serde_json::json!({ "events": events })).into_response())
}

/// `GET /ws/v1/vault/status` (live WebSocket stream with CSWSH origin check + HTTP JSON fallback)
#[utoipa::path(
    get,
    path = "/ws/v1/vault/status",
    tag = "Vault",
    responses((status = 200, description = "Current Vault status event payload or WebSocket stream"))
)]
pub async fn vault_status_ws(
    State(state): State<VaultGatewayState>,
    ext_op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
    ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    if !state.auth.verify_ws_origin(&headers) {
        return with_no_store(
            ErrorBody::new(
                StatusCode::FORBIDDEN,
                "ERR_CSWSH_ORIGIN",
                "Cross-origin WebSocket upgrade rejected.",
                None,
            )
            .into_response(),
        );
    }
    if let Ok(upgrade) = ws {
        let session_id = ext_op.as_ref().and_then(|e| e.0.session_id);
        let family_id = ext_op.as_ref().and_then(|e| e.0.family_id);
        return upgrade.on_upgrade(move |socket| {
            serve_vault_status_socket(state, socket, session_id, family_id)
        });
    }
    let health = state.current_health();
    with_no_store(
        Json(serde_json::json!({
            "channel": "ws/v1/vault/status",
            "health": health,
            "open_positions_count": state.effective_open_positions(),
            "emergency_stop_active": state.is_emergency_stop_active(),
            "ts": Utc::now(),
        }))
        .into_response(),
    )
}

async fn serve_vault_status_socket(
    state: VaultGatewayState,
    mut socket: WebSocket,
    session_id: Option<Uuid>,
    family_id: Option<Uuid>,
) {
    let mut rx = state.status_tx.subscribe();
    let mut auth_rx = state.auth.subscribe_session_events();

    let initial = VaultStatusWsEvent {
        event_type: "HEALTH_SNAPSHOT".to_string(),
        health: state.current_health(),
        open_positions_count: state.effective_open_positions(),
        emergency_stop_active: state.is_emergency_stop_active(),
        ts: Utc::now(),
    };
    if let Ok(text) = serde_json::to_string(&initial)
        && socket.send(Message::Text(text.into())).await.is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            ev_res = auth_rx.recv() => {
                if let Ok(ev) = ev_res {
                    let revoked = match ev.event_type.as_str() {
                        "SESSION_REVOKED" => session_id.is_some() && ev.session_id == session_id,
                        "FAMILY_REVOKED" => family_id.is_some() && ev.family_id == family_id,
                        "SESSIONS_REVOKED_OTHERS" => session_id.is_some() && ev.session_id != session_id,
                        _ => false,
                    };
                    if revoked {
                        let _ = socket.send(Message::Close(None)).await;
                        break;
                    }
                }
            }
            update = rx.recv() => {
                match update {
                    Ok(ev) => {
                        if let Ok(text) = serde_json::to_string(&ev)
                            && socket.send(Message::Text(text.into())).await.is_err()
                        {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt as _;

    use crate::build_phase2_test_gateway;

    #[test]
    fn vault_routes_enforce_auth_step_up_409_open_positions_no_store_and_bulk_test_all() {
        let handle = std::thread::Builder::new()
            .name("vault-unit-test".to_string())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                rt.block_on(
                    vault_routes_enforce_auth_step_up_409_open_positions_no_store_and_bulk_test_all_inner(),
                );
            })
            .unwrap();
        handle.join().unwrap();
    }

    async fn vault_routes_enforce_auth_step_up_409_open_positions_no_store_and_bulk_test_all_inner()
    {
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

        // 5. Bulk test-all returns all 8 catalog checks with no-store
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
        assert_eq!(test_all.headers().get("cache-control").unwrap(), "no-store");
        let test_all_json: serde_json::Value =
            serde_json::from_slice(&to_bytes(test_all.into_body(), 1024 * 1024).await.unwrap())
                .unwrap();
        assert_eq!(test_all_json["results"].as_array().unwrap().len(), 8);
    }
}
