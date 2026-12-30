#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout
)]
//! Phase 0 Spike 3 (`tf-p0-f4-s3`): `384 B` POSIX SHM read latency & `kill -9` detection.

use std::hint::black_box;
use std::process::Command;
use std::time::{Duration, Instant};

use tf_shm::{
    BIT_C17_AUTONOMY_HALTED, BIT_WATCHDOG_TRIPPED, ENGINE_STATE_SHUTDOWN_CLEAN, SHM_ABI_VERSION,
    SHM_MAGIC, ShmKillLatch, WatchdogShmRegion, monotonic_now_ns, process_is_alive,
};

#[test]
fn spike_shm_child_writer() {
    let Some(name) = std::env::vars().find_map(|(k, v)| (k == "TF_SPIKE_SHM_NAME").then_some(v))
    else {
        return;
    };
    let latch = ShmKillLatch::open_existing(&name).expect("child open_existing");
    let pid = std::process::id();
    let mut seq = 1u64;
    loop {
        latch.write_engine_heartbeat(pid, seq, monotonic_now_ns());
        seq = seq.wrapping_add(1);
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
#[ignore = "Phase 0 spike harness"]
fn phase0_spike_shm_kill9() {
    assert_eq!(core::mem::size_of::<WatchdogShmRegion>(), 384);
    assert_eq!(core::mem::align_of::<WatchdogShmRegion>(), 128);
    assert_eq!(SHM_MAGIC, 0x5446_4B49_4C4C_5631);
    assert_eq!(SHM_ABI_VERSION, 1);

    let shm_name = format!("/tf_ks_{}", std::process::id());
    let latch = ShmKillLatch::create_new(&shm_name, true).expect("create_new 384B shm");

    // 1. Measure Acquire read latency across 20M iterations.
    let iters: u64 = 20_000_000;
    let start = Instant::now();
    let mut acc = 0u64;
    for _ in 0..iters {
        acc |= black_box(latch.read_bitmap());
    }
    let elapsed_ns = start.elapsed().as_nanos() as f64;
    let ns_per_read = elapsed_ns / (iters as f64);
    assert_eq!(acc, 0);
    println!(
        "SPIKE_S3 read_latency_ns={ns_per_read:.3} mlocked={} iters={iters}",
        latch.is_mlocked()
    );
    assert!(
        ns_per_read < 10.0,
        "expected < 10 ns Acquire read latency, got {ns_per_read:.3} ns"
    );

    // 2. Spawn independent heartbeat writer process, kill -9, detect <= 3 s.
    let exe = std::env::current_exe().expect("current_exe");
    let mut child = Command::new(exe)
        .args(["--exact", "spike_shm_child_writer", "--nocapture"])
        .env("TF_SPIKE_SHM_NAME", &shm_name)
        .spawn()
        .expect("spawn child writer");

    let wait_start = Instant::now();
    loop {
        let (epid, seq, _, _) = latch.read_engine_heartbeat();
        if epid == child.id() && seq >= 2 {
            break;
        }
        assert!(
            wait_start.elapsed() < Duration::from_secs(5),
            "child never started heartbeat"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    // Send SIGKILL (kill -9).
    let kill_start = Instant::now();
    child.kill().expect("SIGKILL child");
    let _ = child.wait();

    let mut detected_ms = None;
    while kill_start.elapsed() <= Duration::from_secs(3) {
        let (epid, _seq, last_ts_ns, state) = latch.read_engine_heartbeat();
        let stall_ns = monotonic_now_ns().saturating_sub(last_ts_ns);
        let dead = state != ENGINE_STATE_SHUTDOWN_CLEAN
            && (!process_is_alive(epid) || stall_ns > 500_000_000);
        if dead {
            let next = latch.trip_bits(BIT_WATCHDOG_TRIPPED | BIT_C17_AUTONOMY_HALTED | 0b10);
            assert_ne!(next & BIT_WATCHDOG_TRIPPED, 0);
            detected_ms = Some(kill_start.elapsed().as_secs_f64() * 1_000.0);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    let ms = detected_ms.expect("watchdog failed to detect kill -9 within 3 s");
    println!(
        "SPIKE_S3 kill9_detect_ms={ms:.2} latch_bitmap={:#x}",
        latch.read_bitmap()
    );
    assert!(ms <= 3_000.0);
}
