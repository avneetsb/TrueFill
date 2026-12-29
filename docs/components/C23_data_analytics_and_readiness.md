# C23 — Data Analytics, Coverage Ledger & 4-Stage Readiness Gates

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C23` |
| **Build Phase** | **Phase 1** (Core coverage, gap ledger, option-chain health, 4-stage readiness gates) + progressive hooks for [C04](C04_automated_strategy_discovery.md), [C05](C05_strategy_ml_runtime_management.md), [C02](C02_oms_l5_simulator.md), and [C18](C18_lifecycle_broker_approval_gates.md) |
| **Primary Crate** | `crates/tf-analytics` (`#![forbid(unsafe_code)]`, `20` safe + `2` unsafe = `22` total workspace crates) |
| **Helper Modules** | `tf_analytics::{config, types, scanner, coverage, gaps, option_chain, feed_quality, readiness, storage_health, export, repo}` |
| **Service Binaries** | `tf-event-worker` (`services/event-worker`: C11 Lane 2 DAGs at `02:45 IST` nightly & `08:40 IST` pre-market readiness refresh); `tf-api-gateway` (`services/api-gateway`: REST/WS `/api/v1/analytics/*`); `tf-cli` (`bins/tf-cli`: `tf-cli analytics {coverage|gaps|readiness|verify}`) |
| **Docker Containers / macOS `launchd` Daemons** | Docker: `truefill-event-worker`, `truefill-api-gateway`, `truefill-db` (`PostgreSQL 17`), `truefill-redis` (`tf:c23:*`), `truefill-nats` (`tf.analytics.*`); Native macOS readers: `com.truefill.trading-engine` & `com.truefill.research-worker` (read-only gate checks) |
| **SeaORM Migration ID(s)** | `m0022_tf_c23_data_analytics_and_journal_rollups.rs` (**5 C23 tables**: `data_coverage_daily`, `data_coverage_gaps`, `option_chain_health_daily`, `pipeline_readiness_gates`, `feed_quality_anomalies_daily`) |
| **Lint Policy** | `#![forbid(unsafe_code)]` (`[lints] workspace = true`: `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `await_holding_lock`, `exit`, `dbg_macro` = `"deny"`; integer `bps`, `Paise(i64)`, and `u32` counts for coverage/health math; explicit `Float16` saturation monitor) |
| **Profitability Pillar** | **(C) Capital Survival & Tail Protection** (Primary) + **(D) Solo-Ops Automation** & **(B) Cost & Storage Leakage Reduction** ([Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Deep Recursive Sub-Spec** | [C23 Sub-Spec — Coverage, Gap Classification & 4-Stage Readiness Gates](subspecs/C23_coverage_gap_and_readiness_gates_spec.md) |
| **Implementation Plan & Beads** | [P1 — C23 Data Analytics & Readiness](../implementation_plan/phase1/P1_f12_c23_data_analytics.md) (`tf-p1-f12`, `tf-p1-f12-t1..t8`) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Scaffold Reuse** | `PostgreSQL 17`, `Valkey 8` (`tf:c23:*`), `NATS JetStream` (`tf.analytics.*`), `parquet 60.3.0` footer-only metadata reader, `app-jobs` (C11 Lane 2), `app-io` (JSON/CSV export), `app-audit`, `app-auth`, `app-http`, `app-telemetry` |
| **Upstream Deps** | [C01 Brokers](C01_broker_gateway_market_data.md), [C08 Ledger](C08_decision_ledger_post_exit_rl.md), [C10 Market Rules](C10_bitemporal_market_rules_ledger.md), [C11 Jobs](C11_resumable_job_workflow_engine.md), [C13 Lakehouse](C13_medallion_data_pipeline.md), [C15 Compute](C15_apple_silicon_compute_engine.md), [C22 Screener](C22_autonomous_instrument_screener.md) |
| **Downstream Users** | [C04 Discovery](C04_automated_strategy_discovery.md), [C05 ML](C05_strategy_ml_runtime_management.md), [C12 Alerts](C12_notification_alerting_engine.md), [C17 AutoFactory](C17_autonomous_alpha_loop.md), [C18 Gates](C18_lifecycle_broker_approval_gates.md), [C19 Kill Switch](C19_failsafe_kill_switch.md), [UI](UI_operator_command_center.md) (View 13: `Data Analytics`, `/data-analytics`) |

---

## 1. PRD — Plain-English Purpose & Solo-Trader Mission

### 1.1 Plain-English Problem Statement
As a solo trader running TrueFill on a single auto-detected host (`256 GB` or `512 GB`+ SSD), market data silently degrades in ways ordinary disk-usage graphs never reveal:
1. **Silent Session Holes:** A broker WebSocket drops for 18 minutes during a volatile NIFTY expiry, leaving a half-empty Parquet partition that poisons backtest fill ratios and ML labels unless caught immediately.
2. **Blended Provenance Blindness:** Synthetic backfill bars (`BACKFILL_SYNTH`, `FULL_SYNTH`) can quietly slip into a dataset intended for model training or live-certification gates if coverage reports only count "total rows" instead of exact provenance share.
3. **Hidden Option-Chain & `Float16` Corruption:** Missing wing strikes inside `ATM ± 10`, wide SVI fit residuals, cross-broker quote divergence, or extreme near-expiry Greeks silently clipped to `±65504.0` / `Inf` / `NaN` inside Gold `Float16` Parquet columns break Black-76 pricing and volatility surfaces.
4. **Guesswork Go/No-Go Decisions:** Without a single authoritative readiness gate, an operator wastes hours clicking through folders at `08:45 IST` trying to answer four simple questions:
   - *What data do I have right now (and from which broker & provenance)?*
   - *What exact intervals are missing per symbol, and was each gap a holiday or a real outage?*
   - *How healthy are my option chains, **2021–2026+ historical rules & data readiness**, cold-archive Black-76 synthesis, 4 WS lanes (`<= 52` active symbols), CAS exclusions, and **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)** footprint?*
   - *Can I safely run **Backtesting**, **Model Training**, **Paper Trading**, and **Live Trading** right now?*

**C23 is TrueFill's zero-copy data truth ledger and fail-closed 4-stage readiness gatekeeper.** By scanning Parquet footers and partition manifests *without duplicating a single tick*, C23 builds compact **`< 15 MB/yr` PostgreSQL 17 rollup metadata**, classifies every missing interval against [C10](C10_bitemporal_market_rules_ledger.md) exchange calendars, offers one-click [C11](C11_resumable_job_workflow_engine.md) backfill orchestration, monitors option-chain `ATM ± 10` health and `Float16` saturation, and publishes deterministic boolean **Go/No-Go** readiness verdicts consumed fail-closed by [C04](C04_automated_strategy_discovery.md), [C05](C05_strategy_ml_runtime_management.md), [C17](C17_autonomous_alpha_loop.md), and [C18](C18_lifecycle_broker_approval_gates.md).

### 1.2 Target User Stories & Operator Outcomes
- **Solo Operator (`<= 15 min/day`):** Opens View 13 (`Data Analytics`, `/data-analytics`) or runs `tf-cli analytics readiness` at `08:42 IST` to get an instant green/amber/red verdict across all 4 pipeline stages (`Backtesting`, `Model Training`, `Paper Trading`, `Live Trading`) with exact plain-English blocking reasons.
- **Data Reliability Owner:** Sees every missing interval separated from exchange holidays/Muhurat closures, sees whether it is backfillable via broker REST or synthetic SVI fallback, and triggers a safe idempotent [C11](C11_resumable_job_workflow_engine.md) backfill in one click.
- **Quant Researcher ([C04](C04_automated_strategy_discovery.md) / [C05](C05_strategy_ml_runtime_management.md) / [C17](C17_autonomous_alpha_loop.md)):** Cannot accidentally launch a backtest on a corrupt partition or train an ML/RL model on insufficient real provenance, zero-regime data, or `Float16`-saturated Greeks — the gate blocks fail-closed before compute starts.
- **Storage Steward (`256 GB` / `512 GB` SSD):** Verifies real disk consumption against the **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` ceiling on `256 GB` SSD)** budget *(prior `~14 GB/yr` / `~20 GB/yr` superseded)*, tracks `DeltaTickDedup` skip ratios, `>90d` outer-wing aging (`ATM ± 10` → `ATM ± 6` full L5), `>180d` `ZSTD(19)` cold rewrite progress, **cold-archive Black-76 L5 synthesis readiness (`2021–2024`)**, **CAS exclusion audit metrics**, and **`ws-lane-health` (`<= 52` active symbols)** (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL` from `ws_lane_assignments` / `ws_lane_failover_events`).

### 1.3 Success Metrics
| Outcome Metric | Concrete Target | Verification Method |
|---|---|---|
| Tick duplication overhead | `0` duplicated ticks (`0 B` raw tick storage inside PG) | Schema & scanner code audit |
| Permanent C23 PostgreSQL footprint | **`< 15 MB/yr`** (heap + indexes for 42 Tier-A/B + Tier-C aggs + gaps + health + gates) | Annualized row-size proof & `pg_total_relation_size` check |
| Nightly full-universe footer scan (`02:45 IST`) | `< 12 s` p99 on NVMe (metadata-only Parquet footer reads) | Integration benchmark on 1-year fixture |
| Pre-market readiness refresh (`08:40 IST`) | `< 3 s` p99 (Valkey + PG + live broker probe) | C11 Lane 2 SLA metric |
| `Float16` `Inf`/`NaN`/`±65504.0` silent leakage | `0` undetected clips in Gold `option_chains` / `features` | Unit + fault-injection saturation test |
| Stale/failed gate fail-closed compliance | `100%` block on `BACKTESTING` / `MODEL_TRAINING` / `PAPER_TRADING` / `LIVE_TRADING` | Gate consumer contract tests (`C04`/`C05`/`C17`/`C18`) |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Under [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), **bad data is silent capital destruction**: one poisoned training run wastes overnight compute and promotes a fragile strategy that bleeds real capital. C23 protects **`<= 15 min/day` ops** and net-of-cost compounding through three guarantees:
1. **Zero Morning Guesswork:** The `08:40 IST` pre-market readiness refresh verifies all 3 segment-locked brokers (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX), broker capital freshness (`<= 30 s`), previous-day coverage (`>= 99.00%`), zero open `P0` gaps, SEBI checklist status, and [C21](C21_indian_itr_tax_accounting.md) prior-day reconciliation *before* the operator sits down.
2. **Zero Garbage-In Research Cycles:** [C04](C04_automated_strategy_discovery.md), [C05](C05_strategy_ml_runtime_management.md), and [C17](C17_autonomous_alpha_loop.md) consume C23 readiness verdicts before burning Apple Silicon / CPU hours, ensuring every backtest uses clean checksum-verified history and every ML/RL model trains strictly on `>= 95%` real provenance with `>= 3` market regimes and `>= 5%` stratified skipped signals from [C08](C08_decision_ledger_post_exit_rl.md).
3. **One-Click Self-Healing:** Open gaps surface with exact broker-API backfill feasibility so the solo operator recovers outages in one click (`POST /api/v1/analytics/gaps/{id}/backfill`) rather than writing ad-hoc scripts.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C23-01..08`)

