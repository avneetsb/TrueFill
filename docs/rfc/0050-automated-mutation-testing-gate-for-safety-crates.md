# RFC-0050: Automated Mutation Testing Gate for Safety Crates

- **Original ID:** `RFC-C20-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C20 Chaos](../spec/components/C20_chaos_verification_harness.md)
- **Owning Spec Section:** [`RFC-C20-02` — Automated Mutation Testing Gate for Safety Crates *(Promoted to v1 Mandatory)*](../spec/components/C20_chaos_verification_harness.md#rfc-c20-02--automated-mutation-testing-gate-for-safety-crates-promoted-to-v1-mandatory)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** High line coverage alone does not prove that boundary comparisons in risk and governance crates catch subtle off-by-one regressions.
- **Specification (v1 Mandatory):** Run nightly `cargo-mutants` over `crates/tf-constraints` (C16) and `crates/tf-governance` (C18/C19) inside Lane 3 off-market compute to prove that mutating any single comparison operator (`<` to `<=`, `&&` to `||`) fails the C20/unit suite.
