#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]
//! Quarantined POSIX shared-memory FFI leaf for kill switch `384 B` `WatchdogShmRegion`.
//!
//! Zero `pub unsafe fn` items cross this crate boundary; all callers interact
//! with safe RAII `ShmKillLatch` handles backed by `Acquire`/`Release` atomics.

use core::mem::{align_of, offset_of, size_of};
use core::ptr::NonNull;
use core::sync::atomic::{AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::ffi::CString;

use thiserror::Error;

/// Magic constant `"TFKILLV1"` frozen in approval gates/Kill Switch Sub-Spec §4.1.
pub const SHM_MAGIC: u64 = 0x5446_4B49_4C4C_5631;

/// Shared-memory binary layout version.
pub const SHM_ABI_VERSION: u32 = 1;

/// Exact total shared-memory byte size (`3 × 128 B` Apple Silicon cache lines).
pub const SHM_SIZE_BYTES: usize = 384;

/// Fast-path clear mask covering all latch bits except `latch_epoch` (`48..=63`).
pub const FAST_CLEAR_MASK: u64 = 0x0000_FFFF_FFFF_FFFF;

/// Bit 47 set by `tf-watchdog` on heartbeat stall or `ESRCH`.
pub const BIT_WATCHDOG_TRIPPED: u64 = 1u64 << 47;

/// Bit 45 set on global trip to suspend AutoFactory.
pub const BIT_AUTONOMY_HALTED: u64 = 1u64 << 45;

/// Clean shutdown sentinel written by `trading-engine` post-close.
pub const ENGINE_STATE_SHUTDOWN_CLEAN: u32 = 3;

/// Cache Line 0 (`0..128`): Primary monotonic kill latch block.
#[repr(C, align(128))]
pub struct KillLatchBlock {
    /// `0..8`: `SHM_MAGIC`.
    pub magic: u64,
    /// `8..12`: `SHM_ABI_VERSION`.
    pub abi_version: u32,
    /// `12..16`: Engine OS PID probed via `kill(pid, 0)`.
    pub engine_pid: AtomicU32,
    /// `16..24`: Primary 64-bit kill bitmap.
    pub kill_bitmap: AtomicU64,
    /// `24..88`: 256 strategy slots × 2 bits.
    pub strategy_modes: [AtomicU64; 8],
    /// `88..128`: Explicit zero padding to `128 B`.
    pub _pad0: [u8; 40],
}

/// Cache Line 1 (`128..256`): Written strictly by `trading-engine`.
#[repr(C, align(128))]
pub struct EngineHeartbeatBlock {
    /// `128..136`: Monotonic kernel heartbeat sequence counter.
    pub heartbeat_seq: AtomicU64,
    /// `136..144`: `CLOCK_MONOTONIC` nanoseconds of last heartbeat.
    pub last_ts_ns: AtomicI64,
    /// `144..148`: Live working order count.
    pub open_working_orders: AtomicU32,
    /// `148..152`: Live short option leg count.
    pub open_short_option_legs: AtomicU32,
    /// `152..156`: `0=Booting, 1=Running, 2=Draining, 3=CleanShutdown`.
    pub engine_state: AtomicU32,
    /// `156..160`: Configured watchdog timeout in milliseconds (`3_000` default).
    pub watchdog_timeout_ms: AtomicU32,
    /// `160..256`: Explicit zero padding to `128 B`.
    pub _pad1: [u8; 96],
}

/// Cache Line 2 (`256..384`): Written strictly by `tf-watchdog`.
#[repr(C, align(128))]
pub struct WatchdogStatusBlock {
    /// `256..260`: Watchdog OS PID.
    pub watchdog_pid: AtomicU32,
    /// `260..264`: `0=Watching, 1=TrippedCancelling, 2=Confirmed, 3=PartialFail`.
    pub watchdog_action_state: AtomicU32,
    /// `264..272`: Monotonic watchdog liveness sequence counter.
    pub watchdog_heartbeat_seq: AtomicU64,
    /// `272..280`: `CLOCK_MONOTONIC` nanoseconds of last watchdog poll.
    pub watchdog_last_ts_ns: AtomicI64,
    /// `280..384`: Explicit zero padding to `128 B`.
    pub _pad2: [u8; 104],
}

/// Full 3-cache-line `384 B` POSIX shared-memory region (`/tf_kill_watchdog_v1`).
#[repr(C, align(128))]
pub struct WatchdogShmRegion {
    /// Cache Line 0 (`0..128`).
    pub latch: KillLatchBlock,
    /// Cache Line 1 (`128..256`).
    pub engine: EngineHeartbeatBlock,
    /// Cache Line 2 (`256..384`).
    pub watchdog: WatchdogStatusBlock,
}

const _: () = {
    assert!(size_of::<KillLatchBlock>() == 128);
    assert!(align_of::<KillLatchBlock>() == 128);
    assert!(size_of::<EngineHeartbeatBlock>() == 128);
    assert!(align_of::<EngineHeartbeatBlock>() == 128);
    assert!(size_of::<WatchdogStatusBlock>() == 128);
    assert!(align_of::<WatchdogStatusBlock>() == 128);
    assert!(size_of::<WatchdogShmRegion>() == 384);
    assert!(align_of::<WatchdogShmRegion>() == 128);
    assert!(offset_of!(WatchdogShmRegion, latch) == 0);
    assert!(offset_of!(WatchdogShmRegion, engine) == 128);
    assert!(offset_of!(WatchdogShmRegion, watchdog) == 256);
    assert!(offset_of!(KillLatchBlock, kill_bitmap) == 16);
    assert!(offset_of!(EngineHeartbeatBlock, heartbeat_seq) == 0);
    assert!(offset_of!(WatchdogStatusBlock, watchdog_pid) == 0);
};

/// Errors returned by POSIX shared-memory initialization or validation.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ShmError {
    /// SHM name must start with `/`, contain no NUL, and fit macOS `PSHMNAMLEN` (`<= 30` bytes).
    #[error("invalid shm name: {0}")]
    InvalidName(String),
    /// `shm_open` failed with errno.
    #[error("shm_open failed with errno {0}")]
    OpenFailed(i32),
    /// `ftruncate` failed with errno.
    #[error("ftruncate failed with errno {0}")]
    TruncateFailed(i32),
    /// `mmap` failed with errno.
    #[error("mmap failed with errno {0}")]
    MmapFailed(i32),
    /// Existing region failed `SHM_MAGIC` validation.
    #[error("shm magic mismatch: expected {expected:#x}, got {got:#x}")]
    MagicMismatch {
        /// Expected magic value.
        expected: u64,
        /// Observed magic value.
        got: u64,
    },
    /// Existing region failed `SHM_ABI_VERSION` validation.
    #[error("shm abi_version mismatch: expected {expected}, got {got}")]
    AbiMismatch {
        /// Expected ABI version.
        expected: u32,
        /// Observed ABI version.
        got: u32,
    },
}

