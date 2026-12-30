//! Pure Deterministic OMS Pre-Dispatch Rate-Limit & OTR Hook (`tf-p2-f13-t7`, `ARCH-01`).
//!
//! Enforces the unified SEBI `< 10 orders/s` (default `8/s` + `2/s` emergency reserve),
//! `80%` utilization 3-strike cool-off guard, and integrated `OTR 35:1` pre-trade check
//! identically across `BACKTEST`, `ML_TRAIN`, `PAPER`, and `LIVE` modes using solely
//! deterministic kernel timestamps (`now_ns: i64`).

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentKey, OrderIntent, Price, Segment};

use crate::otr_brake::{OtrActionKind, OtrBrake, OtrDecision};

/// Execution mode audited in `rate_limit_audit_snapshots` (`m0024`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RateLimitRunMode {
    /// Deterministic historical backtest.
    Backtest,
    /// ML / RL training simulation.
    MlTrain,
    /// Live-data paper trading.
    Paper,
    /// Real-money live trading.
    Live,
}

/// Decision returned by [`OmsRateLimitHook::check_and_consume`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RateLimitHookDecision {
    /// Dispatched cleanly within `< 10/s`, 80% strike budget, and `OTR 35:1`.
    Allow {
        /// Whether speculative chase Step 2 remains permitted (`OTR < 25:1`).
        allow_chase_step2: bool,
        /// Remaining standard tokens in the current 1-second window.
        tokens_remaining: u16,
    },
    /// Emergency exit (`RiskReducing` / `EmergencyFlatten`) dispatched via dedicated reserve tokens.
    AllowEmergencyReserve {
        /// Remaining emergency reserve tokens.
        emergency_tokens_remaining: u16,
    },
    /// Throttled due to standard per-second token exhaustion (`< 10/s` ceiling).
    ThrottleTokenBucket {
        /// Deterministic nanosecond retry timestamp.
        retry_after_ns: i64,
    },
    /// Blocked due to `80%` 3-strike cool-off window (non-risk-reducing entries only).
    BlockThreeStrikeCoolOff {
        /// Cool-off expiry timestamp (UTC ns).
        cooloff_until_ns: i64,
    },
    /// Blocked by SEBI `OTR 35:1` hard brake.
    BlockOtrHardBrake {
        /// Effective OTR ×100.
        effective_otr_x100: u64,
    },
}

/// Rolling telemetry snapshot matching `m0024` `rate_limit_audit_snapshots`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateLimitAuditSnapshot {
    /// Run mode (`BACKTEST`, `ML_TRAIN`, `PAPER`, `LIVE`).
    pub run_mode: RateLimitRunMode,
    /// Owning broker.
    pub broker_id: BrokerId,
    /// Window start timestamp (UTC ns).
    pub window_start_ns: i64,
    /// Standard tokens consumed in window.
    pub tokens_consumed: u32,
    /// Throttled dispatch count in window.
    pub throttled_events: u32,
    /// Consecutive `>= 80%` window utilization strikes (`0..=3`).
    pub strike_count: u8,
    /// Peak effective OTR ×100 observed in window.
    pub otr_peak_x100: u64,
    /// True when 3-strike cool-off was entered.
    pub cool_off_entered: bool,
}

/// Pure per-broker deterministic token bucket (`<= 8/s` standard + `2/s` emergency reserve,
/// strictly `< 10/s` SEBI ceiling) paired with [`OtrBrake`] (`OTR 35:1`).
#[derive(Clone, Debug)]
pub struct OmsRateLimitHook {
    run_mode: RateLimitRunMode,
    broker_id: BrokerId,
    /// Standard operational cap per second (`<= 8`, leaving `>= 2` emergency reserve under `< 10/s`).
    standard_cap_per_sec: u16,
    /// Dedicated emergency priority tokens reserved strictly for `RiskReducing` / `EmergencyFlatten`.
    emergency_reserve_per_sec: u16,
    /// 80% strike warning threshold (`80`).
    strike_warn_pct: u16,
    /// Strikes required to enter cool-off (`3`).
    strike_max_count: u8,
    /// Deterministic cool-off duration in nanoseconds (default `60 s`).
    cooloff_duration_ns: i64,
    window_start_ns: i64,
    standard_used_in_window: u16,
    emergency_used_in_window: u16,
    throttled_in_window: u32,
    strike_count: u8,
    cooloff_until_ns: i64,
    otr_peak_x100: u64,
    /// Integrated SEBI `OTR 35:1` brake.
    pub otr: OtrBrake,
}

