# ADR-0112: Hard `<= 1.28 GB` Observability Cap

- **Original ID:** `ADR-C26-02`
- **Status:** Not stated in source register (Phase 5 Control Plane register entry)
- **Component:** [C26 Observability](../spec/components/C26_unified_observability_logs_and_monitoring.md)
- **Source Register:** [CP_03 — Phase 5 Control Plane 20-ADR & 6-RFC Register](../spec/subspecs/CP_03_20_adr_and_6_rfc_register.md#1-architecture-decision-records-adr-c24c27-0105)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Register Entry (Verbatim)

| ID | Title | Decision Summary |
|---|---|---|
| `ADR-C26-02` | Hard `<= 1.28 GB` Observability Cap | Enforces Prometheus `512MB/14d`, NATS `256 MiB`, Zstd-19 archive `256 MiB`, Tempo `168h` statically in `crates/arch-tests`. |

## Decision Summary

Enforces Prometheus `512MB/14d`, NATS `256 MiB`, Zstd-19 archive `256 MiB`, Tempo `168h` statically in `crates/arch-tests`.
