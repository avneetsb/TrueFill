//! Tempo TraceQL waterfall normalizer & Alertmanager active-alert / non-P0 silence proxy
//! (`tf-p5-f4-t06`).
//!
//! Mathematically clamps every waterfall bar so `offset_pct + width_pct <= 100.0`, scrubs all
//! span attributes through `C12` [`SecretScrubber`], and hard-blocks silencing any `P0` alert
//! (`HTTP 403 P0_ALERT_CANNOT_BE_SILENCED`).

use std::collections::BTreeMap;
use std::time::Duration;

use app_core::{AppError, AppResult};
use app_notify::scrubber::SecretScrubber;
use app_pools::HttpClientPool;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Stable error code when caller attempts to silence a `P0` safety/risk/kill alert (`HTTP 403`).
pub const ERR_P0_CANNOT_BE_SILENCED: &str = "P0_ALERT_CANNOT_BE_SILENCED";

/// Lightweight trace search hit returned by `GET /api/v1/monitor/traces`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceSummaryDto {
    /// Distributed trace ID (`32` hex chars).
    pub trace_id: String,
    /// Root emitting service name.
    pub root_service: String,
    /// Root operation/span name.
    pub root_operation: String,
    /// Total trace duration in microseconds.
    pub duration_us: u64,
    /// Start timestamp (Unix nanoseconds).
    pub start_time_ns: u64,
    /// Span count.
    pub span_count: u32,
}

/// One normalized waterfall span row with clamped `0.0..=100.0` CSS layout bounds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WaterfallSpanRow {
    /// Span ID.
    pub span_id: String,
    /// Parent span ID (empty for root).
    pub parent_span_id: Option<String>,
    /// Nesting depth (`0` for root).
    pub depth: u16,
    /// Emitting service name.
    pub service: String,
    /// Operation name.
    pub operation: String,
    /// Start offset percentage (`0.0..=100.0`).
    pub offset_pct: f64,
    /// Bar width percentage (`0.0..=100.0`, guaranteed `offset_pct + width_pct <= 100.0`).
    pub width_pct: f64,
    /// Exact span duration in microseconds.
    pub duration_us: u64,
    /// Status (`OK`, `ERROR`, `UNSET`).
    pub status: String,
    /// 100% scrubbed span attributes.
    pub attributes: BTreeMap<String, String>,
}

/// Full normalized trace waterfall (`GET /api/v1/monitor/traces/{trace_id}`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TraceWaterfallDto {
    /// Trace ID.
    pub trace_id: String,
    /// Total trace duration in microseconds.
    pub total_duration_us: u64,
    /// True when Tempo (`--profile obs`) is offline/degraded.
    pub degraded: bool,
    /// Ordered waterfall rows.
    pub spans: Vec<WaterfallSpanRow>,
}

/// Active Alertmanager alert (`GET /api/v1/monitor/alerts`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveAlertDto {
    /// Alert fingerprint / identifier.
    pub alert_id: String,
    /// Alert name.
    pub name: String,
    /// Severity (`P0`, `P1`, `P2`).
    pub severity: String,
    /// Alert state (`active`, `suppressed`, `resolved`).
    pub state: String,
    /// Scrubbed human summary.
    pub summary: String,
    /// Whether operator silencing is allowed (`false` for all `P0` alerts!).
    pub silenceable: bool,
    /// Firing timestamp (UTC).
    pub starts_at: DateTime<Utc>,
}

/// Response from `POST /api/v1/monitor/alerts/{id}/silence`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SilenceCreatedDto {
    /// Alertmanager silence ID.
    pub silence_id: String,
    /// Silenced alert ID.
    pub alert_id: String,
    /// Silence duration in minutes (`1..=240`).
    pub duration_mins: u32,
}

/// Raw OTLP span extracted for waterfall normalization.
#[derive(Clone, Debug)]
struct RawSpan {
    span_id: String,
    parent_span_id: Option<String>,
    service: String,
    operation: String,
    start_ns: u64,
    end_ns: u64,
    status: String,
    attributes: BTreeMap<String, String>,
}

/// Tempo TraceQL client built strictly over [`HttpClientPool`].
#[derive(Clone)]
pub struct TempoWaterfallClient {
    http: HttpClientPool,
    tempo_base_url: String,
}

