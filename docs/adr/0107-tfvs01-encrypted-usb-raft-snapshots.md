# ADR-0107: `TFVS01` Encrypted USB Raft Snapshots

- **Original ID:** `ADR-C25-02`
- **Status:** Not stated in source register (Phase 5 Control Plane register entry)
- **Component:** [C25 Secret Vault](../spec/components/C25_openbao_secret_vault_control_center.md)
- **Source Register:** [CP_03 — Phase 5 Control Plane 20-ADR & 6-RFC Register](../spec/subspecs/CP_03_20_adr_and_6_rfc_register.md#1-architecture-decision-records-adr-c24c27-0105)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Register Entry (Verbatim)

| ID | Title | Decision Summary |
|---|---|---|
| `ADR-C25-02` | `TFVS01` Encrypted USB Raft Snapshots | `zstd(9) + Argon2id + XChaCha20-Poly1305 + BLAKE3`, atomic `.tmp -> fsync -> rename`, capped at `<= 14` files (`<= 10 MB`). |

## Decision Summary

`zstd(9) + Argon2id + XChaCha20-Poly1305 + BLAKE3`, atomic `.tmp -> fsync -> rename`, capped at `<= 14` files (`<= 10 MB`).
