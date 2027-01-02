# TrueFill — Master System Architecture

[Home](README.md) | [Lifecycle](lifecycle/DEVELOPMENT_LIFECYCLE.md) | [Glossary](GLOSSARY.md) | [ADRs & RFCs](adr/ADR_RFC_INDEX.md) | [Mission PRD](spec/pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming Registry](spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Guide](spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Implementation Plan](implementation_plan/README.md) | [Bead Ledger](implementation_plan/BEAD_DEPENDENCY_LEDGER.md)

---

## 1. Architectural Vision (Solo-Maintainer Consistent Profitability)

TrueFill is a **libraries-first, hexagonal pure-Rust monorepo** integrated directly into **`rust-app-scaffold v1.2.3`** (`Rust 1.100.1 / Edition 2024`, global `unsafe_code = "forbid"`, zero `.unwrap()`/`panic!`, `deny.toml` 100% free OSS). Every architectural boundary serves one mission: **an autonomous system maintained by a single user (`<= 15 min/day` ops) whose sole goal is consistent net-of-cost-and-tax profitability in Indian markets** (see [PRD: Solo Profitability Mission](spec/pillars/PRD_SOLO_PROFITABILITY_MISSION.md)).

Four foundational architectural pillars bind all 23 components (`C01..C23`) + UI (`24` components total) across **106 interlinked docs** (incl. [context/PROJECT_CONTEXT.md](context/PROJECT_CONTEXT.md) & [Bundled Paper UI Design Book](design/paper/README.md): `102` full-page scrollable screens, `16` pages, `93` semantic tokens, `20` shared components, `102`-page PDF design book, zero manual custom trade controls), **93 ADRs**, **58 RFCs**, **26 race proofs (`RACE-01..RACE-26`)**, **14 `ARCH-*` rules**, **20 Chaos Drills (`D01..D20`)**, **18 external automated updaters**, **120 PostgreSQL 17 tables (`m0007..m0024`, `18` migrations, `+8` in `m0024`)**, and **370 Beads (`298` atomic `< 5 min` tasks, `52` features, `6` epics, `6` spikes, `8` human gates)**:
1. **Clean Data Truth, 5-Yr Historical Rules, 4-Lane Segregated Streaming, Dynamic Screening & Honest Top-20 Storage ([C01](spec/components/C01_broker_gateway_market_data.md), [C10](spec/components/C10_bitemporal_market_rules_ledger.md), [C13](spec/components/C13_medallion_data_pipeline.md), [C22](spec/components/C22_autonomous_instrument_screener.md), [C23](spec/components/C23_data_analytics_and_readiness.md), [P06](spec/pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md)):** **3 segment-locked live brokers** (`Dhan = 1` F&O, `Zerodha = 2` EQ, `Fyers = 3` MCX; `Sim = 255`; AngelOne & Upstox pruned per `ADR-C01-04`) running **4 segregated WebSocket lanes** (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`, `ADR-C01-05`) with plan-tiered load distribution across Dhan 20-Depth & Fyers TBT, bi-temporal `EXCLUDE USING gist` market/tax rules (**2021–2026+ corpus `< 25 MB`**, incl. Budget 2026 Apr 1, 2026 FUT `0.05%`/OPT `0.15%`, Sep 1, 2025 Tue/Thu expiry, Nov 20, 2024 `₹15L–₹20L` lots, `ADR-C10-04`), **18 automated external data updaters**, **Honest Top-20 Intraday Storage (`ADR-C13-07`)** (**`~15 GB/yr` live capture at `~42–60 MB/trading day` / `~29 GB` 5-yr bootstrap / `<= 45 GB` ceiling on `256 GB` SSD**, `< 25 MB` 5-yr rules corpus, `< 120 MB/yr` PG metadata, `0 GB` permanent Gold features, zero materialized synth L5 on disk), C23 zero-copy Parquet footer scanner & 4-stage fail-closed readiness gates (`m0022`), and offline portable `StorageRemoteProfile` (`usb_vault_crypt` + optional `gdrive_ultra_crypt`).
2. **One Pure Deterministic Kernel & Single Shared Feature Pipeline ([C09](spec/components/C09_unified_deterministic_kernel.md), [SUB-C09](spec/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)):** Backtest, Model Training, Optimization, Paper (Analyzer), and Live Trading run the exact same compiled 10-stage `step(&mut KernelState, KernelEvent)` state machine (`0 paise` drift), strict contiguous intraday sessions (zero `CAS` windows), unified Zerodha/Dhan/Fyers 3-strike/SEBI rate limits (`ADR-C02-06`), and the single shared pure-Rust feature pipeline in `crates/tf-strategy/src/features.rs`, enforced by `crates/arch-tests` (`ARCH-01..ARCH-14`).
3. **Single-Host Auto-Detected Native Compute + Containerized Infra ([C15](spec/components/C15_apple_silicon_compute_engine.md), [P03](spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [P04](spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)):** Stateful infra runs reproducibly inside `rust-app-scaffold` Docker Compose (`truefill-*` containers parameterized by **`infra/.env.host-auto`** written by **`tf-cli host detect`** / `crates/tf-compute::host_probe` using `sysinfo 0.33`, zero hardcoded machine profiles, zero multi-Mac LAN clustering) while latency-critical and compute-heavy Rust binaries run natively (`com.truefill.*` `launchd` daemons on Apple Silicon unlocking Metal GPU `candle-metal`/`objc2-metal 0.3.2`, `16 KiB` Unified Memory zero-copy, `Accelerate` AMX, and P-core/E-core QoS; **`CpuSimdBackend`** fallback on any Linux VM per `ADR-C15-04`) — with `unsafe` strictly quarantined to `crates/tf-sys-apple` and `crates/tf-shm` and safe `rtrb 0.3.1` SPSC rings.
4. **Execution Hardening, Pure Intraday `MIS`, Top-20 Allocator & Fail-Closed Safety ([C02](spec/components/C02_oms_l5_simulator.md), [C16](spec/components/C16_user_constraints_policy_engine.md), [C18](spec/components/C18_lifecycle_broker_approval_gates.md), [C19](spec/components/C19_failsafe_kill_switch.md), [C20](spec/components/C20_chaos_verification_harness.md), [P10](spec/pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)):** Autonomous discovery & 3-loop closed-loop RL ([C17](spec/components/C17_autonomous_alpha_loop.md), [C05](spec/components/C05_strategy_ml_runtime_management.md)) stop strictly at `PAPER_SHADOW`; live orders are **100% pure intraday `MIS`**, exclude `CAS` windows, obey exact short margins (`+2%` expiry ELM, zero calendar-spread benefit, EQ `max(VaR+ELM,20%)`), derive risk at `08:45 IST` per broker (`ADR-C03-05`), allocate **Top-20 ranked conviction ideas per broker in decreasing conviction order** (`ADR-C16-05`, superseding `ADR-C16-04`), use collared marketable limit orders (`MPP`), exchange-resident `Disaster SL-L`, deterministic Partial-Fill Chase Ladder, SEBI `OTR 35:1` hard brake, orphan-hedge unwind, realized-slippage circuit breaker (`ADR-C02-04..06`), authoritative **`LiveBrokerAccountState`** (`TTL <= 30 s`, `ADR-C03-04`), a 283-byte OpenBao Ed25519 certificate (`< 200 ns`), clear 384-byte POSIX SHM Kill Latch (`< 10 ns`), and valid single-row fenced **`host_session_locks`** (`RACE-19`), backed by standalone `tf-watchdog` and **20 mandatory Chaos Drills (`D01..D20`)**.

---

## 2. Full System Architecture Diagram

```mermaid
flowchart TB
  subgraph EXT["External World (Indian Markets & Operator)"]
    BR["3 Segment-Locked Brokers\nDhan=1 F&O | Zerodha=2 EQ | Fyers=3 MCX"]
    EX["18 External Data Sources (P06)\n2021-2026+ Rules | NSE/BSE UDiFF | MCX | NCL SPAN | MWPL | FII-DII"]
    EXTC["External Clients\nTradingView | Chartink | Python Notebooks"]
  end

  subgraph DATA["Cluster 2A: Data, Time Truth, Lakehouse, Jobs, Screener & Analytics"]
    C01["C01 Broker Gateway & Auth\n(OpenBao TOTP, 3-Broker Quorum, Black-76+SVI, WS Proxy, 15-30s Recon)"]
    C10["C10 Bi-Temporal Rules Ledger\n(EXCLUDE gist, Holidays, AMO, US-DST MCX, Fees, Tax Rules)"]
    C13["C13 Medallion Lakehouse\n(~15GB/yr Live, ~29GB 5yr, <=45GB Cap, 0 Gold)"]
    C11["C11 Resumable Job Engine\n(SKIP LOCKED, Fenced lease_token, DAGs, Lanes 1-3)"]
    C22["C22 Autonomous Screener\n(tf-screener, 12A+30B, PENDING_DEMOTION, host_session_locks)"]
    C23["C23 Data Analytics & Readiness\n(tf-analytics, m0022, 0 Dup Ticks, 4-Stage Fail-Closed Gates)"]
  end

  subgraph KERNEL["Cluster 2B+2C: C09 Unified Deterministic Event Kernel (Single Pure Rust Core)"]
    C19["1. C19 Kill Latch\n(<10ns AtomicU64 384B SHM)"]
    C04["4. C04 Strategy IR\n(7 Causal Families, BaseSignal)"]
    C06["5. C06 Regime Router\n(Student-t HMM + BOCPD + GEX)"]
    C05["6. C05 Strategy ML\n(forust-ml tf-ml <250us + Clamp)"]
    C07["7. C07 Position Mgmt\n(House-Money Pyramid, Rolls, Hedges)"]
    C16["8. C16 User Constraints\n(<5us Strictest-Wins, Top-20 Rank)"]
    C03["9. C03 RMS & SPAN\n(<20us, Pure MIS, 08:45 Risk, Short ELM)"]
    C18["10a. C18 Cert Check\n(<200ns 283B Ed25519)"]
    C02["10b. C02 OMS & L5 Sim\n(11-State FSM, STP, Hedge-First)"]
  end

  subgraph LEARN["Cluster 2D+2E: Learning, Autonomy, Compute, Alerts, Chaos & Tax"]
    C08["C08 Decision Ledger & RL\n(0-Paise Waterfall, +5m..Expiry, pgvector, RL Parquet)"]
    C14["C14 Permutation Registry\n(7-Pass CBOR AST, Global N Trigger, 180d Zombie)"]
    C15["C15 Apple Silicon Compute\n(Metal candle/objc2, 16KiB Unified, rtrb 128B, AMX)"]
    C17["C17 Autonomous Alpha Loop\n(7-Stage AutoFactory, 08:40 Stop, Triple-Wall Isolation)"]
    C12["C12 Alerting Engine\n(P0-P3, <2s Direct-Fire, RedactedText, 2-Way Telegram)"]
    C20["C20 Chaos & Parity Harness\n(20 Nightmare Drills D01-D20, Loopback Panic Guard)"]
    C21["C21 Indian ITR Tax Engine\n(LIVE-Only, No-Virtual-Netting, Cross-Broker FIFO, 112A, 44AB)"]
    UI["UI Operator Command Center\n(React 19 PWA, No Manual Trade, 102 Screens, 16 Pages, 93 Tokens, 20 Shared)"]
  end

  BR <--> C01
  EX --> C13
  EXTC <--> C01
  EXTC --> C02
  C01 <--> C13
  C10 <--> C13
  C22 --> C01
  C13 --> C22
  C10 --> C22
  C22 --> C17
  C22 --> C19
  C13 --> C19
  C10 --> C19
  C19 --> C04 --> C06 --> C05 --> C07 --> C16 --> C03 --> C18 --> C02
  C02 <--> C01
  C02 --> C08
  C08 --> C17
  C14 <--> C17
  C17 --> C18
  C18 --> C12
  C19 --> C01
  C19 --> C12
  C08 --> C21
  C10 --> C21
  C20 -. "fault injects" .-> KERNEL
  C20 -. "fault injects" .-> C01
  C11 --- DATA
  C11 --- LEARN
  C15 --- KERNEL
  C15 --- LEARN
  UI <--> KERNEL
  UI <--> LEARN
  UI <--> C11
  UI <--> C12

  C13 --> C23
  C10 --> C23
  C23 --> C11
  C23 --> UI
  classDef ext fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef data fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef kern fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef risk fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef kill fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef learn fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class BR,EX,EXTC ext
  class C01,C10,C13,C11,C22,C23 data
  class C04,C06,C05,C07,C02 kern
  class C16,C03,C18,C12,UI risk
  class C19 kill
  class C08,C14,C15,C17,C20,C21 learn
```

---

## 3. Hybrid Single-Host Deployment Topology (Auto-Detected Hardware + Docker Compose)

See [Naming & Topology Registry](spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) and [Scaffold Integration Guide](spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) for the exact port map, `compose.native.yaml` `127.0.0.1` overlay, **`infra/.env.host-auto`** generated by **`tf-cli host detect`** (`crates/tf-compute::host_probe`), and `launchd` plists:

```mermaid
flowchart LR
  subgraph HOST["Single Host (Auto-Detected via host_probe — Apple Silicon Metal OR Linux CpuSimdBackend)"]
    subgraph PCORE["Performance Cores (QOS_CLASS_USER_INTERACTIVE)"]
      ENG["tf-trading-engine\n(com.truefill.trading-engine\nKernel Kernel + 4x rtrb 128B SPSC)"]
      ING["tf-market-ingestor\n(com.truefill.market-ingestor\nBroker 3-Broker Quorum + C13 Hot)"]
      WD["tf-watchdog (bins/tf-watchdog)\n(com.truefill.watchdog\n384B SHM + 127.0.0.1:9199)"]
    end
    subgraph ECORE["Efficiency Cores + Auto-Detected GPU/SIMD (QOS_CLASS_UTILITY)"]
      RES["tf-research-worker\n(com.truefill.research-worker\nWorkflow Lane 3 + C02/C04/C14/C17)"]
      MLS["tf-ml-service\n(com.truefill.ml-service\nforust-ml + Metal/CPU SIMD + AMX)"]
      LAI["Host Local AI Engine (Optional, $0)\nSplash (M3+ DFlash2) or oMLX\n127.0.0.1:8000/v1 (Qwen3.6-35B-A3B)"]
    end
    NVME["Internal Disk (Auto-Scaled via infra/.env.host-auto)\n~15 GB/yr Live | ~29 GB 5yr | <=45 GB Cap (256 GB SSD)\n<25 MB Rules | 0 GB Permanent Gold | 0 Synth L5"]
    VAULT["Offline Portable Vault (Zero Peer LAN / Zero Lock-In)\nusb_vault_crypt (/Volumes/TrueFillVault)\nOptional gdrive_ultra_crypt | tf-cli portable export/import"]
  end

  subgraph DOCKER["Docker Compose Stack (--env-file infra/.env.host-auto — truefill-* Containers)"]
    PG["truefill-db\n(PostgreSQL 17 + pgvector + pg_duckdb\n120 Tables across m0007..m0024)"]
    VK["truefill-redis\n(Valkey 8.1 — Auto-Scaled 512 MiB..2 GiB)"]
    NT["truefill-nats\n(NATS 2.15 JetStream — 7 Streams)"]
    OB["truefill-openbao\n(OpenBao 2.7.4 Raft+TLS)"]
    GW["truefill-api-gateway + truefill-ingress\n(Caddy 2.11) + truefill-egress (Envoy 1.40\nTF_EGRESS_PROXY_URL)"]
    EVW["truefill-event-worker\n(C11 Lanes 1-2, C08, C10, C12, C13, C21, C22)"]
    OBS["truefill-prometheus | truefill-grafana\ntruefill-tempo | truefill-alertmanager"]
    UI_C["truefill-ui (React 19 PWA)"]
    OLL["truefill-ollama (--profile llm, optional legacy, $0)"]
  end

  RES -. "Optional HTTP :8000/v1" .-> LAI
  EVW -. "host.docker.internal:8000/v1" .-> LAI
  GW -. "probe/config :8000/v1" .-> LAI

  ING --> NVME
  NVME <--> VAULT
  RES <--> NVME
  MLS <--> NVME
  ENG <--> WD
  ENG <--> NT
  ING <--> NT
  ENG <--> VK
  ING <--> OB
  WD --> OB
  GW -->|"Zero-Rate-Limit /oob-kill/trip"| WD
  RES <--> PG
  MLS <--> PG
  EVW <--> PG
  EVW <--> NT
  GW <--> NT
  GW <--> PG
  GW <--> VK
  UI_C <--> GW
  OBS --> GW
  OBS --> ENG
  RES -. "optional" .-> OLL

  classDef pcore fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef kill fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef ecore fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef nvme fill:#e0f2fe,stroke:#0369a1,stroke-width:1.5px,color:#0c4a6e
  classDef infra fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class ENG,ING pcore
  class WD kill
  class RES,MLS ecore
  class NVME,VAULT nvme
  class PG,VK,NT,OB,GW,EVW,OBS,UI_C,OLL infra
```

---

### 3.1 Automatic Single-Host Runtime Scaling (`host_probe` / `infra/.env.host-auto`, `ADR-C15-04`)

TrueFill makes **zero hardcoded hardware assumptions** — it runs on any Apple Silicon Mac or unknown Linux cloud VM without editing compose profiles. **`crates/tf-compute::host_probe` (`tf-cli host detect`, `sysinfo 0.33`)** measures host CPU, RAM, free disk, battery/AC state, and Metal availability, persisting telemetry to **`host_runtime_profiles`** and writing **`infra/.env.host-auto`**:

| Auto-Probed Setting | Continuous Scaling Formula | Offline Portable Machine Switch (`tf-cli portable`) |
|---|---|---|
| **`TF_DOCKER_RAM_GB`** | `clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)` | Export: drains host, releases **`host_session_locks`**, writes encrypted BLAKE3-verified bundle to **`usb_vault_crypt`** (`/Volumes/TrueFillVault`) or optional `gdrive_ultra_crypt` |
| **`TF_ACTIVE_DISK_CAP_GB`** | `floor(usable_free_disk_gb * 0.65)` (enforces **`<= 45 GB` ceiling on `256 GB` SSD** for `~15 GB/yr` live / `~29 GB` 5-yr bootstrap) | Import: restores PG/WAL/OpenBao/lakehouse onto target host, runs `host_probe`, acquires fresh fenced `host_session_locks` |
| **`TF_REGISTRY_MEMO_GIB`** | `clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB` (w/ `90d` losing-trial trace pruning) | Zero peer-to-peer LAN replication; zero cloud lock-in (`tf-cli archive migrate-off-gdrive`) |
| **`TF_BRONZE_RETENTION_DAYS`** | Disk-tiered `7d` / `14d` / `30d` (auto-scaled) | **`TF_AC_ONLY_LANE3`**: `true` on battery-powered laptops (auto-pauses Lane 3 on battery) |
| **`TF_COMPUTE_BACKEND`** | `MetalBackend` (Apple Silicon) vs `CpuSimdBackend` (unknown Linux VM) | Bit-exact downstream decisions (`<= 1e-5` parity) regardless of host hardware |

---

## 4. Exact 10-Stage Live Tick-to-Order Sequence & Hot-Path Latency Budget

Full performance math and conservation proofs live in [Performance & Data Integrity Engineering](spec/pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md).

```mermaid
sequenceDiagram
  autonumber
  participant B as Broker WS (x3)
  participant C01 as C01 Gateway & Agg
  participant C13 as C13 NATS Core
  participant C09 as C09 Kernel (P-Core)
  participant C16 as C16 Policy (<5us)
  participant C03 as C03 RMS (<20us)
  participant C18 as C18 Cert (<200ns)
  participant C02 as C02 OMS & STP (<5us)
  participant C08 as C08 Ledger & C12

  B->>C01: Binary / Protobuf L5 depth packet
  C01->>C01: Zero-copy decode 256B TickL5 (<20us), dedup, tag LIVE_REAL=1
  C01->>C13: Publish tf.ticks.l5.* (Core NATS <1ms)
  C13->>C09: rtrb 128B SPSC -> TFWL WAL -> C19 384B SHM AtomicU64 (<10ns)
  C09->>C09: C10 session -> C04 BaseSignal -> C06 Regime -> C05 tf-ml (<250us) -> C07 OrderIntent
  C09->>C16: Strictest-Wins intersection (Opening/ScaleIn vs RiskReducing)
  C16-->>C09: Allow / ClampQty / ActionCenter / Block
  C09->>C03: 5-level gate: Ban, Collar, 16-Scen SPAN, 50:50 Cash, 7x3 Stress
  C03-->>C09: Allow (Reserve Margin) / Reject
  C09->>C18: Verify 283B Ed25519 PromotionCert (strategy, broker, 4 hashes, exp)
  C18-->>C09: Authorized (or P0 Hard Block)
  C09->>C02: STP check, freeze-qty SplitOrder, HedgeFirstBasket, 18-char broker_tag
  C02->>C01: Persist intent first -> Envoy static IP REST (OPS bucket + AlgoID)
  C01->>B: Place order (20% OPS headroom reserved for C19)
  B-->>C01: Ack / Fill (deduped on broker_fill_id)
  C01-->>C09: KernelEvent::Fill (Priority 1, TFWL journaled)
  C09->>C08: Async SPSC (<1us) -> 0-Paise Waterfall, +5m..Expiry DAG, tf.ledger.tax.live_fills
