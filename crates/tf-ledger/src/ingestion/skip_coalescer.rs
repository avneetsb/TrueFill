//! Decision ledger `60 s` burst skip coalescer (`tf:ledger:skip:*`, `50_000/day` cap) keeping `taken = true`
//! trades `100%` lossless (`tf-p3-f6-t3`).

use std::collections::BTreeMap;

use app_cache::CacheStore;
use serde::{Deserialize, Serialize};

use crate::ingestion::ring_emitter::LedgerPersistEvent;

/// Coalescing window duration (`60 s`).
pub const SKIP_COALESCE_WINDOW_SEC: i64 = 60;
/// Daily hard cap on coalesced skip rows persisted per trading day (`50_000/day`).
pub const SKIP_DAILY_CAP: u64 = 50_000;

/// Decision produced by [`SkipBurstCoalescer::ingest`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoalesceAction {
    /// `taken == true` trade — ALWAYS passed through untouched & lossless (`100%`).
    PassThroughTaken(LedgerPersistEvent),
    /// First skip in a `60 s` bucket — persist new coalesced row with `skip_coalesce_key`.
    InsertCoalescedSkip(LedgerPersistEvent),
    /// Duplicate skip in same `(strategy_id, instrument_key, bucket_60s, block_reason)` —
    /// increment existing row's `skip_count` in place (`UPDATE ... SET skip_count = skip_count + 1`).
    IncrementExistingSkip {
        /// Deterministic bucket key matching `idx_decision_ledger_skip_coalesce`.
        coalesce_key: String,
        /// Updated cumulative skip count in this `60 s` window.
        new_skip_count: u32,
        /// Updated `last_seen_ts_ns`.
        last_seen_ts_ns: i64,
    },
    /// Daily skip row budget (`50_000/day`) exhausted — drop only skipped signals, never taken trades.
    DroppedDailyCap {
        /// Deterministic bucket key.
        coalesce_key: String,
    },
}

/// Deterministic `skip_coalesce_key` for `(strategy_id, instrument_key, bucket_60s, block_reason)`.
#[must_use]
pub fn compute_skip_coalesce_key(
    strategy_id: &str,
    instrument_key: i64,
    signal_ts_ns: i64,
    block_reason: &str,
) -> String {
    let epoch_sec = signal_ts_ns.div_euclid(1_000_000_000);
    let bucket_60s = epoch_sec.div_euclid(SKIP_COALESCE_WINDOW_SEC);
    format!("tf:ledger:skip:{strategy_id}:{instrument_key}:{bucket_60s}:{block_reason}")
}

/// In-memory + Valkey-backed skip burst coalescer guaranteeing lossless `taken = true` capture.
#[derive(Debug)]
pub struct SkipBurstCoalescer {
    daily_cap: u64,
    day_bucket: i64,
    daily_skip_rows_inserted: u64,
    active_buckets: BTreeMap<String, u32>,
}

impl Default for SkipBurstCoalescer {
    fn default() -> Self {
        Self::new(SKIP_DAILY_CAP)
    }
}

impl SkipBurstCoalescer {
    /// Construct a coalescer with explicit daily row cap (defaults to `50_000/day`).
    #[must_use]
    pub const fn new(daily_cap: u64) -> Self {
        Self {
            daily_cap,
            day_bucket: -1,
            daily_skip_rows_inserted: 0,
            active_buckets: BTreeMap::new(),
        }
    }

    /// Number of unique coalesced skip rows inserted today.
    #[must_use]
    pub const fn daily_skip_rows_inserted(&self) -> u64 {
        self.daily_skip_rows_inserted
    }

