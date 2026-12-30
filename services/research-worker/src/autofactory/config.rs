//! Bounded `autofactory_config` singleton schema & `m0018` CHECK parity validator (`tf-p4-f4-t2`).

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Validation errors returned when `autofactory_config` violates `m0018` hard bounds (`HTTP 422`).
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum AutoFactoryError {
    /// Configuration field violated `m0018` CHECK bounds (`ERR_BOUNDS_VIOLATION`).
    #[error("ERR_BOUNDS_VIOLATION: {0}")]
    BoundsViolation(String),
}

/// Singleton AutoFactory configuration (`autonomy_enabled` defaults strictly to `false`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutoFactoryConfig {
    /// Master autonomy toggle (strictly `false` on fresh install; independent of C19 Kill Switch).
    pub autonomy_enabled: bool,
    /// Nightly unique C14 trial ceiling (`100..=100_000`, default `5_000`).
    pub max_trials_per_night: u32,
    /// Nightly GPU compute budget (`0.5..=18.0`, default `6.0`).
    pub max_gpu_hours: f32,
    /// Daily remote LLM USD spend ceiling (`0.0..=50.0`, default `0.0` = local $0 AI only).
    pub max_llm_usd_per_day: f64,
    /// Cooperative preemption time in IST (`"08:40"`, strictly before `08:45 IST`).
    pub preempt_before_open_ist: String,
    /// Maximum active `PAPER_SHADOW` slots (`2..=50`, default `10`).
    pub max_shadow_slots: u16,
    /// Minimum trading days in `PAPER_SHADOW` before Stage 7 graduation (`5..=90`, default `10`).
    pub min_shadow_days: u16,
    /// Minimum trades in `PAPER_SHADOW` before Stage 7 graduation (`10..=500`, default `30`).
    pub min_shadow_trades: u16,
    /// Minimum C05 Stage 5 OOS Sharpe lift (`0.05..=0.50`, default `0.10`).
    pub ablation_min_sharpe_lift: f32,
    /// Maximum Stage 1 objectives selected per night (`1..=10`, default `3`).
    pub max_objectives_per_night: usize,
}

impl Default for AutoFactoryConfig {
    fn default() -> Self {
        Self {
            autonomy_enabled: false,
            max_trials_per_night: 5_000,
            max_gpu_hours: 6.0,
            max_llm_usd_per_day: 0.0,
            preempt_before_open_ist: "08:40".to_string(),
            max_shadow_slots: 10,
            min_shadow_days: 10,
            min_shadow_trades: 30,
            ablation_min_sharpe_lift: 0.10,
            max_objectives_per_night: 3,
        }
    }
}

impl AutoFactoryConfig {
    /// Enforce all `m0018` CHECK bounds (`422 ERR_BOUNDS_VIOLATION` on breach).
    pub fn validate(&self) -> Result<(), AutoFactoryError> {
        if !(100..=100_000).contains(&self.max_trials_per_night) {
            return Err(AutoFactoryError::BoundsViolation(
                "max_trials_per_night must be in 100..=100000".to_string(),
            ));
        }
        if !self.max_gpu_hours.is_finite() || !(0.5..=18.0).contains(&self.max_gpu_hours) {
            return Err(AutoFactoryError::BoundsViolation(
                "max_gpu_hours must be in 0.5..=18.0".to_string(),
            ));
        }
        if !self.max_llm_usd_per_day.is_finite()
            || !(0.0..=50.0).contains(&self.max_llm_usd_per_day)
        {
            return Err(AutoFactoryError::BoundsViolation(
                "max_llm_usd_per_day must be in 0.0..=50.0".to_string(),
            ));
        }
        if !(2..=50).contains(&self.max_shadow_slots) {
            return Err(AutoFactoryError::BoundsViolation(
                "max_shadow_slots must be in 2..=50".to_string(),
            ));
        }
        if !(5..=90).contains(&self.min_shadow_days) {
            return Err(AutoFactoryError::BoundsViolation(
                "min_shadow_days must be in 5..=90".to_string(),
            ));
        }
        if !(10..=500).contains(&self.min_shadow_trades) {
            return Err(AutoFactoryError::BoundsViolation(
                "min_shadow_trades must be in 10..=500".to_string(),
            ));
        }
        if !self.ablation_min_sharpe_lift.is_finite()
            || !(0.05..=0.50).contains(&self.ablation_min_sharpe_lift)
        {
            return Err(AutoFactoryError::BoundsViolation(
                "ablation_min_sharpe_lift must be in 0.05..=0.50".to_string(),
            ));
        }
        if !(1..=10).contains(&self.max_objectives_per_night) {
            return Err(AutoFactoryError::BoundsViolation(
                "max_objectives_per_night must be in 1..=10".to_string(),
            ));
        }
        Ok(())
    }
}
