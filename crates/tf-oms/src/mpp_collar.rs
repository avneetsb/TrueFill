//! Mandatory SEBI Market Price Protection (`MPP`) Collared Marketable Limit Orders
//! (`tf-p2-f12-t1`, `ARCH-01` pure deterministic, `ARCH-09` integer-exact `i128 -> Price(i64)`).
//!
//! Replaces blind `OrderType::Market` / `OrderType::Slm` dispatch with DPR-clamped,
//! tick-size-snapped collared limit prices computed strictly in integer `1e-4` INR.

use serde::{Deserialize, Serialize};
use tf_core::Price;

use crate::fsm::{OmsError, OrderType, Side};

/// Default emergency flatten escalation collar ladder in basis points (`0.5%`, `1.5%`, `3.0%`).
pub const EMERGENCY_FLATTEN_MPP_LADDER_BPS: [u32; 3] = [50, 150, 300];

/// Configuration for mandatory MPP collared marketable limit pricing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MppCollarConfig {
    /// Default entry/normal collar in basis points (e.g. `30` = `0.30%`).
    pub default_collar_bps: u32,
    /// Maximum collar allowed during emergency flatten escalation in basis points.
    pub max_flatten_collar_bps: u32,
}

impl Default for MppCollarConfig {
    fn default() -> Self {
        Self {
            default_collar_bps: 30,
            max_flatten_collar_bps: 300,
        }
    }
}

/// Snap `price_1e4` downward to a positive multiple of `tick_size_1e4`.
#[inline]
const fn floor_to_tick(price_1e4: i128, tick_size_1e4: i128) -> i128 {
    (price_1e4 / tick_size_1e4) * tick_size_1e4
}

/// Snap `price_1e4` upward to a positive multiple of `tick_size_1e4`.
#[inline]
const fn ceil_to_tick(price_1e4: i128, tick_size_1e4: i128) -> i128 {
    ((price_1e4 + tick_size_1e4 - 1) / tick_size_1e4) * tick_size_1e4
}

/// Compute a SEBI-compliant Market Price Protection (`MPP`) collared marketable limit price
/// strictly using `i128` intermediates, clamped inside exchange DPR/circuit bands
/// `[circuit_low_1e4, circuit_high_1e4]`, and snapped conservative-to-side to `tick_size_1e4`.
///
/// - Rejects stale/zero/negative `ltp_1e4` or `best_opp_1e4` with [`OmsError::MissingMppReference`].
/// - For [`Side::Buy`]: anchors on `max(ltp, best_ask)`, adds `+collar_bps`, clamps to
///   `[circuit_low, circuit_high]`, and snaps DOWN to tick (conservative: never overpays).
/// - For [`Side::Sell`]: anchors on `min(ltp, best_bid)`, subtracts `-collar_bps`, clamps to
///   `[circuit_low, circuit_high]`, and snaps UP to tick (conservative: never undersells).
#[allow(clippy::too_many_arguments)]
pub fn compute_mpp_limit_price(
    side: Side,
    ltp_1e4: Price,
    best_opp_1e4: Price,
    tick_size_1e4: i64,
    collar_bps: u32,
    circuit_low_1e4: Price,
    circuit_high_1e4: Price,
) -> Result<Price, OmsError> {
    if tick_size_1e4 <= 0 {
        return Err(OmsError::InvalidParam(
            "tick_size_1e4 must be > 0".to_string(),
        ));
    }
    if ltp_1e4.0 <= 0 || best_opp_1e4.0 <= 0 {
        return Err(OmsError::MissingMppReference {
            ltp_1e4: ltp_1e4.0,
            best_opp_1e4: best_opp_1e4.0,
        });
    }
    if circuit_low_1e4.0 < 0 || circuit_high_1e4.0 < 0 {
        return Err(OmsError::InvalidParam(
            "circuit bounds cannot be negative".to_string(),
        ));
    }
    if circuit_low_1e4.0 > 0 && circuit_high_1e4.0 > 0 && circuit_low_1e4.0 > circuit_high_1e4.0 {
        return Err(OmsError::InvalidParam(
            "circuit_low_1e4 cannot exceed circuit_high_1e4".to_string(),
        ));
    }

    let tick = i128::from(tick_size_1e4);
    let low_bound = if circuit_low_1e4.0 > 0 {
        ceil_to_tick(i128::from(circuit_low_1e4.0), tick)
    } else {
        tick
    };
    let high_bound = if circuit_high_1e4.0 > 0 {
        floor_to_tick(i128::from(circuit_high_1e4.0), tick)
    } else {
        i128::from(i64::MAX)
    };
    if high_bound < low_bound {
        return Err(OmsError::InvalidParam(
            "no valid tick exists within [circuit_low_1e4, circuit_high_1e4]".to_string(),
        ));
    }

    let ltp = i128::from(ltp_1e4.0);
    let opp = i128::from(best_opp_1e4.0);
    let bps = i128::from(collar_bps);

    let snapped = match side {
        Side::Buy => {
            let anchor = ltp.max(opp);
            let raw = (anchor * (10_000_i128 + bps)) / 10_000_i128;
            let clamped = raw.clamp(low_bound, high_bound);
            floor_to_tick(clamped, tick).max(low_bound)
        }
        Side::Sell => {
            let anchor = ltp.min(opp);
            let eff_bps = bps.min(9_999);
            let raw = (anchor * (10_000_i128 - eff_bps) + 9_999_i128) / 10_000_i128;
            let clamped = raw.clamp(low_bound, high_bound);
            ceil_to_tick(clamped, tick).min(high_bound)
        }
    };

    let final_px = i64::try_from(snapped)
        .map_err(|_| OmsError::InvalidParam("computed MPP price overflows i64".to_string()))?;
    if final_px <= 0 {
        return Err(OmsError::MissingMppReference {
            ltp_1e4: ltp_1e4.0,
            best_opp_1e4: best_opp_1e4.0,
        });
    }
    Ok(Price(final_px))
}

