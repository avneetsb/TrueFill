//! Unified Multi-Broker Rate-Limit Simulator (`tf-p2-f13-t7`, `m0024`
//! `rate_limit_simulation_profiles` & `rate_limit_audit_snapshots`).
//!
//! Enforces one identical deterministic rate-limit + `OTR 35:1` governor across Zerodha, Dhan,
//! and Fyers in all 4 run modes (`BACKTEST`, `ML_TRAIN`, `PAPER`, `LIVE`) using solely
//! deterministic kernel nanosecond timestamps (zero `std::time::Instant` on the hot path):
//! - Strictly `< 10 orders/s` hard SEBI retail-algo ceiling (`8/s` standard + `2/s` emergency reserve)
//! - `80%` window utilization 3-strike cool-off guard blocking non-risk-reducing entries
//! - Integrated `OTR 35:1` hard brake from `tf_oms::otr_brake`
//! - Dedicated emergency priority reserve for `RiskReducing` / `EmergencyFlatten` exits.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentKey, OrderIntent, Price, Segment};
use tf_oms::otr_brake::OtrActionKind;
use tf_oms::rate_limit_hook::{
    OmsRateLimitHook, RateLimitAuditSnapshot, RateLimitHookDecision, RateLimitRunMode,
};

/// Broker rate-limit profile matching `m0024` `rate_limit_simulation_profiles`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateLimitSimulationProfile {
    /// Profile identifier (e.g. `"dhan-sebi-default"`).
    pub profile_id: String,
    /// Owning broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Hard orders/sec ceiling (`<= 10` per SEBI; operational standard `8/s` + `2/s` reserve).
    pub orders_per_sec_cap: u16,
    /// OTR hard brake cap (`<= 35`).
    pub otr_ratio_cap: u16,
    /// Burst capacity (`<= orders_per_sec_cap`).
    pub burst_limit: u16,
    /// Utilization percentage triggering a strike (`80`).
    pub strike_warn_pct: u16,
    /// Consecutive strikes triggering cool-off (`3`).
    pub strike_max_count: u8,
}

impl RateLimitSimulationProfile {
    /// Default SEBI-compliant profile for `broker_id` (`8+2 = 10/s` cap, `35:1` OTR, `80%` 3-strike).
    #[must_use]
    pub fn default_for_broker(broker_id: BrokerId) -> Self {
        let profile_id = match broker_id {
            BrokerId::Dhan => "dhan-sebi-retail-algo-v1",
            BrokerId::Zerodha => "zerodha-sebi-retail-algo-v1",
            BrokerId::Fyers => "fyers-sebi-retail-algo-v1",
            BrokerId::Sim => "sim-sebi-retail-algo-v1",
        };
        Self {
            profile_id: profile_id.to_string(),
            broker_id,
            orders_per_sec_cap: 10,
            otr_ratio_cap: 35,
            burst_limit: 8,
            strike_warn_pct: 80,
            strike_max_count: 3,
        }
    }

    /// Validate SQL `CHECK` invariants (`orders_per_sec_cap <= 10`, `otr_ratio_cap <= 35`,
    /// `strike_warn_pct == 80`, `strike_max_count == 3`).
    #[must_use]
    pub const fn is_valid(&self) -> bool {
        self.orders_per_sec_cap > 0
            && self.orders_per_sec_cap <= 10
            && self.otr_ratio_cap > 0
            && self.otr_ratio_cap <= 35
            && self.strike_warn_pct == 80
            && self.strike_max_count == 3
    }
}

/// Shared Zerodha/Dhan/Fyers deterministic rate-limit + `OTR 35:1` governor wired identically
/// into `Backtest`, `MlTrain`, `Paper`, and `Live`.
#[derive(Clone, Debug)]
pub struct UnifiedRateLimitGovernor {
    run_mode: RateLimitRunMode,
    profiles: BTreeMap<u8, RateLimitSimulationProfile>,
    hooks: BTreeMap<u8, OmsRateLimitHook>,
    audit_snapshots: Vec<RateLimitAuditSnapshot>,
}

impl UnifiedRateLimitGovernor {
    /// Construct a governor for `run_mode` seeded with default SEBI-compliant profiles across
    /// all 3 segment-locked brokers (`Dhan`, `Zerodha`, `Fyers`).
    #[must_use]
    pub fn new(run_mode: RateLimitRunMode, initial_ts_ns: i64) -> Self {
        let mut profiles = BTreeMap::new();
        let mut hooks = BTreeMap::new();
        for broker in [BrokerId::Dhan, BrokerId::Zerodha, BrokerId::Fyers] {
            profiles.insert(
                broker as u8,
                RateLimitSimulationProfile::default_for_broker(broker),
            );
            hooks.insert(
                broker as u8,
                OmsRateLimitHook::new(run_mode, broker, initial_ts_ns),
            );
        }
        Self {
            run_mode,
            profiles,
            hooks,
            audit_snapshots: Vec::new(),
        }
    }

    /// Active run mode (`BACKTEST`, `ML_TRAIN`, `PAPER`, `LIVE`).
    #[must_use]
    pub const fn run_mode(&self) -> RateLimitRunMode {
        self.run_mode
    }

    /// Inspect the active profile for `broker_id`.
    #[must_use]
    pub fn profile(&self, broker_id: BrokerId) -> Option<&RateLimitSimulationProfile> {
        self.profiles.get(&(broker_id as u8))
    }

