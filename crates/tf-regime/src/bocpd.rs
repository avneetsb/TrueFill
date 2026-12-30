//! Zero-allocation Adams-MacKay NIG Bayesian Online Changepoint Detection (`R_max = 250`)
//! triggering asymmetric de-risk shock bypass when `P(r_t <= 2) >= 0.85` (`tf-p4-f3-t3`).

use serde::{Deserialize, Serialize};
use statrs::function::gamma::ln_gamma;

use crate::hysteresis::BOCPD_SHOCK_BYPASS_THRESHOLD;

/// Fixed run-length arena capacity (`R_max = 250`, zero heap allocations per step).
pub const BOCPD_R_MAX: usize = 250;
/// Default intraday constant hazard timescale (`lambda_hazard = 80`).
pub const BOCPD_LAMBDA_INTRADAY: f64 = 80.0;
/// Default macro constant hazard timescale (`lambda_hazard = 30`).
pub const BOCPD_LAMBDA_MACRO: f64 = 30.0;

#[derive(Clone, Copy, Debug)]
struct NigParams {
    mu: f64,
    kappa: f64,
    alpha: f64,
    beta: f64,
}

impl NigParams {
    const fn prior() -> Self {
        Self {
            mu: 0.0,
            kappa: 1.0,
            alpha: 2.0,
            beta: 0.0005, // ~2.2% baseline return scale prior
        }
    }

    /// Exact Student-t predictive density `p(x | mu, kappa, alpha, beta)`.
    fn predictive_pdf(self, x: f64) -> f64 {
        let df = 2.0 * self.alpha;
        let scale_sq = (self.beta * (self.kappa + 1.0)) / (self.alpha * self.kappa);
        if !scale_sq.is_finite() || scale_sq <= 1e-18 {
            return 1e-300;
        }
        let z_sq = (x - self.mu).powi(2) / scale_sq;
        let log_p = ln_gamma(0.5 * (df + 1.0))
            - ln_gamma(0.5 * df)
            - 0.5 * (df * core::f64::consts::PI * scale_sq).ln()
            - 0.5 * (df + 1.0) * (1.0 + z_sq / df).ln();
        log_p.exp().max(1e-300)
    }

    /// Conjugate Normal-Inverse-Gamma posterior update with observation `x`.
    fn update(self, x: f64) -> Self {
        let kappa_new = self.kappa + 1.0;
        let mu_new = (self.kappa * self.mu + x) / kappa_new;
        let alpha_new = self.alpha + 0.5;
        let diff = x - self.mu;
        let beta_new = self.beta + 0.5 * (self.kappa * diff * diff) / kappa_new;
        Self {
            mu: mu_new,
            kappa: kappa_new,
            alpha: alpha_new,
            beta: beta_new.max(1e-12),
        }
    }
}

/// Output emitted per observation by [`BocpdTracker::update`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BocpdStep {
    /// Cumulative probability of a fresh changepoint within last 2 bars: `sum_{r=0..=2} P(r_t = r)`.
    pub changepoint_prob: f64,
    /// True iff `changepoint_prob >= 0.85` AND `is_adverse_shock` (strictly asymmetric de-risk).
    pub shock_bypass_active: bool,
    /// Most probable run length `argmax_r P(r_t = r)`.
    pub map_run_length: usize,
}

/// Fixed-size zero-allocation Adams-MacKay BOCPD tracker (`R_max = 250`).
#[derive(Clone, Debug)]
pub struct BocpdTracker {
    hazard: f64,
    prior: NigParams,
    run_probs: [f64; BOCPD_R_MAX + 1],
    next_probs: [f64; BOCPD_R_MAX + 1],
    params: [NigParams; BOCPD_R_MAX + 1],
    next_params: [NigParams; BOCPD_R_MAX + 1],
    active_len: usize,
}

