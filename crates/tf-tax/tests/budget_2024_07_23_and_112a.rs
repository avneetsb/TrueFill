#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_arguments
)]
//! `tf-p4-f6-t3`: Pre/post `2024-07-23` Union Budget STCG/LTCG rate split, single aggregate
//! `₹1,25,000` Sec 112A exemption (higher-rate-first + CA variance note), Jan 31, 2018
//! grandfathering FMV, 15% surcharge cap, 4% cess, and strict STT exclusion.

use chrono::NaiveDate;
use tf_tax::fifo::{GainClass, MatchedDisposal, TaxBrokerId};
use tf_tax::grandfather_112a::{
    CapitalGainsCalculator, POST_BUDGET_LTCG_BPS, POST_BUDGET_STCG_BPS, PRE_BUDGET_LTCG_BPS,
    PRE_BUDGET_STCG_BPS, TaxRuleWindow, TransferChargeKind, compute_fy_capital_gains,
    deductible_for_capital_gains, sec_112a_unit_cost_1e4,
};
use uuid::Uuid;

fn disposal(
    buy: (i32, u32, u32),
    sell: (i32, u32, u32),
    class: GainClass,
    qty: i64,
    sale_paise: i64,
    cost_paise: i64,
    fmv_2018_1e4: Option<i64>,
    exp_excl_stt: i64,
    stt: i64,
) -> MatchedDisposal {
    MatchedDisposal {
        disposal_id: Uuid::from_u128(1),
        pan_entity_id: Uuid::from_u128(1),
        sell_fill_id: Uuid::from_u128(2),
        buy_lot_id: Uuid::from_u128(3),
        buy_broker_id: TaxBrokerId::Zerodha,
        sell_broker_id: TaxBrokerId::Dhan,
        isin: "INE002A01018".to_owned(),
        matched_qty: qty,
        buy_date_ist: NaiveDate::from_ymd_opt(buy.0, buy.1, buy.2).unwrap(),
        sell_date_ist: NaiveDate::from_ymd_opt(sell.0, sell.1, sell.2).unwrap(),
        holding_days: 400,
        gain_class: class,
        sale_value_paise: sale_paise,
        actual_cost_basis_paise: cost_paise,
        fmv_2018_01_31_1e4: fmv_2018_1e4,
        transfer_exp_excl_stt_paise: exp_excl_stt,
        stt_excluded_paise: stt,
    }
}

#[test]
fn stt_strictly_excluded_and_sec_112a_grandfathering_exact() {
    assert!(!deductible_for_capital_gains(TransferChargeKind::Stt));
    assert!(!deductible_for_capital_gains(TransferChargeKind::Ctt));
    assert!(deductible_for_capital_gains(TransferChargeKind::Brokerage));
    assert!(deductible_for_capital_gains(TransferChargeKind::StampDuty));

    let pre_2018 = NaiveDate::from_ymd_opt(2017, 5, 10).unwrap();
    // Case A: actual=₹100, FMV=₹250, sale=₹300 => max(100, min(250, 300)) = ₹250
    let (cost_a, gf_a) = sec_112a_unit_cost_1e4(pre_2018, 1_000_000, 3_000_000, Some(2_500_000));
    assert_eq!(cost_a, 2_500_000);
    assert!(gf_a);

    // Case B: actual=₹100, FMV=₹250, sale=₹180 => max(100, min(250, 180)) = ₹180 (no artificial loss)
    let (cost_b, gf_b) = sec_112a_unit_cost_1e4(pre_2018, 1_000_000, 1_800_000, Some(2_500_000));
    assert_eq!(cost_b, 1_800_000);
    assert!(gf_b);

    // Case C: actual=₹200, FMV=₹250, sale=₹150 => max(200, min(250, 150)) = ₹200 (real loss preserved)
    let (cost_c, gf_c) = sec_112a_unit_cost_1e4(pre_2018, 2_000_000, 1_500_000, Some(2_500_000));
    assert_eq!(cost_c, 2_000_000);
    assert!(!gf_c);
}

