# ADR-0030: Probabilistic Forward-Only Vectors + Hysteresis Over Binary Regime Rules

- **Original ID:** `ADR-C06-01`
- **Status:** Proposed
- **Component:** [C06 Regime](../spec/components/C06_market_regime_engine.md)
- **Owning Spec Section:** [`ADR-C06-01` — Probabilistic Forward-Only Vectors + Hysteresis Over Binary Regime Rules](../spec/components/C06_market_regime_engine.md#adr-c06-01--probabilistic-forward-only-vectors--hysteresis-over-binary-regime-rules)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Hard threshold switches (`ADX > 25`, `VIX > 20`) flip violently on boundary ticks, causing excessive switching slippage, fees, and broken multi-leg option structures.
- **Decision:** Model Macro (6-state) and Intraday (4-state) regimes via continuous forward-filtered Student-t HMM + BOCPD probability vectors guarded by `0.70/0.45` hysteresis bands, `15m/1d` dwell timers, and `DeploymentDirective::DrainOnly` transitions.
- **Alternatives Considered:** Rule-based ADX/VIX regime classifier (rejected: brittle, whipsaw-prone, poor shock response).
- **Consequences:** Smooth capital rotation, drastically lower turnover, and bit-identical causal backtest-to-live replay.
