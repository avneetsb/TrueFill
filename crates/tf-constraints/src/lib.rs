#![forbid(unsafe_code)]
//! TrueFill User-Defined Constraints & Policy Engine (`ARCH-01` pure deterministic crate).
//!
//! Enforces the operator's 5-domain Trading Constitution (`PolicySet`) with:
//! - 4-layer `Strictest-Wins` compilation (`P_RMS ∩ P_Global ∩ P_Broker ∩ P_Strategy`)
//! - Flat zero-allocation `< 5 µs` `EffectivePolicyTable` evaluation
//! - `OrderIntent::{RiskReducing, EmergencyFlatten}` exemptions with Position Flip Guard
//! - Deterministic field-by-field Anti-Tilt `is_loosening` comparator
//! - Decoupled `DecisionRecordSource` historical dry-run simulator.

/// Anti-Tilt `is_loosening(old, new)` deterministic comparator.
pub mod anti_tilt;
/// Hard zero-CAS (Call Auction / Closing Auction Session) window gate (`tf-p2-f13-t5`).
pub mod cas_gate;
/// Pure historical decision ledger dry-run simulator producing `PolicyDryRunReport`.
pub mod dry_run;
/// Zero-allocation `< 5 µs` `evaluate_order_intent()` hot-path gate.
pub mod evaluator;
/// 4-layer `Strictest-Wins` compiler producing flat `EffectivePolicyTable`.
pub mod intersect;
/// Crash-safe intraday counters, rolling `3,600 s` ring buffer, and cool-off FSM.
pub mod runtime_state;
/// Five-domain `PolicySet` v1 schema and canonical BLAKE3 `policy_hash`.
pub mod schema;
/// Top-20 decreasing-conviction margin allocator guarded against `RACE-26` (`tf-p2-f13-t6`).
pub mod top20_allocator;
/// Cross-field bounds validator and shadowed-override detector.
pub mod validate;

pub use anti_tilt::{LooseningReport, LooseningViolation, is_loosening};
pub use dry_run::{
    DecisionRecordSource, EmptyDecisionRecordSource, HistoricalDecisionRow,
    ImpactedDecisionSummary, InMemoryDecisionRecordSource, PolicyDryRunReport, run_policy_dry_run,
};
pub use evaluator::{
    BlockReason, ClampReason, ConstraintDecision, OrderEvalCtx, evaluate_order_intent,
};
pub use intersect::{
    EffectivePolicyTable, EffectiveRule, RmsBaselinePolicy, intersect_rules, intersect_time_windows,
};
pub use runtime_state::{PolicyLockState, PolicyRuntimeState};
pub use schema::{
    AutonomyMode, AutonomyPolicy, CapitalBaseMode, CapitalPolicy, DEFAULT_MAX_PAIRWISE_CORR_BPS,
    DEFAULT_MIN_CONVICTION_BPS, DrawdownTier, MAX_CANDIDATE_IDEAS_PER_BROKER, PolicyRule,
    PolicySet, ResearchBudgetPolicy, RiskLossPolicy, TimeWindowIst, TradeBehaviorPolicy,
};
pub use validate::{PolicyValidationError, ShadowedRuleWarning};

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-constraints"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-constraints");
    }
}
