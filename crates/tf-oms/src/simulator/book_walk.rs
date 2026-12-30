//! Zero-allocation L5 book-walk matching engine with convex overflow slippage (`tf-p2-f1-t6`).

use serde::{Deserialize, Serialize};
use tf_core::{DepthLevel, Price, TickL5};

use crate::fsm::Side;

/// Bitflag indicating fill quantity overflowed visible L5 depth (`FillFlags::OVERFLOW_L5_EST`).
pub const FILL_FLAG_OVERFLOW_L5_EST: u16 = 0x0001;
/// Bitflag indicating exchange circuit lock prevented execution (`0` available opposite depth).
pub const FILL_FLAG_CIRCUIT_LOCKED: u16 = 0x0002;

/// Calibrated L5 book-walk parameters.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BookWalkParams {
    /// Available fraction of displayed L5 depth (`0.05..=1.0`, default `0.85`).
    pub alpha_liq: f64,
    /// Base overflow slippage in basis points when order exceeds L5 depth (`default 5.0 bps`).
    pub overflow_base_bps: f64,
    /// Convexity coefficient `k` in `base_bps + k * (overflow / avg_l5)^gamma`.
    pub overflow_k: f64,
    /// Convexity exponent `gamma` (default `1.5`).
    pub overflow_gamma: f64,
    /// Hard cap on overflow slippage in basis points (default `250.0 bps`).
    pub max_overflow_slippage_bps: f64,
}

impl Default for BookWalkParams {
    fn default() -> Self {
        Self {
            alpha_liq: 0.85,
            overflow_base_bps: 5.0,
            overflow_k: 12.0,
            overflow_gamma: 1.5,
            max_overflow_slippage_bps: 250.0,
        }
    }
}

/// Zero-allocation result of walking L5 depth for an aggressive market/marketable order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BookWalkFill {
    /// Executed quantity (`0` if opposite side is circuit-locked or limit not marketable).
    pub filled_qty: u32,
    /// Exact integer VWAP fill price (`Price(i64)` in `1e-4` INR).
    pub vwap_price: Price,
    /// Bitmask (`FILL_FLAG_*`).
    pub fill_flags: u16,
}

/// Walk visible 5-level depth (`asks` for Buy, `bids` for Sell) with zero heap allocations.
#[inline]
#[must_use]
pub fn walk_l5_book(
    tick: &TickL5,
    side: Side,
    qty: u32,
    limit_price: Option<Price>,
    params: &BookWalkParams,
) -> BookWalkFill {
    if qty == 0 {
        return BookWalkFill {
            filled_qty: 0,
            vwap_price: Price(0),
            fill_flags: 0,
        };
    }

    let levels: &[DepthLevel; 5] = match side {
        Side::Buy => &tick.asks,
        Side::Sell => &tick.bids,
    };

    // Circuit-lock zero-depth guard: if top-of-book opposite side has zero price or qty, 0 fill.
    if levels[0].price <= 0 || levels[0].qty == 0 {
        return BookWalkFill {
            filled_qty: 0,
            vwap_price: Price(0),
            fill_flags: FILL_FLAG_CIRCUIT_LOCKED,
        };
    }

    let alpha = params.alpha_liq.clamp(0.05, 1.0);
    let mut rem = qty;
    let mut filled = 0_u32;
    let mut notional_1e4 = 0_i128;
    let mut total_l5_qty = 0_u64;
    let mut last_valid_px = levels[0].price;

    for lvl in levels {
        if lvl.price <= 0 || lvl.qty == 0 {
            continue;
        }
        total_l5_qty += u64::from(lvl.qty);
        if let Some(lim) = limit_price {
            let marketable = match side {
                Side::Buy => lvl.price <= lim.0,
                Side::Sell => lvl.price >= lim.0,
            };
            if !marketable {
                break;
            }
        }
        last_valid_px = lvl.price;
        let avail = ((f64::from(lvl.qty) * alpha).floor() as u32).max(1);
        let take = rem.min(avail);
        filled = filled.saturating_add(take);
        notional_1e4 += i128::from(take) * i128::from(lvl.price);
        rem -= take;
        if rem == 0 {
            break;
        }
    }

    let mut flags = 0_u16;
    // Market orders (limit_price == None) overflow beyond L5 using convex slippage curve.
    if rem > 0 && limit_price.is_none() {
        flags |= FILL_FLAG_OVERFLOW_L5_EST;
        let avg_l5 = ((total_l5_qty as f64) / 5.0).max(1.0);
        let ratio = (f64::from(rem)) / avg_l5;
        let slip_bps = (params.overflow_base_bps
            + params.overflow_k * ratio.powf(params.overflow_gamma.max(1.0)))
        .min(params.max_overflow_slippage_bps.max(0.0));
        let slip_1e4 = ((last_valid_px as f64) * (slip_bps / 10_000.0)).round() as i64;
        let overflow_px = match side {
            Side::Buy => last_valid_px.saturating_add(slip_1e4.max(1)),
            Side::Sell => last_valid_px.saturating_sub(slip_1e4.max(1)).max(1),
        };
        filled = filled.saturating_add(rem);
        notional_1e4 += i128::from(rem) * i128::from(overflow_px);
    }

    if filled == 0 {
        return BookWalkFill {
            filled_qty: 0,
            vwap_price: Price(0),
            fill_flags: flags,
        };
    }

    let denom = i128::from(filled);
    let vwap = ((notional_1e4 + denom / 2) / denom) as i64;
    BookWalkFill {
        filled_qty: filled,
        vwap_price: Price(vwap),
        fill_flags: flags,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tick() -> TickL5 {
        let mut t = TickL5 {
            ltp: 1_000_000,
            ..TickL5::default()
        };
        for i in 0..5 {
            t.bids[i] = DepthLevel {
                price: 999_000 - (i as i64) * 500,
                qty: 100,
                orders: 4,
                _pad: 0,
            };
            t.asks[i] = DepthLevel {
                price: 1_001_000 + (i as i64) * 500,
                qty: 100,
                orders: 4,
                _pad: 0,
            };
        }
        t
    }

    #[test]
    fn walks_l5_and_applies_convex_overflow_and_circuit_lock() {
        let t = sample_tick();
        let params = BookWalkParams::default();

        // Market buy larger than total L5 liquidity sets OVERFLOW_L5_EST.
        let big = walk_l5_book(&t, Side::Buy, 800, None, &params);
        assert_eq!(big.filled_qty, 800);
        assert_ne!(big.fill_flags & FILL_FLAG_OVERFLOW_L5_EST, 0);
        assert!(big.vwap_price.0 > 1_001_000);

        // Circuit locked opposite side fills 0 qty.
        let locked = TickL5::default();
        let res = walk_l5_book(&locked, Side::Buy, 100, None, &params);
        assert_eq!(res.filled_qty, 0);
        assert_ne!(res.fill_flags & FILL_FLAG_CIRCUIT_LOCKED, 0);
    }
}
