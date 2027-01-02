//! Global Auth, Sessions & Zero-Trust Perimeter REST & WebSocket routes (`tf-p5-f1-t09`).
//!
//! Covers every endpoint behind Paper `01 · Login, Auth & Security` (`01.1`–`01.9`), `00.5`
//! (`ui_operator_preferences`), and `18.5` (inline step-up & session expiry recovery):
//! - Public: `bootstrap-state`, `setup/init`, `setup` (`RACE-31` singleton), `login` (
//!   Vault-independent + mandatory TOTP once enrolled), `refresh` (`RACE-30`), `recovery-login`,
//!   `passkey/login/{start,finish}`, `verify-forward` (Caddy internal `forward_auth`).
//! - Protected (locked-allowed): `logout`, `unlock`, `me`, `passkey/unlock/{start,finish}`,
//!   `GET/WS /ws/v1/auth/session-events`.
//! - Protected (unlocked only): `lock`, `sessions` (GET/DELETE), `sessions/{id}/lock`,
//!   `sessions/revoke-others`, `password` (`X-TOTP-Code`), `totp/rotate/{start,finish}`,
//!   `recovery-codes/regenerate` (`X-TOTP-Code`), `passkeys` (GET), `passkey/{id}` (DELETE),
//!   `passkey/register/{start,finish}` (`X-TOTP-Code`), `api-keys` (GET/POST/DELETE, `X-TOTP-Code`),
//!   `settings` (PUT), `security-events` (GET `?format=csv|json&category=...&limit=...`),
//!   `GET/PUT /api/v1/ui/preferences`, and read probe `GET /api/v1/portfolio`.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, AtomicI64, Ordering},
};

use app_auth::api_keys::{ApiKeyMetadata, ApiKeyScope, ScopedApiKeyStore};
use app_auth::lockout::{LockoutDecision, LockoutGovernor};
use app_auth::pg_store::{
    AuthPgRepository, DbOperatorAccount, DbUiPreferences, SecurityEventCounts,
    classify_event_category,
};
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
use app_notify::dispatcher::{AlertDispatcher, AlertSeverity, ScrubbedAlert};
use app_pools::{DbPool, HttpClientPool};
use axum::Json;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Extension, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use totp_rs::{Algorithm as TotpAlgo, Builder as TotpBuilder, Secret as TotpSecret};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::zero_trust::{
    AuthenticatedOperator, extract_cookie, is_allowed_while_locked, required_read_scope_for_path,
};

/// Real-time event broadcast over `GET /ws/v1/auth/session-events`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionWsEvent {
    /// Event kind (`CONNECTED`, `SESSION_ISSUED`, `SESSION_LOCKED`, `SESSION_UNLOCKED`,
    /// `SESSION_REVOKED`, `FAMILY_REVOKED`, `SESSIONS_REVOKED_OTHERS`).
    pub event_type: String,
    /// Affected session ID, if scoped to a single session.
    pub session_id: Option<Uuid>,
    /// Affected rotation family ID, if scoped to a family.
    pub family_id: Option<Uuid>,
    /// Current idle-lock flag when relevant.
    pub is_locked: Option<bool>,
    /// UTC timestamp.
    pub ts: DateTime<Utc>,
}

/// Persisted singleton owner account record (`operator_accounts`, `RACE-31`).
#[derive(Clone)]
struct OwnerAccount {
    operator_id: Uuid,
    username: String,
    password_phc: String,
    totp_secret_enc: Vec<u8>,
    last_totp_step: i64,
    needs_totp_repair: bool,
    idle_lock_minutes: u32,
    max_session_hours: u32,
    recovery_codes: Vec<RecoveryCodeRecord>,
}

#[derive(Clone)]
struct PendingTotpSecret {
    secret_enc: Vec<u8>,
    expires_at: DateTime<Utc>,
}

/// Shared Auth gateway state.
#[derive(Clone)]
pub struct AuthGatewayState {
    /// Rotating dual-cookie session store (`RACE-30`).
    pub sessions: SessionStore,
    /// Pure-Rust WebAuthn passkey RP handler.
    pub webauthn: WebAuthnCeremony,
    /// Progressive brute-force lockout governor (`5 -> 15m`, `10 -> 1h + P0`).
    pub lockout: LockoutGovernor,
    /// Scoped read-only `tf_ak_*` API key store.
    pub api_keys: ScopedApiKeyStore,
    /// Vault-independent master signing key.
    auth_signing_key: SecretString,
    /// Argon2id cost parameters.
    argon2_cfg: Argon2Config,
    /// Optional durable PostgreSQL repository (`m0028` + `m0029`).
    db: Option<AuthPgRepository>,
    /// Optional HTTP pool for live OpenBao `/v1/sys/health` seal probing.
    http: Option<HttpClientPool>,
    /// Configured OpenBao address for live seal detection.
    openbao_addr: String,
    /// True when running in production (`APP_ENV=production`).
    is_production: bool,
    /// Whether to trust rightmost `X-Forwarded-For` from Caddy ingress.
    trust_proxy_headers: bool,
    /// Configured WebAuthn Relying Party ID.
    rp_id: String,
    /// Allowed origins for WebAuthn and WebSocket CSWSH verification.
    allowed_origins: Vec<String>,
    /// Singleton owner account (`RACE-31` guarded).
    owner: Arc<RwLock<Option<OwnerAccount>>>,
    /// Ephemeral pending 2-step `/setup/init` TOTP enrollments (`600 s` TTL).
    pending_setups: Arc<RwLock<HashMap<String, PendingTotpSecret>>>,
    /// Ephemeral pending `/totp/rotate/start` TOTP secrets (`600 s` TTL).
    pending_totp_rotations: Arc<RwLock<HashMap<String, PendingTotpSecret>>>,
    /// In-memory UI preferences mirror for zero-DB unit tests.
    ui_prefs_mem: Arc<RwLock<Option<DbUiPreferences>>>,
    /// Fallback/test OpenBao seal flag (used when `http` is `None`).
    pub openbao_sealed_flag: Arc<AtomicBool>,
    /// Monotonic step override for tests needing back-to-back unique TOTP step-up codes within 30s.
    synthetic_totp_offset_secs: Arc<AtomicI64>,
    /// Optional legacy single-owner auth bridge + revocation cache used only before auth `/setup`
    /// in non-production environments and by existing scaffold integration tests.
    legacy_auth: Option<(Arc<dyn app_auth::AuthProvider>, Arc<dyn CacheStore>)>,
    /// Broadcast bus for live `/ws/v1/auth/session-events` listeners.
    session_events_tx: broadcast::Sender<SessionWsEvent>,
    /// Precomputed dummy Argon2id PHC hash for timing-safe invalid-username defense.
    dummy_phc: Arc<RwLock<Option<String>>>,
}

impl AuthGatewayState {
    /// Create a new Auth [`AuthGatewayState`].
    #[must_use]
    pub fn new(config: &AppConfig, cache: Arc<dyn CacheStore>) -> Self {
        let signing_key = if config.auth_signing_key.expose().is_empty() {
            SecretString::new(format!("auth-master:{}", config.owner_api_key.expose()))
        } else {
            config.auth_signing_key.clone()
        };
        let sessions = SessionStore::new(
            &signing_key,
            SessionStoreConfig {
                access_ttl_mins: 15,
                session_ttl_hours: i64::from(config.auth_session_max_hours.clamp(1, 24)),
                secure_cookies: config.session_cookie_secure(),
                ..SessionStoreConfig::default()
            },
            Some(Arc::clone(&cache)),
        );
        let rp_id = if config.auth_rp_id.trim().is_empty() {
            "localhost".to_string()
        } else {
            config.auth_rp_id.trim().to_string()
        };
        let allowed_origins = config.auth_allowed_origins_vec();
        let webauthn = WebAuthnCeremony::new(rp_id.clone(), allowed_origins.clone(), cache.clone());
        let lockout = LockoutGovernor::new(Some(Arc::clone(&cache)));
        let api_keys = ScopedApiKeyStore::new(&signing_key);
        let argon2_cfg = if config.is_production() {
            Argon2Config::default()
        } else {
            Argon2Config::fast_for_tests()
        };
        let (session_events_tx, _) = broadcast::channel(256);
        Self {
            sessions,
            webauthn,
            lockout,
            api_keys,
            auth_signing_key: signing_key,
            argon2_cfg,
            db: None,
            http: None,
            openbao_addr: config.openbao_addr.clone(),
            is_production: config.is_production(),
            trust_proxy_headers: config.trust_proxy_headers,
            rp_id,
            allowed_origins,
            owner: Arc::new(RwLock::new(None)),
            pending_setups: Arc::new(RwLock::new(HashMap::new())),
            pending_totp_rotations: Arc::new(RwLock::new(HashMap::new())),
            ui_prefs_mem: Arc::new(RwLock::new(None)),
            openbao_sealed_flag: Arc::new(AtomicBool::new(true)),
            synthetic_totp_offset_secs: Arc::new(AtomicI64::new(0)),
            legacy_auth: None,
            session_events_tx,
            dummy_phc: Arc::new(RwLock::new(None)),
        }
    }

