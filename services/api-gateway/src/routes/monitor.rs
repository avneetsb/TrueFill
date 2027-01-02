//! Unified Observability, Logs & Monitoring REST & real `150 ms` batched WebSocket routes
//! (`tf-p5-f4-t08`).
//!
//! Mounts all 14 `/api/v1/monitor/*` routes + `WS /ws/v1/monitor/logs` behind auth:
//! - Allows read-only `read:logs`/`read:metrics` `tf_ak_*` API keys on read endpoints.
//! - Rejects read-only API keys (`403`) on `POST /alerts/{id}/silence`, `POST /storage/trim`,
//!   saved-view/bookmark mutations, and `POST /export-bundle`.
//! - Hard-blocks silencing `P0`/critical alerts authoritatively against server/Alertmanager state
//!   (`403 P0_ALERT_CANNOT_BE_SILENCED`).
//! - Persists saved views, incident bookmarks, and storage audits to PostgreSQL `m0027`
//!   (`MonitorPgRepository`) with zero raw logs or raw metrics in PostgreSQL.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use app_audit::{AuditStore, NewAuditEntry};
use app_auth::AuthPrincipal;
use app_cache::CacheStore;
use app_config::AppConfig;
use app_core::AppError;
use app_http::ErrorBody;
use app_pools::{DbPool, HttpClientPool, QueuePool};
use app_telemetry::log_archive::{
    ARCHIVE_AUTO_TRIM_TARGET_BYTES, ARCHIVE_MAX_AGE_DAYS, ARCHIVE_MAX_BYTES, query_archive_logs,
    trim_log_archive_dir,
};
use app_telemetry::log_layer::{LogEntry, RingBufferLogStore, query_tf_logs_stream_bytes};
use app_telemetry::pg_store::{
    IncidentBookmarkRecord, MonitorPgRepository, SavedMonitorViewRecord,
};
use app_telemetry::promql_proxy::{MetricWindow, PromQlProxy, PromQueryId};
use app_telemetry::support_bundle::{
    OBSERVABILITY_STORAGE_CAP_BYTES, ServiceHealthSummary, StorageBudgetDto, StorageCapAuditor,
    SupportBundleExporter,
};
use app_telemetry::tempo_client::{
    ActiveAlertDto, AlertmanagerProxy, ERR_P0_CANNOT_BE_SILENCED, TempoWaterfallClient,
    is_non_silenceable_p0, validate_trace_id,
};
use axum::Json;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Extension, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use futures::StreamExt as _;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::auth::AuthGatewayState;
use crate::zero_trust::AuthenticatedOperator;

/// Server-side WS log flush batch cadence (`150 ms`, max `200` lines/frame).
pub const LOG_WS_BATCH_INTERVAL_MS: u64 = 150;
/// Maximum scrubbed log lines emitted in a single WS batch frame.
pub const LOG_WS_MAX_LINES_PER_FRAME: usize = 200;
/// Maximum JSON filter/query payload size stored in PG metadata (`16 KiB`).
const MAX_METADATA_JSON_BYTES: usize = 16 * 1024;
/// Maximum bookmark note length.
const MAX_BOOKMARK_NOTE_CHARS: usize = 2_000;
/// Maximum silence comment length.
const MAX_SILENCE_COMMENT_CHARS: usize = 500;

/// Service health matrix response (`GET /api/v1/monitor/health`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct MonitorHealthResponseDto {
    /// Overall health (`healthy` | `degraded`).
    pub status: String,
    /// Per-service probed status entries.
    #[schema(value_type = Vec<serde_json::Value>)]
    pub services: Vec<ServiceHealthSummary>,
    /// Number of healthy core/infra/trading services.
    pub healthy_count: usize,
    /// Total core/infra services expected.
    pub total_core_count: usize,
    /// `ERROR` log lines captured in the last 60 minutes.
    pub errors_1h: u64,
    /// `WARN` log lines captured in the last 60 minutes.
    pub warnings_1h: u64,
    /// Observed p99 latency in microseconds (when available).
    pub order_p99_us: u64,
    /// Non-blocking dropped log events (`RACE-29`).
    pub dropped_logs_total: u64,
    /// True when the optional observability profile (Prometheus/Tempo/Grafana) is reachable.
    pub obs_profile_active: bool,
    /// True when combined monitoring storage is `<= 1.28 GB`.
    pub storage_within_cap: bool,
    /// Snapshot timestamp (UTC).
    pub as_of: DateTime<Utc>,
}

/// Grafana SSO status & reachability response (`GET /api/v1/monitor/grafana-status`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct MonitorGrafanaStatusDto {
    /// True when Grafana container responds healthy on `/api/health`.
    pub reachable: bool,
    /// True when Grafana auth-proxy SSO is enabled.
    pub sso_enabled: bool,
    /// Auth proxy identity header forwarded by Caddy `forward_auth`.
    pub auth_proxy_header: String,
    /// Relative deep-link path behind Caddy ingress.
    pub deep_link_url: String,
    /// True when self-service sign-up is disabled.
    pub sign_up_disabled: bool,
    /// True when anonymous access is blocked.
    pub anonymous_disabled: bool,
    /// True when Caddy `forward_auth` protects `/grafana*`.
    pub caddy_forward_auth: bool,
    /// Grafana version reported by `/api/health` (if reachable).
    pub version: Option<String>,
    /// Plain-English operator status explanation.
    pub status_note: String,
    /// Probe timestamp (UTC).
    pub as_of: DateTime<Utc>,
}

/// Saved log/metric filter view (`monitor_saved_views`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct SavedMonitorViewDto {
    /// View UUID.
    pub view_id: Uuid,
    /// Operator-chosen title.
    pub title: String,
    /// Filter JSON payload.
    pub filter_json: serde_json::Value,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
}

/// Request body for `POST /api/v1/monitor/saved-views`.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateSavedViewRequest {
    /// Title (`1..=120` chars).
    pub title: String,
    /// Saved filter criteria.
    #[serde(default)]
    pub filter_json: serde_json::Value,
}

/// Incident bookmark (`monitor_incident_bookmarks`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct IncidentBookmarkDto {
    /// Bookmark UUID.
    pub bookmark_id: Uuid,
    /// Kind (`log_filter`, `trace_id`, `metric_window`).
    pub kind: String,
    /// Short title.
    pub title: String,
    /// Query payload.
    pub query_json: serde_json::Value,
    /// Operator investigation note.
    pub note: String,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
}

/// Request body for `POST /api/v1/monitor/bookmarks`.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateBookmarkRequest {
    /// Bookmark kind (`log_filter`, `trace_id`, `metric_window`).
    pub kind: String,
    /// Short title (`1..=160` chars).
    pub title: String,
    /// Query JSON.
    #[serde(default)]
    pub query_json: serde_json::Value,
    /// Operator note (`<= 2000` chars).
    #[serde(default)]
    pub note: String,
}

/// Request body for `POST /api/v1/monitor/alerts/{id}/silence`.
#[derive(Debug, Deserialize, ToSchema)]
pub struct SilenceAlertRequest {
    /// Alert severity (`P0`, `P1`, `P2`). Server always verifies authoritatively against live state.
    #[serde(default = "default_p2")]
    pub severity: String,
    /// Duration in minutes (`1..=240`).
    #[serde(default = "default_silence_mins")]
    pub duration_mins: u32,
    /// Plain-English silence reason (`<= 500` chars).
    #[serde(default)]
    pub comment: String,
}

fn default_p2() -> String {
    "P2".to_string()
}

fn default_silence_mins() -> u32 {
    30
}

/// Request body for `POST /api/v1/monitor/export-bundle`.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ExportBundleRequest {
    /// Lookback window in minutes (`5..=180`, default `30`).
    #[serde(default = "default_window_mins")]
    pub window_mins: u32,
    /// Optional subset of service names.
    #[serde(default)]
    pub services: Vec<String>,
}

fn default_window_mins() -> u32 {
    30
}

/// Query params for `GET /api/v1/monitor/logs`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct MonitorLogsQuery {
    /// Service name filter.
    pub service: Option<String>,
    /// Log level filter.
    pub level: Option<String>,
    /// Distributed trace ID filter.
    pub trace_id: Option<String>,
    /// Substring query filter.
    pub q: Option<String>,
    /// Optional lower time bound (RFC3339 or relative `15m`, `1h`, `6h`, `24h`, `7d`, `14d`).
    pub since: Option<String>,
    /// Max lines (`1..=500`, default `200`).
    pub limit: Option<usize>,
}

/// Query params for `GET /api/v1/monitor/metrics/query_range`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct MetricsRangeQuery {
    /// Allowlisted `PromQueryId` key.
    pub query_id: Option<String>,
    /// Window (`15m`, `1h`, `6h`, `24h`, `7d`).
    pub window: Option<String>,
}

/// Query params for `GET /api/v1/monitor/traces`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct TraceSearchQuery {
    /// Service filter.
    pub service: Option<String>,
    /// Minimum trace duration in milliseconds.
    pub min_duration_ms: Option<u64>,
    /// Result limit (`1..=50`).
    pub limit: Option<usize>,
}

/// Batched WebSocket frame payload emitted every `150 ms` (`max 200` lines/frame).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct MonitorLogBatchFrame {
    /// Flush interval cadence (`150`).
    pub batch_interval_ms: u64,
    /// Max lines per frame (`200`).
    pub max_lines_per_frame: usize,
    /// Total dropped lines since process start (`RACE-29`).
    pub dropped_total: u64,
    /// Scrubbed log lines in this batch.
    #[schema(value_type = Vec<serde_json::Value>)]
    pub lines: Vec<LogEntry>,
}

