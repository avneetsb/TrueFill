//! Forward-only 11-state OMS Order FSM (`tf-p2-f1-t2`) with monotonic rank progress,
//! orthogonal [`InflightOp`], deterministic `BTreeSet` fill deduplication, and idempotent
//! stale-echo absorption (`ARCH-01` deterministic).

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use tf_core::{BrokerId, BrokerTag18, ClientOrderId, InstrumentKey, OrderIntent, Price};
use thiserror::Error;

/// Execution side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Side {
    /// Buy order.
    Buy,
    /// Sell order.
    Sell,
}

impl Side {
    /// Opposite side (`Buy <-> Sell`).
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::Buy => Self::Sell,
            Self::Sell => Self::Buy,
        }
    }
}

/// Exchange order type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OrderType {
    /// Market order.
    Market,
    /// Limit order.
    Limit,
    /// Stop-loss limit order.
    Sl,
    /// Stop-loss market order.
    Slm,
}

/// Indian broker product code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProductType {
    /// Intraday margin squared off before session close.
    Mis,
    /// Normal overnight derivatives margin.
    Nrml,
    /// Cash-and-carry equity delivery.
    Cnc,
    /// Margin trading facility.
    Mtf,
}

/// Time-in-force validity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Validity {
    /// Day validity.
    Day,
    /// Immediate-or-cancel.
    Ioc,
}

/// Eleven-state forward-only order lifecycle FSM (`rank 0..=7`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OrderState {
    /// Rank 0: created inside kernel prior to RMS/policy engine gate.
    Created,
    /// Rank 1: passed RMS/policy engine/approval gates/kill switch pre-trade checks.
    RiskChecked,
    /// Rank 2: parked in semi-auto operator approval queue.
    PendingApproval,
    /// Rank 3: dispatched over broker wire awaiting exchange ack.
    Submitted,
    /// Rank 4: broker transport timed out; awaiting reconciliation truth.
    Ambiguous,
    /// Rank 5: accepted on exchange order book.
    Acked,
    /// Rank 6: one or more partial fills recorded (`0 < filled_qty < qty`).
    PartiallyFilled,
    /// Rank 7 (terminal): completely filled (`filled_qty == qty`).
    Filled,
    /// Rank 7 (terminal): cancelled on exchange or before dispatch.
    Cancelled,
    /// Rank 7 (terminal): rejected by RMS, policy, broker, or exchange.
    Rejected,
    /// Rank 7 (terminal): expired at end-of-day or IOC sweep.
    Expired,
}

impl OrderState {
    /// Monotonic rank `rho(s) in 0..=7`; valid transitions never decrease rank.
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::Created => 0,
            Self::RiskChecked => 1,
            Self::PendingApproval => 2,
            Self::Submitted => 3,
            Self::Ambiguous => 4,
            Self::Acked => 5,
            Self::PartiallyFilled => 6,
            Self::Filled | Self::Cancelled | Self::Rejected | Self::Expired => 7,
        }
    }

    /// Returns `true` for the four absorbing terminal states (`rank == 7`).
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        self.rank() == 7
    }

    /// Returns `true` when the order is live/working at the broker or pending approval.
    #[must_use]
    pub const fn is_working(self) -> bool {
        matches!(
            self,
            Self::PendingApproval
                | Self::Submitted
                | Self::Ambiguous
                | Self::Acked
                | Self::PartiallyFilled
        )
    }
}

/// Orthogonal in-flight modify/cancel marker while an order remains live.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InflightOp {
    /// No modify/cancel currently in flight.
    None,
    /// Price/quantity modification dispatched awaiting broker ack/reject.
    PendingModify,
    /// Cancel request dispatched awaiting broker ack/reject.
    PendingCancel,
}

