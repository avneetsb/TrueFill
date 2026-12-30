//! Per-broker underlying lock guard (`BrokerSymbolLockGuard`) & Top-20 ranked idea cap
//! (`MAX_CANDIDATE_IDEAS_PER_BROKER = 20`, `ADR-C16-05`, superseding legacy `= 1`, `tf-p2-f7-t3`).
//!
//! Pure deterministic (`ARCH-01`: `BTreeMap`/`BTreeSet` only, zero clocks/IO). Releasing a
//! broker's active underlying lock strictly requires `net_qty == 0` AND `0` working/ambiguous
//! orders; `RiskReducing` & `EmergencyFlatten` intents are ALWAYS exempt.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, OrderIntent};

/// Maximum active candidate ideas tracked per segment-locked broker (`ADR-C16-05`, supersedes `1`).
pub const MAX_CANDIDATE_IDEAS_PER_BROKER: usize = 20;

/// Operating lock mode for [`BrokerSymbolLockGuard`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrokerLockMode {
    /// Strict single active underlying per broker account (`ADR-C16-04` baseline).
    SingleUnderlying,
    /// Multi-idea ranked allocator up to [`MAX_CANDIDATE_IDEAS_PER_BROKER`] (`ADR-C16-05`).
    Top20RankedIdeas,
}

/// Deterministic rejection reason returned by [`BrokerSymbolLockGuard::check_intent`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlockReason {
    /// Another underlying is currently locked on this broker account (`net_qty != 0` or working orders > 0).
    BrokerSingleSymbolLock {
        /// Owning broker.
        broker_id: BrokerId,
        /// Currently locked underlying root symbol (e.g. `"NIFTY"`).
        active_underlying: String,
        /// Conflicting underlying attempted by the new order.
        attempted_underlying: String,
    },
    /// Broker already reached [`MAX_CANDIDATE_IDEAS_PER_BROKER`] (`20`) active candidate ideas.
    BrokerIdeaCapExceeded {
        /// Owning broker.
        broker_id: BrokerId,
        /// Active candidate ideas count.
        active_ideas: usize,
    },
}

/// Per-underlying activity counters on a broker account.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnderlyingActivity {
    /// Signed net open position quantity (`0` when flat).
    pub net_qty: i32,
    /// Number of working or ambiguous (`PendingSubmit`/`Open`/`Ambiguous`) orders.
    pub working_or_ambiguous_orders: u32,
    /// Active C18 certified deployments targeting this underlying.
    pub active_c18_deployments: u32,
}

impl UnderlyingActivity {
    /// Returns `true` while any live position or working/ambiguous order holds the lock.
    #[must_use]
    pub const fn holds_lock(self) -> bool {
        self.net_qty != 0 || self.working_or_ambiguous_orders > 0
    }
}

#[derive(Clone, Debug, Default)]
struct BrokerAccountLockState {
    active_underlying: Option<String>,
    activities: BTreeMap<String, UnderlyingActivity>,
    candidate_ideas: BTreeSet<String>,
}

/// Pure deterministic per-broker underlying lock & Top-20 candidate idea guard (`ARCH-01`).
#[derive(Clone, Debug)]
pub struct BrokerSymbolLockGuard {
    mode: BrokerLockMode,
    accounts: BTreeMap<(u8, u8), BrokerAccountLockState>,
}

impl Default for BrokerSymbolLockGuard {
    fn default() -> Self {
        Self::new(BrokerLockMode::SingleUnderlying)
    }
}

impl BrokerSymbolLockGuard {
    /// Construct a new guard in `mode`.
    #[must_use]
    pub fn new(mode: BrokerLockMode) -> Self {
        Self {
            mode,
            accounts: BTreeMap::new(),
        }
    }

