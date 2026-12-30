//! C09 canonical `KernelEvent` variants & exact total-order `EventSortKey(ts_ns, priority, seq_id)`
//! (`tf-p2-f4-t2`, `FR-C09-01`, `FR-C09-02`).

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentKey, OrderIntent, Paise, Price, Segment, TickL5};
use tf_governance::kill_switch::KillMode;
use tf_oms::fsm::Side;
use uuid::Uuid;

/// Exact C09 priority constants (`0..=7`, lower runs first at equal `ts_ns`).
pub mod event_priority {
    /// Priority 0: C19 emergency kill latch update (highest priority).
    pub const KILL_LATCH: u8 = 0;
    /// Priority 1: Broker or simulator trade fill confirmation.
    pub const FILL: u8 = 1;
    /// Priority 2: Broker order ack, cancel ack, or rejection.
    pub const ORDER_ACK_REJECT: u8 = 2;
    /// Priority 3: C18 certificate / C16 policy / Top-20 conviction rank update.
    pub const CERT_POLICY_UPDATE: u8 = 3;
    /// Priority 4: C10 rules / C03 SPAN / `08:45 IST` pre-market risk plan update.
    pub const RULES_SPAN_UPDATE: u8 = 4;
    /// Priority 5: Deterministic kernel timer / rate-limit audit tick.
    pub const TIMER: u8 = 5;
    /// Priority 6: Consolidated `TickL5` market data or ML response/timeout.
    pub const TICK_L5: u8 = 6;
    /// Priority 7: Closed OHLCV bar event (lowest priority).
    pub const BAR_CLOSE: u8 = 7;
}

/// Exact C09 total-ordering comparator key `(ts_ns, priority, seq_id)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EventSortKey {
    /// Monotonic effective UTC timestamp in nanoseconds.
    pub ts_ns: i64,
    /// Exact event priority class `0..=7`.
    pub priority: u8,
    /// Strictly monotonic shard sequence ID.
    pub seq_id: u64,
}

/// Compact deterministic ML inference verdict stamped into the WAL (`MlResponse` / `MlTimeout`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MlDecisionSignal {
    /// Associated strategy slot (`0..255`).
    pub strategy_slot: u8,
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Predicted win probability in basis points (`0..=10_000`).
    pub confidence_bps: u16,
    /// Recommended direction (`Some(Side::Buy)` / `Some(Side::Sell)` / `None` hold).
    pub side: Option<Side>,
}

/// Deterministic `m0024` `08:45 IST` pre-market risk plan WAL event (`RACE-25`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PremarketRiskPlanEvent {
    /// Target broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Derived allocatable margin in exact paise (`<= 85%` peak cap).
    pub allocatable_margin_paise: Paise,
    /// Derived daily max loss cap in exact paise.
    pub daily_loss_cap_paise: Paise,
    /// True iff broker funds fetch succeeded cleanly; false forces `STALE_FAIL_CLOSED`.
    pub opening_allowed: bool,
    /// Canonical BLAKE3 digest of the derived plan.
    pub plan_hash: [u8; 32],
}

/// Deterministic `m0024` Top-20 conviction rank snapshot event (`RACE-26`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConvictionRankEvent {
    /// Target broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Cycle monotonic epoch.
    pub cycle_seq: u64,
    /// Top-ranked instrument key (`rank_pos = 1`).
    pub top_instrument: InstrumentKey,
    /// Integer conviction score (`0..=10_000` bps).
    pub conviction_bps: u16,
}

