# TrueFill — Master Recursive Implementation Plan & Root Epic (`tf-root`)

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../lifecycle/DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../adr/ADR_RFC_INDEX.md) | [Scaffold Guide](../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Libraries Registry](../spec/pillars/libraries/README.md) | [Solo Runbook](../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Bead Ledger](BEAD_DEPENDENCY_LEDGER.md)

---

> [!IMPORTANT]
> **Pre-Execution Readiness Notice:** This document is a **planning artifact only**. No live `.beads` database has been initialized, no Rust or UI source code has been written, and `./scripts/init-project.sh` has **not** been executed. Execution starts only after explicit operator sign-off on Human Gate `HG-01` (`tf-p0-f5-d1`).

## 1. Plain-English Purpose, Scope, Out of Scope, Preconditions & Omissions

### 1.1 Purpose
This document defines the complete, dependency-ordered, machine-verifiable build plan for **TrueFill** — an autonomous algorithmic trading, research, risk, and Indian ITR tax platform built on **`rust-app-scaffold v1.2.3`** (`Rust 1.100.1 / Edition 2024`) and maintained by a single operator targeting consistent net-of-cost-and-tax profitability (`<= 15 min/day` weekday operations, `<= 60 min/week` governance review).

It translates all **106 specification documents**, **24 components (`C01`–`C23` + `UI`)**, **22 `crates/tf-*` packages**, **93 ADRs**, **58 RFCs**, **26 race conditions (`RACE-01`–`RACE-26`)**, **120 PostgreSQL 17 tables (`m0007`–`m0024`, `18` migrations, `+8` in `m0024`)**, **14 `arch-tests` fitness rules (`ARCH-01`–`ARCH-14`)**, **18 external automated updaters**, and **20 C20 Chaos Drills (`D01`–`D20`)** into a recursive Depth-4 Beads tree rooted at `tf-root` (**`375` total core P0–P4 beads**, **`302` atomic `< 5 min` tasks**, **`53` features**, `6` epics, `6` spikes, `8` human gates; plus `60` Phase 5 Control Plane beads tracked under `tf-p5`) targeting **`~15 GB/yr` live capture (`~42–60 MB/trading day`) / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)**, `< 25 MB` 5-yr rules corpus, `< 120 MB/yr` PG metadata, and `0 GB` permanent Gold features.

### 1.2 In Scope (Version 1.0 Full Build)
- **Workspace Bootstrap (`Phase 0`):** Integration of `rust-app-scaffold v1.2.3`, demo removal, `compose.native.yaml` + adaptive `compose.24g.yaml`/`compose.128g.yaml` overlays, Envoy 1.40 static-IP egress allowlist (`3` brokers), Caddy 2.11 Tailscale ingress, `22` `crates/tf-*` packages (`20` `#![forbid(unsafe_code)]` incl. `tf-screener` & `tf-analytics` + `2` audited unsafe leaves `tf-sys-apple` and `tf-shm`), `7` `services/*`, `3` `bins/*`, `ARCH-01`–`ARCH-14`, and all `6` Phase 0 technical feasibility spikes.
- **Data Truth, 5-Yr Historical Rules, Screener, Analytics, WS Lanes, `host_probe` & Platform Spine (`Phase 1`):** [C10](../spec/components/C10_bitemporal_market_rules_ledger.md) (`m0007`, `m0024`), [C11](../spec/components/C11_resumable_job_workflow_engine.md) & [C12](../spec/components/C12_notification_alerting_engine.md) (`m0010`), [C01](../spec/components/C01_broker_gateway_market_data.md) `Dhan=1` (F&O) + `Zerodha=2` (EQ) (`m0008`), [C13](../spec/components/C13_medallion_data_pipeline.md) lakehouse (**`~15 GB/yr` live / `~29 GB` 5-yr / `<= 45 GB` cap**, `< 25 MB` 5-yr rules corpus, `< 120 MB/yr` PG metadata, `0 GB` permanent Gold features; `DeltaTickDedup`, `>90d` `ATM ± 6` aging, `>180d` `ZSTD(19)` delta packing) + **18 automated external updaters** (`m0009`, `m0024`), C22 Dynamic Universe Screener (`12` Tier-A + `30` Tier-B) + Single-Host `host_probe` ([`P1_f10`](phase1/P1_f10_c22_screener_and_fleet_storage.md), `m0021`), C23 Data Analytics & 4-Stage Readiness ([`P1_f12`](phase1/P1_f12_c23_data_analytics.md), `m0022`, View 13), Segregated 4-Lane WS Router + `RACE-23` + `m0023` ([`P1_f13`](phase1/P1_f13_segregated_ws_lanes_and_storage_v2.md)), **5-Yr Historical Rules (`2021–2026+`, Budget 2026 Apr 1, 2026 FUT `0.05%`/OPT `0.15%`, Sep 1, 2025 Tue/Thu expiry, Nov 20, 2024 `₹15L–₹20L` lots) & 18-Source Auto-Updater ([`P1_f14`](phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md), `m0024`)**, and plain-English `UI v1` (**`102` full-page scrollable Paper artboards across `16` pages**, `102`-page PDF design book, zero manual custom trade controls per `ADR-UI-04..06`).
- **Deterministic Core, Pure MIS, Top-20 Allocator & 20-Drill Chaos Exam (`Phase 2`):** [C03](../spec/components/C03_indian_rms_span_charges.md) & [C16](../spec/components/C16_user_constraints_policy_engine.md) (`m0012`, `m0024`), [C02](../spec/components/C02_oms_l5_simulator.md) (`m0011`), [C09](../spec/components/C09_unified_deterministic_kernel.md) & [C19](../spec/components/C19_failsafe_kill_switch.md) (`m0013`), [C18](../spec/components/C18_lifecycle_broker_approval_gates.md) (`m0018`), `Fyers=3` (MCX) + `LiveBrokerAccountState` + SEBI pre-trade compliance (`tf-p2-f7`), Execution Hardening (`MPP`, `Disaster SL-L`, `RACE-21/22`, Chase Ladder, `OTR 35:1`, Slippage Breaker, Cloud Dead-Man, `cargo-mutants` & WAL Sanitizer) + [C20](../spec/components/C20_chaos_verification_harness.md) **20/20 Chaos Drills (`D01`–`D20`)** ([`P2_f12`](phase2/P2_f12_execution_hardening_and_chaos_d15_d18.md)), **Pre-Market `08:45 IST` Risk Plan, 100% Pure Intraday `MIS`, Exact Short Margins (`+2%` expiry ELM, zero calendar-spread benefit, EQ `max(VaR+ELM,20%)`), Top-20 Decreasing-Order Allocator, Zero CAS Windows & Unified Rate Limits ([`P2_f13`](phase2/P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md), `m0024`)**, `UI v2`, and 1-lot micro-live reconciliation proof.
- **Research, Discovery, Ledger & Apple Silicon (`Phase 3`):** [C15](../spec/components/C15_apple_silicon_compute_engine.md) (`host_probe` `MetalBackend` vs `CpuSimdBackend`, `m0017`), [C14](../spec/components/C14_permutation_search_registry.md) (`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB` memo w/ `90d` losing-trial trace pruning, `m0017`), [C04](../spec/components/C04_automated_strategy_discovery.md) (`StrategyCapitalSpec`, `m0014`), [C07](../spec/components/C07_position_management.md) (`m0015`), [C08](../spec/components/C08_decision_ledger_post_exit_rl.md) (`m0016`), Backtest Hardening, Shared Features (`<= 1e-12`), 6-Pillar Gauntlet, Execution-Stress Matrix, Loop 1 Auto-Calibrator, 2s Autotuner & Multi-Shard P-Core Scaling ([`P3_f9`](phase3/P3_f9_backtest_hardening_and_compute_autotuner.md)), Host-Native OpenAI-Compatible Local AI Engines (`Splash` & `oMLX`, `ADR-C15-05`, [`P3_f10`](phase3/P3_f10_host_local_ai_engines.md)), and `UI v3`.
- **ML, Regime, Autonomy, Closed-Loop RL, ITR Tax & Full 102-Screen Cockpit (`Phase 4`):** [C05](../spec/components/C05_strategy_ml_runtime_management.md) (`m0014`), [C06](../spec/components/C06_market_regime_engine.md) (`m0015`), [C17](../spec/components/C17_autonomous_alpha_loop.md) (`m0018`, 3-broker live-capital aware), [C21](../spec/components/C21_indian_itr_tax_accounting.md) (`m0019`–`m0020`), Closed-Loop Offline RL (`CQL`/`IQL`, `LinUCB`/Thompson, `DR-OPE` 95% LCB, 5-regime matrix, `ECE <= 0.04`, `JournalLearningBrief`, `RACE-24`, `20d` probation, instant rollback) + Multi-Entity Family PAN & AIS/TIS JSON Recon ([`P4_f10`](phase4/P4_f10_closed_loop_rl_ope_and_tax_complete.md)), **UI Exhaustive 102-Screen Permutations & Zero Manual Trade ([`P4_f11`](phase4/P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md))**, plain-English `UI v4`, and final solo-ops release gate.

