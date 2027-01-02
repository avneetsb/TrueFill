//! Lock-free `RingBufferLogLayer` + non-blocking `ScrubbedNatsLogLayer` (`tf-p5-f4-t03`).
//!
//! Enforces `RACE-29`: NEVER `.await` or block inside `tracing::Layer::on_event` (checks channel
//! capacity BEFORE regex scrubbing and uses bounded `tokio::sync::mpsc::channel(4096)` with
//! `try_send` drop-newest on saturation), scrubs every message & field through alerting's 8-class
//! [`SecretScrubber`] before ring insertion and NATS publish to `tf.logs.{service}.{level}`,
//! and provisions/drains the `TF_LOGS` JetStream stream (`256 MiB`, `7d` max age).

use std::collections::{BTreeMap, VecDeque};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};
use std::time::Duration;

use app_core::{AppError, AppResult};
use app_notify::scrubber::SecretScrubber;
use app_pools::QueuePool;
use app_pools::async_nats::jetstream::stream::{self, DiscardPolicy};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, mpsc};
use tracing::field::{Field, Visit};
use tracing_subscriber::Layer;

/// Hard JetStream storage ceiling for `TF_LOGS` (`256 MiB` = `268_435_456` bytes).
pub const TF_LOGS_MAX_BYTES: u64 = 268_435_456;
/// Hard JetStream retention horizon for `TF_LOGS` (`7 days` in seconds).
pub const TF_LOGS_MAX_AGE_SECS: u64 = 7 * 86_400;
/// Bounded in-RAM ring buffer capacity per process (`4096` scrubbed entries).
pub const RING_BUFFER_CAPACITY: usize = 4_096;
/// Live broadcast fan-out buffer for WebSocket log viewers.
pub const LIVE_BROADCAST_CAPACITY: usize = 2_048;

/// Declarative NATS JetStream configuration for stream `TF_LOGS`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TfLogsStreamConfig {
    /// Stream name (`TF_LOGS`).
    pub name: String,
    /// Subject filter (`tf.logs.>`).
    pub subject_filter: String,
    /// Hard byte cap (`268_435_456`).
    pub max_bytes: u64,
    /// Max age in seconds (`604_800` = 7 days).
    pub max_age_secs: u64,
    /// Discard policy (`Old`).
    pub discard_policy: String,
}

impl Default for TfLogsStreamConfig {
    fn default() -> Self {
        Self {
            name: "TF_LOGS".to_string(),
            subject_filter: "tf.logs.>".to_string(),
            max_bytes: TF_LOGS_MAX_BYTES,
            max_age_secs: TF_LOGS_MAX_AGE_SECS,
            discard_policy: "Old".to_string(),
        }
    }
}

/// Scrubbed structured log line persisted in RAM ring & published to `tf.logs.{service}.{level}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    /// Monotonic local sequence number.
    pub seq: u64,
    /// UTC timestamp.
    pub ts: DateTime<Utc>,
    /// Emitting service name.
    pub service: String,
    /// Level string (`ERROR`, `WARN`, `INFO`, `DEBUG`, `TRACE`).
    pub level: String,
    /// Target module path.
    pub target: String,
    /// Scrubbed plain message.
    pub message: String,
    /// Optional distributed trace ID (`32` hex chars).
    pub trace_id: Option<String>,
    /// Scrubbed key/value structured fields.
    pub fields: BTreeMap<String, String>,
}

/// Bounded in-RAM ring buffer of recent scrubbed [`LogEntry`] records with live broadcast.
#[derive(Clone)]
pub struct RingBufferLogStore {
    cap: usize,
    seq: Arc<AtomicU64>,
    dropped: Arc<AtomicU64>,
    entries: Arc<Mutex<VecDeque<LogEntry>>>,
    live_tx: broadcast::Sender<LogEntry>,
}

impl Default for RingBufferLogStore {
    fn default() -> Self {
        Self::with_capacity(RING_BUFFER_CAPACITY)
    }
}

