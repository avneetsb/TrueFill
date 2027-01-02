//! Single-host `host_session_locks` startup fencing & epoch verification (`RACE-19`, `tf-p1-f11-t4`).
//!
//! Prevents an accidental second host from connecting live broker sockets or dispatching orders
//! simultaneously. Fails closed into [`HostSessionMode::StandbyLocked`] whenever PostgreSQL is
//! unreachable, `holder_host_id` mismatches, `lock_epoch` is stale, or the lock expired — emitting
//! Alerting `P0` `HOST_SESSION_LOCK_CONFLICT`.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Singleton primary key (`CHECK (lock_id = 1)`) in `m0021` `host_session_locks`.
pub const HOST_SESSION_LOCK_ID: i16 = 1;
/// Default lock lease TTL (`60 s`, renewed every `20 s`).
pub const DEFAULT_HOST_LOCK_TTL_SECS: i64 = 60;
/// Alert code emitted on any split-brain / stale-epoch host conflict.
pub const ALERT_CODE_HOST_SESSION_LOCK_CONFLICT: &str = "HOST_SESSION_LOCK_CONFLICT";

/// Active host execution eligibility decided by [`HostSessionLockManager`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HostSessionMode {
    /// This host holds the valid singleton lock epoch and may open live broker sockets / trade.
    ActivePrimary,
    /// Fail-closed standby: zero outbound broker sockets or order dispatches permitted.
    StandbyLocked,
}

/// Persisted singleton row mirroring `m0021` `host_session_locks`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostSessionLockRow {
    /// Always `1`.
    pub lock_id: i16,
    /// Host identifier currently owning the live trading lock.
    pub holder_host_id: String,
    /// Strictly monotonic fencing epoch incremented on every host takeover/import.
    pub lock_epoch: i64,
    /// Unique lease UUID bound to this acquisition.
    pub lock_token: Uuid,
    /// Acquisition timestamp.
    pub acquired_at: DateTime<Utc>,
    /// Lease expiry timestamp.
    pub expires_at: DateTime<Utc>,
    /// Optional fencing timestamp if forcibly superseded.
    pub fenced_at: Option<DateTime<Utc>>,
}

/// Errors emitted by [`HostSessionLockManager`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum HostLockError {
    /// Another host owns an unexpired lock or presented epoch is stale -> `STANDBY_LOCKED`.
    #[error("HOST_SESSION_LOCK_CONFLICT: {0}")]
    Conflict(String),
    /// PostgreSQL unreachable -> fail-closed `STANDBY_LOCKED`.
    #[error("HOST_SESSION_LOCK_CONFLICT (fail-closed db unreachable): {0}")]
    DatabaseUnavailable(String),
}

/// Storage port for singleton `host_session_locks` (`SELECT ... FOR UPDATE` in Postgres).
pub trait HostLockStore: Send + Sync {
    /// Read current singleton lock row (`lock_id = 1`). Returning `Err` triggers fail-closed standby.
    fn load_lock(&self) -> Result<Option<HostSessionLockRow>, HostLockError>;
    /// Atomically persist updated singleton lock row.
    fn save_lock(&self, row: HostSessionLockRow) -> Result<(), HostLockError>;
}

/// Verdict emitted by pre-flight and periodic epoch verification in broker gateway/kernel/kill switch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostLockVerification {
    /// Resulting mode (`ActivePrimary` or fail-closed `StandbyLocked`).
    pub mode: HostSessionMode,
    /// Current verified monotonic `lock_epoch` (`0` if unavailable).
    pub verified_epoch: i64,
    /// Whether live outbound broker calls are permitted (`true` ONLY when `ActivePrimary`).
    pub allow_live_broker_io: bool,
    /// Optional `P0` alert code (`Some("HOST_SESSION_LOCK_CONFLICT")` on conflict/outage).
    pub p0_alert_code: Option<&'static str>,
}

/// Single-host lock manager shared across `market-ingestor` (broker gateway), `trading-engine` (kernel), and
/// `tf-watchdog`.
pub struct HostSessionLockManager<S: HostLockStore> {
    store: S,
    host_id: String,
    ttl_secs: i64,
}

