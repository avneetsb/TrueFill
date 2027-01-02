# TrueFill Implementation Plan — Phase 1 (`tf-p1-f13`): Segregated WS Lanes, `m0023` & Storage v2 (`~14 GB/yr`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p1-f13` (`m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` creating `8` new tables across C01/C13, C02 execution protection, and C08 closed-loop RL; 4-lane segregated WebSocket routing & Fyers plan-tier auto-sharding; Dhan 20-Depth WS & Fyers General WS; `RACE-23` monotonic sequence watermark & `< 50 ms` failover; rate-budgeted `HIST_BACKFILL`; lossless `DeltaTickDedup` + `>90d` `ATM ± 6` + `>180d` `ZSTD(19)` `~14 GB/yr` lakehouse compaction; C10 automated exchange circular PDF draft extractor; 4 new REST endpoints; and saturation/compression integration tests).

## Module Feature Flow

```mermaid
flowchart LR
  T1["t1: m0023 Migration\n(8 Tables | 17 mig / 112 tot)"]
  T2["t2: 4-Lane WS Router &\nFyers Plan Auto-Shard"]
  T3["t3: Dhan 20-Depth WS &\nFyers General Order WS"]
  T4["t4: RACE-23 Watermark\n<50ms Failover & Shed"]
  T5["t5: Rate-Budgeted\nHIST_BACKFILL Worker"]
  T6["t6: DeltaTickDedup +\nZSTD(19) (~14 GB/yr)"]
  T7["t7: C10 Circular PDF\nDraft Extractor"]
  T8["t8: 4 WS/Storage\nREST Endpoints"]
  T9["t9: Saturation & ~14 GB/yr\nGolden Tests"]

  T1 --> T2 --> T3 --> T4 --> T8
  T2 --> T5 --> T9
  T4 --> T9
  T6 --> T8
  T6 --> T9
  T7 --> T9
  T8 --> T9

  classDef ddl fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ws fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef store fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef api fill:#f3e8ff,stroke:#7e22ce,stroke-width:2px,color:#581c87

  class T1 ddl
  class T2,T3,T4,T5 ws
  class T6,T7 store
  class T8,T9 api
```

---
### Feature `tf-p1-f13` — Build Segregated 4-Lane WS Router, `m0023` & Storage v2 (`~14 GB/yr`)

#### `tf-p1-f13` — Build Segregated WS Lanes and Storage v2

