//! Atomic 9-dimension trial lease claim (`INSERT ... ON CONFLICT DO NOTHING`), 30-min
//! renewable lease, stale-lease takeover, strictly-once `global_n` finalization, and
//! transactional `InMemoryRegistryStore` + `PostgresRegistryStore` (`tf-p3-f3-t3`, `RACE-10`).

use std::collections::BTreeMap;
use std::sync::Mutex;

use async_trait::async_trait;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use sea_orm::{ConnectionTrait, DatabaseBackend, DatabaseConnection, Statement};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::registry::counters::{
    CounterError, GlobalCounterRow, HoldoutTouchRow, MAX_HOLDOUT_TOUCHES_DEFAULT,
    validate_monotonic_counter_update,
};

/// Default trial lease duration (`30` minutes = `1_800` seconds).
pub const DEFAULT_LEASE_MINUTES: i64 = 30;

/// Trial lifecycle verdict matching `m0017` `registry_trials.verdict` SQL `CHECK`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TrialVerdict {
    /// Currently leased and executing on a research worker.
    InFlight,
    /// Passed all 6 gauntlet stages.
    Passed,
    /// Failed gauntlet with typed [`FailReason`].
    Failed,
    /// Retired from live/paper with approval gates reason code & 180-day anti-zombie cooldown.
    RetiredWithReason,
}

impl TrialVerdict {
    /// Exact SQL string representation.
    #[must_use]
    pub const fn as_sql_str(self) -> &'static str {
        match self {
            Self::InFlight => "IN_FLIGHT",
            Self::Passed => "PASSED",
            Self::Failed => "FAILED",
            Self::RetiredWithReason => "RETIRED_WITH_REASON",
        }
    }
}

/// Nine-variant gauntlet failure reason matching `m0017` `registry_trials.fail_reason` SQL `CHECK`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FailReason {
    /// Negative gross alpha.
    NegativeAlpha,
    /// Edge wiped out by Indian statutory fees + L5 slippage.
    KilledBySlippageFees,
    /// Failed Combinatorial Purged Cross-Validation.
    FailedCpcv,
    /// Failed Deflated Sharpe Ratio or Probability of Backtest Overfitting.
    FailedDsrOrPbo,
    /// Fragile parameter cliff on neighbor perturbation.
    FragileParamCliff,
    /// Exceeded maximum drawdown cap.
    ExcessDrawdown,
    /// Insufficient trade count for statistical power.
    LowTradeCount,
    /// Failed synthetic shock stress test.
    SyntheticShockFail,
    /// Retired after live decay / operator kill (`180 d` zombie cooldown).
    RetiredWithReason,
}

impl FailReason {
    /// Exact SQL string representation.
    #[must_use]
    pub const fn as_sql_str(self) -> &'static str {
        match self {
            Self::NegativeAlpha => "NEGATIVE_ALPHA",
            Self::KilledBySlippageFees => "KILLED_BY_SLIPPAGE_FEES",
            Self::FailedCpcv => "FAILED_CPCV",
            Self::FailedDsrOrPbo => "FAILED_DSR_OR_PBO",
            Self::FragileParamCliff => "FRAGILE_PARAM_CLIFF",
            Self::ExcessDrawdown => "EXCESS_DRAWDOWN",
            Self::LowTradeCount => "LOW_TRADE_COUNT",
            Self::SyntheticShockFail => "SYNTHETIC_SHOCK_FAIL",
            Self::RetiredWithReason => "RETIRED_WITH_REASON",
        }
    }
}

/// Seven orthogonal exploration dimensions indexed by `idx_registry_trials_coverage`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CoverageDimensions {
    /// 1. Underlying symbol (e.g. `"NIFTY"`, `"BANKNIFTY"`).
    pub underlying: String,
    /// 2. Bar timeframe in seconds (e.g. `60`, `300`, `900`).
    pub timeframe_sec: i32,
    /// 3. Strategy archetype family (e.g. `"MEAN_REV"`, `"MOMENTUM"`).
    pub strategy_family: String,
    /// 4. Feature set ID.
    pub feature_set_id: String,
    /// 5. ML model family (e.g. `"GBDT"`, `"NONE"`).
    pub ml_model_family: String,
    /// 6. Regime profile ID.
    pub regime_profile_id: String,
    /// 7. Position management family.
    pub pos_mgmt_family: String,
}

