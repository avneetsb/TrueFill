# TrueFill — Master Specification, ADR, RFC, PRD & Engineering Wiki

> **Starting Page (Root Entry Point)** | This is the single top-level entry point for the TrueFill documentation & implementation-plan suite (**106 interlinked documents**: `5` master hub/reference docs + `4` `context/` scaffold-harmonized docs + `11` cross-cutting engineering pillars + `5` live-verified public packages & libraries deep-dives + `24` component specifications `C01..C23 + UI` + `17` recursive deep sub-specifications + `1` bundled Paper UI Design Book + `39` recursive Beads implementation-plan docs | **`370` Beads (`298` atomic `< 5 min` tasks, `52` features, `6` epics, `6` spikes, `8` human gates)** | **93 ADRs** | **58 RFCs** | **120 PostgreSQL 17 tables across `18` migrations (`m0007..m0024`, `+8` in `m0024`)** | **22 `crates/tf-*` (`20` safe + `2` unsafe)** | **26 formal race-condition proofs (`RACE-01..RACE-26`)** | **14 `ARCH-*` rules** | **20 Chaos Drills (`D01..D20`)** | **18 external automated updaters** | **330+ Indian-market edge cases**). Every document in this wiki is reachable directly or indirectly from this page. Zero dormant documents exist.

> [!IMPORTANT]
> **North Star Mission:** TrueFill is an **autonomous algorithmic trading, research, risk, and Indian tax platform maintained by a single user whose sole mission is to become consistently profitable** — strictly net of real L5 depth slippage, broker RTT latency, SEBI 50:50 & peak-margin rules, Indian statutory charges, and ITR taxes — while holding active weekday operator time to **`<= 15 min/day`** and weekly governance review to **`<= 60 min/week`**.
>
> **Status: Final 4-Pass Recursive Refinement & Atomic Beads Implementation Plan Complete (Pre-Implementation Review).** Zero Rust/UI application code, `rust-app-scaffold` bootstrap, or live `.beads` database has been initialized yet. Code execution starts only after your explicit sign-off.

