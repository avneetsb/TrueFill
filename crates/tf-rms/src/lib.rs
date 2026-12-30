#![forbid(unsafe_code)]
//! TrueFill C03 pure deterministic Indian RMS, streaming `.spn` 16-scenario SPAN margin,
//! SEBI 50:50 collateral, 4-snapshot peak margin, `7 × 3` Black-76 stress matrix,
//! 5-level `< 20 µs` hard risk gate, and float-free `i128 -> Paise` statutory charges (`ARCH-09`).

/// Exact float-free `i128 -> Paise(i64)` statutory Indian charges (`tf-p2-f2-t6`, `ARCH-09`).
pub mod charges;
/// SEBI 50:50 cash:collateral rule & dual-truth margin reconciliation (`tf-p2-f2-t4`).
pub mod collateral;
/// Deterministic Top-20 regime-conditioned conviction scorer (`tf-p2-f13-t6`).
pub mod conviction_scorer;
/// Intraday escalation hysteresis FSM (`75%/68%` Warn, `90%` Block, `98%` AutoFlatten, `tf-p2-f2-t5`).
pub mod escalation;
/// 5-level `< 20 µs` hard pre-trade risk gate (`tf-p2-f2-t5`).
pub mod gate;
/// Regulatory delivery ramp, ITM expiry STT trap, MWPL ban, and fat-finger collar (`tf-p2-f2-t5`).
pub mod guards;
/// SEBI 4-snapshot intraday peak-margin simulator (`<= 85%` cap, `50/100/500 bps`, `tf-p2-f2-t4`).
pub mod peak_margin;
/// `08:45 IST` pre-market per-broker live funds & fail-closed risk-plan engine (`tf-p2-f13-t2`, `RACE-25`).
pub mod premarket_risk;
/// Exact SEBI + broker intraday short-margin engine (`EQ`, `F&O`, `MCX`, `tf-p2-f13-t4`).
pub mod short_margin;
/// Streaming `.spn` parser, 3-broker fallback calibration, 16-scenario calculator & hedge-close guard.
pub mod span;
/// `7 × 3` Spot × IV Black-76 portfolio stress matrix (`tf-p2-f2-t5`).
pub mod stress;

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-rms"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-rms");
    }
}
