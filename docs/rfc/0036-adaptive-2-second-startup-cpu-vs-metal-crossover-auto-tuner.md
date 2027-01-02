# RFC-0036: Adaptive 2-Second Startup CPU-vs-Metal Crossover Auto-Tuner

- **Original ID:** `RFC-C15-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C15 Compute](../spec/components/C15_apple_silicon_compute_engine.md)
- **Owning Spec Section:** [`RFC-C15-01` — Adaptive 2-Second Startup CPU-vs-Metal Crossover Auto-Tuner (Promoted Into v1)](../spec/components/C15_apple_silicon_compute_engine.md#rfc-c15-01--adaptive-2-second-startup-cpu-vs-metal-crossover-auto-tuner-promoted-into-v1)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Status:** Promoted into **v1 Scope** (`crates/tf-compute/src/autotune.rs`).
- **Implementation:** On first startup for a given `chip_id`, runs a bounded `<= 2_000 ms` binary-search micro-benchmark across sizes `[256, 512, 1024, 2048, 4096, 8192, 16384]` for Black-76, feature screening, and bootstrap kernels, caching the measured crossover points in Valkey `tf:compute:autotune:{chip_id}` for 7 days. Paired in v1 with the **multi-shard P-core scaling harness** verifying `1..P_cores` jitter-free scaling (`< 1.0 µs` SPSC p99.9).
