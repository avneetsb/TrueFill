//! `HedgeFirstBasket` integer-floor proportional scaler & short-first `CloseAll` (`tf-p2-f1-t3`).
//!
//! Guarantees Tier-2 short lots can NEVER exceed the confirmed Tier-1 protective long hedge ratio:
//! `scaled_lots_s = (planned_short_lots * filled_hedge_lots) / planned_hedge_lots` (integer floor).

use serde::{Deserialize, Serialize};
use tf_core::InstrumentKey;

use crate::fsm::Side;

/// Single leg in a multi-leg options basket.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BasketLeg {
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// `Buy` (Tier-1 protective long hedge) or `Sell` (Tier-2 short leg).
    pub side: Side,
    /// Planned number of lots (`> 0`).
    pub planned_lots: u32,
    /// Contract lot size (`> 0`).
    pub lot_size: u32,
}

/// Ordered execution schedule enforcing Tier-1 long hedges FIRST before Tier-2 short legs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HedgeFirstPlan {
    /// Tier-1 long protective legs dispatched first.
    pub tier1_long_legs: Vec<BasketLeg>,
    /// Tier-2 short legs held until Tier-1 hedge fill confirmation arrives.
    pub tier2_short_legs: Vec<BasketLeg>,
}

/// Partition basket legs into Tier-1 long hedges (dispatched first) and Tier-2 shorts.
#[must_use]
pub fn plan_hedge_first_entry(legs: &[BasketLeg]) -> HedgeFirstPlan {
    let mut tier1_long_legs = Vec::new();
    let mut tier2_short_legs = Vec::new();
    for leg in legs {
        match leg.side {
            Side::Buy => tier1_long_legs.push(leg.clone()),
            Side::Sell => tier2_short_legs.push(leg.clone()),
        }
    }
    HedgeFirstPlan {
        tier1_long_legs,
        tier2_short_legs,
    }
}

/// Scale Tier-2 short lots using strict integer floor `(L_s * r_num) / r_den` — NEVER rounds up!
#[must_use]
pub const fn scale_short_lots_floor(
    planned_short_lots: u32,
    hedge_filled_lots: u32,
    hedge_planned_lots: u32,
) -> u32 {
    if hedge_planned_lots == 0 || hedge_filled_lots == 0 {
        return 0;
    }
    let clamped_num = if hedge_filled_lots > hedge_planned_lots {
        hedge_planned_lots
    } else {
        hedge_filled_lots
    };
    ((planned_short_lots as u64 * clamped_num as u64) / hedge_planned_lots as u64) as u32
}

/// Compute scaled Tier-2 short leg quantities (`scaled_lots * lot_size`) strictly after Tier-1
/// hedge confirmation reports `(r_num, r_den)`.
#[must_use]
pub fn compute_scaled_tier2_quantities(
    tier2_short_legs: &[BasketLeg],
    hedge_filled_lots: u32,
    hedge_planned_lots: u32,
) -> Vec<(InstrumentKey, u32)> {
    tier2_short_legs
        .iter()
        .filter_map(|leg| {
            let lots =
                scale_short_lots_floor(leg.planned_lots, hedge_filled_lots, hedge_planned_lots);
            (lots > 0).then_some((leg.instrument_key, lots.saturating_mul(leg.lot_size)))
        })
        .collect()
}

/// Reverse `CloseAll` sequence: ALWAYS close short legs (Buy-to-cover) FIRST before releasing
/// protective long hedges (Sell-to-close) so the account never suffers an unhedged margin spike.
#[must_use]
pub fn plan_close_all_short_first(open_legs: &[BasketLeg]) -> (Vec<BasketLeg>, Vec<BasketLeg>) {
    let mut close_shorts_first = Vec::new();
    let mut close_longs_after = Vec::new();
    for leg in open_legs {
        match leg.side {
            Side::Sell => close_shorts_first.push(BasketLeg {
                side: Side::Buy,
                ..leg.clone()
            }),
            Side::Buy => close_longs_after.push(BasketLeg {
                side: Side::Sell,
                ..leg.clone()
            }),
        }
    }
    (close_shorts_first, close_longs_after)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_floor_never_over_allocates_short_legs_and_closes_shorts_first() {
        // 5 planned short lots, 2 of 3 hedge lots filled -> floor(5 * 2 / 3) = 3 (NOT 4!).
        assert_eq!(scale_short_lots_floor(5, 2, 3), 3);
        assert_eq!(scale_short_lots_floor(5, 0, 3), 0);
        assert_eq!(scale_short_lots_floor(5, 3, 3), 5);

        let legs = vec![
            BasketLeg {
                instrument_key: InstrumentKey(1),
                side: Side::Sell,
                planned_lots: 4,
                lot_size: 75,
            },
            BasketLeg {
                instrument_key: InstrumentKey(2),
                side: Side::Buy,
                planned_lots: 4,
                lot_size: 75,
            },
        ];
        let entry = plan_hedge_first_entry(&legs);
        assert_eq!(entry.tier1_long_legs.len(), 1);
        assert_eq!(entry.tier1_long_legs[0].instrument_key, InstrumentKey(2));
        assert_eq!(entry.tier2_short_legs[0].instrument_key, InstrumentKey(1));

        let scaled = compute_scaled_tier2_quantities(&entry.tier2_short_legs, 2, 4);
        assert_eq!(scaled, vec![(InstrumentKey(1), 150)]);

        let (close1, close2) = plan_close_all_short_first(&legs);
        assert_eq!(close1[0].instrument_key, InstrumentKey(1));
        assert_eq!(close1[0].side, Side::Buy);
        assert_eq!(close2[0].instrument_key, InstrumentKey(2));
        assert_eq!(close2[0].side, Side::Sell);
    }
}
