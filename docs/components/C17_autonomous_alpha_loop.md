# C17 — Autonomous Alpha Discovery & Lifecycle Loop (`AutoFactory`)

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C17` |
| **Build Phase** | Phase 4 |
| **Primary Crates** | `services/research-worker` (`autofactory` module) |
| **Helper Modules** | `autofactory::{stages,gap_scorer,ablation,shadow_slots,budget,digest}` |
| **Service Binaries** | `tf-research-worker` (`services/research-worker`: C11 Lane 3 off-market hours); `tf-api-gateway` (`services/api-gateway`: toggle, funnel, shadow-slot & dossier status APIs) |
| **Docker Containers / macOS `launchd` Daemons** | Native macOS `launchd`: `com.truefill.research-worker` (`QOS_CLASS_UTILITY`, E-Core + Metal); Docker: `truefill-api-gateway`, `truefill-db`, `truefill-redis` (`truefill-redis-safety` for `tf:c17:autonomy_enabled` + `truefill-redis-cache` for `tf:c17:campaign:active`), `truefill-nats`; optional host-native **Splash** / **oMLX** (`http://127.0.0.1:8000/v1`, `$0.00` default, `ADR-C15-05`) or legacy `truefill-ollama` (`--profile llm`) |
| **SeaORM Migration ID(s)** | `m0018_tf_c18_governance_and_c17_autofactory.rs` (`autofactory_config`, `autofactory_campaigns`, `autofactory_funnel_events`, `autofactory_shadow_slots`) + `m0020_tf_c20_chaos_ui_and_sql_roles.rs` (`tf_autofactory_role` `REVOKE ALL` isolation on live OMS, cert & tax tables) + `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` (`rl_replay_manifests`, `rl_ope_evaluations`, `rl_feedback_directives`) |
| **Lint Policy** | `#![forbid(unsafe_code)]` (`[lints] workspace = true`: `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `await_holding_lock`, `exit`, `dbg_macro` = `"deny"`; `crates/arch-tests` **`ARCH-04`** live-broker/cert-signer ban + **`ARCH-03`** `tf-chaos` prod ban) |
| **Profitability Pillar** | **(D) Solo-Ops Automation** (Primary) + **(A) Alpha Generation** (Secondary) — per [Pillar 1](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) |
| **Scaffold Reuse** | `app-jobs` (C11 fenced `lease_token` checkpointed DAGs), `app-llm` (optional host **Splash**/**oMLX** `$0.00` default per `ADR-C15-05`, legacy `truefill-ollama` optional), `app-pools`, `app-audit`, `app-http`, `app-telemetry`, `PostgreSQL 17`, `Valkey 8`, `NATS JetStream` (`TF_GOVERNANCE_RISK`) |
| **Deep Recursive Sub-Spec** | [SUB-C08-C14-C17 — Decision Ledger Waterfall, Canonical Registry & AutoFactory Isolation](subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) \| [C02 / C05 / C17 Execution Hardening & Closed-Loop RL Sub-Spec](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) |
| **Implementation Plan** | [P4 — C05 ML, C06 Regime & C17 AutoFactory (`tf-p4-f4`)](../implementation_plan/phase4/P4_f3_f4_c06_regime_c17_autofactory.md) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Upstream Deps** | [C01 Black-76](C01_broker_gateway_market_data.md), [C02 OMS](C02_oms_l5_simulator.md), [C03 RMS](C03_indian_rms_span_charges.md), [C04 Discovery](C04_automated_strategy_discovery.md), [C05 ML](C05_strategy_ml_runtime_management.md), [C06 Regime](C06_market_regime_engine.md), [C07 Position Mgmt](C07_position_management.md), [C08 Ledger](C08_decision_ledger_post_exit_rl.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C10 Rules](C10_bitemporal_market_rules_ledger.md), [C11 Jobs](C11_resumable_job_workflow_engine.md), [C13 Lakehouse](C13_medallion_data_pipeline.md), [C14 Registry](C14_permutation_search_registry.md), [C15 Apple Silicon](C15_apple_silicon_compute_engine.md), [C16 Constraints](C16_user_constraints_policy_engine.md), [C22 Instrument Screener](C22_autonomous_instrument_screener.md), [C23 Data Analytics](C23_data_analytics_and_readiness.md) (fail-closed `BACKTESTING` / `MODEL_TRAINING` / `PAPER_TRADING` gates) |
| **Downstream Users** | [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md), [C12 Alerts](C12_notification_alerting_engine.md), [UI](UI_operator_command_center.md) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Plain-English Problem Statement
TrueFill's individual engines (`C01`–`C16`) cover market data, L5 simulation, Indian margin/charges, strategy discovery, meta-labeling ML, regime detection, position management, deduplication, and Apple Silicon GPU compute. Running all seven steps manually every evening—picking what to research, launching sweeps, checking [CPCV](../GLOSSARY.md)/[DSR](../GLOSSARY.md)/[PBO](../GLOSSARY.md), running ablation tests, rotating paper-shadow slots, and watching live strategies for edge decay—takes hours of repetitive work and invites human shortcuts.

**C17 (`AutoFactory`) is the glass-box conductor that runs the entire offline research, validation, enhancement, paper-shadow incubation, and decay-replacement loop autonomously—while remaining strictly locked out of live capital.** Overnight on Apple Silicon Efficiency Cores and Metal GPU ([C15](C15_apple_silicon_compute_engine.md)), C17 diagnoses portfolio gaps, runs deduplicated discovery via [C14](C14_permutation_search_registry.md), keeps ML/position enhancements only when they provably beat the simpler raw strategy out-of-sample, incubates survivors in zero-capital `PAPER_SHADOW`, and stops strictly at opening a ready-to-review **[C18 Promotion Dossier](C18_lifecycle_broker_approval_gates.md)** for human approval.

### 1.2 Target User Stories & Operator Outcomes
- **Overnight Glass-Box Factory (Solo Operator):** Wake up to a concise [C12](C12_notification_alerting_engine.md) P3 nightly funnel digest (*"3,840 explored, 1,290 dedup-skipped, 2,550 backtested, 2 survived DSR(N), 1 beat ablation, 1 entered PAPER_SHADOW, 0 dossiers opened"*) with clickable lineage into C14 and C08—knowing C17 automatically paused at `08:40 IST` before market open.
- **Unbreakable Live Capital Sovereignty (Risk Owner):** Have compile-time, database-role, and NATS ACL guarantees proving C17 can **never** send a live broker order or sign a C18 [Promotion Certificate](../GLOSSARY.md).
- **Independent Pause Control (Live Trader):** Toggle `autonomy_enabled = false` in one click to pause overnight research cleanly without touching live C09 positions or tripping the [C19 Kill Switch](C19_failsafe_kill_switch.md).
- **Automated Decay Replacement (Portfolio Owner):** When C08 detects rolling edge decay on a live strategy, C17 triggers a C18 `PROBATION / DRAIN_ONLY` review alert and automatically boosts that regime gap in Stage 1 so a vetted replacement starts incubating early.

### 1.3 Success Metrics
| Outcome Metric | Concrete Target | Verification Method |
|---|---|---|
| Live order / cert-signing isolation | `0` live orders or C18 signatures physically possible from C17 | `arch-tests` compile lint + DB role & NATS ACL negative tests |
| Pre-market preemption reliability | `100%` of campaigns checkpointed & GPU freed before `08:40 IST` | Simulated clock preemption drill |
| Zero-winner discipline | `0` statistical threshold relaxations on random-walk fixture (`0` winners reported) | Random-walk end-to-end acceptance test |
| Budget enforcement accuracy | `0` overruns beyond `max_trials_per_night`, `max_gpu_hours`, or `max_llm_usd_per_day` | Budget-cap integration test suite |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Under [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), alpha edges in Indian index options, equities, and MCX commodities decay as market regimes shift, yet a single operator with **`<= 15 minutes / day`** of active ops and **`<= 60 minutes / week`** of weekend governance cannot hand-run nightly backtest sweeps, ablation checks, and paper-shadow rotations. C17 acts as a `0 min/day` overnight R&D engine with absolute human sovereignty over live money:
1. **Multi-Sleeve Diversification Compounding:** Stage 1 `gap_score` explicitly penalizes correlated strategies (`diversification_weight = 1 - max_abs_corr_with_live_portfolio`) and boosts decaying live regimes (`+0.25`), continuously replenishing all `5` low-correlation Indian sleeves (`corr <= 0.65`) to keep blended portfolio Sharpe `>= 1.20` and Risk-of-Ruin `< 0.1%`.
2. **Zero-Bloat Complexity Discipline:** Stage 4 (`DSR >= 0.95` under C14 global `N`, `PBO <= 0.10`, zero-winner nights accepted cleanly) and Stage 5 Ablation (`enhanced_oos_sharpe >= raw + 0.10`, `enhanced_dd <= raw_dd`, `>= 50%` trade count) guarantee the operator spends weekend governance minutes reviewing **only** vetted, non-overfit `OPEN` [C18 Promotion Dossiers](C18_lifecycle_broker_approval_gates.md) backed by `>= 10` shadow days and `>= 30` shadow trades.
3. **`$0` Default Autonomous R&D Cost:** Local Apple Silicon E-Cores + Metal GPU ([C15](C15_apple_silicon_compute_engine.md)) paired with `$0.00` host-native **Splash** / **oMLX** (`mlx-community/Qwen3.6-35B-A3B-6bit`, `max_llm_usd_per_day = 0.0`, `ADR-C15-05`; legacy `truefill-ollama` optional) run `<= 5_000` trials / `<= 6.0` GPU hours overnight and preempt cleanly at `08:40 IST` (`5 min` before C11's `08:45 IST` hard cutoff), adding zero recurring API/cloud fees and zero interference to live P-core trading.
4. **Triple-Wall Human Gas Pedal:** Compile-time `ARCH-04`, PostgreSQL `tf_autofactory_role`, and NATS ACL denials guarantee C17 can never deploy real rupees unattended—turning autonomous overnight research into pure asymmetric upside for the solo trader.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C17-*`)

#### `FR-C17-01` — Complete State-by-State Engineering Spec of All 7 AutoFactory Stages
Every campaign executes as a resumable [C11](C11_resumable_job_workflow_engine.md) Lane 3 DAG across **7 strict sequential stages** with explicit inputs, exit gates, typed C11 checkpoint cursors, failure behavior, and handoff contracts:

1. **Stage 1 — Gap & Need Diagnosis (`STAGE_1_DIAGNOSE`):**
   - **Inputs:** C13 daily Lakehouse SLA certificate (`dataset_snapshot_hash`, coverage `>= 99.0%`), [C22](C22_autonomous_instrument_screener.md) `ActiveUniverseSnapshot` scoped strictly to the **`3` segment-locked brokers** (`Dhan = 1` F&O, `Zerodha = 2` EQ, `Fyers = 3` MCX — zero AngelOne/Upstox) and **Top-20 active intraday `MIS` candidates per broker (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX)**, **`08:45 IST` pre-market risk derivation (`allocatable_margin`, `daily_max_loss`)**, **`18`-source C10 autonomous rules updater awareness**, live broker-fetched capital snapshots (`LiveBrokerAccountState`), C06 trailing 252-day regime frequencies, C14 7-dimension Search-Space Coverage Matrix, C08 live rolling parity/decay status, C16 capital & drawdown caps.
   - **100% Intraday `MIS`, Zero CAS, Zero Manual Override & Top-20 Decreasing-Conviction Allocation:** AutoFactory strictly optimizes **100% pure intraday `MIS`** (zero `CNC`, `NRML`, swing, overnight, or BTST carry; zero CAS windows; mandatory flat `15:10 IST` EQ/F&O, `15:05 IST` expiry, `23:00 IST` MCX Non-Agri), enforces **Budget 2026 statutory costs (`0.05%` FUT STT / `0.15%` OPT STT)** and **high-conviction (`>= 75%` / `7_500 bps`) low-turnover (`OTR <= 35:1`, `20:1` target)** preference, and routes **`08:45 IST` pre-market risk → Top-20 conviction ranking per broker → strictly decreasing-conviction allocation** with **zero manual trade override**. Single-host compute auto-scales via `host_probe` (works identically on M2 Air, M4 Pro, M5 Max, or any unknown Linux/macOS cloud VM — zero multi-Mac LAN assumption).
   - **Gap-Scoring Formula:** Score every `(underlying, regime_id, timeframe_sec, strategy_family)` cell using:
     ```text
     gap_score = regime_freq * (1.0 - active_strategy_coverage) * diversification_weight * capacity_fit
     ```
     Where every factor is strictly bounded in `[0.0..1.0]`:
     - `regime_freq`: fraction of trailing `252` trading days spent in target C06 regime (cells with `regime_freq < min_regime_freq = 0.05` are skipped as rare noise).
     - `active_strategy_coverage`: `min(1.0, active_live_strategies_in_regime / target_strategies_per_regime)` (default `target_strategies_per_regime = 2`).
     - `diversification_weight`: `1.0 - max_abs_corr_with_live_portfolio` (clamped `[0.0..1.0]`; equals `1.0` when live portfolio is empty).
     - `capacity_fit`: `min(1.0, instrument_adv_l5_capacity_paise / required_c16_allocation_paise)` (clamped `[0.0..1.0]`).
     - Tie-breaker: deterministic `(unexplored_cell_ratio DESC, underlying ASC, regime_id ASC)`.
   - **Exit Gate:** C13 SLA valid AND `>= 1` cell has `gap_score >= min_gap_score` (`0.15`) AND remaining nightly budget `> 0`. Select top `max_objectives_per_night` (default `3`).
   - **C11 Checkpoint Cursor:** `{"stage":1,"dataset_snapshot_hash":"...","scored_cells":142,"selected_objectives":[...]}`.
   - **Failure / Preemption Behavior:** If C13 SLA fails, abort campaign cleanly (`ABORTED_DATA_SLA`), emit C12 P1 alert (`C13_COVERAGE_SLA_BREACH`), and never launch Stage 2 on broken data.
   - **Handoff Contract:** `CampaignObjective[]` (locked `dataset_snapshot_hash`, target regime, underlying, C16 caps, C14 dead-zone priors).

