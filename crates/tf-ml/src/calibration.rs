//! C05 canonical `64`-feature state vector builder, out-of-fold Isotonic/Platt probability
//! calibration (`PRE-C05-04`), fractional-Kelly sizing, quantile `MAE/MFE` initial stops,
//! adaptive trailing stop tightening (`tighten_t <= 0.65`), and 3-way `ExecStyle` selector
//! (`tf-p4-f1-t4`, `#![forbid(unsafe_code)]`, `ARCH-01` pure).

use serde::{Deserialize, Serialize};
use tf_core::Price;

use crate::{MlError, STATE_DIM};

/// Trade direction locked by base C04 strategy signal (ML may never flip this).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Side {
    /// Long / buy entry.
    Buy,
    /// Short / sell entry.
    Sell,
}

/// Minimum validation samples required for Isotonic calibration (`n_val >= 1_000`); below uses Platt.
pub const ISOTONIC_MIN_VAL_SAMPLES: usize = 1_000;
/// Fractional Kelly scale factor (`0.25`).
pub const FRACTIONAL_KELLY_SCALE: f64 = 0.25;
/// Maximum adaptive trailing stop tightening factor (`0.65`).
pub const MAX_TRAIL_TIGHTEN_FACTOR: f64 = 0.65;

/// Order execution style selected by C05 entry-timing policy (`FR-C05-04`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExecStyle {
    /// Post passively at top of book (`best_bid` / `best_ask`).
    PassiveTouch,
    /// Step in one tick inside the spread.
    StepInLimit,
    /// Cross spread aggressively within SEBI MPP collar.
    AggressiveCross,
}

/// Raw typed ML decision emitted BEFORE `apply_safety_clamp` (`C05 §6.2`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MlDecision {
    /// Calibrated probability of net-positive trade outcome in `[0.0, 1.0]`.
    pub calibrated_prob: f64,
    /// Fractional-Kelly sizing multiplier before C03/C16 clamp (in `[0.0, 1.0]`).
    pub size_multiplier: f64,
    /// Proposed initial stop-loss price (`Price(i64)` in `1e-4`).
    pub proposed_sl_1e4: Price,
    /// Proposed take-profit price (`Price(i64)` in `1e-4`).
    pub proposed_tp_1e4: Price,
    /// Proposed execution style.
    pub exec_style: ExecStyle,
    /// Predicted adverse excursion quantile (`q75`, bps).
    pub mae_q75_bps: f64,
    /// Predicted favorable excursion quantile (`q75`, bps).
    pub mfe_q75_bps: f64,
}

/// Construct the canonical `64`-feature C05 state vector with exact section layout:
/// - `[0..32]` C04 strategy & technical features
/// - `[32..40]` C06 regime probabilities & volatility state
/// - `[40..48]` L5 order-book microstructure features
/// - `[48..56]` Option Greeks & IV surface features
/// - `[56..64]` Live position, margin, and session timing features
///
/// Any non-finite (`NaN`/`Inf`) input is deterministically sanitized to `0.0`.
#[must_use]
pub fn build_state_vec_64(
    c04: &[f32; 32],
    c06: &[f32; 8],
    l5: &[f32; 8],
    greeks: &[f32; 8],
    pos_margin: &[f32; 8],
) -> [f32; STATE_DIM] {
    let mut out = [0.0_f32; STATE_DIM];
    for (i, &v) in c04.iter().enumerate() {
        out[i] = if v.is_finite() { v } else { 0.0 };
    }
    for (i, &v) in c06.iter().enumerate() {
        out[32 + i] = if v.is_finite() { v } else { 0.0 };
    }
    for (i, &v) in l5.iter().enumerate() {
        out[40 + i] = if v.is_finite() { v } else { 0.0 };
    }
    for (i, &v) in greeks.iter().enumerate() {
        out[48 + i] = if v.is_finite() { v } else { 0.0 };
    }
    for (i, &v) in pos_margin.iter().enumerate() {
        out[56 + i] = if v.is_finite() { v } else { 0.0 };
    }
    out
}

