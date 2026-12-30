//! Deterministic domain-separated BLAKE3 Merkle `dataset_snapshot_hash` sealer (`tf-p1-f6-t6`).
//!
//! Matches `C13` `FR-C13-07` & `SUB-C10-C11-C12-C13` §6.5 domain tags verbatim:
//! - Leaf tag: `"TF_SNAP_LEAF_V1\0"`
//! - Internal node tag: `"TF_SNAP_NODE_V1\0"`
//! - Root tag: `"TF_SNAP_ROOT_V1\0"` folding C10's 32-byte `rules_snapshot_hash`.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Domain separation prefix for Merkle leaves (`FR-C13-07`).
pub const SNAP_LEAF_DOMAIN: &[u8] = b"TF_SNAP_LEAF_V1\0";
/// Domain separation prefix for internal Merkle nodes (`FR-C13-07`).
pub const SNAP_NODE_DOMAIN: &[u8] = b"TF_SNAP_NODE_V1\0";
/// Domain separation prefix for final sealed root folding `rules_snapshot_hash` (`FR-C13-07`).
pub const SNAP_ROOT_DOMAIN: &[u8] = b"TF_SNAP_ROOT_V1\0";
/// NATS subject emitted on `TF_GOVERNANCE_RISK` after sealing a dataset snapshot.
pub const SUBJECT_PARTITION_SEALED: &str = "tf.lakehouse.partition.sealed";

/// Errors returned by [`seal_dataset_snapshot`] and [`verify_snapshot`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum MerkleSealError {
    /// Snapshot cannot seal when `pit_leak_count > 0` (mirrors `CHECK (pit_leak_count = 0)`).
    #[error("DATA_LEAKAGE_BLOCKED: cannot seal snapshot with pit_leak_count = {0}")]
    PitLeakBlocked(u64),
    /// Empty partition list cannot form a valid snapshot.
    #[error("cannot seal empty dataset snapshot")]
    EmptyPartitions,
    /// Invalid leaf BLAKE3 hex digest (must be 64 lowercase hex characters).
    #[error("invalid partition file blake3 hex for {0}")]
    InvalidLeafHash(String),
    /// Recomputed Merkle root does not match expected `dataset_snapshot_hash`.
    #[error("dataset snapshot hash mismatch (tamper detected)")]
    TamperDetected,
}

/// Constituent partition entry folded into a sealed dataset snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotPartitionLeaf {
    /// Lexicographically sorted relative path (`silver/date=.../*.parquet`).
    pub relative_path: String,
    /// 64-char hex BLAKE3 digest of the Parquet file.
    pub file_blake3_hex: String,
    /// Exact row count of the Parquet file.
    pub row_count: u64,
}

/// Sealed immutable dataset snapshot ready for transactional commit to `lakehouse_snapshots` &
/// `lakehouse_snapshot_files`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedDatasetSnapshot {
    /// 32-byte domain-separated BLAKE3 `dataset_snapshot_hash`.
    pub dataset_snapshot_hash: [u8; 32],
    /// 32-byte C10 `rules_snapshot_hash` bound into the Merkle root.
    pub rules_snapshot_hash: [u8; 32],
    /// Lexicographically sorted constituent leaves.
    pub ordered_leaves: Vec<SnapshotPartitionLeaf>,
    /// Total rows across all constituent partitions.
    pub total_rows: u64,
    /// Verified PIT leak count (strictly `0`).
    pub pit_leak_count: u64,
}

fn hash_leaf(leaf: &SnapshotPartitionLeaf) -> Result<[u8; 32], MerkleSealError> {
    if leaf.file_blake3_hex.len() != 64
        || !leaf.file_blake3_hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(MerkleSealError::InvalidLeafHash(leaf.relative_path.clone()));
    }
    let mut h = blake3::Hasher::new();
    h.update(SNAP_LEAF_DOMAIN);
    h.update(&(leaf.relative_path.len() as u64).to_le_bytes());
    h.update(leaf.relative_path.as_bytes());
    h.update(leaf.file_blake3_hex.to_ascii_lowercase().as_bytes());
    h.update(&leaf.row_count.to_le_bytes());
    Ok(*h.finalize().as_bytes())
}

fn hash_node(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(SNAP_NODE_DOMAIN);
    h.update(left);
    h.update(right);
    *h.finalize().as_bytes()
}

