#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f2-t2`: Verify 10-bin Laplace PSI, `< 50`-signal warmup suppression,
//! `0.15` `WarnPsi` clamp (`0.75x`), `0.25` `FallbackDegraded`, and `+0.05` rolling Brier trigger.

use tf_ml::drift::{
    BRIER_WINDOW_SIZE, DriftMonitor, ModelHealthState, PSI_BIN_COUNT, PSI_MIN_SIGNALS,
    WARN_PSI_MAX_MULT, compute_psi_10bin,
};

#[test]
fn psi_brier_drift_warmup_warn_and_fallback_transitions() {
    let uniform = [0.1_f64; PSI_BIN_COUNT];
    assert!(compute_psi_10bin(&uniform, &uniform) < 1e-12);

    // 1. Warmup (< 50 signals) suppresses false drift even under skewed probabilities
    let mut mon = DriftMonitor::new("strat-a-meta", uniform, 0.18);
    for _ in 0..(PSI_MIN_SIGNALS - 1) {
        mon.record_signal_prob(0.95);
    }
    let snap_warmup = mon.evaluate();
    assert_eq!(snap_warmup.psi, 0.0);
    assert_eq!(snap_warmup.health_state, ModelHealthState::Healthy);

    // 2. Moderate shift (0.15 <= PSI < 0.25) enters WarnPsi with 0.75x cap
    let mut warn_mon = DriftMonitor::new("strat-b-meta", uniform, 0.18);
    // Construct distribution with moderate shift (~0.18 PSI): bins 0..5 at 6%, bins 5..10 at 14%
    for _ in 0..6 {
        for b in 0..5 {
            warn_mon.record_signal_prob((b as f64 + 0.5) / 10.0);
        }
    }
    for _ in 0..14 {
        for b in 5..10 {
            warn_mon.record_signal_prob((b as f64 + 0.5) / 10.0);
        }
    }
    let snap_warn = warn_mon.evaluate();
    assert!(
        snap_warn.psi >= 0.15 && snap_warn.psi < 0.25,
        "expected moderate PSI in [0.15, 0.25), got {}",
        snap_warn.psi
    );
    assert_eq!(snap_warn.health_state, ModelHealthState::WarnPsi);
    assert!((snap_warn.health_state.max_size_multiplier() - WARN_PSI_MAX_MULT).abs() < 1e-12);

    // 3. Severe shift (PSI >= 0.25) latches FallbackDegraded
    mon.record_signal_prob(0.95); // reaches 50 signals, all in bin 9
    let snap_psi_fail = mon.evaluate();
    assert!(snap_psi_fail.psi >= 0.25);
    assert_eq!(
        snap_psi_fail.health_state,
        ModelHealthState::FallbackDegraded
    );

    // Clearing latch restores Healthy
    mon.clear_fallback_latch();
    let snap_cleared = mon.evaluate();
    assert_eq!(snap_cleared.health_state, ModelHealthState::Healthy);

    // 4. Rolling 50-trade Brier delta >= +0.05 triggers FallbackDegraded even with PSI == 0
    let mut brier_mon = DriftMonitor::new("strat-c-meta", uniform, 0.15);
    for _ in 0..BRIER_WINDOW_SIZE {
        // Predicted 0.70, actual loss (0.0) -> sq err = 0.49, delta = +0.34 >= +0.05
        brier_mon.record_trade_outcome(0.70, false);
    }
    let snap_brier = brier_mon.evaluate();
    assert!(snap_brier.brier_delta >= 0.05);
    assert_eq!(snap_brier.health_state, ModelHealthState::FallbackDegraded);
}
