# TrueFill — Cross-Cutting Pillar: Performance Modeling & Data Integrity Engineering

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md) | [Libraries (LIB-00..04)](libraries/README.md) | [Solo-Ops Runbook](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Coding & Repo Structure](CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Concurrency & Continuity](CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)

---

## 1. Engineering Mandate: Zero-Guesswork Capacity & Mathematical Truth

### 1.1 Why Performance & Conservation Laws Directly Drive Net Profitability
TrueFill exists for one objective: **consistent net profitability in Indian markets** (`NSE`, `BSE`, `NFO`, `BFO`, `MCX`) operated by a single maintainer. In live Indian derivatives execution, performance regressions and silent data errors translate immediately into lost rupees:
- A `15 ms` stall during an options expiry burst turns a profitable limit fill into adverse L5 slippage.
- Unsized Parquet growth fills a local NVMe drive mid-session, halting WAL appends and PostgreSQL commits.
- A single lookahead bug or unquarantined crossed-book spike creates phantom backtest alpha that bleeds real capital live.
- A single leaked paper fill or unadjusted corporate action breaks Indian Income Tax (`ITR-2`/`ITR-3`) filings.

This pillar replaces every assumption with **closed-form capacity calculations (Section 2)** and **seven mathematically provable data-integrity conservation laws (Section 3)** enforced continuously by unit tests, SQL constraints, runtime assertions, and [C20 Chaos Drills](../components/C20_chaos_verification_harness.md).

---

## 2. Quantitative Performance & Capacity Modeling (Zero Guesswork)

### 2.1 Full Tick-to-Order End-to-End Latency Breakdown
Every live tick from a broker WebSocket to outbound broker order submission traverses an explicit, metered latency budget. All deterministic decision stages run sequentially on a single pinned Apple Silicon Performance Core (`QOS_CLASS_USER_INTERACTIVE = 0x21`) with zero heap allocations and zero mutex contention.

| Stage | Component & Crate | p50 Typical | p99 SLA Budget | Mechanical Guarantee & Measurement |
|---|---|---|---|---|
| **1. WS Binary Decode & Multi-Broker Dedup** | [C01](../components/C01_broker_gateway_market_data.md) (`crates/tf-brokers`; [C01 Sub-Spec](../components/subspecs/C01_broker_wire_protocols_and_black76_math.md)) | `~4 µs` | **`< 20 µs`** | Zero-alloc decode directly into 256B `#[repr(C, align(128))]` `TickL5`; `50 ms` `xxhash64` 16-slot ring dedup (`tf_c01_decode_agg_ns`). |
| **2. Core NATS Loopback Fan-Out** | [C13](../components/C13_medallion_data_pipeline.md) (`NATS Core`) | `< 150 µs` | **`< 1,000 µs` (`< 1 ms`)** | Zero-fsync NATS Core over `127.0.0.1`; Bronze/Silver disk writers consume asynchronously with zero backpressure on C09. |
| **3. 128B SPSC Ring Handoff** | [C15](../components/C15_apple_silicon_compute_engine.md) (`tf-compute` / safe `rtrb 0.3.1`; [C09 Sub-Spec](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)) | `< 120 ns` | **`< 1 µs`** | `SpscRing128` aligned to Apple Silicon's `128`-byte cache line; producer & consumer cursors on isolated cache lines (`0` false sharing, zero workspace `unsafe`). |
| **4. Stage 1 — Kill Switch Latch** | [C19](../components/C19_failsafe_kill_switch.md) (`tf-governance` + `crates/tf-shm`; [C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)) | `~4 ns` | **`< 10 ns`** | Single `AtomicU64::load(Ordering::Acquire)` on Cache Line 0 of the `384 B` (`3 × 128 B` cache lines, `#[repr(C, align(128))]`) `WatchdogShmRegion` (`/tf_kill_watchdog_v1`). |
| **5. Stages 2–7 & 10b — Pure Kernel + C02 OMS** | [C09](../components/C09_unified_deterministic_kernel.md), [C02](../components/C02_oms_l5_simulator.md) ([C02 Sub-Spec](../components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md)), [C10](../components/C10_bitemporal_market_rules_ledger.md) | `~3 µs` | **`< 10 µs`** | Includes C10 `ArcSwap<RulesSnapshot>` (`arc-swap 1.9.5`, `< 100 ns`), C04/C06/C07 causal state updates, and C02 11-state FSM (`< 5 µs`); `SmallVec<[KernelCommand; 8]>` (`smallvec 1.16.6`). |
| **6. Stage 8 — User Constraints (`Strictest-Wins`)** | [C16](../components/C16_user_constraints_policy_engine.md) (`tf-constraints`) | `~1 µs` | **`< 5 µs`** | O(1) lookup in flat pre-compiled `EffectivePolicyTable` (`P_C03 ∩ P_Global ∩ P_Broker ∩ P_Strategy`); `0` heap allocs. |
| **7. Stage 9 — Pre-Trade Indian RMS, Live Capital & SPAN** | [C03](../components/C03_indian_rms_span_charges.md) (`tf-rms`; [C03 Sub-Spec](../components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md)) | `~6 µs` | **`< 20 µs`** | Incremental 5-level hard gate + SEBI pre-trade checklist: `LiveBrokerAccountState` (`15 s` poll, `<= 5 s` pre-order freshness, `> 30 s` fail-closed `BlockReason::StaleBrokerCapital`), `StrategyCapitalSpec`, **Top-20 conviction intraday MIS per broker (`<= 52` active symbols, `ADR-C16-05`; optional legacy `= 1` lock)**, MWPL ban, delivery ramp, collar, 16-scenario SPAN + 50:50 cash, `7×3` stress (full 100-leg recalc `< 100 µs`). |
| **8. Stage 10a — Promotion Certificate Cache** | [C18](../components/C18_lifecycle_broker_approval_gates.md) (`tf-governance`; [C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)) | `~80 ns` | **`< 200 ns`** | Pre-verified 283-byte `TRUEFILL-CERT-V1` `CertCache` check verifying 4 artifact hashes, expiry, `rev_epoch`, and lot/capital caps. |
| **9. Stage 10c — Async Decision Ledger Push** | [C08](../components/C08_decision_ledger_post_exit_rl.md) (`tf-ledger`) | `~100 ns` | **`< 1 µs`** | Non-blocking push onto `outbound_persist` `SpscRing128` (`32_768` slots); isolated from `outbound_exec` (`4_096` slots). |
| **Subtotal — Deterministic Core Dispatch** | **Cluster 2B (`Stages 4–9`)** | **`~10.2 µs`** | **`< 36.21 µs`** | Exact arithmetic sum: `0.01 + 10.00 + 5.00 + 20.00 + 0.20 + 1.00 = 36.21 µs` (`0` heap allocs). |
| **10a. Optional Inline ML (`crates/tf-ml`)** | [C05](../components/C05_strategy_ml_runtime_management.md) (`crates/tf-ml`, `#![forbid(unsafe_code)]`) | `~80 µs` | **`< 250 µs`** | Pure-Rust zero-alloc compiled `forust-ml 0.8.1` (`MIT`) GBDT evaluator running identically inside `C09::step()` across Backtest, Paper, and Live. |
| **10b. Optional Remote Metal ML (`ml-service:3001`)** | [C05](../components/C05_strategy_ml_runtime_management.md) (`services/ml-service`) | `~1.5 ms` | **`<= 5,000 µs` (`5 ms`)** | Off-core async pure-Rust `candle-core 0.11.1`/`candle-nn 0.11.1` + `objc2 0.6`/`objc2-metal 0.3.2`/`block2 0.6` + `ndarray 0.17` + `accelerate-src 0.3.2`/`faer 0.21.6` call; exceeding `5 ms` appends `Timer::MlTimeout` into `TFWL` WAL and falls back to base C04 rule. |
| **11. Broker Network & Exchange Wire RTT** | [C01](../components/C01_broker_gateway_market_data.md) + Envoy 1.40 (`egress:3128`) | `~35 ms` | **`25 – 80 ms`** | Static SEBI-whitelisted egress IP REST dispatch via `app_pools::HttpClientPool` + `app_pools::validate_external_url_with_proxy` to the `3` segment-locked brokers (`Dhan = 1` F&O, `Zerodha = 2` Cash EQ, `Fyers = 3` MCX COM) + exchange matching ack. |

**Budget Proof:** Complete local deterministic processing (`20 µs + 1,000 µs + 1 µs + 36.21 µs = 1,057.21 µs` = **`< 1.06 ms`**, or **`< 1.31 ms`** with inline `tf-ml` GBDT) adds **`< 2.7%`** overhead to a `40 ms` Indian broker wire round-trip, leaving zero tail-latency jitter from GC pauses, interpreter locks, or database round-trips.