/// Shared Monitor gateway state.
#[derive(Clone)]
pub struct MonitorGatewayState {
    /// In-RAM bounded scrubbed log ring (`4096` entries).
    pub logs: RingBufferLogStore,
    /// Allowlisted PromQL proxy with Valkey 5-minute degraded fallback.
    pub prom: PromQlProxy,
    /// Tempo TraceQL waterfall client.
    pub tempo: TempoWaterfallClient,
    /// Alertmanager v2 proxy (authoritatively blocks P0 silences).
    pub alertmanager: AlertmanagerProxy,
    /// Archive directory containing hourly `zstd(19)` `.jsonl.zst` segments (`<= 256 MiB`).
    pub archive_dir: PathBuf,
    tempo_data_dir: PathBuf,
    http: HttpClientPool,
    cache: Arc<dyn CacheStore>,
    db: Option<DbPool>,
    queue: Option<QueuePool>,
    audit: Option<Arc<dyn AuditStore>>,
    auth_gateway: Option<AuthGatewayState>,
    grafana_url: String,
    nats_monitoring_url: String,
    event_worker_url: String,
    ml_service_url: String,
    openbao_addr: String,
    egress_admin_url: String,
    use_live_probes: bool,
    saved_views: Arc<RwLock<Vec<SavedMonitorViewDto>>>,
    bookmarks: Arc<RwLock<Vec<IncidentBookmarkDto>>>,
    local_alerts: Arc<RwLock<Vec<ActiveAlertDto>>>,
}

impl MonitorGatewayState {
    /// Construct a new [`MonitorGatewayState`] configured from [`AppConfig`].
    #[must_use]
    pub fn new(config: &AppConfig, http: HttpClientPool, cache: Arc<dyn CacheStore>) -> Self {
        let mut st = Self::with_endpoints(
            http,
            cache,
            &config.prometheus_url,
            &config.tempo_url,
            &config.alertmanager_url,
            PathBuf::from(&config.tf_log_archive_dir),
        );
        st.tempo_data_dir = PathBuf::from(&config.tf_tempo_data_dir);
        st.grafana_url = config.grafana_url.trim_end_matches('/').to_string();
        st.nats_monitoring_url = config.nats_monitoring_url.trim_end_matches('/').to_string();
        st.event_worker_url = config.event_worker_url.trim_end_matches('/').to_string();
        st.ml_service_url = config.ml_service_url.trim_end_matches('/').to_string();
        st.openbao_addr = config.openbao_addr.trim_end_matches('/').to_string();
        st.egress_admin_url = config.egress_admin_url.trim_end_matches('/').to_string();
        st
    }

    /// Construct a [`MonitorGatewayState`] pointing at explicit mock/live URLs (for tests).
    #[must_use]
    pub fn with_endpoints(
        http: HttpClientPool,
        cache: Arc<dyn CacheStore>,
        prometheus_url: &str,
        tempo_url: &str,
        alertmanager_url: &str,
        archive_dir: PathBuf,
    ) -> Self {
        let now = Utc::now();
        let default_views = vec![SavedMonitorViewDto {
            view_id: Uuid::parse_str("01960000-0000-7000-8000-000000000201")
                .unwrap_or_else(|_| Uuid::now_v7()),
            title: "Errors & Warnings (All Services)".to_string(),
            filter_json: serde_json::json!({ "level": "WARN" }),
            created_at: now,
        }];
        let default_alerts = vec![
            ActiveAlertDto {
                alert_id: "p0-kill-switch".to_string(),
                name: "EmergencyStopSafetyMonitor".to_string(),
                service: "tf-watchdog".to_string(),
                severity: "P0".to_string(),
                state: "active".to_string(),
                summary: "Safety monitor heartbeat active (P0 cannot be silenced).".to_string(),
                silenceable: false,
                starts_at: now,
                silenced_until: None,
                labels: BTreeMap::from([
                    (
                        "alertname".to_string(),
                        "EmergencyStopSafetyMonitor".to_string(),
                    ),
                    ("service".to_string(), "tf-watchdog".to_string()),
                    ("severity".to_string(), "critical".to_string()),
                ]),
            },
            ActiveAlertDto {
                alert_id: "p2-archive-headroom".to_string(),
                name: "MonitoringArchiveNotice".to_string(),
                service: "event-worker".to_string(),
                severity: "P2".to_string(),
                state: "active".to_string(),
                summary: "Routine compressed archive compaction scheduled.".to_string(),
                silenceable: true,
                starts_at: now,
                silenced_until: None,
                labels: BTreeMap::from([
                    (
                        "alertname".to_string(),
                        "MonitoringArchiveNotice".to_string(),
                    ),
                    ("service".to_string(), "event-worker".to_string()),
                    ("severity".to_string(), "warning".to_string()),
                ]),
            },
        ];
        Self {
            logs: RingBufferLogStore::default(),
            prom: PromQlProxy::new(http.clone(), Arc::clone(&cache), prometheus_url),
            tempo: TempoWaterfallClient::new(http.clone(), tempo_url),
            alertmanager: AlertmanagerProxy::new(http.clone(), alertmanager_url),
            archive_dir,
            tempo_data_dir: PathBuf::from("/var/tempo"),
            http,
            cache,
            db: None,
            queue: None,
            audit: None,
            auth_gateway: None,
            grafana_url: "http://grafana:3000".to_string(),
            nats_monitoring_url: "http://nats:8222".to_string(),
            event_worker_url: "http://event-worker:9092".to_string(),
            ml_service_url: "http://ml-service:3001".to_string(),
            openbao_addr: "http://openbao:8200".to_string(),
            egress_admin_url: "http://egress:9901".to_string(),
            use_live_probes: false,
            saved_views: Arc::new(RwLock::new(default_views)),
            bookmarks: Arc::new(RwLock::new(Vec::new())),
            local_alerts: Arc::new(RwLock::new(default_alerts)),
        }
    }

