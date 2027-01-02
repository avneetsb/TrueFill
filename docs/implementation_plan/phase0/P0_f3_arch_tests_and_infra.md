# TrueFill Implementation Plan — Phase 0 (`tf-p0-f3`): `ARCH-01..13` Fitness Gates & Hybrid Infra Overlay

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p0-f3` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P0_F3["tf-p0-f3\n(Atomic Leaf Beads)"]
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P0_F3 f0
```

---
## 4. Feature `tf-p0-f3` — Enforce `ARCH-01..13` Rules & Hybrid Infra Overlay

#### `tf-p0-f3` — Enforce `ARCH-01..13` Rules and Hybrid Infra Overlay
- **Bead ID:** `tf-p0-f3`
- **Parent:** `tf-p0`
- **Type:** `feature`
- **Estimated Effort:** `~35 min (8 atomic leaves < 5 min each)`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/arch-tests`, `compose.native.yaml`, `infra/.env.host-auto`, `infra/egress/envoy.yaml`, `infra/ingress/Caddyfile`, `infra/openbao/policies/`, `Makefile`, [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [Coding & DoD](../../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)

##### Objective
Encode all `13` executable architectural fitness tests (`ARCH-01`..`ARCH-13`) in `crates/arch-tests` and author the hardened hybrid Apple Silicon Compose overlay (parameterized by auto-detected `infra/.env.host-auto` from `crates/tf-compute::host_probe` / `tf-cli host detect`), Envoy static-IP allowlist, Caddy OOB kill ingress, OpenBao HCL policies, and TrueFill `Makefile` targets.

##### Description
Splits the 13 `syn 2.0` / `cargo_metadata` / SQL fitness rules into four tasks (`tf-p0-f3-t1..t4`, with `t4` covering `ARCH-10..13` including C22 `ActiveUniverseSnapshot` & `host_session_locks`) and configures the four infra layers (`tf-p0-f3-t5..t8`) honoring every `S5`–`S9` scaffold constraint.

##### Context
Exact specifications taken verbatim from Pillar 3 Sections 5–6 and Pillar 8 Section 4.1.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f1` (`tf-p0-f1-t6`)
- `tf-p0-f2` (`tf-p0-f2-t1`, `tf-p0-f2-t6`, `tf-p0-f2-t7`, `tf-p0-f2-t8`)

##### Predecessors
- `tf-p0-f1`, `tf-p0-f2`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`ARCH-01`..`ARCH-13` match Pillar 8 table; ports/routes/HCL match Pillars 2 & 3).
- [ ] Workspace safety lints green (`arch-tests` passes with zero non-test clippy suppressions).
- [ ] Zero plaintext secrets in Compose, Envoy, Caddy, or HCL files.
- [ ] `cargo test -p arch-tests` and `docker compose -f compose.yaml -f compose.native.yaml config -q` pass.
- [ ] Verification evidence recorded for all `8` leaves (`tf-p0-f3-t1`..`tf-p0-f3-t8`).
- [ ] **Single Machine Verifier:** `cargo test -p arch-tests && docker compose -f compose.yaml -f compose.native.yaml config -q`

##### Activity Log
- `2026-12-27` — Feature decomposed into 8 atomic leaves.

##### Decisions
- Keep every existing scaffold `arch-tests` rule intact; add `ARCH-01`..`ARCH-13` as dedicated test files under `crates/arch-tests/tests/`.

---

#### `tf-p0-f3-t1` — Implement `ARCH-01..03` guards in `arch-tests`
- **Bead ID:** `tf-p0-f3-t1`
- **Parent:** `tf-p0-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/arch-tests/tests/{kernel_determinism,unsafe_allowlist,chaos_prod_ban}.rs`, [Coding & DoD](../../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)

##### Objective
Implement compile-time fitness gates `ARCH-01` (pure kernel determinism), `ARCH-02` (exact 2-crate `unsafe` allowlist), and `ARCH-03` (`tf-chaos` banned from all production binaries).

