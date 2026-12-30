//! Integer-exact (`i128`, zero `f32`/`f64`) live-capital lot sizing against
//! `LiveBrokerAccountState.available_cash_paise` and `<= 85%` peak-margin headroom (`tf-p2-f7-t3`).

use serde::{Deserialize, Serialize};

use crate::fixed_point::Paise;

/// SEBI intraday 4-snapshot peak-margin safety ceiling (`85.00% = 8_500 bps`).
pub const PEAK_MARGIN_HEADROOM_CAP_BPS: u16 = 8_500;

/// Strategy capital scaling specification (`ARCH-09` float-free).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyCapitalSpec {
    /// Reference cash capital at which `base_lots` was calibrated (exact paise, `> 0`).
    pub reference_capital_paise: Paise,
    /// Calibrated lot count at `reference_capital_paise`.
    pub base_lots: u32,
    /// Required margin per single lot in exact paise (`> 0`).
    pub margin_per_lot_paise: Paise,
    /// Hard upper lot cap authorized by C18 certificate / C16 policy.
    pub max_lots_cap: u32,
    /// Maximum peak-margin utilization cap in bps (clamped `<= 8_500`).
    pub max_peak_util_bps: u16,
}

impl StrategyCapitalSpec {
    /// Scale target lot count linearly against live broker cash using strict `i128` floor
    /// division, clamped to both `max_lots_cap` and remaining `<= 85%` peak-margin headroom.
    ///
    /// Never rounds up past `85%` peak margin headroom; returns `0` if inputs are non-positive
    /// or headroom cannot afford a single lot.
    #[must_use]
    pub fn scale_lots(
        &self,
        available_cash_paise: Paise,
        effective_buying_power_paise: Paise,
        currently_used_margin_paise: Paise,
    ) -> u32 {
        if self.reference_capital_paise.0 <= 0
            || self.margin_per_lot_paise.0 <= 0
            || self.base_lots == 0
            || self.max_lots_cap == 0
            || available_cash_paise.0 <= 0
            || effective_buying_power_paise.0 <= 0
        {
            return 0;
        }

        // 1. Linear cash scaling via exact i128 integer floor (zero floats).
        let linear_lots_i128 = (i128::from(self.base_lots)
            .saturating_mul(i128::from(available_cash_paise.0)))
            / i128::from(self.reference_capital_paise.0);
        if linear_lots_i128 <= 0 {
            return 0;
        }

        // 2. Remaining <= 85% peak-margin headroom ceiling (integer floor).
        let cap_bps = self.max_peak_util_bps.min(PEAK_MARGIN_HEADROOM_CAP_BPS);
        let max_allowed_margin_i128 = (i128::from(effective_buying_power_paise.0)
            .saturating_mul(i128::from(cap_bps)))
            / 10_000_i128;
        let used_i128 = i128::from(currently_used_margin_paise.0.max(0));
        let remaining_headroom_i128 = max_allowed_margin_i128.saturating_sub(used_i128).max(0);
        let headroom_lots_i128 = remaining_headroom_i128 / i128::from(self.margin_per_lot_paise.0);

        let bounded = linear_lots_i128
            .min(headroom_lots_i128)
            .min(i128::from(self.max_lots_cap));
        u32::try_from(bounded.max(0)).unwrap_or(self.max_lots_cap)
    }

    /// Compute scaled integer quantity (`scaled_lots * lot_size`).
    #[must_use]
    pub fn scale_quantity(
        &self,
        lot_size: u32,
        available_cash_paise: Paise,
        effective_buying_power_paise: Paise,
        currently_used_margin_paise: Paise,
    ) -> u32 {
        self.scale_lots(
            available_cash_paise,
            effective_buying_power_paise,
            currently_used_margin_paise,
        )
        .saturating_mul(lot_size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_linearly_with_integer_floor_and_never_exceeds_85pct_headroom() {
        let spec = StrategyCapitalSpec {
            reference_capital_paise: Paise(100_000_000), // ₹10,00,000 -> 4 base lots
            base_lots: 4,
            margin_per_lot_paise: Paise(15_000_000), // ₹1,50,000 / lot
            max_lots_cap: 20,
            max_peak_util_bps: 8_500,
        };

        // 1. Exact 1x reference cash (₹10L cash, ₹10L BP, ₹0 used):
        //    linear = 4, 85% headroom = ₹8.5L / ₹1.5L = floor(5.66) = 5 -> min(4, 5) = 4 lots.
        assert_eq!(
            spec.scale_lots(Paise(100_000_000), Paise(100_000_000), Paise(0)),
            4
        );

        // 2. 2x live cash (₹20L cash, ₹20L BP, ₹0 used):
        //    linear = 8, 85% headroom = ₹17L / ₹1.5L = 11 -> 8 lots (exact linear scaling!).
        assert_eq!(
            spec.scale_lots(Paise(200_000_000), Paise(200_000_000), Paise(0)),
            8
        );

        // 3. Fractional cash (₹14.99L -> floor(4 * 1.499) = 5 lots, never rounds up to 6!).
        assert_eq!(
            spec.scale_lots(Paise(149_999_999), Paise(200_000_000), Paise(0)),
            5
        );

        // 4. Peak-margin 85% headroom binding constraint:
        //    BP = ₹10L -> 85% cap = ₹8.5L; used = ₹5.6L -> headroom = ₹2.9L -> floor(2.9 / 1.5) = 1 lot!
        assert_eq!(
            spec.scale_lots(Paise(100_000_000), Paise(100_000_000), Paise(56_000_000)),
            1
        );

        // 5. Even if caller passes max_peak_util_bps = 9_500, hard 8_500 ceiling clamps it!
        let aggressive = StrategyCapitalSpec {
            max_peak_util_bps: 9_500,
            ..spec
        };
        assert_eq!(
            aggressive.scale_lots(Paise(100_000_000), Paise(100_000_000), Paise(56_000_000)),
            1
        );

        // 6. Quantity helper multiplies lots by lot_size cleanly.
        assert_eq!(
            spec.scale_quantity(75, Paise(200_000_000), Paise(200_000_000), Paise(0)),
            600
        );
    }
}
