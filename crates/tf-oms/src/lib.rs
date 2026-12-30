#![forbid(unsafe_code)]
//! TrueFill C02 pure deterministic OMS: 11-state forward-only FSM, bijective 18-char `broker_tag`
//! codec, smart basket execution primitives, `RFC-C02-02` STP Cancel-Before-Net virtual netting,
//! HMAC webhook verification schemas, and `>= 1.5M ticks/s` self-calibrating L5 simulator.

/// Per-broker underlying lock & Top-20 ranked candidate idea cap (`tf-p2-f7-t3`).
pub mod broker_lock;
/// Deterministic 3-step partial-fill chase ladder (`tf-p2-f12-t4`).
pub mod chase_ladder;
/// Exchange-resident Disaster SL-L mirror & `RACE-21` double-exit guard (`tf-p2-f12-t2`).
pub mod disaster_sl;
/// `RACE-22` causal partial-fill resize -> Disaster SL-L synchronizer (`tf-p2-f12-t3`).
pub mod disaster_sl_resize;
/// Forward-only 11-state OMS FSM (`tf-p2-f1-t2`).
pub mod fsm;
/// Bijective 22-char `client_order_id` <-> 18-char `broker_tag` codec (`tf-p2-f1-t2`).
pub mod id;
/// Compile-time intraday `MIS`-only automated execution typestate (`tf-p2-f13-t3`, `ARCH-14`).
pub mod mis_typestate;
/// Mandatory SEBI Market Price Protection (`MPP`) collared limit calculator (`tf-p2-f12-t1`).
pub mod mpp_collar;
/// SEBI `OTR 35:1` hard brake & exchange options `±40% / ±₹20` exemption tracker (`tf-p2-f12-t5`).
pub mod otr_brake;
/// Smart order, freeze-qty split, option ATM, hedge-first basket, and OCO synthetics (`tf-p2-f1-t3`).
pub mod primitives;
/// Unified deterministic `<10/s`, 80% 3-strike & `OTR 35:1` pre-dispatch hook (`tf-p2-f13-t7`).
pub mod rate_limit_hook;
/// Loop 1 weekly Sim-to-Paper-to-Live auto-calibrator (`<= 15%/wk`, `>= 30` live fills, `tf-p3-f9-t4`).
pub mod sim_autocal;
/// Zero-allocation L5 matching simulator & bounded Huber calibrator (`tf-p2-f1-t6`).
pub mod simulator;
/// Realized slippage circuit breaker (`2.5x` median / 3 rejects) & scrubbed incident log (`tf-p2-f12-t7`).
pub mod slippage_breaker;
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