### 1.3 Out of Scope (Strict Pre-Approval Boundaries)
- **NO** live `.beads` Dolt database initialization or `bd create` calls until the operator explicitly approves seeding (`HG-01` / seeding authorization).
- **NO** Rust crate creation, UI code generation, SQL migration authoring, or edits to `crates/app-*` prior to Phase 0 entry approval.
- **NO** execution of `./scripts/init-project.sh`, `./scripts/remove-demo.sh --apply`, `make install-hooks`, or `docker compose up` until the operator explicitly approves `HG-01` (`tf-p0-f5-d1`).
- **NO** live capital deployment or real-money broker orders until Phase 2 exits `100%` green (`HG-04` and `HG-05`).
- **NO** automated CAPTCHA solving, anti-bot bypassing, or credential scraping across any Indian broker login flow (strictly manual OAuth/TOTP fallback per `ADR-C01-03`).

### 1.4 Assumptions Converted to Verified Preconditions
Every baseline assumption has been measured against the live repository and `rust-app-scaffold v1.2.3` on disk prior to finalizing this plan:

| # | Precondition | Verified Source & Exact Measured Value | Phase Gate |
|---|---|---|---|
| **PC-01** | `rust-app-scaffold` baseline exists on disk | `../rust-app-scaffold` (`version = "1.2.3"`, `edition = "2024"`, `resolver = "3"`, `rust-version = "1.95"`, toolchain `1.100.1`) | Phase 0 (`tf-p0`) |
| **PC-02** | Scaffold exposes `21` `app-*` crates, `arch-tests`, `xtask`, and `m0001`–`m0006` | Verified in [Scaffold Guide](../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) and `../rust-app-scaffold/docs/wiki/architecture-overview.md` | Phase 0 (`tf-p0`) |
| **PC-03** | Exact `BEAD_TEMPLATE.md` schema and 18-stage lifecycle exist | Read directly from `../rust-app-scaffold/docs/templates/BEAD_TEMPLATE.md` and `../rust-app-scaffold/docs/lifecycle/AGENTIC_LIFECYCLE.md` | All Phases |
| **PC-04** | Exact `cargo factory` tooling (`tx`, `snapshot`, `undo`, `env-sync`, `doctor`, `verify --json`, `check-migrations`) exists | Verified in `../rust-app-scaffold/Makefile` and `crates/xtask/src/` | All Phases |
| **PC-05** | All TrueFill external crates are free OSS and avoid `burn-tch`/`burn-flex` ARM64 failures | Audited in [Pillar 4](../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md); verified against `deny.toml` license allowlist (`MIT`, `Apache-2.0`, `BSD-*`, `ISC`, `Zlib`, `BSL-1.0`, `Unicode-3.0`, `CC0-1.0`, `CDLA-Permissive-2.0`, `MPL-2.0`) | Spike 1 (`tf-p0`) |
| **PC-06** | Apple Silicon host provides macOS `aarch64`, Docker Desktop/OrbStack, and local NVMe storage | Verified by operator during `HG-03` (`tf-p0-f5-d3`) before native daemon bootstrap | Phase 0 (`HG-03`) |
| **PC-07** | TrueFill repo currently holds documentation specs only (no `implementation_plan/` code or `.beads` DB) | Verified via workspace directory listing; zero conflicting files exist | Pre-execution |

