//! `< 20 µs` 5-level C03 pre-trade hard risk gate (`tf-p2-f2-t5`) integrating SEBI 50:50,
//! 4-snapshot peak margin `<= 85%`, MWPL ban, fat-finger collar, capital freshness, and
//! 5-level caps (`Global -> BrokerAccount -> Strategy -> Underlying -> Order`).

use serde::{Deserialize, Serialize};
use tf_core::{OrderIntent, Paise, Price};
use tf_rules::SurveillanceFlag;

use crate::collateral::evaluate_sebi_50_50;
use crate::escalation::EscalationState;
use crate::guards::{CollarAssetClass, check_fat_finger_collar, check_mwpl_ban};
use crate::peak_margin::MAX_PEAK_MARGIN_UTIL_BPS;
use crate::span::calibration::{LiveBrokerAccountState, check_broker_capital_freshness};

/// Baseline C03 RMS profile intersected with C16 user policy (`P_C03`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RmsBaselinePolicy {
    /// Global max total margin allowed (paise).
    pub max_global_margin: Paise,
    /// Per-broker-account max margin allowed (paise).
    pub max_broker_margin: Paise,
    /// Per-strategy max margin allowed (paise).
    pub max_strategy_margin: Paise,
    /// Per-underlying max margin allowed (paise).
    pub max_underlying_margin: Paise,
    /// Single-order max notional value (paise).
    pub max_order_notional: Paise,
    /// Max allowed daily loss before hard entry block (paise).
    pub max_daily_loss: Paise,
    /// Max `7 × 3` tail stress loss ceiling (paise).
    pub max_tail_loss: Paise,
}

impl Default for RmsBaselinePolicy {
    fn default() -> Self {
        Self {
            max_global_margin: Paise(500_000_000),
            max_broker_margin: Paise(250_000_000),
            max_strategy_margin: Paise(100_000_000),
            max_underlying_margin: Paise(100_000_000),
            max_order_notional: Paise(50_000_000),
            max_daily_loss: Paise(2_500_000),
            max_tail_loss: Paise(5_000_000),
        }
    }
}

/// Typed pre-trade risk rejection reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskRejectCode {
    /// Broker capital snapshot older than `30 s` (`BlockReason::StaleBrokerCapital`).
    StaleBrokerCapital,
    /// Symbol is in NSE/BSE MWPL F&O ban (blocks risk-increasing entries).
    MwplBanBlocked,
    /// Order price violates fat-finger price collar.
    FatFingerCollar,
    /// SEBI 50:50 cash:collateral ratio violated.
    Sebi5050Violation,
    /// Intraday peak margin utilization would exceed `85%`.
    PeakMargin85Cap,
    /// Single-order notional exceeds `max_order_notional`.
    OrderNotionalCap,
    /// Global / broker / strategy / underlying margin cap exceeded.
    HierarchyMarginCap,
    /// Daily loss or `7 × 3` tail loss ceiling breached.
    LossOrTailLimitBreached,
    /// Intraday escalation FSM currently blocking new entries.
    EscalationBlocked,
}

/// Pre-trade check context evaluated in `< 20 µs` with zero heap allocations.
#[derive(Clone, Debug)]
pub struct PreTradeRiskInput<'a> {
    /// Order intent (`RiskReducing`/`EmergencyFlatten` bypass entry blocks).
    pub intent: OrderIntent,
    /// Proposed order limit price (or reference price for market orders).
    pub order_price: Price,
    /// Current live reference LTP.
    pub reference_ltp: Price,
    /// Asset class for fat-finger price collar.
    pub collar_class: CollarAssetClass,
    /// Order notional value in exact paise.
    pub order_notional: Paise,
    /// Active C10 surveillance flags for the symbol.
    pub surveillance_flags: &'a [SurveillanceFlag],
    /// Live broker capital snapshot.
    pub broker_account: &'a LiveBrokerAccountState,
    /// Post-trade total margin at global, broker, strategy, and underlying levels.
    pub post_global_margin: Paise,
    /// Post-trade broker-account margin.
    pub post_broker_margin: Paise,
    /// Post-trade strategy margin.
    pub post_strategy_margin: Paise,
    /// Post-trade underlying margin.
    pub post_underlying_margin: Paise,
    /// Current realized + MTM daily loss (`>= 0` in paise).
    pub current_daily_loss: Paise,
    /// Current `7 × 3` worst tail loss (`>= 0` in paise).
    pub current_tail_loss: Paise,
    /// Current intraday escalation state.
    pub escalation_state: EscalationState,
    /// Deterministic C09 evaluation timestamp (UTC ns).
    pub now_ns: i64,
}

