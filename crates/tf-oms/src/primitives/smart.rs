//! `PlaceSmartOrder` target-position delta planner with lot-multiple check,
//! cancel-conflicting-first action emission, and read-only CNC holdings short-delivery guard.

use serde::{Deserialize, Serialize};
use tf_core::InstrumentKey;

use crate::fsm::{ProductType, Side};

/// Validation / safety rejection from [`plan_smart_order`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SmartOrderError {
    /// Requested quantity delta is not an exact integer multiple of `lot_size`.
    #[error("delta qty {delta_qty} is not a multiple of lot_size {lot_size}")]
    InvalidLotMultiple {
        /// Computed absolute delta quantity.
        delta_qty: u32,
        /// Required contract lot size (`>= 1`).
        lot_size: u32,
    },
    /// Attempted to sell more CNC equity delivery shares than currently held (prevents short delivery).
    #[error("CNC sell qty {sell_qty} exceeds verified holdings {cnc_holdings_qty}")]
    ShortDeliveryBlocked {
        /// Requested CNC sell quantity.
        sell_qty: u32,
        /// Verified demat/CNC holdings quantity.
        cnc_holdings_qty: u32,
    },
    /// Active single-symbol broker lock rejected opening a different underlying.
    #[error("broker single-symbol lock active on underlying {locked_underlying}")]
    BrokerSingleSymbolLock {
        /// Underlying currently occupying the broker slot.
        locked_underlying: String,
    },
}

/// Current working order summary passed into [`plan_smart_order`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkingOrderSummary {
    /// Order ID string.
    pub order_id: String,
    /// Working order side.
    pub side: Side,
    /// Remaining unfilled working quantity.
    pub remaining_qty: u32,
}

/// Input parameters for [`plan_smart_order`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmartOrderRequest {
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Product code (`MIS` for intraday automated execution; `CNC` read-only exit check).
    pub product: ProductType,
    /// Desired signed net position (`> 0` long, `< 0` short, `0` flat).
    pub target_net_qty: i64,
    /// Currently filled signed net position.
    pub filled_net_qty: i64,
    /// Working orders on the same `(broker_account, instrument_key)`.
    pub working_orders: Vec<WorkingOrderSummary>,
    /// Contract lot size from market rules (`>= 1`).
    pub lot_size: u32,
    /// Verified read-only CNC holdings for EQ delivery sells (`0` for non-CNC).
    pub verified_cnc_holdings: u32,
    /// Optional single-symbol broker lock (superseded by Top-20 in `tf-p2-f13-t6` when `None`).
    pub active_locked_underlying: Option<String>,
    /// Underlying symbol of this order.
    pub underlying: String,
}

/// Deterministic action plan produced by [`plan_smart_order`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmartOrderPlan {
    /// Conflicting working order IDs that MUST be cancelled before submitting the new order.
    pub cancel_order_ids: Vec<String>,
    /// New order side and positive quantity to dispatch (`None` if already at target).
    pub dispatch: Option<(Side, u32)>,
}

/// Compute `delta_qty = target - (filled + working)` with cancel-conflicting-first,
/// lot-multiple validation, and CNC short-delivery protection.
pub fn plan_smart_order(req: &SmartOrderRequest) -> Result<SmartOrderPlan, SmartOrderError> {
    if let Some(ref locked) = req.active_locked_underlying
        && locked != &req.underlying
        && req.target_net_qty != 0
    {
        return Err(SmartOrderError::BrokerSingleSymbolLock {
            locked_underlying: locked.clone(),
        });
    }

    let lot = req.lot_size.max(1);
    let working_signed: i64 = req
        .working_orders
        .iter()
        .map(|w| match w.side {
            Side::Buy => i64::from(w.remaining_qty),
            Side::Sell => -i64::from(w.remaining_qty),
        })
        .sum();

    let delta_with_working = req.target_net_qty - (req.filled_net_qty + working_signed);
    if delta_with_working == 0 {
        return Ok(SmartOrderPlan {
            cancel_order_ids: Vec::new(),
            dispatch: None,
        });
    }

    let desired_side = if delta_with_working > 0 {
        Side::Buy
    } else {
        Side::Sell
    };

    // Cancel any working orders pointing opposite to desired_side first.
    let cancel_order_ids: Vec<String> = req
        .working_orders
        .iter()
        .filter(|w| w.side != desired_side && w.remaining_qty > 0)
        .map(|w| w.order_id.clone())
        .collect();

    let retained_working: i64 = req
        .working_orders
        .iter()
        .filter(|w| w.side == desired_side)
        .map(|w| match w.side {
            Side::Buy => i64::from(w.remaining_qty),
            Side::Sell => -i64::from(w.remaining_qty),
        })
        .sum();

    let final_delta = req.target_net_qty - (req.filled_net_qty + retained_working);
    let abs_delta = u32::try_from(final_delta.unsigned_abs()).unwrap_or(u32::MAX);
    if abs_delta == 0 {
        return Ok(SmartOrderPlan {
            cancel_order_ids,
            dispatch: None,
        });
    }
    if abs_delta % lot != 0 {
        return Err(SmartOrderError::InvalidLotMultiple {
            delta_qty: abs_delta,
            lot_size: lot,
        });
    }

    if req.product == ProductType::Cnc && desired_side == Side::Sell {
        let already_short_or_sold = (-req.filled_net_qty).max(0);
        let total_sell = u32::try_from(already_short_or_sold)
            .unwrap_or(0)
            .saturating_add(abs_delta);
        if total_sell > req.verified_cnc_holdings {
            return Err(SmartOrderError::ShortDeliveryBlocked {
                sell_qty: total_sell,
                cnc_holdings_qty: req.verified_cnc_holdings,
            });
        }
    }

    Ok(SmartOrderPlan {
        cancel_order_ids,
        dispatch: Some((desired_side, abs_delta)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancels_conflicting_validates_lots_and_blocks_cnc_short_delivery() {
        let req = SmartOrderRequest {
            instrument_key: InstrumentKey(1),
            product: ProductType::Mis,
            target_net_qty: 150,
            filled_net_qty: 75,
            working_orders: vec![WorkingOrderSummary {
                order_id: "W-SELL-1".to_string(),
                side: Side::Sell,
                remaining_qty: 75,
            }],
            lot_size: 75,
            verified_cnc_holdings: 0,
            active_locked_underlying: None,
            underlying: "NIFTY".to_string(),
        };
        let plan = plan_smart_order(&req).expect("plan");
        assert_eq!(plan.cancel_order_ids, vec!["W-SELL-1"]);
        assert_eq!(plan.dispatch, Some((Side::Buy, 75)));

        // Non-multiple of lot_size rejected.
        let mut bad_lot = req.clone();
        bad_lot.target_net_qty = 100;
        assert!(matches!(
            plan_smart_order(&bad_lot),
            Err(SmartOrderError::InvalidLotMultiple { .. })
        ));

        // CNC sell above holdings rejected.
        let cnc_req = SmartOrderRequest {
            instrument_key: InstrumentKey(2),
            product: ProductType::Cnc,
            target_net_qty: -20,
            filled_net_qty: 0,
            working_orders: vec![],
            lot_size: 1,
            verified_cnc_holdings: 10,
            active_locked_underlying: None,
            underlying: "RELIANCE".to_string(),
        };
        assert!(matches!(
            plan_smart_order(&cnc_req),
            Err(SmartOrderError::ShortDeliveryBlocked { .. })
        ));
    }
}
