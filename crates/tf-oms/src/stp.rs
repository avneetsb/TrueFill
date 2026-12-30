//! `RFC-C02-02` Self-Trade Prevention (STP) Cancel-Before-Net protocol (`RACE-03`, `tf-p2-f1-t4`).
//!
//! Strictly waits for broker `CancelAck` / `ModifyAck` confirming `q_freed` BEFORE committing
//! any double-entry internal virtual netting fill (`is_virtual_netting = true`), conserving:
//! - `sum_s vpos[s].net_qty == broker_pos.net_qty`
//! - `sum_s virtual_cash_delta[s] == 0 paise`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tf_core::{InstrumentKey, Paise, Price};

use crate::fsm::{OrderType, ProductType, Side};

/// Configured STP conflict resolution mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StpMode {
    /// Cancel resting order first, then book zero-fee internal virtual transfer on freed qty.
    NetInternally,
    /// Cancel resting order and dispatch incoming order to exchange.
    CancelResting,
    /// Reject incoming order outright.
    RejectIncoming,
}

/// Resting order eligible for self-trade crossing check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestingOrder {
    /// Resting order ID string.
    pub order_id: String,
    /// Strategy owning the resting order.
    pub strategy_id: u32,
    /// Broker account ID.
    pub broker_account_id: u16,
    /// Target instrument.
    pub instrument_key: InstrumentKey,
    /// Product code (internal netting requires matching product).
    pub product: ProductType,
    /// Resting side.
    pub side: Side,
    /// Resting order type.
    pub order_type: OrderType,
    /// Resting limit price.
    pub limit_price: Price,
    /// Remaining unfilled resting quantity.
    pub remaining_qty: u32,
}

/// Incoming order evaluated against resting same-account opposite-side orders.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncomingOrder {
    /// Incoming order ID string.
    pub order_id: String,
    /// Strategy submitting the incoming order.
    pub strategy_id: u32,
    /// Broker account ID.
    pub broker_account_id: u16,
    /// Target instrument.
    pub instrument_key: InstrumentKey,
    /// Product code.
    pub product: ProductType,
    /// Incoming side.
    pub side: Side,
    /// Incoming order type.
    pub order_type: OrderType,
    /// Limit price (`Price(0)` for market).
    pub limit_price: Price,
    /// Requested quantity.
    pub qty: u32,
}

/// Pending Cancel-Before-Net ticket parked until broker confirms `CancelAck`/`ModifyAck`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StpNettingPending {
    /// Resting order being cancelled/reduced at the broker FIRST.
    pub resting_order_id: String,
    /// Resting strategy ID.
    pub resting_strategy_id: u32,
    /// Incoming strategy ID.
    pub incoming_strategy_id: u32,
    /// Incoming order ID.
    pub incoming_order_id: String,
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Resting side (`Buy` or `Sell`).
    pub resting_side: Side,
    /// Maximum quantity eligible to net once freed.
    pub requested_net_qty: u32,
    /// Resting limit price used to compute `P_xfer = clamp(R.limit_price, bid0, ask0)`.
    pub resting_limit_price: Price,
}

/// Action decided by the STP pre-dispatch check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StpDecision {
    /// No self-trade cross; send full order to broker.
    DispatchToBroker {
        /// Quantity dispatched to exchange.
        dispatch_qty: u32,
    },
    /// Cancel resting order FIRST; park crossing qty in [`StpNettingPending`].
    CancelBeforeNet {
        /// Pending internal netting ticket awaiting broker `CancelAck`.
        pending: StpNettingPending,
        /// Residual quantity (if incoming > resting) that may dispatch separately.
        residual_dispatch_qty: u32,
    },
    /// Product mismatch or `CancelResting` policy: cancel resting order without virtual netting.
    CancelRestingOnly {
        /// Resting order ID to cancel.
        resting_order_id: String,
        /// Incoming quantity to send after resting cancel completes.
        dispatch_qty: u32,
    },
    /// Rejected under `RejectIncoming` mode.
    RejectIncoming,
}

/// Committed double-entry virtual fill pair (`is_virtual_netting == true`, ₹0 statutory charges).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualNettingTransfer {
    /// Quantity transferred internally (`<= q_freed`).
    pub net_qty: u32,
    /// Transfer price clamped within `[bid0, ask0]`.
    pub transfer_price: Price,
    /// Exact integer paise transferred (`(q_freed * P_xfer + 50) / 100`).
    pub transfer_paise: Paise,
    /// Buyer strategy ID (`+net_qty`, `-transfer_paise`).
    pub buyer_strategy_id: u32,
    /// Seller strategy ID (`-net_qty`, `+transfer_paise`).
    pub seller_strategy_id: u32,
    /// Always `true` (enforces ₹0 brokerage/STT/GST and C21 live-tax exclusion).
    pub is_virtual_netting: bool,
    /// Residual quantity that still must go to the exchange if broker filled resting before cancel.
    pub residual_exchange_qty: u32,
}

