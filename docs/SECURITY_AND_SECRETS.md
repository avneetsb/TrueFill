# Enforced Standards: Rust, UI, Docker & Secret Management

Defense-in-depth is enforced automatically at compile time (`Cargo.toml` lints), architecture verification (`scripts/check-architecture.sh` + `crates/arch-tests`), container runtime (`compose.yaml`), and HTTP middleware (`app-auth` + `app-http`).

## Defense-in-Depth Architecture

```mermaid
flowchart TD
  Req["External HTTP Request"] --> Caddy["Caddy 2 Ingress (TLS/Ports Only)"]
  Caddy --> Headers["app_http::observe_router (2 MiB limit, nosniff, no-store)"]
  Headers --> Limit["app-resilience RateLimiter (Login 10/min)"]
  Limit --> Auth["app-auth require_auth (Session Cookie / API Key on /api/*)"]
  Auth --> Svc["Non-Root Service (UID 10001, cap_drop ALL, no-new-privileges)"]
  Svc --> Net["internal: true Docker Network"]
  Svc --> Secrets["OpenBao KVv2 + SecretString Redaction"]
  Svc --> Egress["Envoy 1.40 Allowlist Proxy (egress_net)"]
```

## Rust Standards (Enforced via `Cargo.toml` + `clippy.toml` + `check-architecture.sh`)

- `unsafe_code = "forbid"`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `dbg_macro = "deny"`.
- Shared logic lives in `crates/*`; `services/*` must never cross-import each other.
- All DB, Redis, HTTP, NATS, log, async, and write pooling lives in `crates/app-pools` (with `no_proxy` bypass for internal services).
- Every HTTP service attaches `app_http::observe_router` and `app_http::shutdown_signal` (`SIGINT` + `SIGTERM`).
- Zero paid/BSL/SSPL/RSAL crates (`cargo deny check advisories bans licenses sources`).

## Authentication & HTTP Hardening

- **`app-auth`:** Enforced on **all `/api/*` routes in all environments** via `SingleOwnerAuth` — supports Argon2id `OWNER_PASSWORD_HASH` (preferred in prod; generate with `cargo factory hash-password`) and dev plaintext `OWNER_PASSWORD`, SHA-256 pre-hashed constant-time comparisons, `AUTH_SESSION_VERSION` instant revocation, `; Secure` cookie flag in production, and CSRF `Origin` validation on cookie-authenticated mutations.
- **`app-resilience`:** Login endpoint protected by bounded `RateLimiter` (`max_entries = 10_000`, `10 req/min` per `(client_ip, username)`), returning HTTP `429 Too Many Requests` with `Retry-After`.
- **Edge Protection:** Caddy gates `/metrics`, `/prometheus/*`, and `/alerts/*` via `forward_auth api-gateway:3000 { uri /api/v1/auth/me }`; Grafana anonymous access defaults to `false`.
- **Egress Allowlist:** Envoy supports HTTPS `CONNECT` tunneling restricted to explicit approved domains in `infra/egress/envoy.yaml`.
- **`app-http`:** Default `2 MiB` body limit, `x-content-type-options: nosniff`, `cache-control: no-store` on `/api/*`, and redacted `ErrorBody` JSON.

## UI Standards (`ui/components.json` + ESLint + TypeScript Strict)