impl<S: HostLockStore> HostSessionLockManager<S> {
    /// Create a manager bound to `host_id` and `store`.
    #[must_use]
    pub fn new(store: S, host_id: impl Into<String>) -> Self {
        Self {
            store,
            host_id: host_id.into(),
            ttl_secs: DEFAULT_HOST_LOCK_TTL_SECS,
        }
    }

    /// Borrow underlying store.
    #[must_use]
    pub const fn store(&self) -> &S {
        &self.store
    }

    /// Claim or renew the singleton lock for `self.host_id`.
    ///
    /// Fails closed into `StandbyLocked` with `HOST_SESSION_LOCK_CONFLICT` if another host holds an
    /// active unexpired lock or if the DB is unreachable.
    pub fn try_acquire_or_renew(&self, now: DateTime<Utc>) -> HostLockVerification {
        let current = match self.store.load_lock() {
            Ok(row) => row,
            Err(_) => {
                return HostLockVerification {
                    mode: HostSessionMode::StandbyLocked,
                    verified_epoch: 0,
                    allow_live_broker_io: false,
                    p0_alert_code: Some(ALERT_CODE_HOST_SESSION_LOCK_CONFLICT),
                };
            }
        };

        let next_epoch = match current {
            None => 1,
            Some(ref row) if row.holder_host_id == self.host_id && row.fenced_at.is_none() => {
                row.lock_epoch
            }
            Some(ref row) if row.expires_at <= now => row.lock_epoch.saturating_add(1),
            Some(ref row) => {
                return HostLockVerification {
                    mode: HostSessionMode::StandbyLocked,
                    verified_epoch: row.lock_epoch,
                    allow_live_broker_io: false,
                    p0_alert_code: Some(ALERT_CODE_HOST_SESSION_LOCK_CONFLICT),
                };
            }
        };

        let row = HostSessionLockRow {
            lock_id: HOST_SESSION_LOCK_ID,
            holder_host_id: self.host_id.clone(),
            lock_epoch: next_epoch,
            lock_token: Uuid::now_v7(),
            acquired_at: now,
            expires_at: now + Duration::seconds(self.ttl_secs),
            fenced_at: None,
        };
        if self.store.save_lock(row).is_err() {
            return HostLockVerification {
                mode: HostSessionMode::StandbyLocked,
                verified_epoch: 0,
                allow_live_broker_io: false,
                p0_alert_code: Some(ALERT_CODE_HOST_SESSION_LOCK_CONFLICT),
            };
        }

        HostLockVerification {
            mode: HostSessionMode::ActivePrimary,
            verified_epoch: next_epoch,
            allow_live_broker_io: true,
            p0_alert_code: None,
        }
    }

    /// Periodic epoch verification rejecting stale epochs, foreign owners, expired leases, or DB
    /// partitions strictly into `StandbyLocked` (`0` outbound broker calls).
    pub fn verify_active_epoch(
        &self,
        expected_epoch: i64,
        now: DateTime<Utc>,
    ) -> HostLockVerification {
        let Ok(Some(row)) = self.store.load_lock() else {
            return HostLockVerification {
                mode: HostSessionMode::StandbyLocked,
                verified_epoch: 0,
                allow_live_broker_io: false,
                p0_alert_code: Some(ALERT_CODE_HOST_SESSION_LOCK_CONFLICT),
            };
        };

        let valid = row.lock_id == HOST_SESSION_LOCK_ID
            && row.holder_host_id == self.host_id
            && row.lock_epoch == expected_epoch
            && row.fenced_at.is_none()
            && row.expires_at > now;

        if valid {
            HostLockVerification {
                mode: HostSessionMode::ActivePrimary,
                verified_epoch: row.lock_epoch,
                allow_live_broker_io: true,
                p0_alert_code: None,
            }
        } else {
            HostLockVerification {
                mode: HostSessionMode::StandbyLocked,
                verified_epoch: row.lock_epoch,
                allow_live_broker_io: false,
                p0_alert_code: Some(ALERT_CODE_HOST_SESSION_LOCK_CONFLICT),
            }
        }
    }

