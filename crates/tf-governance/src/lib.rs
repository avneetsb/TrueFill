#![forbid(unsafe_code)]
//! TrueFill lifecycle gates & Ed25519 promotion certificates, emergency kill latch &
//! 9-cell boot quorum, 7-phase short-first flatten coordinator, 2-step re-arm challenge model,
//! and `RACE-19` single-host session fencing (`ARCH-01` pure deterministic crate).

use ciborium as _;
pub use ed25519_dalek;

/// 283-byte canonical `TRUEFILL-CERT-V1` Ed25519 certificate codec (`tf-p2-f6-t2`).
pub mod cert;
/// Approval gates `< 200 ns` zero-allocation `CertCache` with `verify_strict()` and `rev_epoch` sync (`tf-p2-f6-t3`).
pub mod cert_cache;
/// Kill switch external cloud dead-man opaque signed heartbeat (`tf-p2-f12-t7`).
pub mod cloud_deadman;
/// Approval gates automated live CUSUM decay, EWMA slippage, hedge-safe drain & 180d retirement (`tf-p4-f5-t1..t2`).
pub mod decay;
/// promotion dossier prerequisite evaluation and artifact hash binding (`tf-p2-f6-t4`).
pub mod dossier;
/// Kill switch deterministic 7-phase short-first hedge-safe `FLATTEN_ALL` coordinator (`tf-p2-f5-t4`).
pub mod flatten_engine;
/// Single-host `host_session_locks` startup fencing & epoch verification (`RACE-19`, `tf-p1-f11-t4`).
pub mod host_lock;
/// Kill switch `< 10 ns` `KillLatchBlock` bitmask math, `KillMode`, and `allows_intent()` (`tf-p2-f5-t3`).
pub mod kill_switch;
/// 9-stage `DeploymentStage` lifecycle FSM (`tf-p2-f6-t4`, `tf-p2-f6-t5`).
pub mod lifecycle;
/// Approval Gates Zero-Overlap Broker Migration headroom protocol (`tf-p4-f5-t3`).
pub mod migration;
/// Kill switch exhaustive 9-cell Valkey × PostgreSQL fail-closed boot quorum evaluator (`tf-p2-f5-t3`).
pub mod quorum;
/// Kill switch 2-step live-reconciliation + TOTP re-arm challenge state machine (`tf-p2-f5-t6`).
pub mod rearm;
/// `RACE-24` campaign-scoped RL policy pinning, 20d Paper probation & instant rollback (`tf-p4-f10-t6`).
pub mod rl_policy_pin;

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-governance"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-governance");
    }
}
