//! Exact integer-paise (`i128 -> Paise(i64)`) House-Money pyramiding guard & hard default
//! anti-martingale lockout (`tf-p3-f5-t2`, `ADR-C07-01`, `ADR-C07-03`, `PRE-C07-06`).

use serde::{Deserialize, Serialize};
use tf_core::{OrderIntent, Paise, Price};
use thiserror::Error;

use crate::spec::PositionMgmtSpec;
use crate::state::{
    AdjustmentActionType, AdjustmentOutcome, ManagedPosition, PositionSide, RegimeDirective,
    TaggedAdjustment, Tranche,
};

/// Typed guard rejection returned by [`verify_house_money_lock`] and [`evaluate_pyramid_add`].
#[derive(Clone, Debug, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum GuardError {
    /// Combined worst-case stop-out loss net of exit slippage & fees would exceed `initial_1r_paise`!
    #[error(
        "House-Money risk breach: projected locked risk {projected_risk_paise}p > initial 1R {initial_1r_paise}p"
    )]
    HouseMoneyRiskExceeded {
        /// Projected worst-case combined stop-out loss in paise.
        projected_risk_paise: i64,
        /// Allowed `1.0R` budget in paise.
        initial_1r_paise: i64,
    },
    /// Attempted to add to a losing position while anti-martingale lockout is active (default!).
    #[error(
        "anti-martingale lockout: adding to losing position (unrealized={unrealized_pnl_paise}p) forbidden"
    )]
    AntiMartingaleBlocked {
        /// Current unrealized P&L in paise (`<= 0`).
        unrealized_pnl_paise: i64,
    },
    /// Dual-opted-in bounded grid exceeded `levels <= 3`, `w_{k+1} <= w_k`, or `max_loss <= 1.5R`.
    #[error("bounded averaging-down grid invariant violated: {0}")]
    GridLimitBreached(&'static str),
    /// `PRE-C07-06`: Exchange stop-lock not yet confirmed before releasing `AddTranche`.
    #[error("PRE-C07-06: combined stop update must be confirmed before AddTranche")]
    StopLockUnconfirmed,
    /// C06 regime directive (`DrainOnly` or `HaltedHedge`) freezes all `ScaleIn` adds.
    #[error("C06 regime directive {0:?} freezes all ScaleIn additions")]
    RegimeAddFrozen(RegimeDirective),
    /// C10 MWPL F&O ban prohibits adding risk on this symbol.
    #[error("C10 MWPL ban blocks AddTranche on banned symbol")]
    MwplBanBlocked,
    /// Position already at `max_tranches` (`<= 5`).
    #[error("max tranche limit ({0}) reached")]
    MaxTranchesReached(u8),
    /// Invalid stop price or zero/overflow quantity.
    #[error("invalid pyramid parameters: {0}")]
    InvalidParams(&'static str),
}

/// Compute exact worst-case stop-out loss in positive integer paise across all existing tranches
/// plus `new_tranche` if stopped out at `sl_new`, net of `est_exit_costs_paise` and credited
/// against `pos.realized_partial_pnl_paise`, strictly in checked `i128`.
///
/// Positive return value = net worst-case loss in paise (`<= 0` means locked profit / risk-free!).
/// Fails closed with [`GuardError::HouseMoneyRiskExceeded`] if `locked_risk_paise > pos.initial_1r_paise`.
pub fn verify_house_money_lock(
    pos: &ManagedPosition,
    new_tranche: Tranche,
    sl_new: Price,
    est_exit_costs_paise: Paise,
) -> Result<Paise, GuardError> {
    if pos.initial_1r_paise.0 <= 0 {
        return Err(GuardError::InvalidParams("initial_1r_paise must be > 0"));
    }
    if sl_new.0 <= 0 || new_tranche.lots == 0 || new_tranche.lot_size == 0 {
        return Err(GuardError::InvalidParams(
            "sl_new and tranche qty must be > 0",
        ));
    }
    if est_exit_costs_paise.0 < 0 {
        return Err(GuardError::InvalidParams(
            "est_exit_costs_paise cannot be negative",
        ));
    }

    // Worst-case P&L at sl_new across existing tranches + new_tranche in exact i128 paise.
    // Rounding conservatism: floor P&L downward (toward larger loss) when dividing 1e-4 INR by 100.
    let mut stop_pnl_paise = i128::from(pos.realized_partial_pnl_paise.0);
    for t in pos.tranches.iter().chain(core::iter::once(&new_tranche)) {
        let diff_1e4 = match pos.side {
            PositionSide::Long => i128::from(sl_new.0) - i128::from(t.entry_price.0),
            PositionSide::Short => i128::from(t.entry_price.0) - i128::from(sl_new.0),
        };
        let qty = i128::from(t.qty());
        let raw_1e4 = diff_1e4
            .checked_mul(qty)
            .ok_or(GuardError::InvalidParams("i128 overflow in stop P&L"))?;
        // Floor division toward -infinity so fractional paise NEVER understate worst-case loss!
        let tranche_pnl_p = raw_1e4.div_euclid(100_i128);
        stop_pnl_paise = stop_pnl_paise
            .checked_add(tranche_pnl_p)
            .ok_or(GuardError::InvalidParams("i128 overflow summing stop P&L"))?;
    }

    // Subtract conservative exit slippage + C03 statutory fees
    let net_worst_pnl_paise = stop_pnl_paise
        .checked_sub(i128::from(est_exit_costs_paise.0))
        .ok_or(GuardError::InvalidParams(
            "i128 overflow subtracting exit costs",
        ))?;

    // locked_risk_paise = max(0, -net_worst_pnl_paise)
    let locked_risk_i128 = (-net_worst_pnl_paise).max(0);
    let locked_risk = i64::try_from(locked_risk_i128)
        .map_err(|_| GuardError::InvalidParams("locked risk overflows i64"))?;

    if locked_risk > pos.initial_1r_paise.0 {
        return Err(GuardError::HouseMoneyRiskExceeded {
            projected_risk_paise: locked_risk,
            initial_1r_paise: pos.initial_1r_paise.0,
        });
    }

    Ok(Paise(locked_risk))
}

/// Evaluate a candidate pyramid `AddTranche` (`OrderIntent::ScaleIn`) enforcing:
/// - C06 regime freeze (`DrainOnly`/`HaltedHedge`)
/// - C10 MWPL ban lockout
/// - `PRE-C07-06` `stop_lock_confirmed == true`
/// - Hard anti-martingale lockout (`100%` of losing adds blocked unless dual C07+C16 opt-in enables
///   bounded grid `levels <= 3`, `w_{k+1} <= w_k`, `max_loss <= 1.5R`)
/// - Exact `i128 -> Paise(i64)` House-Money risk lock (`locked_risk_paise <= 1.0R`).
#[allow(clippy::too_many_arguments)]
pub fn evaluate_pyramid_add(
    pos: &ManagedPosition,
    spec: &PositionMgmtSpec,
    mark_price: Price,
    new_tranche: Tranche,
    sl_new: Price,
    est_exit_costs_paise: Paise,
    regime: RegimeDirective,
    c16_allow_averaging_down: bool,
    mwpl_banned: bool,
) -> Result<TaggedAdjustment, GuardError> {
    if regime != RegimeDirective::Normal {
        return Err(GuardError::RegimeAddFrozen(regime));
    }
    if mwpl_banned {
        return Err(GuardError::MwplBanBlocked);
    }
    if !pos.stop_lock_confirmed {
        return Err(GuardError::StopLockUnconfirmed);
    }
    let max_t = spec.max_tranches.clamp(1, 5);
    if pos.tranches.len() >= usize::from(max_t) {
        return Err(GuardError::MaxTranchesReached(max_t));
    }

    // Upright descending size discipline (`1.0× -> 0.5× -> 0.25×` => `new_lots <= prev_lots`)
    if let Some(prev) = pos.tranches.last()
        && new_tranche.lots > prev.lots
    {
        return Err(GuardError::GridLimitBreached(
            "pyramiding requires non-increasing tranche sizes (w_{k+1} <= w_k)",
        ));
    }

    let unrealized = pos.unrealized_pnl_paise(mark_price);
    let locked_risk = if unrealized.0 <= 0 {
        // Losing position add: hard-blocked unless BOTH C07 spec AND C16 policy opt in!
        if !(spec.allow_averaging_down && c16_allow_averaging_down) {
            return Err(GuardError::AntiMartingaleBlocked {
                unrealized_pnl_paise: unrealized.0,
            });
        }
        if pos.tranches.len() >= 3 {
            return Err(GuardError::GridLimitBreached(
                "bounded averaging-down grid capped at levels <= 3",
            ));
        }
        // Bounded grid still hard-caps max loss at <= 1.5R!
        let mut grid_pos = pos.clone();
        grid_pos.initial_1r_paise =
            Paise(i64::try_from((i128::from(pos.initial_1r_paise.0) * 3) / 2).unwrap_or(i64::MAX));
        verify_house_money_lock(&grid_pos, new_tranche, sl_new, est_exit_costs_paise)?
    } else {
        verify_house_money_lock(pos, new_tranche, sl_new, est_exit_costs_paise)?
    };

    Ok(TaggedAdjustment {
        position_id: pos.position_id,
        action_type: AdjustmentActionType::AddTranche,
        order_intent: OrderIntent::ScaleIn,
        outcome: AdjustmentOutcome::Executed,
        order_lots: new_tranche.lots,
        new_combined_stop: Some(sl_new),
        est_cost_paise: est_exit_costs_paise,
        reject_reason: None,
        c08_payload: serde_json::json!({
            "c07_action": "ADD_TRANCHE",
            "pyramid_style": spec.pyramid_style,
            "locked_risk_paise": locked_risk.0,
            "initial_1r_paise": pos.initial_1r_paise.0,
            "tranche_no": new_tranche.tranche_no,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::PositionLifecycleState;
    use smallvec::smallvec;
    use tf_core::InstrumentKey;
    use uuid::Uuid;

    fn base_long_pos() -> ManagedPosition {
        ManagedPosition {
            position_id: Uuid::from_bytes([1u8; 16]),
            strategy_id: Uuid::from_bytes([2u8; 16]),
            spec_hash: [3u8; 32],
            instrument_key: InstrumentKey(10),
            side: PositionSide::Long,
            state: PositionLifecycleState::Open,
            initial_1r_paise: Paise(1_000_000), // ₹10,000 = 1.0R
            combined_stop: Price(9_900_000),    // ₹990
            locked_risk_paise: Paise(1_000_000),
            realized_partial_pnl_paise: Paise(0),
            stop_lock_confirmed: true,
            tranches: smallvec![Tranche {
                tranche_no: 1,
                entry_price: Price(10_000_000), // ₹1,000
                lots: 4,
                lot_size: 25, // qty = 100 -> ₹10 stop = ₹1,000 (wait: ₹100 stop -> ₹10,000)
                is_grid_add: false,
            }],
            roll_count: 0,
            scale_out_stage_done: 0,
        }
    }

    #[test]
    fn pyramid_enforces_house_money_lock_anti_martingale_and_stop_confirm() {
        let spec = PositionMgmtSpec::default();
        let pos = base_long_pos();

        // 1. Losing position (mark ₹995 < entry ₹1,000) -> 100% blocked by default anti-martingale!
        let add = Tranche {
            tranche_no: 2,
            entry_price: Price(9_950_000),
            lots: 2,
            lot_size: 25,
            is_grid_add: false,
        };
        assert!(matches!(
            evaluate_pyramid_add(
                &pos,
                &spec,
                Price(9_950_000),
                add,
                Price(9_900_000),
                Paise(5_000),
                RegimeDirective::Normal,
                false,
                false
            ),
            Err(GuardError::AntiMartingaleBlocked { .. })
        ));

        // 2. Winning position (mark ₹1,150) adding 2 lots (0.5x) with combined stop raised to ₹1,020
        //    Tranche 1 (100 qty): +₹20 = +₹2,000 (+200_000p); Tranche 2 (50 qty @ ₹1,150 -> ₹1,020): -₹6,500 (-650_000p)
        //    Net worst loss = 450_000p + 5_000p costs = 455_000p <= 1_000_000p (1.0R) -> PASS!
        let win_add = Tranche {
            tranche_no: 2,
            entry_price: Price(11_500_000),
            lots: 2,
            lot_size: 25,
            is_grid_add: false,
        };
        let ok = evaluate_pyramid_add(
            &pos,
            &spec,
            Price(11_500_000),
            win_add,
            Price(10_200_000),
            Paise(5_000),
            RegimeDirective::Normal,
            false,
            false,
        );
        assert!(ok.is_ok());

        // 3. Unconfirmed stop lock (`PRE-C07-06`) rejected!
        let mut unconf = pos.clone();
        unconf.stop_lock_confirmed = false;
        assert_eq!(
            evaluate_pyramid_add(
                &unconf,
                &spec,
                Price(11_500_000),
                win_add,
                Price(10_200_000),
                Paise(5_000),
                RegimeDirective::Normal,
                false,
                false,
            ),
            Err(GuardError::StopLockUnconfirmed)
        );

        // 4. Regime DrainOnly freezes ScaleIn!
        assert_eq!(
            evaluate_pyramid_add(
                &pos,
                &spec,
                Price(11_500_000),
                win_add,
                Price(10_200_000),
                Paise(5_000),
                RegimeDirective::DrainOnly,
                false,
                false,
            ),
            Err(GuardError::RegimeAddFrozen(RegimeDirective::DrainOnly))
        );
    }
}
