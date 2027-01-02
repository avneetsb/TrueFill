//! SEBI `OTR 35:1` Hard Pre-Trade Brake & Exchange Options `±40% LTP / ±₹20` Exemption Tracker
//! (`tf-p2-f12-t5`, `oms_otr_and_slippage_guards` parity, `ARCH-01` pure deterministic).
//!
//! Tracks integer `(orders + modifies + cancels) / max(trades, 1)` scaled in basis points
//! (`1:1 = 100`, `25:1 = 2_500`, `35:1 = 3_500` — or equivalently `otr_ratio_bps` where
//! `100 bps = 1:1`, matching `NUMERIC(10,2)` two-decimal OTR precision with zero floats):
//! - `>= 25:1` (`2_500`): emit Alerting `P2` warning & disable speculative chase Step 2
//! - `>= 35:1` (`3_500`): hard brake (`Throttled` / `Halted`) blocking all new entries and
//!   non-essential modifies while preserving `RiskReducing`, `EmergencyFlatten`, and Disaster SL-L cancels.
//! - Options exemption: orders outside `±40%` of LTP (or outside `±₹20` when `LTP <= ₹50`) are
//!   excluded from penalty OTR accounting strictly per NSE/BSE circulars.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentKey, OrderIntent, Price, Segment};

/// OTR warning threshold (`25.00:1`, scaled ×100 -> `2_500`).
pub const OTR_WARN_RATIO_X100: u64 = 2_500;
/// OTR hard brake threshold (`35.00:1`, scaled ×100 -> `3_500`; wide margin below NSE `50:1` penalty).
pub const OTR_HARD_BRAKE_RATIO_X100: u64 = 3_500;
/// Low-premium option threshold (`₹50.00 = 500_000` in `1e-4` INR).
pub const OPTION_LOW_PREMIUM_THRESHOLD_1E4: i64 = 500_000;
/// Flat exemption band for options with `LTP <= ₹50` (`₹20.00 = 200_000` in `1e-4` INR).
pub const OPTION_LOW_PREMIUM_EXEMPT_BAND_1E4: i64 = 200_000;
/// Percentage exemption band for options with `LTP > ₹50` (`40% = 4_000 bps`).
pub const OPTION_PERCENT_EXEMPT_BAND_BPS: i128 = 4_000;

/// Kind of order wire action evaluated against the SEBI OTR brake.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OtrActionKind {
    /// New order submission.
    NewOrder,
    /// Price/qty modification (e.g. chase ladder).
    Modify,
    /// Order cancellation.
    Cancel,
    /// Protective Disaster SL-L cancellation (always exempt from OTR blocking).
    DisasterSlCancel,
}

/// Current status of an instrument's OTR guard (`oms_otr_and_slippage_guards`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OtrGuardStatus {
    /// Normal (`< 25:1`).
    #[default]
    Normal,
    /// Warning (`>= 25:1 && < 35:1`): emit Alerting `P2` & disable speculative chase Step 2.
    WarnP2,
    /// Hard brake tripped (`>= 35:1`): block new entries & non-essential modifies.
    Halted,
}

/// Per-instrument intraday OTR counters (zero floats).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtrCounters {
    /// Total non-exempt new orders sent.
    pub orders_sent: u64,
    /// Total non-exempt modifies sent.
    pub modifies_sent: u64,
    /// Total non-exempt cancels sent.
    pub cancels_sent: u64,
    /// Total trades filled (`denominator = max(trades_filled, 1)`).
    pub trades_filled: u64,
    /// Qualifying options orders excluded under NSE `±40% / ±₹20` circular exemption.
    pub options_exempt_hits: u64,
    /// Effective OTR ratio ×100 (`3_500 = 35.00:1`).
    pub effective_otr_x100: u64,
    /// Raw OTR ratio ×100 including exempt orders.
    pub raw_otr_x100: u64,
    /// Current guard state.
    pub status: OtrGuardStatus,
}

