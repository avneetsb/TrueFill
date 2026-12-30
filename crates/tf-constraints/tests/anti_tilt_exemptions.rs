#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Exhaustive property and matrix proofs for C16 Anti-Tilt `is_loosening()` and
//! `OrderIntent::{RiskReducing, EmergencyFlatten}` hard exemptions (`tf-p2-f3-t4`).

use proptest::prelude::*;
use tf_constraints::{
    AutonomyMode, BlockReason, ClampReason, ConstraintDecision, DrawdownTier, EffectivePolicyTable,
    OrderEvalCtx, PolicyRuntimeState, PolicySet, RmsBaselinePolicy, TimeWindowIst,
    evaluate_order_intent, is_loosening,
};
use tf_core::{BrokerId, OrderIntent, Paise, Price, Segment};

#[test]
fn anti_tilt_detects_every_single_field_loosening_and_deleted_override() {
    let base = PolicySet::default_constitution();

    // 1. Disabling anti_tilt_enabled mid-session is always loosening (`EC-C16-02`).
    let mut disable_lock = base.clone();
    disable_lock.anti_tilt_enabled = false;
    let rep = is_loosening(&base, &disable_lock);
    assert!(rep.is_loosening);
    assert!(
        rep.violations
            .iter()
            .any(|v| v.field_path == "anti_tilt_enabled")
    );

    // 2. Raising cap, lowering floor, widening window, enabling flag, removing blocklist symbol,
    //    raising autonomy rank, loosening drawdown step-down.
    let mut cases: Vec<(&str, PolicySet)> = Vec::new();

    let mut c1 = base.clone();
    c1.global.risk.max_daily_loss_paise = Paise(base.global.risk.max_daily_loss_paise.0 + 1);
    cases.push(("risk.max_daily_loss_paise", c1));

    let mut c2 = base.clone();
    c2.global.capital.min_free_cash_buffer_bps -= 1;
    cases.push(("capital.min_free_cash_buffer_bps", c2));

    let mut c3 = base.clone();
    c3.global.behavior.allowed_entry_windows_ist = vec![TimeWindowIst {
        start_sec_ist: 33_300, // widened earlier by 5 min
        end_sec_ist: 53_100,
    }];
    cases.push(("behavior.allowed_entry_windows_ist", c3));

    let mut c4 = base.clone();
    c4.global.behavior.allow_naked_short_expiry_day = true;
    cases.push(("behavior.allow_naked_short_expiry_day", c4));

    let mut c5 = base.clone();
    c5.global.behavior.underlying_blocklist.remove("IDEA");
    cases.push(("behavior.underlying_blocklist", c5));

    let mut c6 = base.clone();
    c6.global.risk.drawdown_step_down = vec![DrawdownTier {
        drawdown_bps: 300,
        size_multiplier_bps: 8_000, // loosened from 7_500 -> 8_000
    }];
    cases.push(("risk.drawdown_step_down", c6));

    let mut c7 = base.clone();
    c7.global.risk.consec_loss_cooloff_secs -= 60;
    cases.push(("risk.consec_loss_cooloff_secs", c7));

    for (expected_field, candidate) in cases {
        let r = is_loosening(&base, &candidate);
        assert!(
            r.is_loosening,
            "expected loosening detection for {expected_field}"
        );
        assert!(
            r.violations.iter().any(|v| v.field_path == expected_field),
            "missing violation for {expected_field}: {:?}",
            r.violations
        );
    }

    // 3. Raising autonomy rank (`SemiAuto -> Auto`).
    let mut semi = base.clone();
    semi.global.autonomy.execution_mode = AutonomyMode::SemiAuto;
    let r_auto = is_loosening(&semi, &base);
    assert!(r_auto.is_loosening);
    assert!(
        r_auto
            .violations
            .iter()
            .any(|v| v.field_path == "autonomy.execution_mode")
    );

    // 4. Deleting a stricter strategy override (`EC-C16-03`) is caught as loosening!
    let mut with_strict_strat = base.clone();
    let mut s_rule = base.global.clone();
    s_rule.risk.max_daily_loss_paise = Paise(1_000_000);
    with_strict_strat.by_strategy.insert(9, s_rule);
    let r_del = is_loosening(&with_strict_strat, &base);
    assert!(r_del.is_loosening);
    assert!(
        r_del
            .violations
            .iter()
            .any(|v| v.scope == "strategy:9" && v.field_path == "risk.max_daily_loss_paise")
    );

    // 5. Pure tightening passes cleanly with 0 violations.
    let mut tighter = base.clone();
    tighter.global.risk.max_daily_loss_paise = Paise(2_500_000);
    tighter.global.capital.min_free_cash_buffer_bps = 3_000;
    tighter.global.behavior.max_l5_spread_bps = 15;
    tighter
        .global
        .behavior
        .underlying_blocklist
        .insert("VODAFONE".to_string());
    let r_tight = is_loosening(&base, &tighter);
    assert!(!r_tight.is_loosening);
    assert!(r_tight.violations.is_empty());
}

