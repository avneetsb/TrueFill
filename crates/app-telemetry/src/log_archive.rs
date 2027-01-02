//! Shared symlink-safe Zstd-19 rolling log archive & historical query engine (`tf-p5-f4-t04`).
//!
//! Used by both `event-worker` (hourly batch writer + trimmer) and `api-gateway` (historical log
//! query + on-demand `POST /api/v1/monitor/storage/trim` + support bundle export).

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use app_core::{AppError, AppResult};
use app_notify::scrubber::SecretScrubber;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::log_layer::LogEntry;
use crate::support_bundle::{StorageBudgetDto, StorageCapAuditor};

/// Hard rolling Zstd-19 archive directory cap (`256 MiB` = `268_435_456` bytes).
pub const ARCHIVE_MAX_BYTES: u64 = 268_435_456;
/// Target archive size when operator triggers `Trim Now` under `>= 90%` storage alert (`192 MiB`).
pub const ARCHIVE_AUTO_TRIM_TARGET_BYTES: u64 = 192 * 1024 * 1024;
/// Maximum archive age in days (`14 days`).
pub const ARCHIVE_MAX_AGE_DAYS: u64 = 14;
/// Zstd compression level (`19` for ~15:1–20:1 structured JSONL compression).
pub const ZSTD_ARCHIVE_LEVEL: i32 = 19;
/// Hard per-segment decompressed cap (`64 MiB`) preventing decompression bombs.
pub const MAX_DECOMPRESSED_SEGMENT_BYTES: u64 = 64 * 1024 * 1024;
/// Cleanup threshold for orphaned `.*.tmp` files from interrupted writes (`5 minutes`).
pub const STALE_TMP_MAX_AGE_SECS: u64 = 300;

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

fn ensure_non_symlink_dir(dir: &Path) -> AppResult<PathBuf> {
    if let Ok(meta) = fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() {
            return Err(AppError::Validation(
                "log archive directory must not be a symlink".to_string(),
            ));
        }
        if !meta.is_dir() {
            return Err(AppError::Validation(
                "log archive path exists and is not a directory".to_string(),
            ));
        }
    } else {
        fs::create_dir_all(dir)
            .map_err(|e| AppError::Internal(format!("create log archive dir failed: {e}")))?;
    }
    fs::canonicalize(dir)
        .map_err(|e| AppError::Internal(format!("canonicalize log archive dir failed: {e}")))
}

fn ensure_safe_segment_path(archive_dir: &Path, path: &Path) -> AppResult<PathBuf> {
    let root_canon = fs::canonicalize(archive_dir)
        .map_err(|e| AppError::Internal(format!("canonicalize archive root failed: {e}")))?;
    let meta = fs::symlink_metadata(path)
        .map_err(|e| AppError::Internal(format!("stat archive segment failed: {e}")))?;
    if meta.file_type().is_symlink() {
        return Err(AppError::Validation(
            "refusing to read symlinked archive segment".to_string(),
        ));
    }
    if !meta.is_file() {
        return Err(AppError::Validation(
            "archive segment is not a regular file".to_string(),
        ));
    }
    let canon = fs::canonicalize(path)
        .map_err(|e| AppError::Internal(format!("canonicalize archive segment failed: {e}")))?;
    if !canon.ancestors().any(|anc| anc == root_canon) {
        return Err(AppError::Validation(
            "archive segment escapes archive directory".to_string(),
        ));
    }
    Ok(canon)
}

