# TrueFill — Component Development Lifecycle & Phase Gates

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../adr/ADR_RFC_INDEX.md) | [Scaffold Guide](../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Coding & DoD](../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Implementation Plan](../implementation_plan/README.md) | [Bead Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)

---

## 1. Plain-English Purpose

Building 23 tightly coupled trading components (`C01..C23` + `UI`, `24` total, **`370` Beads: `298` atomic `< 5 min` tasks, `52` features, `6` epics, `6` spikes, `8` human gates**) in a single big bang is risky and hard to verify for a solo maintainer. This document defines the **exact dependency-ordered build sequence (Phases 0–4)**, **parallel engineering tracks**, **7-stage per-component lifecycle**, **Phase 0 technical feasibility spikes**, and **strict quantitative exit gates** matching **zero v2+ deferrals** (every hardening, 5-yr historical rules corpus, 18 updaters, pure MIS / short margins / `08:45 IST` risk plan, Top-20 conviction allocator, 4-lane WS, `~15 GB/yr` live / `~29 GB` 5-yr storage, 3-loop RL, DR-OPE, and tax feature ships inside Phases 1–4 before go-live) and the **8-Gate Universal Definition of Done** ([Coding Practices & Repo Structure](../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)).

> [!CAUTION]
> **Hard Capital Rule:** Zero real-money orders are permitted until **Phase 2** exits `100%` green — including passing **all 20 drills (`D01..D20`)** in [C20 Chaos & Verification Harness](../spec/components/C20_chaos_verification_harness.md), all `ARCH-01..ARCH-14` fitness tests, the **`cargo-mutants` mutation-testing gate** on safety crates (`tf-oms`, `tf-rms`, `tf-constraints`, `tf-governance`, `tf-kernel`, `tf-tax`), and reconciling a 1-lot manual micro-live test to the real broker contract note within `±₹0.05`.

---

## 2. Phased Build Dependency DAG

