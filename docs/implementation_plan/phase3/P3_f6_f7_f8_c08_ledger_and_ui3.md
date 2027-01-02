# TrueFill Implementation Plan — Phase 3 (`tf-p3-f6`, `tf-p3-f7`, `tf-p3-f8`): C08 Decision Ledger/RL & UI v3 (`m0016`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p3-f6, tf-p3-f7, tf-p3-f8` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P3_F6["tf-p3-f6\n(Atomic Leaf Beads)"]
  TF_P3_F7["tf-p3-f7\n(Atomic Leaf Beads)"]
  TF_P3_F6 --> TF_P3_F7
  TF_P3_F8["tf-p3-f8\n(Atomic Leaf Beads)"]
  TF_P3_F7 --> TF_P3_F8
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P3_F6 f0
  class TF_P3_F7 f1
  class TF_P3_F8 f2
```

---
## 4. Feature `tf-p3-f6` — C08 Decision Ledger Core (`m0016`)

#### `tf-p3-f6` — Implement C08 Decision Ledger Core

- **Bead ID:** `tf-p3-f6`
- **Parent:** `tf-p3`
- **Type:** `feature`
- **Estimated Effort:** `~30 min (6 atomic leaves)`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08 Decision Ledger & Post-Exit RL](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`crates/tf-ledger`, `services/event-worker`, `m0016`)

##### Objective
Deliver C08's monthly-partitioned (`T`, `T+1`, `T+2` + `DEFAULT`; C11 extends rolling to `T+3`) `m0016` schema with `vector(64)` HNSW index, 6-term telescoping zero-paise waterfall (`round_half_even_i128`, `chk_waterfall_exact_zero`), skip burst coalescing + non-blocking `outbound_persist` sink (`< 1.0 µs`), NVMe spill WAL (`60 s` Postgres outage tolerance), `pgvector` top-20 `< 50 ms` similarity endpoint, and unit + outage tests.

##### Description
Provides lossless persistence for `taken = true` trades, coalesced tracking for skipped signals, authoritative `tf.ledger.tax.live_fills` emission (`mode = 'LIVE' AND is_virtual_netting = false AND broker_id IN (1..5)`), and fast cosine setup search.

##### Context
Grounded in [C08 Sections 2–6, 8, 10](../../spec/components/C08_decision_ledger_post_exit_rl.md) and [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0016`).

##### Priority
`P1` (blocks `tf-p3-f7`, `tf-p3-f8-t3`, `tf-p3-f8-t4`, and Phase 4 C05/C06/C21)

##### Dependencies
- `tf-p2-f4-t7`, `tf-p2-f6-t5`, `tf-p2-f11-d2` (Phase 2 kernel, SPSC, and chaos prerequisites)

##### Predecessors
- `tf-p2-f4-t7`, `tf-p2-f6-t5`, `tf-p2-f11-d2`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger && make check-migrations && cargo test -p arch-tests -- arch_05 arch_09`

##### Activity Log
- `2026-12-27`: Feature `tf-p3-f6` created with 6 atomic leaves (`tf-p3-f6-t1..t6`).

##### Decisions
- Separate `decision_ledger` (`signal_month`) and `trade_actions` (`action_month`) into declarative monthly partitions pre-provisioned `T`, `T+1`, `T+2` (+ `DEFAULT` safety overflow; C11 Lane 2 extends rolling to `T+3`) (`S5`).

---

#### `tf-p3-f6-t1` — Add m0016 Partitioned Ledger Tables

- **Bead ID:** `tf-p3-f6-t1`
- **Parent:** `tf-p3-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`crates/app-migrations/src/m0016_tf_decision_ledger_pgvector.rs`)

##### Objective
Create `m0016_tf_decision_ledger_pgvector.rs` with 3 tables (`decision_ledger`, `trade_actions`, `post_exit_outcomes`), declarative monthly partitions `T`, `T+1`, `T+2` (+ `DEFAULT` safety overflow; C11 extends rolling to `T+3`) (`S5`) on `decision_ledger` and `trade_actions`, `chk_waterfall_exact_zero`, `chk_live_cert_present`, and local `vector(64)` HNSW index (`m = 16, ef_construction = 64`).

##### Description
Register `m0016` at `FACTORY_ANCHOR` markers in `crates/app-migrations/src/lib.rs`. Ensure `vector` extension exists (`PRE-C08-04`). Create `decision_ledger` partitioned by `RANGE (signal_month)` (`PK (decision_id, signal_month)`), `trade_actions` partitioned by `RANGE (action_month)` (`PK (action_id, action_month)`, FK `(decision_id, decision_month)`), and `post_exit_outcomes` (`PK (decision_id, horizon)`). Pre-create `T`, `T+1`, `T+2` child partitions plus `DEFAULT` safety overflow partition (extended rolling to `T+3` by C11 Lane 2 monthly job on the 1st at `03:00 IST`). Add `idx_decision_ledger_skip_coalesce` and `USING hnsw (setup_embedding vector_cosine_ops) WITH (m = 16, ef_construction = 64)`.

##### Context
Exact DDL specified in [C08 Section 6.3](../../spec/components/C08_decision_ledger_post_exit_rl.md) and [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) Section 4.2.

##### Priority
`P1`

##### Dependencies
- `tf-p2-f4-t7`

##### Predecessors
- `tf-p2-f4-t7`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no OpenAPI route).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p app-migrations m0016_partitions_and_hnsw`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f6`.

##### Decisions
- Keep local per-partition HNSW graphs so index builds stay fast and RAM-bounded across multi-year growth.

---

#### `tf-p3-f6-t2` — Implement Zero-Paise Telescoping Waterfall Math