2. **Stage 2 — Targeted Discovery (`STAGE_2_DISCOVER`):**
   - **Inputs:** `CampaignObjective`, C14 `DeadZonePrior[]`, C14 `RETIRED_WITH_REASON` anti-zombie list, C04 causal feature catalog.
   - **Processing:** Generate candidate `StrategyIr` ASTs via C04 evolutionary mutation + Information Coefficient ([IC](../GLOSSARY.md)) feature pre-screen + optional `app-llm` hypothesis seeding (Ollama default `$0.00`; disabled automatically if `max_llm_usd_per_day` hit).
   - **Exit Gate:** Batch of `candidate_batch_size` (default `256`, range `[32..2_048]`) syntactically valid, dead-zone-filtered AST candidates produced OR generation budget exhausted.
   - **C11 Checkpoint Cursor:** `{"stage":2,"objective_idx":0,"generation":4,"rng_seed":918273,"candidates_emitted":512,"llm_usd_spent":0.0}`.
   - **Failure / Preemption Behavior:** If LLM times out or hits spend cap, disable LLM branch automatically and finish generation deterministically in pure Rust.
   - **Handoff Contract:** `CandidateBatch { campaign_id, objective_id, strategy_irs[], param_grids[] }`.

3. **Stage 3 — Deduplicated High-Speed Evaluation (`STAGE_3_EVALUATE`):**
   - **Inputs:** `CandidateBatch`, C14 registry, C15 `ComputeBackend`, C09 deterministic kernel, C02 L5 simulator, C03 SPAN/charges, C10 bi-temporal rules, C16 constraints.
   - **Processing:** Canonicalize every AST via C14 7-pass normalizer and execute atomic claim (`0 CPU` on duplicates/zombies). Reuse C14 NVMe memoized bars/features/signals where present. Screen coarse grids on C15 Metal GPU (`f32`) when `>=` crossover threshold; execute full exact `i64`/`f64` C09 L5 simulation with C03 statutory fees and C16 caps for all non-pruned candidates.
   - **Exit Gate:** All candidates in batch finalized in C14 OR `max_trials_per_night` / `max_gpu_hours` / `preempt_before_open_ist` hit.
   - **C11 Checkpoint Cursor:** `{"stage":3,"batch_idx":2,"cursor_candidate_idx":184,"trials_executed":1420,"dedup_skipped":610,"gpu_seconds_used":2810}`.
   - **Failure / Preemption Behavior:** At C17's `08:40 IST` soft-stop (5 minutes ahead of [C11](C11_resumable_job_workflow_engine.md)'s `08:45 IST` hard Lane 3 preemption with `30 s` grace) or upon C15 `MEMORYPRESSURE_CRITICAL` on `tf.compute.telemetry`, finish current micro-batch (`<= 32` trials), persist cursor, release Metal buffers, and transition to `PAUSED_MARKET_HOURS`.
   - **Handoff Contract:** `EvaluatedCandidates[]` with raw net OOS metrics (`sharpe, max_dd_bps, trade_count, expectancy_paise`) and C14 `trial_id`.

4. **Stage 4 — Anti-Overfitting Gauntlet (`STAGE_4_GAUNTLET`):**
   - **Inputs:** `EvaluatedCandidates[]` passing coarse profitability (`raw_oos_sharpe >= 0.80`, `trade_count >= 50`), C14 monotonic `cumulative_unique_trials_n`, C01 Black-76 shock generator.
   - **Processing:** Run C04 full statistical gauntlet in exact `i64`/`f64` CPU arithmetic: CPCV, [WFO](../GLOSSARY.md) (`WFE >= 0.50`), **DSR penalized by C14 global `N`** (`dsr_min = 0.95`), **PBO (`pbo_max = 0.10`, aligned with C04 & C18)**, `±20%` parameter plateau stability (`>= 70%` neighbor retention, aligned with C04 Stage 5), `2.0×` slippage/latency stress (`stress_2x_sharpe >= 0.80`), provenance split verification (`real_only_sharpe >= 0.80` on `LIVE_REAL`/`HIST_REAL` excluding `BACKFILL_SYNTH`/`FULL_SYNTH` with `PRE-C04-05`: `>= 30%` or `>= 60` trading days real ticks), and C01 Black-76 vol/gap shock stress (`-5%` spot / `+40%` IV within C16 max DD). Every winning `StrategyIr` MUST emit a valid `StrategyCapitalSpec` (`min_lot_margin_paise`, `min_cash_component_paise`, `recommended_drawdown_buffer_paise >= 2.5 × max_dd_1_lot`, `min_required_broker_capital_paise`, `scaling_step_margin_paise`). **All gauntlet thresholds (`DSR >= 0.95`, `PBO <= 0.10`, `WFE >= 0.50`, `real_only_sharpe >= 0.80`) are 100% identical on every single-host `host_probe` target (M2 Air, M4 Pro, M5 Max, or any unknown Linux/macOS cloud VM).**
   - **Exit Gate:** Each candidate finalized in C14 as `PASSED` or `FAILED(FailReason 1..8)` and `global_n` atomically incremented. **Zero passing candidates is a completely valid outcome—thresholds are never lowered.**
   - **C11 Checkpoint Cursor:** `{"stage":4,"eval_idx":19,"passed_trial_ids":[...],"failed_by_reason":{"FAILED_DSR_OR_PBO":14,"FRAGILE_PARAM_CLIFF":5}}`.
   - **Failure / Preemption Behavior:** Checkpoints after each candidate; resumes next night from cursor without re-running completed CPCV folds.
   - **Handoff Contract:** `GauntletSurvivor[]` (immutable `raw_trial_id`, `raw_oos_sharpe`, `raw_max_dd_bps`, `raw_trade_count`).

5. **Stage 5 — Additive Enhancement & Strict Ablation Lift Gate (`STAGE_5_ENHANCE`):**
   - **Inputs:** `GauntletSurvivor[]`, C05 meta-labeling/dynamic trailing-SL trainer, C07 house-money pyramiding/rolling engine, C06 Affinity Matrix.
   - **Processing:** Train C05 and sweep C07 configurations **only** on Stage 4 raw survivors. Score enhanced variant on untouched OOS fold (respecting C14 `max_holdout_touches`) and apply the mandatory **Stage 5 Ablation Lift Gate**:
     ```text
     KEEP enhancement ONLY IF:
       enhanced_oos_sharpe >= raw_oos_sharpe + ablation_min_sharpe_lift   (default +0.10)
       AND enhanced_max_dd_bps <= raw_max_dd_bps                          (zero DD degradation)
       AND enhanced_trade_count >= 0.50 * raw_trade_count                 (no cherry-picking)
     ```
     If the gate fails, discard the enhancement, stamp `ABLATION_REJECTED_BLOAT` in C14, and keep the simpler raw C04 survivor! Register the winning `(Strategy x ML x PosMgmt)` tuple in C06's Affinity Matrix.
   - **Exit Gate:** All Stage 4 survivors evaluated through ablation and C06 affinity registration complete.
   - **C11 Checkpoint Cursor:** `{"stage":5,"survivor_idx":2,"kept_enhanced":1,"reverted_to_raw":1}`.
   - **Failure / Preemption Behavior:** If C05 ML training errors or OOMs, safely revert survivor to raw C04 configuration and log metric `tf_c17_stage5_fallback_raw_total`.
   - **Handoff Contract:** `ShadowReadyCandidate[]` (immutable artifact hashes: `strategy_ir_hash`, optional `ml_model_hash`, `position_mgmt_hash`, `regime_spec_hash`, `dsr_score`, `pbo_score`, `diversification_weight`, `capacity_fit`).

6. **Stage 6 — Live Paper / Shadow Incubation & Eviction Scoring (`STAGE_6_SHADOW`):**
   - **Inputs:** `ShadowReadyCandidate[]`, active shadow slot table (capped at `max_shadow_slots = 10`, range `[2..50]`), C02 `PAPER_SHADOW` analyzer, C08 sliding-window parity cache (`tf:c08:parity:{strategy_id}`).
   - **Slot Eviction Scoring Formula (when `active_shadow_slots == max_shadow_slots`):**
     ```text
     shadow_priority_score = 0.40 * norm_dsr
                           + 0.30 * diversification_weight
                           + 0.20 * shadow_parity_score
                           + 0.10 * capacity_fit
     ```
     (All four terms normalized in `[0.0..1.0]`; new challengers start with `shadow_parity_score = 0.50`.)
     Incumbents younger than `shadow_evict_grace_days` (default `5` trading days) are immune from rank eviction unless they breach hard shadow DD failure (`shadow_dd_bps > 1.50 * backtest_max_dd_bps`). Otherwise evict the lowest-scoring eligible incumbent **only if** `challenger_score >= incumbent_score + shadow_evict_hysteresis` (default `0.05`), archiving the evicted incumbent as `EVICTED_LOW_RANK`.
   - **Exit Gate (Graduation to Stage 7 — Aligned with C18 Gate 1 Hard Prerequisites):** Candidate completes `shadow_days >= min_shadow_days` (default **`10`** trading days, range `[5..90]`, matching [C18](C18_lifecycle_broker_approval_gates.md) `tf.c18.min_shadow_days = 10`) AND `shadow_trades >= min_shadow_trades` (default **`30`**, range `[10..500]`) AND C08 live-vs-backtest parity passes (`slippage_drift_pct <= 25%`, `win_rate_drift_pp <= 8.0 pp`, `|shadow_sharpe - backtest_sharpe| <= 0.50`, `shadow_dd_bps <= 1.25 * backtest_max_dd_bps`) AND portfolio/broker checks pass (`max_portfolio_corr <= 0.65`, target broker `broker_cash_headroom_pct >= 20%`).
   - **C11 Checkpoint Cursor:** `{"stage":6,"active_slots":10,"graduated_ids":[...],"evicted_ids":[...]}`.
   - **Failure / Preemption Behavior:** Passive `PAPER_SHADOW` observation runs safely across market hours via C02 shadow venue using zero live capital; if shadow DD breaches `1.50×`, auto-demote to `SHADOW_FAILED` and notify C14.
   - **Handoff Contract:** `GraduatedShadowBundle` (C08 `10+` day parity report + C14 global `N` / DSR / PBO lineage + C03 margin & cash-headroom stress report).

7. **Stage 7 — Gated Promotion Dossier & Live Decay Replacement (`STAGE_7_DOSSIER`):**
   - **Inputs:** `GraduatedShadowBundle`, C08 live decay feed (`tf:c08:parity:{strategy_id}`), C18 `promotion_dossiers` intake contract, C12 alerting bus.
   - **Processing:**
     - **Promotion path:** Package an immutable **[C18 Promotion Dossier](C18_lifecycle_broker_approval_gates.md)** row in `promotion_dossiers` (`from_stage = 'PAPER_SHADOW'`, `target_stage = 'MICRO_LIVE'`, `status = 'OPEN'`, `machine_checks_passed = true`) carrying `strategy_capital_spec_json` (`StrategyCapitalSpec` flowing **`C04` → `C17` → `C18` → `C03`/`C16`**: `min_lot_margin_paise`, `min_cash_component_paise`, `recommended_drawdown_buffer_paise >= 2.5 × max_dd_1_lot`, `min_required_broker_capital_paise`, `scaling_step_margin_paise`), all 4 exact 32-byte BLAKE3 hashes in `artifact_hashes_json` (`strategy_ir_hash`, `ml_model_hash`, `position_mgmt_hash`, `kernel_version_hash`), and every C18 hard prerequisite inside `checks_breakdown_json` (`min_shadow_days = 10`, `min_shadow_trades = 30`, `slippage_drift_pct <= 25%`, `win_rate_drift_pp <= 8.0 pp`, `dsr_min = 0.95`, `pbo_max = 0.10`, `max_portfolio_corr = 0.65`, `min_broker_cash_headroom_pct = 20%`, Black-76 tail stress pass, C16 compliance). Emit a **C12 P1 `AlertEnvelope`** (`event_code = "C18_PROMOTION_DOSSIER_READY"` on `tf.alerts.emit.p1`). C17 **stops here**—only human TOTP-verified action in C18 can sign an Ed25519 Promotion Certificate (`PAPER_SHADOW -> MICRO_LIVE -> SCALED_LIVE -> FULL_LIVE`). Unreviewed dossiers expire safely (`status = 'EXPIRED'`) in `PAPER_SHADOW` after `dossier_expiry_days` (`30` days), never expiring into live trading.
     - **Decay replacement path:** Continuously watch C08 rolling parity metrics (`tf:c08:parity:{strategy_id}`: `slippage_drift_pct`, `win_rate_drift_pp`, `rolling_sharpe`) alongside C18 CUSUM decay (`S_t >= 4.00` soft `PROBATION` / `S_t >= 6.00` hard `DRAIN_ONLY`). If an approved live strategy breaches decay limits (rolling Sharpe `< 0.0` for 20 days, `slippage_drift_pct > 25%`, or realized DD `> 1.25×` backtest max DD), emit a C12 P1 `AlertEnvelope` (`event_code = "C18_AUTO_PROBATION"`) for C18 review AND inject a priority boost (`+0.25` capped at `1.0`) for that `(underlying, regime)` into the next night's Stage 1 diagnosis.
   - **Exit Gate:** Dossier persisted with cryptographic bundle hash and C12 P1 notification acknowledged; nightly C12 P3 funnel digest emitted (`C17_AUTOFACTORY_OVERNIGHT_SUMMARY` or `C17_ZERO_WINNERS_REPORT`).
   - **C11 Checkpoint Cursor:** `{"stage":7,"dossiers_opened":1,"decay_reviews_triggered":0,"digest_emitted":true}`.