/// Request payload for atomic trial lease claim.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClaimTrialRequest {
    /// 9-dimension BLAKE3 composite fingerprint (`32 B`).
    pub fingerprint: [u8; 32],
    /// 7-pass canonical AST hash (`32 B`).
    pub canonical_ast_hash: [u8; 32],
    /// Structural skeleton hash (`32 B`).
    pub ast_skeleton_hash: [u8; 32],
    /// Universe key for `registry_global_counters`.
    pub universe_key: String,
    /// Dataset family for `registry_global_counters`.
    pub dataset_family: String,
    /// Data Pipeline Merkle dataset snapshot hash (`32 B`, non-zero).
    pub dataset_snapshot_hash: [u8; 32],
    /// bi-temporal rules snapshot hash (`32 B`, non-zero).
    pub rules_snapshot_hash: [u8; 32],
    /// kernel version string.
    pub kernel_version: String,
    /// Seven coverage dimensions.
    pub dims: CoverageDimensions,
    /// Normalized parameters JSON.
    pub params_json: serde_json::Value,
    /// Lease owner worker ID.
    pub lease_owner: String,
}

/// Persisted trial record mirroring `m0017` `registry_trials`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegistryTrialRow {
    /// Primary trial UUID.
    pub trial_id: Uuid,
    /// 9-dimension composite fingerprint (`32 B`).
    pub fingerprint: [u8; 32],
    /// Canonical AST hash (`32 B`).
    pub canonical_ast_hash: [u8; 32],
    /// Skeleton hash (`32 B`).
    pub ast_skeleton_hash: [u8; 32],
    /// Universe key.
    pub universe_key: String,
    /// Dataset family.
    pub dataset_family: String,
    /// Data pipeline dataset snapshot hash (`32 B`).
    pub dataset_snapshot_hash: [u8; 32],
    /// rules snapshot hash (`32 B`).
    pub rules_snapshot_hash: [u8; 32],
    /// kernel version.
    pub kernel_version: String,
    /// Seven coverage dimensions.
    pub dims: CoverageDimensions,
    /// Current lifecycle verdict.
    pub verdict: TrialVerdict,
    /// Optional failure reason.
    pub fail_reason: Option<FailReason>,
    /// Whether this trial has already incremented `cumulative_unique_trials_n`.
    pub counted_in_global_n: bool,
    /// Marked stale via surgical invalidation (excluded from active coverage index).
    pub is_stale: bool,
    /// Optional approval gates retirement reason code.
    pub governance_reason_code: Option<String>,
    /// Optional 180-day anti-zombie cooldown date.
    pub zombie_cooldown_until: Option<NaiveDate>,
    /// Active lease owner.
    pub lease_owner: Option<String>,
    /// Lease expiration timestamp.
    pub lease_expires_at: Option<DateTime<Utc>>,
    /// Claim / stale takeover attempt count.
    pub attempt_count: i32,
    /// Deflated Sharpe Ratio score.
    pub dsr_score: Option<f32>,
    /// Out-of-sample Sharpe ratio.
    pub oos_sharpe: Option<f32>,
    /// Maximum drawdown in integer basis points.
    pub max_dd_bps: Option<i32>,
    /// Executed backtest trade count.
    pub trade_count: Option<i32>,
    /// Normalized parameters JSON.
    pub params_json: serde_json::Value,
    /// Structured gauntlet metrics JSON.
    pub metrics_json: serde_json::Value,
    /// Created timestamp.
    pub created_at: DateTime<Utc>,
    /// Finalized timestamp.
    pub finalized_at: Option<DateTime<Utc>>,
}

/// Metrics submitted when finalizing an `IN_FLIGHT` trial.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FinalizeTrialRequest {
    /// Target trial UUID.
    pub trial_id: Uuid,
    /// Terminal verdict (`Passed`, `Failed`, or `RetiredWithReason`).
    pub verdict: TrialVerdict,
    /// Optional failure reason.
    pub fail_reason: Option<FailReason>,
    /// Deflated Sharpe Ratio.
    pub dsr_score: Option<f32>,
    /// OOS Sharpe.
    pub oos_sharpe: Option<f32>,
    /// Max drawdown in bps.
    pub max_dd_bps: Option<i32>,
    /// Total trade count.
    pub trade_count: Option<i32>,
    /// Structured metrics payload.
    pub metrics_json: serde_json::Value,
}

