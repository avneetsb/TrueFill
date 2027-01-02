# ADR-0092: Dedicated `C23` Data Analytics & 4-Stage Fail-Closed Readiness Gate Component (`crates/tf-analytics`)

- **Original ID:** `ADR-C23-01`
- **Status:** Proposed
- **Component:** [C23 Analytics](../spec/components/C23_data_analytics_and_readiness.md)
- **Owning Spec Section:** [`ADR-C23-01` — Dedicated `C23` Data Analytics & 4-Stage Fail-Closed Readiness Gate Component (`crates/tf-analytics`)](../spec/components/C23_data_analytics_and_readiness.md#adr-c23-01--dedicated-c23-data-analytics--4-stage-fail-closed-readiness-gate-component-cratestf-analytics)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Status:** Accepted (v1)
- **Context:** Data quality checks were previously scattered across C13 ingestor logs, C05 pre-training asserts, and C18 live checklists, leaving no single source of truth for whether data was healthy across backtesting, ML training, paper, and live trading.
- **Decision:** Create dedicated component **`C23`** (`crates/tf-analytics`, `#![forbid(unsafe_code)]`, `20` safe + `2` unsafe = `22` total workspace crates) owning coverage rollups, gap classification, option-chain health, `Float16` saturation checks, and 4 independent fail-closed readiness gates persisted in `m0022`.
- **Alternatives Considered:** (1) Embed ad-hoc checks inside UI backend handlers (rejected: C04/C05/C17/C18 headless workers need deterministic gates). (2) Fold analytics inside `tf-lakehouse` (rejected: couples write-path ingestion with read-only governance auditing).
- **Consequences:** Single fail-closed readiness contract across every TrueFill consumer with minimal coupling.