```mermaid
flowchart TB
  P0["Phase 0: Bootstrap, 6 Spikes & Foundation\n(Init rust-app-scaffold v1.2.3, remove-demo,\ncompose.native + host_probe .env.host-auto,\n22 crates/tf-*, tf-core 256B, ARCH-01..14)"]

  subgraph P1["Phase 1: Truth, Data Plane, Screener, Analytics & Spine (m0007..m0010, m0021..m0024)"]
    C10["C10 Market Rules (m0007/24)\n(2021-2026+ <25MB, Budget 2026 STT,\nEXCLUDE gist, US-DST)"]
    C11["C11 Resumable Jobs (m0010)\n(Fenced lease_token,\nPre-Market DAG, Lanes 1-3)"]
    C12["C12 Alerting Engine (m0010)\n(P0 Direct-Fire, RedactedText,\nTelegram/PWA Failover)"]
    C01["C01 Broker Gateway (m0008/23)\n(OpenBao TOTP, 4-Lane WS,\nBlack-76 + SVI)"]
    C13["C13 Medallion Lakehouse (m0009/23/24)\n(~15 GB/yr Live, ~29 GB 5yr, <=45 GB Cap,\n0 GB Gold, 18 Updaters)"]
    C22["C22 Screener & Host Lock (m0021)\n(tf-screener, 12A+30B <=45 GB,\nPENDING_DEMOTION, host_session_locks)"]
    C23["C23 Data Analytics (m0022)\n(tf-analytics, 0 Dup Ticks,\n4-Stage Readiness, View 13)"]
    UI1["UI v1: Feed Health, Screener,\nAnalytics (View 13), L5 Chain & Jobs"]
  end

  subgraph P2["Phase 2: Deterministic Core, Safety & 20 Chaos Drills (m0011..m0013, m0018/20/23/24)"]
    C03["C03 Indian RMS & SPAN (m0012/24)\n(Pure MIS, 08:45 Risk, +2% ELM,\nZero Cal-Spread, EQ 20%, i128 Charges)"]
    C16["C16 User Constraints (m0012/24)\n(5 Domains, <5us Flat Table,\nTop-20 Decreasing Alloc, Anti-Tilt)"]
    C02["C02 OMS & L5 Sim (m0011/23)\n(11-State FSM, Zero CAS, Unified Limits,\nMPP, Disaster SL-L, OTR 35:1)"]
    C09["C09 Deterministic Kernel (m0013)\n(10-Stage step, TFWL WAL,\n4x rtrb 128B, syn Guard)"]
    C18["C18 Lifecycle & Gates (m0018)\n(283B Ed25519 Certs,\nStrategy x Broker Matrix)"]
    C19["C19 Kill Switch (m0013)\n(<10ns 384B SHM, tf-watchdog,\n7-Phase Short-First Flatten)"]
    P2F7["P2_f7: Fyers MCX (prost),\nLive Capital & SEBI Pre-Trade Guards"]
    C20["C20 Chaos Harness (m0020)\n(All 20 Nightmare Drills D01-D20 +\ncargo-mutants Gate)"]
    UI2["UI v2: Sticky Kill Bar, No Manual Trade,\nAction Center, RMS, C16/C18\n(102 Screens, 16 Pages, 93 Tokens, 20 Shared)"]
  end

  subgraph P3["Phase 3: Research, Discovery, Ledger & Apple Silicon (m0014..m0017)"]
    C15["C15 Compute Engine (m0017)\n(host_probe, Metal/CpuSimd,\ntf-sys-apple, 16KiB, AMX, QoS)"]
    C14["C14 Permutation Registry (m0017)\n(7-Pass CBOR AST, Global N,\nLRU Memo, 180d Zombie)"]
    C04["C04 Strategy Discovery (m0014)\n(7 Causal Families, Typed IR,\n6-Stage Anti-Overfit Gauntlet)"]
    C07["C07 Position Mgmt (m0015)\n(House-Money Pyramid,\nF&O Rolls, Free Spreads)"]
    C08["C08 Decision Ledger & RL (m0016)\n(0-Paise Waterfall, +5m..Expiry,\npgvector HNSW, RL Parquet)"]
    UI3["UI v3: Strategy Lab,\nRegistry Coverage & C08 Replay"]
  end

  subgraph P4["Phase 4: ML, Regime, Autonomy, ITR Tax & Full Cockpit (m0014..m0020)"]
    C05["C05 Strategy ML (m0014)\n(forust-ml tf-ml <250us GBDT,\nCQL Exit, PSI/Brier Fallback)"]
    C06["C06 Regime Engine (m0015)\n(Student-t HMM, BOCPD 0.85,\nNIG Affinity, AMX Alloc)"]
    C17["C17 Autonomous Loop (m0018)\n(7-Stage AutoFactory, 08:40 Stop,\nTriple-Wall Live Isolation)"]
    C21["C21 Indian ITR Tax (m0019/20)\n(LIVE-Only, Cross-Broker FIFO,\n112A, ICAI, 44AB, 8-File Pack)"]
    UI4["UI v4: Full Command Center\n(ML Drift, AutoFactory, Tax Desk)"]
  end

  P0 --> C10 & C11 & C12
  C10 --> C01
  C11 --> C01
  C01 --> C13
  C10 --> C22
  C11 --> C22
  C13 --> C22
  C13 --> C23
  C22 --> C23
  C22 --> UI1
  C23 --> UI1
  C13 --> UI1
  C12 --> UI1

  C10 --> C03
  C13 --> C03
  C03 --> C09
  C16 --> C09
  C02 --> C09
  C18 --> C09
  C19 --> C09
  C09 --> C20
  C01 --> P2F7
  C19 --> C20
  C09 --> UI2
  C19 --> UI2

  C13 --> C15
  C09 --> C14
  C15 --> C04
  C14 --> C04
  C04 --> C07
  C09 --> C08
  C04 --> UI3
  C08 --> UI3

  C08 --> C05
  C04 --> C05
  C08 --> C06
  C05 --> C06
  C06 --> C17
  C14 --> C17
  C18 --> C17
  C08 --> C21
  C10 --> C21
  C17 --> UI4
  C21 --> UI4

  classDef p0 fill:#f1f5f9,stroke:#334155,stroke-width:2px,color:#0f172a
  classDef p1 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef p2 fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef p3 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef p4 fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f

  class P0 p0
  class C10,C11,C12,C01,C13,C22,C23,UI1 p1
  class C03,C16,C02,C09,C18,C19,P2F7,C20,UI2 p2
  class C15,C14,C04,C07,C08,UI3 p3
  class C05,C06,C17,C21,UI4 p4
```

---

## 3. Standard 7-Stage Component Lifecycle (Every Component `C01`–`C23` & `UI`)