/// Deterministically seal `leaves` + `rules_snapshot_hash` into a [`SealedDatasetSnapshot`].
///
/// Rejects any non-zero `pit_leak_count` (`DATA_LEAKAGE_BLOCKED`) and sorts constituent partitions
/// lexicographically by `relative_path` so input order never affects the Merkle root.
pub fn seal_dataset_snapshot(
    leaves: &[SnapshotPartitionLeaf],
    rules_snapshot_hash: [u8; 32],
    pit_leak_count: u64,
) -> Result<SealedDatasetSnapshot, MerkleSealError> {
    if pit_leak_count != 0 {
        return Err(MerkleSealError::PitLeakBlocked(pit_leak_count));
    }
    if leaves.is_empty() {
        return Err(MerkleSealError::EmptyPartitions);
    }

    let mut ordered = leaves.to_vec();
    ordered.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));

    let mut level: Vec<[u8; 32]> = Vec::with_capacity(ordered.len());
    let mut total_rows = 0_u64;
    for leaf in &ordered {
        level.push(hash_leaf(leaf)?);
        total_rows = total_rows.saturating_add(leaf.row_count);
    }

    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        for pair in level.chunks(2) {
            let left = &pair[0];
            let right = if pair.len() == 2 { &pair[1] } else { &pair[0] };
            next.push(hash_node(left, right));
        }
        level = next;
    }

    let merkle_root = level[0];
    let mut root_hasher = blake3::Hasher::new();
    root_hasher.update(SNAP_ROOT_DOMAIN);
    root_hasher.update(&merkle_root);
    root_hasher.update(&rules_snapshot_hash);
    root_hasher.update(&(ordered.len() as u64).to_le_bytes());
    let dataset_snapshot_hash = *root_hasher.finalize().as_bytes();

    Ok(SealedDatasetSnapshot {
        dataset_snapshot_hash,
        rules_snapshot_hash,
        ordered_leaves: ordered,
        total_rows,
        pit_leak_count: 0,
    })
}

/// Recompute the domain-separated Merkle root for `snapshot` and confirm byte equality.
pub fn verify_snapshot(snapshot: &SealedDatasetSnapshot) -> Result<(), MerkleSealError> {
    let recomputed = seal_dataset_snapshot(
        &snapshot.ordered_leaves,
        snapshot.rules_snapshot_hash,
        snapshot.pit_leak_count,
    )?;
    if recomputed.dataset_snapshot_hash != snapshot.dataset_snapshot_hash {
        return Err(MerkleSealError::TamperDetected);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(path: &str, content: &[u8], rows: u64) -> SnapshotPartitionLeaf {
        SnapshotPartitionLeaf {
            relative_path: path.to_string(),
            file_blake3_hex: blake3::hash(content).to_hex().to_string(),
            row_count: rows,
        }
    }

    #[test]
    fn deterministic_root_and_tamper_detect() {
        let rules_hash = *blake3::hash(b"c10-rules-v1").as_bytes();
        let l1 = leaf("silver/date=2026-12-29/a.parquet", b"part-a", 1_000);
        let l2 = leaf("silver/date=2026-12-30/b.parquet", b"part-b", 2_500);
        let l3 = leaf("silver/date=2026-12-30/c.parquet", b"part-c", 500);

        // Permuted input order yields identical root.
        let s1 = seal_dataset_snapshot(&[l3.clone(), l1.clone(), l2.clone()], rules_hash, 0)
            .expect("seal 1");
        let s2 = seal_dataset_snapshot(&[l1, l2, l3], rules_hash, 0).expect("seal 2");
        assert_eq!(s1.dataset_snapshot_hash, s2.dataset_snapshot_hash);
        assert_eq!(s1.total_rows, 4_000);
        verify_snapshot(&s1).expect("verify clean");

        // Non-zero pit_leak_count hard-blocks sealing.
        let err = seal_dataset_snapshot(&s1.ordered_leaves, rules_hash, 1)
            .expect_err("pit leak must block seal");
        assert!(matches!(err, MerkleSealError::PitLeakBlocked(1)));

        // Tampering any leaf row_count, hash, or rules_snapshot_hash triggers TamperDetected.
        let mut tampered_rows = s1.clone();
        tampered_rows.ordered_leaves[0].row_count += 1;
        assert_eq!(
            verify_snapshot(&tampered_rows),
            Err(MerkleSealError::TamperDetected)
        );

        let mut tampered_rules = s1.clone();
        tampered_rules.rules_snapshot_hash[0] ^= 0x01;
        assert_eq!(
            verify_snapshot(&tampered_rules),
            Err(MerkleSealError::TamperDetected)
        );
    }
}
