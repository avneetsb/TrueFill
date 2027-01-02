//! Decision ledger `rl_learning_snapshots` Evolution Tracker plus Integer Model-vs-Model-vs-Rule-Only
//! and Strategy-vs-Strategy Comparison Matrices (`tf-p3-f7-t7`, `m0022`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Entity kind matching `m0022` `rl_learning_snapshots.entity_kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SnapshotEntityKind {
    /// ML/RL model generation.
    Model,
    /// strategy generation.
    Strategy,
}

/// Snapshot row matching `m0022` `rl_learning_snapshots` verbatim.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RlLearningSnapshotRow {
    /// Snapshot UUIDv7.
    pub snapshot_id: Uuid,
    /// `MODEL` or `STRATEGY`.
    pub entity_kind: SnapshotEntityKind,
    /// Entity identifier.
    pub entity_id: String,
    /// Strictly increasing generation number (`>= 1`).
    pub generation_num: i32,
    /// Human-readable version label (`v1`, `v2`, ...).
    pub version_label: String,
    /// 32-byte BLAKE3 hash of model or strategy IR.
    pub model_or_ir_hash_hex: String,
    /// Evaluation window start (`YYYY-MM-DD`).
    pub eval_window_start: String,
    /// Evaluation window end (`YYYY-MM-DD`).
    pub eval_window_end: String,
    /// Optional calibration Brier score (`0.0..=1.0`).
    pub brier_score: Option<f32>,
    /// Accuracy (`0..=10_000` bps).
    pub accuracy_bps: i32,
    /// Profit factor (`bps`).
    pub profit_factor_bps: i32,
    /// Win rate (`0..=10_000` bps).
    pub win_rate_bps: i32,
    /// Sharpe × 100 (`210` = `2.10`).
    pub sharpe_100x: i32,
    /// Sortino × 100.
    pub sortino_100x: i32,
    /// Max drawdown (`bps >= 0`).
    pub max_dd_bps: i32,
    /// Mean entry efficiency (`0..=10_000` bps).
    pub avg_entry_efficiency_bps: i32,
    /// Mean exit efficiency (`0..=10_000` bps).
    pub avg_exit_efficiency_bps: i32,
    /// RL episodes trained.
    pub rl_episodes_trained: i64,
    /// Skipped signal fraction (`0..=10_000` bps).
    pub skipped_fraction_bps: i32,
    /// Evaluated trade count.
    pub trades_evaluated: i32,
    /// Cumulative net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// Top learned policy adjustments rendered in plain English.
    pub top_learned_adjustments: Vec<String>,
}

/// Waterfall observation feeding integer Model-vs-Model-vs-Rule-Only and Strategy matrices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComparisonTradeObservation {
    /// Strategy ID.
    pub strategy_id: String,
    /// Model ID (`"RULE_ONLY"` when no ML overlay applied).
    pub model_id: String,
    /// Pure strategy discovery base rule PnL (`paise`).
    pub base_signal_paise: i64,
    /// ML entry/exit delta (`paise`).
    pub ml_entry_exit_paise: i64,
    /// Total net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// L5 slippage (`paise`).
    pub l5_slippage_paise: i64,
    /// Statutory charges (`paise >= 0`).
    pub statutory_charges_paise: i64,
}

/// One row of the **Model vs Model vs Rule-Only** comparison matrix (exact integer paise/bps).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelComparisonRow {
    /// Model identifier (`"RULE_ONLY"` for pure rules baseline).
    pub model_id: String,
    /// True for the synthetic pure-rules counterfactual baseline row.
    pub is_rule_only_baseline: bool,
    /// Number of evaluated trades.
    pub trade_count: i32,
    /// Winning trade count.
    pub win_count: i32,
    /// Win rate (`0..=10_000` bps).
    pub win_rate_bps: i32,
    /// Cumulative net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// Cumulative incremental ML alpha over Rule-Only baseline (`paise`).
    pub ml_alpha_over_rule_only_paise: i64,
    /// Profit factor (`bps`).
    pub profit_factor_bps: i32,
}

