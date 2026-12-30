//! `10_000`-case `proptest` verification for Black-76 put-call parity (`<= 1 tick = ₹0.05`),
//! IV round-trip accuracy (`<= 1e-6`), zero `NaN`/`Inf` Greeks, and SVI Durrleman arbitrage guard
//! (`tf-p1-f4-t5`).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use proptest::prelude::*;
use tf_black76::{
    SECONDS_PER_YEAR, SviError, SviParams, black76_greeks, black76_price_f64, solve_iv_black76,
};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10_000))]

    #[test]
    fn black76_put_call_parity_greeks_and_iv_roundtrip_10k(
        forward in 50.0_f64..=100_000.0_f64,
        moneyness in 0.6_f64..=1.5_f64,
        time_years in (1.0_f64 / 365.0_f64)..=1.0_f64,
        rate in 0.0_f64..=0.12_f64,
        sigma in 0.05_f64..=1.50_f64,
    ) {
        let strike = forward * moneyness;
        let dt_sec = time_years * SECONDS_PER_YEAR;
        let df = libm::exp(-rate * time_years);

        let call = black76_greeks(forward, strike, dt_sec, rate, sigma, true)
            .expect("valid call greeks");
        let put = black76_greeks(forward, strike, dt_sec, rate, sigma, false)
            .expect("valid put greeks");

        // Zero NaN or Inf outputs across price and all analytical Greeks.
        for val in [
            call.price, call.delta, call.gamma, call.vega, call.theta_per_day, call.vanna, call.charm_per_day,
            put.price, put.delta, put.gamma, put.vega, put.theta_per_day, put.vanna, put.charm_per_day,
        ] {
            prop_assert!(val.is_finite(), "non-finite greek or price output");
        }

        // Put-call parity holds well within 1 tick (₹0.05 = 500 1e-4).
        let parity_err = ((call.price - put.price) - df * (forward - strike)).abs();
        prop_assert!(
            parity_err <= 0.05,
            "put-call parity error {parity_err} exceeded ₹0.05"
        );

        // Delta parity: Delta_C - Delta_P == D.
        prop_assert!(((call.delta - put.delta) - df).abs() <= 1e-9);

        // Round-trip IV recovery <= 1e-6 whenever option has non-trivial time value and vega.
        let call_intr = df * (forward - strike).max(0.0);
        if call.price > call_intr + 1e-3 && call.vega > 1e-2 {
            let solved = solve_iv_black76(call.price, forward, strike, dt_sec, rate, true)
                .expect("call IV converges");
            prop_assert!(
                (solved - sigma).abs() <= 1e-6,
                "call IV round-trip err {} > 1e-6 (sigma={sigma}, solved={solved})",
                (solved - sigma).abs()
            );
        }

        let put_intr = df * (strike - forward).max(0.0);
        if put.price > put_intr + 1e-3 && put.vega > 1e-2 {
            let solved = solve_iv_black76(put.price, forward, strike, dt_sec, rate, false)
                .expect("put IV converges");
            prop_assert!(
                (solved - sigma).abs() <= 1e-6,
                "put IV round-trip err {} > 1e-6 (sigma={sigma}, solved={solved})",
                (solved - sigma).abs()
            );
        }

        // Reference price matches black76_price_f64 identically.
        let ref_c = black76_price_f64(forward, strike, time_years, rate, sigma, true);
        prop_assert!((call.price - ref_c).abs() <= 1e-9);
    }
}

#[test]
fn svi_durrleman_guard_accepts_arbitrage_free_and_rejects_butterfly_violation() {
    let healthy = SviParams {
        a: 0.00038,
        b: 0.012,
        rho: -0.35,
        m: 0.005,
        sigma: 0.04,
    };
    assert!(healthy.validate().is_ok());

    // Extreme negative butterfly density (sharp cusp with tiny sigma and steep wing).
    let broken = SviParams {
        a: 0.00001,
        b: 1.8,
        rho: 0.98,
        m: 0.0,
        sigma: 0.001,
    };
    assert!(matches!(
        broken.validate(),
        Err(SviError::ArbitrageViolation { .. })
    ));
}