#### `FR-C23-01` — Zero-Copy Parquet Footer & Partition Manifest Scanner
- Reads **only** Parquet file footers (`SerializedFileReader` / `ParquetMetaData` row-group statistics, key-value metadata, column min/max/null counts, and BLAKE3 manifest entries from [C13](C13_medallion_data_pipeline.md) `lakehouse_snapshots`) without materializing raw tick row arrays into RAM or PostgreSQL.
- Guarantees **`0` duplicated ticks** and caps permanent C23 PostgreSQL rollup metadata at **`< 15 MB/yr`** (see [SUB-C23 Section 4](subspecs/C23_coverage_gap_and_readiness_gates_spec.md) for exact byte math).
- Skips half-written `_staging/*.parquet.tmp` files and coordinates read snapshots against `02:30 IST` Tier-B aging locks (`EC-C23-02`).

#### `FR-C23-02` — Per-Symbol Daily Coverage & Provenance Mix
- Computes exact integer coverage in basis points (`0..=10_000`) and provenance breakdown across all **3 segment-locked brokers** (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX) covering:
  - **Top-20 active intraday `MIS` universe per broker (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX Non-Agri)** — individual row per `(trade_date, exchange, underlying)`
  - **`30` Tier-B** underlyings — individual row per `(trade_date, exchange, underlying)`
  - **Tier-C `1m` bars** (`<= 650` symbols) — compact per-`(exchange, segment)` aggregate row inside PostgreSQL (`__TIER_C_AGG__`) plus on-demand zero-copy Parquet footer scan for `/api/v1/analytics/coverage/symbol/{key}`
- Tracks exact integer provenance shares summing to **`10_000 bps`**:
  - `LIVE_REAL = 1` (real-time broker WebSocket capture)
  - `HIST_REAL = 2` (official exchange Bhavcopy / verified broker historical REST)
  - `BACKFILL_SYNTH = 3` (deterministic synthetic gap patch via `synth_gap_descriptors`)
  - `FULL_SYNTH = 4` (fully synthesized historical option chain window)
  - `MISSING = 0` (uncovered expected session seconds)
- Anchors `expected_session_secs` strictly to [C10](C10_bitemporal_market_rules_ledger.md) bi-temporal exchange calendars (NSE/BSE `22_500 s`, MCX DST-aware `52_200 s` EDT / `53_700 s` EST [or `50_400 s` / `51_900 s` effective window], Muhurat custom slot, holiday/weekend `0 s`).

#### `FR-C23-03` — Automatic Gap Detection, Classification & One-Click C11 Backfill Trigger
- Detects any contiguous missing interval `>= c23.min_gap_detect_secs` (default `60 s` during continuous trading; `0` false positives on holidays/lunch/pre-open gaps via C10).
- Classifies each gap with `GapKind` (`BrokerWsDisconnect`, `RestRateLimited`, `ExchangeFeedHalt`, `PartialSessionOutage`, `MissingBhavcopy`, `MissingOptionChain`, `CorruptParquetChecksum`, `StagingOrphanDetected`, `ClockSkewDropped`, `CorpActionUnadjusted`), assigns severity (`P0`, `P1`, `P2`, `INFO`), and records `backfill_strategy` (`BROKER_REST`, `EXCHANGE_EOD`, `SVI_SYNTH_DESCRIPTOR`, `MANUAL_IMPORT`, `NONE`).
- Provides one-click idempotent backfill dispatch (`POST /api/v1/analytics/gaps/{id}/backfill`) submitting a deduplicated [C11 Lane 2](C11_resumable_job_workflow_engine.md) job keyed by `(gap_id, backfill_strategy)` with a strict concurrency lock preventing duplicate simultaneous backfills (`EC-C23-06`).

#### `FR-C23-04` — Option Chain Strike Completeness (`ATM ± 10` × Expiries)
- Audits active option chains across `ATM ± 10` strikes (`21` strikes × `CE`/`PE` = `42` contracts per expiry) for Near + Next expiries (Tier-A) and Near expiry (Tier-B).
- Records `expected_strikes`, `present_strikes`, `quoted_both_sides_bps`, `iv_valid_bps`, `greeks_valid_bps`, `svi_p95_residual_bps`, `svi_max_residual_bps`, and `oi_zero_strike_count`.
- Flags chains with completeness `< c23.backtest_min_atm_chain_bps` (`9_000 bps`) or `svi_p95_residual_bps > c23.max_svi_p95_residual_bps` (`150 bps`).

#### `FR-C23-05` — Feed Quality, Cross-Broker Divergence & `Float16` Saturation Monitor
- Compares concurrent overlapping reference quotes (spot/futures mid-price and exchange timestamps) across available broker feeds (`Dhan=1`, `Zerodha=2`, `Fyers=3`) computing `cross_broker_mid_diff_bps` and clock-skew `max_clock_skew_ms` (accounting for network jitter window, `EC-C23-04`).
- Scans Gold `option_chains` and `features` Parquet row-group min/max/null/NaN statistics (and sampled footer stats for `Float16` columns) to explicitly count:
  - `float16_inf_count` (must equal `0`)
  - `float16_nan_count` (must equal `0`)
  - `float16_saturation_clips` (`|x| >= 65_504.0`; must equal `0` for `MODEL_TRAINING` gate)
- Also counts `crossed_book_count`, `zero_price_count`, `duplicate_tick_count`, and `quarantined_rows_count` directly from [C13](C13_medallion_data_pipeline.md) `_quarantine/` manifests.

#### `FR-C23-06` — 4-Stage Fail-Closed Readiness Gates
Evaluates **4 independent boolean Go/No-Go gates** (`PASS`, `WARN`, `BLOCKED`) with full machine-readable blocking reasons and publishes them to PostgreSQL, Valkey (`tf:c23:readiness:{stage}`), and NATS (`tf.analytics.readiness.updated`). **Every consumer enforces fail-closed behavior** (stale cache > TTL or DB error = `BLOCKED`, `EC-C23-05`):

