#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f7-t2`: ICAI turnover (2022 revised + legacy option-sale toggle), Sec 36(1)(xv) STT
//! deduction, Sec 44AB 80%/95%/100% alerting, 8-year/4-year loss set-off with Sec 139(1) guard,
//! and Advance Tax + Sec 234B/234C interest with post-installment CG proviso & Rule 119A rounding.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use tf_tax::advance_tax::{AdvanceTaxInput, estimate_advance_tax_and_interest, scan_tlh_radar};
use tf_tax::business::{
    BusinessExpense, BusinessHead, BusinessTradeRow, Sec44abAlertLevel, compute_business_income,
};
use tf_tax::fifo::{FifoLot, GainClass, TaxBrokerId};
use tf_tax::setoff::{
    CurrentYearHeadIncomes, LossCarryForwardBucket, LossHead, compute_loss_setoff,
};
use uuid::Uuid;

#[test]
fn icai_turnover_sec44ab_alerts_setoff_and_advance_tax_234bc() {
    let d = NaiveDate::from_ymd_opt(2024, 11, 15).unwrap();
    let rows = vec![
        BusinessTradeRow {
            business_head: BusinessHead::SpeculativeIntraday,
            instrument_id: "RELIANCE-EQ".to_owned(),
            close_date_ist: d,
            gross_pnl_paise: 500_000_000, // +₹50L
            option_sale_premium_paise: 0,
            stt_ctt_paise: 1_000_000, // ₹10k STT (deductible under Sec 36(1)(xv)!)
            other_charges_paise: 500_000,
            is_itm_physical_delivery: false,
        },
        BusinessTradeRow {
            business_head: BusinessHead::NonSpeculativeFnoMcx,
            instrument_id: "NIFTY24NOV24000CE".to_owned(),
            close_date_ist: d,
            gross_pnl_paise: -8_100_000_000, // -₹8.1 Cr -> |pnl| = ₹8.1 Cr!
            option_sale_premium_paise: 1_000_000_000, // ₹1 Cr premium
            stt_ctt_paise: 2_500_000,
            other_charges_paise: 1_000_000,
            is_itm_physical_delivery: true,
        },
    ];
    let expenses = vec![BusinessExpense {
        category: "DATA_FEED".to_owned(),
        amount_paise: 500_000,
        incurred_date_ist: d,
        receipt_sha256: "abc".to_owned(),
        notes: "NSE feed".to_owned(),
    }];

    // 2022 revised ICAI: sum(|pnl|) = ₹0.5 Cr + ₹8.1 Cr = ₹8.6 Cr (86% of ₹10 Cr => Warn80Pct)
    let rev = compute_business_income(&rows, &expenses, false, false).unwrap();
    assert_eq!(rev.total_icai_turnover_paise, 8_600_000_000);
    assert_eq!(rev.total_stt_deducted_paise, 3_500_000);
    assert_eq!(rev.itm_physical_delivery_count, 1);
    assert_eq!(rev.sec_44ab_alert, Sec44abAlertLevel::Warn80Pct);
    assert_eq!(
        rev.emitted_p1_alert_code.as_deref(),
        Some("TAX_SEC_44AB_THRESHOLD_80PCT")
    );

    // Legacy ICAI adds ₹1 Cr option sale premium => ₹9.6 Cr (96% => Warn95Pct)!
    let legacy = compute_business_income(&rows, &expenses, true, false).unwrap();
    assert_eq!(legacy.total_icai_turnover_paise, 9_600_000_000);
    assert_eq!(legacy.sec_44ab_alert, Sec44abAlertLevel::Warn95Pct);
    assert_eq!(
        legacy.emitted_p1_alert_code.as_deref(),
        Some("TAX_SEC_44AB_THRESHOLD_95PCT")
    );

    // Loss set-off:
    // - Speculative loss from FY2019-20 (age 5 > 4y) MUST lapse!
    // - Belated FY2022-23 STCL (filed_within_sec_139_1 = false) MUST lapse!
    // - Timely FY2022-23 LTCL offsets current-year LTCG only (never STCG).
    // - Current-year non-speculative loss offsets speculative profit then STCG.
    let setoff = compute_loss_setoff(
        CurrentYearHeadIncomes {
            fy_start_year: 2024,
            stcg_paise: 10_000_000,
            ltcg_paise: 8_000_000,
            speculative_paise: 3_000_000,
            non_speculative_paise: -5_000_000,
            current_fy_filed_within_sec_139_1: true,
        },
        &[
            LossCarryForwardBucket {
                origin_fy_start_year: 2019,
                head: LossHead::Speculative,
                remaining_loss_paise: 1_000_000,
                filed_within_sec_139_1: true,
            },
            LossCarryForwardBucket {
                origin_fy_start_year: 2022,
                head: LossHead::Stcl,
                remaining_loss_paise: 2_000_000,
                filed_within_sec_139_1: false,
            },
            LossCarryForwardBucket {
                origin_fy_start_year: 2022,
                head: LossHead::Ltcl,
                remaining_loss_paise: 6_000_000,
                filed_within_sec_139_1: true,
            },
        ],
    );
    assert_eq!(setoff.lapsed_loss_paise, 3_000_000);
    assert_eq!(setoff.taxable_speculative_paise, 0);
    assert_eq!(setoff.taxable_stcg_paise, 8_000_000);
    assert_eq!(setoff.taxable_ltcg_paise, 2_000_000);

    // Advance Tax:
    // 1. Below ₹10,000 floor -> not applicable, ₹0 interest.
    let below_floor = estimate_advance_tax_and_interest(&AdvanceTaxInput {
        non_cg_tax_paise: 900_000, // ₹9,000
        cg_tax_by_quarter_paise: [0, 0, 0, 0],
        cg_tax_after_mar15_paise: 0,
        tds_tcs_credit_paise: 0,
        cumulative_paid_by_due_date_paise: [0, 0, 0, 0],
        total_paid_by_mar31_paise: 0,
        sec_234b_months: 4,
    })
    .unwrap();
    assert!(!below_floor.advance_tax_applicable);
    assert_eq!(below_floor.total_interest_paise, 0);

    // 2. Post-installment CG proviso + Q1 12% / Q2 36% safe harbors -> ₹0 234C & ₹0 234B!
    let safe_harbor = estimate_advance_tax_and_interest(&AdvanceTaxInput {
        non_cg_tax_paise: 10_000_000, // ₹1,00,000 regular tax
        // ₹50,000 CG realized ONLY in Q3 (Oct–Dec)! Q1/Q2 safe harbors ignore Q3 CG!
        cg_tax_by_quarter_paise: [0, 0, 5_000_000, 0],
        cg_tax_after_mar15_paise: 0,
        tds_tcs_credit_paise: 0,
        cumulative_paid_by_due_date_paise: [1_200_000, 3_600_000, 12_500_000, 15_000_000],
        total_paid_by_mar31_paise: 15_000_000,
        sec_234b_months: 4,
    })
    .unwrap();
    assert!(safe_harbor.advance_tax_applicable);
    assert_eq!(safe_harbor.total_sec_234c_interest_paise, 0);
    assert_eq!(safe_harbor.sec_234b_interest_paise, 0);

    // 3. Zero advance tax paid on ₹1,00,550 tax -> Rule 119A floors shortfalls to ₹100 multiples!
    let default_case = estimate_advance_tax_and_interest(&AdvanceTaxInput {
        non_cg_tax_paise: 10_055_000,
        cg_tax_by_quarter_paise: [0, 0, 0, 0],
        cg_tax_after_mar15_paise: 0,
        tds_tcs_credit_paise: 0,
        cumulative_paid_by_due_date_paise: [0, 0, 0, 0],
        total_paid_by_mar31_paise: 0,
        sec_234b_months: 4,
    })
    .unwrap();
    assert!(default_case.total_sec_234c_interest_paise > 0);
    assert_eq!(default_case.sec_234b_interest_paise, 402_000); // ₹1,00,500 * 1% * 4m = ₹4,020

    // 4. TLH radar surfaces unrealized STCL candidate.
    let mut ltp = BTreeMap::new();
    ltp.insert("INE002A01018".to_owned(), 8_000_000); // ₹800
    let lot = FifoLot {
        lot_id: Uuid::from_u128(1),
        pan_entity_id: Uuid::from_u128(1),
        isin: "INE002A01018".to_owned(),
        origin_fill_id: Uuid::from_u128(1),
        origin_broker_id: TaxBrokerId::Zerodha,
        buy_date_ist: NaiveDate::from_ymd_opt(2024, 8, 1).unwrap(),
        buy_ts_utc_secs: 1_722_470_400,
        fill_seq: 1,
        original_qty: 100,
        remaining_qty: 100,
        remaining_cost_paise: 10_000_000, // ₹1,00,000 cost vs ₹80,000 MV -> ₹20,000 loss
        adjusted_unit_cost_1e4: 10_000_000,
        fmv_2018_01_31_1e4: None,
        corp_action_lineage: Vec::new(),
    };
    let tlh = scan_tlh_radar(&[lot], &ltp, d, 500_000).unwrap();
    assert_eq!(tlh.len(), 1);
    assert_eq!(tlh[0].gain_class, GainClass::Stcg111a);
    assert_eq!(tlh[0].unrealized_loss_paise, 2_000_000);
}
