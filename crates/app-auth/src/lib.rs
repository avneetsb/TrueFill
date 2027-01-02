//! Zero-container hexagonal single-owner authentication (Argon2id password hashes or dev
//! plaintext, SHA-256 constant-time comparisons, versioned HMAC session cookies, Bearer tokens,
//! CSRF `Origin` checks, and `X-API-Key` header) enforced across all `/api/*` endpoints.
//!
//! Designed behind the [`AuthProvider`] port so multi-user OIDC can be swapped in cleanly later.

/// Scoped read-only `tf_ak_*` API key authenticator (`tf-p5-f1-t07`).
pub mod api_keys;
/// Progressive brute-force lockout governor (`tf-p5-f1-t06`).
pub mod lockout;
/// Durable PostgreSQL 17 repository for auth, sessions, passkeys, API keys & preferences.
pub mod pg_store;
/// Rotating dual-cookie `SessionStore` with `RACE-30` 5s grace (`tf-p5-f1-t03`).
pub mod session_store;
/// Vault-independent Argon2id + `XChaCha20-Poly1305` TOTP & recovery codes (`tf-p5-f1-t04`).
pub mod totp_mfa;
/// Pure-Rust WebAuthn / FIDO2 passkey ceremony handler (`tf-p5-f1-t05`).
pub mod webauthn;

use app_cache::CacheStore;
use app_config::AppConfig;
use app_core::{AppError, AppResult, SecretString};
use app_http::ApiError;
use argon2::{
    Argon2,
    password_hash::{
        PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng,
        rand_core::RngCore as _,
    },
};
use axum::{
    extract::{Request, State},
    http::{HeaderMap, Method},
    middleware::Next,
    response::Response,
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::{Arc, LazyLock};
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

/// Per-process CSPRNG key used exclusively for keyed constant-time equality digests
/// so plaintext tokens/keys are never hashed with bare unkeyed SHA-256.
static PROCESS_EQ_KEY: LazyLock<[u8; 32]> = LazyLock::new(|| {
    let mut key = [0_u8; 32];
    OsRng.fill_bytes(&mut key);
    key
});

/// Cookie name used for browser session tokens.
pub const SESSION_COOKIE_NAME: &str = "app_session";

/// Hash a plaintext password with Argon2id and a CSPRNG salt (PHC string format).
pub fn hash_password(password: &str) -> AppResult<String> {
    if password.is_empty() {
        return Err(AppError::Validation("password cannot be empty".to_string()));
    }
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("argon2 hash failed: {e}")))
}

fn ct_eq_mac(a: &str, b: &str) -> bool {
    let mac_digest = |input: &str| {
        HmacSha256::new_from_slice(&*PROCESS_EQ_KEY)
            .ok()
            .map(|mut m| {
                m.update(input.as_bytes());
                m.finalize().into_bytes()
            })
    };
    match (mac_digest(a), mac_digest(b)) {
        (Some(da), Some(db)) => da.ct_eq(&db).into(),
        _ => a.as_bytes().ct_eq(b.as_bytes()).into(),
    }
}

/// Compute a stable hex fingerprint for a session token (used for Redis logout revocation keys).
#[must_use]
pub fn token_fingerprint(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

/// Build the cache key marking a revoked session token.
#[must_use]
pub fn revoked_session_cache_key(token: &str) -> String {
    format!("auth:revoked:{}", token_fingerprint(token))
}

/// Authenticated identity attached to request extensions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthPrincipal {
    /// Authenticated subject (owner username).
    pub subject: String,
    /// Authentication mechanism (`session` or `api_key`).
    pub method: String,
    /// Expiration timestamp (UTC) for session tokens.
    pub expires_at: Option<DateTime<Utc>>,
}

/// Hexagonal port for credential verification and token management.
pub trait AuthProvider: Send + Sync {
    /// Verify username/password and issue a signed session token.
    fn login(&self, username: &str, password: &str) -> AppResult<(String, AuthPrincipal)>;
    /// Verify a signed session token (from cookie or `Authorization: Bearer`).
    fn verify_session(&self, token: &str) -> AppResult<AuthPrincipal>;
    /// Verify a static personal API key (`X-API-Key`).
    fn verify_api_key(&self, key: &str) -> AppResult<AuthPrincipal>;
    /// Optional master signing key for validating auth `tf_access` dual-cookie sessions across
    /// downstream services (`ml-service`, `factory-control`) without extra middleware plumbing.
    fn session_signing_key(&self) -> Option<&SecretString> {
        None
    }
}

