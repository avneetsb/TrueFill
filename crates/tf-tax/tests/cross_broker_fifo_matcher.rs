#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_arguments
)]
//! `tf-p4-f6-t2`: Cross-broker `(pan_entity_id, isin)` FIFO lot matcher, `LiveFillOnly` guard,
//! 0 Paise conservation across partial sells, and `MISSING_OPENING_LOT` emission.

use chrono::NaiveDate;
use tf_tax::fifo::{
    BrokerSegment, FifoEngine, FifoError, LiveFillInput, LiveFillOnly, TaxBrokerId, TaxSide,
};
use uuid::Uuid;

fn make_fill(
    seq: i64,
    pan: Uuid,
    broker: TaxBrokerId,
    side: TaxSide,
    qty: i64,
    price_1e4: i64,
    date: (i32, u32, u32),
    ts: i64,
) -> LiveFillOnly {
    LiveFillOnly::try_new(LiveFillInput {
        tax_fill_id: Uuid::from_u128(seq as u128),
        fill_seq: seq,
        pan_entity_id: pan,
        mode: "LIVE".to_owned(),
        is_virtual_netting: false,
        broker_id: broker,
        segment: BrokerSegment::EqDelivery,
        instrument_id: "INFY".to_owned(),
        isin: Some("INE009A01021".to_owned()),
        side,
        qty,
        price_1e4,
        transfer_exp_excl_stt_paise: 0,
        stt_paise: 500,
        trade_date_ist: NaiveDate::from_ymd_opt(date.0, date.1, date.2).unwrap(),
        trade_ts_utc_secs: ts,
        fmv_2018_01_31_1e4: None,
    })
    .unwrap()
}

#[test]
fn live_fill_only_rejects_paper_virtual_sim_and_bad_isin() {
    let pan = Uuid::from_u128(1);
    let date = NaiveDate::from_ymd_opt(2024, 6, 1).unwrap();

    // Non-LIVE mode rejected
    let err = LiveFillOnly::try_from_raw_broker(
        Uuid::from_u128(1),
        1,
        pan,
        "PAPER",
        false,
        2,
        BrokerSegment::EqDelivery,
        "INFY",
        Some("INE009A01021".to_owned()),
        TaxSide::Buy,
        10,
        15_000_000,
        0,
        0,
        date,
        1_717_200_000,
        None,
    )
    .unwrap_err();
    assert!(matches!(err, FifoError::NonLiveMode(_)));

    // Sim=255 rejected
    let err = LiveFillOnly::try_from_raw_broker(
        Uuid::from_u128(2),
        2,
        pan,
        "LIVE",
        false,
        255,
        BrokerSegment::EqDelivery,
        "INFY",
        Some("INE009A01021".to_owned()),
        TaxSide::Buy,
        10,
        15_000_000,
        0,
        0,
        date,
        1_717_200_000,
        None,
    )
    .unwrap_err();
    assert_eq!(err, FifoError::ForbiddenBrokerId(255));

    // Virtual netting rejected
    let err = LiveFillOnly::try_from_raw_broker(
        Uuid::from_u128(3),
        3,
        pan,
        "LIVE",
        true,
        1,
        BrokerSegment::EqDelivery,
        "INFY",
        Some("INE009A01021".to_owned()),
        TaxSide::Buy,
        10,
        15_000_000,
        0,
        0,
        date,
        1_717_200_000,
        None,
    )
    .unwrap_err();
    assert_eq!(err, FifoError::VirtualNettingRejected);

    // Invalid ISIN on EQ_DELIVERY rejected
    let err = LiveFillOnly::try_from_raw_broker(
        Uuid::from_u128(4),
        4,
        pan,
        "LIVE",
        false,
        3,
        BrokerSegment::EqDelivery,
        "INFY",
        Some("BAD_ISIN".to_owned()),
        TaxSide::Buy,
        10,
        15_000_000,
        0,
        0,
        date,
        1_717_200_000,
        None,
    )
    .unwrap_err();
    assert!(matches!(err, FifoError::InvalidIsin(_)));
}

#[test]
fn cross_broker_fifo_conserves_cost_and_flags_missing_opening_lot() {
    let pan = Uuid::from_u128(42);
    let mut engine = FifoEngine::new();

    // Buy 30 @ ₹100.01 on Zerodha (t=100), Buy 40 @ ₹120.00 on Fyers (t=200),
    // Sell 50 @ ₹150.00 on Dhan (t=300) -> consumes all 30 Zerodha + 20 Fyers, 20 remaining.
    let fills = vec![
        make_fill(
            2,
            pan,
            TaxBrokerId::Fyers,
            TaxSide::Buy,
            40,
            1_200_000,
            (2024, 5, 10),
            200,
        ),
        make_fill(
            1,
            pan,
            TaxBrokerId::Zerodha,
            TaxSide::Buy,
            30,
            1_000_100,
            (2024, 4, 10),
            100,
        ),
        make_fill(
            3,
            pan,
            TaxBrokerId::Dhan,
            TaxSide::Sell,
            50,
            1_500_000,
            (2024, 8, 15),
            300,
        ),
    ];

    let out = engine.apply_fills_sorted(&fills).unwrap();
    assert!(out.missing_opening_lots.is_empty());
    assert_eq!(out.disposals.len(), 2);
    assert_eq!(out.disposals[0].buy_broker_id, TaxBrokerId::Zerodha);
    assert_eq!(out.disposals[0].sell_broker_id, TaxBrokerId::Dhan);
    assert_eq!(out.disposals[0].matched_qty, 30);
    assert_eq!(out.disposals[0].actual_cost_basis_paise, 300_030);
    assert_eq!(out.disposals[1].buy_broker_id, TaxBrokerId::Fyers);
    assert_eq!(out.disposals[1].matched_qty, 20);
    assert_eq!(out.disposals[1].actual_cost_basis_paise, 240_000);

    // Total cost conserved to 0 Paise: 300_030 + 480_000 == 300_030 + 240_000 + 240_000
    let remaining_cost = engine.open_cost_paise(pan, "INE009A01021");
    assert_eq!(engine.open_qty(pan, "INE009A01021"), 20);
    assert_eq!(
        out.disposals[0].actual_cost_basis_paise
            + out.disposals[1].actual_cost_basis_paise
            + remaining_cost,
        300_030 + 480_000
    );

    // Sell 35 more when only 20 remain -> consumes 20 and emits MISSING_OPENING_LOT for 15!
    let oversell = make_fill(
        4,
        pan,
        TaxBrokerId::Dhan,
        TaxSide::Sell,
        35,
        1_600_000,
        (2024, 9, 1),
        400,
    );
    let out2 = engine.apply_fill(&oversell).unwrap();
    assert_eq!(out2.disposals.len(), 1);
    assert_eq!(out2.disposals[0].matched_qty, 20);
    assert_eq!(out2.missing_opening_lots.len(), 1);
    assert_eq!(out2.missing_opening_lots[0].shortfall_qty, 15);
    assert_eq!(
        out2.missing_opening_lots[0].diff_kind,
        "MISSING_OPENING_LOT"
    );
    assert_eq!(engine.open_qty(pan, "INE009A01021"), 0);
}
