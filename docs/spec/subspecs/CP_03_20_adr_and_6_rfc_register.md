# CP_03 — Phase 5 Control Plane 20-ADR & 6-RFC Register

## 1. Architecture Decision Records (`ADR-C24..C27-01..05`)

| ID | Title | Decision Summary |
|---|---|---|
| `ADR-C24-01` | Metadata-Driven Broker Catalog | Declarative `BrokerDescriptor` registry (`dhan`, `zerodha`, `fyers`) eliminates wizard UI rewrites for new Indian brokers. |
| `ADR-C24-02` | Additive `broker_accounts` Schema | Extends `m0008` `broker_accounts` with 12 additive non-secret columns instead of duplicating account tables. |
| `ADR-C24-03` | Zero-Token NATS Hot-Reload | Publishes only `kv_version` on `tf.broker.auth.updated.{slug}`; `market-ingestor` fetches fresh tokens from OpenBao into `ArcSwap`. |
| `ADR-C24-04` | Dual-Source SEBI Static IP Consensus | Requires two independent IP echo services via Envoy `:3128` to match `SEBI_STATIC_IPV4` before marking `HG-02` green. |
| `ADR-C24-05` | Read-Only Probe & Wipe Open-Pos Guard | Strictly GET-only 8-point probes (`Paise(i64)` money); blocks credential wipe (`409`) whenever C02 has open positions. |
| `ADR-C25-01` | Write-Only OpenBao Admin ACL | `vault-admin.hcl` grants `create/update/patch` on `secret/data/truefill/*` with zero `read` capability and denies `transit/export/*`. |
| `ADR-C25-02` | `TFVS01` Encrypted USB Raft Snapshots | `zstd(9) + Argon2id + XChaCha20-Poly1305 + BLAKE3`, atomic `.tmp -> fsync -> rename`, capped at `<= 14` files (`<= 10 MB`). |
| `ADR-C25-03` | Fail-Closed Vault Seal Guard | `POST /api/v1/vault/seal` returns `409 OPEN_POSITIONS_EXIST` while live positions exist unless forced after C19 Emergency Stop. |
| `ADR-C25-04` | Live `ARCH-04` Policy Drift P0 Alarm | Audits all 7 OpenBao policies against canonical hashes and fires `C12` `P0` if `autofactory` gains any unauthorized capability. |
| `ADR-C25-05` | Block `LIVE_ARMED` on Dev-Memory Vault | Returns `412 VAULT_DEV_MEMORY_ONLY` whenever OpenBao runs on ephemeral in-memory storage. |
| `ADR-C26-01` | Bounded NATS `TF_LOGS` Over Loki/Promtail | Replaces Loki/Promtail with `ScrubbedNatsLogLayer` -> NATS `TF_LOGS` (`256 MiB / 7d`) + `150 ms` batched WebSockets. |
| `ADR-C26-02` | Hard `<= 1.28 GB` Observability Cap | Enforces Prometheus `512MB/14d`, NATS `256 MiB`, Zstd-19 archive `256 MiB`, Tempo `168h` statically in `crates/arch-tests`. |
| `ADR-C26-03` | Offline Zstd-19 Rolling Log Archive | Compresses hourly batches in `event-worker` at Zstd level 19 with idempotent hourly trimming (`<= 256 MiB` / `14d`). |
| `ADR-C26-04` | Allowlisted `PromQueryId` + Valkey Fallback | Eliminates PromQL injection/OOM and degrades cleanly (`degraded: true`) when `--profile obs` is stopped. |
| `ADR-C26-05` | Dual-Scrubbed Support Bundle & P0 Non-Silence | Double-passes `<= 10 MiB` bundles through `C12` `SecretScrubber`; hard-blocks silencing `P0` alerts (`403`). |
| `ADR-C27-01` | Global Deny-by-Default Zero-Trust Layer | Wraps every gateway and Caddy ingress route behind `zero_trust` / `forward_auth`, enforced statically by `ARCH-15`. |
| `ADR-C27-02` | Vault-Independent Operator Authentication | Stores Argon2id password + `XChaCha20-Poly1305` TOTP secret in PG `m0028` keyed by `AUTH_SIGNING_KEY` to eliminate reboot deadlocks. |
| `ADR-C27-03` | Rotating Dual-Cookie Sessions + `RACE-30` | `15 m` `tf_access` + `12 h` `tf_refresh` + `tf_csrf` with `5 s` multi-tab grace and full `family_id` revocation on later replay. |
| `ADR-C27-04` | Strictly Read-Only Scoped API Keys | `tf_ak_*` tokens represent only 5 read scopes (`read:overview/logs/metrics/portfolio/tax`); mutations always require browser + TOTP. |
| `ADR-C27-05` | Unified `ui_operator_preferences` Binding | Links existing `m0020` `ui_operator_preferences` (incl. Okabe-Ito `colorblind_palette`) directly to `operator_accounts.operator_id`. |

## 2. Control Plane RFCs (`RFC-CP-01..06`)
- `RFC-CP-01`: Zero-Trust Caddy `forward_auth` & Grafana Auth-Proxy Single Sign-On Protocol.
- `RFC-CP-02`: `TFVS01` Binary Encrypted Raft Snapshot Envelope & `RACE-32` Atomic USB Protocol.
- `RFC-CP-03`: 300-Second Single-Use PKCE OAuth + CAPTCHA Manual Redirect Fallback & `RACE-27` Mutex.
- `RFC-CP-04`: Non-Blocking `ScrubbedNatsLogLayer` (`RACE-29`) & `150 ms` Batched Log WebSocket Framing.
- `RFC-CP-05`: Pure-Rust COSE ES256/EdDSA WebAuthn Passkey Ceremony (`0` `openssl-sys`).
- `RFC-CP-06`: Integrated `C23` Stage-4 Live Readiness Control-Plane Verification Contract.

