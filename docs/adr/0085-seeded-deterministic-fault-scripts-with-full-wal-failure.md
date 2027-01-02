# ADR-0085: Seeded Deterministic Fault Scripts With Full WAL Failure Bundles

- **Original ID:** `ADR-C20-03`
- **Status:** Proposed
- **Component:** [C20 Chaos](../spec/components/C20_chaos_verification_harness.md)
- **Owning Spec Section:** [`ADR-C20-03` — Seeded Deterministic Fault Scripts With Full WAL Failure Bundles](../spec/components/C20_chaos_verification_harness.md#adr-c20-03--seeded-deterministic-fault-scripts-with-full-wal-failure-bundles)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (Pending User Review)
- **Context:** Random non-reproducible chaos failures frustrate debugging and encourage developers to re-run CI until green.
- **Decision:** Seed every drill deterministically from `master_seed`, use `SimulatedClock` wherever OS signals are not under test, and archive the exact WAL + mock transcript on any failure.
- **Alternatives Considered:** Unseeded random monkey testing (rejected: flaky, un-debuggable CI).
- **Consequences:** Every red CI run reproduces identically on a developer laptop in seconds.