impl OtrCounters {
    /// Recompute exact integer `effective_otr_x100`, `raw_otr_x100`, and `status`.
    pub fn recompute(&mut self) {
        let denom = self.trades_filled.max(1);
        let eff_num = self
            .orders_sent
            .saturating_add(self.modifies_sent)
            .saturating_add(self.cancels_sent);
        let raw_num = eff_num.saturating_add(self.options_exempt_hits);
        self.effective_otr_x100 = eff_num.saturating_mul(100) / denom;
        self.raw_otr_x100 = raw_num.saturating_mul(100) / denom;
        self.status = if self.effective_otr_x100 >= OTR_HARD_BRAKE_RATIO_X100 {
            OtrGuardStatus::Halted
        } else if self.effective_otr_x100 >= OTR_WARN_RATIO_X100 {
            OtrGuardStatus::WarnP2
        } else {
            OtrGuardStatus::Normal
        };
    }
}

/// Decision returned by [`OtrBrake::check_order_action`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OtrDecision {
    /// Action allowed cleanly (`status = Normal`).
    Allow {
        /// Current effective OTR ×100.
        effective_otr_x100: u64,
        /// True when speculative chase Step 2 remains enabled (`< 25:1`).
        allow_chase_step2: bool,
    },
    /// Action allowed with Alerting `P2` warning (`>= 25:1`); speculative chase Step 2 disabled.
    AllowWithP2Warn {
        /// Current effective OTR ×100.
        effective_otr_x100: u64,
        /// Always `false` at `>= 25:1`.
        allow_chase_step2: bool,
    },
    /// Action exempt (`RiskReducing`, `EmergencyFlatten`, `DisasterSlCancel`, or deep-limit option).
    AllowExempt {
        /// Current effective OTR ×100.
        effective_otr_x100: u64,
        /// True if counted as an exchange options `±40% / ±₹20` exemption.
        is_options_band_exempt: bool,
    },
    /// Hard brake (`>= 35:1`) blocks non-exit entries and non-essential modifies (emit Alerting `P1`).
    BlockOtrHardBrake {
        /// Projected or current effective OTR ×100.
        effective_otr_x100: u64,
    },
}

/// Check NSE/BSE options OTR exemption: deep-limit options order strictly outside `±40%` of LTP
/// (or strictly outside `±₹20` when `LTP <= ₹50`).
#[must_use]
pub const fn is_options_otr_exempt(
    segment: Segment,
    ltp_1e4: Price,
    order_limit_1e4: Price,
) -> bool {
    if !matches!(segment, Segment::Opt) || ltp_1e4.0 <= 0 || order_limit_1e4.0 <= 0 {
        return false;
    }
    let diff = (order_limit_1e4.0 as i128 - ltp_1e4.0 as i128).abs();
    if ltp_1e4.0 <= OPTION_LOW_PREMIUM_THRESHOLD_1E4 {
        diff > OPTION_LOW_PREMIUM_EXEMPT_BAND_1E4 as i128
    } else {
        let band = (ltp_1e4.0 as i128 * OPTION_PERCENT_EXEMPT_BAND_BPS) / 10_000_i128;
        diff > band
    }
}

/// Pure deterministic SEBI `OTR 35:1` hard brake & options exemption tracker (`ARCH-01`).
#[derive(Clone, Debug, Default)]
pub struct OtrBrake {
    counters: BTreeMap<(u8, InstrumentKey), OtrCounters>,
    warn_x100: u64,
    halt_x100: u64,
}

impl OtrBrake {
    /// Create a brake with canonical thresholds (`25:1` warn, `35:1` hard halt).
    #[must_use]
    pub fn new() -> Self {
        Self {
            counters: BTreeMap::new(),
            warn_x100: OTR_WARN_RATIO_X100,
            halt_x100: OTR_HARD_BRAKE_RATIO_X100,
        }
    }

    /// Create a brake with custom thresholds capped at SEBI `35:1`.
    #[must_use]
    pub fn with_thresholds(warn_x100: u64, halt_x100: u64) -> Self {
        let capped_halt = halt_x100.clamp(100, OTR_HARD_BRAKE_RATIO_X100);
        let capped_warn = warn_x100.min(capped_halt);
        Self {
            counters: BTreeMap::new(),
            warn_x100: capped_warn,
            halt_x100: capped_halt,
        }
    }