/// Zero-container single-owner [`AuthProvider`] backed by Argon2id, SHA-256 constant-time
/// checks, and versioned HMAC-SHA256 session tokens.
#[derive(Clone)]
pub struct SingleOwnerAuth {
    username: String,
    password: SecretString,
    password_hash: Option<SecretString>,
    api_key: SecretString,
    signing_key: SecretString,
    session_version: u32,
    ttl_secs: u64,
}

impl SingleOwnerAuth {
    /// Build from [`AppConfig`].
    #[must_use]
    pub fn from_config(config: &AppConfig) -> Self {
        Self {
            username: config.owner_username.clone(),
            password: config.owner_password.clone(),
            password_hash: config.owner_password_hash.clone(),
            api_key: config.owner_api_key.clone(),
            signing_key: config.auth_signing_key.clone(),
            session_version: config.auth_session_version,
            ttl_secs: config.auth_session_ttl_secs,
        }
    }

    fn verify_password(&self, candidate: &str) -> bool {
        if candidate.is_empty() {
            return false;
        }
        if let Some(phc) = self.password_hash.as_ref()
            && !phc.expose().trim().is_empty()
        {
            let Ok(parsed) = PasswordHash::new(phc.expose()) else {
                return false;
            };
            return Argon2::default()
                .verify_password(candidate.as_bytes(), &parsed)
                .is_ok();
        }
        if self.password.expose().is_empty() {
            return false;
        }
        ct_eq_mac(candidate, self.password.expose())
    }

    fn sign(&self, payload: &str) -> AppResult<String> {
        if self.signing_key.expose().is_empty() {
            return Err(AppError::Config(
                "AUTH_SIGNING_KEY cannot be empty".to_string(),
            ));
        }
        let mut mac = HmacSha256::new_from_slice(self.signing_key.expose().as_bytes())
            .map_err(|e| AppError::Internal(format!("hmac init failed: {e}")))?;
        mac.update(payload.as_bytes());
        Ok(URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
    }

    /// Async login wrapper that offloads CPU-intensive Argon2id verification to
    /// `tokio::task::spawn_blocking` so worker threads are never starved.
    pub async fn login_async(
        &self,
        username: &str,
        password: &str,
    ) -> AppResult<(String, AuthPrincipal)> {
        let auth = self.clone();
        let user = username.to_string();
        let pass = password.to_string();
        tokio::task::spawn_blocking(move || auth.login(&user, &pass))
            .await
            .map_err(|e| AppError::Internal(format!("auth worker task failed: {e}")))?
    }
}

impl AuthProvider for SingleOwnerAuth {
    fn login(&self, username: &str, password: &str) -> AppResult<(String, AuthPrincipal)> {
        let user_ok = !self.username.is_empty() && ct_eq_mac(username, &self.username);
        let pass_ok = self.verify_password(password);
        if !(user_ok && pass_ok) {
            return Err(AppError::Unauthorized("invalid credentials".to_string()));
        }

        let ttl = i64::try_from(self.ttl_secs).unwrap_or(86_400);
        let expires_at = Utc::now() + Duration::seconds(ttl);
        let payload = format!(
            "{}:{}:{}",
            self.username,
            self.session_version,
            expires_at.timestamp()
        );
        let encoded_payload = URL_SAFE_NO_PAD.encode(payload.as_bytes());
        let sig = self.sign(&encoded_payload)?;
        let token = format!("{encoded_payload}.{sig}");
        let principal = AuthPrincipal {
            subject: self.username.clone(),
            method: "session".to_string(),
            expires_at: Some(expires_at),
        };
        Ok((token, principal))
    }

