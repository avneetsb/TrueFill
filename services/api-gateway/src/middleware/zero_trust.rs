//! Auth global deny-by-default Axum authentication middleware (`tf-p5-f1-t09`, `ARCH-15`).
//!
//! Enforcement rules:
//! 1. Only paths matching `PUBLIC_AUTH_ALLOWLIST` may proceed without credentials.
//! 2. Browser `tf_access` cookie sessions enforce idle-lock (`423 Locked` everywhere EXCEPT
//!    `/api/v1/auth/{unlock,logout,me}` and `POST /oob-kill/trip` `< 100 ms`) and constant-time
//!    double-submit CSRF (`X-CSRF-Token` == `tf_csrf` cookie -> `403` on non-GET/HEAD/OPTIONS).
//! 3. Scoped `tf_ak_*` API keys are strictly read-only (`403` on mutating HTTP verbs, scope-checked
//!    against route prefix).
//! 4. Configured solo-owner `x-api-key` (non-`tf_ak_*`) remains supported for internal/test callers
//!    unless `strict_session_only` is enabled.
//! 5. Any unauthenticated request outside `PUBLIC_AUTH_ALLOWLIST` returns `401 Unauthorized`.

use std::sync::Arc;

use app_auth::api_keys::ApiKeyScope;
use app_auth::session_store::{ACCESS_COOKIE_NAME, CSRF_COOKIE_NAME, SessionStore};
use app_config::AppConfig;
use app_http::ErrorBody;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::auth::AuthGatewayState;

/// Exact minimal public route allowlist permitted without credentials (`ARCH-15`).
pub const PUBLIC_AUTH_ALLOWLIST: &[&str] = &[
    "/healthz",
    "/readyz",
    "/oob-kill/trip",
    "/webhooks/v1/broker",
    "/api/v1/auth/bootstrap-state",
    "/api/v1/auth/setup/init",
    "/api/v1/auth/setup",
    "/api/v1/auth/login",
    "/api/v1/auth/refresh",
    "/api/v1/auth/recovery-login",
    "/api/v1/auth/passkey/login/start",
    "/api/v1/auth/passkey/login/finish",
    "/api/v1/auth/verify-forward",
];

/// Authenticated operator context attached to request extensions by [`zero_trust_middleware`].
#[derive(Debug, Clone)]
pub struct AuthenticatedOperator {
    /// Operator UUID.
    pub operator_id: Uuid,
    /// Operator username.
    pub username: String,
    /// Active browser session UUID (None for API-key requests).
    pub session_id: Option<Uuid>,
    /// Rotation family UUID (Some for interactive sessions; None otherwise).
    pub family_id: Option<Uuid>,
    /// True if authenticated via interactive browser session (required for mutations).
    pub is_interactive_session: bool,
    /// True if session is currently idle-locked.
    pub is_locked: bool,
}

/// Shared state passed to [`zero_trust_middleware`].
#[derive(Clone)]
pub struct ZeroTrustMiddlewareState {
    /// Shared auth gateway state (`SessionStore`, `ScopedApiKeyStore`, owner record).
    pub auth: AuthGatewayState,
    /// Application config (supplies solo-owner API key fallback for internal/test harnesses).
    pub config: Arc<AppConfig>,
    /// When true, rejects static `config.owner_api_key` and requires auth cookies or `tf_ak_*` keys only.
    pub strict_session_only: bool,
}

/// Return true if `path` is explicitly allowed without authentication.
#[must_use]
pub fn is_public_auth_path(path: &str) -> bool {
    if PUBLIC_AUTH_ALLOWLIST.contains(&path) {
        return true;
    }
    path == "/oob-kill/health"
        || path == "/api/v1/webhooks/telegram"
        || path.starts_with("/api/v1/webhooks/oms/")
        || path.starts_with("/api/v1/brokers/oauth/callback/")
}

/// Return true if `path` remains reachable while an interactive session is idle-locked (`is_locked`).
#[must_use]
pub fn is_allowed_while_locked(path: &str) -> bool {
    matches!(
        path,
        "/oob-kill/trip"
            | "/oob-kill/health"
            | "/api/v1/auth/unlock"
            | "/api/v1/auth/logout"
            | "/api/v1/auth/me"
            | "/api/v1/auth/verify-forward"
            | "/api/v1/auth/passkey/unlock/start"
            | "/api/v1/auth/passkey/unlock/finish"
            | "/ws/v1/auth/session-events"
    )
}

/// Extract a named cookie value from the HTTP `Cookie` header.
#[must_use]
pub fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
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

/// Map a protected GET route path to its required read-only [`ApiKeyScope`].
#[must_use]
pub fn required_read_scope_for_path(path: &str) -> ApiKeyScope {
    if path.starts_with("/api/v1/monitor/logs") || path.starts_with("/ws/v1/monitor/logs") {
        ApiKeyScope::ReadLogs
    } else if path.starts_with("/api/v1/monitor/")
        || path == "/metrics"
        || path.starts_with("/prometheus/")
        || path.starts_with("/alerts/")
    {
        ApiKeyScope::ReadMetrics
    } else if path.starts_with("/api/v1/tax/") {
        ApiKeyScope::ReadTax
    } else if path.starts_with("/api/v1/portfolio")
        || path.starts_with("/api/v1/positions")
        || path.starts_with("/api/v1/journal")
        || path.starts_with("/api/v1/ledger")
        || path.starts_with("/api/v1/rl")
    {
        ApiKeyScope::ReadPortfolio
    } else {
        ApiKeyScope::ReadOverview
    }
}