## 3. Cross-Reference
- [Master ADR & RFC Index](../../adr/ADR_RFC_INDEX.md)

## 4. Extracted Record Files

Each register entry above is also published as a standalone record file:

- `ADR-C24-01` → [ADR-0101: Metadata-Driven Broker Catalog](../../adr/0101-metadata-driven-broker-catalog.md)
- `ADR-C24-02` → [ADR-0102: Additive `broker_accounts` Schema](../../adr/0102-additive-broker-accounts-schema.md)
- `ADR-C24-03` → [ADR-0103: Zero-Token NATS Hot-Reload](../../adr/0103-zero-token-nats-hot-reload.md)
- `ADR-C24-04` → [ADR-0104: Dual-Source SEBI Static IP Consensus](../../adr/0104-dual-source-sebi-static-ip-consensus.md)
- `ADR-C24-05` → [ADR-0105: Read-Only Probe & Wipe Open-Pos Guard](../../adr/0105-read-only-probe-and-wipe-open-pos-guard.md)
- `ADR-C25-01` → [ADR-0106: Write-Only OpenBao Admin ACL](../../adr/0106-write-only-openbao-admin-acl.md)
- `ADR-C25-02` → [ADR-0107: `TFVS01` Encrypted USB Raft Snapshots](../../adr/0107-tfvs01-encrypted-usb-raft-snapshots.md)
- `ADR-C25-03` → [ADR-0108: Fail-Closed Vault Seal Guard](../../adr/0108-fail-closed-vault-seal-guard.md)
- `ADR-C25-04` → [ADR-0109: Live `ARCH-04` Policy Drift P0 Alarm](../../adr/0109-live-arch-04-policy-drift-p0-alarm.md)
- `ADR-C25-05` → [ADR-0110: Block `LIVE_ARMED` on Dev-Memory Vault](../../adr/0110-block-live-armed-on-dev-memory-vault.md)
- `ADR-C26-01` → [ADR-0111: Bounded NATS `TF_LOGS` Over Loki/Promtail](../../adr/0111-bounded-nats-tf-logs-over-loki-promtail.md)
- `ADR-C26-02` → [ADR-0112: Hard `<= 1.28 GB` Observability Cap](../../adr/0112-hard-1-28-gb-observability-cap.md)
- `ADR-C26-03` → [ADR-0113: Offline Zstd-19 Rolling Log Archive](../../adr/0113-offline-zstd-19-rolling-log-archive.md)
- `ADR-C26-04` → [ADR-0114: Allowlisted `PromQueryId` + Valkey Fallback](../../adr/0114-allowlisted-promqueryid-plus-valkey-fallback.md)
- `ADR-C26-05` → [ADR-0115: Dual-Scrubbed Support Bundle & P0 Non-Silence](../../adr/0115-dual-scrubbed-support-bundle-and-p0-non-silence.md)
- `ADR-C27-01` → [ADR-0116: Global Deny-by-Default Zero-Trust Layer](../../adr/0116-global-deny-by-default-zero-trust-layer.md)
- `ADR-C27-02` → [ADR-0117: Vault-Independent Operator Authentication](../../adr/0117-vault-independent-operator-authentication.md)
- `ADR-C27-03` → [ADR-0118: Rotating Dual-Cookie Sessions + `RACE-30`](../../adr/0118-rotating-dual-cookie-sessions-plus-race-30.md)
- `ADR-C27-04` → [ADR-0119: Strictly Read-Only Scoped API Keys](../../adr/0119-strictly-read-only-scoped-api-keys.md)
- `ADR-C27-05` → [ADR-0120: Unified `ui_operator_preferences` Binding](../../adr/0120-unified-ui-operator-preferences-binding.md)
- `RFC-CP-01` → [RFC-0060: Zero-Trust Caddy `forward_auth` & Grafana Auth-Proxy Single Sign-On Protocol](../../rfc/0060-zero-trust-caddy-forward-auth-and-grafana-auth-proxy-single.md)
- `RFC-CP-02` → [RFC-0061: `TFVS01` Binary Encrypted Raft Snapshot Envelope & `RACE-32` Atomic USB Protocol](../../rfc/0061-tfvs01-binary-encrypted-raft-snapshot-envelope-and-race-32.md)
- `RFC-CP-03` → [RFC-0062: 300-Second Single-Use PKCE OAuth + CAPTCHA Manual Redirect Fallback & `RACE-27` Mutex](../../rfc/0062-300-second-single-use-pkce-oauth-plus-captcha-manual.md)
- `RFC-CP-04` → [RFC-0063: Non-Blocking `ScrubbedNatsLogLayer` (`RACE-29`) & `150 ms` Batched Log WebSocket Framing](../../rfc/0063-non-blocking-scrubbednatsloglayer-race-29-and-150-ms.md)
- `RFC-CP-05` → [RFC-0064: Pure-Rust COSE ES256/EdDSA WebAuthn Passkey Ceremony (`0` `openssl-sys`)](../../rfc/0064-pure-rust-cose-es256-eddsa-webauthn-passkey-ceremony-0.md)
- `RFC-CP-06` → [RFC-0065: Integrated `C23` Stage-4 Live Readiness Control-Plane Verification Contract](../../rfc/0065-integrated-c23-stage-4-live-readiness-control-plane.md)
