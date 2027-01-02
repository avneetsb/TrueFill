//! 180-day approval gates anti-zombie retirement block (`tf:registry:zombie:{canonical_ast_hex}`, TTL `15_552_000 s`)
//! and `DeadZonePrior` hyperbox builder steering strategy discovery/alpha loop hypothesis generation away from proven
//! losing parameter clusters (`tf-p3-f3-t5`).

use std::collections::BTreeMap;

use app_cache::{CacheStore, set_json};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::registry::claim::{
    CoverageDimensions, FailReason, RegistryError, RegistryStore, RegistryTrialRow, TrialVerdict,
};

/// Default anti-zombie cooldown duration (`180` days).
pub const ZOMBIE_COOLDOWN_DAYS: i64 = 180;
/// Exact Valkey TTL for `180` days (`180 * 86_400 = 15_552_000 s`).
pub const ZOMBIE_TTL_SECS: u64 = 15_552_000;

/// Format canonical Valkey anti-zombie key `tf:registry:zombie:{canonical_ast_hex}`.
#[must_use]
pub fn valkey_zombie_key(canonical_ast_hash: &[u8; 32]) -> String {
    format!(
        "tf:registry:zombie:{}",
        blake3::Hash::from_bytes(*canonical_ast_hash).to_hex()
    )
}

/// Cached zombie retirement stamp stored in Valkey for `180` days.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZombieCooldownStamp {
    /// Retired trial UUID.
    pub trial_id: Uuid,
    /// Canonical AST hex digest.
    pub canonical_ast_hex: String,
    /// Approval gates retirement reason code.
    pub reason_code: String,
    /// Cooldown expiry date.
    pub cooldown_until: NaiveDate,
}

/// Hyperbox summarizing a repeatedly failing parameter/dimension cluster so strategy discovery/alpha loop skips it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeadZonePrior {
    /// 7-dimension coverage coordinates.
    pub dims: CoverageDimensions,
    /// Total failed/retired trials inside this cluster.
    pub failed_count: usize,
    /// Dominant failure reason observed.
    pub dominant_fail_reason: FailReason,
    /// Observed min/max numeric parameter bounds (`param_name -> (min, max)`).
    pub param_bounds: BTreeMap<String, (f64, f64)>,
}

/// Stamp a retired trial in `store` AND write `tf:registry:zombie:{canonical_ast_hex}` (`TTL = 15_552_000 s`)
/// into Valkey so any re-submission returns `ClaimOutcome::BlockedZombieRetired`.
pub async fn stamp_retired_zombie_with_cache(
    store: &dyn RegistryStore,
    cache: Option<&dyn CacheStore>,
    trial_id: Uuid,
    governance_reason_code: &str,
    cooldown_days: i64,
    now: DateTime<Utc>,
) -> Result<ZombieCooldownStamp, RegistryError> {
    let row = store
        .get_trial(trial_id)
        .await?
        .ok_or(RegistryError::NotFound(trial_id))?;
    let cooldown_until = store
        .stamp_retired_zombie(trial_id, governance_reason_code, cooldown_days, now)
        .await?;
    let ast_hex = blake3::Hash::from_bytes(row.canonical_ast_hash)
        .to_hex()
        .to_string();
    let stamp = ZombieCooldownStamp {
        trial_id,
        canonical_ast_hex: ast_hex,
        reason_code: governance_reason_code.to_string(),
        cooldown_until,
    };
    if let Some(c) = cache {
        let ttl = u64::try_from(cooldown_days.max(1))
            .unwrap_or(180)
            .saturating_mul(86_400);
        let key = valkey_zombie_key(&row.canonical_ast_hash);
        let _ = set_json(c, &key, &stamp, ttl).await;
    }
    Ok(stamp)
}