### 1.5 Omissions & Complete v1 Coverage
- **Zero v1 Omissions & Zero Post-v1 Deferrals:** All `23` domain components (`C01`–`C23`), the `UI` Operator Command Center (`102` full-page scrollable screens across `16` pages, zero manual custom trade controls), all `120` tables (`m0007`–`m0024`, `18` migrations), all `14` `ARCH-*` rules, all `26` races (`RACE-01`–`RACE-26`), all `20` C20 Chaos Drills (`D01`–`D20`), all `18` external automated updaters, and all `3` segment-locked Indian brokers (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX) are included in v1 Phases 0–4. (AngelOne & Upstox permanently pruned.)
- All 8 formerly deferred post-v1 items (exchange circular PDF draft extractor `RFC-C10-02`, external cloud dead-man heartbeat `RFC-C19-01`, `cargo-mutants` safety-crate gate `RFC-C20-02`, automated incident-to-drill WAL sanitizer, 2-second startup CPU-vs-Metal crossover auto-tuner `RFC-C15-01`, multi-shard P-core horizontal scaling harness `RFC-C09-01`, multi-entity/family PAN partitioning `RFC-C21-01`, and automated dividend + AIS/TIS JSON reconciliation helper `RFC-C21-02`) are now full v1 atomic beads inside [`P1_f13`](phase1/P1_f13_segregated_ws_lanes_and_storage_v2.md), [`P2_f12`](phase2/P2_f12_execution_hardening_and_chaos_d15_d18.md), [`P3_f9`](phase3/P3_f9_backtest_hardening_and_compute_autotuner.md), and [`P4_f10`](phase4/P4_f10_closed_loop_rl_ope_and_tax_complete.md).

---

## 2. Phase Documentation Directory & Navigation

| Phase / Artifact | Scope & Key Deliverables | Entry Gate | Document |
|---|---|---|---|
| **Phase 0 (`tf-p0`)** | Scaffold v1.2.3 bootstrap, `22` `tf-*` crates (`tf-screener`, `tf-analytics`), `compose.24g/128g.yaml`, `ARCH-01`–`ARCH-14`, `compose.native.yaml`, 6 feasibility spikes, `HG-01`–`HG-03` | Operator sign-off on specs | [phase0/README.md](phase0/README.md) |
| **Phase 1 (`tf-p1`)** | `C10`, `C11`, `C12`, `C01` (`Dhan=1` F&O + `Zerodha=2` EQ), `C13` lakehouse (`~15 GB/yr` live / `~29 GB` 5-yr / `<= 45 GB` cap, `< 25 MB` rules, `< 120 MB/yr` PG, `0 GB` permanent Gold) + **18 updaters**, `C22` Screener + `host_probe` (`m0021`), `C23` Analytics (`m0022`, View 13), 4-Lane WS + `m0023` ([`P1_f13`](phase1/P1_f13_segregated_ws_lanes_and_storage_v2.md)), **5-Yr Historical Rules (`2021–2026+`) & 18-Source Auto-Updater (`m0024`)** ([`P1_f14`](phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md)), `UI v1` | `tf-p0` exit + `HG-01`–`HG-03` | [phase1/README.md](phase1/README.md) |
| **Phase 2 (`tf-p2`)** | `C03`, `C16`, `C02`, `C09`, `C18`, `C19`, `Fyers=3` MCX + `LiveBrokerAccountState` + SEBI guards, Exec Hardening + Cloud Dead-Man + `C20` **20/20 Chaos Drills (`D01`–`D20`)** ([`P2_f12`](phase2/P2_f12_execution_hardening_and_chaos_d15_d18.md)), **Pre-Market `08:45 IST` Risk, Pure MIS, Short Margins, Top-20 Allocator, Zero CAS & Unified Rate Limits (`m0024`)** ([`P2_f13`](phase2/P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md)), `UI v2`, 1-lot live test (`HG-04`, `HG-05`) | `tf-p1` 5-session exit gate | [phase2/README.md](phase2/README.md) |
| **Phase 3 (`tf-p3`)** | `C15` Apple Silicon compute, `C14` permutation registry, `C04` discovery, `C07` position mgmt, `C08` ledger/RL, Backtest Hardening + Loop 1 Auto-Calibrator + 2s Autotuner + Multi-Shard P-Core ([`P3_f9`](phase3/P3_f9_backtest_hardening_and_compute_autotuner.md)), Host-Native `Splash`/`oMLX` Local AI Engines ([`P3_f10`](phase3/P3_f10_host_local_ai_engines.md)), `UI v3` (`m0014`–`m0017`) | `tf-p2` exit + `HG-04`, `HG-05` | [phase3/README.md](phase3/README.md) |
| **Phase 4 (`tf-p4`)** | `C05` ML, `C06` regime, `C17` AutoFactory, `C21` Indian ITR tax, Closed-Loop RL + `DR-OPE` 95% LCB + Family PAN & AIS/TIS Recon ([`P4_f10`](phase4/P4_f10_closed_loop_rl_ope_and_tax_complete.md)), **UI Exhaustive 102-Screen Permutations & Zero Manual Trade** ([`P4_f11`](phase4/P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md)), `UI v4`, production cutover (`HG-06`–`HG-08`) | `tf-p3` exit gate | [phase4/README.md](phase4/README.md) |
| **Ledger** | Complete machine-seedable bead dependency ledger (`Key`, `Bead ID`, `Type`, `Priority`, `Parent`, `Hard Deps`, `Soft Preds`, `Status`) | Synced to all Phase READMEs | [BEAD_DEPENDENCY_LEDGER.md](BEAD_DEPENDENCY_LEDGER.md) |

---

## 3. Master Diagrams

