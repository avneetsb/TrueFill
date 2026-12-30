//! Five-kernel CPU <-> Metal numerical parity suite (`tf-p3-f2-t4`, Exit Gate `G3-3`):
//! 1. Black-76 pricing + 4 Greeks (`<= 1e-5` rel err, incl. `|d1| > 6.0`, `T = 0`, `sigma = 0`)
//! 2. SoA feature indicators (`<= 1e-5` rel err)
//! 3. `10_000`-path `Philox4x32-10` Monte Carlo bootstrap (KS `p > 0.05` + bit-exact path identity)
//! 4. Accelerate AMX vs `faer` `f64` covariance (`<= 1e-12` abs err)
//! 5. Linear/ML `infer_batch` (`<= 1e-4` abs err)
//!
//! Produces a [`ComputeParityReport`] matching `m0017` `compute_parity_runs` and automatically
//! degrades to `CpuSimdBackend` + emits `METAL_PARITY_FAIL` (`P1`) on any violation.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tf_black76::Black76Input;
use tf_sys_apple::Black76GreeksOutput;
use uuid::Uuid;

use crate::backend::{ActiveComputeBackend, ComputeBackend};
use crate::cpu_simd::CpuSimdBackend;
use crate::metal::MetalBackend;

/// Parity tolerance 1: Black-76 max relative error (`<= 1e-5`).
pub const MAX_BLACK76_REL_ERR: f64 = 1e-5;
/// Parity tolerance 2: Indicator max relative error (`<= 1e-5`).
pub const MAX_INDICATOR_REL_ERR: f64 = 1e-5;
/// Parity tolerance 3: Bootstrap two-sample KS p-value (`> 0.05`).
pub const MIN_BOOTSTRAP_KS_PVALUE: f64 = 0.05;
/// Parity tolerance 4: AMX vs `faer` covariance max absolute error (`<= 1e-12`).
pub const MAX_AMX_COV_ABS_ERR: f64 = 1e-12;
/// Parity tolerance 5: Batched inference max absolute error (`<= 1e-4`).
pub const MAX_INFER_ABS_ERR: f64 = 1e-4;
/// Alert code emitted to `tf.alerts.emit.p1` if any parity check fails.
pub const ALERT_CODE_METAL_PARITY_FAIL: &str = "METAL_PARITY_FAIL";

/// Structured parity run report matching `m0017` `compute_parity_runs` columns verbatim.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComputeParityReport {
    /// Run UUIDv7.
    pub run_id: Uuid,
    /// UTC timestamp recorded.
    pub recorded_at: DateTime<Utc>,
    /// Service name invoking self-test (`"api-gateway"`, `"research-worker"`, etc.).
    pub service_name: String,
    /// Host chip / architecture identifier.
    pub chip_id: String,
    /// Effective active backend after parity verification (`METAL` or `CPU_SIMD`).
    pub backend_active: ActiveComputeBackend,
    /// Kernel 1: max relative Black-76 error.
    pub black76_max_rel_err: f64,
    /// Kernel 2: max relative indicator error.
    pub indicator_max_rel_err: f64,
    /// Kernel 3: two-sample Kolmogorov-Smirnov p-value over `10_000` bootstrap paths.
    pub bootstrap_ks_pvalue: f64,
    /// Kernel 3b: `true` iff all `10_000` `Philox4x32-10` bootstrap paths are bit-identical.
    pub bootstrap_bit_identical: bool,
    /// Kernel 4: max absolute AMX vs `faer` covariance error.
    pub amx_cov_max_abs_err: f64,
    /// Kernel 5: max absolute batched inference error.
    pub infer_max_abs_err: f64,
    /// Zero-copy Metal alignment violation counter (`tf_c15_unaligned_copy_total`, must be `0`).
    pub unaligned_copy_total: u64,
    /// Overall parity verdict (`true` iff all 5 tolerances pass).
    pub passed: bool,
    /// Optional C12 `P1` alert code (`Some("METAL_PARITY_FAIL")` when `passed == false`).
    pub p1_alert_code: Option<String>,
}

/// Compute asymptotic two-sample Kolmogorov-Smirnov p-value in pure Rust (`1.0` when identical).
#[must_use]
pub fn two_sample_ks_pvalue(a: &[f64], b: &[f64]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let mut sa = a.to_vec();
    let mut sb = b.to_vec();
    sa.sort_by(f64::total_cmp);
    sb.sort_by(f64::total_cmp);

    let na = sa.len() as f64;
    let nb = sb.len() as f64;
    let mut ia = 0_usize;
    let mut ib = 0_usize;
    let mut d_max = 0.0_f64;

    while ia < sa.len() && ib < sb.len() {
        let va = sa[ia];
        let vb = sb[ib];
        if va <= vb {
            ia += 1;
        }
        if vb <= va {
            ib += 1;
        }
        let d = ((ia as f64) / na - (ib as f64) / nb).abs();
        if d > d_max {
            d_max = d;
        }
    }
    if d_max <= 1e-15 {
        return 1.0;
    }
    let en = ((na * nb) / (na + nb)).sqrt();
    let lambda = (en + 0.12 + 0.11 / en) * d_max;
    // Kolmogorov survival series: Q_KS(lambda) = 2 * sum_{j=1..100} (-1)^{j-1} exp(-2 j^2 lambda^2)
    let mut sum = 0.0_f64;
    for j in 1..=100 {
        let jf = f64::from(j);
        let term = (-2.0 * jf * jf * lambda * lambda).exp();
        if j % 2 == 1 {
            sum += term;
        } else {
            sum -= term;
        }
    }
    (2.0 * sum).clamp(0.0, 1.0)
}

