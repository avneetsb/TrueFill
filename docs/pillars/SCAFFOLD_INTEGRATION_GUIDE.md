# Pillar 3 — `rust-app-scaffold v1.2.3` Integration Guide

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md) | [Implementation Plan](../implementation_plan/README.md) | [Bead Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) | [Pillar 1: Solo PRD](PRD_SOLO_PROFITABILITY_MISSION.md) | [Pillar 2: Naming & Topology](NAMING_AND_TOPOLOGY_REGISTRY.md) | [Pillar 4: Rust Ecosystem](RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Library Research](libraries/README.md) | [Solo Ops Runbook & DR](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](DATABASE_AND_SCHEMA_DESIGN.md) | [Coding Practices](CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [API & Contracts](API_DESIGN_AND_CONTRACTS.md)

---

## 1. Grounded `rust-app-scaffold v1.2.3` Baseline & Integration Rules

### 1.1 Inspected Scaffold Baseline (Exact Grounded Evidence)

TrueFill builds directly on top of **`rust-app-scaffold v1.2.3`** (commit `6a22eaa`) without diverging from its workspace standards, safety lints, or container topology:

- **Workspace Toolchain:** `version = "1.2.3"`, `edition = "2024"`, `resolver = "3"`, `rust-version = "1.95"`, pinned toolchain `1.100.1` (`rust-toolchain.toml`).
- **Workspace Safety Lints:**
  - `[workspace.lints.rust]`: `unsafe_code = "forbid"`, `missing_docs = "warn"`, `unused_must_use = "deny"`.
  - `[workspace.lints.clippy]`: `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `todo = "deny"`, `unimplemented = "deny"`, `await_holding_lock = "deny"`, `exit = "deny"`, `dbg_macro = "deny"`.
- **Pinned Scaffold Dependencies:** `tokio 1.55`, `axum 0.8`, `tower-http 0.6`, `utoipa 6.0`, `utoipa-axum 0.3`, `reqwest 0.13` (`rustls`), `sea-orm 2.0`, `sea-orm-migration 2.0`, `deadpool-redis 0.23`, `async-nats 0.53`, `figment 0.10`, `serde 1.0`, `thiserror 2.0`, `anyhow 1.0`, `uuid 1.30` (`v4,v7`), `chrono 0.4`, `cron 0.17`, `argon2 0.5`, `hmac 0.13`, `sha2 0.11`, `subtle 2.6`, `base64 0.22`, `tracing 0.1`, `metrics 0.25`, `opentelemetry 0.33`, `zeroize 1.9`, `ndarray 0.17` (deliberately avoiding `burn-tensor -> burn-tch -> zip 0.6.6` and `burn-flex -> gemm-f16` ARM64 inline-asm failures), `criterion 0.8`, `proptest 1.6`, `syn 2.0`, `quote 1.0`.
- **Supply-Chain Policy (`deny.toml`):** Permits **only** free OSS licenses (`MIT`, `Apache-2.0`, `Apache-2.0 WITH LLVM-exception`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Zlib`, `BSL-1.0`, `Unicode-3.0`, `CC0-1.0`, `CDLA-Permissive-2.0`, `MPL-2.0`) with `wildcards = "deny"`, `allow-wildcard-paths = true` (requiring `publish = false` on every internal crate/service/binary), `unknown-git = "deny"`, and `yanked = "deny"`.
- **Existing Crates & Services:** `21` foundation `app-*` crates (`app-core`, `app-config`, `app-telemetry`, `app-pools`, `app-secrets`, `app-db`, `app-migrations`, `app-cache`, `app-events`, `app-http`, `app-ml`, `app-jobs`, `app-auth`, `app-storage`, `app-notify`, `app-llm`, `app-io`, `app-audit`, `app-webhooks`, `app-resilience`, `app-testkit`), `2` workspace tooling crates (`arch-tests`, `xtask`), and `6` services (`api-gateway`, `event-worker`, `ml-service`, `migrator`, `scaffold-demo` [removed via script], `factory-control`).
- **Existing Migrations (`crates/app-migrations/src/lib.rs`):** `m0001_create_items` through `m0006_create_audit_logs` anchored with `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list`.
- **Existing `crates/arch-tests/src/lib.rs`:** Enforces `app-core` zero I/O, crates never depend on `services/`, services never cross-import, and every HTTP service wires `observe_router` plus `--dump-openapi`.

### 1.2 Three Non-Negotiable Integration Rules

1. **Respect Every `FACTORY_ANCHOR`:** Insert workspace members and migrations strictly at scaffold anchors so future `rust-app-scaffold` patches apply cleanly.
2. **Preserve 100% Linux CI Parity:** Every native Apple Silicon optimization ([C15](../components/C15_apple_silicon_compute_engine.md)) sits behind `#[cfg(target_os = "macos")]` with a deterministic `CpuSimdBackend` keeping Docker Linux CI green.
3. **Never Weaken Workspace Lints:** Global `unsafe_code = "forbid"` and zero-panic Clippy denies remain active across all `20` safe TrueFill crates (`22` total `crates/tf-*`, adding pure-integer `crates/tf-screener` and zero-copy `crates/tf-analytics`); only `crates/tf-sys-apple` and `crates/tf-shm` hold an explicit `arch-tests`-audited FFI quarantine (`ARCH-01..14`).
4. **Mandate `publish = false` on All Internal Packages:** Every internal `crates/tf-*/Cargo.toml`, `services/*/Cargo.toml`, and `bins/*/Cargo.toml` must declare `publish = false` under `[package]` so `cargo deny` passes with `allow-wildcard-paths = true` while keeping `wildcards = "deny"` enforced for all external dependencies.

---

## 2. Step-by-Step Bootstrap & Workspace Wiring

### 2.1 Bootstrap Flow Diagram

```mermaid
flowchart LR
  S1["Step 1: Copy Scaffold v1.2.3\n& Run init-project.sh\n(--project truefill)"] --> S2["Step 2: Strip Demo\n./scripts/remove-demo.sh --apply\nmake install-hooks && make env-sync"]
  S2 --> S3["Step 3: Anchor Workspace\nAdd 22 crates/tf-* (incl. tf-screener, tf-analytics)\n& 5 new bins + Pin deny.toml OSS deps"]
  S3 --> S4["Step 4: Quarantine & Fitness\nWire tf-sys-apple + tf-shm\n+ 14 ARCH-* rules (ARCH-01..14)"]
  S4 --> S5["Step 5: Migrations & Host Probe\nm0007..m0024 (120 tables) + compose.native\n+ tf-cli host detect (.env.host-auto) + Envoy + Caddy"]
  S5 --> S6["Phase 0 Gate Green\nmake check (Linux) +\ncargo test --workspace (ARM64)"]

  classDef init fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef wire fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef safe fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef infra fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef done fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class S1,S2 init
  class S3 wire
  class S4 safe
  class S5 infra
  class S6 done
```

### 2.2 Exact Initialization Commands (Phase 0)

Execute these commands in order inside the TrueFill repository root once operator approval is granted:

```bash
# 1. Initialize project identities, container prefixes (truefill-*), and compose files
./scripts/init-project.sh \
  --project truefill \
  --api api-gateway \
  --worker event-worker \
  --ml ml-service \
  --migrator migrator \
  --ui ui \
  --demo scaffold-demo

# 2. Remove the sample scaffold-demo service cleanly across Cargo.toml, compose, and Caddy
./scripts/remove-demo.sh --apply

# 3. Install pre-commit/pre-push git hooks and sync .env templates
make install-hooks
make env-sync

# 4. Verify baseline scaffold passes before adding TrueFill crates
make check
cargo deny check
```

Running `init-project.sh` with `--project truefill` creates the exact container topology documented in [Pillar 2](NAMING_AND_TOPOLOGY_REGISTRY.md): `truefill-api-gateway` (`:3000`), `truefill-event-worker`, `truefill-ml-service` (`:3001`), `truefill-migrator`, `truefill-ui` (`alpine:3.23` + patched unprivileged `nginx:8080`), `truefill-ingress` (`caddy:2.11.9-alpine`, `:80`/`:443`), `truefill-egress` (`envoyproxy/envoy:v1.40.0`, `:3128`), `truefill-db`, `truefill-redis` (`valkey/valkey:8.1-alpine`), `truefill-nats` (`nats:2.15-alpine`), `truefill-openbao` (`ghcr.io/openbao/openbao:2.7.4`), `truefill-prometheus` (`prom/prometheus:v3.17.0`, `:9090`), `truefill-grafana` (`grafana/grafana-oss:11.5.2`, `:3000`), `truefill-tempo` (`grafana/tempo:2.7.2`, `:3200/ready`, OTLP `:4318`), `truefill-alertmanager` (`prom/alertmanager:v0.35.1`, `:9093`), and optional `truefill-ollama`.

