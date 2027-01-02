# Phase 0 Implementation Plan — Bootstrap, Foundation, Spikes & Human Gates (`tf-p0`)

[Implementation Plan Hub](../README.md) | [Bead Dependency Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Master Wiki](../../README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Coding & DoD](../../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Development Lifecycle](../../lifecycle/DEVELOPMENT_LIFECYCLE.md)

---

## 1. Phase 0 Overview & Child Documents

Phase 0 turns the approved specification suite into a verified, dual-architecture (`aarch64-apple-darwin` + `x86_64-unknown-linux-gnu`) Rust workspace built directly on **`rust-app-scaffold v1.2.3`** — complete with the `21` Phase 0 `crates/tf-*` packages (`19` safe + `2` unsafe leaves, incl. `tf-screener`; 22nd crate `tf-analytics` added in Phase 1 `tf-p1-f12-t2` for `22` final `crates/tf-*`: `20` safe + `2` unsafe), hardened `tf-core` domain primitives, `13` Phase 0 executable `crates/arch-tests` fitness rules (`ARCH-01`..`ARCH-13`; `ARCH-14` intraday `MIS`-only & zero-manual-trade gate added in Phase 2 `tf-p2-f13-t3` for **`14` total `ARCH-*` rules**), hybrid Apple Silicon / Envoy / Caddy / OpenBao infrastructure overlays (parameterized by auto-detected `infra/.env.host-auto`), `6` time-boxed technical feasibility spikes, and `3` external human operator gates (`HG-01`..`HG-03`). Workspace totals across Phases 0–4: `370` beads (`52` features, `298` atomic tasks), `18` migrations / `120` tables (`m0007..m0024`), `93` ADRs, `58` RFCs, `26` races, `20` chaos drills (`D01..D20`), `~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap), and `102` Paper screens.

| Child Plan Document | Features Covered | Leaf Count & Types | Scope |
|---|---|---|---|
| [P0_f1_f2_scaffold_and_core.md](P0_f1_f2_scaffold_and_core.md) | `tf-p0-f1`, `tf-p0-f2` | `15` `task` leaves (`< 5 min` each) | Scaffold bootstrap, `deny.toml` bans, `21` `crates/tf-*` skeletons (`tf-screener` in `t9`), `infra/.env.host-auto`, `tf-core` primitives & `jiff 1.1.1` facade |
| [P0_f3_arch_tests_and_infra.md](P0_f3_arch_tests_and_infra.md) | `tf-p0-f3` | `8` `task` leaves (`< 5 min` each) | `ARCH-01..13` (`ARCH-14` in `tf-p2-f13-t3`), `compose.native.yaml`, Envoy `:3128`, Caddy `:80/:443`, `nginx:8080` UI, OpenBao HCL & `Makefile` targets |
| [P0_spikes_and_human_gates.md](P0_spikes_and_human_gates.md) | `tf-p0-f4`, `tf-p0-f5` | `6` `spike` leaves + `3` `decision` leaves (`< 5 min` harness/gate each) | 6 Phase 0 spikes (`<= 4 h` time-box each) converting every technical risk into measured evidence + 3 external human gates (`HG-01`..`HG-03`) |

**Phase 0 Bead Totals:** `1` epic (`tf-p0`) + `5` features (`tf-p0-f1`..`tf-p0-f5`) + `23` tasks + `6` spikes + `3` decisions = **`38` beads** (parent root: `tf-root`).

---

## 2. Phase 0 Dependency DAG (`tf-p0-f1` .. `tf-p0-f5`)

```mermaid
flowchart TB
  ROOT["tf-root\n(TrueFill Master Program)"] --> P0["tf-p0 (epic)\nBootstrap Phase 0 Foundation"]

  subgraph F1["tf-p0-f1: Scaffold v1.2.3 Baseline (6 tasks)"]
    F1T1["t1: init-project.sh\ntruefill"] --> F1T2["t2: remove-demo.sh\n--apply"]
    F1T2 --> F1T3["t3: install-hooks"]
    F1T2 --> F1T4["t4: env-sync"]
    F1T2 --> F1T5["t5: deny.toml bans"]
    F1T3 & F1T4 & F1T5 --> F1T6["t6: make check +\ncargo deny check"]
  end

  subgraph F5["tf-p0-f5: External Human Gates (3 decisions)"]
    D1["d1 (HG-01):\n3 Broker Dev Apps\n(Dhan, Zerodha, Fyers)"]
    D2["d2 (HG-02):\nSEBI Static IPv4"]
    D3["d3 (HG-03):\nOpenBao Quorum +\nhost_probe & USB Vault"]
  end

  subgraph F2["tf-p0-f2: 21 tf-* Crates & tf-core (9 tasks)"]
    F2T1["t1: 20 base tf-*\npublish = false"] --> F2T2["t2: Price / Paise\ni128 Rounding"]
    F2T1 --> F2T3["t3: InstrumentId\nInstrumentKey(u64)"]
    F2T1 --> F2T4["t4: 256 B align(128)\nTickL5"]
    F2T1 --> F2T5["t5: Provenance, BrokerId\nOrderIntent, 22<->18 Tag"]
    F2T1 --> F2T6["t6: SecretString\nZeroizeOnDrop"]
    F2T1 --> F2T7["t7: tf-core::time\njiff Facade"]
    F2T1 --> F2T9["t9: tf-screener (21st)\n+ infra/.env.host-auto"]
    F2T2 & F2T3 & F2T4 & F2T5 & F2T6 & F2T7 --> F2T8["t8: tf-core unit +\nproptest Suite"]
  end

  subgraph F3["tf-p0-f3: ARCH-01..13 (+ARCH-14 in P2) & Hybrid Infra (8 tasks)"]
    F3T1["t1: ARCH-01..03"]
    F3T2["t2: ARCH-04..06"]
    F3T3["t3: ARCH-07..09"]
    F3T4["t4: ARCH-10..13"]
    F3T5["t5: compose.native.yaml\nPG 150 / 64 Pool"]
    F3T6["t6: Envoy CONNECT\nAllowlist + /dev/tcp"]
    F3T7["t7: Caddy /oob-kill\n+ ui nginx:8080"]
    F3T8["t8: OpenBao HCL +\nMakefile Targets"]
    F3T5 & F3T6 & F3T7 --> F3T8
  end

  subgraph F4["tf-p0-f4: 6 Technical Spikes (<= 4 h time-box)"]
    S1["s1: deny.toml\nDry-Run All Pillar 4"]
    S2["s2: Metal MSL Black-76\n16 KiB Zero-Copy"]
    S3["s3: tf-shm 384 B\nkill -9 Watchdog"]
    S4["s4: NIFTY Silver Parquet\nZstd + DataFusion"]
    S5["s5: forust-ml FlatTree\n+ candle-metal CQL"]
    S6["s6: Dhan/Zerodha WS +\nStreaming .spn.zip"]
  end

  P0 --> F1 & F5
  ROOT --> D1 & D2
  F1T6 --> F2T1 & F3T5 & F3T6 & F3T7
  F2T8 --> F3T1
  F2T1 --> F3T2 & F3T3
  F2T6 & F2T7 & F2T9 --> F3T4
  F3T8 --> D3

  F1T5 & F2T1 --> S1
  F2T1 & F2T4 --> S2
  F2T1 & F3T1 --> S3
  F2T4 --> S4
  F2T1 --> S5
  F3T6 & D1 & D2 --> S6

  EXIT["Phase 0 Exit Gate\nLinux make check + ARM64 cargo test\n+ 6/6 Spikes + 3/3 Human Gates"]
  F3T1 & F3T2 & F3T3 & F3T4 & F3T8 --> EXIT
  S1 & S2 & S3 & S4 & S5 & S6 --> EXIT
  D3 --> EXIT

  classDef root fill:#f1f5f9,stroke:#334155,stroke-width:2px,color:#0f172a
  classDef f1 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f2 fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef f3 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef f4 fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef f5 fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef done fill:#bbf7d0,stroke:#166534,stroke-width:2.5px,color:#052e16

  class ROOT,P0 root
  class F1T1,F1T2,F1T3,F1T4,F1T5,F1T6 f1
  class F2T1,F2T2,F2T3,F2T4,F2T5,F2T6,F2T7,F2T8,F2T9 f2
  class F3T1,F3T2,F3T3,F3T4,F3T5,F3T6,F3T7,F3T8 f3
  class S1,S2,S3,S4,S5,S6 f4
  class D1,D2,D3 f5
  class EXIT done
