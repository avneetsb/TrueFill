//! Observability capped Zstd-19 rolling log archive worker & hourly trimmer (`tf-p5-f4-t04`).
//!
//! - Reuses shared symlink-safe [`app_telemetry::log_archive`] helpers (zero duplicated code).
//! - Runs durable JetStream pull consumer `monitor-log-archiver` on stream `TF_LOGS` (`tf.logs.>`)
//!   with **post-commit ACK** (ACK strictly after `zstd(19)` `.tmp -> sync_all -> rename`).
//! - Hourly `sys.monitor_log_archiver_trim` job measures real 4-bucket storage bytes (Prometheus,
//!   NATS `TF_LOGS`, Zstd-19 archive, Tempo), enforces `<= 14d` & `<= 256 MiB`, persists an audit
//!   row into `monitor_storage_audits`, updates Prometheus gauges, and dispatches a alerting/owner P2
//!   warning when combined storage reaches `>= 90%` of `1.28 GB`.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use app_core::{AppError, AppResult};
use app_jobs::{JobContext, JobHandler};
use app_notify::{Notification, Notifier, NotifySeverity};
use app_pools::async_nats::jetstream::{self, AckKind};
use app_pools::{DbPool, HttpClientPool, QueuePool};
#[cfg(test)]
use app_telemetry::log_archive::read_zstd_segment;
pub use app_telemetry::log_archive::{
    ARCHIVE_MAX_AGE_DAYS, ARCHIVE_MAX_BYTES, trim_log_archive_dir, write_hourly_zstd_segment,
};
use app_telemetry::log_layer::{LogEntry, ensure_tf_logs_stream, query_tf_logs_stream_bytes};
use app_telemetry::pg_store::MonitorPgRepository;
use app_telemetry::promql_proxy::PromQlProxy;
use app_telemetry::support_bundle::StorageCapAuditor;
use async_trait::async_trait;
use chrono::Utc;
use futures::StreamExt as _;
use tokio::sync::watch;

/// Canonical scheduled job kind for hourly observability log archive trimming & storage auditing.
pub const JOB_MONITOR_LOG_ARCHIVER_TRIM: &str = "sys.monitor_log_archiver_trim";
/// Durable JetStream consumer name on stream `TF_LOGS`.
pub const MONITOR_LOG_ARCHIVER_CONSUMER: &str = "monitor-log-archiver";
/// Max messages batched per `.jsonl.zst` segment flush.
const BATCH_MAX_LINES: usize = 500;
/// Periodic flush cadence for active log batches (`60 s`).
const BATCH_FLUSH_INTERVAL: Duration = Duration::from_secs(60);

struct PendingArchivedLog {
    entry: LogEntry,
    msg: jetstream::Message,
}

/// Flush pending scrubbed log lines to a `zstd(19)` segment and ACK strictly AFTER durable rename.
#[allow(clippy::ptr_arg)]
async fn flush_pending_batch(archive_dir: &PathBuf, pending: &mut Vec<PendingArchivedLog>) {
    if pending.is_empty() {
        return;
    }
    let entries: Vec<LogEntry> = pending.iter().map(|p| p.entry.clone()).collect();
    let dir = archive_dir.clone();
    let write_res =
        tokio::task::spawn_blocking(move || write_hourly_zstd_segment(&dir, Utc::now(), &entries))
            .await;

    let batch = std::mem::take(pending);
    match write_res {
        Ok(Ok(path)) => {
            for item in batch {
                let _ = item.msg.ack().await;
            }
            metrics::counter!("tf_log_archive_segments_written_total").increment(1);
            tracing::debug!(segment = %path.display(), "flushed observability zstd(19) log archive segment");
        }
        Ok(Err(err)) => {
            metrics::counter!("tf_log_archive_write_errors_total").increment(1);
            tracing::warn!(error = %err, "failed to write zstd(19) log archive segment; NAKing batch");
            for item in batch {
                let _ = item
                    .msg
                    .ack_with(AckKind::Nak(Some(Duration::from_secs(5))))
                    .await;
            }
        }
        Err(join_err) => {
            metrics::counter!("tf_log_archive_write_errors_total").increment(1);
            tracing::warn!(error = %join_err, "blocking archive flush panicked; NAKing batch");
            for item in batch {
                let _ = item
                    .msg
                    .ack_with(AckKind::Nak(Some(Duration::from_secs(5))))
                    .await;
            }
        }
    }
}

