//! Kill switch 2-step live-reconciliation + TOTP re-arm challenge state machine (`tf-p2-f5-t6`,
//! , `ARCH-01` pure).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Re-arm preflight challenge expiry TTL (`120 s` = `120_000_000_000 ns`).
pub const REARM_CHALLENGE_TTL_NS: i64 = 120_000_000_000;
/// Minimum trimmed operator reason length required on Step 2 re-arm confirmation (`12` chars).
pub const MIN_REARM_REASON_CHARS: usize = 12;

/// Live reconciliation summary required before issuing a re-arm challenge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconPreflightSnapshot {
    /// Scope key being re-armed (e.g. `"global:all"`, `"broker:1"`).
    pub scope_key: String,
    /// Open unresolved working orders across live brokers (`0` required).
    pub open_working_orders: u32,
    /// Count of position/order drift diffs between broker REST and local OMS (`0` required).
    pub unresolved_recon_diffs: u32,
    /// Canonical 32-byte BLAKE3 digest of the live broker gateway/OMS reconciliation snapshot.
    pub recon_snapshot_hash: [u8; 32],
}

impl ReconPreflightSnapshot {
    /// Compute a canonical 32-byte BLAKE3 digest over `(scope_key, open_working_orders, diffs, ts_ns)`.
    #[must_use]
    pub fn compute_hash(
        scope_key: &str,
        open_working_orders: u32,
        unresolved_recon_diffs: u32,
        captured_ts_ns: i64,
    ) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"TF_KILL_SWITCH_RECON_V1\0");
        h.update(scope_key.as_bytes());
        h.update(&open_working_orders.to_be_bytes());
        h.update(&unresolved_recon_diffs.to_be_bytes());
        h.update(&captured_ts_ns.to_be_bytes());
        *h.finalize().as_bytes()
    }
}

/// Persisted single-use Step 1 challenge mirroring `kill_rearm_challenges`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RearmChallenge {
    /// Unique challenge UUIDv7.
    pub challenge_id: Uuid,
    /// Target scope key.
    pub scope_key: String,
    /// Bound 32-byte reconciliation snapshot digest.
    pub recon_snapshot_hash: [u8; 32],
    /// Expiry UTC timestamp in nanoseconds (`created + 120 s`).
    pub expires_at_ns: i64,
    /// Single-use consumption flag (`true` once consumed — prevents replay).
    pub consumed: bool,
}

/// Errors returned during 2-step re-arm preflight or confirmation.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum RearmError {
    /// Live broker/OMS reconciliation is dirty or unresolved orders remain (`HTTP 409`).
    #[error("re-arm preflight rejected: {0}")]
    ReconMismatch(String),
    /// Supplied challenge UUID does not exist (`HTTP 404`).
    #[error("re-arm challenge not found: {0}")]
    ChallengeNotFound(Uuid),
    /// Challenge was already consumed (`HTTP 409`).
    #[error("re-arm challenge already consumed")]
    ChallengeAlreadyConsumed,
    /// Challenge expired past `120 s` TTL (`HTTP 409`).
    #[error("re-arm challenge expired")]
    ChallengeExpired,
    /// Current reconciliation hash drifted from the Step 1 preflight hash (`HTTP 409`).
    #[error("re-arm snapshot hash mismatch since preflight")]
    SnapshotHashMismatch,
    /// Operator audit reason shorter than `12` trimmed characters (`HTTP 422`).
    #[error("re-arm audit reason must be at least 12 non-whitespace characters")]
    ReasonTooShort,
}

/// Pure deterministic in-memory challenge registry implementing kill switch.
#[derive(Clone, Debug, Default)]
pub struct RearmChallengeBook {
    challenges: BTreeMap<Uuid, RearmChallenge>,
}

