# TrueFill Implementation Plan — Phase 4 (`tf-p4-f10`): Closed-Loop RL, DR-OPE & Complete Tax

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p4-f10` (C08 Unified Weighted Offline RL Replay Buffer `LIVE=1.0 / PAPER=0.65 / JOURNAL_CF=0.40`, `>= 5%` skipped signals; pure-Rust `CQL` + `IQL` trainer with `-0.30 * cvar_tail_penalty_bps`; pure-Rust Contextual Bandit `LinUCB` + Thompson Sampling; **DR-OPE 95% bootstrap LCB** evaluator + **5-regime anti-catastrophic-forgetting** matrix + `ECE <= 0.04`; weekly `JournalLearningBrief` feeding C04 priors with monotonic C14 `global_n`; `RACE-24` campaign policy-pinning + `20d` Paper probation + instant rollback; 3 closed-loop RL REST endpoints; C21 multi-entity / family PAN partitioning; and C21 automated dividend + AIS/TIS JSON reconciliation + end-to-end closed-loop acceptance test).

## Module Feature Flow

```mermaid
flowchart LR
  T1["t1: Unified Weighted\nRL Replay Buffer"]
  T2["t2: Pure-Rust CQL + IQL\n(-0.30 CVaR Penalty)"]
  T3["t3: Contextual Bandit\n(LinUCB + Thompson)"]
  T4["t4: DR-OPE 95% LCB\n5-Regime & ECE<=0.04"]
  T5["t5: JournalLearningBrief\n-> C04 (global_n mono)"]
  T6["t6: RACE-24 Pinning,\n20d Paper & Rollback"]
  T7["t7: 3 Closed-Loop RL\nREST Endpoints"]
  T8["t8: C21 Multi-Entity\nFamily PAN Partition"]
  T9["t9: AIS/TIS JSON Recon\n& E2E Acceptance"]

  T1 --> T2 & T3 --> T4
  T4 --> T5 --> T7
  T4 --> T6 --> T7
  T7 --> T9
  T8 --> T9

  classDef rl fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef tax fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef e2e fill:#dbeafe,stroke:#1d4ed8,stroke-width:2px,color:#1e3a8a

  class T1,T2,T3 rl
  class T4,T5,T6,T7 gate
  class T8 tax
  class T9 e2e
```

---
### Feature `tf-p4-f10` — Build Closed-Loop Offline RL, DR-OPE, `RACE-24` & Complete C21 Tax

#### `tf-p4-f10` — Build Closed-Loop RL OPE and Tax Complete

- **Bead ID:** `tf-p4-f10`
- **Parent:** `tf-p4`
- **Type:** `feature`
- **Estimated Effort:** `~45 min` (`9` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C04, C05, C06, C08, C14, C18, C21 (`crates/tf-ml`, `crates/tf-ledger`, `crates/tf-governance`, `crates/tf-tax`, `services/ml-service`, `services/api-gateway`)

##### Objective
Close **Loop 2** (safe, anti-overfitting, pure-Rust offline RL + contextual bandit learning verified by Doubly-Robust Off-Policy Evaluation 95% bootstrap LCB, 5-regime non-regression, `ECE <= 0.04`, `RACE-24` campaign policy pinning, `20d` Paper probation, and instant rollback) and promote the final two post-v1 tax RFCs directly into v1 (`RFC-C21-01` multi-entity/family PAN partitioning and `RFC-C21-02` automated dividend + AIS/TIS JSON reconciliation).

##### Description
Consumes `m0023` tables (`rl_replay_manifests`, `rl_ope_evaluations`, `rl_feedback_directives`) alongside C08 counterfactual logs (`tf-p3-f7`), C05 pure-Rust `candle` infra (`tf-p4-f2`), C06 regime engine (`tf-p4-f3`), and C21 Indian ITR tax engine (`tf-p4-f6/f7`). Strictly enforces zero live auto-promotion without passing `DR-OPE` 95% LCB + 5-regime + `ECE <= 0.04` + `20d` Paper probation + C18 human gate. Eliminates the last remaining post-v1 deferrals in TrueFill v1.0.

##### Context
Grounded in [C08 Decision Ledger & Post-Exit RL](../../spec/components/C08_decision_ledger_post_exit_rl.md), [C05 Strategy ML](../../spec/components/C05_strategy_ml_runtime_management.md), [C18 Promotion Certs](../../spec/components/C18_lifecycle_broker_approval_gates.md), [C21 Indian ITR Tax](../../spec/components/C21_indian_itr_tax_accounting.md), [P1_f13](../phase1/P1_f13_segregated_ws_lanes_and_storage_v2.md) (`m0023`), [P2_f12](../phase2/P2_f12_execution_hardening_and_chaos_d15_d18.md) (`D18`), and [P3_f9](../phase3/P3_f9_backtest_hardening_and_compute_autotuner.md).

##### Priority
`P1` (Closes TrueFill's full Loop 1 + Loop 2 learning architecture and removes all v2+ tax deferrals).

##### Dependencies
- `tf-p1-f13` (`m0023` RL tables)
- `tf-p2-f12` (`D18` bad RL policy rejection contract)
- `tf-p3-f9` (Shared feature pipeline & 6-pillar C04 gauntlet)
- `tf-p4-f2` (C05 `candle-core`/`candle-nn` base)
- `tf-p4-f5` (C18 lifecycle & decay gates)
- `tf-p4-f7` (C21 CA pack & tax roles)

##### Predecessors
- `tf-p1-f13`, `tf-p2-f12`, `tf-p3-f9`, `tf-p4-f2`, `tf-p4-f5`, `tf-p4-f7`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-ml -p tf-ledger -p tf-tax --all-targets && make contracts`