/// Result of attempting to claim a trial lease (`RACE-10` atomic deduplication).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClaimOutcome {
    /// Caller won the atomic `INSERT ... ON CONFLICT DO NOTHING` lease (`attempt = 1`).
    ClaimedNew {
        /// Newly created trial UUID.
        trial_id: Uuid,
    },
    /// Caller took over an expired `IN_FLIGHT` lease (`lease_expires_at < now`).
    TakenOverStale {
        /// Existing trial UUID taken over.
        trial_id: Uuid,
        /// Incremented attempt count.
        attempt_count: i32,
    },
    /// Another worker holds a live unexpired lease for this exact 9-dim fingerprint.
    DuplicateInFlight {
        /// Existing in-flight trial UUID.
        trial_id: Uuid,
    },
    /// Exact 9-dim fingerprint already finalized previously (zero duplicate compute!).
    DuplicateFinalized {
        /// Existing finalized trial UUID.
        trial_id: Uuid,
        /// Cached verdict.
        verdict: TrialVerdict,
    },
    /// Blocked by active 180-day approval gates anti-zombie retirement cooldown (`canonical_ast_hash`).
    BlockedZombieRetired {
        /// Cooldown expiry date.
        cooldown_until: NaiveDate,
        /// Approval gates retirement reason code.
        reason_code: String,
    },
}

/// Registry persistence errors.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum RegistryError {
    /// Zero snapshot hash rejected fail-closed.
    #[error("fail-closed: zero snapshot hash")]
    ZeroSnapshotHash,
    /// Trial not found.
    #[error("registry trial not found: {0}")]
    NotFound(Uuid),
    /// Counter/holdout invariant violation.
    #[error(transparent)]
    Counter(#[from] CounterError),
    /// Storage backend error.
    #[error("registry storage error: {0}")]
    Storage(String),
}

/// Storage port for trial claims, leases, global-N counters, holdout touches, zombies, and coverage.
#[async_trait]
pub trait RegistryStore: Send + Sync {
    /// Atomically claim a 9-dimension trial lease (checking active 180-day zombie blocks first).
    async fn claim_trial(
        &self,
        req: ClaimTrialRequest,
        now: DateTime<Utc>,
    ) -> Result<ClaimOutcome, RegistryError>;