    /// Attach PostgreSQL pool for durable `m0027` saved views, bookmarks, and storage audits.
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(db);
        self
    }

    /// Attach NATS JetStream pool for live `TF_LOGS` stream size queries & cross-service logs.
    #[must_use]
    pub fn with_queue(mut self, queue: QueuePool) -> Self {
        self.queue = Some(queue);
        self
    }

    /// Attach immutable audit logger for operator actions (silence, trim, export, CRUD).
    #[must_use]
    pub fn with_audit(mut self, audit: Arc<dyn AuditStore>) -> Self {
        self.audit = Some(audit);
        self
    }

    /// Attach auth state for WebSocket CSWSH origin validation & session revocation close.
    #[must_use]
    pub fn with_auth(mut self, auth: AuthGatewayState) -> Self {
        self.auth_gateway = Some(auth);
        self
    }

    /// Replace internal log ring with the process-wide [`app_telemetry::LogPoolGuard`] ring.
    #[must_use]
    pub fn with_log_ring(mut self, ring: RingBufferLogStore) -> Self {
        self.logs = ring;
        self
    }

    /// Enable live HTTP dependency probing for `/health`, `/grafana-status`, and `/storage`.
    #[must_use]
    pub fn with_live_probes(mut self, enabled: bool) -> Self {
        self.use_live_probes = enabled;
        self
    }

    /// Hydrate saved views & incident bookmarks from PostgreSQL (`m0027`) on startup.
    pub async fn hydrate_from_db(&self) {
        let Some(db) = &self.db else {
            return;
        };
        let repo = MonitorPgRepository::new(db.clone());
        match repo.list_saved_views().await {
            Ok(rows) if !rows.is_empty() => {
                if let Ok(mut guard) = self.saved_views.write() {
                    *guard = rows
                        .into_iter()
                        .map(|r| SavedMonitorViewDto {
                            view_id: r.view_id,
                            title: r.title,
                            filter_json: r.filter_json,
                            created_at: r.created_at,
                        })
                        .collect();
                }
            }
            Ok(_) => {}
            Err(err) => {
                tracing::warn!(error = %err, "failed to hydrate monitor_saved_views from PostgreSQL");
            }
        }
        match repo.list_bookmarks().await {
            Ok(rows) => {
                if let Ok(mut guard) = self.bookmarks.write() {
                    *guard = rows
                        .into_iter()
                        .map(|r| IncidentBookmarkDto {
                            bookmark_id: r.bookmark_id,
                            kind: r.kind,
                            title: r.title,
                            query_json: r.query_json,
                            note: r.note,
                            created_at: r.created_at,
                        })
                        .collect();
                }
            }
            Err(err) => {
                tracing::warn!(error = %err, "failed to hydrate monitor_incident_bookmarks from PostgreSQL");
            }
        }
    }

    /// Spawn a background NATS Core subscriber fanning remote `tf.logs.>` entries into the
    /// gateway's bounded RAM ring and live WebSocket subscribers.
    #[must_use]
    pub fn spawn_nats_log_subscriber(
        &self,
        queue: QueuePool,
        mut shutdown_rx: watch::Receiver<bool>,
    ) -> tokio::task::JoinHandle<()> {
        let ring = self.logs.clone();
        tokio::spawn(async move {
            let client = queue.client();
            let mut sub = match client.subscribe("tf.logs.>").await {
                Ok(s) => s,
                Err(err) => {
                    tracing::warn!(error = %err, "failed to subscribe to NATS tf.logs.>");
                    return;
                }
            };
            loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    maybe_msg = sub.next() => {
                        let Some(msg) = maybe_msg else { break; };
                        if let Ok(entry) = serde_json::from_slice::<LogEntry>(&msg.payload) {
                            ring.ingest_remote(entry);
                        }
                    }
                }
            }
        })
    }

    /// Snapshot current saved views (for 17-view global search).
    #[must_use]
    pub fn list_saved_views(&self) -> Vec<SavedMonitorViewDto> {
        self.saved_views
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// Snapshot current bookmarks (for 17-view global search).
    #[must_use]
    pub fn list_bookmarks(&self) -> Vec<IncidentBookmarkDto> {
        self.bookmarks.read().map(|g| g.clone()).unwrap_or_default()
    }

    /// Measure live `<= 1.28 GB` storage audit snapshot across all 4 monitoring buckets.
    pub async fn measure_storage_budget(&self) -> StorageBudgetDto {
        let zstd_bytes = StorageCapAuditor::dir_size_bytes(&self.archive_dir);
        if !self.use_live_probes {
            return StorageCapAuditor::evaluate(0, 0, zstd_bytes, 0, Utc::now());
        }
        let prom_fut = self.prom.query_tsdb_storage_bytes();
        let nats_fut = self.measure_nats_tf_logs_bytes();
        let tempo_metric_fut = self.tempo.query_tempo_metrics_bytes();
        let (prom_opt, nats_bytes, tempo_metric_opt) =
            tokio::join!(prom_fut, nats_fut, tempo_metric_fut);

        let disk_tempo_bytes = StorageCapAuditor::dir_size_bytes(&self.tempo_data_dir);
        let tempo_bytes = if disk_tempo_bytes > 0 {
            disk_tempo_bytes
        } else {
            tempo_metric_opt.unwrap_or(0)
        };
        let budget = StorageCapAuditor::evaluate(
            prom_opt.unwrap_or(0),
            nats_bytes,
            zstd_bytes,
            tempo_bytes,
            Utc::now(),
        );
        metrics::gauge!("tf_observability_storage_bytes", "bucket" => "prometheus")
            .set(budget.prometheus_bytes as f64);
        metrics::gauge!("tf_observability_storage_bytes", "bucket" => "nats_tf_logs")
            .set(budget.nats_tf_logs_bytes as f64);
        metrics::gauge!("tf_observability_storage_bytes", "bucket" => "zstd_archive")
            .set(budget.zstd_archive_bytes as f64);
        metrics::gauge!("tf_observability_storage_bytes", "bucket" => "tempo")
            .set(budget.tempo_bytes as f64);
        metrics::gauge!("tf_observability_storage_bytes", "bucket" => "total")
            .set(budget.total_bytes as f64);
        metrics::gauge!("tf_observability_storage_utilization_pct").set(budget.utilization_pct);
        budget
    }

    async fn measure_nats_tf_logs_bytes(&self) -> u64 {
        if let Some(queue) = &self.queue
            && let Some(bytes) = query_tf_logs_stream_bytes(queue).await
        {
            return bytes;
        }
        let url = format!("{}/jsz?streams=true", self.nats_monitoring_url);
        let Ok(resp) = self
            .http
            .client()
            .get(&url)
            .timeout(Duration::from_millis(1_500))
            .send()
            .await
        else {
            return 0;
        };
        let Ok(body) = resp.json::<serde_json::Value>().await else {
            return 0;
        };
        if let Some(accounts) = body.get("account_details").and_then(|v| v.as_array()) {
            for acc in accounts {
                if let Some(streams) = acc.get("stream_detail").and_then(|v| v.as_array()) {
                    for st in streams {
                        if st.get("name").and_then(|v| v.as_str()) == Some("TF_LOGS") {
                            return st
                                .pointer("/state/bytes")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0);
                        }
                    }
                }
            }
        }
        0
    }

    /// Synchronous snapshot helper used in non-async contexts.
    #[must_use]
    pub fn current_storage_budget(&self) -> StorageBudgetDto {
        let zstd_bytes = StorageCapAuditor::dir_size_bytes(&self.archive_dir);
        StorageCapAuditor::evaluate(0, 0, zstd_bytes, 0, Utc::now())
    }

    /// Build a `150 ms` batched log WS frame (`max 200` lines/frame).
    #[must_use]
    pub fn build_ws_batch_frame(
        &self,
        service: Option<&str>,
        level: Option<&str>,
    ) -> MonitorLogBatchFrame {
        let lines = self
            .logs
            .query(service, level, None, None, LOG_WS_MAX_LINES_PER_FRAME);
        MonitorLogBatchFrame {
            batch_interval_ms: LOG_WS_BATCH_INTERVAL_MS,
            max_lines_per_frame: LOG_WS_MAX_LINES_PER_FRAME,
            dropped_total: self.logs.dropped_total(),
            lines,
        }
    }

    async fn probe_http_ok(&self, url: &str, accept_openbao_sealed: bool) -> (bool, u32) {
        let t0 = Instant::now();
        let res = self
            .http
            .client()
            .get(url)
            .timeout(Duration::from_millis(1_500))
            .send()
            .await;
        let ms = u32::try_from(t0.elapsed().as_millis()).unwrap_or(u32::MAX);
        match res {
            Ok(resp) => {
                let code = resp.status().as_u16();
                let ok = resp.status().is_success()
                    || (accept_openbao_sealed
                        && (code == 429 || code == 472 || code == 473 || code == 503));
                (ok, ms)
            }
            Err(_) => (false, ms),
        }
    }

    async fn probe_service_health(&self) -> (Vec<ServiceHealthSummary>, bool) {
        if !self.use_live_probes {
            return (default_service_health(), false);
        }

        let db_fut = async {
            let t0 = Instant::now();
            let ok = match &self.db {
                Some(db) => db.ping().await.is_ok(),
                None => true,
            };
            (
                ok,
                u32::try_from(t0.elapsed().as_millis()).unwrap_or(u32::MAX),
            )
        };
        let cache_fut = async {
            let t0 = Instant::now();
            let ok = self.prom_cache_ping().await;
            (
                ok,
                u32::try_from(t0.elapsed().as_millis()).unwrap_or(u32::MAX),
            )
        };
        let nats_url = format!("{}/healthz", self.nats_monitoring_url);
        let openbao_url = format!("{}/v1/sys/health", self.openbao_addr);
        let worker_url = format!("{}/healthz", self.event_worker_url);
        let ml_url = format!("{}/healthz", self.ml_service_url);
        let egress_url = format!("{}/ready", self.egress_admin_url);
        let grafana_url = format!("{}/api/health", self.grafana_url);
        let nats_fut = self.probe_http_ok(&nats_url, false);
        let openbao_fut = self.probe_http_ok(&openbao_url, true);
        let worker_fut = self.probe_http_ok(&worker_url, false);
        let ml_fut = self.probe_http_ok(&ml_url, false);
        let egress_fut = self.probe_http_ok(&egress_url, false);
        let prom_fut = self.prom.check_ready();
        let tempo_fut = self.tempo.check_ready();
        let am_fut = self.alertmanager.check_ready();
        let grafana_fut = self.probe_http_ok(&grafana_url, false);

        let (
            (db_ok, db_ms),
            (cache_ok, cache_ms),
            (nats_ok, nats_ms),
            (bao_ok, bao_ms),
            (worker_ok, worker_ms),
            (ml_ok, ml_ms),
            (egress_ok, egress_ms),
            (prom_ok, prom_ms),
            (tempo_ok, tempo_ms),
            (am_ok, am_ms),
            (graf_ok, graf_ms),
        ) = tokio::join!(
            db_fut,
            cache_fut,
            nats_fut,
            openbao_fut,
            worker_fut,
            ml_fut,
            egress_fut,
            prom_fut,
            tempo_fut,
            am_fut,
            grafana_fut
        );

        let obs_active = prom_ok || tempo_ok || graf_ok || am_ok;
        let watchdog_alive = tf_shm::ShmKillLatch::open_existing("/tf_kill_watchdog_v1").is_ok();

        let status_for = |ok: bool| if ok { "HEALTHY" } else { "OFFLINE" };
        let obs_status_for = |ok: bool| {
            if ok {
                "HEALTHY"
            } else if obs_active {
                "DEGRADED"
            } else {
                "PAUSED"
            }
        };

        let services = vec![
            ServiceHealthSummary {
                service: "api-gateway".to_string(),
                status: "HEALTHY".to_string(),
                latency_ms: 1,
                display_name: "API Gateway".to_string(),
                tier: "core".to_string(),
                detail: "HTTP & live stream active".to_string(),
            },
            ServiceHealthSummary {
                service: "event-worker".to_string(),
                status: status_for(worker_ok).to_string(),
                latency_ms: worker_ms,
                display_name: "Daily Jobs & Archiver".to_string(),
                tier: "core".to_string(),
                detail: if worker_ok {
                    "Task runner & log trimmer healthy"
                } else {
                    "Unreachable"
                }
                .to_string(),
            },
            ServiceHealthSummary {
                service: "ml-service".to_string(),
                status: status_for(ml_ok).to_string(),
                latency_ms: ml_ms,
                display_name: "AI Scoring Service".to_string(),
                tier: "core".to_string(),
                detail: if ml_ok {
                    "Model runtime ready"
                } else {
                    "Unreachable"
                }
                .to_string(),
            },
            ServiceHealthSummary {
                service: "openbao".to_string(),
                status: status_for(bao_ok).to_string(),
                latency_ms: bao_ms,
                display_name: "Secret Vault".to_string(),
                tier: "core".to_string(),
                detail: if bao_ok {
                    "Vault responding"
                } else {
                    "Vault unreachable"
                }
                .to_string(),
            },
            ServiceHealthSummary {
                service: "postgres".to_string(),
                status: status_for(db_ok).to_string(),
                latency_ms: db_ms,
                display_name: "Database".to_string(),
                tier: "infra".to_string(),
                detail: if db_ok {
                    "Primary ledger reachable"
                } else {
                    "Database unreachable"
                }
                .to_string(),
            },
            ServiceHealthSummary {
                service: "cache".to_string(),
                status: status_for(cache_ok).to_string(),
                latency_ms: cache_ms,
                display_name: "Fast Cache".to_string(),
                tier: "infra".to_string(),
                detail: if cache_ok {
                    "5-minute chart cache online"
                } else {
                    "Cache unreachable"
                }
                .to_string(),
            },
            ServiceHealthSummary {
                service: "event-bus".to_string(),
                status: status_for(nats_ok).to_string(),
                latency_ms: nats_ms,
                display_name: "Event Bus".to_string(),
                tier: "infra".to_string(),
                detail: if nats_ok {
                    "Live log stream healthy"
                } else {
                    "Event bus unreachable"
                }
                .to_string(),
            },
            ServiceHealthSummary {
                service: "egress".to_string(),
                status: if egress_ok { "IP OK" } else { "OFFLINE" }.to_string(),
                latency_ms: egress_ms,
                display_name: "Static IP Proxy".to_string(),
                tier: "infra".to_string(),
                detail: if egress_ok {
                    "Outbound allowlist active"
                } else {
                    "Proxy unreachable"
                }
                .to_string(),
            },
            ServiceHealthSummary {
                service: "watchdog".to_string(),
                status: if watchdog_alive { "ARMED" } else { "STANDBY" }.to_string(),
                latency_ms: 0,
                display_name: "Emergency Watchdog".to_string(),
                tier: "trading".to_string(),
                detail: if watchdog_alive {
                    "Hardware stop monitor armed"
                } else {
                    "Native daemon not started"
                }
                .to_string(),
            },
            ServiceHealthSummary {
                service: "trading-engine".to_string(),
                status: if watchdog_alive { "HEALTHY" } else { "STANDBY" }.to_string(),
                latency_ms: 0,
                display_name: "Trading Engine".to_string(),
                tier: "trading".to_string(),
                detail: if watchdog_alive {
                    "Deterministic kernel heartbeat active"
                } else {
                    "Container-only mode (standby)"
                }
                .to_string(),
            },
            ServiceHealthSummary {
                service: "prometheus".to_string(),
                status: obs_status_for(prom_ok).to_string(),
                latency_ms: prom_ms,
                display_name: "Metrics Store".to_string(),
                tier: "observability".to_string(),
                detail: if prom_ok {
                    "14-day rolling cap active"
                } else {
                    "Optional monitoring profile stopped"
                }
                .to_string(),
            },
            ServiceHealthSummary {
                service: "tempo".to_string(),
                status: obs_status_for(tempo_ok).to_string(),
                latency_ms: tempo_ms,
                display_name: "Order Trace Store".to_string(),
                tier: "observability".to_string(),
                detail: if tempo_ok {
                    "7-day rolling trace cap active"
                } else {
                    "Optional monitoring profile stopped"
                }
                .to_string(),
            },
            ServiceHealthSummary {
                service: "grafana".to_string(),
                status: obs_status_for(graf_ok).to_string(),
                latency_ms: graf_ms,
                display_name: "Grafana Dashboards".to_string(),
                tier: "observability".to_string(),
                detail: if graf_ok {
                    "Single sign-on ready"
                } else {
                    "Optional monitoring profile stopped"
                }
                .to_string(),
            },
            ServiceHealthSummary {
                service: "alertmanager".to_string(),
                status: obs_status_for(am_ok).to_string(),
                latency_ms: am_ms,
                display_name: "Alert Router".to_string(),
                tier: "observability".to_string(),
                detail: if am_ok {
                    "Safety routing active"
                } else {
                    "Optional monitoring profile stopped"
                }
                .to_string(),
            },
        ];
        (services, obs_active)
    }

    async fn prom_cache_ping(&self) -> bool {
        self.cache.ping().await.is_ok()
    }

    async fn record_audit(
        &self,
        actor: &str,
        action: &str,
        entity_id: &str,
        payload: serde_json::Value,
    ) {
        if let Some(audit) = &self.audit {
            let _ = audit
                .append_audit(NewAuditEntry {
                    actor: actor.to_string(),
                    action: action.to_string(),
                    entity_type: "monitor".to_string(),
                    entity_id: entity_id.to_string(),
                    payload,
                })
                .await;
        }
    }

    fn effective_local_alerts(&self, storage: &StorageBudgetDto) -> Vec<ActiveAlertDto> {
        let now = Utc::now();
        let mut out: Vec<ActiveAlertDto> = self
            .local_alerts
            .read()
            .map(|g| {
                g.iter()
                    .cloned()
                    .map(|mut a| {
                        if let Some(until) = a.silenced_until
                            && until <= now
                        {
                            a.silenced_until = None;
                            a.state = "active".to_string();
                        }
                        a
                    })
                    .collect()
            })
            .unwrap_or_default();

        if storage.utilization_pct > 98.0 {
            out.push(ActiveAlertDto {
                alert_id: "p0-storage-critical".to_string(),
                name: "ObservabilityStorageCritical".to_string(),
                service: "event-worker".to_string(),
                severity: "P0".to_string(),
                state: "active".to_string(),
                summary: format!(
                    "Monitoring storage critically high ({:.1}% > 98% of 1.28 GB cap).",
                    storage.utilization_pct
                ),
                silenceable: false,
                starts_at: now,
                silenced_until: None,
                labels: BTreeMap::from([(
                    "alertname".to_string(),
                    "ObservabilityStorageCritical".to_string(),
                )]),
            });
        } else if storage.auto_trim_recommended {
            out.push(ActiveAlertDto {
                alert_id: "p2-storage-near-cap".to_string(),
                name: "ObservabilityStorageNearCap".to_string(),
                service: "event-worker".to_string(),
                severity: "P2".to_string(),
                state: "active".to_string(),
                summary: format!(
                    "Monitoring storage reached {:.1}% of 1.28 GB cap; Trim Now recommended.",
                    storage.utilization_pct
                ),
                silenceable: true,
                starts_at: now,
                silenced_until: None,
                labels: BTreeMap::from([(
                    "alertname".to_string(),
                    "ObservabilityStorageNearCap".to_string(),
                )]),
            });
        }
        out
    }
}