    /// Update position/order/C18 activity for `(broker_id, account_slot, underlying)`.
    ///
    /// Automatically releases `active_underlying` ONLY when both `net_qty == 0` AND
    /// `working_or_ambiguous_orders == 0`.
    pub fn update_activity(
        &mut self,
        broker_id: BrokerId,
        account_slot: u8,
        underlying: &str,
        activity: UnderlyingActivity,
    ) {
        let key = (broker_id as u8, account_slot);
        let entry = self.accounts.entry(key).or_default();
        if activity.holds_lock() {
            entry.activities.insert(underlying.to_string(), activity);
            if entry.active_underlying.is_none() {
                entry.active_underlying = Some(underlying.to_string());
            }
        } else {
            entry.activities.remove(underlying);
            if entry.active_underlying.as_deref() == Some(underlying) {
                entry.active_underlying = entry
                    .activities
                    .iter()
                    .find(|(_, a)| a.holds_lock())
                    .map(|(u, _)| u.clone());
            }
        }
    }

    /// Register a ranked candidate idea underlying on `(broker_id, account_slot)` enforcing
    /// [`MAX_CANDIDATE_IDEAS_PER_BROKER`] (`20`).
    pub fn register_candidate_idea(
        &mut self,
        broker_id: BrokerId,
        account_slot: u8,
        underlying: &str,
    ) -> Result<(), BlockReason> {
        let key = (broker_id as u8, account_slot);
        let entry = self.accounts.entry(key).or_default();
        if entry.candidate_ideas.contains(underlying) {
            return Ok(());
        }
        if entry.candidate_ideas.len() >= MAX_CANDIDATE_IDEAS_PER_BROKER {
            return Err(BlockReason::BrokerIdeaCapExceeded {
                broker_id,
                active_ideas: entry.candidate_ideas.len(),
            });
        }
        entry.candidate_ideas.insert(underlying.to_string());
        Ok(())
    }

    /// Remove a candidate idea from `(broker_id, account_slot)`.
    pub fn unregister_candidate_idea(
        &mut self,
        broker_id: BrokerId,
        account_slot: u8,
        underlying: &str,
    ) {
        let key = (broker_id as u8, account_slot);
        if let Some(entry) = self.accounts.get_mut(&key) {
            entry.candidate_ideas.remove(underlying);
        }
    }

    /// Current locked active underlying on `(broker_id, account_slot)`, if any.
    #[must_use]
    pub fn active_underlying(&self, broker_id: BrokerId, account_slot: u8) -> Option<&str> {
        self.accounts
            .get(&(broker_id as u8, account_slot))
            .and_then(|s| s.active_underlying.as_deref())
    }

