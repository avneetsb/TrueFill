# ADR-0115: Dual-Scrubbed Support Bundle & P0 Non-Silence

- **Original ID:** `ADR-C26-05`
- **Status:** Not stated in source register (Phase 5 Control Plane register entry)
- **Component:** [C26 Observability](../spec/components/C26_unified_observability_logs_and_monitoring.md)
- **Source Register:** [CP_03 — Phase 5 Control Plane 20-ADR & 6-RFC Register](../spec/subspecs/CP_03_20_adr_and_6_rfc_register.md#1-architecture-decision-records-adr-c24c27-0105)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Register Entry (Verbatim)

| ID | Title | Decision Summary |
|---|---|---|
| `ADR-C26-05` | Dual-Scrubbed Support Bundle & P0 Non-Silence | Double-passes `<= 10 MiB` bundles through `C12` `SecretScrubber`; hard-blocks silencing `P0` alerts (`403`). |

## Decision Summary

Double-passes `<= 10 MiB` bundles through `C12` `SecretScrubber`; hard-blocks silencing `P0` alerts (`403`).