/// Mount all 14 `/api/v1/monitor/*` REST endpoints + `WS /ws/v1/monitor/logs`.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    MonitorGatewayState: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(monitor_health))
        .routes(routes!(monitor_logs))
        .routes(routes!(monitor_logs_ws))
        .routes(routes!(monitor_metrics_query_range))
        .routes(routes!(monitor_traces_search))
        .routes(routes!(monitor_trace_waterfall))
        .routes(routes!(monitor_alerts_list))
        .routes(routes!(monitor_alert_silence))
        .routes(routes!(monitor_storage_audit))
        .routes(routes!(monitor_storage_trim))
        .routes(routes!(monitor_grafana_status))
        .routes(routes!(
            monitor_saved_views_list,
            monitor_saved_views_create
        ))
        .routes(routes!(monitor_saved_views_delete))
        .routes(routes!(monitor_bookmarks_list, monitor_bookmarks_create))
        .routes(routes!(monitor_bookmarks_delete))
        .routes(routes!(monitor_export_bundle))
}

fn require_interactive_operator(
    op: &Option<Extension<AuthenticatedOperator>>,
    principal: &Option<Extension<AuthPrincipal>>,
) -> Result<String, Response> {
    if let Some(Extension(auth_op)) = op {
        if !auth_op.is_interactive_session {
            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                "ERR_READ_ONLY_KEY",
                "Read-only API keys cannot perform monitoring write actions.",
                None,
            )
            .into_response());
        }
        return Ok(auth_op.username.clone());
    }
    if let Some(Extension(p)) = principal {
        if p.method == "scoped_api_key" {
            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                "ERR_READ_ONLY_KEY",
                "Read-only API keys cannot perform monitoring write actions.",
                None,
            )
            .into_response());
        }
        return Ok(p.subject.clone());
    }
    Err(ErrorBody::new(
        StatusCode::UNAUTHORIZED,
        "ERR_UNAUTHORIZED",
        "Interactive operator authentication required.",
        None,
    )
    .into_response())
}

fn parse_since_param(raw: &str) -> Result<DateTime<Utc>, String> {
    let trimmed = raw.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Ok(dt.with_timezone(&Utc));
    }
    let now = Utc::now();
    let delta = match trimmed {
        "15m" => ChronoDuration::minutes(15),
        "1h" => ChronoDuration::hours(1),
        "6h" => ChronoDuration::hours(6),
        "24h" => ChronoDuration::hours(24),
        "7d" => ChronoDuration::days(7),
        "14d" => ChronoDuration::days(14),
        other => {
            return Err(format!(
                "invalid since value '{other}'; expected RFC3339 or one of 15m, 1h, 6h, 24h, 7d, 14d"
            ));
        }
    };
    Ok(now - delta)
}