```mermaid
flowchart LR
  WS["Broker WS\n(3 Segment-Locked Feeds)"] -->|"<20us\n256B TickL5"| C01["C01 Decode\n& Dedup"]
  C01 -->|"<1ms\nCore NATS"| NATS["C13 Core Bus\n(Zero Disk Wait)"]
  NATS -->|"<1us\n128B SPSC"| C19["C19 Latch\n(<10ns)"]
  C19 --> CORE["C09/C02 Core\n(<10us)"]
  CORE --> C16["C16 Policy\n(<5us)"]
  C16 --> C03["C03 RMS/SPAN\n(<20us)"]
  C03 --> C18["C18 Cert\n(<200ns)"]
  C18 -->|"Optional Inline"| ML["tf-ml GBDT\n(<250us)"]
  C18 -->|"<1us SPSC"| C08["C08 Async Ledger\n(32768-Slot Ring)"]
  ML -->|"Cluster 2B Core\n<36.21us (+ML)"| EX["outbound_exec\n(4096-Slot Ring)"]
  EX -->|"25-80ms RTT\nEnvoy Static IP"| BR["Indian Brokers\n& Exchanges"]

  classDef net fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef data fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef kill fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef kern fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef risk fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ml fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class WS,BR net
  class C01,NATS,C08 data
  class C19 kill
  class CORE,EX kern
  class C16,C03,C18 risk
  class ML ml
```

### 2.2 Expiry-Day Burst Capacity & Ring Buffer Headroom Math
Indian F&O markets produce sharp microstructure bursts during `09:15:00–09:16:00 IST` open auctions, RBI/Budget announcements, and `14:30–15:30 IST` weekly NIFTY/SENSEX expiry gamma squeezes.

- **Peak Consolidated Burst Rate:** `250,000` ticks/second across all subscribed NSE/BSE option chains, futures, cash equities, and MCX commodities.
- **Exact Normalized Throughput:**
  $$250{,}000\text{ ticks/s} \times 256\text{ bytes/tick} = 64{,}000{,}000\text{ B/s} = 64.0\text{ MB/s}\;(61.04\text{ MiB/s})$$
  Against Apple Silicon Unified Memory bandwidth (`200–800 GB/s`) and PCIe Gen4 NVMe sustained write speed (`5,000–7,000 MB/s`), peak expiry burst consumes **`< 0.032%`** of memory bandwidth and **`< 1.3%`** of NVMe write bandwidth.
- **Exact SPSC Ring Stall-Absorption Math:**

| Ring Buffer | Slot Count | Entry Size | Contiguous RAM | Stall Absorbed at `250k/s` | Backpressure Policy |
|---|---|---|---|---|---|
| `C09 inbound_events` | `65,536` | `256 B` (`TickL5`) | **`16.0 MiB`** | **`262.14 ms`** (`0` drops) | Single P-core drains at `>= 1,000,000 events/s` (`4×` burst rate). |
| `C09 outbound_exec` | `4,096` | `~128 B` | `512 KiB` | `>= 4,096` queued broker ops | Isolated critical lane; `>= 80%` fill triggers C12 `P1` alert; never stalled by DB. |
| `C09 outbound_persist` | `32,768` | `~512 B` | `16.0 MiB` | `>= 32,768` ledger/WAL ops | `>= 85%` fires C12 `P1`; `>= 98%` spills `taken = true` trades to local NVMe WAL. |
| `C09 outbound_metrics` | `16,384` | `~64 B` | `1.0 MiB` | `16,384` samples | Drop-oldest policy increments `tf_kernel_metrics_dropped_total`; zero kernel stall. |
| `C13 bronze_ring` | `131,072` | `~256 B` | `32.0 MiB` | **`524.29 ms`** (`0` drops) | At `80%` (`104,857` frames), spills to `_staging/emergency_spill_*.wal` + C12 `P0`. |

- **Processing Headroom Ratio:** Single P-core C09 replay (`>= 1,000,000 events/s` = `4.0×` burst), C02 L5 matching simulator (`>= 1,500,000 ticks/s` = `6.0×` burst), and `SpscRing128` P-core handoff (`>= 10,000,000 ops/s` = `40.0×` burst).

### 2.3 Compact Lakehouse Sizing Math (`CompactL5Codec` v2 + `ADR-C13-07` `~15.0 GB/yr` Live / `~29.0 GB` 5-Yr Bootstrap)
[C13 Medallion Lakehouse](../components/C13_medallion_data_pipeline.md) stores full L5 depth across TrueFill's **C22 Top-20 active intraday `MIS` universe (`<= 52` active symbols:** `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX + `30` Tier-B backups; prior `12 Tier-A` / `~14 GB/yr` `ADR-C13-06` superseded) using **`CompactL5Codec` (`ticks_l5_compact_v2`)** over Apache Arrow `60.1.0` + Parquet `60.3.0` (`DELTA_BINARY_PACKED` + `RLE_DICTIONARY` + Bloom `fpp = 0.01` + `ZSTD(9)` nightly hot / **`ZSTD(19)`** cold `> 180 d`) plus **trained `3 × 112 KiB` per-broker `zstd 0.13` dictionaries** (`Dhan`, `Zerodha`, `Fyers`) for Bronze `.bin.zst` raw packets and **lossless `DeltaTickDedup`** (skipping exact repeated L5 snapshots while preserving 100% of trade ticks, `<= 1,000 ms` heartbeats, and state transitions). Zero synthetic L5 rows (`FULL_SYNTH` / `BACKFILL_SYNTH`) are ever materialized on disk — gaps are stored strictly as compact parametric rows in **`synth_gap_descriptors`**.

#### Exact Column-by-Column `CompactL5Codec` (`ticks_l5_compact_v2`) Breakdown (`256 B` -> `5.80 B/row` = `44.1×`)
| Parquet Column (`ticks_l5_compact_v2`) | Physical Type & Encoding | Logical Bytes / Row | `ZSTD(9)` Hot (B/row) | Exact Meaning / Transform (Matches [SUB-C22](../components/subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md)) |
|---|---|---|---|---|
| `exchange_ts_ns` | `INT64`, `DELTA_BINARY_PACKED` | `8 B` | `0.25 B` | Monotonic exchange timestamp (`ns` since Unix epoch). |
| `recv_delta_us` | `INT32`, `DELTA_BINARY_PACKED` | `4 B` | `0.55 B` | `(local_recv_ts_ns - exchange_ts_ns) / 1_000` (signed; preserves clock skew). |
| `ltp_ticks` | `INT32`, `DELTA_BINARY_PACKED` | `4 B` | `0.30 B` | `ltp_price_1e4 / tick_size_1e4` (base tick recorded in file footer). |
| `bid_0_offset`, `spread_ticks` | `INT16` + `UINT16`, `RLE` / `DELTA` | `4 B` | `0.30 B` | `bid_0_ticks - ltp_ticks` (`0.12 B`) and `ask_0_ticks - bid_0_ticks` (`0.18 B`). |
| `bid_step_1..4`, `ask_step_1..4` | `8 × UINT16`, `RLE` / `DELTA` | `16 B` | `0.90 B` | Adjacent ladder tick steps (`0` = empty level; `0.45 B` each side). |
| `bid_qty_lots_0..4`, `ask_qty_lots_0..4` | `10 × UINT32`, `DELTA_BINARY_PACKED` | `40 B` | `2.10 B` | Exact `qty_i / lot_size` (`1.05 B` each side; lot in Parquet metadata). |
| `bid_ord_0..4`, `ask_ord_0..4` | `10 × UINT16`, `DELTA_BINARY_PACKED` | `20 B` | `0.84 B` | Order counts at bid/ask levels `0..4` (`0.42 B` each side). |
| `ltq_lots`, `vol_delta_lots`, `oi_delta_lots` | `2 × UINT32` + `INT32`, `RLE` / `DELTA` | `12 B` | `0.45 B` | Lot-normalized trade qty (`0.15 B`), cumulative vol delta (`0.18 B`), signed OI delta (`0.12 B`). |
| `flags_u16` | `UINT16`, `RLE_DICTIONARY` | `2 B` | `0.03 B` | Bitmask incl. **`FLAG_SUBTICK_EXACT = 0x0020`** & `FLAG_PROVENANCE_*`. |
| `subtick_escape_side` | Nullable `BYTE_ARRAY` (`ZSTD`) | `0 B` (common) | `0.08 B` | Lossless escape table populated ONLY when `flags_u16 & 0x0020 != 0` for exact raw `i64` prices / sub-lot qtys. |
| **Total per Real `TickL5` Row** | **`CompactL5Codec` (`ZSTD(9)` hot / `ZSTD(15)` cold)** | **`110 B` logical** *(in **`256 B`** aligned struct)* | **`5.80 B` (`44.1×`)** | Cold **`ZSTD(15)`** trims `~12%` further -> **`~5.10 B/row` (`50.2×`)**; bit-exact round-trip (`proptest` `100,000` ticks). |

*(Zero Materialized Synthetic L5: `FULL_SYNTH` and `BACKFILL_SYNTH` intervals are stored exclusively in **`synth_gap_descriptors`** — `~100 B` per gap window instead of gigabytes of synthetic rows — and expanded deterministically on demand via `tf-black76` + `ChaCha8Rng` during research/replay.)*