/// Inbound OMS lifecycle transition event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OmsEvent {
    /// Passed pre-trade risk/policy checks.
    RiskApproved,
    /// Routed to semi-auto operator approval queue.
    HoldForApproval,
    /// Sent to broker wire.
    SubmitToBroker,
    /// Transport timeout before ack; enter `Ambiguous` pending reconciliation.
    TransportTimeout,
    /// Broker confirmed acceptance with `broker_order_id`.
    BrokerAck {
        /// Exchange/broker order ID.
        broker_order_id: String,
    },
    /// Partial or full fill event (deduplicated by `broker_fill_id`).
    Fill {
        /// Unique broker/exchange fill identifier.
        broker_fill_id: String,
        /// Incremental filled quantity (`> 0`).
        qty: u32,
        /// Execution price in `1e-4` INR.
        price: Price,
        /// True when booked internal STP netting.
        is_virtual_netting: bool,
    },
    /// Mark an in-flight modify request.
    RequestModify,
    /// Broker acked or rejected the in-flight modify request.
    ResolveModify {
        /// Optional updated limit price on modify ack.
        new_limit_price: Option<Price>,
        /// Optional updated total quantity on modify ack.
        new_qty: Option<u32>,
    },
    /// Mark an in-flight cancel request.
    RequestCancel,
    /// Exchange confirmed cancellation.
    CancelAck,
    /// Rejected by RMS, operator, broker, or exchange.
    Reject {
        /// Machine-readable rejection reason.
        reason: String,
    },
    /// Expired by IOC or EOD sweep.
    Expire,
}

/// Outcome of applying an [`OmsEvent`] to an [`OrderRecord`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionOutcome {
    /// State or fill state advanced cleanly.
    Applied,
    /// Duplicate fill or stale out-of-order broker echo absorbed idempotently.
    StaleOrDuplicateDropped,
}

/// Typed OMS FSM errors.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum OmsError {
    /// Attempted an illegal edge violating the 11-state DAG.
    #[error("illegal OMS transition from {from:?} on event {event}")]
    IllegalTransition {
        /// Current state.
        from: OrderState,
        /// Attempted event name.
        event: &'static str,
    },
    /// Incremental fill would push `filled_qty > qty`.
    #[error("overfill rejected: filled {filled} + delta {delta} > qty {qty}")]
    Overfill {
        /// Already filled quantity.
        filled: u32,
        /// Incoming fill delta.
        delta: u32,
        /// Total order quantity.
        qty: u32,
    },
    /// Zero or negative quantity/price validation error.
    #[error("invalid order parameter: {0}")]
    InvalidParam(String),
    /// Missing, stale, or non-positive reference price for mandatory MPP collar calculation.
    #[error("missing or stale MPP reference price (ltp={ltp_1e4}, opp={best_opp_1e4})")]
    MissingMppReference {
        /// Last traded price in `1e-4` INR.
        ltp_1e4: i64,
        /// Best opposing quote in `1e-4` INR.
        best_opp_1e4: i64,
    },
    /// Blind uncollared `MARKET` or `SL-M` order rejected on live dispatch (`tf-p2-f12-t1`).
    #[error(
        "uncollared market order type {order_type:?} denied: mandatory MPP collared limit required"
    )]
    UncollaredMarketOrderDenied {
        /// Attempted order type.
        order_type: OrderType,
    },
}

/// Deterministic in-memory OMS order record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderRecord {
    /// Canonical 22-char client order ID.
    pub client_order_id: ClientOrderId,
    /// Lossless 18-char alphanumeric broker tag.
    pub broker_tag: BrokerTag18,
    /// Broker-assigned order ID once acked.
    pub broker_order_id: Option<String>,
    /// Strategy identifier.
    pub strategy_id: u32,
    /// Segment-locked broker.
    pub broker_id: BrokerId,
    /// Canonical instrument key.
    pub instrument_key: InstrumentKey,
    /// Order intent classification.
    pub intent: OrderIntent,
    /// Order side.
    pub side: Side,
    /// Order type.
    pub order_type: OrderType,
    /// Product code.
    pub product: ProductType,
    /// Time-in-force validity.
    pub validity: Validity,
    /// Total requested quantity (`> 0`).
    pub qty: u32,
    /// Cumulative filled quantity (`0..=qty`).
    pub filled_qty: u32,
    /// Limit price (`Price(0)` for market orders).
    pub limit_price: Price,
    /// Volume-weighted average fill price in `1e-4` INR.
    pub avg_fill_price: Price,
    /// Current 11-state lifecycle state.
    pub state: OrderState,
    /// Orthogonal in-flight modify/cancel state.
    pub inflight: InflightOp,
    /// Exact seen `broker_fill_id` set (deterministic `BTreeSet` per `ARCH-01`).
    pub seen_fill_ids: BTreeSet<String>,
    /// Cumulative notional (`sum(qty * price_1e4)`) in `i128` for exact VWAP.
    fill_notional_1e4: i128,
    /// Counter of absorbed stale/duplicate broker events.
    pub stale_events_dropped: u64,
    /// Last deterministic update timestamp (UTC ns).
    pub updated_ts_ns: i64,
    /// Optional terminal rejection reason.
    pub reject_reason: Option<String>,
}