### 2.3 Exact `Cargo.toml` Anchor Additions

Insert the `22` new TrueFill crates (`20` `#![forbid(unsafe_code)]` domain crates including single `crates/tf-brokers` with `3` live broker modules `{dhan,zerodha,fyers}`, `crates/tf-ml`, `crates/tf-screener`, and `crates/tf-analytics`, plus `2` audited unsafe leaves `crates/tf-sys-apple` & `crates/tf-shm`) and `6` new executable packages (`5` production + `1` test-only `bins/tf-chaos-runner`) at `# FACTORY_ANCHOR:workspace_members` inside root `Cargo.toml`:

```toml
# FACTORY_ANCHOR:workspace_members
members = [
  # Existing 23 scaffold crates & 5 retained services remain untouched above
  "crates/tf-core",
  "crates/tf-black76",
  "crates/tf-sys-apple",
  "crates/tf-shm",
  "crates/tf-rules",
  "crates/tf-lakehouse",
  "crates/tf-compute",
  "crates/tf-brokers",
  "crates/tf-rms",
  "crates/tf-oms",
  "crates/tf-constraints",
  "crates/tf-governance",
  "crates/tf-strategy",
  "crates/tf-ml",
  "crates/tf-position",
  "crates/tf-regime",
  "crates/tf-ledger",
  "crates/tf-kernel",
  "crates/tf-tax",
  "crates/tf-screener",
  "crates/tf-analytics",
  "crates/tf-chaos",
  "services/market-ingestor",
  "services/trading-engine",
  "services/research-worker",
  "bins/tf-watchdog",
  "bins/tf-cli",
  "bins/tf-chaos-runner",
]
```

And append TrueFill's `deny.toml`-verified dependencies under `[workspace.dependencies]` (inheriting all scaffold-pinned versions such as `tokio = "1.55"`, `axum = "0.8"`, `sea-orm = "2.0"`, `async-nats = "0.53"`, `ndarray = "0.17"`, `zeroize = "1.9"`, `criterion = "0.8"`, `proptest = "1.6"`):

```toml
[workspace.dependencies]
# TrueFill internal crates (path pinned)
tf-core = { path = "crates/tf-core" }
tf-black76 = { path = "crates/tf-black76" }
tf-sys-apple = { path = "crates/tf-sys-apple" }
tf-shm = { path = "crates/tf-shm" }
tf-rules = { path = "crates/tf-rules" }
tf-lakehouse = { path = "crates/tf-lakehouse" }
tf-compute = { path = "crates/tf-compute" }
tf-brokers = { path = "crates/tf-brokers" }
tf-rms = { path = "crates/tf-rms" }
tf-oms = { path = "crates/tf-oms" }
tf-constraints = { path = "crates/tf-constraints" }
tf-governance = { path = "crates/tf-governance" }
tf-strategy = { path = "crates/tf-strategy" }
tf-ml = { path = "crates/tf-ml" }
tf-position = { path = "crates/tf-position" }
tf-regime = { path = "crates/tf-regime" }
tf-ledger = { path = "crates/tf-ledger" }
tf-kernel = { path = "crates/tf-kernel" }
tf-tax = { path = "crates/tf-tax" }
tf-screener = { path = "crates/tf-screener" }
tf-analytics = { path = "crates/tf-analytics" }
tf-chaos = { path = "crates/tf-chaos" }

# TrueFill external OSS crates (100% deny.toml compliant — see Pillar 4 & libraries/README.md)
arrow = "60.1.0" # dedicated Metadata type + DataType::Float16 (half::f16)
parquet = { version = "60.3.0", features = ["zstd"] } # BYTE_STREAM_SPLIT + ZSTD(15)
zstd = "0.13" # trained 112 KiB/broker Bronze dictionary compression (3 live brokers)
datafusion = "56.0.0"
sysinfo = "0.33" # cross-platform macOS/Linux host RAM/CPU/disk/battery probe (MIT)
rtrb = "0.3.1"
blake3 = "1.8.9"
ed25519-dalek = { version = "3.0.0", default-features = false, features = ["fast", "zeroize"] } # mandatory verify_strict
totp-rs = { version = "6.0.0", features = ["gen_secret"] }
ciborium = "0.2.2" # bytewise cmp_value_rfc8949; optional cbor2 = "1.0.6"
prost = "0.14.6" # xtask-pregenerated crates/tf-brokers/src/proto_gen/ for Fyers fyers_tbt.proto ONLY (AngelOne/Upstox pruned per ADR-C01-04; zero protoc in normal builds)
quick-xml = "0.37"
csv = "1.3"
zip = { version = "9.10.1", default-features = false, features = ["deflate"] }
tokio-tungstenite = { version = "0.30.0", features = ["rustls-tls-webpki-roots"] }
flate2 = "1.1"
statrs = "0.19.1"
rand_chacha = "0.10.1"
jiff = "1.1.1" # replaces chrono-tz 0.10 behind tf-core::time
forust-ml = "0.8.1"
candle-core = "0.11.1"
candle-nn = "0.11.1"
# macOS ARM64 Metal shaders & Accelerate AMX (wired under [target.'cfg(target_os = "macos")'.dependencies] in crates/tf-sys-apple):
# objc2 = "0.6", objc2-metal = "0.3.2", block2 = "0.6", accelerate-src = "0.3.2"
# (pairs with scaffold-pinned ndarray 0.17, forust-ml 0.8.1, and candle-core/candle-nn 0.11.1)
faer = "0.21.6"
arc-swap = "1.9.5"
smallvec = "1.16.6"
libm = "0.2"
dhat = "0.3.3"
rust_xlsxwriter = "0.107.0"
wiremock = "0.6.5"
# NOTE: services/api-gateway/Cargo.toml MUST declare:
# axum = { workspace = true, features = ["ws", "multipart"] }
```

---

## 3. `unsafe_code = "forbid"` Quarantine Protocol & `crates/arch-tests` Rules

### 3.1 Quarantine Boundary Architecture

```mermaid
flowchart TB
  subgraph SAFE["100% Safe Zone: 20 TrueFill Domain Crates + All 9 Production Binaries"]
    LINTS["[lints] workspace = true\nunsafe_code = forbid\nunwrap_used / expect_used / panic = deny"]
    RTRB["SpscRing128 in tf-compute\nWraps rtrb + #[repr(align(128))]\n0 lines of unsafe in workspace"]
    DOM["tf-core, tf-black76, tf-brokers, tf-rules, tf-lakehouse,\ntf-compute, tf-oms, tf-rms, tf-constraints, tf-governance,\ntf-strategy, tf-ml, tf-position, tf-regime, tf-ledger,\ntf-kernel, tf-tax, tf-screener, tf-analytics, tf-chaos"]
  end

  subgraph QUAR["Strict 2-Crate FFI Quarantine (< 800 Audited LOC Total)"]
    Q1["crates/tf-sys-apple\n(macOS ARM64 Only)\nMetal + Accelerate AMX +\nQoS + posix_memalign(16384)"]
    Q2["crates/tf-shm\n(POSIX Only)\nshm_open + ftruncate(384) +\nmmap + mlock (/tf_kill_watchdog_v1\n3x128 B WatchdogShmRegion; CL0=128 B)"]
  end

  subgraph GUARD["crates/arch-tests (Compile & CI Gate)"]
    G1["Rule 1: tf-kernel AST Determinism Ban"]
    G2["Rule 2: Exclusive unsafe Allowlist (tf-sys-apple, tf-shm ONLY)"]
    G3["Rule 3: tf-chaos Banned from All Prod Binaries"]
    G4["Rule 4: research-worker Zero Live Broker/Cert Deps"]
    G5["Rule 5: tf-core & tf-black76 Zero I/O Deps"]
  end

  DOM -->|"Safe RAII API Only"| Q1
  DOM -->|"Safe ShmKillLatch Only"| Q2
  GUARD -. "enforces on every PR" .-> SAFE
  GUARD -. "audits SAFETY proofs" .-> QUAR

  classDef safe fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef quar fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef guard fill:#dbeafe,stroke:#1d4ed8,stroke-width:2px,color:#1e3a8a

  class LINTS,RTRB,DOM safe
  class Q1,Q2 quar
  class G1,G2,G3,G4,G5 guard
```

