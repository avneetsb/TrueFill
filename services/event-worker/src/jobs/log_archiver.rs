//! C26 capped Zstd-19 rolling log archive worker & hourly trimmer (`tf-p5-f4-t04`).
//!
//! Batches scrubbed `TF_LOGS` JSONL entries into hourly `zstd(19)` `.jsonl.zst` archive
//! segments using atomic temp-file write + rename under `config.tf_log_archive_dir`, prunes
//! files older than `14 days` OR oldest files whenever cumulative bytes exceed `256 MiB`
//! (`268_435_456` B), and records storage totals for `monitor_storage_audits`.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use app_core::{AppError, AppResult};
use app_jobs::{JobContext, JobHandler};
use app_telemetry::log_layer::LogEntry;
use app_telemetry::support_bundle::{StorageBudgetDto, StorageCapAuditor};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Hard rolling Zstd-19 archive directory cap (`256 MiB` = `268_435_456` bytes).
pub const ARCHIVE_MAX_BYTES: u64 = 268_435_456;
/// Maximum archive age in days (`14 days`).
pub const ARCHIVE_MAX_AGE_DAYS: u64 = 14;
/// Zstd compression level (`19` for ~15:1–20:1 structured JSONL compression).
#[allow(dead_code)]
pub const ZSTD_ARCHIVE_LEVEL: i32 = 19;

/// Report produced by a trim / audit pass (`monitor_storage_audits`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArchiveTrimReport {
    /// Number of `.jsonl.zst` files deleted due to age (`> 14d`) or cap (`> 256 MiB`).
    pub files_pruned: usize,
    /// Bytes freed during this pass.
    pub bytes_freed: u64,
    /// Remaining archive bytes after trimming (`<= cap_bytes`).
    pub remaining_archive_bytes: u64,
    /// Computed 1.28 GB observability storage audit snapshot.
    pub storage_audit: StorageBudgetDto,
}

/// Write a batch of scrubbed [`LogEntry`] lines into an hourly `zstd(19)` `.jsonl.zst` segment
/// atomically (write `.tmp` -> rename).
#[allow(dead_code)]
pub fn write_hourly_zstd_segment(
    archive_dir: &Path,
    bucket_hour: DateTime<Utc>,
    entries: &[LogEntry],
) -> AppResult<PathBuf> {
    fs::create_dir_all(archive_dir)
        .map_err(|e| AppError::Internal(format!("create log archive dir failed: {e}")))?;
    let mut jsonl = Vec::new();
    for entry in entries {
        let line = serde_json::to_string(entry)
            .map_err(|e| AppError::Internal(format!("serialize log entry: {e}")))?;
        jsonl.extend_from_slice(line.as_bytes());
        jsonl.push(b'\n');
    }

    let compressed = zstd::bulk::compress(&jsonl, ZSTD_ARCHIVE_LEVEL)
        .map_err(|e| AppError::Internal(format!("zstd(19) compress failed: {e}")))?;
    let filename = format!("tf-logs-{}.jsonl.zst", bucket_hour.format("%Y%m%d-%H%M%S"));
    let final_path = archive_dir.join(&filename);
    let tmp_path = archive_dir.join(format!(".{filename}.tmp"));

    {
        let mut f = File::create(&tmp_path)
            .map_err(|e| AppError::Internal(format!("create temp archive segment failed: {e}")))?;
        f.write_all(&compressed)
            .map_err(|e| AppError::Internal(format!("write temp archive segment failed: {e}")))?;
        f.sync_all()
            .map_err(|e| AppError::Internal(format!("sync temp archive segment failed: {e}")))?;
    }
    fs::rename(&tmp_path, &final_path)
        .map_err(|e| AppError::Internal(format!("atomic rename archive segment failed: {e}")))?;
    Ok(final_path)
}

/// Read and decompress a `.jsonl.zst` archive segment into [`LogEntry`] lines.
#[allow(dead_code)]
pub fn read_zstd_segment(path: &Path) -> AppResult<Vec<LogEntry>> {
    let mut f =
        File::open(path).map_err(|e| AppError::Internal(format!("open archive failed: {e}")))?;
    let mut compressed = Vec::new();
    f.read_to_end(&mut compressed)
        .map_err(|e| AppError::Internal(format!("read archive failed: {e}")))?;
    let decoded = zstd::stream::decode_all(&compressed[..])
        .map_err(|e| AppError::Internal(format!("zstd decode failed: {e}")))?;
    let text = String::from_utf8(decoded)
        .map_err(|e| AppError::Internal(format!("utf8 decode failed: {e}")))?;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let entry: LogEntry = serde_json::from_str(line)
            .map_err(|e| AppError::Internal(format!("parse archived log line: {e}")))?;
        out.push(entry);
    }
    Ok(out)
}

