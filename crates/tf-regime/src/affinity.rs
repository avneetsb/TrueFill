//! Regime Engine Normal-Inverse-Gamma Bayesian `(Strategy x ML x Regime)` Affinity Matrix and weekly
//! `UnderservedRegimeReport` builder for Alpha Loop Stage 1 (`tf-p4-f3-t4`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// NIG prior strength (`kappa_0 = 20.0`) shrinking small-`n` cells smoothly toward `0.0`.
pub const NIG_KAPPA_0: f64 = 20.0;
/// NIG prior mean (`mu_0 = 0.0` R-multiple).
pub const NIG_MU_0: f64 = 0.0;
/// NIG prior shape (`alpha_0 = 2.0`).
pub const NIG_ALPHA_0: f64 = 2.0;
/// NIG prior scale (`beta_0 = 1.0`).
pub const NIG_BETA_0: f64 = 1.0;
/// One-sided lower-confidence multiplier (`z_conf = 1.28`, ~90% LCB).
pub const AFFINITY_Z_CONF: f64 = 1.28;
/// Maximum OOS backtest trades admitted into the decayed prior (`min(n_oos, 30)`).
pub const MAX_OOS_PRIOR_TRADES: u32 = 30;
/// Minimum regime frequency threshold (`5%`); below this marks `underserved` attention flag.
pub const UNDERSERVED_FREQ_THRESHOLD: f64 = 0.05;

/// Bayesian posterior cell persisted in `m0015` `regime_affinity_matrix`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AffinityCell {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// 32-byte `ml_model_hash` (or all-zero for base strategy discovery without ML).
    pub ml_model_hash: [u8; 32],
    /// Canonical regime key (`MacroRegime::as_str()`).
    pub regime_key: String,
    /// Raw OOS backtest trade count (capped at `30` with `0.5x` weight).
    pub n_oos: u32,
    /// Live / shadow trade count from decision ledger.
    pub n_live: u32,
    /// Posterior mean `mu_n`.
    pub mu_n: f64,
    /// Posterior precision weight `kappa_n`.
    pub kappa_n: f64,
    /// Posterior shape `alpha_n`.
    pub alpha_n: f64,
    /// Posterior scale `beta_n`.
    pub beta_n: f64,
    /// Conservative lower confidence bound `mu_n - z_conf * sqrt(beta_n / (alpha_n * kappa_n))`.
    pub affinity_lcb: f64,
}

impl AffinityCell {
    /// Compute exact conjugate Normal-Inverse-Gamma posterior from decayed OOS prior + live/shadow
    /// trade R-multiples (`n_eff = 0.5 * min(n_oos, 30) + n_live`).
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn from_oos_and_live(
        strategy_id: Uuid,
        ml_model_hash: [u8; 32],
        regime_key: impl Into<String>,
        n_oos: u32,
        oos_mean_r: f64,
        oos_var_r: f64,
        live_r_samples: &[f64],
    ) -> Self {
        let n_oos_eff = 0.5 * f64::from(n_oos.min(MAX_OOS_PRIOR_TRADES));
        let n_live_u32 = live_r_samples.len() as u32;
        let n_live_f = f64::from(n_live_u32);
        let n_eff = n_oos_eff + n_live_f;

        let live_sum: f64 = live_r_samples
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .sum();
        let combined_sum = n_oos_eff * oos_mean_r + live_sum;
        let sample_mean = if n_eff > 0.0 {
            combined_sum / n_eff
        } else {
            0.0
        };

        let live_ss: f64 = live_r_samples
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .map(|x| (x - sample_mean).powi(2))
            .sum();
        let oos_ss = n_oos_eff * (oos_var_r.max(0.0) + (oos_mean_r - sample_mean).powi(2));
        let total_ss = oos_ss + live_ss;

        let kappa_n = NIG_KAPPA_0 + n_eff;
        let mu_n = (NIG_KAPPA_0 * NIG_MU_0 + n_eff * sample_mean) / kappa_n;
        let alpha_n = NIG_ALPHA_0 + 0.5 * n_eff;
        let beta_n = NIG_BETA_0
            + 0.5 * total_ss
            + 0.5 * (NIG_KAPPA_0 * n_eff / kappa_n) * (sample_mean - NIG_MU_0).powi(2);

        let std_err = (beta_n / (alpha_n * kappa_n)).max(0.0).sqrt();
        let affinity_lcb = mu_n - AFFINITY_Z_CONF * std_err;

        Self {
            strategy_id,
            ml_model_hash,
            regime_key: regime_key.into(),
            n_oos,
            n_live: n_live_u32,
            mu_n,
            kappa_n,
            alpha_n,
            beta_n,
            affinity_lcb,
        }
    }
}

/// Single regime row inside [`UnderservedRegimeReport`] consumed by Alpha Loop Stage 1 `gap_scorer`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnderservedRegimeRow {
    /// Canonical regime label.
    pub regime_key: String,
    /// Empirical regime frequency over the lookback window (`[0.0, 1.0]`).
    pub regime_freq: f64,
    /// Fraction of target strategy coverage currently active (`[0.0, 1.0]`).
    pub active_strategy_coverage: f64,
    /// Highest active `affinity_lcb` among deployed strategies in this regime.
    pub max_active_affinity_lcb: f64,
    /// Portfolio diversification bonus weight (`[0.0, 1.0]`).
    pub diversification_weight: f64,
    /// True when regime coverage is weak OR `regime_freq < 0.05` (signals special alpha loop handling).
    pub underserved: bool,
}

/// Weekly report emitted by regime engine feeding AutoFactory Stage 1 objective selection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnderservedRegimeReport {
    /// Deterministic ordered rows by regime key.
    pub rows: Vec<UnderservedRegimeRow>,
}

/// Compile [`UnderservedRegimeReport`] deterministically from regime frequencies and active cells.
#[must_use]
pub fn build_underserved_report(
    regime_freqs: &BTreeMap<String, f64>,
    cells: &[AffinityCell],
    target_strategies_per_regime: usize,
) -> UnderservedRegimeReport {
    let target = target_strategies_per_regime.max(1) as f64;
    let mut rows = Vec::with_capacity(regime_freqs.len());

    for (regime_key, &raw_freq) in regime_freqs {
        let regime_freq = raw_freq.clamp(0.0, 1.0);
        let matching: Vec<&AffinityCell> = cells
            .iter()
            .filter(|c| &c.regime_key == regime_key)
            .collect();
        let strong_count = matching.iter().filter(|c| c.affinity_lcb > 0.0).count() as f64;
        let active_strategy_coverage = (strong_count / target).clamp(0.0, 1.0);
        let max_active_affinity_lcb = matching
            .iter()
            .map(|c| c.affinity_lcb)
            .fold(f64::NEG_INFINITY, f64::max);
        let max_lcb = if max_active_affinity_lcb.is_finite() {
            max_active_affinity_lcb
        } else {
            0.0
        };
        let diversification_weight = (1.0 - active_strategy_coverage * 0.5).clamp(0.25, 1.0);
        let underserved = regime_freq < UNDERSERVED_FREQ_THRESHOLD
            || active_strategy_coverage < 0.5
            || max_lcb <= 0.0;

        rows.push(UnderservedRegimeRow {
            regime_key: regime_key.clone(),
            regime_freq,
            active_strategy_coverage,
            max_active_affinity_lcb: max_lcb,
            diversification_weight,
            underserved,
        });
    }

    UnderservedRegimeReport { rows }
}