#### `FR-C17-02` — Market-Hours Preemption & Hard Daily Compute/Cost Budgets
Enforce four non-negotiable operational guards across every overnight campaign:
- `max_trials_per_night = 5_000` (`[100..100_000]`)
- `max_gpu_hours = 6.0` (`[0.5..18.0]`)
- `max_llm_usd_per_day = 0.0` (`[0.0..50.0]`, host Splash/oMLX zero-cost default)
- `preempt_before_open_ist = "08:40"` (`["07:00".."08:55"]`, C17 cooperative soft-stop `5 min` ahead of [C11](C11_resumable_job_workflow_engine.md)'s `08:45 IST` hard Lane 3 preemption with `30 s` grace)

#### `FR-C17-03` — Hard Compile-Time, SQL-Role & NATS-ACL Live Isolation Assertion
Enforce **three independent defense-in-depth walls** making it physically impossible for C17 to issue live orders or sign C18 Promotion Certificates:
1. **Compile-Time Cargo & `arch-tests` Assertion:** `services/research-worker` (`autofactory`) has **zero Cargo dependency** on `tf-broker-*` live adapters or OpenBao certificate-signing modules; CI `arch-tests` fails compilation if `autofactory` references `LiveOrderRouter`, `BrokerExecutionVenue::Live`, or `OpenBaoCertSigner`.
2. **PostgreSQL Role Privilege Wall:** `tf_autofactory_role` holds `INSERT` on `promotion_dossiers` (constrained by `CHECK (status = 'OPEN')` for human review in C18 `PENDING_GATE`), **ZERO `INSERT/UPDATE` privilege** on `promotion_certificates`, and **ZERO write privilege** on live OMS tables.
3. **NATS Account ACL Wall:** The `research-worker` NATS credential (`tf_autofactory_nats`) has an explicit `DENY publish` rule on **`tf.oms.events.live`, `tf.oms.live.>`, `tf.governance.cert.sign`, `tf.broker.updates.>`, and `tf.ledger.tax.live_fills`**.

#### `FR-C17-04` — Independent `autonomy_enabled` Toggle & C12 P3 Nightly Funnel Digest
- Expose `autonomy_enabled: bool` in `autofactory_config` and Valkey `tf:c17:autonomy_enabled`, controlled independently of [C19 Kill Switch](C19_failsafe_kill_switch.md). Setting `false` pauses Stages 1–5 immediately (at the next micro-batch boundary `<= 5s`) without affecting live C09 positions or passive Stage 6 shadow tracking.
- At campaign completion, budget cap, or `08:40 IST` preemption, emit a structured **`AutoFactoryNightlyDigest`** JSON payload onto `tf.alerts.emit.p3` for C12 delivery (Telegram/PWA/Email) and UI funnel visualization.

### 2.2 Non-Functional Requirements (`NFR-C17-*`)
| Metric | Exact Target | Verification Method |
|---|---|---|
| Live capital autonomy | **Hard disabled** (compile + DB + NATS enforced; `0` live orders possible) | Negative compile/DB/NATS security suite |
| Pre-market preemption deadline | `100%` of GPU/CPU research stopped & checkpointed within `<= 30s` of `08:40 IST` | Simulated clock preemption drill |
| Crash resumability | `100%` checkpoint resume across all 7 stages with zero lost C14 lineage | Kill-and-resume chaos drill per stage |
| Pause toggle latency | `<= 5.0 seconds` from UI toggle to Stage 1–5 pause confirmation | Integration test |
| Audit completeness | `100%` of campaign objectives, budget limits, toggle changes, and dossiers logged in `app-audit` | Audit completeness check |

### 2.3 Configuration Parameters & Strict Bounds
All parameters live under `[c17]` (and persisted in `autofactory_config`) and are strictly validated on startup and update (`ConfigValidationError` on out-of-range value).

| Config Key | Type | Default | Unit | Valid Range `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `c17.autonomy_enabled` | `bool` | `false` (explicit opt-in) | flag | `[false, true]` | Ships safely `false` on fresh install; toggling `false` pauses Stages 1–5 cleanly without touching live C09 |
| `c17.max_trials_per_night` | `u32` | `5_000` | trials | `[100..100_000]` | Stop queueing new Stage 3 trials once `trials_executed >= cap`; finish current micro-batch (`<= 32`) then emit digest |
| `c17.max_gpu_hours` | `f32` | `6.0` | hours | `[0.5..18.0]` | Stop Metal dispatch once `gpu_seconds_used >= max_gpu_hours * 3600`; transition to `BUDGET_REACHED` |
| `c17.max_llm_usd_per_day` | `f64` | `0.0` | USD | `[0.0..50.0]` | At `0.0` remote paid LLMs are hard-blocked (host Splash/oMLX and legacy Ollama `$0.00` allowed); hitting cap disables LLM branch and continues in pure Rust |
| `c17.preempt_before_open_ist` | `String` | `"08:40"` | `HH:MM` IST | `["07:00".."08:55"]` | Cooperative soft-stop strictly `< C11 hard preemption (08:45 IST, 30 s grace)`; at wall-clock `>= value`, checkpoint & release Unified Memory |
| `c17.max_objectives_per_night` | `u8` | `3` | objectives | `[1..10]` | Top-K Stage 1 cells selected per night by `gap_score` |
| `c17.min_regime_freq` | `f32` | `0.05` | fraction | `[0.01..0.50]` | Regimes occurring `< 5%` of trailing 252 trading days excluded from Stage 1 |
| `c17.ablation_min_sharpe_lift` | `f32` | `0.10` | Sharpe delta | `[0.05..0.50]` | Inclusive lower bound (`enhanced >= raw + lift` AND `enhanced_dd <= raw_dd`); strictly below reverts to raw C04 |
| `c17.max_shadow_slots` | `u16` | `10` | slots | `[2..50]` | When full, trigger eviction scoring formula against eligible incumbents |
| `c17.min_shadow_days` | `u16` | `10` | trading days | `[5..90]` | Inclusive minimum matching [C18](C18_lifecycle_broker_approval_gates.md) `tf.c18.min_shadow_days = 10` before Stage 7 dossier handoff |
| `c17.min_shadow_trades` | `u16` | `30` | trades | `[10..500]` | Inclusive minimum closed shadow trades matching [C18](C18_lifecycle_broker_approval_gates.md) `tf.c18.min_shadow_trades = 30` |
| `c17.shadow_evict_grace_days` | `u16` | `5` | trading days | `[0..30]` | Incumbent `< grace_days` protected from rank eviction unless hard shadow DD (`> 1.5×`) breached |
| `c17.shadow_evict_hysteresis` | `f32` | `0.05` | score delta | `[0.01..0.25]` | Challenger must beat weakest eligible incumbent by `>= hysteresis` to avoid slot thrashing |
| `c17.dossier_expiry_days` | `u16` | `30` | calendar days | `[7..90]` | Unreviewed C18 dossier expires safely back to `ARCHIVED_UNREVIEWED` (NEVER auto-promotes) |

---

## 3. Out of Scope

- **Promoting Strategies to Live Capital or Signing Certificates:** Strictly forbidden in C17; owned exclusively by [C18 Lifecycle & Broker Approval Gates](C18_lifecycle_broker_approval_gates.md).
- **Executing Live Broker Orders or Managing Live Risk/Kill Switches:** Owned by [C09 Kernel](C09_unified_deterministic_kernel.md), [C02 OMS](C02_oms_l5_simulator.md), [C03 RMS](C03_indian_rms_span_charges.md), and [C19 Kill Switch](C19_failsafe_kill_switch.md).
- **Implementing Raw Discovery, ML, Regime, or Position Math:** Delegated to [C04](C04_automated_strategy_discovery.md), [C05](C05_strategy_ml_runtime_management.md), [C06](C06_market_regime_engine.md), and [C07](C07_position_management.md).
- **Storing Experiment Deduplication History:** Delegated to [C14 Permutation Registry](C14_permutation_search_registry.md).

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Precondition | Exact Runtime / Startup Verification Check | Failure Action |
|---|---|---|---|
| `PRE-C17-01` | C13 Lakehouse daily data passes coverage and quality SLAs before Stage 1 launches. | Stage 1 fetches signed C13 SLA certificate (`coverage_pct >= 99.0%`, zero schema errors, valid `dataset_snapshot_hash`) and verifies fail-closed [C23 Data Analytics](C23_data_analytics_and_readiness.md) gates (`BACKTESTING == PASS` before Stages 2–4, `MODEL_TRAINING == PASS` before Stage 5, `PAPER_TRADING == PASS` before Stage 6). | Abort campaign (`ABORTED_DATA_SLA`), emit C12 P1 alert (`C13_COVERAGE_SLA_BREACH`), wait for next clean ingestion. |
| `PRE-C17-02` | C14 monotonic global `N` and `RETIRED_WITH_REASON` anti-zombie index are online. | Pre-flight health probe queries `registry_global_counters` and verifies `trg_prevent_counter_decrement` active. | Refuse to launch Stage 2/3 without C14 (prevents uncounted p-hacking). |
| `PRE-C17-03` | C17 process runs under restricted `tf_autofactory_role` DB credential and restricted NATS ACL. | Startup self-check attempts a dry-run privilege probe (`has_table_privilege('promotion_certificates', 'INSERT') == false`). | Hard fail startup (`PrivilegeIsolationViolation`) if over-privileged credentials are misconfigured! |
| `PRE-C17-04` | C10 exchange calendar accurately defines next NSE/BSE/MCX trading open for `08:40 IST` preemption. | Stage 1 resolves next trading day open timestamp from C10 before scheduling Lane 3 work. | Default conservatively to daily `08:40 IST` hard stop if calendar unavailable + emit C12 P1 alert (`C10_CALENDAR_COVERAGE_LOW`). |
| `PRE-C17-05` | C15 hardware backend passed startup parity self-test. | Check `tf:c15:pressure:research-worker != CRITICAL` and C15 parity status before starting Stage 3 sweeps. | If Metal unavailable, proceed safely on `CpuSimdBackend` (respecting time/trial budgets). |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All v1 functional and non-functional requirements (`FR-C17-01` through `FR-C17-04`, `NFR-C17-*`) are **100% specified in v1**: all 7 stages with exact inputs, exit gates, C11 checkpoint cursors, failure behavior, and handoffs; exact Stage 1 Gap-Scoring Formula; exact Stage 5 Ablation Lift Gate; exact Stage 6 Shadow Slot eviction scoring; **Three-Loop Autonomous Improvement Architecture (`ADR-C17-04`)** including **`RACE-24`** mid-campaign policy swap reproducibility; exact daily budget schema; triple-layer live isolation assertions; independent `autonomy_enabled` toggle; and exact C12 P3 nightly funnel digest schema.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Unattended Micro-Live Auto-Allocation:** Permanently disabled by design (`promotion_dossiers.auto_approve_eligible = false CHECK (auto_approve_eligible = false)` in SQL). Solo-operator real-capital safety demands 100% human TOTP sign-off via C18.
- **Per-Objective Weighting Column (Included in v1 DDL):** `autofactory_campaigns.objective_weights_json JSONB` ships directly in v1 `m0018` DDL supporting equal-weighted top-K (`max_objectives_per_night = 3`) and Loop 3 `rl_feedback_directives` priority boosts (`+0.25` decay boost).

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates & Module Layout
```text
services/research-worker/src/autofactory/
├── mod.rs                # Top-level 7-stage C11 DAG driver + startup privilege self-check
├── config.rs             # C17Config + strict [min..max] validator + IST preemption clock
├── gap_scorer.rs         # Stage 1: gap_score = regime_freq*(1-cov)*div*cap
├── stage_discover.rs     # Stage 2: C04 AST + IC + budget-guarded optional app-llm
├── stage_evaluate.rs     # Stage 3: C14 claim/memo + C02/C09/C15 batched eval
├── stage_gauntlet.rs     # Stage 4: C04 CPCV/WFO/DSR(N)/PBO/plateau/shock gauntlet
├── ablation.rs           # Stage 5: C05/C07 enhancement + strict lift gate (>= +0.10 Sharpe, <= DD)
├── shadow_slots.rs       # Stage 6: PAPER_SHADOW pool, eviction scoring & graduation check
├── stage_dossier.rs      # Stage 7: C18 Promotion Dossier packager + C08 live decay watcher
├── budget.rs             # Atomic nightly trial / GPU-hour / LLM-USD / 08:40 IST guard
└── digest.rs             # C12 P3 AutoFactoryNightlyDigest builder & NATS emitter
```
> **Compile-Time Safety Invariant (`crates/arch-tests` `ARCH-03` & `ARCH-04`):** `services/research-worker/Cargo.toml` MUST NEVER depend on `crates/tf-brokers` (the 3 segment-locked live broker adapters `broker-{dhan,zerodha,fyers}` — `Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX; zero AngelOne/Upstox), `crates/tf-shm` writer APIs, `crates/tf-governance` OpenBao Ed25519 cert-signing clients, or test-only `crates/tf-chaos`.

