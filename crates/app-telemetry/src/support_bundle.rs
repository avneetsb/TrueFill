//! Dual-scrubbed `<= 10 MiB` BLAKE3 support bundle exporter & permanent `<= 1.28 GB`
//! observability storage budget auditor (`tf-p5-f4-t07`).

use std::fs;
use std::path::Path;

use app_core::{AppError, AppResult};
use app_notify::scrubber::SecretScrubber;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::log_layer::LogEntry;
use crate::tempo_client::ActiveAlertDto;

/// Permanent combined observability storage ceiling (`1.28 GB` = `1_374_389_534` bytes).
pub const OBSERVABILITY_STORAGE_CAP_BYTES: u64 = 1_374_389_534;
/// Hard support bundle ceiling (`10 MiB` = `10_485_760` bytes).
pub const SUPPORT_BUNDLE_MAX_BYTES: usize = 10 * 1024 * 1024;
/// Per-bucket storage budgets (Prometheus 512 MB, NATS 256 MB, Zstd archive 256 MB, Tempo 256 MB).
pub const PROMETHEUS_BUCKET_CAP_BYTES: u64 = 536_870_912;
/// NATS `TF_LOGS` bucket cap (`256 MiB`).
pub const NATS_LOGS_BUCKET_CAP_BYTES: u64 = 268_435_456;
/// Zstd-19 rolling archive bucket cap (`256 MiB`).
pub const ZSTD_ARCHIVE_BUCKET_CAP_BYTES: u64 = 268_435_456;
/// Tempo trace blocks bucket cap (`256 MiB`).
pub const TEMPO_BUCKET_CAP_BYTES: u64 = 268_435_456;

/// Per-bucket & total `<= 1.28 GB` storage audit snapshot (`GET /api/v1/monitor/storage`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StorageBudgetDto {
    /// Prometheus TSDB bytes on disk (`<= 512 MB`).
    pub prometheus_bytes: u64,
    /// NATS `TF_LOGS` stream bytes (`<= 256 MiB`).
    pub nats_tf_logs_bytes: u64,
    /// Zstd-19 `.jsonl.zst` archive directory bytes (`<= 256 MiB`).
    pub zstd_archive_bytes: u64,
    /// Tempo local trace blocks bytes (`<= 256 MiB`).
    pub tempo_bytes: u64,
    /// Sum of all 4 buckets.
    pub total_bytes: u64,
    /// Hard ceiling (`1_374_389_534` B = `1.28 GB`).
    pub cap_bytes: u64,
    /// Utilization percentage (`0.0..=100.0+`).
    pub utilization_pct: f64,
    /// `true` iff `total_bytes <= cap_bytes`.
    pub within_cap: bool,
    /// `true` iff `utilization_pct >= 90.0` (surfaces 90% Auto-Trim banner `17.7`).
    pub auto_trim_recommended: bool,
    /// Audit timestamp (UTC).
    pub audited_at: DateTime<Utc>,
}

/// Auditor computing live byte utilization across Prometheus, NATS, Zstd archive, and Tempo.
#[derive(Clone, Copy, Debug, Default)]
pub struct StorageCapAuditor;

impl StorageCapAuditor {
    /// Sum regular file sizes recursively inside `dir` without following symlinks
    /// (returns `0` if directory does not exist yet).
    #[must_use]
    pub fn dir_size_bytes(dir: &Path) -> u64 {
        let Ok(root_meta) = fs::symlink_metadata(dir) else {
            return 0;
        };
        if root_meta.file_type().is_symlink() || !root_meta.is_dir() {
            return 0;
        }
        let Ok(rd) = fs::read_dir(dir) else {
            return 0;
        };
        let mut total = 0_u64;
        for entry in rd.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                total = total.saturating_add(Self::dir_size_bytes(&path));
            } else if meta.is_file() {
                total = total.saturating_add(meta.len());
            }
        }
        total
    }

    /// Build a [`StorageBudgetDto`] from observed bucket sizes.
    #[must_use]
    pub fn evaluate(
        prometheus_bytes: u64,
        nats_tf_logs_bytes: u64,
        zstd_archive_bytes: u64,
        tempo_bytes: u64,
        now: DateTime<Utc>,
    ) -> StorageBudgetDto {
        let total_bytes = prometheus_bytes
            .saturating_add(nats_tf_logs_bytes)
            .saturating_add(zstd_archive_bytes)
            .saturating_add(tempo_bytes);
        let cap_bytes = OBSERVABILITY_STORAGE_CAP_BYTES;
        let utilization_pct = (total_bytes as f64 / cap_bytes as f64) * 100.0;
        StorageBudgetDto {
            prometheus_bytes,
            nats_tf_logs_bytes,
            zstd_archive_bytes,
            tempo_bytes,
            total_bytes,
            cap_bytes,
            utilization_pct,
            within_cap: total_bytes <= cap_bytes,
            auto_trim_recommended: utilization_pct >= 90.0,
            audited_at: now,
        }
    }
}

