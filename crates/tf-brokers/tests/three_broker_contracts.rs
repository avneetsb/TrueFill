//! Comprehensive 3-broker golden wire, capability matrix, segment lock, malformed-frame drop,
//! and 20% emergency OPS preemption contract tests (`tf-p2-f7-t4`, `Dhan=1`, `Zerodha=2`, `Fyers=3`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use prost::Message as _;
use tf_brokers::adapters::dhan::{DHAN_DEPTH20_ASK_CODE, DHAN_DEPTH20_BID_CODE, DhanBinaryDecoder};
use tf_brokers::adapters::fyers::{
    BrokerError, BrokerOpsBudget, FYERS_HSM_SNAPSHOT, FYERS_HSM_UPDATE, FYERS_MCX_PRICE_MULTIPLIER,
    FyersHsmDecoder, FyersTbtDecoder, broker_capabilities, encode_hsm_v3_frame,
    enforce_broker_segment_lock, hsm_field, parse_fyers_funds_json, validate_fyers_order_tag,
};
use tf_brokers::adapters::zerodha::ZerodhaBinaryDecoder;
use tf_brokers::proto_gen::{FyersTbtDepthEntry, FyersTbtFeed, FyersTbtMessage};
use tf_brokers::{DHAN_FULL_RESPONSE_CODE, decode_dhan_full_162_le};
use tf_core::market_data::{FLAG_CROSSED, FLAG_PARTIAL_L5, TickL5};
use tf_core::{
    BrokerId, ClientOrderId, InstrumentKey, OrderIntent, Paise, Segment, decode_broker_tag,
    encode_broker_tag,
};

fn golden_dhan_full_162(exch_seg: u8, sec_id: u32, ltp: f32) -> [u8; 162] {
    let mut pkt = [0u8; 162];
    pkt[0] = DHAN_FULL_RESPONSE_CODE;
    pkt[1..3].copy_from_slice(&(162_i16).to_le_bytes());
    pkt[3] = exch_seg;
    pkt[4..8].copy_from_slice(&sec_id.to_le_bytes());
    pkt[8..12].copy_from_slice(&ltp.to_le_bytes());
    pkt[12..14].copy_from_slice(&75_i16.to_le_bytes());
    pkt[14..18].copy_from_slice(&1_735_000_000_u32.to_le_bytes());
    pkt[18..22].copy_from_slice(&(ltp - 0.15).to_le_bytes());
    pkt[22..26].copy_from_slice(&250_000_u32.to_le_bytes());
    pkt[26..30].copy_from_slice(&14_000_u32.to_le_bytes());
    pkt[30..34].copy_from_slice(&15_000_u32.to_le_bytes());
    pkt[34..38].copy_from_slice(&900_000_u32.to_le_bytes());
    for i in 0..5 {
        let base = 62 + i * 20;
        pkt[base..base + 4].copy_from_slice(&(150 + i as i32 * 75).to_le_bytes());
        pkt[base + 4..base + 8].copy_from_slice(&(150 + i as i32 * 75).to_le_bytes());
        pkt[base + 8..base + 10].copy_from_slice(&(3 + i as i16).to_le_bytes());
        pkt[base + 10..base + 12].copy_from_slice(&(4 + i as i16).to_le_bytes());
        let bid = ltp - 0.05 * (i as f32 + 1.0);
        let ask = ltp + 0.05 * (i as f32 + 1.0);
        pkt[base + 12..base + 16].copy_from_slice(&bid.to_le_bytes());
        pkt[base + 16..base + 20].copy_from_slice(&ask.to_le_bytes());
    }
    pkt
}

fn golden_dhan_depth20_332(
    code: u8,
    exch_seg: u8,
    sec_id: u32,
    base_px: f64,
    step: f64,
) -> [u8; 332] {
    let mut pkt = [0u8; 332];
    pkt[0..2].copy_from_slice(&(332_i16).to_le_bytes());
    pkt[2] = code;
    pkt[3] = exch_seg;
    pkt[4..8].copy_from_slice(&sec_id.to_le_bytes());
    pkt[8..12].copy_from_slice(&42_u32.to_le_bytes());
    for i in 0..20 {
        let off = 12 + i * 16;
        let px = base_px + step * (i as f64);
        pkt[off..off + 8].copy_from_slice(&px.to_le_bytes());
        pkt[off + 8..off + 12].copy_from_slice(&(300 + i as u32 * 75).to_le_bytes());
        pkt[off + 12..off + 16].copy_from_slice(&(5 + i as u32).to_le_bytes());
    }
    pkt
}

