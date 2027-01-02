//! ML runtime non-widening safety clamp and kernel `5_000 µs` ML timeout/response bridge
//! (`tf-p4-f1-t5`, `#![forbid(unsafe_code)]`, `ARCH-01` pure deterministic).

use serde::{Deserialize, Serialize};
use tf_core::Price;

use crate::calibration::{ExecStyle, MlDecision, Side};

/// Hard kernel synchronous ML inference latency budget (`5_000 µs`).
pub const ML_INFERENCE_TIMEOUT_US: u64 = 5_000;

/// Base strategy signal envelope passed into [`apply_safety_clamp`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaseSignalEnvelope {
    /// Locked trade direction (ML may NEVER flip this).
    pub side: Side,
    /// Reference entry price (`1e-4`).
    pub entry_price: Price,
    /// Base strategy discovery hard stop-loss (`1e-4`).
    pub base_sl_1e4: Price,
    /// Base strategy discovery take-profit (`1e-4`).
    pub base_tp_1e4: Price,
}

/// Safe clamped execution decision emitted back to kernel.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClampedMlDecision {
    /// Preserved trade direction (strictly identical to `BaseSignalEnvelope::side`).
    pub side: Side,
    /// Safe sizing multiplier strictly in `[0.0, min(1.0, rms_policy_max_mult)]`.
    pub size_final: f64,
    /// Non-widening stop-loss (`>= base_sl` for `Buy`, `<= base_sl` for `Sell`).
    pub sl_final_1e4: Price,
    /// Safe take-profit strictly on the profitable side of `entry_price`.
    pub tp_final_1e4: Price,
    /// Chosen execution style.
    pub exec_style: ExecStyle,
    /// True when ML fell back cleanly to base strategy discovery rules (timeout / degraded / veto).
    pub fell_back_to_base: bool,
}

/// Kernel binary `TFWL` WAL outcome record for an ML evaluation call.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum KernelMlWalEvent {
    /// Synchronous ML decision returned within `5_000 µs` and safety-clamped.
    MlResponse {
        /// Elapsed inference latency in microseconds (`<= 5_000`).
        latency_us: u64,
        /// Clamped decision applied by kernel.
        decision: ClampedMlDecision,
    },
    /// Inference exceeded `5_000 µs` (or engine degraded); kernel reverted to clean strategy discovery base rules.
    MlTimeout {
        /// Observed latency in microseconds (`> 5_000`).
        elapsed_us: u64,
        /// Clean base strategy discovery fallback decision (`size_final = min(1.0, rms_policy_max_mult)`).
        fallback: ClampedMlDecision,
    },
}

/// Apply unconditional ML runtime safety clamps:
/// 1. Direction lock: `side` is ALWAYS `base.side` (never flipped).
/// 2. Sizing cap: `size_final = clamp(size_multiplier, 0.0, min(1.0, rms_policy_max_mult))`.
/// 3. Non-widening SL: `max(base.base_sl_1e4, proposed)` for `Side::Buy`, `min(...)` for `Side::Sell`,
///    further bounded so SL never crosses `entry_price` in the wrong direction unless `base_sl` did.
#[must_use]
pub fn apply_safety_clamp(
    base: BaseSignalEnvelope,
    ml: &MlDecision,
    rms_policy_max_mult: f64,
) -> ClampedMlDecision {
    let cap = if rms_policy_max_mult.is_finite() {
        rms_policy_max_mult.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let size_final = if ml.size_multiplier.is_finite() {
        ml.size_multiplier.clamp(0.0, cap)
    } else {
        0.0
    };

    let sl_final_1e4 = match base.side {
        Side::Buy => {
            // For a long trade, a higher SL price is tighter; ML may NEVER lower SL below base_sl.
            let tightened = base.base_sl_1e4.0.max(ml.proposed_sl_1e4.0);
            let upper_bound = base.entry_price.0.saturating_sub(1).max(base.base_sl_1e4.0);
            Price(tightened.min(upper_bound))
        }
        Side::Sell => {
            // For a short trade, a lower SL price is tighter; ML may NEVER raise SL above base_sl.
            let tightened = base.base_sl_1e4.0.min(ml.proposed_sl_1e4.0);
            let lower_bound = base.entry_price.0.saturating_add(1).min(base.base_sl_1e4.0);
            Price(tightened.max(lower_bound))
        }
    };

    let tp_final_1e4 = match base.side {
        Side::Buy => {
            if ml.proposed_tp_1e4.0 > base.entry_price.0 {
                ml.proposed_tp_1e4
            } else {
                base.base_tp_1e4
            }
        }
        Side::Sell => {
            if ml.proposed_tp_1e4.0 < base.entry_price.0 && ml.proposed_tp_1e4.0 > 0 {
                ml.proposed_tp_1e4
            } else {
                base.base_tp_1e4
            }
        }
    };

    ClampedMlDecision {
        side: base.side,
        size_final,
        sl_final_1e4,
        tp_final_1e4,
        exec_style: ml.exec_style,
        fell_back_to_base: false,
    }
}

/// Clean base strategy discovery fallback decision when ML times out (`> 5_000 µs`) or enters `FallbackDegraded`.
#[must_use]
pub fn base_discovery_fallback(
    base: BaseSignalEnvelope,
    rms_policy_max_mult: f64,
) -> ClampedMlDecision {
    let cap = if rms_policy_max_mult.is_finite() {
        rms_policy_max_mult.clamp(0.0, 1.0)
    } else {
        0.0
    };
    ClampedMlDecision {
        side: base.side,
        size_final: cap,
        sl_final_1e4: base.base_sl_1e4,
        tp_final_1e4: base.base_tp_1e4,
        exec_style: ExecStyle::StepInLimit,
        fell_back_to_base: true,
    }
}

/// Resolve a kernel ML call against the hard `5_000 µs` SLA producing a WAL-ready event.
#[must_use]
pub fn resolve_kernel_ml_call(
    base: BaseSignalEnvelope,
    response: Option<&MlDecision>,
    elapsed_us: u64,
    rms_policy_max_mult: f64,
) -> KernelMlWalEvent {
    if elapsed_us > ML_INFERENCE_TIMEOUT_US {
        return KernelMlWalEvent::MlTimeout {
            elapsed_us,
            fallback: base_discovery_fallback(base, rms_policy_max_mult),
        };
    }
    match response {
        Some(ml) => KernelMlWalEvent::MlResponse {
            latency_us: elapsed_us,
            decision: apply_safety_clamp(base, ml, rms_policy_max_mult),
        },
        None => KernelMlWalEvent::MlTimeout {
            elapsed_us,
            fallback: base_discovery_fallback(base, rms_policy_max_mult),
        },
    }
}