/// Spawn the durable JetStream pull consumer `monitor-log-archiver` draining `TF_LOGS` (`tf.logs.>`)
/// into atomic `zstd(19)` `.jsonl.zst` segments with post-commit ACKs.
#[must_use]
pub fn spawn_tf_logs_archiver_consumer(
    queue: QueuePool,
    archive_dir: PathBuf,
    mut shutdown_rx: watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let stream = loop {
            match ensure_tf_logs_stream(&queue).await {
                Ok(s) => break s,
                Err(err) => {
                    tracing::warn!(error = %err, "TF_LOGS stream not ready yet; retrying in 5s");
                    tokio::select! {
                        _ = shutdown_rx.changed() => {
                            if *shutdown_rx.borrow() { return; }
                        }
                        () = tokio::time::sleep(Duration::from_secs(5)) => {}
                    }
                }
            }
        };

        let consumer = match stream
            .get_or_create_consumer(
                MONITOR_LOG_ARCHIVER_CONSUMER,
                jetstream::consumer::pull::Config {
                    durable_name: Some(MONITOR_LOG_ARCHIVER_CONSUMER.to_string()),
                    filter_subject: "tf.logs.>".to_string(),
                    max_deliver: 5,
                    ..Default::default()
                },
            )
            .await
        {
            Ok(c) => c,
            Err(err) => {
                tracing::warn!(error = %err, "failed to create monitor-log-archiver consumer");
                return;
            }
        };

        let mut messages = match consumer.messages().await {
            Ok(m) => m,
            Err(err) => {
                tracing::warn!(error = %err, "failed to open monitor-log-archiver message stream");
                return;
            }
        };

        let mut pending: Vec<PendingArchivedLog> = Vec::with_capacity(BATCH_MAX_LINES);
        let mut flush_tick = tokio::time::interval(BATCH_FLUSH_INTERVAL);
        flush_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        flush_pending_batch(&archive_dir, &mut pending).await;
                        break;
                    }
                }
                _ = flush_tick.tick() => {
                    flush_pending_batch(&archive_dir, &mut pending).await;
                }
                maybe_msg = messages.next() => {
                    match maybe_msg {
                        Some(Ok(msg)) => {
                            match serde_json::from_slice::<LogEntry>(&msg.payload) {
                                Ok(entry) => {
                                    pending.push(PendingArchivedLog { entry, msg });
                                    if pending.len() >= BATCH_MAX_LINES {
                                        flush_pending_batch(&archive_dir, &mut pending).await;
                                    }
                                }
                                Err(_) => {
                                    // Malformed log payload: drop cleanly without retry loop.
                                    metrics::counter!("tf_log_archive_malformed_total").increment(1);
                                    let _ = msg.ack().await;
                                }
                            }
                        }
                        Some(Err(err)) => {
                            tracing::warn!(error = %err, "TF_LOGS pull stream error");
                            tokio::time::sleep(Duration::from_secs(1)).await;
                        }
                        None => {
                            flush_pending_batch(&archive_dir, &mut pending).await;
                            break;
                        }
                    }
                }
            }
        }
    })
}

/// Registered `event-worker` `JobHandler` (`sys.monitor_log_archiver_trim`).
pub struct LogArchiverJobHandler {
    archive_dir: PathBuf,
    max_bytes: u64,
    db: Option<DbPool>,
    http: Option<HttpClientPool>,
    queue: Option<QueuePool>,
    notifier: Option<Arc<dyn Notifier>>,
    prometheus_url: String,
    tempo_data_dir: PathBuf,
}

impl LogArchiverJobHandler {
    /// Create a minimal [`LogArchiverJobHandler`] bound to `config.tf_log_archive_dir`.
    #[must_use]
    pub fn new(archive_dir: PathBuf) -> Self {
        Self {
            archive_dir,
            max_bytes: ARCHIVE_MAX_BYTES,
            db: None,
            http: None,
            queue: None,
            notifier: None,
            prometheus_url: "http://prometheus:9090".to_string(),
            tempo_data_dir: PathBuf::from("/var/tempo"),
        }
    }

    /// Attach live DB, HTTP pool, NATS queue, notifier, and service URLs for real 4-bucket
    /// storage measurement, `monitor_storage_audits` persistence, and `>= 90%` P2 alerts.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn with_runtime(
        mut self,
        db: DbPool,
        http: HttpClientPool,
        queue: QueuePool,
        notifier: Arc<dyn Notifier>,
        prometheus_url: String,
        tempo_data_dir: PathBuf,
    ) -> Self {
        self.db = Some(db);
        self.http = Some(http);
        self.queue = Some(queue);
        self.notifier = Some(notifier);
        self.prometheus_url = prometheus_url;
        self.tempo_data_dir = tempo_data_dir;
        self
    }

    async fn measure_prometheus_bytes(&self) -> u64 {
        let Some(http) = &self.http else {
            return 0;
        };
        let cache = Arc::new(app_cache::InMemoryCache::default());
        let proxy = PromQlProxy::new(http.clone(), cache, &self.prometheus_url);
        proxy.query_tsdb_storage_bytes().await.unwrap_or(0)
    }

    async fn measure_nats_bytes(&self) -> u64 {
        let Some(queue) = &self.queue else {
            return 0;
        };
        query_tf_logs_stream_bytes(queue).await.unwrap_or(0)
    }
}

