# RFC-0023: Automated Binary-Search Divergence Debugger (`truefill replay bisect`)

- **Original ID:** `RFC-C09-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C09 Kernel](../spec/components/C09_unified_deterministic_kernel.md)
- **Owning Spec Section:** [`RFC-C09-02` — Automated Binary-Search Divergence Debugger (`truefill replay bisect`)](../spec/components/C09_unified_deterministic_kernel.md#rfc-c09-02--automated-binary-search-divergence-debugger-truefill-replay-bisect)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** When an offline code refactor changes behavior on a historical live WAL, `truefill replay bisect --wal <file>` compares rolling and every-`10_000`-event canonical Blake3 `state_hash` checkpoints between old and new `kernel_version`s, pinpointing the exact `seq_id`, `KernelEvent`, and mutated `KernelState` subfield where behavior diverged in `< 10 seconds`.