/// Safe RAII handle owning a `MAP_SHARED` mapping over `WatchdogShmRegion`.
pub struct ShmKillLatch {
    ptr: NonNull<WatchdogShmRegion>,
    name: CString,
    unlink_on_drop: bool,
    mlocked: bool,
}

// SAFETY: WatchdogShmRegion consists exclusively of lock-free atomics and immutable header ints.
unsafe impl Send for ShmKillLatch {}
// SAFETY: Shared references perform solely Acquire/Release/AcqRel atomic operations.
unsafe impl Sync for ShmKillLatch {}

fn last_errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(-1)
}

fn validate_name(name: &str) -> Result<CString, ShmError> {
    if !name.starts_with('/') || name.len() < 2 || name.len() > 30 || name.contains('\0') {
        return Err(ShmError::InvalidName(name.to_owned()));
    }
    CString::new(name).map_err(|_| ShmError::InvalidName(name.to_owned()))
}

impl ShmKillLatch {
    /// Create and initialize a new `384 B` (`0600`) shared-memory watchdog region.
    pub fn create_new(name: &str, unlink_on_drop: bool) -> Result<Self, ShmError> {
        let cname = validate_name(name)?;
        // SAFETY: cname is a valid NUL-terminated POSIX shm name; mode 0o600 restricts to owner UID.
        let fd = unsafe {
            libc::shm_open(
                cname.as_ptr(),
                libc::O_CREAT | libc::O_RDWR | libc::O_TRUNC,
                0o600 as libc::c_uint,
            )
        };
        if fd < 0 {
            return Err(ShmError::OpenFailed(last_errno()));
        }

        // Enforce strict owner-only 0o600 permissions regardless of process umask.
        // SAFETY: fd is a freshly created shm descriptor owned exclusively here.
        let _ = unsafe { libc::fchmod(fd, 0o600) };

        // SAFETY: fd is a freshly opened shm descriptor; size matches exact layout constant.
        let trunc_rc = unsafe { libc::ftruncate(fd, SHM_SIZE_BYTES as libc::off_t) };
        if trunc_rc != 0 {
            let err = last_errno();
            // SAFETY: fd is valid and exclusively owned here.
            unsafe {
                libc::close(fd);
            }
            return Err(ShmError::TruncateFailed(err));
        }

        let ptr = map_fd(fd)?;
        // Zero-initialize all 384 bytes before writing magic/ABI header.
        // SAFETY: ptr is valid, writable, uniquely initialized, and exactly SHM_SIZE_BYTES long.
        unsafe {
            core::ptr::write_bytes(ptr.as_ptr().cast::<u8>(), 0, SHM_SIZE_BYTES);
            let region = ptr.as_ptr();
            (*region).latch.abi_version = SHM_ABI_VERSION;
            (*region)
                .engine
                .watchdog_timeout_ms
                .store(3_000, Ordering::Release);
            (*region).latch.magic = SHM_MAGIC;
        }

        // SAFETY: ptr is page-aligned from mmap and covers SHM_SIZE_BYTES; unlocked fallback allowed.
        let mlocked =
            unsafe { libc::mlock(ptr.as_ptr().cast::<libc::c_void>(), SHM_SIZE_BYTES) } == 0;
        Ok(Self {
            ptr,
            name: cname,
            unlink_on_drop,
            mlocked,
        })
    }

