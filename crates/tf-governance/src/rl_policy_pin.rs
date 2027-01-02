//! `RACE-24` campaign-scoped RL policy pinning, mandatory `20`-trading-day Paper probation,
//! and 1-tick atomic rollback to certified baseline (`tf-p4-f10-t6`, `ARCH-01` pure deterministic).
//!
//! Zero `HashMap`/`HashSet`/`Instant`/`SystemTime`/`Utc::now`/`tokio`: every structure uses
//! `BTreeMap` and explicit monotonic timestamps / trading-day counters.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Mandatory market rules trading days of zero-P0 Paper probation prior to human Gate-1 promotion.
pub const REQUIRED_PAPER_PROBATION_TRADING_DAYS: u16 = 20;

/// Errors raised by `RACE-24` policy pinning, probation validation, or rollback transitions.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum RlPolicyPinError {
    /// Policy failed mandatory `20`-trading-day zero-P0 Paper probation before promotion.
    #[error(
        "paper probation incomplete: {completed_days}/{required_days} clean market rules trading days (p0_incidents={p0_incidents})"
    )]
    ProbationIncomplete {
        /// Completed clean market rules trading days.
        completed_days: u16,
        /// Required floor (`20`).
        required_days: u16,
        /// Count of P0 incidents during probation.
        p0_incidents: u32,
    },
    /// Attempted to mutate an already-pinned open campaign's policy mid-flight (`RACE-24` invariant).
    #[error(
        "RACE-24 violation: open campaign {campaign_id} is immutably pinned to policy {pinned_policy_id}"
    )]
    CampaignAlreadyPinned {
        /// Open campaign / position group UUID.
        campaign_id: Uuid,
        /// Immutably pinned policy UUID.
        pinned_policy_id: Uuid,
    },
    /// Unknown rollback target policy UUID.
    #[error("rollback target policy {0} not registered in certified history")]
    UnknownPolicy(Uuid),
    /// Unknown campaign UUID.
    #[error("unknown campaign {0}")]
    UnknownCampaign(Uuid),
}

/// Immutable certified RL policy version descriptor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CertifiedRlPolicy {
    /// Policy UUID.
    pub policy_id: Uuid,
    /// 32-byte BLAKE3 hash of policy weights + schema.
    pub policy_hash: [u8; 32],
    /// Human version label (e.g. `"rule-baseline-v0"`, `"cql-iql-2026w52"`).
    pub label: String,
    /// True if this policy is a verified rule-only / prior certified safe baseline.
    pub is_safe_baseline: bool,
    /// Completed clean market rules trading days in Paper probation (`>= 20` required for live promotion).
    pub paper_probation_trading_days: u16,
    /// Number of P0 incidents observed during probation (`0` required for live promotion).
    pub probation_p0_incidents: u32,
}

impl CertifiedRlPolicy {
    /// Returns `true` iff this policy satisfies the `>= 20` market rules trading days + `0` P0 incidents
    /// Paper probation gate required before enabling the Gate-1 promotion button.
    #[must_use]
    pub const fn is_eligible_for_governance_live_promotion(&self) -> bool {
        self.paper_probation_trading_days >= REQUIRED_PAPER_PROBATION_TRADING_DAYS
            && self.probation_p0_incidents == 0
    }
}

/// Immutable `RACE-24` binding attached when a multi-leg trade/campaign opens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignPolicyPin {
    /// Open campaign / position group UUID.
    pub campaign_id: Uuid,
    /// Immutably pinned policy UUID (never changes mid-flight).
    pub pinned_policy_id: Uuid,
    /// Immutably pinned 32-byte BLAKE3 policy hash.
    pub pinned_policy_hash: [u8; 32],
    /// Monotonic opening timestamp (UTC ns).
    pub opened_at_ns: u64,
}

/// Audit receipt emitted on atomic policy rotation or instant rollback.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyRollbackReceipt {
    /// Previous active policy UUID for new entries.
    pub from_policy_id: Uuid,
    /// Newly active rollback target policy UUID for new entries.
    pub to_policy_id: Uuid,
    /// Newly active policy hash.
    pub to_policy_hash: [u8; 32],
    /// Count of open campaigns still draining safely on prior pinned policies (`RACE-24`).
    pub draining_open_campaigns: usize,
    /// Monotonic switch timestamp (UTC ns).
    pub switched_at_ns: u64,
    /// Alert code emitted to alerting (`"ML_RL_POLICY_ROLLBACK"`).
    pub emitted_p1_alert_code: String,
}

/// Deterministic `RACE-24` policy router & probation ledger (`ARCH-01` pure).
#[derive(Clone, Debug)]
pub struct RlPolicyRouter {
    active_policy_id: Uuid,
    registry: BTreeMap<Uuid, CertifiedRlPolicy>,
    open_pins: BTreeMap<Uuid, CampaignPolicyPin>,
}