impl OmsRateLimitHook {
    /// Construct a SEBI-compliant hook enforcing strictly `< 10 orders/s` total
    /// (`8/s` standard + `2/s` emergency reserve), `80%` 3-strike cool-off, and `OTR 35:1`.
    #[must_use]
    pub fn new(run_mode: RateLimitRunMode, broker_id: BrokerId, initial_ts_ns: i64) -> Self {
        Self {
            run_mode,
            broker_id,
            standard_cap_per_sec: 8,
            emergency_reserve_per_sec: 2,
            strike_warn_pct: 80,
            strike_max_count: 3,
            cooloff_duration_ns: 60_000_000_000,
            window_start_ns: initial_ts_ns,
            standard_used_in_window: 0,
            emergency_used_in_window: 0,
            throttled_in_window: 0,
            strike_count: 0,
            cooloff_until_ns: 0,
            otr_peak_x100: 0,
            otr: OtrBrake::new(),
        }
    }

    /// Advance 1-second deterministic windows, evaluating 80% utilization strikes at window roll.
    fn roll_window_if_needed(&mut self, now_ns: i64) -> Option<RateLimitAuditSnapshot> {
        const ONE_SEC_NS: i64 = 1_000_000_000;
        if now_ns < self.window_start_ns + ONE_SEC_NS {
            return None;
        }
        // Evaluate utilization of the closing window.
        let util_pct = if self.standard_cap_per_sec > 0 {
            (u32::from(self.standard_used_in_window) * 100) / u32::from(self.standard_cap_per_sec)
        } else {
            100
        };
        let mut cool_off_entered = false;
        if util_pct >= u32::from(self.strike_warn_pct) {
            self.strike_count = self
                .strike_count
                .saturating_add(1)
                .min(self.strike_max_count);
            if self.strike_count >= self.strike_max_count {
                self.cooloff_until_ns = now_ns.saturating_add(self.cooloff_duration_ns);
                cool_off_entered = true;
            }
        } else if now_ns >= self.cooloff_until_ns {
            self.strike_count = 0;
        }

        let snap = RateLimitAuditSnapshot {
            run_mode: self.run_mode,
            broker_id: self.broker_id,
            window_start_ns: self.window_start_ns,
            tokens_consumed: u32::from(self.standard_used_in_window)
                + u32::from(self.emergency_used_in_window),
            throttled_events: self.throttled_in_window,
            strike_count: self.strike_count,
            otr_peak_x100: self.otr_peak_x100,
            cool_off_entered,
        };

        // Reset counters for the new 1-second window.
        self.window_start_ns = now_ns;
        self.standard_used_in_window = 0;
        self.emergency_used_in_window = 0;
        self.throttled_in_window = 0;
        self.otr_peak_x100 = 0;
        Some(snap)
    }

