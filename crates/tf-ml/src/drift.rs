//! ML runtime 10-bin Laplace-smoothed PSI (`window = 200`, `min = 50`, `eps = 1e-6`) + 50-trade rolling
//! Brier Score drift monitor (`tf-p4-f2-t2`), Prometheus metric emitters (`tf_ml_psi`,
//! `tf_ml_brier_delta`), and Stage 5 OOS Sharpe ablation gate (`tf-p4-f2-t5`).

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// Number of equal-width probability bins used for PSI computation (`10`).
pub const PSI_BIN_COUNT: usize = 10;
/// Rolling signal window for PSI (`200`).
pub const PSI_WINDOW_SIZE: usize = 200;
/// Warmup floor suppressing false drift alerts (`50`).
pub const PSI_MIN_SIGNALS: usize = 50;
/// Laplace smoothing epsilon preventing `ln(0)`.
pub const PSI_LAPLACE_EPS: f64 = 1e-6;
/// Rolling trade window for Brier Score monitoring (`50`).
pub const BRIER_WINDOW_SIZE: usize = 50;

/// PSI threshold entering `WarnPsi` (`0.15`, sizing capped to `0.75x`).
pub const PSI_WARN_THRESHOLD: f64 = 0.15;
/// PSI threshold entering `FallbackDegraded` (`0.25`).
pub const PSI_FALLBACK_THRESHOLD: f64 = 0.25;
/// Rolling Brier deterioration threshold entering `FallbackDegraded` (`+0.05`).
pub const BRIER_DELTA_FALLBACK_THRESHOLD: f64 = 0.05;
/// Maximum sizing multiplier permitted while in `WarnPsi` (`0.75`).
pub const WARN_PSI_MAX_MULT: f64 = 0.75;

/// Deterministic model health classification (`m0014` `ml_drift_metrics.health_state` parity).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ModelHealthState {
    /// Normal operation (`PSI < 0.15` and `brier_delta < +0.05`).
    Healthy,
    /// Moderate shift (`0.15 <= PSI < 0.25`), caps ML multiplier at `0.75x`.
    WarnPsi,
    /// Severe drift (`PSI >= 0.25` or `brier_delta >= +0.05`): reverts immediately to base strategy discovery.
    FallbackDegraded,
}

impl ModelHealthState {
    /// Exact SQL string for `ml_drift_metrics.health_state`.
    #[must_use]
    pub const fn as_sql_str(self) -> &'static str {
        match self {
            Self::Healthy => "HEALTHY",
            Self::WarnPsi => "WARN_PSI",
            Self::FallbackDegraded => "FALLBACK_DEGRADED",
        }
    }

    /// Sizing cap multiplier implied by this health state.
    #[must_use]
    pub const fn max_size_multiplier(self) -> f64 {
        match self {
            Self::Healthy => 1.0,
            Self::WarnPsi => WARN_PSI_MAX_MULT,
            Self::FallbackDegraded => 1.0, // Reverts to clean base strategy discovery at 1.0x
        }
    }
}

/// Snapshot emitted by [`DriftMonitor::snapshot`] and persisted into `ml_drift_metrics`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DriftSnapshot {
    /// Number of signals currently buffered (`<= 200`).
    pub window_signals: usize,
    /// Computed 10-bin Laplace-smoothed PSI.
    pub psi: f64,
    /// Rolling 50-trade live Brier score (`val_brier_baseline` during warmup).
    pub brier_live: f64,
    /// `brier_live - val_brier_baseline`.
    pub brier_delta: f64,
    /// Classified health state.
    pub health_state: ModelHealthState,
    /// Per-bin live distribution proportions (`10` bins over `[0, 1]`).
    pub live_bins: [f64; PSI_BIN_COUNT],
    /// Per-bin baseline distribution proportions (`10` bins over `[0, 1]`).
    pub baseline_bins: [f64; PSI_BIN_COUNT],
}

/// Compute exact 10-bin Laplace-smoothed PSI between `expected_bins` and `actual_bins`.
#[must_use]
pub fn compute_psi_10bin(
    expected_bins: &[f64; PSI_BIN_COUNT],
    actual_bins: &[f64; PSI_BIN_COUNT],
) -> f64 {
    let mut e_norm = [0.0_f64; PSI_BIN_COUNT];
    let mut a_norm = [0.0_f64; PSI_BIN_COUNT];
    let e_sum: f64 = expected_bins
        .iter()
        .map(|&v| v.max(0.0) + PSI_LAPLACE_EPS)
        .sum();
    let a_sum: f64 = actual_bins
        .iter()
        .map(|&v| v.max(0.0) + PSI_LAPLACE_EPS)
        .sum();
    for i in 0..PSI_BIN_COUNT {
        e_norm[i] = (expected_bins[i].max(0.0) + PSI_LAPLACE_EPS) / e_sum;
        a_norm[i] = (actual_bins[i].max(0.0) + PSI_LAPLACE_EPS) / a_sum;
    }
    let mut psi = 0.0_f64;
    for i in 0..PSI_BIN_COUNT {
        psi += (a_norm[i] - e_norm[i]) * (a_norm[i] / e_norm[i]).ln();
    }
    psi.max(0.0)
}

