//! Doubly-Robust Off-Policy Evaluation (`DR-OPE`) with `1_000`-bootstrap `95%` Lower Confidence
//! Bound (`LCB`), 5-regime anti-catastrophic-forgetting matrix, and 10-bin `ECE <= 0.04`
//! (`<= 400 bps`) fail-closed promotion gate (`tf-p4-f10-t4`, `m0023` `rl_ope_evaluations`).

use std::collections::BTreeMap;

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::MlError;

/// Canonical bootstrap resample count (`1_000`).
pub const DR_OPE_BOOTSTRAP_SAMPLES: usize = 1_000;
/// Maximum allowed clipped importance weight to prevent SNIS/DR variance explosion.
pub const MAX_IMPORTANCE_WEIGHT_CLIP: f64 = 10.0;
/// Maximum permitted Expected Calibration Error (`0.04 = 400 bps`).
pub const MAX_ALLOWED_ECE_BPS: i32 = 400;
/// Number of equal-width probability bins used for ECE computation (`10`).
pub const ECE_BIN_COUNT: usize = 10;
/// Default maximum tolerated per-regime regression (`-5.00% = -500 bps` relative delta).
pub const DEFAULT_MIN_REGIME_DELTA_PCT: f64 = -5.0;

/// Five canonical Indian market regimes enforced in the anti-catastrophic-forgetting matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OpeRegime {
    /// Quiet range-bound low-volatility market.
    LowVolRange,
    /// Expanding trend-up volatility regime.
    HighVolTrendUp,
    /// Sharp drawdown / panic crash regime.
    HighVolCrash,
    /// Post-event (Budget/RBI/Earnings) implied-volatility crush regime.
    EventIvCrush,
    /// Weekly/monthly expiry pin-risk chop regime.
    ExpiryPinChop,
}

impl OpeRegime {
    /// All 5 canonical regimes in fixed deterministic order.
    pub const ALL: [Self; 5] = [
        Self::LowVolRange,
        Self::HighVolTrendUp,
        Self::HighVolCrash,
        Self::EventIvCrush,
        Self::ExpiryPinChop,
    ];

    /// Canonical SQL/JSON label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LowVolRange => "LOW_VOL_RANGE",
            Self::HighVolTrendUp => "HIGH_VOL_TREND_UP",
            Self::HighVolCrash => "HIGH_VOL_CRASH",
            Self::EventIvCrush => "EVENT_IV_CRUSH",
            Self::ExpiryPinChop => "EXPIRY_PIN_CHOP",
        }
    }
}

/// One logged evaluation transition pairing behavior propensity, candidate policy probability,
/// direct reward model estimate `q_hat`, realized reward, regime, and calibration prediction.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrOpeSample {
    /// Observed realized risk-adjusted net reward (bps).
    pub observed_reward_bps: f64,
    /// Direct model reward prediction `Q_hat(s, a_logged)` (bps).
    pub q_hat_logged_bps: f64,
    /// Direct model expected value under candidate policy `V_hat_pi(s)` (bps).
    pub v_hat_candidate_bps: f64,
    /// Incumbent baseline expected value `V_incumbent(s)` (bps).
    pub incumbent_reward_bps: f64,
    /// Candidate policy probability for the logged action `pi_e(a|s)` in `[0, 1]`.
    pub candidate_prob: f64,
    /// Behavior policy propensity `pi_b(a|s)` in `(0, 1]`.
    pub behavior_propensity: f64,
    /// Canonical Indian market regime tag.
    pub regime: OpeRegime,
    /// Calibrated win/success probability predicted by candidate model in `[0, 1]`.
    pub pred_prob: f64,
    /// Observed binary outcome (`true = 1.0`, `false = 0.0`) for ECE & Brier computation.
    pub observed_outcome: bool,
}

/// Per-regime regression matrix breakdown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegimeOpeResult {
    /// Regime label.
    pub regime: OpeRegime,
    /// Sample count in this regime.
    pub sample_count: usize,
    /// Candidate DR-OPE value in this regime (bps).
    pub candidate_dr_bps: f64,
    /// Incumbent baseline value in this regime (bps).
    pub incumbent_bps: f64,
    /// Percentage delta vs incumbent (`((cand - inc) / max(|inc|, 10.0)) * 100.0`).
    pub delta_pct: f64,
    /// True iff `delta_pct >= tolerance_pct` and `sample_count > 0`.
    pub passed: bool,
}

