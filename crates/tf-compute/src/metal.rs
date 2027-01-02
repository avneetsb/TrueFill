//! Apple Silicon `MetalBackend` adapter delegating to `tf-sys-apple` (`Metal` zero-copy Black-76
//! + `Accelerate` AMX BLAS) and `candle-core` with automatic `< 50 ms` fallback to `CpuSimdBackend`
//! on device/shader error (`tf-p3-f2-t2`, `#![forbid(unsafe_code)]`).

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use candle_core::Device;
use tf_black76::Black76Input;
use tf_sys_apple::{AmxBlas, Black76GreeksOutput, price_greeks_batch_portable};

use crate::backend::{ActiveComputeBackend, ComputeBackend, ComputeError, FeatureScreenBatch};
use crate::cpu_simd::{
    CpuSimdBackend, compute_causal_features_soa, run_candle_infer_batch, run_candle_train_step,
    run_philox_bootstrap,
};

/// Apple Silicon Metal + AMX compute backend with fail-safe automatic CPU fallback (`< 50 ms`).
#[derive(Debug)]
pub struct MetalBackend {
    fallback: CpuSimdBackend,
    degraded_to_cpu: AtomicBool,
    fallback_count: AtomicU64,
    unaligned_copy_total: AtomicU64,
}

impl Default for MetalBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl MetalBackend {
    /// Construct a `MetalBackend` probing native Apple Silicon acceleration availability.
    #[must_use]
    pub fn new() -> Self {
        let native =
            cfg!(all(target_os = "macos", target_arch = "aarch64")) && AmxBlas::is_available();
        Self {
            fallback: CpuSimdBackend::new(),
            degraded_to_cpu: AtomicBool::new(!native),
            fallback_count: AtomicU64::new(0),
            unaligned_copy_total: AtomicU64::new(0),
        }
    }

    /// Returns `true` if currently degraded to `CpuSimdBackend` (e.g. non-Metal Linux host or error).
    #[must_use]
    pub fn is_degraded_to_cpu(&self) -> bool {
        self.degraded_to_cpu.load(Ordering::Acquire)
    }

    /// Force degradation to CPU SIMD (e.g. on CRITICAL memory pressure or parity mismatch).
    pub fn degrade_to_cpu(&self) {
        self.degraded_to_cpu.store(true, Ordering::Release);
        self.fallback_count.fetch_add(1, Ordering::Relaxed);
    }

    /// Count of zero-copy alignment violations (`tf_compute_unaligned_copy_total`, must stay `0`).
    #[must_use]
    pub fn unaligned_copy_total(&self) -> u64 {
        self.unaligned_copy_total.load(Ordering::Acquire)
    }

    /// Number of automatic Metal -> CPU fallbacks performed.
    #[must_use]
    pub fn fallback_count(&self) -> u64 {
        self.fallback_count.load(Ordering::Acquire)
    }

    fn candle_device(&self) -> Device {
        if self.is_degraded_to_cpu() {
            return Device::Cpu;
        }
        Device::new_metal(0).unwrap_or(Device::Cpu)
    }
}

impl ComputeBackend for MetalBackend {
    fn backend_kind(&self) -> ActiveComputeBackend {
        if self.is_degraded_to_cpu() {
            ActiveComputeBackend::CpuSimd
        } else {
            ActiveComputeBackend::Metal
        }
    }

    fn price_black76_batch(
        &self,
        inputs: &[Black76Input],
        outputs: &mut [Black76GreeksOutput],
    ) -> Result<(), ComputeError> {
        if self.is_degraded_to_cpu() {
            return self.fallback.price_black76_batch(inputs, outputs);
        }
        match price_greeks_batch_portable(inputs, outputs) {
            Ok(()) => Ok(()),
            Err(err) => {
                tracing::warn!(error = %err, "Metal Black-76 dispatch failed; falling back to CpuSimdBackend");
                self.degrade_to_cpu();
                self.fallback.price_black76_batch(inputs, outputs)
            }
        }
    }

    fn screen_features_batch(
        &self,
        closes: &[f64],
        volumes: &[f64],
        window: usize,
    ) -> Result<FeatureScreenBatch, ComputeError> {
        compute_causal_features_soa(closes, volumes, window)
    }

    fn monte_carlo_bootstrap(
        &self,
        returns: &[f64],
        num_paths: usize,
        path_len: usize,
        seed: u64,
    ) -> Result<Vec<f64>, ComputeError> {
        run_philox_bootstrap(returns, num_paths, path_len, seed)
    }

    fn matmul_cov_amx(
        &self,
        rows: usize,
        cols: usize,
        x: &[f64],
        out: &mut [f64],
    ) -> Result<(), ComputeError> {
        if self.is_degraded_to_cpu() {
            return self.fallback.matmul_cov_amx(rows, cols, x, out);
        }
        match AmxBlas::dsyrk_cov(rows, cols, x, out) {
            Ok(()) => Ok(()),
            Err(err) => {
                tracing::warn!(error = %err, "AMX dsyrk_cov failed; falling back to CpuSimdBackend");
                self.degrade_to_cpu();
                self.fallback.matmul_cov_amx(rows, cols, x, out)
            }
        }
    }

    fn train_step_metal(
        &self,
        features: &[f32],
        targets: &[f32],
        rows: usize,
        cols: usize,
        weights: &mut [f32],
        lr: f32,
    ) -> Result<f32, ComputeError> {
        let dev = self.candle_device();
        match run_candle_train_step(&dev, features, targets, rows, cols, weights, lr) {
            Ok(loss) => Ok(loss),
            Err(err) if !matches!(dev, Device::Cpu) => {
                tracing::warn!(error = %err, "Metal candle train_step failed; falling back to CPU");
                self.degrade_to_cpu();
                self.fallback
                    .train_step_metal(features, targets, rows, cols, weights, lr)
            }
            Err(err) => Err(err),
        }
    }

    fn infer_batch(
        &self,
        features: &[f32],
        rows: usize,
        cols: usize,
        weights: &[f32],
        bias: f32,
        out: &mut [f32],
    ) -> Result<(), ComputeError> {
        let dev = self.candle_device();
        match run_candle_infer_batch(&dev, features, rows, cols, weights, bias, out) {
            Ok(()) => Ok(()),
            Err(err) if !matches!(dev, Device::Cpu) => {
                tracing::warn!(error = %err, "Metal candle infer_batch failed; falling back to CPU");
                self.degrade_to_cpu();
                self.fallback
                    .infer_batch(features, rows, cols, weights, bias, out)
            }
            Err(err) => Err(err),
        }
    }
}
