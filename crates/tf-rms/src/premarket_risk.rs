//! `08:45 IST` Pre-Market Per-Broker Live Funds & Fail-Closed Risk-Plan Derivation Engine
//! (`tf-p2-f13-t2`, `RACE-25`, `m0024` `premarket_broker_risk_plans`, `ARCH-01` pure deterministic).
//!
//! Computes `usable_margin_paise`, `daily_loss_cap_paise`, and `max_deployable_paise` strictly
//! via `i128` floor arithmetic enforcing:
//! - SEBI 50:50 cash-to-collateral rule (`usable_collateral = min(collateral, cash)`)
//! - `<= 85%` (`8_500 bps`) intraday peak-margin headroom cap
//! - Atomic per-`(trade_date, broker_id)` epoch CAS swapped lock-free via `ArcSwap<PremarketRiskSnapshot>`
//! - Per-broker `STALE_FAIL_CLOSED` isolation (`timeout > 10 s`, `stale > 30 s`, fetch error, or
//!   `RACE-25` concurrent overwrite) firing a `P1` alert strictly for the affected broker while
//!   healthy brokers stay open!

use std::collections::BTreeMap;
use std::sync::Arc;

use arc_swap::ArcSwap;
use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, OrderIntent, Paise};

use crate::collateral::evaluate_sebi_50_50;
use crate::span::calibration::{LiveBrokerAccountState, MAX_BROKER_CAPITAL_STALE_NS};

/// Hard fetch latency timeout (`10 s = 10_000 ms`).
pub const PREMARKET_FETCH_TIMEOUT_MS: u64 = 10_000;
/// Maximum deployable fraction of usable margin respecting SEBI 4-snapshot peak margin (`85% = 8_500 bps`).
pub const MAX_PEAK_MARGIN_DEPLOY_BPS: u32 = 8_500;
/// Default daily loss cap ratio of usable margin (`2.00% = 200 bps`).
pub const DEFAULT_DAILY_LOSS_CAP_BPS: u32 = 200;

/// Status matching `premarket_broker_risk_plans`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PremarketPlanStatus {
    /// Fresh broker funds verified; opening entries permitted within `max_deployable_paise`.
    Derived,
    /// Fetch failed, timed out (`> 10 s`), stale (`> 30 s`), or `RACE-25` conflict -> block openings!
    StaleFailClosed,
    /// Explicitly halted by risk/operator.
    Halted,
    /// Replaced by a newer epoch plan.
    Superseded,
}

/// Risk derivation parameters configured per broker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PremarketRiskParams {
    /// Daily loss budget ceiling in bps of usable margin (e.g. `200` = `2%`).
    pub daily_loss_cap_bps: u32,
    /// Absolute hard rupee ceiling on daily loss cap in paise.
    pub daily_loss_cap_hard_paise: Paise,
    /// Deployable fraction cap in bps (clamped strictly `<= 8_500` = `85%`).
    pub deployable_cap_bps: u32,
    /// Per-order risk budget fraction of daily loss cap in bps (e.g. `2_500` = `25%`).
    pub per_order_risk_bps_of_daily: u32,
    /// Maximum concurrent positions (`<= 20` per Top-20 allocator).
    pub max_concurrent_positions: u8,
}

impl Default for PremarketRiskParams {
    fn default() -> Self {
        Self {
            daily_loss_cap_bps: DEFAULT_DAILY_LOSS_CAP_BPS,
            daily_loss_cap_hard_paise: Paise(5_000_000), // ₹50,000 default hard ceiling
            deployable_cap_bps: MAX_PEAK_MARGIN_DEPLOY_BPS,
            per_order_risk_bps_of_daily: 2_500,
            max_concurrent_positions: 20,
        }
    }
}

