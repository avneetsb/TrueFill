//! Bounded `<= 2_000 ms` startup CPU-vs-Metal crossover autotuner (`tf-p3-f2-t3`) persisting
//! per-kernel routing thresholds in Valkey (`tf:compute:autotune:{chip_id}`, TTL `604_800 s` = 7 d)
//! via `app-cache` (`SingleFlightGroup`, zero `KEYS` commands).

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use app_cache::{CacheStore, SingleFlightGroup, set_json, single_flight_get_or_load_json};
use serde::{Deserialize, Serialize};
use tf_black76::Black76Input;
use tf_sys_apple::Black76GreeksOutput;

use crate::backend::{ActiveComputeBackend, ComputeBackend, ComputeError};
use crate::cpu_simd::CpuSimdBackend;
use crate::metal::MetalBackend;

/// Seven-day Valkey cache TTL (`604_800` seconds).
pub const AUTOTUNE_TTL_SECS: u64 = 604_800;
/// Hard startup wall-clock budget (`2_000 ms`).
pub const AUTOTUNE_HARD_BUDGET_MS: u64 = 2_000;
/// Canonical crossover sweep ladder `[256..16_384]`.
pub const AUTOTUNE_BATCH_LADDER: [usize; 7] = [256, 512, 1_024, 2_048, 4_096, 8_192, 16_384];

/// Cached CPU-vs-Metal crossover thresholds persisted at `tf:compute:autotune:{chip_id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutotuneThresholds {
    /// Host chip identifier (e.g. `apple-m4-pro` or `linux-x86_64`).
    pub chip_id: String,
    /// Active preferred backend (`METAL` or `CPU_SIMD`).
    pub selected_backend: ActiveComputeBackend,
    /// Minimum batch size where Metal outperforms CPU for Black-76 pricing.
    pub black76_min_batch: usize,
    /// Minimum series length where Metal/GPU routing beats CPU for feature screening.
    pub screen_min_batch: usize,
    /// Minimum Monte Carlo path count where Metal beats CPU.
    pub bootstrap_min_paths: usize,
    /// Minimum inference rows where Metal beats CPU.
    pub infer_min_batch: usize,
    /// Calibration timestamp (UTC ns).
    pub calibrated_at_ns: i64,
    /// Wall-clock calibration time in milliseconds (`<= 2_000 ms`).
    pub elapsed_ms: u64,
}

/// Format exact Valkey key `tf:compute:autotune:{chip_id}`.
#[must_use]
pub fn autotune_cache_key(chip_id: &str) -> String {
    format!("tf:compute:autotune:{chip_id}")
}

/// Run the bounded `<= 2_000 ms` startup crossover micro-benchmark across `AUTOTUNE_BATCH_LADDER`.
pub fn calibrate_crossover_thresholds(
    chip_id: &str,
    has_metal: bool,
    budget_ms: u64,
) -> AutotuneThresholds {
    let started = Instant::now();
    let deadline = started + Duration::from_millis(budget_ms.clamp(50, AUTOTUNE_HARD_BUDGET_MS));
    let calibrated_at_ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0_i64, |d| i64::try_from(d.as_nanos()).unwrap_or(0));

    if !has_metal {
        return AutotuneThresholds {
            chip_id: chip_id.to_string(),
            selected_backend: ActiveComputeBackend::CpuSimd,
            black76_min_batch: usize::MAX,
            screen_min_batch: usize::MAX,
            bootstrap_min_paths: usize::MAX,
            infer_min_batch: usize::MAX,
            calibrated_at_ns,
            elapsed_ms: started.elapsed().as_millis() as u64,
        };
    }

    let cpu = CpuSimdBackend::new();
    let metal = MetalBackend::new();
    if metal.is_degraded_to_cpu() {
        return AutotuneThresholds {
            chip_id: chip_id.to_string(),
            selected_backend: ActiveComputeBackend::CpuSimd,
            black76_min_batch: usize::MAX,
            screen_min_batch: usize::MAX,
            bootstrap_min_paths: usize::MAX,
            infer_min_batch: usize::MAX,
            calibrated_at_ns,
            elapsed_ms: started.elapsed().as_millis() as u64,
        };
    }

    let mut black76_min = 4_096_usize;
    for &n in &AUTOTUNE_BATCH_LADDER {
        if Instant::now() >= deadline {
            break;
        }
        let inputs: Vec<Black76Input> = (0..n)
            .map(|i| Black76Input {
                forward: 24_500.0,
                strike: 24_000.0 + ((i % 21) as f32) * 50.0,
                time_years: 7.0 / 365.0,
                rate: 0.065,
                sigma: 0.16,
                is_call: if (i & 1) == 0 { 1.0 } else { 0.0 },
                _pad0: 0.0,
                _pad1: 0.0,
            })
            .collect();
        let mut out_cpu = vec![Black76GreeksOutput::default(); n];
        let mut out_gpu = vec![Black76GreeksOutput::default(); n];

        let t_cpu = Instant::now();
        let _ = cpu.price_black76_batch(&inputs, &mut out_cpu);
        let d_cpu = t_cpu.elapsed();

        let t_gpu = Instant::now();
        let _ = metal.price_black76_batch(&inputs, &mut out_gpu);
        let d_gpu = t_gpu.elapsed();

        if d_gpu <= d_cpu {
            black76_min = n;
            break;
        }
    }

    let mut infer_min = 2_048_usize;
    for &n in &[256_usize, 1_024, 4_096] {
        if Instant::now() >= deadline {
            break;
        }
        let cols = 16_usize;
        let feats = vec![0.25_f32; n * cols];
        let weights = vec![0.1_f32; cols];
        let mut out_cpu = vec![0.0_f32; n];
        let mut out_gpu = vec![0.0_f32; n];

        let t_cpu = Instant::now();
        let _ = cpu.infer_batch(&feats, n, cols, &weights, 0.01, &mut out_cpu);
        let d_cpu = t_cpu.elapsed();

        let t_gpu = Instant::now();
        let _ = metal.infer_batch(&feats, n, cols, &weights, 0.01, &mut out_gpu);
        let d_gpu = t_gpu.elapsed();

        if d_gpu <= d_cpu {
            infer_min = n;
            break;
        }
    }

    AutotuneThresholds {
        chip_id: chip_id.to_string(),
        selected_backend: ActiveComputeBackend::Metal,
        black76_min_batch: black76_min,
        screen_min_batch: 4_096,
        bootstrap_min_paths: 4_096,
        infer_min_batch: infer_min,
        calibrated_at_ns,
        elapsed_ms: started.elapsed().as_millis() as u64,
    }
}

