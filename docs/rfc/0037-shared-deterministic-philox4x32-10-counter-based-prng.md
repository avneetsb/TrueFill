# RFC-0037: Shared Deterministic Philox4x32-10 Counter-Based PRNG Across Metal and Rust CPU

- **Original ID:** `RFC-C15-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C15 Compute](../spec/components/C15_apple_silicon_compute_engine.md)
- **Owning Spec Section:** [`RFC-C15-02` — Shared Deterministic Philox4x32-10 Counter-Based PRNG Across Metal and Rust CPU](../spec/components/C15_apple_silicon_compute_engine.md#rfc-c15-02--shared-deterministic-philox4x32-10-counter-based-prng-across-metal-and-rust-cpu)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** Standard stateful PRNGs (MT19937, Xoshiro) cannot execute identically across thousands of parallel GPU threads and sequential CPU threads, making Monte Carlo parity debugging difficult.
- **Proposal:** Standardize on the stateless counter-based **Philox4x32-10** bijection `(seed, path_id, step_idx) -> [u32; 4]` implemented identically in `crates/tf-sys-apple/shaders/philox_bootstrap.metal` and Rust `crates/tf-compute/src/cpu_simd.rs`, guaranteeing bit-identical random streams across both backends regardless of thread scheduling order.