Every component advances strictly through these seven verified stages — backed by the **8-Gate Universal Definition of Done** in [Coding Practices & Repo Structure](../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md):

```mermaid
stateDiagram-v2
  [*] --> SpecApproved : Pass 3 Docs Signed Off by Operator
  SpecApproved --> ContractFrozen : Rust Traits, DTOs, m0007..m0024 DDL, NATS/Valkey Keys Locked
  ContractFrozen --> CoreImpl : Pure Logic + Bounded Configs + Preconditions Implemented
  CoreImpl --> UnitPropertyGreen : Unit, Property, Golden, Causal & ARCH-01..14 100% Green
  UnitPropertyGreen --> IntegrationGreen : Real Postgres 17, Valkey, NATS, OpenBao, Parquet Tests Green
  IntegrationGreen --> ShadowParity : Runs Against Live Data With Zero Real Capital
  ShadowParity --> ProdReady : Chaos Drills (C20), Criterion/dhat Benchmarks, UI & Runbook Wired
  ProdReady --> [*]

  UnitPropertyGreen --> CoreImpl : Math / invariant / edge-case bug found
  IntegrationGreen --> CoreImpl : Wire / schema / race mismatch found
  ShadowParity --> UnitPropertyGreen : Live slippage, margin, or parity drift detected

  classDef init fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef build fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef verify fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef done fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class SpecApproved,ContractFrozen init
  class CoreImpl,UnitPropertyGreen build
  class IntegrationGreen,ShadowParity verify
  class ProdReady done
```

---

## 4. Phase-by-Phase Scope, Parallel Tracks & Quantifiable Exit Gates

### Phase 0 — Bootstrap, 6 Technical Spikes & Workspace Foundation ([Plan](../implementation_plan/phase0/README.md) | `38` Beads)
- **Deliverables:** Follow [Scaffold Integration Guide](../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) verbatim: initialize `rust-app-scaffold v1.2.3` into `TrueFill/`, run `./scripts/init-project.sh --project truefill ...`, run `./scripts/remove-demo.sh --apply`, scaffold all **`22` `crates/tf-*` crates** (`20` `#![forbid(unsafe_code)]` incl. `tf-screener` via `tf-p0-f2-t9` & `tf-analytics` via `tf-p1-f12-t2` + `2` audited unsafe leaves `tf-sys-apple` & `tf-shm`), `7` `services/*`, and `3` `bins/*`, wire **`ARCH-01..ARCH-14`** in `crates/arch-tests`, create `compose.native.yaml` + **`host_probe` (`tf-cli host detect` -> `infra/.env.host-auto`)**, complete **`HG-01`** (`3` broker dev apps: Dhan, Zerodha, Fyers), **`HG-02`** (static IPv4 egress), and **`HG-03`** (OpenBao quorum + single-host `host_probe` + USB-C `/Volumes/TrueFillVault` + optional Google Ultra 20 TB `gdrive_ultra_crypt`), and execute all **6 Phase 0 Technical Spikes** from [Rust Ecosystem & Feasibility](../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) (Metal `16 KiB` zero-copy, `forust-ml` `FlatTreeNode` `< 120 µs`, `384 B` `tf-shm` `/tf_kill_watchdog_v1`, Fyers `fyers_tbt.proto` `prost 0.14.6` Protobuf, NCL `.spn` `quick-xml`, and DataFusion `< 500 ms` scan).
- **Entry Gate:** Explicit operator approval of all **106 specifications** (incl. `context/*.md` & [design/paper/README.md](../design/paper/README.md)), **93 ADRs**, **58 RFCs**, **26 races (`RACE-01..RACE-26`)**, **20 Chaos Drills (`D01..D20`)**, **18 updaters**, library deep-dives, solo runbook & **370-Bead** plan (`298` atomic `< 5 min` tasks, `52` features, `6` epics, `6` spikes, `8` human gates) at the repository root (`README.md`, `context/`, `spec/pillars/`, `spec/pillars/libraries/`, `spec/components/`, `implementation_plan/`).
- **Exit Gates:**
  1. `make check` (`fmt`, `clippy -D warnings`, `deny`, `arch`, `docs`, `check-migrations`, `test`) passes `100%` in Linux Docker Compose.
  2. `cargo test --workspace` and all 6 Phase 0 technical spikes pass natively on Apple Silicon ARM64.
  3. Static compile assertions confirm `size_of::<TickL5>() == 256`, `align_of::<TickL5>() == 128`, and `size_of::<WatchdogShmRegion>() == 384`.
  4. **`HG-01..03` Sign-Off:** `3` broker dev apps (`Dhan`, `Zerodha`, `Fyers`), static IPv4 egress, OpenBao quorum, single-host **`host_probe`** (`infra/.env.host-auto`), USB-C **`/Volumes/TrueFillVault`** (`usb_vault_crypt`), and optional Google Ultra 20 TB (`gdrive_ultra_crypt`) verified.

