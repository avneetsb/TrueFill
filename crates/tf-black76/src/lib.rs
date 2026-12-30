#![forbid(unsafe_code)]
//! TrueFill Black-76 option pricing, analytical Greeks, hybrid Newton-Raphson + Brent
//! implied-volatility solver, Gatheral SVI arbitrage-free smile calibration, Dealer GEX,
//! and portable CPU reference batch pricer (`#![forbid(unsafe_code)]`, zero I/O).

use core::f64::consts::SQRT_2;

use faer as _;
use rayon::prelude::*;
use statrs as _;

/// Dealer Gamma Exposure (GEX) and zero-gamma flip interpolation.
pub mod gex;
/// Hybrid Newton-Raphson + bracketed Brent implied-volatility solver.
pub mod iv_solver;
/// Black-76 (`ACT/365F`) pricing and analytical first/second-order Greeks.
pub mod pricing;
/// Raw Gatheral SVI volatility smile calibration and Durrleman butterfly guard.
pub mod svi;

pub use gex::{ChainGexSummary, StrikeGexInput, StrikeGexPoint, compute_chain_gex};
pub use iv_solver::solve_iv_black76;
pub use pricing::{
    Black76Error, Black76Greeks, MIN_TIME_YEARS, SECONDS_PER_YEAR, black76_greeks, norm_pdf_f64,
};
pub use svi::{SviError, SviParams, SviQuote, fit_svi_smile};

/// Input contract for batched Black-76 option pricing (`32 B` GPU-coalesced stride).
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Black76Input {
    /// Forward / futures price `F`.
    pub forward: f32,
    /// Option strike `K`.
    pub strike: f32,
    /// Time to expiry in years `T`.
    pub time_years: f32,
    /// Risk-free discount rate `r`.
    pub rate: f32,
    /// Implied volatility `sigma`.
    pub sigma: f32,
    /// `1.0` for call (`CE`), `0.0` for put (`PE`).
    pub is_call: f32,
    /// Explicit zero padding keeping `32 B` stride for GPU coalescing.
    pub _pad0: f32,
    /// Explicit zero padding keeping `32 B` stride for GPU coalescing.
    pub _pad1: f32,
}

/// Output record for batched Black-76 option pricing (`8 B`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Black76Output {
    /// Theoretical option price.
    pub price: f32,
    /// Non-zero when `|d1| > 6.0` requests double-float / CPU `f64` verification.
    pub needs_cpu_f64: u32,
}

const _: () = {
    assert!(core::mem::size_of::<Black76Input>() == 32);
    assert!(core::mem::size_of::<Black76Output>() == 8);
};

/// Standard normal cumulative distribution function `N(x)` in full IEEE `f64`.
#[inline]
#[must_use]
pub fn norm_cdf_f64(x: f64) -> f64 {
    0.5 * libm::erfc(-x / SQRT_2)
}

/// Exact CPU `f64` Black-76 option price (`libm` pure Rust, zero platform drift).
#[inline]
#[must_use]
pub fn black76_price_f64(
    forward: f64,
    strike: f64,
    time_years: f64,
    rate: f64,
    sigma: f64,
    is_call: bool,
) -> f64 {
    let df = libm::exp(-rate * time_years);
    if time_years <= 0.0 || sigma <= 0.0 || forward <= 0.0 || strike <= 0.0 {
        let intrinsic = if is_call {
            (forward - strike).max(0.0)
        } else {
            (strike - forward).max(0.0)
        };
        return df * intrinsic;
    }
    let sqrt_t = libm::sqrt(time_years);
    let vol_sqrt_t = sigma * sqrt_t;
    let d1 = (libm::log(forward / strike) + 0.5 * sigma * sigma * time_years) / vol_sqrt_t;
    let d2 = d1 - vol_sqrt_t;
    if is_call {
        df * (forward * norm_cdf_f64(d1) - strike * norm_cdf_f64(d2))
    } else {
        df * (strike * norm_cdf_f64(-d2) - forward * norm_cdf_f64(-d1))
    }
}

/// Portable parallel CPU `f64` reference batch pricer (`CpuSimdBackend`).
pub fn price_batch_cpu_f64(inputs: &[Black76Input], out: &mut [Black76Output]) {
    out.par_iter_mut()
        .zip(inputs.par_iter())
        .for_each(|(dst, inp)| {
            let p = black76_price_f64(
                f64::from(inp.forward),
                f64::from(inp.strike),
                f64::from(inp.time_years),
                f64::from(inp.rate),
                f64::from(inp.sigma),
                inp.is_call >= 0.5,
            );
            dst.price = p as f32;
            dst.needs_cpu_f64 = 0;
        });
}

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-black76"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn put_call_parity_holds() {
        let f = 24_500.0;
        let k = 24_700.0;
        let t = 0.08;
        let r = 0.065;
        let sig = 0.16;
        let c = black76_price_f64(f, k, t, r, sig, true);
        let p = black76_price_f64(f, k, t, r, sig, false);
        let rhs = libm::exp(-r * t) * (f - k);
        assert!(((c - p) - rhs).abs() < 1e-9);
        assert_eq!(crate_name(), "tf-black76");
    }
}
