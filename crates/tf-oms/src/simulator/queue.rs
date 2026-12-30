//! Passive limit-order queue-position depletion model (`tf-p2-f1-t6`).

use serde::{Deserialize, Serialize};
use tf_core::{Price, TickL5};

use crate::fsm::Side;

/// Passive queue-ahead depletion parameters.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct QueueDepletionParams {
    /// Fraction of traded volume at our limit price credited to depleting `q_ahead` (`0.1..=1.0`).
    pub trade_through_alpha: f64,
    /// Fraction of visible depth drop credited to cancellations ahead of our order (`0.0..=1.0`).
    pub p_cancel_ahead: f64,
}

impl Default for QueueDepletionParams {
    fn default() -> Self {
        Self {
            trade_through_alpha: 0.70,
            p_cancel_ahead: 0.35,
        }
    }
}

/// Passive resting limit order state tracked inside the L5 simulator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassiveQueueTracker {
    /// Side (`Buy` resting on bid, `Sell` resting on ask).
    pub side: Side,
    /// Resting limit price.
    pub limit_price: Price,
    /// Remaining unfilled order quantity.
    pub remaining_qty: u32,
    /// Estimated quantity resting strictly ahead in FIFO price-time priority.
    pub q_ahead: u32,
    /// Last observed visible depth at `limit_price`.
    pub last_level_qty: u32,
    /// Last observed cumulative volume on the instrument.
    pub last_volume: u64,
}

impl PassiveQueueTracker {
    /// Enqueue a passive order behind current visible depth at `limit_price`.
    #[must_use]
    pub fn join_back_of_queue(side: Side, limit_price: Price, qty: u32, tick: &TickL5) -> Self {
        let level_qty = visible_qty_at_price(tick, side, limit_price);
        Self {
            side,
            limit_price,
            remaining_qty: qty,
            q_ahead: level_qty,
            last_level_qty: level_qty,
            last_volume: tick.volume,
        }
    }

    /// Advance queue position on a new [`TickL5`] with zero heap allocations, returning fill qty.
    #[inline]
    pub fn on_tick(&mut self, tick: &TickL5, params: &QueueDepletionParams) -> u32 {
        if self.remaining_qty == 0 {
            return 0;
        }
        let vol_delta = tick.volume.saturating_sub(self.last_volume);
        self.last_volume = tick.volume;

        // 1. Price strictly traded through our limit -> immediate full fill!
        let traded_through = match self.side {
            Side::Buy => tick.ltp > 0 && tick.ltp < self.limit_price.0,
            Side::Sell => tick.ltp > self.limit_price.0,
        };
        if traded_through {
            let filled = self.remaining_qty;
            self.q_ahead = 0;
            self.remaining_qty = 0;
            return filled;
        }

        // 2. Depth drop at our price level reduces `q_ahead` via `p_cancel_ahead`.
        let curr_level_qty = visible_qty_at_price(tick, self.side, self.limit_price);
        if curr_level_qty < self.last_level_qty {
            let drop = self.last_level_qty - curr_level_qty;
            let cancel_depletion =
                (f64::from(drop) * params.p_cancel_ahead.clamp(0.0, 1.0)).floor() as u32;
            self.q_ahead = self.q_ahead.saturating_sub(cancel_depletion);
        }
        self.last_level_qty = curr_level_qty;

        // 3. Volume executed at our limit price depletes `q_ahead`, then fills `remaining_qty`.
        if tick.ltp == self.limit_price.0 && vol_delta > 0 {
            let credited =
                ((vol_delta as f64) * params.trade_through_alpha.clamp(0.05, 1.0)).floor() as u64;
            let credited_u32 = u32::try_from(credited).unwrap_or(u32::MAX);
            if credited_u32 <= self.q_ahead {
                self.q_ahead -= credited_u32;
                return 0;
            }
            let spillover = credited_u32 - self.q_ahead;
            self.q_ahead = 0;
            let fill = self.remaining_qty.min(spillover);
            self.remaining_qty -= fill;
            return fill;
        }

        0
    }
}

#[inline]
fn visible_qty_at_price(tick: &TickL5, side: Side, price: Price) -> u32 {
    let levels = match side {
        Side::Buy => &tick.bids,
        Side::Sell => &tick.asks,
    };
    for lvl in levels {
        if lvl.price == price.0 {
            return lvl.qty;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::DepthLevel;

    #[test]
    fn depletes_q_ahead_and_fills_passively_on_trade_through() {
        let mut t = TickL5 {
            ltp: 1_000_000,
            volume: 1_000,
            ..TickL5::default()
        };
        t.bids[0] = DepthLevel {
            price: 1_000_000,
            qty: 200,
            orders: 5,
            _pad: 0,
        };
        let params = QueueDepletionParams::default();
        let mut q = PassiveQueueTracker::join_back_of_queue(Side::Buy, Price(1_000_000), 50, &t);
        assert_eq!(q.q_ahead, 200);

        // Trade 300 at 1_000_000 -> credited = floor(300 * 0.70) = 210 -> 10 fills!
        t.volume = 1_300;
        assert_eq!(q.on_tick(&t, &params), 10);
        assert_eq!(q.remaining_qty, 40);

        // Trade through below bid -> remaining 40 fills immediately.
        t.ltp = 999_500;
        t.volume = 1_350;
        assert_eq!(q.on_tick(&t, &params), 40);
        assert_eq!(q.remaining_qty, 0);
    }
}
