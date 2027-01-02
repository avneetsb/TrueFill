# TrueFill Implementation Plan — Phase 1 (`tf-p1-f6`, `tf-p1-f7`): C13 Lakehouse & 14 Base External Updaters (`m0009`; `18` Total w/ `tf-p1-f14`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p1-f6, tf-p1-f7` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P1_F6["tf-p1-f6\n(Atomic Leaf Beads)"]
  TF_P1_F7["tf-p1-f7\n(Atomic Leaf Beads)"]
  TF_P1_F6 --> TF_P1_F7
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P1_F6 f0
  class TF_P1_F7 f1
```

---
### Feature `tf-p1-f6` — Build C13 Medallion Lakehouse (`m0009`)

#### `tf-p1-f6` — Build C13 Medallion Lakehouse

- **Bead ID:** `tf-p1-f6`
- **Parent:** `tf-p1`
- **Type:** `feature`
- **Estimated Effort:** `~30 min` (`6` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C13 (`crates/app-migrations`, `crates/tf-lakehouse`)

##### Objective
Create C13 `m0009` (5 tables), implement Bronze `.bin.zst` writer with `80%` spill WAL and JetStream ACK-after-commit (`WritePool<PendingEvent>`, seam `S7`), Silver Zstd-9 `128 MiB` Parquet compactor, Gold option-chain + PIT `ASOF JOIN` materializer, DataFusion `< 500 ms` query engine + `DQ-01..07` validator, and Merkle BLAKE3 `dataset_snapshot_hash` sealer.

##### Description
Turns live NATS tick streams and archived exchange responses into bit-reproducible, point-in-time-safe Apache Arrow + Zstd Parquet datasets powering Phase 2 simulations, Phase 3 research, and Phase 4 ML/regime training.

##### Context
Grounded in [`C13_medallion_data_pipeline.md`](../../spec/components/C13_medallion_data_pipeline.md) and [`DATABASE_AND_SCHEMA_DESIGN.md`](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0009`).

##### Priority
`P0` (Required for EG-P1-1 coverage SLA and EG-P1-3 `< 500 ms` DataFusion scan).

##### Dependencies
- `tf-p0-f4-s6` (Phase 0 DataFusion `< 500 ms` benchmark spike green)
- `tf-p1-f4-t1` (`m0008` precedes `m0009`)
- `tf-p1-f5-t5` (`TF_TICKS_LIVE` tick publisher)
- `tf-p1-f1-t4` (C10 `rules_snapshot_hash`)

##### Predecessors
- `tf-p1-f5-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p tf-lakehouse -- --nocapture`

##### Activity Log
- `2026-12-27`: Feature bead authored with 6 atomic leaves `tf-p1-f6-t1..t6`.

##### Decisions
- Used atomic `_staging/*.tmp -> rename()` commits across Bronze, Silver, and Gold writers so crashes leave zero half-written Parquet files.

---

#### `tf-p1-f6-t1` — Author C13 `m0009` Lakehouse Migration

- **Bead ID:** `tf-p1-f6-t1`
- **Parent:** `tf-p1-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13 (`crates/app-migrations/src/m0009_tf_lakehouse_catalog.rs`)

##### Objective
Create reversible SeaORM 2.0 migration `m0009_tf_lakehouse_catalog.rs` creating all 5 C13 catalog tables (`lakehouse_partitions`, `lakehouse_snapshots`, `lakehouse_snapshot_files`, `data_quality_issues`, `offsite_restore_drills`).

##### Description
Register `m0009_tf_lakehouse_catalog` at `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list`. Enforce 32-byte `BYTEA` checks on `dataset_snapshot_hash` and `rules_snapshot_hash`, hard `CHECK (pit_leak_count = 0)` on `lakehouse_snapshots`, all 9 `rule_code` values (`DQ-01`..`DQ-07`, `PIT_LEAK`, `SCHEMA_DRIFT`) on `data_quality_issues`, and indexes `idx_lh_part_lookup`, `idx_lh_part_backup`, and `idx_dq_date_status`. Implement `down()` dropping in reverse FK order.

##### Context
Matches `C13_medallion_data_pipeline.md` L318–L395 and `DATABASE_AND_SCHEMA_DESIGN.md` §2.2 verbatim.

##### Priority
`P0` (Blocks all C13 catalog commits and restore-drill tracking).

##### Dependencies
- `tf-p1-f4-t1` (`m0008` registered)

##### Predecessors
- `tf-p1-f4-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `make check-migrations && psql "$DATABASE_URL" -Atc "SELECT count(*) FROM pg_constraint WHERE conname LIKE '%pit_leak%'" | grep -qx 1`

