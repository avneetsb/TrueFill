//! Strictly forward-only Multivariate Student-t (`df = 5`) log-space HMM filter (`tf-p4-f3-t2`).
//!
//! Enforces `PRE-C06-03` (row-stochastic transition matrix & positive-definite Cholesky covariance),
//! log-sum-exp numerical stability under `20σ` gaps, C10 `EVENT_EXPIRY` prior boost (`w_event = 3.0`),
//! and Mahalanobis unknown-tail guard (`> 4.5σ` capping weight `<= 0.25x`).

use serde::{Deserialize, Serialize};
use statrs::function::gamma::ln_gamma;

use crate::RegimeError;
use crate::taxonomy::{
    CALENDAR_FLAG_EVENT_EXPIRY, INTRADAY_REGIME_COUNT, MACRO_REGIME_COUNT, MacroRegime,
};

/// Student-t degrees of freedom (`df = 5.0`, heavy-tailed for Indian F&O gaps).
pub const STUDENT_T_DF: f64 = 5.0;
/// Event/expiry prior multiplier applied when C10 `CALENDAR_FLAG_EVENT_EXPIRY` is active (`3.0`).
pub const EVENT_EXPIRY_PRIOR_BOOST: f64 = 3.0;
/// Mahalanobis distance threshold (`4.5σ`) triggering unknown-tail weight cap (`<= 0.25x`).
pub const UNKNOWN_TAIL_MAHALANOBIS_SIGMA: f64 = 4.5;
/// Portfolio weight cap when `unknown_tail_flag == true` (`0.25x`).
pub const UNKNOWN_TAIL_WEIGHT_CAP: f64 = 0.25;

/// Single state's Student-t emission parameters (`D`-dimensional diagonal-or-full SPD covariance).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StudentTEmission {
    /// Mean vector (length `D`).
    pub mean: Vec<f64>,
    /// Symmetric positive-definite covariance matrix stored row-major (`D × D`).
    pub cov: Vec<f64>,
    /// Degrees of freedom (`> 2.0`, default `5.0`).
    pub df: f64,
}

#[derive(Clone, Debug)]
struct CompiledEmission {
    dim: usize,
    mean: Vec<f64>,
    chol_lower: Vec<f64>, // D × D lower-triangular L where L L^T = cov
    log_norm_const: f64,
    df: f64,
}

impl CompiledEmission {
    fn compile(spec: &StudentTEmission) -> Result<Self, RegimeError> {
        let d = spec.mean.len();
        if d == 0 || spec.cov.len() != d * d || !spec.df.is_finite() || spec.df <= 2.0 {
            return Err(RegimeError::InvalidModel(
                "emission dimension or degrees-of-freedom invalid",
            ));
        }
        if spec.mean.iter().any(|v| !v.is_finite()) || spec.cov.iter().any(|v| !v.is_finite()) {
            return Err(RegimeError::InvalidModel(
                "emission mean/covariance contains non-finite value",
            ));
        }

        // Cholesky factorization L L^T = cov validating strict positive-definiteness (PRE-C06-03).
        let mut l = vec![0.0_f64; d * d];
        let mut log_det = 0.0_f64;
        for i in 0..d {
            for j in 0..=i {
                let mut sum = spec.cov[i * d + j];
                for k in 0..j {
                    sum -= l[i * d + k] * l[j * d + k];
                }
                if i == j {
                    if sum <= 1e-12 || !sum.is_finite() {
                        return Err(RegimeError::InvalidModel(
                            "covariance matrix is not strictly positive definite",
                        ));
                    }
                    let diag = sum.sqrt();
                    l[i * d + j] = diag;
                    log_det += 2.0 * diag.ln();
                } else {
                    l[i * d + j] = sum / l[j * d + j];
                }
            }
        }

        let df = spec.df;
        let df_f = df;
        let d_f = d as f64;
        let log_norm_const = ln_gamma(0.5 * (df_f + d_f))
            - ln_gamma(0.5 * df_f)
            - 0.5 * d_f * (df_f * core::f64::consts::PI).ln()
            - 0.5 * log_det;

        Ok(Self {
            dim: d,
            mean: spec.mean.clone(),
            chol_lower: l,
            log_norm_const,
            df,
        })
    }

    /// Evaluate `(log_pdf, mahalanobis_sigma)` for observation `x` without heap allocation on small `D`.
    fn log_pdf_and_mahalanobis(&self, x: &[f64]) -> (f64, f64) {
        let d = self.dim;
        let mut y = [0.0_f64; 16];
        let use_stack = d <= y.len();
        let mut heap_y = if use_stack {
            Vec::new()
        } else {
            vec![0.0_f64; d]
        };
        let sol: &mut [f64] = if use_stack {
            &mut y[..d]
        } else {
            &mut heap_y[..d]
        };

        // Forward substitution L * y = (x - mean)
        let mut maha_sq = 0.0_f64;
        for i in 0..d {
            let xi = if x[i].is_finite() { x[i] } else { self.mean[i] };
            let mut sum = xi - self.mean[i];
            for k in 0..i {
                sum -= self.chol_lower[i * d + k] * sol[k];
            }
            let yi = sum / self.chol_lower[i * d + i];
            sol[i] = yi;
            maha_sq += yi * yi;
        }

        let log_pdf =
            self.log_norm_const - 0.5 * (self.df + d as f64) * (1.0 + (maha_sq / self.df)).ln();
        (log_pdf, maha_sq.sqrt())
    }
}

