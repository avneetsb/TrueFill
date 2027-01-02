//! Cost-aware Whalley-Wilmott Delta-Gamma deadband hedger (`tf-p3-f5-t5`).
//!
//! Computes `band_delta = max(min_delta_band, k_cost * (spread_bps + fee_bps) / max(iv_daily_bps, 1.0))`
//! and fires `DeltaGammaHedge` (`OrderIntent::RiskReducing`, `position_action = "DELTA_HEDGE"`)
//! strictly when `|net_delta| > band_delta` AND expected risk reduction exceeds `2.5×`
//! RMS round-trip statutory + slippage cost (`2 * expected_risk_reduction_paise > 5 * cost_paise`).

use serde::{Deserialize, Serialize};
use tf_core::{OrderIntent, Paise};
use tf_oms::fsm::Side;
use uuid::Uuid;

use crate::spec::PositionMgmtSpec;
use crate::state::{AdjustmentActionType, AdjustmentOutcome, TaggedAdjustment};

/// Inputs evaluated by the cost-aware Whalley-Wilmott Delta-Gamma hedger.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HedgeEvalInput {
    /// Target managed position UUID.
    pub position_id: Uuid,
    /// Current net portfolio/position Delta (signed lot-equivalents, e.g. `+0.38` or `-0.42`).
    pub net_delta: f64,
    /// Current net Gamma sensitivity.
    pub net_gamma: f64,
    /// Top-of-book bid-ask spread of the hedging instrument in basis points.
    pub spread_bps: f64,
    /// RMS round-trip statutory + brokerage fee in basis points.
    pub fee_bps: f64,
    /// Daily implied volatility of the underlying in basis points (`iv_ann / sqrt(252) * 10_000`).
    pub iv_daily_bps: f64,
    /// Expected tail risk reduction from neutralizing Delta in exact integer paise.
    pub expected_risk_reduction_paise: Paise,
    /// Estimated RMS round-trip cost of the hedge order in exact integer paise.
    pub roundtrip_cost_paise: Paise,
    /// Integer hedge lots required to re-center Delta inside deadband (`>= 1`).
    pub hedge_lots: u32,
}

/// Decision returned by [`evaluate_delta_gamma_hedge`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum HedgeDecision {
    /// Net Delta lies inside the cost-scaled Whalley-Wilmott deadband -> hold (`0` orders).
    InsideDeadband {
        /// Computed deadband width `band_delta`.
        band_delta: f64,
    },
    /// Net Delta breached deadband, but expected risk reduction `<= 2.5×` round-trip cost -> skip.
    CostBenefitInsufficient {
        /// Computed deadband width `band_delta`.
        band_delta: f64,
        /// Required `2.5×` cost hurdle in paise.
        required_benefit_paise: i64,
    },
    /// Fire risk-reducing `DELTA_HEDGE` tagged for decision ledger hedge-drag attribution.
    ExecuteHedge {
        /// Computed deadband width `band_delta`.
        band_delta: f64,
        /// Hedge order side (`Sell` to offset positive Delta, `Buy` to offset negative Delta).
        hedge_side: Side,
        /// Canonical position manager/decision ledger tagged adjustment.
        adjustment: TaggedAdjustment,
    },
}

/// Compute Whalley-Wilmott cost-scaled Delta deadband.
#[must_use]
pub fn compute_whalley_wilmott_deadband(
    min_delta_band: f64,
    k_cost: f64,
    spread_bps: f64,
    fee_bps: f64,
    iv_daily_bps: f64,
) -> f64 {
    let cost_term = k_cost.max(0.0) * (spread_bps.max(0.0) + fee_bps.max(0.0));
    let raw_band = cost_term / iv_daily_bps.max(1.0);
    raw_band.max(min_delta_band.max(0.01))
}