/// Exported dual-scrubbed support bundle payload & integrity digest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportedSupportBundle {
    /// Final dual-scrubbed JSON bytes (`<= 10 MiB`).
    pub json_bytes: Vec<u8>,
    /// BLAKE3 hex digest of `json_bytes` (exposed in `X-Bundle-Blake3`).
    pub blake3_hex: String,
    /// Number of log entries retained after size bounding.
    pub included_logs: usize,
}

/// Service health entry embedded inside a diagnostic support bundle and `/api/v1/monitor/health`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceHealthSummary {
    /// Service identifier.
    pub service: String,
    /// Status (`HEALTHY`, `ARMED`, `IP OK`, `DEGRADED`, `PAUSED`, `STANDBY`, `OFFLINE`).
    pub status: String,
    /// Last check latency in ms.
    pub latency_ms: u32,
    /// Plain-English display name shown in the UI fleet grid.
    #[serde(default)]
    pub display_name: String,
    /// Service tier (`core`, `trading`, `infra`, `observability`).
    #[serde(default)]
    pub tier: String,
    /// Concise plain-English telemetry detail.
    #[serde(default)]
    pub detail: String,
}

/// Dual-scrubbed `<= 10 MiB` support bundle exporter (`POST /api/v1/monitor/export-bundle`).
#[derive(Clone, Copy, Debug, Default)]
pub struct SupportBundleExporter;

impl SupportBundleExporter {
    /// Aggregate service health, scrubbed logs, storage budget, active alerts, and recent trace
    /// IDs, execute a **second** full-payload [`SecretScrubber`] pass, truncate oldest logs if
    /// over `10 MiB`, and compute the canonical BLAKE3 digest.
    #[allow(clippy::too_many_arguments)]
    pub fn export_bundle(
        window_mins: u32,
        services: Vec<ServiceHealthSummary>,
        logs: Vec<LogEntry>,
        storage: StorageBudgetDto,
        alerts: Vec<ActiveAlertDto>,
        recent_trace_ids: Vec<String>,
        now: DateTime<Utc>,
    ) -> AppResult<ExportedSupportBundle> {
        Self::export_bundle_with_metrics(
            window_mins,
            services,
            logs,
            storage,
            alerts,
            recent_trace_ids,
            serde_json::json!({}),
            now,
        )
    }