#### Honest 5-Year Storage Sizing Math (`~15.0 GB/yr` Live / `~29.0 GB` 5-Yr Bootstrap, `<= 45 GB` Ceiling on `256 GB` SSD)
| Storage Slice / Segment | Daily / Yearly Formula | Annual / Cold Size | 5-Year Total (`2021–2026`) | Encoding & Exact Guarantee |
|---|---|---|---|---|
| **20 Zerodha EQ MIS** | Live intraday `CompactL5Codec` v2 + `DeltaTickDedup` | **`~3.2 GB/yr`** | **`~3.2 GB`** (live yr) | Lossless `Int64` price/paise, zero CAS carry. |
| **4 Dhan Index Option Chains** | `NIFTY`, `BANKNIFTY`, `FINNIFTY`, `SENSEX` (`>90d` `ATM ± 6` full L5) | **`~7.0 GB/yr`** | **`~7.0 GB`** (live yr) | `>180d` `ZSTD(19)` + `DELTA_BINARY_PACKED`. |
| **16 Dhan Stock F&O** | Top-16 liquid NSE stock F&O MIS | **`~2.4 GB/yr`** | **`~2.4 GB`** (live yr) | `DeltaTickDedup` skips repeated snapshots losslessly. |
| **12 Fyers MCX** | Commodity futures & options (US-DST aware) | **`~2.4 GB/yr`** | **`~2.4 GB`** (live yr) | Hard auto-flat `22:55 IST` EDT. |
| **Live Total (`250` trading days)** | `~42–60 MB/trading day` across `52` tracked instruments | **`~15.0 GB/yr`** | **`~15.0 GB`** | `3.2 + 7.0 + 2.4 + 2.4 = 15.0 GB/yr`. |
| **Cold 4 Yrs (`2021–2024`)** | `~3.5 GB/yr × 4` yrs (compressed `1m`/EOD + gap descriptors) | On-the-fly Black-76 L5 synthesis | **`~14.0 GB`** | Deterministic on-the-fly L5 synthesis; zero bloated synthetic disk files. |
| **Permanent Gold Features** | Virtualized on-the-fly compute (`< 15 ms/yr`) | **`0 GB`** | **`0 GB`** | Recomputed deterministically from Silver + `crates/tf-strategy/src/features.rs`. |
| **PG Metadata & 5-Yr Rules Corpus** | `< 120 MB/yr` permanent PG + `m0024` `2021–2026` rules | **`< 120 MB/yr`** | **`< 25 MB` rules** (`< 600 MB` meta) | Active PG kept `< 2.5 GB` via `90d` cold offload (`C21` tax online). |
| **Grand Total 5-Yr Bootstrap** | `15.0` live + `14.0` cold + `< 0.6` PG meta | **`~15.0 GB/yr` live** | **`~29.0 GB`** (`<= 45 GB` cap) | Leaves `>= 16 GB` headroom under the `45 GB` ceiling on a `256 GB` SSD. |

#### Unified Broker Rate-Limit Performance Budgets (`m0024`)
| Broker (`BrokerId`, Segment) | Order Cap (`orders_per_sec_cap`) | Data REST Cap | Emergency Reserve (`>= 20%`) | 429 / Strike Protection |
|---|---|---|---|---|
| **Dhan (`1`, F&O)** | `25/s` (`20` normal + `5` reserve) | `<= 3/s` backfill | `>= 20%` reserved for C19 flatten | Token bucket (`rate_limit_audit_snapshots`); `RACE-26` serialized dispatch. |
| **Zerodha (`2`, EQ MIS)** | `10/s` (`8` normal + `2` reserve) | `<= 2/s` backfill | `>= 20%` reserved for C19 flatten | Token bucket; priority sorted `conviction_score_bps DESC`. |
| **Fyers (`3`, MCX MIS)** | `10/s` (`8` normal + `2` reserve) | `<= 4/s` Std / `<= 7/s` Prime | `>= 20%` reserved for C19 flatten | **3-strike HTTP 429 cooldown lock (`RED_COOLDOWN_LOCK`)**; never exhausts daily quota. |

**DataFusion Scan Speed Proof:** One full day of `NIFTY` option-chain L5 (`~15M` real ticks) compresses under `CompactL5Codec` (`~5.8 B/row`) to **`~87 MB`**. Reading `87 MB` from Apple Silicon NVMe (`5–7 GB/s` sequential read) with Hive partition pruning (`exchange/underlying/date`), sorted min/max row-group skipping, and `instrument_key` Bloom filters (`fpp = 0.01`) completes in **`< 250 ms` cold** (well inside `< 500 ms` budget) and **`< 80 ms` OS-cached**.

### 2.4 Single-Host Unknown-Hardware Auto-Detection & Disk Cap Matrix
TrueFill runs as a **single active host** on **any Mac or arbitrary unknown Linux cloud VM**, auto-probing CPU cores, RAM, GPU/Metal availability, AC power, and usable free SSD on startup (`tf-cli host detect` / `POST /api/v1/host/detect`) and persisting the computed limits in `host_runtime_profiles` (`m0021_tf_c22_screener_and_host_runtime.rs`). Zero peer-to-peer LAN/Tailscale cluster assumptions exist.

| Detected Host Class | RAM / Usable Free SSD | `infra/.env.host-auto` Docker RAM (`clamp(round(ram*0.22), 3, 16) GB`) | Host Local AI Engine (`ADR-C15-05`) | Thermal Duty / Power Guard | Backend / Metal Cap & Tile Size | C14 Memo Cap (`clamp(floor(free*0.03), 2, 16) GiB`) | Bronze / PG Offload | Local Disk Cap & Free Headroom |
|---|---|---|---|---|---|---|---|---|
| **Auto-Detected `256 GB` Free** (e.g. `24 GB` fanless/active Mac) | `<= 24 GB` / `256 GB` free | **`5 GB`** | **`oMLX` optional (`Qwen3.5-9B-4bit`, `~5.5 GB`)** | **`70–90%`** duty-cycle (+ AC-only Lane 3 if fanless) | `MetalBackend` / **`35–40%`** (`64–128 MiB` tiles) | **`7 GiB`** (`90d` losing-trial TTL) | `7d` Bronze / `90d` PG offload | **`<= 125 GB`** (`>= 131 GB` / **`51%` free**, **`5+` full yrs**) |
| **Auto-Detected `512 GB` Free** (e.g. `128 GB` Mac Studio/Max) | `>= 64 GB` / `512 GB` free | **`16 GB`** | **`Splash` + DFlash2 / `oMLX` (`Qwen3.6-35B-A3B-6bit`, `~28 GB`)** | **`100%`** duty-cycle | `MetalBackend` / **`50%`** (`256–512 MiB` tiles) | **`15 GiB`** *(cap `16 GiB`)* | `14d` Bronze / `90d` PG offload | **`10+` full yrs** (`>= 300 GB` free headroom) |
| **Arbitrary Unknown Linux Cloud VM** (e.g. `32 GB` / `400 GB` free) | Auto-probed | **`7 GB`** | **Optional `openai_compatible` or `Disabled` (pure Rust)** | **`100%`** (container cgroup cap) | **`CpuSimdBackend` + `faer 0.21.6`** | **`12 GiB`** (`90d` losing-trial TTL) | `7d`/`14d`/`30d` Bronze / `90d` PG offload | **`floor(usable_free_disk_gb * 0.65)`** (`35%` OS headroom) |

- **P-Core vs E-Core QoS Isolation ([C15](../components/C15_apple_silicon_compute_engine.md)):**
  - `ThreadQosRole::LiveHotPath` (`QOS_CLASS_USER_INTERACTIVE = 0x21`): `trading-engine` (C09), `market-ingestor` (C01), `tf-watchdog` (C19) — pinned strictly to Performance Cores. Busy-polls `128` cycles then parks `<= 100 µs` during `CONTINUOUS` market hours; parks `10 ms` outside market hours.
  - `ThreadQosRole::InteractiveBackground` (`QOS_CLASS_USER_INITIATED = 0x19`): C11 Lanes 1–2 (`event-worker`).
  - `ThreadQosRole::BatchResearch` (`QOS_CLASS_UTILITY = 0x11`): `research-worker` (C11 Lane 3, C04, C14, C17, C22 screener) and C13 nightly compaction — routed strictly to Efficiency Cores, **preempted at `08:40 IST` (C17 soft-stop) / `08:45 IST` (C11 hard preemption)**, and **paused automatically on battery for fanless laptops**.
- **Zero-Copy Unified Memory & GCD Memory-Pressure Guard:**
  - `tf_compute::PageAlignedAllocator` enforces `(ptr as usize) % 16_384 == 0` and `cap % 16_384 == 0` on Arrow Parquet reads (`>= 99.5%` zero-copy `MTLResourceStorageModeShared` mapping via `newBufferWithBytesNoCopy`).
  - macOS GCD `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE`: `NORMAL` runs `100%` of the profile tile budget (`64` / `128` / `256–512 MiB`); `WARN` halves tiles and releases idle `MTLBuffer`s; `CRITICAL` drains command buffers, updates `tf:c15:pressure:{service}`, publishes `MemoryPressureChanged { level: Critical }` on `tf.compute.telemetry` triggering immediate C11 `PAUSE_LANE` on `tf.jobs.control.3`, and fires C12 `P1` `C15_UNIFIED_MEM_CRITICAL`.