| Stage (`PipelineStage`) | Primary Consumers | Hard `PASS` Criteria (Exact Equations in [SUB-C23 §2](subspecs/C23_coverage_gap_and_readiness_gates_spec.md)) |
|---|---|---|
| **`BACKTESTING`** | [C04](C04_automated_strategy_discovery.md), [C17](C17_autonomous_alpha_loop.md) | `coverage_bps >= 9_500`, `live_plus_hist_real_bps >= 8_500`, `zero_corrupt_checksums == true`, `atm_chain_completeness_bps >= 9_000` (options), `rules_snapshot_present == true` |
| **`MODEL_TRAINING`** | [C05](C05_strategy_ml_runtime_management.md), [C17](C17_autonomous_alpha_loop.md) | `trading_days >= 250` (Tier-A EQ/Index) / `>= 180` (MCX), `coverage_bps >= 9_800`, `live_plus_hist_real_bps >= 9_500`, `distinct_regimes >= 3`, `float16_saturation_clips == 0`, `pit_leak_count == 0`, `zero_corrupt_checksums == true`, `rl_skipped_fraction_bps >= 500` (for RL, sourced from [C08](C08_decision_ledger_post_exit_rl.md)) |
| **`PAPER_TRADING`** | [C02](C02_oms_l5_simulator.md), [C17](C17_autonomous_alpha_loop.md), [C18](C18_lifecycle_broker_approval_gates.md) | `active_universe_fresh == true`, `c01_live_ws_connected >= 2`, `c10_calendar_today_valid == true`, `last_tick_age_ms < 3_000` |
| **`LIVE_TRADING`** | [C18](C18_lifecycle_broker_approval_gates.md), [C19](C19_failsafe_kill_switch.md), [UI](UI_operator_command_center.md) | `PAPER_TRADING == PASS` AND `all_3_brokers_healthy == true` AND `broker_capital_age_ms <= 30_000` AND `prev_day_coverage_bps >= 9_900` AND `open_p0_gaps == 0` AND `sebi_checklist_ok == true` AND `c21_recon_prev_day_ok == true` |

#### `FR-C23-07` — Storage Budget (`~15 GB/yr` Live / `~29 GB` 5-Yr Bootstrap), 5-Year Historical Readiness Matrix (`2021–2026+`), CAS Audit & `ws-lane-health` (`<= 52` Symbols)
- **5-Year Historical Rules & Data Readiness Matrix (`2021–2026+`):** Tracks epoch-by-epoch readiness across bitemporal Indian market rules (`2021–2024` cold archive via **on-the-fly Black-76 L5 synthesis**, **Aug 30, 2024** SEBI F&O eligibility [`MQSOS ₹75L`, `MWPL ₹1,500Cr`, `ADDV ₹35Cr`], **Budget 2023/2024/2026** STT transitions [`FUT 0.05%`, `OPT 0.15%` Apr 1, 2026], MCX CTT [`0.01%` fut / `0.05%` opt / `0.01%` exercised], lot/expiry day shifts, survivorship-free F&O additions/removals).
- **Cold-Archive Black-76 Synthesis & CAS Exclusion Audit Metrics:** Reports synthetic-vs-real provenance ratio per epoch, SVI calibration readiness for `2021–2024` on-the-fly L5 generation, and daily **CAS (Closing Auction Session) exclusion audit** (`0` entries, `0` modifies, `0` holds crossing CAS lockout windows).
- Reports live SSD consumption and tiering coverage by layer against **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)** and live **`ws-lane-health`** (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`) strictly scoped to **`<= 52` active symbols** (FYERS plan tier `STANDARD` vs `PRIME`, `RACE-23` failovers, shed rates, reconnect-storm pause status).

#### `FR-C23-08` — Read-Only JSON/CSV Readiness & Coverage Audit Report Export
- Streams deterministic, read-only audit reports (`JSON` or RFC 4180 `CSV` via `app-io`) covering coverage summaries, open/closed gaps, option-chain health scores, `Float16` saturation counts, and exact 4-stage readiness evaluations signed with a BLAKE3 report digest (`POST /api/v1/analytics/export-report` with `{ format: "JSON"|"CSV", from?, to?, include_gaps?, include_readiness? }`).
- Zero write side effects; safe to run during live market hours on `tf_paper_role` or operator JWT.

### 2.2 Configurable Parameters Specification (`[c23]`)
All parameters reside under `[c23]` and are validated at startup; out-of-range values abort startup cleanly (`ConfigValidationError`).

| Config Key | Type | Default | Unit | Valid `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `c23.min_gap_detect_secs` | `u32` | `60` | seconds | `[10..600]` | Continuous intervals missing `< threshold` are recorded as micro-jitter, not gap rows |
| `c23.backtest_min_coverage_bps` | `i32` | `9_500` | bps | `[8_000..10_000]` | Inclusive floor (`>= 95.00%`) for `BACKTESTING` gate |
| `c23.backtest_min_real_prov_bps` | `i32` | `8_500` | bps | `[5_000..10_000]` | Inclusive floor for `LIVE_REAL + HIST_REAL` share in `BACKTESTING` |
| `c23.backtest_min_atm_chain_bps` | `i32` | `9_000` | bps | `[7_000..10_000]` | Options-only completeness floor across `ATM ± 10` |
| `c23.train_min_days_tier_a` | `u16` | `250` | trading days | `[100..1_000]` | Min history depth for Tier-A equity/index `MODEL_TRAINING` |
| `c23.train_min_days_mcx` | `u16` | `180` | trading days | `[60..1_000]` | Min history depth for MCX commodity `MODEL_TRAINING` |
| `c23.train_min_coverage_bps` | `i32` | `9_800` | bps | `[9_000..10_000]` | Inclusive floor (`>= 98.00%`) for `MODEL_TRAINING` |
| `c23.train_min_real_prov_bps` | `i32` | `9_500` | bps | `[8_000..10_000]` | Inclusive floor for `LIVE_REAL + HIST_REAL` in `MODEL_TRAINING` |
| `c23.train_min_distinct_regimes` | `u8` | `3` | regimes | `[2..6]` | Minimum C06 distinct market regimes present in training window |
| `c23.train_min_rl_skipped_bps` | `i32` | `500` | bps | `[500..5_000]` | Matches C08 `rl_min_skipped_fraction` (`>= 5.00%` stratified skipped) |
| `c23.paper_min_ws_connected` | `u8` | `2` | brokers | `[1..3]` | Minimum connected C01 live WebSocket feeds for `PAPER_TRADING` |
| `c23.paper_max_tick_age_ms` | `u32` | `3_000` | ms | `[500..15_000]` | Strict `<` upper bound on latest market tick age |
| `c23.live_max_capital_age_ms` | `u32` | `30_000` | ms | `[5_000..60_000]` | Inclusive `<=` age ceiling on `LiveBrokerAccountState` (matches C03) |
| `c23.live_min_prev_day_cov_bps` | `i32` | `9_900` | bps | `[9_500..10_000]` | Prior trading day Tier-A coverage required for `LIVE_TRADING` |
| `c23.max_svi_p95_residual_bps` | `u32` | `150` | bps | `[25..500]` | Emits `WARN` on option-chain health card above threshold |
| `c23.max_cross_broker_diff_bps` | `u32` | `25` | bps | `[5..200]` | Flags `feed_quality_anomalies_daily` divergence event |
| `c23.max_clock_skew_ms` | `u32` | `250` | ms | `[25..2_000]` | Flags exchange-vs-local skew alert on feed health monitor |
| `c23.atm_wing_strikes` | `u8` | `10` | strikes/side | `[4..16]` | Default `ATM ± 10` (`21` strikes × CE/PE) health evaluation window |
| `c23.readiness_cache_ttl_sec` | `u32` | `120` | seconds | `[15..600]` | Beyond TTL without refresh, consumers fail closed to `BLOCKED` |
| `c23.max_pg_footprint_mb_yr` | `u32` | `15` | MB/yr | `[5..50]` | Self-audit budget alert (`P2`) triggered at `>= 85%` of cap |

### 2.3 Non-Functional Requirements (`NFR-C23-*`)
| Metric | Exact Target | Verification Method |
|---|---|---|
| Nightly `02:45 IST` footer scan | `< 12 s` p99 (1-year lakehouse, metadata-only) | Integration benchmark on seeded Parquet tree |
| Pre-market `08:40 IST` readiness refresh | `< 3 s` p99 (all 4 stages) | C11 Lane 2 runtime telemetry |
| REST `/api/v1/analytics/readiness` | `< 15 ms` p99 (Valkey read-through) | API gateway load test |
| C23 PostgreSQL growth | **`< 15 MB/yr`** (heap + indexes combined) | `pg_total_relation_size` automated test |
| Raw tick duplication | `0` rows / `0` bytes | Schema invariant & `arch-tests` check |
| Numeric safety | `#![forbid(unsafe_code)]`; integer `bps`/`Paise(i64)`/`u32` math; zero `NaN`/`Inf` emitted | Clippy + unit property tests |

---

## 3. Out of Scope, Assumptions & Planned Deferrals

### 3.1 Out of Scope
- **Raw Tick Ingestion & Parquet Writing:** Owned by [C01](C01_broker_gateway_market_data.md) and [C13](C13_medallion_data_pipeline.md). C23 is strictly read-only over Silver/Gold Parquet files.
- **Universe Tier Allocation & Hardware Scaling:** Owned by [C22](C22_autonomous_instrument_screener.md) and `crates/tf-compute::host_probe`.
- **Executing Backfill HTTP Calls Directly:** C23 classifies gaps and enqueues deduplicated jobs into [C11](C11_resumable_job_workflow_engine.md); C01/C13 workers perform the actual network fetch and `_staging/` atomic write.
- **Strategy Promotion Certificates & Kill Switch Trips:** Owned by [C18](C18_lifecycle_broker_approval_gates.md) and [C19](C19_failsafe_kill_switch.md), which *consume* C23 readiness verdicts.
- **Tax Reconciliation Math:** Owned by [C21](C21_indian_itr_tax_accounting.md); C23 reads only the boolean `c21_recon_prev_day_ok` flag.

### 3.2 Explicit Preconditions & Runtime Checks (`PRE-C23-01..06`)
| ID | Precondition | Exact Runtime / Startup Check | Failure Action |
|---|---|---|---|
| `PRE-C23-01` | [C10](C10_bitemporal_market_rules_ledger.md) `RulesSnapshot` loaded with current trading-day exchange calendar & DST rules. | Verify `tf:rules:snapshot:latest_hash` non-zero and covers `[today - 1, today]`. | Mark `c10_calendar_today_valid = false`; `PAPER_TRADING` & `LIVE_TRADING` evaluate `BLOCKED`. |
| `PRE-C23-02` | [C13](C13_medallion_data_pipeline.md) `lakehouse_snapshots` manifest readable and Silver/Gold root paths exist. | Verify root dir readable + manifest query succeeds before footer scan. | Abort scan keeping previous rollup rows; mark `zero_corrupt_checksums = false` if unreachable (`BACKTESTING`/`MODEL_TRAINING` = `BLOCKED`). |
| `PRE-C23-03` | [C22](C22_autonomous_instrument_screener.md) `ActiveUniverseSnapshot` present with valid BLAKE3 `snapshot_hash`. | Verify `tf:c22:universe:active` hash and `as_of_date` freshness (`<= 1` trading day). | Mark `active_universe_fresh = false`; `PAPER_TRADING` & `LIVE_TRADING` evaluate `BLOCKED`. |
| `PRE-C23-04` | Nightly `02:30 IST` Tier-B aging job has either completed or released its partition lock. | Check C11 job status (`tier_b_aging_in_progress`) before scanning aged dirs. | Skip locked partition, defer re-scan by `180 s` (`max 3` retries), emit C12 `P2` if still locked (`EC-C23-02`). |
| `PRE-C23-05` | [C01](C01_broker_gateway_market_data.md) / [C03](C03_indian_rms_span_charges.md) live telemetry (`ws_connected`, `last_tick_age_ms`, `broker_capital_age_ms`) accessible for `08:40 IST` refresh. | Read Valkey telemetry keys; missing keys default to worst-case (`0` connected, `u32::MAX` age). | Fail closed: `PAPER_TRADING` / `LIVE_TRADING` = `BLOCKED`. |
| `PRE-C23-06` | [C08](C08_decision_ledger_post_exit_rl.md) RL Gold manifest & [C21](C21_indian_itr_tax_accounting.md) prev-day recon flag accessible when enabled. | Read latest RL manifest `skipped_fraction_bps` and C21 `recon_status`; missing C21 blocks `LIVE_TRADING` (never assumed `true`). | Fail closed (`LIVE_TRADING` = `BLOCKED`; `MODEL_TRAINING` RL track = `BLOCKED`). |

### 3.3 Full v1 Scope Confirmation (Zero Deferrals)
All requirements (`FR-C23-01..08`, `NFR-C23-*`), all 5 `m0022` PostgreSQL tables, zero-copy footer scanning, gap classification & one-click C11 backfill, option-chain health, `Float16` saturation checks, **4-stage readiness gates**, **`ws-lane-health` monitoring**, **5-Year Historical Rules & Data Readiness Matrix (`2021–2026+`)**, and **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)** tiering coverage breakdowns (`GET /api/v1/analytics/ws-lane-health`, `GET /api/v1/analytics/rules-readiness-matrix`, `GET /api/v1/storage/tiering-breakdown`) are **100% specified and in v1 scope with zero deferrals**.

