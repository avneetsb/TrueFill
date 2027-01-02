# TrueFill Implementation Plan — Phase 4 (`tf-p4-f1`, `tf-p4-f2`): C05 Strategy-Conditioned ML (`m0014`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p4-f1, tf-p4-f2` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P4_F1["tf-p4-f1\n(Atomic Leaf Beads)"]
  TF_P4_F2["tf-p4-f2\n(Atomic Leaf Beads)"]
  TF_P4_F1 --> TF_P4_F2
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P4_F1 f0
  class TF_P4_F2 f1
```

---
### Feature `tf-p4-f1` — C05 ML Schema, `forust-ml`, `16 B` Evaluator, Calibration Clamps

#### `tf-p4-f1` — Build C05 ML Tables, GBDT Evaluator, Clamps

- **Bead ID:** `tf-p4-f1`
- **Parent:** `tf-p4`
- **Type:** `feature`
- **Estimated Effort:** `25 min` (5 atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** `C05` (`crates/tf-ml`, `services/ml-service`, `crates/app-migrations`)

##### Objective
Deliver C05 PostgreSQL persistence (`ml_models`, `ml_drift_metrics`, `ml_shadow_comparisons`), `forust-ml 0.8.1` (`ObjectiveType::{SquaredLoss, LogLoss, QuantileLoss}`, `save_booster`/`load_booster`) training inside `services/ml-service` (`ml-service:3001`), the zero-allocation `16 B` `FlatTreeNode` evaluator in `crates/tf-ml` (`< 250 µs`), meta-labeling calibration with quantile MAE/MFE stops, and verified safety clamps with `10_000`-tick train/serve parity.

##### Description
Implements the deterministic pure-Rust GBDT pipeline of C05 without Python dependencies. Training executes in `services/ml-service` (`DB_POOL_MAX_CONNECTIONS=6`), exporting compiled trees into contiguous 16-byte L2-resident arrays evaluated inline inside C09 under hard non-widening stop and `[0.0, 1.0]` sizing clamps.

##### Context
Grounded in [C05_strategy_ml_runtime_management.md](../../spec/components/C05_strategy_ml_runtime_management.md) §2.1 (`FR-C05-01..03`, `FR-C05-06`) and §6.1–6.6, plus [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0014`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p3-f4-t6` (C04 `BaseSignal` + causal feature pipeline), `tf-p3-f6-t6` (C08 64D `state_vec` + RL Parquet schema); containment parent: `tf-p4`.

##### Predecessors
- `tf-p3-f8-t4` (Phase 3 parity gate complete).

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 5 child leaves (`tf-p4-f1-t1..t5`) match C05 §6.1–6.6 specs and `m0014` 3-table DDL.
- [ ] **Safety & Lint Compliance:** `cargo clippy -p tf-ml -p tf-ml-service --all-targets -- -D warnings` passes with `#![forbid(unsafe_code)]`, zero `.unwrap()`/`.expect()`/`panic!`, and `ARCH-01`/`ARCH-02`/`ARCH-12` clean.
- [ ] **No Reinvention:** Uses `forust-ml 0.8.1`, `app-ml`, `app-jobs` (`CheckpointCursor::MlTraining`), and `tf-core` `Price(i64)`/`Paise(i64)`.
- [ ] **Test & Contract Proof:** `m0014` `up -> down -> up`, `< 250 µs` Criterion benchmark (`0` heap allocs), and `10_000`-tick parity suite pass.
- [ ] **Clean Commit Readiness:** `git diff` scoped strictly to C05 crates/migrations/tests.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ml -p tf-ml-service --all-targets -- --nocapture && make check-migrations`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f1` from C05 specification.

##### Decisions
- None yet — append with `bd update tf-p4-f1 --append-notes "Decision: ..."`.

---

#### `tf-p4-f1-t1` — Add m0014 C05 ML tables migration

- **Bead ID:** `tf-p4-f1-t1`
- **Parent:** `tf-p4-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C05` (`crates/app-migrations`)