### 3.1 Phase 0–4 Dependency DAG, Parallel Tracks & Human Gates

```mermaid
flowchart TB
  ROOT["tf-root\nDeliver TrueFill Platform\n(370 Beads | 298 Atomic Tasks)"]

  subgraph PH0["Phase 0: tf-p0 (Bootstrap & 6 Spikes)"]
    P0A["Track 0A: Init Scaffold v1.2.3\nremove-demo + env-sync"]
    P0B["Track 0B: 21 base crates/tf-* (+tf-analytics in P1 = 22)\nARCH-01..14 + compose.native/24g/128g"]
    P0C["Track 0C: 6 Feasibility Spikes\nMetal, SHM, Parquet, ML, Brokers"]
    HG01["HG-01: tf-p0-f5-d1\n3 Broker Dev Apps\n(Dhan, Zerodha, Fyers)"]
    HG02["HG-02: tf-p0-f5-d2\nSEBI Static IPv4 Egress"]
    HG03["HG-03: tf-p0-f5-d3\nOpenBao Quorum +\nhost_probe & USB Vault"]
  end

  subgraph PH1["Phase 1: tf-p1 (Truth, Data, 5-Yr Rules & Spine)"]
    P1A["Track 1A: C10 Rules (m0007/24)"]
    P1B["Track 1B: C11 Jobs & C12 Alerts (m0010)"]
    P1C["Track 1C: C01 Dhan + Zerodha (m0008)"]
    P1D["Track 1D: C13 (~15 GB/yr Live / <=45 GB Cap) + 18 Updaters + UI v1"]
    P1E["Track 1E: C22 (m0021), C23 (m0022),\n4-Lane WS (P1_f13) & 5-Yr Rules (P1_f14)"]
  end

  subgraph PH2["Phase 2: tf-p2 (Core, Pure MIS, Top-20 & Chaos Exam)"]
    P2A["Track 2A: C03 RMS & C16 Policy (m0012/24)"]
    P2B["Track 2B: C02 OMS & L5 Sim (m0011)"]
    P2C["Track 2C: C09 Kernel, C19 SHM & C18 Certs (m0013/18)"]
    P2D["Track 2D: Fyers MCX, P2_f13 (MIS/Top-20/Limits),\nChaos 20 Drills (D01-D20) + UI v2"]
    HG04["HG-04: tf-p2-f11-d1\n1-Lot Manual Micro-Live"]
    HG05["HG-05: tf-p2-f11-d2\n1-Lot Micro-Live Recon (+/-INR 0.05)"]
  end

  subgraph PH3["Phase 3: tf-p3 (Research, Ledger & Metal)"]
    P3A["Track 3A: C15 Apple Silicon (m0017)"]
    P3B["Track 3B: C14 Registry (m0017)"]
    P3C["Track 3C: C04 Discovery (m0014)"]
    P3D["Track 3D: C07 PosMgmt, C08 Ledger/RL (m0015/16),\n6-Pillar Gauntlet, Loop 1, Autotuner + UI v3"]
  end

  subgraph PH4["Phase 4: tf-p4 (ML, Autonomy, Tax & Cutover)"]
    P4A["Track 4A: C05 ML (m0014) & C06 Regime (m0015)"]
    P4B["Track 4B: C17 AutoFactory (m0018)"]
    P4C["Track 4C: C21 ITR Tax (m0019/20), Closed-Loop RL/OPE,\nFamily PAN, AIS/TIS & UI v4"]
    HG06["HG-06: tf-p4-f5-d1\nGovernance Gate 1 First Live Cert"]
    HG07["HG-07: tf-p4-f7-d1\nTax CA Pack & FY Lock (TOTP)"]
    HG08["HG-08: tf-p4-f9-d1\nProd Cutover & Solo-Ops Acceptance"]
  end

  ROOT --> HG01
  HG01 --> P0A --> P0B --> P0C
  HG02 --> P1C
  HG03 --> P0C
  P0C --> P1A & P1B
  P1A --> P1C
  P1B --> P1C
  P1C --> P1D
  P1B --> P1D
  P1A & P1B & P1D --> P1E

  P1A --> P2A
  P1D --> P2A
  P2A --> P2C
  P2B --> P2C
  P1C --> P2D
  P2C --> P2D
  P2D --> HG04 --> HG05

  P1D --> P3A
  P2C --> P3B
  P3A --> P3C
  P3B --> P3C
  P3C --> P3D
  P2C --> P3D
  HG05 --> P3A

  P3D --> P4A
  P3C --> P4A
  P4A --> P4B
  P3B --> P4B
  P3D --> P4C
  P1A --> P4C
  P4B --> HG06
  P4C --> HG07
  HG06 --> HG08
  HG07 --> HG08

  classDef root fill:#1e293b,stroke:#0f172a,stroke-width:2px,color:#f8fafc
  classDef p0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef p1 fill:#e0f2fe,stroke:#0369a1,stroke-width:1.5px,color:#0c4a6e
  classDef p2 fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef p3 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef p4 fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef gate fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class ROOT root
  class P0A,P0B,P0C p0
  class P1A,P1B,P1C,P1D p1
  class P2A,P2B,P2C,P2D p2
  class P3A,P3B,P3C,P3D p3
  class P4A,P4B,P4C p4
  class HG01,HG02,HG03,HG04,HG05,HG06,HG07,HG08 gate
```

### 3.2 Recursive Depth-4 Bead Decomposition Tree

TrueFill strictly enforces the `plan-beads` depth cap (`<= 4` levels). Every Level-4 leaf bead satisfies all five atomicity gates: one verb, one machine verifier, one landing unit, startable cold, and honest `spike`/`decision` typing.

