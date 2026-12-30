#![forbid(unsafe_code)]
//! TrueFill C15 hardware-agnostic compute engine (`#![forbid(unsafe_code)]`):
//! - 6-method `ComputeBackend` trait (`MetalBackend` on Apple Silicon, `CpuSimdBackend` on Linux)
//! - Stateless `Philox4x32-10` PRNG shared bit-identically across backends (`RFC-C15-02`)
//! - `128 B` cache-line-padded `SpscRing128` (`rtrb`) & `ThreadQosRole` pinning
//! - Bounded `<= 2_000 ms` startup CPU-vs-Metal crossover auto-tuner (`RFC-C15-01`)
//! - Unified Memory `<= 50%` cap + `256 MiB` tiling + memory-pressure state machine
//! - 5-kernel CPU <-> Metal parity self-test suite (`m0017` `compute_parity_runs`).

/// Bounded `<= 2_000 ms` startup CPU-vs-Metal crossover autotuner (`tf-p3-f2-t3`).
pub mod autotune;
/// Six-method `ComputeBackend` trait & stateless `Philox4x32-10` PRNG (`tf-p3-f2-t2`).
pub mod backend;
/// Portable pure-Rust `faer` + `rayon` + `candle` `CpuSimdBackend` (`tf-p3-f2-t2`).
pub mod cpu_simd;
/// Adaptive exponential+binary-search crossover tuner (`tf-p3-f9-t5`, `RFC-C15-01`).
pub mod crossover_tuner;
/// Unknown-hardware single-host auto-detection generating `infra/.env.host-auto`.
pub mod host_probe;
/// Unified Memory `<= 50%` cap, `256 MiB` tiling & pressure degradation (`tf-p3-f2-t3`).
pub mod memory_pressure;
/// Apple Silicon `MetalBackend` adapter with `< 50 ms` CPU fallback (`tf-p3-f2-t2`).
pub mod metal;
/// Five-kernel CPU <-> Metal parity verification suite (`tf-p3-f2-t4`).
pub mod parity;
/// Domain QoS role pinning (`tf-p3-f2-t2`).
pub mod qos;
/// `128 B` cache-line-padded lock-free SPSC ring (`rtrb`, `tf-p3-f2-t2`).
pub mod spsc;

pub use autotune::{
    AUTOTUNE_HARD_BUDGET_MS, AUTOTUNE_TTL_SECS, AutotuneThresholds, autotune_cache_key,
    calibrate_crossover_thresholds, load_or_calibrate_autotune, persist_autotune_thresholds,
};
pub use backend::{
    ActiveComputeBackend, ComputeBackend, ComputeError, FeatureScreenBatch, philox_index,
    philox_key_from_seed, philox4x32_10,
};
pub use cpu_simd::CpuSimdBackend;
pub use crossover_tuner::{
    CrossoverRouter, CrossoverTunerConfig, KernelKind, calibrate_and_persist_crossover,
    run_crossover_tuner,
};
pub use host_probe::{ComputeBackendKind, HostProbeInputs, HostRuntimeProfile};
pub use memory_pressure::{
    ALERT_CODE_MEMORY_PRESSURE_CRITICAL, ComputePressureState, DEFAULT_TILE_BYTES,
    MAX_UNIFIED_MEM_CAP_PCT, MemoryPressureDirective, UnifiedMemoryBudget,
};
pub use metal::MetalBackend;
pub use parity::{
    ALERT_CODE_METAL_PARITY_FAIL, ComputeParityReport, MAX_AMX_COV_ABS_ERR, MAX_BLACK76_REL_ERR,
    MAX_INDICATOR_REL_ERR, MAX_INFER_ABS_ERR, MIN_BOOTSTRAP_KS_PVALUE,
    run_five_kernel_parity_self_test, two_sample_ks_pvalue,
};
pub use qos::{ThreadQosRole, pin_thread_qos};
pub use spsc::{CachePadded128, SpscConsumer128, SpscProducer128, SpscRing128};

use arc_swap as _;
use smallvec as _;

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-compute"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-compute");
    }
}
