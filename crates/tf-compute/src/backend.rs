//! Hardware-agnostic 6-method `ComputeBackend` trait and stateless `Philox4x32-10` PRNG
//! (`tf-p3-f2-t2`, `RFC-C15-02`, `#![forbid(unsafe_code)]`).

use serde::{Deserialize, Serialize};
use tf_black76::Black76Input;
use tf_sys_apple::Black76GreeksOutput;
use thiserror::Error;

/// Errors emitted by compute backends, parity self-tests, autotuning, or memory budget guards.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ComputeError {
    /// Input/output slice dimensions mismatched or empty.
    #[error("invalid compute input dimensions: {0}")]
    InvalidDimensions(String),
    /// Unified memory cap exceeded the hard `50%` ceiling.
    #[error("unified memory cap {0}% exceeds hard 50% ceiling")]
    MemoryCapExceeded(u8),
    /// Backend execution error (triggers `< 50 ms` fallback to `CpuSimdBackend` on Metal).
    #[error("compute backend error: {0}")]
    Backend(String),
    /// Thread QoS pinning error.
    #[error("thread QoS error: {0}")]
    Qos(String),
    /// Cache persistence error.
    #[error("compute cache error: {0}")]
    Cache(String),
}

/// Structure-of-Arrays (SoA) feature screening output computed across a closing-price + volume series.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeatureScreenBatch {
    /// Causal Exponential Moving Average (`window`).
    pub ema: Vec<f64>,
    /// Causal normalized momentum in `[-1.0, 1.0]`.
    pub momentum: Vec<f64>,
    /// Causal rolling realized volatility (`window`).
    pub realized_vol: Vec<f64>,
    /// Causal log-volume z-score (`window`).
    pub volume_zscore: Vec<f64>,
}

/// Active backend label persisted in `m0017` `compute_parity_runs.backend_active`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ActiveComputeBackend {
    /// Apple Silicon Metal + Accelerate AMX.
    Metal,
    /// Portable pure-Rust `faer` + `rayon` CPU SIMD.
    CpuSimd,
}

impl ActiveComputeBackend {
    /// Exact SQL `CHECK (backend_active IN ('METAL','CPU_SIMD'))` string representation.
    #[must_use]
    pub const fn as_sql_str(self) -> &'static str {
        match self {
            Self::Metal => "METAL",
            Self::CpuSimd => "CPU_SIMD",
        }
    }
}

/// Stateless Philox4x32-10 bijection (`RFC-C15-02`) producing bit-identical 128-bit random words
/// across Apple Silicon Metal shaders and Linux/macOS CPU SIMD backends.
#[inline]
#[must_use]
pub const fn philox4x32_10(mut ctr: [u32; 4], mut key: [u32; 2]) -> [u32; 4] {
    const M0: u64 = 0xD251_1F53;
    const M1: u64 = 0xCD9E_8D57;
    const W0: u32 = 0x9E37_79B9;
    const W1: u32 = 0xBB67_AE85;

    let mut round = 0_u32;
    while round < 10 {
        let p0 = M0.wrapping_mul(ctr[0] as u64);
        let p1 = M1.wrapping_mul(ctr[2] as u64);
        let hi0 = (p0 >> 32) as u32;
        let lo0 = p0 as u32;
        let hi1 = (p1 >> 32) as u32;
        let lo1 = p1 as u32;

        ctr = [hi1 ^ ctr[1] ^ key[0], lo1, hi0 ^ ctr[3] ^ key[1], lo0];
        key[0] = key[0].wrapping_add(W0);
        key[1] = key[1].wrapping_add(W1);
        round += 1;
    }
    ctr
}

/// Derive canonical `[u32; 2]` Philox key from a `u64` user/experiment seed.
#[inline]
#[must_use]
pub const fn philox_key_from_seed(seed: u64) -> [u32; 2] {
    [seed as u32, (seed >> 32) as u32]
}

/// Map a Philox `u32` word into a uniform index in `[0, upper)` via Lemire's fast multiplication.
#[inline]
#[must_use]
pub const fn philox_index(word: u32, upper: usize) -> usize {
    if upper == 0 {
        return 0;
    }
    (((word as u64) * (upper as u64)) >> 32) as usize
}

/// Six-method hardware-agnostic compute backend (`MetalBackend` & `CpuSimdBackend`).
pub trait ComputeBackend: Send + Sync {
    /// Active backend kind (`METAL` or `CPU_SIMD`).
    fn backend_kind(&self) -> ActiveComputeBackend;

    /// 1. Batched Black-76 option pricing + 4 analytical Greeks (`Delta`, `Gamma`, `Vega`, `Theta`).
    fn price_black76_batch(
        &self,
        inputs: &[Black76Input],
        outputs: &mut [Black76GreeksOutput],
    ) -> Result<(), ComputeError>;

    /// 2. Causal SoA feature screening (`EMA`, momentum, realized vol, volume z-score).
    fn screen_features_batch(
        &self,
        closes: &[f64],
        volumes: &[f64],
        window: usize,
    ) -> Result<FeatureScreenBatch, ComputeError>;

    /// 3. Stateless `Philox4x32-10` Monte Carlo stationary bootstrap terminal returns (`num_paths`).
    fn monte_carlo_bootstrap(
        &self,
        returns: &[f64],
        num_paths: usize,
        path_len: usize,
        seed: u64,
    ) -> Result<Vec<f64>, ComputeError>;

    /// 4. Exact `f64` symmetric covariance matrix (`cols × cols`) via Accelerate AMX or `faer`.
    fn matmul_cov_amx(
        &self,
        rows: usize,
        cols: usize,
        x: &[f64],
        out: &mut [f64],
    ) -> Result<(), ComputeError>;

    /// 5. Single MSE gradient descent step over `(features, targets)` updating `weights` in-place.
    #[allow(clippy::too_many_arguments)]
    fn train_step_metal(
        &self,
        features: &[f32],
        targets: &[f32],
        rows: usize,
        cols: usize,
        weights: &mut [f32],
        lr: f32,
    ) -> Result<f32, ComputeError>;

    /// 6. Batched linear inference `out[r] = dot(features[r], weights) + bias`.
    #[allow(clippy::too_many_arguments)]
    fn infer_batch(
        &self,
        features: &[f32],
        rows: usize,
        cols: usize,
        weights: &[f32],
        bias: f32,
        out: &mut [f32],
    ) -> Result<(), ComputeError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn philox4x32_10_is_deterministic_and_non_degenerate() {
        let key = philox_key_from_seed(20_261_230);
        let a = philox4x32_10([0, 0, 0, 0], key);
        let b = philox4x32_10([0, 0, 0, 0], key);
        let c = philox4x32_10([1, 0, 0, 0], key);
        assert_eq!(a, b);
        assert_ne!(a, c);
    }
}