    /// Evaluate and consume a rate-limit + OTR token for `broker_id` at deterministic `now_ns`,
    /// recording any completed 1-second window into `audit_snapshots`.
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_dispatch(
        &mut self,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
        segment: Segment,
        intent: OrderIntent,
        action: OtrActionKind,
        ltp_1e4: Price,
        order_limit_1e4: Price,
        now_ns: i64,
    ) -> RateLimitHookDecision {
        let hook = self
            .hooks
            .entry(broker_id as u8)
            .or_insert_with(|| OmsRateLimitHook::new(self.run_mode, broker_id, now_ns));
        let (decision, maybe_snap) = hook.check_and_consume(
            instrument_key,
            segment,
            intent,
            action,
            ltp_1e4,
            order_limit_1e4,
            now_ns,
        );
        if let Some(snap) = maybe_snap {
            self.audit_snapshots.push(snap);
        }
        decision
    }

    /// Record executed trade fills for OTR denominator accounting.
    pub fn record_trade_fill(
        &mut self,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
        trade_count: u64,
    ) {
        if let Some(hook) = self.hooks.get_mut(&(broker_id as u8)) {
            let _ = hook
                .otr
                .record_trade_fill(broker_id, instrument_key, trade_count);
        }
    }

    /// Drain or inspect persisted rolling `rate_limit_audit_snapshots`.
    #[must_use]
    pub fn audit_snapshots(&self) -> &[RateLimitAuditSnapshot] {
        &self.audit_snapshots
    }

    /// Current strike count (`0..=3`) for `broker_id`.
    #[must_use]
    pub fn broker_strike_count(&self, broker_id: BrokerId) -> u8 {
        self.hooks
            .get(&(broker_id as u8))
            .map_or(0, OmsRateLimitHook::strike_count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_identical_three_broker_rate_limits_and_audit_snapshots_across_all_4_modes() {
        let t0 = 50_000_000_000_i64;
        let inst = InstrumentKey(404);

        let mut mode_digests = Vec::new();
        for mode in [
            RateLimitRunMode::Backtest,
            RateLimitRunMode::MlTrain,
            RateLimitRunMode::Paper,
            RateLimitRunMode::Live,
        ] {
            let mut gov = UnifiedRateLimitGovernor::new(mode, t0);
            for b in [BrokerId::Dhan, BrokerId::Zerodha, BrokerId::Fyers] {
                assert!(gov.profile(b).expect("profile").is_valid());
            }

            // Trigger 3 consecutive >=80% utilization seconds on Fyers (7/8 orders/sec).
            for sec in 0..3_i64 {
                let base = t0 + sec * 1_000_000_000;
                for i in 0..7_i64 {
                    let dec = gov.evaluate_dispatch(
                        BrokerId::Fyers,
                        inst,
                        Segment::Com,
                        OrderIntent::Opening,
                        OtrActionKind::NewOrder,
                        Price(6_000_000),
                        Price(6_010_000),
                        base + i * 1_000,
                    );
                    assert!(matches!(dec, RateLimitHookDecision::Allow { .. }));
                }
            }

            // Second 3 rolls window #3 -> Fyers enters 3-strike cool-off while Dhan stays healthy!
            let fyers_blocked = gov.evaluate_dispatch(
                BrokerId::Fyers,
                inst,
                Segment::Com,
                OrderIntent::Opening,
                OtrActionKind::NewOrder,
                Price(6_000_000),
                Price(6_010_000),
                t0 + 3_000_000_000,
            );
            assert!(matches!(
                fyers_blocked,
                RateLimitHookDecision::BlockThreeStrikeCoolOff { .. }
            ));

            // EmergencyFlatten on Fyers STILL gets emergency reserve!
            let fyers_exit = gov.evaluate_dispatch(
                BrokerId::Fyers,
                inst,
                Segment::Com,
                OrderIntent::EmergencyFlatten,
                OtrActionKind::NewOrder,
                Price(6_000_000),
                Price(6_010_000),
                t0 + 3_001_000_000,
            );
            assert!(matches!(
                fyers_exit,
                RateLimitHookDecision::AllowEmergencyReserve { .. }
            ));

            // Dhan remains completely unaffected by Fyers's 3-strike cool-off!
            let dhan_ok = gov.evaluate_dispatch(
                BrokerId::Dhan,
                inst,
                Segment::Opt,
                OrderIntent::Opening,
                OtrActionKind::NewOrder,
                Price(2_000_000),
                Price(2_005_000),
                t0 + 3_002_000_000,
            );
            assert!(matches!(dhan_ok, RateLimitHookDecision::Allow { .. }));

            assert_eq!(gov.broker_strike_count(BrokerId::Fyers), 3);
            assert_eq!(gov.broker_strike_count(BrokerId::Dhan), 0);
            assert!(gov.audit_snapshots().iter().any(|s| s.cool_off_entered));
            assert!(gov.audit_snapshots().iter().all(|s| s.run_mode == mode));

            let counts: Vec<(u32, u8, bool)> = gov
                .audit_snapshots()
                .iter()
                .map(|s| (s.tokens_consumed, s.strike_count, s.cool_off_entered))
                .collect();
            mode_digests.push(counts);
        }

        // Backtest, MlTrain, Paper, and Live produce bit-exact identical throttle telemetry!
        assert!(mode_digests.windows(2).all(|w| w[0] == w[1]));
    }
}