##### Activity Log
- `2026-12-29`: Feature bead `tf-p4-f10` created with 9 atomic leaves `tf-p4-f10-t1..t9` (closed-loop RL, DR-OPE, `RACE-24`, `RFC-C21-01`, `RFC-C21-02`).

##### Decisions
- Enforced strict source weighting (`LIVE=1.0`, `PAPER=0.65`, `JOURNAL_CF=0.40`) and `>= 5%` skipped-signal inclusion in `rl_replay_manifests` to counter survivorship bias.
- Promoted `RFC-C21-01` and `RFC-C21-02` into v1 so `implementation_plan/README.md` §1.5 carries zero v2+ deferrals.

---

#### `tf-p4-f10-t1` — Implement C08 Unified Weighted Offline RL Replay Buffer

- **Bead ID:** `tf-p4-f10-t1`
- **Parent:** `tf-p4-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C08 (`crates/tf-ledger/src/rl_replay.rs`)

##### Objective
Build the C08 Unified Weighted Offline RL Replay Buffer persisting immutable Parquet datasets & manifests in `rl_replay_manifests` with fixed source weights **`LIVE = 1.0` (`10000 bps`), `PAPER = 0.65` (`6500 bps`), `JOURNAL_CF = 0.40` (`4000 bps`)** and mandatory **`>= 5%` skipped-signal** representation.

##### Description
Assemble transition tuples `(state, action, reward_net_cost_bps, cvar_tail_penalty_bps, next_state, done, source_weight_bps, propensity_bps, regime_id)` from C08 live/paper decision rows and post-exit counterfactual Parquet exports. Reject manifest creation with typed `LedgerError::InsufficientSkippedSignals` whenever `skipped_share_bps < 500`, seal Parquet via `blake3 1.8.9`, and insert immutable manifest metadata into `rl_replay_manifests`.

##### Context
Prevents offline RL from learning solely on executed winners by mandating skipped-signal negatives and honest provenance discounting.

##### Priority
`P1` (Blocks `CQL`/`IQL` and Contextual Bandit trainers).

##### Dependencies
- `tf-p1-f13-t1` (`rl_replay_manifests` table)
- `tf-p3-f7-t3` (C08 Gold RL Parquet exporter)
- `tf-p3-f7-t7` (`rl_learning_snapshots` baseline)

##### Predecessors
- `tf-p1-f13-t1`, `tf-p3-f7-t3`, `tf-p3-f7-t7`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger rl_replay::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for Unified Weighted Offline RL Replay Buffer.

##### Decisions
- Enforced `skipped_share_bps >= 500` in both Rust builder and `m0023` SQL `CHECK` constraint (defense in depth).

---

#### `tf-p4-f10-t2` — Implement Pure-Rust `CQL` + `IQL` Trainer With CVaR Tail Penalty

- **Bead ID:** `tf-p4-f10-t2`
- **Parent:** `tf-p4-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C05, C08 (`crates/tf-ml/src/offline_rl.rs`)

