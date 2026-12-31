//! `make parity` / `tf-p4-f9-t1`: Golden 3-mode (Backtest, Paper, WAL Replay) deterministic
//! BLAKE3 state-hash equality and zero-paise P&L parity check across `100_000` events, plus
//! full `TFWL` WAL encoding and recovery parity.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::sync::Arc;

use tf_constraints::PolicySet;
use tf_core::{BrokerId, InstrumentKey, OrderIntent, Paise, Price, Segment, TickL5};
use tf_governance::cert_cache::CertCache;
use tf_kernel::Kernel;
use tf_kernel::event::KernelEvent;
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
            Price(240_000_000)
        } else {
            Price(240_025_000)
        };
        KernelEvent::Fill {
            ts_ns,
            seq_id: seq,
            strategy_slot: 1,
            broker_id: BrokerId::Dhan,
            instrument_key: InstrumentKey(1001),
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
            instrument_key: 1001,
            ltp: 240_000_000 + ((seq % 100) as i64) * 1_000,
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

fn run_mode(mode: KernelRunMode, events: &[KernelEvent]) -> ([u8; 32], [u8; 32], i64) {
    let shm = make_shm();
    let rules = Arc::new(tf_rules::seeds::build_seeded_2021_2026_snapshot().expect("seeded rules"));
    let span = SpanSnapshot {
        effective_date_yyyymmdd: 20261230,
        sha256_hex: "a".repeat(64),
        blake3_hex: "a".repeat(64),
        risk_arrays: BTreeMap::new(),
    };
    let mut k = Kernel::new(
        KernelConfig {
            run_id: Uuid::from_bytes([0x66; 16]),
            user_seed: 20_261_229,
            run_mode: mode,
            shard_id: 0,
            broker_account_id: "DHAN-FNO-01".to_owned(),
            primary_broker: BrokerId::Dhan,
        },
        PolicySet::default_constitution(),
        CertCache::new(BTreeMap::new()),
        &shm,
        rules,
        span,
    )
    .expect("kernel init");

    for ev in events {
        let _ = k.dispatch_noop(&shm, ev.clone());
    }
    (
        k.state.snap.rolling_hash,
        k.state.compute_full_state_hash(),
        k.state.net_realized_pnl_paise(),
    )
}

#[test]
fn golden_wal_determinism_three_modes_bit_exact() {
    let events: Vec<KernelEvent> = (1..=100_000_u64).map(synthetic_event).collect();
    let (r_bt, _h_bt, pnl_bt) = run_mode(KernelRunMode::Backtest, &events);
    let (r_pp, _h_pp, pnl_pp) = run_mode(KernelRunMode::Paper, &events);
    let (r_wr, _h_wr, pnl_wr) = run_mode(KernelRunMode::WalReplay, &events);

    assert_eq!(r_bt, r_pp, "Backtest vs Paper rolling_hash drift");
    assert_eq!(r_bt, r_wr, "Backtest vs WalReplay rolling_hash drift");
    assert_eq!(pnl_bt, pnl_pp, "Backtest vs Paper PnL paise drift");
    assert_eq!(pnl_bt, pnl_wr, "Backtest vs WalReplay PnL paise drift");
    assert!(pnl_bt > 0, "expected positive deterministic realized P&L");

    // Verify deterministic TFWL WAL framing & clean recovery over 5,000 events, then replay them.
    let mut wal_bytes = Vec::new();
    for ev in events.iter().take(5_000) {
        let frame = encode_wal_frame(ev, false, None).expect("wal encode");
        wal_bytes.extend_from_slice(&frame);
    }
    let outcome = scan_and_recover_wal(&wal_bytes);
    assert!(matches!(
        outcome,
        WalScanOutcome::Clean {
            ref frames,
            last_seq_id: 5_000,
        } if frames.len() == 5_000
    ));
    let recovered: Vec<KernelEvent> = match outcome {
        WalScanOutcome::Clean { frames, .. } => frames.into_iter().map(|f| f.event).collect(),
        _ => Vec::new(),
    };
    assert_eq!(recovered.len(), 5_000);

    let (r_orig, h_orig, pnl_orig) = run_mode(KernelRunMode::Backtest, &events[..5_000]);
    let (r_rec, h_rec, pnl_rec) = run_mode(KernelRunMode::WalReplay, &recovered);
    assert_eq!(r_orig, r_rec, "WAL recovered rolling_hash drift");
    assert_eq!(pnl_orig, pnl_rec, "WAL recovered PnL paise drift");
    // Re-running identical Backtest vs Backtest proves full_state_hash (including mode tag) exactness.
    let (_r_orig2, h_orig2, _pnl_orig2) = run_mode(KernelRunMode::Backtest, &events[..5_000]);
    assert_eq!(
        h_orig, h_orig2,
        "Backtest full_state_hash determinism drift"
    );
    let (_r_rec2, h_rec2, _pnl_rec2) = run_mode(KernelRunMode::WalReplay, &recovered);
    assert_eq!(h_rec, h_rec2, "WalReplay full_state_hash determinism drift");
}