#[test]
fn risk_reducing_and_emergency_flatten_never_blocked_and_clamp_flips() {
    let mut policy = PolicySet::default_constitution();
    policy.global.autonomy.execution_mode = AutonomyMode::ShadowOnly;
    policy
        .global
        .behavior
        .underlying_blocklist
        .insert("NIFTY".to_string());
    policy = policy.with_computed_hash();

    let table = EffectivePolicyTable::compile(&RmsBaselinePolicy::default(), &policy);
    let eff = table.lookup(BrokerId::Dhan, 1);

    // Trigger EVERY lock simultaneously: daily lock, weekly/monthly loss, cool-off, max entries,
    // outside window, blocklist, empty L5 book, stale broker capital, ShadowOnly mode!
    let mut locked = PolicyRuntimeState::new(Paise(250_000_000));
    locked.realized_loss_paise = Paise(50_000_000);
    locked.weekly_loss_paise = Paise(50_000_000);
    locked.monthly_loss_paise = Paise(50_000_000);
    locked.locked_until_eod = true;
    locked.cooloff_until_ns = i64::MAX;
    locked.entries_today = 500;
    locked.total_orders_today = 2_000;
    let now_ns = 1_798_600_000_000_000_000_i64;

    let base_locked_ctx = |intent: OrderIntent, qty: u32, open_pos: i32| OrderEvalCtx {
        strategy_id: 1,
        broker_id: BrokerId::Dhan,
        segment: Segment::Opt,
        instrument_id: None,
        underlying_symbol: "NIFTY",
        intent,
        qty,
        lot_size: 75,
        limit_price: Price(2_000_000),
        risk_per_unit_paise: Paise(5_000),
        current_open_pos_qty: open_pos,
        l5_bid0: Price(0),
        l5_ask0: Price(0),
        l5_opposing_top5_qty: 0,
        projected_free_cash_bps: 0,
        current_broker_alloc_paise: Paise(999_999_999),
        current_strategy_alloc_paise: Paise(999_999_999),
        current_segment_alloc_paise: Paise(999_999_999),
        broker_capital_age_ns: 999_000_000_000,
        is_naked_short_option: true,
        is_expiry_day: true,
        is_overnight_hold: true,
        ist_sec_of_day: 60_000, // outside window
        conviction_bps: 100,
        pairwise_corr_bps: 9_900,
    };

    // Normal Opening is blocked immediately.
    assert!(matches!(
        evaluate_order_intent(
            eff,
            &base_locked_ctx(OrderIntent::Opening, 75, 150),
            &locked,
            now_ns
        ),
        ConstraintDecision::Block { .. }
    ));

    // RiskReducing <= abs(open_pos) ALWAYS passes!
    for open_pos in [150_i32, -150_i32] {
        assert_eq!(
            evaluate_order_intent(
                eff,
                &base_locked_ctx(OrderIntent::RiskReducing, 150, open_pos),
                &locked,
                now_ns,
            ),
            ConstraintDecision::Allow
        );
        // EmergencyFlatten <= abs(open_pos) ALWAYS passes!
        assert_eq!(
            evaluate_order_intent(
                eff,
                &base_locked_ctx(OrderIntent::EmergencyFlatten, 150, open_pos),
                &locked,
                now_ns,
            ),
            ConstraintDecision::Allow
        );
        // Position flip guard clamps oversized exit strictly to abs(open_pos)!
        assert_eq!(
            evaluate_order_intent(
                eff,
                &base_locked_ctx(OrderIntent::RiskReducing, 300, open_pos),
                &locked,
                now_ns,
            ),
            ConstraintDecision::ClampQty {
                clamped_qty: 150,
                reason: ClampReason::PositionFlipGuard,
            }
        );
        assert_eq!(
            evaluate_order_intent(
                eff,
                &base_locked_ctx(OrderIntent::EmergencyFlatten, 300, open_pos),
                &locked,
                now_ns,
            ),
            ConstraintDecision::ClampQty {
                clamped_qty: 150,
                reason: ClampReason::PositionFlipGuard,
            }
        );
    }

    // RiskReducing with 0 open position falls back to Opening (blocked under locks).
    assert!(matches!(
        evaluate_order_intent(
            eff,
            &base_locked_ctx(OrderIntent::RiskReducing, 75, 0),
            &locked,
            now_ns,
        ),
        ConstraintDecision::Block { .. }
    ));
    // EmergencyFlatten with 0 open position blocks with PositionFlipZeroOpen.
    assert_eq!(
        evaluate_order_intent(
            eff,
            &base_locked_ctx(OrderIntent::EmergencyFlatten, 75, 0),
            &locked,
            now_ns,
        ),
        ConstraintDecision::Block {
            reason: BlockReason::PositionFlipZeroOpen,
            trip_kill_mode: None,
        }
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn random_single_field_cap_raises_always_flagged_and_tightening_always_allowed(
        delta_loss in 1_i64..10_000_000,
        delta_buf in 1_u16..1_500,
        delta_entries in 1_u16..100,
        open_qty in 1_u32..5_000,
        exit_qty in 1_u32..10_000,
    ) {
        let base = PolicySet::default_constitution();

        let mut looser = base.clone();
        looser.global.risk.max_daily_loss_paise = Paise(base.global.risk.max_daily_loss_paise.0 + delta_loss);
        prop_assert!(is_loosening(&base, &looser).is_loosening);

        let mut tighter = base.clone();
        tighter.global.risk.max_daily_loss_paise = Paise((base.global.risk.max_daily_loss_paise.0 - delta_loss).max(1));
        tighter.global.capital.min_free_cash_buffer_bps = (base.global.capital.min_free_cash_buffer_bps + delta_buf).min(9_000);
        tighter.global.behavior.max_entries_per_day = base.global.behavior.max_entries_per_day.saturating_sub(delta_entries).max(1);
        prop_assert!(!is_loosening(&base, &tighter).is_loosening);

        // RiskReducing is never blocked when open_qty > 0.
        let table = EffectivePolicyTable::compile(&RmsBaselinePolicy::default(), &base);
        let eff = table.lookup(BrokerId::Dhan, 1);
        let mut locked = PolicyRuntimeState::new(Paise(250_000_000));
        locked.locked_until_eod = true;
        locked.cooloff_until_ns = i64::MAX;

        let ctx = OrderEvalCtx {
            strategy_id: 1,
            broker_id: BrokerId::Dhan,
            segment: Segment::Opt,
            instrument_id: None,
            underlying_symbol: "IDEA",
            intent: OrderIntent::RiskReducing,
            qty: exit_qty,
            lot_size: 1,
            limit_price: Price(1_000_000),
            risk_per_unit_paise: Paise(1_000),
            current_open_pos_qty: open_qty as i32,
            l5_bid0: Price(0),
            l5_ask0: Price(0),
            l5_opposing_top5_qty: 0,
            projected_free_cash_bps: 0,
            current_broker_alloc_paise: Paise(0),
            current_strategy_alloc_paise: Paise(0),
            current_segment_alloc_paise: Paise(0),
            broker_capital_age_ns: 999_000_000_000,
            is_naked_short_option: true,
            is_expiry_day: true,
            is_overnight_hold: true,
            ist_sec_of_day: 0,
            conviction_bps: 0,
            pairwise_corr_bps: 10_000,
        };
        let dec = evaluate_order_intent(eff, &ctx, &locked, 100);
        if exit_qty <= open_qty {
            prop_assert_eq!(dec, ConstraintDecision::Allow);
        } else {
            prop_assert_eq!(dec, ConstraintDecision::ClampQty {
                clamped_qty: open_qty,
                reason: ClampReason::PositionFlipGuard,
            });
        }
    }
}