    /// Attach durable PostgreSQL persistence (`m0028` + `m0029`) across all auth stores.
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.sessions = self.sessions.with_db(db.clone());
        self.webauthn = self.webauthn.with_db(db.clone());
        self.lockout = self.lockout.with_db(db.clone());
        self.api_keys = self.api_keys.with_db(db.clone());
        self.db = Some(AuthPgRepository::new(db));
        self
    }

    /// Attach the shared [`HttpClientPool`] for live OpenBao `/v1/sys/health` seal probing.
    #[must_use]
    pub fn with_openbao_probe(mut self, http: HttpClientPool, openbao_addr: String) -> Self {
        self.http = Some(http);
        self.openbao_addr = openbao_addr;
        self
    }

    /// Attach the alert dispatcher to fire `P0` alerts on brute-force lockouts (`>= 10`)
    /// and `RACE-30` refresh-reuse family revocations.
    #[must_use]
    pub fn with_alert_dispatcher(mut self, dispatcher: Arc<AlertDispatcher>) -> Self {
        let d_lockout = Arc::clone(&dispatcher);
        self.lockout = self.lockout.with_p0_alert_hook(Arc::new(move |msg| {
            let d = Arc::clone(&d_lockout);
            let text = msg.to_string();
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move {
                    let alert = ScrubbedAlert::from_raw(
                        "AUTH_BRUTE_FORCE_LOCKOUT",
                        "API_GATEWAY",
                        AlertSeverity::P0,
                        Some(format!(
                            "alert:auth_lockout:{}",
                            Utc::now().timestamp() / 60
                        )),
                        true,
                        "Sign-In Brute-Force Lockout",
                        &text,
                    );
                    let _ = d.dispatch(alert, false).await;
                });
            }
        }));

        let d_sess = dispatcher;
        self.sessions = self.sessions.with_p0_alert_hook(Arc::new(move |msg| {
            let d = Arc::clone(&d_sess);
            let text = msg.to_string();
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move {
                    let alert = ScrubbedAlert::from_raw(
                        "AUTH_REFRESH_REUSE_FAMILY_REVOKED",
                        "API_GATEWAY",
                        AlertSeverity::P0,
                        Some(format!("alert:auth_reuse:{}", Utc::now().timestamp())),
                        true,
                        "Session Reuse Attack Detected",
                        &text,
                    );
                    let _ = d.dispatch(alert, false).await;
                });
            }
        }));
        self
    }

    /// Attach the single-owner [`app_auth::AuthProvider`] and revocation cache so Caddy
    /// `forward_auth` and non-production pre-setup tests remain compatible.
    #[must_use]
    pub fn with_legacy_auth(
        mut self,
        auth: Arc<dyn app_auth::AuthProvider>,
        revocation_cache: Arc<dyn CacheStore>,
    ) -> Self {
        self.legacy_auth = Some((auth, revocation_cache));
        self
    }

    /// Hydrate singleton owner, recovery codes, active sessions, passkeys, API keys, lockout
    /// state, and security audit history from PostgreSQL on service startup.
    pub async fn hydrate_from_db(&self) -> Result<(), String> {
        // Warm dummy PHC hash once for timing-safe invalid-username verification.
        if let Ok(phc) =
            hash_password_blocking(SecretString::new("DummyTimingGuard#2026"), self.argon2_cfg)
                .await
            && let Ok(mut d) = self.dummy_phc.write()
        {
            *d = Some(phc);
        }

        let Some(db) = &self.db else {
            return Ok(());
        };
        let owner_opt = db.load_owner().await.map_err(|e| e.to_string())?;
        if let Some(acct) = owner_opt {
            let rec_codes = db
                .load_recovery_codes(acct.operator_id)
                .await
                .map_err(|e| e.to_string())?;
            let username = acct.username.clone();
            self.lockout.hydrate_account_state(
                acct.operator_id,
                acct.failed_login_count,
                acct.locked_until,
            );
            {
                let mut g = self
                    .owner
                    .write()
                    .map_err(|_| "owner lock poisoned".to_string())?;
                *g = Some(OwnerAccount {
                    operator_id: acct.operator_id,
                    username: acct.username,
                    password_phc: acct.password_phc,
                    totp_secret_enc: acct.totp_secret_enc,
                    last_totp_step: acct.last_totp_step,
                    needs_totp_repair: acct.needs_totp_repair,
                    idle_lock_minutes: acct.idle_lock_minutes,
                    max_session_hours: acct.max_session_hours,
                    recovery_codes: rec_codes,
                });
            }
            let _ = self
                .sessions
                .hydrate_from_db(&username)
                .await
                .map_err(|e| e.to_string())?;
            let _ = self
                .webauthn
                .hydrate_from_db()
                .await
                .map_err(|e| e.to_string())?;
            let _ = self
                .api_keys
                .hydrate_from_db()
                .await
                .map_err(|e| e.to_string())?;
            if let Ok(prefs) = db.get_or_init_ui_preferences(acct.operator_id).await
                && let Ok(mut pg) = self.ui_prefs_mem.write()
            {
                *pg = Some(prefs);
            }
        }
        Ok(())
    }

    /// Return `true` when the singleton auth owner account has completed `/setup`.
    #[must_use]
    pub fn has_enrolled_owner(&self) -> bool {
        self.owner.read().ok().is_some_and(|g| g.is_some())
    }

    /// Subscribe to real-time session lifecycle events (`/ws/v1/auth/session-events` and stream eviction).
    #[must_use]
    pub fn subscribe_session_events(&self) -> broadcast::Receiver<SessionWsEvent> {
        self.session_events_tx.subscribe()
    }

    /// Broadcast a session lifecycle event to connected WebSocket listeners.
    pub fn broadcast_session_event(&self, event: SessionWsEvent) {
        let _ = self.session_events_tx.send(event);
    }

    /// Probe live OpenBao `/v1/sys/health` (`true` when sealed or unreachable; `false` when 200/429).
    pub async fn is_vault_sealed(&self) -> bool {
        let Some(http) = &self.http else {
            return self.openbao_sealed_flag.load(Ordering::SeqCst);
        };
        let url = format!("{}/v1/sys/health", self.openbao_addr.trim_end_matches('/'));
        let Ok(resp) = http
            .client()
            .get(&url)
            .timeout(std::time::Duration::from_secs(2))
            .send()
            .await
        else {
            return true;
        };
        let status = resp.status().as_u16();
        // OpenBao returns 200 (active), 429 (standby), 501 (uninitialized), 503 (sealed)
        if status == 200 || status == 429 {
            return false;
        }
        if status == 503 || status == 501 {
            return true;
        }
        resp.json::<serde_json::Value>()
            .await
            .ok()
            .and_then(|v| v.get("sealed").and_then(serde_json::Value::as_bool))
            .unwrap_or(true)
    }

    /// Return true when a auth owner account has completed `/setup` or been hydrated from PG.
    #[must_use]
    pub fn has_configured_owner(&self) -> bool {
        self.owner.read().map(|g| g.is_some()).unwrap_or(false)
    }

    /// Verify a 6-digit `X-TOTP-Code` against the enrolled owner's AEAD-encrypted TOTP secret
    /// advancing `last_totp_step` monotonically (in memory + atomically in PostgreSQL when attached).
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

    /// Async wrapper for [`Self::verify_step_up_code`] that also enforces atomic DB anti-replay.
    pub async fn verify_step_up_code_persisted(&self, code: &str) -> Result<(), String> {
        let offset = self.synthetic_totp_offset_secs.load(Ordering::SeqCst);
        let now_unix = (Utc::now().timestamp() + offset).max(0) as u64;
        let (operator_id, username, secret_enc, prev_step) = {
            let guard = self
                .owner
                .read()
                .map_err(|_| "owner lock poisoned".to_string())?;
            let Some(acct) = guard.as_ref() else {
                return Err(
                    "operator account not yet configured; run /api/v1/auth/setup first".to_string(),
                );
            };
            (
                acct.operator_id,
                acct.username.clone(),
                acct.totp_secret_enc.clone(),
                acct.last_totp_step,
            )
        };
        let new_step = verify_step_up_totp(
            &self.auth_signing_key,
            &secret_enc,
            &username,
            code,
            prev_step,
            now_unix,
        )
        .map_err(|e| e.to_string())?;

        if let Some(db) = &self.db {
            let claimed = db
                .advance_totp_step_atomic(operator_id, new_step)
                .await
                .map_err(|e| e.to_string())?;
            if !claimed {
                return Err("TOTP code already used in this 30s window".to_string());
            }
        }
        let mut guard = self
            .owner
            .write()
            .map_err(|_| "owner lock poisoned".to_string())?;
        if let Some(acct) = guard.as_mut() {
            if new_step <= acct.last_totp_step {
                return Err("TOTP code already used in this 30s window".to_string());
            }
            acct.last_totp_step = new_step;
        }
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
                    needs_totp_repair: false,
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

    /// Validate WebSocket `Origin` header against configured origins or request host (CSWSH guard).
    #[must_use]
    pub fn verify_ws_origin(&self, headers: &HeaderMap) -> bool {
        let Some(origin) = headers.get("origin").and_then(|v| v.to_str().ok()) else {
            return true;
        };
        let norm_origin = origin.trim().trim_end_matches('/');
        if self
            .allowed_origins
            .iter()
            .any(|o| o.eq_ignore_ascii_case(norm_origin))
        {
            return true;
        }
        let expected_host = headers
            .get("x-forwarded-host")
            .and_then(|v| v.to_str().ok())
            .or_else(|| headers.get("host").and_then(|v| v.to_str().ok()))
            .unwrap_or("");
        if !expected_host.is_empty() {
            let origin_host = norm_origin
                .strip_prefix("https://")
                .or_else(|| norm_origin.strip_prefix("http://"))
                .and_then(|rest| rest.split('/').next())
                .unwrap_or("");
            if origin_host.eq_ignore_ascii_case(expected_host) {
                return true;
            }
        }
        false
    }
}

fn extract_client_ip(headers: &HeaderMap, peer: Option<&SocketAddr>, trust_proxy: bool) -> String {
    if trust_proxy
        && let Some(ip) = headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|raw| raw.split(',').next_back())
            .map(str::trim)
            .filter(|s| !s.is_empty())
    {
        return ip.to_string();
    }
    peer.map_or_else(|| "127.0.0.1".to_string(), |a| a.ip().to_string())
}

fn parse_short_user_agent(headers: &HeaderMap) -> String {
    let raw = headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("TrueFill-Web");
    let browser = if raw.contains("Edg/") {
        "Edge"
    } else if raw.contains("Chrome/") {
        "Chrome"
    } else if raw.contains("Firefox/") {
        "Firefox"
    } else if raw.contains("Safari/") {
        "Safari"
    } else {
        "Browser"
    };
    let os = if raw.contains("iPhone") {
        "iPhone"
    } else if raw.contains("iPad") {
        "iPad"
    } else if raw.contains("Macintosh") || raw.contains("Mac OS") {
        "macOS"
    } else if raw.contains("Android") {
        "Android"
    } else if raw.contains("Linux") {
        "Linux"
    } else if raw.contains("Windows") {
        "Windows"
    } else {
        ""
    };
    let out = if os.is_empty() {
        if raw.len() <= 40 && !raw.contains('(') {
            raw.to_string()
        } else {
            browser.to_string()
        }
    } else {
        format!("{browser} · {os}")
    };
    out.chars().take(80).collect()
}

fn csv_escape_formula_safe(raw: &str) -> String {
    let neutralized = if raw.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{raw}")
    } else {
        raw.to_string()
    };
    neutralized.replace('"', "\"\"")
}

/// `GET /api/v1/auth/bootstrap-state` response.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct BootstrapStateResponse {
    /// Whether the singleton owner account has completed `/setup`.
    pub setup_required: bool,
    /// True if OpenBao is currently sealed (login still succeeds!).
    pub vault_sealed: bool,
    /// Relying Party ID for optional Touch ID / WebAuthn passkeys.
    pub webauthn_rp_id: String,
    /// Configured default idle auto-lock minutes.
    pub idle_lock_minutes: u32,
    /// Configured maximum session hours.
    pub max_session_hours: u32,
    /// True when running in production (`APP_ENV=production`).
    pub is_production: bool,
}

/// `POST /api/v1/auth/setup/init` request (Step 1 of Paper `01.2` pairing flow).
#[derive(Debug, Deserialize, ToSchema)]
pub struct SetupInitRequest {
    /// Desired owner username (`3..=64` chars).
    pub username: String,
}

/// `POST /api/v1/auth/setup/init` response (`Cache-Control: no-store`).
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct SetupInitResponse {
    /// Ephemeral single-use setup token (`600 s` TTL).
    pub setup_token: String,
    /// Base32 TOTP secret for manual phone app entry.
    pub totp_base32: String,
    /// Provisioning `otpauth://` URI rendered into scannable QR code.
    pub totp_otpauth_uri: String,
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
    /// Optional max session lifetime in hours (`1..=24`, default `12`).
    #[serde(default = "default_max_hours")]
    pub max_session_hours: u32,
    /// Optional token from `POST /api/v1/auth/setup/init` (2-step QR-verified setup).
    #[serde(default)]
    pub setup_token: Option<String>,
    /// Optional first 6-digit phone code confirming authenticator app pairing.
    #[serde(default)]
    pub totp_code: Option<String>,
}

fn default_idle_mins() -> u32 {
    15
}

fn default_max_hours() -> u32 {
    12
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
    /// Active CSRF double-submit token for the newly issued session.
    pub csrf_token: String,
}

/// `POST /api/v1/auth/login` request.
#[derive(Debug, Deserialize, ToSchema)]
pub struct AuthLoginRequest {
    /// Owner username.
    pub username: String,
    /// Owner password.
    #[schema(value_type = String)]
    pub password: SecretString,
    /// Mandatory 6-digit offline authenticator code once owner is enrolled.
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
    #[schema(value_type = String)]
    pub recovery_code: SecretString,
    /// Optional device label.
    #[serde(default = "default_recovery_device")]
    pub device_label: String,
}

fn default_recovery_device() -> String {
    "Recovery Sign-In".to_string()
}

/// `POST /api/v1/auth/unlock` request (accepts 6-digit phone code OR master password).
#[derive(Debug, Deserialize, ToSchema)]
pub struct UnlockSessionRequest {
    /// Optional master password fallback.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub password: Option<SecretString>,
    /// Optional 6-digit phone authenticator code (primary Paper `01.3` unlock flow).
    #[serde(default)]
    pub totp_code: Option<String>,
}

/// `POST /api/v1/auth/password` request (`X-TOTP-Code`).
#[derive(Debug, Deserialize, ToSchema)]
pub struct ChangePasswordRequest {
    /// Current password.
    #[schema(value_type = String)]
    pub current_password: SecretString,
    /// New strong password (`>= 12` chars).
    #[schema(value_type = String)]
    pub new_password: SecretString,
}

/// `POST /api/v1/auth/totp/rotate/start` optional request body.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct TotpRotateStartRequest {
    /// Current master password (allowed instead of `X-TOTP-Code` when `needs_totp_repair` is true).
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub current_password: Option<SecretString>,
}