- **Bead ID:** `tf-p1-f13`
- **Parent:** `tf-p1`
- **Type:** `feature`
- **Estimated Effort:** `~45 min` (`9` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C01, C10, C13, C23 (`crates/app-migrations`, `crates/tf-brokers`, `crates/tf-lakehouse`, `crates/tf-rules`, `services/market-ingestor`, `services/event-worker`, `services/api-gateway`)

##### Objective
Deliver TrueFill's `17th` reversible SeaORM migration (`m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs`, `+8` tables -> `112` intermediate tables; **`18` migrations / `120` total tables** after `m0024` in `tf-p1-f14-t1` & `tf-p2-f13-t1`), segregate all broker WebSockets into 4 isolated lanes (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`) with Fyers Standard/Prime auto-sharding, wire Dhan 20-Depth WS & Fyers General WS, enforce `RACE-23` monotonic failover (`< 50 ms`) and backpressure shedding, compress the Silver/Gold lakehouse via lossless `DeltaTickDedup` + `>90d` `ATM ± 6` outer-wing aging + `>180d` `ZSTD(19)` + `DELTA_BINARY_PACKED` (prior `~14 GB/yr` baseline updated to **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `<= 45 GB` cap** with cold 2021–2024 `1m` OHLCV in `tf-p1-f14-t6`), ship C10 automated circular PDF draft extraction (resolving former `RFC-C10-02`), expose `4` WS/storage observability endpoints, and prove zero `EXEC_HOT` drops under `ARCHIVE_BULK` saturation.

##### Description
Eliminates head-of-line blocking between latency-critical live execution ticks and bulk option-chain archival by splitting broker WebSocket feeds into four isolated lanes backed by independent bounded `rtrb`/channel queues and priority scheduling. Introduces `m0023` owning the final `8` v1 schema tables spanning WS lanes (`2`), execution protection/incidents (`3`), and closed-loop RL/OPE/directives (`3`). Upgrades C13 compaction from `~20 GB/yr` down to `~14 GB/yr` (`~38–55 MB/day`) with zero loss of `TickL5` integer precision, and automates SEBI/exchange circular PDF draft extraction with mandatory human sign-off.

##### Context
Grounded in [C01 Broker Gateway](../../spec/components/C01_broker_gateway_market_data.md), [C10 Bi-Temporal Rules](../../spec/components/C10_bitemporal_market_rules_ledger.md), [C13 Medallion Data Pipeline](../../spec/components/C13_medallion_data_pipeline.md), [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md), [ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md](../../spec/pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md), and [CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md](../../spec/pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) (`RACE-23`).

##### Priority
`P0` (Required for `RACE-23` live-feed isolation, `m0023` schema baseline for `tf-p2-f12` and `tf-p4-f10`, and `~14 GB/yr` storage target).

##### Dependencies
- `tf-p1-f5` (Dhan v2 + Zerodha v3 base adapters & `market-ingestor`)
- `tf-p1-f6` (C13 Silver/Gold Parquet compaction)
- `tf-p1-f10` (C22 dynamic universe tiering)
- `tf-p1-f12` (`m0022` precedes `m0023`; C23 analytics API surface)

##### Predecessors
- `tf-p1-f5`, `tf-p1-f6`, `tf-p1-f10`, `tf-p1-f12`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `make check-migrations && make contracts && cargo test -p tf-brokers -p tf-lakehouse -p tf-rules --all-targets`

##### Activity Log
- `2026-12-29`: Feature bead `tf-p1-f13` created with 9 atomic leaves `tf-p1-f13-t1..t9` (`m0023`, 4-lane WS router, `RACE-23`, `~14 GB/yr` compaction, C10 PDF extractor).

##### Decisions
- Consolidated the `8` final v1 tables (`broker_ws_lane_assignments`, `broker_ws_lane_health_daily`, `oms_disaster_sl_links`, `oms_otr_and_slippage_guards`, `oms_execution_incident_log`, `rl_replay_manifests`, `rl_ope_evaluations`, `rl_feedback_directives`) into single reversible migration `m0023` so Phases 1, 2, and 4 share one stable `17`-migration / `112`-table schema.
- Promoted `RFC-C10-02` (exchange circular PDF draft extractor) directly into v1 scope behind mandatory human-gated commit (`circular_impact_reports.status = 'DRAFT_REVIEW'`).

---

#### `tf-p1-f13-t1` — Author `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` Migration

- **Bead ID:** `tf-p1-f13-t1`
- **Parent:** `tf-p1-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01, C02, C08, C13 (`crates/app-migrations/src/m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs`)

##### Objective
Create reversible SeaORM 2.0 migration `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` defining all `8` new PostgreSQL 17 tables, indexes, `CHECK` constraints, least-privilege grants across all `4` SQL roles, and clean `down()`, completing the `17`-migration / `112`-table schema.

##### Description
Register `m0023_tf_ws_lanes_exec_hardening_and_rl_loop` at `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list`. Create these `8` tables in FK-safe order:
1. `broker_ws_lane_assignments` (`assignment_id UUID PK`, `broker_id SMALLINT CHECK (broker_id IN (1,2,3))`, `lane CHECK IN ('EXEC_HOT','QUORUM_PEER','ARCHIVE_BULK','HIST_BACKFILL')`, `plan_tier CHECK IN ('STANDARD','PRIME','DEFAULT')`, `shard_index SMALLINT`, `instrument_key TEXT`, `max_syms INT`, `active BOOL`, `updated_at TIMESTAMPTZ`).
2. `broker_ws_lane_health_daily` (`PK (trade_date, broker_id, lane, shard_index)`, `frames_in BIGINT`, `frames_dropped BIGINT CHECK (frames_dropped >= 0)`, `shed_events INT`, `failover_count INT`, `max_failover_ms INT`, `seq_gap_count INT`, `p99_lag_us INT`).
3. `oms_disaster_sl_links` (`link_id UUID PK`, `parent_order_id CHAR(22) NOT NULL`, `sl_order_id CHAR(22) NOT NULL UNIQUE`, `broker_id SMALLINT CHECK (broker_id IN (1,2,3))`, `broker_sl_order_id TEXT`, `state CHECK IN ('ARMED','RESIZING','TRIGGERED','CANCELLED','RECONCILE_REQ')`, `trigger_price_1e4 BIGINT`, `limit_price_1e4 BIGINT`, `qty INT CHECK (qty > 0)`, `updated_at TIMESTAMPTZ`).
4. `oms_otr_and_slippage_guards` (`PK (trade_date, broker_id, instrument_key)`, `orders_sent BIGINT`, `modifies_sent BIGINT`, `cancels_sent BIGINT`, `trades_filled BIGINT`, `otr_ratio_bps INT`, `options_exempt_hits INT`, `median_slippage_bps INT`, `consecutive_rejects SMALLINT`, `circuit_state CHECK IN ('OPEN','THROTTLED','HALTED')`, `updated_at TIMESTAMPTZ`).
5. `oms_execution_incident_log` (`incident_id UUID PK`, `occurred_at TIMESTAMPTZ`, `severity CHECK IN ('P0','P1','P2')`, `incident_kind TEXT`, `broker_id SMALLINT`, `client_order_id CHAR(22)`, `ntp_skew_ms INT`, `details_redacted_json JSONB`, `chaos_drill_exported BOOL NOT NULL DEFAULT FALSE`).
6. `rl_replay_manifests` (`manifest_id UUID PK`, `created_at TIMESTAMPTZ`, `dataset_snapshot_hash BYTEA CHECK (octet_length = 32)`, `live_rows BIGINT`, `paper_rows BIGINT`, `cf_rows BIGINT`, `skipped_share_bps INT CHECK (skipped_share_bps >= 500)`, `weight_live_bps INT DEFAULT 10000`, `weight_paper_bps INT DEFAULT 6500`, `weight_cf_bps INT DEFAULT 4000`, `parquet_uri TEXT`).
7. `rl_ope_evaluations` (`eval_id UUID PK`, `policy_id TEXT NOT NULL`, `manifest_id UUID REFERENCES rl_replay_manifests`, `algorithm CHECK IN ('CQL','IQL','LINUCB','THOMPSON')`, `dr_ope_lcb_bps INT`, `ece_bps INT CHECK (ece_bps >= 0)`, `worst_regime_delta_bps INT`, `cvar_penalty_bps INT`, `regimes_passed SMALLINT CHECK (regimes_passed BETWEEN 0 AND 5)`, `gate_passed BOOL`, `evaluated_at TIMESTAMPTZ`).
8. `rl_feedback_directives` (`directive_id UUID PK`, `week_start_date DATE NOT NULL`, `brief_hash BYTEA CHECK (octet_length = 32)`, `source_eval_id UUID REFERENCES rl_ope_evaluations`, `target_component CHECK IN ('C04','C05','C06','C07')`, `directive_json JSONB`, `applied_at TIMESTAMPTZ`, `global_n_snapshot BIGINT`).
Apply RBAC grants across `tf_live_role`, `tf_paper_role`, `tf_autofactory_role`, and `tf_tax_role` (zero write access from `tf_autofactory_role` to `oms_*` or `broker_ws_lane_assignments`; `REVOKE ALL` for `tf_tax_role` on WS/RL tables). Drop all `8` tables in reverse FK order in `down()`.

##### Context
Completes TrueFill's `17`-migration chain (`m0007..m0023`, `112` unique PostgreSQL 17 tables) under `ARCH-07` reversible migration guard.

##### Priority
`P0` (Blocks `tf-p1-f13-t2`, `tf-p2-f12-t2/t5/t7`, and `tf-p4-f10-t1/t4/t5`).

##### Dependencies
- `tf-p1-f12-t1` (`m0022` precedes `m0023` sequentially in `app-migrations`)

##### Predecessors
- `tf-p1-f12-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `make check-migrations && psql "$DATABASE_URL" -Atc "SELECT count(*) FROM information_schema.tables WHERE table_schema='public' AND table_name IN ('broker_ws_lane_assignments','broker_ws_lane_health_daily','oms_disaster_sl_links','oms_otr_and_slippage_guards','oms_execution_incident_log','rl_replay_manifests','rl_ope_evaluations','rl_feedback_directives')" | grep -qx 8`

##### Activity Log
- `2026-12-29`: Leaf created authoring `m0023` (`8` new tables -> `17` migrations / `112` total tables).

##### Decisions
- Enforced `skipped_share_bps >= 500` (`>= 5%` skipped signals) and `regimes_passed BETWEEN 0 AND 5` directly in SQL `CHECK` constraints to prevent survivorship-biased RL manifests at the database layer.

---

#### `tf-p1-f13-t2` — Implement 4-Lane WS Router & Fyers Plan-Tier Auto-Sharding

- **Bead ID:** `tf-p1-f13-t2`
- **Parent:** `tf-p1-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`crates/tf-brokers/src/ws_lanes.rs`, `services/market-ingestor/src/lane_scheduler.rs`)

##### Objective
Implement the segregated 4-lane broker WebSocket router (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`) and Fyers Standard/Prime plan-tier auto-sharding backed by `broker_ws_lane_assignments`.