    fn verify_session(&self, token: &str) -> AppResult<AuthPrincipal> {
        let Some((encoded_payload, provided_sig)) = token.split_once('.') else {
            return Err(AppError::Unauthorized(
                "malformed session token".to_string(),
            ));
        };
        let expected_sig = self.sign(encoded_payload)?;
        if !ct_eq_mac(provided_sig, &expected_sig) {
            return Err(AppError::Unauthorized(
                "invalid session signature".to_string(),
            ));
        }

        let decoded = URL_SAFE_NO_PAD
            .decode(encoded_payload)
            .map_err(|_| AppError::Unauthorized("invalid token encoding".to_string()))?;
        let text = String::from_utf8(decoded)
            .map_err(|_| AppError::Unauthorized("invalid token utf8".to_string()))?;
        let parts: Vec<&str> = text.rsplitn(3, ':').collect();
        if parts.len() != 3 {
            return Err(AppError::Unauthorized("malformed token claims".to_string()));
        }
        let exp_ts: i64 = parts[0]
            .parse()
            .map_err(|_| AppError::Unauthorized("invalid token expiry".to_string()))?;
        let version: u32 = parts[1]
            .parse()
            .map_err(|_| AppError::Unauthorized("invalid token version".to_string()))?;
        let subject = parts[2];

        if version != self.session_version {
            return Err(AppError::Unauthorized("session revoked".to_string()));
        }
        let expires_at = DateTime::<Utc>::from_timestamp(exp_ts, 0)
            .ok_or_else(|| AppError::Unauthorized("invalid expiry timestamp".to_string()))?;
        if expires_at <= Utc::now() {
            return Err(AppError::Unauthorized("session expired".to_string()));
        }

        Ok(AuthPrincipal {
            subject: subject.to_string(),
            method: "session".to_string(),
            expires_at: Some(expires_at),
        })
    }

    fn verify_api_key(&self, key: &str) -> AppResult<AuthPrincipal> {
        let expected = self.api_key.expose();
        if key.is_empty() || expected.is_empty() || !ct_eq_mac(key, expected) {
            return Err(AppError::Unauthorized("invalid api key".to_string()));
        }
        Ok(AuthPrincipal {
            subject: self.username.clone(),
            method: "api_key".to_string(),
            expires_at: None,
        })
    }

    fn session_signing_key(&self) -> Option<&SecretString> {
        (!self.signing_key.expose().is_empty()).then_some(&self.signing_key)
    }
}

fn extract_origin_host_and_scheme(raw: &str) -> Option<(&str, &str)> {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("https://") {
        let host = rest.split('/').next().unwrap_or("");
        return (!host.is_empty()).then_some(("https", host));
    }
    if let Some(rest) = trimmed.strip_prefix("http://") {
        let host = rest.split('/').next().unwrap_or("");
        return (!host.is_empty()).then_some(("http", host));
    }
    None
}

fn validate_csrf_origin(method: &Method, headers: &HeaderMap) -> AppResult<()> {
    let is_mutation = matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    if !is_mutation {
        return Ok(());
    }
    let expected_host = headers
        .get("x-forwarded-host")
        .and_then(|v| v.to_str().ok())
        .or_else(|| headers.get("host").and_then(|v| v.to_str().ok()))
        .unwrap_or("");
    let expected_scheme = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .map(str::trim);

    if let Some(origin) = headers.get("origin").and_then(|v| v.to_str().ok()) {
        let Some((origin_scheme, origin_host)) = extract_origin_host_and_scheme(origin) else {
            return Err(AppError::Forbidden(
                "invalid origin header on state-changing request".to_string(),
            ));
        };
        if let Some(proto) = expected_scheme
            && !origin_scheme.eq_ignore_ascii_case(proto)
        {
            return Err(AppError::Forbidden(
                "cross-scheme state-changing request rejected".to_string(),
            ));
        }
        if !expected_host.is_empty() && !origin_host.eq_ignore_ascii_case(expected_host) {
            return Err(AppError::Forbidden(
                "cross-origin state-changing request rejected".to_string(),
            ));
        }
        return Ok(());
    }

    if let Some(referer) = headers.get("referer").and_then(|v| v.to_str().ok()) {
        let Some((ref_scheme, ref_host)) = extract_origin_host_and_scheme(referer) else {
            return Err(AppError::Forbidden(
                "invalid referer header on state-changing request".to_string(),
            ));
        };
        if let Some(proto) = expected_scheme
            && !ref_scheme.eq_ignore_ascii_case(proto)
        {
            return Err(AppError::Forbidden(
                "cross-scheme state-changing request rejected".to_string(),
            ));
        }
        if !expected_host.is_empty() && !ref_host.eq_ignore_ascii_case(expected_host) {
            return Err(AppError::Forbidden(
                "cross-origin referer rejected".to_string(),
            ));
        }
        return Ok(());
    }

    if let Some(fetch_site) = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()) {
        if fetch_site.eq_ignore_ascii_case("same-origin") || fetch_site.eq_ignore_ascii_case("none")
        {
            return Ok(());
        }
        return Err(AppError::Forbidden(
            "cross-site state-changing request rejected".to_string(),
        ));
    }

    Ok(())
}