    /// Attach to an existing `384 B` shared-memory watchdog region and validate header invariants.
    pub fn open_existing(name: &str) -> Result<Self, ShmError> {
        let cname = validate_name(name)?;
        // SAFETY: cname is a valid NUL-terminated POSIX shm name.
        let fd = unsafe { libc::shm_open(cname.as_ptr(), libc::O_RDWR, 0) };
        if fd < 0 {
            return Err(ShmError::OpenFailed(last_errno()));
        }
        let ptr = map_fd(fd)?;
        // SAFETY: ptr maps SHM_SIZE_BYTES of initialized WatchdogShmRegion memory.
        let (magic, abi) = unsafe {
            let r = ptr.as_ref();
            (r.latch.magic, r.latch.abi_version)
        };
        if magic != SHM_MAGIC {
            unmap_region(ptr);
            return Err(ShmError::MagicMismatch {
                expected: SHM_MAGIC,
                got: magic,
            });
        }
        if abi != SHM_ABI_VERSION {
            unmap_region(ptr);
            return Err(ShmError::AbiMismatch {
                expected: SHM_ABI_VERSION,
                got: abi,
            });
        }
        // SAFETY: ptr covers SHM_SIZE_BYTES; graceful unlocked fallback if RLIMIT_MEMLOCK denies pin.
        let mlocked =
            unsafe { libc::mlock(ptr.as_ptr().cast::<libc::c_void>(), SHM_SIZE_BYTES) } == 0;
        Ok(Self {
            ptr,
            name: cname,
            unlink_on_drop: false,
            mlocked,
        })
    }

    /// Returns `true` if `mlock` succeeded for this mapping.
    #[must_use]
    pub const fn is_mlocked(&self) -> bool {
        self.mlocked
    }

    /// Borrow the mapped shared-memory region.
    #[must_use]
    pub fn region(&self) -> &WatchdogShmRegion {
        // SAFETY: self exclusively owns a valid mapped SHM_SIZE_BYTES region for its entire lifetime.
        unsafe { self.ptr.as_ref() }
    }

    /// Hot-path `Acquire` read of the 64-bit `kill_bitmap` word.
    #[inline]
    #[must_use]
    pub fn read_bitmap(&self) -> u64 {
        self.region().latch.kill_bitmap.load(Ordering::Acquire)
    }

    /// Atomically OR bits into `kill_bitmap` and bump `latch_epoch` (`48..=63`).
    #[inline]
    pub fn trip_bits(&self, bits: u64) -> u64 {
        let latch = &self.region().latch.kill_bitmap;
        let mut current = latch.load(Ordering::Acquire);
        loop {
            let next_epoch = ((current >> 48).wrapping_add(1)) & 0xFFFF;
            let next = ((current | bits) & FAST_CLEAR_MASK) | (next_epoch << 48);
            match latch.compare_exchange_weak(current, next, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => return next,
                Err(observed) => current = observed,
            }
        }
    }

    /// Atomically clear bits specified by `clear_mask` from `kill_bitmap` and bump `latch_epoch`.
    #[inline]
    pub fn clear_bits(&self, clear_mask: u64) -> u64 {
        let latch = &self.region().latch.kill_bitmap;
        let mut current = latch.load(Ordering::Acquire);
        loop {
            let next_epoch = ((current >> 48).wrapping_add(1)) & 0xFFFF;
            let next = ((current & !clear_mask) & FAST_CLEAR_MASK) | (next_epoch << 48);
            match latch.compare_exchange_weak(current, next, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => return next,
                Err(observed) => current = observed,
            }
        }
    }

    /// Atomically clear all global/broker/segment/strategy latch bits (re-arm) and bump `latch_epoch`.
    #[inline]
    pub fn reset_all(&self) -> u64 {
        let r = self.region();
        for slot in &r.latch.strategy_modes {
            slot.store(0, Ordering::Release);
        }
        self.clear_bits(FAST_CLEAR_MASK)
    }

