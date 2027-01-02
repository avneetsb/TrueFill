//! Search registry monotonic global-N counters and single-shot holdout-touch guard (`tf-p3-f3-t3`,
//! , `ARCH-07`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Default maximum holdout touches permitted per `(candidate_family_id, dataset_snapshot_hash)`.
pub const MAX_HOLDOUT_TOUCHES_DEFAULT: i32 = 1;

/// Typed errors enforcing monotonic `global_n` and single-shot holdout budget invariants.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum CounterError {
    /// Attempted to decrement or delete `registry_global_counters` (`check_violation`).
    #[error("Search registry anti-reset check_violation: {0}")]
    AntiResetViolation(String),
    /// Candidate family already exhausted its single-shot holdout evaluation budget.
    #[error("holdout touch budget exhausted for family '{family_id}' ({used}/{max})")]
    HoldoutBudgetExhausted {
        /// Candidate strategy family ID.
        family_id: String,
        /// Already consumed touches.
        used: i32,
        /// Configured ceiling (`1`).
        max: i32,
    },
    /// Database/storage failure.
    #[error("registry counter store error: {0}")]
    Store(String),
}

/// Monotonic multiple-testing counter row mirroring `m0017` `registry_global_counters`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlobalCounterRow {
    /// Trading universe key (e.g. `"NIFTY_FNO"`).
    pub universe_key: String,
    /// Dataset family (e.g. `"SILVER_L5"`).
    pub dataset_family: String,
    /// Strictly non-decreasing unique trial count `N` (DSR/PBO denominator).
    pub cumulative_unique_trials_n: i64,
    /// Strictly non-decreasing holdout touch counter.
    pub holdout_touches_count: i64,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Holdout touch row mirroring `m0017` `registry_holdout_touches`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldoutTouchRow {
    /// Candidate strategy family ID.
    pub candidate_family_id: String,
    /// Data pipeline dataset snapshot hash (`32 B`).
    pub dataset_snapshot_hash: [u8; 32],
    /// Consumed holdout touches (`>= 1`).
    pub touches_used: i32,
    /// Ceiling (`1`).
    pub max_touches_allowed: i32,
    /// Timestamp of last touch.
    pub last_touched_at: DateTime<Utc>,
}

/// Validate a proposed update to [`GlobalCounterRow`] enforcing the exact `m0017`
/// `fn_prevent_counter_decrement` invariant in pure Rust before/alongside SQL triggers.
pub fn validate_monotonic_counter_update(
    old: &GlobalCounterRow,
    new_trials_n: i64,
    new_holdout_count: i64,
) -> Result<(), CounterError> {
    if new_trials_n < old.cumulative_unique_trials_n {
        return Err(CounterError::AntiResetViolation(format!(
            "cumulative_unique_trials_n cannot decrease ({} -> {new_trials_n})",
            old.cumulative_unique_trials_n
        )));
    }
    if new_holdout_count < old.holdout_touches_count {
        return Err(CounterError::AntiResetViolation(format!(
            "holdout_touches_count cannot decrease ({} -> {new_holdout_count})",
            old.holdout_touches_count
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monotonic_counter_guard_rejects_decrements() {
        let row = GlobalCounterRow {
            universe_key: "NIFTY_FNO".to_string(),
            dataset_family: "SILVER_L5".to_string(),
            cumulative_unique_trials_n: 42,
            holdout_touches_count: 3,
            updated_at: Utc::now(),
        };
        assert!(validate_monotonic_counter_update(&row, 43, 3).is_ok());
        assert!(matches!(
            validate_monotonic_counter_update(&row, 41, 3),
            Err(CounterError::AntiResetViolation(_))
        ));
        assert!(matches!(
            validate_monotonic_counter_update(&row, 42, 2),
            Err(CounterError::AntiResetViolation(_))
        ));
    }
}