fn golden_zerodha_packed_184(token: u32, raw_ltp_paise: i32, partial_levels: usize) -> Vec<u8> {
    let mut pkt = [0u8; 184];
    pkt[0..4].copy_from_slice(&token.to_be_bytes());
    pkt[4..8].copy_from_slice(&raw_ltp_paise.to_be_bytes());
    pkt[8..12].copy_from_slice(&25_u32.to_be_bytes());
    pkt[12..16].copy_from_slice(&(raw_ltp_paise - 10).to_be_bytes());
    pkt[16..20].copy_from_slice(&500_000_u32.to_be_bytes());
    pkt[60..64].copy_from_slice(&1_735_000_050_u32.to_be_bytes());
    for i in 0..partial_levels.min(5) {
        let b_off = 64 + i * 12;
        pkt[b_off..b_off + 4].copy_from_slice(&(100 + i as u32 * 20).to_be_bytes());
        pkt[b_off + 4..b_off + 8]
            .copy_from_slice(&(raw_ltp_paise - 5 * (i as i32 + 1)).to_be_bytes());
        pkt[b_off + 8..b_off + 10].copy_from_slice(&(2 + i as u16).to_be_bytes());

        let a_off = 124 + i * 12;
        pkt[a_off..a_off + 4].copy_from_slice(&(110 + i as u32 * 20).to_be_bytes());
        pkt[a_off + 4..a_off + 8]
            .copy_from_slice(&(raw_ltp_paise + 5 * (i as i32 + 1)).to_be_bytes());
        pkt[a_off + 8..a_off + 10].copy_from_slice(&(2 + i as u16).to_be_bytes());
    }
    let mut frame = Vec::new();
    frame.extend_from_slice(&1_u16.to_be_bytes());
    frame.extend_from_slice(&(pkt.len() as u16).to_be_bytes());
    frame.extend_from_slice(&pkt);
    frame
}

