//! Internal-only Alertmanager v4 receiver (`POST /internal/alerts/alertmanager`, `tf-p1-f3-t4`).
//!
//! Validates the internal bearer token via `subtle::ConstantTimeEq`, maps Alertmanager severity
//! labels (`critical -> P0`, `warning -> P1`, `info|resolved -> P3`), scrubs all fields via
//! `SecretScrubber` into `RedactedText`, deduplicates via `am:{fingerprint}:{status}`, and
//! dispatches through alerting (`202 Accepted`).

use crate::AppState;
use app_core::AppError;
use app_http::{ApiError, ErrorBody};
use app_notify::dispatcher::{AlertSeverity, ScrubbedAlert};
use app_notify::scrubber::SecretScrubber;
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use subtle::ConstantTimeEq;
use tf_rules::RulesCalendar;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

/// Single Prometheus Alertmanager v4 alert item.
#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
pub(crate) struct AlertmanagerV4Alert {
    /// Alert state (`firing` or `resolved`).
    pub(crate) status: String,
    /// Stable Alertmanager fingerprint hash used for deduplication.
    #[serde(default)]
    pub(crate) fingerprint: String,
    /// Prometheus alert labels (`alertname`, `severity`, `service`, ...).
    #[serde(default)]
    pub(crate) labels: HashMap<String, String>,
    /// Prometheus alert annotations (`summary`, `description`, ...).
    #[serde(default)]
    pub(crate) annotations: HashMap<String, String>,
    /// RFC 3339 alert start timestamp.
    #[serde(default, rename = "startsAt")]
    pub(crate) starts_at: Option<String>,
}

/// Prometheus Alertmanager v4 webhook payload.
#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
pub(crate) struct AlertmanagerV4Payload {
    /// Alertmanager webhook schema version (`"4"`).
    #[serde(default)]
    pub(crate) version: Option<String>,
    /// Aggregate group status (`firing` or `resolved`).
    pub(crate) status: String,
    /// Individual alerts in the group.
    #[serde(default)]
    pub(crate) alerts: Vec<AlertmanagerV4Alert>,
}

/// Response returned with `202 Accepted` by `POST /internal/alerts/alertmanager`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct AlertmanagerInternalAckDto {
    /// Number of newly accepted alerts forwarded into alerting.
    pub(crate) accepted: usize,
    /// Number of duplicate alerts ignored via `am:{fingerprint}:{status}`.
    pub(crate) duplicates_ignored: usize,
    /// Aggregate acceptance status (`accepted`).
    pub(crate) status: String,
}

/// Compose the internal Alertmanager v4 sub-router for `api-gateway`.
pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(receive_internal_alertmanager))
}

fn verify_internal_bearer(headers: &HeaderMap, expected_token: &str) -> bool {
    let Some(raw) = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
    else {
        return false;
    };
    if raw.is_empty() || expected_token.is_empty() {
        return false;
    }
    let a = blake3::hash(raw.as_bytes());
    let b = blake3::hash(expected_token.as_bytes());
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

fn map_alertmanager_severity(alert: &AlertmanagerV4Alert) -> (AlertSeverity, bool) {
    if alert.status.eq_ignore_ascii_case("resolved") {
        // Recovery notices route to P3 digest so they never fire a second phone siren.
        return (AlertSeverity::P3, false);
    }
    let service = alert
        .labels
        .get("service")
        .or_else(|| alert.labels.get("job"))
        .map(|s| s.to_ascii_lowercase());
    let critical_infra = matches!(
        service.as_deref(),
        Some("trading-engine" | "market-ingestor" | "openbao" | "postgres")
    );
    match alert
        .labels
        .get("severity")
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("critical") => (AlertSeverity::P0, true),
        Some("warning") => (AlertSeverity::P1, critical_infra),
        _ => (AlertSeverity::P3, false),
    }
}

