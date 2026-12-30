//! Decreasing-Conviction Top-20 Margin Allocator Guarded Against `RACE-26` (`tf-p2-f13-t6`,
//! `ARCH-01` pure deterministic, `m0024` `broker_conviction_rankings` parity).
//!
//! Allocates available `premarket_broker_risk_plans.max_deployable_paise` strictly in
//! **decreasing conviction order** (`rank 1 -> 20`), skipping candidates whose required
//! short/long margin exceeds remaining headroom (`SkippedMargin`) without stalling lower-ranked
//! smaller-margin candidates, while serializing all reservation mutations under an atomic
//! `(trade_date, broker_id, epoch)` Compare-And-Swap reservation table preventing `RACE-26`
//! (two concurrent signals double-spending the same broker's margin pool).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentKey, Paise};
use thiserror::Error;

/// Maximum ranked slots per broker (`ADR-C16-05`).
pub const MAX_TOP20_SLOTS: usize = 20;

/// Allocation outcome per ranked candidate (`broker_conviction_rankings.allocation_state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CandidateAllocationState {
    /// Queued awaiting evaluation.
    Queued,
    /// Margin reserved atomically under `(trade_date, broker_id, epoch)`.
    Allocated,
    /// Required margin exceeded remaining broker headroom.
    SkippedMargin,
    /// Skipped due to rule/exclusion/correlation/max-slot cap.
    SkippedRule,
    /// Draining prior to EOD auto-flat.
    Draining,
}

/// Candidate submitted to [`Top20MarginAllocator::allocate_ranked_batch`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllocationCandidate {
    /// 1-indexed rank (`1..=20`).
    pub rank_pos: u8,
    /// Owning strategy ID.
    pub strategy_id: u32,
    /// Canonical instrument key.
    pub instrument_key: InstrumentKey,
    /// Composite integer conviction score (`0..=10_000 bps`).
    pub conviction_bps: u16,
    /// Required margin in exact paise (`> 0`, verified by `tf-rms::short_margin`).
    pub required_margin_paise: Paise,
    /// Whether symbol passed all pre-trade C10/C16 rules (`false` -> `SkippedRule`).
    pub rule_eligible: bool,
}

/// Per-candidate allocation decision persisted to `broker_conviction_rankings`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllocationOutcomeRow {
    /// 1-indexed rank (`1..=20`).
    pub rank_pos: u8,
    /// Canonical instrument key.
    pub instrument_key: InstrumentKey,
    /// Composite integer conviction (`0..=10_000 bps`).
    pub conviction_bps: u16,
    /// Reserved margin in exact paise (`0` if skipped).
    pub allocated_margin_paise: Paise,
    /// Final allocation status.
    pub state: CandidateAllocationState,
}

/// Typed errors returned by [`Top20MarginAllocator`] (`RACE-26` CAS conflicts).
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum AllocatorError {
    /// Broker margin pool not initialized for `(trade_date, broker_id)`.
    #[error("margin pool missing for trade_date={trade_date_yyyymmdd} broker={broker_id:?}")]
    PoolNotInitialized {
        /// Civil trading date.
        trade_date_yyyymmdd: u32,
        /// Owning broker.
        broker_id: BrokerId,
    },
    /// `RACE-26`: concurrent mutation advanced the `(trade_date, broker_id)` reservation epoch!
    #[error(
        "RACE-26 CAS conflict on ({trade_date_yyyymmdd}, {broker_id:?}): expected epoch {expected_epoch}, observed {actual_epoch}"
    )]
    Race26EpochMismatch {
        /// Civil trading date.
        trade_date_yyyymmdd: u32,
        /// Owning broker.
        broker_id: BrokerId,
        /// Caller's stale expected epoch.
        expected_epoch: u64,
        /// Current authoritative epoch.
        actual_epoch: u64,
    },
}

/// Authoritative per-`(trade_date, broker_id)` reservation pool guarded by CAS `epoch`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrokerMarginPool {
    /// Civil IST trading date (`YYYYMMDD`).
    pub trade_date_yyyymmdd: u32,
    /// Owning broker.
    pub broker_id: BrokerId,
    /// Strictly monotonic CAS epoch incremented on every reservation/release (`RACE-26`).
    pub epoch: u64,
    /// Total deployable intraday ceiling from `premarket_broker_risk_plans.max_deployable_paise`.
    pub max_deployable_paise: Paise,
    /// Currently reserved margin across active positions (`BTreeMap<InstrumentKey, Paise>`).
    pub reservations: BTreeMap<InstrumentKey, Paise>,
}

impl BrokerMarginPool {
    /// Total reserved margin in exact paise.
    #[must_use]
    pub fn total_reserved_paise(&self) -> Paise {
        let sum: i128 = self.reservations.values().map(|p| i128::from(p.0)).sum();
        Paise(i64::try_from(sum.clamp(0, i128::from(i64::MAX))).unwrap_or(i64::MAX))
    }

