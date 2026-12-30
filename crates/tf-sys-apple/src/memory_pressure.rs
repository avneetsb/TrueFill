//! RAII host memory-pressure watcher (`tf-p3-f1-t5`):
//! - macOS ARM64: wraps GCD `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE` updating a lock-free
//!   `Arc<AtomicU8>` (`0 = NORMAL`, `1 = WARN`, `2 = CRITICAL`) with zero allocations inside
//!   the dispatch callback and bounded cancel synchronization on `Drop`.
//! - Linux CI: reads `/proc/meminfo` (`MemAvailable / MemTotal`) and cgroup v2
//!   `memory.current / memory.max` into the identical `Arc<AtomicU8>` atomic state.

use core::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

use crate::AppleSysError;

/// Memory pressure level: normal headroom (`0`).
pub const PRESSURE_NORMAL: u8 = 0;
/// Memory pressure level: warning (`1` — halve compute tile sizes).
pub const PRESSURE_WARN: u8 = 1;
/// Memory pressure level: critical (`2` — drain GPU buffers & pause Lane 3).
pub const PRESSURE_CRITICAL: u8 = 2;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod gcd_impl {
    use core::ffi::c_void;
    use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use super::{PRESSURE_CRITICAL, PRESSURE_NORMAL, PRESSURE_WARN};
    use crate::AppleSysError;

    const DISPATCH_MEMORYPRESSURE_NORMAL: usize = 0x01;
    const DISPATCH_MEMORYPRESSURE_WARN: usize = 0x02;
    const DISPATCH_MEMORYPRESSURE_CRITICAL: usize = 0x04;
    const DISPATCH_QOS_UTILITY: isize = 0x11;

    unsafe extern "C" {
        static _dispatch_source_type_memorypressure: c_void;
        fn dispatch_get_global_queue(identifier: isize, flags: usize) -> *mut c_void;
        fn dispatch_source_create(
            source_type: *const c_void,
            handle: usize,
            mask: usize,
            queue: *mut c_void,
        ) -> *mut c_void;
        fn dispatch_set_context(object: *mut c_void, context: *mut c_void);
        fn dispatch_source_set_event_handler_f(
            source: *mut c_void,
            handler: extern "C" fn(*mut c_void),
        );
        fn dispatch_source_set_cancel_handler_f(
            source: *mut c_void,
            handler: extern "C" fn(*mut c_void),
        );
        fn dispatch_source_get_data(source: *mut c_void) -> usize;
        fn dispatch_resume(object: *mut c_void);
        fn dispatch_source_cancel(source: *mut c_void);
        fn dispatch_release(object: *mut c_void);
    }

    pub(super) struct GcdContext {
        pub(super) source: *mut c_void,
        pub(super) level: Arc<AtomicU8>,
        pub(super) cancelled: AtomicBool,
    }

    // SAFETY: `source` is an opaque thread-safe GCD dispatch object; all fields use atomics.
    unsafe impl Send for GcdContext {}
    // SAFETY: Shared access inside GCD callback only reads `source` and performs atomic stores.
    unsafe impl Sync for GcdContext {}

    extern "C" fn on_memory_pressure_event(ctx_ptr: *mut c_void) {
        if ctx_ptr.is_null() {
            return;
        }
        // SAFETY: `ctx_ptr` was installed via `Arc::into_raw` and remains valid until
        // `on_memory_pressure_cancel` runs AFTER all event handler invocations finish.
        let ctx = unsafe { &*(ctx_ptr.cast::<GcdContext>()) };
        // SAFETY: `ctx.source` is the live GCD memory-pressure dispatch source.
        let data = unsafe { dispatch_source_get_data(ctx.source) };
        let mapped = if (data & DISPATCH_MEMORYPRESSURE_CRITICAL) != 0 {
            PRESSURE_CRITICAL
        } else if (data & DISPATCH_MEMORYPRESSURE_WARN) != 0 {
            PRESSURE_WARN
        } else {
            PRESSURE_NORMAL
        };
        ctx.level.store(mapped, Ordering::Release);
    }

    extern "C" fn on_memory_pressure_cancel(ctx_ptr: *mut c_void) {
        if ctx_ptr.is_null() {
            return;
        }
        // SAFETY: Exactly one cancel callback executes per cancelled source; reconstructs the
        // leaked `Arc<GcdContext>`, marks cancelled, and releases the GCD reference cleanly.
        let ctx = unsafe { Arc::from_raw(ctx_ptr.cast::<GcdContext>()) };
        ctx.cancelled.store(true, Ordering::Release);
    }

    pub(super) struct GcdHandle {
        source: *mut c_void,
        ctx: Arc<GcdContext>,
    }

    // SAFETY: `GcdHandle` exclusively manages lifecycle of `source` and `Arc<GcdContext>`.
    unsafe impl Send for GcdHandle {}
    // SAFETY: No unsynchronized mutation occurs through `&GcdHandle`.
    unsafe impl Sync for GcdHandle {}

    impl GcdHandle {
        pub(super) fn start(level: Arc<AtomicU8>) -> Result<Self, AppleSysError> {
            let mask = DISPATCH_MEMORYPRESSURE_NORMAL
                | DISPATCH_MEMORYPRESSURE_WARN
                | DISPATCH_MEMORYPRESSURE_CRITICAL;
            // SAFETY: Global utility queue is always valid on macOS.
            let queue = unsafe { dispatch_get_global_queue(DISPATCH_QOS_UTILITY, 0) };
            // SAFETY: `&_dispatch_source_type_memorypressure` is a static macOS libSystem symbol.
            let source = unsafe {
                dispatch_source_create(
                    core::ptr::addr_of!(_dispatch_source_type_memorypressure),
                    0,
                    mask,
                    queue,
                )
            };
            if source.is_null() {
                return Err(AppleSysError::MemoryPressureInitFailed);
            }

            let ctx = Arc::new(GcdContext {
                source,
                level,
                cancelled: AtomicBool::new(false),
            });
            let raw_ctx = Arc::into_raw(Arc::clone(&ctx)) as *mut c_void;
            // SAFETY: `source` is suspended until `dispatch_resume`, so setting context and
            // C-function handlers before resume is strictly race-free.
            unsafe {
                dispatch_set_context(source, raw_ctx);
                dispatch_source_set_event_handler_f(source, on_memory_pressure_event);
                dispatch_source_set_cancel_handler_f(source, on_memory_pressure_cancel);
                dispatch_resume(source);
            }
            Ok(Self { source, ctx })
        }
    }

    impl Drop for GcdHandle {
        fn drop(&mut self) {
            // SAFETY: Cancels the GCD source so `on_memory_pressure_cancel` runs once and drops
            // its raw `Arc` reference; we wait briefly for cancellation before releasing `source`.
            unsafe {
                dispatch_source_cancel(self.source);
            }
            let deadline = Instant::now() + Duration::from_millis(250);
            while !self.ctx.cancelled.load(Ordering::Acquire) && Instant::now() < deadline {
                std::thread::yield_now();
            }
            // SAFETY: `self.source` was created by `dispatch_source_create` with retain count 1.
            unsafe {
                dispatch_release(self.source);
            }
        }
    }
}

