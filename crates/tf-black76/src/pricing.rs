//! Black-76 (`ACT/365F`) option pricing and analytical Greeks (`delta`, `gamma`, `vega`,
//! `theta_per_day`, `vanna`, `charm_per_day`).

use core::f64::consts::PI;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{black76_price_f64, norm_cdf_f64};

/// Exact `ACT/365F` seconds per calendar year (`365 * 86_400`).
pub const SECONDS_PER_YEAR: f64 = 31_536_000.0;

/// Minimum clamped time to expiry in years so expiry-day ticks remain finite.
pub const MIN_TIME_YEARS: f64 = 1e-8;

/// Typed error returned by Black-76 pricing and IV inversion routines.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum Black76Error {
    /// Forward/futures price must be finite and strictly positive.
    #[error("forward price must be finite and > 0, got {0}")]
    NonPositiveForward(f64),
    /// Strike price must be finite and strictly positive.
    #[error("strike price must be finite and > 0, got {0}")]
    NonPositiveStrike(f64),
    /// Risk-free rate must be finite.
    #[error("risk-free rate must be finite, got {0}")]
    NonFiniteRate(f64),
    /// Implied volatility must be finite and non-negative (or positive where required).
    #[error("volatility must be finite and >= 0, got {0}")]
    NegativeVolatility(f64),
    /// Time to expiry in seconds must be finite and non-negative.
    #[error("time to expiry (seconds) must be finite and >= 0, got {0}")]
    InvalidTime(f64),
    /// Observed option market price violates no-arbitrage discounted intrinsic or upper bounds.
    #[error("market price {price} violates Black-76 bounds [{lower}, {upper})")]
    IntrinsicViolation {
        /// Observed option price.
        price: f64,
        /// Discounted intrinsic lower bound.
        lower: f64,
        /// Discounted theoretical upper bound.
        upper: f64,
    },
    /// Hybrid Newton-Raphson + Brent solver failed to converge within iteration budget.
    #[error("implied volatility solver did not converge within iteration budget")]
    NonConvergent,
}

/// Complete analytical Black-76 option price and first/second-order Greeks.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Black76Greeks {
    /// Discounted theoretical option price.
    pub price: f64,
    /// First derivative `dV / dF`.
    pub delta: f64,
    /// Second derivative `d^2V / dF^2`.
    pub gamma: f64,
    /// Volatility sensitivity `dV / d(sigma)` (per `1.00` = `100%` vol move; divide by 100 for 1% point).
    pub vega: f64,
    /// Calendar time decay `dV / dt` scaled per calendar day (`1 / 365`).
    pub theta_per_day: f64,
    /// Cross-sensitivity `d(delta) / d(sigma) = d(vega) / dF`.
    pub vanna: f64,
    /// Delta decay `-d(delta) / dT` scaled per calendar day (`1 / 365`).
    pub charm_per_day: f64,
}

/// Standard normal probability density function `phi(x)`.
#[inline]
#[must_use]
pub fn norm_pdf_f64(x: f64) -> f64 {
    libm::exp(-0.5 * x * x) / libm::sqrt(2.0 * PI)
}

/// Converts seconds-to-expiry into clamped `ACT/365F` years (`>= 1e-8`).
#[inline]
pub fn time_years_from_sec(dt_sec: f64) -> Result<f64, Black76Error> {
    if !dt_sec.is_finite() || dt_sec < 0.0 {
        return Err(Black76Error::InvalidTime(dt_sec));
    }
    Ok((dt_sec / SECONDS_PER_YEAR).max(MIN_TIME_YEARS))
}

