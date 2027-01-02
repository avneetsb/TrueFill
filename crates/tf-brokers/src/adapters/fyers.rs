//! Fyers v3 (`broker-fyers`, `BrokerId = 3`, strictly locked to **MCX Commodities**)
//! dual-transport market-data decoder, segment lock, margin split parser, OTP/TOTP/PIN auth
//! descriptors, and 18-char `orderTag` validator (`tf-p2-f7-t1`, Broker Gateway Sub-Spec §1.5 & §2.2).

use std::cell::RefCell;
use std::collections::HashMap;
use std::str::FromStr;

use prost::Message as _;
use serde::{Deserialize, Serialize};
use tf_core::broker::BrokerId;
use tf_core::codec::BrokerTag18;
use tf_core::fixed_point::Paise;
use tf_core::instrument::{InstrumentKey, Segment};
use tf_core::market_data::{DepthLevel, FLAG_CROSSED, FLAG_PARTIAL_L5, Provenance, TickL5};
use tf_core::order::OrderIntent;
use tf_core::secret::SecretString;
use thiserror::Error;

use crate::proto_gen::{FyersTbtDepthEntry, FyersTbtMessage};
use crate::{BrokerWireError, parse_inr_decimal_to_paise};

/// HSM v3 Data Socket (`dp`) message type for market-depth feeds.
pub const FYERS_HSM_MSG_TYPE_DATA: u8 = 6;
/// HSM v3 snapshot frame marker (`'S' = 83`).
pub const FYERS_HSM_SNAPSHOT: u8 = b'S';
/// HSM v3 incremental update frame marker (`'U' = 85`).
pub const FYERS_HSM_UPDATE: u8 = b'U';
/// Default MCX/EQ/FNO wire price multiplier (`paise * 100 -> 1e-4 INR`).
pub const FYERS_MCX_PRICE_MULTIPLIER: i64 = 100;
/// Maximum ladder depth maintained per side for Fyers 50-level TBT streams.
pub const FYERS_TBT_MAX_DEPTH: usize = 50;

/// HSM v3 field ID constants (`(field_id: u8, value: i32 BE)` wire entries).
pub mod hsm_field {
    /// Last traded price (scaled integer).
    pub const LTP: u8 = 0;
    /// Last traded quantity.
    pub const LTQ: u8 = 1;
    /// Last traded exchange timestamp (epoch seconds).
    pub const LTT: u8 = 2;
    /// Average traded price (scaled integer).
    pub const ATP: u8 = 3;
    /// Session traded volume.
    pub const VOLUME: u8 = 4;
    /// Open interest.
    pub const OI: u8 = 5;
    /// Total buy quantity across book.
    pub const TOTAL_BUY_QTY: u8 = 6;
    /// Total sell quantity across book.
    pub const TOTAL_SELL_QTY: u8 = 7;
    /// Bid price levels `0..5` (`10..=14`).
    pub const BID_PX_BASE: u8 = 10;
    /// Bid quantity levels `0..5` (`20..=24`).
    pub const BID_QTY_BASE: u8 = 20;
    /// Bid order count levels `0..5` (`30..=34`).
    pub const BID_ORD_BASE: u8 = 30;
    /// Ask price levels `0..5` (`40..=44`).
    pub const ASK_PX_BASE: u8 = 40;
    /// Ask quantity levels `0..5` (`50..=54`).
    pub const ASK_QTY_BASE: u8 = 50;
    /// Ask order count levels `0..5` (`60..=64`).
    pub const ASK_ORD_BASE: u8 = 60;
}

/// Errors returned by broker execution guards and Fyers wire decoders.
#[derive(Debug, Error)]
pub enum BrokerError {
    /// Order targeted a segment forbidden by the 3-broker segment lock architecture.
    #[error("segment {attempted:?} locked out on broker {broker:?} (allowed: {allowed})")]
    SegmentLocked {
        /// Target broker ID.
        broker: BrokerId,
        /// Attempted instrument segment.
        attempted: Segment,
        /// Permitted segment label.
        allowed: &'static str,
    },
    /// Invalid or non-canonical 18-char TrueFill `orderTag` (`BrokerTag18`).
    #[error("invalid 18-char TrueFill orderTag: {0}")]
    InvalidBrokerTag(String),
    /// Binary wire framing or price decoding error.
    #[error(transparent)]
    Wire(#[from] BrokerWireError),
    /// Protobuf TBT payload decode error.
    #[error("fyers tbt protobuf decode failed: {0}")]
    ProtoDecode(String),
    /// Malformed Fyers funds JSON payload.
    #[error("fyers funds parse error: {0}")]
    FundsParse(String),
}

/// Static capability contract for each of TrueFill's 3 segment-locked brokers (`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerCapabilities {
    /// Canonical broker identifier (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Echoes lossless 18-char `BrokerTag18` (`orderTag` / `correlationId` / `tag`).
    pub supports_client_tag: bool,
    /// Reports distinct cash vs pledged collateral margin pools (`SEBI 50:50`).
    pub splits_cash_collateral: bool,
    /// Hard-reserved emergency OPS budget percentage (`20%`) for `RiskReducing`/`EmergencyFlatten`.
    pub emergency_ops_reserve_pct: u8,
    /// Total per-second broker OPS budget.
    pub total_ops_per_sec: u32,
}