fn default_service_health() -> Vec<ServiceHealthSummary> {
    vec![
        ServiceHealthSummary {
            service: "api-gateway".to_string(),
            status: "HEALTHY".to_string(),
            latency_ms: 4,
            display_name: "API Gateway".to_string(),
            tier: "core".to_string(),
            detail: "HTTP & live stream active".to_string(),
        },
        ServiceHealthSummary {
            service: "event-worker".to_string(),
            status: "HEALTHY".to_string(),
            latency_ms: 6,
            display_name: "Daily Jobs & Archiver".to_string(),
            tier: "core".to_string(),
            detail: "Log archiver nominal".to_string(),
        },
        ServiceHealthSummary {
            service: "ml-service".to_string(),
            status: "HEALTHY".to_string(),
            latency_ms: 11,
            display_name: "AI Scoring Service".to_string(),
            tier: "core".to_string(),
            detail: "Model runtime ready".to_string(),
        },
        ServiceHealthSummary {
            service: "market-ingestor".to_string(),
            status: "HEALTHY".to_string(),
            latency_ms: 2,
            display_name: "Market Feed Hub".to_string(),
            tier: "trading".to_string(),
            detail: "4-lane feed active".to_string(),
        },
        ServiceHealthSummary {
            service: "trading-engine".to_string(),
            status: "HEALTHY".to_string(),
            latency_ms: 1,
            display_name: "Trading Engine".to_string(),
            tier: "trading".to_string(),
            detail: "Deterministic kernel".to_string(),
        },
        ServiceHealthSummary {
            service: "watchdog".to_string(),
            status: "ARMED".to_string(),
            latency_ms: 1,
            display_name: "Emergency Watchdog".to_string(),
            tier: "trading".to_string(),
            detail: "Heartbeat active".to_string(),
        },
        ServiceHealthSummary {
            service: "postgres".to_string(),
            status: "HEALTHY".to_string(),
            latency_ms: 3,
            display_name: "Database".to_string(),
            tier: "infra".to_string(),
            detail: "Primary ledger online".to_string(),
        },
        ServiceHealthSummary {
            service: "cache".to_string(),
            status: "HEALTHY".to_string(),
            latency_ms: 1,
            display_name: "Fast Cache".to_string(),
            tier: "infra".to_string(),
            detail: "5-minute chart cache online".to_string(),
        },
        ServiceHealthSummary {
            service: "event-bus".to_string(),
            status: "HEALTHY".to_string(),
            latency_ms: 1,
            display_name: "Event Bus".to_string(),
            tier: "infra".to_string(),
            detail: "Live stream healthy".to_string(),
        },
        ServiceHealthSummary {
            service: "openbao".to_string(),
            status: "HEALTHY".to_string(),
            latency_ms: 5,
            display_name: "Secret Vault".to_string(),
            tier: "core".to_string(),
            detail: "Vault responding".to_string(),
        },
    ]
}

/// `GET /api/v1/monitor/health`
#[utoipa::path(
    get,
    path = "/api/v1/monitor/health",
    tag = "Monitor",
    responses((status = 200, description = "Service health matrix across all TrueFill processes", body = MonitorHealthResponseDto))
)]
pub async fn monitor_health(State(state): State<MonitorGatewayState>) -> Response {
    let ((services, obs_profile_active), storage) =
        tokio::join!(state.probe_service_health(), state.measure_storage_budget());
    let (errors_1h, warnings_1h) = state
        .logs
        .error_and_warn_counts_since(Utc::now() - ChronoDuration::hours(1));

    let core_svcs: Vec<&ServiceHealthSummary> = services
        .iter()
        .filter(|s| s.tier == "core" || s.tier == "infra")
        .collect();
    let total_core_count = core_svcs.len();
    let healthy_count = core_svcs
        .iter()
        .filter(|s| matches!(s.status.as_str(), "HEALTHY" | "ARMED" | "IP OK"))
        .count();
    let status = if healthy_count == total_core_count && storage.within_cap {
        "healthy"
    } else {
        "degraded"
    };

    let order_p99_us = state
        .prom
        .query_range(PromQueryId::OrderLatencyP99, MetricWindow::M15, Utc::now())
        .await
        .ok()
        .and_then(|r| r.points.last().map(|p| (p.value.max(0.0) * 1_000.0) as u64))
        .unwrap_or(0);

    Json(MonitorHealthResponseDto {
        status: status.to_string(),
        services,
        healthy_count,
        total_core_count,
        errors_1h,
        warnings_1h,
        order_p99_us,
        dropped_logs_total: state.logs.dropped_total(),
        obs_profile_active,
        storage_within_cap: storage.within_cap,
        as_of: Utc::now(),
    })
    .into_response()
}

/// `GET /api/v1/monitor/logs`
#[utoipa::path(
    get,
    path = "/api/v1/monitor/logs",
    tag = "Monitor",
    params(MonitorLogsQuery),
    responses(
        (status = 200, description = "Scrubbed structured logs from RAM ring & rolling archive"),
        (status = 400, description = "Invalid since parameter")
    )
)]
pub async fn monitor_logs(
    State(state): State<MonitorGatewayState>,
    Query(q): Query<MonitorLogsQuery>,
) -> Response {
    let limit = q.limit.unwrap_or(200).clamp(1, 500);
    let since = match q.since.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(raw) => match parse_since_param(raw) {
            Ok(dt) => Some(dt),
            Err(msg) => {
                return ErrorBody::new(StatusCode::BAD_REQUEST, "ERR_INVALID_SINCE", msg, None)
                    .into_response();
            }
        },
        None => None,
    };

    let mut entries = state.logs.query_filtered(
        q.service.as_deref(),
        q.level.as_deref(),
        q.trace_id.as_deref(),
        q.q.as_deref(),
        since,
        limit,
    );

    if entries.len() < limit && state.archive_dir.exists() {
        let dir = state.archive_dir.clone();
        let svc = q.service.clone();
        let lvl = q.level.clone();
        let tid = q.trace_id.clone();
        let query = q.q.clone();
        let needed = limit;
        if let Ok(archived) = tokio::task::spawn_blocking(move || {
            query_archive_logs(
                &dir,
                svc.as_deref(),
                lvl.as_deref(),
                tid.as_deref(),
                query.as_deref(),
                since,
                needed,
            )
        })
        .await
        {
            for item in archived {
                let dup = entries
                    .iter()
                    .any(|e| e.service == item.service && e.seq == item.seq && e.ts == item.ts);
                if !dup {
                    entries.push(item);
                }
                if entries.len() >= limit {
                    break;
                }
            }
            entries.sort_by(|a, b| b.ts.cmp(&a.ts).then_with(|| b.seq.cmp(&a.seq)));
            entries.truncate(limit);
        }
    }

    Json(serde_json::json!({
        "entries": entries,
        "dropped_total": state.logs.dropped_total(),
        "limit": limit,
        "since": since,
    }))
    .into_response()
}

/// `GET /ws/v1/monitor/logs` (real `150 ms` batched WebSocket upgrade with CSWSH guard &
/// session revocation close; falls back to JSON snapshot frame on plain HTTP GET)
#[utoipa::path(
    get,
    path = "/ws/v1/monitor/logs",
    tag = "Monitor",
    params(MonitorLogsQuery),
    responses((status = 200, description = "150ms batched scrubbed log stream frame (max 200 lines/frame)", body = MonitorLogBatchFrame))
)]
pub async fn monitor_logs_ws(
    State(state): State<MonitorGatewayState>,
    ext_op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
    Query(q): Query<MonitorLogsQuery>,
    ws: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
) -> Response {
    let Ok(ws_upgrade) = ws else {
        return Json(state.build_ws_batch_frame(q.service.as_deref(), q.level.as_deref()))
            .into_response();
    };

    if let Some(auth) = &state.auth_gateway
        && !auth.verify_ws_origin(&headers)
    {
        return ErrorBody::new(
            StatusCode::FORBIDDEN,
            "ERR_CSWSH_ORIGIN",
            "Cross-origin WebSocket upgrade rejected.",
            None,
        )
        .into_response();
    }
    if let Some(Extension(op)) = &ext_op
        && op.is_locked
    {
        return ErrorBody::new(
            StatusCode::LOCKED,
            "ERR_SESSION_LOCKED",
            "Session is idle-locked; unlock before streaming live logs.",
            None,
        )
        .into_response();
    }

    let session_id = ext_op.as_ref().and_then(|e| e.0.session_id);
    let family_id = ext_op.as_ref().and_then(|e| e.0.family_id);
    ws_upgrade
        .on_upgrade(move |socket| serve_monitor_logs_ws(state, socket, q, session_id, family_id))
}