/// Shared middleware state combining [`AuthProvider`] with an optional revocation cache.
#[derive(Clone)]
pub struct AuthMiddlewareState {
    /// Auth verification provider.
    pub auth: Arc<dyn AuthProvider>,
    /// Optional cache used to honor server-side logout token revocations.
    pub revocation_cache: Option<Arc<dyn CacheStore>>,
}

/// Axum middleware enforcing authentication, CSRF origin protection, and optional Redis
/// session revocation on all `/api/*` routes (exempting `/api/v1/auth/login` and public auth routes).
pub async fn require_auth_with_revocation(
    State(state): State<AuthMiddlewareState>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if req.extensions().get::<AuthPrincipal>().is_some() {
        return Ok(next.run(req).await);
    }
    let path = req.uri().path();
    if !path.starts_with("/api/")
        || path == "/api/v1/auth/login"
        || path == "/api/v1/auth/bootstrap-state"
        || path == "/api/v1/auth/setup/init"
        || path == "/api/v1/auth/setup"
        || path == "/api/v1/auth/refresh"
        || path == "/api/v1/auth/recovery-login"
        || path == "/api/v1/auth/verify-forward"
        || path.starts_with("/api/v1/auth/passkey/login/")
        || path.starts_with("/api/v1/brokers/oauth/callback/")
        || path == "/api/v1/webhooks/telegram"
        || path.starts_with("/api/v1/webhooks/oms/")
    {
        return Ok(next.run(req).await);
    }

    let (principal, session_token, auth_session_id) = if let Some(api_key) =
        extract_api_key_header(req.headers())
    {
        (state.auth.verify_api_key(api_key)?, None, None)
    } else if let Some(bearer) = req
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
    {
        (
            state.auth.verify_session(bearer)?,
            Some(bearer.to_string()),
            None,
        )
    } else if let Some(tf_access) = extract_cookie(req.headers(), session_store::ACCESS_COOKIE_NAME)
        && let Some(signing_key) = state.auth.session_signing_key()
    {
        let is_mutation = matches!(
            *req.method(),
            Method::POST | Method::PUT | Method::PATCH | Method::DELETE
        );
        if is_mutation {
            validate_csrf_origin(req.method(), req.headers())?;
            let csrf_cookie = extract_cookie(req.headers(), session_store::CSRF_COOKIE_NAME);
            let csrf_header = req
                .headers()
                .get("x-csrf-token")
                .and_then(|v| v.to_str().ok());
            if !session_store::SessionStore::verify_csrf_double_submit(
                csrf_cookie.as_deref(),
                csrf_header,
            ) {
                return Err(ApiError::new(AppError::Forbidden(
                    "missing or invalid X-CSRF-Token header".to_string(),
                )));
            }
        }
        let claims = session_store::SessionStore::decode_and_verify_access_with_master_key(
            signing_key,
            &tf_access,
            Utc::now(),
        )?;
        let exp = DateTime::<Utc>::from_timestamp(claims.exp, 0);
        (
            AuthPrincipal {
                subject: claims.username,
                method: "auth_session".to_string(),
                expires_at: exp,
            },
            None,
            Some(claims.session_id),
        )
    } else if let Some(cookie_token) = extract_cookie(req.headers(), SESSION_COOKIE_NAME) {
        validate_csrf_origin(req.method(), req.headers())?;
        (
            state.auth.verify_session(&cookie_token)?,
            Some(cookie_token),
            None,
        )
    } else {
        return Err(ApiError::new(AppError::Unauthorized(
            "missing credentials (cookie, Bearer token, or X-API-Key)".to_string(),
        )));
    };

    if let Some(cache) = &state.revocation_cache {
        let rev_key = if let Some(sid) = auth_session_id {
            Some(format!("auth:revoked:{sid}"))
        } else {
            session_token.as_deref().map(revoked_session_cache_key)
        };
        if let Some(key) = rev_key {
            match cache.get_raw(&key).await {
                Ok(Some(_)) => {
                    return Err(ApiError::new(AppError::Unauthorized(
                        "session has been revoked".to_string(),
                    )));
                }
                Ok(None) => {}
                Err(err) => {
                    tracing::warn!(error = %err, "session revocation cache lookup failed");
                }
            }
        }
    }

    req.extensions_mut().insert(principal);
    Ok(next.run(req).await)
}

/// Extract the session token (Bearer header or session cookie) from request headers, if present.
#[must_use]
pub fn extract_session_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .map(ToString::to_string)
        .or_else(|| extract_cookie(headers, SESSION_COOKIE_NAME))
}