    /// Return POSIX `fstat` permission mode bits (`0o777`) for an existing shm object name, if inspectable.
    #[must_use]
    #[allow(clippy::unnecessary_cast, clippy::useless_conversion)]
    pub fn inspect_mode_bits(name: &str) -> Option<u32> {
        let cname = validate_name(name).ok()?;
        // SAFETY: cname is a validated NUL-terminated POSIX shm name.
        let fd = unsafe { libc::shm_open(cname.as_ptr(), libc::O_RDONLY, 0) };
        if fd < 0 {
            return None;
        }
        let mut st: libc::stat =
            // SAFETY: libc::stat is a C POD struct valid when zero-initialized.
            unsafe { core::mem::zeroed() };
        // SAFETY: fd is open and &mut st is valid writable stack memory.
        let rc = unsafe { libc::fstat(fd, &mut st) };
        // SAFETY: fd was opened above and is closed unconditionally.
        unsafe {
            libc::close(fd);
        }
        if rc == 0 {
            Some((st.st_mode as u32) & 0o777)
        } else {
            None
        }
    }

    /// Record engine PID and update monotonic heartbeat sequence and timestamp.
    #[inline]
    pub fn write_engine_heartbeat(&self, pid: u32, seq: u64, mono_ns: i64) {
        let r = self.region();
        r.latch.engine_pid.store(pid, Ordering::Release);
        r.engine.last_ts_ns.store(mono_ns, Ordering::Release);
        r.engine.heartbeat_seq.store(seq, Ordering::Release);
    }

    /// Read current `(engine_pid, heartbeat_seq, last_ts_ns, engine_state)`.
    #[inline]
    #[must_use]
    pub fn read_engine_heartbeat(&self) -> (u32, u64, i64, u32) {
        let r = self.region();
        (
            r.latch.engine_pid.load(Ordering::Acquire),
            r.engine.heartbeat_seq.load(Ordering::Acquire),
            r.engine.last_ts_ns.load(Ordering::Acquire),
            r.engine.engine_state.load(Ordering::Acquire),
        )
    }
}

impl Drop for ShmKillLatch {
    fn drop(&mut self) {
        unmap_region(self.ptr);
        if self.unlink_on_drop {
            // SAFETY: self.name is a valid NUL-terminated CString owned by this instance.
            unsafe {
                libc::shm_unlink(self.name.as_ptr());
            }
        }
    }
}

fn map_fd(fd: libc::c_int) -> Result<NonNull<WatchdogShmRegion>, ShmError> {
    // SAFETY: fd is an open shm fd of size SHM_SIZE_BYTES; MAP_SHARED enables cross-process IPC.
    let raw = unsafe {
        libc::mmap(
            core::ptr::null_mut(),
            SHM_SIZE_BYTES,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            fd,
            0,
        )
    };
    let mmap_err = if raw == libc::MAP_FAILED {
        Some(last_errno())
    } else {
        None
    };
    // SAFETY: POSIX allows closing fd immediately after mmap succeeds or fails.
    unsafe {
        libc::close(fd);
    }
    if let Some(err) = mmap_err {
        return Err(ShmError::MmapFailed(err));
    }
    NonNull::new(raw.cast::<WatchdogShmRegion>()).ok_or(ShmError::MmapFailed(-1))
}

fn unmap_region(ptr: NonNull<WatchdogShmRegion>) {
    // SAFETY: ptr was returned by mmap with exact length SHM_SIZE_BYTES.
    unsafe {
        libc::munmap(ptr.as_ptr().cast::<libc::c_void>(), SHM_SIZE_BYTES);
    }
}

/// Probe whether `pid` is still alive (`true`) or missing (`ESRCH` -> `false`).
#[must_use]
pub fn process_is_alive(pid: u32) -> bool {
    let Ok(cpid) = i32::try_from(pid) else {
        return false;
    };
    if cpid <= 0 {
        return false;
    }
    // SAFETY: signal 0 performs existence check without delivering a signal.
    let rc = unsafe { libc::kill(cpid, 0) };
    if rc == 0 {
        return true;
    }
    last_errno() != libc::ESRCH
}

/// Return current monotonic clock timestamp in nanoseconds (`CLOCK_MONOTONIC`).
#[must_use]
pub fn monotonic_now_ns() -> i64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: ts points to valid writable stack memory.
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    if rc != 0 {
        return 0;
    }
    ts.tv_sec
        .saturating_mul(1_000_000_000)
        .saturating_add(ts.tv_nsec)
}

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-shm"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shm_layout_constants_exact() {
        assert_eq!(crate_name(), "tf-shm");
        assert_eq!(size_of::<WatchdogShmRegion>(), 384);
        assert_eq!(align_of::<WatchdogShmRegion>(), 128);
        assert_eq!(size_of::<KillLatchBlock>(), 128);
        assert_eq!(SHM_MAGIC, 0x5446_4B49_4C4C_5631);
    }
}