- **Thermal Duty-Cycle Budget:** `c15.thermal_duty_cycle_pct` defaults from auto-detected `host_runtime_profiles` (`70%` fanless `<= 24 GB`, `90%` active-cooled `<= 24 GB`, `100%` `>= 64 GB` / cloud VM) and inserts proportional inter-batch cooldown sleep `batch_ms * (100 - pct) / pct` during multi-hour runs; if rolling throughput degrades `> 25%`, C15 emits `THERMAL_THROTTLE` on `tf.compute.telemetry` and C12 `P1` `C15_THERMAL_CRITICAL_THROTTLE`.

```mermaid
flowchart TB
  subgraph HOST["Single-Host Unknown-Hardware Auto-Detection (host_runtime_profiles)"]
    H256["256 GB Free SSD Host\ninfra/.env.host-auto (5 GB RAM)\n<=125 GB used (>=131 GB / 51% free, 5+ yrs)"]
    H512["512 GB Free SSD Host\ninfra/.env.host-auto (16 GB RAM)\n15+ yrs @ ~15.0 GB/yr live"]
    HVM["Unknown Linux Cloud VM\nAuto-probed CPU/RAM (faer SIMD)\ndisk cap = floor(usable_free_disk_gb * 0.65)"]
  end

  subgraph LAKE["CompactL5Codec v2 Lakehouse (~15.0 GB/yr Live / ~29.0 GB 5-Yr, ADR-C13-07)"]
    HOT["Silver ZSTD(9/19) ~15.0 GB/yr live (<=52 Top-20, >90d ATM+-6)\nCold 2021-2024 ~14.0 GB (on-the-fly Black-76 L5)\nGold 0 GB permanent rolling features | <=45 GB cap\nBronze .bin.zst (3 x 112 KiB dicts, 7d/14d/30d)\nActive PG <2.5 GB | Permanent PG <120 MB/yr | Rules <25 MB"]
  end

  COLD["Offline Portable Switch & rclone crypt Archive\nusb_vault_crypt (/Volumes/TrueFillVault)\nOptional gdrive_ultra_crypt (20 TB offboardable)"]
  GUARD["Disk, Thermal & Session Guards\nFree <20% P1 | <15% Pause Lane 3 P0\nhost_session_locks -> KILLED_FAIL_CLOSED"]

  H256 & H512 & HVM -->|"Single Active Host\n(tf-cli portable export/import)"| HOT
  HOT -->|"Nightly Sync + BLAKE3 Verify"| COLD
  H256 & H512 & HVM -. "Telemetry & Pre-Flight Guard" .-> GUARD

  classDef mac24 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef mac128 fill:#f3e8ff,stroke:#7e22ce,stroke-width:2px,color:#581c87
  classDef lake fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef cold fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef guard fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class H256,HVM mac24
  class H512 mac128
  class HOT lake
  class COLD cold
  class GUARD guard
```

### 2.5 Exact `criterion 0.8` Latency & `dhat 0.3.3` Zero-Allocation Benchmark Standards
Every hot-path crate (`tf-brokers`, `tf-oms`, `tf-rms`, `tf-constraints`, `tf-governance`, `tf-kernel`, `tf-ml`, `tf-compute`, `tf-lakehouse`) enforces reproducible microbenchmarks before merge:
- **Deterministic Benchmark Inputs:** Criterion fixtures load fixed binary `TickL5` slices and pre-built `RulesSnapshot` / `SpanSnapshot` / `CertCache` structs from `tests/fixtures/` with fixed `ChaCha8Rng` (`rand_chacha 0.10.1`) seeds so p50/p99 comparisons remain noise-free across commits.
- **Native SIMD Build Check (`PRE-C15-05`):** Release benchmarks on Apple Silicon compile with `RUSTFLAGS="-C target-cpu=native"` (`neon`, `fp16`, `dotprod`, `lse`), verified via `tf_c15_native_simd_active == 1`.
- **Allocation Gate (`dhat 0.3.3`):** Every PR touching `C01::decode_tick` or `C09::step` executes a dedicated `dhat 0.3.3` heap profiler test asserting `stats.total_blocks == 0` over `100,000` steady-state `TickL5` iterations (confirming zero accidental `String`, `Vec`, or `Box` allocations on the P-core loop).

| Hot-Path Benchmark Target | Criterion Group | Exact p99 Gate | Max Heap Allocs / Event |
|---|---|---|---|
| `tf-brokers` binary packet decode + dedup | `c01_decode_agg` | `< 20.0 µs` | `0` |
| `tf-compute` 128B `SpscRing128` push+pop | `c15_spsc_128_pcore` | `< 1.0 µs` (`p99.9`) | `0` |
| `tf-governance` C19 SHM clear-path latch check | `c19_latch_clear` | `< 10.0 ns` | `0` |
| `tf-governance` C18 283B `CertCache::authorize` | `c18_cert_cache_hit` | `< 200.0 ns` | `0` |
| `tf-constraints` C16 flat `EffectivePolicyTable` | `c16_strictest_wins` | `< 5.0 µs` | `0` |
| `tf-rms` C03 5-level incremental gate / 100-leg SPAN | `c03_rms_gate` | `< 20.0 µs` / `< 100.0 µs` | `0` |
| `tf-oms` C02 11-state FSM transition | `c02_oms_apply` | `< 5.0 µs` | `0` |
| `tf-kernel` full Cluster 2B dispatch (`step()`) | `c09_full_dispatch` | **`< 36.21 µs`** | `0` |
| `tf-ml` compiled inline GBDT scoring (`batch=1`) | `c05_gbdt_inline` | `< 250.0 µs` | `0` |
| `tf-compute` Metal batched Black-76 (`250k` contracts) | `c15_metal_black76` | `>= 100M` prices/sec | `0` copies (`>= 99.5%` no-copy) |

### 2.6 Subsystem Capacity Envelope & Multi-Shard Scaling Triggers
Beyond the live tick path, every stateful and batch subsystem carries explicit quantitative capacity ceilings and automated escalation triggers so growth never surprises the solo operator:

| Subsystem | Design Working Set | Measured / Target SLA | Scaling Threshold & Automated Trigger |
|---|---|---|---|
| **Single C09 Live P-Core Shard** | `250k` peak ticks/s; `100` active legs; `256` strategies | `< 36.21 µs` dispatch; `>= 1M` replay events/s | When sustained P-core utilization exceeds `70%` (`~700k` events/s), partition independent `broker_account_id`s onto shards `00..99` (`RFC-C09-01`, `shard_2` in `client_order_id`). |
| **PostgreSQL 17 + `pgvector` HNSW** | `120` unique TrueFill tables (`m0007..m0024`); `5M` C14 trial rows; `100k` C08 `vector(64)` setups | C14 claim `< 5 ms`; HNSW top-20 `< 50 ms`; C11 `< 15%` CPU at `500` jobs | Per-service `DB_POOL_MAX_CONNECTIONS` caps sum strictly to **`64 <= 100`** (`api-gateway:16` [:3000], `event-worker:16`, `trading-engine:8`, `market-ingestor:6`, `research-worker:10`, `ml-service:6` [:3001], `tf-watchdog:2`; `AppConfig::validate()` rejects `> 64` or `0` timeouts; PG `max_connections = 150` in `compose.yaml` — see [Database & Schema](DATABASE_AND_SCHEMA_DESIGN.md)). `vector(64)` HNSW (`~32 MiB`) fits in `shared_buffers`; `90d` cold Parquet offload keeps active PG **`< 2.5 GB`** + **`< 120 MB/yr` permanent PG metadata** + **`< 25 MB` 5-yr rules corpus**. |
| **Valkey 8.1 (`app-cache` Discipline — S6)** | Dual-pool: `256 MiB` `noeviction` safety + `1_792 MiB` `allkeys-lru` cache | Hot cache hit `< 0.5 ms`; `MAX_CACHE_VALUE_BYTES = 1 MiB` | Mandate **`app_cache::get_or_load_json`** + **`app_cache::SingleFlightGroup`** (`ttl > 0`, **`±10%` stampede jitter**), **`PooledRedisCache::new(pool, service_name)`**, ban `FLUSHALL`/`FLUSHDB`/`cmd("KEYS")` (**`arch-tests::no_dangerous_redis_commands`**), and emit **`cache_ops_total`** solely inside `CacheStore` adapters. |
| **NATS JetStream (`TF_BROKER_EVENTS`)** | `100%` of live broker fills, acks, and health events (`DiscardNew`) | Core `< 1 ms` p99; `0` dropped broker events | Stream fullness `>= 85%` fires C12 `P0`; slow UI WS consumers are isolated inside `api-gateway`'s `150 ms` conflator so broker streams never stall. |
| **C14 Intermediate NVMe Memo Cache** | Reusable Arrow tensors (`Bars`, `Features`, `Signals`, `Regimes`) | `5×+` campaign speedup; Valkey hit `< 0.5 ms` | **`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`** (`7 GiB` on `256 GB` free, `15 GiB` on `512 GB` free, `16 GiB` ceiling); **losing-trial memo blobs TTL-pruned after `90d`** (`100%` of BLAKE3 hashes, param vectors & summary metrics kept forever); LRU sweeper activates at `90%` and evicts down to `75%` without touching `registry_trials`. |
| **C21 Annual Indian Tax Engine** | `100,000` live fills across `3` segment-locked brokers per PAN entity per FY | Full FY recompute `< 2,000 ms`; 8-file ZIP `< 2,000 ms` | CSV uploads capped at `50 MiB` (`HTTP 413` pre-parse); nightly C11 Lane 2 incremental sync keeps intraday dashboard cache (`tf:tax:fy_summary:*`) `< 10 ms`. |
| **UI Conflated WebSocket Proxy** | `500` subscribed symbols across L5 chain + Live Overview | `60 fps` browser rendering; `150 ms` conflation (`[50..1000] ms`) | Server drops superseded L5 frames per symbol while bypassing conflation (`0 ms`) for C19 `tf.kill.latch` and C02 fills; `3 s` silence displays stale banner. |