/// Canonical C09 `KernelEvent` processed uniformly across Backtest, Paper, WAL Replay, and Live.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KernelEvent {
    /// Priority 0: C19 kill switch mode change.
    KillLatch {
        /// Event timestamp (UTC ns).
        ts_ns: i64,
        /// Monotonic shard sequence ID.
        seq_id: u64,
        /// New global kill mode.
        mode: KillMode,
        /// Monotonic kill latch epoch.
        latch_epoch: u64,
    },
    /// Priority 1: Trade fill execution confirmation.
    Fill {
        /// Event timestamp (UTC ns).
        ts_ns: i64,
        /// Monotonic shard sequence ID.
        seq_id: u64,
        /// Strategy slot (`0..255`).
        strategy_slot: u8,
        /// Broker ID.
        broker_id: BrokerId,
        /// Target instrument key.
        instrument_key: InstrumentKey,
        /// Executed side (`Buy` / `Sell`).
        side: Side,
        /// Filled quantity (`> 0`).
        qty: u32,
        /// Executed fill price (`1e-4` INR).
        fill_price: Price,
        /// Order intent classification.
        intent: OrderIntent,
        /// Realized statutory charges in exact paise.
        charges_paise: Paise,
    },
    /// Priority 2: Broker order acknowledgement or rejection.
    OrderAckReject {
        /// Event timestamp (UTC ns).
        ts_ns: i64,
        /// Monotonic shard sequence ID.
        seq_id: u64,
        /// Broker ID.
        broker_id: BrokerId,
        /// Target instrument key.
        instrument_key: InstrumentKey,
        /// Client order tag hash / ID.
        client_order_tag: String,
        /// `true` if accepted/acknowledged, `false` if rejected.
        accepted: bool,
        /// Optional rejection reason code.
        reason_code: Option<String>,
    },
    /// Priority 3: C18 certificate / C16 policy / revocation epoch update.
    CertPolicyUpdate {
        /// Event timestamp (UTC ns).
        ts_ns: i64,
        /// Monotonic shard sequence ID.
        seq_id: u64,
        /// Updated C18 revocation epoch.
        rev_epoch: u64,
        /// Active policy BLAKE3 hash.
        policy_hash: [u8; 32],
    },
    /// Priority 3: Top-20 conviction rank cycle snapshot (`RACE-26`).
    ConvictionRankSnapshot {
        /// Event timestamp (UTC ns).
        ts_ns: i64,
        /// Monotonic shard sequence ID.
        seq_id: u64,
        /// Conviction snapshot payload.
        snapshot: ConvictionRankEvent,
    },
    /// Priority 4: C10 rules or C03 SPAN snapshot reload.
    RulesSpanUpdate {
        /// Event timestamp (UTC ns).
        ts_ns: i64,
        /// Monotonic shard sequence ID.
        seq_id: u64,
        /// Rules snapshot BLAKE3 hash.
        rules_hash: [u8; 32],
        /// SPAN effective date (`YYYYMMDD`).
        span_effective_yyyymmdd: u32,
    },
    /// Priority 4: `08:45 IST` per-broker pre-market risk plan (`RACE-25`).
    PremarketRiskPlan {
        /// Event timestamp (UTC ns).
        ts_ns: i64,
        /// Monotonic shard sequence ID.
        seq_id: u64,
        /// Immutable per-broker plan payload.
        plan: PremarketRiskPlanEvent,
    },
    /// Priority 5: Deterministic timer tick (session cutoffs, chase ladder, checkpoint cadence).
    Timer {
        /// Event timestamp (UTC ns).
        ts_ns: i64,
        /// Monotonic shard sequence ID.
        seq_id: u64,
        /// Timer tag (`"HEARTBEAT"`, `"AUTO_FLAT_CHECK"`, `"CHECKPOINT"`).
        timer_kind: String,
    },
    /// Priority 6: Consolidated `TickL5` market data update.
    TickL5 {
        /// Effective timestamp (UTC ns).
        ts_ns: i64,
        /// Monotonic shard sequence ID.
        seq_id: u64,
        /// Target segment for C10 session & CAS validation.
        segment: Segment,
        /// Compact `256 B` market data tick (stored boxed to keep enum compact).
        tick: Box<TickL5>,
    },
    /// Priority 6: Remote or local ML inference result recorded verbatim in WAL.
    MlResponse {
        /// Event timestamp (UTC ns).
        ts_ns: i64,
        /// Monotonic shard sequence ID.
        seq_id: u64,
        /// Correlated request UUID.
        request_id: Uuid,
        /// Deterministic ML signal.
        signal: MlDecisionSignal,
    },
    /// Priority 6: `5_000 µs` ML remote timeout recorded verbatim in WAL for exact replay.
    MlTimeout {
        /// Event timestamp (UTC ns).
        ts_ns: i64,
        /// Monotonic shard sequence ID.
        seq_id: u64,
        /// Correlated timed-out request UUID.
        request_id: Uuid,
        /// Elapsed timeout duration in microseconds (`>= 5_000`).
        elapsed_us: u32,
    },
    /// Priority 7: Closed deterministic OHLCV bar event.
    BarClose {
        /// Event timestamp (UTC ns).
        ts_ns: i64,
        /// Monotonic shard sequence ID.
        seq_id: u64,
        /// Target instrument key.
        instrument_key: InstrumentKey,
        /// Bar close price (`1e-4` INR).
        close_price: Price,
        /// Bar volume.
        volume: u64,
    },
}

impl KernelEvent {
    /// Return exact C09 priority rank `0..=7`.
    #[inline]
    #[must_use]
    pub const fn priority(&self) -> u8 {
        match self {
            Self::KillLatch { .. } => event_priority::KILL_LATCH,
            Self::Fill { .. } => event_priority::FILL,
            Self::OrderAckReject { .. } => event_priority::ORDER_ACK_REJECT,
            Self::CertPolicyUpdate { .. } | Self::ConvictionRankSnapshot { .. } => {
                event_priority::CERT_POLICY_UPDATE
            }
            Self::RulesSpanUpdate { .. } | Self::PremarketRiskPlan { .. } => {
                event_priority::RULES_SPAN_UPDATE
            }
            Self::Timer { .. } => event_priority::TIMER,
            Self::TickL5 { .. } | Self::MlResponse { .. } | Self::MlTimeout { .. } => {
                event_priority::TICK_L5
            }
            Self::BarClose { .. } => event_priority::BAR_CLOSE,
        }
    }

