# ADR-0027: Non-Blocking Automatic Fallback to Base C04 Rules

- **Original ID:** `ADR-C05-02`
- **Status:** Proposed
- **Component:** [C05 ML](../spec/components/C05_strategy_ml_runtime_management.md)
- **Owning Spec Section:** [`ADR-C05-02` — Non-Blocking Automatic Fallback to Base C04 Rules](../spec/components/C05_strategy_ml_runtime_management.md#adr-c05-02--non-blocking-automatic-fallback-to-base-c04-rules)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** ML overlays degrade faster than structural price/options rules during sudden policy or macro shocks.
- **Decision:** Keep the underlying C04 base strategy active as an automatic zero-ML safety fallback on timeout (`> 5_000 µs` recorded as `KernelEvent::Timer(MlTimeout)` in C09 WAL), crash, hash mismatch, PSI `>= 0.25`, or Brier degradation `>= +0.05`.
- **Alternatives Considered:** Hard-halting the entire strategy on any ML fault (available strictly as an opt-in `ml_required = true` flag, not default).
- **Consequences:** Preserves orderly trade management and stop-loss protection during unexpected model failures while alerting the operator on `tf.ml.drift.alert` and `tf.alerts.emit.p1`.