---

## 3. Data Integrity & Financial Accuracy Proofs (The 7 Conservation Laws)

Every trading decision, backtest evaluation, risk check, and Indian tax schedule obeys **7 formal conservation laws**. Every law maps to executable Rust assertions, PostgreSQL constraints, and CI tests.

### 3.1 Law 1 — Clock & Sequence Integrity
- **Tight NTP Monitoring (`±5 ms` Target / `> 250 ms` Warn / `> 1,000 ms` Hard Block):** Host clocks synchronize via pure-Rust `sntpc` NTP probe against stratum-1/2 pools (`chrony` / macOS `timed`) audited every `60 s`. Drift exceeding **`±5 ms`** raises a Prometheus gauge warning (`tf_c01_ntp_offset_ms`). Drift **`> 250 ms`** triggers **`WARN`** (`C12 P1` alert, switches elapsed sequencing to `CLOCK_MONOTONIC`, and stamps `FLAG_CLOCK_SKEW = 0x0008`). Drift **`> 1,000 ms`** triggers **`HARD BLOCK`** (`CLOCK_SKEW_BLOCK`, halting all new `Opening`/`ScaleIn` live entries while keeping `RiskReducing`/`EmergencyFlatten` open until skew converges `< 200 ms`).
- **Single Shared Feature Pipeline Parity (`crates/tf-strategy/src/features.rs`, `delta <= 1e-12`):** C04 strategy discovery, C05 ML/RL training (`CQL`+`IQL`+`LinUCB`/Thompson), C09 live execution, and C08 counterfactual replay all invoke the exact same pure-Rust `crates/tf-strategy/src/features.rs` implementation. CI asserts `max_abs_delta <= 1e-12` between batch training vectors and streaming live tick vectors (`0.0` train/serve skew; `feature_schema_hash` pinned in `rl_replay_manifests`).
- **Monotonic Per-Instrument & Per-Shard Sequencing:** C01 stamps strictly increasing `seq_no: u64` per `InstrumentKey`; C09 assigns strictly increasing `seq_id: u64` per shard and orders all inputs under the strict total comparator `(ts_ns, priority 0..7, seq_id)`.
- **Backward-Time Prevention:** If a delayed packet arrives with `exchange_ts_ns < state.clock_ns`, `kernel.late_tick_policy = CLAMP_TS_AND_TAG` sets `effective_ts = state.clock_ns` and stamps `LATE_TICK` so indicators, HMMs, and `TFWL` WAL segments never observe negative $\Delta t$.
- **Exchange-vs-Receive Skew Forensics:** All three timestamps (`exchange_ts_ns`, `recv_ts_ns`, `agg_out_ts_ns`) are persisted in `Silver ticks_l5` to distinguish exchange feed delay from local broker/ISP latency.

### 3.2 Law 2 — Cross-Broker Tick Consensus & Bad-Tick Quarantine
- **Fastest-Arrival Broker Deduplication (`C01`):** Active segment-locked contracts (`Dhan = 1` F&O, `Zerodha = 2` EQ, `Fyers = 3` MCX) compute `dedup_key = (instrument_key, exchange_ts_ns / 50_000_000, ltp, volume, xxhash64(bids, asks))` against a 16-slot fixed ring per instrument, emitting the fastest clean arrival immediately and dropping exact duplicates.
- **Outlier Deviation & Crossed-Book Quarantine:** For dual-subscribed instruments, C01 tracks rolling `2,000 ms` peer median `M_peer`. Any tick failing consensus bounds:
  $$\frac{|\text{ltp} - M_{\text{peer}}|}{M_{\text{peer}}} > 0.0150\;(150\text{ bps})\quad\lor\quad(\text{bid\_px\_0} \ge \text{ask\_px\_0} \land \text{bid\_px\_0} > 0)\quad\lor\quad(\text{ltp} \le 0)$$
  is stamped `FLAG_OUTLIER_QUARANTINED` (`0x0002`) or `FLAG_CROSSED` (`0x0001`), excluded from `tf.ticks.l5.*`, written to Bronze + `_quarantine/` + `data_quality_issues` (`DQ-01..06`), and replaced by the peer broker tick. Exceeding `5` quarantined ticks per `60 s` triggers C12 `P1` and demotes that broker's priority score.
- **Strict Provenance Precedence:** Every tick carries an immutable `Provenance` rank:
  $$\text{LIVE\_REAL}\,(1) \;>\; \text{HIST\_REAL}\,(2) \;>\; \text{BACKFILL\_SYNTH}\,(3) \;>\; \text{FULL\_SYNTH}\,(4)$$
  EOD `DQ-07` gap backfill (triggered when 1-minute bucket completeness `< 99.5%`) merges strictly by higher precedence — synthetic ticks can **never overwrite** real ticks — and zero synthetic L5 rows are materialized on disk (`synth_gap_descriptors` stores compact parametric gap intervals instead). [C04](../components/C04_automated_strategy_discovery.md) Stage 6 verifies every winning strategy on a `REAL`-only slice (`Provenance IN (1, 2)`).

#### Complete Inline & Batch Data Quality Gate Catalog (`DQ-01` – `DQ-07`)
| Rule Code | Stage | Exact Quantitative Detection Condition | Deterministic Handling & Quarantine Path | Alert Severity |
|---|---|---|---|---|
| **`DQ-01`** | Inline (C01/C13) | `ltp <= 0`, `NaN`/`Inf` float decode, or `i64` fixed-point overflow | Drop from `tf.ticks.l5.*`; stamp `FLAG_INVALID_DROP`; archive raw frame to Bronze + `_quarantine/`. | `P1` if `> 5/min` |
| **`DQ-02`** | Inline (C01/C13) | Crossed top-of-book (`bid_px_0 >= ask_px_0` while both `> 0`) or inverted L5 ladder | Stamp `FLAG_CROSSED` (`0x0001`); drop from live stream; fall back to healthy peer broker tick. | `P1` if `> 5/min` |
| **`DQ-03`** | Inline (C13/C10) | Price outside C10 active exchange circuit band (`lower_circuit..upper_circuit`) | Quarantine anomalous tick to `_quarantine/`; preserve exchange halt flags cleanly. | `P1` |
| **`DQ-04`** | Inline (C01) | Cross-broker outlier deviation `|ltp - M_peer| / M_peer > 150 bps` (`2,000 ms` window) | Stamp `FLAG_OUTLIER_QUARANTINED` (`0x0002`); emit peer tick; demote offending broker priority. | `P1` if `> 5/min` |
| **`DQ-05`** | Inline (C01/C13) | Non-monotonic cumulative session `volume` regression (`vol_t < vol_{t-1}`) or duplicate `seq_no` | Flag `VOLUME_RESET` / drop duplicate key in 16-slot `50 ms` `xxhash64` ring. | `P2` |
| **`DQ-06`** | Inline (C01/C13) | Exchange-to-receive clock skew `> ±250 ms` (`PRE-C01-02`) or missing L2–L5 depth | Stamp `FLAG_CLOCK_SKEW` (`0x0008`) or `FLAG_PARTIAL_DEPTH` (`0x0004`); never fabricate L2–L5. | `P1` (skew) / `P2` |
| **`DQ-07`** | EOD Batch (C13) | Real+Hist 1-minute bucket completeness `< 99.5%` during C10 `CONTINUOUS` minutes | Auto-enqueue C11 backfill (`REST Hist -> C01 Black-76 BACKFILL_SYNTH`); block `sla_certified` if `< 99.0%`. | `P1` / `P0` if `< 95%` |

### 3.3 Law 3 — Black-76 & SVI Arbitrage-Free Proofs
`crates/tf-black76` enforces four mathematical no-arbitrage laws across [C01](../components/C01_broker_gateway_market_data.md) gap reconstruction ([C01 Sub-Spec](../components/subspecs/C01_broker_wire_protocols_and_black76_math.md)), [C03](../components/C03_indian_rms_span_charges.md) `7×3` tail stress, and [C04](../components/C04_automated_strategy_discovery.md) GEX/VRP features:
1. **Put-Call Parity (`<= 1 tick`):** For every call $C$ and put $P$ sharing futures price $F$, strike $K$, expiry $T$, and discount factor $D = e^{-rT}$:
   $$\big|\,C - P - D \cdot (F - K)\,\big| \le \text{tick\_size}\;(\text{₹}0.05 = 500\text{ in }10^{-4}\text{ INR})$$