/// Strictly forward-only log-space HMM filter with fixed state count `N`.
#[derive(Clone, Debug)]
pub struct ForwardStudentTHmm<const N: usize> {
    log_transition: [[f64; N]; N],
    log_posterior: [f64; N],
    emissions: Vec<CompiledEmission>,
    event_state_index: Option<usize>,
}

/// Outcome of one causal forward HMM filtering step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForwardStepOutput<const N: usize> {
    /// Normalized posterior probabilities summing to `1.0 ± 1e-6`.
    pub probs: [f64; N],
    /// Minimum Mahalanobis distance across all `N` states.
    pub min_mahalanobis_sigma: f64,
    /// True iff `min_mahalanobis_sigma > 4.5σ` (unknown-tail cap `<= 0.25x`).
    pub unknown_tail_flag: bool,
}

impl<const N: usize> ForwardStudentTHmm<N> {
    /// Validate `PRE-C06-03` (row-stochastic `transition`, valid `initial_probs`, Cholesky PD
    /// emissions) and construct a causal forward-only HMM filter.
    pub fn new(
        transition: [[f64; N]; N],
        initial_probs: [f64; N],
        emissions: &[StudentTEmission],
        event_state_index: Option<usize>,
    ) -> Result<Self, RegimeError> {
        if N == 0 || emissions.len() != N {
            return Err(RegimeError::InvalidModel("state count mismatch"));
        }
        let mut log_transition = [[f64::NEG_INFINITY; N]; N];
        for (i, row) in transition.iter().enumerate() {
            let mut row_sum = 0.0_f64;
            for (j, &p) in row.iter().enumerate() {
                if !p.is_finite() || !(0.0..=1.0).contains(&p) {
                    return Err(RegimeError::InvalidModel(
                        "transition probability out of [0, 1]",
                    ));
                }
                row_sum += p;
                log_transition[i][j] = if p > 0.0 { p.ln() } else { -1e9 };
            }
            if (row_sum - 1.0).abs() > 1e-5 {
                return Err(RegimeError::InvalidModel(
                    "transition matrix row does not sum to 1.0 (PRE-C06-03)",
                ));
            }
        }

        let mut init_sum = 0.0_f64;
        let mut log_posterior = [0.0_f64; N];
        for (i, &p) in initial_probs.iter().enumerate() {
            if !p.is_finite() || !(0.0..=1.0).contains(&p) {
                return Err(RegimeError::InvalidModel(
                    "initial probability out of [0, 1]",
                ));
            }
            init_sum += p;
            log_posterior[i] = if p > 0.0 { p.ln() } else { -1e9 };
        }
        if (init_sum - 1.0).abs() > 1e-5 {
            return Err(RegimeError::InvalidModel(
                "initial state distribution does not sum to 1.0",
            ));
        }

        let mut compiled = Vec::with_capacity(N);
        let expected_dim = emissions[0].mean.len();
        for e in emissions {
            if e.mean.len() != expected_dim {
                return Err(RegimeError::InvalidModel(
                    "inconsistent emission feature dimensions",
                ));
            }
            compiled.push(CompiledEmission::compile(e)?);
        }

        Ok(Self {
            log_transition,
            log_posterior,
            emissions: compiled,
            event_state_index,
        })
    }