#[async_trait]
impl JobHandler for LogArchiverJobHandler {
    fn kind(&self) -> &str {
        JOB_MONITOR_LOG_ARCHIVER_TRIM
    }

    async fn execute(
        &self,
        _ctx: JobContext,
        _payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let (prometheus_bytes, nats_tf_logs_bytes) =
            tokio::join!(self.measure_prometheus_bytes(), self.measure_nats_bytes());
        let tempo_bytes = StorageCapAuditor::dir_size_bytes(&self.tempo_data_dir);

        let report = trim_log_archive_dir(
            &self.archive_dir,
            self.max_bytes,
            ARCHIVE_MAX_AGE_DAYS,
            prometheus_bytes,
            nats_tf_logs_bytes,
            tempo_bytes,
        )?;

        metrics::gauge!("tf_observability_storage_bytes", "bucket" => "prometheus")
            .set(report.storage_audit.prometheus_bytes as f64);
        metrics::gauge!("tf_observability_storage_bytes", "bucket" => "nats_tf_logs")
            .set(report.storage_audit.nats_tf_logs_bytes as f64);
        metrics::gauge!("tf_observability_storage_bytes", "bucket" => "zstd_archive")
            .set(report.storage_audit.zstd_archive_bytes as f64);
        metrics::gauge!("tf_observability_storage_bytes", "bucket" => "tempo")
            .set(report.storage_audit.tempo_bytes as f64);
        metrics::gauge!("tf_observability_storage_bytes", "bucket" => "total")
            .set(report.storage_audit.total_bytes as f64);
        metrics::gauge!("tf_observability_storage_utilization_pct")
            .set(report.storage_audit.utilization_pct);

        if let Some(db) = &self.db {
            let repo = MonitorPgRepository::new(db.clone());
            if let Err(err) = repo.insert_storage_audit(&report.storage_audit).await {
                tracing::warn!(error = %err, "failed to persist monitor_storage_audits row");
            }
        }

        if report.storage_audit.auto_trim_recommended {
            tracing::warn!(
                utilization_pct = report.storage_audit.utilization_pct,
                total_bytes = report.storage_audit.total_bytes,
                "observability storage reached >= 90% of 1.28 GB cap (P2 alert)"
            );
            if let Some(notifier) = &self.notifier {
                let _ = notifier
                    .send(&Notification {
                        title: "Monitoring Storage Near 1.28 GB Cap".to_string(),
                        message: format!(
                            "Observability disk usage is at {:.1}% ({} bytes / {} bytes). Oldest compressed archive files were pruned ({} removed).",
                            report.storage_audit.utilization_pct,
                            report.storage_audit.total_bytes,
                            report.storage_audit.cap_bytes,
                            report.files_pruned,
                        ),
                        severity: NotifySeverity::Warning,
                    })
                    .await;
            }
        }

        serde_json::to_value(report)
            .map_err(|e| AppError::Internal(format!("serialize trim report: {e}")))
    }
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use chrono::Duration as ChronoDuration;
    use std::collections::BTreeMap;
    use std::fs;

    #[test]
    fn zstd19_roundtrip_strict_cap_pruning_and_storage_audit() {
        let dir =
            std::env::temp_dir().join(format!("tf_monitor_archive_test_{}", uuid::Uuid::now_v7()));
        let now = Utc::now();

        let mut paths = Vec::new();
        for h in 0..4_i64 {
            let entries: Vec<LogEntry> = (0..120)
                .map(|i| LogEntry {
                    seq: (h * 1000 + i) as u64,
                    ts: now - ChronoDuration::hours(4 - h),
                    service: "api-gateway".to_string(),
                    level: "INFO".to_string(),
                    target: "monitor".to_string(),
                    message: format!("segment-{h}-line-{i}-uid-{}", uuid::Uuid::new_v4()),
                    trace_id: None,
                    fields: BTreeMap::new(),
                })
                .collect();
            let p = write_hourly_zstd_segment(&dir, now - ChronoDuration::hours(4 - h), &entries)
                .unwrap();
            let decoded = read_zstd_segment(&dir, &p).unwrap();
            assert_eq!(decoded.len(), 120);
            assert_eq!(decoded[0].seq, entries[0].seq);
            paths.push(p);
        }

        let before_bytes = StorageCapAuditor::dir_size_bytes(&dir);
        assert!(before_bytes > 0);

        let synthetic_cap = before_bytes / 2;
        let report =
            trim_log_archive_dir(&dir, synthetic_cap, 14, 100_000, 50_000, 25_000).unwrap();
        assert!(report.files_pruned >= 2);
        assert!(report.remaining_archive_bytes <= synthetic_cap);
        assert!(report.storage_audit.within_cap);
        assert_eq!(
            report.storage_audit.zstd_archive_bytes,
            report.remaining_archive_bytes
        );

        let second =
            trim_log_archive_dir(&dir, synthetic_cap, 14, 100_000, 50_000, 25_000).unwrap();
        assert_eq!(second.files_pruned, 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