fn extract_trace_id_from_value(key: &str, clean: &str) -> Option<String> {
    if key == "trace_id" || key == "otel.trace_id" {
        let trimmed = clean.trim().trim_matches('"');
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    if key == "traceparent" {
        let mut parts = clean.trim().trim_matches('"').split('-');
        let _ver = parts.next();
        if let Some(tid) = parts.next()
            && tid.len() == 32
            && tid.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(tid.to_ascii_lowercase());
        }
    }
    None
}

impl RingBufferLogStore {
    /// Create a bounded ring store holding at most `cap` recent entries.
    #[must_use]
    pub fn with_capacity(cap: usize) -> Self {
        let cap = cap.max(16);
        let (live_tx, _) = broadcast::channel(LIVE_BROADCAST_CAPACITY);
        Self {
            cap,
            seq: Arc::new(AtomicU64::new(0)),
            dropped: Arc::new(AtomicU64::new(0)),
            entries: Arc::new(Mutex::new(VecDeque::with_capacity(cap))),
            live_tx,
        }
    }

    /// Subscribe to live scrubbed log entries as they enter the ring.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<LogEntry> {
        self.live_tx.subscribe()
    }

    /// Scrub and insert a structured log entry without blocking any async runtime.
    pub fn push_scrubbed(
        &self,
        service: &str,
        level: &str,
        target: &str,
        raw_message: &str,
        raw_fields: BTreeMap<String, String>,
    ) -> LogEntry {
        let seq = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        let message = SecretScrubber::scrub(raw_message).to_string();
        let mut fields = BTreeMap::new();
        let mut trace_id = None;
        for (k, v) in raw_fields {
            let clean = SecretScrubber::scrub(&v).to_string();
            if trace_id.is_none()
                && let Some(tid) = extract_trace_id_from_value(&k, &clean)
            {
                trace_id = Some(tid);
            }
            fields.insert(k, clean);
        }
        let entry = LogEntry {
            seq,
            ts: Utc::now(),
            service: service.to_string(),
            level: level.to_ascii_uppercase(),
            target: target.to_string(),
            message,
            trace_id,
            fields,
        };
        if let Ok(mut guard) = self.entries.try_lock() {
            if guard.len() >= self.cap {
                guard.pop_front();
            }
            guard.push_back(entry.clone());
        } else {
            self.record_drop();
        }
        let _ = self.live_tx.send(entry.clone());
        entry
    }

    /// Ingest a remote service's log entry received from NATS `tf.logs.>`, re-scrubbing
    /// defensively and deduplicating recent `(service, seq)` pairs.
    pub fn ingest_remote(&self, mut entry: LogEntry) {
        entry.message = SecretScrubber::scrub(&entry.message).to_string();
        for val in entry.fields.values_mut() {
            *val = SecretScrubber::scrub(val).to_string();
        }
        if let Ok(mut guard) = self.entries.try_lock() {
            let dup = guard
                .iter()
                .rev()
                .take(64)
                .any(|e| e.service == entry.service && e.seq == entry.seq && e.ts == entry.ts);
            if dup {
                return;
            }
            if guard.len() >= self.cap {
                guard.pop_front();
            }
            guard.push_back(entry.clone());
            let _ = self.live_tx.send(entry);
        } else {
            self.record_drop();
        }
    }

    /// Increment the atomic `tf_logs_dropped_total` counter.
    pub fn record_drop(&self) {
        self.dropped.fetch_add(1, Ordering::Relaxed);
        metrics::counter!("tf_logs_dropped_total").increment(1);
    }

    /// Total events dropped under channel saturation (`RACE-29`).
    #[must_use]
    pub fn dropped_total(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Count `(ERROR, WARN)` entries recorded since `since`.
    #[must_use]
    pub fn error_and_warn_counts_since(&self, since: DateTime<Utc>) -> (u64, u64) {
        let Ok(guard) = self.entries.lock() else {
            return (0, 0);
        };
        let mut errors = 0_u64;
        let mut warns = 0_u64;
        for e in guard.iter().rev() {
            if e.ts < since {
                continue;
            }
            if e.level == "ERROR" {
                errors = errors.saturating_add(1);
            } else if e.level == "WARN" {
                warns = warns.saturating_add(1);
            }
        }
        (errors, warns)
    }

    /// Query recent scrubbed entries matching optional `service`, `level`, `trace_id`, and substring `q`.
    #[must_use]
    pub fn query(
        &self,
        service: Option<&str>,
        level: Option<&str>,
        trace_id: Option<&str>,
        q: Option<&str>,
        limit: usize,
    ) -> Vec<LogEntry> {
        self.query_filtered(service, level, trace_id, q, None, limit)
    }

    /// Query recent scrubbed entries matching optional `service`, `level`, `trace_id`, `q`, and `since`.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn query_filtered(
        &self,
        service: Option<&str>,
        level: Option<&str>,
        trace_id: Option<&str>,
        q: Option<&str>,
        since: Option<DateTime<Utc>>,
        limit: usize,
    ) -> Vec<LogEntry> {
        let Ok(guard) = self.entries.lock() else {
            return Vec::new();
        };
        let q_lc = q
            .filter(|s| !s.trim().is_empty())
            .map(str::to_ascii_lowercase);
        guard
            .iter()
            .rev()
            .filter(|e| {
                crate::log_archive::matches_log_filter(
                    e,
                    service,
                    level,
                    trace_id,
                    q_lc.as_deref(),
                    since,
                )
            })
            .take(limit.clamp(1, 500))
            .cloned()
            .collect()
    }
}