impl RlPolicyRouter {
    /// Initializes the router with a verified safe baseline policy active for new entries.
    #[must_use]
    pub fn new(baseline: CertifiedRlPolicy) -> Self {
        let active_id = baseline.policy_id;
        let mut registry = BTreeMap::new();
        registry.insert(active_id, baseline);
        Self {
            active_policy_id: active_id,
            registry,
            open_pins: BTreeMap::new(),
        }
    }

    /// Registers a candidate policy (e.g. starting Paper probation).
    pub fn register_policy(&mut self, policy: CertifiedRlPolicy) {
        self.registry.insert(policy.policy_id, policy);
    }

    /// Records one completed market rules trading day of Paper probation for `policy_id`.
    /// Any P0 incident (`had_p0_incident == true`) resets the clean probation streak.
    ///
    /// # Errors
    /// Returns [`RlPolicyPinError::UnknownPolicy`] if `policy_id` is not registered.
    pub fn record_probation_trading_day(
        &mut self,
        policy_id: Uuid,
        had_p0_incident: bool,
    ) -> Result<u16, RlPolicyPinError> {
        let entry = self
            .registry
            .get_mut(&policy_id)
            .ok_or(RlPolicyPinError::UnknownPolicy(policy_id))?;
        if had_p0_incident {
            entry.probation_p0_incidents = entry.probation_p0_incidents.saturating_add(1);
            entry.paper_probation_trading_days = 0;
        } else {
            entry.paper_probation_trading_days =
                entry.paper_probation_trading_days.saturating_add(1);
        }
        Ok(entry.paper_probation_trading_days)
    }

    /// Promotes a policy to active new-entry routing ONLY after `>= 20` clean market rules trading days
    /// (`0` P0 incidents). Existing open campaigns remain pinned to their opening policy (`RACE-24`).
    ///
    /// # Errors
    /// Returns [`RlPolicyPinError::ProbationIncomplete`] or [`RlPolicyPinError::UnknownPolicy`].
    pub fn activate_after_probation(&mut self, policy_id: Uuid) -> Result<(), RlPolicyPinError> {
        let policy = self
            .registry
            .get(&policy_id)
            .ok_or(RlPolicyPinError::UnknownPolicy(policy_id))?;
        if !policy.is_eligible_for_governance_live_promotion() {
            return Err(RlPolicyPinError::ProbationIncomplete {
                completed_days: policy.paper_probation_trading_days,
                required_days: REQUIRED_PAPER_PROBATION_TRADING_DAYS,
                p0_incidents: policy.probation_p0_incidents,
            });
        }
        self.active_policy_id = policy_id;
        Ok(())
    }

    /// Opens a campaign and immutably pins the currently active `(policy_id, policy_hash)` (`RACE-24`).
    ///
    /// # Errors
    /// Returns [`RlPolicyPinError::CampaignAlreadyPinned`] if `campaign_id` is already open.
    pub fn open_campaign_pin(
        &mut self,
        campaign_id: Uuid,
        opened_at_ns: u64,
    ) -> Result<CampaignPolicyPin, RlPolicyPinError> {
        if let Some(existing) = self.open_pins.get(&campaign_id) {
            return Err(RlPolicyPinError::CampaignAlreadyPinned {
                campaign_id,
                pinned_policy_id: existing.pinned_policy_id,
            });
        }
        let active = self
            .registry
            .get(&self.active_policy_id)
            .ok_or(RlPolicyPinError::UnknownPolicy(self.active_policy_id))?;
        let pin = CampaignPolicyPin {
            campaign_id,
            pinned_policy_id: active.policy_id,
            pinned_policy_hash: active.policy_hash,
            opened_at_ns,
        };
        self.open_pins.insert(campaign_id, pin.clone());
        Ok(pin)
    }

    /// Resolves the immutable pinned policy for an open campaign (never changes after open!).
    #[must_use]
    pub fn pinned_policy_for_campaign(&self, campaign_id: Uuid) -> Option<&CampaignPolicyPin> {
        self.open_pins.get(&campaign_id)
    }

    /// Closes a drained campaign and releases its pin.
    ///
    /// # Errors
    /// Returns [`RlPolicyPinError::UnknownCampaign`] if `campaign_id` is not open.
    pub fn close_campaign(
        &mut self,
        campaign_id: Uuid,
    ) -> Result<CampaignPolicyPin, RlPolicyPinError> {
        self.open_pins
            .remove(&campaign_id)
            .ok_or(RlPolicyPinError::UnknownCampaign(campaign_id))
    }