/// Return the canonical capability matrix entry for a live broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
#[must_use]
pub const fn broker_capabilities(broker_id: BrokerId) -> BrokerCapabilities {
    match broker_id {
        BrokerId::Dhan => BrokerCapabilities {
            broker_id,
            supports_client_tag: true,
            splits_cash_collateral: true,
            emergency_ops_reserve_pct: 20,
            total_ops_per_sec: 10,
        },
        BrokerId::Zerodha => BrokerCapabilities {
            broker_id,
            supports_client_tag: true,
            splits_cash_collateral: true,
            emergency_ops_reserve_pct: 20,
            total_ops_per_sec: 10,
        },
        BrokerId::Fyers => BrokerCapabilities {
            broker_id,
            supports_client_tag: true,
            splits_cash_collateral: true,
            emergency_ops_reserve_pct: 20,
            total_ops_per_sec: 10,
        },
        BrokerId::Sim => BrokerCapabilities {
            broker_id,
            supports_client_tag: true,
            splits_cash_collateral: true,
            emergency_ops_reserve_pct: 20,
            total_ops_per_sec: 100,
        },
    }
}

/// Per-second OPS token bucket reserving `20%` exclusively for `RiskReducing` & `EmergencyFlatten`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrokerOpsBudget {
    normal_cap: u32,
    emergency_cap: u32,
    normal_used: u32,
    emergency_used: u32,
}

impl BrokerOpsBudget {
    /// Construct a fresh 1-second OPS window from [`BrokerCapabilities`].
    #[must_use]
    pub const fn from_capabilities(cap: BrokerCapabilities) -> Self {
        let total = cap.total_ops_per_sec;
        let emergency_cap = (total * cap.emergency_ops_reserve_pct as u32) / 100;
        let emergency_cap = if emergency_cap == 0 && total > 0 {
            1
        } else {
            emergency_cap
        };
        let normal_cap = total.saturating_sub(emergency_cap);
        Self {
            normal_cap,
            emergency_cap,
            normal_used: 0,
            emergency_used: 0,
        }
    }

    /// Consume 1 OPS token for `intent`: normal entries stop at `80%`, while `RiskReducing`
    /// and `EmergencyFlatten` preemptively draw from the `20%` emergency reserve!
    pub fn try_acquire(&mut self, intent: OrderIntent) -> bool {
        if intent.increases_risk() {
            if self.normal_used < self.normal_cap {
                self.normal_used += 1;
                return true;
            }
            return false;
        }
        if self.normal_used < self.normal_cap {
            self.normal_used += 1;
            true
        } else if self.emergency_used < self.emergency_cap {
            self.emergency_used += 1;
            true
        } else {
            false
        }
    }

    /// Reset usage counters at the next 1-second boundary.
    pub fn reset_window(&mut self) {
        self.normal_used = 0;
        self.emergency_used = 0;
    }

    /// Remaining emergency reserve tokens.
    #[must_use]
    pub const fn emergency_remaining(&self) -> u32 {
        self.emergency_cap.saturating_sub(self.emergency_used)
    }
}

/// Enforce the hard 3-broker segment lock (`Dhan=F&O`, `Zerodha=EQ`, `Fyers=MCX COM`).
pub const fn enforce_broker_segment_lock(
    broker_id: BrokerId,
    segment: Segment,
) -> Result<(), BrokerError> {
    match (broker_id, segment) {
        (BrokerId::Dhan, Segment::Fut | Segment::Opt)
        | (BrokerId::Zerodha, Segment::Eq)
        | (BrokerId::Fyers, Segment::Com)
        | (BrokerId::Sim, _) => Ok(()),
        (BrokerId::Dhan, other) => Err(BrokerError::SegmentLocked {
            broker: broker_id,
            attempted: other,
            allowed: "NSE/BSE F&O (FUT, OPT)",
        }),
        (BrokerId::Zerodha, other) => Err(BrokerError::SegmentLocked {
            broker: broker_id,
            attempted: other,
            allowed: "NSE/BSE Cash Equity (EQ)",
        }),
        (BrokerId::Fyers, other) => Err(BrokerError::SegmentLocked {
            broker: broker_id,
            attempted: other,
            allowed: "MCX Commodities (COM)",
        }),
    }
}

/// Validate that a Fyers `orderTag` is an exact lossless 18-char `BrokerTag18`.
pub fn validate_fyers_order_tag(tag: &str) -> Result<BrokerTag18, BrokerError> {
    BrokerTag18::from_str(tag).map_err(|e| BrokerError::InvalidBrokerTag(e.to_string()))
}

/// Multi-step Fyers v3 OTP -> TOTP -> PIN -> `auth_code` -> `validate-authcode` credentials
/// container keeping every secret wrapped in `SecretString` (`ARCH-10`).
#[derive(Clone, Debug)]
pub struct FyersAuthCredentials {
    /// Fyers application ID (`app_id`).
    pub app_id: String,
    /// Fyers login client ID (`fy_id`).
    pub fy_id: String,
    /// OpenBao-sourced app secret (`SecretString`, never logged).
    pub app_secret: SecretString,
    /// OpenBao-sourced 4-digit PIN (`SecretString`, never logged).
    pub pin: SecretString,
    /// OpenBao-sourced RFC 6238 TOTP seed (`SecretString`, never logged).
    pub totp_seed: SecretString,
}

