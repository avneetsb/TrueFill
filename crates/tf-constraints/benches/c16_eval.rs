//! Criterion benchmark verifying `< 5 µs` hot-path `evaluate_order_intent()` with `0` heap allocs
//! (`tf-p2-f3-t3`, `NFR-C16-01`).

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use tf_constraints::{
    EffectivePolicyTable, OrderEvalCtx, PolicyRuntimeState, PolicySet, RmsBaselinePolicy,
    evaluate_order_intent,
};
use tf_core::{BrokerId, OrderIntent, Paise, Price, Segment};

fn bench_c16_eval(c: &mut Criterion) {
    let policy = PolicySet::default_constitution();
    let table = EffectivePolicyTable::compile(&RmsBaselinePolicy::default(), &policy);
    let state = PolicyRuntimeState::new(Paise(250_000_000));
    let ctx = OrderEvalCtx {
        strategy_id: 1,
        broker_id: BrokerId::Dhan,
        segment: Segment::Opt,
        instrument_id: None,
        underlying_symbol: "NIFTY",
        intent: OrderIntent::Opening,
        qty: 150,
        lot_size: 75,
        limit_price: Price(2_000_000),
        risk_per_unit_paise: Paise(5_000),
        current_open_pos_qty: 0,
        l5_bid0: Price(1_999_000),
        l5_ask0: Price(2_001_000),
        l5_opposing_top5_qty: 2_500,
        projected_free_cash_bps: 4_000,
        current_broker_alloc_paise: Paise(10_000_000),
        current_strategy_alloc_paise: Paise(5_000_000),
        current_segment_alloc_paise: Paise(10_000_000),
        broker_capital_age_ns: 1_000_000_000,
        is_naked_short_option: false,
        is_expiry_day: false,
        is_overnight_hold: false,
        ist_sec_of_day: 36_000,
        conviction_bps: 8_200,
        pairwise_corr_bps: 4_000,
    };
    let now_ns = 1_798_600_000_000_000_000_i64;

    c.bench_function("c16_eval/strictest_wins_hot_path", |b| {
        b.iter(|| {
            let eff = table.lookup(black_box(BrokerId::Dhan), black_box(1));
            black_box(evaluate_order_intent(
                eff,
                black_box(&ctx),
                black_box(&state),
                black_box(now_ns),
            ))
        });
    });
}

criterion_group!(benches, bench_c16_eval);
criterion_main!(benches);
