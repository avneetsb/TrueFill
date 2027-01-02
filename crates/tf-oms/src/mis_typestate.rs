//! Compile-Time Intraday `MIS`-Only Automated Execution Typestate (`tf-p2-f13-t3`, `ARCH-14`).
//!
//! [`IntradayMisOrder<State>`] encapsulates a strictly private `ProductType::Mis` with zero
//! public constructor accepting `NRML`, `CNC`, `BO`, `CO`, or `MTF` for automated opening legs.
//! Broker wire encoders accept `&IntradayMisOrder<Approved>` exclusively for automated entries,
//! while [`EmergencyCloseOrder`] permits matching an accidental external/legacy position's
//! product type strictly for `RiskReducing` / `EmergencyFlatten` closures.

use core::marker::PhantomData;

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, ClientOrderId, InstrumentKey, OrderIntent, Price};

use crate::fsm::{OmsError, OrderType, ProductType, Side, Validity};
use crate::mpp_collar::enforce_mpp_dispatch_guard;

/// Typestate marker: newly constructed automated MIS order pending pre-trade checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draft;

/// Typestate marker: passed RMS/policy engine/approval gates/kill switch/MPP/CAS gates and eligible for broker wire encoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Approved;

/// Wire-ready automated intraday MIS order payload returned strictly from [`IntradayMisOrder<Approved>`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MisWireOrderPayload {
    /// Canonical 22-char client order ID.
    pub client_order_id: ClientOrderId,
    /// Owning broker.
    pub broker_id: BrokerId,
    /// Canonical instrument key.
    pub instrument_key: InstrumentKey,
    /// Strategy ID.
    pub strategy_id: u32,
    /// Order intent (`Opening` or `ScaleIn`).
    pub intent: OrderIntent,
    /// Execution side.
    pub side: Side,
    /// Collared order type (`Limit` or `Sl` — never blind `Market`/`Slm`).
    pub order_type: OrderType,
    /// Guaranteed intraday `MIS` product string.
    pub product_code: &'static str,
    /// Time-in-force validity.
    pub validity: Validity,
    /// Order quantity (`> 0`).
    pub qty: u32,
    /// Collared MPP limit price (`> 0`).
    pub limit_price: Price,
}

/// Compile-time intraday `MIS`-only automated order typestate (`ARCH-14`).
///
/// The `product` field is strictly private and unconditionally fixed to `ProductType::Mis`.
/// No public constructor exists to create an automated `NRML`, `CNC`, `MTF`, `BO`, or `CO`
/// opening order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntradayMisOrder<State> {
    client_order_id: ClientOrderId,
    broker_id: BrokerId,
    instrument_key: InstrumentKey,
    strategy_id: u32,
    intent: OrderIntent,
    side: Side,
    order_type: OrderType,
    // Strictly private: always ProductType::Mis.
    product: ProductType,
    validity: Validity,
    qty: u32,
    limit_price: Price,
    _state: PhantomData<State>,
}

impl IntradayMisOrder<Draft> {
    /// Construct a new automated intraday `MIS` order in [`Draft`] state.
    ///
    /// Rejects non-opening intents (use [`EmergencyCloseOrder`] for external/legacy closes),
    /// zero quantity, and blind uncollared `Market`/`Slm` order types.
    #[allow(clippy::too_many_arguments)]
    pub fn new_intraday_opening(
        client_order_id: ClientOrderId,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
        strategy_id: u32,
        intent: OrderIntent,
        side: Side,
        order_type: OrderType,
        validity: Validity,
        qty: u32,
        limit_price: Price,
    ) -> Result<Self, OmsError> {
        if qty == 0 {
            return Err(OmsError::InvalidParam("qty must be > 0".to_string()));
        }
        if !intent.increases_risk() {
            return Err(OmsError::InvalidParam(
                "IntradayMisOrder::new_intraday_opening requires Opening or ScaleIn intent"
                    .to_string(),
            ));
        }
        enforce_mpp_dispatch_guard(order_type, limit_price)?;
        Ok(Self {
            client_order_id,
            broker_id,
            instrument_key,
            strategy_id,
            intent,
            side,
            order_type,
            product: ProductType::Mis,
            validity,
            qty,
            limit_price,
            _state: PhantomData,
        })
    }

    /// Promote a validated [`Draft`] order to [`Approved`] after RMS/policy engine /kill switch/CAS gates pass.
    #[must_use]
    pub fn approve(self) -> IntradayMisOrder<Approved> {
        IntradayMisOrder {
            client_order_id: self.client_order_id,
            broker_id: self.broker_id,
            instrument_key: self.instrument_key,
            strategy_id: self.strategy_id,
            intent: self.intent,
            side: self.side,
            order_type: self.order_type,
            product: self.product,
            validity: self.validity,
            qty: self.qty,
            limit_price: self.limit_price,
            _state: PhantomData,
        }
    }
}

impl<State> IntradayMisOrder<State> {
    /// Guaranteed intraday product code (always [`ProductType::Mis`]).
    #[must_use]
    pub const fn product(&self) -> ProductType {
        self.product
    }

    /// Canonical client order ID.
    #[must_use]
    pub const fn client_order_id(&self) -> ClientOrderId {
        self.client_order_id
    }

    /// Target broker.
    #[must_use]
    pub const fn broker_id(&self) -> BrokerId {
        self.broker_id
    }

