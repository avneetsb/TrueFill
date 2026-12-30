//! Deterministic field-by-field Anti-Tilt `is_loosening(old, new) -> LooseningReport` comparator
//! (`tf-p2-f3-t4`, `FR-C16-05`).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use tf_core::Segment;

use crate::intersect::intersect_rules;
use crate::schema::{DrawdownTier, PolicyRule, PolicySet, TimeWindowIst};

/// Single field-level policy relaxation flagged by [`is_loosening`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LooseningViolation {
    /// Scope where loosening occurred (`"global"`, `"broker:1"`, `"strategy:42"`).
    pub scope: String,
    /// Dot-delimited field path.
    pub field_path: String,
    /// Previous stricter value.
    pub old_value: String,
    /// Proposed looser value.
    pub new_value: String,
}

/// Complete report returned by [`is_loosening`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LooseningReport {
    /// True iff at least one field loosened relative to the active policy.
    pub is_loosening: bool,
    /// Exhaustive list of detected relaxations.
    pub violations: Vec<LooseningViolation>,
}

fn push_v(
    out: &mut Vec<LooseningViolation>,
    scope: &str,
    field: &str,
    old_val: impl ToString,
    new_val: impl ToString,
) {
    out.push(LooseningViolation {
        scope: scope.to_string(),
        field_path: field.to_string(),
        old_value: old_val.to_string(),
        new_value: new_val.to_string(),
    });
}

fn windows_widened(old: &[TimeWindowIst], new: &[TimeWindowIst]) -> bool {
    // Every half-open interval [ns, ne) in `new` must be completely covered by `old`.
    for nw in new {
        let mut cursor = nw.start_sec_ist;
        for ow in old {
            if ow.end_sec_ist <= cursor {
                continue;
            }
            if ow.start_sec_ist > cursor {
                return true;
            }
            cursor = cursor.max(ow.end_sec_ist);
            if cursor >= nw.end_sec_ist {
                break;
            }
        }
        if cursor < nw.end_sec_ist {
            return true;
        }
    }
    false
}

fn eval_dd_mult(ladder: &[DrawdownTier], dd_bps: u16) -> u16 {
    let mut mult = 10_000_u16;
    for t in ladder {
        if dd_bps >= t.drawdown_bps {
            mult = mult.min(t.size_multiplier_bps);
        }
    }
    mult
}

fn drawdown_ladder_loosened(old: &[DrawdownTier], new: &[DrawdownTier]) -> bool {
    let mut pts = BTreeSet::new();
    pts.insert(0_u16);
    for t in old {
        pts.insert(t.drawdown_bps);
    }
    for t in new {
        pts.insert(t.drawdown_bps);
    }
    pts.into_iter()
        .any(|dd| eval_dd_mult(new, dd) > eval_dd_mult(old, dd))
}

