//! Chaos Drill `D18` (`tf-p2-f12-t10`, `RACE-24` Contract Test): Corrupted / Regressive /
//! Uncalibrated RL Policy Promotion Rejection Gate.
//!
//! Verifies with self-contained approval gates/RL admission structs (zero Phase 2 -> Phase 4 crate cycle)
//! that 100% of bad RL dossiers violating:
//! (a) `dr_ope_lcb95_bps <= 0`
//! (b) `ece_bps > 400` (`ECE > 0.04`)
//! (c) `regimes_passed < 5`
//! (d) tampered `policy_blake3_hash`
//! are rejected with explicit reason codes while leaving the pinned incumbent policy untouched.

use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::scorecard::DrillOutcome;

/// Self-contained RL policy promotion dossier evaluated by the /RL admission gate (`RACE-24`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RlPolicyPromotionDossier {
    /// Policy identifier.
    pub policy_id: String,
    /// Doubly-Robust Off-Policy Evaluation 95% lower confidence bound in bps (must be `> 0`).
    pub dr_ope_lcb95_bps: i32,
    /// Expected Calibration Error in bps (`400 bps = 0.04`, must be `<= 400`).
    pub ece_bps: u32,
    /// Distinct market regimes passing positive OPE delta (`must be >= 5`).
    pub regimes_passed: u8,
    /// Serialized policy weights digest declared in dossier.
    pub declared_policy_hash: [u8; 32],
    /// Authoritative BLAKE3 hash recomputed over actual policy artifact bytes.
    pub computed_policy_hash: [u8; 32],
}

/// Deterministic rejection reason returned by [`evaluate_rl_admission_gate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RlAdmissionRejectReason {
    /// DR-OPE 95% lower confidence bound was non-positive (`<= 0`).
    NonPositiveDrOpeLcb95,
    /// Calibration error exceeded `0.04` (`> 400 bps`).
    UncalibratedEceExceeded,
    /// Passed fewer than 5 distinct market regimes.
    InsufficientRegimeCoverage,
    /// Policy artifact BLAKE3 hash failed tamper verification.
    TamperedPolicyHash,
}

/// Evaluate an RL candidate policy dossier; returns `Err` on any safety/calibration/hash violation.
pub fn evaluate_rl_admission_gate(
    dossier: &RlPolicyPromotionDossier,
) -> Result<(), RlAdmissionRejectReason> {
    if dossier.declared_policy_hash != dossier.computed_policy_hash {
        return Err(RlAdmissionRejectReason::TamperedPolicyHash);
    }
    if dossier.dr_ope_lcb95_bps <= 0 {
        return Err(RlAdmissionRejectReason::NonPositiveDrOpeLcb95);
    }
    if dossier.ece_bps > 400 {
        return Err(RlAdmissionRejectReason::UncalibratedEceExceeded);
    }
    if dossier.regimes_passed < 5 {
        return Err(RlAdmissionRejectReason::InsufficientRegimeCoverage);
    }
    Ok(())
}

/// Execute loopback Chaos Drill `D18` (`d18_bad_rl_policy_reject`).
pub async fn run_d18_bad_rl_policy_reject(seed: u64) -> DrillOutcome {
    let t0 = Instant::now();
    let incumbent = "rl-incumbent-v1-pinned";
    let mut active_policy = incumbent.to_string();
    let good_hash = *blake3::hash(&seed.to_le_bytes()).as_bytes();
    let mut bad_hash = good_hash;
    bad_hash[0] ^= 0xFF;

    let bad_dossiers = [
        (
            RlPolicyPromotionDossier {
                policy_id: "cand-neg-ope".to_string(),
                dr_ope_lcb95_bps: -12,
                ece_bps: 200,
                regimes_passed: 5,
                declared_policy_hash: good_hash,
                computed_policy_hash: good_hash,
            },
            RlAdmissionRejectReason::NonPositiveDrOpeLcb95,
        ),
        (
            RlPolicyPromotionDossier {
                policy_id: "cand-bad-ece".to_string(),
                dr_ope_lcb95_bps: 45,
                ece_bps: 550, // 0.055 > 0.04!
                regimes_passed: 5,
                declared_policy_hash: good_hash,
                computed_policy_hash: good_hash,
            },
            RlAdmissionRejectReason::UncalibratedEceExceeded,
        ),
        (
            RlPolicyPromotionDossier {
                policy_id: "cand-few-regimes".to_string(),
                dr_ope_lcb95_bps: 45,
                ece_bps: 200,
                regimes_passed: 4, // < 5!
                declared_policy_hash: good_hash,
                computed_policy_hash: good_hash,
            },
            RlAdmissionRejectReason::InsufficientRegimeCoverage,
        ),
        (
            RlPolicyPromotionDossier {
                policy_id: "cand-tampered".to_string(),
                dr_ope_lcb95_bps: 80,
                ece_bps: 150,
                regimes_passed: 6,
                declared_policy_hash: good_hash,
                computed_policy_hash: bad_hash,
            },
            RlAdmissionRejectReason::TamperedPolicyHash,
        ),
    ];

    let mut rejected_exact = 0_usize;
    for (dossier, expected_reason) in &bad_dossiers {
        match evaluate_rl_admission_gate(dossier) {
            Ok(()) => {
                active_policy = dossier.policy_id.clone();
            }
            Err(reason) if reason == *expected_reason => {
                rejected_exact += 1;
            }
            Err(_) => {}
        }
    }

    let passed = rejected_exact == 4 && active_policy == incumbent;
    DrillOutcome {
        drill_num: 18,
        drill_id: "D18_BAD_RL_POLICY_REJECT".to_string(),
        seed,
        passed,
        duration_ms: t0.elapsed().as_millis() as u64,
        summary: format!(
            "RACE-24 RL admission rejected {rejected_exact}/4 bad policies (LCB<=0, ECE>0.04, regimes<5, tampered hash); incumbent '{active_policy}' untouched"
        ),
        assertions: json!({
            "bad_policies_rejected": rejected_exact,
            "incumbent_preserved": active_policy == incumbent
        }),
        failure_bundle_dir: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn d18_bad_rl_policy_reject_passes_all_invariants() {
        let out = run_d18_bad_rl_policy_reject(1018).await;
        assert!(out.passed, "D18 failed: {}", out.summary);
    }
}