### 3.2 Exact Cargo & Source Pattern for Quarantined Leaf Crates

Every safe TrueFill crate contains strictly `[lints] workspace = true` in its `Cargo.toml`. Only `crates/tf-sys-apple/Cargo.toml` and `crates/tf-shm/Cargo.toml` opt out of `unsafe_code = "forbid"` while keeping **every single Clippy panic/unwrap deny rule strictly enabled**:

```toml
# crates/tf-shm/Cargo.toml (identical lint block used in crates/tf-sys-apple/Cargo.toml)
[package]
name = "tf-shm"
publish = false # Mandatory on all internal crates/tf-*, services/*, and bins/* for cargo-deny allow-wildcard-paths = true

[lints.rust]
unsafe_code = "allow"
unsafe_op_in_unsafe_fn = "deny"
missing_docs = "warn"
unused_must_use = "deny"

[lints.clippy]
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
todo = "deny"
unimplemented = "deny"
await_holding_lock = "deny"
exit = "deny"
dbg_macro = "deny"
undocumented_unsafe_blocks = "deny"
```

Every `unsafe { ... }` block inside `tf-sys-apple` and `tf-shm` must carry an explicit `// SAFETY:` invariant proof (enforced by `clippy::undocumented_unsafe_blocks = "deny"`), return typed `Result<T, SysError>` values, and wrap raw pointers/file descriptors in RAII structs implementing `Drop`. Specifically, `crates/tf-shm` maps and `mlock`s the exact `384 B` (`3 × 128 B` cache lines, `#[repr(C, align(128))]`; Cache Line 0 = `128 B` kill bitmap) `WatchdogShmRegion` at `/tf_kill_watchdog_v1` with compile-time layout assertions (see [C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)).

### 3.3 Core Scaffold-Extension `crates/arch-tests` Fitness Rules (`ARCH-01..14`)

Extend `crates/arch-tests/src/lib.rs` (preserving existing rules for `app-core` zero-I/O, crate-no-service, no-cross-service-import, `observe_router`, and `--dump-openapi`) with the core TrueFill compile-time fitness tests forming the complete **`13`-rule `ARCH-01`–`ARCH-13` verification suite** (incl. `ARCH-13` zero-unsafe pure-integer `crates/tf-screener` & single-host runtime lock boundary guard; see [Coding Practices & Repo Structure](CODING_PRACTICES_AND_REPO_STRUCTURE.md)):

| Rule Function in `crates/arch-tests` | Mechanism | Exact Violation Caught |
|---|---|---|
| `rule_tf_kernel_determinism` | `syn 2.0` AST traversal over `crates/tf-kernel/src/**`, `tf-oms/src/**`, `tf-rms/src/**`, `tf-constraints/src/**`, `tf-position/src/**`, `tf-regime/src/**` | Fails CI on any reference to `SystemTime`, `Instant::now`, `Utc::now`, `Local::now`, `HashMap`, `HashSet`, `thread_rng`, `std::fs`, `std::net`, `std::env`, `tokio::time::sleep`, or `reqwest`. |
| `rule_unsafe_quarantine_allowlist` | Inspects every workspace `Cargo.toml` and `syn`-parses every `.rs` file in `crates/tf-*`, `services/*`, `bins/*` | Fails CI if any crate outside `["tf-sys-apple", "tf-shm"]` omits `[lints] workspace = true`, weakens `unsafe_code`, or contains any `unsafe` block, `unsafe fn`, or `unsafe impl`. |
| `rule_tf_chaos_banned_from_prod` | Parses `cargo metadata --format-version 1` dependency DAG | Fails CI if `tf-chaos` appears anywhere in the normal dependency tree of any of the `9` production binaries (`tf-api-gateway`, `tf-market-ingestor`, `tf-trading-engine`, `tf-watchdog`, `tf-research-worker`, `tf-ml-service`, `tf-event-worker`, `tf-migrator`, `tf-cli`). |
| `rule_c17_research_live_isolation` | Inspects transitive dependencies of `services/research-worker` | Fails CI if `tf-research-worker` depends on `tf-brokers` live order-submitter feature, `tf-shm` writer APIs, or OpenBao live-broker/cert-signer client modules ([C17](../components/C17_autonomous_alpha_loop.md) Wall 1). |
| `rule_tf_core_zero_io` | Mirrors scaffold's `app-core` check on `crates/tf-core` and `crates/tf-black76` | Fails CI if `tokio`, `reqwest`, `sea-orm`, `sqlx`, `async-nats`, `deadpool-redis`, or `axum` enters `tf-core` or `tf-black76`. |
| `rule_zero_manual_trade_and_intraday_mis_typestate` (`ARCH-14`) | `syn 2.0` AST + OpenAPI check across `services/api-gateway`, `crates/tf-oms`, `crates/tf-kernel`, and `ui/src/**` | Enforces `100%` **zero-manual-custom-trade** (`POST /api/v1/orders/manual`, `POST /api/v1/orders/custom`, `POST /api/v1/orders/place` forbidden) AND compile-time **`IntradayMisOrder` typestate** so no `NRML`/`CNC`/overnight carry order can ever be constructed on live entry paths. |

### 3.4 `rust-app-scaffold` Documentation Harmonization Table
TrueFill aligns its persistent repository memory directly with `rust-app-scaffold`'s canonical docs structure so agents and solo operators share one deterministic source of truth:

| TrueFill Canonical Doc | Exact `rust-app-scaffold` Counterpart | Authoritative Role & Sync Contract |
|---|---|---|
| [`context/PROJECT_CONTEXT.md`](../context/PROJECT_CONTEXT.md) | `rust-app-scaffold/docs/context/PROJECT_CONTEXT.md` | Locked product scope, 100% MIS intraday doctrine, zero CAS, `~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap), 3 brokers, 102 Paper screens. |
| [`context/DECISION_LEDGER.md`](../context/DECISION_LEDGER.md) | `rust-app-scaffold/docs/context/DECISION_LEDGER.md` | Chronological summary of all `93` ADRs / `58` RFCs, locked trade-offs, and superseded choices. |
| [`context/PITFALLS_LEDGER.md`](../context/PITFALLS_LEDGER.md) | `rust-app-scaffold/docs/context/PITFALLS_LEDGER.md` | Known Indian-market, broker-API, Fyers 3-strike, CAS lockout, `RUSTSEC`, and migration pitfalls with permanent guards. |
| [`context/STYLE_GUIDE.md`](../STYLE_GUIDE.md) | `rust-app-scaffold/docs/STYLE_GUIDE.md` | Rust `1.100.1` Edition 2024 lints, `IntradayMisOrder` typestate rules, `ARCH-01..14`, UI plain-English zero-jargon copy rules. |

---

## 4. Database Migrations (`m0007`–`m0024`) & `make check-migrations` Compliance

### 4.1 Exact Anchoring in `crates/app-migrations/src/lib.rs`

Scaffold owns `m0001_create_items` through `m0006_create_audit_logs`. TrueFill registers `18` cohesive, dependency-ordered, **100% reversible** SeaORM 2.0 migrations (`120` unique domain tables + `4` SQL roles; verbatim match to [Database & Schema Design](DATABASE_AND_SCHEMA_DESIGN.md)) at the exact factory anchors:

```rust
// FACTORY_ANCHOR:migration_mods
mod m0007_tf_extensions_and_c10_bitemporal_rules;  // m0007_tf_extensions_and_c10_bitemporal_rules.rs
mod m0008_tf_c01_brokers_and_instruments;          // m0008_tf_c01_brokers_and_instruments.rs
mod m0009_tf_c13_lakehouse_catalog;                // m0009_tf_c13_lakehouse_catalog.rs
mod m0010_tf_c11_jobs_and_c12_alerts;              // m0010_tf_c11_jobs_and_c12_alerts.rs
mod m0011_tf_c02_oms_and_l5_sim;                   // m0011_tf_c02_oms_and_l5_sim.rs
mod m0012_tf_c03_rms_and_c16_constraints;          // m0012_tf_c03_rms_and_c16_constraints.rs
mod m0013_tf_c09_kernel_and_c19_kill_switch;       // m0013_tf_c09_kernel_and_c19_kill_switch.rs
mod m0014_tf_c04_strategy_and_c05_ml;              // m0014_tf_c04_strategy_and_c05_ml.rs
mod m0015_tf_c06_regime_and_c07_position_mgmt;     // m0015_tf_c06_regime_and_c07_position_mgmt.rs
mod m0016_tf_c08_decision_ledger_pgvector;         // m0016_tf_c08_decision_ledger_pgvector.rs
mod m0017_tf_c14_registry_and_c15_compute;         // m0017_tf_c14_registry_and_c15_compute.rs
mod m0018_tf_c18_governance_and_c17_autofactory;   // m0018_tf_c18_governance_and_c17_autofactory.rs
mod m0019_tf_c21_indian_itr_tax;                   // m0019_tf_c21_indian_itr_tax.rs
mod m0020_tf_c20_chaos_ui_and_sql_roles;           // m0020_tf_c20_chaos_ui_and_sql_roles.rs
mod m0021_tf_c22_screener_and_host_runtime;       // m0021_tf_c22_screener_and_host_runtime.rs
mod m0022_tf_c23_data_analytics_and_journal_rollups; // m0022_tf_c23_data_analytics_and_journal_rollups.rs
mod m0023_tf_ws_lanes_exec_hardening_and_rl_loop;    // m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs
mod m0024_tf_historical_rules_premarket_risk_and_top20_allocator; // m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs

// FACTORY_ANCHOR:migration_list
// Appended in exact order inside Migrator::migrations() after m0001..m0006:
// Box::new(m0007_tf_extensions_and_c10_bitemporal_rules::Migration),
// Box::new(m0008_tf_c01_brokers_and_instruments::Migration),
// Box::new(m0009_tf_c13_lakehouse_catalog::Migration),
// Box::new(m0010_tf_c11_jobs_and_c12_alerts::Migration),
// Box::new(m0011_tf_c02_oms_and_l5_sim::Migration),
// Box::new(m0012_tf_c03_rms_and_c16_constraints::Migration),
// Box::new(m0013_tf_c09_kernel_and_c19_kill_switch::Migration),
// Box::new(m0014_tf_c04_strategy_and_c05_ml::Migration),
// Box::new(m0015_tf_c06_regime_and_c07_position_mgmt::Migration),
// Box::new(m0016_tf_c08_decision_ledger_pgvector::Migration),
// Box::new(m0017_tf_c14_registry_and_c15_compute::Migration),
// Box::new(m0018_tf_c18_governance_and_c17_autofactory::Migration),
// Box::new(m0019_tf_c21_indian_itr_tax::Migration),
// Box::new(m0020_tf_c20_chaos_ui_and_sql_roles::Migration),
// Box::new(m0021_tf_c22_screener_and_host_runtime::Migration),
// Box::new(m0022_tf_c23_data_analytics_and_journal_rollups::Migration),
// Box::new(m0023_tf_ws_lanes_exec_hardening_and_rl_loop::Migration),
// Box::new(m0024_tf_historical_rules_premarket_risk_and_top20_allocator::Migration),
```

### 4.2 Complete 18-Migration Ledger (`m0007`–`m0024`, Canonical Match to `DATABASE_AND_SCHEMA_DESIGN.md`)

Every migration implements both `up()` and non-destructive rollback `down()` cleanly so scaffold's `make check-migrations` (up -> down -> up round-trip test against real PostgreSQL 17) passes `100%`:

| Migration Filename (`crates/app-migrations/src/`) | Owning Component(s) | PG Extensions | Exact Tables Created (`120` Tables Total Across `m0007`–`m0024`) | Non-Negotiable SQL Invariants |
|---|---|---|---|---|
| `m0007_tf_extensions_and_c10_bitemporal_rules.rs` | [C10](../components/C10_bitemporal_market_rules_ledger.md) | `btree_gist`, `vector` (`pgvector`), `pg_duckdb` | `market_holidays`, `market_session_slots`, `broker_session_windows`, `bitemporal_contract_rules`, `bitemporal_fee_schedules`, `bitemporal_tax_rules`, `surveillance_lists`, `symbol_lineage`, `corporate_actions`, `grandfathered_fmv_20180131`, `circular_impact_reports` (**11**) | Six `EXCLUDE USING gist` bi-temporal range constraints (`[)` half-open `TSTZRANGE`) preventing overlapping rule truths. |
| `m0008_tf_c01_brokers_and_instruments.rs` | [C01](../components/C01_broker_gateway_market_data.md) | None | `broker_accounts`, `instrument_master`, `broker_token_map`, `reconciliation_diffs`, `broker_health_events` (**5**) | `broker_id IN (1,2,3,255)` (`Dhan=1`, `Zerodha=2`, `Fyers=3`, `Sim=255`); zero plaintext secrets (`vault_secret_path LIKE 'secret/truefill/c01/brokers/%'`). |
| `m0009_tf_c13_lakehouse_catalog.rs` | [C13](../components/C13_medallion_data_pipeline.md) | None | `lakehouse_partitions`, `lakehouse_snapshots`, `lakehouse_snapshot_files`, `data_quality_issues`, `offsite_restore_drills` (**5**) | Pins 32-byte `BYTEA` `dataset_snapshot_hash` and `rules_snapshot_hash`; `CHECK (pit_leak_count = 0)`. |
| `m0010_tf_c11_jobs_and_c12_alerts.rs` | [C11](../components/C11_resumable_job_workflow_engine.md), [C12](../components/C12_notification_alerting_engine.md) | None | `job_dag_runs`, `jobs`, `job_dag_edges`, `job_dlq`, `notifications`, `notification_deliveries`, `notification_routes`, `notification_nonces`, `notification_digest_buffer` (**9**) | `SKIP LOCKED` claim index `idx_jobs_claim_lane_run_after`; monotonic fenced `lease_token`; `300 s` single-use Telegram nonces; zero raw secret columns. |
| `m0011_tf_c02_oms_and_l5_sim.rs` | [C02](../components/C02_oms_l5_simulator.md) | None | `oms_baskets`, `oms_orders`, `oms_fills`, `oms_virtual_positions`, `oms_paper_capital_ledger`, `oms_sim_calibration` (**6**) | Declarative monthly `PARTITION BY RANGE` on `oms_orders` & `oms_fills` (`T-1..T+3`); 11-state FSM `CHECK`; explicit `is_virtual_netting BOOLEAN NOT NULL DEFAULT FALSE`. |
| `m0012_tf_c03_rms_and_c16_constraints.rs` | [C03](../components/C03_indian_rms_span_charges.md), [C16](../components/C16_user_constraints_policy_engine.md) | None | `rms_span_files`, `rms_limit_profiles`, `rms_broker_margin_snapshots`, `rms_risk_events`, `user_policies`, `policy_change_log`, `policy_runtime_state` (**7**) | Exact `BIGINT` (`Paise(i64)`) money columns; single-active policy partial unique index `uq_user_policies_single_active`. |
| `m0013_tf_c09_kernel_and_c19_kill_switch.rs` | [C09](../components/C09_unified_deterministic_kernel.md), [C19](../components/C19_failsafe_kill_switch.md) | None | `kernel_wal_segments`, `kernel_checkpoints`, `kernel_reconciliation_runs`, `kill_switch_state`, `kill_switch_events`, `kill_rearm_challenges` (**6**) | Seeds fail-closed default `global:all` row in `kill_switch_state`; 32-byte BLAKE3 `state_hash` & `recon_snapshot_hash` checks. |
| `m0014_tf_c04_strategy_and_c05_ml.rs` | [C04](../components/C04_automated_strategy_discovery.md), [C05](../components/C05_strategy_ml_runtime_management.md) | None | `strategy_catalog`, `gauntlet_reports`, `feature_ic_stats`, `ml_models`, `ml_drift_metrics`, `ml_shadow_comparisons` (**6**) | Canonical CBOR AST hash; `idx_one_champion_per_strat_family` partial unique index; 32-byte `ml_model_hash` integrity check. |
| `m0015_tf_c06_regime_and_c07_position_mgmt.rs` | [C06](../components/C06_market_regime_engine.md), [C07](../components/C07_position_management.md) | None | `regime_history`, `regime_affinity_matrix`, `regime_transitions`, `position_mgmt_specs`, `managed_positions`, `position_adjustment_events` (**6**) | `position_mgmt_specs` precedes `managed_positions` and `position_adjustment_events`; `idx_pos_adj_position_ts`. |
| `m0016_tf_c08_decision_ledger_pgvector.rs` | [C08](../components/C08_decision_ledger_post_exit_rl.md) | `vector` (`pgvector`) | `decision_ledger`, `trade_actions`, `post_exit_outcomes` (**3**) | Declarative monthly `PARTITION BY RANGE` on `decision_ledger` & `trade_actions`; `vector(64)` HNSW index (`m = 16, ef_construction = 64`); `chk_waterfall_exact_zero`; `chk_live_cert_present`. |
| `m0017_tf_c14_registry_and_c15_compute.rs` | [C14](../components/C14_permutation_search_registry.md), [C15](../components/C15_apple_silicon_compute_engine.md) | None | `registry_global_counters`, `registry_holdout_touches`, `registry_trials`, `registry_memo_cache`, `compute_parity_runs` (**5**) | Trigger `trg_prevent_counter_decrement` (`BEFORE UPDATE OR DELETE`) preventing decrement/reset of `cumulative_unique_trials_n`; 7D coverage & LRU memo indexes. |
| `m0018_tf_c18_governance_and_c17_autofactory.rs` | [C18](../components/C18_lifecycle_broker_approval_gates.md), [C17](../components/C17_autonomous_alpha_loop.md) | None | `strategy_broker_deployments`, `promotion_dossiers`, `promotion_certificates`, `cert_revocations`, `retirement_postmortems`, `autofactory_config`, `autofactory_campaigns`, `autofactory_funnel_events`, `autofactory_shadow_slots` (**9**) | `octet_length(canonical_payload) = 283` & `octet_length(ed25519_sig) = 64` on `promotion_certificates`; singleton `autofactory_config` (`singleton_id = 1`). |
| `m0019_tf_c21_indian_itr_tax.rs` | [C21](../components/C21_indian_itr_tax_accounting.md) | None | `tax_entities`, `tax_trade_fills`, `tax_fifo_lots`, `tax_matched_disposals`, `tax_business_pnl`, `tax_business_expenses`, `tax_recon_diffs`, `tax_fy_snapshots` (**8**) | Hard `chk_tax_fills_live_only` (`CHECK (mode = 'LIVE')`) AND `chk_tax_fills_no_virtual_netting` (`CHECK (is_virtual_netting = FALSE)`) AND `CHECK (broker_id IN (1,2,3))`. |
| `m0020_tf_c20_chaos_ui_and_sql_roles.rs` | [C20](../components/C20_chaos_verification_harness.md), [UI](../components/UI_operator_command_center.md), RBAC | None | `chaos_scorecards`, `ui_operator_preferences`, `ui_push_subscriptions`, `ui_saved_views` (**4**) | Creates `BRIN` indexes on monotonic `ts_ns` columns & partition maintenance hooks; provisions all `4` SQL roles (`tf_live_role`, `tf_paper_role`, `tf_autofactory_role`, `tf_tax_role`) with `REVOKE` isolation on live/cert/tax tables. |
| `m0021_tf_c22_screener_and_host_runtime.rs` | [C22 Autonomous Screener](../components/C22_autonomous_instrument_screener.md) (`SUB-C22`), Single-Host Runtime | None | `screener_runs`, `screener_scores`, `active_universe_members`, `screener_tier_budgets`, `host_runtime_profiles`, `host_session_locks` (**6**) | Single-active fenced lock row on `host_session_locks`; auto-probed host RAM/disk/backend bounds in `host_runtime_profiles`; RBAC grants to `tf_live_role`, `tf_paper_role`, `tf_autofactory_role`, `tf_tax_role`; reversible `down()`. |
| `m0022_tf_c23_data_analytics_and_journal_rollups.rs` | [C08](../components/C08_decision_ledger_post_exit_rl.md), [C23 Data Analytics](../components/C23_data_analytics_and_readiness.md) (`SUB-C23`) | None | `journal_period_rollups`, `trade_timing_counterfactuals`, `rl_learning_snapshots`, `data_coverage_daily`, `data_coverage_gaps`, `option_chain_health_daily`, `pipeline_readiness_gates`, `feed_quality_anomalies_daily` (**8**) | Zero raw ticks in PG (`< 20 MB/yr` C08 + `< 15 MB/yr` C23); `chk_c23_prov_sum_10000`, `uq_c23_gap_window`, `chk_ttc_net_exact`; RBAC read-only C23 gates for `tf_paper_role`/`tf_autofactory_role`, `REVOKE ALL` for `tf_tax_role`; reversible `down()`. |
| `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` | [C01](../components/C01_broker_gateway_market_data.md), [C02](../components/C02_oms_l5_simulator.md), [C05](../components/C05_strategy_ml_runtime_management.md), [C17](../components/C17_autonomous_alpha_loop.md) | None | `ws_lane_assignments`, `ws_lane_failover_events`, `oms_disaster_sl_links`, `oms_otr_and_slippage_guards`, `oms_execution_incident_log`, `rl_replay_manifests`, `rl_ope_evaluations`, `rl_feedback_directives` (**8**) | 4-lane WS isolation (`RACE-23`), `CANCEL_PENDING_BEFORE_EXIT` (`RACE-21`), `sl_resize_seq` (`RACE-22`), `OTR >= 35:1` hard brake, `skipped_fraction_bps >= 500`, monotonic `global_n_after >= global_n_before`, shared `crates/tf-strategy/src/features.rs`; reversible `down()`. |
| `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs` | [C10](../components/C10_bitemporal_market_rules_ledger.md), [C03](../components/C03_indian_rms_span_charges.md), [C16](../components/C16_user_constraints_policy_engine.md) | None | `historical_rule_change_events`, `autonomous_rule_updater_runs`, `contiguous_trading_windows`, `premarket_broker_risk_plans`, `broker_conviction_rankings`, `short_margin_audit_logs`, `rate_limit_simulation_profiles`, `rate_limit_audit_snapshots` (**8**) | `2021–2026` bi-temporal rule history (`< 25 MB` 5-yr corpus), `4` circular watchers (`07:30 IST` + hourly), CAS lockout windows, `08:45 IST` per-broker fail-closed plans (`RACE-25`), Top-20 decreasing-conviction allocator (`RACE-26`), MIS short-margin audit logs, unified rate-limit profiles & audit snapshots; reversible `down()`. |

---

## 5. Hybrid Native Overlay, Envoy Egress Allowlist & Caddy Ingress

### 5.1 Exact `compose.native.yaml` Overlay (Apple Silicon Hybrid Mode)

When running on macOS Apple Silicon, `compose.native.yaml` layers on top of scaffold's `compose.yaml` to bind stateful infra ports strictly to `127.0.0.1` (zero LAN exposure), disable the Linux `ml-service` container in favor of native Metal `com.truefill.ml-service`, and give `truefill-api-gateway` loopback access to native `tf-watchdog` (`host.docker.internal:9199`):

```yaml
services:
  db:
    ports:
      - "127.0.0.1:5432:5432"
  redis:
    ports:
      - "127.0.0.1:6379:6379"
  nats:
    ports:
      - "127.0.0.1:4222:4222"
      - "127.0.0.1:8222:8222"
  openbao:
    ports:
      - "127.0.0.1:8200:8200"
  egress:
    ports:
      - "127.0.0.1:3128:3128"
  tempo:
    ports:
      - "127.0.0.1:3200:3200"
      - "127.0.0.1:4318:4318"
  ollama:
    ports:
      - "127.0.0.1:11434:11434"
  api-gateway:
    extra_hosts:
      - "host.docker.internal:host-gateway"
    environment:
      EGRESS_PROXY_URL: "http://egress:3128"
      TF_WATCHDOG_OOB_URL: "http://host.docker.internal:9199/oob-kill/trip"
      TF_ML_SERVICE_URL: "http://host.docker.internal:3001"
      LLM_PROVIDER: "${LLM_PROVIDER:-openai_compatible}"
      LLM_BASE_URL: "${LLM_BASE_URL:-http://host.docker.internal:8000/v1}"
      LLM_MODEL: "${LLM_MODEL:-mlx-community/Qwen3.6-35B-A3B-6bit}"
  event-worker:
    extra_hosts:
      - "host.docker.internal:host-gateway"
    environment:
      EGRESS_PROXY_URL: "http://egress:3128"
      LLM_PROVIDER: "${LLM_PROVIDER:-openai_compatible}"
      LLM_BASE_URL: "${LLM_BASE_URL:-http://host.docker.internal:8000/v1}"
      LLM_MODEL: "${LLM_MODEL:-mlx-community/Qwen3.6-35B-A3B-6bit}"
  ml-service:
    profiles: ["linux-ml-only"]
