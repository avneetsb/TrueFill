# C13 — Real-Time & Medallion Lakehouse Data Pipeline

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C13` |
| **Build Phase** | Phase 1 |
| **Primary Crates** | `crates/tf-lakehouse` |
| **Helper Modules** | `tf_lakehouse::{bronze, silver, gold, bars, dq, asof_pit, datafusion, snapshot_hash, connectors, backup}` |
| **Service Binary (`tf-*`)** | `tf-market-ingestor` (`services/market-ingestor`), `tf-event-worker` (`services/event-worker`), `tf-api-gateway` (`services/api-gateway`) |
| **Docker Container / macOS `launchd` Daemon** | Native macOS P-core `com.truefill.market-ingestor` (`QOS_CLASS_USER_INTERACTIVE`) + Docker `truefill-event-worker`, `truefill-nats` (`nats:2.15-alpine`), `truefill-db` (`PostgreSQL 17` + `pg_duckdb`), `truefill-egress` (`envoyproxy/envoy:v1.40.0`) |
| **SeaORM Migration ID(s)** | `m0009_tf_c13_lakehouse_catalog.rs` (`crates/app-migrations`, anchored at `FACTORY_ANCHOR`; 5 tables: `lakehouse_partitions`, `lakehouse_snapshots`, `lakehouse_snapshot_files`, `data_quality_issues`, `offsite_restore_drills`) |
| **Lint Policy** | `100% #![forbid(unsafe_code)]`; zero `.unwrap()` / `.expect()` / `panic!` / `unimplemented!` / `await_holding_lock` / `exit` / `dbg_macro` via `[lints] workspace = true` (`16 KiB` page-aligned allocation delegated strictly to safe `tf_compute::PageAlignedAllocator` over quarantined `tf-sys-apple`; enforced by `crates/arch-tests`) |
| **Profitability Pillar** | Primary: **(B) Execution, Cost & Tax Leakage Reduction** \| Secondary: **(A) Alpha Generation** ([Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Governing Cross-Cutting Specs** | [Performance & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) \| [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) \| [Async Eventing & External Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) |
| **Deep Recursive Sub-Spec** | [C10 / C11 / C12 / C13 Sub-Spec — Rules, Jobs, Alerts & Lakehouse Spec](subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) \| [SUB-C22 — Screener Scoring, Storage & Portable Sync](subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md) \| [C01/C13 Segregated WS Lanes & Top-20 Storage Budget (`ADR-C13-07`)](subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md) |
| **Implementation Plan & Beads** | [P1 — C13 Lakehouse & Updaters](../implementation_plan/phase1/P1_f6_f7_c13_lakehouse_and_updaters.md) (`tf-p1-f6..f7`) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Scaffold Reuse** | `truefill-nats` (`NATS 2.15` Core + JetStream), `Apache Arrow` / `Parquet` (`Zstd`), `Apache DataFusion`, `app-storage` (`rclone crypt`), `app-pools`, `app-secrets`, `app-events`, `app-migrations`, `truefill-db` (`PostgreSQL 17` + `pg_duckdb`), `truefill-redis` (`Valkey 8.1`), `truefill-openbao`, `truefill-prometheus` |
| **Upstream Deps** | [C01 Broker Gateway](C01_broker_gateway_market_data.md), [C10 Market Rules](C10_bitemporal_market_rules_ledger.md), [C11 Jobs](C11_resumable_job_workflow_engine.md), [C22 Screener](C22_autonomous_instrument_screener.md) (`ActiveUniverseSnapshot` tiering) |
| **Downstream Users** | [C02 OMS Sim](C02_oms_l5_simulator.md), [C03 RMS (SPAN)](C03_indian_rms_span_charges.md), [C04 Strategies](C04_automated_strategy_discovery.md), [C05 ML](C05_strategy_ml_runtime_management.md), [C06 Regime](C06_market_regime_engine.md), [C08 Ledger](C08_decision_ledger_post_exit_rl.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C10 Rules](C10_bitemporal_market_rules_ledger.md), [C14 Registry](C14_permutation_search_registry.md), [C15 Apple Silicon](C15_apple_silicon_compute_engine.md), [C22 Screener](C22_autonomous_instrument_screener.md), [C23 Data Analytics](C23_data_analytics_and_readiness.md) (consumes Parquet manifests/footers & `Float16` clip counters) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Plain-English Problem Statement
Capturing multi-year [L5 Orderbook Depth](../GLOSSARY.md) across full Indian equity, index option, and commodity chains (NSE, BSE, NFO, BFO, and MCX) produces **tens to hundreds of billions of rows**. Storing tick data inside PostgreSQL alone bloats disk space, slows analytical scans to a crawl, and adds dangerous disk-I/O contention during live trading. Conversely, storing unvalidated raw files leads to silent research corruption: crossed orderbooks, circuit-band glitches, duplicate ticks from backfills, and **look-ahead bias** when quarterly earnings or end-of-day FII/DII figures leak into earlier intraday bars.

**C13 is TrueFill's high-speed streaming bus and [Medallion Lakehouse](../GLOSSARY.md) (Bronze -> Silver -> Gold).** It solves four foundational data problems:

1. **Zero-Backpressure Live Streaming:** Fan out `TickL5` events from [C01](C01_broker_gateway_market_data.md) to [C09 Kernel](C09_unified_deterministic_kernel.md) over NATS Core in `< 1 ms` so slow UI tabs, disk flushes, or Parquet compactions can **never** stall live order execution.
2. **Lossless Immutable Archive (Bronze -> Silver -> Gold):** Preserve raw broker binary frames (compressed with `3 × 112 KiB` `zstd 0.13` trained wire-format dictionaries for `Dhan`, `Zerodha`, and `Fyers`) and raw NSE/BSE/MCX exchange files untouched in **Bronze** (`host_probe`-scaled local retention: `7d` `<= 300 GB`, `14d` `301–600 GB`, `30d` `> 600 GB`), clean/deduplicate/encode into columnar **Silver** **`CompactL5Codec` (`ticks_l5_compact_v2`)** Apache Parquet (`~5.80 B/row`, `~44×` vs `256 B` in-memory `TickL5` under `ZSTD(9)` hot / `ZSTD(15)` cold; Tier-A retains lossless L5 permanently while Tier-B rolls `> 180d` L5 into lossless **`CompactL1Summary` (`~1.9 B/row`)** nightly at `02:30 IST`; zero materialized synthetic L5 ticks on disk), and build virtualized point-in-time **Gold** snapshots (`option_chains`, `regime_vectors`, `rl_trajectories` — trivial rolling indicators recomputed on-the-fly in `< 15 ms/year` with `0 B` on disk, bounded non-monetary analytics/Greeks stored in `Float16` + `BYTE_STREAM_SPLIT` + `ZSTD(15)`, all monetary/price/strike/GEX columns strictly `Int64` paise / `Price(i64)`) queried directly via embedded **Apache DataFusion**.
3. **Hard Data Quality & Anti-Leakage Gates:** Quarantine crossed books, non-monotonic volumes, and out-of-band spikes automatically; enforce `>= 99.5%` session coverage with auto-backfill (`synth_gap_descriptors` + 1m anchors reconstructed on-the-fly in memory/Metal); and guarantee `available_at_ts <= event_ts` on every non-tick `ASOF JOIN`.
4. **Cryptographic Dataset Reproducibility & Zero-Lock-In Portable Vault:** Seal every dataset slice with a Blake3 Merkle `dataset_snapshot_hash` (pinned to [C10](C10_bitemporal_market_rules_ledger.md)'s `rules_snapshot_hash`) and sync encrypted partitions through pluggable **`StorageRemoteProfile`** remotes for offline single-host portability (`tf-cli portable export` / `tf-cli portable import`): Tier-0 encrypted USB-C vault (`/Volumes/TrueFillVault`, `usb_vault_crypt`) + optional Tier-1 cloud remote (`gdrive_ultra_crypt`, Google AI Ultra 20 TB — zero lock-in, 1-command **`tf-cli archive migrate-off-gdrive`**).

### 1.2 User Personas & Stories
| Persona | User Story | Explicit Acceptance Outcome |
|---|---|---|
| **Live Trader** | During an expiry-day burst of `250_000` ticks/sec, I want disk writes and UI WebSockets to never add jitter to [C09 Kernel](C09_unified_deterministic_kernel.md). | NATS Core delivers ticks to C09 in `< 1 ms` p99 with zero disk `fsync` on the live hot path; slow UI clients conflate independently without affecting C09 or Bronze capture. |
| **Quant Researcher** | I want to query a full trading day of NIFTY option-chain L5 ticks in under half a second and guarantee my backtest uses zero future fundamental data. | Embedded DataFusion scans a full NIFTY option-chain day from local NVMe in `< 500 ms` via partition pruning + Bloom/min-max pushdown, and PIT `ASOF JOIN` validators reject any `available_at_ts > event_ts` row. |
| **Data Engineer / Operator** | If we discover a broker binary decoding bug three months from now, I want to re-parse the raw untouched packets without losing a single historical tick. | Immutable Bronze `.bin.zst` archives rebuild bit-identical Silver Parquet partitions cleanly, verified by SHA-256/Blake3 partition checksums. |
| **Audit / Reproducibility Reviewer** | When [C18](C18_lifecycle_broker_approval_gates.md) evaluates a Promotion Certificate, I want cryptographic proof of the exact dataset and market rules used in backtesting. | Every experiment pins a 64-character Blake3 Merkle `dataset_snapshot_hash` recorded in `lakehouse_snapshots` binding every Parquet partition and C10 `rules_snapshot_hash`. |

### 1.3 Success KPIs
| KPI | Measurement Method | Target |
|---|---|---|
| Hot-path tick fan-out latency (`C01 -> C09`) | Prometheus histogram `tf_c13_nats_fanout_us` | `< 1_000 µs` (`< 1 ms`) p99 |
| Single-day full NIFTY option chain L5 scan | DataFusion benchmark on local NVMe SSD | `< 500 ms` |
| Parquet storage compression ratio | Compacted `CompactL5Codec` (`ticks_l5_compact_v2`) `ZSTD(9)` hot / `ZSTD(15)` cold vs `256 B` `TickL5` | `~44×` (`~5.8 B/row`, lossless with `FLAG_SUBTICK_EXACT = 0x0020`) |
| Daily tick coverage SLA across active C10 sessions | EOD `DQ-07` bucket audit across Tier-1 contracts | `>= 99.5%` real+hist (`>= 99.9%` post-backfill) |
| Silent look-ahead leakage rows in Gold tables | Mandatory PIT assertion on every Gold build | `0` |
| Offsite `rclone crypt` backup verification | Daily checksum check + weekly Sunday restore drill | `100%` verified |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Per [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), **C13** anchors **Pillar (B) Execution, Cost & Tax Leakage Reduction** and **Pillar (A) Alpha Generation** while keeping active weekday operator time **`<= 15 min/day`**:

1. **Zero Phantom Alpha & Lookahead Immunity:** Inline `DQ-01..06` quarantine, EOD `DQ-07` (`>= 99.5%` real+hist coverage SLA), strict provenance precedence (`1 > 2 > 3 > 4`), and hard PIT `ASOF JOIN` (`CHECK (pit_leak_count = 0)`) prevent crossed-book spikes and future FII-DII/earnings data from creating fake backtest winners that bleed live capital (`-₹1,00,000` to `-₹2,50,000` avoided per false-positive deployment).
2. **Workstation Speed at `$0` Cloud OLAP Rent (`ADR-C13-07` — Honest Top-20 Intraday Storage Budget):** Live capture covers **`<= 52` active Top-20 conviction symbols** (`20` Zerodha EQ MIS `~3.2 GB/yr` + `4` Dhan Index Chains `~7.0 GB/yr` + `16` Dhan Stock F&O `~2.4 GB/yr` + `12` Fyers MCX `~2.4 GB/yr`) = **`~15.0 GB/yr` live capture (`~42–60 MB/trading day`, zero CAS/overnight ticks stored)**, plus `~14.0 GB` **`2021–2024` cold 1m OHLCV + Bhavcopy + EOD OI** (`~3.5 GB/yr × 4`, on-the-fly Black-76 L5 synthesis = `0 GB` pre-expanded synthetic ticks) = **`~29 GB` 5-yr bootstrap** (**`<= 45 GB` local active ceiling on a `256 GB` SSD**; `< 25 MB` 5-yr rules corpus; `< 120 MB/yr` permanent PG metadata; virtualized Gold features = `0 GB` permanent). *(Supersedes prior `ADR-C13-06` `~14 GB/yr` / `ADR-C13-05` `~20 GB/yr` `12 Tier-A` model.)* See [SUB-C01-LANES-STORAGE-V2](subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md).
3. **Zero-Babysitting Nightly Automation & Zero Cloud Lock-In (`<= 15 min/day` Ops):** Dual-plane NATS Core (`< 1 ms`) isolates live execution from disk flushes and slow browser tabs; [C11](C11_resumable_job_workflow_engine.md) Lane 2 runs exchange connectors (`16:15 IST`), nightly `ZSTD(9)` compaction (`17:00 IST`), `02:00 IST` pluggable `StorageRemoteProfile` sync (`usb_vault_crypt`, optional `gdrive_ultra_crypt`), `02:30 IST` Bronze `7d`/`14d`/`30d` prune, `ZSTD(15)` cold compaction & **Tier-B `> 180d` `CompactL1Summary` aging**, weekly `90d` PG cold Parquet offload (keeping active PG `< 2.5 GB`; `C21` tax permanently online `< 50 MB/yr`), and Sunday `03:30 IST` automated restore drills.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements

#### `FR-C13-01` — Three-Layer Medallion Layout, File Naming & Parquet Encodings
- **Inputs:** `TickL5` streams from [C01](C01_broker_gateway_market_data.md), raw broker frames, raw exchange files, and computed Gold frames.
- **Exact NVMe Directory Structure & File Naming (`TF_C13_LAKEHOUSE_ROOT`, default `/var/lib/truefill/lakehouse`):**
  - **Bronze (Immutable Raw Landing, `3 × 112 KiB` `zstd 0.13` Dicts):**
    - `bronze/broker_ws/broker={dhan|zerodha|fyers}/date={YYYY-MM-DD}/hour={HH}/raw_{start_ts_ns}_{seq:06}.bin.zst`
      - Binary frame format before **`ZSTD(level=3)` + per-broker `112 KiB` trained wire-format dictionary (`3` dicts total: `Dhan`, `Zerodha`, `Fyers`)** compression: `[recv_ts_ns: i64 LE][broker_id: u8][socket_id: u8][payload_len: u32 LE][raw_payload_bytes]`.
      - Continuous `host_probe`-scaled local Bronze retention: **`7d` (`usable_free_disk_gb <= 300`)**, **`14d` (`301–600 GB`)**, **`30d` (`> 600 GB`)**, pruned only after `offsite_verified_at IS NOT NULL`.
    - `bronze/broker_rest/broker={id}/endpoint={orders|positions|candles|master}/date={YYYY-MM-DD}/resp_{ts_ns}_{req_id}.json.zst`
    - `bronze/exchange_files/exchange={NSE|BSE|MCX}/feed={bhavcopy_cm|bhavcopy_fo|span_xml|mwpl_ban|fii_dii|vix|corp_actions|holidays|fundamentals}/date={YYYY-MM-DD}/{orig_filename}.zst`
  - **Silver (Validated Lossless `CompactL5Codec` v2 + Tier-B `> 180d` `CompactL1Summary` Parquet — `~15.0 GB/yr` live capture under `ADR-C13-07`; prior `~17.2 GB/yr` superseded):**
    - Intraday micro-batches: `silver/ticks_l5_compact_v2/tier={A|B}/exchange={EX}/underlying={SYM}/date={YYYY-MM-DD}/segment={SEG}/part-{batch_seq:05}-{blake3_8}.parquet`
    - Nightly compacted sealed files: `silver/ticks_l5_compact_v2/tier={A|B}/exchange={EX}/underlying={SYM}/date={YYYY-MM-DD}/segment={SEG}/compact-{shard:03}-{blake3_8}.parquet` (globally sorted by `(instrument_key ASC, exchange_ts_ns ASC, seq_no ASC)`).
    - **Top-20 Intraday Live vs Prior Tier-A/B Model (`ADR-C13-07`, supersedes `ADR-C13-05`/`ADR-C13-06` `12 Tier-A` phrasing):** Active live capture covers `<= 52` Top-20 conviction intraday MIS instruments (`20` Zerodha EQ `~3.2 GB/yr` + `4` Dhan Index Chains `~7.0 GB/yr` + `16` Dhan Stock F&O `~2.4 GB/yr` + `12` Fyers MCX `~2.4 GB/yr` = **`~15.0 GB/yr`**, `~42–60 MB/trading day`, **zero CAS/overnight ticks stored**). Prior `12 Tier-A / 30 Tier-B` retention mechanics remain available as tiered fallback rules: core active contracts keep **100% bit-exact lossless `CompactL5Codec v2` (`5.80 B/row`) permanently**, while secondary watchlist backups roll `> 180d` L5 into lossless **`CompactL1Summary` (`~1.9 B/row`: BBO + 5-level bid/ask imbalance + spread + volume/OI)** nightly at `02:30 IST` via atomic `_staging/` rewrite + BLAKE3/row-count verification + PG commit **before** deleting source L5 (blocked while any promotion backtest or C14/C18 snapshot holds a pin).
    - **Synthetic Gap Descriptors (Zero Materialized `FULL_SYNTH`/`BACKFILL_SYNTH` L5 Ticks on Disk!):** `silver/synth_gap_descriptors/exchange={EX}/underlying={SYM}/date={YYYY-MM-DD}/gaps-{blake3_8}.parquet` + compact 1m OHLCV+OI+IV anchors. Synthetic L5 ticks are reconstructed deterministically on-the-fly in memory/Metal via `ChaCha8Rng` + Black-76 + SVI during replay.
    - Deterministic resampled bars (`TIER_C_1M_BARS` + derived): `silver/bars/bar_type={time_1s|time_1m|time_5m|time_15m|time_1h|vol_50k|trade_tick_1000|range_50}/exchange={EX}/underlying={SYM}/date={YYYY-MM-DD}/part-{shard:03}-{blake3_8}.parquet`
    - Normalized exchange reference tables: `silver/exchange_ref/feed={bhavcopy|fii_dii|vix|fundamentals}/year={YYYY}/part-{month:02}-{blake3_8}.parquet`
  - **PG Cold Parquet Offload (`90d` default / active PG `< 2.5 GB`):** `gold/platform_ops/{table}/year={YYYY}/month={MM}/offload-{blake3_8}.parquet` (terminal operational/telemetry/job rows offloaded by C11 weekly DAG; **`C21` tax tables stay permanently online, `< 50 MB/yr`**).
  - **Gold (Consumer-Ready Snapshots — `0 GB` permanent rolling features via virtualization; prior `~2.8 GB/yr` / `~2.0 GB/yr` superseded):**
    - **Virtualized Rolling Indicators (`0 B` on Disk):** Trivial rolling indicators (`EMA`, `RSI`, `ATR`, `VWAP`, `MACD`, `SuperTrend`, `Bollinger`) are **no longer materialized** in `gold/features/` — they recompute on-the-fly in RAM / Metal GPU via DataFusion + `tf-compute` in **`< 15 ms/year`**.
    - **Materialized Expensive/Non-Recomputable Snapshots Only:**
      - `gold/option_chains/underlying={SYM}/date={YYYY-MM-DD}/chain-{blake3_8}.parquet` (`1s` cadence for Tier-A / `1m` cadence for Tier-B; Greeks in `Float16` + `BYTE_STREAM_SPLIT` + `ZSTD(15)`)
      - `gold/features/schema={feature_schema_hash}/underlying={SYM}/date={YYYY-MM-DD}/feat-{blake3_8}.parquet` *(non-trivial ML / normalized feature snapshots only; zero trivial rolling indicators)*
      - `gold/regime_vectors/underlying={SYM}/year={YYYY}/regime-{month:02}-{blake3_8}.parquet`
      - `gold/rl_trajectories/strategy={strategy_id}/date={YYYY-MM-DD}/traj-{blake3_8}.parquet`
    - **`Float16` Non-Monetary Precision Boundary (`ARCH-02` Untouched):** Bounded non-monetary analytics/Greeks/ratios/normalized ML features (`iv`, `delta`, `gamma`, `vega_1pct`, `theta_day`, `rho_1pct`, `obi_l5_*`, `real_tick_ratio`, `svi_residual_iv`) store as **`Float16` (`2 B` + `BYTE_STREAM_SPLIT` + `ZSTD(15)`)**, `<= 0.0005` relative error, with finite saturation clamping to **`±65504.0`** (rejecting `NaN` prior to write). **ALL monetary/price/strike/GEX/cash/tax columns remain strictly lossless `Int64` paise / `Price(i64)` (`ARCH-02` untouched).**
  - **Staging & Quarantine:**
    - `_staging/{uuid}.parquet.tmp` (every Parquet write completes in `_staging/`, calls `fsync`, validates footer, and atomically `rename()`s into target directory; orphan `*.tmp` files are deleted on boot).
    - `_quarantine/date={YYYY-MM-DD}/reason={crossed_book|zero_price|circuit_breach|depth_order|volume_regress|ts_skew}/bad_{seq:05}.parquet`.
- **Exact Parquet Physical Encoding Rules:**
  - **Exact `CompactL5Codec` (`ticks_l5_compact_v2`) Lossless Encoding (`256 B` -> `~5.8 B/row`, `~44×`):**
    - Tick-quantized delta prices (`(px - prev_px) / tick_size_1e4`), unsigned spread ladders relative to `bid_px_0`/`ask_px_0`, and lot-multiple quantities (`qty / lot_size`) encoded via `DELTA_BINARY_PACKED`; low-cardinality IDs/enums via `RLE_DICTIONARY`.
    - **100% Bit-Exact Escape (`FLAG_SUBTICK_EXACT = 0x0020`):** Any sub-tick price or non-lot-multiple qty sets `FLAG_SUBTICK_EXACT` in `TickL5.flags` and writes exact sideband residual delta columns so decode reproduces the exact `256 B` in-memory `TickL5` bit-for-bit.
  - Compression codec: **`ZSTD(level=3)`** for intraday hot micro-batches (`TF_C13_PARQUET_HOT_ZSTD_LEVEL = 3`); **`ZSTD(level=9)`** for warm nightly compacted files (`TF_C13_PARQUET_COLD_ZSTD_LEVEL = 9`); **`ZSTD(level=15)`** for cold archives (`> 30d`, `TF_C13_PARQUET_ARCHIVE_ZSTD_LEVEL = 15`), Tier-B `> 180d` `CompactL1Summary` rollups, and Gold `Float16` columns (**`BYTE_STREAM_SPLIT` + `ZSTD(15)`**).
  - Target row-group size: **`128 MiB` (`134_217_728` bytes) OR `500_000` rows** (whichever boundary is reached first), Parquet DataPage v2 (`1 MiB` page size), Bloom filter on `instrument_key` (`fpp = 0.01`), and column page-level min/max statistics enabled on `instrument_key`, `exchange_ts_ns`, and `ltp`.

#### `FR-C13-02` — Zero-Backpressure NATS Streaming, JetStream Config & Conflation Policy
- **Inputs:** Consolidated `TickL5` (`tf.ticks.l5.*`), bars (`tf.bars.*`), Greeks (`tf.greeks.*`), and broker execution updates (`tf.broker.updates.*`).
- **Processing Logic:**
  1. **Hot Path (NATS Core — Zero Disk Sync):** Publish `TickL5` on `tf.ticks.l5.{exchange}.{underlying}.{instrument_key}` so [C09](C09_unified_deterministic_kernel.md) receives frames directly in memory (`pending_msgs_limit = 65_536`, `pending_bytes_limit = 64 MiB`).
  2. **JetStream Stream Configuration:**

| Stream Name | Subjects | Retention / Storage | `max_age` | `max_bytes` | `discard` Policy | `duplicate_window` |
|---|---|---|---|---|---|---|
| `TF_TICKS_LIVE` | `tf.ticks.l5.>` | `Limits` / `File` | `4 h` | `8 GiB` | `DiscardOld` | `2 min` |
| `TF_BARS_AND_GREEKS` | `tf.bars.>`, `tf.greeks.>` | `Limits` / `File` | `24 h` | `2 GiB` | `DiscardOld` | `2 min` |
| `TF_BROKER_EVENTS` | `tf.broker.updates.>`, `tf.broker.health.>` | `Limits` / `File` | `7 d` | `1 GiB` | **`DiscardNew`** (never silently drop fills!) | `5 min` |

  3. **Slow-Consumer Isolation & Conflation:**
     - *Tier 1 Consumers (`C09 trading-engine`, `Bronze writer`, `Silver micro-batcher`):* Dedicated unthrottled subscriptions. Bronze buffers JetStream `TF_TICKS_LIVE` messages inside generic **`WritePool<PendingEvent>`** (`PendingEvent { payload, ack_handle }`, scaffold seam **`S7`**), calling `ack_handle.ack()` **only after** `_staging/*.tmp` `sync_all()`, atomic `rename()` into `bronze/.../*.bin.zst`, and `lakehouse_partitions` PostgreSQL commit all succeed (eliminating pre-commit ACK data loss). If the Bronze disk writer ring reaches `80%` of `TF_C13_BRONZE_RING_CAP` (`131_072` frames, `104_857` occupied), it spills overflow to a lock-free NVMe emergency WAL (`_staging/emergency_spill_*.wal`) and fires C12 `P0` — **never** stalling `market-ingestor` or C09.
     - *Tier 2 Consumers (`UI WS Proxy`, `Dashboards`):* Per-client conflating ring buffer (keyed by `InstrumentKey`, keeping only the newest `TickL5` per `100 ms`), bounded to `1_024` frames with drop-oldest eviction.
  4. **Intraday Micro-Batch Flush:** Flush buffered Silver Arrow `RecordBatch`es to `_staging/` -> `silver/ticks_l5_compact_v2/...` every `TF_C13_MICROBATCH_FLUSH_SEC` (`180 s` = 3 min) OR `TF_C13_MICROBATCH_MAX_ROWS` (`500_000` rows), whichever occurs first.

#### `FR-C13-03` — Deterministic Resampling Rules (Time, Volume, Tick & Range Bars)
- **Inputs:** Sorted, deduplicated Silver `TickL5` stream + [C10](C10_bitemporal_market_rules_ledger.md) session boundaries.
- **Exact Deterministic Resampling Rules:**
  1. **Time Bars (`time_1s`, `time_1m`, `time_5m`, `time_15m`, `time_1h`):**
     - Anchored strictly to C10 `continuous_start_ist` (`09:15:00 IST` for NSE/BSE, `09:00:00 IST` for MCX — NEVER UTC midnight!). For NSE `time_15m`, bars are exactly `[09:15, 09:30), [09:30, 09:45), ..., [15:15, 15:30)` (`25` bars/day).
     - Half-open intervals `[bar_open_ts_ns, bar_close_ts_ns)`. Ticks with `FLAG_PRE_OPEN` (`0x0010`) are excluded from `09:15` continuous bar OHLC.
     - **Empty Bars:** When zero ticks arrive during an active `CONTINUOUS` bucket and `TF_C13_EMIT_EMPTY_BARS = true`, emit a carry-forward bar with `open = high = low = close = vwap = prev_close`, `volume = 0`, `tick_count = 0`, `buy_vol = 0`, `sell_vol = 0`, `obi_l5_mean = prev_obi_l5_close`, `is_empty_bar = true`. Never emit empty bars during holidays or closed hours.
  2. **Volume Bars (`vol_N`, e.g., `vol_50k` where `N = 50_000` qty):**
     - Incremental volume per tick $\Delta v_i = \max(0, \text{volume}_i - \text{volume}_{i-1})$ (using `ltq` on first tick of session). Close bar at `exchange_ts_ns` when cumulative `bar_vol >= N`; carry exact excess `bar_vol - N` deterministically into the next bar. Force-flush partial bar at C10 session close and reset carryover to `0` at next session open.
  3. **Tick Bars (`trade_tick_K` default `K = 1_000`, `quote_tick_K`):**
     - `trade_tick_K` increments only on deduplicated ticks with `ltq > 0`; `quote_tick_K` increments on every depth/trade `TickL5`. Closes on exact `K`-th event; force-flushes at session close.
  4. **Range Bars (`range_R`, e.g., `range_50` = `50` exchange ticks = `50 * tick_size_1e4`):**
     - Tracks running `H = max(H, ltp)` and `L = min(L, ltp)`. Closes deterministically on the first tick where `H - L >= R` (`>=` exact boundary); next bar opens at the immediately subsequent tick. Force-flushes at session close.
  5. **VWAP, OBI & Trade Side Formulas (Integer-Safe & Deterministic):**
     - **Bar VWAP (`i128` accumulator):** $\text{vwap} = \lfloor (\sum_i \text{ltp}_i \cdot \Delta v_i) / (\sum_i \Delta v_i) \rfloor$ if $\sum \Delta v_i > 0$, else `close`.
     - **Depth-5 Order Book Imbalance (`obi_l5`):**
       $$\text{OBI}_{L5}(t) = \frac{\sum_{l=0}^{4} \text{bid\_qty}_l(t) - \sum_{l=0}^{4} \text{ask\_qty}_l(t)}{\max\left(1,\; \sum_{l=0}^{4} \text{bid\_qty}_l(t) + \sum_{l=0}^{4} \text{ask\_qty}_l(t)\right)} \in [-1.0, +1.0]$$
     - **Buy/Sell Volume (Deterministic Lee-Ready Rule):** If `ltp >= ask_px_0` (when `ask_px_0 > 0`) -> `buy_vol += dv`; else if `ltp <= bid_px_0` (when `bid_px_0 > 0`) -> `sell_vol += dv`; else compare `ltp` vs `prev_ltp` (uptick -> buy, downtick -> sell, zero-tick -> retain previous side, defaulting to buy on session's first tick).

#### `FR-C13-04` — Inline & Batch Data Quality Gates & Coverage SLA Loop
- **Inputs:** Every incoming `TickL5` (inline gate) and every daily Silver partition at EOD (batch gate).
- **Exact Numeric Data Quality Rules (`DQ-01..DQ-07`):**
  - `DQ-01` **Crossed / Locked Book:** Quarantine if `bid_px_0 > ask_px_0` (when both `> 0`); flag `FLAG_LOCKED_BOOK` if `bid_px_0 == ask_px_0` during `CONTINUOUS` (permitted during `PRE_OPEN_MATCH`).
  - `DQ-02` **Zero / Negative Price or Orphan Qty:** Quarantine if `ltp <= 0` OR any depth level has `price < 0` OR `(price > 0 AND qty == 0)` OR `(price == 0 AND qty > 0)`.
  - `DQ-03` **Circuit-Band & Single-Tick Jump Guard:** Quarantine if `ltp < c10_lower_band` or `ltp > c10_upper_band` (when C10 circuit band exists) OR unconfirmed single-tick move `|ltp - prev_ltp| / prev_ltp > 0.15` (`15%` for EQ/FUT; `25%` for options `>= ₹20`; `50%` for options `< ₹20`) without peer-broker confirmation within `500 ms`.
  - `DQ-04` **Depth Price Monotonicity:** Verify strictly descending non-zero bids (`bid_px_0 > bid_px_1 > ... > bid_px_4`) and strictly ascending non-zero asks (`ask_px_0 < ask_px_1 < ... < ask_px_4`); quarantine packet on violation.
  - `DQ-05` **Cumulative Volume Monotonicity:** Within a C10 session, require `volume_t >= volume_{t-1}`; tolerate dual-broker out-of-order up to `100 ms` via dedup, else quarantine regressing frame (`volume_regress`).
  - `DQ-06` **Timestamp Skew Check:** Flag/quarantine live ticks where `|recv_ts_ns - exchange_ts_ns| > 5_000_000_000 ns` (`5 s`) and record in `data_quality_issues`.
  - `DQ-07` **Session Coverage SLA (`>= 99.5%`) & Zero-Materialized Synthetic Backfill:** At EOD (`15:45 IST` NSE/BSE; `00:15 IST` MCX), partition C10 `CONTINUOUS` minutes (`375` buckets NSE/BSE; `870`/`895` MCX). Compute `real_coverage_pct = 100.0 * (buckets_with_LIVE_REAL_or_HIST_REAL / total_active_buckets)`. If `real_coverage_pct < TF_C13_COVERAGE_SLA_PCT` (`99.5%`), enqueue [C11](C11_resumable_job_workflow_engine.md) backfill job (`Broker REST historical first -> C01 Black-76 descriptor`): store only real ticks + compact 1m OHLCV+OI+IV anchors + **`synth_gap_descriptors` Parquet** (zero materialized `BACKFILL_SYNTH`/`FULL_SYNTH` L5 rows on disk!) and reconstruct synthetic L5 deterministically on-the-fly in memory/Metal via `ChaCha8Rng` + Black-76 + SVI honoring strict precedence **`LIVE_REAL (1) > HIST_REAL (2) > BACKFILL_SYNTH (3) > FULL_SYNTH (4)`**. Fire C12 `P1` if post-backfill real+hist coverage `< 99.0%` or total coverage `< 99.9%`.

#### `FR-C13-05` — Point-in-Time `ASOF JOIN` (`available_at_ts <= event_ts`) Anti-Leakage Engine
- **Inputs:** Non-tick datasets (Bhavcopy EOD, FII/DII participant OI/cash, India VIX close, quarterly corporate fundamentals, C10 corporate actions, macro releases) ingested by C11 daily connectors.
- **Processing Logic:**
  1. Every non-tick Silver table MUST store both `reference_period_end_ts_ns` (e.g., quarter ended `2026-03-31`) and `available_at_ts_ns` (exact UTC filing/publication timestamp + safety lag `TF_C13_PIT_DEFAULT_LAG_SEC = 60 s` if filing second is unknown; NSE EOD FII/DII flows are stamped `date 19:30:00 IST`, ensuring they are invisible during that day's `09:15–15:30` session).
  2. Gold feature joins MUST execute through `tf_lakehouse::pit_asof_join(left_events, right_ref, max_staleness_ns)`, which selects:
     $$r^* = \arg\max_{r.\text{available\_at\_ts\_ns}} \left\{ r \mid r.\text{entity\_id} = e.\text{entity\_id} \;\wedge\; r.\text{available\_at\_ts\_ns} \le e.\text{exchange\_ts\_ns} \;\wedge\; e.\text{exchange\_ts\_ns} - r.\text{available\_at\_ts\_ns} \le \Delta_{\max} \right\}$$
  3. Post-join hard validator asserts `COUNT(*) WHERE right_available_at_ts_ns > event_ts_ns == 0`. Any non-zero count aborts Gold partition promotion and fires `P1` alert (`DATA_LEAKAGE_BLOCKED`).

#### `FR-C13-06` — Embedded Apache DataFusion Query Facade, `16_384`-Byte Page Alignment & Gold Builders
- **Inputs:** SQL / DataFrame queries from [C02](C02_oms_l5_simulator.md), [C04](C04_automated_strategy_discovery.md), [C05](C05_strategy_ml_runtime_management.md), [C06](C06_market_regime_engine.md), [C08](C08_decision_ledger_post_exit_rl.md), and [C15](C15_apple_silicon_compute_engine.md).
- **Processing Logic:** Register Hive-style partition paths (`exchange=`, `underlying=`, `date=`, `segment=`) in embedded DataFusion with predicate pushdown and late materialization. Allocate all Arrow / Parquet read buffers served to [C15](C15_apple_silicon_compute_engine.md) through C15's **`PageAlignedAllocator`** (`crates/tf-compute/src/page_alloc.rs`), guaranteeing every buffer pointer and capacity aligns strictly to Apple Silicon **`16_384`-byte (16 KiB) VM page boundaries** (`(ptr as usize) % 16_384 == 0 && capacity_bytes % 16_384 == 0`) for zero-copy `MTLDevice::newBufferWithBytesNoCopy(..., MTLResourceStorageModeShared, ...)` Metal GPU reads (`>= 99.5%` zero-copy hit rate). Execute nightly Gold table builders (Black-76 option chains + GEX, versioned feature store, regime vectors, RL trajectories).

#### `FR-C13-07` — Blake3 Merkle `dataset_snapshot_hash` Manifest Algorithm
- **Inputs:** Set of `SEALED` partitions matching a research/training dataset scope + [C10](C10_bitemporal_market_rules_ledger.md) 32-byte `rules_snapshot_hash`.
- **Exact Deterministic Algorithm:**
  1. Query `lakehouse_partitions` for all `SEALED` files matching the scope; sort strictly by UTF-8 byte order on `relative_path ASC`.
  2. Compute each leaf digest:
     `leaf_i = Blake3("TF_SNAP_LEAF_V1\0" || relative_path || "\0" || file_blake3_hex || "\0" || row_count_u64_be || "\0" || min_ts_ns_i64_be || "\0" || max_ts_ns_i64_be)`.
  3. Build a binary Merkle tree bottom-up (duplicating the final node on any odd-length level):
     `parent = Blake3("TF_SNAP_NODE_V1\0" || left_32b || right_32b)`.
  4. Bind C10's 32-byte `rules_snapshot_hash` into the final 32-byte Blake3 root (`[u8; 32]`):
     `dataset_snapshot_hash_bytes = Blake3("TF_SNAP_ROOT_V1\0" || rules_snapshot_hash_hex || "\0" || merkle_root_32b)` (and lowercase 64-char hex alias `dataset_snapshot_hash_hex = hex(dataset_snapshot_hash_bytes)`).
  5. Persist immutable manifest in PostgreSQL `lakehouse_snapshots` (keyed by raw 32-byte `BYTEA` matching [C04](C04_automated_strategy_discovery.md), [C14](C14_permutation_search_registry.md), [C17](C17_autonomous_alpha_loop.md), and [C18](C18_lifecycle_broker_approval_gates.md) 1:1, with indexed `dataset_snapshot_hash_hex` for REST APIs and `sla_certified` / `coverage_pct` for C17 `PRE-C17-01`) and `lakehouse_snapshot_files`.

#### `FR-C13-08` — Zero-Lock-In `StorageRemoteProfile` Encrypted Vault & Automated Restore Verification Protocol
- **Inputs:** Nightly C11 Lane 2 job (`02:00 IST`) after compaction seals partitions, plus `02:30 IST` Bronze prune & `ZSTD(15)` cold compaction DAG.
- **Exact Pluggable Remote Hierarchy (`StorageRemoteProfile` — Zero Cloud Lock-In):**
  - **Tier-0 Encrypted USB-C Portable Vault (`usb_vault_crypt`):** `rclone crypt` mount at `/Volumes/TrueFillVault` for offline sovereign backup and **`tf-cli portable export` / `tf-cli portable import`** single-host switching.
  - **Tier-1 Optional Cloud Remote (`gdrive_ultra_crypt`):** Google AI Ultra 20 TB via `rclone crypt` is **strictly optional** and pluggable; switching away uses the 1-command migration tool **`tf-cli archive migrate-off-gdrive`** with zero schema or manifest changes.
- **Exact Protocol:**
  1. Generate signed daily manifest `manifests/date={YYYY-MM-DD}/manifest.json` + `.sha256` listing every `SEALED` file's Blake3 and SHA-256 digests.
  2. Execute `rclone copy --checksum --transfers 4 --bwlimit 25M --retries 3 --low-level-retries 10 <local_dir> <active_remote_profile:truefill-lakehouse/...>` using `rclone crypt` client-side encryption (keys fetched strictly from OpenBao KV v2 logical path `secret/truefill/c13/rclone_crypt`, HTTP API `secret/data/truefill/c13/rclone_crypt`).
  3. **Daily Verification:** Run `rclone check --one-way` over `100%` of newly uploaded files plus `rclone check --download` on a deterministic `10%` sample; update `offsite_verified_at = now()` on pass.
  4. **Weekly Sunday Restore Drill (`03:30 IST`):** Download one random sealed partition from the active remote profile into `_restore_verify/`, decrypt, verify Parquet footer + exact row count + Blake3 hash against `lakehouse_partitions`, delete `_restore_verify/`, and record audit pass (fire `P0` on any mismatch).
  5. **Host-Scaled Local Bronze Pruning Rule:** Eligible for Bronze partitions older than `TF_C13_BRONZE_LOCAL_RETENTION_DAYS` (`host_probe` default: **`7d` `<= 300 GB`**, **`14d` `301–600 GB`**, **`30d` `> 600 GB`**) when `offsite_verified_at IS NOT NULL` (accelerated when NVMe free space `< TF_C13_NVME_WARN_FREE_PCT` `20%`, triggering C12 `P1` **`DISK_CAP_WARNING`**). Cold Silver (`> 30d`) re-compacts to `ZSTD(15)` and offloads cleanly when local budget tightens.

### 2.2 Non-Functional Requirements & SLA Table
| ID | Metric | Target SLA | Verification Method |
|---|---|---|---|
| `NFR-C13-01` | NATS Core hot tick fan-out (`C01 -> C09`) | `< 1 ms` p99 (`< 150 µs` p50) | End-to-end timestamp delta histogram |
| `NFR-C13-02` | Parquet compression ratio (`CompactL5Codec` v2 Silver) | `~44×` (`~5.8 B/row` under `ZSTD(9)` hot / `ZSTD(15)` cold vs `256 B` `TickL5`) | Daily partition size telemetry vs raw `TickL5` bytes |
| `NFR-C13-03` | Full-day NIFTY option chain L5 scan (DataFusion NVMe) | `< 500 ms` cold / `< 120 ms` OS-cached | Criterion/DataFusion benchmark on ~15M rows |
| `NFR-C13-04` | Nightly compaction throughput | `>= 2_000_000` ticks/sec per core | Nightly C11 job duration telemetry |
| `NFR-C13-05` | Corrupt Parquet files left after `SIGKILL` | `0` files (atomic `_staging` rename + `fsync`) | [C20](C20_chaos_verification_harness.md) `kill -9` mid-flush drill |
| `NFR-C13-06` | PIT anti-leakage violations in Gold | `0` rows | Mandatory post-join assertion + unit suite |
| `NFR-C13-07` | Offsite backup & weekly restore verification | `100%` SHA-256 / Blake3 match | Automated Sunday restore job audit |

### 2.3 Configuration & Tuning Reference
| Key Name | Type | Default | Unit | Valid Range | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `TF_C13_LAKEHOUSE_ROOT` | `PathBuf` | `/var/lib/truefill/lakehouse` | path | Writable NVMe mount | Boot fails if missing, read-only, or `< 15%` free space. |
| `TF_C13_MICROBATCH_FLUSH_SEC` | `u64` | `180` | seconds | `[30..600]` | Flushes intraday Silver Arrow batch every `val` s or when max rows hit. |
| `TF_C13_MICROBATCH_MAX_ROWS` | `usize` | `500_000` | rows | `[50_000..2_000_000]` | Triggers immediate atomic Parquet write when buffer reaches `>= val`. |
| `TF_C13_ROW_GROUP_TARGET_BYTES` | `usize` | `134_217_728` | bytes | `[16 MiB..512 MiB]` | Nightly compactor cuts row groups at `128 MiB` or `500_000` rows (first hit). |
| `TF_C13_ROW_GROUP_MAX_ROWS` | `usize` | `500_000` | rows | `[50_000..2_000_000]` | Hard upper row count per Parquet row group for min/max pushdown granularity. |
| `TF_C13_PARQUET_HOT_ZSTD_LEVEL` | `i32` | `3` | Zstd level | `[1..6]` | Used on intraday micro-batch flushes to minimize CPU during market hours. |
| `TF_C13_PARQUET_COLD_ZSTD_LEVEL` | `i32` | `9` | Zstd level | `[5..15]` | Used during nightly warm compaction for `CompactL5Codec` v2 (`~44×`, `~5.8 B/row`). |
| `TF_C13_PARQUET_ARCHIVE_ZSTD_LEVEL` | `i32` | `15` | Zstd level | `[9..19]` | Used by `02:30 IST` cold compaction DAG for partitions `> 30d`. |
| `TF_C13_BRONZE_RING_CAP` | `usize` | `131_072` | frames | `[16_384..1_048_576]` | At `80%` full (`104_857`), spills to NVMe emergency WAL + fires C12 `P0`. |
| `TF_C13_COVERAGE_SLA_PCT` | `f64` | `99.5` | percent | `[90.0..100.0]` | EOD real+hist coverage `< val` auto-enqueues C11 backfill job. |
| `TF_C13_EMIT_EMPTY_BARS` | `bool` | `true` | flag | `{true, false}` | `true` emits zero-volume carry-forward bars during active C10 `CONTINUOUS` minutes. |
| `TF_C13_PIT_DEFAULT_LAG_SEC` | `u64` | `60` | seconds | `[0..3600]` | Added to `available_at_ts` when external source only provides minute precision. |
| `TF_C13_NVME_WARN_FREE_PCT` | `f64` | `20.0` | percent | `[10.0..40.0]` | Free SSD `< val` triggers `DISK_CAP_WARNING` (`P1`) and permits pruning verified Bronze (`7d`/`14d`/`30d` per `host_probe`). |
| `TF_C13_NVME_CRITICAL_FREE_PCT` | `f64` | `15.0` | percent | `[5.0..25.0]` | Free SSD `< val` pauses C11 Lane 3 research and fires `P0` alert to protect WAL/PG. |
| `TF_C13_TIER_B_L5_RETENTION_DAYS` | `u32` | `180` | days | `[30..730]` | Nightly `02:30 IST` rolls unpinned Tier-B L5 `> val` days into lossless `CompactL1Summary` (`~1.9 B/row`), keeping `1s`/`1m` OHLCV intact. |
| `TF_C13_GOLD_FLOAT16_MAX_MAG` | `f32` | `65504.0` | scalar | `[65504.0..65504.0]` | Saturates extreme near-expiry non-monetary Greeks (`gamma`/`theta_day`/`vega_1pct`) safely to `±65504.0` (never `Inf`/`NaN`); monetary `Int64` columns untouched. |
| `TF_C13_BRONZE_LOCAL_RETENTION_DAYS` | `u32` | `auto` | days | `[3..365]` | `host_probe` default: `7d` (`<= 300 GB`), `14d` (`301–600 GB`), `30d` (`> 600 GB`); never pruned without `offsite_verified_at`. |
| `TF_C13_STORAGE_REMOTE_PROFILE` | `enum` | `usb_vault_crypt` | profile | `{usb_vault_crypt, gdrive_ultra_crypt}` | Pluggable zero-lock-in vault backend for offline portable switching; `gdrive_ultra_crypt` optional (`tf-cli archive migrate-off-gdrive`). |
| `TF_C13_RCLONE_BWLIMIT_MBPS` | `u32` | `25` | MiB/s | `[5..500]` | Caps nightly `rclone copy` upload bandwidth (`--bwlimit {val}M`). |

---

## 3. Out of Scope

| Excluded Responsibility | Owning Component | Boundary Contract |
|---|---|---|
| Broker WebSocket authentication, binary packet decoding, multi-broker dedup, Black-76 backfill math | [C01 Broker Gateway](C01_broker_gateway_market_data.md) | C01 delivers raw frames + normalized `TickL5` over NATS; C13 stores, compacts, and queries them. |
| Interpreting bi-temporal market holidays, lot sizes, corporate actions, and statutory fee schedules | [C10 Bi-Temporal Market Rules](C10_bitemporal_market_rules_ledger.md) | C13 connectors archive raw exchange files to Bronze and pass parsed payloads to C10; C13 reads C10 session windows and `rules_snapshot_hash`. |
| Defining alpha strategy indicators, AST formulas, or ML model architectures | [C04 Strategy Discovery](C04_automated_strategy_discovery.md), [C05 Strategy ML](C05_strategy_ml_runtime_management.md) | C04/C05 supply deterministic feature builders; C13 enforces PIT `ASOF JOIN` and persists versioned Gold tables. |
| Running Metal GPU / AMX / NEON compute kernels | [C15 Apple Silicon Compute](C15_apple_silicon_compute_engine.md) | C13 serves zero-copy `mmap` Arrow buffers straight into C15 Unified Memory. |
| Scheduling compaction, backfill, connector, and backup DAGs | [C11 Resumable Job Engine](C11_resumable_job_workflow_engine.md) | C13 exposes idempotent checkpointable job handlers invoked by C11 Lanes 1–2. |

---

## 4. Assumptions & Verified Preconditions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Precondition | Verification Mechanism & Cadence | Deterministic Fallback if Violated |
|---|---|---|---|
| `PRE-C13-01` | Local NVMe mount (`TF_C13_LAKEHOUSE_ROOT`) is writable and has `>= 15%` free disk space. | Startup write-probe (`_staging/.probe`) + `60 s` `statvfs` check. | `< 20%`: fire `P1` + trigger verified Bronze prune check; `< 15%`: pause C11 Lane 3 + fire `P0` alert to protect Postgres & WAL. |
| `PRE-C13-02` | NATS JetStream streams (`TF_TICKS_LIVE`, `TF_BARS_AND_GREEKS`, `TF_BROKER_EVENTS`) exist with exact retention & discard policies. | Startup idempotent stream reconciliation via `async-nats::jetstream::get_or_create_stream`. | Auto-create missing streams; abort boot if `TF_BROKER_EVENTS` cannot enforce `DiscardNew`. |
| `PRE-C13-03` | Orphan `*.parquet.tmp` staging files from prior crashes are absent before serving scans. | Startup sweep of `_staging/` deleting all unrenamed `.tmp` files and verifying any `_staging/emergency_spill_*.wal` is replayed to Bronze. | Log warning + replay emergency WAL into Bronze before marking pipeline `Ready`. |
| `PRE-C13-04` | OpenBao holds `rclone crypt` encryption keys (`secret/truefill/c13/rclone_crypt`, KV v2 API `secret/data/truefill/c13/rclone_crypt`). | Checked nightly prior to `02:00 IST` offsite sync job. | Abort offsite upload (never upload unencrypted data!), fire `P1` alert, and block local Bronze retention pruning. |
| `PRE-C13-05` | Exchange connector CSV/XML schemas match registered parser version. | Strict header-column signature verification before transforming Bronze -> Silver/C10. | Raw file remains safely archived in Bronze; abort Silver transform without partial writes and fire `P1` alert (`SCHEMA_DRIFT`). |

---

## 5. Omissions & Planned Deferrals

### 5.1 Confirmation of Zero v1 Specification Omissions
The Bronze/Silver/Gold directory tree, **`CompactL5Codec` (`ticks_l5_compact_v2`)** lossless schema (`FLAG_SUBTICK_EXACT = 0x0020`), **Tier-B `> 180d` `CompactL1Summary` (`~1.9 B/row`) aging**, **Gold feature virtualization + `Float16` (`BYTE_STREAM_SPLIT` + `ZSTD(15)`) non-monetary analytics**, **Honest Top-20 Intraday Storage Budget (`ADR-C13-07`: `~15.0 GB/yr` live capture / `~29 GB` 5-yr bootstrap / `<= 45 GB` cap on `256 GB` SSD, zero CAS/overnight ticks stored, `2021–2024` cold 1m OHLCV `~14.0 GB` with on-the-fly Black-76 L5 = `0 GB`, `< 25 MB` 5-yr rules corpus, `< 120 MB/yr` permanent PG metadata)**, zero materialized synthetic L5 ticks (`synth_gap_descriptors`), `3 × 112 KiB` `zstd 0.13` Bronze dictionaries, `host_probe`-scaled `7d`/`14d`/`30d` Bronze retention, `90d` PG cold offload (active PG `< 2.5 GB`; `C21` tax online `< 50 MB/yr`), Time/Volume/Tick/Range bars, NATS Core + JetStream config, 7 DQ rules, PIT `ASOF JOIN`, Blake3 Merkle `dataset_snapshot_hash`, and pluggable **`StorageRemoteProfile`** vault protocol are **100% specified** for v1.

### 5.2 Full v1 Scope Confirmation (Zero Deferrals)
All Medallion storage tiers, lossless `DeltaTickDedup`, `>90d` outer-wing option aging (`ATM ± 10` → `ATM ± 6` full L5), cold `>180d` `ZSTD(19)` + `DELTA_BINARY_PACKED` + `BYTE_STREAM_SPLIT` + `Float16` non-monetary columns (**`ADR-C13-07`: `~15.0 GB/yr` live capture / `~29 GB` 5-yr bootstrap / `<= 45 GB` cap on `256 GB` SSD**, zero CAS/overnight ticks stored, superseding prior `ADR-C13-06` `~14 GB/yr`), pluggable `StorageRemoteProfile` encrypted vault sync, and embedded DataFusion queries are **100% in v1 scope with zero deferrals**. `LakehouseQueryEngine`, `lakehouse_partitions`, and `StreamBus` remain clean architectural seams.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crate & Module Layout
```text
crates/tf-lakehouse/src/
├── lib.rs                 # Public LakehouseClient facade, LakehouseConfig validator
├── schema.rs              # Exact Arrow schemas (ticks_l5, bars, option_chains, features, rl_trajectories)
├── bronze.rs              # Zstd(3) framed raw broker WS/REST & exchange file append-only writer + spill WAL
├── silver_writer.rs       # Micro-batch Arrow builder, atomic _staging -> fsync -> rename Parquet writer
├── resampler.rs           # Deterministic Time, Volume, Tick, and Range bar engine (VWAP, OBI, Lee-Ready)
├── quality.rs             # Inline DQ-01..06 filters, quarantine writer, EOD DQ-07 coverage SLA & backfill trigger
├── compactor.rs           # Nightly sort (instrument_key, exchange_ts_ns, seq_no), ZSTD(9), 128MiB/500k RG swap
├── pit_join.rs            # Point-in-time ASOF JOIN (available_at_ts <= event_ts) & anti-leakage assertion gate
├── query.rs               # Embedded Apache DataFusion SessionContext, Hive partition pruner, mmap Arrow reader
├── snapshot.rs            # Blake3 Merkle tree dataset_snapshot_hash manifest builder & verifier
├── connectors.rs          # NSE/BSE/MCX Bhavcopy, FII/DII, India VIX, SPAN, MWPL, Fundamentals HTTP fetchers
└── backup.rs              # rclone crypt sync orchestrator, daily check, weekly Sunday restore drill verifier
services/
├── market-ingestor/       # Runs NATS hot fan-out + Bronze writer + Silver 3-min micro-batcher
└── event-worker/          # Runs EOD DQ audit, compaction, Gold builders, connectors, and rclone verification
```

### 6.2 Core Arrow Schemas & Rust Contracts

#### Exact Silver `ticks_l5` Logical Arrow Schema *(Physical Storage: `CompactL5Codec` / `ticks_l5_compact_v2`)*
> On disk, Silver L5 persists strictly via the lossless **`CompactL5Codec` (`ticks_l5_compact_v2`)** column layout specified in [SUB-C22 Section 2.1](subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md) (`exchange_ts_ns`, `recv_delta_us`, `ltp_ticks`, `bid_0_offset`, `spread_ticks`, `bid_step_1..4`, `ask_step_1..4`, `bid_qty_lots_0..4`, `ask_qty_lots_0..4`, `bid_ord_0..4`, `ask_ord_0..4`, `ltq_lots`, `vol_delta_lots`, `oi_delta_lots`, `flags_u16`, `subtick_escape_side` -> `5.80 B/row` / `44.1×` `ZSTD(9)` hot, `~5.10 B/row` / `50.2×` `ZSTD(15)` cold; zero materialized `FULL_SYNTH`/`BACKFILL_SYNTH` L5 via `synth_gap_descriptors`). The table below defines the decoded logical `TickL5` Arrow contract exposed by DataFusion.
| Column Name | Arrow Data Type | Nullable | Parquet Encoding | Description / Invariant |
|---|---|---|---|---|
| `instrument_key` | `UInt64` | `false` | `RLE_DICTIONARY` (+ Bloom `fpp=0.01`) | Interned canonical `InstrumentKey(u64)` |
| `exchange_ts_ns` | `Int64` | `false` | `DELTA_BINARY_PACKED` | UTC nanoseconds from exchange (sort key #2) |
| `recv_ts_ns` | `Int64` | `false` | `DELTA_BINARY_PACKED` | Host UTC nanoseconds at socket read |
| `agg_out_ts_ns` | `Int64` | `false` | `DELTA_BINARY_PACKED` | C01 aggregator emit timestamp |
| `seq_no` | `UInt64` | `false` | `DELTA_BINARY_PACKED` | Monotonic per-instrument sequence (sort key #3) |
| `ltp`, `atp` | `Int64` | `false` | `DELTA_BINARY_PACKED` | Fixed-point `Price(i64)` (`1e-4` INR) |
| `ltq`, `total_buy_qty`, `total_sell_qty` | `UInt32` | `false` | `DELTA_BINARY_PACKED` | Trade & total exchange book quantities |
| `volume`, `oi` | `UInt64` | `false` | `DELTA_BINARY_PACKED` | Session cumulative volume & Open Interest |
| `bid_px_0` .. `bid_px_4` | `Int64` (5 cols) | `false` | `DELTA_BINARY_PACKED` | Strictly descending non-zero bid prices (`1e-4`) |
| `bid_qty_0` .. `bid_qty_4` | `UInt32` (5 cols) | `false` | `DELTA_BINARY_PACKED` | Quantity waiting at bid levels `0..4` |
| `bid_ord_0` .. `bid_ord_4` | `UInt16` (5 cols) | `false` | `DELTA_BINARY_PACKED` | Distinct order count at bid levels `0..4` |
| `ask_px_0` .. `ask_px_4` | `Int64` (5 cols) | `false` | `DELTA_BINARY_PACKED` | Strictly ascending non-zero ask prices (`1e-4`) |
| `ask_qty_0` .. `ask_qty_4` | `UInt32` (5 cols) | `false` | `DELTA_BINARY_PACKED` | Quantity waiting at ask levels `0..4` |
| `ask_ord_0` .. `ask_ord_4` | `UInt16` (5 cols) | `false` | `DELTA_BINARY_PACKED` | Distinct order count at ask levels `0..4` |
| `broker_id`, `provenance` | `UInt8` (2 cols) | `false` | `RLE_DICTIONARY` | `BrokerId` (`1..5,255`), `Provenance` (`1..4`) |
| `flags` | `UInt16` | `false` | `RLE_DICTIONARY` | Quality/state bitflags (`CROSSED`, `OUTLIER`, `PARTIAL_L5`, `CLOCK_SKEW`, `PRE_OPEN`, `FLAG_SUBTICK_EXACT = 0x0020`) |

#### Exact Silver `bars` & Gold `option_chains` Arrow Schemas (`ADR-C13-05` `Float16` Boundary)
> **Strict Numeric Precision Boundary (`ARCH-02` Untouched):** **ALL monetary, price, strike, GEX, cash, fee, and tax columns remain strictly lossless `Int64` paise / `Price(i64)` (`1e-4` INR).** Only bounded non-monetary analytics, Greeks, ratios, and normalized ML features store as **`Float16` (`2 B` + `BYTE_STREAM_SPLIT` + `ZSTD(15)`)** (`<= 0.0005` relative error, clamped safely to `±65504.0`; `NaN` rejected before write). Trivial rolling indicators (`EMA`, `RSI`, `ATR`, `VWAP`, `MACD`, `SuperTrend`, `Bollinger`) are virtualized and recomputed on-the-fly in RAM / Metal GPU (`< 15 ms/year`, `0 B` on disk).
- **Silver `bars`:** `instrument_key: UInt64`, `bar_open_ts_ns: Int64`, `bar_close_ts_ns: Int64`, `open: Int64`, `high: Int64`, `low: Int64`, `close: Int64`, `vwap: Int64`, `volume: UInt64`, `oi_close: UInt64`, `tick_count: UInt32`, `buy_vol: UInt64`, `sell_vol: UInt64`, `obi_l5_mean: Float16`, `obi_l5_close: Float16`, `spread_bps_mean: Float16`, `real_tick_ratio: Float16`, `is_empty_bar: Boolean`.
- **Gold `option_chains` (`1s` Tier-A / `1m` Tier-B):** `instrument_key: UInt64`, `underlying_key: UInt64`, `ts_ns: Int64`, `futures_price: Int64`, `strike: Int64`, `expiry_date: Date32`, `option_type: UInt8` (`1=CE, 2=PE`), `mid_price: Int64`, `iv: Float16`, `delta: Float16`, `gamma: Float16`, `vega_1pct: Float16`, `theta_day: Float16`, `rho_1pct: Float16`, `oi: UInt64`, `gex_paise: Int64`, `svi_residual_iv: Float16`, `provenance: UInt8`.

#### Zero-Copy `16_384`-Byte Aligned Buffer & Snapshot SLA Rust Contracts
```rust
/// Arrow read batch allocated via C15 PageAlignedAllocator (ptr % 16_384 == 0, cap % 16_384 == 0)
/// for zero-copy MTLResourceStorageModeShared Metal GPU reads on Apple Silicon.
pub struct PageAlignedArrowBatch {
    pub batch: arrow::record_batch::RecordBatch, // All value buffers allocated via tf_compute::PageAlignedAllocator
    pub page_size_bytes: usize,                  // Strictly 16_384 (tf_compute::APPLE_SILICON_PAGE_SIZE)
}

/// Signed daily snapshot & SLA certificate consumed by C04 (PRE-C04-01), C14 (PRE-C14-02), C17 (PRE-C17-01), and C18.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct LakehouseSlaCertificate {
    pub dataset_snapshot_hash: [u8; 32],         // Blake3 Merkle root binding rules_snapshot_hash
    pub rules_snapshot_hash: [u8; 32],           // C10 RulesProvider::snapshot_hash()
    pub coverage_pct: f32,                       // Must be >= 99.0% (C17 PRE-C17-01) / >= 99.5% EOD target
    pub pit_leak_count: u64,                     // Strictly 0
    pub schema_error_count: u64,                 // Strictly 0
    pub partition_count: u32,
    pub total_rows: u64,
}
```

### 6.3 Storage, Cache & Stream Contracts

#### PostgreSQL 17 Catalog DDL (`crates/app-migrations/src/m0009_tf_c13_lakehouse_catalog.rs`)
```sql
CREATE TABLE lakehouse_partitions (
    partition_id        UUID PRIMARY KEY,
    layer               TEXT NOT NULL CHECK (layer IN ('BRONZE','SILVER','GOLD')),
    dataset_name        TEXT NOT NULL CHECK (dataset_name IN (
        'broker_ws','broker_rest','exchange_files','ticks_l5','bars_time_1s','bars_time_1m',
        'bars_time_5m','bars_time_15m','bars_time_1h','bars_vol_50k','bars_trade_tick_1000',
        'bars_range_50','exchange_ref','option_chains','features','regime_vectors','rl_trajectories'
    )),
    exchange            TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX','ALL')),
    underlying          TEXT NOT NULL,
    trading_date        DATE NOT NULL,
    segment             TEXT NOT NULL CHECK (segment IN ('EQ','FNO','COM','AGRI','ALL')),
    relative_path       TEXT NOT NULL UNIQUE,
    state               TEXT NOT NULL CHECK (state IN ('STREAMING','COMPACTING','SEALED','PRUNED_LOCAL')),
    row_count           BIGINT NOT NULL CHECK (row_count >= 0),
    byte_size           BIGINT NOT NULL CHECK (byte_size >= 0),
    min_ts_ns           BIGINT NOT NULL,
    max_ts_ns           BIGINT NOT NULL,
    real_tick_pct       REAL NOT NULL CHECK (real_tick_pct BETWEEN 0.0 AND 100.0),
    synth_tick_pct      REAL NOT NULL CHECK (synth_tick_pct BETWEEN 0.0 AND 100.0),
    file_blake3_hex     CHAR(64) NOT NULL,
    file_sha256_hex     CHAR(64) NOT NULL,
    offsite_verified_at TIMESTAMPTZ,
    sealed_at           TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (min_ts_ns <= max_ts_ns)
);
CREATE INDEX idx_lh_part_lookup ON lakehouse_partitions (layer, dataset_name, exchange, underlying, trading_date);
CREATE INDEX idx_lh_part_backup ON lakehouse_partitions (state, offsite_verified_at) WHERE state = 'SEALED';

CREATE TABLE lakehouse_snapshots (
    dataset_snapshot_hash     BYTEA PRIMARY KEY CHECK (octet_length(dataset_snapshot_hash) = 32), -- Raw 32B Blake3 Merkle root (matches C04/C14/C17/C18)
    dataset_snapshot_hash_hex CHAR(64) NOT NULL UNIQUE,                                           -- Lowercase hex alias for REST APIs & manifests
    rules_snapshot_hash       BYTEA NOT NULL CHECK (octet_length(rules_snapshot_hash) = 32),      -- C10 Blake3 rules_snapshot_hash
    rules_snapshot_hash_hex   CHAR(64) NOT NULL,
    merkle_root               BYTEA NOT NULL CHECK (octet_length(merkle_root) = 32),
    scope_json                JSONB NOT NULL,
    partition_count           INTEGER NOT NULL CHECK (partition_count >= 1),
    total_rows                BIGINT NOT NULL CHECK (total_rows >= 0),
    coverage_pct              REAL NOT NULL CHECK (coverage_pct BETWEEN 0.0 AND 100.0),
    pit_leak_count            BIGINT NOT NULL DEFAULT 0 CHECK (pit_leak_count = 0),
    sla_certified             BOOLEAN NOT NULL DEFAULT FALSE,
    created_at                TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE lakehouse_snapshot_files (
    dataset_snapshot_hash BYTEA NOT NULL REFERENCES lakehouse_snapshots(dataset_snapshot_hash) ON DELETE CASCADE,
    partition_id          UUID NOT NULL REFERENCES lakehouse_partitions(partition_id),
    leaf_order            INTEGER NOT NULL CHECK (leaf_order >= 0),
    leaf_blake3_hex       CHAR(64) NOT NULL,
    PRIMARY KEY (dataset_snapshot_hash, leaf_order)
);

CREATE TABLE data_quality_issues (
    issue_id            BIGSERIAL PRIMARY KEY,
    detected_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    trading_date        DATE NOT NULL,
    instrument_key      BIGINT,
    rule_code           TEXT NOT NULL CHECK (rule_code IN ('DQ-01','DQ-02','DQ-03','DQ-04','DQ-05','DQ-06','DQ-07','PIT_LEAK','SCHEMA_DRIFT')),
    severity            TEXT NOT NULL CHECK (severity IN ('P0','P1','P2')),
    details_json        JSONB NOT NULL,
    backfill_job_id     UUID,
    status              TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN','BACKFILLING','RESOLVED','WAIVED'))
);
CREATE INDEX idx_dq_date_status ON data_quality_issues (trading_date, status, rule_code);

CREATE TABLE offsite_restore_drills (
    drill_id            BIGSERIAL PRIMARY KEY,
    executed_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    partition_id        UUID NOT NULL REFERENCES lakehouse_partitions(partition_id),
    expected_blake3_hex CHAR(64) NOT NULL,
    actual_blake3_hex   CHAR(64) NOT NULL,
    row_count_matched   BOOLEAN NOT NULL,
    passed              BOOLEAN NOT NULL,
    duration_ms         INTEGER NOT NULL
);
```

#### Valkey Keys, NATS Subjects & OpenBao Paths
- **OpenBao KV v2 Path** *(KV v2 mount translates logical `secret/truefill/...` to HTTP API `secret/data/truefill/...`)*:
  - `secret/truefill/c13/rclone_crypt` (API: `secret/data/truefill/c13/rclone_crypt`) -> `rclone crypt` client-side encryption password & salt2 keys.
- **Valkey Keys (`tf:<domain>:<key>`):**
  - `tf:l5:latest:{instrument_key}` -> raw 256-byte binary `TickL5` snapshot written by [C01](C01_broker_gateway_market_data.md) and read by C13/UI (`TTL = 86_400 s`).
  - `tf:greeks:latest:{underlying}` -> latest 1-second Black-76 option-chain Greeks + GEX snapshot (`TTL = 300 s`).
  - `tf:lakehouse:bar:building:{bar_type}:{instrument_key}` -> current live in-progress bar state for UI live charts (`TTL = 86_400 s`).
  - `tf:lakehouse:disk:free_pct` -> latest NVMe free percentage gauge (`60 s` refresh; consumed by [C11](C11_resumable_job_workflow_engine.md) to pause Lane 3 immediately when `< 15.0`).
- **NATS Subjects (`tf.<domain>.<entity>`):**
  - `tf.ticks.l5.{exchange}.{underlying}.{instrument_key}` -> Core hot fan-out to [C09](C09_unified_deterministic_kernel.md) + `TF_TICKS_LIVE` JetStream mirror.
  - `tf.bars.{bar_type}.{instrument_key}` -> completed deterministic bars -> `TF_BARS_AND_GREEKS` JetStream.
  - `tf.greeks.{underlying}` -> batched Black-76 option-chain Greeks + GEX -> `TF_BARS_AND_GREEKS` JetStream.
  - `tf.broker.updates.{broker_account_id}` -> real-time execution/fill/position updates -> `TF_BROKER_EVENTS` JetStream (`DiscardNew`).
  - `tf.broker.health.{broker_account_id}` -> broker feed/auth health telemetry -> `TF_BROKER_EVENTS` JetStream.
  - `tf.lakehouse.partition.sealed` -> notifies [C04](C04_automated_strategy_discovery.md)/[C05](C05_strategy_ml_runtime_management.md)/[C11](C11_resumable_job_workflow_engine.md)/[C14](C14_permutation_search_registry.md)/[C17](C17_autonomous_alpha_loop.md) that fresh Silver/Gold partitions and `LakehouseSlaCertificate` are immutable and ready.

### 6.4 Internal & OpenAPI 3.1 Interfaces
| Interface | Method / Path | Request / Payload | Response / Error Codes |
|---|---|---|---|
| **Create / Resolve Snapshot** | `POST /api/v1/lakehouse/snapshots` | `{layer, dataset_name, exchanges, underlyings, date_from, date_to, rules_snapshot_hash}` | `201 Created {dataset_snapshot_hash, partition_count, total_rows}` / `409 UNSEALED_PARTITIONS` |
| **Verify Snapshot Integrity** | `GET /api/v1/lakehouse/snapshots/{hash}/verify` | Optional `?deep_file_hash=true` | `200 OK {valid: true, verified_partitions, mismatched_files: []}` / `404 NOT_FOUND` |
| **Coverage & DQ Report** | `GET /api/v1/lakehouse/quality` | `?date=2026-12-15&exchange=NSE` | `200 OK {real_coverage_pct, synth_pct, quarantined_count, open_issues}` |
| **DataFusion Read-Only Query** | `POST /api/v1/lakehouse/query` | `{snapshot_hash, sql, limit: 10000}` (SELECT-only AST validated) | `200 OK` Arrow IPC stream or JSON rows / `400 UNSAFE_SQL` / `408 QUERY_TIMEOUT` |

### 6.5 Cross-Cluster Integration & Handshake Matrix

| Peer Component | Direction | Exact Handshake Channel (NATS / Valkey / SQL / OpenBao / Allocator) | Contract Invariant & Payload | Failure-Propagation Behavior |
|---|---|---|---|---|
| **[C01 Broker Gateway](C01_broker_gateway_market_data.md)** | Upstream Producer | NATS `tf.ticks.l5.{exchange}.{underlying}.{instrument_key}`, `tf.greeks.{underlying}`, `tf.broker.updates.{broker_account_id}`, `tf.broker.health.{broker_account_id}`; Valkey `tf:l5:latest:{instrument_key}`, `tf:greeks:latest:{underlying}` | Consumes zero-backpressure 256B `TickL5` + raw binary Bronze frames; merges EOD backfill strictly by provenance `1 > 2 > 3 > 4` (`LIVE_REAL > HIST_REAL > BACKFILL_SYNTH > FULL_SYNTH`). | Disk spill WAL (`_staging/emergency_spill_*.wal`) absorbs NVMe stalls at `80%` ring depth + fires C12 `P0` with zero backpressure onto C01 or C09. |
| **[C10 Market Rules](C10_bitemporal_market_rules_ledger.md)** | Bidirectional | Bronze exchange downloads -> C10 validator; C10 `rules_snapshot_hash` (`[u8; 32]`) -> `lakehouse_snapshots.rules_snapshot_hash`; NATS `tf.rules.snapshot.updated`, `tf.rules.session.transition` | Anchors time/volume/range bars strictly to C10 `continuous_start_ist`, excludes `FLAG_PRE_OPEN`, checks `DQ-03` circuit bands, and binds C10's Blake3 `rules_snapshot_hash` into every `dataset_snapshot_hash`. | Exchange CSV schema drift (`PRE-C13-05`) preserves raw Bronze file untouched, aborts Silver/C10 parse cleanly, and fires C12 `P1`. |
| **[C11 Jobs](C11_resumable_job_workflow_engine.md)** | Bidirectional | C11 Lane 2 DAG triggers (connectors, `DQ-07` backfill, compaction, Gold build, `02:00 IST` `rclone`, Sunday restore drill); Valkey `tf:lakehouse:disk:free_pct`; NATS `tf.lakehouse.partition.sealed` | Persists typed `CheckpointCursor::Compaction` / `Backfill` progress; exposes `tf:lakehouse:disk:free_pct` (`60 s`) driving C11's `< 15.0%` Lane 3 pause guard. | `tf:lakehouse:disk:free_pct < 15.0` immediately pauses C11 Lane 3 & disk-writing Lane 2 jobs (`P0`/`P1`), auto-resuming only at `>= 17.0%`. |
| **[C15 Compute](C15_apple_silicon_compute_engine.md)** | Downstream / Shared Allocator | Rust `tf_compute::PageAlignedAllocator` (`16_384`-byte VM page alignment); DataFusion Arrow `RecordBatch` | Guarantees `(ptr as usize) % 16_384 == 0 && cap % 16_384 == 0` on Silver/Gold Arrow reads for zero-copy `MTLResourceStorageModeShared` Metal GPU execution (`>= 99.5%` hit rate). | Any unaligned external buffer falls back safely to C15's pooled 16 KiB staging buffer and increments `tf_c15_unaligned_copy_total` (zero crash). |
| **[C04](C04_automated_strategy_discovery.md), [C14](C14_permutation_search_registry.md), [C17](C17_autonomous_alpha_loop.md), [C18](C18_lifecycle_broker_approval_gates.md)** | Downstream Consumers | SQL `lakehouse_snapshots` (`dataset_snapshot_hash BYTEA(32)`, `sla_certified`, `coverage_pct`); NATS `tf.lakehouse.partition.sealed` | Supplies immutable 32-byte Blake3 `dataset_snapshot_hash` + PIT-verified (`pit_leak_count == 0`) `LakehouseSlaCertificate` (`coverage_pct >= 99.0%`) pinned into C14 fingerprints and C18 dossiers. | PIT violation (`DATA_LEAKAGE_BLOCKED`) or coverage `< 99.0%` leaves `sla_certified = false`, causing C17 Stage 1 to abort cleanly (`ABORTED_DATA_SLA`) and C14 to reject unsealed snapshots (`PRE-C14-02`). |
| **[C09 Kernel](C09_unified_deterministic_kernel.md) & [C12 Alerts](C12_notification_alerting_engine.md)** | Downstream Consumers | NATS Core `tf.ticks.l5.*` (`< 1 ms`), JetStream `TF_BROKER_EVENTS` (`DiscardNew`); NATS `tf.alerts.emit.{p0\|p1}` | Isolates C09 hot path from disk flushes and UI WS clients; guarantees `0` dropped broker fills via `DiscardNew` (`P0` alert at `85%` stream fullness). | Slow UI clients conflate and drop oldest frames independently; `rclone` restore mismatch clears `offsite_verified_at` (blocking local Bronze pruning) and pages C12 `P0`. |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

- **Execution Plan & Beads:** [P1 — C13 Lakehouse & 18 Updaters](../implementation_plan/phase1/P1_f6_f7_c13_lakehouse_and_updaters.md) (`tf-p1-f6..f7`), [C10 / C11 / C12 / C13 Sub-Spec](subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md), and [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md).
- **Mandatory Scaffold Seam `S7` & `S8` Safeguards:**
  - **`S7` — JetStream ACK-after-Commit (`WritePool<PendingEvent>`):** `bronze.rs` wraps every `TF_TICKS_LIVE` message in `PendingEvent { payload, ack_handle }` and invokes `ack_handle.ack()` strictly after atomic `_staging -> sync_all() -> rename()` and `lakehouse_partitions` DB commit succeed (zero pre-commit ACK loss on crash).
  - **`S8` — Dial-Time SSRF DNS Pinning & Archive Path Traversal Guard:** `connectors.rs` reuses `app_pools::validate_external_url_with_proxy` and binds `SsrfSafeResolver: reqwest::dns::Resolve` to reject RFC 1918, loopback (`127.0.0.0/8`, `::1`), link-local (`169.254.0.0/16`), multicast, and CGNAT IPs **at dial time** (defeating DNS-rebinding TOCTOU while routing Envoy-allowlisted hosts on `egress:3128`), and validates every extracted ZIP/archive member path via `app_storage::LocalFsBlobStore` built-in `path.ancestors()` + canonical extraction-root prefix check (rejecting `..`, absolute paths, and symlinks against zip-slip). Half-open circuit probe slots release via RAII `CircuitProbeGuard::drop`, and read-only external fetches retry/trip on HTTP `408`/`429` (honoring `Retry-After`).

#### Canonical Workspace Crate & Service Tree
Aligned verbatim with [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) and [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md):

```text
crates/tf-lakehouse/src/
├── lib.rs                 # LakehouseClient facade & startup PRE-C13-01..05 verifier
├── schema.rs              # Canonical Arrow schemas (ticks_l5, bars, option_chains, features, rl_trajectories)
├── bronze.rs              # Zstd(3) raw broker WS/REST & exchange archival + 80% ring emergency spill WAL
├── silver.rs              # Micro-batch Arrow writer (180 s / 500k rows), atomic _staging -> fsync -> rename
├── gold.rs                # Nightly Gold option chains, GEX, features, regime vectors, RL Parquet builders
├── bars.rs                # Deterministic Time (IST-anchored), Volume, Tick & Range bars (i128 VWAP, OBI, Lee-Ready)
├── dq.rs                  # Inline DQ-01..06 quarantine filters + EOD DQ-07 >= 99.5% coverage SLA & auto-backfill
├── compactor.rs           # Nightly (instrument_key, exchange_ts_ns, seq_no) sort, ZSTD(9), 128 MiB / 500k RG swap
├── asof_pit.rs            # Point-in-time ASOF JOIN (available_at_ts <= event_ts) & CHECK(pit_leak_count = 0) gate
├── datafusion.rs          # Embedded DataFusion SessionContext + tf_compute::PageAlignedAllocator (16_384 B zero-copy)
├── snapshot_hash.rs       # BLAKE3 Merkle dataset_snapshot_hash binding C10 rules_snapshot_hash (32 B BYTEA)
├── connectors.rs          # Envoy-proxied NSE/BSE/MCX Bhavcopy, SPAN, FII-DII, VIX, MWPL, CorpAction fetchers
└── backup.rs              # OpenBao rclone crypt nightly sync, 10% download check & Sunday 03:30 IST restore drill
services/
├── market-ingestor/       # Binary tf-market-ingestor | macOS com.truefill.market-ingestor (Hot NATS + Bronze + Silver)
├── event-worker/          # Binary tf-event-worker | Docker truefill-event-worker (C11 Lane 2 compaction/DQ/backup)
└── api-gateway/           # Binary tf-api-gateway | Docker truefill-api-gateway (/api/v1/lakehouse/* endpoints)
```

#### Verified `crates.io` OSS Dependencies (`deny.toml`-Compliant)
| Crate & Pinned Version | License (`deny.toml`) | Exact Role in C13 |
|---|---|---|
| `arrow 60.1.0` + `parquet 60.3.0` (`zstd`) + `datafusion 56.0.0` | `Apache-2.0` | Lockstep columnar Arrow/Parquet (`DELTA_BINARY_PACKED`, `RLE_DICTIONARY`, `ZSTD(3/9)`, Bloom `fpp=0.01`) and embedded `< 500 ms` OLAP queries. |
| `blake3 1.8.9` + `sha2 0.11` | `CC0-1.0 OR Apache-2.0` / `MIT OR Apache-2.0` | Merkle `dataset_snapshot_hash`, per-file partition digests, and signed daily `rclone` manifests. |
| `quick-xml 0.37`, `csv 1.3`, `zip 9.10.1` (`deflate`), `flate2 1.1` | `MIT` / `MIT OR Apache-2.0` | Streaming `< 20 MB` RAM `.spn.zip` SPAN parsing, UDiFF Bhavcopy signature checks, and Bronze `.zst` framing. |
| `reqwest 0.13` (`rustls`), `sea-orm 2.0`, `async-nats 0.53`, `deadpool-redis 0.23` | `MIT OR Apache-2.0` / `Apache-2.0` | Envoy-proxied exchange downloads, `m0009` catalog commits, dual-plane NATS Core/JetStream, and `tf:lakehouse:*` Valkey gauges. |
| `rtrb 0.3.1` (via `tf-compute::SpscRing128`) | `MIT OR Apache-2.0` | Lock-free `131_072`-frame Bronze ring isolating NVMe write spikes from `tf-trading-engine`. |
| `tf-core::time` (`jiff 1.1.1`; `app-*` stays on `chrono 0.4`) | `MIT OR Apache-2.0` | Exact IST bar anchoring (`09:15`/`09:00 IST`) and US-DST MCX EOD cutoff alignment (zero `chrono-tz` per `RUSTSEC-2026-0543`). |

#### Explicit `rust-app-scaffold v1.2.3` Reuse & Anchoring
- **`app-storage` & `app-secrets`:** Reuses `app_storage::LocalFsBlobStore` (built-in `path.ancestors()` traversal guard) for local blob/archive writes, powers cold-tier backup manifests, and fetches `rclone crypt` encryption keys exclusively from OpenBao `secret/truefill/c13/rclone_crypt` (`PRE-C13-04` aborts upload if unencrypted).
- **`app-pools` (`ARCH-05`) & `app-events`:** Supplies bounded Postgres/Valkey/NATS/Envoy pools and runs idempotent JetStream reconciliation across all 7 streams (`ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md` Section 2.1), hard-verifying `DiscardNew` on `TF_BROKER_EVENTS`, `TF_KERNEL_WAL`, `TF_OMS_LEDGER`, and `TF_GOVERNANCE_RISK`.
- **`app-migrations` (`FACTORY_ANCHOR`):** Registers reversible `m0009_tf_c13_lakehouse_catalog.rs` at `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list` ([Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md)). Optional ad-hoc SQL federation over Parquet runs strictly off-hot-path via `pg_duckdb` (`statement_timeout = '15s'`).
- **`app-jobs` (C11) & `truefill-egress`:** Executes all exchange connectors, EOD compaction, and Sunday restore drills on C11 Lane 2, egressing exclusively through Envoy 1.40's domain allowlist (`nsearchives.nseindia.com`, `www.nseindia.com`, `www.bseindia.com`, `api.bseindia.com`, `www.mcxindia.com`).

#### Automated External Data Source Updaters (Zero Babysitting)
Directly mapped to [Async Eventing, Jobs & External Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) Section 4.3 (every raw payload lands in immutable Bronze `.zst` *before* parsing per `ADR-C13-02`, with `PRE-C13-05` header-hash drift guards and zero CAPTCHA bypass):
- **Updater #1 — NSE UDiFF Cash & F&O Bhavcopy (`16:15 IST`, retries to `20:30 IST`):** `nsearchives.nseindia.com` ZIP CRC32 + 34-column ISO 20022 header check (`>= 1_800` CM / `>= 25_000` FO rows); `403`/drift falls back to Silver `LIVE_REAL` + Broker REST (`HIST_REAL`).
- **Updater #2 — BSE Cash & F&O Bhavcopy (`16:30 IST`, retries to `20:30 IST`):** UDiFF SENSEX/BANKEX validation; preserves untouched Bronze on schema drift.
- **Updater #3 — MCX Bhavcopy & Tender Circulars (`MCX_CLOSE+15m` US-DST `23:45`/`00:10 IST`):** Validates active commodities + tender dates; fallback blocks `T-5` entries until verified.
- **Updater #4 — NSE Clearing / NCL SPAN `.spn` XML (`08:30 IST` `s`, `i1..i5` intraday, `18:30 IST` EOD):** Streaming `quick-xml` (`< 20 MB` RAM) -> `rms_span_files`; 2-stage fallback (`+15%` prior SPAN + 3-broker basket API calibration; `> 2 d` stale hard-blocks F&O entries).
- **Updater #9 — NSE Daily FII/DII Cash & Participant OI (`19:30 IST`, retries to `22:00 IST`):** Mandatory PIT stamp `available_at_ts_ns = max(fetch_ts_ns, trading_date 19:30:00 IST)` preventing same-day intraday leakage (`max_staleness = 3 trading days`).
- **Updater #10 — India VIX EOD Reference (`16:30 IST`):** Reconciles `ind_close_all_{DDMMYYYY}.csv` (`[5.0, 95.0]`, zero NaN) against live WS / ATM IV fallback.
- **Bronze Archival Substrate for Updaters #5–#8 & #11–#14:** Persists raw MWPL ban lists, lot/freeze sheets, corporate actions, holidays, 3-broker daily masters, regulatory watch XML, and verified `2018-01-31` FMV archives with SHA-256 + BLAKE3 digests.

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Hot Streaming, Medallion Progression & Offsite Tiering Architecture
1. **Intraday Streaming:** [C01](C01_broker_gateway_market_data.md) pushes `TickL5` onto NATS Core -> [C09](C09_unified_deterministic_kernel.md) consumes in `< 1 ms` with zero disk I/O; concurrently `BronzeWriter` appends `ZSTD(3)` raw frames and `SilverMicroBatcher` enforces `DQ-01..06`, builds bars, and atomically flushes `ZSTD(3)` Parquet every `180 s` or `500_000` rows.
2. **EOD Quality & Auto-Backfill:** At C10 `POST_CLOSE`, `DQ-07` audits 1-minute bucket coverage; any contract `< 99.5%` dispatches C11 backfill (`REST -> C01 Black-76`), merging strictly by provenance precedence (`1 > 2 > 3 > 4`).
3. **Nightly Compaction, Gold Build & Offsite Backup:** C11 Lane 2 sorts Silver partitions by `(instrument_key, exchange_ts_ns, seq_no)`, rewrites `ZSTD(9)` `128 MiB`/`500k` row groups atomically, generates PIT-validated Gold tables, computes Blake3 digests, marks `SEALED`, and syncs encrypted copies via `rclone crypt`.

```mermaid
flowchart TB
  C01["C01 Multi-Broker L5 Stream\n(256B TickL5 + Raw Frames)"] --> NATS["NATS Core Hot Fan-Out\n(Zero-Backpressure <1ms)"]
  NATS --> C09["C09 Live Kernel\n(Never Stalled by Disk or UI)"]
  NATS --> BRZ["BRONZE Layer (Immutable)\nRaw .bin.zst + Exchange Files"]
  EX["NSE/BSE/MCX Connectors\n(Bhavcopy | FII-DII | VIX | SPAN | Fund.)"] --> BRZ

  BRZ --> QA{"Inline & Batch DQ Gates\n(DQ-01..07 | Coverage >= 99.5% |\nPIT available_at <= event_ts)"}
  QA -->|"DQ Violation / PIT Leak"| QUAR["Quarantine & Alerts\n(_quarantine/ + C12 P0/P1)"]
  QA -->|"Gap < 99.5% SLA"| BF["C11 Auto-Backfill Loop\n(REST Hist -> C01 Black-76 Bridge)"]
  BF --> SLV
  QA -->|"Clean (Prov 1>2>3>4)"| SLV["SILVER Layer (Atomic Parquet)\nCanonical TickL5 + Time/Vol/Tick/Range Bars\n(Hot Zstd-3 -> Nightly Zstd-9 128MiB RG)"]

  SLV --> GLD["GOLD Layer (PIT ASOF Verified)\nOption Chains | GEX | Features |\nRegime Vectors | RL Trajectories"]
  GLD --> DF["Embedded Apache DataFusion\n(16_384B PageAlignedAllocator -> C15 Metal <500ms)"]
  DF --> RES["C02 Sim | C04 Alpha | C05 ML |\nC06 Regime | C08 RL | C15 Metal"]
  SLV --> SNAP["Blake3 Merkle Snapshot Hash +\nrclone crypt Verified Offsite Backup"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef live fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef stor fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef gold fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef risk fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337

  class C01,EX,SLV in
  class NATS,C09 live
  class BRZ,SNAP stor
  class QA,BF gate
  class GLD,DF,RES gold
  class QUAR risk
```

### 7.2 End-to-End Operational Sequence (EOD Coverage Audit, Compaction, PIT Gold Build & Merkle Seal)
```mermaid
sequenceDiagram
  autonumber
  participant C11 as C11 Nightly DAG (Lane 2)
  participant DQ as C13 Quality & Backfill Engine
  participant C01 as C01 REST & Black-76 Backfill
  participant CMP as C13 Compactor & PIT Gold Builder
  participant PG as PostgreSQL 17 Catalog
  participant RC as rclone crypt Offsite Remote

  C11->>DQ: Trigger EOD DQ-07 Coverage Audit (15:45 IST)
  DQ->>DQ: Check 375 NSE 1m buckets per active contract
  alt Coverage < 99.5% on contract K
    DQ->>C01: Fetch REST 1m candles -> fallback Black-76 bridge
    C01-->>DQ: Return HIST_REAL / BACKFILL_SYNTH ticks
    DQ->>DQ: Merge idempotently keeping Provenance 1 > 2 > 3 > 4
  end
  C11->>CMP: Compact Silver parts (sort key, ZSTD-9, 128MiB/500k RG)
  CMP->>CMP: Write _staging/*.tmp -> fsync -> validate footer -> atomic rename
  CMP->>CMP: Build Gold Option Chains & PIT ASOF JOIN features
  CMP->>CMP: Assert COUNT(available_at_ts > event_ts) == 0
  CMP->>PG: Record SEALED partitions + Blake3 Merkle dataset_snapshot_hash
  C11->>RC: 02:00 IST rclone copy --checksum (encrypted via OpenBao key)
  RC-->>PG: Daily rclone check PASS -> set offsite_verified_at = now()
```

### 7.3 Degraded Mode, Recovery & Graceful Shutdown Flows
- **NVMe I/O Stall / Queue Pressure:** If disk write latency spikes during an expiry burst and `BronzeWriter` hits `80%` (`104_857` frames), spill sequentially to `_staging/emergency_spill_*.wal`, fire `P0` alert, and keep NATS Core flowing uninterrupted to [C09](C09_unified_deterministic_kernel.md). Once I/O recovers, replay spill WAL into Bronze automatically.
- **Crash Mid-Flush Recovery:** On restart, `PRE-C13-03` deletes all half-written `_staging/*.parquet.tmp` files and replays uncompacted Bronze `.bin.zst` files from the last committed `max_ts_ns` watermark to rebuild missing Silver micro-batches with zero duplicates.
- **Graceful Shutdown (`SIGTERM`):** Stop accepting new NATS frames after flushing in-memory Arrow batches to `_staging/` -> `fsync` -> atomic rename into Silver, flush Bronze Zstd trailer frame cleanly (so `.bin.zst` is valid!), update `lakehouse_partitions`, and exit within `10 s`.

### 7.4 Component Lifecycle State Machine & Transition Guard Table (Daily Partition Lifecycle)
```mermaid
stateDiagram-v2
  [*] --> Streaming : C10 segment opens (09:00/09:15 IST)
  Streaming --> MicroBatchFlush : 180s elapsed OR 500k rows buffered
  MicroBatchFlush --> Streaming : Atomic rename & fsync OK
  Streaming --> QualityAudit : C10 segment enters POST_CLOSE
  QualityAudit --> Backfilling : Any contract coverage < 99.5%
  Backfilling --> Compacting : Backfill merged (Prov 1>2>3>4)
  QualityAudit --> Compacting : All contracts coverage >= 99.5%
  Compacting --> GoldBuilding : ZSTD-9 128MiB/500k RG swapped atomically
  GoldBuilding --> Sealed : PIT ASOF count(leak)==0 & Blake3 Merkle recorded
  GoldBuilding --> QualityHalted : PIT leakage detected (C12 P1)
  QualityHalted --> GoldBuilding : Operator fixes connector timestamp & retries
  Sealed --> BackedUp : Nightly rclone crypt copy & check PASS
  BackedUp --> PrunedLocal : Bronze > 7d/14d/30d (host_probe) & offsite verified
  BackedUp --> [*]

  classDef run fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef qa fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef gold fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef arch fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class Streaming,MicroBatchFlush run
  class QualityAudit,Backfilling qa
  class Compacting,GoldBuilding gold
  class Sealed,BackedUp ok
  class QualityHalted err
  class PrunedLocal arch
```

| From State | To State | Exact Guard Condition | Deterministic Side Effects |
|---|---|---|---|
| `Streaming` | `MicroBatchFlush` | `elapsed >= 180 s` OR `buffered_rows >= 500_000` | Write `ZSTD(3)` Parquet to `_staging/`, `fsync`, rename into Silver |
| `QualityAudit` | `Backfilling` | `real_coverage_pct < 99.5%` on any Tier-1 contract | Enqueue C11 backfill job; record `DQ-07` row in `data_quality_issues` |
| `Compacting` | `GoldBuilding` | Sorted `ZSTD(9)` file passes footer + row-count + Blake3 check | Atomically delete intraday `part-*.parquet` after `compact-*.parquet` commits |
| `GoldBuilding` | `Sealed` | `COUNT(right_available_at_ts > event_ts) == 0` AND Blake3 digest written | Update `lakehouse_partitions.state = 'SEALED'`; emit `tf.lakehouse.partition.sealed` |
| `GoldBuilding` | `QualityHalted` | Any row violates `available_at_ts <= event_ts` | Abort rename, discard `_staging` Gold file, fire C12 `P1` (`DATA_LEAKAGE_BLOCKED`) |
| **`BackedUp`** | `PrunedLocal` | `layer == 'BRONZE'`, `age > 7d/14d/30d (host_probe)`, `offsite_verified_at IS NOT NULL` (accelerated when `ssd_free < 20%`) | Delete local Bronze copy; mark `state = 'PRUNED_LOCAL'` (active Silver/Gold untouched) |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Exhaustive Edge-Case & Failure-Mode Matrix

| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C13-01` | **NVMe disk stall during `250k` ticks/sec expiry burst** | Bronze ring depth `>= 80%` (`104_857` frames) | Spill sequentially to `_staging/emergency_spill_*.wal`, fire C12 `P0`, NEVER apply backpressure to C09 NATS Core. | Auto-drain spill WAL back to Bronze when disk clears (`Owner: C13`). |
| `EC-C13-02` | **Process `SIGKILL` (`kill -9`) mid-Parquet flush** | Unrenamed `_staging/*.parquet.tmp` detected on boot | Delete incomplete `.tmp` files cleanly; replay Bronze from last sealed/committed `max_ts_ns` watermark. | Zero corrupt Silver/Gold Parquet files (`Owner: C13`). |
| `EC-C13-03` | **Thousands of tiny intraday micro-batch files degrade scans** | Intraday file count per partition (`~125` files/day) | Nightly C11 Lane 2 compactor merges into sorted `128 MiB`/`500k`-row `ZSTD(9)` files and atomically swaps catalog entries. | Preserves `< 500 ms` DataFusion scans (`Owner: C13 / C11`). |
| `EC-C13-04` | **Quarterly earnings / FII-DII arrives with future timestamp** | PIT `ASOF JOIN` post-validator finds `available_at_ts > event_ts` | Hard-abort Gold partition build (`QualityHalted`), discard `_staging` file, fire C12 `P1` (`DATA_LEAKAGE_BLOCKED`). | Fix connector `available_at_ts` parser & re-run from Bronze (`Owner: C13 / Operator`). |
| `EC-C13-05` | **NSE/BSE suddenly changes Bhavcopy CSV column layout** | `PRE-C13-05` header signature mismatch | Raw file is already safely archived in Bronze; halt Silver transform without corrupting tables; fire C12 `P1` (`SCHEMA_DRIFT`). | Update parser schema version and replay straight from Bronze (`Owner: Operator`). |
| `EC-C13-06` | **Slow React UI or Python notebook subscribes to 500 symbols** | Per-client WS proxy queue hits `1_024` frames | Conflate per `InstrumentKey` every `100 ms` and drop oldest frames *for that client only*; zero effect on C09 or Bronze. | Client tunes `conflate_ms` higher (`Owner: C13 / C01`). |
| `EC-C13-07` | **Backfill re-ingests ticks already present as `LIVE_REAL`** | Dedup key `(instrument_key, exchange_ts_ns, ltp, volume, l5_digest)` collision | Merge strictly by provenance precedence `LIVE_REAL (1) > HIST_REAL (2) > BACKFILL_SYNTH (3) > FULL_SYNTH (4)`. | Never degrades real ticks into synthetic ticks (`Owner: C13`). |
| `EC-C13-08` | **Crossed L5 book (`bid_px_0 > ask_px_0`) or non-monotonic depth** | Inline `DQ-01` / `DQ-04` check | Drop from Silver `ticks_l5`, write offending record to `_quarantine/date=.../reason=crossed_book/`, increment metric. | Inspected via DQ dashboard (`Owner: C13`). |
| `EC-C13-09` | **Cumulative volume drops backward on dual-broker merge** | Inline `DQ-05` (`volume_t < volume_{t-1}` beyond `100 ms` tolerance) | Discard regressing broker packet (`reason=volume_regress`) so deterministic Volume Bars never stall or double-count. | Volume bars stay strictly monotonic (`Owner: C13`). |
| `EC-C13-10` | **Zero ticks arrive for an illiquid stock option for 12 minutes** | Active C10 `CONTINUOUS` time bucket has `tick_count == 0` | Emit carry-forward empty bar (`is_empty_bar = true`, `volume = 0`, `OHLC = prev_close`) when `TF_C13_EMIT_EMPTY_BARS = true`. | Keeps fixed-grid indicators & ML tensors aligned (`Owner: C13`). |
| `EC-C13-11` | **Pre-open auction tick at `09:08:15 IST` leaks into `09:15` bar** | `TickL5.flags & FLAG_PRE_OPEN != 0` or `ts < continuous_start_ist` | Resampler excludes `PRE_OPEN` ticks from `09:15` continuous bar OHLCV (stored separately if requested). | Clean `09:15:00` bar open matching NSE charts (`Owner: C13 / C10`). |
| `EC-C13-12` | **SSD drops below `20%` (`DISK_CAP_WARNING`) / `15%` free disk space** | `60 s` `statvfs` monitor `< 20%` (`P1`) / `< 15%` (`P0`) | At `< 20%`, emit `DISK_CAP_WARNING` (`P1`) and accelerate verified Bronze pruning (`> 7d/14d/30d` per `host_probe`); at `< 15%`, pause C11 Lane 3 research jobs and fire C12 `P0`. | Protects PostgreSQL WAL and live Bronze writes (`Owner: C13 / C11`). |
| `EC-C13-13` | **Weekly `rclone` restore drill detects corrupted offsite blob** | `actual_blake3_hex != expected_blake3_hex` in `offsite_restore_drills` | Fire C12 `P0` immediately, clear `offsite_verified_at` (blocking local pruning!), and re-upload verified local file. | Re-run restore drill to confirm repair (`Owner: C13 / Operator`). |
| `EC-C13-14` | **Bit-rot or accidental edit of a sealed local Parquet file** | `GET /snapshots/{hash}/verify?deep_file_hash=true` Blake3 mismatch | Quarantine corrupted local file, block experiments citing that snapshot, restore verified copy from `rclone crypt` offsite. | Re-verify Blake3 Merkle root matches catalog (`Owner: C13`). |
| `EC-C13-15` | **NATS JetStream `TF_BROKER_EVENTS` hits `1 GiB` `max_bytes`** | `DiscardNew` rejects publish & Prometheus stream-utilization `> 85%` | Fire `P0` alert at `85%` (long before `100%`) so `event-worker` backlog is resolved without ever losing a single broker execution report. | Inspect consumer lag & flush DB sink (`Owner: C13 / Operator`). |
| `EC-C13-16` | **Unanchored 15m bars split across IST half-hour offset (`UTC+05:30`)** | Naive `ts_ns / 900e9` UTC bucketing misaligns `09:15` to `09:00` | Always anchor modulo arithmetic to C10 `continuous_start_ist_ns` (`09:15:00 IST` NSE / `09:00:00 IST` MCX). | Exact 25 NSE 15-minute bars every full day (`Owner: C13 / C10`). |
| `EC-C13-17` | **Crash or partial write during nightly `02:30 IST` Tier-B `> 180d` L5 → `CompactL1Summary` aging** | Unrenamed `_staging/*.parquet.tmp` or BLAKE3/row-count mismatch before swap | Write `CompactL1Summary` strictly to `_staging/{uuid}.parquet.tmp` -> `fsync` -> validate footer, exact row count & BLAKE3 digest -> POSIX `rename()` + `fsync(parent_dir)` -> commit new catalog row **before** deleting source Tier-B L5 partition. On any failure or `SIGKILL`, discard `.tmp` and keep original lossless Tier-B L5 untouched. | Zero data loss; next `02:30 IST` run retries idempotently (`Owner: C13 / C11`). |
| `EC-C13-18` | **Promotion backtest / C14 snapshot pin race during Tier-B `> 180d` aging (or Tier-B → Tier-A promotion)** | Source partition referenced by active `lakehouse_snapshot_files` pin, active C18/C04 backtest lease, or `tier == 'A'` / `pinned_reason IS NOT NULL` | Aging SQL checks active snapshot pins & re-verifies `tier == 'B'` + unpinned state under row lock before swapping/dropping L5; any pinned or promoted partition is **skipped and deferred** until all pins release. | Zero `FileNotFound` mid-backtest; deterministic snapshot reproducibility preserved (`Owner: C13 / C14 / C22`). |
| `EC-C13-19` | **Extreme near-expiry `gamma` / `theta_day` / `vega_1pct` overflows `Float16` (`> 65504.0`) or underflows subnormal** | Pre-write range check sees `|x| > 65504.0`, `|x| < 6.10e-5`, or `NaN` | Compute Greeks in `Float32`/`Float64` in RAM; reject `NaN` (`DQ` abort); **saturate finite overflow safely to `±65504.0`** (never write `±Inf`); flush subnormals below `6.10e-5` cleanly preserving sign; monetary columns (`futures_price`, `strike`, `mid_price`, `gex_paise`) stay lossless `Int64`. | Zero `Inf`/`NaN` corruption in Gold Parquet (`Owner: C13`). |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped Concurrency & Race Conditions ([Concurrency & Continuity Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Failure Scenario in C13 | Exact Protection & Recovery Contract | Verification Proof |
|---|---|---|---|
| **`RACE-09`** | Zombie C11 compaction or backfill worker waking past `90 s` lease | Monotonic fenced `lease_token` SQL returns `0` rows -> worker aborts immediately prior to `_staging -> rename` swap (`0` duplicate/clobbered Parquet partitions). | C11 fenced lease test |
| **`RACE-14`** | Overnight C17 / C11 Lane 3 preemption (`08:40`/`08:45 IST`, `SIGKILL` at `+40 s`) mid-Parquet write | All Parquet and manifest writes stage to `_staging/<uuid>.parquet.tmp` -> `fsync` -> footer verify -> atomic POSIX `rename()` -> `fsync(parent_dir)` -> PG commit; `PRE-C13-03` sweeps orphan `.tmp` files on startup (`0` corrupt Parquet files). | C13 `SIGKILL` drill (`NFR-C13-05`) |
| **`RACE-15`** | Midnight / IST boundary & US-DST MCX `23:30 <-> 23:55 IST` close shift | Resampler anchors time bars strictly to C10 `continuous_start_ist` (`09:15` NSE / `09:00` MCX); MCX EOD audit & compaction trigger dynamically via `MCX_CLOSE+10m` (`23:40`/`00:05 IST`). | C10/C13 IST bar & US-DST suite |
| **`RACE-16`** | PostgreSQL `60 s` live outage during `250k/s` burst | Zero-fsync Core NATS hot fan-out (`< 1 ms`), Bronze `.bin.zst`, and `_staging` Silver flushes continue uninterrupted; catalog commits drain idempotently once DB returns. | [C20 Drill 10](C20_chaos_verification_harness.md) |

#### Operational Continuity Verification Checks
- **Startup & Crash Recovery:** Verifies `PRE-C13-01..05` (NVMe `>= 15%` free, `DiscardNew` on `TF_BROKER_EVENTS`, orphan `.tmp` cleanup, emergency spill WAL replay) before serving scans.
- **NVMe Capacity Circuit Breakers:** `tf:lakehouse:disk:free_pct < 20.0%` fires C12 `P1` (`DISK_CAP_WARNING`) and accelerates verified Bronze pruning (`> 7d/14d/30d` per `host_probe`); `< 15.0%` fires `P0` and immediately pauses C11 Lane 3 (auto-resuming only at `>= 17.0%`).
- **Offsite Integrity Continuity:** Nightly `02:00 IST` `rclone crypt` sync (`--bwlimit 25M`, `10%` download verify) + Sunday `03:30 IST` random partition restore drill verifying Parquet footer, row count, and BLAKE3 digest (`P0` + freeze local Bronze pruning on any mismatch).

#### Quantitative Performance & Data-Integrity Bounds ([Performance & Integrity Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **Expiry Burst & Ring Absorption:** Peak `250,000 ticks/s × 256 B = 64.0 MB/s` (`< 1.3%` PCIe Gen4 NVMe `5–7 GB/s`); `bronze_ring` (`131,072 × 256 B = 32.0 MiB`) absorbs `524.29 ms` disk stall (`80%` = `104,857` frames triggers `_staging/emergency_spill_*.wal` + `P0`).
- **Honest Top-20 Intraday Storage Budget (`ADR-C13-07`, superseding prior `ADR-C13-06` `~14 GB/yr` & `ADR-C13-05` `~20 GB/yr`):**
  - **`DeltaTickDedup` + `CompactL5Codec` (`ticks_l5_compact_v2`) + `>90d` Outer-Wing Aging + Tier-B `>180d` `CompactL1Summary` + `>180d` `ZSTD(19)`:** Lossless `DeltaTickDedup` skips unchanged L5 price/qty repeats while preserving trade volume ticks, `<= 1,000 ms` heartbeats, and Blake3 seals; `>90d` outer-wing aging keeps `ATM ± 6` full L5 forever while rolling outer wings (`|offset| in 7..=10`) to `1m CompactL1Summary`; lossless `CompactL5Codec v2` collapses `256 B` in-memory `TickL5` → `~5.80 B/row` (`~44×`) with `FLAG_SUBTICK_EXACT = 0x0020` escape. Active Top-20 live capture covers **`<= 52` symbols**: `20` Zerodha EQ (`~3.2 GB/yr`) + `4` Dhan Index Chains (`~7.0 GB/yr`) + `16` Dhan Stock F&O (`~2.4 GB/yr`) + `12` Fyers MCX (`~2.4 GB/yr`) = **`~15.0 GB/yr` (`~42–60 MB/trading day`, zero CAS/overnight ticks stored)**. **Tier-B (`30` watchlist backups)** retains 100% lossless L5 for `180` days, then nightly `02:30 IST` rolls `>180d` Tier-B L5 partitions into lossless **`CompactL1Summary` (`~1.9 B/row`)** while keeping `1s`/`1m` OHLCV intact.
  - **Gold Feature Virtualization (`0 GB` Permanent Rolling Features) + `Float16` Non-Monetary Analytics + `>180d` `ZSTD(19)`:** Trivial rolling indicators (`EMA`, `RSI`, `ATR`, `VWAP`, `MACD`, `SuperTrend`, `Bollinger`) are **not** stored on disk — recomputed on-the-fly in RAM / Metal GPU via DataFusion + `tf-compute` (`< 15 ms/year`, `0 GB` permanent). Expensive/non-recomputable snapshots store bounded non-monetary columns in **`Float16` (`2 B` + `BYTE_STREAM_SPLIT` + `ZSTD(19)` cold)** (`<= 0.0005` rel error, saturated to `±65504.0`). **All monetary/price/strike/GEX/cash/tax columns remain strictly lossless `Int64` paise / `Price(i64)` (`ARCH-02` untouched).**
  - **Combined 5-Year Bootstrap Budget (`ADR-C13-07`):** **`~15.0 GB/yr` live + `~14.0 GB` cold 4-yr `2021–2024` (`~3.5 GB/yr × 4`, on-the-fly Black-76 L5 synthesis = `0 GB` pre-expanded synthetic ticks) = `~29.0 GB` 5-yr bootstrap (`<= 45 GB` ceiling on `256 GB` SSD)** + **`< 25 MB` 5-yr rules corpus** + **`< 120 MB/yr` permanent PG metadata** + **`0 GB` permanent Gold features** *(supersedes historical `ADR-C13-06` `~14 GB/yr` = `~11.8 GB/yr` Silver + `~2.0 GB/yr` Gold; `ADR-C13-05` `~20 GB/yr`; `ADR-C13-04` `~32 GB/yr`)*.
  - **Zero Materialized Synthetic L5 On Disk:** `FULL_SYNTH` / `BACKFILL_SYNTH` L5 ticks are NEVER written as giant Parquet files; only compact 1m OHLCV+OI+IV anchors + `synth_gap_descriptors` Parquet are stored and reconstructed on-the-fly in memory/Metal via `ChaCha8Rng` + Black-76 + SVI.
  - **Bronze & PG Cold Retention (`host_probe` Continuous Scaling):** `3 × 112 KiB` `zstd 0.13` trained dictionaries (`Dhan`, `Zerodha`, `Fyers`) compress raw `.bin.zst`; `active_disk_cap_gb = floor(usable_free_disk_gb * 0.65)`; local Bronze retains **`7d` (`<= 300 GB`) / `14d` (`301–600 GB`) / `30d` (`> 600 GB`)**; active PostgreSQL stays **`< 2.5 GB`** via **`90d`** cold Parquet offload (`C21` tax tables remain permanently online, `< 50 MB/yr`). **`256 GB` free SSD holds `5+` full years locally inside `<= 125 GB` (`>= 131 GB` / `51%` free); `512 GB` free SSD holds `10+` full years locally.** C14 memo cache caps at **`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`** (`~60%` smaller). Portable switch uses **`tf-cli portable export` / `import`** via `usb_vault_crypt` (`/Volumes/TrueFillVault`) or optional `gdrive_ultra_crypt`.
- **Query & Alignment Bounds:** `~15M`-row NIFTY option-chain day (`~87 MB` under `CompactL5Codec` `~5.8 B/row`) scans in `< 500 ms` cold (`< 250 ms` expected) / `< 120 ms` OS-cached (`< 80 ms` expected) via DataFusion; `>= 99.5%` zero-copy `16_384`-byte `PageAlignedAllocator` Metal GPU hit rate.
- **Conservation Laws 1, 2, 5 & 6:** `DQ-01..07` gates (`>= 99.5%` coverage SLA), strict provenance `LIVE_REAL (1) > HIST_REAL (2) > BACKFILL_SYNTH (3) > FULL_SYNTH (4)`, `CHECK (pit_leak_count = 0)` on `lakehouse_snapshots`, and 32-byte BLAKE3 Merkle `dataset_snapshot_hash` binding C10 `rules_snapshot_hash`.

---

## 9. ADRs & RFCs

### `ADR-C13-01` — Embedded Arrow + Zstd Parquet + Apache DataFusion Instead of External OLAP DB
- **Context:** Running a separate ClickHouse, QuestDB, or TimescaleDB cluster alongside PostgreSQL, Valkey, NATS, and Metal ML workers consumes gigabytes of Unified Memory on Apple Silicon and adds network serialization latency between storage and research engines.
- **Decision:** Store Silver and Gold layers as Zstd-compressed Apache Parquet files (`DELTA_BINARY_PACKED` + `RLE_DICTIONARY`, `128 MiB`/`500k` row groups) on local NVMe and query them in-process via pure-Rust **Apache DataFusion** with `16_384`-byte `PageAlignedAllocator` Arrow buffers feeding [C15](C15_apple_silicon_compute_engine.md) zero-copy Metal reads.
- **Alternatives Considered:** (1) PostgreSQL TimescaleDB hypertables — rejected (3–5x larger disk footprint and slower wide L5 option-chain scans); (2) ClickHouse Docker container — rejected (extra C++ daemon competing for unified RAM and complex non-Rust backup/snapshot hashing).
- **Quantified Consequences:** `~44×` `CompactL5Codec` v2 compression ratio (`~5.8 B/row`, `ZSTD(9)`/`ZSTD(15)`), `< 500 ms` full-day NIFTY option-chain scan, zero external OLAP daemon RAM overhead, and trivial Blake3 Merkle snapshot hashing over immutable files.
- **Reversibility:** Medium — query callers interact through `tf-lakehouse::query` rather than direct file paths.

### `ADR-C13-02` — Mandatory Immutable Bronze Layer Prior to All Transformations
- **Context:** Broker binary schemas evolve and parser bugs happen in production. Discarding raw frames after decoding means historical market data is permanently damaged and cannot be repaired.
- **Decision:** Persist untouched raw broker binary WS frames (`.bin.zst`), raw REST payloads, and raw NSE/BSE/MCX exchange downloads into an append-only Bronze layer before running any Silver parser or quality filter.
- **Alternatives Considered:** (1) Persist cleaned Silver `TickL5` only — rejected (any decoder bug corrupts historical archives irrecoverably).
- **Quantified Consequences:** Adds `~1.5–2.5 GiB/month` compressed NVMe usage while guaranteeing 100% deterministic re-parseability of every historical session forever.
- **Reversibility:** High — Bronze archival is decoupled via an independent NATS consumer.

### `ADR-C13-03` — Dual-Plane NATS Core (Live C09) + JetStream (`TF_TICKS_LIVE` / `TF_BROKER_EVENTS`)
- **Context:** Synchronizing disk writes on the hot live tick stream introduces tail-latency spikes into [C09 Kernel](C09_unified_deterministic_kernel.md), yet broker execution updates (`tf.broker.updates.*`) can never be dropped silently.
- **Decision:** Deliver live `TickL5` to C09 via zero-fsync NATS Core while mirroring ticks into a `4 h` / `8 GiB` `DiscardOld` JetStream buffer for crash-safe Bronze/Silver capture, and place execution reports on a separate `7 d` / `DiscardNew` JetStream stream (`TF_BROKER_EVENTS`).
- **Alternatives Considered:** (1) Synchronous JetStream Ack on C09 live tick path — rejected (adds `1–5 ms` disk jitter); (2) Pure fire-and-forget NATS Core for execution updates — rejected (risks losing fills during brief worker restarts).
- **Quantified Consequences:** `< 1 ms` p99 live tick fan-out, zero dropped broker fills, and complete isolation between live execution and disk/UI consumers.
- **Reversibility:** High — encapsulated behind `tf-lakehouse` publisher/subscriber wrappers.

### `ADR-C13-04` — Lossless `CompactL5Codec` v2 + Zero Materialized Synthetic L5 On Disk + Pluggable Zero-Lock-In Tiered Vault *(Storage budget superseded by `ADR-C13-05`)*
- **Context:** Naive `256 B` Parquet storage (`~1.92 GB/day`, `~475 GB/yr` Silver) plus `365d` local Bronze mandates a `4 TB NVMe` SSD, whereas TrueFill runs on **one machine at a time** (M2 Air, M4 Pro, M5 Max, or any future unknown Linux/macOS cloud VM) with `256 GB`–`512 GB+` free SSD and demands zero vendor lock-in to any single cloud provider.
- **Decision:** (1) Encode Silver L5 via lossless **`CompactL5Codec` (`ticks_l5_compact_v2`)** (tick-quantized deltas + spread ladders + lot-multiples + `FLAG_SUBTICK_EXACT = 0x0020` escape, `~5.8 B/row`, **`~44×`** under `ZSTD(9)` hot / `ZSTD(15)` cold) across [C22](C22_autonomous_instrument_screener.md)'s ultra-lean 3-tiered universe (**`~75–110 MB/day` = `~20–28 GB/yr` Silver, nominal `~24 GB/yr` + `~8 GB/yr` Gold = `~32 GB/yr` total**); (2) **never materialize `FULL_SYNTH` / `BACKFILL_SYNTH` L5 ticks on disk** — store only 1m anchors + `synth_gap_descriptors` and reconstruct on-the-fly in memory/Metal via `ChaCha8Rng` + Black-76 + SVI; (3) adopt **`3 × 112 KiB` `zstd 0.13` dictionaries** (`Dhan`, `Zerodha`, `Fyers`) with `host_probe`-scaled `7d`/`14d`/`30d` local Bronze retention and `90d`/`180d` PG cold Parquet offload (`C21` tax online `< 50 MB/yr`); and (4) abstract offsite/portable remotes behind **`StorageRemoteProfile`** (`usb_vault_crypt` `/Volumes/TrueFillVault` + optional `gdrive_ultra_crypt` with 1-command `tf-cli archive migrate-off-gdrive` and offline `tf-cli portable export`/`import`).
- **Alternatives Considered:** (1) Requiring a `4 TB` external Thunderbolt NVMe + `365d` local Bronze — rejected (unnecessary hardware cost and breaks MacBook Air portability); (2) Mandatory Google Drive storage — rejected (cloud lock-in risk).
- **Quantified Consequences:** `~15×` smaller total annual footprint (`~32 GB/yr` vs `~475 GB/yr`), `3–4` full years on `256 GB` SSD (`<= 130 GB`), `5+` years on `512 GB` SSD (`<= 220 GB`), `100%` bit-exact `TickL5` round-trip, `0` wasted bytes on synthetic L5 ticks, and complete cloud independence.
- **Reversibility:** High — codecs and remotes are versioned behind `LakehouseCodec` and `StorageRemoteProfile`.

### `ADR-C13-05` — Ultra-Lean Storage v1 *(Superseded by `ADR-C13-06` `~14 GB/yr`)*: Gold Feature Virtualization, `Float16` Non-Monetary Analytics, Tier-B `> 180d` `CompactL1Summary` Aging & C14 Memo TTL
- **Context:** Even after `ADR-C13-04` brought total annual storage down to `~32 GB/yr` (`~24 GB/yr` Silver + `~8 GB/yr` Gold), storing trivially recomputable rolling indicators (`EMA`, `RSI`, `ATR`, `VWAP`, `MACD`, `SuperTrend`, `Bollinger`) on disk in `Float32`, keeping full L5 depth forever on secondary Tier-B watchlist backups, and holding verbose losing-trial trade-trace blobs in C14's `4–40 GiB` memo cache consumed `~37%` avoidable SSD space without improving live execution or active-universe fidelity.
- **Decision:** Adopt four orthogonal, lossless-where-it-matters reductions totaling **`~55–80 MB/day` = `~20 GB/yr` (`~17.2 GB/yr` Silver + `~2.8 GB/yr` Gold)** *(reduced from `~32 GB/yr`)*:
  1. **Gold Feature Virtualization + `Float16` Non-Monetary Analytics (`~8 GB/yr` → `~2.8 GB/yr`, `-65%`):** Stop materializing trivial rolling indicators (`EMA`, `RSI`, `ATR`, `VWAP`, `MACD`, `SuperTrend`, `Bollinger`) on disk; recompute on-the-fly in RAM / Metal GPU via DataFusion + `tf-compute` in `< 15 ms/year` (`0 B` on disk). Materialize only non-recomputable/expensive Gold snapshots (`1s`/`1m` `bars`, `option_chains` with Greeks at `1s` for Tier-A / `1m` for Tier-B, `regime_vectors`, `rl_trajectories`). Encode bounded non-monetary analytics/Greeks/ratios/normalized ML features (`iv`, `delta`, `gamma`, `vega_1pct`, `theta_day`, `rho_1pct`, `obi_l5_*`, `real_tick_ratio`, `svi_residual_iv`) as **`Float16` (`2 B` + `BYTE_STREAM_SPLIT` + `ZSTD(15)`)** (`<= 0.0005` relative error, safely saturating finite overflow at `±65504.0` and rejecting `NaN`). **Precision Boundary (`ARCH-02` untouched):** ALL monetary/price/strike/GEX/cash/tax columns remain strictly lossless `Int64` paise / `Price(i64)`.
  2. **Tier-B `> 180d` L5 → Lossless `CompactL1Summary` Aging (`~24 GB/yr` → `~17.2 GB/yr` Silver):** **Tier-A (`12` elite underlyings: `4` Dhan F&O + `5` Zerodha EQ + `3` Fyers MCX)** retains **100% bit-exact lossless `CompactL5Codec v2` (`5.80 B/row`) permanently across all years (`3–10+` years)**. **Tier-B (`30` watchlist backups)** retains **100% lossless L5 for `180` days**, then nightly **`02:30 IST`** rolls `> 180d` Tier-B L5 partitions into lossless **`CompactL1Summary` (`~1.9 B/row`: BBO + 5-level bid/ask imbalance + spread + volume/OI)** while keeping `1s`/`1m` OHLCV intact. Aging executes atomically (`_staging/*.parquet.tmp` → `fsync` → footer/row-count & BLAKE3 verify → POSIX `rename()` → PG commit before dropping source L5) and **defers any partition holding an active promotion backtest / C14 / C18 snapshot pin or promoted to Tier-A**.
  3. **C14 Search Memo Blob TTL Pruning & Smaller Disk Cap (`~60%` smaller):** Retain **100% of permutation BLAKE3 hashes, parameter vectors, and summary metrics forever**, while pruning verbose trade-trace memo blobs of **pruned/losing trials after `90d`**. Lower C14 memo disk cap from `clamp(floor(usable_free_disk_gb * 0.05), 4, 40) GiB` to **`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`** (`7 GiB` @ `256 GB` free, `15 GiB` @ `512 GB` free).
  4. **Active PostgreSQL Cap (`< 2.5 GB`):** Weekly `90d` cold Parquet offload keeps active PostgreSQL `< 2.5 GB` (`C21` tax permanently online at `< 50 MB/yr`).
- **Alternatives Considered:** (1) Dropping Tier-B L5 immediately at `30d` — rejected (too short for quarterly watchlist promotion backtests); (2) Using `Float16` for prices/strikes/GEX — rejected (unacceptable rounding error; violates `ARCH-02`); (3) Pruning C14 hashes/metrics — rejected (breaks honest `global_n` DSR and anti-zombie dedup).
- **Quantified Consequences:** Fits **`5+` full years locally on a `256 GB` free SSD** (inside `<= 125 GB`, leaving `>= 131 GB` / `51%` free) and **`10+` full years on a `512 GB` free SSD**, with zero quality loss on the active Tier-A strategy universe, `< 15 ms/year` on-the-fly rolling indicator latency, and zero loss of C14 multiple-testing lineage.
- **Reversibility:** High — indicator materialization is a config toggle; `CompactL1Summary` aging retains raw Bronze/remote vault copies during retention; C14 memo blobs are rebuildable from Silver/Gold snapshots.

### `ADR-C13-06` — Ultra-Lean `~14 GB/yr` Storage v2: Lossless `DeltaTickDedup`, `>90d` Outer-Wing Aging (`ATM ± 6`) & Cold `>180d` `ZSTD(19)` *(Storage budget superseded by `ADR-C13-07`)*
- **Context:** While `ADR-C13-05` reduced storage to `~20 GB/yr` (`~17.2 GB/yr` Silver + `~2.8 GB/yr` Gold), repeated unchanged L5 snapshots, illiquid far-OTM option wings (`|offset| in 7..=10`) aged past 90 days, and `ZSTD(15)` cold partitions still left `~30%` lossless/near-lossless headroom on the table for solo-host SSD longevity.
- **Decision:** Adopt **Ultra-Lean Storage v2 (`~14 GB/yr` total = `~11.8 GB/yr` Silver + `~2.0 GB/yr` Gold + `< 120 MB/yr` permanent PG records; reduced from `~20 GB/yr`)** inside v1 ([SUB-C01-LANES-STORAGE-V2](subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md)):
  1. **Lossless `DeltaTickDedup`:** Skip unchanged L5 price/qty repeats while strictly preserving every trade volume tick (`volume_t > volume_{t-1}` / `ltq > 0`), `<= 1,000 ms` heartbeats, state-transition flags, and Blake3 seal + `dedup_skipped_count` metadata.
  2. **`>90d` Outer-Wing Option Aging:** Keep full lossless `CompactL5Codec v2` forever for `ATM ± 6` (`13` strikes × CE/PE); atomically roll unpinned outer wings (`|offset| in 7..=10`) older than `90d` down to `1m CompactL1Summary` (`_staging/` → `fsync` → Blake3/row-count verify → `rename()`).
  3. **Cold `>180d` `ZSTD(19)` + `DELTA_BINARY_PACKED` + `BYTE_STREAM_SPLIT` + `Float16`:** Rewrite cold unpinned partitions (`>180d`) at `ZSTD(19)` with `BYTE_STREAM_SPLIT` + `Float16` strictly on bounded non-monetary columns (`Int64` monetary/price/strike/GEX columns untouched per `ARCH-02`).
- **Alternatives Considered:** (1) Keeping `ZSTD(15)` and `ATM ± 10` full L5 indefinitely (`~20 GB/yr`) — rejected because it trims SSD runway from `8+` yrs to `5+` yrs on `256 GB`; (2) Dropping trade-less ticks without heartbeats — rejected (breaks staleness diagnostics).
- **Quantified Consequences:** **`8+` full years on a `256 GB` SSD**, **`16+` full years on a `512 GB` SSD**, zero loss of `ATM ± 6` full L5 fidelity, zero monetary precision loss, and `100%` intact C14/C18 snapshot-pin safety.
- **Reversibility:** High — `DeltaTickDedup` retains Blake3 lineage and aging skips pinned partitions.

### `ADR-C13-07` — Honest Top-20 Intraday Storage Budget (`~15 GB/yr` Live / `~29 GB` 5-Yr Bootstrap / `<= 45 GB` Cap on `256 GB` SSD)
- **Context:** Replacing the historical single-symbol-per-broker / `12 Tier-A` model with **Top-20 conviction intraday MIS per broker (`<= 52` active symbols)** plus a full 5-year historical backtest bootstrap (`2021–2024` cold + `2025+` live) requires an honest, bottom-up storage budget anchored to a single `256 GB` NVMe SSD with zero CAS/overnight tick bloat and zero vendor lock-in.
- **Decision:** Lock the canonical C13 storage budget to:
  1. **Live Intraday Capture (`~15.0 GB/yr` = `~42–60 MB/trading day`, zero CAS/overnight ticks stored):**
     - `20` Zerodha EQ MIS underlyings: **`~3.2 GB/yr`**
     - `4` Dhan Index Option Chains (`ATM ± 6` full L5 permanent, outer wings `>90d` aged to `1m CompactL1Summary`): **`~7.0 GB/yr`**
     - `16` Dhan Stock F&O underlyings: **`~2.4 GB/yr`**
     - `12` Fyers MCX COM underlyings: **`~2.4 GB/yr`**
  2. **`2021–2024` Cold Bootstrap (`~14.0 GB`):** 1m OHLCV + Bhavcopy + EOD OI at `~3.5 GB/yr × 4 = ~14.0 GB` with **on-the-fly Black-76 L5 synthesis = `0 GB` pre-expanded synthetic ticks on disk**.
  3. **Fixed & Metadata Footprints:** **`< 25 MB`** permanent 5-yr C10 rules corpus; **`< 120 MB/yr`** permanent PG 17 metadata (`C21` tax + rollups; terminal telemetry offloaded after `90d`); **virtualized Gold rolling features = `0 GB` permanent**.
  4. **Combined Bootstrap & Hard Ceiling:** `~15.0 GB/yr` live + `~14.0 GB` 2021–2024 cold = **`~29 GB` 5-year bootstrap**, strictly bounded by a **`<= 45 GB` local active cap on `256 GB` SSD** (preserving `>= 211 GB` free for OS, Docker, PostgreSQL WAL, and research scratch).
- **Alternatives Considered:** (1) Retaining `~14 GB/yr` estimate from the smaller `12 Tier-A` model — rejected (understates `<= 52` active Top-20 live capture); (2) Pre-materializing 2021–2024 synthetic L5 ticks — rejected (wastes hundreds of GB with zero added information over deterministic Black-76 + SVI reconstruction).
- **Quantified Consequences:** Exact honest `~15.0 GB/yr` live / `~29 GB` 5-yr bootstrap math, zero CAS/overnight tick pollution, `<= 45 GB` cap leaving ample headroom on `256 GB` SSD, and bit-exact replay parity.
- **Reversibility:** High — retention horizons and `active_disk_cap_gb` remain config-driven via `host_probe`.

### `RFC-C13-01` — Adaptive Zstd Dictionary Training for Intraday Bronze Binary Streams
- **Open Parameters:** Dictionary size (`64 KiB` vs `112 KiB`), retraining cadence (monthly per broker), and minimum file count (`>= 100` sample frames).
- **Experimental Protocol:** Benchmark trained per-broker `zstd 0.13` dictionaries (`3 × 112 KiB`) against standard `ZSTD(level=3)` across 10 full trading days of Dhan, Zerodha, and Fyers raw `.bin.zst` Bronze files.
- **Graduation Criteria:** Achieves `>= 20%` additional Bronze size reduction with `< 10%` CPU increase and clean self-describing dictionary ID headers for long-term decoding.

### `RFC-C13-02` — Live Streaming Gold Option-Chain Materialization (1-Second Micro-Greeks)
- **Open Parameters:** Cadence (`1 s` vs `5 s`), strike window (`ATM ±15` vs full chain), and memory cache TTL in Valkey (`tf:greeks:latest:{underlying}`).
- **Experimental Protocol:** Measure CPU/Metal overhead ([C15](C15_apple_silicon_compute_engine.md)) of publishing live 1-second Black-76 Greeks + GEX onto `tf.greeks.{underlying}` and writing Gold `option_chains` incrementally vs batch-building at EOD.
- **Graduation Criteria:** Live 1-second chain Greeks complete in `< 2 ms` p99 across `500` active strikes with zero measurable impact on P-core C09 tick latency.

### `RFC-C13-03` — Automated Cold-Partition Remote-Vault Prefetcher & Learned Zstd Dictionary Rotation Cadence
- **Open Parameters:** Prefetch lookahead window (`1` vs `3` trading days), remote restore bandwidth cap (`50 MiB/s`), `host_probe`-scaled LRU local cache budget (`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`), and `3 × 112 KiB` `zstd 0.13` dictionary rotation cadence (monthly vs quarterly per broker protocol version).
- **Experimental Protocol:** Replay multi-year C04/C17 research sweeps fetching cold `ZSTD(15)` partitions lazily from `usb_vault_crypt` (or optional `gdrive_ultra_crypt`), measuring cache hit rate, tail scan latency, and incremental Bronze dictionary compression gains after broker wire-format updates.
- **Graduation Criteria:** `>= 92%` prefetch hit rate hiding remote transfer latency (`< 650 ms` p95 cold-day DataFusion scan) with zero unrecoverable dictionary-ID mismatches during historical re-parse audits.

---

## 10. Verification & Acceptance Criteria

### 10.0 Approved Paper UI References (Daily Tasks & Storage View)
| Screen | Preview |
|---|---|
| `05-1` Daily Tasks & Storage — Running Smoothly | ![05-1 Daily Tasks Healthy](../design/paper/screens/05-daily-tasks-and-storage/05-1-daily-tasks-full-page-running-smoothly.png) |
| `05-2` Daily Tasks & Storage — Low-Disk Edge Cases & Alerts | ![05-2 Daily Tasks Low Disk](../design/paper/screens/05-daily-tasks-and-storage/05-2-daily-tasks-edge-cases-low-disk-alerts.png) |
| `05-3` Daily Tasks & Storage — Empty / Loading / Error | ![05-3 Daily Tasks Empty](../design/paper/screens/05-daily-tasks-and-storage/05-3-daily-tasks-empty-loading-error-states.png) |
| `05-4` Daily Tasks & Storage — Popups / Drawers / Interactions | ![05-4 Daily Tasks Drawers](../design/paper/screens/05-daily-tasks-and-storage/05-4-daily-tasks-popups-drawers-interactions.png) |

### 10.1 Unit & Property Tests
- [ ] Resampler unit tests verify IST-anchored `15m` NSE bars produce exactly `25` bars (`[09:15, 09:30) .. [15:15, 15:30)`), exclude `FLAG_PRE_OPEN` ticks, and emit valid `is_empty_bar = true` carry-forward bars only inside active C10 sessions.
- [ ] Property test (`proptest`) confirms Volume Bar carryover conservation (`sum(bar.volume) == session_total_volume`), Range Bar exact `H - L >= R` boundary, `i128` VWAP overflow safety, and `OBI_L5 in [-1.0, +1.0]`.
- [ ] Inline DQ unit suite exercises `DQ-01..DQ-06` and proves every invalid frame routes to `_quarantine/` without entering Silver.
- [ ] PIT `ASOF JOIN` property test (`10_000` random event/reference timestamp pairs) proves `available_at_ts > event_ts` rows are strictly invisible and that tampering with any single right-hand timestamp triggers `DATA_LEAKAGE_BLOCKED`.
- [ ] Blake3 Merkle `dataset_snapshot_hash` test proves permutation-invariance before sorting, sensitivity to any 1-byte file change, sensitivity to any change in C10 `rules_snapshot_hash`, and exact 32-byte `BYTEA` parity with C04/C14/C17/C18 schemas.
- [ ] Apple Silicon alignment test verifies `100%` of Silver/Gold Arrow buffers read through `tf_compute::PageAlignedAllocator` satisfy `(ptr as usize) % 16_384 == 0` and `capacity_bytes % 16_384 == 0` (`tf_c15_unaligned_copy_total == 0`).

### 10.2 Integration & Contract Tests
- [ ] Re-parse determinism test rebuilds a full trading day of Silver `ticks_l5` from Bronze `.bin.zst` and verifies bit-identical Parquet row contents and Blake3 hashes.
- [ ] Backfill provenance precedence test verifies merging `HIST_REAL` and `BACKFILL_SYNTH` over existing `LIVE_REAL` ticks preserves `100%` of `LIVE_REAL` rows untouched.
- [ ] `rclone crypt` integration test runs upload -> `rclone check` -> Sunday restore drill against a local encrypted test remote and verifies `offsite_restore_drills.passed == true`.

### 10.3 Performance Benchmarks
- [ ] Embedded DataFusion benchmark scans 1 full expiry day of NIFTY option-chain L5 Parquet (`~15_000_000` rows) on local NVMe in `< 500 ms` cold (`< 120 ms` warm).
- [ ] End-to-end NATS Core fan-out benchmark sustains `250_000` `TickL5`/sec with `< 1 ms` p99 latency to C09 while a slow UI client drops frames independently.
- [ ] Compacted `CompactL5Codec` v2 (`ZSTD(9)` hot / `ZSTD(15)` cold) Parquet files achieve `~44×` compression (`~5.8 B/row`) vs `256 B` in-memory `TickL5` with bit-exact round-trip (`FLAG_SUBTICK_EXACT = 0x0020`).

### 10.4 Chaos & Failure Drills ([C20](C20_chaos_verification_harness.md))
- [ ] **Mid-Flush `SIGKILL` Drill:** Send `kill -9` to `market-ingestor` repeatedly during Silver micro-batch writes -> restart sweeps `_staging/*.tmp`, replays Bronze spill, leaves `0` corrupt Parquet files and `0` missing ticks.
- [ ] **NVMe Disk-Full Simulation Drill:** Simulate `< 15%` NVMe free space -> C13 fires `P0`, pauses C11 Lane 3, and preserves C09 live trading + Postgres WAL headroom.
- [ ] **Corrupt Offsite Blob Drill:** Flip 1 byte in a test offsite `rclone` archive -> Sunday restore drill fails with `P0`, clears `offsite_verified_at`, blocks local Bronze pruning, and re-uploads clean local file.

### 10.5 Component Definition of Done (DoD)
Aligned with the universal 8-gate contract in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md):
1. **Gate 1 — Spec Parity:** Bronze/Silver/Gold directory tree, Arrow schemas, `CompactL5Codec` (`ticks_l5_compact_v2`, `DELTA_BINARY_PACKED`/`RLE_DICTIONARY`/`ZSTD(3/9/15)`), `m0009` 5-table schema (`CHECK (pit_leak_count = 0)`), `tf.bars.*`/`tf.greeks.*`/`tf.lakehouse.*`, `tf:lakehouse:*`, and `secret/truefill/c13/rclone_crypt` match C13 and [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) 1:1.
2. **Gate 2 — Code Hygiene:** `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `i128` overflow-safe VWAP; zero raw secrets in logs or Bronze exchange error paths.
3. **Gate 3 — Static, Arch & Supply-Chain:** `make check`, `make arch` (`ARCH-02`, `ARCH-05`, `ARCH-12`), and `make deny` (`arrow 60.1.0` / `parquet 60.3.0` / `datafusion 56.0.0` Apache-2.0 lockstep) pass on both native macOS ARM64 and Linux Docker CI.
4. **Gate 4 — Unit, Property & Causality Tests:** `make verify` passes IST bar anchoring (`25` NSE `15m` bars), Volume/Range `proptest`, `DQ-01..07`, `10,000`-pair PIT `ASOF JOIN` anti-leakage, BLAKE3 Merkle invariance, and `16_384`-byte alignment proofs.
5. **Gate 5 — Real-Infra Integration & Migrations:** `make check-migrations` passes reversible `m0009` (`up -> down -> up`) on PostgreSQL 17; JetStream `DiscardNew` check, Bronze-to-Silver bit-exact re-parse, and `rclone crypt` Sunday restore drill pass.
6. **Gate 6 — Benchmarks & Storage Gates:** `criterion 0.8` proves `< 500 ms` cold / `< 120 ms` warm `15M`-row NIFTY scan, `< 1 ms` p99 NATS Core fan-out at `250k ticks/s`, and `~44×` (`~5.8 B/row`) `CompactL5Codec` v2 `ZSTD(9)`/`ZSTD(15)` compression with bit-exact round-trip.
7. **Gate 7 — OpenAPI Contracts & Docs:** `make contracts` (`scripts/dump-and-diff-openapi.sh`) yields `0` diff across `/api/v1/lakehouse/{snapshots,quality,query}`; zero broken relative links.
8. **Gate 8 — Solo-Ops Runbook, Metrics & Chaos Drills:** `tf_c13_*`, `tf_nats_stream_bytes_ratio`, `tf_updater_*`, and `tf_lakehouse_nvme_free_pct` Prometheus metrics wired to C12 `P0`–`P2`; `SIGKILL` mid-flush, `< 15%` NVMe disk-full, corrupt offsite blob, and Postgres outage (C20 Drill 10) drills pass with solo recovery runbook.

---

## 11. Traversal

- **Previous:** [C12 — Notification & Alerting Engine](C12_notification_alerting_engine.md) | **Next:** [C14 — Permutation & Search Registry](C14_permutation_search_registry.md)
- **Deep Recursive Sub-Spec:** [C10 / C11 / C12 / C13 Sub-Spec — Rules, Jobs, Alerts & Lakehouse Spec](subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [SUB-C22 — Screener Scoring, Storage & Portable Sync](subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md) | [C01/C13 Segregated WS Lanes & Storage v2](subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md)
- **Implementation Plan & Beads:** [P1 — C13 Lakehouse & 18 Updaters](../implementation_plan/phase1/P1_f6_f7_c13_lakehouse_and_updaters.md) (`tf-p1-f6..f7`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Async Events & Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [API & Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md) | [Coding & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Perf & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Connected Components:** [C01 Brokers](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C04 Strategies](C04_automated_strategy_discovery.md) | [C05 ML](C05_strategy_ml_runtime_management.md) | [C06 Regime](C06_market_regime_engine.md) | [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Rules](C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C14 Registry](C14_permutation_search_registry.md) | [C15 Apple Silicon](C15_apple_silicon_compute_engine.md) | [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md) | [C20 Chaos](C20_chaos_verification_harness.md) | [C22 Screener](C22_autonomous_instrument_screener.md) | [C23 Data Analytics](C23_data_analytics_and_readiness.md)