/// Bin scalar probabilities in `[0.0, 1.0]` into `10` equal-width normalized proportions.
#[must_use]
pub fn histogram_10bin(probs: &[f64]) -> [f64; PSI_BIN_COUNT] {
    let mut counts = [0.0_f64; PSI_BIN_COUNT];
    if probs.is_empty() {
        return counts;
    }
    let n = probs.len() as f64;
    for &p in probs {
        let clamped = if p.is_finite() {
            p.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let bin = ((clamped * (PSI_BIN_COUNT as f64)).floor() as usize).min(PSI_BIN_COUNT - 1);
        counts[bin] += 1.0;
    }
    for c in &mut counts {
        *c /= n;
    }
    counts
}

/// Stateful online PSI + rolling Brier monitor for a single `(strategy_id, ml_model_hash)`.
#[derive(Clone, Debug)]
pub struct DriftMonitor {
    model_label: String,
    baseline_bins: [f64; PSI_BIN_COUNT],
    val_brier_baseline: f64,
    recent_probs: VecDeque<f64>,
    recent_brier_sq_err: VecDeque<f64>,
    latched_fallback: bool,
}

impl DriftMonitor {
    /// Construct a new monitor anchored to out-of-fold validation distribution & baseline Brier.
    #[must_use]
    pub fn new(
        model_label: impl Into<String>,
        baseline_bins: [f64; PSI_BIN_COUNT],
        val_brier_baseline: f64,
    ) -> Self {
        Self {
            model_label: model_label.into(),
            baseline_bins,
            val_brier_baseline: val_brier_baseline.clamp(0.0, 1.0),
            recent_probs: VecDeque::with_capacity(PSI_WINDOW_SIZE),
            recent_brier_sq_err: VecDeque::with_capacity(BRIER_WINDOW_SIZE),
            latched_fallback: false,
        }
    }

    /// Record a live calibrated signal probability (`[0.0, 1.0]`).
    pub fn record_signal_prob(&mut self, prob: f64) {
        if self.recent_probs.len() == PSI_WINDOW_SIZE {
            let _ = self.recent_probs.pop_front();
        }
        let p = if prob.is_finite() {
            prob.clamp(0.0, 1.0)
        } else {
            0.5
        };
        self.recent_probs.push_back(p);
    }

    /// Record a realized trade outcome (`outcome_win`: `true` -> `1.0`, `false` -> `0.0`).
    pub fn record_trade_outcome(&mut self, predicted_prob: f64, outcome_win: bool) {
        if self.recent_brier_sq_err.len() == BRIER_WINDOW_SIZE {
            let _ = self.recent_brier_sq_err.pop_front();
        }
        let p = if predicted_prob.is_finite() {
            predicted_prob.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let y = if outcome_win { 1.0 } else { 0.0 };
        self.recent_brier_sq_err.push_back((p - y).powi(2));
    }

    /// Force latch into `FallbackDegraded` (e.g., on `5_000 µs` inference timeout).
    pub fn latch_fallback(&mut self) {
        self.latched_fallback = true;
    }

    /// Clear fallback latch strictly after operator TOTP approval (`clear-fallback` endpoint).
    pub fn clear_fallback_latch(&mut self) {
        self.latched_fallback = false;
        self.recent_probs.clear();
        self.recent_brier_sq_err.clear();
    }

    /// Evaluate current health state and emit `tf_ml_psi` / `tf_ml_brier_delta` Prometheus gauges.
    #[must_use]
    pub fn evaluate(&mut self) -> DriftSnapshot {
        let window_signals = self.recent_probs.len();
        let probs_slice: Vec<f64> = self.recent_probs.iter().copied().collect();
        let live_bins = histogram_10bin(&probs_slice);

        let psi = if window_signals < PSI_MIN_SIGNALS {
            0.0
        } else {
            compute_psi_10bin(&self.baseline_bins, &live_bins)
        };

        let (brier_live, brier_delta) = if self.recent_brier_sq_err.len() < BRIER_WINDOW_SIZE {
            (self.val_brier_baseline, 0.0)
        } else {
            let sum: f64 = self.recent_brier_sq_err.iter().sum();
            let live = sum / (self.recent_brier_sq_err.len() as f64);
            (live, live - self.val_brier_baseline)
        };

        let health_state = if self.latched_fallback
            || psi >= PSI_FALLBACK_THRESHOLD
            || brier_delta >= BRIER_DELTA_FALLBACK_THRESHOLD
        {
            self.latched_fallback = true;
            ModelHealthState::FallbackDegraded
        } else if psi >= PSI_WARN_THRESHOLD {
            ModelHealthState::WarnPsi
        } else {
            ModelHealthState::Healthy
        };

        metrics::gauge!("tf_ml_psi", "model" => self.model_label.clone()).set(psi);
        metrics::gauge!("tf_ml_brier_delta", "model" => self.model_label.clone()).set(brier_delta);

        DriftSnapshot {
            window_signals,
            psi,
            brier_live,
            brier_delta,
            health_state,
            live_bins,
            baseline_bins: self.baseline_bins,
        }
    }
}

/// Canonical rejection status emitted when an ML overlay fails Stage 5 ablation (`tf-p4-f2-t5`).
pub const STATUS_ABLATION_REJECTED_BLOAT: &str = "ABLATION_REJECTED_BLOAT";
/// Canonical pass status emitted when ML overlay beats raw strategy discovery cleanly.
pub const STATUS_ABLATION_PASSED: &str = "ABLATION_PASSED";

/// Metrics compared by the ML Runtime Stage 5 OOS Sharpe ablation lift gate (`tf-p4-f2-t5`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AblationInput {
    /// Out-of-sample net Sharpe of raw base strategy.
    pub raw_oos_sharpe: f64,
    /// Out-of-sample net Sharpe with ML overlay enabled.
    pub enhanced_oos_sharpe: f64,
    /// Raw strategy discovery max drawdown (`bps`).
    pub raw_max_dd_bps: i64,
    /// ML-enhanced max drawdown (`bps`).
    pub enhanced_max_dd_bps: i64,
    /// Raw strategy discovery trade count.
    pub raw_trade_count: usize,
    /// ML-enhanced trade count.
    pub enhanced_trade_count: usize,
    /// Required minimum Sharpe lift (`>= 0.10`).
    pub min_sharpe_lift: f64,
}

/// Deterministic Stage 5 ablation lift verdict.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AblationVerdict {
    /// True iff all three inequalities pass.
    pub keep_ml_overlay: bool,
    /// Status tag (`ABLATION_PASSED` or `ABLATION_REJECTED_BLOAT`).
    pub status_tag: String,
    /// Observed Sharpe lift (`enhanced - raw`).
    pub sharpe_lift: f64,
    /// Human-readable reason(s) on rejection.
    pub reasons: Vec<String>,
}

