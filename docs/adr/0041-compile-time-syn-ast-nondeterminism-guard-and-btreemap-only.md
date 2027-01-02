# ADR-0041: Compile-Time `syn` AST Nondeterminism Guard & `BTreeMap`-Only Kernel State

- **Original ID:** `ADR-C09-02`
- **Status:** Proposed
- **Component:** [C09 Kernel](../spec/components/C09_unified_deterministic_kernel.md)
- **Owning Spec Section:** [`ADR-C09-02` — Compile-Time `syn` AST Nondeterminism Guard & `BTreeMap`-Only Kernel State](../spec/components/C09_unified_deterministic_kernel.md#adr-c09-02--compile-time-syn-ast-nondeterminism-guard--btreemap-only-kernel-state)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Relying on human code review alone fails — one accidental `HashMap` or `Instant::now()` silently destroys replay determinism and Blake3 `state_hash` parity.
- **Decision:** Enforce deterministic state via `BTreeMap`-only collections, 4-stream `ChaCha8Rng` seeded from `blake3(run_id || seed)`, and an automated `crates/arch-tests` `syn` AST walker (plus `clippy::disallowed_types/methods`) banning ambient clocks, OS RNG, `HashMap`, and all I/O crates from the pure kernel dependency graph.
- **Alternatives Considered:** Runtime determinism checks only (rejected: bugs caught too late and hard to localize).
- **Consequences:** Slight ergonomic cost (using `BTreeMap` instead of `HashMap`); mathematically airtight reproducibility enforced on every commit.
