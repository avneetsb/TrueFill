# ADR-0077: Cryptographically Signed 283-Byte Canonical Certificates Over Mutable DB Flags

- **Original ID:** `ADR-C18-01`
- **Status:** Proposed
- **Component:** [C18 Gates](../spec/components/C18_lifecycle_broker_approval_gates.md)
- **Owning Spec Section:** [`ADR-C18-01` — Cryptographically Signed 283-Byte Canonical Certificates Over Mutable DB Flags](../spec/components/C18_lifecycle_broker_approval_gates.md#adr-c18-01--cryptographically-signed-283-byte-canonical-certificates-over-mutable-db-flags)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** Boolean `is_live` columns are vulnerable to migration scripts, parameter hot-fixes, stale model files, or accidental SQL edits.
- **Decision:** Require OpenBao Transit Ed25519 signatures (`transit/keys/truefill-cert-signer`) over a fixed-length 283-byte big-endian canonical payload (`b"TRUEFILL-CERT-V1"`) pinned to exact `(strategy_id, broker_account_id, stage, strategy_ir_hash, ml_model_hash, position_mgmt_hash, kernel_version, caps, expiry)` verified strictly inside C09 (`< 200 ns`), backed by `PromotionDossier` provenance (`dataset_snapshot_hash`, `rules_snapshot_hash`).
- **Alternatives Considered:** Canonical JSON signing (rejected: whitespace/key-ordering/float serialization pitfalls); Postgres boolean column (rejected: zero tamper resistance).
- **Consequences:** Airtight, zero-ambiguity cryptographic enforcement at `< 200 ns` runtime cost.