- **Bead ID:** `tf-p3-f6-t2`
- **Parent:** `tf-p3-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`crates/tf-ledger/src/waterfall.rs`)

##### Objective
Implement the 6-term telescoping integer `AttributionWaterfall` (`base_signal + regime_routing + ml_entry_exit + position_mgmt - l5_slippage - statutory_charges == net_pnl`) using `round_half_even_i128` (`tf-core`) with `verify_zero_discrepancy() == Ok(())` matching SQL `chk_waterfall_exact_zero`.

##### Description
Create `crates/tf-ledger/src/waterfall.rs` (`ARCH-09` float-free!) implementing `cashflow_paise`, `gross_realized_paise`, `theoretical_mid_pnl_paise`, `base_signal_paise`, `regime_routing_paise`, `ml_entry_exit_paise`, `position_mgmt_paise`, `l5_slippage_paise` (capturing exact fill-vs-mid integer delta), `statutory_charges_paise >= 0`, and `net_pnl_paise`. Include `ParityTelemetrySnapshot` writer updating Valkey `tf:ledger:parity:{strategy_id}`. Verify `10_000` randomized multi-leg equity/FUT/CE/PE/pyramid/roll trades produce `0 paise` error.

##### Context
Enforces `ADR-C08-03`, Conservation Law 4, and Phase 3 Exit Gate `G3-5`.

##### Priority
`P1`

##### Dependencies
- `tf-p3-f6-t1`

##### Predecessors
- `tf-p3-f6-t1`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: library module).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger waterfall`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f6`.

##### Decisions
- Reuse `tf_core::fixed_point::round_half_even_i128` directly with zero duplicate rounding helpers.

---

#### `tf-p3-f6-t3` — Implement Skip Coalescer Non-Blocking Sink

- **Bead ID:** `tf-p3-f6-t3`
- **Parent:** `tf-p3-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`crates/tf-ledger/src/ingestion/{ring_emitter,skip_coalescer}.rs`, `services/event-worker/src/ledger/ledger_consumer.rs`)

##### Objective
Implement the `< 1.0 µs` zero-alloc non-blocking `outbound_persist` `SpscRing128` (`32_768` slots) sink, Valkey `tf:ledger:skip:*` burst coalescer (`60 s` window, `50_000/day` cap), and `event-worker` JetStream consumer with strict `LiveTaxFillEvent` filtering (`mode = 'LIVE' AND !is_virtual_netting AND broker_id IN (1..5)`).

##### Description
Build `ring_emitter.rs` using `try_push` (`0` blocking SQL/file calls inside `tf-kernel`, `PRE-C08-05`) attaching UUIDv7 `decision_id` (`PRE-C08-01`). Build `skip_coalescer.rs` coalescing identical `(strategy_id, instrument_key, bar_epoch_sec, block_reason)` skipped signals within `skip_coalesce_window_sec = 60` while keeping `taken = true` `100%` lossless. In `ledger_consumer.rs`, write idempotently (`ON CONFLICT DO NOTHING`) to Postgres, quarantine invalid `EQ_DELIVERY` `ISIN` rows to `tf.ledger.dlq` + `P1`, and emit `LiveTaxFillEvent` strictly on `tf.ledger.tax.live_fills`.

##### Context
Implements `ADR-C08-01` and Conservation Law 7 protecting C21 tax purity.

##### Priority
`P1`

##### Dependencies
- `tf-p3-f6-t1`, `tf-p2-f6-t5`

##### Predecessors
- `tf-p3-f6-t1`, `tf-p2-f6-t5`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no DDL/API change).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger ingestion:: && cargo test -p event-worker :ledger_consumer`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f6`.

##### Decisions
- On `outbound_persist >= 85%` fire C12 `P1`; at `>= 98%` activate immediate NVMe spill (`tf-p3-f6-t4`).

---

#### `tf-p3-f6-t4` — Implement NVMe Spill WAL Replayer

- **Bead ID:** `tf-p3-f6-t4`
- **Parent:** `tf-p3-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`crates/tf-ledger/src/ingestion/wal_spill.rs`)

##### Objective
Implement the CRC32C-framed local NVMe spill WAL (`wal_spill_max_mb = 4_096`) sustaining `60 s+` Postgres outages with `0` dropped `taken = true` trades, `>= 10_000 events/s` idempotent drain replay, and `P1` warning at `85%` capacity.

##### Description
Create `crates/tf-ledger/src/ingestion/wal_spill.rs` appending fsynced CRC32C-checked event frames whenever Postgres stalls or ring utilization hits `>= 98%`. At `85%` capacity emit `tf.alerts.emit.p1` (`LEDGER_WAL_SPILL_HIGH`); at `100%` drop non-essential skipped-signal frames while reserving remaining buffer for `100%` of `taken = true` fills. Upon Postgres reconnect, drain in order with `INSERT ... ON CONFLICT (decision_id) DO NOTHING` / `UNIQUE (decision_id, seq_no)` advancing offset only after commit.

##### Context
Mitigates `RACE-16` and underpins C20 Drill 10 (`60 s` Postgres pause) and Phase 3 Exit Gate `G3-7`.

##### Priority
`P1`

##### Dependencies
- `tf-p3-f6-t3`

##### Predecessors
- `tf-p3-f6-t3`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no DDL/API change).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger wal_spill`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f6`.

##### Decisions
- Reuse CRC32C framing helpers from `tf-kernel::wal` rather than inventing a second binary envelope.

---

#### `tf-p3-f6-t5` — Expose pgvector Top-20 Similarity Endpoint

- **Bead ID:** `tf-p3-f6-t5`
- **Parent:** `tf-p3-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`crates/tf-ledger/src/similarity.rs`, `services/api-gateway`)

##### Objective
Implement L2-normalized `setup_embedding vector(64)` encoding (finite-check sanitizing `NaN`/`Inf` -> `0.0`), HNSW cosine query builder (`SET LOCAL hnsw.ef_search = 64`), and `POST /api/v1/ledger/decisions/{decision_id}/similar` meeting `< 50 ms` p99 at `1_000_000` rows (`>= 95%` recall@20).

##### Description
Create `crates/tf-ledger/src/similarity.rs` sanitizing non-finite floats (`EC-C08-13`), unit L2-normalizing 64D vectors, formatting vectors via `app_db::format_vector_literal(&[f32])`, rejecting `k > 100` with HTTP `400`, setting `SET LOCAL hnsw.ef_search = 64` per transaction, and returning top-K neighbors (`distance`, `net_pnl_paise`, `mae_bps`, `mfe_bps`, `exit_regret_paise`) + aggregate win rate. Wire `POST /api/v1/ledger/decisions/{decision_id}/similar` in `services/api-gateway` through `observe_router` (`RL_READ_HEAVY`).

