# ADR-0013: Mandatory 11-State FSM with Explicit `Ambiguous` Reconciliation State

- **Original ID:** `ADR-C02-02`
- **Status:** Proposed
- **Component:** [C02 OMS](../spec/components/C02_oms_l5_simulator.md)
- **Owning Spec Section:** [`ADR-C02-02` — Mandatory 11-State FSM with Explicit `Ambiguous` Reconciliation State](../spec/components/C02_oms_l5_simulator.md#adr-c02-02--mandatory-11-state-fsm-with-explicit-ambiguous-reconciliation-state)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Treating an HTTP timeout on `place_order` as a failure and retrying causes catastrophic double positions on Indian brokers when the exchange actually received the first request.
- **Decision:** Make `Ambiguous` a first-class state in `OrderState` with an 18-char bijective `broker_tag` (`TF{mode_1}{epoch_day_5}{shard_2}{seq_8}`) guaranteed to fit inside every Indian broker's 20-char tag cap, forbidding retries until `order_book` reconciliation completes.
- **Alternatives Considered:** Blind retry with exponential backoff (rejected: guaranteed duplicate fills under Indian broker gateway congestion).
- **Consequences:** Adds `1.5–4.5s` resolution latency only during transport failures; delivers mathematically proven `0` duplicate orders.
