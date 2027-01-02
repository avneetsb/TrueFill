//! Kernel deterministic `KernelCommand` outputs emitted by `step()` onto outbound SPSC rings
//! (`tf-p2-f4-t2`).

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentKey, OrderIntent, Paise, Price};
use tf_oms::fsm::Side;
use uuid::Uuid;

/// Outbound command emitted purely by [`crate::pipeline::step`] (zero I/O inside `tf-kernel`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KernelCommand {
    /// Dispatch a collared marketable limit order (intraday MIS) via `outbound_exec`.
    SubmitOrder {
        /// Owning strategy slot.
        strategy_slot: u8,
        /// Target segment-locked broker.
        broker_id: BrokerId,
        /// Target instrument key.
        instrument_key: InstrumentKey,
        /// Order side.
        side: Side,
        /// Order quantity (`> 0`).
        qty: u32,
        /// Collared limit price (`1e-4` INR).
        limit_price: Price,
        /// Risk classification (`Opening`, `ScaleIn`, `RiskReducing`, `EmergencyFlatten`).
        intent: OrderIntent,
    },
    /// Modify a working order price or quantity (e.g. Disaster SL-L resize or chase ladder step).
    ModifyOrder {
        /// Target broker ID.
        broker_id: BrokerId,
        /// Client order tag.
        client_order_tag: String,
        /// New quantity.
        new_qty: u32,
        /// New limit price.
        new_limit_price: Price,
    },
    /// Cancel an active working order.
    CancelOrder {
        /// Target broker ID.
        broker_id: BrokerId,
        /// Client order tag.
        client_order_tag: String,
    },
    /// Emergency flatten command targeting a scope (`"global:all"`, `"broker:1"`, etc.).
    FlattenScope {
        /// Scope key.
        scope_key: String,
        /// Trigger reason.
        reason: String,
    },
    /// Request remote ML inference (bounded at `5_000 µs` by outer shell).
    RequestMlInference {
        /// Deterministic correlation UUID derived from PRNG / sequence.
        request_id: Uuid,
        /// Strategy slot.
        strategy_slot: u8,
        /// Target instrument key.
        instrument_key: InstrumentKey,
    },
    /// Persist periodic or critical checkpoint to `outbound_persist`.
    PersistWalCheckpoint {
        /// Processed sequence ID.
        seq_id: u64,
        /// Full canonical BLAKE3 state hash.
        full_state_hash: [u8; 32],
        /// Rolling BLAKE3 state hash.
        rolling_state_hash: [u8; 32],
    },
    /// Append decision ledger audit record (`outbound_persist`).
    PersistDecisionLedger {
        /// Sequence ID at decision time.
        seq_id: u64,
        /// Target instrument key.
        instrument_key: InstrumentKey,
        /// Decision outcome code (`"ALLOW"`, `"BLOCK_KILL_SWITCH"`, `"BLOCK_POLICY"`, `"BLOCK_RMS"`, `"BLOCK_GOVERNANCE"`).
        verdict: String,
        /// Optional estimated notional in exact paise.
        notional_paise: Paise,
    },
    /// Emit structured alert (`P0`..`P3`) via `outbound_persist`.
    EmitAlert {
        /// Severity label (`"P0"`, `"P1"`, `"P2"`, `"P3"`).
        severity: String,
        /// Stable machine event code.
        code: String,
        /// Scrubbed summary detail.
        detail: String,
    },
}