    /// Synchronously check whether an order action is permitted before dispatch.
    ///
    /// - `RiskReducing`, `EmergencyFlatten`, and `DisasterSlCancel` are ALWAYS permitted.
    /// - Qualifying options outside `±40% LTP / ±₹20` are counted as exempt (`AllowExempt`).
    /// - Projected `>= 35:1` blocks new entries & non-essential modifies (`BlockOtrHardBrake`).
    /// - `>= 25:1` allows with `P2` warning and disables speculative chase Step 2.
    #[allow(clippy::too_many_arguments)]
    pub fn check_order_action(
        &self,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
        segment: Segment,
        intent: OrderIntent,
        action: OtrActionKind,
        ltp_1e4: Price,
        order_limit_1e4: Price,
    ) -> OtrDecision {
        let cur = self
            .counters
            .get(&(broker_id as u8, instrument_key))
            .copied()
            .unwrap_or_default();

        if !intent.increases_risk() || action == OtrActionKind::DisasterSlCancel {
            return OtrDecision::AllowExempt {
                effective_otr_x100: cur.effective_otr_x100,
                is_options_band_exempt: false,
            };
        }

        if is_options_otr_exempt(segment, ltp_1e4, order_limit_1e4) {
            return OtrDecision::AllowExempt {
                effective_otr_x100: cur.effective_otr_x100,
                is_options_band_exempt: true,
            };
        }

        // Check projected OTR if this action were sent now.
        let denom = cur.trades_filled.max(1);
        let projected_num = cur
            .orders_sent
            .saturating_add(cur.modifies_sent)
            .saturating_add(cur.cancels_sent)
            .saturating_add(1);
        let projected_x100 = projected_num.saturating_mul(100) / denom;

        if cur.effective_otr_x100 >= self.halt_x100 || projected_x100 > self.halt_x100 {
            return OtrDecision::BlockOtrHardBrake {
                effective_otr_x100: projected_x100.max(cur.effective_otr_x100),
            };
        }

        if projected_x100 >= self.warn_x100 {
            return OtrDecision::AllowWithP2Warn {
                effective_otr_x100: projected_x100,
                allow_chase_step2: false,
            };
        }

        OtrDecision::Allow {
            effective_otr_x100: projected_x100,
            allow_chase_step2: true,
        }
    }

    /// Record a dispatched order/modify/cancel action into intraday counters.
    #[allow(clippy::too_many_arguments)]
    pub fn record_action(
        &mut self,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
        segment: Segment,
        action: OtrActionKind,
        ltp_1e4: Price,
        order_limit_1e4: Price,
    ) -> OtrCounters {
        let entry = self
            .counters
            .entry((broker_id as u8, instrument_key))
            .or_default();
        if action != OtrActionKind::DisasterSlCancel
            && is_options_otr_exempt(segment, ltp_1e4, order_limit_1e4)
        {
            entry.options_exempt_hits = entry.options_exempt_hits.saturating_add(1);
        } else {
            match action {
                OtrActionKind::NewOrder => {
                    entry.orders_sent = entry.orders_sent.saturating_add(1);
                }
                OtrActionKind::Modify => {
                    entry.modifies_sent = entry.modifies_sent.saturating_add(1);
                }
                OtrActionKind::Cancel | OtrActionKind::DisasterSlCancel => {
                    entry.cancels_sent = entry.cancels_sent.saturating_add(1);
                }
            }
        }
        entry.recompute();
        *entry
    }

    /// Record executed trade fills (increases denominator, easing OTR cleanly).
    pub fn record_trade_fill(
        &mut self,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
        trade_count: u64,
    ) -> OtrCounters {
        let entry = self
            .counters
            .entry((broker_id as u8, instrument_key))
            .or_default();
        entry.trades_filled = entry.trades_filled.saturating_add(trade_count.max(1));
        entry.recompute();
        *entry
    }

    /// Inspect current counters for `(broker_id, instrument_key)`.
    #[must_use]
    pub fn counters(&self, broker_id: BrokerId, instrument_key: InstrumentKey) -> OtrCounters {
        self.counters
            .get(&(broker_id as u8, instrument_key))
            .copied()
            .unwrap_or_default()
    }

