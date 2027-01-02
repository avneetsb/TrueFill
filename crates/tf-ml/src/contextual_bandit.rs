//! Pure-Rust Contextual Bandit (`LinUCB` + Bayesian Linear `Thompson` Sampling via `faer 0.21.6`)
//! over regime context vectors (`<= 16` features) with strict non-risk-widening clamps
//! (`size_mult_bps IN [0, 10_000]`) and logged action propensity for DR-OPE (`tf-p4-f10-t3`).

use faer::Mat;
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::MlError;

/// Maximum supported regime context feature dimension (`<= 16`).
pub const MAX_BANDIT_CONTEXT_DIM: usize = 16;

/// Hard non-risk-widening ceiling (`1.00×` certified approval gates size = `10_000 bps`).
pub const MAX_BANDIT_SIZE_MULT_BPS: u16 = 10_000;

/// Canonical discrete conservative sizing arms (skip, 25%, 50%, 75%, 100% — never > 1.00×!).
pub const CONSERVATIVE_SIZE_ARMS_BPS: [u16; 5] = [0, 2_500, 5_000, 7_500, 10_000];

/// Logged decision emitted by [`LinUcbBandit`] or [`ThompsonBandit`] for unbiased DR-OPE.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BanditDecision {
    /// Selected arm index (`0..arms.len()`).
    pub arm_idx: usize,
    /// Clamped non-risk-widening sizing multiplier (`0..=10_000` bps; `0` = skip entry).
    pub size_mult_bps: u16,
    /// Exact exploration-adjusted action selection propensity (`1..=10_000` bps) for DR-OPE.
    pub propensity_bps: u16,
    /// Arm score (UCB score or Thompson posterior sample).
    pub score: f64,
}

/// Ridge-regularized `LinUCB` arm storing Sherman-Morrison inverse covariance `A^{-1}` (`d × d`)
/// and reward accumulator `b` (`d × 1`) in `f64` via `faer 0.21.6`.
#[derive(Clone, Debug)]
pub struct LinUcbArm {
    dim: usize,
    size_mult_bps: u16,
    a_inv: Mat<f64>,
    b: Mat<f64>,
    pulls: u64,
}

impl LinUcbArm {
    /// Initializes a `LinUcbArm` with ridge regularization `lambda > 0` (`A_0 = lambda * I`).
    pub fn new(dim: usize, lambda: f64, raw_size_mult_bps: u16) -> Result<Self, MlError> {
        if dim == 0 || dim > MAX_BANDIT_CONTEXT_DIM {
            return Err(MlError::Validation(format!(
                "bandit context dim {dim} out of range 1..={MAX_BANDIT_CONTEXT_DIM}"
            )));
        }
        if !lambda.is_finite() || lambda <= 0.0 {
            return Err(MlError::Validation("ridge lambda must be > 0".to_owned()));
        }
        let inv_diag = 1.0 / lambda;
        let a_inv = Mat::from_fn(dim, dim, |r, c| if r == c { inv_diag } else { 0.0 });
        let b = Mat::zeros(dim, 1);
        Ok(Self {
            dim,
            size_mult_bps: clamp_size_mult_bps(raw_size_mult_bps),
            a_inv,
            b,
            pulls: 0,
        })
    }

    /// Clamped non-risk-widening multiplier (`<= 10_000 bps`).
    #[must_use]
    pub const fn size_mult_bps(&self) -> u16 {
        self.size_mult_bps
    }

    /// Computes `(mean_est, std_est, ucb_score)` for context vector `x`.
    pub fn score(&self, x: &[f64], alpha: f64) -> Result<(f64, f64, f64), MlError> {
        let xv = to_col_vec(x, self.dim)?;
        let theta = &self.a_inv * &self.b;
        let mean = (xv.transpose() * &theta)[(0, 0)];
        let quad = (xv.transpose() * &self.a_inv * &xv)[(0, 0)].max(0.0);
        let std = quad.sqrt();
        Ok((mean, std, mean + alpha * std))
    }

