# TrueFill Implementation Plan — Phase 3 (`tf-p3-f4`, `tf-p3-f5`): C04 Strategy Discovery & C07 Position Mgmt

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p3-f4, tf-p3-f5` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P3_F4["tf-p3-f4\n(Atomic Leaf Beads)"]
  TF_P3_F5["tf-p3-f5\n(Atomic Leaf Beads)"]
  TF_P3_F4 --> TF_P3_F5
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P3_F4 f0
  class TF_P3_F5 f1
```

---
## 2. Feature `tf-p3-f4` — C04 Automated Strategy Discovery (`m0014`)

#### `tf-p3-f4` — Implement C04 Automated Strategy Discovery

- **Bead ID:** `tf-p3-f4`
- **Parent:** `tf-p3`
- **Type:** `feature`
- **Estimated Effort:** `~30 min (6 atomic leaves)`
- **Research Completed:** `yes`
- **Owning Component(s):** [C04 Automated Strategy Discovery](../../spec/components/C04_automated_strategy_discovery.md) ([Sub-Spec](../../spec/subspecs/C04_causal_features_ir_and_gauntlet_math.md), `crates/tf-strategy`, `services/research-worker`, `m0014`)

##### Objective
Deliver C04's 3 `m0014` tables, 7 strictly causal feature families (`0` look-ahead), typed dimensional `StrategyIr` EBNF checker + zero-alloc stack-VM evaluator (`< 15 µs`), evolutionary + optional `$0` Ollama hypothesis generator, 6-stage anti-overfitting gauntlet (CPCV/WFO/DSR(`global_n`)/PBO/`2×` cost/single-shot holdout), and planted-edge + `1_000` random-walk acceptance gate.

##### Description
Executes inside `crates/tf-strategy` (`#![forbid(unsafe_code)]`, `ARCH-01` clean) and `services/research-worker/src/discovery_handler.rs` (isolated via `ARCH-04` from live brokers/cert signing).

##### Context
Grounded in [C04 Sections 2–6, 10](../../spec/components/C04_automated_strategy_discovery.md) and [SUB-C04](../../spec/subspecs/C04_causal_features_ir_and_gauntlet_math.md).

##### Priority
`P1` (blocks `tf-p3-f5`, `tf-p3-f8-t1`, and Phase 4 C05/C17)

##### Dependencies
- `tf-p3-f2` (C15 `ComputeBackend`)
- `tf-p3-f3` (C14 canonicalizer, `global_n`, `DeadZonePrior`, `180 d` anti-zombie, holdout token)
- `tf-p2-f1-t7`, `tf-p2-f4-t7` (Phase 2 prerequisites)

##### Predecessors
- `tf-p3-f2`, `tf-p3-f3`, `tf-p2-f1-t7`, `tf-p2-f4-t7`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-strategy && cargo test -p arch-tests -- arch_01 arch_04`

##### Activity Log
- `2026-12-27`: Feature `tf-p3-f4` created with 6 atomic leaves (`tf-p3-f4-t1..t6`).

##### Decisions
- Express strategies strictly as typed `StrategyIr` DAGs (`ADR-C04-01`); never generate arbitrary Python/Lua/Rust code.
- Always pass C14's monotonic `cumulative_unique_trials_n` into Stage-4 DSR (`ADR-C04-02`).

---

#### `tf-p3-f4-t1` — Add m0014 C04 Strategy Tables

- **Bead ID:** `tf-p3-f4-t1`
- **Parent:** `tf-p3-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C04](../../spec/components/C04_automated_strategy_discovery.md) (`crates/app-migrations/src/m0014_tf_discovery_strategy_and_ml.rs`)

##### Objective
Create `m0014_tf_discovery_strategy_and_ml.rs` defining the 3 C04 tables (`strategy_catalog`, `gauntlet_reports`, `feature_ic_stats`) with `idx_gauntlet_verdict_dsr`, `CHECK` constraints matching the 9-variant C14 `FailReason`, and clean reversible `down()`.