##### Objective
Extend `crates/app-migrations/src/m0014_tf_discovery_strategy_and_ml.rs` with the exact 3 C05 tables and the single-champion partial unique index.

##### Description
Add reversible SeaORM 2.0 `up()`/`down()` DDL for `ml_models` (32-byte `ml_model_hash`, `feature_schema_hash`, `dataset_snapshot_hash`, `role` check, `model_family` check), `ml_drift_metrics` (composite PK `(ts, ml_model_hash)`, `health_state` check), and `ml_shadow_comparisons`, plus `CREATE UNIQUE INDEX idx_one_champion_per_strat_family ON ml_models (strategy_id, model_family) WHERE role = 'CHAMPION'`.

##### Context
Exact DDL in [C05](../../spec/components/C05_strategy_ml_runtime_management.md) §6.3; registered at `FACTORY_ANCHOR:migration_mods`/`migration_list` in `crates/app-migrations/src/lib.rs`. Requires `strategy_catalog` from C04 in the same `m0014` migration.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p3-f4-t6` (C04 `strategy_catalog` table in `m0014`); containment parent: `tf-p4-f1`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `ml_models`, `ml_drift_metrics`, `ml_shadow_comparisons`, and `idx_one_champion_per_strat_family` exist in `m0014_tf_discovery_strategy_and_ml.rs` with exact column types and CHECK constraints.
- [ ] **Safety & Lint Compliance:** `cargo clippy -p app-migrations --all-targets -- -D warnings` exits `0` with `#![forbid(unsafe_code)]` and zero panics.
- [ ] **No Reinvention:** Reuses `sea-orm-migration 2.0` helpers and `FACTORY_ANCHOR` registration in `crates/app-migrations/src/lib.rs`.
- [ ] **Test & Contract Proof:** `make check-migrations` runs `up -> down -> up` cleanly on PostgreSQL 17 and duplicate `CHAMPION` insert for same `(strategy_id, model_family)` fails with `SQLSTATE 23505`.
- [ ] **Clean Commit Readiness:** `git diff` touches only `crates/app-migrations/` and migration test file.
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p app-migrations --test m0014_ml_single_champion`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f1-t1` from C05 §6.3 DDL contract.

##### Decisions
- None yet — append with `bd update tf-p4-f1-t1 --append-notes "Decision: ..."`.

---

#### `tf-p4-f1-t2` — Implement forust-ml trainer in ml-service

- **Bead ID:** `tf-p4-f1-t2`
- **Parent:** `tf-p4-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C05` (`services/ml-service`)

##### Objective
Implement the pure-Rust `forust-ml 0.8.1` histogram GBDT trainer (`ObjectiveType::{SquaredLoss, LogLoss, QuantileLoss}`, `save_booster`/`load_booster`, column-major `Matrix`) inside `services/ml-service` (`ml-service:3001`) configured with `DB_POOL_MAX_CONNECTIONS=6`.

##### Description
Add `services/ml-service/src/train/meta_gbdt.rs` and `services/ml-service/src/train/quantile_mae_mfe.rs` consuming verified `KERNEL_RECORD_L5` Triple-Barrier Parquet snapshots (`crates/tf-ml/src/triple_barrier.rs`), using `ObjectiveType::SquaredLoss` (bps regression), `ObjectiveType::LogLoss` (meta-label probability), and `ObjectiveType::QuantileLoss` (`MAE_q75`/`MAE_q90`), persisting/reloading models via `save_booster`/`load_booster`, computing concurrency uniqueness weights `w_i = 1 / mean_concurrency_i`, enforcing `PRE-C05-01` dataset origin check, and bounding the service Postgres pool strictly to `DB_POOL_MAX_CONNECTIONS=6`.

