# C24 — Broker Integration Hub & Unified Auth Console

## 1. Mission & Boundary
C24 provides a single-owner, write-only broker onboarding, daily OAuth/CAPTCHA renewal, read-only 8-point capability verification, and SEBI static egress IP verification console (`15 · Broker Hub`, route `/brokers`, shortcut `g b`) across TrueFill's three Indian brokers:
- **Dhan (`dhan`)**: F&O Primary (`NSE`, `NFO`, `BSE`)
- **Zerodha Kite (`zerodha`)**: Equity Primary (`NSE`, `BSE`)
- **Fyers (`fyers`)**: Redundant Failover & MCX Commodities (`NSE`, `NFO`, `MCX`)

All outbound broker REST traffic routes strictly through Envoy (`egress:3128`) using `app-pools::HttpClientPool` (`ARCH-05`). Zero order-placement endpoints exist in C24 (`ARCH-14`).

## 2. Architecture & Data Flow

```mermaid
flowchart LR
  UI["15 Broker Hub UI (/brokers)"] --> GW["api-gateway (/api/v1/brokers/*)"]
  GW --> C25["C25 OpenBaoAdminClient (write-only PATCH)"]
  GW --> PG["PostgreSQL m0025 (metadata only, < 3.0 MB/yr)"]
  GW --> Envoy["Envoy Static IP Egress (:3128)"]
  GW -- "tf.broker.auth.updated.{slug} (kv_version only)" --> NATS["NATS JetStream"]
  NATS --> MI["market-ingestor (ArcSwap zero-restart token reload)"]
  MI -- "live.hcl read-only" --> Vault["OpenBao KV v2"]
```

## 3. PostgreSQL Schema (`m0025` + `m0033_tf_broker_hub_hardening.rs`, `< 3.0 MB/yr`)
- Additive columns on `broker_accounts` (zero breaking change to `m0008`): `provider_slug`, `display_name`, `execution_mode` (`PAPER|LIVE_DISABLED|LIVE_ARMED`), `vault_kv_version`, `credentials_masked_json`, `client_id_masked`, `token_issued_at`, `token_expires_at`, `auth_state`, `last_probe_status`, `last_probe_at`, `static_ip_verified`.
- Hardening migration `m0033_tf_broker_hub_hardening.rs` adds 10 non-secret operational columns on `broker_accounts` (incl. `sebi_algo_id`, `backfill_paused`, `order_tag_echo_ok`, `rate_limit_used_pct`, `rate_limit_strikes`, `cash_ratio_bps`), 3 probe metadata columns on `broker_capability_probes`, expands `vault_secret_path` CHECK (`secret/truefill/broker/brokers/%` OR `secret/truefill/brokers/%`), adds immutable trigger `trg_broker_auth_audit_events_immutable`, and adds lookup indexes.
- `BrokerHubPgRepository` (`crates/tf-brokers/src/hub/pg_store.rs`) hydrates `api-gateway` on boot and persists OAuth state consumption, credential metadata, probe snapshots, and live open-position counts for `409 OPEN_POSITIONS_EXIST`.
- `broker_oauth_states` (`300 s` single-use `SHA-256(state_nonce)` + AEAD-encrypted PKCE verifier).
- `broker_capability_probes` (8-point read-only probe snapshots; exact integer `Paise(i64)` margins and per-check `latency_ms`).
- `broker_egress_ip_checks` (dual-source `api.ipify.org` + `ifconfig.me/ip` consensus against configured `SEBI_STATIC_IPV4`).
- `broker_auth_audit_events` (append-only `REVOKE UPDATE, DELETE`; `REVOKE ALL` from `tf_autofactory_ro` and `tf_research_ro`).

## 4. OpenBao Policy (`broker-hub-writer.hcl`), API Surface & Live Consumers
- `infra/openbao/policies/broker-hub-writer.hcl` permits `create`, `update`, `patch`, `delete` on `secret/data/truefill/brokers/*` (strictly NO `read`) and `read`, `list` on `secret/metadata/truefill/brokers/*`.
- `infra/openbao/policies/paper.hcl` explicitly denies both `secret/truefill/brokers/*` and `secret/data/truefill/brokers/*`.
- `infra/egress/envoy.yaml` allowlists `api.ipify.org` and `ifconfig.me` (`:443`) while preserving `default_deny` `status: 403`.
- OpenAPI endpoints under `/api/v1/brokers/*` — including `POST /api/v1/brokers/{id}/dry-run`, `POST /api/v1/brokers/{id}/backfill-pause`, and Dhan `tokenId` OAuth callback support — plus real WebSocket `GET /ws/v1/brokers/auth-events` with CSWSH `Origin` validation (`403 ERR_WS_ORIGIN_DENIED`).
- Gated by C27 `RequireOperatorSession` and `X-TOTP-Code` step-up on credential writes, live mode promotion (`412 VAULT_DEV_MEMORY_ONLY` guard), and wipes (`409 OPEN_POSITIONS_EXIST` fail-closed guard).
- Concurrency (`RACE-27`): Valkey/process mutex serializing concurrent OAuth initiations per broker account.
- `services/market-ingestor` runs `OpenBaoLiveTokenFetcher` subscribing to `tf.broker.auth.updated.*` / `wiped.*` and a 5-min SEBI static-IP watchdog.
- `bins/tf-cli/src/brokers.rs` supports `--gateway-url` (`TRUEFILL_GATEWAY_URL`) and `--offline` flags with zero secret CLI arguments.

## 5. Related Documents
- [C25 OpenBao Secret Vault Control Center](C25_openbao_secret_vault_control_center.md)
- [C27 Global Auth & Zero-Trust Perimeter](C27_global_auth_sessions_and_zero_trust_perimeter.md)
- [CP_01 Architecture, ER Schema & Async Eventing](../subspecs/CP_01_architecture_er_schema_and_async_eventing.md)
- [CP_03 20-ADR & 6-RFC Register](../subspecs/CP_03_20_adr_and_6_rfc_register.md)
