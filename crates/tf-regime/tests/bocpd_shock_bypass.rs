#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f3-t3`: Verify Adams-MacKay BOCPD triggers asymmetric `shock_bypass_active = true`
//! within `<= 3` bars on a synthetic `-3%` flash-crash / `+40%` VIX shock, while positive ramp
//! shocks NEVER bypass the dwell timer.

use tf_regime::bocpd::BocpdTracker;
use tf_regime::hysteresis::{HysteresisConfig, RegimeHysteresisState};
use tf_regime::taxonomy::{INTRADAY_REGIME_COUNT, IntradayRegime};

#[test]
fn bocpd_triggers_de_risk_within_3_bars_and_blocks_upward_ramp_bypass() {
    let mut tracker = BocpdTracker::intraday();
    let mut hyst = RegimeHysteresisState::<INTRADAY_REGIME_COUNT>::new(
        HysteresisConfig::intraday_default(),
        IntradayRegime::CalmBalanced as usize,
        10_000,
        [1, 1, 2, 4],
        IntradayRegime::FlashShock as usize,
    )
    .unwrap();

    // 1. Warm up with 40 calm bars (~±0.05% normal returns)
    for i in 0..40_usize {
        let calm = if i % 2 == 0 { 0.0004 } else { -0.0004 };
        let step = tracker.update(calm, false);
        assert!(!step.shock_bypass_active);
    }

    // 2. Positive rally shock (+3.5% spike) MUST NOT bypass dwell to ramp risk up
    let mut positive_tracker = tracker.clone();
    let pos_step = positive_tracker.update(0.035, false);
    assert!(
        !pos_step.shock_bypass_active,
        "positive ramp shock must never trigger shock_bypass_active"
    );
    assert!(
        hyst.update(
            10_120,
            &[0.10, 0.85, 0.03, 0.02],
            pos_step.changepoint_prob,
            false
        )
        .is_none(),
        "positive ramp must respect 900s dwell timer"
    );

    // 3. Synthetic -3% flash-crash / +40% VIX shock triggers shock_bypass_active within <= 3 bars
    let crash_bars = [-0.032_f64, -0.028_f64, -0.035_f64];
    let mut triggered_bar = None;
    for (idx, &ret) in crash_bars.iter().enumerate() {
        let step = tracker.update(ret, true);
        if step.shock_bypass_active {
            triggered_bar = Some(idx + 1);
            let tr = hyst
                .update(
                    10_060 + (idx as i64) * 60,
                    &[0.40, 0.10, 0.20, 0.30],
                    step.changepoint_prob,
                    true,
                )
                .unwrap();
            assert!(tr.bocpd_bypass);
            assert_eq!(tr.to_idx, IntradayRegime::FlashShock as usize);
            break;
        }
    }
    assert!(
        triggered_bar.is_some_and(|b| b <= 3),
        "expected BOCPD shock bypass within <= 3 bars, got {triggered_bar:?}"
    );
}