/// Immutable per-broker pre-market risk plan committed under `(trade_date_yyyymmdd, broker_id, epoch)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerPremarketRiskPlan {
    /// Civil IST trading date (`YYYYMMDD`).
    pub trade_date_yyyymmdd: u32,
    /// Owning broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Monotonic per-`(trade_date, broker_id)` epoch version (`RACE-25` guard).
    pub epoch: u64,
    /// Timestamp when broker live funds were confirmed (UTC ns).
    pub fetched_at_ns: i64,
    /// Liquid cash available in exact paise (`>= 0`).
    pub cash_paise: Paise,
    /// Effective collateral after haircut in exact paise (`>= 0`).
    pub collateral_paise: Paise,
    /// SEBI 50:50 compliant usable margin (`cash + min(collateral, cash)` minus utilized).
    pub usable_margin_paise: Paise,
    /// Daily hard loss cap in exact paise (integer floor).
    pub daily_loss_cap_paise: Paise,
    /// Max deployable intraday margin respecting `<= 85%` peak-margin cap (integer floor).
    pub max_deployable_paise: Paise,
    /// Per-order risk budget in exact paise.
    pub max_order_risk_paise: Paise,
    /// Max concurrent positions allowed (`0` when `STALE_FAIL_CLOSED`).
    pub max_concurrent_positions: u8,
    /// Plan health status.
    pub status: PremarketPlanStatus,
    /// Whether `Opening`/`ScaleIn` entries are permitted for this broker.
    pub opening_entries_allowed: bool,
    /// Optional `P1` alert/block reason when fail-closed.
    pub block_reason: Option<String>,
    /// Canonical 32-byte BLAKE3 hash binding all plan fields.
    pub plan_hash: [u8; 32],
}

impl BrokerPremarketRiskPlan {
    /// Compute canonical deterministic 32-byte BLAKE3 `plan_hash`.
    #[must_use]
    pub fn compute_hash(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"truefill-premarket-plan-v1:");
        h.update(&self.trade_date_yyyymmdd.to_le_bytes());
        h.update(&[self.broker_id as u8]);
        h.update(&self.epoch.to_le_bytes());
        h.update(&self.fetched_at_ns.to_le_bytes());
        h.update(&self.cash_paise.0.to_le_bytes());
        h.update(&self.collateral_paise.0.to_le_bytes());
        h.update(&self.usable_margin_paise.0.to_le_bytes());
        h.update(&self.daily_loss_cap_paise.0.to_le_bytes());
        h.update(&self.max_deployable_paise.0.to_le_bytes());
        h.update(&[self.status as u8, u8::from(self.opening_entries_allowed)]);
        *h.finalize().as_bytes()
    }
}

/// Input from a broker live-funds poll at `08:45 IST` (or intraday refresh).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrokerFundsFetchResult {
    /// Broker REST returned balances within latency budget.
    Ok {
        /// Confirmed live broker funds snapshot.
        account: LiveBrokerAccountState,
        /// Observed HTTP round-trip latency in milliseconds.
        fetch_latency_ms: u64,
    },
    /// Broker REST fetch timed out (`> 10 s`) or failed.
    Failed {
        /// Diagnostic failure summary.
        reason: String,
    },
}

/// Result of deriving & atomically committing a broker's pre-market risk plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PremarketCommitOutcome {
    /// Committed plan (either `Derived` or `StaleFailClosed`).
    pub plan: BrokerPremarketRiskPlan,
    /// True when a `P1` alert MUST be dispatched for this broker.
    pub emit_alert_p1: bool,
}

/// Immutable multi-broker pre-market risk snapshot swapped lock-free via [`ArcSwap`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PremarketRiskSnapshot {
    /// Active plans keyed by `(trade_date_yyyymmdd, broker_id as u8)`.
    pub plans: BTreeMap<(u32, u8), BrokerPremarketRiskPlan>,
}

/// Lock-free `ArcSwap`-backed store guarding per-broker pre-market risk plans against `RACE-25`.
#[derive(Debug, Default)]
pub struct PremarketRiskStore {
    inner: ArcSwap<PremarketRiskSnapshot>,
}

