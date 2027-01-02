# TrueFill Implementation Plan — Phase 3 (`tf-p3-f9`): Backtest Hardening & Compute Autotuner

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p3-f9` (single shared pure-Rust feature pipeline `delta <= 1e-12`; C04 6-pillar anti-overfitting gauntlet `PIT/CPCV/WFO/DSR/PBO < 0.20/1,000-resample Block-Bootstrap`; execution-stress matrix `1.5×/2×/3×` slippage + RTT + partial-fill + reject injection; Loop 1 Sim-to-Paper-to-Live Auto-Calibrator weekend DAG; C15 2-second startup CPU-vs-Metal crossover auto-tuner; and C15 multi-shard P-core scaling benchmark + C09 deterministic `bisect` verification).

## Module Feature Flow

```mermaid
flowchart LR
  T1["t1: Shared Feature Pipeline\n(delta <= 1e-12 Parity)"]
  T2["t2: 6-Pillar Gauntlet\n(PIT/CPCV/WFO/DSR/PBO/MC)"]
  T3["t3: Execution Stress\n(1.5x/2x/3x + RTT + Reject)"]
  T4["t4: Loop 1 Auto-Calibrator\n(Sim vs Paper vs Live)"]
  T5["t5: C15 2s Startup\nCPU-Metal Autotuner"]
  T6["t6: Multi-Shard P-Core &\nKernel Bisect Verify"]

  T1 --> T2 --> T3 --> T4
  T5 --> T6

  classDef feat fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef sim fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gpu fill:#f3e8ff,stroke:#7e22ce,stroke-width:2px,color:#581c87

  class T1,T2 feat
  class T3,T4 sim
  class T5,T6 gpu
```

---
### Feature `tf-p3-f9` — Harden C04 Backtesting, Loop 1 Auto-Calibrator & C15 Scaling

#### `tf-p3-f9` — Build Backtest Hardening and Compute Autotuner

- **Bead ID:** `tf-p3-f9`
- **Parent:** `tf-p3`
- **Type:** `feature`
- **Estimated Effort:** `~30 min` (`6` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C04, C09, C11, C14, C15 (`crates/tf-strategy`, `crates/tf-compute`, `crates/tf-kernel`, `crates/tf-oms`, `services/event-worker`)

##### Objective
Eliminate train/serve feature skew via a single shared pure-Rust feature pipeline (`delta <= 1e-12`), enforce the full C04 6-pillar anti-overfitting gauntlet (`PBO < 0.20`, 1,000-resample Block-Bootstrap), stress-test every survivor across `1.5×/2×/3×` execution degradation, close **Loop 1** (weekend Sim-to-Paper-to-Live fill calibration), and promote both former `RFC-C15-01` (2-second CPU-vs-Metal crossover auto-tuner) and former `RFC-C09-01` (multi-shard P-core horizontal scaling harness) into v1.

##### Description
Tightens the honesty barrier between research backtests and live Indian market execution so strategies only advance when they survive realistic latency, slippage, partial-fill, reject, and block-bootstrap Monte Carlo shocks using the exact same Rust feature code that runs live in C09.

##### Context
Grounded in [C04 Strategy Discovery](../../spec/components/C04_automated_strategy_discovery.md), [C09 Deterministic Kernel](../../spec/components/C09_unified_deterministic_kernel.md), [C14 Permutation Registry](../../spec/components/C14_permutation_search_registry.md), [C15 Apple Silicon Compute](../../spec/components/C15_apple_silicon_compute_engine.md), and [P2_f12](../phase2/P2_f12_execution_hardening_and_chaos_d15_d18.md).

##### Priority
`P1` (Required for trustworthy Phase 4 RL priors and multi-core research throughput).

##### Dependencies
- `tf-p2-f12` (Chase ladder, `MPP`, `OTR` semantics used in execution-stress tests)
- `tf-p3-f2` (C15 `ComputeBackend` & base autotuner)
- `tf-p3-f3` (C14 `global_n` monotonic counter)
- `tf-p3-f4` (C04 base discovery & gauntlet)

##### Predecessors
- `tf-p2-f12`, `tf-p3-f2`, `tf-p3-f3`, `tf-p3-f4`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-strategy -p tf-compute -p tf-kernel --all-targets`

