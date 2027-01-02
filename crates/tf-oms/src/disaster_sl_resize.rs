//! `RACE-22` Causal Partial-Fill Resize -> `Disaster SL-L` Synchronizer (`tf-p2-f12-t3`,
//! `ARCH-01` pure deterministic).
//!
//! Enforces strict causal ordering per `(broker_id, instrument_key)` via monotonic
//! `position_seq`:
//! 1. Position manager/kernel commits the fill into net position FIRST, yielding `position_seq`.
//! 2. `desired_sl_qty = abs(net_open_qty)`.
//! 3. Rapid consecutive partial fills within `<= 100 ms` coalesce into a single `MODIFY`
//!    (`state = ModifyPending`), EXCEPT when `net_open_qty == 0` which triggers an
//!    IMMEDIATE zero-debounce cancel of any active Disaster SL-L.
//! 4. Stale out-of-order broker modify acks carrying `ack_position_seq < latest_position_seq`
//!    are rejected so they can NEVER revert the SL-L back to an oversized/undersized quantity.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentKey};

/// Safe debounce coalesce window for consecutive partial fills (`100 ms = 100_000_000 ns`).
pub const SL_RESIZE_COALESCE_WINDOW_NS: i64 = 100_000_000;

/// Causal position update emitted strictly AFTER position manager/kernel commits a fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PositionResizeEvent {
    /// Owning broker.
    pub broker_id: BrokerId,
    /// Canonical instrument key.
    pub instrument_key: InstrumentKey,
    /// Strictly monotonic per-instrument sequence number assigned by position manager/kernel ledger.
    pub position_seq: u64,
    /// Signed open net position quantity after fill commit.
    pub net_open_qty: i32,
    /// Deterministic event timestamp (UTC ns).
    pub ts_ns: i64,
}

/// Outbound Disaster SL-L resize/cancel instruction produced by [`SlResizeCoordinator`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlSyncCommand {
    /// Modify live exchange Disaster SL-L quantity to strictly match `abs(net_open_qty)`.
    ModifySlQty {
        /// Owning broker.
        broker_id: BrokerId,
        /// Target instrument key.
        instrument_key: InstrumentKey,
        /// Exact desired SL-L quantity (`> 0`).
        desired_sl_qty: u32,
        /// Causal `position_seq` tagged onto this MODIFY request.
        position_seq: u64,
    },
    /// Immediately cancel active Disaster SL-L because `net_open_qty == 0`.
    CancelSlImmediate {
        /// Owning broker.
        broker_id: BrokerId,
        /// Target instrument key.
        instrument_key: InstrumentKey,
        /// Causal `position_seq` at flat closure.
        position_seq: u64,
    },
}

/// Per-instrument causal sync tracker (`RACE-22`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstrumentSlResizeState {
    /// Highest `position_seq` committed by position manager/kernel.
    pub latest_position_seq: u64,
    /// Latest exact `abs(net_open_qty)` target.
    pub desired_sl_qty: u32,
    /// Last broker-confirmed exchange SL-L quantity.
    pub confirmed_sl_qty: u32,
    /// Highest `position_seq` confirmed by broker MODIFY/CANCEL ack.
    pub confirmed_position_seq: u64,
    /// Timestamp (UTC ns) when the current un-flushed resize debounce started, if pending.
    pub pending_since_ns: Option<i64>,
    /// True while a MODIFY matching `inflight_seq` is outstanding at the broker.
    pub inflight_modify_seq: Option<u64>,
}

/// Pure deterministic `RACE-22` coordinator serializing partial-fill resizes per
/// `(broker_id, instrument_key)`.
#[derive(Clone, Debug, Default)]
pub struct SlResizeCoordinator {
    entries: BTreeMap<(u8, InstrumentKey), InstrumentSlResizeState>,
}

impl SlResizeCoordinator {
    /// Record an initial armed SL-L quantity at `position_seq`.
    pub fn seed_confirmed_sl(
        &mut self,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
        position_seq: u64,
        sl_qty: u32,
    ) {
        self.entries.insert(
            (broker_id as u8, instrument_key),
            InstrumentSlResizeState {
                latest_position_seq: position_seq,
                desired_sl_qty: sl_qty,
                confirmed_sl_qty: sl_qty,
                confirmed_position_seq: position_seq,
                pending_since_ns: None,
                inflight_modify_seq: None,
            },
        );
    }

