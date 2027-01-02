//! Stage 4: Exact Bailey–López de Prado Deflated Sharpe Ratio (`DSR(global_n) >= 0.95`)
//! and Probability of Backtest Overfitting (`PBO <= 0.10` / `< 0.20`) (`tf-p3-f4-t5`).
//!
//! Enforces: fails closed with [`DiscoveryError::RegistryUnavailable`] if search registry's
//! monotonic `cumulative_unique_trials_n` is unavailable or zero.

use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, Normal};

use crate::features::DiscoveryError;

/// Euler-Mascheroni constant `gamma` used in extreme-value expected max Sharpe `SR_0`.
#[allow(clippy::approx_constant)]
pub const EULER_MASCHERONI: f64 = 0.577_215_664_901_532_9;
/// Minimum required Stage-4 DSR (`>= 0.95`, matches `tf.governance.dsr_min`).
pub const STAGE4_DSR_MIN: f64 = 0.95;
/// Maximum allowed Stage-4 PBO (`<= 0.10`, i.e. `<= 1/15` negative CSCV logits).
pub const STAGE4_PBO_MAX: f64 = 0.10;

/// Output of Stage-4 multiple-testing correction (`DSR` + `PBO`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DsrPboResult {
    /// Expected maximum Sharpe threshold `SR_0` (daily scale).
    pub sr0_daily: f64,
    /// Bailey–López de Prado Deflated Sharpe Ratio in `[0, 1]`.
    pub dsr: f64,
    /// Probability of Backtest Overfitting in `[0, 1]`.
    pub pbo: f64,
    /// Count of CPCV splits with negative logit `lambda_c < 0`.
    pub negative_logit_splits: usize,
    /// True iff `dsr >= 0.95 && pbo <= 0.10`.
    pub passed: bool,
}

/// Compute exact Bailey–López de Prado Deflated Sharpe Ratio.
///
/// - `sr_ann`: Annualized observed Sharpe (`daily SR_hat = sr_ann / sqrt(252)`).
/// - `num_obs_t`: Number of return observations `T` (`>= 2`).
/// - `skew`: Sample skewness `gamma_3`.
/// - `kurt`: Raw sample kurtosis `gamma_4` (normal = `3.0`).
/// - `std_trials_ann`: Cross-trial annualized Sharpe standard deviation (`Var_trials = std^2 / 252`).
/// - `registry_global_n`: Strictly monotonic `cumulative_unique_trials_n` from search registry (`None` or `0` fails closed!).
pub fn compute_deflated_sharpe_ratio(
    sr_ann: f64,
    num_obs_t: usize,
    skew: f64,
    kurt: f64,
    std_trials_ann: f64,
    registry_global_n: Option<u64>,
) -> Result<(f64, f64), DiscoveryError> {
    let n_trials = match registry_global_n {
        Some(n) if n >= 1 => n,
        _ => return Err(DiscoveryError::RegistryUnavailable),
    };
    if num_obs_t < 2 || !sr_ann.is_finite() {
        return Ok((0.0, 0.0));
    }

    let std_normal = match Normal::new(0.0, 1.0) {
        Ok(dist) => dist,
        Err(_) => return Ok((0.0, 0.0)),
    };

    let sr_hat = sr_ann / libm::sqrt(252.0);
    let var_trials = (std_trials_ann.max(0.0) * std_trials_ann.max(0.0)) / 252.0;

    let sr0_daily = if n_trials <= 1 || var_trials <= 0.0 {
        0.0
    } else {
        let nf = n_trials as f64;
        let p1 = (1.0 - 1.0 / nf).clamp(1e-12, 1.0 - 1e-12);
        let p2 = (1.0 - 1.0 / (nf * core::f64::consts::E)).clamp(1e-12, 1.0 - 1e-12);
        let z1 = std_normal.inverse_cdf(p1);
        let z2 = std_normal.inverse_cdf(p2);
        libm::sqrt(var_trials) * ((1.0 - EULER_MASCHERONI) * z1 + EULER_MASCHERONI * z2)
    };

    let denom_sq = (1.0 - skew * sr_hat + ((kurt - 1.0) / 4.0) * sr_hat * sr_hat).max(1e-12);
    let z_stat = ((sr_hat - sr0_daily) * libm::sqrt((num_obs_t - 1) as f64)) / libm::sqrt(denom_sq);
    let dsr = std_normal.cdf(z_stat).clamp(0.0, 1.0);
    Ok((sr0_daily, dsr))
}

/// Compute CSCV Probability of Backtest Overfitting (`PBO`) from OOS relative ranks `omega_c in (0, 1)`.
///
/// Each `omega_c` is clamped to `(1e-6, 1 - 1e-6)` before evaluating logit
/// `lambda_c = ln(omega_c / (1 - omega_c))`. `lambda_c < 0` iff `omega_c < 0.50`.
#[must_use]
pub fn compute_pbo_from_ranks(oos_relative_ranks: &[f64]) -> (f64, usize) {
    if oos_relative_ranks.is_empty() {
        return (1.0, 0);
    }
    let mut neg = 0usize;
    for &omega in oos_relative_ranks {
        let clamped = omega.clamp(1e-6, 1.0 - 1e-6);
        let logit = libm::log(clamped / (1.0 - clamped));
        if logit < 0.0 {
            neg += 1;
        }
    }
    let pbo = (neg as f64) / (oos_relative_ranks.len() as f64);
    (pbo, neg)
}