    /// Remaining unallocated headroom in exact paise (`max_deployable - total_reserved`).
    #[must_use]
    pub fn remaining_headroom_paise(&self) -> Paise {
        Paise(
            self.max_deployable_paise
                .0
                .saturating_sub(self.total_reserved_paise().0)
                .max(0),
        )
    }
}

/// Pure deterministic Top-20 decreasing-conviction allocator with `RACE-26` CAS fencing (`ARCH-01`).
#[derive(Clone, Debug, Default)]
pub struct Top20MarginAllocator {
    pools: BTreeMap<(u32, u8), BrokerMarginPool>,
}

impl Top20MarginAllocator {
    /// Initialize or reset a broker's intraday deployable margin pool from the `08:45 IST` plan.
    pub fn init_pool(
        &mut self,
        trade_date_yyyymmdd: u32,
        broker_id: BrokerId,
        max_deployable_paise: Paise,
    ) -> u64 {
        let pool = BrokerMarginPool {
            trade_date_yyyymmdd,
            broker_id,
            epoch: 1,
            max_deployable_paise: Paise(max_deployable_paise.0.max(0)),
            reservations: BTreeMap::new(),
        };
        self.pools
            .insert((trade_date_yyyymmdd, broker_id as u8), pool);
        1
    }

    /// Inspect a broker's current pool and CAS epoch.
    #[must_use]
    pub fn pool(&self, trade_date_yyyymmdd: u32, broker_id: BrokerId) -> Option<&BrokerMarginPool> {
        self.pools.get(&(trade_date_yyyymmdd, broker_id as u8))
    }

    /// Atomically allocate margin strictly in **decreasing conviction order** (`rank 1 -> 20`),
    /// guarded by CAS `expected_epoch` (`RACE-26`).
    ///
    /// Returns `(new_epoch, outcomes)`. Rejects stale callers with [`AllocatorError::Race26EpochMismatch`]
    /// so two concurrent signals can NEVER double-spend the same broker margin pool!
    pub fn allocate_ranked_batch(
        &mut self,
        trade_date_yyyymmdd: u32,
        broker_id: BrokerId,
        expected_epoch: u64,
        candidates: &[AllocationCandidate],
    ) -> Result<(u64, Vec<AllocationOutcomeRow>), AllocatorError> {
        let key = (trade_date_yyyymmdd, broker_id as u8);
        let pool = self
            .pools
            .get_mut(&key)
            .ok_or(AllocatorError::PoolNotInitialized {
                trade_date_yyyymmdd,
                broker_id,
            })?;

        if pool.epoch != expected_epoch {
            return Err(AllocatorError::Race26EpochMismatch {
                trade_date_yyyymmdd,
                broker_id,
                expected_epoch,
                actual_epoch: pool.epoch,
            });
        }

        // Enforce strict decreasing conviction order with deterministic instrument_key ASC tie-break.
        let mut ordered: Vec<&AllocationCandidate> = candidates.iter().collect();
        ordered.sort_by(|a, b| {
            b.conviction_bps
                .cmp(&a.conviction_bps)
                .then_with(|| a.instrument_key.0.cmp(&b.instrument_key.0))
        });
        ordered.truncate(MAX_TOP20_SLOTS);

        let mut remaining = pool.remaining_headroom_paise().0;
        let mut outcomes = Vec::with_capacity(ordered.len());
        let mut any_reserved = false;

        for (idx, cand) in ordered.into_iter().enumerate() {
            let rank = (idx + 1) as u8;
            if !cand.rule_eligible || cand.required_margin_paise.0 <= 0 {
                outcomes.push(AllocationOutcomeRow {
                    rank_pos: rank,
                    instrument_key: cand.instrument_key,
                    conviction_bps: cand.conviction_bps,
                    allocated_margin_paise: Paise(0),
                    state: CandidateAllocationState::SkippedRule,
                });
                continue;
            }
            if pool.reservations.len() >= MAX_TOP20_SLOTS
                && !pool.reservations.contains_key(&cand.instrument_key)
            {
                outcomes.push(AllocationOutcomeRow {
                    rank_pos: rank,
                    instrument_key: cand.instrument_key,
                    conviction_bps: cand.conviction_bps,
                    allocated_margin_paise: Paise(0),
                    state: CandidateAllocationState::SkippedRule,
                });
                continue;
            }
            if cand.required_margin_paise.0 > remaining {
                outcomes.push(AllocationOutcomeRow {
                    rank_pos: rank,
                    instrument_key: cand.instrument_key,
                    conviction_bps: cand.conviction_bps,
                    allocated_margin_paise: Paise(0),
                    state: CandidateAllocationState::SkippedMargin,
                });
                continue;
            }

            remaining -= cand.required_margin_paise.0;
            let entry = pool
                .reservations
                .entry(cand.instrument_key)
                .or_insert(Paise(0));
            entry.0 = entry.0.saturating_add(cand.required_margin_paise.0);
            any_reserved = true;
            outcomes.push(AllocationOutcomeRow {
                rank_pos: rank,
                instrument_key: cand.instrument_key,
                conviction_bps: cand.conviction_bps,
                allocated_margin_paise: cand.required_margin_paise,
                state: CandidateAllocationState::Allocated,
            });
        }

        if any_reserved {
            pool.epoch = pool.epoch.saturating_add(1);
        }
        Ok((pool.epoch, outcomes))
    }

