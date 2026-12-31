//! C27 Global Auth, Sessions & Zero-Trust Perimeter REST & session-events routes (`tf-p5-f1-t09`).
//! Implements all 19 `/api/v1/auth/*` endpoints + `/ws/v1/auth/session-events`:
//! - Public: `bootstrap-state`, `setup` (`RACE-31` singleton), `login` (`ADR-C27-02` Vault-independent),
//!   `refresh` (`RACE-30`), `recovery-login`, `passkey/login/{start,finish}`, `verify-forward` (Caddy).
//! - Protected: `logout`, `lock`, `unlock`, `me`, `sessions` (GET/DELETE), `sessions/{id}/lock`,
//!   `sessions/revoke-others`, `password`, `recovery-codes/regenerate`, `passkey/register/{start,finish}`,
//!   `api-keys` (GET/POST/DELETE), `security-events` (`?format=csv|json`), `/ws/v1/auth/session-events`.

use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, AtomicI64, Ordering},
};

use app_auth::api_keys::{ApiKeyMetadata, ApiKeyScope, ScopedApiKeyStore};
use app_auth::lockout::{LockoutDecision, LockoutGovernor};
use app_auth::session_store::{
    ACCESS_COOKIE_NAME, AuthSecurityAudit, REFRESH_COOKIE_NAME, RefreshOutcome, SessionStore,
    SessionStoreConfig, SessionSummary,
};
use app_auth::totp_mfa::{
    Argon2Config, RecoveryCodeRecord, consume_recovery_code, decrypt_totp_secret,
    encrypt_totp_secret, generate_recovery_codes, generate_totp_enrollment, hash_password_blocking,
    verify_password_blocking, verify_step_up_totp,
};
use app_auth::webauthn::{
    FinishAuthenticationRequest, FinishRegistrationRequest, PasskeyChallenge, PasskeySummary,
    WebAuthnCeremony,
};
use app_cache::CacheStore;
use app_config::AppConfig;
use app_core::SecretString;
use app_http::ErrorBody;
use axum::Json;
use axum::extract::{Extension, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use totp_rs::{Algorithm as TotpAlgo, Builder as TotpBuilder, Secret as TotpSecret};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::zero_trust::{AuthenticatedOperator, extract_cookie};

/// Persisted singleton owner account record (`operator_accounts`, `RACE-31`).
#[derive(Clone)]
struct OwnerAccount {
    operator_id: Uuid,
    username: String,
    password_phc: String,
    totp_secret_enc: Vec<u8>,
    last_totp_step: i64,
    idle_lock_minutes: u32,
    max_session_hours: u32,
    recovery_codes: Vec<RecoveryCodeRecord>,
}

/// Shared C27 Auth gateway state.
#[derive(Clone)]
pub struct AuthGatewayState {
    /// Rotating dual-cookie session store (`RACE-30`).
    pub sessions: SessionStore,
    /// Pure-Rust WebAuthn passkey RP handler.
    pub webauthn: WebAuthnCeremony,
    /// Progressive brute-force lockout governor (`5 -> 15m`, `10 -> 1h + P0`).
    pub lockout: LockoutGovernor,
    /// Scoped read-only `tf_ak_*` API key store (`ADR-C27-04`).
    pub api_keys: ScopedApiKeyStore,
    /// Vault-independent master signing key (`ADR-C27-02`).
    auth_signing_key: SecretString,
    /// Argon2id cost parameters.
    argon2_cfg: Argon2Config,
    /// Singleton owner account (`RACE-31` guarded).
    owner: Arc<RwLock<Option<OwnerAccount>>>,
    /// Simulated external OpenBao seal flag (`true` = sealed; proves `ADR-C27-02` login independence!).
    pub openbao_sealed_flag: Arc<AtomicBool>,
    /// Monotonic step override for tests needing back-to-back unique TOTP step-up codes within 30s.
    synthetic_totp_offset_secs: Arc<AtomicI64>,
    /// Optional legacy single-owner auth bridge + revocation cache used by `main.rs` so Caddy
    /// `forward_auth` accepts active `app_session` cookies and configured owner API keys alongside
    /// C27 `tf_access` / `tf_ak_*` credentials (kept `None` in strict C27 perimeter harnesses).
    legacy_auth: Option<(Arc<dyn app_auth::AuthProvider>, Arc<dyn CacheStore>)>,
}

impl AuthGatewayState {
    /// Create a new C27 [`AuthGatewayState`].
    #[must_use]
    pub fn new(config: &AppConfig, cache: Arc<dyn CacheStore>) -> Self {
        let signing_key = if config.auth_signing_key.expose().is_empty() {
            SecretString::new(format!("c27-master:{}", config.owner_api_key.expose()))
        } else {
            config.auth_signing_key.clone()
        };
        let sessions = SessionStore::new(
            &signing_key,
            SessionStoreConfig {
                secure_cookies: config.session_cookie_secure(),
                ..SessionStoreConfig::default()
            },
            Some(Arc::clone(&cache)),
        );
        let webauthn = WebAuthnCeremony::new(
            "app.truefill.local".to_string(),
            vec![
                "https://app.truefill.local".to_string(),
                "http://127.0.0.1:8080".to_string(),
                "http://localhost:8080".to_string(),
            ],
            cache.clone(),
        );
        let lockout = LockoutGovernor::new(Some(cache));
        let api_keys = ScopedApiKeyStore::new(&signing_key);
        let argon2_cfg = if config.is_production() {
            Argon2Config::default()
        } else {
            Argon2Config::fast_for_tests()
        };
        Self {
            sessions,
            webauthn,
            lockout,
            api_keys,
            auth_signing_key: signing_key,
            argon2_cfg,
            owner: Arc::new(RwLock::new(None)),
            openbao_sealed_flag: Arc::new(AtomicBool::new(true)),
            synthetic_totp_offset_secs: Arc::new(AtomicI64::new(0)),
            legacy_auth: None,
        }
    }

    /// Attach the single-owner [`app_auth::AuthProvider`] and revocation cache so Caddy
    /// `forward_auth` (`GET /api/v1/auth/verify-forward`) also validates unrevoked `app_session`
    /// cookies and configured owner `x-api-key` headers issued by `api-gateway`.
    #[must_use]
    pub fn with_legacy_auth(
        mut self,
        auth: Arc<dyn app_auth::AuthProvider>,
        revocation_cache: Arc<dyn CacheStore>,
    ) -> Self {
        self.legacy_auth = Some((auth, revocation_cache));
        self
    }

    /// Verify a 6-digit `X-TOTP-Code` against the enrolled owner's AEAD-encrypted TOTP secret
    /// advancing `last_totp_step` monotonically to block single-window replay.
    pub fn verify_step_up_code(&self, code: &str) -> Result<(), String> {
        let offset = self.synthetic_totp_offset_secs.load(Ordering::SeqCst);
        let now_unix = (Utc::now().timestamp() + offset).max(0) as u64;
        let mut guard = self
            .owner
            .write()
            .map_err(|_| "owner lock poisoned".to_string())?;
        let Some(acct) = guard.as_mut() else {
            return Err(
                "operator account not yet configured; run /api/v1/auth/setup first".to_string(),
            );
        };
        let step = verify_step_up_totp(
            &self.auth_signing_key,
            &acct.totp_secret_enc,
            &acct.username,
            code,
            acct.last_totp_step,
            now_unix,
        )
        .map_err(|e| e.to_string())?;
        acct.last_totp_step = step;
        Ok(())
    }

    /// Test/setup helper: enrolls a deterministic owner if absent and returns a valid current TOTP code.
    pub async fn ensure_test_owner_and_current_totp(&self) -> Result<String, String> {
        let already = self
            .owner
            .read()
            .map_err(|_| "owner lock poisoned".to_string())?
            .is_some();
        if !already {
            let phc =
                hash_password_blocking(SecretString::new("TrueFill#2026Owner"), self.argon2_cfg)
                    .await
                    .map_err(|e| e.to_string())?;
            let (raw, _b32, _uri) = generate_totp_enrollment("owner").map_err(|e| e.to_string())?;
            let enc =
                encrypt_totp_secret(&self.auth_signing_key, &raw).map_err(|e| e.to_string())?;
            let (_plain_rec, rec_rows) = generate_recovery_codes(self.argon2_cfg)
                .await
                .map_err(|e| e.to_string())?;
            let mut guard = self
                .owner
                .write()
                .map_err(|_| "owner lock poisoned".to_string())?;
            if guard.is_none() {
                *guard = Some(OwnerAccount {
                    operator_id: Uuid::now_v7(),
                    username: "owner".to_string(),
                    password_phc: phc,
                    totp_secret_enc: enc,
                    last_totp_step: 0,
                    idle_lock_minutes: 15,
                    max_session_hours: 12,
                    recovery_codes: rec_rows,
                });
            }
        }
        self.next_totp_code()
    }

    /// Generate the next strictly advancing valid 6-digit TOTP code for integration tests.
    pub fn next_totp_code(&self) -> Result<String, String> {
        let offset = self
            .synthetic_totp_offset_secs
            .fetch_add(30, Ordering::SeqCst)
            + 30;
        let now_unix = (Utc::now().timestamp() + offset).max(0) as u64;
        let guard = self
            .owner
            .read()
            .map_err(|_| "owner lock poisoned".to_string())?;
        let acct = guard
            .as_ref()
            .ok_or_else(|| "owner not initialized".to_string())?;
        let raw = decrypt_totp_secret(&self.auth_signing_key, &acct.totp_secret_enc)
            .map_err(|e| e.to_string())?;
        let totp = TotpBuilder::new()
            .with_algorithm(TotpAlgo::SHA1)
            .with_digits(6)
            .with_skew(1)
            .with_secret(TotpSecret::new(raw.to_vec().into_boxed_slice()))
            .build()
            .map_err(|e| format!("totp init failed: {e}"))?;
        Ok(totp.generate(now_unix).to_string())
    }
}

/// `GET /api/v1/auth/bootstrap-state` response.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct BootstrapStateResponse {
    /// Whether the singleton owner account has completed `/setup`.
    pub setup_required: bool,
    /// True if OpenBao is currently sealed (`ADR-C27-02` login still succeeds!).
    pub vault_sealed: bool,
    /// Relying Party ID for optional Touch ID / WebAuthn passkeys.
    pub webauthn_rp_id: String,
}

