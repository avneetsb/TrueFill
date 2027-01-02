# TrueFill Implementation Plan — Phase 4 (`tf-p4-f3`, `tf-p4-f4`): C06 Regime Engine & C17 AutoFactory

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p4-f3, tf-p4-f4` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P4_F3["tf-p4-f3\n(Atomic Leaf Beads)"]
  TF_P4_F4["tf-p4-f4\n(Atomic Leaf Beads)"]
  TF_P4_F3 --> TF_P4_F4
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P4_F3 f0
  class TF_P4_F4 f1
```

---
### Feature `tf-p4-f3` — C06 Market Regime Engine & AMX Allocator

#### `tf-p4-f3` — Build C06 Regime Engine, AMX Allocator

- **Bead ID:** `tf-p4-f3`
- **Parent:** `tf-p4`
- **Type:** `feature`
- **Estimated Effort:** `25 min` (5 atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** `C06` (`crates/tf-regime`, `services/ml-service`, `crates/app-migrations`)

##### Objective
Deliver C06 `m0015` persistence (`regime_history`, `regime_affinity_matrix`, `regime_transitions`), strictly forward-only Student-t HMM filtering with `0.70/0.45` hysteresis, Adams-MacKay BOCPD (`P(r_t <= 2) >= 0.85`) shock bypass, NIG Bayesian affinity matrix with `UnderservedRegimeReport`, and the AMX/`faer` correlation-capped (`<= 0.65`) vol-targeted (`12%`) allocator with prefix-truncation proof.

##### Description
Provides `< 50 µs` causal portfolio routing inside C09 across 6 Macro and 4 Intraday regimes with zero backward smoothing or Viterbi code compiled into `crates/tf-regime`.

##### Context
Grounded in [C06_market_regime_engine.md](../../spec/components/C06_market_regime_engine.md) §2.1 (`FR-C06-01..06`), §6.1–6.6, and [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0015`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p3-f2-t5` (C15 `matmul_cov_amx` / `faer` backend), `tf-p3-f6-t6` (C08 closed trade outcomes), `tf-p1-f1-t6` (C10 calendar flags); containment parent: `tf-p4`.

##### Predecessors
- `tf-p3-f8-t4`.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 5 leaves (`tf-p4-f3-t1..t5`) match C06 §6.1–6.6 specs with zero backward/Viterbi code in `crates/tf-regime`.
- [ ] **Safety & Lint Compliance:** `ARCH-01`, `ARCH-02`, and `cargo clippy -p tf-regime --all-targets -- -D warnings` pass cleanly.
- [ ] **No Reinvention:** Reuses `ndarray 0.17`, `statrs 0.19.1`, `tf-compute` (`matmul_cov_amx` + `faer 0.21.6`), and `tf-core`.
- [ ] **Test & Contract Proof:** `m0015` `up -> down -> up`, `< 50 µs` Criterion check, BOCPD `<= 3`-bar flash-crash shock bypass, and `50_000`-bar prefix-truncation causality test pass.
- [ ] **Clean Commit Readiness:** `git diff` scoped strictly to C06 crates and migration.
- [ ] **Single Machine Verifier:** `cargo test -p tf-regime --all-targets && make check-migrations`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f3` from C06 specification.

##### Decisions
- None yet — append with `bd update tf-p4-f3 --append-notes "Decision: ..."`.

---

#### `tf-p4-f3-t1` — Add m0015 C06 regime tables migration

- **Bead ID:** `tf-p4-f3-t1`
- **Parent:** `tf-p4-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C06` (`crates/app-migrations`)

##### Objective
Extend `crates/app-migrations/src/m0015_tf_regime_and_position_mgmt.rs` with the exact 3 C06 tables (`regime_history`, `regime_affinity_matrix`, `regime_transitions`).

##### Description
Add reversible DDL enforcing `array_length(macro_probs, 1) = 6`, `array_length(intraday_probs, 1) = 4` on `regime_history`, 32-byte `ml_model_hash` on `regime_affinity_matrix`, and `horizon IN ('MACRO', 'INTRADAY')` on `regime_transitions`, alongside `BRIN (ts_ns)` index on `regime_history`.

##### Context
Exact DDL in [C06](../../spec/components/C06_market_regime_engine.md) §6.3; co-located with C07 tables from `tf-p3-f5-t5` in `m0015`.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p3-f5-t5` (C07 tables in `m0015`); containment parent: `tf-p4-f3`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 3 C06 tables and `CHECK` constraints match C06 §6.3 verbatim in `m0015_tf_regime_and_position_mgmt.rs`.
- [ ] **Safety & Lint Compliance:** `cargo clippy -p app-migrations --all-targets -- -D warnings` exits `0`.
- [ ] **No Reinvention:** Reuses `sea-orm-migration 2.0` helpers and `FACTORY_ANCHOR` registration.
- [ ] **Test & Contract Proof:** `make check-migrations` passes `up -> down -> up` and rejects invalid array lengths with `SQLSTATE 23514`.
- [ ] **Clean Commit Readiness:** `git diff` limited to `crates/app-migrations/`.
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p app-migrations --test m0015_regime_constraints`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f3-t1` from C06 §6.3.

##### Decisions
- None yet — append with `bd update tf-p4-f3-t1 --append-notes "Decision: ..."`.

---

#### `tf-p4-f3-t2` — Implement forward-only Student-t HMM filter with hysteresis

- **Bead ID:** `tf-p4-f3-t2`
- **Parent:** `tf-p4-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C06` (`crates/tf-regime`)

##### Objective
Implement the strictly forward-only Multivariate Student-t (`df = 5`) log-space HMM filter (`6` Macro + `4` Intraday states) with `0.70/0.45` hysteresis and `15 min` / `1 d` dwell timers in `crates/tf-regime`.

##### Description
Add `taxonomy.rs`, `hmm_forward.rs` (log-sum-exp normalization, C10 `EVENT_EXPIRY` prior boost `w_event = 3.0`, Mahalanobis unknown-tail guard `> 4.5σ` capping weight `<= 0.25x`, matrix stochasticity/Cholesky validation `PRE-C06-03`), and `hysteresis.rs` (`enter_prob - exit_prob >= 0.15` boot assertion `PRE-C06-05`). Omit all backward/Viterbi functions from runtime crate.

##### Context
Grounded in [C06](../../spec/components/C06_market_regime_engine.md) §2.1 (`FR-C06-01`, `FR-C06-02`, `FR-C06-04`), §4.1 (`PRE-C06-03`, `PRE-C06-05`), and §6.2.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f3-t1`, `tf-p1-f1-t6` (C10 `calendar_flags`); containment parent: `tf-p4-f3`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `taxonomy.rs`, `hmm_forward.rs`, and `hysteresis.rs` implement 6+4 state probabilities summing to `1.0 ± 1e-6`, `to_state_slots()`, `EVENT_EXPIRY` tilt, `4.5σ` tail guard, and `0.70/0.45` hysteresis.
- [ ] **Safety & Lint Compliance:** `ARCH-01` and `ARCH-02` pass; `grep -rn "viterbi\|backward_beta"` in `crates/tf-regime/src/` returns zero hits.
- [ ] **No Reinvention:** Reuses `statrs 0.19.1` and `ndarray 0.17`.
- [ ] **Test & Contract Proof:** Unit tests verify `20σ` gap does not underflow/NaN, `PRE-C06-03` rejects non-stochastic `A`, and `PRE-C06-05` rejects deadband `< 0.15`.
- [ ] **Clean Commit Readiness:** `git diff` limited to `crates/tf-regime/`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-regime --test hmm_forward_and_hysteresis`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f3-t2` from C06 `FR-C06-02`/`04`.

##### Decisions
- None yet — append with `bd update tf-p4-f3-t2 --append-notes "Decision: ..."`.

---

#### `tf-p4-f3-t3` — Implement Adams-MacKay BOCPD shock bypass

- **Bead ID:** `tf-p4-f3-t3`
- **Parent:** `tf-p4-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C06` (`crates/tf-regime`)

##### Objective
Implement the zero-alloc Adams-MacKay NIG Bayesian Online Changepoint Detection tracker (`R_max = 250`) triggering asymmetric de-risk dwell bypass when `P(r_t <= 2) >= 0.85`.

##### Description
Add `crates/tf-regime/src/bocpd.rs` computing exact Student-t predictive density, constant hazard (`lambda_hazard = 80` intraday / `30` macro), conjugate NIG `(mu_r, kappa_r, alpha_r, beta_r)` updates, and `changepoint_prob = sum_{r=0..2} P(r_t = r)`. Wire `hysteresis.rs` so `changepoint_prob >= 0.85` bypasses dwell strictly to de-risk (`DrainOnly`/`HaltedHedge`) and emits `tf.alerts.emit.p1`, never to ramp risk upward.

##### Context
Grounded in [C06](../../spec/components/C06_market_regime_engine.md) §1.3, §2.1 (`FR-C06-03`), and §7.3.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f3-t2`; containment parent: `tf-p4-f3`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `bocpd.rs` tracks fixed `R_max = 250` arena with `0` heap allocations per step and triggers asymmetric de-risking at `>= 0.85`.
- [ ] **Safety & Lint Compliance:** `ARCH-01` and `ARCH-02` pass; `cargo clippy -p tf-regime --all-targets -- -D warnings` exits `0`.
- [ ] **No Reinvention:** Reuses `statrs 0.19.1` Student-t density helpers.
- [ ] **Test & Contract Proof:** Synthetic `-3%` flash-crash / `+40%` VIX shock triggers `shock_bypass_active = true` within `<= 3` bars; positive ramp shock never bypasses dwell timer.
- [ ] **Clean Commit Readiness:** `git diff` limited to `crates/tf-regime/`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-regime --test bocpd_shock_bypass`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f3-t3` from C06 `FR-C06-03`.

##### Decisions
- None yet — append with `bd update tf-p4-f3-t3 --append-notes "Decision: ..."`.

---

#### `tf-p4-f3-t4` — Implement NIG affinity matrix with underserved report

- **Bead ID:** `tf-p4-f3-t4`
- **Parent:** `tf-p4-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C06` (`crates/tf-regime`)

##### Objective
Implement the Normal-Inverse-Gamma Bayesian `(Strategy x ML x Regime)` Affinity Matrix (`kappa_0 = 20.0`, `mu_0 = 0.0`, `z_conf = 1.28`) emitting weekly `UnderservedRegimeReport` payloads for C17 Stage 1.

##### Description
Add `crates/tf-regime/src/affinity.rs` combining capped decayed OOS trades (`n_eff = 0.5 * min(n_oos, 30) + n_live`) with live/shadow trades from C08, shrinking small-`n` cells smoothly toward `0.0`, persisting to `regime_affinity_matrix`, and generating `UnderservedRegimeReport` with `regime_freq`, `active_strategy_coverage`, `max_active_affinity_lcb`, and `diversification_weight`.

##### Context
Grounded in [C06](../../spec/components/C06_market_regime_engine.md) §2.1 (`FR-C06-05`) and §6.2 (`AffinityCell`, `UnderservedRegimeReport`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f3-t3`, `tf-p3-f6-t6`; containment parent: `tf-p4-f3`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `affinity.rs` implements exact NIG posterior update formulas, `affinity_lcb`, and `build_underserved_report()`.
- [ ] **Safety & Lint Compliance:** `ARCH-01` and `ARCH-02` pass; zero `.unwrap()`/`panic!`.
- [ ] **No Reinvention:** Reuses `statrs 0.19.1` and C08 event DTOs directly.
- [ ] **Test & Contract Proof:** Unit tests confirm `n_live == 0` shrinks toward `0.0`, `n_live = 100` dominates decayed OOS prior, and `regime_freq < 0.05` sets the `underserved = true` flag for C17.
- [ ] **Clean Commit Readiness:** `git diff` limited to `crates/tf-regime/`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-regime --test nig_affinity_matrix`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f3-t4` from C06 `FR-C06-05`.

##### Decisions
- None yet — append with `bd update tf-p4-f3-t4 --append-notes "Decision: ..."`.

---

#### `tf-p4-f3-t5` — Verify AMX faer vol-targeted allocator prefix causality

- **Bead ID:** `tf-p4-f3-t5`
- **Parent:** `tf-p4-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C06` (`crates/tf-regime`, `crates/tf-compute`)

##### Objective
Implement the AMX/`faer` correlation-capped (`<= 0.65`) volatility-targeted (`12%`) allocator and verify `0` leakage in a `50_000`-bar prefix-truncation causality test.

##### Description
Add `crates/tf-regime/src/allocator.rs` calling `ComputeBackend::matmul_cov_amx()` (`accelerate-src 0.3.2` `cblas_dsyrk` on macOS ARM64 / `faer 0.21.6` fallback on Linux CI), applying Ledoit-Wolf shrinkage (`delta_lw = 0.20`), capping correlated clusters (`Corr_ij > 0.65`, `sum w <= 0.35`), scaling uniformly by `k_vol = min(1.0, 0.12 / sigma_p)`, and forcing unapproved strategies to `Shadow` (`PRE-C06-06`). Verify `< 50 µs` online update, `< 200 µs` solve (`M <= 64`), and `0` mismatches across prefix-truncated HMM/BOCPD/allocator runs.

##### Context
Grounded in [C06](../../spec/components/C06_market_regime_engine.md) §1.3, §2.1 (`FR-C06-06`), §2.3, and §4.1 (`PRE-C06-06`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f3-t4`, `tf-p3-f2-t5`; containment parent: `tf-p4-f3`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `allocator.rs` enforces `max_portfolio_corr = 0.65`, `max_cluster_weight = 0.35`, `target_ann_vol = 0.12`, `k_vol <= 1.0`, and `PRE-C06-06`.
- [ ] **Safety & Lint Compliance:** `ARCH-01`, `ARCH-02`, and `ARCH-11` pass cleanly.
- [ ] **No Reinvention:** Calls C15 `ComputeBackend::matmul_cov_amx()` instead of writing a custom BLAS loop.
- [ ] **Test & Contract Proof:** `50_000`-bar prefix-truncation test reports `0` future-leakage mismatches; cluster cap holds for correlated pairs `> 0.65`; Criterion checks pass `< 50 µs` / `< 200 µs`.
- [ ] **Clean Commit Readiness:** `git diff` limited to `crates/tf-regime/` and its tests/benches.
- [ ] **Single Machine Verifier:** `cargo test -p tf-regime --test allocator_and_prefix_causality && cargo bench -p tf-regime -- --test`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f3-t5` from C06 `FR-C06-06` & §2.3.

##### Decisions
- None yet — append with `bd update tf-p4-f3-t5 --append-notes "Decision: ..."`.

---

---

### Feature `tf-p4-f4` — C17 Autonomous Alpha Loop (`AutoFactory`)

#### `tf-p4-f4` — Build C17 AutoFactory FSM, Isolation

- **Bead ID:** `tf-p4-f4`
- **Parent:** `tf-p4`
- **Type:** `feature`
- **Estimated Effort:** `30 min` (6 atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** `C17` (`services/research-worker`, `crates/app-migrations`, `crates/arch-tests`, `infra/`)

##### Objective
Deliver C17 `m0018` AutoFactory tables (4 tables incl. singleton `autofactory_config`), the 7-stage resumable FSM in `services/research-worker/src/autofactory/`, Stage 1 gap scorer with budget caps, `PAPER_SHADOW <= 10` slot tournament with C18 dossier compiler, verified Triple-Wall live isolation, and overnight `08:40`/`08:45 IST` preemption plus pure-noise zero-winner test.

##### Description
Connects C04, C05, C06, C07, C08, C11, C13, C14, C15, C16, and C18 into an unattended Lane 3 overnight research loop that stops strictly at opening an `OPEN` C18 Promotion Dossier and can never submit live orders or sign certificates.

##### Context
Grounded in [C17_autonomous_alpha_loop.md](../../spec/components/C17_autonomous_alpha_loop.md) §2.1–2.3, §6.1–6.5, [ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md](../../spec/pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) (`tf_autofactory_nats`), and [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0018`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f2-t5`, `tf-p4-f3-t5`, `tf-p3-f3-t6` (C14 global `N` + zombie index), `tf-p2-f6-t5` (C18 `promotion_dossiers`); containment parent: `tf-p4`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 6 leaves (`tf-p4-f4-t1..t6`) implement C17 `m0018` schema, 7-stage FSM, budget/slot rules, Triple-Wall isolation, and preemption/noise proofs.
- [ ] **Safety & Lint Compliance:** `ARCH-03` (`tf-chaos` ban), `ARCH-04` (zero live-broker/cert-signer edges), and `cargo clippy -p tf-research-worker --all-targets -- -D warnings` pass.
- [ ] **No Reinvention:** Reuses C11 `app-jobs` fenced `lease_token`, C14 registry, C15 `ComputeBackend`, and optional local `app-llm` Ollama (`$0.00`).
- [ ] **Test & Contract Proof:** `m0018` round-trip, Triple-Wall negative tests, `08:40 IST` preemption drill, and pure-noise `0`-winner test all pass.
- [ ] **Clean Commit Readiness:** `autofactory_config.autonomy_enabled` defaults strictly to `false` on fresh install.
- [ ] **Single Machine Verifier:** `cargo test -p tf-research-worker --all-targets && cargo test -p arch-tests --test arch_04_autofactory_isolation`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f4` from C17 specification.

##### Decisions
- None yet — append with `bd update tf-p4-f4 --append-notes "Decision: ..."`.

---

#### `tf-p4-f4-t1` — Add m0018 C17 AutoFactory tables migration

- **Bead ID:** `tf-p4-f4-t1`
- **Parent:** `tf-p4-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C17` (`crates/app-migrations`)

##### Objective
Extend `crates/app-migrations/src/m0018_tf_governance_and_autofactory.rs` with the exact 4 C17 tables including singleton `autofactory_config`.

##### Description
Add reversible DDL for `autofactory_config` (`singleton_id SMALLINT PRIMARY KEY DEFAULT 1 CHECK (singleton_id = 1)`, `autonomy_enabled DEFAULT false`, bounded trial/GPU/LLM/slot/shadow checks), `autofactory_campaigns`, `autofactory_funnel_events`, and `autofactory_shadow_slots` (unique `trial_id`, `shadow_priority_score` in `[0.0, 1.0]`).

##### Context
Exact DDL in [C17](../../spec/components/C17_autonomous_alpha_loop.md) §6.3; co-located with C18 tables from `tf-p2-f6-t5` in `m0018`.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p2-f6-t5` (C18 tables in `m0018`); containment parent: `tf-p4-f4`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 4 C17 tables and CHECK constraints match C17 §6.3 verbatim in `m0018_tf_governance_and_autofactory.rs`.
- [ ] **Safety & Lint Compliance:** `cargo clippy -p app-migrations --all-targets -- -D warnings` exits `0`.
- [ ] **No Reinvention:** Reuses `sea-orm-migration 2.0` helpers and `FACTORY_ANCHOR` registration.
- [ ] **Test & Contract Proof:** `make check-migrations` passes `up -> down -> up` and rejects inserting `singleton_id = 2` into `autofactory_config` with `SQLSTATE 23514`.
- [ ] **Clean Commit Readiness:** `git diff` limited to `crates/app-migrations/`.
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p app-migrations --test m0018_autofactory_singleton_config`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f4-t1` from C17 §6.3.

##### Decisions
- None yet — append with `bd update tf-p4-f4-t1 --append-notes "Decision: ..."`.

---

#### `tf-p4-f4-t2` — Implement AutoFactory 7-stage resumable FSM

- **Bead ID:** `tf-p4-f4-t2`
- **Parent:** `tf-p4-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C17` (`services/research-worker`)

##### Objective
Implement the 7-stage resumable C11 Lane 3 FSM under `services/research-worker/src/autofactory/` with typed checkpoint cursors and independent `autonomy_enabled` pause control.

##### Description
Create `mod.rs`, `config.rs`, `stage_discover.rs`, `stage_evaluate.rs`, `stage_gauntlet.rs`, `ablation.rs`, and `digest.rs` covering `STAGE_1_DIAGNOSE` through `STAGE_7_DOSSIER`, `CampaignState` transitions, `PRE-C17-01..05` startup probes (C13 SLA `>= 99.0%`, C14 trigger active, `tf_autofactory_role` self-check, C22 `ActiveUniverseSnapshot` read per `ARCH-13`, `host_probe` AC-power-only + `70%` fanless duty-cycle Lane 3 guard), 3-broker live-capital awareness (`LiveBrokerAccountState` read-only snapshot, `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05)`, `StrategyCapitalSpec` sizing), Valkey `tf:autonomy_enabled` polling at every micro-batch boundary (`<= 5 s` pause), and `AutoFactoryNightlyDigest` emission onto `tf.alerts.emit.p3`.

##### Context
Grounded in [C17](../../spec/components/C17_autonomous_alpha_loop.md) §2.1 (`FR-C17-01`, `FR-C17-04`), §4.1 (`PRE-C17-01..05`), and §6.1–6.2.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f4-t1`, `tf-p4-f2-t5`, `tf-p3-f3-t6`; containment parent: `tf-p4-f4`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 7 stages persist typed JSON checkpoint cursors into `autofactory_campaigns.checkpoint_cursor_json` and emit `autofactory_funnel_events` + `tf.alerts.emit.p3` digest.
- [ ] **Safety & Lint Compliance:** `cargo clippy -p tf-research-worker --all-targets -- -D warnings` exits `0` with `#![forbid(unsafe_code)]`.
- [ ] **No Reinvention:** Reuses `app-jobs` fenced `lease_token`, `app-llm` Ollama client, C04 gauntlet, and C05 ablation evaluators.
- [ ] **Test & Contract Proof:** Kill-and-resume test across Stages 1–7 resumes with `0` lost C14 lineage; flipping `tf:autonomy_enabled = "0"` pauses Stages 1–5 in `<= 5 s`.
- [ ] **Clean Commit Readiness:** `git diff` limited to `services/research-worker/src/autofactory/`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-research-worker --test autofactory_7stage_resume`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f4-t2` from C17 §2.1 & §6.1.

##### Decisions
- None yet — append with `bd update tf-p4-f4-t2 --append-notes "Decision: ..."`.

---

#### `tf-p4-f4-t3` — Implement Stage 1 gap scorer with budget limiter

- **Bead ID:** `tf-p4-f4-t3`
- **Parent:** `tf-p4-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C17` (`services/research-worker`)

##### Objective
Implement the Stage 1 `gap_score` objective selector (`gap_scorer.rs`) and atomic nightly trial, GPU-hour, and LLM-USD budget limiter (`budget.rs`).

##### Description
Compute `gap_score = regime_freq * (1.0 - active_strategy_coverage) * diversification_weight * capacity_fit` skipping `regime_freq < 0.05`, injecting `+0.25` decay boost for decaying C08/C18 live cells, and enforcing `max_trials_per_night = 5_000`, `max_gpu_hours = 6.0`, `max_llm_usd_per_day = 0.0` (blocking paid remote LLMs while allowing local Ollama), and `max_objectives_per_night = 3` with exact deterministic tie-breakers.

##### Context
Grounded in [C17](../../spec/components/C17_autonomous_alpha_loop.md) §2.1 (`FR-C17-01` Stage 1, `FR-C17-02`) and §2.3 config bounds.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f4-t2`, `tf-p4-f3-t5`; containment parent: `tf-p4-f4`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `gap_scorer.rs` and `budget.rs` enforce all Stage 1 factors, decay boost cap (`1.0`), and exact `[min..max]` config bounds (`422` on invalid values).
- [ ] **Safety & Lint Compliance:** `cargo clippy -p tf-research-worker --all-targets -- -D warnings` exits `0`.
- [ ] **No Reinvention:** Consumes C06 `UnderservedRegimeReport` and C14 7D coverage rows directly.
- [ ] **Test & Contract Proof:** Integration test verifies `0` overruns past `max_trials_per_night`, `max_gpu_hours`, and `max_llm_usd_per_day = 0.0`, transitioning cleanly to `BUDGET_REACHED`.
- [ ] **Clean Commit Readiness:** `git diff` limited to `services/research-worker/src/autofactory/`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-research-worker --test gap_scorer_and_budget_limiter`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f4-t3` from C17 §2.1 & §2.3.

##### Decisions
- None yet — append with `bd update tf-p4-f4-t3 --append-notes "Decision: ..."`.

---

#### `tf-p4-f4-t4` — Implement 10-slot shadow tournament with C18 dossier compiler

- **Bead ID:** `tf-p4-f4-t4`
- **Parent:** `tf-p4-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C17` (`services/research-worker`)

##### Objective
Implement the `PAPER_SHADOW <= 10` slot tournament (`shadow_slots.rs`) and Stage 7 C18 `PromotionDossierHandoff` compiler (`stage_dossier.rs`).

##### Description
Enforce `shadow_priority_score = 0.40 * norm_dsr + 0.30 * diversification_weight + 0.20 * shadow_parity_score + 0.10 * capacity_fit`, `5`-day incumbent grace period (overridden only on `shadow_dd_bps > 1.50 * backtest_max_dd_bps`), and `0.05` eviction hysteresis. Graduate candidates meeting `shadow_days >= 10`, `shadow_trades >= 30`, `slippage_drift_pct <= 25%`, `win_rate_drift_pp <= 8.0`, `dsr >= 0.95`, `pbo <= 0.10`, `max_portfolio_corr <= 0.65`, `broker_cash_headroom_pct >= 20%` into `promotion_dossiers` (`status = 'OPEN'`, 4 `blake3 1.8.9` hashes) + C12 `P1` `GOVERNANCE_PROMOTION_DOSSIER_READY`.

##### Context
Grounded in [C17](../../spec/components/C17_autonomous_alpha_loop.md) §2.1 (`FR-C17-01` Stages 6–7) and §6.2 (`ShadowSlotRankInputs`, `PromotionDossierHandoff`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f4-t3`; containment parent: `tf-p4-f4`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `shadow_slots.rs` and `stage_dossier.rs` match C17 Stage 6/7 formulas and C18 Gate 1 prerequisite fields verbatim (`status = 'OPEN'`, `auto_approve_eligible = false`).
- [ ] **Safety & Lint Compliance:** `cargo clippy -p tf-research-worker --all-targets -- -D warnings` exits `0`.
- [ ] **No Reinvention:** Reuses C18 `DossierChecksBreakdown` schema and C08 `tf:ledger:parity:{strategy_id}` cache.
- [ ] **Test & Contract Proof:** Unit/integration tests verify 11th challenger obeys `5`-day grace + `0.05` hysteresis, `> 1.50×` DD triggers `SHADOW_FAILED`, and graduated bundle inserts valid `OPEN` dossier + `GOVERNANCE_PROMOTION_DOSSIER_READY` alert.
- [ ] **Clean Commit Readiness:** `git diff` limited to `services/research-worker/`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-research-worker --test shadow_slots_and_dossier_compiler`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f4-t4` from C17 Stages 6–7.

##### Decisions
- None yet — append with `bd update tf-p4-f4-t4 --append-notes "Decision: ..."`.

---

#### `tf-p4-f4-t5` — Verify Triple-Wall live isolation controls

- **Bead ID:** `tf-p4-f4-t5`
- **Parent:** `tf-p4-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C17` (`crates/arch-tests`, `infra/nats/`, `infra/openbao/`)

##### Objective
Verify all live-isolation walls blocking C17 from live orders or cert signing: `ARCH-04`, PostgreSQL `tf_autofactory_role`, NATS `tf_autofactory_nats`, and OpenBao `autofactory.hcl`.

##### Description
Add/verify `infra/openbao/policies/autofactory.hcl` denying `secret/truefill/broker/*`, `transit/keys/truefill-cert-signer`, and `transit/sign/truefill-cert-signer`, NATS ACL rules for `tf_autofactory_nats` denying publish on `tf.oms.events.live`, `tf.oms.live.>`, `tf.governance.cert.sign`, `tf.broker.updates.>`, `tf.ledger.tax.live_fills`, Postgres `REVOKE ALL` checks for `tf_autofactory_role`, and `crates/arch-tests` `ARCH-04` compile-time dependency ban on `services/research-worker`.

##### Context
Grounded in [C17](../../spec/components/C17_autonomous_alpha_loop.md) §2.1 (`FR-C17-03`), [ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md](../../spec/pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) line 140 (`tf_autofactory_nats`), [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) §4.4 (`tf_autofactory_role`), and [C18](../../spec/components/C18_lifecycle_broker_approval_gates.md) (`autofactory.hcl`).

##### Priority
`P0`

##### Dependencies
- Hard blockers: `tf-p4-f4-t4`; containment parent: `tf-p4-f4`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `ARCH-04`, `tf_autofactory_role` grants/revokes, `tf_autofactory_nats` ACLs, and `infra/openbao/policies/autofactory.hcl` are all present and enforced.
- [ ] **Safety & Lint Compliance:** `cargo test -p arch-tests` exits `0` confirming `0` transitive dependencies from `research-worker` to live brokers, `tf-shm`, or cert signer.
- [ ] **No Reinvention:** Uses existing `crates/arch-tests`, `compose.test.yaml`, and OpenBao policy directory.
- [ ] **Test & Contract Proof:** Negative integration suite proves `permission denied` for `tf_autofactory_role` on `promotion_certificates`/`oms_orders`/`tax_trade_fills`, NATS auth error on `tf.oms.events.live`/`tf.governance.cert.sign`, and OpenBao `403` on `secret/truefill/broker/*`, `transit/keys/truefill-cert-signer`, and `transit/sign/truefill-cert-signer`.
- [ ] **Clean Commit Readiness:** Zero credentials or unredacted tokens committed in policy tests.
- [ ] **Single Machine Verifier:** `cargo test -p arch-tests && cargo test -p tf-research-worker --test triple_wall_isolation`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f4-t5` from C17 `FR-C17-03`.

##### Decisions
- None yet — append with `bd update tf-p4-f4-t5 --append-notes "Decision: ..."`.

---

#### `tf-p4-f4-t6` — Verify 08:40 IST preemption with pure-noise zero-winner test

- **Bead ID:** `tf-p4-f4-t6`
- **Parent:** `tf-p4-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C17` (`services/research-worker`)

##### Objective
Verify overnight cooperative preemption at `08:40 IST` (well before C11's `08:45 IST` hard cutoff) and verify the pure-noise random-walk fixture produces exactly `0` winners with zero threshold relaxation.

##### Description
Add simulated-clock integration test `services/research-worker/tests/preemption_and_zero_winners.rs`: (a) advance IST clock to `08:40:00 IST` mid-Stage-3 sweep and assert checkpoint persisted, GPU buffers released, and state transitioned to `PAUSED_MARKET_HOURS` in `<= 30 s` (`< 08:45 IST`); (b) run full 7-stage loop over a seeded random-walk dataset and assert `gauntlet_passed == 0`, `dossiers_opened == 0`, and `AUTOFACTORY_ZERO_WINNERS_REPORT` emitted on `tf.alerts.emit.p3`.

##### Context
Grounded in [C17](../../spec/components/C17_autonomous_alpha_loop.md) §1.3, §2.1 (`FR-C17-02`), and [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) Phase 4 Gate 3.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f4-t5`; containment parent: `tf-p4-f4`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** Cooperative `08:40 IST` soft-stop and `AUTOFACTORY_ZERO_WINNERS_REPORT` digest path verified end-to-end.
- [ ] **Safety & Lint Compliance:** `cargo clippy -p tf-research-worker --tests -- -D warnings` exits `0`.
- [ ] **No Reinvention:** Reuses C11 `tf.jobs.control.3` preemption signal and C10 IST calendar clock mock.
- [ ] **Test & Contract Proof:** Preemption completes in `<= 30 s` leaving resumable cursor; pure-noise run returns exactly `0` winners and `0` opened dossiers.
- [ ] **Clean Commit Readiness:** Test runs deterministically with zero wall-clock sleeps.
- [ ] **Single Machine Verifier:** `cargo test -p tf-research-worker --test preemption_and_zero_winners`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f4-t6` from C17 §1.3 & Phase 4 Gate 3.

##### Decisions
- None yet — append with `bd update tf-p4-f4-t6 --append-notes "Decision: ..."`.

---

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P4_f1_f2_c05_strategy_ml](P4_f1_f2_c05_strategy_ml.md) | [P4_f5_c18_decay_and_hg06](P4_f5_c18_decay_and_hg06.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