#[test]
fn decodes_golden_frames_across_dhan_zerodha_fyers_and_drops_malformed_safely() {
    // --- 1. Dhan (BrokerId = 1, F&O) ---
    let mut dhan = DhanBinaryDecoder::default();
    let nifty_key = InstrumentKey(1001);
    dhan.register(2, 52_175, nifty_key);
    let mut tick = TickL5::default();
    let full = golden_dhan_full_162(2, 52_175, 24_500.5);
    dhan.decode_frame(&full, 1_735_000_000_100_000_000, 1, &mut tick)
        .expect("dhan full");
    assert_eq!(tick.broker_id, BrokerId::Dhan as u8);
    assert_eq!(tick.ltp, 245_005_000);
    assert_eq!(tick.flags & FLAG_CROSSED, 0);
    assert_eq!(tick.flags & FLAG_PARTIAL_L5, 0);

    let d20_bid = golden_dhan_depth20_332(DHAN_DEPTH20_BID_CODE, 2, 52_175, 24_500.00, -0.05);
    let d20_ask = golden_dhan_depth20_332(DHAN_DEPTH20_ASK_CODE, 2, 52_175, 24_500.50, 0.05);
    dhan.decode_frame(&d20_bid, 1_735_000_000_200_000_000, 2, &mut tick)
        .expect("dhan 20-depth bid");
    dhan.decode_frame(&d20_ask, 1_735_000_000_300_000_000, 3, &mut tick)
        .expect("dhan 20-depth ask");
    assert_eq!(tick.bids[0].price, 245_000_000);
    assert_eq!(tick.asks[0].price, 245_005_000);
    assert_eq!(tick.flags & FLAG_CROSSED, 0);
    // Truncated Dhan frame returns Err cleanly without panic.
    assert!(dhan.decode_frame(&full[..40], 100, 4, &mut tick).is_err());
    assert!(decode_dhan_full_162_le(&[0u8; 10], nifty_key, 100, 5, &mut tick).is_err());

    // --- 2. Zerodha (BrokerId = 2, EQ) ---
    let mut zerodha = ZerodhaBinaryDecoder::default();
    let rel_key = InstrumentKey(2002);
    zerodha.register(738_561, rel_key, false);
    let z_full = golden_zerodha_packed_184(738_561, 128_550, 5);
    let mut z_tick = TickL5::default();
    let cnt = zerodha
        .decode_packed_frame(&z_full, 1_735_000_050_500_000_000, 10, &mut z_tick, |_| {})
        .expect("zerodha full");
    assert_eq!(cnt, 1);
    assert_eq!(z_tick.broker_id, BrokerId::Zerodha as u8);
    assert_eq!(z_tick.ltp, 12_855_000);
    assert_eq!(z_tick.flags, 0);

    // Partial depth (only 2 levels populated) sets FLAG_PARTIAL_L5!
    let z_partial = golden_zerodha_packed_184(738_561, 128_550, 2);
    zerodha
        .decode_packed_frame(
            &z_partial,
            1_735_000_051_000_000_000,
            11,
            &mut z_tick,
            |_| {},
        )
        .expect("zerodha partial");
    assert_eq!(z_tick.flags & FLAG_PARTIAL_L5, FLAG_PARTIAL_L5);
    assert_eq!(z_tick.flags & FLAG_CROSSED, 0);
    // Truncated Zerodha frame returns Err without panic.
    assert!(
        zerodha
            .decode_packed_frame(&z_full[..12], 100, 12, &mut z_tick, |_| {})
            .is_err()
    );

    // --- 3. Fyers (BrokerId = 3, MCX HSM v3 + Protobuf TBT) ---
    let mut hsm = FyersHsmDecoder::default();
    let crude_key = InstrumentKey(3003);
    hsm.register_topic(11, crude_key, FYERS_MCX_PRICE_MULTIPLIER);
    let mut fields = vec![(hsm_field::LTP, 642_500), (hsm_field::LTQ, 100)];
    for i in 0..5_i32 {
        fields.push((hsm_field::BID_PX_BASE + i as u8, 642_400 - i * 100));
        fields.push((hsm_field::BID_QTY_BASE + i as u8, 50 + i * 10));
        fields.push((hsm_field::ASK_PX_BASE + i as u8, 642_600 + i * 100));
        fields.push((hsm_field::ASK_QTY_BASE + i as u8, 60 + i * 10));
    }
    let hsm_snap = encode_hsm_v3_frame(&[(FYERS_HSM_SNAPSHOT, 11, &fields)]);
    let mut f_tick = TickL5::default();
    hsm.decode_frame(
        &hsm_snap,
        1_735_000_100_000_000_000,
        20,
        &mut f_tick,
        |_| {},
    )
    .expect("fyers hsm snap");
    assert_eq!(f_tick.broker_id, BrokerId::Fyers as u8);
    assert_eq!(f_tick.ltp, 64_250_000);
    assert_eq!(f_tick.flags, 0);

    let hsm_upd = encode_hsm_v3_frame(&[(FYERS_HSM_UPDATE, 11, &[(hsm_field::LTP, 642_800)])]);
    hsm.decode_frame(&hsm_upd, 1_735_000_101_000_000_000, 21, &mut f_tick, |_| {})
        .expect("fyers hsm upd");
    assert_eq!(f_tick.ltp, 64_280_000);
    // Truncated HSM frame drops cleanly without panic.
    assert!(
        hsm.decode_frame(&hsm_snap[..7], 100, 22, &mut f_tick, |_| {})
            .is_err()
    );

    let mut tbt = FyersTbtDecoder::default();
    tbt.register_ticker("MCX:CRUDEOIL26APR", crude_key, FYERS_MCX_PRICE_MULTIPLIER);
    let tbt_msg = FyersTbtMessage {
        seq_no: 77,
        feeds: vec![FyersTbtFeed {
            ticker: "MCX:CRUDEOIL26APR".to_string(),
            is_snapshot: true,
            exchange_ts_ms: 1_735_000_102_000,
            ltp_paise: 642_900,
            ltq: 100,
            atp_paise: 642_600,
            volume: 12_000,
            oi: 5_000,
            total_buy_qty: 800,
            total_sell_qty: 750,
            bids: vec![FyersTbtDepthEntry {
                price_paise: 642_800,
                qty: 100,
                orders: 2,
                level: 1,
            }],
            asks: vec![FyersTbtDepthEntry {
                price_paise: 643_000,
                qty: 100,
                orders: 2,
                level: 1,
            }],
        }],
    };
    tbt.decode_protobuf_frame(
        &tbt_msg.encode_to_vec(),
        1_735_000_102_500_000_000,
        &mut f_tick,
        |_| {},
    )
    .expect("fyers tbt");
    assert_eq!(f_tick.ltp, 64_290_000);
    assert_eq!(f_tick.flags & FLAG_PARTIAL_L5, FLAG_PARTIAL_L5);
    assert_eq!(f_tick.flags & FLAG_CROSSED, 0);
    // Malformed protobuf bytes fail cleanly without panic.
    assert!(
        tbt.decode_protobuf_frame(&[0xFF, 0xFF, 0xFF, 0xFF], 100, &mut f_tick, |_| {})
            .is_err()
    );
}