##### Context
Grounded in [C05](../../spec/components/C05_strategy_ml_runtime_management.md) §2.1 (`FR-C05-01`, `FR-C05-02`), §4.1 (`PRE-C05-01`), and §6.6 (`forust-ml 0.8.1`, `MIT`, `deny.toml`-approved).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f1-t1`, `tf-p3-f6-t6` (C08 Parquet schema); containment parent: `tf-p4-f1`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `meta_gbdt.rs`, `quantile_mae_mfe.rs`, and `triple_barrier.rs` compile with `DB_POOL_MAX_CONNECTIONS=6` enforced in `services/ml-service` config validation.
- [ ] **Safety & Lint Compliance:** `cargo clippy -p tf-ml-service --all-targets -- -D warnings` passes with `#![forbid(unsafe_code)]`, zero `.unwrap()`/`.expect()`, and `ARCH-12` (`cargo deny check`) confirming zero `burn-tch`/`burn-flex`/`pyo3`.
- [ ] **No Reinvention:** Wraps scaffold `app-ml`, `app-jobs` (`CheckpointCursor::MlTraining`), and pinned `forust-ml 0.8.1`.
- [ ] **Test & Contract Proof:** Unit test verifies `PRE-C05-01` rejects non-`KERNEL_RECORD_L5` datasets and trains deterministic histogram trees on a synthetic Triple-Barrier fixture.
- [ ] **Clean Commit Readiness:** `git status` clean with zero temporary Parquet artifacts left behind.
- [ ] **Single Machine Verifier:** `DB_POOL_MAX_CONNECTIONS=6 cargo test -p tf-ml-service train::forust_meta_gbdt`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f1-t2` from C05 §6.6.

##### Decisions
- None yet — append with `bd update tf-p4-f1-t2 --append-notes "Decision: ..."`.

---

#### `tf-p4-f1-t3` — Compile 16B FlatTreeNode zero-alloc evaluator

- **Bead ID:** `tf-p4-f1-t3`
- **Parent:** `tf-p4-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C05` (`crates/tf-ml`)

##### Objective
Compile exported `forust-ml` trees into contiguous 16-byte `#[repr(C, align(16))] FlatTreeNode` arrays and evaluate them in `crates/tf-ml/src/gbdt_fast.rs` under `< 250 µs` p99 with zero heap allocations.

##### Description
Define `FlatTreeNode { split_value: f32, left_child: u32, right_child: u32, feature_idx: u16, missing_goes_left: u8, _pad: u8 }` with compile-time `size_of == 16` and `align_of == 16` assertions, BLAKE3-256 (`blake3 1.8.9`) `ml_model_hash` load verification (`PRE-C05-02`), and a stack-only evaluator benchmarked on a 500-tree depth-6 ensemble (`~448 KiB`).