##### Description
Add three test files using `syn 2.0` and `cargo_metadata`:
- `ARCH-01`: bans `SystemTime`, `Instant`, `Utc::now`, `Local::now`, `thread_rng`, `rand::random`, `getrandom`, `fastrand`, `HashMap`, `HashSet`, `std::net`, `std::fs`, `std::env`, `std::process`, `tokio`, `reqwest`, `sqlx`, `sea_orm`, `async_nats`, `redis`, `deadpool_redis` in `tf-kernel`, `tf-oms`, `tf-rms`, `tf-strategy`, `tf-position`, `tf-regime`, `tf-constraints`, and pure modules of `tf-governance`.
- `ARCH-02`: asserts `unsafe_code = "forbid"` everywhere except `["tf-sys-apple", "tf-shm"]`, and verifies `#![deny(unsafe_op_in_unsafe_fn)]`, `#![deny(clippy::undocumented_unsafe_blocks)]`, and `0` `pub unsafe fn` exports in both leaves.
- `ARCH-03`: walks `cargo_metadata` verifying `tf-chaos` never enters `normal` or `build` deps of any production binary.

##### Context
Verbatim match to Pillar 8 Section 4.1 (`ARCH-01`, `ARCH-02`, `ARCH-03`).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t1`
- `tf-p0-f2-t8`

##### Predecessors
- `tf-p0-f2-t1`, `tf-p0-f2-t8`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all 3 test function names and banned lists match Pillar 8 Section 4.1).
- [ ] Workspace safety lints green (`arch-tests` compiles cleanly under `-D warnings`).
- [ ] Zero plaintext secrets.
- [ ] Negative fixture unit tests prove each AST guard actually catches violations.
- [ ] Green test output recorded in Activity Log.
- [ ] **Single Machine Verifier:** `cargo test -p arch-tests --test kernel_determinism --test unsafe_allowlist --test chaos_prod_ban`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 8 Section 4.1.

##### Decisions
- Run `ARCH-01` across all pure crates immediately on empty skeletons so every future PR is guarded from line 1.

---

#### `tf-p0-f3-t2` — Implement `ARCH-04..06` guards in `arch-tests`
- **Bead ID:** `tf-p0-f3-t2`
- **Parent:** `tf-p0-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/arch-tests/tests/{autofactory_isolation,pool_enforcement,gateway_contracts}.rs`, [Coding & DoD](../../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)

##### Objective
Implement `ARCH-04` (C17 AutoFactory live isolation), `ARCH-05` (mandatory `app-pools`), and `ARCH-06` (`observe_router` + `--dump-openapi` contract check).

##### Description
Add three test files:
- `ARCH-04`: verifies zero transitive Cargo edges from `services/research-worker` (when present) to `tf-brokers`, `LiveBrokerRouter`, or OpenBao Ed25519 signer, and verifies `infra/openbao/policies/autofactory.hcl` (once created in `tf-p0-f3-t8`) denies `secret/truefill/broker/*` and `transit/keys/truefill-cert-signer`.
- `ARCH-05`: `syn 2.0` visitor forbids direct `PgPoolOptions::new`, `Database::connect`, `deadpool_redis::Config`, `redis::Client::open`, or `async_nats::connect` outside `app-pools`.
- `ARCH-06`: preserves scaffold's `observe_router` + `--dump-openapi` verification and checks exact byte-equality when `docs/openapi/truefill.v1.json` exists.

##### Context
Verbatim match to Pillar 8 Section 4.1 (`ARCH-04`, `ARCH-05`, `ARCH-06`) and scaffold rule `S6`.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t1`

##### Predecessors
- `tf-p0-f2-t1`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (exact test paths and forbidden symbols match Pillar 8 Section 4.1).
- [ ] Workspace safety lints green (`clippy -p arch-tests -D warnings` clean).
- [ ] Zero plaintext secrets.
- [ ] All 3 fitness tests pass against current workspace.
- [ ] Green test output recorded in Activity Log.
- [ ] **Single Machine Verifier:** `cargo test -p arch-tests --test autofactory_isolation --test pool_enforcement --test gateway_contracts`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 8 Section 4.1.

##### Decisions
- Skip missing future service directories gracefully with explicit allowlisted list until Phase 1–3 creates them, while still failing on any present violation.

---

#### `tf-p0-f3-t3` — Implement `ARCH-07..09` guards in `arch-tests`
- **Bead ID:** `tf-p0-f3-t3`
- **Parent:** `tf-p0-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/arch-tests/tests/{migration_safety,kernel_constructor,float_free_money}.rs`, [Coding & DoD](../../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)

##### Objective
Implement `ARCH-07` (reversible SQL migration + domain CHECK guards), `ARCH-08` (mandatory `Kernel::new` safety params), and `ARCH-09` (float-free exact money accounting modules).

##### Description
Add three test files:
- `ARCH-07`: inspects `crates/app-migrations/src/m*.rs` requiring paired `up`/`down`, forbidding unguarded `DROP TABLE`/`TRUNCATE`, and asserting (when present) `tax_trade_fills` carries `CHECK (mode = 'LIVE')` plus `CHECK (is_virtual_netting = FALSE)`, C10 defines `EXCLUDE USING gist`, and C14 defines `trg_prevent_counter_decrement`.
- `ARCH-08`: when `Kernel::new` exists in `tf-kernel`, asserts mandatory `PolicySet`, `CertCache`, `WatchdogShmRegion`, `Arc<RulesSnapshot>`, and `SpanSnapshot` parameters and forbids `impl Default for Kernel`.
- `ARCH-09`: `syn 2.0` `TypePath` visitor rejects `f32`/`f64` inside `tf-rms::charges`, `tf-ledger::waterfall`, `tf-tax::{fifo,advance_tax,export}`, and `tf-core::fixed_point`.

##### Context
Verbatim match to Pillar 8 Section 4.1 (`ARCH-07`, `ARCH-08`, `ARCH-09`).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t1`

##### Predecessors
- `tf-p0-f2-t1`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all 3 fitness assertions match Pillar 8 Section 4.1 verbatim).
- [ ] Workspace safety lints green (`clippy -p arch-tests -D warnings` clean).
- [ ] Zero plaintext secrets.
- [ ] `ARCH-07` passes on existing scaffold migrations `m0001..m0006`; `ARCH-09` validates `tf-core::fixed_point`.
- [ ] Green test output recorded in Activity Log.
- [ ] **Single Machine Verifier:** `cargo test -p arch-tests --test migration_safety --test kernel_constructor --test float_free_money`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 8 Section 4.1.

##### Decisions
- Add `tf-core::fixed_point` to `ARCH-09`'s scan set immediately so no float ever sneaks into core money math.

---

#### `tf-p0-f3-t4` — Implement `ARCH-10..13` guards in `arch-tests`
- **Bead ID:** `tf-p0-f3-t4`
- **Parent:** `tf-p0-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/arch-tests/tests/{secret_hygiene,metal_precision_boundary,supply_chain_gate,screener_fleet_boundary}.rs`, [Coding & DoD](../../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)

##### Objective
Implement `ARCH-10` (secret hygiene), `ARCH-11` (Metal precision boundary), `ARCH-12` (layer hygiene, `publish = false`, zero non-test lint suppressions, and `cargo deny check`), and `ARCH-13` (C22 `ActiveUniverseSnapshot` subscription boundary & `host_session_locks` pre-flight lock).

##### Description
Add four test files:
- `ARCH-10`: `syn 2.0` flags struct fields matching `*(secret|token|totp|mpin|password|api_key)*` typed as raw `String` instead of `app_core::SecretString` (`tf_core::SecretString`), flags direct `jiff` or `chrono_tz` imports outside `tf-core::time` (S7), and checks `app-notify` dispatch functions accept `RedactedText` when wired.
- `ARCH-11`: verifies `tf-sys-apple` / Metal shader input structs never import `Price` or `Paise`, and asserts `tf-kernel` holds zero direct Cargo dependency edge to `tf-sys-apple`.
- `ARCH-12`: asserts `publish = false` on all internal workspace crates (S1), `crates/` never depend on `services/`, services never cross-import, zero non-test `#[allow(clippy::unwrap_used|expect_used|panic)]`, and verifies `cargo deny check` exits `0`.
- `ARCH-13`: enforces that `C01`/`C04`/`C17` consume universe subscriptions solely through C22 `ActiveUniverseSnapshot` (`tf.screener.universe_updated` / `tf:screener:universe:active`), bans `tf-screener` from importing `tf_ledger::registry` (`edge_probe` isolation), and asserts `host_session_locks` single-host pre-flight locking exists in `C01`, `C09`, and `C19` boot paths (`RACE-19`).

##### Context
Verbatim match to Pillar 8 Section 4.1 (`ARCH-10`, `ARCH-11`, `ARCH-12`, `ARCH-13`) plus scaffold rules `S1`, `S4`, `S7`, `S8`.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t6`
- `tf-p0-f2-t7`
- `tf-p0-f2-t9`

##### Predecessors
- `tf-p0-f2-t6`, `tf-p0-f2-t7`, `tf-p0-f2-t9`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all 4 fitness tests match Pillar 8 Section 4.1 and `S1`/`S4`/`S7`/`S8`/`ARCH-13`).
- [ ] Workspace safety lints green (zero non-test `#[allow(clippy::...)]` suppressions).
- [ ] Zero plaintext secrets in workspace structs.
- [ ] All 4 fitness tests pass cleanly.
- [ ] Green test output recorded in Activity Log.
- [ ] **Single Machine Verifier:** `cargo test -p arch-tests --test secret_hygiene --test metal_precision_boundary --test supply_chain_gate --test screener_fleet_boundary`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 8 Section 4.1.
- `2026-12-28` — Extended with `ARCH-13` (C22 `ActiveUniverseSnapshot` boundary + `host_session_locks` single-host lock).

##### Decisions
- Check `jiff` / `chrono_tz` isolation inside `ARCH-10` to enforce `tf-core::time` (`jiff 1.1.1`) facade strictly and prevent `RUSTSEC-2026-0543` regressions.

---

#### `tf-p0-f3-t5` — Create `compose.native.yaml` hybrid Apple Silicon overlay
- **Bead ID:** `tf-p0-f3-t5`
- **Parent:** `tf-p0-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `compose.native.yaml`, [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [Naming Registry](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md)

##### Objective
Author `compose.native.yaml` binding stateful infra strictly to `127.0.0.1`, raising PostgreSQL `max_connections=150` under the `<= 64` per-service pool budget (S5), omitting `disable_mlock` on OpenBao (S9), and disabling containerized `ml-service` for native Metal mode.

##### Description
Write `compose.native.yaml` matching Pillar 3 Section 5.1:
- Bind `db` (`127.0.0.1:5432`), `redis` (`127.0.0.1:6379`), `nats` (`127.0.0.1:4222`, `127.0.0.1:8222`), `openbao` (`127.0.0.1:8200`), `egress` (`127.0.0.1:3128`, admin `:9901` internal), `tempo:2.7.2` (`127.0.0.1:3200` `/ready`, OTLP `127.0.0.1:4318`), `ollama` (`127.0.0.1:11434`).
- Override `db` command with `-c max_connections=150` while keeping `DB_POOL_MAX_CONNECTIONS=16` (validated `<= 64` in `AppConfig::validate()`).
- Verify OpenBao config contains zero `disable_mlock` directive (S9 — OpenBao 2.7.4 rejects it).
- Verify all Rust service `Dockerfile` builders (`services/*/Dockerfile`, `bins/*/Dockerfile`) pin `rust:1.100-*` (e.g., `rust:1.100-slim-bookworm`) matching `rust-toolchain.toml` (`1.100.1`) (S9).
- Configure `api-gateway` (`:3000`, `axum = { workspace = true, features = ["ws", "multipart"] }` in `services/api-gateway/Cargo.toml`) with `host.docker.internal:host-gateway`, `TF_WATCHDOG_OOB_URL=http://host.docker.internal:9199/oob-kill/trip`, and `TF_ML_SERVICE_URL=http://host.docker.internal:3001`.
- Gate Docker `ml-service` (`:3001`) behind `profiles: ["linux-ml-only"]`.

##### Context
Grounded in Pillar 3 Section 5.1 and `rust-app-scaffold/docs/context/PITFALLS_LEDGER.md` (PG connection budget + OpenBao 2.x `disable_mlock` removal).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f1-t6`

##### Predecessors
- `tf-p0-f1-t6`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all ports match Pillar 2 Section 5.2; zero `0.0.0.0` binds on stateful infra).
- [ ] Workspace safety lints green (`max_connections=150`, per-service pool cap `<= 64` intact).
- [ ] Zero plaintext secrets; zero `disable_mlock` anywhere in OpenBao configs.
- [ ] `docker compose -f compose.yaml -f compose.native.yaml config -q` exits `0`.
- [ ] Validated config snippet recorded in Activity Log.
- [ ] **Single Machine Verifier:** `docker compose -f compose.yaml -f compose.native.yaml config -q && grep -q 'max_connections=150' compose.native.yaml && ! grep -rn 'disable_mlock' infra/openbao/ compose.native.yaml`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 3 Section 5.1 and scaffold pitfalls ledger.

##### Decisions
- Default `mem_limit` caps parameterize cleanly via auto-detected `infra/.env.host-auto` (generated by `crates/tf-compute::host_probe` / `tf-cli host detect`, `Docker RAM = clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`, `TF_OLLAMA_ENABLED = (total_ram_gb >= 64)`) passed with `--env-file infra/.env.host-auto` across Macs and unknown Linux/macOS cloud VMs (scaffolded in `tf-p0-f2-t9`).

---

#### `tf-p0-f3-t6` — Configure Envoy `CONNECT` static-IP allowlist
- **Bead ID:** `tf-p0-f3-t6`
- **Parent:** `tf-p0-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `infra/egress/envoy.yaml`, `compose.yaml`, [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md)

##### Objective
Configure `truefill-egress` (`envoyproxy/envoy:v1.40.0`) as a strict HTTP `CONNECT` / TLS forward proxy enforcing the SEBI static-IP FQDN allowlist with a Bash `/dev/tcp` HTTP/1.1 healthcheck (S9).

##### Description
Update `infra/egress/envoy.yaml` permitting solely the exact Pillar 3 Section 5.2 FQDNs on port `443`:
- Dhan (`BrokerId=1`, F&O): `api.dhan.co`, `api-feed.dhan.co`, `auth.dhan.co`
- Zerodha (`BrokerId=2`, EQ): `api.kite.trade`, `ws.kite.trade`, `kite.zerodha.com`
- Fyers (`BrokerId=3`, MCX): `api-t1.fyers.in`, `socket.fyers.in`, `data-socket.fyers.in`
- Exchanges: `archives.nseindia.com`, `www.nseindia.com`, `www.bseindia.com`, `www.mcxindia.com`
- Alerts: `api.telegram.org`, `ntfy.sh`
Return HTTP `403 Forbidden` for every unlisted host and increment `tf_egress_denied_total`. Listen on proxy port `:3128` (admin `:9901`). Enable HTTP `CONNECT` upgrade support with `connect_matcher` covering **both** `host` and `host:443` forms for every allowlisted FQDN, reuse `app_pools::validate_external_url_with_proxy` with `reqwest` `.no_proxy(...)` for internal Compose DNS names (`truefill-db`, `truefill-redis`, `truefill-nats`, `truefill-openbao`, `truefill-api-gateway`, `truefill-event-worker`, `truefill-ml-service`, `truefill-tempo`, `truefill-prometheus`, `truefill-ollama`), and preserve scaffold's Bash `/dev/tcp/127.0.0.1/9901` HTTP/1.1 `/ready` healthcheck in `compose.yaml` (Envoy minimal image lacks `curl`/`wget` and rejects HTTP/1.0 with `426`).

##### Context
Exact allowlist from Pillar 3 Section 5.2; healthcheck verified in `rust-app-scaffold/compose.yaml` line 82.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f1-t6`

##### Predecessors
- `tf-p0-f1-t6`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all `15` exact 3-broker/exchange/alert FQDNs present; default action returns `403`; AngelOne & Upstox removed).
- [ ] Workspace safety lints green (valid Envoy v3 config syntax).
- [ ] Zero plaintext secrets in `envoy.yaml`.
- [ ] Bash `/dev/tcp/127.0.0.1/9901` HTTP/1.1 healthcheck preserved intact (S9).
- [ ] Config validation result recorded in Activity Log.
- [ ] **Single Machine Verifier:** `grep -q 'api.dhan.co' infra/egress/envoy.yaml && grep -q 'api.kite.trade' infra/egress/envoy.yaml && grep -q 'api-t1.fyers.in' infra/egress/envoy.yaml && ! grep -qE 'angelone|upstox' infra/egress/envoy.yaml && grep -q '/dev/tcp/127.0.0.1/9901' compose.yaml`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 3 Section 5.2 and scaffold Envoy pitfall.

##### Decisions
- Block raw IP egress unconditionally so no service can bypass domain-level allowlisting.

---

#### `tf-p0-f3-t7` — Configure Caddy OOB kill ingress routes
- **Bead ID:** `tf-p0-f3-t7`
- **Parent:** `tf-p0-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `infra/ingress/Caddyfile`, `ui/nginx.conf`, [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md)

##### Objective
Configure `truefill-ingress` (`caddy:2.11.9-alpine`, `:80/:443`) routing `/oob-kill/trip` at highest priority without rate limiting at `# FACTORY_ANCHOR:caddy_routes`, and configure `truefill-ui` (`alpine:3.23` + patched unprivileged `nginx:8080`, `ui/nginx.conf`, temp dirs `/tmp/*`).

##### Description
Update `infra/ingress/Caddyfile` (inserting routes at `# FACTORY_ANCHOR:caddy_routes`) matching Pillar 3 Section 5.3:
- Priority 1: `handle /oob-kill/trip` with `Cache-Control "no-store"`, `flush_interval -1`, `dial_timeout 1s`, `response_header_timeout 3s` -> `truefill-api-gateway:3000`.
- Priority 2: `handle /ws/v1/stream` with `flush_interval -1` -> `truefill-api-gateway:3000`.
- Priority 3: `handle /api/v1/*` and `handle /webhooks/v1/*` -> `truefill-api-gateway:3000`.
- Priority 4: fallback `handle` -> `truefill-ui:8080`.
Ensure `services/api-gateway/Cargo.toml` declares `axum = { workspace = true, features = ["ws", "multipart"] }` for WebSocket and multipart upload routes. Configure `truefill-ui` on `alpine:3.23` running patched unprivileged `nginx:8080` (`ui/nginx.conf`) with all nginx temp dirs (`client_body_temp_path`, `proxy_temp_path`, `fastcgi_temp_path`, `uwsgi_temp_path`, `scgi_temp_path`) under `/tmp/*` for `read_only: true` rootfs.

##### Context
Grounded in `rust-app-scaffold v1.2.3` ingress topology (Caddy `:80/:443` `truefill-ingress` + unprivileged `nginx:8080` `truefill-ui`) and Pillar 3 Section 5.3.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f1-t6`

##### Predecessors
- `tf-p0-f1-t6`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`/oob-kill/trip`, `/ws/v1/stream`, `/api/v1/*`, `/webhooks/v1/*` -> `truefill-api-gateway:3000`, fallback -> `truefill-ui:8080` order exact).
- [ ] Workspace safety lints green (`caddy validate` and `nginx -t` exit `0`).
- [ ] Zero plaintext secrets or TLS private keys committed.
- [ ] `truefill-ui` runs `alpine:3.23` + patched unprivileged `nginx:8080` (`ui/nginx.conf`, temp dirs `/tmp/*` for `read_only: true` rootfs).
- [ ] Validation output recorded in Activity Log.
- [ ] **Single Machine Verifier:** `grep -q '/oob-kill/trip' infra/ingress/Caddyfile && grep -q 'FACTORY_ANCHOR:caddy_routes' infra/ingress/Caddyfile && grep -q 'truefill-api-gateway:3000' infra/ingress/Caddyfile && grep -q 'truefill-ui:8080' infra/ingress/Caddyfile && grep -q 'listen 8080' ui/nginx.conf && grep -q '/tmp/' ui/nginx.conf`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 3 Section 5.3 and `rust-app-scaffold v1.2.3` Caddy/nginx topology.

##### Decisions
- Listen on Caddy `truefill-ingress` `:80/:443` inside the Tailnet edge bridge; never expose raw `api-gateway:3000` or `truefill-ui:8080` publicly.

---

#### `tf-p0-f3-t8` — Author OpenBao HCL policies with Makefile targets
- **Bead ID:** `tf-p0-f3-t8`
- **Parent:** `tf-p0-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `infra/openbao/policies/*.hcl`, `Makefile`, [Naming Registry](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md), [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md)

##### Objective
Create least-privilege OpenBao HCL token policies isolating live broker secrets from `autofactory`, and append TrueFill's operational `Makefile` targets (`native-build`, `native-up`, `native-down`, `chaos`, `parity`, `release-gate`).

##### Description
1. Author `infra/openbao/policies/{live,paper,watchdog,autofactory,backup}.hcl` strictly omitting `disable_mlock`:
   - `live.hcl`: read `secret/truefill/broker/*`, read `secret/truefill/alert/*`, verify `transit/keys/truefill-cert-signer`.
   - `paper.hcl`: zero access to `secret/truefill/broker/brokers/*` live write tokens.
   - `watchdog.hcl`: read `secret/truefill/kill_switch/emergency_token` + read `secret/truefill/broker/sessions/*` solely for emergency cancel.
   - `autofactory.hcl`: explicit `capabilities = ["deny"]` on `secret/truefill/broker/*` and `transit/keys/truefill-cert-signer` (enforced by `ARCH-04`!).
   - `backup.hcl`: read `secret/truefill/lakehouse/rclone_crypt` only.
2. Append `native-build`, `native-up`, `native-down`, `chaos`, `parity`, and `release-gate` targets verbatim from Pillar 3 Section 6.2 to root `Makefile` (updating `.PHONY`).

##### Context
Exact OpenBao path hierarchy from Pillar 2 Section 2 and exact `Makefile` targets from Pillar 3 Section 6.2.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f3-t5`
- `tf-p0-f3-t6`
- `tf-p0-f3-t7`

##### Predecessors
- `tf-p0-f3-t5`, `tf-p0-f3-t6`, `tf-p0-f3-t7`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`5` HCL policy files + all `6` appended `Makefile` targets match Pillars 2 & 3).
- [ ] Workspace safety lints green (`make -n release-gate` parses cleanly).
- [ ] Zero plaintext secrets and zero `disable_mlock` directives in HCL files; `autofactory.hcl` explicitly denies C01 & cert signer.
- [ ] `cargo test -p arch-tests --test autofactory_isolation` passes against `autofactory.hcl`.
- [ ] Policy & Makefile diff summary recorded in Activity Log.
- [ ] **Single Machine Verifier:** `for p in live paper watchdog autofactory backup; do test -f "infra/openbao/policies/$p.hcl" || exit 1; done && grep -q 'deny' infra/openbao/policies/autofactory.hcl && for t in native-build native-up chaos parity release-gate; do grep -q "^$t:" Makefile || exit 1; done && ! grep -rn 'disable_mlock' infra/openbao/`

##### Activity Log
- `2026-12-27` — Leaf authored from Pillar 2 Section 2 & Pillar 3 Section 6.2.

##### Decisions
- Add `release-gate: check check-migrations contracts parity chaos` calling `cargo deny check` as the single release gate command.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P0_f1_f2_scaffold_and_core](P0_f1_f2_scaffold_and_core.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
