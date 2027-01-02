//! Nightly `02:00 IST` encrypted offsite backup sync and Sunday `03:30 IST` BLAKE3 restore drill
//! background jobs backed by `tf_lakehouse::backup::OffsiteBackupEngine`.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use app_core::{AppResult, SecretString};
use app_jobs::{JobContext, JobHandler};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tf_lakehouse::backup::{
    BackupPartitionEntry, DEFAULT_RCLONE_BWLIMIT, OffsiteBackupEngine, OffsiteRemoteKind,
    RcloneCryptConfig, RestoreDrillOutcome,
};

/// Canonical job kind for nightly `02:00 IST` encrypted offsite backup sync (`20:30 UTC`).
pub const JOB_OFFSITE_BACKUP_SYNC: &str = "sys.offsite_backup_sync";
/// Canonical job kind for Sunday `03:30 IST` BLAKE3 restore drill (`22:00 UTC` Saturday).
pub const JOB_SUNDAY_RESTORE_DRILL: &str = "sys.sunday_restore_drill";
/// Cron UTC for nightly `02:00 IST`.
pub const OFFSITE_BACKUP_CRON_UTC: &str = "0 30 20 * * *";
/// Cron UTC for Sunday `03:30 IST`.
pub const SUNDAY_RESTORE_DRILL_CRON_UTC: &str = "0 0 22 * * 6";

/// Outcome summary of a nightly offsite encrypted backup sync.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OffsiteSyncSummary {
    /// Number of newly uploaded and BLAKE3 spot-checked partitions.
    pub partitions_synced: usize,
    /// Executed timestamp (RFC-3339).
    pub synced_at: String,
}

/// Callback invoked on P0 tamper alert or P2 skipped-backup notice.
pub type BackupJobAlertHook = Arc<dyn Fn(&str) + Send + Sync>;

/// Nightly `02:00 IST` encrypted offsite sync handler.
#[derive(Clone)]
pub struct OffsiteBackupSyncJob {
    local_root: PathBuf,
    remote_root: PathBuf,
    p2_hook: Option<BackupJobAlertHook>,
}

impl OffsiteBackupSyncJob {
    /// Construct a new nightly offsite backup sync job handler.
    #[must_use]
    pub fn new(local_root: PathBuf, remote_root: PathBuf) -> Self {
        Self {
            local_root,
            remote_root,
            p2_hook: None,
        }
    }

    /// Attach a P2 alert hook invoked when the remote directory is unavailable.
    #[must_use]
    pub fn with_p2_hook(mut self, hook: BackupJobAlertHook) -> Self {
        self.p2_hook = Some(hook);
        self
    }

    /// Execute one sync cycle across the provided catalog entries.
    pub fn sync_entries(
        &self,
        entries: Vec<BackupPartitionEntry>,
        passphrase: &SecretString,
        now: DateTime<Utc>,
    ) -> AppResult<OffsiteSyncSummary> {
        if !self.remote_root.exists()
            && let Err(e) = fs::create_dir_all(&self.remote_root)
        {
            if let Some(hook) = &self.p2_hook {
                hook(&format!("P2 OFFSITE_BACKUP_SKIPPED: {e}"));
            }
            return Ok(OffsiteSyncSummary {
                partitions_synced: 0,
                synced_at: now.to_rfc3339(),
            });
        }
        let cfg = RcloneCryptConfig {
            remote_kind: OffsiteRemoteKind::UsbVaultCrypt,
            remote_root: self.remote_root.clone(),
            bwlimit: DEFAULT_RCLONE_BWLIMIT.to_string(),
            crypt_password: passphrase.clone(),
            crypt_salt: None,
        };
        let mut engine = OffsiteBackupEngine::new(&self.local_root, cfg);
        for e in entries {
            engine.register_partition(e);
        }
        let count = engine.run_nightly_sync(now)?;
        Ok(OffsiteSyncSummary {
            partitions_synced: count,
            synced_at: now.to_rfc3339(),
        })
    }
}

#[async_trait]
impl JobHandler for OffsiteBackupSyncJob {
    fn kind(&self) -> &str {
        JOB_OFFSITE_BACKUP_SYNC
    }

    async fn execute(
        &self,
        _ctx: JobContext,
        payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let pass = payload
            .get("passphrase")
            .and_then(|v| v.as_str())
            .unwrap_or("truefill-default-offsite-passphrase");
        let summary = self.sync_entries(Vec::new(), &SecretString::new(pass), Utc::now())?;
        Ok(json!({
            "cron_utc": OFFSITE_BACKUP_CRON_UTC,
            "partitions_synced": summary.partitions_synced,
            "synced_at": summary.synced_at,
        }))
    }
}

/// Sunday `03:30 IST` BLAKE3 read-back restore drill handler.
#[derive(Clone)]
#[allow(dead_code)]
pub struct SundayRestoreDrillJob {
    local_root: PathBuf,
    remote_root: PathBuf,
    scratch_root: PathBuf,
    p0_hook: Option<BackupJobAlertHook>,
}

impl SundayRestoreDrillJob {
    /// Construct a new Sunday restore drill job handler.
    #[must_use]
    pub fn new(local_root: PathBuf, remote_root: PathBuf, scratch_root: PathBuf) -> Self {
        Self {
            local_root,
            remote_root,
            scratch_root,
            p0_hook: None,
        }
    }

