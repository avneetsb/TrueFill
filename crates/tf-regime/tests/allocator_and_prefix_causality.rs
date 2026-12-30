#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f3-t5`: Verify `FaerCovarianceBackend` correlation cluster cap (`Corr > 0.65 -> sum w <= 0.35`),
//! vol targeting (`target_ann_vol = 0.12`, `k_vol <= 1.0`), `PRE-C06-06` unapproved -> Shadow,
//! and `50_000`-bar prefix-truncation causality (`0` future-leakage mismatches).

use tf_regime::allocator::{
    AllocationMode, FaerCovarianceBackend, MAX_CLUSTER_WEIGHT, StrategyAllocationInput,
    TARGET_ANN_VOL, allocate_portfolio,
};
use tf_regime::bocpd::BocpdTracker;
use tf_regime::hmm_forward::{default_intraday_hmm, default_macro_hmm};
use uuid::Uuid;

#[test]
fn allocator_cluster_cap_vol_target_pre_c06_06_and_50k_prefix_causality() {
    let backend = FaerCovarianceBackend;
    let t = 60_usize;

    // Build two highly correlated strategies (Corr ~ 0.99) + one orthogonal strategy + one unapproved strategy
    let base: Vec<f64> = (0..t)
        .map(|i| (((i as f64) * 0.31).sin()) * 0.025)
        .collect();
    let corr_clone: Vec<f64> = base
        .iter()
        .enumerate()
        .map(|(i, &v)| v + (((i as f64) * 1.7).cos()) * 0.0005)
        .collect();
    let orth: Vec<f64> = (0..t)
        .map(|i| (((i as f64) * 0.31).cos()) * 0.022)
        .collect();

    let inputs = vec![
        StrategyAllocationInput {
            strategy_id: Uuid::from_bytes([1; 16]),
            affinity_lcb: 0.85,
            c18_approved_live: true,
            daily_returns: base.clone(),
        },
        StrategyAllocationInput {
            strategy_id: Uuid::from_bytes([2; 16]),
            affinity_lcb: 0.80,
            c18_approved_live: true,
            daily_returns: corr_clone,
        },
        StrategyAllocationInput {
            strategy_id: Uuid::from_bytes([3; 16]),
            affinity_lcb: 0.70,
            c18_approved_live: true,
            daily_returns: orth,
        },
        StrategyAllocationInput {
            strategy_id: Uuid::from_bytes([4; 16]),
            affinity_lcb: 0.95,
            c18_approved_live: false, // PRE-C06-06 -> MUST be Shadow with weight 0.0
            daily_returns: base,
        },
    ];

    let alloc = allocate_portfolio(&backend, &inputs, 1.0).unwrap();
    assert_eq!(alloc.allocations[3].mode, AllocationMode::Shadow);
    assert_eq!(alloc.allocations[3].weight, 0.0);
    assert!(alloc.k_vol <= 1.0 + 1e-12);
    assert!(
        alloc.annualized_portfolio_vol <= TARGET_ANN_VOL + 1e-9,
        "vol {} > target {}",
        alloc.annualized_portfolio_vol,
        TARGET_ANN_VOL
    );
    // Correlated pair (0, 1) share one cluster capped strictly <= 0.35
    assert_eq!(
        alloc.allocations[0].cluster_id,
        alloc.allocations[1].cluster_id
    );
    let pair_weight = alloc.allocations[0].weight + alloc.allocations[1].weight;
    assert!(
        pair_weight <= MAX_CLUSTER_WEIGHT + 1e-9,
        "correlated cluster weight {pair_weight} > {MAX_CLUSTER_WEIGHT}"
    );
    for &cw in alloc.cluster_weights.values() {
        assert!(cw <= MAX_CLUSTER_WEIGHT + 1e-9);
    }

    // 50,000-bar prefix-truncation causality proof: full 50k run vs truncated 25k prefix must match bit-for-bit
    let mut full_macro = default_macro_hmm().unwrap();
    let mut full_intra = default_intraday_hmm().unwrap();
    let mut full_bocpd = BocpdTracker::intraday();
    let mut full_prefix_snapshots = Vec::with_capacity(25_000);

    for i in 0..50_000_usize {
        let f = i as f64;
        let obs = [
            (f * 0.017).sin(),
            (f * 0.011).cos() * 0.8,
            (f * 0.005).sin(),
        ];
        let m = full_macro.step(&obs, 0).unwrap();
        let intra = full_intra.step(&obs, 0).unwrap();
        let b = full_bocpd.update(obs[0] * 0.004, obs[0] < -0.9);
        if i < 25_000 {
            full_prefix_snapshots.push((m.probs, intra.probs, b.changepoint_prob));
        }
    }

    let mut trunc_macro = default_macro_hmm().unwrap();
    let mut trunc_intra = default_intraday_hmm().unwrap();
    let mut trunc_bocpd = BocpdTracker::intraday();
    let mut mismatches = 0_usize;
    for (i, &(exp_m, exp_i, exp_b)) in full_prefix_snapshots.iter().enumerate() {
        let f = i as f64;
        let obs = [
            (f * 0.017).sin(),
            (f * 0.011).cos() * 0.8,
            (f * 0.005).sin(),
        ];
        let m = trunc_macro.step(&obs, 0).unwrap();
        let intra = trunc_intra.step(&obs, 0).unwrap();
        let b = trunc_bocpd.update(obs[0] * 0.004, obs[0] < -0.9);
        if m.probs != exp_m || intra.probs != exp_i || b.changepoint_prob != exp_b {
            mismatches += 1;
        }
    }
    assert_eq!(
        mismatches, 0,
        "detected {mismatches} future-leakage mismatches across 50,000-bar prefix test"
    );
}