##### Context
Satisfies Phase 3 Exit Gate `G3-6` and feeds UI v3 View 7 HNSW comparison (`tf-p3-f8-t4`).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f6-t1`

##### Predecessors
- `tf-p3-f6-t1`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger similarity && make contracts`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f6`.

##### Decisions
- Filter similarity queries by `mode_filter` and `min_coverage_pct` (default `98.0`) inside SQL before returning top-K rows.

---

#### `tf-p3-f6-t6` — Verify C08 Ledger Outage Resilience

- **Bead ID:** `tf-p3-f6-t6`
- **Parent:** `tf-p3-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`crates/tf-ledger/tests/ledger_outage.rs`)

##### Objective
Write and pass integration tests verifying `0 paise` waterfall across `1_000` mixed trades, `10_000`-skip burst coalescing (`<= 5` rows, `SUM(skip_count) == 10_000`), `LIVE & !is_virtual_netting` tax filter isolation, and a `60 s` Postgres outage replay (`500/500` taken trades, `0` duplicates).

##### Description
Create `crates/tf-ledger/tests/ledger_outage.rs` running against ephemeral Docker PG17 + `pgvector`, Valkey 8, and NATS JS (`app-testkit`): (1) `1_000` mixed equity/FUT/option/roll trades pass `chk_waterfall_exact_zero` with `0 paise` delta; (2) `10_000` duplicate skips over 5 min insert `<= 5` rows summing to `10_000` while `100` interleaved taken trades insert `100` rows; (3) replay `LIVE`, `PAPER`, `SHADOW`, `Sim=255`, and `is_virtual_netting=true` fills confirming `tf.ledger.tax.live_fills` emits strictly `LIVE && !is_virtual_netting && broker_id in 1..=5`; (4) pause Postgres `60 s` during `500` trades, resume, confirm `500/500` arrived with `0` duplicates.

##### Context
Proves Phase 3 Exit Gates `G3-5` and `G3-7` ([C08 Section 10.2–10.4](../../spec/components/C08_decision_ledger_post_exit_rl.md)).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f6-t2`, `tf-p3-f6-t4`, `tf-p3-f6-t5`, `tf-p2-f11-d2`

##### Predecessors
- `tf-p3-f6-t2`, `tf-p3-f6-t4`, `tf-p3-f6-t5`, `tf-p2-f11-d2`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: integration test only).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger --test ledger_outage -- --nocapture`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f6`.

##### Decisions
- Assert `tf-ledger::similarity` recall@20 `>= 95%` against exact brute-force baseline in the same test harness.

---

---

## 5. Feature `tf-p3-f7` — C08 Counterfactual RL Pipeline & Replay API

#### `tf-p3-f7` — Build C08 Counterfactual RL Pipeline

- **Bead ID:** `tf-p3-f7`
- **Parent:** `tf-p3`
- **Type:** `feature`
- **Estimated Effort:** `~35 min (7 atomic leaves)`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08 Decision Ledger & Post-Exit RL](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`crates/tf-ledger`, `services/event-worker`, `services/api-gateway`)

##### Objective
Implement the resumable C11 Lane 2 `+5m..Expiry` ghost counterfactual L5 replay job, C13 Gold RL Parquet trajectory exporter (`Reward_RL`, `>= 5%` stratified skipped signals), grounded Ollama daily/weekly post-mortem with deterministic hallucination verifier, and C08 replay/export OpenAPI endpoints (`/api/v1/ledger/decisions/{id}/replay`).

##### Description
Turns C08's raw persisted ledger into actionable post-exit learning datasets (`gold/rl_trajectories/`) feeding Phase 4 C05 Offline RL, verified operator digests delivered via C12, and interactive replay JSON consumed by UI v3 View 7.

##### Context
Grounded in [C08 Sections 2.1 (`FR-C08-04..07`), 6.3–6.6, 10](../../spec/components/C08_decision_ledger_post_exit_rl.md).

##### Priority
`P1` (blocks `tf-p3-f8-t3` and Phase 4 C05/C06)

##### Dependencies
- `tf-p3-f6`

##### Predecessors
- `tf-p3-f6`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger counterfactual rl_pack postmortem && make contracts`

##### Activity Log
- `2026-12-27`: Feature `tf-p3-f7` created with 4 atomic leaves (`tf-p3-f7-t1..t4`).
- `2026-12-29`: Extended `tf-p3-f7` with 3 atomic leaves (`tf-p3-f7-t5..t7`) for `m0022` journal period rollups, bidirectional timing counterfactuals (`108 B/trade`), and `rl_learning_snapshots` + comparison endpoints.

##### Decisions
- Reuse C02 L5 book-walking simulator and C03 statutory fees verbatim inside counterfactual scoring (`RFC-C08-01`).

---

#### `tf-p3-f7-t1` — Implement Post-Exit Ghost Counterfactual Job

- **Bead ID:** `tf-p3-f7-t1`
- **Parent:** `tf-p3-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`crates/tf-ledger/src/counterfactual.rs`, `services/event-worker/src/ledger/post_exit_dag.rs`)

##### Objective
Implement the resumable C11 Lane 2 `+5m/+15m/+1h/EOD/+1d/EXPIRY` ghost counterfactual replay job computing `exit_regret_paise`, `saved_dd_paise`, and all 4 C02/C03-priced alternative-action scores (`WiderSL_Plus05ATR`, `TighterTrail`, `HoldToNextHorizon`, `TakeSkippedSignal`) with C10 US-DST/split awareness and fenced `lease_token` checkpoints.

##### Description
Create `counterfactual.rs` resolving exact horizons via C10 exchange calendars (US-DST `MCX 23:30` vs `23:55 IST`, `TRUNCATED_AT_EXPIRY`, `PERP_5D_CAP`, corporate-action split factor adjustment `EC-C08-10`). Pull L5 quotes from C13 Silver Parquet (`coverage_pct`), price all 4 alternative actions via C02 + C03 libraries (`PRE-C08-06`: abort on version mismatch), and persist idempotently into `post_exit_outcomes`. Wire `post_exit_dag.rs` using `CheckpointCursor::LedgerPostExit` and fenced `WHERE lease_token = $5` commits (`RACE-09`).

##### Context
Replaces naive mid-price regret with realistic Indian L5 slippage + statutory fee counterfactuals (`RFC-C08-01`).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f6-t6`

