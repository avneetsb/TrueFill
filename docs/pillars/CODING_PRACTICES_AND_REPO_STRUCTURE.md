# TrueFill — Cross-Cutting Pillar: Coding Practices, Pure-Rust Standards & Monorepo Structure

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md) | [Implementation Plan](../implementation_plan/README.md) | [Bead Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) | [Perf & Data Integrity](PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Library Research](libraries/README.md) | [Solo Ops Runbook & DR](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

---

## 1. Engineering Philosophy & Solo-Maintainer North Star

### 1.1 Solo-Maintainer North Star & `rust-app-scaffold v1.2.3` Baseline
TrueFill is a **solo-maintained autonomous trading system whose sole mission is consistent net profitability in Indian financial markets** (`NSE`, `BSE`, `NFO`, `BFO`, and `MCX`). Because one human operator maintains the entire stack alongside real trading capital, runtime discipline cannot depend on tribal knowledge or manual code review memory. Every invariant — determinism, memory safety, zero-panic execution, secret redaction, live-research isolation, and exact paisa accounting — MUST be enforced automatically by `rustc`, `clippy`, `cargo-deny`, and `crates/arch-tests`.

TrueFill inherits its workspace baseline verbatim from **`rust-app-scaffold v1.2.3`** (commit `6a22eaa`, detailed in [Scaffold Integration Guide](SCAFFOLD_INTEGRATION_GUIDE.md) and [Naming & Topology Registry](NAMING_AND_TOPOLOGY_REGISTRY.md)):
- **Compiler & Resolver:** Rust `1.100.1` (`rust-toolchain.toml`), Edition `2024`, Cargo `resolver = "3"`, `rust-version = "1.95"`.
- **Authoritative Scope:** `106` total `.md` docs (incl. `context/*.md` & `design/paper/README.md`) · `102` Paper screens (`16` pages, `13` UI views, `93` semantic tokens, `20` shared components) · `24` components (`C01..C23 + UI`) · `3` segment-locked live brokers (`Dhan = 1` F&O, `Zerodha = 2` Cash EQ, `Fyers = 3` MCX COM; `Sim = 255`) · `22` workspace `crates/tf-*` (`20` safe + `2` unsafe; single shared pure-Rust feature pipeline in `crates/tf-strategy/src/features.rs`) · `18` migrations (`m0007..m0024`, `120` unique tables) · `93` ADRs · `58` RFCs · `26` races (`RACE-01..RACE-26`) · `14` `ARCH-*` (`ARCH-01..ARCH-14`) · `20` C20 Chaos Drills (`D01..D20`) · `18` external updaters · `~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap) · `370` total beads (`298` atomic `< 5 min` tasks).
- **Style Guide Harmonization:** All Rust, SQL, OpenAPI, and plain-English UI conventions harmonize directly with [`context/STYLE_GUIDE.md`](../STYLE_GUIDE.md) (`rust-app-scaffold/docs/STYLE_GUIDE.md`).
- **Workspace Memory-Safety Posture:** `unsafe_code = "forbid"` workspace-wide. **Exactly two audited leaf crates** — `crates/tf-sys-apple` and `crates/tf-shm` — are exempted through an explicit `crates/arch-tests` allowlist and hardened with `#![deny(unsafe_op_in_unsafe_fn)]` and `#![deny(clippy::undocumented_unsafe_blocks)]`.
- **Zero-Panic Production Lint Gate:** `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `await_holding_lock = "deny"`, `exit = "deny"`, and `dbg_macro = "deny"` across all non-test library and service code.
- **Pinned Engineering Toolkit:** `thiserror 2.0` (domain errors), `proptest 1.6` (property fuzzing), `criterion 0.8` (microsecond SLA benchmarks), `dhat 0.3.3` (zero-alloc checks), `syn 2.0` + `quote 1.0` (`crates/arch-tests` AST gates), `tokio 1.55`, `axum 0.8` (`["ws", "multipart"]` in `api-gateway`), `utoipa 6.0`, `sea-orm 2.0`, `deadpool-redis 0.23`, `async-nats 0.53`, `tracing 0.1`, `metrics 0.25`, `opentelemetry 0.33`, `zeroize 1.9`, `arc-swap 1.9.5`, `smallvec 1.16.6`, `blake3 1.8.9`, `rand_chacha 0.10.1`, `rtrb 0.3.1` (pure-Rust lock-free SPSC ring wrapped as `SpscRing128`), and the pure-Rust ML/GPU stack (`forust-ml 0.8.1` + `candle-core 0.11.1`/`candle-nn 0.11.1` + `objc2-metal 0.3.2` + `ndarray 0.17`).

### 1.2 Hexagonal Libraries-First Architecture
Every business rule, financial calculation, risk check, order FSM transition, ML evaluator, and Indian tax algorithm lives inside pure, unit-tested library crates (`crates/tf-*`) speaking through narrow port traits (`ExecutionVenue`, `BrokerExecutionAdapter`, `ComputeBackend`, `RulesProvider`, `OmsStateStore`). Executable binaries under `services/*` and `bins/*` are thin outer shells wired strictly for configuration loading, OS thread QoS pinning, network I/O, and storage pools. This strict hexagonal separation allows the [C09 Unified Deterministic Kernel](../components/C09_unified_deterministic_kernel.md) to execute the exact same compiled `step(&mut KernelState, KernelEvent)` state machine across Backtest, Model Training, Optimization, Paper (Analyzer), and Live Trading.

---

## 2. Complete Annotated Monorepo Directory & File Tree

### 2.1 Layer Taxonomy Across the Workspace
The TrueFill monorepo cleanly partitions all source code into five non-overlapping layers aligned with [Naming & Topology Registry](NAMING_AND_TOPOLOGY_REGISTRY.md):
1. **Scaffold Foundation Crates (`crates/app-*` — 21 crates + `xtask`):** Inherited verbatim from `rust-app-scaffold v1.2.3` (`app-core`, `app-config`, `app-telemetry`, `app-pools`, `app-secrets`, `app-db`, `app-migrations` [`m0001`–`m0006` + TrueFill `m0007`–`m0023`], `app-cache`, `app-events`, `app-http`, `app-ml`, `app-jobs` [extended by C11], `app-auth`, `app-storage`, `app-notify` [extended by C12], `app-llm`, `app-io`, `app-audit`, `app-webhooks`, `app-resilience`, `app-testkit`).
2. **TrueFill Domain & Hardware Leaf Crates (`crates/tf-*` — all 22 crates):** `20` safe `#![forbid(unsafe_code)]` crates (`tf-core`, `tf-black76`, `tf-rules`, `tf-lakehouse`, `tf-compute`, `tf-brokers`, `tf-rms`, `tf-oms`, `tf-constraints`, `tf-governance`, `tf-strategy`, `tf-ml`, `tf-position`, `tf-regime`, `tf-ledger`, `tf-kernel`, `tf-tax`, `tf-screener`, `tf-analytics`, plus test-only `tf-chaos`) and `2` audited `unsafe` FFI leaf crates (`tf-sys-apple` and `tf-shm`).
3. **Compile-Time Fitness Suite (`crates/arch-tests`):** `14` automated `syn 2.0`, `cargo_metadata`, OpenAPI, and SQL safety tests (`ARCH-01..ARCH-14`) verifying every architectural firewall on every commit, including `ARCH-14` (`IntradayMisOrder` typestate + zero manual custom trade routes/UI).
4. **Runtime Services (`services/*` — 7 Rust services) & Standalone Binaries (`bins/*` — 2 prod + 1 test-only):** `services/api-gateway`, `services/market-ingestor`, `services/trading-engine`, `services/research-worker` (hosting C17's isolated `autofactory` module boundary), `services/ml-service`, `services/event-worker`, and `services/migrator`, plus standalone production binaries `bins/tf-watchdog` and `bins/tf-cli` (binary `tf-cli`, shell symlink `truefill`) — `9` production Rust binaries total — alongside test-only `bins/tf-chaos-runner` and the React 19 PWA at `ui/`.
5. **Infrastructure, Frontend, Documentation & Automation:** `infra/`, `ui/`, root wiki (`README.md`, `pillars/`, `components/`), and `scripts/`.

### 2.2 Complete Annotated Directory Tree
```text
TrueFill/
├── Cargo.toml                              # Workspace manifest: Rust 1.100.1, Edition 2024, resolver 3, [workspace.lints]
├── Cargo.lock                              # Exact pinned dependency lockfile (hashed with git_sha -> C09 kernel_version)
├── rust-toolchain.toml                     # Pins Rust 1.100.1 + clippy + rustfmt + aarch64-apple-darwin / x86_64-linux
├── deny.toml                               # cargo-deny: 100% free OSS allowlist, zero wildcards, zero CVEs, zero yanked
├── Makefile                                # make check, make test, make arch-tests, make contracts, make chaos, make env-sync
├── crates/
│   ├── app-core/                           # [Scaffold 01/21] Shared zero-I/O base error, app_core::SecretString & domain traits
│   ├── app-config/                         # [Scaffold 02/21] figment 0.10 layered typed configuration & startup validation
│   ├── app-telemetry/                      # [Scaffold 03/21] tracing 0.1, metrics 0.25, opentelemetry 0.33, observe_router
│   ├── app-pools/                          # [Scaffold 04/21] Bounded Postgres 17/Valkey/NATS pools & validate_external_url_with_proxy
│   ├── app-secrets/                        # [Scaffold 05/21] OpenBao KV v2 & Transit Ed25519 client + lease renewer
│   ├── app-db/                             # [Scaffold 06/21] sea-orm 2.0 repos, tx helpers & app_db::format_vector_literal
│   ├── app-migrations/                     # [Scaffold 07/21] Reversible migrations: m0001..m0006 (scaffold) + 18 TrueFill migrations (120 tables)
│   │   └── src/
│   │       ├── lib.rs                                             # Registers m0001..m0006 + m0007..m0024 at FACTORY_ANCHOR markers
│   │       ├── m0007_tf_extensions_and_c10_bitemporal_rules.rs    # C10 + btree_gist/pgvector/pg_duckdb extensions
│   │       ├── m0008_tf_c01_brokers_and_instruments.rs            # C01
│   │       ├── m0009_tf_c13_lakehouse_catalog.rs                  # C13
│   │       ├── m0010_tf_c11_jobs_and_c12_alerts.rs                # C11 + C12
│   │       ├── m0011_tf_c02_oms_and_l5_sim.rs                     # C02
│   │       ├── m0012_tf_c03_rms_and_c16_constraints.rs            # C03 + C16
│   │       ├── m0013_tf_c09_kernel_and_c19_kill_switch.rs         # C09 + C19
│   │       ├── m0014_tf_c04_strategy_and_c05_ml.rs                # C04 + C05
│   │       ├── m0015_tf_c06_regime_and_c07_position_mgmt.rs       # C06 + C07
│   │       ├── m0016_tf_c08_decision_ledger_pgvector.rs           # C08
│   │       ├── m0017_tf_c14_registry_and_c15_compute.rs           # C14 + C15
│   │       ├── m0018_tf_c18_governance_and_c17_autofactory.rs     # C18 + C17
│   │       ├── m0019_tf_c21_indian_itr_tax.rs                     # C21
│   │       ├── m0020_tf_c20_chaos_ui_and_sql_roles.rs             # C20 + UI + 4 SQL Roles + BRIN/Partitions
│   │       ├── m0021_tf_c22_screener_and_host_runtime.rs            # C22 screener, pins, synth_gap_descriptors, host_runtime_profiles & host_session_locks (96 tables)
│   │       ├── m0022_tf_c23_data_analytics_and_journal_rollups.rs   # C08 (3 rollup/timing tables) + C23 (5 analytics/readiness tables) = 8 tables (104 total)
│   │       ├── m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs      # C01 (2 WS lane tables) + C02 (3 exec hardening tables) + C05/C17 (3 RL loop tables) = 8 tables (112 total)
│   │       └── m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs # C10 (3 rule/window tables) + C03/C16 (3 risk/Top-20 tables) + C01/C02 (2 rate-limit tables) = 8 tables (120 total)
│   ├── app-cache/                          # [Scaffold 08/21] deadpool-redis 0.23 Valkey 8 cache & app_cache::SingleFlightGroup
│   ├── app-events/                         # [Scaffold 09/21] async-nats 0.53 Core & JetStream stream reconciliation
│   ├── app-http/                           # [Scaffold 10/21] axum 0.8 + tower-http 0.6 + utoipa 6.0 OpenAPI 3.1 helpers
│   ├── app-ml/                             # [Scaffold 11/21] ndarray 0.17 tensor & model artifact registry helpers
│   ├── app-jobs/                           # [Scaffold 12/21] Extended by C11: SKIP LOCKED, fenced lease_token, DAGs, Lanes 1-3, DLQ
│   ├── app-auth/                           # [Scaffold 13/21] argon2 0.5, session JWT, single-use RFC 6238 TOTP (app-auth-totp)
│   ├── app-storage/                        # [Scaffold 14/21] Object storage & checksummed manifest verification helpers
│   ├── app-notify/                         # [Scaffold 15/21] Extended by C12: P0-P3 router, <2s direct-fire, RedactedText, Telegram 2-way
│   ├── app-llm/                            # [Scaffold 16/21] Ollama ($0 default) + budget-capped grounded prompt gateway
│   ├── app-io/                             # [Scaffold 17/21] Streaming CSV/JSON/ZIP exporter powering C21 8-file CA pack & C08 export
│   ├── app-audit/                          # [Scaffold 18/21] Immutable hash-chained compliance & operator action audit trail
│   ├── app-webhooks/                       # [Scaffold 19/21] HMAC-SHA256 +/-30s verifier powering C02 TradingView/Chartink ingress
│   ├── app-resilience/                     # [Scaffold 20/21] RateLimiter, claim/complete/check_or_store_idempotency, circuit breakers
│   ├── app-testkit/                        # [Scaffold 21/21] Ephemeral Postgres/Valkey/NATS/OpenBao test harness helpers
│   ├── xtask/                              # Workspace codegen (OpenAPI dump, TS SDK, prost proto_gen, migration checks)
│   ├── arch-tests/                         # 14 executable syn 2.0 AST, Cargo dependency, OpenAPI & SQL fitness tests (ARCH-01..ARCH-14)
│   ├── tf-core/                            # [TF 01/22] Price(i64), Paise(i64), InstrumentId/Key, 256B TickL5, jiff 1.1.1 time, app_core::SecretString
│   ├── tf-black76/                         # [TF 02/22] C01/C03/C04/C07: Black-76 pricing (libm 0.2), 5 Greeks, NR/Brent IV, SVI smile, Dealer GEX
│   ├── tf-rules/                           # [TF 03/22] C10: Bi-temporal EXCLUDE gist store, US-DST MCX (jiff 1.1.1), fees, tax rules, Arc<RulesSnapshot>
│   ├── tf-lakehouse/                       # [TF 04/22] C13: CompactL5Codec v2 (~15 GB/yr live / ~29 GB 5-yr / <= 45 GB cap, ADR-C13-07), DeltaTickDedup, >90d ATM+-6, >180d ZSTD(19), zstd 0.13 dicts, arrow 60.1.0/parquet 60.3.0, datafusion 56.0.0, DQ-01..07
│   ├── tf-compute/                         # [TF 05/22] C15: Safe ComputeBackend (Metal/AMX vs CpuSimd), SpscRing128 (rtrb 0.3.1), faer 0.21.6
│   ├── tf-brokers/                         # [TF 06/22] C01: tokio-tungstenite 0.30.0, prost 0.14.6 (src/proto_gen/ fyers_tbt), 3 segment-locked adapters (dhan=F&O, zerodha=EQ, fyers=MCX) + sim=255
│   ├── tf-rms/                             # [TF 07/22] C03: 16-scen SPAN (quick-xml 0.37/zip 9.10.1), 50:50 collateral, LiveBrokerAccountState (15s/5s/30s), StrategyCapitalSpec, MAX_CANDIDATE_IDEAS_PER_BROKER=20 (ADR-C16-05), 7x3 stress, i128 charges
│   ├── tf-oms/                             # [TF 08/22] C02: 11-state FSM (Ambiguous), 18-char broker_tag, STP netting, HedgeFirst, L5 Sim
│   ├── tf-constraints/                     # [TF 09/22] C16: 5-domain PolicySet, <5us EffectivePolicyTable, Anti-Tilt is_loosening, dry-run
│   ├── tf-governance/                      # [TF 10/22] C18/C19: 9-state matrix, 283B ed25519-dalek 3.0.0 cert (verify_strict), KillLatch, flatten
│   ├── tf-strategy/                        # [TF 11/22] C04: src/features.rs (single shared pure-Rust feature pipeline), IR EBNF, statrs 0.19.1 6-stage gauntlet
│   ├── tf-ml/                              # [TF 12/22] C05: Zero-alloc <250us flat GBDT evaluator, forust-ml 0.8.1 + candle-core/nn 0.11.1 + ndarray 0.17
│   ├── tf-position/                        # [TF 13/22] C07: House-Money pyramiding, scale-out runners, F&O rolls, free spreads, delta hedge
│   ├── tf-regime/                          # [TF 14/22] C06: Forward-only Student-t HMM, BOCPD (>=0.85 bypass), NIG Affinity, AMX allocator
│   ├── tf-ledger/                          # [TF 15/22] C08/C14: 0-paise waterfall, counterfactuals, ciborium 0.2.2 CBOR AST (optional cbor2 1.0.6), global_n
│   ├── tf-kernel/                          # [TF 16/22] C09: Pure step() (smallvec 1.16.6), rand_chacha 0.10.1, blake3 1.8.9, TFWL WAL, dhat 0.3.3
│   ├── tf-tax/                             # [TF 17/22] C21: LIVE-only cross-broker FIFO, 112A, ICAI, 44AB, 234B/C, rust_xlsxwriter 0.107.0
│   ├── tf-screener/                        # [TF 18/22] C22 (`tf-p0-f2-t9`): #![forbid(unsafe_code)] Dynamic 3-tier universe scorer, ActiveUniverseSnapshot, pinned_reason guard
│   ├── tf-analytics/                       # [TF 19/22] C23: #![forbid(unsafe_code)] Zero-copy Parquet footer scanner, coverage/gaps, option-chain health, Float16 monitor & 4-stage readiness gates
│   ├── tf-chaos/                           # [TF 20/22] C20: Loopback-only mock broker (wiremock 0.6.5) & 20 drills (D01..D20; PROD-BINARY BANNED!)
│   ├── tf-sys-apple/                       # [TF 21/22] UNSAFE LEAF #1: objc2 0.6, objc2-metal 0.3.2, block2 0.6, accelerate-src 0.3.2, QoS, 16KiB
│   └── tf-shm/                             # [TF 22/22] UNSAFE LEAF #2: POSIX /tf_kill_watchdog_v1 shm_open/ftruncate(384)/mmap/mlock 384 B (3x128 B) WatchdogShmRegion
├── services/
│   ├── api-gateway/                        # [Prod Bin 1/9] Docker (:3000): Axum ws+multipart, observe_router, --dump-openapi, /oob-kill/*
│   ├── market-ingestor/                    # [Prod Bin 2/9] Native P-Core/Docker: C01 3-broker WS aggregator + C13 Bronze/Silver hot writer
│   ├── trading-engine/                     # [Prod Bin 3/9] Native P-Core/Docker: C09 Live/Paper shell, 4x SPSC rings, TFWL WAL, tf-ml
│   ├── research-worker/                    # [Prod Bin 4/9] Native E-Core+Metal/Docker: C11 Lane 3, C04/C14 + src/autofactory/ (LIVE BANNED!)
│   ├── ml-service/                         # [Prod Bin 5/9] Native Metal/Docker (:3001): forust-ml 0.8.1 + candle 0.11.1 + objc2-metal 0.3.2 + ndarray 0.17
│   ├── event-worker/                       # [Prod Bin 6/9] Docker: C11 Lanes 1-2, C08 post-exit, C10 sync, C12 alerts, C13 compact, C21 tax
│   └── migrator/                           # [Prod Bin 7/9] Docker one-shot: Executes app-migrations m0001..m0024 (120 tables) against PostgreSQL 17
├── bins/
│   ├── tf-watchdog/                        # [Prod Bin 8/9] Native P-Core standalone OS binary: C19 384 B SHM monitor + 127.0.0.1:9199 OOB kill
│   ├── tf-cli/                             # [Prod Bin 9/9] Operator CLI (`tf-cli` / `truefill`): kill, replay bisect, certs, tax, screener, analytics, host detect, portable export/import, archive migrate-off-gdrive, doctor
│   └── tf-chaos-runner/                    # [Test-Only Bin] Ephemeral C20 20-drill runner (D01..D20) emitting scorecard.json (exit codes 0..5; banned from prod)
├── infra/
│   ├── compose.yaml                        # Dev Docker Compose: PG17+pgvector, Valkey 8, NATS JS, OpenBao, Envoy (:3128), Obs stack
│   ├── compose.prod.yaml                   # Prod Compose: OpenBao Raft+TLS, --profile tailnet, --profile llm (Ollama)
│   ├── compose.native.yaml                 # Hybrid overlay: Docker infra on 127.0.0.1 (egress :3128, tempo :3200/:4318) + 5 native launchd agents
│   ├── .env.host-auto                      # Generated by crates/tf-compute::host_probe / tf-cli host detect: Docker RAM = clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB), TF_LOCAL_AI_ENGINE_MODE=auto (Splash/oMLX, ADR-C15-05)
│   ├── envoy/envoy.yaml                    # Envoy v1.40.0 (:3128, admin :9901/ready) static SEBI-whitelisted egress IP proxy
│   ├── caddy/Caddyfile                     # Exclusive Caddy (truefill-ingress :80/:443, # FACTORY_ANCHOR:caddy_routes) -> api-gateway:3000, ml-service:3001, ui:8080
│   ├── openbao/policies/                   # Least-privilege HCL policies (live, paper, watchdog, autofactory, backup)
│   ├── launchd/                            # 5 macOS com.truefill.<service>.plist daemons for native Apple Silicon workers
│   └── observability/                      # prom/prometheus:v3.17.0, prom/alertmanager:v0.35.1, grafana/grafana-oss:11.5.2, grafana/tempo:2.7.2
├── context/                                # Harmonized scaffold context docs (PROJECT_CONTEXT, DECISION_LEDGER, PITFALLS_LEDGER, STYLE_GUIDE)
├── design/
│   └── paper/                              # Bundled UI design assets & design specification hub (`design/paper/README.md`)
├── ui/
│   ├── Dockerfile                          # alpine:3.23 + patched unprivileged nginx:8080 static SPA container
│   ├── nginx.conf                          # temp dirs under /tmp/*; /assets/ immutable; index.html|sw.js|manifest.webmanifest no-cache
│   ├── package.json                        # React 19, Vite, strict TypeScript, shadcn/ui, Vitest, generated OpenAPI client
│   ├── src/shell/ErrorBoundaries.tsx       # 3-tier isolation: SafetyHeaderErrorBoundary (raw HTML kill), Route & Widget boundaries
│   ├── src/safety/StickySafetyHeader.tsx   # Persistent crimson LIVE / blue PAPER top bar + 3s stale dot + /oob-kill/trip button
│   ├── src/views/                          # All 13 views: LiveOverview, L5OptionChain, ActionCenter, RmsPolicy, JobsPipeline,
│   │                                       # StrategyLab, DecisionReplay, MlRegimeAutoFactory, LifecycleMatrix, ItrTaxDesk,
│   │                                       # ScreenerUniverse, HostRuntime, DataAnalytics (/data-analytics)
│   └── src/sw.ts                           # Strict NetworkOnly PWA Service Worker boundary for /api/*, /ws/*, /oob-kill/*
├── README.md                               # Root specification wiki hub (ARCHITECTURE, DEVELOPMENT_LIFECYCLE, GLOSSARY, ADR_RFC_INDEX)
├── pillars/                                # 11 cross-cutting engineering pillar specifications (+ libraries/ 4 LIB docs + README)
├── components/                             # 24 component specs (C01..C23 + UI) and 13 recursive subspecs/ (incl. SUB-C22, SUB-C23)
└── scripts/
    ├── init-project.sh                     # Scaffold bootstrap setting project slug `truefill` and container names
    ├── remove-demo.sh                      # Clean removal of scaffold-demo across Cargo.toml, compose, and Caddy
    ├── verify-native-arm64.sh              # Checks Apple Silicon target-cpu=native, 16KiB pages, Metal parity, SHM 0600 permissions
    ├── dump-and-diff-openapi.sh            # Runs `api-gateway --dump-openapi` and proves 0 drift vs committed schema & TS SDK
    └── pre-market-smoke.sh                 # Offline/sandbox readiness check for C10 calendar, OpenBao seal & Envoy egress IP
```

### 2.3 Workspace Crate Dependency Graph & Compile-Time Firewalls

```mermaid
flowchart TB
  subgraph LEAF["Audited Unsafe Leaf Crates (ONLY 2 Exempted)"]
    SYS["crates/tf-sys-apple\n(Metal, AMX, QoS, 16KiB Alloc)"]
    SHM["crates/tf-shm\n(POSIX /tf_kill_watchdog_v1\n384 B = 3x128 B SHM)"]
  end

  subgraph PURE["Pure Deterministic Domain Core (Zero I/O, Zero HashMap, Zero Ambient Clocks)"]
    TFC["crates/tf-core\n(Price, Paise, 256B TickL5, OrderIntent)"]
    B76["crates/tf-black76"]
    RUL["crates/tf-rules"]
    OMS["crates/tf-oms"]
    RMS["crates/tf-rms"]
    CON["crates/tf-constraints"]
    GOV["crates/tf-governance"]
    STR["crates/tf-strategy + tf-ml\n+ tf-position + tf-regime"]
    KRN["crates/tf-kernel\n(Pure Single-Thread step)"]
  end

  subgraph IO["I/O, Storage, Compute, Tax & Scaffold Layers"]
    APP["21 crates/app-* Foundation Crates\n(auth, audit, jobs, notify, pools, io)"]
    BRK["crates/tf-brokers\n(3 Segment-Locked Adapters)"]
    LKH["crates/tf-lakehouse + tf-compute\n(SpscRing128 via pure-Rust rtrb)"]
    LED["crates/tf-ledger + tf-tax\n+ tf-screener (C22) + tf-analytics (C23)"]
  end

  subgraph PROD["Runtime Services & Standalone Prod Binaries (9 Prod Binaries + ui/)"]
    ENG["trading-engine + market-ingestor\n+ bins/tf-watchdog (Native P-Core)"]
    RES["research-worker (C17 autofactory)\n+ ml-service (Native E-Core + Metal)"]
    GW["api-gateway + event-worker\n+ migrator + bins/tf-cli + ui/"]
  end

  subgraph VERIFY["Verification & Governance (Banned From Prod Binaries)"]
    CH["crates/tf-chaos + bins/tf-chaos-runner"]
    AT["crates/arch-tests (13 syn 2.0 Fitness Gates)"]
  end

  TFC --> B76 & RUL & OMS & RMS & CON & GOV & STR & BRK & LKH & LED
  SYS --> LKH
  SHM --> GOV
  B76 & RUL & OMS & RMS & CON & GOV & STR --> KRN
  KRN & BRK & LKH & APP --> ENG
  LKH & STR & LED & APP --> RES
  APP & LED & RUL & GOV --> GW
  CH -. "Loopback IP Only" .-> ENG
  AT -. "AST + Cargo + SQL Audit" .-> LEAF & PURE & IO & PROD & VERIFY

  classDef unsafe fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef pure fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef io fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef svc fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef iso fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class SYS,SHM unsafe
  class TFC,B76,RUL,OMS,RMS,CON,GOV,STR,KRN pure
  class APP,BRK,LKH,LED io
  class RES iso
  class ENG,GW svc
  class CH,AT neutral
```

---

## 3. Strict Pure-Rust Coding Standards (`rust-app-scaffold v1.2.3`)

### 3.1 Workspace-Wide Toolchain & Lint Contract
Every crate in the workspace MUST inherit `[lints] workspace = true` from the root `Cargo.toml`. Overriding denied clippy lints via inline `#[allow(...)]` in production files is rejected by `ARCH-12`; test modules (`#[cfg(test)]`) may relax only `unwrap_used` and `expect_used` when asserting test fixtures.

```toml
[workspace.package]
version = "1.2.3"
edition = "2024"
rust-version = "1.95"

[workspace.lints.rust]
unsafe_code = "forbid"
missing_docs = "warn"
unused_must_use = "deny"
missing_debug_implementations = "warn"
unreachable_pub = "warn"

[workspace.lints.clippy]
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
await_holding_lock = "deny"
exit = "deny"
dbg_macro = "deny"
unimplemented = "deny"
float_cmp = "deny"
cast_possible_truncation = "warn"
cast_sign_loss = "warn"
```

- **Zero Panics in Production Paths:** Every fallible arithmetic, parse, network, or state transition returns `Result<T, DomainError>`. Service `main()` converts startup failures into structured `tracing::error!` logs and returns `ExitCode::from(78)` (`EX_CONFIG`) cleanly without invoking `std::process::exit`.
- **Zero Lock-Across-Await Deadlocks:** `await_holding_lock = "deny"` blocks Tokio worker thread starvation. Cross-thread hot-path communication uses lock-free `SpscRing128` (`rtrb 0.3.1` wrapped in `#[repr(align(128))]`), while read-mostly snapshots (`Arc<RulesSnapshot>`, `EffectivePolicyTable`, `CertCache`) publish via atomic `ArcSwap` (`arc-swap 1.9.5`) or priority-3 `KernelEvent::CertPolicyUpdate` messages.
- **Internal Package `publish = false` (`cargo deny` Policy):** Every internal `crates/tf-*/Cargo.toml`, `services/*/Cargo.toml`, and `bins/*/Cargo.toml` MUST declare `publish = false` under `[package]` so `cargo deny`'s `allow-wildcard-paths = true` passes cleanly while preserving `wildcards = "deny"` on external dependencies.
- **Rust 2024 RPIT Capture & Async Tracing Safety:** When an Axum handler or helper returns an owned response while borrowing `&State` or `&PrometheusHandle`, annotate the return type with explicit empty capture **`impl IntoResponse + use<>`** so Rust 2024 RPIT rules do not accidentally capture the borrow lifetime into a `Send` future. Holding a synchronous `tracing::Span::enter()` guard across `.await` is strictly forbidden (corrupts span context across Tokio task polls); always attach spans to async work using **`tracing::Instrument::instrument(fut, span)`** or `#[tracing::instrument]`.

### 3.2 `unsafe` Quarantine Checklist (`crates/tf-sys-apple` & `crates/tf-shm` ONLY)
Because `unsafe_code = "forbid"` applies to `20` of `22` `tf-*` crates and all `21` `app-*` crates, raw OS/hardware FFI is isolated inside **exactly two small leaf crates**:
1. **`crates/tf-sys-apple`:** Compiles Apple Silicon FFI solely under `#[cfg(all(target_os = "macos", target_arch = "aarch64"))]`: `objc2-metal` shared-storage command buffers, `Accelerate.framework` (`cblas_dsyrk` / `cblas_dgemm`), `pthread_set_qos_class_self_np`, `16_384`-byte `posix_memalign` (`PageAlignedAllocator`), and GCD `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE`. On Linux CI, stub adapters compile cleanly with zero `unsafe`.
2. **`crates/tf-shm`:** Wraps POSIX shared memory (`shm_open`, `ftruncate(384)`, `mmap`, `mlock`, `munmap`) for C19's `384 B` (`3 × 128 B` cache lines, `#[repr(C, align(128))]`; Cache Line 0 = `128 B` kill bitmap) `/tf_kill_watchdog_v1` (`WatchdogShmRegion`), exposing safe RAII handle `ShmKillLatch` with atomic `Acquire`/`Release` accessors (see [C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)).

Every single `unsafe` block inside these two leaf crates MUST pass this **7-point quarantine checklist**:
1. Crate root declares `#![deny(unsafe_op_in_unsafe_fn)]` and `#![deny(clippy::undocumented_unsafe_blocks)]`.
2. Zero `pub unsafe fn` items cross the crate boundary; all callers in `tf-compute`, `tf-governance`, and `tf-kernel` consume 100% safe Rust types.
3. Every `unsafe { ... }` block includes an explicit adjacent `// SAFETY:` block documenting pointer provenance, alignment, lifetime dominance, non-aliasing, and nullability bounds.
4. Every shared-memory or FFI struct carries compile-time layout assertions:
   ```rust
   const _: () = assert!(core::mem::size_of::<KillLatchBlock>() == 128);
   const _: () = assert!(core::mem::align_of::<KillLatchBlock>() == 128);
   const _: () = assert!(core::mem::size_of::<WatchdogShmRegion>() == 384);
   const _: () = assert!(core::mem::align_of::<WatchdogShmRegion>() == 128);
   ```
5. `tf-shm` validates POSIX permissions (`0600`), `magic == 0x5446_4B49_4C4C_5631` (`"TFKILLV1"`), `abi_version == 1`, and `mlock() == 0` before exposing `&WatchdogShmRegion`.
6. `tf-sys-apple` validates `(ptr as usize) % 16_384 == 0` and `len % 16_384 == 0` before `newBufferWithBytesNoCopy`, pinning an `Arc` clone inside the Metal completion deallocator callback so Arrow memory cannot free before GPU completion.
7. Every unsafe routine ships with dedicated AddressSanitizer / cross-process `fork` / `kill -9` regression tests verified in CI and macOS ARM64 smoke scripts.

### 3.3 Fixed-Point Financial Arithmetic & Explicit Statutory Rounding Helpers
Floating-point arithmetic (`f32`/`f64`) is strictly banned from prices, quantities, margins, brokerage, statutory charges, attribution waterfalls, and Indian ITR tax ledgers (`ARCH-09`):
- **Canonical Integer Newtypes (`crates/tf-core`):**
  - `Price(pub i64)`: scaled by `10_000` (`1e-4` INR -> `₹1.00 = 10_000`, `₹0.05 = 500`, `₹0.01 = 100`).
  - `Paise(pub i64)`: scaled by `100` (`1e-2` INR -> `₹1.00 = 100`).
- **Overflow-Safe `i128` Intermediates:** Every product (`qty * price`, `turnover * rate_1e8`, `margin * bps`) widens to `i128` or `u128`, uses `.checked_mul()`, `.checked_add()`, and `.checked_sub()`, and converts back via `i64::try_from(...)` returning `MoneyError::Overflow`.
- **Two Explicit Rounding Contracts (Never Mixed Implicitly):**
  - **Statutory Half-Up (`round_half_up_u128`):** `(num + den / 2) / den` for non-negative Indian exchange fees, brokerage, STT/CTT, SEBI fee, IPFT, Stamp Duty, `18%` GST, and tax estimates ([C03](../components/C03_indian_rms_span_charges.md), [C21](../components/C21_indian_itr_tax_accounting.md)), matching real broker contract notes within `<= ±5 paise`.
  - **Banker's Half-Even (`round_half_even_i128`):** Unbiased signed rounding to nearest even integer for [C08 Attribution Waterfall](../components/C08_decision_ledger_post_exit_rl.md) `cashflow_paise` and [C21](../components/C21_indian_itr_tax_accounting.md) rational corporate-action cost allocation so rounding errors never drift across thousands of fills.

```rust
use tf_core::{MoneyError, Paise, Price};

/// Statutory half-up rounding: (num + den / 2) / den for C03 fees and C21 statutory charges.
#[inline]
pub fn round_half_up_u128(num: u128, den: u128) -> Result<Paise, MoneyError> {
    if den == 0 { return Err(MoneyError::DivisionByZero); }
    let rounded = num.checked_add(den / 2).ok_or(MoneyError::Overflow)? / den;
    let paise = i64::try_from(rounded).map_err(|_| MoneyError::Overflow)?;
    Ok(Paise(paise))
}

/// Banker's (round-half-to-even) signed division for C08 zero-paise waterfall & C21 split ratios.
#[inline]
pub fn round_half_even_i128(num: i128, den: i128) -> Result<Paise, MoneyError> {
    if den <= 0 { return Err(MoneyError::DivisionByZero); }
    let q = num / den;
    let r = num % den;
    let abs_r2 = r.abs().checked_mul(2).ok_or(MoneyError::Overflow)?;
    let adj = if abs_r2 > den || (abs_r2 == den && (q & 1) != 0) {
        if num >= 0 { 1 } else { -1 }
    } else { 0 };
    let res = q.checked_add(adj).ok_or(MoneyError::Overflow)?;
    Ok(Paise(i64::try_from(res).map_err(|_| MoneyError::Overflow)?))
}

/// Exact signed trade cashflow in Paise from Price(1e-4 INR) delta (divide by 100).
#[inline]
pub fn cashflow_paise(dir: i64, qty: i64, p_from: Price, p_to: Price) -> Result<Paise, MoneyError> {
    let dp = i128::from(p_to.0).checked_sub(i128::from(p_from.0)).ok_or(MoneyError::Overflow)?;
    let prod = i128::from(dir).checked_mul(i128::from(qty)).ok_or(MoneyError::Overflow)?
        .checked_mul(dp).ok_or(MoneyError::Overflow)?;
    round_half_even_i128(prod, 100)
}
```

### 3.4 Zero-Allocation Hot-Path Patterns & Bit-Exact Determinism
- **Stack-Allocated Command Bursts:** `tf_kernel::step()` returns `SmallVec<[KernelCommand; 8]>` (`smallvec 1.16.6`), eliminating heap allocation for 99.9% of tick and order events (gated by `dhat 0.3.3` `0`-allocation tests).
- **Pre-Allocated Arenas & Cache Alignment:** `TickL5` is fixed at exact `256` bytes with `#[repr(C, align(128))]` (2 Apple Silicon cache lines) decoded directly into pre-allocated `SpscRing128` slots (`65_536` slots = `16 MiB`). [C16](../components/C16_user_constraints_policy_engine.md) compiles rules into flat `EffectivePolicyTable` (`< 5 µs`); [C18](../components/C18_lifecycle_broker_approval_gates.md) stores verified certs in `CertCache` (`< 200 ns`).
- **`BTreeMap`-Only Kernel State:** Every associative map/set inside `tf-kernel` and its embedded pure crates uses `BTreeMap` / `BTreeSet` (never `HashMap` / `HashSet`), guaranteeing deterministic iteration order and identical BLAKE3 `state_hash` across macOS `aarch64` and Linux `x86_64`.
- **4-Stream Seeded PRNG:** `ChaCha8Rng` (`rand_chacha 0.10.1`) derived from `blake3(run_id || user_seed)` (`blake3 1.8.9`) allocates streams `0=sim_rtt`, `1=sim_queue`, `2=rms_peak`, and `3=strategy`, persisting `get_word_pos() -> u128` in every checkpoint.

### 3.5 Secret Zeroization, Structured `tracing` & Unified `thiserror 2.0` Error Hierarchy
- **Zero Plaintext Secrets (`app_core::SecretString` & `RedactedText`):** All OpenBao credentials (`secret/truefill/<comp>/<entity>`), broker JWTs, TOTP seeds, MPINs, and HMAC secrets reuse **`app_core::SecretString`** (re-exported by `tf-core`, backed by `zeroize 1.9` `ZeroizeOnDrop`, custom `Debug`/`Display` emitting `"[REDACTED]"`). All [C12](../components/C12_notification_alerting_engine.md) alert messages pass through `SecretScrubber::scrub()` into the compile-time `RedactedText` newtype (8 regex/entropy secret classes including PAN numbers and Bearer JWTs) before Postgres persistence or channel transmission.
- **Canonical Structured `tracing` Correlation Fields:** Every order, risk, ledger, and broker log span MUST attach structured fields using exact canonical names so Tempo traces and Grafana logs correlate end-to-end:

| Mandatory `tracing` Field | Canonical Rust Type | Example Value | Required On |
|---|---|---|---|
| `decision_id` | `uuid::Uuid` (UUIDv7) | `"0194b1a2-7c4d-7000-8a11-..."` | C04/C05/C06/C07/C08/C09 signal & trade spans |
| `client_order_id` | `&str` (22-char) | `"TF-L-20456-01-00000042"` | C02/C01/C03/C08/C19 order lifecycle spans |
| `broker_tag` | `&str` (18-char) | `"TFL204560100000042"` | C01/C02/C19 broker wire & recon spans |
| `strategy_id` | `u32` / `Uuid` | `42` | All strategy, C14, C16, C18, C19 scoped spans |
| `mode` | `&'static str` | `"LIVE" \| "PAPER" \| "SHADOW" \| "BACKTEST"` | Every execution, ledger, and tax span |

- **Unified `thiserror 2.0` Domain Error Hierarchy:** Every domain crate defines an explicit closed error enum (`MoneyError`, `BrokerError`, `OmsError`, `RmsError`, `PolicyError`, `CertError`, `KernelInitError`, `TaxError`) rolled up into `TrueFillError` at service edges, mapping deterministically to RFC 7807 HTTP problem payloads, Prometheus error-code labels, and C12 severity tiers (`P0`–`P3`) without leaking internal stack traces or credentials.

```mermaid
flowchart LR
  IN["Raw Broker / Webhook / Env Input"] --> SEC["SecretString (ZeroizeOnDrop)\n+ RedactedText 8-Class Scrubber"]
  SEC --> DOM["Pure Domain Logic\n(Price/Paise i128 Checked Math)"]
  DOM -->|"Ok(T)"| LOG["Structured tracing Span\n(decision_id, client_order_id,\nbroker_tag, strategy_id, mode)"]
  DOM -->|"Err(DomainError)"| ERR["Unified thiserror 2.0 Hierarchy\n(TrueFillError)"]
  ERR --> API["api-gateway: Safe RFC 7807\nHTTP Problem JSON (0 Secret Leak)"]
  ERR --> C12["C12 Alerting: RedactedText\nP0-P3 Routing + app-audit Trail"]
  LEAF["tf-sys-apple & tf-shm ONLY\n(#!deny unsafe_op_in_unsafe_fn)"] -->|"100% Safe Rust API"| DOM

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef safe fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef sec fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef obs fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef out fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class IN in
  class DOM safe
  class SEC sec
  class LEAF,ERR err
  class LOG,C12 obs
  class API out
```

---

## 4. Complete `crates/arch-tests` (`syn 2.0` AST) Enforcement Blueprint

### 4.1 All 14 Executable Architectural Fitness Tests (`ARCH-01` – `ARCH-14`)
`crates/arch-tests` converts architectural rules into executable unit tests run on every commit via `cargo test -p arch-tests`. Using `syn 2.0` AST traversal, `cargo_metadata` dependency graphs, OpenAPI schema inspection, SQL migration inspection, and `cargo-deny`, these **14 fitness tests** guarantee architectural boundaries cannot erode over time:

| Test ID | Test File & Function Name | Inspected Target | Exact Forbidden Pattern / Required AST & Metadata Assertion | Protected Invariant |
|---|---|---|---|---|
| **`ARCH-01`** | `tests/kernel_determinism.rs::forbid_nondeterminism_in_pure_crates` | `tf-kernel`, `tf-oms`, `tf-rms`, `tf-strategy`, `tf-position`, `tf-regime`, `tf-constraints`, pure modules of `tf-governance` | `syn 2.0` `Visit` fails on ANY `ItemUse`, `ExprPath`, or `TypePath` matching `SystemTime`, `Instant`, `Utc::now`, `Local::now`, `thread_rng`, `rand::random`, `getrandom`, `fastrand`, `HashMap`, `HashSet`, `std::net`, `std::fs`, `std::env`, `std::process`, `tokio`, `reqwest`, `sqlx`, `sea_orm`, `async_nats`, `redis`, `deadpool_redis`. | Bit-exact Backtest/Paper/Live replay parity ([C09](../components/C09_unified_deterministic_kernel.md)). |
| **`ARCH-02`** | `tests/unsafe_allowlist.rs::enforce_two_crate_unsafe_allowlist` | Workspace `Cargo.toml` + all crate `src/lib.rs` | Asserts `unsafe_code = "forbid"` on every crate EXCEPT the exact allowlist `["tf-sys-apple", "tf-shm"]`. Parses both leaf roots with `syn 2.0` to assert `#![deny(unsafe_op_in_unsafe_fn)]`, `#![deny(clippy::undocumented_unsafe_blocks)]`, and `0` `pub unsafe fn` exports. | Memory safety quarantined to 2 audited leaf crates ([C15](../components/C15_apple_silicon_compute_engine.md), [C19](../components/C19_failsafe_kill_switch.md)). |
| **`ARCH-03`** | `tests/chaos_prod_ban.rs::forbid_tf_chaos_in_prod_services` | All `9` production binaries (`7` `services/*` + `bins/tf-watchdog` + `bins/tf-cli`) | Walks `cargo_metadata` transitive dependency graph; asserts `tf-chaos` NEVER appears in `normal` or `build` dependencies of any production binary. | Zero fault-injection code in live builds ([C20](../components/C20_chaos_verification_harness.md)). |
| **`ARCH-04`** | `tests/autofactory_isolation.rs::enforce_c17_live_dep_ban` | `services/research-worker` (`autofactory` / `tf-autofactory`) + OpenBao HCL | Asserts `0` transitive Cargo edges to `tf-brokers`, `LiveBrokerRouter`, or OpenBao Ed25519 signing clients; verifies `infra/openbao/policies/autofactory.hcl` denies `secret/truefill/c01/*` and `transit/keys/truefill-cert-signer`. | Wall 1 of Triple-Wall live isolation ([C17](../components/C17_autonomous_alpha_loop.md)). |
| **`ARCH-05`** | `tests/pool_enforcement.rs::require_app_pools_for_infra_clients` | All `services/*` + `crates/tf-*` (excl. `app-pools`) | `syn 2.0` visitor forbids direct `PgPoolOptions::new`, `Database::connect`, `deadpool_redis::Config`, `redis::Client::open`, or `async_nats::connect` bypassing `app-pools`. | Bounded pools, TLS, timeouts, and metrics across all services. |
| **`ARCH-06`** | `tests/gateway_contracts.rs::require_observe_router_and_dump_openapi` | `services/api-gateway` + `docs/openapi/truefill.v1.json` | Verifies Axum router passes through `app_telemetry::observe_router(...)`, verifies `--dump-openapi` binary flag exists, and asserts dumped OpenAPI 3.1 JSON equals committed contract byte-for-byte. | Zero API/UI contract drift + full HTTP observability ([UI](../components/UI_operator_command_center.md)). |
| **`ARCH-07`** | `tests/migration_safety.rs::verify_sql_migrations_and_check_guards` | `crates/app-migrations/src/m*.rs` & SQL files | Requires paired `up` + `down` migration methods; forbids unguarded `DROP TABLE`/`TRUNCATE`; asserts `tax_trade_fills` carries `CHECK (mode = 'LIVE')` AND `CHECK (is_virtual_netting = FALSE)`; asserts C10 tables define `EXCLUDE USING gist`; asserts C14 defines `trg_prevent_counter_decrement`. | Reversible migrations & database-enforced financial invariants ([C10](../components/C10_bitemporal_market_rules_ledger.md), [C14](../components/C14_permutation_search_registry.md), [C21](../components/C21_indian_itr_tax_accounting.md)). |
| **`ARCH-08`** | `tests/kernel_constructor.rs::enforce_mandatory_safety_parameters` | `crates/tf-kernel/src/lib.rs` | `syn 2.0` inspects `Kernel::new` signature verifying mandatory `PolicySet`, `CertCache`, `WatchdogShmRegion`, `Arc<RulesSnapshot>`, and `SpanSnapshot` parameters and forbidding `impl Default for Kernel`. | Impossible to instantiate C09 without C16/C18/C19/C10/C03 ([C09](../components/C09_unified_deterministic_kernel.md)). |
| **`ARCH-09`** | `tests/float_free_money.rs::forbid_floats_in_accounting_modules` | `tf-rms::charges`, `tf-ledger::waterfall`, `tf-tax::{fifo,advance_tax,export}` | `syn 2.0` `TypePath` visitor rejects `f32` and `f64` inside exact rupee/paise accounting modules. | Exact `0 paise` integer precision ([C03](../components/C03_indian_rms_span_charges.md), [C08](../components/C08_decision_ledger_post_exit_rl.md), [C21](../components/C21_indian_itr_tax_accounting.md)). |
| **`ARCH-10`** | `tests/secret_hygiene.rs::forbid_raw_secrets_in_structs_and_alerts` | Entire workspace | `syn 2.0` flags any struct field matching `*(secret\|token\|totp\|mpin\|password\|api_key)*` typed as `String` instead of `SecretString`, and verifies `app-notify` persistence/dispatch functions accept only `RedactedText`. | Zero plaintext credential leakage ([C01](../components/C01_broker_gateway_market_data.md), [C12](../components/C12_notification_alerting_engine.md)). |
| **`ARCH-11`** | `tests/metal_precision_boundary.rs::forbid_paise_in_metal_kernels` | `crates/tf-compute`, `crates/tf-sys-apple`, `crates/tf-kernel` | Verifies Metal shader input structs never import `Price` or `Paise` and confirms `tf-kernel` has zero direct Cargo edge to `tf-sys-apple`. | Preserves C15 `f32` screen vs CPU `i64`/`f64` live accounting boundary ([C15](../components/C15_apple_silicon_compute_engine.md)). |
| **`ARCH-12`** | `tests/supply_chain_gate.rs::verify_layer_hygiene_and_cargo_deny` | Root `Cargo.toml`, `deny.toml`, all `crates/*`, `services/*`, `bins/*` | Runs `cargo deny check` (100% free OSS, zero CVEs, `publish = false` on all internal packages for `allow-wildcard-paths = true`), enforces scaffold boundary (`crates/` never depend on `services/`, services never cross-import), and forbids non-test `#[allow(clippy::unwrap_used\|panic\|expect_used)]`. | Clean hexagonal layers & zero supply-chain surprises. |
| **`ARCH-13`** | `tests/screener_and_host_guard.rs::enforce_c22_single_symbol_capital_and_session_lock` | `crates/tf-screener`, `crates/tf-rms`, `services/{market-ingestor,trading-engine,research-worker}`, `crates/tf-governance` | `syn 2.0` + `cargo_metadata` verifies: (1) `C01` market subscriptions & `C17` campaign loops accept **only** typed `ActiveUniverseSnapshot` from `tf-screener` (no ad-hoc raw symbol lists bypassing C22 tier budgets or `pinned_reason` active-risk guards), (2) `C03`/`C09` live opening paths enforce **`MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05)`** (`BlockReason::BrokerSingleSymbolLock`) and fresh **`LiveBrokerAccountState`** (`15 s` poll, `<= 5 s` pre-order freshness, `> 30 s` fail-closed `BlockReason::StaleBrokerCapital`), and (3) `C09`/`C19` live boot & broker dispatch paths verify a valid **`host_session_locks`** guard + broker active-session check before arming or routing live orders (`RACE-19`, `RACE-20`). | Prevents subscription budget blowout, unsubscribing active risk, multi-symbol broker dilution, stale-capital orders, and accidental duplicate single-host live sessions (`C22` / `SUB-C22`). |
| **`ARCH-14`** | `tests/zero_manual_trade_and_mis_typestate.rs::enforce_intraday_mis_typestate_and_no_manual_entries` | `crates/tf-core`, `crates/tf-oms`, `crates/tf-kernel`, `services/api-gateway`, `ui/src/**`, `docs/openapi/truefill.v1.json` | Enforces: (1) all live entry constructors accept **only** the sealed `IntradayMisOrder` typestate (zero `NRML`/`CNC`/overnight carry construction permitted; zero CAS window entries); (2) OpenAPI spec forbids `POST /api/v1/orders/manual`, `POST /api/v1/orders/custom`, `POST /api/v1/orders/place`, and `POST /api/v1/orders`; (3) UI copy scan forbids `Buy Call`, `Sell Call`, `Place Order`, and custom order tickets (`ADR-UI-06`, `context/STYLE_GUIDE.md`). | Guarantees 100% autonomous intraday MIS execution and eliminates discretionary manual order entry (`RACE-25`, `RACE-26`). |

### 4.2 Reference `syn 2.0` AST Guard Implementation (`ARCH-01`)
```rust
use std::path::PathBuf;
use syn::visit::{self, Visit};

struct PureKernelDeterminismVisitor {
    file: PathBuf,
    violations: Vec<String>,
}

const BANNED_PATH_SEGMENTS: &[&str] = &[
    "SystemTime", "Instant", "thread_rng", "getrandom", "fastrand",
    "HashMap", "HashSet", "tokio", "reqwest", "sqlx", "sea_orm",
    "async_nats", "redis", "deadpool_redis",
];

impl<'ast> Visit<'ast> for PureKernelDeterminismVisitor {
    fn visit_path(&mut self, path: &'ast syn::Path) {
        let joined = path.segments.iter()
            .map(|seg| seg.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        let banned = BANNED_PATH_SEGMENTS.iter().any(|b| joined.contains(b))
            || joined.ends_with("Utc::now")
            || joined.ends_with("Local::now")
            || joined.ends_with("rand::random")
            || joined.starts_with("std::net")
            || joined.starts_with("std::fs")
            || joined.starts_with("std::env")
            || joined.starts_with("std::process");
        if banned {
            self.violations.push(format!("{}: forbidden path `{joined}`", self.file.display()));
        }
        visit::visit_path(self, path);
    }
}
```

---

## 5. Universal Definition of Done (DoD) — 8 Mandatory Gates

Every component pull request (`C01`–`C23` or `UI`) and every Phase 0–4 exit milestone ([DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md)) MUST pass **all 8 mandatory gates** with recorded evidence. No gate may be waived for live-trading components.

### 5.1 Eight-Gate CI/CD Verification Pipeline

```mermaid
flowchart LR
  G1["Gate 1: Spec Parity\n(FR/NFR/DDL/NATS/Valkey)"] --> G2["Gate 2: Code Hygiene\n(0 unwrap/panic, SecretString,\nStructured tracing)"]
  G2 --> G3["Gate 3: Static & Arch\n(clippy -D, 13 arch-tests,\ncargo-deny OSS)"]
  G3 --> G4["Gate 4: Unit & Property\n(proptest 1.6, Causality,\n0-Paise Golden Math)"]
  G4 --> G5["Gate 5: Integration\n(Real PG17, Valkey 8,\nNATS JS, OpenBao, Parquet)"]
  G5 --> G6["Gate 6: Perf & SLAs\n(criterion 0.8, dhat 0-alloc,\n<36.21us Dispatch)"]
  G6 --> G7["Gate 7: Docs & OpenAPI\n(--dump-openapi, make contracts,\nADR/RFC Sync)"]
  G7 --> G8["Gate 8: Solo-Ops Ready\n(Prometheus, C12 P0-P3,\nC20 Chaos Drill)"]

  classDef spec fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef hygn fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef stat fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef test fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef crit fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef done fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class G1 spec
  class G2 hygn
  class G3 stat
  class G4,G5,G6 test
  class G8 crit
  class G7 done
```

### 5.2 Gate-by-Gate Mandatory Verification Checklist

| Gate | Name | Exact Command / Automated Check & Quantitative Pass Criteria | Mandatory Scope |
|---|---|---|---|
| **Gate 1** | **Spec Parity** | Every Rust struct/enum discriminant, config key `[min..max]` boundary, PostgreSQL DDL table/constraint, NATS subject (`tf.*`), Valkey key (`tf:*`), and OpenBao path (`secret/truefill/...`) matches the owning component spec (`components/C*.md`) 1:1 with zero undocumented deviations. | Every PR & Phase Exit |
| **Gate 2** | **Code Hygiene** | `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; every secret uses `SecretString`/`RedactedText`; every order/risk/ledger span logs `decision_id`, `client_order_id`, `broker_tag`, `strategy_id`, and `mode`; every error uses `thiserror 2.0`. | Every PR & Phase Exit |
| **Gate 3** | **Static, Arch & Deny Gates** | `cargo clippy --workspace --all-targets -- -D warnings` passes (`0` warnings); all 14 tests in `cargo test -p arch-tests` (`ARCH-01`..`ARCH-14`) pass; `cargo deny check` reports `0` non-OSS licenses, CVEs, or disallowed duplicates; both native `aarch64-apple-darwin` AND Docker Linux builds compile green. | Every PR & Phase Exit |
| **Gate 4** | **Unit, Property & Causality Tests** | `cargo test --workspace --lib` passes `100%`; `proptest 1.6` suites (`>= 10_000` random permutations for FSM, bitmasks, `Strictest-Wins`, fixed-point math) pass; C04/C06 prefix-truncation causality proves `0` lookahead leakage; C08 waterfall proves `0 paise` error; C03/C21 golden fixtures pass (`<= ±₹0.05` / `0 paise`). | Every PR & Phase Exit |
| **Gate 5** | **Real-Infra Integration Tests** | Integration suite passes against real Docker Compose `PostgreSQL 17 + pgvector`, `Valkey 8`, `NATS JetStream`, `OpenBao`, and NVMe Parquet/DataFusion — proving reversible `up`/`down` migrations, `SQLSTATE 23514` live-only tax enforcement, fenced `lease_token` rejection, and `ON CONFLICT` trial claims. | Every I/O, SQL, or Infra PR |
| **Gate 6** | **Benchmarks & Latency SLAs** | `criterion 0.8` confirms zero regressions against budgets (`C01 < 20 µs`, `C09/C02 < 10 µs`, `C16 < 5 µs`, `C03 < 20 µs`, `C18 < 200 ns`, `C19 < 10 ns`, total dispatch `< 36.21 µs`, `tf-ml < 250 µs`, `C13 DataFusion < 500 ms`, `C15` parity `<= 1e-5`); `dhat 0.3.3` verifies `0` hot-path heap allocations per `TickL5`. | Core, Compute, Storage PRs & Phase Exit |
| **Gate 7** | **Docs & OpenAPI Contracts** | `scripts/dump-and-diff-openapi.sh` (`api-gateway --dump-openapi`) + `make contracts` (`ui/src/api/` TypeScript client regen) yield `0` diff; architectural changes record an ADR/RFC in the owning component doc and [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md); zero broken markdown links. | Every API / Schema / Arch PR |
| **Gate 8** | **Solo-Ops Runbook, Metrics & Alert Wiring** | Every failure path emits a named `tf_<comp>_<metric>_<unit>` Prometheus counter/histogram, wires an explicit `P0`–`P3` event in [C12](../components/C12_notification_alerting_engine.md), documents exact operator recovery steps, and passes its mapped [C20 Chaos Drill](../components/C20_chaos_verification_harness.md) (20/20 `D01..D20` mandatory before live capital). | Every Component & Phase Exit |

### 5.3 Local Pre-Push Solo-Maintainer Command Sequence
```bash
# Exact pre-push verification sequence (runs in < 90s on Apple Silicon M-series)
cargo fmt --all -- --check \
  && cargo clippy --workspace --all-targets -- -D warnings \
  && cargo test -p arch-tests \
  && cargo deny check \
  && cargo test --workspace --lib \
  && ./scripts/dump-and-diff-openapi.sh \
  && ./scripts/verify-native-arm64.sh
```

### 5.4 18-Stage Agentic Lifecycle & `cargo factory` PR Workflow
All TrueFill beads in the [Master Implementation Plan](../implementation_plan/README.md) and [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) follow `rust-app-scaffold v1.2.3`'s **18-stage agentic lifecycle**:
- **Impact & Discovery:** Use `codegraph query`, `codegraph explore`, and `codegraph impact` before modifying shared traits, `tf-core` types, or cross-service contracts.
- **Transaction Lifecycle:** Wrap every bead change in `cargo factory tx begin` -> implementation -> `cargo factory verify --json` -> `cargo factory tx pr` -> `cargo factory tx gc` (using `cargo factory snapshot` / `cargo factory undo` for instant rollback).
- **Environment Hygiene:** Run `cargo factory env-sync` and `cargo factory doctor` after scaffold upgrades, branch switches, or `.env` changes.

---

## 6. Cross-Cutting Traversal

- **Next Cross-Cutting Pillar:** [Performance Modeling & Data Integrity Engineering](PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md)
- **Sibling Pillars:** [Concurrency, Race Conditions & Continuity](CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Solo Profitability PRD](PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology Registry](NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration Guide](SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem & Feasibility](RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Database & Schema Design](DATABASE_AND_SCHEMA_DESIGN.md) | [API Design & Contracts](API_DESIGN_AND_CONTRACTS.md) | [Async Eventing & Jobs](ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [Solo Ops Runbook & Disaster Recovery](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Live-Verified Library Research (`libraries/`):** [Index](libraries/README.md) | [LIB_01 Lakehouse, Compute & Apple Silicon](libraries/LIB_01_lakehouse_compute_and_apple_silicon.md) | [LIB_02 ML, Statistics & Quant Math](libraries/LIB_02_ml_statistics_and_quant_math.md) | [LIB_03 Brokers, Wire, Security & Formats](libraries/LIB_03_brokers_wire_security_and_formats.md) | [LIB_04 Scaffold Runtime, UI & Ops](libraries/LIB_04_scaffold_runtime_ui_and_ops.md)
- **Master Navigation:** [README.md](../README.md) | [ARCHITECTURE.md](../ARCHITECTURE.md) | [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | [GLOSSARY.md](../GLOSSARY.md) | [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md) | [Implementation Plan](../implementation_plan/README.md) | [Bead Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Key Connected Specs:** [C01 Brokers](../components/C01_broker_gateway_market_data.md) | [C02 OMS](../components/C02_oms_l5_simulator.md) | [C03 RMS](../components/C03_indian_rms_span_charges.md) | [C08 Ledger](../components/C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](../components/C09_unified_deterministic_kernel.md) | [C12 Alerts](../components/C12_notification_alerting_engine.md) | [C15 Compute](../components/C15_apple_silicon_compute_engine.md) | [C17 AutoFactory](../components/C17_autonomous_alpha_loop.md) | [C19 Kill Switch](../components/C19_failsafe_kill_switch.md) | [C20 Chaos](../components/C20_chaos_verification_harness.md) | [C21 Tax](../components/C21_indian_itr_tax_accounting.md)
- **Deep Technical Sub-Specs:** [C01 Broker Wire & Black-76](../components/subspecs/C01_broker_wire_protocols_and_black76_math.md) | [C02 OMS FSM, L5 Sim & STP](../components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) | [C03 SPAN & Indian Charges](../components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md) | [C04 Causal Features, IR & Gauntlet](../components/subspecs/C04_causal_features_ir_and_gauntlet_math.md) | [C05/C06/C07 ML, Regime & Position Math](../components/subspecs/C05_C06_C07_ml_regime_position_math.md) | [C08/C14/C17 Ledger, Registry & AutoFactory](../components/subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) | [C09 Kernel WAL & Replay](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) | [C10/C11/C12/C13 Rules, Jobs, Alerts & Lakehouse](../components/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [C15/C20 Apple Silicon & Chaos Drills](../components/subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) | [C18/C19 Governance Crypto & Flatten](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) | [C21 Indian ITR FIFO, 112A & CA Pack](../components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)
