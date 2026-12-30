//! Raw Gatheral SVI volatility smile parameterization and Durrleman butterfly arbitrage guard.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Error returned when validating or fitting a Gatheral SVI smile.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum SviError {
    /// Fewer than 3 valid option quotes were supplied for smile fitting.
    #[error("SVI calibration requires at least 3 valid quotes, got {0}")]
    InsufficientQuotes(usize),
    /// SVI parameter constraints (`b >= 0`, `|rho| < 1`, `sigma > 0`, `w_min >= 0`) were violated.
    #[error("invalid SVI parameter(s): {0}")]
    InvalidParameters(&'static str),
    /// Durrleman butterfly density `g(k)` became negative, implying static arbitrage.
    #[error("SVI smile violates Durrleman no-butterfly-arbitrage at k={k:.4} (g={g:.6})")]
    ArbitrageViolation {
        /// Log-moneyness `k = ln(K / F)` where violation occurred.
        k: f64,
        /// Negative Durrleman butterfly density `g(k)`.
        g: f64,
    },
}

/// Raw Gatheral SVI smile parameters:
/// `w(k) = a + b * (rho * (k - m) + sqrt((k - m)^2 + sigma^2))`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SviParams {
    /// Vertical total-variance level `a`.
    pub a: f64,
    /// Wing slope `b >= 0`.
    pub b: f64,
    /// Skew rotation `|rho| < 1`.
    pub rho: f64,
    /// Horizontal translation `m`.
    pub m: f64,
    /// ATM curvature `sigma > 0`.
    pub sigma: f64,
}

/// Observed option smile quote weighted by inverse spread / vega.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SviQuote {
    /// Log-moneyness `k = ln(K / F)`.
    pub log_moneyness: f64,
    /// Observed total implied variance `w = sigma_iv^2 * T`.
    pub total_variance: f64,
    /// Positive regression weight (e.g. inverse bid-ask spread or vega).
    pub weight: f64,
}

impl SviParams {
    /// Evaluates total implied variance `w(k)` at log-moneyness `k = ln(K / F)`.
    #[inline]
    #[must_use]
    pub fn total_variance(&self, k: f64) -> f64 {
        let km = k - self.m;
        self.a + self.b * (self.rho * km + libm::sqrt(km * km + self.sigma * self.sigma))
    }

    /// Evaluates first derivative `w'(k)`.
    #[inline]
    #[must_use]
    pub fn first_derivative(&self, k: f64) -> f64 {
        let km = k - self.m;
        let rad = libm::sqrt(km * km + self.sigma * self.sigma);
        self.b * (self.rho + km / rad)
    }

    /// Evaluates second derivative `w''(k)`.
    #[inline]
    #[must_use]
    pub fn second_derivative(&self, k: f64) -> f64 {
        let km = k - self.m;
        let rad2 = km * km + self.sigma * self.sigma;
        let rad = libm::sqrt(rad2);
        self.b * (self.sigma * self.sigma) / (rad2 * rad)
    }

    /// Evaluates Durrleman's butterfly no-arbitrage density `g(k)` (must be `>= 0`).
    #[inline]
    #[must_use]
    pub fn durrleman_g(&self, k: f64) -> f64 {
        let w = self.total_variance(k);
        if w <= 1e-12 {
            return -1.0;
        }
        let wp = self.first_derivative(k);
        let wpp = self.second_derivative(k);
        let term1 = 1.0 - (k * wp) / (2.0 * w);
        let term2 = 0.25 * wp * wp * (0.25 + 1.0 / w);
        term1 * term1 - term2 + 0.5 * wpp
    }

    /// Evaluates implied volatility `sqrt(w(k) / T)` at log-moneyness `k`.
    #[must_use]
    pub fn implied_vol(&self, k: f64, time_years: f64) -> f64 {
        let w = self.total_variance(k).max(0.0);
        libm::sqrt(w / time_years.max(1e-8))
    }