---

## 4. Architecture, Rust Crate Layout & Types

### 4.1 Exact Rust Crate Layout (`crates/tf-analytics`)
```text
crates/tf-analytics/
├── Cargo.toml             # publish = false, #![forbid(unsafe_code)], parquet 60.3.0, workspace lints
└── src/
    ├── lib.rs             # Public AnalyticsEngine facade & error types
    ├── config.rs          # AnalyticsConfig ([c23] validation, exact [min..max] invariants)
    ├── types.rs           # PipelineStage, ReadinessStatus, GapKind, CoverageDailyRow, ReadinessGateEvaluation, AnalyticsReportDto
    ├── scanner.rs         # FR-C23-01 zero-copy Parquet footer & manifest reader (no row materialization)
    ├── coverage.rs        # FR-C23-02 integer bps coverage + 5-bucket provenance mix calculator
    ├── gaps.rs            # FR-C23-03 C10 holiday-aware gap detector, classifier & C11 backfill enqueue
    ├── option_chain.rs    # FR-C23-04 ATM ± 10 strike completeness, IV/Greeks & SVI residual health
    ├── feed_quality.rs    # FR-C23-05 cross-broker mid divergence, clock skew & Float16 saturation monitor
    ├── readiness.rs       # FR-C23-06 4-stage fail-closed boolean Go/No-Go gate evaluator
    ├── storage_health.rs  # FR-C23-07 Ultra-Lean ~15 GB/yr live / ~29 GB 5-yr (<= 45 GB cap) + ws-lane-health (<= 52 sym) + < 15 MB/yr PG self-audit
    ├── export.rs          # FR-C23-08 deterministic read-only JSON/CSV report builder + BLAKE3 digest
    └── repo.rs            # SeaORM/sqlx persistence for m0022 (5 tables) + Valkey cache + NATS emitter
```

### 4.2 Key Rust Structs, Enums & Traits
```rust
use chrono::NaiveDate;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum PipelineStage {
    Backtesting = 1,
    ModelTraining = 2,
    PaperTrading = 3,
    LiveTrading = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum ReadinessStatus {
    Pass = 1,
    Warn = 2,
    Blocked = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum GapKind {
    BrokerWsDisconnect = 1,
    RestRateLimited = 2,
    ExchangeFeedHalt = 3,
    PartialSessionOutage = 4,
    MissingBhavcopy = 5,
    MissingOptionChain = 6,
    CorruptParquetChecksum = 7,
    StagingOrphanDetected = 8,
    ClockSkewDropped = 9,
    CorpActionUnadjusted = 10,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProvenanceMixBps {
    pub live_real_bps: i32,      // code 1
    pub hist_real_bps: i32,      // code 2
    pub backfill_synth_bps: i32, // code 3
    pub full_synth_bps: i32,     // code 4
    pub missing_bps: i32,        // code 0; invariant sum == 10_000
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CoverageDailyRow {
    pub trade_date: NaiveDate,
    pub exchange: String,
    pub segment: String,
    pub underlying: String,      // "__TIER_C_AGG__" for compact Tier-C bucket rows
    pub tier: String,            // TIER_A_FULL_L5 | TIER_B_1S_L1 | TIER_C_1M_BARS
    pub broker_id: u8,           // Dhan=1 F&O, Zerodha=2 EQ, Fyers=3 MCX, 0=multi/agg
    pub expected_session_secs: u32,
    pub present_secs: u32,
    pub coverage_bps: i32,       // 0..=10_000
    pub provenance: ProvenanceMixBps,
    pub row_count: u64,
    pub parquet_bytes: u64,
    pub corrupt_files: u32,
    pub rules_snapshot_hash: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GateCheckResult {
    pub check_key: String,
    pub passed: bool,
    pub required_display: String,
    pub actual_display: String,
    pub blocking: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ReadinessGateEvaluation {
    pub eval_id: Uuid,
    pub stage: PipelineStage,
    pub status: ReadinessStatus,
    pub evaluated_at_ns: i64,
    pub expires_at_ns: i64,
    pub checks: Vec<GateCheckResult>,
    pub blocking_reasons: Vec<String>,
    pub snapshot_hash: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AnalyticsReportDto {
    pub report_id: Uuid,
    pub from_date: NaiveDate,
    pub to_date: NaiveDate,
    pub generated_at_ns: i64,
    pub total_lakehouse_bytes: u64,
    pub pg_analytics_bytes: u64,
    pub open_p0_gaps: u32,
    pub open_p1_gaps: u32,
    pub float16_saturation_clips: u32,
    pub stages: Vec<ReadinessGateEvaluation>,
    pub report_blake3: [u8; 32],
}

#[async_trait::async_trait]
pub trait ReadinessGateProvider: Send + Sync {
    async fn evaluate_stage(&self, stage: PipelineStage) -> Result<ReadinessGateEvaluation, AnalyticsError>;
    async fn evaluate_all(&self) -> Result<Vec<ReadinessGateEvaluation>, AnalyticsError>;
    async fn trigger_gap_backfill(&self, gap_id: Uuid, actor: &str) -> Result<Uuid, AnalyticsError>;
    async fn export_report(&self, req: ExportReportRequest) -> Result<Vec<u8>, AnalyticsError>;
}
```