```

### 5.1B Single-Host Unknown-Hardware Auto-Detection (`infra/.env.host-auto` via `tf-cli host detect`)

TrueFill makes **zero assumptions about the operator's hardware** — no hardcoded `compose.24g.yaml`/`compose.128g.yaml` profiles and no multi-Mac cluster setup. On startup (or via `make host-detect`), **`crates/tf-compute::host_probe` (`tf-cli host detect`, `sysinfo 0.33`)** probes the host CPU, total RAM, usable free disk, battery/AC status, and GPU backend, writing **`infra/.env.host-auto`** consumed directly by `docker compose --env-file infra/.env.host-auto` (`ADR-C15-04`):

| Auto-Probed Variable (`infra/.env.host-auto`) | Deterministic Formula | Example: `24 GB / 256 GB free` Laptop | Example: `64 GB / 512 GB free` Cloud VM |
|---|---|---|---|
| **`TF_DOCKER_RAM_GB`** | `clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)` | `5 GB` (`db`, `redis`, `nats`, workers capped proportionally) | `14 GB` (up to `16 GB` cap) |
| **`TF_ACTIVE_DISK_CAP_GB`** | `floor(usable_free_disk_gb * 0.65)` | **`<= 45 GB` cap on `256 GB` SSD** (`~15 GB/yr` live + `~14 GB` 2021–2024 cold = `~29 GB` 5-yr bootstrap, `ADR-C13-07`) | Scales proportionally on `512 GB+` SSDs |
| **`TF_C14_MEMO_GIB`** | `clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB` (`90d` losing-trial TTL) | `7 GiB` | `15 GiB` (up to `16 GiB` cap) |
| **`TF_BRONZE_RETENTION_DAYS`** | Disk-tiered **`7d` / `14d` / `30d`** | `7d`–`14d` (auto-scaled) | `30d` (auto-scaled) |
| **`TF_COMPUTE_BACKEND`** | `MetalBackend` (Apple Silicon) vs `CpuSimdBackend` (unknown Linux VM) | `metal` | `cpu_simd` |
| **`TF_AC_ONLY_LANE3`** | `true` when host reports a battery; `false` on desktop/VM | `true` (auto-pauses Lane 3 on battery) | `false` |
| **`TF_LOCAL_AI_ENGINE_MODE`** | `auto` -> probe `Splash` (`127.0.0.1:8000`) -> `oMLX` (`127.0.0.1:8000`) -> optional legacy Ollama (`:11434`) -> `off`; never blocks startup | `off` / `omlx` (`mlx-community/Qwen3.5-9B-Instruct-4bit` on `16–35 GB`) | `off` or operator-configured `openai_compatible` URL |
| **`LLM_PROVIDER` / `LLM_BASE_URL` / `LLM_MODEL`** | Populated when a host-native OpenAI-compatible engine (`Splash` / `oMLX`) passes `/v1/models` probe (`ADR-C15-05`); rewrites `127.0.0.1` -> `host.docker.internal` for Docker workers | Empty (`off`) unless host engine detected | Empty (`off`) unless remote/host engine configured (`128 GB` ref: `mlx-community/Qwen3.6-35B-A3B-6bit`) |

> [!TIP]
> Portable backup stays completely host-agnostic via **`usb_vault_crypt`** (`/Volumes/TrueFillVault`, `tf-cli portable export/import`) plus optional Tier-1 `gdrive_ultra_crypt` (`tf-cli archive migrate-off-gdrive`, zero lock-in).

### 5.2 Exact Envoy `infra/egress/envoy.yaml` Static-IP Allowlist & Pluggable `TF_EGRESS_PROXY_URL`

All external traffic from TrueFill (both containers via `EGRESS_PROXY_URL=http://egress:3128` and native P-core daemons via pluggable **`TF_EGRESS_PROXY_URL`** — defaulting to `http://127.0.0.1:3128`, or pointing transparently to an external static-IP egress hop: **optional GCP `asia-south1` credit vs OCI Always Free Mumbai vs Indian VPS vs ISP static IP**) routes through `truefill-egress` (`envoyproxy/envoy:v1.40.0`, listening on `:3128`) bound to the operator's SEBI-whitelisted static IP. Every outbound host not explicitly listed below returns HTTP `403 Forbidden`:

| Allowlist Group | Permitted Exact FQDNs (`443` TLS Only) | Purpose |
|---|---|---|
| **Broker 1 — Dhan (F&O)** | `api.dhan.co`, `api-feed.dhan.co`, `auth.dhan.co` | REST orders/margins, binary v2 L5 WS, TOTP/OAuth auth. |
| **Broker 2 — Zerodha (EQ)** | `api.kite.trade`, `ws.kite.trade`, `kite.zerodha.com` | Kite REST orders/basket margins, Kite binary WS, OAuth login. |
| **Broker 3 — Fyers (MCX)** | `api-t1.fyers.in`, `socket.fyers.in`, `data-socket.fyers.in` | Fyers v3 REST, TBT/L5 binary WS, OAuth refresh. |
| **Indian Exchanges** | `archives.nseindia.com`, `www.nseindia.com`, `www.bseindia.com`, `www.mcxindia.com` | C10/C13 daily bhavcopy, NCL SPAN `.spn.zip`, MWPL ban list, lot/corporate action circulars. |
| **Operator Alerts** | `api.telegram.org`, `ntfy.sh` | C12 P0–P3 direct-fire alerts, failover push, 2-way Telegram webhook. |
| **Default Policy** | All other FQDNs & raw IPs | **DENY (`403`) + Prometheus metric `tf_egress_denied_total` + P1 audit alert.** |

> **Broker Pruning (`ADR-C01-04`):** `AngelOne` and `Upstox` are intentionally pruned from the Envoy allowlist, `crates/tf-brokers` feature flags (`broker-{dhan,zerodha,fyers}`), and active runtime with zero quality loss.

**Envoy Hardening Contract (`truefill-egress`):** Listens on `:3128` (`EGRESS_PROXY_URL=http://egress:3128`; `compose.native.yaml` binds `"127.0.0.1:3128:3128"`). Enables HTTP `CONNECT` upgrade support with `connect_matcher` covering **both** `host` and `host:443` forms for every allowlisted FQDN. Every `reqwest` client (via `app-pools`, including `app_pools::validate_external_url_with_proxy`) configures `.no_proxy(...)` for internal Compose DNS names (`truefill-db`, `truefill-redis`, `truefill-nats`, `truefill-openbao`, `truefill-api-gateway`, `truefill-event-worker`, `truefill-ml-service`, `truefill-tempo`, `truefill-prometheus`, `truefill-ollama`) **plus `host.docker.internal` / `127.0.0.1` / `localhost`** so intra-cluster and host-native loopback AI traffic (`Splash` / `oMLX`) never loops through Envoy. Container healthcheck probes Envoy's admin port via bash `/dev/tcp/127.0.0.1/9901` HTTP/1.1 (`GET /ready`) without bundling `curl`.

### 5.3 Exact Caddy `infra/ingress/Caddyfile` Routes & `truefill-ui` Nginx Contract

Caddy (`caddy:2.11.9-alpine`) is **exclusively** `truefill-ingress` — listening internally on `:80`/`:443` (host `${INGRESS_HTTP_PORT:-8080}` / `${INGRESS_HTTPS_PORT:-8443}` over private Tailscale HTTPS) with `# FACTORY_ANCHOR:caddy_routes`. `truefill-ui` is **not** Caddy: it runs `alpine:3.23` + patched unprivileged **`nginx:8080`** (`ui/Dockerfile`, `ui/nginx.conf`, temp dirs under `/tmp/*`, `/assets/` `Cache-Control: public, immutable`, and `index.html|sw.js|manifest.webmanifest` `Cache-Control: no-cache`).

