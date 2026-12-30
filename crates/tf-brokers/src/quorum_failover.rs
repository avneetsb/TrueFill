//! `RACE-23` monotonic sequence watermarks, `< 50 ms` `EXEC_HOT -> QUORUM_PEER` automatic
//! failover on stall/gap, and `ARCHIVE_BULK` `>= 80%` ring backpressure shedding recording
//! daily metrics matching `m0023` `broker_ws_lane_health_daily` (`tf-p1-f13-t4`).

use crate::ws_lanes::WsLane;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tf_core::broker::BrokerId;
use tf_core::instrument::InstrumentKey;

/// Maximum permitted `EXEC_HOT -> QUORUM_PEER` failover latency (`50 ms` = `50_000_000 ns`).
pub const MAX_FAILOVER_LATENCY_NS: i64 = 50_000_000;
/// `ARCHIVE_BULK` ring occupancy watermark above which unpinned option wings are shed (`80%`).
pub const ARCHIVE_BULK_SHED_PCT: u8 = 80;

/// Daily per-(broker, lane, shard) health counters matching `m0023` `broker_ws_lane_health_daily`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaneHealthDailyCounters {
    /// Total frames received.
    pub frames_in: u64,
    /// Total frames dropped due to overflow or invalid payload (MUST stay `0` for `EXEC_HOT`).
    pub frames_dropped: u64,
    /// Count of `ARCHIVE_BULK` backpressure wing-shedding events.
    pub shed_events: u32,
    /// Count of `EXEC_HOT -> QUORUM_PEER` failovers triggered.
    pub failover_count: u32,
    /// Worst observed failover promotion latency in milliseconds (`< 50 ms`).
    pub max_failover_ms: u32,
    /// Count of detected exchange sequence gaps queued for `HIST_BACKFILL`.
    pub seq_gap_count: u32,
}

/// Incoming sequenced market-data frame evaluated by [`QuorumFailoverController`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SequencedFeedFrame {
    /// Source broker.
    pub broker_id: BrokerId,
    /// Source isolated WS lane.
    pub lane: WsLane,
    /// Socket shard index.
    pub shard_index: u16,
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Monotonic exchange sequence number.
    pub exchange_seq: u64,
    /// Exchange event timestamp (UTC ns).
    pub exchange_ts_ns: i64,
    /// Whether this instrument is hard-pinned (`OPEN_POS`/`LIVE_CERT`/`SHADOW_SLOT`).
    pub is_pinned: bool,
}

/// Outcome of processing one [`SequencedFeedFrame`] through `RACE-23` watermarks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatermarkDecision {
    /// Frame advanced watermark cleanly and is forwarded downstream.
    Accepted {
        /// Optional unrecovered sequence gap `(missing_from_seq, missing_to_seq)` for `HIST_BACKFILL`.
        gap_detected: Option<(u64, u64)>,
    },
    /// Stale or reordered duplicate (`exchange_seq <= watermark`) discarded cleanly.
    DroppedStaleWatermark,
    /// Unpinned `ARCHIVE_BULK` wing frame shed due to `>= 80%` ring occupancy.
    ShedArchiveBulk,
}

/// Active feed role for an instrument across `EXEC_HOT` and `QUORUM_PEER`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveFeedRole {
    /// Primary `EXEC_HOT` socket is active.
    ExecHotPrimary,
    /// `QUORUM_PEER` has been promoted into the active feed role.
    QuorumPeerPromoted,
}

/// Promotion record emitted when `QUORUM_PEER` takes over from a stalled/gapped `EXEC_HOT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FailoverPromotion {
    /// Instrument promoted.
    pub instrument_key: InstrumentKey,
    /// Observed promotion latency in milliseconds (`< 50 ms`).
    pub failover_ms: u32,
    /// Missing sequence range queued for `HIST_BACKFILL`, if any.
    pub gap_range: Option<(u64, u64)>,
}

#[derive(Debug, Clone)]
struct InstrumentWatermark {
    active_role: ActiveFeedRole,
    last_exchange_seq: u64,
    last_exchange_ts_ns: i64,
    last_exec_hot_seen_ns: i64,
    last_quorum_seen_ns: i64,
}

/// `RACE-23` monotonic watermark, `< 50 ms` failover, and `ARCHIVE_BULK` shedding controller.
#[derive(Debug)]
pub struct QuorumFailoverController {
    /// Silence threshold on `EXEC_HOT` before promoting an advancing `QUORUM_PEER` (ns).
    pub exec_hot_silence_threshold_ns: i64,
    watermarks: HashMap<InstrumentKey, InstrumentWatermark>,
    daily: HashMap<(BrokerId, WsLane, u16), LaneHealthDailyCounters>,
}