```

### End-to-End Deterministic Latency Budget
| Stage | Component | p99 Target | Notes |
|---|---|---|---|
| WS binary/Protobuf decode & dedup | [C01](spec/components/C01_broker_gateway_market_data.md) | `< 20 µs` | Zero heap allocs; 256B `align(128)` `TickL5` |
| Core NATS fan-out + `rtrb` 128B SPSC | [C13](spec/components/C13_medallion_data_pipeline.md), [C15](spec/components/C15_apple_silicon_compute_engine.md) | `< 1 ms` | Zero-fsync Core NATS (`< 1 µs` SPSC handoff) |
| Kill switch fast-path latch | [C19](spec/components/C19_failsafe_kill_switch.md) | `< 10 ns` | Single `AtomicU64` acquire load on 384B `/tf_kill_watchdog_v1` |
| Pure kernel core + C02 OMS FSM | [C09](spec/components/C09_unified_deterministic_kernel.md), [C02](spec/components/C02_oms_l5_simulator.md) | `< 10 µs` | Includes `< 5 µs` C02 FSM & `< 100 ns` C10 `as_of` |
| User constraints `Strictest-Wins` | [C16](spec/components/C16_user_constraints_policy_engine.md) | `< 5 µs` | Pre-compiled flat `EffectivePolicyTable` |
| Pre-trade RMS & SPAN gate | [C03](spec/components/C03_indian_rms_span_charges.md) | `< 20 µs` | Full 100-leg SPAN recalc `< 100 µs` |
| Ed25519 Promotion Certificate cache | [C18](spec/components/C18_lifecycle_broker_approval_gates.md) | `< 200 ns` | Pre-verified in-memory `CertCache` |
| Async ledger emit (non-blocking) | [C08](spec/components/C08_decision_ledger_post_exit_rl.md) | `< 1 µs` | Bounded `rtrb` SPSC ring to `tf-event-worker` |
| **Total Deterministic Kernel Dispatch** | **Cluster 2B** | **`< 36.21 µs`** | Excluding optional ML inference & broker RTT (`25–80 ms`) |
| Optional ML overlay (`crates/tf-ml`) | [C05](spec/components/C05_strategy_ml_runtime_management.md) | `< 250 µs` | In-process `forust-ml` `16B FlatTreeNode` (`40–120 µs` typ.); remote `tf-ml-service` capped `5_000 µs` |

---

## 4.1 4-Lane Segregated Broker Streaming & Plan-Tiered Sharding (`ADR-C01-05`, `RFC-C01-03`)

To prevent heavy historical backfill or bulk archiving from ever starving live execution ticks, [C01](spec/components/C01_broker_gateway_market_data.md) isolates broker WebSocket traffic into **four physically separated lanes** across Dhan 20-Depth and Fyers TBT sockets (full spec: [SUB-C01-WS](spec/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md)):

```mermaid
flowchart LR
  subgraph BROKERS["Broker WebSocket Pools (Plan-Tiered Sharding)"]
    DHAN["Dhan 20-Depth\n(F&O Specialist)"]
    KITE["Zerodha Kite WS\n(EQ Specialist)"]
    FYER["Fyers TBT Proto\n(MCX Specialist)"]
  end

  subgraph LANES["4 Isolated Streaming Lanes (ADR-C01-05)"]
    L1["EXEC_HOT\n(P-Core rtrb 128B\nActive Positions & ATM)"]
    L2["QUORUM_PEER\n(Cross-Broker Price\nIntegrity Check)"]
    L3["ARCHIVE_BULK\n(Tier-A/B Chain\n-> C13 Silver)"]
    L4["HIST_BACKFILL\n(Rate-Capped Off-Peak\nGap Recovery)"]
  end

  DHAN --> L1 & L2 & L3
  KITE --> L1 & L2 & L3
  FYER --> L1 & L2 & L3 & L4
  L1 --> C09["C09 Live Kernel\n(<1us SPSC)"]
  L2 --> Q["Quorum Guard"]
  L3 --> C13["C13 DeltaTickDedup\n(~15 GB/yr Live / <=45 GB Cap)"]
  L4 --> C23["C23 Gap Repair"]

  classDef hot fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef peer fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef bulk fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef hist fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class L1 hot
  class L2 peer
  class L3 bulk
  class L4 hist
