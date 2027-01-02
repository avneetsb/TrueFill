//! rotating dual-cookie session store (`tf_access` 15m + `tf_refresh` 12h + `tf_csrf`
//! double-submit) with `RACE-30` 5-second multi-tab rotation grace and reuse-attack family
//! revocation (`tf-p5-f1-t03`).

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use crate::pg_store::AuthPgRepository;
use app_cache::CacheStore;
use app_core::{AppError, AppResult, SecretString};
use app_pools::DbPool;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, KeyInit, Mac};
use rand_core::{OsRng, RngCore as _};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

/// Access cookie name (`15 min`, `HttpOnly; Secure; SameSite=Strict; Path=/`).
pub const ACCESS_COOKIE_NAME: &str = "tf_access";
/// Refresh cookie name (`12 h`, `HttpOnly; Secure; SameSite=Strict; Path=/`).
pub const REFRESH_COOKIE_NAME: &str = "tf_refresh";
/// Double-submit CSRF cookie name (`SameSite=Strict; Path=/`, readable by UI).
pub const CSRF_COOKIE_NAME: &str = "tf_csrf";
/// Default `RACE-30` previous-token multi-tab grace window (`5 s`).
pub const RACE30_GRACE_SECS: i64 = 5;

/// Signed `tf_access` session claims verified without DB round-trip.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccessClaims {
    /// Unique session ID.
    pub session_id: Uuid,
    /// Rotation family ID shared across refresh renewals.
    pub family_id: Uuid,
    /// Singleton operator UUID.
    pub operator_id: Uuid,
    /// Operator username.
    pub username: String,
    /// Issued-at UTC epoch seconds.
    pub iat: i64,
    /// Expiry UTC epoch seconds (`+15 min`).
    pub exp: i64,
}

/// Active persisted session record backing `operator_sessions`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRecord {
    /// Session UUID.
    pub session_id: Uuid,
    /// Family UUID for reuse-detection revocation.
    pub family_id: Uuid,
    /// Operator UUID.
    pub operator_id: Uuid,
    /// Operator username.
    pub username: String,
    /// Keyed HMAC-SHA256 digest of current refresh token.
    #[serde(skip_serializing)]
    pub refresh_token_hash: [u8; 32],
    /// Keyed HMAC-SHA256 digest of immediately previous refresh token (`RACE-30`).
    #[serde(skip_serializing)]
    pub prev_refresh_token_hash: Option<[u8; 32]>,
    /// Deadline until which `prev_refresh_token_hash` is accepted idempotently (`+5 s`).
    pub prev_token_grace_until: Option<DateTime<Utc>>,
    /// Cached latest access token returned idempotently inside the `5 s` grace window.
    #[serde(skip_serializing)]
    pub grace_access_token: Option<SecretString>,
    /// Cached latest refresh token returned idempotently inside the `5 s` grace window.
    #[serde(skip_serializing)]
    pub grace_refresh_token: Option<SecretString>,
    /// Cached latest CSRF token returned idempotently inside the `5 s` grace window.
    #[serde(skip_serializing)]
    pub grace_csrf_token: Option<String>,
    /// Friendly device label.
    pub device_label: String,
    /// Short user-agent string.
    pub user_agent_short: String,
    /// Client IP string.
    pub ip_addr: String,
    /// Idle-lock flag (`423 Locked` on trading/data routes; Emergency Stop exempt).
    pub is_locked: bool,
    /// Last activity timestamp.
    pub last_seen_at: DateTime<Utc>,
    /// Absolute session expiration (`+12 h`).
    pub expires_at: DateTime<Utc>,
    /// Revocation timestamp if revoked.
    pub revoked_at: Option<DateTime<Utc>>,
    /// Redacted revocation reason.
    pub revoke_reason: Option<String>,
    /// Authentication method (`password_totp`, `passkey`, `recovery_code`, `legacy_dev`).
    pub auth_method: String,
}

/// Redacted session view safe for REST/JSON responses (zero token hashes).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummary {
    /// Session UUID.
    pub session_id: Uuid,
    /// Rotation family UUID.
    pub family_id: Uuid,
    /// Friendly device label.
    pub device_label: String,
    /// Short user-agent string.
    pub user_agent_short: String,
    /// Client IP string.
    pub ip_addr: String,
    /// Whether this session is currently idle-locked.
    pub is_locked: bool,
    /// Authentication method (`password_totp`, `passkey`, `recovery_code`).
    pub auth_method: String,
    /// Last seen timestamp.
    pub last_seen_at: DateTime<Utc>,
    /// Session expiry timestamp.
    pub expires_at: DateTime<Utc>,
    /// Whether this session matches the caller's current session.
    pub is_current: bool,
}

/// Token bundle minted on login or refresh rotation.
#[derive(Clone)]
pub struct IssuedSessionBundle {
    /// Session identifier.
    pub session_id: Uuid,
    /// Family identifier.
    pub family_id: Uuid,
    /// Signed `tf_access` cookie value (`15 m`).
    pub access_token: SecretString,
    /// Opaque `tf_refresh` cookie value (`12 h`).
    pub refresh_token: SecretString,
    /// Double-submit `tf_csrf` cookie value.
    pub csrf_token: String,
    /// Access token expiry timestamp.
    pub access_expires_at: DateTime<Utc>,
    /// Session absolute expiry timestamp.
    pub session_expires_at: DateTime<Utc>,
    /// True if satisfied idempotently within the `RACE-30` 5-second grace window.
    pub grace_reused: bool,
}