##### Activity Log
- `2026-12-29`: Feature bead `tf-p3-f9` created with 6 atomic leaves `tf-p3-f9-t1..t6` (shared features, 6-pillar gauntlet, stress matrix, Loop 1 calibrator, `RFC-C15-01`, `RFC-C09-01`).

##### Decisions
- Consolidated former `RFC-C15-01` and `RFC-C09-01` directly into v1 with portable `CpuSimdBackend` execution on Linux CI and Metal/AMX acceleration on Apple Silicon.

---

#### `tf-p3-f9-t1` — Consolidate Single Shared Pure-Rust Feature Pipeline

- **Bead ID:** `tf-p3-f9-t1`
- **Parent:** `tf-p3-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C04, C05, C09 (`crates/tf-strategy/src/features.rs`)

##### Objective
Consolidate all batch research and online streaming feature extractors into a single pure-Rust module `crates/tf-strategy/src/features.rs` with an automated `max_abs_diff <= 1e-12` train/serve parity test.

##### Description
Expose `FeatureEngine::step_tick(&mut self, tick: &TickL5, ctx: &MarketCtx)` and `FeatureEngine::compute_batch(slice: &[TickL5], ctx: &MarketCtx)` sharing the exact same internal fixed-state update kernels (zero duplicated formulas between offline Arrow scans and live C09 dispatch). Assert zero `tokio`/`sqlx`/`SystemTime` (`ARCH-01`). Add golden parity test comparing streaming online output against vectorized batch output over `10_000` ticks verifying `max_abs_diff <= 1e-12` and zero lookahead on prefix truncation.

##### Context
Eliminates silent train/serve skew before C04 gauntlets and Phase 4 C05/RL training consume features.

##### Priority
`P0` (Foundation for `tf-p3-f9-t2` and `tf-p4-f10`).

##### Dependencies
- `tf-p3-f4-t2` (C04 7 causal feature families)

##### Predecessors
- `tf-p3-f4-t2`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-strategy features::tests::train_serve_parity_1e12`

##### Activity Log
- `2026-12-29`: Leaf created consolidating shared pure-Rust feature pipeline.

##### Decisions
- Made `compute_batch` a thin slice driver over the exact `step_tick` state transition kernel so mathematical divergence is structurally impossible.

---

#### `tf-p3-f9-t2` — Implement C04 6-Pillar Anti-Overfitting Gauntlet

- **Bead ID:** `tf-p3-f9-t2`
- **Parent:** `tf-p3-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C04, C14 (`crates/tf-strategy/src/gauntlet_6pillar.rs`)

##### Objective
Implement the complete C04 6-pillar anti-overfitting gauntlet enforcing **`PIT`** (point-in-time), **`CPCV`** (combinatorial purged CV), **`WFO`** (walk-forward), **`DSR`** (deflated Sharpe using C14 `global_n`), **`PBO < 0.20`**, and **1,000-resample Block-Bootstrap Monte Carlo**.

##### Description
Wire all 6 pillars into a single fail-closed `evaluate_six_pillars(candidate, trades, global_n, seed) -> GauntletVerdict` API using deterministic `Philox4x32-10` / `rand_chacha 0.10.1` resampling:
1. `PIT` rules/data timestamp guard (`as_of_ns <= decision_ts_ns`).
2. `CPCV` with purge + embargo removing label-overlap leakage.
3. Rolling `WFO` out-of-sample stability score.
4. `DSR` reading strictly monotonic C14 `global_n`.
5. `PBO` (CSCV logit distribution) hard-failing at `>= 0.20`.
6. `1_000`-resample circular Block-Bootstrap preserving intraday autocorrelation and rejecting negative 5th-percentile expectancy or excessive tail drawdown.

##### Context
Guarantees C04 and C08 discovery priors (`tf-p4-f10-t5`) cannot promote curve-fitted winners.

##### Priority
`P0` (Required for `tf-p3-f9-t3` and `tf-p4-f10-t5`).

##### Dependencies
- `tf-p3-f9-t1` (Shared pure-Rust features)
- `tf-p3-f4-t5` (Base C04 gauntlet)
- `tf-p3-f3-t4` (C14 monotonic `global_n` lookup)

##### Predecessors
- `tf-p3-f9-t1`, `tf-p3-f4-t5`, `tf-p3-f3-t4`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-strategy gauntlet_6pillar::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for C04 6-pillar anti-overfitting gauntlet.

##### Decisions
- Used circular Block-Bootstrap (`1_000` resamples) rather than i.i.d. trade shuffling so serial loss streaks during trending regimes stay accurately modeled.

---

#### `tf-p3-f9-t3` — Implement C04 Execution-Stress Matrix

- **Bead ID:** `tf-p3-f9-t3`
- **Parent:** `tf-p3-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C04, C02 (`crates/tf-strategy/src/exec_stress.rs`)