##### Objective
Implement pure-Rust Conservative Q-Learning (`CQL`) and Implicit Q-Learning (`IQL`) trainers via `candle-core 0.11.1` / `candle-nn 0.11.1` optimizing risk-adjusted net reward including the **`-0.30 * cvar_tail_penalty_bps`** tail-risk penalty term.

##### Description
Consume `rl_replay_manifests` sample-weighted batches (`LIVE`/`PAPER`/`JOURNAL_CF`). Implement twin Q-networks, expectile V-network (`IQL`, `tau = 0.7`), conservative out-of-distribution penalty (`CQL` alpha-regularized log-sum-exp), and exact risk-penalized reward calculation `shaped_reward_bps = net_pnl_bps - ((30 * cvar_tail_penalty_bps) / 100)` using deterministic seedable RNG. Export compact safetensors + JSON metadata compatible with `CpuSimdBackend` and Apple Metal parity (`<= 1e-4`).

##### Context
Tail-risk-penalized offline RL avoids over-optimistic OOD action extrapolation on sparse Indian F&O tail crashes.

##### Priority
`P1` (Feeds `DR-OPE` evaluation in `tf-p4-f10-t4`).

##### Dependencies
- `tf-p4-f10-t1` (`rl_replay_manifests` weighted buffer)
- `tf-p4-f2-t1` (C05 `candle` CQL baseline infra)

##### Predecessors
- `tf-p4-f10-t1`, `tf-p4-f2-t1`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-ml offline_rl::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for pure-Rust `CQL` + `IQL` trainer with `-0.30 * cvar_tail_penalty_bps`.

##### Decisions
- Kept `-0.30` CVaR penalty as an explicit versioned config invariant clamped `>= 0.30` so automated retraining cannot accidentally remove tail aversion.

---

#### `tf-p4-f10-t3` — Implement Pure-Rust Contextual Bandit (`LinUCB` + Thompson)

- **Bead ID:** `tf-p4-f10-t3`
- **Parent:** `tf-p4-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C05, C06 (`crates/tf-ml/src/contextual_bandit.rs`)

##### Objective
Implement a pure-Rust Contextual Bandit (`LinUCB` + Bayesian Linear Thompson Sampling via `faer 0.21.6`) providing regime-conditioned entry-skip / conservative sizing overlays bounded strictly within C03/C16 caps.

##### Description
Build `LinUcbArm` and `ThompsonArm` using numerically stable ridge-regularized Cholesky/Sherman-Morrison updates in `f64` (`faer 0.21.6`) over C06 regime context vectors (`<= 16` features). Enforce strict non-risk-widening clamps (`size_mult_bps IN [0, 10000]` — bandit can shrink or skip entries, never scale above 1.0× certified C18 size). Record exact action selection propensity (`propensity_bps`) for unbiased `DR-OPE` evaluation.

##### Context
Lightweight, sample-efficient online/batch adaptation for selecting which approved strategy variant best fits the active C06 market regime.

##### Priority
`P1` (Feeds `DR-OPE` evaluation in `tf-p4-f10-t4`).

##### Dependencies
- `tf-p4-f10-t1` (`rl_replay_manifests` buffer & propensities)
- `tf-p4-f3-t3` (C06 NIG affinity & regime vectors)

##### Predecessors
- `tf-p4-f10-t1`, `tf-p4-f3-t3`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-ml contextual_bandit::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for pure-Rust `LinUCB` + Thompson Sampling contextual bandit.

##### Decisions
- Clamped multiplier strictly to `[0.0, 1.0]` so bandits can veto or down-size weak regimes without ever overriding C03/C16/C18 capital ceilings.

---

#### `tf-p4-f10-t4` — Implement `DR-OPE` 95% LCB, 5-Regime Matrix & `ECE <= 0.04` Gate

- **Bead ID:** `tf-p4-f10-t4`
- **Parent:** `tf-p4-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C05, C08 (`crates/tf-ml/src/dr_ope_gate.rs`)

##### Objective
Implement **Doubly-Robust Off-Policy Evaluation (`DR-OPE`) with 95% bootstrap Lower Confidence Bound (LCB)**, a **5-regime anti-catastrophic-forgetting** regression matrix, and an **`ECE <= 0.04`** calibration gate persisting every verdict into `rl_ope_evaluations`.