```

## 4.2 Execution Hardening: `MPP`, `Disaster SL-L` & `OTR 35:1` (`ADR-C02-04`, `ADR-C02-05`)

TrueFill **bans blind market orders** and unprotected disconnect exposure across all live venues (full spec: [SUB-EXEC-RL](spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)):

```mermaid
flowchart LR
  INT["OrderIntent\n(From C09/C16/C03/C18)"] --> MPP["Collared Marketable\nLimit Order (MPP)"]
  MPP --> OTR["SEBI OTR Hard Brake\n(<= 35:1 Ratio)"]
  OTR --> CHASE["Deterministic Partial-Fill\nChase Ladder (Tick-Stepped)"]
  CHASE --> FILL["Exchange Fill\n(Deduped broker_fill_id)"]
  CHASE --> ORPH["Orphan-Hedge Unwind\n(If Short Leg Fails)"]
  FILL --> SL["Exchange-Resident\nDisaster SL-L Mirror"]
  FILL --> SLIP["Realized-Slippage\nCircuit Breaker"]

  classDef safe fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef guard fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef brake fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class INT,MPP,FILL safe
  class OTR,CHASE,ORPH guard
  class SL,SLIP brake
```

## 4.3 3-Loop Closed-Loop RL & DR-OPE Architecture (`ADR-C05-04`, `ADR-C17-04`)

Autonomous improvement runs strictly offline through **three coupled feedback loops** using the single shared pure-Rust feature pipeline (`crates/tf-strategy/src/features.rs`) — never mutating live capital without human C18 Ed25519 sign-off:

```mermaid
flowchart TB
  subgraph L1["Loop 1: Sim-to-Paper-to-Live Auto-Calibrator"]
    CAL["Gap Attribution Scorecard (RFC-C17-03)\nSlippage, Queue Fill, Margin & Timing Delta"]
  end
  subgraph L2["Loop 2: Safe Offline RL & Contextual Bandits"]
    DATA["Weighted Paper + Live + Journal\nTrajectories (C08 Parquet Gold)"]
    TRAIN["CQL / IQL + LinUCB / Thompson\n(crates/tf-ml, Pure Rust)"]
    GATE["DR-OPE 95% LCB +\n5-Regime Anti-Catastrophic-Forgetting Gate"]
  end
  subgraph L3["Loop 3: Journal-Guided Discovery Priors"]
    BRIEF["JournalLearningBrief\n(Setup Regret & Edge Priors -> C04/C17)"]
  end

  LIVE["Live & Paper Fills\n(C08 Zero-Paise Ledger)"] --> CAL --> SIM["C02 L5 Simulator\nRecalibration"]
  LIVE --> DATA --> TRAIN --> GATE -->|"PASS Only -> C18 Dossier"| SHADOW["PAPER_SHADOW\n(Zero Direct Live Access)"]
  LIVE --> BRIEF --> C04["C04 / C17 Strategy Discovery\n(Global N Preserved)"]

  classDef loop fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef src fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a

  class CAL,TRAIN,BRIEF loop
  class GATE,SHADOW gate
  class LIVE,DATA,SIM,C04 src
