//! C09 canonical binary checkpoint codec persisting `CheckpointHeader` (`kernel_version`,
//! `seq_id`, `clock_ns`, `full_state_hash`, `rolling_state_hash`, `[u128; 4] word_pos`) +
//! `KernelStateSnapshot` with trailing SHA-256 checksum (`tf-p2-f4-t4`, `FR-C09-03`).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tf_constraints::EffectivePolicyTable;
use thiserror::Error;
use uuid::Uuid;

use crate::prng::{KERNEL_RNG_STREAM_COUNT, capture_word_positions};
use crate::state::{KERNEL_VERSION_V1, KernelState, KernelStateSnapshot};

/// Errors returned when decoding or validating a persisted C09 checkpoint blob.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum CheckpointError {
    /// Serialized bytes shorter than mandatory 32-byte SHA-256 trailer.
    #[error("checkpoint blob truncated (len={0})")]
    Truncated(usize),
    /// Trailing SHA-256 checksum mismatch (corrupt checkpoint -> fall back to full WAL replay).
    #[error("checkpoint SHA-256 checksum mismatch")]
    ChecksumMismatch,
    /// CBOR/binary deserialization error.
    #[error("checkpoint decode error: {0}")]
    Decode(String),
    /// `kernel_version` mismatch -> recovery FSM MUST reject snapshot and run full WAL replay!
    #[error("checkpoint kernel_version mismatch; full WAL replay required")]
    KernelVersionMismatch,
    /// Recomputed full state hash does not match header `full_state_hash`.
    #[error("checkpoint full_state_hash verification failed")]
    StateHashMismatch,
}

/// Fixed metadata header stored in every C09 checkpoint (`kernel_checkpoints`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointHeader {
    /// Compiled `KERNEL_VERSION_V1` 32-byte identifier.
    pub kernel_version: [u8; 32],
    /// Run UUID.
    pub run_id: Uuid,
    /// Processed sequence ID.
    pub seq_id: u64,
    /// Monotonic kernel clock (UTC ns).
    pub clock_ns: i64,
    /// Full canonical BLAKE3 state hash (`b"TF_STATE_V1"`).
    pub full_state_hash: [u8; 32],
    /// Rolling per-event BLAKE3 hash (`b"TF_ROLL_V1"`).
    pub rolling_state_hash: [u8; 32],
    /// Exact `ChaCha8Rng::get_word_pos()` across all 4 streams (`0..=3`).
    pub word_pos: [u128; KERNEL_RNG_STREAM_COUNT],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CheckpointEnvelope {
    header: CheckpointHeader,
    snapshot: KernelStateSnapshot,
}

/// Encode `state` into a self-verifying binary checkpoint (`ciborium` body + 32 B SHA-256).
pub fn encode_checkpoint(
    state: &KernelState,
) -> Result<(CheckpointHeader, Vec<u8>), CheckpointError> {
    let header = CheckpointHeader {
        kernel_version: KERNEL_VERSION_V1,
        run_id: state.snap.config.run_id,
        seq_id: state.snap.seq_processed,
        clock_ns: state.snap.clock_ns,
        full_state_hash: state.compute_full_state_hash(),
        rolling_state_hash: state.snap.rolling_hash,
        word_pos: capture_word_positions(&state.rng_streams),
    };
    let env = CheckpointEnvelope {
        header: header.clone(),
        snapshot: state.snap.clone(),
    };
    let mut payload = Vec::new();
    ciborium::into_writer(&env, &mut payload)
        .map_err(|e| CheckpointError::Decode(e.to_string()))?;
    let digest = Sha256::digest(&payload);
    payload.extend_from_slice(&digest);
    Ok((header, payload))
}

/// Decode, checksum-verify, version-verify, and reconstruct [`KernelState`] from a checkpoint blob.
pub fn decode_checkpoint(
    bytes: &[u8],
    policy_table: EffectivePolicyTable,
) -> Result<(CheckpointHeader, KernelState), CheckpointError> {
    if bytes.len() < 32 {
        return Err(CheckpointError::Truncated(bytes.len()));
    }
    let split_at = bytes.len() - 32;
    let (body, expected_sha) = bytes.split_at(split_at);
    let actual_sha = Sha256::digest(body);
    if actual_sha.as_slice() != expected_sha {
        return Err(CheckpointError::ChecksumMismatch);
    }

    let env: CheckpointEnvelope =
        ciborium::from_reader(body).map_err(|e| CheckpointError::Decode(e.to_string()))?;

    if env.header.kernel_version != KERNEL_VERSION_V1 {
        return Err(CheckpointError::KernelVersionMismatch);
    }

    let restored = KernelState::from_snapshot(env.snapshot, env.header.word_pos, policy_table);
    if restored.compute_full_state_hash() != env.header.full_state_hash {
        return Err(CheckpointError::StateHashMismatch);
    }

    Ok((env.header, restored))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{KernelConfig, KernelRunMode};
    use rand_chacha::rand_core::Rng;
    use tf_constraints::{
        EffectivePolicyTable, PolicySet, RmsBaselinePolicy as ConstraintBaselinePolicy,
    };
    use tf_core::BrokerId;

    #[test]
    fn roundtrip_checkpoint_preserves_rng_word_pos_and_rejects_version_or_checksum_mismatch() {
        let policy = PolicySet::default_constitution();
        let table = EffectivePolicyTable::compile(&ConstraintBaselinePolicy::default(), &policy);
        let mut state = KernelState::new(
            KernelConfig {
                run_id: Uuid::from_bytes([0x19; 16]),
                user_seed: 777,
                run_mode: KernelRunMode::Paper,
                shard_id: 2,
                broker_account_id: "DHAN-FNO-01".to_string(),
                primary_broker: BrokerId::Dhan,
            },
            table.clone(),
            [1u8; 32],
            [2u8; 32],
            20261230,
        );
        state.snap.clock_ns = 99_000_000;
        state.snap.seq_processed = 42;
        for _ in 0..11 {
            let _ = state.rng_streams[0].next_u64();
        }

        let (hdr, mut blob) = encode_checkpoint(&state).expect("encode");
        let (hdr2, mut restored) = decode_checkpoint(&blob, table.clone()).expect("decode");
        assert_eq!(hdr, hdr2);
        assert_eq!(
            state.rng_streams[0].next_u64(),
            restored.rng_streams[0].next_u64()
        );

        // Corrupt 1 byte -> ChecksumMismatch.
        blob[5] ^= 0x01;
        assert_eq!(
            decode_checkpoint(&blob, table.clone()).unwrap_err(),
            CheckpointError::ChecksumMismatch
        );

        // Mismatched kernel_version with valid SHA-256 -> KernelVersionMismatch!
        let mut bad_env = CheckpointEnvelope {
            header: CheckpointHeader {
                kernel_version: *b"OLD_KERNEL_V0_000000000000000000",
                ..hdr
            },
            snapshot: state.snap.clone(),
        };
        let _ = &mut bad_env;
        let mut bad_bytes = Vec::new();
        ciborium::into_writer(&bad_env, &mut bad_bytes).expect("cbor");
        let sha = Sha256::digest(&bad_bytes);
        bad_bytes.extend_from_slice(&sha);
        assert_eq!(
            decode_checkpoint(&bad_bytes, table).unwrap_err(),
            CheckpointError::KernelVersionMismatch
        );
    }
}