/// Virtual strategy position ledger verifying STP conservation invariants.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VirtualPositionBook {
    /// Net position quantity per `strategy_id`.
    pub net_qty_by_strategy: BTreeMap<u32, i64>,
    /// Cumulative internal virtual cash delta (paise) per `strategy_id`.
    pub virtual_cash_delta_paise: BTreeMap<u32, i64>,
}

impl VirtualPositionBook {
    /// Apply a committed [`VirtualNettingTransfer`] to both strategies atomically.
    pub fn apply_transfer(&mut self, xfer: &VirtualNettingTransfer) {
        if xfer.net_qty == 0 {
            return;
        }
        let q = i64::from(xfer.net_qty);
        let p = xfer.transfer_paise.0;
        *self
            .net_qty_by_strategy
            .entry(xfer.buyer_strategy_id)
            .or_insert(0) += q;
        *self
            .net_qty_by_strategy
            .entry(xfer.seller_strategy_id)
            .or_insert(0) -= q;
        *self
            .virtual_cash_delta_paise
            .entry(xfer.buyer_strategy_id)
            .or_insert(0) -= p;
        *self
            .virtual_cash_delta_paise
            .entry(xfer.seller_strategy_id)
            .or_insert(0) += p;
    }

    /// Total net quantity across all strategies (MUST equal broker net position).
    #[must_use]
    pub fn total_net_qty(&self) -> i64 {
        self.net_qty_by_strategy.values().sum()
    }

    /// Sum of virtual cash deltas across all strategies (MUST equal `0 paise`).
    #[must_use]
    pub fn total_virtual_cash_delta_paise(&self) -> i64 {
        self.virtual_cash_delta_paise.values().sum()
    }
}

/// Effective crossing price using `Price(i64::MAX)` for `BUY MARKET` and `Price(0)` for `SELL MARKET`.
#[must_use]
pub const fn effective_cross_price(side: Side, order_type: OrderType, limit_price: Price) -> Price {
    match (side, order_type) {
        (Side::Buy, OrderType::Market | OrderType::Slm) => Price(i64::MAX),
        (Side::Sell, OrderType::Market | OrderType::Slm) => Price(0),
        _ => limit_price,
    }
}

/// Returns `true` iff `incoming` would cross `resting` on the same `(broker_account_id, instrument_key)`.
#[must_use]
pub fn orders_cross(resting: &RestingOrder, incoming: &IncomingOrder) -> bool {
    if resting.broker_account_id != incoming.broker_account_id
        || resting.instrument_key != incoming.instrument_key
        || resting.side == incoming.side
        || resting.remaining_qty == 0
        || incoming.qty == 0
    {
        return false;
    }
    let r_px = effective_cross_price(resting.side, resting.order_type, resting.limit_price).0;
    let i_px = effective_cross_price(incoming.side, incoming.order_type, incoming.limit_price).0;
    match incoming.side {
        Side::Buy => i_px >= r_px,
        Side::Sell => i_px <= r_px,
    }
}

/// Evaluate STP before sending `incoming` to the exchange.
#[must_use]
pub fn evaluate_stp(
    mode: StpMode,
    resting_orders: &[RestingOrder],
    incoming: &IncomingOrder,
) -> StpDecision {
    let Some(crossing) = resting_orders.iter().find(|r| orders_cross(r, incoming)) else {
        return StpDecision::DispatchToBroker {
            dispatch_qty: incoming.qty,
        };
    };

    match mode {
        StpMode::RejectIncoming => StpDecision::RejectIncoming,
        StpMode::CancelResting => StpDecision::CancelRestingOnly {
            resting_order_id: crossing.order_id.clone(),
            dispatch_qty: incoming.qty,
        },
        StpMode::NetInternally => {
            if crossing.product != incoming.product {
                return StpDecision::CancelRestingOnly {
                    resting_order_id: crossing.order_id.clone(),
                    dispatch_qty: incoming.qty,
                };
            }
            let net_qty = incoming.qty.min(crossing.remaining_qty);
            let residual = incoming.qty.saturating_sub(net_qty);
            StpDecision::CancelBeforeNet {
                pending: StpNettingPending {
                    resting_order_id: crossing.order_id.clone(),
                    resting_strategy_id: crossing.strategy_id,
                    incoming_strategy_id: incoming.strategy_id,
                    incoming_order_id: incoming.order_id.clone(),
                    instrument_key: incoming.instrument_key,
                    resting_side: crossing.side,
                    requested_net_qty: net_qty,
                    resting_limit_price: crossing.limit_price,
                },
                residual_dispatch_qty: residual,
            }
        }
    }
}

