# ADR-0105: Read-Only Probe & Wipe Open-Pos Guard

- **Original ID:** `ADR-C24-05`
- **Status:** Not stated in source register (Phase 5 Control Plane register entry)
- **Component:** [C24 Broker Hub](../spec/components/C24_broker_integration_hub_and_auth_console.md)
- **Source Register:** [CP_03 — Phase 5 Control Plane 20-ADR & 6-RFC Register](../spec/subspecs/CP_03_20_adr_and_6_rfc_register.md#1-architecture-decision-records-adr-c24c27-0105)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Register Entry (Verbatim)

| ID | Title | Decision Summary |
|---|---|---|
| `ADR-C24-05` | Read-Only Probe & Wipe Open-Pos Guard | Strictly GET-only 8-point probes (`Paise(i64)` money); blocks credential wipe (`409`) whenever C02 has open positions. |

## Decision Summary

Strictly GET-only 8-point probes (`Paise(i64)` money); blocks credential wipe (`409`) whenever C02 has open positions.