```mermaid
flowchart LR
  L1["Level 1: Root Epic\ntf-root\n(1 Epic — All C01-C21 + UI)"]

  L2A["Level 2: Phase Epic\ntf-p0..tf-p4\n(5 Phase Epics)"]
  L2B["Level 2 Rule:\nEach Phase ends in a\nquantifiable exit gate"]

  L3A["Level 3: Feature\ntf-pN-fM\n(Component or Subsystem Slice)"]
  L3B["Level 3 Rule:\nOwns 1 migration, crate,\nor integration surface"]

  L4T["Level 4: task\ntf-pN-fM-tK\n(< 5 min, 1 verb, 1 verifier)"]
  L4S["Level 4: spike\ntf-pN-fM-sK\n(Time-boxed proof -> decision note)"]
  L4D["Level 4: decision\ntf-pN-fM-dK\n(Human Gate HG-01..HG-08)"]

  L1 --> L2A
  L2A --- L2B
  L2A --> L3A
  L3A --- L3B
  L3A --> L4T
  L3A --> L4S
  L3A --> L4D

  classDef l1 fill:#1e293b,stroke:#0f172a,stroke-width:2px,color:#f8fafc
  classDef l2 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef l3 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef lt fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef ls fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ld fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef rule fill:#f1f5f9,stroke:#64748b,stroke-dasharray:4 4,color:#334155

  class L1 l1
  class L2A l2
  class L3A l3
  class L4T lt
  class L4S ls
  class L4D ld
  class L2B,L3B rule
```

### 3.3 Agentic Execution Loop (`cargo factory` + `bd` + CodeGraph)

```mermaid
flowchart LR
  S1["1. bd ready &\nbd update --claim"] --> S2["2. codegraph\nquery/explore/impact"]
  S2 --> S3["3. cargo factory\nsnapshot & tx begin"]
  S3 --> S4["4. Build Leaf\n(crates/* -> services/*)"]
  S4 --> S5["5. cargo factory\nenv-sync & doctor"]
  S5 --> S6["6. cargo factory\nverify --json"]
  S6 -- "fail" --> S7["7. Repair or\nsnapshot undo --apply"]
  S7 --> S4
  S6 -- "all_ok: true" --> S8["8. cargo factory\ntx pr & tx gc"]
  S8 --> S9["9. bd close\n(Quote DoD Output)"]

  classDef plan fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef work fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef check fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef fail fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef done fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class S1,S2 plan
  class S3,S4 work
  class S5,S6 check
  class S7 fail
  class S8,S9 done
```

---

## 4. Root Epic Definition (`tf-root`)

Strictly conforms to `rust-app-scaffold/docs/templates/BEAD_TEMPLATE.md` and `plan-beads` §4 (all 11 mandatory `#####` subsections in exact schema order):

#### `tf-root` — Deliver TrueFill autonomous trading platform
- **Bead ID:** `tf-root`
- **Parent:** `none`
- **Type:** `epic`
- **Estimated Effort:** `298 atomic leaves (< 5 min each) across Phases 0-4 (370 total beads)`
- **Research Completed:** `yes`
- **Owning Component(s):** `All (C01-C23 + UI)`

##### Objective
Deliver the complete, production-verified TrueFill v1.0 autonomous algorithmic trading, research, risk, data analytics, closed-loop RL, and Indian ITR tax platform integrated into `rust-app-scaffold v1.2.3`, meeting all solo-maintainer targets (`<= 15 min/day` weekday ops, `<= 60 min/week` governance, `< 36.21 µs` Cluster 2B dispatch, `0 paise` replay drift, `20/20` C20 Chaos Drills green, `~15 GB/yr` live / `~29 GB` 5-yr / `<= 45 GB` cap storage, and `±₹1.00` FY ITR reconciliation) with zero live capital risked before Phase 2 exits green.

##### Description
Decomposes TrueFill into 5 sequential Phase Epics (`tf-p0` through `tf-p4`), `52` feature slices across `22` `crates/tf-*` packages (`20` `#![forbid(unsafe_code)]` incl. `tf-screener` & `tf-analytics` + `2` audited unsafe leaves `tf-sys-apple` and `tf-shm`), `7` `services/*`, `3` `bins/*`, `18` reversible SeaORM 2.0 migrations (`m0007`–`m0024`, `120` tables, `4` SQL roles), `ui/` React 19 PWA Command Center (**`102` full-page scrollable Paper artboards across `16` pages**, `102`-page PDF design book, zero manual custom trade controls), and `8` explicit Human Gates (`HG-01`–`HG-08`). All work executes strictly through `rust-app-scaffold` anchors (`FACTORY_ANCHOR`), isolated `cargo factory tx` worktrees, `codegraph` reuse checks, and `cargo factory verify --json`.

##### Context
Grounded in all 106 TrueFill specification documents ([README](../README.md), [ARCHITECTURE](../ARCHITECTURE.md), [DEVELOPMENT_LIFECYCLE](../lifecycle/DEVELOPMENT_LIFECYCLE.md), [ADR_RFC_INDEX](../adr/ADR_RFC_INDEX.md), [context/PROJECT_CONTEXT.md](../context/PROJECT_CONTEXT.md), Pillars [P01](../spec/pillars/PRD_SOLO_PROFITABILITY_MISSION.md)–[P10](../spec/pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md), Components `C01`–`C23` + `UI`, and 17 deep sub-specs) plus inspected `rust-app-scaffold v1.2.3` (`edition = "2024"`, toolchain `1.100.1`, `deny.toml` OSS allowlist, `app-*` foundation crates, `m0001`–`m0006`). Error/logging/perf budgets follow [P08](../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) (`thiserror 2.0`, zero unwrap/panic, `SecretString`/`RedactedText`) and [P09](../spec/pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) (`< 36.21 µs` dispatch, `0` hot-path allocs).

##### Priority
`P0` (mirrored in `bd -p 0`; critical-path root container for the entire TrueFill program).

##### Dependencies
`none` (root epic; containment parent: `none`). All child Phase Epics (`tf-p0`–`tf-p4`) attach via `--parent tf-root`.

##### Predecessors
Operator sign-off on all 106 specification documents and pre-execution checklist (`HG-01` / `tf-p0-f5-d1` gates Phase 0 execution).

