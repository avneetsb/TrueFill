//! Adaptive `<= 2_000 ms` startup CPU-vs-Metal crossover auto-tuner (`tf-p3-f9-t5`, promoting
//! `RFC-C15-01` into v1) sweeping `[64..32_768]` with exponential + binary search, thermal/battery
//! awareness via `host_probe`, Valkey persistence (`tf:c15:autotune:{chip_id}`), and deterministic
//! pure-CPU routing on non-Metal Linux/cloud VMs.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use app_cache::CacheStore;
use serde::{Deserialize, Serialize};
use tf_black76::Black76Input;
use tf_sys_apple::Black76GreeksOutput;

use crate::autotune::{AUTOTUNE_HARD_BUDGET_MS, AutotuneThresholds, persist_autotune_thresholds};
use crate::backend::{ActiveComputeBackend, ComputeBackend, ComputeError};
use crate::cpu_simd::CpuSimdBackend;
use crate::host_probe::HostProbeInputs;
use crate::metal::MetalBackend;

/// Minimum batch size evaluated in the adaptive crossover search (`64`).
pub const CROSSOVER_MIN_BATCH: usize = 64;
/// Maximum batch size evaluated in the adaptive crossover search (`32_768`).
pub const CROSSOVER_MAX_BATCH: usize = 32_768;

/// Kernel routing target selected purely for performance (zero numerical semantic change).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum KernelKind {
    /// Batched Black-76 option pricing & Greeks.
    Black76,
    /// Causal SoA indicator/feature screening.
    Indicators,
    /// Stateless `Philox4x32-10` Monte Carlo bootstrap.
    Bootstrap,
    /// Batched linear/ML inference.
    Infer,
}

/// Thermal & hardware inputs controlling crossover auto-tuning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrossoverTunerConfig {
    /// Unique chip / host profile identifier used in `tf:c15:autotune:{chip_id}`.
    pub chip_id: String,
    /// Host probe hardware snapshot (AC power, fanless, Metal availability).
    pub host: HostProbeInputs,
    /// Hard wall-clock deadline (`<= 2_000 ms`).
    pub deadline_ms: u64,
}

/// Runtime kernel router backed by calibrated [`AutotuneThresholds`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossoverRouter {
    /// Calibrated per-kernel crossover sizes.
    pub thresholds: AutotuneThresholds,
    /// Whether fanless / battery thermal throttle raises GPU crossover by `2x` to avoid heat spikes.
    pub thermal_conservative: bool,
}

impl CrossoverRouter {
    /// Choose `Metal` vs `CpuSimd` strictly for performance routing (identical numerical output!).
    #[must_use]
    pub fn route(&self, kernel: KernelKind, batch_size: usize) -> ActiveComputeBackend {
        if self.thresholds.selected_backend == ActiveComputeBackend::CpuSimd {
            return ActiveComputeBackend::CpuSimd;
        }
        let base_min = match kernel {
            KernelKind::Black76 => self.thresholds.black76_min_batch,
            KernelKind::Indicators => self.thresholds.screen_min_batch,
            KernelKind::Bootstrap => self.thresholds.bootstrap_min_paths,
            KernelKind::Infer => self.thresholds.infer_min_batch,
        };
        let eff_min = if self.thermal_conservative {
            base_min.saturating_mul(2)
        } else {
            base_min
        };
        if batch_size >= eff_min {
            ActiveComputeBackend::Metal
        } else {
            ActiveComputeBackend::CpuSimd
        }
    }
}

/// Run the exponential + binary-search crossover calibration bounded strictly by `<= 2_000 ms`.
pub fn run_crossover_tuner(cfg: &CrossoverTunerConfig) -> CrossoverRouter {
    let started = Instant::now();
    let deadline =
        started + Duration::from_millis(cfg.deadline_ms.clamp(50, AUTOTUNE_HARD_BUDGET_MS));
    let thermal_conservative = cfg.host.has_battery;
    let calibrated_at_ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0_i64, |d| i64::try_from(d.as_nanos()).unwrap_or(0));

    if !cfg.host.is_apple_silicon {
        return CrossoverRouter {
            thresholds: AutotuneThresholds {
                chip_id: cfg.chip_id.clone(),
                selected_backend: ActiveComputeBackend::CpuSimd,
                black76_min_batch: usize::MAX,
                screen_min_batch: usize::MAX,
                bootstrap_min_paths: usize::MAX,
                infer_min_batch: usize::MAX,
                calibrated_at_ns,
                elapsed_ms: started.elapsed().as_millis() as u64,
            },
            thermal_conservative,
        };
    }

    let cpu = CpuSimdBackend::new();
    let metal = MetalBackend::new();
    if metal.is_degraded_to_cpu() {
        return CrossoverRouter {
            thresholds: AutotuneThresholds {
                chip_id: cfg.chip_id.clone(),
                selected_backend: ActiveComputeBackend::CpuSimd,
                black76_min_batch: usize::MAX,
                screen_min_batch: usize::MAX,
                bootstrap_min_paths: usize::MAX,
                infer_min_batch: usize::MAX,
                calibrated_at_ns,
                elapsed_ms: started.elapsed().as_millis() as u64,
            },
            thermal_conservative,
        };
    }

    // Phase 1: Exponential bracket search over [64, 128, 256, ..., 32_768] for Black-76.
    let mut lo = CROSSOVER_MIN_BATCH;
    let mut hi = CROSSOVER_MAX_BATCH;
    let mut found_hi = false;
    let mut size = CROSSOVER_MIN_BATCH;
    while size <= CROSSOVER_MAX_BATCH && Instant::now() < deadline {
        if metal_wins_black76(&cpu, &metal, size) {
            hi = size;
            found_hi = true;
            break;
        }
        lo = size;
        size = size.saturating_mul(2);
    }

    // Phase 2: Bounded binary search refinement inside (lo, hi] while wall budget permits.
    let black76_min_batch = if found_hi {
        let mut left = lo;
        let mut right = hi;
        while right.saturating_sub(left) > 128 && Instant::now() < deadline {
            let mid = left + (right - left) / 2;
            if metal_wins_black76(&cpu, &metal, mid) {
                right = mid;
            } else {
                left = mid;
            }
        }
        right
    } else {
        CROSSOVER_MAX_BATCH
    };

    CrossoverRouter {
        thresholds: AutotuneThresholds {
            chip_id: cfg.chip_id.clone(),
            selected_backend: ActiveComputeBackend::Metal,
            black76_min_batch,
            screen_min_batch: (black76_min_batch / 2).clamp(256, 8_192),
            bootstrap_min_paths: black76_min_batch.clamp(512, 16_384),
            infer_min_batch: (black76_min_batch / 2).clamp(256, 8_192),
            calibrated_at_ns,
            elapsed_ms: started.elapsed().as_millis() as u64,
        },
        thermal_conservative,
    }
}