##### Description
Define `WsLane::{ExecHot, QuorumPeer, ArchiveBulk, HistBackfill}` and `FyersPlanTier::{Standard, Prime}` inside `crates/tf-brokers/src/ws_lanes.rs`. Route live traded/pinned symbols exclusively to dedicated `EXEC_HOT` sockets with non-blocking bounded channels (`rtrb 0.3.1`), redundant cross-broker verification symbols to `QUORUM_PEER`, Tier-A/Tier-B archival option chains to `ARCHIVE_BULK`, and historical gap refills to `HIST_BACKFILL`. Auto-detect Fyers Standard vs Prime quota at startup/auth and shard subscriptions deterministically across connections (`<= max_syms` per socket), persisting active assignments to `broker_ws_lane_assignments`.

##### Context
Guarantees bulk archival option-chain bursts never share socket read buffers, JSON/binary parsers, or event loops with live execution feeds (`RACE-23`).

##### Priority
`P0` (Core isolation boundary for `EXEC_HOT`).

##### Dependencies
- `tf-p1-f13-t1` (`broker_ws_lane_assignments` table)
- `tf-p1-f5-t1` (Dhan v2 + Zerodha v3 WS adapters)

##### Predecessors
- `tf-p1-f13-t1`, `tf-p1-f5-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers ws_lanes::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for 4-lane WS segregation and Fyers plan-tier auto-sharding.

##### Decisions
- Kept lane routing tables lock-free on the hot path via `ArcSwap<LaneRoutingSnapshot>` refreshed atomically on rebalance.

---

#### `tf-p1-f13-t3` — Wire Dhan 20-Depth WS & Fyers General Private Order WS

- **Bead ID:** `tf-p1-f13-t3`
- **Parent:** `tf-p1-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`crates/tf-brokers/src/dhan_depth20.rs`, `crates/tf-brokers/src/fyers_general_ws.rs`)

