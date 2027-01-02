//! Non-blocking async structured logging pool, OpenTelemetry OTLP distributed tracing,
//! Prometheus metrics exporter, and unified observability console engines
//! (`log_layer`, `log_archive`, `pg_store`, `promql_proxy`, `tempo_client`, `support_bundle`).

/// Shared symlink-safe Zstd-19 rolling log archive & historical query engine (`tf-p5-f4-t04`).
pub mod log_archive;
/// Bounded lock-free ring buffer & non-blocking scrubbed NATS `TF_LOGS` layer (`tf-p5-f4-t03`).
pub mod log_layer;
/// Durable PostgreSQL 17 repository for `m0027` monitor metadata (`monitor_saved_views`,
/// `monitor_incident_bookmarks`, `monitor_storage_audits`).
pub mod pg_store;
/// Allowlisted `PromQueryId` range proxy with 5-minute Valkey degraded fallback (`tf-p5-f4-t05`).
pub mod promql_proxy;
/// Dual-scrubbed `<= 10 MiB` BLAKE3 support bundle exporter & `<= 1.28 GB` auditor (`tf-p5-f4-t07`).
pub mod support_bundle;
/// Tempo TraceQL waterfall normalizer & Alertmanager non-P0 silence proxy (`tf-p5-f4-t06`).
pub mod tempo_client;

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use app_config::AppConfig;
use app_core::{AppError, AppResult};
use log_layer::{LogEntry, RingBufferLogStore, ScrubbedNatsLogLayer};
use metrics_exporter_prometheus::{Matcher, PrometheusBuilder, PrometheusHandle};
use opentelemetry::KeyValue;
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::{Resource, propagation::TraceContextPropagator, trace::SdkTracerProvider};
use sysinfo::{Disks, Pid, ProcessesToUpdate, System};
use tokio::sync::{mpsc, watch};
use tracing_appender::non_blocking::{NonBlockingBuilder, WorkerGuard};
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

/// Default Prometheus histogram buckets (seconds) covering fast API hits through slow LLM/export calls.
pub const DEFAULT_DURATION_BUCKETS: &[f64] = &[
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0,
];

/// RAII handle keeping the bounded async log writer thread, OTel trace exporter, and observability
/// scrubbed log ring alive until graceful shutdown.
pub struct LogPoolGuard {
    _guard: WorkerGuard,
    tracer_provider: Option<SdkTracerProvider>,
    ring: RingBufferLogStore,
    nats_rx: Option<mpsc::Receiver<(String, LogEntry)>>,
    /// Prometheus scrape handle for `/metrics`.
    pub metrics: PrometheusHandle,
}

impl LogPoolGuard {
    /// Clone the process-wide bounded scrubbed log ring store (`4096` entries).
    #[must_use]
    pub fn log_ring(&self) -> RingBufferLogStore {
        self.ring.clone()
    }

    /// Take ownership of the bounded NATS log publish receiver once to pass into
    /// [`log_layer::spawn_nats_log_publisher`].
    pub fn take_nats_log_rx(&mut self) -> Option<mpsc::Receiver<(String, LogEntry)>> {
        self.nats_rx.take()
    }
}

impl Drop for LogPoolGuard {
    fn drop(&mut self) {
        if let Some(provider) = self.tracer_provider.take() {
            let shutdown_res = match tokio::runtime::Handle::try_current() {
                Ok(handle)
                    if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread =>
                {
                    tokio::task::block_in_place(|| provider.shutdown())
                }
                Ok(_) => {
                    // On a single-threaded Tokio runtime, blocking synchronously in Drop would
                    // starve the spawned async batch processor task on the same thread.
                    return;
                }
                Err(_) => provider.shutdown(),
            };
            if let Err(err) = shutdown_res {
                tracing::warn!(error = ?err, "opentelemetry tracer shutdown returned error");
            }
        }
    }
}