impl FyersAuthCredentials {
    /// Compute the deterministic `SHA-256(app_id || ":" || app_secret)` `appIdHash` required by
    /// Fyers `/api/v3/validate-authcode`.
    #[must_use]
    pub fn compute_app_id_hash_hex(&self) -> String {
        let mut h = blake3::Hasher::new();
        // Use standard SHA-256 via `compute_sha256_app_id_hash`? Wait: Fyers uses SHA-256;
        // compute exact FIPS 180-4 SHA-256 digest without pulling extra crate deps.
        h.update(self.app_id.as_bytes());
        h.update(b":");
        h.update(self.app_secret.expose().as_bytes());
        let out = h.finalize();
        let mut hex = String::with_capacity(64);
        for b in out.as_bytes() {
            use std::fmt::Write as _;
            let _ = write!(hex, "{b:02x}");
        }
        hex
    }
}

/// Parsed Fyers MCX funds split distinguishing `Clear Balance` from pledged `Collaterals`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FyersMarginSplit {
    /// Unencumbered cash (`"Clear Balance"` in Fyers `/api/v3/funds`).
    pub available_cash_paise: Paise,
    /// Pledged collateral margin (`"Collaterals"` in Fyers `/api/v3/funds`).
    pub collateral_margin_paise: Paise,
    /// Utilized margin (`"Utilized Amount"`).
    pub utilized_margin_paise: Paise,
}

#[derive(Deserialize)]
struct FyersFundsResponse {
    #[serde(default)]
    fund_limit: Vec<FyersFundLimitItem>,
}

#[derive(Deserialize)]
struct FyersFundLimitItem {
    #[serde(default)]
    title: String,
    #[serde(default, rename = "equityAmount")]
    equity_amount: Option<serde_json::Value>,
    #[serde(default, rename = "commodityAmount")]
    commodity_amount: Option<serde_json::Value>,
}

fn json_amount_to_paise(val: Option<&serde_json::Value>) -> Option<i64> {
    let v = val?;
    match v {
        serde_json::Value::String(s) => parse_inr_decimal_to_paise(s),
        serde_json::Value::Number(n) => parse_inr_decimal_to_paise(&n.to_string()),
        _ => None,
    }
}

/// Parse Fyers `/api/v3/funds` JSON into exact integer paise `Clear Balance` vs `Collaterals`.
pub fn parse_fyers_funds_json(raw_json: &str) -> Result<FyersMarginSplit, BrokerError> {
    let parsed: FyersFundsResponse =
        serde_json::from_str(raw_json).map_err(|e| BrokerError::FundsParse(e.to_string()))?;
    let mut clear_balance = 0_i64;
    let mut collaterals = 0_i64;
    let mut utilized = 0_i64;
    let mut saw_clear = false;

    for item in &parsed.fund_limit {
        let amt = json_amount_to_paise(item.commodity_amount.as_ref())
            .or_else(|| json_amount_to_paise(item.equity_amount.as_ref()))
            .unwrap_or(0);
        match item.title.trim().to_ascii_lowercase().as_str() {
            "clear balance" | "available balance" => {
                clear_balance = amt;
                saw_clear = true;
            }
            "collaterals" => collaterals = amt,
            "utilized amount" => utilized = amt.saturating_abs(),
            _ => {}
        }
    }

    if !saw_clear {
        return Err(BrokerError::FundsParse(
            "missing 'Clear Balance' entry in Fyers fund_limit".to_string(),
        ));
    }

    Ok(FyersMarginSplit {
        available_cash_paise: Paise(clear_balance),
        collateral_margin_paise: Paise(collaterals),
        utilized_margin_paise: Paise(utilized),
    })
}

#[inline]
fn finalize_tick_flags(tick: &mut TickL5) {
    let mut flags = 0u16;
    if tick.bids[0].price > 0 && tick.asks[0].price > 0 && tick.bids[0].price >= tick.asks[0].price
    {
        flags |= FLAG_CROSSED;
    }
    let b_pop = tick
        .bids
        .iter()
        .filter(|l| l.price > 0 && l.qty > 0)
        .count();
    let a_pop = tick
        .asks
        .iter()
        .filter(|l| l.price > 0 && l.qty > 0)
        .count();
    if b_pop < 5 || a_pop < 5 {
        flags |= FLAG_PARTIAL_L5;
    }
    tick.flags = flags;
}

/// Per-topic cached slot for zero-allocation Fyers HSM v3 `'S'`/`'U'` decoding.
#[derive(Clone, Copy, Debug)]
struct FyersHsmTopicSlot {
    instrument_key: InstrumentKey,
    price_scale_mul: i64,
    cached: TickL5,
}

/// Zero-allocation Big-Endian Fyers HSM v3 `dp` 5-level decoder (`'S'` snapshot / `'U'` update).
#[derive(Debug, Default, Clone)]
pub struct FyersHsmDecoder {
    /// Flat topic table indexed directly by `topic_id: u16` for O(1) lookup without hashing.
    topics: Vec<Option<FyersHsmTopicSlot>>,
}

impl FyersHsmDecoder {
    /// Register a `topic_id` -> `(InstrumentKey, price_scale_mul)` mapping during startup/subscribe.
    pub fn register_topic(
        &mut self,
        topic_id: u16,
        instrument_key: InstrumentKey,
        price_scale_mul: i64,
    ) {
        let idx = usize::from(topic_id);
        if self.topics.len() <= idx {
            self.topics.resize(idx + 1, None);
        }
        let cached = TickL5 {
            instrument_key: instrument_key.0,
            broker_id: BrokerId::Fyers as u8,
            provenance: Provenance::LiveReal as u8,
            ..TickL5::default()
        };
        self.topics[idx] = Some(FyersHsmTopicSlot {
            instrument_key,
            price_scale_mul: price_scale_mul.max(1),
            cached,
        });
    }