##### Objective
Implement the Dhan 20-Depth WebSocket adapter (`wss://depth-api-feed.dhan.co/twentydepth`, 50 symbols -> top-5 `TickL5` projection) and the Fyers General WebSocket private order/trade stream decoder feeding `EXEC_HOT`.

##### Description
Add `dhan_depth20.rs` connecting strictly through Envoy (`egress:3128`, `TF_EGRESS_PROXY_URL`) to `wss://depth-api-feed.dhan.co/twentydepth` with capped `50`-symbol subscription enforcement, binary LE decoding of 20 bid/ask levels into integer `Price(i64)` (`_1e4`), exact top-5 truncation into `256 B TickL5` (preserving aggregated outer depth imbalance metric in metadata), and zero steady-state allocations. Add `fyers_general_ws.rs` decoding Fyers private order, trade, and position update frames into normalized `BrokerOrderEvent` messages on `EXEC_HOT` with sequence tracking and automatic reconnect token refresh from OpenBao.

##### Context
Completes real-time private fill visibility on Fyers MCX and adds deeper liquidity imbalance visibility on Dhan F&O within broker limits.

##### Priority
`P0` (Required for `RACE-23` cross-feed failover and `tf-p2-f12` `Disaster SL-L` state updates).

##### Dependencies
- `tf-p1-f13-t2` (4-lane router)
- `tf-p1-f5-t2` (Base Dhan/Zerodha decoder harness)