/// Non-blocking `tracing::Layer` forwarding scrubbed events via `try_send` (`RACE-29`).
#[derive(Clone)]
pub struct ScrubbedNatsLogLayer {
    service_name: String,
    ring: RingBufferLogStore,
    tx: mpsc::Sender<(String, LogEntry)>,
}

impl ScrubbedNatsLogLayer {
    /// Create a [`ScrubbedNatsLogLayer`] and its bounded receiver (`4096` slots) for async NATS draining.
    #[must_use]
    pub fn new(
        service_name: impl Into<String>,
        ring: RingBufferLogStore,
    ) -> (Self, mpsc::Receiver<(String, LogEntry)>) {
        let (tx, rx) = mpsc::channel(RING_BUFFER_CAPACITY);
        (
            Self {
                service_name: service_name.into(),
                ring,
                tx,
            },
            rx,
        )
    }

    /// Borrow the underlying in-RAM ring store.
    #[must_use]
    pub const fn ring(&self) -> &RingBufferLogStore {
        &self.ring
    }

    /// Non-blocking emit helper: fast-drops immediately when the bounded channel is full
    /// (avoiding regex/scrub CPU overhead on saturated hot paths — `RACE-29`), otherwise scrubs
    /// via `SecretScrubber`, inserts into the RAM ring, and enqueues for NATS publish.
    pub fn emit_non_blocking(
        &self,
        level: &str,
        target: &str,
        raw_message: &str,
        raw_fields: BTreeMap<String, String>,
    ) {
        if self.tx.capacity() == 0 {
            self.ring.record_drop();
            return;
        }
        let entry =
            self.ring
                .push_scrubbed(&self.service_name, level, target, raw_message, raw_fields);
        let subject = format!(
            "tf.logs.{}.{}",
            sanitize_subject_token(&self.service_name),
            entry.level.to_ascii_lowercase()
        );
        if self.tx.try_send((subject, entry)).is_err() {
            self.ring.record_drop();
        }
    }
}

fn sanitize_subject_token(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    if clean.is_empty() {
        "service".to_string()
    } else {
        clean
    }
}

struct FieldCollector {
    message: String,
    fields: BTreeMap<String, String>,
}

