//! Exact integer half-up ATM/ITM/OTM option strike resolver (`OptionsOrder`, `tf-p2-f1-t3`).

use serde::{Deserialize, Serialize};
use tf_core::Price;

/// Option contract right (`CE` or `PE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OptionRight {
    /// Call option.
    Call,
    /// Put option.
    Put,
}

/// Relative moneyness offset from ATM (`steps == 0` is ATM, positive OTM, negative ITM).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptionStrikeSelection {
    /// Option right (`Call` or `Put`).
    pub right: OptionRight,
    /// Signed step offset from ATM (`> 0` moves OTM, `< 0` moves ITM).
    pub otm_steps: i32,
}

/// Round `spot` (`Price(i64)` in `1e-4` INR) to exact nearest `strike_step` using integer half-up.
pub fn resolve_atm_strike(spot: Price, strike_step: Price) -> Result<Price, &'static str> {
    if spot.0 <= 0 || strike_step.0 <= 0 {
        return Err("spot and strike_step must be positive");
    }
    let step = i128::from(strike_step.0);
    let rounded = ((i128::from(spot.0) + step / 2) / step) * step;
    Ok(Price(rounded as i64))
}

/// Resolve an option strike from spot + `strike_step`, optionally snapping OTM when `allow_otm_snap`
/// is enabled and the computed strike is missing from `listed_strikes`.
pub fn resolve_option_strike(
    spot: Price,
    strike_step: Price,
    selection: OptionStrikeSelection,
    listed_strikes: &[Price],
    allow_otm_snap: bool,
) -> Result<Price, &'static str> {
    let atm = resolve_atm_strike(spot, strike_step)?;
    let dir: i64 = match selection.right {
        OptionRight::Call => 1,
        OptionRight::Put => -1,
    };
    let target = Price(
        atm.0.saturating_add(
            dir.saturating_mul(i64::from(selection.otm_steps))
                .saturating_mul(strike_step.0),
        ),
    );
    if listed_strikes.is_empty() || listed_strikes.contains(&target) {
        return Ok(target);
    }
    if !allow_otm_snap {
        return Err("requested strike is not listed and allow_otm_snap is false");
    }
    let snapped = match selection.right {
        OptionRight::Call => listed_strikes
            .iter()
            .copied()
            .filter(|s| s.0 >= target.0)
            .min(),
        OptionRight::Put => listed_strikes
            .iter()
            .copied()
            .filter(|s| s.0 <= target.0)
            .max(),
    };
    snapped.ok_or("no listed OTM strike available for snap")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_integer_half_up_atm_and_otm_snap() {
        // 24,525.00 with 50.00 step -> exact half-up rounds to 24,550.00.
        let atm = resolve_atm_strike(Price(245_250_000), Price(500_000)).expect("atm");
        assert_eq!(atm, Price(245_500_000));

        // 24,524.9999 -> rounds to 24,500.00.
        let atm_lo = resolve_atm_strike(Price(245_249_999), Price(500_000)).expect("atm lo");
        assert_eq!(atm_lo, Price(245_000_000));

        let listed = [Price(245_000_000), Price(246_000_000), Price(247_000_000)];
        let snapped = resolve_option_strike(
            Price(245_100_000),
            Price(500_000),
            OptionStrikeSelection {
                right: OptionRight::Call,
                otm_steps: 1,
            },
            &listed,
            true,
        )
        .expect("snap");
        assert_eq!(snapped, Price(246_000_000));
    }
}
