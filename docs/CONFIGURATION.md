# TrueFill Configuration

Platform configuration is managed exclusively by `crates/app-config` (`AppConfig`) using `figment` with strict startup validation and automated drift detection against [../.env.example](../.env.example). TrueFill host-adaptive runtime parameters (`TF_*`) are probed automatically into `infra/.env.host-auto` via `tf-cli host detect` (`crates/tf-compute::host_probe`, `ADR-C15-04`).

## Configuration Precedence & Sync Flow

```mermaid
flowchart LR
  Defaults["1. Safe Rust Defaults (AppConfig)"] --> Toml["2. Optional TOML / infra/.env.host-auto"]
  Toml --> EnvFile["3. .env File (Non-Destructive Sync)"]
  EnvFile --> EnvVars["4. Container / launchd Environment Overrides"]
  EnvVars --> OpenBao["5. OpenBao KVv2 Runtime Secrets (secret/truefill/*)"]
  OpenBao --> Validate{"AppConfig::validate()"}
  Validate -- "APP_ENV=production + dev secret" --> Fail["Fail Fast at Boot"]
  Validate -- "Valid" --> Boot["Start Pooled TrueFill Services"]
  Example[".env.example"] -. "cargo factory env-sync" .-> EnvFile
  Example -. "arch-tests check" .-> Defaults
```

## Non-Destructive `.env` Sync

Whenever configuration keys are added to `.env.example` or `AppConfig`:

```bash
make env-sync                     # appends ONLY missing keys; never overwrites local values
cargo factory env-sync --check    # CI-safe drift check (skips missing .env unless --require-env)
cargo factory doctor              # reports .env sync status alongside container health
```

`crates/arch-tests` enforces that every `AppConfig` field and every `${VAR}` referenced by `compose.yaml` and `compose.prod.yaml` is declared in `.env.example`.

## Key Configuration Groups

| Group | Variables | Notes |
|---|---|---|
| **TrueFill Naming** | `PROJECT_NAME=truefill`, `API_GATEWAY_NAME`, `EVENT_WORKER_NAME`, `ML_SERVICE_NAME`, `MIGRATOR_NAME`, `UI_NAME`, `FACTORY_CONTROL_NAME` | Drives `truefill-*` Docker containers, networks, logs, OpenAPI titles & UI header |
| **Network & Egress** | `INGRESS_HTTP_PORT`, `INGRESS_HTTPS_PORT`, `API_GATEWAY_BIND`, `ML_SERVICE_BIND`, `EGRESS_PROXY_URL`, `TF_EGRESS_PROXY_URL`, `HTTP_SERVER_TIMEOUT_SECS` | Internal services stay on `internal: true`; Envoy `:3128` allowlists Dhan, Zerodha, Fyers, NSE/BSE/MCX, Telegram & ntfy |
| **GHCR & Releases** | `GHCR_OWNER=avneetsb`, `GHCR_REPO=truefill`, `APP_VERSION` | Used by `compose.ghcr.yaml` (`make up-ghcr`) and `scripts/deploy-solo.sh --pull` |
| **Production Access** | `PUBLIC_DOMAIN`, `TS_AUTHKEY`, `TS_HOSTNAME=truefill` | Opt-in `--profile tailnet` (private Tailscale HTTPS) and `--profile public` (Caddy Auto-TLS) |
| **Data & Pools** | `DATABASE_URL`, `DB_POOL_*`, `REDIS_URL`, `REDIS_POOL_*`, `NATS_URL`, `NATS_POOL_SIZE`, `WRITE_POOL_*`, `ASYNC_POOL_MAX_CONCURRENCY` | Enforced exclusively by `crates/app-pools` |
| **Auth, Secrets & Webhooks** | `OPENBAO_ADDR`, `OPENBAO_TOKEN`, `OPENBAO_HYDRATE`, `OPENBAO_HYDRATE_REQUIRED`, `OPENBAO_CA_CERT_PATH`, `VAULT_SNAPSHOT_DIR`, `VAULT_USB_MOUNT_DIR`, `VAULT_SNAPSHOT_PASSPHRASE`, `OWNER_USERNAME`, `OWNER_PASSWORD` / `OWNER_PASSWORD_HASH`, `OWNER_API_KEY`, `AUTH_SIGNING_KEY`, `AUTH_SESSION_VERSION`, `AUTH_SESSION_TTL_SECS`, `AUTH_COOKIE_SECURE`, `AUTH_RP_ID`, `AUTH_ALLOWED_ORIGINS`, `AUTH_IDLE_LOCK_MINS`, `AUTH_SESSION_MAX_HOURS`, `WEBHOOK_SIGNING_SECRET` | OpenBao hydrates **before** `AppConfig::validate()` via `app_http::bootstrap_service_config`; broker secrets live under `secret/truefill/broker/brokers/*`; `VAULT_SNAPSHOT_DIR` / `VAULT_USB_MOUNT_DIR` configure encrypted `TFVS01` snapshots & recovery kits; `AUTH_RP_ID` & `AUTH_ALLOWED_ORIGINS` configure WebAuthn passkeys and WebSocket CSWSH checks |
| **TrueFill Runtime (`TF_*`)** | `TF_KERNEL_MODE`, `TF_SHM_PATH=/tf_kill_watchdog_v1`, `TF_HOST_PROFILE`, `TF_DOCKER_RAM_GB`, `TF_ACTIVE_DISK_CAP_GB`, `TF_COMPUTE_BACKEND`, `TF_LAKEHOUSE_ROOT`, `TF_LAKEHOUSE_DIR=/var/lib/truefill/lakehouse`, `C23_READINESS_CACHE_TTL_SECS=120`, `TF_LAKEHOUSE_BRONZE_RETENTION_DAYS`, `TF_LAKEHOUSE_NVME_WARN_FREE_PCT`, `TF_LAKEHOUSE_NVME_CRITICAL_FREE_PCT`, `TF_LOG_ARCHIVE_DIR=/data/log-archive`, `TF_TEMPO_DATA_DIR=/var/tempo` | See full registry in [spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md](spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) |
| **Observability (`C26`)** | `PROMETHEUS_URL`, `TEMPO_URL`, `ALERTMANAGER_URL`, `GRAFANA_URL`, `NATS_MONITORING_URL`, `EVENT_WORKER_URL`, `EGRESS_ADMIN_URL` | Used by `api-gateway` live health probes, 4-bucket `<= 1.28 GB` storage audits, and Grafana SSO reachability checks; automatically included in `build_dynamic_no_proxy` |
| **LLM & Dev Studio** | `LLM_PROVIDER`, `LLM_BASE_URL`, `LLM_MODEL`, `LLM_API_KEY`, `LLM_STRIP_THINKING`, `LLM_STRICT_JSON_SCHEMA`, `LLM_RATE_LIMIT_RPM`, `LLM_REQUEST_TIMEOUT_SECS`, `TF_LOCAL_AI_ENGINE_MODE`, `FACTORY_CONTROL_BIND`, `FACTORY_WORKSPACE_DIR`, `FACTORY_ALLOW_WRITE` | Prefers host-native OpenAI-compatible `splash`/`omlx` (`http://127.0.0.1:8000/v1`, Docker `host.docker.internal:8000/v1`, default `mlx-community/Qwen3.6-35B-A3B-6bit`, `ADR-C15-05`); `ollama` optional legacy; `memory`/`disabled` runs pure-Rust fallback; `factory-control` refuses `APP_ENV=production` |
| **Storage, Notify & Obs** | `STORAGE_LOCAL_DIR`, `NOTIFY_NTFY_URL`, `NOTIFY_WEBHOOK_URL`, `NOTIFY_WEBHOOK_SECRET`, `OTEL_EXPORTER_OTLP_ENDPOINT`, `GRAFANA_ADMIN_USER`, `GRAFANA_ADMIN_PASSWORD`, `TELEMETRY_RETENTION_DAYS`, `APP_LOG_*` | `truefill-event-worker` prunes expired partitions & trash automatically |

