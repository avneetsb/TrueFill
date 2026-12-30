#![forbid(unsafe_code)]
//! TrueFill C02 pure deterministic OMS: 11-state forward-only FSM, bijective 18-char `broker_tag`
//! codec, smart basket execution primitives, `RFC-C02-02` STP Cancel-Before-Net virtual netting,
//! HMAC webhook verification schemas, and `>= 1.5M ticks/s` self-calibrating L5 simulator.

/// Per-broker underlying lock & Top-20 ranked candidate idea cap (`tf-p2-f7-t3`).
pub mod broker_lock;
/// Forward-only 11-state OMS FSM (`tf-p2-f1-t2`).
pub mod fsm;
/// Bijective 22-char `client_order_id` <-> 18-char `broker_tag` codec (`tf-p2-f1-t2`).
pub mod id;
/// Smart order, freeze-qty split, option ATM, hedge-first basket, and OCO synthetics (`tf-p2-f1-t3`).
pub mod primitives;
/// Zero-allocation L5 matching simulator & bounded Huber calibrator (`tf-p2-f1-t6`).
pub mod simulator;
/// `RFC-C02-02` Cancel-Before-Net STP internal netting protocol (`tf-p2-f1-t4`).
pub mod stp;
/// Pure HMAC-SHA256 webhook verification & Action Center approval schemas (`tf-p2-f1-t5`).
pub mod webhook_schema;

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-oms"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-oms");
    }
}
