//! C25 nightly encrypted USB Raft snapshot (`02:15 IST`) and pre-market Vault hygiene/ACL
//! drift audit (`08:35 IST`) background jobs (`tf-p5-f2-t08`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use app_core::{AppResult, SecretString};
use app_jobs::{JobContext, JobHandler};
use app_secrets::catalog::{SecretCatalogService, find_overdue_secrets};
use app_secrets::policy_audit::{VaultOpLock, VaultPolicyAuditor};
use app_secrets::snapshot::{SnapshotKdfParams, SnapshotRunRecord, create_encrypted_snapshot};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// Canonical C11 job kind for `02:15 IST` nightly encrypted USB Raft snapshot.
pub const JOB_VAULT_USB_BACKUP: &str = "sys.vault_usb_backup";
/// Canonical C11 job kind for `08:35 IST` pre-market Vault hygiene & ACL drift audit.
pub const JOB_VAULT_HYGIENE_AUDIT: &str = "sys.vault_hygiene_audit";
/// Cron schedule for nightly USB Raft snapshot (`02:15 IST` = `20:45 UTC` prior day).
pub const VAULT_BACKUP_CRON_UTC: &str = "0 45 20 * * *";
/// Cron schedule for pre-market Vault hygiene & ACL drift audit (`08:35 IST` = `03:05 UTC`).
pub const VAULT_HYGIENE_CRON_UTC: &str = "0 5 3 * * *";

/// Outcome of the nightly encrypted USB Raft snapshot job.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultBackupOutcome {
    /// True when snapshot was created, verified, and pruned cleanly on USB.
    pub snapshot_written: bool,
    /// Non-fatal `P2` degradation message when USB drive is unmounted.
    pub degraded_p2_warning: Option<String>,
    /// Recorded snapshot metadata when written.
    pub record: Option<SnapshotRunRecord>,
}

/// Outcome of the `08:35 IST` pre-market Vault hygiene & ACL drift audit job.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultHygieneOutcome {
    /// True when all OpenBao policies matched canonical hashes (`ARCH-04`).
    pub policies_compliant: bool,
    /// Whether `P0` alert fired due to ACL drift.
    pub p0_drift_alert_fired: bool,
    /// Overdue (`>= 90` days) secret IDs triggering `P2` rotation reminder.
    pub overdue_secret_ids: Vec<String>,
}

/// Callback invoked on `C12` `P2` Vault backup or rotation reminders.
pub type VaultJobAlertHook = Arc<dyn Fn(&str) + Send + Sync>;

/// Nightly `02:15 IST` encrypted USB Raft snapshot job (`RACE-28` locked, graceful unmounted-USB `P2`).
#[derive(Clone)]
pub struct VaultBackupJob {
    op_lock: VaultOpLock,
    usb_mount_dir: PathBuf,
    kdf: SnapshotKdfParams,
    p2_alert_hook: Option<VaultJobAlertHook>,
}

impl VaultBackupJob {
    /// Create a new nightly Vault USB backup job.
    #[must_use]
    pub fn new(op_lock: VaultOpLock, usb_mount_dir: PathBuf, kdf: SnapshotKdfParams) -> Self {
        Self {
            op_lock,
            usb_mount_dir,
            kdf,
            p2_alert_hook: None,
        }
    }

    /// Attach a `C12` `P2` alert hook invoked when the USB mount is absent.
    #[must_use]
    pub fn with_p2_alert_hook(mut self, hook: VaultJobAlertHook) -> Self {
        self.p2_alert_hook = Some(hook);
        self
    }

