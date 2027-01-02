//! Pure historical decision ledger decision stream dry-run simulator (`tf-p2-f3-t5`).
//!
//! Decoupled behind [`DecisionRecordSource`] so Phase 3 decision ledger (`m0016`) plugs in with zero API break.

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, OrderIntent, Paise, Price, Segment};

use crate::anti_tilt::{LooseningReport, is_loosening};
use crate::evaluator::{ConstraintDecision, OrderEvalCtx, evaluate_order_intent};
use crate::intersect::{EffectivePolicyTable, RmsBaselinePolicy};
use crate::runtime_state::PolicyRuntimeState;
use crate::schema::PolicySet;
use crate::validate::{PolicyValidationError, ShadowedRuleWarning};

/// Single historical decision record fetched from decision ledger (`m0016`) or an in-memory test fixture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoricalDecisionRow {
    /// Decision identifier string (UUIDv7).
    pub decision_id: String,
    /// Trading day offset (`1..=365`).
    pub days_ago: u16,
    /// Strategy identifier.
    pub strategy_id: u32,
    /// Broker venue.
    pub broker_id: BrokerId,
    /// Segment.
    pub segment: Segment,
    /// Canonical instrument label.
    pub instrument_label: String,
    /// Uppercase underlying symbol.
    pub underlying_symbol: String,
    /// Semantic order intent.
    pub intent: OrderIntent,
    /// Requested quantity.
    pub qty: u32,
    /// Market rules contract lot size.
    pub lot_size: u32,
    /// Reference price in `1e-4` INR.
    pub limit_price: Price,
    /// Estimated risk per unit in paise.
    pub risk_per_unit_paise: Paise,
    /// Open position quantity prior to signal.
    pub current_open_pos_qty: i32,
    /// Top-of-book L5 bid in `1e-4` INR.
    pub l5_bid0: Price,
    /// Top-of-book L5 ask in `1e-4` INR.
    pub l5_ask0: Price,
    /// Opposing L5 depth quantity.
    pub l5_opposing_top5_qty: u32,
    /// Projected free cash bps.
    pub projected_free_cash_bps: u16,
    /// IST second of day.
    pub ist_sec_of_day: u32,
    /// Conviction score in bps.
    pub conviction_bps: u16,
    /// Pairwise correlation in bps.
    pub pairwise_corr_bps: u16,
    /// Deterministic UTC ns timestamp.
    pub ts_ns: i64,
    /// True if trade actually executed under baseline policy.
    pub was_executed: bool,
    /// Realized net PnL in paise (or counterfactual PnL for skipped signals).
    pub realized_pnl_paise: Paise,
}

/// Read-only source of historical decision ledger decisions for dry-run policy simulation.
pub trait DecisionRecordSource: Send + Sync {
    /// Load historical decision rows within the past `lookback_days` trading days.
    fn load_decisions(&self, lookback_days: u16) -> Vec<HistoricalDecisionRow>;
}

/// Default pre-Phase-3 empty decision source returning a clean zero-row summary before decision ledger lands.
#[derive(Clone, Copy, Debug, Default)]
pub struct EmptyDecisionRecordSource;

impl DecisionRecordSource for EmptyDecisionRecordSource {
    fn load_decisions(&self, _lookback_days: u16) -> Vec<HistoricalDecisionRow> {
        Vec::new()
    }
}

/// In-memory historical decision source used in tests and deterministic simulations.
#[derive(Clone, Debug, Default)]
pub struct InMemoryDecisionRecordSource {
    /// Seeded historical decision rows.
    pub rows: Vec<HistoricalDecisionRow>,
}

impl DecisionRecordSource for InMemoryDecisionRecordSource {
    fn load_decisions(&self, lookback_days: u16) -> Vec<HistoricalDecisionRow> {
        self.rows
            .iter()
            .filter(|r| r.days_ago <= lookback_days)
            .cloned()
            .collect()
    }
}

/// Highlighted historical decision whose outcome changed under the candidate policy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpactedDecisionSummary {
    /// Decision identifier.
    pub decision_id: String,
    /// Canonical instrument label.
    pub instrument: String,
    /// Outcome under baseline policy.
    pub old_outcome: String,
    /// Outcome under candidate policy.
    pub new_outcome: String,
    /// Realized or counterfactual PnL in paise.
    pub realized_pnl_paise: Paise,
}