    /// Validate an order intent targeting `underlying` on `(broker_id, account_slot)`.
    ///
    /// - `RiskReducing` & `EmergencyFlatten` are ALWAYS permitted (never trap open risk).
    /// - In `SingleUnderlying` mode, any `Opening`/`ScaleIn` targeting a different underlying
    ///   while the broker holds open qty or working/ambiguous orders returns
    ///   `Err(BlockReason::BrokerSingleSymbolLock { .. })`.
    /// - Across both modes, active candidate ideas exceeding `MAX_CANDIDATE_IDEAS_PER_BROKER` (`20`)
    ///   returns `Err(BlockReason::BrokerIdeaCapExceeded { .. })`.
    pub fn check_intent(
        &self,
        broker_id: BrokerId,
        account_slot: u8,
        underlying: &str,
        intent: OrderIntent,
    ) -> Result<(), BlockReason> {
        if !intent.increases_risk() {
            return Ok(());
        }

        let Some(state) = self.accounts.get(&(broker_id as u8, account_slot)) else {
            return Ok(());
        };

        if !state.candidate_ideas.contains(underlying)
            && state.candidate_ideas.len() >= MAX_CANDIDATE_IDEAS_PER_BROKER
        {
            return Err(BlockReason::BrokerIdeaCapExceeded {
                broker_id,
                active_ideas: state.candidate_ideas.len(),
            });
        }

        if self.mode == BrokerLockMode::SingleUnderlying
            && let Some(ref locked) = state.active_underlying
            && locked != underlying
            && state.activities.get(locked).is_some_and(|a| a.holds_lock())
        {
            return Err(BlockReason::BrokerSingleSymbolLock {
                broker_id,
                active_underlying: locked.clone(),
                attempted_underlying: underlying.to_string(),
            });
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_conflicting_symbol_allows_switch_once_flat_and_enforces_top20_cap() {
        let mut guard = BrokerSymbolLockGuard::new(BrokerLockMode::SingleUnderlying);

        // Lock Dhan (BrokerId=1) to NIFTY with open position + working order.
        guard.update_activity(
            BrokerId::Dhan,
            0,
            "NIFTY",
            UnderlyingActivity {
                net_qty: 75,
                working_or_ambiguous_orders: 1,
                active_c18_deployments: 1,
            },
        );

        // Same underlying NIFTY ScaleIn passes.
        assert!(
            guard
                .check_intent(BrokerId::Dhan, 0, "NIFTY", OrderIntent::ScaleIn)
                .is_ok()
        );

        // Conflicting underlying BANKNIFTY Opening rejected with BrokerSingleSymbolLock!
        assert_eq!(
            guard.check_intent(BrokerId::Dhan, 0, "BANKNIFTY", OrderIntent::Opening),
            Err(BlockReason::BrokerSingleSymbolLock {
                broker_id: BrokerId::Dhan,
                active_underlying: "NIFTY".to_string(),
                attempted_underlying: "BANKNIFTY".to_string(),
            })
        );

        // RiskReducing & EmergencyFlatten ALWAYS pass!
        assert!(
            guard
                .check_intent(BrokerId::Dhan, 0, "BANKNIFTY", OrderIntent::RiskReducing)
                .is_ok()
        );
        assert!(
            guard
                .check_intent(
                    BrokerId::Dhan,
                    0,
                    "BANKNIFTY",
                    OrderIntent::EmergencyFlatten
                )
                .is_ok()
        );

        // Position flat (net_qty == 0) but working_or_ambiguous_orders == 1 STILL holds lock!
        guard.update_activity(
            BrokerId::Dhan,
            0,
            "NIFTY",
            UnderlyingActivity {
                net_qty: 0,
                working_or_ambiguous_orders: 1,
                active_c18_deployments: 1,
            },
        );
        assert!(
            guard
                .check_intent(BrokerId::Dhan, 0, "BANKNIFTY", OrderIntent::Opening)
                .is_err()
        );

        // Once BOTH net_qty == 0 AND working_or_ambiguous_orders == 0, lock releases cleanly!
        guard.update_activity(
            BrokerId::Dhan,
            0,
            "NIFTY",
            UnderlyingActivity {
                net_qty: 0,
                working_or_ambiguous_orders: 0,
                active_c18_deployments: 1,
            },
        );
        assert_eq!(guard.active_underlying(BrokerId::Dhan, 0), None);
        assert!(
            guard
                .check_intent(BrokerId::Dhan, 0, "BANKNIFTY", OrderIntent::Opening)
                .is_ok()
        );

        // Verify Top-20 cap across Zerodha & Fyers (20 ideas allowed, 21st rejected).
        let mut top20 = BrokerSymbolLockGuard::new(BrokerLockMode::Top20RankedIdeas);
        for broker in [BrokerId::Dhan, BrokerId::Zerodha, BrokerId::Fyers] {
            for i in 0..MAX_CANDIDATE_IDEAS_PER_BROKER {
                assert!(
                    top20
                        .register_candidate_idea(broker, 0, &format!("SYM_{i:02}"))
                        .is_ok()
                );
            }
            assert_eq!(
                top20.register_candidate_idea(broker, 0, "SYM_20"),
                Err(BlockReason::BrokerIdeaCapExceeded {
                    broker_id: broker,
                    active_ideas: 20,
                })
            );
            assert_eq!(
                top20.check_intent(broker, 0, "SYM_20", OrderIntent::Opening),
                Err(BlockReason::BrokerIdeaCapExceeded {
                    broker_id: broker,
                    active_ideas: 20,
                })
            );
            // Existing ranked idea still permitted.
            assert!(
                top20
                    .check_intent(broker, 0, "SYM_00", OrderIntent::Opening)
                    .is_ok()
            );
        }
    }
}