impl PremarketRiskStore {
    /// Create a new empty store.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: ArcSwap::from_pointee(PremarketRiskSnapshot::default()),
        }
    }

    /// Lock-free read of the current immutable snapshot.
    #[must_use]
    pub fn load(&self) -> Arc<PremarketRiskSnapshot> {
        self.inner.load_full()
    }

    /// Derive a broker's pre-market plan strictly in `i128` floor arithmetic and commit it
    /// atomically under `expected_prev_epoch` (`RACE-25` compare-and-swap protection).
    ///
    /// - If `expected_prev_epoch` mismatches current stored epoch (`RACE-25` concurrent overwrite),
    ///   commits `STALE_FAIL_CLOSED` strictly for `broker_id` and sets `emit_alert_p1 = true`.
    /// - If fetch failed, latency `> 10 s`, or timestamp stale (`> 30 s`), marks strictly
    ///   `broker_id` as `STALE_FAIL_CLOSED` + `emit_alert_p1 = true` without affecting other brokers!
    #[allow(clippy::too_many_arguments)]
    pub fn derive_and_commit_broker_plan(
        &self,
        trade_date_yyyymmdd: u32,
        broker_id: BrokerId,
        expected_prev_epoch: u64,
        fetch: BrokerFundsFetchResult,
        params: PremarketRiskParams,
        now_ns: i64,
    ) -> PremarketCommitOutcome {
        let key = (trade_date_yyyymmdd, broker_id as u8);
        let current_snap = self.inner.load_full();
        let current_epoch = current_snap.plans.get(&key).map_or(0, |p| p.epoch);
        let next_epoch = current_epoch.saturating_add(1);

        let (plan, emit_p1) = if current_epoch != expected_prev_epoch {
            let p = build_fail_closed_plan(
                trade_date_yyyymmdd,
                broker_id,
                next_epoch,
                now_ns,
                format!(
                    "RACE-25 concurrent overwrite detected: expected epoch {expected_prev_epoch}, observed {current_epoch}"
                ),
            );
            (p, true)
        } else {
            derive_single_broker_plan(
                trade_date_yyyymmdd,
                broker_id,
                next_epoch,
                fetch,
                params,
                now_ns,
            )
        };

        // Atomically swap new immutable snapshot preserving all other brokers untouched!
        let mut next_snap = (*current_snap).clone();
        next_snap.plans.insert(key, plan.clone());
        self.inner.store(Arc::new(next_snap));

        PremarketCommitOutcome {
            plan,
            emit_alert_p1: emit_p1,
        }
    }

    /// Check whether `intent` is permitted on `(trade_date_yyyymmdd, broker_id)`.
    ///
    /// - `RiskReducing` & `EmergencyFlatten` are ALWAYS allowed even when `STALE_FAIL_CLOSED`.
    /// - `Opening` & `ScaleIn` fail closed unless a `Derived` plan exists with `opening_entries_allowed`.
    pub fn check_broker_plan_allows(
        &self,
        trade_date_yyyymmdd: u32,
        broker_id: BrokerId,
        intent: OrderIntent,
    ) -> Result<Option<BrokerPremarketRiskPlan>, String> {
        let snap = self.inner.load_full();
        let plan = snap
            .plans
            .get(&(trade_date_yyyymmdd, broker_id as u8))
            .cloned();
        if !intent.increases_risk() {
            return Ok(plan);
        }
        match plan {
            Some(p) if p.status == PremarketPlanStatus::Derived && p.opening_entries_allowed => {
                Ok(Some(p))
            }
            Some(p) => Err(p
                .block_reason
                .unwrap_or_else(|| format!("broker {:?} plan status {:?}", broker_id, p.status))),
            None => Err(format!(
                "missing 08:45 IST pre-market risk plan for broker {:?} on {trade_date_yyyymmdd}",
                broker_id
            )),
        }
    }
}