#[test]
fn verifies_three_broker_segment_locks_capability_matrix_and_zero_pruned_brokers() {
    // AngelOne (4) and Upstox (5) are permanently pruned!
    assert!(BrokerId::try_from(4).is_err());
    assert!(BrokerId::try_from(5).is_err());

    // Strict segment lock across all 3 brokers.
    assert!(enforce_broker_segment_lock(BrokerId::Dhan, Segment::Fut).is_ok());
    assert!(enforce_broker_segment_lock(BrokerId::Dhan, Segment::Opt).is_ok());
    assert!(matches!(
        enforce_broker_segment_lock(BrokerId::Dhan, Segment::Eq),
        Err(BrokerError::SegmentLocked { .. })
    ));
    assert!(matches!(
        enforce_broker_segment_lock(BrokerId::Dhan, Segment::Com),
        Err(BrokerError::SegmentLocked { .. })
    ));

    assert!(enforce_broker_segment_lock(BrokerId::Zerodha, Segment::Eq).is_ok());
    assert!(matches!(
        enforce_broker_segment_lock(BrokerId::Zerodha, Segment::Opt),
        Err(BrokerError::SegmentLocked { .. })
    ));

    assert!(enforce_broker_segment_lock(BrokerId::Fyers, Segment::Com).is_ok());
    assert!(matches!(
        enforce_broker_segment_lock(BrokerId::Fyers, Segment::Fut),
        Err(BrokerError::SegmentLocked { .. })
    ));

    // Capability matrix: 18-char broker_tag, cash/collateral split, and 20% emergency OPS preemption.
    let cid = ClientOrderId::from_parts('L', 20_456, 3, 42).expect("valid cid");
    let tag18 = encode_broker_tag(&cid);
    assert_eq!(tag18.as_str().len(), 18);
    assert_eq!(decode_broker_tag(&tag18).expect("roundtrip"), cid);
    assert!(validate_fyers_order_tag(tag18.as_str()).is_ok());

    let fyers_funds = parse_fyers_funds_json(
        r#"{"s":"ok","fund_limit":[{"title":"Clear Balance","commodityAmount":90000.00},{"title":"Collaterals","commodityAmount":45000.00}]}"#,
    )
    .expect("fyers funds");
    assert_eq!(fyers_funds.available_cash_paise, Paise(9_000_000));
    assert_eq!(fyers_funds.collateral_margin_paise, Paise(4_500_000));

    for broker in [BrokerId::Dhan, BrokerId::Zerodha, BrokerId::Fyers] {
        let cap = broker_capabilities(broker);
        assert!(cap.supports_client_tag);
        assert!(cap.splits_cash_collateral);
        assert_eq!(cap.emergency_ops_reserve_pct, 20);

        let mut ops = BrokerOpsBudget::from_capabilities(cap);
        for _ in 0..8 {
            assert!(ops.try_acquire(OrderIntent::Opening));
        }
        assert!(!ops.try_acquire(OrderIntent::Opening));
        assert!(ops.try_acquire(OrderIntent::RiskReducing));
        assert!(ops.try_acquire(OrderIntent::EmergencyFlatten));
    }
}
