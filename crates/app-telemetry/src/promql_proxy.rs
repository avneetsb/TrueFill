//! Allowlisted `PromQueryId` range proxy with 5-minute Valkey degraded fallback (`tf-p5-f4-t05`).
//!
//! Strictly accepts ONLY the 10 compiled [`PromQueryId`] enum templates (zero arbitrary user
//! PromQL strings!) and caps output to `<= 180` downsampled points.

use std::sync::Arc;

use app_cache::CacheStore;
use app_core::{AppError, AppResult};
use app_pools::HttpClientPool;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

/// Maximum series points returned per chart query (`<= 180`).
pub const MAX_SERIES_POINTS: usize = 180;
/// Valkey fallback cache TTL in seconds (`5 minutes`).
pub const PROM_CACHE_TTL_SECS: u64 = 300;

/// Allowlisted metric query catalog (ZERO arbitrary PromQL injection!).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromQueryId {
    /// Order/API execution p50 latency (ms).
    OrderLatencyP50,
    /// Order/API execution p95 latency (ms).
    OrderLatencyP95,
    /// Order/API execution p99 latency (ms).
    OrderLatencyP99,
    /// Broker WebSocket tick lag (ms).
    BrokerWsLagMs,
    /// Process/host CPU usage (%).
    CpuUsagePct,
    /// Process resident memory (MB).
    MemoryRssMb,
    /// NATS JetStream pending stream depth.
    NatsStreamDepth,
    /// API gateway 5xx error rate over 5m.
    ApiErrorRate5m,
    /// PostgreSQL connection pool utilization (%).
    PgPoolUtilization,
    /// Secret Vault seal status (`1` unsealed, `0` sealed).
    VaultSealState,
    /// Remaining disk headroom (%).
    DiskHeadroomPct,
    /// Dropped non-blocking log events rate (`RACE-29`).
    DroppedLogsRate,
}

impl PromQueryId {
    /// Parse a query ID string strictly from the 12 allowlisted variants.
    pub fn parse_strict(raw: &str) -> AppResult<Self> {
        match raw.trim() {
            "order_latency_p50" | "OrderLatencyP50" => Ok(Self::OrderLatencyP50),
            "order_latency_p95" | "OrderLatencyP95" => Ok(Self::OrderLatencyP95),
            "order_latency_p99" | "OrderLatencyP99" => Ok(Self::OrderLatencyP99),
            "broker_ws_lag_ms" | "BrokerWsLagMs" => Ok(Self::BrokerWsLagMs),
            "cpu_usage_pct" | "CpuUsagePct" => Ok(Self::CpuUsagePct),
            "memory_rss_mb" | "MemoryRssMb" => Ok(Self::MemoryRssMb),
            "nats_stream_depth" | "NatsStreamDepth" => Ok(Self::NatsStreamDepth),
            "api_error_rate_5m" | "ApiErrorRate5m" => Ok(Self::ApiErrorRate5m),
            "pg_pool_utilization" | "PgPoolUtilization" => Ok(Self::PgPoolUtilization),
            "vault_seal_state" | "VaultSealState" => Ok(Self::VaultSealState),
            "disk_headroom_pct" | "DiskHeadroomPct" => Ok(Self::DiskHeadroomPct),
            "dropped_logs_rate" | "DroppedLogsRate" => Ok(Self::DroppedLogsRate),
            other => Err(AppError::Validation(format!(
                "unsupported metric query_id '{other}' (arbitrary PromQL is prohibited)"
            ))),
        }
    }