    /// Force-bump `lock_epoch += 1` binding a newly imported host (used by `tf-cli portable import`
    /// Step 5 `CLAIM_LOCK` so the old host is immediately fenced).
    pub fn claim_imported_host_epoch(&self, now: DateTime<Utc>) -> Result<i64, HostLockError> {
        let prev_epoch = self.store.load_lock()?.map_or(0, |r| r.lock_epoch);
        let new_epoch = prev_epoch.saturating_add(1);
        self.store.save_lock(HostSessionLockRow {
            lock_id: HOST_SESSION_LOCK_ID,
            holder_host_id: self.host_id.clone(),
            lock_epoch: new_epoch,
            lock_token: Uuid::now_v7(),
            acquired_at: now,
            expires_at: now + Duration::seconds(self.ttl_secs),
            fenced_at: None,
        })?;
        Ok(new_epoch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct InMemoryLockStore {
        row: Arc<Mutex<Option<HostSessionLockRow>>>,
        unreachable: Arc<Mutex<bool>>,
    }

    impl HostLockStore for InMemoryLockStore {
        fn load_lock(&self) -> Result<Option<HostSessionLockRow>, HostLockError> {
            if *self.unreachable.lock().expect("lock") {
                return Err(HostLockError::DatabaseUnavailable(
                    "simulated postgres partition".into(),
                ));
            }
            Ok(self.row.lock().expect("lock").clone())
        }

        fn save_lock(&self, row: HostSessionLockRow) -> Result<(), HostLockError> {
            if *self.unreachable.lock().expect("lock") {
                return Err(HostLockError::DatabaseUnavailable(
                    "simulated postgres partition".into(),
                ));
            }
            *self.row.lock().expect("lock") = Some(row);
            Ok(())
        }
    }

    #[test]
    fn race19_stale_epoch_second_host_and_db_outage_fail_closed_to_standby_locked() {
        let store = InMemoryLockStore::default();
        let now = Utc::now();

        let host_a = HostSessionLockManager::new(store.clone(), "mac-studio-primary");
        let host_b = HostSessionLockManager::new(store.clone(), "macbook-accidental-clone");

        // 1. Host A acquires epoch 1 cleanly.
        let v_a = host_a.try_acquire_or_renew(now);
        assert_eq!(v_a.mode, HostSessionMode::ActivePrimary);
        assert_eq!(v_a.verified_epoch, 1);
        assert!(v_a.allow_live_broker_io);
        assert_eq!(v_a.p0_alert_code, None);

        // 2. Accidental second Host B is rejected into STANDBY_LOCKED with 0 outbound broker IO + P0 alert!
        let v_b = host_b.try_acquire_or_renew(now + Duration::seconds(5));
        assert_eq!(v_b.mode, HostSessionMode::StandbyLocked);
        assert!(!v_b.allow_live_broker_io);
        assert_eq!(
            v_b.p0_alert_code,
            Some(ALERT_CODE_HOST_SESSION_LOCK_CONFLICT)
        );

        // 3. Portable import claims epoch 2 on Host B -> Host A presenting stale epoch 1 is fenced!
        let new_epoch = host_b
            .claim_imported_host_epoch(now + Duration::seconds(10))
            .expect("claim epoch 2");
        assert_eq!(new_epoch, 2);
        let stale_check = host_a.verify_active_epoch(1, now + Duration::seconds(11));
        assert_eq!(stale_check.mode, HostSessionMode::StandbyLocked);
        assert!(!stale_check.allow_live_broker_io);
        assert_eq!(
            stale_check.p0_alert_code,
            Some(ALERT_CODE_HOST_SESSION_LOCK_CONFLICT)
        );

        // 4. DB unreachable fails closed into STANDBY_LOCKED (never guesses ownership!).
        *store.unreachable.lock().expect("lock") = true;
        let outage = host_b.verify_active_epoch(2, now + Duration::seconds(12));
        assert_eq!(outage.mode, HostSessionMode::StandbyLocked);
        assert!(!outage.allow_live_broker_io);
        assert_eq!(
            outage.p0_alert_code,
            Some(ALERT_CODE_HOST_SESSION_LOCK_CONFLICT)
        );
    }
}