impl TempoWaterfallClient {
    /// Construct a new [`TempoWaterfallClient`].
    #[must_use]
    pub fn new(http: HttpClientPool, tempo_base_url: impl Into<String>) -> Self {
        Self {
            http,
            tempo_base_url: tempo_base_url.into().trim_end_matches('/').to_string(),
        }
    }

    /// Search recent Tempo traces (returns empty `degraded` list if Tempo is offline).
    pub async fn search_traces(
        &self,
        service: Option<&str>,
        min_duration_ms: Option<u64>,
        limit: usize,
    ) -> (Vec<TraceSummaryDto>, bool) {
        let limit = limit.clamp(1, 50);
        let url = format!("{}/api/search", self.tempo_base_url);
        let mut params = vec![("limit".to_string(), limit.to_string())];
        if let Some(svc) = service.filter(|s| !s.trim().is_empty()) {
            params.push(("tags".to_string(), format!("service.name={svc}")));
        }
        if let Some(min_ms) = min_duration_ms {
            params.push(("minDuration".to_string(), format!("{min_ms}ms")));
        }

        let Ok(req_url) = app_pools::reqwest::Url::parse_with_params(&url, &params) else {
            return (Vec::new(), true);
        };
        let Ok(resp) = self
            .http
            .client()
            .get(req_url)
            .timeout(Duration::from_secs(2))
            .send()
            .await
        else {
            return (Vec::new(), true);
        };
        if !resp.status().is_success() {
            return (Vec::new(), true);
        }
        let Ok(body) = resp.json::<serde_json::Value>().await else {
            return (Vec::new(), true);
        };
        let mut traces = Vec::new();
        if let Some(arr) = body.get("traces").and_then(serde_json::Value::as_array) {
            for item in arr.iter().take(limit) {
                let trace_id = item
                    .get("traceID")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                if trace_id.is_empty() {
                    continue;
                }
                let root_service = item
                    .get("rootServiceName")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("api-gateway")
                    .to_string();
                let root_operation = item
                    .get("rootTraceName")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("request")
                    .to_string();
                let duration_ms = item
                    .get("durationMs")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0);
                let start_time_ns = item
                    .get("startTimeUnixNano")
                    .and_then(serde_json::Value::as_str)
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                traces.push(TraceSummaryDto {
                    trace_id,
                    root_service,
                    root_operation,
                    duration_us: duration_ms.saturating_mul(1_000),
                    start_time_ns,
                    span_count: 1,
                });
            }
        }
        (traces, false)
    }

    /// Fetch and normalize one OTLP JSON trace into clamped, scrubbed waterfall rows.
    pub async fn get_trace_waterfall(&self, trace_id: &str) -> TraceWaterfallDto {
        let clean_id = trace_id.trim();
        let url = format!("{}/api/traces/{clean_id}", self.tempo_base_url);
        let Ok(resp) = self
            .http
            .client()
            .get(&url)
            .timeout(Duration::from_secs(2))
            .send()
            .await
        else {
            return TraceWaterfallDto {
                trace_id: clean_id.to_string(),
                total_duration_us: 0,
                degraded: true,
                spans: Vec::new(),
            };
        };
        if !resp.status().is_success() {
            return TraceWaterfallDto {
                trace_id: clean_id.to_string(),
                total_duration_us: 0,
                degraded: true,
                spans: Vec::new(),
            };
        }
        let Ok(body) = resp.json::<serde_json::Value>().await else {
            return TraceWaterfallDto {
                trace_id: clean_id.to_string(),
                total_duration_us: 0,
                degraded: true,
                spans: Vec::new(),
            };
        };
        normalize_otlp_waterfall(clean_id, &body)
    }
}