##### Predecessors
- `tf-p3-f6-t6`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no DDL/API change).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger counterfactual`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f7`.

##### Decisions
- Mark `PARTIAL_DEPTH_CAPPED` on illiquid 5-level L5 exhaustion (`EC-C08-15`) rather than inventing phantom fills.

---

#### `tf-p3-f7-t2` — Implement Gold RL Parquet Exporter

- **Bead ID:** `tf-p3-f7-t2`
- **Parent:** `tf-p3-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`crates/tf-ledger/src/rl_pack.rs`, `services/event-worker/src/ledger/rl_and_postmortem_jobs.rs`)

##### Objective
Implement the Arrow `60.1.0` (`Metadata` type) / Parquet `60.3.0` (`datafusion 56.0.0` lockstep, Zstd-3) Gold RL exporter computing `Reward_RL = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps)`, enforcing `coverage_pct >= 98.0%`, `>= 5%` stratified skipped signals in `manifest.json`, and `>= 250_000` transitions/sec throughput.

##### Description
Create `crates/tf-ledger/src/rl_pack.rs` writing immutable partitions to `gold/rl_trajectories/strategy={strategy_id}/date={YYYY-MM-DD}/traj-{blake3_8}.parquet` (`row_group = 65_536`) with exact schema (`episode_id: Utf8`, `step_idx: UInt32`, `ts_ns: Int64`, `state_vec: FixedSizeList<Float32, 64>`, `action_id: UInt8`, `reward_f32: Float32`, `next_state_vec: FixedSizeList<Float32, 64>`, `done: Boolean`, `regret_f32: Float32`, `coverage_pct: Float32`). Exclude `coverage_pct < 98.0%` (`EXCLUDED_LOW_COVERAGE`) and `FULL_SYNTH=4`; block manifest seal + emit `P2` if `skipped_fraction < 0.05` (matching C05 `PRE-C05-05`).

##### Context
Produces zero-copy Metal-ready Offline RL experience datasets for Phase 4 C05 (`ADR-C08-02`).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f7-t1`

##### Predecessors
- `tf-p3-f7-t1`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no DDL/API change).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger rl_pack`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f7`.

##### Decisions
- Reject `NaN`/`Inf` in `state_vec` or `next_state_vec` prior to packing; never pollute C05 training tensors.

---

#### `tf-p3-f7-t3` — Implement Grounded Ollama Post-Mortem Verifier

- **Bead ID:** `tf-p3-f7-t3`
- **Parent:** `tf-p3-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`crates/tf-ledger/src/postmortem.rs`, `services/event-worker/src/ledger/rl_and_postmortem_jobs.rs`)

##### Objective
Implement deterministic `PostMortemFactsJson` generation, grounded `app-llm` Ollama daily (`16:00 IST` NSE/BSE, `00:15 IST` MCX) and weekly (`Sat 09:00 IST`) narrative formatting, and the Hallucination-Guard verifier (`100/100` mutated-output rejection test) with deterministic Markdown fallback.

##### Description
Build `crates/tf-ledger/src/postmortem.rs` computing exact verified facts first in Rust, sending constrained JSON formatting prompt via scaffold `app-llm` (`truefill-ollama`, `$0` default), and verifying every cited `decision_id` plus numeric token within `postmortem_num_tolerance = 0.01`. Allow at most `postmortem_llm_max_retries = 1` retry; on repeated failure fall back to the deterministic Rust Markdown template, set `hallucination_guard_passed = false`, increment `tf_ledger_llm_hallucination_rejected_total`, and emit `tf.alerts.emit.p3` (`LEDGER_POST_EXIT_WEEKLY_LLM_POSTMORTEM`). Test against `100` mutated outputs (altered rupees, fake UUID, flipped sign, rounded `> 0.01`) asserting `100/100` rejected.

##### Context
Ensures zero fabricated rupee numbers or fake trade IDs ever reach C12 digests or the operator cockpit (`FR-C08-07`).

##### Priority
`P2`

##### Dependencies
- `tf-p3-f6-t6`

##### Predecessors
- `tf-p3-f6-t6`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no DDL/API change).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger postmortem`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f7`.

##### Decisions
- Fallback template renders strictly from `PostMortemFactsJson` so weekly digests still ship on time when Ollama is stopped.

---

#### `tf-p3-f7-t4` — Expose C08 Decision Replay API

- **Bead ID:** `tf-p3-f7-t4`
- **Parent:** `tf-p3-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`services/api-gateway`)

##### Objective
Expose `GET /api/v1/ledger/decisions`, `GET /api/v1/ledger/decisions/{decision_id}/replay`, `PATCH .../tags`, `GET /api/v1/ledger/postmortems/latest`, and `POST /api/v1/ledger/exports` via `observe_router` with immutable financial-column enforcement and zero OpenAPI drift.

##### Description
Wire all 5 remaining C08 OpenAPI 3.1 endpoints in `services/api-gateway` (`RL_READ_FAST` / `RL_READ_HEAVY` / `RL_MUTATE_STD`): cursor-paginated `decisions` list (`limit <= 200`), `replay?include_ghost_ticks=true` (`< 120 ms` p99 returning `PreTradeSnapshot`, `trade_actions[]`, `AttributionWaterfall`, `post_exit_outcomes[]`, L5 ghost curve), `tags` (`CSRF`, updates `operator_tags`/`operator_notes` only + `app-audit`, never financial columns), `postmortems/latest`, and async `app-io` `CSV|NDJSON|PARQUET` exports returning SHA-256 checksum handle. Regenerate TypeScript types via `make contracts`.

