//! Exchange-Resident `Disaster SL-L` Mirror (`oms_disaster_sl_links`) & `RACE-21`
//! Atomic Cancel-or-Replace Double-Exit Guard (`tf-p2-f12-t2`, `ARCH-01` pure deterministic).
//!
//! Guarantees two invariants:
//! 1. Every filled risk-opening leg arms an exchange-resident collared `OrderType::Sl`
//!    (NEVER `OrderType::Slm`, which is prohibited on NSE options) whose limit price is
//!    derived via [`crate::mpp_collar::compute_mpp_limit_price`].
//! 2. Before any normal/target exit executes on that leg, the `RACE-21` coordinator either
//!    transitions the link to `CancelPendingBeforeExit` and waits for terminal `ConfirmedDead`,
//!    or converts the live `SL-L` via a single atomic broker `MODIFY`. If the broker reports
//!    the `SL-L` already `FilledRace` / triggered, the redundant exit is aborted immediately
//!    with remaining qty forced strictly to `0` (preventing accidental position flips).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, ClientOrderId, InstrumentKey, Price};

use crate::fsm::{OmsError, OrderType, Side};
use crate::mpp_collar::{compute_mpp_limit_price, enforce_mpp_dispatch_guard};

/// Lifecycle state matching `m0023` `oms_disaster_sl_links.state`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DisasterSlState {
    /// SL-L submitted to broker, awaiting exchange confirmation.
    AttachPending,
    /// SL-L confirmed live on exchange (`ARMED`).
    Active,
    /// SL-L quantity resize (`RACE-22`) in flight at broker.
    ModifyPending,
    /// Exit requested: cancelling live SL-L first and holding normal exit (`RACE-21`).
    CancelPendingBeforeExit,
    /// SL-L triggered or filled at exchange during exit race — redundant exit MUST abort!
    FilledRace,
    /// SL-L terminally cancelled/replaced and confirmed dead on exchange.
    ConfirmedDead,
}

impl DisasterSlState {
    /// Returns `true` when the SL-L is still potentially live at the exchange.
    #[must_use]
    pub const fn is_live(self) -> bool {
        matches!(
            self,
            Self::AttachPending
                | Self::Active
                | Self::ModifyPending
                | Self::CancelPendingBeforeExit
        )
    }
}

/// Strategy for coordinating a normal exit against an armed Disaster SL-L (`RACE-21`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExitCoordinationMode {
    /// Cancel SL-L first, hold exit in `CancelPendingBeforeExit`, release exit ONLY on `CancelConfirmed`.
    CancelAndWaitTerminal,
    /// Convert existing exchange SL-L directly into a collared marketable limit exit via single broker `MODIFY`.
    AtomicModifyCancelOrReplace,
}

/// Outbound collared `SL-L` order specification emitted when arming a protective stop.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisasterSlOrderSpec {
    /// Protective SL client order ID.
    pub sl_client_order_id: ClientOrderId,
    /// Always [`OrderType::Sl`] (never `Slm` or `Market`).
    pub order_type: OrderType,
    /// Protective exit side (opposite of entry side).
    pub exit_side: Side,
    /// Protected quantity (`== abs(net_open_qty)`).
    pub qty: u32,
    /// Exchange stop trigger price in `1e-4` INR.
    pub trigger_price: Price,
    /// Collared MPP limit price in `1e-4` INR derived via [`compute_mpp_limit_price`].
    pub limit_price: Price,
}

/// Persisted mirror record matching `m0023` `oms_disaster_sl_links`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisasterSlLink {
    /// Owning broker.
    pub broker_id: BrokerId,
    /// Owning strategy ID.
    pub strategy_id: u32,
    /// Canonical instrument key.
    pub instrument_key: InstrumentKey,
    /// Signed open net position quantity protected by this SL-L.
    pub position_net_qty: i32,
    /// Protective SL-L client order ID.
    pub sl_client_order_id: ClientOrderId,
    /// Broker-assigned order ID once acked.
    pub sl_broker_order_id: Option<String>,
    /// Protective exit side.
    pub exit_side: Side,
    /// Current exchange-resident SL-L quantity.
    pub sl_qty: u32,
    /// Exchange stop trigger price (`1e-4` INR).
    pub trigger_price: Price,
    /// Collared MPP limit price (`1e-4` INR).
    pub limit_price: Price,
    /// Monotonic `RACE-22` causal position sequence number (`>= 1`).
    pub sl_resize_seq: u64,
    /// Current mirror state.
    pub state: DisasterSlState,
    /// Pending normal exit request held until `CancelConfirmed` (if `CancelAndWaitTerminal`).
    pub pending_exit_qty: u32,
    /// Last deterministic update timestamp (UTC ns).
    pub updated_at_ns: i64,
}