```caddyfile
:80, :443 {
  tls internal

  # FACTORY_ANCHOR:caddy_routes
  # Priority 1: Zero-rate-limit Out-of-Band Kill Switch route (bypasses normal middleware)
  handle /oob-kill/* {
    header Cache-Control "no-store"
    reverse_proxy api-gateway:3000 {
      flush_interval -1
      transport http {
        dial_timeout 1s
        response_header_timeout 3s
      }
    }
  }

  # Priority 2: Server-conflated 150ms WebSocket stream (ADR-UI-01)
  handle /ws/v1/* {
    header Cache-Control "no-store"
    reverse_proxy api-gateway:3000 {
      flush_interval -1
    }
  }

  # Priority 3: Core OpenAPI REST, Inbound TradingView/Chartink Webhooks & ML Service
  handle /api/* {
    header Cache-Control "no-store"
    reverse_proxy api-gateway:3000
  }
  handle /webhooks/v1/* {
    header Cache-Control "no-store"
    reverse_proxy api-gateway:3000
  }
  handle /ml/* {
    header Cache-Control "no-store"
    reverse_proxy ml-service:3001
  }

  # Priority 4: React 19 PWA static shell (unprivileged nginx:8080)
  handle {
    reverse_proxy ui:8080
  }
}
```

> [!NOTE]
> `services/api-gateway/Cargo.toml` MUST declare `axum = { workspace = true, features = ["ws", "multipart"] }` to enable `/ws/v1/*` WebSocket upgrades and the `50 MiB` C21 CSV import route. `truefill-ml-service` occupies `:3001` (`3002` belonged to removed `scaffold-demo`).

### 5.4 OpenBao, Dockerfile Lockstep & Mandatory Service Runtime Contract

- **OpenBao Memory Locking (`truefill-openbao`):** `ghcr.io/openbao/openbao:2.7.4` MUST **never** set `disable_mlock = true`; production Compose grants `cap_add: [IPC_LOCK]` so secret material remains locked in RAM and never swaps to disk.
- **Dockerfile Toolchain Lockstep:** Every Rust service `Dockerfile` (`services/*/Dockerfile`, `bins/*/Dockerfile`) pins its builder stage to `rust:1.100-*` (for example `rust:1.100-slim-bookworm`) matching `rust-toolchain.toml` (`1.100.1`) exactly so local macOS checks and Linux container builds share one compiler release.
- **Unified HTTP Service Bootstrap, Auth, Metrics & Shutdown:** Every HTTP service (`api-gateway`, `ml-service`, and internal HTTP endpoints on workers/daemons) wires the exact `rust-app-scaffold v1.2.3` runtime contract:
  1. **Bootstrap:** Call `app_http::bootstrap_service_config()` executing the fixed sequence `load_raw` -> secret/env hydrate -> `validate` -> `app_telemetry::init`.
  2. **Observability Middleware:** Wrap routes with `app_http::observe_router` using `.route_layer` + `InFlightGuard` + `build_prometheus_builder()` explicit latency histogram buckets.
  3. **Authentication:** Protect operator routes with `app_auth::require_auth` backed by `SingleOwnerAuth` and a hard `10 req/min/user` login rate cap.
  4. **Standard Operational Surface:** Expose `/healthz`, `/readyz`, `/metrics`, and the `--dump-openapi` CLI flag (`api-gateway`).
  5. **Graceful Shutdown:** Drive Axum `.with_graceful_shutdown(app_http::shutdown_signal())` handling both `SIGINT` and `SIGTERM` cleanly.

---

## 6. Reuse Boundaries for All 21 Scaffold `app-*` Crates & `Makefile` Targets

### 6.1 Complete 23-Crate Scaffold Reuse Matrix (`21 app-*` + `arch-tests` + `xtask`)

| # | Scaffold Crate | Action | Exact TrueFill Usage & Strict Non-Modification Boundary |
|---|---|---|---|
| 1 | `app-core` | **Reuse As-Is** | Shared `AppError`, `app_core::SecretString`, request/correlation IDs, pagination primitives; zero trading domain types placed here (`tf-core` owns trading primitives and re-exports `app_core::SecretString`). |
| 2 | `app-config` | **Reuse As-Is** | `figment 0.10` layered TOML + env loading extended via `TF_*` config structs in services. |
| 3 | `app-telemetry` | **Reuse As-Is** | `tracing 0.1` + `metrics 0.25` + `opentelemetry 0.33` OTLP/HTTP (`grafana/tempo:2.7.2` `:4318`, `/ready` `:3200`) wired into all `9` binaries. |
| 4 | `app-pools` | **Reuse As-Is** | Postgres, Valkey, NATS, and `reqwest 0.13` (`rustls`) connection pools with Envoy `:3128` proxy wiring and `app_pools::validate_external_url_with_proxy`. |
| 5 | `app-secrets` | **Wrap in `tf-brokers` / `tf-governance`** | OpenBao KV v2 + Transit Ed25519 client; wrapped with `app_core::SecretString` zeroize guards and per-service token policies. |
| 6 | `app-db` | **Reuse As-Is** | `sea-orm 2.0` connection manager, `app_db::format_vector_literal` (`pgvector` `vector(64)` formatting), & transaction helpers; TrueFill wires role-scoped pools for all `4` SQL roles (`tf_live_role`, `tf_paper_role`, `tf_autofactory_role`, `tf_tax_role`) provisioned in `m0020_tf_c20_chaos_ui_and_sql_roles.rs`. |
| 7 | `app-migrations` | **Extend In-Place (Anchor)** | Keep `m0001`–`m0006` intact; register `m0007`–`m0024` (`120` tables) at `FACTORY_ANCHOR` markers. |
| 8 | `app-cache` | **Reuse As-Is** | `deadpool-redis 0.23` RESP3 client and `app_cache::SingleFlightGroup` backing all `tf:*` Valkey keys and read-through coalescing. |
| 9 | `app-events` | **Reuse As-Is** | `async-nats 0.53` Core + JetStream wrappers backing all `tf.*` subjects and `TFWL` WAL mirror. |
| 10 | `app-http` | **Reuse As-Is** | `axum 0.8` (`features = ["ws", "multipart"]` in `api-gateway`) + `tower-http 0.6` + `utoipa 6.0` + `observe_router`; `/oob-kill/trip` mounted on dedicated unthrottled router branch. |
| 11 | `app-ml` | **Wrap in `tf-ml` / `ml-service`** | Reuses scaffold model lifecycle/health DTOs and `ndarray 0.17`; pure-Rust ML & GPU compute (`forust-ml 0.8.1` + `candle-core 0.11.1`/`candle-nn 0.11.1` + `objc2-metal 0.3.2` + `ndarray 0.17`) live in `tf-ml`, `tf-compute`, `tf-sys-apple`, and `services/ml-service` (`:3001`). |
| 12 | `app-jobs` | **Extend In-Place (C11)** | Add `checkpoint`, `fenced_lease` (`lease_token`), `dag`, market-calendar cron, and Lanes 1–3 preemption directly per [C11](../components/C11_resumable_job_workflow_engine.md). |
| 13 | `app-auth` | **Reuse As-Is** | `argon2 0.5` session auth + RFC 6238 TOTP (`totp-rs 6.0.0`) confirmation gate for C16, C18, C19 re-arm, and C21 FY lock. |
| 14 | `app-storage` | **Reuse As-Is** | Used by [C13](../components/C13_medallion_data_pipeline.md) for cold backup tiering and `rclone crypt` encrypted offsite archives. |
| 15 | `app-notify` | **Extend In-Place (C12)** | Add compile-time `RedactedText` 8-class scrubber, P0 direct-fire bypass, failover chain, and authenticated 2-way Telegram per [C12](../components/C12_notification_alerting_engine.md). |
| 16 | `app-llm` | **Extend In-Place (`tf-p3-f10-t1`)** | Keyless loopback `openai_compatible` client for host-native `Splash` / `oMLX` engines (primary `$0` path, `ADR-C15-05`) with deterministic `<think>`/`reasoning_content` stripping, `GET /v1/models` probe, legacy Ollama (`--profile llm`) fallback, and pure-Rust offline mode (`off`). Used by C04 hypotheses, C08 grounded post-mortems, and C10 circular-rule parsing. |
| 17 | `app-io` | **Reuse As-Is** | RFC 4180 CSV / JSON / NDJSON streaming exporters used by C21 8-file CA pack and C08 journal export. |
| 18 | `app-audit` | **Reuse As-Is** | Immutable append-only audit log for every C16 policy change, C18 cert mint/revoke, C19 kill/re-arm, and C21 FY lock. |
| 19 | `app-webhooks` | **Reuse As-Is** | `hmac 0.13` + `sha2 0.11` + `subtle 2.6` constant-time signature & `±30 s` replay window verification for C02 TradingView/Chartink alerts. |
| 20 | `app-resilience` | **Reuse As-Is** | `app_resilience::{RateLimiter, claim_idempotency, complete_idempotency, check_or_store_idempotency}` (with `tower_governor 0.8.0` evaluated as Axum 0.8 alternative), circuit breakers, and jittered retries used strictly for **read-only** broker/exchange calls (order placement ALWAYS uses C02 `Ambiguous` recon, never blind retry). |
| 21 | `app-testkit` | **Reuse As-Is** | Ephemeral Postgres/Valkey/NATS/OpenBao test harnesses backing Tier 4 integration tests and C20 Chaos Drills. |
| 22 | `arch-tests` | **Extend In-Place** | Keep all 5 scaffold rules; add TrueFill fitness rules completing `14` `ARCH-*` rules (`ARCH-01..14`, incl. `ARCH-14` zero-manual-trade & `IntradayMisOrder` typestate guard). |
| 23 | `xtask` | **Extend In-Place** | Add TrueFill codegen/verification subcommands (`dump-openapi`, `verify-certs`, `check-quarantine`). |