---

## 5. PostgreSQL 17 DDL — `m0022_tf_c23_data_analytics_and_journal_rollups.rs` (5 C23 Tables)

All migrations live in `crates/app-migrations/src/m0022_tf_c23_data_analytics_and_journal_rollups.rs` with full reversible `up()` / `down()`. **Zero raw ticks are stored in PostgreSQL.** Annual combined C23 growth is **`~13.0–14.3 MB/yr < 15 MB/yr`** (exact byte proof in [SUB-C23 Section 4](subspecs/C23_coverage_gap_and_readiness_gates_spec.md)).

```sql
-- 1. data_coverage_daily: Per-symbol (42 Tier-A/B) + Tier-C segment-agg daily coverage rollups
CREATE TABLE data_coverage_daily (
    trade_date              DATE NOT NULL,
    exchange                TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    segment                 TEXT NOT NULL CHECK (segment IN ('EQ','FNO','COM','AGRI')),
    underlying              TEXT NOT NULL, -- '__TIER_C_AGG__' for compact Tier-C bucket rows
    tier                    TEXT NOT NULL CHECK (tier IN ('TIER_A_FULL_L5','TIER_B_1S_L1','TIER_C_1M_BARS')),
    broker_id               SMALLINT NOT NULL CHECK (broker_id IN (0, 1, 2, 3)), -- 1=Dhan F&O, 2=Zerodha EQ, 3=Fyers MCX, 0=agg
    expected_session_secs   INTEGER NOT NULL CHECK (expected_session_secs >= 0),
    present_secs            INTEGER NOT NULL CHECK (present_secs >= 0 AND present_secs <= expected_session_secs),
    coverage_bps            INTEGER NOT NULL CHECK (coverage_bps BETWEEN 0 AND 10000),
    live_real_bps           INTEGER NOT NULL CHECK (live_real_bps BETWEEN 0 AND 10000),
    hist_real_bps           INTEGER NOT NULL CHECK (hist_real_bps BETWEEN 0 AND 10000),
    backfill_synth_bps      INTEGER NOT NULL CHECK (backfill_synth_bps BETWEEN 0 AND 10000),
    full_synth_bps          INTEGER NOT NULL CHECK (full_synth_bps BETWEEN 0 AND 10000),
    missing_bps             INTEGER NOT NULL CHECK (missing_bps BETWEEN 0 AND 10000),
    row_count               BIGINT NOT NULL CHECK (row_count >= 0),
    parquet_file_count      INTEGER NOT NULL CHECK (parquet_file_count >= 0),
    parquet_bytes           BIGINT NOT NULL CHECK (parquet_bytes >= 0),
    corrupt_files           INTEGER NOT NULL DEFAULT 0 CHECK (corrupt_files >= 0),
    rules_snapshot_hash     BYTEA NOT NULL CHECK (octet_length(rules_snapshot_hash) = 32),
    scanned_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (trade_date, exchange, segment, underlying),
    CONSTRAINT chk_c23_prov_sum_10000 CHECK (
        live_real_bps + hist_real_bps + backfill_synth_bps + full_synth_bps + missing_bps = 10000
    )
);
CREATE INDEX idx_c23_cov_tier_date ON data_coverage_daily (tier, trade_date DESC);
CREATE INDEX idx_c23_cov_low ON data_coverage_daily (trade_date DESC, coverage_bps) WHERE coverage_bps < 9800;

-- 2. data_coverage_gaps: Classified missing intervals & one-click C11 backfill tracking
CREATE TABLE data_coverage_gaps (
    gap_id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trade_date              DATE NOT NULL,
    exchange                TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    segment                 TEXT NOT NULL CHECK (segment IN ('EQ','FNO','COM','AGRI')),
    underlying              TEXT NOT NULL,
    instrument_key          BIGINT,
    gap_start_ts_ns         BIGINT NOT NULL,
    gap_end_ts_ns           BIGINT NOT NULL CHECK (gap_end_ts_ns > gap_start_ts_ns),
    duration_secs           INTEGER NOT NULL CHECK (duration_secs > 0),
    gap_kind                TEXT NOT NULL CHECK (gap_kind IN (
                                'BROKER_WS_DISCONNECT','REST_RATE_LIMITED','EXCHANGE_FEED_HALT',
                                'PARTIAL_SESSION_OUTAGE','MISSING_BHAVCOPY','MISSING_OPTION_CHAIN',
                                'CORRUPT_PARQUET_CHECKSUM','STAGING_ORPHAN_DETECTED',
                                'CLOCK_SKEW_DROPPED','CORP_ACTION_UNADJUSTED'
                            )),
    severity                TEXT NOT NULL CHECK (severity IN ('P0','P1','P2','INFO')),
    backfill_strategy       TEXT NOT NULL CHECK (backfill_strategy IN ('BROKER_REST','EXCHANGE_EOD','SVI_SYNTH_DESCRIPTOR','MANUAL_IMPORT','NONE')),
    backfill_status         TEXT NOT NULL DEFAULT 'OPEN' CHECK (backfill_status IN ('OPEN','QUEUED','RUNNING','RESOLVED_REAL','RESOLVED_SYNTH','IGNORED_EXCHANGE_HALT','FAILED')),
    backfill_job_id         UUID,
    detail_text             TEXT NOT NULL DEFAULT '',
    detected_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    resolved_at             TIMESTAMPTZ,
    CONSTRAINT uq_c23_gap_window UNIQUE (exchange, segment, underlying, gap_start_ts_ns, gap_end_ts_ns)
);
CREATE INDEX idx_c23_gaps_open_sev ON data_coverage_gaps (severity, trade_date DESC) WHERE backfill_status IN ('OPEN','QUEUED','RUNNING','FAILED');
CREATE INDEX idx_c23_gaps_symbol_date ON data_coverage_gaps (exchange, underlying, trade_date DESC);

-- 3. option_chain_health_daily: ATM ± 10 completeness, IV/Greeks validity & SVI residuals
CREATE TABLE option_chain_health_daily (
    trade_date              DATE NOT NULL,
    exchange                TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    underlying              TEXT NOT NULL,
    expiry_date             DATE NOT NULL,
    expiry_bucket           TEXT NOT NULL CHECK (expiry_bucket IN ('NEAR','NEXT')),
    atm_wing_strikes        SMALLINT NOT NULL DEFAULT 10 CHECK (atm_wing_strikes BETWEEN 4 AND 16),
    expected_contracts      SMALLINT NOT NULL CHECK (expected_contracts > 0), -- (2*wings + 1) * 2
    present_contracts       SMALLINT NOT NULL CHECK (present_contracts >= 0 AND present_contracts <= expected_contracts),
    completeness_bps        INTEGER NOT NULL CHECK (completeness_bps BETWEEN 0 AND 10000),
    quoted_both_sides_bps   INTEGER NOT NULL CHECK (quoted_both_sides_bps BETWEEN 0 AND 10000),
    iv_valid_bps            INTEGER NOT NULL CHECK (iv_valid_bps BETWEEN 0 AND 10000),
    greeks_valid_bps        INTEGER NOT NULL CHECK (greeks_valid_bps BETWEEN 0 AND 10000),
    svi_p95_residual_bps    INTEGER NOT NULL DEFAULT 0 CHECK (svi_p95_residual_bps >= 0),
    svi_max_residual_bps    INTEGER NOT NULL DEFAULT 0 CHECK (svi_max_residual_bps >= 0),
    oi_zero_strike_count    SMALLINT NOT NULL DEFAULT 0 CHECK (oi_zero_strike_count >= 0),
    health_status           TEXT NOT NULL CHECK (health_status IN ('PASS','WARN','BLOCKED')),
    scanned_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (trade_date, exchange, underlying, expiry_date)
);
CREATE INDEX idx_c23_opt_health_status ON option_chain_health_daily (trade_date DESC, health_status);

-- 4. pipeline_readiness_gates: Immutable log of 4-stage Go/No-Go evaluations
CREATE TABLE pipeline_readiness_gates (
    eval_id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    run_kind                TEXT NOT NULL CHECK (run_kind IN ('NIGHTLY_0245','PREMARKET_0840','MANUAL_RECOMPUTE','POST_BACKFILL')),
    stage                   TEXT NOT NULL CHECK (stage IN ('BACKTESTING','MODEL_TRAINING','PAPER_TRADING','LIVE_TRADING')),
    status                  TEXT NOT NULL CHECK (status IN ('PASS','WARN','BLOCKED')),
    gate_checks_json        JSONB NOT NULL,
    blocking_reasons        TEXT[] NOT NULL DEFAULT '{}',
    open_p0_gaps            INTEGER NOT NULL DEFAULT 0 CHECK (open_p0_gaps >= 0),
    float16_sat_clips       INTEGER NOT NULL DEFAULT 0 CHECK (float16_sat_clips >= 0),
    snapshot_hash           BYTEA NOT NULL CHECK (octet_length(snapshot_hash) = 32),
    evaluated_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at              TIMESTAMPTZ NOT NULL
);
CREATE INDEX idx_c23_gates_stage_time ON pipeline_readiness_gates (stage, evaluated_at DESC);

-- 5. feed_quality_anomalies_daily: Cross-broker divergence, clock skew & Float16 saturation rollups
CREATE TABLE feed_quality_anomalies_daily (
    trade_date              DATE NOT NULL,
    exchange                TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    underlying              TEXT NOT NULL,
    max_broker_diff_bps     INTEGER NOT NULL DEFAULT 0 CHECK (max_broker_diff_bps >= 0),
    p95_broker_diff_bps     INTEGER NOT NULL DEFAULT 0 CHECK (p95_broker_diff_bps >= 0),
    max_clock_skew_ms       INTEGER NOT NULL DEFAULT 0 CHECK (max_clock_skew_ms >= 0),
    crossed_book_count      INTEGER NOT NULL DEFAULT 0 CHECK (crossed_book_count >= 0),
    zero_price_count        INTEGER NOT NULL DEFAULT 0 CHECK (zero_price_count >= 0),
    duplicate_tick_count    INTEGER NOT NULL DEFAULT 0 CHECK (duplicate_tick_count >= 0),
    quarantined_rows_count  INTEGER NOT NULL DEFAULT 0 CHECK (quarantined_rows_count >= 0),
    float16_inf_count       INTEGER NOT NULL DEFAULT 0 CHECK (float16_inf_count >= 0),
    float16_nan_count       INTEGER NOT NULL DEFAULT 0 CHECK (float16_nan_count >= 0),
    float16_sat_clips       INTEGER NOT NULL DEFAULT 0 CHECK (float16_sat_clips >= 0), -- |x| >= 65504.0
    anomaly_score_bps       INTEGER NOT NULL DEFAULT 0 CHECK (anomaly_score_bps BETWEEN 0 AND 10000), -- v2 hook
    scanned_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (trade_date, exchange, underlying)
);
CREATE INDEX idx_c23_fq_f16_issues ON feed_quality_anomalies_daily (trade_date DESC)
    WHERE float16_inf_count > 0 OR float16_nan_count > 0 OR float16_sat_clips > 0;

-- SQL RBAC Grants (extending m0020 4-role isolation)
GRANT SELECT, INSERT, UPDATE ON data_coverage_daily, data_coverage_gaps, option_chain_health_daily,
    pipeline_readiness_gates, feed_quality_anomalies_daily TO tf_live_role;
GRANT SELECT ON data_coverage_daily, data_coverage_gaps, option_chain_health_daily,
    pipeline_readiness_gates, feed_quality_anomalies_daily TO tf_paper_role;
GRANT SELECT ON data_coverage_daily, data_coverage_gaps, option_chain_health_daily,
    pipeline_readiness_gates, feed_quality_anomalies_daily TO tf_autofactory_role;
REVOKE INSERT, UPDATE, DELETE ON data_coverage_daily, data_coverage_gaps, option_chain_health_daily,
    pipeline_readiness_gates, feed_quality_anomalies_daily FROM tf_autofactory_role; -- Read-only gate check!
REVOKE ALL ON data_coverage_daily, data_coverage_gaps, option_chain_health_daily,
    pipeline_readiness_gates, feed_quality_anomalies_daily FROM tf_tax_role;
```