```

## 4.4 `~15 GB/yr` Live / `~29 GB` 5-Yr Honest Top-20 Intraday Storage (`ADR-C13-07`)

Superseding the `ADR-C13-06` storage budget, `ADR-C13-07` budgets honest Top-20 intraday storage for **`<= 45 GB` ceiling on a `256 GB` SSD** (with `0 GB` permanent Gold features):

| Storage Tier | Budget | Compression & Aging Mechanism |
|---|---|---|
| **Silver Lakehouse (Live)** | **`~15 GB/yr` (`~42–60 MB/trading day`)** | Lossless `DeltaTickDedup` + `Float16` non-monetary analytics + `BYTE_STREAM_SPLIT` + `ZSTD(9)` hot / cold **`>180d` `ZSTD(19)` delta packing** + **`>90d` outer-wing option aging** (`ATM ± 6`) + Tier-B `>180d` `CompactL1Summary` |
| **5-Yr Bootstrap Corpus** | **`~29 GB` (`<= 45 GB` SSD cap)** | Contiguous intraday Top-20 history (`2021–2026+`), zero CAS windows, zero synthetic L5 on disk |
| **5-Yr Historical Rules** | **`< 25 MB`** | Complete bi-temporal lot/expiry/STT/eligibility corpus (`2021–2026+`, `18` automated updaters) |
| **Permanent PG 17 Metadata** | **`< 120 MB/yr`** | Ledgers, rules, certificates, C23 analytics manifests, C08 journal rollups, Top-20/risk snapshots (`120` tables across `m0007..m0024`) |
| **Permanent Gold Features** | **`0 GB`** | Computed dynamically on-the-fly via embedded DataFusion over Silver/anchor bars |
| **Synthetic L5 On Disk** | **`0 B/yr`** | Compact `synth_gap_descriptors` regenerated deterministically in RAM during replay |

## 4.5 Visual AI & Responsive Operator Cockpit Preview

Rendered from the bundled [Paper UI Design Book](design/paper/README.md) (`102` full-page scrollable screens, `16` pages, `93` semantic tokens, `20` shared components, `102`-page PDF design book, zero manual custom trade controls):

| Cockpit View | Live Screenshot Preview |
|---|---|
| **08 · AI & Market Mood (Active Models & Drift)** | ![AI Market Mood Full Page Active Models](design/paper/screens/09/09-1-ai-and-market-mood-full-page.png) |
| **15 · Tablet Responsive Home (Collapsible Rail)** | ![Tablet Home Side-by-Side Collapsible Rail](design/paper/screens/19/19-5-tablet-home-side-by-side-and-rail.png) |

---

## 5. Canonical Infrastructure Registries (Summary — Deep Tables in Pillars P02, P05, P06, P07)

- **NATS Core + 7 JetStream Streams (`tf.*`):** `TF_TICKS_LIVE`, `TF_BARS_AND_GREEKS`, `TF_BROKER_EVENTS`, `TF_KERNEL_WAL`, `TF_OMS_LEDGER`, `TF_GOVERNANCE_RISK` (incl. **`tf.screener.universe_updated`** & **`tf.host.*`**), `TF_JOBS_ALERTS` — full subject/retention/ACL table in [Async Eventing, Jobs & External Updaters](spec/pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md).
- **Valkey 8.1 Keys (`tf:*`, Auto-Scaled `512 MiB`–`2 GiB` Split):** `256 MiB` `noeviction` safety/nonce pool (`tf:kill:global:all`, `tf:kill_switch:epoch`, `tf:governance:cert:*`, `tf:governance:rev_epoch`, `tf:notify:nonce:*`, `tf:policy:counters:*`) + `allkeys-lru` cache pool (`tf:l5:latest:*`, `tf:registry:fp:*`, `tf:ledger:parity:*`, `tf:compute:autotune:*`, **`tf:screener:*`**, **`tf:host:*`**) — full sizing in [Database & Schema Design](spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md).
- **OpenBao KV v2 (`secret/truefill/<comp>/<entity>` -> API `/data/`) & Transit:** `secret/truefill/broker/{brokers,sessions}/{broker_account_id}`, `secret/truefill/oms/webhooks/{source_id}`, `secret/truefill/alert/channels/{channel_id}`, `secret/truefill/lakehouse/rclone_crypt`, `secret/truefill/kill_switch/emergency_token`, `transit/keys/truefill-cert-signer`, `transit/keys/app-auth-totp`.
- **Pluggable Egress Proxy (`TF_EGRESS_PROXY_URL`):** All broker REST traffic routes through `http://127.0.0.1:3128` (native) / `http://egress:3128` (Docker) via `truefill-egress` (Envoy 1.40) pointing to any static IPv4 provider (ISP static IP, OCI Always Free Mumbai, Indian VPS, or GCP `asia-south1`).

