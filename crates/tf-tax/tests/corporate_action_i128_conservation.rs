#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f6-t4`: Exact `i128` corporate-action rational transforms (Split, Bonus, Demerger,
//! Merger, SymbolRename) conserving aggregate cost basis to `0 Paise` drift and preserving
//! statutory `buy_date_ist` rules (`Sec 47(vid)`).

use chrono::NaiveDate;
use tf_tax::fifo::{
    BrokerSegment, FifoEngine, LiveFillInput, LiveFillOnly, TaxBrokerId, TaxCorporateAction,
    TaxSide,
};
use tf_tax::math::{consume_fifo_tranche, round_half_even_i128, split_demerger_cost};
use uuid::Uuid;

#[test]
fn corporate_actions_conserve_cost_basis_to_zero_paise_drift() {
    let pan = Uuid::from_u128(7);
    let orig_date = NaiveDate::from_ymd_opt(2022, 6, 15).unwrap();
    let mut engine = FifoEngine::new();

    // Buy 37 shares @ ₹1,333.33 = ₹49,333.21 (4_933_321 paise) — prime qty to stress rounding!
    let buy = LiveFillOnly::try_new(LiveFillInput {
        tax_fill_id: Uuid::from_u128(100),
        fill_seq: 1,
        pan_entity_id: pan,
        mode: "LIVE".to_owned(),
        is_virtual_netting: false,
        broker_id: TaxBrokerId::Zerodha,
        segment: BrokerSegment::EqDelivery,
        instrument_id: "RELIANCE".to_owned(),
        isin: Some("INE002A01018".to_owned()),
        side: TaxSide::Buy,
        qty: 37,
        price_1e4: 13_333_300,
        transfer_exp_excl_stt_paise: 0,
        stt_paise: 0,
        trade_date_ist: orig_date,
        trade_ts_utc_secs: 1_655_251_200,
        fmv_2018_01_31_1e4: None,
    })
    .unwrap();
    engine.apply_fill(&buy).unwrap();
    let initial_cost = engine.open_cost_paise(pan, "INE002A01018");
    assert_eq!(initial_cost, 4_933_321);

    // 1. 3:1 Split -> 111 shares, buy_date preserved, 0 Paise drift!
    engine
        .apply_corporate_action(
            pan,
            "INE002A01018",
            &TaxCorporateAction::Split {
                ratio_num: 3,
                ratio_den: 1,
                ex_date_ist: NaiveDate::from_ymd_opt(2023, 1, 10).unwrap(),
            },
        )
        .unwrap();
    assert_eq!(engine.open_qty(pan, "INE002A01018"), 111);
    assert_eq!(engine.open_cost_paise(pan, "INE002A01018"), initial_cost);
    assert_eq!(
        engine.open_lots(pan, "INE002A01018")[0].buy_date_ist,
        orig_date
    );

    // 2. Tax-neutral Sec 47(vid) Demerger: 468 bps (4.68%) to JIOFIN (INE758E01017), 1:1 ratio.
    engine
        .apply_corporate_action(
            pan,
            "INE002A01018",
            &TaxCorporateAction::Demerger {
                resulting_isin: "INE758E01017".to_owned(),
                demerged_cost_bps: 468,
                ratio_num: 1,
                ratio_den: 1,
                ex_date_ist: NaiveDate::from_ymd_opt(2023, 7, 20).unwrap(),
            },
        )
        .unwrap();
    let parent_cost = engine.open_cost_paise(pan, "INE002A01018");
    let jio_cost = engine.open_cost_paise(pan, "INE758E01017");
    assert_eq!(
        parent_cost + jio_cost,
        initial_cost,
        "0 Paise demerger conservation"
    );
    assert_eq!(
        engine.open_lots(pan, "INE758E01017")[0].buy_date_ist,
        orig_date,
        "Sec 47(vid) must preserve original buy date on demerged shares"
    );

    // 3. 1:1 Bonus on parent: creates separate ₹0 cost lot with buy_date = allotment_date!
    let bonus_date = NaiveDate::from_ymd_opt(2024, 10, 28).unwrap();
    engine
        .apply_corporate_action(
            pan,
            "INE002A01018",
            &TaxCorporateAction::Bonus {
                bonus_num: 1,
                held_den: 1,
                allotment_date_ist: bonus_date,
            },
        )
        .unwrap();
    let lots = engine.open_lots(pan, "INE002A01018");
    assert_eq!(lots.len(), 2);
    assert_eq!(lots[1].remaining_qty, 111);
    assert_eq!(lots[1].remaining_cost_paise, 0);
    assert_eq!(lots[1].buy_date_ist, bonus_date);
    assert_eq!(engine.open_cost_paise(pan, "INE002A01018"), parent_cost);

    // 4. Merger of JIOFIN into target ISIN preserves buy_date & exact cost basis!
    engine
        .apply_corporate_action(
            pan,
            "INE758E01017",
            &TaxCorporateAction::Merger {
                target_isin: "INE999Z01011".to_owned(),
                ratio_num: 2,
                ratio_den: 1,
                ex_date_ist: NaiveDate::from_ymd_opt(2024, 12, 1).unwrap(),
            },
        )
        .unwrap();
    assert_eq!(engine.open_qty(pan, "INE758E01017"), 0);
    assert_eq!(engine.open_qty(pan, "INE999Z01011"), 222);
    assert_eq!(engine.open_cost_paise(pan, "INE999Z01011"), jio_cost);
    assert_eq!(
        engine.open_lots(pan, "INE999Z01011")[0].buy_date_ist,
        orig_date
    );

    // 5. Partial tranche drain across prime shares guarantees 0 Paise conservation!
    let mut rem_cost = 10_000_001_i64;
    let mut rem_qty = 37_i64;
    let mut sum_consumed = 0_i64;
    for chunk in [7_i64, 11, 5, 14] {
        let (c, left) = consume_fifo_tranche(rem_cost, rem_qty, chunk).unwrap();
        sum_consumed += c;
        rem_cost = left;
        rem_qty -= chunk;
    }
    assert_eq!(rem_qty, 0);
    assert_eq!(rem_cost, 0);
    assert_eq!(sum_consumed, 10_000_001);

    let (p, d) = split_demerger_cost(9_999_999, 3333).unwrap();
    assert_eq!(p + d, 9_999_999);
    assert_eq!(round_half_even_i128(3, 2).unwrap(), 2);
}
