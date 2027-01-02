# TrueFill Implementation Plan — Phase 1 (`tf-p1-f8`, `tf-p1-f9`): API Gateway Hardening & UI v1 Views

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p1-f8, tf-p1-f9` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P1_F8["tf-p1-f8\n(Atomic Leaf Beads)"]
  TF_P1_F9["tf-p1-f9\n(Atomic Leaf Beads)"]
  TF_P1_F8 --> TF_P1_F9
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P1_F8 f0
  class TF_P1_F9 f1
```

---
### Feature `tf-p1-f8` — Harden API Gateway (`S2`, `S3`, `S4`, `S6`)

#### `tf-p1-f8` — Harden API Gateway Scaffold Seams

- **Bead ID:** `tf-p1-f8`
- **Parent:** `tf-p1`
- **Type:** `feature`
- **Estimated Effort:** `~30 min` (`6` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** `services/api-gateway`, `crates/app-http`, `crates/app-cache`, `crates/app-telemetry`

##### Objective
Implement unified RFC 7807 `ErrorBody` + `2 MiB` global body limit (`S4`), `SingleOwnerAuth` + `10 req/min/user` login cap + CSRF + `X-TOTP-Code` middleware (`S3`), `24 h` `X-Idempotency-Key` + `app-cache` `get_or_load_json` (`S6`), `observe_router` + `build_prometheus_builder()` + `impl IntoResponse + use<>` (`S2`, `S3`), `150 ms` conflated `/ws/v1/stream` proxy (`tf.kill.latch` bypass), and `--dump-openapi` + `make contracts` TS SDK codegen.

##### Description
Hardens every HTTP, auth, caching, telemetry, and WebSocket seam in `services/api-gateway` and companion `app-*` crates before mounting Phase 1 UI views and Phase 2 safety routes.

##### Context
Grounded in [`API_DESIGN_AND_CONTRACTS.md`](../../spec/pillars/API_DESIGN_AND_CONTRACTS.md) §2 and [`SCAFFOLD_INTEGRATION_GUIDE.md`](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md).

##### Priority
`P0` (Required by `tf-p1-f1-t5`, `tf-p1-f5-t6`, `tf-p1-f9`, and `ARCH-06`).

##### Dependencies
- `tf-p0-f2-t8` (`app-http`, `app-cache`, `app-telemetry`, `api-gateway` scaffold ready)
- `tf-p0-f5-d2` (Valkey 8.1 safety + LRU partitions ready)
- `tf-p0-f5-d3` (NATS 2.15 Core `tf.kill.latch` ready)

##### Predecessors
- `tf-p0`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-http -p app-cache -p tf-api-gateway && make contracts`

##### Activity Log
- `2026-12-27`: Feature bead authored covering seams `S2`, `S3`, `S4`, `S6`, WS proxy, and OpenAPI drift gate.

##### Decisions
- Kept `/oob-kill/*` branch isolated from global rate limiters and body-size middleware bottlenecks per `API_DESIGN_AND_CONTRACTS.md` §2.4.

---

#### `tf-p1-f8-t1` — Unify RFC 7807 `ErrorBody`, `2 MiB` Cap

- **Bead ID:** `tf-p1-f8-t1`
- **Parent:** `tf-p1-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/app-http`, `services/api-gateway` (`crates/app-http/src/error.rs`)

##### Objective
Implement the unified `ErrorBody` RFC 7807 `application/problem+json` error envelope (scrubbed via `RedactedText`) and enforce a global `2 MiB` `DefaultBodyLimit` across `/api/v1/*` routes (scaffold seam `S4`).

##### Description
Standardize the unified superset `ErrorBody { code, message, correlation_id, status, type, title, detail, instance, request_id, retryable, fields }` implementing `axum::response::IntoResponse` with `Content-Type: application/problem+json`. Map all canonical error codes (`ERR_VALIDATION_FAILED`, `ERR_AUTH_FAILED`, `ERR_TOTP_REQUIRED_OR_INVALID`, `ERR_CSRF_INVALID`, `ERR_IDEMPOTENCY_CONFLICT`, `ERR_BOUNDS_VIOLATION`, `ERR_KILL_SWITCH_TRIPPED`, `ERR_PAYLOAD_TOO_LARGE`, `ERR_RATE_LIMITED`, `ERR_DEPENDENCY_UNAVAILABLE`) and attach `X-TrueFill-Api-Version`. Apply `DefaultBodyLimit::max(2 * 1024 * 1024)` globally (returning `413` `ERR_PAYLOAD_TOO_LARGE` above `2 MiB`; sole `50 MiB` override on C21 CSV import).

##### Context
Matches `API_DESIGN_AND_CONTRACTS.md` §2.3 and closes scaffold seam `S4`.

##### Priority
`P0` (Uniform contract for UI error handling and DoS payload protection).

##### Dependencies
- `tf-p0-f2-t8` (`app-http` baseline ready)
- `tf-p1-f3-t2` (`RedactedText` scrubbing for `detail`)

##### Predecessors
- `tf-p1-f3-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-http error::tests::rfc7807_and_2mib_limit`

##### Activity Log
- `2026-12-27`: Task authored addressing scaffold seam `S4`.

##### Decisions
- Scrubbed `detail` through `SecretScrubber` unconditionally so upstream DB or reqwest errors never leak credentials to browser dev tools.

---

#### `tf-p1-f8-t2` — Wire `SingleOwnerAuth`, CSRF, TOTP Guard

- **Bead ID:** `tf-p1-f8-t2`
- **Parent:** `tf-p1-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/app-auth`, `services/api-gateway/src/middleware/auth.rs`

##### Objective
Implement `SingleOwnerAuth` extractor enforcing `10 req/min/user` login cap, `X-CSRF-Token` + `Origin` verification on state mutations, and single-use `X-TOTP-Code` middleware (`5` failures -> `5 min` lockout + C12 `P0` alert, scaffold seam `S3`).

##### Description
Verify `HttpOnly; SameSite=Strict` session cookies (or scoped CLI bearer tokens) with constant-time hash comparison. Enforce `10 req/min/user` login rate cap reusing `app_resilience::RateLimiter` backed by Valkey. Require `X-CSRF-Token` matching session binding on all mutating `POST`/`PUT`/`PATCH`/`DELETE` routes (exempting `/webhooks/v1/*`). Implement `TotpGuard` verifying 6-digit `X-TOTP-Code` via OpenBao `transit/keys/app-auth-totp`, rejecting replay within the same `30 s` window, and triggering `5 min` lockout + C12 `P0` after `5` consecutive invalid codes.

##### Context
Matches `API_DESIGN_AND_CONTRACTS.md` §2.4 and closes scaffold seam `S3` auth protections.

##### Priority
`P0` (Protects every risk-increasing `TOTP` route across C10, C01, C16, C18, C19, C21).

##### Dependencies
- `tf-p1-f8-t1` (`ErrorBody` responses)
- `tf-p0-f3-t5` (`compose.native.yaml` Valkey 8.1 safety pool ready)
- `tf-p0-f5-d3` (`HG-03`: OpenBao Transit TOTP key ready)

##### Predecessors
- `tf-p1-f8-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-api-gateway middleware::auth::tests::login_cap_csrf_and_totp_lockout`

##### Activity Log
- `2026-12-27`: Task authored addressing scaffold seam `S3` authentication controls.

##### Decisions
- Kept `/oob-kill/trip` outside `TotpGuard` so emergency panic trips never require pulling out an authenticator app.

---

#### `tf-p1-f8-t3` — Wire Idempotency Key, `get_or_load_json`

- **Bead ID:** `tf-p1-f8-t3`
- **Parent:** `tf-p1-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/app-cache`, `services/api-gateway/src/middleware/idempotency.rs`

##### Objective
Implement `24 h` Valkey-backed `X-Idempotency-Key` middleware reusing `app_resilience::{claim_idempotency, complete_idempotency, check_or_store_idempotency}` on `truefill-redis-safety` (`noeviction`) and single-flight `app_cache::get_or_load_json` backed by `app_cache::SingleFlightGroup` (scaffold seam `S6`).

##### Description
Validate `X-Idempotency-Key` (`UUIDv4` or `16–64` ASCII chars) on mutating `POST`/`PUT`/`PATCH` requests via `app_resilience::{claim_idempotency, complete_idempotency, check_or_store_idempotency}`. Store `{request_sha256, http_status, response_body}` under `tf:api:idem:{operator_id}:{key}` (`TTL = 86_400 s`) in the `noeviction` safety Valkey pool: replay cached response verbatim on identical SHA-256 or return `409 ERR_IDEMPOTENCY_CONFLICT` on mismatched body. In `crates/app-cache`, add `get_or_load_json<T>(key, ttl, loader)` coalescing concurrent misses through `app_cache::SingleFlightGroup` with typed deserialization and graceful cache-miss fallback when Valkey LRU restarts (seam `S6`).

##### Context
Matches `API_DESIGN_AND_CONTRACTS.md` §2.4.1 and closes scaffold seam `S6`.

##### Priority
`P0` (Prevents duplicate mutations on mobile/Tailscale network retries).

##### Dependencies
- `tf-p1-f8-t2` (`SingleOwnerAuth` provides `operator_id`)
- `tf-p0-f5-d2` (Valkey safety + LRU pools)

##### Predecessors
- `tf-p1-f8-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-cache get_or_load_json && cargo test -p tf-api-gateway middleware::idempotency::tests::`

##### Activity Log
- `2026-12-27`: Task authored addressing scaffold seam `S6`.

##### Decisions
- Pinned idempotency keys strictly in the `noeviction` Valkey safety partition so LRU cache pressure never drops dedup records within `24 h`.

---

#### `tf-p1-f8-t4` — Wire `observe_router`, Prometheus Builder

- **Bead ID:** `tf-p1-f8-t4`
- **Parent:** `tf-p1-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/app-telemetry`, `services/api-gateway/src/router.rs`

##### Objective
Wrap `services/api-gateway` (`:3000`, `axum = { workspace = true, features = ["ws", "multipart"] }` in `services/api-gateway/Cargo.toml`) router with `app_telemetry::observe_router`, configure `build_prometheus_builder()` with bounded latency histogram buckets (`S2`), and update Axum 0.8 handlers to `impl IntoResponse + use<...>` lifetime syntax (`S3`).

##### Description
Configure `build_prometheus_builder()` in `app-telemetry` defining canonical latency buckets for `tf_http_request_duration_seconds`, zero high-cardinality user/order labels, and `/metrics` exposition endpoint restricted to loopback/Docker monitoring network. Pass the gateway `Router` through `observe_router(...)` attaching `request_id` tracing spans while keeping `/oob-kill/trip` outside rate-limit layers. Adopt Rust Edition 2024 precise-capturing `impl IntoResponse + use<...>` signatures across async handlers where `utoipa-axum` captures generics with zero lifetime errors (seam `S3`).

##### Context
Satisfies `ARCH-06` and closes scaffold seams `S2` and `S3` telemetry/handler items.

##### Priority
`P0` (Required for `ARCH-06` and Prometheus/Alertmanager scraping).

##### Dependencies
- `tf-p1-f8-t3` (Gateway middleware stack ready)

##### Predecessors
- `tf-p1-f8-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p app-telemetry build_prometheus_builder && cargo test -p arch-tests require_observe_router_and_dump_openapi`

##### Activity Log
- `2026-12-27`: Task authored addressing seams `S2` and `S3`.

##### Decisions
- Kept `/metrics` off the Caddy public route table so Prometheus scrapes exclusively over the Docker monitoring network.

---

#### `tf-p1-f8-t5` — Build `150 ms` Conflated Stream Proxy

- **Bead ID:** `tf-p1-f8-t5`
- **Parent:** `tf-p1-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `services/api-gateway/src/ws/stream.rs`

##### Objective
Implement authenticated UI WebSocket proxy `GET /ws/v1/stream` conflating market/telemetry updates every `150 ms` into bounded `1_024`-frame drop-oldest queues while bypassing conflation (`0 ms`) for `tf.kill.latch` and `tf.alerts.ack`.

##### Description
Authenticate via `HttpOnly` session cookie. Subscribe to NATS Core `tf.ticks.l5.*`, `tf.broker.health.*`, `tf.jobs.events`, `tf.kill.latch`, and `tf.alerts.ack`. Flush non-safety updates from a per-client map keyed by `(topic, key)` every `150 ms` (configurable `50–1_000 ms` via operator preferences). Deliver `tf.kill.latch` and `tf.alerts.ack` **immediately (`0 ms` delay)** ahead of conflated frames, tagging every frame with monotonic server `seq` so UI detects dropped bursts and triggers snapshot resync.

##### Context
Implements `ADR-UI-01` and `ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md` §2.2 & §2.4.

##### Priority
`P0` (Required by UI v1 live views and Phase 2 instant kill-bar lock).

##### Dependencies
- `tf-p1-f8-t4` (Observed router)
- `tf-p0-f5-d3` (NATS Core subjects)

##### Predecessors
- `tf-p1-f8-t4`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-api-gateway ws::stream::tests::kill_latch_bypasses_150ms_conflation`

##### Activity Log
- `2026-12-27`: Task authored with exact `0 ms` `tf.kill.latch` bypass.

##### Decisions
- Sent `tf.kill.latch` via a dedicated priority select branch so even a full conflation bucket never delays safety lock frames.

---

#### `tf-p1-f8-t6` — Wire `--dump-openapi`, TS SDK Generation

- **Bead ID:** `tf-p1-f8-t6`
- **Parent:** `tf-p1-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `services/api-gateway/src/openapi.rs`, `ui/src/api/schema.d.ts`

##### Objective
Wire the `--dump-openapi` CLI flag on `tf-api-gateway` emitting deterministic OpenAPI 3.1 JSON (`docs/openapi/truefill.v1.json`) and regenerate `ui/src/api/schema.d.ts` via `make contracts` with zero drift.

##### Description
Aggregate all Phase 1 `utoipa` paths/schemas (`/api/v1/rules/*`, `/api/v1/screener/*`, `/api/v1/fleet/*`, `/api/v1/brokers/*`, `/api/v1/instruments/chain`, `/api/v1/jobs/*`, `/api/v1/system/*`, `/healthz`, `/readyz`) into `ApiDoc`. Short-circuit `main()` when `--dump-openapi` is passed (zero DB/Valkey/NATS connections required). Commit deterministic `docs/openapi/truefill.v1.json` and run `make contracts` (`openapi-typescript`) producing `ui/src/api/schema.d.ts`. Confirm zero floating-point monetary fields exist in the dumped schema.

##### Context
Satisfies `ARCH-06`, `PRE-UI-02`, and `API_DESIGN_AND_CONTRACTS.md` §2.1.

##### Priority
`P0` (Blocks UI v1 typed client `tf-p1-f9-t1` and EG-P1-6).

##### Dependencies
- `tf-p1-f1-t5` (C10 `/api/v1/rules/*` routes)
- `tf-p1-f8-t4` (`observe_router` + `ARCH-06` wiring)
- `tf-p1-f8-t5` (Stream proxy route registration)

##### Predecessors
- `tf-p1-f1-t5`, `tf-p1-f8-t4`, `tf-p1-f8-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `make contracts && git diff --exit-code docs/openapi/truefill.v1.json ui/src/api/schema.d.ts`

##### Activity Log
- `2026-12-27`: Task authored with deterministic offline `--dump-openapi` execution.

##### Decisions
- Short-circuited `--dump-openapi` before pool initialization so CI generates contracts without spinning up Postgres or OpenBao.

---

---

### Feature `tf-p1-f9` — Build UI v1 Command Center Views

#### `tf-p1-f9` — Build UI v1 Cockpit Foundation

- **Bead ID:** `tf-p1-f9`
- **Parent:** `tf-p1`
- **Type:** `feature`
- **Estimated Effort:** `~20 min` (`4` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** UI (`ui/src/lib/api.ts`, `ui/src/views/*`)

##### Objective
Build UI v1 typed API client (`ui/src/lib/api.ts`) plus plain-English, non-technical operational Phase 1 views (zero `C01..C23` codes in UI strings; styled from bundled `design/paper/` UI assets — `64` base boards expanded to **`102` Paper screens** in `tf-p4-f11-t6` — per `ADR-UI-04`/`ADR-UI-05`): **Home** (broker status & live capital strip), **Option Chain**, **Daily Tasks & Storage** (circular radar, daily jobs, disk gauge), and hooks for **Symbol Picker** & **This Machine & Backup** (`tf-p1-f10-t6`).

##### Description
Delivers the read-focused solo-operator visibility layer for Phase 1's 5 live capture sessions (`EG-P1-1`) with zero Black-76/SPAN/tax arithmetic in TypeScript (`FR-UI-03`), strict `tsc --noEmit`, and `NetworkOnly` PWA service-worker isolation.

##### Context
Grounded in [`UI_operator_command_center.md`](../../spec/components/UI_operator_command_center.md) and [`API_DESIGN_AND_CONTRACTS.md`](../../spec/pillars/API_DESIGN_AND_CONTRACTS.md).

##### Priority
`P1` (Required for operator oversight during Phase 1 live market sessions).

##### Dependencies
- `tf-p1-f8-t6` (Generated `ui/src/api/schema.d.ts`)
- `tf-p1-f8-t5` (`/ws/v1/stream` conflated WS proxy)
- `tf-p1-f1-t5` (C10 `/api/v1/rules/upcoming`)
- `tf-p1-f2-t6` (C11 DAG run status endpoints)
- `tf-p1-f5-t4` (C01 health + recon endpoints)

##### Predecessors
- `tf-p1-f8-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `npm --prefix ui run typecheck && npm --prefix ui run lint && npm --prefix ui test -- --run`

##### Activity Log
- `2026-12-27`: Feature bead authored with 4 atomic leaves `tf-p1-f9-t1..t4`.

##### Decisions
- Enforced zero client-side pricing/risk math (`FR-UI-03`) and strict integer `_1e4`/`_paise` display formatting helpers only.

---

#### `tf-p1-f9-t1` — Create Typed API Client `api.ts`

- **Bead ID:** `tf-p1-f9-t1`
- **Parent:** `tf-p1-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** UI (`ui/src/lib/api.ts`)

##### Objective
Create `ui/src/lib/api.ts` wrapping `openapi-fetch` over generated `ui/src/api/schema.d.ts` with automatic `X-CSRF-Token`, `X-Idempotency-Key` UUIDv4 injection, RFC 7807 `ErrorBody` parsing, and `X-TrueFill-Api-Version` mismatch detection.

##### Description
Configure `createClient<paths>({ baseUrl: '/api/v1', credentials: 'include' })`. Attach middleware adding `X-CSRF-Token` and generated `X-Idempotency-Key` on `POST`/`PUT`/`PATCH`/`DELETE`, surfacing typed `ApiProblemError` from `application/problem+json` responses, and firing a reload-banner callback if `X-TrueFill-Api-Version` changes mid-session (`EC-UI-15`). Add pure display formatters `formatPaiseInr(i64)` and `formatPrice1e4(i64)` without float math.

##### Context
Enforces compile-time API parity with `services/api-gateway` (`PRE-UI-02`).

##### Priority
`P1` (Shared dependency for all UI v1–v4 views).

##### Dependencies
- `tf-p1-f8-t6` (`ui/src/api/schema.d.ts` generated)

##### Predecessors
- `tf-p1-f8-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `npm --prefix ui run typecheck && npm --prefix ui test -- --run src/lib/api.test.ts`

##### Activity Log
- `2026-12-27`: Task authored with RFC 7807 parsing and version-header drift check.

##### Decisions
- Kept browser storage empty of secrets or session tokens; auth relies strictly on `HttpOnly` `SameSite=Strict` cookies.

---

#### `tf-p1-f9-t2` — Build Broker Health, OAuth View

- **Bead ID:** `tf-p1-f9-t2`
- **Parent:** `tf-p1-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** UI (`ui/src/views/BrokerFeedHealth.tsx`)

##### Objective
Build the **Home** Broker Feed Health panel (zero `C01..C23` codes in UI copy; `design/paper/` tokens per `ADR-UI-04`/`ADR-UI-05`, `"6-Digit Phone Code (Authenticator App)"` prompt copy instead of TOTP jargon) showing live status dots for all 3 segment-locked brokers (`Dhan` F&O, `Zerodha` EQ, `Fyers` MCX), live available cash/collateral (`LiveBrokerAccountState`), feed p95 latency (`µs`), active socket counts, reconciliation diff table, and one-click manual OAuth deep-link modal with `X-TOTP-Code` submission for `ManualAuthRequired` accounts.

##### Description
Hydrate from `GET /api/v1/brokers/health` and `GET /api/v1/brokers/reconciliation/diffs` via `ui/src/lib/api.ts`, updating live from `/ws/v1/stream`. Display explicit amber `MANUAL AUTH REQUIRED` badges with the deep-link button completing `POST /api/v1/brokers/{id}/manual-auth` (`X-TOTP-Code` prompt; zero auto-CAPTCHA attempts). Show `3 s` stale-feed warning dot whenever socket heartbeat ages past `3_000 ms`.

##### Context
Supports the solo operator morning login recovery loop (`<= 1 min` click-to-online) when a broker triggers anti-bot protection.

##### Priority
`P1` (Direct UI receiver for C12 `P0` manual auth alert links).

##### Dependencies
- `tf-p1-f9-t1` (`ui/src/lib/api.ts`)
- `tf-p1-f5-t4` (Reconciliation diff endpoint)

##### Predecessors
- `tf-p1-f9-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `npm --prefix ui run typecheck && npm --prefix ui test -- --run src/views/BrokerFeedHealth.test.tsx`

##### Activity Log
- `2026-12-27`: Task authored with manual OAuth modal and stale-dot indicator.

##### Decisions
- Masked `request_token` input (`type="password"`) and cleared component state immediately after submit.

---

#### `tf-p1-f9-t3` — Build L5 Option Chain Viewer

- **Bead ID:** `tf-p1-f9-t3`
- **Parent:** `tf-p1-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** UI (`ui/src/views/L5OptionChain.tsx`)

##### Objective
Build virtualized **Option Chain** (`L5OptionChain.tsx`, `/chain`, plain-English labels with zero `C01..C23` codes in UI copy, `design/paper/` tokens per `ADR-UI-04`/`ADR-UI-05`) rendering CE/PE strike ladders, expandable 5-level bid/ask depth, backend-computed Black-76 Greeks/SVI IV/GEX, and provenance badges (`LIVE_REAL`, `HIST_REAL`, `BACKFILL_SYNTH`).

##### Description
Use `@tanstack/react-virtual` to render large NSE/BSE/MCX expiry strike ladders smoothly at `60 fps` under `150 ms` conflated `/ws/v1/stream` updates. Fetch initial state from `GET /api/v1/instruments/chain?exchange=...&underlying=...&expiry=...&strikes_around_atm=10`. Render exact backend integer prices via `formatPrice1e4` with zero frontend Greeks calculation (`FR-UI-03`). Highlight `FLAG_CROSSED` / `BACKFILL_SYNTH` rows distinctly for instant C13 quality auditing.

##### Context
Canonical View 2 from `UI_operator_command_center.md` L386.

##### Priority
`P1` (Primary live visual verification tool for EG-P1-1 tick quality).

##### Dependencies
- `tf-p1-f9-t1` (`ui/src/lib/api.ts`)
- `tf-p1-f8-t5` (`/ws/v1/stream`)

##### Predecessors
- `tf-p1-f9-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `npm --prefix ui run typecheck && npm --prefix ui test -- --run src/views/L5OptionChain.test.tsx`

##### Activity Log
- `2026-12-27`: Task authored matching `UI_operator_command_center.md` View 2.

##### Decisions
- Used TanStack Virtual row windowing so 200+ strike option chains avoid DOM thrash during expiry-day bursts.

---

#### `tf-p1-f9-t4` — Build Circular Radar, Jobs DAG View

- **Bead ID:** `tf-p1-f9-t4`
- **Parent:** `tf-p1-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** UI (`ui/src/views/JobsPipeline.tsx`)

##### Objective
Build **Daily Tasks & Storage** (`JobsPipeline.tsx`, `/jobs`, plain-English labels with zero `C01..C23` codes in UI copy, `design/paper/` tokens per `ADR-UI-04`/`ADR-UI-05`) combining the `T-7d/T-3d/T-1d` Circular Radar panel, daily pre-market readiness task graph, DLQ replay action, and single-host `host_probe` disk free-space gauge.

##### Description
Fetch upcoming circulars from `GET /api/v1/rules/upcoming?horizon_days=30` (flagging `requires_governance_regate` rows in amber) and active/recent job runs + DLQ items from C11 endpoints, updating live via `/ws/v1/stream` `tf.jobs.events`. Show Lane 1–3 badges, `HARD_BLOCK` vs `DEGRADED_CONTINUE` node edges, `checkpoint_json` progress bars (`progress_pct`), NVMe free percentage (`< 20%` amber, `< 15%` crimson matching C11 pause guard), and operator DLQ replay button (`POST /api/v1/jobs/dlq/{dlq_id}/replay`).

##### Context
Canonical View 5 from `UI_operator_command_center.md` L389 and C10 Circular Radar surface.

##### Priority
`P1` (Gives single-pane morning visibility for EG-P1-2 Pre-Market DAG and regulatory watch).

##### Dependencies
- `tf-p1-f9-t1` (`ui/src/lib/api.ts`)
- `tf-p1-f1-t5` (`GET /api/v1/rules/upcoming`)
- `tf-p1-f2-t6` (C11 DAG run status model)

##### Predecessors
- `tf-p1-f9-t1`, `tf-p1-f1-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `npm --prefix ui run typecheck && npm --prefix ui test -- --run src/views/JobsPipeline.test.tsx`

##### Activity Log
- `2026-12-27`: Task authored combining C10 Circular Radar and C11 Jobs DAG monitoring.

##### Decisions
- Rendered NVMe warning thresholds (`20%` amber, `15%` crimson) directly aligned with C11 Lane 3 preemption triggers.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P1_f4_f5_c01_brokers_and_black76](P1_f4_f5_c01_brokers_and_black76.md) | [P1_f6_f7_c13_lakehouse_and_updaters](P1_f6_f7_c13_lakehouse_and_updaters.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
