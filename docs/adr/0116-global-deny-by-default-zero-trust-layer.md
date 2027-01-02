# ADR-0116: Global Deny-by-Default Zero-Trust Layer

- **Original ID:** `ADR-C27-01`
- **Status:** Not stated in source register (Phase 5 Control Plane register entry)
- **Component:** [C27 Global Auth](../spec/components/C27_global_auth_sessions_and_zero_trust_perimeter.md)
- **Source Register:** [CP_03 — Phase 5 Control Plane 20-ADR & 6-RFC Register](../spec/subspecs/CP_03_20_adr_and_6_rfc_register.md#1-architecture-decision-records-adr-c24c27-0105)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Register Entry (Verbatim)

| ID | Title | Decision Summary |
|---|---|---|
| `ADR-C27-01` | Global Deny-by-Default Zero-Trust Layer | Wraps every gateway and Caddy ingress route behind `zero_trust` / `forward_auth`, enforced statically by `ARCH-15`. |

## Decision Summary

Wraps every gateway and Caddy ingress route behind `zero_trust` / `forward_auth`, enforced statically by `ARCH-15`.