/// One row of the **Strategy vs Strategy** comparison matrix (exact integer paise/bps).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyComparisonRow {
    /// Strategy identifier.
    pub strategy_id: String,
    /// Total evaluated trades.
    pub trade_count: i32,
    /// Win rate (`0..=10_000` bps).
    pub win_rate_bps: i32,
    /// Cumulative net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// Cumulative execution slippage (`paise`).
    pub total_slippage_paise: i64,
    /// Cumulative statutory fees (`paise`).
    pub total_fees_paise: i64,
    /// Profit factor (`bps`).
    pub profit_factor_bps: i32,
    /// Expectancy per trade (`paise`).
    pub expectancy_paise: i64,
}

fn profit_factor_bps_from_sums(pos_sum: i128, neg_abs_sum: i128) -> i32 {
    if neg_abs_sum > 0 {
        i32::try_from(((pos_sum * 10_000) / neg_abs_sum).min(999_999)).unwrap_or(999_999)
    } else if pos_sum > 0 {
        999_999
    } else {
        0
    }
}

/// Compute exact integer **Model vs Model vs Rule-Only** matrix directly from decision ledger waterfall buckets.
#[must_use]
pub fn build_model_vs_rule_only_comparison(
    obs: &[ComparisonTradeObservation],
) -> Vec<ModelComparisonRow> {
    let mut by_model: BTreeMap<String, Vec<&ComparisonTradeObservation>> = BTreeMap::new();
    for o in obs {
        by_model.entry(o.model_id.clone()).or_default().push(o);
    }

    let mut rows = Vec::with_capacity(by_model.len() + 1);
    // Synthetic pure Rule-Only counterfactual across all trades: net = base_signal - slippage - charges.
    if !obs.is_empty() {
        let mut wins = 0_i32;
        let mut net_sum = 0_i128;
        let mut pos_sum = 0_i128;
        let mut neg_abs = 0_i128;
        for o in obs {
            let rule_net = i128::from(o.base_signal_paise)
                - i128::from(o.l5_slippage_paise)
                - i128::from(o.statutory_charges_paise);
            if rule_net > 0 {
                wins += 1;
                pos_sum += rule_net;
            } else if rule_net < 0 {
                neg_abs += -rule_net;
            }
            net_sum += rule_net;
        }
        let n = obs.len() as i128;
        rows.push(ModelComparisonRow {
            model_id: "RULE_ONLY_BASELINE".to_string(),
            is_rule_only_baseline: true,
            trade_count: obs.len() as i32,
            win_count: wins,
            win_rate_bps: i32::try_from((i128::from(wins) * 10_000) / n).unwrap_or(0),
            net_pnl_paise: i64::try_from(net_sum).unwrap_or(0),
            ml_alpha_over_rule_only_paise: 0,
            profit_factor_bps: profit_factor_bps_from_sums(pos_sum, neg_abs),
        });
    }

    for (model_id, items) in by_model {
        let mut wins = 0_i32;
        let mut net_sum = 0_i128;
        let mut ml_alpha_sum = 0_i128;
        let mut pos_sum = 0_i128;
        let mut neg_abs = 0_i128;
        for o in &items {
            let net = i128::from(o.net_pnl_paise);
            if net > 0 {
                wins += 1;
                pos_sum += net;
            } else if net < 0 {
                neg_abs += -net;
            }
            net_sum += net;
            ml_alpha_sum += i128::from(o.ml_entry_exit_paise);
        }
        let n = items.len().max(1) as i128;
        rows.push(ModelComparisonRow {
            model_id,
            is_rule_only_baseline: false,
            trade_count: items.len() as i32,
            win_count: wins,
            win_rate_bps: i32::try_from((i128::from(wins) * 10_000) / n).unwrap_or(0),
            net_pnl_paise: i64::try_from(net_sum).unwrap_or(0),
            ml_alpha_over_rule_only_paise: i64::try_from(ml_alpha_sum).unwrap_or(0),
            profit_factor_bps: profit_factor_bps_from_sums(pos_sum, neg_abs),
        });
    }

    rows.sort_by(|a, b| {
        b.net_pnl_paise
            .cmp(&a.net_pnl_paise)
            .then_with(|| a.model_id.cmp(&b.model_id))
    });
    rows
}

