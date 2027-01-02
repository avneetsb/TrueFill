# TrueFill Implementation Plan — Phase 1 (`tf-p1-f12`): C23 Data Analytics, Coverage & 4-Stage Readiness Gates (`m0022`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p1-f12` (C23 Data Analytics, Coverage & 4-Stage Readiness Gates, `m0022` creating 8 tables across C08 + C23, `#![forbid(unsafe_code)]` `crates/tf-analytics`, zero-copy Parquet footer scanner, holiday-aware gap classifier & C11 backfill trigger, `ATM ± 10` option-chain health & `Float16` saturation monitor, 4-stage fail-closed readiness gates + Valkey cache, `02:45 IST` & `08:40 IST` DAGs, `tf-cli analytics`, 10 `/api/v1/analytics/*` endpoints, and **View 13 · Data Analytics** UI).

## Module Feature Flow

```mermaid
flowchart LR
  T1["t1: m0022 Migration\n(8 Tables: 3 C08 + 5 C23\n+ 4 SQL Roles)"]
  T2["t2: crates/tf-analytics\n(#![forbid(unsafe_code)]\nInteger DTOs)"]
  T3["t3: Zero-Copy Parquet\nFooter & Manifest Scanner\n(0 Duplicated Ticks)"]
  T4["t4: Gap Classifier &\nWorkflow Backfill Trigger\n(C10 Holiday-Aware)"]
  T5["t5: Option Chain ATM±10\n& Feed Quality / Float16\nSaturation Monitor"]
  T6["t6: 4-Stage Fail-Closed\nReadiness Evaluator\n+ Valkey Cache"]
  T7["t7: C11 02:45 & 08:40 IST\nDAGs + tf-cli analytics"]
  T8["t8: 10 /api/v1/analytics/*\nEndpoints + View 13\nData Analytics UI"]

  T1 --> T2 --> T3
  T3 --> T4
  T3 --> T5
  T3 & T4 & T5 --> T6 --> T7 --> T8

  classDef ddl fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef core fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ui fill:#f3e8ff,stroke:#7e22ce,stroke-width:2px,color:#581c87

  class T1,T2 ddl
  class T3,T4,T5 core
  class T6,T7 gate
  class T8 ui
```

---
### Feature `tf-p1-f12` — Build C23 Data Analytics, Coverage & 4-Stage Readiness Gates (`m0022`)

#### `tf-p1-f12` — Build C23 Data Analytics, Coverage & 4-Stage Readiness Gates (`m0022`)