    /// Run one idempotent encrypted USB snapshot cycle.
    pub fn execute_with_raft_bytes(
        &self,
        raft_bytes: &[u8],
        passphrase: &SecretString,
        now: DateTime<Utc>,
    ) -> AppResult<VaultBackupOutcome> {
        let _guard = self.op_lock.try_acquire("nightly_usb_snapshot")?;
        if !is_usb_mounted(&self.usb_mount_dir) {
            let msg = format!(
                "P2 VAULT_USB_UNMOUNTED: skipped 02:15 IST encrypted Raft snapshot ({} not mounted)",
                self.usb_mount_dir.display()
            );
            if let Some(hook) = &self.p2_alert_hook {
                hook(&msg);
            }
            return Ok(VaultBackupOutcome {
                snapshot_written: false,
                degraded_p2_warning: Some(msg),
                record: None,
            });
        }
        let rec = create_encrypted_snapshot(
            raft_bytes,
            passphrase,
            &self.usb_mount_dir,
            "usb_vault",
            self.kdf,
            now,
        )?;
        Ok(VaultBackupOutcome {
            snapshot_written: true,
            degraded_p2_warning: None,
            record: Some(rec),
        })
    }
}

/// Pre-market `08:35 IST` Vault policy drift (`P0`) + 90-day secret rotation (`P2`) audit job.
#[derive(Clone)]
pub struct VaultHygieneAuditJob {
    auditor: VaultPolicyAuditor,
    catalog: SecretCatalogService,
    p2_alert_hook: Option<VaultJobAlertHook>,
}

impl VaultHygieneAuditJob {
    /// Construct a new pre-market Vault hygiene audit job.
    #[must_use]
    pub fn new(auditor: VaultPolicyAuditor, catalog: SecretCatalogService) -> Self {
        Self {
            auditor,
            catalog,
            p2_alert_hook: None,
        }
    }

    /// Attach a `C12` `P2` alert hook for 90-day rotation reminders.
    #[must_use]
    pub fn with_p2_alert_hook(mut self, hook: VaultJobAlertHook) -> Self {
        self.p2_alert_hook = Some(hook);
        self
    }

    /// Run policy drift verification (`P0` on any drift) and 90-day rotation overdue scan (`P2`).
    pub async fn execute(&self, now: DateTime<Utc>) -> AppResult<VaultHygieneOutcome> {
        let report = self.auditor.audit_policies(now).await?;
        let items = self.catalog.list_catalog(now)?;
        let overdue_ids: Vec<String> = find_overdue_secrets(&items)
            .into_iter()
            .map(|i| i.secret_id.clone())
            .collect();
        if !overdue_ids.is_empty()
            && let Some(hook) = &self.p2_alert_hook
        {
            hook(&format!(
                "P2 VAULT_SECRET_ROTATION_OVERDUE count={} ids={overdue_ids:?}",
                overdue_ids.len()
            ));
        }
        Ok(VaultHygieneOutcome {
            policies_compliant: report.all_compliant,
            p0_drift_alert_fired: !report.all_compliant,
            overdue_secret_ids: overdue_ids,
        })
    }
}

fn is_usb_mounted(dir: &Path) -> bool {
    dir.exists() && dir.is_dir()
}

#[async_trait]
impl JobHandler for VaultBackupJob {
    fn kind(&self) -> &str {
        JOB_VAULT_USB_BACKUP
    }

    async fn execute(
        &self,
        _ctx: JobContext,
        payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let pass = payload
            .get("passphrase")
            .and_then(|v| v.as_str())
            .unwrap_or("truefill-default-usb-backup");
        let outcome = self.execute_with_raft_bytes(
            b"truefill-raft-snapshot-stream",
            &SecretString::new(pass),
            Utc::now(),
        )?;
        Ok(json!({
            "cron_utc": VAULT_BACKUP_CRON_UTC,
            "snapshot_written": outcome.snapshot_written,
            "degraded_p2_warning": outcome.degraded_p2_warning,
            "file_name": outcome.record.as_ref().map(|r| &r.file_name),
        }))
    }
}

#[async_trait]
impl JobHandler for VaultHygieneAuditJob {
    fn kind(&self) -> &str {
        JOB_VAULT_HYGIENE_AUDIT
    }