async fn serve_monitor_logs_ws(
    state: MonitorGatewayState,
    mut socket: WebSocket,
    q: MonitorLogsQuery,
    session_id: Option<Uuid>,
    family_id: Option<Uuid>,
) {
    let q_lc =
        q.q.as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_ascii_lowercase);

    // Emit initial snapshot frame from RAM ring so newly opened tabs populate immediately.
    let initial = MonitorLogBatchFrame {
        batch_interval_ms: LOG_WS_BATCH_INTERVAL_MS,
        max_lines_per_frame: LOG_WS_MAX_LINES_PER_FRAME,
        dropped_total: state.logs.dropped_total(),
        lines: state.logs.query_filtered(
            q.service.as_deref(),
            q.level.as_deref(),
            q.trace_id.as_deref(),
            q.q.as_deref(),
            None,
            LOG_WS_MAX_LINES_PER_FRAME,
        ),
    };
    if let Ok(text) = serde_json::to_string(&initial)
        && socket.send(Message::Text(text.into())).await.is_err()
    {
        return;
    }

    let mut log_rx = state.logs.subscribe();
    let mut auth_rx = state
        .auth_gateway
        .as_ref()
        .map(|a| a.subscribe_session_events());
    let mut batch: Vec<LogEntry> = Vec::with_capacity(LOG_WS_MAX_LINES_PER_FRAME);
    let mut flush_tick = tokio::time::interval(Duration::from_millis(LOG_WS_BATCH_INTERVAL_MS));
    flush_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut ping_tick = tokio::time::interval(Duration::from_secs(15));
    ping_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            ev_res = async {
                match &mut auth_rx {
                    Some(rx) => rx.recv().await,
                    None => std::future::pending().await,
                }
            } => {
                if let Ok(ev) = ev_res {
                    let revoked_self = match ev.event_type.as_str() {
                        "SESSION_REVOKED" => session_id.is_some() && ev.session_id == session_id,
                        "FAMILY_REVOKED" => family_id.is_some() && ev.family_id == family_id,
                        "SESSIONS_REVOKED_OTHERS" => session_id.is_some() && ev.session_id != session_id,
                        _ => false,
                    };
                    if revoked_self {
                        let _ = socket.send(Message::Close(None)).await;
                        break;
                    }
                }
            }
            maybe_entry = log_rx.recv() => {
                match maybe_entry {
                    Ok(entry) => {
                        if app_telemetry::log_archive::matches_log_filter(
                            &entry,
                            q.service.as_deref(),
                            q.level.as_deref(),
                            q.trace_id.as_deref(),
                            q_lc.as_deref(),
                            None,
                        ) {
                            if batch.len() >= LOG_WS_MAX_LINES_PER_FRAME {
                                batch.remove(0);
                            }
                            batch.push(entry);
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
            _ = flush_tick.tick() => {
                if !batch.is_empty() {
                    let frame = MonitorLogBatchFrame {
                        batch_interval_ms: LOG_WS_BATCH_INTERVAL_MS,
                        max_lines_per_frame: LOG_WS_MAX_LINES_PER_FRAME,
                        dropped_total: state.logs.dropped_total(),
                        lines: std::mem::take(&mut batch),
                    };
                    if let Ok(text) = serde_json::to_string(&frame)
                        && socket.send(Message::Text(text.into())).await.is_err()
                    {
                        break;
                    }
                }
            }
            _ = ping_tick.tick() => {
                if socket.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
            }
            maybe_client = socket.recv() => {
                match maybe_client {
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }
}

/// `GET /api/v1/monitor/metrics/query_range`
#[utoipa::path(
    get,
    path = "/api/v1/monitor/metrics/query_range",
    tag = "Monitor",
    params(MetricsRangeQuery),
    responses(
        (status = 200, description = "Downsampled allowlisted metric range (<= 180 points, Valkey fallback)"),
        (status = 400, description = "Unsupported query_id or window")
    )
)]
pub async fn monitor_metrics_query_range(
    State(state): State<MonitorGatewayState>,
    Query(q): Query<MetricsRangeQuery>,
) -> Response {
    let qid_raw = q.query_id.as_deref().unwrap_or("order_latency_p95");
    let win_raw = q.window.as_deref().unwrap_or("1h");
    let query_id = match PromQueryId::parse_strict(qid_raw) {
        Ok(id) => id,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "ERR_INVALID_QUERY_ID",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    let window = match MetricWindow::parse_strict(win_raw) {
        Ok(w) => w,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "ERR_INVALID_WINDOW",
                e.to_string(),
                None,
            )
            .into_response();
        }
    };
    match state.prom.query_range(query_id, window, Utc::now()).await {
        Ok(resp) => Json(resp).into_response(),
        Err(e) => ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_PROM_QUERY",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `GET /api/v1/monitor/traces`
#[utoipa::path(
    get,
    path = "/api/v1/monitor/traces",
    tag = "Monitor",
    params(TraceSearchQuery),
    responses((status = 200, description = "Recent Tempo TraceQL traces (degraded empty when obs off)"))
)]
pub async fn monitor_traces_search(
    State(state): State<MonitorGatewayState>,
    Query(q): Query<TraceSearchQuery>,
) -> Response {
    let (traces, degraded) = state
        .tempo
        .search_traces(
            q.service.as_deref(),
            q.min_duration_ms,
            q.limit.unwrap_or(20),
        )
        .await;
    Json(serde_json::json!({ "traces": traces, "degraded": degraded })).into_response()
}

/// `GET /api/v1/monitor/traces/{trace_id}`
#[utoipa::path(
    get,
    path = "/api/v1/monitor/traces/{trace_id}",
    tag = "Monitor",
    params(("trace_id" = String, Path, description = "Distributed trace ID")),
    responses(
        (status = 200, description = "Normalized clamped & scrubbed span waterfall"),
        (status = 400, description = "Invalid trace_id")
    )
)]
pub async fn monitor_trace_waterfall(
    State(state): State<MonitorGatewayState>,
    Path(trace_id): Path<String>,
) -> Response {
    if let Err(err) = validate_trace_id(&trace_id) {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_INVALID_TRACE_ID",
            err.to_string(),
            None,
        )
        .into_response();
    }
    match state.tempo.get_trace_waterfall_checked(&trace_id).await {
        Ok(wf) => Json(wf).into_response(),
        Err(err) => ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_INVALID_TRACE_ID",
            err.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `GET /api/v1/monitor/alerts`
#[utoipa::path(
    get,
    path = "/api/v1/monitor/alerts",
    tag = "Monitor",
    responses((status = 200, description = "Active Alertmanager & safety alerts"))
)]
pub async fn monitor_alerts_list(State(state): State<MonitorGatewayState>) -> Response {
    let ((remote, degraded), storage) = tokio::join!(
        state.alertmanager.list_alerts(),
        state.measure_storage_budget()
    );
    let alerts = if !degraded {
        let mut combined = remote;
        if storage.utilization_pct > 98.0
            && !combined
                .iter()
                .any(|a| a.name == "ObservabilityStorageCritical")
        {
            combined.push(ActiveAlertDto {
                alert_id: "p0-storage-critical".to_string(),
                name: "ObservabilityStorageCritical".to_string(),
                service: "event-worker".to_string(),
                severity: "P0".to_string(),
                state: "active".to_string(),
                summary: format!(
                    "Monitoring storage critically high ({:.1}% > 98% of 1.28 GB cap).",
                    storage.utilization_pct
                ),
                silenceable: false,
                starts_at: Utc::now(),
                silenced_until: None,
                labels: BTreeMap::from([(
                    "alertname".to_string(),
                    "ObservabilityStorageCritical".to_string(),
                )]),
            });
        }
        combined
    } else {
        state.effective_local_alerts(&storage)
    };
    Json(serde_json::json!({ "alerts": alerts, "degraded": degraded })).into_response()
}

/// `POST /api/v1/monitor/alerts/{id}/silence` (authoritatively blocks `P0` with `403 P0_ALERT_CANNOT_BE_SILENCED`)
#[utoipa::path(
    post,
    path = "/api/v1/monitor/alerts/{id}/silence",
    tag = "Monitor",
    params(("id" = String, Path, description = "Alert identifier")),
    request_body = SilenceAlertRequest,
    responses(
        (status = 200, description = "Non-P0 alert silenced"),
        (status = 400, description = "Invalid duration or comment"),
        (status = 403, description = "P0 alert cannot be silenced or read-only API key")
    )
)]
pub async fn monitor_alert_silence(
    State(state): State<MonitorGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    principal: Option<Extension<AuthPrincipal>>,
    Path(id): Path<String>,
    Json(req): Json<SilenceAlertRequest>,
) -> Response {
    let actor = match require_interactive_operator(&op, &principal) {
        Ok(u) => u,
        Err(r) => return r,
    };
    if req.comment.len() > MAX_SILENCE_COMMENT_CHARS {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_SILENCE_VALIDATION",
            format!("Comment must be <= {MAX_SILENCE_COMMENT_CHARS} characters."),
            None,
        )
        .into_response();
    }

    // Authoritative server-side lookup so clients CANNOT spoof severity="P2" for a P0 alert.
    let (remote, am_degraded) = state.alertmanager.list_alerts().await;
    let storage = state.measure_storage_budget().await;
    let local = state.effective_local_alerts(&storage);
    let matched_remote = remote.iter().find(|a| a.alert_id == id || a.name == id);
    let matched_local = local.iter().find(|a| a.alert_id == id || a.name == id);
    let authoritative = matched_remote.or(matched_local);

    if is_non_silenceable_p0(&id, "", &req.severity)
        || authoritative.is_some_and(|a| {
            !a.silenceable || is_non_silenceable_p0(&a.alert_id, &a.name, &a.severity)
        })
    {
        return ErrorBody::new(
            StatusCode::FORBIDDEN,
            ERR_P0_CANNOT_BE_SILENCED,
            "P0/critical safety alerts cannot be silenced.",
            None,
        )
        .into_response();
    }

    if !am_degraded {
        match state
            .alertmanager
            .silence_alert_verified(
                &id,
                &req.severity,
                matched_remote,
                req.duration_mins,
                &req.comment,
                &actor,
            )
            .await
        {
            Ok(created) => {
                state
                    .record_audit(
                        &actor,
                        "monitor.alert_silenced",
                        &id,
                        serde_json::json!({
                            "duration_mins": req.duration_mins,
                            "silence_id": created.silence_id,
                        }),
                    )
                    .await;
                return Json(created).into_response();
            }
            Err(AppError::Forbidden(m)) => {
                return ErrorBody::new(StatusCode::FORBIDDEN, ERR_P0_CANNOT_BE_SILENCED, m, None)
                    .into_response();
            }
            Err(AppError::Validation(m)) => {
                return ErrorBody::new(StatusCode::BAD_REQUEST, "ERR_SILENCE_VALIDATION", m, None)
                    .into_response();
            }
            Err(e) => {
                return ErrorBody::new(StatusCode::BAD_GATEWAY, "ERR_SILENCE", e.to_string(), None)
                    .into_response();
            }
        }
    }

    if req.duration_mins == 0 || req.duration_mins > 240 {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_SILENCE_VALIDATION",
            "Silence duration must be between 1 and 240 minutes.",
            None,
        )
        .into_response();
    }
    let until = Utc::now() + ChronoDuration::minutes(i64::from(req.duration_mins));
    if let Ok(mut guard) = state.local_alerts.write() {
        for a in guard.iter_mut() {
            if a.alert_id == id || a.name == id {
                a.state = "suppressed".to_string();
                a.silenced_until = Some(until);
            }
        }
    }
    let silence_id = format!("local-sil-{}", Uuid::now_v7());
    state
        .record_audit(
            &actor,
            "monitor.alert_silenced_local",
            &id,
            serde_json::json!({
                "duration_mins": req.duration_mins,
                "silenced_until": until,
            }),
        )
        .await;
    Json(serde_json::json!({
        "silence_id": silence_id,
        "alert_id": id,
        "duration_mins": req.duration_mins,
        "silenced_until": until,
        "degraded_local": true,
    }))
    .into_response()
}