/// Deterministic action emitted by [`DisasterSlRegistry::prepare_exit_race21`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExitCoordinationPlan {
    /// No active Disaster SL-L exists for this leg; safe to dispatch normal exit directly.
    ProceedDirectly {
        /// Exit quantity to dispatch.
        exit_qty: u32,
    },
    /// Cancel SL-L first and hold normal exit until terminal cancel ack arrives.
    CancelSlAndHoldExit {
        /// SL-L client order ID to cancel.
        sl_client_order_id: ClientOrderId,
        /// Held exit quantity waiting for confirmation.
        held_exit_qty: u32,
    },
    /// Single atomic broker `MODIFY` converting the live SL-L directly into a marketable limit exit.
    AtomicModifySlToExit {
        /// SL-L client order ID to modify.
        sl_client_order_id: ClientOrderId,
        /// New collared marketable limit price.
        new_limit_price: Price,
        /// Target exit quantity.
        exit_qty: u32,
    },
    /// `RACE-21`: SL-L already filled/triggered — abort redundant exit and force remaining qty to `0`!
    AbortRedundantExitRace21 {
        /// Remaining exit quantity strictly forced to `0`.
        remaining_qty: u32,
        /// Diagnostic reason for incident log.
        reason: &'static str,
    },
}

/// Inbound broker event concerning an exchange-resident Disaster SL-L.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DisasterSlBrokerEvent {
    /// Broker acked attachment of SL-L.
    AttachAck {
        /// Broker order ID.
        broker_order_id: String,
    },
    /// Broker confirmed cancellation of SL-L (`CONFIRMED_DEAD`).
    CancelConfirmed,
    /// Broker reported SL-L already triggered or filled at exchange (`RACE-21`!).
    TriggeredOrFilled {
        /// Filled quantity reported by broker.
        filled_qty: u32,
    },
    /// Broker rejected SL-L attachment (triggers Alerting `P0`).
    AttachRejected {
        /// Broker reject reason.
        reason: String,
    },
}

/// Outcome of processing a [`DisasterSlBrokerEvent`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlBrokerEventOutcome {
    /// SL-L is now confirmed active (`ARMED`).
    Armed,
    /// Cancel confirmed while exit was waiting -> release held exit order now!
    ReleaseHeldExit {
        /// Quantity to dispatch for the released normal exit.
        exit_qty: u32,
    },
    /// Cancel confirmed with no waiting exit.
    ConfirmedDead,
    /// `RACE-21`: SL-L filled/triggered before cancel completed — abort held exit (`remaining_qty = 0`)!
    AbortHeldExitRace21 {
        /// Remaining exit quantity forced strictly to `0`.
        remaining_qty: u32,
        /// Filled SL quantity.
        sl_filled_qty: u32,
    },
    /// Attachment failed -> emit `P0` alert and trigger protective flatten.
    AttachFailedP0 {
        /// Broker rejection detail.
        reason: String,
    },
    /// Unknown or already-terminal link event absorbed idempotently.
    Ignored,
}

/// Construct a mandatory collared `OrderType::Sl` protective order (never `Slm`/`Market`).
#[allow(clippy::too_many_arguments)]
pub fn build_disaster_sl_order(
    sl_client_order_id: ClientOrderId,
    entry_side: Side,
    qty: u32,
    trigger_price: Price,
    tick_size_1e4: i64,
    collar_bps: u32,
    circuit_low_1e4: Price,
    circuit_high_1e4: Price,
) -> Result<DisasterSlOrderSpec, OmsError> {
    if qty == 0 {
        return Err(OmsError::InvalidParam("SL-L qty must be > 0".to_string()));
    }
    let exit_side = entry_side.opposite();
    let limit_price = compute_mpp_limit_price(
        exit_side,
        trigger_price,
        trigger_price,
        tick_size_1e4,
        collar_bps,
        circuit_low_1e4,
        circuit_high_1e4,
    )?;
    enforce_mpp_dispatch_guard(OrderType::Sl, limit_price)?;
    Ok(DisasterSlOrderSpec {
        sl_client_order_id,
        order_type: OrderType::Sl,
        exit_side,
        qty,
        trigger_price,
        limit_price,
    })
}

