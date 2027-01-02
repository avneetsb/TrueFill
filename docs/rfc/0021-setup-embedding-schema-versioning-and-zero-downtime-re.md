# RFC-0021: Setup Embedding Schema Versioning & Zero-Downtime Re-Indexing

- **Original ID:** `RFC-C08-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C08 Ledger](../spec/components/C08_decision_ledger_post_exit_rl.md)
- **Owning Spec Section:** [`RFC-C08-02` — Setup Embedding Schema Versioning & Zero-Downtime Re-Indexing](../spec/components/C08_decision_ledger_post_exit_rl.md#rfc-c08-02--setup-embedding-schema-versioning--zero-downtime-re-indexing)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** As C04 introduces new features or C06 adjusts regime dimensions across releases, older `setup_embedding vector(64)` rows would inhabit a different vector space than newly recorded trades, degrading `pgvector` cosine similarity accuracy.
- **Proposal:** Attach an explicit `embedding_version SMALLINT NOT NULL DEFAULT 1` column and filter similarity queries strictly to the active version (or dual-write into `setup_embedding_v2` during background backfill via C11 Lane 3 before atomically swapping the active index).
- **Decision Gate:** Lock before v1.1 feature-set expansion.