    /// Validates parameter bounds and Durrleman no-butterfly-arbitrage across `k in [-0.5, 0.5]`.
    ///
    /// # Errors
    /// Returns [`SviError::InvalidParameters`] or [`SviError::ArbitrageViolation`].
    pub fn validate(&self) -> Result<(), SviError> {
        if !self.a.is_finite()
            || !self.b.is_finite()
            || !self.rho.is_finite()
            || !self.m.is_finite()
            || !self.sigma.is_finite()
        {
            return Err(SviError::InvalidParameters("non-finite SVI parameter"));
        }
        if self.b < 0.0 {
            return Err(SviError::InvalidParameters("b must be >= 0"));
        }
        if self.rho.abs() >= 1.0 {
            return Err(SviError::InvalidParameters("|rho| must be < 1"));
        }
        if self.sigma <= 0.0 {
            return Err(SviError::InvalidParameters("sigma must be > 0"));
        }
        let min_w = self.a + self.b * self.sigma * libm::sqrt(1.0 - self.rho * self.rho);
        if min_w < 0.0 {
            return Err(SviError::InvalidParameters(
                "minimum total variance a + b*sigma*sqrt(1-rho^2) must be >= 0",
            ));
        }
        // Gatheral-Jacquier asymptotic Lee moment bound: b * (1 + |rho|) <= 4.0
        if self.b * (1.0 + self.rho.abs()) > 4.0 {
            return Err(SviError::ArbitrageViolation {
                k: 1.0,
                g: 4.0 - self.b * (1.0 + self.rho.abs()),
            });
        }
        for idx in -50..=50 {
            let k = f64::from(idx) * 0.01;
            let g = self.durrleman_g(k);
            if g < -1e-9 {
                return Err(SviError::ArbitrageViolation { k, g });
            }
        }
        Ok(())
    }
}

/// Calibrates raw Gatheral SVI parameters using the Zeliade Quasi-Explicit 2-stage
/// decomposition (exact weighted 3x3 linear least-squares for `(a, b, b*rho)` at each
/// `(m, sigma)` pair, refined over 2D `(m, sigma)` search) and enforces Durrleman
/// no-butterfly-arbitrage before returning.
///
/// # Errors
/// Returns [`SviError::InsufficientQuotes`] if fewer than 3 valid quotes exist, or
/// [`SviError::ArbitrageViolation`] if the calibrated smile exhibits negative butterfly density.
pub fn fit_svi_smile(quotes: &[SviQuote]) -> Result<SviParams, SviError> {
    let valid: Vec<SviQuote> = quotes
        .iter()
        .copied()
        .filter(|q| {
            q.log_moneyness.is_finite()
                && q.total_variance.is_finite()
                && q.total_variance > 0.0
                && q.weight.is_finite()
                && q.weight > 0.0
        })
        .collect();
    if valid.len() < 3 {
        return Err(SviError::InsufficientQuotes(valid.len()));
    }

    let mut best: Option<(f64, SviParams)> = None;

    // Stage 1: Coarse 2D grid over (m, sigma) with exact linear inner solve.
    for mi in -10..=10 {
        let m = f64::from(mi) * 0.025;
        for si in 1..=20 {
            let sigma = f64::from(si) * 0.02;
            if let Some(cand) = solve_linear_abc(&valid, m, sigma) {
                let loss = svi_loss(&cand, &valid);
                if best.is_none_or(|(bl, _)| loss < bl) {
                    best = Some((loss, cand));
                }
            }
        }
    }

    let (mut best_loss, mut best_params) = best.ok_or(SviError::InvalidParameters(
        "could not construct feasible initial SVI parameters",
    ))?;

    // Stage 2: Fine 2D refinement over (m, sigma) re-solving exact linear (a, b, rho).
    let mut step_m = 0.025;
    let mut step_s = 0.02;
    for _ in 0..40 {
        let mut improved = false;
        for dm in [-1.0, 0.0, 1.0] {
            for ds in [-1.0, 0.0, 1.0] {
                if dm == 0.0 && ds == 0.0 {
                    continue;
                }
                let m = (best_params.m + dm * step_m).clamp(-0.5, 0.5);
                let sigma = (best_params.sigma + ds * step_s).clamp(1e-3, 2.0);
                if let Some(cand) = solve_linear_abc(&valid, m, sigma) {
                    let loss = svi_loss(&cand, &valid);
                    if loss < best_loss {
                        best_loss = loss;
                        best_params = cand;
                        improved = true;
                    }
                }
            }
        }
        if !improved {
            step_m *= 0.5;
            step_s *= 0.5;
            if step_m < 1e-8 && step_s < 1e-8 {
                break;
            }
        }
    }

    best_params.validate()?;
    Ok(best_params)
}