/// `POST /api/v1/auth/totp/rotate/start` response (`Cache-Control: no-store`).
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct TotpRotateStartResponse {
    /// Single-use rotation handle (`600 s` TTL).
    pub rotation_token: String,
    /// Fresh Base32 authenticator key.
    pub totp_base32: String,
    /// Fresh `otpauth://` QR provisioning URI.
    pub totp_otpauth_uri: String,
}

/// `POST /api/v1/auth/totp/rotate/finish` request.
#[derive(Debug, Deserialize, ToSchema)]
pub struct TotpRotateFinishRequest {
    /// Token from `/totp/rotate/start`.
    pub rotation_token: String,
    /// First 6-digit code from the newly paired phone authenticator app.
    pub totp_code: String,
}

/// `PUT /api/v1/auth/settings` request.
#[derive(Debug, Deserialize, ToSchema)]
pub struct SecuritySettingsRequest {
    /// Idle auto-lock timeout in minutes (`1..=240`).
    pub idle_lock_minutes: u32,
    /// Maximum interactive session lifetime in hours (`1..=24`).
    pub max_session_hours: u32,
}

/// `GET/PUT /api/v1/ui/preferences` payload (`00.5` colorblind palette).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UiPreferencesDto {
    /// Default cockpit mode (`PAPER` or `LIVE`).
    #[serde(default = "default_ui_mode")]
    pub default_mode: String,
    /// WebSocket conflation interval in ms (`50..=1000`).
    #[serde(default = "default_conflation")]
    pub ws_conflation_ms: i32,
    /// P0 audio siren toggle.
    #[serde(default = "default_true")]
    pub p0_audio_siren_enabled: bool,
    /// Okabe-Ito colorblind-safe high-contrast palette toggle (`00.5`).
    #[serde(default)]
    pub colorblind_palette: bool,
    /// Pinned underlyings list.
    #[serde(default = "default_pinned")]
    pub pinned_underlyings: Vec<String>,
}

fn default_ui_mode() -> String {
    "PAPER".to_string()
}

fn default_conflation() -> i32 {
    150
}

fn default_true() -> bool {
    true
}

fn default_pinned() -> Vec<String> {
    vec![
        "NIFTY".to_string(),
        "BANKNIFTY".to_string(),
        "FINNIFTY".to_string(),
    ]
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
    /// Category filter (`all`, `sign_ins`, `step_up`, `failed_lockouts`, `api_keys`).
    pub category: Option<String>,
    /// Maximum returned rows (`1..=500`, default `100`).
    pub limit: Option<u64>,
}

/// Response body for JSON `GET /api/v1/auth/security-events`.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct SecurityEventsResponse {
    /// Filtered redacted audit events.
    pub events: Vec<serde_json::Value>,
    /// Total counts per filter category (`01.7`).
    pub counts: SecurityEventCountsDto,
}

/// Category count DTO for `01.7`.
#[derive(Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct SecurityEventCountsDto {
    /// All events.
    pub all: i64,
    /// Sign-ins & session lifecycle.
    pub sign_ins: i64,
    /// Step-up 2FA, password, recovery & passkeys.
    pub step_up: i64,
    /// Failed logins, lockouts & reuse revocations.
    pub failed_lockouts: i64,
    /// API key events.
    pub api_keys: i64,
}

impl From<SecurityEventCounts> for SecurityEventCountsDto {
    fn from(c: SecurityEventCounts) -> Self {
        Self {
            all: c.all,
            sign_ins: c.sign_ins,
            step_up: c.step_up,
            failed_lockouts: c.failed_lockouts,
            api_keys: c.api_keys,
        }
    }
}

/// Mount ALL `/api/v1/auth/*`, `/api/v1/ui/preferences`, `/ws/v1/auth/session-events` & read probes.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthGatewayState: axum::extract::FromRef<S>,
{
    router_main_supplement::<S>()
        .routes(routes!(auth_login))
        .routes(routes!(auth_logout))
        .routes(routes!(auth_me))
}

/// Mount all non-login/logout/me auth routes (kept for composability with legacy routers).
pub fn router_main_supplement<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthGatewayState: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(auth_bootstrap_state))
        .routes(routes!(auth_setup_init))
        .routes(routes!(auth_setup))
        .routes(routes!(auth_refresh))
        .routes(routes!(auth_recovery_login))
        .routes(routes!(auth_passkey_login_start))
        .routes(routes!(auth_passkey_login_finish))
        .routes(routes!(auth_passkey_unlock_start))
        .routes(routes!(auth_passkey_unlock_finish))
        .routes(routes!(auth_verify_forward))
        .routes(routes!(auth_lock))
        .routes(routes!(auth_unlock))
        .routes(routes!(auth_list_sessions))
        .routes(routes!(auth_revoke_session))
        .routes(routes!(auth_remote_lock_session))
        .routes(routes!(auth_revoke_other_sessions))
        .routes(routes!(auth_change_password))
        .routes(routes!(auth_totp_rotate_start))
        .routes(routes!(auth_totp_rotate_finish))
        .routes(routes!(auth_regenerate_recovery_codes))
        .routes(routes!(auth_list_passkeys))
        .routes(routes!(auth_delete_passkey))
        .routes(routes!(auth_passkey_register_start))
        .routes(routes!(auth_passkey_register_finish))
        .routes(routes!(auth_list_api_keys, auth_create_api_key))
        .routes(routes!(auth_revoke_api_key))
        .routes(routes!(auth_update_settings))
        .routes(routes!(auth_get_ui_preferences, auth_put_ui_preferences))
        .routes(routes!(auth_list_security_events))
        .routes(routes!(auth_session_events_ws))
        .routes(routes!(auth_portfolio_summary_probe))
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
    if let Ok(csrf_hv) = HeaderValue::from_str(&bundle.csrf_token) {
        resp.headers_mut().insert("x-csrf-token", csrf_hv);
    }
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

fn lockout_429_response(retry_after_secs: u64, failed_attempts: u32) -> Response {
    let mut resp = ErrorBody::new(
        StatusCode::TOO_MANY_REQUESTS,
        "ERR_LOGIN_LOCKED",
        format!(
            "Too many failed sign-in attempts ({failed_attempts}); retry in {retry_after_secs}s."
        ),
        None,
    )
    .into_response();
    if let Ok(hv) = HeaderValue::from_str(&retry_after_secs.to_string()) {
        resp.headers_mut().insert(header::RETRY_AFTER, hv);
    }
    resp
}

async fn require_totp_header_persisted(
    state: &AuthGatewayState,
    headers: &HeaderMap,
    ip: &str,
    action_label: &str,
) -> Result<(), Response> {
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
    if let Err(m) = state.verify_step_up_code_persisted(code).await {
        let op_id = state
            .owner
            .read()
            .ok()
            .and_then(|g| g.as_ref().map(|o| o.operator_id));
        state
            .sessions
            .record_event_persisted(AuthSecurityAudit {
                event_type: "STEP_UP_TOTP_FAILED".to_string(),
                operator_id: op_id,
                ip_addr: ip.to_string(),
                detail_redacted: format!("action={action_label}"),
                created_at: Utc::now(),
            })
            .await;
        return Err(
            ErrorBody::new(StatusCode::FORBIDDEN, "ERR_TOTP_INVALID", m, None).into_response(),
        );
    }
    let op_id = state
        .owner
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(|o| o.operator_id));
    state
        .sessions
        .record_event_persisted(AuthSecurityAudit {
            event_type: "STEP_UP_TOTP_OK".to_string(),
            operator_id: op_id,
            ip_addr: ip.to_string(),
            detail_redacted: format!("action={action_label}"),
            created_at: Utc::now(),
        })
        .await;
    Ok(())
}

/// `GET /api/v1/auth/bootstrap-state` (public)
#[utoipa::path(
    get,
    path = "/api/v1/auth/bootstrap-state",
    tag = "Auth",
    responses((status = 200, description = "First-run setup & sealed-vault status", body = BootstrapStateResponse))
)]
pub async fn auth_bootstrap_state(State(state): State<AuthGatewayState>) -> Response {
    let (setup_required, idle_mins, max_hours) = state
        .owner
        .read()
        .ok()
        .and_then(|g| {
            g.as_ref()
                .map(|o| (false, o.idle_lock_minutes, o.max_session_hours))
        })
        .unwrap_or((true, 15, 12));
    let vault_sealed = state.is_vault_sealed().await;
    Json(BootstrapStateResponse {
        setup_required,
        vault_sealed,
        webauthn_rp_id: state.rp_id.clone(),
        idle_lock_minutes: idle_mins,
        max_session_hours: max_hours,
        is_production: state.is_production,
    })
    .into_response()
}

