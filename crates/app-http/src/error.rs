//! Unified RFC 7807 `application/problem+json` error envelope (`tf-p1-f8-t1`, scaffold seam S4)
//! with unconditional C12 [`SecretScrubber`] redaction, `X-TrueFill-Api-Version` header tagging,
//! and canonical TrueFill error codes.

use app_core::AppError;
use app_notify::scrubber::SecretScrubber;
use axum::{
    http::{HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use utoipa::ToSchema;
use uuid::Uuid;

/// HTTP header reporting the active TrueFill API contract version (`EC-UI-15`).
pub const API_VERSION_HEADER: &str = "x-truefill-api-version";
/// Current API contract version emitted on all gateway responses.
pub const CURRENT_API_VERSION: &str = "2026-12-01";
/// RFC 7807 problem-details media type.
pub const PROBLEM_JSON_CONTENT_TYPE: &str = "application/problem+json";

/// Canonical error code for schema/input validation errors (`400` / `422`).
pub const ERR_VALIDATION_FAILED: &str = "ERR_VALIDATION_FAILED";
/// Canonical error code for missing or invalid authentication credentials (`401`).
pub const ERR_AUTH_FAILED: &str = "ERR_AUTH_FAILED";
/// Canonical error code for missing, invalid, replayed, or locked-out 6-digit authenticator codes (`401`/`403`/`423`).
pub const ERR_TOTP_REQUIRED_OR_INVALID: &str = "ERR_TOTP_REQUIRED_OR_INVALID";
/// Canonical error code for missing or mismatched CSRF token / cross-origin mutation (`403`).
pub const ERR_CSRF_INVALID: &str = "ERR_CSRF_INVALID";
/// Canonical error code for idempotency key reuse with a conflicting request body (`409`).
pub const ERR_IDEMPOTENCY_CONFLICT: &str = "ERR_IDEMPOTENCY_CONFLICT";
/// Canonical error code for attempting to unpin a system-protected Tier-A symbol (`409`).
pub const ERR_PIN_PROTECTED: &str = "ERR_PIN_PROTECTED";
/// Canonical error code for numeric/domain bounds violations (`422`).
pub const ERR_BOUNDS_VIOLATION: &str = "ERR_BOUNDS_VIOLATION";
/// Canonical error code when the C19 kill switch is latched (`503`).
pub const ERR_KILL_SWITCH_TRIPPED: &str = "ERR_KILL_SWITCH_TRIPPED";
/// Canonical error code when a request body exceeds the global `2 MiB` cap (`413`).
pub const ERR_PAYLOAD_TOO_LARGE: &str = "ERR_PAYLOAD_TOO_LARGE";
/// Canonical error code when a rate limit cap is exceeded (`429`).
pub const ERR_RATE_LIMITED: &str = "ERR_RATE_LIMITED";
/// Canonical error code when a downstream dependency (DB, Valkey, NATS, OpenBao) is unavailable (`503`).
pub const ERR_DEPENDENCY_UNAVAILABLE: &str = "ERR_DEPENDENCY_UNAVAILABLE";
/// Canonical error code for resource not found (`404`).
pub const ERR_NOT_FOUND: &str = "ERR_NOT_FOUND";
/// Canonical error code for internal server errors (`500`).
pub const ERR_INTERNAL: &str = "ERR_INTERNAL";

/// Unified RFC 7807 + legacy superset API error envelope returned across all HTTP microservices.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ErrorBody {
    /// Stable machine-readable error code (e.g. `ERR_VALIDATION_FAILED`).
    pub code: String,
    /// Scrubbed human-readable summary message (backward-compatible legacy field).
    pub message: String,
    /// Optional UUID correlation ID for log correlation.
    pub correlation_id: Option<Uuid>,
    /// HTTP status code matching the response status line (RFC 7807 `status`).
    pub status: u16,
    /// Stable problem-type URI (RFC 7807 `type`).
    #[serde(rename = "type")]
    pub kind: String,
    /// Short, human-readable problem title (RFC 7807 `title`).
    pub title: String,
    /// Detailed explanation unconditionally passed through [`SecretScrubber`] (RFC 7807 `detail`).
    pub detail: String,
    /// Request path or resource URI identifying the error occurrence (RFC 7807 `instance`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    /// String request identifier echoed from `x-request-id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    /// Whether retrying the exact request later may succeed.
    pub retryable: bool,
    /// Optional per-field validation failure map (field name -> scrubbed reason).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, String>,
}

impl ErrorBody {
    /// Construct a scrubbed RFC 7807 [`ErrorBody`] from status, canonical code, and raw message.
    #[must_use]
    pub fn new(
        status: StatusCode,
        code: impl Into<String>,
        message: impl AsRef<str>,
        correlation_id: Option<Uuid>,
    ) -> Self {
        let code_str = code.into();
        let scrubbed = SecretScrubber::scrub(message.as_ref()).as_str().to_string();
        let title = status.canonical_reason().unwrap_or("Error").to_string();
        let kind = format!(
            "https://truefill.local/problems/{}",
            code_str.to_ascii_lowercase().replace('_', "-")
        );
        let retryable = matches!(
            status,
            StatusCode::TOO_MANY_REQUESTS
                | StatusCode::SERVICE_UNAVAILABLE
                | StatusCode::BAD_GATEWAY
                | StatusCode::GATEWAY_TIMEOUT
                | StatusCode::REQUEST_TIMEOUT
        );
        Self {
            code: code_str,
            message: scrubbed.clone(),
            correlation_id,
            status: status.as_u16(),
            kind,
            title,
            detail: scrubbed,
            instance: None,
            request_id: correlation_id.map(|id| id.to_string()),
            retryable,
            fields: BTreeMap::new(),
        }
    }

    /// Attach the RFC 7807 `instance` URI (typically the request path).
    #[must_use]
    pub fn with_instance(mut self, instance: impl Into<String>) -> Self {
        self.instance = Some(instance.into());
        self
    }

    /// Attach an explicit `request_id` string.
    #[must_use]
    pub fn with_request_id(mut self, request_id: impl Into<String>) -> Self {
        self.request_id = Some(request_id.into());
        self
    }

    /// Override the `retryable` flag.
    #[must_use]
    pub const fn with_retryable(mut self, retryable: bool) -> Self {
        self.retryable = retryable;
        self
    }

    /// Add a scrubbed per-field validation detail.
    #[must_use]
    pub fn with_field(mut self, field: impl Into<String>, reason: impl AsRef<str>) -> Self {
        let clean = SecretScrubber::scrub(reason.as_ref()).as_str().to_string();
        self.fields.insert(field.into(), clean);
        self
    }
}

impl IntoResponse for ErrorBody {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let payload = serde_json::to_vec(&self).unwrap_or_else(|_| {
            br#"{"code":"ERR_INTERNAL","message":"serialization failed","status":500}"#.to_vec()
        });
        let mut resp = (status, payload).into_response();
        resp.headers_mut().insert(
            axum::http::header::CONTENT_TYPE,
            HeaderValue::from_static(PROBLEM_JSON_CONTENT_TYPE),
        );
        resp.headers_mut().insert(
            API_VERSION_HEADER,
            HeaderValue::from_static(CURRENT_API_VERSION),
        );
        resp
    }
}

