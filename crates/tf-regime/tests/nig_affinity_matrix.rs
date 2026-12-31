#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f3-t4`: Verify NIG Bayesian affinity matrix shrinks `n_live == 0` toward `0.0`,
//! allows `n_live = 100` to dominate decayed OOS prior, and flags `regime_freq < 0.05` underserved.

use std::collections::BTreeMap;

use tf_regime::affinity::{AffinityCell, build_underserved_report};
use uuid::Uuid;

#[test]
fn nig_affinity_shrinkage_live_dominance_and_underserved_report() {
    let strat_id = Uuid::from_bytes([0x33_u8; 16]);
    let model_hash = [0x44_u8; 32];

    // 1. n_live == 0 with modest OOS mean shrinks heavily toward 0.0 via kappa_0 = 20
    let oos_only = AffinityCell::from_oos_and_live(
        strat_id,
        model_hash,
        "TRENDING_LOW_VOL",
        10, // n_oos_eff = 5.0 vs kappa_0 = 20.0 -> shrinkage factor 5/25 = 0.20
        1.0,
        0.5,
        &[],
    );
    assert!(
        (oos_only.mu_n - 0.20).abs() < 1e-9,
        "expected shrunk mu_n = 0.20, got {}",
        oos_only.mu_n
    );
    assert!(oos_only.affinity_lcb < oos_only.mu_n);

    // 2. n_live == 100 dominates decayed OOS prior (even when OOS was negative)
    let live_samples = vec![0.80_f64; 100];
    let live_dom = AffinityCell::from_oos_and_live(
        strat_id,
        model_hash,
        "TRENDING_LOW_VOL",
        200, // capped to min(200, 30) * 0.5 = 15.0 effective OOS trades
        -0.50,
        0.5,
        &live_samples,
    );
    assert!(
        live_dom.mu_n > 0.50 && live_dom.affinity_lcb > 0.35,
        "expected 100 live trades to dominate OOS prior, got mu={} lcb={}",
        live_dom.mu_n,
        live_dom.affinity_lcb
    );

    // 3. UnderservedRegimeReport flags regime_freq < 0.05 as underserved = true
    let mut freqs = BTreeMap::new();
    freqs.insert("TRENDING_LOW_VOL".to_string(), 0.35);
    freqs.insert("CRISIS_CRASH".to_string(), 0.03); // < 0.05 -> underserved = true
    let report = build_underserved_report(&freqs, &[live_dom], 1);
    let crisis = report
        .rows
        .iter()
        .find(|r| r.regime_key == "CRISIS_CRASH")
        .unwrap();
    assert!(crisis.underserved);
    let trend = report
        .rows
        .iter()
        .find(|r| r.regime_key == "TRENDING_LOW_VOL")
        .unwrap();
    assert!(!trend.underserved);
    assert!((trend.active_strategy_coverage - 1.0).abs() < 1e-12);
}