/// Out-of-fold probability calibrator (`PRE-C05-04`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProbabilityCalibrator {
    /// Piecewise-linear monotonic isotonic knots (`n_val >= 1_000`).
    Isotonic {
        /// Strictly non-decreasing raw score thresholds.
        x_knots: Vec<f64>,
        /// Strictly non-decreasing calibrated probabilities in `[0.0, 1.0]`.
        y_knots: Vec<f64>,
    },
    /// Parametric Platt logistic calibration `sigmoid(a * score + b)` (`n_val < 1_000`).
    Platt {
        /// Slope (`a >= 0.0` for monotone calibration).
        a: f64,
        /// Intercept (`b`).
        b: f64,
    },
}

impl ProbabilityCalibrator {
    /// Enforce `PRE-C05-04`: knots must be sorted, finite, non-decreasing, and bounded in `[0.0, 1.0]`.
    pub fn validate(&self) -> Result<(), MlError> {
        match self {
            Self::Isotonic { x_knots, y_knots } => {
                if x_knots.len() < 2 || x_knots.len() != y_knots.len() {
                    return Err(MlError::InvalidCalibration(
                        "isotonic calibrator requires >= 2 matching (x, y) knots".to_string(),
                    ));
                }
                for i in 0..x_knots.len() {
                    if !x_knots[i].is_finite() || !y_knots[i].is_finite() {
                        return Err(MlError::InvalidCalibration(
                            "isotonic knots must be finite".to_string(),
                        ));
                    }
                    if !(0.0..=1.0).contains(&y_knots[i]) {
                        return Err(MlError::InvalidCalibration(
                            "isotonic y_knots must lie within [0.0, 1.0]".to_string(),
                        ));
                    }
                    if i > 0 && (x_knots[i] < x_knots[i - 1] || y_knots[i] < y_knots[i - 1]) {
                        return Err(MlError::InvalidCalibration(
                            "isotonic knots must be monotonically non-decreasing (PRE-C05-04)"
                                .to_string(),
                        ));
                    }
                }
                Ok(())
            }
            Self::Platt { a, b } => {
                if !a.is_finite() || !b.is_finite() || *a < 0.0 {
                    return Err(MlError::InvalidCalibration(
                        "platt parameters must be finite with a >= 0.0 (PRE-C05-04)".to_string(),
                    ));
                }
                Ok(())
            }
        }
    }