    /// Release reserved margin when a position closes, advancing the CAS epoch cleanly.
    pub fn release_reservation(
        &mut self,
        trade_date_yyyymmdd: u32,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
    ) -> Result<u64, AllocatorError> {
        let key = (trade_date_yyyymmdd, broker_id as u8);
        let pool = self
            .pools
            .get_mut(&key)
            .ok_or(AllocatorError::PoolNotInitialized {
                trade_date_yyyymmdd,
                broker_id,
            })?;
        if pool.reservations.remove(&instrument_key).is_some() {
            pool.epoch = pool.epoch.saturating_add(1);
        }
        Ok(pool.epoch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocates_in_decreasing_conviction_order_skips_oversized_and_prevents_race26_double_spend() {
        let mut alloc = Top20MarginAllocator::default();
        let date = 20_261_230;
        let ep1 = alloc.init_pool(date, BrokerId::Dhan, Paise(10_000_000)); // ₹1,00,000 deployable

        let batch = vec![
            AllocationCandidate {
                rank_pos: 1,
                strategy_id: 1,
                instrument_key: InstrumentKey(1),
                conviction_bps: 9_200,
                required_margin_paise: Paise(6_000_000), // Fits -> ₹40k left
                rule_eligible: true,
            },
            AllocationCandidate {
                rank_pos: 2,
                strategy_id: 1,
                instrument_key: InstrumentKey(2),
                conviction_bps: 8_800,
                required_margin_paise: Paise(5_000_000), // Exceeds ₹40k -> SkippedMargin!
                rule_eligible: true,
            },
            AllocationCandidate {
                rank_pos: 3,
                strategy_id: 1,
                instrument_key: InstrumentKey(3),
                conviction_bps: 8_400,
                required_margin_paise: Paise(3_500_000), // Fits in ₹40k -> Allocated! ₹5k left
                rule_eligible: true,
            },
            AllocationCandidate {
                rank_pos: 4,
                strategy_id: 1,
                instrument_key: InstrumentKey(4),
                conviction_bps: 8_100,
                required_margin_paise: Paise(1_000_000),
                rule_eligible: false, // SkippedRule!
            },
        ];

        let (ep2, rows) = alloc
            .allocate_ranked_batch(date, BrokerId::Dhan, ep1, &batch)
            .expect("batch1");
        assert_eq!(ep2, 2);
        assert_eq!(rows[0].state, CandidateAllocationState::Allocated);
        assert_eq!(rows[1].state, CandidateAllocationState::SkippedMargin);
        assert_eq!(rows[2].state, CandidateAllocationState::Allocated);
        assert_eq!(rows[3].state, CandidateAllocationState::SkippedRule);

        let pool = alloc.pool(date, BrokerId::Dhan).expect("pool");
        assert_eq!(pool.total_reserved_paise(), Paise(9_500_000));
        assert_eq!(pool.remaining_headroom_paise(), Paise(500_000));

        // RACE-26: concurrent signal holding stale epoch=1 attempts to double-spend ₹60,000 -> REJECTED!
        let race_err = alloc.allocate_ranked_batch(date, BrokerId::Dhan, ep1, &batch[..1]);
        assert_eq!(
            race_err,
            Err(AllocatorError::Race26EpochMismatch {
                trade_date_yyyymmdd: date,
                broker_id: BrokerId::Dhan,
                expected_epoch: 1,
                actual_epoch: 2,
            })
        );
        // Total reserved never exceeded max_deployable_paise!
        assert!(
            alloc
                .pool(date, BrokerId::Dhan)
                .expect("pool")
                .total_reserved_paise()
                <= Paise(10_000_000)
        );

        // Releasing InstrumentKey(1) frees ₹60,000 and advances epoch to 3.
        let ep3 = alloc
            .release_reservation(date, BrokerId::Dhan, InstrumentKey(1))
            .expect("release");
        assert_eq!(ep3, 3);
        assert_eq!(
            alloc
                .pool(date, BrokerId::Dhan)
                .expect("pool")
                .remaining_headroom_paise(),
            Paise(6_500_000)
        );
    }
}