2. **Gatheral SVI Butterfly-Free Conditions:** For log-moneyness $k = \ln(K / F)$ and total implied variance $w(k) = a + b\big(\rho(k - m) + \sqrt{(k - m)^2 + \sigma_{\text{svi}}^2}\big)$:
   $$b \ge 0,\quad |\rho| \le 0.999,\quad \sigma_{\text{svi}} \ge 10^{-4},\quad a + b\sigma_{\text{svi}}\sqrt{1 - \rho^2} \ge 0,\quad b(1 + |\rho|) \le \frac{4}{T}$$
3. **Calendar Spread Monotonicity:** Across consecutive expiries $T_2 > T_1$, total variance satisfies $w(k, T_2) \ge w(k, T_1)$ across the strike grid, preventing negative forward variance.
4. **IV Solver Convergence & Metal Parity:** Newton-Raphson with bounded Brent bracketing (`[1e-4, 5.0]` annualized vol) converges to `<= 1e-8` price residual within `<= 25` iterations; [C15](../components/C15_apple_silicon_compute_engine.md) startup parity asserts Metal `f32` vs CPU `f64` relative error `<= 1e-5` across all 5 Greeks.

### 3.4 Law 4 — Zero-Paise Double-Entry Conservation Laws
Three exact integer equations hold to **0 paise** across every live, paper, and backtest run:
1. **C02 Virtual Internal Netting Conservation (SEBI STP; [C02 Sub-Spec](../components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md)):** Across all strategies $s$ sharing `(broker_account_id b, instrument_key i, product p)`:
   $$\sum_{s} \text{vpos}[b, s, i, p].\text{net\_qty} = \text{broker\_pos}[b, i, p].\text{net\_qty} \qquad\land\qquad \sum_{s} \Delta\text{cash\_paise}_{\text{netting}}[s] = 0\text{ paise}$$
   Virtual internal transfers (`is_virtual_netting = true`) incur `₹0` statutory fees in C03 and are excluded from [C21](../components/C21_indian_itr_tax_accounting.md).
2. **C08 Telescoping Attribution Waterfall Conservation:** On every closed `decision_id`, computed in exact `i128` via `round_half_even_i128`:
   $$\text{base\_signal} + \text{regime\_routing} + \text{ml\_entry\_exit} + \text{position\_mgmt} - \text{l5\_slippage} - \text{statutory\_charges} - \text{net\_pnl} = 0\text{ paise}$$
   Verified in Rust on trade close AND enforced by PostgreSQL `CHECK` constraint (`chk_waterfall_exact_zero`, `m0016`) on `decision_ledger`.
3. **C03 Statutory Charge & GST Base Exactness ([C03 Sub-Spec](../components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md)):** `gst_base_paise = brokerage + exchange_txn + sebi_fee + ipft` (legally excluding `STT/CTT` and `Stamp Duty`), `gst_paise = (gst_base_paise * 1800 + 5000) / 10_000`, matching live 3-broker (`Dhan F&O`, `Zerodha EQ`, `Fyers MCX`) contract notes within `<= ±5 paise` (`±₹0.05`).

### 3.5 Law 5 — Point-in-Time (PIT) Anti-Leakage Proof
Every research, feature, regime, and ML pipeline MUST obey the **Prefix-Truncation Causality Theorem**:
$$\forall\, t \in [0, T]:\quad f\big(\text{data}[0..t]\big)[t] \;=\; f\big(\text{data}[0..T]\big)[t]$$
- **[C10 Bi-Temporal Market Rules](../components/C10_bitemporal_market_rules_ledger.md):** Every calendar, lot/freeze change, ban list, fee circular, tax schedule, and corporate action uses PostgreSQL `EXCLUDE USING gist` over `(valid_range, known_range)` so overlapping or retroactively leaked entries are rejected by the database engine; queries resolve strictly via `as_of(effective_ts, knowledge_ts)`.
- **[C13 Medallion PIT `ASOF JOIN`](../components/C13_medallion_data_pipeline.md):** Every Gold join enforces `available_at_ts <= event_ts` (adding `TF_C13_PIT_DEFAULT_LAG_SEC = 60 s` where external feeds omit seconds). `lakehouse_snapshots` carries `CHECK (pit_leak_count = 0)`; any leak rejects `sla_certified` and halts [C17](../components/C17_autonomous_alpha_loop.md) Stage 1 (`ABORTED_DATA_SLA`).
- **[C04 Features](../components/C04_automated_strategy_discovery.md) ([C04 Sub-Spec](../components/subspecs/C04_causal_features_ir_and_gauntlet_math.md)), [C05 ML](../components/C05_strategy_ml_runtime_management.md) & [C06 Regimes](../components/C06_market_regime_engine.md):** C04 swing/pivot/RANSAC detectors emit confirmed pivots strictly at `t = p + k_confirm`; C06 Student-t HMM runs forward-only filtering ($\alpha_t$); C05 compiles the exact same Rust feature path for training and serving (`0.0` skew); CI executes prefix-truncation tests across `20` random cutoffs `t_k` asserting bit-exact equality.

### 3.6 Law 6 — End-to-End Cryptographic Lineage Chain
Every live trade is bound into an unbroken BLAKE3 + Ed25519 hash chain spanning rules, data, multiple-testing counts, human approval, and execution WAL:
1. **`C10 rules_snapshot_hash` (`[u8; 32]`):** BLAKE3 (`blake3 1.8.9`) digest of compiled immutable `ArcSwap<RulesSnapshot>` (`arc-swap 1.9.5`).
2. **`C13 dataset_snapshot_hash` (`[u8; 32]`):** BLAKE3 Merkle root over all `SEALED` Parquet partition digests (`arrow 60.1.0` dedicated `Metadata`, `parquet 60.3.0`, `datafusion 56.0.0`) explicitly incorporating `rules_snapshot_hash`.
3. **`C14` Fingerprint & Monotonic `global_n`:** 7-pass RFC 8949 Deterministic CBOR AST canonicalization (`ciborium 0.2.2` with explicit `cmp_value_rfc8949` bytewise map key sort; `cbor2 1.0.6` optional drop-in) + 9-field BLAKE3 composite fingerprint binding `dataset_snapshot_hash` and `rules_snapshot_hash`, paired with trigger-locked monotonic `cumulative_unique_trials_n` (`trg_prevent_counter_decrement`) inside DSR (`>= 0.95`).
4. **`C18` 283-Byte Ed25519 `PromotionCert` ([C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)):** OpenBao Transit (`transit/keys/truefill-cert-signer`) signs the canonical big-endian 283-byte `TRUEFILL-CERT-V1` payload pinning `strategy_ir_hash`, `ml_model_hash`, `position_mgmt_hash`, and `kernel_version` (`blake3(git_sha || Cargo.lock)`), verified via `ed25519-dalek 3.0.0` `VerifyingKey::verify_strict`, backed by `PromotionDossier` provenance hashes.
5. **`C09 TFWL` Binary WAL & `state_hash` ([C09 Sub-Spec](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)):** Hardware Castagnoli `CRC32C` protects every binary WAL frame (`magic = b"TFWL"`), updating rolling BLAKE3 `state_hash` every `step()` and emitting a full canonical `BTreeMap` BLAKE3 checkpoint hash every `10,000` events plus on every `Fill` and `KillLatch`.

```mermaid
flowchart TB
  L1["Law 1 & 2: C01 + C13 Data Consensus\nNTP +/-5ms | 50ms Dedup | 150bps Outlier Quarantine\nProvenance 1 > 2 > 3 > 4 | Coverage >= 99.5%"] --> L3["Law 3: C01/C03 Black-76 & SVI\nPut-Call Parity <= 1 Tick (Rs 0.05)\nGatheral No-Butterfly | Calendar Monotonicity"]
  C10["C10 Bi-Temporal Rules\nEXCLUDE USING gist\n-> rules_snapshot_hash (32B)"] --> L5["Law 5: PIT Anti-Leakage Proof\nASOF (available_at <= event_ts)\nPrefix-Truncation Causality\nCHECK (pit_leak_count = 0)"]
  L3 --> L5
  L5 --> C13["C13 Sealed Parquet Snapshot\n-> dataset_snapshot_hash (32B Merkle)"]
  C13 --> C14["C14 Registry Fingerprint\n7-Pass CBOR AST (32B)\n+ Trigger-Locked Monotonic global_n"]
  C14 --> C18["C18 PromotionCert (283B Ed25519)\nPins IR + ML + PosMgmt + Kernel Hashes\nVerified <200ns in C09 CertCache"]
  C18 --> C09["C09 TFWL WAL + Law 4 Zero-Paise\nCRC32C Frames + BLAKE3 state_hash\nsum(vpos)==broker_pos | 0-Paise Waterfall"]
  C09 -->|"LIVE & !is_virtual_netting ONLY"| L7["Law 7: C21 Indian ITR Tax Continuity\nSQL CHECK (mode='LIVE' & !virtual)\nCross-Broker (PAN,ISIN) FIFO Conservation\nsum(bought_adj) == sum(sold) + sum(open)"]

  classDef data fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef math fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef pit fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef cert fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef live fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef tax fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class L1,C10,C13 data
  class L3,C14 math
  class L5 pit
  class C18 cert
  class C09 live
  class L7 tax
```

