//! broker hub, vault, observability and auth live control-plane Stage-4 (`LIVE_TRADING`) fail-closed readiness evaluator
//! (`tf-p5-f5-t03`).

use serde::{Deserialize, Serialize};

use crate::GateVerdict;

/// Inputs collected from Broker Hub, Secret Vault, Observability, and Auth.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlPlaneHealthInputs {
    /// True iff OpenBao is reachable & unsealed (vault).
    pub vault_unsealed: bool,
    /// True iff OpenBao uses persistent Raft storage (`false` when `LocalDevMemoryOnly`).
    pub vault_persistent_raft: bool,
    /// True iff primary F&O (`dhan`) & EQ (`zerodha`) broker 24h tokens are active & healthy (broker hub).
    pub primary_brokers_authenticated: bool,
    /// True iff `broker_egress_ip_checks.is_match = true` (`HG-02`).
    pub static_egress_ip_verified: bool,
    /// True iff `autofactory.hcl` & `vault-admin.hcl` ACL drift audit passed (`ARCH-04`).
    pub vault_acl_policy_clean: bool,
    /// True iff operator auth lockout is NOT currently triggered.
    pub auth_lockout_clear: bool,
    /// Combined observability storage utilization in integer basis points (`0..=10_000+`, `9000` = 90%, `9800` = 98%).
    pub observability_storage_bps: u32,
}

/// Verdict for a single broker hub, vault, observability and auth control-plane readiness check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlPlaneCheckVerdict {
    /// Machine-readable check key.
    pub check_key: String,
    /// Plain-English operator label.
    pub label: String,
    /// Fail-closed gate verdict (`PASS`, `WARN`, `BLOCK`).
    pub verdict: GateVerdict,
    /// Plain-English remediation hint.
    pub detail: String,
}

/// Combined Stage-4 control-plane readiness evaluation report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlPlaneReadinessReport {
    /// Overall Stage-4 `LIVE_TRADING` verdict (`BLOCK` if any check blocks, else `WARN`/`PASS`).
    pub overall_verdict: GateVerdict,
    /// All 4 deterministic broker hub, vault, observability and auth checks.
    pub checks: Vec<ControlPlaneCheckVerdict>,
    /// Blocking reasons propagated into `LIVE_TRADING` readiness snapshot.
    pub blocking_reasons: Vec<String>,
}