---

## 6. Exact Mapping onto `rust-app-scaffold v1.2.3`

### 6.1 Reused Scaffold Infrastructure & 21 Foundation Crates
- **Infra:** `truefill-db` (PostgreSQL 17 + `pgvector` + `pg_duckdb`), `truefill-redis` (Valkey 8.1), `truefill-nats` (NATS 2.15 JetStream), `truefill-openbao` (OpenBao 2.7.4), `truefill-ingress` (Caddy 2.11.9), `truefill-egress` (Envoy 1.40.0), `truefill-prometheus`/`grafana`/`tempo`/`alertmanager`, host-native optional **Splash** / **oMLX** (`127.0.0.1:8000/v1`, `ADR-C15-05`), and legacy optional `truefill-ollama` (`--profile llm`).
- **Foundation Crates:** All 21 `app-*` crates + `arch-tests` (`ARCH-01..ARCH-14`) + `xtask` reused cleanly (exact extend/wrap boundaries in [Scaffold Integration Guide](spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md)); SeaORM 2.0 migrations **`m0007..m0024`** (`18` migrations, **`120` tables**, `+8` new tables in `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs`) anchor cleanly after `m0001..m0006` in `crates/app-migrations/src/lib.rs`.

### 6.2 Exactly 22 TrueFill Crates (`20` `#![forbid(unsafe_code)]` + `2` Audited FFI Leaves)
| Crate | Safety Policy | Component(s) | Responsibility |
|---|---|---|---|
| `crates/tf-core` | `#![forbid(unsafe_code)]` | All | `Price(i64)`, `Paise(i64)`, 6-part `InstrumentId`/`InstrumentKey(u64)`, 256B `align(128)` `TickL5`, `Provenance`, `BrokerId`, `OrderIntent`, `Clock`, `time` facade. |
| `crates/tf-black76` | `#![forbid(unsafe_code)]` | C01, C03, C04, C07 | Black-76 pricing, 5 Greeks, Newton-Raphson/Brent IV solver, SVI smile, Dealer GEX. |
| `crates/tf-brokers` | `#![forbid(unsafe_code)]` | C01 | Single hexagonal crate with **3 segment-locked live broker modules** (`adapters/{dhan,zerodha,fyers}` + `prost 0.14.6` pregenerated for Fyers `fyers_tbt.proto` only; `AngelOne`/`Upstox` pruned per `ADR-C01-04`), `BrokerCapabilities`, 18-char `broker_tag`, OpenBao TOTP/OAuth, 15–30s `LiveBrokerAccountState` reconciler. |
| `crates/tf-rules` | `#![forbid(unsafe_code)]` | C10 | Bi-temporal `EXCLUDE USING gist` store, per-exchange US-DST calendars, `bitemporal_fee_schedules`, `bitemporal_tax_rules`, `< 100 ns` `Arc<RulesSnapshot>`. |
| `crates/tf-lakehouse` | `#![forbid(unsafe_code)]` | C13 | Bronze (`112 KiB`/broker `zstd` dicts, 3 brokers) / Silver **Honest Top-20 Intraday Storage (`ADR-C13-07`)** (`DeltaTickDedup`, `FLAG_SUBTICK_EXACT = 0x0020`, `>90d` outer-wing `ATM ± 6` aging, cold `>180d` `ZSTD(19)` delta packing, Tier-B `>180d` `CompactL1Summary`, **`~15 GB/yr` live / `~29 GB` 5-yr / `<= 45 GB` cap**, `< 25 MB` 5-yr rules, `< 120 MB/yr` PG, `0 GB` permanent Gold features, `0` synth L5 on disk) / dynamic DataFusion, `DQ-01..07`, PIT `ASOF JOIN`, BLAKE3 `dataset_snapshot_hash`, `StorageRemoteProfile`. |
| `crates/tf-screener` | `#![forbid(unsafe_code)]` | C22 | Pure-integer 3-tier dynamic universe screener (**`12` Tier-A + `30` Tier-B + Tier-C 1m**), storage/RAM/WS budget allocator, `PENDING_DEMOTION` pin guard (`RACE-20`), `host_session_locks` fenced single-host guard (`RACE-19`), zero `tf-ledger::registry` dependency (`ADR-C22-03`). |
| `crates/tf-analytics` | `#![forbid(unsafe_code)]` | C23 | Zero-copy Parquet footer & manifest coverage scanner (`0` duplicated ticks, `< 100 MB/yr` permanent PG metadata), C10 holiday-aware gap classifier & C11 backfill triggers, `ATM ± 10` option-chain health & `Float16` saturation monitor, 4-stage fail-closed readiness gates (`Backtesting`, `Model Training`, `Paper Trading`, `Live Trading`). |
| `crates/tf-compute` | `#![forbid(unsafe_code)]` | C15 | 6-method `ComputeBackend` (`MetalBackend` / `Accelerate` AMX / `CpuSimdBackend` + `faer 0.21.6`), **`host_probe` (`sysinfo 0.33`)**, safe `rtrb 0.3.1` `SpscRing128`, `candle-core 0.11.1` Metal. |
| `crates/tf-oms` | `#![forbid(unsafe_code)]` | C02 | 11-state FSM (`Ambiguous`), Smart/Split/Options/Hedge-First Basket, SEBI STP & double-entry virtual netting, self-calibrating L5 simulator. |
| `crates/tf-rms` | `#![forbid(unsafe_code)]` | C03 | 16-scenario local SPAN, dual-source `.spn` + 3-broker calibration, **`LiveBrokerAccountState`** gate (`ADR-C03-04`, stale `> 30 s` fails closed), 50:50 sync, 4-snapshot peak-margin sim, `7×3` stress, delivery ramp, `i128 -> Paise` charges. |
| `crates/tf-constraints` | `#![forbid(unsafe_code)]` | C16 | 5-domain `PolicySet`, `< 5 µs` flat `EffectivePolicyTable`, **Top-20 ranked conviction ideas per broker allocated in decreasing conviction order** (`ADR-C16-05`, supersedes `ADR-C16-04`), `is_loosening` Anti-Tilt comparator, C08 dry-run engine. |
| `crates/tf-governance` | `#![forbid(unsafe_code)]` | C18, C19 | 9-state `(Strategy x Broker)` FSM, 283B Ed25519 `PromotionCert` + `CertCache`, CUSUM decay, 7-phase `FLATTEN_ALL` coordinator. |
| `crates/tf-strategy` | `#![forbid(unsafe_code)]` | C04 | **Single shared pure-Rust feature pipeline (`crates/tf-strategy/src/features.rs`)**, 7 causal feature families, typed `StrategyIr` EBNF + unit checker, evolutionary search, 6-stage CPCV/WFO/DSR(`N`)/PBO gauntlet. |
| `crates/tf-ml` | `#![forbid(unsafe_code)]` | C05 | Pure-Rust zero-alloc `forust-ml 0.8.1` `16B FlatTreeNode` evaluator (`< 250 µs`), hard safety clamp, 10-bin PSI & rolling Brier drift detector. |
| `crates/tf-position` | `#![forbid(unsafe_code)]` | C07 | 4 pyramiding schemes (House-Money integer paise), scale-out runners, F&O leg rolling, free-trade conversions, cost-aware Delta/Gamma hedge. |
| `crates/tf-regime` | `#![forbid(unsafe_code)]` | C06 | Forward-only Student-t HMM, Adams-MacKay BOCPD (`>= 0.85` shock bypass), NIG Affinity Matrix, AMX correlation-capped (`0.65`) allocator. |
| `crates/tf-ledger` | `#![forbid(unsafe_code)]` | C08, C14 | Zero-paise attribution waterfall, `+5m..Expiry` counterfactuals, Parquet RL store, 7-pass CBOR AST fingerprint, monotonic `global_n`, `180d` zombie guard. |
| `crates/tf-kernel` | `#![forbid(unsafe_code)]` | C09 | Single pure deterministic 10-stage `step()` loop, 4-stream `ChaCha8Rng`, `TFWL` WAL, `ARCH-01..14` nondeterminism guard. |
| `crates/tf-tax` | `#![forbid(unsafe_code)]` | C21 | Multi-broker Indian FY consolidator, `LIVE` & `!is_virtual_netting` guard, cross-broker `(PAN, ISIN)` FIFO, 112A grandfathering, ICAI turnover, 44AB, 234B/C. |
| `crates/tf-chaos` | `#![forbid(unsafe_code)]` | C20 | Fault-injecting mock broker, **20 Indian-market nightmare drills (`D01..D20`)**, DNS-resolved loopback-only panic guard (`ARCH-03` banned from prod binaries). |
| `crates/tf-sys-apple` | **Quarantined FFI (`ARCH-02`)** | C15 | `< 550` LOC audited macOS leaf: `objc2-metal`, `Accelerate` AMX BLAS, `pthread_set_qos_class_self_np`, `16 KiB` `posix_memalign`, GCD memory-pressure callback (`#![deny(unsafe_op_in_unsafe_fn)]`). |
| `crates/tf-shm` | **Quarantined FFI (`ARCH-02`)** | C19 | `< 250` LOC audited POSIX SHM leaf: `/tf_kill_watchdog_v1` `384 B` `shm_open`/`fchmod(0600)`/`ftruncate(384)`/`mmap`/`mlock` (`#![deny(unsafe_op_in_unsafe_fn)]`). |