/// Computes exact Black-76 option price and analytical Greeks (`ACT/365F`).
///
/// # Errors
/// Returns [`Black76Error`] on non-positive/non-finite inputs. Never propagates `NaN`.
pub fn black76_greeks(
    forward: f64,
    strike: f64,
    dt_sec: f64,
    rate: f64,
    sigma: f64,
    is_call: bool,
) -> Result<Black76Greeks, Black76Error> {
    if !forward.is_finite() || forward <= 0.0 {
        return Err(Black76Error::NonPositiveForward(forward));
    }
    if !strike.is_finite() || strike <= 0.0 {
        return Err(Black76Error::NonPositiveStrike(strike));
    }
    if !rate.is_finite() {
        return Err(Black76Error::NonFiniteRate(rate));
    }
    if !sigma.is_finite() || sigma < 0.0 {
        return Err(Black76Error::NegativeVolatility(sigma));
    }

    let t = time_years_from_sec(dt_sec)?;
    let df = libm::exp(-rate * t);

    if sigma <= 1e-12 {
        let intrinsic = if is_call {
            (forward - strike).max(0.0)
        } else {
            (strike - forward).max(0.0)
        };
        let price = df * intrinsic;
        let delta = if is_call {
            if forward > strike { df } else { 0.0 }
        } else if forward < strike {
            -df
        } else {
            0.0
        };
        return Ok(Black76Greeks {
            price,
            delta,
            gamma: 0.0,
            vega: 0.0,
            theta_per_day: (rate * price) / 365.0,
            vanna: 0.0,
            charm_per_day: 0.0,
        });
    }

    let sqrt_t = libm::sqrt(t);
    let vol_sqrt_t = sigma * sqrt_t;
    let d1 = (libm::log(forward / strike) + 0.5 * sigma * sigma * t) / vol_sqrt_t;
    let d2 = d1 - vol_sqrt_t;

    let pdf_d1 = norm_pdf_f64(d1);
    let nd1 = norm_cdf_f64(d1);
    let nd2 = norm_cdf_f64(d2);

    let price = black76_price_f64(forward, strike, t, rate, sigma, is_call);
    let delta = if is_call { df * nd1 } else { df * (nd1 - 1.0) };
    let gamma = (df * pdf_d1) / (forward * vol_sqrt_t);
    let vega = df * forward * pdf_d1 * sqrt_t;

    let theta_annual = if is_call {
        -((df * forward * pdf_d1 * sigma) / (2.0 * sqrt_t))
            + rate * df * (forward * nd1 - strike * nd2)
    } else {
        -((df * forward * pdf_d1 * sigma) / (2.0 * sqrt_t))
            + rate * df * (strike * (1.0 - nd2) - forward * (1.0 - nd1))
    };
    let vanna = -df * pdf_d1 * (d2 / sigma);
    let dd1_dt =
        -(libm::log(forward / strike)) / (2.0 * sigma * t * sqrt_t) + sigma / (4.0 * sqrt_t);
    let ddelta_dt = if is_call {
        -rate * df * nd1 + df * pdf_d1 * dd1_dt
    } else {
        -rate * df * (nd1 - 1.0) + df * pdf_d1 * dd1_dt
    };

    Ok(Black76Greeks {
        price,
        delta,
        gamma,
        vega,
        theta_per_day: theta_annual / 365.0,
        vanna,
        charm_per_day: -ddelta_dt / 365.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn analytical_greeks_match_finite_differences_and_expiry_tick_is_finite() {
        let f = 24_500.0;
        let k = 24_600.0;
        let dt_sec = 7.0 * 86_400.0;
        let r = 0.068;
        let sig = 0.165;

        let g_call = black76_greeks(f, k, dt_sec, r, sig, true).expect("call greeks");
        let g_put = black76_greeks(f, k, dt_sec, r, sig, false).expect("put greeks");

        let df = libm::exp(-r * (dt_sec / SECONDS_PER_YEAR));
        assert!(((g_call.price - g_put.price) - df * (f - k)).abs() < 1e-9);
        assert!(((g_call.delta - g_put.delta) - df).abs() < 1e-12);
        assert!((g_call.gamma - g_put.gamma).abs() < 1e-12);
        assert!((g_call.vega - g_put.vega).abs() < 1e-12);

        // Finite difference verification for delta, gamma, and vega
        let eps_f = 0.5;
        let up_f = black76_greeks(f + eps_f, k, dt_sec, r, sig, true).expect("up");
        let dn_f = black76_greeks(f - eps_f, k, dt_sec, r, sig, true).expect("dn");
        let fd_delta = (up_f.price - dn_f.price) / (2.0 * eps_f);
        let fd_gamma = (up_f.delta - dn_f.delta) / (2.0 * eps_f);
        assert!((g_call.delta - fd_delta).abs() < 1e-6);
        assert!((g_call.gamma - fd_gamma).abs() < 1e-8);

        let eps_v = 1e-4;
        let up_v = black76_greeks(f, k, dt_sec, r, sig + eps_v, true).expect("up_v");
        let dn_v = black76_greeks(f, k, dt_sec, r, sig - eps_v, true).expect("dn_v");
        let fd_vega = (up_v.price - dn_v.price) / (2.0 * eps_v);
        assert!((g_call.vega - fd_vega).abs() < 1e-4);

        // Expiry-day 15:29 IST (60 s left) and 0 s left must remain finite (no NaN/Inf)
        for sec in [60.0, 0.0] {
            let exp_g = black76_greeks(f, f, sec, r, sig, true).expect("expiry tick");
            assert!(exp_g.price.is_finite());
            assert!(exp_g.delta.is_finite());
            assert!(exp_g.gamma.is_finite());
            assert!(exp_g.vega.is_finite());
            assert!(exp_g.theta_per_day.is_finite());
            assert!(exp_g.vanna.is_finite());
            assert!(exp_g.charm_per_day.is_finite());
        }
    }

    #[test]
    fn rejects_invalid_inputs_without_nan() {
        assert!(matches!(
            black76_greeks(0.0, 100.0, 86_400.0, 0.068, 0.2, true),
            Err(Black76Error::NonPositiveForward(_))
        ));
        assert!(matches!(
            black76_greeks(100.0, -5.0, 86_400.0, 0.068, 0.2, true),
            Err(Black76Error::NonPositiveStrike(_))
        ));
        assert!(matches!(
            black76_greeks(100.0, 100.0, -1.0, 0.068, 0.2, true),
            Err(Black76Error::InvalidTime(_))
        ));
        assert!(matches!(
            black76_greeks(100.0, 100.0, 86_400.0, 0.068, -0.1, true),
            Err(Black76Error::NegativeVolatility(_))
        ));
    }

    proptest! {
        #[test]
        fn put_call_parity_proptest(
            f in 500.0f64..100_000.0,
            moneyness in 0.7f64..1.3,
            days in 0.01f64..365.0,
            r in 0.0f64..0.15,
            sigma in 0.02f64..2.0,
        ) {
            let k = f * moneyness;
            let dt_sec = days * 86_400.0;
            let c = black76_greeks(f, k, dt_sec, r, sigma, true).expect("call");
            let p = black76_greeks(f, k, dt_sec, r, sigma, false).expect("put");
            let df = libm::exp(-r * (dt_sec / SECONDS_PER_YEAR));
            prop_assert!(((c.price - p.price) - df * (f - k)).abs() < 1e-6 * f.max(1.0));
            prop_assert!(c.delta >= 0.0 && c.delta <= df + 1e-12);
            prop_assert!(p.delta <= 0.0 && p.delta >= -df - 1e-12);
            prop_assert!(c.gamma >= 0.0);
            prop_assert!(c.vega >= 0.0);
        }
    }
}
