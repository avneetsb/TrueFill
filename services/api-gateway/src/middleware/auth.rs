//! Gateway authentication hardening (`tf-p1-f8-t2`, scaffold seam S3):
//! - Double-submit / session-bound `X-CSRF-Token` verification on cookie-authenticated mutations
//!   (exempting `/api/v1/auth/login`, `/api/v1/webhooks/*`, `/webhooks/v1/*`, `/oob-kill/*`)
//! - Single-use `X-TOTP-Code` [`TotpGuard`] rejecting 30 s replay via `CacheStore::set_nx`
//!   and enforcing 5-failure -> 5-minute (`300 s`) lockout + `P0` alert.

use app_auth::SESSION_COOKIE_NAME;
use app_http::{ERR_CSRF_INVALID, ERR_TOTP_REQUIRED_OR_INVALID, ErrorBody};
use app_notify::dispatcher::{AlertSeverity, ScrubbedAlert};
use axum::{
    extract::{Request, State},
    http::{HeaderMap, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::Utc;
use subtle::ConstantTimeEq;

use crate::AppState;
use crate::routes::rules::build_operator_totp;

/// HTTP header carrying the session-bound CSRF token.
pub(crate) const CSRF_HEADER: &str = "x-csrf-token";
/// Non-HttpOnly cookie mirroring the CSRF token for same-origin browser JS reads.
#[allow(dead_code)]
pub(crate) const CSRF_COOKIE_NAME: &str = "tf_csrf";
/// HTTP header carrying the 6-digit authenticator code on sensitive operations.
pub(crate) const TOTP_HEADER: &str = "x-totp-code";
/// Maximum consecutive failed authenticator codes before 5-minute lockout.
pub(crate) const TOTP_MAX_FAILURES: u32 = 5;
/// Lockout window after [`TOTP_MAX_FAILURES`] invalid authenticator attempts (`5 min = 300 s`).
pub(crate) const TOTP_LOCKOUT_SECS: u64 = 300;
/// Replay-protection window covering the current 30 s step + drift tolerance (`90 s`).
pub(crate) const TOTP_REPLAY_TTL_SECS: u64 = 90;

/// Derive a deterministic session-bound CSRF token via keyed BLAKE3.
#[must_use]
pub(crate) fn derive_csrf_token(signing_key: &str, session_token: &str) -> String {
    let key_hash = blake3::keyed_hash(b"TRUEFILL_CSRF_DERIVE_KEY_V1!!!!!", signing_key.as_bytes());
    let mac = blake3::keyed_hash(key_hash.as_bytes(), session_token.as_bytes());
    URL_SAFE_NO_PAD.encode(&mac.as_bytes()[..24])
}

fn extract_cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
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

fn is_csrf_exempt_path(path: &str) -> bool {
    !path.starts_with("/api/")
        || path == "/api/v1/auth/login"
        || path == "/api/v1/auth/setup/init"
        || path == "/api/v1/auth/setup"
        || path == "/api/v1/auth/refresh"
        || path == "/api/v1/auth/recovery-login"
        || path.starts_with("/api/v1/auth/passkey/login/")
        || path.starts_with("/api/v1/brokers/oauth/callback/")
        || path == "/api/v1/webhooks/telegram"
        || path == "/api/v1/webhooks/verify"
        || path.starts_with("/api/v1/webhooks/oms/")
        || path.starts_with("/webhooks/v1/")
        || path.starts_with("/oob-kill/")
}

fn has_non_cookie_auth(headers: &HeaderMap) -> bool {
    headers.contains_key("x-api-key")
        || headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with("Bearer ") || v.starts_with("ApiKey "))
}

/// Axum middleware enforcing session-bound `X-CSRF-Token` verification on cookie-authenticated
/// state mutations (`POST`, `PUT`, `PATCH`, `DELETE`).
pub(crate) async fn enforce_csrf_token(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let is_mutation = matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    let path = req.uri().path().to_string();
    if !is_mutation || is_csrf_exempt_path(&path) || has_non_cookie_auth(req.headers()) {
        return next.run(req).await;
    }

    if let Some(session_cookie) = extract_cookie_value(req.headers(), SESSION_COOKIE_NAME) {
        let expected = derive_csrf_token(state.config.auth_signing_key.expose(), &session_cookie);
        let provided = req
            .headers()
            .get(CSRF_HEADER)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .unwrap_or("");
        let valid: bool =
            !provided.is_empty() && provided.as_bytes().ct_eq(expected.as_bytes()).into();
        if !valid {
            return ErrorBody::new(
                StatusCode::FORBIDDEN,
                ERR_CSRF_INVALID,
                "missing or invalid X-CSRF-Token header for cookie-authenticated mutation",
                None,
            )
            .with_instance(path)
            .into_response();
        }
    }

    next.run(req).await
}

/// Single-use RFC 6238 authenticator verifier enforcing replay rejection and 5-failure lockout + Alerting `P0`.
pub(crate) struct TotpGuard;

impl TotpGuard {
    /// Verify `X-TOTP-Code` for `subject`, rejecting replay within the same `30 s` window and
    /// triggering a `5 min` lockout + `P0` alert after `5` consecutive invalid attempts.
    pub(crate) async fn verify(
        state: &AppState,
        subject: &str,
        headers: &HeaderMap,
        instance_path: &str,
    ) -> Result<(), Response> {
        let lockout_key = format!("tf:auth:totp:lockout:{subject}");
        if let Ok(Some(_)) = state.cache.get_raw(&lockout_key).await {
            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "6-digit phone code verification temporarily locked for 5 minutes after 5 invalid attempts",
                None,
            )
            .with_instance(instance_path)
            .into_response());
        }

        let Some(code_raw) = headers.get(TOTP_HEADER).and_then(|v| v.to_str().ok()) else {
            return Err(ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "missing X-TOTP-Code header",
                None,
            )
            .with_instance(instance_path)
            .into_response());
        };
        let code = code_raw.trim();
        let format_ok = code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit());
        let now_sec = u64::try_from(Utc::now().timestamp().max(0)).unwrap_or(0);
        let step = now_sec / 30;

        let is_valid = if state.auth_gateway.has_enrolled_owner() {
            format_ok
                && state
                    .auth_gateway
                    .verify_step_up_code_persisted(code)
                    .await
                    .is_ok()
        } else {
            let totp = build_operator_totp(state).map_err(|e| {
                ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    ERR_TOTP_REQUIRED_OR_INVALID,
                    format!("authenticator verifier init error: {e}"),
                    None,
                )
                .with_instance(instance_path)
                .into_response()
            })?;
            format_ok && totp.check(code, now_sec).is_some()
        };

        if !is_valid {
            if state.auth_gateway.has_enrolled_owner() {
                state
                    .auth_gateway
                    .sessions
                    .record_event_persisted(app_auth::session_store::AuthSecurityAudit {
                        event_type: "STEP_UP_TOTP_FAILED".to_string(),
                        operator_id: None,
                        ip_addr: "internal".to_string(),
                        detail_redacted: format!("path={instance_path}"),
                        created_at: Utc::now(),
                    })
                    .await;
            }
            let fail_key = format!("tf:auth:totp:fails:{subject}");
            let prior: u32 = state
                .cache
                .get_raw(&fail_key)
                .await
                .ok()
                .flatten()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let next_fails = prior.saturating_add(1);
            let _ = state
                .cache
                .set_raw(&fail_key, &next_fails.to_string(), TOTP_LOCKOUT_SECS)
                .await;

            if next_fails >= TOTP_MAX_FAILURES {
                let _ = state
                    .cache
                    .set_raw(&lockout_key, "1", TOTP_LOCKOUT_SECS)
                    .await;
                let alert = ScrubbedAlert::from_raw(
                    "AUTH_TOTP_LOCKOUT",
                    "API_GATEWAY",
                    AlertSeverity::P0,
                    Some(format!("alert:totp_lockout:{subject}:{step}")),
                    true,
                    "Authenticator Lockout Triggered",
                    &format!(
                        "5 consecutive invalid 6-digit phone codes for '{subject}' on {instance_path}; 5-minute lockout active."
                    ),
                );
                let _ = state.alert_dispatcher.dispatch(alert, false).await;
                return Err(ErrorBody::new(
                    StatusCode::FORBIDDEN,
                    ERR_TOTP_REQUIRED_OR_INVALID,
                    "5 consecutive invalid codes; verification locked for 5 minutes",
                    None,
                )
                .with_instance(instance_path)
                .into_response());
            }

            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "invalid 6-digit phone code",
                None,
            )
            .with_instance(instance_path)
            .into_response());
        }

        // Single-use replay protection within the same 30 s TOTP window.
        let replay_key = format!("tf:auth:totp:used:{subject}:{step}:{code}");
        let claimed = state
            .cache
            .set_nx(&replay_key, "1", TOTP_REPLAY_TTL_SECS)
            .await
            .unwrap_or(false);
        if !claimed {
            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "6-digit phone code was already used in this 30-second window",
                None,
            )
            .with_instance(instance_path)
            .into_response());
        }

        let _ = state
            .cache
            .del(&format!("tf:auth:totp:fails:{subject}"))
            .await;
        if state.auth_gateway.has_enrolled_owner() {
            state
                .auth_gateway
                .sessions
                .record_event_persisted(app_auth::session_store::AuthSecurityAudit {
                    event_type: "STEP_UP_TOTP_OK".to_string(),
                    operator_id: None,
                    ip_addr: "internal".to_string(),
                    detail_redacted: format!("path={instance_path}"),
                    created_at: Utc::now(),
                })
                .await;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{read_json, test_app};
    use app_auth::{AuthProvider, SingleOwnerAuth};
    use axum::{
        body::Body,
        http::{HeaderValue, Request},
    };
    use tower::ServiceExt as _;

    #[tokio::test]
    async fn login_cap_csrf_and_totp_lockout() {
        let ctx = test_app();

        // 1. progressive login lockout -> 4x 401 then 5th returns 429 ERR_LOGIN_LOCKED (RFC 7807).
        let bad_login = r#"{"username":"owner_cap_test","password":"wrong"}"#;
        for _ in 0..4 {
            let r = ctx
                .app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/v1/auth/login")
                        .header("content-type", "application/json")
                        .body(Body::from(bad_login))
                        .expect("req"),
                )
                .await
                .expect("resp");
            assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        }
        let limited = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(bad_login))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(limited.headers().get("retry-after").is_some());
        let limited_json = read_json(limited).await;
        assert_eq!(limited_json["code"], "ERR_LOGIN_LOCKED");

        // 2. Cookie-authenticated mutation without X-CSRF-Token returns 403 ERR_CSRF_INVALID;
        //    with matching derived X-CSRF-Token it passes CSRF validation.
        let auth = SingleOwnerAuth::from_config(&ctx.cfg);
        let (session_token, _) = auth
            .login(&ctx.cfg.owner_username, ctx.cfg.owner_password.expose())
            .expect("login");
        let csrf_token = derive_csrf_token(ctx.cfg.auth_signing_key.expose(), &session_token);

        let missing_csrf = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/jobs")
                    .header("host", "localhost:8080")
                    .header("origin", "http://localhost:8080")
                    .header("cookie", format!("{SESSION_COOKIE_NAME}={session_token}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"csrf_fail","kind":"sys.ensure_partitions","schedule_type":"once"}"#,
                    ))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(missing_csrf.status(), StatusCode::FORBIDDEN);
        assert_eq!(read_json(missing_csrf).await["code"], ERR_CSRF_INVALID);

        let ok_csrf = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/jobs")
                    .header("host", "localhost:8080")
                    .header("origin", "http://localhost:8080")
                    .header("cookie", format!("{SESSION_COOKIE_NAME}={session_token}"))
                    .header(CSRF_HEADER, &csrf_token)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"csrf_ok","kind":"sys.ensure_partitions","schedule_type":"once"}"#,
                    ))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(ok_csrf.status(), StatusCode::CREATED);

        // 3. TotpGuard: valid code succeeds once, replay in same 30 s step fails.
        let totp = build_operator_totp(&ctx.state).expect("totp");
        let now_sec = u64::try_from(Utc::now().timestamp().max(0)).unwrap_or(0);
        let valid_code = totp.generate(now_sec).to_string();
        let mut h = HeaderMap::new();
        h.insert(
            TOTP_HEADER,
            HeaderValue::from_str(&valid_code).expect("hdr"),
        );
        assert!(
            TotpGuard::verify(&ctx.state, "owner", &h, "/api/v1/brokers/1/manual-auth")
                .await
                .is_ok()
        );
        let replay =
            TotpGuard::verify(&ctx.state, "owner", &h, "/api/v1/brokers/1/manual-auth").await;
        assert!(replay.is_err());

        // 4. 5 consecutive invalid codes -> lockout + P0 alert!
        let mut bad_h = HeaderMap::new();
        let wrong_code = if valid_code == "000000" {
            "111111"
        } else {
            "000000"
        };
        bad_h.insert(TOTP_HEADER, HeaderValue::from_str(wrong_code).expect("hdr"));
        for _ in 0..5 {
            assert!(
                TotpGuard::verify(
                    &ctx.state,
                    "lockout_user",
                    &bad_h,
                    "/api/v1/rules/overrides"
                )
                .await
                .is_err()
            );
        }
        // Even a valid code is now rejected while locked out.
        let locked =
            TotpGuard::verify(&ctx.state, "lockout_user", &h, "/api/v1/rules/overrides").await;
        assert!(locked.is_err());
        let locked_json = read_json(locked.expect_err("locked")).await;
        assert_eq!(locked_json["code"], ERR_TOTP_REQUIRED_OR_INVALID);

        // Confirm P0 alert was recorded in alert_store.
        let alerts = ctx.alert_store.notifications().await;
        assert!(
            alerts
                .iter()
                .any(|a| a.event_code == "AUTH_TOTP_LOCKOUT" && a.severity == AlertSeverity::P0),
            "expected Alerting P0 AUTH_TOTP_LOCKOUT alert after 5 invalid TOTP attempts"
        );
    }
}