    /// Ingest one event synchronously (for fast in-process or Valkey-synced consumers).
    pub fn ingest(&mut self, mut ev: LedgerPersistEvent) -> CoalesceAction {
        if ev.taken {
            return CoalesceAction::PassThroughTaken(ev);
        }

        let day = ev.signal_ts_ns.div_euclid(86_400 * 1_000_000_000);
        if day != self.day_bucket {
            self.day_bucket = day;
            self.daily_skip_rows_inserted = 0;
            self.active_buckets.clear();
        }

        let key = compute_skip_coalesce_key(
            &ev.strategy_id,
            ev.instrument_key,
            ev.signal_ts_ns,
            &ev.block_reason,
        );
        if let Some(count) = self.active_buckets.get_mut(&key) {
            *count = count.saturating_add(ev.skip_count.max(1));
            return CoalesceAction::IncrementExistingSkip {
                coalesce_key: key,
                new_skip_count: *count,
                last_seen_ts_ns: ev.signal_ts_ns,
            };
        }

        if self.daily_skip_rows_inserted >= self.daily_cap {
            return CoalesceAction::DroppedDailyCap { coalesce_key: key };
        }

        self.daily_skip_rows_inserted = self.daily_skip_rows_inserted.saturating_add(1);
        let initial = ev.skip_count.max(1);
        self.active_buckets.insert(key.clone(), initial);
        ev.skip_coalesce_key = Some(key);
        ev.skip_count = initial;
        CoalesceAction::InsertCoalescedSkip(ev)
    }

    /// Ingest and mirror active bucket state into Valkey (`tf:ledger:skip:*`, `60 s` TTL).
    pub async fn ingest_with_cache(
        &mut self,
        cache: &dyn CacheStore,
        ev: LedgerPersistEvent,
    ) -> CoalesceAction {
        let action = self.ingest(ev);
        match &action {
            CoalesceAction::InsertCoalescedSkip(inserted) => {
                if let Some(key) = &inserted.skip_coalesce_key {
                    let _ = cache
                        .set_raw(
                            key,
                            &inserted.skip_count.to_string(),
                            SKIP_COALESCE_WINDOW_SEC as u64,
                        )
                        .await;
                }
            }
            CoalesceAction::IncrementExistingSkip {
                coalesce_key,
                new_skip_count,
                ..
            } => {
                let _ = cache
                    .set_raw(
                        coalesce_key,
                        &new_skip_count.to_string(),
                        SKIP_COALESCE_WINDOW_SEC as u64,
                    )
                    .await;
            }
            CoalesceAction::PassThroughTaken(_) | CoalesceAction::DroppedDailyCap { .. } => {}
        }
        action
    }
}

#[cfg(test)]
#[allow(clippy::panic)]
mod tests {
    use super::*;
    use crate::ingestion::ring_emitter::LedgerMode;
    use app_cache::InMemoryCache;

    #[tokio::test]
    async fn coalesces_10000_skips_over_5_minutes_into_5_rows_while_keeping_100_taken_lossless() {
        let cache = InMemoryCache::default();
        let mut coalescer = SkipBurstCoalescer::default();
        let base_ns: i64 = 1_767_100_200_000_000_000; // aligned to 60s multiple
        let mut inserted_skips = 0_u64;
        let mut total_skip_sum = 0_u64;
        let mut passed_taken = 0_u64;

        for i in 0..10_000_i64 {
            // Spread across 5 consecutive 60-second buckets (0..300s)
            let ts_ns = base_ns + ((i * 30_000_000) % (300 * 1_000_000_000));
            let skip = LedgerPersistEvent::new_v7(
                ts_ns,
                LedgerMode::Paper,
                false,
                "RMS_SPREAD_WIDE",
                "strat-burst",
                777,
                "NIFTY26JANFUT",
                None,
            );
            match coalescer.ingest_with_cache(&cache, skip).await {
                CoalesceAction::InsertCoalescedSkip(_) => {
                    inserted_skips += 1;
                    total_skip_sum += 1;
                }
                CoalesceAction::IncrementExistingSkip { .. } => {
                    total_skip_sum += 1;
                }
                other => panic!("unexpected skip action: {other:?}"),
            }
            if i % 100 == 0 {
                let taken = LedgerPersistEvent::new_v7(
                    ts_ns,
                    LedgerMode::Live,
                    true,
                    "NONE",
                    "strat-burst",
                    777,
                    "NIFTY26JANFUT",
                    None,
                );
                assert!(matches!(
                    coalescer.ingest_with_cache(&cache, taken).await,
                    CoalesceAction::PassThroughTaken(_)
                ));
                passed_taken += 1;
            }
        }

        assert!(inserted_skips <= 5, "got {inserted_skips} skip rows");
        assert_eq!(total_skip_sum, 10_000);
        assert_eq!(passed_taken, 100);
    }
}
