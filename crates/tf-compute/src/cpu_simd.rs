//! Portable pure-Rust `CpuSimdBackend` implementing all 6 `ComputeBackend` kernels using
//! `faer 0.21.6`, `rayon`, `candle-core`, `tf-black76`, and stateless `Philox4x32-10`
//! (`tf-p3-f2-t2`, `#![forbid(unsafe_code)]`).

use candle_core::{Device, Tensor};
use faer::Mat;
use rayon::prelude::*;
use tf_black76::Black76Input;
use tf_sys_apple::{Black76GreeksOutput, MIN_DIAGONAL_VARIANCE, compute_greeks_cpu_f64};

use crate::backend::{
    ActiveComputeBackend, ComputeBackend, ComputeError, FeatureScreenBatch, philox_index,
    philox_key_from_seed, philox4x32_10,
};

/// Cross-platform pure-Rust SIMD/CPU compute backend (reference oracle for parity tests & Linux CI).
#[derive(Clone, Debug, Default)]
pub struct CpuSimdBackend;

impl CpuSimdBackend {
    /// Construct a new portable `CpuSimdBackend`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

/// Shared causal SoA indicator kernel executed identically on CPU and Metal parity verification.
pub(crate) fn compute_causal_features_soa(
    closes: &[f64],
    volumes: &[f64],
    window: usize,
) -> Result<FeatureScreenBatch, ComputeError> {
    if closes.is_empty() || closes.len() != volumes.len() || window < 2 {
        return Err(ComputeError::InvalidDimensions(
            "closes and volumes must be equal non-empty slices and window >= 2".to_string(),
        ));
    }
    let n = closes.len();
    let alpha = 2.0 / ((window + 1) as f64);
    let mut ema = vec![0.0_f64; n];
    let mut momentum = vec![0.0_f64; n];
    let mut realized_vol = vec![0.0_f64; n];
    let mut volume_zscore = vec![0.0_f64; n];

    let mut rets = vec![0.0_f64; n];
    let mut log_vols = vec![0.0_f64; n];

    ema[0] = closes[0];
    log_vols[0] = (volumes[0].max(0.0) + 1.0).ln();

    for i in 1..n {
        ema[i] = alpha * closes[i] + (1.0 - alpha) * ema[i - 1];
        let prev = closes[i - 1].abs().max(1e-9);
        rets[i] = (closes[i] - closes[i - 1]) / prev;
        log_vols[i] = (volumes[i].max(0.0) + 1.0).ln();

        let start = i.saturating_sub(window - 1);
        let slice_len = (i - start + 1) as f64;

        // Causal momentum normalized by rolling close price.
        let base_close = closes[start].abs().max(1e-9);
        momentum[i] = ((closes[i] - closes[start]) / base_close).clamp(-1.0, 1.0);

        // Causal rolling return standard deviation (realized vol).
        let mean_r: f64 = rets[start..=i].iter().sum::<f64>() / slice_len;
        let var_r: f64 = rets[start..=i]
            .iter()
            .map(|&r| {
                let d = r - mean_r;
                d * d
            })
            .sum::<f64>()
            / slice_len;
        realized_vol[i] = var_r.max(0.0).sqrt();

        // Causal log-volume z-score.
        let mean_v: f64 = log_vols[start..=i].iter().sum::<f64>() / slice_len;
        let var_v: f64 = log_vols[start..=i]
            .iter()
            .map(|&v| {
                let d = v - mean_v;
                d * d
            })
            .sum::<f64>()
            / slice_len;
        let std_v = var_v.max(1e-12).sqrt();
        volume_zscore[i] = (log_vols[i] - mean_v) / std_v;
    }

    Ok(FeatureScreenBatch {
        ema,
        momentum,
        realized_vol,
        volume_zscore,
    })
}

/// Shared stateless `Philox4x32-10` Monte Carlo bootstrap returning terminal cumulative return per path.
pub(crate) fn run_philox_bootstrap(
    returns: &[f64],
    num_paths: usize,
    path_len: usize,
    seed: u64,
) -> Result<Vec<f64>, ComputeError> {
    if returns.is_empty() || num_paths == 0 || path_len == 0 {
        return Err(ComputeError::InvalidDimensions(
            "returns, num_paths, and path_len must be > 0".to_string(),
        ));
    }
    let key = philox_key_from_seed(seed);
    let n_ret = returns.len();
    let results: Vec<f64> = (0..num_paths)
        .into_par_iter()
        .map(|path_idx| {
            let mut cum = 0.0_f64;
            let mut step = 0_usize;
            while step < path_len {
                let words = philox4x32_10(
                    [path_idx as u32, (path_idx >> 32) as u32, step as u32, 0],
                    key,
                );
                for &w in &words {
                    if step >= path_len {
                        break;
                    }
                    let idx = philox_index(w, n_ret);
                    cum += returns[idx];
                    step += 1;
                }
            }
            cum
        })
        .collect();
    Ok(results)
}

/// Shared `candle-core` single MSE linear training step on `device`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_candle_train_step(
    device: &Device,
    features: &[f32],
    targets: &[f32],
    rows: usize,
    cols: usize,
    weights: &mut [f32],
    lr: f32,
) -> Result<f32, ComputeError> {
    if rows == 0
        || cols == 0
        || features.len() != rows.saturating_mul(cols)
        || targets.len() != rows
        || weights.len() != cols
    {
        return Err(ComputeError::InvalidDimensions(
            "train_step dimensions mismatch".to_string(),
        ));
    }
    let x = Tensor::from_slice(features, (rows, cols), device)
        .map_err(|e| ComputeError::Backend(e.to_string()))?;
    let y = Tensor::from_slice(targets, (rows, 1), device)
        .map_err(|e| ComputeError::Backend(e.to_string()))?;
    let w = Tensor::from_slice(weights, (cols, 1), device)
        .map_err(|e| ComputeError::Backend(e.to_string()))?;

    let pred = x
        .matmul(&w)
        .map_err(|e| ComputeError::Backend(e.to_string()))?;
    let diff = (&pred - &y).map_err(|e| ComputeError::Backend(e.to_string()))?;
    let loss_t = diff
        .sqr()
        .and_then(|s| s.mean_all())
        .map_err(|e| ComputeError::Backend(e.to_string()))?;
    let loss = loss_t
        .to_scalar::<f32>()
        .map_err(|e| ComputeError::Backend(e.to_string()))?;

    // Exact analytical gradient: (2 / rows) * X^T * (X w - y)
    let scale = (2.0_f64 / (rows as f64)) * f64::from(lr);
    let xt = x.t().map_err(|e| ComputeError::Backend(e.to_string()))?;
    let grad = xt
        .matmul(&diff)
        .map_err(|e| ComputeError::Backend(e.to_string()))?;
    let step = (grad * scale).map_err(|e| ComputeError::Backend(e.to_string()))?;
    let w_new = (&w - &step)
        .and_then(|t| t.flatten_all())
        .and_then(|t| t.to_vec1::<f32>())
        .map_err(|e| ComputeError::Backend(e.to_string()))?;
    weights.copy_from_slice(&w_new);
    Ok(loss)
}

