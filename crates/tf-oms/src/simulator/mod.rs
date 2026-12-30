//! Self-calibrating zero-allocation L5 matching simulator (`tf-p2-f1-t6`).

/// Zero-alloc 5-level book walk with convex overflow slippage & circuit-lock guard.
pub mod book_walk;
/// Bounded Huber weekly calibrator (`<= 25%` step cap, `>= 50` fills, `PENDING_REVIEW`).
pub mod calibrate;
/// Passive resting queue-position depletion tracker.
pub mod queue;
/// Seeded `ChaCha8Rng` RTT delay min-heap (`fixed_rtt_ms >= 1`).
pub mod rtt_queue;

use tf_core::{Price, TickL5};

use crate::fsm::Side;
use crate::simulator::book_walk::{BookWalkFill, BookWalkParams, walk_l5_book};
use crate::simulator::queue::{PassiveQueueTracker, QueueDepletionParams};

/// High-throughput (`>= 1.5M ticks/s`) zero-allocation L5 simulator engine.
#[derive(Clone, Debug)]
pub struct L5MatchingSimulator {
    /// Book-walk slippage parameters.
    pub book_params: BookWalkParams,
    /// Passive queue depletion parameters.
    pub queue_params: QueueDepletionParams,
    /// Total ticks processed.
    pub ticks_processed: u64,
    /// Total passive fills produced.
    pub passive_fills: u64,
}

impl Default for L5MatchingSimulator {
    fn default() -> Self {
        Self::new(BookWalkParams::default(), QueueDepletionParams::default())
    }
}

impl L5MatchingSimulator {
    /// Construct a simulator with explicit book-walk and queue parameters.
    #[must_use]
    pub const fn new(book_params: BookWalkParams, queue_params: QueueDepletionParams) -> Self {
        Self {
            book_params,
            queue_params,
            ticks_processed: 0,
            passive_fills: 0,
        }
    }

    /// Execute an aggressive market or marketable limit order directly against `tick` (0 heap allocs).
    #[inline]
    #[must_use]
    pub fn match_aggressive(
        &self,
        tick: &TickL5,
        side: Side,
        qty: u32,
        limit_price: Option<Price>,
    ) -> BookWalkFill {
        walk_l5_book(tick, side, qty, limit_price, &self.book_params)
    }

    /// Process one incoming [`TickL5`] against an optional passive order slice with zero heap allocations.
    #[inline]
    pub fn on_tick_zero_alloc(
        &mut self,
        tick: &TickL5,
        passive_orders: &mut [PassiveQueueTracker],
    ) -> u32 {
        self.ticks_processed = self.ticks_processed.saturating_add(1);
        let mut total_filled = 0_u32;
        for ord in passive_orders.iter_mut() {
            if ord.remaining_qty > 0 {
                let f = ord.on_tick(tick, &self.queue_params);
                if f > 0 {
                    total_filled = total_filled.saturating_add(f);
                    self.passive_fills = self.passive_fills.saturating_add(1);
                }
            }
        }
        total_filled
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::DepthLevel;

    #[test]
    fn simulator_matches_aggressive_and_passive_zero_alloc() {
        let mut sim = L5MatchingSimulator::default();
        let mut tick = TickL5 {
            ltp: 2_500_000,
            volume: 10_000,
            ..TickL5::default()
        };
        for i in 0..5 {
            tick.bids[i] = DepthLevel {
                price: 2_499_500 - (i as i64) * 500,
                qty: 150,
                orders: 3,
                _pad: 0,
            };
            tick.asks[i] = DepthLevel {
                price: 2_500_500 + (i as i64) * 500,
                qty: 150,
                orders: 3,
                _pad: 0,
            };
        }
        let fill = sim.match_aggressive(&tick, Side::Buy, 100, None);
        assert_eq!(fill.filled_qty, 100);
        assert_eq!(fill.vwap_price, Price(2_500_500));

        let mut passive = [PassiveQueueTracker::join_back_of_queue(
            Side::Buy,
            Price(2_499_500),
            75,
            &tick,
        )];
        tick.ltp = 2_499_000;
        tick.volume = 10_200;
        assert_eq!(sim.on_tick_zero_alloc(&tick, &mut passive), 75);
        assert_eq!(sim.ticks_processed, 1);
    }
}