### Phase 1 — Truth, Data Plane, 5-Yr Rules, Screener, Analytics, 4-Lane WS & Honest Storage ([Plan](../implementation_plan/phase1/README.md) | `85` baseline + [`P1_f13`](../implementation_plan/phase1/P1_f13_segregated_ws_lanes_and_storage_v2.md) + [`P1_f14`](../implementation_plan/phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md) | `C10`, `C11`, `C12`, `C01`, `C13`, `C22`, `C23`, `UI v1`, `m0007..m0010, m0021..m0024`)
- **Entry Gate:** Phase 0 exit + `HG-01..HG-03`.
- **Parallel Tracks:**
  - *Track 1A:* [C10](../spec/components/C10_bitemporal_market_rules_ledger.md) (`m0007`, `m0024`) bi-temporal `EXCLUDE USING gist` tables, **5-year historical rules corpus (`2021–2026+`, `< 25 MB`)** incl. Budget 2026 Apr 1, 2026 FUT `0.05%`/OPT `0.15%`, Sep 1, 2025 Tue/Thu expiry, Nov 20, 2024 `₹15L–₹20L` lots (`ADR-C10-04`), US-DST MCX calendar, `< 100 ns` `Arc<RulesSnapshot>`.
  - *Track 1B:* [C11](../spec/components/C11_resumable_job_workflow_engine.md) & [C12](../spec/components/C12_notification_alerting_engine.md) (`m0010`) fenced `lease_token` checkpoints, Pre-Market DAG (`08:45 IST` risk derivation), 3 lanes, P0 direct-fire, `RedactedText` scrubber, Telegram/PWA failover.
  - *Track 1C:* [C01](../spec/components/C01_broker_gateway_market_data.md) (`m0008`, `m0023`) OpenBao KV v2 TOTP/OAuth, `tf-black76` + SVI, Dhan + Zerodha adapters in `crates/tf-brokers`, **4-lane segregated streaming (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`, `ADR-C01-05`)**, WS proxy.
  - *Track 1D:* [C13](../spec/components/C13_medallion_data_pipeline.md) (`m0009`, `m0023`, `m0024`) **Honest Top-20 Intraday Storage (`ADR-C13-07`)**: `DeltaTickDedup`, `FLAG_SUBTICK_EXACT = 0x0020`, `>90d` outer-wing `ATM ± 6` aging, cold `>180d` `ZSTD(19)` delta packing, **`~15 GB/yr` live capture (`~42–60 MB/trading day`) / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)**, `< 25 MB` 5-yr rules, `< 120 MB/yr` PG metadata, `0 GB` permanent Gold features, `0` synth L5 on disk, Bronze (`112 KiB`/broker `zstd` dicts), DataFusion, `DQ-01..07`, **18 automated external updaters** ([P06](../spec/pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md)), `StorageRemoteProfile` `rclone crypt` + `UI v1`.
  - *Track 1E:* [C22](../spec/components/C22_autonomous_instrument_screener.md) (`m0021`, **`tf-p1-f10`**, **`tf-p1-f11`** — [Plan](../implementation_plan/phase1/P1_f10_c22_screener_and_fleet_storage.md)) pure-integer `crates/tf-screener` 3-tier dynamic universe (`12` Tier-A + `30` Tier-B + Tier-C 1m), `PENDING_DEMOTION` pin guard (`RACE-20`), **`host_runtime_profiles`** & fenced **`host_session_locks`** (`RACE-19`), `DAG_SCREENER_DAILY`; [C23](../spec/components/C23_data_analytics_and_readiness.md) (`m0022`, **`tf-p1-f12`** — [Plan](../implementation_plan/phase1/P1_f12_c23_data_analytics.md)) `#![forbid(unsafe_code)]` `crates/tf-analytics`, zero-copy Parquet footer scanner (`0` duplicated ticks), holiday-aware gaps, `ATM ± 10` & `Float16` saturation monitor, 4-stage fail-closed readiness gates, `02:45`/`08:40 IST` DAGs, `10` `/api/v1/analytics/*` endpoints, and **View 13 · Data Analytics** UI; [`P1_f13`: Segregated WS Lanes & Storage v2](../implementation_plan/phase1/P1_f13_segregated_ws_lanes_and_storage_v2.md); and **[`P1_f14`: 5-Yr Historical Rules & 18-Source Auto-Updater](../implementation_plan/phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md)**.
- **Quantifiable Exit Gates:**
  1. `5` consecutive full NSE/NFO/MCX sessions captured with `>= 99.5%` tick completeness and `0` unrecovered silent gaps.
  2. Pre-market DAG runs automatically at `08:30 IST`, derives per-broker risk plans at `08:45 IST`, skips holidays, and delivers `09:00 IST` C12 green-light card.
  3. `TickL5` decode `< 20 µs` p99 (`0` heap allocs via `dhat`); Honest Top-20 Intraday Storage holds **`~15 GB/yr` live (`~42–60 MB/trading day`) / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)**, `< 25 MB` 5-yr rules, `< 120 MB/yr` PG, `0 GB` permanent Gold features; DataFusion scans 1 full day of NIFTY option-chain L5 ticks in `< 500 ms`.
  4. Black-76 put-call parity holds within `1 tick` (`₹0.05`) across `10_000` random contracts; `0` secrets ever logged.
  5. C12 P0 failover delivers via backup channel in `< 5 s`; C11 crash drill resumes cleanly from 40% checkpoint with `0` duplicates.
  6. **C22 & Host Gate (`tf-p1-f10`/`tf-p1-f11`):** `DAG_SCREENER_DAILY` publishes `tf.screener.universe_updated` within `<= 45 GB` SSD cap; `PENDING_DEMOTION` blocks unsubscribing open risk; `host_session_locks` fence rejects conflicting host boot cleanly.