##### Description
Combine behavior-policy importance weights (clipped `SNIS`/`DR` to bound variance) with the fitted reward model across `1_000` deterministic bootstrap resamples computing `dr_ope_lcb_bps`. Evaluate performance deltas across all 5 canonical Indian market regimes (`LOW_VOL_RANGE`, `HIGH_VOL_TREND_UP`, `HIGH_VOL_CRASH`, `EVENT_IV_CRUSH`, `EXPIRY_PIN_CHOP`), asserting zero severe regression beyond per-regime tolerance (`regimes_passed == 5`). Compute Expected Calibration Error (`ECE` across 10 equal-width probability bins) asserting `ece_bps <= 400` (`<= 0.04`). Fail closed (`gate_passed = false`) if ANY single check fails, writing audit evidence to `rl_ope_evaluations`.

##### Context
The mathematical safety wall preventing bad RL updates (`D18`) from ever entering `20d` Paper probation or live trading.

##### Priority
`P0` (Mandatory promotion gate for `CQL`, `IQL`, `LinUCB`, and `Thompson`).

##### Dependencies
- `tf-p1-f13-t1` (`rl_ope_evaluations` table)
- `tf-p4-f10-t2` (`CQL` + `IQL` trainer)
- `tf-p4-f10-t3` (`LinUCB` + Thompson bandit)

##### Predecessors
- `tf-p1-f13-t1`, `tf-p4-f10-t2`, `tf-p4-f10-t3`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-ml dr_ope_gate::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for `DR-OPE` 95% LCB, 5-regime anti-forgetting matrix, and `ECE <= 0.04` gate.

##### Decisions
- Required the 95% bootstrap *lower confidence bound* (not mean estimate) to exceed incumbent baseline so noisy small-sample lucky policies are always rejected.

---

#### `tf-p4-f10-t5` — Implement Weekly `JournalLearningBrief` -> C04 Priors

- **Bead ID:** `tf-p4-f10-t5`
- **Parent:** `tf-p4-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C08, C04, C14 (`crates/tf-ledger/src/learning_brief.rs`, `services/event-worker/src/dags/learning_brief.rs`)

##### Objective
Generate the weekly **`JournalLearningBrief`** persisted in `rl_feedback_directives` summarizing verified winning/losing motifs, timing drag, and regime edge to bias C04 discovery priors — while keeping C14 `global_n` strictly monotonic.

##### Description
Run a weekend C11 Lane 2 job aggregating the latest passing `rl_ope_evaluations`, `trade_timing_counterfactuals`, and `journal_period_rollups` into a structured, BLAKE3-hashed JSON `JournalLearningBrief` targeting `C04`/`C05`/`C06`/`C07`. Consume `C04` directives strictly as search-prior weights inside evolutionary mutation/selection — every generated candidate still registers normally in C14 (incrementing `global_n` monotonically) and passes the full 6-pillar anti-overfitting gauntlet (`tf-p3-f9-t2`).

##### Context
Closes **Loop 2** between live/paper trade journaling and future strategy discovery without weakening multiple-testing accounting.

##### Priority
`P1` (Feeds Loop 2 back into C04 honestly).

##### Dependencies
- `tf-p1-f13-t1` (`rl_feedback_directives` table)
- `tf-p4-f10-t4` (`DR-OPE` evaluations)
- `tf-p3-f3-t3` (C14 monotonic `global_n` claim)
- `tf-p3-f9-t2` (C04 6-pillar gauntlet)

##### Predecessors
- `tf-p1-f13-t1`, `tf-p4-f10-t4`, `tf-p3-f3-t3`, `tf-p3-f9-t2`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger learning_brief::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for weekly `JournalLearningBrief` -> C04 priors with monotonic `global_n`.

##### Decisions
- Scoped directives strictly to *search priors* (never direct live parameter edits) so human sovereignty and 6-pillar anti-overfitting remain intact.

---

#### `tf-p4-f10-t6` — Implement `RACE-24` Policy Pinning, `20d` Probation & Instant Rollback

- **Bead ID:** `tf-p4-f10-t6`
- **Parent:** `tf-p4-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C18, C05 (`crates/tf-governance/src/rl_policy_pin.rs`, `services/api-gateway/src/routes/rl_rollback.rs`)

##### Objective
Implement **`RACE-24`** campaign-scoped policy pinning (an open multi-leg trade/campaign never switches RL policy mid-flight), mandatory **`20d` Paper probation** prior to C18 live eligibility, and instant rollback via **`POST /api/v1/rl/rollback/{policy_id}`**.

