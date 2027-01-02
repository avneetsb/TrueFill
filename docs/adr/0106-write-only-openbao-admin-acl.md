# ADR-0106: Write-Only OpenBao Admin ACL

- **Original ID:** `ADR-C25-01`
- **Status:** Not stated in source register (Phase 5 Control Plane register entry)
- **Component:** [C25 Secret Vault](../spec/components/C25_openbao_secret_vault_control_center.md)
- **Source Register:** [CP_03 — Phase 5 Control Plane 20-ADR & 6-RFC Register](../spec/subspecs/CP_03_20_adr_and_6_rfc_register.md#1-architecture-decision-records-adr-c24c27-0105)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Register Entry (Verbatim)

| ID | Title | Decision Summary |
|---|---|---|
| `ADR-C25-01` | Write-Only OpenBao Admin ACL | `vault-admin.hcl` grants `create/update/patch` on `secret/data/truefill/*` with zero `read` capability and denies `transit/export/*`. |

## Decision Summary

`vault-admin.hcl` grants `create/update/patch` on `secret/data/truefill/*` with zero `read` capability and denies `transit/export/*`.