/// `GET /api/v1/monitor/storage`
#[utoipa::path(
    get,
    path = "/api/v1/monitor/storage",
    tag = "Monitor",
    responses((status = 200, description = "Permanent <= 1.28 GB observability storage audit"))
)]
pub async fn monitor_storage_audit(State(state): State<MonitorGatewayState>) -> Response {
    Json(state.measure_storage_budget().await).into_response()
}

/// `POST /api/v1/monitor/storage/trim` (idempotent Zstd-19 auto-trim for `17.7`)
#[utoipa::path(
    post,
    path = "/api/v1/monitor/storage/trim",
    tag = "Monitor",
    responses(
        (status = 200, description = "Idempotent rolling archive trim completed"),
        (status = 403, description = "Read-only API key rejected")
    )
)]
pub async fn monitor_storage_trim(
    State(state): State<MonitorGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    principal: Option<Extension<AuthPrincipal>>,
) -> Response {
    let actor = match require_interactive_operator(&op, &principal) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let current = state.measure_storage_budget().await;
    let target_bytes = if current.auto_trim_recommended {
        ARCHIVE_AUTO_TRIM_TARGET_BYTES
    } else {
        ARCHIVE_MAX_BYTES
    };
    let report = match trim_log_archive_dir(
        &state.archive_dir,
        target_bytes,
        ARCHIVE_MAX_AGE_DAYS,
        current.prometheus_bytes,
        current.nats_tf_logs_bytes,
        current.tempo_bytes,
    ) {
        Ok(r) => r,
        Err(err) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_ARCHIVE_TRIM",
                err.to_string(),
                None,
            )
            .into_response();
        }
    };

    if let Some(db) = &state.db {
        let repo = MonitorPgRepository::new(db.clone());
        let _ = repo.insert_storage_audit(&report.storage_audit).await;
    }
    state
        .record_audit(
            &actor,
            "monitor.storage_trimmed",
            "log-archive",
            serde_json::json!({
                "files_pruned": report.files_pruned,
                "bytes_freed": report.bytes_freed,
                "target_bytes": target_bytes,
            }),
        )
        .await;

    Json(serde_json::json!({
        "trimmed": true,
        "files_pruned": report.files_pruned,
        "bytes_freed": report.bytes_freed,
        "storage": report.storage_audit,
        "cap_bytes": OBSERVABILITY_STORAGE_CAP_BYTES,
    }))
    .into_response()
}

/// `GET /api/v1/monitor/grafana-status`
#[utoipa::path(
    get,
    path = "/api/v1/monitor/grafana-status",
    tag = "Monitor",
    responses((status = 200, description = "Grafana SSO health and deep-link metadata for 17.7", body = MonitorGrafanaStatusDto))
)]
pub async fn monitor_grafana_status(State(state): State<MonitorGatewayState>) -> Response {
    let (reachable, version) = if state.use_live_probes {
        let url = format!("{}/api/health", state.grafana_url);
        match state
            .http
            .client()
            .get(&url)
            .timeout(Duration::from_millis(1_500))
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                let ver = resp.json::<serde_json::Value>().await.ok().and_then(|v| {
                    v.get("version")
                        .and_then(|s| s.as_str())
                        .map(ToString::to_string)
                });
                (true, ver)
            }
            _ => (false, None),
        }
    } else {
        (true, None)
    };

    let status_note = if reachable {
        "Signed-in operator session forwarded automatically via zero-trust proxy.".to_string()
    } else {
        "Optional dashboard container is currently stopped. Start the monitoring profile to open Grafana.".to_string()
    };

    Json(MonitorGrafanaStatusDto {
        reachable,
        sso_enabled: true,
        auth_proxy_header: "X-TrueFill-Operator".to_string(),
        deep_link_url: "/grafana/".to_string(),
        sign_up_disabled: true,
        anonymous_disabled: true,
        caddy_forward_auth: true,
        version,
        status_note,
        as_of: Utc::now(),
    })
    .into_response()
}

/// `GET /api/v1/monitor/saved-views`
#[utoipa::path(
    get,
    path = "/api/v1/monitor/saved-views",
    tag = "Monitor",
    responses((status = 200, description = "Operator saved monitoring filter views"))
)]
pub async fn monitor_saved_views_list(State(state): State<MonitorGatewayState>) -> Response {
    Json(serde_json::json!({ "views": state.list_saved_views() })).into_response()
}

/// `POST /api/v1/monitor/saved-views`
#[utoipa::path(
    post,
    path = "/api/v1/monitor/saved-views",
    tag = "Monitor",
    request_body = CreateSavedViewRequest,
    responses(
        (status = 201, description = "Saved view created", body = SavedMonitorViewDto),
        (status = 400, description = "Invalid title or filter JSON too large"),
        (status = 403, description = "Read-only API key rejected")
    )
)]
pub async fn monitor_saved_views_create(
    State(state): State<MonitorGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    principal: Option<Extension<AuthPrincipal>>,
    Json(req): Json<CreateSavedViewRequest>,
) -> Response {
    let actor = match require_interactive_operator(&op, &principal) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let title = req.title.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_INVALID_TITLE",
            "Title must be 1..=120 characters.",
            None,
        )
        .into_response();
    }
    let json_size = serde_json::to_vec(&req.filter_json).map_or(usize::MAX, |v| v.len());
    if json_size > MAX_METADATA_JSON_BYTES {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_FILTER_TOO_LARGE",
            "Saved filter payload must be <= 16 KiB.",
            None,
        )
        .into_response();
    }
    let view = SavedMonitorViewDto {
        view_id: Uuid::now_v7(),
        title: title.to_string(),
        filter_json: req.filter_json,
        created_at: Utc::now(),
    };
    if let Some(db) = &state.db {
        let repo = MonitorPgRepository::new(db.clone());
        if let Err(err) = repo
            .insert_saved_view(&SavedMonitorViewRecord {
                view_id: view.view_id,
                title: view.title.clone(),
                filter_json: view.filter_json.clone(),
                created_at: view.created_at,
            })
            .await
        {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_DB_WRITE",
                err.to_string(),
                None,
            )
            .into_response();
        }
    }
    if let Ok(mut guard) = state.saved_views.write() {
        guard.insert(0, view.clone());
    }
    state
        .record_audit(
            &actor,
            "monitor.saved_view_created",
            &view.view_id.to_string(),
            serde_json::json!({ "title": view.title }),
        )
        .await;
    (StatusCode::CREATED, Json(view)).into_response()
}

/// `DELETE /api/v1/monitor/saved-views/{id}`
#[utoipa::path(
    delete,
    path = "/api/v1/monitor/saved-views/{id}",
    tag = "Monitor",
    params(("id" = Uuid, Path, description = "Saved view UUID")),
    responses(
        (status = 200, description = "Saved view deleted"),
        (status = 404, description = "Saved view not found")
    )
)]
pub async fn monitor_saved_views_delete(
    State(state): State<MonitorGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    principal: Option<Extension<AuthPrincipal>>,
    Path(id): Path<Uuid>,
) -> Response {
    let actor = match require_interactive_operator(&op, &principal) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let mut removed = false;
    if let Some(db) = &state.db {
        let repo = MonitorPgRepository::new(db.clone());
        match repo.delete_saved_view(id).await {
            Ok(flag) => removed = flag,
            Err(err) => {
                return ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ERR_DB_WRITE",
                    err.to_string(),
                    None,
                )
                .into_response();
            }
        }
    }
    if let Ok(mut guard) = state.saved_views.write() {
        let before = guard.len();
        guard.retain(|v| v.view_id != id);
        if guard.len() < before {
            removed = true;
        }
    }
    if !removed {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_NOT_FOUND",
            "Saved view not found.",
            None,
        )
        .into_response();
    }
    state
        .record_audit(
            &actor,
            "monitor.saved_view_deleted",
            &id.to_string(),
            serde_json::json!({}),
        )
        .await;
    Json(serde_json::json!({ "deleted": true, "view_id": id })).into_response()
}

/// `GET /api/v1/monitor/bookmarks`
#[utoipa::path(
    get,
    path = "/api/v1/monitor/bookmarks",
    tag = "Monitor",
    responses((status = 200, description = "Operator incident investigation bookmarks"))
)]
pub async fn monitor_bookmarks_list(State(state): State<MonitorGatewayState>) -> Response {
    Json(serde_json::json!({ "bookmarks": state.list_bookmarks() })).into_response()
}

/// `POST /api/v1/monitor/bookmarks`
#[utoipa::path(
    post,
    path = "/api/v1/monitor/bookmarks",
    tag = "Monitor",
    request_body = CreateBookmarkRequest,
    responses(
        (status = 201, description = "Bookmark created", body = IncidentBookmarkDto),
        (status = 400, description = "Invalid bookmark kind, title, note, or payload"),
        (status = 403, description = "Read-only API key rejected")
    )
)]
pub async fn monitor_bookmarks_create(
    State(state): State<MonitorGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    principal: Option<Extension<AuthPrincipal>>,
    Json(req): Json<CreateBookmarkRequest>,
) -> Response {
    let actor = match require_interactive_operator(&op, &principal) {
        Ok(u) => u,
        Err(r) => return r,
    };
    if !matches!(
        req.kind.as_str(),
        "log_filter" | "trace_id" | "metric_window"
    ) {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_INVALID_KIND",
            "Bookmark kind must be log_filter, trace_id, or metric_window.",
            None,
        )
        .into_response();
    }
    let title = req.title.trim();
    if title.is_empty() || title.chars().count() > 160 {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_INVALID_TITLE",
            "Bookmark title must be 1..=160 characters.",
            None,
        )
        .into_response();
    }
    if req.note.chars().count() > MAX_BOOKMARK_NOTE_CHARS {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_INVALID_NOTE",
            format!("Bookmark note must be <= {MAX_BOOKMARK_NOTE_CHARS} characters."),
            None,
        )
        .into_response();
    }
    let json_size = serde_json::to_vec(&req.query_json).map_or(usize::MAX, |v| v.len());
    if json_size > MAX_METADATA_JSON_BYTES {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_QUERY_TOO_LARGE",
            "Bookmark query payload must be <= 16 KiB.",
            None,
        )
        .into_response();
    }
    let bm = IncidentBookmarkDto {
        bookmark_id: Uuid::now_v7(),
        kind: req.kind,
        title: title.to_string(),
        query_json: req.query_json,
        note: req.note,
        created_at: Utc::now(),
    };
    if let Some(db) = &state.db {
        let repo = MonitorPgRepository::new(db.clone());
        if let Err(err) = repo
            .insert_bookmark(&IncidentBookmarkRecord {
                bookmark_id: bm.bookmark_id,
                kind: bm.kind.clone(),
                title: bm.title.clone(),
                query_json: bm.query_json.clone(),
                note: bm.note.clone(),
                created_at: bm.created_at,
            })
            .await
        {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_DB_WRITE",
                err.to_string(),
                None,
            )
            .into_response();
        }
    }
    if let Ok(mut guard) = state.bookmarks.write() {
        guard.insert(0, bm.clone());
    }
    state
        .record_audit(
            &actor,
            "monitor.bookmark_created",
            &bm.bookmark_id.to_string(),
            serde_json::json!({ "kind": bm.kind, "title": bm.title }),
        )
        .await;
    (StatusCode::CREATED, Json(bm)).into_response()
}