/// Write a batch of scrubbed [`LogEntry`] lines into a unique `zstd(19)` `.jsonl.zst` segment
/// atomically (write `.tmp` -> `sync_all` -> `rename`).
pub fn write_hourly_zstd_segment(
    archive_dir: &Path,
    bucket_ts: DateTime<Utc>,
    entries: &[LogEntry],
) -> AppResult<PathBuf> {
    let root = ensure_non_symlink_dir(archive_dir)?;
    let mut jsonl = Vec::new();
    for entry in entries {
        let mut clean = entry.clone();
        clean.message = SecretScrubber::scrub(&clean.message).to_string();
        for val in clean.fields.values_mut() {
            *val = SecretScrubber::scrub(val).to_string();
        }
        let line = serde_json::to_string(&clean)
            .map_err(|e| AppError::Internal(format!("serialize log entry: {e}")))?;
        jsonl.extend_from_slice(line.as_bytes());
        jsonl.push(b'\n');
    }

    let compressed = zstd::bulk::compress(&jsonl, ZSTD_ARCHIVE_LEVEL)
        .map_err(|e| AppError::Internal(format!("zstd(19) compress failed: {e}")))?;
    let short_id = Uuid::now_v7().simple().to_string();
    let short_suffix = &short_id[short_id.len().saturating_sub(8)..];
    let filename = format!(
        "tf-logs-{}-{short_suffix}.jsonl.zst",
        bucket_ts.format("%Y%m%d-%H%M%S")
    );
    let final_path = root.join(&filename);
    let tmp_path = root.join(format!(".{filename}.tmp"));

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

/// Read and decompress a `.jsonl.zst` archive segment safely (rejects symlinks, escapes, and
/// outputs exceeding [`MAX_DECOMPRESSED_SEGMENT_BYTES`]).
pub fn read_zstd_segment(archive_dir: &Path, path: &Path) -> AppResult<Vec<LogEntry>> {
    let safe_path = ensure_safe_segment_path(archive_dir, path)?;
    let f = File::open(&safe_path)
        .map_err(|e| AppError::Internal(format!("open archive failed: {e}")))?;
    let decoder = zstd::stream::read::Decoder::new(f)
        .map_err(|e| AppError::Internal(format!("zstd decoder init failed: {e}")))?;
    let mut limited = decoder.take(MAX_DECOMPRESSED_SEGMENT_BYTES.saturating_add(1));
    let mut decoded = Vec::new();
    limited
        .read_to_end(&mut decoded)
        .map_err(|e| AppError::Internal(format!("zstd decode failed: {e}")))?;
    if decoded.len() as u64 > MAX_DECOMPRESSED_SEGMENT_BYTES {
        return Err(AppError::Validation(
            "archive segment exceeds maximum safe decompressed size (64 MiB)".to_string(),
        ));
    }
    let text = String::from_utf8(decoded)
        .map_err(|e| AppError::Internal(format!("utf8 decode failed: {e}")))?;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut entry: LogEntry = serde_json::from_str(line)
            .map_err(|e| AppError::Internal(format!("parse archived log line: {e}")))?;
        entry.message = SecretScrubber::scrub(&entry.message).to_string();
        for val in entry.fields.values_mut() {
            *val = SecretScrubber::scrub(val).to_string();
        }
        out.push(entry);
    }
    Ok(out)
}

/// Query archived `.jsonl.zst` segments newest-first matching optional filters, stopping once
/// `limit` (`1..=500`) entries are gathered.
#[allow(clippy::too_many_arguments)]
pub fn query_archive_logs(
    archive_dir: &Path,
    service: Option<&str>,
    level: Option<&str>,
    trace_id: Option<&str>,
    q: Option<&str>,
    since: Option<DateTime<Utc>>,
    limit: usize,
) -> Vec<LogEntry> {
    let cap = limit.clamp(1, 500);
    if !archive_dir.exists() {
        return Vec::new();
    }
    let Ok(rd) = fs::read_dir(archive_dir) else {
        return Vec::new();
    };

    let mut segments: Vec<(PathBuf, SystemTime, String)> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_name()?.to_str()?.to_string();
            if !name.ends_with(".jsonl.zst") || name.starts_with('.') {
                return None;
            }
            let meta = fs::symlink_metadata(&p).ok()?;
            if meta.file_type().is_symlink() || !meta.is_file() {
                return None;
            }
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            Some((p, modified, name))
        })
        .collect();

    // Newest first by filename timestamp (descending), then mtime.
    segments.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.1.cmp(&a.1)));

    let since_sys = since.and_then(|dt| {
        let secs = u64::try_from(dt.timestamp()).ok()?;
        SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(secs))
    });
    let q_lc = q
        .filter(|s| !s.trim().is_empty())
        .map(str::to_ascii_lowercase);
    let mut matches = Vec::new();

    for (seg_path, modified, _name) in segments {
        if matches.len() >= cap {
            break;
        }
        if let Some(cutoff) = since_sys
            && modified < cutoff
        {
            continue;
        }
        let Ok(entries) = read_zstd_segment(archive_dir, &seg_path) else {
            continue;
        };
        for entry in entries.into_iter().rev() {
            if matches_log_filter(&entry, service, level, trace_id, q_lc.as_deref(), since) {
                matches.push(entry);
                if matches.len() >= cap {
                    break;
                }
            }
        }
    }
    matches
}

/// Shared filter predicate for RAM ring and Zstd-19 archive queries.
#[must_use]
pub fn matches_log_filter(
    entry: &LogEntry,
    service: Option<&str>,
    level: Option<&str>,
    trace_id: Option<&str>,
    q_lc: Option<&str>,
    since: Option<DateTime<Utc>>,
) -> bool {
    service.is_none_or(|s| entry.service.eq_ignore_ascii_case(s))
        && level.is_none_or(|l| entry.level.eq_ignore_ascii_case(l))
        && trace_id.is_none_or(|t| entry.trace_id.as_deref() == Some(t))
        && since.is_none_or(|dt| entry.ts >= dt)
        && q_lc.is_none_or(|needle| {
            entry.message.to_ascii_lowercase().contains(needle)
                || entry.target.to_ascii_lowercase().contains(needle)
                || entry.service.to_ascii_lowercase().contains(needle)
                || entry
                    .trace_id
                    .as_deref()
                    .is_some_and(|t| t.to_ascii_lowercase().contains(needle))
        })
}

