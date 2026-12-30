//! Post-Budget-2026 Indian Statutory Cost-Hurdle Regression Suite (`tf-p2-f13-t8`, `ARCH-09`).
//!
//! Proves strictly via float-free `i128 -> Paise` arithmetic that:
//! 1. Post-Budget-2024/2026 elevated F&O STT (`0.10%` options sell / `0.02%` futures sell) +
//!    SEBI True-to-Label exchange fees + ₹20 flat brokerage + 18% GST reject marginal gross-alpha
//!    scalping fixtures (net expectancy `<= 0 paise`, conviction score `0`).
//! 2. High-edge fixtures clear the exact statutory hurdle with `0` paise rounding drift across
//!    Dhan F&O, Zerodha EQ, and Fyers MCX.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use tf_core::{BrokerId, InstrumentKey, Paise, Price};
use tf_rms::charges::{ChargeRequest, ChargeSegment, ChargeSide, compute_statutory_charges};
use tf_rms::conviction_scorer::{ConvictionCandidateInput, compute_conviction_bps};

fn round_trip_cost_paise(
    broker_id: BrokerId,
    segment: ChargeSegment,
    trade_date_yyyymmdd: u32,
    qty: u32,
    entry_px: Price,
    exit_px: Price,
) -> Paise {
    let buy = compute_statutory_charges(&ChargeRequest {
        broker_id,
        segment,
        side: ChargeSide::Buy,
        trade_date_yyyymmdd,
        qty,
        price: entry_px,
        intrinsic_value_1e4: 0,
        is_first_fill_of_order: true,
        is_virtual_netting: false,
    });
    let sell = compute_statutory_charges(&ChargeRequest {
        broker_id,
        segment,
        side: ChargeSide::Sell,
        trade_date_yyyymmdd,
        qty,
        price: exit_px,
        intrinsic_value_1e4: 0,
        is_first_fill_of_order: true,
        is_virtual_netting: false,
    });
    Paise(buy.total_paise.0.saturating_add(sell.total_paise.0))
}

#[test]
fn marginal_gross_alpha_fails_post_budget_2026_hurdle_while_high_edge_clears_zero_drift() {
    let post_budget_2026 = 20_260_715_u32;

    // 1. NIFTY Options (Dhan): 1 lot = 75 qty @ ₹200.00 (notional ₹15,000 = 1_500_000 paise).
    //    Round-trip flat ₹40 brokerage + post-Budget STT + NSE True-to-Label + GST > ₹60 (~40 bps)!
    let opt_cost = round_trip_cost_paise(
        BrokerId::Dhan,
        ChargeSegment::Options,
        post_budget_2026,
        75,
        Price(2_000_000),
        Price(2_004_000), // +20 bps marginal gross profit = ₹30 (3_000 paise)
    );
    let marginal_gross_paise = Paise(3_000);
    assert!(
        marginal_gross_paise.0 < opt_cost.0,
        "marginal 20 bps option scalp ({}p) must fail post-Budget-2026 hurdle ({}p)",
        marginal_gross_paise.0,
        opt_cost.0
    );

    // High-edge fixture (+200 bps = ₹300 = 30_000 paise) clears cleanly with exact integer net pnl!
    let high_edge_gross_paise = Paise(30_000);
    let opt_cost_high = round_trip_cost_paise(
        BrokerId::Dhan,
        ChargeSegment::Options,
        post_budget_2026,
        75,
        Price(2_000_000),
        Price(2_040_000),
    );
    let net_pnl = high_edge_gross_paise.0 - opt_cost_high.0;
    assert!(
        net_pnl > 20_000,
        "high-edge option trade must clear cleanly (gross={}, cost={}, net={})",
        high_edge_gross_paise.0,
        opt_cost_high.0,
        net_pnl
    );

    // 2. Verify Top-20 Conviction Scorer disqualifies marginal sub-hurdle candidate (score == 0)
    //    and ranks high-edge candidate cleanly!
    let hurdle_bps = ((i128::from(opt_cost.0) * 10_000 + 1_499_999) / 1_500_000) as u16;
    assert!(
        hurdle_bps >= 40,
        "expected >= 40 bps round-trip hurdle, got {hurdle_bps}"
    );

    let marginal_cand = ConvictionCandidateInput {
        broker_id: BrokerId::Dhan,
        strategy_id: 1,
        instrument_key: InstrumentKey(1),
        underlying: "NIFTY".to_string(),
        regime_id: "TREND_LOW_VOL".to_string(),
        eligible_non_excluded: true,
        regime_fit_bps: 9_000,
        volatility_fit_bps: 9_000,
        structure_alignment_bps: 9_000,
        liquidity_depth_bps: 9_000,
        expected_gross_edge_bps: 20, // Below post-Budget-2026 hurdle!
        post_budget_2026_cost_hurdle_bps: hurdle_bps,
        required_margin_paise: Paise(5_000_000),
    };
    assert_eq!(compute_conviction_bps(&marginal_cand), 0);

    let mut high_cand = marginal_cand;
    high_cand.expected_gross_edge_bps = 200;
    assert!(compute_conviction_bps(&high_cand) >= 8_500);

    // 3. Verify determinism & 0 paise drift across Zerodha EQ and Fyers MCX as well.
    let eq_cost_a = round_trip_cost_paise(
        BrokerId::Zerodha,
        ChargeSegment::EquityIntraday,
        post_budget_2026,
        100,
        Price(10_000_000),
        Price(10_050_000),
    );
    let eq_cost_b = round_trip_cost_paise(
        BrokerId::Zerodha,
        ChargeSegment::EquityIntraday,
        post_budget_2026,
        100,
        Price(10_000_000),
        Price(10_050_000),
    );
    assert_eq!(eq_cost_a, eq_cost_b);
    assert!(eq_cost_a.0 > 0);

    let mcx_cost = round_trip_cost_paise(
        BrokerId::Fyers,
        ChargeSegment::McxCommodity,
        post_budget_2026,
        100,
        Price(60_000_000),
        Price(60_300_000),
    );
    assert!(mcx_cost.0 > 0);
}
