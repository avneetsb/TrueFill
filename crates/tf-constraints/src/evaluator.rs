//! Zero-allocation `< 5 µs` hot-path constraint evaluator (`tf-p2-f3-t3`, `FR-C16-03`).

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentId, OrderIntent, Paise, Price, Segment};

use crate::intersect::EffectiveRule;
use crate::runtime_state::PolicyRuntimeState;
use crate::schema::AutonomyMode;

/// Hard staleness cutoff for `LiveBrokerAccountState` (`30 s = 30_000_000_000 ns`).
pub const MAX_BROKER_CAPITAL_AGE_NS: i64 = 30_000_000_000;

/// Specific reason an order quantity was clamped downward.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClampReason {
    /// Oversized `RiskReducing` or `EmergencyFlatten` exit clamped strictly to `abs(open_pos)`.
    PositionFlipGuard,
    /// Clamped by single-order notional ceiling.
    SingleOrderNotionalCap,
    /// Clamped by per-trade risk ceiling (`min(paise, bps)`).
    MaxRiskPerTrade,
    /// Clamped by broker/strategy/segment allocation ceiling.
    AllocationCap,
    /// Clamped by drawdown step-down sizing multiplier.
    DrawdownStepDown,
}

/// Deterministic rejection reason returned by [`evaluate_order_intent`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlockReason {
    /// Strategy is pinned to `ShadowOnly` mode.
    ShadowOnlyMode,
    /// Live broker funds/margin snapshot is stale (`> 30 s`, fail closed).
    StaleBrokerCapital,
    /// Daily loss ceiling or EOD lock active.
    DailyLossLocked,
    /// Weekly loss ceiling breached.
    WeeklyLossLocked,
    /// Monthly loss ceiling breached.
    MonthlyLossLocked,
    /// Trailing drawdown ceiling from equity peak breached.
    TrailingDrawdownLocked,
    /// Consecutive-loss cool-off pause active on deterministic clock.
    CoolOffActive,
    /// Daily opening entry count limit reached.
    MaxEntriesPerDayReached,
    /// Daily total non-exit order count limit reached.
    MaxTotalOrdersPerDayReached,
    /// Rolling 60-minute entry count limit reached.
    MaxEntriesPerHourReached,
    /// Maximum concurrent open positions reached.
    MaxConcurrentPositionsReached,
    /// Current IST second lies outside `allowed_entry_windows_ist`.
    OutsideEntryWindow,
    /// Instrument segment is not in `allowed_segments`.
    SegmentNotAllowed,
    /// Instrument is explicitly listed in `instrument_blocklist`.
    InstrumentBlocklisted,
    /// Underlying symbol is listed in `underlying_blocklist`.
    UnderlyingBlocklisted,
    /// Instrument is absent from non-empty `instrument_allowlist`.
    NotInInstrumentAllowlist,
    /// Naked short option permission flag is disabled.
    NakedShortOptionDisallowed,
    /// Overnight short option hold is disabled.
    OvernightShortOptionDisallowed,
    /// Candidate conviction score is below `min_conviction_bps` (`75%` default).
    LowConviction,
    /// Candidate exceeds pairwise correlation ceiling (`0.65` default).
    CorrelationCapExceeded,
    /// L5 orderbook has zero/negative bid or ask or crossed quotes (`EC-C16-10`).
    InvalidOrEmptyL5Book,
    /// L5 top-of-book spread exceeds `max_l5_spread_bps`.
    MaxL5SpreadExceeded,
    /// Cumulative L5 top-5 opposing depth is below `min_l5_top5_qty`.
    MinL5DepthInsufficient,
    /// Projected unencumbered free-cash ratio breaches `min_free_cash_buffer_bps`.
    FreeCashBufferBreached,
    /// Quantity clamped down to `0` whole C10 contract lots (`EC-C16-09`).
    BelowMinLotAfterClamp,
    /// EmergencyFlatten submitted with zero open position (`abs(open_pos) == 0`).
    PositionFlipZeroOpen,
    /// Order attempted during exchange Pre-Open / Call Auction / Closing Auction Session (`tf-p2-f13-t5`).
    CasWindowLockout,
}

