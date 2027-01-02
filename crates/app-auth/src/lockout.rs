//! Progressive brute-force lockout governor (`tf-p5-f1-t06`):
//! - `5` consecutive failures -> `15 min` (`900 s`) lockout (`429 Too Many Requests` + `Retry-After`)
//! - `10` consecutive failures -> `1 h` (`3600 s`) lockout + `P0` alert hook
//! Backed by both Valkey counters (`auth:fail:ip:{ip}`) and durable account `locked_until` so a
//! Valkey restart can never bypass an active lockout.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use crate::pg_store::AuthPgRepository;
use app_cache::CacheStore;
use app_core::{AppError, AppResult};
use app_pools::DbPool;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// First progressive lockout threshold (`5` failures -> `900 s`).
pub const LOCKOUT_TIER1_ATTEMPTS: u32 = 5;
/// First progressive lockout duration (`15 min`).
pub const LOCKOUT_TIER1_SECS: i64 = 900;
/// Second progressive lockout threshold (`10` failures -> `3600 s` + Alerting `P0`).
pub const LOCKOUT_TIER2_ATTEMPTS: u32 = 10;
/// Second progressive lockout duration (`1 h`).
pub const LOCKOUT_TIER2_SECS: i64 = 3_600;

/// Result of checking or updating the brute-force lockout governor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LockoutDecision {
    /// Request may proceed.
    Allowed {
        /// Current recorded failure count (`< 5`).
        failed_attempts: u32,
    },
    /// Account/IP is locked (`HTTP 429` + `Retry-After`).
    Locked {
        /// Remaining seconds until unlock.
        retry_after_secs: u64,
        /// Total consecutive failed attempts.
        failed_attempts: u32,
    },
}

#[derive(Debug, Clone, Default)]
struct DurableAccountLockState {
    failed_attempts: u32,
    locked_until: Option<DateTime<Utc>>,
    per_ip_fails: HashMap<String, u32>,
}

/// Callback invoked on Alerting `P0` brute-force lockout alerts.
pub type LockoutAlertHook = Arc<dyn Fn(&str) + Send + Sync>;

/// Progressive brute-force lockout governor combining Valkey + durable account state.
#[derive(Clone)]
pub struct LockoutGovernor {
    cache: Option<Arc<dyn CacheStore>>,
    db: Option<AuthPgRepository>,
    operator_id: Arc<RwLock<Option<Uuid>>>,
    durable: Arc<RwLock<DurableAccountLockState>>,
    p0_alert_hook: Option<LockoutAlertHook>,
}

impl LockoutGovernor {
    /// Create a new lockout governor backed by optional Valkey cache + durable state.
    #[must_use]
    pub fn new(cache: Option<Arc<dyn CacheStore>>) -> Self {
        Self {
            cache,
            db: None,
            operator_id: Arc::new(RwLock::new(None)),
            durable: Arc::new(RwLock::new(DurableAccountLockState::default())),
            p0_alert_hook: None,
        }
    }