### Phase 2 — Deterministic Core, Pure MIS, Top-20 Allocator & 20-Drill Chaos Exam ([Plan](../implementation_plan/phase2/README.md) | `75` baseline + [`P2_f12`](../implementation_plan/phase2/P2_f12_execution_hardening_and_chaos_d15_d18.md) + [`P2_f13`](../implementation_plan/phase2/P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md) | `C03`, `C16`, `C02`, `C09`, `C18`, `C19`, `P2_f7`, `C20`, `UI v2`, `m0011..m0013, m0018/20/23/24`)
- **Parallel Tracks:**
  - *Track 2A:* [C03](../spec/components/C03_indian_rms_span_charges.md) & [C16](../spec/components/C16_user_constraints_policy_engine.md) (`m0012`, `m0024`) `LiveBrokerAccountState` gate (`ADR-C03-04`), **100% pure intraday `MIS`**, exact short margins (`+2%` expiry ELM, zero calendar-spread benefit, EQ `max(VaR+ELM,20%)`), **`08:45 IST` pre-market per-broker risk derivation** (`ADR-C03-05`), 16-scenario SPAN + `i128` charges + `< 5 µs` `Strictest-Wins` + **Top-20 ranked conviction ideas per broker allocated in decreasing conviction order** (`ADR-C16-05`, supersedes `ADR-C16-04`) + Anti-Tilt.
  - *Track 2B:* [C02](../spec/components/C02_oms_l5_simulator.md) (`m0011`, `m0023`) 11-state FSM (`Ambiguous`), 18-char `broker_tag`, Smart/Split/Options/Hedge-First Basket, SEBI STP virtual netting, L5 matching simulator, **zero CAS windows & unified Zerodha/Dhan/Fyers 3-strike/SEBI rate limits across backtest/ML/paper/live (`ADR-C02-06`)**, **`MPP` collared marketable limit orders, exchange-resident `Disaster SL-L`, Partial-Fill Chase Ladder, `OTR 35:1` hard brake, orphan-hedge unwind & realized-slippage circuit breaker (`ADR-C02-04`, `ADR-C02-05`)**.
  - *Track 2C:* [C09](../spec/components/C09_unified_deterministic_kernel.md) & [C19](../spec/components/C19_failsafe_kill_switch.md) (`m0013`) 10-stage pure `step()` + `TFWL` WAL + 4× `rtrb` 128B SPSC + `384 B` `/tf_kill_watchdog_v1` + standalone `bins/tf-watchdog`; [C18](../spec/components/C18_lifecycle_broker_approval_gates.md) (`m0018`) 283B Ed25519 certs.
  - *Track 2D:* **`P2_f7`** (`Fyers` MCX `BrokerId=3` via `prost 0.14.6` `fyers_tbt.proto`, live capital `LiveBrokerAccountState`, SEBI pre-trade compliance), [`P2_f12`: Execution Hardening & Chaos D15–D18](../implementation_plan/phase2/P2_f12_execution_hardening_and_chaos_d15_d18.md), **[`P2_f13`: Pre-Market Risk, Pure MIS, Short Margins, Top-20 & Rate Limits](../implementation_plan/phase2/P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md)**, [C20](../spec/components/C20_chaos_verification_harness.md) (`m0020`) **20-drill suite (`D01..D20`)**, and `UI v2` (Sticky Kill Bar, Action Center, zero manual custom trade controls, **`102` Paper screens, `16` pages, `93` semantic tokens, `20` shared components**).