/// Compute sample skewness (`gamma_3`) and raw kurtosis (`gamma_4`, normal = `3.0`).
#[must_use]
pub fn sample_skew_kurtosis(returns: &[f64]) -> (f64, f64) {
    if returns.len() < 4 {
        return (0.0, 3.0);
    }
    let n = returns.len() as f64;
    let mean = returns.iter().sum::<f64>() / n;
    let mut m2 = 0.0;
    let mut m3 = 0.0;
    let mut m4 = 0.0;
    for &r in returns {
        let d = r - mean;
        let d2 = d * d;
        m2 += d2;
        m3 += d2 * d;
        m4 += d2 * d2;
    }
    m2 /= n;
    if m2 <= 1e-18 {
        return (0.0, 3.0);
    }
    let std = libm::sqrt(m2);
    let skew = (m3 / n) / (std * std * std);
    let kurt = (m4 / n) / (m2 * m2);
    (skew.clamp(-10.0, 10.0), kurt.clamp(1.0, 50.0))
}

/// Evaluate Stage-4 DSR(`global_n`) and PBO together, fail-closed.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_dsr_and_pbo(
    sr_ann: f64,
    num_obs_t: usize,
    skew: f64,
    kurt: f64,
    std_trials_ann: f64,
    registry_global_n: Option<u64>,
    oos_relative_ranks: &[f64],
) -> Result<DsrPboResult, DiscoveryError> {
    let (sr0_daily, dsr) = compute_deflated_sharpe_ratio(
        sr_ann,
        num_obs_t,
        skew,
        kurt,
        std_trials_ann,
        registry_global_n,
    )?;
    let (pbo, neg) = compute_pbo_from_ranks(oos_relative_ranks);
    let passed = dsr >= STAGE4_DSR_MIN && pbo <= STAGE4_PBO_MAX;
    Ok(DsrPboResult {
        sr0_daily,
        dsr,
        pbo,
        negative_logit_splits: neg,
        passed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worked_subspec_dsr_and_pbo_numbers_match_within_1e3_and_fail_closed_without_registry() {
        // fail-closed when search registry is unavailable or N == 0
        assert_eq!(
            compute_deflated_sharpe_ratio(2.5, 756, 0.0, 3.0, 0.40, None),
            Err(DiscoveryError::RegistryUnavailable)
        );
        assert_eq!(
            compute_deflated_sharpe_ratio(2.5, 756, 0.0, 3.0, 0.40, Some(0)),
            Err(DiscoveryError::RegistryUnavailable)
        );

        // Worked table: T = 756, std_trials_ann = 0.40
        // 1. Naive N=50 bug: SR=1.95, skew=-0.60, kurt=6.0 -> DSR ~= 0.9574 (false pass!)
        let (_, dsr_naive) = compute_deflated_sharpe_ratio(1.95, 756, -0.60, 6.0, 0.40, Some(50))
            .unwrap_or((0.0, 0.0));
        assert!(
            (dsr_naive - 0.9574).abs() < 0.002,
            "expected ~0.9574, got {dsr_naive}"
        );

        // 2. Honest Search Registry N=25_000: SR=1.95, skew=-0.60, kurt=6.0 -> DSR ~= 0.7010 (REJECTED!)
        let (_, dsr_honest_fail) =
            compute_deflated_sharpe_ratio(1.95, 756, -0.60, 6.0, 0.40, Some(25_000))
                .unwrap_or((0.0, 0.0));
        assert!(
            (dsr_honest_fail - 0.7010).abs() < 0.002,
            "expected ~0.7010, got {dsr_honest_fail}"
        );
        assert!(dsr_honest_fail < STAGE4_DSR_MIN);

        // 3. Genuine Edge Candidate A: SR=2.65, skew=-0.25, kurt=4.2, N=25_000 -> DSR ~= 0.9563 (PASS!)
        let (_, dsr_pass) =
            compute_deflated_sharpe_ratio(2.65, 756, -0.25, 4.2, 0.40, Some(25_000))
                .unwrap_or((0.0, 0.0));
        assert!(
            (dsr_pass - 0.9563).abs() < 0.002,
            "expected ~0.9563, got {dsr_pass}"
        );
        assert!(dsr_pass >= STAGE4_DSR_MIN);

        // 4. Worked 15-path PBO: 1/15 = 0.0667 <= 0.10 PASS vs 2/15 = 0.1333 > 0.10 FAIL
        let pass_ranks = [
            0.78, 0.82, 0.65, 0.91, 0.72, 0.85, 0.42, 0.74, 0.88, 0.69, 0.80, 0.76, 0.61, 0.84,
            0.70,
        ];
        let (pbo_pass, neg_pass) = compute_pbo_from_ranks(&pass_ranks);
        assert_eq!(neg_pass, 1);
        assert!((pbo_pass - (1.0 / 15.0)).abs() < 1e-9);
        assert!(pbo_pass <= STAGE4_PBO_MAX);

        let mut fail_ranks = pass_ranks;
        fail_ranks[12] = 0.35;
        let (pbo_fail, neg_fail) = compute_pbo_from_ranks(&fail_ranks);
        assert_eq!(neg_fail, 2);
        assert!(pbo_fail > STAGE4_PBO_MAX);
    }
}