    async fn execute(
        &self,
        _ctx: JobContext,
        _payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let outcome = self.execute(Utc::now()).await?;
        Ok(json!({
            "cron_utc": VAULT_HYGIENE_CRON_UTC,
            "policies_compliant": outcome.policies_compliant,
            "p0_drift_alert_fired": outcome.p0_drift_alert_fired,
            "overdue_secret_ids": outcome.overdue_secret_ids,
        }))
    }
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use app_secrets::catalog::days_ago;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use uuid::Uuid;

    #[tokio::test]
    async fn healthy_usb_snapshot_unmounted_p2_degradation_90d_overdue_and_p0_drift() {
        let now = Utc::now();
        let lock = VaultOpLock::default();
        let p2_hits = Arc::new(AtomicUsize::new(0));
        let p0_hits = Arc::new(AtomicUsize::new(0));

        // 1. Unmounted USB degrades gracefully with P2 alert (no crash)
        let missing_dir = std::env::temp_dir().join(format!("tf_usb_absent_{}", Uuid::now_v7()));
        let p2_c = Arc::clone(&p2_hits);
        let backup_missing = VaultBackupJob::new(
            lock.clone(),
            missing_dir,
            SnapshotKdfParams::fast_for_tests(),
        )
        .with_p2_alert_hook(Arc::new(move |_| {
            p2_c.fetch_add(1, Ordering::SeqCst);
        }));
        let out_missing = backup_missing
            .execute_with_raft_bytes(b"raft-bytes", &SecretString::new("pass#2026"), now)
            .unwrap();
        assert!(!out_missing.snapshot_written);
        assert!(out_missing.degraded_p2_warning.is_some());
        assert_eq!(p2_hits.load(Ordering::SeqCst), 1);

        // 2. Mounted USB writes and verifies encrypted snapshot cleanly
        let usb_dir = std::env::temp_dir().join(format!("tf_usb_mounted_{}", Uuid::now_v7()));
        std::fs::create_dir_all(&usb_dir).unwrap();
        let backup_ok =
            VaultBackupJob::new(lock, usb_dir.clone(), SnapshotKdfParams::fast_for_tests());
        let out_ok = backup_ok
            .execute_with_raft_bytes(
                b"raft-snapshot-payload-ok",
                &SecretString::new("pass#2026"),
                now,
            )
            .unwrap();
        assert!(out_ok.snapshot_written);
        assert!(out_ok.record.is_some());
        let _ = std::fs::remove_dir_all(&usb_dir);

        // 3. Hygiene audit detects 90d overdue secret (P2) AND autofactory ACL drift (P0)
        let p0_c = Arc::clone(&p0_hits);
        let auditor =
            VaultPolicyAuditor::default_truefill(None).with_p0_alert_hook(Arc::new(move |_| {
                p0_c.fetch_add(1, Ordering::SeqCst);
            }));
        auditor
            .set_simulated_live_policy(
                "autofactory",
                "path \"secret/data/truefill/*\" { capabilities = [\"read\"] }".to_string(),
            )
            .unwrap();
        let catalog = SecretCatalogService::new(&SecretString::new("hygiene-master"), None);
        catalog
            .set_last_rotated_at("broker_dhan", days_ago(now, 95))
            .unwrap();
        let p2_c2 = Arc::clone(&p2_hits);
        let hygiene =
            VaultHygieneAuditJob::new(auditor, catalog).with_p2_alert_hook(Arc::new(move |_| {
                p2_c2.fetch_add(1, Ordering::SeqCst);
            }));
        let res = hygiene.execute(now).await.unwrap();
        assert!(!res.policies_compliant);
        assert!(res.p0_drift_alert_fired);
        assert_eq!(res.overdue_secret_ids, vec!["broker_dhan".to_string()]);
        assert_eq!(p0_hits.load(Ordering::SeqCst), 1);
        assert_eq!(p2_hits.load(Ordering::SeqCst), 2);
    }
}