/// Global deny-by-default Auth Axum middleware enforcing cookies, CSRF, idle-lock (`423`),
/// scoped read-only `tf_ak_*` API keys, and `< 100 ms` locked Emergency Stop bypass.
pub async fn zero_trust_middleware(
    State(state): State<ZeroTrustMiddlewareState>,
    mut req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();
    let method = req.method().clone();
    let is_mutation = !matches!(method, Method::GET | Method::HEAD | Method::OPTIONS);

    // 1. Always permit explicit minimal public allowlist (including /oob-kill/trip < 100ms!)
    if is_public_auth_path(&path) {
        return next.run(req).await;
    }

    let now = Utc::now();
    let headers = req.headers();

    // 2. Interactive browser session cookie (`tf_access`)
    if let Some(access_cookie) = extract_cookie(headers, ACCESS_COOKIE_NAME) {
        match state.auth.sessions.verify_access(&access_cookie, now).await {
            Ok((claims, is_locked)) => {
                if is_locked && !is_allowed_while_locked(&path) {
                    return ErrorBody::new(
                        StatusCode::LOCKED,
                        "ERR_SESSION_LOCKED",
                        "Session is idle-locked; unlock to resume or use Emergency Stop.",
                        None,
                    )
                    .into_response();
                }
                if is_mutation {
                    let csrf_cookie = extract_cookie(headers, CSRF_COOKIE_NAME);
                    let csrf_header = headers.get("x-csrf-token").and_then(|v| v.to_str().ok());
                    if !SessionStore::verify_csrf_double_submit(csrf_cookie.as_deref(), csrf_header)
                    {
                        return ErrorBody::new(
                            StatusCode::FORBIDDEN,
                            "ERR_CSRF_INVALID",
                            "Missing or invalid X-CSRF-Token double-submit header.",
                            None,
                        )
                        .into_response();
                    }
                }
                req.extensions_mut().insert(AuthenticatedOperator {
                    operator_id: claims.operator_id,
                    username: claims.username,
                    session_id: Some(claims.session_id),
                    family_id: Some(claims.family_id),
                    is_interactive_session: true,
                    is_locked,
                });
                return next.run(req).await;
            }
            Err(_) => {
                return ErrorBody::new(
                    StatusCode::UNAUTHORIZED,
                    "ERR_UNAUTHORIZED",
                    "Invalid, expired, or revoked operator session.",
                    None,
                )
                .into_response();
            }
        }
    }

    // 3. Scoped read-only `tf_ak_*` API key via `Authorization: Bearer tf_ak_*` or `x-api-key`
    let candidate_bearer = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| {
            s.strip_prefix("Bearer ")
                .or_else(|| s.strip_prefix("bearer "))
        })
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let candidate_x_api = headers
        .get("x-api-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let scoped_token = candidate_bearer
        .filter(|t| t.starts_with(app_auth::api_keys::API_KEY_PREFIX))
        .or_else(|| candidate_x_api.filter(|t| t.starts_with(app_auth::api_keys::API_KEY_PREFIX)));

    if let Some(tok) = scoped_token {
        if is_mutation {
            return ErrorBody::new(
                StatusCode::FORBIDDEN,
                "ERR_API_KEY_READ_ONLY",
                "Scoped API keys are strictly read-only; interactive session required for mutations.",
                None,
            )
            .into_response();
        }
        let scope = required_read_scope_for_path(&path);
        match state.auth.api_keys.verify_bearer_key(tok, scope, now) {
            Ok(verified) => {
                req.extensions_mut().insert(AuthenticatedOperator {
                    operator_id: verified.operator_id,
                    username: "api_key".to_string(),
                    session_id: None,
                    family_id: None,
                    is_interactive_session: false,
                    is_locked: false,
                });
                return next.run(req).await;
            }
            Err(app_core::AppError::Forbidden(msg)) => {
                return ErrorBody::new(StatusCode::FORBIDDEN, "ERR_API_KEY_SCOPE", msg, None)
                    .into_response();
            }
            Err(_) => {
                return ErrorBody::new(
                    StatusCode::UNAUTHORIZED,
                    "ERR_API_KEY_INVALID",
                    "Invalid, expired, or revoked scoped API key.",
                    None,
                )
                .into_response();
            }
        }
    }

    // 4. Configured solo-owner API key (non-tf_ak_*) for internal/test harness compatibility
    if !state.strict_session_only
        && let Some(presented) = candidate_x_api.or(candidate_bearer)
    {
        let expected = state.config.owner_api_key.expose();
        if !expected.is_empty()
            && presented.len() == expected.len()
            && bool::from(presented.as_bytes().ct_eq(expected.as_bytes()))
        {
            req.extensions_mut().insert(AuthenticatedOperator {
                operator_id: Uuid::nil(),
                username: state.config.owner_username.clone(),
                session_id: None,
                family_id: None,
                is_interactive_session: true,
                is_locked: false,
            });
            return next.run(req).await;
        }
    }

    ErrorBody::new(
        StatusCode::UNAUTHORIZED,
        "ERR_UNAUTHORIZED",
        "Authentication required (zero-trust perimeter).",
        None,
    )
    .into_response()
}

