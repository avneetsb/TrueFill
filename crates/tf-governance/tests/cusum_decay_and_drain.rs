#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f5-t1`: Verify CUSUM `< 15`-trade suppression, `S_t >= 4.00 -> PROBATION (50%)`,
//! `S_t >= 6.00 -> DRAIN_ONLY`, hedge-safe exit order (`ShortOption -> FutOrEq -> LongHedge`),
//! and `3_600 s` escalation to scoped `FLATTEN_ALL`.

use tf_governance::decay::{
    CUSUM_MIN_TRADES, DecayMonitorState, WIND_DOWN_DEADLINE_SECS, WindDownLeg, WindDownLegKind,
    sort_legs_hedge_safe,
};
use tf_governance::lifecycle::DeploymentStage;

#[test]
fn cusum_decay_suppression_probation_drain_and_hedge_safe_exit_order() {
    let mut mon = DecayMonitorState::new(0.50, 1.00, 4.0, 500);

    // 1. < 15 trades suppresses CUSUM even on poor trades (as long as DD < 1.5x backtest DD)
    for i in 0..(CUSUM_MIN_TRADES - 1) {
        let v = mon.record_trade(
            DeploymentStage::FullLive,
            -0.45,
            4.2,
            200,
            1_000 + i64::from(i),
        );
        assert_eq!(v.target_stage, DeploymentStage::FullLive);
    }

    // 2. Trade #15 pushes live_trade_count == 15 with accumulated S_t >= 4.00 -> PROBATION (50%)
    let mut prob_mon = DecayMonitorState::new(0.50, 1.00, 4.0, 500);
    for i in 0..14 {
        let _ = prob_mon.record_trade(DeploymentStage::FullLive, -0.30, 4.0, 150, 1_000 + i);
    }
    // Each trade z_t = 0.80, z_t - 0.50 = 0.30 -> after 15 trades S_t = 4.50 >= 4.00 (< 6.00)
    let v_prob = prob_mon.record_trade(DeploymentStage::FullLive, -0.30, 4.0, 150, 2_000);
    assert_eq!(v_prob.target_stage, DeploymentStage::Probation);
    assert!((v_prob.capital_cap_mult - 0.50).abs() < 1e-12);
    assert_eq!(v_prob.alert_priority.as_deref(), Some("P1"));

    // 3. Further decay crosses S_t >= 6.00 -> DRAIN_ONLY
    let mut v_drain = v_prob;
    for i in 0..6 {
        v_drain = prob_mon.record_trade(DeploymentStage::Probation, -0.50, 4.0, 200, 2_100 + i);
    }
    assert_eq!(v_drain.target_stage, DeploymentStage::DrainOnly);
    assert_eq!(v_drain.capital_cap_mult, 0.0);
    assert_eq!(v_drain.alert_priority.as_deref(), Some("P0"));

    // 4. Wind-down deadline escalation after 3_600 s with open legs remaining
    let started = prob_mon.wind_down_started_at_secs.unwrap();
    assert!(
        !prob_mon.should_escalate_kill_switch_flatten(started + WIND_DOWN_DEADLINE_SECS - 1, 2)
    );
    assert!(prob_mon.should_escalate_kill_switch_flatten(started + WIND_DOWN_DEADLINE_SECS, 2));
    assert!(
        !prob_mon.should_escalate_kill_switch_flatten(started + WIND_DOWN_DEADLINE_SECS + 100, 0)
    );

    // 5. Hedge-safe exit order: ShortOption MUST exit before FutOrEq and LongHedge strictly LAST
    let unordered = vec![
        WindDownLeg {
            instrument_id: "NIFTY26DEC24000PE".to_string(),
            kind: WindDownLegKind::LongHedge,
            qty: 150,
        },
        WindDownLeg {
            instrument_id: "NIFTY26DECFUT".to_string(),
            kind: WindDownLegKind::FutOrEq,
            qty: 75,
        },
        WindDownLeg {
            instrument_id: "NIFTY26DEC24500PE".to_string(),
            kind: WindDownLegKind::ShortOption,
            qty: 150,
        },
    ];
    let sorted = sort_legs_hedge_safe(&unordered);
    assert_eq!(sorted[0].kind, WindDownLegKind::ShortOption);
    assert_eq!(sorted[1].kind, WindDownLegKind::FutOrEq);
    assert_eq!(sorted[2].kind, WindDownLegKind::LongHedge);
}