impl OrderRecord {
    /// Construct a new order in [`OrderState::Created`].
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        client_order_id: ClientOrderId,
        strategy_id: u32,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
        intent: OrderIntent,
        side: Side,
        order_type: OrderType,
        product: ProductType,
        validity: Validity,
        qty: u32,
        limit_price: Price,
        now_ns: i64,
    ) -> Result<Self, OmsError> {
        if qty == 0 {
            return Err(OmsError::InvalidParam("qty must be > 0".to_string()));
        }
        let broker_tag = client_order_id.to_broker_tag();
        Ok(Self {
            client_order_id,
            broker_tag,
            broker_order_id: None,
            strategy_id,
            broker_id,
            instrument_key,
            intent,
            side,
            order_type,
            product,
            validity,
            qty,
            filled_qty: 0,
            limit_price,
            avg_fill_price: Price(0),
            state: OrderState::Created,
            inflight: InflightOp::None,
            seen_fill_ids: BTreeSet::new(),
            fill_notional_1e4: 0,
            stale_events_dropped: 0,
            updated_ts_ns: now_ns,
            reject_reason: None,
        })
    }

    /// Remaining unfilled quantity (`qty - filled_qty`).
    #[must_use]
    pub const fn remaining_qty(&self) -> u32 {
        self.qty.saturating_sub(self.filled_qty)
    }

    /// Apply an [`OmsEvent`] enforcing strict monotonic rank progress and fill deduplication.
    pub fn apply(&mut self, event: OmsEvent, now_ns: i64) -> Result<TransitionOutcome, OmsError> {
        use OrderState::*;

        // Terminal absorbing states drop late broker echoes idempotently, except duplicate fill
        // dedup (already dropped) or illegal brand-new overfills.
        if self.state.is_terminal() {
            match &event {
                OmsEvent::Fill { broker_fill_id, .. }
                    if self.seen_fill_ids.contains(broker_fill_id) =>
                {
                    self.stale_events_dropped = self.stale_events_dropped.saturating_add(1);
                    return Ok(TransitionOutcome::StaleOrDuplicateDropped);
                }
                OmsEvent::BrokerAck { .. }
                | OmsEvent::TransportTimeout
                | OmsEvent::CancelAck
                | OmsEvent::Expire
                | OmsEvent::Reject { .. } => {
                    self.stale_events_dropped = self.stale_events_dropped.saturating_add(1);
                    return Ok(TransitionOutcome::StaleOrDuplicateDropped);
                }
                _ => {
                    return Err(OmsError::IllegalTransition {
                        from: self.state,
                        event: "terminal_mutation",
                    });
                }
            }
        }

        let prev_rank = self.state.rank();

        let outcome = match event {
            OmsEvent::RiskApproved => match self.state {
                Created => {
                    self.state = RiskChecked;
                    TransitionOutcome::Applied
                }
                _ => {
                    return Err(OmsError::IllegalTransition {
                        from: self.state,
                        event: "RiskApproved",
                    });
                }
            },
            OmsEvent::HoldForApproval => match self.state {
                RiskChecked => {
                    self.state = PendingApproval;
                    TransitionOutcome::Applied
                }
                _ => {
                    return Err(OmsError::IllegalTransition {
                        from: self.state,
                        event: "HoldForApproval",
                    });
                }
            },
            OmsEvent::SubmitToBroker => match self.state {
                RiskChecked | PendingApproval => {
                    self.state = Submitted;
                    TransitionOutcome::Applied
                }
                _ => {
                    return Err(OmsError::IllegalTransition {
                        from: self.state,
                        event: "SubmitToBroker",
                    });
                }
            },
            OmsEvent::TransportTimeout => match self.state {
                Submitted => {
                    self.state = Ambiguous;
                    TransitionOutcome::Applied
                }
                Ambiguous | Acked | PartiallyFilled => {
                    self.stale_events_dropped = self.stale_events_dropped.saturating_add(1);
                    TransitionOutcome::StaleOrDuplicateDropped
                }
                _ => {
                    return Err(OmsError::IllegalTransition {
                        from: self.state,
                        event: "TransportTimeout",
                    });
                }
            },
            OmsEvent::BrokerAck { broker_order_id } => match self.state {
                Submitted | Ambiguous => {
                    self.broker_order_id = Some(broker_order_id);
                    self.state = Acked;
                    TransitionOutcome::Applied
                }
                Acked | PartiallyFilled => {
                    if self.broker_order_id.is_none() {
                        self.broker_order_id = Some(broker_order_id);
                    }
                    self.stale_events_dropped = self.stale_events_dropped.saturating_add(1);
                    TransitionOutcome::StaleOrDuplicateDropped
                }
                _ => {
                    return Err(OmsError::IllegalTransition {
                        from: self.state,
                        event: "BrokerAck",
                    });
                }
            },
            OmsEvent::Fill {
                broker_fill_id,
                qty,
                price,
                is_virtual_netting: _,
            } => {
                if qty == 0 || price.0 <= 0 {
                    return Err(OmsError::InvalidParam(
                        "fill qty and price must be > 0".to_string(),
                    ));
                }
                if !matches!(self.state, Submitted | Ambiguous | Acked | PartiallyFilled) {
                    return Err(OmsError::IllegalTransition {
                        from: self.state,
                        event: "Fill",
                    });
                }
                if !self.seen_fill_ids.insert(broker_fill_id) {
                    self.stale_events_dropped = self.stale_events_dropped.saturating_add(1);
                    return Ok(TransitionOutcome::StaleOrDuplicateDropped);
                }
                let next_filled = self.filled_qty.saturating_add(qty);
                if next_filled > self.qty {
                    return Err(OmsError::Overfill {
                        filled: self.filled_qty,
                        delta: qty,
                        qty: self.qty,
                    });
                }
                self.fill_notional_1e4 += i128::from(qty) * i128::from(price.0);
                self.filled_qty = next_filled;
                let denom = i128::from(self.filled_qty);
                self.avg_fill_price = Price(((self.fill_notional_1e4 + denom / 2) / denom) as i64);
                if self.filled_qty == self.qty {
                    self.state = Filled;
                    self.inflight = InflightOp::None;
                } else {
                    self.state = PartiallyFilled;
                }
                TransitionOutcome::Applied
            }
            OmsEvent::RequestModify => match self.state {
                Acked | PartiallyFilled => {
                    self.inflight = InflightOp::PendingModify;
                    TransitionOutcome::Applied
                }
                _ => {
                    return Err(OmsError::IllegalTransition {
                        from: self.state,
                        event: "RequestModify",
                    });
                }
            },
            OmsEvent::ResolveModify {
                new_limit_price,
                new_qty,
            } => {
                if let Some(px) = new_limit_price {
                    self.limit_price = px;
                }
                if let Some(q) = new_qty {
                    if q < self.filled_qty || q == 0 {
                        return Err(OmsError::InvalidParam(
                            "modified qty cannot be below filled_qty or zero".to_string(),
                        ));
                    }
                    self.qty = q;
                    if self.filled_qty == self.qty {
                        self.state = Filled;
                    }
                }
                self.inflight = InflightOp::None;
                TransitionOutcome::Applied
            }
            OmsEvent::RequestCancel => match self.state {
                Submitted | Ambiguous | Acked | PartiallyFilled => {
                    self.inflight = InflightOp::PendingCancel;
                    TransitionOutcome::Applied
                }
                _ => {
                    return Err(OmsError::IllegalTransition {
                        from: self.state,
                        event: "RequestCancel",
                    });
                }
            },
            OmsEvent::CancelAck => match self.state {
                Created | RiskChecked | PendingApproval | Submitted | Ambiguous | Acked
                | PartiallyFilled => {
                    self.state = Cancelled;
                    self.inflight = InflightOp::None;
                    TransitionOutcome::Applied
                }
                _ => {
                    return Err(OmsError::IllegalTransition {
                        from: self.state,
                        event: "CancelAck",
                    });
                }
            },
            OmsEvent::Reject { reason } => match self.state {
                Created | RiskChecked | PendingApproval | Submitted | Ambiguous => {
                    self.state = Rejected;
                    self.inflight = InflightOp::None;
                    self.reject_reason = Some(reason);
                    TransitionOutcome::Applied
                }
                _ => {
                    return Err(OmsError::IllegalTransition {
                        from: self.state,
                        event: "Reject",
                    });
                }
            },
            OmsEvent::Expire => match self.state {
                PendingApproval | Submitted | Ambiguous | Acked | PartiallyFilled => {
                    self.state = Expired;
                    self.inflight = InflightOp::None;
                    TransitionOutcome::Applied
                }
                _ => {
                    return Err(OmsError::IllegalTransition {
                        from: self.state,
                        event: "Expire",
                    });
                }
            },
        };

        debug_assert!(self.state.rank() >= prev_rank);
        if outcome == TransitionOutcome::Applied {
            self.updated_ts_ns = now_ns;
        }
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_order() -> OrderRecord {
        let cid: ClientOrderId = "TF-P-20456-01-00000001".parse().expect("cid");
        OrderRecord::new(
            cid,
            1,
            BrokerId::Dhan,
            InstrumentKey(42),
            OrderIntent::Opening,
            Side::Buy,
            OrderType::Limit,
            ProductType::Mis,
            Validity::Day,
            100,
            Price(1_500_000),
            1_000,
        )
        .expect("order")
    }

    #[test]
    fn forward_only_11_state_transitions_dedup_and_stale_echo_drop() {
        let mut o = sample_order();
        assert_eq!(o.state.rank(), 0);
        assert_eq!(
            o.apply(OmsEvent::RiskApproved, 1_100),
            Ok(TransitionOutcome::Applied)
        );
        assert_eq!(o.state, OrderState::RiskChecked);
        assert_eq!(
            o.apply(OmsEvent::SubmitToBroker, 1_200),
            Ok(TransitionOutcome::Applied)
        );
        assert_eq!(
            o.apply(OmsEvent::TransportTimeout, 1_300),
            Ok(TransitionOutcome::Applied)
        );
        assert_eq!(o.state, OrderState::Ambiguous);
        assert_eq!(
            o.apply(
                OmsEvent::BrokerAck {
                    broker_order_id: "B-1".to_string()
                },
                1_400
            ),
            Ok(TransitionOutcome::Applied)
        );
        assert_eq!(o.state, OrderState::Acked);

        // Partial fill + duplicate fill drop + final fill.
        assert_eq!(
            o.apply(
                OmsEvent::Fill {
                    broker_fill_id: "F-1".to_string(),
                    qty: 40,
                    price: Price(1_500_000),
                    is_virtual_netting: false,
                },
                1_500
            ),
            Ok(TransitionOutcome::Applied)
        );
        assert_eq!(o.state, OrderState::PartiallyFilled);
        assert_eq!(
            o.apply(
                OmsEvent::Fill {
                    broker_fill_id: "F-1".to_string(),
                    qty: 40,
                    price: Price(1_500_000),
                    is_virtual_netting: false,
                },
                1_501
            ),
            Ok(TransitionOutcome::StaleOrDuplicateDropped)
        );
        assert_eq!(o.filled_qty, 40);

        // Late BrokerAck after PartiallyFilled is absorbed idempotently.
        assert_eq!(
            o.apply(
                OmsEvent::BrokerAck {
                    broker_order_id: "B-1".to_string()
                },
                1_502
            ),
            Ok(TransitionOutcome::StaleOrDuplicateDropped)
        );

        assert_eq!(
            o.apply(
                OmsEvent::Fill {
                    broker_fill_id: "F-2".to_string(),
                    qty: 60,
                    price: Price(1_510_000),
                    is_virtual_netting: false,
                },
                1_600
            ),
            Ok(TransitionOutcome::Applied)
        );
        assert_eq!(o.state, OrderState::Filled);
        assert_eq!(o.avg_fill_price, Price(1_506_000));

        // Backward transition after terminal Filled is rejected.
        assert!(o.apply(OmsEvent::RiskApproved, 1_700).is_err());
    }
}
