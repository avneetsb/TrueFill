//! Fyers General WebSocket private order, trade, and position stream decoder feeding `EXEC_HOT`
//! (`tf-p1-f13-t3`), with monotonic sequence tracking and zero raw secret logging.

use serde::{Deserialize, Serialize};
use tf_core::broker::BrokerId;
use tf_core::fixed_point::Price;
use thiserror::Error;

/// Normalized private execution event emitted onto `EXEC_HOT` from Fyers General WebSocket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrokerOrderEvent {
    /// Order lifecycle update (`OPEN`, `TRADED`, `CANCELLED`, `REJECTED`).
    OrderUpdate {
        /// Owning broker (`Fyers = 3`).
        broker_id: BrokerId,
        /// Broker order ID.
        broker_order_id: String,
        /// Optional 18-char TrueFill `broker_tag`.
        broker_tag: Option<String>,
        /// Broker symbol name.
        symbol: String,
        /// Normalized status string.
        status: String,
        /// Filled quantity.
        filled_qty: u32,
        /// Total order quantity.
        total_qty: u32,
        /// Limit/traded price in `1e-4` INR.
        price: Price,
        /// Monotonic stream sequence number.
        stream_seq: u64,
    },
    /// Real-time private trade fill event.
    TradeFill {
        /// Owning broker (`Fyers = 3`).
        broker_id: BrokerId,
        /// Broker order ID.
        broker_order_id: String,
        /// Exchange trade ID.
        trade_id: String,
        /// Executed quantity.
        fill_qty: u32,
        /// Execution price in `1e-4` INR.
        fill_price: Price,
        /// Monotonic stream sequence number.
        stream_seq: u64,
    },
    /// Private net position update.
    PositionUpdate {
        /// Owning broker (`Fyers = 3`).
        broker_id: BrokerId,
        /// Broker symbol name.
        symbol: String,
        /// Signed net quantity.
        net_qty: i32,
        /// Net average price in `1e-4` INR.
        avg_price: Price,
        /// Monotonic stream sequence number.
        stream_seq: u64,
    },
}

/// Errors decoding Fyers General WebSocket JSON frames.
#[derive(Debug, Error)]
pub enum FyersGeneralWsError {
    /// Malformed JSON frame.
    #[error("invalid fyers general ws json: {0}")]
    Json(#[from] serde_json::Error),
    /// Unknown or unsupported private event envelope.
    #[error("unsupported fyers general ws frame")]
    UnsupportedFrame,
    /// Non-finite or negative price value.
    #[error("invalid price in fyers private frame")]
    InvalidPrice,
}

#[derive(Debug, Deserialize)]
struct FyersRawEnvelope {
    #[serde(default)]
    orders: Option<FyersRawOrder>,
    #[serde(default)]
    trades: Option<FyersRawTrade>,
    #[serde(default)]
    positions: Option<FyersRawPosition>,
}

#[derive(Debug, Deserialize)]
struct FyersRawOrder {
    id: String,
    #[serde(default, rename = "orderTag")]
    order_tag: Option<String>,
    symbol: String,
    status: i32,
    #[serde(default, rename = "filledQty")]
    filled_qty: u32,
    #[serde(default)]
    qty: u32,
    #[serde(default, rename = "limitPrice")]
    limit_price: f64,
    #[serde(default, rename = "tradedPrice")]
    traded_price: f64,
}

#[derive(Debug, Deserialize)]
struct FyersRawTrade {
    #[serde(rename = "orderNumber")]
    order_number: String,
    #[serde(rename = "tradeNumber")]
    trade_number: String,
    #[serde(rename = "tradedQty")]
    traded_qty: u32,
    #[serde(rename = "tradePrice")]
    trade_price: f64,
}

#[derive(Debug, Deserialize)]
struct FyersRawPosition {
    symbol: String,
    #[serde(rename = "netQty")]
    net_qty: i32,
    #[serde(default, rename = "netAvg")]
    net_avg: f64,
}

fn f64_to_price_1e4(raw: f64) -> Result<Price, FyersGeneralWsError> {
    if !raw.is_finite() || raw < 0.0 {
        return Err(FyersGeneralWsError::InvalidPrice);
    }
    let scaled = (raw * 10_000.0).round();
    if !scaled.is_finite() || scaled < 0.0 || scaled > (i64::MAX as f64) {
        return Err(FyersGeneralWsError::InvalidPrice);
    }
    Ok(Price(scaled as i64))
}

fn map_fyers_order_status(code: i32) -> &'static str {
    match code {
        1 => "CANCELLED",
        2 => "FILLED",
        4 => "TRANSIT",
        5 => "REJECTED",
        6 => "OPEN",
        _ => "UNKNOWN",
    }
}