- **Bead ID:** `tf-p1-f12`
- **Parent:** `tf-p1`
- **Type:** `feature`
- **Estimated Effort:** `~40 min` (`8` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C23, C08 (`crates/tf-analytics`, `crates/app-migrations`, `services/event-worker`, `services/api-gateway`, `bins/tf-cli`, `ui/`)

##### Objective
Deliver TrueFill's `m0022` schema (`8` new tables: `3` C08 rollup/counterfactual/snapshot tables + `5` C23 coverage/health/readiness tables, bringing total schema to `104` PG17 tables before `m0023` completes `17` migrations / `112` tables), `#![forbid(unsafe_code)]` `crates/tf-analytics` crate (`22` `crates/tf-*` total: `20` safe + `2` unsafe), zero-copy Parquet footer & manifest coverage scanner (`0` duplicated ticks), holiday-aware gap classifier & C11 backfill trigger, `ATM ± 10` option-chain health & `Float16` saturation monitor, 4-stage fail-closed readiness evaluator (`Backtesting`, `Model Training`, `Paper Trading`, `Live Trading`) with Valkey caching, `02:45 IST` & `08:40 IST` C11 DAGs + `tf-cli analytics`, all `10` `/api/v1/analytics/*` endpoints, and **View 13 · Data Analytics** UI.

##### Description
Gives the solo operator a single, truthful, metadata-only control plane (`< 100 MB/yr` permanent PG metadata; `0` duplicated ticks alongside the `~14 GB/yr` lakehouse) answering whether captured market data is complete, holiday-adjusted, free of `Float16` saturation or option-chain holes, and safe to feed into each of TrueFill's four downstream stages (**Backtesting**, **Model Training**, **Paper Trading**, **Live Trading**). Every stage gate fails closed whenever coverage drops, unresolved critical gaps remain, or freshness thresholds expire.

##### Context
Grounded in [C23 Data Analytics & Readiness](../../spec/components/C23_data_analytics_and_readiness.md), [C23 Coverage, Gap & Readiness Gates Sub-Spec](../../spec/subspecs/C23_coverage_gap_and_readiness_gates_spec.md), [C08 Decision Ledger & Post-Exit RL](../../spec/components/C08_decision_ledger_post_exit_rl.md), [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0022`: 8 tables), [P1_f6_f7_c13_lakehouse_and_updaters.md](P1_f6_f7_c13_lakehouse_and_updaters.md) (`tf-p1-f6`), and [P1_f10_c22_screener_and_fleet_storage.md](P1_f10_c22_screener_and_fleet_storage.md) (`tf-p1-f10`).

##### Priority
`P1` (Required for automated daily data-quality observability, C13 backfill closure, Phase 3 C08 journal rollups/counterfactuals via `m0022`, and fail-closed readiness gating across all 4 pipeline stages).

##### Dependencies
- `tf-p1-f6` (C13 Medallion Lakehouse, Silver/Gold Parquet manifests, `m0009`)
- `tf-p1-f10` (C22 Screener universe & `m0021` precedes `m0022`)

##### Predecessors
- `tf-p1-f6`, `tf-p1-f10`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests` (`ARCH-01..ARCH-13`).
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point bps/count/byte/timestamp DTOs (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i32`/`i64` integer bps / `i128` intermediates) with zero `f32`/`f64` gating math.
- [ ] Zero duplicated tick payloads stored in PostgreSQL; permanent `m0022` PG metadata stays `< 100 MB/yr`.
- [ ] **Single Machine Verifier:** `make check-migrations && make contracts && cargo test -p tf-analytics && npm --prefix ui test -- --run src/views/DataAnalytics.test.tsx`

##### Activity Log
- `2026-12-29`: Feature bead `tf-p1-f12` created with 8 atomic leaves `tf-p1-f12-t1..t8` (`m0022`, 8 tables, `crates/tf-analytics`, 10 `/api/v1/analytics/*` endpoints, View 13).

##### Decisions
- Placed `m0022` in `tf-p1-f12-t1` owning all 8 new tables (3 C08 + 5 C23) in a single atomic reversible migration so Phase 3 C08 rollup/counterfactual tasks (`tf-p3-f7-t5..t7`) build cleanly on finalized DDL without migration drift.
- Computed coverage strictly from Parquet footers and lakehouse manifests (`0` duplicated ticks) so analytical oversight adds `< 100 MB/yr` permanent PostgreSQL metadata.

---

#### `tf-p1-f12-t1` — Author `m0022_tf_data_analytics_and_journal_rollups.rs` Migration

- **Bead ID:** `tf-p1-f12-t1`
- **Parent:** `tf-p1-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C23, C08 (`crates/app-migrations/src/m0022_tf_data_analytics_and_journal_rollups.rs`)

##### Objective
Create reversible SeaORM 2.0 migration `m0022_tf_data_analytics_and_journal_rollups.rs` creating all 8 new tables (`3` C08 + `5` C23), indexes, integrity `CHECK` constraints, RBAC grants across all 4 SQL roles (`tf_live_role`, `tf_paper_role`, `tf_autofactory_role`, `tf_tax_role`), and clean `down()`.

##### Description
Register `m0022_tf_data_analytics_and_journal_rollups` at `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list`. Create:
**3 C08 tables:**
1. `journal_period_rollups` (PK `(period_type, period_key, calendar_basis, group_by_dim, group_key, mode)`, exact integer `Paise(i64)` / `bps` aggregates for Daily/Weekly/Monthly/Yearly & FY/Cal rollups grouped by Broker/Strategy/Symbol/Regime/DOW/Hour/Side/Tag).
2. `trade_timing_counterfactuals` (PK `decision_id`, compact `108 B/trade` fixed-width row holding bidirectional Entry Earlier/Later `-15m..+15m` & risk-bounded Exit Earlier/Later `-15m..EOD` integer delta-paise offsets + stop-out bitmask).
3. `rl_learning_snapshots` (PK `(snapshot_date, strategy_id, model_version)`, integer bps reward/regret/coverage/skipped-fraction metrics and comparison baseline pointers).
**5 C23 tables:**
4. `data_coverage_daily` (PK `(trade_date, instrument_key, tier, layer)`, expected vs captured bucket counts, provenance breakdown `LIVE_REAL`/`HIST_REAL`/`BACKFILL_SYNTH`/`FULL_SYNTH`, compressed bytes, BLAKE3 footer hash).
5. `data_coverage_gaps` (PK `gap_id UUID`, `trade_date`, `instrument_key`, `gap_start_ts_ns`, `gap_end_ts_ns`, `gap_class`, `holiday_exempt BOOL`, `backfill_job_id`, `status`).
6. `option_chain_health_daily` (PK `(trade_date, underlying_key, expiry_date)`, `ATM ± 10` strike completeness bps, missing OI/IV/Greek counts, crossed-book counts).
7. `feed_quality_anomalies_daily` (PK `(trade_date, exchange, underlying)`, cross-broker mid divergence bps, clock skew ms, crossed-book/zero-price/duplicate/quarantined counts, `Float16` `inf`/`nan`/`sat_clips` counts, `anomaly_score_bps`).
8. `pipeline_readiness_gates` (PK `eval_id UUID`, `run_kind`, `evaluated_at TIMESTAMPTZ`, `stage CHECK IN ('BACKTESTING','MODEL_TRAINING','PAPER_TRADING','LIVE_TRADING')`, `status CHECK IN ('PASS','WARN','BLOCKED')`, `gate_checks_json JSONB`, `blocking_reasons TEXT[]`, `open_p0_gaps`, `float16_sat_clips`, `snapshot_hash BYTEA CHECK (octet_length = 32)`, `expires_at TIMESTAMPTZ`).
Apply least-privilege RBAC grants across all 4 roles: `tf_live_role` (RW on C23/C08 rollup tables, no `DELETE` on `pipeline_readiness_gates`), `tf_paper_role` (`SELECT` on C23 tables, RLS-scoped `PAPER` on C08 rollups), `tf_autofactory_role` (`SELECT` only on C23 readiness/coverage and `rl_learning_snapshots`, `0` write grants on live readiness overrides), and `tf_tax_role` (`REVOKE ALL` on C23 tables; `SELECT` only on `journal_period_rollups` `mode = 'LIVE'` audit summaries). Verify reversible `down()`.

##### Context
Advances TrueFill's `17`-migration chain (`m0007..m0023`, `112` unique PostgreSQL 17 tables; `104` after `m0022`) under `ARCH-07` reversible migration enforcement and preserves `< 100 MB/yr` permanent PG metadata sizing.

##### Priority
`P1`

##### Dependencies
- `tf-p1-f10-t1` (`m0021` precedes `m0022` sequentially in `app-migrations`)

##### Predecessors
- `tf-p1-f10-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Passes `ARCH-07` reversible migration check (`up -> down -> up`) cleanly.
- [ ] Zero plaintext secrets in migrations or seed rows.
- [ ] Exact integer columns (`BIGINT`, `INT`, `SMALLINT`, `BYTEA`) for all coverage, timing counterfactual, fee/slippage, and readiness fields; zero floats in monetary/gating columns.
- [ ] **Single Machine Verifier:** `make check-migrations && psql "$DATABASE_URL" -Atc "SELECT count(*) FROM information_schema.tables WHERE table_schema='public' AND table_name IN ('journal_period_rollups','trade_timing_counterfactuals','rl_learning_snapshots','data_coverage_daily','data_coverage_gaps','option_chain_health_daily','pipeline_readiness_gates','feed_quality_anomalies_daily')" | grep -qx 8`

##### Activity Log
- `2026-12-29`: Task authored defining all 8 `m0022` tables (3 C08 + 5 C23), `CHECK` constraints, and 4-role RBAC grants.

##### Decisions
- Kept `trade_timing_counterfactuals` strictly compact (`108 B/trade` fixed-width row) and barred raw tick arrays from every `m0022` table to guarantee `< 100 MB/yr` permanent PG metadata.

---

#### `tf-p1-f12-t2` — Scaffold `crates/tf-analytics` Crate & Core Integer DTOs

- **Bead ID:** `tf-p1-f12-t2`
- **Parent:** `tf-p1-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C23 (`crates/tf-analytics/Cargo.toml`, `crates/tf-analytics/src/{lib,dto,config,error}.rs`)

##### Objective
Scaffold `crates/tf-analytics` (`#![forbid(unsafe_code)]`, `publish = false`, registered in workspace `Cargo.toml` bringing total to `22` `crates/tf-*`: `20` safe + `2` unsafe) with core integer DTOs, `AnalyticsConfig` strict bounds validator, and `thiserror 2.0` error types.

##### Description
Add `crates/tf-analytics` inheriting `[lints] workspace = true` (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic`). Define integer-exact DTOs shared across scanner, gap classifier, option health, feed quality, readiness evaluator, CLI, and gateway:
- `CoverageDailyRow` (buckets, provenance counts, `coverage_bps: u16` in `0..=10_000`, `bytes_compressed: u64`, `footer_hash: [u8; 32]`)
- `GapRecord` & `GapClass` (`ExchangeHoliday`, `SessionClosed`, `ShortBrokerDrop`, `SustainedOutage`, `SilentFeedStall`, `BackfillPending`, `Unrecoverable`)
- `OptionChainHealthRow` (`atm_pm10_expected`, `atm_pm10_present`, `strike_coverage_bps: u16`, `missing_oi_count`, `crossed_book_count`, `iv_solver_fail_count`)
- `FeedQualityRow` (`decode_p50_us`, `decode_p99_us`, `reconnect_count`, `seq_gap_count`, `float16_sat_count`, `outlier_clamp_count`)
- `ReadinessStage` (`Backtesting`, `ModelTraining`, `PaperTrading`, `LiveTrading`), `ReadinessVerdict` (`Pass`, `Warn`, `FailClosed`), and `ReadinessSnapshot`
- `AnalyticsConfig` validated at startup (min coverage bps per stage, max allowed unresolved gaps, max `Float16` saturation threshold, staleness TTLs).

##### Context
Completes the `22`-crate `tf-*` workspace architecture (`20` `#![forbid(unsafe_code)]` + `2` quarantined unsafe leaves `tf-sys-apple` and `tf-shm`).

##### Priority
`P1`

##### Dependencies
- `tf-p0-f2-t1` (initial `crates/tf-*` workspace layout)
- `tf-p1-f12-t1` (`m0022` schema contract)

##### Predecessors
- `tf-p0-f2-t1`, `tf-p1-f12-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Workspace count equals `22` `crates/tf-*` packages (`20` safe + `2` unsafe); `ARCH-02` allowlist test remains green.
- [ ] Zero plaintext secrets; zero `f32`/`f64` inside gating/coverage/threshold DTOs.
- [ ] Unit tests validate `AnalyticsConfig` out-of-range rejection and integer bps clamping.
- [ ] **Single Machine Verifier:** `test "$(ls -d crates/tf-* | wc -l | tr -d ' ')" -eq 22 && cargo test -p tf-analytics dto::tests:: config::tests:: && cargo test -p arch-tests --test unsafe_allowlist`

##### Activity Log
- `2026-12-29`: Task authored scaffolding `crates/tf-analytics` with `#![forbid(unsafe_code)]` and integer DTOs.

##### Decisions
- Enforced `coverage_bps: u16` (`0..=10_000`) rather than `f32`/`f64` percentages so readiness comparisons are exact and platform-independent.

---

#### `tf-p1-f12-t3` — Implement Zero-Copy Parquet Footer & Manifest Scanner

- **Bead ID:** `tf-p1-f12-t3`
- **Parent:** `tf-p1-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C23 (`crates/tf-analytics/src/scanner.rs`)

##### Objective
Implement the zero-copy Parquet footer & lakehouse manifest scanner populating `data_coverage_daily` with `0` duplicated ticks and `0` full row-group payload scans in the steady state.

##### Description
Read strictly Parquet `FileMetaData` footers (`parquet 60.3.0` / `arrow 60.1.0` `Metadata` lockstep) and C13 `manifest.json` / `lakehouse_partitions` metadata to compute exact per-`(trade_date, instrument_key, tier, layer)` row counts, min/max timestamps, expected 1-minute bucket counts, provenance masks (`LIVE_REAL=1`, `HIST_REAL=2`, `BACKFILL_SYNTH=3`, `FULL_SYNTH=4`), compressed byte sizes, and BLAKE3 footer hashes. Support incremental scanning (skip unchanged partitions matching recorded `footer_hash`). Assert via temp-dir test that scanning a multi-MB Silver fixture reads `< 5%` of total file bytes (footer-only) and inserts `0` raw tick rows into PostgreSQL.

##### Context
Keeps daily C23 coverage refresh fast (`< 2 s` per session) and preserves the `< 100 MB/yr` permanent PG metadata ceiling.

##### Priority
`P1`

##### Dependencies
- `tf-p1-f12-t2` (`crates/tf-analytics` DTOs)
- `tf-p1-f6-t3` (C13 Silver Parquet writer layout)
- `tf-p1-f11-t1` (`CompactL5Codec` v2 footer metadata)

##### Predecessors
- `tf-p1-f12-t2`, `tf-p1-f6-t3`, `tf-p1-f11-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Uses `app-pools` (`ARCH-05`); zero raw pool construction.
- [ ] Zero plaintext secrets; zero duplicated tick bytes persisted to PG.
- [ ] Unit test proves footer-only scan byte budget, incremental `footer_hash` skip, and exact provenance counting across all 4 provenance tags.
- [ ] **Single Machine Verifier:** `cargo test -p tf-analytics scanner::tests::`

##### Activity Log
- `2026-12-29`: Task authored for zero-copy Parquet footer & manifest scanning into `data_coverage_daily`.

##### Decisions
- Re-use C13 `CompactL5Codec` footer metadata keys verbatim so no secondary sidecar files are created on disk.

---

#### `tf-p1-f12-t4` — Implement Gap Classifier & C11 Backfill Trigger

- **Bead ID:** `tf-p1-f12-t4`
- **Parent:** `tf-p1-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C23, C11 (`crates/tf-analytics/src/gaps.rs`)

##### Objective
Implement the C10 holiday-aware gap classifier populating `data_coverage_gaps` and idempotently enqueueing bounded C11 Lane 2 backfill jobs for recoverable gaps (`ShortBrokerDrop`, `SustainedOutage`, `SilentFeedStall`).

##### Description
Cross-check detected missing time intervals from `scanner.rs` against C10 `Arc<RulesSnapshot>` exchange calendars (respecting NSE/BSE holidays, Muhurat special sessions, and dynamic IANA US-DST MCX `23:30` vs `23:55 IST` closes). Classify every gap into `GapClass`:
- Mark holidays and outside-session intervals `holiday_exempt = true` (zero false alerts, zero backfill jobs).
- Classify live-session gaps into `ShortBrokerDrop` (`<= 5 min`), `SustainedOutage` (`> 5 min`), or `SilentFeedStall` (zero ticks despite connected socket).
- Idempotently enqueue C11 Lane 2 backfill jobs keyed by `(instrument_key, gap_start_ts_ns, gap_end_ts_ns)` with bounded retry/cooldown so repeated scans never create duplicate backfill storms, and emit C12 `P2` alert when unresolved Tier-A gaps exceed stage threshold.

##### Context
Eliminates false-positive missing-data alarms on Indian market holidays and closes the automated self-healing loop with C11/C13.

##### Priority
`P1`

##### Dependencies
- `tf-p1-f12-t3` (coverage scanner output)
- `tf-p1-f1-t2` (C10 exchange calendar & US-DST rules)
- `tf-p1-f2-t5` (C11 `CheckpointCursor` job enqueue contract)

##### Predecessors
- `tf-p1-f12-t3`, `tf-p1-f1-t2`, `tf-p1-f2-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Uses `app-jobs` idempotent enqueue and `app-pools` (`ARCH-05`).
- [ ] Zero plaintext secrets.
- [ ] Tests cover NSE holiday exemption, US-DST MCX `23:30`/`23:55 IST` transition, `ShortBrokerDrop` vs `SilentFeedStall` classification, and duplicate backfill suppression.
- [ ] **Single Machine Verifier:** `cargo test -p tf-analytics gaps::tests::`

##### Activity Log
- `2026-12-29`: Task authored with C10 holiday/US-DST awareness and idempotent C11 backfill triggers.

##### Decisions
- Deduplicated backfill triggers using deterministic BLAKE3 `(instrument_key, start_ns, end_ns)` idempotency keys rather than ephemeral UUIDs.

---

#### `tf-p1-f12-t5` — Implement Option Chain `ATM ± 10` Health & `Float16` Monitor

- **Bead ID:** `tf-p1-f12-t5`
- **Parent:** `tf-p1-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C23 (`crates/tf-analytics/src/option_health.rs`, `crates/tf-analytics/src/feed_quality.rs`)

##### Objective
Implement the `ATM ± 10` option-chain completeness analyzer (`option_chain_health_daily`) and broker feed-quality / `Float16` saturation monitor (`feed_quality_anomalies_daily`) covering all 3 segment-locked brokers (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX).

##### Description
Add `option_health.rs` checking active F&O underlyings across near/next expiries for expected `ATM ± 10` CE/PE strike presence (`strike_coverage_bps`), missing OI/volume/IV flags, Black-76/SVI solver failures, and crossed-book anomalies (`bid_1 >= ask_1`). Add `feed_quality.rs` rolling per-`(trade_date, broker_id, segment)` decode latency (`p50`/`p99` µs), reconnects, sequence gaps, outlier clamps, and **`Float16` saturation/overflow counts** (`|x| > 65_504` or subnormal flush on non-monetary analytics columns per `ADR-C13-05`, ensuring monetary columns remain strictly integer `Price(i64)`/`Paise(i64)`). Emit C12 `P1` alert if `float16_sat_count > 0` on production analytics schemas or `ATM ± 10` coverage drops below `9500 bps` (`95%`).

##### Context
Protects option-strategy research and ML feature integrity from silent missing wings, stale OI, or `Float16` numeric clipping.

##### Priority
`P1`

##### Dependencies
- `tf-p1-f12-t3` (footer/manifest scanner)
- `tf-p1-f4-t3` (C01 SVI/Black-76 option-chain math)

##### Predecessors
- `tf-p1-f12-t3`, `tf-p1-f4-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Zero plaintext secrets.
- [ ] Exact integer bps/count storage; tests confirm `Float16` overflow detector catches `65_505.0`, `Inf`, and `NaN` cleanly without crashing.
- [ ] Unit tests cover missing `ATM ± 10` wing detection, crossed-book flagging, and 3-broker (`Dhan`, `Zerodha`, `Fyers`) rollup isolation.
- [ ] **Single Machine Verifier:** `cargo test -p tf-analytics option_health::tests:: feed_quality::tests::`

##### Activity Log
- `2026-12-29`: Task authored covering `ATM ± 10` option health, 3-broker feed metrics, and `Float16` saturation detection.

##### Decisions
- Monitored `Float16` saturation strictly on non-monetary analytics fields (`ADR-C13-05`) and asserted zero monetary columns ever use `Float16`.

---

#### `tf-p1-f12-t6` — Implement 4-Stage Fail-Closed Readiness Evaluator & Valkey Cache

- **Bead ID:** `tf-p1-f12-t6`
- **Parent:** `tf-p1-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C23 (`crates/tf-analytics/src/readiness.rs`)

##### Objective
Implement the 4-stage fail-closed readiness evaluator (`Backtesting`, `Model Training`, `Paper Trading`, `Live Trading`) persisting immutable `pipeline_readiness_gates` rows and caching active verdicts in Valkey (`tf:readiness:{stage}`).

##### Description
Evaluate each downstream stage strictly in integer basis points against `AnalyticsConfig` thresholds, returning `Pass`, `Warn`, or `FailClosed` with machine-readable `blocking_reasons_json`:
1. **`Backtesting`:** Requires Silver coverage `>= 9800 bps`, `0` unresolved Tier-A `SilentFeedStall` gaps in window, and valid `coverage_hash`.
2. **`Model Training`:** Requires `Backtesting` pass + `>= 9800 bps` `LIVE_REAL`/`HIST_REAL` share (zero `FULL_SYNTH`), `ATM ± 10` `>= 9500 bps`, and `0` unacknowledged `Float16` saturations.
3. **`Paper Trading`:** Requires fresh `08:40 IST` pre-market readiness check, active C22 `ActiveUniverseSnapshot`, and `<= 30 s` broker WS heartbeat health.
4. **`Live Trading`:** Requires `Paper Trading` pass + `0` unresolved `P0`/`P1` data gaps across all 3 brokers (`Dhan`, `Zerodha`, `Fyers`), valid `host_session_locks`, and zero stale `LiveBrokerAccountState`.
Write immutable `pipeline_readiness_gates` row first, then atomically `SET` Valkey cache `tf:readiness:{stage}` (TTL bounded to staleness ceiling so expired cache fails closed automatically).

##### Context
Provides a single fail-closed contract consumed by C04/C05/C09/C17/C18/UI so no stage silently runs on broken, incomplete, or synthetic-polluted data.

##### Priority
`P0` (Safety-critical fail-closed gate for `Paper Trading` and `Live Trading` data integrity).

##### Dependencies
- `tf-p1-f12-t3` (coverage data)
- `tf-p1-f12-t4` (gap classification)
- `tf-p1-f12-t5` (option chain health & `Float16` monitor)

##### Predecessors
- `tf-p1-f12-t3`, `tf-p1-f12-t4`, `tf-p1-f12-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Uses `app-cache` / `app-pools` (`ARCH-05`); zero raw Valkey or Postgres pool construction.
- [ ] Zero plaintext secrets.
- [ ] Missing/expired Valkey cache or DB read error evaluates strictly to `ReadinessVerdict::FailClosed` (never `Pass`).
- [ ] Unit tests verify all 4 stage rules, cascading blocks (`Backtesting` fail blocks `Model Training`), and TTL expiry fail-closed behavior.
- [ ] **Single Machine Verifier:** `cargo test -p tf-analytics readiness::tests::`

##### Activity Log
- `2026-12-29`: Task authored with 4-stage fail-closed readiness logic and TTL-bounded Valkey caching.

##### Decisions
- Enforced strict fail-closed semantics on missing/expired snapshots so downstream callers never proceed on stale "last green" state.

---

#### `tf-p1-f12-t7` — Wire C11 `02:45 IST` & `08:40 IST` DAGs + `tf-cli analytics`

- **Bead ID:** `tf-p1-f12-t7`
- **Parent:** `tf-p1-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C23, C11, `tf-cli` (`crates/tf-analytics/src/dag.rs`, `services/event-worker`, `bins/tf-cli/src/analytics.rs`)

##### Objective
Register the C11 Lane 2 `02:45 IST` post-nightly full coverage/gap/health/readiness DAG and `08:40 IST` pre-market readiness gate DAG (`tf-core::time` IST, holiday-aware), plus `tf-cli analytics {status,coverage,gaps,readiness,scan,backfill}` subcommands.

##### Description
Add two fenced-lease C11 Lane 2 jobs inside `services/event-worker`:
- `JOB_ANALYTICS_NIGHTLY_SCAN` (`02:45 IST` Tue–Sat after C13/MCX close): runs incremental footer scan (`t3`), gap classifier & backfill enqueue (`t4`), `ATM ± 10` & `Float16` health (`t5`), and 4-stage readiness evaluation (`t6`); skips C10 full holidays (`SKIPPED_HOLIDAY`).
- `JOB_ANALYTICS_PREMARKET_GATE` (`08:40 IST` Mon–Fri, ahead of `08:45 IST` Lane 3 preemption and `09:00 IST` C12 green-light card): refreshes `Paper Trading` and `Live Trading` readiness verdicts and emits C12 `P1` if either fails closed.
Add `bins/tf-cli/src/analytics.rs` exposing `tf-cli analytics {status,coverage,gaps,readiness,scan,backfill}` with `--json` output and zero plaintext secrets.

##### Context
Integrates C23 directly into TrueFill's autonomous daily IST operating rhythm without adding manual weekday steps (`<= 15 min/day` target).

##### Priority
`P1`

##### Dependencies
- `tf-p1-f12-t6` (4-stage readiness evaluator)
- `tf-p1-f2-t6` (C11 Lane 2 DAG scheduler)

##### Predecessors
- `tf-p1-f12-t6`, `tf-p1-f2-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Uses `app-jobs` fenced `lease_token` commits and `tf-core::time` IST conversion (`ARCH-05`).
- [ ] Zero plaintext secrets in CLI stdout/logs.
- [ ] Unit tests verify `02:45 IST` / `08:40 IST` schedules, holiday skip, and all 6 `tf-cli analytics` subcommands (`--json` schema).
- [ ] **Single Machine Verifier:** `cargo test -p tf-analytics dag::tests:: && cargo test -p tf-cli analytics::tests::`

##### Activity Log
- `2026-12-29`: Task authored registering `02:45 IST` and `08:40 IST` C11 DAGs plus `tf-cli analytics` subcommands.

##### Decisions
- Scheduled the pre-market gate at `08:40 IST` so operators receive any `FailClosed` notice 20 minutes before the `09:00 IST` green-light card and 35 minutes before NSE open.

---

#### `tf-p1-f12-t8` — Expose 10 `/api/v1/analytics/*` Endpoints & Build View 13 UI

- **Bead ID:** `tf-p1-f12-t8`
- **Parent:** `tf-p1-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C23, UI (`services/api-gateway`, `ui/src/views/DataAnalytics.tsx`)

##### Objective
Expose all `10` OpenAPI 3.1 `/api/v1/analytics/*` routes through `observe_router` (`ARCH-06`), regenerate contracts via `make contracts`, and build the plain-English **`13 · Data Analytics`** UI view (View 13, zero internal `C01..C23` spec codes in rendered copy per `ADR-UI-04`/`ADR-UI-05`).

##### Description
Add all `10` routes in `services/api-gateway`:
1. `GET /api/v1/analytics/coverage/summary`
2. `GET /api/v1/analytics/coverage/symbol/{instrument_key}`
3. `GET /api/v1/analytics/gaps`
4. `POST /api/v1/analytics/gaps/{gap_id}/backfill` (`X-CSRF-Token`, `X-Idempotency-Key`, idempotent C11 trigger)
5. `GET /api/v1/analytics/option-chain-health`
6. `GET /api/v1/analytics/readiness` (4-stage verdicts + blocking reasons)
7. `POST /api/v1/analytics/readiness/recompute` (`X-CSRF-Token`, synchronous recompute)
8. `GET /api/v1/analytics/feed-quality`
9. `GET /api/v1/analytics/storage-health` (Silver/Gold/Bronze/PG metadata bytes vs `~14 GB/yr` & `< 100 MB/yr` targets)
10. `POST /api/v1/analytics/export-report` (`X-CSRF-Token`, JSON/CSV readiness & coverage audit export)
Build `ui/src/views/DataAnalytics.tsx` (**13 · Data Analytics**, shortcut `g 13`) styled from the `design/paper/` artboards (`64` base expanded to **`102` Paper screens** in `tf-p4-f11-t6`), displaying: 4-Stage Readiness gate cards, Coverage Calendar Heatmap, Gap & One-Click Backfill table, Option Chain `ATM ± 10` completeness strip, Feed Quality & Numeric Health panel, and Storage Budget bars (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `<= 45 GB` cap + `< 100 MB/yr` metadata). Zero `C01..C23` codes or jargon in UI copy.

##### Context
Completes View 13 across TrueFill's `13` UI views (`64` base boards expanded to **`102` Paper screens** in `tf-p4-f11-t6`) and locks REST/TS parity via `make contracts`.

##### Priority
`P1`

##### Dependencies
- `tf-p1-f12-t7` (DAGs & readiness pipeline)
- `tf-p1-f8-t6` (`--dump-openapi` + `make contracts`)
- `tf-p1-f9-t1` (`ui/src/lib/api.ts`)

##### Predecessors
- `tf-p1-f12-t7`, `tf-p1-f8-t6`, `tf-p1-f9-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] All 10 routes wrapped in `observe_router` (`ARCH-06`); `make contracts` emits `0` diff lines.
- [ ] Zero plaintext secrets; zero floating-point gating math in browser components; zero internal spec codes (`C01..C23`) in rendered UI copy (`PRE-UI-07`).
- [ ] Gateway route tests and `DataAnalytics.test.tsx` pass cleanly.
- [ ] **Single Machine Verifier:** `make contracts && cargo test -p tf-api-gateway analytics && npm --prefix ui test -- --run src/views/DataAnalytics.test.tsx`

##### Activity Log
- `2026-12-29`: Task authored wiring all 10 `/api/v1/analytics/*` endpoints and **View 13 · Data Analytics** UI.

##### Decisions
- Enforced plain-English stage names (`Backtesting`, `Model Training`, `Paper Trading`, `Live Trading`) and CSRF-protected POST actions for manual backfill and rescan triggers.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P1_f6_f7_c13_lakehouse_and_updaters](P1_f6_f7_c13_lakehouse_and_updaters.md) | [P1_f8_f9_api_gateway_and_ui1](P1_f8_f9_api_gateway_and_ui1.md) | [P1_f10_c22_screener_and_fleet_storage](P1_f10_c22_screener_and_fleet_storage.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