    /// Return the event's UTC nanosecond timestamp.
    #[inline]
    #[must_use]
    pub const fn ts_ns(&self) -> i64 {
        match self {
            Self::KillLatch { ts_ns, .. }
            | Self::Fill { ts_ns, .. }
            | Self::OrderAckReject { ts_ns, .. }
            | Self::CertPolicyUpdate { ts_ns, .. }
            | Self::ConvictionRankSnapshot { ts_ns, .. }
            | Self::RulesSpanUpdate { ts_ns, .. }
            | Self::PremarketRiskPlan { ts_ns, .. }
            | Self::Timer { ts_ns, .. }
            | Self::TickL5 { ts_ns, .. }
            | Self::MlResponse { ts_ns, .. }
            | Self::MlTimeout { ts_ns, .. }
            | Self::BarClose { ts_ns, .. } => *ts_ns,
        }
    }

    /// Return the event's monotonic shard sequence ID.
    #[inline]
    #[must_use]
    pub const fn seq_id(&self) -> u64 {
        match self {
            Self::KillLatch { seq_id, .. }
            | Self::Fill { seq_id, .. }
            | Self::OrderAckReject { seq_id, .. }
            | Self::CertPolicyUpdate { seq_id, .. }
            | Self::ConvictionRankSnapshot { seq_id, .. }
            | Self::RulesSpanUpdate { seq_id, .. }
            | Self::PremarketRiskPlan { seq_id, .. }
            | Self::Timer { seq_id, .. }
            | Self::TickL5 { seq_id, .. }
            | Self::MlResponse { seq_id, .. }
            | Self::MlTimeout { seq_id, .. }
            | Self::BarClose { seq_id, .. } => *seq_id,
        }
    }

    /// Construct the exact C09 total-ordering sort key `(ts_ns, priority, seq_id)`.
    #[inline]
    #[must_use]
    pub const fn sort_key(&self) -> EventSortKey {
        EventSortKey {
            ts_ns: self.ts_ns(),
            priority: self.priority(),
            seq_id: self.seq_id(),
        }
    }

    /// True if this event is `SYNC_CRITICAL` (`KillLatch`, `Fill`, or `OrderAckReject`)
    /// requiring synchronous `fdatasync` and immediate WAL `state_hash_checkpoint`.
    #[inline]
    #[must_use]
    pub const fn is_sync_critical(&self) -> bool {
        matches!(
            self,
            Self::KillLatch { .. } | Self::Fill { .. } | Self::OrderAckReject { .. }
        )
    }

    /// True if WAL framing mandates a 32-byte `state_hash_checkpoint` footer on this event.
    #[inline]
    #[must_use]
    pub const fn mandates_wal_state_hash(&self) -> bool {
        matches!(self, Self::KillLatch { .. } | Self::Fill { .. })
            || self.seq_id().is_multiple_of(10_000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_sort_key_orders_by_ts_then_priority_0_to_7_then_seq_id() {
        let kill = KernelEvent::KillLatch {
            ts_ns: 1_000,
            seq_id: 99,
            mode: KillMode::FlattenAll,
            latch_epoch: 1,
        };
        let fill = KernelEvent::Fill {
            ts_ns: 1_000,
            seq_id: 50,
            strategy_slot: 1,
            broker_id: BrokerId::Dhan,
            instrument_key: InstrumentKey(7),
            side: Side::Buy,
            qty: 75,
            fill_price: Price(1_000_000),
            intent: OrderIntent::Opening,
            charges_paise: Paise(500),
        };
        let tick = KernelEvent::TickL5 {
            ts_ns: 1_000,
            seq_id: 1,
            segment: Segment::Opt,
            tick: Box::new(TickL5::default()),
        };
        let bar = KernelEvent::BarClose {
            ts_ns: 1_000,
            seq_id: 0,
            instrument_key: InstrumentKey(7),
            close_price: Price(1_000_000),
            volume: 100,
        };

        assert_eq!(kill.priority(), 0);
        assert_eq!(fill.priority(), 1);
        assert_eq!(tick.priority(), 6);
        assert_eq!(bar.priority(), 7);

        let mut keys = [
            bar.sort_key(),
            tick.sort_key(),
            fill.sort_key(),
            kill.sort_key(),
        ];
        keys.sort();
        assert_eq!(
            keys.map(|k| k.priority),
            [0, 1, 6, 7],
            "same-timestamp events must strictly sort by priority 0..=7"
        );
    }
}
