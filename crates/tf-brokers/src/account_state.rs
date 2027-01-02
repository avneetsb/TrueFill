//! `LiveBrokerAccountState` live-capital, funds, collateral, and CNC holdings fetcher across
//! `Dhan=1`, `Zerodha=2`, and `Fyers=3` (`tf-p2-f7-t2`):
//! - `15 s` background poll (`DEFAULT_CAPITAL_POLL_SECS = 15`)
//! - `<= 5 s` pre-order freshness pass (`PRE_ORDER_CAPITAL_FRESHNESS_NS`)
//! - `5 s < age <= 30 s` single-flight refresh before `Opening`/`ScaleIn`
//! - `> 30 s` (or failed refresh) fail-closed `BlockReason::StaleBrokerCapital` + `P1` alert
//! - `RiskReducing` & `EmergencyFlatten` ALWAYS unblocked.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use app_notify::dispatcher::{AlertDispatcher, AlertSeverity, ScrubbedAlert};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tf_core::broker::BrokerId;
use tf_core::order::OrderIntent;
use thiserror::Error;
use tokio::sync::Mutex;

pub use crate::recon::{
    BrokerHolding, BrokerPosition, CapitalFreshness, LiveBrokerAccountState,
    MAX_BROKER_CAPITAL_AGE_NS, PRE_ORDER_CAPITAL_FRESHNESS_NS,
};

/// Default background poll cadence (`TF_BROKER_CAPITAL_POLL_SEC = 15`).
pub const DEFAULT_CAPITAL_POLL_SECS: u64 = 15;

/// Fail-closed pre-order block reason when live broker capital is stale or unreachable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Error)]
pub enum BlockReason {
    /// Snapshot age exceeded `30 s` or single-flight pre-order refresh failed.
    #[error("stale or unavailable broker capital for {broker_id:?} (age_ns={age_ns})")]
    StaleBrokerCapital {
        /// Affected broker ID.
        broker_id: BrokerId,
        /// Observed snapshot age in nanoseconds (`i64::MAX` when no snapshot exists).
        age_ns: i64,
    },
}

/// Async port fetching authoritative funds, margins, positions, and CNC holdings from a broker.
#[async_trait]
pub trait BrokerFundsSource: Send + Sync {
    /// Fetch live funds, collateral, positions, and CNC demat holdings for `broker_id`.
    async fn fetch_account_state(
        &self,
        broker_id: BrokerId,
    ) -> Result<LiveBrokerAccountState, String>;
}

/// Single-flight `LiveBrokerAccountState` cache and pre-order freshness guard across all 3 brokers.
pub struct BrokerCapitalFetcher {
    source: Arc<dyn BrokerFundsSource>,
    snapshots: RwLock<HashMap<BrokerId, LiveBrokerAccountState>>,
    refresh_locks: HashMap<BrokerId, Arc<Mutex<()>>>,
    alert_dispatcher: Option<Arc<AlertDispatcher>>,
}

impl BrokerCapitalFetcher {
    /// Construct a new capital fetcher for `Dhan=1`, `Zerodha=2`, and `Fyers=3`.
    #[must_use]
    pub fn new(
        source: Arc<dyn BrokerFundsSource>,
        alert_dispatcher: Option<Arc<AlertDispatcher>>,
    ) -> Self {
        let mut refresh_locks = HashMap::new();
        for b in [
            BrokerId::Dhan,
            BrokerId::Zerodha,
            BrokerId::Fyers,
            BrokerId::Sim,
        ] {
            refresh_locks.insert(b, Arc::new(Mutex::new(())));
        }
        Self {
            source,
            snapshots: RwLock::new(HashMap::new()),
            refresh_locks,
            alert_dispatcher,
        }
    }

    /// Seed or update a cached snapshot directly (used by tests and background pollers).
    pub fn upsert_snapshot(&self, state: LiveBrokerAccountState) {
        if let Ok(mut guard) = self.snapshots.write() {
            guard.insert(state.broker_id, state);
        }
    }

    /// Return the latest cached snapshot for `broker_id`, if any.
    #[must_use]
    pub fn latest_snapshot(&self, broker_id: BrokerId) -> Option<LiveBrokerAccountState> {
        self.snapshots
            .read()
            .ok()
            .and_then(|g| g.get(&broker_id).cloned())
    }

    /// Return verified CNC demat holding quantity for `isin` on `broker_id` (`0` if absent).
    #[must_use]
    pub fn cnc_holding_qty(&self, broker_id: BrokerId, isin: &str) -> i32 {
        self.latest_snapshot(broker_id)
            .map(|snap| {
                snap.live_holdings
                    .iter()
                    .filter(|h| h.isin.eq_ignore_ascii_case(isin))
                    .map(|h| h.total_qty)
                    .sum()
            })
            .unwrap_or(0)
    }

