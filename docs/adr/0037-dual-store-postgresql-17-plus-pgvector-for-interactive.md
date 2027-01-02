# ADR-0037: Dual Store: PostgreSQL 17 + `pgvector` for Interactive Replay and Parquet Gold for Offline RL

- **Original ID:** `ADR-C08-02`
- **Status:** Proposed
- **Component:** [C08 Ledger](../spec/components/C08_decision_ledger_post_exit_rl.md)
- **Owning Spec Section:** [`ADR-C08-02` — Dual Store: PostgreSQL 17 + `pgvector` for Interactive Replay and Parquet Gold for Offline RL](../spec/components/C08_decision_ledger_post_exit_rl.md#adr-c08-02--dual-store-postgresql-17--pgvector-for-interactive-replay-and-parquet-gold-for-offline-rl)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Trade journaling, UI scrubbing, C18 parity queries, C21 tax joins, and `pgvector` top-20 setup similarity search require ACID transactions and low-latency indexed SQL (`< 50 ms`). Offline RL training in C05/C15 sequentially scans millions of 64-float transition vectors into Arrow/Metal Unified Memory.
- **Decision:** Use PostgreSQL 17 + `pgvector` (`HNSW m=16, ef_construction=64`) as the transactional source of truth for interactive journaling and similarity search, and export quality-filtered (`coverage_pct >= 98.0%`) causal transitions into immutable Zstd Parquet Gold partitions for Offline RL.
- **Alternatives Considered:** (1) PostgreSQL alone for RL training (rejected: 10×–30× slower sequential float-array scans and no zero-copy Arrow/Metal mmap). (2) Parquet alone (rejected: poor single-row update ergonomics for closing trades and no ACID uniqueness guarantees).
- **Consequences:** Fast UI replay (`< 50 ms` similarity) AND high-throughput zero-copy Apple Silicon RL training (`>= 250k` rows/sec).
