//! Four-lane isolated `rtrb` SPSC ring scheduler feeding [`MultiBrokerL5Aggregator`] and
//! [`QuorumFailoverController`] while enforcing the Screener `ActiveUniverseSnapshot` subscription
//! boundary (`ARCH-13`, `RACE-23`).

use rtrb::{Consumer, Producer, RingBuffer};
use std::collections::HashSet;
use tf_brokers::aggregator::{AggregatorDecision, MultiBrokerL5Aggregator};
use tf_brokers::quorum_failover::{
    QuorumFailoverController, SequencedFeedFrame, WatermarkDecision,
};
use tf_brokers::ws_lanes::{FyersPlanTier, LaneRoutingSnapshot, WsLane, WsLaneRouter};
use tf_core::broker::BrokerId;
use tf_core::instrument::InstrumentKey;
use tf_core::market_data::TickL5;

/// Bounded per-lane SPSC ring capacity (`4_096` × `256 B TickL5` = `1 MiB` contiguous).
pub const LANE_RING_CAPACITY: usize = 4_096;

/// Minimal Screener `ActiveUniverseSnapshot` subscription envelope consumed by `market-ingestor`
/// (`ARCH-13`: `market-ingestor` never queries search registry research tables directly).
#[derive(Debug, Clone, Default)]
pub struct ActiveUniverseView {
    /// Monotonic universe version from screener.
    pub version: u64,
    /// Hard-pinned live/open-pos/shadow instruments routed strictly to `EXEC_HOT` + `QUORUM_PEER`.
    pub pinned_exec_hot: Vec<(BrokerId, InstrumentKey)>,
    /// Tier-A/Tier-B archival instruments routed strictly to `ARCHIVE_BULK`.
    pub archive_bulk: Vec<(BrokerId, InstrumentKey)>,
    /// Hard cap on total WebSocket symbols (`max_ws_symbols`).
    pub max_ws_symbols: usize,
}

/// Isolated 4-lane SPSC producer/consumer pair wiring broker decoders into the L5 aggregator.
pub struct IngestorLaneScheduler {
    router: WsLaneRouter,
    exec_hot_tx: Producer<(SequencedFeedFrame, TickL5)>,
    exec_hot_rx: Consumer<(SequencedFeedFrame, TickL5)>,
    quorum_tx: Producer<(SequencedFeedFrame, TickL5)>,
    quorum_rx: Consumer<(SequencedFeedFrame, TickL5)>,
    archive_tx: Producer<(SequencedFeedFrame, TickL5)>,
    archive_rx: Consumer<(SequencedFeedFrame, TickL5)>,
    failover: QuorumFailoverController,
    aggregator: MultiBrokerL5Aggregator,
    pinned_set: HashSet<InstrumentKey>,
}

impl IngestorLaneScheduler {
    /// Allocate isolated bounded `rtrb` SPSC rings for `EXEC_HOT`, `QUORUM_PEER`, and `ARCHIVE_BULK`.
    #[must_use]
    pub fn new() -> Self {
        let (exec_hot_tx, exec_hot_rx) = RingBuffer::new(LANE_RING_CAPACITY);
        let (quorum_tx, quorum_rx) = RingBuffer::new(LANE_RING_CAPACITY);
        let (archive_tx, archive_rx) = RingBuffer::new(LANE_RING_CAPACITY);
        Self {
            router: WsLaneRouter::default(),
            exec_hot_tx,
            exec_hot_rx,
            quorum_tx,
            quorum_rx,
            archive_tx,
            archive_rx,
            failover: QuorumFailoverController::default(),
            aggregator: MultiBrokerL5Aggregator::new(),
            pinned_set: HashSet::new(),
        }
    }

    /// Apply a new Screener `ActiveUniverseView`, honoring `max_ws_symbols` while keeping all
    /// `pinned_exec_hot` symbols intact (`RACE-20`).
    pub fn apply_universe(&mut self, universe: &ActiveUniverseView, fyers_tier: FyersPlanTier) {
        self.pinned_set.clear();
        let mut requests = Vec::new();
        for &(broker, key) in &universe.pinned_exec_hot {
            self.pinned_set.insert(key);
            requests.push((broker, WsLane::ExecHot, key, true));
            let peer = match broker {
                BrokerId::Dhan => BrokerId::Zerodha,
                BrokerId::Zerodha => BrokerId::Dhan,
                other => other,
            };
            requests.push((peer, WsLane::QuorumPeer, key, true));
        }

        let remaining_cap = universe
            .max_ws_symbols
            .saturating_sub(universe.pinned_exec_hot.len());
        for &(broker, key) in universe.archive_bulk.iter().take(remaining_cap) {
            if !self.pinned_set.contains(&key) {
                requests.push((broker, WsLane::ArchiveBulk, key, false));
            }
        }

        let snap = LaneRoutingSnapshot::build(universe.version, fyers_tier, &requests);
        self.router.swap_snapshot(snap);
    }

    /// Current `ARCHIVE_BULK` ring occupancy percentage (`0..=100`).
    #[must_use]
    pub fn archive_fill_pct(&self) -> u8 {
        let slots = self.archive_rx.slots();
        u8::try_from((slots.saturating_mul(100)) / LANE_RING_CAPACITY).unwrap_or(100)
    }

    /// Enqueue a decoded tick into its isolated SPSC ring without blocking across `.await`.
    #[allow(dead_code)]
    pub fn push_tick(&mut self, frame: SequencedFeedFrame, tick: TickL5) -> bool {
        let tx = match frame.lane {
            WsLane::ExecHot => &mut self.exec_hot_tx,
            WsLane::QuorumPeer => &mut self.quorum_tx,
            WsLane::ArchiveBulk | WsLane::HistBackfill => &mut self.archive_tx,
        };
        tx.push((frame, tick)).is_ok()
    }

    /// Drain all three isolated SPSC rings in strict priority order (`EXEC_HOT` -> `QUORUM_PEER`
    /// -> `ARCHIVE_BULK`), applying `RACE-23` watermarks and L5 aggregation.
    pub fn drain_priority(&mut self, now_ns: i64) -> Vec<TickL5> {
        let mut emitted = Vec::new();
        let archive_pct = self.archive_fill_pct();

        while let Ok((frame, tick)) = self.exec_hot_rx.pop() {
            if let WatermarkDecision::Accepted { .. } =
                self.failover.on_frame(frame, now_ns, archive_pct)
                && let AggregatorDecision::Accepted(t) = self.aggregator.ingest(tick, now_ns)
            {
                emitted.push(t);
            }
        }
        while let Ok((frame, tick)) = self.quorum_rx.pop() {
            if let WatermarkDecision::Accepted { .. } =
                self.failover.on_frame(frame, now_ns, archive_pct)
                && let AggregatorDecision::Accepted(t) = self.aggregator.ingest(tick, now_ns)
            {
                emitted.push(t);
            }
        }
        while let Ok((frame, tick)) = self.archive_rx.pop() {
            if let WatermarkDecision::Accepted { .. } =
                self.failover.on_frame(frame, now_ns, archive_pct)
                && let AggregatorDecision::Accepted(t) = self.aggregator.ingest(tick, now_ns)
            {
                emitted.push(t);
            }
        }
        emitted
    }

    /// Inspect current lock-free lane router.
    #[must_use]
    pub fn router(&self) -> &WsLaneRouter {
        &self.router
    }
}

impl Default for IngestorLaneScheduler {
    fn default() -> Self {
        Self::new()
    }
}