/// Wrapper mapping [`AppError`] to an HTTP status and scrubbed RFC 7807 `application/problem+json` response.
pub struct ApiError {
    /// Underlying application error.
    pub inner: AppError,
    /// Optional correlation ID.
    pub correlation_id: Option<Uuid>,
    /// Optional request path for RFC 7807 `instance`.
    pub instance: Option<String>,
    /// Optional canonical code override (e.g. `ERR_CSRF_INVALID`).
    pub code_override: Option<&'static str>,
}

impl ApiError {
    /// Wrap an [`AppError`] without a correlation ID.
    #[must_use]
    pub fn new(inner: AppError) -> Self {
        Self {
            inner,
            correlation_id: None,
            instance: None,
            code_override: None,
        }
    }

    /// Wrap an [`AppError`] with a correlation ID.
    #[must_use]
    pub fn with_correlation(inner: AppError, correlation_id: Uuid) -> Self {
        Self {
            inner,
            correlation_id: Some(correlation_id),
            instance: None,
            code_override: None,
        }
    }

    /// Override the emitted canonical TrueFill error code.
    #[must_use]
    pub const fn with_code(mut self, code: &'static str) -> Self {
        self.code_override = Some(code);
        self
    }

    /// Attach an RFC 7807 `instance` URI.
    #[must_use]
    pub fn with_instance(mut self, instance: impl Into<String>) -> Self {
        self.instance = Some(instance.into());
        self
    }
}

impl From<AppError> for ApiError {
    fn from(inner: AppError) -> Self {
        Self::new(inner)
    }
}