/// Load cached autotune thresholds from Valkey (`SingleFlightGroup`) or run bounded startup
/// calibration and persist with `AUTOTUNE_TTL_SECS` (`7 d`).
pub async fn load_or_calibrate_autotune(
    cache: &dyn CacheStore,
    single_flight: &SingleFlightGroup,
    chip_id: &str,
    has_metal: bool,
) -> Result<AutotuneThresholds, ComputeError> {
    let key = autotune_cache_key(chip_id);
    let chip_owned = chip_id.to_string();
    single_flight_get_or_load_json(
        cache,
        single_flight,
        &key,
        AUTOTUNE_TTL_SECS,
        || async move {
            let measured =
                calibrate_crossover_thresholds(&chip_owned, has_metal, AUTOTUNE_HARD_BUDGET_MS);
            Ok(measured)
        },
    )
    .await
    .map_err(|e| ComputeError::Cache(e.to_string()))
}

/// Explicitly persist updated thresholds to Valkey with `7 d` TTL.
pub async fn persist_autotune_thresholds(
    cache: &dyn CacheStore,
    thresholds: &AutotuneThresholds,
) -> Result<(), ComputeError> {
    let key = autotune_cache_key(&thresholds.chip_id);
    set_json(cache, &key, thresholds, AUTOTUNE_TTL_SECS)
        .await
        .map_err(|e| ComputeError::Cache(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_cache::InMemoryCache;

    #[tokio::test]
    async fn autotune_finishes_within_2000ms_and_caches_in_valkey_single_flight() {
        let cache = InMemoryCache::default();
        let sf = SingleFlightGroup::default();

        // Non-Metal host deterministically picks CpuSimdBackend in < 50 ms.
        let linux_th = load_or_calibrate_autotune(&cache, &sf, "linux-x86_64-ci", false)
            .await
            .expect("linux autotune");
        assert_eq!(linux_th.selected_backend, ActiveComputeBackend::CpuSimd);
        assert!(linux_th.elapsed_ms <= AUTOTUNE_HARD_BUDGET_MS);

        // Second call serves from cache with identical calibrated_at_ns.
        let cached = load_or_calibrate_autotune(&cache, &sf, "linux-x86_64-ci", false)
            .await
            .expect("cached hit");
        assert_eq!(cached, linux_th);

        // Metal probe on current host finishes strictly within 2_000 ms hard budget.
        let local = calibrate_crossover_thresholds(
            "local-host",
            cfg!(all(target_os = "macos", target_arch = "aarch64")),
            AUTOTUNE_HARD_BUDGET_MS,
        );
        assert!(local.elapsed_ms <= AUTOTUNE_HARD_BUDGET_MS);
    }
}
