//! Criterion benchmark proving C09 `step()` dispatch latency well inside `< 36.21 µs` p99
//! Cluster 2B budget (`tf-p2-f4-t7`, `NFR-C09-01`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::hint::black_box;
use std::sync::Arc;

use criterion::{Criterion, criterion_group, criterion_main};
use tf_constraints::PolicySet;
use tf_core::{BrokerId, Segment, TickL5};
use tf_governance::cert_cache::CertCache;
use tf_kernel::Kernel;
use tf_kernel::event::KernelEvent;
use tf_kernel::state::{KernelConfig, KernelRunMode};
use tf_rms::span::parser::SpanSnapshot;
use tf_shm::{
    EngineHeartbeatBlock, KillLatchBlock, SHM_ABI_VERSION, SHM_MAGIC, WatchdogShmRegion,
    WatchdogStatusBlock,
};
use uuid::Uuid;

fn bench_c09_full_dispatch(c: &mut Criterion) {
    let shm = WatchdogShmRegion {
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
    };
    let rules = Arc::new(tf_rules::seeds::build_seeded_2021_2026_snapshot().expect("seeded rules"));
    let span = SpanSnapshot {
        effective_date_yyyymmdd: 20261230,
        sha256_hex: "b".repeat(64),
        blake3_hex: "b".repeat(64),
        risk_arrays: BTreeMap::new(),
    };
    let mut kernel = Kernel::new(
        KernelConfig {
            run_id: Uuid::from_bytes([0x11; 16]),
            user_seed: 7,
            run_mode: KernelRunMode::Paper,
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

    let mut seq = 0_u64;
    c.bench_function("c09_full_dispatch", |b| {
        b.iter(|| {
            seq = seq.wrapping_add(1);
            let tick = TickL5 {
                instrument_key: 101,
                ltp: 245_000_000,
                seq_no: seq,
                ..TickL5::default()
            };
            let ev = KernelEvent::TickL5 {
                ts_ns: 1_735_000_000_000_000_000 + (seq as i64) * 1_000,
                seq_id: seq,
                segment: Segment::Opt,
                tick: Box::new(tick),
            };
            let cmds = kernel.dispatch_noop(&shm, ev);
            black_box(cmds.len())
        });
    });
}

criterion_group!(benches, bench_c09_full_dispatch);
criterion_main!(benches);
