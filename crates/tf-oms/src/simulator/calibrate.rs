//! Weekly bounded Huber-loss L5 simulator calibrator (`tf-p2-f1-t6`):
//! - Requires `>= 50` live fills (`MIN_CALIBRATION_FILLS`)
//! - Caps parameter step change strictly at `<= 25%` per refit
//! - Emits status `PENDING_REVIEW` with canonical BLAKE3 parameter digest.

use serde::{Deserialize, Serialize};

use crate::simulator::book_walk::BookWalkParams;

/// Minimum live fill sample count required before emitting a calibration update.
pub const MIN_CALIBRATION_FILLS: usize = 50;
/// Maximum allowed relative step change per weekly refit (`25%`).
pub const MAX_STEP_CHANGE_RATIO: f64 = 0.25;

/// Single live-vs-simulated implementation shortfall observation (in bps).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlippageSample {
    /// Observed live slippage (bps).
    pub live_slippage_bps: f64,
    /// Simulated slippage produced by current parameters (bps).
    pub sim_slippage_bps: f64,
}

/// Output proposal emitted for operator approval (`status = "PENDING_REVIEW"`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalibrationProposal {
    /// Proposed bounded parameters.
    pub proposed_params: BookWalkParams,
    /// Number of live fills analyzed.
    pub sample_fills: usize,
    /// Huber-smoothed signed error before adjustment (bps).
    pub huber_error_bps: f64,
    /// Always `"PENDING_REVIEW"` (never auto-promotes without approval).
    pub status: String,
    /// Canonical JSON snapshot hash (`blake3`).
    pub params_blake3_hex: String,
}

/// Errors returned by [`calibrate_weekly_huber`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CalibrationError {
    /// Fewer than `50` fills available for calibration.
    #[error("insufficient fill samples: got {got}, require >= {MIN_CALIBRATION_FILLS}")]
    InsufficientSamples {
        /// Observed sample count.
        got: usize,
    },
}

fn huber_grad(residual: f64, delta: f64) -> f64 {
    if residual.abs() <= delta {
        residual
    } else {
        delta * residual.signum()
    }
}

fn clamp_step_25pct(current: f64, raw_next: f64, min_bound: f64, max_bound: f64) -> f64 {
    let lo = current * (1.0 - MAX_STEP_CHANGE_RATIO);
    let hi = current * (1.0 + MAX_STEP_CHANGE_RATIO);
    raw_next.clamp(lo, hi).clamp(min_bound, max_bound)
}

/// Fit bounded weekly L5 slippage parameters via Huber gradient step (`<= 25%` change cap).
pub fn calibrate_weekly_huber(
    current: BookWalkParams,
    samples: &[SlippageSample],
) -> Result<CalibrationProposal, CalibrationError> {
    if samples.len() < MIN_CALIBRATION_FILLS {
        return Err(CalibrationError::InsufficientSamples { got: samples.len() });
    }

    let delta = 10.0;
    let mean_grad: f64 = samples
        .iter()
        .map(|s| huber_grad(s.live_slippage_bps - s.sim_slippage_bps, delta))
        .sum::<f64>()
        / (samples.len() as f64);

    // Positive mean_grad means live slippage was worse than sim -> tighten alpha_liq & raise base_bps.
    let proposed = BookWalkParams {
        alpha_liq: clamp_step_25pct(
            current.alpha_liq,
            current.alpha_liq * (1.0 - mean_grad * 0.015),
            0.10,
            1.0,
        ),
        overflow_base_bps: clamp_step_25pct(
            current.overflow_base_bps,
            current.overflow_base_bps + mean_grad * 0.5,
            1.0,
            100.0,
        ),
        overflow_k: clamp_step_25pct(
            current.overflow_k,
            current.overflow_k + mean_grad * 0.5,
            1.0,
            200.0,
        ),
        overflow_gamma: current.overflow_gamma,
        max_overflow_slippage_bps: current.max_overflow_slippage_bps,
    };

    let json = serde_json::to_string(&proposed).unwrap_or_default();
    let hash = blake3::hash(json.as_bytes()).to_hex().to_string();

    Ok(CalibrationProposal {
        proposed_params: proposed,
        sample_fills: samples.len(),
        huber_error_bps: mean_grad,
        status: "PENDING_REVIEW".to_string(),
        params_blake3_hex: hash,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_min_50_fills_and_25pct_step_cap() {
        let base = BookWalkParams::default();
        assert!(calibrate_weekly_huber(base, &[]).is_err());

        // Extreme outlier residuals must still clamp within <= 25% step change!
        let samples = vec![
            SlippageSample {
                live_slippage_bps: 250.0,
                sim_slippage_bps: 5.0,
            };
            60
        ];
        let prop = calibrate_weekly_huber(base, &samples).expect("cal");
        assert_eq!(prop.status, "PENDING_REVIEW");
        assert!(prop.proposed_params.alpha_liq >= base.alpha_liq * 0.75 - 1e-9);
        assert!(prop.proposed_params.overflow_base_bps <= base.overflow_base_bps * 1.25 + 1e-9);
        assert_eq!(prop.params_blake3_hex.len(), 64);
    }
}