    /// Fit an out-of-fold calibrator automatically selecting Isotonic (`n >= 1_000`) via Pool
    /// Adjacent Violators (PAVA) or Platt (`n < 1_000`).
    pub fn fit_oof(raw_scores: &[f64], labels: &[f64]) -> Result<Self, MlError> {
        if raw_scores.is_empty() || raw_scores.len() != labels.len() {
            return Err(MlError::InvalidCalibration(
                "calibration fit requires non-empty matching scores and labels".to_string(),
            ));
        }
        if raw_scores.len() >= ISOTONIC_MIN_VAL_SAMPLES {
            let mut pairs: Vec<(f64, f64)> = raw_scores
                .iter()
                .zip(labels.iter())
                .map(|(&s, &y)| (s, y.clamp(0.0, 1.0)))
                .collect();
            pairs.sort_by(|a, b| a.0.total_cmp(&b.0));

            // Pool Adjacent Violators Algorithm (PAVA) for exact non-decreasing isotonic fit.
            let mut blocks: Vec<(f64, f64, f64, usize)> = Vec::new(); // (x_min, x_max, sum_y, count)
            for (x, y) in pairs {
                blocks.push((x, x, y, 1));
                while blocks.len() >= 2 {
                    let len = blocks.len();
                    let prev_mean = blocks[len - 2].2 / (blocks[len - 2].3 as f64);
                    let curr_mean = blocks[len - 1].2 / (blocks[len - 1].3 as f64);
                    if prev_mean > curr_mean {
                        let last = blocks.pop();
                        if let (Some(prev), Some(curr)) = (blocks.last_mut(), last) {
                            prev.1 = curr.1;
                            prev.2 += curr.2;
                            prev.3 += curr.3;
                        }
                    } else {
                        break;
                    }
                }
            }
            let mut x_knots = Vec::with_capacity(blocks.len().max(2));
            let mut y_knots = Vec::with_capacity(blocks.len().max(2));
            for (x_min, x_max, sum_y, cnt) in blocks {
                x_knots.push(0.5 * (x_min + x_max));
                y_knots.push((sum_y / (cnt as f64)).clamp(0.0, 1.0));
            }
            if x_knots.len() == 1 {
                let x0 = x_knots[0];
                let y0 = y_knots[0];
                x_knots.push(x0 + 1.0);
                y_knots.push(y0);
            }
            let cal = Self::Isotonic { x_knots, y_knots };
            cal.validate()?;
            Ok(cal)
        } else {
            // Closed-form monotone Platt initialization + deterministic Newton refinement.
            let n = labels.len() as f64;
            let pos = labels.iter().copied().filter(|&y| y >= 0.5).count() as f64;
            let prior = ((pos + 1.0) / (n + 2.0)).clamp(1e-4, 1.0 - 1e-4);
            let mut a = 1.0_f64;
            let mut b = (prior / (1.0 - prior)).ln();
            for _ in 0..25 {
                let mut g_a = 0.0_f64;
                let mut g_b = 0.0_f64;
                for (&s, &y) in raw_scores.iter().zip(labels.iter()) {
                    let p = 1.0 / (1.0 + (-(a * s + b).clamp(-20.0, 20.0)).exp());
                    let err = p - y.clamp(0.0, 1.0);
                    g_a += err * s;
                    g_b += err;
                }
                a = (a - (0.05 / n) * g_a).max(0.0);
                b -= (0.05 / n) * g_b;
            }
            let cal = Self::Platt { a, b };
            cal.validate()?;
            Ok(cal)
        }
    }

    /// Map a raw model score to a calibrated probability strictly in `[0.0, 1.0]`.
    #[must_use]
    pub fn calibrate(&self, raw_score: f64) -> f64 {
        if !raw_score.is_finite() {
            return 0.5;
        }
        match self {
            Self::Isotonic { x_knots, y_knots } => {
                if x_knots.is_empty() || y_knots.is_empty() {
                    return 0.5;
                }
                if raw_score <= x_knots[0] {
                    return y_knots[0].clamp(0.0, 1.0);
                }
                let last = x_knots.len() - 1;
                if raw_score >= x_knots[last] {
                    return y_knots[last].clamp(0.0, 1.0);
                }
                let idx = x_knots.partition_point(|&x| x < raw_score).clamp(1, last);
                let x0 = x_knots[idx - 1];
                let x1 = x_knots[idx];
                let y0 = y_knots[idx - 1];
                let y1 = y_knots[idx];
                let t = if (x1 - x0).abs() <= f64::EPSILON {
                    0.0
                } else {
                    ((raw_score - x0) / (x1 - x0)).clamp(0.0, 1.0)
                };
                (y0 + t * (y1 - y0)).clamp(0.0, 1.0)
            }
            Self::Platt { a, b } => {
                let z = (a * raw_score + b).clamp(-20.0, 20.0);
                (1.0 / (1.0 + (-z).exp())).clamp(0.0, 1.0)
            }
        }
    }
}

/// Fractional-Kelly sizing multiplier `f = clamp(0.25 * (p - (1 - p) / b), 0.0, 1.0)`
/// with payoff odds `b` clamped strictly to `[0.25, 5.0]` (`FR-C05-02`).
#[must_use]
pub fn fractional_kelly_multiplier(calibrated_prob: f64, payoff_odds_b: f64) -> f64 {
    if !calibrated_prob.is_finite() || !payoff_odds_b.is_finite() {
        return 0.0;
    }
    let p = calibrated_prob.clamp(0.0, 1.0);
    let b = payoff_odds_b.clamp(0.25, 5.0);
    let raw = FRACTIONAL_KELLY_SCALE * (p - (1.0 - p) / b);
    raw.clamp(0.0, 1.0)
}