fn metal_wins_black76(cpu: &CpuSimdBackend, metal: &MetalBackend, n: usize) -> bool {
    let inputs: Vec<Black76Input> = (0..n)
        .map(|i| Black76Input {
            forward: 24_500.0,
            strike: 24_000.0 + ((i % 31) as f32) * 50.0,
            time_years: 7.0 / 365.0,
            rate: 0.065,
            sigma: 0.16,
            is_call: if (i & 1) == 0 { 1.0 } else { 0.0 },
            _pad0: 0.0,
            _pad1: 0.0,
        })
        .collect();
    let mut c_out = vec![Black76GreeksOutput::default(); n];
    let mut m_out = vec![Black76GreeksOutput::default(); n];

    let t0 = Instant::now();
    let _ = cpu.price_black76_batch(&inputs, &mut c_out);
    let d_cpu = t0.elapsed();

    let t1 = Instant::now();
    let _ = metal.price_black76_batch(&inputs, &mut m_out);
    let d_metal = t1.elapsed();

    d_metal <= d_cpu
}

/// Run crossover tuner and persist winning thresholds into Valkey `tf:c15:autotune:{chip_id}`.
pub async fn calibrate_and_persist_crossover(
    cache: &dyn CacheStore,
    cfg: &CrossoverTunerConfig,
) -> Result<CrossoverRouter, ComputeError> {
    let router = run_crossover_tuner(cfg);
    persist_autotune_thresholds(cache, &router.thresholds).await?;
    Ok(router)
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_cache::InMemoryCache;

    #[tokio::test]
    async fn crossover_tuner_routes_linux_cpu_and_apple_thermal_within_2000ms() {
        let cache = InMemoryCache::default();

        // 1. Non-Metal Linux cloud VM -> deterministically selects CpuSimdBackend with 0 errors.
        let linux_cfg = CrossoverTunerConfig {
            chip_id: "aws-c7i-linux".to_string(),
            host: HostProbeInputs {
                total_ram_gb: 32,
                usable_free_disk_gb: 200,
                cpu_cores: 8,
                has_battery: false,
                is_apple_silicon: false,
            },
            deadline_ms: AUTOTUNE_HARD_BUDGET_MS,
        };
        let linux_router = calibrate_and_persist_crossover(&cache, &linux_cfg)
            .await
            .expect("linux crossover");
        assert_eq!(
            linux_router.route(KernelKind::Black76, 65_536),
            ActiveComputeBackend::CpuSimd
        );
        assert!(linux_router.thresholds.elapsed_ms <= AUTOTUNE_HARD_BUDGET_MS);

        // 2. Battery-powered Apple host raises GPU routing crossover conservatively while staying <= 2_000 ms.
        let fanless_cfg = CrossoverTunerConfig {
            chip_id: "mac-fanless-test".to_string(),
            host: HostProbeInputs {
                total_ram_gb: 24,
                usable_free_disk_gb: 120,
                cpu_cores: 10,
                has_battery: true,
                is_apple_silicon: cfg!(all(target_os = "macos", target_arch = "aarch64")),
            },
            deadline_ms: AUTOTUNE_HARD_BUDGET_MS,
        };
        let fanless_router = calibrate_and_persist_crossover(&cache, &fanless_cfg)
            .await
            .expect("fanless crossover");
        assert!(fanless_router.thermal_conservative);
        assert!(fanless_router.thresholds.elapsed_ms <= AUTOTUNE_HARD_BUDGET_MS);
        // Tiny batch (16) ALWAYS stays on P-core CPU regardless of host!
        assert_eq!(
            fanless_router.route(KernelKind::Black76, 16),
            ActiveComputeBackend::CpuSimd
        );
    }
}
