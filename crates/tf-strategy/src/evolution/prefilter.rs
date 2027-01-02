//! Pre-backtest Search Registry `DeadZonePrior` hyperbox & `180 d` anti-zombie filter (`tf-p3-f4-t4`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tf_ledger::registry::deadzone::DeadZonePrior;

/// Reason a candidate AST was pruned prior to spending backtest compute.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrefilterRejectReason {
    /// Canonical AST hash is inside the `180 d` approval gates anti-zombie retirement cooldown (`tf:registry:zombie:*`).
    BlockedZombieRetired,
    /// Parameter coordinates fall strictly inside a proven Search Registry `DeadZonePrior` hard-exclusion box.
    InsideDeadZonePrior {
        /// Number of prior failed trials in the matched dead-zone cluster.
        failed_count: usize,
    },
}

/// Pure deterministic pre-filter snapshot loaded from search registry before evolving a campaign micro-batch.
#[derive(Clone, Debug, Default)]
pub struct CandidatePrefilter {
    zombie_ast_hashes: BTreeSet<[u8; 32]>,
    dead_zones: Vec<DeadZonePrior>,
    min_dead_zone_failures: usize,
}

impl CandidatePrefilter {
    /// Construct a pre-filter from search registry retired zombie AST hashes and `DeadZonePrior` hyperboxes.
    #[must_use]
    pub fn new(
        zombie_ast_hashes: BTreeSet<[u8; 32]>,
        dead_zones: Vec<DeadZonePrior>,
        min_dead_zone_failures: usize,
    ) -> Self {
        Self {
            zombie_ast_hashes,
            dead_zones,
            min_dead_zone_failures: min_dead_zone_failures.max(1),
        }
    }

    /// Check whether `(canonical_ast_hash, params)` should be skipped pre-backtest.
    pub fn check(
        &self,
        canonical_ast_hash: &[u8; 32],
        params: &BTreeMap<String, f64>,
    ) -> Result<(), PrefilterRejectReason> {
        if self.zombie_ast_hashes.contains(canonical_ast_hash) {
            return Err(PrefilterRejectReason::BlockedZombieRetired);
        }
        for dz in &self.dead_zones {
            if dz.failed_count < self.min_dead_zone_failures || dz.param_bounds.is_empty() {
                continue;
            }
            let mut matched_all = true;
            for (k, &(lo, hi)) in &dz.param_bounds {
                match params.get(k) {
                    Some(&v) if v >= lo && v <= hi => {}
                    _ => {
                        matched_all = false;
                        break;
                    }
                }
            }
            if matched_all {
                return Err(PrefilterRejectReason::InsideDeadZonePrior {
                    failed_count: dz.failed_count,
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_ledger::registry::claim::{CoverageDimensions, FailReason};

    #[test]
    fn prefilter_blocks_retired_zombies_and_dead_zone_hyperboxes() {
        let zombie_hash = [0xAB; 32];
        let mut zombies = BTreeSet::new();
        zombies.insert(zombie_hash);

        let mut bounds = BTreeMap::new();
        bounds.insert("rsi_thresh".to_string(), (25.0, 35.0));
        let dz = DeadZonePrior {
            dims: CoverageDimensions {
                underlying: "NIFTY".to_string(),
                timeframe_sec: 300,
                strategy_family: "FUT_DIRECTIONAL".to_string(),
                feature_set_id: "INDICATORS".to_string(),
                ml_model_family: "NONE".to_string(),
                regime_profile_id: "CHOPPY".to_string(),
                pos_mgmt_family: "HOUSE_MONEY".to_string(),
            },
            failed_count: 4,
            dominant_fail_reason: FailReason::FragileParamCliff,
            param_bounds: bounds,
        };

        let pf = CandidatePrefilter::new(zombies, vec![dz], 3);
        let mut p_in = BTreeMap::new();
        p_in.insert("rsi_thresh".to_string(), 30.0);
        assert_eq!(
            pf.check(&zombie_hash, &p_in),
            Err(PrefilterRejectReason::BlockedZombieRetired)
        );
        assert_eq!(
            pf.check(&[0x11; 32], &p_in),
            Err(PrefilterRejectReason::InsideDeadZonePrior { failed_count: 4 })
        );

        let mut p_out = BTreeMap::new();
        p_out.insert("rsi_thresh".to_string(), 42.0);
        assert!(pf.check(&[0x11; 32], &p_out).is_ok());
    }
}
