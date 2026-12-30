//! Pure JetStream `TF_KERNEL_WAL` tail reconciliation planner (`tf-p2-f4-t5`) and `RFC-C09-02`
//! `O(log N)` WAL checkpoint binary-search divergence localizer (`tf-p2-f4-t7`).

use serde::{Deserialize, Serialize};

use crate::state::KernelRunMode;

/// Canonical NATS JetStream stream name mirroring `TFWL` WAL frames (`DiscardNew`).
pub const JETSTREAM_WAL_STREAM: &str = "TF_KERNEL_WAL";

/// Build the idempotent JetStream `Nats-Msg-Id` deduplication key `"{mode}:{shard_id}:{seq_id}"`.
#[must_use]
pub fn wal_nats_msg_id(mode: KernelRunMode, shard_id: u8, seq_id: u64) -> String {
    format!("{}:{shard_id}:{seq_id}", mode.as_str())
}

/// Build the JetStream WAL mirror subject `tf.kernel.wal.{mode}.{shard_id}`.
#[must_use]
pub fn wal_nats_subject(mode: KernelRunMode, shard_id: u8) -> String {
    format!("tf.kernel.wal.{}.{shard_id}", mode.as_str())
}

/// Deterministic reconciliation plan comparing local NVMe `TFWL` tail vs NATS JetStream mirror.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WalReconPlan {
    /// Local NVMe WAL and JetStream mirror agree at exact sequence `seq_end`.
    InSync {
        /// Synchronized sequence ID.
        seq_end: u64,
    },
    /// Local NVMe WAL is ahead of JetStream; replay `[from_seq..=to_seq]` to NATS (`Nats-Msg-Id` dedup).
    PushLocalRange {
        /// First sequence ID missing in JetStream.
        from_seq: u64,
        /// Inclusive local tail sequence ID.
        to_seq: u64,
    },
    /// JetStream mirror is ahead of local NVMe (NVMe lost un-synced frames); pull `[from_seq..=to_seq]`.
    PullRemoteRange {
        /// First sequence ID missing locally.
        from_seq: u64,
        /// Inclusive JetStream tail sequence ID.
        to_seq: u64,
    },
}

/// Plan exact tail synchronization between local NVMe WAL (`local_seq_end`) and JetStream mirror
/// (`jetstream_seq_end`) per C09 Sub-Spec §2.4.
#[must_use]
pub const fn plan_wal_tail_recon(local_seq_end: u64, jetstream_seq_end: u64) -> WalReconPlan {
    if local_seq_end == jetstream_seq_end {
        WalReconPlan::InSync {
            seq_end: local_seq_end,
        }
    } else if local_seq_end > jetstream_seq_end {
        WalReconPlan::PushLocalRange {
            from_seq: jetstream_seq_end.saturating_add(1),
            to_seq: local_seq_end,
        }
    } else {
        WalReconPlan::PullRemoteRange {
            from_seq: local_seq_end.saturating_add(1),
            to_seq: jetstream_seq_end,
        }
    }
}

/// Checkpoint pair compared during `RFC-C09-02` `tf-cli replay bisect`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BisectCheckpoint {
    /// Sequence ID of this checkpoint.
    pub seq_id: u64,
    /// Expected/reference 32-byte BLAKE3 hash recorded in WAL.
    pub reference_hash: [u8; 32],
    /// Recomputed 32-byte BLAKE3 hash from replay.
    pub replay_hash: [u8; 32],
}

/// Result of `O(log N)` binary search locating the exact earliest divergence checkpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BisectResult {
    /// Earliest checkpoint sequence ID where `reference_hash != replay_hash` (`None` if 100% bit-exact).
    pub first_divergent_seq: Option<u64>,
    /// Number of binary-search probes executed (`<= ceil(log2(N)) + 1`).
    pub steps_taken: u32,
}

/// Execute `RFC-C09-02` binary search over sorted checkpoint hashes locating the exact first
/// divergence in `<= ceil(log2(N)) + 1` steps (`<= 9` steps for 500 checkpoints across 5M events!).
#[must_use]
pub fn bisect_first_divergence(checkpoints: &[BisectCheckpoint]) -> BisectResult {
    if checkpoints.is_empty() {
        return BisectResult {
            first_divergent_seq: None,
            steps_taken: 0,
        };
    }
    let mut lo = 0_usize;
    let mut hi = checkpoints.len();
    let mut steps = 0_u32;

    while lo < hi {
        steps = steps.saturating_add(1);
        let mid = lo + (hi - lo) / 2;
        if checkpoints[mid].reference_hash == checkpoints[mid].replay_hash {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }

    let first_divergent_seq = checkpoints.get(lo).map(|cp| cp.seq_id);
    BisectResult {
        first_divergent_seq,
        steps_taken: steps,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_exact_jetstream_tail_sync_and_bisects_500_checkpoints_in_9_steps() {
        assert_eq!(
            plan_wal_tail_recon(100, 100),
            WalReconPlan::InSync { seq_end: 100 }
        );
        assert_eq!(
            plan_wal_tail_recon(105, 100),
            WalReconPlan::PushLocalRange {
                from_seq: 101,
                to_seq: 105
            }
        );
        assert_eq!(
            plan_wal_tail_recon(98, 105),
            WalReconPlan::PullRemoteRange {
                from_seq: 99,
                to_seq: 105
            }
        );
        assert_eq!(wal_nats_msg_id(KernelRunMode::Live, 1, 42), "live:1:42");
        assert_eq!(
            wal_nats_subject(KernelRunMode::Paper, 0),
            "tf.kernel.wal.paper.0"
        );

        // 500 checkpoints (representing 5_000_000 events @ 10_000 interval); diverge at checkpoint #317 (seq 3_170_000).
        let cps: Vec<BisectCheckpoint> = (1..=500_u64)
            .map(|i| {
                let h = [i as u8; 32];
                let replay_h = if i >= 317 { [0xFF; 32] } else { h };
                BisectCheckpoint {
                    seq_id: i * 10_000,
                    reference_hash: h,
                    replay_hash: replay_h,
                }
            })
            .collect();
        let res = bisect_first_divergence(&cps);
        assert_eq!(res.first_divergent_seq, Some(3_170_000));
        assert!(
            res.steps_taken <= 9,
            "expected <= 9 steps, took {}",
            res.steps_taken
        );
    }
}