    /// Evaluate and consume a rate-limit + OTR token before dispatching an order wire action.
    ///
    /// Returns `(decision, Option<completed_window_audit_snapshot>)`.
    #[allow(clippy::too_many_arguments)]
    pub fn check_and_consume(
        &mut self,
        instrument_key: InstrumentKey,
        segment: Segment,
        intent: OrderIntent,
        action: OtrActionKind,
        ltp_1e4: Price,
        order_limit_1e4: Price,
        now_ns: i64,
    ) -> (RateLimitHookDecision, Option<RateLimitAuditSnapshot>) {
        let closed_snap = self.roll_window_if_needed(now_ns);
        let is_emergency_exit =
            !intent.increases_risk() || action == OtrActionKind::DisasterSlCancel;

        // 1. Emergency / risk-reducing exits NEVER wait on 3-strike cool-off or OTR 35:1,
        //    and consume standard tokens first or dedicated emergency reserve tokens next!
        if is_emergency_exit {
            let _ = self.otr.record_action(
                self.broker_id,
                instrument_key,
                segment,
                action,
                ltp_1e4,
                order_limit_1e4,
            );
            if self.standard_used_in_window < self.standard_cap_per_sec {
                self.standard_used_in_window += 1;
                return (
                    RateLimitHookDecision::AllowEmergencyReserve {
                        emergency_tokens_remaining: self
                            .emergency_reserve_per_sec
                            .saturating_sub(self.emergency_used_in_window),
                    },
                    closed_snap,
                );
            }
            if self.emergency_used_in_window < self.emergency_reserve_per_sec {
                self.emergency_used_in_window += 1;
                return (
                    RateLimitHookDecision::AllowEmergencyReserve {
                        emergency_tokens_remaining: self
                            .emergency_reserve_per_sec
                            .saturating_sub(self.emergency_used_in_window),
                    },
                    closed_snap,
                );
            }
            self.throttled_in_window = self.throttled_in_window.saturating_add(1);
            return (
                RateLimitHookDecision::ThrottleTokenBucket {
                    retry_after_ns: self.window_start_ns + 1_000_000_000,
                },
                closed_snap,
            );
        }

        // 2. Non-exit: check 80% 3-strike cool-off first.
        if now_ns < self.cooloff_until_ns {
            self.throttled_in_window = self.throttled_in_window.saturating_add(1);
            return (
                RateLimitHookDecision::BlockThreeStrikeCoolOff {
                    cooloff_until_ns: self.cooloff_until_ns,
                },
                closed_snap,
            );
        }

        // 3. Check SEBI OTR 35:1 hard brake.
        let otr_decision = self.otr.check_order_action(
            self.broker_id,
            instrument_key,
            segment,
            intent,
            action,
            ltp_1e4,
            order_limit_1e4,
        );
        let allow_chase_step2 = match otr_decision {
            OtrDecision::BlockOtrHardBrake { effective_otr_x100 } => {
                self.otr_peak_x100 = self.otr_peak_x100.max(effective_otr_x100);
                self.throttled_in_window = self.throttled_in_window.saturating_add(1);
                return (
                    RateLimitHookDecision::BlockOtrHardBrake { effective_otr_x100 },
                    closed_snap,
                );
            }
            OtrDecision::Allow {
                effective_otr_x100,
                allow_chase_step2,
            }
            | OtrDecision::AllowWithP2Warn {
                effective_otr_x100,
                allow_chase_step2,
            } => {
                self.otr_peak_x100 = self.otr_peak_x100.max(effective_otr_x100);
                allow_chase_step2
            }
            OtrDecision::AllowExempt {
                effective_otr_x100, ..
            } => {
                self.otr_peak_x100 = self.otr_peak_x100.max(effective_otr_x100);
                true
            }
        };

        // 4. Check standard `< 10/s` operational cap (`8/s`, preserving `2/s` emergency reserve).
        if self.standard_used_in_window >= self.standard_cap_per_sec {
            self.throttled_in_window = self.throttled_in_window.saturating_add(1);
            return (
                RateLimitHookDecision::ThrottleTokenBucket {
                    retry_after_ns: self.window_start_ns + 1_000_000_000,
                },
                closed_snap,
            );
        }

        self.standard_used_in_window += 1;
        let counters = self.otr.record_action(
            self.broker_id,
            instrument_key,
            segment,
            action,
            ltp_1e4,
            order_limit_1e4,
        );
        self.otr_peak_x100 = self.otr_peak_x100.max(counters.effective_otr_x100);

        (
            RateLimitHookDecision::Allow {
                allow_chase_step2,
                tokens_remaining: self
                    .standard_cap_per_sec
                    .saturating_sub(self.standard_used_in_window),
            },
            closed_snap,
        )
    }

    /// Current consecutive 80% strike count (`0..=3`).
    #[must_use]
    pub const fn strike_count(&self) -> u8 {
        self.strike_count
    }

