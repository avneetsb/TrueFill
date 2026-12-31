# C27 — Global Auth, Sessions & Zero-Trust Perimeter

## 1. Mission & Zero Boot-Deadlock Guarantee (`ADR-C27-02`)
C27 protects every TrueFill UI, API, WebSocket, ML, Studio, OpenAPI, Prometheus, Grafana, and Alertmanager surface behind a single-owner zero-trust perimeter (`01 · Login, Auth & Security`, routes `/login`, `/setup`, `/locked`, `/security`, shortcut `g k`) enforced statically by `ARCH-15`.

Authentication is strictly **Vault-independent** (`ADR-C27-02`): operator password hashes (Argon2id `m=65536 KiB, t=3, p=4` on `spawn_blocking`) and `XChaCha20-Poly1305` encrypted TOTP secrets use `AUTH_SIGNING_KEY` and PostgreSQL `m0028` so the solo operator can always sign in after reboot to unseal OpenBao.

## 2. Perimeter & Session Architecture

```mermaid
flowchart TD
  Client["Browser / tf-cli"] --> Caddy["Caddy :80 (14 forward_auth blocks + CSP/HSTS)"]
  Caddy -- "verify-forward" --> GW["api-gateway zero_trust middleware (ARCH-15)"]
  GW -- "tf_access (15m) + tf_refresh (12h) + tf_csrf" --> SS["SessionStore (RACE-30 5s grace + Valkey revocation)"]
  GW -- "Bearer tf_ak_*" --> AK["ScopedApiKeyStore (5 read-only scopes, ADR-C27-04)"]
  GW -- "is_locked=true" --> Lock["423 Locked everywhere EXCEPT /oob-kill/trip (< 100ms)"]
  Caddy -- "X-TrueFill-Operator" --> Graf["Grafana Auth-Proxy SSO"]
```

## 3. PostgreSQL Schema (`m0028_tf_c27_global_auth_sessions.rs`, `< 2.0 MB/yr`)
- `operator_accounts` (`singleton_guard BOOLEAN DEFAULT TRUE CHECK (singleton_guard = TRUE) UNIQUE` enforcing `RACE-31` single owner; linked to `ui_operator_preferences` via `ADR-C27-05`).
- `operator_passkeys` (pure-Rust WebAuthn COSE ES256/EdDSA public keys + monotonic `sign_count` clone guard; zero `openssl-sys`).
- `operator_sessions` (keyed refresh hashes, `prev_refresh_token_hash`, `prev_token_grace_until` for `RACE-30`, `is_locked`).
- `operator_recovery_codes` (10 Argon2id-hashed single-use backup codes).
- `operator_api_keys` (`scopes <@ ARRAY['read:overview','read:logs','read:metrics','read:portfolio','read:tax']`).
- `auth_security_events` (append-only `REVOKE UPDATE, DELETE`; `REVOKE ALL` from `tf_autofactory_ro` and `tf_research_ro`).

## 4. Security Invariants (`ARCH-15` & `RACE-30`/`RACE-31`)
- Unauthenticated requests outside the minimal `PUBLIC_AUTH_ALLOWLIST` return `401 Unauthorized`.
- Cookie mutations require constant-time double-submit `X-CSRF-Token == tf_csrf` (`403` otherwise).
- Progressive brute-force lockout: `5` fails -> `15 min` (`900 s`), `10` fails -> `1 h` (`3600 s`) + `C12` `P0` alert (`429 + Retry-After`).
- `RACE-30`: Concurrent tab refreshes within `5 s` succeed idempotently; replay past `5 s` revokes the entire `family_id` and fires `C12` `P0`.
- Emergency Stop (`POST /oob-kill/trip`) stays reachable in `< 100 ms` even during an idle-locked session (`423` on data routes).

## 5. Related Documents
- [Security & Secrets Guide](../SECURITY_AND_SECRETS.md)
- [C25 OpenBao Secret Vault Control Center](C25_openbao_secret_vault_control_center.md)
- [CP_01 Architecture, ER Schema & Async Eventing](subspecs/CP_01_architecture_er_schema_and_async_eventing.md)
- [CP_03 20-ADR & 6-RFC Register](subspecs/CP_03_20_adr_and_6_rfc_register.md)
