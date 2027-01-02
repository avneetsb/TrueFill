//! Stage 1 `gap_score` objective selector (`tf-p4-f4-t3`):
//! `gap_score = clamp(regime_freq * (1 - active_strategy_coverage) * diversification_weight * capacity_fit + decay_boost, 0.0, 1.0)`
//! skipping rare regimes (`regime_freq < 0.05`), injecting `+0.25` decay boost for decaying decision ledger/approval gates
//! cells, and selecting at most `max_objectives_per_night` (`3`) with deterministic tie-breakers.

use serde::{Deserialize, Serialize};
use tf_regime::affinity::{UNDERSERVED_FREQ_THRESHOLD, UnderservedRegimeReport};

/// Decay priority injection (`+0.25`) for a regime whose active live strategy entered decay.
pub const DECAY_BOOST_BONUS: f64 = 0.25;

/// Optional decay boost hint from decision ledger/approval gates live cells.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DecaySignalBoost {
    /// Regime key whose active live cell is decaying.
    pub regime_key: String,
    /// Capacity fit factor `[0.0, 1.0]` for this regime.
    pub capacity_fit: f64,
    /// True when an active cell in this regime is decaying (`+0.25` boost).
    pub decaying: bool,
}

/// Ranked Stage 1 AutoFactory research objective.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SelectedObjective {
    /// Target regime key.
    pub regime_key: String,
    /// Composite gap score in `[0.0, 1.0]`.
    pub gap_score: f64,
    /// Whether `+0.25` decay boost was applied.
    pub decay_boost_applied: bool,
}

/// Select top `max_objectives` nightly research objectives deterministically.
#[must_use]
pub fn select_nightly_objectives(
    report: &UnderservedRegimeReport,
    decay_boosts: &[DecaySignalBoost],
    max_objectives: usize,
) -> Vec<SelectedObjective> {
    let mut scored = Vec::new();
    for row in &report.rows {
        // Skip ultra-rare regimes with frequency < 5% (Stage 1).
        if row.regime_freq < UNDERSERVED_FREQ_THRESHOLD {
            continue;
        }
        let hint = decay_boosts.iter().find(|b| b.regime_key == row.regime_key);
        let capacity_fit = hint.map_or(1.0, |h| h.capacity_fit.clamp(0.0, 1.0));
        let decaying = hint.is_some_and(|h| h.decaying);
        let base_score = row.regime_freq
            * (1.0 - row.active_strategy_coverage.clamp(0.0, 1.0))
            * row.diversification_weight.clamp(0.0, 1.0)
            * capacity_fit;
        let boosted = if decaying {
            (base_score + DECAY_BOOST_BONUS).clamp(0.0, 1.0)
        } else {
            base_score.clamp(0.0, 1.0)
        };
        scored.push(SelectedObjective {
            regime_key: row.regime_key.clone(),
            gap_score: boosted,
            decay_boost_applied: decaying,
        });
    }

    // Deterministic tie-breaker: descending gap_score, then ascending lexicographic regime_key.
    scored.sort_by(|a, b| {
        b.gap_score
            .total_cmp(&a.gap_score)
            .then_with(|| a.regime_key.cmp(&b.regime_key))
    });
    scored.truncate(max_objectives);
    scored
}