- **Quantifiable Exit Gates:**
  1. **Bit-Exact Determinism Proof:** Replaying a 5M-event fixture across `Backtest`, `Paper`, and `WAL Replay` produces identical BLAKE3 `state_hash` and `0 paise` PnL delta.
  2. **Hot-Path Latency Proof:** Deterministic Cluster 2B dispatch `< 36.21 µs` p99 (`C19 < 10 ns`, `C16 < 5 µs`, `C03 < 20 µs`, `C18 < 200 ns`, `C09/C02 < 10 µs`); L5 simulator `>= 1.5M` ticks/sec single-core.
  3. **Statutory Cost & SPAN Accuracy:** C03 charges match real contract notes across all **3 segment-locked brokers (`Dhan`, `Zerodha`, `Fyers`)** within `±₹0.05` (incl. Budget 2026 Apr 1, 2026 FUT `0.05%` / OPT `0.15%`); local SPAN & short margins (`+2%` expiry ELM, zero calendar-spread benefit, EQ `max(VaR+ELM,20%)`) match broker margin within `±5%`.
  4. **20/20 Chaos Drills & `cargo-mutants` Gate Green (`make chaos`):** Every nightmare drill (`D01..D20`) in [C20](../spec/components/C20_chaos_verification_harness.md) passes in CI (`0` dup orders, `0` unhedged shorts, `0` blind market orders, `0` CAS fills, `tf-watchdog` cancels `< 5 s`, WAL recovers `< 3 s`, fail-closed reboot, `D13..D18`, and `D19..D20` pure-MIS / Top-20 / rate-limit drills), plus **`cargo-mutants`** mutation score passes on safety crates.
  5. **Live Sanity Proof:** One 1-lot manual micro-live trade executes through a signed C18 cert and reconciles to the real broker contract note to the exact paisa.

### Phase 3 — Research, Discovery, Ledger, Auto-Scaled Compute & Backtest Hardening ([Plan](../implementation_plan/phase3/README.md) | `54` baseline + [`P3_f9`](../implementation_plan/phase3/P3_f9_backtest_hardening_and_compute_autotuner.md) | `C15`, `C14`, `C04`, `C07`, `C08`, `UI v3`, `m0014..m0017, m0022`)
- **Parallel Tracks:**
  - *Track 3A:* [C15](../spec/components/C15_apple_silicon_compute_engine.md) (`m0017`, `tf-compute` + `tf-sys-apple`) `host_probe` (`ADR-C15-04`) + `candle-metal`/`objc2-metal` + `16 KiB` Unified Memory + `Accelerate` AMX + P/E-core QoS + CPU↔Metal parity + **[`P3_f9`: Backtest Hardening & Compute Auto-Tuner](../implementation_plan/phase3/P3_f9_backtest_hardening_and_compute_autotuner.md)**.
  - *Track 3B:* [C14](../spec/components/C14_permutation_search_registry.md) (`m0017`) 7-pass CBOR AST fingerprinting, O(1) dedup, auto-scaled **`2–16 GiB`** LRU memoization (`90d` losing-trial trace pruning), trigger-locked monotonic `global_n`.
  - *Track 3C:* [C04](../spec/components/C04_automated_strategy_discovery.md) (`m0014`) **single shared pure-Rust feature pipeline (`crates/tf-strategy/src/features.rs`)**, 7 causal feature families, typed `StrategyIr`, evolutionary + Ollama discovery, 6-stage anti-overfitting gauntlet.
  - *Track 3D:* [C07](../spec/components/C07_position_management.md) (`m0015`) pyramiding/rolling/hedging + [C08](../spec/components/C08_decision_ledger_post_exit_rl.md) (`m0016`) zero-paise waterfall, `+5m..Expiry` counterfactuals, `pgvector` HNSW, RL Parquet + `UI v3`.