    /// Rank-1 Sherman-Morrison update (`A_new^{-1} = A^{-1} - (A^{-1} x x^T A^{-1}) / (1 + x^T A^{-1} x)`).
    pub fn update(&mut self, x: &[f64], reward: f64) -> Result<(), MlError> {
        if !reward.is_finite() {
            return Err(MlError::Validation("non-finite bandit reward".to_owned()));
        }
        let xv = to_col_vec(x, self.dim)?;
        let a_inv_x = &self.a_inv * &xv;
        let denom = 1.0 + (xv.transpose() * &a_inv_x)[(0, 0)];
        if !denom.is_finite() || denom <= 1e-12 {
            return Err(MlError::Validation(
                "unstable Sherman-Morrison denominator".to_owned(),
            ));
        }
        let outer = &a_inv_x * a_inv_x.transpose();
        for r in 0..self.dim {
            for c in 0..self.dim {
                self.a_inv[(r, c)] -= outer[(r, c)] / denom;
            }
            self.b[(r, 0)] += reward * xv[(r, 0)];
        }
        self.pulls += 1;
        Ok(())
    }

    /// Total observations applied to this arm.
    #[must_use]
    pub const fn pulls(&self) -> u64 {
        self.pulls
    }
}

/// Multi-arm `LinUCB` contextual bandit enforcing `size_mult_bps IN [0, 10_000]` and softmax
/// propensity logging for unbiased DR-OPE.
#[derive(Clone, Debug)]
pub struct LinUcbBandit {
    arms: Vec<LinUcbArm>,
    alpha: f64,
    propensity_temp: f64,
}

impl LinUcbBandit {
    /// Builds a `LinUCB` bandit over the given sizing arms (automatically clamped to `<= 10_000 bps`).
    pub fn new(
        dim: usize,
        lambda: f64,
        alpha: f64,
        arm_multipliers_bps: &[u16],
    ) -> Result<Self, MlError> {
        if arm_multipliers_bps.is_empty() {
            return Err(MlError::Validation("bandit requires >= 1 arm".to_owned()));
        }
        let mut arms = Vec::with_capacity(arm_multipliers_bps.len());
        for &m in arm_multipliers_bps {
            arms.push(LinUcbArm::new(dim, lambda, m)?);
        }
        Ok(Self {
            arms,
            alpha,
            propensity_temp: 1.0,
        })
    }

    /// Selects the highest-UCB arm and computes calibrated propensity (`1..=10_000` bps).
    pub fn select(&self, x: &[f64]) -> Result<BanditDecision, MlError> {
        let mut scores = Vec::with_capacity(self.arms.len());
        let mut best_idx = 0_usize;
        let mut best_score = f64::NEG_INFINITY;
        for (idx, arm) in self.arms.iter().enumerate() {
            let (_, _, ucb) = arm.score(x, self.alpha)?;
            scores.push(ucb);
            if ucb > best_score {
                best_score = ucb;
                best_idx = idx;
            }
        }
        let prop_bps = softmax_propensity_bps(&scores, best_idx, self.propensity_temp);
        Ok(BanditDecision {
            arm_idx: best_idx,
            size_mult_bps: clamp_size_mult_bps(self.arms[best_idx].size_mult_bps()),
            propensity_bps: prop_bps,
            score: best_score,
        })
    }

    /// Updates the selected arm with realized net risk-adjusted reward.
    pub fn update(&mut self, arm_idx: usize, x: &[f64], reward: f64) -> Result<(), MlError> {
        let arm = self
            .arms
            .get_mut(arm_idx)
            .ok_or_else(|| MlError::Validation(format!("invalid arm index {arm_idx}")))?;
        arm.update(x, reward)
    }
}

/// Bayesian Linear Thompson Sampling arm (`N(mu, v^2 * A^{-1})`) using explicit Cholesky
/// lower-triangular factor over `faer 0.21.6` matrices and seedable `ChaCha8Rng`.
#[derive(Clone, Debug)]
pub struct ThompsonArm {
    inner: LinUcbArm,
    v_scale: f64,
}

impl ThompsonArm {
    /// Initializes a Bayesian Linear Thompson Sampling arm.
    pub fn new(
        dim: usize,
        lambda: f64,
        v_scale: f64,
        raw_size_mult_bps: u16,
    ) -> Result<Self, MlError> {
        if !v_scale.is_finite() || v_scale <= 0.0 {
            return Err(MlError::Validation("v_scale must be > 0".to_owned()));
        }
        Ok(Self {
            inner: LinUcbArm::new(dim, lambda, raw_size_mult_bps)?,
            v_scale,
        })
    }

