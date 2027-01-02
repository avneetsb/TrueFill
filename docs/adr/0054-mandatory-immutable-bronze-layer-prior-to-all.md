# ADR-0054: Mandatory Immutable Bronze Layer Prior to All Transformations

- **Original ID:** `ADR-C13-02`
- **Status:** Proposed
- **Component:** [C13 Lakehouse](../spec/components/C13_medallion_data_pipeline.md)
- **Owning Spec Section:** [`ADR-C13-02` — Mandatory Immutable Bronze Layer Prior to All Transformations](../spec/components/C13_medallion_data_pipeline.md#adr-c13-02--mandatory-immutable-bronze-layer-prior-to-all-transformations)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Broker binary schemas evolve and parser bugs happen in production. Discarding raw frames after decoding means historical market data is permanently damaged and cannot be repaired.
- **Decision:** Persist untouched raw broker binary WS frames (`.bin.zst`), raw REST payloads, and raw NSE/BSE/MCX exchange downloads into an append-only Bronze layer before running any Silver parser or quality filter.
- **Alternatives Considered:** (1) Persist cleaned Silver `TickL5` only — rejected (any decoder bug corrupts historical archives irrecoverably).
- **Quantified Consequences:** Adds `~1.5–2.5 GiB/month` compressed NVMe usage while guaranteeing 100% deterministic re-parseability of every historical session forever.
- **Reversibility:** High — Bronze archival is decoupled via an independent NATS consumer.