/// `DELETE /api/v1/monitor/bookmarks/{id}`
#[utoipa::path(
    delete,
    path = "/api/v1/monitor/bookmarks/{id}",
    tag = "Monitor",
    params(("id" = Uuid, Path, description = "Bookmark UUID")),
    responses(
        (status = 200, description = "Bookmark deleted"),
        (status = 404, description = "Bookmark not found")
    )
)]
pub async fn monitor_bookmarks_delete(
    State(state): State<MonitorGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    principal: Option<Extension<AuthPrincipal>>,
    Path(id): Path<Uuid>,
) -> Response {
    let actor = match require_interactive_operator(&op, &principal) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let mut removed = false;
    if let Some(db) = &state.db {
        let repo = MonitorPgRepository::new(db.clone());
        match repo.delete_bookmark(id).await {
            Ok(flag) => removed = flag,
            Err(err) => {
                return ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ERR_DB_WRITE",
                    err.to_string(),
                    None,
                )
                .into_response();
            }
        }
    }
    if let Ok(mut guard) = state.bookmarks.write() {
        let before = guard.len();
        guard.retain(|b| b.bookmark_id != id);
        if guard.len() < before {
            removed = true;
        }
    }
    if !removed {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_NOT_FOUND",
            "Bookmark not found.",
            None,
        )
        .into_response();
    }
    state
        .record_audit(
            &actor,
            "monitor.bookmark_deleted",
            &id.to_string(),
            serde_json::json!({}),
        )
        .await;
    Json(serde_json::json!({ "deleted": true, "bookmark_id": id })).into_response()
}

/// `POST /api/v1/monitor/export-bundle` (`application/json` attachment + `X-Bundle-Blake3`)
#[utoipa::path(
    post,
    path = "/api/v1/monitor/export-bundle",
    tag = "Monitor",
    request_body = ExportBundleRequest,
    responses(
        (status = 200, description = "Dual-scrubbed <= 10 MiB support bundle with X-Bundle-Blake3 header"),
        (status = 403, description = "Read-only API key rejected")
    )
)]
pub async fn monitor_export_bundle(
    State(state): State<MonitorGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    principal: Option<Extension<AuthPrincipal>>,
    Json(req): Json<ExportBundleRequest>,
) -> Response {
    let actor = match require_interactive_operator(&op, &principal) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let clamped_mins = req.window_mins.clamp(5, 180);
    let since = Utc::now() - ChronoDuration::minutes(i64::from(clamped_mins));

    let mut logs = state
        .logs
        .query_filtered(None, None, None, None, Some(since), 500);
    if !req.services.is_empty() {
        logs.retain(|e| {
            req.services
                .iter()
                .any(|s| e.service.eq_ignore_ascii_case(s.trim()))
        });
    }

    let ((services, obs_active), storage, (remote_alerts, am_deg), (recent_traces, _)) = tokio::join!(
        state.probe_service_health(),
        state.measure_storage_budget(),
        state.alertmanager.list_alerts(),
        state.tempo.search_traces(None, None, 20),
    );
    let alerts = if !am_deg {
        remote_alerts
    } else {
        state.effective_local_alerts(&storage)
    };
    let recent_trace_ids: Vec<String> = recent_traces.into_iter().map(|t| t.trace_id).collect();
    let (errors_1h, warnings_1h) = state
        .logs
        .error_and_warn_counts_since(Utc::now() - ChronoDuration::hours(1));
    let metrics_snapshot = serde_json::json!({
        "obs_profile_active": obs_active,
        "errors_1h": errors_1h,
        "warnings_1h": warnings_1h,
        "dropped_logs_total": state.logs.dropped_total(),
    });

    if let Some(db) = &state.db {
        let repo = MonitorPgRepository::new(db.clone());
        let _ = repo.insert_storage_audit(&storage).await;
    }

    match SupportBundleExporter::export_bundle_with_metrics(
        clamped_mins,
        services,
        logs,
        storage,
        alerts,
        recent_trace_ids,
        metrics_snapshot,
        Utc::now(),
    ) {
        Ok(bundle) => {
            state
                .record_audit(
                    &actor,
                    "monitor.bundle_exported",
                    "support-bundle",
                    serde_json::json!({
                        "window_mins": clamped_mins,
                        "included_logs": bundle.included_logs,
                        "bytes": bundle.json_bytes.len(),
                        "blake3": bundle.blake3_hex,
                    }),
                )
                .await;
            let mut resp = (StatusCode::OK, bundle.json_bytes).into_response();
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            );
            resp.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                HeaderValue::from_static("attachment; filename=\"truefill-support-bundle.json\""),
            );
            if let Ok(hv) = HeaderValue::from_str(&bundle.blake3_hex) {
                resp.headers_mut().insert("x-bundle-blake3", hv);
            }
            resp.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            resp.headers_mut().insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            resp
        }
        Err(e) => ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_BUNDLE_EXPORT",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use app_auth::api_keys::ApiKeyScope;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use chrono::Utc;
    use tower::ServiceExt as _;
    use uuid::Uuid;

    use crate::build_auth_strict_test_gateway;

    #[test]
    fn monitor_routes_enforce_401_api_key_read_200_write_403_grafana_status_and_150ms_ws_batch() {
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                rt.block_on(async {
                    let gw = build_auth_strict_test_gateway().unwrap();

                    // 1. Unauthenticated -> 401
                    let unauth = gw
                        .app
                        .clone()
                        .oneshot(
                            Request::builder()
                                .uri("/api/v1/monitor/health")
                                .body(Body::empty())
                                .unwrap(),
                        )
                        .await
                        .unwrap();
                    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

                    // 2. Scoped read:metrics + read:logs API key gets 200 on read endpoints
                    let issued = gw
                        .auth
                        .api_keys
                        .create_api_key(
                            Uuid::now_v7(),
                            "Prom Scraper",
                            vec![ApiKeyScope::ReadMetrics, ApiKeyScope::ReadLogs],
                            Some(Utc::now() + chrono::Duration::days(30)),
                            Utc::now(),
                        )
                        .unwrap();
                    let bearer = format!("Bearer {}", issued.plaintext_token.expose());

                    for uri in [
                        "/api/v1/monitor/health",
                        "/api/v1/monitor/metrics/query_range?query_id=order_latency_p95&window=1h",
                        "/api/v1/monitor/grafana-status",
                        "/ws/v1/monitor/logs",
                    ] {
                        let r = gw
                            .app
                            .clone()
                            .oneshot(
                                Request::builder()
                                    .uri(uri)
                                    .header("authorization", &bearer)
                                    .body(Body::empty())
                                    .unwrap(),
                            )
                            .await
                            .unwrap();
                        assert_eq!(r.status(), StatusCode::OK, "expected 200 for {uri}");
                        if uri == "/ws/v1/monitor/logs" {
                            let json: serde_json::Value = serde_json::from_slice(
                                &to_bytes(r.into_body(), 65536).await.unwrap(),
                            )
                            .unwrap();
                            assert_eq!(json["batch_interval_ms"], 150);
                            assert_eq!(json["max_lines_per_frame"], 200);
                        }
                    }

                    // 3. Read-only API key gets 403 on ALL mutating endpoints (including export-bundle)
                    for uri in [
                        "/api/v1/monitor/alerts/p2-warn/silence",
                        "/api/v1/monitor/storage/trim",
                        "/api/v1/monitor/saved-views",
                        "/api/v1/monitor/bookmarks",
                        "/api/v1/monitor/export-bundle",
                    ] {
                        let r = gw
                            .app
                            .clone()
                            .oneshot(
                                Request::builder()
                                    .method("POST")
                                    .uri(uri)
                                    .header("authorization", &bearer)
                                    .header("content-type", "application/json")
                                    .body(Body::from("{}"))
                                    .unwrap(),
                            )
                            .await
                            .unwrap();
                        assert_eq!(r.status(), StatusCode::FORBIDDEN, "expected 403 on {uri}");
                    }

                    // 4. Trace ID path traversal rejected with 400
                    let bad_trace = gw
                        .app
                        .clone()
                        .oneshot(
                            Request::builder()
                                .uri("/api/v1/monitor/traces/..%2F..%2Fstatus")
                                .header("authorization", &bearer)
                                .body(Body::empty())
                                .unwrap(),
                        )
                        .await
                        .unwrap();
                    assert_eq!(bad_trace.status(), StatusCode::BAD_REQUEST);
                });
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