/// Exact weighted 3x3 normal-equation solve for `w(k) = a + c*(k-m) + b*sqrt((k-m)^2 + sigma^2)`
/// where `rho = c / b`.
fn solve_linear_abc(quotes: &[SviQuote], m: f64, sigma: f64) -> Option<SviParams> {
    let mut ata = [[0.0f64; 3]; 3];
    let mut aty = [0.0f64; 3];

    for q in quotes {
        let km = q.log_moneyness - m;
        let rad = libm::sqrt(km * km + sigma * sigma);
        let row = [1.0, km, rad];
        let w = q.weight;
        for i in 0..3 {
            aty[i] += w * row[i] * q.total_variance;
            for j in 0..3 {
                ata[i][j] += w * row[i] * row[j];
            }
        }
    }
    // Tiny ridge regularization to avoid singularity on degenerate 3-point smiles.
    for (i, row) in ata.iter_mut().enumerate() {
        row[i] += 1e-12;
    }

    let [a, c, b] = solve_3x3(ata, aty)?;
    if !a.is_finite() || !b.is_finite() || !c.is_finite() || b < 0.0 {
        return None;
    }
    let rho = if b > 1e-12 {
        (c / b).clamp(-0.995, 0.995)
    } else {
        0.0
    };
    let min_w = a + b * sigma * libm::sqrt(1.0 - rho * rho);
    if min_w < 0.0 || b * (1.0 + rho.abs()) > 4.0 {
        return None;
    }
    Some(SviParams {
        a,
        b,
        rho,
        m,
        sigma,
    })
}

fn solve_3x3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for col in 0..3 {
        let mut pivot = col;
        let mut max_val = a[col][col].abs();
        for (r, row) in a.iter().enumerate().skip(col + 1) {
            if row[col].abs() > max_val {
                max_val = row[col].abs();
                pivot = r;
            }
        }
        if max_val < 1e-15 {
            return None;
        }
        if pivot != col {
            a.swap(col, pivot);
            b.swap(col, pivot);
        }
        let diag = a[col][col];
        for r in (col + 1)..3 {
            let factor = a[r][col] / diag;
            for c in col..3 {
                a[r][c] -= factor * a[col][c];
            }
            b[r] -= factor * b[col];
        }
    }
    let mut x = [0.0f64; 3];
    for i in (0..3).rev() {
        let mut sum = b[i];
        for j in (i + 1)..3 {
            sum -= a[i][j] * x[j];
        }
        x[i] = sum / a[i][i];
    }
    Some(x)
}

fn svi_loss(params: &SviParams, quotes: &[SviQuote]) -> f64 {
    let mut sse = 0.0;
    for q in quotes {
        let err = params.total_variance(q.log_moneyness) - q.total_variance;
        sse += q.weight * err * err;
    }
    let mut penalty = 0.0;
    for idx in -20..=20 {
        let k = f64::from(idx) * 0.025;
        let g = params.durrleman_g(k);
        if g < 0.0 {
            penalty += 100.0 * g * g;
        }
    }
    sse + penalty
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calibrates_clean_gatheral_svi_smile_with_zero_butterfly_arbitrage() {
        let truth = SviParams {
            a: 0.0020,
            b: 0.045,
            rho: -0.35,
            m: 0.01,
            sigma: 0.12,
        };
        truth.validate().expect("truth valid");

        let quotes: Vec<SviQuote> = (-8..=8)
            .map(|i| {
                let k = f64::from(i) * 0.025;
                SviQuote {
                    log_moneyness: k,
                    total_variance: truth.total_variance(k),
                    weight: 1.0 / (1.0 + k.abs()),
                }
            })
            .collect();

        let fitted = fit_svi_smile(&quotes).expect("clean fit");
        fitted.validate().expect("no butterfly arbitrage");
        for q in &quotes {
            let err = (fitted.total_variance(q.log_moneyness) - q.total_variance).abs();
            assert!(err < 1e-6, "k={} err={err}", q.log_moneyness);
        }
    }

    #[test]
    fn rejects_butterfly_arbitrage_parameters() {
        let bad = SviParams {
            a: 0.0001,
            b: 2.5,
            rho: -0.85,
            m: 0.0,
            sigma: 0.02,
        };
        let err = bad.validate().expect_err("must catch Durrleman arbitrage");
        assert!(matches!(err, SviError::ArbitrageViolation { .. }));
    }
}
