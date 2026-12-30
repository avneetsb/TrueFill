#![forbid(unsafe_code)]
//! TrueFill C06 strictly causal dual-horizon market regime engine (`6` Macro + `4` Intraday),
//! zero-allocation Adams-MacKay BOCPD shock detector, NIG Bayesian affinity matrix, and
//! correlation-capped volatility-targeted portfolio allocator (`ARCH-01` pure deterministic).

use ndarray as _;
use tf_core as _;
use thiserror::Error;

/// NIG Bayesian `(Strategy x ML x Regime)` affinity matrix & `UnderservedRegimeReport` (`tf-p4-f3-t4`).
pub mod affinity;
/// Ledoit-Wolf correlation-capped (`<= 0.65`) vol-targeted (`12%`) portfolio allocator (`tf-p4-f3-t5`).
pub mod allocator;
/// Zero-allocation Adams-MacKay NIG BOCPD (`R_max = 250`) shock bypass (`tf-p4-f3-t3`).
pub mod bocpd;
/// Forward-only Multivariate Student-t (`df = 5`) log-space HMM filter (`tf-p4-f3-t2`).
pub mod hmm_forward;
/// `0.70/0.45` hysteresis deadband (`PRE-C06-05`), dwell timers, and asymmetric shock bypass (`tf-p4-f3-t2`).
pub mod hysteresis;
/// Canonical `6` Macro + `4` Intraday regime taxonomy & C05 `[32..40]` slot mapping (`tf-p4-f3-t2`).
pub mod taxonomy;

/// Typed errors emitted by C06 regime filtering, BOCPD, affinity, or portfolio allocation.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum RegimeError {
    /// Transition matrix or covariance matrix failed `PRE-C06-03` stochasticity / PD checks.
    #[error("PRE-C06-03 invalid HMM parameter: {0}")]
    InvalidModel(&'static str),
    /// Hysteresis deadband violated `PRE-C06-05` (`enter_prob - exit_prob >= 0.15`).
    #[error("PRE-C06-05 invalid hysteresis deadband: {0}")]
    InvalidHysteresis(&'static str),
    /// Dimension mismatch in feature/covariance matrix inputs.
    #[error("dimension mismatch: {0}")]
    DimensionMismatch(String),
}

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-regime"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-regime");
    }
}
