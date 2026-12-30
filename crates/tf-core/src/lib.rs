#![forbid(unsafe_code)]
//! TrueFill Layer-0 pure domain primitives.
//!
//! Zero I/O, zero ambient clocks, zero floating-point money arithmetic.

/// Segment-locked broker identifiers.
pub mod broker;
/// Integer-exact (`i128`) live-capital lot sizing against `LiveBrokerAccountState` (`tf-p2-f7-t3`).
pub mod capital_spec;
/// Lossless 22-char `ClientOrderId` to 18-char `BrokerTag18` codecs.
pub mod codec;
/// Exact fixed-point INR arithmetic (`Price`, `Paise`, statutory/banker rounding).
pub mod fixed_point;
/// Canonical 6-part `InstrumentId` and BLAKE3-derived `InstrumentKey`.
pub mod instrument;
/// Cache-aligned `256 B` `TickL5`, `16 B` `DepthLevel`, flags, and `Provenance`.
pub mod market_data;
/// Order intent classification.
pub mod order;
/// Redacted, zeroized `SecretString` re-export and extension trait.
pub mod secret;
/// Deterministic IST (`Asia/Kolkata`) and MCX US-DST time facade backed by `jiff`.
pub mod time;

pub use broker::{BrokerId, InvalidBrokerId};
pub use capital_spec::{PEAK_MARGIN_HEADROOM_CAP_BPS, StrategyCapitalSpec};
pub use codec::{BrokerTag18, ClientOrderId, CodecError, decode_broker_tag, encode_broker_tag};
pub use fixed_point::{
    MoneyError, Paise, Price, cashflow_paise, round_half_even_i128, round_half_up_u128,
};
pub use instrument::{
    Exchange, InstrumentError, InstrumentId, InstrumentKey, InstrumentKind, Segment,
};
pub use market_data::{
    DepthLevel, FLAG_CLOCK_SKEW, FLAG_CROSSED, FLAG_OUTLIER, FLAG_PARTIAL_L5, FLAG_PRE_OPEN,
    FLAG_SUBTICK_EXACT, InvalidProvenance, Provenance, TickL5,
};
pub use order::OrderIntent;
pub use secret::{SecretString, SecretStringExt};
pub use time::{Clock, FixedClock, IstTimestamp, TimeError, TradingDate};