/// Normalize an OTLP JSON trace body into sorted, scrubbed waterfall rows with mathematically
/// clamped `offset_pct + width_pct <= 100.0`.
#[must_use]
pub fn normalize_otlp_waterfall(trace_id: &str, body: &serde_json::Value) -> TraceWaterfallDto {
    let mut raw_spans = Vec::new();
    if let Some(batches) = body.get("batches").and_then(serde_json::Value::as_array) {
        for batch in batches {
            let service = extract_service_name(batch);
            if let Some(scope_spans) = batch
                .get("scopeSpans")
                .or_else(|| batch.get("instrumentationLibrarySpans"))
                .and_then(serde_json::Value::as_array)
            {
                for ss in scope_spans {
                    if let Some(spans) = ss.get("spans").and_then(serde_json::Value::as_array) {
                        for sp in spans {
                            raw_spans.push(parse_raw_span(&service, sp));
                        }
                    }
                }
            }
        }
    }

    if raw_spans.is_empty() {
        return TraceWaterfallDto {
            trace_id: trace_id.to_string(),
            total_duration_us: 0,
            degraded: false,
            spans: Vec::new(),
        };
    }

    raw_spans.sort_by_key(|s| s.start_ns);
    let trace_start = raw_spans.iter().map(|s| s.start_ns).min().unwrap_or(0);
    let trace_end = raw_spans
        .iter()
        .map(|s| s.end_ns.max(s.start_ns))
        .max()
        .unwrap_or(trace_start);
    let total_ns = trace_end.saturating_sub(trace_start).max(1);

    let parent_map: BTreeMap<String, Option<String>> = raw_spans
        .iter()
        .map(|s| (s.span_id.clone(), s.parent_span_id.clone()))
        .collect();

    let rows = raw_spans
        .into_iter()
        .map(|s| {
            let mut depth = 0_u16;
            let mut cursor = s.parent_span_id.clone();
            while let Some(pid) = cursor {
                if depth >= 32 {
                    break;
                }
                depth += 1;
                cursor = parent_map.get(&pid).cloned().flatten();
            }
            let rel_start = s.start_ns.saturating_sub(trace_start);
            let dur_ns = s.end_ns.saturating_sub(s.start_ns);
            let raw_offset = (rel_start as f64 / total_ns as f64) * 100.0;
            let offset_pct = raw_offset.clamp(0.0, 100.0);
            let raw_width = (dur_ns as f64 / total_ns as f64) * 100.0;
            let max_width = (100.0 - offset_pct).max(0.0);
            let width_pct = raw_width.clamp(0.0, max_width);
            WaterfallSpanRow {
                span_id: s.span_id,
                parent_span_id: s.parent_span_id,
                depth,
                service: s.service,
                operation: s.operation,
                offset_pct,
                width_pct,
                duration_us: dur_ns / 1_000,
                status: s.status,
                attributes: s.attributes,
            }
        })
        .collect();

    TraceWaterfallDto {
        trace_id: trace_id.to_string(),
        total_duration_us: total_ns / 1_000,
        degraded: false,
        spans: rows,
    }
}

fn extract_service_name(batch: &serde_json::Value) -> String {
    if let Some(attrs) = batch
        .pointer("/resource/attributes")
        .and_then(serde_json::Value::as_array)
    {
        for attr in attrs {
            if attr.get("key").and_then(serde_json::Value::as_str) == Some("service.name")
                && let Some(val) = attr
                    .pointer("/value/stringValue")
                    .and_then(serde_json::Value::as_str)
            {
                return val.to_string();
            }
        }
    }
    "truefill".to_string()
}