#[test]
fn mid_fy_budget_2024_split_higher_rate_first_exemption_and_surcharge_cap() {
    let disposals = vec![
        // Pre-Budget STCG on 2024-07-22: ₹1,00,000 gain @ 15% = ₹15,000 (STT ₹2,000 NOT deducted!)
        disposal(
            (2024, 4, 1),
            (2024, 7, 22),
            GainClass::Stcg111a,
            100,
            20_000_000,
            10_000_000,
            None,
            0,
            200_000,
        ),
        // Post-Budget STCG on 2024-07-23: ₹1,00,000 gain @ 20% = ₹20,000
        disposal(
            (2024, 5, 1),
            (2024, 7, 23),
            GainClass::Stcg111a,
            100,
            20_000_000,
            10_000_000,
            None,
            0,
            200_000,
        ),
        // Pre-Budget LTCG on 2024-06-15 (grandfathered pre-2018): buy ₹100, FMV ₹200, sell ₹300 x 1000
        // => effective cost ₹2,00,000, sale ₹3,00,000 => ₹1,00,000 pre-Budget LTCG @ 10%
        disposal(
            (2016, 3, 1),
            (2024, 6, 15),
            GainClass::Ltcg112a,
            1_000,
            30_000_000,
            10_000_000,
            Some(2_000_000),
            0,
            30_000,
        ),
        // Post-Budget LTCG on 2024-09-10: ₹2,00,000 post-Budget LTCG @ 12.5%
        disposal(
            (2022, 1, 10),
            (2024, 9, 10),
            GainClass::Ltcg112a,
            1_000,
            40_000_000,
            20_000_000,
            None,
            0,
            40_000,
        ),
    ];

    // Taxpayer in 25% surcharge slab -> equity CG surcharge MUST cap at 15%!
    let calc = CapitalGainsCalculator::with_surcharge_bps(2_500);
    let summary = compute_fy_capital_gains(&disposals, &calc, TaxRuleWindow::Budget2024).unwrap();

    assert_eq!(
        summary.priced_disposals[0].applied_rate_bps,
        PRE_BUDGET_STCG_BPS
    );
    assert_eq!(
        summary.priced_disposals[1].applied_rate_bps,
        POST_BUDGET_STCG_BPS
    );
    assert_eq!(
        summary.priced_disposals[2].applied_rate_bps,
        PRE_BUDGET_LTCG_BPS
    );
    assert!(summary.priced_disposals[2].grandfathered_applied);
    assert_eq!(summary.priced_disposals[2].net_gain_paise, 10_000_000);
    assert_eq!(
        summary.priced_disposals[3].applied_rate_bps,
        POST_BUDGET_LTCG_BPS
    );

    // STCG tax = ₹15,000 + ₹20,000 = ₹35,000 (3_500_000 paise)
    assert_eq!(summary.stcg_tax_before_surcharge_paise, 3_500_000);

    // Single aggregate ₹1,25,000 exemption applied higher-rate-first:
    // ₹1,25,000 deducted from post-Budget ₹2,00,000 => ₹75,000 @ 12.5% = ₹9,375
    // + pre-Budget ₹1,00,000 @ 10% = ₹10,000 => total LTCG base tax = ₹19,375 (1_937_500 paise)
    assert_eq!(summary.ltcg_exemption_applied_paise, 12_500_000);
    assert_eq!(summary.ltcg_exemption_post_budget_paise, 12_500_000);
    assert_eq!(summary.ltcg_exemption_pre_budget_paise, 0);
    assert_eq!(summary.ltcg_tax_before_surcharge_paise, 1_937_500);

    // Chronological comparison: ₹1,00,000 exempt pre-Budget + ₹25,000 exempt post-Budget =>
    // ₹1,75,000 @ 12.5% = ₹21,875 => variance = ₹2,500 (250_000 paise)!
    assert!(summary.chronological_ca_variance_note.is_some());
    assert_eq!(summary.chronological_variance_paise, 250_000);

    // Base tax = ₹54,375 (5_437_500); surcharge capped at 15% = ₹8,156.25 (815_625)
    // Tax + surcharge = 6_253_125; 4% cess = 250_125; total = 6_503_250 paise!
    assert_eq!(summary.surcharge_paise, 815_625);
    assert_eq!(summary.cess_paise, 250_125);
    assert_eq!(summary.total_cg_tax_paise, 6_503_250);
}