### 6.3 Nine Production Binaries + Test Chaos Runner (`services/` & `bins/`)
- **Services (`services/`):** `tf-api-gateway` (`:3000`, Docker), `tf-event-worker` (Docker), `tf-migrator` (Docker one-shot), `tf-market-ingestor` (Native P-Core / Linux Docker), `tf-trading-engine` (Native P-Core / Linux Docker), `tf-research-worker` (Native Metal + E-Core / Linux Docker), `tf-ml-service` (`:3001`, Native Metal / `--profile linux-ml-only` Docker), plus `ui/` (`truefill-ui`, `alpine:3.23` patched unprivileged `nginx:8080` plain-English PWA, zero manual custom trade controls, **`102` full-page scrollable Paper screens (`16` pages), `93` semantic tokens, `20` shared components, `102`-page PDF design book** — [design/paper/](design/paper/README.md) — behind `truefill-ingress` Caddy `:80/:443`).
- **Standalone Binaries (`bins/`):** `bins/tf-watchdog` (`com.truefill.watchdog`), `bins/tf-cli` (symlink `truefill`: `host detect`, `analytics`, `portable export/import`, `archive migrate-off-gdrive`, emergency kill/doctor/bisect), and test-only `bins/tf-chaos-runner` (`ARCH-03` blocked from prod images).