/// Complete policy engine dry-run diff report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyDryRunReport {
    /// Active baseline policy version.
    pub baseline_version: u64,
    /// Candidate policy version.
    pub candidate_version: u64,
    /// Evaluated lookback horizon (`1..=365`).
    pub lookback_days: u16,
    /// Count of previously executed trades analyzed.
    pub executed_trades_analyzed: u32,
    /// Count of previously skipped signals analyzed.
    pub skipped_signals_analyzed: u32,
    /// Previously executed trades that would now be blocked.
    pub trades_newly_blocked: u32,
    /// Previously executed trades that would now be quantity-clamped.
    pub trades_newly_clamped: u32,
    /// Previously executed trades that would now require Action Center approval.
    pub trades_newly_queued_approval: u32,
    /// Previously skipped signals that would now be allowed.
    pub skipped_signals_newly_allowed: u32,
    /// Projected exact net PnL change in paise (`-pnl` of newly blocked trades + `+pnl` of newly allowed).
    pub projected_net_pnl_delta_paise: Paise,
    /// Anti-Tilt loosening report comparing baseline -> candidate.
    pub loosening_report: LooseningReport,
    /// Shadowed broker/strategy override warnings on candidate.
    pub shadowed_warnings: Vec<ShadowedRuleWarning>,
    /// Top impacted decisions (up to 25).
    pub top_impacted_decisions: Vec<ImpactedDecisionSummary>,
}