/// Pure deterministic registry tracking `oms_disaster_sl_links` and enforcing `RACE-21` (`ARCH-01`).
#[derive(Clone, Debug, Default)]
pub struct DisasterSlRegistry {
    links: BTreeMap<(u8, u32, InstrumentKey), DisasterSlLink>,
}

impl DisasterSlRegistry {
    /// Arm a new exchange-resident collared `SL-L` link immediately upon risk-opening fill.
    #[allow(clippy::too_many_arguments)]
    pub fn arm_on_entry_fill(
        &mut self,
        broker_id: BrokerId,
        strategy_id: u32,
        instrument_key: InstrumentKey,
        position_net_qty: i32,
        spec: &DisasterSlOrderSpec,
        position_seq: u64,
        now_ns: i64,
    ) -> Result<&DisasterSlLink, OmsError> {
        enforce_mpp_dispatch_guard(spec.order_type, spec.limit_price)?;
        if spec.order_type != OrderType::Sl {
            return Err(OmsError::UncollaredMarketOrderDenied {
                order_type: spec.order_type,
            });
        }
        let key = (broker_id as u8, strategy_id, instrument_key);
        let link = DisasterSlLink {
            broker_id,
            strategy_id,
            instrument_key,
            position_net_qty,
            sl_client_order_id: spec.sl_client_order_id,
            sl_broker_order_id: None,
            exit_side: spec.exit_side,
            sl_qty: spec.qty,
            trigger_price: spec.trigger_price,
            limit_price: spec.limit_price,
            sl_resize_seq: position_seq.max(1),
            state: DisasterSlState::AttachPending,
            pending_exit_qty: 0,
            updated_at_ns: now_ns,
        };
        self.links.insert(key, link);
        self.links
            .get(&key)
            .ok_or_else(|| OmsError::InvalidParam("failed to store SL-L link".to_string()))
    }

    /// Borrow an existing link by `(broker_id, strategy_id, instrument_key)`.
    #[must_use]
    pub fn get(
        &self,
        broker_id: BrokerId,
        strategy_id: u32,
        instrument_key: InstrumentKey,
    ) -> Option<&DisasterSlLink> {
        self.links
            .get(&(broker_id as u8, strategy_id, instrument_key))
    }

    /// Mutable borrow for coordinated `RACE-22` resize updates.
    pub fn get_mut(
        &mut self,
        broker_id: BrokerId,
        strategy_id: u32,
        instrument_key: InstrumentKey,
    ) -> Option<&mut DisasterSlLink> {
        self.links
            .get_mut(&(broker_id as u8, strategy_id, instrument_key))
    }

    /// Iterate all tracked links in deterministic key order.
    pub fn iter(&self) -> impl Iterator<Item = &DisasterSlLink> {
        self.links.values()
    }