    /// Attach durable PostgreSQL persistence (`operator_accounts.failed_login_count`, `locked_until`).
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(AuthPgRepository::new(db));
        self
    }

    /// Bind the singleton `operator_id` and hydrate persisted lockout state from PostgreSQL.
    pub fn hydrate_account_state(
        &self,
        operator_id: Uuid,
        failed_login_count: u32,
        locked_until: Option<DateTime<Utc>>,
    ) {
        if let Ok(mut oid) = self.operator_id.write() {
            *oid = Some(operator_id);
        }
        if let Ok(mut guard) = self.durable.write() {
            guard.failed_attempts = failed_login_count;
            guard.locked_until = locked_until;
        }
    }

    /// Attach a `P0` alert callback fired when failures reach `>= 10`.
    #[must_use]
    pub fn with_p0_alert_hook(mut self, hook: LockoutAlertHook) -> Self {
        self.p0_alert_hook = Some(hook);
        self
    }

    /// Check whether a login/unlock/TOTP attempt from `ip` is currently locked (in-memory view).
    pub fn check(&self, ip: &str, now: DateTime<Utc>) -> AppResult<LockoutDecision> {
        let guard = self
            .durable
            .read()
            .map_err(|_| AppError::Internal("lockout state poisoned".to_string()))?;
        if let Some(until) = guard.locked_until
            && now < until
        {
            let secs = (until - now).num_seconds().max(1) as u64;
            return Ok(LockoutDecision::Locked {
                retry_after_secs: secs,
                failed_attempts: guard.failed_attempts,
            });
        }
        let ip_fails = guard.per_ip_fails.get(ip).copied().unwrap_or(0);
        Ok(LockoutDecision::Allowed {
            failed_attempts: guard.failed_attempts.max(ip_fails),
        })
    }

    /// Check lockout across in-memory state, Valkey (`auth:lockout:ip:{ip}`), and PostgreSQL.
    pub async fn check_async(&self, ip: &str, now: DateTime<Utc>) -> AppResult<LockoutDecision> {
        if let LockoutDecision::Locked {
            retry_after_secs,
            failed_attempts,
        } = self.check(ip, now)?
        {
            return Ok(LockoutDecision::Locked {
                retry_after_secs,
                failed_attempts,
            });
        }
        if let Some(cache) = &self.cache
            && let Ok(Some(raw_until)) = cache.get_raw(&format!("auth:lockout:ip:{ip}")).await
            && let Ok(ts) = raw_until.parse::<i64>()
            && let Some(until) = DateTime::<Utc>::from_timestamp(ts, 0)
            && now < until
        {
            let secs = (until - now).num_seconds().max(1) as u64;
            return Ok(LockoutDecision::Locked {
                retry_after_secs: secs,
                failed_attempts: LOCKOUT_TIER1_ATTEMPTS,
            });
        }
        if let Some(db) = &self.db
            && let Ok(Some(acct)) = db.load_owner().await
            && let Some(until) = acct.locked_until
            && now < until
        {
            let secs = (until - now).num_seconds().max(1) as u64;
            self.hydrate_account_state(acct.operator_id, acct.failed_login_count, Some(until));
            return Ok(LockoutDecision::Locked {
                retry_after_secs: secs,
                failed_attempts: acct.failed_login_count,
            });
        }
        self.check(ip, now)
    }

    /// Record a failed login/unlock/TOTP attempt and return the updated lockout decision.
    pub async fn record_failure(&self, ip: &str, now: DateTime<Utc>) -> AppResult<LockoutDecision> {
        let (attempts, locked_until, decision, trigger_p0) = {
            let mut guard = self
                .durable
                .write()
                .map_err(|_| AppError::Internal("lockout state poisoned".to_string()))?;
            guard.failed_attempts = guard.failed_attempts.saturating_add(1);
            let ip_entry = guard.per_ip_fails.entry(ip.to_string()).or_insert(0);
            *ip_entry = ip_entry.saturating_add(1);
            let ip_attempts = *ip_entry;
            let attempts = guard.failed_attempts.max(ip_attempts);

            if attempts >= LOCKOUT_TIER2_ATTEMPTS {
                let until = now + Duration::seconds(LOCKOUT_TIER2_SECS);
                guard.locked_until = Some(until);
                (
                    attempts,
                    Some(until),
                    LockoutDecision::Locked {
                        retry_after_secs: LOCKOUT_TIER2_SECS as u64,
                        failed_attempts: attempts,
                    },
                    attempts == LOCKOUT_TIER2_ATTEMPTS,
                )
            } else if attempts >= LOCKOUT_TIER1_ATTEMPTS {
                let until = now + Duration::seconds(LOCKOUT_TIER1_SECS);
                guard.locked_until = Some(until);
                (
                    attempts,
                    Some(until),
                    LockoutDecision::Locked {
                        retry_after_secs: LOCKOUT_TIER1_SECS as u64,
                        failed_attempts: attempts,
                    },
                    false,
                )
            } else {
                (
                    attempts,
                    guard.locked_until,
                    LockoutDecision::Allowed {
                        failed_attempts: attempts,
                    },
                    false,
                )
            }
        };

        if let Some(db) = &self.db {
            let oid = self.operator_id.read().ok().and_then(|g| *g);
            if let Some(operator_id) = oid {
                let _ = db
                    .update_lockout_state(operator_id, attempts, locked_until)
                    .await;
            }
        }

        if let Some(cache) = &self.cache {
            let key = format!("auth:fail:ip:{ip}");
            let ttl = if attempts >= LOCKOUT_TIER2_ATTEMPTS {
                LOCKOUT_TIER2_SECS as u64
            } else {
                LOCKOUT_TIER1_SECS as u64
            };
            let _ = cache.set_raw(&key, &attempts.to_string(), ttl).await;
            if let Some(until) = locked_until {
                let _ = cache
                    .set_raw(
                        &format!("auth:lockout:ip:{ip}"),
                        &until.timestamp().to_string(),
                        ttl,
                    )
                    .await;
            }
        }

        if trigger_p0 && let Some(hook) = &self.p0_alert_hook {
            hook(&format!(
                "P0 LOGIN_LOCKOUT_TRIGGERED ip={ip} failed_attempts={attempts} locked_secs={LOCKOUT_TIER2_SECS}"
            ));
        }

        Ok(decision)
    }

    /// Reset failure counters and clear active lockout (on valid login or `tf-cli auth unlock-account`).
    pub async fn reset(&self, ip: Option<&str>) -> AppResult<()> {
        {
            let mut guard = self
                .durable
                .write()
                .map_err(|_| AppError::Internal("lockout state poisoned".to_string()))?;
            guard.failed_attempts = 0;
            guard.locked_until = None;
            if let Some(ip_str) = ip {
                guard.per_ip_fails.remove(ip_str);
            } else {
                guard.per_ip_fails.clear();
            }
        }
        if let Some(db) = &self.db {
            let oid = self.operator_id.read().ok().and_then(|g| *g);
            if let Some(operator_id) = oid {
                let _ = db.update_lockout_state(operator_id, 0, None).await;
            }
        }
        if let (Some(cache), Some(ip_str)) = (&self.cache, ip) {
            let _ = cache.del(&format!("auth:fail:ip:{ip_str}")).await;
            let _ = cache.del(&format!("auth:lockout:ip:{ip_str}")).await;
        }
        Ok(())
    }
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use app_cache::InMemoryCache;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn progressive_thresholds_4_allowed_5_locks_900s_10_locks_3600s_plus_p0_and_reset() {
        let cache = Arc::new(InMemoryCache::default());
        let p0_count = Arc::new(AtomicUsize::new(0));
        let p0_clone = Arc::clone(&p0_count);
        let gov = LockoutGovernor::new(Some(cache)).with_p0_alert_hook(Arc::new(move |_| {
            p0_clone.fetch_add(1, Ordering::SeqCst);
        }));

        let t0 = Utc::now();
        for i in 1..=4 {
            let d = gov.record_failure("203.0.113.5", t0).await.unwrap();
            assert_eq!(d, LockoutDecision::Allowed { failed_attempts: i });
        }
        assert_eq!(p0_count.load(Ordering::SeqCst), 0);

        // 5th attempt locks for 900s
        let d5 = gov.record_failure("203.0.113.5", t0).await.unwrap();
        assert_eq!(
            d5,
            LockoutDecision::Locked {
                retry_after_secs: 900,
                failed_attempts: 5
            }
        );

        // Attempts 6..9 keep locking; 10th triggers 3600s + P0 alert!
        for _ in 6..=9 {
            let _ = gov.record_failure("203.0.113.5", t0).await.unwrap();
        }
        assert_eq!(p0_count.load(Ordering::SeqCst), 0);
        let d10 = gov.record_failure("203.0.113.5", t0).await.unwrap();
        assert_eq!(
            d10,
            LockoutDecision::Locked {
                retry_after_secs: 3600,
                failed_attempts: 10
            }
        );
        assert_eq!(p0_count.load(Ordering::SeqCst), 1);

        // Success / local unlock resets cleanly
        gov.reset(Some("203.0.113.5")).await.unwrap();
        assert_eq!(
            gov.check("203.0.113.5", t0).unwrap(),
            LockoutDecision::Allowed { failed_attempts: 0 }
        );
    }
}