---

## 7. Security, Isolation & SEBI Retail Algo Compliance

- **Zero Plaintext Secrets:** OpenBao KV v2 (`secret/truefill/...`) + compile-time `SecretString` / `RedactedText` scrubbers (`C01`, `C12`).
- **Triple-Wall Isolation:** `PAPER` mode and [C17 AutoFactory](spec/components/C17_autonomous_alpha_loop.md) are isolated from live execution by `ARCH-04` Cargo bans, PostgreSQL `tf_autofactory_role` `REVOKE`, OpenBao policy denial, and NATS ACLs.
- **SEBI Retail Algo Readiness:** Static whitelisted egress IP via `truefill-egress` (Envoy 1.40), per-broker OPS buckets (`20%` emergency reserve), `AlgoID` + 18-char `broker_tag`, pre-trade STP, 50:50 collateral checks, and immutable `app-audit` logs.
- **Hardened Solo Access:** Private Tailscale HTTPS (`compose.prod.yaml --profile tailnet`), CSRF protection, RFC 6238 TOTP confirmation on all risk-increasing mutations, and Phase 5 Control Plane (`C24`–`C27`, `RACE-27..32`, `ARCH-15` zero-trust Caddy `forward_auth` + gateway deny-by-default perimeter). See [C24–C27 Harmonized Pack](spec/components/C24_C27_harmonized_architecture_storage_and_ecosystem_pack.md).