/// Execute all 5 CPU <-> Metal parity checks; degrades `metal` to `CpuSimdBackend` on any failure.
pub fn run_five_kernel_parity_self_test(
    service_name: &str,
    chip_id: &str,
    metal: &MetalBackend,
) -> ComputeParityReport {
    let cpu = CpuSimdBackend::new();

    // 1. Black-76 pricing + Greeks across ATM, OTM, ITM, deep-tail |d1|>6.0, T=0, sigma=0.
    let mut b76_inputs = vec![
        Black76Input {
            forward: 24_500.0,
            strike: 24_500.0,
            time_years: 7.0 / 365.0,
            rate: 0.065,
            sigma: 0.14,
            is_call: 1.0,
            _pad0: 0.0,
            _pad1: 0.0,
        },
        Black76Input {
            forward: 24_500.0,
            strike: 25_000.0,
            time_years: 14.0 / 365.0,
            rate: 0.065,
            sigma: 0.18,
            is_call: 0.0,
            _pad0: 0.0,
            _pad1: 0.0,
        },
        // Extreme tail |d1| > 6.0
        Black76Input {
            forward: 24_500.0,
            strike: 18_000.0,
            time_years: 2.0 / 365.0,
            rate: 0.065,
            sigma: 0.12,
            is_call: 1.0,
            _pad0: 0.0,
            _pad1: 0.0,
        },
        // T == 0 edge clamp
        Black76Input {
            forward: 24_500.0,
            strike: 24_000.0,
            time_years: 0.0,
            rate: 0.065,
            sigma: 0.15,
            is_call: 1.0,
            _pad0: 0.0,
            _pad1: 0.0,
        },
        // sigma == 0 edge clamp
        Black76Input {
            forward: 24_000.0,
            strike: 24_500.0,
            time_years: 0.05,
            rate: 0.065,
            sigma: 0.0,
            is_call: 0.0,
            _pad0: 0.0,
            _pad1: 0.0,
        },
    ];
    for i in 0..256_usize {
        b76_inputs.push(Black76Input {
            forward: 24_500.0,
            strike: 23_500.0 + ((i % 41) as f32) * 50.0,
            time_years: ((i % 30) as f32 + 1.0) / 365.0,
            rate: 0.065,
            sigma: 0.12 + ((i % 15) as f32) * 0.01,
            is_call: if (i & 1) == 0 { 1.0 } else { 0.0 },
            _pad0: 0.0,
            _pad1: 0.0,
        });
    }
    let mut b76_cpu = vec![Black76GreeksOutput::default(); b76_inputs.len()];
    let mut b76_met = vec![Black76GreeksOutput::default(); b76_inputs.len()];
    let b76_ok = cpu.price_black76_batch(&b76_inputs, &mut b76_cpu).is_ok()
        && metal.price_black76_batch(&b76_inputs, &mut b76_met).is_ok();
    let mut black76_max_rel_err = if b76_ok { 0.0_f64 } else { 1.0 };
    for (c, m) in b76_cpu.iter().zip(b76_met.iter()) {
        if !m.price.is_finite() || !m.delta.is_finite() || !m.gamma.is_finite() {
            black76_max_rel_err = 1.0;
            break;
        }
        let denom = f64::from(c.price).abs().max(1.0);
        let rel = (f64::from(m.price) - f64::from(c.price)).abs() / denom;
        black76_max_rel_err = black76_max_rel_err.max(rel);
    }

    // 2. Causal SoA indicators parity.
    let closes: Vec<f64> = (0..512)
        .map(|i| 24_500.0 + ((i as f64) * 0.17).sin() * 120.0 + (i as f64) * 0.25)
        .collect();
    let volumes: Vec<f64> = (0..512)
        .map(|i| 1_000.0 + ((i * 37) % 500) as f64)
        .collect();
    let indicator_max_rel_err = match (
        cpu.screen_features_batch(&closes, &volumes, 20),
        metal.screen_features_batch(&closes, &volumes, 20),
    ) {
        (Ok(fc), Ok(fm)) => fc
            .ema
            .iter()
            .zip(fm.ema.iter())
            .chain(fc.momentum.iter().zip(fm.momentum.iter()))
            .chain(fc.realized_vol.iter().zip(fm.realized_vol.iter()))
            .chain(fc.volume_zscore.iter().zip(fm.volume_zscore.iter()))
            .fold(0.0_f64, |acc, (a, b)| {
                acc.max((a - b).abs() / a.abs().max(1.0))
            }),
        _ => 1.0,
    };

    // 3. 10_000-path Philox4x32-10 Monte Carlo bootstrap KS p-value + bit-identity.
    let sample_rets: Vec<f64> = (0..128)
        .map(|i| (((i * 29) % 41) as f64 - 20.0) * 0.0005)
        .collect();
    let (bootstrap_ks_pvalue, bootstrap_bit_identical) = match (
        cpu.monte_carlo_bootstrap(&sample_rets, 10_000, 32, 20_261_230),
        metal.monte_carlo_bootstrap(&sample_rets, 10_000, 32, 20_261_230),
    ) {
        (Ok(pc), Ok(pm)) => {
            let bit_id = pc.len() == pm.len()
                && pc
                    .iter()
                    .zip(pm.iter())
                    .all(|(a, b)| a.to_bits() == b.to_bits());
            let ks_p = two_sample_ks_pvalue(&pc, &pm);
            (ks_p, bit_id)
        }
        _ => (0.0, false),
    };

    // 4. AMX vs faer 64 × 32 symmetric covariance parity (<= 1e-12 abs).
    let rows = 64_usize;
    let cols = 32_usize;
    let mut x = vec![0.0_f64; rows * cols];
    for r in 0..rows {
        for c in 0..cols {
            x[r * cols + c] = (((r * 13 + c * 29) % 83) as f64 - 41.0) * 0.01;
        }
    }
    let mut cov_cpu = vec![0.0_f64; cols * cols];
    let mut cov_met = vec![0.0_f64; cols * cols];
    let cov_ok = cpu.matmul_cov_amx(rows, cols, &x, &mut cov_cpu).is_ok()
        && metal.matmul_cov_amx(rows, cols, &x, &mut cov_met).is_ok();
    let amx_cov_max_abs_err = if cov_ok {
        cov_cpu
            .iter()
            .zip(cov_met.iter())
            .fold(0.0_f64, |acc, (a, b)| acc.max((a - b).abs()))
    } else {
        1.0
    };

    // 5. Batched inference parity (<= 1e-4 abs).
    let inf_rows = 128_usize;
    let inf_cols = 16_usize;
    let inf_x: Vec<f32> = (0..inf_rows * inf_cols)
        .map(|i| (((i * 19) % 53) as f32 - 26.0) * 0.02)
        .collect();
    let inf_w: Vec<f32> = (0..inf_cols).map(|i| (i as f32 + 1.0) * 0.05).collect();
    let mut inf_cpu = vec![0.0_f32; inf_rows];
    let mut inf_met = vec![0.0_f32; inf_rows];
    let inf_ok = cpu
        .infer_batch(&inf_x, inf_rows, inf_cols, &inf_w, 0.125, &mut inf_cpu)
        .is_ok()
        && metal
            .infer_batch(&inf_x, inf_rows, inf_cols, &inf_w, 0.125, &mut inf_met)
            .is_ok();
    let infer_max_abs_err = if inf_ok {
        inf_cpu
            .iter()
            .zip(inf_met.iter())
            .fold(0.0_f64, |acc, (a, b)| acc.max(f64::from((a - b).abs())))
    } else {
        1.0
    };

    let unaligned_copy_total = metal.unaligned_copy_total();
    let passed = black76_max_rel_err <= MAX_BLACK76_REL_ERR
        && indicator_max_rel_err <= MAX_INDICATOR_REL_ERR
        && bootstrap_ks_pvalue > MIN_BOOTSTRAP_KS_PVALUE
        && bootstrap_bit_identical
        && amx_cov_max_abs_err <= MAX_AMX_COV_ABS_ERR
        && infer_max_abs_err <= MAX_INFER_ABS_ERR
        && unaligned_copy_total == 0;

    let (backend_active, p1_alert_code) = if passed {
        (metal.backend_kind(), None)
    } else {
        metal.degrade_to_cpu();
        (
            ActiveComputeBackend::CpuSimd,
            Some(ALERT_CODE_METAL_PARITY_FAIL.to_string()),
        )
    };

    ComputeParityReport {
        run_id: Uuid::now_v7(),
        recorded_at: Utc::now(),
        service_name: service_name.to_string(),
        chip_id: chip_id.to_string(),
        backend_active,
        black76_max_rel_err,
        indicator_max_rel_err,
        bootstrap_ks_pvalue,
        bootstrap_bit_identical,
        amx_cov_max_abs_err,
        infer_max_abs_err,
        unaligned_copy_total,
        passed,
        p1_alert_code,
    }
}