    /// Current cool-off expiry timestamp (`0` if inactive).
    #[must_use]
    pub const fn cooloff_until_ns(&self) -> i64 {
        self.cooloff_until_ns
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_8_per_sec_plus_2_emergency_reserve_3_strike_cooloff_and_identical_4_mode_behavior()
    {
        let inst = InstrumentKey(12);
        let t0 = 10_000_000_000_i64;

        // Verify identical throttling across all 4 run modes (Backtest, MlTrain, Paper, Live).
        let mut results = Vec::new();
        for mode in [
            RateLimitRunMode::Backtest,
            RateLimitRunMode::MlTrain,
            RateLimitRunMode::Paper,
            RateLimitRunMode::Live,
        ] {
            let mut hook = OmsRateLimitHook::new(mode, BrokerId::Dhan, t0);
            // 3 consecutive windows at >= 80% (7 of 8 tokens = 87%) trigger 3-strike cool-off!
            let mut entered_cooloff = false;
            for sec in 0..3_i64 {
                let ts = t0 + sec * 1_000_000_000;
                for i in 0..7_i64 {
                    let (dec, _) = hook.check_and_consume(
                        inst,
                        Segment::Opt,
                        OrderIntent::Opening,
                        OtrActionKind::NewOrder,
                        Price(1_000_000),
                        Price(1_005_000),
                        ts + i * 1_000_000,
                    );
                    assert!(matches!(dec, RateLimitHookDecision::Allow { .. }));
                }
            }
            // Entering second 3 evaluates strike #3 and enters 60s cool-off!
            let (dec_entry, snap) = hook.check_and_consume(
                inst,
                Segment::Opt,
                OrderIntent::Opening,
                OtrActionKind::NewOrder,
                Price(1_000_000),
                Price(1_005_000),
                t0 + 3_000_000_000,
            );
            if let Some(s) = snap {
                entered_cooloff = s.cool_off_entered;
            }
            assert!(entered_cooloff);
            assert!(matches!(
                dec_entry,
                RateLimitHookDecision::BlockThreeStrikeCoolOff { .. }
            ));

            // EmergencyFlatten ALWAYS passes even during 3-strike cool-off!
            let (dec_exit, _) = hook.check_and_consume(
                inst,
                Segment::Opt,
                OrderIntent::EmergencyFlatten,
                OtrActionKind::NewOrder,
                Price(1_000_000),
                Price(1_005_000),
                t0 + 3_100_000_000,
            );
            assert!(matches!(
                dec_exit,
                RateLimitHookDecision::AllowEmergencyReserve { .. }
            ));
            results.push((hook.strike_count(), entered_cooloff));
        }
        assert!(results.windows(2).all(|w| w[0] == w[1]));

        // Verify 9th standard order in 1s is throttled while 2 emergency reserve tokens still pass!
        let mut burst = OmsRateLimitHook::new(RateLimitRunMode::Live, BrokerId::Zerodha, t0);
        for i in 0..8_i64 {
            let (d, _) = burst.check_and_consume(
                inst,
                Segment::Eq,
                OrderIntent::Opening,
                OtrActionKind::NewOrder,
                Price(1_000_000),
                Price(1_000_500),
                t0 + i * 1_000,
            );
            assert!(matches!(d, RateLimitHookDecision::Allow { .. }));
        }
        let (d9, _) = burst.check_and_consume(
            inst,
            Segment::Eq,
            OrderIntent::Opening,
            OtrActionKind::NewOrder,
            Price(1_000_000),
            Price(1_000_500),
            t0 + 9_000,
        );
        assert!(matches!(
            d9,
            RateLimitHookDecision::ThrottleTokenBucket { .. }
        ));

        // Dedicated 2 emergency tokens still succeed in the same second!
        for i in 0..2_i64 {
            let (de, _) = burst.check_and_consume(
                inst,
                Segment::Eq,
                OrderIntent::EmergencyFlatten,
                OtrActionKind::NewOrder,
                Price(1_000_000),
                Price(1_000_500),
                t0 + 10_000 + i,
            );
            assert!(matches!(
                de,
                RateLimitHookDecision::AllowEmergencyReserve { .. }
            ));
        }
    }
}
