#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f4-t3`: Verify Stage 1 `gap_score` skips `regime_freq < 0.05`, injects `+0.25` decay
//! boost capped at `1.0`, rejects out-of-bounds configs (`ERR_BOUNDS_VIOLATION`), and enforces
//! `0` overruns past `max_trials_per_night`, `max_gpu_hours`, and `max_llm_usd_per_day = 0.0`.

use std::collections::BTreeMap;

use tf_regime::affinity::build_underserved_report;
use tf_research_worker::autofactory::budget::{BudgetTracker, BudgetVerdict};
use tf_research_worker::autofactory::config::{AutoFactoryConfig, AutoFactoryError};
use tf_research_worker::autofactory::gap_scorer::{DecaySignalBoost, select_nightly_objectives};

#[test]
fn gap_scorer_bounds_and_zero_overrun_budget_limiter() {
    let mut freqs = BTreeMap::new();
    freqs.insert("RARE_TAIL".to_string(), 0.03); // < 0.05 -> MUST be skipped
    freqs.insert("RANGE_LOW_VOL".to_string(), 0.25);
    freqs.insert("TRENDING_HIGH_VOL".to_string(), 0.30);
    freqs.insert("EVENT_EXPIRY".to_string(), 0.20);
    freqs.insert("RANGE_HIGH_VOL".to_string(), 0.22);
    let report = build_underserved_report(&freqs, &[], 2);

    let boosts = vec![DecaySignalBoost {
        regime_key: "EVENT_EXPIRY".to_string(),
        capacity_fit: 1.0,
        decaying: true, // +0.25 pushes EVENT_EXPIRY to top priority
    }];

    let selected = select_nightly_objectives(&report, &boosts, 3);
    assert_eq!(selected.len(), 3);
    assert!(selected.iter().all(|o| o.regime_key != "RARE_TAIL"));
    assert_eq!(selected[0].regime_key, "EVENT_EXPIRY");
    assert!(selected[0].decay_boost_applied);
    assert!(selected[0].gap_score <= 1.0);

    // Config bounds enforcement (m0018 CHECK parity)
    let bad_cfg = AutoFactoryConfig {
        max_trials_per_night: 50, // < 100
        ..AutoFactoryConfig::default()
    };
    assert!(matches!(
        bad_cfg.validate(),
        Err(AutoFactoryError::BoundsViolation(_))
    ));
    let bad_gpu = AutoFactoryConfig {
        max_gpu_hours: 24.0, // > 18.0
        ..AutoFactoryConfig::default()
    };
    assert!(matches!(
        bad_gpu.validate(),
        Err(AutoFactoryError::BoundsViolation(_))
    ));

    // Zero overrun past trial, GPU, and $0.00 remote LLM ceilings
    let tight = AutoFactoryConfig {
        max_trials_per_night: 100,
        max_gpu_hours: 0.5,
        max_llm_usd_per_day: 0.0,
        ..AutoFactoryConfig::default()
    };
    assert!(tight.validate().is_ok());

    // Paid remote LLM ($0.01) blocked when max_llm_usd_per_day = 0.0, while $0.00 local AI allowed
    let mut tracker = BudgetTracker::default();
    assert!(matches!(
        tracker.record_trial(&tight, 0.01, 0.01),
        BudgetVerdict::Reached(_)
    ));
    assert_eq!(tracker.trials_used, 0);

    let mut allowed = 0_u32;
    for _ in 0..200 {
        if matches!(
            tracker.record_trial(&tight, 0.01, 0.0),
            BudgetVerdict::Allowed
        ) {
            allowed += 1;
        } else {
            break;
        }
    }
    assert_eq!(allowed, 50); // 50 * 0.01 = 0.50 GPU hours exact, 0 overruns!
    assert!(tracker.gpu_hours_used <= 0.50 + 1e-9);
}
