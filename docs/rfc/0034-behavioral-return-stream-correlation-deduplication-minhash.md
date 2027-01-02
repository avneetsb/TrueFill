# RFC-0034: Behavioral Return-Stream Correlation Deduplication (MinHash / Sketch)

- **Original ID:** `RFC-C14-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C14 Registry](../spec/components/C14_permutation_search_registry.md)
- **Owning Spec Section:** [`RFC-C14-01` — Behavioral Return-Stream Correlation Deduplication (MinHash / Sketch)](../spec/components/C14_permutation_search_registry.md#rfc-c14-01--behavioral-return-stream-correlation-deduplication-minhash--sketch)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** Two syntactically distinct ASTs (e.g., `EMA(10) > EMA(20)` versus `MACD(10, 20) > 0` or `RSI(14) < 30` versus `StochK(14) < 20`) produce different `canonical_ast_hash` values yet may generate `> 0.95` correlated daily return streams.
- **Proposal:** On every `PASSED` trial, compute a compact 128-byte signed-return MinHash / SimHash sketch stored in `registry_trials.return_sketch`. Flag candidates whose cosine similarity with an existing winner exceeds `0.92` as `BEHAVIORAL_NEAR_DUPLICATE`, warning C17 before consuming a scarce Stage 6 shadow slot.
- **Target:** v1 Phase 4 (optional config flag, default off).