/// Initialize the non-blocking structured logging pool, Observability [`ScrubbedNatsLogLayer`] ring buffer,
/// optional OpenTelemetry OTLP trace exporter (when `OTEL_EXPORTER_OTLP_ENDPOINT` is configured),
/// and Prometheus metrics recorder.
///
/// Always keep the returned [`LogPoolGuard`] alive for the lifetime of `main()` so buffered
/// logs and trace spans are flushed cleanly on shutdown.
pub fn init(service_name: &str, config: &AppConfig) -> AppResult<LogPoolGuard> {
    let (non_blocking, guard) = NonBlockingBuilder::default()
        .buffered_lines_limit(config.app_log_buffer_lines)
        .lossy(config.app_log_lossy)
        .thread_name("app-log-pool")
        .finish(io::stdout());

    let (env_filter, invalid_filter_warning) = match EnvFilter::try_new(&config.app_log_level) {
        Ok(f) => (f, None),
        Err(err) => (
            EnvFilter::new("info"),
            Some(format!(
                "invalid APP_LOG_LEVEL '{}': {err}; falling back to 'info'",
                config.app_log_level
            )),
        ),
    };

    opentelemetry::global::set_text_map_propagator(TraceContextPropagator::new());

    let mut tracer_provider: Option<SdkTracerProvider> = None;
    let mut otel_warning: Option<String> = None;
    let otel_layer = if let Some(endpoint) = config.otel_exporter_otlp_endpoint.as_deref()
        && !endpoint.trim().is_empty()
    {
        match build_otlp_provider(
            service_name,
            &config.project_name,
            &config.app_env,
            endpoint,
        ) {
            Ok(provider) => {
                let tracer = provider.tracer(service_name.to_string());
                tracer_provider = Some(provider);
                Some(tracing_opentelemetry::layer().with_tracer(tracer))
            }
            Err(err) => {
                otel_warning = Some(format!(
                    "OTLP tracing disabled due to invalid OTEL_EXPORTER_OTLP_ENDPOINT: {err}"
                ));
                None
            }
        }
    } else {
        None
    };

    let ring = RingBufferLogStore::default();
    let (nats_layer, nats_rx) = ScrubbedNatsLogLayer::new(service_name, ring.clone());

    let init_res = if config.app_log_format.eq_ignore_ascii_case("pretty") {
        tracing_subscriber::registry()
            .with(env_filter)
            .with(otel_layer)
            .with(nats_layer)
            .with(fmt::layer().pretty().with_writer(non_blocking))
            .try_init()
    } else {
        tracing_subscriber::registry()
            .with(env_filter)
            .with(otel_layer)
            .with(nats_layer)
            .with(
                fmt::layer()
                    .json()
                    .with_current_span(true)
                    .with_span_list(true)
                    .with_writer(non_blocking),
            )
            .try_init()
    };

    if let Err(err) = init_res {
        return Err(AppError::Internal(format!("tracing init failed: {err}")));
    }

    let metrics = build_prometheus_builder()?
        .install_recorder()
        .map_err(|e| AppError::Internal(format!("metrics recorder init failed: {e}")))?;

    metrics::gauge!("app_service_info", "service" => service_name.to_string(), "project" => config.project_name.clone(), "env" => config.app_env.clone()).set(1.0);

    if let Some(msg) = invalid_filter_warning {
        tracing::warn!("{msg}");
    }
    if let Some(msg) = otel_warning {
        tracing::warn!("{msg}");
    }

    tracing::info!(
        service = service_name,
        project = %config.project_name,
        env = %config.app_env,
        log_buffer_lines = config.app_log_buffer_lines,
        otel_enabled = tracer_provider.is_some(),
        "telemetry pool initialized"
    );

    Ok(LogPoolGuard {
        _guard: guard,
        tracer_provider,
        ring,
        nats_rx: Some(nats_rx),
        metrics,
    })
}