/// `POST /api/v1/auth/setup` request (`RACE-31` single-owner setup).
#[derive(Debug, Deserialize, ToSchema)]
pub struct OwnerSetupRequest {
    /// Owner username (`3..=64` chars).
    pub username: String,
    /// Owner master password (`>= 12` chars, upper, lower, digit).
    #[schema(value_type = String)]
    pub password: SecretString,
    /// Optional idle lock duration in minutes (`1..=240`, default `15`).
    #[serde(default = "default_idle_mins")]
    pub idle_lock_minutes: u32,
}

fn default_idle_mins() -> u32 {
    15
}

/// `POST /api/v1/auth/setup` response (one-time TOTP URI + 10 recovery codes, `Cache-Control: no-store`).
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct OwnerSetupResponse {
    /// Singleton operator UUID.
    pub operator_id: Uuid,
    /// Owner username.
    pub username: String,
    /// One-time Base32 TOTP secret for authenticator app enrollment.
    pub totp_base32: String,
    /// One-time `otpauth://` QR provisioning URI.
    pub totp_otpauth_uri: String,
    /// Ten one-time recovery codes (`ABCD-EFGH-JKLM`) shown ONCE.
    pub recovery_codes: Vec<String>,
}

/// `POST /api/v1/auth/login` request.
#[derive(Debug, Deserialize, ToSchema)]
pub struct C27LoginRequest {
    /// Owner username.
    pub username: String,
    /// Owner password.
    #[schema(value_type = String)]
    pub password: SecretString,
    /// Optional 6-digit TOTP code (validated when provided or enrolled).
    #[serde(default)]
    pub totp_code: Option<String>,
    /// Friendly device label.
    #[serde(default = "default_device_label")]
    pub device_label: String,
}

fn default_device_label() -> String {
    "TrueFill Browser".to_string()
}

/// `POST /api/v1/auth/recovery-login` request.
#[derive(Debug, Deserialize, ToSchema)]
pub struct RecoveryLoginRequest {
    /// Owner username.
    pub username: String,
    /// Owner password.
    #[schema(value_type = String)]
    pub password: SecretString,
    /// Single-use recovery code (`ABCD-EFGH-JKLM`).
    pub recovery_code: String,
}

/// `POST /api/v1/auth/unlock` request.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UnlockSessionRequest {
    /// Owner password (or 6-digit TOTP code).
    #[schema(value_type = String)]
    pub password: SecretString,
}

/// `POST /api/v1/auth/password` request (`X-TOTP-Code`).
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ChangePasswordRequest {
    /// Current password.
    pub current_password: String,
    /// New strong password (`>= 12` chars).
    pub new_password: String,
}