/// Evaluate all 5 levels of the C03 hard pre-trade gate with zero heap allocations.
pub fn evaluate_pre_trade_gate(
    policy: &RmsBaselinePolicy,
    input: &PreTradeRiskInput<'_>,
) -> Result<(), RiskRejectCode> {
    // EmergencyFlatten and RiskReducing ALWAYS pass entry blocks (only fat-finger collar checked on non-emergency).
    if input.intent.is_emergency_flatten() {
        return Ok(());
    }
    if !check_fat_finger_collar(input.order_price, input.reference_ltp, input.collar_class) {
        return Err(RiskRejectCode::FatFingerCollar);
    }
    if !input.intent.increases_risk() {
        return Ok(());
    }

    if check_broker_capital_freshness(input.broker_account, input.now_ns).is_err() {
        return Err(RiskRejectCode::StaleBrokerCapital);
    }
    if !check_mwpl_ban(input.surveillance_flags, input.intent) {
        return Err(RiskRejectCode::MwplBanBlocked);
    }
    if matches!(
        input.escalation_state,
        EscalationState::BlockNewEntries | EscalationState::AutoFlatten
    ) {
        return Err(RiskRejectCode::EscalationBlocked);
    }
    if input.order_notional.0 > policy.max_order_notional.0 {
        return Err(RiskRejectCode::OrderNotionalCap);
    }
    if input.post_global_margin.0 > policy.max_global_margin.0
        || input.post_broker_margin.0 > policy.max_broker_margin.0
        || input.post_strategy_margin.0 > policy.max_strategy_margin.0
        || input.post_underlying_margin.0 > policy.max_underlying_margin.0
    {
        return Err(RiskRejectCode::HierarchyMarginCap);
    }
    if input.current_daily_loss.0 >= policy.max_daily_loss.0
        || input.current_tail_loss.0 > policy.max_tail_loss.0
    {
        return Err(RiskRejectCode::LossOrTailLimitBreached);
    }

    let collat = evaluate_sebi_50_50(
        input.post_broker_margin,
        input.broker_account.available_cash,
        input.broker_account.collateral,
    );
    if !collat.compliant {
        return Err(RiskRejectCode::Sebi5050Violation);
    }

    let util_bps = if collat.effective_buying_power.0 <= 0 {
        10_000
    } else {
        ((input.post_broker_margin.0 as u128 * 10_000) / collat.effective_buying_power.0 as u128)
            as u32
    };
    if util_bps > MAX_PEAK_MARGIN_UTIL_BPS {
        return Err(RiskRejectCode::PeakMargin85Cap);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::BrokerId;

    #[test]
    fn gate_enforces_5_levels_and_exempts_risk_reducing_exits() {
        let policy = RmsBaselinePolicy::default();
        let acct = LiveBrokerAccountState {
            broker_id: BrokerId::Dhan,
            available_cash: Paise(100_000_000),
            collateral: Paise(100_000_000),
            utilized_margin: Paise(20_000_000),
            fetched_ts_ns: 95_000_000_000,
        };
        let input = PreTradeRiskInput {
            intent: OrderIntent::Opening,
            order_price: Price(1_000_000),
            reference_ltp: Price(1_000_000),
            collar_class: CollarAssetClass::EquityOrFutures,
            order_notional: Paise(10_000_000),
            surveillance_flags: &[],
            broker_account: &acct,
            post_global_margin: Paise(50_000_000),
            post_broker_margin: Paise(50_000_000),
            post_strategy_margin: Paise(50_000_000),
            post_underlying_margin: Paise(50_000_000),
            current_daily_loss: Paise(0),
            current_tail_loss: Paise(1_000_000),
            escalation_state: EscalationState::Normal,
            now_ns: 100_000_000_000,
        };
        assert_eq!(evaluate_pre_trade_gate(&policy, &input), Ok(()));

        // RiskReducing passes even if daily loss is breached and escalation is BlockNewEntries.
        let mut exit_input = input.clone();
        exit_input.intent = OrderIntent::RiskReducing;
        exit_input.current_daily_loss = Paise(9_999_999);
        exit_input.escalation_state = EscalationState::BlockNewEntries;
        assert_eq!(evaluate_pre_trade_gate(&policy, &exit_input), Ok(()));

        // Opening with > 85% peak margin utilization is blocked.
        let mut peak_breach = input;
        peak_breach.post_broker_margin = Paise(180_000_000); // 90% of 200M buying power
        assert_eq!(
            evaluate_pre_trade_gate(&policy, &peak_breach),
            Err(RiskRejectCode::PeakMargin85Cap)
        );
    }
}
