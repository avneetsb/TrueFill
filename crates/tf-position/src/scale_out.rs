//! Three-stage R-multiple scale-out runner ladder (`33%` at `+1.5R`, `33%` at `+3.0R`,
//! `34%` core runner), monotonic breakeven trailing stop ratchet (`MoveCombinedStop`,
//! `SL_UPDATE`, `source = HOUSE_MONEY`), and single-lot collapse guard (`0` zero-lot orders)
//! (`tf-p3-f5-t3`).

use smallvec::SmallVec;
use tf_core::{OrderIntent, Paise, Price};

use crate::spec::PositionMgmtSpec;
use crate::state::{
    AdjustmentActionType, AdjustmentOutcome, ManagedPosition, PositionSide, TaggedAdjustment,
};

/// Compute exact integer floor lots `(open_lots * close_bps) / 10_000` (strictly `<= open_lots`).
#[inline]
#[must_use]
pub const fn floor_lots(open_lots: u32, close_bps: u16) -> u32 {
    let raw = ((open_lots as u64) * (close_bps as u64)) / 10_000_u64;
    if raw > open_lots as u64 {
        open_lots
    } else {
        raw as u32
    }
}

/// Compute breakeven + round-trip fee stop price in exact `1e-4` INR using `i128` arithmetic,
/// clamped strictly monotonically (`new_stop >= old_stop` for longs, `new_stop <= old_stop` for shorts).
#[must_use]
pub fn compute_breakeven_stop_price(
    pos: &ManagedPosition,
    roundtrip_fees_paise: Paise,
    tick_size_1e4: i64,
) -> Price {
    let avg = pos.avg_entry_price();
    let total_qty = i128::from(pos.open_lots()) * i128::from(pos.lot_size());
    let tick = i128::from(tick_size_1e4.max(1));
    if total_qty <= 0 || avg.0 <= 0 {
        return pos.combined_stop;
    }

    // Fee buffer per unit in 1e-4 INR: ceil(fees_paise * 100 / total_qty)
    let fee_1e4_per_unit =
        (i128::from(roundtrip_fees_paise.0.max(0)) * 100_i128 + total_qty - 1) / total_qty;
    let raw_be = match pos.side {
        PositionSide::Long => {
            let target = i128::from(avg.0).saturating_add(fee_1e4_per_unit);
            // Snap UP to tick for long protective breakeven and enforce monotonic tightening!
            let snapped = ((target + tick - 1) / tick) * tick;
            snapped.max(i128::from(pos.combined_stop.0))
        }
        PositionSide::Short => {
            let target = i128::from(avg.0).saturating_sub(fee_1e4_per_unit).max(tick);
            // Snap DOWN to tick for short protective breakeven and enforce monotonic tightening!
            let snapped = (target / tick) * tick;
            snapped.min(i128::from(pos.combined_stop.0))
        }
    };
    Price(i64::try_from(raw_be).unwrap_or(pos.combined_stop.0))
}

/// Tighten a trailing stop monotonically (`new_stop >= old_stop` for longs, `<=` for shorts).
#[must_use]
pub const fn clamp_monotonic_stop(side: PositionSide, old_stop: Price, candidate: Price) -> Price {
    match side {
        PositionSide::Long => {
            if candidate.0 > old_stop.0 {
                candidate
            } else {
                old_stop
            }
        }
        PositionSide::Short => {
            if candidate.0 > 0 && candidate.0 < old_stop.0 {
                candidate
            } else {
                old_stop
            }
        }
    }
}

