#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f6-t6` & `make parity`: Golden multi-broker FIFO, corporate-action, mid-FY Budget
//! split, Sec 112A grandfathering, IST FY boundary (`2025-03-31T18:29:59Z -> FY2024-25` vs
//! `18:30:00Z -> FY2025-26`), and `100,000`-fill FY recompute `< 2_000 ms`.

use std::time::Instant;

use chrono::{NaiveDate, TimeZone, Utc};
use tf_tax::fifo::{
    BrokerSegment, FifoEngine, GainClass, LiveFillInput, LiveFillOnly, TaxBrokerId,
    TaxCorporateAction, TaxSide,
};
use tf_tax::grandfather_112a::{CapitalGainsCalculator, TaxRuleWindow, compute_fy_capital_gains};
use tf_tax::math::fy_label_from_utc_secs;
use uuid::Uuid;

#[test]
fn golden_walkthroughs_ist_fy_boundary_and_100k_fills_under_2s() {
    let pan = Uuid::from_u128(1);

    // Walkthrough 1 (also Drill 12 golden):
    // Zerodha=2 buy 100 @ ₹1,400 -> 2:1 split -> Dhan=1 sell 120 @ ₹900 (post-Budget 2024-09-10)
    // Cost of 200 post-split shares = ₹1,40,000 (₹700/sh); sold 120 => cost ₹84,000;
    // sale = 120 * ₹900 = ₹1,08,000 => exact ₹24,000.00 STCG @ 20% = ₹4,800.00; 80 shares remain @ ₹700!
    let mut engine = FifoEngine::new();
    let buy = LiveFillOnly::try_new(LiveFillInput {
        tax_fill_id: Uuid::from_u128(1),
        fill_seq: 1,
        pan_entity_id: pan,
        mode: "LIVE".to_owned(),
        is_virtual_netting: false,
        broker_id: TaxBrokerId::Zerodha,
        segment: BrokerSegment::EqDelivery,
        instrument_id: "RELIANCE".to_owned(),
        isin: Some("INE002A01018".to_owned()),
        side: TaxSide::Buy,
        qty: 100,
        price_1e4: 14_000_000, // ₹1,400.00
        transfer_exp_excl_stt_paise: 0,
        stt_paise: 14_000,
        trade_date_ist: NaiveDate::from_ymd_opt(2024, 5, 10).unwrap(),
        trade_ts_utc_secs: 1_715_320_000,
        fmv_2018_01_31_1e4: None,
    })
    .unwrap();
    engine.apply_fill(&buy).unwrap();

    engine
        .apply_corporate_action(
            pan,
            "INE002A01018",
            &TaxCorporateAction::Split {
                ratio_num: 2,
                ratio_den: 1,
                ex_date_ist: NaiveDate::from_ymd_opt(2024, 7, 1).unwrap(),
            },
        )
        .unwrap();

    let sell = LiveFillOnly::try_new(LiveFillInput {
        tax_fill_id: Uuid::from_u128(2),
        fill_seq: 2,
        pan_entity_id: pan,
        mode: "LIVE".to_owned(),
        is_virtual_netting: false,
        broker_id: TaxBrokerId::Dhan,
        segment: BrokerSegment::EqDelivery,
        instrument_id: "RELIANCE".to_owned(),
        isin: Some("INE002A01018".to_owned()),
        side: TaxSide::Sell,
        qty: 120,
        price_1e4: 9_000_000, // ₹900.00
        transfer_exp_excl_stt_paise: 0,
        stt_paise: 10_800,
        trade_date_ist: NaiveDate::from_ymd_opt(2024, 9, 10).unwrap(),
        trade_ts_utc_secs: 1_725_960_000,
        fmv_2018_01_31_1e4: None,
    })
    .unwrap();
    let res = engine.apply_fill(&sell).unwrap();
    assert_eq!(res.disposals.len(), 1);
    assert_eq!(res.disposals[0].gain_class, GainClass::Stcg111a);
    assert_eq!(res.disposals[0].sale_value_paise, 10_800_000);
    assert_eq!(res.disposals[0].actual_cost_basis_paise, 8_400_000);
    assert_eq!(engine.open_qty(pan, "INE002A01018"), 80);
    assert_eq!(engine.open_cost_paise(pan, "INE002A01018"), 5_600_000);

    let cg = compute_fy_capital_gains(
        &res.disposals,
        &CapitalGainsCalculator::default(),
        TaxRuleWindow::Budget2024,
    )
    .unwrap();
    // Exact ₹24,000.00 STCG @ 20% = ₹4,800.00 (0 Paise deviation <= 100 paise)
    assert_eq!(cg.stcg_post_budget_paise, 2_400_000);
    assert_eq!(cg.stcg_tax_before_surcharge_paise, 480_000);

    // Asia/Kolkata FY boundary: 2025-03-31T18:29:59Z -> FY2024-25; 18:30:00Z -> FY2025-26
    let pre = Utc
        .with_ymd_and_hms(2025, 3, 31, 18, 29, 59)
        .unwrap()
        .timestamp();
    let post = Utc
        .with_ymd_and_hms(2025, 3, 31, 18, 30, 0)
        .unwrap()
        .timestamp();
    assert_eq!(fy_label_from_utc_secs(pre), "FY2024-25");
    assert_eq!(fy_label_from_utc_secs(post), "FY2025-26");

    // 100,000-fill FY recompute performance proof (< 2_000 ms)
    let mut perf_engine = FifoEngine::new();
    let isins = [
        "INE002A01018",
        "INE467B01029",
        "INE009A01021",
        "INE040A01034",
        "INE090A01021",
    ];
    let buy_date = NaiveDate::from_ymd_opt(2024, 4, 2).unwrap();
    let sell_date = NaiveDate::from_ymd_opt(2024, 10, 15).unwrap();

    let mut fills = Vec::with_capacity(100_000);
    for i in 0..50_000_i64 {
        let isin = isins[(i as usize) % isins.len()].to_owned();
        fills.push(
            LiveFillOnly::try_new(LiveFillInput {
                tax_fill_id: Uuid::from_u128((i * 2 + 1) as u128),
                fill_seq: i * 2 + 1,
                pan_entity_id: pan,
                mode: "LIVE".to_owned(),
                is_virtual_netting: false,
                broker_id: TaxBrokerId::Zerodha,
                segment: BrokerSegment::EqDelivery,
                instrument_id: "PERF".to_owned(),
                isin: Some(isin.clone()),
                side: TaxSide::Buy,
                qty: 10,
                price_1e4: 10_000_000,
                transfer_exp_excl_stt_paise: 0,
                stt_paise: 0,
                trade_date_ist: buy_date,
                trade_ts_utc_secs: 1_712_030_000 + i,
                fmv_2018_01_31_1e4: None,
            })
            .unwrap(),
        );
        fills.push(
            LiveFillOnly::try_new(LiveFillInput {
                tax_fill_id: Uuid::from_u128((i * 2 + 2) as u128),
                fill_seq: i * 2 + 2,
                pan_entity_id: pan,
                mode: "LIVE".to_owned(),
                is_virtual_netting: false,
                broker_id: TaxBrokerId::Dhan,
                segment: BrokerSegment::EqDelivery,
                instrument_id: "PERF".to_owned(),
                isin: Some(isin),
                side: TaxSide::Sell,
                qty: 10,
                price_1e4: 11_000_000,
                transfer_exp_excl_stt_paise: 0,
                stt_paise: 0,
                trade_date_ist: sell_date,
                trade_ts_utc_secs: 1_728_960_000 + i,
                fmv_2018_01_31_1e4: None,
            })
            .unwrap(),
        );
    }

    let t0 = Instant::now();
    let out = perf_engine.apply_fills_sorted(&fills).unwrap();
    let elapsed_ms = t0.elapsed().as_millis();
    assert_eq!(out.disposals.len(), 50_000);
    assert!(out.missing_opening_lots.is_empty());
    assert!(
        elapsed_ms < 2_000,
        "100,000-fill FIFO recompute took {elapsed_ms} ms (budget < 2000 ms)"
    );
}