    /// Perform one background `15 s` poll cycle for `broker_id`, updating the cache on success.
    pub async fn poll_once(&self, broker_id: BrokerId) -> Result<LiveBrokerAccountState, String> {
        let lock = self
            .refresh_locks
            .get(&broker_id)
            .cloned()
            .unwrap_or_else(|| Arc::new(Mutex::new(())));
        let _guard = lock.lock().await;
        let fresh = self.source.fetch_account_state(broker_id).await?;
        self.upsert_snapshot(fresh.clone());
        Ok(fresh)
    }

    async fn emit_stale_capital_alert(&self, broker_id: BrokerId, detail: &str) {
        if let Some(ref dispatcher) = self.alert_dispatcher {
            let alert = ScrubbedAlert::from_raw(
                "STALE_BROKER_CAPITAL",
                "BROKER",
                AlertSeverity::P1,
                Some(format!("broker:stale_capital:{}", broker_id as u8)),
                false,
                &format!("Stale Broker Capital ({broker_id:?})"),
                detail,
            );
            let _ = dispatcher.dispatch(alert, false).await;
        }
    }

    /// Verify live broker capital freshness before submitting an order:
    /// - `RiskReducing` & `EmergencyFlatten`: ALWAYS unblocked (`Ok`).
    /// - `age <= 5 s`: pass immediately (`0` network calls).
    /// - `5 s < age <= 30 s`: single-flight refresh; allow if refreshed snapshot is `<= 5 s` old,
    ///   else fail closed (`StaleBrokerCapital`) + `P1` alert.
    /// - `age > 30 s` or missing: fail closed immediately (`StaleBrokerCapital`) + `P1` alert.
    pub async fn verify_for_order(
        &self,
        broker_id: BrokerId,
        intent: OrderIntent,
        now_ns: i64,
    ) -> Result<Option<LiveBrokerAccountState>, BlockReason> {
        let cached = self.latest_snapshot(broker_id);
        if !intent.increases_risk() {
            return Ok(cached);
        }

        let Some(snap) = cached else {
            self.emit_stale_capital_alert(
                broker_id,
                "No LiveBrokerAccountState snapshot cached; failing closed",
            )
            .await;
            return Err(BlockReason::StaleBrokerCapital {
                broker_id,
                age_ns: i64::MAX,
            });
        };

        let age_ns = now_ns.saturating_sub(snap.fetched_at_ns);
        match snap.freshness(now_ns) {
            CapitalFreshness::PreOrderFresh => Ok(Some(snap)),
            CapitalFreshness::StaleBrokerCapital => {
                self.emit_stale_capital_alert(
                    broker_id,
                    &format!(
                        "Cached broker capital age {age_ns} ns exceeds 30 s cap; failing closed"
                    ),
                )
                .await;
                Err(BlockReason::StaleBrokerCapital { broker_id, age_ns })
            }
            CapitalFreshness::NeedsPreOrderRefresh => {
                let lock = self
                    .refresh_locks
                    .get(&broker_id)
                    .cloned()
                    .unwrap_or_else(|| Arc::new(Mutex::new(())));
                let _guard = lock.lock().await;

                // Single-flight double-check: another waiter may have already refreshed it.
                if let Some(rechecked) = self.latest_snapshot(broker_id)
                    && rechecked.freshness(now_ns) == CapitalFreshness::PreOrderFresh
                {
                    return Ok(Some(rechecked));
                }

                match self.source.fetch_account_state(broker_id).await {
                    Ok(fresh) => {
                        let fresh_age = now_ns.saturating_sub(fresh.fetched_at_ns);
                        self.upsert_snapshot(fresh.clone());
                        if fresh.freshness(now_ns) == CapitalFreshness::PreOrderFresh {
                            Ok(Some(fresh))
                        } else {
                            self.emit_stale_capital_alert(
                                broker_id,
                                &format!(
                                    "Refreshed broker capital still stale ({fresh_age} ns > 5 s); failing closed"
                                ),
                            )
                            .await;
                            Err(BlockReason::StaleBrokerCapital {
                                broker_id,
                                age_ns: fresh_age,
                            })
                        }
                    }
                    Err(err) => {
                        self.emit_stale_capital_alert(
                            broker_id,
                            &format!("Single-flight broker capital refresh failed: {err}"),
                        )
                        .await;
                        Err(BlockReason::StaleBrokerCapital { broker_id, age_ns })
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_notify::channels::LoopbackEmailAdapter;
    use app_notify::dispatcher::{DispatcherConfig, InMemoryNotificationStore};
    use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
    use tf_core::fixed_point::Paise;
    use tf_core::instrument::InstrumentKey;

    struct StubFundsSource {
        calls: AtomicUsize,
        fail: AtomicBool,
        next_fetched_at_ns: AtomicI64,
    }

    #[async_trait]
    impl BrokerFundsSource for StubFundsSource {
        async fn fetch_account_state(
            &self,
            broker_id: BrokerId,
        ) -> Result<LiveBrokerAccountState, String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.fail.load(Ordering::SeqCst) {
                return Err("broker REST 503".to_string());
            }
            Ok(LiveBrokerAccountState {
                broker_id,
                available_cash_paise: Paise(200_000_000),
                collateral_margin_paise: Paise(100_000_000),
                utilized_margin_paise: Paise(25_000_000),
                free_margin_paise: Paise(275_000_000),
                live_positions: vec![],
                live_holdings: vec![BrokerHolding {
                    instrument_key: InstrumentKey(99),
                    isin: "INE002A01018".to_string(),
                    total_qty: 120,
                }],
                fetched_at_ns: self.next_fetched_at_ns.load(Ordering::SeqCst),
            })
        }
    }

    fn make_snap(broker_id: BrokerId, fetched_at_ns: i64) -> LiveBrokerAccountState {
        LiveBrokerAccountState {
            broker_id,
            available_cash_paise: Paise(150_000_000),
            collateral_margin_paise: Paise(50_000_000),
            utilized_margin_paise: Paise(10_000_000),
            free_margin_paise: Paise(190_000_000),
            live_positions: vec![],
            live_holdings: vec![BrokerHolding {
                instrument_key: InstrumentKey(99),
                isin: "INE002A01018".to_string(),
                total_qty: 120,
            }],
            fetched_at_ns,
        }
    }

    #[tokio::test]
    async fn enforces_4s_pass_12s_refresh_31s_fail_closed_and_unblocked_exits() {
        let now_ns = 1_735_000_100_000_000_000_i64;
        let source = Arc::new(StubFundsSource {
            calls: AtomicUsize::new(0),
            fail: AtomicBool::new(false),
            next_fetched_at_ns: AtomicI64::new(now_ns),
        });
        let store = Arc::new(InMemoryNotificationStore::default());
        let dispatcher = Arc::new(AlertDispatcher::new(
            store.clone(),
            vec![Arc::new(LoopbackEmailAdapter::new("owner@truefill.local"))],
            DispatcherConfig::default(),
        ));
        let fetcher = Arc::new(BrokerCapitalFetcher::new(source.clone(), Some(dispatcher)));

        // 1. 4 s old snapshot -> passes Opening immediately with 0 network refreshes!
        fetcher.upsert_snapshot(make_snap(BrokerId::Zerodha, now_ns - 4_000_000_000));
        let ok_4s = fetcher
            .verify_for_order(BrokerId::Zerodha, OrderIntent::Opening, now_ns)
            .await;
        assert!(ok_4s.is_ok());
        assert_eq!(source.calls.load(Ordering::SeqCst), 0);
        assert_eq!(
            fetcher.cnc_holding_qty(BrokerId::Zerodha, "INE002A01018"),
            120
        );

        // 2. 12 s old snapshot -> triggers single-flight refresh and allows Opening!
        fetcher.upsert_snapshot(make_snap(BrokerId::Dhan, now_ns - 12_000_000_000));
        let (r1, r2) = tokio::join!(
            fetcher.verify_for_order(BrokerId::Dhan, OrderIntent::Opening, now_ns),
            fetcher.verify_for_order(BrokerId::Dhan, OrderIntent::ScaleIn, now_ns)
        );
        assert!(r1.is_ok());
        assert!(r2.is_ok());
        assert_eq!(
            source.calls.load(Ordering::SeqCst),
            1,
            "concurrent 12 s callers must coalesce into 1 single-flight refresh"
        );

        // 3. 31 s old snapshot -> fail-closed BlockReason::StaleBrokerCapital + P1 alert!
        fetcher.upsert_snapshot(make_snap(BrokerId::Fyers, now_ns - 31_000_000_000));
        let blocked_31s = fetcher
            .verify_for_order(BrokerId::Fyers, OrderIntent::Opening, now_ns)
            .await;
        assert!(matches!(
            blocked_31s,
            Err(BlockReason::StaleBrokerCapital {
                broker_id: BrokerId::Fyers,
                ..
            })
        ));
        let alerts = store.notifications().await;
        assert!(
            alerts
                .iter()
                .any(|a| a.event_code == "STALE_BROKER_CAPITAL" && a.severity == AlertSeverity::P1),
            "expected Alerting P1 STALE_BROKER_CAPITAL alert"
        );

        // 4. RiskReducing & EmergencyFlatten remain unblocked even on 31 s stale capital!
        assert!(
            fetcher
                .verify_for_order(BrokerId::Fyers, OrderIntent::RiskReducing, now_ns)
                .await
                .is_ok()
        );
        assert!(
            fetcher
                .verify_for_order(BrokerId::Fyers, OrderIntent::EmergencyFlatten, now_ns)
                .await
                .is_ok()
        );

        // 5. Failed refresh on 12 s snapshot fails closed cleanly.
        source.fail.store(true, Ordering::SeqCst);
        fetcher.upsert_snapshot(make_snap(BrokerId::Zerodha, now_ns - 12_000_000_000));
        let failed_refresh = fetcher
            .verify_for_order(BrokerId::Zerodha, OrderIntent::Opening, now_ns)
            .await;
        assert!(matches!(
            failed_refresh,
            Err(BlockReason::StaleBrokerCapital {
                broker_id: BrokerId::Zerodha,
                ..
            })
        ));
    }
}