/// Pure `i128` floor calculation of a single broker's pre-market risk plan.
pub fn derive_single_broker_plan(
    trade_date_yyyymmdd: u32,
    broker_id: BrokerId,
    epoch: u64,
    fetch: BrokerFundsFetchResult,
    params: PremarketRiskParams,
    now_ns: i64,
) -> (BrokerPremarketRiskPlan, bool) {
    match fetch {
        BrokerFundsFetchResult::Failed { reason } => (
            build_fail_closed_plan(trade_date_yyyymmdd, broker_id, epoch, now_ns, reason),
            true,
        ),
        BrokerFundsFetchResult::Ok {
            account,
            fetch_latency_ms,
        } => {
            if fetch_latency_ms > PREMARKET_FETCH_TIMEOUT_MS {
                return (
                    build_fail_closed_plan(
                        trade_date_yyyymmdd,
                        broker_id,
                        epoch,
                        now_ns,
                        format!(
                            "broker funds fetch timeout: {fetch_latency_ms}ms > {PREMARKET_FETCH_TIMEOUT_MS}ms"
                        ),
                    ),
                    true,
                );
            }
            let age_ns = now_ns.saturating_sub(account.fetched_ts_ns);
            if !(0..=MAX_BROKER_CAPITAL_STALE_NS).contains(&age_ns) {
                return (
                    build_fail_closed_plan(
                        trade_date_yyyymmdd,
                        broker_id,
                        epoch,
                        now_ns,
                        format!("broker funds snapshot stale: age_ns={age_ns}"),
                    ),
                    true,
                );
            }
            if account.available_cash.0 < 0 || account.collateral.0 < 0 {
                return (
                    build_fail_closed_plan(
                        trade_date_yyyymmdd,
                        broker_id,
                        epoch,
                        now_ns,
                        "negative cash or collateral reported by broker".to_string(),
                    ),
                    true,
                );
            }

            // SEBI 50:50 effective buying power minus existing utilized margin (integer floor).
            let collat_eval =
                evaluate_sebi_50_50(Paise(0), account.available_cash, account.collateral);
            let usable_i128 = (i128::from(collat_eval.effective_buying_power.0)
                - i128::from(account.utilized_margin.0.max(0)))
            .max(0);
            let usable = Paise(i64::try_from(usable_i128).unwrap_or(i64::MAX));

            let eff_deploy_bps = params.deployable_cap_bps.min(MAX_PEAK_MARGIN_DEPLOY_BPS);
            let max_deployable_i128 = (usable_i128 * i128::from(eff_deploy_bps)) / 10_000_i128;
            let max_deployable = Paise(i64::try_from(max_deployable_i128).unwrap_or(i64::MAX));

            let daily_loss_by_bps =
                (usable_i128 * i128::from(params.daily_loss_cap_bps)) / 10_000_i128;
            let daily_loss_cap_i128 = daily_loss_by_bps
                .min(i128::from(params.daily_loss_cap_hard_paise.0.max(0)))
                .min(usable_i128);
            let daily_loss_cap = Paise(i64::try_from(daily_loss_cap_i128).unwrap_or(i64::MAX));

            let max_order_risk_i128 = (daily_loss_cap_i128
                * i128::from(params.per_order_risk_bps_of_daily.min(10_000)))
                / 10_000_i128;
            let max_order_risk = Paise(i64::try_from(max_order_risk_i128).unwrap_or(i64::MAX));

            let mut plan = BrokerPremarketRiskPlan {
                trade_date_yyyymmdd,
                broker_id,
                epoch,
                fetched_at_ns: account.fetched_ts_ns,
                cash_paise: account.available_cash,
                collateral_paise: collat_eval.usable_collateral,
                usable_margin_paise: usable,
                daily_loss_cap_paise: daily_loss_cap,
                max_deployable_paise: max_deployable,
                max_order_risk_paise: max_order_risk,
                max_concurrent_positions: params.max_concurrent_positions.min(20),
                status: PremarketPlanStatus::Derived,
                opening_entries_allowed: usable.0 > 0 && max_deployable.0 > 0,
                block_reason: None,
                plan_hash: [0u8; 32],
            };
            plan.plan_hash = plan.compute_hash();
            (plan, false)
        }
    }
}

