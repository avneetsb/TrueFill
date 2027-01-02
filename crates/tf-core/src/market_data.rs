//! Cache-aligned `256 B` `TickL5` market data structure and provenance tags.
//!
//! Layout frozen verbatim in Broker Gateway Sub-Spec §1.1 so Apple Silicon P-cores pack
//! the header (`0..96`) and top 2 bid levels (`96..128`) into Cache Line 0.

use core::mem::{align_of, offset_of, size_of};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Book crossed (`bids[0].price >= asks[0].price`).
pub const FLAG_CROSSED: u16 = 0x0001;
/// Tick price flagged as statistical outlier against reference band.
pub const FLAG_OUTLIER: u16 = 0x0002;
/// Fewer than 5 populated bid or ask levels.
pub const FLAG_PARTIAL_L5: u16 = 0x0004;
/// Exchange timestamp drifted outside allowed host clock skew tolerance.
pub const FLAG_CLOCK_SKEW: u16 = 0x0008;
/// Tick captured during exchange pre-open auction session.
pub const FLAG_PRE_OPEN: u16 = 0x0010;
/// Reserved flag for lossless `CompactL5Codec` v2 sub-tick Parquet round-trip.
pub const FLAG_SUBTICK_EXACT: u16 = 0x0020;

/// Data origin provenance discriminator (`byte 79` of `TickL5`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Provenance {
    /// Live real-time market tick received over broker WebSocket.
    LiveReal = 1,
    /// Historical real exchange tick loaded from archive.
    HistReal = 2,
    /// Real bar backfilled into synthetic L5 depth.
    BackfillSynth = 3,
    /// Fully synthetic tick generated for tests/simulations.
    FullSynth = 4,
}

/// Error returned when decoding an unknown `Provenance` wire byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("invalid provenance wire byte: {0}")]
pub struct InvalidProvenance(pub u8);

impl TryFrom<u8> for Provenance {
    type Error = InvalidProvenance;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::LiveReal),
            2 => Ok(Self::HistReal),
            3 => Ok(Self::BackfillSynth),
            4 => Ok(Self::FullSynth),
            other => Err(InvalidProvenance(other)),
        }
    }
}

/// Single L5 order-book depth level (`16 B`, `#[repr(C)]`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(C)]
pub struct DepthLevel {
    /// Limit price scaled by `1e-4` INR (`Price(i64)` raw representation).
    pub price: i64,
    /// Aggregate displayed quantity in units.
    pub qty: u32,
    /// Number of resting orders at this price level.
    pub orders: u16,
    /// Explicit zeroed padding byte pair.
    pub _pad: u16,
}

/// Cache-line aligned `256 B` consolidated L5 market tick (`2 × 128 B` cache lines).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(C, align(128))]
pub struct TickL5 {
    /// `0..8`: BLAKE3-derived `InstrumentKey(u64)`.
    pub instrument_key: u64,
    /// `8..16`: Exchange event UTC nanoseconds (`0` triggers fallback to `recv_ts_ns`).
    pub exchange_ts_ns: i64,
    /// `16..24`: Host monotonic-anchored UTC nanoseconds at socket read.
    pub recv_ts_ns: i64,
    /// `24..32`: Aggregator emission UTC nanoseconds (`>= recv_ts_ns`).
    pub agg_out_ts_ns: i64,
    /// `32..40`: Last traded price in `1e-4` INR (`> 0`).
    pub ltp: i64,
    /// `40..48`: Average traded price in `1e-4` INR (`0` if omitted).
    pub atp: i64,
    /// `48..56`: Session cumulative traded volume.
    pub volume: u64,
    /// `56..64`: Open Interest in units (`0` for cash equity).
    pub oi: u64,
    /// `64..68`: Last traded quantity.
    pub ltq: u32,
    /// `68..72`: Total displayed buy book quantity.
    pub total_buy_qty: u32,
    /// `72..76`: Total displayed sell book quantity.
    pub total_sell_qty: u32,
    /// `76..78`: Quality and codec bitflags (`FLAG_*`).
    pub flags: u16,
    /// `78..79`: Source `BrokerId` wire byte.
    pub broker_id: u8,
    /// `79..80`: Source `Provenance` wire byte.
    pub provenance: u8,
    /// `80..88`: Monotonic per-instrument aggregator sequence counter.
    pub seq_no: u64,
    /// `88..96`: Strictly zeroed reserved header bytes.
    pub _reserved: [u8; 8],
    /// `96..176`: Top 5 bid levels (descending price).
    pub bids: [DepthLevel; 5],
    /// `176..256`: Top 5 ask levels (ascending price).
    pub asks: [DepthLevel; 5],
}

const _: () = {
    assert!(size_of::<DepthLevel>() == 16);
    assert!(offset_of!(DepthLevel, price) == 0);
    assert!(offset_of!(DepthLevel, qty) == 8);
    assert!(offset_of!(DepthLevel, orders) == 12);
    assert!(offset_of!(DepthLevel, _pad) == 14);

    assert!(size_of::<TickL5>() == 256);
    assert!(align_of::<TickL5>() == 128);
    assert!(offset_of!(TickL5, instrument_key) == 0);
    assert!(offset_of!(TickL5, exchange_ts_ns) == 8);
    assert!(offset_of!(TickL5, recv_ts_ns) == 16);
    assert!(offset_of!(TickL5, agg_out_ts_ns) == 24);
    assert!(offset_of!(TickL5, ltp) == 32);
    assert!(offset_of!(TickL5, atp) == 40);
    assert!(offset_of!(TickL5, volume) == 48);
    assert!(offset_of!(TickL5, oi) == 56);
    assert!(offset_of!(TickL5, ltq) == 64);
    assert!(offset_of!(TickL5, total_buy_qty) == 68);
    assert!(offset_of!(TickL5, total_sell_qty) == 72);
    assert!(offset_of!(TickL5, flags) == 76);
    assert!(offset_of!(TickL5, broker_id) == 78);
    assert!(offset_of!(TickL5, provenance) == 79);
    assert!(offset_of!(TickL5, seq_no) == 80);
    assert!(offset_of!(TickL5, _reserved) == 88);
    assert!(offset_of!(TickL5, bids) == 96);
    assert!(offset_of!(TickL5, asks) == 176);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_layout_and_provenance_roundtrip() {
        assert_eq!(size_of::<TickL5>(), 256);
        assert_eq!(align_of::<TickL5>(), 128);
        assert_eq!(size_of::<DepthLevel>(), 16);
        let tick = TickL5::default();
        assert_eq!(tick._reserved, [0u8; 8]);
        assert_eq!(Provenance::try_from(1), Ok(Provenance::LiveReal));
        assert_eq!(Provenance::try_from(2), Ok(Provenance::HistReal));
        assert_eq!(Provenance::try_from(3), Ok(Provenance::BackfillSynth));
        assert_eq!(Provenance::try_from(4), Ok(Provenance::FullSynth));
        assert_eq!(Provenance::try_from(0), Err(InvalidProvenance(0)));
        assert_eq!(Provenance::try_from(9), Err(InvalidProvenance(9)));
    }
}