### 6.2 Exact Rust Structs, Enums & Traits
```rust
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum AutoFactoryStage {
    Diagnose = 1, Discover = 2, Evaluate = 3, Gauntlet = 4, Enhance = 5, Shadow = 6, Dossier = 7,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum CampaignState {
    Idle = 0, Diagnosing = 1, RunningCampaign = 2, PausedMarketHours = 3,
    PausedOperator = 4, BudgetReached = 5, AbortedDataSla = 6, Completed = 7,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Stage1GapScore {
    pub underlying: String, pub regime_id: u16, pub timeframe_sec: u32, pub strategy_family: String,
    pub regime_freq: f32, pub active_strategy_coverage: f32,
    pub diversification_weight: f32, pub capacity_fit: f32, pub gap_score: f32,
}

impl Stage1GapScore {
    pub fn compute(regime_freq: f32, coverage: f32, div_weight: f32, capacity_fit: f32) -> f32 {
        regime_freq.clamp(0.0, 1.0) * (1.0 - coverage.clamp(0.0, 1.0))
            * div_weight.clamp(0.0, 1.0) * capacity_fit.clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AblationComparison {
    pub raw_oos_sharpe: f32, pub raw_max_dd_bps: i32, pub raw_trade_count: u32,
    pub enhanced_oos_sharpe: f32, pub enhanced_max_dd_bps: i32, pub enhanced_trade_count: u32,
}

impl AblationComparison {
    pub fn keep_enhancement(&self, min_sharpe_lift: f32) -> bool {
        self.enhanced_oos_sharpe >= self.raw_oos_sharpe + min_sharpe_lift
            && self.enhanced_max_dd_bps <= self.raw_max_dd_bps
            && (self.enhanced_trade_count as f32) >= 0.50 * (self.raw_trade_count as f32)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ShadowSlotRankInputs {
    pub norm_dsr: f32, pub diversification_weight: f32, pub shadow_parity_score: f32, pub capacity_fit: f32,
}

impl ShadowSlotRankInputs {
    pub fn priority_score(&self) -> f32 {
        0.40 * self.norm_dsr.clamp(0.0, 1.0) + 0.30 * self.diversification_weight.clamp(0.0, 1.0)
            + 0.20 * self.shadow_parity_score.clamp(0.0, 1.0) + 0.10 * self.capacity_fit.clamp(0.0, 1.0)
    }
}

/// Exact Stage 7 handoff payload written to C18 `promotion_dossiers` (`status = 'OPEN'`).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DossierChecksBreakdown {
    pub shadow_days: u16,                    // Required >= 10 (C18 min_shadow_days)
    pub shadow_trades: u32,                  // Required >= 30 (C18 min_shadow_trades)
    pub slippage_drift_pct: f64,             // Required <= 25.0 (C18 slippage_drift_max_pct)
    pub win_rate_drift_pp: f64,              // Required <= 8.0 (C18 win_rate_drift_max_pp)
    pub dsr: f64,                            // Required >= 0.95 (C18 dsr_min, C14 global N)
    pub pbo: f64,                            // Required <= 0.10 (C18 pbo_max)
    pub max_portfolio_corr: f64,             // Required <= 0.65 (C18 max_portfolio_corr)
    pub broker_cash_headroom_pct: f64,       // Required >= 20.0 (C18 min_broker_cash_headroom_pct)
    pub black76_tail_stress_passed: bool,
    pub c16_policy_compliant: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PromotionDossierHandoff {
    pub dossier_id: Uuid,
    pub strategy_id: Uuid,
    pub broker_account_id: String,
    pub from_stage: String,                  // Strictly "PAPER_SHADOW"
    pub target_stage: String,                // Strictly "MICRO_LIVE"
    pub status: String,                      // Strictly "OPEN" (pending human TOTP in C18)
    pub machine_checks_passed: bool,
    pub checks_breakdown: DossierChecksBreakdown,
    pub capital_spec: StrategyCapitalSpec,   // Propagated C04 -> C17 -> C18 -> C03/C16 (strategy_capital_spec_json)
    pub strategy_ir_hash: [u8; 32],
    pub ml_model_hash: [u8; 32],             // [0u8; 32] if pure rule-based
    pub position_mgmt_hash: [u8; 32],
    pub kernel_version_hash: [u8; 32],
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AutoFactoryNightlyDigest {
    pub campaign_id: Uuid, pub date_ist: String, pub final_state: CampaignState,
    pub objectives_targeted: Vec<String>,
    pub explored: u32, pub dedup_skipped: u32, pub zombie_blocked: u32, pub backtested: u32,
    pub gauntlet_passed: u32, pub ablation_kept: u32, pub ablation_reverted_raw: u32,
    pub shadow_active_slots: u16, pub dossiers_opened: u16, pub live_decay_flagged: u16,
    pub trials_budget_used: u32, pub trials_budget_cap: u32,
    pub gpu_hours_used: f32, pub gpu_hours_cap: f32,
    pub llm_usd_spent: f64, pub llm_usd_cap: f64,
    pub preempted_at_ist: Option<String>,
    pub top_rejection_reasons: Vec<(String, u32)>, pub dossier_urls: Vec<String>,
}
```

### 6.3 Exact PostgreSQL 17 DDL, Valkey & NATS Contracts

#### PostgreSQL 17 DDL (with Least-Privilege Isolation)
```sql
CREATE TABLE autofactory_config (
    singleton_id            SMALLINT PRIMARY KEY DEFAULT 1 CHECK (singleton_id = 1),
    autonomy_enabled        BOOLEAN NOT NULL DEFAULT false,
    max_trials_per_night    INTEGER NOT NULL DEFAULT 5000 CHECK (max_trials_per_night BETWEEN 100 AND 100000),
    max_gpu_hours           REAL NOT NULL DEFAULT 6.0 CHECK (max_gpu_hours BETWEEN 0.5 AND 18.0),
    max_llm_usd_per_day     DOUBLE PRECISION NOT NULL DEFAULT 0.0 CHECK (max_llm_usd_per_day BETWEEN 0.0 AND 50.0),
    preempt_before_open_ist TEXT NOT NULL DEFAULT '08:40',
    max_shadow_slots        SMALLINT NOT NULL DEFAULT 10 CHECK (max_shadow_slots BETWEEN 2 AND 50),
    min_shadow_days         SMALLINT NOT NULL DEFAULT 10 CHECK (min_shadow_days BETWEEN 5 AND 90),
    min_shadow_trades       SMALLINT NOT NULL DEFAULT 30 CHECK (min_shadow_trades BETWEEN 10 AND 500),
    ablation_min_sharpe_lift REAL NOT NULL DEFAULT 0.10 CHECK (ablation_min_sharpe_lift BETWEEN 0.05 AND 0.50),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by              TEXT NOT NULL
);

CREATE TABLE autofactory_campaigns (
    campaign_id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    date_ist                DATE NOT NULL,
    state                   TEXT NOT NULL CHECK (state IN (
                                'IDLE','DIAGNOSING','RUNNING_CAMPAIGN','PAUSED_MARKET_HOURS',
                                'PAUSED_OPERATOR','BUDGET_REACHED','ABORTED_DATA_SLA','COMPLETED'
                            )),
    current_stage           SMALLINT NOT NULL CHECK (current_stage BETWEEN 1 AND 7),
    dataset_snapshot_hash   BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    objectives_json         JSONB NOT NULL,
    objective_weights_json  JSONB NOT NULL DEFAULT '{}',
    budget_json             JSONB NOT NULL,
    spent_json              JSONB NOT NULL DEFAULT '{}',
    checkpoint_cursor_json  JSONB NOT NULL DEFAULT '{}',
    started_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    ended_at                TIMESTAMPTZ
);

CREATE TABLE autofactory_funnel_events (
    event_id                BIGSERIAL PRIMARY KEY,
    campaign_id             UUID NOT NULL REFERENCES autofactory_campaigns(campaign_id),
    recorded_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    stage                   SMALLINT NOT NULL CHECK (stage BETWEEN 1 AND 7),
    event_kind              TEXT NOT NULL,
    trial_id                UUID,
    dossier_id              UUID,
    delta_count             INTEGER NOT NULL DEFAULT 1,
    detail_json             JSONB NOT NULL DEFAULT '{}'
);

CREATE TABLE autofactory_shadow_slots (
    slot_id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trial_id                UUID NOT NULL UNIQUE,
    strategy_id             TEXT NOT NULL,
    strategy_ir_hash        BYTEA NOT NULL CHECK (octet_length(strategy_ir_hash) = 32),
    ml_model_hash           BYTEA,
    position_mgmt_hash      BYTEA NOT NULL CHECK (octet_length(position_mgmt_hash) = 32),
    status                  TEXT NOT NULL CHECK (status IN ('ACTIVE','GRADUATED','EVICTED_LOW_RANK','SHADOW_FAILED')),
    entered_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    age_trading_days        INTEGER NOT NULL DEFAULT 0 CHECK (age_trading_days >= 0),
    shadow_trades           INTEGER NOT NULL DEFAULT 0 CHECK (shadow_trades >= 0),
    shadow_priority_score   REAL NOT NULL CHECK (shadow_priority_score BETWEEN 0.0 AND 1.0),
    backtest_max_dd_bps     INTEGER NOT NULL,
    shadow_max_dd_bps       INTEGER NOT NULL DEFAULT 0,
    exited_at               TIMESTAMPTZ
);

-- Hard role isolation: tf_autofactory_role can open dossiers (status='OPEN') but NEVER write certificates or live OMS tables
REVOKE ALL ON promotion_certificates FROM tf_autofactory_role;
GRANT SELECT, INSERT ON promotion_dossiers TO tf_autofactory_role;
```

#### Valkey 8 & NATS JetStream Contracts
- **Valkey 8 Keyspace:**
  - `tf:c17:autonomy_enabled` -> `"1" | "0"` (checked at every Stage 1–5 micro-batch boundary; strictly independent of C19 kill keys).
  - `tf:c17:campaign:active` -> Hash `{campaign_id, state, current_stage, trials_used, gpu_sec_used, llm_usd_spent}` for live UI cockpit streaming.
  - Read-only watches: `tf:c19:kill:global:all` and `tf:c19:epoch` ([C19](C19_failsafe_kill_switch.md) fail-closed kill state), `tf:c08:parity:{strategy_id}` ([C08](C08_decision_ledger_post_exit_rl.md) parity/decay metrics), and `tf:c15:pressure:research-worker` ([C15](C15_apple_silicon_compute_engine.md) Unified Memory pressure).
- **NATS JetStream Subjects:**
  - `tf.autofactory.events` — Funnel stage transitions, shadow slot graduations/evictions, preemption events.
  - Consumes `tf.kill.latch` ([C19](C19_failsafe_kill_switch.md)), `tf.compute.telemetry` ([C15](C15_apple_silicon_compute_engine.md)), and `tf.jobs.control.3` ([C11](C11_resumable_job_workflow_engine.md) Lane 3 preemption).
  - `tf.alerts.emit.p1` — Redacted [C12](C12_notification_alerting_engine.md) `AlertEnvelope` (`source_component = "C17"`, `severity = P1Actionable`): `C18_PROMOTION_DOSSIER_READY` (linking `dossier_id` and `/governance/dossiers/{id}`), `C18_AUTO_PROBATION` (live decay review), and `C13_COVERAGE_SLA_BREACH` (Stage 1 SLA abort).
  - `tf.alerts.emit.p3` — Redacted [C12](C12_notification_alerting_engine.md) `AlertEnvelope` (`source_component = "C17"`, `severity = P3ResearchDigest`): `C17_AUTOFACTORY_OVERNIGHT_SUMMARY` (normal/winners campaign) or `C17_ZERO_WINNERS_REPORT` (`gauntlet_passed == 0`), wrapping `AutoFactoryNightlyDigest`.
  - **Explicit NATS ACL Deny:** `research-worker` token (`tf_autofactory_nats`) explicitly denied publish on **`tf.oms.events.live`, `tf.oms.live.>`, `tf.governance.cert.sign`, `tf.broker.updates.>`, and `tf.ledger.tax.live_fills`**.