### 3.7 Law 7 — Multi-Broker Statutory & Tax Continuity
Indian income tax compliance ([C21 Sub-Spec](../components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)) requires entity-level (`PAN`) consolidation across every segment-locked live broker (`Dhan = 1` F&O, `Zerodha = 2` Cash EQ, `Fyers = 3` MCX COM) across Financial Years (`01 Apr 00:00:00 IST – 31 Mar 23:59:59 IST`):
1. **Non-Bypassable SQL Purity Constraints (`C21`):** `tax_trade_fills` enforces `chk_tax_fills_live_only` (`CHECK (mode = 'LIVE')`), `chk_tax_fills_no_virtual_netting` (`CHECK (is_virtual_netting = FALSE)`), and `CHECK (broker_id IN (1, 2, 3))`, paired with Rust's `LiveFillOnly` newtype. Any `PAPER`, `SHADOW`, `Sim = 255`, or SEBI STP internal transfer insert fails with `SQLSTATE 23514` ([C20 Drill 12](../components/C20_chaos_verification_harness.md)).
2. **Cross-Broker `(PAN, ISIN)` FIFO Lot Conservation:** Across all corporate actions (`1:5` Split, `1:1` Bonus, Demerger rational splits from C10), share quantities strictly satisfy:
   $$\sum \text{opening\_lots} + \sum \text{bought\_adj} \;=\; \sum \text{sold\_matched} + \sum \text{remaining\_open\_lots}$$
   Any disposal exceeding available open lots (`FIFO underflow`) aborts cost estimation (never assumes `₹0` cost), writes `MISSING_OPENING_LOT` into `tax_recon_diffs`, and blocks `POST /api/v1/tax/fy/{fy}/lock` with `HTTP 409 Conflict`.
3. **Exact Statutory Tax & Audit Rules (`C10` + `C21`):**
   - **Sec 112A Grandfathering (Pre-`2018-02-01`):** `cost = max(actual_cost, min(FMV_20180131, sale_price))` across all three ordering cases.
   - **Mid-FY Budget Split (`23 Jul 2024`):** Date-versioned C10 rules switch STCG (`15% -> 20%`), LTCG (`10% -> 12.5%`), and annual Sec 112A exemption (`₹1,25,000`).
   - **Sec 36(1)(xv) STT Split:** Deductible business expense on Intraday/F&O/MCX (Schedule BP); strictly disallowed from Equity Delivery Capital Gains transfer costs (Schedule CG).
   - **Turnover, Audit & Advance Tax:** Exact ICAI F&O turnover (`sum(|pnl|)`), Sec 44AB (`₹10 Cr` at `>= 95%` digital turnover), quarterly Advance Tax (`15%/45%/75%/100%`) with Sec 234B/234C interest, `> ₹1.00` contract-note reconciliation diff guard, and SHA-256 signed 8-file `app-io` CA export pack.

### 3.8 Exact Binary Wire Layouts Supporting Conservation Laws 1, 4 & 6
To guarantee cross-architecture bit-exact parity between Apple Silicon (`aarch64`) and Linux CI (`x86_64`), three critical binary layouts are frozen at exact byte offsets verified by compile-time `const` assertions:

#### A. Canonical `TickL5` Memory Layout (`256` Bytes, `#[repr(C, align(128))]` — `C01` / `C15`, [C01 Sub-Spec](../components/subspecs/C01_broker_wire_protocols_and_black76_math.md))
| Byte Offset | Field(s) | Exact Size & Type | Purpose & Invariant |
|---|---|---|---|
| `0..32` | `instrument_key`, `exchange_ts_ns`, `recv_ts_ns`, `agg_out_ts_ns` | `u64` + `3 × i64` (`32 B`) | Identity + 3-clock skew forensics (Law 1). |
| `32..64` | `ltp`, `atp`, `volume`, `oi` | `2 × i64` + `2 × u64` (`32 B`) | Fixed-point `1e-4` prices + cumulative volume/OI. |
| `64..96` | `ltq`, `total_buy/sell_qty`, `flags`, `broker_id`, `provenance`, `seq_no`, `_reserved` | `32 B` | Provenance `1..4`, quality flags `0x01..0x20` (incl. `FLAG_SUBTICK_EXACT = 0x0020`), monotonic `seq_no`. |
| `96..176` | `bids: [DepthLevel; 5]` (`Price(i64) + qty(u32) + ord(u16) + pad(u16)`) | `5 × 16 B = 80 B` | Strictly descending non-zero bid ladder (`bid_px_0 < ask_px_0`). |
| `176..256` | `asks: [DepthLevel; 5]` (`Price(i64) + qty(u32) + ord(u16) + pad(u16)`) | `5 × 16 B = 80 B` | Strictly ascending non-zero ask ladder (exact `256 B` = 2 cache lines). |

#### B. `TFWL` Binary WAL Frame Layout (Little-Endian — `C09`, [C09 Sub-Spec](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md))
| Byte Offset | Field | Exact Size & Type | Integrity Enforcement |
|---|---|---|---|
| `0..4` | `magic` | `[u8; 4]` = `b"TFWL"` | Framing synchronization check on crash recovery. |
| `4..8` | `frame_len` | `u32` (`<= 16_777_216`) | Rejects oversized/corrupt frames during replay. |
| `8..24` | `seq_id`, `ts_ns` | `u64` + `i64` (`16 B`) | Strictly monotonic event sequence + UTC timestamp. |
| `24..30` | `crc32c`, `flags` | `u32` + `u16` (`6 B`) | Hardware Castagnoli CRC32C covering `[4..24] \|\| flags \|\| payload \|\| hash`. |
| `30..(30+N)` | `payload` | `[u8; N]` (`postcard`) | Canonical deterministic serialization of `KernelEvent`. |
| Optional `+32 B` | `state_hash_checkpoint` | `[u8; 32]` (BLAKE3) | Present every `10,000` events AND on every `Fill` or `KillLatch`. |

#### C. `TRUEFILL-CERT-V1` Ed25519 Promotion Certificate (`283` Bytes, Big-Endian — `C18`, [C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md))
| Byte Offset | Field(s) | Exact Size | Cryptographic Binding |
|---|---|---|---|
| `0..18` | Domain separator (`b"TRUEFILL-CERT-V1"`) + `schema_version` (`1`) | `18 B` | Prevents cross-protocol signature replay. |
| `18..84` | `cert_id`, `strategy_id`, `broker_id`, `blake3(broker_account_id)`, `stage` | `66 B` | Binds permit strictly to one `(Strategy × BrokerAccount × Stage)` cell. |
| `84..212` | `strategy_ir_hash`, `ml_model_hash`, `position_mgmt_hash`, `kernel_version` | `4 × 32 B = 128 B` | 1-bit drift in strategy, ML, position logic, or binary invalidates cert. |
| `212..283` | `max_capital_paise`, `max_lots`, `issued_at_ns`, `expires_at_ns`, `approved_by_hash`, `key_version`, `reserved[7]` | `71 B` | Hard capital/lot/TTL bounds signed by OpenBao `transit/keys/truefill-cert-signer`. |

*(Paired cross-process kill-switch layout: `WatchdogShmRegion` in `crates/tf-shm` on `/tf_kill_watchdog_v1` occupies exactly `384 B` = `3 × 128 B` cache lines, `#[repr(C, align(128))]`; full byte-offset table in [C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md).)*

---

## 4. Automated Performance & Data-Integrity Verification Suite

### 4.1 Executable Rust Property Proofs & SQL Integrity Verification Queries

#### Prefix-Truncation Causality Proof Harness (`Law 5` — `C04`, `C05`, `C06`)
```rust
/// Verifies f(data[0..=t])[t] == f(data[0..T])[t] across 20 random cutoffs (0 future leakage).
pub fn assert_prefix_truncation_causal<F, T>(series: &[TickL5], cutoffs: &[usize], eval: F)
where
    F: Fn(&[TickL5]) -> Vec<T>,
    T: PartialEq + core::fmt::Debug,
{
    let full = eval(series);
    for &t in cutoffs {
        let prefix = eval(&series[..=t]);
        assert_eq!(
            prefix[t], full[t],
            "PIT lookahead leak detected at index {t}: prefix={:?} != full={:?}",
            prefix[t], full[t]
        );
    }
}
```

#### Black-76 Put-Call Parity & SVI No-Butterfly Property Gate (`Law 3` — `tf-black76`)
```rust
/// Proves quantized Black-76 call/put quotes satisfy put-call parity within 1 NSE tick (Rs 0.05 = 500).
pub fn assert_black76_put_call_parity(
    call_1e4: Price,
    put_1e4: Price,
    futures_1e4: Price,
    strike_1e4: Price,
    discount_factor: f64,
    tick_size_1e4: i64,
) {
    let lhs = (call_1e4.0 - put_1e4.0) as f64;
    let rhs = discount_factor * (futures_1e4.0 - strike_1e4.0) as f64;
    assert!(
        (lhs - rhs).abs() <= tick_size_1e4 as f64,
        "Put-call parity violation: |{lhs} - {rhs}| > {tick_size_1e4}"
    );
}
```

