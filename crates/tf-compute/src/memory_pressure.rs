//! Compute Engine Unified Memory `<= 50%` cap, `256 MiB` tiling, and memory-pressure state machine
//! (`tf-p3-f2-t3`): halves tiles on `WARN` (`128 MiB`) and transitions to `DegradedCpu` +
//! `P1` alert payload (`tf.compute.telemetry` + `tf.alerts.emit.p1`) on `CRITICAL`.

use serde::{Deserialize, Serialize};
use tf_sys_apple::{PRESSURE_CRITICAL, PRESSURE_NORMAL, PRESSURE_WARN};

use crate::backend::ComputeError;

/// Default maximum compute tile size (`256 MiB`).
pub const DEFAULT_TILE_BYTES: usize = 256 * 1024 * 1024;
/// Hard ceiling on unified GPU memory usage percentage (`<= 50%`).
pub const MAX_UNIFIED_MEM_CAP_PCT: u8 = 50;
/// Alert code emitted to `tf.alerts.emit.p1` on `PRESSURE_CRITICAL`.
pub const ALERT_CODE_MEMORY_PRESSURE_CRITICAL: &str = "COMPUTE_MEMORY_PRESSURE_CRITICAL";

/// Compute execution health state derived from host memory pressure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ComputePressureState {
    /// Normal operation (`tile_bytes = 256 MiB`).
    Normal,
    /// Memory warning (`tile_bytes` halved to `128 MiB`).
    WarnThrottled,
    /// Critical pressure: GPU buffers drained, Lane 3 paused, degraded to CPU SIMD (`P1` alert).
    DegradedCpu,
}

/// Telemetry & alert directive produced by [`UnifiedMemoryBudget::evaluate_pressure`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryPressureDirective {
    /// Resulting compute pressure state.
    pub state: ComputePressureState,
    /// Effective maximum tile size in bytes (`<= 256 MiB`).
    pub active_tile_bytes: usize,
    /// Maximum GPU unified memory allocation budget (`<= 50%` of total RAM).
    pub max_gpu_budget_bytes: u64,
    /// `true` when Lane 3 sweeps must pause and GPU buffers must drain immediately.
    pub pause_lane3_and_drain_gpu: bool,
    /// Optional `tf.alerts.emit.p1` code emitted on `CRITICAL`.
    pub p1_alert_code: Option<String>,
}

/// Validated Unified Memory budget enforcing `<= 50%` RAM cap and `<= 256 MiB` tiling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnifiedMemoryBudget {
    /// Total installed unified/host RAM in bytes.
    pub total_unified_mem_bytes: u64,
    /// Configured cap percentage (`1..=50`).
    pub cap_pct: u8,
    /// Base tile size (`<= 256 MiB`).
    pub base_tile_bytes: usize,
}

impl UnifiedMemoryBudget {
    /// Construct a validated budget, hard-failing if `cap_pct == 0` or `cap_pct > 50` (`TF_UNIFIED_MEM_CAP_PCT`).
    pub fn new(total_unified_mem_bytes: u64, cap_pct: u8) -> Result<Self, ComputeError> {
        if cap_pct == 0 || cap_pct > MAX_UNIFIED_MEM_CAP_PCT {
            return Err(ComputeError::MemoryCapExceeded(cap_pct));
        }
        Ok(Self {
            total_unified_mem_bytes,
            cap_pct,
            base_tile_bytes: DEFAULT_TILE_BYTES,
        })
    }

    /// Maximum GPU allocation budget in bytes (`total_unified_mem_bytes * cap_pct / 100`).
    #[must_use]
    pub const fn max_gpu_budget_bytes(&self) -> u64 {
        ((self.total_unified_mem_bytes as u128 * self.cap_pct as u128) / 100) as u64
    }

    /// Compute active tile sizing & Lane 3 degradation directive for raw pressure `level` (`0..=2`).
    #[must_use]
    pub fn evaluate_pressure(&self, pressure_level: u8) -> MemoryPressureDirective {
        let cap_bytes = self.max_gpu_budget_bytes();
        let clamped_base = self
            .base_tile_bytes
            .min(DEFAULT_TILE_BYTES)
            .min(usize::try_from(cap_bytes).unwrap_or(usize::MAX));

        match pressure_level {
            PRESSURE_NORMAL => MemoryPressureDirective {
                state: ComputePressureState::Normal,
                active_tile_bytes: clamped_base,
                max_gpu_budget_bytes: cap_bytes,
                pause_lane3_and_drain_gpu: false,
                p1_alert_code: None,
            },
            PRESSURE_WARN => MemoryPressureDirective {
                state: ComputePressureState::WarnThrottled,
                active_tile_bytes: (clamped_base / 2).max(16_384),
                max_gpu_budget_bytes: cap_bytes,
                pause_lane3_and_drain_gpu: false,
                p1_alert_code: None,
            },
            PRESSURE_CRITICAL.. => MemoryPressureDirective {
                state: ComputePressureState::DegradedCpu,
                active_tile_bytes: (clamped_base / 4).max(16_384),
                max_gpu_budget_bytes: cap_bytes,
                pause_lane3_and_drain_gpu: true,
                p1_alert_code: Some(ALERT_CODE_MEMORY_PRESSURE_CRITICAL.to_string()),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_pressure_enforces_50pct_cap_halves_on_warn_and_degrades_on_critical() {
        assert_eq!(
            UnifiedMemoryBudget::new(64 * 1024 * 1024 * 1024, 51),
            Err(ComputeError::MemoryCapExceeded(51))
        );
        assert_eq!(
            UnifiedMemoryBudget::new(64 * 1024 * 1024 * 1024, 0),
            Err(ComputeError::MemoryCapExceeded(0))
        );

        let budget = UnifiedMemoryBudget::new(32 * 1024 * 1024 * 1024, 50).expect("valid 50%");
        assert_eq!(budget.max_gpu_budget_bytes(), 16 * 1024 * 1024 * 1024);

        let norm = budget.evaluate_pressure(PRESSURE_NORMAL);
        assert_eq!(norm.state, ComputePressureState::Normal);
        assert_eq!(norm.active_tile_bytes, DEFAULT_TILE_BYTES);
        assert!(!norm.pause_lane3_and_drain_gpu);

        let warn = budget.evaluate_pressure(PRESSURE_WARN);
        assert_eq!(warn.state, ComputePressureState::WarnThrottled);
        assert_eq!(warn.active_tile_bytes, DEFAULT_TILE_BYTES / 2);
        assert!(!warn.pause_lane3_and_drain_gpu);

        let crit = budget.evaluate_pressure(PRESSURE_CRITICAL);
        assert_eq!(crit.state, ComputePressureState::DegradedCpu);
        assert!(crit.pause_lane3_and_drain_gpu);
        assert_eq!(
            crit.p1_alert_code.as_deref(),
            Some(ALERT_CODE_MEMORY_PRESSURE_CRITICAL)
        );
    }
}