**Reversible `down()`:** Revokes role grants above, then drops `feed_quality_anomalies_daily`, `pipeline_readiness_gates`, `option_chain_health_daily`, `data_coverage_gaps`, and `data_coverage_daily`.

---

## 6. NATS, Valkey, REST, WS & CLI Contracts

### 6.1 Valkey 8 Keyspace & NATS JetStream Subjects
- **Valkey 8 (`truefill-redis-cache`):**
  - `tf:c23:readiness:{stage}` (`backtesting` | `model_training` | `paper_trading` | `live_trading`) — Canonical JSON `ReadinessGateEvaluation` with `TTL = c23.readiness_cache_ttl_sec` (`120 s` default). **Cache miss or expired TTL = fail-closed `BLOCKED`!**
  - `tf:c23:backfill_lock:{gap_id}` — Atomic `SET NX EX 1800` lock preventing duplicate concurrent backfills (`EC-C23-06`).
- **NATS JetStream (`TF_GOVERNANCE_RISK`):**
  - `tf.analytics.readiness.updated` — Publishes `{eval_id, run_kind, stage, status, blocking_reasons, snapshot_hash, expires_at_ns}` (streamed to UI View 13 WS proxy + C04/C05/C17/C18).
  - `tf.analytics.gap.detected` — Publishes `{gap_id, trade_date, exchange, underlying, gap_kind, severity, duration_secs, backfill_strategy}` (routes `P0`/`P1` to [C12 Alerts](C12_notification_alerting_engine.md)).

### 6.2 REST OpenAPI 3.1 Endpoints (`services/api-gateway`) & WS Stream
| Endpoint | Method | Purpose | Auth / Role |
|---|---|---|---|
| `/api/v1/analytics/coverage/summary` | `GET` | Aggregate coverage & provenance mix across Tier-A/B/C and brokers (`Dhan=1`, `Zerodha=2`, `Fyers=3`) | Operator JWT |
| `/api/v1/analytics/coverage/symbol/{key}` | `GET` | Daily coverage history for one symbol (PG for Tier-A/B; zero-copy Parquet footer scan for Tier-C) | Operator JWT |
| `/api/v1/analytics/gaps` | `GET` | Filterable list of classified gaps (`severity`, `gap_kind`, `backfill_status`, date range) | Operator JWT |
| `/api/v1/analytics/gaps/{id}/backfill` | `POST` | Enqueue idempotent one-click C11 backfill job (atomic lock `tf:c23:backfill_lock:{gap_id}`) | Operator JWT |
| `/api/v1/analytics/option-chain-health` | `GET` | `ATM ± 10` strike completeness, IV/Greeks validity & SVI residual health per expiry | Operator JWT |
| `/api/v1/analytics/readiness` | `GET` | Live 4-stage Go/No-Go gate status (`BACKTESTING`, `MODEL_TRAINING`, `PAPER_TRADING`, `LIVE_TRADING`) | Operator JWT |
| `/api/v1/analytics/readiness/recompute` | `POST` | Trigger immediate synchronous readiness re-evaluation across all 4 stages | Operator JWT |
| `/api/v1/analytics/feed-quality` | `GET` | Cross-broker mid divergence, clock skew, quarantine counts & `Float16` saturation stats | Operator JWT |
| `/api/v1/analytics/storage-health` | `GET` | Live lakehouse (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `<= 45 GB` cap on `256 GB` SSD), aging backlog & PG (`< 120 MB/yr` total / C23 `< 15 MB/yr`) dashboard | Operator JWT |
| `/api/v1/analytics/ws-lane-health` | `GET` | Live per-broker 4-lane health (`<= 52` active symbols: `EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`), FYERS plan tier, `RACE-23` failovers & shed rates | Operator JWT |
| `/api/v1/analytics/rules-readiness-matrix` | `GET` | **5-Year Historical Rules & Data Readiness Matrix (`2021–2026+`)**, cold-archive Black-76 synthesis readiness & **CAS exclusion audit metrics** | Operator JWT |
| `/api/v1/storage/tiering-breakdown` | `GET` | Detailed Storage v2 breakdown (`DeltaTickDedup` ratio, `>90d` `ATM ± 6` vs outer-wing `1m CompactL1Summary`, `>180d` `ZSTD(19)`, `8+`/`16+` yr SSD runway) | Operator JWT |
| `/api/v1/analytics/export-report` | `POST` | Read-only deterministic `JSON` / `CSV` audit report download with SHA-256 / BLAKE3 digest | Operator JWT + CSRF |
| `/ws/v1/analytics/readiness` | `WS` | Real-time push mirror of `tf.analytics.readiness.updated` & `tf.analytics.gap.detected` for UI View 13 | Operator JWT |

### 6.3 CLI Subcommands (`bins/tf-cli`)
- `tf-cli analytics coverage [--tier A|B|C] [--symbol NIFTY] [--days 30]`
- `tf-cli analytics gaps [--open] [--severity P0|P1] [--backfill <GAP_ID>]`
- `tf-cli analytics readiness [--stage backtesting|model-training|paper-trading|live-trading] [--recompute]`
- `tf-cli analytics verify [--check-pg-size] [--check-float16] [--export json|csv]`