/// `POST /api/v1/auth/setup/init` (public once; generates ephemeral QR + manual key for `01.2`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/setup/init",
    tag = "Auth",
    request_body = SetupInitRequest,
    responses(
        (status = 200, description = "Ephemeral authenticator QR provisioning URI", body = SetupInitResponse),
        (status = 403, description = "Owner already exists (RACE-31 singleton)")
    )
)]
pub async fn auth_setup_init(
    State(state): State<AuthGatewayState>,
    Json(req): Json<SetupInitRequest>,
) -> Response {
    if state.has_enrolled_owner() {
        return ErrorBody::new(
            StatusCode::FORBIDDEN,
            "ERR_OWNER_ALREADY_EXISTS",
            "Singleton operator account already configured (RACE-31).",
            None,
        )
        .into_response();
    }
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
    let setup_token = Uuid::now_v7().to_string();
    let expires_at = Utc::now() + chrono::Duration::seconds(600);
    if let Ok(mut pending) = state.pending_setups.write() {
        pending.retain(|_, v| v.expires_at > Utc::now());
        pending.insert(
            setup_token.clone(),
            PendingTotpSecret {
                secret_enc: enc_totp,
                expires_at,
            },
        );
    }
    let mut resp = Json(SetupInitResponse {
        setup_token,
        totp_base32: b32_totp.expose().to_string(),
        totp_otpauth_uri: uri_totp.expose().to_string(),
    })
    .into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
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
pub async fn auth_setup(
    State(state): State<AuthGatewayState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    Json(req): Json<OwnerSetupRequest>,
) -> Response {
    let ip = extract_client_ip(
        &headers,
        peer.as_ref().map(|Extension(ConnectInfo(a))| a),
        state.trust_proxy_headers,
    );
    let ua = parse_short_user_agent(&headers);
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
    if state.has_enrolled_owner() {
        return ErrorBody::new(
            StatusCode::FORBIDDEN,
            "ERR_OWNER_ALREADY_EXISTS",
            "Singleton operator account already configured (RACE-31).",
            None,
        )
        .into_response();
    }

    let now = Utc::now();
    let (enc_totp, b32_totp_str, uri_totp_str, initial_step) =
        if let Some(tok) = req.setup_token.as_deref().filter(|s| !s.trim().is_empty()) {
            let pending = state
                .pending_setups
                .write()
                .ok()
                .and_then(|mut m| m.remove(tok.trim()));
            let Some(p) = pending.filter(|p| p.expires_at > now) else {
                return ErrorBody::new(
                    StatusCode::BAD_REQUEST,
                    "ERR_SETUP_TOKEN_INVALID",
                    "Setup pairing session expired. Please generate a new QR code.",
                    None,
                )
                .into_response();
            };
            let code = req.totp_code.as_deref().unwrap_or("").trim();
            let step = match verify_step_up_totp(
                &state.auth_signing_key,
                &p.secret_enc,
                &username,
                code,
                0,
                now.timestamp().max(0) as u64,
            ) {
                Ok(s) => s,
                Err(e) => {
                    // Put pending secret back so the user can retry the 6-digit code
                    if let Ok(mut m) = state.pending_setups.write() {
                        m.insert(tok.trim().to_string(), p);
                    }
                    return ErrorBody::new(
                        StatusCode::BAD_REQUEST,
                        "ERR_TOTP_INVALID",
                        format!("Invalid 6-digit code from authenticator app: {e}"),
                        None,
                    )
                    .into_response();
                }
            };
            (p.secret_enc, String::new(), String::new(), step)
        } else {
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
            let enc = match encrypt_totp_secret(&state.auth_signing_key, &raw_totp) {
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
            (
                enc,
                b32_totp.expose().to_string(),
                uri_totp.expose().to_string(),
                0,
            )
        };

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
    let idle_lock_minutes = req.idle_lock_minutes.clamp(1, 240);
    let max_session_hours = req.max_session_hours.clamp(1, 24);
    let db_acct = DbOperatorAccount {
        operator_id,
        username: username.clone(),
        password_phc: phc.clone(),
        totp_secret_enc: enc_totp.clone(),
        totp_enabled: true,
        last_totp_step: initial_step,
        needs_totp_repair: false,
        idle_lock_minutes,
        max_session_hours,
        failed_login_count: 0,
        locked_until: None,
    };

    if let Some(db) = &state.db
        && let Err(e) = db.insert_singleton_owner(&db_acct, &rec_rows).await
    {
        let status = match e {
            app_core::AppError::Forbidden(_) => StatusCode::FORBIDDEN,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        return ErrorBody::new(status, "ERR_OWNER_ALREADY_EXISTS", e.to_string(), None)
            .into_response();
    }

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
            last_totp_step: initial_step,
            needs_totp_repair: false,
            idle_lock_minutes,
            max_session_hours,
            recovery_codes: rec_rows,
        });
    }
    state.lockout.hydrate_account_state(operator_id, 0, None);

    let bundle = match state
        .sessions
        .issue_session_persisted(
            operator_id,
            &username,
            "Initial Setup Browser",
            &ua,
            &ip,
            "setup_onboarding",
            now,
        )
        .await
    {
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

    state
        .sessions
        .record_event_persisted(AuthSecurityAudit {
            event_type: "OWNER_SETUP_COMPLETED".to_string(),
            operator_id: Some(operator_id),
            ip_addr: ip,
            detail_redacted: format!("username={username} recovery_codes=10"),
            created_at: now,
        })
        .await;

    let resp = (
        StatusCode::CREATED,
        Json(OwnerSetupResponse {
            operator_id,
            username,
            totp_base32: b32_totp_str,
            totp_otpauth_uri: uri_totp_str,
            recovery_codes: plain_codes.iter().map(|s| s.expose().to_string()).collect(),
            csrf_token: bundle.csrf_token.clone(),
        }),
    )
        .into_response();
    attach_session_cookies(&state.sessions, &bundle, resp)
}

/// `POST /api/v1/auth/login` (public; Vault-independent, mandatory TOTP, progressive lockout `429`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    tag = "Auth",
    request_body = AuthLoginRequest,
    responses(
        (status = 200, description = "Rotating dual-cookie session issued"),
        (status = 401, description = "Invalid credentials"),
        (status = 428, description = "First-time setup required"),
        (status = 429, description = "Progressive brute-force lockout active")
    )
)]
pub async fn auth_login(
    State(state): State<AuthGatewayState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    Json(req): Json<AuthLoginRequest>,
) -> Response {
    let now = Utc::now();
    let ip = extract_client_ip(
        &headers,
        peer.as_ref().map(|Extension(ConnectInfo(a))| a),
        state.trust_proxy_headers,
    );
    let ua = parse_short_user_agent(&headers);

    if let Ok(LockoutDecision::Locked {
        retry_after_secs,
        failed_attempts,
    }) = state.lockout.check_async(&ip, now).await
    {
        return lockout_429_response(retry_after_secs, failed_attempts);
    }

    let snapshot = state.owner.read().ok().and_then(|g| g.clone());
    let Some(acct) = snapshot else {
        // Non-production scaffold compatibility path when no auth owner has completed /setup yet.
        if !state.is_production
            && req.totp_code.as_deref().is_none_or(|s| s.trim().is_empty())
            && let Some((legacy_auth, _)) = &state.legacy_auth
        {
            match legacy_auth.login(&req.username, req.password.expose()) {
                Ok((legacy_tok, principal)) => {
                    let _ = state.lockout.reset(Some(&ip)).await;
                    let secure = if state.is_production { "; Secure" } else { "" };
                    let cookie = format!(
                        "{}={legacy_tok}; Path=/; HttpOnly; SameSite=Strict; Max-Age=86400{secure}",
                        app_auth::SESSION_COOKIE_NAME
                    );
                    let mut resp = Json(serde_json::json!({
                        "authenticated": true,
                        "subject": principal.subject,
                        "username": principal.subject,
                        "method": principal.method,
                        "vault_sealed": state.is_vault_sealed().await,
                    }))
                    .into_response();
                    if let Ok(hv) = HeaderValue::from_str(&cookie) {
                        resp.headers_mut().append(header::SET_COOKIE, hv);
                    }
                    resp.headers_mut()
                        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                    return resp;
                }
                Err(_) => {
                    let decision = state.lockout.record_failure(&ip, now).await;
                    if let Ok(LockoutDecision::Locked {
                        retry_after_secs,
                        failed_attempts,
                    }) = decision
                    {
                        return lockout_429_response(retry_after_secs, failed_attempts);
                    }
                    return ErrorBody::new(
                        StatusCode::UNAUTHORIZED,
                        "ERR_INVALID_CREDENTIALS",
                        "Invalid username or password.",
                        None,
                    )
                    .into_response();
                }
            }
        }
        return ErrorBody::new(
            StatusCode::PRECONDITION_REQUIRED,
            "ERR_SETUP_REQUIRED",
            "Complete first-time operator setup before signing in.",
            None,
        )
        .into_response();
    };

    // Timing-safe check: always execute Argon2id verification even when username mismatches.
    let user_matches = acct.username == req.username.trim();
    let hash_to_check = if user_matches {
        acct.password_phc.clone()
    } else {
        state
            .dummy_phc
            .read()
            .ok()
            .and_then(|g| g.clone())
            .unwrap_or_else(|| acct.password_phc.clone())
    };
    let pass_verified = verify_password_blocking(req.password, hash_to_check)
        .await
        .unwrap_or(false);
    let pass_ok = user_matches && pass_verified;

    let code_trimmed = req.totp_code.as_deref().unwrap_or("").trim();
    let totp_ok = if pass_ok && !code_trimmed.is_empty() {
        state
            .verify_step_up_code_persisted(code_trimmed)
            .await
            .is_ok()
    } else {
        false
    };

    if !(pass_ok && totp_ok) {
        let reason = if !pass_ok {
            "bad_credentials"
        } else if code_trimmed.is_empty() {
            "missing_totp"
        } else {
            "invalid_totp"
        };
        let decision = state.lockout.record_failure(&ip, now).await;
        state
            .sessions
            .record_event_persisted(AuthSecurityAudit {
                event_type: "FAILED_LOGIN".to_string(),
                operator_id: Some(acct.operator_id),
                ip_addr: ip.clone(),
                detail_redacted: format!("reason={reason}"),
                created_at: now,
            })
            .await;
        if let Ok(LockoutDecision::Locked {
            retry_after_secs,
            failed_attempts,
        }) = decision
        {
            state
                .sessions
                .record_event_persisted(AuthSecurityAudit {
                    event_type: "LOGIN_LOCKOUT_TRIGGERED".to_string(),
                    operator_id: Some(acct.operator_id),
                    ip_addr: ip,
                    detail_redacted: format!(
                        "failed_attempts={failed_attempts} retry_after_secs={retry_after_secs}"
                    ),
                    created_at: now,
                })
                .await;
            return lockout_429_response(retry_after_secs, failed_attempts);
        }
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_INVALID_CREDENTIALS",
            if reason == "missing_totp" {
                "Enter the 6-digit code from your phone authenticator app."
            } else {
                "Invalid username, password, or authenticator code."
            },
            None,
        )
        .into_response();
    }

    let _ = state.lockout.reset(Some(&ip)).await;
    let bundle = match state
        .sessions
        .issue_session_persisted(
            acct.operator_id,
            &acct.username,
            &req.device_label,
            &ua,
            &ip,
            "password_totp",
            now,
        )
        .await
    {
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
    state
        .sessions
        .record_event_persisted(AuthSecurityAudit {
            event_type: "SIGN_IN_PASSWORD_TOTP".to_string(),
            operator_id: Some(acct.operator_id),
            ip_addr: ip,
            detail_redacted: format!("device={} ua={ua}", req.device_label),
            created_at: now,
        })
        .await;
    state.broadcast_session_event(SessionWsEvent {
        event_type: "SESSION_ISSUED".to_string(),
        session_id: Some(bundle.session_id),
        family_id: Some(bundle.family_id),
        is_locked: Some(false),
        ts: now,
    });

    let vault_sealed = state.is_vault_sealed().await;
    let body = Json(serde_json::json!({
        "authenticated": true,
        "operator_id": acct.operator_id,
        "subject": acct.username,
        "username": acct.username,
        "method": "password_totp",
        "session_id": bundle.session_id,
        "csrf_token": bundle.csrf_token,
        "vault_sealed": vault_sealed,
        "needs_totp_repair": acct.needs_totp_repair,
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
pub async fn auth_refresh(
    State(state): State<AuthGatewayState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
) -> Response {
    let ip = extract_client_ip(
        &headers,
        peer.as_ref().map(|Extension(ConnectInfo(a))| a),
        state.trust_proxy_headers,
    );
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
        .rotate_refresh(&refresh_tok, &ip, Utc::now())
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
            state.broadcast_session_event(SessionWsEvent {
                event_type: "FAMILY_REVOKED".to_string(),
                session_id: None,
                family_id: Some(family_id),
                is_locked: None,
                ts: Utc::now(),
            });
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

/// `POST /api/v1/auth/recovery-login` (single-use recovery code login + sets `needs_totp_repair`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/recovery-login",
    tag = "Auth",
    request_body = RecoveryLoginRequest,
    responses(
        (status = 200, description = "Authenticated with single-use recovery code"),
        (status = 429, description = "Progressive brute-force lockout active")
    )
)]
pub async fn auth_recovery_login(
    State(state): State<AuthGatewayState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    Json(req): Json<RecoveryLoginRequest>,
) -> Response {
    let now = Utc::now();
    let ip = extract_client_ip(
        &headers,
        peer.as_ref().map(|Extension(ConnectInfo(a))| a),
        state.trust_proxy_headers,
    );
    let ua = parse_short_user_agent(&headers);

    if let Ok(LockoutDecision::Locked {
        retry_after_secs,
        failed_attempts,
    }) = state.lockout.check_async(&ip, now).await
    {
        return lockout_429_response(retry_after_secs, failed_attempts);
    }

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
        let decision = state.lockout.record_failure(&ip, now).await;
        state
            .sessions
            .record_event_persisted(AuthSecurityAudit {
                event_type: "FAILED_RECOVERY_LOGIN".to_string(),
                operator_id: Some(acct.operator_id),
                ip_addr: ip.clone(),
                detail_redacted: "reason=bad_password".to_string(),
                created_at: now,
            })
            .await;
        if let Ok(LockoutDecision::Locked {
            retry_after_secs,
            failed_attempts,
        }) = decision
        {
            return lockout_429_response(retry_after_secs, failed_attempts);
        }
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_INVALID_CREDENTIALS",
            "Invalid credentials.",
            None,
        )
        .into_response();
    }
    let code_id = match consume_recovery_code(req.recovery_code, acct.recovery_codes.clone()).await
    {
        Ok(id) => id,
        Err(e) => {
            let decision = state.lockout.record_failure(&ip, now).await;
            state
                .sessions
                .record_event_persisted(AuthSecurityAudit {
                    event_type: "FAILED_RECOVERY_LOGIN".to_string(),
                    operator_id: Some(acct.operator_id),
                    ip_addr: ip,
                    detail_redacted: "reason=invalid_or_used_code".to_string(),
                    created_at: now,
                })
                .await;
            if let Ok(LockoutDecision::Locked {
                retry_after_secs,
                failed_attempts,
            }) = decision
            {
                return lockout_429_response(retry_after_secs, failed_attempts);
            }
            return ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_RECOVERY_INVALID",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };

    if let Some(db) = &state.db {
        let claimed = db
            .mark_recovery_code_used_atomic(code_id, now)
            .await
            .unwrap_or(false);
        if !claimed {
            return ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_RECOVERY_INVALID",
                "Recovery code already consumed.",
                None,
            )
            .into_response();
        }
        let _ = db.set_needs_totp_repair(acct.operator_id, true).await;
    }

    let remaining = if let Ok(mut guard) = state.owner.write()
        && let Some(owner) = guard.as_mut()
    {
        if let Some(row) = owner
            .recovery_codes
            .iter_mut()
            .find(|r| r.code_id == code_id)
        {
            row.used_at = Some(now);
        }
        owner.needs_totp_repair = true;
        owner
            .recovery_codes
            .iter()
            .filter(|r| r.used_at.is_none())
            .count()
    } else {
        0
    };

    let _ = state.lockout.reset(Some(&ip)).await;
    let bundle = match state
        .sessions
        .issue_session_persisted(
            acct.operator_id,
            &acct.username,
            &req.device_label,
            &ua,
            &ip,
            "recovery_code",
            now,
        )
        .await
    {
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
    state
        .sessions
        .record_event_persisted(AuthSecurityAudit {
            event_type: "SIGN_IN_RECOVERY".to_string(),
            operator_id: Some(acct.operator_id),
            ip_addr: ip,
            detail_redacted: format!("recovery_codes_remaining={remaining}"),
            created_at: now,
        })
        .await;
    let resp = Json(serde_json::json!({
        "authenticated": true,
        "recovery_code_consumed": code_id,
        "recovery_codes_remaining": remaining,
        "needs_totp_repair": true,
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
pub async fn auth_passkey_login_start(State(state): State<AuthGatewayState>) -> Response {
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
pub async fn auth_passkey_login_finish(
    State(state): State<AuthGatewayState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    Json(req): Json<FinishAuthenticationRequest>,
) -> Response {
    let now = Utc::now();
    let ip = extract_client_ip(
        &headers,
        peer.as_ref().map(|Extension(ConnectInfo(a))| a),
        state.trust_proxy_headers,
    );
    let ua = parse_short_user_agent(&headers);

    if let Ok(LockoutDecision::Locked {
        retry_after_secs,
        failed_attempts,
    }) = state.lockout.check_async(&ip, now).await
    {
        return lockout_429_response(retry_after_secs, failed_attempts);
    }

    let op_id = match state.webauthn.finish_authentication(&req, now).await {
        Ok(id) => id,
        Err(e) => {
            let _ = state.lockout.record_failure(&ip, now).await;
            state
                .sessions
                .record_event_persisted(AuthSecurityAudit {
                    event_type: "FAILED_PASSKEY_LOGIN".to_string(),
                    operator_id: None,
                    ip_addr: ip,
                    detail_redacted: "reason=passkey_verify_failed".to_string(),
                    created_at: now,
                })
                .await;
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
    let _ = state.lockout.reset(Some(&ip)).await;
    let bundle = match state
        .sessions
        .issue_session_persisted(
            op_id,
            &username,
            "Touch ID Passkey",
            &ua,
            &ip,
            "passkey",
            now,
        )
        .await
    {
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
    state
        .sessions
        .record_event_persisted(AuthSecurityAudit {
            event_type: "SIGN_IN_PASSKEY".to_string(),
            operator_id: Some(op_id),
            ip_addr: ip,
            detail_redacted: format!("ua={ua}"),
            created_at: now,
        })
        .await;
    state.broadcast_session_event(SessionWsEvent {
        event_type: "SESSION_ISSUED".to_string(),
        session_id: Some(bundle.session_id),
        family_id: Some(bundle.family_id),
        is_locked: Some(false),
        ts: now,
    });
    let resp = Json(serde_json::json!({
        "authenticated": true,
        "method": "passkey",
        "username": username,
        "subject": username,
        "session_id": bundle.session_id,
        "csrf_token": bundle.csrf_token,
    }))
    .into_response();
    attach_session_cookies(&state.sessions, &bundle, resp)
}

/// `POST /api/v1/auth/passkey/unlock/start` (allowed while idle-locked)
#[utoipa::path(
    post,
    path = "/api/v1/auth/passkey/unlock/start",
    tag = "Auth",
    responses((status = 200, description = "120s single-use passkey unlock challenge"))
)]
pub async fn auth_passkey_unlock_start(State(state): State<AuthGatewayState>) -> Response {
    match state.webauthn.start_authentication(Utc::now()).await {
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

/// `POST /api/v1/auth/passkey/unlock/finish` (allowed while idle-locked)
#[utoipa::path(
    post,
    path = "/api/v1/auth/passkey/unlock/finish",
    tag = "Auth",
    request_body = serde_json::Value,
    responses((status = 200, description = "Idle-locked session unlocked via Touch ID / Passkey"))
)]
pub async fn auth_passkey_unlock_finish(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    Json(req): Json<FinishAuthenticationRequest>,
) -> Response {
    let now = Utc::now();
    let ip = extract_client_ip(
        &headers,
        peer.as_ref().map(|Extension(ConnectInfo(a))| a),
        state.trust_proxy_headers,
    );
    let Some(Extension(auth_op)) = op else {
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_UNAUTHORIZED",
            "Active session required.",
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
    let verified_op_id = match state.webauthn.finish_authentication(&req, now).await {
        Ok(id) => id,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_PASSKEY_UNLOCK",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    if verified_op_id != auth_op.operator_id {
        return ErrorBody::new(
            StatusCode::FORBIDDEN,
            "ERR_OPERATOR_MISMATCH",
            "Passkey does not belong to the active session operator.",
            None,
        )
        .into_response();
    }
    if let Err(e) = state.sessions.unlock_session_persisted(sid, now).await {
        return ErrorBody::new(StatusCode::BAD_REQUEST, "ERR_UNLOCK", e.to_string(), None)
            .into_response();
    }
    let _ = state.lockout.reset(Some(&ip)).await;
    state
        .sessions
        .record_event_persisted(AuthSecurityAudit {
            event_type: "SESSION_UNLOCKED".to_string(),
            operator_id: Some(auth_op.operator_id),
            ip_addr: ip,
            detail_redacted: format!("session_id={sid} method=passkey"),
            created_at: now,
        })
        .await;
    state.broadcast_session_event(SessionWsEvent {
        event_type: "SESSION_UNLOCKED".to_string(),
        session_id: Some(sid),
        family_id: None,
        is_locked: Some(false),
        ts: now,
    });
    Json(serde_json::json!({ "session_id": sid, "is_locked": false })).into_response()
}

/// `GET /api/v1/auth/verify-forward` (Caddy internal `forward_auth`: returns `200`/`401`/`403`/`423` + `X-TrueFill-Operator`)
#[utoipa::path(
    get,
    path = "/api/v1/auth/verify-forward",
    tag = "Auth",
    responses(
        (status = 200, description = "Valid operator session or scoped read key for Caddy forward_auth"),
        (status = 401, description = "Unauthenticated"),
        (status = 403, description = "Read-only API key forbidden on mutation/Grafana/Studio"),
        (status = 423, description = "Session is idle-locked")
    )
)]
pub async fn auth_verify_forward(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
) -> Response {
    let now = Utc::now();
    let forwarded_uri = headers
        .get("x-forwarded-uri")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.split('?').next().unwrap_or(s))
        .unwrap_or("/");
    let forwarded_method = headers
        .get("x-forwarded-method")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("GET");
    let is_mutation = !matches!(forwarded_method, "GET" | "HEAD" | "OPTIONS");

    if let Some(tok) = extract_cookie(&headers, ACCESS_COOKIE_NAME)
        && let Ok((claims, is_locked)) = state.sessions.verify_access(&tok, now).await
    {
        if is_locked && !is_allowed_while_locked(forwarded_uri) {
            return ErrorBody::new(
                StatusCode::LOCKED,
                "ERR_SESSION_LOCKED",
                "Session is idle-locked; unlock to resume or use Emergency Stop.",
                None,
            )
            .into_response();
        }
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
    let x_api_scoped = headers
        .get("x-api-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|t| t.starts_with(app_auth::api_keys::API_KEY_PREFIX));

    if let Some(tok) = bearer
        .filter(|t| t.starts_with(app_auth::api_keys::API_KEY_PREFIX))
        .or(x_api_scoped)
    {
        if is_mutation
            || forwarded_uri.starts_with("/grafana")
            || forwarded_uri.starts_with("/studio-api")
        {
            return ErrorBody::new(
                StatusCode::FORBIDDEN,
                "ERR_API_KEY_FORBIDDEN",
                "Read-only API keys cannot access mutating routes, Grafana, or Studio.",
                None,
            )
            .into_response();
        }
        let required_scope = required_read_scope_for_path(forwarded_uri);
        return match state.api_keys.verify_bearer_key(tok, required_scope, now) {
            Ok(_) => {
                // Intentionally omit X-TrueFill-Operator so API keys can never impersonate Grafana SSO.
                StatusCode::OK.into_response()
            }
            Err(app_core::AppError::Forbidden(msg)) => {
                ErrorBody::new(StatusCode::FORBIDDEN, "ERR_API_KEY_SCOPE", msg, None)
                    .into_response()
            }
            Err(_) => ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_API_KEY_INVALID",
                "Invalid, expired, or revoked API key.",
                None,
            )
            .into_response(),
        };
    }

    if let Some((legacy_auth, rev_cache)) = &state.legacy_auth {
        if let Some(cookie_tok) = extract_cookie(&headers, app_auth::SESSION_COOKIE_NAME) {
            let rev_key = app_auth::revoked_session_cache_key(&cookie_tok);
            let is_revoked = matches!(rev_cache.get_raw(&rev_key).await, Ok(Some(_)));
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
        "Valid session cookie or scoped read-only API key required.",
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
pub async fn auth_logout(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
) -> Response {
    let now = Utc::now();
    let mut is_legacy_logout = false;
    if let Some(Extension(auth_op)) = op
        && let Some(sid) = auth_op.session_id
    {
        let _ = state.sessions.revoke_session(sid, "LOGOUT", now).await;
        state
            .sessions
            .record_event_persisted(AuthSecurityAudit {
                event_type: "SESSION_REVOKED".to_string(),
                operator_id: Some(auth_op.operator_id),
                ip_addr: "127.0.0.1".to_string(),
                detail_redacted: format!("session_id={sid} reason=LOGOUT"),
                created_at: now,
            })
            .await;
        state.broadcast_session_event(SessionWsEvent {
            event_type: "SESSION_REVOKED".to_string(),
            session_id: Some(sid),
            family_id: None,
            is_locked: None,
            ts: now,
        });
    } else if let Some((_, rev_cache)) = &state.legacy_auth
        && let Some(tok) = app_auth::extract_session_token(&headers)
    {
        is_legacy_logout = true;
        let _ = rev_cache
            .set_raw(&app_auth::revoked_session_cache_key(&tok), "1", 86_400)
            .await;
    }

    let status = if is_legacy_logout {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::OK
    };
    let mut resp = if is_legacy_logout {
        status.into_response()
    } else {
        Json(serde_json::json!({ "logged_out": true })).into_response()
    };
    for clear in state.sessions.format_clear_cookie_headers() {
        if let Ok(hv) = HeaderValue::from_str(&clear) {
            resp.headers_mut().append(header::SET_COOKIE, hv);
        }
    }
    let secure = if state.is_production { "; Secure" } else { "" };
    if let Ok(hv) = HeaderValue::from_str(&format!(
        "{}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0{secure}",
        app_auth::SESSION_COOKIE_NAME
    )) {
        resp.headers_mut().append(header::SET_COOKIE, hv);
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
pub async fn auth_lock(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
) -> Response {
    let now = Utc::now();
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
    match state.sessions.lock_session_persisted(sid, now).await {
        Ok(()) => {
            state
                .sessions
                .record_event_persisted(AuthSecurityAudit {
                    event_type: "SESSION_LOCKED".to_string(),
                    operator_id: Some(auth_op.operator_id),
                    ip_addr: extract_client_ip(&headers, None, state.trust_proxy_headers),
                    detail_redacted: format!("session_id={sid}"),
                    created_at: now,
                })
                .await;
            state.broadcast_session_event(SessionWsEvent {
                event_type: "SESSION_LOCKED".to_string(),
                session_id: Some(sid),
                family_id: None,
                is_locked: Some(true),
                ts: now,
            });
            Json(serde_json::json!({ "session_id": sid, "is_locked": true })).into_response()
        }
        Err(e) => ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_LOCK_SESSION",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `POST /api/v1/auth/unlock` (accepts 6-digit phone code OR master password; lockout enforced)
#[utoipa::path(
    post,
    path = "/api/v1/auth/unlock",
    tag = "Auth",
    request_body = UnlockSessionRequest,
    responses(
        (status = 200, description = "Session unlocked"),
        (status = 429, description = "Progressive brute-force lockout active")
    )
)]
pub async fn auth_unlock(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    Json(req): Json<UnlockSessionRequest>,
) -> Response {
    let now = Utc::now();
    let ip = extract_client_ip(
        &headers,
        peer.as_ref().map(|Extension(ConnectInfo(a))| a),
        state.trust_proxy_headers,
    );
    if let Ok(LockoutDecision::Locked {
        retry_after_secs,
        failed_attempts,
    }) = state.lockout.check_async(&ip, now).await
    {
        return lockout_429_response(retry_after_secs, failed_attempts);
    }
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

    let (ok, method) = if let Some(code) = req.totp_code.as_deref().filter(|s| !s.trim().is_empty())
    {
        (
            state.verify_step_up_code_persisted(code).await.is_ok(),
            "totp",
        )
    } else if let Some(pw) = req.password {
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
        (
            verify_password_blocking(pw, phc).await.unwrap_or(false),
            "password",
        )
    } else {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_UNLOCK_REQUIRED",
            "Provide either a 6-digit phone code or your master password.",
            None,
        )
        .into_response();
    };

    if !ok {
        let decision = state.lockout.record_failure(&ip, now).await;
        state
            .sessions
            .record_event_persisted(AuthSecurityAudit {
                event_type: "FAILED_UNLOCK".to_string(),
                operator_id: Some(auth_op.operator_id),
                ip_addr: ip,
                detail_redacted: format!("session_id={sid} method={method}"),
                created_at: now,
            })
            .await;
        if let Ok(LockoutDecision::Locked {
            retry_after_secs,
            failed_attempts,
        }) = decision
        {
            return lockout_429_response(retry_after_secs, failed_attempts);
        }
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_UNLOCK_FAILED",
            "Invalid authenticator code or password.",
            None,
        )
        .into_response();
    }

    let _ = state.lockout.reset(Some(&ip)).await;
    match state.sessions.unlock_session_persisted(sid, now).await {
        Ok(()) => {
            state
                .sessions
                .record_event_persisted(AuthSecurityAudit {
                    event_type: "SESSION_UNLOCKED".to_string(),
                    operator_id: Some(auth_op.operator_id),
                    ip_addr: ip,
                    detail_redacted: format!("session_id={sid} method={method}"),
                    created_at: now,
                })
                .await;
            state.broadcast_session_event(SessionWsEvent {
                event_type: "SESSION_UNLOCKED".to_string(),
                session_id: Some(sid),
                family_id: None,
                is_locked: Some(false),
                ts: now,
            });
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
    responses((status = 200, description = "Authenticated operator profile and security summary"))
)]
pub async fn auth_me(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    legacy_principal: Option<Extension<app_auth::AuthPrincipal>>,
    headers: HeaderMap,
) -> Response {
    let (operator_id, username, session_id, is_locked, method) = match (op, legacy_principal) {
        (Some(Extension(auth_op)), _) => (
            auth_op.operator_id,
            auth_op.username,
            auth_op.session_id,
            auth_op.is_locked,
            if auth_op.is_interactive_session {
                "auth_session".to_string()
            } else {
                "scoped_api_key".to_string()
            },
        ),
        (None, Some(Extension(lp))) => (Uuid::nil(), lp.subject, None, false, lp.method),
        (None, None) => {
            return ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_UNAUTHORIZED",
                "Not signed in.",
                None,
            )
            .into_response();
        }
    };
    let (idle_mins, max_hours, needs_totp_repair, rec_remaining) = state
        .owner
        .read()
        .ok()
        .and_then(|g| {
            g.as_ref().map(|o| {
                let rem = o
                    .recovery_codes
                    .iter()
                    .filter(|r| r.used_at.is_none())
                    .count();
                (
                    o.idle_lock_minutes,
                    o.max_session_hours,
                    o.needs_totp_repair,
                    rem,
                )
            })
        })
        .unwrap_or((15, 12, false, 0));
    let passkeys: Vec<PasskeySummary> = state.webauthn.list_passkeys().unwrap_or_default();
    let active_sessions_count = state
        .sessions
        .list_active_sessions(session_id, Utc::now())
        .map(|v| v.len())
        .unwrap_or(0);
    let stats = if let Some(db) = &state.db {
        db.seven_day_failure_stats().await.unwrap_or_default()
    } else {
        let evs = state.sessions.security_events().unwrap_or_default();
        let cutoff = Utc::now() - chrono::Duration::days(7);
        app_auth::pg_store::SevenDayAuthStats {
            failed_logins_7d: evs
                .iter()
                .filter(|e| e.created_at >= cutoff && e.event_type.starts_with("FAILED_"))
                .count() as i64,
            lockouts_7d: evs
                .iter()
                .filter(|e| e.created_at >= cutoff && e.event_type == "LOGIN_LOCKOUT_TRIGGERED")
                .count() as i64,
        }
    };
    let vault_sealed = state.is_vault_sealed().await;

    let mut resp = Json(serde_json::json!({
        "authenticated": true,
        "operator_id": operator_id,
        "subject": username,
        "username": username,
        "method": method,
        "session_id": session_id,
        "is_locked": is_locked,
        "idle_lock_minutes": idle_mins,
        "max_session_hours": max_hours,
        "totp_enabled": true,
        "needs_totp_repair": needs_totp_repair,
        "recovery_codes_remaining": rec_remaining,
        "active_sessions_count": active_sessions_count,
        "passkeys": passkeys,
        "failed_logins_7d": stats.failed_logins_7d,
        "lockouts_7d": stats.lockouts_7d,
        "vault_sealed": vault_sealed,
        "perimeter_coverage": {
            "web_and_api": "AUTH + CSRF",
            "observability_and_ml": "FORWARD AUTH",
            "websockets": "ZERO-TRUST"
        }
    }))
    .into_response();
    if let Some(csrf_cookie) = extract_cookie(&headers, app_auth::session_store::CSRF_COOKIE_NAME)
        && let Ok(hv) = HeaderValue::from_str(&csrf_cookie)
    {
        resp.headers_mut().insert("x-csrf-token", hv);
    }
    resp
}

/// `GET /api/v1/auth/sessions`
#[utoipa::path(
    get,
    path = "/api/v1/auth/sessions",
    tag = "Auth",
    responses((status = 200, description = "Active operator sessions across devices"))
)]
pub async fn auth_list_sessions(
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
pub async fn auth_revoke_session(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    let now = Utc::now();
    let _ = state
        .sessions
        .revoke_session(id, "OPERATOR_REVOKED", now)
        .await;
    state
        .sessions
        .record_event_persisted(AuthSecurityAudit {
            event_type: "SESSION_REVOKED".to_string(),
            operator_id: op.map(|Extension(o)| o.operator_id),
            ip_addr: extract_client_ip(&headers, None, state.trust_proxy_headers),
            detail_redacted: format!("session_id={id} reason=OPERATOR_REVOKED"),
            created_at: now,
        })
        .await;
    state.broadcast_session_event(SessionWsEvent {
        event_type: "SESSION_REVOKED".to_string(),
        session_id: Some(id),
        family_id: None,
        is_locked: None,
        ts: now,
    });
    Json(serde_json::json!({ "session_id": id, "revoked": true })).into_response()
}

/// `POST /api/v1/auth/sessions/{id}/lock` (remote-lock another device for `01.6`/`01.7`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/sessions/{id}/lock",
    tag = "Auth",
    params(("id" = Uuid, Path, description = "Session UUID to remote-lock")),
    responses((status = 200, description = "Remote session locked"))
)]
pub async fn auth_remote_lock_session(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    let now = Utc::now();
    match state.sessions.lock_session_persisted(id, now).await {
        Ok(()) => {
            state
                .sessions
                .record_event_persisted(AuthSecurityAudit {
                    event_type: "SESSION_LOCKED".to_string(),
                    operator_id: op.map(|Extension(o)| o.operator_id),
                    ip_addr: extract_client_ip(&headers, None, state.trust_proxy_headers),
                    detail_redacted: format!("session_id={id} remote=true"),
                    created_at: now,
                })
                .await;
            state.broadcast_session_event(SessionWsEvent {
                event_type: "SESSION_LOCKED".to_string(),
                session_id: Some(id),
                family_id: None,
                is_locked: Some(true),
                ts: now,
            });
            Json(serde_json::json!({ "session_id": id, "is_locked": true })).into_response()
        }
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
pub async fn auth_revoke_other_sessions(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
) -> Response {
    let now = Utc::now();
    let (keep, op_id) = op
        .map(|Extension(o)| (o.session_id.unwrap_or_else(Uuid::nil), Some(o.operator_id)))
        .unwrap_or((Uuid::nil(), None));
    let count = state.sessions.revoke_others(keep, now).await.unwrap_or(0);
    if let Some(db) = &state.db {
        let _ = db.revoke_others(keep, now).await;
    }
    state
        .sessions
        .record_event_persisted(AuthSecurityAudit {
            event_type: "SESSIONS_REVOKED_OTHERS".to_string(),
            operator_id: op_id,
            ip_addr: extract_client_ip(&headers, None, state.trust_proxy_headers),
            detail_redacted: format!("revoked_count={count}"),
            created_at: now,
        })
        .await;
    state.broadcast_session_event(SessionWsEvent {
        event_type: "SESSIONS_REVOKED_OTHERS".to_string(),
        session_id: Some(keep),
        family_id: None,
        is_locked: None,
        ts: now,
    });
    Json(serde_json::json!({ "revoked_count": count })).into_response()
}

/// `POST /api/v1/auth/password` (`X-TOTP-Code`; revokes all other browsers!)
#[utoipa::path(
    post,
    path = "/api/v1/auth/password",
    tag = "Auth",
    request_body = ChangePasswordRequest,
    responses((status = 200, description = "Password rotated via Argon2id; other sessions signed out"))
)]
pub async fn auth_change_password(
    State(state): State<AuthGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
    Json(req): Json<ChangePasswordRequest>,
) -> Response {
    let ip = extract_client_ip(&headers, None, state.trust_proxy_headers);
    if let Err(resp) = require_totp_header_persisted(&state, &headers, &ip, "change_password").await
    {
        return resp;
    }
    let (op_id, current_phc) = match state
        .owner
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(|o| (o.operator_id, o.password_phc.clone())))
    {
        Some(pair) => pair,
        None => {
            return ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_NO_OWNER",
                "Owner missing.",
                None,
            )
            .into_response();
        }
    };
    if !verify_password_blocking(req.current_password, current_phc)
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
    let new_phc = match hash_password_blocking(req.new_password, state.argon2_cfg).await {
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
    if let Some(db) = &state.db
        && let Err(e) = db.update_password_phc(op_id, &new_phc).await
    {
        return ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_DB",
            e.to_string(),
            None,
        )
        .into_response();
    }
    if let Ok(mut guard) = state.owner.write()
        && let Some(owner) = guard.as_mut()
    {
        owner.password_phc = new_phc;
    }

    let now = Utc::now();
    let keep_sid = op
        .and_then(|Extension(o)| o.session_id)
        .unwrap_or_else(Uuid::nil);
    let revoked_others = state
        .sessions
        .revoke_others(keep_sid, now)
        .await
        .unwrap_or(0);
    if let Some(db) = &state.db {
        let _ = db.revoke_others(keep_sid, now).await;
    }
    state
        .sessions
        .record_event_persisted(AuthSecurityAudit {
            event_type: "PASSWORD_CHANGED".to_string(),
            operator_id: Some(op_id),
            ip_addr: ip,
            detail_redacted: format!("revoked_other_sessions={revoked_others}"),
            created_at: now,
        })
        .await;
    state.broadcast_session_event(SessionWsEvent {
        event_type: "SESSIONS_REVOKED_OTHERS".to_string(),
        session_id: Some(keep_sid),
        family_id: None,
        is_locked: None,
        ts: now,
    });
    Json(serde_json::json!({
        "password_updated": true,
        "revoked_other_sessions": revoked_others,
    }))
    .into_response()
}

/// `POST /api/v1/auth/totp/rotate/start` (re-pair authenticator app after recovery or rotation)
#[utoipa::path(
    post,
    path = "/api/v1/auth/totp/rotate/start",
    tag = "Auth",
    request_body = TotpRotateStartRequest,
    responses((status = 200, description = "Fresh authenticator QR URI", body = TotpRotateStartResponse))
)]
pub async fn auth_totp_rotate_start(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
    body: Option<Json<TotpRotateStartRequest>>,
) -> Response {
    let ip = extract_client_ip(&headers, None, state.trust_proxy_headers);
    let (username, phc, needs_repair) = match state.owner.read().ok().and_then(|g| {
        g.as_ref().map(|o| {
            (
                o.username.clone(),
                o.password_phc.clone(),
                o.needs_totp_repair,
            )
        })
    }) {
        Some(t) => t,
        None => {
            return ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_NO_OWNER",
                "Owner missing.",
                None,
            )
            .into_response();
        }
    };

    // Require X-TOTP-Code normally; allow current_password when needs_totp_repair is active.
    let verified_by_password = if needs_repair
        && let Some(Json(ref req)) = body
        && let Some(ref pw) = req.current_password
    {
        verify_password_blocking(pw.clone(), phc)
            .await
            .unwrap_or(false)
    } else {
        false
    };
    if !verified_by_password
        && let Err(resp) = require_totp_header_persisted(&state, &headers, &ip, "totp_rotate").await
    {
        return resp;
    }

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
    let rotation_token = Uuid::now_v7().to_string();
    let expires_at = Utc::now() + chrono::Duration::seconds(600);
    if let Ok(mut pending) = state.pending_totp_rotations.write() {
        pending.retain(|_, v| v.expires_at > Utc::now());
        pending.insert(
            rotation_token.clone(),
            PendingTotpSecret {
                secret_enc: enc_totp,
                expires_at,
            },
        );
    }
    let mut resp = Json(TotpRotateStartResponse {
        rotation_token,
        totp_base32: b32_totp.expose().to_string(),
        totp_otpauth_uri: uri_totp.expose().to_string(),
    })
    .into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

/// `POST /api/v1/auth/totp/rotate/finish` (commits new encrypted TOTP secret and clears `needs_totp_repair`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/totp/rotate/finish",
    tag = "Auth",
    request_body = TotpRotateFinishRequest,
    responses((status = 200, description = "Authenticator app updated and verified"))
)]
pub async fn auth_totp_rotate_finish(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
    Json(req): Json<TotpRotateFinishRequest>,
) -> Response {
    let now = Utc::now();
    let ip = extract_client_ip(&headers, None, state.trust_proxy_headers);
    let pending = state
        .pending_totp_rotations
        .write()
        .ok()
        .and_then(|mut m| m.remove(req.rotation_token.trim()));
    let Some(p) = pending.filter(|p| p.expires_at > now) else {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_ROTATION_EXPIRED",
            "Pairing token expired. Start authenticator re-pairing again.",
            None,
        )
        .into_response();
    };
    let (op_id, username) = match state
        .owner
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(|o| (o.operator_id, o.username.clone())))
    {
        Some(pair) => pair,
        None => {
            return ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_NO_OWNER",
                "Owner missing.",
                None,
            )
            .into_response();
        }
    };
    let step = match verify_step_up_totp(
        &state.auth_signing_key,
        &p.secret_enc,
        &username,
        req.totp_code.trim(),
        0,
        now.timestamp().max(0) as u64,
    ) {
        Ok(s) => s,
        Err(e) => {
            if let Ok(mut m) = state.pending_totp_rotations.write() {
                m.insert(req.rotation_token.trim().to_string(), p);
            }
            return ErrorBody::new(
                StatusCode::FORBIDDEN,
                "ERR_TOTP_INVALID",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    if let Some(db) = &state.db
        && let Err(e) = db.update_totp_secret(op_id, &p.secret_enc).await
    {
        return ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_DB",
            e.to_string(),
            None,
        )
        .into_response();
    }
    if let Ok(mut guard) = state.owner.write()
        && let Some(owner) = guard.as_mut()
    {
        owner.totp_secret_enc = p.secret_enc;
        owner.last_totp_step = step;
        owner.needs_totp_repair = false;
    }
    state
        .sessions
        .record_event_persisted(AuthSecurityAudit {
            event_type: "TOTP_REPAIRED".to_string(),
            operator_id: Some(op_id),
            ip_addr: ip,
            detail_redacted: "authenticator_repaired=true".to_string(),
            created_at: now,
        })
        .await;
    Json(serde_json::json!({ "totp_updated": true, "needs_totp_repair": false })).into_response()
}

/// `POST /api/v1/auth/recovery-codes/regenerate` (`X-TOTP-Code`, one-time reveal for `01.6`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/recovery-codes/regenerate",
    tag = "Auth",
    responses((status = 200, description = "Ten fresh one-time recovery codes"))
)]
pub async fn auth_regenerate_recovery_codes(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
) -> Response {
    let ip = extract_client_ip(&headers, None, state.trust_proxy_headers);
    if let Err(resp) =
        require_totp_header_persisted(&state, &headers, &ip, "regenerate_recovery_codes").await
    {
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
    let op_id = state
        .owner
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(|o| o.operator_id));
    if let (Some(db), Some(oid)) = (&state.db, op_id)
        && let Err(e) = db.replace_recovery_codes(oid, &recs).await
    {
        return ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_DB",
            e.to_string(),
            None,
        )
        .into_response();
    }
    if let Ok(mut guard) = state.owner.write()
        && let Some(owner) = guard.as_mut()
    {
        owner.recovery_codes = recs;
    }
    state
        .sessions
        .record_event_persisted(AuthSecurityAudit {
            event_type: "RECOVERY_CODES_REGENERATED".to_string(),
            operator_id: op_id,
            ip_addr: ip,
            detail_redacted: "count=10".to_string(),
            created_at: Utc::now(),
        })
        .await;
    let mut resp = Json(serde_json::json!({
        "recovery_codes": plain.iter().map(|s| s.expose().to_string()).collect::<Vec<_>>(),
    }))
    .into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