#[utoipa::path(
    post,
    path = "/internal/alerts/alertmanager",
    request_body = AlertmanagerV4Payload,
    responses(
        (status = 202, description = "Alertmanager v4 alerts scrubbed, deduplicated, and queued/dispatched to alerting", body = AlertmanagerInternalAckDto),
        (status = 401, description = "Invalid internal bearer token", body = ErrorBody)
    )
)]
async fn receive_internal_alertmanager(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<AlertmanagerV4Payload>,
) -> Result<(StatusCode, Json<AlertmanagerInternalAckDto>), ApiError> {
    let expected = state.config.owner_api_key.expose();
    if !verify_internal_bearer(&headers, expected) {
        return Err(ApiError::new(AppError::Unauthorized(
            "invalid internal alertmanager bearer token".to_string(),
        )));
    }

    let now_ns = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let is_quiet_hours = state
        .rules
        .load()
        .calendar
        .active_session_state(now_ns)
        .is_quiet_hours;

    let mut accepted = 0_usize;
    let mut duplicates_ignored = 0_usize;

    for alert in &payload.alerts {
        let (severity, bypass_quiet_hours) = map_alertmanager_severity(alert);
        let alertname = alert
            .labels
            .get("alertname")
            .map(String::as_str)
            .unwrap_or("AlertmanagerEvent");
        let service = alert
            .labels
            .get("service")
            .or_else(|| alert.labels.get("job"))
            .map(String::as_str)
            .unwrap_or("infra");

        let fingerprint = if alert.fingerprint.trim().is_empty() {
            blake3::hash(format!("{alertname}:{service}:{}", alert.status).as_bytes())
                .to_hex()
                .to_string()
        } else {
            alert.fingerprint.trim().to_string()
        };
        let dedup_key = format!("am:{fingerprint}:{}", alert.status.to_ascii_lowercase());

        let raw_title = format!(
            "[{}] {} ({})",
            alert.status.to_ascii_uppercase(),
            alertname,
            service
        );
        let raw_summary = alert
            .annotations
            .get("summary")
            .or_else(|| alert.annotations.get("description"))
            .cloned()
            .unwrap_or_else(|| format!("Alertmanager alert {alertname} status={}", alert.status));
        let raw_body = match &alert.starts_at {
            Some(ts) => format!("{raw_summary}\nstartsAt={ts}"),
            None => raw_summary,
        };

        let scrubbed = ScrubbedAlert::from_raw(
            format!("INFRA_{}", alertname.to_ascii_uppercase()),
            "INFRA",
            severity,
            Some(dedup_key),
            bypass_quiet_hours,
            &raw_title,
            &raw_body,
        );

        let report = state
            .alert_dispatcher
            .dispatch(scrubbed, is_quiet_hours)
            .await?;
        if report.deduplicated {
            duplicates_ignored += 1;
        } else {
            accepted += 1;
        }
    }

    tracing::info!(
        batch_status = %SecretScrubber::scrub(&payload.status),
        accepted,
        duplicates_ignored,
        "internal alertmanager v4 batch processed"
    );

    Ok((
        StatusCode::ACCEPTED,
        Json(AlertmanagerInternalAckDto {
            accepted,
            duplicates_ignored,
            status: "accepted".to_string(),
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{read_json, test_app};
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt as _;

    #[tokio::test]
    async fn alertmanager_v4_dedup_and_map() {
        let ctx = test_app();
        let token = ctx.cfg.owner_api_key.expose().to_string();

        let payload = serde_json::json!({
            "version": "4",
            "status": "firing",
            "alerts": [
                {
                    "status": "firing",
                    "fingerprint": "fp-pg-down-01",
                    "labels": {
                        "alertname": "TrueFillPostgresDown",
                        "severity": "critical",
                        "service": "postgres"
                    },
                    "annotations": {
                        "summary": "PG down api_secret=raw_secret_never_leak_999"
                    },
                    "startsAt": "2026-11-12T04:10:02Z"
                },
                {
                    "status": "firing",
                    "fingerprint": "fp-disk-warn-02",
                    "labels": {
                        "alertname": "NvmeLowSpace",
                        "severity": "warning",
                        "service": "market-ingestor"
                    },
                    "annotations": {
                        "summary": "NVMe free < 15%"
                    }
                },
                {
                    "status": "resolved",
                    "fingerprint": "fp-pg-down-01",
                    "labels": {
                        "alertname": "TrueFillPostgresDown",
                        "severity": "critical",
                        "service": "postgres"
                    },
                    "annotations": {
                        "summary": "PG recovered"
                    }
                }
            ]
        })
        .to_string();

        // 1. Reject missing or wrong bearer token with 401.
        let unauth = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/internal/alerts/alertmanager")
                    .header("authorization", "Bearer invalid-token")
                    .header("content-type", "application/json")
                    .body(Body::from(payload.clone()))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // 2. First delivery accepts all 3 distinct (fingerprint, status) entries with 202 Accepted.
        let ok = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/internal/alerts/alertmanager")
                    .header("authorization", format!("Bearer {token}"))
                    .header("content-type", "application/json")
                    .body(Body::from(payload.clone()))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(ok.status(), StatusCode::ACCEPTED);
        let body = read_json(ok).await;
        assert_eq!(body["accepted"], 3);
        assert_eq!(body["duplicates_ignored"], 0);

        // Verify mapped severities and secret scrubbing in persisted alerting store.
        let rows = ctx.alert_store.notifications().await;
        assert_eq!(rows.len(), 3);
        let p0 = rows
            .iter()
            .find(|r| r.group_key.as_deref() == Some("am:fp-pg-down-01:firing"))
            .expect("p0 row");
        assert_eq!(p0.severity, AlertSeverity::P0);
        assert!(
            !p0.body_md_redacted
                .as_str()
                .contains("raw_secret_never_leak_999")
        );
        assert!(p0.body_md_redacted.as_str().contains("[REDACTED:SECRET]"));

        let p1 = rows
            .iter()
            .find(|r| r.group_key.as_deref() == Some("am:fp-disk-warn-02:firing"))
            .expect("p1 row");
        assert_eq!(p1.severity, AlertSeverity::P1);

        let resolved_p3 = rows
            .iter()
            .find(|r| r.group_key.as_deref() == Some("am:fp-pg-down-01:resolved"))
            .expect("resolved p3 row");
        assert_eq!(resolved_p3.severity, AlertSeverity::P3);

        // 3. Duplicate submission is cleanly deduplicated.
        let dup = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/internal/alerts/alertmanager")
                    .header("authorization", format!("Bearer {token}"))
                    .header("content-type", "application/json")
                    .body(Body::from(payload))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(dup.status(), StatusCode::ACCEPTED);
        let dup_body = read_json(dup).await;
        assert_eq!(dup_body["accepted"], 0);
        assert_eq!(dup_body["duplicates_ignored"], 3);
    }
}