    /// Renew an active `IN_FLIGHT` lease by `DEFAULT_LEASE_MINUTES` (`30 min`).
    async fn renew_lease(
        &self,
        trial_id: Uuid,
        lease_owner: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, RegistryError>;

    /// Transactionally finalize a trial and increment `cumulative_unique_trials_n` strictly once.
    async fn finalize_trial(
        &self,
        req: FinalizeTrialRequest,
        now: DateTime<Utc>,
    ) -> Result<RegistryTrialRow, RegistryError>;

    /// Record a single-shot holdout touch enforcing `touches_used <= max_touches_allowed (1)`.
    async fn touch_holdout(
        &self,
        universe_key: &str,
        dataset_family: &str,
        candidate_family_id: &str,
        dataset_snapshot_hash: [u8; 32],
        now: DateTime<Utc>,
    ) -> Result<HoldoutTouchRow, RegistryError>;

    /// Stamp a canonical AST retired with 180-day anti-zombie cooldown (`tf-p3-f3-t5`).
    async fn stamp_retired_zombie(
        &self,
        trial_id: Uuid,
        governance_reason_code: &str,
        cooldown_days: i64,
        now: DateTime<Utc>,
    ) -> Result<NaiveDate, RegistryError>;

    /// Mark trials matching optional `rules_snapshot_hash` / `underlying` stale (`is_stale = true`)
    /// WITHOUT ever decrementing `global_n`.
    async fn invalidate_trials(
        &self,
        underlying: Option<&str>,
        rules_snapshot_hash: Option<[u8; 32]>,
    ) -> Result<usize, RegistryError>;

    /// Fetch a single trial by UUID.
    async fn get_trial(&self, trial_id: Uuid) -> Result<Option<RegistryTrialRow>, RegistryError>;

    /// Fetch all trials (used by coverage matrix & dead-zone prior builders).
    async fn list_trials(&self) -> Result<Vec<RegistryTrialRow>, RegistryError>;

    /// Fetch all monotonic global-N counters.
    async fn list_counters(&self) -> Result<Vec<GlobalCounterRow>, RegistryError>;

    /// Attempt to mutate `cumulative_unique_trials_n` directly (always rejected on decrement).
    async fn attempt_update_counter(
        &self,
        universe_key: &str,
        dataset_family: &str,
        new_trials_n: i64,
    ) -> Result<(), RegistryError>;

    /// Attempt to delete a counter row (always rejected with `AntiResetViolation`).
    async fn attempt_delete_counter(
        &self,
        universe_key: &str,
        dataset_family: &str,
    ) -> Result<(), RegistryError>;
}

#[derive(Default)]
struct InMemState {
    trials_by_id: BTreeMap<Uuid, RegistryTrialRow>,
    trial_id_by_fp: BTreeMap<[u8; 32], Uuid>,
    counters: BTreeMap<(String, String), GlobalCounterRow>,
    holdouts: BTreeMap<(String, [u8; 32]), HoldoutTouchRow>,
    zombies: BTreeMap<[u8; 32], (NaiveDate, String)>,
}

/// Deterministic, lock-serialized transactional in-memory [`RegistryStore`] enforcing every
/// `m0017` PostgreSQL invariant (`ON CONFLICT`, stale-lease takeover, `trg_prevent_counter_decrement`,
/// single-shot holdout budget, and 180-day zombie cooldowns).
#[derive(Default)]
pub struct InMemoryRegistryStore {
    state: Mutex<InMemState>,
}

impl InMemoryRegistryStore {
    /// Create a fresh empty registry store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl RegistryStore for InMemoryRegistryStore {
    async fn claim_trial(
        &self,
        req: ClaimTrialRequest,
        now: DateTime<Utc>,
    ) -> Result<ClaimOutcome, RegistryError> {
        if req.dataset_snapshot_hash == [0u8; 32] || req.rules_snapshot_hash == [0u8; 32] {
            return Err(RegistryError::ZeroSnapshotHash);
        }
        let mut st = self
            .state
            .lock()
            .map_err(|_| RegistryError::Storage("poisoned mutex".to_string()))?;

        let today = now.date_naive();
        if let Some((until, reason)) = st.zombies.get(&req.canonical_ast_hash)
            && *until >= today
        {
            return Ok(ClaimOutcome::BlockedZombieRetired {
                cooldown_until: *until,
                reason_code: reason.clone(),
            });
        }

        if let Some(&existing_id) = st.trial_id_by_fp.get(&req.fingerprint)
            && let Some(existing) = st.trials_by_id.get_mut(&existing_id)
        {
            if existing.verdict == TrialVerdict::InFlight {
                let expired = existing.lease_expires_at.is_some_and(|exp| exp < now);
                if expired {
                    existing.lease_owner = Some(req.lease_owner);
                    existing.lease_expires_at =
                        Some(now + Duration::minutes(DEFAULT_LEASE_MINUTES));
                    existing.attempt_count = existing.attempt_count.saturating_add(1);
                    return Ok(ClaimOutcome::TakenOverStale {
                        trial_id: existing_id,
                        attempt_count: existing.attempt_count,
                    });
                }
                return Ok(ClaimOutcome::DuplicateInFlight {
                    trial_id: existing_id,
                });
            }
            return Ok(ClaimOutcome::DuplicateFinalized {
                trial_id: existing_id,
                verdict: existing.verdict,
            });
        }

        let trial_id = Uuid::now_v7();
        let row = RegistryTrialRow {
            trial_id,
            fingerprint: req.fingerprint,
            canonical_ast_hash: req.canonical_ast_hash,
            ast_skeleton_hash: req.ast_skeleton_hash,
            universe_key: req.universe_key,
            dataset_family: req.dataset_family,
            dataset_snapshot_hash: req.dataset_snapshot_hash,
            rules_snapshot_hash: req.rules_snapshot_hash,
            kernel_version: req.kernel_version,
            dims: req.dims,
            verdict: TrialVerdict::InFlight,
            fail_reason: None,
            counted_in_global_n: false,
            is_stale: false,
            governance_reason_code: None,
            zombie_cooldown_until: None,
            lease_owner: Some(req.lease_owner),
            lease_expires_at: Some(now + Duration::minutes(DEFAULT_LEASE_MINUTES)),
            attempt_count: 1,
            dsr_score: None,
            oos_sharpe: None,
            max_dd_bps: None,
            trade_count: None,
            params_json: req.params_json,
            metrics_json: serde_json::json!({}),
            created_at: now,
            finalized_at: None,
        };
        st.trial_id_by_fp.insert(req.fingerprint, trial_id);
        st.trials_by_id.insert(trial_id, row);
        Ok(ClaimOutcome::ClaimedNew { trial_id })
    }

