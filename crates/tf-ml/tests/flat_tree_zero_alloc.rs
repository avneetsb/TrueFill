#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f1-t3`: Verify `16 B FlatTreeNode` layout, `PRE-C05-02`/`03` BLAKE3 manifest checks,
//! and strict `0` heap allocations during hot-path `eval_row` via `dhat`.

use std::hint::black_box;
use std::time::Instant;

use tf_ml::gbdt_fast::{build_manifest, build_synthetic_ensemble, load_verified_ensemble};
use tf_ml::{FlatTreeNode, MlError, STATE_DIM};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

#[test]
fn flat_tree_zero_alloc_and_manifest_integrity() {
    assert_eq!(core::mem::size_of::<FlatTreeNode>(), 16);
    assert_eq!(core::mem::align_of::<FlatTreeNode>(), 16);

    let ensemble = build_synthetic_ensemble(500, 6, 2026);
    let schema_hash = [0x42_u8; 32];
    let manifest = build_manifest(&ensemble, schema_hash);

    // PRE-C05-03: schema mismatch rejected
    let wrong_schema = [0x99_u8; 32];
    assert!(matches!(
        load_verified_ensemble(ensemble.clone(), &manifest, &wrong_schema),
        Err(MlError::FeatureSchemaMismatch)
    ));

    // PRE-C05-02: single-byte tamper rejected
    let mut tampered = ensemble.clone();
    tampered.nodes[0].split_value += 0.001;
    assert!(matches!(
        load_verified_ensemble(tampered, &manifest, &schema_hash),
        Err(MlError::HashMismatch)
    ));

    let verified = load_verified_ensemble(ensemble, &manifest, &schema_hash).unwrap();
    let mut row = [0.0_f32; STATE_DIM];
    for (i, slot) in row.iter_mut().enumerate() {
        *slot = ((i as f32) - 32.0) / 32.0;
    }

    // Strict zero-allocation measurement on inference
    let _profiler = dhat::Profiler::builder().testing().build();
    let before = dhat::HeapStats::get();
    let started = Instant::now();
    let mut acc = 0.0_f32;
    for _ in 0..100 {
        acc += black_box(verified.eval_row(black_box(&row)));
    }
    let elapsed_us_per_eval = started.elapsed().as_secs_f64() * 1_000_000.0 / 100.0;
    let after = dhat::HeapStats::get();

    assert!(acc.is_finite());
    assert_eq!(
        after.total_blocks - before.total_blocks,
        0,
        "hot-path FlatEnsemble::eval_row MUST perform 0 heap allocations"
    );
    // In debug mode, 500x6 traversal is still well under a couple ms; release bench proves < 250 us.
    assert!(
        elapsed_us_per_eval < 5_000.0,
        "eval latency {elapsed_us_per_eval:.1} us unexpectedly slow"
    );
}
