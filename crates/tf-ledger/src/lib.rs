#![forbid(unsafe_code)]
//! TrueFill C08 decision ledger & post-exit counterfactual RL pipeline, and C14 canonical
//! permutation search registry.

/// C08 post-exit ghost counterfactual L5 replay (`tf-p3-f7-t1`).
pub mod counterfactual;
/// C08 non-blocking SPSC sink, skip burst coalescer & NVMe spill WAL (`tf-p3-f6-t3..t4`).
pub mod ingestion;
/// C08 weekly `JournalLearningBrief` -> C04 prior bias & monotonic C14 `global_n` (`tf-p4-f10-t5`).
pub mod learning_brief;
/// C08 grounded LLM post-mortem facts generator & Hallucination-Guard verifier (`tf-p3-f7-t3`).
pub mod postmortem;
/// C14 Canonical Permutation Search Registry (`tf-p3-f3-t2..t6`).
pub mod registry;
/// C08 Gold Offline-RL Parquet trajectory exporter (`tf-p3-f7-t2`).
pub mod rl_pack;
/// C08 Unified Weighted Offline RL Replay Buffer (`LIVE/PAPER/JOURNAL_CF`, `tf-p4-f10-t1`).
pub mod rl_replay;
/// C08 `rl_learning_snapshots` + Model/Strategy comparison matrices (`tf-p3-f7-t7`).
pub mod rl_snapshots;
/// C08 multi-period (`FY`/`CAL`) & 8-dimension integer journal rollups (`tf-p3-f7-t5`).
pub mod rollups;
/// C08 64D unit L2-normalized `pgvector` HNSW cosine similarity (`tf-p3-f6-t5`).
pub mod similarity;
/// C08 bidirectional entry/exit timing counterfactuals (`<= 108 B/trade`, `tf-p3-f7-t6`).
pub mod timing_counterfactuals;
/// C08 6-term telescoping integer zero-paise Attribution Waterfall (`tf-p3-f6-t2`, `ARCH-09`).
pub mod waterfall;

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-ledger"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-ledger");
    }
}