/// Compute quantile-informed initial stop-loss (`sl_dist_ml`) and take-profit (`tp_dist_ml`)
/// distances in basis points (`FR-C05-03`), ensuring `sl_dist_ml` never exceeds `base_sl_bps`.
#[must_use]
pub fn compute_quantile_stop_targets_bps(
    base_sl_bps: f64,
    base_tp_bps: f64,
    mae_q75_bps: f64,
    mae_q90_bps: f64,
    mfe_q75_bps: f64,
    mfe_q90_bps: f64,
) -> (f64, f64) {
    let safe_base_sl = base_sl_bps.max(1.0);
    let safe_base_tp = base_tp_bps.max(1.0);
    let blended_mae = (0.65 * mae_q75_bps.max(0.0) + 0.35 * mae_q90_bps.max(0.0)).max(1.0);
    let blended_mfe = (0.70 * mfe_q75_bps.max(0.0) + 0.30 * mfe_q90_bps.max(0.0)).max(1.0);
    // ML can tighten stop relative to base C04 stop, never widen beyond base_sl_bps.
    let sl_dist_ml = blended_mae.min(safe_base_sl);
    // Take-profit adapts smoothly within [0.5x, 1.5x] of base TP anchored by quantile MFE.
    let tp_dist_ml = blended_mfe.clamp(0.5 * safe_base_tp, 1.5 * safe_base_tp);
    (sl_dist_ml, tp_dist_ml)
}

/// Compute adaptive trailing stop distance with hard tightening ceiling `tighten_t <= 0.65`
/// (`FR-C05-03`): returns `(new_trail_dist_bps, applied_tighten_factor)`.
#[must_use]
pub fn compute_adaptive_trailing_stop_bps(
    initial_sl_bps: f64,
    unrealized_gain_bps: f64,
    mfe_q75_bps: f64,
    adverse_prob: f64,
) -> (f64, f64) {
    let base = initial_sl_bps.max(1.0);
    let progress = if mfe_q75_bps > 1.0 {
        (unrealized_gain_bps.max(0.0) / mfe_q75_bps).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let hazard = adverse_prob.clamp(0.0, 1.0);
    let tighten_t = (0.45 * progress + 0.35 * hazard).clamp(0.0, MAX_TRAIL_TIGHTEN_FACTOR);
    let trail_dist_t = (base * (1.0 - tighten_t)).max(base * (1.0 - MAX_TRAIL_TIGHTEN_FACTOR));
    (trail_dist_t, tighten_t)
}

/// Convert basis-point SL/TP distances into exact `Price(i64)` (`1e-4` units) for `Side`.
#[must_use]
pub fn apply_bps_stop_tp(
    entry_price: Price,
    side: Side,
    sl_bps: f64,
    tp_bps: f64,
) -> (Price, Price) {
    let sl_delta = ((entry_price.0 as f64) * sl_bps.max(0.0) / 10_000.0).round() as i64;
    let tp_delta = ((entry_price.0 as f64) * tp_bps.max(0.0) / 10_000.0).round() as i64;
    match side {
        Side::Buy => (
            Price(entry_price.0.saturating_sub(sl_delta).max(1)),
            Price(entry_price.0.saturating_add(tp_delta)),
        ),
        Side::Sell => (
            Price(entry_price.0.saturating_add(sl_delta)),
            Price(entry_price.0.saturating_sub(tp_delta).max(1)),
        ),
    }
}

/// Deterministic 3-way entry timing execution style rule (`FR-C05-04`).
#[must_use]
pub fn select_exec_style(
    spread_bps: f64,
    orderbook_imbalance: f64,
    urgency_prob: f64,
) -> ExecStyle {
    let urg = urgency_prob.clamp(0.0, 1.0);
    if urg >= 0.78 || (urg >= 0.65 && orderbook_imbalance.abs() >= 0.55) {
        ExecStyle::AggressiveCross
    } else if spread_bps >= 8.0 && urg <= 0.45 {
        ExecStyle::PassiveTouch
    } else {
        ExecStyle::StepInLimit
    }
}