/// Shared `candle-core` batched linear inference on `device`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_candle_infer_batch(
    device: &Device,
    features: &[f32],
    rows: usize,
    cols: usize,
    weights: &[f32],
    bias: f32,
    out: &mut [f32],
) -> Result<(), ComputeError> {
    if rows == 0
        || cols == 0
        || features.len() != rows.saturating_mul(cols)
        || weights.len() != cols
        || out.len() != rows
    {
        return Err(ComputeError::InvalidDimensions(
            "infer_batch dimensions mismatch".to_string(),
        ));
    }
    let x = Tensor::from_slice(features, (rows, cols), device)
        .map_err(|e| ComputeError::Backend(e.to_string()))?;
    let w = Tensor::from_slice(weights, (cols, 1), device)
        .map_err(|e| ComputeError::Backend(e.to_string()))?;
    let y = x
        .matmul(&w)
        .and_then(|t| t + f64::from(bias))
        .and_then(|t| t.flatten_all())
        .and_then(|t| t.to_vec1::<f32>())
        .map_err(|e| ComputeError::Backend(e.to_string()))?;
    out.copy_from_slice(&y);
    Ok(())
}

impl ComputeBackend for CpuSimdBackend {
    fn backend_kind(&self) -> ActiveComputeBackend {
        ActiveComputeBackend::CpuSimd
    }

