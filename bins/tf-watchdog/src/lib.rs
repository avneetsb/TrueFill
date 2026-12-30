#![forbid(unsafe_code)]
//! Standalone minimal C19 dead-man's watchdog & out-of-band kill HTTP server (`tf-p2-f5-t5`).
//!
//! Enforces:
//! - `#![forbid(unsafe_code)]` (all POSIX SHM FFI quarantined in `tf-shm`)
//! - `DB_POOL_MAX_CONNECTIONS <= 2` (`MAX_WATCHDOG_DB_CONNECTIONS = 2`)
//! - Strict loopback (`127.0.0.0/8`, `::1`) or Tailnet (`100.64.0.0/10`) bind address validation
//! - `250 ms` `CLOCK_MONOTONIC` heartbeat polling with `ENGINE_STATE_SHUTDOWN_CLEAN = 3` guard
//! - Constant-time bearer-token authenticated `POST /oob-kill/trip`, `GET /oob-kill/status`,
//!   and `OPTIONS /oob-kill/health`.

/// Out-of-band HTTP server (`127.0.0.1:9199/oob-kill/{trip,status,health}`) and heartbeat supervisor.
pub mod oob_server;
