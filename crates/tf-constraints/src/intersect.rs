//! 4-layer `Strictest-Wins` compiler (`P_C03 ∩ P_Global ∩ P_Broker ∩ P_Strategy`) producing a
//! flat zero-allocation `EffectivePolicyTable` (`tf-p2-f3-t3`, `ADR-C16-03`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentId, Paise, Segment};

use crate::schema::{
    AutonomyMode, AutonomyPolicy, CapitalBaseMode, CapitalPolicy, DrawdownTier, PolicyRule,
    PolicySet, ResearchBudgetPolicy, RiskLossPolicy, TimeWindowIst, TradeBehaviorPolicy,
};

/// Exchange/broker regulatory RMS baseline layer (`P_C03`) fed into C16 `Strictest-Wins`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RmsBaselinePolicy {
    /// Complete 5-domain baseline rule derived from C03 exchange/broker caps.
    pub baseline: PolicyRule,
}

impl Default for RmsBaselinePolicy {
    fn default() -> Self {
        Self {
            baseline: PolicySet::default_constitution().global,
        }
    }
}

/// Pre-compiled effective rule for a specific `(broker, strategy)` tuple.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectiveRule {
    /// Intersected 5-domain rule.
    pub rule: PolicyRule,
}

impl EffectiveRule {
    /// Returns `true` iff `ist_sec_of_day` falls inside any allowed entry window.
    #[must_use]
    pub fn is_time_allowed(&self, ist_sec_of_day: u32) -> bool {
        self.rule
            .behavior
            .allowed_entry_windows_ist
            .iter()
            .any(|w| w.contains(ist_sec_of_day))
    }

    /// Evaluate the active drawdown step-down multiplier (`bps`, `10_000 = 1.0x`) for `dd_bps`.
    #[must_use]
    pub fn drawdown_multiplier_bps(&self, dd_bps: u16) -> u16 {
        let mut mult = 10_000_u16;
        for tier in &self.rule.risk.drawdown_step_down {
            if dd_bps >= tier.drawdown_bps {
                mult = mult.min(tier.size_multiplier_bps);
            }
        }
        mult
    }
}

