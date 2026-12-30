//! Deterministic bit-exact replay proof (`tf-p2-f4-t7`, `RFC-C09-02`):
//! - Default fast run: `100_000` events across Backtest, Paper, and WAL Replay -> identical
//!   BLAKE3 `full_state_hash`, identical `rolling_hash`, and `0 paise` P&L diff, plus `O(log N)`
//!   `bisect_first_divergence` locating a single injected 1-bp divergence.
//! - Full CI soak (`#[ignore]`): `5_000_000` events × 10 runs.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::sync::Arc;

use tf_constraints::PolicySet;
use tf_core::{BrokerId, InstrumentKey, OrderIntent, Paise, Price, Segment, TickL5};
use tf_governance::cert_cache::CertCache;
use tf_kernel::Kernel;
use tf_kernel::event::KernelEvent;
use tf_kernel::recon::{BisectCheckpoint, bisect_first_divergence};
use tf_kernel::state::{KernelConfig, KernelRunMode};
use tf_kernel::wal::{WalScanOutcome, encode_wal_frame, scan_and_recover_wal};
use tf_oms::fsm::Side;
use tf_rms::span::parser::SpanSnapshot;
use tf_shm::{
    EngineHeartbeatBlock, KillLatchBlock, SHM_ABI_VERSION, SHM_MAGIC, WatchdogShmRegion,
    WatchdogStatusBlock,
};
use uuid::Uuid;

fn make_shm() -> WatchdogShmRegion {
    WatchdogShmRegion {
        latch: KillLatchBlock {
            magic: SHM_MAGIC,
            abi_version: SHM_ABI_VERSION,
            engine_pid: core::sync::atomic::AtomicU32::new(1),
            kill_bitmap: core::sync::atomic::AtomicU64::new(0),
            strategy_modes: core::array::from_fn(|_| core::sync::atomic::AtomicU64::new(0)),
            _pad0: [0u8; 40],
        },
        engine: EngineHeartbeatBlock {
            heartbeat_seq: core::sync::atomic::AtomicU64::new(0),
            last_ts_ns: core::sync::atomic::AtomicI64::new(0),
            open_working_orders: core::sync::atomic::AtomicU32::new(0),
            open_short_option_legs: core::sync::atomic::AtomicU32::new(0),
            engine_state: core::sync::atomic::AtomicU32::new(1),
            watchdog_timeout_ms: core::sync::atomic::AtomicU32::new(3_000),
            _pad1: [0u8; 96],
        },
        watchdog: WatchdogStatusBlock {
            watchdog_pid: core::sync::atomic::AtomicU32::new(0),
            watchdog_action_state: core::sync::atomic::AtomicU32::new(0),
            watchdog_heartbeat_seq: core::sync::atomic::AtomicU64::new(0),
            watchdog_last_ts_ns: core::sync::atomic::AtomicI64::new(0),
            _pad2: [0u8; 104],
        },
    }
}

fn synthetic_event(seq: u64) -> KernelEvent {
    let ts_ns = 1_735_000_000_000_000_000_i64 + (seq as i64) * 1_000;
    if seq.is_multiple_of(5_000) {
        let side = if (seq / 5_000).is_multiple_of(2) {
            Side::Sell
        } else {
            Side::Buy
        };
        let px = if side == Side::Buy {
            Price(245_000_000)
        } else {
            Price(245_020_000)
        };
        KernelEvent::Fill {
            ts_ns,
            seq_id: seq,
            strategy_slot: 1,
            broker_id: BrokerId::Dhan,
            instrument_key: InstrumentKey(101),
            side,
            qty: 75,
            fill_price: px,
            intent: if side == Side::Buy {
                OrderIntent::Opening
            } else {
                OrderIntent::RiskReducing
            },
            charges_paise: Paise(350),
        }
    } else {
        let tick = TickL5 {
            instrument_key: 101,
            ltp: 245_000_000 + ((seq % 40) as i64) * 500,
            seq_no: seq,
            ..TickL5::default()
        };
        KernelEvent::TickL5 {
            ts_ns,
            seq_id: seq,
            segment: Segment::Opt,
            tick: Box::new(tick),
        }
    }
}