##### Context
Grounded in [C05](../../spec/components/C05_strategy_ml_runtime_management.md) §2.3 (`NFR-C05`), §4.1 (`PRE-C05-02`, `PRE-C05-03`), and §6.6 (`crates/tf-ml/src/gbdt_fast.rs`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f1-t2`; containment parent: `tf-p4-f1`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `crates/tf-ml/src/gbdt_fast.rs` enforces compile-time `size_of::<FlatTreeNode>() == 16` and `align_of::<FlatTreeNode>() == 16` with BLAKE3-256 manifest verification.
- [ ] **Safety & Lint Compliance:** `ARCH-01` (zero ambient clocks/RNG/`HashMap`/I/O in `gbdt_fast.rs`) and `ARCH-02` (`#![forbid(unsafe_code)]`) pass.
- [ ] **No Reinvention:** Reuses `blake3 1.8.9` / `tf-core` primitives with zero duplicate tree serialization libraries.
- [ ] **Test & Contract Proof:** Criterion benchmark executes 500 depth-6 trees in `< 250 µs` p99 and `dhat` test asserts `0` heap allocations on inference.
- [ ] **Clean Commit Readiness:** Benchmark fixtures checked in compactly (`< 50 KiB`) with clean `git diff`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ml --test flat_tree_zero_alloc && cargo bench -p tf-ml --bench gbdt_fast -- --test`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f1-t3` from C05 §6.6.

##### Decisions
- None yet — append with `bd update tf-p4-f1-t3 --append-notes "Decision: ..."`.

---

#### `tf-p4-f1-t4` — Implement meta-labeling calibration with quantile MAE/MFE stops

- **Bead ID:** `tf-p4-f1-t4`
- **Parent:** `tf-p4-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C05` (`crates/tf-ml`)

##### Objective
Implement out-of-fold Isotonic/Platt probability calibration, fractional-Kelly sizing, quantile `MAE_q75`/`MAE_q90`/`MFE_q75`/`MFE_q90` initial stops, and adaptive trailing stop tightening in `crates/tf-ml`.

##### Description
Add `build_state_vec_64` (exact `[0..31]` C04, `[32..39]` C06, `[40..47]` L5, `[48..55]` Greeks, `[56..63]` position/margin layout), Isotonic (`n_val >= 1_000`) / Platt (`n_val < 1_000`) monotonic `[0.0, 1.0]` calibration (`PRE-C05-04`), Kelly formula `f = clamp(0.25 * (p - (1-p)/b), 0.0, 1.0)` with `b` in `[0.25..5.0]`, and `sl_dist_ml` / `tp_dist_ml` / `trail_dist_t` (`tighten_t <= 0.65`) formulas plus `PASSIVE_TOUCH`/`STEP_IN_LIMIT`/`AGGRESSIVE_CROSS` entry timing rules.

##### Context
Grounded in [C05](../../spec/components/C05_strategy_ml_runtime_management.md) §2.1 (`FR-C05-02`, `FR-C05-03`, `FR-C05-04`), §4.1 (`PRE-C05-04`), and §6.2 (`MlDecision`, `build_state_vec_64`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f1-t3`; containment parent: `tf-p4-f1`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** Calibration knots, fractional-Kelly sizer, quantile MAE/MFE stop formulas, adaptive trailing stop, and 3-way `ExecStyle` rules match C05 §2.1–2.2 verbatim.
- [ ] **Safety & Lint Compliance:** `cargo clippy -p tf-ml --all-targets -- -D warnings` exits `0` with zero `.unwrap()`/`panic!` and `ARCH-01` clean.
- [ ] **No Reinvention:** Reuses `tf-core::{Price, Side, TickL5}` and `tf-strategy::BaseSignal` types directly.
- [ ] **Test & Contract Proof:** Property tests verify monotonic `[0.0, 1.0]` calibration rejection of unsorted knots (`PRE-C05-04`), `size_multiplier` strictly in `[0.0, 1.0]`, and `tighten_t <= 0.65`.
- [ ] **Clean Commit Readiness:** `git diff` limited to `crates/tf-ml/`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ml --test calibration_and_quantile_stops`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f1-t4` from C05 §2.1.

##### Decisions
- None yet — append with `bd update tf-p4-f1-t4 --append-notes "Decision: ..."`.

---

#### `tf-p4-f1-t5` — Verify safety clamp with 10k-tick train-serve parity

- **Bead ID:** `tf-p4-f1-t5`
- **Parent:** `tf-p4-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C05` (`crates/tf-ml`, `crates/tf-kernel`)

##### Objective
Implement `apply_safety_clamp` and verify `100%` train/serve feature parity (`delta <= 1e-12`) across `10_000` ticks between C09 Record mode and live evaluation.

##### Description
Add `crates/tf-ml/src/clamp.rs` enforcing `size_final = clamp(size_multiplier, 0.0, min(1.0, rms_policy_max_mult))`, monotonic non-widening SL (`max` for `Side::Buy`, `min` for `Side::Sell`), direction lock, and C09 `5_000 µs` (`MlResponse` | `MlTimeout`) binary `TFWL` WAL logging. Write golden `10_000`-tick parity test comparing offline Record features/decisions against live streaming evaluation.

##### Context
Grounded in [C05](../../spec/components/C05_strategy_ml_runtime_management.md) §1.3, §2.1 (`FR-C05-06`), §2.3 (`delta <= 1e-12`), and §6.2 (`apply_safety_clamp`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f1-t4`; containment parent: `tf-p4-f1`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `crates/tf-ml/src/clamp.rs` and C09 `MlTimeout` (`5_000 µs`) WAL event path implemented.
- [ ] **Safety & Lint Compliance:** `ARCH-01` and `ARCH-02` pass across `crates/tf-ml/src/clamp.rs` and touched `crates/tf-kernel` modules.
- [ ] **No Reinvention:** Reuses C09 binary `TFWL` WAL event enum without creating a parallel log stream.
- [ ] **Test & Contract Proof:** `proptest` proves `0` stop-widening, `0` direction flips, and `0` `> 1.0x` sizing violations; golden `10_000`-tick test asserts `max_abs_delta <= 1e-12`.
- [ ] **Clean Commit Readiness:** Golden fixture deterministic across macOS ARM64 and Linux CI.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ml --test clamp_and_10k_parity`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f1-t5` from C05 `FR-C05-06`.

##### Decisions
- None yet — append with `bd update tf-p4-f1-t5 --append-notes "Decision: ..."`.

---

---

### Feature `tf-p4-f2` — C05 CQL Metal RL, Drift Detector, Fallback, Scorecard APIs

#### `tf-p4-f2` — Build C05 CQL RL, Drift Fallback, APIs

- **Bead ID:** `tf-p4-f2`
- **Parent:** `tf-p4`
- **Type:** `feature`
- **Estimated Effort:** `25 min` (5 atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** `C05` (`crates/tf-ml`, `services/ml-service`, `services/api-gateway`)

##### Objective
Deliver the `candle-core 0.11.1`/`candle-nn 0.11.1` Metal CQL Offline RL exit policy aligned with C08 rewards, the 10-bin PSI plus 50-trade rolling Brier drift detector with non-blocking fallback and P1 alerts, ML scorecard/drift/clear-fallback REST routes, and the OOS Sharpe ablation gate (`>= +0.10`).

##### Description
Completes C05 runtime exit management and automated operational safety so drifting models degrade automatically to clean base C04 rules within one evaluation cycle without operator babysitting.

##### Context
Grounded in [C05](../../spec/components/C05_strategy_ml_runtime_management.md) §2.1 (`FR-C05-05`, `FR-C05-07`), §2.2, §6.3–6.4, and [API_DESIGN_AND_CONTRACTS.md](../../spec/pillars/API_DESIGN_AND_CONTRACTS.md).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f1-t5`, `tf-p4-f3-t5` (C06 `RegimeVector` slots `[32..39]`), `tf-p3-f2-t5` (C15 Metal/CPU parity harness); containment parent: `tf-p4`.

##### Predecessors
- None.

##### Impediments
- Metal GPU parity execution requires Apple Silicon host; Linux CI executes `CpuSimdBackend` fallback.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 5 leaves (`tf-p4-f2-t1..t5`) match C05 `FR-C05-05`, `FR-C05-07`, §6.4 REST contract, and C17 Stage 5 ablation gate.
- [ ] **Safety & Lint Compliance:** `cargo clippy` clean with zero `.unwrap()`/`panic!`, `ARCH-06` (`--dump-openapi`), and `ARCH-12` (`burn-tch`/`burn-flex` denied).
- [ ] **No Reinvention:** Uses `candle-core 0.11.1`, `candle-nn 0.11.1`, `ndarray 0.17`, `app-audit`, and `app-telemetry`.
- [ ] **Test & Contract Proof:** Metal/CPU parity `< 1e-4`, PSI/Brier auto-fallback integration test, OpenAPI diff `0`, and OOS ablation `>= +0.10` Sharpe pass.
- [ ] **Clean Commit Readiness:** `git status` clean with zero large weight binaries committed.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ml -p tf-ml-service --test cql_and_drift_fallback && make contracts`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f2` from C05 specification.

##### Decisions
- None yet — append with `bd update tf-p4-f2 --append-notes "Decision: ..."`.

---

#### `tf-p4-f2-t1` — Implement candle Metal CQL offline RL trainer

- **Bead ID:** `tf-p4-f2-t1`
- **Parent:** `tf-p4-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C05` (`crates/tf-ml`, `services/ml-service`)

##### Objective
Implement the `candle-core 0.11.1`/`candle-nn 0.11.1` Metal CQL Offline RL trainer (`64 -> 128 -> 128 -> 6`) consuming C08 Parquet trajectories with exact C08-aligned reward `r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps)`.

##### Description
Add `services/ml-service/src/train/cql_offline_rl.rs` and `crates/tf-ml/src/cql.rs` covering discrete actions `Hold`, `TightenTrail`, `TrailToBreakeven`, `PartialBook`, `AddHedge`, and `EarlyExit` (`gamma = 0.98`, `alpha_cql = 1.0`, `exit_advantage_min = 0.05R`). Enforce `PRE-C05-05` manifest check (`coverage_pct >= 98.0%`, `skipped_fraction >= 0.05`) and Metal-vs-CPU parity `abs(p_metal - p_cpu) < 1e-4`.

##### Context
Grounded in [C05](../../spec/components/C05_strategy_ml_runtime_management.md) §2.1 (`FR-C05-05`), §4.1 (`PRE-C05-05`), and §6.6 (`candle-core 0.11.1` + `candle-nn 0.11.1`, banning `burn-tch`/`burn-flex`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f1-t5`, `tf-p4-f3-t5`, `tf-p3-f2-t5`; containment parent: `tf-p4-f2`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `cql_offline_rl.rs` and `cql.rs` implement CQL loss, 6 discrete actions, and `PRE-C05-05` Parquet guard matching C08 reward verbatim.
- [ ] **Safety & Lint Compliance:** `cargo deny check` passes with `burn-tch`/`burn-flex`/`gemm-f16`/`ort`/`pyo3` denied; `#![forbid(unsafe_code)]` enforced.
- [ ] **No Reinvention:** Uses `candle-core 0.11.1`/`candle-nn 0.11.1` and C15 `ComputeBackend` abstraction.
- [ ] **Test & Contract Proof:** Parity test asserts `abs(p_metal - p_cpu) < 1e-4` (CPU self-check on Linux CI) and `PRE-C05-05` blocks datasets with `< 98.0%` coverage or `< 5%` skipped fraction.
- [ ] **Clean Commit Readiness:** Zero scratch Safetensors left in repo root.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ml-service --test cql_reward_and_parity`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f2-t1` from C05 `FR-C05-05`.

##### Decisions
- None yet — append with `bd update tf-p4-f2-t1 --append-notes "Decision: ..."`.

---

#### `tf-p4-f2-t2` — Implement 10-bin PSI with rolling Brier drift detector

- **Bead ID:** `tf-p4-f2-t2`
- **Parent:** `tf-p4-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C05` (`crates/tf-ml`)

##### Objective
Implement the 10-bin Laplace-smoothed PSI monitor (`psi_window = 200`, min `50`, `eps = 1e-6`) paired with the 50-trade rolling Brier Score monitor in `crates/tf-ml/src/drift.rs`.

##### Description
Classify live model health deterministically into `Healthy` (`PSI < 0.15`), `WarnPsi` (`0.15 <= PSI < 0.25`, cap `max_mult = 0.75`), or `FallbackDegraded` (`PSI >= 0.25` OR `Brier_live - Brier_val_baseline >= +0.05`), persist snapshots to `ml_drift_metrics`, and export `tf_ml_psi` and `tf_ml_brier_delta` Prometheus metrics via `app-telemetry`.

##### Context
Grounded in [C05](../../spec/components/C05_strategy_ml_runtime_management.md) §2.1 (`FR-C05-07`), §2.2, and §6.3.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f2-t1`; containment parent: `tf-p4-f2`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `crates/tf-ml/src/drift.rs` implements exact 10-bin PSI and 50-trade Brier calculations with `WarnPsi`/`FallbackDegraded` thresholds.
- [ ] **Safety & Lint Compliance:** `ARCH-01` and `ARCH-02` pass; zero `.unwrap()`/`panic!` on empty bins or zero-count windows.
- [ ] **No Reinvention:** Emits telemetry through scaffold `app-telemetry` without custom Prometheus exporters.
- [ ] **Test & Contract Proof:** Unit tests verify exact PSI math against reference values, `< 50`-signal warmup suppression, `0.15` warn clamp, `0.25` fallback, and `+0.05` Brier trigger.
- [ ] **Clean Commit Readiness:** `git diff` scoped to `crates/tf-ml/`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ml --test psi_brier_drift`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f2-t2` from C05 `FR-C05-07`.

##### Decisions
- None yet — append with `bd update tf-p4-f2-t2 --append-notes "Decision: ..."`.

---

#### `tf-p4-f2-t3` — Wire automatic fallback to base C04 rules with P1 alert

- **Bead ID:** `tf-p4-f2-t3`
- **Parent:** `tf-p4-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C05` (`services/ml-service`, `services/trading-engine`)

##### Objective
Wire non-blocking automatic fallback from `FallbackDegraded` models to base C04 rules within `1` evaluation cycle and emit `tf.ml.drift.alert` plus C12 `P1` alert on `tf.alerts.emit.p1`.

##### Description
Update `services/ml-service/src/serve/shadow_server.rs` and Valkey key `tf:ml:health:{strategy_id}` so any `PSI >= 0.25`, `Brier_delta >= +0.05`, or `5_000 µs` inference timeout transitions the active model to `FallbackDegraded`, disables ML overlay (reverting to clean C04 `BaseSignal` rules at `size_multiplier = 1.0`), publishes `tf.ml.drift.alert` and `tf.alerts.emit.p1`, and latches until TOTP-authenticated reset. Hash tamper publishes `tf.alerts.emit.p0`.

##### Context
Grounded in [C05](../../spec/components/C05_strategy_ml_runtime_management.md) §1.3, §2.1 (`FR-C05-06`, `FR-C05-07`), and §6.3 (Valkey & NATS contracts).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f2-t2`; containment parent: `tf-p4-f2`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** Drift/timeout fallback path updates `tf:ml:health:{strategy_id}`, falls back to C04 rules within `1` cycle, and emits `tf.ml.drift.alert` + `tf.alerts.emit.p1` (and `p0` on SHA-256 tamper).
- [ ] **Safety & Lint Compliance:** `cargo clippy -p tf-ml-service -p tf-trading-engine --all-targets -- -D warnings` clean; non-blocking async publish never stalls P-core tick loop.
- [ ] **No Reinvention:** Uses `app-events` (`async-nats 0.53`) and `app-cache` (`deadpool-redis 0.23`, `app_cache::SingleFlightGroup`) pools.
- [ ] **Test & Contract Proof:** Integration test injects synthetic drifted distribution and stalled inference, asserting base C04 fallback, Valkey state latch, and exact NATS `p1`/`p0` payloads.
- [ ] **Clean Commit Readiness:** `git diff` limited to serving and engine bridge files.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ml-service --test auto_fallback_p1_alert`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f2-t3` from C05 §6.3.

##### Decisions
- None yet — append with `bd update tf-p4-f2-t3 --append-notes "Decision: ..."`.

---

#### `tf-p4-f2-t4` — Expose ML scorecard, drift, clear-fallback REST routes

- **Bead ID:** `tf-p4-f2-t4`
- **Parent:** `tf-p4-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C05` (`services/api-gateway`, `services/ml-service`)

##### Objective
Expose OpenAPI 3.1 endpoints `GET /api/v1/ml/models/{strategy_id}`, `GET /api/v1/ml/drift/{ml_model_hash}`, and TOTP-gated `POST /api/v1/ml/models/{ml_model_hash}/clear-fallback`.

##### Description
Add Axum 0.8 + `utoipa 6.0` handlers in `services/api-gateway/src/routes/ml.rs` returning model calibration/lift scorecards, rolling 10-bin PSI breakdown plus Brier vs baseline, and TOTP + `X-Idempotency-Key` + `app-audit`-logged fallback reset. Regenerate `ui/src/api/schema.d.ts` via `make contracts`.

##### Context
Grounded in [C05](../../spec/components/C05_strategy_ml_runtime_management.md) §6.4 and [API_DESIGN_AND_CONTRACTS.md](../../spec/pillars/API_DESIGN_AND_CONTRACTS.md) §2.4.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f2-t3`; containment parent: `tf-p4-f2`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 3 `/api/v1/ml/*` routes registered via `observe_router` with `utoipa` schemas and `X-TOTP-Code` + `app-audit` enforcement on `clear-fallback`.
- [ ] **Safety & Lint Compliance:** `ARCH-06` (`observe_router` + `--dump-openapi`) and `cargo clippy -p tf-api-gateway -- -D warnings` exit `0`.
- [ ] **No Reinvention:** Reuses `app-auth`, `app-audit`, `app-http`, and RFC 7807 error helpers.
- [ ] **Test & Contract Proof:** Route test verifies missing TOTP returns `401 ERR_TOTP_REQUIRED_OR_INVALID`, valid reset clears latch + writes `app-audit`, and `make contracts` shows `0` drift.
- [ ] **Clean Commit Readiness:** Generated `ui/src/api/schema.d.ts` committed in sync with Rust DTOs.
- [ ] **Single Machine Verifier:** `cargo test -p tf-api-gateway --test ml_routes && make contracts`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f2-t4` from C05 §6.4.

##### Decisions
- None yet — append with `bd update tf-p4-f2-t4 --append-notes "Decision: ..."`.

---

#### `tf-p4-f2-t5` — Verify OOS Sharpe ablation lift gate

- **Bead ID:** `tf-p4-f2-t5`
- **Parent:** `tf-p4-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C05` (`services/ml-service`, `crates/tf-ml`)

##### Objective
Verify the C05 Stage 5 ablation gate enforces `enhanced_oos_sharpe >= raw_oos_sharpe + 0.10`, `enhanced_max_dd_bps <= raw_max_dd_bps`, and `enhanced_trade_count >= 0.50 * raw_trade_count` net of L5 slippage and C03/C10 fees.

##### Description
Add deterministic ablation harness `services/ml-service/tests/oos_sharpe_ablation_gate.rs` evaluating a planted high-signal fixture (must pass and keep ML overlay) plus two negative fixtures (`+0.09` Sharpe lift and `> raw_max_dd_bps`, both must emit `ABLATION_REJECTED_BLOAT` and retain raw C04).

##### Context
Grounded in [C05](../../spec/components/C05_strategy_ml_runtime_management.md) §1.3, §2.1 (`FR-C05-02`), and [C17](../../spec/components/C17_autonomous_alpha_loop.md) Stage 5 Ablation Lift Gate.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f2-t4`; containment parent: `tf-p4-f2`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** Ablation evaluator checks all three inequalities net of C02 slippage and C03/C10 statutory charges with exact `ABLATION_REJECTED_BLOAT` status tag.
- [ ] **Safety & Lint Compliance:** `cargo clippy -p tf-ml-service --tests -- -D warnings` exits `0`.
- [ ] **No Reinvention:** Reuses C09 deterministic Record mode and C03 fee calculator.
- [ ] **Test & Contract Proof:** Positive fixture passes `>= +0.10` lift; negative fixtures (`+0.09`, higher DD, `< 50%` trade count) deterministically reject bloat.
- [ ] **Clean Commit Readiness:** Fixture seeds pinned for reproducible CI runs.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ml-service --test oos_sharpe_ablation_gate`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f2-t5` from C05 §1.3 & C17 Stage 5.

##### Decisions
- None yet — append with `bd update tf-p4-f2-t5 --append-notes "Decision: ..."`.

---

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P4_f3_f4_c06_regime_c17_autofactory](P4_f3_f4_c06_regime_c17_autofactory.md) | [P4_f5_c18_decay_and_hg06](P4_f5_c18_decay_and_hg06.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