/// Deterministic decision returned by [`evaluate_order_intent`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConstraintDecision {
    /// Order passes every C16 gate unmodified.
    Allow,
    /// Order passes after clamping quantity to a valid lot multiple.
    ClampQty {
        /// Lot-aligned clamped quantity (`> 0`).
        clamped_qty: u32,
        /// Primary clamping rule that reduced the quantity.
        reason: ClampReason,
    },
    /// Order routed to Semi-Auto Action Center human approval queue.
    RequireApproval {
        /// Approval expiry window in seconds.
        ttl_secs: u32,
        /// Effective order notional in paise.
        notional: Paise,
    },
    /// Order rejected with optional C19 kill-switch escalation mode (`1 = HALT`, `2 = FLATTEN`).
    Block {
        /// Exact rejection reason.
        reason: BlockReason,
        /// `Some(1)` for `HALT_NEW_ENTRIES`, `Some(2)` for `FLATTEN_ALL`, `None` otherwise.
        trip_kill_mode: Option<u8>,
    },
}

/// Borrowed hot-path order evaluation input (zero heap allocation).
#[derive(Clone, Debug)]
pub struct OrderEvalCtx<'a> {
    /// Strategy identifier.
    pub strategy_id: u32,
    /// Target broker venue.
    pub broker_id: BrokerId,
    /// Instrument segment.
    pub segment: Segment,
    /// Optional canonical `InstrumentId` checked against instrument allow/blocklists.
    pub instrument_id: Option<&'a InstrumentId>,
    /// Uppercase underlying ticker (e.g. `"NIFTY"`, `"RELIANCE"`).
    pub underlying_symbol: &'a str,
    /// Semantic order intent (`Opening`, `ScaleIn`, `RiskReducing`, `EmergencyFlatten`).
    pub intent: OrderIntent,
    /// Requested quantity in units/shares.
    pub qty: u32,
    /// C10 contract lot size (`>= 1`).
    pub lot_size: u32,
    /// Limit/reference price in `1e-4` INR.
    pub limit_price: Price,
    /// Estimated stop-loss risk per unit in paise (`0` disables per-unit risk clamp).
    pub risk_per_unit_paise: Paise,
    /// Current signed open position quantity on this instrument.
    pub current_open_pos_qty: i32,
    /// Top-of-book L5 best bid in `1e-4` INR.
    pub l5_bid0: Price,
    /// Top-of-book L5 best ask in `1e-4` INR.
    pub l5_ask0: Price,
    /// Cumulative opposing top-5 L5 depth quantity.
    pub l5_opposing_top5_qty: u32,
    /// Projected unencumbered free cash ratio after this order (`bps`).
    pub projected_free_cash_bps: u16,
    /// Existing broker allocation before this order.
    pub current_broker_alloc_paise: Paise,
    /// Existing strategy allocation before this order.
    pub current_strategy_alloc_paise: Paise,
    /// Existing segment allocation before this order.
    pub current_segment_alloc_paise: Paise,
    /// Age of C03 `LiveBrokerAccountState` in nanoseconds (`0` in backtest/offline).
    pub broker_capital_age_ns: i64,
    /// True when order opens a naked short option position.
    pub is_naked_short_option: bool,
    /// True when C10 reports today as an expiry day for this contract.
    pub is_expiry_day: bool,
    /// True when order intends an overnight short option hold.
    pub is_overnight_hold: bool,
    /// Deterministic IST second of day (`0..=86_399`) from C09 Clock.
    pub ist_sec_of_day: u32,
    /// Candidate conviction score in bps (`0..=10_000`).
    pub conviction_bps: u16,
    /// Maximum pairwise intraday return correlation against active portfolio in bps (`0..=10_000`).
    pub pairwise_corr_bps: u16,
}

fn notional_paise(qty: u32, price: Price) -> Paise {
    if price.0 <= 0 || qty == 0 {
        return Paise(0);
    }
    let raw = (i128::from(qty) * i128::from(price.0) + 50) / 100;
    Paise(i64::try_from(raw.clamp(0, i128::from(i64::MAX))).unwrap_or(i64::MAX))
}

fn floor_to_lot(qty: u32, lot_size: u32) -> u32 {
    let lot = lot_size.max(1);
    (qty / lot) * lot
}