##### Impediments
- Live `.beads` database creation, `init-project.sh`, and code generation remain intentionally blocked until explicit operator approval of `HG-01` (`tf-p0-f5-d1`).
- External broker credentials, OpenBao initialization keys, SEBI static egress IP, and Telegram bot token require human provisioning at `HG-02` (`tf-p0-f5-d2`) and `HG-03` (`tf-p0-f5-d3`).
- Real-money trading remains blocked until `HG-04` (`tf-p2-f11-d1`) and `HG-05` (`tf-p2-f11-d2`) pass.

##### Status
`open` (planning complete; awaiting `HG-01` operator authorization to seed live `.beads` DB and begin `tf-p0`).

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy) across all `21` `app-*` crates and `22` `tf-*` crates (`codegraph query/explore/impact`)
- [ ] Implemented via `crates/*` helpers and `app-pools` (zero direct DB/Valkey/NATS bypasses, enforced by `ARCH-05`)
- [ ] Unit/integration tests cover happy path + edge cases (all 6 verification tiers including `20/20` C20 Chaos Drills and `ARCH-01`–`ARCH-14`)
- [ ] Structured async logging, graceful errors, and perf/accuracy reviewed (`< 36.21 µs` Cluster 2B, `0` hot-path allocs via `dhat`, `0 paise` replay drift, `±₹1.00` ITR match, `RedactedText` scrubbers)
- [ ] `./scripts/check-all.sh` passes (`make check`, `make check-migrations`, `make contracts`, `make parity`, `make chaos`, `cargo deny check`)
- [ ] **Single Machine Verifier:** `make release-gate && cargo factory verify --json` exits `0` with `"all_ok": true` AND `bd list --parent tf-root --status open` reports `0` open v1 implementation leaves (only explicitly approved post-v1 RFC beads remain open)

##### Activity Log
- `2026-12-27T20:59Z` — created `implementation_plan/README.md` from approved 44-doc TrueFill wiki (pre-execution spec; no live `.beads` DB created yet).

##### Decisions
- Anchor all v1 implementation on `rust-app-scaffold v1.2.3` with `unsafe` strictly quarantined to `tf-sys-apple` and `tf-shm` (`ARCH-02`).
- Use pure-Rust ML stack (`forust-ml 0.8.1` + `candle-core 0.11.1`/`candle-nn 0.11.1` + `objc2-metal 0.3.2` + `ndarray 0.17`); ban `burn-tch`, `burn-flex`, `gemm-f16`, `ort`, `pyo3`, and `openssl-sys` ([P04](../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md), [LIB_02](../spec/pillars/libraries/LIB_02_ml_statistics_and_quant_math.md)).
- Keep live `.beads` seeding, `init-project.sh`, and real-money execution strictly behind explicit Human Gates (`HG-01`–`HG-08`).

---

## 5. 18-Stage `rust-app-scaffold` Agentic Lifecycle Mapping Table

Maps every stage from `rust-app-scaffold/docs/lifecycle/AGENTIC_LIFECYCLE.md` onto TrueFill's Phases, durable artifacts, and concrete `cargo factory` + `codegraph` workflow commands:

| # | Stage | TrueFill Phase(s) | TrueFill Artifacts & Output | Exact `cargo factory` / `codegraph` / `bd` Workflow |
|---|---|---|---|---|
| 1 | **intake** | Pre-P0 (`tf-root`) | Root Epic `tf-root` + Phase Epics `tf-p0`–`tf-p4` | `bd create --silent --type epic` (post-`HG-01` approval) |
| 2 | **prd / rfc** | Pre-P0 (Done) | [P01 Mission PRD](../spec/pillars/PRD_SOLO_PROFITABILITY_MISSION.md) + **58 RFCs** in [ADR_RFC_INDEX](../adr/ADR_RFC_INDEX.md) | Verified in repo; `cargo factory doctor` checks repo baseline |
| 3 | **analyse** | Pre-P0 & P0 | [P04 Feasibility](../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) + `deny.toml` OSS audit | `cargo deny check` + `cargo factory verify --json` (license check) |
| 4 | **spec** | Pre-P0 (Done) | 24 component specs (`C01–C23` + `UI`) + **17 deep sub-specs** + [P05 DB](../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) + [P07 API](../spec/pillars/API_DESIGN_AND_CONTRACTS.md) | `cargo factory validate-spec --all --json` |
| 5 | **research** | Every Leaf (`P0`–`P4`) | Reuse inventory across `21` `app-*` and `22` `tf-*` crates | `codegraph query <sym>`, `codegraph explore <mod>`, `codegraph impact <fn>` |
| 6 | **formulate** | Pre-P0 & Every Feature | DRY/KISS/hexagonal port-adapter choice documented in Bead `Decisions` | `cargo factory context --task "<goal>" --budget 4000` |
| 7 | **architect** | Pre-P0 & P0 | **93 ADRs** + [ARCHITECTURE](../ARCHITECTURE.md) + `ARCH-01`–`ARCH-14` | `cargo factory graph --crate <pkg> --json` |
| 8 | **structure** | Pre-P0 (This Plan) | Recursive Depth-4 tree (`298` `< 5 min` leaves / `370` total) + [BEAD_DEPENDENCY_LEDGER](BEAD_DEPENDENCY_LEDGER.md) | Bulk seeding blueprint (Section 7); `bd dep list <sample>` |
| 9 | **prototype** | Phase 0 (`tf-p0`) | 6 Phase 0 Technical Spikes (Metal, `tf-shm`, Parquet, `forust-ml`/`candle`, Dhan/Zerodha/SPAN) | `cargo factory tx begin spike-<n> --from-origin` + `cargo factory snapshot` |
| 10 | **design** | Phase 0–4 (Per Feature) | Rust traits, DTOs, `m0007`–`m0024` SeaORM DDL, NATS/Valkey keys, OpenAPI 3.1 schemas | `cargo factory tx begin <slug> --from-origin` + `cargo factory env-sync --check` |
| 11 | **refine** | Before Every Leaf | All 11 `BEAD_TEMPLATE.md` fields complete, `Research Completed: yes`, empty `Impediments` | `bd show <id>` + `bd update <id> --claim` |
| 12 | **build** | Phases 0–4 | Implement strictly `crates/*` first, then thin `services/*`, `bins/*`, and `ui/` wiring | `cargo factory snapshot` -> edit in `.factory-tx/<slug>` -> `cargo factory env-sync` |
| 13 | **test** | Phases 0–4 | Unit, `proptest`, golden determinism, causality, real-infra integration, and C20 Chaos Drills | `cargo test --workspace` + `make chaos` + rollback via `cargo factory undo --apply` if corrupted |
| 14 | **verify** | Every PR (`P0`–`P4`) | Formatting, Clippy JSON `-D warnings`, `ARCH-01`–`ARCH-14`, AST migration guard, docs | `cargo factory verify --json --repair-hints` + `cargo factory check-migrations` |
| 15 | **benchmark** | Phases 1–4 | `criterion 0.8` latency budgets (`< 36.21 µs`, `tf-ml < 250 µs`, DataFusion `< 500 ms`), `dhat` 0-alloc, Metal parity | `make parity` + `cargo bench --workspace` |
| 16 | **integrate** | Phases 0–4 | Docker Compose (`compose.yaml` + `compose.native.yaml`), Envoy/Caddy, `m0007`–`m0024` round-trip, OpenAPI/TS sync | `cargo factory doctor` + `make check-migrations` + `make contracts` + `cargo factory env-sync` |
| 17 | **validate** | Every Phase Exit | Full `make check` (`./scripts/check-all.sh`), `make release-gate`, UI E2E (`make ui-check`, `make visual-qa`), `HG-04`–`HG-08` | `make check` + `cargo factory verify --json` (`"all_ok": true`) |
| 18 | **close** | Every Leaf & Phase Exit | Quote DoD verifier output, update docs/CHANGELOG/Mermaid, merge isolated TX worktree, prune | `cargo factory tx pr <slug> --title "..." --auto-merge` -> `cargo factory tx gc` -> `bd close <id>` |