    fn price_black76_batch(
        &self,
        inputs: &[Black76Input],
        outputs: &mut [Black76GreeksOutput],
    ) -> Result<(), ComputeError> {
        if inputs.len() != outputs.len() {
            return Err(ComputeError::InvalidDimensions(format!(
                "black76 length mismatch: {} != {}",
                inputs.len(),
                outputs.len()
            )));
        }
        outputs
            .par_iter_mut()
            .zip(inputs.par_iter())
            .for_each(|(dst, inp)| {
                *dst = compute_greeks_cpu_f64(inp);
            });
        Ok(())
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
        if rows == 0
            || cols == 0
            || x.len() != rows.saturating_mul(cols)
            || out.len() != cols.saturating_mul(cols)
        {
            return Err(ComputeError::InvalidDimensions(
                "covariance matrix dimensions mismatch".to_string(),
            ));
        }
        let mut means = vec![0.0_f64; cols];
        for r in 0..rows {
            for c in 0..cols {
                means[c] += x[r * cols + c] / (rows as f64);
            }
        }
        let mat = Mat::<f64>::from_fn(rows, cols, |r, c| x[r * cols + c] - means[c]);
        let prod = mat.transpose() * &mat;
        let alpha = if rows > 1 {
            1.0 / ((rows - 1) as f64)
        } else {
            0.0
        };
        for i in 0..cols {
            for j in i..cols {
                let mut v = prod[(i, j)] * alpha;
                if i == j && (!v.is_finite() || v < MIN_DIAGONAL_VARIANCE) {
                    v = MIN_DIAGONAL_VARIANCE;
                }
                out[i * cols + j] = v;
                out[j * cols + i] = v;
            }
        }
        Ok(())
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
        run_candle_train_step(&Device::Cpu, features, targets, rows, cols, weights, lr)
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
        run_candle_infer_batch(&Device::Cpu, features, rows, cols, weights, bias, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_simd_executes_all_six_kernels() {
        let cpu = CpuSimdBackend::new();
        let inputs = vec![Black76Input {
            forward: 24_500.0,
            strike: 24_500.0,
            time_years: 7.0 / 365.0,
            rate: 0.065,
            sigma: 0.14,
            is_call: 1.0,
            _pad0: 0.0,
            _pad1: 0.0,
        }];
        let mut outs = vec![Black76GreeksOutput::default(); 1];
        cpu.price_black76_batch(&inputs, &mut outs).expect("b76");
        assert!(outs[0].price > 0.0);

        let closes: Vec<f64> = (0..32).map(|i| 100.0 + (i as f64) * 0.5).collect();
        let vols = vec![1000.0; 32];
        let feats = cpu.screen_features_batch(&closes, &vols, 5).expect("feats");
        assert_eq!(feats.ema.len(), 32);

        let paths = cpu
            .monte_carlo_bootstrap(&[0.01, -0.005, 0.002], 100, 16, 42)
            .expect("mc");
        assert_eq!(paths.len(), 100);

        let x = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let mut cov = vec![0.0; 4];
        cpu.matmul_cov_amx(3, 2, &x, &mut cov).expect("cov");
        assert!(cov[0] >= MIN_DIAGONAL_VARIANCE);

        let mut weights = vec![0.1_f32, -0.2];
        let loss = cpu
            .train_step_metal(&[1.0, 2.0, 3.0, 4.0], &[1.0, 2.0], 2, 2, &mut weights, 0.05)
            .expect("train");
        assert!(loss.is_finite());

        let mut pred = vec![0.0_f32; 2];
        cpu.infer_batch(&[1.0, 2.0, 3.0, 4.0], 2, 2, &weights, 0.5, &mut pred)
            .expect("infer");
        assert!(pred.iter().all(|v| v.is_finite()));
    }
}