fn compare_rules(
    scope: &str,
    old: &PolicyRule,
    new: &PolicyRule,
    out: &mut Vec<LooseningViolation>,
) {
    // 1. CapitalPolicy
    let (oc, nc) = (&old.capital, &new.capital);
    if nc.backtest_initial_capital_paise > oc.backtest_initial_capital_paise {
        push_v(
            out,
            scope,
            "capital.backtest_initial_capital_paise",
            oc.backtest_initial_capital_paise.0,
            nc.backtest_initial_capital_paise.0,
        );
    }
    match (
        oc.optional_max_deploy_cap_paise,
        nc.optional_max_deploy_cap_paise,
    ) {
        (Some(o), None) => push_v(
            out,
            scope,
            "capital.optional_max_deploy_cap_paise",
            o.0,
            "None",
        ),
        (Some(o), Some(n)) if n > o => {
            push_v(
                out,
                scope,
                "capital.optional_max_deploy_cap_paise",
                o.0,
                n.0,
            );
        }
        _ => {}
    }
    if nc.max_candidate_ideas_per_broker > oc.max_candidate_ideas_per_broker {
        push_v(
            out,
            scope,
            "capital.max_candidate_ideas_per_broker",
            oc.max_candidate_ideas_per_broker,
            nc.max_candidate_ideas_per_broker,
        );
    }
    if nc.min_conviction_bps < oc.min_conviction_bps {
        push_v(
            out,
            scope,
            "capital.min_conviction_bps",
            oc.min_conviction_bps,
            nc.min_conviction_bps,
        );
    }
    if nc.max_pairwise_corr_bps > oc.max_pairwise_corr_bps {
        push_v(
            out,
            scope,
            "capital.max_pairwise_corr_bps",
            oc.max_pairwise_corr_bps,
            nc.max_pairwise_corr_bps,
        );
    }
    if nc.max_broker_allocation_paise > oc.max_broker_allocation_paise {
        push_v(
            out,
            scope,
            "capital.max_broker_allocation_paise",
            oc.max_broker_allocation_paise.0,
            nc.max_broker_allocation_paise.0,
        );
    }
    if nc.max_strategy_allocation_paise > oc.max_strategy_allocation_paise {
        push_v(
            out,
            scope,
            "capital.max_strategy_allocation_paise",
            oc.max_strategy_allocation_paise.0,
            nc.max_strategy_allocation_paise.0,
        );
    }
    for seg in [Segment::Eq, Segment::Fut, Segment::Opt, Segment::Com] {
        match (
            oc.max_segment_allocation_paise.get(&seg),
            nc.max_segment_allocation_paise.get(&seg),
        ) {
            (Some(o), None) => push_v(
                out,
                scope,
                &format!("capital.max_segment_allocation_paise.{seg}"),
                o.0,
                "None",
            ),
            (Some(o), Some(n)) if n > o => push_v(
                out,
                scope,
                &format!("capital.max_segment_allocation_paise.{seg}"),
                o.0,
                n.0,
            ),
            _ => {}
        }
    }
    if nc.min_free_cash_buffer_bps < oc.min_free_cash_buffer_bps {
        push_v(
            out,
            scope,
            "capital.min_free_cash_buffer_bps",
            oc.min_free_cash_buffer_bps,
            nc.min_free_cash_buffer_bps,
        );
    }
    if (nc.capital_base_mode as u8) > (oc.capital_base_mode as u8) {
        push_v(
            out,
            scope,
            "capital.capital_base_mode",
            format!("{:?}", oc.capital_base_mode),
            format!("{:?}", nc.capital_base_mode),
        );
    }
    if nc.max_single_order_notional > oc.max_single_order_notional {
        push_v(
            out,
            scope,
            "capital.max_single_order_notional",
            oc.max_single_order_notional.0,
            nc.max_single_order_notional.0,
        );
    }

    // 2. RiskLossPolicy
    let (or, nr) = (&old.risk, &new.risk);
    if nr.max_risk_per_trade_paise > or.max_risk_per_trade_paise {
        push_v(
            out,
            scope,
            "risk.max_risk_per_trade_paise",
            or.max_risk_per_trade_paise.0,
            nr.max_risk_per_trade_paise.0,
        );
    }
    if nr.max_risk_per_trade_bps > or.max_risk_per_trade_bps {
        push_v(
            out,
            scope,
            "risk.max_risk_per_trade_bps",
            or.max_risk_per_trade_bps,
            nr.max_risk_per_trade_bps,
        );
    }
    if nr.max_daily_loss_paise > or.max_daily_loss_paise {
        push_v(
            out,
            scope,
            "risk.max_daily_loss_paise",
            or.max_daily_loss_paise.0,
            nr.max_daily_loss_paise.0,
        );
    }
    if nr.max_daily_loss_bps > or.max_daily_loss_bps {
        push_v(
            out,
            scope,
            "risk.max_daily_loss_bps",
            or.max_daily_loss_bps,
            nr.max_daily_loss_bps,
        );
    }
    if nr.max_weekly_loss_paise > or.max_weekly_loss_paise {
        push_v(
            out,
            scope,
            "risk.max_weekly_loss_paise",
            or.max_weekly_loss_paise.0,
            nr.max_weekly_loss_paise.0,
        );
    }
    if nr.max_monthly_loss_paise > or.max_monthly_loss_paise {
        push_v(
            out,
            scope,
            "risk.max_monthly_loss_paise",
            or.max_monthly_loss_paise.0,
            nr.max_monthly_loss_paise.0,
        );
    }
    if nr.max_trailing_drawdown_bps > or.max_trailing_drawdown_bps {
        push_v(
            out,
            scope,
            "risk.max_trailing_drawdown_bps",
            or.max_trailing_drawdown_bps,
            nr.max_trailing_drawdown_bps,
        );
    }
    if nr.consec_loss_cooloff_trigger > or.consec_loss_cooloff_trigger {
        push_v(
            out,
            scope,
            "risk.consec_loss_cooloff_trigger",
            or.consec_loss_cooloff_trigger,
            nr.consec_loss_cooloff_trigger,
        );
    }
    if nr.consec_loss_cooloff_secs < or.consec_loss_cooloff_secs {
        push_v(
            out,
            scope,
            "risk.consec_loss_cooloff_secs",
            or.consec_loss_cooloff_secs,
            nr.consec_loss_cooloff_secs,
        );
    }
    if nr.cooloff_eod_after_triggers > or.cooloff_eod_after_triggers {
        push_v(
            out,
            scope,
            "risk.cooloff_eod_after_triggers",
            or.cooloff_eod_after_triggers,
            nr.cooloff_eod_after_triggers,
        );
    }
    if nr.max_overnight_exposure_paise > or.max_overnight_exposure_paise {
        push_v(
            out,
            scope,
            "risk.max_overnight_exposure_paise",
            or.max_overnight_exposure_paise.0,
            nr.max_overnight_exposure_paise.0,
        );
    }
    if nr.max_naked_short_notional > or.max_naked_short_notional {
        push_v(
            out,
            scope,
            "risk.max_naked_short_notional",
            or.max_naked_short_notional.0,
            nr.max_naked_short_notional.0,
        );
    }
    if or.hard_loss_triggers_flatten && !nr.hard_loss_triggers_flatten {
        push_v(out, scope, "risk.hard_loss_triggers_flatten", true, false);
    }
    if drawdown_ladder_loosened(&or.drawdown_step_down, &nr.drawdown_step_down) {
        push_v(
            out,
            scope,
            "risk.drawdown_step_down",
            format!("{:?}", or.drawdown_step_down),
            format!("{:?}", nr.drawdown_step_down),
        );
    }
    for reg_id in or
        .regime_multipliers
        .keys()
        .chain(nr.regime_multipliers.keys())
        .copied()
        .collect::<BTreeSet<_>>()
    {
        let ov = or
            .regime_multipliers
            .get(&reg_id)
            .copied()
            .unwrap_or(10_000);
        let nv = nr
            .regime_multipliers
            .get(&reg_id)
            .copied()
            .unwrap_or(10_000);
        if nv > ov {
            push_v(
                out,
                scope,
                &format!("risk.regime_multipliers.{reg_id}"),
                ov,
                nv,
            );
        }
    }

    // 3. TradeBehaviorPolicy
    let (ob, nb) = (&old.behavior, &new.behavior);
    if nb.max_entries_per_day > ob.max_entries_per_day {
        push_v(
            out,
            scope,
            "behavior.max_entries_per_day",
            ob.max_entries_per_day,
            nb.max_entries_per_day,
        );
    }
    if nb.max_total_orders_per_day > ob.max_total_orders_per_day {
        push_v(
            out,
            scope,
            "behavior.max_total_orders_per_day",
            ob.max_total_orders_per_day,
            nb.max_total_orders_per_day,
        );
    }
    if nb.max_entries_per_hour > ob.max_entries_per_hour {
        push_v(
            out,
            scope,
            "behavior.max_entries_per_hour",
            ob.max_entries_per_hour,
            nb.max_entries_per_hour,
        );
    }
    if nb.max_concurrent_positions > ob.max_concurrent_positions {
        push_v(
            out,
            scope,
            "behavior.max_concurrent_positions",
            ob.max_concurrent_positions,
            nb.max_concurrent_positions,
        );
    }
    if windows_widened(&ob.allowed_entry_windows_ist, &nb.allowed_entry_windows_ist) {
        push_v(
            out,
            scope,
            "behavior.allowed_entry_windows_ist",
            format!("{:?}", ob.allowed_entry_windows_ist),
            format!("{:?}", nb.allowed_entry_windows_ist),
        );
    }
    if !nb.allowed_segments.is_subset(&ob.allowed_segments) {
        push_v(
            out,
            scope,
            "behavior.allowed_segments",
            format!("{:?}", ob.allowed_segments),
            format!("{:?}", nb.allowed_segments),
        );
    }
    if !ob.allow_naked_short_expiry_day && nb.allow_naked_short_expiry_day {
        push_v(
            out,
            scope,
            "behavior.allow_naked_short_expiry_day",
            false,
            true,
        );
    }
    if !ob.allow_naked_short_non_expiry && nb.allow_naked_short_non_expiry {
        push_v(
            out,
            scope,
            "behavior.allow_naked_short_non_expiry",
            false,
            true,
        );
    }
    if !ob.allow_overnight_short_options && nb.allow_overnight_short_options {
        push_v(
            out,
            scope,
            "behavior.allow_overnight_short_options",
            false,
            true,
        );
    }
    match (&ob.instrument_allowlist, &nb.instrument_allowlist) {
        (Some(o), None) => push_v(
            out,
            scope,
            "behavior.instrument_allowlist",
            format!("{} instruments", o.len()),
            "ALL",
        ),
        (Some(o), Some(n)) if !n.is_subset(o) => push_v(
            out,
            scope,
            "behavior.instrument_allowlist",
            format!("{} instruments", o.len()),
            format!("{} instruments (widened)", n.len()),
        ),
        _ => {}
    }
    if !ob.instrument_blocklist.is_subset(&nb.instrument_blocklist) {
        push_v(
            out,
            scope,
            "behavior.instrument_blocklist",
            format!("{} blocked", ob.instrument_blocklist.len()),
            format!("{} blocked (removed entry)", nb.instrument_blocklist.len()),
        );
    }
    if !ob.underlying_blocklist.is_subset(&nb.underlying_blocklist) {
        push_v(
            out,
            scope,
            "behavior.underlying_blocklist",
            format!("{:?}", ob.underlying_blocklist),
            format!("{:?}", nb.underlying_blocklist),
        );
    }
    if nb.min_l5_top5_qty < ob.min_l5_top5_qty {
        push_v(
            out,
            scope,
            "behavior.min_l5_top5_qty",
            ob.min_l5_top5_qty,
            nb.min_l5_top5_qty,
        );
    }
    if nb.max_l5_spread_bps > ob.max_l5_spread_bps {
        push_v(
            out,
            scope,
            "behavior.max_l5_spread_bps",
            ob.max_l5_spread_bps,
            nb.max_l5_spread_bps,
        );
    }

    // 4. AutonomyPolicy
    let (oa, na) = (&old.autonomy, &new.autonomy);
    if na.execution_mode > oa.execution_mode {
        push_v(
            out,
            scope,
            "autonomy.execution_mode",
            format!("{:?}", oa.execution_mode),
            format!("{:?}", na.execution_mode),
        );
    }
    if na.auto_execute_max_notional > oa.auto_execute_max_notional {
        push_v(
            out,
            scope,
            "autonomy.auto_execute_max_notional",
            oa.auto_execute_max_notional.0,
            na.auto_execute_max_notional.0,
        );
    }
    if na.action_center_approval_ttl_secs > oa.action_center_approval_ttl_secs {
        push_v(
            out,
            scope,
            "autonomy.action_center_approval_ttl_secs",
            oa.action_center_approval_ttl_secs,
            na.action_center_approval_ttl_secs,
        );
    }
    if !oa.allow_pyramiding_auto && na.allow_pyramiding_auto {
        push_v(out, scope, "autonomy.allow_pyramiding_auto", false, true);
    }

    // 5. ResearchBudgetPolicy
    let (ore, nre) = (&old.research, &new.research);
    if nre.max_daily_trials > ore.max_daily_trials {
        push_v(
            out,
            scope,
            "research.max_daily_trials",
            ore.max_daily_trials,
            nre.max_daily_trials,
        );
    }
    if nre.max_daily_llm_spend_paise > ore.max_daily_llm_spend_paise {
        push_v(
            out,
            scope,
            "research.max_daily_llm_spend_paise",
            ore.max_daily_llm_spend_paise.0,
            nre.max_daily_llm_spend_paise.0,
        );
    }
    if nre.min_candidate_sharpe_bps < ore.min_candidate_sharpe_bps {
        push_v(
            out,
            scope,
            "research.min_candidate_sharpe_bps",
            ore.min_candidate_sharpe_bps,
            nre.min_candidate_sharpe_bps,
        );
    }
    if nre.min_candidate_trades < ore.min_candidate_trades {
        push_v(
            out,
            scope,
            "research.min_candidate_trades",
            ore.min_candidate_trades,
            nre.min_candidate_trades,
        );
    }
    if nre.max_candidate_dd_bps > ore.max_candidate_dd_bps {
        push_v(
            out,
            scope,
            "research.max_candidate_dd_bps",
            ore.max_candidate_dd_bps,
            nre.max_candidate_dd_bps,
        );
    }
}