/// Stateful decoder for Fyers General private order/trade/position WS frames.
#[derive(Debug, Default)]
pub struct FyersGeneralWsDecoder {
    last_seq: u64,
}

impl FyersGeneralWsDecoder {
    /// Decode one Fyers General WS JSON message into a normalized [`BrokerOrderEvent`],
    /// stamping a strictly monotonic `stream_seq`.
    pub fn decode_json(&mut self, raw_json: &str) -> Result<BrokerOrderEvent, FyersGeneralWsError> {
        let env: FyersRawEnvelope = serde_json::from_str(raw_json)?;
        self.last_seq = self.last_seq.saturating_add(1);
        let stream_seq = self.last_seq;

        if let Some(o) = env.orders {
            let px = if o.traded_price > 0.0 {
                f64_to_price_1e4(o.traded_price)?
            } else {
                f64_to_price_1e4(o.limit_price)?
            };
            return Ok(BrokerOrderEvent::OrderUpdate {
                broker_id: BrokerId::Fyers,
                broker_order_id: o.id,
                broker_tag: o.order_tag,
                symbol: o.symbol,
                status: map_fyers_order_status(o.status).to_string(),
                filled_qty: o.filled_qty,
                total_qty: o.qty,
                price: px,
                stream_seq,
            });
        }

        if let Some(t) = env.trades {
            return Ok(BrokerOrderEvent::TradeFill {
                broker_id: BrokerId::Fyers,
                broker_order_id: t.order_number,
                trade_id: t.trade_number,
                fill_qty: t.traded_qty,
                fill_price: f64_to_price_1e4(t.trade_price)?,
                stream_seq,
            });
        }

        if let Some(p) = env.positions {
            return Ok(BrokerOrderEvent::PositionUpdate {
                broker_id: BrokerId::Fyers,
                symbol: p.symbol,
                net_qty: p.net_qty,
                avg_price: f64_to_price_1e4(p.net_avg)?,
                stream_seq,
            });
        }

        Err(FyersGeneralWsError::UnsupportedFrame)
    }

    /// Last emitted monotonic private-stream sequence number.
    #[must_use]
    pub const fn last_seq(&self) -> u64 {
        self.last_seq
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_fyers_order_trade_and_position_frames_monotonically() {
        let mut dec = FyersGeneralWsDecoder::default();

        let order_json = r#"{"orders":{"id":"240915000123","orderTag":"TFL204560100000007","symbol":"MCX:CRUDEOIL26APR","status":2,"filledQty":100,"qty":100,"limitPrice":6425.0,"tradedPrice":6424.5}}"#;
        let ev1 = dec.decode_json(order_json).expect("order ok");
        assert_eq!(
            ev1,
            BrokerOrderEvent::OrderUpdate {
                broker_id: BrokerId::Fyers,
                broker_order_id: "240915000123".to_string(),
                broker_tag: Some("TFL204560100000007".to_string()),
                symbol: "MCX:CRUDEOIL26APR".to_string(),
                status: "FILLED".to_string(),
                filled_qty: 100,
                total_qty: 100,
                price: Price(64_245_000),
                stream_seq: 1,
            }
        );

        let trade_json = r#"{"trades":{"orderNumber":"240915000123","tradeNumber":"TRD-99","tradedQty":100,"tradePrice":6424.5}}"#;
        let ev2 = dec.decode_json(trade_json).expect("trade ok");
        assert!(matches!(
            ev2,
            BrokerOrderEvent::TradeFill {
                fill_qty: 100,
                fill_price: Price(64_245_000),
                stream_seq: 2,
                ..
            }
        ));

        let pos_json =
            r#"{"positions":{"symbol":"MCX:CRUDEOIL26APR","netQty":100,"netAvg":6424.5}}"#;
        let ev3 = dec.decode_json(pos_json).expect("pos ok");
        assert!(matches!(
            ev3,
            BrokerOrderEvent::PositionUpdate {
                net_qty: 100,
                avg_price: Price(64_245_000),
                stream_seq: 3,
                ..
            }
        ));
        assert_eq!(dec.last_seq(), 3);
    }
}
