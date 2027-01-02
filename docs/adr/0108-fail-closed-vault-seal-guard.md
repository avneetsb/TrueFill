# ADR-0108: Fail-Closed Vault Seal Guard

- **Original ID:** `ADR-C25-03`
- **Status:** Not stated in source register (Phase 5 Control Plane register entry)
- **Component:** [C25 Secret Vault](../spec/components/C25_openbao_secret_vault_control_center.md)
- **Source Register:** [CP_03 — Phase 5 Control Plane 20-ADR & 6-RFC Register](../spec/subspecs/CP_03_20_adr_and_6_rfc_register.md#1-architecture-decision-records-adr-c24c27-0105)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Register Entry (Verbatim)

| ID | Title | Decision Summary |
|---|---|---|
| `ADR-C25-03` | Fail-Closed Vault Seal Guard | `POST /api/v1/vault/seal` returns `409 OPEN_POSITIONS_EXIST` while live positions exist unless forced after C19 Emergency Stop. |

## Decision Summary

`POST /api/v1/vault/seal` returns `409 OPEN_POSITIONS_EXIST` while live positions exist unless forced after C19 Emergency Stop.
