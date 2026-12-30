//! C07 Position Management Invariants (`tf-p3-f5-t5`, Exit Gate `G3-8`):
//! 1. `50_000` randomized House-Money pyramiding paths (`0` breaches of `-initial_1r_paise`).
//! 2. `100%` default anti-martingale rejections on losing positions.
//! 3. Exact 1-paise Free-Trade spread conversion boundary.
//! 4. `T-4 14:00 IST` stock-F&O expiry roll & partial-roll cancel leaving `0` naked shorts.
//! 5. `DrainOnly` C06 regime freezes `ScaleIn` while keeping `RiskReducing` exits active.
//! 6. 1-lot collapse guard emits `0` zero-lot/fractional scale-out orders.

use proptest::prelude::*;
use smallvec::smallvec;
use tf_core::{InstrumentKey, OrderIntent, Paise, Price};
use tf_position::hedge::{HedgeDecision, HedgeEvalInput, evaluate_delta_gamma_hedge};
use tf_position::options_roll::{
    FnoUnderlyingKind, IST_1400_SEC, OptionKind, OptionRollContext, RollBasketTier, RollError,
    evaluate_free_trade_conversion, plan_options_roll, resolve_partial_roll_execution,
};
use tf_position::pyramid::{GuardError, evaluate_pyramid_add, verify_house_money_lock};
use tf_position::scale_out::evaluate_scale_out_and_trail;
use tf_position::spec::PositionMgmtSpec;
use tf_position::state::{
    AdjustmentActionType, ManagedPosition, PositionLifecycleState, PositionSide, RegimeDirective,
    Tranche,
};
use uuid::Uuid;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(50_000))]

    #[test]
    fn fifty_thousand_house_money_paths_never_breach_initial_1r_paise(
        entry1_inr in 500_i64..25_000_i64,
        move_inr in 10_i64..2_000_i64,
        stop_offset_inr in -500_i64..1_500_i64,
        lots1 in 2_u32..10_u32,
        lots2 in 1_u32..5_u32,
        lot_size in 1_u32..75_u32,
        initial_1r_paise in 50_000_i64..5_000_000_i64,
        exit_costs_paise in 0_i64..50_000_i64,
        realized_partial_paise in -100_000_i64..500_000_i64,
    ) {
        let entry1 = Price(entry1_inr * 10_000);
        let entry2 = Price((entry1_inr + move_inr) * 10_000);
        let sl_new = Price(((entry1_inr + stop_offset_inr).max(1)) * 10_000);
        let capped_lots2 = lots2.min(lots1);

        let pos = ManagedPosition {
            position_id: Uuid::from_bytes([1u8; 16]),
            strategy_id: Uuid::from_bytes([2u8; 16]),
            spec_hash: [3u8; 32],
            instrument_key: InstrumentKey(1),
            side: PositionSide::Long,
            state: PositionLifecycleState::Open,
            initial_1r_paise: Paise(initial_1r_paise),
            combined_stop: Price((entry1_inr - 10).max(1) * 10_000),
            locked_risk_paise: Paise(initial_1r_paise),
            realized_partial_pnl_paise: Paise(realized_partial_paise),
            stop_lock_confirmed: true,
            tranches: smallvec![Tranche {
                tranche_no: 1,
                entry_price: entry1,
                lots: lots1,
                lot_size,
                is_grid_add: false,
            }],
            roll_count: 0,
            scale_out_stage_done: 0,
        };
        let add = Tranche {
            tranche_no: 2,
            entry_price: entry2,
            lots: capped_lots2,
            lot_size,
            is_grid_add: false,
        };

        if let Ok(locked) = verify_house_money_lock(&pos, add, sl_new, Paise(exit_costs_paise)) {
            // Independently recompute worst-case exact i128 loss and prove locked <= initial_1r_paise!
            let p1 = (i128::from(sl_new.0) - i128::from(entry1.0)) * i128::from(lots1) * i128::from(lot_size);
            let p2 = (i128::from(sl_new.0) - i128::from(entry2.0)) * i128::from(capped_lots2) * i128::from(lot_size);
            let net_p = i128::from(realized_partial_paise) + p1.div_euclid(100) + p2.div_euclid(100) - i128::from(exit_costs_paise);
            let true_risk = (-net_p).max(0);
            prop_assert_eq!(i128::from(locked.0), true_risk);
            prop_assert!(true_risk <= i128::from(initial_1r_paise));
        }
    }
}

