# ADR-0114: Allowlisted `PromQueryId` + Valkey Fallback

- **Original ID:** `ADR-C26-04`
- **Status:** Not stated in source register (Phase 5 Control Plane register entry)
- **Component:** [C26 Observability](../spec/components/C26_unified_observability_logs_and_monitoring.md)
- **Source Register:** [CP_03 — Phase 5 Control Plane 20-ADR & 6-RFC Register](../spec/subspecs/CP_03_20_adr_and_6_rfc_register.md#1-architecture-decision-records-adr-c24c27-0105)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Register Entry (Verbatim)

| ID | Title | Decision Summary |
|---|---|---|
| `ADR-C26-04` | Allowlisted `PromQueryId` + Valkey Fallback | Eliminates PromQL injection/OOM and degrades cleanly (`degraded: true`) when `--profile obs` is stopped. |

## Decision Summary

Eliminates PromQL injection/OOM and degrades cleanly (`degraded: true`) when `--profile obs` is stopped.