---

## 6. Master Human Gates Registry (`HG-01`–`HG-08`)

Every permanent human constraint (spec sign-off, secrets, hardware, legal/disk acceptance, live capital authorization, tax locking) is explicitly registered as a `decision` bead. Automation **must halt** at each gate until the required proof is recorded.

| Gate ID | Bead ID | Phase | Gate Title | Why Automation Stops Here | Exact Verification Proof Required |
|---|---|---|---|---|---|
| **HG-01** | `tf-p0-f5-d1` | Phase 0 | Obtain 3 Segment-Locked Broker Developer Apps | Requires personal Dhan (F&O), Zerodha (EQ), and Fyers (MCX) developer accounts and TOTP seeds (never stored in `.env`/git). | Secret paths populated under `secret/truefill/broker/brokers/*` in OpenBao; zero plaintext credentials in repo; read-only auth check passes for Dhan + Zerodha. |
| **HG-02** | `tf-p0-f5-d2` | Phase 0 | Provision SEBI-Whitelisted Static IPv4 Egress Endpoint | Requires ISP/VPS static IPv4 contract and whitelisting across all 3 broker developer consoles. | Envoy static egress matches whitelisted IPv4; Envoy returns HTTP `403` on unlisted test domain. |
| **HG-03** | `tf-p0-f5-d3` | Phase 0 | Initialize OpenBao Root Unseal Quorum & `host_probe` / USB Vault | Requires human custody of OpenBao unseal shares/root token, single-host `host_probe` auto-detection (Macs & unknown Linux/macOS cloud VMs), USB-C `/Volumes/TrueFillVault`, and optional Google Ultra 20 TB remote. | OpenBao `status` reports `Sealed: false`; `host_probe` row written to `host_runtime_profiles`; `/Volumes/TrueFillVault` reachable; Telegram test ping delivered via C12. |
| **HG-04** | `tf-p2-f11-d1` | Phase 2 | 1-Lot Manual Micro-Live Trade & Contract-Note Check | First real-money order execution; verifies end-to-end C18 cert minting, Envoy static IP, broker fill handling, and C03 statutory charge accuracy. | Signed 283-byte Ed25519 cert minted via TOTP; 1-lot trade executed & closed (`net_qty == 0`); C03 charges match real broker contract note PDF within `±₹0.05` (`5 paise`). |
| **HG-05** | `tf-p2-f11-d2` | Phase 2 | Phase 2 Exit & 20/20 Chaos Exam Sign-Off | Protects real capital from tail disasters (`kill -9`, `SIGSTOP`, HTTP 500 flatten, flash crash, expiry STT trap, DB pause, tampered cert, `D13..D18`, and `D19..D20` pure-MIS / Top-20 / CAS-exclusion / rate-limit drills). | `make chaos` logs show `20/20 PASS`; `state_hash` parity reports `0 paise` delta across `Backtest`/`Paper`/`WAL`; operator signs off on `chaos_scorecards` summary. |
| **HG-06** | `tf-p4-f5-d1` | Phase 4 | C18 Gate 1 First Autonomous-Strategy Live Certificate | Enforces zero-bypass human sovereignty (`ADR-C17-01`, `ADR-C18-01`): C17 AutoFactory stops strictly at `PAPER_SHADOW` and cannot mint live certs. | Candidate passed `>= 10` live shadow days and `>= 30` zero-capital paper trades; operator reviews C18 Promotion Dossier and signs cert via TOTP + OpenBao Transit Ed25519. |
| **HG-07** | `tf-p4-f7-d1` | Phase 4 | Legacy Opening Equity Lots CSV & CA Review of FY Pack | Legal/tax filing acceptance requires human supply of pre-TrueFill lots and verification against broker tax P&L, AIS/TIS, Sec 112A grandfathering, and CA sign-off. | Signed 8-file CA pack exported in `< 2 s`; Drill 12 confirms `0` paper/virtual-netting rows; FY totals match broker statements within `±₹1.00`; TOTP-gated FY lock recorded in `tax_fy_snapshots`. |
| **HG-08** | `tf-p4-f9-d1` | Phase 4 | Final Go-Live Approval for Autonomous Operation | Confirms the finished v1.0 platform satisfies the North Star mission (`<= 15 min/day` weekday ops, `<= 60 min/week` governance) before closing `tf-root`. | `make release-gate && cargo factory verify --json` returns `"all_ok": true`; `ui` sustains `60 fps` under 500-symbol bursts; operator accepts 1 full week runbook log and closes `tf-root`. |