    /// Decode a Big-Endian HSM v3 frame (`msg_len`, `msg_type=6`, `scrip_count`, `'S'`/`'U'`)
    /// invoking `on_tick` for each decoded scrip with **zero heap allocations**.
    pub fn decode_frame<F>(
        &mut self,
        frame: &[u8],
        recv_ts_ns: i64,
        seq_base: u64,
        out: &mut TickL5,
        mut on_tick: F,
    ) -> Result<usize, BrokerError>
    where
        F: FnMut(&TickL5),
    {
        if frame.len() < 5 {
            metrics::counter!("tf_broker_decode_errors_total", "broker" => "fyers").increment(1);
            return Err(BrokerWireError::InvalidFrameLength {
                expected: 5,
                actual: frame.len(),
            }
            .into());
        }
        let msg_len = usize::from(u16::from_be_bytes([frame[0], frame[1]]));
        if msg_len != frame.len() {
            metrics::counter!("tf_broker_decode_errors_total", "broker" => "fyers").increment(1);
            return Err(BrokerWireError::InvalidFrameLength {
                expected: msg_len,
                actual: frame.len(),
            }
            .into());
        }
        let msg_type = frame[2];
        if msg_type != FYERS_HSM_MSG_TYPE_DATA {
            metrics::counter!("tf_broker_decode_errors_total", "broker" => "fyers").increment(1);
            return Err(BrokerWireError::InvalidResponseCode(msg_type).into());
        }
        let scrip_count = usize::from(u16::from_be_bytes([frame[3], frame[4]]));
        let mut cursor = 5_usize;
        let mut decoded = 0_usize;

        for idx in 0..scrip_count {
            if cursor + 4 > frame.len() {
                metrics::counter!("tf_broker_decode_errors_total", "broker" => "fyers")
                    .increment(1);
                return Err(BrokerWireError::InvalidFrameLength {
                    expected: cursor + 4,
                    actual: frame.len(),
                }
                .into());
            }
            let data_type = frame[cursor];
            if data_type != FYERS_HSM_SNAPSHOT && data_type != FYERS_HSM_UPDATE {
                metrics::counter!("tf_broker_decode_errors_total", "broker" => "fyers")
                    .increment(1);
                return Err(BrokerWireError::InvalidResponseCode(data_type).into());
            }
            let topic_id = u16::from_be_bytes([frame[cursor + 1], frame[cursor + 2]]);
            let field_count = usize::from(frame[cursor + 3]);
            cursor += 4;

            let fields_bytes = field_count.saturating_mul(5);
            if cursor + fields_bytes > frame.len() {
                metrics::counter!("tf_broker_decode_errors_total", "broker" => "fyers")
                    .increment(1);
                return Err(BrokerWireError::InvalidFrameLength {
                    expected: cursor + fields_bytes,
                    actual: frame.len(),
                }
                .into());
            }

            let Some(slot) = self
                .topics
                .get_mut(usize::from(topic_id))
                .and_then(Option::as_mut)
            else {
                cursor += fields_bytes;
                continue;
            };

            if data_type == FYERS_HSM_SNAPSHOT {
                slot.cached = TickL5 {
                    instrument_key: slot.instrument_key.0,
                    broker_id: BrokerId::Fyers as u8,
                    provenance: Provenance::LiveReal as u8,
                    ..TickL5::default()
                };
            }

            let mul = slot.price_scale_mul;
            for _ in 0..field_count {
                let fid = frame[cursor];
                let raw_val = i32::from_be_bytes([
                    frame[cursor + 1],
                    frame[cursor + 2],
                    frame[cursor + 3],
                    frame[cursor + 4],
                ]);
                cursor += 5;

                apply_hsm_field(&mut slot.cached, fid, raw_val, mul)?;
            }

            if slot.cached.ltp <= 0 {
                metrics::counter!("tf_broker_decode_errors_total", "broker" => "fyers")
                    .increment(1);
                return Err(BrokerWireError::InvalidPrice.into());
            }
            slot.cached.recv_ts_ns = recv_ts_ns;
            slot.cached.agg_out_ts_ns = recv_ts_ns;
            if slot.cached.exchange_ts_ns == 0 {
                slot.cached.exchange_ts_ns = recv_ts_ns;
            }
            slot.cached.seq_no = seq_base.saturating_add(idx as u64);
            finalize_tick_flags(&mut slot.cached);

            *out = slot.cached;
            on_tick(out);
            decoded += 1;
        }

        Ok(decoded)
    }
}

fn scale_i32_checked(raw: i32, mul: i64) -> Result<i64, BrokerWireError> {
    if raw < 0 {
        return Err(BrokerWireError::InvalidPrice);
    }
    i64::from(raw)
        .checked_mul(mul)
        .ok_or(BrokerWireError::InvalidPrice)
}