/// Recorded security audit event emitted by [`SessionStore`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthSecurityAudit {
    /// Event identifier (`REFRESH_REUSE_FAMILY_REVOKED`, `SESSION_ISSUED`, etc.).
    pub event_type: String,
    /// Operator UUID.
    pub operator_id: Option<Uuid>,
    /// Client IP.
    pub ip_addr: String,
    /// Redacted detail string (never contains secrets/tokens).
    pub detail_redacted: String,
    /// UTC timestamp.
    pub created_at: DateTime<Utc>,
}

/// Outcome of a refresh rotation attempt.
pub enum RefreshOutcome {
    /// Valid rotation (or idempotent `RACE-30` grace hit within `5 s`).
    Rotated(IssuedSessionBundle),
    /// Reuse detected beyond `5 s` grace: entire `family_id` revoked and P0 alert signaled.
    ReuseAttackFamilyRevoked {
        /// Revoked family UUID.
        family_id: Uuid,
        /// Number of sessions revoked in the family.
        sessions_revoked: usize,
    },
}

/// Configuration for [`SessionStore`].
#[derive(Debug, Clone)]
pub struct SessionStoreConfig {
    /// Access token lifetime in minutes (default `15`).
    pub access_ttl_mins: i64,
    /// Absolute session lifetime in hours (default `12`).
    pub session_ttl_hours: i64,
    /// `RACE-30` multi-tab rotation grace window in seconds (default `5`).
    pub grace_window_secs: i64,
    /// Whether `Secure` attribute is emitted on `Set-Cookie` headers.
    pub secure_cookies: bool,
}

impl Default for SessionStoreConfig {
    fn default() -> Self {
        Self {
            access_ttl_mins: 15,
            session_ttl_hours: 12,
            grace_window_secs: RACE30_GRACE_SECS,
            secure_cookies: true,
        }
    }
}

/// Callback invoked on Alerting `P0` refresh-reuse family revocation alerts.
pub type SessionAlertHook = Arc<dyn Fn(&str) + Send + Sync>;

/// Rotating dual-cookie session store backed by Valkey fast-revocation cache + durable store.
#[derive(Clone)]
pub struct SessionStore {
    signing_key: [u8; 32],
    pepper_key: [u8; 32],
    config: SessionStoreConfig,
    cache: Option<Arc<dyn CacheStore>>,
    db: Option<AuthPgRepository>,
    sessions: Arc<RwLock<HashMap<Uuid, SessionRecord>>>,
    events: Arc<RwLock<Vec<AuthSecurityAudit>>>,
    p0_alert_hook: Option<SessionAlertHook>,
}

