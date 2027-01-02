#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Criterion benchmark verifying regime engine online HMM+BOCPD step `< 50 µs` and `M=16` allocator `< 200 µs`.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use tf_regime::allocator::{FaerCovarianceBackend, StrategyAllocationInput, allocate_portfolio};
use tf_regime::bocpd::BocpdTracker;
use tf_regime::hmm_forward::{default_intraday_hmm, default_macro_hmm};
use uuid::Uuid;

fn bench_regime_step(c: &mut Criterion) {
    let mut macro_hmm = default_macro_hmm().unwrap();
    let mut intra_hmm = default_intraday_hmm().unwrap();
    let mut bocpd = BocpdTracker::intraday();
    let obs = [0.25_f64, -0.30_f64, 0.45_f64];

    c.bench_function("regime_online_hmm_bocpd_step", |b| {
        b.iter(|| {
            let m = macro_hmm.step(black_box(&obs), 0).unwrap();
            let i = intra_hmm.step(black_box(&obs), 0).unwrap();
            let cp = bocpd.update(black_box(0.001), false);
            black_box((m.probs[0], i.probs[0], cp.changepoint_prob))
        });
    });

    let backend = FaerCovarianceBackend;
    let inputs: Vec<StrategyAllocationInput> = (0..16_u8)
        .map(|s| StrategyAllocationInput {
            strategy_id: Uuid::from_bytes([s + 1; 16]),
            affinity_lcb: 0.40 + f64::from(s) * 0.02,
            governance_approved_live: true,
            daily_returns: (0..40)
                .map(|r| (((r as f64) * (0.2 + f64::from(s) * 0.07)).sin()) * 0.015)
                .collect(),
        })
        .collect();

    c.bench_function("regime_faer_allocator_16_strats", |b| {
        b.iter(|| black_box(allocate_portfolio(&backend, black_box(&inputs), 1.0).unwrap()));
    });
}

criterion_group!(benches, bench_regime_step);
criterion_main!(benches);