- Base primitives come from [shadcn/ui](https://github.com/shadcn-ui/ui).
- Extended components must be searched on [AllShadcn](https://allshadcn.com/) before writing custom primitives.
- Use semantic CSS variables (`bg-background`, `text-foreground`, `bg-primary`, etc.) so both light and dark modes stay crisp.

## Docker Standards (`compose.yaml` + `Dockerfile.rust`)

- Multi-stage builds with unprivileged `USER appuser` (UID `10001`), writable `/data/blobs` volume mount.
- `cap_drop: ["ALL"]`, `security_opt: ["no-new-privileges:true"]`, `stop_grace_period: 30s`, and `json-file` log rotation (`10m × 3`).
- Explicit `HEALTHCHECK` on **every** service including `ingress`, `egress`, and `grafana`.
- `internal: true` network isolation with Caddy ingress and Envoy egress only.
- Dynamic naming via `${PROJECT_NAME:-...}` and `${<SERVICE>_NAME:-...}`.

## Secret Management Standards (OpenBao + `SecretString`)

- Never commit `.env`, private keys, certificates, or unseal keys (non-destructively synced via `cargo factory env-sync`).
- Wrap runtime secrets in `app_core::SecretString` (redacted in `Debug` & `Display`).
- Store production secrets in **OpenBao KVv2** (`app-secrets`), never hardcoded in source or Compose YAML.
- `APP_ENV=production` refuses to boot if **any** of the default dev secrets (`OPENBAO_TOKEN`, `OWNER_API_KEY`, `AUTH_SIGNING_KEY`, `WEBHOOK_SIGNING_SECRET`, or `DATABASE_URL` containing `change-me-in-openbao`) remain set, or if `OWNER_PASSWORD_HASH` (Argon2id) or HTTPS `OPENBAO_ADDR` is missing.

## Production OpenBao Raft + Internal TLS CA Runbook

In development, `compose.yaml` starts OpenBao in `-dev` mode for zero-friction onboarding. In production (`compose.prod.yaml`), OpenBao switches to **persistent Raft storage** with **TLS 1.2+** (`infra/openbao/prod-config.hcl`) — never set `disable_mlock` (OpenBao 2.x removed `mlock` and rejects that directive).

### Strict Key Separation

`./scripts/init-openbao-prod.sh` uses containerized `alpine/openssl:latest` (zero host OpenSSL dependency) and stores generated files under gitignored `infra/openbao/certs/`:

| Directory | Contents | Mounted Into |
|-----------|----------|--------------|
| `infra/openbao/certs/private/` | `ca.key` (`0600`) | **Host only — never mounted** |
| `infra/openbao/certs/ca/` | `ca.crt` (`0644`, public Root CA) | `openbao` and Rust app services (`/openbao/ca:ro`) |
| `infra/openbao/certs/server/` | `server.crt` (`0644`), `server.key` (`0600` on Linux; `0644` fallback on macOS VirtioFS) | **`openbao` only** (`/openbao/certs:ro`) |

### First-Time Bootstrap, Unseal & Rotation

```bash
# 1. Generate internal CA + server cert, start prod OpenBao, run operator init (1 share/threshold 1),
#    save unseal-keys.json (mode 0600 — store an encrypted offline copy!), unseal & enable KVv2 secret/
./scripts/init-openbao-prod.sh --init

# 2. Unseal after container restart / host reboot
./scripts/init-openbao-prod.sh --unseal

# 3. Rotate internal TLS certificates (restarts OpenBao after rotation)
./scripts/init-openbao-prod.sh --force
docker compose -f compose.yaml -f compose.prod.yaml restart openbao
./scripts/init-openbao-prod.sh --unseal
```

> [!CAUTION]
> Back up `infra/openbao/unseal-keys.json` in your password manager immediately after `--init`. Never commit `infra/openbao/certs/` or `unseal-keys.json` (both are gitignored and blocked by `policy-proxy.sh` and `pr-hygiene.yml`).


## Phase 5 Zero-Trust Perimeter & Secret Vault Control Plane (`C27` & `C25`)

- **C27 Global Auth & Zero-Trust Perimeter (`ARCH-15`):** Durable PostgreSQL-backed (`m0028` + `m0029` immutable audit trigger & repair flag) Vault-independent Argon2id (`m=65536 KiB, t=3, p=4`) + mandatory `XChaCha20-Poly1305` TOTP (`ADR-C27-02`), pure-Rust WebAuthn CBOR `attestationObject` + COSE ES256/EdDSA passkeys (`p256` + `ed25519-dalek`, `0` `openssl-sys`), rotating `tf_access`/`tf_refresh`/`tf_csrf` dual cookies with `RACE-30` `5 s` grace & Valkey `auth:revoked:{session_id}` shared across `api-gateway`, `ml-service`, and `factory-control`, progressive lockout (`5 -> 15m`, `10 -> 1h + P0`), strictly read-only `tf_ak_*` API keys (`ADR-C27-04`, blocked on `/grafana*`), hardened `Caddyfile` + `Caddyfile.prod` (header stripping, `/verify-forward` 403 block, CSP/Permissions-Policy/COOP/HSTS, `forward_auth` across all protected routes), sealed-friendly OpenBao prod healthcheck (exit `0` or `2`), and `tf-cli auth` live DB+Valkey emergency recovery (zero password CLI flags). See [C27 Global Auth & Zero-Trust Perimeter](spec/components/C27_global_auth_sessions_and_zero_trust_perimeter.md).
- **C25 OpenBao Secret Vault Control Center:** Least-privilege write-only `infra/openbao/policies/vault-admin.hcl` (zero `read` on `secret/data/truefill/*`, denies `transit/export/*` and `sys/raw/*`; `autofactory.hcl` denies `secret/data/truefill/*`, `brokers/*`, and `transit/*`; `live.hcl` grants read-only `brokers/*`), `OpenBaoAdminClient` (`HttpClientPool` + TLS enforcement in production), `m0026` + `m0034` hardening (JSONB `field_masks`/`version_history`/`non_secret_meta`, `pruned_count`, immutable `vault_lifecycle_events` trigger), 5-domain write-only catalog, live `ARCH-04` policy drift auditor + 1-click repair (`RACE-28` mutex), `unseal/reset`, `usb-status`, `recovery-kit/usb` → `unseal-usb` (`<= 256 KiB` cap), rate-limited unseal/verify (`10/min` → `429` + `Retry-After`), WS `/ws/v1/vault/status` with CSWSH `Origin` rejection (`403`) & session-revocation disconnect, `Cache-Control: no-store` on every Vault response, fail-closed `409 OPEN_POSITIONS_EXIST` seal protection, and `TFVS01` encrypted USB Raft snapshots (`zstd(9) + Argon2id + XChaCha20-Poly1305 + BLAKE3`, `RACE-32` atomic rename, `<= 14` files, `<= 10 MiB`). See [C25 OpenBao Secret Vault Control Center](spec/components/C25_openbao_secret_vault_control_center.md).

## OpenBao Transit Certificate Signer Policy (`cert-signer.hcl`)

- Least-privilege policy `infra/openbao/policies/cert-signer.hcl` allows only `transit/sign/truefill-cert-signer` (`update`) and `transit/keys/truefill-cert-signer` (`read`).
- Explicitly denies `transit/export/*`, `secret/*`, and `sys/raw/*`.
- `compose.prod.yaml` enforces `GOVERNANCE_REQUIRE_OPENBAO_SIGNER: "true"` using `LazyOpenBaoCertSigner` (zero local key fallback in production).
- Live Promotions UI uses plain-English `"6-Digit Phone Code (Authenticator App)"` (offline 30s TOTP) with zero-TOTP downward brakes (`PROBATION`, `DRAIN_ONLY`, `RETIRED`).
