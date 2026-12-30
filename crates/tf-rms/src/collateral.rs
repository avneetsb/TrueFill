//! SEBI 50:50 cash-collateral rule & dual-truth broker margin reconciliation (`tf-p2-f2-t4`):
//! - `required_cash_half = (overnight_margin + 1) / 2` (exact integer ceiling)
//! - `effective_used = max(local, broker)` with `> 50%` glitch-discard (`anomaly_discarded`)
//!   and `> 5%` drift `P2` alert flag.

use serde::{Deserialize, Serialize};
use tf_core::Paise;

/// Threshold above which a broker margin spike/drop is discarded as an API glitch (`5_000 bps = 50%`).
pub const BROKER_GLITCH_DISCARD_BPS: u32 = 5_000;
/// Threshold above which local-vs-broker margin drift triggers a C12 `P2` alert (`500 bps = 5%`).
pub const MARGIN_DRIFT_P2_BPS: u32 = 500;

/// SEBI 50:50 cash-to-collateral evaluation result in exact paise.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollateralEvaluation {
    /// Minimum cash required under SEBI 50:50 (`(total_margin + 1) / 2`).
    pub required_cash_half: Paise,
    /// Cash shortfall (in paise) incurring overnight interest if `available_cash < required_cash_half`.
    pub cash_shortfall: Paise,
    /// Usable pledged collateral (capped at `available_cash` for 50:50 compliance).
    pub usable_collateral: Paise,
    /// Total compliant buying power (`available_cash + usable_collateral`).
    pub effective_buying_power: Paise,
    /// True when account satisfies SEBI 50:50 for `total_margin`.
    pub compliant: bool,
}

/// Evaluate exact SEBI 50:50 cash:collateral rule with zero floating-point math.
#[must_use]
pub const fn evaluate_sebi_50_50(
    total_margin_required: Paise,
    available_cash: Paise,
    pledged_collateral_after_haircut: Paise,
) -> CollateralEvaluation {
    let req = if total_margin_required.0 <= 0 {
        0
    } else {
        total_margin_required.0
    };
    let required_cash_half = (req + 1) / 2;
    let cash = if available_cash.0 < 0 {
        0
    } else {
        available_cash.0
    };
    let collat = if pledged_collateral_after_haircut.0 < 0 {
        0
    } else {
        pledged_collateral_after_haircut.0
    };
    let cash_shortfall = if cash < required_cash_half {
        required_cash_half - cash
    } else {
        0
    };
    let usable_collateral = if collat < cash { collat } else { cash };
    let effective_buying_power = cash.saturating_add(usable_collateral);
    let compliant = cash_shortfall == 0 && effective_buying_power >= req;

    CollateralEvaluation {
        required_cash_half: Paise(required_cash_half),
        cash_shortfall: Paise(cash_shortfall),
        usable_collateral: Paise(usable_collateral),
        effective_buying_power: Paise(effective_buying_power),
        compliant,
    }
}

/// Dual-truth reconciliation between local SPAN and broker-reported utilized margin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DualTruthMarginSync {
    /// Effective conservative used margin (`max(local, broker)` unless glitch-discarded).
    pub effective_used: Paise,
    /// Observed relative drift in integer basis points.
    pub drift_bps: u32,
    /// True when broker figure differed by `> 50%` and was discarded as an API glitch.
    pub anomaly_discarded: bool,
    /// True when non-glitch drift exceeded `5%` (`500 bps`) requiring a C12 `P2` alert.
    pub emit_p2_drift_alert: bool,
}

/// Reconcile local SPAN used margin against broker-reported margin safely.
#[must_use]
pub const fn reconcile_dual_truth_margin(
    local_used: Paise,
    broker_used: Paise,
) -> DualTruthMarginSync {
    let l = if local_used.0 < 0 { 0 } else { local_used.0 };
    let b = if broker_used.0 < 0 { 0 } else { broker_used.0 };
    let diff = if l >= b { l - b } else { b - l };
    let denom = if l > 0 {
        l
    } else if b > 0 {
        b
    } else {
        1
    };
    let drift_bps = ((diff as u128 * 10_000) / denom as u128) as u32;

    if l > 0 && drift_bps > BROKER_GLITCH_DISCARD_BPS {
        return DualTruthMarginSync {
            effective_used: Paise(l),
            drift_bps,
            anomaly_discarded: true,
            emit_p2_drift_alert: true,
        };
    }

    let effective = if l >= b { l } else { b };
    DualTruthMarginSync {
        effective_used: Paise(effective),
        drift_bps,
        anomaly_discarded: false,
        emit_p2_drift_alert: drift_bps > MARGIN_DRIFT_P2_BPS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn sebi_50_50_and_dual_truth_glitch_discard() {
        // Odd paise rounds UP cleanly: (101 + 1) / 2 = 51.
        let ev = evaluate_sebi_50_50(Paise(101), Paise(51), Paise(100));
        assert_eq!(ev.required_cash_half, Paise(51));
        assert_eq!(ev.cash_shortfall, Paise(0));
        assert!(ev.compliant);

        // Cash below 50% produces exact cash_shortfall.
        let short = evaluate_sebi_50_50(Paise(10_000_000), Paise(4_000_000), Paise(10_000_000));
        assert_eq!(short.cash_shortfall, Paise(1_000_000));
        assert!(!short.compliant);

        // > 50% broker glitch discarded in favor of local SPAN.
        let glitch = reconcile_dual_truth_margin(Paise(10_000_000), Paise(100_000));
        assert!(glitch.anomaly_discarded);
        assert_eq!(glitch.effective_used, Paise(10_000_000));

        // 7% drift uses max(local, broker) and flags P2 alert.
        let drift = reconcile_dual_truth_margin(Paise(10_000_000), Paise(10_700_000));
        assert!(!drift.anomaly_discarded);
        assert!(drift.emit_p2_drift_alert);
        assert_eq!(drift.effective_used, Paise(10_700_000));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]
        #[test]
        fn required_cash_half_is_always_at_least_half_margin(
            margin in 0i64..=100_000_000_000,
            cash in 0i64..=100_000_000_000,
            collat in 0i64..=100_000_000_000,
        ) {
            let ev = evaluate_sebi_50_50(Paise(margin), Paise(cash), Paise(collat));
            prop_assert!(ev.required_cash_half.0 * 2 >= margin);
            prop_assert!(ev.usable_collateral.0 <= cash);
            prop_assert!(ev.usable_collateral.0 <= collat);
        }
    }
}