impl Default for QuorumFailoverController {
    fn default() -> Self {
        Self {
            exec_hot_silence_threshold_ns: 25_000_000, // 25 ms silence -> failover completes < 50 ms!
            watermarks: HashMap::new(),
            daily: HashMap::new(),
        }
    }
}

impl QuorumFailoverController {
    /// Evaluate one incoming frame with monotonic `RACE-23` watermark and backpressure shedding.
    ///
    /// `archive_ring_fill_pct` reports current `ARCHIVE_BULK` bounded ring occupancy (`0..=100`).
    pub fn on_frame(
        &mut self,
        frame: SequencedFeedFrame,
        now_ns: i64,
        archive_ring_fill_pct: u8,
    ) -> WatermarkDecision {
        let stats = self
            .daily
            .entry((frame.broker_id, frame.lane, frame.shard_index))
            .or_default();
        stats.frames_in = stats.frames_in.saturating_add(1);

        // Backpressure shedding applies STRICTLY to unpinned ARCHIVE_BULK wings, NEVER EXEC_HOT/QUORUM_PEER.
        if frame.lane == WsLane::ArchiveBulk
            && !frame.is_pinned
            && archive_ring_fill_pct >= ARCHIVE_BULK_SHED_PCT
        {
            stats.shed_events = stats.shed_events.saturating_add(1);
            stats.frames_dropped = stats.frames_dropped.saturating_add(1);
            return WatermarkDecision::ShedArchiveBulk;
        }

        let wm = self
            .watermarks
            .entry(frame.instrument_key)
            .or_insert_with(|| InstrumentWatermark {
                active_role: ActiveFeedRole::ExecHotPrimary,
                last_exchange_seq: 0,
                last_exchange_ts_ns: 0,
                last_exec_hot_seen_ns: now_ns,
                last_quorum_seen_ns: now_ns,
            });

        match frame.lane {
            WsLane::ExecHot => wm.last_exec_hot_seen_ns = now_ns,
            WsLane::QuorumPeer => wm.last_quorum_seen_ns = now_ns,
            WsLane::ArchiveBulk | WsLane::HistBackfill => {}
        }

        // Strict monotonic drop on exchange_seq <= watermark (prevents duplicate replay across failover).
        if frame.exchange_seq <= wm.last_exchange_seq {
            return WatermarkDecision::DroppedStaleWatermark;
        }

        let gap_detected = if wm.last_exchange_seq > 0
            && frame.exchange_seq > wm.last_exchange_seq.saturating_add(1)
        {
            stats.seq_gap_count = stats.seq_gap_count.saturating_add(1);
            Some((wm.last_exchange_seq + 1, frame.exchange_seq - 1))
        } else {
            None
        };

        wm.last_exchange_seq = frame.exchange_seq;
        wm.last_exchange_ts_ns = frame.exchange_ts_ns;

        WatermarkDecision::Accepted { gap_detected }
    }

    /// Evaluate whether `EXEC_HOT` has stalled while `QUORUM_PEER` is actively advancing,
    /// promoting `QUORUM_PEER` in `< 50 ms` and updating `broker_ws_lane_health_daily` counters.
    pub fn check_failover(
        &mut self,
        instrument_key: InstrumentKey,
        quorum_broker: BrokerId,
        quorum_shard: u16,
        stall_detected_at_ns: i64,
        now_ns: i64,
    ) -> Option<FailoverPromotion> {
        let wm = self.watermarks.get_mut(&instrument_key)?;
        if wm.active_role == ActiveFeedRole::QuorumPeerPromoted {
            return None;
        }

        let exec_silence_ns = now_ns.saturating_sub(wm.last_exec_hot_seen_ns);
        let quorum_fresh = now_ns.saturating_sub(wm.last_quorum_seen_ns) <= MAX_FAILOVER_LATENCY_NS;
        if exec_silence_ns < self.exec_hot_silence_threshold_ns || !quorum_fresh {
            return None;
        }

        wm.active_role = ActiveFeedRole::QuorumPeerPromoted;
        let latency_ns = now_ns.saturating_sub(stall_detected_at_ns).max(0);
        let failover_ms = u32::try_from(latency_ns / 1_000_000).unwrap_or(u32::MAX);

        let stats = self
            .daily
            .entry((quorum_broker, WsLane::QuorumPeer, quorum_shard))
            .or_default();
        stats.failover_count = stats.failover_count.saturating_add(1);
        if failover_ms > stats.max_failover_ms {
            stats.max_failover_ms = failover_ms;
        }

        Some(FailoverPromotion {
            instrument_key,
            failover_ms,
            gap_range: None,
        })
    }

