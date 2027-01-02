# TrueFill Production Single-Owner Operations

TrueFill runs hardened, zero-overhead production operations designed for a single operator maintaining autonomous trading and research infrastructure on one host (`<= 15 min/day` weekday ops, `<= 60 min/week` governance). For daily Indian market trading checklists, manual OAuth fallback (`< 30 s`), `tf-watchdog` fire drills, portable USB-C machine switches (`tf-cli portable export/import`), and FY ITR lock procedures, see [spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md](spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md).

## Production Architecture Overview

```mermaid
flowchart TD
    Owner["Solo Operator (Tailnet HTTPS PWA / tf-cli)"] --> Tailnet["Tailscale Serve (--profile tailnet)"]
    Owner --> Public["Caddy Auto-TLS + HSTS (--profile public)"]
    Tailnet --> Ingress["truefill-ingress (Caddy :80/:443)"]
    Public --> Gateway["truefill-api-gateway (APP_ENV=production)"]
    Ingress --> Gateway
    Gateway --> Notify["app-notify / C12 (Telegram + ntfy + HMAC Webhook)"]
    AlertMgr["truefill-alertmanager (ApiKey auth)"] -->|"POST /api/v1/alerts/webhook"| Gateway
    Gateway --> Watchdog["tf-watchdog (127.0.0.1:9199 /oob-kill/trip)"]
    Gateway --> LlmPort["app-llm (Local Ollama --profile llm)"]
    Backup["scripts/backup.sh (AES-256 + SHA-256 + OpenBao Raft)"] --> Rclone["rclone / Restic (usb_vault_crypt + optional gdrive_ultra_crypt)"]
    Backup --> Drill["scripts/restore-drill.sh (ephemeral tmpfs PG17)"]
```

## Production Hardening Overlay (`compose.prod.yaml`)

`compose.prod.yaml` hardens TrueFill's containerized infrastructure layer:

- Enforces `APP_ENV=production` so [AppConfig](CONFIGURATION.md) rejects default secrets and requires Argon2id `OWNER_PASSWORD_HASH` and HTTPS OpenBao transport (`OPENBAO_ADDR=https://openbao:8200`).
- Runs **OpenBao 2.7.4 in persistent Raft + TLS mode** (`infra/openbao/prod-config.hcl`, bootstrapped via `./scripts/init-openbao-prod.sh --init`, unsealed via `--unseal`) with `IPC_LOCK`, zero `disable_mlock`, and strict CA/key directory separation (`/openbao/ca:ro` for services, `/openbao/certs:ro` for `openbao` only).
- Enforces `restart: always`, explicit `deploy.resources.limits` (auto-sized with `infra/.env.host-auto` via `tf-cli host detect`), `shm_size: 256mb` on `truefill-db`, `cap_drop: [ALL]`, `no-new-privileges:true`, and `read_only: true` with `tmpfs: [/tmp]`.
- Enforces outbound static-IP allowlisting through `truefill-egress` (`envoyproxy/envoy:v1.40.0`, `:3128`) permitting only Dhan, Zerodha, Fyers, NSE/BSE/MCX archives, Telegram, and ntfy.

### Opt-In Access Profiles

1. **Private Tailnet HTTPS (`--profile tailnet` — Recommended for TrueFill):** Uses Tailscale Serve (`infra/prod/tailscale-serve.json`) proxying private HTTPS directly to `truefill-ingress` with zero public router ports exposed (`make up-prod-tailnet`).
2. **Public Domain HTTPS (`--profile public`):** Uses Caddy Auto-TLS (`infra/ingress/Caddyfile.prod`) with HSTS and `forward_auth` gating `/metrics`, `/prometheus/*`, and `/alerts/*` (`make up-prod-public`).

## Encrypted Backups, Restore Drills & Zero-Downtime Rollouts

- **`scripts/backup.sh` (`make backup`):** Creates verified compressed PostgreSQL dumps + `blobs_data` archives + OpenBao Raft snapshots + `.sha256` checksums, with optional AES-256 encryption, retention pruning, and off-machine `rclone`/`Restic` sync (`compose.backup.yaml`, `--profile backup`).
- **`scripts/restore.sh` & `scripts/restore-drill.sh` (`make restore-drill`):** Validates `.sha256` checksums, stops active writers during `pg_restore`, and verifies weekly backup restorability in ephemeral `tmpfs` PostgreSQL.
- **`scripts/doctor-prod.sh` (`make doctor-prod`):** Zero-secret-leak production readiness audit.
- **`scripts/deploy-solo.sh` (`make deploy-solo`):** Tags active images as `:rollback`, captures pre-deploy backup, verifies keyless Cosign OIDC signatures (`--verify-signatures`), pulls signed `ghcr.io/avneetsb/truefill/*` images (`--pull --version vX.Y.Z`), runs `truefill-migrator`, validates `/healthz`, `/readyz`, and `/api/v1/meta`, and auto-rolls back on failure.

See also [Observability](OBSERVABILITY.md), [Security & Secrets](SECURITY_AND_SECRETS.md), [Configuration](CONFIGURATION.md), and [docs/runbooks/README.md](runbooks/README.md).
