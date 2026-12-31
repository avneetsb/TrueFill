#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Criterion benchmark verifying 500-tree depth-6 `16 B FlatTreeNode` inference `< 250 µs` (`tf-p4-f1-t3`).

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use tf_ml::STATE_DIM;
use tf_ml::gbdt_fast::{build_manifest, build_synthetic_ensemble, load_verified_ensemble};

fn bench_gbdt_fast(c: &mut Criterion) {
    let ensemble = build_synthetic_ensemble(500, 6, 42);
    let schema_hash = [0xAB_u8; 32];
    let manifest = build_manifest(&ensemble, schema_hash);
    let verified = load_verified_ensemble(ensemble, &manifest, &schema_hash).unwrap();
    let row = [0.25_f32; STATE_DIM];

    c.bench_function("c05_flat_tree_500x6_eval_row", |b| {
        b.iter(|| black_box(verified.eval_row(black_box(&row))));
    });
}

criterion_group!(benches, bench_gbdt_fast);
criterion_main!(benches);
