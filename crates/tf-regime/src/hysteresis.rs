//! C06 `0.70/0.45` hysteresis controller (`PRE-C06-05`), `15 min` / `1 d` dwell timers, and
//! asymmetric BOCPD de-risk shock bypass (`tf-p4-f3-t2`, `tf-p4-f3-t3`).

use serde::{Deserialize, Serialize};

use crate::RegimeError;

/// Default entry confirmation probability threshold (`0.70`).
pub const DEFAULT_ENTER_PROB: f64 = 0.70;
/// Default exit threshold (`0.45`).
pub const DEFAULT_EXIT_PROB: f64 = 0.45;
/// `PRE-C06-05` minimum hysteresis deadband (`enter_prob - exit_prob >= 0.15`).
pub const MIN_HYSTERESIS_DEADBAND: f64 = 0.15;
/// Default intraday minimum dwell duration (`900 s` = `15 min`).
pub const INTRADAY_DWELL_SECS: i64 = 900;
/// Default macro minimum dwell duration (`86_400 s` = `1 day`).
pub const MACRO_DWELL_SECS: i64 = 86_400;
/// Adams-MacKay BOCPD changepoint threshold bypassing dwell strictly to de-risk (`0.85`).
pub const BOCPD_SHOCK_BYPASS_THRESHOLD: f64 = 0.85;

/// Validated hysteresis & dwell configuration (`PRE-C06-05`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HysteresisConfig {
    /// Probability required to confirm transition into a new state (`0.70`).
    pub enter_prob: f64,
    /// Probability below which current state becomes eligible to exit (`0.45`).
    pub exit_prob: f64,
    /// Minimum dwell elapsed seconds before normal transitions occur (`900` intraday / `86_400` macro).
    pub min_dwell_secs: i64,
    /// BOCPD `P(r_t <= 2)` threshold triggering asymmetric de-risk shock bypass (`0.85`).
    pub bocpd_bypass_threshold: f64,
}

impl HysteresisConfig {
    /// Validate `PRE-C06-05` (`enter_prob - exit_prob >= 0.15`).
    pub fn new(
        enter_prob: f64,
        exit_prob: f64,
        min_dwell_secs: i64,
        bocpd_bypass_threshold: f64,
    ) -> Result<Self, RegimeError> {
        if !enter_prob.is_finite()
            || !exit_prob.is_finite()
            || !(0.0..=1.0).contains(&enter_prob)
            || !(0.0..=1.0).contains(&exit_prob)
            || (enter_prob - exit_prob) + 1e-12 < MIN_HYSTERESIS_DEADBAND
        {
            return Err(RegimeError::InvalidHysteresis(
                "enter_prob - exit_prob must be >= 0.15 (PRE-C06-05)",
            ));
        }
        if min_dwell_secs < 0
            || !bocpd_bypass_threshold.is_finite()
            || !(0.5..=1.0).contains(&bocpd_bypass_threshold)
        {
            return Err(RegimeError::InvalidHysteresis(
                "invalid dwell timer or BOCPD bypass threshold",
            ));
        }
        Ok(Self {
            enter_prob,
            exit_prob,
            min_dwell_secs,
            bocpd_bypass_threshold,
        })
    }

    /// Standard intraday hysteresis config (`0.70/0.45`, `15 min` dwell, `0.85` BOCPD).
    #[must_use]
    pub const fn intraday_default() -> Self {
        Self {
            enter_prob: DEFAULT_ENTER_PROB,
            exit_prob: DEFAULT_EXIT_PROB,
            min_dwell_secs: INTRADAY_DWELL_SECS,
            bocpd_bypass_threshold: BOCPD_SHOCK_BYPASS_THRESHOLD,
        }
    }

    /// Standard macro hysteresis config (`0.70/0.45`, `1 d` dwell, `0.85` BOCPD).
    #[must_use]
    pub const fn macro_default() -> Self {
        Self {
            enter_prob: DEFAULT_ENTER_PROB,
            exit_prob: DEFAULT_EXIT_PROB,
            min_dwell_secs: MACRO_DWELL_SECS,
            bocpd_bypass_threshold: BOCPD_SHOCK_BYPASS_THRESHOLD,
        }
    }
}

