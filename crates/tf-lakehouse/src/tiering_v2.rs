//! Storage v2 nightly lifecycle policy (`tf-p1-f13-t6`):
//! - `<= 90 d`: Full L5 on active `ATM ± 10` chain (`ZSTD(9)` / `ZSTD(15)` >30d)
//! - `> 90 d`: Retain full L5 on `ATM ± 6`, age far outer wings (`|offset| > 6`) to
//!   [`CompactL1Summary`] (`~1.9 B/row`), strictly respecting active C14/C18 snapshot pins
//! - `> 180 d`: Re-compact cold Silver Parquet with `ZSTD(19)` + `DELTA_BINARY_PACKED`
//! - Never touches or prunes C21 tax tables (`tax_*`, `grandfathered_fmv_20180131`).

use serde::{Deserialize, Serialize};
use tf_core::instrument::InstrumentKey;
use tf_core::market_data::TickL5;

use crate::compact_l5::CompactL5Codec;
use crate::delta_dedup::DeltaTickDedup;

/// Age threshold (days) for `ATM ± 6` outer-wing aging.
pub const OUTER_WING_AGING_DAYS: u32 = 90;
/// Age threshold (days) for `ZSTD(19)` deep-cold compaction.
pub const DEEP_COLD_ZSTD19_DAYS: u32 = 180;
/// Maximum strike offset from ATM retained at full L5 beyond `90 d` (`ATM ± 6`).
pub const RETAINED_L5_ATM_OFFSET: u8 = 6;
/// Deep cold Zstd compression level (`ZSTD(19)`).
pub const DEEP_COLD_ZSTD_LEVEL: i32 = 19;

/// Compact `~1.9 B/row` (compressed) L1 summary for `> 90 d` far outer-wing strikes (`|offset| > 6`)
/// and Tier-B `> 180 d` aging (`ADR-C13-05`, zero monetary floats).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompactL1Summary {
    /// Instrument key.
    pub instrument_key: u64,
    /// Exchange timestamp (UTC ns).
    pub exchange_ts_ns: i64,
    /// Last traded price (`1e-4` INR).
    pub ltp_1e4: i64,
    /// Best bid price (`1e-4` INR).
    pub bid_px_0: i64,
    /// Best ask price (`1e-4` INR).
    pub ask_px_0: i64,
    /// Best bid size.
    pub bid_qty_0: u32,
    /// Best ask size.
    pub ask_qty_0: u32,
    /// Cumulative volume.
    pub volume: u64,
    /// Open interest.
    pub oi: u64,
    /// Provenance byte.
    pub provenance: u8,
}

impl From<&TickL5> for CompactL1Summary {
    fn from(t: &TickL5) -> Self {
        Self {
            instrument_key: t.instrument_key,
            exchange_ts_ns: t.exchange_ts_ns,
            ltp_1e4: t.ltp,
            bid_px_0: t.bids[0].price,
            ask_px_0: t.asks[0].price,
            bid_qty_0: t.bids[0].qty,
            ask_qty_0: t.asks[0].qty,
            volume: t.volume,
            oi: t.oi,
            provenance: t.provenance,
        }
    }
}

/// Lifecycle action decided by [`plan_partition_tiering`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TieringAction {
    /// Keep full L5 intact at current compression (`<= 90 d` or pinned by C14/C18/C21).
    KeepFullL5 {
        /// Target Zstd level (`9` for `<= 30 d`, `15` for `31..=180 d`, `19` for `> 180 d`).
        zstd_level: i32,
    },
    /// Age far outer wing (`|atm_offset| > 6`, unpinned, `> 90 d`) down to [`CompactL1Summary`].
    AgeOuterWingToL1 {
        /// Target Zstd level (`15` for `91..=180 d`, `19` for `> 180 d`).
        zstd_level: i32,
    },
    /// Permanently protected from aging/pruning (e.g. C21 statutory tax table or pinned snapshot).
    ProtectedPermanent,
}

/// Metadata describing a Silver partition slice evaluated during nightly C11 Lane 2 tiering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartitionTieringInput {
    /// Table or dataset identifier (any `tax_*` or `grandfathered_fmv_20180131` is permanently protected).
    pub dataset_name: String,
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Age of the partition in calendar days.
    pub age_days: u32,
    /// Absolute strike step distance from ATM (`0` for ATM / EQ / FUT; `1..=10+` for option wings).
    pub atm_strike_offset: u8,
    /// `true` if referenced by any active C14 trial or C18 live/paper promotion snapshot.
    pub pinned_by_snapshot: bool,
}

/// Returns `true` iff `table_or_dataset` belongs to C21 statutory Indian tax tables that are
/// permanently immune from cold offload or pruning.
#[must_use]
pub fn is_c21_tax_protected(table_or_dataset: &str) -> bool {
    let lower = table_or_dataset.to_ascii_lowercase();
    lower.starts_with("tax_") || lower == "grandfathered_fmv_20180131" || lower.contains("/tax_")
}

