//! C25 live OpenBao ACL policy auditor (`ARCH-04` runtime drift detection + repair) and
//! `RACE-28` operation mutex lock (`tf-p5-f2-t05`).

use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex};

use app_core::{AppError, AppResult};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::admin_client::OpenBaoAdminClient;

/// Status of one audited OpenBao ACL policy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyAuditItem {
    /// Policy name (`live`, `paper`, `watchdog`, `autofactory`, `backup`, `broker-hub-writer`, `vault-admin`).
    pub policy_name: String,
    /// Expected normalized SHA-256 hex digest.
    pub expected_sha256: String,
    /// Observed live normalized SHA-256 hex digest.
    pub actual_sha256: String,
    /// True if live HCL matches canonical expectation and `ARCH-04` invariant holds.
    pub compliant: bool,
    /// Redacted drift summary (`"OK"` or exact violation description).
    pub drift_reason: String,
}

/// Complete live ACL audit report returned by [`VaultPolicyAuditor::audit_policies`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyAuditReport {
    /// Timestamp of audit execution.
    pub audited_at: DateTime<Utc>,
    /// True when ALL policies match canonical hashes and zero `ARCH-04` drift exists.
    pub all_compliant: bool,
    /// True if `autofactory` policy granted any unauthorized read/sign capability (triggers `P0`).
    pub critical_autofactory_drift: bool,
    /// Per-policy audit entries.
    pub policies: Vec<PolicyAuditItem>,
}

/// `RACE-28` mutex serializing concurrent Vault operations (`initialize`, `unseal`, `seal`,
/// `rollback`, `repair`, `snapshot`) returning `AppError::Conflict("OperationInProgress")` (`409`).
#[derive(Clone, Default)]
pub struct VaultOpLock {
    active_op: Arc<Mutex<Option<String>>>,
}

/// RAII guard releasing the `RACE-28` Vault operation lock on drop.
pub struct VaultOpGuard {
    active_op: Arc<Mutex<Option<String>>>,
}

impl Drop for VaultOpGuard {
    fn drop(&mut self) {
        if let Ok(mut g) = self.active_op.lock() {
            *g = None;
        }
    }
}

impl VaultOpLock {
    /// Attempt to acquire the exclusive Vault operation mutex (`RACE-28`).
    /// Returns `AppError::Conflict` (`HTTP 409`) immediately if another operation holds the lock.
    pub fn try_acquire(&self, operation: &str) -> AppResult<VaultOpGuard> {
        let mut guard = self
            .active_op
            .lock()
            .map_err(|_| AppError::Internal("vault op lock poisoned".to_string()))?;
        if let Some(existing) = guard.as_deref() {
            return Err(AppError::Conflict(format!(
                "OperationInProgress: vault operation '{existing}' is already running (rejected '{operation}')"
            )));
        }
        *guard = Some(operation.to_string());
        Ok(VaultOpGuard {
            active_op: Arc::clone(&self.active_op),
        })
    }
}

/// Callback invoked on `C12` `P0` OpenBao ACL policy drift alerts.
pub type PolicyAlertHook = Arc<dyn Fn(&str) + Send + Sync>;

/// Live OpenBao ACL policy auditor & canonical repairer (`ARCH-04`).
#[derive(Clone)]
pub struct VaultPolicyAuditor {
    canonical_policies: BTreeMap<String, String>,
    live_override: Arc<Mutex<BTreeMap<String, String>>>,
    admin: Option<OpenBaoAdminClient>,
    p0_alert_hook: Option<PolicyAlertHook>,
}

impl VaultPolicyAuditor {
    /// Build an auditor seeded with canonical repo HCL policies.
    #[must_use]
    pub fn new(
        canonical_policies: BTreeMap<String, String>,
        admin: Option<OpenBaoAdminClient>,
    ) -> Self {
        let live_override = Arc::new(Mutex::new(canonical_policies.clone()));
        Self {
            canonical_policies,
            live_override,
            admin,
            p0_alert_hook: None,
        }
    }

