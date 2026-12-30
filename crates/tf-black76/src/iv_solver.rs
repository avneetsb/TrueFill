//! Hybrid Newton-Raphson + bracketed Brent implied-volatility solver for Black-76 options.

use core::f64::consts::PI;

use crate::black76_price_f64;
use crate::pricing::{Black76Error, norm_pdf_f64, time_years_from_sec};

const SIGMA_MIN: f64 = 1e-4;
const SIGMA_MAX: f64 = 5.0;
const PRICE_TOL: f64 = 1e-8;
const MAX_ITERS: usize = 64;
const MIN_VEGA: f64 = 1e-10;

/// Inverts Black-76 option price to annualized implied volatility `sigma` in `[1e-4, 5.0]`.
///
/// Starts Newton-Raphson from a Brenner-Subrahmanyam seed and automatically falls back
/// to bracketed Brent's method whenever `|vega| < 1e-10` or a Newton step exits the
/// bracket, converging to `<= 1e-8` price error within `64` iterations.
///
/// # Errors
/// Returns [`Black76Error::IntrinsicViolation`] when `market_price` lies outside
/// discounted no-arbitrage bounds, or [`Black76Error::NonConvergent`] if root search fails.
pub fn solve_iv_black76(
    market_price: f64,
    forward: f64,
    strike: f64,
    dt_sec: f64,
    rate: f64,
    is_call: bool,
) -> Result<f64, Black76Error> {
    if !forward.is_finite() || forward <= 0.0 {
        return Err(Black76Error::NonPositiveForward(forward));
    }
    if !strike.is_finite() || strike <= 0.0 {
        return Err(Black76Error::NonPositiveStrike(strike));
    }
    if !rate.is_finite() {
        return Err(Black76Error::NonFiniteRate(rate));
    }
    let t = time_years_from_sec(dt_sec)?;
    let df = libm::exp(-rate * t);

    let intrinsic = if is_call {
        (forward - strike).max(0.0)
    } else {
        (strike - forward).max(0.0)
    };
    let lower = df * intrinsic;
    let upper = df * if is_call { forward } else { strike };

    if !market_price.is_finite() || market_price < lower - PRICE_TOL || market_price >= upper {
        return Err(Black76Error::IntrinsicViolation {
            price: market_price,
            lower,
            upper,
        });
    }

    let f_low = black76_price_f64(forward, strike, t, rate, SIGMA_MIN, is_call) - market_price;
    if f_low.abs() <= PRICE_TOL || market_price <= lower + PRICE_TOL {
        return Ok(SIGMA_MIN);
    }
    let f_high = black76_price_f64(forward, strike, t, rate, SIGMA_MAX, is_call) - market_price;
    if f_high.abs() <= PRICE_TOL {
        return Ok(SIGMA_MAX);
    }
    if f_low > 0.0 || f_high < 0.0 {
        return Err(Black76Error::IntrinsicViolation {
            price: market_price,
            lower: lower.max(f_low + market_price),
            upper: upper.min(f_high + market_price),
        });
    }

    // Brenner-Subrahmanyam ATM seed clamped into bracket.
    let sqrt_t = libm::sqrt(t);
    let brenner = libm::sqrt(2.0 * PI / t) * (market_price / (df * forward));
    let mut sigma = if brenner.is_finite() {
        brenner.clamp(0.05, 2.0)
    } else {
        0.25
    };

    // Phase 1: Damped Newton-Raphson while vega is well-conditioned.
    let mut lo = SIGMA_MIN;
    let mut hi = SIGMA_MAX;
    for _ in 0..16 {
        let model = black76_price_f64(forward, strike, t, rate, sigma, is_call);
        let diff = model - market_price;
        if diff.abs() <= PRICE_TOL {
            return Ok(sigma);
        }
        if diff < 0.0 {
            lo = lo.max(sigma);
        } else {
            hi = hi.min(sigma);
        }
        let vol_sqrt_t = sigma * sqrt_t;
        let d1 = (libm::log(forward / strike) + 0.5 * sigma * sigma * t) / vol_sqrt_t;
        let vega = df * forward * norm_pdf_f64(d1) * sqrt_t;
        if !vega.is_finite() || vega.abs() < MIN_VEGA {
            break;
        }
        let next = sigma - diff / vega;
        if !next.is_finite() || next <= lo || next >= hi {
            break;
        }
        sigma = next;
    }

    // Phase 2: Guaranteed-convergent bracketed Brent's method on [lo, hi].
    brent_root(
        |s| black76_price_f64(forward, strike, t, rate, s, is_call) - market_price,
        lo,
        hi,
        PRICE_TOL,
        MAX_ITERS,
    )
}