/// Axum middleware enforcing authentication and CSRF origin protection on all `/api/*` routes
/// (exempting `/api/v1/auth/login`).
pub async fn require_auth(
    State(auth): State<Arc<dyn AuthProvider>>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if req.extensions().get::<AuthPrincipal>().is_some() {
        return Ok(next.run(req).await);
    }
    let path = req.uri().path();
    if !path.starts_with("/api/")
        || path == "/api/v1/auth/login"
        || path == "/api/v1/auth/bootstrap-state"
        || path == "/api/v1/auth/setup/init"
        || path == "/api/v1/auth/setup"
        || path == "/api/v1/auth/refresh"
        || path == "/api/v1/auth/recovery-login"
        || path == "/api/v1/auth/verify-forward"
        || path.starts_with("/api/v1/auth/passkey/login/")
        || path.starts_with("/api/v1/brokers/oauth/callback/")
        || path == "/api/v1/webhooks/telegram"
        || path.starts_with("/api/v1/webhooks/oms/")
    {
        return Ok(next.run(req).await);
    }

    let principal = if let Some(api_key) = extract_api_key_header(req.headers()) {
        auth.verify_api_key(api_key)?
    } else if let Some(bearer) = req
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
    {
        auth.verify_session(bearer)?
    } else if let Some(cookie_token) = extract_cookie(req.headers(), SESSION_COOKIE_NAME) {
        validate_csrf_origin(req.method(), req.headers())?;
        auth.verify_session(&cookie_token)?
    } else {
        return Err(ApiError::new(AppError::Unauthorized(
            "missing credentials (cookie, Bearer token, or X-API-Key)".to_string(),
        )));
    };

    req.extensions_mut().insert(principal);
    Ok(next.run(req).await)
}

fn extract_api_key_header(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("x-api-key")
        .and_then(|v| v.to_str().ok())
        .or_else(|| {
            headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .and_then(|h| h.strip_prefix("ApiKey "))
        })
}

fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get("cookie")?.to_str().ok()?;
    for pair in raw.split(';') {
        let trimmed = pair.trim();
        if let Some((k, v)) = trimmed.split_once('=')
            && k.trim() == name
        {
            return Some(v.trim().to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;
    use uuid::Uuid;

    fn random_test_secret() -> String {
        format!("test-{}-{}", Uuid::new_v4(), Uuid::new_v4())
    }

    #[test]
    fn login_and_verify_session_round_trip() {
        let mut cfg = AppConfig::for_tests();
        let pass = random_test_secret();
        let sign = random_test_secret();
        cfg.owner_password = SecretString::new(pass.clone());
        cfg.auth_signing_key = SecretString::new(sign);
        let auth = SingleOwnerAuth::from_config(&cfg);
        let (token, principal) = auth.login("owner", &pass).expect("valid login");
        assert_eq!(principal.subject, "owner");
        let verified = auth.verify_session(&token).expect("valid token");
        assert_eq!(verified.subject, "owner");
        let wrong = random_test_secret();
        assert!(auth.login("owner", &wrong).is_err());
        assert!(auth.verify_session("tampered.sig").is_err());
    }

    #[test]
    fn argon2id_hash_login_and_session_revocation() {
        let mut cfg = AppConfig::for_tests();
        let strong = random_test_secret();
        let alt = random_test_secret();
        let hash = hash_password(&strong).expect("hash ok");
        assert!(hash.starts_with("$argon2id$"));
        cfg.owner_password_hash = Some(SecretString::new(hash));
        cfg.auth_signing_key = SecretString::new(random_test_secret());
        let auth = SingleOwnerAuth::from_config(&cfg);
        let (token, _) = auth.login("owner", &strong).expect("argon2 ok");
        assert!(auth.login("owner", &alt).is_err());
        assert!(auth.verify_session(&token).is_ok());

        cfg.auth_session_version += 1;
        let revoked_auth = SingleOwnerAuth::from_config(&cfg);
        assert!(revoked_auth.verify_session(&token).is_err());
    }

    #[test]
    fn csrf_rejects_mismatched_origin_scheme_or_cross_site_on_mutations() {
        let mut headers = HeaderMap::new();
        headers.insert("host", HeaderValue::from_static("app.example.com"));
        headers.insert(
            "origin",
            HeaderValue::from_static("https://evil.example.net"),
        );
        assert!(validate_csrf_origin(&Method::POST, &headers).is_err());
        assert!(validate_csrf_origin(&Method::GET, &headers).is_ok());

        headers.insert(
            "origin",
            HeaderValue::from_static("https://app.example.com"),
        );
        assert!(validate_csrf_origin(&Method::POST, &headers).is_ok());

        headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
        headers.insert("origin", HeaderValue::from_static("http://app.example.com"));
        assert!(validate_csrf_origin(&Method::POST, &headers).is_err());

        headers.remove("origin");
        headers.insert("sec-fetch-site", HeaderValue::from_static("cross-site"));
        assert!(validate_csrf_origin(&Method::POST, &headers).is_err());
    }

    #[test]
    fn verify_api_key_accepts_valid_and_rejects_empty_or_invalid() {
        let mut cfg = AppConfig::for_tests();
        let api_key = random_test_secret();
        cfg.owner_api_key = SecretString::new(api_key.clone());
        let auth = SingleOwnerAuth::from_config(&cfg);
        assert!(auth.verify_api_key(&api_key).is_ok());
        assert!(auth.verify_api_key("").is_err());
        assert!(auth.verify_api_key(&random_test_secret()).is_err());

        cfg.owner_api_key = SecretString::new("");
        let empty_auth = SingleOwnerAuth::from_config(&cfg);
        assert!(empty_auth.verify_api_key("").is_err());
    }

    #[test]
    fn extracts_api_key_from_x_api_key_and_authorization_header() {
        let mut headers = HeaderMap::new();
        headers.insert("x-api-key", HeaderValue::from_static("k-header"));
        assert_eq!(extract_api_key_header(&headers), Some("k-header"));

        let mut authz_headers = HeaderMap::new();
        authz_headers.insert(
            "authorization",
            HeaderValue::from_static("ApiKey k-alertmanager"),
        );
        assert_eq!(
            extract_api_key_header(&authz_headers),
            Some("k-alertmanager")
        );

        let mut bearer_headers = HeaderMap::new();
        bearer_headers.insert("authorization", HeaderValue::from_static("Bearer tok"));
        assert_eq!(extract_api_key_header(&bearer_headers), None);
    }

    #[tokio::test]
    async fn require_auth_middleware_accepts_tf_access_checks_csrf_and_revocation() {
        use axum::{Router, body::Body, http::Request, http::StatusCode, middleware, routing::get};
        use tower::ServiceExt as _;

        let cfg = AppConfig::for_tests();
        let auth: Arc<dyn AuthProvider> = Arc::new(SingleOwnerAuth::from_config(&cfg));
        let cache = Arc::new(app_cache::InMemoryCache::default());
        let mw_state = AuthMiddlewareState {
            auth,
            revocation_cache: Some(cache.clone() as Arc<dyn CacheStore>),
        };
        let app = Router::new()
            .route(
                "/api/v1/probe",
                get(|| async { "ok" }).post(|| async { "posted" }),
            )
            .layer(middleware::from_fn_with_state(
                mw_state,
                require_auth_with_revocation,
            ));

        let store = session_store::SessionStore::new(
            &cfg.auth_signing_key,
            session_store::SessionStoreConfig::default(),
            None,
        );
        let bundle = store
            .issue_session(
                uuid::Uuid::now_v7(),
                "owner",
                "Mac",
                "Chrome · macOS",
                "127.0.0.1",
                Utc::now(),
            )
            .expect("issue session");
        let cookie_hdr = format!(
            "{}={}; {}={}",
            session_store::ACCESS_COOKIE_NAME,
            bundle.access_token.expose(),
            session_store::CSRF_COOKIE_NAME,
            bundle.csrf_token
        );

        let get_ok = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/probe")
                    .header("cookie", &cookie_hdr)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(get_ok.status(), StatusCode::OK);

        let post_no_csrf = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/probe")
                    .header("cookie", &cookie_hdr)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(post_no_csrf.status(), StatusCode::FORBIDDEN);

        let post_ok = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/probe")
                    .header("cookie", &cookie_hdr)
                    .header("x-csrf-token", &bundle.csrf_token)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(post_ok.status(), StatusCode::OK);

        cache
            .set_raw(&format!("auth:revoked:{}", bundle.session_id), "1", 3600)
            .await
            .expect("revoke");
        let revoked_get = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/probe")
                    .header("cookie", &cookie_hdr)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(revoked_get.status(), StatusCode::UNAUTHORIZED);
    }
}