/// Transition audit record emitted whenever [`RegimeHysteresisState::update`] switches state.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HysteresisTransition {
    /// Previous state index.
    pub from_idx: usize,
    /// New confirmed state index.
    pub to_idx: usize,
    /// Trigger probability (`probs[to_idx]` or `changepoint_prob`).
    pub trigger_prob: f64,
    /// Dwell elapsed seconds at transition.
    pub dwell_elapsed_secs: i64,
    /// True iff transition occurred via asymmetric BOCPD shock bypass (emits `tf.alerts.emit.p1`).
    pub bocpd_bypass: bool,
}

/// Stateful hysteresis & dwell tracker for an `N`-state regime horizon.
#[derive(Clone, Debug)]
pub struct RegimeHysteresisState<const N: usize> {
    cfg: HysteresisConfig,
    active_idx: usize,
    entered_ts_secs: i64,
    severity_ranks: [u8; N],
    shock_state_idx: usize,
}

impl<const N: usize> RegimeHysteresisState<N> {
    /// Create a validated hysteresis state tracker.
    pub fn new(
        cfg: HysteresisConfig,
        initial_idx: usize,
        initial_ts_secs: i64,
        severity_ranks: [u8; N],
        shock_state_idx: usize,
    ) -> Result<Self, RegimeError> {
        let _ = HysteresisConfig::new(
            cfg.enter_prob,
            cfg.exit_prob,
            cfg.min_dwell_secs,
            cfg.bocpd_bypass_threshold,
        )?;
        if initial_idx >= N || shock_state_idx >= N {
            return Err(RegimeError::InvalidHysteresis(
                "initial or shock state index out of bounds",
            ));
        }
        Ok(Self {
            cfg,
            active_idx: initial_idx,
            entered_ts_secs: initial_ts_secs,
            severity_ranks,
            shock_state_idx,
        })
    }

    /// Currently confirmed active state index.
    #[must_use]
    pub const fn active_idx(&self) -> usize {
        self.active_idx
    }

    /// Evaluate next posterior probabilities + BOCPD shock probability at causal timestamp `ts_secs`.
    ///
    /// **Asymmetric Safety Invariant (`FR-C06-03`):**
    /// - `bocpd_shock_prob >= 0.85` AND `is_adverse_shock` bypasses dwell immediately to enter the
    ///   higher-severity shock/de-risk state (`DrainOnly`/`HaltedHedge`).
    /// - Positive upward risk ramps (`severity(candidate) < severity(active)`) NEVER bypass dwell!
    pub fn update(
        &mut self,
        ts_secs: i64,
        probs: &[f64; N],
        bocpd_shock_prob: f64,
        is_adverse_shock: bool,
    ) -> Option<HysteresisTransition> {
        let elapsed = ts_secs.saturating_sub(self.entered_ts_secs);

        // 1. Asymmetric BOCPD de-risk shock bypass (strictly risk-reducing only).
        if is_adverse_shock
            && bocpd_shock_prob >= self.cfg.bocpd_bypass_threshold
            && self.severity_ranks[self.shock_state_idx] > self.severity_ranks[self.active_idx]
        {
            let from_idx = self.active_idx;
            self.active_idx = self.shock_state_idx;
            self.entered_ts_secs = ts_secs;
            return Some(HysteresisTransition {
                from_idx,
                to_idx: self.shock_state_idx,
                trigger_prob: bocpd_shock_prob,
                dwell_elapsed_secs: elapsed,
                bocpd_bypass: true,
            });
        }

        // 2. Normal hysteresis requires dwell >= min_dwell_secs AND active prob < exit_prob
        //    AND argmax candidate prob >= enter_prob.
        if elapsed < self.cfg.min_dwell_secs {
            return None;
        }
        if probs[self.active_idx] >= self.cfg.exit_prob {
            return None;
        }

        let mut best_idx = self.active_idx;
        let mut best_p = -1.0_f64;
        for (i, &p) in probs.iter().enumerate() {
            if i != self.active_idx && p > best_p {
                best_p = p;
                best_idx = i;
            }
        }
        if best_idx != self.active_idx && best_p >= self.cfg.enter_prob {
            let from_idx = self.active_idx;
            self.active_idx = best_idx;
            self.entered_ts_secs = ts_secs;
            return Some(HysteresisTransition {
                from_idx,
                to_idx: best_idx,
                trigger_prob: best_p,
                dwell_elapsed_secs: elapsed,
                bocpd_bypass: false,
            });
        }
        None
    }
}