##### Predecessors
- `tf-p1-f13-t2`, `tf-p1-f5-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers dhan_depth20::tests:: fyers_general_ws::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for Dhan 20-Depth WS and Fyers General WS order/trade stream.

##### Decisions
- Projected Dhan 20-depth strictly into existing `256 B TickL5` (top-5 levels) so C02/C09/C13 hot-path layouts remain untouched.

---

#### `tf-p1-f13-t4` — Implement `RACE-23` Watermark, `< 50 ms` Failover & Shedding

- **Bead ID:** `tf-p1-f13-t4`
- **Parent:** `tf-p1-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01 (`crates/tf-brokers/src/quorum_failover.rs`, `services/market-ingestor/src/main.rs`)

##### Objective
Implement `RACE-23` per-instrument monotonic sequence watermarks, `< 50 ms` `EXEC_HOT` -> `QUORUM_PEER` automatic failover on stall/gap, and deterministic `ARCHIVE_BULK` backpressure shedding recording counters in `broker_ws_lane_health_daily`.

##### Description
Track `(broker_id, instrument_key, last_exchange_seq, last_exchange_ts_ns)` monotonically on `EXEC_HOT` and `QUORUM_PEER` — discarding stale/reordered duplicates (`exchange_seq <= watermark`). When `EXEC_HOT` trips silence threshold or detects an unrecovered sequence gap while `QUORUM_PEER` advances, atomically promote `QUORUM_PEER` into the active feed role in `< 50 ms` (verified with injectable monotonic clock), emit C12 `P1` alert, and schedule background gap repair via `HIST_BACKFILL`. When `ARCHIVE_BULK` ring occupancy crosses `80%`, shed oldest unpinned bulk option wings first (`shed_events += 1`) — never blocking or dropping `EXEC_HOT` or `QUORUM_PEER`. Flush rolling stats to `broker_ws_lane_health_daily`.

##### Context
Mitigates `RACE-23` (silent WS freeze / duplicate replay across primary and failover sockets during volatile NIFTY/MCX bursts).

##### Priority
`P0` (Critical reliability invariant tested by `D17` in `tf-p2-f12-t10`).

##### Dependencies
- `tf-p1-f13-t2` (4-lane router)
- `tf-p1-f13-t3` (Dhan 20-depth & Fyers private streams)

##### Predecessors
- `tf-p1-f13-t2`, `tf-p1-f13-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers quorum_failover::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for `RACE-23` monotonic watermark, `< 50 ms` failover, and `ARCHIVE_BULK` backpressure shedding.

##### Decisions
- Enforced strict monotonic drop on `exchange_seq <= watermark` rather than timestamp-only dedup to avoid rejecting distinct same-millisecond exchange prints.

---

#### `tf-p1-f13-t5` — Implement Rate-Budgeted `HIST_BACKFILL` Worker

- **Bead ID:** `tf-p1-f13-t5`
- **Parent:** `tf-p1-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01, C11, C13 (`crates/tf-brokers/src/backfill_budget.rs`, `services/event-worker/src/jobs/hist_backfill.rs`)

##### Objective
Implement the per-broker token-bucket `HIST_BACKFILL` worker enforcing hard REST ceilings: Zerodha `<= 2 req/s`, Dhan `<= 3 req/s`, and Fyers `<= 4 req/s` (Standard) / `<= 7 req/s` (Prime), checkpointed via C11 fenced leases.