```

---

## 3. Scaffold Integration Rules Summary (`S1`–`S10`)

Every Phase 0 bead inherits and enforces these ten grounded rules derived directly from inspected **`rust-app-scaffold v1.2.3`** (`Rust 1.100.1`, `Edition 2024`, `resolver = "3"`, `rust-version = "1.95"`):

| Rule | Short Name | Grounded Scaffold Requirement | Enforced By |
|---|---|---|---|
| **S1** | Private Crates | Every internal `crates/*/Cargo.toml`, `services/*/Cargo.toml`, and `bins/*/Cargo.toml` sets `publish = false` so `cargo-deny` allows workspace path deps (`allow-wildcard-paths = true`). | `tf-p0-f2-t1`, `ARCH-12` |
| **S2** | `FACTORY_ANCHOR` Discipline | Insert workspace members solely at `# FACTORY_ANCHOR:workspace_members` and future migrations solely at `// FACTORY_ANCHOR:migration_mods` + `// FACTORY_ANCHOR:migration_list`. | `tf-p0-f2-t1` |
| **S3** | Global Lint Posture | Every safe crate declares `[lints] workspace = true` (`unsafe_code = "forbid"`, `unwrap_used/expect_used/panic/clippy::todo/unimplemented/await_holding_lock/exit/dbg_macro = "deny"`). Only `tf-sys-apple` and `tf-shm` opt out of `unsafe_code` while keeping every Clippy deny plus `undocumented_unsafe_blocks = "deny"`. | `tf-p0-f2-t1`, `ARCH-02` |
| **S4** | Supply-Chain Allowlist | `deny.toml` allows exclusively free permissive/weak-copyleft OSS licenses (`wildcards = "deny"`, `unknown-git = "deny"`, `yanked = "deny"`) and explicitly bans `openssl-sys`, `burn-tch`, `burn-flex`, `gemm-f16`, `ort`, and `pyo3`. | `tf-p0-f1-t5`, `tf-p0-f4-s1` |
| **S5** | PG Connection Budget | Single-machine PostgreSQL runs `max_connections = 150` in TrueFill `compose.native.yaml` (upgraded from scaffold's `100`), while `AppConfig::validate()` retains the strict per-service cap `<= 64` (`DB_POOL_MAX_CONNECTIONS = 16` default). | `tf-p0-f3-t5`, `ARCH-05` |
| **S6** | Mandatory `app-pools` | No service or `crates/tf-*` crate outside `app-pools` constructs raw `PgPoolOptions`, `Database::connect`, `redis::Client::open`, or `async_nats::connect`. | `tf-p0-f3-t2`, `ARCH-05` |
| **S7** | Pure Zero-I/O Core & Time Facade | `tf-core` and `tf-black76` carry zero I/O dependencies; all timezone conversions funnel through `tf-core::time` backed by `jiff 1.1.1` (retiring `chrono-tz` / `RUSTSEC-2026-0543` behind a 1-file facade). | `tf-p0-f2-t7`, `ARCH-01`, `ARCH-12` |
| **S8** | Secret Hygiene & Zeroization | All credentials/tokens/TOTPs/MPINs/API keys reuse `app_core::SecretString` (re-exported as `tf_core::SecretString`, `ZeroizeOnDrop`, redacted `Debug`/`Display`); alert dispatches accept only `RedactedText`. | `tf-p0-f2-t6`, `ARCH-10` |
| **S9** | Hardened Infra Directives | OpenBao 2.x configs NEVER set `disable_mlock` (removed upstream, crashes container); Envoy v1.40 (`egress:3128`, admin `:9901`) enables `CONNECT` with `connect_matcher` covering both `host` and `host:443`, configures `reqwest` `.no_proxy(...)` for internal Compose DNS names, and probes `/ready` via Bash `/dev/tcp/127.0.0.1/9901` HTTP/1.1 (no `curl`/`wget`); `truefill-ingress` is Caddy `:80/:443` (`# FACTORY_ANCHOR:caddy_routes`) proxying to `api-gateway:3000` (`axum` features `["ws", "multipart"]`) and `truefill-ui:8080`; `truefill-ui` runs `alpine:3.23` + patched unprivileged `nginx:8080` (`ui/nginx.conf`, temp dirs `/tmp/*`); `tempo:2.7.2` serves `:3200/ready` and OTLP `:4318`; `ml-service` binds `:3001`; all Rust service `Dockerfile` builders pin `rust:1.100-*` matching `rust-toolchain.toml` (`1.100.1`). | `tf-p0-f3-t5`, `tf-p0-f3-t6`, `tf-p0-f3-t7`, `tf-p0-f3-t8` |
| **S10** | Dual-Architecture Parity | Every Apple Silicon optimization sits behind `#[cfg(target_os = "macos")]` with a deterministic pure-Rust `CpuSimdBackend` keeping Docker Linux CI green. | `tf-p0-f1-t6`, `tf-p0-f4-s1..s5` |

---

## 4. Phase 0 Exit Gates (Mandatory Before Phase 1 Begins)

1. **Scaffold & Linux CI Gate:** `make check` (`fmt`, `clippy -D warnings`, `deny`, `arch`, `docs`, `check-migrations`, `test`) and `cargo deny check` pass `100%` inside Linux Docker Compose.
2. **Native ARM64 Workspace Gate:** `cargo test --workspace` passes natively on `aarch64-apple-darwin` across all `21` Phase 0 `crates/tf-*` skeletons (`tf-analytics` added in Phase 1 `tf-p1-f12-t2` = `22` final `crates/tf-*`) and `tf-core` property tests.
3. **Compile-Time Layout Gate:** Static `const` assertions pass for `size_of::<TickL5>() == 256`, `align_of::<TickL5>() == 128`, `size_of::<DepthLevel>() == 16`, `size_of::<WatchdogShmRegion>() == 384`, and `align_of::<WatchdogShmRegion>() == 128`.
4. **Architecture Fitness Gate:** All `13` Phase 0 tests in `cargo test -p arch-tests` (`ARCH-01`..`ARCH-13`; `ARCH-14` added in Phase 2 `tf-p2-f13-t3` for `14` total) compile and pass with zero non-test lint suppressions.
5. **Hybrid Infra Security Gate:** `compose.native.yaml` (with `--env-file infra/.env.host-auto` generated by `crates/tf-compute::host_probe` / `tf-cli host detect`, `Docker RAM = clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`, `TF_OLLAMA_ENABLED = (total_ram_gb >= 64)`) binds stateful ports strictly to `127.0.0.1` (`egress:3128`, `tempo:3200`/`4318`, `ml-service:3001`); Envoy `connect_matcher` covers both `host` and `host:443` and denies unlisted egress hosts with HTTP `403`; OpenBao configs omit `disable_mlock`; `truefill-ingress` Caddy `:80/:443` (`# FACTORY_ANCHOR:caddy_routes`) bypasses rate limiting on `/oob-kill/trip` and routes to `api-gateway:3000` and `truefill-ui:8080`; `truefill-ui` runs `alpine:3.23` + patched unprivileged `nginx:8080` (`ui/nginx.conf`, temp dirs `/tmp/*`); all Rust `Dockerfile` builders pin `rust:1.100-*`.
6. **6/6 Technical Spikes Green:** `tf-p0-f4-s1` through `tf-p0-f4-s6` record measured pass artifacts (`>= 100M` Metal prices/s with `<= 1e-5` parity, `tf-shm` `< 10 ns` read & `<= 3 s` `kill -9` detection, `>= 10×` Zstd & `< 500 ms` DataFusion scan, `< 250 µs` `tf-ml` p99 & `< 1e-4` CQL parity, `< 20 µs` WS decode & `< 20 MB` `.spn` parse).
7. **3/3 Human Gates Signed Off:** `HG-01` (`3` broker developer apps: Zerodha, Dhan, Fyers), `HG-02` (SEBI-whitelisted static IPv4 egress), and `HG-03` (OpenBao unseal quorum + single-host `host_probe` auto-detection + USB-C `/Volumes/TrueFillVault` + optional Google Ultra 20 TB `gdrive_ultra_crypt`) are marked `closed` with evidence stored securely outside Git.

---

## 5. Phase 0 Epic Bead Specification

#### `tf-p0` — Bootstrap TrueFill Phase 0 Foundation
- **Bead ID:** `tf-p0`
- **Parent:** `tf-root`
- **Type:** `epic`
- **Estimated Effort:** `~100 min active coding (23 tasks < 5 min) + 6 spikes (<= 4 h time-box each) + 3 human gates`
- **Research Completed:** `yes`
- **Owning Component(s):** All Phase 0 foundation crates (`tf-core`, `tf-screener`, `tf-sys-apple`, `tf-shm`, `arch-tests`), [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md), [Coding & DoD](../../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)

##### Objective
Stand up the complete, supply-chain-audited, dual-architecture TrueFill workspace on `rust-app-scaffold v1.2.3`, enforce `ARCH-01`..`ARCH-13`, verify all 6 hardest engineering risks via time-boxed spikes, and close all 3 external human gates (`HG-01`..`HG-03`) before Phase 1 feature coding begins.

##### Description
Phase 0 coordinates five cohesive features:
- `tf-p0-f1` — Initialize `rust-app-scaffold v1.2.3` identities, strip `scaffold-demo`, install hooks, sync `.env`, apply `deny.toml` bans, and verify baseline green checks.
- `tf-p0-f2` — Scaffold all `21` `crates/tf-*` packages (strict `S1`–`S3` rules, incl. `tf-screener` + `infra/.env.host-auto` contract) and implement core `tf-core` types, fixed-point math, `256 B` `TickL5`, order ID codecs, `SecretString`, and `tf-core::time` facade.
- `tf-p0-f3` — Wire `ARCH-01`..`ARCH-13` in `crates/arch-tests` and author `compose.native.yaml`, Envoy static-IP allowlist, Caddy OOB kill ingress, OpenBao HCL policies, and TrueFill `Makefile` targets.
- `tf-p0-f4` — Execute the 6 technical feasibility spikes validating supply-chain, Metal `16 KiB` zero-copy, `tf-shm` `384 B` watchdog, DataFusion scan speed, `forust-ml`/`candle-metal` parity, and Dhan/Zerodha WS + `.spn.zip` streaming parse.
- `tf-p0-f5` — Record operator completion of `HG-01`, `HG-02`, and `HG-03`.

##### Context
Grounded in [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md#phase-0--bootstrap-6-technical-spikes--workspace-foundation), [SCAFFOLD_INTEGRATION_GUIDE.md](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md), and [RUST_ECOSYSTEM_AND_FEASIBILITY.md](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md). Zero real-money orders or Phase 1 component migrations (`m0007`–`m0010`) start until `tf-p0` exits green.

##### Priority
`P0` (Critical Path — blocks Phases 1, 2, 3, and 4)

##### Dependencies
- `tf-root` (operator sign-off on the 44 root specifications)

##### Predecessors
- None (first execution epic under `tf-root`)

##### Impediments
- External operator action required for `tf-p0-f5-d1` (`HG-01`), `tf-p0-f5-d2` (`HG-02`), and `tf-p0-f5-d3` (`HG-03`)

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all names, lint rules, byte layouts, ports, and `S1`–`S10` rules match the owning specs verbatim).
- [ ] Workspace safety lints green (`unsafe_code = "forbid"` outside `tf-sys-apple` and `tf-shm`; zero `unwrap`/`expect`/`panic` denials bypassed).
- [ ] Zero plaintext secrets committed (`SecretString`, `RedactedText`, and OpenBao KV v2 paths only; `.env` ignored by Git).
- [ ] `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass on both macOS ARM64 and Linux Docker.
- [ ] Verification evidence recorded in Activity Log for all `5` child features (`tf-p0-f1`..`tf-p0-f5`) before closing `tf-p0`.
- [ ] **Single Machine Verifier:** `make check && cargo deny check && cargo test -p arch-tests && cargo test --workspace`

##### Activity Log
- `2026-12-27` — Phase 0 epic plan authored from approved specification suite and inspected `rust-app-scaffold v1.2.3`.
- `2026-12-28` — Aligned to `3` segment-locked brokers (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX), `host_probe` single-host auto-detection, and `ARCH-01..ARCH-13`.
- `2026-12-29` — Synced workspace rollup targets (`370` total beads / `298` atomic tasks / `52` features, `m0024` `18` migrations / `120` tables, `93` ADRs, `58` RFCs, `26` races, `14` `ARCH-*` incl. Phase 2 `ARCH-14`, `20` chaos drills `D01..D20`, `~15 GB/yr` live / `~29 GB` 5-yr bootstrap `<= 45 GB` cap, `102` Paper screens).

##### Decisions
- Reuse `rust-app-scaffold v1.2.3` verbatim via `FACTORY_ANCHOR` markers; never fork or weaken scaffold safety lints.
- Quarantine `unsafe` strictly inside `crates/tf-sys-apple` and `crates/tf-shm`; keep all other `19` `crates/tf-*` crates `#![forbid(unsafe_code)]` (`21` total).