    /// Stable snake_case identifier for cache keys.
    #[must_use]
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::OrderLatencyP50 => "order_latency_p50",
            Self::OrderLatencyP95 => "order_latency_p95",
            Self::OrderLatencyP99 => "order_latency_p99",
            Self::BrokerWsLagMs => "broker_ws_lag_ms",
            Self::CpuUsagePct => "cpu_usage_pct",
            Self::MemoryRssMb => "memory_rss_mb",
            Self::NatsStreamDepth => "nats_stream_depth",
            Self::ApiErrorRate5m => "api_error_rate_5m",
            Self::PgPoolUtilization => "pg_pool_utilization",
            Self::VaultSealState => "vault_seal_state",
            Self::DiskHeadroomPct => "disk_headroom_pct",
            Self::DroppedLogsRate => "dropped_logs_rate",
        }
    }

    /// Compiled, cardinality-safe PromQL template for this metric.
    #[must_use]
    pub const fn promql_template(self) -> &'static str {
        match self {
            Self::OrderLatencyP50 => {
                "histogram_quantile(0.50, sum(rate(http_request_duration_seconds_bucket[5m])) by (le)) * 1000"
            }
            Self::OrderLatencyP95 => {
                "histogram_quantile(0.95, sum(rate(http_request_duration_seconds_bucket[5m])) by (le)) * 1000"
            }
            Self::OrderLatencyP99 => {
                "histogram_quantile(0.99, sum(rate(http_request_duration_seconds_bucket[5m])) by (le)) * 1000"
            }
            Self::BrokerWsLagMs => "max(tf_broker_ws_lag_ms) or vector(0)",
            Self::CpuUsagePct => {
                "sum(rate(process_cpu_seconds_total[1m])) * 100 or max(tf_process_cpu_pct) or vector(0)"
            }
            Self::MemoryRssMb => "sum(process_resident_memory_bytes) / 1048576 or vector(0)",
            Self::NatsStreamDepth => "sum(nats_stream_messages) or vector(0)",
            Self::ApiErrorRate5m => {
                "sum(rate(http_requests_total{status=~\"5..\"}[5m])) or vector(0)"
            }
            Self::PgPoolUtilization => "max(db_pool_active_connections) or vector(0)",
            Self::VaultSealState => "max(tf_vault_unsealed) or vector(1)",
            Self::DiskHeadroomPct => "min(tf_disk_headroom_pct) or vector(80)",
            Self::DroppedLogsRate => "rate(tf_logs_dropped_total[5m]) or vector(0)",
        }
    }
}

/// Allowed range windows (`15m`, `1h`, `6h`, `24h`, `7d`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetricWindow {
    /// Last 15 minutes.
    M15,
    /// Last 1 hour.
    H1,
    /// Last 6 hours.
    H6,
    /// Last 24 hours.
    H24,
    /// Last 7 days.
    D7,
}

impl MetricWindow {
    /// Strictly validate the requested time window string.
    pub fn parse_strict(raw: &str) -> AppResult<Self> {
        match raw.trim() {
            "15m" => Ok(Self::M15),
            "1h" => Ok(Self::H1),
            "6h" => Ok(Self::H6),
            "24h" => Ok(Self::H24),
            "7d" => Ok(Self::D7),
            other => Err(AppError::Validation(format!(
                "invalid metric window '{other}'; expected one of 15m, 1h, 6h, 24h, 7d"
            ))),
        }
    }

    /// Canonical string label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::M15 => "15m",
            Self::H1 => "1h",
            Self::H6 => "6h",
            Self::H24 => "24h",
            Self::D7 => "7d",
        }
    }

    /// Duration and step interval in seconds guaranteeing `<= 180` samples.
    #[must_use]
    pub const fn duration_and_step_secs(self) -> (i64, i64) {
        match self {
            Self::M15 => (15 * 60, 15),
            Self::H1 => (3600, 30),
            Self::H6 => (6 * 3600, 180),
            Self::H24 => (24 * 3600, 600),
            Self::D7 => (7 * 86_400, 3600),
        }
    }
}

/// One downsampled timestamp/value chart point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MetricPoint {
    /// Unix epoch seconds.
    pub ts_unix: i64,
    /// Numeric value.
    pub value: f64,
}

/// Normalized response from `GET /api/v1/monitor/metrics/query_range`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MetricRangeResponse {
    /// Queried metric ID.
    pub query_id: PromQueryId,
    /// Window label (`15m`, `1h`, `6h`, `24h`, `7d`).
    pub window: String,
    /// `true` when Prometheus (`--profile obs`) is offline and cached/fallback data is served.
    pub degraded: bool,
    /// Data source (`"prometheus"`, `"valkey_cache"`, or `"degraded_empty"`).
    pub source: String,
    /// Downsampled series (`<= 180` points).
    pub points: Vec<MetricPoint>,
    /// Generation timestamp (UTC).
    pub fetched_at: DateTime<Utc>,
}

/// Allowlisted Prometheus proxy with Valkey 5-minute degraded cache fallback.
#[derive(Clone)]
pub struct PromQlProxy {
    http: HttpClientPool,
    cache: Arc<dyn CacheStore>,
    prometheus_base_url: String,
}

