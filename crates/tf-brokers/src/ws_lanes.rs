//! Segregated 4-lane broker WebSocket router (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`,
//! `HIST_BACKFILL`) and Fyers Standard/Prime plan-tier auto-sharding with lock-free
//! `ArcSwap<LaneRoutingSnapshot>` hot-path lookup (`tf-p1-f13-t2`).

use arc_swap::ArcSwap;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tf_core::broker::BrokerId;
use tf_core::instrument::InstrumentKey;

/// Four isolated WebSocket/feed lanes preventing bulk archival head-of-line blocking (`RACE-23`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WsLane {
    /// Dedicated lowest-latency sockets strictly for live traded & hard-pinned symbols.
    ExecHot,
    /// Cross-broker verification & `< 50 ms` warm-standby failover sockets.
    QuorumPeer,
    /// Tier-A/Tier-B archival option-chain sockets (sheddable at `>= 80%` ring fill).
    ArchiveBulk,
    /// Rate-budgeted REST historical gap-refill lane (`HIST_REAL`).
    HistBackfill,
}

impl WsLane {
    /// Exact SQL `CHECK` constraint string in `m0023` `broker_ws_lane_assignments`.
    #[must_use]
    pub const fn as_sql(self) -> &'static str {
        match self {
            Self::ExecHot => "EXEC_HOT",
            Self::QuorumPeer => "QUORUM_PEER",
            Self::ArchiveBulk => "ARCHIVE_BULK",
            Self::HistBackfill => "HIST_BACKFILL",
        }
    }
}

/// Fyers broker API subscription tier governing per-socket symbol & REST quotas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FyersPlanTier {
    /// Standard Fyers tier (`200` symbols/socket, `<= 4 req/s` backfill).
    Standard,
    /// Prime Fyers tier (`500` symbols/socket, `<= 7 req/s` backfill).
    Prime,
    /// Non-Fyers broker default tier.
    Default,
}

impl FyersPlanTier {
    /// Exact SQL `CHECK` token in `m0023` `broker_ws_lane_assignments.plan_tier`.
    #[must_use]
    pub const fn as_sql(self) -> &'static str {
        match self {
            Self::Standard => "STANDARD",
            Self::Prime => "PRIME",
            Self::Default => "DEFAULT",
        }
    }

    /// Maximum symbols permitted per WebSocket connection for `(broker, tier)`.
    #[must_use]
    pub const fn max_symbols_per_socket(broker: BrokerId, tier: Self) -> usize {
        match (broker, tier) {
            (BrokerId::Fyers, Self::Standard) => 200,
            (BrokerId::Fyers, Self::Prime) => 500,
            (BrokerId::Dhan, _) => 1_000,
            (BrokerId::Zerodha, _) => 3_000,
            _ => 200,
        }
    }
}

/// Single deterministic socket shard assignment persisted to `broker_ws_lane_assignments`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaneShardAssignment {
    /// Owning broker.
    pub broker_id: BrokerId,
    /// Target isolated lane.
    pub lane: WsLane,
    /// Plan tier used for shard capacity sizing.
    pub plan_tier: FyersPlanTier,
    /// Zero-based socket shard index within `(broker_id, lane)`.
    pub shard_index: u16,
    /// Assigned canonical instrument key.
    pub instrument_key: InstrumentKey,
    /// Per-socket symbol capacity limit.
    pub max_syms: usize,
    /// Whether this symbol is hard-pinned (`OPEN_POS`/`LIVE_CERT`/`SHADOW_SLOT`).
    pub pinned: bool,
}

/// Immutable lock-free routing snapshot published via [`ArcSwap`].
#[derive(Debug, Default, Clone)]
pub struct LaneRoutingSnapshot {
    /// Monotonic generation counter incremented on each rebalance.
    pub version: u64,
    /// Full list of shard assignments.
    pub assignments: Vec<LaneShardAssignment>,
    /// O(1) lookup from `(broker_id, instrument_key)` -> `(lane, shard_index)`.
    index: HashMap<(BrokerId, InstrumentKey), (WsLane, u16)>,
}