    /// Target instrument key.
    #[must_use]
    pub const fn instrument_key(&self) -> InstrumentKey {
        self.instrument_key
    }

    /// Order quantity.
    #[must_use]
    pub const fn qty(&self) -> u32 {
        self.qty
    }

    /// Collared limit price.
    #[must_use]
    pub const fn limit_price(&self) -> Price {
        self.limit_price
    }
}

impl IntradayMisOrder<Approved> {
    /// Encode an approved intraday `MIS` order for broker wire submission.
    ///
    /// Only `IntradayMisOrder<Approved>` exposes wire encoding for automated opening legs.
    #[must_use]
    pub fn to_wire_payload(&self) -> MisWireOrderPayload {
        MisWireOrderPayload {
            client_order_id: self.client_order_id,
            broker_id: self.broker_id,
            instrument_key: self.instrument_key,
            strategy_id: self.strategy_id,
            intent: self.intent,
            side: self.side,
            order_type: self.order_type,
            product_code: "MIS",
            validity: self.validity,
            qty: self.qty,
            limit_price: self.limit_price,
        }
    }
}

/// Strictly risk-reducing / emergency-flatten close order permitted to match an accidental
/// external or legacy position's product type ONLY when closing (`qty <= abs(open_pos)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmergencyCloseOrder {
    /// Canonical client order ID.
    pub client_order_id: ClientOrderId,
    /// Owning broker.
    pub broker_id: BrokerId,
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Strictly `RiskReducing` or `EmergencyFlatten`.
    pub intent: OrderIntent,
    /// Closing side.
    pub side: Side,
    /// Collared MPP limit/SL order type.
    pub order_type: OrderType,
    /// Product code matching the existing open position being closed.
    pub matching_position_product: ProductType,
    /// Close quantity strictly clamped `<= abs(open_pos_qty)`.
    pub qty: u32,
    /// Collared MPP limit price.
    pub limit_price: Price,
}

impl EmergencyCloseOrder {
    /// Construct a validated risk-reducing / emergency-flatten close order.
    #[allow(clippy::too_many_arguments)]
    pub fn new_risk_reducing_close(
        client_order_id: ClientOrderId,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
        intent: OrderIntent,
        side: Side,
        order_type: OrderType,
        matching_position_product: ProductType,
        open_position_abs_qty: u32,
        requested_close_qty: u32,
        limit_price: Price,
    ) -> Result<Self, OmsError> {
        if intent.increases_risk() {
            return Err(OmsError::InvalidParam(
                "EmergencyCloseOrder strictly forbids Opening/ScaleIn intents".to_string(),
            ));
        }
        if open_position_abs_qty == 0 || requested_close_qty == 0 {
            return Err(OmsError::InvalidParam(
                "close quantity and open position must be > 0".to_string(),
            ));
        }
        enforce_mpp_dispatch_guard(order_type, limit_price)?;
        // Position flip guard: never close more than abs(open_position).
        let safe_qty = requested_close_qty.min(open_position_abs_qty);
        Ok(Self {
            client_order_id,
            broker_id,
            instrument_key,
            intent,
            side,
            order_type,
            matching_position_product,
            qty: safe_qty,
            limit_price,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intraday_mis_typestate_locks_product_to_mis_and_rejects_blind_market_or_opening_close() {
        let cid: ClientOrderId = "TF-L-20456-01-00000123".parse().expect("cid");

        // Blind Market order denied even on IntradayMisOrder.
        assert!(matches!(
            IntradayMisOrder::new_intraday_opening(
                cid,
                BrokerId::Dhan,
                InstrumentKey(1),
                1,
                OrderIntent::Opening,
                Side::Buy,
                OrderType::Market,
                Validity::Day,
                75,
                Price(2_000_000),
            ),
            Err(OmsError::UncollaredMarketOrderDenied { .. })
        ));

        // Collared Limit opening constructs Draft -> Approved -> MIS wire payload.
        let draft = IntradayMisOrder::new_intraday_opening(
            cid,
            BrokerId::Dhan,
            InstrumentKey(1),
            1,
            OrderIntent::Opening,
            Side::Buy,
            OrderType::Limit,
            Validity::Day,
            75,
            Price(2_000_000),
        )
        .expect("draft");
        assert_eq!(draft.product(), ProductType::Mis);
        let approved = draft.approve();
        let wire = approved.to_wire_payload();
        assert_eq!(wire.product_code, "MIS");
        assert_eq!(wire.qty, 75);

        // EmergencyCloseOrder rejects Opening intent, clamps oversized close to open_pos_abs_qty.
        assert!(
            EmergencyCloseOrder::new_risk_reducing_close(
                cid,
                BrokerId::Zerodha,
                InstrumentKey(2),
                OrderIntent::Opening,
                Side::Sell,
                OrderType::Limit,
                ProductType::Mis,
                50,
                50,
                Price(1_500_000),
            )
            .is_err()
        );
        let close = EmergencyCloseOrder::new_risk_reducing_close(
            cid,
            BrokerId::Zerodha,
            InstrumentKey(2),
            OrderIntent::EmergencyFlatten,
            Side::Sell,
            OrderType::Limit,
            ProductType::Mis,
            50,
            100, // oversized -> clamped to 50!
            Price(1_500_000),
        )
        .expect("close");
        assert_eq!(close.qty, 50);
    }
}
