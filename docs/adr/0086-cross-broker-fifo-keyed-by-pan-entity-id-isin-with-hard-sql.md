# ADR-0086: Cross-Broker FIFO Keyed by `(pan_entity_id, isin)` With Hard SQL `CHECK (mode = 'LIVE')` & `CHECK (is_virtual_netting = FALSE)`

- **Original ID:** `ADR-C21-01`
- **Status:** Proposed
- **Component:** [C21 Tax](../spec/components/C21_indian_itr_tax_accounting.md)
- **Owning Spec Section:** [`ADR-C21-01` — Cross-Broker FIFO Keyed by `(pan_entity_id, isin)` With Hard SQL `CHECK (mode = 'LIVE')` & `CHECK (is_virtual_netting = FALSE)`](../spec/components/C21_indian_itr_tax_accounting.md#adr-c21-01--cross-broker-fifo-keyed-by-pan_entity_id-isin-with-hard-sql-check-mode--live--check-is_virtual_netting--false)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (Pending User Review)
- **Context:** Per-broker tax reports violate Indian FIFO rules whenever the same ISIN is traded across multiple brokers. Meanwhile, TrueFill runs Paper, Shadow, Live, and internal C02 SEBI STP virtual-netting transfers inside the same platform — any accidental leakage of Paper fills or non-exchange STP virtual fills into tax tables would corrupt real tax filings and contract-note reconciliation.
- **Decision:** Enforce a dual barrier (Rust `LiveFillOnly` newtype + PostgreSQL `CHECK (mode = 'LIVE')`, `CHECK (is_virtual_netting = FALSE)`, and `CHECK (broker_id IN (1,2,3))`) and compute Equity Delivery FIFO strictly across all 3 segment-locked brokers per `(pan_entity_id, isin)`.
- **Alternatives Considered:** Summing individual broker tax CSV summaries (rejected: legally inaccurate for cross-broker FIFO and corporate actions); soft boolean `is_paper` or `is_virtual_netting` filter in queries (rejected: easy to forget in an aggregate query).
- **Consequences:** Legally sound multi-broker FIFO with zero possibility of paper, shadow, or STP virtual-netting tax contamination.
