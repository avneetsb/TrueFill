# ADR-0031: Asymmetric BOCPD Shock Bypass (Fast Brake, Slow Gas Pedal)

- **Original ID:** `ADR-C06-02`
- **Status:** Proposed
- **Component:** [C06 Regime](../spec/components/C06_market_regime_engine.md)
- **Owning Spec Section:** [`ADR-C06-02` — Asymmetric BOCPD Shock Bypass (Fast Brake, Slow Gas Pedal)](../spec/components/C06_market_regime_engine.md#adr-c06-02--asymmetric-bocpd-shock-bypass-fast-brake-slow-gas-pedal)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Enforcing a symmetric 15-minute dwell timer during a flash crash or sudden policy announcement exposes short-option and leveraged futures portfolios to catastrophic tail drawdowns.
- **Decision:** Permit `changepoint_prob >= 0.85` to bypass all dwell timers **strictly for de-risking** (`DeploymentDirective::DrainOnly` / `HaltedHedge`), while retaining full dwell + `0.70` probability confirmation for ramping capital up.
- **Alternatives Considered:** Symmetric short dwell (`2m`) for all switches (rejected: causes massive re-entry whipsaw).
- **Consequences:** Seconds-fast crash defense without sacrificing calm-market stability.