##### Description
Register `m0014_tf_discovery_strategy_and_ml.rs` at `FACTORY_ANCHOR` markers in `crates/app-migrations/src/lib.rs`. Create `strategy_catalog` (`canonical_ast_hash BYTEA UNIQUE CHECK (octet_length = 32)`, `origin IN ('EVOLUTION','LLM','MANUAL')`, `ast_node_count BETWEEN 1 AND 40`), `gauntlet_reports` (`FK strategy_catalog`, `cumulative_unique_trials_n >= 1`, `verdict IN ('PASS','FAIL')`, 9-variant `fail_reason` check, `idx_gauntlet_verdict_dsr`), and `feature_ic_stats` (composite PK `(feature_id, segment, regime_key, horizon_sec, dataset_snapshot_hash)`). Leave C05 ML tables reserved for Phase 4 addition/migration block.

##### Context
Exact DDL specified in [C04 Section 6.3](../../spec/components/C04_automated_strategy_discovery.md) and [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md).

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
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p app-migrations m0014_discovery_tables`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f4`.

##### Decisions
- Match `fail_reason` string enum verbatim to C14's 9-variant `FailReason` check in `m0017`.

---

#### `tf-p3-f4-t2` — Implement Seven Causal Feature Families

- **Bead ID:** `tf-p3-f4-t2`
- **Parent:** `tf-p3-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C04](../../spec/components/C04_automated_strategy_discovery.md) (`crates/tf-strategy/src/features/*.rs`, `src/payoff.rs`)

##### Objective
Implement all 7 strictly causal feature families (`indicators`, `patterns` with `k_confirm`, `structure`, `orderflow`, `greeks`, `payoff` 8 templates, `fundamentals` PIT `T+1 09:15 IST`) outputting the shared 64D `state_vec: [f32; 64]` layout, verified by a `10_000`-tick prefix-truncation causality test (`<= 1e-12`).

##### Description
Build zero-alloc ring-buffered `CausalFeature` implementations in `crates/tf-strategy/src/features/{mod,indicators,patterns,structure,orderflow,greeks,fundamentals}.rs` plus `src/payoff.rs` (`8` `PayoffTemplate`s). Emit `FeatureStatus::{Warmup, Ready, Degraded}` (`DealerGEX` degrades when valid strikes `< 12`), enforce causal confirmation lag `k_confirm` (`ADR-C04-03`: never back-date swing pivots), and populate the canonical `[f32; 64]` slots (`[0..31]` C04, `[32..39]` zeroed for C06, `[40..47]` L5 microstructure, `[48..55]` Black-76 Greeks/IV, `[56..63]` zeroed for C07/C03/C09). Verify zero `NaN`/`Inf` on flat/zero-volume series and `eval(series[0..=t])[t] == eval(series[0..=t+50])[t]` within `1e-12` across `10_000` ticks.

##### Context
Satisfies Phase 3 Exit Gate `G3-1`, Conservation Law 5, and [SUB-C04 Section 1](../../spec/subspecs/C04_causal_features_ir_and_gauntlet_math.md).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f2`

##### Predecessors
- `tf-p3-f2`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: pure feature crate).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-strategy features::prefix_truncation_causality`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f4`.

##### Decisions
- Use `BTreeMap`-free fixed arrays and ring buffers in feature updates to guarantee `0` heap allocations on the C09 hot path.

---

#### `tf-p3-f4-t3` — Implement StrategyIr EBNF Dimensional Checker

- **Bead ID:** `tf-p3-f4-t3`
- **Parent:** `tf-p3-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C04](../../spec/components/C04_automated_strategy_discovery.md) (`crates/tf-strategy/src/ir/{ast,typecheck,canonicalize,eval}.rs`)

##### Objective
Implement the typed `StrategyIr` EBNF AST (`BTreeMap` params), formal `DimType` (`Price`, `Ratio`, `Bps`, `Vol`, `Count`, `Bool`) dimensional checker, bridge to C14's 7-pass CBOR canonicalizer, and zero-alloc stack-VM evaluator (`[VmOp; 64]`, `< 15 µs` p99).

##### Description
Build `crates/tf-strategy/src/ir/ast.rs` enforcing `max_nodes <= 24` (hard cap `40`) and `max_entry_predicates <= 6`. Build `typecheck.rs` rejecting unit mismatches (`Price + Ratio`, non-`Bool` inside `And/Or/Not`, negative lag) verified by `10_000` random invalid ASTs (`0` false accepts). Bridge `canonicalize.rs` directly to `tf_ledger::registry::canonicalize_7pass` (zero duplicate canonicalizer!). Build `eval.rs` compiling ASTs to `[VmOp; 64]` stack bytecode returning `Option<BaseSignal>` with `0` heap allocations and aborting on non-`Ready` feature slots.

##### Context
Enforces `ADR-C04-01` and [SUB-C04 Section 2](../../spec/subspecs/C04_causal_features_ir_and_gauntlet_math.md).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f4-t2`, `tf-p3-f3-t2`

##### Predecessors
- `tf-p3-f4-t2`, `tf-p3-f3-t2`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: pure library module).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-strategy ir::`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f4`.

##### Decisions
- Reuse `tf_ledger::registry::canonicalize_7pass` directly so C04 `BaseSignal.strategy_ir_hash` equals C14 `canonical_ast_hash` bit-for-bit.

---

#### `tf-p3-f4-t4` — Build Evolutionary Ollama Hypothesis Generator

- **Bead ID:** `tf-p3-f4-t4`
- **Parent:** `tf-p3-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C04](../../spec/components/C04_automated_strategy_discovery.md) (`crates/tf-strategy/src/evolution/*.rs`, `services/research-worker/src/discovery_handler.rs`)

##### Objective
Implement Stage-1 Spearman rank IC screening, seeded `ChaCha8Rng` (`rand_chacha 0.10.1`) evolutionary AST search (with `DeadZonePrior` & `tf:registry:zombie:*` pre-filter), optional `$0` local Ollama hypothesis co-pilot (`app-llm`, max `2` repair retries), and C11 Lane 3 checkpointed `discovery_handler.rs` inside `services/research-worker`.

##### Description
Build `crates/tf-strategy/src/evolution/{ic_screen,genetic,llm_copilot,prefilter}.rs`:
- `ic_screen.rs`: `statrs 0.19.1` + `rayon` Spearman IC (`|IC| >= 0.02`, `t >= 2.0`, 6m stability `>= 70%`) cached in `feature_ic_stats` and Valkey `tf:discovery:ic_cache:*` (`app_cache::SingleFlightGroup`).
- `genetic.rs`: deterministic `ChaCha8Rng` (`rand_chacha 0.10.1`) tournament selection, type-safe crossover, 3-way mutation, linear node parsimony penalty (`lambda_nodes = 0.03`), and provenance-weighted fitness (`LIVE_REAL=1.00`, `HIST_REAL=0.95`, `BACKFILL_SYNTH=0.60`, `FULL_SYNTH=0.25`).
- `llm_copilot.rs`: reuses scaffold `app-llm` targeting optional `truefill-ollama` (`:11434`, `$0` default) emitting strict JSON `StrategyIr` checked by `typecheck.rs` (`max_repair_retries = 2`).
- `services/research-worker/src/discovery_handler.rs`: executes `32`-candidate C11 Lane 3 micro-batches with fenced checkpoints and `POST /api/v1/discovery/campaigns` trigger, consuming candidate underlyings exclusively from C22 `ActiveUniverseSnapshot` (`ARCH-13`), attaching `StrategyCapitalSpec` sizing metadata (`MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05)`), and honoring `host_probe` AC-power-only / `70%` fanless duty-cycle Lane 3 guards (`tf-p1-f11-t3`).

##### Context
Ensures zero ambient `thread_rng` (`ARCH-01`), zero live-broker links (`ARCH-04`), and optional zero-cost LLM creativity gated by hard dimensional checks.

##### Priority
`P1`

##### Dependencies
- `tf-p3-f4-t1`, `tf-p3-f4-t3`, `tf-p3-f3-t3`, `tf-p3-f3-t5`

##### Predecessors
- `tf-p3-f4-t1`, `tf-p3-f4-t3`, `tf-p3-f3-t3`, `tf-p3-f3-t5`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-strategy evolution:: && cargo test -p arch-tests -- arch_04`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f4`.

##### Decisions
- When `truefill-ollama` (`--profile llm`) is disabled or unreachable, discovery proceeds deterministically with pure evolutionary search.

---

#### `tf-p3-f4-t5` — Implement Six-Stage Anti-Overfit Gauntlet

- **Bead ID:** `tf-p3-f4-t5`
- **Parent:** `tf-p3-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C04](../../spec/components/C04_automated_strategy_discovery.md) (`crates/tf-strategy/src/gauntlet/*.rs`, `services/api-gateway`)

##### Objective
Implement the sequential 6-stage anti-overfitting gauntlet (`min_oos_trades >= 100`, CPCV `N=6, k=2` `15` paths + `1%` embargo, WFO `>= 0.50`, DSR(`global_n`) `>= 0.95` + PBO `<= 0.10`, `±10%/±20%` plateau `>= 70%` + `2×` cost `>= 0.80`, real-only `>= 0.80` + shock DD `<= min(0.15, policy_max_dd)` + single-shot holdout `>= 0.80`) plus `GET /api/v1/strategies/{id}/{ir,gauntlet}`.

##### Description
Build `crates/tf-strategy/src/gauntlet/{cpcv,wfo,dsr_pbo,plateau,stress,runner}.rs`. Abort early on the first failed stage mapping directly to C14's exact 9-variant `FailReason`. Require live C14 `cumulative_unique_trials_n` for Stage-4 DSR (`PRE-C04-02`: fail closed if C14 unreachable) and call `touch_holdout()` atomically before Stage-6 holdout evaluation. Persist results in `gauntlet_reports`, publish `tf.strategy.candidate.passed` on pass, and expose `GET /api/v1/strategies/{strategy_id}/ir` and `GET /api/v1/strategies/{strategy_id}/gauntlet` in `services/api-gateway`.

##### Context
Exact math matches [SUB-C04 Section 4](../../spec/subspecs/C04_causal_features_ir_and_gauntlet_math.md) (`DSR 0.9574` vs `0.7010` vs `0.9563`, `PBO 1/15` vs `2/15`) and C18 Gate 1 thresholds.

##### Priority
`P1`

##### Dependencies
- `tf-p3-f4-t4`, `tf-p2-f1-t7`

##### Predecessors
- `tf-p3-f4-t4`, `tf-p2-f1-t7`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-strategy gauntlet:: && make contracts`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f4`.

##### Decisions
- CPU `i64`/`f64` C09 replay is the sole authoritative gauntlet verdict (`ADR-C15-02`); Metal `f32` only screens Stage-1 candidates.

---

#### `tf-p3-f4-t6` — Verify Planted-Edge Random-Walk Gauntlet Gate

- **Bead ID:** `tf-p3-f4-t6`
- **Parent:** `tf-p3-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C04](../../spec/components/C04_automated_strategy_discovery.md) (`crates/tf-strategy/tests/discovery_planted_and_rw_gate.rs`)

##### Objective
Write and pass the statistical acceptance suite proving C04 rediscovers `>= 9/10` planted-edge strategies (`SNR >= 1.5`) while rejecting `>= 990/1_000` (`>= 99%`) random-walk candidates, plus rejects a `BACKFILL_SYNTH`-only exploit at Stage 6.

##### Description
Create `crates/tf-strategy/tests/discovery_planted_and_rw_gate.rs` using deterministic seeded `ChaCha8Rng` (`rand_chacha 0.10.1`): (1) embed `10` synthetic alpha signals inside realistic L5 noise (`SNR >= 1.5`) and assert `>= 9/10` survive all 6 gauntlet stages; (2) evolve `1_000` candidate ASTs over shuffled random-walk series with C14 `global_n` tracking and assert `>= 990/1_000` are rejected; (3) inject a strategy profiting strictly on `BACKFILL_SYNTH=3` ticks and assert Stage 6 fails with `FailReason::SyntheticShockFail` (`SYNTHETIC_BIAS_DETECTED`); (4) assert `PRE-C04-01` PIT breach aborts immediately with `DiscoveryError::PitViolation`.

##### Context
Satisfies Phase 3 Exit Gate `G3-2` and [C04 Section 10.2–10.4](../../spec/components/C04_automated_strategy_discovery.md).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f4-t5`

##### Predecessors
- `tf-p3-f4-t5`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: test suite only).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-strategy --test discovery_planted_and_rw_gate --release -- --nocapture`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f4`.

##### Decisions
- Run under `--release` so the `1_000`-candidate random-walk sweep finishes inside CI timeout bounds deterministically.

---

---

## 3. Feature `tf-p3-f5` — C07 Position Management Engine (`m0015`)

#### `tf-p3-f5` — Implement C07 Position Management Engine

- **Bead ID:** `tf-p3-f5`
- **Parent:** `tf-p3`
- **Type:** `feature`
- **Estimated Effort:** `~25 min (5 atomic leaves)`
- **Research Completed:** `yes`
- **Owning Component(s):** [C07 Position Management Engine](../../spec/components/C07_position_management.md) (`crates/tf-position`, `m0015`)

##### Objective
Deliver C07's 3 `m0015` tables, exact integer-paise House-Money pyramiding (`locked_risk_paise <= 1.0R`) with hard anti-martingale default, 3-stage scale-out runners + breakeven trailing stop, Indian F&O expiry rolls (`T-4` stock / `T-1` index `14:00 IST`) + Free-Trade spread converter, and cost-aware `2.5×` Delta/Gamma deadband hedger passing `50_000`-scenario property tests (`< 10 µs` p99).

##### Description
Executes inline inside C09 Step 7 (`crates/tf-position`, `#![forbid(unsafe_code)]`, `ARCH-01`, `ARCH-09` float-free money math), emitting canonical `TaggedAdjustment` carrying `OrderIntent` and discrete `tf.ledger.events` mapped 1:1 to C08 `trade_actions`.

##### Context
Grounded in [C07 Sections 6.1–6.6, 10](../../spec/components/C07_position_management.md) and [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0015`).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f4-t3` (`PayoffTemplate`, `StrategyIr`)
- `tf-p2-f1-t7`, `tf-p2-f4-t7`, `tf-p2-f5-t7` (Phase 2 prerequisites)

##### Predecessors
- `tf-p3-f4-t3`, `tf-p2-f1-t7`, `tf-p2-f4-t7`, `tf-p2-f5-t7`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-position && cargo test -p arch-tests -- arch_09`

##### Activity Log
- `2026-12-27`: Feature `tf-p3-f5` created with 5 atomic leaves (`tf-p3-f5-t1..t5`).

##### Decisions
- Perform all risk-lock, breakeven, and Free-Trade conversion math in checked `i128 -> Paise(i64)` (`ADR-C07-03`).

---

#### `tf-p3-f5-t1` — Add m0015 C07 Position Tables

- **Bead ID:** `tf-p3-f5-t1`
- **Parent:** `tf-p3-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C07](../../spec/components/C07_position_management.md) (`crates/app-migrations/src/m0015_tf_regime_and_position_mgmt.rs`)

##### Objective
Create `m0015_tf_regime_and_position_mgmt.rs` defining the 3 C07 tables (`position_mgmt_specs`, `managed_positions`, `position_adjustment_events`) with `idx_pos_adj_position_ts`, exact `action_type`/`order_intent`/`outcome` checks, and reversible `down()`.

##### Description
Register `m0015` at `FACTORY_ANCHOR` markers in `crates/app-migrations/src/lib.rs`. Create `position_mgmt_specs` (`spec_hash BYTEA PK`, `allow_averaging_down DEFAULT FALSE`), `managed_positions` (`initial_1r_paise > 0`, `combined_stop_1e4`, `locked_risk_paise`, `state IN ('OPEN','SCALING_OUT','CONVERTED_FREE','CLOSED')`), and `position_adjustment_events` (`action_type`, `order_intent`, `outcome`, `est_cost_paise`, `delta_pnl_paise`, `idx_pos_adj_position_ts`). Leave C06 regime tables cleanly scoped for Phase 4.

##### Context
Matches [C07 Section 6.3](../../spec/components/C07_position_management.md) and [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md).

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
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p app-migrations m0015_position_tables`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f5`.

##### Decisions
- `position_mgmt_specs` uses deterministic RFC 8949 CBOR (`ciborium 0.2.2` with explicit `cmp_value_rfc8949` bytewise map key sort, optional `cbor2 1.0.6`) + `blake3 1.8.9` `spec_hash` pinned into C14 and C18 certs.

---

#### `tf-p3-f5-t2` — Implement House-Money Integer Pyramiding Guard

- **Bead ID:** `tf-p3-f5-t2`
- **Parent:** `tf-p3-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C07](../../spec/components/C07_position_management.md) (`crates/tf-position/src/{spec,state,pyramid}.rs`)

##### Objective
Implement `PositionMgmtSpec`, `ManagedPosition`, `Tranche`, exact checked `i128 -> Paise(i64)` House-Money pyramiding (`1.0× -> 0.5× -> 0.25×`, `locked_risk_paise <= 1.0R`), and the hard default anti-martingale block (`allow_averaging_down = false`).

##### Description
Create `spec.rs` (canonical CBOR via `ciborium 0.2.2` + `cmp_value_rfc8949` and `blake3 1.8.9` `spec_hash`), `state.rs` (`ManagedPosition` using `SmallVec` `<= 5` tranches, `Price(i64)`, `Paise(i64)`), and `pyramid.rs` implementing `Upright`, `HouseMoney`, `StructureMlConfirmed`, and `verify_house_money_lock(pos, new_tranche, sl_new, est_costs) -> Result<Paise, GuardError>`. Guarantee combined worst-case stop-out loss net of exit slippage and C03 statutory fees never exceeds `-initial_1r_paise`. Block `100%` of losing-position adds unless dual C07+C16 opt-in enables bounded grid (`levels <= 3`, `w_{k+1} <= w_k`, `max_loss <= 1.5R`). Require `stop_lock_confirmed == true` before releasing `AddTranche` (`PRE-C07-06`, `OrderIntent::ScaleIn`).

##### Context
Enforces `ADR-C07-01`, `ADR-C07-03`, and Phase 3 Exit Gate `G3-8`.

##### Priority
`P1`

##### Dependencies
- `tf-p3-f5-t1`, `tf-p3-f4-t3`

##### Predecessors
- `tf-p3-f5-t1`, `tf-p3-f4-t3`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: library crate).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-position pyramid`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f5`.

##### Decisions
- Freeze all `ScaleIn` adds immediately when C06 directive is `DrainOnly` or `HaltedHedge`, while keeping protective exits active.

---

#### `tf-p3-f5-t3` — Implement Scale-Out Runners Trailing Stop

- **Bead ID:** `tf-p3-f5-t3`
- **Parent:** `tf-p3-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C07](../../spec/components/C07_position_management.md) (`crates/tf-position/src/scale_out.rs`)

##### Objective
Implement the 3-stage R-multiple scale-out ladder (`33%` at `1.5R`, `33%` at `3.0R`, `34%` core runner), automatic breakeven trailing stop ratchet (`MoveCombinedStop`), and single-lot collapse guard (`0` fractional/zero-lot orders).

##### Description
Create `crates/tf-position/src/scale_out.rs` evaluating `OrderIntent::RiskReducing` `ScaleOut` and `MoveCombinedStop` commands strictly in integer lots (`qty = floor_lots(open_lots, close_bps)`). On 1-lot positions, skip partial `ScaleOut` and ratchet the stop straight to breakeven + round-trip fees once `+1.5R` is reached so zero fractional or zero-qty orders ever leave `tf-position`. Enforce monotonic stop tightening (`new_stop >= old_stop` for longs, `new_stop <= old_stop` for shorts).

##### Context
Captures trend convexity while preventing premature zero-lot OMS rejections ([C07 Section 10.1](../../spec/components/C07_position_management.md)).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f5-t2`

##### Predecessors
- `tf-p3-f5-t2`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: library crate).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-position scale_out`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f5`.

##### Decisions
- `MoveCombinedStop` emits `tf.ledger.events` tagged `SL_UPDATE` with `source = HOUSE_MONEY` for C08 attribution.

---

#### `tf-p3-f5-t4` — Implement Expiry Roll Free-Trade Converter

- **Bead ID:** `tf-p3-f5-t4`
- **Parent:** `tf-p3-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C07](../../spec/components/C07_position_management.md) (`crates/tf-position/src/options_roll.rs`)

##### Objective
Implement untested (`|Delta| <= 0.10`), tested (`|Delta| >= 0.45`), and Indian F&O expiry rolls (`T-4 14:00 IST` stock F&O, `T-1 14:00 IST` index F&O) using `SmallVec` `RollLegSpec` hedge-first baskets (`max_rolls_per_cycle = 3`), plus exact 1-paise Free-Trade spread conversion (`credit >= debit + roundtrip_costs`).

##### Description
Create `crates/tf-position/src/options_roll.rs` using `tf-black76` Greeks (`PRE-C07-02`: skip non-urgent roll if Greeks older than `5 s`) and C10 expiry dates/lot sizes/MWPL bans (`PRE-C07-03`). Assign Tier-1 close/protective legs `OrderIntent::RiskReducing` and Tier-2 new short leg `OrderIntent::Opening` for C02 `HedgeFirstBasket` execution (zero naked-short spike). Enforce no-inversion strike clamps and `roll_count <= 3`. Implement `ConvertFreeTradeSpread` firing exclusively when `credit_collected_paise >= initial_debit_paise + roundtrip_costs_paise` in checked `i128` paise.

##### Context
Avoids physical-delivery stock-F&O margin traps and ITM exercise STT shocks automatically ([C07 Section 1.4](../../spec/components/C07_position_management.md)).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f5-t3`, `tf-p2-f1-t7`, `tf-p2-f5-t7`

##### Predecessors
- `tf-p3-f5-t3`, `tf-p2-f1-t7`, `tf-p2-f5-t7`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: library crate).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-position options_roll`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f5`.

##### Decisions
- Block `AddTranche` and new-short rolls on MWPL-banned symbols; emit `REJECTED` event to C08.

---

#### `tf-p3-f5-t5` — Verify Cost-Aware Delta-Gamma Deadband Hedger

- **Bead ID:** `tf-p3-f5-t5`
- **Parent:** `tf-p3-f5`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C07](../../spec/components/C07_position_management.md) (`crates/tf-position/src/hedge.rs`, `src/lib.rs`, `tests/position_invariants.rs`)

##### Objective
Implement the cost-scaled Whalley-Wilmott Delta deadband (`RFC-C07-01`) + `2.5×` cost-benefit Delta/Gamma hedger, wire `GET /api/v1/positions/{id}/{tranches,attribution}`, and pass the `50_000`-path House-Money `proptest`, anti-martingale lockout, and partial-roll failure tests.

##### Description
Create `hedge.rs` computing `band_delta = max(min_delta_band, k_cost * (spread_bps + fee_bps) / max(iv_daily_bps, 1.0))` and firing `DeltaGammaHedge` (`OrderIntent::RiskReducing`) solely when `|net_delta| > band_delta` and expected risk reduction exceeds `2.5×` C03 round-trip cost. Expose `GET /api/v1/positions/{position_id}/tranches` and `.../attribution` in `services/api-gateway`. Write `tests/position_invariants.rs`: `50_000` randomized House-Money paths (`0` breaches of `-initial_1r_paise`), `100%` anti-martingale rejections, 1-paise Free-Trade boundary, `T-4 14:00 IST` stock-F&O roll, `DrainOnly` add freeze, and partial-roll cancel leaving zero naked short.

##### Context
Proves Phase 3 Exit Gate `G3-8` and [C07 Section 10.1–10.4](../../spec/components/C07_position_management.md).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f5-t4`, `tf-p2-f4-t7`

##### Predecessors
- `tf-p3-f5-t4`, `tf-p2-f4-t7`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-position --test position_invariants && make contracts`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f5`.

##### Decisions
- Emit every `DELTA_HEDGE` event tagged `position_action = "DELTA_HEDGE"` inside C08 `trade_actions.payload_json` for isolated hedge-drag attribution.

---

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P3_f6_f7_f8_c08_ledger_and_ui3](P3_f6_f7_f8_c08_ledger_and_ui3.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