/// Complete Phase 2 of `RFC-C02-02` strictly AFTER broker `CancelAck`/`ModifyAck` reports `q_freed`.
///
/// Computes `P_xfer = clamp(R.limit_price, bid0, ask0)` and
/// `transfer_paise = (net_qty * P_xfer + 50) / 100` (converting `1e-4` INR -> exact paise).
#[must_use]
pub fn commit_virtual_netting_after_cancel_ack(
    pending: &StpNettingPending,
    q_freed_by_broker: u32,
    bid0: Price,
    ask0: Price,
) -> VirtualNettingTransfer {
    let net_qty = pending.requested_net_qty.min(q_freed_by_broker);
    let residual_exchange_qty = pending.requested_net_qty.saturating_sub(net_qty);

    let lo = bid0.0.min(ask0.0);
    let hi = bid0.0.max(ask0.0);
    let transfer_px_1e4 = if hi > 0 {
        pending.resting_limit_price.0.clamp(lo, hi)
    } else {
        pending.resting_limit_price.0.max(0)
    };
    let transfer_paise = ((i128::from(net_qty) * i128::from(transfer_px_1e4) + 50) / 100) as i64;

    let (buyer_strategy_id, seller_strategy_id) = match pending.resting_side {
        Side::Buy => (pending.resting_strategy_id, pending.incoming_strategy_id),
        Side::Sell => (pending.incoming_strategy_id, pending.resting_strategy_id),
    };

    VirtualNettingTransfer {
        net_qty,
        transfer_price: Price(transfer_px_1e4),
        transfer_paise: Paise(transfer_paise),
        buyer_strategy_id,
        seller_strategy_id,
        is_virtual_netting: true,
        residual_exchange_qty,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_before_net_conserves_exact_qty_and_zero_paise_cash_delta() {
        let resting = RestingOrder {
            order_id: "R-1".to_string(),
            strategy_id: 10,
            broker_account_id: 1,
            instrument_key: InstrumentKey(99),
            product: ProductType::Mis,
            side: Side::Sell,
            order_type: OrderType::Limit,
            limit_price: Price(1_000_000),
            remaining_qty: 100,
        };
        let incoming = IncomingOrder {
            order_id: "I-1".to_string(),
            strategy_id: 20,
            broker_account_id: 1,
            instrument_key: InstrumentKey(99),
            product: ProductType::Mis,
            side: Side::Buy,
            order_type: OrderType::Market,
            limit_price: Price(0),
            qty: 150,
        };

        let decision = evaluate_stp(StpMode::NetInternally, &[resting], &incoming);
        let StpDecision::CancelBeforeNet {
            pending,
            residual_dispatch_qty,
        } = decision
        else {
            assert!(
                matches!(decision, StpDecision::CancelBeforeNet { .. }),
                "expected CancelBeforeNet"
            );
            return;
        };
        assert_eq!(pending.requested_net_qty, 100);
        assert_eq!(residual_dispatch_qty, 50);

        // Broker confirms 60 freed (40 had already filled on exchange before cancel arrived!).
        let xfer =
            commit_virtual_netting_after_cancel_ack(&pending, 60, Price(995_000), Price(1_005_000));
        assert!(xfer.is_virtual_netting);
        assert_eq!(xfer.net_qty, 60);
        assert_eq!(xfer.residual_exchange_qty, 40);
        assert_eq!(xfer.transfer_price, Price(1_000_000));
        assert_eq!(xfer.transfer_paise, Paise(600_000));

        let mut book = VirtualPositionBook::default();
        // Strategy 10 already held +100 long before trying to sell.
        book.net_qty_by_strategy.insert(10, 100);
        book.apply_transfer(&xfer);
        assert_eq!(book.total_net_qty(), 100);
        assert_eq!(book.total_virtual_cash_delta_paise(), 0);
    }

    #[test]
    fn mismatched_product_falls_back_to_cancel_resting() {
        let resting = RestingOrder {
            order_id: "R-2".to_string(),
            strategy_id: 10,
            broker_account_id: 1,
            instrument_key: InstrumentKey(99),
            product: ProductType::Nrml,
            side: Side::Sell,
            order_type: OrderType::Limit,
            limit_price: Price(1_000_000),
            remaining_qty: 50,
        };
        let incoming = IncomingOrder {
            order_id: "I-2".to_string(),
            strategy_id: 20,
            broker_account_id: 1,
            instrument_key: InstrumentKey(99),
            product: ProductType::Mis,
            side: Side::Buy,
            order_type: OrderType::Limit,
            limit_price: Price(1_000_000),
            qty: 50,
        };
        assert!(matches!(
            evaluate_stp(StpMode::NetInternally, &[resting], &incoming),
            StpDecision::CancelRestingOnly { .. }
        ));
    }
}