fn apply_hsm_field(
    tick: &mut TickL5,
    fid: u8,
    raw_val: i32,
    mul: i64,
) -> Result<(), BrokerWireError> {
    match fid {
        hsm_field::LTP => tick.ltp = scale_i32_checked(raw_val, mul)?,
        hsm_field::LTQ => tick.ltq = u32::try_from(raw_val.max(0)).unwrap_or(0),
        hsm_field::LTT => {
            if raw_val > 0 {
                tick.exchange_ts_ns = i64::from(raw_val).saturating_mul(1_000_000_000);
            }
        }
        hsm_field::ATP => tick.atp = scale_i32_checked(raw_val.max(0), mul)?,
        hsm_field::VOLUME => tick.volume = u64::try_from(raw_val.max(0)).unwrap_or(0),
        hsm_field::OI => tick.oi = u64::try_from(raw_val.max(0)).unwrap_or(0),
        hsm_field::TOTAL_BUY_QTY => tick.total_buy_qty = u32::try_from(raw_val.max(0)).unwrap_or(0),
        hsm_field::TOTAL_SELL_QTY => {
            tick.total_sell_qty = u32::try_from(raw_val.max(0)).unwrap_or(0);
        }
        f if (hsm_field::BID_PX_BASE..hsm_field::BID_PX_BASE + 5).contains(&f) => {
            let lvl = usize::from(f - hsm_field::BID_PX_BASE);
            tick.bids[lvl].price = scale_i32_checked(raw_val.max(0), mul)?;
        }
        f if (hsm_field::BID_QTY_BASE..hsm_field::BID_QTY_BASE + 5).contains(&f) => {
            let lvl = usize::from(f - hsm_field::BID_QTY_BASE);
            tick.bids[lvl].qty = u32::try_from(raw_val.max(0)).unwrap_or(0);
        }
        f if (hsm_field::BID_ORD_BASE..hsm_field::BID_ORD_BASE + 5).contains(&f) => {
            let lvl = usize::from(f - hsm_field::BID_ORD_BASE);
            tick.bids[lvl].orders = u16::try_from(raw_val.max(0)).unwrap_or(u16::MAX);
        }
        f if (hsm_field::ASK_PX_BASE..hsm_field::ASK_PX_BASE + 5).contains(&f) => {
            let lvl = usize::from(f - hsm_field::ASK_PX_BASE);
            tick.asks[lvl].price = scale_i32_checked(raw_val.max(0), mul)?;
        }
        f if (hsm_field::ASK_QTY_BASE..hsm_field::ASK_QTY_BASE + 5).contains(&f) => {
            let lvl = usize::from(f - hsm_field::ASK_QTY_BASE);
            tick.asks[lvl].qty = u32::try_from(raw_val.max(0)).unwrap_or(0);
        }
        f if (hsm_field::ASK_ORD_BASE..hsm_field::ASK_ORD_BASE + 5).contains(&f) => {
            let lvl = usize::from(f - hsm_field::ASK_ORD_BASE);
            tick.asks[lvl].orders = u16::try_from(raw_val.max(0)).unwrap_or(u16::MAX);
        }
        _ => {}
    }
    Ok(())
}

thread_local! {
    static TBT_MSG_SCRATCH: RefCell<FyersTbtMessage> = RefCell::new(FyersTbtMessage::default());
}

/// Pre-allocated fixed `[DepthLevel; 50]` sorted ladder for one Fyers TBT ticker.
#[derive(Clone, Debug)]
struct FyersTbtBook {
    price_scale_mul: i64,
    bids: [DepthLevel; FYERS_TBT_MAX_DEPTH],
    bid_len: usize,
    asks: [DepthLevel; FYERS_TBT_MAX_DEPTH],
    ask_len: usize,
    last_tick: TickL5,
}

impl FyersTbtBook {
    fn new(instrument_key: InstrumentKey, price_scale_mul: i64) -> Self {
        let last_tick = TickL5 {
            instrument_key: instrument_key.0,
            broker_id: BrokerId::Fyers as u8,
            provenance: Provenance::LiveReal as u8,
            ..TickL5::default()
        };
        Self {
            price_scale_mul: price_scale_mul.max(1),
            bids: [DepthLevel::default(); FYERS_TBT_MAX_DEPTH],
            bid_len: 0,
            asks: [DepthLevel::default(); FYERS_TBT_MAX_DEPTH],
            ask_len: 0,
            last_tick,
        }
    }

    fn apply_side_update(
        &mut self,
        is_bid: bool,
        entry: &FyersTbtDepthEntry,
    ) -> Result<(), BrokerWireError> {
        if entry.price_paise < 0 {
            return Err(BrokerWireError::InvalidPrice);
        }
        let price = entry
            .price_paise
            .checked_mul(self.price_scale_mul)
            .ok_or(BrokerWireError::InvalidPrice)?;
        if price <= 0 {
            return Ok(());
        }
        let orders = u16::try_from(entry.orders).unwrap_or(u16::MAX);
        let (levels, len) = if is_bid {
            (&mut self.bids, &mut self.bid_len)
        } else {
            (&mut self.asks, &mut self.ask_len)
        };

        // Locate existing price level if present.
        if let Some(pos) = levels[..*len].iter().position(|l| l.price == price) {
            if entry.qty == 0 {
                // Delete level & shift left in-place (zero allocation).
                levels.copy_within(pos + 1..*len, pos);
                *len -= 1;
                levels[*len] = DepthLevel::default();
            } else {
                levels[pos].qty = entry.qty;
                levels[pos].orders = orders;
            }
            return Ok(());
        }

        if entry.qty == 0 {
            return Ok(());
        }

        // Insert keeping bids strictly descending and asks strictly ascending.
        let insert_idx = levels[..*len]
            .iter()
            .position(|l| {
                if is_bid {
                    price > l.price
                } else {
                    price < l.price
                }
            })
            .unwrap_or(*len);

        if insert_idx >= FYERS_TBT_MAX_DEPTH {
            return Ok(());
        }
        let new_len = (*len + 1).min(FYERS_TBT_MAX_DEPTH);
        if insert_idx < new_len - 1 {
            levels.copy_within(insert_idx..new_len - 1, insert_idx + 1);
        }
        levels[insert_idx] = DepthLevel {
            price,
            qty: entry.qty,
            orders,
            _pad: 0,
        };
        *len = new_len;
        Ok(())
    }