impl LaneRoutingSnapshot {
    /// Build a deterministic sharded routing snapshot from requested `(broker, lane, key, pinned)` tuples.
    #[must_use]
    pub fn build(
        version: u64,
        fyers_tier: FyersPlanTier,
        requests: &[(BrokerId, WsLane, InstrumentKey, bool)],
    ) -> Self {
        let mut counts: HashMap<(BrokerId, WsLane), usize> = HashMap::new();
        let mut assignments = Vec::with_capacity(requests.len());
        let mut index = HashMap::with_capacity(requests.len());

        // Sort deterministically so shard indices never churn across identical restarts.
        let mut sorted = requests.to_vec();
        sorted.sort_by_key(|&(b, lane, key, pinned)| (b, lane, !pinned, key.0));

        for (broker_id, lane, instrument_key, pinned) in sorted {
            let tier = if broker_id == BrokerId::Fyers {
                fyers_tier
            } else {
                FyersPlanTier::Default
            };
            let max_syms = FyersPlanTier::max_symbols_per_socket(broker_id, tier).max(1);
            let slot = counts.entry((broker_id, lane)).or_insert(0);
            let shard_index = u16::try_from(*slot / max_syms).unwrap_or(u16::MAX);
            *slot += 1;

            assignments.push(LaneShardAssignment {
                broker_id,
                lane,
                plan_tier: tier,
                shard_index,
                instrument_key,
                max_syms,
                pinned,
            });
            index.insert((broker_id, instrument_key), (lane, shard_index));
        }

        Self {
            version,
            assignments,
            index,
        }
    }

    /// Lock-free O(1) lane and shard lookup for an incoming broker symbol.
    #[inline]
    #[must_use]
    pub fn route(&self, broker: BrokerId, key: InstrumentKey) -> Option<(WsLane, u16)> {
        self.index.get(&(broker, key)).copied()
    }

    /// Count distinct socket shards allocated for `(broker, lane)`.
    #[must_use]
    pub fn shard_count(&self, broker: BrokerId, lane: WsLane) -> usize {
        self.assignments
            .iter()
            .filter(|a| a.broker_id == broker && a.lane == lane)
            .map(|a| usize::from(a.shard_index) + 1)
            .max()
            .unwrap_or(0)
    }
}

/// Lock-free hot-path handle holding the active [`LaneRoutingSnapshot`].
pub struct WsLaneRouter {
    snapshot: ArcSwap<LaneRoutingSnapshot>,
}

impl Default for WsLaneRouter {
    fn default() -> Self {
        Self::new(LaneRoutingSnapshot::default())
    }
}

impl WsLaneRouter {
    /// Construct a router initialized with `initial`.
    #[must_use]
    pub fn new(initial: LaneRoutingSnapshot) -> Self {
        Self {
            snapshot: ArcSwap::from_pointee(initial),
        }
    }

    /// Atomically swap in a new rebalanced routing snapshot with zero reader blocking.
    pub fn swap_snapshot(&self, next: LaneRoutingSnapshot) {
        self.snapshot.store(Arc::new(next));
    }

    /// Lock-free snapshot load on the hot path.
    #[must_use]
    pub fn load(&self) -> Arc<LaneRoutingSnapshot> {
        self.snapshot.load_full()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_lane_isolation_and_fyers_plan_tier_auto_sharding() {
        // 450 MCX symbols on Fyers Standard (200/socket) -> 3 shards; on Prime (500/socket) -> 1 shard.
        let mut reqs = Vec::new();
        for i in 0..450_u64 {
            reqs.push((
                BrokerId::Fyers,
                WsLane::ArchiveBulk,
                InstrumentKey(10_000 + i),
                false,
            ));
        }
        reqs.push((BrokerId::Dhan, WsLane::ExecHot, InstrumentKey(1), true));
        reqs.push((
            BrokerId::Zerodha,
            WsLane::QuorumPeer,
            InstrumentKey(1),
            true,
        ));

        let std_snap = LaneRoutingSnapshot::build(1, FyersPlanTier::Standard, &reqs);
        assert_eq!(
            std_snap.shard_count(BrokerId::Fyers, WsLane::ArchiveBulk),
            3
        );
        assert_eq!(
            std_snap.route(BrokerId::Dhan, InstrumentKey(1)),
            Some((WsLane::ExecHot, 0))
        );
        assert_eq!(
            std_snap.route(BrokerId::Zerodha, InstrumentKey(1)),
            Some((WsLane::QuorumPeer, 0))
        );

        let prime_snap = LaneRoutingSnapshot::build(2, FyersPlanTier::Prime, &reqs);
        assert_eq!(
            prime_snap.shard_count(BrokerId::Fyers, WsLane::ArchiveBulk),
            1
        );

        let router = WsLaneRouter::new(std_snap);
        assert_eq!(router.load().version, 1);
        router.swap_snapshot(prime_snap);
        assert_eq!(router.load().version, 2);
        assert_eq!(
            router
                .load()
                .shard_count(BrokerId::Fyers, WsLane::ArchiveBulk),
            1
        );
    }
}