### 6.4 Exact Internal & OpenAPI 3.1 Interfaces
| Endpoint | Method | Request / Parameters | Response Payload | Auth / SLO |
|---|---|---|---|---|
| `/api/v1/autofactory/status` | `GET` | — | `autonomy_enabled`, active campaign stage/progress, budget burn bars, active `PAPER_SHADOW` slots (`<= 10`) | Operator JWT; `< 20 ms` |
| `/api/v1/autofactory/toggle` | `POST` | `{autonomy_enabled: bool, reason: string}` | Updated config (audited in `app-audit`; independent of C19 Kill Switch) | Operator JWT + CSRF; `< 30 ms` |
| `/api/v1/autofactory/config` | `PATCH` | Any subset of `[c17]` bounded budget/slot parameters | Validated updated `autofactory_config` (out-of-range returns HTTP `422`) | Operator JWT + CSRF |
| `/api/v1/autofactory/campaigns/{campaign_id}/funnel` | `GET` | — | Full 7-stage funnel counts, Stage 1 gap scores, C14 rejection breakdown, C18 dossier links | Operator JWT; `< 40 ms` |
| `/api/v1/autofactory/shadow-slots` | `GET` | `status=ACTIVE\|GRADUATED\|EVICTED_LOW_RANK` | Ranked shadow slots with `shadow_priority_score`, days, trades, and C08 parity status | Operator JWT; `< 30 ms` |

