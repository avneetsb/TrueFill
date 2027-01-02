# ADR-0028: In-Process Compiled Rust GBDT Evaluator for Live P-Core Inference

- **Original ID:** `ADR-C05-03`
- **Status:** Proposed
- **Component:** [C05 ML](../spec/components/C05_strategy_ml_runtime_management.md)
- **Owning Spec Section:** [`ADR-C05-03` — In-Process Compiled Rust GBDT Evaluator for Live P-Core Inference](../spec/components/C05_strategy_ml_runtime_management.md#adr-c05-03--in-process-compiled-rust-gbdt-evaluator-for-live-p-core-inference)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Sending RPC/HTTP calls to a separate Python ML server adds 5–20 ms network jitter, serialization overhead, and train/serve feature drift.
- **Decision:** Compile trained GBDT/quantile/hazard ensembles into flat, zero-allocation Rust decision arrays loaded directly inside `trading-engine` (`< 250 µs` p99), reserving `services/ml-service` for offline Metal GPU training and shadow evaluation.
- **Alternatives Considered:** Live gRPC inference calls to Python FastAPI/PyTorch (rejected: violates `< 1 ms` p99 budget and adds failure modes).
- **Consequences:** Deterministic sub-millisecond inference with identical execution in multi-year C09 backtests and live sessions.