/// `GET /api/v1/auth/passkeys`
#[utoipa::path(
    get,
    path = "/api/v1/auth/passkeys",
    tag = "Auth",
    responses((status = 200, description = "Registered Touch ID / security key metadata"))
)]
pub async fn auth_list_passkeys(State(state): State<AuthGatewayState>) -> Response {
    let passkeys: Vec<PasskeySummary> = state.webauthn.list_passkeys().unwrap_or_default();
    Json(serde_json::json!({ "passkeys": passkeys })).into_response()
}

/// `DELETE /api/v1/auth/passkey/{credential_id}` (`X-TOTP-Code`)
#[utoipa::path(
    delete,
    path = "/api/v1/auth/passkey/{credential_id}",
    tag = "Auth",
    params(("credential_id" = String, Path, description = "Base64URL credential ID")),
    responses((status = 200, description = "Passkey removed"))
)]
pub async fn auth_delete_passkey(
    State(state): State<AuthGatewayState>,
    Path(credential_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let ip = extract_client_ip(&headers, None, state.trust_proxy_headers);
    if let Err(resp) = require_totp_header_persisted(&state, &headers, &ip, "delete_passkey").await
    {
        return resp;
    }
    match state.webauthn.delete_passkey(&credential_id).await {
        Ok(()) => {
            let op_id = state
                .owner
                .read()
                .ok()
                .and_then(|g| g.as_ref().map(|o| o.operator_id));
            state
                .sessions
                .record_event_persisted(AuthSecurityAudit {
                    event_type: "PASSKEY_DELETED".to_string(),
                    operator_id: op_id,
                    ip_addr: ip,
                    detail_redacted: "passkey_removed=true".to_string(),
                    created_at: Utc::now(),
                })
                .await;
            Json(serde_json::json!({ "deleted": true })).into_response()
        }
        Err(e) => ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_PASSKEY_NOT_FOUND",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `POST /api/v1/auth/passkey/register/start` (`X-TOTP-Code`)
#[utoipa::path(
    post,
    path = "/api/v1/auth/passkey/register/start",
    tag = "Auth",
    responses((status = 200, description = "120s single-use passkey registration challenge"))
)]
pub async fn auth_passkey_register_start(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
) -> Response {
    let ip = extract_client_ip(&headers, None, state.trust_proxy_headers);
    if let Err(resp) =
        require_totp_header_persisted(&state, &headers, &ip, "passkey_register_start").await
    {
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
pub async fn auth_passkey_register_finish(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
    Json(req): Json<FinishRegistrationRequest>,
) -> Response {
    let ip = extract_client_ip(&headers, None, state.trust_proxy_headers);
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
        Ok(stored) => {
            use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
            let cred_b64 = URL_SAFE_NO_PAD.encode(&stored.credential_id);
            state
                .sessions
                .record_event_persisted(AuthSecurityAudit {
                    event_type: "PASSKEY_REGISTERED".to_string(),
                    operator_id: Some(op_id),
                    ip_addr: ip,
                    detail_redacted: format!("label={}", stored.label),
                    created_at: Utc::now(),
                })
                .await;
            (
                StatusCode::CREATED,
                Json(serde_json::json!({
                    "registered": true,
                    "credential_id_b64": cred_b64,
                    "label": stored.label,
                    "sign_count": stored.sign_count,
                    "transports": stored.transports,
                })),
            )
                .into_response()
        }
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
pub async fn auth_list_api_keys(State(state): State<AuthGatewayState>) -> Response {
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
pub async fn auth_create_api_key(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
    Json(req): Json<CreateApiKeyRequest>,
) -> Response {
    let ip = extract_client_ip(&headers, None, state.trust_proxy_headers);
    if let Err(resp) = require_totp_header_persisted(&state, &headers, &ip, "create_api_key").await
    {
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
        .create_api_key_persisted(op_id, &req.label, parsed_scopes, expires_at, now)
        .await
    {
        Ok(created) => {
            state
                .sessions
                .record_event_persisted(AuthSecurityAudit {
                    event_type: "API_KEY_CREATED".to_string(),
                    operator_id: Some(op_id),
                    ip_addr: ip,
                    detail_redacted: format!(
                        "label={} prefix={}",
                        created.metadata.label, created.metadata.key_prefix
                    ),
                    created_at: now,
                })
                .await;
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
pub async fn auth_revoke_api_key(
    State(state): State<AuthGatewayState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Response {
    let ip = extract_client_ip(&headers, None, state.trust_proxy_headers);
    if let Err(resp) = require_totp_header_persisted(&state, &headers, &ip, "revoke_api_key").await
    {
        return resp;
    }
    let now = Utc::now();
    match state.api_keys.revoke_api_key_persisted(id, now).await {
        Ok(()) => {
            let op_id = state
                .owner
                .read()
                .ok()
                .and_then(|g| g.as_ref().map(|o| o.operator_id));
            state
                .sessions
                .record_event_persisted(AuthSecurityAudit {
                    event_type: "API_KEY_REVOKED".to_string(),
                    operator_id: op_id,
                    ip_addr: ip,
                    detail_redacted: format!("key_id={id}"),
                    created_at: now,
                })
                .await;
            Json(serde_json::json!({ "key_id": id, "revoked": true })).into_response()
        }
        Err(e) => ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_API_KEY_NOT_FOUND",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `PUT /api/v1/auth/settings` (update idle lock timeout and max session lifetime)
#[utoipa::path(
    put,
    path = "/api/v1/auth/settings",
    tag = "Auth",
    request_body = SecuritySettingsRequest,
    responses((status = 200, description = "Security settings updated"))
)]
pub async fn auth_update_settings(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
    Json(req): Json<SecuritySettingsRequest>,
) -> Response {
    if !(1..=240).contains(&req.idle_lock_minutes) || !(1..=24).contains(&req.max_session_hours) {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_INVALID_SETTINGS",
            "idle_lock_minutes must be 1..=240 and max_session_hours must be 1..=24.",
            None,
        )
        .into_response();
    }
    let op_id = state
        .owner
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(|o| o.operator_id));
    if let (Some(db), Some(oid)) = (&state.db, op_id)
        && let Err(e) = db
            .update_security_settings(oid, req.idle_lock_minutes, req.max_session_hours)
            .await
    {
        return ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_DB",
            e.to_string(),
            None,
        )
        .into_response();
    }
    if let Ok(mut guard) = state.owner.write()
        && let Some(owner) = guard.as_mut()
    {
        owner.idle_lock_minutes = req.idle_lock_minutes;
        owner.max_session_hours = req.max_session_hours;
    }
    state
        .sessions
        .record_event_persisted(AuthSecurityAudit {
            event_type: "SETTINGS_UPDATED".to_string(),
            operator_id: op_id,
            ip_addr: extract_client_ip(&headers, None, state.trust_proxy_headers),
            detail_redacted: format!(
                "idle_lock_minutes={} max_session_hours={}",
                req.idle_lock_minutes, req.max_session_hours
            ),
            created_at: Utc::now(),
        })
        .await;
    Json(serde_json::json!({
        "idle_lock_minutes": req.idle_lock_minutes,
        "max_session_hours": req.max_session_hours,
    }))
    .into_response()
}

/// `GET /api/v1/ui/preferences` (`00.5` colorblind palette)
#[utoipa::path(
    get,
    path = "/api/v1/ui/preferences",
    tag = "Auth",
    responses((status = 200, description = "Operator UI accessibility preferences", body = UiPreferencesDto))
)]
pub async fn auth_get_ui_preferences(State(state): State<AuthGatewayState>) -> Response {
    let op_id = state
        .owner
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(|o| o.operator_id));
    if let (Some(db), Some(oid)) = (&state.db, op_id)
        && let Ok(p) = db.get_or_init_ui_preferences(oid).await
    {
        return Json(UiPreferencesDto {
            default_mode: p.default_mode,
            ws_conflation_ms: p.ws_conflation_ms,
            p0_audio_siren_enabled: p.p0_audio_siren_enabled,
            colorblind_palette: p.colorblind_palette,
            pinned_underlyings: p.pinned_underlyings,
        })
        .into_response();
    }
    if let Ok(g) = state.ui_prefs_mem.read()
        && let Some(p) = g.as_ref()
    {
        return Json(UiPreferencesDto {
            default_mode: p.default_mode.clone(),
            ws_conflation_ms: p.ws_conflation_ms,
            p0_audio_siren_enabled: p.p0_audio_siren_enabled,
            colorblind_palette: p.colorblind_palette,
            pinned_underlyings: p.pinned_underlyings.clone(),
        })
        .into_response();
    }
    Json(UiPreferencesDto {
        default_mode: default_ui_mode(),
        ws_conflation_ms: default_conflation(),
        p0_audio_siren_enabled: true,
        colorblind_palette: false,
        pinned_underlyings: default_pinned(),
    })
    .into_response()
}

/// `PUT /api/v1/ui/preferences` (persists Okabe-Ito colorblind toggle)
#[utoipa::path(
    put,
    path = "/api/v1/ui/preferences",
    tag = "Auth",
    request_body = UiPreferencesDto,
    responses((status = 200, description = "Updated operator UI preferences", body = UiPreferencesDto))
)]
pub async fn auth_put_ui_preferences(
    State(state): State<AuthGatewayState>,
    Json(req): Json<UiPreferencesDto>,
) -> Response {
    let op_id = state
        .owner
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(|o| o.operator_id))
        .unwrap_or_else(Uuid::nil);
    let record = DbUiPreferences {
        operator_id: op_id,
        default_mode: if req.default_mode.eq_ignore_ascii_case("LIVE") {
            "LIVE".to_string()
        } else {
            "PAPER".to_string()
        },
        ws_conflation_ms: req.ws_conflation_ms.clamp(50, 1000),
        p0_audio_siren_enabled: req.p0_audio_siren_enabled,
        colorblind_palette: req.colorblind_palette,
        pinned_underlyings: req.pinned_underlyings,
        updated_at: Utc::now(),
    };
    if let Some(db) = &state.db
        && !op_id.is_nil()
    {
        match db.upsert_ui_preferences(&record).await {
            Ok(saved) => {
                if let Ok(mut g) = state.ui_prefs_mem.write() {
                    *g = Some(saved.clone());
                }
                return Json(UiPreferencesDto {
                    default_mode: saved.default_mode,
                    ws_conflation_ms: saved.ws_conflation_ms,
                    p0_audio_siren_enabled: saved.p0_audio_siren_enabled,
                    colorblind_palette: saved.colorblind_palette,
                    pinned_underlyings: saved.pinned_underlyings,
                })
                .into_response();
            }
            Err(e) => {
                return ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ERR_DB",
                    e.to_string(),
                    None,
                )
                .into_response();
            }
        }
    }
    if let Ok(mut g) = state.ui_prefs_mem.write() {
        *g = Some(record.clone());
    }
    Json(UiPreferencesDto {
        default_mode: record.default_mode,
        ws_conflation_ms: record.ws_conflation_ms,
        p0_audio_siren_enabled: record.p0_audio_siren_enabled,
        colorblind_palette: record.colorblind_palette,
        pinned_underlyings: record.pinned_underlyings,
    })
    .into_response()
}