impl PromQlProxy {
    /// Create a new [`PromQlProxy`] using workspace [`HttpClientPool`] and Valkey [`CacheStore`].
    #[must_use]
    pub fn new(
        http: HttpClientPool,
        cache: Arc<dyn CacheStore>,
        prometheus_base_url: impl Into<String>,
    ) -> Self {
        Self {
            http,
            cache,
            prometheus_base_url: prometheus_base_url.into().trim_end_matches('/').to_string(),
        }
    }

    fn cache_key(id: PromQueryId, win: MetricWindow) -> String {
        format!("mon:prom:{}:{}", id.as_key(), win.as_str())
    }

    /// Execute an allowlisted range query, caching live results in Valkey (`300s`) and gracefully
    /// returning cached `degraded: true, source: "valkey_cache"` whenever Prometheus is stopped.
    pub async fn query_range(
        &self,
        query_id: PromQueryId,
        window: MetricWindow,
        now: DateTime<Utc>,
    ) -> AppResult<MetricRangeResponse> {
        let (span_secs, step_secs) = window.duration_and_step_secs();
        let end_ts = now.timestamp();
        let start_ts = (now - Duration::seconds(span_secs)).timestamp();
        let url = format!("{}/api/v1/query_range", self.prometheus_base_url);
        let cache_key = Self::cache_key(query_id, window);
        let req_url = app_pools::reqwest::Url::parse_with_params(
            &url,
            &[
                ("query", query_id.promql_template()),
                ("start", &start_ts.to_string()),
                ("end", &end_ts.to_string()),
                ("step", &step_secs.to_string()),
            ],
        )
        .map_err(|e| AppError::Validation(format!("invalid prometheus url: {e}")))?;

        let live_attempt = self
            .http
            .client()
            .get(req_url)
            .timeout(std::time::Duration::from_secs(2))
            .send()
            .await;

        if let Ok(resp) = live_attempt
            && resp.status().is_success()
            && let Ok(body) = resp.json::<serde_json::Value>().await
        {
            let points = downsample_points(parse_prometheus_values(&body), MAX_SERIES_POINTS);
            let res = MetricRangeResponse {
                query_id,
                window: window.as_str().to_string(),
                degraded: false,
                source: "prometheus".to_string(),
                points,
                fetched_at: now,
            };
            if let Ok(serialized) = serde_json::to_string(&res) {
                let _ = self
                    .cache
                    .set_raw(&cache_key, &serialized, PROM_CACHE_TTL_SECS)
                    .await;
            }
            return Ok(res);
        }

        // Graceful degraded fallback: return Valkey cache instead of HTTP 500!
        if let Ok(Some(cached_raw)) = self.cache.get_raw(&cache_key).await
            && let Ok(mut cached) = serde_json::from_str::<MetricRangeResponse>(&cached_raw)
        {
            cached.degraded = true;
            cached.source = "valkey_cache".to_string();
            return Ok(cached);
        }

        Ok(MetricRangeResponse {
            query_id,
            window: window.as_str().to_string(),
            degraded: true,
            source: "degraded_empty".to_string(),
            points: Vec::new(),
            fetched_at: now,
        })
    }

    /// Probe Prometheus `/-/ready`, returning `(reachable, latency_ms)`.
    pub async fn check_ready(&self) -> (bool, u32) {
        let url = format!("{}/-/ready", self.prometheus_base_url);
        let t0 = std::time::Instant::now();
        let ok = self
            .http
            .client()
            .get(&url)
            .timeout(std::time::Duration::from_millis(1_500))
            .send()
            .await
            .is_ok_and(|r| r.status().is_success());
        let ms = u32::try_from(t0.elapsed().as_millis()).unwrap_or(u32::MAX);
        (ok, ms)
    }

    /// Query actual Prometheus TSDB disk bytes (blocks + head chunks), returning `None` if stopped.
    pub async fn query_tsdb_storage_bytes(&self) -> Option<u64> {
        let url = format!("{}/api/v1/query", self.prometheus_base_url);
        let req_url = app_pools::reqwest::Url::parse_with_params(
            &url,
            &[(
                "query",
                "sum(prometheus_tsdb_storage_blocks_bytes) + sum(prometheus_tsdb_head_chunks_storage_size_bytes)",
            )],
        )
        .ok()?;
        let resp = self
            .http
            .client()
            .get(req_url)
            .timeout(std::time::Duration::from_millis(1_500))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body = resp.json::<serde_json::Value>().await.ok()?;
        let val_str = body
            .pointer("/data/result/0/value/1")
            .and_then(|v| v.as_str())?;
        let parsed = val_str.parse::<f64>().ok()?;
        if parsed.is_finite() && parsed >= 0.0 {
            Some(parsed as u64)
        } else {
            None
        }
    }
}

