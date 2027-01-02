# ADR-0061: 7-Pass Canonical AST Hashing with Explicit Version-Dimension Columns

- **Original ID:** `ADR-C14-02`
- **Status:** Proposed
- **Component:** [C14 Registry](../spec/components/C14_permutation_search_registry.md)
- **Owning Spec Section:** [`ADR-C14-02` — 7-Pass Canonical AST Hashing with Explicit Version-Dimension Columns](../spec/components/C14_permutation_search_registry.md#adr-c14-02--7-pass-canonical-ast-hashing-with-explicit-version-dimension-columns)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Hashing raw JSON strategy specs fails on key order, float jitter, and commutative clauses (`A AND B` vs `B AND A`), while omitting engine/rule/dataset versions conflates obsolete trials from buggy builds with valid trials.
- **Decision:** Run 7 deterministic AST normalization passes into RFC 8949 Deterministic CBOR before Blake3 hashing, and bind C13's `dataset_snapshot_hash`, C10's `rules_snapshot_hash`, and C09's `kernel_version` both inside the 12-field composite fingerprint and as indexed Postgres columns.
- **Alternatives Considered:** (1) SHA-256 of pretty-printed JSON (rejected: low dedup rate). (2) Deleting old rows on engine upgrade (rejected: destroys lineage and breaks global `N`).
- **Consequences:** `100%` semantic duplicate detection on algebraic equivalents plus surgical `is_stale` invalidation without data loss.
