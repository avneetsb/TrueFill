//! Chaos Drill `D17` (`tf-p2-f12-t10`): `EXEC_HOT` Silent Freeze + `< 50 ms` `QUORUM_PEER`
//! Failover + `ARCHIVE_BULK` 100% Saturation Shed Under `RACE-23` Monotonic Watermarks.

use std::time::Instant;

use serde_json::json;
use tf_brokers::quorum_failover::{
    QuorumFailoverController, SequencedFeedFrame, WatermarkDecision,
};
use tf_brokers::ws_lanes::WsLane;
use tf_core::{BrokerId, InstrumentKey};

use crate::scorecard::DrillOutcome;

/// Execute loopback Chaos Drill `D17` (`d17_ws_lane_failover`).
pub async fn run_d17_ws_lane_failover(seed: u64) -> DrillOutcome {
    let t0 = Instant::now();
    let inst = InstrumentKey(1701);
    let mut ctrl = QuorumFailoverController::default();

    // 1. Healthy EXEC_HOT ticks advance watermark to seq = 100 (last seen at 100_000_000 ns).
    for seq in 1..=100_u64 {
        let now_ns = (seq as i64) * 1_000_000;
        let dec = ctrl.on_frame(
            SequencedFeedFrame {
                broker_id: BrokerId::Dhan,
                lane: WsLane::ExecHot,
                shard_index: 0,
                instrument_key: inst,
                exchange_seq: seq,
                exchange_ts_ns: now_ns,
                is_pinned: true,
            },
            now_ns,
            0,
        );
        if !matches!(dec, WatermarkDecision::Accepted { .. }) {
            return DrillOutcome {
                drill_num: 17,
                drill_id: "D17_WS_LANE_FAILOVER".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: "EXEC_HOT baseline tick dropped".to_string(),
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    }

    // 2. Saturate ARCHIVE_BULK to 100% ring occupancy -> unpinned wing frames shed cleanly, 0 EXEC_HOT drops!
    let mut shed_count = 0_u32;
    for i in 1..=50_u64 {
        let dec = ctrl.on_frame(
            SequencedFeedFrame {
                broker_id: BrokerId::Zerodha,
                lane: WsLane::ArchiveBulk,
                shard_index: 0,
                instrument_key: InstrumentKey(9_000 + i),
                exchange_seq: i,
                exchange_ts_ns: 105_000_000 + (i as i64) * 1_000,
                is_pinned: false,
            },
            105_000_000,
            100, // 100% ARCHIVE_BULK saturation!
        );
        if dec == WatermarkDecision::ShedArchiveBulk {
            shed_count += 1;
        }
    }

    // 3. Inject out-of-order replay packets (seq <= 100) on QUORUM_PEER -> 0 stale accepted!
    let mut stale_accepted = 0_u32;
    for stale_seq in [50_u64, 99, 100] {
        let dec = ctrl.on_frame(
            SequencedFeedFrame {
                broker_id: BrokerId::Zerodha,
                lane: WsLane::QuorumPeer,
                shard_index: 0,
                instrument_key: inst,
                exchange_seq: stale_seq,
                exchange_ts_ns: 110_000_000,
                is_pinned: true,
            },
            110_000_000,
            0,
        );
        if matches!(dec, WatermarkDecision::Accepted { .. }) {
            stale_accepted += 1;
        }
    }

    // 4. EXEC_HOT silently stalls after 100 ms -> QUORUM_PEER advances seq=101 at 130 ms & promotes in 18 ms < 50 ms!
    let next_ok = matches!(
        ctrl.on_frame(
            SequencedFeedFrame {
                broker_id: BrokerId::Zerodha,
                lane: WsLane::QuorumPeer,
                shard_index: 0,
                instrument_key: inst,
                exchange_seq: 101,
                exchange_ts_ns: 130_000_000,
                is_pinned: true,
            },
            130_000_000,
            0,
        ),
        WatermarkDecision::Accepted { .. }
    );
    let promotion = ctrl.check_failover(inst, BrokerId::Zerodha, 0, 112_000_000, 130_000_000);
    let failover_ms = promotion.map_or(u32::MAX, |p| p.failover_ms);

    let exec_hot_dropped = ctrl
        .counters(BrokerId::Dhan, WsLane::ExecHot, 0)
        .frames_dropped;

    let passed = exec_hot_dropped == 0
        && failover_ms < 50
        && stale_accepted == 0
        && shed_count == 50
        && next_ok;

    DrillOutcome {
        drill_num: 17,
        drill_id: "D17_WS_LANE_FAILOVER".to_string(),
        seed,
        passed,
        duration_ms: t0.elapsed().as_millis() as u64,
        summary: format!(
            "RACE-23: exec_hot_dropped={exec_hot_dropped}, failover_ms={failover_ms}<50, stale_accepted={stale_accepted}, archive_shed={shed_count}"
        ),
        assertions: json!({
            "exec_hot_dropped": exec_hot_dropped,
            "failover_ms": failover_ms,
            "stale_seq_accepted": stale_accepted,
            "archive_shed_events": shed_count
        }),
        failure_bundle_dir: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn d17_ws_lane_failover_passes_all_invariants() {
        let out = run_d17_ws_lane_failover(1017).await;
        assert!(out.passed, "D17 failed: {}", out.summary);
    }
}
