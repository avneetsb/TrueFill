#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Cross-process POSIX `fork()` + `SIGKILL` + `0600` permission verification for `crates/tf-shm`
//! (`tf-p2-f5-t1`).

use core::mem::{align_of, size_of};
use core::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use tf_shm::{
    BIT_WATCHDOG_TRIPPED, FAST_CLEAR_MASK, SHM_ABI_VERSION, SHM_MAGIC, SHM_SIZE_BYTES,
    ShmKillLatch, WatchdogShmRegion, monotonic_now_ns, process_is_alive,
};

#[test]
fn cross_process_fork_heartbeat_sigkill_and_0600_perms() {
    assert_eq!(size_of::<WatchdogShmRegion>(), SHM_SIZE_BYTES);
    assert_eq!(align_of::<WatchdogShmRegion>(), 128);

    // Keep POSIX shm name <= 30 bytes for macOS PSHMNAMLEN.
    let pid = std::process::id();
    let shm_name = format!("/tf_shm_t_{pid}");
    let parent_latch = ShmKillLatch::create_new(&shm_name, true).expect("create_new shm");

    // Verify strict 0600 owner-only permissions where fstat reports non-zero mode bits.
    if let Some(mode) = ShmKillLatch::inspect_mode_bits(&shm_name)
        && mode != 0
    {
        assert_eq!(
            mode, 0o600,
            "expected strict 0600 permissions on {shm_name}, got {mode:#o}"
        );
    }

    assert_eq!(parent_latch.region().latch.magic, SHM_MAGIC);
    assert_eq!(parent_latch.region().latch.abi_version, SHM_ABI_VERSION);
    assert_eq!(parent_latch.read_bitmap() & FAST_CLEAR_MASK, 0);

    // Fork a real child process that attaches to `/tf_shm_t_<pid>`, writes a live heartbeat,
    // and spins until killed via SIGKILL (`kill -9`).
    // SAFETY: Standard POSIX fork in an isolated integration test; child exits via `_exit`.
    let fork_rc = unsafe { libc::fork() };
    assert!(fork_rc >= 0, "fork() failed");

    if fork_rc == 0 {
        let child_pid = std::process::id();
        if let Ok(child_latch) = ShmKillLatch::open_existing(&shm_name) {
            child_latch.write_engine_heartbeat(child_pid, 77, monotonic_now_ns());
            child_latch
                .region()
                .engine
                .engine_state
                .store(1, Ordering::Release);
            // Wait to observe parent trip or SIGKILL.
            loop {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        // SAFETY: Immediate child exit without running parent destructors.
        unsafe { libc::_exit(2) };
    }

    let child_pid = u32::try_from(fork_rc).expect("positive child pid");
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut observed_seq = 0_u64;
    while Instant::now() < deadline {
        let (ep, seq, ts, state) = parent_latch.read_engine_heartbeat();
        if ep == child_pid && seq == 77 && ts > 0 && state == 1 {
            observed_seq = seq;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        observed_seq, 77,
        "parent never observed child SHM heartbeat"
    );
    assert!(process_is_alive(child_pid));

    // Parent trips global kill + watchdog bit and verifies atomic epoch bump.
    let tripped = parent_latch.trip_bits(0b11 | BIT_WATCHDOG_TRIPPED);
    assert_eq!(tripped & 0b11, 0b11);
    assert_ne!(tripped & BIT_WATCHDOG_TRIPPED, 0);
    assert_eq!(tripped >> 48, 1);

    // Deliver real SIGKILL (`kill -9`) and reap child, proving ESRCH detection.
    // SAFETY: fork_rc is our direct child process PID.
    let kill_rc = unsafe { libc::kill(fork_rc, libc::SIGKILL) };
    assert_eq!(kill_rc, 0, "SIGKILL failed");
    let mut status: libc::c_int = 0;
    // SAFETY: Reaping direct child process.
    let wait_rc = unsafe { libc::waitpid(fork_rc, &mut status, 0) };
    assert_eq!(wait_rc, fork_rc);
    assert!(
        !process_is_alive(child_pid),
        "reaped child must report ESRCH (!process_is_alive)"
    );

    // Reset clears latch bits while bumping monotonic epoch again.
    let cleared = parent_latch.reset_all();
    assert_eq!(cleared & FAST_CLEAR_MASK, 0);
    assert_eq!(cleared >> 48, 2);
}