/// `GET /api/v1/auth/security-events` (supports `?format=csv|json&category=...&limit=...` for `01.7`)
#[utoipa::path(
    get,
    path = "/api/v1/auth/security-events",
    tag = "Auth",
    responses((status = 200, description = "Redacted append-only security event audit log"))
)]
pub async fn auth_list_security_events(
    State(state): State<AuthGatewayState>,
    Query(q): Query<SecurityEventsQuery>,
) -> Response {
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    let (all_events, counts) = if let Some(db) = &state.db {
        db.query_security_events(limit).await.unwrap_or_default()
    } else {
        let mut evs = state.sessions.security_events().unwrap_or_default();
        evs.reverse();
        let mut c = SecurityEventCounts::default();
        for ev in &evs {
            c.all += 1;
            match classify_event_category(&ev.event_type) {
                "api_keys" => c.api_keys += 1,
                "failed_lockouts" => c.failed_lockouts += 1,
                "step_up" => c.step_up += 1,
                _ => c.sign_ins += 1,
            }
        }
        evs.truncate(limit as usize);
        (evs, c)
    };

    let cat_filter = q
        .category
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s != "all");
    let filtered: Vec<_> = all_events
        .into_iter()
        .filter(|ev| {
            cat_filter
                .as_deref()
                .is_none_or(|c| classify_event_category(&ev.event_type) == c)
        })
        .collect();

    if q.format
        .as_deref()
        .is_some_and(|f| f.eq_ignore_ascii_case("csv"))
    {
        let mut csv = String::from("created_at,event_type,ip_addr,detail_redacted\n");
        for ev in &filtered {
            let safe_type = csv_escape_formula_safe(&ev.event_type);
            let safe_ip = csv_escape_formula_safe(&ev.ip_addr);
            let safe_detail = csv_escape_formula_safe(&ev.detail_redacted);
            csv.push_str(&format!(
                "{},\"{}\",\"{}\",\"{}\"\n",
                ev.created_at.to_rfc3339(),
                safe_type,
                safe_ip,
                safe_detail
            ));
        }
        let mut resp = (StatusCode::OK, csv).into_response();
        resp.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/csv; charset=utf-8"),
        );
        resp.headers_mut().insert(
            header::CONTENT_DISPOSITION,
            HeaderValue::from_static("attachment; filename=\"truefill-security-audit.csv\""),
        );
        resp.headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        return resp;
    }
    Json(serde_json::json!({
        "events": filtered,
        "counts": SecurityEventCountsDto::from(counts),
    }))
    .into_response()
}