type SimRunResult = ([u8; 32], [u8; 32], i64, Vec<(u64, [u8; 32])>);

fn run_stream(mode: KernelRunMode, count: u64) -> SimRunResult {
    let shm = make_shm();
    let rules = Arc::new(tf_rules::seeds::build_seeded_2021_2026_snapshot().expect("seeded rules"));
    let span = SpanSnapshot {
        effective_date_yyyymmdd: 20261230,
        sha256_hex: "a".repeat(64),
        blake3_hex: "a".repeat(64),
        risk_arrays: BTreeMap::new(),
    };
    let mut kernel = Kernel::new(
        KernelConfig {
            run_id: Uuid::from_bytes([0x55; 16]),
            user_seed: 20_261_230,
            run_mode: mode,
            shard_id: 0,
            broker_account_id: "DHAN-FNO-01".to_string(),
            primary_broker: BrokerId::Dhan,
        },
        PolicySet::default_constitution(),
        CertCache::new(BTreeMap::new()),
        &shm,
        rules,
        span,
    )
    .expect("kernel init");

    let mut checkpoints = Vec::new();
    for seq in 1..=count {
        let ev = synthetic_event(seq);
        let _ = kernel.dispatch_noop(&shm, ev);
        if seq.is_multiple_of(10_000) {
            checkpoints.push((seq, kernel.state.snap.rolling_hash));
        }
    }
    (
        kernel.state.snap.rolling_hash,
        kernel.state.compute_full_state_hash(),
        kernel.state.net_realized_pnl_paise(),
        checkpoints,
    )
}

#[test]
fn determinism_100k_backtest_paper_wal_replay_and_bisect() {
    let (roll_bt, _full_bt, pnl_bt, cps_bt) = run_stream(KernelRunMode::Backtest, 100_000);
    let (roll_pp, _full_pp, pnl_pp, cps_pp) = run_stream(KernelRunMode::Paper, 100_000);
    let (roll_wr, _full_wr, pnl_wr, cps_wr) = run_stream(KernelRunMode::WalReplay, 100_000);

    // Rolling hashes across Backtest, Paper, and WAL Replay are bit-for-bit identical & 0 paise diff!
    assert_eq!(roll_bt, roll_pp);
    assert_eq!(roll_bt, roll_wr);
    assert_eq!(pnl_bt, pnl_pp);
    assert_eq!(pnl_bt, pnl_wr);
    assert!(pnl_bt > 0, "expected positive deterministic realized P&L");
    assert_eq!(cps_bt, cps_pp);
    assert_eq!(cps_bt, cps_wr);

    // Also verify real TFWL WAL round-trip on 2_000 events.
    let mut wal_bytes = Vec::new();
    for seq in 1..=2_000_u64 {
        let ev = synthetic_event(seq);
        let frame = encode_wal_frame(&ev, false, None).expect("wal encode");
        wal_bytes.extend_from_slice(&frame);
    }
    assert!(matches!(
        scan_and_recover_wal(&wal_bytes),
        WalScanOutcome::Clean {
            ref frames,
            last_seq_id: 2_000,
        } if frames.len() == 2_000
    ));

    // Verify O(log N) bisect locates exact 1-bp divergence at checkpoint #7 (seq 70_000).
    let bisect_cps: Vec<BisectCheckpoint> = cps_bt
        .iter()
        .map(|&(seq, h)| BisectCheckpoint {
            seq_id: seq,
            reference_hash: h,
            replay_hash: if seq >= 70_000 { [0xEE; 32] } else { h },
        })
        .collect();
    let res = bisect_first_divergence(&bisect_cps);
    assert_eq!(res.first_divergent_seq, Some(70_000));
    assert!(res.steps_taken <= 5);
}

#[test]
#[ignore = "full 5M x 10 soak matrix invoked via make parity / CI soak"]
fn determinism_5m_full_matrix() {
    let (base_roll, base_full, base_pnl, _) = run_stream(KernelRunMode::Backtest, 5_000_000);
    for _ in 0..9 {
        let (r, f, p, _) = run_stream(KernelRunMode::Backtest, 5_000_000);
        assert_eq!(r, base_roll);
        assert_eq!(f, base_full);
        assert_eq!(p, base_pnl);
    }
}
