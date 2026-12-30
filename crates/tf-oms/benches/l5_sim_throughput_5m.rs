//! Criterion throughput benchmark proving `>= 1,500,000 ticks/sec` single-core L5 matching
//! (`tf-p2-f1-t6`, `NFR-C02-02`).

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use std::hint::black_box;
use tf_core::{DepthLevel, Price, TickL5};
use tf_oms::fsm::Side;
use tf_oms::simulator::L5MatchingSimulator;
use tf_oms::simulator::queue::PassiveQueueTracker;

fn bench_l5_sim_throughput_5m(c: &mut Criterion) {
    let mut tick = TickL5 {
        instrument_key: 1001,
        ltp: 245_000_000,
        volume: 100_000,
        ..TickL5::default()
    };
    for i in 0..5 {
        tick.bids[i] = DepthLevel {
            price: 244_995_000 - (i as i64) * 500,
            qty: 300,
            orders: 6,
            _pad: 0,
        };
        tick.asks[i] = DepthLevel {
            price: 245_005_000 + (i as i64) * 500,
            qty: 300,
            orders: 6,
            _pad: 0,
        };
    }

    let mut group = c.benchmark_group("l5_sim_throughput_5m");
    let batch_ticks: u64 = 10_000;
    group.throughput(Throughput::Elements(batch_ticks));
    group.bench_function("zero_alloc_tick_loop", |b| {
        b.iter(|| {
            let mut sim = L5MatchingSimulator::default();
            let mut passive = [PassiveQueueTracker::join_back_of_queue(
                Side::Buy,
                Price(244_995_000),
                75,
                &tick,
            )];
            let mut t = tick;
            let mut filled = 0_u32;
            for _ in 0..batch_ticks {
                t.volume = t.volume.wrapping_add(15);
                filled = filled.wrapping_add(sim.on_tick_zero_alloc(black_box(&t), &mut passive));
            }
            black_box(filled)
        });
    });
    group.finish();
}

criterion_group!(benches, bench_l5_sim_throughput_5m);
criterion_main!(benches);