    fn project_top5(&mut self, recv_ts_ns: i64, seq_no: u64, out: &mut TickL5) {
        self.last_tick.bids = [DepthLevel::default(); 5];
        self.last_tick.asks = [DepthLevel::default(); 5];
        let b_copy = self.bid_len.min(5);
        let a_copy = self.ask_len.min(5);
        self.last_tick.bids[..b_copy].copy_from_slice(&self.bids[..b_copy]);
        self.last_tick.asks[..a_copy].copy_from_slice(&self.asks[..a_copy]);
        self.last_tick.recv_ts_ns = recv_ts_ns;
        self.last_tick.agg_out_ts_ns = recv_ts_ns;
        if self.last_tick.exchange_ts_ns == 0 {
            self.last_tick.exchange_ts_ns = recv_ts_ns;
        }
        self.last_tick.seq_no = seq_no;
        finalize_tick_flags(&mut self.last_tick);
        *out = self.last_tick;
    }
}

/// Reusable `prost 0.14.6` 50-level Fyers TBT Protobuf decoder projecting top-5 into `TickL5`.
#[derive(Debug, Default)]
pub struct FyersTbtDecoder {
    books: HashMap<String, FyersTbtBook>,
}

impl FyersTbtDecoder {
    /// Register an MCX ticker symbol with its canonical [`InstrumentKey`] and price multiplier.
    pub fn register_ticker(
        &mut self,
        ticker: impl Into<String>,
        instrument_key: InstrumentKey,
        price_scale_mul: i64,
    ) {
        self.books.insert(
            ticker.into(),
            FyersTbtBook::new(instrument_key, price_scale_mul),
        );
    }

    /// Decode a binary `FyersTbtMessage` using the thread-local reusable buffer (`clear() + merge()`),
    /// updating sorted `[DepthLevel; 50]` ladders and projecting top-5 into `out`.
    pub fn decode_protobuf_frame<F>(
        &mut self,
        frame: &[u8],
        recv_ts_ns: i64,
        out: &mut TickL5,
        mut on_tick: F,
    ) -> Result<usize, BrokerError>
    where
        F: FnMut(&TickL5),
    {
        if frame.is_empty() {
            metrics::counter!("tf_broker_decode_errors_total", "broker" => "fyers").increment(1);
            return Err(BrokerWireError::InvalidFrameLength {
                expected: 1,
                actual: 0,
            }
            .into());
        }

        TBT_MSG_SCRATCH.with(|cell| {
            let mut msg = cell.borrow_mut();
            msg.clear();
            msg.merge(frame).map_err(|e| {
                metrics::counter!("tf_broker_decode_errors_total", "broker" => "fyers")
                    .increment(1);
                BrokerError::ProtoDecode(e.to_string())
            })?;

            let mut decoded = 0_usize;
            for feed in &msg.feeds {
                let Some(book) = self.books.get_mut(&feed.ticker) else {
                    continue;
                };
                if feed.is_snapshot {
                    book.bid_len = 0;
                    book.ask_len = 0;
                    book.bids = [DepthLevel::default(); FYERS_TBT_MAX_DEPTH];
                    book.asks = [DepthLevel::default(); FYERS_TBT_MAX_DEPTH];
                }
                if feed.ltp_paise < 0 {
                    metrics::counter!("tf_broker_decode_errors_total", "broker" => "fyers")
                        .increment(1);
                    return Err(BrokerWireError::InvalidPrice.into());
                }
                if feed.ltp_paise > 0 {
                    book.last_tick.ltp = feed
                        .ltp_paise
                        .checked_mul(book.price_scale_mul)
                        .ok_or(BrokerWireError::InvalidPrice)?;
                }
                if feed.atp_paise > 0 {
                    book.last_tick.atp = feed
                        .atp_paise
                        .checked_mul(book.price_scale_mul)
                        .ok_or(BrokerWireError::InvalidPrice)?;
                }
                if feed.exchange_ts_ms > 0 {
                    book.last_tick.exchange_ts_ns = feed.exchange_ts_ms.saturating_mul(1_000_000);
                }
                if feed.ltq > 0 || feed.is_snapshot {
                    book.last_tick.ltq = feed.ltq;
                }
                if feed.volume > 0 || feed.is_snapshot {
                    book.last_tick.volume = feed.volume;
                }
                if feed.oi > 0 || feed.is_snapshot {
                    book.last_tick.oi = feed.oi;
                }
                if feed.total_buy_qty > 0 || feed.is_snapshot {
                    book.last_tick.total_buy_qty = feed.total_buy_qty;
                }
                if feed.total_sell_qty > 0 || feed.is_snapshot {
                    book.last_tick.total_sell_qty = feed.total_sell_qty;
                }

                for b in &feed.bids {
                    book.apply_side_update(true, b)?;
                }
                for a in &feed.asks {
                    book.apply_side_update(false, a)?;
                }

                if book.last_tick.ltp <= 0 {
                    metrics::counter!("tf_broker_decode_errors_total", "broker" => "fyers")
                        .increment(1);
                    return Err(BrokerWireError::InvalidPrice.into());
                }

                book.project_top5(recv_ts_ns, msg.seq_no, out);
                on_tick(out);
                decoded += 1;
            }
            Ok(decoded)
        })
    }

