# ADR-0090: Position/Cert-Pinned Anti-Churn Hysteresis Guard (`RACE-20`)

- **Original ID:** `ADR-C22-02`
- **Status:** Proposed
- **Component:** [C22 Screener](../spec/components/C22_autonomous_instrument_screener.md)
- **Owning Spec Section:** [`ADR-C22-02` — Position/Cert-Pinned Anti-Churn Hysteresis Guard (`RACE-20`)](../spec/components/C22_autonomous_instrument_screener.md#adr-c22-02--positioncert-pinned-anti-churn-hysteresis-guard-race-20)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Naive daily top-N ranking flips borderline symbols every week, fragmenting L5 history and risking blind live positions if a symbol exits top-25 mid-trade.
- **Decision:** Require `>= 7_000 bps` to enter, `< 5_800 bps` for `>= 10` consecutive trading days to exit, and hard-pin any underlying with `OPEN_POSITION`, `ACTIVE_CERT`, `PAPER_SHADOW`, or `OPERATOR_PIN` inside `PENDING_DEMOTION` until flat and retired.
- **Alternatives Considered:** (1) Immediate daily rank-swap (rejected: severe subscription churn and live-risk blindness). (2) Manual unsubscribe confirmations (rejected: violates `<= 15 min/day` solo ops target).
- **Consequences:** Zero orphaned live feeds (`RACE-20`) and stable continuous L5 datasets for backtesting.