    /// Variant of [`Self::export_bundle`] embedding a live metrics summary snapshot.
    #[allow(clippy::too_many_arguments)]
    pub fn export_bundle_with_metrics(
        window_mins: u32,
        services: Vec<ServiceHealthSummary>,
        mut logs: Vec<LogEntry>,
        storage: StorageBudgetDto,
        alerts: Vec<ActiveAlertDto>,
        recent_trace_ids: Vec<String>,
        metrics_snapshot: serde_json::Value,
        now: DateTime<Utc>,
    ) -> AppResult<ExportedSupportBundle> {
        let clamped_mins = window_mins.clamp(5, 180);
        // Pass 1: scrub every individual log message/field defensively even if bypassed upstream
        for entry in &mut logs {
            entry.message = SecretScrubber::scrub(&entry.message).to_string();
            for val in entry.fields.values_mut() {
                *val = SecretScrubber::scrub(val).to_string();
            }
        }

        loop {
            let payload = serde_json::json!({
                "schema_version": "truefill.support_bundle.v1",
                "generated_at": now.to_rfc3339(),
                "window_mins": clamped_mins,
                "services": &services,
                "storage": &storage,
                "metrics_snapshot": &metrics_snapshot,
                "active_alerts": &alerts,
                "recent_trace_ids": &recent_trace_ids,
                "logs": &logs,
            });
            let serialized = serde_json::to_string(&payload)
                .map_err(|e| AppError::Internal(format!("bundle serialize failed: {e}")))?;
            // Pass 2: full-string redaction guarantees 0/14 canary survival
            let double_scrubbed = SecretScrubber::scrub(&serialized).to_string();
            let bytes = double_scrubbed.into_bytes();
            if bytes.len() <= SUPPORT_BUNDLE_MAX_BYTES || logs.is_empty() {
                if bytes.len() > SUPPORT_BUNDLE_MAX_BYTES {
                    return Err(AppError::Internal(
                        "support bundle exceeded 10 MiB even after log truncation".to_string(),
                    ));
                }
                let blake3_hex = blake3::hash(&bytes).to_hex().to_string();
                return Ok(ExportedSupportBundle {
                    json_bytes: bytes,
                    blake3_hex,
                    included_logs: logs.len(),
                });
            }
            // Drop oldest half of logs cleanly until <= 10 MiB
            let drop_n = (logs.len() / 2).max(1);
            logs.drain(0..drop_n);
        }
    }
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn dual_scrubbed_bundle_zero_of_12_canaries_10mib_cap_blake3_and_storage_math() {
        let now = Utc::now();
        let budget =
            StorageCapAuditor::evaluate(400_000_000, 100_000_000, 150_000_000, 100_000_000, now);
        assert!(budget.within_cap);
        assert!(!budget.auto_trim_recommended);
        assert_eq!(budget.total_bytes, 750_000_000);

        let high =
            StorageCapAuditor::evaluate(512_000_000, 256_000_000, 256_000_000, 240_000_000, now);
        assert!(high.within_cap);
        assert!(high.auto_trim_recommended);

        let jwt_c = [
            "Bearer ",
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9",
            ".",
            "eyJzdWIiOiJ0ZXN0In0",
            ".",
            "canarysig01",
        ]
        .concat();
        let hvs_c = ["x-vault-token=", "hvs", ".CAESIJCanaryVaultToken10"].concat();
        let sk_c = ["sk_", "live_", "canary_key_123456789012"].concat();
        let canaries = [
            jwt_c.as_str(),
            "api_key=DHAN_CANARY_KEY_02",
            "api_secret=DHAN_CANARY_SEC_03",
            "totp_seed=JBSWY3DPEHPK3PXP",
            "password=OwnerCanaryPassword05!",
            "access_token=KITE_CANARY_TOK_06",
            "secret=FYERS_CANARY_SEC_07",
            "ABCDE1234F",
            "token=TG_BOT_CANARY_09",
            hvs_c.as_str(),
            "refresh_token=TF_REF_CANARY_11",
            sk_c.as_str(),
        ];

        let logs: Vec<LogEntry> = canaries
            .iter()
            .enumerate()
            .map(|(i, c)| LogEntry {
                seq: i as u64,
                ts: now,
                service: "api-gateway".to_string(),
                level: "INFO".to_string(),
                target: "test".to_string(),
                message: format!("event {i} payload {c}"),
                trace_id: Some("0af7651916cd43dd8448eb211c80319c".to_string()),
                fields: BTreeMap::new(),
            })
            .collect();

        let bundle = SupportBundleExporter::export_bundle(
            30,
            vec![ServiceHealthSummary {
                service: "api-gateway".to_string(),
                status: "HEALTHY".to_string(),
                latency_ms: 4,
                display_name: "API Gateway".to_string(),
                tier: "core".to_string(),
                detail: "HTTP/WS proxy".to_string(),
            }],
            logs,
            budget,
            Vec::new(),
            vec!["0af7651916cd43dd8448eb211c80319c".to_string()],
            now,
        )
        .unwrap();

        assert!(bundle.json_bytes.len() <= SUPPORT_BUNDLE_MAX_BYTES);
        assert_eq!(
            bundle.blake3_hex,
            blake3::hash(&bundle.json_bytes).to_hex().to_string()
        );
        let text = String::from_utf8_lossy(&bundle.json_bytes);
        let sk_needle = ["sk", "_live_canary_key_123456789012"].concat();
        for needle in [
            "canarysig01",
            "DHAN_CANARY_KEY_02",
            "DHAN_CANARY_SEC_03",
            "JBSWY3DPEHPK3PXP",
            "OwnerCanaryPassword05!",
            "KITE_CANARY_TOK_06",
            "FYERS_CANARY_SEC_07",
            "ABCDE1234F",
            "TG_BOT_CANARY_09",
            "CanaryVaultToken10",
            "TF_REF_CANARY_11",
            sk_needle.as_str(),
        ] {
            assert!(
                !text.contains(needle),
                "canary `{needle}` leaked in support bundle"
            );
        }
    }
}