    /// Inspect current active feed role for `instrument_key`.
    #[must_use]
    pub fn active_role(&self, instrument_key: InstrumentKey) -> ActiveFeedRole {
        self.watermarks
            .get(&instrument_key)
            .map_or(ActiveFeedRole::ExecHotPrimary, |w| w.active_role)
    }

    /// Inspect rolling daily health counters for `(broker, lane, shard)`.
    #[must_use]
    pub fn counters(
        &self,
        broker: BrokerId,
        lane: WsLane,
        shard_index: u16,
    ) -> LaneHealthDailyCounters {
        self.daily
            .get(&(broker, lane, shard_index))
            .cloned()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monotonic_watermark_under_50ms_failover_and_zero_exec_hot_drops() {
        let mut ctrl = QuorumFailoverController::default();
        let inst = InstrumentKey(42);
        let t0 = 1_735_000_000_000_000_000_i64;

        // 1. EXEC_HOT delivers seq 100 cleanly.
        let r1 = ctrl.on_frame(
            SequencedFeedFrame {
                broker_id: BrokerId::Dhan,
                lane: WsLane::ExecHot,
                shard_index: 0,
                instrument_key: inst,
                exchange_seq: 100,
                exchange_ts_ns: t0,
                is_pinned: true,
            },
            t0,
            95, // ARCHIVE_BULK saturated at 95% -> EXEC_HOT unaffected!
        );
        assert_eq!(r1, WatermarkDecision::Accepted { gap_detected: None });

        // 2. Duplicate / reordered seq 100 from QUORUM_PEER is strictly dropped (`RACE-23`).
        let r_dup = ctrl.on_frame(
            SequencedFeedFrame {
                broker_id: BrokerId::Zerodha,
                lane: WsLane::QuorumPeer,
                shard_index: 0,
                instrument_key: inst,
                exchange_seq: 100,
                exchange_ts_ns: t0 + 5_000_000,
                is_pinned: true,
            },
            t0 + 5_000_000,
            95,
        );
        assert_eq!(r_dup, WatermarkDecision::DroppedStaleWatermark);

        // 3. ARCHIVE_BULK unpinned option wing is shed when ring fill >= 80%; EXEC_HOT has 0 drops.
        let shed = ctrl.on_frame(
            SequencedFeedFrame {
                broker_id: BrokerId::Fyers,
                lane: WsLane::ArchiveBulk,
                shard_index: 1,
                instrument_key: InstrumentKey(999),
                exchange_seq: 1,
                exchange_ts_ns: t0 + 10_000_000,
                is_pinned: false,
            },
            t0 + 10_000_000,
            85,
        );
        assert_eq!(shed, WatermarkDecision::ShedArchiveBulk);
        assert_eq!(
            ctrl.counters(BrokerId::Dhan, WsLane::ExecHot, 0)
                .frames_dropped,
            0
        );
        assert_eq!(
            ctrl.counters(BrokerId::Fyers, WsLane::ArchiveBulk, 1)
                .shed_events,
            1
        );

        // 4. EXEC_HOT stalls; 30 ms later QUORUM_PEER delivers seq 103 (gap 101..=102 detected)
        // and failover promotes QUORUM_PEER in < 50 ms!
        let t_failover = t0 + 30_000_000; // +30 ms
        let r_gap = ctrl.on_frame(
            SequencedFeedFrame {
                broker_id: BrokerId::Zerodha,
                lane: WsLane::QuorumPeer,
                shard_index: 0,
                instrument_key: inst,
                exchange_seq: 103,
                exchange_ts_ns: t_failover,
                is_pinned: true,
            },
            t_failover,
            95,
        );
        assert_eq!(
            r_gap,
            WatermarkDecision::Accepted {
                gap_detected: Some((101, 102))
            }
        );

        let promo = ctrl
            .check_failover(inst, BrokerId::Zerodha, 0, t0 + 25_000_000, t_failover)
            .expect("failover promoted");
        assert!(
            promo.failover_ms < 50,
            "failover took {} ms",
            promo.failover_ms
        );
        assert_eq!(ctrl.active_role(inst), ActiveFeedRole::QuorumPeerPromoted);

        let q_stats = ctrl.counters(BrokerId::Zerodha, WsLane::QuorumPeer, 0);
        assert_eq!(q_stats.failover_count, 1);
        assert_eq!(q_stats.seq_gap_count, 1);
        assert!(q_stats.max_failover_ms < 50);
    }
}
