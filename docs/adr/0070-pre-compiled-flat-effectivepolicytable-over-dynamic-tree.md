# ADR-0070: Pre-Compiled Flat `EffectivePolicyTable` Over Dynamic Tree Traversal

- **Original ID:** `ADR-C16-03`
- **Status:** Proposed
- **Component:** [C16 Constraints](../spec/components/C16_user_constraints_policy_engine.md)
- **Owning Spec Section:** [`ADR-C16-03` — Pre-Compiled Flat `EffectivePolicyTable` Over Dynamic Tree Traversal](../spec/components/C16_user_constraints_policy_engine.md#adr-c16-03--pre-compiled-flat-effectivepolicytable-over-dynamic-tree-traversal)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Intersecting four nested maps (`C03 ∩ Global ∩ Broker ∩ Strategy`) with set intersections on every tick would allocate heap memory and threaten the `< 5 µs` hot-path budget.
- **Decision:** Pre-compile the 4-layer `Strictest-Wins` intersection into an immutable flat table whenever `PolicyUpdated` or `RulesSpanUpdate` arrives; swap atomically in C09.
- **Alternatives Considered:** Per-order map lookups and set clones (rejected: heap allocations & p99 jitter).
- **Consequences:** Sub-microsecond O(1) hot-path lookups with zero allocations.