impl Visit for FieldCollector {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        let val = format!("{value:?}");
        if field.name() == "message" {
            self.message = val;
        } else {
            self.fields.insert(field.name().to_string(), val);
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message = value.to_string();
        } else {
            self.fields
                .insert(field.name().to_string(), value.to_string());
        }
    }
}

impl<S: tracing::Subscriber> Layer<S> for ScrubbedNatsLogLayer {
    fn on_event(
        &self,
        event: &tracing::Event<'_>,
        _ctx: tracing_subscriber::layer::Context<'_, S>,
    ) {
        let meta = event.metadata();
        let target = meta.target();
        // Prevent recursive feedback loops from NATS publishing or internal transport chatter.
        if target.starts_with("app_telemetry::log_layer")
            || (target.starts_with("async_nats")
                && matches!(*meta.level(), tracing::Level::TRACE | tracing::Level::DEBUG))
        {
            return;
        }
        if self.tx.capacity() == 0 {
            self.ring.record_drop();
            return;
        }
        let mut collector = FieldCollector {
            message: String::new(),
            fields: BTreeMap::new(),
        };
        event.record(&mut collector);
        self.emit_non_blocking(
            meta.level().as_str(),
            target,
            &collector.message,
            collector.fields,
        );
    }
}

/// Idempotently provision NATS JetStream stream `TF_LOGS` (`256 MiB`, `7d`, `DiscardPolicy::Old`).
pub async fn ensure_tf_logs_stream(queue: &QueuePool) -> AppResult<stream::Stream> {
    let cfg = TfLogsStreamConfig::default();
    let js = queue.jetstream();
    js.get_or_create_stream(stream::Config {
        name: cfg.name,
        subjects: vec![cfg.subject_filter],
        max_bytes: i64::try_from(cfg.max_bytes).unwrap_or(268_435_456),
        max_age: Duration::from_secs(cfg.max_age_secs),
        discard: DiscardPolicy::Old,
        ..Default::default()
    })
    .await
    .map_err(|e| AppError::Queue(format!("ensure TF_LOGS stream failed: {e}")))
}

/// Query live `TF_LOGS` JetStream byte usage (`state.bytes`), returning `None` if unavailable.
pub async fn query_tf_logs_stream_bytes(queue: &QueuePool) -> Option<u64> {
    let js = queue.jetstream();
    let mut stream = tokio::time::timeout(Duration::from_secs(1), js.get_stream("TF_LOGS"))
        .await
        .ok()?
        .ok()?;
    let info = tokio::time::timeout(Duration::from_secs(1), stream.info())
        .await
        .ok()?
        .ok()?;
    Some(info.state.bytes)
}

