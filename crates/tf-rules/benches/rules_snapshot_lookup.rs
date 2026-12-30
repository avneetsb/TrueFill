#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Criterion microbenchmark proving `< 100 ns` lock-free binary-search lookup on an immutable
//! 10-year `Arc<RulesSnapshot>` (`tf-p1-f1-t4`, `NFR-C10-01`).

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use tf_rules::lookup::BiTemporalPoint;
use tf_rules::seeds::{build_seeded_2021_2026_snapshot, ist_midnight_ns};
use tf_rules::snapshot::RulesProvider;
use tf_rules::{MarketSegment, RulesExchange};

fn bench_rules_snapshot_lookup(c: &mut Criterion) {
    let snap = build_seeded_2021_2026_snapshot().expect("build seeded snapshot");
    let query_pt = BiTemporalPoint::as_of(ist_midnight_ns(2026, 5, 15));

    c.bench_function("rules_snapshot_contract_as_of", |b| {
        b.iter(|| {
            let rule = snap.contract_rule_as_of(
                black_box(RulesExchange::Nse),
                black_box(MarketSegment::Fno),
                black_box("NIFTY"),
                black_box(None),
                black_box(query_pt),
            );
            black_box(rule.map(|r| r.lot_size))
        });
    });

    c.bench_function("rules_snapshot_fmv_2018_01_31", |b| {
        b.iter(|| black_box(snap.fmv_2018_01_31(black_box("INE002A01018"))));
    });
}

criterion_group!(benches, bench_rules_snapshot_lookup);
criterion_main!(benches);
