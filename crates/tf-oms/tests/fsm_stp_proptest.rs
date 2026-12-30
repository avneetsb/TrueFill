#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Property tests proving C02 11-state FSM monotonicity, fill dedup under shuffled permutations,
//! bijective `broker_tag` round-trips, `RFC-C02-02` STP conservation, and `HedgeFirstBasket`
//! integer-floor bounds (`tf-p2-f1-t7`).

use proptest::prelude::*;
use tf_core::{BrokerId, ClientOrderId, InstrumentKey, OrderIntent, Price};
use tf_oms::fsm::{OmsEvent, OrderRecord, OrderState, OrderType, ProductType, Side, Validity};
use tf_oms::id::{decode_broker_tag, encode_broker_tag};
use tf_oms::primitives::basket::scale_short_lots_floor;
use tf_oms::stp::{
    IncomingOrder, RestingOrder, StpDecision, StpMode, VirtualPositionBook,
    commit_virtual_netting_after_cancel_ack, evaluate_stp,
};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn bijective_broker_tag_roundtrip_all_modes(
        mode_idx in 0usize..4,
        day in 0u32..=99_999,
        shard in 0u8..=99,
        seq in 0u32..=99_999_998,
    ) {
        let mode = ['L', 'P', 'B', 'O'][mode_idx];
        let cid = ClientOrderId::from_parts(mode, day, shard, seq).unwrap();
        let mut raw = [0u8; 22];
        raw.copy_from_slice(cid.as_str().as_bytes());
        let tag = encode_broker_tag(&raw).unwrap();
        let roundtrip = decode_broker_tag(&tag).unwrap();
        prop_assert_eq!(roundtrip, raw);
    }

    #[test]
    fn fsm_rank_never_decreases_and_shuffled_duplicate_fills_dedup_exactly(
        f1 in 1u32..=40,
        f2 in 1u32..=40,
        f3 in 1u32..=40,
        p1 in 10_000i64..=5_000_000,
        p2 in 10_000i64..=5_000_000,
        p3 in 10_000i64..=5_000_000,
        perm in 0usize..6,
    ) {
        let total_qty = f1 + f2 + f3;
        let cid = ClientOrderId::from_parts('P', 20_456, 1, 7).unwrap();
        let mut rec = OrderRecord::new(
            cid,
            1,
            BrokerId::Dhan,
            InstrumentKey(77),
            OrderIntent::Opening,
            Side::Buy,
            OrderType::Limit,
            ProductType::Mis,
            Validity::Day,
            total_qty,
            Price(5_000_000),
            100,
        ).unwrap();

        let mut prev_rank = rec.state.rank();
        rec.apply(OmsEvent::RiskApproved, 101).unwrap();
        prop_assert!(rec.state.rank() >= prev_rank);
        prev_rank = rec.state.rank();

        rec.apply(OmsEvent::SubmitToBroker, 102).unwrap();
        prop_assert!(rec.state.rank() >= prev_rank);
        prev_rank = rec.state.rank();

        let fills = [
            ("F1", f1, Price(p1)),
            ("F2", f2, Price(p2)),
            ("F3", f3, Price(p3)),
        ];
        let orders: [[usize; 3]; 6] = [
            [0, 1, 2], [0, 2, 1], [1, 0, 2],
            [1, 2, 0], [2, 0, 1], [2, 1, 0],
        ];
        let seq = orders[perm];
        let mut ts = 200;
        for &idx in &seq {
            let (id, q, px) = fills[idx];
            // Deliver each fill twice + interleaved late BrokerAck to simulate WS+REST races.
            rec.apply(OmsEvent::Fill {
                broker_fill_id: id.to_string(),
                qty: q,
                price: px,
                is_virtual_netting: false,
            }, ts).unwrap();
            prop_assert!(rec.state.rank() >= prev_rank);
            prev_rank = rec.state.rank();
            ts += 1;

            rec.apply(OmsEvent::Fill {
                broker_fill_id: id.to_string(),
                qty: q,
                price: px,
                is_virtual_netting: false,
            }, ts).unwrap();
            prop_assert!(rec.state.rank() >= prev_rank);
            ts += 1;

            rec.apply(OmsEvent::BrokerAck { broker_order_id: "EX-1".to_string() }, ts).unwrap();
            prop_assert!(rec.state.rank() >= prev_rank);
            ts += 1;
        }

        prop_assert_eq!(rec.state, OrderState::Filled);
        prop_assert_eq!(rec.filled_qty, total_qty);
        let expected_notional = i128::from(f1) * i128::from(p1)
            + i128::from(f2) * i128::from(p2)
            + i128::from(f3) * i128::from(p3);
        let expected_vwap = ((expected_notional + i128::from(total_qty) / 2) / i128::from(total_qty)) as i64;
        prop_assert_eq!(rec.avg_fill_price.0, expected_vwap);
    }

    #[test]
    fn stp_virtual_netting_conserves_exact_qty_and_zero_paise_delta(
        rest_qty in 1u32..=500,
        inc_qty in 1u32..=500,
        freed_qty in 0u32..=500,
        bid in 100_000i64..=2_000_000,
        spread in 500i64..=20_000,
        rest_px in 100_000i64..=2_020_000,
    ) {
        let resting = RestingOrder {
            order_id: "R".to_string(),
            strategy_id: 1,
            broker_account_id: 1,
            instrument_key: InstrumentKey(5),
            product: ProductType::Mis,
            side: Side::Sell,
            order_type: OrderType::Limit,
            limit_price: Price(rest_px),
            remaining_qty: rest_qty,
        };
        let incoming = IncomingOrder {
            order_id: "I".to_string(),
            strategy_id: 2,
            broker_account_id: 1,
            instrument_key: InstrumentKey(5),
            product: ProductType::Mis,
            side: Side::Buy,
            order_type: OrderType::Market,
            limit_price: Price(0),
            qty: inc_qty,
        };
        if let StpDecision::CancelBeforeNet { pending, .. } = evaluate_stp(StpMode::NetInternally, &[resting], &incoming) {
            let xfer = commit_virtual_netting_after_cancel_ack(
                &pending,
                freed_qty,
                Price(bid),
                Price(bid + spread),
            );
            prop_assert!(xfer.is_virtual_netting);
            prop_assert!(xfer.net_qty <= freed_qty);
            prop_assert!(xfer.net_qty <= pending.requested_net_qty);
            let mut book = VirtualPositionBook::default();
            book.net_qty_by_strategy.insert(1, i64::from(rest_qty));
            book.apply_transfer(&xfer);
            prop_assert_eq!(book.total_net_qty(), i64::from(rest_qty));
            prop_assert_eq!(book.total_virtual_cash_delta_paise(), 0);
        }
    }

    #[test]
    fn hedge_first_integer_floor_never_exceeds_confirmed_hedge_ratio(
        planned_shorts in 1u32..=100,
        planned_hedges in 1u32..=100,
        filled_hedges in 0u32..=100,
    ) {
        let filled = filled_hedges.min(planned_hedges);
        let scaled = scale_short_lots_floor(planned_shorts, filled, planned_hedges);
        // Exact cross-multiplied integer inequality: scaled / planned_shorts <= filled / planned_hedges.
        prop_assert!(
            u64::from(scaled) * u64::from(planned_hedges)
                <= u64::from(planned_shorts) * u64::from(filled)
        );
    }
}