## Startup Validation Invariants

- `0 < db_pool_min_connections <= db_pool_max_connections <= 64` (protects single-host PG `max_connections=100`; default `16`)
- Positive timeouts, pool sizes, write-pool batch/flush bounds, and LLM request timeouts.
- `APP_ENV` must be `development | staging | production`; `staging`/`production` reject empty, default, or `< 24`-char secrets and default DB passwords.
- `APP_ENV=production` additionally requires `$argon2id$` `OWNER_PASSWORD_HASH`, `https://` `OPENBAO_ADDR`, and `FACTORY_ALLOW_WRITE=false`.

## Live Promotions (`C18`) Environment Variables

- `OPENBAO_CERT_SIGNER_KEY` (default `truefill-cert-signer`): Non-exportable Ed25519 OpenBao Transit key name used to sign `283 B` `TRUEFILL-CERT-V1` live promotion certificates.
- `GOVERNANCE_REQUIRE_OPENBAO_SIGNER` (default `false`; forced `"true"` in `compose.prod.yaml`): When `true`, `api-gateway` refuses local key fallback and fails closed with `503` if OpenBao Transit is sealed or unavailable.
- `OOB_KILL_URL` (default `http://127.0.0.1:9199/oob-kill/trip`): Out-of-band emergency kill endpoint invoked by `event-worker` job `c18.drain_deadline_watcher` when a `DRAIN_ONLY` strategy exceeds 100% of its deadline with open positions.

## This Machine & Backup (`14.1`–`14.10`) Environment Variables

- `TF_USB_VAULT_DIR` (default `/data/usb_vault`): Encrypted portable USB backup vault mount mounted into `api-gateway`, `event-worker`, and `backup-*` containers (`read_only` safe).
- `TF_BACKUP_DIR` (default `/data/backups`): Local encrypted backup staging directory backing nightly `02:00 IST` syncs and Sunday `03:30 IST` restore drills.
- `TF_HOST_ENV_AUTO_PATH` (default `infra/.env.host-auto`): Generated host auto-sizing profile written by startup hardware probing (includes `TF_LOCAL_AI_MODE=external_host_openai` and `TF_RECOMMENDED_MLX_MODEL`).
- `TF_GDRIVE_REMOTE_ENABLED` (default `false`): Enables optional encrypted Google Drive offsite remote when explicitly opted in by the owner.