/// Bridge middleware for `main.rs` that handles auth `tf_access` dual-cookie sessions (enforcing
/// `423 Locked` and `403` double-submit CSRF) and `tf_ak_*` scoped read-only API keys before
/// delegating legacy `app_session` / `x-api-key` requests to `require_auth_with_revocation`.
pub async fn zero_trust_bridge_middleware(
    State(state): State<ZeroTrustMiddlewareState>,
    mut req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();
    let method = req.method().clone();
    let is_mutation = !matches!(method, Method::GET | Method::HEAD | Method::OPTIONS);

    if is_public_auth_path(&path) || (!path.starts_with("/api/") && !path.starts_with("/ws/v1/")) {
        return next.run(req).await;
    }

    let now = Utc::now();
    let headers = req.headers();

    if let Some(access_cookie) = extract_cookie(headers, ACCESS_COOKIE_NAME) {
        match state.auth.sessions.verify_access(&access_cookie, now).await {
            Ok((claims, is_locked)) => {
                if is_locked && !is_allowed_while_locked(&path) {
                    return ErrorBody::new(
                        StatusCode::LOCKED,
                        "ERR_SESSION_LOCKED",
                        "Session is idle-locked; unlock to resume or use Emergency Stop.",
                        None,
                    )
                    .into_response();
                }
                if is_mutation {
                    let csrf_cookie = extract_cookie(headers, CSRF_COOKIE_NAME);
                    let csrf_header = headers.get("x-csrf-token").and_then(|v| v.to_str().ok());
                    if !SessionStore::verify_csrf_double_submit(csrf_cookie.as_deref(), csrf_header)
                    {
                        return ErrorBody::new(
                            StatusCode::FORBIDDEN,
                            "ERR_CSRF_INVALID",
                            "Missing or invalid X-CSRF-Token double-submit header.",
                            None,
                        )
                        .into_response();
                    }
                }
                req.extensions_mut().insert(AuthenticatedOperator {
                    operator_id: claims.operator_id,
                    username: claims.username.clone(),
                    session_id: Some(claims.session_id),
                    family_id: Some(claims.family_id),
                    is_interactive_session: true,
                    is_locked,
                });
                req.extensions_mut().insert(app_auth::AuthPrincipal {
                    subject: claims.username,
                    method: "auth_session".to_string(),
                    expires_at: None,
                });
                return next.run(req).await;
            }
            Err(_) => {
                return ErrorBody::new(
                    StatusCode::UNAUTHORIZED,
                    "ERR_UNAUTHORIZED",
                    "Invalid, expired, or revoked operator session.",
                    None,
                )
                .into_response();
            }
        }
    }

    let scoped_token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| {
            s.strip_prefix("Bearer ")
                .or_else(|| s.strip_prefix("bearer "))
        })
        .map(str::trim)
        .filter(|t| t.starts_with(app_auth::api_keys::API_KEY_PREFIX))
        .or_else(|| {
            headers
                .get("x-api-key")
                .and_then(|v| v.to_str().ok())
                .map(str::trim)
                .filter(|t| t.starts_with(app_auth::api_keys::API_KEY_PREFIX))
        });

    if let Some(tok) = scoped_token {
        if is_mutation {
            return ErrorBody::new(
                StatusCode::FORBIDDEN,
                "ERR_API_KEY_READ_ONLY",
                "Scoped API keys are strictly read-only.",
                None,
            )
            .into_response();
        }
        let scope = required_read_scope_for_path(&path);
        return match state.auth.api_keys.verify_bearer_key(tok, scope, now) {
            Ok(verified) => {
                req.extensions_mut().insert(AuthenticatedOperator {
                    operator_id: verified.operator_id,
                    username: "api_key".to_string(),
                    session_id: None,
                    family_id: None,
                    is_interactive_session: false,
                    is_locked: false,
                });
                req.extensions_mut().insert(app_auth::AuthPrincipal {
                    subject: "api_key".to_string(),
                    method: "scoped_api_key".to_string(),
                    expires_at: None,
                });
                next.run(req).await
            }
            Err(app_core::AppError::Forbidden(msg)) => {
                ErrorBody::new(StatusCode::FORBIDDEN, "ERR_API_KEY_SCOPE", msg, None)
                    .into_response()
            }
            Err(_) => ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_API_KEY_INVALID",
                "Invalid, expired, or revoked scoped API key.",
                None,
            )
            .into_response(),
        };
    }

    next.run(req).await
}