##### Description
Build `BrokerRateBudget` token buckets in `backfill_budget.rs` keyed by `(broker_id, plan_tier)` with zero cross-lane borrowing from `EXEC_HOT` REST capacity (order placement/modify/cancel always reserve dedicated priority tokens). Wire `hist_backfill.rs` inside C11 Lane 2 to consume `data_coverage_gaps` / `RACE-23` gap requests using `CheckpointCursor::Backfill`, honoring HTTP `429 Retry-After` backoff with full jitter and tagging persisted ticks strictly as `HIST_REAL (2)` so provenance rank never overwrites `LIVE_REAL (1)`.

##### Context
Prevents broker HTTP `429` bans during catch-up backfills while protecting order-placement headroom during live market hours.

##### Priority
`P1` (Closes `RACE-23` & C23 gap backfills safely without starving execution).

##### Dependencies
- `tf-p1-f13-t2` (4-lane router & Fyers plan-tier detection)
- `tf-p1-f2-t3` (C11 fenced `lease_token` checkpointing)

##### Predecessors
- `tf-p1-f13-t2`, `tf-p1-f2-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers backfill_budget::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for rate-budgeted `HIST_BACKFILL` worker.

##### Decisions
- Reserved separate REST token buckets for order execution vs historical backfill so aggressive gap healing can never trip broker 429 limits on live order routes.

---

#### `tf-p1-f13-t6` — Implement `DeltaTickDedup`, `>90d` `ATM ± 6` & `ZSTD(19)` (`~14 GB/yr`)

- **Bead ID:** `tf-p1-f13-t6`
- **Parent:** `tf-p1-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13 (`crates/tf-lakehouse/src/tiering_v2.rs`, `crates/tf-lakehouse/src/delta_dedup.rs`)

##### Objective
Implement lossless `DeltaTickDedup` (coalescing identical unchanged L5 snapshots with exact repeat count & last-seen timestamp), `>90d` `ATM ± 6` outer-wing aging (retaining `ATM ± 6` full L5, aging far wings to `CompactL1Summary`), and `>180d` `ZSTD(19)` + `DELTA_BINARY_PACKED` cold compaction hitting **`~14 GB/yr`** (`~38–55 MB/day`, reduced from `~20 GB/yr` / `~32 GB/yr`).

##### Description
Add `delta_dedup.rs` proving exact bit-for-bit reconstruction (`encode -> decode == original`) for consecutive unchanged `TickL5` book frames by storing `(first_ts_ns, last_ts_ns, repeat_count)` while preserving every trade/volume/OI change verbatim. Add `tiering_v2.rs` executing nightly C11 Lane 2 lifecycle policy: `<= 90d` full L5 on active `ATM ± 10` chain; `> 90d` retain full L5 on `ATM ± 6` and age outer wings to `CompactL1Summary` (`~1.9 B/row`, snapshot-pin guarded); `> 180d` re-compact cold Silver Parquet with `ZSTD(19)` + `DELTA_BINARY_PACKED` + `BYTE_STREAM_SPLIT` (non-monetary `Float16` only; zero float prices/quantities/PnL). Never delete rows pinned by active C14/C18 snapshots or `C21` tax audit tables.

##### Context
Shrinks annual lakehouse footprint from `~20 GB/yr` to `~14 GB/yr` (`> 8 yrs` on `125 GB` cap / `15+ yrs` on `512 GB` free SSD) with zero loss of backtest/replay accuracy on traded ATM/near-ATM strikes.