/// Classify free memory ratio into `PRESSURE_NORMAL` (0), `PRESSURE_WARN` (1), or `PRESSURE_CRITICAL` (2).
#[must_use]
pub const fn classify_pressure_ratio(available_bytes: u64, total_bytes: u64) -> u8 {
    if total_bytes == 0 {
        return PRESSURE_NORMAL;
    }
    let avail_pct = (available_bytes.saturating_mul(100)) / total_bytes;
    if avail_pct <= 10 {
        PRESSURE_CRITICAL
    } else if avail_pct <= 22 {
        PRESSURE_WARN
    } else {
        PRESSURE_NORMAL
    }
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn sample_linux_pressure_level() -> u8 {
    // 1. Prefer cgroup v2 memory.current / memory.max when running inside containers.
    if let (Ok(cur_s), Ok(max_s)) = (
        std::fs::read_to_string("/sys/fs/cgroup/memory.current"),
        std::fs::read_to_string("/sys/fs/cgroup/memory.max"),
    ) && let (Ok(cur), Ok(max_b)) = (cur_s.trim().parse::<u64>(), max_s.trim().parse::<u64>())
        && max_b > 0
    {
        return classify_pressure_ratio(max_b.saturating_sub(cur), max_b);
    }

    // 2. Fallback to /proc/meminfo MemAvailable / MemTotal.
    if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
        let mut total_kb = 0_u64;
        let mut avail_kb = 0_u64;
        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                total_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
            }
        }
        if total_kb > 0 {
            return classify_pressure_ratio(avail_kb, total_kb);
        }
    }

    PRESSURE_NORMAL
}

/// Safe RAII watcher exposing lock-free host memory pressure (`0=NORMAL`, `1=WARN`, `2=CRITICAL`).
pub struct MemoryPressureWatcher {
    level: Arc<AtomicU8>,
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    _gcd: gcd_impl::GcdHandle,
}

impl MemoryPressureWatcher {
    /// Register the platform memory-pressure watcher (macOS GCD source or Linux cgroup/meminfo).
    pub fn start() -> Result<Self, AppleSysError> {
        let level = Arc::new(AtomicU8::new(PRESSURE_NORMAL));
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            let _gcd = gcd_impl::GcdHandle::start(Arc::clone(&level))?;
            Ok(Self { level, _gcd })
        }
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        {
            level.store(sample_linux_pressure_level(), Ordering::Release);
            Ok(Self { level })
        }
    }

    /// Lock-free `Acquire` load of the current host memory pressure (`0=NORMAL`, `1=WARN`, `2=CRITICAL`).
    #[inline]
    #[must_use]
    pub fn current_level(&self) -> u8 {
        self.level.load(Ordering::Acquire)
    }

    /// Refresh level synchronously on non-macOS hosts (no-op on macOS GCD callback-driven watcher).
    pub fn poll_refresh(&self) -> u8 {
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        {
            let sampled = sample_linux_pressure_level();
            self.level.store(sampled, Ordering::Release);
            sampled
        }
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            self.current_level()
        }
    }

    /// Shared atomic handle suitable for lock-free observation across compute threads.
    #[must_use]
    pub fn shared_level(&self) -> Arc<AtomicU8> {
        Arc::clone(&self.level)
    }

    /// Deterministically inject a simulated pressure level (`0..=2`) during unit/integration tests.
    pub fn inject_simulated_level(&self, level: u8) {
        self.level
            .store(level.min(PRESSURE_CRITICAL), Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_pressure_watcher_starts_tracks_levels_and_drops_cleanly() {
        let watcher = MemoryPressureWatcher::start().expect("start watcher");
        assert!(watcher.current_level() <= PRESSURE_CRITICAL);

        watcher.inject_simulated_level(PRESSURE_WARN);
        assert_eq!(watcher.current_level(), PRESSURE_WARN);

        watcher.inject_simulated_level(PRESSURE_CRITICAL);
        assert_eq!(watcher.current_level(), PRESSURE_CRITICAL);

        assert_eq!(classify_pressure_ratio(50, 100), PRESSURE_NORMAL);
        assert_eq!(classify_pressure_ratio(18, 100), PRESSURE_WARN);
        assert_eq!(classify_pressure_ratio(8, 100), PRESSURE_CRITICAL);

        drop(watcher);
    }
}