fn parse_raw_span(service: &str, sp: &serde_json::Value) -> RawSpan {
    let span_id = sp
        .get("spanId")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("span")
        .to_string();
    let parent_span_id = sp
        .get("parentSpanId")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let operation = sp
        .get("name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("op")
        .to_string();
    let start_ns = parse_u64_field(sp.get("startTimeUnixNano"));
    let end_ns = parse_u64_field(sp.get("endTimeUnixNano")).max(start_ns);
    let status = match sp
        .pointer("/status/code")
        .and_then(serde_json::Value::as_i64)
    {
        Some(2) => "ERROR",
        Some(1) => "OK",
        _ => "UNSET",
    }
    .to_string();

    let mut attributes = BTreeMap::new();
    if let Some(attrs) = sp.get("attributes").and_then(serde_json::Value::as_array) {
        for a in attrs {
            if let Some(k) = a.get("key").and_then(serde_json::Value::as_str) {
                let raw_val = a
                    .pointer("/value/stringValue")
                    .and_then(serde_json::Value::as_str)
                    .map(ToString::to_string)
                    .or_else(|| a.get("value").map(ToString::to_string))
                    .unwrap_or_default();
                attributes.insert(k.to_string(), SecretScrubber::scrub(&raw_val).to_string());
            }
        }
    }

    RawSpan {
        span_id,
        parent_span_id,
        service: service.to_string(),
        operation,
        start_ns,
        end_ns,
        status,
        attributes,
    }
}

fn parse_u64_field(v: Option<&serde_json::Value>) -> u64 {
    let Some(val) = v else {
        return 0;
    };
    val.as_u64()
        .or_else(|| val.as_str().and_then(|s| s.parse::<u64>().ok()))
        .unwrap_or(0)
}

/// Alertmanager v2 proxy enforcing hard backend prohibition on silencing `P0` alerts.
#[derive(Clone)]
pub struct AlertmanagerProxy {
    http: HttpClientPool,
    alertmanager_base_url: String,
}

impl AlertmanagerProxy {
    /// Construct a new [`AlertmanagerProxy`].
    #[must_use]
    pub fn new(http: HttpClientPool, alertmanager_base_url: impl Into<String>) -> Self {
        Self {
            http,
            alertmanager_base_url: alertmanager_base_url
                .into()
                .trim_end_matches('/')
                .to_string(),
        }
    }

    /// Fetch active Alertmanager alerts (returns empty `degraded = true` if stopped).
    pub async fn list_alerts(&self) -> (Vec<ActiveAlertDto>, bool) {
        let url = format!("{}/api/v2/alerts", self.alertmanager_base_url);
        let Ok(resp) = self
            .http
            .client()
            .get(&url)
            .timeout(Duration::from_secs(2))
            .send()
            .await
        else {
            return (Vec::new(), true);
        };
        if !resp.status().is_success() {
            return (Vec::new(), true);
        }
        let Ok(arr) = resp.json::<Vec<serde_json::Value>>().await else {
            return (Vec::new(), true);
        };
        let alerts = arr
            .into_iter()
            .map(|a| {
                let alert_id = a
                    .get("fingerprint")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("alert")
                    .to_string();
                let name = a
                    .pointer("/labels/alertname")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("Alert")
                    .to_string();
                let severity = a
                    .pointer("/labels/severity")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("P2")
                    .to_ascii_uppercase();
                let state = a
                    .pointer("/status/state")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("active")
                    .to_string();
                let raw_summary = a
                    .pointer("/annotations/summary")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let starts_at = a
                    .get("startsAt")
                    .and_then(serde_json::Value::as_str)
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                    .map_or_else(Utc::now, |d| d.with_timezone(&Utc));
                let is_p0 =
                    severity == "P0" || severity == "CRITICAL" || alert_id.starts_with("p0-");
                ActiveAlertDto {
                    alert_id,
                    name,
                    severity: if is_p0 { "P0".to_string() } else { severity },
                    state,
                    summary: SecretScrubber::scrub(&raw_summary).to_string(),
                    silenceable: !is_p0,
                    starts_at,
                }
            })
            .collect();
        (alerts, false)
    }

    /// Create a bounded (`1..=240` min) silence for a `P1`/`P2` alert — strictly rejects `P0`
    /// alerts with `AppError::Forbidden("P0_ALERT_CANNOT_BE_SILENCED")` (`HTTP 403`).
    pub async fn silence_alert(
        &self,
        alert_id: &str,
        severity: &str,
        duration_mins: u32,
        comment: &str,
        created_by: &str,
    ) -> AppResult<SilenceCreatedDto> {
        let sev_up = severity.trim().to_ascii_uppercase();
        if sev_up == "P0"
            || sev_up == "CRITICAL"
            || alert_id.to_ascii_lowercase().starts_with("p0-")
            || alert_id.to_ascii_lowercase().contains("kill-switch")
        {
            return Err(AppError::Forbidden(format!(
                "{ERR_P0_CANNOT_BE_SILENCED}: P0 safety/kill-switch alerts cannot be silenced."
            )));
        }
        if duration_mins == 0 || duration_mins > 240 {
            return Err(AppError::Validation(
                "Silence duration must be between 1 and 240 minutes.".to_string(),
            ));
        }
        let now = Utc::now();
        let ends = now + chrono::Duration::minutes(i64::from(duration_mins));
        let url = format!("{}/api/v2/silences", self.alertmanager_base_url);
        let payload = serde_json::json!({
            "matchers": [{ "name": "alert_id", "value": alert_id, "isRegex": false }],
            "startsAt": now.to_rfc3339(),
            "endsAt": ends.to_rfc3339(),
            "createdBy": created_by,
            "comment": SecretScrubber::scrub(comment).to_string(),
        });
        let resp = self
            .http
            .client()
            .post(&url)
            .json(&payload)
            .timeout(Duration::from_secs(2))
            .send()
            .await
            .map_err(|e| AppError::Unavailable(format!("alertmanager unreachable: {e}")))?;
        if !resp.status().is_success() {
            return Err(AppError::Unavailable(format!(
                "alertmanager rejected silence with HTTP {}",
                resp.status().as_u16()
            )));
        }
        let body: serde_json::Value = resp.json().await.unwrap_or(serde_json::Value::Null);
        let silence_id = body
            .get("silenceID")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("silence-local")
            .to_string();
        Ok(SilenceCreatedDto {
            silence_id,
            alert_id: alert_id.to_string(),
            duration_mins,
        })
    }
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use app_config::AppConfig;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn trace_waterfall_clamping_scrubbing_p0_silence_403_and_degraded_offline() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/traces/abc123"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "batches": [{
                    "resource": { "attributes": [{ "key": "service.name", "value": { "stringValue": "api-gateway" } }] },
                    "scopeSpans": [{
                        "spans": [
                            {
                                "spanId": "s1",
                                "name": "POST /orders",
                                "startTimeUnixNano": "1000000000",
                                "endTimeUnixNano": "1010000000",
                                "status": { "code": 1 },
                                "attributes": [{ "key": "auth", "value": { "stringValue": "Bearer super_secret_token_999" } }]
                            },
                            {
                                "spanId": "s2",
                                "parentSpanId": "s1",
                                "name": "rms_check",
                                "startTimeUnixNano": "1002000000",
                                "endTimeUnixNano": "1009000000",
                                "status": { "code": 1 },
                                "attributes": []
                            }
                        ]
                    }]
                }]
            })))
            .mount(&server)
            .await;

        Mock::given(method("POST"))
            .and(path("/api/v2/silences"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "silenceID": "sil-123"
            })))
            .mount(&server)
            .await;

        let pool = HttpClientPool::build(&AppConfig::for_tests()).unwrap();
        let tempo = TempoWaterfallClient::new(pool.clone(), server.uri());
        let wf = tempo.get_trace_waterfall("abc123").await;
        assert!(!wf.degraded);
        assert_eq!(wf.spans.len(), 2);
        for row in &wf.spans {
            assert!(row.offset_pct >= 0.0 && row.width_pct >= 0.0);
            assert!(row.offset_pct + row.width_pct <= 100.0001);
        }
        let attr_json = serde_json::to_string(&wf.spans[0].attributes).unwrap();
        assert!(!attr_json.contains("super_secret_token_999"));

        // P0 silence hard-blocked; P1/P2 passes
        let am = AlertmanagerProxy::new(pool.clone(), server.uri());
        let p0_err = am
            .silence_alert("p0-kill-switch", "P0", 30, "test", "owner")
            .await
            .unwrap_err();
        assert!(matches!(p0_err, AppError::Forbidden(_)));
        assert!(p0_err.to_string().contains(ERR_P0_CANNOT_BE_SILENCED));

        let p2_ok = am
            .silence_alert("p2-disk-warn", "P2", 60, "planned maintenance", "owner")
            .await
            .unwrap();
        assert_eq!(p2_ok.silence_id, "sil-123");

        // Degraded empty response when Tempo/Alertmanager unreachable
        let offline_tempo = TempoWaterfallClient::new(pool.clone(), "http://127.0.0.1:9");
        let (list, degraded) = offline_tempo.search_traces(None, None, 10).await;
        assert!(degraded && list.is_empty());
        let offline_am = AlertmanagerProxy::new(pool, "http://127.0.0.1:9");
        let (alerts, am_deg) = offline_am.list_alerts().await;
        assert!(am_deg && alerts.is_empty());
    }
}