/// Evaluate a candidate order against the pre-compiled [`EffectiveRule`] and [`PolicyRuntimeState`]
/// in `< 5 µs` with zero heap allocations (`FR-C16-03`, `NFR-C16-01`).
#[must_use]
pub fn evaluate_order_intent(
    effective: &EffectiveRule,
    ctx: &OrderEvalCtx<'_>,
    state: &PolicyRuntimeState,
    now_ns: i64,
) -> ConstraintDecision {
    let rule = &effective.rule;

    // 0. Hard exemption for RiskReducing & EmergencyFlatten with mandatory Position Flip Guard.
    match ctx.intent {
        OrderIntent::EmergencyFlatten => {
            let abs_open = ctx.current_open_pos_qty.unsigned_abs();
            if abs_open == 0 {
                return ConstraintDecision::Block {
                    reason: BlockReason::PositionFlipZeroOpen,
                    trip_kill_mode: None,
                };
            }
            if ctx.qty > abs_open {
                return ConstraintDecision::ClampQty {
                    clamped_qty: abs_open,
                    reason: ClampReason::PositionFlipGuard,
                };
            }
            return ConstraintDecision::Allow;
        }
        OrderIntent::RiskReducing => {
            let abs_open = ctx.current_open_pos_qty.unsigned_abs();
            if abs_open > 0 {
                if ctx.qty > abs_open {
                    return ConstraintDecision::ClampQty {
                        clamped_qty: abs_open,
                        reason: ClampReason::PositionFlipGuard,
                    };
                }
                return ConstraintDecision::Allow;
            }
            // abs_open == 0: nothing to reduce -> fall through and evaluate strictly as Opening!
        }
        OrderIntent::Opening | OrderIntent::ScaleIn => {}
    }

    let is_opening = ctx.intent != OrderIntent::ScaleIn;

    // 1. Autonomy ShadowOnly gate.
    if rule.autonomy.execution_mode == AutonomyMode::ShadowOnly {
        return ConstraintDecision::Block {
            reason: BlockReason::ShadowOnlyMode,
            trip_kill_mode: None,
        };
    }

    // 2. Live broker capital staleness (> 30 s fails closed).
    if ctx.broker_capital_age_ns > MAX_BROKER_CAPITAL_AGE_NS {
        return ConstraintDecision::Block {
            reason: BlockReason::StaleBrokerCapital,
            trip_kill_mode: None,
        };
    }

    // 3. Hard loss & trailing drawdown ceilings (with C19 escalation mode).
    let kill_mode = Some(if rule.risk.hard_loss_triggers_flatten {
        2
    } else {
        1
    });
    let dd_bps = state.trailing_drawdown_bps();
    if dd_bps >= rule.risk.max_trailing_drawdown_bps {
        return ConstraintDecision::Block {
            reason: BlockReason::TrailingDrawdownLocked,
            trip_kill_mode: kill_mode,
        };
    }
    if state.monthly_loss_paise >= rule.risk.max_monthly_loss_paise {
        return ConstraintDecision::Block {
            reason: BlockReason::MonthlyLossLocked,
            trip_kill_mode: kill_mode,
        };
    }
    if state.weekly_loss_paise >= rule.risk.max_weekly_loss_paise {
        return ConstraintDecision::Block {
            reason: BlockReason::WeeklyLossLocked,
            trip_kill_mode: kill_mode,
        };
    }
    let equity_base = state.current_equity_paise.0.max(0);
    let daily_bps_cap = Paise(
        ((i128::from(equity_base) * i128::from(rule.risk.max_daily_loss_bps)) / 10_000) as i64,
    );
    let eff_daily_loss_cap = if daily_bps_cap.0 > 0 {
        Paise(rule.risk.max_daily_loss_paise.0.min(daily_bps_cap.0))
    } else {
        rule.risk.max_daily_loss_paise
    };
    if state.locked_until_eod || state.daily_loss_paise() >= eff_daily_loss_cap {
        return ConstraintDecision::Block {
            reason: BlockReason::DailyLossLocked,
            trip_kill_mode: if state.daily_loss_paise() >= eff_daily_loss_cap {
                kill_mode
            } else {
                None
            },
        };
    }

    // 4. Consecutive-loss cool-off timer.
    if now_ns < state.cooloff_until_ns {
        return ConstraintDecision::Block {
            reason: BlockReason::CoolOffActive,
            trip_kill_mode: None,
        };
    }

    // 5. Trade count & concurrency gates.
    if state.total_orders_today >= rule.behavior.max_total_orders_per_day {
        return ConstraintDecision::Block {
            reason: BlockReason::MaxTotalOrdersPerDayReached,
            trip_kill_mode: None,
        };
    }
    if is_opening {
        if state.entries_today >= rule.behavior.max_entries_per_day {
            return ConstraintDecision::Block {
                reason: BlockReason::MaxEntriesPerDayReached,
                trip_kill_mode: None,
            };
        }
        if state.entries_in_last_hour(now_ns) >= rule.behavior.max_entries_per_hour {
            return ConstraintDecision::Block {
                reason: BlockReason::MaxEntriesPerHourReached,
                trip_kill_mode: None,
            };
        }
        if ctx.current_open_pos_qty == 0
            && state.open_positions >= rule.behavior.max_concurrent_positions
        {
            return ConstraintDecision::Block {
                reason: BlockReason::MaxConcurrentPositionsReached,
                trip_kill_mode: None,
            };
        }
    }

    // 6. Allowed IST entry windows.
    if !effective.is_time_allowed(ctx.ist_sec_of_day) {
        return ConstraintDecision::Block {
            reason: BlockReason::OutsideEntryWindow,
            trip_kill_mode: None,
        };
    }

    // 7. Segment, allowlist, and blocklists (blocklist overrides allowlist).
    if !rule.behavior.allowed_segments.contains(&ctx.segment) {
        return ConstraintDecision::Block {
            reason: BlockReason::SegmentNotAllowed,
            trip_kill_mode: None,
        };
    }
    if rule
        .behavior
        .underlying_blocklist
        .contains(ctx.underlying_symbol)
    {
        return ConstraintDecision::Block {
            reason: BlockReason::UnderlyingBlocklisted,
            trip_kill_mode: None,
        };
    }
    if let Some(inst) = ctx.instrument_id {
        if rule.behavior.instrument_blocklist.contains(inst) {
            return ConstraintDecision::Block {
                reason: BlockReason::InstrumentBlocklisted,
                trip_kill_mode: None,
            };
        }
        if let Some(allow) = &rule.behavior.instrument_allowlist
            && !allow.contains(inst)
        {
            return ConstraintDecision::Block {
                reason: BlockReason::NotInInstrumentAllowlist,
                trip_kill_mode: None,
            };
        }
    } else if let Some(allow) = &rule.behavior.instrument_allowlist
        && allow.is_empty()
    {
        return ConstraintDecision::Block {
            reason: BlockReason::NotInInstrumentAllowlist,
            trip_kill_mode: None,
        };
    }

    // 8. Naked short & overnight option permission flags.
    if ctx.is_naked_short_option {
        if ctx.is_expiry_day && !rule.behavior.allow_naked_short_expiry_day {
            return ConstraintDecision::Block {
                reason: BlockReason::NakedShortOptionDisallowed,
                trip_kill_mode: None,
            };
        }
        if !ctx.is_expiry_day && !rule.behavior.allow_naked_short_non_expiry {
            return ConstraintDecision::Block {
                reason: BlockReason::NakedShortOptionDisallowed,
                trip_kill_mode: None,
            };
        }
    }
    if ctx.is_overnight_hold && !rule.behavior.allow_overnight_short_options {
        return ConstraintDecision::Block {
            reason: BlockReason::OvernightShortOptionDisallowed,
            trip_kill_mode: None,
        };
    }

    // 9. Top-20 conviction floor & pairwise correlation cap.
    if ctx.conviction_bps < rule.capital.min_conviction_bps {
        return ConstraintDecision::Block {
            reason: BlockReason::LowConviction,
            trip_kill_mode: None,
        };
    }
    if ctx.pairwise_corr_bps > rule.capital.max_pairwise_corr_bps {
        return ConstraintDecision::Block {
            reason: BlockReason::CorrelationCapExceeded,
            trip_kill_mode: None,
        };
    }

    // 10. L5 orderbook liquidity & spread gate (`EC-C16-10` zero divide-by-zero protection).
    if ctx.l5_bid0.0 <= 0 || ctx.l5_ask0.0 <= 0 || ctx.l5_ask0.0 < ctx.l5_bid0.0 {
        return ConstraintDecision::Block {
            reason: BlockReason::InvalidOrEmptyL5Book,
            trip_kill_mode: None,
        };
    }
    let mid_2x = i128::from(ctx.l5_bid0.0) + i128::from(ctx.l5_ask0.0);
    let spread = i128::from(ctx.l5_ask0.0 - ctx.l5_bid0.0);
    let spread_bps = (spread * 20_000) / mid_2x.max(1);
    if spread_bps > i128::from(rule.behavior.max_l5_spread_bps) {
        return ConstraintDecision::Block {
            reason: BlockReason::MaxL5SpreadExceeded,
            trip_kill_mode: None,
        };
    }
    if ctx.l5_opposing_top5_qty < rule.behavior.min_l5_top5_qty {
        return ConstraintDecision::Block {
            reason: BlockReason::MinL5DepthInsufficient,
            trip_kill_mode: None,
        };
    }

    // 11. Free cash buffer floor.
    if ctx.projected_free_cash_bps < rule.capital.min_free_cash_buffer_bps {
        return ConstraintDecision::Block {
            reason: BlockReason::FreeCashBufferBreached,
            trip_kill_mode: None,
        };
    }

    // 12. Quantity clamping (drawdown step-down, single-order notional, risk per trade, allocations).
    let mut allowed_qty = ctx.qty;
    let mut clamp_reason: Option<ClampReason> = None;

    let dd_mult = effective.drawdown_multiplier_bps(dd_bps);
    if dd_mult < 10_000 {
        let dd_qty = ((u64::from(ctx.qty) * u64::from(dd_mult)) / 10_000) as u32;
        if dd_qty < allowed_qty {
            allowed_qty = dd_qty;
            clamp_reason = Some(ClampReason::DrawdownStepDown);
        }
    }

    let unit_paise = (i128::from(ctx.limit_price.0.max(0)) + 50) / 100;
    if unit_paise > 0 {
        let max_by_notional =
            (i128::from(rule.capital.max_single_order_notional.0.max(0)) / unit_paise) as u32;
        if max_by_notional < allowed_qty {
            allowed_qty = max_by_notional;
            clamp_reason = Some(ClampReason::SingleOrderNotionalCap);
        }

        let rem_broker = rule
            .capital
            .max_broker_allocation_paise
            .0
            .saturating_sub(ctx.current_broker_alloc_paise.0)
            .max(0);
        let rem_strat = rule
            .capital
            .max_strategy_allocation_paise
            .0
            .saturating_sub(ctx.current_strategy_alloc_paise.0)
            .max(0);
        let rem_seg = rule
            .capital
            .max_segment_allocation_paise
            .get(&ctx.segment)
            .map_or(i64::MAX, |cap| {
                cap.0
                    .saturating_sub(ctx.current_segment_alloc_paise.0)
                    .max(0)
            });
        let min_rem = rem_broker.min(rem_strat).min(rem_seg);
        let max_by_alloc = (i128::from(min_rem) / unit_paise) as u32;
        if max_by_alloc < allowed_qty {
            allowed_qty = max_by_alloc;
            clamp_reason = Some(ClampReason::AllocationCap);
        }
    }

    if ctx.risk_per_unit_paise.0 > 0 {
        let bps_risk_cap = ((i128::from(equity_base)
            * i128::from(rule.risk.max_risk_per_trade_bps))
            / 10_000) as i64;
        let eff_risk_cap = if bps_risk_cap > 0 {
            rule.risk.max_risk_per_trade_paise.0.min(bps_risk_cap)
        } else {
            rule.risk.max_risk_per_trade_paise.0
        };
        let max_by_risk = (eff_risk_cap.max(0) / ctx.risk_per_unit_paise.0) as u32;
        if max_by_risk < allowed_qty {
            allowed_qty = max_by_risk;
            clamp_reason = Some(ClampReason::MaxRiskPerTrade);
        }
    }

    let floored_qty = floor_to_lot(allowed_qty, ctx.lot_size);
    if floored_qty == 0 {
        return ConstraintDecision::Block {
            reason: BlockReason::BelowMinLotAfterClamp,
            trip_kill_mode: None,
        };
    }

    let eff_notional = notional_paise(floored_qty, ctx.limit_price);

    // 13. Autonomy & Action Center approval threshold.
    let needs_approval = rule.autonomy.execution_mode == AutonomyMode::SemiAuto
        || eff_notional >= rule.autonomy.auto_execute_max_notional
        || (ctx.intent == OrderIntent::ScaleIn && !rule.autonomy.allow_pyramiding_auto);
    if needs_approval {
        return ConstraintDecision::RequireApproval {
            ttl_secs: rule.autonomy.action_center_approval_ttl_secs,
            notional: eff_notional,
        };
    }

    if floored_qty < ctx.qty {
        return ConstraintDecision::ClampQty {
            clamped_qty: floored_qty,
            reason: clamp_reason.unwrap_or(ClampReason::SingleOrderNotionalCap),
        };
    }

    ConstraintDecision::Allow
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intersect::{EffectivePolicyTable, RmsBaselinePolicy};
    use crate::schema::PolicySet;

    fn sample_ctx() -> OrderEvalCtx<'static> {
        OrderEvalCtx {
            strategy_id: 1,
            broker_id: BrokerId::Dhan,
            segment: Segment::Opt,
            instrument_id: None,
            underlying_symbol: "NIFTY",
            intent: OrderIntent::Opening,
            qty: 150,
            lot_size: 75,
            limit_price: Price(2_000_000), // ₹200.00 -> notional ₹30,000
            risk_per_unit_paise: Paise(5_000),
            current_open_pos_qty: 0,
            l5_bid0: Price(1_999_000),
            l5_ask0: Price(2_001_000), // 10 bps spread
            l5_opposing_top5_qty: 2_000,
            projected_free_cash_bps: 4_000,
            current_broker_alloc_paise: Paise(10_000_000),
            current_strategy_alloc_paise: Paise(5_000_000),
            current_segment_alloc_paise: Paise(10_000_000),
            broker_capital_age_ns: 1_000_000_000,
            is_naked_short_option: false,
            is_expiry_day: false,
            is_overnight_hold: false,
            ist_sec_of_day: 36_000, // 10:00 IST
            conviction_bps: 8_200,
            pairwise_corr_bps: 4_000,
        }
    }

    #[test]
    fn allows_healthy_order_clamps_to_lot_and_blocks_zero_lot_or_empty_l5() {
        let policy = PolicySet::default_constitution();
        let table = EffectivePolicyTable::compile(&RmsBaselinePolicy::default(), &policy);
        let eff = table.lookup(BrokerId::Dhan, 1);
        let st = PolicyRuntimeState::new(Paise(250_000_000));
        let now = 1_798_600_000_000_000_000_i64;

        let ctx = sample_ctx();
        assert_eq!(
            evaluate_order_intent(eff, &ctx, &st, now),
            ConstraintDecision::Allow
        );

        // Risk cap clamps 150 -> 50 -> floored to 0 lots (lot_size=75) -> Block(BelowMinLotAfterClamp).
        let mut tiny_lot = sample_ctx();
        tiny_lot.risk_per_unit_paise = Paise(50_000); // max_risk=2_500_000 -> 50 units < 75 lot
        assert_eq!(
            evaluate_order_intent(eff, &tiny_lot, &st, now),
            ConstraintDecision::Block {
                reason: BlockReason::BelowMinLotAfterClamp,
                trip_kill_mode: None,
            }
        );

        // Empty ask side (circuit lock) never divides by zero (`EC-C16-10`).
        let mut circuit = sample_ctx();
        circuit.l5_ask0 = Price(0);
        assert_eq!(
            evaluate_order_intent(eff, &circuit, &st, now),
            ConstraintDecision::Block {
                reason: BlockReason::InvalidOrEmptyL5Book,
                trip_kill_mode: None,
            }
        );

        // Notional >= auto_execute_max_notional (₹2,00,000) routes to Action Center.
        let mut big = sample_ctx();
        big.qty = 1_500;
        big.limit_price = Price(1_500_000); // ₹150 * 1500 = ₹2,25,000 = 22_500_000 paise
        big.risk_per_unit_paise = Paise(1_000);
        assert_eq!(
            evaluate_order_intent(eff, &big, &st, now),
            ConstraintDecision::RequireApproval {
                ttl_secs: 60,
                notional: Paise(22_500_000),
            }
        );
    }
}
