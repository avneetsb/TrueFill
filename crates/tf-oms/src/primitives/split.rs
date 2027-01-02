//! Freeze-quantity deterministic order slicer (`SplitOrder`, `tf-p2-f1-t3`).

use serde::{Deserialize, Serialize};
use tf_rules::ContractRule;

/// Default minimum inter-slice pacing interval (`120 ms` = `120_000_000 ns`).
pub const DEFAULT_MIN_PACE_MS: u64 = 120;

/// Single child slice scheduled for deterministic paced dispatch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderSlice {
    /// Zero-based slice index.
    pub slice_index: u32,
    /// Exact integer multiple of `lot_size` (`<= max_slice`).
    pub qty: u32,
    /// Deterministic dispatch timestamp in UTC nanoseconds.
    pub scheduled_ts_ns: i64,
}

/// Slice `total_qty` respecting exchange `freeze_qty`, optional stricter `override_cap`,
/// exact `lot_size` multiples, and `min_pace_ms` spacing (`>= 120 ms`).
pub fn split_freeze_order(
    total_qty: u32,
    lot_size: u32,
    freeze_qty: u32,
    override_cap: Option<u32>,
    start_ts_ns: i64,
    min_pace_ms: u64,
) -> Result<Vec<OrderSlice>, &'static str> {
    let lot = lot_size.max(1);
    if total_qty == 0 || !total_qty.is_multiple_of(lot) {
        return Err("total_qty must be positive multiple of lot_size");
    }
    let effective_cap = match override_cap {
        Some(ov) if ov > 0 => freeze_qty.min(ov),
        _ => freeze_qty,
    };
    let max_slice = (effective_cap / lot) * lot;
    if max_slice == 0 {
        return Err("freeze cap smaller than single lot_size");
    }

    let pace_ns = i64::try_from(min_pace_ms.max(DEFAULT_MIN_PACE_MS))
        .unwrap_or(120)
        .saturating_mul(1_000_000);
    let mut slices = Vec::new();
    let mut rem = total_qty;
    let mut idx = 0_u32;
    while rem > 0 {
        let q = rem.min(max_slice);
        slices.push(OrderSlice {
            slice_index: idx,
            qty: q,
            scheduled_ts_ns: start_ts_ns.saturating_add(i64::from(idx).saturating_mul(pace_ns)),
        });
        rem -= q;
        idx += 1;
    }
    Ok(slices)
}

/// Convenience helper pulling `lot_size` and `freeze_qty` directly from a Market Rules [`ContractRule`].
pub fn split_from_contract_rule(
    total_qty: u32,
    rule: &ContractRule,
    override_cap: Option<u32>,
    start_ts_ns: i64,
) -> Result<Vec<OrderSlice>, &'static str> {
    split_freeze_order(
        total_qty,
        rule.lot_size,
        rule.freeze_qty,
        override_cap,
        start_ts_ns,
        DEFAULT_MIN_PACE_MS,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slices_strictly_respect_freeze_qty_lot_multiples_and_pace() {
        let slices = split_freeze_order(4_500, 75, 1_800, None, 10_000_000_000, 120).expect("ok");
        assert_eq!(slices.len(), 3);
        assert_eq!(slices[0].qty, 1_800);
        assert_eq!(slices[1].qty, 1_800);
        assert_eq!(slices[2].qty, 900);
        assert_eq!(
            slices[1].scheduled_ts_ns - slices[0].scheduled_ts_ns,
            120_000_000
        );
        assert_eq!(slices.iter().map(|s| s.qty).sum::<u32>(), 4_500);
    }
}