---

## 7. Deterministic Bulk `bd` Seeding Blueprint (Readiness Spec — NOT Executed Yet)

This blueprint satisfies `plan-beads` §5 verbatim. Execute it **only after** the operator approves `HG-01` (`tf-p0-f5-d1`).

### 7.1 Level-Order Spec Structure (`scripts/seed_truefill_beads.py` — Planned File)
- **Strict Level Order:** Arrays are emitted top-down so every referenced key is created before any child or dependent references it:
  1. Level 1: `tf-root` (`epic`, `parent=None`).
  2. Level 2: `tf-p0`, `tf-p1`, `tf-p2`, `tf-p3`, `tf-p4` (`epic`, `parent="tf-root"`).
  3. Level 3: All Phase Features `tf-pN-fM` (`feature` / `epic` grouping, `parent="tf-pN"`).
  4. Level 4: All `312` atomic leaves (`298` `task` + `6` `spike` + `8` `decision`, `parent="tf-pN-fM"`), carrying all 11 mandatory `BEAD_TEMPLATE.md` fields in the description body plus `preds` (soft) and `deps` (hard `blocks` edges) — total **`370` beads** (verified acyclic in [BEAD_DEPENDENCY_LEDGER.md](BEAD_DEPENDENCY_LEDGER.md)).
- **Exact Spec Tuple Schema (10 Fields — Checked by AST Scan):**
  `(key, parent_key, bead_type, priority, title, components, objective, description, dod_cmd, hard_deps)`
  Every tuple must have exact arity `10` (zero variable-length splats).

### 7.2 Mandatory Pre-Flight Checks (Before Touching `.beads`)
```bash
# 1. Bytecode syntax check (zero syntax errors)
python3 -m py_compile scripts/seed_truefill_beads.py

# 2. AST arity scan proving every spec entry has exact arity 10 and unique keys
python3 -c '
import ast, pathlib, sys
tree = ast.parse(pathlib.Path("scripts/seed_truefill_beads.py").read_text())
keys = []
for node in ast.walk(tree):
    if isinstance(node, ast.Call) and isinstance(node.func, ast.Name) and node.func.id == "bead":
        assert len(node.args) == 10 and not node.keywords, f"bad arity line {node.lineno}"
        assert isinstance(node.args[0], ast.Constant), f"non-literal key line {node.lineno}"
        keys.append(node.args[0].value)
assert len(keys) == len(set(keys)), "duplicate bead keys detected"
print(f"AST OK: {len(keys)} unique specs, exact arity 10")
'
```

### 7.3 Crash-Safe Seeding Contract (`sys.excepthook` + Partial-Map Dump)
- Install a custom `sys.excepthook` inside `scripts/seed_truefill_beads.py` that atomically writes `key_to_id.partial.json` on **any** exception (including `KeyboardInterrupt` or nonzero `bd` exit).
- After any partial failure, **never** blind-rerun the script; pass `--resume key_to_id.partial.json` so already-created keys are skipped and only missing nodes and missing `bd dep add` edges are created.
- Create every bead with `--silent` (parse final stdout line as exact `bd` ID) and `--parent <parent_id>` for containment.
- Wire every hard blocker inline via `bd dep add <child_id> <blocker_id>` (never rely on prose-only dependencies).

### 7.4 Post-Seed Mechanical Verification (Quote All Outputs Before Closing Seeding Bead)
```bash
# 1. Confirm created count matches spec count exactly
bd stats

# 2. JSON probe: verify hard `blocks` edge count matches declared spec edge count
bd list --json --status open | python3 -c '
import json, sys
items = json.load(sys.stdin)
blocks = sum(
    1 for it in items for dep in (it.get("dependencies") or [])
    if dep.get("type") == "blocks"
)
print(f"open_items={len(items)} blocks_edges={blocks}")
'

# 3. Verify containment and dependency wiring on representative samples
bd dep list tf-p2-f11-d1
bd show tf-root
bd show tf-p0-f5-d1

# 4. Generate BEAD_DEPENDENCY_LEDGER.md updates directly from `bd list --json`
#    (Never transcribe bead IDs manually from terminal scrollback.)
```

---

## 8. Cross-References & Complete Plan Suite

- **Phase Plans:** [Phase 0 — Bootstrap & Spikes](phase0/README.md) | [Phase 1 — Truth, Data, 5-Yr Rules, Analytics & Spine](phase1/README.md) ([C23 Plan](phase1/P1_f12_c23_data_analytics.md), [WS Lanes v2](phase1/P1_f13_segregated_ws_lanes_and_storage_v2.md), [5-Yr Rules & 18 Updaters](phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md)) | [Phase 2 — Core, Pure MIS, Top-20 & 20-Drill Chaos Exam](phase2/README.md) ([Exec Hardening](phase2/P2_f12_execution_hardening_and_chaos_d15_d18.md), [Pre-Market Risk, MIS, Top-20 & Rate Limits](phase2/P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md)) | [Phase 3 — Research, Ledger, Autotuner & Metal](phase3/README.md) ([Backtest Hardening](phase3/P3_f9_backtest_hardening_and_compute_autotuner.md)) | [Phase 4 — ML, Autonomy, Closed-Loop RL, Tax & 102-Screen Cockpit](phase4/README.md) ([RL/OPE & Tax](phase4/P4_f10_closed_loop_rl_ope_and_tax_complete.md), [102-Screen UI Permutations & Zero Manual Trade](phase4/P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md))
- **Dependency Ledger:** [BEAD_DEPENDENCY_LEDGER.md](BEAD_DEPENDENCY_LEDGER.md)
- **Master TrueFill Wiki:** [Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../lifecycle/DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../adr/ADR_RFC_INDEX.md) | [Scaffold Integration Guide](../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Coding & DoD](../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Rust Ecosystem & Feasibility](../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)