/// Idempotent hourly trimmer enforcing BOTH `<= max_age_days` (`14 d`) AND cumulative size
/// `<= max_bytes` (`256 MiB`), deleting oldest `.jsonl.zst` segments first.
pub fn trim_log_archive_dir(
    archive_dir: &Path,
    max_bytes: u64,
    max_age_days: u64,
    prometheus_bytes: u64,
    nats_tf_logs_bytes: u64,
    tempo_bytes: u64,
) -> AppResult<ArchiveTrimReport> {
    if !archive_dir.exists() {
        let audit = StorageCapAuditor::evaluate(
            prometheus_bytes,
            nats_tf_logs_bytes,
            0,
            tempo_bytes,
            Utc::now(),
        );
        return Ok(ArchiveTrimReport {
            files_pruned: 0,
            bytes_freed: 0,
            remaining_archive_bytes: 0,
            storage_audit: audit,
        });
    }

    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(max_age_days.saturating_mul(86_400)))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let mut segments: Vec<(PathBuf, u64, SystemTime, String)> = Vec::new();
    for entry in fs::read_dir(archive_dir)
        .map_err(|e| AppError::Internal(format!("read archive dir failed: {e}")))?
        .flatten()
    {
        let path = entry.path();
        let Some(name) = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(ToString::to_string)
        else {
            continue;
        };
        if !name.ends_with(".jsonl.zst") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        segments.push((path, meta.len(), modified, name));
    }

    // Deterministic oldest-first order (by mtime, then lexicographical timestamp filename)
    segments.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.3.cmp(&b.3)));

    let mut files_pruned = 0_usize;
    let mut bytes_freed = 0_u64;
    let mut kept = Vec::new();
    for (path, len, modified, name) in segments {
        if modified < cutoff {
            if fs::remove_file(&path).is_ok() {
                files_pruned += 1;
                bytes_freed = bytes_freed.saturating_add(len);
            }
        } else {
            kept.push((path, len, modified, name));
        }
    }

    let mut remaining: u64 = kept.iter().map(|s| s.1).sum();
    for (path, len, _, _) in kept {
        if remaining <= max_bytes {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            files_pruned += 1;
            bytes_freed = bytes_freed.saturating_add(len);
            remaining = remaining.saturating_sub(len);
        }
    }

    let storage_audit = StorageCapAuditor::evaluate(
        prometheus_bytes,
        nats_tf_logs_bytes,
        remaining,
        tempo_bytes,
        Utc::now(),
    );
    Ok(ArchiveTrimReport {
        files_pruned,
        bytes_freed,
        remaining_archive_bytes: remaining,
        storage_audit,
    })
}

/// Registered `event-worker` `JobHandler` (`sys.c26_log_archiver_trim`).
pub struct LogArchiverJobHandler {
    archive_dir: PathBuf,
    max_bytes: u64,
}

impl LogArchiverJobHandler {
    /// Create a new [`LogArchiverJobHandler`] bound to `config.tf_log_archive_dir`.
    #[must_use]
    pub fn new(archive_dir: PathBuf) -> Self {
        Self {
            archive_dir,
            max_bytes: ARCHIVE_MAX_BYTES,
        }
    }
}

#[async_trait]
impl JobHandler for LogArchiverJobHandler {
    fn kind(&self) -> &str {
        "sys.c26_log_archiver_trim"
    }

    async fn execute(
        &self,
        _ctx: JobContext,
        _payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let report = trim_log_archive_dir(
            &self.archive_dir,
            self.max_bytes,
            ARCHIVE_MAX_AGE_DAYS,
            0,
            0,
            0,
        )?;
        if report.storage_audit.auto_trim_recommended {
            tracing::warn!(
                utilization_pct = report.storage_audit.utilization_pct,
                "C26 observability storage reached >= 90% of 1.28 GB cap (P2 alert)"
            );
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

    #[test]
    fn zstd19_roundtrip_strict_cap_pruning_and_storage_audit() {
        let dir =
            std::env::temp_dir().join(format!("tf_c26_archive_test_{}", uuid::Uuid::now_v7()));
        let now = Utc::now();

        // 1. Write 4 synthetic hourly zstd(19) segments with unique non-compressible payloads
        let mut paths = Vec::new();
        for h in 0..4_i64 {
            let entries: Vec<LogEntry> = (0..120)
                .map(|i| LogEntry {
                    seq: (h * 1000 + i) as u64,
                    ts: now - ChronoDuration::hours(4 - h),
                    service: "api-gateway".to_string(),
                    level: "INFO".to_string(),
                    target: "c26".to_string(),
                    message: format!("segment-{h}-line-{i}-uid-{}", uuid::Uuid::new_v4()),
                    trace_id: None,
                    fields: BTreeMap::new(),
                })
                .collect();
            let p = write_hourly_zstd_segment(&dir, now - ChronoDuration::hours(4 - h), &entries)
                .unwrap();
            let decoded = read_zstd_segment(&p).unwrap();
            assert_eq!(decoded.len(), 120);
            assert_eq!(decoded[0].seq, entries[0].seq);
            paths.push(p);
        }

        let before_bytes = StorageCapAuditor::dir_size_bytes(&dir);
        assert!(before_bytes > 0);

        // 2. Enforce strict synthetic cap smaller than 4 segments -> prunes oldest back <= cap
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

        // Idempotent second run deletes 0 more files
        let second =
            trim_log_archive_dir(&dir, synthetic_cap, 14, 100_000, 50_000, 25_000).unwrap();
        assert_eq!(second.files_pruned, 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