    /// Coordinate a normal or target exit against an exchange-resident Disaster SL-L (`RACE-21`).
    ///
    /// - If SL-L is already `FilledRace` -> aborts redundant exit immediately (`remaining_qty = 0`).
    /// - If `CancelAndWaitTerminal` -> transitions atomically to `CancelPendingBeforeExit` and holds exit.
    /// - If `AtomicModifyCancelOrReplace` -> converts live SL-L via single broker `MODIFY`.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_exit_race21(
        &mut self,
        broker_id: BrokerId,
        strategy_id: u32,
        instrument_key: InstrumentKey,
        desired_exit_qty: u32,
        mode: ExitCoordinationMode,
        exit_limit_price: Price,
        now_ns: i64,
    ) -> Result<ExitCoordinationPlan, OmsError> {
        let key = (broker_id as u8, strategy_id, instrument_key);
        let Some(link) = self.links.get_mut(&key) else {
            return Ok(ExitCoordinationPlan::ProceedDirectly {
                exit_qty: desired_exit_qty,
            });
        };

        match link.state {
            DisasterSlState::FilledRace => Ok(ExitCoordinationPlan::AbortRedundantExitRace21 {
                remaining_qty: 0,
                reason: "RACE-21: disaster SL-L already filled/triggered at exchange",
            }),
            DisasterSlState::ConfirmedDead => Ok(ExitCoordinationPlan::ProceedDirectly {
                exit_qty: desired_exit_qty,
            }),
            DisasterSlState::CancelPendingBeforeExit => {
                // Already waiting for cancel terminal ack; keep holding exit idempotently.
                Ok(ExitCoordinationPlan::CancelSlAndHoldExit {
                    sl_client_order_id: link.sl_client_order_id,
                    held_exit_qty: link.pending_exit_qty.max(desired_exit_qty),
                })
            }
            DisasterSlState::AttachPending
            | DisasterSlState::Active
            | DisasterSlState::ModifyPending => match mode {
                ExitCoordinationMode::CancelAndWaitTerminal => {
                    link.state = DisasterSlState::CancelPendingBeforeExit;
                    link.pending_exit_qty = desired_exit_qty;
                    link.updated_at_ns = now_ns;
                    Ok(ExitCoordinationPlan::CancelSlAndHoldExit {
                        sl_client_order_id: link.sl_client_order_id,
                        held_exit_qty: desired_exit_qty,
                    })
                }
                ExitCoordinationMode::AtomicModifyCancelOrReplace => {
                    enforce_mpp_dispatch_guard(OrderType::Limit, exit_limit_price)?;
                    link.state = DisasterSlState::ModifyPending;
                    link.limit_price = exit_limit_price;
                    link.sl_qty = desired_exit_qty;
                    link.pending_exit_qty = 0;
                    link.updated_at_ns = now_ns;
                    Ok(ExitCoordinationPlan::AtomicModifySlToExit {
                        sl_client_order_id: link.sl_client_order_id,
                        new_limit_price: exit_limit_price,
                        exit_qty: desired_exit_qty,
                    })
                }
            },
        }
    }

    /// Apply an asynchronous broker SL-L lifecycle event, completing `RACE-21` resolution.
    pub fn on_sl_broker_event(
        &mut self,
        broker_id: BrokerId,
        strategy_id: u32,
        instrument_key: InstrumentKey,
        event: DisasterSlBrokerEvent,
        now_ns: i64,
    ) -> SlBrokerEventOutcome {
        let key = (broker_id as u8, strategy_id, instrument_key);
        let Some(link) = self.links.get_mut(&key) else {
            return SlBrokerEventOutcome::Ignored;
        };

        match event {
            DisasterSlBrokerEvent::AttachAck { broker_order_id } => {
                link.sl_broker_order_id = Some(broker_order_id);
                if link.state == DisasterSlState::AttachPending {
                    link.state = DisasterSlState::Active;
                }
                link.updated_at_ns = now_ns;
                SlBrokerEventOutcome::Armed
            }
            DisasterSlBrokerEvent::CancelConfirmed => {
                let held = link.pending_exit_qty;
                link.pending_exit_qty = 0;
                link.sl_qty = 0;
                link.state = DisasterSlState::ConfirmedDead;
                link.updated_at_ns = now_ns;
                if held > 0 {
                    SlBrokerEventOutcome::ReleaseHeldExit { exit_qty: held }
                } else {
                    SlBrokerEventOutcome::ConfirmedDead
                }
            }
            DisasterSlBrokerEvent::TriggeredOrFilled { filled_qty } => {
                link.pending_exit_qty = 0;
                link.sl_qty = link.sl_qty.saturating_sub(filled_qty);
                link.position_net_qty = 0;
                link.state = DisasterSlState::FilledRace;
                link.updated_at_ns = now_ns;
                SlBrokerEventOutcome::AbortHeldExitRace21 {
                    remaining_qty: 0,
                    sl_filled_qty: filled_qty,
                }
            }
            DisasterSlBrokerEvent::AttachRejected { reason } => {
                link.state = DisasterSlState::ConfirmedDead;
                link.sl_qty = 0;
                link.updated_at_ns = now_ns;
                SlBrokerEventOutcome::AttachFailedP0 { reason }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_sl_spec() -> DisasterSlOrderSpec {
        let cid: ClientOrderId = "TF-L-20456-01-00000099".parse().expect("cid");
        build_disaster_sl_order(
            cid,
            Side::Buy,
            75,
            Price(1_900_000),
            500,
            100, // 1% collar below trigger
            Price(1_500_000),
            Price(2_500_000),
        )
        .expect("sl-l spec")
    }

    #[test]
    fn arms_collared_sl_l_and_enforces_race21_cancel_wait_and_double_exit_abort() {
        let spec = sample_sl_spec();
        assert_eq!(spec.order_type, OrderType::Sl);
        assert_eq!(spec.exit_side, Side::Sell);
        assert!(spec.limit_price < spec.trigger_price);
        assert_eq!(spec.limit_price.0 % 500, 0);

        let mut reg = DisasterSlRegistry::default();
        reg.arm_on_entry_fill(BrokerId::Dhan, 1, InstrumentKey(42), 75, &spec, 1, 1_000)
            .expect("arm");
        assert_eq!(
            reg.on_sl_broker_event(
                BrokerId::Dhan,
                1,
                InstrumentKey(42),
                DisasterSlBrokerEvent::AttachAck {
                    broker_order_id: "BRK-SL-1".to_string(),
                },
                1_100,
            ),
            SlBrokerEventOutcome::Armed
        );

        // Scenario A: Normal exit requests CancelAndWaitTerminal -> holds exit until CancelConfirmed.
        let plan = reg
            .prepare_exit_race21(
                BrokerId::Dhan,
                1,
                InstrumentKey(42),
                75,
                ExitCoordinationMode::CancelAndWaitTerminal,
                Price(2_050_000),
                2_000,
            )
            .expect("plan");
        assert_eq!(
            plan,
            ExitCoordinationPlan::CancelSlAndHoldExit {
                sl_client_order_id: spec.sl_client_order_id,
                held_exit_qty: 75,
            }
        );

        // RACE-21: Before cancel completes, broker reports SL-L already FILLED!
        // Held normal exit MUST abort immediately with remaining_qty == 0 (zero position flip!).
        let race = reg.on_sl_broker_event(
            BrokerId::Dhan,
            1,
            InstrumentKey(42),
            DisasterSlBrokerEvent::TriggeredOrFilled { filled_qty: 75 },
            2_050,
        );
        assert_eq!(
            race,
            SlBrokerEventOutcome::AbortHeldExitRace21 {
                remaining_qty: 0,
                sl_filled_qty: 75,
            }
        );

        // Any subsequent retry to exit that same leg ALSO aborts cleanly with remaining_qty == 0!
        let retry = reg
            .prepare_exit_race21(
                BrokerId::Dhan,
                1,
                InstrumentKey(42),
                75,
                ExitCoordinationMode::CancelAndWaitTerminal,
                Price(2_050_000),
                2_100,
            )
            .expect("retry");
        assert!(matches!(
            retry,
            ExitCoordinationPlan::AbortRedundantExitRace21 {
                remaining_qty: 0,
                ..
            }
        ));
    }

    #[test]
    fn releases_held_exit_on_cancel_confirmed_and_supports_atomic_modify() {
        let spec = sample_sl_spec();
        let mut reg = DisasterSlRegistry::default();
        reg.arm_on_entry_fill(BrokerId::Dhan, 2, InstrumentKey(7), 75, &spec, 1, 1_000)
            .expect("arm");
        reg.on_sl_broker_event(
            BrokerId::Dhan,
            2,
            InstrumentKey(7),
            DisasterSlBrokerEvent::AttachAck {
                broker_order_id: "BRK-SL-2".to_string(),
            },
            1_100,
        );

        // CancelAndWaitTerminal -> CancelConfirmed releases exact held exit qty.
        let _ = reg
            .prepare_exit_race21(
                BrokerId::Dhan,
                2,
                InstrumentKey(7),
                75,
                ExitCoordinationMode::CancelAndWaitTerminal,
                Price(2_100_000),
                2_000,
            )
            .expect("hold");
        assert_eq!(
            reg.on_sl_broker_event(
                BrokerId::Dhan,
                2,
                InstrumentKey(7),
                DisasterSlBrokerEvent::CancelConfirmed,
                2_050,
            ),
            SlBrokerEventOutcome::ReleaseHeldExit { exit_qty: 75 }
        );

        // Atomic Cancel-or-Replace modifies live SL-L directly into marketable limit exit.
        reg.arm_on_entry_fill(BrokerId::Dhan, 3, InstrumentKey(9), 75, &spec, 1, 3_000)
            .expect("arm3");
        let atomic = reg
            .prepare_exit_race21(
                BrokerId::Dhan,
                3,
                InstrumentKey(9),
                75,
                ExitCoordinationMode::AtomicModifyCancelOrReplace,
                Price(2_080_000),
                3_100,
            )
            .expect("atomic");
        assert_eq!(
            atomic,
            ExitCoordinationPlan::AtomicModifySlToExit {
                sl_client_order_id: spec.sl_client_order_id,
                new_limit_price: Price(2_080_000),
                exit_qty: 75,
            }
        );
    }
}
