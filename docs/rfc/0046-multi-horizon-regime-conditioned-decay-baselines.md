# RFC-0046: Multi-Horizon Regime-Conditioned Decay Baselines

- **Original ID:** `RFC-C18-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C18 Gates](../spec/components/C18_lifecycle_broker_approval_gates.md)
- **Owning Spec Section:** [`RFC-C18-02` — Multi-Horizon Regime-Conditioned Decay Baselines](../spec/components/C18_lifecycle_broker_approval_gates.md#rfc-c18-02--multi-horizon-regime-conditioned-decay-baselines)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Condition CUSUM `(mu_0, sigma_0)` baselines on [C06 Market Regime](../spec/components/C06_market_regime_engine.md) volatility state so a quiet-market strategy sitting out a high-VIX week does not accumulate false decay signals.