---

## 7. Architecture, Dataflow & Readiness State Diagrams

### 7.1 Component Architecture & Zero-Copy Dataflow
```mermaid
flowchart TB
    classDef ext fill:#1e293b,stroke:#64748b,color:#f8fafc,stroke-width:1.5px;
    classDef core fill:#0f766e,stroke:#2dd4bf,color:#f0fdfa,stroke-width:2px;
    classDef store fill:#1d4ed8,stroke:#60a5fa,color:#eff6ff,stroke-width:1.5px;
    classDef gate fill:#6d28d9,stroke:#a78bfa,color:#f5f3ff,stroke-width:1.5px;
    classDef alert fill:#991b1b,stroke:#f87171,color:#fef2f2,stroke-width:1.5px;

    subgraph UP["Read-Only Truth Sources"]
        C13["C13 Lakehouse\n(Parquet Footers & Manifests)"]:::ext
        C10["C10 Rules Ledger\n(Calendars & DST)"]:::ext
        C01["C01 Live Brokers\n(Dhan/Zerodha/Fyers)"]:::ext
        C08["C08 RL Manifest\n(Skipped >= 5%)"]:::ext
        C22["C22 Active Universe\n(Top-20/Broker <= 52 / B 30 / C 650)"]:::ext
        C21["C21 Tax Recon\n(prev_day_ok)"]:::ext
    end

    subgraph C23["crates/tf-analytics (02:45 IST Nightly & 08:40 IST Pre-Market)"]
        SCAN["FR-C23-01\nZero-Copy Footer Scanner\n(0 Duplicated Ticks)"]:::core
        COV["FR-C23-02/03\nCoverage bps & Gap Classifier\n(10_000 bps Prov Mix)"]:::core
        OPT["FR-C23-04/05\nATM +- 10 Health & Float16\nSaturation Monitor"]:::core
        GATE["FR-C23-06\n4-Stage Fail-Closed\nReadiness Gate Engine"]:::gate
    end

    subgraph PERSIST["Lean Persistence & Event Bus"]
        PG["PostgreSQL 17 (m0022)\n5 Tables (< 15 MB/yr)"]:::store
        VK["Valkey 8 (TTL 120s)\n(tf:c23:readiness:*)"]:::store
        NATS["NATS JetStream\n(tf.analytics.*)"]:::store
    end

    subgraph DOWN["Fail-Closed Consumers"]
        C04["C04 / C17\n(BACKTESTING Gate)"]:::ext
        C05["C05 ML/RL\n(MODEL_TRAINING Gate)"]:::ext
        C18["C18 / C19\n(PAPER & LIVE Gates)"]:::alert
        C11["C11 Jobs\n(One-Click Backfill)"]:::ext
        C12["C12 Alerts\n(P0/P1 Gap & Gate)"]:::alert
        UI["UI View 13\n(/data-analytics)"]:::ext
    end

    C13 --> SCAN
    C10 & C22 --> COV
    SCAN --> COV & OPT
    C01 & C08 & C21 --> GATE
    COV & OPT --> GATE
    COV & OPT & GATE --> PG
    GATE --> VK & NATS
    COV -.->|"gap.detected"| C11 & C12
    VK & NATS --> C04 & C05 & C18 & UI
```

### 7.2 4-Stage Fail-Closed Readiness State Machine
```mermaid
stateDiagram-v2
    [*] --> BLOCKED : Boot / Missing or Expired Cache (TTL > 120s)

    BLOCKED --> EVALUATING : C11 02:45 / 08:40 IST or Manual Recompute
    PASS --> EVALUATING : Scheduled Refresh / Post-Backfill Trigger
    WARN --> EVALUATING : Scheduled Refresh / Post-Backfill Trigger

    EVALUATING --> PASS : All Hard Boolean Checks True & Zero Warnings
    EVALUATING --> WARN : All Hard Checks True, Soft Warn Threshold Breached (e.g. SVI p95)
    EVALUATING --> BLOCKED : Any Hard Check False, Corrupt Checksum, P0 Gap, or Error

    PASS --> BLOCKED : New P0 Gap, Stale Capital (> 30s), WS Drop, or Cache TTL Expiry
    WARN --> BLOCKED : Hard Check Fails or Cache TTL Expiry
```

---

## 8. Edge Cases, Race Conditions & Failure Modes (`EC-C23-01..08`)

| ID | Edge Case / Failure Mode | Detection Signal | Deterministic Handling & Recovery |
|---|---|---|---|
| `EC-C23-01` | **Holiday, Muhurat or Split Session Misread as Gap** | `expected_session_secs == 0` or partial slot in [C10](C10_bitemporal_market_rules_ledger.md) | Anchor all interval diffs exclusively to C10 `market_session_slots`; holidays yield `NON_TRADING_DAY` (no gap row, excluded from rolling denominators). |
| `EC-C23-02` | **Half-Written Parquet During `02:30 IST` Tier-B Aging** | `_staging/*.parquet.tmp` present or C11 `tier_b_aging_in_progress == true` | Skip `_staging/` unconditionally; defer footer scan of locked Tier-B partition by `180 s` (`max 3` retries) before flagging `P2`. |
| `EC-C23-03` | **`Float16` Overflow/Saturation Clip (`±65504.0`, `Inf`, `NaN`)** | Footer/stats check detects `|x| >= 65504.0`, `Inf`, or `NaN` in Gold `option_chains`/`features` | Increment `float16_sat_clips` / `float16_inf_count` / `float16_nan_count`; immediately fail closed `MODEL_TRAINING` gate and emit C12 `P1` alert. |
| `EC-C23-04` | **Cross-Broker Clock Skew False Divergence** | Exchange timestamps drift across `Dhan`, `Zerodha`, `Fyers` feeds by `> 250 ms` | Align comparison pairs by exchange event timestamp (not local arrival time) inside a `±500 ms` bucket; record `max_clock_skew_ms` separately without corrupting `coverage_bps`. |
| `EC-C23-05` | **Stale or Unavailable Readiness Cache (Fail-Closed)** | Valkey `tf:c23:readiness:{stage}` miss, Redis down, or `now() > expires_at_ns` | Consumers (`C04`, `C05`, `C17`, `C18`) treat missing/expired/unreadable verdict strictly as **`BLOCKED`** — never default to `PASS`! |
| `EC-C23-06` | **Concurrent Duplicate Backfill Trigger** | Operator double-clicks backfill button or nightly job races manual trigger | Acquire atomic Valkey lock `tf:c23:backfill_lock:{gap_id}` (`SET NX EX 1800`) + PG `UPDATE ... WHERE backfill_status IN ('OPEN','FAILED')`; second caller receives HTTP `409 Conflict` with existing `backfill_job_id`. |
| `EC-C23-07` | **Corrupt Parquet Footer / Truncated File** | `SerializedFileReader::new` returns `ParquetError` or BLAKE3 mismatch vs C13 manifest | Never panic; record `GapKind::CorruptParquetChecksum` (`P0`), increment `corrupt_files`, fail closed `BACKTESTING` & `MODEL_TRAINING` & `LIVE_TRADING`. |
| `EC-C23-08` | **C23 PG Footprint Creep Beyond `15 MB/yr`** | Self-audit query checks annualized `pg_total_relation_size` of all 5 tables | Emit C12 `P2` alert at `>= 85%` (`12.75 MB/yr`) and enforce `90d` cold offload of resolved non-P0 gap detail rows to Gold Parquet (summary preserved). |

---

## 9. ADRs & RFCs

### `ADR-C23-01` — Dedicated `C23` Data Analytics & 4-Stage Fail-Closed Readiness Gate Component (`crates/tf-analytics`)
- **Status:** Accepted (v1)
- **Context:** Data quality checks were previously scattered across C13 ingestor logs, C05 pre-training asserts, and C18 live checklists, leaving no single source of truth for whether data was healthy across backtesting, ML training, paper, and live trading.
- **Decision:** Create dedicated component **`C23`** (`crates/tf-analytics`, `#![forbid(unsafe_code)]`, `20` safe + `2` unsafe = `22` total workspace crates) owning coverage rollups, gap classification, option-chain health, `Float16` saturation checks, and 4 independent fail-closed readiness gates persisted in `m0022`.
- **Alternatives Considered:** (1) Embed ad-hoc checks inside UI backend handlers (rejected: C04/C05/C17/C18 headless workers need deterministic gates). (2) Fold analytics inside `tf-lakehouse` (rejected: couples write-path ingestion with read-only governance auditing).
- **Consequences:** Single fail-closed readiness contract across every TrueFill consumer with minimal coupling.