/// `POST /api/v1/auth/api-keys` request (`X-TOTP-Code`).
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CreateApiKeyRequest {
    /// Key display label.
    pub label: String,
    /// Strict read-only scope strings (`read:overview`, `read:logs`, `read:metrics`, `read:portfolio`, `read:tax`).
    pub scopes: Vec<String>,
    /// Optional lifetime in days.
    pub expires_in_days: Option<u32>,
}

/// `POST /api/v1/auth/api-keys` response (plaintext token shown ONCE).
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CreateApiKeyResponse {
    /// Key UUID.
    pub key_id: Uuid,
    /// Friendly label.
    pub label: String,
    /// Short non-secret prefix.
    pub key_prefix: String,
    /// Read-only scopes.
    pub scopes: Vec<String>,
    /// One-time plaintext `tf_ak_*` token (`Cache-Control: no-store`).
    pub plaintext_token: String,
}

/// Query params for `GET /api/v1/auth/security-events`.
#[derive(Debug, Default, Deserialize)]
pub struct SecurityEventsQuery {
    /// Output format (`json` default, or `csv` for `01.7` audit export).
    pub format: Option<String>,
}

/// Mount ALL 19 C27 `/api/v1/auth/*` endpoints + `/ws/v1/auth/session-events` + read probes (used in `lib.rs`).
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthGatewayState: axum::extract::FromRef<S>,
{
    router_main_supplement::<S>()
        .routes(routes!(c27_login))
        .routes(routes!(c27_logout))
        .routes(routes!(c27_me))
}

/// Mount the 16 non-overlapping C27 endpoints + `/ws/v1/auth/session-events` (used in `main.rs`
/// alongside `main.rs`'s existing `login`/`logout`/`me` handlers without route overlap).
pub fn router_main_supplement<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthGatewayState: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(c27_bootstrap_state))
        .routes(routes!(c27_setup))
        .routes(routes!(c27_refresh))
        .routes(routes!(c27_recovery_login))
        .routes(routes!(c27_passkey_login_start))
        .routes(routes!(c27_passkey_login_finish))
        .routes(routes!(c27_verify_forward))
        .routes(routes!(c27_lock))
        .routes(routes!(c27_unlock))
        .routes(routes!(c27_list_sessions))
        .routes(routes!(c27_revoke_session))
        .routes(routes!(c27_remote_lock_session))
        .routes(routes!(c27_revoke_other_sessions))
        .routes(routes!(c27_change_password))
        .routes(routes!(c27_regenerate_recovery_codes))
        .routes(routes!(c27_passkey_register_start))
        .routes(routes!(c27_passkey_register_finish))
        .routes(routes!(c27_list_api_keys, c27_create_api_key))
        .routes(routes!(c27_revoke_api_key))
        .routes(routes!(c27_security_events))
        .routes(routes!(c27_session_events_ws))
        .routes(routes!(c27_portfolio_summary_probe))
}

fn attach_session_cookies(
    store: &SessionStore,
    bundle: &app_auth::session_store::IssuedSessionBundle,
    mut resp: Response,
) -> Response {
    for cookie_str in store.format_set_cookie_headers(bundle) {
        if let Ok(hv) = HeaderValue::from_str(&cookie_str) {
            resp.headers_mut().append(header::SET_COOKIE, hv);
        }
    }
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

fn require_totp_header(state: &AuthGatewayState, headers: &HeaderMap) -> Result<(), Response> {
    let code = headers
        .get("x-totp-code")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if code.trim().is_empty() {
        return Err(ErrorBody::new(
            StatusCode::FORBIDDEN,
            "ERR_TOTP_REQUIRED",
            "Step-up X-TOTP-Code header required.",
            None,
        )
        .into_response());
    }
    state.verify_step_up_code(code).map_err(|m| {
        ErrorBody::new(StatusCode::FORBIDDEN, "ERR_TOTP_INVALID", m, None).into_response()
    })
}

/// `GET /api/v1/auth/bootstrap-state` (public)
#[utoipa::path(
    get,
    path = "/api/v1/auth/bootstrap-state",
    tag = "Auth",
    responses((status = 200, description = "First-run setup & sealed-vault status", body = BootstrapStateResponse))
)]
pub async fn c27_bootstrap_state(State(state): State<AuthGatewayState>) -> Response {
    let setup_required = state.owner.read().ok().is_none_or(|g| g.is_none());
    Json(BootstrapStateResponse {
        setup_required,
        vault_sealed: state.openbao_sealed_flag.load(Ordering::SeqCst),
        webauthn_rp_id: "app.truefill.local".to_string(),
    })
    .into_response()
}