/// Execute a pure deterministic historical dry-run comparing `candidate` against `baseline`.
pub fn run_policy_dry_run(
    baseline: &PolicySet,
    candidate: &PolicySet,
    rms: &RmsBaselinePolicy,
    lookback_days: u16,
    source: &dyn DecisionRecordSource,
) -> Result<PolicyDryRunReport, PolicyValidationError> {
    if !(1..=365).contains(&lookback_days) {
        return Err(PolicyValidationError::OutOfBounds {
            scope: "dry_run".to_string(),
            field: "lookback_days",
            detail: format!("got {lookback_days}, expected [1..=365]"),
        });
    }

    let shadowed_warnings = candidate.validate()?;
    let loosening_report = is_loosening(baseline, candidate);
    let cand_table = EffectivePolicyTable::compile(rms, candidate);
    let rows = source.load_decisions(lookback_days);
    let base_state =
        PolicyRuntimeState::new(candidate.global.capital.backtest_initial_capital_paise);

    let mut executed_trades_analyzed: u32 = 0;
    let mut skipped_signals_analyzed: u32 = 0;
    let mut trades_newly_blocked: u32 = 0;
    let mut trades_newly_clamped: u32 = 0;
    let mut trades_newly_queued_approval: u32 = 0;
    let mut skipped_signals_newly_allowed: u32 = 0;
    let mut pnl_delta_paise: i64 = 0;
    let mut impacted = Vec::new();

    for row in &rows {
        let eff = cand_table.lookup(row.broker_id, row.strategy_id);
        let ctx = OrderEvalCtx {
            strategy_id: row.strategy_id,
            broker_id: row.broker_id,
            segment: row.segment,
            instrument_id: None,
            underlying_symbol: &row.underlying_symbol,
            intent: row.intent,
            qty: row.qty,
            lot_size: row.lot_size,
            limit_price: row.limit_price,
            risk_per_unit_paise: row.risk_per_unit_paise,
            current_open_pos_qty: row.current_open_pos_qty,
            l5_bid0: row.l5_bid0,
            l5_ask0: row.l5_ask0,
            l5_opposing_top5_qty: row.l5_opposing_top5_qty,
            projected_free_cash_bps: row.projected_free_cash_bps,
            current_broker_alloc_paise: Paise(0),
            current_strategy_alloc_paise: Paise(0),
            current_segment_alloc_paise: Paise(0),
            broker_capital_age_ns: 0,
            is_naked_short_option: false,
            is_expiry_day: false,
            is_overnight_hold: false,
            ist_sec_of_day: row.ist_sec_of_day,
            conviction_bps: row.conviction_bps,
            pairwise_corr_bps: row.pairwise_corr_bps,
        };
        let decision = evaluate_order_intent(eff, &ctx, &base_state, row.ts_ns);

        if row.was_executed {
            executed_trades_analyzed = executed_trades_analyzed.saturating_add(1);
            match decision {
                ConstraintDecision::Allow => {}
                ConstraintDecision::Block { reason, .. } => {
                    trades_newly_blocked = trades_newly_blocked.saturating_add(1);
                    // Blocking a historical losing trade (-142500) improves net PnL by +142500.
                    pnl_delta_paise = pnl_delta_paise.saturating_sub(row.realized_pnl_paise.0);
                    if impacted.len() < 25 {
                        impacted.push(ImpactedDecisionSummary {
                            decision_id: row.decision_id.clone(),
                            instrument: row.instrument_label.clone(),
                            old_outcome: "EXECUTED".to_string(),
                            new_outcome: format!("BLOCKED:{reason:?}"),
                            realized_pnl_paise: row.realized_pnl_paise,
                        });
                    }
                }
                ConstraintDecision::ClampQty {
                    clamped_qty,
                    reason,
                } => {
                    trades_newly_clamped = trades_newly_clamped.saturating_add(1);
                    if row.qty > 0 {
                        let kept_pnl = (i128::from(row.realized_pnl_paise.0)
                            * i128::from(clamped_qty))
                            / i128::from(row.qty);
                        let delta = (kept_pnl as i64).saturating_sub(row.realized_pnl_paise.0);
                        pnl_delta_paise = pnl_delta_paise.saturating_add(delta);
                    }
                    if impacted.len() < 25 {
                        impacted.push(ImpactedDecisionSummary {
                            decision_id: row.decision_id.clone(),
                            instrument: row.instrument_label.clone(),
                            old_outcome: "EXECUTED".to_string(),
                            new_outcome: format!("CLAMPED:{clamped_qty}:{reason:?}"),
                            realized_pnl_paise: row.realized_pnl_paise,
                        });
                    }
                }
                ConstraintDecision::RequireApproval { .. } => {
                    trades_newly_queued_approval = trades_newly_queued_approval.saturating_add(1);
                    if impacted.len() < 25 {
                        impacted.push(ImpactedDecisionSummary {
                            decision_id: row.decision_id.clone(),
                            instrument: row.instrument_label.clone(),
                            old_outcome: "EXECUTED".to_string(),
                            new_outcome: "REQUIRE_APPROVAL".to_string(),
                            realized_pnl_paise: row.realized_pnl_paise,
                        });
                    }
                }
            }
        } else {
            skipped_signals_analyzed = skipped_signals_analyzed.saturating_add(1);
            if matches!(decision, ConstraintDecision::Allow) {
                skipped_signals_newly_allowed = skipped_signals_newly_allowed.saturating_add(1);
                pnl_delta_paise = pnl_delta_paise.saturating_add(row.realized_pnl_paise.0);
                if impacted.len() < 25 {
                    impacted.push(ImpactedDecisionSummary {
                        decision_id: row.decision_id.clone(),
                        instrument: row.instrument_label.clone(),
                        old_outcome: "SKIPPED".to_string(),
                        new_outcome: "ALLOWED".to_string(),
                        realized_pnl_paise: row.realized_pnl_paise,
                    });
                }
            }
        }
    }

    Ok(PolicyDryRunReport {
        baseline_version: baseline.version,
        candidate_version: candidate.version,
        lookback_days,
        executed_trades_analyzed,
        skipped_signals_analyzed,
        trades_newly_blocked,
        trades_newly_clamped,
        trades_newly_queued_approval,
        skipped_signals_newly_allowed,
        projected_net_pnl_delta_paise: Paise(pnl_delta_paise),
        loosening_report,
        shadowed_warnings,
        top_impacted_decisions: impacted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dry_run_computes_exact_paise_pnl_delta_and_empty_source_summary() {
        let baseline = PolicySet::default_constitution();
        let mut tighter = baseline.clone();
        tighter.version = 2;
        tighter.global.behavior.max_l5_spread_bps = 10;
        tighter = tighter.with_computed_hash();

        let empty_rep = run_policy_dry_run(
            &baseline,
            &tighter,
            &RmsBaselinePolicy::default(),
            30,
            &EmptyDecisionRecordSource,
        )
        .expect("empty source succeeds");
        assert_eq!(empty_rep.executed_trades_analyzed, 0);
        assert_eq!(empty_rep.projected_net_pnl_delta_paise, Paise(0));
        assert!(!empty_rep.loosening_report.is_loosening);

        let src = InMemoryDecisionRecordSource {
            rows: vec![HistoricalDecisionRow {
                decision_id: "dec-001".to_string(),
                days_ago: 5,
                strategy_id: 1,
                broker_id: BrokerId::Dhan,
                segment: Segment::Opt,
                instrument_label: "NFO:NIFTY:OPT:20261231:245000000:CE".to_string(),
                underlying_symbol: "NIFTY".to_string(),
                intent: OrderIntent::Opening,
                qty: 75,
                lot_size: 75,
                limit_price: Price(2_000_000),
                risk_per_unit_paise: Paise(5_000),
                current_open_pos_qty: 0,
                l5_bid0: Price(1_996_000),
                l5_ask0: Price(2_000_000), // 20 bps spread -> newly blocked by 10 bps cap
                l5_opposing_top5_qty: 1_500,
                projected_free_cash_bps: 4_000,
                ist_sec_of_day: 36_000,
                conviction_bps: 8_200,
                pairwise_corr_bps: 4_000,
                ts_ns: 1_798_600_000_000_000_000,
                was_executed: true,
                realized_pnl_paise: Paise(-142_500),
            }],
        };

        let rep = run_policy_dry_run(&baseline, &tighter, &RmsBaselinePolicy::default(), 30, &src)
            .expect("seeded dry-run succeeds");
        assert_eq!(rep.executed_trades_analyzed, 1);
        assert_eq!(rep.trades_newly_blocked, 1);
        assert_eq!(rep.projected_net_pnl_delta_paise, Paise(142_500));
    }
}
