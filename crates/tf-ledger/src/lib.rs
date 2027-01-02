#![forbid(unsafe_code)]
//! TrueFill decision ledger & post-exit counterfactual RL pipeline, and search registry canonical
//! permutation search registry.

/// Decision ledger post-exit ghost counterfactual L5 replay (`tf-p3-f7-t1`).
pub mod counterfactual;
/// Decision ledger non-blocking SPSC sink, skip burst coalescer & NVMe spill WAL (`tf-p3-f6-t3..t4`).
pub mod ingestion;
/// Decision ledger weekly `JournalLearningBrief` -> Strategy discovery prior bias & monotonic search registry `global_n` (`tf-p4-f10-t5`).
pub mod learning_brief;
/// Decision ledger durable PostgreSQL 17 repository (`decision_ledger`, `journal_period_rollups`,
/// `trade_timing_counterfactuals`, `postmortem_reports`, `journal_exports`, reconciliations).
pub mod pg_store;
/// Decision ledger grounded LLM post-mortem facts generator & Hallucination-Guard verifier (`tf-p3-f7-t3`).
pub mod postmortem;
/// Canonical Permutation Search Registry (`tf-p3-f3-t2..t6`).
pub mod registry;
/// Decision Ledger Gold Offline-RL Parquet trajectory exporter (`tf-p3-f7-t2`).
pub mod rl_pack;
/// Decision Ledger Unified Weighted Offline RL Replay Buffer (`LIVE/PAPER/JOURNAL_CF`, `tf-p4-f10-t1`).
pub mod rl_replay;
/// Decision ledger `rl_learning_snapshots` + Model/Strategy comparison matrices (`tf-p3-f7-t7`).
pub mod rl_snapshots;
/// Decision ledger multi-period (`FY`/`CAL`) & 8-dimension integer journal rollups (`tf-p3-f7-t5`).
pub mod rollups;
/// Decision ledger 64D unit L2-normalized `pgvector` HNSW cosine similarity (`tf-p3-f6-t5`).
pub mod similarity;
/// Decision ledger bidirectional entry/exit timing counterfactuals (`<= 108 B/trade`, `tf-p3-f7-t6`).
pub mod timing_counterfactuals;
/// Decision ledger 6-term telescoping integer zero-paise Attribution Waterfall (`tf-p3-f6-t2`, `ARCH-09`).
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