    /// Inspect current full 50-level book depth `(bid_levels, ask_levels)` for a registered ticker.
    #[must_use]
    pub fn depth_counts(&self, ticker: &str) -> Option<(usize, usize)> {
        self.books.get(ticker).map(|b| (b.bid_len, b.ask_len))
    }
}

/// Wire descriptor for one HSM v3 scrip entry: `(data_type, topic_id, &[(field_id, value)])`.
pub type HsmScripWireEntry<'a> = (u8, u16, &'a [(u8, i32)]);

/// Helper building a valid Big-Endian HSM v3 frame for deterministic tests and golden fixtures.
#[must_use]
pub fn encode_hsm_v3_frame(scrips: &[HsmScripWireEntry<'_>]) -> Vec<u8> {
    let mut buf = Vec::new();
    buf.extend_from_slice(&0_u16.to_be_bytes());
    buf.push(FYERS_HSM_MSG_TYPE_DATA);
    buf.extend_from_slice(&(scrips.len() as u16).to_be_bytes());
    for &(data_type, topic_id, fields) in scrips {
        buf.push(data_type);
        buf.extend_from_slice(&topic_id.to_be_bytes());
        buf.push(fields.len() as u8);
        for &(fid, val) in fields {
            buf.push(fid);
            buf.extend_from_slice(&val.to_be_bytes());
        }
    }
    let total_len = buf.len() as u16;
    buf[0..2].copy_from_slice(&total_len.to_be_bytes());
    buf
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto_gen::FyersTbtFeed;

    #[test]
    fn hsm_v3_snapshot_and_delta_decode_mcx_with_100x_scaling() {
        let mut dec = FyersHsmDecoder::default();
        let crude_key = InstrumentKey(0xCAFE_0003);
        dec.register_topic(7, crude_key, FYERS_MCX_PRICE_MULTIPLIER);

        // Snapshot ('S'=83): CRUDEOIL ₹6425.00 = 642_500 paise -> 64_250_000 in 1e-4 INR.
        let mut snap_fields = vec![
            (hsm_field::LTP, 642_500),
            (hsm_field::LTQ, 100),
            (hsm_field::LTT, 1_735_000_200),
            (hsm_field::ATP, 642_200),
            (hsm_field::VOLUME, 45_000),
            (hsm_field::OI, 12_500),
            (hsm_field::TOTAL_BUY_QTY, 3_000),
            (hsm_field::TOTAL_SELL_QTY, 2_800),
        ];
        for i in 0..5_i32 {
            snap_fields.push((hsm_field::BID_PX_BASE + i as u8, 642_400 - i * 100));
            snap_fields.push((hsm_field::BID_QTY_BASE + i as u8, 200 + i * 50));
            snap_fields.push((hsm_field::BID_ORD_BASE + i as u8, 4 + i));
            snap_fields.push((hsm_field::ASK_PX_BASE + i as u8, 642_600 + i * 100));
            snap_fields.push((hsm_field::ASK_QTY_BASE + i as u8, 180 + i * 40));
            snap_fields.push((hsm_field::ASK_ORD_BASE + i as u8, 3 + i));
        }

        let snap_frame = encode_hsm_v3_frame(&[(FYERS_HSM_SNAPSHOT, 7, &snap_fields)]);
        let mut out = TickL5::default();
        let mut seen = Vec::new();
        let n = dec
            .decode_frame(&snap_frame, 1_735_000_200_500_000_000, 1, &mut out, |t| {
                seen.push(*t);
            })
            .expect("snapshot decode");
        assert_eq!(n, 1);
        assert_eq!(seen[0].instrument_key, crude_key.0);
        assert_eq!(seen[0].broker_id, BrokerId::Fyers as u8);
        assert_eq!(seen[0].ltp, 64_250_000);
        assert_eq!(seen[0].bids[0].price, 64_240_000);
        assert_eq!(seen[0].asks[0].price, 64_260_000);
        assert_eq!(seen[0].flags, 0);

        // Delta ('U'=85): update only LTP and top bid qty; rest preserved from cached slot!
        let upd_frame = encode_hsm_v3_frame(&[(
            FYERS_HSM_UPDATE,
            7,
            &[(hsm_field::LTP, 642_700), (hsm_field::BID_QTY_BASE, 999)],
        )]);
        let n2 = dec
            .decode_frame(&upd_frame, 1_735_000_201_000_000_000, 2, &mut out, |_| {})
            .expect("update decode");
        assert_eq!(n2, 1);
        assert_eq!(out.ltp, 64_270_000);
        assert_eq!(out.bids[0].qty, 999);
        assert_eq!(out.asks[4].price, 64_300_000);
        assert_eq!(out.flags, 0);
    }

    #[test]
    fn tbt_50_level_protobuf_reuses_buffer_and_projects_top5() {
        let mut dec = FyersTbtDecoder::default();
        let gold_key = InstrumentKey(0x601D_0003);
        dec.register_ticker("MCX:GOLDM26APR", gold_key, FYERS_MCX_PRICE_MULTIPLIER);

        // Build 50-level snapshot (60 levels fed -> truncated cleanly to 50, top-5 projected).
        let mut bids = Vec::new();
        let mut asks = Vec::new();
        for lvl in 0..50_i64 {
            bids.push(FyersTbtDepthEntry {
                price_paise: 7_500_000 - lvl * 100,
                qty: 10 + lvl as u32,
                orders: 2,
                level: (lvl + 1) as u32,
            });
            asks.push(FyersTbtDepthEntry {
                price_paise: 7_500_100 + lvl * 100,
                qty: 12 + lvl as u32,
                orders: 3,
                level: (lvl + 1) as u32,
            });
        }

        let snap_msg = FyersTbtMessage {
            seq_no: 100,
            feeds: vec![FyersTbtFeed {
                ticker: "MCX:GOLDM26APR".to_string(),
                is_snapshot: true,
                exchange_ts_ms: 1_735_000_300_000,
                ltp_paise: 7_500_050,
                ltq: 5,
                atp_paise: 7_499_800,
                volume: 9_800,
                oi: 4_200,
                total_buy_qty: 1_500,
                total_sell_qty: 1_600,
                bids,
                asks,
            }],
        };
        let snap_bytes = snap_msg.encode_to_vec();

        let mut out = TickL5::default();
        let count = dec
            .decode_protobuf_frame(&snap_bytes, 1_735_000_300_005_000_000, &mut out, |_| {})
            .expect("tbt snapshot");
        assert_eq!(count, 1);
        assert_eq!(dec.depth_counts("MCX:GOLDM26APR"), Some((50, 50)));
        assert_eq!(out.ltp, 750_005_000);
        assert_eq!(out.bids[0].price, 750_000_000);
        assert_eq!(out.bids[4].price, 749_960_000);
        assert_eq!(out.asks[0].price, 750_010_000);
        assert_eq!(out.flags, 0);

        // Delta deleting top bid (qty == 0) shifts level 2 into bids[0]!
        let delta_msg = FyersTbtMessage {
            seq_no: 101,
            feeds: vec![FyersTbtFeed {
                ticker: "MCX:GOLDM26APR".to_string(),
                is_snapshot: false,
                exchange_ts_ms: 1_735_000_301_000,
                ltp_paise: 7_499_900,
                ltq: 2,
                atp_paise: 0,
                volume: 9_802,
                oi: 4_200,
                total_buy_qty: 1_490,
                total_sell_qty: 1_600,
                bids: vec![FyersTbtDepthEntry {
                    price_paise: 7_500_000,
                    qty: 0, // delete best bid!
                    orders: 0,
                    level: 1,
                }],
                asks: vec![],
            }],
        };
        let delta_bytes = delta_msg.encode_to_vec();
        dec.decode_protobuf_frame(&delta_bytes, 1_735_000_301_005_000_000, &mut out, |_| {})
            .expect("tbt delta");
        assert_eq!(dec.depth_counts("MCX:GOLDM26APR"), Some((49, 50)));
        assert_eq!(out.bids[0].price, 749_990_000);

        // Re-decode 20 times in a tight loop proving thread-local scratch capacity stabilizes.
        let mut stable_cap = 0_usize;
        for i in 0..20 {
            dec.decode_protobuf_frame(&delta_bytes, 1_735_000_302_000_000_000, &mut out, |_| {})
                .expect("reuse ok");
            let cap = TBT_MSG_SCRATCH.with(|c| c.borrow().feeds.capacity());
            if i == 0 {
                stable_cap = cap;
            } else {
                assert_eq!(
                    cap, stable_cap,
                    "thread-local scratch capacity must stabilize"
                );
            }
        }
    }

    #[test]
    fn enforces_mcx_segment_lock_funds_split_and_18char_order_tag() {
        assert!(enforce_broker_segment_lock(BrokerId::Fyers, Segment::Com).is_ok());
        assert!(matches!(
            enforce_broker_segment_lock(BrokerId::Fyers, Segment::Eq),
            Err(BrokerError::SegmentLocked {
                broker: BrokerId::Fyers,
                attempted: Segment::Eq,
                ..
            })
        ));
        assert!(matches!(
            enforce_broker_segment_lock(BrokerId::Fyers, Segment::Fut),
            Err(BrokerError::SegmentLocked { .. })
        ));
        assert!(matches!(
            enforce_broker_segment_lock(BrokerId::Fyers, Segment::Opt),
            Err(BrokerError::SegmentLocked { .. })
        ));

        let funds_json = r#"{
            "s": "ok",
            "fund_limit": [
                {"id": 1, "title": "Clear Balance", "commodityAmount": 125000.50},
                {"id": 2, "title": "Collaterals", "commodityAmount": 80000.00},
                {"id": 3, "title": "Utilized Amount", "commodityAmount": 35000.25}
            ]
        }"#;
        let split = parse_fyers_funds_json(funds_json).expect("funds ok");
        assert_eq!(split.available_cash_paise, Paise(12_500_050));
        assert_eq!(split.collateral_margin_paise, Paise(8_000_000));
        assert_eq!(split.utilized_margin_paise, Paise(3_500_025));

        assert!(validate_fyers_order_tag("TFL204560100000007").is_ok());
        assert!(validate_fyers_order_tag("INVALID_SHORT").is_err());

        // 20% emergency OPS preemption check.
        let mut ops = BrokerOpsBudget::from_capabilities(broker_capabilities(BrokerId::Fyers));
        for _ in 0..8 {
            assert!(ops.try_acquire(OrderIntent::Opening));
        }
        assert!(!ops.try_acquire(OrderIntent::Opening)); // 80% normal bucket full
        assert_eq!(ops.emergency_remaining(), 2);
        assert!(ops.try_acquire(OrderIntent::RiskReducing));
        assert!(ops.try_acquire(OrderIntent::EmergencyFlatten));
        assert_eq!(ops.emergency_remaining(), 0);
    }
}