##### Description
Attach `pinned_policy_id` + `pinned_policy_hash` immutably to every opened campaign/position group (`RACE-24`); policy rotations apply strictly to newly opened campaigns while existing open campaigns drain cleanly on their pinned policy. Enforce `paper_probation_trading_days >= 20` (measured strictly on C10 trading days with zero `P0` incidents) before enabling the C18 human Gate-1 promotion button. Implement `POST /api/v1/rl/rollback/{policy_id}` (`X-CSRF-Token`, TOTP optional on *downgrade* to verified safe baseline) atomically flipping new-entry routing back to the prior certified policy in `< 100 ms` with `app-audit` trail and C12 `P1` alert.

##### Context
Mitigates `RACE-24` (mid-campaign entry/exit policy mismatch) and ensures zero friction when pulling a misbehaving RL policy.

##### Priority
`P0` (Safety prerequisite for any RL-assisted live execution).

##### Dependencies
- `tf-p4-f10-t4` (`DR-OPE` gate passing rows)
- `tf-p4-f5-t2` (C18 live lifecycle gates)
- `tf-p2-f6-t4` (C18 `CertCache` atomic swap)

##### Predecessors
- `tf-p4-f10-t4`, `tf-p4-f5-t2`, `tf-p2-f6-t4`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-governance rl_policy_pin::tests:: && cargo test -p tf-api-gateway rl_rollback`

##### Activity Log
- `2026-12-29`: Leaf created for `RACE-24` campaign pinning, `20d` Paper probation, and instant rollback.

##### Decisions
- Allowed TOTP-free instant *rollback* strictly to an already-certified prior safe incumbent policy so emergency de-risking never stalls on 2FA lookup.

---

#### `tf-p4-f10-t7` — Expose 3 Closed-Loop RL REST Endpoints

- **Bead ID:** `tf-p4-f10-t7`
- **Parent:** `tf-p4-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C08, C05, C18 (`services/api-gateway/src/routes/rl_closed_loop.rs`)

##### Objective
Expose `GET /api/v1/rl/closed-loop/status`, `GET /api/v1/rl/ope-evaluations`, and `GET /api/v1/rl/feedback-directives` via `observe_router` (`ARCH-06`) and sync OpenAPI/TS SDK via `make contracts`.

##### Description
Add typed read endpoints returning:
1. `GET /api/v1/rl/closed-loop/status` (Loop 1 calibration age, active replay manifest mix `LIVE/PAPER/CF/skipped`, active pinned policy, `20d` probation counter, open campaigns still draining on prior policies).
2. `GET /api/v1/rl/ope-evaluations` (paginated `rl_ope_evaluations` rows with `DR-OPE` 95% LCB, `ECE`, 5-regime matrix deltas, gate verdict).
3. `GET /api/v1/rl/feedback-directives` (paginated `JournalLearningBrief` rows from `rl_feedback_directives` + C14 `global_n` snapshots).
Regenerate TypeScript SDK contracts cleanly with `make contracts`.

##### Context
Exposes full Loop 1 + Loop 2 transparency inside the Operator Command Center UI.

##### Priority
`P1` (Required for operator governance & `make contracts` parity).

##### Dependencies
- `tf-p4-f10-t4` (`rl_ope_evaluations`)
- `tf-p4-f10-t5` (`rl_feedback_directives`)
- `tf-p4-f10-t6` (`RACE-24` & rollback)
- `tf-p1-f8-t6` (`--dump-openapi` + `make contracts`)

##### Predecessors
- `tf-p4-f10-t4`, `tf-p4-f10-t5`, `tf-p4-f10-t6`, `tf-p1-f8-t6`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-api-gateway rl_closed_loop && make contracts`

##### Activity Log
- `2026-12-29`: Leaf created exposing 3 closed-loop RL REST endpoints.

##### Decisions
- Separated read-only telemetry endpoints from `POST /api/v1/rl/rollback/{policy_id}` (`tf-p4-f10-t6`) for clean RBAC/CSRF scoping.

---

#### `tf-p4-f10-t8` — Implement C21 Multi-Entity / Family PAN Partitioning

- **Bead ID:** `tf-p4-f10-t8`
- **Parent:** `tf-p4-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C21 (`crates/tf-tax/src/entity_partition.rs`, `services/api-gateway/src/routes/tax_entities.rs`)

##### Objective
Promote former `RFC-C21-01` into v1: add multi-entity / family PAN partitioning inside one TrueFill installation so FIFO lots, Sec 112A grandfathering, capital-loss carry-forwards, ITR schedules, and CA packs remain strictly isolated per PAN (`entity_id`).