/// Spawn a background drainer publishing scrubbed log entries from `rx` to NATS `tf.logs.>`.
/// Never emits per-line `tracing::info!` inside the loop to avoid recursive log storms.
#[must_use]
pub fn spawn_nats_log_publisher(
    queue: QueuePool,
    mut rx: mpsc::Receiver<(String, LogEntry)>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut stream_ready = false;
        while let Some((subject, entry)) = rx.recv().await {
            if !stream_ready {
                if ensure_tf_logs_stream(&queue).await.is_ok() {
                    stream_ready = true;
                } else {
                    metrics::counter!("tf_logs_dropped_total").increment(1);
                    continue;
                }
            }
            let Ok(payload) = serde_json::to_vec(&entry) else {
                metrics::counter!("tf_logs_dropped_total").increment(1);
                continue;
            };
            let client = queue.client();
            let pub_res = tokio::time::timeout(
                Duration::from_secs(2),
                client.publish(subject, payload.into()),
            )
            .await;
            if matches!(pub_res, Ok(Ok(()))) {
                metrics::counter!("tf_logs_published_total").increment(1);
            } else {
                metrics::counter!("tf_logs_dropped_total").increment(1);
            }
        }
    })
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn race29_50k_burst_non_blocking_under_50ms_scrubs_secrets_and_enforces_256mib_cap() {
        let cfg = TfLogsStreamConfig::default();
        assert_eq!(cfg.name, "TF_LOGS");
        assert_eq!(cfg.max_bytes, 268_435_456);
        assert_eq!(cfg.max_age_secs, 7 * 86_400);

        let ring = RingBufferLogStore::default();
        let mut live_rx = ring.subscribe();
        let (layer, mut rx) = ScrubbedNatsLogLayer::new("trading-engine", ring.clone());

        // 1. All secret classes (incl. cookies + unseal shares) scrubbed before ring & NATS publish
        let jwt_canary = [
            "Bearer ",
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9",
            ".",
            "eyJzdWIiOiJvd25lciJ9",
            ".",
            "signature12345",
        ]
        .concat();
        let sk_canary = ["sk_", "live_", "canary_1234567890"].concat();
        let mut fields = BTreeMap::new();
        fields.insert("auth".to_string(), jwt_canary);
        fields.insert(
            "api_key".to_string(),
            "api_key=dhan_secret_canary_9999".to_string(),
        );
        fields.insert("totp".to_string(), "totp_seed=JBSWY3DPEHPK3PXP".to_string());
        fields.insert("pan".to_string(), "ABCDE1234F".to_string());
        fields.insert(
            "cookie".to_string(),
            "tf_access=cookieCanaryValue99; tf_refresh=refreshCanaryValue88".to_string(),
        );
        fields.insert(
            "unseal".to_string(),
            "unseal_key=shamirCanaryPart77".to_string(),
        );
        fields.insert(
            "traceparent".to_string(),
            "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01".to_string(),
        );
        layer.emit_non_blocking(
            "WARN",
            "tf_kernel::exec",
            &format!("broker token={sk_canary} password=SuperSecretPassword99"),
            fields,
        );

        let (subject, entry) = rx.try_recv().unwrap();
        assert_eq!(subject, "tf.logs.trading-engine.warn");
        assert_eq!(
            entry.trace_id.as_deref(),
            Some("0af7651916cd43dd8448eb211c80319c")
        );
        let live_ev = live_rx.try_recv().unwrap();
        assert_eq!(live_ev.seq, entry.seq);

        let json = serde_json::to_string(&entry).unwrap();
        for leaked in [
            "signature12345",
            "dhan_secret_canary_9999",
            "JBSWY3DPEHPK3PXP",
            "ABCDE1234F",
            "cookieCanaryValue99",
            "refreshCanaryValue88",
            "shamirCanaryPart77",
            sk_canary.as_str(),
            "SuperSecretPassword99",
        ] {
            assert!(
                !json.contains(leaked),
                "canary `{leaked}` leaked in log entry: {json}"
            );
        }

        // 2. Real RACE-29 test: pre-fill channel to saturation and verify 50,000 real
        // emit_non_blocking() calls drop cleanly without blocking or running regexes on caller thread.
        let (burst_layer, _burst_rx) =
            ScrubbedNatsLogLayer::new("kernel-hot", RingBufferLogStore::default());
        for _ in 0..RING_BUFFER_CAPACITY {
            let _ = burst_layer.tx.try_send((
                "tf.logs.kernel-hot.info".to_string(),
                LogEntry {
                    seq: 0,
                    ts: Utc::now(),
                    service: "kernel-hot".to_string(),
                    level: "INFO".to_string(),
                    target: "seed".to_string(),
                    message: "seed".to_string(),
                    trace_id: None,
                    fields: BTreeMap::new(),
                },
            ));
        }
        let start = Instant::now();
        for _ in 0..50_000_u32 {
            burst_layer.emit_non_blocking("INFO", "tf_kernel::hot", "tick", BTreeMap::new());
        }
        let elapsed_ms = start.elapsed().as_millis();
        assert!(
            elapsed_ms < 50,
            "RACE-29 violation: 50,000 non-blocking log burst took {elapsed_ms} ms (>= 50 ms)"
        );
        assert_eq!(burst_layer.ring.dropped_total(), 50_000);
    }
}