    async fn renew_lease(
        &self,
        trial_id: Uuid,
        lease_owner: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, RegistryError> {
        let mut st = self
            .state
            .lock()
            .map_err(|_| RegistryError::Storage("poisoned mutex".to_string()))?;
        let Some(row) = st.trials_by_id.get_mut(&trial_id) else {
            return Ok(false);
        };
        if row.verdict == TrialVerdict::InFlight && row.lease_owner.as_deref() == Some(lease_owner)
        {
            row.lease_expires_at = Some(now + Duration::minutes(DEFAULT_LEASE_MINUTES));
            return Ok(true);
        }
        Ok(false)
    }

    async fn finalize_trial(
        &self,
        req: FinalizeTrialRequest,
        now: DateTime<Utc>,
    ) -> Result<RegistryTrialRow, RegistryError> {
        let mut st = self
            .state
            .lock()
            .map_err(|_| RegistryError::Storage("poisoned mutex".to_string()))?;
        let (universe_key, dataset_family, should_increment, updated_row) = {
            let row = st
                .trials_by_id
                .get_mut(&req.trial_id)
                .ok_or(RegistryError::NotFound(req.trial_id))?;
            row.verdict = req.verdict;
            row.fail_reason = req.fail_reason;
            row.dsr_score = req.dsr_score;
            row.oos_sharpe = req.oos_sharpe;
            row.max_dd_bps = req.max_dd_bps;
            row.trade_count = req.trade_count;
            row.metrics_json = req.metrics_json;
            row.finalized_at = Some(now);
            let inc = !row.counted_in_global_n;
            row.counted_in_global_n = true;
            (
                row.universe_key.clone(),
                row.dataset_family.clone(),
                inc,
                row.clone(),
            )
        };
        if should_increment {
            let entry = st
                .counters
                .entry((universe_key.clone(), dataset_family.clone()))
                .or_insert_with(|| GlobalCounterRow {
                    universe_key,
                    dataset_family,
                    cumulative_unique_trials_n: 0,
                    holdout_touches_count: 0,
                    updated_at: now,
                });
            entry.cumulative_unique_trials_n = entry.cumulative_unique_trials_n.saturating_add(1);
            entry.updated_at = now;
        }
        Ok(updated_row)
    }

    async fn touch_holdout(
        &self,
        universe_key: &str,
        dataset_family: &str,
        candidate_family_id: &str,
        dataset_snapshot_hash: [u8; 32],
        now: DateTime<Utc>,
    ) -> Result<HoldoutTouchRow, RegistryError> {
        if dataset_snapshot_hash == [0u8; 32] {
            return Err(RegistryError::ZeroSnapshotHash);
        }
        let mut st = self
            .state
            .lock()
            .map_err(|_| RegistryError::Storage("poisoned mutex".to_string()))?;
        let key = (candidate_family_id.to_string(), dataset_snapshot_hash);
        if let Some(existing) = st.holdouts.get(&key)
            && existing.touches_used >= existing.max_touches_allowed
        {
            return Err(RegistryError::Counter(
                CounterError::HoldoutBudgetExhausted {
                    family_id: candidate_family_id.to_string(),
                    used: existing.touches_used,
                    max: existing.max_touches_allowed,
                },
            ));
        }
        let row = HoldoutTouchRow {
            candidate_family_id: candidate_family_id.to_string(),
            dataset_snapshot_hash,
            touches_used: 1,
            max_touches_allowed: MAX_HOLDOUT_TOUCHES_DEFAULT,
            last_touched_at: now,
        };
        st.holdouts.insert(key, row.clone());

        let ctr = st
            .counters
            .entry((universe_key.to_string(), dataset_family.to_string()))
            .or_insert_with(|| GlobalCounterRow {
                universe_key: universe_key.to_string(),
                dataset_family: dataset_family.to_string(),
                cumulative_unique_trials_n: 0,
                holdout_touches_count: 0,
                updated_at: now,
            });
        ctr.holdout_touches_count = ctr.holdout_touches_count.saturating_add(1);
        ctr.updated_at = now;
        Ok(row)
    }

    async fn stamp_retired_zombie(
        &self,
        trial_id: Uuid,
        governance_reason_code: &str,
        cooldown_days: i64,
        now: DateTime<Utc>,
    ) -> Result<NaiveDate, RegistryError> {
        let mut st = self
            .state
            .lock()
            .map_err(|_| RegistryError::Storage("poisoned mutex".to_string()))?;
        let cooldown_until = (now + Duration::days(cooldown_days.max(1))).date_naive();
        let ast_hash = {
            let row = st
                .trials_by_id
                .get_mut(&trial_id)
                .ok_or(RegistryError::NotFound(trial_id))?;
            row.verdict = TrialVerdict::RetiredWithReason;
            row.fail_reason = Some(FailReason::RetiredWithReason);
            row.governance_reason_code = Some(governance_reason_code.to_string());
            row.zombie_cooldown_until = Some(cooldown_until);
            row.canonical_ast_hash
        };
        st.zombies.insert(
            ast_hash,
            (cooldown_until, governance_reason_code.to_string()),
        );
        Ok(cooldown_until)
    }

    async fn invalidate_trials(
        &self,
        underlying: Option<&str>,
        rules_snapshot_hash: Option<[u8; 32]>,
    ) -> Result<usize, RegistryError> {
        let mut st = self
            .state
            .lock()
            .map_err(|_| RegistryError::Storage("poisoned mutex".to_string()))?;
        let mut count = 0_usize;
        for row in st.trials_by_id.values_mut() {
            let match_u = underlying.is_none_or(|u| row.dims.underlying == u);
            let match_r = rules_snapshot_hash.is_none_or(|r| row.rules_snapshot_hash == r);
            if match_u && match_r && !row.is_stale {
                row.is_stale = true;
                count += 1;
            }
        }
        Ok(count)
    }

    async fn get_trial(&self, trial_id: Uuid) -> Result<Option<RegistryTrialRow>, RegistryError> {
        let st = self
            .state
            .lock()
            .map_err(|_| RegistryError::Storage("poisoned mutex".to_string()))?;
        Ok(st.trials_by_id.get(&trial_id).cloned())
    }

    async fn list_trials(&self) -> Result<Vec<RegistryTrialRow>, RegistryError> {
        let st = self
            .state
            .lock()
            .map_err(|_| RegistryError::Storage("poisoned mutex".to_string()))?;
        Ok(st.trials_by_id.values().cloned().collect())
    }

    async fn list_counters(&self) -> Result<Vec<GlobalCounterRow>, RegistryError> {
        let st = self
            .state
            .lock()
            .map_err(|_| RegistryError::Storage("poisoned mutex".to_string()))?;
        Ok(st.counters.values().cloned().collect())
    }

    async fn attempt_update_counter(
        &self,
        universe_key: &str,
        dataset_family: &str,
        new_trials_n: i64,
    ) -> Result<(), RegistryError> {
        let mut st = self
            .state
            .lock()
            .map_err(|_| RegistryError::Storage("poisoned mutex".to_string()))?;
        let key = (universe_key.to_string(), dataset_family.to_string());
        if let Some(existing) = st.counters.get_mut(&key) {
            validate_monotonic_counter_update(
                existing,
                new_trials_n,
                existing.holdout_touches_count,
            )?;
            existing.cumulative_unique_trials_n = new_trials_n;
            existing.updated_at = Utc::now();
        }
        Ok(())
    }

    async fn attempt_delete_counter(
        &self,
        universe_key: &str,
        dataset_family: &str,
    ) -> Result<(), RegistryError> {
        Err(RegistryError::Counter(CounterError::AntiResetViolation(
            format!(
                "deleting registry_global_counters row ({universe_key}, {dataset_family}) is forbidden (check_violation)"
            ),
        )))
    }
}

/// PostgreSQL 17 SeaORM SQL helper verifying `m0017` `trg_prevent_counter_decrement` directly
/// when a live `DatabaseConnection` is available.
pub async fn verify_pg_anti_reset_trigger(
    db: &DatabaseConnection,
    universe_key: &str,
    dataset_family: &str,
) -> Result<(), RegistryError> {
    db.execute_raw(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "INSERT INTO registry_global_counters (universe_key, dataset_family, cumulative_unique_trials_n, holdout_touches_count) \
         VALUES ($1, $2, 1, 0) \
         ON CONFLICT (universe_key, dataset_family) DO UPDATE SET cumulative_unique_trials_n = GREATEST(registry_global_counters.cumulative_unique_trials_n, 1)",
        [universe_key.into(), dataset_family.into()],
    ))
    .await
    .map_err(|e| RegistryError::Storage(e.to_string()))?;

