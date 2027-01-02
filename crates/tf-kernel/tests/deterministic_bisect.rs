#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Kernel Deterministic `100_000`-Frame `.tfwl` WAL `bisect` Verification (`tf-p3-f9-t6`).
//!
//! Injects a single `1-paise` corruption at frame `k = 63_421` inside a `100_000`-frame
//! `.tfwl` WAL fixture and proves `O(log N)` binary search (`bisect_first_divergence`)
//! locates exact frame `k = 63_421` in `<= 17` probes (`ceil(log2(100_000)) = 17`) with
//! zero false positives on clean runs.

use tf_constraints::{
    EffectivePolicyTable, PolicySet, RmsBaselinePolicy as ConstraintBaselinePolicy,
};
use tf_core::{BrokerId, InstrumentKey, OrderIntent, Paise, Price};
use tf_kernel::event::KernelEvent;
use tf_kernel::pipeline::step_pure;
use tf_kernel::recon::{BisectCheckpoint, bisect_first_divergence};
use tf_kernel::state::{KernelConfig, KernelRunMode, KernelState};
use tf_kernel::wal::{WalScanOutcome, encode_wal_frame, scan_and_recover_wal};
use tf_oms::fsm::Side;
use uuid::Uuid;

const FRAME_COUNT: usize = 100_000;
const CORRUPT_FRAME_SEQ: u64 = 63_421;
const MAX_BISECT_PROBES: u32 = 17; // ceil(log2(100_000)) == 17

fn fresh_replay_state() -> KernelState {
    let policy = PolicySet::default_constitution();
    let table = EffectivePolicyTable::compile(&ConstraintBaselinePolicy::default(), &policy);
    KernelState::new(
        KernelConfig {
            run_id: Uuid::from_bytes([0x55; 16]),
            user_seed: 20_261_230,
            run_mode: KernelRunMode::WalReplay,
            shard_id: 0,
            broker_account_id: "BISECT-100K".to_string(),
            primary_broker: BrokerId::Dhan,
        },
        table,
        policy.compute_canonical_hash(),
        [0u8; 32],
        20_261_230,
    )
}

fn build_event(seq_id: u64, charges_paise: i64) -> KernelEvent {
    let is_buy = seq_id % 2 == 1;
    KernelEvent::Fill {
        ts_ns: 1_767_000_000_000_000_000 + (seq_id as i64) * 1_000,
        seq_id,
        strategy_slot: 1,
        broker_id: BrokerId::Dhan,
        instrument_key: InstrumentKey(1),
        side: if is_buy { Side::Buy } else { Side::Sell },
        qty: 75,
        fill_price: Price(if is_buy { 24_500_000 } else { 24_510_000 }),
        intent: if is_buy {
            OrderIntent::Opening
        } else {
            OrderIntent::RiskReducing
        },
        charges_paise: Paise(charges_paise),
    }
}

#[test]
fn deterministic_bisect_pinpoints_1_paise_corruption_in_100000_frame_wal_within_17_probes() {
    // 1. Record reference 100_000-frame .tfwl WAL with exact per-frame rolling state hash checkpoints
    let mut ref_state = fresh_replay_state();
    let mut wal_bytes = Vec::with_capacity(FRAME_COUNT * 160);
    for seq in 1..=(FRAME_COUNT as u64) {
        let ev = build_event(seq, 100);
        let _ = step_pure(&mut ref_state, ev.clone());
        let frame = encode_wal_frame(&ev, false, Some(ref_state.snap.rolling_hash))
            .expect("encode wal frame");
        wal_bytes.extend_from_slice(&frame);
    }

    // 2. Scan and verify 100_000 frames recover cleanly with zero CRC errors
    let frames = match scan_and_recover_wal(&wal_bytes) {
        WalScanOutcome::Clean { frames, .. } => frames,
        other => panic!("expected clean 100_000-frame WAL scan, got {other:?}"),
    };
    assert_eq!(frames.len(), FRAME_COUNT);

    // 3. Clean replay produces zero false positives (first_divergent_seq == None)
    let mut clean_state = fresh_replay_state();
    let mut clean_checkpoints = Vec::with_capacity(FRAME_COUNT);
    for frame in &frames {
        let _ = step_pure(&mut clean_state, frame.event.clone());
        clean_checkpoints.push(BisectCheckpoint {
            seq_id: frame.seq_id,
            reference_hash: frame.state_hash_checkpoint.expect("checkpoint hash"),
            replay_hash: clean_state.snap.rolling_hash,
        });
    }
    let clean_bisect = bisect_first_divergence(&clean_checkpoints);
    assert_eq!(clean_bisect.first_divergent_seq, None);
    assert!(
        clean_bisect.steps_taken <= MAX_BISECT_PROBES,
        "expected <= {MAX_BISECT_PROBES} probes, took {}",
        clean_bisect.steps_taken
    );

    // 4. Inject a single 1-paise corruption (+1p on charges_paise) strictly at frame 63_421!
    let mut corrupt_state = fresh_replay_state();
    let mut corrupt_checkpoints = Vec::with_capacity(FRAME_COUNT);
    for frame in &frames {
        let ev = if frame.seq_id == CORRUPT_FRAME_SEQ {
            build_event(frame.seq_id, 101) // exact +1 paise corruption!
        } else {
            frame.event.clone()
        };
        let _ = step_pure(&mut corrupt_state, ev);
        corrupt_checkpoints.push(BisectCheckpoint {
            seq_id: frame.seq_id,
            reference_hash: frame.state_hash_checkpoint.expect("checkpoint hash"),
            replay_hash: corrupt_state.snap.rolling_hash,
        });
    }

    // Prove 1-paise PnL delta propagated and O(log N) binary search pinpoints exact frame 63_421 in <= 17 probes!
    assert_eq!(
        ref_state.net_realized_pnl_paise() - corrupt_state.net_realized_pnl_paise(),
        1
    );
    let found = bisect_first_divergence(&corrupt_checkpoints);
    assert_eq!(found.first_divergent_seq, Some(CORRUPT_FRAME_SEQ));
    assert!(
        found.steps_taken <= MAX_BISECT_PROBES,
        "expected <= {MAX_BISECT_PROBES} probes for 100k frames, got {}",
        found.steps_taken
    );
}