mod secret_string_serde {
    use app_core::SecretString;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(val: &SecretString, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(val.expose())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<SecretString, D::Error> {
        let raw = String::deserialize(d)?;
        Ok(SecretString::new(raw))
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct CachedGraceBundle {
    session_id: Uuid,
    family_id: Uuid,
    #[serde(with = "secret_string_serde")]
    access_token: SecretString,
    #[serde(with = "secret_string_serde")]
    refresh_token: SecretString,
    csrf_token: String,
    access_expires_at: DateTime<Utc>,
    session_expires_at: DateTime<Utc>,
}

impl SessionStore {
    /// Build a [`SessionStore`] deriving domain-separated signing & token-pepper keys from `master_key`.
    #[must_use]
    pub fn new(
        master_key: &SecretString,
        config: SessionStoreConfig,
        cache: Option<Arc<dyn CacheStore>>,
    ) -> Self {
        let signing_key = blake3::derive_key(
            "truefill-auth-access-jwt-v1",
            master_key.expose().as_bytes(),
        );
        let pepper_key = blake3::derive_key(
            "truefill-auth-refresh-pepper-v1",
            master_key.expose().as_bytes(),
        );
        Self {
            signing_key,
            pepper_key,
            config,
            cache,
            db: None,
            sessions: Arc::new(RwLock::new(HashMap::new())),
            events: Arc::new(RwLock::new(Vec::new())),
            p0_alert_hook: None,
        }
    }

    /// Attach durable PostgreSQL persistence (`operator_sessions` + `auth_security_events`).
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(AuthPgRepository::new(db));
        self
    }

    /// Hydrate active sessions and recent security events from PostgreSQL into memory on startup.
    pub async fn hydrate_from_db(&self, owner_username: &str) -> AppResult<usize> {
        let Some(db) = &self.db else {
            return Ok(0);
        };
        let active = db.load_active_sessions(owner_username).await?;
        let count = active.len();
        {
            let mut guard = self
                .sessions
                .write()
                .map_err(|_| AppError::Internal("session lock poisoned".to_string()))?;
            guard.clear();
            for rec in active {
                guard.insert(rec.session_id, rec);
            }
        }
        if let Ok((db_events, _)) = db.query_security_events(200).await
            && let Ok(mut ev_guard) = self.events.write()
        {
            *ev_guard = db_events;
        }
        Ok(count)
    }

    /// Verify a `tf_access` token signature and expiration using only `master_key` (used by
    /// downstream services like `ml-service` and `factory-control` alongside Valkey revocation).
    pub fn decode_and_verify_access_with_master_key(
        master_key: &SecretString,
        token: &str,
        now: DateTime<Utc>,
    ) -> AppResult<AccessClaims> {
        let signing_key = blake3::derive_key(
            "truefill-auth-access-jwt-v1",
            master_key.expose().as_bytes(),
        );
        verify_access_with_key(&signing_key, token, now)
    }

    /// Attach a `P0` alert hook invoked when a refresh reuse attack revokes a session family.
    #[must_use]
    pub fn with_p0_alert_hook(mut self, hook: SessionAlertHook) -> Self {
        self.p0_alert_hook = Some(hook);
        self
    }

    /// Format strict `Set-Cookie` headers (`HttpOnly; Secure; SameSite=Strict; Path=/`) for a bundle.
    #[must_use]
    pub fn format_set_cookie_headers(&self, bundle: &IssuedSessionBundle) -> [String; 3] {
        let secure = if self.config.secure_cookies {
            "; Secure"
        } else {
            ""
        };
        let access_max_age = (self.config.access_ttl_mins * 60).max(60);
        let refresh_max_age = (self.config.session_ttl_hours * 3600).max(300);
        [
            format!(
                "{ACCESS_COOKIE_NAME}={}; HttpOnly{secure}; SameSite=Strict; Path=/; Max-Age={access_max_age}",
                bundle.access_token.expose()
            ),
            format!(
                "{REFRESH_COOKIE_NAME}={}; HttpOnly{secure}; SameSite=Strict; Path=/; Max-Age={refresh_max_age}",
                bundle.refresh_token.expose()
            ),
            format!(
                "{CSRF_COOKIE_NAME}={}; SameSite=Strict{secure}; Path=/; Max-Age={refresh_max_age}",
                bundle.csrf_token
            ),
        ]
    }

    /// Format cookie-clearing `Set-Cookie` headers for logout/revocation.
    #[must_use]
    pub fn format_clear_cookie_headers(&self) -> [String; 3] {
        let secure = if self.config.secure_cookies {
            "; Secure"
        } else {
            ""
        };
        [
            format!("{ACCESS_COOKIE_NAME}=; HttpOnly{secure}; SameSite=Strict; Path=/; Max-Age=0"),
            format!("{REFRESH_COOKIE_NAME}=; HttpOnly{secure}; SameSite=Strict; Path=/; Max-Age=0"),
            format!("{CSRF_COOKIE_NAME}=; SameSite=Strict{secure}; Path=/; Max-Age=0"),
        ]
    }

    /// Constant-time double-submit CSRF check (`X-CSRF-Token` == `tf_csrf` cookie).
    #[must_use]
    pub fn verify_csrf_double_submit(cookie_csrf: Option<&str>, header_csrf: Option<&str>) -> bool {
        match (cookie_csrf, header_csrf) {
            (Some(c), Some(h)) if !c.is_empty() && c.len() == h.len() => {
                c.as_bytes().ct_eq(h.as_bytes()).into()
            }
            _ => false,
        }
    }

    /// Mint a brand-new dual-cookie session for `operator_id`.
    #[allow(clippy::too_many_arguments)]
    pub fn issue_session(
        &self,
        operator_id: Uuid,
        username: &str,
        device_label: &str,
        user_agent_short: &str,
        ip_addr: &str,
        now: DateTime<Utc>,
    ) -> AppResult<IssuedSessionBundle> {
        let session_id = Uuid::now_v7();
        let family_id = Uuid::now_v7();
        let refresh_token = random_token(32);
        let csrf_token = random_token(24);
        let access_expires_at = now + Duration::minutes(self.config.access_ttl_mins);
        let session_expires_at = now + Duration::hours(self.config.session_ttl_hours);
        let access_token = self.sign_access(&AccessClaims {
            session_id,
            family_id,
            operator_id,
            username: username.to_string(),
            iat: now.timestamp(),
            exp: access_expires_at.timestamp(),
        })?;
        let refresh_hash = self.hash_refresh_token(&refresh_token)?;

        let rec = SessionRecord {
            session_id,
            family_id,
            operator_id,
            username: username.to_string(),
            refresh_token_hash: refresh_hash,
            prev_refresh_token_hash: None,
            prev_token_grace_until: None,
            grace_access_token: None,
            grace_refresh_token: None,
            grace_csrf_token: None,
            device_label: device_label.to_string(),
            user_agent_short: user_agent_short.to_string(),
            ip_addr: ip_addr.to_string(),
            is_locked: false,
            last_seen_at: now,
            expires_at: session_expires_at,
            revoked_at: None,
            revoke_reason: None,
            auth_method: "password_totp".to_string(),
        };

        let mut guard = self
            .sessions
            .write()
            .map_err(|_| AppError::Internal("session lock poisoned".to_string()))?;
        guard.insert(session_id, rec);
        drop(guard);

        self.push_event(AuthSecurityAudit {
            event_type: "SESSION_ISSUED".to_string(),
            operator_id: Some(operator_id),
            ip_addr: ip_addr.to_string(),
            detail_redacted: format!("session_id={session_id} device={device_label}"),
            created_at: now,
        });

        Ok(IssuedSessionBundle {
            session_id,
            family_id,
            access_token: SecretString::new(access_token),
            refresh_token: SecretString::new(refresh_token),
            csrf_token,
            access_expires_at,
            session_expires_at,
            grace_reused: false,
        })
    }

    /// Mint and durably persist a brand-new dual-cookie session with an explicit `auth_method`.
    #[allow(clippy::too_many_arguments)]
    pub async fn issue_session_persisted(
        &self,
        operator_id: Uuid,
        username: &str,
        device_label: &str,
        user_agent_short: &str,
        ip_addr: &str,
        auth_method: &str,
        now: DateTime<Utc>,
    ) -> AppResult<IssuedSessionBundle> {
        let session_id = Uuid::now_v7();
        let family_id = Uuid::now_v7();
        let refresh_token = random_token(32);
        let csrf_token = random_token(24);
        let access_expires_at = now + Duration::minutes(self.config.access_ttl_mins);
        let session_expires_at = now + Duration::hours(self.config.session_ttl_hours);
        let access_token = self.sign_access(&AccessClaims {
            session_id,
            family_id,
            operator_id,
            username: username.to_string(),
            iat: now.timestamp(),
            exp: access_expires_at.timestamp(),
        })?;
        let refresh_hash = self.hash_refresh_token(&refresh_token)?;

        let rec = SessionRecord {
            session_id,
            family_id,
            operator_id,
            username: username.to_string(),
            refresh_token_hash: refresh_hash,
            prev_refresh_token_hash: None,
            prev_token_grace_until: None,
            grace_access_token: None,
            grace_refresh_token: None,
            grace_csrf_token: None,
            device_label: device_label.to_string(),
            user_agent_short: user_agent_short.to_string(),
            ip_addr: ip_addr.to_string(),
            is_locked: false,
            last_seen_at: now,
            expires_at: session_expires_at,
            revoked_at: None,
            revoke_reason: None,
            auth_method: auth_method.to_string(),
        };

        if let Some(db) = &self.db {
            db.insert_session(&rec).await?;
        }
        {
            let mut guard = self
                .sessions
                .write()
                .map_err(|_| AppError::Internal("session lock poisoned".to_string()))?;
            guard.insert(session_id, rec);
        }

        self.record_event_persisted(AuthSecurityAudit {
            event_type: "SESSION_ISSUED".to_string(),
            operator_id: Some(operator_id),
            ip_addr: ip_addr.to_string(),
            detail_redacted: format!(
                "session_id={session_id} device={device_label} method={auth_method}"
            ),
            created_at: now,
        })
        .await;

        Ok(IssuedSessionBundle {
            session_id,
            family_id,
            access_token: SecretString::new(access_token),
            refresh_token: SecretString::new(refresh_token),
            csrf_token,
            access_expires_at,
            session_expires_at,
            grace_reused: false,
        })
    }

    /// Verify a signed `tf_access` token, checking signature, expiry, Valkey fast revocation, and lock state.
    pub async fn verify_access(
        &self,
        token: &str,
        now: DateTime<Utc>,
    ) -> AppResult<(AccessClaims, bool)> {
        let claims = self.decode_and_verify_access(token, now)?;
        if let Some(cache) = &self.cache {
            let rev_key = format!("auth:revoked:{}", claims.session_id);
            if cache.get_raw(&rev_key).await?.is_some() {
                return Err(AppError::Unauthorized(
                    "session has been revoked".to_string(),
                ));
            }
        }
        let guard = self
            .sessions
            .read()
            .map_err(|_| AppError::Internal("session lock poisoned".to_string()))?;
        let Some(rec) = guard.get(&claims.session_id) else {
            return Err(AppError::Unauthorized("session not found".to_string()));
        };
        if rec.revoked_at.is_some() || now >= rec.expires_at {
            return Err(AppError::Unauthorized(
                "session expired or revoked".to_string(),
            ));
        }
        Ok((claims, rec.is_locked))
    }

    /// Rotate a `tf_refresh` token with `RACE-30` 5-second multi-tab grace and reuse-attack family revocation.
    pub async fn rotate_refresh(
        &self,
        refresh_token: &str,
        ip_addr: &str,
        now: DateTime<Utc>,
    ) -> AppResult<RefreshOutcome> {
        let presented_hash = self.hash_refresh_token(refresh_token)?;

        enum MatchKind {
            Current(Uuid),
            PrevWithinGrace(IssuedSessionBundle),
            PrevExpiredReuse { family_id: Uuid, operator_id: Uuid },
            NotFound,
        }

        let match_kind = {
            let guard = self
                .sessions
                .read()
                .map_err(|_| AppError::Internal("session lock poisoned".to_string()))?;
            let mut found = MatchKind::NotFound;
            for rec in guard.values() {
                let current_eq: bool = rec.refresh_token_hash.ct_eq(&presented_hash).into();
                if current_eq {
                    if rec.revoked_at.is_some() {
                        found = MatchKind::PrevExpiredReuse {
                            family_id: rec.family_id,
                            operator_id: rec.operator_id,
                        };
                    } else if now >= rec.expires_at {
                        return Err(AppError::Unauthorized(
                            "refresh session expired".to_string(),
                        ));
                    } else {
                        found = MatchKind::Current(rec.session_id);
                    }
                    break;
                }
                if let Some(prev) = rec.prev_refresh_token_hash {
                    let prev_eq: bool = prev.ct_eq(&presented_hash).into();
                    if prev_eq {
                        let within_grace = rec.revoked_at.is_none()
                            && now < rec.expires_at
                            && rec.prev_token_grace_until.is_some_and(|until| now <= until);
                        if within_grace
                            && let (Some(acc), Some(rfr), Some(csrf)) = (
                                rec.grace_access_token.clone(),
                                rec.grace_refresh_token.clone(),
                                rec.grace_csrf_token.clone(),
                            )
                        {
                            found = MatchKind::PrevWithinGrace(IssuedSessionBundle {
                                session_id: rec.session_id,
                                family_id: rec.family_id,
                                access_token: acc,
                                refresh_token: rfr,
                                csrf_token: csrf,
                                access_expires_at: now
                                    + Duration::minutes(self.config.access_ttl_mins),
                                session_expires_at: rec.expires_at,
                                grace_reused: true,
                            });
                        } else {
                            found = MatchKind::PrevExpiredReuse {
                                family_id: rec.family_id,
                                operator_id: rec.operator_id,
                            };
                        }
                        break;
                    }
                }
            }
            found
        };

        match match_kind {
            MatchKind::NotFound => Err(AppError::Unauthorized(
                "invalid or unknown refresh token".to_string(),
            )),
            MatchKind::PrevWithinGrace(bundle) => Ok(RefreshOutcome::Rotated(bundle)),
            MatchKind::PrevExpiredReuse {
                family_id,
                operator_id,
            } => {
                let revoked = self
                    .revoke_family(family_id, "REFRESH_REUSE_FAMILY_REVOKED", ip_addr, now)
                    .await?;
                self.record_event_persisted(AuthSecurityAudit {
                    event_type: "REFRESH_REUSE_FAMILY_REVOKED".to_string(),
                    operator_id: Some(operator_id),
                    ip_addr: ip_addr.to_string(),
                    detail_redacted: format!(
                        "family_id={family_id} revoked_sessions={revoked} reason=refresh_replay_after_grace"
                    ),
                    created_at: now,
                })
                .await;
                if let Some(hook) = &self.p0_alert_hook {
                    hook(&format!(
                        "P0 REFRESH_REUSE_FAMILY_REVOKED family_id={family_id} ip={ip_addr}"
                    ));
                }
                Ok(RefreshOutcome::ReuseAttackFamilyRevoked {
                    family_id,
                    sessions_revoked: revoked,
                })
            }
            MatchKind::Current(session_id) => {
                let new_refresh = random_token(32);
                let new_csrf = random_token(24);
                let new_refresh_hash = self.hash_refresh_token(&new_refresh)?;
                let access_expires_at = now + Duration::minutes(self.config.access_ttl_mins);

                let (family_id, operator_id, username, session_expires_at, prev_hash) = {
                    let guard = self
                        .sessions
                        .read()
                        .map_err(|_| AppError::Internal("session lock poisoned".to_string()))?;
                    let rec = guard.get(&session_id).ok_or_else(|| {
                        AppError::Unauthorized("session missing during rotate".to_string())
                    })?;
                    (
                        rec.family_id,
                        rec.operator_id,
                        rec.username.clone(),
                        rec.expires_at,
                        rec.refresh_token_hash,
                    )
                };

                let new_access = self.sign_access(&AccessClaims {
                    session_id,
                    family_id,
                    operator_id,
                    username,
                    iat: now.timestamp(),
                    exp: access_expires_at.timestamp(),
                })?;

                let grace_until = now + Duration::seconds(self.config.grace_window_secs);
                if let Some(db) = &self.db {
                    db.update_session_rotation(
                        session_id,
                        &new_refresh_hash,
                        &prev_hash,
                        grace_until,
                        now,
                    )
                    .await?;
                }
                if let Some(cache) = &self.cache {
                    let cached = CachedGraceBundle {
                        session_id,
                        family_id,
                        access_token: SecretString::new(new_access.clone()),
                        refresh_token: SecretString::new(new_refresh.clone()),
                        csrf_token: new_csrf.clone(),
                        access_expires_at,
                        session_expires_at,
                    };
                    if let Ok(raw) = serde_json::to_string(&cached) {
                        let ttl = (self.config.grace_window_secs.max(1) + 2) as u64;
                        let _ = cache
                            .set_raw(&format!("auth:grace:{session_id}"), &raw, ttl)
                            .await;
                    }
                }
                {
                    let mut guard = self
                        .sessions
                        .write()
                        .map_err(|_| AppError::Internal("session lock poisoned".to_string()))?;
                    let rec = guard.get_mut(&session_id).ok_or_else(|| {
                        AppError::Unauthorized("session missing during write".to_string())
                    })?;
                    rec.prev_refresh_token_hash = Some(prev_hash);
                    rec.prev_token_grace_until = Some(grace_until);
                    rec.refresh_token_hash = new_refresh_hash;
                    rec.grace_access_token = Some(SecretString::new(new_access.clone()));
                    rec.grace_refresh_token = Some(SecretString::new(new_refresh.clone()));
                    rec.grace_csrf_token = Some(new_csrf.clone());
                    rec.last_seen_at = now;
                }

                Ok(RefreshOutcome::Rotated(IssuedSessionBundle {
                    session_id,
                    family_id,
                    access_token: SecretString::new(new_access),
                    refresh_token: SecretString::new(new_refresh),
                    csrf_token: new_csrf,
                    access_expires_at,
                    session_expires_at,
                    grace_reused: false,
                }))
            }
        }
    }

    /// Mark a session idle-locked (`is_locked = true`).
    pub fn lock_session(&self, session_id: Uuid, now: DateTime<Utc>) -> AppResult<()> {
        let mut guard = self
            .sessions
            .write()
            .map_err(|_| AppError::Internal("session lock poisoned".to_string()))?;
        let rec = guard
            .get_mut(&session_id)
            .ok_or_else(|| AppError::NotFound("session not found".to_string()))?;
        if rec.revoked_at.is_some() {
            return Err(AppError::Unauthorized(
                "cannot lock revoked session".to_string(),
            ));
        }
        rec.is_locked = true;
        rec.last_seen_at = now;
        Ok(())
    }

    /// Clear idle-lock on an active session (`is_locked = false`).
    pub fn unlock_session(&self, session_id: Uuid, now: DateTime<Utc>) -> AppResult<()> {
        let mut guard = self
            .sessions
            .write()
            .map_err(|_| AppError::Internal("session lock poisoned".to_string()))?;
        let rec = guard
            .get_mut(&session_id)
            .ok_or_else(|| AppError::NotFound("session not found".to_string()))?;
        if rec.revoked_at.is_some() {
            return Err(AppError::Unauthorized(
                "cannot unlock revoked session".to_string(),
            ));
        }
        rec.is_locked = false;
        rec.last_seen_at = now;
        Ok(())
    }

    /// Mark a session idle-locked and persist to PostgreSQL when configured.
    pub async fn lock_session_persisted(
        &self,
        session_id: Uuid,
        now: DateTime<Utc>,
    ) -> AppResult<()> {
        self.lock_session(session_id, now)?;
        if let Some(db) = &self.db {
            db.set_session_locked(session_id, true, now).await?;
        }
        Ok(())
    }

    /// Clear idle-lock on an active session and persist to PostgreSQL when configured.
    pub async fn unlock_session_persisted(
        &self,
        session_id: Uuid,
        now: DateTime<Utc>,
    ) -> AppResult<()> {
        self.unlock_session(session_id, now)?;
        if let Some(db) = &self.db {
            db.set_session_locked(session_id, false, now).await?;
        }
        Ok(())
    }

    /// Revoke a single session and record its fast-revocation marker in Valkey + PostgreSQL.
    pub async fn revoke_session(
        &self,
        session_id: Uuid,
        reason: &str,
        now: DateTime<Utc>,
    ) -> AppResult<()> {
        {
            let mut guard = self
                .sessions
                .write()
                .map_err(|_| AppError::Internal("session lock poisoned".to_string()))?;
            if let Some(rec) = guard.get_mut(&session_id) {
                rec.revoked_at = Some(now);
                rec.revoke_reason = Some(reason.to_string());
            }
        }
        if let Some(db) = &self.db {
            db.revoke_session(session_id, reason, now).await?;
        }
        if let Some(cache) = &self.cache {
            let ttl_secs = (self.config.session_ttl_hours * 3600).max(900) as u64;
            cache
                .set_raw(&format!("auth:revoked:{session_id}"), "1", ttl_secs)
                .await?;
        }
        Ok(())
    }

    /// Revoke all sessions belonging to `family_id` (used on refresh-reuse theft detection).
    pub async fn revoke_family(
        &self,
        family_id: Uuid,
        reason: &str,
        _ip_addr: &str,
        now: DateTime<Utc>,
    ) -> AppResult<usize> {
        let ids: Vec<Uuid> = {
            let mut guard = self
                .sessions
                .write()
                .map_err(|_| AppError::Internal("session lock poisoned".to_string()))?;
            let mut affected = Vec::new();
            for rec in guard.values_mut() {
                if rec.family_id == family_id {
                    rec.revoked_at = Some(now);
                    rec.revoke_reason = Some(reason.to_string());
                    affected.push(rec.session_id);
                }
            }
            affected
        };
        if let Some(db) = &self.db {
            let _ = db.revoke_family(family_id, reason, now).await?;
        }
        if let Some(cache) = &self.cache {
            let ttl_secs = (self.config.session_ttl_hours * 3600).max(900) as u64;
            for sid in &ids {
                cache
                    .set_raw(&format!("auth:revoked:{sid}"), "1", ttl_secs)
                    .await?;
            }
        }
        Ok(ids.len())
    }

    /// Revoke all active sessions except `keep_session_id`.
    pub async fn revoke_others(
        &self,
        keep_session_id: Uuid,
        now: DateTime<Utc>,
    ) -> AppResult<usize> {
        let ids: Vec<Uuid> = {
            let guard = self
                .sessions
                .read()
                .map_err(|_| AppError::Internal("session lock poisoned".to_string()))?;
            guard
                .values()
                .filter(|r| r.session_id != keep_session_id && r.revoked_at.is_none())
                .map(|r| r.session_id)
                .collect()
        };
        for sid in &ids {
            self.revoke_session(*sid, "REVOKE_OTHERS", now).await?;
        }
        Ok(ids.len())
    }

    /// Revoke every active session across all devices (`tf-cli auth revoke-all`).
    pub async fn revoke_all(&self, reason: &str, now: DateTime<Utc>) -> AppResult<usize> {
        let ids: Vec<Uuid> = {
            let guard = self
                .sessions
                .read()
                .map_err(|_| AppError::Internal("session lock poisoned".to_string()))?;
            guard
                .values()
                .filter(|r| r.revoked_at.is_none())
                .map(|r| r.session_id)
                .collect()
        };
        for sid in &ids {
            self.revoke_session(*sid, reason, now).await?;
        }
        Ok(ids.len())
    }

    /// List all non-revoked active sessions with zero secret material.
    pub fn list_active_sessions(
        &self,
        current_session_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> AppResult<Vec<SessionSummary>> {
        let guard = self
            .sessions
            .read()
            .map_err(|_| AppError::Internal("session lock poisoned".to_string()))?;
        let mut out: Vec<SessionSummary> = guard
            .values()
            .filter(|r| r.revoked_at.is_none() && now < r.expires_at)
            .map(|r| SessionSummary {
                session_id: r.session_id,
                family_id: r.family_id,
                device_label: r.device_label.clone(),
                user_agent_short: r.user_agent_short.clone(),
                ip_addr: r.ip_addr.clone(),
                is_locked: r.is_locked,
                auth_method: r.auth_method.clone(),
                last_seen_at: r.last_seen_at,
                expires_at: r.expires_at,
                is_current: current_session_id == Some(r.session_id),
            })
            .collect();
        out.sort_by_key(|a| std::cmp::Reverse(a.last_seen_at));
        Ok(out)
    }

    /// Return redacted security events emitted by session operations.
    pub fn security_events(&self) -> AppResult<Vec<AuthSecurityAudit>> {
        let guard = self
            .events
            .read()
            .map_err(|_| AppError::Internal("events lock poisoned".to_string()))?;
        Ok(guard.clone())
    }

    /// Record an external security event into the append-only audit log (in-memory only).
    pub fn record_event(&self, event: AuthSecurityAudit) {
        self.push_event(event);
    }

    /// Record an external security event into both memory and immutable PostgreSQL `auth_security_events`.
    pub async fn record_event_persisted(&self, event: AuthSecurityAudit) {
        if let Some(db) = &self.db
            && let Err(err) = db.append_security_event(&event).await
        {
            tracing::warn!(error = %err, event_type = %event.event_type, "failed to persist auth_security_events row");
        }
        self.push_event(event);
    }

    /// Return the attached PostgreSQL repository, if configured.
    #[must_use]
    pub fn pg_repo(&self) -> Option<&AuthPgRepository> {
        self.db.as_ref()
    }

    fn push_event(&self, event: AuthSecurityAudit) {
        if let Ok(mut guard) = self.events.write() {
            guard.push(event);
        }
    }

    fn sign_access(&self, claims: &AccessClaims) -> AppResult<String> {
        let payload = serde_json::to_vec(claims)
            .map_err(|e| AppError::Internal(format!("serialize claims failed: {e}")))?;
        let payload_b64 = URL_SAFE_NO_PAD.encode(payload);
        let sig_input = format!("tfv1.{payload_b64}");
        let mut mac = HmacSha256::new_from_slice(&self.signing_key)
            .map_err(|e| AppError::Internal(format!("hmac init failed: {e}")))?;
        mac.update(sig_input.as_bytes());
        let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
        Ok(format!("{sig_input}.{sig_b64}"))
    }

    fn decode_and_verify_access(&self, token: &str, now: DateTime<Utc>) -> AppResult<AccessClaims> {
        verify_access_with_key(&self.signing_key, token, now)
    }

    fn hash_refresh_token(&self, token: &str) -> AppResult<[u8; 32]> {
        let mut mac = HmacSha256::new_from_slice(&self.pepper_key)
            .map_err(|e| AppError::Internal(format!("hmac init failed: {e}")))?;
        mac.update(token.as_bytes());
        let bytes = mac.finalize().into_bytes();
        let mut out = [0_u8; 32];
        out.copy_from_slice(&bytes);
        Ok(out)
    }
}

fn verify_access_with_key(
    signing_key: &[u8; 32],
    token: &str,
    now: DateTime<Utc>,
) -> AppResult<AccessClaims> {
    let mut parts = token.split('.');
    let (Some(ver), Some(payload_b64), Some(sig_b64), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(AppError::Unauthorized("malformed access token".to_string()));
    };
    if ver != "tfv1" {
        return Err(AppError::Unauthorized(
            "unsupported access token version".to_string(),
        ));
    }
    let sig_input = format!("{ver}.{payload_b64}");
    let mut mac = HmacSha256::new_from_slice(signing_key)
        .map_err(|e| AppError::Internal(format!("hmac init failed: {e}")))?;
    mac.update(sig_input.as_bytes());
    let expected = mac.finalize().into_bytes();
    let provided = URL_SAFE_NO_PAD
        .decode(sig_b64)
        .map_err(|_| AppError::Unauthorized("invalid access token signature".to_string()))?;
    if provided.len() != expected.len() || !bool::from(provided.ct_eq(&expected)) {
        return Err(AppError::Unauthorized(
            "access token signature mismatch".to_string(),
        ));
    }
    let raw = URL_SAFE_NO_PAD
        .decode(payload_b64)
        .map_err(|_| AppError::Unauthorized("invalid access token payload".to_string()))?;
    let claims: AccessClaims = serde_json::from_slice(&raw)
        .map_err(|_| AppError::Unauthorized("invalid access token claims".to_string()))?;
    if now.timestamp() >= claims.exp {
        return Err(AppError::Unauthorized("access token expired".to_string()));
    }
    Ok(claims)
}

fn random_token(num_bytes: usize) -> String {
    let mut buf = vec![0_u8; num_bytes];
    OsRng.fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(buf)
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use app_cache::InMemoryCache;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn normal_rotation_and_race30_grace_vs_replay_family_revocation() {
        let cache = Arc::new(InMemoryCache::default());
        let p0_hits = Arc::new(AtomicUsize::new(0));
        let p0_clone = Arc::clone(&p0_hits);
        let store = SessionStore::new(
            &SecretString::new("test-auth-master-signing-secret-32b"),
            SessionStoreConfig::default(),
            Some(cache),
        )
        .with_p0_alert_hook(Arc::new(move |_| {
            p0_clone.fetch_add(1, Ordering::SeqCst);
        }));

        let t0 = Utc::now();
        let op_id = Uuid::now_v7();
        let b1 = store
            .issue_session(op_id, "owner", "Mac Studio", "Chrome 134", "127.0.0.1", t0)
            .unwrap();

        // Cookie attributes enforce HttpOnly; Secure; SameSite=Strict; Path=/
        let cookies = store.format_set_cookie_headers(&b1);
        assert!(cookies[0].contains("HttpOnly; Secure; SameSite=Strict; Path=/"));
        assert!(cookies[1].contains("HttpOnly; Secure; SameSite=Strict; Path=/"));
        assert!(cookies[2].contains("SameSite=Strict; Secure; Path=/"));

        // Verify valid access token
        let (claims, locked) = store
            .verify_access(b1.access_token.expose(), t0 + Duration::seconds(10))
            .await
            .unwrap();
        assert_eq!(claims.operator_id, op_id);
        assert!(!locked);

        // Tab 1 rotates refresh token cleanly at t0 + 20s
        let t1 = t0 + Duration::seconds(20);
        let b2 = match store
            .rotate_refresh(b1.refresh_token.expose(), "127.0.0.1", t1)
            .await
            .unwrap()
        {
            RefreshOutcome::Rotated(b) => b,
            RefreshOutcome::ReuseAttackFamilyRevoked { .. } => panic!("unexpected revoke"),
        };
        assert!(!b2.grace_reused);
        assert_ne!(b1.refresh_token.expose(), b2.refresh_token.expose());

        // RACE-30: Tab 2 hits with old b1 refresh token within 5s grace (t1 + 3s) -> idempotent success!
        let b2_grace = match store
            .rotate_refresh(
                b1.refresh_token.expose(),
                "127.0.0.1",
                t1 + Duration::seconds(3),
            )
            .await
            .unwrap()
        {
            RefreshOutcome::Rotated(b) => b,
            RefreshOutcome::ReuseAttackFamilyRevoked { .. } => {
                panic!("RACE-30 grace window should not revoke")
            }
        };
        assert!(b2_grace.grace_reused);
        assert_eq!(b2_grace.refresh_token.expose(), b2.refresh_token.expose());
        assert_eq!(p0_hits.load(Ordering::SeqCst), 0);

        // Replay of old b1 token at t1 + 5.1s (after grace) -> revokes ENTIRE family + fires P0!
        let t_replay = t1 + Duration::milliseconds(5_100);
        match store
            .rotate_refresh(b1.refresh_token.expose(), "198.51.100.7", t_replay)
            .await
            .unwrap()
        {
            RefreshOutcome::ReuseAttackFamilyRevoked {
                family_id,
                sessions_revoked,
            } => {
                assert_eq!(family_id, b1.family_id);
                assert_eq!(sessions_revoked, 1);
            }
            RefreshOutcome::Rotated(_) => panic!("expected family revocation on replay > 5s"),
        }
        assert_eq!(p0_hits.load(Ordering::SeqCst), 1);

        // Both tabs' access tokens are now rejected immediately via Valkey fast revocation
        assert!(
            store
                .verify_access(b2.access_token.expose(), t_replay + Duration::seconds(1))
                .await
                .is_err()
        );
        let events = store.security_events().unwrap();
        assert!(
            events
                .iter()
                .any(|e| e.event_type == "REFRESH_REUSE_FAMILY_REVOKED")
        );
    }

    #[tokio::test]
    async fn csrf_double_submit_and_idle_lock_toggling() {
        let store = SessionStore::new(
            &SecretString::new("test-auth-csrf-lock-secret"),
            SessionStoreConfig::default(),
            None,
        );
        assert!(SessionStore::verify_csrf_double_submit(
            Some("tok-abc-123"),
            Some("tok-abc-123")
        ));
        assert!(!SessionStore::verify_csrf_double_submit(
            Some("tok-abc-123"),
            Some("tok-abc-999")
        ));
        assert!(!SessionStore::verify_csrf_double_submit(
            Some("tok-abc-123"),
            None
        ));

        let now = Utc::now();
        let b = store
            .issue_session(Uuid::now_v7(), "owner", "iPad", "Safari", "10.0.0.2", now)
            .unwrap();
        store.lock_session(b.session_id, now).unwrap();
        let (_, locked) = store
            .verify_access(b.access_token.expose(), now)
            .await
            .unwrap();
        assert!(locked);

        store.unlock_session(b.session_id, now).unwrap();
        let (_, locked_after) = store
            .verify_access(b.access_token.expose(), now)
            .await
            .unwrap();
        assert!(!locked_after);
    }
}