    /// Consume a position manager/kernel post-fill [`PositionResizeEvent`].
    ///
    /// - Drops stale events where `position_seq <= latest_position_seq`.
    /// - Immediately emits [`SlSyncCommand::CancelSlImmediate`] when `net_open_qty == 0`
    ///   (zero debounce so excess SL-L can never linger after position close!).
    /// - Otherwise marks a debounced resize (`<= 100 ms`) to coalesce bursts of partial fills.
    pub fn on_position_updated(&mut self, ev: PositionResizeEvent) -> Option<SlSyncCommand> {
        let key = (ev.broker_id as u8, ev.instrument_key);
        let desired = ev.net_open_qty.unsigned_abs();
        let entry = self.entries.entry(key).or_insert(InstrumentSlResizeState {
            latest_position_seq: 0,
            desired_sl_qty: 0,
            confirmed_sl_qty: 0,
            confirmed_position_seq: 0,
            pending_since_ns: None,
            inflight_modify_seq: None,
        });

        // Strict causal monotonicity: drop out-of-order older position_seq!
        if ev.position_seq <= entry.latest_position_seq {
            return None;
        }

        entry.latest_position_seq = ev.position_seq;
        entry.desired_sl_qty = desired;

        if desired == 0 {
            entry.pending_since_ns = None;
            entry.inflight_modify_seq = Some(ev.position_seq);
            return Some(SlSyncCommand::CancelSlImmediate {
                broker_id: ev.broker_id,
                instrument_key: ev.instrument_key,
                position_seq: ev.position_seq,
            });
        }

        if entry.pending_since_ns.is_none() {
            entry.pending_since_ns = Some(ev.ts_ns);
        }
        None
    }

    /// Flush all debounced resizes whose `<= 100 ms` coalesce window has elapsed at `now_ns`.
    pub fn flush_due_resizes(&mut self, now_ns: i64) -> Vec<SlSyncCommand> {
        let mut cmds = Vec::new();
        for (&(broker_u8, inst_key), entry) in &mut self.entries {
            let Some(since_ns) = entry.pending_since_ns else {
                continue;
            };
            if now_ns.saturating_sub(since_ns) < SL_RESIZE_COALESCE_WINDOW_NS {
                continue;
            }
            let Ok(broker_id) = BrokerId::try_from(broker_u8) else {
                continue;
            };
            entry.pending_since_ns = None;
            if entry.desired_sl_qty == 0 {
                entry.inflight_modify_seq = Some(entry.latest_position_seq);
                cmds.push(SlSyncCommand::CancelSlImmediate {
                    broker_id,
                    instrument_key: inst_key,
                    position_seq: entry.latest_position_seq,
                });
            } else if entry.desired_sl_qty != entry.confirmed_sl_qty
                || entry.latest_position_seq > entry.confirmed_position_seq
            {
                entry.inflight_modify_seq = Some(entry.latest_position_seq);
                cmds.push(SlSyncCommand::ModifySlQty {
                    broker_id,
                    instrument_key: inst_key,
                    desired_sl_qty: entry.desired_sl_qty,
                    position_seq: entry.latest_position_seq,
                });
            }
        }
        cmds
    }