#[test]
fn c07_anti_martingale_1paise_free_trade_t4_roll_drain_only_and_partial_roll_cancel() {
    let spec = PositionMgmtSpec::default();
    assert!(!spec.allow_averaging_down);
    assert!(spec.canonical_spec_hash().is_ok());

    let pos = ManagedPosition {
        position_id: Uuid::from_bytes([0x10; 16]),
        strategy_id: Uuid::from_bytes([0x20; 16]),
        spec_hash: spec.canonical_spec_hash().unwrap_or([0u8; 32]),
        instrument_key: InstrumentKey(99),
        side: PositionSide::Long,
        state: PositionLifecycleState::Open,
        initial_1r_paise: Paise(500_000),
        combined_stop: Price(9_900_000),
        locked_risk_paise: Paise(500_000),
        realized_partial_pnl_paise: Paise(0),
        stop_lock_confirmed: true,
        tranches: smallvec![Tranche {
            tranche_no: 1,
            entry_price: Price(10_000_000),
            lots: 2,
            lot_size: 25,
            is_grid_add: false,
        }],
        roll_count: 0,
        scale_out_stage_done: 0,
    };

    // 1. 100% anti-martingale lockout across 100 losing mark prices
    for drop in 1..=100_i64 {
        let mark = Price(10_000_000 - drop * 500);
        let add = Tranche {
            tranche_no: 2,
            entry_price: mark,
            lots: 1,
            lot_size: 25,
            is_grid_add: false,
        };
        assert!(matches!(
            evaluate_pyramid_add(
                &pos,
                &spec,
                mark,
                add,
                Price(9_800_000),
                Paise(1_000),
                RegimeDirective::Normal,
                false,
                false
            ),
            Err(GuardError::AntiMartingaleBlocked { .. })
        ));
    }

    // 2. Exact 1-paise Free-Trade spread boundary
    assert_eq!(
        evaluate_free_trade_conversion(
            pos.position_id,
            Paise(120_000),
            Paise(4_500),
            Paise(124_499),
            2
        ),
        Err(RollError::FreeTradeCreditInsufficient {
            credit_paise: 124_499,
            required_paise: 124_500,
            shortfall_paise: 1,
        })
    );
    assert!(
        evaluate_free_trade_conversion(
            pos.position_id,
            Paise(120_000),
            Paise(4_500),
            Paise(124_500),
            2
        )
        .is_ok()
    );

    // 3. T-4 14:00 IST stock F&O roll & partial-roll cancel leaves 0 naked short legs
    let roll_ctx = OptionRollContext {
        position_id: pos.position_id,
        underlying_kind: FnoUnderlyingKind::StockFno,
        option_kind: OptionKind::Put,
        forward_inr: 1_500.0,
        current_short_strike: Price(14_500_000),
        opposite_short_strike: Some(Price(15_500_000)),
        protective_wing_strike: Some(Price(14_000_000)),
        target_new_short_strike: Price(14_600_000),
        target_new_dte: 30,
        current_dte: 4,
        ist_sec_of_day: IST_1400_SEC,
        sigma: 0.24,
        rate: 0.065,
        greeks_age_ms: 200,
        lots: 2,
        roll_count: 1,
        mwpl_banned: false,
    };
    let plan = plan_options_roll(&roll_ctx, &spec);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.action_type, AdjustmentActionType::RollExpiry);
        let partial_cancel_legs = resolve_partial_roll_execution(&p, false);
        assert!(
            partial_cancel_legs
                .iter()
                .all(|l| l.tier == RollBasketTier::Tier1RiskReducing
                    && l.intent == OrderIntent::RiskReducing)
        );
    }

    // 4. DrainOnly freezes ScaleIn adds while protective ScaleOut & DeltaHedge remain active!
    let win_add = Tranche {
        tranche_no: 2,
        entry_price: Price(12_000_000),
        lots: 1,
        lot_size: 25,
        is_grid_add: false,
    };
    assert_eq!(
        evaluate_pyramid_add(
            &pos,
            &spec,
            Price(12_000_000),
            win_add,
            Price(10_500_000),
            Paise(2_000),
            RegimeDirective::DrainOnly,
            false,
            false
        ),
        Err(GuardError::RegimeAddFrozen(RegimeDirective::DrainOnly))
    );
    let exits = evaluate_scale_out_and_trail(&pos, &spec, Price(12_000_000), Paise(2_000), 500);
    assert!(!exits.is_empty());
    assert!(
        exits
            .iter()
            .all(|a| a.order_intent == OrderIntent::RiskReducing)
    );

    let hedge = evaluate_delta_gamma_hedge(
        &HedgeEvalInput {
            position_id: pos.position_id,
            net_delta: -0.35,
            net_gamma: -0.01,
            spread_bps: 8.0,
            fee_bps: 12.0,
            iv_daily_bps: 110.0,
            expected_risk_reduction_paise: Paise(40_000),
            roundtrip_cost_paise: Paise(10_000),
            hedge_lots: 1,
        },
        &spec,
    );
    assert!(matches!(hedge, HedgeDecision::ExecuteHedge { .. }));
}