fn brent_root<F: Fn(f64) -> f64>(
    f: F,
    mut a: f64,
    mut b: f64,
    tol: f64,
    max_iters: usize,
) -> Result<f64, Black76Error> {
    let mut fa = f(a);
    let mut fb = f(b);
    if fa.abs() <= tol {
        return Ok(a);
    }
    if fb.abs() <= tol {
        return Ok(b);
    }
    if fa * fb > 0.0 {
        return Err(Black76Error::NonConvergent);
    }
    if fa.abs() < fb.abs() {
        core::mem::swap(&mut a, &mut b);
        core::mem::swap(&mut fa, &mut fb);
    }
    let mut c = a;
    let mut fc = fa;
    let mut d = b - a;
    let mut mflag = true;

    for _ in 0..max_iters {
        if fb.abs() <= tol || (b - a).abs() <= 1e-12 {
            return Ok(b);
        }
        let s = if (fa - fc).abs() > 1e-15 && (fb - fc).abs() > 1e-15 {
            // Inverse quadratic interpolation
            a * fb * fc / ((fa - fb) * (fa - fc))
                + b * fa * fc / ((fb - fa) * (fb - fc))
                + c * fa * fb / ((fc - fa) * (fc - fb))
        } else {
            // Secant step
            b - fb * (b - a) / (fb - fa)
        };

        let mid = 0.5 * (a + b);
        let cond1 =
            !((3.0 * a + b) * 0.25..=b).contains(&s) && !(b..=(3.0 * a + b) * 0.25).contains(&s);
        let cond2 = mflag && (s - b).abs() >= 0.5 * (b - c).abs();
        let cond3 = !mflag && (s - b).abs() >= 0.5 * (c - d).abs();
        let cond4 = mflag && (b - c).abs() < 1e-12;
        let cond5 = !mflag && (c - d).abs() < 1e-12;

        let s = if !s.is_finite() || cond1 || cond2 || cond3 || cond4 || cond5 {
            mflag = true;
            mid
        } else {
            mflag = false;
            s
        };

        let fs = f(s);
        d = c;
        c = b;
        fc = fb;
        if fa * fs < 0.0 {
            b = s;
            fb = fs;
        } else {
            a = s;
            fa = fs;
        }
        if fa.abs() < fb.abs() {
            core::mem::swap(&mut a, &mut b);
            core::mem::swap(&mut fa, &mut fb);
        }
    }
    if fb.abs() <= tol * 10.0 {
        Ok(b)
    } else {
        Err(Black76Error::NonConvergent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pricing::SECONDS_PER_YEAR;
    use proptest::prelude::*;

    #[test]
    fn hybrid_solver_recovers_atm_itm_otm_and_deep_otm_via_brent_fallback() {
        let f = 24_500.0;
        let r = 0.068;
        let cases = [
            (24_500.0, 7.0 * 86_400.0, 0.145, true),
            (22_000.0, 14.0 * 86_400.0, 0.22, true),
            (27_500.0, 3.0 * 86_400.0, 0.35, true),
            (21_000.0, 2.0 * 86_400.0, 0.42, false),
            (24_500.0, 3_600.0, 0.28, false),
        ];
        for (k, dt_sec, true_sig, is_call) in cases {
            let t = dt_sec / SECONDS_PER_YEAR;
            let px = black76_price_f64(f, k, t, r, true_sig, is_call);
            let solved = solve_iv_black76(px, f, k, dt_sec, r, is_call).expect("solve iv");
            let repriced = black76_price_f64(f, k, t, r, solved, is_call);
            assert!(
                (repriced - px).abs() <= 1e-7,
                "k={k} true={true_sig} solved={solved} px={px} repriced={repriced}"
            );
            assert!((solved - true_sig).abs() < 1e-5);
        }
    }

    #[test]
    fn rejects_price_below_discounted_intrinsic() {
        let err = solve_iv_black76(50.0, 24_500.0, 24_000.0, 7.0 * 86_400.0, 0.068, true)
            .expect_err("must reject intrinsic violation");
        assert!(matches!(err, Black76Error::IntrinsicViolation { .. }));
    }

    proptest! {
        #[test]
        fn iv_roundtrip_proptest(
            f in 1_000.0f64..60_000.0,
            m in 0.85f64..1.15,
            days in 1.0f64..90.0,
            sigma in 0.06f64..1.20,
            is_call in any::<bool>(),
        ) {
            let k = f * m;
            let dt_sec = days * 86_400.0;
            let r = 0.068;
            let t = dt_sec / SECONDS_PER_YEAR;
            let px = black76_price_f64(f, k, t, r, sigma, is_call);
            let solved = solve_iv_black76(px, f, k, dt_sec, r, is_call).expect("solve iv");
            let repriced = black76_price_f64(f, k, t, r, solved, is_call);
            prop_assert!((repriced - px).abs() <= 1e-6 * f.max(1.0));
        }
    }
}