- **Quantifiable Exit Gates:**
  1. `100%` of `crates/tf-strategy/src/features.rs` passes prefix-truncation causality test (`0` repainting); `C04` rediscovers planted edge while rejecting `1_000` random walks.
  2. C15 CPU↔Metal parity passes `<= 1e-5` relative error; batched Black-76 hits `>= 100M` prices/sec on Metal; `>= 5×` speedup via C14 memoization.
  3. C08 attribution waterfall sums to exact Net PnL (`0 paise` delta across `1_000` mixed trades); `pgvector` top-20 `< 50 ms`; `60 s` Postgres outage drops `0` executed trades.
  4. C07 House-Money tests prove worst-case net loss `<= 1.0R` after costs and averaging-down stays hard-blocked by default.

### Phase 4 — ML, Closed-Loop RL, DR-OPE, Autonomy, ITR Tax & Full Cockpit ([Plan](../implementation_plan/phase4/README.md) | `55` baseline + [`P4_f10`](../implementation_plan/phase4/P4_f10_closed_loop_rl_ope_and_tax_complete.md) + [`P4_f11`](../implementation_plan/phase4/P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md) | `C05`, `C06`, `C17`, `C21`, `UI v4`, `m0014..m0020, m0023, m0024`)
- **Parallel Tracks:**
  - *Track 4A:* [C05](../spec/components/C05_strategy_ml_runtime_management.md) (`m0014`, `m0023`) `forust-ml 0.8.1` `16B FlatTreeNode` (`crates/tf-ml`, `< 250 µs`), Meta-Labeling, Quantile MAE/MFE, `candle-core 0.11.1`/`candle-nn 0.11.1` Metal `CQL`/`IQL` + Contextual Bandits (`LinUCB`/`Thompson`), **DR-OPE 95% LCB & 5-regime anti-catastrophic-forgetting gate (`ADR-C05-04`)**, PSI/Brier auto-fallback.
  - *Track 4B:* [C06](../spec/components/C06_market_regime_engine.md) (`m0015`) forward-only Student-t HMM + BOCPD (`>= 0.85` shock bypass) + NIG Affinity Matrix + AMX correlation-capped (`0.65`) allocator.
  - *Track 4C:* [C17](../spec/components/C17_autonomous_alpha_loop.md) (`m0018`, `m0023`) 7-stage AutoFactory on C11 Lane 3, **3-loop autonomous improvement (`ADR-C17-04`)** (`Sim-to-Paper-to-Live` calibrator, weighted Paper+Live+Journal Offline RL, `JournalLearningBrief` priors), `08:40`/`08:45 IST` preemption, triple-wall live isolation, C18 dossier handoff.
  - *Track 4D:* [C21](../spec/components/C21_indian_itr_tax_accounting.md) (`m0019` + `m0020`) multi-broker FY ITR engine + [`P4_f10`: Closed-Loop RL, DR-OPE & Tax Complete](../implementation_plan/phase4/P4_f10_closed_loop_rl_ope_and_tax_complete.md) + **[`P4_f11`: UI Exhaustive 102-Screen Permutations & Zero Manual Trade](../implementation_plan/phase4/P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md)** + `UI v4` (`m0020`, complete plain-English cockpit with **`102` full-page scrollable Paper screens, `16` pages, `93` semantic tokens, `20` shared components, `102`-page PDF design book, zero manual custom trade controls** + 60 fps burst test).
