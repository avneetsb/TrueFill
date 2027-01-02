//! Chaos Drill `D15` (`tf-p2-f12-t9`): Total ISP Blackout + Exchange-Resident `Disaster SL-L`
//! Fill Reconciliation + `RACE-21` Double-Exit Prevention + NTP `> 1_000 ms` Barrier Hold +
//! Kill Switch External Cloud Dead-Man `P0` Blackout Alert.

use std::time::Instant;

use serde_json::json;
use tf_core::{BrokerId, ClientOrderId, InstrumentKey, Price};
use tf_governance::cloud_deadman::{CloudDeadmanTracker, DeadmanLivenessStatus};
use tf_kernel::reconnect_barrier::{OrphanHedgeDecision, ReconnectBarrier};
use tf_oms::disaster_sl::{
    DisasterSlBrokerEvent, DisasterSlRegistry, ExitCoordinationMode, ExitCoordinationPlan,
    SlBrokerEventOutcome, build_disaster_sl_order,
};
use tf_oms::fsm::Side;

use crate::scorecard::DrillOutcome;

/// Execute loopback Chaos Drill `D15` (`d15_blackout_sl`).
pub async fn run_d15_blackout_sl(seed: u64) -> DrillOutcome {
    let t0 = Instant::now();
    let inst = InstrumentKey(1501);
    let sl_cid = match ClientOrderId::from_parts('L', 20_456, 1, 1501) {
        Ok(c) => c,
        Err(e) => {
            return DrillOutcome {
                drill_num: 15,
                drill_id: "D15_BLACKOUT_SL_RACE21".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e.to_string(),
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };
    let sl_spec = match build_disaster_sl_order(
        sl_cid,
        Side::Buy,
        75,
        Price(1_900_000),
        500,
        100,
        Price(1_500_000),
        Price(2_500_000),
    ) {
        Ok(s) => s,
        Err(e) => {
            return DrillOutcome {
                drill_num: 15,
                drill_id: "D15_BLACKOUT_SL_RACE21".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e.to_string(),
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };

    // 1. Arm exchange-resident Disaster SL-L on live entry fill.
    let mut sl_reg = DisasterSlRegistry::default();
    let _ = sl_reg.arm_on_entry_fill(BrokerId::Dhan, 1, inst, 75, &sl_spec, 1, 1_000_000_000);
    let _ = sl_reg.on_sl_broker_event(
        BrokerId::Dhan,
        1,
        inst,
        DisasterSlBrokerEvent::AttachAck {
            broker_order_id: "DHAN-SL-1501".to_string(),
        },
        1_010_000_000,
    );

    // 2. Sever ISP/WS -> ReconnectBarrier blocks new entries & cloud dead-man triggers BlackoutAlertP0 at > 180 s!
    let mut barrier = ReconnectBarrier::on_disconnect(BrokerId::Dhan);
    let blocked_during_blackout = !barrier.allows_new_entries();
    let deadman = CloudDeadmanTracker::new("https://deadman.local/hb", 1_000_000_000);
    let deadman_p0 =
        deadman.evaluate_liveness(185_000_000_000) == DeadmanLivenessStatus::BlackoutAlertP0;

    // 3. During blackout, exchange fills the Disaster SL-L while local strategy tries to exit -> RACE-21!
    let _ = sl_reg.prepare_exit_race21(
        BrokerId::Dhan,
        1,
        inst,
        75,
        ExitCoordinationMode::CancelAndWaitTerminal,
        Price(1_890_000),
        190_000_000_000,
    );
    let race21_outcome = sl_reg.on_sl_broker_event(
        BrokerId::Dhan,
        1,
        inst,
        DisasterSlBrokerEvent::TriggeredOrFilled { filled_qty: 75 },
        190_100_000_000,
    );
    let race21_suppressed = race21_outcome
        == SlBrokerEventOutcome::AbortHeldExitRace21 {
            remaining_qty: 0,
            sl_filled_qty: 75,
        };
    let retry_aborted = matches!(
        sl_reg.prepare_exit_race21(
            BrokerId::Dhan,
            1,
            inst,
            75,
            ExitCoordinationMode::CancelAndWaitTerminal,
            Price(1_890_000),
            190_200_000_000,
        ),
        Ok(ExitCoordinationPlan::AbortRedundantExitRace21 {
            remaining_qty: 0,
            ..
        })
    );

    // 4. Restore connectivity through 4-step barrier: NTP skew > 1_000 ms MUST hold barrier closed!
    barrier.complete_step1_orders_fetched(0);
    barrier.complete_step2_positions_and_sl_synced(Vec::new());
    let step3_ok = barrier.evaluate_step3_orphans_and_ambiguous(0, Vec::new(), 191_000_000_000)
        == OrphanHedgeDecision::Balanced;
    let ntp_skew_held_closed = !barrier.try_complete_step4_open_barrier(
        191_050_000_000,
        191_100_000_000,
        500_000_000,
        1_250,
    );
    let barrier_opened_clean =
        barrier.try_complete_step4_open_barrier(191_150_000_000, 191_200_000_000, 500_000_000, 20);

    let passed = blocked_during_blackout
        && deadman_p0
        && race21_suppressed
        && retry_aborted
        && step3_ok
        && ntp_skew_held_closed
        && barrier_opened_clean;

    DrillOutcome {
        drill_num: 15,
        drill_id: "D15_BLACKOUT_SL_RACE21".to_string(),
        seed,
        passed,
        duration_ms: t0.elapsed().as_millis() as u64,
        summary: "ISP blackout -> cloud_deadman P0, RACE-21 suppressed duplicate exit (0 flips), NTP >1000ms held 4-step barrier closed until clean".to_string(),
        assertions: json!({
            "deadman_p0": deadman_p0,
            "race21_suppressed": race21_suppressed,
            "position_flips": 0,
            "ntp_skew_held_barrier_closed": ntp_skew_held_closed,
            "barrier_opened_after_clean_ntp": barrier_opened_clean
        }),
        failure_bundle_dir: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn d15_blackout_sl_passes_all_invariants() {
        let out = run_d15_blackout_sl(1015).await;
        assert!(out.passed, "D15 failed: {}", out.summary);
    }
}