| Master Navigation | Purpose | Link |
|---|---|---|
| **System Architecture & Registries** | End-to-end topology, `< 36.21 µs` budget, 4-lane WS, `MPP`/`Disaster SL-L`/`OTR 35:1`, Top-20 MIS allocator, 3-loop RL & DR-OPE, `~15 GB/yr` live / `~29 GB` 5-yr storage, 22 `crates/tf-*` map | [ARCHITECTURE.md](ARCHITECTURE.md) |
| **Development Lifecycle & Exit Gates** | 18-stage Agentic Lifecycle, Phase 0–4 dependency DAG, 7-stage component model, exit gates, `cargo-mutants` gate, 6-tier test pyramid | [DEVELOPMENT_LIFECYCLE.md](lifecycle/DEVELOPMENT_LIFECYCLE.md) |
| **Recursive Beads Implementation Plan** | Root epic `tf-root`, Phases 0–4 (`370` Beads, `298` `< 5 min` leaves, `52` features, `6` spikes, `8` human gates), `BEAD_TEMPLATE.md` | [implementation_plan/README.md](implementation_plan/README.md) |
| **Machine-Synced Bead Dependency Ledger** | Acyclic DAG table (Kahn-verified), `C01–C23`/`m0007–m0024`/Drill `D01..D20`/Gate traceability, `bd` seeding spec | [BEAD_DEPENDENCY_LEDGER.md](implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Bundled Paper UI Design Book** | Plain-English, visual-first **102 full-page scrollable screens (`16` pages)**, `93` semantic tokens, `20` shared components, `102`-page PDF design book, zero manual custom trade controls (`ADR-UI-04..06`) | [design/paper/README.md](design/paper/README.md) |
| **Public Packages & Libraries Deep-Dives** | Live Dec 2026 crates.io/npm pins (`forust-ml 0.8.1`, `candle 0.11.1`, `datafusion 56`, `arrow 60`, `ed25519-dalek 3.0`, `jiff 1.1.1`) + 21 `app-*` exports | [spec/pillars/libraries/README.md](spec/pillars/libraries/README.md) |
| **Day-2 Solo-Ops Runbook & DR Guide** | `<= 15 min/day` checklist, manual OAuth, OpenBao rotation, Envoy `:3128`, kill drills, `make restore-drill`, FY ITR lock | [SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md](spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) |
| **Simplified English Glossary** | Plain-English definitions incl. `CAS`, `Contiguous Safe Window`, `IntradayMisOrder`, `Conviction Rank (Top-20)`, `Pre-Market Risk Plan (08:45 IST)`, `Budget 2026 STT`, `True-to-Label`, `Hedge-Leg-First`, `PCA` | [GLOSSARY.md](GLOSSARY.md) |
| **Master ADR & RFC Index** | Verified registry of all **93 ADRs** and **58 RFCs** with direct links into owning component specs | [ADR_RFC_INDEX.md](adr/ADR_RFC_INDEX.md) |

---

## 1. Visual Wiki Map (106 Interlinked Documents)

```mermaid
flowchart TB
  ROOT["README.md\n(Root Entry — 106 Interlinked Docs)"] --> HUB["Master Companions\nARCHITECTURE | LIFECYCLE\nGLOSSARY | ADR_RFC_INDEX"]
  ROOT --> CTX["4 Context Docs (Scaffold Harmonized)\n(context/*.md)"]
  ROOT --> PILLARS["11 Engineering Pillars + 5 Lib Deep-Dives\n(spec/pillars/*.md + spec/pillars/libraries/*.md)"]
  ROOT --> COMPS["24 Component Specs\n(spec/components/C01..C23 + UI)"]
  ROOT --> PAPER["Bundled Paper UI Design Book\n(102 Screens, 16 Pages, 93 Tokens, 20 Shared)"]
  COMPS --> SUBS["17 Recursive Deep Sub-Specs\n(spec/subspecs/*.md)"]
  ROOT --> IMPL["39 Recursive Beads Plan Docs\n(implementation_plan/ — 370 Beads)"]

  PILLARS --> P1["Mission, Naming, Scaffold v1.2.3\n& Rust Ecosystem Feasibility"]
  PILLARS --> P2["120-Table DB Schema, 18 Updaters\n& OpenAPI / WS / CLI Contracts"]
  PILLARS --> P3["Coding, Perf, 26 Race Proofs,\nLIB_01..04 & Solo-Ops Runbook"]

  COMPS --> C2A["Cluster 2A: C01 | C10 | C13 | C11 | C22 | C23"]
  COMPS --> C2B["Cluster 2B: C09 | C02 | C03 | C16 | C18 | C19"]
  COMPS --> C2C["Cluster 2C: C04 | C05 | C06 | C07"]
  COMPS --> C2D["Cluster 2D: C08 | C14 | C15 | C17"]
  COMPS --> C2E["Cluster 2E: C12 | C20 | C21 | UI"]

  IMPL --> PHASES["Phases 0-4 (tf-p0..tf-p4)\n6 Spikes | 20 Drills | 8 Human Gates\n+ BEAD_DEPENDENCY_LEDGER.md"]

  classDef hub fill:#dbeafe,stroke:#1d4ed8,stroke-width:2px,color:#1e3a8a
  classDef pil fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef cmp fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef sub fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef grp fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef plan fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class ROOT,HUB,CTX hub
  class PILLARS,P1,P2,P3 pil
  class COMPS,C2B,PAPER cmp
  class SUBS,C2C,C2D sub
  class C2A,C2E grp
  class IMPL,PHASES plan
```

---

## Documentation Layout

The `docs/` tree mirrors the `rust-app-scaffold` documentation layout: top-level guides live directly in `docs/*.md`, and every other document class has its own folder.

```mermaid
flowchart TB
  DOCS["docs/ (top-level guides: ARCHITECTURE, GLOSSARY, API, TESTING, ...)"] --> SPEC["spec/ (specifications)"]
  SPEC --> SCOMP["spec/components/ (C01..C27 + UI component specs)"]
  SPEC --> SSUB["spec/subspecs/ (recursive sub-specs + CP_01..CP_04)"]
  SPEC --> SPIL["spec/pillars/ (11 pillars + libraries/)"]
  DOCS --> ADR["adr/ (ADR-0001..0120 + ADR_RFC_INDEX registry)"]
  DOCS --> RFC["rfc/ (RFC-0001..0065)"]
  DOCS --> LIFE["lifecycle/ (AGENTIC + DEVELOPMENT lifecycle)"]
  DOCS --> CTX["context/ (project context, decision + pitfalls ledgers)"]
  DOCS --> FAC["factory/ + exemplars/ + runbooks/ + templates/"]
  DOCS --> WIKI["wiki/ (synced to GitHub Wiki)"]
  DOCS --> PLAN["implementation_plan/ + design/ + openapi/"]
  SCOMP -. "ADR/RFC bodies extracted to" .-> ADR
  SCOMP -. "RFC bodies extracted to" .-> RFC
```

| Folder | Contents |
|---|---|
| [spec/](spec/README.md) | Component specs (`spec/components/`), recursive sub-specs (`spec/subspecs/`), cross-cutting pillars + library deep-dives (`spec/pillars/`) |
| [adr/](adr/README.md) | Scaffold ADRs `0001`–`0006`, TrueFill domain ADRs `0007`–`0120`, and the unified [ADR & RFC Registry](adr/ADR_RFC_INDEX.md) |
| [rfc/](rfc/README.md) | Scaffold RFC `0001` and TrueFill domain RFCs `0002`–`0065` |
| [lifecycle/](lifecycle/AGENTIC_LIFECYCLE.md) | [Agentic Lifecycle](lifecycle/AGENTIC_LIFECYCLE.md) and [Development Lifecycle & Exit Gates](lifecycle/DEVELOPMENT_LIFECYCLE.md) |
| [context/](context/PROJECT_CONTEXT.md) | Living project context, decision ledger, pitfalls ledger |
| [factory/](factory/SOFTWARE_FACTORY.md) · [exemplars/](exemplars/background-job.md) · [runbooks/](runbooks/README.md) · [templates/](templates/GENERAL_TEMPLATE.md) | Software factory, code exemplars, infrastructure runbooks, document templates |
| [wiki/](wiki/README.md) | GitHub Wiki source pages |
| [implementation_plan/](implementation_plan/README.md) · [design/](design/paper/README.md) · openapi/ | Beads implementation plan, Paper UI design book, published OpenAPI documents |

## 1.0 `rust-app-scaffold` Documentation Harmonization Table (`context/`)

TrueFill mirrors `rust-app-scaffold v1.2.3`'s durable context and style conventions verbatim so automated agents and solo operators share one canonical contract across scaffold and domain layers:

| TrueFill Document | Maps Directly To `rust-app-scaffold` | Authoritative Purpose |
|---|---|---|
| [context/PROJECT_CONTEXT.md](context/PROJECT_CONTEXT.md) | `../rust-app-scaffold/docs/context/PROJECT_CONTEXT.md` | North-star mission, locked TrueFill topology, regulatory baseline (2021–2026+ rules), `106`-doc / `120`-table / `370`-Bead scope, and active constraints. |
| [context/DECISION_LEDGER.md](context/DECISION_LEDGER.md) | `../rust-app-scaffold/docs/context/DECISION_LEDGER.md` | Chronological ledger of accepted decisions (`ADR-*`), superseded entries (incl. `ADR-C16-04` -> `ADR-C16-05`), and rationale. |
| [context/PITFALLS_LEDGER.md](context/PITFALLS_LEDGER.md) | `../rust-app-scaffold/docs/context/PITFALLS_LEDGER.md` | Verified Indian-market, regulatory, storage, concurrency, rate-limit, and Rust/Apple Silicon pitfalls and their enforced guards (`RACE-01..26`, `ARCH-01..14`, `D01..D20`). |
| [context/STYLE_GUIDE.md](STYLE_GUIDE.md) | `../rust-app-scaffold/docs/STYLE_GUIDE.md` | Formatting, plain-English UI copy (`ADR-UI-04..06`, zero manual custom trade UI), Mermaid hygiene, ADR/RFC authoring, and zero-placeholder doc standards. |

---

## 1.0.1 Locked Regulatory, Intraday & Risk Baseline (`2021–2026+`)

- **5-Year Historical Rules Corpus (`2021–2026+`, `< 25 MB`):** Exact bi-temporal lot-size, expiry-day, STT, and eligibility history — including **Budget 2026 (`Apr 1, 2026`: FUT STT `0.05%`, OPT STT `0.15%`)**, **Sep 1, 2025 Tue/Thu expiry schedule**, and **Nov 20, 2024 `₹15L–₹20L` contract-value lot sizing** — ingested by **18 external automated updaters** ([SUB-C10-HIST](spec/subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md), `ADR-C10-04`).
- **Zero CAS Windows & Strict Contiguous Intraday Sessions:** Closing/Call Auction Session (`CAS`) windows are strictly excluded from signal generation, fills, and backtests; only contiguous safe intraday sessions execute (`ADR-C02-06`).
- **100% Pure Intraday `MIS` Mandate & Exact Short Margins:** Zero overnight/NRML carry; exact short margin enforcement incl. **`+2%` expiry ELM**, **zero calendar-spread margin benefit on expiry day**, and **EQ `max(VaR + ELM, 20%)`** (`ADR-C03-05`, [SUB-C03-C16-PREMKT](spec/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md)).
- **`08:45 IST` Pre-Market Per-Broker Risk Derivation:** Deterministic per-broker intraday risk plan derived from authoritative live funds/collateral, statutory margin rules, and active drawdown limits before market open (`ADR-C03-05`).
- **Top-20 Ranked Conviction Allocator (Supersedes `ADR-C16-04`):** Ranks up to **20 conviction ideas per broker** and allocates available capital strictly in **decreasing conviction order** (`ADR-C16-05`).
- **Unified Rate-Limit Governor:** Enforces Zerodha/Dhan/Fyers **3-strike / SEBI rate limits** uniformly across backtest, ML simulation, paper, and live execution (`ADR-C02-06`).

---

## 1.1 Visual Operator Cockpit Preview

Rendered from the bundled [Paper UI Design Book](design/paper/README.md) (`102` full-page scrollable screens across `16` pages, `93` semantic tokens, `20` shared components, `102`-page PDF design book, zero manual custom trade controls, plain-English `ADR-UI-04..06`):

| Operator View | Live Screenshot Preview |
|---|---|
| **01 · Home (Live Money Cockpit)** | ![Home Full Page Live Money](design/paper/screens/02/02-1-home-full-page-live-money.png) |
| **02 · Option Chain (NIFTY Live)** | ![Option Chain NIFTY Live](design/paper/screens/03/03-1-option-chain-full-page-nifty-live.png) |
| **07 · Trade Journal (Periods, Timing & RL)** | ![Trade Journal Periods Grouping Timing RL](design/paper/screens/08/08-1-trade-journal-full-page-monthly.png) |
| **13 · Data Analytics & 4-Stage Readiness** | ![Data Analytics Coverage Gaps Readiness](design/paper/screens/13/13-1-data-analytics-full-page-coverage-gaps-and-4-stage-readiness.png) |
| **14 · Emergency Stop & Resume Checklist** | ![Emergency Stop Resume Checklist](design/paper/screens/18/18-1-emergency-stop-and-resume-checklist.png) |

---

## 2. Eleven Cross-Cutting Engineering Pillar Documents & Five Library Deep-Dives (`spec/pillars/`)

These 11 reference documents + 5 live-verified package integration guides (`spec/pillars/libraries/`) define TrueFill's mission, naming, `rust-app-scaffold v1.2.3` (`6a22eaa`) integration, pure-Rust ecosystem feasibility, database schemas, async external updaters, APIs, coding practices, performance/integrity proofs, concurrency race proofs, and Day-2 solo operations once cleanly — referenced by all 24 component specifications:

| # | Pillar Document | What It Specifies (Zero Assumptions, Zero Omissions) |
|---|---|---|
| **P01** | [PRD: Solo Profitability Mission](spec/pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | Solo-maintainer mission, `<= 15 min/day` weekday / `<= 60 min/week` governance budgets, `< 0.1%` Risk-of-Ruin, `>= 1.2` post-cost Sharpe, `<= 25%` fee+slippage drag, worked `₹25L` Indian BP vs CG unit economics, zero-bloat 24-component justification, daily/weekly/FY solo journeys. |
| **P02** | [Naming & Topology Registry](spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | Authoritative naming for all 24 components (`C01..C23` + `UI`), `22` `crates/tf-*` crates (`20` `#![forbid(unsafe_code)]` incl. `tf-screener` & `tf-analytics` + `2` audited unsafe leaves `tf-sys-apple` & `tf-shm`), `9` prod binaries + `1` chaos runner, `15` `truefill-*` Docker containers + auto-generated `infra/.env.host-auto`, `5` `com.truefill.*` macOS `launchd` daemons, zero-collision port map, networks & volumes. |
| **P03** | [Scaffold v1.2.3 Integration Guide](spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | Exact integration path into inspected `rust-app-scaffold v1.2.3` (`Rust 1.100.1 / Edition 2024`, `init-project.sh`, `remove-demo.sh`, `FACTORY_ANCHOR`s, `unsafe_code = "forbid"` 2-crate quarantine, `m0007..m0024`, `compose.native.yaml` + `infra/.env.host-auto` via `tf-cli host detect`, Envoy 1.40 static-IP allowlist, Caddy routes, 23 scaffold crate reuse boundaries). |
| **P04** | [Rust Ecosystem & Technical Feasibility](spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | `deny.toml`-audited pure-Rust crate matrix (`forust-ml 0.8.1`, `candle-core 0.11.1`/`candle-nn 0.11.1`, `objc2-metal 0.3.2`, `ndarray 0.17`, `arrow 60.1.0`/`parquet 60.3.0`/`datafusion 56.0.0`, `zstd 0.13`, `rtrb 0.3.1`, `prost 0.14.6` pregenerated for Fyers `fyers_tbt.proto` only, `sysinfo 0.33`, `quick-xml 0.37`, `ciborium 0.2.2`, `ed25519-dalek 3.0.0`, `totp-rs 6.0.0`, `jiff 1.1.1`, `Accelerate`/`faer 0.21.6`, banning `burn-tch`/`burn-flex`/`ort`), quantitative feasibility proofs for the 6 hardest risks & Phase 0 spikes. |
| **P05** | [Database & Schema Design](spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) | Complete 18-migration SeaORM 2.0 map (`m0007_tf_extensions_and_bitemporal_rules.rs` through `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs`, `+8` new tables in `m0024`) covering all **120 unique tables**, 3 Mermaid `erDiagram`s, `btree_gist`/HNSW/`BRIN` indexes, monthly partitions, 4 SQL RBAC roles, `pg_duckdb`, Valkey `2 GiB`/`512 MiB` split, Honest Top-20 Intraday storage sizing (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap / `<= 45 GB` cap, `< 25 MB` 5-yr rules corpus, `< 120 MB/yr` PG metadata, `0 GB` permanent Gold features). |
| **P06** | [Async Eventing, Jobs & External Updaters](spec/pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | All 7 NATS JetStream streams (`tf.screener.*`, `tf.host.*`), slow-consumer conflation, ACL isolation, C11 recurring/event DAGs (incl. `DAG_SCREENER_DAILY`, `02:45 IST` & `08:40 IST` C23 analytics DAGs, `08:45 IST` pre-market per-broker risk derivation), and the **18-source Automated External Data Updater Catalog** (2021–2026+ rules/circulars, NSE/BSE UDiFF Bhavcopy, MCX, NCL SPAN `.spn` + 3-broker basket-margin calibration, MWPL ban, freeze/lot, corp actions, holidays/US-DST, FII/DII, VIX, 3 broker masters/sessions, Budget 2026 tax/fee radar, Jan 31 2018 FMV). |
| **P07** | [API Design & Contracts](spec/pillars/API_DESIGN_AND_CONTRACTS.md) | Global Axum 0.8 + `utoipa 6.0` OpenAPI 3.1 standards, RFC 7807 errors, `X-Idempotency-Key`, `X-TOTP-Code`, complete endpoint catalog across all 23 components + UI (incl. `/api/v1/host/*`, `/api/v1/analytics/*`, `/api/v1/journal/*`, Top-20 / `08:45 IST` risk / rules contracts), `150 ms` Conflated WS Proxy (`/ws/v1/stream`), zero-rate-limit OOB kill (`/oob-kill/trip` -> `127.0.0.1:9199`), signed webhooks, and full `bins/tf-cli` spec (`host detect`, `analytics`, `portable export/import`). |
| **P08** | [Coding Practices & Repo Structure](spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | Full annotated monorepo directory tree (`21` `app-*`, `22` `tf-*`, `7` `services/*`, `3` `bins/*`, `ui/`), zero-panic/`unsafe`-quarantine rules, `i128` fixed-point rounding, `SecretString`/`RedactedText`, single shared pure-Rust feature pipeline in `crates/tf-strategy/src/features.rs`, all **14 `crates/arch-tests` (`ARCH-01..ARCH-14`)**, and the **8-Gate Universal Definition of Done (DoD)**. |
| **P09** | [Performance & Data Integrity Engineering](spec/pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | Full tick-to-order `< 36.21 µs` budget, expiry-day `250k ticks/s = 64 MB/s` burst sizing, **Honest Top-20 Intraday Storage (`ADR-C13-07`)** math (`~15 GB/yr` live capture at `~42–60 MB/trading day` / `~29 GB` 5-yr bootstrap / `<= 45 GB` ceiling on `256 GB` SSD, `< 25 MB` 5-yr rules corpus, `< 120 MB/yr` PG metadata, `0 GB` permanent Gold features; zero synth L5 on disk), auto-probed single-host RAM/VRAM (`host_probe`, `50%` cap, `256 MiB` tiling) & thermal budgets, and **7 Data Integrity & Financial Conservation Laws**. |
| **P10** | [Concurrency, Race Conditions & Continuity](spec/pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | Exhaustive catalog of **26 real-world race conditions (`RACE-01`–`RACE-26`)** with colorful Mermaid sequence proofs (incl. `host_session_locks`, `PENDING_DEMOTION`, segregated WS lanes, `Disaster SL-L`, `OTR`, RL gate, CAS/contiguous-window, and Top-20 allocator races), Acquire/Release SHM & SPSC memory ordering, 9-cell C19 boot quorum, Master Continuity Verification Matrix across 6 lifecycle transitions, and emergency SQL/CLI forensics. |
| **P11** | [Day-2 Solo-Ops Runbook & DR Guide](spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | Weekday `<= 15 min/day` checklist, Sunday `<= 60 min/week` governance, manual `< 30 s` OAuth recovery, OpenBao unseal/rotation, Envoy `:3128` verification, `tf-watchdog` fire drills, `make restore-drill`, offline portable machine switch (`tf-cli portable export/import`), `StorageRemoteProfile` zero-lock-in vault sync, `DEFAULT` partition drain SQL, and FY ITR lock & CA handoff. |
| **LIB** | [Public Packages & Libraries Suite](spec/pillars/libraries/README.md) | Master `Cargo.toml` / `ui/package.json` deltas + 4 deep-dives: [LIB_01 Lakehouse & Compute](spec/pillars/libraries/LIB_01_lakehouse_compute_and_apple_silicon.md) · [LIB_02 ML & Quant Math](spec/pillars/libraries/LIB_02_ml_statistics_and_quant_math.md) · [LIB_03 Wire, Security & Formats](spec/pillars/libraries/LIB_03_brokers_wire_security_and_formats.md) · [LIB_04 Scaffold v1.2.3 & UI](spec/pillars/libraries/LIB_04_scaffold_runtime_ui_and_ops.md). |

---

## 3. Canonical System Constants (Shared Verbatim Across All 106 Docs)

| Constant / Contract | Canonical Specification | Primary Owner |
|---|---|---|
| **Fixed-Point Price / Ledger** | `Price(i64)` at `1e-4` INR (`₹1.00 = 10_000`) \| `Paise(i64)` at `1e-2` INR (`₹1.00 = 100`), math in `i128` | [C01](spec/components/C01_broker_gateway_market_data.md), [C03](spec/components/C03_indian_rms_span_charges.md), [C21](spec/components/C21_indian_itr_tax_accounting.md) |
| **Canonical `InstrumentId`** | `{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD\|PERP}:{STRIKE_1E4\|0}:{EQ\|FUT\|CE\|PE}` -> BLAKE3 `InstrumentKey(u64)` | [C01](spec/components/C01_broker_gateway_market_data.md) |
| **Canonical `TickL5` Layout** | Exact `256` bytes, `#[repr(C, align(128))]` (2 Apple Silicon cache lines) | [C01](spec/components/C01_broker_gateway_market_data.md), [C15](spec/components/C15_apple_silicon_compute_engine.md) |
| **Honest Top-20 Intraday Storage (`ADR-C13-07`)** | Lossless `DeltaTickDedup` + Silver Parquet `ticks_l5_compact_v2` (`Float16` non-monetary analytics + `BYTE_STREAM_SPLIT` + `ZSTD(9)` hot / cold `>180d` `ZSTD(19)` delta packing + `>90d` outer-wing `ATM ± 6` aging + Tier-B `>180d` `CompactL1Summary` + **`FLAG_SUBTICK_EXACT = 0x0020`** + **`0 GB` permanent Gold features**); **`~15 GB/yr` live capture (`~42–60 MB/trading day`) / `~29 GB` 5-yr bootstrap (`<= 45 GB` ceiling on `256 GB` SSD)**, **`< 25 MB` 5-yr rules corpus**, **`< 120 MB/yr` PG metadata**, `0` materialized synth L5 on disk | [C13](spec/components/C13_medallion_data_pipeline.md), [SUB-C01-WS](spec/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md), [SUB-C22](spec/subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md) |
| **4-Lane Segregated Streaming (`ADR-C01-05`)** | Isolated broker WebSocket lanes: `EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL` with plan-tiered load distribution across Dhan 20-Depth & Fyers TBT sockets | [C01](spec/components/C01_broker_gateway_market_data.md), [SUB-C01-WS](spec/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md) |
| **Execution Hardening (`ADR-C02-04..06`)** | Zero CAS windows + strict contiguous intraday sessions + unified Zerodha/Dhan/Fyers 3-strike/SEBI rate-limit governor + mandatory collared marketable limit orders (`MPP`) + exchange-resident `Disaster SL-L` mirror + deterministic Partial-Fill Chase Ladder + SEBI **OTR hard brake (`35:1`)** + orphan-hedge unwind + realized-slippage circuit breaker | [C02](spec/components/C02_oms_l5_simulator.md), [SUB-EXEC-RL](spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) |
| **3-Loop Safe Closed-Loop RL (`ADR-C05-04`, `ADR-C17-04`)** | Weighted replay buffer (`LIVE=1.0`, `PAPER=0.65`, `JOURNAL_CF=0.40`, `>= 5%` skipped), pure-Rust `CQL`/`IQL` + `LinUCB`/Thompson bandits, DR-OPE 95% LCB + 5-regime anti-catastrophic-forgetting gate, weekly `JournalLearningBrief` priors | [C05](spec/components/C05_strategy_ml_runtime_management.md), [C17](spec/components/C17_autonomous_alpha_loop.md), [SUB-EXEC-RL](spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) |
| **Single Shared Feature Pipeline** | One pure-Rust zero-leakage feature pipeline in `crates/tf-strategy/src/features.rs` shared verbatim across discovery (`C04`), offline ML (`C05`), backtest (`C09`), paper, and live | [C04](spec/components/C04_automated_strategy_discovery.md), [C05](spec/components/C05_strategy_ml_runtime_management.md) |
| **Single-Host `host_probe` & Session Lock** | Unknown-host auto-detection (`crates/tf-compute::host_probe` / `tf-cli host detect`, `sysinfo 0.33`) writes `infra/.env.host-auto` + `host_runtime_profiles` (`Metal` vs `CpuSimdBackend`, continuous RAM/disk/memo scaling, `ADR-C15-04`); single-row fenced **`host_session_locks`** (`RACE-19`) | [C22](spec/components/C22_autonomous_instrument_screener.md), [C15](spec/components/C15_apple_silicon_compute_engine.md) |
| **Offline Portable Switch & `StorageRemoteProfile`** | Tier-0 **`usb_vault_crypt`** (`/Volumes/TrueFillVault`, `tf-cli portable export/import` — zero peer networking); optional Tier-1 `gdrive_ultra_crypt` (Google AI Ultra 20 TB, offboardable via `tf-cli archive migrate-off-gdrive`) | [C13](spec/components/C13_medallion_data_pipeline.md), [P11](spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) |
| **Provenance / Segment-Locked `BrokerId`** | `LIVE_REAL=1, HIST_REAL=2, BACKFILL_SYNTH=3, FULL_SYNTH=4` \| `BrokerId { Dhan=1 (F&O), Zerodha=2 (EQ), Fyers=3 (MCX), Sim=255 }` (`AngelOne` & `Upstox` pruned per `ADR-C01-04`) | [C01](spec/components/C01_broker_gateway_market_data.md) |
| **Pure MIS, Short Margins & Top-20 Allocator** | **100% pure intraday `MIS`**, exact short margins (`+2%` expiry ELM, zero calendar-spread benefit, EQ `max(VaR+ELM,20%)`), **`08:45 IST` pre-market per-broker risk derivation** (`ADR-C03-05`), and **Top-20 ranked conviction ideas per broker allocated in decreasing conviction order** (`ADR-C16-05`, supersedes `ADR-C16-04`); authoritative **`LiveBrokerAccountState`** (`TTL <= 30 s`, stale fails closed with `BlockReason::StaleBrokerCapital`, `ADR-C03-04`) | [C03](spec/components/C03_indian_rms_span_charges.md), [C16](spec/components/C16_user_constraints_policy_engine.md), [SUB-C03-C16-PREMKT](spec/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) |
| **Plain-English UI Policy & Zero Manual Trade** | Zero internal spec codes/jargon inside rendered UI copy, **zero manual custom trade controls**, and exhaustive **102 full-page scrollable Paper screens (`16` pages), `93` semantic tokens, `20` shared components, `102`-page PDF design book** (`ADR-UI-04..06`, `PRE-UI-07` CI regex scan) | [UI](spec/components/UI_operator_command_center.md), [Paper Book](design/paper/README.md) |
| **Order ID & Broker Tag** | 22-char `client_order_id` (`TF-{m}-{d5}-{s2}-{q8}`) <-> 1:1 18-char alphanumeric `broker_tag` | [C02](spec/components/C02_oms_l5_simulator.md), [C01](spec/components/C01_broker_gateway_market_data.md) |
| **Order Intent Enum** | `OrderIntent::{Opening, ScaleIn, RiskReducing, EmergencyFlatten}` | [C09](spec/components/C09_unified_deterministic_kernel.md), [C16](spec/components/C16_user_constraints_policy_engine.md) |
| **Workspace Safety Policy** | `Rust 1.100.1 / Edition 2024`, `22` `crates/tf-*` (`20` `#![forbid(unsafe_code)]` + `2` audited unsafe leaves `tf-sys-apple` & `tf-shm`, `ARCH-02`); safe `rtrb 0.3.1` SPSC | [P03](spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [P08](spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) |
| **Pure-Rust ML Stack** | `forust-ml 0.8.1` (`MIT`) -> `16B FlatTreeNode` (`crates/tf-ml`) + `candle-core 0.11.1`/`candle-nn 0.11.1` + `objc2-metal 0.3.2` + `ndarray 0.17` + `Accelerate`/`faer 0.21.6` (`burn-tch`/`burn-flex`/`ort` banned) | [P04](spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md), [C05](spec/components/C05_strategy_ml_runtime_management.md) |
| **Promotion Certificate** | 283-byte canonical big-endian `TRUEFILL-CERT-V1` signed by OpenBao Ed25519 (`< 200 ns` C09 check) | [C18](spec/components/C18_lifecycle_broker_approval_gates.md) |
| **Kill Switch SHM Latch** | 384-byte (`3 × 128 B`, `#[repr(C, align(128))]`) POSIX SHM `/tf_kill_watchdog_v1` (`< 10 ns` `AtomicU64`) + `tf:kill:global:all` | [C19](spec/components/C19_failsafe_kill_switch.md) |
| **Deterministic Dispatch** | `< 36.21 µs` total Cluster 2B (`C19 <10ns` + `C09/C02 <10µs` + `C16 <5µs` + `C03 <20µs` + `C18 <200ns` + `C08 <1µs`) | [P09](spec/pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) |

---

## 4. Complete Component Directory (23 Components + UI) & 17 Recursive Sub-Specs

### Cluster 2A — Data, Time Truth, Lakehouse, Jobs, Dynamic Screener & Data Analytics
| ID | Component Spec | Recursive Sub-Spec | Migration(s) | Phase |
|---|---|---|---|---|
| **C01** | [Broker Gateway & Market Data](spec/components/C01_broker_gateway_market_data.md) | [Broker Wire Protocols & Black-76 Math](spec/subspecs/C01_broker_wire_protocols_and_black76_math.md) · [4-Lane Segregated WS & Storage v2](spec/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md) | `m0008`, `m0023` | Phase 1–2 |
| **C10** | [Bi-Temporal Market Rules Ledger](spec/components/C10_bitemporal_market_rules_ledger.md) | [Rules, Jobs, Alerts & Lakehouse Spec](spec/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) · [5-Yr Historical Rules (2021–2026+) & 18-Source Auto-Updater](spec/subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md) | `m0007`, `m0024` | Phase 1 |
| **C13** | [Medallion Data Pipeline](spec/components/C13_medallion_data_pipeline.md) | [Rules, Jobs, Alerts & Lakehouse Spec](spec/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) · [4-Lane Segregated WS & Storage v2](spec/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md) | `m0009`, `m0023`, `m0024` | Phase 1 |
| **C11** | [Resumable Job & Workflow Engine](spec/components/C11_resumable_job_workflow_engine.md) | [Rules, Jobs, Alerts & Lakehouse Spec](spec/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | `m0010` | Phase 1 |
| **C22** | [Autonomous Screener](spec/components/C22_autonomous_instrument_screener.md) | [Screener Scoring, Storage & Host Runtime](spec/subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md) | `m0021` | Phase 1 |
| **C23** | [Data Analytics & 4-Stage Readiness](spec/components/C23_data_analytics_and_readiness.md) (`ADR-C23-01..03`) | [Coverage, Gap & Readiness Gates Spec](spec/subspecs/C23_coverage_gap_and_readiness_gates_spec.md) | `m0022` | Phase 1 |

### Cluster 2B — Deterministic Core, Execution, RMS, Policy, Governance & Kill Switch
| ID | Component Spec | Recursive Sub-Spec | Migration(s) | Phase |
|---|---|---|---|---|
| **C09** | [Unified Deterministic Kernel](spec/components/C09_unified_deterministic_kernel.md) | [Kernel TFWL WAL Wire Format & Replay](spec/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) | `m0013` | Phase 2 |
| **C02** | [TrueFill OMS & L5 Simulator](spec/components/C02_oms_l5_simulator.md) | [OMS 11-State FSM, L5 Sim & STP Proofs](spec/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) · [Exec Hardening & Closed-Loop RL](spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) | `m0011`, `m0023` | Phase 2 |
| **C03** | [Enterprise Indian RMS & SPAN](spec/components/C03_indian_rms_span_charges.md) | [16-Scenario SPAN & Indian Charges Tables](spec/subspecs/C03_span_16_scenario_and_indian_charges_tables.md) · [Pre-Market Risk, Pure MIS, Short Margins & Top-20 Allocator](spec/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) | `m0012`, `m0024` | Phase 2 |
| **C16** | [User Constraints & Policy Engine](spec/components/C16_user_constraints_policy_engine.md) | [Pre-Market Risk, Pure MIS, Short Margins & Top-20 Allocator](spec/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) | `m0012`, `m0024` | Phase 2 |
| **C18** | [Lifecycle & Broker Approval Gates](spec/components/C18_lifecycle_broker_approval_gates.md) | [Governance Crypto & Flatten Protocol](spec/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) | `m0018` | Phase 2 & 4 |
| **C19** | [Fail-Safe Kill Switch](spec/components/C19_failsafe_kill_switch.md) | [Governance Crypto & Flatten Protocol](spec/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) | `m0013` | Phase 2 |

### Cluster 2C — Alpha Discovery, ML, Regime & Position Management
| ID | Component Spec | Recursive Sub-Spec | Migration(s) | Phase |
|---|---|---|---|---|
| **C04** | [Automated Strategy Discovery](spec/components/C04_automated_strategy_discovery.md) | [Causal Features, Strategy IR & Gauntlet Math](spec/subspecs/C04_causal_features_ir_and_gauntlet_math.md) | `m0014` | Phase 3 |
| **C05** | [Strategy-Conditioned ML](spec/components/C05_strategy_ml_runtime_management.md) | [ML, Regime & Position Math Spec](spec/subspecs/C05_C06_C07_ml_regime_position_math.md) · [Exec Hardening & Closed-Loop RL](spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) | `m0014`, `m0023` | Phase 4 |
| **C06** | [Market Regime Engine](spec/components/C06_market_regime_engine.md) | [ML, Regime & Position Math Spec](spec/subspecs/C05_C06_C07_ml_regime_position_math.md) | `m0015` | Phase 4 |
| **C07** | [Position Management Engine](spec/components/C07_position_management.md) | [ML, Regime & Position Math Spec](spec/subspecs/C05_C06_C07_ml_regime_position_math.md) | `m0015` | Phase 3 |

### Cluster 2D — Decision Ledger/RL, Registry, Apple Silicon & AutoFactory
| ID | Component Spec | Recursive Sub-Spec | Migration(s) | Phase |
|---|---|---|---|---|
| **C08** | [Decision Ledger & Complete Trade Journal](spec/components/C08_decision_ledger_post_exit_rl.md) (`ADR-C08-04`) | [Ledger, Registry & AutoFactory Spec](spec/subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) | `m0016`, `m0022` | Phase 3 |
| **C14** | [Permutation & Search Registry](spec/components/C14_permutation_search_registry.md) | [Ledger, Registry & AutoFactory Spec](spec/subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) | `m0017` | Phase 3 |
| **C15** | [Apple Silicon Compute Engine](spec/components/C15_apple_silicon_compute_engine.md) | [Apple Silicon & 20 Chaos Drills Spec](spec/subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) | `m0017` | Phase 3 |
| **C17** | [Autonomous Alpha Loop](spec/components/C17_autonomous_alpha_loop.md) | [Ledger, Registry & AutoFactory Spec](spec/subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) · [Exec Hardening & Closed-Loop RL](spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) | `m0018`, `m0023` | Phase 4 |

### Cluster 2E — Alerting, Chaos Verification, Indian ITR Tax & Operator Cockpit
| ID | Component Spec | Recursive Sub-Spec | Migration(s) | Phase |
|---|---|---|---|---|
| **C12** | [Notification & Alerting Engine](spec/components/C12_notification_alerting_engine.md) | [Rules, Jobs, Alerts & Lakehouse Spec](spec/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | `m0010` | Phase 1–2 |
| **C20** | [Chaos & Verification Harness](spec/components/C20_chaos_verification_harness.md) | [Apple Silicon & 20 Chaos Drills Spec](spec/subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) | `m0020` | Phase 2 |
| **C21** | [Indian ITR Tax & Accounting](spec/components/C21_indian_itr_tax_accounting.md) | [Indian ITR FIFO, Sec 112A & 8-File CA Pack](spec/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) | `m0019`, `m0020` | Phase 4 |
| **UI** | [Operator Command Center UI](spec/components/UI_operator_command_center.md) | [Bundled Paper UI Design Book](design/paper/README.md) · [P07](spec/pillars/API_DESIGN_AND_CONTRACTS.md) | `m0020` | Phases 1–4 |

---

## 5. Recursive Beads Implementation Plan (`implementation_plan/` — 39 Docs, 370 Beads)

Every epic, feature, technical spike, human gate, and atomic `< 5 min` implementation task follows `rust-app-scaffold/docs/templates/BEAD_TEMPLATE.md` verbatim (`0` cycles verified by Kahn topological sort; **`370` total = `298` atomic `< 5 min` tasks + `52` features + `6` epics + `6` spikes + `8` human gates**):

| Plan Document | Scope | Prior + New Feature Plans |
|---|---|---|
| [implementation_plan/README.md](implementation_plan/README.md) | Root epic `tf-root`, 18-stage lifecycle, `HG-01..HG-08`, `bd` seeding blueprint | `1` epic |
| [implementation_plan/phase0/README.md](implementation_plan/phase0/README.md) | Phase 0: Scaffold v1.2.3 bootstrap, `22` crates (`tf-p0-f2-t9` + `tf-p1-f12-t2`), `host_probe` / `infra/.env.host-auto`, `ARCH-01..14`, 6 spikes, `HG-01..03` | `38` baseline |
| [implementation_plan/phase1/README.md](implementation_plan/phase1/README.md) | Phase 1: `C10`, `C11`, `C12`, `C01` (Dhan+Zerodha), `C13` (**18 updaters**), [C22 & Host Storage (`P1_f10`)](implementation_plan/phase1/P1_f10_c22_screener_and_fleet_storage.md), [C23 Analytics & Readiness (`P1_f12`)](implementation_plan/phase1/P1_f12_c23_data_analytics.md), [4-Lane WS & Storage v2 (`P1_f13`)](implementation_plan/phase1/P1_f13_segregated_ws_lanes_and_storage_v2.md), **[5-Yr Historical Rules & Auto-Updater (`P1_f14`)](implementation_plan/phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md)**, `api-gateway`, `UI v1` + View 13 | `85` baseline + `P1_f13` + `P1_f14` |
| [implementation_plan/phase2/README.md](implementation_plan/phase2/README.md) | Phase 2: `C02`, `C03`, `C16`, `C09`, `C19`, `C18` core, `P2_f7` (Fyers MCX, live capital, SEBI checks), `C20` **20 Drills (`D01..D20`)**, [Execution Hardening & Chaos D15–D18 (`P2_f12`)](implementation_plan/phase2/P2_f12_execution_hardening_and_chaos_d15_d18.md), **[Pre-Market Risk, Pure MIS, Short Margins, Top-20 & Rate Limits (`P2_f13`)](implementation_plan/phase2/P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md)**, `UI v2`, `HG-04..05` | `75` baseline + `P2_f12` + `P2_f13` |
| [implementation_plan/phase3/README.md](implementation_plan/phase3/README.md) | Phase 3: `C15` auto-scaled Apple Silicon / CPU SIMD, `C14` Registry, `C04` Discovery, `C07` PosMgmt, `C08` Ledger & `m0022` Rollups/Timing/RL, [Backtest Hardening & Compute Auto-Tuner (`P3_f9`)](implementation_plan/phase3/P3_f9_backtest_hardening_and_compute_autotuner.md), `UI v3` | `54` baseline + `P3_f9` |
| [implementation_plan/phase4/README.md](implementation_plan/phase4/README.md) | Phase 4: `C05` ML, `C06` Regime, `C17` AutoFactory, `C18` Decay, `C21` Tax, [Closed-Loop RL, DR-OPE & Tax Complete (`P4_f10`)](implementation_plan/phase4/P4_f10_closed_loop_rl_ope_and_tax_complete.md), **[UI Exhaustive 102-Screen Permutations & Zero Manual Trade (`P4_f11`)](implementation_plan/phase4/P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md)**, `UI v4`, `HG-06..08` | `55` baseline + `P4_f10` + `P4_f11` |
| [BEAD_DEPENDENCY_LEDGER.md](implementation_plan/BEAD_DEPENDENCY_LEDGER.md) | Machine-generated flat DAG table & complete traceability matrix | **All `370`** |

---

## 6. Seven Non-Negotiable System Invariants

1. **One Engine Rule ([C09](spec/components/C09_unified_deterministic_kernel.md), [SUB-C09](spec/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)):** Backtest, training, optimization, paper, and live run the exact same pure-Rust `step()` kernel, guarded at compile time by `ARCH-01..ARCH-14` (`crates/arch-tests`).
2. **Point-in-Time Truth ([C10](spec/components/C10_bitemporal_market_rules_ledger.md), [C13](spec/components/C13_medallion_data_pipeline.md), [P09](spec/pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md)):** Bi-temporal `EXCLUDE USING gist` tables (`2021–2026+` rules corpus, `< 25 MB`) and `ASOF JOIN (available_at_ts <= event_ts)` make look-ahead leakage impossible.
3. **Strictest-Wins Risk ([C03](spec/components/C03_indian_rms_span_charges.md), [C16](spec/components/C16_user_constraints_policy_engine.md)):** 100% pure intraday `MIS`, exact short margins (`+2%` expiry ELM, zero calendar-spread benefit, EQ `max(VaR+ELM,20%)`), `08:45 IST` pre-market risk plan, and Top-20 decreasing-order allocation; ML ([C05](spec/components/C05_strategy_ml_runtime_management.md)), Regime ([C06](spec/components/C06_market_regime_engine.md)), and Position Management ([C07](spec/components/C07_position_management.md)) may only tighten risk; `RiskReducing` and `EmergencyFlatten` intents are never blocked by entry throttles.
4. **Zero-Bypass Human Sovereignty ([C18](spec/components/C18_lifecycle_broker_approval_gates.md), [C17](spec/components/C17_autonomous_alpha_loop.md), [SUB-C18/C19](spec/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)):** Every live opening order requires a valid 283-byte OpenBao Ed25519 Promotion Certificate; C17 is triple-walled by `ARCH-04`, PostgreSQL `tf_autofactory_role`, and NATS ACLs; UI enforces zero manual custom trade controls (`ADR-UI-06`).
5. **Fail-Closed Emergency Containment & Single-Host Session Lock ([C19](spec/components/C19_failsafe_kill_switch.md), [C20](spec/components/C20_chaos_verification_harness.md), [C22](spec/components/C22_autonomous_instrument_screener.md), [P10](spec/pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)):** TrueFill boots halted on ambiguous state, stale **`host_session_locks`** (`RACE-19`), or stale **`LiveBrokerAccountState`** (`> 30 s` -> `BlockReason::StaleBrokerCapital`), `tf-watchdog` cancels working orders in `< 5 s` on hang, `Disaster SL-L` rests exchange-side against disconnect risk, `PENDING_DEMOTION` blocks unsubscribing active risk (`RACE-20`), and all **20 Chaos Drills (`D01..D20`)** must pass before risking ₹1 of real capital.
6. **Honest Multiple-Testing ([C14](spec/components/C14_permutation_search_registry.md), [C04](spec/components/C04_automated_strategy_discovery.md), [SUB-C04](spec/subspecs/C04_causal_features_ir_and_gauntlet_math.md)):** Every unique trial increments PostgreSQL's trigger-locked monotonic `cumulative_unique_trials_n` inside DSR (`>= 0.95`); retired strategies carry a `180`-day anti-zombie block (`C22` lightweight edge probe stays isolated per `ADR-C22-03`).
7. **Live P-Core Priority, Pure Rust Safety, Zero Cloud Lock-In & Tax Purity ([C11](spec/components/C11_resumable_job_workflow_engine.md), [C15](spec/components/C15_apple_silicon_compute_engine.md), [C21](spec/components/C21_indian_itr_tax_accounting.md), [P03](spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md)):** Lane 3 research preempts by `08:45 IST`; `unsafe` is quarantined solely to `tf-sys-apple` and `tf-shm`; unknown-host **`host_probe`** (`tf-cli host detect`, `infra/.env.host-auto`, `ADR-C15-04`) + offline portable **`tf-cli portable export/import`** (`usb_vault_crypt`, optional `gdrive_ultra_crypt`) enforce zero hardware or cloud lock-in; tax tables enforce `CHECK (mode = 'LIVE')`, `CHECK (is_virtual_netting = FALSE)`, and `CHECK (broker_id IN (1,2,3))`.

---

## 7. Platform Operations, Runtime & Developer Guides

Operational, configuration, testing, observability, security, release, and contributor guides for TrueFill (alongside [ARCHITECTURE.md](ARCHITECTURE.md), [DEVELOPMENT_LIFECYCLE.md](lifecycle/DEVELOPMENT_LIFECYCLE.md), and [ADR_RFC_INDEX.md](adr/ADR_RFC_INDEX.md)):

### Core Guides
- [Installation](INSTALLATION.md)
- [User Guide](USER_GUIDE.md)
- [Usage](USAGE.md)
- [API Reference (OpenAPI 3.1)](API.md)
- [Configuration](CONFIGURATION.md)
- [Testing](TESTING.md)
- [Development](DEVELOPMENT.md)
- [Migration](MIGRATION.md)
- [Troubleshooting](TROUBLESHOOTING.md)
- [Observability, Tracing & Alerting](OBSERVABILITY.md)
- [Production Single-Owner Operations](PRODUCTION_OPS.md)
- [Solo Day-2 Operational Runbooks](runbooks/README.md)
- [Background Jobs & Scheduler](JOBS_AND_SCHEDULER.md)
- [Rust, UI, Docker & Secrets Standards](SECURITY_AND_SECRETS.md)
- [Engineering Guidelines & Pitfall Enforcement](ENGINEERING_GUIDELINES.md)
- [Software Factory Guide](factory/SOFTWARE_FACTORY.md)
- [Hexagonal Architecture](factory/HEXAGONAL_ARCHITECTURE.md)
- [Living Project Context](context/PROJECT_CONTEXT.md)
- [Historical Decision Ledger](context/DECISION_LEDGER.md)
- [Episodic Pitfalls Ledger](context/PITFALLS_LEDGER.md)

### Standards & Governance
- [Style Guide](STYLE_GUIDE.md)
- [Coding Standards](CODING_STANDARDS.md)
- [Glossary](GLOSSARY.md)
- [Extending](EXTENDING.md)
- [Adding New Features](ADDING_NEW_FEATURES.md)
- [Declarative Spec Compiler](SPEC_COMPILER.md)
- [Interactive Factory Studio](FACTORY_STUDIO.md)
- [Solo Power-User Toolkit](POWER_USER_TOOLKIT.md)
- [Small-Model Cognitive Engine](COGNITIVE_ENGINE.md)
- [Tools and Tech Stack](TOOLS_AND_TECH_STACK.md)
- [CI/CD Setup](CI_CD_SETUP.md)
- [Release Process](RELEASE_PROCESS.md)
- [Git Workflow](GIT_WORKFLOW.md)
- [Roadmap](ROADMAP.md)
- [References](REFERENCES.md)
- [Agentic Development Lifecycle](lifecycle/AGENTIC_LIFECYCLE.md)

### Decision & Design Records
- [ADRs](adr/README.md)
- [ADR & RFC Registry](adr/ADR_RFC_INDEX.md)
- [RFCs](rfc/README.md)
- [Specs](spec/README.md)
- [Wiki](wiki/README.md)

### Templates
- [PR Template](templates/PR_TEMPLATE.md) | [Issue Template](templates/ISSUE_TEMPLATE.md) | [Bead Template](templates/BEAD_TEMPLATE.md)
- [ADR Template](templates/ADR_TEMPLATE.md) | [RFC Template](templates/RFC_TEMPLATE.md) | [Wiki Template](templates/WIKI_TEMPLATE.md) | [Release Notes Template](templates/RELEASE_NOTES_TEMPLATE.md) | [General Template](templates/GENERAL_TEMPLATE.md)

### Root Project Documents
- [README](../README.md) | [CONTRIBUTING](../CONTRIBUTING.md) | [CHANGELOG](../CHANGELOG.md)
- [CODE_OF_CONDUCT](../CODE_OF_CONDUCT.md) | [SECURITY](../SECURITY.md) | [AUTHORS](../AUTHORS.md)
- [LICENSE](../LICENSE) | [CITATION.cff](../CITATION.cff)