/// Reject any uncollared `OrderType::Market` or `OrderType::Slm` attempt on live dispatch.
///
/// Only collared [`OrderType::Limit`] or [`OrderType::Sl`] with strictly positive `limit_price`
/// may reach a broker adapter.
pub fn enforce_mpp_dispatch_guard(
    order_type: OrderType,
    limit_price: Price,
) -> Result<(), OmsError> {
    match order_type {
        OrderType::Market | OrderType::Slm => {
            Err(OmsError::UncollaredMarketOrderDenied { order_type })
        }
        OrderType::Limit | OrderType::Sl => {
            if limit_price.0 <= 0 {
                return Err(OmsError::MissingMppReference {
                    ltp_1e4: 0,
                    best_opp_1e4: 0,
                });
            }
            Ok(())
        }
    }
}

/// Compute an emergency flatten MPP limit price on escalation attempt `attempt` (`0..=2`),
/// strictly bounded inside exchange DPR `[circuit_low_1e4, circuit_high_1e4]`.
#[allow(clippy::too_many_arguments)]
pub fn compute_emergency_flatten_mpp_price(
    side: Side,
    ltp_1e4: Price,
    best_opp_1e4: Price,
    tick_size_1e4: i64,
    attempt: usize,
    circuit_low_1e4: Price,
    circuit_high_1e4: Price,
) -> Result<Price, OmsError> {
    let idx = attempt.min(EMERGENCY_FLATTEN_MPP_LADDER_BPS.len() - 1);
    let collar_bps = EMERGENCY_FLATTEN_MPP_LADDER_BPS[idx];
    compute_mpp_limit_price(
        side,
        ltp_1e4,
        best_opp_1e4,
        tick_size_1e4,
        collar_bps,
        circuit_low_1e4,
        circuit_high_1e4,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn computes_exact_tick_snapped_dpr_clamped_mpp_prices_and_denies_market_orders() {
        // Tick = ₹0.05 = 500 _1e4; LTP = ₹200.00 (2_000_000), Best Ask = ₹200.10 (2_001_000)
        // Collar = 50 bps (+0.5%) -> anchor=2_001_000 * 1.005 = 2_011_005 -> floor to 500 = 2_011_000 (₹201.10)
        let buy_px = compute_mpp_limit_price(
            Side::Buy,
            Price(2_000_000),
            Price(2_001_000),
            500,
            50,
            Price(1_800_000),
            Price(2_200_000),
        )
        .expect("buy mpp");
        assert_eq!(buy_px, Price(2_011_000));
        assert_eq!(buy_px.0 % 500, 0);

        // Sell: LTP = ₹200.00, Best Bid = ₹199.90 (1_999_000), collar = 50 bps
        // anchor=1_999_000 * 0.995 = 1_989_005 -> ceil to 500 = 1_989_500 (₹198.95)
        let sell_px = compute_mpp_limit_price(
            Side::Sell,
            Price(2_000_000),
            Price(1_999_000),
            500,
            50,
            Price(1_800_000),
            Price(2_200_000),
        )
        .expect("sell mpp");
        assert_eq!(sell_px, Price(1_989_500));
        assert_eq!(sell_px.0 % 500, 0);

        // DPR circuit clamp: Buy with huge collar clamps strictly at circuit_high_1e4.
        let buy_clamped = compute_mpp_limit_price(
            Side::Buy,
            Price(2_190_000),
            Price(2_195_000),
            500,
            500,
            Price(1_800_000),
            Price(2_200_000),
        )
        .expect("clamped");
        assert_eq!(buy_clamped, Price(2_200_000));

        // DPR circuit clamp: Sell with huge collar clamps strictly at circuit_low_1e4.
        let sell_clamped = compute_mpp_limit_price(
            Side::Sell,
            Price(1_810_000),
            Price(1_805_000),
            500,
            500,
            Price(1_800_000),
            Price(2_200_000),
        )
        .expect("clamped");
        assert_eq!(sell_clamped, Price(1_800_000));

        // Stale / zero reference rejected with MissingMppReference.
        assert!(matches!(
            compute_mpp_limit_price(
                Side::Buy,
                Price(0),
                Price(2_000_000),
                500,
                50,
                Price(1_800_000),
                Price(2_200_000)
            ),
            Err(OmsError::MissingMppReference { .. })
        ));
        assert!(matches!(
            compute_mpp_limit_price(
                Side::Sell,
                Price(2_000_000),
                Price(0),
                500,
                50,
                Price(1_800_000),
                Price(2_200_000)
            ),
            Err(OmsError::MissingMppReference { .. })
        ));

        // Blind MARKET & SL-M orders rejected unconditionally on live dispatch.
        assert_eq!(
            enforce_mpp_dispatch_guard(OrderType::Market, Price(2_000_000)),
            Err(OmsError::UncollaredMarketOrderDenied {
                order_type: OrderType::Market
            })
        );
        assert_eq!(
            enforce_mpp_dispatch_guard(OrderType::Slm, Price(2_000_000)),
            Err(OmsError::UncollaredMarketOrderDenied {
                order_type: OrderType::Slm
            })
        );
        assert!(enforce_mpp_dispatch_guard(OrderType::Limit, buy_px).is_ok());
        assert!(enforce_mpp_dispatch_guard(OrderType::Sl, sell_px).is_ok());

        // Emergency flatten ladder escalates monotonically within DPR bounds.
        let esc0 = compute_emergency_flatten_mpp_price(
            Side::Sell,
            Price(2_000_000),
            Price(2_000_000),
            500,
            0,
            Price(1_800_000),
            Price(2_200_000),
        )
        .expect("esc0");
        let esc2 = compute_emergency_flatten_mpp_price(
            Side::Sell,
            Price(2_000_000),
            Price(2_000_000),
            500,
            2,
            Price(1_800_000),
            Price(2_200_000),
        )
        .expect("esc2");
        assert!(esc2 < esc0);
        assert!(esc2 >= Price(1_800_000));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]
        #[test]
        fn prop_mpp_price_always_tick_aligned_and_within_dpr(
            ltp_ticks in 100i64..=100_000,
            opp_delta in -20i64..=20,
            collar_bps in 0u32..=1_000,
            is_buy in any::<bool>(),
        ) {
            let tick = 500_i64;
            let ltp = ltp_ticks * tick;
            let opp = ((ltp_ticks + opp_delta).max(1)) * tick;
            let low = ((ltp_ticks * 8 / 10).max(1)) * tick;
            let high = (ltp_ticks * 12 / 10) * tick;
            let side = if is_buy { Side::Buy } else { Side::Sell };
            let px = compute_mpp_limit_price(
                side,
                Price(ltp),
                Price(opp),
                tick,
                collar_bps,
                Price(low),
                Price(high),
            )
            .expect("valid mpp");
            prop_assert_eq!(px.0 % tick, 0);
            prop_assert!(px.0 >= low && px.0 <= high);
        }
    }
}
