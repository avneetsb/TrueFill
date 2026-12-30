//! Deterministic SEBI pre-trade compliance verification suite (`tf-p2-f7-t4`):
//! 1. `< 50%` cash-to-collateral breach blocked (`Sebi5050Violation`)
//! 2. 4-snapshot intraday peak margin `> 85%` blocked (`PeakMargin85Cap`)
//! 3. Naked short before hedge-first Tier-1 protective long fill blocked
//! 4. Unsplit quantity exceeding exchange `freeze_qty` blocked
//! 5. Zerodha EQ CNC sell exceeding verified `cnc_holdings` blocked (short-delivery prevention).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use tf_core::{BrokerId, OrderIntent, Paise, Price};
use tf_rms::collateral::evaluate_sebi_50_50;
use tf_rms::escalation::EscalationState;
use tf_rms::gate::{PreTradeRiskInput, RiskRejectCode, RmsBaselinePolicy, evaluate_pre_trade_gate};
use tf_rms::guards::{
    CollarAssetClass, check_cnc_short_delivery, check_freeze_qty_limit,
    check_hedge_first_short_release,
};
use tf_rms::peak_margin::{evaluate_peak_margin, sample_four_peak_snapshots};
use tf_rms::span::calibration::LiveBrokerAccountState;

#[test]
fn enforces_all_five_sebi_pretrade_compliance_controls() {
    let policy = RmsBaselinePolicy::default();
    let now_ns = 1_735_000_100_000_000_000_i64;

    // -------------------------------------------------------------------------
    // Check (a): < 50% cash-to-collateral ratio breach -> Sebi5050Violation
    // -------------------------------------------------------------------------
    let cash_starved_acct = LiveBrokerAccountState {
        broker_id: BrokerId::Dhan,
        available_cash: Paise(30_000_000), // ₹3L cash
        collateral: Paise(120_000_000),    // ₹12L collateral (effective BP capped to 2*3L = ₹6L)
        utilized_margin: Paise(10_000_000),
        fetched_ts_ns: now_ns - 2_000_000_000,
    };
    // Requiring ₹7L margin with only ₹3L cash violates 50:50 cash requirement (needs >= ₹3.5L cash).
    let collat_eval = evaluate_sebi_50_50(
        Paise(70_000_000),
        cash_starved_acct.available_cash,
        cash_starved_acct.collateral,
    );
    assert!(!collat_eval.compliant);
    assert_eq!(collat_eval.effective_buying_power, Paise(60_000_000));

    let sebi_5050_input = PreTradeRiskInput {
        intent: OrderIntent::Opening,
        order_price: Price(1_000_000),
        reference_ltp: Price(1_000_000),
        collar_class: CollarAssetClass::EquityOrFutures,
        order_notional: Paise(20_000_000),
        surveillance_flags: &[],
        broker_account: &cash_starved_acct,
        post_global_margin: Paise(70_000_000),
        post_broker_margin: Paise(70_000_000),
        post_strategy_margin: Paise(70_000_000),
        post_underlying_margin: Paise(70_000_000),
        current_daily_loss: Paise(0),
        current_tail_loss: Paise(1_000_000),
        escalation_state: EscalationState::Normal,
        now_ns,
    };
    assert_eq!(
        evaluate_pre_trade_gate(&policy, &sebi_5050_input),
        Err(RiskRejectCode::Sebi5050Violation)
    );

    // -------------------------------------------------------------------------
    // Check (b): 4-snapshot intraday peak margin > 85% cap -> PeakMargin85Cap
    // -------------------------------------------------------------------------
    let balanced_acct = LiveBrokerAccountState {
        broker_id: BrokerId::Dhan,
        available_cash: Paise(100_000_000), // ₹10L cash
        collateral: Paise(100_000_000),     // ₹10L collateral -> ₹20L effective BP
        utilized_margin: Paise(20_000_000),
        fetched_ts_ns: now_ns - 2_000_000_000,
    };
    // 85% of ₹20L = ₹17L; proposing ₹17.5L (87.5%) MUST be blocked!
    let peak_breach_input = PreTradeRiskInput {
        broker_account: &balanced_acct,
        post_global_margin: Paise(175_000_000),
        post_broker_margin: Paise(175_000_000),
        post_strategy_margin: Paise(90_000_000),
        post_underlying_margin: Paise(90_000_000),
        ..sebi_5050_input.clone()
    };
    assert_eq!(
        evaluate_pre_trade_gate(&policy, &peak_breach_input),
        Err(RiskRejectCode::PeakMargin85Cap)
    );

    let snap_ts = sample_four_peak_snapshots(20_261_230, 20_261_230, now_ns - 10_000, now_ns);
    let peak_sim = evaluate_peak_margin(
        snap_ts,
        [
            Paise(120_000_000),
            Paise(175_000_000),
            Paise(140_000_000),
            Paise(110_000_000),
        ],
        Paise(200_000_000),
        0,
    );
    assert!(!peak_sim.within_85pct_cap);

    // -------------------------------------------------------------------------
    // Check (c): Naked short before hedge-first Tier-1 long leg fill blocked
    // -------------------------------------------------------------------------
    assert!(
        !check_hedge_first_short_release(0, 4, 1, 1),
        "naked short MUST be blocked when 0 hedge lots are filled"
    );
    assert!(
        !check_hedge_first_short_release(2, 3, 1, 1),
        "short lots exceeding filled hedge ratio MUST be blocked"
    );
    assert!(
        check_hedge_first_short_release(2, 2, 1, 1),
        "short lots proportionally covered by filled Tier-1 hedge pass"
    );

    // -------------------------------------------------------------------------
    // Check (d): Unsplit quantity exceeding exchange freeze_qty blocked
    // -------------------------------------------------------------------------
    let nifty_freeze_qty = 1_800_u32;
    assert!(
        !check_freeze_qty_limit(2_400, nifty_freeze_qty),
        "unsplit qty > freeze_qty MUST be blocked pre-trade"
    );
    assert!(
        check_freeze_qty_limit(1_800, nifty_freeze_qty),
        "split child slice <= freeze_qty passes pre-trade check"
    );

    // -------------------------------------------------------------------------
    // Check (e): Zerodha EQ CNC sell exceeding verified cnc_holdings blocked
    // -------------------------------------------------------------------------
    let verified_cnc_qty = 100_i32;
    assert!(
        !check_cnc_short_delivery(true, 150, verified_cnc_qty),
        "Zerodha EQ CNC sell exceeding verified cnc_holdings MUST be blocked"
    );
    assert!(
        !check_cnc_short_delivery(true, 1, 0),
        "Zerodha EQ CNC sell with 0 verified demat holdings MUST be blocked"
    );
    assert!(
        check_cnc_short_delivery(true, 100, verified_cnc_qty),
        "Zerodha EQ CNC sell within verified cnc_holdings passes"
    );
    assert!(
        check_cnc_short_delivery(false, 500, 0),
        "Intraday MIS order is not constrained by CNC demat holdings"
    );
}
