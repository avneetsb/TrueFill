# ADR-0078: Asymmetric Authority (Human Gas Pedal, Automatic Brake)

- **Original ID:** `ADR-C18-02`
- **Status:** Proposed
- **Component:** [C18 Gates](../spec/components/C18_lifecycle_broker_approval_gates.md)
- **Owning Spec Section:** [`ADR-C18-02` — Asymmetric Authority (Human Gas Pedal, Automatic Brake)](../spec/components/C18_lifecycle_broker_approval_gates.md#adr-c18-02--asymmetric-authority-human-gas-pedal-automatic-brake)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Requiring human TOTP to *halt* a bleeding strategy adds fatal latency during market crashes; allowing bots to *scale up* risks catastrophic blowups.
- **Decision:** Every upward transition or capital increase requires a machine-verified Dossier + `Human + TOTP` signature; downward transitions (`PROBATION`, `DRAIN_ONLY`, `DEMOTED_TO_SHADOW`) trigger automatically on hard CUSUM, slippage, drawdown, or C10 structural breaches.
- **Alternatives Considered:** Symmetric manual-only governance (rejected: slow emergency response) or fully autonomous scaling (rejected: unacceptable capital risk).
- **Consequences:** Maximum speed for capital protection paired with deliberate human judgment for risk expansion.