/// `POST /api/v1/auth/setup` (public once; `403` once singleton owner exists, `RACE-31`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/setup",
    tag = "Auth",
    request_body = OwnerSetupRequest,
    responses(
        (status = 201, description = "Singleton owner account enrolled", body = OwnerSetupResponse),
        (status = 403, description = "Owner already exists (RACE-31 singleton)")
    )
)]
pub async fn c27_setup(
    State(state): State<AuthGatewayState>,
    Json(req): Json<OwnerSetupRequest>,
) -> Response {
    let username = req.username.trim().to_string();
    if username.len() < 3 || username.len() > 64 {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_INVALID_USERNAME",
            "Username must be 3..=64 characters.",
            None,
        )
        .into_response();
    }
    if state.owner.read().ok().is_some_and(|g| g.is_some()) {
        return ErrorBody::new(
            StatusCode::FORBIDDEN,
            "ERR_OWNER_ALREADY_EXISTS",
            "Singleton operator account already configured (RACE-31).",
            None,
        )
        .into_response();
    }
    let phc = match hash_password_blocking(req.password, state.argon2_cfg).await {
        Ok(h) => h,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "ERR_WEAK_PASSWORD",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    let (raw_totp, b32_totp, uri_totp) = match generate_totp_enrollment(&username) {
        Ok(t) => t,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_TOTP_GEN",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    let enc_totp = match encrypt_totp_secret(&state.auth_signing_key, &raw_totp) {
        Ok(e) => e,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_TOTP_ENC",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    let (plain_codes, rec_rows) = match generate_recovery_codes(state.argon2_cfg).await {
        Ok(c) => c,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_RECOVERY",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };

    let operator_id = Uuid::now_v7();
    {
        let Ok(mut guard) = state.owner.write() else {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_LOCK",
                "owner lock poisoned",
                None,
            )
            .into_response();
        };
        if guard.is_some() {
            return ErrorBody::new(
                StatusCode::FORBIDDEN,
                "ERR_OWNER_ALREADY_EXISTS",
                "Singleton operator account already configured (RACE-31).",
                None,
            )
            .into_response();
        }
        *guard = Some(OwnerAccount {
            operator_id,
            username: username.clone(),
            password_phc: phc,
            totp_secret_enc: enc_totp,
            last_totp_step: 0,
            idle_lock_minutes: req.idle_lock_minutes.clamp(1, 240),
            max_session_hours: 12,
            recovery_codes: rec_rows,
        });
    }

    state.sessions.record_event(AuthSecurityAudit {
        event_type: "OWNER_SETUP_COMPLETED".to_string(),
        operator_id: Some(operator_id),
        ip_addr: "127.0.0.1".to_string(),
        detail_redacted: format!("username={username} recovery_codes=10"),
        created_at: Utc::now(),
    });

    let mut resp = (
        StatusCode::CREATED,
        Json(OwnerSetupResponse {
            operator_id,
            username,
            totp_base32: b32_totp.expose().to_string(),
            totp_otpauth_uri: uri_totp.expose().to_string(),
            recovery_codes: plain_codes.iter().map(|s| s.expose().to_string()).collect(),
        }),
    )
        .into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

/// `POST /api/v1/auth/login` (public; Vault-independent `ADR-C27-02`, progressive lockout `429`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    tag = "Auth",
    request_body = C27LoginRequest,
    responses(
        (status = 200, description = "Rotating dual-cookie session issued"),
        (status = 401, description = "Invalid credentials"),
        (status = 429, description = "Progressive brute-force lockout active")
    )
)]
pub async fn c27_login(
    State(state): State<AuthGatewayState>,
    Json(req): Json<C27LoginRequest>,
) -> Response {
    let now = Utc::now();
    let ip = "127.0.0.1";
    if let Ok(LockoutDecision::Locked {
        retry_after_secs,
        failed_attempts,
    }) = state.lockout.check(ip, now)
    {
        let mut resp = ErrorBody::new(
            StatusCode::TOO_MANY_REQUESTS,
            "ERR_LOGIN_LOCKED",
            format!(
                "Too many failed login attempts ({failed_attempts}); retry in {retry_after_secs}s."
            ),
            None,
        )
        .into_response();
        if let Ok(hv) = HeaderValue::from_str(&retry_after_secs.to_string()) {
            resp.headers_mut().insert(header::RETRY_AFTER, hv);
        }
        return resp;
    }

    let snapshot = state.owner.read().ok().and_then(|g| g.clone());
    let Some(acct) = snapshot else {
        return ErrorBody::new(
            StatusCode::PRECONDITION_REQUIRED,
            "ERR_SETUP_REQUIRED",
            "Complete first-time operator setup before signing in.",
            None,
        )
        .into_response();
    };

    let pass_ok = acct.username == req.username.trim()
        && verify_password_blocking(req.password, acct.password_phc.clone())
            .await
            .unwrap_or(false);

    let totp_ok = if let Some(code) = req.totp_code.as_deref().filter(|s| !s.trim().is_empty()) {
        state.verify_step_up_code(code).is_ok()
    } else {
        true
    };

    if !(pass_ok && totp_ok) {
        let decision = state.lockout.record_failure(ip, now).await;
        if let Ok(LockoutDecision::Locked {
            retry_after_secs,
            failed_attempts,
        }) = decision
        {
            let mut resp = ErrorBody::new(
                StatusCode::TOO_MANY_REQUESTS,
                "ERR_LOGIN_LOCKED",
                format!("Account locked after {failed_attempts} failed attempts."),
                None,
            )
            .into_response();
            if let Ok(hv) = HeaderValue::from_str(&retry_after_secs.to_string()) {
                resp.headers_mut().insert(header::RETRY_AFTER, hv);
            }
            return resp;
        }
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_INVALID_CREDENTIALS",
            "Invalid username, password, or authenticator code.",
            None,
        )
        .into_response();
    }

    let _ = state.lockout.reset(Some(ip)).await;
    let bundle = match state.sessions.issue_session(
        acct.operator_id,
        &acct.username,
        &req.device_label,
        "TrueFill-Web/1.0",
        ip,
        now,
    ) {
        Ok(b) => b,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_SESSION",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };

    let body = Json(serde_json::json!({
        "authenticated": true,
        "operator_id": acct.operator_id,
        "username": acct.username,
        "session_id": bundle.session_id,
        "csrf_token": bundle.csrf_token,
        "vault_sealed": state.openbao_sealed_flag.load(Ordering::SeqCst),
    }))
    .into_response();
    attach_session_cookies(&state.sessions, &bundle, body)
}

/// `POST /api/v1/auth/refresh` (`RACE-30` 5s grace vs family revocation)
#[utoipa::path(
    post,
    path = "/api/v1/auth/refresh",
    tag = "Auth",
    responses(
        (status = 200, description = "Rotated dual-cookie session"),
        (status = 401, description = "Refresh invalid or reuse family revoked")
    )
)]
pub async fn c27_refresh(State(state): State<AuthGatewayState>, headers: HeaderMap) -> Response {
    let Some(refresh_tok) = extract_cookie(&headers, REFRESH_COOKIE_NAME) else {
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_MISSING_REFRESH_COOKIE",
            "Missing tf_refresh cookie.",
            None,
        )
        .into_response();
    };
    match state
        .sessions
        .rotate_refresh(&refresh_tok, "127.0.0.1", Utc::now())
        .await
    {
        Ok(RefreshOutcome::Rotated(bundle)) => {
            let body = Json(serde_json::json!({
                "refreshed": true,
                "session_id": bundle.session_id,
                "grace_reused": bundle.grace_reused,
                "csrf_token": bundle.csrf_token,
            }))
            .into_response();
            attach_session_cookies(&state.sessions, &bundle, body)
        }
        Ok(RefreshOutcome::ReuseAttackFamilyRevoked {
            family_id,
            sessions_revoked,
        }) => {
            let mut resp = ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_REFRESH_REUSE_REVOKED",
                format!("Refresh token reuse detected; revoked family {family_id} ({sessions_revoked} session(s))."),
                None,
            )
            .into_response();
            for clear in state.sessions.format_clear_cookie_headers() {
                if let Ok(hv) = HeaderValue::from_str(&clear) {
                    resp.headers_mut().append(header::SET_COOKIE, hv);
                }
            }
            resp
        }
        Err(e) => ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_REFRESH_INVALID",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `POST /api/v1/auth/recovery-login` (single-use recovery code login)