##### Context
Matches [API_DESIGN_AND_CONTRACTS.md Section 3.9](../../spec/pillars/API_DESIGN_AND_CONTRACTS.md) and supplies UI v3 View 7 (`tf-p3-f8-t3`).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f7-t1`, `tf-p3-f7-t3`

##### Predecessors
- `tf-p3-f7-t1`, `tf-p3-f7-t3`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p api-gateway ledger_replay_api && make contracts`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f7`.

##### Decisions
- Reject any attempted edit to financial columns in `PATCH .../tags` with HTTP `403` (`EC-C08-16`).

---

#### `tf-p3-f7-t5` — Implement C08 Period & Dimension Rollups

- **Bead ID:** `tf-p3-f7-t5`
- **Parent:** `tf-p3-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`crates/tf-ledger/src/rollups.rs`, `services/event-worker/src/ledger/rollup_dag.rs`)

##### Objective
Implement deterministic `C08` Daily/Weekly/Monthly/Yearly and Financial-Year (`FY` Apr–Mar) / Calendar-Year (`Cal` Jan–Dec) rollups into `journal_period_rollups` supporting grouping by `Broker`, `Strategy`, `Symbol`, `Regime`, `DOW`, `Hour`, `Side`, and `Tag`.

##### Description
Add `crates/tf-ledger/src/rollups.rs` (`#![forbid(unsafe_code)]`, `ARCH-09` float-free integer `Paise(i64)` / `bps` / `i128` intermediates) aggregating sealed `decision_ledger` rows into `journal_period_rollups` across all 4 period granularities (`DAILY`, `WEEKLY`, `MONTHLY`, `YEARLY`), both calendar bases (`FY`, `CAL`), and all 8 grouping dimensions (`BROKER`, `STRATEGY`, `SYMBOL`, `REGIME`, `DOW`, `HOUR`, `SIDE`, `TAG`). Track exact win/loss counts, gross PnL, itemized fees/slippage drag, net PnL, profit factor bps, expectancy paise, and max drawdown paise. Ensure idempotent `ON CONFLICT (...) DO UPDATE` recomputation triggered incrementally after close seal and nightly inside C11 Lane 2.

##### Context
Builds directly on `m0022` `journal_period_rollups` (`tf-p1-f12-t1`) so **07 · Trade Journal** loads multi-year Calendar heatmaps and dimension matrices in `< 20 ms` without rescanning raw partitioned rows.

##### Priority
`P1`

##### Dependencies
- `tf-p1-f12-t1` (`m0022` `journal_period_rollups` table)
- `tf-p3-f7-t1` (post-exit counterfactual engine)
- `tf-p3-f7-t4` (C08 replay API scaffold)

##### Predecessors
- `tf-p1-f12-t1`, `tf-p3-f7-t1`, `tf-p3-f7-t4`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (`N/A`: DDL owned by `tf-p1-f12-t1` `m0022`).
- [ ] Scoped unit/property tests verify exact `FY` (Apr 1–Mar 31 IST) vs `Cal` boundaries and zero-paise reconciliation across all 8 group-by dimensions.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger rollups::tests::`

##### Activity Log
- `2026-12-29`: Leaf created under `tf-p3-f7` consuming `m0022` `journal_period_rollups`.

##### Decisions
- Kept `FY` (India Apr 1–Mar 31 IST) and `CAL` (Jan 1–Dec 31 IST) rollups materialized separately so tax-aligned and calendar-aligned journal views share exact integer sums.

---

#### `tf-p3-f7-t6` — Implement Entry/Exit Timing Counterfactuals

- **Bead ID:** `tf-p3-f7-t6`
- **Parent:** `tf-p3-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`crates/tf-ledger/src/timing_counterfactuals.rs`)

##### Objective
Implement bidirectional Entry Earlier/Later (`-15m..+15m`) and risk-bounded Exit Earlier/Later (`-15m..EOD`) timing counterfactuals persisted into compact `trade_timing_counterfactuals` (`108 B/trade` fixed-width row with stop-out bitmask).

##### Description
Add `crates/tf-ledger/src/timing_counterfactuals.rs` scanning C13 Silver L5 quotes around each sealed `taken = true` trade:
- **Entry timing offsets (`-15m`, `-10m`, `-5m`, `-2m`, `-1m`, `+1m`, `+2m`, `+5m`, `+10m`, `+15m`):** price net-of-fee delta-paise via C02 L5 walk + C03 fees, recording `entry_efficiency_bps` (`0..=10_000`).
- **Risk-bounded Exit timing offsets (`-15m`, `-10m`, `-5m`, `-2m`, `-1m`, `+1m`, `+2m`, `+5m`, `+10m`, `+15m`, `+30m`, `+1h`, `EOD`):** halt forward exit simulation immediately on original stop-loss or mandatory MIS EOD breach and record the hit inside the `u32` `stop_out_bitmask`, alongside `exit_efficiency_bps` (`0..=10_000`) and Execution Efficiency Quadrant classification.
Assert exact serialized/row size `<= 108 B/trade` (no embedded tick arrays) and respect C10 holiday/US-DST/expiry truncation.

##### Context
Powers the Entry/Exit Timing SVG curves and Execution Efficiency Quadrant in **07 · Trade Journal** while keeping `m0022` metadata well under `< 100 MB/yr`.

##### Priority
`P1`

##### Dependencies
- `tf-p1-f12-t1` (`m0022` `trade_timing_counterfactuals` table)
- `tf-p3-f7-t1` (C02/C03 counterfactual evaluator & C10 horizon resolver)
- `tf-p3-f7-t5` (period rollups pipeline)

##### Predecessors
- `tf-p1-f12-t1`, `tf-p3-f7-t1`, `tf-p3-f7-t5`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (`N/A`: DDL owned by `tf-p1-f12-t1` `m0022`).
- [ ] Unit tests assert `size_of` / row payload `<= 108 B/trade`, stop-out bitmask halting on breached forward stops, and exact L5/C03 pricing parity.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger timing_counterfactuals::tests::`

##### Activity Log
- `2026-12-29`: Leaf created under `tf-p3-f7` implementing bidirectional `-15m..+15m` entry and risk-bounded `-15m..EOD` exit timing counterfactuals.

##### Decisions
- Enforced risk-bounded stop-out termination (`stop_out_bitmask`) on forward exit offsets so journal curves never show illusory "held through stop-loss" gains.

---

#### `tf-p3-f7-t7` — Expose Journal Rollup, RL Snapshot & Comparison APIs

- **Bead ID:** `tf-p3-f7-t7`
- **Parent:** `tf-p3-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`crates/tf-ledger/src/rl_snapshots.rs`, `services/api-gateway/src/routes/journal.rs`)

