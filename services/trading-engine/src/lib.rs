#![forbid(unsafe_code)]
//! `tf-trading-engine` library surface exposing 4× `128 B`-aligned SPSC rings, bounded `5_000 µs`
//! ML inference bridge, RFC 4330 SNTP clock-skew probe, and SHM clean-shutdown guard (`tf-p2-f4-t6`).

/// Pure-Rust RFC 4330 SNTP v4 clock-skew probe (`tf-p2-f12-t6`).
pub mod clock_probe;
/// `5_000 µs` bounded ML inference WAL event bridge (`tf-p2-f4-t6`).
pub mod ml_client;
/// 4× `128 B`-aligned `rtrb` SPSC ring buffers (`tf-p2-f4-t6`).
pub mod rings;

use core::sync::atomic::Ordering;
use tf_shm::{ENGINE_STATE_SHUTDOWN_CLEAN, ShmKillLatch};

/// Hard maximum PostgreSQL pool connections permitted for `tf-trading-engine` (`DB_POOL_MAX_CONNECTIONS=8`).
pub const MAX_TRADING_ENGINE_DB_CONNECTIONS: u32 = 8;

/// Clamp `db_pool_max_connections` to `<= 8` for the async shell pool (`tf-p2-f4-t6`).
#[must_use]
pub const fn clamp_engine_db_pool_max(configured: u32) -> u32 {
    if configured == 0 || configured > MAX_TRADING_ENGINE_DB_CONNECTIONS {
        MAX_TRADING_ENGINE_DB_CONNECTIONS
    } else {
        configured
    }
}

/// Write `ENGINE_STATE_SHUTDOWN_CLEAN = 3` into `WatchdogShmRegion` so `tf-watchdog` recognizes
/// intentional post-close shutdown instead of triggering false-positive crash flattening.
pub fn mark_clean_shutdown(shm: &ShmKillLatch) {
    shm.region()
        .engine
        .engine_state
        .store(ENGINE_STATE_SHUTDOWN_CLEAN, Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_db_pool_max_8_and_clean_shutdown_state_3() {
        assert_eq!(clamp_engine_db_pool_max(0), 8);
        assert_eq!(clamp_engine_db_pool_max(4), 4);
        assert_eq!(clamp_engine_db_pool_max(25), 8);

        let name = format!("/tfeng_{:x}", std::process::id());
        let shm = ShmKillLatch::create_new(&name, true).expect("create shm");
        shm.region().engine.engine_state.store(1, Ordering::Release);
        mark_clean_shutdown(&shm);
        let (_, _, _, state) = shm.read_engine_heartbeat();
        assert_eq!(state, ENGINE_STATE_SHUTDOWN_CLEAN);
    }
}