/// Idempotent trimmer enforcing stale `.tmp` cleanup, `<= max_age_days` (`14 d`), and cumulative
/// size `<= max_bytes` (`256 MiB`), deleting oldest `.jsonl.zst` segments first while skipping
/// symlinks safely.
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

    let root_meta = fs::symlink_metadata(archive_dir)
        .map_err(|e| AppError::Internal(format!("stat archive dir failed: {e}")))?;
    if root_meta.file_type().is_symlink() {
        return Err(AppError::Validation(
            "log archive directory must not be a symlink".to_string(),
        ));
    }

    let now_sys = SystemTime::now();
    let cutoff = now_sys
        .checked_sub(Duration::from_secs(max_age_days.saturating_mul(86_400)))
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let tmp_cutoff = now_sys
        .checked_sub(Duration::from_secs(STALE_TMP_MAX_AGE_SECS))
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
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_file() {
            continue;
        }
        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        if name.starts_with('.') && name.ends_with(".tmp") {
            if modified < tmp_cutoff {
                let _ = fs::remove_file(&path);
            }
            continue;
        }
        if !name.ends_with(".jsonl.zst") {
            continue;
        }
        segments.push((path, meta.len(), modified, name));
    }

    // Deterministic oldest-first order (by mtime, then lexicographical timestamp filename).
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

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use chrono::Duration as ChronoDuration;
    use std::collections::BTreeMap;

    #[test]
    fn zstd19_roundtrip_unique_names_filter_query_symlink_guard_and_cap_trim() {
        let dir =
            std::env::temp_dir().join(format!("tf_monitor_shared_archive_{}", Uuid::now_v7()));
        let now = Utc::now();

        // Two writes with identical timestamp produce distinct filenames (no overwrite)
        let e1 = LogEntry {
            seq: 1,
            ts: now - ChronoDuration::minutes(20),
            service: "api-gateway".to_string(),
            level: "WARN".to_string(),
            target: "gateway::auth".to_string(),
            message: "rate limit reached tf_access=SecretCookie9999".to_string(),
            trace_id: Some("trace001".to_string()),
            fields: BTreeMap::new(),
        };
        let e2 = LogEntry {
            seq: 2,
            ts: now - ChronoDuration::minutes(2),
            service: "event-worker".to_string(),
            level: "ERROR".to_string(),
            target: "worker::archiver".to_string(),
            message: "disk warning check".to_string(),
            trace_id: Some("trace002".to_string()),
            fields: BTreeMap::new(),
        };
        let p1 = write_hourly_zstd_segment(&dir, now, &[e1]).unwrap();
        let p2 = write_hourly_zstd_segment(&dir, now, &[e2]).unwrap();
        assert_ne!(p1, p2);

        // Secret scrubbed on write/read
        let dec1 = read_zstd_segment(&dir, &p1).unwrap();
        assert!(!dec1[0].message.contains("SecretCookie9999"));

        // Historical filtered queries work across segments
        let errs = query_archive_logs(
            &dir,
            Some("event-worker"),
            Some("ERROR"),
            None,
            None,
            None,
            50,
        );
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].seq, 2);

        let by_trace = query_archive_logs(&dir, None, None, Some("trace001"), None, None, 50);
        assert_eq!(by_trace.len(), 1);
        assert_eq!(by_trace[0].seq, 1);

        let recent_only = query_archive_logs(
            &dir,
            None,
            None,
            None,
            None,
            Some(now - ChronoDuration::minutes(5)),
            50,
        );
        assert_eq!(recent_only.len(), 1);
        assert_eq!(recent_only[0].seq, 2);

        // Symlink rejection check (Unix)
        #[cfg(unix)]
        {
            let link_path = dir.join("tf-logs-20990101-000000-evil.jsonl.zst");
            std::os::unix::fs::symlink("/etc/hosts", &link_path).unwrap();
            assert!(read_zstd_segment(&dir, &link_path).is_err());
            let _ = fs::remove_file(&link_path);
        }

        // Write 3 more incompressible segments and test cap pruning + idempotency
        for h in 0..3_i64 {
            let entries: Vec<LogEntry> = (0..80)
                .map(|i| LogEntry {
                    seq: (100 + h * 100 + i) as u64,
                    ts: now - ChronoDuration::hours(3 - h),
                    service: "api-gateway".to_string(),
                    level: "INFO".to_string(),
                    target: "monitor".to_string(),
                    message: format!("seg-{h}-line-{i}-{}", Uuid::new_v4()),
                    trace_id: None,
                    fields: BTreeMap::new(),
                })
                .collect();
            let _ = write_hourly_zstd_segment(&dir, now - ChronoDuration::hours(3 - h), &entries)
                .unwrap();
        }
        let before = StorageCapAuditor::dir_size_bytes(&dir);
        let cap = before / 2;
        let report = trim_log_archive_dir(&dir, cap, 14, 100_000, 50_000, 25_000).unwrap();
        assert!(report.files_pruned >= 1);
        assert!(report.remaining_archive_bytes <= cap);
        let second = trim_log_archive_dir(&dir, cap, 14, 100_000, 50_000, 25_000).unwrap();
        assert_eq!(second.files_pruned, 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
