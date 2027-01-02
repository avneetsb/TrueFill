# C25 — OpenBao Secret Vault Control Center

## 1. Mission & Boundary
C25 delivers a write-only, zero-plaintext-readback Secret Vault Control Center (`16 · Secret Vault`, route `/vault`, shortcut `g v`) managing OpenBao `2.7.4` lifecycle (`init`, `unseal`, `unseal/reset`, `unseal-usb`, `seal`), USB recovery kit inspection/export (`usb-status`, `recovery-kit/usb`), the 5-domain secret inventory (`broker`, `alerting`, `backup`, `internal`, `tls`), live ACL drift detection & repair (`ARCH-04`), and encrypted USB Raft disaster recovery snapshots (`TFVS01`, `<= 14` files, `<= 10 MiB`, `<= 256 KiB` keyfile cap).

## 2. Lifecycle & Security Flow

```mermaid
flowchart LR
  Op["Solo Operator (C27 + X-TOTP-Code)"] --> GW["api-gateway (/api/v1/vault/* & /ws/v1/vault/status)"]
  GW --> RL["app-resilience RateLimiter (10/min -> 429 + Retry-After)"]
  RL --> Lock["RACE-28 VaultOpLock (409 on contention)"]
  Lock --> Client["app-secrets::OpenBaoAdminClient (HttpClientPool + TLS enforce)"]
  Client --> Vault["OpenBao 2.7.4 (vault-admin.hcl: zero KV readback)"]
  GW --> Snap["TFVS01 Codec (zstd-9 + Argon2id + XChaCha20-Poly1305 + BLAKE3)"]
  Snap -- "atomic .tmp -> fsync -> rename (RACE-32)" --> USB["Encrypted USB Vault (<= 14 files)"]
```

## 3. PostgreSQL Metadata Schema (`m0026_tf_vault_manager.rs` + `m0034_tf_vault_hardening.rs`, `< 1.5 MB/yr`)
- `vault_secret_catalog_meta` (8 pre-seeded 5-domain entries; masked `••••last4` previews, keyed HMAC fingerprints, and `m0034` additive JSONB `field_masks`, `version_history`, and secret-rejected `non_secret_meta`; zero secret columns).
- `vault_lifecycle_events` (append-only `REVOKE UPDATE, DELETE` + `m0034` immutability trigger `tf_forbid_vault_lifecycle_events_mutation()` / `trg_vault_lifecycle_events_immutable`, sequence grant `vault_lifecycle_events_event_id_seq`, and `idx_vault_lifecycle_events_action_created`).
- `vault_snapshot_runs` (`usb_vault | local_staging`, BLAKE3 hex, `xchacha20poly1305`, plus `m0034` `pruned_count INT`).
- Explicit `REVOKE ALL` from `tf_autofactory_ro` and `tf_research_ro`.

## 4. API Surface & Real-Time Stream
- Lifecycle: `GET /api/v1/vault/health`, `POST /api/v1/vault/initialize` (`X-TOTP-Code`, one-time `SecretString` `root_token` + 3-of-2 shares), `POST /api/v1/vault/unseal` (rate-limited `10/min`), `POST /api/v1/vault/unseal/reset`, `POST /api/v1/vault/unseal-usb` (rate-limited `10/min`, `<= 256 KiB` cap), `POST /api/v1/vault/seal` (`409 OPEN_POSITIONS_EXIST` unless `force_after_emergency_stop=true`).
- Inventory & health: `GET /api/v1/vault/secrets`, `PUT /api/v1/vault/secrets/{id}`, `GET /api/v1/vault/secrets/{id}/versions`, `POST /api/v1/vault/secrets/{id}/rollback`, `POST /api/v1/vault/secrets/{id}/test`, `POST /api/v1/vault/secrets/test-all`.
- Policy & audit: `GET /api/v1/vault/policies`, `POST /api/v1/vault/policies/repair` (`X-TOTP-Code`), `GET /api/v1/vault/audit-events`.
- Snapshots & USB recovery: `GET /api/v1/vault/snapshots`, `POST /api/v1/vault/snapshots` (`X-TOTP-Code`), `POST /api/v1/vault/snapshots/{id}/verify` (rate-limited `10/min`, path-traversal safe), `GET /api/v1/vault/usb-status`, `POST /api/v1/vault/recovery-kit/usb` (`X-TOTP-Code`, RAM-only `TFVS01` bundle).
- WebSocket: `GET /ws/v1/vault/status` enforces CSWSH `Origin` validation (`403 ERR_CSWSH_ORIGIN`), broadcasts live health/catalog/policy/snapshot updates, and disconnects immediately on session revocation.
- Every Vault HTTP response sets `Cache-Control: no-store`.

## 5. OpenBao Policy (`vault-admin.hcl`), Docker & Guards
- `infra/openbao/policies/vault-admin.hcl` grants `create`, `update`, `patch` on `secret/data/truefill/*` with **zero `read` capability**, `sys/seal-status` (`read`), write-only rollback (`secret/delete/truefill/*`), `transit/keys/truefill-cert-signer` (`read`), `transit/verify/truefill-cert-signer` (`update`), and explicitly denies `transit/export/*` and `sys/raw/*` (`ADR-C25-01`).
- `infra/openbao/policies/autofactory.hcl` explicitly denies `secret/data/truefill/*`, `secret/truefill/c01/*`, `secret/data/truefill/c01/*`, `secret/data/truefill/brokers/*`, `transit/*`, `transit/keys/truefill-cert-signer`, and `transit/sign/truefill-cert-signer`.
- `infra/openbao/policies/live.hcl` grants read-only `secret/data/truefill/brokers/*`.
- `compose.yaml` and `compose.prod.yaml` drop `ALL` caps on OpenBao, mount `./infra/openbao/policies:/openbao/policies:ro`, set `BAO_ADDR`, accept `bao status` exit `0` or `2` (sealed), mount `blobs_data:/data/blobs` into `event-worker`, and pass `VAULT_SNAPSHOT_DIR` + `VAULT_USB_MOUNT_DIR`.
- `infra/openbao/init.sh` and `scripts/init-openbao-prod.sh` default to 3-of-2 shares, enable `transit` + non-exportable `ed25519` `truefill-cert-signer`, install all 7 canonical ACL policies, and support `--provision-vault-admin-token`.
- `POST /api/v1/vault/seal` fails closed (`409 OPEN_POSITIONS_EXIST`) whenever C02 OMS reports open positions unless `force_after_emergency_stop=true` after C19 Emergency Stop.
- `event-worker` schedules `sys-vault-usb-backup` (`VAULT_BACKUP_CRON_UTC`, `02:15 IST`) and `sys-vault-hygiene-audit` (`VAULT_HYGIENE_CRON_UTC`, `08:35 IST`) with live `P0`/`P2` `Notifier` alerts.
- `tf-cli vault` uses stdin-only secret prompts (zero secret/share/root-token CLI flags) and supports `repair-policies`.

## 6. Related Documents
- [C24 Broker Integration Hub](C24_broker_integration_hub_and_auth_console.md)
- [C27 Global Auth & Zero-Trust Perimeter](C27_global_auth_sessions_and_zero_trust_perimeter.md)
- [CP_01 Architecture, ER Schema & Async Eventing](../subspecs/CP_01_architecture_er_schema_and_async_eventing.md)
- [CP_03 20-ADR & 6-RFC Register](../subspecs/CP_03_20_adr_and_6_rfc_register.md)