/// Intersect two sorted non-overlapping half-open IST window lists:
/// `⋃_{i,j} [max(s_i, s_j), min(e_i, e_j))`.
#[must_use]
pub fn intersect_time_windows(a: &[TimeWindowIst], b: &[TimeWindowIst]) -> Vec<TimeWindowIst> {
    let mut out = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    while i < a.len() && j < b.len() {
        let start = a[i].start_sec_ist.max(b[j].start_sec_ist);
        let end = a[i].end_sec_ist.min(b[j].end_sec_ist);
        if start < end {
            out.push(TimeWindowIst {
                start_sec_ist: start,
                end_sec_ist: end,
            });
        }
        if a[i].end_sec_ist < b[j].end_sec_ist {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

fn eval_ladder_at(ladder: &[DrawdownTier], dd_bps: u16) -> u16 {
    let mut mult = 10_000_u16;
    for tier in ladder {
        if dd_bps >= tier.drawdown_bps {
            mult = mult.min(tier.size_multiplier_bps);
        }
    }
    mult
}

/// Compute pointwise `min(mult_a(dd), mult_b(dd))` over the union of step-down breakpoints.
#[must_use]
pub fn intersect_drawdown_ladders(a: &[DrawdownTier], b: &[DrawdownTier]) -> Vec<DrawdownTier> {
    let mut breakpoints = BTreeSet::new();
    for t in a {
        breakpoints.insert(t.drawdown_bps);
    }
    for t in b {
        breakpoints.insert(t.drawdown_bps);
    }
    let mut merged = Vec::new();
    let mut last_mult = 10_000_u16;
    for dd in breakpoints {
        let m = eval_ladder_at(a, dd).min(eval_ladder_at(b, dd));
        if m < last_mult {
            merged.push(DrawdownTier {
                drawdown_bps: dd,
                size_multiplier_bps: m,
            });
            last_mult = m;
        }
    }
    merged
}

fn intersect_optional_cap(a: Option<Paise>, b: Option<Paise>) -> Option<Paise> {
    match (a, b) {
        (Some(x), Some(y)) => Some(Paise(x.0.min(y.0))),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}

fn intersect_optional_allowlist(
    a: &Option<BTreeSet<InstrumentId>>,
    b: &Option<BTreeSet<InstrumentId>>,
) -> Option<BTreeSet<InstrumentId>> {
    match (a, b) {
        (None, None) => None,
        (Some(s), None) | (None, Some(s)) => Some(s.clone()),
        (Some(sa), Some(sb)) => Some(sa.intersection(sb).cloned().collect()),
    }
}

fn intersect_capital_base_mode(a: CapitalBaseMode, b: CapitalBaseMode) -> CapitalBaseMode {
    if a == CapitalBaseMode::CompoundingLiveEquity || b == CapitalBaseMode::CompoundingLiveEquity {
        CapitalBaseMode::CompoundingLiveEquity
    } else if a == CapitalBaseMode::HighWatermarkCapped || b == CapitalBaseMode::HighWatermarkCapped
    {
        CapitalBaseMode::HighWatermarkCapped
    } else {
        CapitalBaseMode::Fixed
    }
}

/// Exact associative, commutative, idempotent `Strictest-Wins` operator `a ∩ b`.
#[must_use]
pub fn intersect_rules(a: &PolicyRule, b: &PolicyRule) -> PolicyRule {
    let mut seg_caps = BTreeMap::new();
    for seg in [Segment::Eq, Segment::Fut, Segment::Opt, Segment::Com] {
        match (
            a.capital.max_segment_allocation_paise.get(&seg),
            b.capital.max_segment_allocation_paise.get(&seg),
        ) {
            (Some(x), Some(y)) => {
                seg_caps.insert(seg, Paise(x.0.min(y.0)));
            }
            (Some(x), None) | (None, Some(x)) => {
                seg_caps.insert(seg, *x);
            }
            (None, None) => {}
        }
    }

    let mut regime_mults = BTreeMap::new();
    for k in a
        .risk
        .regime_multipliers
        .keys()
        .chain(b.risk.regime_multipliers.keys())
    {
        let ma = a.risk.regime_multipliers.get(k).copied().unwrap_or(10_000);
        let mb = b.risk.regime_multipliers.get(k).copied().unwrap_or(10_000);
        regime_mults.insert(*k, ma.min(mb));
    }

    PolicyRule {
        capital: CapitalPolicy {
            backtest_initial_capital_paise: Paise(
                a.capital
                    .backtest_initial_capital_paise
                    .0
                    .min(b.capital.backtest_initial_capital_paise.0),
            ),
            optional_max_deploy_cap_paise: intersect_optional_cap(
                a.capital.optional_max_deploy_cap_paise,
                b.capital.optional_max_deploy_cap_paise,
            ),
            max_candidate_ideas_per_broker: a
                .capital
                .max_candidate_ideas_per_broker
                .min(b.capital.max_candidate_ideas_per_broker),
            min_conviction_bps: a
                .capital
                .min_conviction_bps
                .max(b.capital.min_conviction_bps),
            max_pairwise_corr_bps: a
                .capital
                .max_pairwise_corr_bps
                .min(b.capital.max_pairwise_corr_bps),
            max_broker_allocation_paise: Paise(
                a.capital
                    .max_broker_allocation_paise
                    .0
                    .min(b.capital.max_broker_allocation_paise.0),
            ),
            max_strategy_allocation_paise: Paise(
                a.capital
                    .max_strategy_allocation_paise
                    .0
                    .min(b.capital.max_strategy_allocation_paise.0),
            ),
            max_segment_allocation_paise: seg_caps,
            min_free_cash_buffer_bps: a
                .capital
                .min_free_cash_buffer_bps
                .max(b.capital.min_free_cash_buffer_bps),
            capital_base_mode: intersect_capital_base_mode(
                a.capital.capital_base_mode,
                b.capital.capital_base_mode,
            ),
            max_single_order_notional: Paise(
                a.capital
                    .max_single_order_notional
                    .0
                    .min(b.capital.max_single_order_notional.0),
            ),
        },
        risk: RiskLossPolicy {
            max_risk_per_trade_paise: Paise(
                a.risk
                    .max_risk_per_trade_paise
                    .0
                    .min(b.risk.max_risk_per_trade_paise.0),
            ),
            max_risk_per_trade_bps: a
                .risk
                .max_risk_per_trade_bps
                .min(b.risk.max_risk_per_trade_bps),
            max_daily_loss_paise: Paise(
                a.risk
                    .max_daily_loss_paise
                    .0
                    .min(b.risk.max_daily_loss_paise.0),
            ),
            max_daily_loss_bps: a.risk.max_daily_loss_bps.min(b.risk.max_daily_loss_bps),
            max_weekly_loss_paise: Paise(
                a.risk
                    .max_weekly_loss_paise
                    .0
                    .min(b.risk.max_weekly_loss_paise.0),
            ),
            max_monthly_loss_paise: Paise(
                a.risk
                    .max_monthly_loss_paise
                    .0
                    .min(b.risk.max_monthly_loss_paise.0),
            ),
            max_trailing_drawdown_bps: a
                .risk
                .max_trailing_drawdown_bps
                .min(b.risk.max_trailing_drawdown_bps),
            consec_loss_cooloff_trigger: a
                .risk
                .consec_loss_cooloff_trigger
                .min(b.risk.consec_loss_cooloff_trigger),
            consec_loss_cooloff_secs: a
                .risk
                .consec_loss_cooloff_secs
                .max(b.risk.consec_loss_cooloff_secs),
            cooloff_eod_after_triggers: a
                .risk
                .cooloff_eod_after_triggers
                .min(b.risk.cooloff_eod_after_triggers),
            max_overnight_exposure_paise: Paise(
                a.risk
                    .max_overnight_exposure_paise
                    .0
                    .min(b.risk.max_overnight_exposure_paise.0),
            ),
            max_naked_short_notional: Paise(
                a.risk
                    .max_naked_short_notional
                    .0
                    .min(b.risk.max_naked_short_notional.0),
            ),
            // Stricter escalation wins (`true` flattens vs `false` halts new entries).
            hard_loss_triggers_flatten: a.risk.hard_loss_triggers_flatten
                || b.risk.hard_loss_triggers_flatten,
            drawdown_step_down: intersect_drawdown_ladders(
                &a.risk.drawdown_step_down,
                &b.risk.drawdown_step_down,
            ),
            regime_multipliers: regime_mults,
        },
        behavior: TradeBehaviorPolicy {
            max_entries_per_day: a
                .behavior
                .max_entries_per_day
                .min(b.behavior.max_entries_per_day),
            max_total_orders_per_day: a
                .behavior
                .max_total_orders_per_day
                .min(b.behavior.max_total_orders_per_day),
            max_entries_per_hour: a
                .behavior
                .max_entries_per_hour
                .min(b.behavior.max_entries_per_hour),
            max_concurrent_positions: a
                .behavior
                .max_concurrent_positions
                .min(b.behavior.max_concurrent_positions),
            allowed_entry_windows_ist: intersect_time_windows(
                &a.behavior.allowed_entry_windows_ist,
                &b.behavior.allowed_entry_windows_ist,
            ),
            allowed_segments: a
                .behavior
                .allowed_segments
                .intersection(&b.behavior.allowed_segments)
                .copied()
                .collect(),
            allow_naked_short_expiry_day: a.behavior.allow_naked_short_expiry_day
                && b.behavior.allow_naked_short_expiry_day,
            allow_naked_short_non_expiry: a.behavior.allow_naked_short_non_expiry
                && b.behavior.allow_naked_short_non_expiry,
            allow_overnight_short_options: a.behavior.allow_overnight_short_options
                && b.behavior.allow_overnight_short_options,
            instrument_allowlist: intersect_optional_allowlist(
                &a.behavior.instrument_allowlist,
                &b.behavior.instrument_allowlist,
            ),
            instrument_blocklist: a
                .behavior
                .instrument_blocklist
                .union(&b.behavior.instrument_blocklist)
                .cloned()
                .collect(),
            underlying_blocklist: a
                .behavior
                .underlying_blocklist
                .union(&b.behavior.underlying_blocklist)
                .cloned()
                .collect(),
            min_l5_top5_qty: a.behavior.min_l5_top5_qty.max(b.behavior.min_l5_top5_qty),
            max_l5_spread_bps: a
                .behavior
                .max_l5_spread_bps
                .min(b.behavior.max_l5_spread_bps),
        },
        autonomy: AutonomyPolicy {
            execution_mode: min_autonomy(a.autonomy.execution_mode, b.autonomy.execution_mode),
            auto_execute_max_notional: Paise(
                a.autonomy
                    .auto_execute_max_notional
                    .0
                    .min(b.autonomy.auto_execute_max_notional.0),
            ),
            action_center_approval_ttl_secs: a
                .autonomy
                .action_center_approval_ttl_secs
                .min(b.autonomy.action_center_approval_ttl_secs),
            allow_pyramiding_auto: a.autonomy.allow_pyramiding_auto
                && b.autonomy.allow_pyramiding_auto,
        },
        research: ResearchBudgetPolicy {
            max_daily_trials: a.research.max_daily_trials.min(b.research.max_daily_trials),
            max_daily_llm_spend_paise: Paise(
                a.research
                    .max_daily_llm_spend_paise
                    .0
                    .min(b.research.max_daily_llm_spend_paise.0),
            ),
            min_candidate_sharpe_bps: a
                .research
                .min_candidate_sharpe_bps
                .max(b.research.min_candidate_sharpe_bps),
            min_candidate_trades: a
                .research
                .min_candidate_trades
                .max(b.research.min_candidate_trades),
            max_candidate_dd_bps: a
                .research
                .max_candidate_dd_bps
                .min(b.research.max_candidate_dd_bps),
        },
    }
}

const fn min_autonomy(a: AutonomyMode, b: AutonomyMode) -> AutonomyMode {
    if (a as u8) <= (b as u8) { a } else { b }
}

/// Flat, immutable, cache-warm table of pre-compiled `Strictest-Wins` rules (`0` hot-path allocs).
#[derive(Clone, Debug)]
pub struct EffectivePolicyTable {
    policy_version: u64,
    policy_hash: [u8; 32],
    base_effective: EffectiveRule,
    by_broker: Vec<(BrokerId, EffectiveRule)>,
    by_strategy: Vec<(u32, EffectiveRule)>,
    by_pair: Vec<((BrokerId, u32), EffectiveRule)>,
}

impl EffectivePolicyTable {
    /// Compile `P_C03 ∩ P_Global ∩ P_Broker ∩ P_Strategy` into a flat sorted lookup table.
    #[must_use]
    pub fn compile(c03: &RmsBaselinePolicy, policy: &PolicySet) -> Self {
        let global_eff = intersect_rules(&c03.baseline, &policy.global);

        let mut by_broker = Vec::new();
        for (broker, b_rule) in &policy.by_broker {
            by_broker.push((
                *broker,
                EffectiveRule {
                    rule: intersect_rules(&global_eff, b_rule),
                },
            ));
        }

        let mut by_strategy = Vec::new();
        for (strat, s_rule) in &policy.by_strategy {
            by_strategy.push((
                *strat,
                EffectiveRule {
                    rule: intersect_rules(&global_eff, s_rule),
                },
            ));
        }

        let mut by_pair = Vec::new();
        for (broker, b_eff) in &by_broker {
            for (strat, s_rule) in &policy.by_strategy {
                by_pair.push((
                    (*broker, *strat),
                    EffectiveRule {
                        rule: intersect_rules(&b_eff.rule, s_rule),
                    },
                ));
            }
        }

        Self {
            policy_version: policy.version,
            policy_hash: policy.policy_hash,
            base_effective: EffectiveRule { rule: global_eff },
            by_broker,
            by_strategy,
            by_pair,
        }
    }

    /// Active compiled policy version.
    #[must_use]
    pub const fn policy_version(&self) -> u64 {
        self.policy_version
    }

    /// Active compiled BLAKE3 policy hash.
    #[must_use]
    pub const fn policy_hash(&self) -> [u8; 32] {
        self.policy_hash
    }

    /// Global `P_C03 ∩ P_Global` rule.
    #[must_use]
    pub const fn base_rule(&self) -> &EffectiveRule {
        &self.base_effective
    }

    /// Zero-allocation O(log N) lookup of the exact 4-layer intersected rule for `(broker, strategy)`.
    #[must_use]
    pub fn lookup(&self, broker: BrokerId, strategy_id: u32) -> &EffectiveRule {
        if let Ok(idx) = self
            .by_pair
            .binary_search_by_key(&(broker, strategy_id), |(k, _)| *k)
        {
            return &self.by_pair[idx].1;
        }
        if let Ok(idx) = self.by_broker.binary_search_by_key(&broker, |(k, _)| *k) {
            return &self.by_broker[idx].1;
        }
        if let Ok(idx) = self
            .by_strategy
            .binary_search_by_key(&strategy_id, |(k, _)| *k)
        {
            return &self.by_strategy[idx].1;
        }
        &self.base_effective
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn strictest_wins_intersects_all_four_layers_cleanly() {
        let mut policy = PolicySet::default_constitution();
        let mut broker_rule = policy.global.clone();
        broker_rule.capital.max_single_order_notional = Paise(30_000_000);
        broker_rule.behavior.max_l5_spread_bps = 18;
        broker_rule
            .behavior
            .underlying_blocklist
            .insert("SUZLON".to_string());
        broker_rule.behavior.allowed_entry_windows_ist = vec![TimeWindowIst {
            start_sec_ist: 34_200, // 09:30
            end_sec_ist: 54_000,   // 15:00
        }];
        policy.by_broker.insert(BrokerId::Dhan, broker_rule);

        let mut strat_rule = policy.global.clone();
        strat_rule.risk.max_daily_loss_paise = Paise(2_000_000);
        strat_rule.capital.min_free_cash_buffer_bps = 3_000;
        strat_rule.autonomy.execution_mode = AutonomyMode::SemiAuto;
        policy.by_strategy.insert(42, strat_rule);
        policy = policy.with_computed_hash();

        let table = EffectivePolicyTable::compile(&RmsBaselinePolicy::default(), &policy);
        let eff = table.lookup(BrokerId::Dhan, 42);

        assert_eq!(
            eff.rule.capital.max_single_order_notional,
            Paise(30_000_000)
        );
        assert_eq!(eff.rule.risk.max_daily_loss_paise, Paise(2_000_000));
        assert_eq!(eff.rule.capital.min_free_cash_buffer_bps, 3_000);
        assert_eq!(eff.rule.behavior.max_l5_spread_bps, 18);
        assert_eq!(eff.rule.autonomy.execution_mode, AutonomyMode::SemiAuto);
        assert!(eff.rule.behavior.underlying_blocklist.contains("SUZLON"));
        assert!(eff.rule.behavior.underlying_blocklist.contains("IDEA"));
        assert_eq!(
            eff.rule.behavior.allowed_entry_windows_ist,
            vec![TimeWindowIst {
                start_sec_ist: 34_200,
                end_sec_ist: 53_100,
            }]
        );
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]

        #[test]
        fn strictest_wins_is_commutative_associative_and_idempotent(
            cap_a in 1_000_000_i64..500_000_000,
            cap_b in 1_000_000_i64..500_000_000,
            cap_c in 1_000_000_i64..500_000_000,
            buf_a in 500_u16..9_000,
            buf_b in 500_u16..9_000,
            buf_c in 500_u16..9_000,
            spread_a in 1_u16..500,
            spread_b in 1_u16..500,
            spread_c in 1_u16..500,
            auto_a in 0_u8..4,
            auto_b in 0_u8..4,
            auto_c in 0_u8..4,
        ) {
            let mode = |m: u8| match m {
                0 => AutonomyMode::ShadowOnly,
                1 => AutonomyMode::PaperOnly,
                2 => AutonomyMode::SemiAuto,
                _ => AutonomyMode::Auto,
            };
            let base = PolicySet::default_constitution().global;
            let mut ra = base.clone();
            ra.capital.max_single_order_notional = Paise(cap_a);
            ra.capital.min_free_cash_buffer_bps = buf_a;
            ra.behavior.max_l5_spread_bps = spread_a;
            ra.autonomy.execution_mode = mode(auto_a);

            let mut rb = base.clone();
            rb.capital.max_single_order_notional = Paise(cap_b);
            rb.capital.min_free_cash_buffer_bps = buf_b;
            rb.behavior.max_l5_spread_bps = spread_b;
            rb.autonomy.execution_mode = mode(auto_b);

            let mut rc = base;
            rc.capital.max_single_order_notional = Paise(cap_c);
            rc.capital.min_free_cash_buffer_bps = buf_c;
            rc.behavior.max_l5_spread_bps = spread_c;
            rc.autonomy.execution_mode = mode(auto_c);

            // Commutative: a ∩ b == b ∩ a
            prop_assert_eq!(intersect_rules(&ra, &rb), intersect_rules(&rb, &ra));
            // Idempotent: a ∩ a == a
            prop_assert_eq!(intersect_rules(&ra, &ra), ra.clone());
            // Associative: (a ∩ b) ∩ c == a ∩ (b ∩ c)
            prop_assert_eq!(
                intersect_rules(&intersect_rules(&ra, &rb), &rc),
                intersect_rules(&ra, &intersect_rules(&rb, &rc))
            );
        }
    }
}