##### Objective
Implement `rl_learning_snapshots` population plus Model-vs-Model-vs-Rule-Only comparison and Strategy-comparison builders, and expose all new `/api/v1/journal/*` OpenAPI 3.1 endpoints via `observe_router` (`ARCH-06`).

##### Description
Add `crates/tf-ledger/src/rl_snapshots.rs` recording periodic `rl_learning_snapshots` (RL policy reward/regret/coverage/skipped-fraction trajectory over time) and computing exact integer side-by-side comparisons: **Model vs Model vs Rule-Only** (using C08 waterfall buckets) and **Strategy vs Strategy**. Wire `/api/v1/journal/*` routes in `services/api-gateway`:
- `GET /api/v1/journal/rollups` (`period=daily|weekly|monthly|yearly`, `calendar=fy|cal`, `group_by`, `from`, `to` — includes cost/fee/slippage totals)
- `GET /api/v1/journal/calendar` (daily heatmap integer PnL & trade counts)
- `GET /api/v1/journal/trades/{decision_id}/timing-counterfactual` (bidirectional entry/exit counterfactual curve, stop-out bitmask, efficiency quadrant & itemized cost waterfall)
- `GET /api/v1/journal/comparisons/models` (Model vs Model vs Rule-Only matrix)
- `GET /api/v1/journal/comparisons/strategies` (Strategy comparison matrix)
- `GET /api/v1/journal/rl-evolution` (`rl_learning_snapshots` timeline)
- `PATCH /api/v1/journal/trades/{decision_id}/tags` (`playbook_tags`, `mistake_tags`, `notes`; financial columns immutable; emits `tf.journal.rollups.updated`)
Regenerate `docs/openapi/truefill.v1.json` and `ui/src/api/schema.d.ts` via `make contracts`.

##### Context
Supplies every backend contract consumed by the upgraded **07 · Trade Journal** UI view (`tf-p3-f8-t5`).

##### Priority
`P1`

##### Dependencies
- `tf-p1-f12-t1` (`m0022` `rl_learning_snapshots` & rollup tables)
- `tf-p3-f7-t2` (Gold RL Parquet exporter stats)
- `tf-p3-f7-t4` (existing C08 replay API)
- `tf-p3-f7-t5` (`journal_period_rollups` builder)
- `tf-p3-f7-t6` (`trade_timing_counterfactuals` builder)