/// Fail-closed evaluation verdict persisted to `m0023` `rl_ope_evaluations`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrOpeGateReport {
    /// Point DR-OPE estimate of candidate policy (bps).
    pub dr_ope_estimate_bps: f64,
    /// `95%` bootstrap Lower Confidence Bound of candidate DR-OPE (bps, `1_000` resamples).
    pub dr_ope_lcb95_bps: f64,
    /// Incumbent baseline mean reward (bps).
    pub incumbent_ope_bps: f64,
    /// True iff `dr_ope_lcb95_bps > incumbent_ope_bps`.
    pub lcb_beats_incumbent: bool,
    /// Per-regime regression verdicts across all 5 canonical regimes.
    pub regime_matrix: BTreeMap<String, RegimeOpeResult>,
    /// Count of regimes passing (`5` required).
    pub regimes_passed: usize,
    /// Worst per-regime delta percentage across all 5 regimes.
    pub min_regime_delta_pct: f64,
    /// 10-bin Expected Calibration Error (`0.0..=1.0`).
    pub ece_score: f64,
    /// ECE expressed in integer bps (`<= 400` required).
    pub ece_bps: i32,
    /// Mean Brier score across evaluation samples.
    pub brier_score: f64,
    /// Final fail-closed promotion gate verdict (`lcb_beats_incumbent && regimes_passed == 5 && ece_bps <= 400`).
    pub gate_passed: bool,
    /// Human-readable rejection reasons (empty when `gate_passed == true`).
    pub failure_reasons: Vec<String>,
}

/// Computes per-sample clipped Doubly-Robust (`DR`) value:
/// `dr_i = v_hat_candidate + min(rho_i, clip) * (r_i - q_hat_logged)`.
#[inline]
fn dr_sample_value(s: &DrOpeSample) -> f64 {
    let rho = (s.candidate_prob.clamp(0.0, 1.0) / s.behavior_propensity.max(1e-6))
        .min(MAX_IMPORTANCE_WEIGHT_CLIP);
    s.v_hat_candidate_bps + rho * (s.observed_reward_bps - s.q_hat_logged_bps)
}

/// Computes 10-bin equal-width Expected Calibration Error (`ECE`) and Brier score.
#[must_use]
pub fn compute_ece_and_brier(samples: &[DrOpeSample]) -> (f64, i32, f64) {
    if samples.is_empty() {
        return (1.0, 10_000, 1.0);
    }
    let mut bin_counts = [0_usize; ECE_BIN_COUNT];
    let mut bin_conf_sum = [0.0_f64; ECE_BIN_COUNT];
    let mut bin_acc_sum = [0.0_f64; ECE_BIN_COUNT];
    let mut brier_sum = 0.0_f64;

    for s in samples {
        let p = s.pred_prob.clamp(0.0, 1.0);
        let y = if s.observed_outcome { 1.0 } else { 0.0 };
        brier_sum += (p - y) * (p - y);
        let mut idx = (p * (ECE_BIN_COUNT as f64)).floor() as usize;
        if idx >= ECE_BIN_COUNT {
            idx = ECE_BIN_COUNT - 1;
        }
        bin_counts[idx] += 1;
        bin_conf_sum[idx] += p;
        bin_acc_sum[idx] += y;
    }

    let n = samples.len() as f64;
    let mut ece = 0.0_f64;
    for b in 0..ECE_BIN_COUNT {
        if bin_counts[b] > 0 {
            let cnt = bin_counts[b] as f64;
            let avg_conf = bin_conf_sum[b] / cnt;
            let avg_acc = bin_acc_sum[b] / cnt;
            ece += (cnt / n) * (avg_conf - avg_acc).abs();
        }
    }
    let ece_bps = (ece * 10_000.0).round() as i32;
    let brier = brier_sum / n;
    (ece, ece_bps, brier)
}