fn parse_prometheus_values(body: &serde_json::Value) -> Vec<MetricPoint> {
    let mut out = Vec::new();
    let Some(values) = body
        .pointer("/data/result/0/values")
        .and_then(serde_json::Value::as_array)
    else {
        return out;
    };
    for pair in values {
        if let Some(arr) = pair.as_array()
            && arr.len() >= 2
        {
            let ts = arr[0]
                .as_f64()
                .map(|f| f as i64)
                .or_else(|| arr[0].as_i64())
                .unwrap_or(0);
            let val = arr[1]
                .as_str()
                .and_then(|s| s.parse::<f64>().ok())
                .or_else(|| arr[1].as_f64())
                .unwrap_or(0.0);
            if val.is_finite() {
                out.push(MetricPoint {
                    ts_unix: ts,
                    value: val,
                });
            }
        }
    }
    out
}

fn downsample_points(points: Vec<MetricPoint>, max_points: usize) -> Vec<MetricPoint> {
    if points.len() <= max_points || max_points == 0 {
        return points;
    }
    let stride = points.len().div_ceil(max_points);
    points
        .into_iter()
        .step_by(stride)
        .take(max_points)
        .collect()
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use app_cache::InMemoryCache;
    use app_config::AppConfig;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn allowlist_cap_180_points_invalid_window_and_valkey_degraded_fallback() {
        assert!(PromQueryId::parse_strict("up{job=~\".*\"}").is_err());
        assert!(MetricWindow::parse_strict("30d").is_err());
        assert_eq!(MetricWindow::parse_strict("1h").unwrap(), MetricWindow::H1);

        let server = MockServer::start().await;
        let values: Vec<serde_json::Value> = (0..300)
            .map(|i| serde_json::json!([1_735_000_000 + i * 10, format!("{:.2}", i as f64 * 0.5)]))
            .collect();
        Mock::given(method("GET"))
            .and(path("/api/v1/query_range"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "status": "success",
                "data": { "resultType": "matrix", "result": [{ "metric": {}, "values": values }] }
            })))
            .up_to_n_times(1)
            .mount(&server)
            .await;

        let pool = HttpClientPool::build(&AppConfig::for_tests()).unwrap();
        let cache = Arc::new(InMemoryCache::default());
        let proxy = PromQlProxy::new(pool, cache, server.uri());
        let now = Utc::now();

        // 1. Live response downsampled strictly <= 180 points and cached in Valkey
        let live = proxy
            .query_range(PromQueryId::OrderLatencyP95, MetricWindow::H1, now)
            .await
            .unwrap();
        assert!(!live.degraded);
        assert_eq!(live.source, "prometheus");
        assert!(live.points.len() <= 180 && !live.points.is_empty());

        // 2. Subsequent Prometheus 503 serves Valkey fallback with degraded: true
        Mock::given(method("GET"))
            .and(path("/api/v1/query_range"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;
        let fallback = proxy
            .query_range(PromQueryId::OrderLatencyP95, MetricWindow::H1, now)
            .await
            .unwrap();
        assert!(fallback.degraded);
        assert_eq!(fallback.source, "valkey_cache");
        assert_eq!(fallback.points.len(), live.points.len());

        // 3. p50 & p99 variants accepted + TSDB storage query parsed
        assert_eq!(
            PromQueryId::parse_strict("order_latency_p50").unwrap(),
            PromQueryId::OrderLatencyP50
        );
        assert_eq!(
            PromQueryId::parse_strict("order_latency_p99").unwrap(),
            PromQueryId::OrderLatencyP99
        );
        Mock::given(method("GET"))
            .and(path("/api/v1/query"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "status": "success",
                "data": { "resultType": "vector", "result": [{ "metric": {}, "value": [1_735_000_000, "184549376"] }] }
            })))
            .mount(&server)
            .await;
        assert_eq!(proxy.query_tsdb_storage_bytes().await, Some(184_549_376));
    }
}