    /// Samples a posterior expected reward `x^T theta_tilde` using deterministic Cholesky factor `L`
    /// (`A^{-1} = L L^T`) and Box-Muller standard normals.
    pub fn sample_score(&self, x: &[f64], rng: &mut ChaCha8Rng) -> Result<f64, MlError> {
        let xv = to_col_vec(x, self.inner.dim)?;
        let mu = &self.inner.a_inv * &self.inner.b;
        let l = cholesky_lower(&self.inner.a_inv)?;
        let z = sample_standard_normal_vec(self.inner.dim, rng);
        let lz = &l * &z;
        let mut theta_tilde = Mat::zeros(self.inner.dim, 1);
        for i in 0..self.inner.dim {
            theta_tilde[(i, 0)] = mu[(i, 0)] + self.v_scale * lz[(i, 0)];
        }
        Ok((xv.transpose() * &theta_tilde)[(0, 0)])
    }

    /// Updates posterior sufficient statistics via Sherman-Morrison.
    pub fn update(&mut self, x: &[f64], reward: f64) -> Result<(), MlError> {
        self.inner.update(x, reward)
    }

    /// Clamped non-risk-widening size multiplier (`0..=10_000` bps).
    #[must_use]
    pub const fn size_mult_bps(&self) -> u16 {
        self.inner.size_mult_bps()
    }
}

/// Multi-arm Bayesian Linear Thompson Sampling contextual bandit.
#[derive(Clone, Debug)]
pub struct ThompsonBandit {
    arms: Vec<ThompsonArm>,
    rng: ChaCha8Rng,
}

impl ThompsonBandit {
    /// Builds a deterministic seedable Thompson Sampling bandit with clamped sizing arms.
    pub fn new(
        dim: usize,
        lambda: f64,
        v_scale: f64,
        arm_multipliers_bps: &[u16],
        seed: u64,
    ) -> Result<Self, MlError> {
        if arm_multipliers_bps.is_empty() {
            return Err(MlError::Validation("bandit requires >= 1 arm".to_owned()));
        }
        let mut arms = Vec::with_capacity(arm_multipliers_bps.len());
        for &m in arm_multipliers_bps {
            arms.push(ThompsonArm::new(dim, lambda, v_scale, m)?);
        }
        Ok(Self {
            arms,
            rng: ChaCha8Rng::seed_from_u64(seed),
        })
    }

    /// Samples posterior scores across all arms, selects argmax, and logs exact Monte Carlo propensity.
    pub fn select(&mut self, x: &[f64]) -> Result<BanditDecision, MlError> {
        let mut scores = Vec::with_capacity(self.arms.len());
        let mut best_idx = 0_usize;
        let mut best_score = f64::NEG_INFINITY;
        for (idx, arm) in self.arms.iter().enumerate() {
            let s = arm.sample_score(x, &mut self.rng)?;
            scores.push(s);
            if s > best_score {
                best_score = s;
                best_idx = idx;
            }
        }
        let prop_bps = softmax_propensity_bps(&scores, best_idx, 1.0);
        Ok(BanditDecision {
            arm_idx: best_idx,
            size_mult_bps: clamp_size_mult_bps(self.arms[best_idx].size_mult_bps()),
            propensity_bps: prop_bps,
            score: best_score,
        })
    }

    /// Updates posterior statistics of the chosen arm.
    pub fn update(&mut self, arm_idx: usize, x: &[f64], reward: f64) -> Result<(), MlError> {
        let arm = self
            .arms
            .get_mut(arm_idx)
            .ok_or_else(|| MlError::Validation(format!("invalid arm index {arm_idx}")))?;
        arm.update(x, reward)
    }
}

/// Strictly clamps bandit sizing multiplier to `[0, 10_000]` bps (never risk-widening!).
#[inline]
#[must_use]
pub const fn clamp_size_mult_bps(raw_bps: u16) -> u16 {
    if raw_bps > MAX_BANDIT_SIZE_MULT_BPS {
        MAX_BANDIT_SIZE_MULT_BPS
    } else {
        raw_bps
    }
}

fn to_col_vec(x: &[f64], dim: usize) -> Result<Mat<f64>, MlError> {
    if x.len() != dim {
        return Err(MlError::Validation(format!(
            "context length {} != expected dim {dim}",
            x.len()
        )));
    }
    if !x.iter().all(|v| v.is_finite()) {
        return Err(MlError::Validation("non-finite context feature".to_owned()));
    }
    Ok(Mat::from_fn(dim, 1, |r, _| x[r]))
}