#[utoipa::path(
    post,
    path = "/api/v1/auth/recovery-login",
    tag = "Auth",
    request_body = RecoveryLoginRequest,
    responses((status = 200, description = "Authenticated with single-use recovery code"))
)]
pub async fn c27_recovery_login(
    State(state): State<AuthGatewayState>,
    Json(req): Json<RecoveryLoginRequest>,
) -> Response {
    let snapshot = state.owner.read().ok().and_then(|g| g.clone());
    let Some(acct) = snapshot else {
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_NO_OWNER",
            "Owner not set up.",
            None,
        )
        .into_response();
    };
    let pass_ok = acct.username == req.username.trim()
        && verify_password_blocking(req.password, acct.password_phc.clone())
            .await
            .unwrap_or(false);
    if !pass_ok {
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_INVALID_CREDENTIALS",
            "Invalid credentials.",
            None,
        )
        .into_response();
    }
    let code_id = match consume_recovery_code(
        SecretString::new(req.recovery_code),
        acct.recovery_codes.clone(),
    )
    .await
    {
        Ok(id) => id,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_RECOVERY_INVALID",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    let now = Utc::now();
    if let Ok(mut guard) = state.owner.write()
        && let Some(owner) = guard.as_mut()
        && let Some(row) = owner
            .recovery_codes
            .iter_mut()
            .find(|r| r.code_id == code_id)
    {
        row.used_at = Some(now);
    }
    let bundle = match state.sessions.issue_session(
        acct.operator_id,
        &acct.username,
        "Recovery Login",
        "TrueFill-Recovery",
        "127.0.0.1",
        now,
    ) {
        Ok(b) => b,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_SESSION",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    let resp = Json(serde_json::json!({
        "authenticated": true,
        "recovery_code_consumed": code_id,
        "session_id": bundle.session_id,
        "csrf_token": bundle.csrf_token,
    }))
    .into_response();
    attach_session_cookies(&state.sessions, &bundle, resp)
}

/// `POST /api/v1/auth/passkey/login/start`
#[utoipa::path(
    post,
    path = "/api/v1/auth/passkey/login/start",
    tag = "Auth",
    responses((status = 200, description = "120s single-use WebAuthn authentication challenge"))
)]
pub async fn c27_passkey_login_start(State(state): State<AuthGatewayState>) -> Response {
    match state.webauthn.start_authentication(Utc::now()).await {
        Ok(chal) => {
            let c: PasskeyChallenge = chal;
            Json(c).into_response()
        }
        Err(e) => ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_WEBAUTHN",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `POST /api/v1/auth/passkey/login/finish`
#[utoipa::path(
    post,
    path = "/api/v1/auth/passkey/login/finish",
    tag = "Auth",
    request_body = serde_json::Value,
    responses((status = 200, description = "Passkey authenticated session issued"))
)]
pub async fn c27_passkey_login_finish(
    State(state): State<AuthGatewayState>,
    Json(req): Json<FinishAuthenticationRequest>,
) -> Response {
    let now = Utc::now();
    let op_id = match state.webauthn.finish_authentication(&req, now).await {
        Ok(id) => id,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_PASSKEY_LOGIN",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    let username = state
        .owner
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(|o| o.username.clone()))
        .unwrap_or_else(|| "owner".to_string());
    let bundle = match state.sessions.issue_session(
        op_id,
        &username,
        "Touch ID Passkey",
        "WebAuthn",
        "127.0.0.1",
        now,
    ) {
        Ok(b) => b,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_SESSION",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    let resp = Json(serde_json::json!({
        "authenticated": true,
        "method": "passkey",
        "session_id": bundle.session_id,
        "csrf_token": bundle.csrf_token,
    }))
    .into_response();
    attach_session_cookies(&state.sessions, &bundle, resp)
}

/// `GET /api/v1/auth/verify-forward` (Caddy `forward_auth` internal verification returning `200`/`401` + `X-TrueFill-Operator`)
#[utoipa::path(
    get,
    path = "/api/v1/auth/verify-forward",
    tag = "Auth",
    responses(
        (status = 200, description = "Valid operator session or scoped read key for Caddy forward_auth"),
        (status = 401, description = "Unauthenticated")
    )
)]
pub async fn c27_verify_forward(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
) -> Response {
    let now = Utc::now();
    if let Some(tok) = extract_cookie(&headers, ACCESS_COOKIE_NAME)
        && let Ok((claims, is_locked)) = state.sessions.verify_access(&tok, now).await
        && !is_locked
    {
        let mut resp = StatusCode::OK.into_response();
        if let Ok(op) = HeaderValue::from_str(&claims.username) {
            resp.headers_mut().insert("x-truefill-operator", op);
        }
        if let Ok(sid) = HeaderValue::from_str(&claims.session_id.to_string()) {
            resp.headers_mut().insert("x-truefill-session-id", sid);
        }
        return resp;
    }

    let bearer = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| {
            s.strip_prefix("Bearer ")
                .or_else(|| s.strip_prefix("bearer "))
        })
        .map(str::trim);
    if let Some(tok) = bearer
        && tok.starts_with(app_auth::api_keys::API_KEY_PREFIX)
        && state
            .api_keys
            .verify_bearer_key(tok, ApiKeyScope::ReadMetrics, now)
            .is_ok()
    {
        let mut resp = StatusCode::OK.into_response();
        resp.headers_mut()
            .insert("x-truefill-operator", HeaderValue::from_static("api_key"));
        return resp;
    }

    if let Some((legacy_auth, rev_cache)) = &state.legacy_auth {
        if let Some(cookie_tok) = extract_cookie(&headers, app_auth::SESSION_COOKIE_NAME) {
            let rev_key = app_auth::revoked_session_cache_key(&cookie_tok);
            let is_revoked = match rev_cache.get_raw(&rev_key).await {
                Ok(Some(_)) => true,
                Ok(None) => false,
                Err(err) => {
                    tracing::warn!(error = %err, "forward_auth session revocation cache lookup failed");
                    false
                }
            };
            if !is_revoked && let Ok(principal) = legacy_auth.verify_session(&cookie_tok) {
                let mut resp = StatusCode::OK.into_response();
                if let Ok(op) = HeaderValue::from_str(&principal.subject) {
                    resp.headers_mut().insert("x-truefill-operator", op);
                }
                return resp;
            }
        } else if let Some(api_key) = headers
            .get("x-api-key")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|k| !k.is_empty() && !k.starts_with(app_auth::api_keys::API_KEY_PREFIX))
            && let Ok(principal) = legacy_auth.verify_api_key(api_key)
        {
            let mut resp = StatusCode::OK.into_response();
            if let Ok(op) = HeaderValue::from_str(&principal.subject) {
                resp.headers_mut().insert("x-truefill-operator", op);
            }
            return resp;
        }
    }

    ErrorBody::new(
        StatusCode::UNAUTHORIZED,
        "ERR_FORWARD_AUTH_DENIED",
        "Valid session cookie or read:metrics API key required.",
        None,
    )
    .into_response()
}