/// Evaluates candidate policy against incumbent via `DR-OPE` (`1_000`-bootstrap `95%` LCB),
/// 5-regime anti-catastrophic-forgetting matrix, and `ECE <= 400 bps` fail-closed gate.
///
/// # Errors
/// Returns [`MlError::Validation`] if `samples` is empty or contains non-finite values.
pub fn evaluate_dr_ope_gate(
    samples: &[DrOpeSample],
    min_regime_delta_pct_tolerance: f64,
    bootstrap_seed: u64,
) -> Result<DrOpeGateReport, MlError> {
    if samples.is_empty() {
        return Err(MlError::Validation(
            "empty DR-OPE evaluation set".to_owned(),
        ));
    }
    for s in samples {
        if !s.observed_reward_bps.is_finite()
            || !s.q_hat_logged_bps.is_finite()
            || !s.v_hat_candidate_bps.is_finite()
            || !s.incumbent_reward_bps.is_finite()
            || !s.candidate_prob.is_finite()
            || !s.behavior_propensity.is_finite()
            || !s.pred_prob.is_finite()
        {
            return Err(MlError::Validation("non-finite DR-OPE input".to_owned()));
        }
    }

    let n = samples.len();
    let dr_vals: Vec<f64> = samples.iter().map(dr_sample_value).collect();
    let dr_point = dr_vals.iter().sum::<f64>() / (n as f64);
    let inc_point = samples.iter().map(|s| s.incumbent_reward_bps).sum::<f64>() / (n as f64);

    // 1_000 deterministic bootstrap resamples for exact 5th-percentile 95% LCB!
    let mut rng = ChaCha8Rng::seed_from_u64(bootstrap_seed);
    let mut boot_means = Vec::with_capacity(DR_OPE_BOOTSTRAP_SAMPLES);
    for _ in 0..DR_OPE_BOOTSTRAP_SAMPLES {
        let mut acc = 0.0_f64;
        for _ in 0..n {
            let idx = (rng.next_u64() as usize) % n;
            acc += dr_vals[idx];
        }
        boot_means.push(acc / (n as f64));
    }
    boot_means.sort_by(f64::total_cmp);
    // 5th percentile index (0.05 * 1000 = 50)
    let lcb_idx = ((DR_OPE_BOOTSTRAP_SAMPLES as f64) * 0.05).floor() as usize;
    let dr_ope_lcb95_bps = boot_means[lcb_idx.min(boot_means.len() - 1)];

    // 5-regime anti-catastrophic-forgetting matrix
    let mut regime_matrix = BTreeMap::new();
    let mut regimes_passed = 0_usize;
    let mut min_delta_pct = f64::INFINITY;

    for regime in OpeRegime::ALL {
        let mut r_dr_sum = 0.0_f64;
        let mut r_inc_sum = 0.0_f64;
        let mut cnt = 0_usize;
        for (i, s) in samples.iter().enumerate() {
            if s.regime == regime {
                r_dr_sum += dr_vals[i];
                r_inc_sum += s.incumbent_reward_bps;
                cnt += 1;
            }
        }
        let (cand_mean, inc_mean, delta_pct, passed) = if cnt == 0 {
            (0.0, 0.0, -100.0, false)
        } else {
            let cm = r_dr_sum / (cnt as f64);
            let im = r_inc_sum / (cnt as f64);
            let denom = im.abs().max(10.0);
            let dp = ((cm - im) / denom) * 100.0;
            (cm, im, dp, dp >= min_regime_delta_pct_tolerance)
        };
        if passed {
            regimes_passed += 1;
        }
        if delta_pct < min_delta_pct {
            min_delta_pct = delta_pct;
        }
        regime_matrix.insert(
            regime.as_str().to_owned(),
            RegimeOpeResult {
                regime,
                sample_count: cnt,
                candidate_dr_bps: cand_mean,
                incumbent_bps: inc_mean,
                delta_pct,
                passed,
            },
        );
    }

    let (ece_score, ece_bps, brier_score) = compute_ece_and_brier(samples);

    let lcb_beats_incumbent = dr_ope_lcb95_bps > inc_point;
    let mut failure_reasons = Vec::new();
    if !lcb_beats_incumbent {
        failure_reasons.push(format!(
            "DR-OPE 95% LCB {dr_ope_lcb95_bps:.2} bps <= incumbent {inc_point:.2} bps"
        ));
    }
    if regimes_passed < OpeRegime::ALL.len() {
        failure_reasons.push(format!(
            "5-regime anti-forgetting failed: {regimes_passed}/5 passed (min_delta_pct={min_delta_pct:.2}%)"
        ));
    }
    if ece_bps > MAX_ALLOWED_ECE_BPS {
        failure_reasons.push(format!(
            "ECE {ece_bps} bps > max allowed {MAX_ALLOWED_ECE_BPS} bps (0.04)"
        ));
    }

    let gate_passed = failure_reasons.is_empty();
    Ok(DrOpeGateReport {
        dr_ope_estimate_bps: dr_point,
        dr_ope_lcb95_bps,
        incumbent_ope_bps: inc_point,
        lcb_beats_incumbent,
        regime_matrix,
        regimes_passed,
        min_regime_delta_pct: min_delta_pct,
        ece_score,
        ece_bps,
        brier_score,
        gate_passed,
        failure_reasons,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_valid_samples() -> Vec<DrOpeSample> {
        let mut samples = Vec::new();
        for (r_idx, &regime) in OpeRegime::ALL.iter().enumerate() {
            for i in 0..40_usize {
                let win = (i % 10) < 7; // 70% true win rate matching pred_prob = 0.70 => ECE ~ 0.00!
                samples.push(DrOpeSample {
                    observed_reward_bps: if win { 95.0 } else { -10.0 },
                    q_hat_logged_bps: if win { 90.0 } else { -12.0 },
                    v_hat_candidate_bps: 64.0 + (r_idx as f64),
                    incumbent_reward_bps: 42.0,
                    candidate_prob: 0.75,
                    behavior_propensity: 0.70,
                    regime,
                    pred_prob: 0.70,
                    observed_outcome: win,
                });
            }
        }
        samples
    }

    #[test]
    fn dr_ope_gate_passes_valid_policy_and_fails_closed_on_each_violation() {
        let good = build_valid_samples();
        let rep = evaluate_dr_ope_gate(&good, DEFAULT_MIN_REGIME_DELTA_PCT, 20_261_229).unwrap();
        assert!(
            rep.gate_passed,
            "expected pass, got {:?}",
            rep.failure_reasons
        );
        assert!(rep.lcb_beats_incumbent);
        assert_eq!(rep.regimes_passed, 5);
        assert!(rep.ece_bps <= MAX_ALLOWED_ECE_BPS);

        // Violation 1: Single-regime catastrophic forgetting (HIGH_VOL_CRASH degrades sharply) -> FAIL CLOSED!
        let mut bad_regime = good.clone();
        for s in &mut bad_regime {
            if s.regime == OpeRegime::HighVolCrash {
                s.v_hat_candidate_bps = -40.0;
                s.observed_reward_bps = -50.0;
            }
        }
        let rep_bad_reg =
            evaluate_dr_ope_gate(&bad_regime, DEFAULT_MIN_REGIME_DELTA_PCT, 20_261_229).unwrap();
        assert!(!rep_bad_reg.gate_passed);
        assert_eq!(rep_bad_reg.regimes_passed, 4);

        // Violation 2: Poor calibration (pred_prob = 0.95 vs 70% empirical win rate => ECE = 0.25 > 0.04) -> FAIL CLOSED!
        let mut bad_ece = good.clone();
        for s in &mut bad_ece {
            s.pred_prob = 0.95;
        }
        let rep_bad_ece =
            evaluate_dr_ope_gate(&bad_ece, DEFAULT_MIN_REGIME_DELTA_PCT, 20_261_229).unwrap();
        assert!(!rep_bad_ece.gate_passed);
        assert!(rep_bad_ece.ece_bps > MAX_ALLOWED_ECE_BPS);

        // Violation 3: Candidate fails to beat incumbent on 95% LCB -> FAIL CLOSED!
        let mut bad_lcb = good;
        for s in &mut bad_lcb {
            s.incumbent_reward_bps = 120.0;
        }
        let rep_bad_lcb =
            evaluate_dr_ope_gate(&bad_lcb, DEFAULT_MIN_REGIME_DELTA_PCT, 20_261_229).unwrap();
        assert!(!rep_bad_lcb.gate_passed);
        assert!(!rep_bad_lcb.lcb_beats_incumbent);
    }
}