/// Evaluate R-multiple scale-out stages and monotonic breakeven trailing stop ratchet.
///
/// - Stage 1 (`+1.5R`): closes `33%` integer lots (`OrderIntent::RiskReducing`) AND emits
///   `MoveCombinedStop` (`SL_UPDATE`, `source = "HOUSE_MONEY"`) to breakeven + round-trip fees.
///   On **1-lot positions**, skips partial `ScaleOut` completely (`0` fractional/zero-lot orders!)
///   and ratchets the stop straight to breakeven + round-trip fees.
/// - Stage 2 (`+3.0R`): closes `33%` integer lots (leaving `~34%` core runner) if `open_lots >= 2`
///   and ratchets stop monotonically to lock `+1.5R`.
pub fn evaluate_scale_out_and_trail(
    pos: &ManagedPosition,
    spec: &PositionMgmtSpec,
    mark_price: Price,
    roundtrip_fees_paise: Paise,
    tick_size_1e4: i64,
) -> SmallVec<[TaggedAdjustment; 2]> {
    let mut actions = SmallVec::new();
    let open_lots = pos.open_lots();
    if open_lots == 0 || pos.initial_1r_paise.0 <= 0 {
        return actions;
    }

    let total_pnl = i128::from(pos.unrealized_pnl_paise(mark_price).0)
        .saturating_add(i128::from(pos.realized_partial_pnl_paise.0));
    let r_tenths_achieved = (total_pnl.saturating_mul(10)) / i128::from(pos.initial_1r_paise.0);

    // Stage 1: +1.5R (`scale_out_stage1_r_tenths = 15`)
    if pos.scale_out_stage_done < 1
        && r_tenths_achieved >= i128::from(spec.scale_out_stage1_r_tenths)
    {
        let close_lots = if open_lots <= 1 {
            // Single-lot collapse guard: NEVER emit a 0-lot or fractional ScaleOut!
            0
        } else {
            floor_lots(open_lots, spec.scale_out_stage1_bps).min(open_lots - 1)
        };

        if close_lots > 0 {
            actions.push(TaggedAdjustment {
                position_id: pos.position_id,
                action_type: AdjustmentActionType::ScaleOut,
                order_intent: OrderIntent::RiskReducing,
                outcome: AdjustmentOutcome::Executed,
                order_lots: close_lots,
                new_combined_stop: None,
                est_cost_paise: roundtrip_fees_paise,
                reject_reason: None,
                ledger_payload: serde_json::json!({
                    "position_action": "SCALE_OUT",
                    "stage": 1,
                    "r_tenths": r_tenths_achieved,
                    "close_lots": close_lots,
                }),
            });
        }

        let be_stop = compute_breakeven_stop_price(pos, roundtrip_fees_paise, tick_size_1e4);
        if be_stop != pos.combined_stop {
            actions.push(TaggedAdjustment {
                position_id: pos.position_id,
                action_type: AdjustmentActionType::MoveStop,
                order_intent: OrderIntent::RiskReducing,
                outcome: AdjustmentOutcome::Executed,
                order_lots: 0,
                new_combined_stop: Some(be_stop),
                est_cost_paise: Paise(0),
                reject_reason: None,
                ledger_payload: serde_json::json!({
                    "event_kind": "SL_UPDATE",
                    "source": "HOUSE_MONEY",
                    "stage": 1,
                    "single_lot_collapse": open_lots == 1,
                    "new_stop_1e4": be_stop.0,
                }),
            });
        }
        return actions;
    }

    // Stage 2: +3.0R (`scale_out_stage2_r_tenths = 30`) -> leave >= 1 core runner lot
    if pos.scale_out_stage_done < 2
        && r_tenths_achieved >= i128::from(spec.scale_out_stage2_r_tenths)
    {
        let close_lots = if open_lots <= 1 {
            0
        } else {
            floor_lots(open_lots, spec.scale_out_stage2_bps)
                .max(1)
                .min(open_lots - 1)
        };
        if close_lots > 0 {
            actions.push(TaggedAdjustment {
                position_id: pos.position_id,
                action_type: AdjustmentActionType::ScaleOut,
                order_intent: OrderIntent::RiskReducing,
                outcome: AdjustmentOutcome::Executed,
                order_lots: close_lots,
                new_combined_stop: None,
                est_cost_paise: roundtrip_fees_paise,
                reject_reason: None,
                ledger_payload: serde_json::json!({
                    "position_action": "SCALE_OUT",
                    "stage": 2,
                    "r_tenths": r_tenths_achieved,
                    "close_lots": close_lots,
                }),
            });
        }
        // Trail stop halfway from avg entry toward current mark monotonically
        let avg = pos.avg_entry_price();
        let mid_trail = Price((i128::from(avg.0) + i128::from(mark_price.0)) as i64 / 2);
        let locked_stop = clamp_monotonic_stop(pos.side, pos.combined_stop, mid_trail);
        if locked_stop != pos.combined_stop {
            actions.push(TaggedAdjustment {
                position_id: pos.position_id,
                action_type: AdjustmentActionType::MoveStop,
                order_intent: OrderIntent::RiskReducing,
                outcome: AdjustmentOutcome::Executed,
                order_lots: 0,
                new_combined_stop: Some(locked_stop),
                est_cost_paise: Paise(0),
                reject_reason: None,
                ledger_payload: serde_json::json!({
                    "event_kind": "SL_UPDATE",
                    "source": "HOUSE_MONEY",
                    "stage": 2,
                    "new_stop_1e4": locked_stop.0,
                }),
            });
        }
    }

    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{PositionLifecycleState, Tranche};
    use smallvec::smallvec;
    use tf_core::InstrumentKey;
    use uuid::Uuid;

    fn make_pos(lots: u32) -> ManagedPosition {
        ManagedPosition {
            position_id: Uuid::from_bytes([9u8; 16]),
            strategy_id: Uuid::from_bytes([8u8; 16]),
            spec_hash: [7u8; 32],
            instrument_key: InstrumentKey(1),
            side: PositionSide::Long,
            state: PositionLifecycleState::Open,
            initial_1r_paise: Paise(100_000), // ₹1,000
            combined_stop: Price(9_900_000),  // ₹990
            locked_risk_paise: Paise(100_000),
            realized_partial_pnl_paise: Paise(0),
            stop_lock_confirmed: true,
            tranches: smallvec![Tranche {
                tranche_no: 1,
                entry_price: Price(10_000_000), // ₹1,000
                lots,
                lot_size: 10,
                is_grid_add: false,
            }],
            roll_count: 0,
            scale_out_stage_done: 0,
        }
    }

    #[test]
    fn three_stage_scale_out_and_single_lot_collapse_guard_emit_zero_fractional_orders() {
        let spec = PositionMgmtSpec::default();

        // 1. 1-lot position reaches +1.6R (entry ₹1,000, mark ₹1,160 -> +₹1,600 = +1.6R)
        let one_lot = make_pos(1);
        let acts_1 =
            evaluate_scale_out_and_trail(&one_lot, &spec, Price(11_600_000), Paise(2_000), 500);
        assert_eq!(
            acts_1.len(),
            1,
            "1-lot must skip ScaleOut and only MoveStop"
        );
        assert_eq!(acts_1[0].action_type, AdjustmentActionType::MoveStop);
        assert_eq!(acts_1[0].order_lots, 0);
        assert_eq!(acts_1[0].ledger_payload["event_kind"], "SL_UPDATE");
        assert_eq!(acts_1[0].ledger_payload["source"], "HOUSE_MONEY");
        assert!(acts_1[0].new_combined_stop.unwrap_or(Price(0)).0 >= 10_020_000);

        // 2. 6-lot position reaches +1.6R -> Stage 1 closes floor(6 * 0.33) = 1 lot + moves stop to BE
        let mut six_lot = make_pos(6);
        six_lot.initial_1r_paise = Paise(600_000); // ₹6,000
        let acts_6 =
            evaluate_scale_out_and_trail(&six_lot, &spec, Price(11_600_000), Paise(6_000), 500);
        assert_eq!(acts_6.len(), 2);
        assert_eq!(acts_6[0].action_type, AdjustmentActionType::ScaleOut);
        assert_eq!(acts_6[0].order_intent, OrderIntent::RiskReducing);
        assert_eq!(acts_6[0].order_lots, 1);
        assert_eq!(acts_6[1].action_type, AdjustmentActionType::MoveStop);

        // 3. Monotonic stop tightening never widens stop
        assert_eq!(
            clamp_monotonic_stop(PositionSide::Long, Price(10_050_000), Price(9_950_000)),
            Price(10_050_000)
        );
    }
}