    /// Atomically flips new-entry routing back to `target_policy_id` (prior certified / safe baseline)
    /// while leaving all currently open campaigns untouched on their pinned policies (`RACE-24`).
    ///
    /// # Errors
    /// Returns [`RlPolicyPinError::UnknownPolicy`] if `target_policy_id` is unknown.
    pub fn rollback_to_policy(
        &mut self,
        target_policy_id: Uuid,
        switched_at_ns: u64,
    ) -> Result<PolicyRollbackReceipt, RlPolicyPinError> {
        let target = self
            .registry
            .get(&target_policy_id)
            .ok_or(RlPolicyPinError::UnknownPolicy(target_policy_id))?;
        let from_id = self.active_policy_id;
        self.active_policy_id = target.policy_id;
        let draining = self
            .open_pins
            .values()
            .filter(|p| p.pinned_policy_id != target.policy_id)
            .count();

        Ok(PolicyRollbackReceipt {
            from_policy_id: from_id,
            to_policy_id: target.policy_id,
            to_policy_hash: target.policy_hash,
            draining_open_campaigns: draining,
            switched_at_ns,
            emitted_p1_alert_code: "ML_RL_POLICY_ROLLBACK".to_owned(),
        })
    }

    /// Returns the currently active policy for newly opened campaigns.
    #[must_use]
    pub fn active_policy(&self) -> Option<&CertifiedRlPolicy> {
        self.registry.get(&self.active_policy_id)
    }

    /// Counts open campaigns still draining on policies other than the active policy.
    #[must_use]
    pub fn draining_campaign_count(&self) -> usize {
        self.open_pins
            .values()
            .filter(|p| p.pinned_policy_id != self.active_policy_id)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn race24_campaign_pinning_20d_probation_and_instant_rollback() {
        let baseline_id = Uuid::from_u128(1);
        let baseline = CertifiedRlPolicy {
            policy_id: baseline_id,
            policy_hash: [0x11_u8; 32],
            label: "rule-baseline-v0".to_owned(),
            is_safe_baseline: true,
            paper_probation_trading_days: 20,
            probation_p0_incidents: 0,
        };
        let mut router = RlPolicyRouter::new(baseline);

        let cand_id = Uuid::from_u128(2);
        router.register_policy(CertifiedRlPolicy {
            policy_id: cand_id,
            policy_hash: [0x22_u8; 32],
            label: "cql-iql-cand-v1".to_owned(),
            is_safe_baseline: false,
            paper_probation_trading_days: 0,
            probation_p0_incidents: 0,
        });

        // 19 clean days -> MUST STILL BLOCK promotion!
        for _ in 0..19 {
            router.record_probation_trading_day(cand_id, false).unwrap();
        }
        assert!(matches!(
            router.activate_after_probation(cand_id),
            Err(RlPolicyPinError::ProbationIncomplete {
                completed_days: 19,
                required_days: 20,
                p0_incidents: 0
            })
        ));

        // 20th clean market rules trading day -> unlocks promotion!
        router.record_probation_trading_day(cand_id, false).unwrap();
        router.activate_after_probation(cand_id).unwrap();
        assert_eq!(router.active_policy().unwrap().policy_id, cand_id);

        // Open campaign C1 under cand_id -> immutably pinned!
        let c1 = Uuid::from_u128(101);
        let pin1 = router.open_campaign_pin(c1, 1_000).unwrap();
        assert_eq!(pin1.pinned_policy_id, cand_id);
        assert_eq!(pin1.pinned_policy_hash, [0x22_u8; 32]);

        // Re-pinning same open campaign forbidden!
        assert!(matches!(
            router.open_campaign_pin(c1, 1_100),
            Err(RlPolicyPinError::CampaignAlreadyPinned { .. })
        ));

        // Instant rollback to baseline_id -> C1 stays pinned to cand_id while C2 gets baseline_id!
        let receipt = router.rollback_to_policy(baseline_id, 2_000).unwrap();
        assert_eq!(receipt.from_policy_id, cand_id);
        assert_eq!(receipt.to_policy_id, baseline_id);
        assert_eq!(receipt.draining_open_campaigns, 1);
        assert_eq!(receipt.emitted_p1_alert_code, "ML_RL_POLICY_ROLLBACK");

        assert_eq!(
            router
                .pinned_policy_for_campaign(c1)
                .unwrap()
                .pinned_policy_id,
            cand_id,
            "RACE-24: open campaign C1 must never switch policy mid-flight"
        );

        let c2 = Uuid::from_u128(102);
        let pin2 = router.open_campaign_pin(c2, 2_100).unwrap();
        assert_eq!(pin2.pinned_policy_id, baseline_id);

        router.close_campaign(c1).unwrap();
        assert_eq!(router.draining_campaign_count(), 0);
    }
}