##### Objective
Implement C04's execution-stress matrix re-evaluating every 6-pillar survivor under **`1.5×`, `2.0×`, and `3.0×` slippage**, injected broker RTT spikes, stochastic partial fills, and deterministic reject injection.

##### Description
Run each surviving candidate through a deterministic matrix built directly on C02's L5 simulator + `MPP` collar + 3-step chase ladder (`tf-p2-f12-t4`): (a) `1.5×`, `2.0×`, `3.0×` spread/impact slippage, (b) `+50 ms`, `+200 ms`, `+1_000 ms` order RTT delay, (c) `25%–50%` partial-fill rate forcing remainder abort/chase, and (d) `5%` transient broker reject rate. Persist stress curves (`sharpe_bps`, `net_pnl_paise`, `max_dd_bps`, `fill_ratio_bps`) and hard-fail any candidate losing positive net expectancy at `2.0×` costs or exhibiting catastrophic tail failure at `3.0×`.

##### Context
Weeds out fragile microstructure scalpers whose backtest edge vanishes on real NSE/MCX queue latency and brokerage slippage.

##### Priority
`P1` (Required for Loop 1 auto-calibration).

##### Dependencies
- `tf-p3-f9-t2` (6-pillar gauntlet)
- `tf-p2-f12-t4` (3-step Partial-Fill Chase Ladder)

##### Predecessors
- `tf-p3-f9-t2`, `tf-p2-f12-t4`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-strategy exec_stress::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for C04 execution-stress matrix.

##### Decisions
- Reused C02's actual `chase_ladder` & `mpp_collar` logic inside the stress runner instead of approximating slippage with flat bps multipliers.

---

#### `tf-p3-f9-t4` — Implement Loop 1 Sim-to-Paper-to-Live Auto-Calibrator

- **Bead ID:** `tf-p3-f9-t4`
- **Parent:** `tf-p3-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C02, C11, C04 (`crates/tf-oms/src/sim_autocal.rs`, `services/event-worker/src/dags/loop1_calibrator.rs`)

##### Objective
Implement **Loop 1** — a weekend C11 Lane 2 DAG comparing simulated L5 fills against real Paper and Live fills across matched time/symbol buckets and producing bounded, human-reviewable updates to `oms_sim_calibration`.

##### Description
Aggregate trailing weekly matched fill slippage, queue-fill probability, partial-fill rate, and broker RTT distributions (in exact integer bps / ms) across `Sim`, `Paper`, and `Live`. Compute bounded step updates (`<= 15%` max parameter shift per week to avoid chasing single-day outliers) targeting `oms_sim_calibration` with full before/after provenance and KS goodness-of-fit diagnostics. Emit C12 `P2` digest summarizing drift (`Sim vs Live` median delta bps) and halt auto-apply if sample count `< 30` live fills (falling back to conservative `1.5×` floor).

##### Context
Continuously closes the sim-to-real gap so C04 backtests and C02 Paper mode reflect real Indian broker execution physics.

##### Priority
`P1` (Closes Loop 1 feedback cycle).

##### Dependencies
- `tf-p3-f9-t3` (Execution-stress matrix)
- `tf-p2-f1-t6` (C02 `oms_sim_calibration` & L5 simulator)
- `tf-p1-f2-t6` (C11 DAG scheduling)

##### Predecessors
- `tf-p3-f9-t3`, `tf-p2-f1-t6`, `tf-p1-f2-t6`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms sim_autocal::tests::`

##### Activity Log
- `2026-12-29`: Leaf created implementing Loop 1 Sim-to-Paper-to-Live Auto-Calibrator.

##### Decisions
- Clamped calibration shifts strictly to `<= 15%/week` with minimum `30` live fills so one freak event never permanently distorts L5 fill assumptions.

---

#### `tf-p3-f9-t5` — Implement C15 2-Second Startup CPU-vs-Metal Crossover Auto-Tuner