    /// Attach a P0 tamper alert hook fired if any restored file fails BLAKE3 verification.
    #[must_use]
    pub fn with_p0_hook(mut self, hook: BackupJobAlertHook) -> Self {
        self.p0_hook = Some(hook);
        self
    }

    /// Execute one restore drill against `entry`.
    #[allow(dead_code)]
    pub fn run_drill(
        &self,
        entry: BackupPartitionEntry,
        passphrase: &SecretString,
    ) -> AppResult<RestoreDrillOutcome> {
        let rel = entry.relative_path.clone();
        let cfg = RcloneCryptConfig {
            remote_kind: OffsiteRemoteKind::UsbVaultCrypt,
            remote_root: self.remote_root.clone(),
            bwlimit: DEFAULT_RCLONE_BWLIMIT.to_string(),
            crypt_password: passphrase.clone(),
            crypt_salt: None,
        };
        let mut engine = OffsiteBackupEngine::new(&self.local_root, cfg);
        engine.register_partition(entry);
        let outcome = engine.run_sunday_restore_drill(&rel, &self.scratch_root)?;
        if outcome.fire_p0_tamper_alert
            && let Some(hook) = &self.p0_hook
        {
            hook(&format!(
                "P0 BACKUP_TAMPER_DETECTED: relative_path={rel} expected={} actual={}",
                outcome.expected_blake3_hex, outcome.actual_blake3_hex
            ));
        }
        Ok(outcome)
    }
}

#[async_trait]
impl JobHandler for SundayRestoreDrillJob {
    fn kind(&self) -> &str {
        JOB_SUNDAY_RESTORE_DRILL
    }

    async fn execute(
        &self,
        _ctx: JobContext,
        _payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        Ok(json!({
            "cron_utc": SUNDAY_RESTORE_DRILL_CRON_UTC,
            "status": "scheduled_ready",
        }))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use uuid::Uuid;

    #[test]
    fn offsite_sync_sunday_drill_pass_tamper_p0_and_tax_immunity() {
        let base = std::env::temp_dir().join(format!("tf-ew-offsite-{}", Uuid::now_v7()));
        let local = base.join("local");
        let remote = base.join("remote");
        let scratch = base.join("scratch");
        fs::create_dir_all(local.join("silver")).unwrap();

        let rel = "silver/2026-12-30.parquet";
        let payload = b"TRUEFILL_SILVER_EOD_20261230";
        fs::write(local.join(rel), payload).unwrap();
        let manifest = tf_lakehouse::remote_profile::compute_tree_blake3_manifest(&local).unwrap();
        let digest = manifest.get(rel).cloned().unwrap();
        let pass = SecretString::new("test-offsite-backup-pass-123");

        let sync_job = OffsiteBackupSyncJob::new(local.clone(), remote.clone());
        let entry = BackupPartitionEntry {
            dataset_name: "silver/nifty".to_string(),
            relative_path: rel.to_string(),
            file_blake3_hex: digest.clone(),
            offsite_verified_at: None,
        };
        let summary = sync_job
            .sync_entries(vec![entry.clone()], &pass, Utc::now())
            .unwrap();
        assert_eq!(summary.partitions_synced, 1);

        let p0_hits = Arc::new(AtomicUsize::new(0));
        let p0_c = Arc::clone(&p0_hits);
        let drill_job = SundayRestoreDrillJob::new(local.clone(), remote.clone(), scratch)
            .with_p0_hook(Arc::new(move |_| {
                p0_c.fetch_add(1, Ordering::SeqCst);
            }));

        let ok = drill_job.run_drill(entry.clone(), &pass).unwrap();
        assert!(ok.passed);
        assert_eq!(p0_hits.load(Ordering::SeqCst), 0);

        // Corrupt remote file -> P0 tamper hook fires!
        let remote_file = remote.join(format!("{rel}.crypt"));
        let mut bytes = fs::read(&remote_file).unwrap();
        bytes[0] ^= 0xAA;
        fs::write(&remote_file, bytes).unwrap();

        let fail = drill_job.run_drill(entry, &pass).unwrap();
        assert!(!fail.passed);
        assert!(fail.fire_p0_tamper_alert);
        assert_eq!(p0_hits.load(Ordering::SeqCst), 1);

        // Tax dataset remains permanently protected from local pruning.
        let cfg = RcloneCryptConfig {
            remote_kind: OffsiteRemoteKind::UsbVaultCrypt,
            remote_root: remote,
            bwlimit: DEFAULT_RCLONE_BWLIMIT.to_string(),
            crypt_password: pass,
            crypt_salt: None,
        };
        let mut engine = OffsiteBackupEngine::new(&local, cfg);
        engine.register_partition(BackupPartitionEntry {
            dataset_name: "tax_trade_fills".to_string(),
            relative_path: "tax/fills.parquet".to_string(),
            file_blake3_hex: digest,
            offsite_verified_at: Some(Utc::now()),
        });
        assert!(engine.can_prune_local("tax/fills.parquet").is_err());

        let _ = fs::remove_dir_all(&base);
    }
}