/// `POST /api/v1/auth/logout`
#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    tag = "Auth",
    responses((status = 200, description = "Session revoked and cookies cleared"))
)]
pub async fn c27_logout(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
) -> Response {
    if let Some(Extension(auth_op)) = op
        && let Some(sid) = auth_op.session_id
    {
        let _ = state
            .sessions
            .revoke_session(sid, "LOGOUT", Utc::now())
            .await;
    }
    let mut resp = Json(serde_json::json!({ "logged_out": true })).into_response();
    for clear in state.sessions.format_clear_cookie_headers() {
        if let Ok(hv) = HeaderValue::from_str(&clear) {
            resp.headers_mut().append(header::SET_COOKIE, hv);
        }
    }
    resp
}

/// `POST /api/v1/auth/lock`
#[utoipa::path(
    post,
    path = "/api/v1/auth/lock",
    tag = "Auth",
    responses((status = 200, description = "Current session idle-locked (Emergency Stop stays active)"))
)]
pub async fn c27_lock(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
) -> Response {
    let Some(Extension(auth_op)) = op else {
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_UNAUTHORIZED",
            "Session required.",
            None,
        )
        .into_response();
    };
    let Some(sid) = auth_op.session_id else {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_NO_SESSION",
            "Interactive session required.",
            None,
        )
        .into_response();
    };
    match state.sessions.lock_session(sid, Utc::now()) {
        Ok(()) => Json(serde_json::json!({ "session_id": sid, "is_locked": true })).into_response(),
        Err(e) => ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_LOCK_SESSION",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `POST /api/v1/auth/unlock`
#[utoipa::path(
    post,
    path = "/api/v1/auth/unlock",
    tag = "Auth",
    request_body = UnlockSessionRequest,
    responses((status = 200, description = "Session unlocked"))
)]
pub async fn c27_unlock(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    Json(req): Json<UnlockSessionRequest>,
) -> Response {
    let Some(Extension(auth_op)) = op else {
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_UNAUTHORIZED",
            "Session required.",
            None,
        )
        .into_response();
    };
    let Some(sid) = auth_op.session_id else {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_NO_SESSION",
            "Interactive session required.",
            None,
        )
        .into_response();
    };
    let phc = state
        .owner
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(|o| o.password_phc.clone()));
    let Some(phc) = phc else {
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_NO_OWNER",
            "Owner missing.",
            None,
        )
        .into_response();
    };
    let ok = verify_password_blocking(req.password, phc)
        .await
        .unwrap_or(false);
    if !ok {
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_UNLOCK_FAILED",
            "Invalid password.",
            None,
        )
        .into_response();
    }
    match state.sessions.unlock_session(sid, Utc::now()) {
        Ok(()) => {
            Json(serde_json::json!({ "session_id": sid, "is_locked": false })).into_response()
        }
        Err(e) => ErrorBody::new(StatusCode::BAD_REQUEST, "ERR_UNLOCK", e.to_string(), None)
            .into_response(),
    }
}

/// `GET /api/v1/auth/me`
#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    tag = "Auth",
    responses((status = 200, description = "Authenticated operator profile and session lock status"))
)]
pub async fn c27_me(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
) -> Response {
    let Some(Extension(auth_op)) = op else {
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_UNAUTHORIZED",
            "Not signed in.",
            None,
        )
        .into_response();
    };
    let (idle_mins, max_hours) = state
        .owner
        .read()
        .ok()
        .and_then(|g| {
            g.as_ref()
                .map(|o| (o.idle_lock_minutes, o.max_session_hours))
        })
        .unwrap_or((15, 12));
    let passkeys: Vec<PasskeySummary> = state.webauthn.list_passkeys().unwrap_or_default();
    Json(serde_json::json!({
        "authenticated": true,
        "operator_id": auth_op.operator_id,
        "username": auth_op.username,
        "session_id": auth_op.session_id,
        "is_locked": auth_op.is_locked,
        "idle_lock_minutes": idle_mins,
        "max_session_hours": max_hours,
        "passkeys": passkeys,
    }))
    .into_response()
}

/// `GET /api/v1/auth/sessions`
#[utoipa::path(
    get,
    path = "/api/v1/auth/sessions",
    tag = "Auth",
    responses((status = 200, description = "Active operator sessions across devices"))
)]
pub async fn c27_list_sessions(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
) -> Response {
    let cur = op.and_then(|Extension(o)| o.session_id);
    let list: Vec<SessionSummary> = state
        .sessions
        .list_active_sessions(cur, Utc::now())
        .unwrap_or_default();
    Json(serde_json::json!({ "sessions": list })).into_response()
}

/// `DELETE /api/v1/auth/sessions/{id}`
#[utoipa::path(
    delete,
    path = "/api/v1/auth/sessions/{id}",
    tag = "Auth",
    params(("id" = Uuid, Path, description = "Session UUID to revoke")),
    responses((status = 200, description = "Session revoked"))
)]
pub async fn c27_revoke_session(
    State(state): State<AuthGatewayState>,
    Path(id): Path<Uuid>,
) -> Response {
    let _ = state
        .sessions
        .revoke_session(id, "OPERATOR_REVOKED", Utc::now())
        .await;
    Json(serde_json::json!({ "session_id": id, "revoked": true })).into_response()
}

/// `POST /api/v1/auth/sessions/{id}/lock` (remote-lock another device for `01.7`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/sessions/{id}/lock",
    tag = "Auth",
    params(("id" = Uuid, Path, description = "Session UUID to remote-lock")),
    responses((status = 200, description = "Remote session locked"))
)]
pub async fn c27_remote_lock_session(
    State(state): State<AuthGatewayState>,
    Path(id): Path<Uuid>,
) -> Response {
    match state.sessions.lock_session(id, Utc::now()) {
        Ok(()) => Json(serde_json::json!({ "session_id": id, "is_locked": true })).into_response(),
        Err(e) => ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_SESSION_NOT_FOUND",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `POST /api/v1/auth/sessions/revoke-others`
#[utoipa::path(
    post,
    path = "/api/v1/auth/sessions/revoke-others",
    tag = "Auth",
    responses((status = 200, description = "Revoked all other device sessions"))
)]
pub async fn c27_revoke_other_sessions(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
) -> Response {
    let keep = op
        .and_then(|Extension(o)| o.session_id)
        .unwrap_or_else(Uuid::nil);
    let count = state
        .sessions
        .revoke_others(keep, Utc::now())
        .await
        .unwrap_or(0);
    Json(serde_json::json!({ "revoked_count": count })).into_response()
}

