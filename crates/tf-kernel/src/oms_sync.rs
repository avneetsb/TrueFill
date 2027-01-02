//! Position manager/Kernel Causal Fill Commit -> `RACE-22` Disaster SL-L Sync Bridge (`tf-p2-f12-t3`,
//! `ARCH-01` pure deterministic).
//!
//! Guarantees strict causal ordering: every `PARTIAL_FILL` or `PARTIAL_CLOSE` commits into
//! the kernel's net open position ledger FIRST (advancing monotonic `position_seq`), and ONLY
//! THEN feeds [`SlResizeCoordinator`] so exchange-resident Disaster SL-L qty always converges
//! strictly to `abs(net_open_qty)` and cancels immediately at `net_open_qty == 0`.

use std::collections::BTreeMap;

use tf_core::{BrokerId, InstrumentKey};
use tf_oms::disaster_sl_resize::{PositionResizeEvent, SlResizeCoordinator, SlSyncCommand};
use tf_oms::fsm::Side;

/// Causal position + Disaster SL-L synchronization engine inside kernel.
#[derive(Clone, Debug, Default)]
pub struct KernelOmsSync {
    positions: BTreeMap<(u8, InstrumentKey), (i32, u64)>,
    /// Underlying `RACE-22` Disaster SL-L resize coordinator.
    pub sl_resize: SlResizeCoordinator,
}

impl KernelOmsSync {
    /// Commit a partial or full fill into net position ledger FIRST, increment monotonic
    /// `position_seq`, and feed `RACE-22` `SlResizeCoordinator`.
    pub fn apply_fill_then_sync_sl(
        &mut self,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
        side: Side,
        fill_qty: u32,
        now_ns: i64,
    ) -> (i32, u64, Option<SlSyncCommand>) {
        let key = (broker_id as u8, instrument_key);
        let entry = self.positions.entry(key).or_insert((0, 0));
        let signed_delta = match side {
            Side::Buy => i32::try_from(fill_qty).unwrap_or(i32::MAX),
            Side::Sell => -i32::try_from(fill_qty).unwrap_or(i32::MAX),
        };
        // Step 1: Commit fill into /kernel position state FIRST.
        entry.0 = entry.0.saturating_add(signed_delta);
        entry.1 = entry.1.saturating_add(1);
        let (net_open_qty, position_seq) = *entry;

        // Step 2: Feed causal position_seq into RACE-22 Disaster SL-L coordinator.
        let immediate_cmd = self.sl_resize.on_position_updated(PositionResizeEvent {
            broker_id,
            instrument_key,
            position_seq,
            net_open_qty,
            ts_ns: now_ns,
        });
        (net_open_qty, position_seq, immediate_cmd)
    }

    /// Flush debounced (`<= 100 ms`) SL-L resize MODIFY commands at `now_ns`.
    pub fn flush_due_sl_resizes(&mut self, now_ns: i64) -> Vec<SlSyncCommand> {
        self.sl_resize.flush_due_resizes(now_ns)
    }

    /// Reconcile a broker MODIFY/CANCEL ack against monotonic `position_seq`.
    pub fn on_sl_broker_ack(
        &mut self,
        broker_id: BrokerId,
        instrument_key: InstrumentKey,
        ack_position_seq: u64,
        confirmed_qty: u32,
    ) -> Option<SlSyncCommand> {
        self.sl_resize.on_broker_resize_ack(
            broker_id,
            instrument_key,
            ack_position_seq,
            confirmed_qty,
        )
    }

    /// Current committed `(net_open_qty, position_seq)` for `(broker_id, instrument_key)`.
    #[must_use]
    pub fn position(&self, broker_id: BrokerId, instrument_key: InstrumentKey) -> (i32, u64) {
        self.positions
            .get(&(broker_id as u8, instrument_key))
            .copied()
            .unwrap_or((0, 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commits_position_before_sl_resize_coalesces_burst_and_cancels_immediately_at_flat() {
        let mut sync = KernelOmsSync::default();
        let inst = InstrumentKey(808);

        // Two partial buy fills (75 + 75 = 150) within 30 ms.
        let (q1, s1, c1) =
            sync.apply_fill_then_sync_sl(BrokerId::Dhan, inst, Side::Buy, 75, 1_000_000_000);
        assert_eq!((q1, s1, c1), (75, 1, None));
        let (q2, s2, c2) =
            sync.apply_fill_then_sync_sl(BrokerId::Dhan, inst, Side::Buy, 75, 1_030_000_000);
        assert_eq!((q2, s2, c2), (150, 2, None));
        assert_eq!(sync.position(BrokerId::Dhan, inst), (150, 2));

        // Coalesced MODIFY after 100 ms matches exact abs(net_open_qty) == 150 at seq 2.
        let cmds = sync.flush_due_sl_resizes(1_100_000_000);
        assert_eq!(
            cmds,
            vec![SlSyncCommand::ModifySlQty {
                broker_id: BrokerId::Dhan,
                instrument_key: inst,
                desired_sl_qty: 150,
                position_seq: 2,
            }]
        );

        // Scale-out Sell 150 -> net_open_qty == 0 -> immediate CancelSlImmediate at seq 3!
        let (q3, s3, c3) =
            sync.apply_fill_then_sync_sl(BrokerId::Dhan, inst, Side::Sell, 150, 1_120_000_000);
        assert_eq!(q3, 0);
        assert_eq!(s3, 3);
        assert_eq!(
            c3,
            Some(SlSyncCommand::CancelSlImmediate {
                broker_id: BrokerId::Dhan,
                instrument_key: inst,
                position_seq: 3,
            })
        );

        // Stale broker ack from seq 2 confirming qty=150 triggers corrective cancel at seq 3!
        assert_eq!(
            sync.on_sl_broker_ack(BrokerId::Dhan, inst, 2, 150),
            Some(SlSyncCommand::CancelSlImmediate {
                broker_id: BrokerId::Dhan,
                instrument_key: inst,
                position_seq: 3,
            })
        );
    }
}