/// Deterministically evaluate the 4 broker hub, vault, observability and auth Stage-4 (`LIVE_TRADING`) readiness gates.
#[must_use]
pub fn evaluate_control_plane_readiness(
    inputs: &ControlPlaneHealthInputs,
) -> ControlPlaneReadinessReport {
    // 1. vault_persistent_unsealed
    let c1 = if !inputs.vault_unsealed {
        ControlPlaneCheckVerdict {
            check_key: "vault_persistent_unsealed".to_string(),
            label: "Secret Vault Unlocked & Persistent".to_string(),
            verdict: GateVerdict::Block,
            detail: "Secret Vault is sealed; unlock Vault before live trading.".to_string(),
        }
    } else if !inputs.vault_persistent_raft {
        ControlPlaneCheckVerdict {
            check_key: "vault_persistent_unsealed".to_string(),
            label: "Secret Vault Unlocked & Persistent".to_string(),
            verdict: GateVerdict::Block,
            detail: "Secret Vault is in temporary local-memory mode; persistent storage is required for live money.".to_string(),
        }
    } else {
        ControlPlaneCheckVerdict {
            check_key: "vault_persistent_unsealed".to_string(),
            label: "Secret Vault Unlocked & Persistent".to_string(),
            verdict: GateVerdict::Pass,
            detail: "Secret Vault is unlocked with persistent encrypted disk storage.".to_string(),
        }
    };

    // 2. brokers_authenticated_and_static_ip
    let c2 = if !inputs.primary_brokers_authenticated {
        ControlPlaneCheckVerdict {
            check_key: "brokers_authenticated_and_static_ip".to_string(),
            label: "Brokers Connected & Static IP Verified".to_string(),
            verdict: GateVerdict::Block,
            detail:
                "Primary F&O or Equity broker daily session is expired; reconnect in Broker Hub."
                    .to_string(),
        }
    } else if !inputs.static_egress_ip_verified {
        ControlPlaneCheckVerdict {
            check_key: "brokers_authenticated_and_static_ip".to_string(),
            label: "Brokers Connected & Static IP Verified".to_string(),
            verdict: GateVerdict::Block,
            detail: "SEBI static egress IP verification failed; check outbound network before live trading.".to_string(),
        }
    } else {
        ControlPlaneCheckVerdict {
            check_key: "brokers_authenticated_and_static_ip".to_string(),
            label: "Brokers Connected & Static IP Verified".to_string(),
            verdict: GateVerdict::Pass,
            detail: "All primary broker daily sessions are active and static egress IP matches."
                .to_string(),
        }
    };

    // 3. vault_acl_policy_clean (+ auth lockout check)
    let c3 = if !inputs.vault_acl_policy_clean {
        ControlPlaneCheckVerdict {
            check_key: "vault_acl_policy_clean".to_string(),
            label: "Security Isolation & Sign-In Guard".to_string(),
            verdict: GateVerdict::Block,
            detail: "Vault access-policy drift detected; click Repair Policies in Secret Vault."
                .to_string(),
        }
    } else if !inputs.auth_lockout_clear {
        ControlPlaneCheckVerdict {
            check_key: "vault_acl_policy_clean".to_string(),
            label: "Security Isolation & Sign-In Guard".to_string(),
            verdict: GateVerdict::Block,
            detail: "Operator sign-in lockout is active; clear lockout before live trading."
                .to_string(),
        }
    } else {
        ControlPlaneCheckVerdict {
            check_key: "vault_acl_policy_clean".to_string(),
            label: "Security Isolation & Sign-In Guard".to_string(),
            verdict: GateVerdict::Pass,
            detail: "Zero vault isolation drift and sign-in perimeter is healthy.".to_string(),
        }
    };

    // 4. observability_within_cap (>= 90% WARN, > 98% BLOCK)
    let c4 = if inputs.observability_storage_bps > 9_800 {
        ControlPlaneCheckVerdict {
            check_key: "observability_within_cap".to_string(),
            label: "Logs & Monitoring Storage Cap (<= 1.28 GB)".to_string(),
            verdict: GateVerdict::Block,
            detail: format!(
                "Monitoring storage is critically full ({:.1}% > 98%); run Trim Now before live trading.",
                f64::from(inputs.observability_storage_bps) / 100.0
            ),
        }
    } else if inputs.observability_storage_bps >= 9_000 {
        ControlPlaneCheckVerdict {
            check_key: "observability_within_cap".to_string(),
            label: "Logs & Monitoring Storage Cap (<= 1.28 GB)".to_string(),
            verdict: GateVerdict::Warn,
            detail: format!(
                "Monitoring storage at {:.1}% of 1.28 GB cap; auto-trim recommended.",
                f64::from(inputs.observability_storage_bps) / 100.0
            ),
        }
    } else {
        ControlPlaneCheckVerdict {
            check_key: "observability_within_cap".to_string(),
            label: "Logs & Monitoring Storage Cap (<= 1.28 GB)".to_string(),
            verdict: GateVerdict::Pass,
            detail: format!(
                "Monitoring storage healthy at {:.1}% of 1.28 GB permanent cap.",
                f64::from(inputs.observability_storage_bps) / 100.0
            ),
        }
    };

    let checks = vec![c1, c2, c3, c4];
    let blocking_reasons: Vec<String> = checks
        .iter()
        .filter(|c| c.verdict == GateVerdict::Block)
        .map(|c| format!("{}: {}", c.check_key, c.detail))
        .collect();
    let overall_verdict = if !blocking_reasons.is_empty() {
        GateVerdict::Block
    } else if checks.iter().any(|c| c.verdict == GateVerdict::Warn) {
        GateVerdict::Warn
    } else {
        GateVerdict::Pass
    };

    ControlPlaneReadinessReport {
        overall_verdict,
        checks,
        blocking_reasons,
    }
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;

    fn green() -> ControlPlaneHealthInputs {
        ControlPlaneHealthInputs {
            vault_unsealed: true,
            vault_persistent_raft: true,
            primary_brokers_authenticated: true,
            static_egress_ip_verified: true,
            vault_acl_policy_clean: true,
            auth_lockout_clear: true,
            observability_storage_bps: 4_200,
        }
    }

    #[test]
    fn live_trading_gate_blocks_dev_vault_ip_mismatch_expired_broker_drift_and_critical_disk() {
        // 1. All 4 green -> PASS
        let pass = evaluate_control_plane_readiness(&green());
        assert_eq!(pass.overall_verdict, GateVerdict::Pass);
        assert!(pass.blocking_reasons.is_empty());
        assert_eq!(pass.checks.len(), 4);

        // 2. LocalDevMemoryOnly -> BLOCK
        let mut dev_vault = green();
        dev_vault.vault_persistent_raft = false;
        let rep = evaluate_control_plane_readiness(&dev_vault);
        assert_eq!(rep.overall_verdict, GateVerdict::Block);
        assert!(rep.blocking_reasons[0].contains("vault_persistent_unsealed"));

        // 3. Static IP mismatch -> BLOCK
        let mut ip_bad = green();
        ip_bad.static_egress_ip_verified = false;
        assert_eq!(
            evaluate_control_plane_readiness(&ip_bad).overall_verdict,
            GateVerdict::Block
        );

        // 4. Primary broker expired -> BLOCK
        let mut expired = green();
        expired.primary_brokers_authenticated = false;
        assert_eq!(
            evaluate_control_plane_readiness(&expired).overall_verdict,
            GateVerdict::Block
        );

        // 5. Policy drift -> BLOCK
        let mut drift = green();
        drift.vault_acl_policy_clean = false;
        assert_eq!(
            evaluate_control_plane_readiness(&drift).overall_verdict,
            GateVerdict::Block
        );

        // 6. Storage 92% -> WARN, 99% -> BLOCK
        let mut warn_disk = green();
        warn_disk.observability_storage_bps = 9_200;
        assert_eq!(
            evaluate_control_plane_readiness(&warn_disk).overall_verdict,
            GateVerdict::Warn
        );
        let mut crit_disk = green();
        crit_disk.observability_storage_bps = 9_900;
        assert_eq!(
            evaluate_control_plane_readiness(&crit_disk).overall_verdict,
            GateVerdict::Block
        );
    }
}