/// Compute exact integer **Strategy vs Strategy** matrix sorted deterministically by net PnL desc.
#[must_use]
pub fn build_strategy_comparison_matrix(
    obs: &[ComparisonTradeObservation],
) -> Vec<StrategyComparisonRow> {
    let mut by_strat: BTreeMap<String, Vec<&ComparisonTradeObservation>> = BTreeMap::new();
    for o in obs {
        by_strat.entry(o.strategy_id.clone()).or_default().push(o);
    }

    let mut rows = Vec::with_capacity(by_strat.len());
    for (strategy_id, items) in by_strat {
        let mut wins = 0_i32;
        let mut net_sum = 0_i128;
        let mut slip_sum = 0_i128;
        let mut fee_sum = 0_i128;
        let mut pos_sum = 0_i128;
        let mut neg_abs = 0_i128;
        for o in &items {
            let net = i128::from(o.net_pnl_paise);
            if net > 0 {
                wins += 1;
                pos_sum += net;
            } else if net < 0 {
                neg_abs += -net;
            }
            net_sum += net;
            slip_sum += i128::from(o.l5_slippage_paise);
            fee_sum += i128::from(o.statutory_charges_paise);
        }
        let n = items.len().max(1) as i128;
        rows.push(StrategyComparisonRow {
            strategy_id,
            trade_count: items.len() as i32,
            win_rate_bps: i32::try_from((i128::from(wins) * 10_000) / n).unwrap_or(0),
            net_pnl_paise: i64::try_from(net_sum).unwrap_or(0),
            total_slippage_paise: i64::try_from(slip_sum).unwrap_or(0),
            total_fees_paise: i64::try_from(fee_sum).unwrap_or(0),
            profit_factor_bps: profit_factor_bps_from_sums(pos_sum, neg_abs),
            expectancy_paise: i64::try_from(net_sum / n).unwrap_or(0),
        });
    }
    rows.sort_by(|a, b| {
        b.net_pnl_paise
            .cmp(&a.net_pnl_paise)
            .then_with(|| a.strategy_id.cmp(&b.strategy_id))
    });
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_vs_rule_only_and_strategy_matrix_exact_integer_math() {
        let obs = vec![
            ComparisonTradeObservation {
                strategy_id: "strat-orb".to_string(),
                model_id: "gbdt-v2".to_string(),
                base_signal_paise: 40_000,
                ml_entry_exit_paise: 12_000,
                net_pnl_paise: 48_000,
                l5_slippage_paise: 1_500,
                statutory_charges_paise: 2_500,
            },
            ComparisonTradeObservation {
                strategy_id: "strat-orb".to_string(),
                model_id: "cql-v1".to_string(),
                base_signal_paise: 20_000,
                ml_entry_exit_paise: 18_000,
                net_pnl_paise: 34_000,
                l5_slippage_paise: 1_500,
                statutory_charges_paise: 2_500,
            },
            ComparisonTradeObservation {
                strategy_id: "strat-ic".to_string(),
                model_id: "gbdt-v2".to_string(),
                base_signal_paise: -10_000,
                ml_entry_exit_paise: 5_000,
                net_pnl_paise: -8_000,
                l5_slippage_paise: 1_000,
                statutory_charges_paise: 2_000,
            },
        ];

        let models = build_model_vs_rule_only_comparison(&obs);
        assert_eq!(models.len(), 3); // RULE_ONLY_BASELINE + gbdt-v2 + cql-v1
        let baseline = models
            .iter()
            .find(|m| m.is_rule_only_baseline)
            .expect("rule-only baseline");
        assert_eq!(baseline.net_pnl_paise, 39_000); // (40000-4000) + (20000-4000) + (-10000-3000)
        let gbdt = models
            .iter()
            .find(|m| m.model_id == "gbdt-v2")
            .expect("gbdt");
        assert_eq!(gbdt.ml_alpha_over_rule_only_paise, 17_000);

        let strats = build_strategy_comparison_matrix(&obs);
        assert_eq!(strats.len(), 2);
        assert_eq!(strats[0].strategy_id, "strat-orb");
        assert_eq!(strats[0].net_pnl_paise, 82_000);
        assert_eq!(strats[1].strategy_id, "strat-ic");
        assert_eq!(strats[1].net_pnl_paise, -8_000);
    }
}