#### Cross-Broker FIFO Conservation & SQL Integrity Checks (`Laws 4, 5, 7`)
```sql
-- 1. Verify Zero-Paise C08 Attribution Waterfall Conservation across all closed trades (m0016 decision_ledger)
SELECT COUNT(*) AS broken_waterfalls
FROM decision_ledger
WHERE net_pnl_paise IS NOT NULL
  AND (base_signal_paise + regime_routing_paise + ml_entry_exit_paise
     + position_mgmt_paise - l5_slippage_paise - statutory_charges_paise) <> net_pnl_paise;
-- Required assertion: broken_waterfalls == 0

-- 2. Verify Zero PIT Leakage & 100% Certified Snapshots in C13 Lakehouse (m0009)
SELECT COUNT(*) AS pit_violations
FROM lakehouse_snapshots
WHERE pit_leak_count <> 0 OR (sla_certified = TRUE AND coverage_pct < 99.0);
-- Required assertion: pit_violations == 0

-- 3. Verify Zero Paper or Virtual-Netting Contamination in C21 Indian Tax Ledger (m0019)
SELECT COUNT(*) AS contaminated_tax_rows
FROM tax_trade_fills
WHERE mode <> 'LIVE' OR is_virtual_netting <> FALSE OR broker_id NOT IN (1, 2, 3);
-- Required assertion: contaminated_tax_rows == 0 (enforced structurally by SQLSTATE 23514)

-- 4. Verify Cross-Broker (PAN, ISIN) Equity FIFO Share Conservation Across Corporate Actions (m0019)
SELECT l.pan_entity_id, l.isin,
       SUM(l.original_qty) AS total_in_qty,
       COALESCE(SUM(d.matched_qty), 0) + SUM(l.remaining_qty) AS total_out_qty
FROM tax_fifo_lots l
LEFT JOIN (
    SELECT buy_lot_id, SUM(matched_qty) AS matched_qty
    FROM tax_matched_disposals
    GROUP BY buy_lot_id
) d ON d.buy_lot_id = l.lot_id
GROUP BY l.pan_entity_id, l.isin
HAVING SUM(l.original_qty) <> COALESCE(SUM(d.matched_qty), 0) + SUM(l.remaining_qty);
-- Required assertion: 0 rows returned
```

### 4.2 Master Performance & Conservation Gate Matrix

| Law / SLA Target | Exact Automated Verification Command / Harness | Quantitative Pass Threshold | Cadence |
|---|---|---|---|
| **Tick-to-Order Core Dispatch** | `cargo bench -p tf-kernel -- bench_step_full_dispatch` | `< 36.21 µs` p99 (`C19 <10ns`, `C09/C02 <10µs`, `C16 <5µs`, `C03 <20µs`, `C18 <200ns`, `C08 <1µs`) | Every Core PR & Phase 2 Exit |
| **Hot-Path Zero Allocations** | `cargo test -p tf-kernel --test dhat_zero_alloc` | `0` heap allocations per `TickL5` inside `C01::decode` and `C09::step` | Every Core PR |
| **Expiry Burst & SPSC Handoff** | `cargo bench -p tf-compute -- bench_spsc_128_pcore` | `>= 10M` ops/s; `< 1.0 µs` p99.9; `262 ms` stall absorbed at `250k ticks/s` with `0` drops | Every `tf-compute` / `tf-kernel` PR |
| **DataFusion Option-Chain Scan** | `cargo bench -p tf-lakehouse -- bench_nifty_15m_scan` | `< 500 ms` cold (`< 250 ms` expected) / `< 80 ms` warm on `15M`-row `CompactL5Codec` NIFTY Parquet (`~87 MB`) | Nightly & Phase 1/3 Exit |
| **Law 1–2: Clock & Tick Consensus** | `cargo test -p tf-brokers --test consensus_quarantine` | `50 ms` dedup; `> 150 bps` & crossed books `100%` quarantined; `1 > 2 > 3 > 4` provenance | Every C01/C13 PR |
| **Law 3: Black-76, SVI & Metal Parity** | `cargo test -p tf-black76 -p tf-compute --test parity` | Put-call parity `<= 1 tick` (`₹0.05`); Metal `>= 100M/s` & rel err `<= 1e-5` vs CPU `f64` | Every Math/Compute PR + Startup |
| **Law 4: Zero-Paise Conservation** | `proptest` (`5,000` STP + `1,000` C08 + C03 golden notes) | `sum(vpos) == broker_pos`, `sum(cash_delta) == 0`, `waterfall == 0 paise`, C03 `<= ±5 paise` | Every PR |
| **Law 5: Prefix-Truncation PIT** | `cargo test -p tf-strategy -p tf-regime --test causality` | `0` lookahead divergences across `20` random cutoffs `t_k`; `pit_leak_count == 0` | Every PR + C20 Suite |
| **Law 6: Replay, Session Lock & Cert Lineage** | `C20` (`D01..D18`) 10× 5M-event WAL replay + `D07` tampered cert + `D13` stale `host_session_locks` guard + `D15..D18` exec hardening & RL OPE | `100%` bit-identical BLAKE3 `state_hash` (`aarch64` & `x86_64`); `0` tampered cert escapes; `0` duplicate single-host live sessions; `tf-strategy::features` `delta <= 1e-12` | Phase 2 Exit & Every Release |
| **Law 7: Cross-Broker Tax & Backup** | `C20 Drill 12` + `tf-tax` golden CA + Sunday `03:30 IST` drill | `SQLSTATE 23514` reject; `0 paise` CA diff; `100%` weekly `rclone crypt` decrypt match | Phase 4 Exit & Weekly Prod |

---

## 5. Cross-Cutting Traversal

- **Previous Cross-Cutting Pillar:** [Coding Practices, Pure-Rust Standards & Monorepo Structure](CODING_PRACTICES_AND_REPO_STRUCTURE.md)
- **Next Cross-Cutting Pillar:** [Concurrency, Race Conditions & Operational Continuity](CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Sibling Pillars:** [Solo Profitability PRD](PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology Registry](NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration Guide](SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem & Feasibility](RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Database & Schema Design](DATABASE_AND_SCHEMA_DESIGN.md) | [API Design & Contracts](API_DESIGN_AND_CONTRACTS.md) | [Async Eventing & Jobs](ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [Solo-Ops Runbook & Disaster Recovery](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Public Libraries (`LIB-00..04`):** [Libraries Registry (LIB-00)](libraries/README.md) ([LIB-01 Lakehouse & Apple Silicon](libraries/LIB_01_lakehouse_compute_and_apple_silicon.md) · [LIB-02 ML & Quant Math](libraries/LIB_02_ml_statistics_and_quant_math.md) · [LIB-03 Brokers, Wire & Security](libraries/LIB_03_brokers_wire_security_and_formats.md) · [LIB-04 Scaffold, UI & Ops](libraries/LIB_04_scaffold_runtime_ui_and_ops.md))
- **Master Navigation:** [README.md](../README.md) | [ARCHITECTURE.md](../ARCHITECTURE.md) | [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | [GLOSSARY.md](../GLOSSARY.md) | [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Key Connected Specs:** [C01 Brokers](../components/C01_broker_gateway_market_data.md) | [C02 OMS](../components/C02_oms_l5_simulator.md) | [C03 RMS](../components/C03_indian_rms_span_charges.md) | [C04 Discovery](../components/C04_automated_strategy_discovery.md) | [C05 ML](../components/C05_strategy_ml_runtime_management.md) | [C06 Regime](../components/C06_market_regime_engine.md) | [C08 Ledger](../components/C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](../components/C09_unified_deterministic_kernel.md) | [C10 Rules](../components/C10_bitemporal_market_rules_ledger.md) | [C13 Lakehouse](../components/C13_medallion_data_pipeline.md) | [C14 Registry](../components/C14_permutation_search_registry.md) | [C15 Compute](../components/C15_apple_silicon_compute_engine.md) | [C18 Gates](../components/C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](../components/C19_failsafe_kill_switch.md) | [C20 Chaos](../components/C20_chaos_verification_harness.md) | [C21 Tax](../components/C21_indian_itr_tax_accounting.md)
- **Implementation Plan & Bead Ledger:** [Implementation Plan](../implementation_plan/README.md) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Recursive Component Sub-Specs:** [C01 Wire & Black-76](../components/subspecs/C01_broker_wire_protocols_and_black76_math.md) | [C02 OMS FSM & STP](../components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) | [C03 SPAN & Charges](../components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md) | [C04 Causal & Gauntlet](../components/subspecs/C04_causal_features_ir_and_gauntlet_math.md) | [C05/C06/C07 ML, Regime & PosMgmt](../components/subspecs/C05_C06_C07_ml_regime_position_math.md) | [C08/C14/C17 Ledger, Registry & AutoFactory](../components/subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) | [C09 TFWL WAL & Replay](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) | [C10/C11/C12/C13 Rules, Jobs, Alerts & Lakehouse](../components/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [C15/C20 Apple Silicon & Chaos](../components/subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) | [C18/C19 Crypto & Flatten](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) | [C21 FIFO, 112A & CA Pack](../components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)
