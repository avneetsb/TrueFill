# TrueFill Implementation Plan — Phase 1 (`tf-p1-f1`): C10 Bi-Temporal Market Rules Ledger (`m0007`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p1-f1` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P1_F1["tf-p1-f1\n(Atomic Leaf Beads)"]
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P1_F1 f0
```

---
### Feature `tf-p1-f1` — Build C10 Bi-Temporal Market Rules Ledger (`m0007`)

#### `tf-p1-f1` — Build C10 Bi-Temporal Market Rules Ledger

- **Bead ID:** `tf-p1-f1`
- **Parent:** `tf-p1`
- **Type:** `feature`
- **Estimated Effort:** `~30 min` (`6` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C10 (`crates/tf-rules`, `crates/app-migrations`, `services/api-gateway`)

##### Objective
Implement PostgreSQL 17 bi-temporal rule storage (`m0007`, 11 tables, 6 `EXCLUDE USING gist`), US-DST MCX session resolution (`2020–2030`), fee/tax/corporate-action point-in-time lookups, `< 100 ns` `Arc<RulesSnapshot>` compiler, `/api/v1/rules/*` REST endpoints, and overlap-rejection tests (`SQLSTATE 23P01`).

##### Description
Delivers TrueFill's single source of truth for Indian exchange sessions, contract rules, statutory fees, tax rates, surveillance bans, corporate actions, symbol lineage, and Jan 31 2018 grandfathered FMV (`grandfathered_fmv_20180131`). Zero rule overlaps are physically possible in PostgreSQL, and runtime lookups execute lock-free against an immutable BLAKE3-hashed `Arc<RulesSnapshot>`.

##### Context
Grounded in [`C10_bitemporal_market_rules_ledger.md`](../../spec/components/C10_bitemporal_market_rules_ledger.md) and [`DATABASE_AND_SCHEMA_DESIGN.md`](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0007`). Blocks `tf-p1-f4`, `tf-p1-f5`, `tf-p1-f6`, `tf-p1-f7`, and `tf-p1-f9`.

##### Priority
`P0` (Critical Path for C01, C13, C03, C21).

##### Dependencies
- `tf-p0-f2-t8` (Workspace `crates/tf-rules` and `crates/tf-core` foundation complete)
- `tf-p0-f3-t8` (`crates/app-migrations` `FACTORY_ANCHOR` registration harness complete)
- `tf-p0-f5-d1` (PostgreSQL 17 container with `btree_gist`, `pgvector`, and `pg_duckdb` extensions ready)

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
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p tf-rules && cargo bench -p tf-rules --bench rules_snapshot_lookup`

##### Activity Log
- `2026-12-27`: Feature bead created with 6 atomic leaves `tf-p1-f1-t1..t6`.

##### Decisions
- Kept `jiff 1.1.1` `America/New_York` behind `tf_core::time` facade (resolving `RUSTSEC-2026-0543` with zero `chrono-tz` dependency).

---

#### `tf-p1-f1-t1` — Author C10 `m0007` Bi-Temporal Migration

- **Bead ID:** `tf-p1-f1-t1`
- **Parent:** `tf-p1-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C10 (`crates/app-migrations/src/m0007_tf_extensions_and_bitemporal_rules.rs`)

##### Objective
Create reversible SeaORM 2.0 migration `m0007_tf_extensions_and_bitemporal_rules.rs` installing `btree_gist`, `vector`, and `pg_duckdb`, creating all 11 C10 tables, and adding all 6 `EXCLUDE USING gist` bi-temporal range constraints.

##### Description
Register `m0007_tf_extensions_and_bitemporal_rules` at `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list` in `crates/app-migrations/src/lib.rs`. Enable `CREATE EXTENSION IF NOT EXISTS` for `btree_gist`, `vector`, and `pg_duckdb`. Create exactly these 11 tables in FK order: `market_holidays`, `market_session_slots`, `broker_session_windows`, `bitemporal_contract_rules`, `bitemporal_fee_schedules`, `bitemporal_tax_rules`, `surveillance_lists`, `symbol_lineage`, `corporate_actions`, `grandfathered_fmv_20180131`, and `circular_impact_reports`. Install all 6 `EXCLUDE USING gist` constraints using half-open `[)` `TSTZRANGE` (`ex_holidays_no_overlap`, `ex_broker_win_no_overlap`, `ex_contract_rules_no_overlap`, `ex_fee_sched_no_overlap`, `ex_tax_rules_no_overlap`, `ex_symbol_lineage_no_overlap`). Implement `down()` dropping tables in reverse FK order while keeping shared extensions installed.

##### Context
Matches `C10_bitemporal_market_rules_ledger.md` L372–L528 and `DATABASE_AND_SCHEMA_DESIGN.md` §2.2 verbatim. Zero destructive DDL in `up()`.

##### Priority
`P0` (First migration in `m0007..m0024` chain (`18` migrations / `120` tables); blocks all later migrations).

##### Dependencies
- `tf-p0-f3-t8` (`crates/app-migrations` anchor setup)
- `tf-p0-f5-d1` (PostgreSQL 17 with extension binaries)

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
- [ ] **Single Machine Verifier:** `make check-migrations && psql "$DATABASE_URL" -Atc "SELECT count(*) FROM pg_constraint WHERE contype='x' AND conname LIKE 'ex_%_no_overlap'" | grep -qx 6`

##### Activity Log
- `2026-12-27`: Task specified verbatim from C10 DDL and `DATABASE_AND_SCHEMA_DESIGN.md`.

##### Decisions
- Preserved shared extensions (`btree_gist`, `vector`, `pg_duckdb`) on `down()` so rollback to `m0006` never breaks unrelated schema objects.

---

#### `tf-p1-f1-t2` — Implement US-DST MCX Session Calendar

- **Bead ID:** `tf-p1-f1-t2`
- **Parent:** `tf-p1-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C10 (`crates/tf-rules/src/calendar.rs`)

##### Objective
Implement deterministic NSE, BSE, and MCX session-phase resolution in `crates/tf-rules/src/calendar.rs` with `America/New_York` US-DST switching across `2020–2030` (`23:30 IST` EDT vs `23:55 IST` EST) plus multi-slot Muhurat and Saturday DR windows.

##### Description
Expose `RulesCalendar::active_session_state(exchange, segment, broker_id, ts_ns)` returning exact phase (`PRE_OPEN`, `CONTINUOUS`, `CLOSING`, `POST_CLOSE`, `HOLIDAY`, `AMO_WINDOW`), `mcx_close_ist`, `next_transition_ns`, and `amo_eligibility`. Drive MCX evening close strictly from `America/New_York` UTC offset via `tf_core::time` (`jiff 1.1.1`): `-4h` (EDT) -> `23:30 IST`, `-5h` (EST) -> `23:55 IST`. Include boot self-test `PRE-C10-02` verifying every spring-forward and fall-back transition date from `2020-01-01` through `2030-12-31`.

##### Context
Reuses `jiff 1.1.1` behind `tf_core::time` (retiring `chrono-tz`). Zero ambient `Utc::now()` or `jiff::Timestamp::now()` calls inside `tf-rules` (`ARCH-01`).

##### Priority
`P0` (Required by C11 Market-Calendar Cron DSL and C13 bar anchoring).

##### Dependencies
- `tf-p1-f1-t1` (`market_holidays`, `market_session_slots`, `broker_session_windows` tables)

##### Predecessors
- `tf-p1-f1-t1`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-rules calendar::tests::us_dst_mcx_2020_2030`

##### Activity Log
- `2026-12-27`: Task authored with explicit `2020–2030` US-DST self-test scope.

##### Decisions
- Kept `ts_ns: i64` as an explicit parameter on every calendar method to guarantee replay determinism.

---

#### `tf-p1-f1-t3` — Implement Bi-Temporal Fee, Tax, Corporate Lookup

- **Bead ID:** `tf-p1-f1-t3`
- **Parent:** `tf-p1-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C10 (`crates/tf-rules/src/lookup.rs`, `crates/tf-rules/src/corp_actions.rs`)

##### Objective
Implement bi-temporal `as_of(effective_ts, knowledge_ts)` lookup functions for contract rules, statutory fee schedules (`rate_1e8`), tax rules (`value_i64`), surveillance flags, symbol lineage (`entity_id`), and corporate-action strike/lot adjustments inside `crates/tf-rules`.

##### Description
Add typed query functions returning `ContractRule`, `FeeSchedule`, `TaxRule`, `SurveillanceFlag`, and `SymbolEntityId` keyed on half-open intervals `[valid_from, valid_until)` and `[known_from, known_until)`. Implement corporate-action ratio math in `i128` with half-up rounding for `SPLIT`, `BONUS`, `MERGER`, `DEMERGER`, `RENAME`, and extraordinary dividend (`dividend_1e4 / decl_close_1e4 >= 0.02`, checked via integer cross-multiplication `dividend_1e4 * 100 >= decl_close_1e4 * 2`). Enforce boot check `PRE-C10-05` rejecting any gap in fee schedule effective coverage.

##### Context
Supplies exact integer rate inputs to C03 (`i128` statutory charges) and C21 (cross-broker FIFO and Sec 112A grandfathering).

##### Priority
`P0` (Required for `RulesSnapshot` compilation and C13/C03 integration).

##### Dependencies
- `tf-p1-f1-t1` (`bitemporal_*`, `surveillance_lists`, `symbol_lineage`, `corporate_actions` tables)

##### Predecessors
- `tf-p1-f1-t1`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-rules lookup::tests:: corp_actions::tests::`

##### Activity Log
- `2026-12-27`: Task authored with exact integer extraordinary-dividend cross-multiplication guard.

##### Decisions
- Evaluated extraordinary dividend threshold using `i128` cross-multiplication instead of floating-point division.

---

#### `tf-p1-f1-t4` — Compile Immutable `Arc<RulesSnapshot>` Structure

- **Bead ID:** `tf-p1-f1-t4`
- **Parent:** `tf-p1-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C10 (`crates/tf-rules/src/snapshot.rs`)

##### Objective
Build the sorted, immutable `Arc<RulesSnapshot>` compiler in `crates/tf-rules/src/snapshot.rs` with deterministic 32-byte BLAKE3 `rules_snapshot_hash` and `< 100 ns` p99 binary-search `as_of()` lookups inside `< 32 MiB` resident RAM.

##### Description
Store pre-sorted contiguous `Vec` slices per rule table indexed by compact integer keys (zero `HashMap` to satisfy `ARCH-01` determinism and cache locality). Serialize canonical table bytes in fixed big-endian order into `blake3 1.8.9` `Hasher` to derive `rules_snapshot_hash: [u8; 32]`. Expose `ArcSwap<RulesSnapshot>` hot-reload helper publishing updates onto NATS `tf.rules.snapshot.updated`. Add Criterion benchmark `benches/rules_snapshot_lookup.rs` asserting `< 100 ns` p99 lookup latency across a 10-year rule fixture.

##### Context
Pinned into every C13 `lakehouse_snapshots.rules_snapshot_hash`, C09 `KernelEvent::RulesSpanUpdate`, C14 trial record, and C18 dossier. Satisfies `NFR-C10-06` (`< 32 MiB`).

##### Priority
`P0` (Critical hot-path read contract across C01, C03, C09, C13).

##### Dependencies
- `tf-p1-f1-t2` (Calendar state resolver)
- `tf-p1-f1-t3` (Bi-temporal lookup types)

##### Predecessors
- `tf-p1-f1-t2`, `tf-p1-f1-t3`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-rules snapshot::tests:: && cargo bench -p tf-rules --bench rules_snapshot_lookup -- --test`

##### Activity Log
- `2026-12-27`: Task authored with deterministic BLAKE3 canonical serialization.

##### Decisions
- Replaced hash lookups with sorted contiguous slices for `ARCH-01` determinism and sub-`100 ns` L1 residency.

---

#### `tf-p1-f1-t5` — Wire C10 `/api/v1/rules/*` REST Routes

- **Bead ID:** `tf-p1-f1-t5`
- **Parent:** `tf-p1-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C10 (`services/api-gateway/src/routes/rules.rs`)

##### Objective
Expose all 4 C10 OpenAPI 3.1 endpoints inside `services/api-gateway/src/routes/rules.rs`: `GET /api/v1/rules/as-of`, `GET /api/v1/rules/session`, `GET /api/v1/rules/upcoming`, and TOTP-gated `POST /api/v1/rules/overrides`.

##### Description
Implement `utoipa::ToSchema` DTOs (`RulesAsOfDto`, `SessionStateDto`, `CircularImpactReportDto`, `RuleOverrideReq`) with exact integer fields (`_1e4`, `_1e8`, `value_i64`). Wire `GET` routes under `SESSION` tier (`RL_READ_FAST`) and `POST /api/v1/rules/overrides` under `TOTP` tier (`RL_MUTATE_TOTP`, validating `X-TOTP-Code` via OpenBao `app-auth-totp`, requiring minimum reason length returning `422 REASON_TOO_SHORT`, closing superseded `known_range` atomically, mapping `SQLSTATE 23P01` to `409 OVERLAP_REJECTED`, recording `app-audit`, and emitting `tf.rules.snapshot.updated`).

##### Context
Matches `API_DESIGN_AND_CONTRACTS.md` §3.11 and `C10_bitemporal_market_rules_ledger.md` L541–L545 verbatim.

##### Priority
`P1` (Consumed by UI v1 Circular Radar `tf-p1-f9-t4` and operator overrides).

##### Dependencies
- `tf-p1-f1-t4` (`Arc<RulesSnapshot>` and hash builder)
- `tf-p1-f8-t2` (Auth/CSRF/`X-TOTP-Code` middleware)

##### Predecessors
- `tf-p1-f1-t4`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-api-gateway routes::rules::tests::`

##### Activity Log
- `2026-12-27`: Task authored matching 4 canonical C10 HTTP endpoints.

##### Decisions
- Mapped PostgreSQL `SQLSTATE 23P01` directly to HTTP `409 Conflict` with code `OVERLAP_REJECTED` in RFC 7807 format.

---

#### `tf-p1-f1-t6` — Add C10 Unit Tests, Overlap Proofs

- **Bead ID:** `tf-p1-f1-t6`
- **Parent:** `tf-p1-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C10 (`crates/tf-rules/tests/gist_overlap_rejection.rs`)

##### Objective
Add integration test suite proving all 6 `EXCLUDE USING gist` constraints reject overlapping bi-temporal inserts with `SQLSTATE 23P01`, plus deterministic `rules_snapshot_hash` invariance and gapless fee-schedule verification.

##### Description
Use `app-testkit` ephemeral PostgreSQL 17 with `m0007` applied. For each of the 6 constrained tables (`market_holidays`, `broker_session_windows`, `bitemporal_contract_rules`, `bitemporal_fee_schedules`, `bitemporal_tax_rules`, `symbol_lineage`), assert (a) adjacent half-open `[t0, t1)` + `[t1, t2)` rows succeed, (b) overlapping `valid_range` + `known_range` rows fail with exact `SQLSTATE 23P01`, and (c) closing `known_range` at `t_k` before inserting corrected knowledge `[t_k, infinity)` succeeds. Assert identical BLAKE3 `rules_snapshot_hash` across shuffled row insertion orders.

##### Context
Proves `NFR-C10-04` (`0` overlapping rows physically possible) and `PRE-C10-05` fee continuity gate.

##### Priority
`P0` (Exit gate evidence for Feature `tf-p1-f1`).

##### Dependencies
- `tf-p1-f1-t5` (Full C10 vertical slice wired)

##### Predecessors
- `tf-p1-f1-t5`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-rules --test gist_overlap_rejection -- --nocapture`

##### Activity Log
- `2026-12-27`: Task authored covering all 6 GiST exclusion constraints.

##### Decisions
- Verified half-open `[)` boundary adjacency explicitly so zero-gap rollovers pass while 1-second overlaps fail `23P01`.

---

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P1_f2_f3_c11_jobs_and_c12_alerts](P1_f2_f3_c11_jobs_and_c12_alerts.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