    /// Execute one strictly causal forward prediction + likelihood update step in log-space.
    pub fn step(
        &mut self,
        obs: &[f64],
        calendar_flags: u16,
    ) -> Result<ForwardStepOutput<N>, RegimeError> {
        let expected_dim = self.emissions[0].dim;
        if obs.len() != expected_dim {
            return Err(RegimeError::DimensionMismatch(format!(
                "obs len {} != expected {expected_dim}",
                obs.len()
            )));
        }

        // 1. Predict: log P(z_t = j | x_{1:t-1}) = logsumexp_i (log P(z_{t-1} = i) + log A_{ij})
        let mut log_pred = [0.0_f64; N];
        for (j, slot) in log_pred.iter_mut().enumerate() {
            let mut terms = [0.0_f64; N];
            for (i, term) in terms.iter_mut().enumerate() {
                *term = self.log_posterior[i] + self.log_transition[i][j];
            }
            *slot = log_sum_exp(&terms);
        }

        // 2. Apply C10 EVENT_EXPIRY prior boost (w_event = 3.0) when expiry/event flag is active.
        if (calendar_flags & CALENDAR_FLAG_EVENT_EXPIRY) != 0
            && let Some(ev_idx) = self.event_state_index
            && ev_idx < N
        {
            log_pred[ev_idx] += EVENT_EXPIRY_PRIOR_BOOST.ln();
        }

        // 3. Emission update in log-space + Mahalanobis unknown-tail detection.
        let mut log_unnorm = [0.0_f64; N];
        let mut min_maha = f64::INFINITY;
        for j in 0..N {
            let (log_lik, maha) = self.emissions[j].log_pdf_and_mahalanobis(obs);
            if maha < min_maha {
                min_maha = maha;
            }
            log_unnorm[j] = log_pred[j] + log_lik;
        }

        // 4. Normalize via log-sum-exp so extreme 20σ gaps never underflow to NaN.
        let lse = log_sum_exp(&log_unnorm);
        let mut probs = [0.0_f64; N];
        let mut sum = 0.0_f64;
        for j in 0..N {
            self.log_posterior[j] = log_unnorm[j] - lse;
            let p = self.log_posterior[j].exp();
            probs[j] = if p.is_finite() { p } else { 1.0 / (N as f64) };
            sum += probs[j];
        }
        if sum > 0.0 {
            for p in &mut probs {
                *p /= sum;
            }
        }

        Ok(ForwardStepOutput {
            probs,
            min_mahalanobis_sigma: min_maha,
            unknown_tail_flag: min_maha > UNKNOWN_TAIL_MAHALANOBIS_SIGMA,
        })
    }

    /// Inspect current normalized posterior without mutating state.
    #[must_use]
    pub fn current_probs(&self) -> [f64; N] {
        let mut out = [0.0_f64; N];
        let mut sum = 0.0_f64;
        for (i, &lp) in self.log_posterior.iter().enumerate() {
            let p = lp.exp();
            out[i] = p;
            sum += p;
        }
        if sum > 0.0 {
            for p in &mut out {
                *p /= sum;
            }
        }
        out
    }
}

fn log_sum_exp<const N: usize>(vals: &[f64; N]) -> f64 {
    let mut max_v = f64::NEG_INFINITY;
    for &v in vals {
        if v > max_v {
            max_v = v;
        }
    }
    if !max_v.is_finite() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    for &v in vals {
        sum += (v - max_v).exp();
    }
    max_v + sum.ln()
}

/// Construct a canonical default `6`-state Macro Student-t (`df = 5`) HMM over `3` standardized
/// features `[return_z, vol_z, trend_z]`.
pub fn default_macro_hmm() -> Result<ForwardStudentTHmm<MACRO_REGIME_COUNT>, RegimeError> {
    let mut a = [[0.02_f64; MACRO_REGIME_COUNT]; MACRO_REGIME_COUNT];
    for (i, row) in a.iter_mut().enumerate() {
        row[i] = 0.90;
    }
    let init = [1.0 / 6.0; MACRO_REGIME_COUNT];
    let means = [
        vec![0.7, -0.6, 1.0],  // TrendingLowVol
        vec![0.5, 1.2, 0.9],   // TrendingHighVol
        vec![0.0, -0.8, 0.0],  // RangeLowVol
        vec![0.0, 1.0, 0.0],   // RangeHighVol
        vec![-2.5, 2.8, -1.5], // CrisisCrash
        vec![0.1, 1.6, 0.1],   // EventExpiry
    ];
    let diag_cov = vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let emissions: Vec<StudentTEmission> = means
        .into_iter()
        .map(|mean| StudentTEmission {
            mean,
            cov: diag_cov.clone(),
            df: STUDENT_T_DF,
        })
        .collect();
    ForwardStudentTHmm::new(a, init, &emissions, Some(MacroRegime::EventExpiry as usize))
}

/// Construct a canonical default `4`-state Intraday Student-t (`df = 5`) HMM over `3` standardized
/// features `[bar_ret_z, bar_vol_z, imbalance_z]`.
pub fn default_intraday_hmm() -> Result<ForwardStudentTHmm<INTRADAY_REGIME_COUNT>, RegimeError> {
    let mut a = [[0.05_f64; INTRADAY_REGIME_COUNT]; INTRADAY_REGIME_COUNT];
    for (i, row) in a.iter_mut().enumerate() {
        row[i] = 0.85;
    }
    let init = [0.25; INTRADAY_REGIME_COUNT];
    let means = [
        vec![0.0, -0.6, 0.0],  // CalmBalanced
        vec![1.0, 0.4, 1.1],   // DirectionalDrive
        vec![0.0, 1.1, -0.2],  // ChoppyWhipsaw
        vec![-3.0, 3.0, -2.0], // FlashShock
    ];
    let diag_cov = vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let emissions: Vec<StudentTEmission> = means
        .into_iter()
        .map(|mean| StudentTEmission {
            mean,
            cov: diag_cov.clone(),
            df: STUDENT_T_DF,
        })
        .collect();
    ForwardStudentTHmm::new(a, init, &emissions, None)
}