    /// Build an auditor preloaded with the 7 canonical TrueFill OpenBao policies.
    #[must_use]
    pub fn default_truefill(admin: Option<OpenBaoAdminClient>) -> Self {
        let mut map = BTreeMap::new();
        map.insert(
            "autofactory".to_string(),
            "path \"secret/data/truefill/*\" { capabilities = [\"deny\"] }\npath \"transit/*\" { capabilities = [\"deny\"] }".to_string(),
        );
        map.insert(
            "live".to_string(),
            "path \"secret/data/truefill/c01/*\" { capabilities = [\"read\"] }\npath \"secret/data/truefill/brokers/*\" { capabilities = [\"read\"] }".to_string(),
        );
        map.insert(
            "paper".to_string(),
            "path \"secret/data/truefill/c01/brokers/*\" { capabilities = [\"deny\"] }\npath \"secret/data/truefill/c12/*\" { capabilities = [\"read\"] }".to_string(),
        );
        map.insert(
            "watchdog".to_string(),
            "path \"secret/data/truefill/c19/emergency_token\" { capabilities = [\"read\"] }"
                .to_string(),
        );
        map.insert(
            "backup".to_string(),
            "path \"secret/data/truefill/c13/rclone_crypt\" { capabilities = [\"read\"] }"
                .to_string(),
        );
        map.insert(
            "broker-hub-writer".to_string(),
            "path \"secret/data/truefill/brokers/*\" { capabilities = [\"create\", \"update\", \"patch\", \"delete\"] }\npath \"secret/metadata/truefill/brokers/*\" { capabilities = [\"read\", \"list\"] }".to_string(),
        );
        map.insert(
            "vault-admin".to_string(),
            "path \"secret/data/truefill/*\" { capabilities = [\"create\", \"update\", \"patch\"] }\npath \"transit/export/*\" { capabilities = [\"deny\"] }".to_string(),
        );
        Self::new(map, admin)
    }

    /// Attach a `C12` `P0` alert hook triggered whenever any ACL drift is detected.
    #[must_use]
    pub fn with_p0_alert_hook(mut self, hook: PolicyAlertHook) -> Self {
        self.p0_alert_hook = Some(hook);
        self
    }

    /// Override an in-memory live policy (used when OpenBao HTTP server is simulated in tests).
    pub fn set_simulated_live_policy(&self, name: &str, hcl: String) -> AppResult<()> {
        let mut guard = self
            .live_override
            .lock()
            .map_err(|_| AppError::Internal("policy map poisoned".to_string()))?;
        guard.insert(name.to_string(), hcl);
        Ok(())
    }

    /// Audit all canonical policies against live OpenBao HCL and fire `P0` on any drift.
    pub async fn audit_policies(&self, now: DateTime<Utc>) -> AppResult<PolicyAuditReport> {
        let mut items = Vec::with_capacity(self.canonical_policies.len());
        let mut critical_af = false;
        let mut all_ok = true;

        for (name, expected_hcl) in &self.canonical_policies {
            let actual_hcl = if let Some(admin) = &self.admin {
                admin.get_acl_policy(name).await.unwrap_or_default()
            } else {
                let guard = self
                    .live_override
                    .lock()
                    .map_err(|_| AppError::Internal("policy map poisoned".to_string()))?;
                guard.get(name).cloned().unwrap_or_default()
            };

            let exp_hash = normalized_sha256(expected_hcl);
            let act_hash = normalized_sha256(&actual_hcl);

            let af_breach = name == "autofactory" && autofactory_has_unauthorized_cap(&actual_hcl);
            let hash_match = exp_hash == act_hash;
            let compliant = hash_match && !af_breach;
            let drift_reason = if af_breach {
                critical_af = true;
                all_ok = false;
                "CRITICAL ARCH-04 DRIFT: autofactory policy grants unauthorized read/update/sign capability"
                    .to_string()
            } else if !hash_match {
                all_ok = false;
                format!("POLICY_DRIFT_DETECTED: live SHA-256 {act_hash} != canonical {exp_hash}")
            } else {
                "OK".to_string()
            };

            items.push(PolicyAuditItem {
                policy_name: name.clone(),
                expected_sha256: exp_hash,
                actual_sha256: act_hash,
                compliant,
                drift_reason,
            });
        }

        if !all_ok && let Some(hook) = &self.p0_alert_hook {
            let drifted: HashSet<&str> = items
                .iter()
                .filter(|i| !i.compliant)
                .map(|i| i.policy_name.as_str())
                .collect();
            hook(&format!(
                "P0 POLICY_DRIFT_DETECTED critical_autofactory={critical_af} policies={drifted:?}"
            ));
        }

        Ok(PolicyAuditReport {
            audited_at: now,
            all_compliant: all_ok,
            critical_autofactory_drift: critical_af,
            policies: items,
        })
    }

