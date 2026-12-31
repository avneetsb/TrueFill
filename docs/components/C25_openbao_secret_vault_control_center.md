# C25 — OpenBao Secret Vault Control Center

## 1. Mission & Boundary
C25 delivers a write-only, zero-plaintext-readback Secret Vault Control Center (`16 · Secret Vault`, route `/vault`, shortcut `g v`) managing OpenBao `2.7.4` lifecycle (`init`, `unseal`, `unseal-usb`, `seal`), the 5-domain secret inventory (`broker`, `alerting`, `backup`, `internal`, `tls`), live ACL drift detection & repair (`ARCH-04`), and encrypted USB Raft disaster recovery snapshots (`TFVS01`, `<= 14` files, `<= 10 MB`).

## 2. Lifecycle & Security Flow

```mermaid
flowchart LR
  Op["Solo Operator (C27 + X-TOTP-Code)"] --> GW["api-gateway (/api/v1/vault/*)"]
  GW --> Lock["RACE-28 VaultOpLock (409 on contention)"]
  Lock --> Client["app-secrets::OpenBaoAdminClient (HttpClientPool)"]
  Client --> Vault["OpenBao 2.7.4 (vault-admin.hcl: zero KV readback)"]
  GW --> Snap["TFVS01 Codec (zstd-9 + Argon2id + XChaCha20-Poly1305 + BLAKE3)"]
  Snap -- "atomic .tmp -> fsync -> rename (RACE-32)" --> USB["Encrypted USB Vault (<= 14 files)"]
```

## 3. PostgreSQL Metadata Schema (`m0026_tf_c25_vault_manager.rs`, `< 1.5 MB/yr`)
- `vault_secret_catalog_meta` (8 pre-seeded 5-domain entries; masked `••••last4` previews & keyed HMAC fingerprints; zero secret columns).
- `vault_lifecycle_events` (append-only `REVOKE UPDATE, DELETE`).
- `vault_snapshot_runs` (`usb_vault | local_staging`, BLAKE3 hex, `xchacha20poly1305`).
- Explicit `REVOKE ALL` from `tf_autofactory_ro` and `tf_research_ro`.

## 4. OpenBao Policy (`vault-admin.hcl`) & Guards
- `infra/openbao/policies/vault-admin.hcl` grants `create`, `update`, `patch` on `secret/data/truefill/*` with **zero `read` capability**, and explicitly denies `transit/export/*` and `sys/raw/*` (`ADR-C25-01`).
- `POST /api/v1/vault/seal` fails closed (`409 OPEN_POSITIONS_EXIST`) whenever C02 OMS reports open positions unless `force_after_emergency_stop=true` after C19 Emergency Stop.
- `event-worker` schedules `02:15 IST` nightly encrypted USB Raft snapshots and `08:35 IST` pre-market `ARCH-04` policy drift (`P0`) + 90-day overdue rotation (`P2`) checks.

## 5. Related Documents
- [C24 Broker Integration Hub](C24_broker_integration_hub_and_auth_console.md)
- [C27 Global Auth & Zero-Trust Perimeter](C27_global_auth_sessions_and_zero_trust_perimeter.md)
- [CP_01 Architecture, ER Schema & Async Eventing](subspecs/CP_01_architecture_er_schema_and_async_eventing.md)
- [CP_03 20-ADR & 6-RFC Register](subspecs/CP_03_20_adr_and_6_rfc_register.md)