    /// Iterate all tracked instrument OTR snapshots in deterministic order.
    pub fn all_counters(&self) -> impl Iterator<Item = ((u8, InstrumentKey), &OtrCounters)> {
        self.counters.iter().map(|(&k, v)| (k, v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_25_to_1_p2_warn_35_to_1_hard_brake_exits_exempt_and_options_bands() {
        let mut brake = OtrBrake::new();
        let inst = InstrumentKey(505);

        // Deep-limit option exemptions:
        // (a) LTP = ₹100.00 (1_000_000): ±40% band = [₹60, ₹140]. Limit ₹59.00 is EXEMPT; ₹65.00 is NOT.
        assert!(is_options_otr_exempt(
            Segment::Opt,
            Price(1_000_000),
            Price(590_000)
        ));
        assert!(!is_options_otr_exempt(
            Segment::Opt,
            Price(1_000_000),
            Price(650_000)
        ));
        // (b) Low-premium LTP = ₹30.00 (300_000 <= ₹50): ±₹20 band = [₹10, ₹50]. Limit ₹51.00 is EXEMPT!
        assert!(is_options_otr_exempt(
            Segment::Opt,
            Price(300_000),
            Price(510_000)
        ));
        assert!(!is_options_otr_exempt(
            Segment::Opt,
            Price(300_000),
            Price(450_000)
        ));
        // Equity orders never receive options OTR exemption.
        assert!(!is_options_otr_exempt(
            Segment::Eq,
            Price(1_000_000),
            Price(500_000)
        ));

        // 1 filled trade + 24 non-exempt actions -> 24:1 normal, 25th triggers P2 warn + disables chase Step 2.
        brake.record_trade_fill(BrokerId::Dhan, inst, 1);
        for _ in 0..24 {
            brake.record_action(
                BrokerId::Dhan,
                inst,
                Segment::Opt,
                OtrActionKind::Modify,
                Price(1_000_000),
                Price(1_005_000),
            );
        }
        assert_eq!(
            brake.check_order_action(
                BrokerId::Dhan,
                inst,
                Segment::Opt,
                OrderIntent::Opening,
                OtrActionKind::NewOrder,
                Price(1_000_000),
                Price(1_005_000),
            ),
            OtrDecision::AllowWithP2Warn {
                effective_otr_x100: 2_500,
                allow_chase_step2: false,
            }
        );

        // Exempt deep-limit options orders do NOT push effective OTR up.
        for _ in 0..20 {
            brake.record_action(
                BrokerId::Dhan,
                inst,
                Segment::Opt,
                OtrActionKind::NewOrder,
                Price(1_000_000),
                Price(400_000), // outside ±40%
            );
        }
        let c = brake.counters(BrokerId::Dhan, inst);
        assert_eq!(c.options_exempt_hits, 20);
        assert_eq!(c.effective_otr_x100, 2_400);

        // Push non-exempt count to 35 -> OTR 35:1 hard brake trips!
        for _ in 0..11 {
            brake.record_action(
                BrokerId::Dhan,
                inst,
                Segment::Opt,
                OtrActionKind::Modify,
                Price(1_000_000),
                Price(1_005_000),
            );
        }
        assert_eq!(
            brake.counters(BrokerId::Dhan, inst).status,
            OtrGuardStatus::Halted
        );

        // New Opening entry is BLOCKED!
        assert!(matches!(
            brake.check_order_action(
                BrokerId::Dhan,
                inst,
                Segment::Opt,
                OrderIntent::Opening,
                OtrActionKind::NewOrder,
                Price(1_000_000),
                Price(1_005_000),
            ),
            OtrDecision::BlockOtrHardBrake { .. }
        ));

        // RiskReducing, EmergencyFlatten, and DisasterSlCancel remain ALWAYS EXEMPT!
        assert!(matches!(
            brake.check_order_action(
                BrokerId::Dhan,
                inst,
                Segment::Opt,
                OrderIntent::RiskReducing,
                OtrActionKind::NewOrder,
                Price(1_000_000),
                Price(1_005_000),
            ),
            OtrDecision::AllowExempt { .. }
        ));
        assert!(matches!(
            brake.check_order_action(
                BrokerId::Dhan,
                inst,
                Segment::Opt,
                OrderIntent::EmergencyFlatten,
                OtrActionKind::Modify,
                Price(1_000_000),
                Price(1_005_000),
            ),
            OtrDecision::AllowExempt { .. }
        ));
        assert!(matches!(
            brake.check_order_action(
                BrokerId::Dhan,
                inst,
                Segment::Opt,
                OrderIntent::Opening,
                OtrActionKind::DisasterSlCancel,
                Price(1_000_000),
                Price(1_005_000),
            ),
            OtrDecision::AllowExempt { .. }
        ));
    }
}
