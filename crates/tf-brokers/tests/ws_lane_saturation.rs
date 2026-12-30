//! `EXEC_HOT` saturation & `RACE-23` `< 50 ms` `QUORUM_PEER` failover golden integration test
//! (`tf-p1-f13-t9`):
//! Drives `100_000` `ARCHIVE_BULK` frames alongside `1_000` latency-tagged `EXEC_HOT` frames,
//! stalls primary `EXEC_HOT` to promote `QUORUM_PEER`, and proves:
//! - `exec_hot_dropped == 0`
//! - `archive_shed_events > 0`
//! - `failover_ms < 50`
//! - `duplicate_seq_accepted == 0`.

use tf_brokers::quorum_failover::{
    ActiveFeedRole, QuorumFailoverController, SequencedFeedFrame, WatermarkDecision,
};
use tf_brokers::ws_lanes::WsLane;
use tf_core::broker::BrokerId;
use tf_core::instrument::InstrumentKey;

#[test]
fn exec_hot_zero_drops_under_100k_archive_saturation_and_sub_50ms_failover() {
    let mut ctrl = QuorumFailoverController::default();
    let exec_sym = InstrumentKey::from_canonical_str("NFO:NIFTY:OPT:20261231:245000000:CE");
    let archive_sym = InstrumentKey::from_canonical_str("NFO:NIFTY:OPT:20261231:260000000:CE");

    let base_ns = 1_735_000_000_000_000_000_i64;
    let mut exec_hot_accepted = 0_u64;
    let mut duplicate_seq_accepted = 0_u64;

    // 1. Saturate ARCHIVE_BULK with 100_000 frames/sec at 100% ring occupancy while interleaving
    // 1_000 EXEC_HOT latency-tagged frames/sec.
    for i in 1..=100_000_u64 {
        let now_ns = base_ns + (i as i64 * 10_000); // 10 us per archive frame -> 100k/s
        let arch_fill = if i >= 5_000 { 100 } else { 50 };
        let _ = ctrl.on_frame(
            SequencedFeedFrame {
                broker_id: BrokerId::Dhan,
                lane: WsLane::ArchiveBulk,
                shard_index: 0,
                instrument_key: archive_sym,
                exchange_seq: i,
                exchange_ts_ns: now_ns,
                is_pinned: false,
            },
            now_ns,
            arch_fill,
        );

        if i % 100 == 0 {
            let exec_seq = i / 100;
            let dec = ctrl.on_frame(
                SequencedFeedFrame {
                    broker_id: BrokerId::Dhan,
                    lane: WsLane::ExecHot,
                    shard_index: 0,
                    instrument_key: exec_sym,
                    exchange_seq: exec_seq,
                    exchange_ts_ns: now_ns,
                    is_pinned: true,
                },
                now_ns,
                arch_fill,
            );
            assert!(
                matches!(dec, WatermarkDecision::Accepted { gap_detected: None }),
                "EXEC_HOT must never be dropped or shed under ARCHIVE_BULK saturation"
            );
            exec_hot_accepted += 1;

            // Inject reordered duplicate from QUORUM_PEER with same seq -> MUST be rejected!
            let dup = ctrl.on_frame(
                SequencedFeedFrame {
                    broker_id: BrokerId::Zerodha,
                    lane: WsLane::QuorumPeer,
                    shard_index: 0,
                    instrument_key: exec_sym,
                    exchange_seq: exec_seq,
                    exchange_ts_ns: now_ns + 500_000,
                    is_pinned: true,
                },
                now_ns + 500_000,
                arch_fill,
            );
            if !matches!(dup, WatermarkDecision::DroppedStaleWatermark) {
                duplicate_seq_accepted += 1;
            }
        }
    }

    assert_eq!(exec_hot_accepted, 1_000);
    assert_eq!(duplicate_seq_accepted, 0);

    // 2. Stall EXEC_HOT primary after seq=1_000 while QUORUM_PEER advances seq=1_001 at +30 ms.
    let stall_start_ns = base_ns + 1_000_000_000;
    let quorum_tick_ns = stall_start_ns + 30_000_000; // +30 ms
    let q_dec = ctrl.on_frame(
        SequencedFeedFrame {
            broker_id: BrokerId::Zerodha,
            lane: WsLane::QuorumPeer,
            shard_index: 0,
            instrument_key: exec_sym,
            exchange_seq: 1_001,
            exchange_ts_ns: quorum_tick_ns,
            is_pinned: true,
        },
        quorum_tick_ns,
        100,
    );
    assert!(matches!(
        q_dec,
        WatermarkDecision::Accepted { gap_detected: None }
    ));

    let promo = ctrl
        .check_failover(
            exec_sym,
            BrokerId::Zerodha,
            0,
            stall_start_ns,
            quorum_tick_ns + 2_000_000, // +32 ms total (< 50 ms SLA!)
        )
        .expect("QUORUM_PEER must promote cleanly");
    assert_eq!(
        ctrl.active_role(exec_sym),
        ActiveFeedRole::QuorumPeerPromoted
    );
    assert!(
        promo.failover_ms < 50,
        "failover_ms {} must be < 50 ms",
        promo.failover_ms
    );

    // 3. Replaying late stale EXEC_HOT seq=1_000 after failover is strictly rejected (0 duplicates).
    let late_dup = ctrl.on_frame(
        SequencedFeedFrame {
            broker_id: BrokerId::Dhan,
            lane: WsLane::ExecHot,
            shard_index: 0,
            instrument_key: exec_sym,
            exchange_seq: 1_000,
            exchange_ts_ns: stall_start_ns,
            is_pinned: true,
        },
        quorum_tick_ns + 5_000_000,
        100,
    );
    assert_eq!(late_dup, WatermarkDecision::DroppedStaleWatermark);

    // 4. Verify daily health counters match exact isolation invariants.
    let exec_stats = ctrl.counters(BrokerId::Dhan, WsLane::ExecHot, 0);
    let arch_stats = ctrl.counters(BrokerId::Dhan, WsLane::ArchiveBulk, 0);
    let quorum_stats = ctrl.counters(BrokerId::Zerodha, WsLane::QuorumPeer, 0);
    assert_eq!(exec_stats.frames_dropped, 0, "exec_hot_dropped must be 0");
    assert!(arch_stats.shed_events > 90_000, "archive_shed_events > 0");
    assert_eq!(quorum_stats.failover_count, 1);
    assert!(quorum_stats.max_failover_ms < 50);
}
