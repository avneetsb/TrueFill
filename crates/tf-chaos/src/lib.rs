#![forbid(unsafe_code)]
//! TrueFill C20 test-only loopback chaos verification harness (`D01..D20`),
//! DNS-verified `LoopbackOnlyEndpoint` guard, scriptable 3-broker loopback mock server,
//! atomic scorecard/forensic bundle writer, and incident-to-drill WAL sanitizer (`ARCH-03`).

use wiremock as _;

/// All 20 deterministic loopback chaos drills (`D01..D20`).
pub mod drills;
/// Scriptable deterministic fault actions (`FaultAction`, `FaultScript`).
pub mod fault_script;
/// DNS-resolved `IpAddr::is_loopback()` endpoint guard (`FR-C20-01`).
pub mod loopback_guard;
/// Loopback-bound Axum 3-broker fault-injecting mock server (`FR-C20-02`).
pub mod mock_broker;
/// Ephemeral isolated `tf-chaos-<run_id>` sandbox with automatic `Drop` cleanup.
pub mod sandbox;
/// C20 scorecard schema, CI exit codes `0..=5`, and forensic failure bundle writer.
pub mod scorecard;
/// Automated incident-to-drill WAL sanitizer (`tf-p2-f12-t11`).
pub mod wal_sanitizer;

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-chaos"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-chaos");
    }

    #[tokio::test]
    async fn all_20_chaos_drills_pass_deterministically() {
        let outcomes = drills::run_all_drills(20_261_229).await;
        assert_eq!(outcomes.len(), 20);
        for d in &outcomes {
            assert!(d.passed, "Drill {} failed: {}", d.drill_id, d.summary);
        }
    }
}
