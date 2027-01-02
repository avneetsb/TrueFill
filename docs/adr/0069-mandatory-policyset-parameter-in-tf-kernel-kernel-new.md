# ADR-0069: Mandatory `PolicySet` Parameter in `tf-kernel::Kernel::new()`

- **Original ID:** `ADR-C16-02`
- **Status:** Proposed
- **Component:** [C16 Constraints](../spec/components/C16_user_constraints_policy_engine.md)
- **Owning Spec Section:** [`ADR-C16-02` — Mandatory `PolicySet` Parameter in `tf-kernel::Kernel::new()`](../spec/components/C16_user_constraints_policy_engine.md#adr-c16-02--mandatory-policyset-parameter-in-tf-kernelkernelnew)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Optional policy middleware in `api-gateway` gets skipped by backtest runners, optimizers, and internal strategy loops, causing research-to-live divergence.
- **Decision:** Require a validated `PolicySet` directly in `C09::Kernel::new()` (alongside `CertCache`, `&WatchdogShmRegion`, `Arc<RulesSnapshot>`, and `SpanSnapshot`) and run `Strictest-Wins` inside the pure deterministic loop at Stage 8 (`< 5 µs`).
- **Alternatives Considered:** API-gateway-only policy enforcement (rejected: breaks backtest/discovery parity).
- **Consequences:** Compile-time guarantee that Backtest, Optimization, Paper, and Live enforce the exact same personal constitution.