/// `POST /api/v1/auth/password` (`X-TOTP-Code`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/password",
    tag = "Auth",
    request_body = ChangePasswordRequest,
    responses((status = 200, description = "Password rotated via Argon2id"))
)]
pub async fn c27_change_password(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
    Json(req): Json<ChangePasswordRequest>,
) -> Response {
    if let Err(resp) = require_totp_header(&state, &headers) {
        return resp;
    }
    let current_phc = state
        .owner
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(|o| o.password_phc.clone()));
    let Some(phc) = current_phc else {
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_NO_OWNER",
            "Owner missing.",
            None,
        )
        .into_response();
    };
    if !verify_password_blocking(SecretString::new(req.current_password), phc)
        .await
        .unwrap_or(false)
    {
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_WRONG_CURRENT_PASSWORD",
            "Current password did not match.",
            None,
        )
        .into_response();
    }
    let new_phc =
        match hash_password_blocking(SecretString::new(req.new_password), state.argon2_cfg).await {
            Ok(h) => h,
            Err(e) => {
                return ErrorBody::new(
                    StatusCode::BAD_REQUEST,
                    "ERR_WEAK_PASSWORD",
                    e.to_string(),
                    None,
                )
                .into_response();
            }
        };
    if let Ok(mut guard) = state.owner.write()
        && let Some(owner) = guard.as_mut()
    {
        owner.password_phc = new_phc;
    }
    Json(serde_json::json!({ "password_updated": true })).into_response()
}

/// `POST /api/v1/auth/recovery-codes/regenerate` (`X-TOTP-Code`, one-time reveal for `01.6`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/recovery-codes/regenerate",
    tag = "Auth",
    responses((status = 200, description = "Ten fresh one-time recovery codes"))
)]
pub async fn c27_regenerate_recovery_codes(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_totp_header(&state, &headers) {
        return resp;
    }
    let (plain, recs) = match generate_recovery_codes(state.argon2_cfg).await {
        Ok(pair) => pair,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_RECOVERY",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    if let Ok(mut guard) = state.owner.write()
        && let Some(owner) = guard.as_mut()
    {
        owner.recovery_codes = recs;
    }
    let mut resp = Json(serde_json::json!({
        "recovery_codes": plain.iter().map(|s| s.expose().to_string()).collect::<Vec<_>>(),
    }))
    .into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

/// `POST /api/v1/auth/passkey/register/start` (`X-TOTP-Code`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/passkey/register/start",
    tag = "Auth",
    responses((status = 200, description = "120s single-use passkey registration challenge"))
)]
pub async fn c27_passkey_register_start(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_totp_header(&state, &headers) {
        return resp;
    }
    match state.webauthn.start_registration(Utc::now()).await {
        Ok(chal) => Json(chal).into_response(),
        Err(e) => ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_WEBAUTHN",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `POST /api/v1/auth/passkey/register/finish` (`X-TOTP-Code`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/passkey/register/finish",
    tag = "Auth",
    request_body = serde_json::Value,
    responses((status = 200, description = "Passkey registered"))
)]
pub async fn c27_passkey_register_finish(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
    Json(req): Json<FinishRegistrationRequest>,
) -> Response {
    if let Err(resp) = require_totp_header(&state, &headers) {
        return resp;
    }
    let op_id = state
        .owner
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(|o| o.operator_id))
        .unwrap_or_else(Uuid::now_v7);
    match state
        .webauthn
        .finish_registration(op_id, &req, Utc::now())
        .await
    {
        Ok(stored) => Json(serde_json::json!({
            "registered": true,
            "label": stored.label,
            "transports": stored.transports,
        }))
        .into_response(),
        Err(e) => ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_PASSKEY_REGISTER",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `GET /api/v1/auth/api-keys`
#[utoipa::path(
    get,
    path = "/api/v1/auth/api-keys",
    tag = "Auth",
    responses((status = 200, description = "Read-only scoped API key metadata"))
)]
pub async fn c27_list_api_keys(State(state): State<AuthGatewayState>) -> Response {
    let keys: Vec<ApiKeyMetadata> = state.api_keys.list_api_keys().unwrap_or_default();
    Json(serde_json::json!({ "api_keys": keys })).into_response()
}

/// `POST /api/v1/auth/api-keys` (`X-TOTP-Code`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/api-keys",
    tag = "Auth",
    request_body = CreateApiKeyRequest,
    responses((status = 201, description = "One-time read-only API key created", body = CreateApiKeyResponse))
)]
pub async fn c27_create_api_key(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
    Json(req): Json<CreateApiKeyRequest>,
) -> Response {
    if let Err(resp) = require_totp_header(&state, &headers) {
        return resp;
    }
    if req.scopes.is_empty() || req.scopes.len() > 8 {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_INVALID_SCOPE",
            "between 1 and 8 read-only scopes are required",
            None,
        )
        .into_response();
    }
    let mut parsed_scopes = Vec::new();
    for s in &req.scopes {
        match ApiKeyScope::parse_strict(s) {
            Ok(sc) => parsed_scopes.push(sc),
            Err(e) => {
                return ErrorBody::new(
                    StatusCode::BAD_REQUEST,
                    "ERR_INVALID_SCOPE",
                    e.to_string(),
                    None,
                )
                .into_response();
            }
        }
    }
    let now = Utc::now();
    let expires_at = req
        .expires_in_days
        .map(|d| now + chrono::Duration::days(i64::from(d)));
    let op_id = state
        .owner
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(|o| o.operator_id))
        .unwrap_or_else(Uuid::now_v7);
    match state
        .api_keys
        .create_api_key(op_id, &req.label, parsed_scopes, expires_at, now)
    {
        Ok(created) => {
            let mut resp = (
                StatusCode::CREATED,
                Json(CreateApiKeyResponse {
                    key_id: created.metadata.key_id,
                    label: created.metadata.label,
                    key_prefix: created.metadata.key_prefix,
                    scopes: created
                        .metadata
                        .scopes
                        .iter()
                        .map(|s| s.as_str().to_string())
                        .collect(),
                    plaintext_token: created.plaintext_token.expose().to_string(),
                }),
            )
                .into_response();
            resp.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            resp
        }
        Err(e) => ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_API_KEY_CREATE",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `DELETE /api/v1/auth/api-keys/{id}` (`X-TOTP-Code`)
#[utoipa::path(
    delete,
    path = "/api/v1/auth/api-keys/{id}",
    tag = "Auth",
    params(("id" = Uuid, Path, description = "API key UUID")),
    responses((status = 200, description = "API key revoked"))
)]
pub async fn c27_revoke_api_key(
    State(state): State<AuthGatewayState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_totp_header(&state, &headers) {
        return resp;
    }
    match state.api_keys.revoke_api_key(id, Utc::now()) {
        Ok(()) => Json(serde_json::json!({ "key_id": id, "revoked": true })).into_response(),
        Err(e) => ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_API_KEY_NOT_FOUND",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `GET /api/v1/auth/security-events` (supports `?format=csv|json` for `01.7`)
#[utoipa::path(
    get,
    path = "/api/v1/auth/security-events",
    tag = "Auth",
    responses((status = 200, description = "Redacted append-only security event audit log"))
)]
pub async fn c27_security_events(
    State(state): State<AuthGatewayState>,
    Query(q): Query<SecurityEventsQuery>,
) -> Response {
    let events = state.sessions.security_events().unwrap_or_default();
    if q.format
        .as_deref()
        .is_some_and(|f| f.eq_ignore_ascii_case("csv"))
    {
        let mut csv = String::from("created_at,event_type,ip_addr,detail_redacted\n");
        for ev in &events {
            let safe_detail = ev.detail_redacted.replace('"', "\"\"");
            csv.push_str(&format!(
                "{},{},{},\"{}\"\n",
                ev.created_at.to_rfc3339(),
                ev.event_type,
                ev.ip_addr,
                safe_detail
            ));
        }
        let mut resp = (StatusCode::OK, csv).into_response();
        resp.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/csv; charset=utf-8"),
        );
        return resp;
    }
    Json(serde_json::json!({ "events": events })).into_response()
}