/// Pure, side-effect-free field-by-field comparator powering the Anti-Tilt Lock (`FR-C16-05`).
///
/// Compares `anti_tilt_enabled`, `global`, and the effective intersected rules across all broker
/// and strategy keys in `old ∪ new`, guaranteeing deleted stricter overrides (`EC-C16-03`) are
/// detected with zero false negatives.
#[must_use]
pub fn is_loosening(old: &PolicySet, new: &PolicySet) -> LooseningReport {
    let mut violations = Vec::new();

    if old.anti_tilt_enabled && !new.anti_tilt_enabled {
        push_v(&mut violations, "global", "anti_tilt_enabled", true, false);
    }

    compare_rules("global", &old.global, &new.global, &mut violations);

    let broker_keys: BTreeSet<_> = old
        .by_broker
        .keys()
        .chain(new.by_broker.keys())
        .copied()
        .collect();
    for b in broker_keys {
        let old_eff = old
            .by_broker
            .get(&b)
            .map_or_else(|| old.global.clone(), |r| intersect_rules(&old.global, r));
        let new_eff = new
            .by_broker
            .get(&b)
            .map_or_else(|| new.global.clone(), |r| intersect_rules(&new.global, r));
        compare_rules(
            &format!("broker:{}", b as u8),
            &old_eff,
            &new_eff,
            &mut violations,
        );
    }

    let strat_keys: BTreeSet<_> = old
        .by_strategy
        .keys()
        .chain(new.by_strategy.keys())
        .copied()
        .collect();
    for s in strat_keys {
        let old_eff = old
            .by_strategy
            .get(&s)
            .map_or_else(|| old.global.clone(), |r| intersect_rules(&old.global, r));
        let new_eff = new
            .by_strategy
            .get(&s)
            .map_or_else(|| new.global.clone(), |r| intersect_rules(&new.global, r));
        compare_rules(
            &format!("strategy:{s}"),
            &old_eff,
            &new_eff,
            &mut violations,
        );
    }

    LooseningReport {
        is_loosening: !violations.is_empty(),
        violations,
    }
}
