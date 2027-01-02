# C27 — Global Auth, Sessions & Zero-Trust Perimeter

## 1. Mission & Zero Boot-Deadlock Guarantee (`ADR-C27-02`)
C27 protects every TrueFill UI, API, WebSocket, ML, Studio, OpenAPI, Prometheus, Grafana, and Alertmanager surface behind a single-owner zero-trust perimeter (`01 · Login, Auth & Security`, routes `/login`, `/setup`, `/locked`, `/security`, shortcut `g k`) enforced statically by `ARCH-15`.

Authentication is strictly **Vault-independent** (`ADR-C27-02`): operator password hashes (Argon2id `m=65536 KiB, t=3, p=4` on `spawn_blocking`) and `XChaCha20-Poly1305` encrypted TOTP secrets use `AUTH_SIGNING_KEY` and PostgreSQL `m0028` so the solo operator can always sign in after reboot to unseal OpenBao.

## 2. Perimeter & Session Architecture

```mermaid
flowchart TD
  Client["Browser / tf-cli"] --> Caddy["Caddy :80/:443 (strip X-TrueFill-*, 403 /verify-forward, CSP/HSTS/PP/COOP)"]
  Caddy -- "verify-forward" --> GW["api-gateway zero_trust middleware (ARCH-15)"]
  GW -- "tf_access (15m) + tf_refresh (12h) + tf_csrf" --> SS["SessionStore (PostgreSQL m0028+m0029, RACE-30 5s grace + Valkey auth:revoked)"]
  GW -- "Bearer tf_ak_*" --> AK["ScopedApiKeyStore (5 read-only scopes, ADR-C27-04, 403 on Grafana & mutations)"]
  GW -- "is_locked=true" --> Lock["423 Locked everywhere EXCEPT /oob-kill/trip (< 100ms) & unlock/logout/me/WS"]
  GW -- "WS /ws/v1/auth/session-events" --> WS["Live cross-tab lock/revoke sync (CSWSH Origin check)"]
  Caddy -- "X-TrueFill-Operator" --> Graf["Grafana Auth-Proxy SSO (login form disabled)"]
```

## 3. PostgreSQL Schema (`m0028` + `m0029`, `< 2.0 MB/yr`)
- `operator_accounts` (`singleton_guard BOOLEAN DEFAULT TRUE CHECK (singleton_guard = TRUE) UNIQUE` enforcing `RACE-31` single owner; `m0029` adds `needs_totp_repair BOOLEAN NOT NULL DEFAULT FALSE`; linked to `ui_operator_preferences` via `ADR-C27-05`).
- `operator_passkeys` (pure-Rust WebAuthn CBOR `attestationObject` + COSE ES256/EdDSA public keys + monotonic `sign_count` clone guard; zero `openssl-sys`).
- `operator_sessions` (keyed refresh hashes, `prev_refresh_token_hash`, `prev_token_grace_until` for `RACE-30`, `is_locked`; `m0029` adds `auth_method TEXT`).
- `operator_recovery_codes` (10 Argon2id-hashed single-use backup codes; recovery login flags `needs_totp_repair` until phone TOTP is re-paired).
- `operator_api_keys` (`scopes <@ ARRAY['read:overview','read:logs','read:metrics','read:portfolio','read:tax']`; blocked on mutations and `/grafana*`).
- `auth_security_events` (append-only `REVOKE UPDATE, DELETE` + `m0029` immutable `BEFORE UPDATE OR DELETE` trigger; `REVOKE ALL` from `tf_autofactory_ro` and `tf_research_ro`; CSV export neutralizes formula-injection prefixes).

## 4. Security Invariants (`ARCH-15` & `RACE-30`/`RACE-31`)
- Unauthenticated requests outside the minimal `PUBLIC_AUTH_ALLOWLIST` (incl. `/ws/v1/*`, `/ml/*`, `/grafana*`, `/metrics`, `/openapi.json`) return `401 Unauthorized`.
- Once an owner completes 2-step `/setup/init` + `/setup`, `POST /api/v1/auth/login` strictly **requires** a valid 6-digit TOTP code alongside the Argon2id password (timing-safe dummy check on unknown username).
- Cookie mutations require constant-time double-submit `X-CSRF-Token == tf_csrf` (`403` otherwise); `Caddyfile` and `Caddyfile.prod` strip untrusted `X-TrueFill-Operator` / `X-TrueFill-Session-Id` headers and block external `/api/v1/auth/verify-forward` (`403`).
- `tf_access` cookie verification is shared via `app_auth::require_auth_with_revocation` so `ml-service` and `factory-control` honor C27 sessions and Valkey `auth:revoked:{session_id}` keys.
- Progressive brute-force lockout: `5` fails -> `15 min` (`900 s`), `10` fails -> `1 h` (`3600 s`) + `C12` `P0` alert (`429 + Retry-After`), persisted across restarts in PostgreSQL + Valkey.
- `RACE-30`: Concurrent tab refreshes within `5 s` succeed idempotently; replay past `5 s` revokes the entire `family_id` and fires `C12` `P0`.
- Emergency Stop (`POST /oob-kill/trip`) stays reachable in `< 100 ms` even during an idle-locked session (`423` on data routes and `verify-forward`).
- Local emergency recovery via `bins/tf-cli auth` (`status`, `sessions`, `revoke-all`, `unlock-account`, `reset-password` with TTY `/bin/stty -echo` guard, `rotate-recovery` printing codes to `stderr`) connects directly to PostgreSQL + Valkey with zero password/token CLI flags.
- Frontend (`01.1`–`01.9`, `00.5`, `18.5`) uses pure-TS `QrCodeSvg`, 6-box `TotpCodeInput`, native WebAuthn passkeys, single-flight silent refresh, live session-events WebSocket, and Okabe-Ito palette (`#2563eb` / `#ea580c`, keeping crimson `#be123c` invariant).

## 5. Related Documents
- [Security & Secrets Guide](../../SECURITY_AND_SECRETS.md)
- [C25 OpenBao Secret Vault Control Center](C25_openbao_secret_vault_control_center.md)
- [CP_01 Architecture, ER Schema & Async Eventing](../subspecs/CP_01_architecture_er_schema_and_async_eventing.md)
- [CP_03 20-ADR & 6-RFC Register](../subspecs/CP_03_20_adr_and_6_rfc_register.md)
