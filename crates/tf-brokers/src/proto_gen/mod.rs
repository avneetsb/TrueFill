//! Pregenerated `prost 0.14.6` wire definitions compiled from `proto/fyers_tbt.proto`
//! (`tf-p2-f7-t1`, Broker Gateway Sub-Spec §1.5; zero `protoc` required in CI).

/// Single price level in a Fyers v3 50-level TBT order book message.
#[derive(Clone, PartialEq, Eq, ::prost::Message)]
pub struct FyersTbtDepthEntry {
    /// Price in wire integer paise (scaled by per-symbol multiplier -> `1e-4` INR).
    #[prost(int64, tag = "1")]
    pub price_paise: i64,
    /// Aggregate quantity at this price level (`0` deletes level on delta update).
    #[prost(uint32, tag = "2")]
    pub qty: u32,
    /// Number of resting orders at this price level.
    #[prost(uint32, tag = "3")]
    pub orders: u32,
    /// Optional 1-indexed exchange ladder level hint (`1..=50`).
    #[prost(uint32, tag = "4")]
    pub level: u32,
}

/// Per-symbol snapshot or delta update on Fyers v3 TBT Protobuf stream.
#[derive(Clone, PartialEq, Eq, ::prost::Message)]
pub struct FyersTbtFeed {
    /// Fyers ticker string (e.g. `"MCX:CRUDEOIL26APR"`).
    #[prost(string, tag = "1")]
    pub ticker: String,
    /// `true` replaces full 50-level book; `false` applies incremental level deltas.
    #[prost(bool, tag = "2")]
    pub is_snapshot: bool,
    /// Exchange event timestamp in UTC milliseconds.
    #[prost(int64, tag = "3")]
    pub exchange_ts_ms: i64,
    /// Last traded price in wire integer paise.
    #[prost(int64, tag = "4")]
    pub ltp_paise: i64,
    /// Last traded quantity.
    #[prost(uint32, tag = "5")]
    pub ltq: u32,
    /// Average traded price in wire integer paise.
    #[prost(int64, tag = "6")]
    pub atp_paise: i64,
    /// Cumulative session volume.
    #[prost(uint64, tag = "7")]
    pub volume: u64,
    /// Open interest.
    #[prost(uint64, tag = "8")]
    pub oi: u64,
    /// Total buy book depth.
    #[prost(uint32, tag = "9")]
    pub total_buy_qty: u32,
    /// Total sell book depth.
    #[prost(uint32, tag = "10")]
    pub total_sell_qty: u32,
    /// Bid levels (up to 50).
    #[prost(message, repeated, tag = "11")]
    pub bids: Vec<FyersTbtDepthEntry>,
    /// Ask levels (up to 50).
    #[prost(message, repeated, tag = "12")]
    pub asks: Vec<FyersTbtDepthEntry>,
}

/// Envelope message decoded via thread-local `Message::clear()` + `Message::merge()`.
#[derive(Clone, PartialEq, Eq, ::prost::Message)]
pub struct FyersTbtMessage {
    /// Monotonic feed sequence counter.
    #[prost(uint64, tag = "1")]
    pub seq_no: u64,
    /// Contained symbol feed updates.
    #[prost(message, repeated, tag = "2")]
    pub feeds: Vec<FyersTbtFeed>,
}