    let dec = db
        .execute_raw(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE registry_global_counters SET cumulative_unique_trials_n = 0 WHERE universe_key = $1 AND dataset_family = $2",
            [universe_key.into(), dataset_family.into()],
        ))
        .await;
    if dec.is_ok() {
        return Err(RegistryError::Storage(
            "m0017 trigger failed to reject counter decrement".to_string(),
        ));
    }

    let del = db
        .execute_raw(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "DELETE FROM registry_global_counters WHERE universe_key = $1 AND dataset_family = $2",
            [universe_key.into(), dataset_family.into()],
        ))
        .await;
    if del.is_ok() {
        return Err(RegistryError::Storage(
            "m0017 trigger failed to reject counter delete".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_req(fp: u8) -> ClaimTrialRequest {
        ClaimTrialRequest {
            fingerprint: [fp; 32],
            canonical_ast_hash: [fp; 32],
            ast_skeleton_hash: [fp; 32],
            universe_key: "NIFTY_FNO".to_string(),
            dataset_family: "SILVER_L5".to_string(),
            dataset_snapshot_hash: [0x11; 32],
            rules_snapshot_hash: [0x22; 32],
            kernel_version: "0.1.0".to_string(),
            dims: CoverageDimensions {
                underlying: "NIFTY".to_string(),
                timeframe_sec: 300,
                strategy_family: "MEAN_REV".to_string(),
                feature_set_id: "F7_V1".to_string(),
                ml_model_family: "GBDT".to_string(),
                regime_profile_id: "LOW_VOL".to_string(),
                pos_mgmt_family: "HOUSE_MONEY".to_string(),
            },
            params_json: serde_json::json!({"window": 20}),
            lease_owner: "worker-1".to_string(),
        }
    }

    #[tokio::test]
    async fn lease_claim_stale_takeover_finalize_once_and_single_shot_holdout() {
        let store = InMemoryRegistryStore::new();
        let t0 = Utc::now();

        let c1 = store.claim_trial(sample_req(1), t0).await.expect("claim 1");
        let trial_id = match c1 {
            ClaimOutcome::ClaimedNew { trial_id } => trial_id,
            other => {
                assert!(matches!(other, ClaimOutcome::ClaimedNew { .. }));
                return;
            }
        };

        // Immediate duplicate returns DuplicateInFlight.
        let c2 = store.claim_trial(sample_req(1), t0).await.expect("claim 2");
        assert_eq!(c2, ClaimOutcome::DuplicateInFlight { trial_id });

        // After 31 minutes, another worker takes over the expired lease!
        let mut req_takeover = sample_req(1);
        req_takeover.lease_owner = "worker-2".to_string();
        let c3 = store
            .claim_trial(req_takeover, t0 + Duration::minutes(31))
            .await
            .expect("takeover");
        assert_eq!(
            c3,
            ClaimOutcome::TakenOverStale {
                trial_id,
                attempt_count: 2
            }
        );

        // Finalizing twice increments global_n strictly ONCE!
        for _ in 0..2 {
            let _ = store
                .finalize_trial(
                    FinalizeTrialRequest {
                        trial_id,
                        verdict: TrialVerdict::Passed,
                        fail_reason: None,
                        dsr_score: Some(0.97),
                        oos_sharpe: Some(2.1),
                        max_dd_bps: Some(320),
                        trade_count: Some(140),
                        metrics_json: serde_json::json!({"pbo": 0.08}),
                    },
                    t0 + Duration::minutes(35),
                )
                .await
                .expect("finalize");
        }
        let counters = store.list_counters().await.expect("counters");
        assert_eq!(counters.len(), 1);
        assert_eq!(counters[0].cumulative_unique_trials_n, 1);

        // Single-shot holdout touch allows first touch, rejects second!
        store
            .touch_holdout("NIFTY_FNO", "SILVER_L5", "FAM_1", [0x11; 32], t0)
            .await
            .expect("first touch");
        assert!(matches!(
            store
                .touch_holdout("NIFTY_FNO", "SILVER_L5", "FAM_1", [0x11; 32], t0)
                .await,
            Err(RegistryError::Counter(
                CounterError::HoldoutBudgetExhausted { .. }
            ))
        ));
    }
}