impl BocpdTracker {
    /// Construct a new fixed-arena tracker with constant hazard `1 / lambda_hazard`.
    #[must_use]
    pub fn new(lambda_hazard: f64) -> Self {
        let hazard = (1.0 / lambda_hazard.max(2.0)).clamp(1e-4, 0.5);
        let prior = NigParams::prior();
        let mut run_probs = [0.0_f64; BOCPD_R_MAX + 1];
        run_probs[0] = 1.0;
        Self {
            hazard,
            prior,
            run_probs,
            next_probs: [0.0_f64; BOCPD_R_MAX + 1],
            params: [prior; BOCPD_R_MAX + 1],
            next_params: [prior; BOCPD_R_MAX + 1],
            active_len: 1,
        }
    }

    /// Intraday tracker (`lambda_hazard = 80`).
    #[must_use]
    pub fn intraday() -> Self {
        Self::new(BOCPD_LAMBDA_INTRADAY)
    }

    /// Macro tracker (`lambda_hazard = 30`).
    #[must_use]
    pub fn macro_horizon() -> Self {
        Self::new(BOCPD_LAMBDA_MACRO)
    }

    /// Ingest one causal scalar shock feature (e.g. bar return or volatility shock) with zero heap
    /// allocations. `is_adverse_shock` distinguishes negative drawdown/VIX-spike shocks from
    /// benign positive ramps so upward risk ramping NEVER bypasses dwell (`FR-C06-03`).
    #[inline]
    pub fn update(&mut self, x: f64, is_adverse_shock: bool) -> BocpdStep {
        let obs = if x.is_finite() { x } else { 0.0 };
        let h = self.hazard;
        let one_minus_h = 1.0 - h;
        let len = self.active_len.min(BOCPD_R_MAX);

        self.next_probs[0] = 0.0;
        let mut cp_mass = 0.0_f64;
        let mut norm = 0.0_f64;

        for r in 0..len {
            let p_r = self.run_probs[r];
            if p_r <= 0.0 {
                continue;
            }
            let pred = self.params[r].predictive_pdf(obs);
            let growth = p_r * pred * one_minus_h;
            let cp = p_r * pred * h;
            let next_r = (r + 1).min(BOCPD_R_MAX);
            if next_r == BOCPD_R_MAX && r == BOCPD_R_MAX - 1 {
                self.next_probs[BOCPD_R_MAX] = growth;
            } else if next_r == BOCPD_R_MAX {
                self.next_probs[BOCPD_R_MAX] += growth;
            } else {
                self.next_probs[next_r] = growth;
            }
            cp_mass += cp;
            norm += growth + cp;
        }
        self.next_probs[0] = cp_mass;

        let new_len = (len + 1).min(BOCPD_R_MAX + 1);
        if norm > 0.0 && norm.is_finite() {
            for r in 0..new_len {
                self.run_probs[r] = self.next_probs[r] / norm;
                self.next_probs[r] = 0.0;
            }
        } else {
            for r in 0..new_len {
                self.run_probs[r] = 0.0;
                self.next_probs[r] = 0.0;
            }
            self.run_probs[0] = 1.0;
        }

        // Update conjugate NIG sufficient statistics strictly in-place via double buffer.
        self.next_params[0] = self.prior;
        for r in 0..len {
            let dst = (r + 1).min(BOCPD_R_MAX);
            self.next_params[dst] = self.params[r].update(obs);
        }
        self.params[..new_len].copy_from_slice(&self.next_params[..new_len]);
        self.active_len = new_len;

        let cp_top = new_len.min(3);
        let mut changepoint_prob: f64 = self.run_probs.iter().take(cp_top).sum();
        changepoint_prob = changepoint_prob.clamp(0.0, 1.0);

        let mut map_run_length = 0_usize;
        let mut best_p = -1.0_f64;
        for (r, &prob) in self.run_probs.iter().enumerate().take(new_len) {
            if prob > best_p {
                best_p = prob;
                map_run_length = r;
            }
        }

        BocpdStep {
            changepoint_prob,
            shock_bypass_active: is_adverse_shock
                && changepoint_prob >= BOCPD_SHOCK_BYPASS_THRESHOLD,
            map_run_length,
        }
    }
}
