//! Scriptable Deterministic Fault Actions for C20 Loopback Chaos Drills (`tf-p2-f8-t2`).

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// Deterministic fault injection action executed by [`crate::mock_broker::LoopbackMockBroker`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FaultAction {
    /// Return a specific HTTP status code (e.g. `500`, `504`, `401`, `429`).
    HttpStatus {
        /// HTTP status code.
        status: u16,
        /// Machine-readable error code/body.
        code: String,
    },
    /// Delay response deterministically by `delay_ms` milliseconds.
    DelayMs(u64),
    /// Accept the order into the mock exchange order book, then return `504` / drop TCP.
    DropTcpAfterAccept,
    /// Reject any uncollared `MARKET` order with `ERR_ILLIQUID_MARKET_BLOCKED`.
    RejectMarketOrder,
    /// Fill `filled_qty` partially and reject the remainder.
    PartialFillThenReject {
        /// Partial fill quantity before rejection.
        filled_qty: u32,
        /// Rejection reason for remainder.
        reason: String,
    },
    /// Drop WebSocket connection immediately.
    DisconnectImmediate,
    /// Stall WebSocket frame delivery silently for `stall_ms` milliseconds.
    SilentStallMs(u64),
    /// Emit duplicated and out-of-order fill frames.
    DuplicateAndShuffleFills {
        /// Duplication factor (`>= 2`).
        duplicates: u8,
        /// Reverse fill order so final fill arrives first.
        reverse_order: bool,
    },
    /// Inject a sharp flash-crash price gap (`gap_bps`, negative = downward crash) and wipe bids.
    InjectFlashGap {
        /// Price gap in basis points (e.g. `-500` = `-5.00%`).
        gap_bps: i32,
        /// Wipe all 5 bid levels to zero depth.
        wipe_l5_bids: bool,
    },
}

/// Ordered FIFO fault queue applied deterministically to mock broker requests.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FaultScript {
    /// Remaining queued faults popped one per inbound request.
    pub actions: VecDeque<FaultAction>,
}

impl FaultScript {
    /// Create a script from an ordered list of fault actions.
    #[must_use]
    pub fn from_actions(actions: impl IntoIterator<Item = FaultAction>) -> Self {
        Self {
            actions: actions.into_iter().collect(),
        }
    }

    /// Pop the next scheduled fault action, if any.
    pub fn pop_next(&mut self) -> Option<FaultAction> {
        self.actions.pop_front()
    }

    /// Remaining queued fault count.
    #[must_use]
    pub fn len(&self) -> usize {
        self.actions.len()
    }

    /// Returns `true` when all scripted faults have been consumed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fault_script_pops_all_nine_variants_in_deterministic_fifo_order() {
        let mut script = FaultScript::from_actions([
            FaultAction::HttpStatus {
                status: 500,
                code: "ERR_BROKER_500".to_string(),
            },
            FaultAction::DelayMs(100),
            FaultAction::DropTcpAfterAccept,
            FaultAction::RejectMarketOrder,
            FaultAction::PartialFillThenReject {
                filled_qty: 50,
                reason: "PARTIAL".to_string(),
            },
            FaultAction::DisconnectImmediate,
            FaultAction::SilentStallMs(500),
            FaultAction::DuplicateAndShuffleFills {
                duplicates: 5,
                reverse_order: true,
            },
            FaultAction::InjectFlashGap {
                gap_bps: -500,
                wipe_l5_bids: true,
            },
        ]);
        assert_eq!(script.len(), 9);
        assert!(matches!(
            script.pop_next(),
            Some(FaultAction::HttpStatus { status: 500, .. })
        ));
        assert_eq!(script.pop_next(), Some(FaultAction::DelayMs(100)));
        assert_eq!(script.pop_next(), Some(FaultAction::DropTcpAfterAccept));
        assert_eq!(script.len(), 6);
    }
}
