//! 24-hour Valkey-backed `X-Idempotency-Key` middleware (`tf-p1-f8-t3`, scaffold seam S6)
//! reusing `app_resilience::{claim_idempotency, complete_idempotency}` on the noeviction cache.

use app_auth::AuthPrincipal;
use app_http::{
    DEFAULT_MAX_BODY_BYTES, ERR_IDEMPOTENCY_CONFLICT, ERR_PAYLOAD_TOO_LARGE, ERR_VALIDATION_FAILED,
    ErrorBody,
};
use app_resilience::{IdempotencyClaim, claim_idempotency, complete_idempotency};
use axum::{
    body::{Body, to_bytes},
    extract::{Request, State},
    http::{HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::AppState;

/// Canonical idempotency key HTTP header (`UUIDv4` or `16..=64` ASCII graphic chars).
pub(crate) const IDEMPOTENCY_KEY_HEADER: &str = "x-idempotency-key";
/// Header attached when a response is replayed verbatim from the idempotency store.
pub(crate) const IDEMPOTENCY_REPLAYED_HEADER: &str = "x-idempotency-replayed";
/// 24-hour idempotency retention TTL (`86_400 s`).
pub(crate) const IDEMPOTENCY_TTL_SECS: u64 = 86_400;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredIdempotentResponse {
    request_sha256: String,
    http_status: u16,
    content_type: String,
    body_b64: String,
}

fn is_valid_idempotency_key(raw: &str) -> bool {
    let len = raw.len();
    (16..=64).contains(&len) && raw.bytes().all(|b| b.is_ascii_graphic())
}

fn hash_request(method: &Method, path_and_query: &str, body: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(method.as_str().as_bytes());
    hasher.update(b"\0");
    hasher.update(path_and_query.as_bytes());
    hasher.update(b"\0");
    hasher.update(body);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

/// Maximum request body size buffered by the idempotency middleware for a given path.
/// Tax tradebook CSV and AIS/TIS reconciliation uploads permit up to `50 MiB` (S4 override).
fn max_body_bytes_for_path(path: &str) -> usize {
    if path.starts_with("/api/v1/tax/fy/")
        && (path.ends_with("/import-csv") || path.ends_with("/ais-tis-reconcile"))
    {
        tf_tax::reconcile::MAX_CSV_IMPORT_BYTES
    } else {
        DEFAULT_MAX_BODY_BYTES
    }
}

/// Axum middleware enforcing `24 h` `X-Idempotency-Key` deduplication on `POST`/`PUT`/`PATCH`.
pub(crate) async fn enforce_idempotency_key(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let method = req.method().clone();
    if !matches!(method, Method::POST | Method::PUT | Method::PATCH) {
        return next.run(req).await;
    }

    let Some(raw_key) = req
        .headers()
        .get(IDEMPOTENCY_KEY_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .map(ToString::to_string)
    else {
        return next.run(req).await;
    };

    let path = req.uri().path().to_string();
    // Support bundles may be up to 10 MiB binary/JSON attachments and are read-only snapshots.
    if path == "/api/v1/monitor/export-bundle" {
        return next.run(req).await;
    }
    let path_and_query = req
        .uri()
        .path_and_query()
        .map_or_else(|| path.clone(), ToString::to_string);

    if !is_valid_idempotency_key(&raw_key) {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "X-Idempotency-Key must be 16..=64 printable ASCII characters (e.g. UUIDv4)",
            None,
        )
        .with_instance(path)
        .into_response();
    }

    let operator_id = req
        .extensions()
        .get::<AuthPrincipal>()
        .map_or_else(|| "anon".to_string(), |p| p.subject.clone());

    let (parts, body) = req.into_parts();
    let max_bytes = max_body_bytes_for_path(&path);
    let body_bytes = match to_bytes(body, max_bytes).await {
        Ok(b) => b,
        Err(_) => {
            let msg = if max_bytes > DEFAULT_MAX_BODY_BYTES {
                "request payload exceeds 50 MiB maximum limit"
            } else {
                "request payload exceeds 2 MiB maximum limit"
            };
            return ErrorBody::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                ERR_PAYLOAD_TOO_LARGE,
                msg,
                None,
            )
            .with_instance(path)
            .into_response();
        }
    };

    let req_sha256 = hash_request(&method, &path_and_query, &body_bytes);
    let cache_key = format!("tf:api:idem:{operator_id}:{raw_key}");

    match claim_idempotency(state.cache.as_ref(), &cache_key, IDEMPOTENCY_TTL_SECS).await {
        Ok(IdempotencyClaim::Completed(raw_stored)) => {
            let Ok(stored) = serde_json::from_str::<StoredIdempotentResponse>(&raw_stored) else {
                return ErrorBody::new(
                    StatusCode::CONFLICT,
                    ERR_IDEMPOTENCY_CONFLICT,
                    "corrupt idempotency record for supplied key",
                    None,
                )
                .with_instance(path)
                .into_response();
            };
            if stored.request_sha256 != req_sha256 {
                return ErrorBody::new(
                    StatusCode::CONFLICT,
                    ERR_IDEMPOTENCY_CONFLICT,
                    "X-Idempotency-Key was already used with a different request payload",
                    None,
                )
                .with_instance(path)
                .into_response();
            }
            let status = StatusCode::from_u16(stored.http_status).unwrap_or(StatusCode::OK);
            let decoded = BASE64.decode(&stored.body_b64).unwrap_or_default();
            let mut resp = (status, decoded).into_response();
            if let Ok(ct) = HeaderValue::from_str(&stored.content_type) {
                resp.headers_mut()
                    .insert(axum::http::header::CONTENT_TYPE, ct);
            }
            resp.headers_mut().insert(
                IDEMPOTENCY_REPLAYED_HEADER,
                HeaderValue::from_static("true"),
            );
            resp
        }
        Ok(IdempotencyClaim::InProgress) => ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_IDEMPOTENCY_CONFLICT,
            "an identical X-Idempotency-Key request is currently in progress",
            None,
        )
        .with_instance(path)
        .into_response(),
        Ok(IdempotencyClaim::Claimed) => {
            let rebuilt_req = Request::from_parts(parts, Body::from(body_bytes));
            let resp = next.run(rebuilt_req).await;
            let status = resp.status();
            let content_type = resp
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("application/json")
                .to_string();
            let (resp_parts, resp_body) = resp.into_parts();
            let resp_bytes = to_bytes(resp_body, DEFAULT_MAX_BODY_BYTES)
                .await
                .unwrap_or_default();

            if !status.is_server_error() {
                let record = StoredIdempotentResponse {
                    request_sha256: req_sha256,
                    http_status: status.as_u16(),
                    content_type,
                    body_b64: BASE64.encode(&resp_bytes),
                };
                if let Ok(raw_json) = serde_json::to_string(&record) {
                    let _ = complete_idempotency(
                        state.cache.as_ref(),
                        &cache_key,
                        &raw_json,
                        IDEMPOTENCY_TTL_SECS,
                    )
                    .await;
                }
            } else {
                let _ = state.cache.del(&format!("idemp:{cache_key}")).await;
            }

            Response::from_parts(resp_parts, Body::from(resp_bytes))
        }
        Err(err) => {
            tracing::warn!(error = %err, "idempotency store unavailable; failing open safely");
            let rebuilt_req = Request::from_parts(parts, Body::from(body_bytes));
            next.run(rebuilt_req).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{read_json, test_app};
    use axum::http::Request;
    use tower::ServiceExt as _;

    #[tokio::test]
    async fn replays_identical_payload_and_returns_409_on_mismatch() {
        let ctx = test_app();
        let api_key = ctx.cfg.owner_api_key.expose().to_string();
        let idem_key = "11111111-2222-4333-8444-555555555555";
        let payload =
            r#"{"name":"idem_job_1","kind":"sys.ensure_partitions","schedule_type":"once"}"#;

        // First call executes and creates job.
        let r1 = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/jobs")
                    .header("x-api-key", &api_key)
                    .header(IDEMPOTENCY_KEY_HEADER, idem_key)
                    .header("content-type", "application/json")
                    .body(Body::from(payload))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(r1.status(), StatusCode::CREATED);
        let j1 = read_json(r1).await;

        // Second call with identical key + identical payload replays exact same response & job ID.
        let r2 = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/jobs")
                    .header("x-api-key", &api_key)
                    .header(IDEMPOTENCY_KEY_HEADER, idem_key)
                    .header("content-type", "application/json")
                    .body(Body::from(payload))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(r2.status(), StatusCode::CREATED);
        assert_eq!(
            r2.headers()
                .get(IDEMPOTENCY_REPLAYED_HEADER)
                .and_then(|v| v.to_str().ok()),
            Some("true")
        );
        let j2 = read_json(r2).await;
        assert_eq!(j1["id"], j2["id"]);

        // Third call with same key but DIFFERENT body returns 409 ERR_IDEMPOTENCY_CONFLICT!
        let r3 = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/jobs")
                    .header("x-api-key", &api_key)
                    .header(IDEMPOTENCY_KEY_HEADER, idem_key)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"mutated_job","kind":"sys.ensure_partitions","schedule_type":"once"}"#,
                    ))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(r3.status(), StatusCode::CONFLICT);
        assert_eq!(read_json(r3).await["code"], ERR_IDEMPOTENCY_CONFLICT);

        // Short malformed key is rejected with 400 ERR_VALIDATION_FAILED.
        let r_bad = ctx
            .app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/jobs")
                    .header("x-api-key", &api_key)
                    .header(IDEMPOTENCY_KEY_HEADER, "short")
                    .header("content-type", "application/json")
                    .body(Body::from(payload))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(r_bad.status(), StatusCode::BAD_REQUEST);
        assert_eq!(read_json(r_bad).await["code"], ERR_VALIDATION_FAILED);
    }

    #[test]
    fn tax_upload_paths_allow_50mib_idempotency_buffering() {
        assert_eq!(
            max_body_bytes_for_path("/api/v1/tax/fy/FY2025-26/import-csv"),
            tf_tax::reconcile::MAX_CSV_IMPORT_BYTES
        );
        assert_eq!(
            max_body_bytes_for_path("/api/v1/tax/fy/FY2025-26/ais-tis-reconcile"),
            tf_tax::reconcile::MAX_CSV_IMPORT_BYTES
        );
        assert_eq!(
            max_body_bytes_for_path("/api/v1/jobs"),
            DEFAULT_MAX_BODY_BYTES
        );
        assert_eq!(
            max_body_bytes_for_path("/api/v1/tax/fy/FY2025-26/expenses"),
            DEFAULT_MAX_BODY_BYTES
        );
    }
}