impl RearmChallengeBook {
    /// Step 1: Verify clean broker gateway/OMS reconciliation and issue a single-use `120 s` challenge.
    pub fn issue_preflight(
        &mut self,
        challenge_id: Uuid,
        snap: &ReconPreflightSnapshot,
        now_ns: i64,
    ) -> Result<RearmChallenge, RearmError> {
        if snap.unresolved_recon_diffs > 0 {
            return Err(RearmError::ReconMismatch(format!(
                "{} unresolved reconciliation diff(s) must be cleared before re-arm",
                snap.unresolved_recon_diffs
            )));
        }
        if snap.open_working_orders > 0 {
            return Err(RearmError::ReconMismatch(format!(
                "{} open working order(s) remain active at broker",
                snap.open_working_orders
            )));
        }

        let challenge = RearmChallenge {
            challenge_id,
            scope_key: snap.scope_key.clone(),
            recon_snapshot_hash: snap.recon_snapshot_hash,
            expires_at_ns: now_ns.saturating_add(REARM_CHALLENGE_TTL_NS),
            consumed: false,
        };
        self.challenges.insert(challenge_id, challenge.clone());
        Ok(challenge)
    }

    /// Step 2: Validate single-use challenge, TTL, snapshot hash parity, and `>= 12`-char reason,
    /// marking `consumed = true` atomically.
    pub fn confirm_challenge(
        &mut self,
        challenge_id: Uuid,
        expected_hash: &[u8; 32],
        reason: &str,
        now_ns: i64,
    ) -> Result<RearmChallenge, RearmError> {
        if reason.trim().len() < MIN_REARM_REASON_CHARS {
            return Err(RearmError::ReasonTooShort);
        }
        let Some(entry) = self.challenges.get_mut(&challenge_id) else {
            return Err(RearmError::ChallengeNotFound(challenge_id));
        };
        if entry.consumed {
            return Err(RearmError::ChallengeAlreadyConsumed);
        }
        if now_ns > entry.expires_at_ns {
            return Err(RearmError::ChallengeExpired);
        }
        if &entry.recon_snapshot_hash != expected_hash {
            return Err(RearmError::SnapshotHashMismatch);
        }
        entry.consumed = true;
        Ok(entry.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_step_rearm_enforces_clean_recon_single_use_ttl_and_min_reason() {
        let mut book = RearmChallengeBook::default();
        let t0 = 1_798_600_000_000_000_000_i64;
        let hash = ReconPreflightSnapshot::compute_hash("global:all", 0, 0, t0);

        // Dirty recon fails Step 1 with ReconMismatch.
        let dirty = ReconPreflightSnapshot {
            scope_key: "global:all".to_string(),
            open_working_orders: 0,
            unresolved_recon_diffs: 2,
            recon_snapshot_hash: hash,
        };
        assert!(matches!(
            book.issue_preflight(Uuid::now_v7(), &dirty, t0),
            Err(RearmError::ReconMismatch(_))
        ));

        // Clean recon issues 120s single-use challenge.
        let clean = ReconPreflightSnapshot {
            scope_key: "global:all".to_string(),
            open_working_orders: 0,
            unresolved_recon_diffs: 0,
            recon_snapshot_hash: hash,
        };
        let cid = Uuid::now_v7();
        let ch = book.issue_preflight(cid, &clean, t0).expect("preflight ok");
        assert_eq!(ch.expires_at_ns, t0 + REARM_CHALLENGE_TTL_NS);

        // Short reason rejected.
        assert_eq!(
            book.confirm_challenge(cid, &hash, "too short", t0 + 1_000),
            Err(RearmError::ReasonTooShort)
        );
        // Valid confirm succeeds once, then replay returns ChallengeAlreadyConsumed.
        let done = book
            .confirm_challenge(cid, &hash, "verified flat positions at broker", t0 + 1_000)
            .expect("confirm ok");
        assert!(done.consumed);
        assert_eq!(
            book.confirm_challenge(cid, &hash, "verified flat positions at broker", t0 + 2_000),
            Err(RearmError::ChallengeAlreadyConsumed)
        );
    }
}