/// Evaluate ML Runtime Stage 5 ablation lift gate (`tf-p4-f2-t5`):
/// 1. `enhanced_oos_sharpe >= raw_oos_sharpe + min_sharpe_lift` (`0.10` default)
/// 2. `enhanced_max_dd_bps <= raw_max_dd_bps`
/// 3. `enhanced_trade_count >= 0.50 * raw_trade_count`
#[must_use]
pub fn evaluate_ablation_gate(input: AblationInput) -> AblationVerdict {
    let min_lift = input.min_sharpe_lift.max(0.10);
    let sharpe_lift = input.enhanced_oos_sharpe - input.raw_oos_sharpe;
    let mut reasons = Vec::new();

    if !sharpe_lift.is_finite() || sharpe_lift + 1e-12 < min_lift {
        reasons.push(format!(
            "sharpe lift {sharpe_lift:.4} < required {min_lift:.2}"
        ));
    }
    if input.enhanced_max_dd_bps > input.raw_max_dd_bps {
        reasons.push(format!(
            "enhanced max DD {} bps > raw {} bps",
            input.enhanced_max_dd_bps, input.raw_max_dd_bps
        ));
    }
    let min_trades = input.raw_trade_count.div_ceil(2);
    if input.raw_trade_count == 0 || input.enhanced_trade_count < min_trades {
        reasons.push(format!(
            "enhanced trade count {} < 50% of raw ({min_trades})",
            input.enhanced_trade_count
        ));
    }

    let keep_ml_overlay = reasons.is_empty();
    AblationVerdict {
        keep_ml_overlay,
        status_tag: if keep_ml_overlay {
            STATUS_ABLATION_PASSED.to_string()
        } else {
            STATUS_ABLATION_REJECTED_BLOAT.to_string()
        },
        sharpe_lift,
        reasons,
    }
}
