# TrueFill — Phase 1 Beads Implementation Plan (`tf-p1`: Truth, Data Plane & Platform Spine)

[Plan Root](../README.md) | [Dependency Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [TrueFill Home](../../README.md) | [C10/C11/C12/C13 Sub-Spec](../../spec/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [C10 (`f1`)](P1_f1_c10_rules.md) | [C11 & C12 (`f2..f3`)](P1_f2_f3_c11_jobs_and_c12_alerts.md) | [C01 (`f4..f5`)](P1_f4_f5_c01_brokers_and_black76.md) | [C13 (`f6..f7`)](P1_f6_f7_c13_lakehouse_and_updaters.md) | [Gateway & UI v1 (`f8..f9`)](P1_f8_f9_api_gateway_and_ui1.md) | [C22 & Host (`f10..f11`)](P1_f10_c22_screener_and_fleet_storage.md) | [C23 Analytics (`f12`)](P1_f12_c23_data_analytics.md) | [WS Lanes & Storage v2 (`f13`)](P1_f13_segregated_ws_lanes_and_storage_v2.md) | [5-Yr Rules & 18 Updaters (`f14`)](P1_f14_c10_5yr_historical_rules_and_auto_updater.md)

> [!IMPORTANT]
> **Phase 1 Scope:** Build TrueFill's bi-temporal rules ledger ([C10](../../spec/components/C10_bitemporal_market_rules_ledger.md)) including 2021–2026 historical lot/expiry/STT-CTT-Budget-2023-2024-2026/True-to-Label/F&O-eligibility/surveillance rules (`tf-p1-f14`), resumable fenced-lease job spine ([C11](../../spec/components/C11_resumable_job_workflow_engine.md)), fail-safe P0 direct-fire alerting engine ([C12](../../spec/components/C12_notification_alerting_engine.md)), `Dhan=1` (F&O) + `Zerodha=2` (EQ) broker adapters with `tf-black76` + SVI ([C01](../../spec/components/C01_broker_gateway_market_data.md)), segregated 4-lane WebSockets (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`) with `RACE-23` `< 50 ms` failover, Bronze/Silver/Gold Arrow+Zstd Parquet lakehouse with **`18` automated external updaters** (`14` base + `4` NSE/BSE/MCX/SEBI circular watchers; **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `<= 45 GB` cap**, superseding prior `~14 GB/yr` / `~20 GB/yr` / `~32 GB/yr` estimates) ([C13](../../spec/components/C13_medallion_data_pipeline.md)), C22 Dynamic Universe Screener + Single-Host `host_probe` Runtime & Portable Vault ([`P1_f10`](P1_f10_c22_screener_and_fleet_storage.md), `m0021`), C23 Data Analytics & 4-Stage Readiness ([`P1_f12`](P1_f12_c23_data_analytics.md), `m0022`), `m0023` (`8` tables across WS lanes, execution protection, and RL loop), `m0024` Part 1 (`3` tables for 5-yr rule changes, autonomous updater runs, contiguous windows — completing `18` migrations / `120` tables with `tf-p2-f13-t1`), hardened `api-gateway` scaffold seams, and `UI v1` command-center foundation (`m0007..m0010, m0021..m0024p1` — **55 Phase 1 PostgreSQL 17 tables**). Zero real-money orders are permitted during Phase 1.

> [!NOTE]
> **Canonical Spec Cross-Reference:** This phase plan links directly to the canonical deep sub-spec [`C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md`](../../spec/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) (`SUB-C10-C11-C12-C13`) and the individual component specs [`C10`](../../spec/components/C10_bitemporal_market_rules_ledger.md), [`C11`](../../spec/components/C11_resumable_job_workflow_engine.md), [`C12`](../../spec/components/C12_notification_alerting_engine.md), [`C01`](../../spec/components/C01_broker_gateway_market_data.md), [`SUB-C01`](../../spec/subspecs/C01_broker_wire_protocols_and_black76_math.md), [`C13`](../../spec/components/C13_medallion_data_pipeline.md), and [`UI`](../../spec/components/UI_operator_command_center.md).

---

## 1. Phase 1 Inventory Summary

| Child Document | Features | Atomic Leaves (`< 5 min` Each) | Migrations / Tables | Primary Crates & Services |
|---|---|---|---|---|
| [P1_f1_c10_rules.md](P1_f1_c10_rules.md) | `tf-p1-f1` (**1**) | `6` | `m0007` (11 tables) | `tf-rules`, `app-migrations`, `api-gateway` |
| [P1_f2_f3_c11_jobs_and_c12_alerts.md](P1_f2_f3_c11_jobs_and_c12_alerts.md) | `tf-p1-f2`, `tf-p1-f3` (**2**) | `13` (`7 + 6`) | `m0010` (9 tables) | `app-jobs`, `app-notify`, `app-migrations`, `event-worker`, `api-gateway` |
| [P1_f4_f5_c01_brokers_and_black76.md](P1_f4_f5_c01_brokers_and_black76.md) | `tf-p1-f4`, `tf-p1-f5` (**2**) | `11` (`5 + 6`) | `m0008` (5 tables) | `tf-black76`, `tf-brokers`, `market-ingestor`, `api-gateway` |
| [P1_f6_f7_c13_lakehouse_and_updaters.md](P1_f6_f7_c13_lakehouse_and_updaters.md) | `tf-p1-f6`, `tf-p1-f7` (**2**) | `12` (`6 + 6`) | `m0009` (5 tables) | `tf-lakehouse`, `app-resilience`, `app-storage`, `event-worker` |
| [P1_f8_f9_api_gateway_and_ui1.md](P1_f8_f9_api_gateway_and_ui1.md) | `tf-p1-f8`, `tf-p1-f9` (**2**) | `10` (`6 + 4`) | — (Gateway seams & UI v1) | `api-gateway`, `app-http`, `app-cache`, `app-telemetry`, `ui/` |
| [P1_f10_c22_screener_and_fleet_storage.md](P1_f10_c22_screener_and_fleet_storage.md) | `tf-p1-f10`, `tf-p1-f11` (**2**) | `12` (`6 + 6`) | `m0021` (6 tables) | `tf-screener`, `tf-lakehouse`, `tf-governance`, `tf-cli`, `api-gateway`, `ui/` |
| [P1_f12_c23_data_analytics.md](P1_f12_c23_data_analytics.md) | `tf-p1-f12` (**1**) | `8` | `m0022` (8 tables: 3 C08 + 5 C23) | `tf-analytics`, `app-migrations`, `event-worker`, `api-gateway`, `tf-cli`, `ui/` (View 13) |
| [P1_f13_segregated_ws_lanes_and_storage_v2.md](P1_f13_segregated_ws_lanes_and_storage_v2.md) | `tf-p1-f13` (**1**) | `9` | `m0023` (8 tables: 2 WS + 3 OMS + 3 RL) | `tf-brokers`, `tf-lakehouse`, `tf-rules`, `app-migrations`, `market-ingestor`, `event-worker`, `api-gateway` |
| [P1_f14_c10_5yr_historical_rules_and_auto_updater.md](P1_f14_c10_5yr_historical_rules_and_auto_updater.md) | `tf-p1-f14` (**1**) | `6` | `m0024` Part 1 (3 tables: rules/updaters/windows) | `tf-rules`, `tf-lakehouse`, `app-migrations`, `event-worker`, `api-gateway` |
| **Total Phase 1 (`tf-p1`)** | **14 Features** | **87 Atomic Leaves** | **8 Migrations (`m0024` Part 1) / 55 Tables** | **102 Total Beads (`1` epic + `14` features + `87` tasks)** |

---

## 2. Phase 1 Feature Dependency DAG (`tf-p1-f1..f11`)

```mermaid
flowchart TB
  P0["tf-p0\nPhase 0 Bootstrap, Spikes\n& Foundation Exit Gate"]

  subgraph T1AB["Track 1A-1B: Rules, Jobs & Alerts Spine"]
    F1["tf-p1-f1 (6 leaves)\nRules Bi-Temporal Rules\n(m0007 | 11 tables | <100ns)"]
    F2["tf-p1-f2 (7 leaves)\nWorkflow Resumable Jobs\n(m0010 | Fenced Leases | S7)"]
    F3["tf-p1-f3 (6 leaves)\nAlert Alerting Engine\n(m0010 | RedactedText | P0)"]
  end

  subgraph T1C["Track 1C: Pricing, Auth & L5 Ingestion"]
    F4["tf-p1-f4 (5 leaves)\nBroker Schema, Black-76,\nSVI & OpenBao Auth (m0008)"]
    F5["tf-p1-f5 (6 leaves)\nDhan v2 + Zerodha v3,\nL5 Agg, Recon & Ingestor"]
  end

  subgraph T1D["Track 1D: Lakehouse, Updaters, Gateway & UI v1"]
    F6["tf-p1-f6 (6 leaves)\nLakehouse Medallion Lakehouse\n(m0009 | DataFusion | DQ-01..07)"]
    F7["tf-p1-f7 (6 leaves)\n14 Base + 4 Circular = 18 Updaters,\nSSRF S8 & rclone crypt"]
    F8["tf-p1-f8 (6 leaves)\nAPI Gateway Hardening\n(S2/S3/S4/S6 | WS | OpenAPI)"]
    F9["tf-p1-f9 (4 leaves)\nUI v1 Cockpit\n(Health, Chain, Radar, Jobs)"]
  end

  subgraph T1E["Track 1E: C22 Screener, host_probe, C23 Analytics & WS Lanes (m0021..m0023)"]
    F10["tf-p1-f10 (6 leaves)\nScreener Screener & Budgets\n(m0021 | 6 tables | RACE-20)"]
    F11["tf-p1-f11 (6 leaves)\nCompactL5, host_probe, Lock\n& Portable (RACE-19 | ARCH-13)"]
    F12["tf-p1-f12 (8 leaves)\nAnalytics Data Analytics & 4-Stage\nReadiness (m0022 | 8 tables | View 13)"]
    F13["tf-p1-f13 (9 leaves)\n4-Lane WS, RACE-23, m0023\n& ZSTD(19) (Storage v2)"]
    F14["tf-p1-f14 (6 leaves)\n5-Yr Rules, 18 Updaters,\nm0024p1 & Cold B76 Parity"]
  end

  EXIT["Phase 1 Quantitative Exit Gate\n(5 Live Sessions >=99.5% |\n<20us Decode | <500ms Scan | ~15 GB/yr)"]

  P0 --> F1 & F2 & F3 & F4 & F8
  F1 --> F4 & F5 & F6 & F7 & F10 & F14
  F2 --> F7 & F8 & F10
  F3 --> F5 & F7 & F8
  F4 --> F5 & F6
  F5 --> F6 & F13
  F6 --> F7 & F10 & F11 & F12 & F13
  F7 --> F11
  F10 --> F11 & F12 & F13
  F12 --> F13
  F13 --> F14
  F1 & F2 & F3 & F5 & F8 --> F9
  F7 & F9 & F11 & F12 & F13 & F14 --> EXIT

  classDef p0 fill:#f1f5f9,stroke:#334155,stroke-width:2px,color:#0f172a
  classDef spine fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef brk fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef lake fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef ui fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef gate fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class P0 p0
  class F1,F2,F3 spine
  class F4,F5 brk
  class F6,F7 lake
  class F8,F9 ui
  class F10,F11,F12 brk
  class EXIT gate
```

---

## 3. Phase 1 Quantitative Exit Gates (`DEVELOPMENT_LIFECYCLE.md` §4)

Every quantitative exit gate below must pass `100%` before Phase 2 (`tf-p2`) unlocks:

| # | Exit Gate Metric | Quantitative Threshold | Verification Method |
|---|---|---|---|
| **EG-P1-1** | Live session tick capture completeness | `5` consecutive full NSE/NFO/MCX sessions with `>= 99.5%` real+hist 1-minute bucket coverage (`>= 99.9%` post-backfill) and `0` unrecovered silent gaps | C13 `DQ-07` EOD audit report across `lakehouse_snapshots` |
| **EG-P1-2** | Pre-market readiness automation | `DAG_PRE_MARKET_READINESS` executes at `08:30 IST`, skips C10 full holidays (`SKIPPED_HOLIDAY`), preempts Lane 3 by `08:45 IST`, and delivers `09:00 IST` C12 green-light card | C11 `job_dag_runs` + C12 `notification_deliveries` timestamps |
| **EG-P1-3** | Hot-path decode & DataFusion scan SLAs | `TickL5` decode `< 20 µs` p99 with `0` steady-state heap allocations (`dhat`); DataFusion scans `1` full day of NIFTY option-chain L5 ticks in `< 500 ms` | Criterion bench + `dhat` heap proof + DataFusion benchmark |
| **EG-P1-4** | Pricing parity & zero secret leakage | Black-76 put-call parity holds within `1 tick` (`₹0.05` = `500` `1e-4`) across `10_000` random contracts; `0` secrets survive `RedactedText` 8-class scrubber | `tf-black76` `proptest` + C12 12-canary boot self-test |
| **EG-P1-5** | Alert failover & crash-resumable jobs | C12 P0 failover delivers via backup channel in `< 5 s` (`< 2 s` primary direct-fire); C11 crash drill resumes from `40%` checkpoint with `0` duplicate writes | Fault-injected Telegram outage test + `kill -9` fenced `lease_token` drill |
| **EG-P1-6** | Database, migration & contract integrity | `m0007..m0010` pass `up -> down -> up` (`make check-migrations`), `6` `EXCLUDE USING gist` constraints reject overlaps (`SQLSTATE 23P01`), and `make contracts` emits `0` diff lines | CI `make check-migrations && make contracts && cargo test -p arch-tests` |

---

## 4. Phase 1 Epic Bead Definition

#### `tf-p1` — Deliver Phase 1 Truth, Data Plane, Platform Spine

- **Bead ID:** `tf-p1`
- **Parent:** `tf-root`
- **Type:** `epic`
- **Estimated Effort:** `~7.25 hours` (`87` atomic leaves `< 5 min` each across `14` features)
- **Research Completed:** `yes`
- **Owning Component(s):** C10, C11, C12, C01 (Dhan + Zerodha + Black-76/SVI + OpenBao + 4-Lane WS Router), C13 (Lakehouse + `18` Updaters + Storage v2), C22 (Dynamic Universe Screener + Single-Host Storage), C23 (Data Analytics, Coverage & 4-Stage Readiness Gates), `services/api-gateway`, `services/market-ingestor`, `bins/tf-cli`, `ui/` (UI v1 + View 13)

##### Objective
Deliver the verified Phase 1 foundation (`m0007..m0010, m0021..m0024p1`, `55` tables): bi-temporal market rules (with 2021–2026 lot/expiry/STT-CTT-Budget-2023-2024-2026/True-to-Label/F&O/surveillance seeds and contiguous windows), fenced-lease job orchestration, P0 direct-fire alerting, `Dhan=1` (F&O) / `Zerodha=2` (EQ) L5 ingestion with Black-76/SVI analytics, segregated 4-lane WebSockets (`RACE-23` `< 50 ms` failover), Bronze/Silver/Gold Parquet lakehouse (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `<= 45 GB` cap) with **`18` automated updaters**, C22 Screener & single-host `host_probe` runtime/locking (`host_runtime_profiles`, `host_session_locks`), C23 analytics & readiness gates, hardened API gateway seams (`S2/S3/S4/S6/S7/S8`), and plain-English UI v1 operator views.

##### Description
Executes four parallel engineering tracks under `tf-p1`:
- Track 1A ([`tf-p1-f1`](P1_f1_c10_rules.md)): C10 bi-temporal rules ledger (`m0007`, 11 tables, 6 `EXCLUDE USING gist`), US-DST MCX calendar (`2020–2030`), `< 100 ns` `Arc<RulesSnapshot>`, and `/api/v1/rules/*` REST routes.
- Track 1B ([`tf-p1-f2`](P1_f2_f3_c11_jobs_and_c12_alerts.md), [`tf-p1-f3`](P1_f2_f3_c11_jobs_and_c12_alerts.md)): C11 resumable fenced-lease job engine (`m0010`, 4 tables, seam `S7`, 8 `CheckpointCursor` schemas, Pre-Market DAG, Lane 3 preemption) and C12 alerting engine (`m0010`, 5 tables, 8-class `SecretScrubber`, `< 2 s` P0 direct-fire, Alertmanager v4, 2-way Telegram).
- Track 1C ([`tf-p1-f4`](P1_f4_f5_c01_brokers_and_black76.md), [`tf-p1-f5`](P1_f4_f5_c01_brokers_and_black76.md)): C01 `m0008` (5 tables), `tf-black76` + SVI + GEX, OpenBao KV v2 anti-CAPTCHA auth, Dhan v2 + Zerodha v3 decoders, L5 aggregator, 9-kind REST reconciler, `market-ingestor`, and `/ws/v1/market-data` proxy.
- Track 1D ([`tf-p1-f6`](P1_f6_f7_c13_lakehouse_and_updaters.md), [`tf-p1-f7`](P1_f6_f7_c13_lakehouse_and_updaters.md), [`tf-p1-f8`](P1_f8_f9_api_gateway_and_ui1.md), [`tf-p1-f9`](P1_f8_f9_api_gateway_and_ui1.md)): C13 `m0009` (5 tables), Bronze/Silver/Gold Parquet, DataFusion `< 500 ms`, `DQ-01..07`, Merkle BLAKE3 seal, SSRF-hardened (`S8`) `14` base external updaters (`+4` circular watchers in `tf-p1-f14` = **`18` total**) + `rclone crypt`, API gateway seams (`S2/S3/S4/S6`), and UI v1.
- Track 1E ([`tf-p1-f10`](P1_f10_c22_screener_and_fleet_storage.md), [`tf-p1-f11`](P1_f10_c22_screener_and_fleet_storage.md), [`tf-p1-f12`](P1_f12_c23_data_analytics.md), [`tf-p1-f13`](P1_f13_segregated_ws_lanes_and_storage_v2.md), [`tf-p1-f14`](P1_f14_c10_5yr_historical_rules_and_auto_updater.md)): C22 `m0021` (`m0021_tf_screener_and_host_runtime.rs`, 6 tables), `#![forbid(unsafe_code)]` `tf-screener`, 7-factor integer bps scorer + isolated `edge_probe`, 3-tier allocator (`12` Tier-A, `30` Tier-B, `~15 GB/yr` live / `~29 GB` 5-yr bootstrap `<= 45 GB` cap, superseding prior `~14 GB/yr` / `~20 GB/yr`) + `RACE-20` pinning, `CompactL5Codec` (`<= 6.8 B/row`), zero-disk synth streaming + `3` `112 KiB` Zstd dicts, continuous `host_probe` auto-scaling (Macs & unknown Linux/macOS cloud VMs), `host_session_locks` (`RACE-19`), `tf-cli portable export/import`, pluggable `StorageRemoteProfile` (`usb_vault_crypt` + optional Google Ultra 20 TB `gdrive_ultra_crypt`), C23 `m0022` (`8` tables: 3 C08 + 5 C23), `#![forbid(unsafe_code)]` `tf-analytics`, zero-copy Parquet footer scanner, gap classifier, `ATM ± 10` & `Float16` saturation monitor, 4-stage fail-closed readiness gates, `02:45`/`08:40 IST` DAGs, `10` `/api/v1/analytics/*` endpoints, and **View 13 · Data Analytics** UI, `tf-p1-f13` (`m0023`, 8 tables, 4-lane WS router + Fyers auto-sharding, Dhan 20-Depth WS & Fyers General WS, `RACE-23` `< 50 ms` failover, `HIST_BACKFILL` rate budgets, `DeltaTickDedup` + `>90d` `ATM ± 6` + `>180d` `ZSTD(19)`, C10 circular PDF draft extractor, and 4 WS/storage REST endpoints), plus `tf-p1-f14` (`m0024` Part 1, `3` tables, 2021–2026 lot/expiry/Budget-2023-2024-2026/True-to-Label/F&O/surveillance seeds, `4` new circular watchers bringing total to **`18` updaters**, contiguous safe windows verifier, and cold 2021–2024 `1m` OHLCV Black-76 L5 synthesis parity test).

##### Context
Grounds directly in [`DEVELOPMENT_LIFECYCLE.md`](../../lifecycle/DEVELOPMENT_LIFECYCLE.md), [`DATABASE_AND_SCHEMA_DESIGN.md`](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md), [`SCAFFOLD_INTEGRATION_GUIDE.md`](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [`ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md`](../../spec/pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md), and [`API_DESIGN_AND_CONTRACTS.md`](../../spec/pillars/API_DESIGN_AND_CONTRACTS.md). Phase 1 runs zero live real-money orders; execution, RMS, policy, kernel, governance, and kill switch belong to Phase 2 (`tf-p2`).

##### Priority
`P0` (Critical Path — hard predecessor to Phase 2 `tf-p2` and Phase 3 `tf-p3`).

##### Dependencies
- `tf-p0` (Phase 0 Bootstrap, 6 Technical Spikes, and Workspace Foundation Exit Gate)

##### Predecessors
- `tf-p0`

##### Impediments
- None at plan freeze; real broker credentials and NSE/BSE/MCX archive access require operator OpenBao seeding before EG-P1-1 live capture sessions.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `make check && make check-migrations && make contracts && cargo test -p arch-tests && cargo test -p tf-rules -p tf-black76 -p tf-brokers -p tf-lakehouse -p app-jobs -p app-notify`

##### Activity Log
- `2026-12-27`: Phase 1 epic and 9-feature / 52-leaf recursive Beads plan authored from 3-pass refined TrueFill specifications.
- `2026-12-28`: Added Track 1E (`tf-p1-f10`, `tf-p1-f11`, `m0021`, 6 tables, 12 atomic leaves) bringing Phase 1 to `11` features / `64` leaves / `76` total beads.
- `2026-12-29`: Added `tf-p1-f12` ([`P1_f12_c23_data_analytics.md`](P1_f12_c23_data_analytics.md), `m0022`, 8 tables, 8 atomic leaves), `tf-p1-f13` ([`P1_f13_segregated_ws_lanes_and_storage_v2.md`](P1_f13_segregated_ws_lanes_and_storage_v2.md), `m0023`, 8 tables, 9 atomic leaves), and `tf-p1-f14` ([`P1_f14_c10_5yr_historical_rules_and_auto_updater.md`](P1_f14_c10_5yr_historical_rules_and_auto_updater.md), `m0024` Part 1, 3 tables, 6 atomic leaves, `18` updaters), bringing Phase 1 to `14` features / `87` leaves / `102` total beads (`55` Phase 1 tables).

##### Decisions
- Kept `m0007..m0010` exact table counts (`11 + 5 + 5 + 9 = 30` tables) matching `DATABASE_AND_SCHEMA_DESIGN.md` verbatim.
- Scoped Phase 1 brokers to `Dhan` (`BrokerId=1`, F&O) and `Zerodha` (`BrokerId=2`, EQ); `Fyers` (`BrokerId=3`, MCX) + `LiveBrokerAccountState` + SEBI compliance ship in Phase 2 (`tf-p2-f7`). AngelOne & Upstox pruned.
- Bound scaffold hardening seams `S2`, `S3`, `S4`, `S6`, `S7`, and `S8` directly into owning Phase 1 features instead of deferring them.

---

## 5. Related Plan Documents

- [Plan Root (`../README.md`)](../README.md)
- [Master Bead Dependency Ledger (`../BEAD_DEPENDENCY_LEDGER.md`)](../BEAD_DEPENDENCY_LEDGER.md)
- [Phase 1 Track 1A: C10 Bi-Temporal Rules (`P1_f1_c10_rules.md`)](P1_f1_c10_rules.md)
- [Phase 1 Track 1B: C11 Resumable Jobs & C12 Alerting (`P1_f2_f3_c11_jobs_and_c12_alerts.md`)](P1_f2_f3_c11_jobs_and_c12_alerts.md)
- [Phase 1 Track 1C: C01 Schema, Black-76, Dhan & Zerodha (`P1_f4_f5_c01_brokers_and_black76.md`)](P1_f4_f5_c01_brokers_and_black76.md)
- [Phase 1 Track 1D: C13 Lakehouse & 14 Base Updaters (`+4` Circular = `18` Total) (`P1_f6_f7_c13_lakehouse_and_updaters.md`)](P1_f6_f7_c13_lakehouse_and_updaters.md)
- [Phase 1 Track 1D: API Gateway Hardening & UI v1 Views (`P1_f8_f9_api_gateway_and_ui1.md`)](P1_f8_f9_api_gateway_and_ui1.md)
- [Phase 1 Track 1E: C22 Dynamic Universe Screener & Single-Host `host_probe` Runtime (`P1_f10_c22_screener_and_fleet_storage.md`)](P1_f10_c22_screener_and_fleet_storage.md)
- [Phase 1 Track 1E: C23 Data Analytics, Coverage & 4-Stage Readiness Gates (`P1_f12_c23_data_analytics.md`)](P1_f12_c23_data_analytics.md)
- [Phase 1 Track 1E: Segregated 4-Lane WS Router, `m0023` & Storage v2 (`P1_f13_segregated_ws_lanes_and_storage_v2.md`)](P1_f13_segregated_ws_lanes_and_storage_v2.md)
- [Phase 1 Track 1E: C10 5-Year Historical Rules & 18-Updater Auto-Watcher (`P1_f14_c10_5yr_historical_rules_and_auto_updater.md`)](P1_f14_c10_5yr_historical_rules_and_auto_updater.md)
- [TrueFill Master Wiki (`../../README.md`)](../../README.md)
- [C10/C11/C12/C13 Sub-Spec (`SUB-C10-C11-C12-C13`)](../../spec/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md)