    /// Reconcile an out-of-order or current broker MODIFY/CANCEL ack against `position_seq`.
    ///
    /// If `ack_position_seq < latest_position_seq`, the stale ack CANNOT revert `desired_sl_qty`
    /// and immediately triggers a corrective command matching `latest_position_seq`!
    pub fn on_broker_resize_ack(
        &mut self,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
        ack_position_seq: u64,
        confirmed_qty: u32,
    ) -> Option<SlSyncCommand> {
        let entry = self.entries.get_mut(&(broker_id as u8, instrument_key))?;
        if ack_position_seq > entry.confirmed_position_seq {
            entry.confirmed_position_seq = ack_position_seq;
            entry.confirmed_sl_qty = confirmed_qty;
        }
        if entry.inflight_modify_seq == Some(ack_position_seq) {
            entry.inflight_modify_seq = None;
        }

        // If newer position_seq already arrived while older MODIFY was in flight, reconcile NOW!
        if entry.latest_position_seq > ack_position_seq
            && entry.confirmed_sl_qty != entry.desired_sl_qty
        {
            entry.pending_since_ns = None;
            entry.inflight_modify_seq = Some(entry.latest_position_seq);
            if entry.desired_sl_qty == 0 {
                return Some(SlSyncCommand::CancelSlImmediate {
                    broker_id,
                    instrument_key,
                    position_seq: entry.latest_position_seq,
                });
            }
            return Some(SlSyncCommand::ModifySlQty {
                broker_id,
                instrument_key,
                desired_sl_qty: entry.desired_sl_qty,
                position_seq: entry.latest_position_seq,
            });
        }
        None
    }

    /// Inspect current per-instrument sync state.
    #[must_use]
    pub fn state(
        &self,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
    ) -> Option<&InstrumentSlResizeState> {
        self.entries.get(&(broker_id as u8, instrument_key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coalesces_partial_fills_within_100ms_rejects_stale_acks_and_cancels_at_zero() {
        let mut coord = SlResizeCoordinator::default();
        let inst = InstrumentKey(101);
        coord.seed_confirmed_sl(BrokerId::Dhan, inst, 1, 75);

        // Two rapid partial fills within 40 ms -> coalesced into ONE MODIFY for qty = 225!
        assert_eq!(
            coord.on_position_updated(PositionResizeEvent {
                broker_id: BrokerId::Dhan,
                instrument_key: inst,
                position_seq: 2,
                net_open_qty: 150,
                ts_ns: 1_000_000_000,
            }),
            None
        );
        assert_eq!(
            coord.on_position_updated(PositionResizeEvent {
                broker_id: BrokerId::Dhan,
                instrument_key: inst,
                position_seq: 3,
                net_open_qty: 225,
                ts_ns: 1_040_000_000,
            }),
            None
        );
        // Before 100 ms elapsed -> still coalescing.
        assert!(coord.flush_due_resizes(1_090_000_000).is_empty());

        // At +100 ms -> single coalesced MODIFY for desired_sl_qty = 225 at seq = 3!
        let cmds = coord.flush_due_resizes(1_100_000_000);
        assert_eq!(
            cmds,
            vec![SlSyncCommand::ModifySlQty {
                broker_id: BrokerId::Dhan,
                instrument_key: inst,
                desired_sl_qty: 225,
                position_seq: 3,
            }]
        );

        // Out-of-order stale position event (seq=2) is dropped!
        assert_eq!(
            coord.on_position_updated(PositionResizeEvent {
                broker_id: BrokerId::Dhan,
                instrument_key: inst,
                position_seq: 2,
                net_open_qty: 150,
                ts_ns: 1_110_000_000,
            }),
            None
        );
        assert_eq!(
            coord
                .state(BrokerId::Dhan, inst)
                .expect("st")
                .desired_sl_qty,
            225
        );

        // Stale broker MODIFY ack from seq=2 (qty=150) while latest is seq=3 (qty=225)
        // triggers corrective MODIFY for qty=225!
        let corrective = coord.on_broker_resize_ack(BrokerId::Dhan, inst, 2, 150);
        assert_eq!(
            corrective,
            Some(SlSyncCommand::ModifySlQty {
                broker_id: BrokerId::Dhan,
                instrument_key: inst,
                desired_sl_qty: 225,
                position_seq: 3,
            })
        );

        // Full exit to net_open_qty == 0 triggers IMMEDIATE cancel with ZERO debounce!
        let cancel = coord.on_position_updated(PositionResizeEvent {
            broker_id: BrokerId::Dhan,
            instrument_key: inst,
            position_seq: 4,
            net_open_qty: 0,
            ts_ns: 1_200_000_000,
        });
        assert_eq!(
            cancel,
            Some(SlSyncCommand::CancelSlImmediate {
                broker_id: BrokerId::Dhan,
                instrument_key: inst,
                position_seq: 4,
            })
        );
    }
}