/// Determine the Storage v2 lifecycle action for a partition slice.
#[must_use]
pub fn plan_partition_tiering(input: &PartitionTieringInput) -> TieringAction {
    if is_c21_tax_protected(&input.dataset_name) {
        return TieringAction::ProtectedPermanent;
    }
    let zstd_level = if input.age_days > DEEP_COLD_ZSTD19_DAYS {
        DEEP_COLD_ZSTD_LEVEL
    } else if input.age_days > 30 {
        15
    } else {
        9
    };

    if input.age_days > OUTER_WING_AGING_DAYS
        && input.atm_strike_offset > RETAINED_L5_ATM_OFFSET
        && !input.pinned_by_snapshot
    {
        return TieringAction::AgeOuterWingToL1 { zstd_level };
    }
    TieringAction::KeepFullL5 { zstd_level }
}

/// Compact a slice of `TickL5` rows through `DeltaTickDedup` + `CompactL5Codec(zstd_level)` and
/// return `(compressed_bytes, dedup_run_count, original_row_count)`.
pub fn compact_silver_v2_bytes(
    ticks: &[TickL5],
    tick_size_1e4: i64,
    zstd_level: i32,
) -> Result<(Vec<u8>, usize, usize), crate::compact_l5::CompactCodecError> {
    let runs = DeltaTickDedup::encode(ticks);
    let rep_ticks: Vec<TickL5> = runs.iter().map(|r| r.base_tick).collect();
    let codec = CompactL5Codec::new(tick_size_1e4, zstd_level);
    let compressed = codec.encode(&rep_ticks)?;
    Ok((compressed, runs.len(), ticks.len()))
}

/// Encode `CompactL1Summary` slices with Zstd(`zstd_level`) for `> 90 d` outer-wing aging.
pub fn compress_l1_summaries(
    summaries: &[CompactL1Summary],
    zstd_level: i32,
) -> Result<Vec<u8>, std::io::Error> {
    let mut raw = Vec::with_capacity(summaries.len() * 64);
    let mut prev_ts = 0_i64;
    let mut prev_ltp = 0_i64;
    for s in summaries {
        raw.extend_from_slice(&(s.exchange_ts_ns - prev_ts).to_le_bytes());
        raw.extend_from_slice(&(s.ltp_1e4 - prev_ltp).to_le_bytes());
        raw.extend_from_slice(&(s.bid_px_0 - s.ltp_1e4).to_le_bytes());
        raw.extend_from_slice(&(s.ask_px_0 - s.ltp_1e4).to_le_bytes());
        raw.extend_from_slice(&s.bid_qty_0.to_le_bytes());
        raw.extend_from_slice(&s.ask_qty_0.to_le_bytes());
        raw.extend_from_slice(&s.volume.to_le_bytes());
        raw.extend_from_slice(&s.oi.to_le_bytes());
        raw.push(s.provenance);
        prev_ts = s.exchange_ts_ns;
        prev_ltp = s.ltp_1e4;
    }
    zstd::bulk::compress(&raw, zstd_level)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_90d_atm_pm6_pin_guard_180d_zstd19_and_c21_immunity() {
        // <= 90d keeps full L5 even on outer wing ATM ± 9
        let young_wing = PartitionTieringInput {
            dataset_name: "silver/nfo".to_string(),
            instrument_key: InstrumentKey(1),
            age_days: 45,
            atm_strike_offset: 9,
            pinned_by_snapshot: false,
        };
        assert_eq!(
            plan_partition_tiering(&young_wing),
            TieringAction::KeepFullL5 { zstd_level: 15 }
        );

        // > 90d retains ATM ± 6 at full L5
        let old_near_atm = PartitionTieringInput {
            dataset_name: "silver/nfo".to_string(),
            instrument_key: InstrumentKey(2),
            age_days: 120,
            atm_strike_offset: 6,
            pinned_by_snapshot: false,
        };
        assert_eq!(
            plan_partition_tiering(&old_near_atm),
            TieringAction::KeepFullL5 { zstd_level: 15 }
        );

        // > 90d unpinned outer wing (offset 8) ages to CompactL1Summary
        let old_outer_unpinned = PartitionTieringInput {
            dataset_name: "silver/nfo".to_string(),
            instrument_key: InstrumentKey(3),
            age_days: 120,
            atm_strike_offset: 8,
            pinned_by_snapshot: false,
        };
        assert_eq!(
            plan_partition_tiering(&old_outer_unpinned),
            TieringAction::AgeOuterWingToL1 { zstd_level: 15 }
        );

        // > 180d pinned outer wing stays full L5 at ZSTD(19)
        let old_outer_pinned = PartitionTieringInput {
            dataset_name: "silver/nfo".to_string(),
            instrument_key: InstrumentKey(4),
            age_days: 220,
            atm_strike_offset: 9,
            pinned_by_snapshot: true,
        };
        assert_eq!(
            plan_partition_tiering(&old_outer_pinned),
            TieringAction::KeepFullL5 { zstd_level: 19 }
        );

        // C21 tax tables are permanently protected regardless of age
        let tax = PartitionTieringInput {
            dataset_name: "tax_fifo_lots".to_string(),
            instrument_key: InstrumentKey(5),
            age_days: 2_000,
            atm_strike_offset: 10,
            pinned_by_snapshot: false,
        };
        assert_eq!(
            plan_partition_tiering(&tax),
            TieringAction::ProtectedPermanent
        );
        assert!(is_c21_tax_protected("grandfathered_fmv_20180131"));
    }
}