##### Description
Store masked PAN hashes + OpenBao secret-ref keys per `entity_id` (zero raw PANs in logs or unencrypted exports, scrubbed via `SCRUB-08`). Scope FIFO lot matching, turnover audits, Sec 112A exemption (`₹1.25L` per PAN per FY), and FY snapshot locks strictly by `entity_id`, with explicit cross-PAN isolation tests proving Entity A trades can never consume Entity B lots, exemptions, or loss carry-forwards. Default single-operator installations silently operate under `entity_id = 'PRIMARY'`.

##### Context
Allows solo operator to track personal + spouse/HUF/family Indian ITR portfolios cleanly in one TrueFill host without separate DB clusters.

##### Priority
`P2` (Completes v1 removal of `RFC-C21-01` deferral).

##### Dependencies
- `tf-p4-f6-t2` (C21 FIFO engine)
- `tf-p4-f7-t2` (C21 CA pack exporter)

##### Predecessors
- `tf-p4-f6-t2`, `tf-p4-f7-t2`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-tax entity_partition::tests::`

##### Activity Log
- `2026-12-29`: Leaf created promoting former `RFC-C21-01` into v1.

##### Decisions
- Enforced `entity_id` partitioning at every FIFO and exemption boundary rather than sharing pools across family members (strictly per Indian Income Tax Act).

---

#### `tf-p4-f10-t9` — Implement AIS/TIS JSON Recon Helper & E2E Closed-Loop Test

- **Bead ID:** `tf-p4-f10-t9`
- **Parent:** `tf-p4-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C21, C08, C05, C18, C20 (`crates/tf-tax/src/ais_tis_recon.rs`, `crates/tf-ml/tests/closed_loop_e2e.rs`)

##### Objective
Promote former `RFC-C21-02` into v1 with automated dividend + Income Tax Portal AIS/TIS JSON reconciliation (`±₹1.00` variance flagging), and execute an end-to-end closed-loop acceptance test covering Replay -> `CQL`/`IQL` -> `DR-OPE` -> `JournalLearningBrief` -> `RACE-24` rollback -> `D18` live-schema verification.

##### Description
Parse uploaded ITD AIS/TIS JSON files offline (`<= 50 MiB`, strict schema check, zero outbound tax-portal calls or CAPTCHA bypasses), matching dividend entries, STCG/LTCG equity summaries, TDS deductions, and F&O turnover against C21 entity-scoped books (`entity_id`) with exact integer `Paise(i64)` diffing and human-reviewable exception rows (`±₹1.00` tolerance). In `closed_loop_e2e.rs`, drive a deterministic mini end-to-end Loop 2 pipeline confirming valid policy passes `DR-OPE` + `ECE <= 0.04` + 5-regime matrix, authors a `JournalLearningBrief` keeping C14 `global_n` monotonic, pins an open campaign under `RACE-24`, rolls back cleanly, and rejects injected corrupted policies matching `D18`.

##### Context
Removes the final post-v1 deferral (`RFC-C21-02`) and proves TrueFill's complete autonomous learning + tax architecture works seamlessly end-to-end.

##### Priority
`P1` (Exit-gate proof for `tf-p4-f10` and full v1.0 completeness).

##### Dependencies
- `tf-p4-f10-t7` (3 closed-loop RL REST endpoints)
- `tf-p4-f10-t8` (C21 multi-entity PAN partitioning)
- `tf-p4-f7-t3` (C21 FY lock & reconciliation suite)
- `tf-p2-f12-t10` (`D18` bad RL policy contract)

##### Predecessors
- `tf-p4-f10-t7`, `tf-p4-f10-t8`, `tf-p4-f7-t3`, `tf-p2-f12-t10`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-tax ais_tis_recon::tests:: && cargo test -p tf-ml --test closed_loop_e2e`

##### Activity Log
- `2026-12-29`: Leaf created promoting former `RFC-C21-02` into v1 and proving end-to-end closed-loop RL.

##### Decisions
- Kept AIS/TIS ingestion strictly offline JSON upload (zero external tax-portal scraping or CAPTCHA automation).

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Upstream Plans:** [P1_f13](../phase1/P1_f13_segregated_ws_lanes_and_storage_v2.md) | [P2_f12](../phase2/P2_f12_execution_hardening_and_chaos_d15_d18.md) | [P3_f9](../phase3/P3_f9_backtest_hardening_and_compute_autotuner.md)