/// Spawn a lightweight background sampler updating `process_resident_memory_bytes`,
/// `tf_process_cpu_pct`, and `tf_disk_headroom_pct` every 10 seconds for Prometheus scraping.
#[must_use]
pub fn spawn_process_metrics_sampler(
    service_name: String,
    archive_dir: PathBuf,
    mut shutdown_rx: watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut sys = System::new();
        let pid = Pid::from_u32(std::process::id());
        let mut disks = Disks::new_with_refreshed_list();
        let mut tick = tokio::time::interval(Duration::from_secs(10));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                }
                _ = tick.tick() => {
                    sys.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
                    if let Some(proc_info) = sys.process(pid) {
                        metrics::gauge!("process_resident_memory_bytes", "service" => service_name.clone())
                            .set(proc_info.memory() as f64);
                        metrics::gauge!("tf_process_cpu_pct", "service" => service_name.clone())
                            .set(f64::from(proc_info.cpu_usage()));
                    }
                    disks.refresh(true);
                    let best_disk = disks
                        .iter()
                        .filter(|d| archive_dir.starts_with(d.mount_point()))
                        .max_by_key(|d| d.mount_point().as_os_str().len())
                        .or_else(|| disks.iter().next());
                    if let Some(d) = best_disk {
                        let total = d.total_space();
                        if total > 0 {
                            let pct = (d.available_space() as f64 / total as f64) * 100.0;
                            metrics::gauge!("tf_disk_headroom_pct", "service" => service_name.clone())
                                .set(pct);
                        }
                    }
                }
            }
        }
    })
}

fn build_otlp_provider(
    service_name: &str,
    project_name: &str,
    env: &str,
    endpoint: &str,
) -> AppResult<SdkTracerProvider> {
    if tokio::runtime::Handle::try_current().is_err() {
        return Err(AppError::Config(
            "OTLP async span exporter requires an active Tokio runtime".to_string(),
        ));
    }

    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_http()
        .with_endpoint(endpoint)
        .build()
        .map_err(|e| AppError::Config(format!("invalid OTLP exporter config: {e}")))?;

    let resource = Resource::builder()
        .with_service_name(service_name.to_string())
        .with_attributes([
            KeyValue::new("project.name", project_name.to_string()),
            KeyValue::new("deployment.environment", env.to_string()),
        ])
        .build();

    let batch_processor =
        opentelemetry_sdk::trace::span_processor_with_async_runtime::BatchSpanProcessor::builder(
            exporter,
            opentelemetry_sdk::runtime::Tokio,
        )
        .build();

    Ok(SdkTracerProvider::builder()
        .with_span_processor(batch_processor)
        .with_resource(resource)
        .build())
}

/// Build the workspace [`PrometheusBuilder`] configured with true histogram buckets so
/// `histogram_quantile(...)` queries against `*_duration_seconds_bucket` always work.
pub fn build_prometheus_builder() -> AppResult<PrometheusBuilder> {
    PrometheusBuilder::new()
        .set_buckets_for_metric(
            Matcher::Suffix("_duration_seconds".to_string()),
            DEFAULT_DURATION_BUCKETS,
        )
        .map_err(|e| AppError::Internal(format!("metrics bucket config failed: {e}")))
}

/// Record a standardized counter increment for pool/service observability.
pub fn record_event(metric: &'static str, label_key: &'static str, label_val: String) {
    metrics::counter!(metric, label_key => label_val).increment(1);
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;
    use opentelemetry::trace::Tracer as _;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn build_prometheus_builder_configures_duration_histogram_buckets() {
        let builder = build_prometheus_builder().expect("builder ok");
        let recorder = builder.build_recorder();
        let handle = recorder.handle();
        metrics::with_local_recorder(&recorder, || {
            metrics::histogram!("http_request_duration_seconds", "route" => "/healthz")
                .record(0.042);
        });
        let rendered = handle.render();
        assert!(
            rendered.contains("http_request_duration_seconds_bucket"),
            "expected histogram _bucket series in Prometheus output:\n{rendered}"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn otlp_batch_exporter_flushes_spans_on_tokio_runtime_without_panic() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/traces"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;

        let endpoint = format!("{}/v1/traces", server.uri());
        let provider = build_otlp_provider("test-gateway", "truefill", "test", &endpoint)
            .expect("otlp provider built inside tokio runtime");

        let tracer = provider.tracer("app-telemetry-test");
        tracer.in_span("healthz-probe", |_cx| {});

        tokio::task::block_in_place(|| provider.force_flush())
            .expect("otlp force_flush succeeds on tokio runtime");
        tokio::task::block_in_place(|| provider.shutdown())
            .expect("otlp shutdown succeeds on tokio runtime");

        let requests = server
            .received_requests()
            .await
            .expect("wiremock request log");
        assert!(
            !requests.is_empty(),
            "expected at least one OTLP POST /v1/traces export request"
        );
    }
}