    /// Re-apply canonical HCL rules to every drifted policy (`16.6` TOTP-gated 1-click repair).
    pub async fn repair_drifted_policies(
        &self,
        now: DateTime<Utc>,
    ) -> AppResult<PolicyAuditReport> {
        for (name, canonical_hcl) in &self.canonical_policies {
            if let Some(admin) = &self.admin {
                admin.put_acl_policy(name, canonical_hcl).await?;
            } else {
                self.set_simulated_live_policy(name, canonical_hcl.clone())?;
            }
        }
        self.audit_policies(now).await
    }
}

fn normalized_sha256(hcl: &str) -> String {
    let normalized: String = hcl
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    let digest = Sha256::digest(normalized.as_bytes());
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

fn autofactory_has_unauthorized_cap(hcl: &str) -> bool {
    let lower = hcl.to_ascii_lowercase();
    for cap in [
        "\"read\"",
        "\"list\"",
        "\"update\"",
        "\"create\"",
        "\"sudo\"",
    ] {
        if lower.contains(cap) {
            return true;
        }
    }
    !lower.contains("\"deny\"")
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn arch04_drift_triggers_p0_repair_restores_and_race28_lock_blocks_concurrent_ops() {
        let p0_hits = Arc::new(AtomicUsize::new(0));
        let p0_clone = Arc::clone(&p0_hits);
        let auditor =
            VaultPolicyAuditor::default_truefill(None).with_p0_alert_hook(Arc::new(move |_| {
                p0_clone.fetch_add(1, Ordering::SeqCst);
            }));
        let now = Utc::now();

        // Initially 100% compliant
        let clean = auditor.audit_policies(now).await.unwrap();
        assert!(clean.all_compliant);
        assert!(!clean.critical_autofactory_drift);
        assert_eq!(p0_hits.load(Ordering::SeqCst), 0);

        // Tamper autofactory with read capability -> triggers critical drift + P0 alert
        auditor
            .set_simulated_live_policy(
                "autofactory",
                "path \"secret/data/truefill/*\" { capabilities = [\"read\"] }".to_string(),
            )
            .unwrap();
        let drifted = auditor.audit_policies(now).await.unwrap();
        assert!(!drifted.all_compliant);
        assert!(drifted.critical_autofactory_drift);
        assert_eq!(p0_hits.load(Ordering::SeqCst), 1);

        // 1-click repair restores canonical HCL cleanly
        let repaired = auditor.repair_drifted_policies(now).await.unwrap();
        assert!(repaired.all_compliant);
        assert!(!repaired.critical_autofactory_drift);

        // RACE-28 lock rejects simultaneous seal + snapshot cleanly with Conflict (409)
        let lock = VaultOpLock::default();
        let _seal_guard = lock.try_acquire("seal").unwrap();
        let err = lock.try_acquire("snapshot").err().unwrap();
        assert!(matches!(err, AppError::Conflict(_)));
        assert!(err.to_string().contains("OperationInProgress"));
        drop(_seal_guard);
        assert!(lock.try_acquire("snapshot").is_ok());
    }
}