##### Predecessors
- `tf-p1-f12-t1`, `tf-p3-f7-t2`, `tf-p3-f7-t4`, `tf-p3-f7-t5`, `tf-p3-f7-t6`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`, incl. `ARCH-06` `observe_router`) pass cleanly.
- [ ] OpenAPI/TS SDK passes `make contracts` with zero diff drift.
- [ ] Integration tests verify Model-vs-Model-vs-Rule-Only math, Strategy matrix sorting, and all `/api/v1/journal/*` route responses.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger rl_snapshots::tests:: && cargo test -p api-gateway journal_api && make contracts`

##### Activity Log
- `2026-12-29`: Leaf created under `tf-p3-f7` adding `rl_learning_snapshots`, comparison builders, and `/api/v1/journal/*` endpoints.

##### Decisions
- Served all rollups, heatmaps, curves, and comparison matrices in exact integer paise/bps so `ui/` renders zero financial math.

---

---

## 6. Feature `tf-p3-f8` — UI v3 Research, Coverage, Replay Views

#### `tf-p3-f8` — Deliver UI v3 Research Views

- **Bead ID:** `tf-p3-f8`
- **Parent:** `tf-p3`
- **Type:** `feature`
- **Estimated Effort:** `~25 min (5 atomic leaves)`
- **Research Completed:** `yes`
- **Owning Component(s):** [UI Operator Command Center](../../spec/components/UI_operator_command_center.md) (`ui/src/views/StrategyLab.tsx`, `ui/src/views/DecisionReplay.tsx`)

##### Objective
Deliver React 19 + TypeScript strict UI v3 cockpit Views 6 (`/strategy-lab`) and 7 (`/journal`): Strategy Lab + Gauntlet Scorecard, C14 7D Search-Space Coverage Matrix, C08 Decision Replay + Ghost Curve + Zero-Paise Waterfall, and C08 `pgvector` HNSW Similar-Setup comparison panel — with zero browser-side financial math (`FR-UI-03`).

##### Description
Consumes generated `openapi-fetch 0.17.0` types from `ui/src/api/schema.d.ts` (`make contracts`), renders Replay/equity charts via `lightweight-charts 5.4.0` (with unmount `chart.remove()`), virtualizes decision blotters via `@tanstack/react-virtual 3.15.4`, keeps `vite-plugin-pwa 2.0.0` Service Worker `NetworkOnly` on `/api/*` and `/ws/*`, mounts strictly below the persistent Sticky Safety Header & `RouteErrorBoundary`, and supports keyboard shortcuts `g 6`, `g 7`, and `Space`/`←`/`→` replay scrubbing.

##### Context
Grounded in [UI_operator_command_center.md Section 6.2–6.6](../../spec/components/UI_operator_command_center.md) (Views 6–7).

##### Priority
`P2`

##### Dependencies
- `tf-p3-f3-t5`, `tf-p3-f4-t6`, `tf-p3-f6-t5`, `tf-p3-f7-t4`

##### Predecessors
- `tf-p3-f3-t5`, `tf-p3-f4-t6`, `tf-p3-f6-t5`, `tf-p3-f7-t4`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached (`N/A`: TypeScript/React UI feature; enforce strict TS + ESLint).
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly (`N/A`: UI-only feature; `make contracts` + `tsc --noEmit`).
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- --run StrategyLab DecisionReplay && npm --prefix ui run typecheck`

##### Activity Log
- `2026-12-27`: Feature `tf-p3-f8` created with 4 atomic leaves (`tf-p3-f8-t1..t4`).
- `2026-12-29`: Extended `tf-p3-f8` with `tf-p3-f8-t5` upgrading **07 · Trade Journal** with rollups, Calendar heatmap, timing SVG curves, Efficiency Quadrant, Fees/Slippages, RL Evolution, and comparison matrices.

##### Decisions
- Format integer `_paise`/`_1e4` values strictly via `ui/src/format/money.ts`; forbid floating-point PnL/Greeks math in browser components.

---

#### `tf-p3-f8-t1` — Build Strategy Lab Gauntlet View

- **Bead ID:** `tf-p3-f8-t1`
- **Parent:** `tf-p3-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [UI v3](../../spec/components/UI_operator_command_center.md) (`ui/src/views/StrategyLab.tsx`, `ui/src/components/strategy/`)

##### Objective
Build the Strategy Lab view (`/strategy-lab`, shortcut `g 6`) rendering the human-readable C04 `StrategyIr` AST tree, 6-stage Gauntlet Scorecard (`DSR`, `PBO`, CPCV, WFO, Plateau, `2×` cost, Real-Only, Holdout, `global_n`), C07 attribution comparison, and `Launch Discovery Campaign` form.

##### Description
Consume typed `GET /api/v1/strategies/{id}/ir`, `GET /api/v1/strategies/{id}/gauntlet`, `POST /api/v1/discovery/campaigns`, and `GET /api/v1/positions/{id}/attribution` via `openapi-fetch 0.17.0`. Display explicit pass/fail pills against exact C04/C18 gates (`dsr >= 0.95`, `pbo <= 0.10`, `plateau >= 70%`, `stress_2x >= 0.80`), WS live progress on `tf.strategy.campaign.event`, and Vitest render tests verifying integer money formatting and error-boundary isolation.

##### Context
Replaces raw JSON logs with crisp visual inspection of discovered ASTs before promoting to `PAPER_SHADOW`.

##### Priority
`P2`

##### Dependencies
- `tf-p3-f4-t5`, `tf-p3-f5-t5`

##### Predecessors
- `tf-p3-f4-t5`, `tf-p3-f5-t5`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached (`N/A`: TypeScript/React UI).
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly (`N/A`: UI-only).
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- --run StrategyLab.test.tsx`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f8`.

##### Decisions
- Render `canonical_ast_hash` prefix (`12` hex chars) with click-to-copy alongside `global_n` provenance badge.

---

#### `tf-p3-f8-t2` — Build C14 Seven-Dimension Coverage View

- **Bead ID:** `tf-p3-f8-t2`
- **Parent:** `tf-p3-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [UI v3](../../spec/components/UI_operator_command_center.md) (`ui/src/components/strategy/CoverageMatrixPanel.tsx`)

##### Objective
Build the interactive C14 7-dimension Search-Space Coverage Matrix heatmap (`UNEXPLORED`, `EXPLORING`, `WINNER_FOUND`, `EXHAUSTED_DEAD`, `RETIRED_ONLY`) inside `/strategy-lab` displaying `cumulative_unique_trials_n`, holdout touches, and profile-driven `12 GiB` / `40 GiB` memo cache stats.

##### Description
Consume typed `GET /api/v1/registry/coverage`, `GET /api/v1/registry/counters`, `GET /api/v1/registry/memo/stats`, and WS `tf.registry.events`. Provide facet filters across all 7 dimensions (`underlying`, `timeframe_sec`, `strategy_family`, `feature_set_id`, `ml_model_family`, `regime_profile_id`, `pos_mgmt_family`), colorblind-safe status palette, memo GiB / hit-ratio strip, and click-through trial inspector drawer (`GET /api/v1/registry/trials/{trial_id}`). Add Vitest assertions for all 5 cell status badges.

##### Context
Surfaces unexplored white-space and retired `180 d` anti-zombie cells so solo operator review stays `<= 60 min/week`.

##### Priority
`P2`

##### Dependencies
- `tf-p3-f3-t5`, `tf-p3-f8-t1`

##### Predecessors
- `tf-p3-f3-t5`, `tf-p3-f8-t1`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached (`N/A`: TypeScript/React UI).
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly (`N/A`: UI-only).
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- --run CoverageMatrixPanel.test.tsx`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f8`.

##### Decisions
- Respect `colorblind_palette` flag from `ui_operator_preferences` on all heatmap status fills.

---

#### `tf-p3-f8-t3` — Build C08 Decision Replay View

- **Bead ID:** `tf-p3-f8-t3`
- **Parent:** `tf-p3-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [UI v3](../../spec/components/UI_operator_command_center.md) (`ui/src/views/DecisionReplay.tsx`, `ui/src/components/journal/WaterfallChart.tsx`)

##### Objective
Build the C08 Decision Replay view (`/journal`, shortcut `g 7`) featuring the Taken/Skipped filterable ledger, interactive L5 Replay Scrubber (`Space`, `←`, `→`) with `+5m..EXPIRY` Post-Exit Ghost Curve, 6-term Zero-Paise Attribution Waterfall chart, grounded Post-Mortem card, and operator tag editor.

##### Description
Consume typed `GET /api/v1/ledger/decisions`, `GET /api/v1/ledger/decisions/{id}/replay?include_ghost_ticks=true`, `GET /api/v1/ledger/postmortems/latest`, `PATCH .../tags`, and `POST /api/v1/ledger/exports`. Render entry/pyramid/trail/exit markers, `exit_regret_paise` vs `saved_dd_paise` horizon strip, 4 alt-action replay cards, exact zero-paise waterfall proof badge (`0.00` delta), and `hallucination_guard_passed` shield on the post-mortem card. Scope `Space`/`←`/`→` strictly to replay canvas focus (`UI` shortcut contract).

##### Context
Completes View 7 primary workflows matching [UI_operator_command_center.md Section 6.2](../../spec/components/UI_operator_command_center.md).

##### Priority
`P2`

##### Dependencies
- `tf-p3-f7-t4`

##### Predecessors
- `tf-p3-f7-t4`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached (`N/A`: TypeScript/React UI).
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly (`N/A`: UI-only).
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- --run DecisionReplay.test.tsx`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f8`.

##### Decisions
- Never compute attribution deltas in React; render exact backend `AttributionWaterfall` integer paise values verbatim.

---

#### `tf-p3-f8-t4` — Build C08 Similar-Setup HNSW View

- **Bead ID:** `tf-p3-f8-t4`
- **Parent:** `tf-p3-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [UI v3](../../spec/components/UI_operator_command_center.md) (`ui/src/components/journal/SimilarSetupsPanel.tsx`)

##### Objective
Build the C08 Similar-Setup HNSW comparison panel inside `/journal` calling `POST /api/v1/ledger/decisions/{id}/similar` (`k = 20`), showing cosine distance, aggregate win rate, outcome distribution, `mode_filter` toggle, and one-click side-by-side replay jump.

##### Description
Create `SimilarSetupsPanel.tsx` accepting `mode_filter` (`ALL|LIVE|PAPER|SHADOW`), `min_coverage_pct` (default `98.0`), and `k` (default `20`, capped `<= 100`). Render ranked neighbor rows (`cosine distance`, `net_pnl_paise`, `mae_bps`, `mfe_bps`, `exit_regret_paise`, provenance badge) plus summary KPI pills (`win_rate_pct`, `median_net_paise`, `query_latency_ms`). Clicking any neighbor navigates smoothly to `/journal?decision_id={neighbor_id}` preserving comparison split state. Verify with Vitest mock contract tests.

##### Context
Completes Phase 3 UI v3 (`tf-p3-f8`) enabling fast visual validation of historical analogues before Phase 4 ML automation.

##### Priority
`P2`

##### Dependencies
- `tf-p3-f6-t5`, `tf-p3-f8-t3`

##### Predecessors
- `tf-p3-f6-t5`, `tf-p3-f8-t3`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached (`N/A`: TypeScript/React UI).
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly (`N/A`: UI-only).
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- --run SimilarSetupsPanel.test.tsx`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f8`.

##### Decisions
- Default `mode_filter` to active header mode (`LIVE` or `PAPER`) with explicit badge when viewing cross-mode neighbors.

---

#### `tf-p3-f8-t5` — Upgrade `07 · Trade Journal` Analytics UI View

- **Bead ID:** `tf-p3-f8-t5`
- **Parent:** `tf-p3-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [UI v3](../../spec/components/UI_operator_command_center.md) (`ui/src/views/DecisionReplay.tsx`, `ui/src/components/journal/*`)

##### Objective
Upgrade the **`07 · Trade Journal`** UI view (`/journal`, shortcut `g 7`) with Period/Group switchers, Calendar heatmap, Entry/Exit timing SVG curves, Efficiency Quadrant, Fees/Slippages breakdown, RL Evolution timeline, and Model/Strategy Comparison matrices — styled strictly from the `64` full-page scrollable Paper artboards (`16` pages) in plain English (`ADR-UI-04`/`ADR-UI-05`).

##### Description
Extend `/journal` consuming typed `/api/v1/journal/*` contracts (`tf-p3-f7-t7`) via `openapi-fetch 0.17.0`:
- **Period & Group Switchers:** Daily/Weekly/Monthly/Yearly, `FY` (Apr–Mar) vs `Cal` (Jan–Dec), and all 8 grouping pills (Broker, Strategy, Symbol, Regime, Day of Week, Hour, Side, Tag).
- **Calendar Heatmap:** Daily net-PnL cells honoring `colorblind_palette` preference with click-through day filter.
- **Entry/Exit Timing SVG Curves:** Bidirectional `-15m..+15m` entry and risk-bounded `-15m..EOD` exit curves with explicit stop-out markers (never showing illusory post-stop profit).
- **Execution Efficiency Quadrant:** 2D SVG scatter mapping Entry Efficiency vs Exit Efficiency (`0..100%` formatted from integer bps).
- **Fees & Slippages Breakdown:** Stacked integer rupee waterfall distinguishing brokerage, STT/CTT, exchange/SEBI/stamp/GST, and L5 slippage.
- **RL Evolution Timeline & Comparison Matrices:** `rl_learning_snapshots` progression plus side-by-side **Model vs Model vs Rule-Only** and **Strategy Comparison** matrices.
Ensure zero `C01..C23` codes or jargon appear in rendered UI copy (`PRE-UI-07`) and zero browser-side financial math (`FR-UI-03`).

##### Context
Completes the upgraded **`07 · Trade Journal`** inside TrueFill's `13`-view cockpit (`64` full-page scrollable Paper artboards across `16` pages).

##### Priority
`P2`

##### Dependencies
- `tf-p3-f7-t7` (`/api/v1/journal/*` OpenAPI endpoints)
- `tf-p3-f8-t3` (existing Decision Replay base view)
- `tf-p3-f8-t4` (existing Similar-Setup HNSW panel)

##### Predecessors
- `tf-p3-f7-t7`, `tf-p3-f8-t3`, `tf-p3-f8-t4`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached (`N/A`: TypeScript/React UI).
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly (`N/A`: UI-only; `make contracts` + `tsc --noEmit`).
- [ ] Zero browser-side PnL/efficiency math; zero `C01..C23` spec codes in rendered UI copy (`PRE-UI-07`).
- [ ] Vitest tests cover Period/Group switchers, Calendar heatmap, Timing SVG stop-out marker, Efficiency Quadrant, Fees/Slippages breakdown, RL Evolution timeline, and both Comparison matrices.
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- --run TradeJournalAnalytics.test.tsx && npm --prefix ui run typecheck`

##### Activity Log
- `2026-12-29`: Leaf created under `tf-p3-f8` upgrading **07 · Trade Journal** with all 7 analytics panels.

##### Decisions
- Rendered all timing curves, Calendar heatmap, and Efficiency Quadrant as crisp declarative SVGs consuming backend integer bps/paise verbatim with zero floating-point client computation.

---

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P3_f4_f5_c04_strategy_and_c07_position](P3_f4_f5_c04_strategy_and_c07_position.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