### 6.5 Cross-Cluster Integration & Handshake Matrix
| Peer Component | Direction | Exact Handshake Contract (Struct / NATS / Valkey / SQL / Parquet) | Invariants & Failure-Propagation Behavior |
|---|---|---|---|
| [C11 Jobs](C11_resumable_job_workflow_engine.md) | Orchestrator | Runs as Lane 3 `ResumableJob` (`CheckpointCursor::C17AutoFactory`) listening on `tf.jobs.control.3`; C17 soft-stops at `08:40 IST`, backed by C11 hard preemption at `08:45 IST` (`30 s` grace -> `SIGTERM` -> `+10 s` `SIGKILL`) | Crash at any stage resumes from exact JSON cursor (`0` lost C14 lineage); NVMe free `< 15%` triggers automatic Lane 3 pause. |
| [C14 Registry](C14_permutation_search_registry.md) | Bidirectional | Reads 7D Coverage Matrix SQL (Stage 1), `DeadZonePrior[]` (Stage 2), Valkey `tf:c14:fp:{blake3_hex}` & `tf:c14:zombie:{canonical_ast_hex}` (`180d` cooldown), atomic claim & `global_n` (Stages 3–4), and stamps `ABLATION_REJECTED_BLOAT` / `SHADOW_FAILED` | If C14 is offline (`PRE-C17-02`), C17 refuses to start Stages 2–3 to prevent uncounted p-hacking; zombie ASTs skip in `< 0.5 ms` with `0` CPU. |
| [C15 Compute](C15_apple_silicon_compute_engine.md) | Bidirectional | Runs on `QOS_CLASS_UTILITY` (E-cores) + auto-scaled GPU/CPU backend (`MetalBackend` on macOS, `CpuSimdBackend` on Linux cloud VM) via single-host **`host_probe`** (`<= 50%` RAM, AC-only guard on battery-powered laptops like M2 Air); listens to `tf.compute.telemetry` and checks Valkey `tf:c15:pressure:research-worker` | On `MEMORYPRESSURE_CRITICAL` or battery mode on laptop hosts, Stage 3 checkpoints current micro-batch, drains GPU buffers, and pauses Metal dispatch (or runs bounded CPU fallback). Zero multi-Mac LAN assumption. |
| [C22 Instrument Screener](C22_autonomous_instrument_screener.md) | Bidirectional | Stage 1 consumes `ActiveUniverseSnapshot` (**Top-20 active intraday `MIS` candidates per broker, `<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX**), runs **`08:45 IST` pre-market risk → Top-20 conviction ranking → strictly decreasing-conviction allocation**, enforces zero CAS / Budget 2026 costs / 18-source rules updater awareness / high-conviction low-turnover (`>= 7_500 bps`, `OTR <= 35:1`), and matches `StrategyCapitalSpec` against live `LiveBrokerAccountState`; active Stage 6 `PAPER_SHADOW` slots hard-pin their underlyings (`pinned_reason = 'PAPER_SHADOW'`, `RACE-20`) | Demotion of any shadow-pinned underlying holds `PENDING_DEMOTION` until the shadow slot exits or is evicted; zero manual override |
| [C13 Lakehouse](C13_medallion_data_pipeline.md) & [C10 Rules](C10_bitemporal_market_rules_ledger.md) | Upstream -> C17 | Fetches C13 SLA certificate (`coverage_pct >= 99.0%`, `dataset_snapshot_hash` bound to C10 `rules_snapshot_hash`) and C10 next-open calendar | Failed C13 SLA transitions campaign to `ABORTED_DATA_SLA` (`C13_COVERAGE_SLA_BREACH` on `tf.alerts.emit.p1`) and never launches Stage 2 on broken data. |
| [C04 Discovery](C04_automated_strategy_discovery.md), [C05 ML](C05_strategy_ml_runtime_management.md), [C06 Regime](C06_market_regime_engine.md), [C07 Position Mgmt](C07_position_management.md) | Bidirectional | Calls C04 AST/gauntlet (`dsr >= 0.95`, `pbo <= 0.10`), trains C05/C07 strictly on Stage 4 survivors gated by Stage 5 ablation (`+0.10` Sharpe, `<=` DD), and reads/writes C06 `regime_affinity_matrix` | Stage 5 failure or OOM safely reverts survivor to raw C04 strategy (`tf_c17_stage5_fallback_raw_total`) rather than blocking graduation. |
| [C08 Ledger](C08_decision_ledger_post_exit_rl.md) & [C02 OMS](C02_oms_l5_simulator.md) | Bidirectional | Runs Stage 6 slots in zero-capital C02 `PAPER_SHADOW`; reads Valkey `tf:c08:parity:{strategy_id}` (`slippage_drift_pct`, `win_rate_drift_pp`, `rolling_sharpe`, `shadow_days`, `shadow_trades`, `realized_max_dd_bps`) | Shadow DD `> 1.50×` backtest max DD auto-demotes slot to `SHADOW_FAILED`; NATS ACL hard-denies `tf.oms.events.live` & `tf.oms.live.>`. |
| [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md) | C17 -> Downstream | Inserts `PromotionDossierHandoff` into `promotion_dossiers` (`status = 'OPEN'`, `from_stage = 'PAPER_SHADOW'`, `target_stage = 'MICRO_LIVE'`, `capital_spec: StrategyCapitalSpec` flowing **`C04` → `C17` → `C18` → `C03`/`C16`**, all 6 C18 hard gates + 4 BLAKE3 hashes) | Triple-wall isolation (`arch-tests`, `tf_autofactory_role`, NATS deny `tf.governance.cert.sign`); unreviewed dossiers expire (`status = 'EXPIRED'`) after `30d` — never auto-promote. |
| [C19 Kill Switch](C19_failsafe_kill_switch.md) | Upstream -> C17 | Watches Valkey `tf:c19:kill:global:all`, `tf:c19:epoch`, and NATS `tf.kill.latch` (strictly separate from `tf:c17:autonomy_enabled`) | Toggling `autonomy_enabled = false` pauses research without touching C09 live trading; tripping C19 global kill halts live trading AND pauses Stage 6 shadow execution cleanly. |
| [C12 Alerts](C12_notification_alerting_engine.md) & [UI](UI_operator_command_center.md) | C17 -> Downstream | Emits `AlertEnvelope` on `tf.alerts.emit.p1` (`C18_PROMOTION_DOSSIER_READY`, `C18_AUTO_PROBATION`) and `tf.alerts.emit.p3` (`C17_AUTOFACTORY_OVERNIGHT_SUMMARY`, `C17_ZERO_WINNERS_REPORT`); streams `tf:c17:campaign:active` to UI | Zero-winner nights emit clean `C17_ZERO_WINNERS_REPORT` P3 digest without ever loosening statistical bars. |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

- **Deep Sub-Spec & Phase Beads:** Detailed 7-stage FSM checkpoints, overnight budget math, `PAPER_SHADOW` tournament rules, and Triple-Wall isolation proofs live in [SUB-C08-C14-C17](subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md). Tracked by [P4 — C05 ML, C06 Regime & C17 AutoFactory (`tf-p4-f4`)](../implementation_plan/phase4/P4_f3_f4_c06_regime_c17_autofactory.md) and the [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md).

#### Workspace Service Layout & Triple-Wall Live Isolation Architecture
C17 executes strictly inside `services/research-worker` (`tf-research-worker`, deployed natively on Apple Silicon via `~/Library/LaunchAgents/com.truefill.research-worker.plist` under `QOS_CLASS_UTILITY` E-Cores + Metal GPU), with control/read APIs exposed by `services/api-gateway` (`tf-api-gateway`):

```text
services/research-worker/
├── Cargo.toml                           # [lints] workspace = true (#![forbid(unsafe_code)]); ZERO live broker/cert/chaos deps
└── src/
    ├── main.rs                          # Pins ThreadQosRole::BatchResearch (0x11), runs PRE-C17-03 DB/ACL self-check, boots C11 Lane 3
    └── autofactory/
        ├── mod.rs                       # Top-level 7-stage resumable C11 DAG driver
        ├── stages.rs                    # Stage 1..7 state machine & typed C11 CheckpointCursor::C17AutoFactory serde
        ├── gap_scorer.rs                # Stage 1: gap_score = regime_freq*(1-cov)*div*cap + C13 SLA gate
        ├── stage_discover.rs            # Stage 2: C04 AST mutation + IC + budget-capped optional app-llm (host Splash/oMLX or Ollama)
        ├── stage_evaluate.rs            # Stage 3: C14 atomic claim/memo + C02/C09/C15 Metal/CPU verification
        ├── stage_gauntlet.rs            # Stage 4: C04 CPCV/WFO/DSR(global_n)/PBO/plateau/shock gauntlet
        ├── ablation.rs                  # Stage 5: C05/C07 additive lift gate (+0.10 Sharpe, <= DD, >= 50% trades)
        ├── shadow_slots.rs              # Stage 6: 10-slot PAPER_SHADOW eviction scoring, 5d grace, 0.05 hysteresis & C08 parity
        ├── stage_dossier.rs             # Stage 7: OPEN C18 PromotionDossierHandoff + C08 live decay replacement watcher
        ├── budget.rs                    # Atomic trials/GPU-hours/LLM-USD + 08:40 IST cooperative soft-stop clock
        └── digest.rs                    # C12 P3 AutoFactoryNightlyDigest & C12 P1 dossier/probation emitter
```

#### Triple-Wall Live Isolation Verification (`arch-tests` + SQL `tf_autofactory_role` + NATS ACL)
1. **Wall 1 — Compile-Time & OpenBao HCL (`crates/arch-tests` `ARCH-04` + `ARCH-03`):** `cargo_metadata` graph check fails CI on any transitive Cargo edge from `services/research-worker` to `tf-brokers`, `LiveBrokerRouter`, `tf-shm` writer APIs, OpenBao Ed25519 cert signers, or `tf-chaos`; concurrently inspects `infra/openbao/policies/autofactory.hcl` confirming explicit `deny` on `secret/truefill/c01/*`, `transit/keys/truefill-cert-signer`, and `transit/sign/truefill-cert-signer`.
2. **Wall 2 — PostgreSQL Role Isolation (`m0020_tf_c20_chaos_ui_and_sql_roles.rs` + `PRE-C17-03`):** `tf_autofactory_role` executes with `REVOKE ALL ON promotion_certificates, cert_revocations, oms_orders, oms_fills, oms_baskets, kill_switch_state, kill_rearm_challenges, tax_trade_fills, tax_fy_snapshots` and `GRANT SELECT, INSERT ON promotion_dossiers` (constrained by `CHECK (status = 'OPEN')` and `CHECK (auto_approve_eligible = false)`). Startup `PRE-C17-03` probes `has_table_privilege('promotion_certificates', 'INSERT') == false` and aborts fail-closed (`ExitCode(78)`) if over-privileged.
3. **Wall 3 — NATS Account ACL (`truefill-nats`):** `research-worker` credentials (`tf_autofactory_nats`) explicitly `DENY publish` on `tf.oms.events.live`, `tf.oms.live.>`, `tf.governance.cert.sign`, `tf.broker.updates.>`, and `tf.ledger.tax.live_fills`, while permitting `tf.autofactory.events` and `tf.alerts.emit.{p1,p3}`.

#### `deny.toml`-Verified OSS Crates & `rust-app-scaffold v1.2.3` Reuse
- **Pinned OSS Dependencies (`100% deny.toml` compliant):** `sea-orm 2.0`, `deadpool-redis 0.23`, `async-nats 0.53`, `blake3 1.8.9`, `uuid 1.30` (`v7`), `thiserror 2.0`, `serde 1.0`, `serde_json 1.0`, `proptest 1.6`, `criterion 0.8` + internal safe crates `tf-core`, `tf-rules`, `tf-lakehouse`, `tf-compute`, `tf-oms` (sim only), `tf-rms`, `tf-constraints`, `tf-strategy`, `tf-ml`, `tf-position`, `tf-regime`, `tf-ledger`.
- **Scaffold Foundation Crates (Zero Reinvention):**
  - `app-migrations`: Registers **`m0018_tf_c18_governance_and_c17_autofactory.rs`** (`autofactory_config` singleton, `autofactory_campaigns`, `autofactory_funnel_events`, `autofactory_shadow_slots`) and **`m0020_tf_c20_chaos_ui_and_sql_roles.rs`** (`tf_autofactory_role` hard `REVOKE ALL`).
  - `app-jobs` ([C11](C11_resumable_job_workflow_engine.md)): Runs C17 strictly in Lane 3 (`CpuQosHint::UtilityECore`) with fenced `lease_token` checkpoints and `08:45 IST` hard preemption (`30 s` grace).
  - `app-llm`: Talks strictly to optional host-native **Splash** / **oMLX** (`http://127.0.0.1:8000/v1`, `$0.00` default, `<think>` stripped, `ADR-C15-05`; optional legacy `truefill-ollama` `--profile llm` `:11434`) when `max_llm_usd_per_day == 0.0`, degrading directly to pure-Rust evolutionary search on timeout or budget cap.
  - `app-pools` (**`ARCH-05`**), `app-audit`, `app-http` & `app-telemetry` (**`ARCH-06`**): Enforces bounded pools, audits every `autonomy_enabled` toggle & budget edit, and exposes `/api/v1/autofactory/*` via `observe_router` + `--dump-openapi`.

#### Ordered Implementation Steps (Phase 4)
1. Land reversible SeaORM migrations `m0018_tf_c18_governance_and_c17_autofactory.rs` and `m0020_tf_c20_chaos_ui_and_sql_roles.rs` (`tf_autofactory_role`) and wire `ARCH-04` + `PRE-C17-03` startup self-check.
2. Implement `budget.rs` (`max_trials_per_night`, `max_gpu_hours`, `max_llm_usd_per_day`, `08:40 IST` preemption clock, `tf:c17:autonomy_enabled` check) and `gap_scorer.rs` (Stage 1 C13 SLA + 4-factor gap score).
3. Wire Stages 2–5 (`stage_discover`, `stage_evaluate`, `stage_gauntlet`, `ablation`) into C04/C05/C07/C14/C15 with C11 fenced JSON checkpoints at every stage boundary.
4. Implement `shadow_slots.rs` (10-slot `PAPER_SHADOW` priority ranking, 5d grace, `+0.05` hysteresis, C08 parity graduation) and `stage_dossier.rs` (`OPEN` C18 `PromotionDossierHandoff` + C08 live decay replacement boost).
5. Build `digest.rs` (C12 `P1`/`P3` `AlertEnvelope` emission), `/api/v1/autofactory/*` endpoints in `tf-api-gateway`, and the `08:40`/`08:45 IST` preemption & random-walk zero-winner suites.

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 7-Stage Glass-Box AutoFactory Closed Loop (Human-Gated at Stage 7)
```mermaid
flowchart TB
  S1["Stage 1: Diagnose Gaps\n(gap_score = freq*(1-cov)*div*cap\nC13 SLA + C06 + C14 + C08 + C16)"] --> S2["Stage 2: Targeted Discovery\n(C04 AST + IC + Optional Splash/oMLX LLM\nBudget-Guarded)"]
  S2 --> S3["Stage 3: Dedup & High-Speed Eval\n(C14 O(1) Skip + Memo Cache\nC02/C09/C15 Metal + CPU Verify)"]
  S3 --> S4["Stage 4: Anti-Overfit Gauntlet\n(CPCV | WFO | DSR(Global N) | PBO\n+/-20% Plateau | 2x Cost | Black-76)"]
  S4 -->|"Fail (Honest 0-Winner OK)"| C14["C14 Registry\n(Dead-Zone Prior + Global N)"]
  S4 -->|"Pass"| S5["Stage 5: Additive Enhance & Ablation\n(C05 ML + C07 PosMgmt:\nKeep ONLY If Sharpe >= +0.10 & DD <= Raw)"]
  S5 --> S6["Stage 6: PAPER_SHADOW Incubation\n(Max 10 Slots | Eviction Score\nMin 10 Days & 30 Trades | C08 Parity)"]
  S6 -->|"Parity Verified"| S7["Stage 7: Open C18 Promotion Dossier\n+ C12 P1 Alert (STOP: Human Gate Only!)"]
  S7 -. "Approved Live Strategy\nDecay Detected by C08" .-> S1

  classDef plan fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef run fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef reg fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class S1,S2 plan
  class S3,S5 run
  class S4,S6 gate
  class C14 reg
  class S7 ok
```

### 7.2 AutoFactory Campaign State Machine (Preemption, Budgets & Pause Toggle)
```mermaid
stateDiagram-v2
  [*] --> IDLE
  IDLE --> DIAGNOSING : C11 off-market Lane 3 trigger (autonomy_enabled=true)
  DIAGNOSING --> ABORTED_DATA_SLA : C13 SLA failed (+C12 P1)
  DIAGNOSING --> RUNNING_CAMPAIGN : Valid gaps & budget > 0
  DIAGNOSING --> IDLE : No gap >= 0.15 or no budget
  RUNNING_CAMPAIGN --> PAUSED_MARKET_HOURS : 08:40 IST preemption (checkpoint saved)
  PAUSED_MARKET_HOURS --> RUNNING_CAMPAIGN : Post-close resume from C11 cursor
  RUNNING_CAMPAIGN --> PAUSED_OPERATOR : autonomy_enabled toggled false (<=5s)
  PAUSED_OPERATOR --> RUNNING_CAMPAIGN : autonomy_enabled toggled true
  RUNNING_CAMPAIGN --> BUDGET_REACHED : max_trials (5000) OR max_gpu_hours (6.0h) hit
  RUNNING_CAMPAIGN --> COMPLETED : All objectives finished (0+ dossiers)
  ABORTED_DATA_SLA --> IDLE : Emit C12 P3 digest
  BUDGET_REACHED --> IDLE : Emit C12 P3 digest
  COMPLETED --> IDLE : Emit C12 P3 digest

  classDef idle fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef plan fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef run fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef pause fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class IDLE idle
  class DIAGNOSING plan
  class RUNNING_CAMPAIGN run
  class PAUSED_MARKET_HOURS,PAUSED_OPERATOR,BUDGET_REACHED pause
  class ABORTED_DATA_SLA err
  class COMPLETED ok
```

### 7.3 Hard Live-Isolation & Pre-Market Preemption Sequence
```mermaid
sequenceDiagram
  autonumber
  participant CLK as C10/C11 IST Clock
  participant AF as C17 AutoFactory (E-Core)
  participant C15 as C15 Metal GPU Pool
  participant C18 as C18 Promotion Dossiers
  participant C12 as C12 Alert Engine
  participant LIVE as C09 Live Kernel (P-Core)

  Note over AF,LIVE: Compile/DB/NATS isolation: AF has ZERO live order or cert-signing rights
  rect rgb(220, 252, 231)
    AF->>C18: INSERT promotion_dossiers (status=OPEN, 6 C18 Hard Gates + 4 Hashes)
    AF->>C12: Emit P1 C18_PROMOTION_DOSSIER_READY (human TOTP required in C18)
  end
  rect rgb(254, 243, 199)
    CLK->>AF: 08:40:00 IST Cooperative Soft-Stop Signal
    AF->>AF: Finish micro-batch (<=32 trials) & save C11 JSON cursor
    AF->>C15: Drain Metal command buffers & free Unified Memory buffers
    AF->>C12: Publish AutoFactoryNightlyDigest on tf.alerts.emit.p3
  end
  rect rgb(219, 234, 254)
    CLK->>LIVE: 08:45:00 IST C11 Hard Lane 3 Preemption (30s Grace) & Pre-Market DAG
  end
```

### 7.4 State Transition & Guard Table
| From State | To State | Trigger | Guard Condition | Side Effects |
|---|---|---|---|---|
| `IDLE` | `DIAGNOSING` | C11 post-market schedule | `autonomy_enabled == true` AND outside market hours AND `privilege_isolation_ok == true` | Create `autofactory_campaigns` row |
| `DIAGNOSING` | `ABORTED_DATA_SLA` | Stage 1 pre-flight | C13 SLA coverage `< 99.0%` OR missing snapshot hash | Emit C12 P1 `C13_COVERAGE_SLA_BREACH`; skip Stage 2–5 |
| `DIAGNOSING` | `RUNNING_CAMPAIGN` | Stage 1 scored | `>= 1` objective with `gap_score >= 0.15` AND `trials_used < max_trials_per_night` | Persist `objectives_json` & Stage 1 cursor |
| `RUNNING_CAMPAIGN` | `PAUSED_MARKET_HOURS` | Wall-clock `>= 08:40 IST` (or C11 `08:45 IST` hard preemption) | Always preemptive (unblockable; C11 enforces `30 s` grace -> `SIGTERM` -> `+10 s` `SIGKILL`) | Flush micro-batch, persist C11 cursor, release C15 Metal pool, emit P3 digest |
| `RUNNING_CAMPAIGN` | `PAUSED_OPERATOR` | `POST /autofactory/toggle` | `autonomy_enabled == false` | Save cursor within `<= 5s`; live C09 & passive Stage 6 shadow unaffected |
| `RUNNING_CAMPAIGN` | `BUDGET_REACHED` | Budget check | `trials_used >= 5_000` OR `gpu_hours >= 6.0` | Save cursor, emit C12 P3 digest, do not lower gauntlet thresholds |
| `RUNNING_CAMPAIGN` | `COMPLETED` | Stage 7 finished | All scheduled objectives evaluated cleanly | Emit `AutoFactoryNightlyDigest` on `tf.alerts.emit.p3` |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Exhaustive Failure Mode & Recovery Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C17-01` | **C13 overnight data ingestion failed or has missing NIFTY option ticks** | Stage 1 C13 SLA check sees `coverage_pct < 99.0%` | Refuse to run Stage 2–5 (`ABORTED_DATA_SLA`), emit C12 P1 alert (`C13_COVERAGE_SLA_BREACH`), wait until C13 repairs snapshot. | Zero garbage-in/garbage-out discovery (`C13` / operator). |
| `EC-C17-02` | **Overnight campaign produces zero strategies surviving Stage 4 DSR(N)** | `gauntlet_passed == 0` at Stage 4 end | Treat as a **valid healthy outcome**; emit clean C12 P3 digest (*"3,100 tried, 0 survived DSR(N)"*)—NEVER relax DSR, PBO, cost, or plateau bars. | Automatic; protects live capital from noise (`C17`). |
| `EC-C17-03` | **Stage 5 C05 ML filter overfits Stage 4 raw survivor** | Ablation gate checks `enhanced_oos_sharpe >= raw + 0.10 && enhanced_dd <= raw_dd` | Reject bloated enhancement (`ABLATION_REJECTED_BLOAT`), discard ML wrapper, and promote simpler raw C04 strategy to Stage 6. | Automatic anti-bloat protection (`C17`). |
| `EC-C17-04` | **Shadow pool fills with 10 active strategies when a much stronger survivor arrives** | `active_shadow_slots == max_shadow_slots` (`10`) | Compute `shadow_priority_score` across incumbents older than `5` trading days; evict weakest ONLY if challenger beats it by `>= 0.05` hysteresis (`EVICTED_LOW_RANK`). | Automatic portfolio quality maximization (`C17`). |
| `EC-C17-05` | **Brand-new shadow strategy gets evicted on Day 1 before seeing any trades** | `age_trading_days < shadow_evict_grace_days` (`5`) | Protected by 5-day grace period against rank eviction (only hard shadow DD `> 1.5×` can fail it early). | Prevents slot thrashing (`C17`). |
| `EC-C17-06` | **Campaign is mid-sweep at `08:40 IST` right before NSE pre-open** | C10/C11 soft-stop timer triggers at `08:40:00 IST` (hard C11 Lane 3 preemption at `08:45:00 IST`, `30 s` grace) | Complete current micro-batch (`<= 32` trials), write C11 checkpoint cursor, drain & free Metal Unified Memory, transition to `PAUSED_MARKET_HOURS` strictly before `08:45 IST`. | Live trading morning starts on spotless P-cores (`C11` / `C17`). |
| `EC-C17-07` | **Remote LLM provider latency spikes or API cost crosses `max_llm_usd_per_day`** | `llm_usd_spent >= max_llm_usd_per_day` (default `$0.00` blocks paid APIs entirely) | Immediately disable LLM hypothesis branch, log metric `tf_c17_llm_disabled_budget_total`, and complete remaining trials via pure deterministic Rust evolutionary search. | Hard `$0.00` default / hard spend cap (`C17`). |
| `EC-C17-08` | **AutoFactory repeatedly tries to rediscover a live strategy retired by C18** | Stage 3 C14 claim returns `BlockedZombieRetired` | Skip in `< 0.5 ms` with `0 CPU`, increment `zombie_blocked` counter in nightly digest, and steer Stage 2 mutator away via dead-zone prior. | Eliminates zombie loops (`C14` / `C17`). |
| `EC-C17-09` | **Misconfigured deployment gives `research-worker` superuser Postgres credentials** | Startup `PRE-C17-03` check detects `has_table_privilege('promotion_certificates', 'INSERT') == true` | Refuse to start (`PrivilegeIsolationViolation`) and emit C12 P1 alert until least-privilege `tf_autofactory_role` is configured. | Fail-closed security boundary (`operator`). |
| `EC-C17-10` | **Operator forgets to review an open C18 Promotion Dossier for 45 days** | `now() > dossier_created_at + dossier_expiry_days` (`30d`) | Transition C18 `promotion_dossiers.status` safely to `EXPIRED`, archive Stage 6 shadow slot (`ARCHIVED_UNREVIEWED`), emit C12 P3 notice—NEVER auto-promote to live. | Human sovereignty guaranteed (`C18` / `C17`). |
| `EC-C17-11` | **Operator hits Pause Autonomy during live market emergency vs C19 Kill Switch** | Independent `tf:c17:autonomy_enabled` key vs canonical C19 Valkey `tf:c19:kill:global:all` (`tf:c19:epoch` / NATS `tf.kill.latch`) | Pausing C17 stops overnight research only (live C09 keeps trading); tripping C19 `tf:c19:kill:global:all` kills live trading AND implicitly pauses Stage 6 shadow execution cleanly. | Clear separation of operational controls (`C17` / `C19`). |
| `EC-C17-12` | **`research-worker` crashes mid-Stage 4 after evaluating 19 of 40 CPCV survivors** | C11 job lease expires & restarts worker | Load Stage 4 checkpoint cursor (`eval_idx = 19`), resume cleanly at candidate `20` without double-counting C14 `global_n`. | Automatic resumability (`C11` / `C17`). |
| `EC-C17-13` | **Multiple correlated NIFTY momentum strategies win Stage 4 on the same night** | Stage 1 & Stage 6 `diversification_weight = 1 - max_abs_corr` | Second correlated variant receives low `diversification_weight` (`~0.08`), losing shadow slot priority against uncorrelated BankNifty/MCX/mean-reversion candidates. | Prevents single-bet portfolio concentration (`C17`). |
| `EC-C17-14` | **C15 enters `MEMORYPRESSURE_CRITICAL` during Stage 3 Metal sweep** | `tf.compute.telemetry` pressure event received by Stage 3 runner | Checkpoint cursor, pause Metal dispatch, continue cleanly on bounded E-core CPU streaming until pressure clears or `max_trials_per_night` reached. | Zero desktop OOM or lost progress (`C15` / `C17`). |
| `EC-C17-15` | **Live strategy decays during a structural volatility shift** | C08 `tf:c08:parity:{strategy_id}` (`rolling_sharpe < 0.0` for 20d, `slippage_drift_pct > 25%`, or DD `> 1.25×`) or C18 CUSUM (`S_t >= 4.00`) | Stage 7 emits C12 P1 `C18_AUTO_PROBATION` review alert AND boosts that regime's Stage 1 `gap_score` by `+0.25` for immediate replacement research. | Proactive lifecycle renewal without unsupervised live edits (`C08` / `C17` / `C18`). |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped System Race Conditions ([Concurrency & Continuity Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Scenario Affecting C17 | Exact Concurrency & Integrity Defense | Verification Proof |
|---|---|---|---|
| **`RACE-14`** | `08:40 IST` soft-stop / `08:45 IST` C11 hard Lane 3 preemption (`30 s` grace -> `SIGTERM` -> `+10 s` `SIGKILL`) hits mid-Parquet write or Stage 3/4 checkpoint | C17 stops queuing new trials at `08:40 IST`, drains the current `<= 32`-trial micro-batch, commits its fenced C11 JSON cursor, drains C15 Metal buffers, and uses atomic `_staging/*.tmp -> fsync -> rename` for every disk output (`0` corrupt Parquet files even under `SIGKILL`). | `08:40`/`08:45 IST` preemption & `SIGKILL` drill |
| **`RACE-09`** | Hung `tf-research-worker` wakes up after its `90 s` C11 lease expires while a restarted worker already advanced Stage 3/4 | All 7 stage checkpoint updates enforce monotonic SQL fencing (`WHERE job_id = $1 AND state = 'RUNNING' AND lease_token = $5`); zombie worker receives `0` rows and aborts without overwriting newer cursor progress. | C11 fenced `lease_token` negative test |
| **`RACE-10`** | Concurrent Stage 3 worker shards mutate equivalent ASTs simultaneously | Delegates exclusively to C14 atomic `INSERT ... ON CONFLICT (fingerprint) DO NOTHING` (`30 min` lease); `1` shard runs, peers skip (`0` GPU waste), and `global_n` increments strictly once. | C14 16-thread concurrency test |
| **`RACE-15`** | US-DST MCX close shift (`23:30` vs `23:55 IST`) & NSE holiday calendar change overnight Lane 3 start/stop window | Stage 1 resolves exact next-open and MCX close timestamps from C10's bi-temporal snapshot (`America/New_York` at `17:00 IST`), defaulting conservatively to daily `08:40 IST` preemption if calendar coverage is low (`PRE-C17-04`). | C10 `2020–2030` calendar & US-DST suite |
| **`RACE-11` / `RACE-12`** | Live strategy cert revocation or zero-overlap broker migration runs while C17 opens dossiers or monitors Stage 6 shadow slots | Triple-wall isolation (`ARCH-04`, `tf_autofactory_role`, NATS deny) prevents C17 from mutating live certs or broker migration caps; C17 reads C08 parity/C18 status read-only and terminates strictly at `OPEN` dossiers (`status = 'EXPIRED'` after `30 d`, never auto-promoting). | Triple-wall negative security test + C18 expiry drill |
| **`RACE-20`** | Weekly/daily [C22](C22_autonomous_instrument_screener.md) universe rebalance attempts to demote an underlying carrying an active Stage 6 `PAPER_SHADOW` slot | Active `PAPER_SHADOW` slots export `pinned_reason = 'PAPER_SHADOW'` into C22 (`PRE-C22-03`); C22 latches `PENDING_DEMOTION` and keeps full L5 feeds live until the shadow slot exits or is evicted. | C22 pinned-demotion drill (`0` unsubscribes while shadowed) |
| **`RACE-24`** | Mid-campaign RL/policy swap during an active C17 Stage 3–6 evaluation breaks reproducibility or mixes transitions from two policy versions | Every `autofactory_campaigns` row pins an immutable `policy_bundle_hash` + `rl_replay_manifest_id` (`m0023`) at campaign start (`Stage 1`); any Loop 2 RL promotion or rollback takes effect strictly on the *next* campaign/shadow cohort while the in-flight campaign finishes on its pinned snapshot (`0` mixed-policy artifacts). | `RACE-24` mid-campaign policy-swap reproducibility test |

#### Continuity Proofs & Performance / Data-Integrity Bounds ([Perf & Integrity Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **7-Stage Checkpoint, Memory-Pressure & NVMe Continuity:** Killing `com.truefill.research-worker` at any of Stages 1–7 resumes strictly from `autofactory_campaigns.checkpoint_cursor_json` with `0` double-counted C14 `global_n` increments. C15 `MEMORYPRESSURE_CRITICAL` (`tf.compute.telemetry`) pauses GPU dispatch immediately; NVMe free space `< 15%` (`tf:lakehouse:disk:free_pct`) triggers C11 Lane 3 pause (`P0`) to protect live WAL and PostgreSQL.
- **Exact RAM, VRAM, Budget & Integrity Envelopes:**
  - **Market-Hours Footprint (`08:45–15:30 IST`):** **`0 GB`** active research compute / **`0%`** GPU utilization (hard preempted before NSE pre-open); `tf:c17:autonomy_enabled` stored safely in `truefill-redis-safety` (`256 MiB`, `noeviction`) while `tf:c17:campaign:active` lives in `truefill-redis-cache` (`allkeys-lru`).
  - **Overnight Compute Envelope (`23:55–08:40 IST`):** Single-host execution auto-scaled at startup via **`host_probe`** (zero multi-Mac LAN assumption; works on M2 Air, M4 Pro, M5 Max, or any unknown Linux/macOS cloud VM): uses E-Cores (`QOS_CLASS_UTILITY`) + `MetalBackend` on macOS (or `CpuSimdBackend` on Linux VM), scaling tile size, memory cap (`<= 50%` RAM), and duty cycle continuously (e.g., `~35%` Metal / `64 MiB` tiles / AC-only guard on 24 GB laptops, `~40%` / `128 MiB` on 24 GB Pro hosts, `~50%` / `256–512 MiB` on 128 GB Max hosts, and conservative CPU tiles on headless cloud VMs); optional host **Splash** / **oMLX** (`ADR-C15-05`: `Qwen3.6-35B-A3B-6bit` on `>= 64 GB`, `4bit` on `36–63 GB`, `9B-4bit` on `16–35 GB`; legacy `truefill-ollama` optional) pauses automatically on battery and falls back to pure Rust if stopped; hard nightly caps `max_trials_per_night = 5_000`, `max_gpu_hours = 6.0`, `max_llm_usd_per_day = $0.00`.
  - **Conservation Laws 5 & 6 (PIT & Cryptographic Lineage):** Stage 1 aborts (`ABORTED_DATA_SLA`) on any C13 `pit_leak_count <> 0` or `coverage_pct < 99.0%`; Stage 7 packages unbroken lineage (`dataset_snapshot_hash` -> C14 `global_n` + `DSR >= 0.95` + `PBO <= 0.10` -> 4 × 32B BLAKE3 artifact hashes) into `promotion_dossiers` (`status = 'OPEN'`).

---

## 9. ADRs & RFCs

### `ADR-C17-01` — Autonomous Discovery Through `PAPER_SHADOW`, Human-Sovereign Live Capital
- **Status:** Accepted (v1)
- **Context:** Automating discovery, testing, ablation, and paper-shadow incubation multiplies research productivity for a solo operator, but unattended promotion to live capital exposes real money to subtle data bugs, regime traps, and silent overfitting.
- **Decision:** Authorize C17 to run Stages 1–6 autonomously (ending in zero-capital `PAPER_SHADOW`), and terminate Stage 7 strictly at creating an `OPEN` C18 Promotion Dossier (`from_stage = 'PAPER_SHADOW'`, `target_stage = 'MICRO_LIVE'`) + C12 P1 `C18_PROMOTION_DOSSIER_READY` alert requiring human TOTP approval.
- **Alternatives Considered:** (1) Unattended auto-promotion to Micro-Live (rejected: unacceptable solo-capital tail risk). (2) Fully manual scripting of every stage (rejected: unsustainable nightly operational burden).
- **Consequences:** Machine-speed overnight alpha pipeline combined with 100% human judgment on real capital.

### `ADR-C17-02` — "Zero Winners Is a Valid Result" — Immutable Statistical Thresholds
- **Status:** Accepted (v1)
- **Context:** Autonomous optimization loops often tempt builders to adopt "top-K promotion" or dynamically loosen DSR/PBO thresholds after consecutive empty nightly runs, which mathematically guarantees deploying pure noise during choppy/random periods.
- **Decision:** Keep all Stage 4 gauntlet thresholds (`dsr_min = 0.95`, `pbo_max = 0.10`) and Stage 5 ablation lift bars (`+0.10` Sharpe, `<=` Max DD) strictly immutable at runtime. Report `0` passing strategies cleanly in the nightly C12 P3 `C17_ZERO_WINNERS_REPORT` digest as evidence that the filter is protecting capital.
- **Alternatives Considered:** (1) Adaptive rank-top-K nightly promotion (rejected: destroys OOS expectancy).
- **Consequences:** Fewer, dramatically higher-conviction C18 Promotion Dossiers.

### `ADR-C17-03` — Compile-Time, SQL-Role & NATS-ACL Isolation of AutoFactory from Live Paths
- **Status:** Accepted (v1)
- **Context:** Relying purely on an `if !live_mode` boolean check to prevent a research orchestrator from touching live brokerage endpoints or signing certificates is fragile against refactoring mistakes.
- **Decision:** Isolate `services/research-worker` (`autofactory`) via three orthogonal hard barriers: zero Cargo dependencies on live broker or signing crates (`arch-tests` CI lint), a least-privilege PostgreSQL role (`tf_autofactory_role` verified at startup via `PRE-C17-03`), and NATS publish ACLs denying `tf.oms.events.live`, `tf.oms.live.>`, `tf.governance.cert.sign`, `tf.broker.updates.>`, and `tf.ledger.tax.live_fills`.
- **Alternatives Considered:** (1) Shared monolithic binary with runtime flag (rejected: excessive blast radius).
- **Consequences:** Defense-in-depth proof that C17 can never bypass C18 human governance.

### `ADR-C17-04` — Three-Loop Autonomous Improvement Architecture (Sim-to-Paper-to-Live Auto-Calibrator, Weighted Paper+Live+Journal Offline RL & Journal-Guided Discovery Priors)
- **Status:** Accepted (v1)
- **Context:** TrueFill generates rich live, paper-shadow, and post-exit counterfactual evidence every week (`C02`, `C05`, `C08`), yet without a structured closed-loop harness those insights either sit unused in dashboards or risk unsafe ad-hoc tuning.
- **Decision:** Orchestrate three strictly bounded, weekend C11-scheduled improvement loops backed by `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` (`rl_replay_manifests`, `rl_ope_evaluations`, `rl_feedback_directives`) — all stopping strictly behind human TOTP approval in C18:
  1. **Loop 1 — Sim-to-Paper-to-Live Auto-Calibrator (Sat `09:00 IST`):** Compares realized `LIVE` vs `PAPER` vs C02 L5 simulator slippage, fill-rate, partial-fill, and RTT gaps; emits bounded calibration proposals without auto-modifying live configs.
  2. **Loop 2 — Weighted Paper+Live+Journal Offline RL (Sat `11:00 IST`):** Trains C05 `CQL`/`IQL` + `LinUCB`/Thompson contextual bandits over `rl_replay_manifests` (`LIVE = 1.0`, `PAPER = 0.65`, `JOURNAL_COUNTERFACTUAL = 0.40`, `>= 5%` stratified skips, `-0.30 * cvar_tail_penalty_bps`), enforcing **DR-OPE 95% bootstrap LCB**, **5-regime anti-catastrophic-forgetting matrix** (max `-5%` drop), **`ECE <= 0.04`**, **20-day Paper Shadow probation**, and instant rollback (`POST /api/v1/rl/rollback/{policy_id}`).
  3. **Loop 3 — Journal-Guided Discovery Priors (Sat `14:00 IST`):** Synthesizes weekly C08 `JournalLearningBrief` rows into `rl_feedback_directives` that bias Stage 1–2 discovery ordering toward underserved regimes and real execution friction winners — **never** relaxing C04 thresholds or resetting C14 `global_n`.
  Mid-campaign snapshot pinning enforces **`RACE-24`** reproducibility. Full spec: [C02 / C05 / C17 Execution Hardening & Closed-Loop RL Sub-Spec](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md).
- **Alternatives Considered:** Uncoupled manual weekly spreadsheet tweaks (rejected: slow, error-prone); unsupervised live auto-tuning (rejected: unacceptable real-capital risk).
- **Consequences:** Continuous compounding across realism, execution policies, and discovery targeting with 100% human sovereignty and deterministic `RACE-24` replayability.

### `RFC-C17-01` — Diversification-Aware Stage 1 Gap Objective Weighting
- **Problem:** Ranking Stage 1 gaps purely by regime frequency can cause AutoFactory to propose ten slight variations of NIFTY trend-following instead of building an uncorrelated multi-regime book (e.g., NIFTY mean-reversion + MCX crude momentum + negative-GEX gamma scalp).
- **Proposal:** Weight every Stage 1 cell by `diversification_weight = 1.0 - max_abs_corr_with_live_portfolio` (and extend to include active Stage 6 shadow slots in the correlation matrix so two near-duplicate candidates never crowd the same night).

### `RFC-C17-02` — Adaptive Overnight Budget Reallocation Across Multiple High-Value Gaps
- **Problem:** Splitting `max_trials_per_night = 5_000` equally across 3 objectives wastes budget if Objective 1 proves completely barren (`0%` coarse pass rate after `500` trials) while Objective 2 shows strong IC candidates.
- **Proposal:** Introduce a bounded multi-armed bandit reallocation rule at `25%` and `50%` nightly budget checkpoints that shifts up to `50%` of remaining trials toward objectives with non-zero Stage 3→4 conversion while guaranteeing every selected objective receives a minimum exploration floor of `500` trials.

### `RFC-C17-03` — Automated Sim-to-Paper-to-Live Gap Attribution Scorecard & Drift Trigger
- **Proposal:** Standardize a weekly Loop 1 scorecard persisted alongside `rl_feedback_directives` decomposing total `LIVE - SIM` Sharpe delta into four orthogonal bps buckets: (1) *Queue/Slippage Impact*, (2) *RTT & Partial-Fill Rate*, (3) *Broker Reject / OTR Friction*, and (4) *Model/Feature Calibration Drift (`ECE` / Brier)*. Any bucket drifting `> 2.0 bps` (or `> 20%` relative) for 2 consecutive weeks auto-opens a C11 calibration task and C12 `P1` review card. See [C02 / C05 / C17 Sub-Spec](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md).

---

## 10. Verification & Acceptance Criteria

### 10.1 Unit & Mathematical Invariant Tests
- [ ] **Stage 1 Gap-Scoring Test:** Verify exact `gap_score = regime_freq * (1 - active_strategy_coverage) * diversification_weight * capacity_fit` across boundary inputs (`0.0`, `1.0`, `< 0.05` floor exclusion) and deterministic tie-breaking.
- [ ] **Stage 5 Ablation Lift Gate Test:** Assert `keep_enhancement(0.10)` returns `true` for `(raw=1.20, enh=1.30, raw_dd=500, enh_dd=500, trades=60/100)` and `false` for `(raw=1.20, enh=1.29, ...)`, `(raw_dd=500, enh_dd=501)`, or `(trades=49/100)`.
- [ ] **Stage 6 Eviction & Grace-Period Test:** Verify `shadow_priority_score` calculation, 5-day grace immunity, `+0.05` hysteresis guard, and immediate eviction on `shadow_dd > 1.50 * backtest_max_dd`.

### 10.2 Integration & Contract Tests
- [ ] **7-Stage End-to-End Dry-Run:** Execute Stages 1–7 on a recorded 2-year NIFTY fixture; confirm valid `OPEN` C18 Promotion Dossier created with all 6 hard prerequisite fields (`min_shadow_days=10`, `min_shadow_trades=30`, `dsr_min=0.95`, `pbo_max=0.10`, `max_portfolio_corr=0.65`, `min_broker_cash_headroom_pct=20%`), C12 P1 (`C18_PROMOTION_DOSSIER_READY`) & P3 (`C17_AUTOFACTORY_OVERNIGHT_SUMMARY`) alerts emitted, and `0` live orders or C18 cert writes attempted.
- [ ] **Triple-Wall Live Isolation Negative Test:** Run `arch-tests` Cargo dependency check, execute `INSERT INTO promotion_certificates` as `tf_autofactory_role` (assert SQL permission denied), and publish to `tf.oms.events.live`, `tf.oms.live.submit`, `tf.governance.cert.sign`, `tf.broker.updates.dhan`, and `tf.ledger.tax.live_fills` using `research-worker` NATS creds (assert NATS authorization violation on all five).
- [ ] **Random-Walk Zero-Winner Discipline Test:** Feed synthetic zero-edge geometric Brownian motion fixture through Stages 1–7; assert `gauntlet_passed == 0`, `dossiers_opened == 0`, `C17_ZERO_WINNERS_REPORT` emitted, and zero threshold mutations.

### 10.3 Performance, Scale & Parity Benchmarks
- [ ] **Overnight Throughput Benchmark:** Complete `5_000` mixed deduplicated/evaluated Stage 3 trials within `<= 6.0` GPU hours respecting single-host `host_probe` auto-scaled Metal/CPU caps (`MetalBackend` on macOS, `CpuSimdBackend` on Linux cloud VM).
- [ ] **Pause Toggle Responsiveness Benchmark:** Toggle `autonomy_enabled = false` during active Stage 3 sweep; verify worker pauses cleanly and writes C11 checkpoint in `<= 5.0 seconds`.

### 10.4 Fault-Injection & Operational Drills
- [ ] **08:40 IST Soft-Stop & 08:45 IST C11 Preemption Drill:** Advance simulated C10/C11 clock to `08:40:00 IST` during heavy Stage 3 Metal sweep; assert worker checkpoints, drains GPU buffers, frees Unified Memory, emits P3 digest, and reaches `PAUSED_MARKET_HOURS` within `<= 30 seconds` (strictly before C11's `08:45 IST` hard Lane 3 preemption with `30 s` grace); additionally test a simulated hung worker at `08:45 IST` to verify C11 `SIGTERM`/`SIGKILL` recovery preserves the last checkpoint cleanly.
- [ ] **Budget Exhaustion Drill:** Configure `max_trials_per_night = 200` and `max_llm_usd_per_day = 0.0`; assert campaign halts cleanly at `<= 232` total trials (`200 + max 32 micro-batch`), blocks paid remote LLM calls `100%`, and emits `BUDGET_REACHED` digest.
- [ ] **Mid-Stage Crash Recovery Drill:** `SIGKILL` `research-worker` mid-Stage 3 and mid-Stage 4; restart and confirm C11 resumes from exact JSON checkpoint cursor with `0` duplicate C14 `global_n` increments.

### 10.5 Component Definition of Done (DoD)
Aligned with the 8-gate universal contract in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md), `C17` is complete only when all 8 gates pass with recorded evidence:
1. **Gate 1 — Spec Parity:** All 7 AutoFactory stages (`STAGE_1_DIAGNOSE`..`STAGE_7_DOSSIER`), exact Stage 1 `gap_score`, Stage 5 ablation gate, Stage 6 shadow eviction formula, `[c17]` bounds, `m0018` DDL tables, `m0020` `tf_autofactory_role` revokes, Valkey keys (`tf:c17:*`), and NATS subjects/ACLs match this specification 1:1.
2. **Gate 2 — Code Hygiene:** `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` errors; `SecretString`/`RedactedText` hygiene; structured `tracing` spans carry `strategy_id`, `mode`, and `campaign_id`.
3. **Gate 3 — Static, Arch & Deny Gates:** `cargo clippy --workspace --all-targets -- -D warnings` clean (`0` warnings); `cargo test -p arch-tests` passes (`ARCH-02` `#![forbid(unsafe_code)]`, **`ARCH-03`** no `tf-chaos`, **`ARCH-04`** zero live-broker/cert-signer deps & OpenBao `autofactory.hcl` deny, `ARCH-05` `app-pools`, `ARCH-06` `observe_router`/`--dump-openapi`); `cargo deny check` green on macOS ARM64 & Linux.
4. **Gate 4 — Unit, Property & Causality Tests:** Stage 1 `gap_score`, Stage 5 ablation lift boundary (`+0.10` Sharpe, `<=` DD, `>= 50%` trades), Stage 6 eviction/grace/hysteresis unit tests, and random-walk zero-winner discipline (`0` winners, `0` threshold mutations) pass `100%`.
5. **Gate 5 — Real-Infra Integration Tests:** Passes 7-stage end-to-end dry-run against real Docker `PostgreSQL 17` (`m0018` + `m0020` `up -> down -> up`, negative `tf_autofactory_role` `INSERT INTO promotion_certificates` permission-denied test, `PRE-C17-03` fail-closed probe), `Valkey 8`, and `NATS JetStream` (negative publish ACL violation on `tf.oms.events.live`, `tf.oms.live.>`, `tf.governance.cert.sign`, `tf.broker.updates.>`, `tf.ledger.tax.live_fills`).
6. **Gate 6 — Benchmarks & Latency SLAs:** Completes `5_000` mixed Stage 3 trials within `<= 6.0` GPU hours (within single-host `host_probe` auto-scaled RAM/Metal/CPU caps) and confirms `autonomy_enabled = false` pause checkpoint latency `<= 5.0 s`.
7. **Gate 7 — Docs & OpenAPI Contracts:** `scripts/dump-and-diff-openapi.sh` + `make contracts` yield `0` diff for `/api/v1/autofactory/*` endpoints and UI funnel/shadow-slot types; `infra/launchd/com.truefill.research-worker.plist` and ADRs/RFCs synced in [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md).
8. **Gate 8 — Solo-Ops Runbook, Metrics & Alert Wiring:** Prometheus metrics (`tf_c17_stage5_fallback_raw_total`, `tf_c17_llm_disabled_budget_total`, budget burn gauges), C12 `P1` (`C18_PROMOTION_DOSSIER_READY`, `C18_AUTO_PROBATION`, `C13_COVERAGE_SLA_BREACH`) & `P3` (`C17_AUTOFACTORY_OVERNIGHT_SUMMARY`, `C17_ZERO_WINNERS_REPORT`) digests, `08:40`/`08:45 IST` preemption drill, budget-cap drill, and mid-stage `SIGKILL` recovery drill pass `100%`.

### 10.6 Strategy Discovery Paper UI Reference Screens (`64` Artboards / `16` Pages)
Full gallery in [C04](C04_automated_strategy_discovery.md#106-strategy-discovery-paper-ui-reference-screens-64-artboards--16-pages); key AutoFactory funnel & empty/zero-winner views:

![Strategy Discovery — Full-Page Backtest Results](../design/paper/screens/06-strategy-discovery/06-1-strategy-discovery-full-page-backtest-results.png)
![Strategy Discovery — Edge Cases & Zero Winners](../design/paper/screens/06-strategy-discovery/06-2-strategy-discovery-edge-cases-zero-winners.png)

---

## 11. Traversal

- **Previous:** [C16 — User Constraints & Policy Engine](C16_user_constraints_policy_engine.md) | **Next:** [C18 — Lifecycle & Broker Approval Gates](C18_lifecycle_broker_approval_gates.md)
- **Deep Recursive Sub-Spec:** [SUB-C08-C14-C17 — Decision Ledger Waterfall, Canonical Registry & AutoFactory Isolation](subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md)
- **Implementation Plan:** [P4 — C05 ML, C06 Regime & C17 AutoFactory (`tf-p4-f4`)](../implementation_plan/phase4/P4_f3_f4_c06_regime_c17_autofactory.md) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem & Feasibility](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Performance & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Connected Components:** [C01 Black-76](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C04 Discovery](C04_automated_strategy_discovery.md) | [C05 ML](C05_strategy_ml_runtime_management.md) | [C06 Regime](C06_market_regime_engine.md) | [C07 Position Mgmt](C07_position_management.md) | [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Rules](C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C13 Lakehouse](C13_medallion_data_pipeline.md) | [C14 Registry](C14_permutation_search_registry.md) | [C15 Apple Silicon](C15_apple_silicon_compute_engine.md) | [C16 Constraints](C16_user_constraints_policy_engine.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](C19_failsafe_kill_switch.md) | [C22 Instrument Screener](C22_autonomous_instrument_screener.md) | [C23 Data Analytics](C23_data_analytics_and_readiness.md) | [UI Cockpit](UI_operator_command_center.md)