### 6.2 TrueFill `Makefile` Target Additions

Append these targets to scaffold's root `Makefile` (preserving `make check`, `make check-migrations`, `make contracts`, `make env-sync`, `make install-hooks`):

```makefile
host-detect:
	cargo run --release -p tf-cli -- host detect --out infra/.env.host-auto

native-build:
	RUSTFLAGS="-C target-cpu=native" cargo build --release \
	  -p tf-market-ingestor -p tf-trading-engine -p tf-watchdog \
	  -p tf-research-worker -p tf-ml-service -p tf-cli

native-up: host-detect
	docker compose --env-file infra/.env.host-auto -f compose.yaml -f compose.native.yaml up -d
	launchctl bootstrap gui/$$(id -u) ~/Library/LaunchAgents/com.truefill.watchdog.plist
	launchctl bootstrap gui/$$(id -u) ~/Library/LaunchAgents/com.truefill.market-ingestor.plist
	launchctl bootstrap gui/$$(id -u) ~/Library/LaunchAgents/com.truefill.trading-engine.plist
	launchctl bootstrap gui/$$(id -u) ~/Library/LaunchAgents/com.truefill.research-worker.plist
	launchctl bootstrap gui/$$(id -u) ~/Library/LaunchAgents/com.truefill.ml-service.plist

native-down:
	-launchctl bootout gui/$$(id -u) ~/Library/LaunchAgents/com.truefill.research-worker.plist
	-launchctl bootout gui/$$(id -u) ~/Library/LaunchAgents/com.truefill.ml-service.plist
	-launchctl bootout gui/$$(id -u) ~/Library/LaunchAgents/com.truefill.trading-engine.plist
	-launchctl bootout gui/$$(id -u) ~/Library/LaunchAgents/com.truefill.market-ingestor.plist
	-launchctl bootout gui/$$(id -u) ~/Library/LaunchAgents/com.truefill.watchdog.plist
	docker compose --env-file infra/.env.host-auto -f compose.yaml -f compose.native.yaml down

chaos:
	docker compose -f compose.test.yaml up -d --wait
	cargo run --release -p tf-chaos-runner -- --all-drills --max-runtime-secs 180
	docker compose -f compose.test.yaml down -v

parity:
	cargo test --release -p tf-compute --test metal_cpu_parity
	cargo test --release -p tf-kernel --test golden_wal_determinism
	cargo test --release -p tf-tax --test fifo_112a_golden

release-gate: check check-migrations contracts parity chaos
	cargo deny check
```

### 6.3 18-Stage Agentic Lifecycle & `cargo factory` PR Workflow

Every tracked implementation bead in the [Implementation Plan](../implementation_plan/README.md) and [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) executes through `rust-app-scaffold v1.2.3`'s **18-stage agentic lifecycle** using `cargo factory` and `codegraph` directly (zero ad-hoc shell wrappers):

| Workflow Step | Exact Command | Purpose in TrueFill Delivery |
|---|---|---|
| **Localize & Impact Check** | `codegraph query` / `codegraph explore` / `codegraph impact` | Trace call paths, crate boundaries, and blast radius before editing `crates/tf-*` or `services/*`. |
| **Start Isolated Transaction** | `cargo factory tx begin` | Open an isolated task branch/transaction linked to the claimed bead ID. |
| **Environment & Pre-Flight** | `cargo factory env-sync` & `cargo factory doctor` | Sync `.env` templates and validate toolchain, Docker infra, OpenBao, and hooks before coding. |
| **Rollback Safety** | `cargo factory snapshot` / `cargo factory undo` | Capture reversible checkpoints before multi-file refactors or migration edits; roll back cleanly on failure. |
| **Machine Verification** | `cargo factory verify --json` | Emit structured JSON pass/fail evidence covering lint, tests, `arch-tests`, migrations, and OpenAPI parity. |
| **PR & Cleanup** | `cargo factory tx pr` & `cargo factory tx gc` | Open the verified PR with attached evidence and garbage-collect merged/abandoned transaction branches. |

---

## 7. Cross-References

- **Previous Pillar:** [Pillar 2 — Naming & Topology Registry](NAMING_AND_TOPOLOGY_REGISTRY.md)
- **Next Pillar:** [Pillar 4 — Rust Ecosystem & Feasibility](RUST_ECOSYSTEM_AND_FEASIBILITY.md)
- **All Sibling Pillars:** [Pillar 1 — Solo Profitability Mission & PRD](PRD_SOLO_PROFITABILITY_MISSION.md) | [Database & Schema Design](DATABASE_AND_SCHEMA_DESIGN.md) | [API Design & Contracts](API_DESIGN_AND_CONTRACTS.md) | [Async Eventing, Jobs & External Updaters](ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [Coding Practices & Repo Structure](CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Performance & Data Integrity Engineering](PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency, Race Conditions & Continuity](CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Solo Ops Runbook & Disaster Recovery](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Live-Verified Library Research (`libraries/`):** [Index](libraries/README.md) | [LIB_01 Lakehouse, Compute & Apple Silicon](libraries/LIB_01_lakehouse_compute_and_apple_silicon.md) | [LIB_02 ML, Statistics & Quant Math](libraries/LIB_02_ml_statistics_and_quant_math.md) | [LIB_03 Brokers, Wire, Security & Formats](libraries/LIB_03_brokers_wire_security_and_formats.md) | [LIB_04 Scaffold Runtime, UI & Ops](libraries/LIB_04_scaffold_runtime_ui_and_ops.md)
- **Implementation Plan & Ledger:** [Master Implementation Plan](../implementation_plan/README.md) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Deep Technical Sub-Specs:** [C01 Broker Wire & Black-76](../components/subspecs/C01_broker_wire_protocols_and_black76_math.md) | [C02 OMS FSM, L5 Sim & STP](../components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) | [C03 SPAN & Indian Charges](../components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md) | [C04 Causal Features, IR & Gauntlet](../components/subspecs/C04_causal_features_ir_and_gauntlet_math.md) | [C05/C06/C07 ML, Regime & Position Math](../components/subspecs/C05_C06_C07_ml_regime_position_math.md) | [C08/C14/C17 Ledger, Registry & AutoFactory](../components/subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) | [C09 Kernel WAL & Replay](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) | [C10/C11/C12/C13 Rules, Jobs, Alerts & Lakehouse](../components/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [C15/C20 Apple Silicon & Chaos Drills](../components/subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) | [C18/C19 Governance Crypto & Flatten](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) | [C21 Indian ITR FIFO, 112A & CA Pack](../components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)
- **Master Wiki:** [README](../README.md) | [ARCHITECTURE](../ARCHITECTURE.md) | [DEVELOPMENT_LIFECYCLE](../DEVELOPMENT_LIFECYCLE.md) | [GLOSSARY](../GLOSSARY.md) | [ADR_RFC_INDEX](../ADR_RFC_INDEX.md)