##### Activity Log
- `2026-12-27`: Task authored with exact 5-table C13 schema.

##### Decisions
- Enforced `CHECK (pit_leak_count = 0)` directly inside PostgreSQL so no leaking dataset snapshot can ever seal.

---

#### `tf-p1-f6-t2` — Implement Bronze Writer, `WritePool` ACK

- **Bead ID:** `tf-p1-f6-t2`
- **Parent:** `tf-p1-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13 (`crates/tf-lakehouse/src/bronze.rs`, `crates/tf-lakehouse/src/write_pool.rs`)

##### Objective
Implement the immutable Bronze `.bin.zst` (`ZSTD(3)`) writer backed by a `131_072`-frame ring spilling to `_staging/emergency_spill_*.wal` at `80%` fill (`104_857` frames) and JetStream ACK-after-commit via `WritePool<PendingEvent>` (seam `S7`).

##### Description
Buffer incoming `TF_TICKS_LIVE` JetStream messages as `PendingEvent { payload, ack_handle }` inside generic `WritePool<PendingEvent>`. Flush batches to `_staging/*.tmp`, call `sync_all()`, atomically `rename()` to `bronze/.../*.bin.zst`, record BLAKE3 hash in `lakehouse_partitions`, and invoke `ack_handle.ack()` **only after** both disk rename and DB commit succeed (eliminating pre-commit ACK data loss per seam `S7`). When ring fill crosses `>= 0.80` (`tf_lakehouse_bronze_ring_fill_ratio`), spill asynchronously to NVMe emergency WAL and emit C12 `P0` alert.

##### Context
Satisfies `ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md` §2.4 and `EC-C13-15` zero-loss burst guard.

##### Priority
`P0` (Protects raw tick durability under `250_000 ticks/s` expiry bursts).

##### Dependencies
- `tf-p1-f6-t1` (`lakehouse_partitions` table)
- `tf-p1-f3-t3` (C12 P0 alert on spill WAL)
- `tf-p0-f5-d3` (`TF_TICKS_LIVE` JetStream stream)

##### Predecessors
- `tf-p1-f6-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse bronze::tests::spill_wal_at_80_pct_and_ack_after_commit`

##### Activity Log
- `2026-12-27`: Task authored incorporating scaffold seam `S7` `WritePool<PendingEvent>`.

##### Decisions
- Retained `PendingEvent` ACK handles until post-`fsync` rename + DB commit so crashes trigger clean JetStream redelivery.

---

#### `tf-p1-f6-t3` — Implement Silver Zstd-9 Parquet Compactor

- **Bead ID:** `tf-p1-f6-t3`
- **Parent:** `tf-p1-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13 (`crates/tf-lakehouse/src/silver.rs`)

##### Objective
Implement Silver micro-batch flushing (`180 s` / `500_000` rows, `ZSTD(3)`) and nightly `ZSTD(9)` `128 MiB` Parquet compaction with `DELTA_BINARY_PACKED` integer encoding, `RLE_DICTIONARY` symbols, and `16_384`-byte page alignment.

##### Description
Convert validated `TickL5` records into canonical Apache Arrow `60.1.0` (`Metadata` type) `RecordBatch`es (integers in `1e-4` INR, zero floats for price/qty/oi) using `CompactL5Codec` (`ticks_l5_compact_v2`, `FLAG_SUBTICK_EXACT = 0x0020`, `<= 6.8 B/row`, target `~5.8 B/row`, refined further by `tf-p1-f13-t6` `DeltaTickDedup` + `>90d` `ATM ± 6` outer-wing aging + `>180d` `ZSTD(19)` + `DELTA_BINARY_PACKED` to `~14 GB/yr` total (`~38–55 MB/day`, reduced from `~20 GB/yr` / `~32 GB/yr`) across 12 Tier-A + 30 Tier-B underlyings, delivered in `tf-p1-f11-t1` and `tf-p1-f13-t6`). Micro-batch intraday flushes atomically every `180 s` or `500_000` rows using `parquet 60.3.0`. Compact daily micro-batches into sorted `128 MiB` target Parquet row groups compressed with `ZSTD(9)` (`BYTE_STREAM_SPLIT` + `Float16` non-monetary analytics only — zero floats for prices/quantities/PnL — plus `ZSTD(15)` cold compaction after `30 d`, `ZSTD(19)` after `180 d`, Tier-B `>180d` `CompactL1Summary` aging, Gold feature virtualization, and `3` `112 KiB` Zstd Bronze dicts — one per active segment F&O/EQ/MCX — per `tf-p1-f11-t2` & `tf-p1-f13-t6`) inside C11 Lane 2, emitting `CheckpointCursor::Compaction` after each atomic rename. Stream `FULL_SYNTH`/`BACKFILL_SYNTH` on the fly from `synth_gap_descriptors` (`0` synthetic tick bytes persisted). Resolve duplicate timestamps strictly by provenance rank `LIVE_REAL (1) > HIST_REAL (2) > BACKFILL_SYNTH (3) > FULL_SYNTH (4)`.

##### Context
Matches `C13_medallion_data_pipeline.md` Gate 1/Gate 4 Parquet layout and Apple Silicon `16 KiB` unified-memory page alignment.

##### Priority
`P0` (Required for `< 500 ms` DataFusion scans and sustainable `~14 GB/yr` storage, reduced from `~20 GB/yr` / `~32 GB/yr`).

##### Dependencies
- `tf-p1-f6-t2` (Bronze durability)
- `tf-p1-f2-t5` (`CheckpointCursor::Compaction`)

##### Predecessors
- `tf-p1-f6-t2`, `tf-p1-f2-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse silver::tests::zstd9_compaction_and_provenance_precedence`

##### Activity Log
- `2026-12-27`: Task authored with exact `ZSTD(9)` and `128 MiB` row-group targets.

##### Decisions
- Enforced `provenance_rank` ascending deduplication so `LIVE_REAL (1)` is never overwritten by `HIST_REAL (2)` or `BACKFILL_SYNTH (3)`.

---

#### `tf-p1-f6-t4` — Build Gold Option-Chain PIT Materializer

- **Bead ID:** `tf-p1-f6-t4`
- **Parent:** `tf-p1-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13 (`crates/tf-lakehouse/src/gold.rs`, `crates/tf-lakehouse/src/pit.rs`)

##### Objective
Implement Gold option-chain bar/Greek materialization anchored to C10 `continuous_start_ist` plus strict `pit_asof_join` enforcing `available_at_ts_ns <= event_ts_ns` (`0` look-ahead leaks).

##### Description
Build `1m`, `5m`, and `15m` IST-anchored bars (`25` `15m` bars per NSE continuous session, excluding `FLAG_PRE_OPEN`), enriched lazily via Gold feature virtualization (`ADR-C13-05`): persist only compact base `1m`/`5m`/`15m` anchors (`Float16` non-monetary analytics + `BYTE_STREAM_SPLIT` + `ZSTD(15)` -> `~2.8 GB/yr` Gold) and compute derived feature columns (`tf-black76` Greeks, SVI IV, Dealer GEX) on demand in DataFusion. Implement `pit_asof_join(left_events, right_ref, max_staleness_ns)` strictly requiring `right.available_at_ts_ns <= left.event_ts_ns` (making `19:30 IST` EOD FII/DII invisible to same-day `09:15–15:30 IST` bars). Count any violating join candidate as `pit_leak_count`, aborting with `DATA_LEAKAGE_BLOCKED` and writing a `PIT_LEAK` row to `data_quality_issues` if non-zero.

##### Context
Enforces TrueFill System Invariant #2 (Point-in-Time Truth) and `C13_medallion_data_pipeline.md` Gate 4 (`10_000`-pair anti-leakage proof).

##### Priority
`P0` (Blocks look-ahead bias before any Phase 3 backtest touches data).

##### Dependencies
- `tf-p1-f6-t3` (Silver compacted Parquet)
- `tf-p1-f1-t2` (C10 `continuous_start_ist`)
- `tf-p1-f4-t3` (SVI + GEX)

##### Predecessors
- `tf-p1-f6-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse pit::tests::ten_thousand_pairs_zero_lookahead`

##### Activity Log
- `2026-12-27`: Task authored with exact `25` NSE `15m` bar anchor and `10_000`-pair PIT test.

##### Decisions
- Enforced `max_staleness_ns` (default `3 trading days` for FII/DII) so stale reference data is flagged explicitly instead of forward-filled forever.

---

#### `tf-p1-f6-t5` — Build DataFusion Engine, `DQ-01..07` Gates

- **Bead ID:** `tf-p1-f6-t5`
- **Parent:** `tf-p1-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13 (`crates/tf-lakehouse/src/query.rs`, `crates/tf-lakehouse/src/dq.rs`)

##### Objective
Implement the embedded DataFusion `56.0.0` (`arrow 60.1.0` `Metadata` type, `parquet 60.3.0`) SQL query engine (read-only `SELECT`-AST guard, `< 500 ms` 1-day NIFTY option-chain scan) and all 7 numeric data-quality validators (`DQ-01`..`DQ-07`) with `_quarantine/` routing and auto-backfill dispatch.

##### Description
In `query.rs`, parse incoming SQL via `sqlparser` rejecting non-`SELECT` AST nodes (`400 ERR_UNSAFE_SQL`), bind `15 s` query timeout, and register partitioned Silver/Gold Parquet tables for predicate pushdown. In `dq.rs`, enforce inline `DQ-01` (crossed book), `DQ-02` (zero/negative price or orphan qty), `DQ-03` (circuit-band + `15%/25%/50%` jump guard), `DQ-04` (depth monotonicity), `DQ-05` (cumulative volume monotonicity within `100 ms` tolerance), `DQ-06` (`|recv - exchange| > 5 s` skew), and EOD `DQ-07` (`>= 99.5%` real+hist 1-minute bucket coverage triggering C11 backfill). Route failed records to `_quarantine/date=.../reason=.../`.

##### Context
Exact rules from `C13_medallion_data_pipeline.md` L131–L139; satisfies EG-P1-1 and EG-P1-3.

##### Priority
`P0` (Exit gate proof for scan latency and tick completeness SLA).

##### Dependencies
- `tf-p1-f6-t3` (Silver Parquet layout)
- `tf-p0-f4-s6` (DataFusion spike baseline)

##### Predecessors
- `tf-p1-f6-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse dq::tests::all_seven_rules_and_quarantine query::tests::reject_non_select`

##### Activity Log
- `2026-12-27`: Task authored with verbatim `DQ-01..07` thresholds.

##### Decisions
- Enforced AST-level `SELECT`-only parsing before DataFusion planning rather than string prefix matching.

---

#### `tf-p1-f6-t6` — Build Merkle BLAKE3 Snapshot Sealer

- **Bead ID:** `tf-p1-f6-t6`
- **Parent:** `tf-p1-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13 (`crates/tf-lakehouse/src/merkle.rs`)

##### Objective
Implement deterministic Merkle BLAKE3 `dataset_snapshot_hash` sealer binding sorted `lakehouse_partitions` leaf hashes and C10 `rules_snapshot_hash`, persisting sealed rows to `lakehouse_snapshots` and publishing `tf.lakehouse.partition.sealed`.

##### Description
Sort constituent partition entries lexicographically by `relative_path`, construct a binary BLAKE3 Merkle tree over `(relative_path, file_blake3_hex, row_count)`, and fold C10's 32-byte `rules_snapshot_hash` into the domain-separated root (`"TF_SNAP_ROOT_V1\0"`, with leaf tag `"TF_SNAP_LEAF_V1\0"` and node tag `"TF_SNAP_NODE_V1\0"` matching `C13` `FR-C13-07` and `SUB-C10-C11-C12-C13` §6.5). Verify `pit_leak_count == 0` before inserting into `lakehouse_snapshots` and ordered `lakehouse_snapshot_files` inside a single Postgres transaction, then publish `tf.lakehouse.partition.sealed` on `TF_GOVERNANCE_RISK`. Expose `verify_snapshot(hash)` recomputing and confirming byte equality.

##### Context
Guarantees immutable reproducible datasets for C09 replay, C14 trial dedup, C17 AutoFactory Stage 1, and C18 Promotion Dossiers.

##### Priority
`P0` (Required for downstream Phase 2–4 dataset provenance).

##### Dependencies
- `tf-p1-f6-t4` (`pit_leak_count == 0` proof)
- `tf-p1-f6-t5` (`DQ-07` coverage percentage)
- `tf-p1-f1-t4` (`rules_snapshot_hash`)

##### Predecessors
- `tf-p1-f6-t4`, `tf-p1-f6-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse merkle::tests::deterministic_root_and_tamper_detect`

##### Activity Log
- `2026-12-27`: Task authored with domain-separated BLAKE3 Merkle sealing.

##### Decisions
- Domain-separated root hash with `"TF_SNAP_ROOT_V1\0"` (plus `"TF_SNAP_LEAF_V1\0"` / `"TF_SNAP_NODE_V1\0"`) so future schema versions cannot collide with v1 roots.

---

---

### Feature `tf-p1-f7` — Build Fourteen Updaters, SSRF Guard `S8`

#### `tf-p1-f7` — Build Fourteen Automated External Updaters

- **Bead ID:** `tf-p1-f7`
- **Parent:** `tf-p1`
- **Type:** `feature`
- **Estimated Effort:** `~30 min` (`6` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C13, C10, C01 (`crates/tf-lakehouse/src/updaters/`, `crates/tf-lakehouse/src/backup.rs`, `crates/app-pools`)

##### Objective
Implement dial-time SSRF DNS pinning + `path.ancestors()` traversal guards + `CircuitProbeGuard` (seam `S8`), build all 13 non-auth external exchange/broker/regulatory updaters (Source #12 auth lives in `tf-p1-f4-t4`, completing all 14 sources), and wire nightly `rclone crypt` sync plus Sunday Parquet restore drills.

##### Description
Automates zero-babysitting daily ingestion of Indian exchange archives, SPAN `.spn` files, MWPL ban lists, monthly lot/freeze masters, corporate actions, holidays/US-DST, FII/DII (PIT-stamped `19:30 IST`), India VIX, all 3 segment-locked broker instrument masters (`Dhan`, `Zerodha`, `Fyers`), read-only statutory circulars, and immutable Jan 31 2018 FMV checksum audits — archiving untouched raw files to Bronze *before* parsing (`PRE-C13-05` schema drift protection).

##### Context
Grounded in [`ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md`](../../spec/pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) §4 (all 14 sources verbatim).

##### Priority
`P0` (Required for automated daily operation with `<= 15 min/day` operator budget).

##### Dependencies
- `tf-p1-f1-t3` (C10 bi-temporal upsert targets)
- `tf-p1-f2-t6` (C11 DAG scheduling)
- `tf-p1-f6-t2` (Bronze archive writer)
- `tf-p0-f4-s6` (Dhan/Zerodha WS + NCL `.spn` `quick-xml` spike green)
- `tf-p0-f3-t6` (Envoy 1.40 egress allowlist container ready)
- `tf-p0-f5-d2` (`HG-02`: SEBI-whitelisted static IPv4 egress ready)

##### Predecessors
- `tf-p1-f6-t2`, `tf-p1-f2-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse updaters:: backup:: ssrf::`

##### Activity Log
- `2026-12-27`: Feature bead authored covering seam `S8`, all 14 updaters, and `rclone crypt`.

##### Decisions
- Archived every raw HTTP body to Bronze prior to parsing so `PRE-C13-05` header drift never destroys original exchange evidence.

---

#### `tf-p1-f7-t1` — Add SSRF DNS Guard, `CircuitProbeGuard`

- **Bead ID:** `tf-p1-f7-t1`
- **Parent:** `tf-p1-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13 (`crates/tf-lakehouse/src/updaters/http_guard.rs`, `crates/app-resilience`)

##### Objective
Implement dial-time `app_pools::validate_external_url_with_proxy` SSRF DNS pinning, `app_storage::LocalFsBlobStore` built-in `path.ancestors()` traversal validation for ZIP/archive extraction, and RAII `CircuitProbeGuard` half-open probe release (scaffold seam `S8`).

##### Description
Reuse `app_pools::validate_external_url_with_proxy` (plus custom `SsrfSafeResolver: reqwest::dns::Resolve` rejecting RFC 1918, loopback (`127.0.0.0/8`, `::1`), link-local (`169.254.0.0/16`), multicast, and CGNAT IPs at dial time — defeating DNS-rebinding TOCTOU) while pinning Envoy (`egress:3128`) allowlisted hosts. Validate every extracted ZIP/archive member path using `app_storage::LocalFsBlobStore` built-in `path.ancestors()` + canonical root prefix check rejecting `..`, absolute paths, and symlinks (`zip-slip` protection) over `zip 9.10.1`. Implement `CircuitProbeGuard` releasing half-open circuit slots inside `Drop` even on canceled futures or early errors, and explicitly retry/trip read-only external feed calls on HTTP `408` / `429` (honoring `Retry-After`).

##### Context
Hardens scaffold seam `S8` before any updater downloads external archives from NSE, BSE, MCX, or broker CDNs.

##### Priority
`P0` (Security gate for all outbound HTTP downloaders and archive extractors).

##### Dependencies
- `tf-p0-f2-t8` (`app-resilience` baseline ready)
- `tf-p0-f3-t6` (Envoy 1.40 egress proxy configured)

##### Predecessors
- `tf-p0`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse http_guard::tests::ssrf_zip_slip_and_probe_drop`

##### Activity Log
- `2026-12-27`: Task authored addressing scaffold seam `S8` in full.

##### Decisions
- Enforced IP blocking at dial time inside `reqwest::dns::Resolve` rather than pre-flight `lookup_host` to eliminate DNS-rebinding races.

---

#### `tf-p1-f7-t2` — Build NSE, BSE, MCX Bhavcopy Updaters

- **Bead ID:** `tf-p1-f7-t2`
- **Parent:** `tf-p1-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13 (`crates/tf-lakehouse/src/updaters/bhavcopy.rs`)

##### Objective
Implement automated updaters #1 (NSE UDiFF CM/FO Bhavcopy), #2 (BSE UDiFF CM/FO Bhavcopy), and #3 (MCX Bhavcopy + tender-period circular JSON) with Bronze-first archival, header hash checks (`PRE-C13-05`), and Silver fallbacks.

##### Description
Fetch NSE/BSE ISO 20022 UDiFF CSV/ZIP archives (`34`-column header hash check; `>= 1_800` CM / `>= 25_000` FO row guards) and MCX JSON POST responses via `SsrfSafeResolver` + Envoy. Archive raw `.zip.zst`/`.json.zst` to Bronze first. On `404`, schedule C11 retries up to `20:30 IST`; on `403`/schema drift, halt parser with zero partial DB writes, emit C12 `P1` `SCHEMA_DRIFT`, and fall back to Silver `LIVE_REAL` closing bars. Update MCX tender-period dates inside `bitemporal_contract_rules`.

##### Context
Implements Sources #1–#3 verbatim from `ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md` §4.3.

##### Priority
`P1` (Required for EOD settlement truth and MCX tender guard).

##### Dependencies
- `tf-p1-f7-t1` (SSRF + `zip-slip` guard)
- `tf-p1-f6-t2` (Bronze archive writer)
- `tf-p1-f1-t3` (C10 contract rules upsert)

##### Predecessors
- `tf-p1-f7-t1`, `tf-p1-f6-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse updaters::bhavcopy::tests::udiff_header_drift_preserves_bronze`

##### Activity Log
- `2026-12-27`: Task authored covering external sources #1, #2, and #3.

##### Decisions
- Kept zero CAPTCHA/bot-bypass code; HTTP `403` routes directly to documented Silver-tick fallback + `P1` alert.

---

#### `tf-p1-f7-t3` — Build SPAN, MWPL Ban, Lot Updaters

- **Bead ID:** `tf-p1-f7-t3`
- **Parent:** `tf-p1-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13, C10 (`crates/tf-lakehouse/src/updaters/risk_masters.rs`)

##### Objective
Implement automated updaters #4 (NCL SPAN `.spn` XML `s` + `i1..i5`), #5 (NSE/BSE daily MWPL + F&O ban CSV), and #6 (monthly `qtyfreeze.xls` + `fo_mktlots.csv` with 2-of-3 broker consensus fallback across Dhan/Zerodha/Fyers).

##### Description
Parse `nsccl.{YYYYMMDD}.{s|i1..i5}.zip` using `quick-xml` validating `16` `<ra>` scenarios per underlying (`1–2 d` stale -> `+15%` buffer fallback; `> 2 d` stale -> `P0` hard stop). Parse `fo_secban_{DDMMYYYY}.csv` into `surveillance_lists` (`FNO_BAN`); if delayed past `08:45 IST`, carry forward yesterday's bans plus `SOFT_BAN` for `MWPL >= 85%`. Parse monthly lot/freeze masters into `bitemporal_contract_rules`, flagging `>= 20%` deltas into `circular_impact_reports` (`requires_governance_regate = true`); on XLS drift, cross-vote across `>= 3` broker masters.

##### Context
Implements Sources #4–#6 verbatim from `ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md` §4.3 & §4.5.

##### Priority
`P0` (Feeds Phase 2 C03 SPAN engine and blocks accidental F&O ban violations).

##### Dependencies
- `tf-p1-f7-t1` (SSRF + `zip-slip` guard)
- `tf-p0-f4-s5` (Phase 0 `quick-xml` `.spn` spike)
- `tf-p1-f1-t3` (C10 surveillance + contract rules)

##### Predecessors
- `tf-p1-f7-t1`, `tf-p1-f1-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse updaters::risk_masters::tests::span_ban_and_lot_consensus`

##### Activity Log
- `2026-12-27`: Task authored covering external sources #4, #5, and #6.

##### Decisions
- Enforced conservative `SOFT_BAN` on `MWPL >= 85%` stocks whenever morning ban CSV passes `08:45 IST`.

---

#### `tf-p1-f7-t4` — Build Corp-Action, Holiday, Circular Updaters

- **Bead ID:** `tf-p1-f7-t4`
- **Parent:** `tf-p1-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13, C10 (`crates/tf-lakehouse/src/updaters/regulatory.rs`)

##### Objective
Implement automated updaters #7 (NSE/BSE corporate actions), #8 (holiday/Muhurat calendars + US-DST `30 d` coverage check), and #13 (read-only SEBI/exchange/CBDT statutory fee & tax circular radar).

##### Description
Warm up `www.nseindia.com` session cookies once (`1 req/2 s`, `0` CAPTCHA bypasses) for JSON corporate actions and holiday masters with BSE fallback. Classify `SPLIT|BONUS|EXTRA_DIV|ORDINARY_DIV|RENAME|MERGER|DEMERGER`, persist `symbol_lineage.entity_id`, and park unparsed ratios in `circular_impact_reports`. Reconcile `market_holidays` weekly (`Sun 06:00 IST`) and check `PRE-C11-02` `30 d` coverage daily. Poll SEBI RSS / CBDT feeds daily at `19:00 IST` emitting **strictly read-only draft diffs** (`requires_human_confirm = true`) — never auto-mutating `bitemporal_fee_schedules` or `bitemporal_tax_rules`.

##### Context
Implements Sources #7, #8, and #13 verbatim from `ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md` §4.3 & §4.6.

##### Priority
`P1` (Protects strike adjustments, holiday skips, and human-confirmed fee/tax integrity).

##### Dependencies
- `tf-p1-f7-t1` (SSRF guard)
- `tf-p1-f1-t2` (US-DST verifier)
- `tf-p1-f1-t3` (C10 corporate-action math)

##### Predecessors
- `tf-p1-f7-t1`, `tf-p1-f1-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse updaters::regulatory::tests::circular_watch_never_mutates_tax_tables`

##### Activity Log
- `2026-12-27`: Task authored covering external sources #7, #8, and #13.

##### Decisions
- Enforced read-only advisory writes on Source #13 so unverified LLM/regex output can never silently alter tax or fee tables.

---

#### `tf-p1-f7-t5` — Build FII, VIX, Masters, FMV Updaters

- **Bead ID:** `tf-p1-f7-t5`
- **Parent:** `tf-p1-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13, C01, C10 (`crates/tf-lakehouse/src/updaters/reference.rs`)

##### Objective
Implement automated updaters #9 (FII/DII + participant OI stamped `19:30 IST`), #10 (India VIX EOD + ATM IV fallback), #11 (all 3 segment-locked broker daily instrument masters), and #14 (Jan 31 2018 FMV seed + checksum integrity verifier).

##### Description
Parse `fao_participant_oi_{DDMMYYYY}.csv` verifying 4-row `Total` identity and stamping `available_at_ts_ns = max(fetch_ts_ns, trading_date 19:30:00 IST)` for PIT safety. Parse `ind_close_all_{DDMMYYYY}.csv` for India VIX (`[5.0, 95.0]` sanity guard). Parse all 3 broker static masters (`Dhan` F&O CSV, `Zerodha` EQ CSV, `Fyers` MCX/5-segment CSVs; AngelOne & Upstox pruned) into canonical 6-part `InstrumentId` -> BLAKE3 `InstrumentKey(u64)`, cross-checking lot/tick against C10 before atomic `broker_token_map` upsert. Seed static `2018-01-31` NSE/BSE FMV CSV into `grandfathered_fmv_20180131` and verify its full-table BLAKE3/SHA-256 digest monthly (`P0` on tamper).

##### Context
Completes the `14` base external sources (with Source #12 auth delivered in `tf-p1-f4-t4`; extended to **`18` total updaters** by `4` NSE/BSE/MCX/SEBI circular watchers in `tf-p1-f14-t5`).

##### Priority
`P0` (Daily broker masters block live symbol resolution at `08:55 IST`).

##### Dependencies
- `tf-p1-f7-t1` (SSRF + `zip-slip` guard)
- `tf-p1-f4-t1` (`instrument_master` and `broker_token_map` tables)
- `tf-p1-f6-t4` (PIT timestamp consumer)

##### Predecessors
- `tf-p1-f7-t1`, `tf-p1-f4-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse updaters::reference::tests::fii_pit_five_masters_and_fmv_hash`

##### Activity Log
- `2026-12-27`: Task authored covering external sources #9, #10, #11, and #14.

##### Decisions
- Isolated a single failing broker master as `OFFLINE` so healthy peer brokers continue under C11 `DEGRADED_CONTINUE`.

---

#### `tf-p1-f7-t6` — Wire `rclone crypt` Sync, Restore Drill

- **Bead ID:** `tf-p1-f7-t6`
- **Parent:** `tf-p1-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13 (`crates/tf-lakehouse/src/backup.rs`)

##### Objective
Implement nightly `02:00 IST` encrypted `rclone crypt` offsite sync (`--bwlimit 25M`, `10%` read-back check) and Sunday `03:30 IST` random Parquet restore drill recording BLAKE3 verification in `offsite_restore_drills`.

##### Description
Load `StorageRemoteProfile` (`usb_vault_crypt` at `/Volumes/TrueFillVault`, or optional Google Ultra 20 TB `gdrive_ultra_crypt` — `tf-p1-f11-t6`; zero multi-Mac `local_peer_m5` sync) strictly from OpenBao `secret/truefill/lakehouse/rclone_crypt` into ephemeral `SecretString`-backed env vars (never written to plaintext config files). Upload sealed Bronze/Silver/Gold partitions missing `offsite_verified_at` (`~17.2 GB/yr` Silver + `~2.8 GB/yr` Gold = `~20 GB/yr`, `~55–80 MB/day`, reduced from `~32 GB/yr`), update timestamps only after `10%` SHA-256/BLAKE3 spot read-back passes, and block local Bronze pruning while any partition remains unverified (`7d–30d` Bronze / `90d` PG cold offload keeping active PG `< 2.5 GB` driven dynamically by `host_probe` free disk; `C21` tax tables permanently excluded). On Sundays (`03:30 IST`), download random archived Parquet files, verify full BLAKE3 equality vs `lakehouse_partitions.file_blake3_hex`, insert `offsite_restore_drills`, and fire C12 `P0` clearing `offsite_verified_at` on mismatch.

##### Context
Implements `JOB_NIGHTLY_OFFSITE_BACKUP` and `JOB_WEEKLY_SUNDAY_RESTORE_DRILL` from `ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md` §3.4.

##### Priority
`P1` (Prevents permanent loss of historical tick datasets).

##### Dependencies
- `tf-p1-f6-t1` (`offsite_restore_drills` table)
- `tf-p1-f6-t3` (Sealed Parquet files)
- `tf-p1-f3-t3` (C12 P0 tamper/mismatch alert)

##### Predecessors
- `tf-p1-f6-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i128` intermediates) with zero `f32`/`f64` monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse backup::tests::rclone_local_remote_restore_drill_blake3`

##### Activity Log
- `2026-12-27`: Task authored with local-remote `rclone` test harness verification.

##### Decisions
- Blocked local Bronze pruning unconditionally whenever `offsite_verified_at IS NULL`.

---

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P1_f4_f5_c01_brokers_and_black76](P1_f4_f5_c01_brokers_and_black76.md) | [P1_f8_f9_api_gateway_and_ui1](P1_f8_f9_api_gateway_and_ui1.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