### `ADR-C23-02` — Zero-Copy Parquet Footer & Manifest Scanning (Zero Duplicated Ticks, `< 15 MB/yr` PG Rollups)
- **Status:** Accepted (v1)
- **Context:** Copying tick data or per-minute summaries for 650+ symbols into PostgreSQL would bloat the single-host SSD past the `256 GB` cap (`< 2.5 GB` active PG target).
- **Decision:** Scan exclusively Parquet footers (`ParquetMetaData` row-group stats, min/max, null counts) and C13 BLAKE3 manifests without materializing tick arrays; persist daily per-symbol rows only for the `42` Tier-A/B underlyings and compact `__TIER_C_AGG__` segment rows for Tier-C, keeping all 5 C23 tables under **`15 MB/yr`**.
- **Alternatives Considered:** (1) Full `DataFusion` table scans every night (rejected: high I/O and unnecessary RAM spikes). (2) Store 1m bar coverage per symbol for all 650 Tier-C stocks in PG (rejected: `~31 MB/yr` wastes budget on rarely inspected symbols).
- **Consequences:** `< 12 s` nightly scans, `0` duplicated ticks, and `~13.0–14.3 MB/yr` total PG footprint.

### `ADR-C23-03` — Separate Coverage Thresholds & Provenance Rules Across Backtest, ML Training, Paper & Live Stages
- **Status:** Accepted (v1)
- **Context:** Applying live-trading strictness (`>= 99%` prior-day real, `0` P0 gaps, all 3 brokers live) to exploratory backtesting blocks legitimate research; applying relaxed backtest rules (`85%` real provenance) to ML training or live trading invites overfitting and outages.
- **Decision:** Enforce **4 distinct stage-specific boolean equations** (`BACKTESTING`, `MODEL_TRAINING`, `PAPER_TRADING`, `LIVE_TRADING`) with independent thresholds for coverage, `LIVE_REAL + HIST_REAL` provenance share, history depth, regime count, `Float16` saturation, RL skipped fraction, and live broker health.
- **Alternatives Considered:** (1) One global "data healthy" boolean (rejected: either too lax for live capital or too strict for research).
- **Consequences:** Precise, explainable stage verdicts consumed fail-closed by C04, C05, C17, C18, and C19.

### `RFC-C23-01` — Unified Gap Classification Taxonomy & One-Click C11 Backfill Orchestration Protocol
- **Problem:** Missing intervals can stem from broker WebSocket drops, rate limits, exchange halts, corrupt Parquet files, or clock skew — each requiring a different remediation path.
- **Proposal:** Standardize the 10-value `GapKind` enum paired with 5 `backfill_strategy` values and an atomic-locked (`tf:c23:backfill_lock:{gap_id}`) C11 Lane 2 backfill trigger. Future v1.5 adds automatic rate-limited intraday micro-backfill for `P1` disconnects outside opening/closing auctions.
- **Target:** Core taxonomy in v1; intraday auto-backfill in v1.5.

### `RFC-C23-02` — Option Chain `ATM ± 10` Completeness & Cross-Broker Divergence Scorecard
- **Problem:** Options strategies are uniquely sensitive to missing wing strikes, poor SVI wing fits, and cross-broker feed drift that simple bar-count metrics ignore.
- **Proposal:** Track `ATM ± 10` (`21` strikes × CE/PE) completeness, IV/Greeks validity, and SVI `p95`/`max` residuals daily per expiry in `option_chain_health_daily`, paired with `cross_broker_mid_diff_bps` in `feed_quality_anomalies_daily`. Future v1.5 exposes an intraday heatmap drill-down in UI View 13.
- **Target:** Daily scorecard in v1; intraday heatmap in v1.5.

---

## 10. Verification, Acceptance Criteria, Definition of Done & Traversal

### 10.0 Approved Paper UI References (Data Analytics & Readiness View — `102` Paper Screens: `13.1..13.6`)
| Screen | Preview |
|---|---|
| `13-1` Data Analytics — Coverage, Gaps & Readiness | ![13-1 Data Analytics Full Page](../design/paper/screens/13-data-analytics-and-readiness/13-1-data-analytics-full-page-coverage-gaps-readiness.png) |
| `13-2` Data Analytics — Blocked Readiness Edge Cases | ![13-2 Data Analytics Blocked](../design/paper/screens/13-data-analytics-and-readiness/13-2-data-analytics-edge-cases-blocked-readiness.png) |
| `13-3` Data Analytics — Empty / Loading / Error | ![13-3 Data Analytics Empty](../design/paper/screens/13-data-analytics-and-readiness/13-3-data-analytics-empty-first-time-loading-error.png) |
| `13-4` Data Analytics — Popups / Drawers / Interactions | ![13-4 Data Analytics Drawers](../design/paper/screens/13-data-analytics-and-readiness/13-4-data-analytics-popups-drawers-collapsed-interactions.png) |

Aligned with the universal 8-gate contract in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md), `C23` is complete when all 8 gates pass:
1. **Gate 1 — Spec Parity:** All `FR-C23-01..08`, `[c23]` bounds, 5 `m0022` tables + RBAC grants, REST/WS/CLI contracts, and [SUB-C23](subspecs/C23_coverage_gap_and_readiness_gates_spec.md) formulas match 1:1.
2. **Gate 2 — Code Hygiene:** `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`.
3. **Gate 3 — Static & Arch Gates:** `cargo clippy --workspace --all-targets -- -D warnings` clean; `arch-tests` confirms `#![forbid(unsafe_code)]` on `crates/tf-analytics` (`20` safe + `2` unsafe = `22` workspace crates).
4. **Gate 4 — Unit & Property Tests:** Exact integer math tests for `coverage_bps`, largest-remainder `ProvenanceMixBps` summing to `10_000`, `svi_residual_bps`, `cross_broker_mid_diff_bps`, and all 4 boolean gate truth tables (including boundary `-1` fail / exact-threshold pass).
5. **Gate 5 — Real-Infra Integration:** `m0022_tf_c23_data_analytics_and_journal_rollups.rs` `up -> down -> up` on PostgreSQL 17; `tf_autofactory_role` read-only proof; `tf:c23:readiness:*` TTL expiry fail-closed proof; concurrent backfill lock `409 Conflict` proof.
6. **Gate 6 — Benchmarks & Footprint SLA:** Nightly footer scan `< 12 s` p99; pre-market refresh `< 3 s` p99; seeded 1-year `pg_total_relation_size` verified `< 15 MB/yr`.
7. **Gate 7 — Docs & OpenAPI Contracts:** `scripts/dump-and-diff-openapi.sh` zero diff on `/api/v1/analytics/*`; all 3 ADRs + 2 RFCs synced in [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md).
8. **Gate 8 — Fault-Injection Drills:** Holiday-vs-gap test (`EC-C23-01`), `02:30 IST` aging lock test (`EC-C23-02`), `Float16` `±65504.0`/`Inf`/`NaN` block test (`EC-C23-03`), corrupt Parquet footer test (`EC-C23-07`), and stale Valkey cache fail-closed test (`EC-C23-05`).

### Full Interlinked Traversal
- **Previous:** [C22 — Autonomous Instrument Screener](C22_autonomous_instrument_screener.md) | **Next:** [UI — Operator Command Center (View 13: `/data-analytics`)](UI_operator_command_center.md)
- **Deep Sub-Spec:** [SUB-C23 — Coverage, Gap Classification & 4-Stage Readiness Gates](subspecs/C23_coverage_gap_and_readiness_gates_spec.md)
- **Implementation Plan:** [P1 — C23 Data Analytics & Readiness](../implementation_plan/phase1/P1_f12_c23_data_analytics.md) (`tf-p1-f12`, `tf-p1-f12-t1..t8`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Connected Components:** [C01 Brokers](C01_broker_gateway_market_data.md) | [C04 Discovery](C04_automated_strategy_discovery.md) | [C05 ML](C05_strategy_ml_runtime_management.md) | [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C13 Lakehouse](C13_medallion_data_pipeline.md) | [C15 Compute](C15_apple_silicon_compute_engine.md) | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](C19_failsafe_kill_switch.md) | [C20 Chaos](C20_chaos_verification_harness.md) | [C21 Tax](C21_indian_itr_tax_accounting.md) | [C22 Screener](C22_autonomous_instrument_screener.md) | [UI Cockpit](UI_operator_command_center.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)

---

## Paper UI Permutation Design Captures

### 13.5 · Data Analytics — 5-Year Historical Coverage Matrix (2021–2026) & Rules

![13.5 · Data Analytics — 5-Year Historical Coverage Matrix (2021–2026) & Rules](../design/paper/screens/13-data-analytics-and-readiness/13-5-data-analytics-5yr-coverage-matrix.png)

### 13.6 · Data Analytics — 4-Lane WebSocket Health, Failover & Feed Quality

![13.6 · Data Analytics — 4-Lane WebSocket Health, Failover & Feed Quality](../design/paper/screens/13-data-analytics-and-readiness/13-6-data-analytics-4lane-ws-health.png)