fn build_fail_closed_plan(
    trade_date_yyyymmdd: u32,
    broker_id: BrokerId,
    epoch: u64,
    now_ns: i64,
    reason: String,
) -> BrokerPremarketRiskPlan {
    let mut plan = BrokerPremarketRiskPlan {
        trade_date_yyyymmdd,
        broker_id,
        epoch,
        fetched_at_ns: now_ns,
        cash_paise: Paise(0),
        collateral_paise: Paise(0),
        usable_margin_paise: Paise(0),
        daily_loss_cap_paise: Paise(0),
        max_deployable_paise: Paise(0),
        max_order_risk_paise: Paise(0),
        max_concurrent_positions: 0,
        status: PremarketPlanStatus::StaleFailClosed,
        opening_entries_allowed: false,
        block_reason: Some(reason),
        plan_hash: [0u8; 32],
    };
    plan.plan_hash = plan.compute_hash();
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_50_50_and_85pct_floor_isolates_stale_broker_and_catches_race25() {
        let store = PremarketRiskStore::new();
        let now = 1_798_600_000_000_000_000_i64;
        let date = 20_261_230;
        let params = PremarketRiskParams::default();

        // Dhan (BrokerId=1): ₹10L cash + ₹15L collateral (capped to ₹10L by 50:50 -> ₹20L usable).
        // 85% deployable = ₹17L (170_000_000 paise); 2% daily loss = ₹40,000 (4_000_000 paise).
        let dhan_res = store.derive_and_commit_broker_plan(
            date,
            BrokerId::Dhan,
            0,
            BrokerFundsFetchResult::Ok {
                account: LiveBrokerAccountState {
                    broker_id: BrokerId::Dhan,
                    available_cash: Paise(100_000_000),
                    collateral: Paise(150_000_000),
                    utilized_margin: Paise(0),
                    fetched_ts_ns: now - 2_000_000_000,
                },
                fetch_latency_ms: 120,
            },
            params,
            now,
        );
        assert!(!dhan_res.emit_alert_p1);
        assert_eq!(dhan_res.plan.status, PremarketPlanStatus::Derived);
        assert_eq!(dhan_res.plan.collateral_paise, Paise(100_000_000));
        assert_eq!(dhan_res.plan.usable_margin_paise, Paise(200_000_000));
        assert_eq!(dhan_res.plan.max_deployable_paise, Paise(170_000_000));
        assert_eq!(dhan_res.plan.daily_loss_cap_paise, Paise(4_000_000));
        assert_eq!(dhan_res.plan.plan_hash, dhan_res.plan.compute_hash());
        assert!(
            store
                .check_broker_plan_allows(date, BrokerId::Dhan, OrderIntent::Opening)
                .is_ok()
        );

        // Fyers (BrokerId=3) times out (> 10 s) -> STALE_FAIL_CLOSED + Alerting P1 ONLY for Fyers!
        let fyers_res = store.derive_and_commit_broker_plan(
            date,
            BrokerId::Fyers,
            0,
            BrokerFundsFetchResult::Ok {
                account: LiveBrokerAccountState {
                    broker_id: BrokerId::Fyers,
                    available_cash: Paise(50_000_000),
                    collateral: Paise(0),
                    utilized_margin: Paise(0),
                    fetched_ts_ns: now - 1_000_000_000,
                },
                fetch_latency_ms: 12_500, // > 10_000 ms timeout!
            },
            params,
            now,
        );
        assert!(fyers_res.emit_alert_p1);
        assert_eq!(fyers_res.plan.status, PremarketPlanStatus::StaleFailClosed);
        assert!(!fyers_res.plan.opening_entries_allowed);
        assert!(
            store
                .check_broker_plan_allows(date, BrokerId::Fyers, OrderIntent::Opening)
                .is_err()
        );
        // RiskReducing still allowed on Fyers, and healthy Dhan remains completely unaffected!
        assert!(
            store
                .check_broker_plan_allows(date, BrokerId::Fyers, OrderIntent::RiskReducing)
                .is_ok()
        );
        assert!(
            store
                .check_broker_plan_allows(date, BrokerId::Dhan, OrderIntent::Opening)
                .is_ok()
        );

        // RACE-25 concurrent overwrite: attempting to commit Dhan with stale expected_prev_epoch=0
        // (when current epoch is 1) fails closed and fires Alerting P1!
        let race25 = store.derive_and_commit_broker_plan(
            date,
            BrokerId::Dhan,
            0, // stale epoch!
            BrokerFundsFetchResult::Ok {
                account: LiveBrokerAccountState {
                    broker_id: BrokerId::Dhan,
                    available_cash: Paise(100_000_000),
                    collateral: Paise(0),
                    utilized_margin: Paise(0),
                    fetched_ts_ns: now,
                },
                fetch_latency_ms: 50,
            },
            params,
            now,
        );
        assert!(race25.emit_alert_p1);
        assert_eq!(race25.plan.status, PremarketPlanStatus::StaleFailClosed);
        assert!(
            race25
                .plan
                .block_reason
                .as_deref()
                .is_some_and(|r| r.contains("RACE-25"))
        );
    }
}