##### Priority
`P1` (Locks TrueFill's `~14 GB/yr` storage budget across C13, C22, and C23).

##### Dependencies
- `tf-p1-f6-t3` (Base Silver Parquet compaction)
- `tf-p1-f11-t2` (`CompactL1Summary` & Zstd dicts)

##### Predecessors
- `tf-p1-f6-t3`, `tf-p1-f11-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse delta_dedup::tests:: tiering_v2::tests::`

##### Activity Log
- `2026-12-29`: Leaf created delivering lossless `DeltaTickDedup`, `>90d` `ATM ± 6` aging, and `>180d` `ZSTD(19)` (`~14 GB/yr`).

##### Decisions
- Kept `DeltaTickDedup` strictly lossless on any price, size, OI, or trade-flag delta so L5 queue simulation in C02 remains bit-exact.

---

#### `tf-p1-f13-t7` — Implement C10 Automated Exchange Circular PDF Draft Extractor

- **Bead ID:** `tf-p1-f13-t7`
- **Parent:** `tf-p1-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C10 (`crates/tf-rules/src/circular_pdf.rs`, `services/event-worker/src/jobs/circular_extract.rs`)

##### Objective
Implement pure-Rust automated exchange circular PDF draft extraction (`lopdf` / `pdf-extract`) producing reviewable `circular_impact_reports` drafts for lot sizes, freeze quantities, STT/stamp/GST changes, and expiry shifts — strictly human-gated before committing to live bi-temporal ledgers.

##### Description
Parse downloaded NSE/NFO/BSE/MCX PDF circulars offline with strict size (`<= 25 MiB`) and page (`<= 100`) bounds (zero arbitrary execution, zero external AI required). Extract structured candidate rule diffs (symbol, effective date, old value, proposed value, page/line citation, confidence score bps) into `circular_impact_reports` with `status = 'DRAFT_REVIEW'`, emit C12 `P2` digest alerting the solo operator, and refuse automatic mutation of `bitemporal_contract_rules`, `bitemporal_fee_schedules`, or `bitemporal_tax_rules` until approved with TOTP/CSRF. Promotes former `RFC-C10-02` directly into v1.

##### Context
Eliminates manual PDF scanning while preserving 100% human sovereignty over bi-temporal market/tax rule mutations.

##### Priority
`P2` (Completes v1 removal of `RFC-C10-02` deferral).

##### Dependencies
- `tf-p1-f1-t6` (C10 `circular_impact_reports` & REST commit path)
- `tf-p1-f7-t2` (SSRF-hardened circular downloader)

##### Predecessors
- `tf-p1-f1-t6`, `tf-p1-f7-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-rules circular_pdf::tests::`

##### Activity Log
- `2026-12-29`: Leaf created promoting former `RFC-C10-02` into v1.

##### Decisions
- Enforced human-gated `DRAFT_REVIEW` -> operator-approved commit flow; PDF extractor never auto-promotes unverified text into tax or lot-size ledgers.

---

#### `tf-p1-f13-t8` — Expose 4 WS-Lane & Storage-Tiering REST Endpoints

- **Bead ID:** `tf-p1-f13-t8`
- **Parent:** `tf-p1-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01, C13, C23 (`services/api-gateway/src/routes/ws_lanes.rs`, `services/api-gateway/src/routes/storage_tiering.rs`)

##### Objective
Expose `GET /api/v1/brokers/ws-lanes`, `POST /api/v1/brokers/ws-lanes/rebalance`, `GET /api/v1/analytics/ws-lane-health`, and `GET /api/v1/storage/tiering-breakdown` via `observe_router` (`ARCH-06`) and update OpenAPI/TS SDK via `make contracts`.

##### Description
Add typed OpenAPI 3.1 handlers returning:
1. `GET /api/v1/brokers/ws-lanes` (active 4-lane assignments, Fyers Standard/Prime shard layout, symbol caps, headroom).
2. `POST /api/v1/brokers/ws-lanes/rebalance` (`X-CSRF-Token`, `X-Idempotency-Key`, atomic snapshot swap triggering zero dropped `EXEC_HOT` frames).
3. `GET /api/v1/analytics/ws-lane-health` (rolling `broker_ws_lane_health_daily` metrics: drop count, shed count, failover count, max failover ms, seq gap count).
4. `GET /api/v1/storage/tiering-breakdown` (`<=90d` L5, `>90d` `ATM ± 6` + outer-wing `CompactL1Summary`, `>180d` `ZSTD(19)`, Bronze, Gold, PG metadata vs `~14 GB/yr` & `< 100 MB/yr` targets).
Ensure zero secret fields appear in serialized DTOs (`RedactedText`) and regenerate TypeScript client contracts via `make contracts`.

##### Context
Connects 4-lane WS telemetry and `~14 GB/yr` storage tiering directly into the Operator Command Center UI.

##### Priority
`P1` (Required for operator observability & `make contracts` parity).

##### Dependencies
- `tf-p1-f13-t4` (Lane failover & health counters)
- `tf-p1-f13-t6` (Storage tiering breakdown collector)
- `tf-p1-f12-t8` (Analytics API route module)
- `tf-p1-f8-t6` (`--dump-openapi` + `make contracts`)

##### Predecessors
- `tf-p1-f13-t4`, `tf-p1-f13-t6`, `tf-p1-f12-t8`, `tf-p1-f8-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-api-gateway ws_lanes storage_tiering && make contracts`

##### Activity Log
- `2026-12-29`: Leaf created exposing 4 WS-lane and storage-tiering REST endpoints.

##### Decisions
- Reused C23 `/api/v1/analytics/*` namespace for `ws-lane-health` so operators inspect feed health alongside coverage readiness.

---

#### `tf-p1-f13-t9` — Add `EXEC_HOT` Saturation & `~14 GB/yr` Golden Integration Tests

- **Bead ID:** `tf-p1-f13-t9`
- **Parent:** `tf-p1-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01, C13 (`crates/tf-brokers/tests/ws_lane_saturation.rs`, `crates/tf-lakehouse/tests/storage_14gb_golden.rs`)

##### Objective
Add deterministic integration tests proving `0` `EXEC_HOT` frame drops while `ARCHIVE_BULK` is saturated to `100%`, `< 50 ms` `QUORUM_PEER` failover under `RACE-23`, and `~14 GB/yr` projected Silver/Gold size on a canonical golden fixture.

##### Description
In `ws_lane_saturation.rs`, drive an in-process dual-socket mock broker feeding `100_000` `ARCHIVE_BULK` frames/sec alongside `1_000` latency-tagged `EXEC_HOT` frames/sec, stall the primary `EXEC_HOT` stream to trigger `QUORUM_PEER` promotion, and assert: `exec_hot_dropped == 0`, `archive_shed_events > 0`, `failover_ms < 50`, and `duplicate_seq_accepted == 0`. In `storage_14gb_golden.rs`, compress a deterministic multi-day `NIFTY` + `EQ` + `MCX` fixture through `DeltaTickDedup` -> `>90d` `ATM ± 6` -> `>180d` `ZSTD(19)` + `DELTA_BINARY_PACKED` and assert annual extrapolation `<= 14.5 GB/yr` with exact integer reconstruction on all retained L5 ticks.

##### Context
Exit-gate proof for Feature `tf-p1-f13` and regression guard for `~14 GB/yr` storage and `RACE-23` lane isolation.

##### Priority
`P0` (Exit-gate proof for `tf-p1-f13`).

##### Dependencies
- `tf-p1-f13-t4` (`RACE-23` failover & shedding)
- `tf-p1-f13-t5` (Rate-budgeted `HIST_BACKFILL`)
- `tf-p1-f13-t6` (`DeltaTickDedup` & `ZSTD(19)` compaction)
- `tf-p1-f13-t8` (REST endpoints)

##### Predecessors
- `tf-p1-f13-t4`, `tf-p1-f13-t5`, `tf-p1-f13-t6`, `tf-p1-f13-t8`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers --test ws_lane_saturation && cargo test -p tf-lakehouse --test storage_14gb_golden`

##### Activity Log
- `2026-12-29`: Leaf created for `EXEC_HOT` saturation and `~14 GB/yr` golden fixture tests.

##### Decisions
- Used deterministic synthetic traffic generators rather than live sockets so CI verifies `RACE-23` isolation and `~14 GB/yr` compression on every PR.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P1_f12_c23_data_analytics](P1_f12_c23_data_analytics.md)
- **Downstream Consumer:** [P2_f12_execution_hardening_and_chaos_d15_d18](../phase2/P2_f12_execution_hardening_and_chaos_d15_d18.md) | [P4_f10_closed_loop_rl_ope_and_tax_complete](../phase4/P4_f10_closed_loop_rl_ope_and_tax_complete.md)