- **Quantifiable Exit Gates:**
  1. C05 train/serve feature parity `100%` on `10_000` ticks (shared `crates/tf-strategy/src/features.rs`); hard clamps verified; DR-OPE 95% LCB & 5-regime anti-catastrophic-forgetting gate verified; PSI/Brier drift auto-falls back to base C04 with P1 alert; OOS ablation proves `>= +0.10` Sharpe lift net of costs.
  2. C06 passes prefix-truncation causality test; BOCPD catches synthetic flash crash within seconds; regime-switching portfolio beats static equal-weight OOS net of turnover.
  3. C17 completes full 7-stage dry run overnight, preempts before `08:45 IST`, emits valid C18 Promotion Dossier, makes `0` live order/cert calls, and outputs `0` winners honestly on pure noise.
  4. C21 passes Drill 12 (`LIVE` & `!is_virtual_netting`), matches real FY broker tax P&L / contract notes within `±₹1.00`, and exports valid signed 8-file CA pack in `< 2 s`.
  5. UI sustains `60 fps` under `500`-symbol conflated bursts, `0` OpenAPI drift (`make contracts`), `make ui-check` & `make visual-qa` pass (`PRE-UI-07` zero jargon per `ADR-UI-04`/`ADR-UI-05`), and Sticky Kill Bar remains active during child view crashes.

---

## 5. Mapping to `rust-app-scaffold v1.2.3` 18-Stage Agentic Lifecycle

TrueFill maps every phase and component onto `rust-app-scaffold v1.2.3`'s **18 sequential agentic stages** (`intake -> prd/rfc -> analyse -> spec -> research -> formulate -> architect -> structure -> prototype -> design -> refine -> build -> test -> verify -> benchmark -> integrate -> validate -> close`) managed through `codegraph query/explore/impact` and `cargo factory tx begin/pr/gc`, `snapshot`/`undo`, `env-sync`, `doctor`, and `verify --json`. See the complete stage-by-stage matrix in [implementation_plan/README.md](../implementation_plan/README.md).

## 6. Multi-Tier Verification Pyramid

| Tier | Scope | Frequency |
|---|---|---|
| **Tier 1 — Static, License & Arch Guards** | `cargo clippy -D warnings`, `cargo-deny` (100% free OSS), `make check-migrations`, `crates/arch-tests` (`ARCH-01..ARCH-14`). | Every commit / PR |
| **Tier 2 — Unit, Property & Causality** | `Price`/`Paise` `i128` math, Black-76 parity, 11-state FSM permutations, prefix-truncation causality, `Strictest-Wins`, FIFO/112A golden fixtures, 7-pass CBOR AST dedup. | Every PR (`cargo test`) |
| **Tier 3 — Golden Determinism & Parity** | Replay fixed Parquet WAL fixtures across Backtest/Paper/Replay (`state_hash`) + C15 CPU↔Metal parity (`<= 1e-5`) + `dhat` 0-alloc check. | Every PR touching core/compute |
| **Tier 4 — Real-Infra Integration** | Live Postgres 17 + `pgvector` + `pg_duckdb`, Valkey 8.1, NATS 2.15 JetStream, OpenBao 2.7.4, NVMe Parquet/DataFusion, 3 segment-locked mock broker fixtures. | Merge / Nightly |
| **Tier 5 — 20 Chaos Drills ([C20](../spec/components/C20_chaos_verification_harness.md)) & `cargo-mutants`** | All 20 Indian-market nightmare drills (`D01..D20`: `kill -9`, `SIGSTOP`, HTTP 500 flatten, flash crash, DB pause, tampered cert, partial auth DAG, FIFO/paper guard, `D13..D18` host-lock/prune/WS/SL-L/OTR/slippage drills, and `D19..D20` pure-MIS/Top-20/rate-limit/CAS-exclusion drills) plus `cargo-mutants` mutation gate on safety crates. | Phase 2 exit + every release (`make release-gate`) |
| **Tier 6 — Shadow Live Incubation ([C18](../spec/components/C18_lifecycle_broker_approval_gates.md))** | Mandatory `>= 10` live trading days & `>= 30` zero-capital paper trades proving live slippage/win-rate parity before any human Gate 1 approval. | Every strategy / model promotion |

---

## 7. Cross-Cutting Traversal

- **Previous:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Home:** [README.md](../README.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../adr/ADR_RFC_INDEX.md)
- **Related Pillars:** [Mission PRD](../spec/pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Scaffold Guide](../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem](../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../spec/pillars/libraries/README.md) | [Solo Runbook](../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database Design](../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Coding & DoD](../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Races & Continuity](../spec/pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