/// `GET /ws/v1/auth/session-events` (real WebSocket stream with CSWSH Origin check + JSON fallback)
#[utoipa::path(
    get,
    path = "/ws/v1/auth/session-events",
    tag = "Auth",
    responses((status = 200, description = "Authenticated session-events stream"))
)]
pub async fn auth_session_events_ws(
    State(state): State<AuthGatewayState>,
    headers: HeaderMap,
    op: Option<Extension<AuthenticatedOperator>>,
    ws: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
) -> Response {
    if !state.verify_ws_origin(&headers) {
        return ErrorBody::new(
            StatusCode::FORBIDDEN,
            "ERR_WS_ORIGIN_REJECTED",
            "Cross-origin WebSocket connection rejected.",
            None,
        )
        .into_response();
    }
    if let Ok(ws_upgrade) = ws {
        let caller_sid = op.as_ref().and_then(|Extension(o)| o.session_id);
        let caller_locked = op.as_ref().is_some_and(|Extension(o)| o.is_locked);
        let mut rx = state.subscribe_session_events();
        return ws_upgrade
            .on_upgrade(move |mut socket: WebSocket| async move {
                let init_frame = SessionWsEvent {
                    event_type: "CONNECTED".to_string(),
                    session_id: caller_sid,
                    family_id: None,
                    is_locked: Some(caller_locked),
                    ts: Utc::now(),
                };
                if let Ok(txt) = serde_json::to_string(&init_frame) {
                    let _ = socket.send(Message::Text(txt.into())).await;
                }
                loop {
                    tokio::select! {
                        ev = rx.recv() => {
                            match ev {
                                Ok(event) => {
                                    if let Ok(txt) = serde_json::to_string(&event)
                                        && socket.send(Message::Text(txt.into())).await.is_err()
                                    {
                                        break;
                                    }
                                    if matches!(event.event_type.as_str(), "SESSION_REVOKED" | "FAMILY_REVOKED")
                                        && (event.session_id.is_none() || event.session_id == caller_sid)
                                    {
                                        let _ = socket.send(Message::Close(None)).await;
                                        break;
                                    }
                                }
                                Err(broadcast::error::RecvError::Lagged(_)) => {}
                                Err(broadcast::error::RecvError::Closed) => break,
                            }
                        }
                        inbound = socket.recv() => {
                            match inbound {
                                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                                _ => {}
                            }
                        }
                    }
                }
            })
            .into_response();
    }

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

/// `GET /api/v1/portfolio` (read-only portfolio probe gated by auth zero-trust + idle-lock `423`)
#[utoipa::path(
    get,
    path = "/api/v1/portfolio",
    tag = "Portfolio",
    responses((status = 200, description = "Read-only portfolio overview"))
)]
pub async fn auth_portfolio_summary_probe() -> Response {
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

    use crate::build_auth_strict_test_gateway;

    fn extract_set_cookie(resp: &axum::response::Response, name: &str) -> String {
        for hv in resp.headers().get_all("set-cookie") {
            let s = hv.to_str().unwrap();
            if let Some(rest) = s.strip_prefix(&format!("{name}=")) {
                return rest.split(';').next().unwrap().to_string();
            }
        }
        panic!("missing Set-Cookie for {name}");
    }

    #[test]
    fn auth_routes_enforce_401_403_csrf_423_lock_verify_forward_and_csv_export() {
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                rt.block_on(async {
        let gw = build_auth_strict_test_gateway().unwrap();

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

        // 3. Login WITHOUT totp_code fails with 401; WITH valid totp_code succeeds!
        let login_no_totp = gw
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
        assert_eq!(login_no_totp.status(), StatusCode::UNAUTHORIZED);

        let login_totp = gw.auth.next_totp_code().unwrap();
        let login = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(format!(
                        r#"{{"username":"owner","password":"TrueFill#2026Strong","totp_code":"{login_totp}"}}"#
                    )))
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

        // 6. Lock with valid CSRF -> /api/v1/portfolio AND verify-forward for /api/v1/portfolio return 423,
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

        let vf_locked = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/verify-forward")
                    .header("cookie", &cookie_hdr)
                    .header("x-forwarded-uri", "/api/v1/portfolio")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(vf_locked.status(), StatusCode::LOCKED);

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

        // 7. Unlock with 6-digit phone code, regenerate recovery codes, export CSV security events
        let unlock_code = gw.auth.next_totp_code().unwrap();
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
                    .body(Body::from(format!(r#"{{"totp_code":"{unlock_code}"}}"#)))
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
                });
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