/// Build [`DeadZonePrior`] hyperboxes for all `(dims)` cells with `>= min_failures` failed/retired
/// trials and zero winners (`is_stale == false`).
#[must_use]
pub fn build_dead_zone_priors(
    trials: &[RegistryTrialRow],
    min_failures: usize,
) -> Vec<DeadZonePrior> {
    let mut grouped: BTreeMap<CoverageDimensions, Vec<&RegistryTrialRow>> = BTreeMap::new();
    for t in trials {
        if !t.is_stale {
            grouped.entry(t.dims.clone()).or_default().push(t);
        }
    }

    let mut priors = Vec::new();
    for (dims, rows) in grouped {
        if rows.iter().any(|r| r.verdict == TrialVerdict::Passed) {
            continue;
        }
        let failed: Vec<&&RegistryTrialRow> = rows
            .iter()
            .filter(|r| {
                matches!(
                    r.verdict,
                    TrialVerdict::Failed | TrialVerdict::RetiredWithReason
                )
            })
            .collect();
        if failed.len() < min_failures.max(1) {
            continue;
        }

        let mut reason_counts: BTreeMap<String, (usize, FailReason)> = BTreeMap::new();
        let mut bounds: BTreeMap<String, (f64, f64)> = BTreeMap::new();
        for r in &failed {
            let reason = r.fail_reason.unwrap_or(FailReason::NegativeAlpha);
            let entry = reason_counts
                .entry(reason.as_sql_str().to_string())
                .or_insert((0, reason));
            entry.0 += 1;

            if let Some(obj) = r.params_json.as_object() {
                for (k, v) in obj {
                    if let Some(num) = v.as_f64()
                        && num.is_finite()
                    {
                        bounds
                            .entry(k.clone())
                            .and_modify(|(lo, hi)| {
                                if num < *lo {
                                    *lo = num;
                                }
                                if num > *hi {
                                    *hi = num;
                                }
                            })
                            .or_insert((num, num));
                    }
                }
            }
        }
        let dominant_fail_reason = reason_counts
            .into_values()
            .max_by_key(|(cnt, _)| *cnt)
            .map_or(FailReason::NegativeAlpha, |(_, r)| r);

        priors.push(DeadZonePrior {
            dims,
            failed_count: failed.len(),
            dominant_fail_reason,
            param_bounds: bounds,
        });
    }
    priors
}

/// Async helper loading trials from `store` and computing [`DeadZonePrior`] hyperboxes.
pub async fn fetch_dead_zone_priors(
    store: &dyn RegistryStore,
    min_failures: usize,
) -> Result<Vec<DeadZonePrior>, RegistryError> {
    let trials = store.list_trials().await?;
    Ok(build_dead_zone_priors(&trials, min_failures))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::claim::{
        ClaimOutcome, ClaimTrialRequest, FinalizeTrialRequest, InMemoryRegistryStore,
    };
    use app_cache::InMemoryCache;

    #[tokio::test]
    async fn deadzone_stamps_180d_zombie_blocking_resubmission_and_builds_priors() {
        let store = InMemoryRegistryStore::new();
        let cache = InMemoryCache::default();
        let now = Utc::now();

        let req = ClaimTrialRequest {
            fingerprint: [7u8; 32],
            canonical_ast_hash: [8u8; 32],
            ast_skeleton_hash: [8u8; 32],
            universe_key: "NIFTY_FNO".to_string(),
            dataset_family: "SILVER_L5".to_string(),
            dataset_snapshot_hash: [0x11; 32],
            rules_snapshot_hash: [0x22; 32],
            kernel_version: "0.1.0".to_string(),
            dims: CoverageDimensions {
                underlying: "NIFTY".to_string(),
                timeframe_sec: 60,
                strategy_family: "SCALP".to_string(),
                feature_set_id: "F1".to_string(),
                ml_model_family: "NONE".to_string(),
                regime_profile_id: "HIGH_VOL".to_string(),
                pos_mgmt_family: "FIXED".to_string(),
            },
            params_json: serde_json::json!({"stop_bps": 15.0, "lookback": 5.0}),
            lease_owner: "w1".to_string(),
        };
        let trial_id = match store.claim_trial(req.clone(), now).await.expect("claim") {
            ClaimOutcome::ClaimedNew { trial_id } => trial_id,
            other => {
                assert!(matches!(other, ClaimOutcome::ClaimedNew { .. }));
                return;
            }
        };
        let _ = store
            .finalize_trial(
                FinalizeTrialRequest {
                    trial_id,
                    verdict: TrialVerdict::Failed,
                    fail_reason: Some(FailReason::KilledBySlippageFees),
                    dsr_score: Some(0.1),
                    oos_sharpe: Some(-0.5),
                    max_dd_bps: Some(900),
                    trade_count: Some(60),
                    metrics_json: serde_json::json!({}),
                },
                now,
            )
            .await
            .expect("finalize");

        let stamp = stamp_retired_zombie_with_cache(
            &store,
            Some(&cache),
            trial_id,
            "LIVE_SHARPE_DECAY",
            ZOMBIE_COOLDOWN_DAYS,
            now,
        )
        .await
        .expect("stamp zombie");
        assert!(stamp.cooldown_until > now.date_naive());

        // Different params/fingerprint with SAME canonical_ast_hash is blocked as BlockedZombieRetired!
        let mut resubmit = req;
        resubmit.fingerprint = [99u8; 32];
        let outcome = store.claim_trial(resubmit, now).await.expect("resubmit");
        assert!(matches!(outcome, ClaimOutcome::BlockedZombieRetired { .. }));

        let priors = fetch_dead_zone_priors(&store, 1).await.expect("priors");
        assert_eq!(priors.len(), 1);
        assert_eq!(priors[0].failed_count, 1);
        assert_eq!(priors[0].param_bounds.get("stop_bps"), Some(&(15.0, 15.0)));
    }
}
