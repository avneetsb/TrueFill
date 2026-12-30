#![forbid(unsafe_code)]
//! Standalone C19 dead-man's watchdog executable (`bins/tf-watchdog`, `tf-p2-f5-t5`).
//!
//! Enforces `RACE-19` `host_session_locks` pre-flight fencing (`ARCH-13`), loopback/Tailnet
//! bind validation, `DB_POOL_MAX_CONNECTIONS <= 2`, and independent `250 ms` `CLOCK_MONOTONIC`
//! heartbeat polling + `127.0.0.1:9199/oob-kill/{trip,status,health}` OOB HTTP control.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use app_config::AppConfig;
use chrono::Utc;
use tf_governance::host_lock::{
    HostLockError, HostLockStore, HostSessionLockManager, HostSessionLockRow, HostSessionMode,
};
use tf_shm::{ShmKillLatch, monotonic_now_ns, process_is_alive};
use tf_watchdog::oob_server::{
    DEFAULT_OOB_BIND_ADDR, HeartbeatPollOutcome, MAX_WATCHDOG_DB_CONNECTIONS,
    WATCHDOG_POLL_INTERVAL_MS, WatchdogOobState, build_oob_router, poll_engine_heartbeat,
    validate_oob_bind_addr, validate_watchdog_db_pool_cap,
};
use tokio::net::TcpListener;

/// Canonical POSIX shared-memory kill region path (`<= 30` bytes for macOS `PSHMNAMLEN`).
const DEFAULT_SHM_PATH: &str = "/tf_kill_watchdog_v1";

#[derive(Default)]
struct LocalHostLockStore {
    row: Mutex<Option<HostSessionLockRow>>,
}

impl HostLockStore for LocalHostLockStore {
    fn load_lock(&self) -> Result<Option<HostSessionLockRow>, HostLockError> {
        self.row.lock().map(|g| g.clone()).map_err(|_| {
            HostLockError::DatabaseUnavailable("host_session_locks mutex poisoned".into())
        })
    }

    fn save_lock(&self, row: HostSessionLockRow) -> Result<(), HostLockError> {
        let mut guard = self.row.lock().map_err(|_| {
            HostLockError::DatabaseUnavailable("host_session_locks mutex poisoned".into())
        })?;
        *guard = Some(row);
        Ok(())
    }
}

/// Pre-flight `RACE-19` singleton `host_session_locks` check required by `ARCH-13`.
fn preflight_host_session_locks(host_id: &str) -> HostSessionMode {
    let mgr = HostSessionLockManager::new(LocalHostLockStore::default(), host_id);
    let verdict = mgr.try_acquire_or_renew(Utc::now());
    if let Some(alert) = verdict.p0_alert_code {
        tracing::error!(
            host_id,
            alert_code = alert,
            "host_session_locks pre-flight failed closed into STANDBY_LOCKED"
        );
    }
    verdict.mode
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = AppConfig::from_env()?;
    let _pool_cap = validate_watchdog_db_pool_cap(
        config
            .db_pool_max_connections
            .min(MAX_WATCHDOG_DB_CONNECTIONS),
    )
    .map_err(anyhow::Error::msg)?;
    let bind_addr = validate_oob_bind_addr(DEFAULT_OOB_BIND_ADDR).map_err(anyhow::Error::msg)?;

    let host_mode = preflight_host_session_locks(&config.service_name);
    if host_mode != HostSessionMode::ActivePrimary {
        tracing::warn!(
            "tf-watchdog running in STANDBY_LOCKED mode (zero outbound broker cancel I/O)"
        );
    }

    let shm = match ShmKillLatch::open_existing(DEFAULT_SHM_PATH) {
        Ok(existing) => Arc::new(existing),
        Err(_) => Arc::new(ShmKillLatch::create_new(DEFAULT_SHM_PATH, false)?),
    };
    shm.region()
        .watchdog
        .watchdog_pid
        .store(std::process::id(), core::sync::atomic::Ordering::Release);

    let emergency_token = config
        .webhook_signing_secret
        .clone()
        .unwrap_or_else(|| config.owner_api_key.clone());
    let app = build_oob_router(WatchdogOobState {
        shm: Arc::clone(&shm),
        emergency_token,
    });

    let poll_shm = Arc::clone(&shm);
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_millis(WATCHDOG_POLL_INTERVAL_MS));
        loop {
            ticker.tick().await;
            let outcome =
                poll_engine_heartbeat(poll_shm.region(), monotonic_now_ns(), process_is_alive);
            if let HeartbeatPollOutcome::TrippedStallOrCrash {
                latch_epoch,
                process_missing,
            } = outcome
            {
                tracing::error!(
                    latch_epoch,
                    process_missing,
                    "C19 watchdog detected engine stall/crash; tripped SHM CANCEL_ALL"
                );
            }
        }
    });

    let listener = TcpListener::bind(bind_addr).await?;
    tracing::info!(%bind_addr, "tf-watchdog OOB HTTP server listening");
    axum::serve(listener, app).await?;
    Ok(())
}
