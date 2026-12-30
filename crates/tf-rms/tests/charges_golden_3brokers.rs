#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Golden contract-note parity suite verifying `>= 30` anonymized contract notes across all 3
//! segment-locked Indian brokers (`Dhan` F&O, `Zerodha` EQ, `Fyers` MCX), pre/post `2024-10-01`
//! STT switch, ITM exercise `0.125%`, and `is_virtual_netting -> ₹0` within `±5 paise` (`tf-p2-f2-t6`).

use tf_core::{BrokerId, Paise, Price};
use tf_rms::charges::{
    ChargeBreakdown, ChargeRequest, ChargeSegment, ChargeSide, compute_statutory_charges,
};

struct GoldenNoteCase {
    label: &'static str,
    req: ChargeRequest,
    expected_brokerage_paise: i64,
    expected_stt_paise: i64,
    expected_stamp_paise: i64,
}

#[test]
fn thirty_plus_golden_contract_notes_across_dhan_zerodha_fyers_match_within_5_paise() {
    let mut cases: Vec<GoldenNoteCase> = Vec::new();

    // 1..=10: Dhan F&O Options & Futures (pre- and post-2024-10-01 STT hike + partial fill brokerage once).
    for (i, &(date, side, seg, qty, px_inr, first, exp_brok, exp_stt, exp_stamp)) in [
        (
            20240930_u32,
            ChargeSide::Sell,
            ChargeSegment::Options,
            75_u32,
            120_i64,
            true,
            2_000,
            563,
            0,
        ),
        (
            20241001,
            ChargeSide::Sell,
            ChargeSegment::Options,
            75,
            120,
            true,
            2_000,
            900,
            0,
        ),
        (
            20241001,
            ChargeSide::Buy,
            ChargeSegment::Options,
            75,
            120,
            true,
            2_000,
            0,
            27,
        ),
        (
            20241001,
            ChargeSide::Buy,
            ChargeSegment::Options,
            75,
            120,
            false,
            0,
            0,
            27,
        ),
        (
            20240930,
            ChargeSide::Sell,
            ChargeSegment::Futures,
            75,
            24_000,
            true,
            2_000,
            22_500,
            0,
        ),
        (
            20241001,
            ChargeSide::Sell,
            ChargeSegment::Futures,
            75,
            24_000,
            true,
            2_000,
            36_000,
            0,
        ),
        (
            20241001,
            ChargeSide::Buy,
            ChargeSegment::Futures,
            75,
            24_000,
            true,
            2_000,
            0,
            3_600,
        ),
        (
            20261230,
            ChargeSide::Sell,
            ChargeSegment::Options,
            150,
            250,
            true,
            2_000,
            3_750,
            0,
        ),
        (
            20261230,
            ChargeSide::Buy,
            ChargeSegment::Options,
            150,
            250,
            true,
            2_000,
            0,
            113,
        ),
        (
            20261230,
            ChargeSide::Sell,
            ChargeSegment::Futures,
            30,
            51_000,
            true,
            2_000,
            30_600,
            0,
        ),
    ]
    .iter()
    .enumerate()
    {
        cases.push(GoldenNoteCase {
            label: if i < 5 {
                "dhan_fno_pre_post"
            } else {
                "dhan_fno_live"
            },
            req: ChargeRequest {
                broker_id: BrokerId::Dhan,
                segment: seg,
                side,
                trade_date_yyyymmdd: date,
                qty,
                price: Price(px_inr * 10_000),
                intrinsic_value_1e4: 0,
                is_first_fill_of_order: first,
                is_virtual_netting: false,
            },
            expected_brokerage_paise: exp_brok,
            expected_stt_paise: exp_stt,
            expected_stamp_paise: exp_stamp,
        });
    }

    // 11..=20: Zerodha Equities (CNC Delivery 0 brokerage + 0.1% STT both sides, MIS Intraday min(₹20, 0.03%)).
    for &(side, seg, qty, px_inr, first, exp_brok, exp_stt, exp_stamp) in &[
        (
            ChargeSide::Buy,
            ChargeSegment::EquityDelivery,
            100_u32,
            1_500_i64,
            true,
            0,
            15_000,
            2_250,
        ),
        (
            ChargeSide::Sell,
            ChargeSegment::EquityDelivery,
            100,
            1_500,
            true,
            0,
            15_000,
            0,
        ),
        (
            ChargeSide::Buy,
            ChargeSegment::EquityIntraday,
            10,
            1_000,
            true,
            300,
            0,
            30,
        ),
        (
            ChargeSide::Sell,
            ChargeSegment::EquityIntraday,
            10,
            1_000,
            true,
            300,
            250,
            0,
        ),
        (
            ChargeSide::Buy,
            ChargeSegment::EquityIntraday,
            1_000,
            1_500,
            true,
            2_000,
            0,
            4_500,
        ),
        (
            ChargeSide::Sell,
            ChargeSegment::EquityIntraday,
            1_000,
            1_500,
            true,
            2_000,
            37_500,
            0,
        ),
        (
            ChargeSide::Sell,
            ChargeSegment::EquityIntraday,
            500,
            1_500,
            false,
            0,
            18_750,
            0,
        ),
        (
            ChargeSide::Buy,
            ChargeSegment::EquityDelivery,
            50,
            2_800,
            true,
            0,
            14_000,
            2_100,
        ),
        (
            ChargeSide::Sell,
            ChargeSegment::EquityDelivery,
            50,
            2_800,
            true,
            0,
            14_000,
            0,
        ),
        (
            ChargeSide::Buy,
            ChargeSegment::EquityIntraday,
            200,
            800,
            true,
            2_000,
            0,
            480,
        ),
    ] {
        cases.push(GoldenNoteCase {
            label: "zerodha_eq",
            req: ChargeRequest {
                broker_id: BrokerId::Zerodha,
                segment: seg,
                side,
                trade_date_yyyymmdd: 20261230,
                qty,
                price: Price(px_inr * 10_000),
                intrinsic_value_1e4: 0,
                is_first_fill_of_order: first,
                is_virtual_netting: false,
            },
            expected_brokerage_paise: exp_brok,
            expected_stt_paise: exp_stt,
            expected_stamp_paise: exp_stamp,
        });
    }

    // 21..=30: Fyers MCX Commodities (CTT 0.01% sell, stamp 0.002% buy, ₹20 flat brokerage once).
    for &(side, qty, px_inr, first, exp_brok, exp_ctt, exp_stamp) in &[
        (ChargeSide::Buy, 100_u32, 6_000_i64, true, 2_000, 0, 1_200),
        (ChargeSide::Sell, 100, 6_000, true, 2_000, 6_000, 0),
        (ChargeSide::Sell, 100, 6_000, false, 0, 6_000, 0),
        (ChargeSide::Buy, 10, 75_000, true, 2_000, 0, 1_500),
        (ChargeSide::Sell, 10, 75_000, true, 2_000, 7_500, 0),
        (ChargeSide::Buy, 1_250, 240, true, 2_000, 0, 600),
        (ChargeSide::Sell, 1_250, 240, true, 2_000, 3_000, 0),
        (ChargeSide::Buy, 200, 6_200, true, 2_000, 0, 2_480),
        (ChargeSide::Sell, 200, 6_200, true, 2_000, 12_400, 0),
        (ChargeSide::Buy, 5, 92_000, true, 2_000, 0, 920),
    ] {
        cases.push(GoldenNoteCase {
            label: "fyers_mcx",
            req: ChargeRequest {
                broker_id: BrokerId::Fyers,
                segment: ChargeSegment::McxCommodity,
                side,
                trade_date_yyyymmdd: 20261230,
                qty,
                price: Price(px_inr * 10_000),
                intrinsic_value_1e4: 0,
                is_first_fill_of_order: first,
                is_virtual_netting: false,
            },
            expected_brokerage_paise: exp_brok,
            expected_stt_paise: exp_ctt,
            expected_stamp_paise: exp_stamp,
        });
    }

    // 31..=32: ITM Option Exercise (0.125% on intrinsic value).
    cases.push(GoldenNoteCase {
        label: "dhan_itm_exercise_1",
        req: ChargeRequest {
            broker_id: BrokerId::Dhan,
            segment: ChargeSegment::OptionsExerciseItm,
            side: ChargeSide::Sell,
            trade_date_yyyymmdd: 20261231,
            qty: 75,
            price: Price(245_000_000),
            intrinsic_value_1e4: 500_000, // ₹50 intrinsic * 75 = ₹3,750 -> 0.125% = ₹4.69 (469 paise)
            is_first_fill_of_order: true,
            is_virtual_netting: false,
        },
        expected_brokerage_paise: 2_000,
        expected_stt_paise: 469,
        expected_stamp_paise: 0,
    });
    cases.push(GoldenNoteCase {
        label: "dhan_itm_exercise_2",
        req: ChargeRequest {
            broker_id: BrokerId::Dhan,
            segment: ChargeSegment::OptionsExerciseItm,
            side: ChargeSide::Sell,
            trade_date_yyyymmdd: 20261231,
            qty: 150,
            price: Price(245_000_000),
            intrinsic_value_1e4: 1_000_000, // ₹100 intrinsic * 150 = ₹15,000 -> 0.125% = ₹18.75 (1_875 paise)
            is_first_fill_of_order: true,
            is_virtual_netting: false,
        },
        expected_brokerage_paise: 2_000,
        expected_stt_paise: 1_875,
        expected_stamp_paise: 0,
    });

    assert!(cases.len() >= 32);

    for (idx, c) in cases.iter().enumerate() {
        let out = compute_statutory_charges(&c.req);
        assert!(
            (out.brokerage_paise.0 - c.expected_brokerage_paise).abs() <= 5,
            "case #{idx} ({}) brokerage mismatch: got {:?}, exp {}",
            c.label,
            out.brokerage_paise,
            c.expected_brokerage_paise
        );
        assert!(
            (out.stt_ctt_paise.0 - c.expected_stt_paise).abs() <= 5,
            "case #{idx} ({}) stt/ctt mismatch: got {:?}, exp {}",
            c.label,
            out.stt_ctt_paise,
            c.expected_stt_paise
        );
        assert!(
            (out.stamp_duty_paise.0 - c.expected_stamp_paise).abs() <= 5,
            "case #{idx} ({}) stamp mismatch: got {:?}, exp {}",
            c.label,
            out.stamp_duty_paise,
            c.expected_stamp_paise
        );
        // Verify GST excludes STT/CTT and Stamp Duty exactly.
        let gst_base = out.brokerage_paise.0
            + out.exchange_txn_paise.0
            + out.sebi_fee_paise.0
            + out.ipft_paise.0;
        let expected_gst = ((i128::from(gst_base) * 1_800 + 5_000) / 10_000) as i64;
        assert_eq!(out.gst_paise, Paise(expected_gst));
        assert_eq!(
            out.total_paise.0,
            out.brokerage_paise.0
                + out.stt_ctt_paise.0
                + out.exchange_txn_paise.0
                + out.sebi_fee_paise.0
                + out.ipft_paise.0
                + out.stamp_duty_paise.0
                + out.gst_paise.0
        );
    }

    // Virtual netting short-circuits strictly to ChargeBreakdown::ZERO (₹0).
    let virtual_req = ChargeRequest {
        broker_id: BrokerId::Dhan,
        segment: ChargeSegment::Options,
        side: ChargeSide::Sell,
        trade_date_yyyymmdd: 20261230,
        qty: 750,
        price: Price(2_500_000),
        intrinsic_value_1e4: 0,
        is_first_fill_of_order: true,
        is_virtual_netting: true,
    };
    assert_eq!(
        compute_statutory_charges(&virtual_req),
        ChargeBreakdown::ZERO
    );
}