---

## 8. Cross-Cutting Traversal

- **Next:** [DEVELOPMENT_LIFECYCLE.md](lifecycle/DEVELOPMENT_LIFECYCLE.md) | **Home:** [README.md](README.md) | **Glossary:** [GLOSSARY.md](GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](adr/ADR_RFC_INDEX.md)
- **All 17 Recursive Sub-Specs:** [SUB-C01](spec/subspecs/C01_broker_wire_protocols_and_black76_math.md) | [SUB-C01-WS](spec/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md) | [SUB-C02](spec/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) | [SUB-EXEC-RL](spec/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) | [SUB-C03](spec/subspecs/C03_span_16_scenario_and_indian_charges_tables.md) | [SUB-C03-C16-PREMKT](spec/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) | [SUB-C04](spec/subspecs/C04_causal_features_ir_and_gauntlet_math.md) | [SUB-C05–C07](spec/subspecs/C05_C06_C07_ml_regime_position_math.md) | [SUB-C08/C14/C17](spec/subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) | [SUB-C09](spec/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) | [SUB-C10–C13](spec/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [SUB-C10-HIST](spec/subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md) | [SUB-C15/C20](spec/subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) | [SUB-C18/C19](spec/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) | [SUB-C21](spec/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) | [SUB-C22](spec/subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md) | [SUB-C23](spec/subspecs/C23_coverage_gap_and_readiness_gates_spec.md)
- **Implementation Plan:** [implementation_plan/README.md](implementation_plan/README.md) | [C23 Analytics Plan (`P1_f12`)](implementation_plan/phase1/P1_f12_c23_data_analytics.md) | [BEAD_DEPENDENCY_LEDGER.md](implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Libraries & Solo Runbook:** [Public Packages & Libraries Suite](spec/pillars/libraries/README.md) | [LIB_01](spec/pillars/libraries/LIB_01_lakehouse_compute_and_apple_silicon.md) | [LIB_02](spec/pillars/libraries/LIB_02_ml_statistics_and_quant_math.md) | [LIB_03](spec/pillars/libraries/LIB_03_brokers_wire_security_and_formats.md) | [LIB_04](spec/pillars/libraries/LIB_04_scaffold_runtime_ui_and_ops.md) | [Day-2 Solo-Ops Runbook](spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