/// Evaluate whether a Delta/Gamma hedge should fire (`2.5×` cost-benefit gate).
#[must_use]
pub fn evaluate_delta_gamma_hedge(
    input: &HedgeEvalInput,
    spec: &PositionMgmtSpec,
) -> HedgeDecision {
    let band_delta = compute_whalley_wilmott_deadband(
        spec.hedge_min_delta_band,
        spec.hedge_k_cost,
        input.spread_bps,
        input.fee_bps,
        input.iv_daily_bps,
    );
    if input.net_delta.abs() <= band_delta {
        return HedgeDecision::InsideDeadband { band_delta };
    }

    // Strict integer 2.5x cost-benefit check: 2 * benefit > 5 * cost
    let benefit = i128::from(input.expected_risk_reduction_paise.0.max(0));
    let cost = i128::from(input.roundtrip_cost_paise.0.max(1));
    let required = (cost * 5 + 1) / 2;
    if benefit * 2 <= cost * 5 {
        return HedgeDecision::CostBenefitInsufficient {
            band_delta,
            required_benefit_paise: i64::try_from(required).unwrap_or(i64::MAX),
        };
    }

    let hedge_side = if input.net_delta > 0.0 {
        Side::Sell
    } else {
        Side::Buy
    };
    let lots = input.hedge_lots.max(1);
    let adjustment = TaggedAdjustment {
        position_id: input.position_id,
        action_type: AdjustmentActionType::DeltaHedge,
        order_intent: OrderIntent::RiskReducing,
        outcome: AdjustmentOutcome::Executed,
        order_lots: lots,
        new_combined_stop: None,
        est_cost_paise: input.roundtrip_cost_paise,
        reject_reason: None,
        ledger_payload: serde_json::json!({
            "position_action": "DELTA_HEDGE",
            "band_delta": band_delta,
            "net_delta": input.net_delta,
            "net_gamma": input.net_gamma,
            "expected_risk_reduction_paise": input.expected_risk_reduction_paise.0,
            "roundtrip_cost_paise": input.roundtrip_cost_paise.0,
        }),
    };

    HedgeDecision::ExecuteHedge {
        band_delta,
        hedge_side,
        adjustment,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whalley_wilmott_deadband_enforces_2_5x_cost_benefit_and_tags_delta_hedge() {
        let spec = PositionMgmtSpec::default();
        // spread=10 bps, fee=15 bps, iv_daily=100 bps, k_cost=0.35 -> band = max(0.10, 0.0875) = 0.10
        let base = HedgeEvalInput {
            position_id: Uuid::from_bytes([0xAA; 16]),
            net_delta: 0.09,
            net_gamma: -0.02,
            spread_bps: 10.0,
            fee_bps: 15.0,
            iv_daily_bps: 100.0,
            expected_risk_reduction_paise: Paise(50_000),
            roundtrip_cost_paise: Paise(10_000),
            hedge_lots: 1,
        };
        assert!(matches!(
            evaluate_delta_gamma_hedge(&base, &spec),
            HedgeDecision::InsideDeadband { .. }
        ));

        // Breaches deadband (0.25 > 0.10), but benefit 25_000p == 2.5x cost (not strictly > 2.5x) -> skip
        let low_benefit = HedgeEvalInput {
            net_delta: 0.25,
            expected_risk_reduction_paise: Paise(25_000),
            ..base
        };
        assert!(matches!(
            evaluate_delta_gamma_hedge(&low_benefit, &spec),
            HedgeDecision::CostBenefitInsufficient { .. }
        ));

        // Benefit 25_001p > 2.5x cost -> fires RiskReducing DELTA_HEDGE Sell!
        let fire = HedgeEvalInput {
            net_delta: 0.25,
            expected_risk_reduction_paise: Paise(25_001),
            ..base
        };
        match evaluate_delta_gamma_hedge(&fire, &spec) {
            HedgeDecision::ExecuteHedge {
                hedge_side,
                adjustment,
                ..
            } => {
                assert_eq!(hedge_side, Side::Sell);
                assert_eq!(adjustment.order_intent, OrderIntent::RiskReducing);
                assert_eq!(adjustment.ledger_payload["position_action"], "DELTA_HEDGE");
            }
            HedgeDecision::InsideDeadband { .. }
            | HedgeDecision::CostBenefitInsufficient { .. } => {
                unreachable!(
                    "expected ExecuteHedge when net_delta > band_delta and benefit > 2.5x cost"
                );
            }
        }
    }
}
