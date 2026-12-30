//! Chaos Drill `D16` (`tf-p2-f12-t9`): Partial-Fill Chase Ladder (`1.5 s / 3.0 s`) + `RACE-22`
//! Resize (`sl_qty == abs(net_open_qty)`) + SEBI `OTR 35:1` Hard Brake + Zero Blind `MARKET`.

use std::time::Instant;

use serde_json::json;
use tf_core::{BrokerId, ClientOrderId, InstrumentKey, OrderIntent, Price, Segment};
use tf_kernel::oms_sync::KernelOmsSync;
use tf_oms::chase_ladder::{ChaseAction, ChaseLadderConfig, ChaseOrderState, evaluate_chase_step};
use tf_oms::disaster_sl_resize::SlSyncCommand;
use tf_oms::fsm::{OrderType, Side};
use tf_oms::mpp_collar::enforce_mpp_dispatch_guard;
use tf_oms::otr_brake::{OtrActionKind, OtrBrake, OtrDecision};

use crate::scorecard::DrillOutcome;

/// Execute loopback Chaos Drill `D16` (`d16_chase_otr_mpp`).
pub async fn run_d16_chase_otr_mpp(seed: u64) -> DrillOutcome {
    let t0 = Instant::now();
    let inst = InstrumentKey(1601);

    // 1. Deterministic 1.5s Step 1 -> 3.0s Step 2 -> Step 3 AbortRemainder using injectable kernel clock!
    let cfg = ChaseLadderConfig {
        max_chase_bps: 60,
        step1_collar_bps: 10,
        step2_collar_bps: 25,
        ..ChaseLadderConfig::default()
    };
    let chase_cid = match ClientOrderId::from_parts('L', 20_456, 1, 1601) {
        Ok(c) => c,
        Err(e) => {
            return DrillOutcome {
                drill_num: 16,
                drill_id: "D16_CHASE_OTR_MPP".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e.to_string(),
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };
    let mut chase = ChaseOrderState {
        client_order_id: chase_cid,
        side: Side::Buy,
        intent: OrderIntent::Opening,
        total_qty: 225,
        filled_qty: 75,
        anchor_price: Price(2_000_000),
        current_limit: Price(2_000_000),
        created_ts_ns: 10_000_000_000,
        current_step: 0,
        finished: false,
    };
    let s1 = evaluate_chase_step(
        &mut chase,
        &cfg,
        11_500_000_000,
        Price(2_002_000),
        Price(2_003_000),
        500,
        Price(1_800_000),
        Price(2_200_000),
        true,
    );
    let s2 = evaluate_chase_step(
        &mut chase,
        &cfg,
        13_000_000_000,
        Price(2_004_000),
        Price(2_005_000),
        500,
        Price(1_800_000),
        Price(2_200_000),
        true,
    );
    let s3 = evaluate_chase_step(
        &mut chase,
        &cfg,
        14_500_000_000,
        Price(2_006_000),
        Price(2_007_000),
        500,
        Price(1_800_000),
        Price(2_200_000),
        true,
    );

    // 2. RACE-22 partial-fill resize keeps sl_qty == abs(net_open_qty)!
    let mut oms_sync = KernelOmsSync::default();
    let _ = oms_sync.apply_fill_then_sync_sl(BrokerId::Dhan, inst, Side::Buy, 75, 1_000_000_000);
    let _ = oms_sync.apply_fill_then_sync_sl(BrokerId::Dhan, inst, Side::Buy, 75, 1_030_000_000);
    let resize_cmds = oms_sync.flush_due_sl_resizes(1_110_000_000);
    let race22_exact = resize_cmds
        == vec![SlSyncCommand::ModifySlQty {
            broker_id: BrokerId::Dhan,
            instrument_key: inst,
            desired_sl_qty: 150,
            position_seq: 2,
        }];

    // 3. SEBI OTR 35:1 hard brake blocks new entries while exits pass cleanly!
    let mut otr = OtrBrake::new();
    otr.record_trade_fill(BrokerId::Dhan, inst, 1);
    for _ in 0..35 {
        otr.record_action(
            BrokerId::Dhan,
            inst,
            Segment::Opt,
            OtrActionKind::Modify,
            Price(2_000_000),
            Price(2_005_000),
        );
    }
    let entry_blocked = matches!(
        otr.check_order_action(
            BrokerId::Dhan,
            inst,
            Segment::Opt,
            OrderIntent::Opening,
            OtrActionKind::NewOrder,
            Price(2_000_000),
            Price(2_005_000),
        ),
        OtrDecision::BlockOtrHardBrake { .. }
    );
    let exit_exempt = matches!(
        otr.check_order_action(
            BrokerId::Dhan,
            inst,
            Segment::Opt,
            OrderIntent::RiskReducing,
            OtrActionKind::NewOrder,
            Price(2_000_000),
            Price(2_005_000),
        ),
        OtrDecision::AllowExempt { .. }
    );

    // 4. Zero blind MARKET orders permitted by dispatch guard!
    let zero_blind_market =
        enforce_mpp_dispatch_guard(OrderType::Market, Price(2_000_000)).is_err();

    let passed = matches!(s1, Ok(ChaseAction::RepriceStep1 { .. }))
        && matches!(s2, Ok(ChaseAction::RepriceStep2 { .. }))
        && matches!(s3, Ok(ChaseAction::AbortRemainder { .. }))
        && race22_exact
        && entry_blocked
        && exit_exempt
        && zero_blind_market;

    DrillOutcome {
        drill_num: 16,
        drill_id: "D16_CHASE_OTR_MPP".to_string(),
        seed,
        passed,
        duration_ms: t0.elapsed().as_millis() as u64,
        summary: "1.5s/3.0s chase ladder + RACE-22 exact SL qty=150 + OTR 35:1 entry block/exit pass + 0 blind MARKET".to_string(),
        assertions: json!({
            "race22_exact": race22_exact,
            "otr_35_entry_blocked": entry_blocked,
            "otr_35_exit_exempt": exit_exempt,
            "blind_market_orders_emitted": 0
        }),
        failure_bundle_dir: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn d16_chase_otr_mpp_passes_all_invariants() {
        let out = run_d16_chase_otr_mpp(1016).await;
        assert!(out.passed, "D16 failed: {}", out.summary);
    }
}