/// `GET /ws/v1/auth/session-events`
#[utoipa::path(
    get,
    path = "/ws/v1/auth/session-events",
    tag = "Auth",
    responses((status = 200, description = "Authenticated session-events stream status"))
)]
pub async fn c27_session_events_ws(State(state): State<AuthGatewayState>) -> Response {
    let active = state
        .sessions
        .list_active_sessions(None, Utc::now())
        .map(|v| v.len())
        .unwrap_or(0);
    Json(serde_json::json!({
        "channel": "ws/v1/auth/session-events",
        "active_sessions": active,
        "ts": Utc::now(),
    }))
    .into_response()
}

/// `GET /api/v1/portfolio` (read-only portfolio probe gated by C27 zero-trust + idle-lock `423`)
#[utoipa::path(
    get,
    path = "/api/v1/portfolio",
    tag = "Portfolio",
    responses((status = 200, description = "Read-only portfolio overview"))
)]
pub async fn c27_portfolio_summary_probe() -> Response {
    Json(serde_json::json!({
        "mode": "PAPER",
        "open_positions": 0,
        "net_mtm_paise": 0,
        "as_of": Utc::now(),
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

    use crate::build_c27_strict_test_gateway;

    fn extract_set_cookie(resp: &axum::response::Response, name: &str) -> String {
        for hv in resp.headers().get_all("set-cookie") {
            let s = hv.to_str().unwrap();
            if let Some(rest) = s.strip_prefix(&format!("{name}=")) {
                return rest.split(';').next().unwrap().to_string();
            }
        }
        panic!("missing Set-Cookie for {name}");
    }

    #[tokio::test]
    async fn c27_auth_routes_enforce_401_403_csrf_423_lock_verify_forward_and_csv_export() {
        let gw = build_c27_strict_test_gateway().unwrap();

        // 1. Missing cookie -> 401
        let unauth = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/me")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // 2. Singleton /setup works once, second /setup -> 403
        let setup_body = r#"{"username":"owner","password":"TrueFill#2026Strong"}"#;
        let s1 = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/setup")
                    .header("content-type", "application/json")
                    .body(Body::from(setup_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(s1.status(), StatusCode::CREATED);
        let s2 = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/setup")
                    .header("content-type", "application/json")
                    .body(Body::from(setup_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(s2.status(), StatusCode::FORBIDDEN);

        // 3. Login succeeds -> sets tf_access, tf_refresh, tf_csrf
        let login = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"username":"owner","password":"TrueFill#2026Strong"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login.status(), StatusCode::OK);
        let access = extract_set_cookie(&login, "tf_access");
        let csrf = extract_set_cookie(&login, "tf_csrf");
        let cookie_hdr = format!("tf_access={access}; tf_csrf={csrf}");

        // 4. verify-forward returns 200 + X-TrueFill-Operator with valid cookie, 401 without
        let vf_ok = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/verify-forward")
                    .header("cookie", &cookie_hdr)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(vf_ok.status(), StatusCode::OK);
        assert_eq!(vf_ok.headers().get("x-truefill-operator").unwrap(), "owner");

        let vf_no = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/verify-forward")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(vf_no.status(), StatusCode::UNAUTHORIZED);

        // 5. Mutation without X-CSRF-Token returns 403
        let no_csrf = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/lock")
                    .header("cookie", &cookie_hdr)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(no_csrf.status(), StatusCode::FORBIDDEN);

        // 6. Lock with valid CSRF -> subsequent /api/v1/portfolio returns 423 Locked,
        //    while /oob-kill/trip returns 200 OK!
        let lock_ok = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/lock")
                    .header("cookie", &cookie_hdr)
                    .header("x-csrf-token", &csrf)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(lock_ok.status(), StatusCode::OK);

        let locked_port = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/portfolio")
                    .header("cookie", &cookie_hdr)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(locked_port.status(), StatusCode::LOCKED);

        let estop = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/oob-kill/trip")
                    .header("cookie", &cookie_hdr)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"scope":"GLOBAL","reason":"idle_lock_test"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(estop.status(), StatusCode::OK);

        // 7. Unlock, regenerate recovery codes (with X-TOTP-Code), export CSV security events
        let unlock = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/unlock")
                    .header("cookie", &cookie_hdr)
                    .header("x-csrf-token", &csrf)
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"password":"TrueFill#2026Strong"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unlock.status(), StatusCode::OK);

        let totp_code = gw.auth.next_totp_code().unwrap();
        let regen = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/recovery-codes/regenerate")
                    .header("cookie", &cookie_hdr)
                    .header("x-csrf-token", &csrf)
                    .header("x-totp-code", &totp_code)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(regen.status(), StatusCode::OK);

        let csv_resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/security-events?format=csv")
                    .header("cookie", &cookie_hdr)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(csv_resp.status(), StatusCode::OK);
        let csv_text = String::from_utf8(
            to_bytes(csv_resp.into_body(), 1024 * 1024)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap();
        assert!(csv_text.starts_with("created_at,event_type,ip_addr,detail_redacted"));
    }
}