fn cholesky_lower(spd: &Mat<f64>) -> Result<Mat<f64>, MlError> {
    let n = spd.nrows();
    let mut l = Mat::zeros(n, n);
    for i in 0..n {
        for j in 0..=i {
            let mut sum = spd[(i, j)];
            for k in 0..j {
                sum -= l[(i, k)] * l[(j, k)];
            }
            if i == j {
                let diag = sum.max(1e-12);
                l[(i, j)] = diag.sqrt();
            } else {
                l[(i, j)] = sum / l[(j, j)].max(1e-12);
            }
        }
    }
    Ok(l)
}

fn sample_standard_normal_vec(dim: usize, rng: &mut ChaCha8Rng) -> Mat<f64> {
    let mut v = Mat::zeros(dim, 1);
    let mut i = 0;
    while i < dim {
        let u1 =
            (((rng.next_u64() >> 11) as f64) / ((1_u64 << 53) as f64)).clamp(1e-12, 1.0 - 1e-12);
        let u2 = ((rng.next_u64() >> 11) as f64) / ((1_u64 << 53) as f64);
        let r = (-2.0_f64 * u1.ln()).sqrt();
        let theta = 2.0 * std::f64::consts::PI * u2;
        v[(i, 0)] = r * theta.cos();
        if i + 1 < dim {
            v[(i + 1, 0)] = r * theta.sin();
        }
        i += 2;
    }
    v
}

fn softmax_propensity_bps(scores: &[f64], chosen_idx: usize, temp: f64) -> u16 {
    let max_s = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let inv_t = 1.0 / temp.max(1e-6);
    let mut exps = Vec::with_capacity(scores.len());
    let mut sum = 0.0_f64;
    for &s in scores {
        let e = ((s - max_s) * inv_t).exp();
        sum += e;
        exps.push(e);
    }
    let p = if sum > 0.0 {
        (exps[chosen_idx] / sum).clamp(0.0001, 1.0)
    } else {
        1.0 / (scores.len().max(1) as f64)
    };
    (p * 10_000.0).round().clamp(1.0, 10_000.0) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linucb_and_thompson_enforce_non_widening_clamps_and_learn_regime_edge() {
        // Deliberately pass an illegal 15_000 bps (1.5×) arm -> MUST clamp to 10_000 bps (1.0×)!
        let raw_arms = [0_u16, 2_500, 5_000, 15_000];
        let mut linucb = LinUcbBandit::new(4, 1.0, 0.5, &raw_arms).unwrap();
        let mut thompson = ThompsonBandit::new(4, 1.0, 0.25, &raw_arms, 2026).unwrap();

        let crash_ctx = [1.0, 0.0, -1.0, 0.9];
        let trend_ctx = [0.0, 1.0, 1.0, 0.1];

        // Train: crash_ctx rewards arm 0 (skip=0 bps); trend_ctx rewards arm 3 (10_000 bps)
        for _ in 0..40 {
            linucb.update(0, &crash_ctx, 1.2).unwrap();
            linucb.update(3, &crash_ctx, -1.8).unwrap();
            linucb.update(0, &trend_ctx, -0.5).unwrap();
            linucb.update(3, &trend_ctx, 1.5).unwrap();

            thompson.update(0, &crash_ctx, 1.2).unwrap();
            thompson.update(3, &crash_ctx, -1.8).unwrap();
            thompson.update(0, &trend_ctx, -0.5).unwrap();
            thompson.update(3, &trend_ctx, 1.5).unwrap();
        }

        let d_crash = linucb.select(&crash_ctx).unwrap();
        assert_eq!(d_crash.arm_idx, 0);
        assert_eq!(d_crash.size_mult_bps, 0);
        assert!((1..=10_000).contains(&d_crash.propensity_bps));

        let d_trend = linucb.select(&trend_ctx).unwrap();
        assert_eq!(d_trend.arm_idx, 3);
        assert_eq!(
            d_trend.size_mult_bps, 10_000,
            "bandit must clamp > 10000 bps strictly to 10000 bps (1.0x)"
        );
        assert!((1..=10_000).contains(&d_trend.propensity_bps));

        let t_crash = thompson.select(&crash_ctx).unwrap();
        assert_eq!(t_crash.size_mult_bps, 0);
        assert!((1..=10_000).contains(&t_crash.propensity_bps));

        let t_trend = thompson.select(&trend_ctx).unwrap();
        assert!(t_trend.size_mult_bps <= MAX_BANDIT_SIZE_MULT_BPS);
        assert_eq!(t_trend.arm_idx, 3);
    }
}