/// Map an [`AppError`] to its canonical HTTP status code.
#[must_use]
pub const fn status_for_error(err: &AppError) -> StatusCode {
    match err {
        AppError::Validation(_) => StatusCode::BAD_REQUEST,
        AppError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
        AppError::Forbidden(_) => StatusCode::FORBIDDEN,
        AppError::NotFound(_) => StatusCode::NOT_FOUND,
        AppError::Conflict(_) => StatusCode::CONFLICT,
        AppError::Unavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
        AppError::RateLimited { .. } => StatusCode::TOO_MANY_REQUESTS,
        AppError::Upstream(_) => StatusCode::BAD_GATEWAY,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// Map an [`AppError`] to its canonical TrueFill RFC 7807 error code.
#[must_use]
pub const fn canonical_code_for_error(err: &AppError) -> &'static str {
    match err {
        AppError::Validation(_) => ERR_VALIDATION_FAILED,
        AppError::Unauthorized(_) => ERR_AUTH_FAILED,
        AppError::Forbidden(_) => ERR_CSRF_INVALID,
        AppError::NotFound(_) => ERR_NOT_FOUND,
        AppError::Conflict(_) => ERR_IDEMPOTENCY_CONFLICT,
        AppError::Unavailable(_) | AppError::Upstream(_) => ERR_DEPENDENCY_UNAVAILABLE,
        AppError::RateLimited { .. } => ERR_RATE_LIMITED,
        _ => ERR_INTERNAL,
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = status_for_error(&self.inner);
        let code = self
            .code_override
            .unwrap_or_else(|| canonical_code_for_error(&self.inner));
        let retry_after = match &self.inner {
            AppError::RateLimited {
                retry_after_secs, ..
            } => Some(*retry_after_secs),
            _ => None,
        };
        let scrubbed_internal = SecretScrubber::scrub(&self.inner.to_string());
        if status.is_server_error() {
            tracing::error!(
                error = %scrubbed_internal,
                code,
                correlation_id = ?self.correlation_id,
                "http handler returned server error"
            );
        } else {
            tracing::warn!(
                error = %scrubbed_internal,
                code,
                correlation_id = ?self.correlation_id,
                "http handler returned client error"
            );
        }
        let mut body = ErrorBody::new(
            status,
            code,
            self.inner.public_message(),
            self.correlation_id,
        )
        .with_retryable(self.inner.is_retryable());
        if let Some(inst) = self.instance {
            body = body.with_instance(inst);
        }
        let mut resp = body.into_response();
        if let Some(secs) = retry_after
            && let Ok(val) = HeaderValue::from_str(&secs.max(1).to_string())
        {
            resp.headers_mut().insert("retry-after", val);
        }
        resp
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DEFAULT_MAX_BODY_BYTES, observe_router};
    use axum::{
        Router,
        body::{Body, Bytes, to_bytes},
        http::Request,
        routing::post,
    };
    use tower::ServiceExt;

    #[tokio::test]
    async fn rfc7807_and_2mib_limit() {
        // 1. Verify RFC 7807 envelope + SecretScrubber redaction + X-TrueFill-Api-Version header.
        let synthetic_vault = format!("{}.{}", "hvs", "A1b2C3d4E5f6G7h8I9j0K1l2");
        let raw_msg = format!("upstream auth failed with token {synthetic_vault}");
        let corr = Uuid::now_v7();
        let err_resp = ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            &raw_msg,
            Some(corr),
        )
        .with_instance("/api/v1/rules/overrides")
        .with_field("reason", format!("cannot echo {synthetic_vault}"))
        .into_response();

        assert_eq!(err_resp.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            err_resp
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some(PROBLEM_JSON_CONTENT_TYPE)
        );
        assert_eq!(
            err_resp
                .headers()
                .get(API_VERSION_HEADER)
                .and_then(|v| v.to_str().ok()),
            Some(CURRENT_API_VERSION)
        );

        let bytes = to_bytes(err_resp.into_body(), 64 * 1024)
            .await
            .expect("body bytes");
        let parsed: ErrorBody = serde_json::from_slice(&bytes).expect("valid rfc7807 json");
        assert_eq!(parsed.code, ERR_VALIDATION_FAILED);
        assert_eq!(parsed.status, 400);
        assert_eq!(parsed.correlation_id, Some(corr));
        assert_eq!(parsed.instance.as_deref(), Some("/api/v1/rules/overrides"));
        assert!(parsed.detail.contains("[REDACTED:OPENBAO_TOKEN]"));
        assert!(!parsed.detail.contains(&synthetic_vault));
        assert!(
            parsed
                .fields
                .get("reason")
                .is_some_and(|v| v.contains("[REDACTED:OPENBAO_TOKEN]"))
        );

        // 2. Verify global 2 MiB DefaultBodyLimit returns 413 ERR_PAYLOAD_TOO_LARGE problem+json.
        let app = observe_router(
            Router::new().route(
                "/api/v1/upload",
                post(|body: Bytes| async move { format!("len={}", body.len()) }),
            ),
            "test-gw",
        );

        // Under limit (64 KiB) succeeds with X-TrueFill-Api-Version attached.
        let ok_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/upload")
                    .body(Body::from(vec![b'a'; 64 * 1024]))
                    .expect("req ok"),
            )
            .await
            .expect("resp ok");
        assert_eq!(ok_resp.status(), StatusCode::OK);
        assert_eq!(
            ok_resp
                .headers()
                .get(API_VERSION_HEADER)
                .and_then(|v| v.to_str().ok()),
            Some(CURRENT_API_VERSION)
        );

        // Over 2 MiB limit returns 413 application/problem+json with ERR_PAYLOAD_TOO_LARGE.
        let big_resp = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/upload")
                    .body(Body::from(vec![b'x'; DEFAULT_MAX_BODY_BYTES + 64]))
                    .expect("req ok"),
            )
            .await
            .expect("resp ok");
        assert_eq!(big_resp.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(
            big_resp
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some(PROBLEM_JSON_CONTENT_TYPE)
        );
        let big_bytes = to_bytes(big_resp.into_body(), 64 * 1024)
            .await
            .expect("big err body");
        let big_err: ErrorBody = serde_json::from_slice(&big_bytes).expect("problem json");
        assert_eq!(big_err.code, ERR_PAYLOAD_TOO_LARGE);
        assert_eq!(big_err.status, 413);
        assert_eq!(big_err.instance.as_deref(), Some("/api/v1/upload"));
    }
}