- **Bead ID:** `tf-p3-f9-t5`
- **Parent:** `tf-p3-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C15 (`crates/tf-compute/src/crossover_tuner.rs`)

##### Objective
Promote former `RFC-C15-01` into v1: refine and harden the bounded `<= 2_000 ms` startup CPU-vs-Metal crossover auto-tuner persisting per-kernel crossover sizes (`black76`, `indicators`, `bootstrap`, `infer`) in Valkey with deterministic cold-start fallback.

##### Description
Run an adaptive exponential + binary-search sweep across batch sizes `[64..32_768]` bounded strictly by a `2_000 ms` wall-clock deadline (`Instant` inside non-deterministic `tf-compute` calibration only). Account for host thermal state (`host_probe` AC/fanless flags), compare `MetalBackend` vs `CpuSimdBackend` median dispatch + unified-memory overhead, persist winning thresholds to `tf:compute:autotune:{chip_id}` (`7 d` TTL), and deterministically select pure `CpuSimdBackend` on non-Metal Linux/cloud hosts with zero errors.

##### Context
Guarantees tiny batches run faster on P-core CPU while massive option-chain / bootstrap sweeps route to Metal automatically without manual tuning.

##### Priority
`P2` (Completes v1 removal of `RFC-C15-01` deferral).

##### Dependencies
- `tf-p3-f2-t3` (Base autotuner & `host_probe` integration)
- `tf-p3-f2-t4` (5-kernel CPU-Metal parity suite)

##### Predecessors
- `tf-p3-f2-t3`, `tf-p3-f2-t4`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-compute crossover_tuner::tests::`

##### Activity Log
- `2026-12-29`: Leaf created promoting former `RFC-C15-01` into v1.

##### Decisions
- Kept calibration results purely performance-routing (never altering numerical semantics) so parity results remain identical regardless of chosen backend.

---

#### `tf-p3-f9-t6` — Implement Multi-Shard P-Core Scaling Harness & C09 `bisect` Proof

- **Bead ID:** `tf-p3-f9-t6`
- **Parent:** `tf-p3-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C15, C09 (`crates/tf-compute/benches/pcore_shard_scaling.rs`, `crates/tf-kernel/tests/deterministic_bisect.rs`)

##### Objective
Promote former `RFC-C09-01` into v1: add a multi-shard P-core horizontal scaling benchmark harness verifying linear-scaling throughput across `1..N` isolated pinned shards plus an automated C09 deterministic `bisect` verification test pinpointing injected replay drift to the exact WAL frame index.

##### Description
In `pcore_shard_scaling.rs`, spawn `1`, `2`, and `4` (capped at host P-core count) isolated shared-nothing `SpscRing128` + `CpuSimdBackend` shards with zero shared mutable state, recording throughput, p99 dispatch latency, and cache-line contention metrics in JSON. In `deterministic_bisect.rs`, inject a single `1-paise` corruption at frame `k` inside a `100_000`-frame `.tfwl` WAL fixture and prove `tf-cli kernel bisect` locates exact frame `k` in `O(log N)` (`<= 17` probes) with zero false positives.

##### Context
Enables future horizontal scaling across Apple Silicon P-cores and gives the solo operator instant binary-search diagnosis for any replay mismatch.

##### Priority
`P2` (Completes v1 removal of `RFC-C09-01` deferral).

##### Dependencies
- `tf-p3-f9-t5` (C15 crossover autotuner)
- `tf-p2-f4-t6` (C09 WAL replay & base `bisect` CLI)

##### Predecessors
- `tf-p3-f9-t5`, `tf-p2-f4-t6`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-kernel --test deterministic_bisect && cargo bench -p tf-compute --bench pcore_shard_scaling -- --test`

##### Activity Log
- `2026-12-29`: Leaf created promoting former `RFC-C09-01` into v1 alongside C09 `bisect` proof.

##### Decisions
- Kept shards strictly shared-nothing (partitioned by `underlying_key`) so scaling introduces zero cross-core mutexes or ordering nondeterminism.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Upstream Feature:** [P2_f12_execution_hardening_and_chaos_d15_d18](../phase2/P2_f12_execution_hardening_and_chaos_d15_d18.md)
- **Downstream Consumer:** [P4_f10_closed_loop_rl_ope_and_tax_complete](../phase4/P4_f10_closed_loop_rl_ope_and_tax_complete.md)
