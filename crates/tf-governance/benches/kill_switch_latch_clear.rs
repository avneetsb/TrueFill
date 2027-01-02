//! Criterion benchmark verifying `< 10 ns` clear-path kill latch read (`tf-p2-f5-t3`).

use core::sync::atomic::{AtomicI64, AtomicU32, AtomicU64};
use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use tf_core::{BrokerId, Segment};
use tf_governance::kill_switch::effective_mode;
use tf_shm::{
    EngineHeartbeatBlock, KillLatchBlock, SHM_ABI_VERSION, SHM_MAGIC, WatchdogShmRegion,
    WatchdogStatusBlock,
};

fn bench_kill_switch_latch_clear(c: &mut Criterion) {
    let region = WatchdogShmRegion {
        latch: KillLatchBlock {
            magic: SHM_MAGIC,
            abi_version: SHM_ABI_VERSION,
            engine_pid: AtomicU32::new(1),
            kill_bitmap: AtomicU64::new(0),
            strategy_modes: core::array::from_fn(|_| AtomicU64::new(0)),
            _pad0: [0; 40],
        },
        engine: EngineHeartbeatBlock {
            heartbeat_seq: AtomicU64::new(1),
            last_ts_ns: AtomicI64::new(1),
            open_working_orders: AtomicU32::new(0),
            open_short_option_legs: AtomicU32::new(0),
            engine_state: AtomicU32::new(1),
            watchdog_timeout_ms: AtomicU32::new(3_000),
            _pad1: [0; 96],
        },
        watchdog: WatchdogStatusBlock {
            watchdog_pid: AtomicU32::new(2),
            watchdog_action_state: AtomicU32::new(0),
            watchdog_heartbeat_seq: AtomicU64::new(1),
            watchdog_last_ts_ns: AtomicI64::new(1),
            _pad2: [0; 104],
        },
    };

    c.bench_function("kill_switch_latch_clear/effective_mode_clear_path", |b| {
        b.iter(|| {
            black_box(effective_mode(
                black_box(&region),
                black_box(BrokerId::Dhan),
                black_box(Segment::Opt),
                black_box(3),
            ))
        });
    });
}

criterion_group!(benches, bench_kill_switch_latch_clear);
criterion_main!(benches);
