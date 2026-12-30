//! Deterministic RTT wire-delay min-heap enforcing `fixed_rtt_ms >= 1` (`tf-p2-f1-t6`)
//! using seeded `rand_chacha::ChaCha8Rng` (zero ambient entropy per `ARCH-01`).

use core::cmp::Reverse;
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use std::collections::BinaryHeap;

/// Minimum permitted RTT wire latency (`1 ms` = `1_000_000 ns`) forbidding fantasy `0 ms` fills.
pub const MIN_RTT_MS: u64 = 1;

/// Delayed wire event scheduled in the deterministic RTT min-heap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelayedEvent<T> {
    /// Deterministic delivery timestamp in UTC nanoseconds.
    pub deliver_ts_ns: i64,
    /// Monotonic tie-breaker sequence preserving FIFO order on equal timestamps.
    pub seq: u64,
    /// Carried payload.
    pub payload: T,
}

impl<T: Eq> Ord for DelayedEvent<T> {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.deliver_ts_ns
            .cmp(&other.deliver_ts_ns)
            .then_with(|| self.seq.cmp(&other.seq))
    }
}

impl<T: Eq> PartialOrd for DelayedEvent<T> {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// RTT delay model supporting fixed delay (`>= 1 ms`) or empirical CDF sampling via `ChaCha8Rng`.
#[derive(Clone, Debug)]
pub struct RttDelayQueue<T: Eq> {
    rng: ChaCha8Rng,
    fixed_rtt_ms: u64,
    jitter_ms: u64,
    next_seq: u64,
    heap: BinaryHeap<Reverse<DelayedEvent<T>>>,
}

impl<T: Eq> RttDelayQueue<T> {
    /// Construct a deterministic RTT queue seeded from `seed`. Clamps `fixed_rtt_ms >= 1`.
    #[must_use]
    pub fn new(seed: u64, fixed_rtt_ms: u64, jitter_ms: u64) -> Self {
        Self {
            rng: ChaCha8Rng::seed_from_u64(seed),
            fixed_rtt_ms: fixed_rtt_ms.max(MIN_RTT_MS),
            jitter_ms,
            next_seq: 0,
            heap: BinaryHeap::new(),
        }
    }

    /// Configured base RTT floor in milliseconds (always `>= 1 ms`).
    #[must_use]
    pub const fn fixed_rtt_ms(&self) -> u64 {
        self.fixed_rtt_ms
    }

    /// Sample next deterministic wire RTT in nanoseconds (`>= 1_000_000 ns`).
    pub fn sample_rtt_ns(&mut self) -> i64 {
        let extra_ms = if self.jitter_ms == 0 {
            0
        } else {
            self.rng.next_u64() % (self.jitter_ms + 1)
        };
        let total_ms = self.fixed_rtt_ms.saturating_add(extra_ms).max(MIN_RTT_MS);
        i64::try_from(total_ms)
            .unwrap_or(1)
            .saturating_mul(1_000_000)
    }

    /// Enqueue a payload sent at `sent_ts_ns`, returning its deterministic `deliver_ts_ns`.
    pub fn push(&mut self, sent_ts_ns: i64, payload: T) -> i64 {
        let delay_ns = self.sample_rtt_ns();
        let deliver_ts_ns = sent_ts_ns.saturating_add(delay_ns);
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.heap.push(Reverse(DelayedEvent {
            deliver_ts_ns,
            seq,
            payload,
        }));
        deliver_ts_ns
    }

    /// Pop the next ready payload whose `deliver_ts_ns <= now_ts_ns`.
    pub fn pop_ready(&mut self, now_ts_ns: i64) -> Option<DelayedEvent<T>> {
        let ready = self
            .heap
            .peek()
            .is_some_and(|Reverse(ev)| ev.deliver_ts_ns <= now_ts_ns);
        if ready {
            self.heap.pop().map(|Reverse(ev)| ev)
        } else {
            None
        }
    }

    /// Number of queued in-flight events.
    #[must_use]
    pub fn len(&self) -> usize {
        self.heap.len()
    }

    /// Returns `true` when no events are in flight.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forbids_zero_rtt_and_replays_identically_from_seed() {
        let mut q1 = RttDelayQueue::new(20_261_230, 0, 5);
        let mut q2 = RttDelayQueue::new(20_261_230, 0, 5);
        assert_eq!(q1.fixed_rtt_ms(), MIN_RTT_MS);

        let d1 = q1.push(1_000_000_000, "ord-1");
        let d2 = q2.push(1_000_000_000, "ord-1");
        assert_eq!(d1, d2);
        assert!(d1 >= 1_001_000_000);
        assert!(q1.pop_ready(1_000_999_999).is_none());
        assert_eq!(q1.pop_ready(d1).expect("ready").payload, "ord-1");
    }
}
