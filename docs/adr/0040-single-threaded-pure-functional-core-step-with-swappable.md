# ADR-0040: Single-Threaded Pure Functional Core (`step`) with Swappable Outer I/O Shells

- **Original ID:** `ADR-C09-01`
- **Status:** Proposed
- **Component:** [C09 Kernel](../spec/components/C09_unified_deterministic_kernel.md)
- **Owning Spec Section:** [`ADR-C09-01` — Single-Threaded Pure Functional Core (`step`) with Swappable Outer I/O Shells](../spec/components/C09_unified_deterministic_kernel.md#adr-c09-01--single-threaded-pure-functional-core-step-with-swappable-outer-io-shells)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Splitting trading logic across async microservices communicating over message brokers creates microsecond-to-millisecond race conditions, makes exact backtest parity impossible, and prevents deterministic post-mortem replay.
- **Decision:** Embed all 10 trading/risk/governance modules inside one single-threaded, pure Rust state machine (`crates/tf-kernel`) with signature `step(&mut KernelState, KernelEvent) -> SmallVec<[KernelCommand; 8]>`, bridged to async Tokio shells via 4 lock-free 128B-aligned SPSC ring buffers.
- **Alternatives Considered:** Event-driven async Tokio actors per component (rejected: nondeterministic scheduling, lock contention, impossible bit-exact replay).
- **Consequences:** Sub-10µs p99.9 latency, zero heap allocations per tick, `>= 1M` events/sec replay, and guaranteed 1:1 parity across Backtest, Train, Optimize, Paper, and Live.
