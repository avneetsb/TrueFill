# C05 — Strategy-Conditioned ML & Runtime Trade Management

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C05` |
| **Build Phase** | Phase 4 |
| **Primary Crate** | `crates/tf-ml` (zero-alloc `16B` `FlatTreeNode` evaluator, safety clamps, PSI/Brier drift, CQL/triple-barrier types) |
| **Helper Modules** | `tf_ml::gbdt_fast`, `tf_ml::clamp`, `tf_ml::drift`, `tf_ml::triple_barrier`, `tf_ml::cql` |
| **Service Binaries** | `tf-ml-service` (`services/ml-service` — `forust-ml 0.8.1` (`MIT`) GBDT + `candle-core 0.11.1`/`candle-nn 0.11.1` Metal CQL training + `ndarray 0.17` & `5 ms`-bounded shadow serving); `tf-trading-engine` (inline `< 250 µs` `tf-ml` evaluator inside C09); `tf-research-worker` (offline C09 Record/ablation) |
| **Docker / macOS `launchd`** | Native macOS `com.truefill.ml-service` (`127.0.0.1:3001`, E-Core `QOS_CLASS_UTILITY` + Metal + AMX) & `com.truefill.trading-engine` (P-Core `QOS_CLASS_USER_INTERACTIVE`); Docker `truefill-ml-service` (`--profile linux-ml-only` for Linux CI/VPS `CpuSimdBackend`) |
| **SeaORM Migration ID(s)** | `m0014_tf_c04_strategy_and_c05_ml.rs` ([Database Pillar](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) — exact 3-table C05 DDL: `ml_models`, `ml_drift_metrics`, `ml_shadow_comparisons`) + `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` (`rl_replay_manifests`, `rl_ope_evaluations`, `rl_feedback_directives`) |
| **Lint Policy** | `[lints] workspace = true` — `#![forbid(unsafe_code)]`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `await_holding_lock = "deny"`, `exit = "deny"`, `dbg_macro = "deny"` (`ARCH-01` & `ARCH-02`) |
| **Profitability Pillar** | Primary: **(A) Alpha Generation** \| Secondary: **(B) Execution, Cost & Tax Leakage Reduction** ([Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Deep Recursive Sub-Spec** | [C05 / C06 / C07 Sub-Spec — ML Tree Compiler, CQL RL, Causal Regime & House-Money Position Math](subspecs/C05_C06_C07_ml_regime_position_math.md) \| [C02 / C05 / C17 Execution Hardening & Closed-Loop RL Sub-Spec](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) |
| **Related Deep Sub-Specs** | [C04 Causal Features & Gauntlet Sub-Spec](subspecs/C04_causal_features_ir_and_gauntlet_math.md) \| [C09 Kernel WAL & Replay Sub-Spec](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) |
| **Scaffold Reuse** | `app-ml` (`ndarray 0.17` & model lifecycle DTOs), `services/ml-service`, `app-jobs` (C11 fenced `CheckpointCursor::C05Training`), `app-audit`, `app-telemetry` (Prometheus PSI/Brier drift) |
| **Upstream Deps** | [C01 Black-76](C01_broker_gateway_market_data.md), [C03 RMS](C03_indian_rms_span_charges.md), [C04 Strategy Discovery](C04_automated_strategy_discovery.md), [C06 Regime Engine](C06_market_regime_engine.md), [C08 Decision Ledger & RL](C08_decision_ledger_post_exit_rl.md), [C13 Lakehouse](C13_medallion_data_pipeline.md), [C15 Apple Silicon](C15_apple_silicon_compute_engine.md), [C16 Constraints](C16_user_constraints_policy_engine.md), [C22 Instrument Screener](C22_autonomous_instrument_screener.md), [C23 Data Analytics](C23_data_analytics_and_readiness.md) (`C23::MODEL_TRAINING == PASS` gate) |
| **Downstream Users** | [C06 Regime Engine](C06_market_regime_engine.md), [C07 Position Mgmt](C07_position_management.md), [C08 Decision Ledger & RL](C08_decision_ledger_post_exit_rl.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C12 Alerts](C12_notification_alerting_engine.md), [C17 AutoFactory](C17_autonomous_alpha_loop.md), [C18 Gates](C18_lifecycle_broker_approval_gates.md) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Problem Statement & Plain-English Overview
Teaching a machine learning model to predict raw price direction from scratch almost always fails in live markets because tick-level returns have extremely low signal-to-noise ratio. **C05 avoids that trap by using strategy-conditioned ML:** it sits *on top of* already-proven [C04](C04_automated_strategy_discovery.md) base strategies and answers five structured, high-signal trade-management questions:
1. **Should we take this base signal?** ([Meta-Labeling](../GLOSSARY.md) calibrated probability filter)
2. **How large should we size it?** (Fractional-Kelly sizing strictly capped by C03/C16)
3. **Where should initial Stop-Loss, Take-Profit, and live Trailing SL sit?** (Quantile [MAE/MFE](../GLOSSARY.md) regression + microstructure adaptive trailing)
4. **How should we enter right now?** (Passive touch limit vs step-in limit vs aggressive cross using live [L5 Orderbook Depth](../GLOSSARY.md))
5. **Should we hold, tighten, partial-book, hedge, or exit early?** (Survival/Hazard scorer + Conservative Q-Learning [Offline RL](../GLOSSARY.md) trained strictly on [C08](C08_decision_ledger_post_exit_rl.md) trajectories)

Crucially, **ML can never increase risk beyond the base strategy**. If a model times out, crashes, fails hash verification, or drifts in live markets (measured via [PSI](../GLOSSARY.md) and [Brier Score](../GLOSSARY.md)), C05 deterministically falls back to clean base C04 strategy rules and raises a Priority-1 alert via [C12](C12_notification_alerting_engine.md).

### 1.2 Target User Stories & Personas
- **Systematic Trader:** Wants ML to filter out low-edge signals, right-size conviction, cut entry slippage using L5 depth, and tighten stops when order flow turns hostile.
- **Risk Owner:** Wants a mathematically enforced **Hard Safety Clamp** proving ML can *skip*, *shrink size*, or *tighten stops*, but can never widen stops, flip direction, or exceed C03/C16 risk caps.
- **Quant Researcher:** Wants `100%` train/serve feature parity by sharing the exact same `tf-strategy` causal Rust feature pipeline in C09 Record mode and live trading.

### 1.3 Success Outcomes & Measurable Business Goals
1. **Positive Net Lift (Stage 5 Ablation Gate Aligned with C17):** Champion ML overlay passes [C17 Stage 5 Ablation Lift Gate](C17_autonomous_alpha_loop.md) verbatim: `enhanced_oos_sharpe >= raw_oos_sharpe + 0.10` **AND** `enhanced_max_dd_bps <= raw_max_dd_bps` **AND** `enhanced_trade_count >= 0.50 * raw_trade_count` compared to the unassisted C04 baseline (net of C02 L5 slippage and C03/C10 statutory charges).
2. **Sub-Millisecond Hot-Path Inference:** `< 1.0 ms` p99 end-to-end decision latency inside C09 without blocking P-core ticks.
3. **Zero Risk-Widening Violations:** `0` instances where ML widens a stop-loss, flips direction, or exceeds `size_multiplier = 1.0`.
4. **Automatic Drift Protection:** `100%` automated fallback to base C04 rules within `1` evaluation cycle after PSI `>= 0.25` or Brier degradation `>= +0.05`.

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Per [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), naive standalone ML models destroy solo accounts through two silent failure modes: **Python-vs-Rust train/serve feature drift** and **unconstrained model complexity that fails in new volatility regimes**. C05 captures the `15–30%` risk-adjusted return left on the table by static base rules while keeping solo maintenance `<= 15 min/day`:
1. **Strict Evidence-Only Deployment (`>= +0.10` Net Sharpe Lift):** Every C05 model must clear C17 Stage 5 ablation (`enhanced_oos_sharpe >= raw_oos_sharpe + 0.10`, `enhanced_max_dd_bps <= raw_max_dd_bps`, `enhanced_trade_count >= 0.50 * raw_trade_count`) strictly net of C02 L5 slippage and C03/C10 statutory fees — otherwise TrueFill discards the model (`ABLATION_REJECTED_BLOAT`) and runs the simpler raw C04 strategy with zero complexity overhead.
2. **Direct Slippage & Fee Compression:** Meta-labeling filters out negative-expectancy chop trades (cutting avoidable Indian STT, exchange fees, and `18%` GST drag), while `PASSIVE_TOUCH` / `STEP_IN_LIMIT` microstructure entry timing reduces implementation shortfall below the mission's `<= 25%` cost-drag ceiling.
3. **Zero-Python Single-Language Parity & Zero Babysitting:** Training (`forust-ml 0.8.1` + `candle-core`/`candle-nn` Metal) and live serving (`16B` `FlatTreeNode` in `crates/tf-ml`) share the exact same Rust `tf-strategy` feature pipeline (`delta <= 1e-12`), eliminating duplicate Python stacks. Hard `apply_safety_clamp` and automatic PSI (`>= 0.25`) / Brier (`>= +0.05`) / `5 ms` timeout fallbacks mean the operator never babysits models during `09:15–15:30 IST`, auditing drift metrics only during the `<= 90 min/month` routine review or on explicit P1 alerts.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C05-*`)

#### `FR-C05-01` — Triple-Barrier Labeling (Net of L5 Slippage & C03 Fees)
Training labels are generated exclusively by running [C09 Kernel](C09_unified_deterministic_kernel.md) in deterministic *Record* mode over C13 Gold data (`#[repr(C, align(128))] TickL5` with canonical `InstrumentId` `{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}` interned to `InstrumentKey(u64)`, and `Provenance` tags `LIVE_REAL=1, HIST_REAL=2, BACKFILL_SYNTH=3, FULL_SYNTH=4`—down-weighting synthetic ticks during training) so every simulated entry and exit reflects real C02 L5 orderbook fills (`Price(i64)` scaled by `10_000`, `Paise(i64)` where `₹1.00 = 100`) and C03/C10 date-versioned statutory charges:
- **Volatility Scale (`sigma_t`):** Causal EWMA of bar log returns (`span = 50` bars, `[10..200]`) or `ATR(14) / C_t`, floored at `sigma_floor = 0.0010` (`10 bps`).
- **Round-Trip Cost (`c_rt`):** Exact fractional cost `(l5_entry_slip + l5_exit_slip + brokerage + stt_ctt + exchange_txn + stamp + sebi + gst) / notional_paise`.
- **Three Barriers** for **100% pure intraday `MIS`** C04 signal with direction `s in {+1, -1}` and simulated entry fill `P_0` at `t_0` (**zero overnight gap carry; zero CAS windows**):
  - *Upper Profit Barrier:* `B_up = P_0 * (1.0 + s * (k_tp * sigma_t + c_rt))` (`k_tp = 2.0`, `[0.5..6.0]`; `c_rt` uses **Budget 2026 round-trip statutory hurdle: `0.05%` FUT STT / `0.15%` OPT STT** effective Apr 1, 2026, MCX CTT `0.01%` fut / `0.05%` opt / `0.01%` exercised).
  - *Lower Stop-Loss Barrier:* `B_dn = P_0 * (1.0 - s * (k_sl * sigma_t))` (`k_sl = 1.0`, `[0.3..3.0]`).
  - *Vertical Time Barrier:* `t_max = min(t_0 + T_max, session_squareoff_ts)` (`T_max = 60` intraday bars `[5..375]`; **strictly hard-capped at `15:10 IST` EQ/F&O, `15:05 IST` expiry days, `23:00 IST` MCX Non-Agri** — zero swing/overnight/BTST carry and zero CAS window exposure).
- **Realized Net Return & Label:** At first-touch timestamp `t* = min(t_up, t_dn, t_max)`, `r_net = s * (P_{t*} - P_0) / P_0 - c_rt_actual`. Binary meta-label `y = 1` iff `r_net > min_edge_bps / 10_000` (default `5 bps`, `[0..50]`), else `y = 0`.
- **Concurrency Uniqueness Weighting:** Each sample `i` receives training weight `w_i = 1 / mean_concurrency_i` over `[t_0, t*]` so overlapping trades do not inflate effective sample size.

#### `FR-C05-02` — Meta-Labeling GBDT, Probability Calibration & Fractional Kelly Sizing
- **Shared 64D Input Vector (`state_vec: [f32; 64]`):** Consumes [C04 `BaseSignal`](C04_automated_strategy_discovery.md) + [C06 `RegimeVector`](C06_market_regime_engine.md) + live `#[repr(C, align(128))] TickL5` packed into the exact 64-dimensional `state_vec: [f32; 64]` layout aligned verbatim with [C08](C08_decision_ledger_post_exit_rl.md) `pgvector vector(64)` and Parquet RL trajectories (`[0..31]` C04 features, `[32..39]` C06 regime/shock/GEX context, `[40..47]` L5 OBI/spread/depth, `[48..55]` Black-76 Greeks/IV, `[56..63]` position/margin/time-to-close + strategy 20-trade win-streak z-score).
- **Model & Calibration:** Gradient Boosted Decision Tree (compiled to a flat, zero-allocation Rust array) predicts raw log-odds `z` from `state_vec: [f32; 64]`. Raw `z` is calibrated strictly on out-of-fold purged validation predictions via **Isotonic Regression** (default when `n_val >= 1_000`) or **Platt Scaling** (`p = 1 / (1 + exp(a * z + b))` when `n_val < 1_000`) to yield calibrated win probability `take_trade_prob = p in [0.0, 1.0]`.
- **Calibration, Selectivity & Top-20 Conviction Output (`conviction_bps`):** Model outputs calibrated probability `take_trade_prob = p in [0.0, 1.0]` **conditioned on live market structure + C06 regime (`regime_compat_bps`, `structure_align_bps`)**, serialized as **`conviction_bps` (`0..=10_000`)** feeding `C16` Top-20 conviction ranking per broker. Enforces **Expected Calibration Error `ECE <= 0.04`**, **post-Budget-2026 net-of-cost reward shaping**, and a **high-conviction selectivity floor (`conviction_bps >= 7_500` / `>= 75%` for Top-20 live execution admission)**.
- **Rate-Limit / Churn Penalty in Training & Calibration:** Both GBDT sample weights and CQL/IQL reward shaping penalize excessive order/modify churn (`-lambda_churn * max(0, est_otr - 20.0)` toward the **`20:1` OTR target**, hard cap **`<= 35:1`**) so models prefer high-conviction, low-turnover intraday setups staying well under broker API rate limits (incl. Fyers 3-strike guard).
- **Payoff Odds Ratio (`b`):** `b = clamp(MFE_q75 / max(MAE_q75, 5.0 bps), 0.25, 5.0)` derived from the quantile regressors below (`FR-C05-03`).
- **Entry Filter & Fractional Kelly Formula:**
  - Skip signal (`size_multiplier = 0.0`) if `take_trade_prob < meta_min_prob` (default `0.52`, `[0.40..0.85]`) OR expected edge `p * b - (1.0 - p) <= 0.0`.
  - Otherwise compute conviction multiplier:
    `f = clamp(kelly_frac * (p - (1.0 - p) / b), 0.0, max_mult)`
    where `kelly_frac = 0.25` default (`[0.05..0.50]`) and `max_mult = 1.00` default (`[0.25..1.00]`, strictly clamped `[0.0, 1.0]`).
- **Stage 5 Ablation Lift Gate & Coverage Gate:** Matches [C17 AutoFactory Stage 5](C17_autonomous_alpha_loop.md) verbatim: keep an ML enhancement ONLY IF `enhanced_oos_sharpe >= raw_oos_sharpe + 0.10` **AND** `enhanced_max_dd_bps <= raw_max_dd_bps` **AND** `enhanced_trade_count >= 0.50 * raw_trade_count` (offline standalone screening also requires `min_coverage_ratio >= 0.20` or `>= 200` OOS trades). Failure discards the ML wrapper (`ABLATION_REJECTED_BLOAT`) and retains the simpler raw C04 strategy.

#### `FR-C05-03` — Quantile MAE/MFE Regression & Adaptive Trailing Stop-Loss
- **Pinball-Loss Quantile Regressors:** Four lightweight GBDT models trained with quantile loss `L_q(y, y_hat) = max(q * (y - y_hat), (q - 1) * (y - y_hat))` predict `MAE_q75`, `MAE_q90`, `MFE_q75`, and `MFE_q90` (in basis points of entry price) conditioned on entry features.
- **Dynamic Initial SL & TP:**
  - `sl_dist_ml = min(base_sl_dist_bps, k_mae * MAE_q75)` where `k_mae = 1.10` (`[0.80..1.50]`).
  - `tp_dist_ml = clamp(MFE_q75, 1.20 * sl_dist_ml, base_tp_dist_bps)`.
- **Adaptive Trailing Stop-Loss Formula:** On each bar/tick `t` while position is open with favorable excursion peak `P_peak`:
  - Compute tightening factor `tighten_t = alpha_obi * max(0.0, -s * obi_l5) + alpha_depth * depth_thin_ratio + alpha_gamma * gamma_urgency + alpha_iv * iv_crush_flag` where `alpha_obi = 0.25`, `alpha_depth = 0.20`, `alpha_gamma = 0.20`, `alpha_iv = 0.15` (each `[0.0..0.50]`, capped so `tighten_t <= 0.65`).
  - `trail_dist_t = max(min_trail_dist_bps, base_trail_dist_bps * (1.0 - tighten_t))`.
  - Candidate ML stop price: `ml_sl_t = P_peak - s * round_tick(P_peak * trail_dist_t / 10_000)`.

#### `FR-C05-04` — Microstructure Entry Timing Decision Rules
Given live `#[repr(C, align(128))] TickL5` at entry decision time (`s in {+1, -1}`):
| Execution Style | Exact Trigger Condition | Order Placement & Timer Behavior |
|---|---|---|
| `PASSIVE_TOUCH` | `spread_bps >= 4.0` AND `s * obi_l5 <= 0.25` AND `fill_prob_3s >= 0.65` AND `alpha_decay <= 0.30` | Limit order at touch (`bid_1` buy / `ask_1` sell); arms wait timer `entry_max_wait_ms` |
| `STEP_IN_LIMIT` | `(0.25 < s * obi_l5 <= 0.60 OR fill_prob_3s in [0.35, 0.65))` AND `spread_ticks >= 2` | Limit order 1 tick inside spread (`bid_1 + tick` buy / `ask_1 - tick` sell); arms wait timer |
| `AGGRESSIVE_CROSS` | `s * obi_l5 > 0.60` OR `spread_bps < 1.5` OR `alpha_decay > 0.30` OR `fill_prob_3s < 0.35` | Marketable limit immediately at `ask_1 + max_cross_ticks` (buy) / `bid_1 - max_cross_ticks` (sell) |

- **Max Wait Timer (`entry_max_wait_ms`):** Default `3_000 ms` (`[500..15_000]`). When timer expires with unfilled quantity: if live re-scored `p >= meta_min_prob` AND adverse price move `<= entry_max_chase_bps` (default `8 bps`, `[2..30]`), convert unfilled remainder to `AGGRESSIVE_CROSS`; otherwise cancel remainder (`ABORT_UNFILLED`) and log skipped remainder to C08.

#### `FR-C05-05` — In-Trade Survival/Hazard + Conservative Q-Learning (CQL) Offline RL Controller
- **Survival/Hazard Scorer:** Discrete-time GBDT hazard model outputs `h_t = P(adverse_reversal >= 0.5 * ATR within next 10 bars | open at t, state_vec_64)`.
- **CQL / IQL Offline RL Policy, Contextual Bandits & Exact C08-Aligned Reward Formula:** Trained strictly offline on [C08](C08_decision_ledger_post_exit_rl.md) Unified Weighted Replay Buffer manifests (`rl_replay_manifests` in `m0023`: `LIVE = 1.0`, `PAPER = 0.65`, `JOURNAL_COUNTERFACTUAL = 0.40`, `coverage_pct >= 98.0%`, `skipped_fraction >= 0.05`) using pure-Rust `crates/tf-strategy/src/features.rs` parity (`delta <= 1e-12`). The per-transition reward matches [C08 `FR-C08-05`](C08_decision_ledger_post_exit_rl.md) **verbatim** (including the CVaR tail penalty term):
  `r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps) - 0.30 * cvar_tail_penalty_bps`
  (configured via `rl_lambda_mae = 0.50`, `rl_lambda_regret = 0.25`, `rl_lambda_cvar = 0.30`, where `net_ret_bps` is already net of C02 L5 slippage and C03/C10 statutory charges). Training runs strictly in pure Rust via:
  - **Contextual Bandits (`LinUCB` / Thompson Sampling):** Regime-conditioned strategy/sizing arm selection across C06's 5-regime vector (`LOW_HIGH_VOL_TREND`, `CALM_MEAN_REVERT`, `HIGH_VOL_CHOP`, `CRASH_PANIC`, `EVENT_EXPIRY`) with closed-form Bayesian ridge posterior updates (`O(d^2)` per step, zero GPU required).
  - **`CQL` / `IQL` Discrete Offline RL (`candle-core 0.11.1` + `candle-nn 0.11.1`):** Metal GPU backend on Apple Silicon via C15 / portable CPU on Linux CI (explicitly excluding `burn-tch` and `burn-flex` per [Pillar 4](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)) supporting both **Conservative Q-Learning (`CQL`)** (`L_CQL(theta) = 0.5 * E[(Q_theta(s, a) - (r + gamma * max_{a'} Q_target(s', a')))^2] + alpha_cql * (E_{a~Uniform}[Q_theta(s, a)] - E_{a~Dataset}[Q_theta(s, a)])`, `gamma = 0.98`, `alpha_cql = 1.0`) and **Implicit Q-Learning (`IQL`)** expectile value backup (`tau_iql = 0.70`) avoiding out-of-distribution action queries completely.
  - **Mandatory Promotion Gate Stack (`rl_ope_evaluations` in `m0023`):**
    1. **Doubly-Robust Off-Policy Evaluation (`DR-OPE`) 95% Bootstrap LCB:** `dr_lcb_95 > champion_dr_mean` over `1,000` cluster-bootstrap resamples before advancing to shadow.
    2. **5-Regime Anti-Catastrophic-Forgetting Matrix:** Evaluates challenger vs incumbent independently on all 5 C06 regime buckets; **max `-5%` performance drop** allowed on any single regime bucket (`min_regime_delta >= -0.05`).
    3. **Calibration Gate:** Expected Calibration Error **`ECE <= 0.04`** and non-degraded Brier score vs incumbent.
    4. **Shadow Probation & Instant Rollback:** Mandatory **`20`-day Paper Shadow probation** before C18 TOTP promotion; single-click instant rollback via **`POST /api/v1/rl/rollback/{policy_id}`** reverting cleanly to prior Champion or base C04 rules (`< 100 ms`).
- **Discrete Action Space (6 Actions):**
  1. `Hold`: maintain current position and trailing stop.
  2. `TightenTrail(bps)`: tighten stop distance by `bps in {15, 30, 50}` (`h_t >= 0.60` or CQL argmax).
  3. `TrailToBreakeven`: ratchet stop loss monotonically to entry price plus round-trip statutory/slippage buffer.
  4. `PartialBook(close_bps)`: close `close_bps in {2_500, 3_300, 5_000}` (`25%/33%/50%`) of open lots via C07.
  5. `AddHedge(hedge_delta_bps)`: request C07 protective option/futures hedge.
  6. `EarlyExit`: close full position immediately when `h_t >= 0.80` AND `Q(EarlyExit) - Q(Hold) >= exit_advantage_min` (default `0.05R`, `[0.01..0.25]`).

#### `FR-C05-06` — Hard Non-Bypassable Safety Clamp Equations & C09 `5_000 µs` WAL Timeout Fallback
Every `MlDecision` passes through the pure Rust `apply_safety_clamp` inside [C09 Kernel](C09_unified_deterministic_kernel.md) *before* C07/C16/C03/C02:
- **Sizing Clamp:** `size_final = clamp(ml_decision.size_multiplier, 0.0, min(1.0, c03_c16_max_mult))` (strictly `[0.0, 1.0]`).
- **Long Stop-Loss Clamp (`direction == Side::Buy`):** `sl_final = max(prev_sl_final, signal.base_sl_price, ml_decision.recommended_sl_price)` (strictly non-decreasing; cannot widen).
- **Short Stop-Loss Clamp (`direction == Side::Sell`):** `sl_final = min(prev_sl_final, signal.base_sl_price, ml_decision.recommended_sl_price)` (strictly non-increasing; cannot widen).
- **Direction & Unprompted Entry Lock:** `sign(final_order) == sign(signal.direction)`; C05 has zero API to originate an entry without an active C04 `BaseSignal`.
- **C09 Live `5_000 µs` (`5 ms`) Deterministic WAL Timeout Fallback:** When Live mode calls out-of-process `ml-service` via `KernelCommand::RequestMlInference`, the C09 outer shell enforces a strict `5_000 µs` (`5 ms`) deadline and appends the exact outcome — **`KernelEvent::Timer(MlResponse)`** (if replied `<= 5 ms`) or **`KernelEvent::Timer(MlTimeout)`** (at `5 ms`) — to the binary `TFWL` WAL *before* feeding it back into `step()`. Late replies arriving after `MlTimeout` are deterministically dropped, and `MlTimeout` cleanly falls back to base C04 `BaseSignal` rules (`size_multiplier = 1.0`, `base_sl_price`, `base_tp_price`) so offline WAL replays reproduce the exact same decision bit-for-bit!

#### `FR-C05-07` — Live PSI & Brier Drift Monitoring + Automatic Fallback
- **Population Stability Index (PSI):** Computed over `B = 10` fixed training-quantile bins across rolling `psi_window = 200` live signals (minimum `50` signals before activation; Laplace smoothing floor `eps = 1e-6`):
  `PSI = sum_{i=1..10} (actual_i - expected_i) * ln(actual_i / expected_i)`.
  - `PSI < 0.15`: `HEALTHY` (full `max_mult = 1.0`).
  - `0.15 <= PSI < 0.25`: `WARN` (clamp `max_mult = 0.75`, publish `tf.ml.drift.alert` + C12 P2 alert).
  - `PSI >= 0.25`: `FALLBACK_DEGRADED` (immediately disable ML overlay -> revert to base C04 rules at `size_multiplier = 1.0` or skip if `ml_required = true`, publish `tf.ml.drift.alert` + C12 P1 alert on `tf.alerts.emit.p1`).
- **Brier Score Calibration Monitor:** Computed over rolling `brier_window = 50` closed trades (`o_k in {0, 1}` realized net-of-cost profit, `p_k` predicted win probability):
  `Brier_live = (1 / N) * sum_{k=1..N} (p_k - o_k)^2`.
  - If `Brier_live - Brier_val_baseline >= brier_degrade_delta` (default `+0.05`, `[0.02..0.12]`): immediately trigger `FALLBACK_DEGRADED`, disable ML overlay, revert to base C04 rules, and publish `tf.ml.drift.alert` + C12 P1 alert on `tf.alerts.emit.p1`.

### 2.2 Configurable Parameters Specification
| Config Key | Type | Default | Unit | Valid `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `c05.tb.k_tp` | `f64` | `2.0` | sigma | `[0.5..6.0]` | Scales upper profit barrier in Record mode |
| `c05.tb.k_sl` | `f64` | `1.0` | sigma | `[0.3..3.0]` | Scales lower stop-loss barrier in Record mode |
| `c05.tb.t_max_bars` | `u32` | `60` | bars | `[5..375]` | Hard-truncated at **`15:10 IST` EQ/F&O (`15:05 IST` expiry), `23:00 IST` MCX** — 100% `MIS`, zero CAS |
| `c05.meta.min_prob` | `f32` | `0.52` | prob | `[0.40..0.85]` | `< min_prob` emits `size_multiplier = 0.0` (skip) |
| `c05.meta.kelly_frac` | `f32` | `0.25` | fraction | `[0.05..0.50]` | Scales fractional Kelly formula; never negative |
| `c05.meta.max_mult` | `f32` | `1.00` | mult | `[0.25..1.00]` | Hard ceiling `1.00`; cannot enlarge base risk |
| `c05.meta.min_coverage_ratio` | `f32` | `0.20` | ratio | `[0.10..0.80]` | Rejects overly selective models unless `oos_trades >= 200` |
| `c05.exec.entry_max_wait_ms` | `u32` | `3_000` | ms | `[500..15_000]` | Expiry triggers chase check (`<= 8 bps`) or `ABORT_UNFILLED` |
| `c05.exec.entry_max_chase_bps` | `u16` | `8` | bps | `[2..30]` | Drift `> max_chase_bps` cancels unfilled passive limit |
| `c05.ablation.min_sharpe_lift` | `f32` | `0.10` | Sharpe | `[0.05..0.50]` | Matches C17 Stage 5 (`enhanced_oos_sharpe >= raw + 0.10` AND `enhanced_max_dd_bps <= raw_max_dd_bps`) |
| `c05.rl.alpha_cql` | `f32` | `1.0` | weight | `[0.1..10.0]` | Controls CQL out-of-distribution conservatism penalty |
| `c05.rl.lambda_mae` | `f32` | `0.50` | weight | `[0.00..5.00]` | Matches C08 `c08.rl_lambda_mae = 0.50` in `r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps)` |
| `c05.rl.lambda_regret` | `f32` | `0.25` | weight | `[0.00..5.00]` | Matches C08 `c08.rl_lambda_regret = 0.25` applied strictly to `max(0, regret_bps)` |
| `c05.rl.min_coverage_pct` | `f32` | `98.0` | percent | `[80.0..100.0]` | Matches C08 `c08.rl_min_coverage_pct = 98.0`; episodes below threshold excluded from CQL training |
| `c05.drift.psi_warn` | `f32` | `0.15` | PSI | `[0.08..0.22]` | Clamps `max_mult` to `0.75` + fires C12 P2 alert |
| `c05.drift.psi_fallback` | `f32` | `0.25` | PSI | `[0.18..0.40]` | Auto-transitions to `FallbackDegraded` + `tf.ml.drift.alert` & `tf.alerts.emit.p1` |
| `c05.drift.brier_degrade_delta` | `f32` | `0.05` | Brier | `[0.02..0.12]` | `Brier_live - Brier_val >= delta` triggers auto-fallback + `tf.alerts.emit.p1` |
| `c05.runtime.inference_timeout_us` | `u32` | `5_000` | µs | `[500..10_000]` | C09 records `KernelEvent::Timer(MlTimeout)` in WAL and falls back cleanly to base C04 |

### 2.3 Non-Functional Requirements (`NFR-C05-*`)
| Metric | Exact Target | Measurement Method |
|---|---|---|
| Live single-signal inference latency | `< 1.0 ms` p99 (`< 250 µs` GBDT) | Prometheus histogram `tf_c05_inference_duration_us` |
| Train/serve feature parity | `100%` identical (`delta <= 1e-12`) | Golden 10,000-tick parity suite comparing Record vs Live |
| Metal vs CPU prediction parity | `abs(p_metal - p_cpu) < 1e-4` | C15 cross-backend parity CI test |
| Artifact integrity | `100%` BLAKE3-256 (`blake3 1.8.9`) `ml_model_hash` verified | Checked on load against C18 signed certificate |

---

## 3. Out of Scope

| Responsibility | Owning Component | Boundary Contract |
|---|---|---|
| Generating primary directional entry signals | [C04 Strategy Discovery](C04_automated_strategy_discovery.md) | C05 never enters trades without a C04 signal |
| Multi-strategy portfolio regime routing & correlation caps | [C06 Regime Engine](C06_market_regime_engine.md) | C05 consumes `RegimeVector`; C06 allocates across `(C04 x C05)` |
| Executing pyramiding, scale-out ladders, and option rolls | [C07 Position Mgmt](C07_position_management.md) | C05 emits `PartialBook`/`AddHedge`/`TightenTrail`; C07 executes playbooks |
| Capturing counterfactuals and building offline RL datasets | [C08 Decision Ledger & RL](C08_decision_ledger_post_exit_rl.md) | C08 exports Parquet RL trajectories; C05 trains on them |
| Hard SPAN margin, F&O ban, and user loss caps | [C03 RMS](C03_indian_rms_span_charges.md) & [C16 Constraints](C16_user_constraints_policy_engine.md) | Enforce strictest-wins caps downstream of C05 |
| Promoting a Challenger model to live Champion | [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md) | Requires human TOTP approval & hash-pinned Ed25519 cert |

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Precondition | Exact Startup / Runtime Verification | Exact Deterministic Fallback if Violated |
|---|---|---|---|
| `PRE-C05-01` | Training datasets come strictly from C09 Record mode | Verify `dataset_origin == 'C09_RECORD_L5'`, `dataset_snapshot_hash` in metadata header, and fail-closed **`C23::MODEL_TRAINING == PASS`** ([C23 Data Analytics](C23_data_analytics_and_readiness.md): `>= 95%` real provenance, `>= 3` regimes, `0` `Float16` saturation clips) | Abort training job with `TrainError::UnverifiedDatasetOrigin` (or `ReadinessGateBlocked`) |
| `PRE-C05-02` | Loaded model binary matches C18 `ml_model_hash` | Compute BLAKE3-256 (`blake3 1.8.9`) of compiled `FlatTreeNode` GBDT / `candle` Safetensors weights at startup and compare byte-for-byte with C18 cert | Refuse to load binary; revert to last verified Champion or base C04 + fire C12 P0 alert |
| `PRE-C05-03` | Feature schema hash matches compiled C04 strategy | Compare `model.feature_schema_hash == strategy.feature_schema_hash` on attach | Block attach with `MlAttachError::SchemaMismatch`; run base C04 rules |
| `PRE-C05-04` | Calibration curves strictly monotonic in `[0.0, 1.0]` | Assert isotonic knot array sorted non-decreasing and bounded `[0.0, 1.0]` at load | Reject corrupted artifact; fall back to base C04 + C12 P1 alert |
| `PRE-C05-05` | Offline RL dataset meets C08 coverage & skipped-signal stratification invariants | Verify `coverage_pct >= 98.0%`, `skipped_fraction >= 0.05` (`>= 5%` stratified skipped signals), and 64D `state_vec: [f32; 64]` schema in C08 Parquet manifest | Block CQL RL training; allow GBDT Meta-Labeling only |
| `PRE-C05-06` | `ml-service` inference loop stays non-blocking on P-core with deterministic WAL fallback | C09 outer shell enforces `inference_timeout_us = 5_000` (`5 ms`) and logs `KernelEvent::Timer(MlResponse \| MlTimeout)` in binary `TFWL` WAL before `step()` | On `MlTimeout`, bypass ML for that tick and execute base C04 `BaseSignal` rule (or skip if `ml_required = true`) |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All v1 functional requirements (`FR-C05-01` through `FR-C05-07`), exact Triple-Barrier labeling, Meta-Labeling calibration (`ECE <= 0.04` + Brier gate) + fractional Kelly sizing, Quantile MAE/MFE + adaptive trailing SL, microstructure entry timing, Survival/Hazard + pure-Rust Contextual Bandits (`LinUCB` / Thompson sampling) + `CQL`/`IQL` Offline RL with `-0.30 * cvar_tail_penalty_bps`, **DR-OPE 95% bootstrap LCB**, **5-regime anti-catastrophic-forgetting matrix** (max `-5%` drop), `20`-day Paper Shadow probation, instant rollback (`POST /api/v1/rl/rollback/{policy_id}`), hard safety clamps, and PSI/Brier auto-fallback are **100% specified in v1 with zero omissions**.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Online Mid-Session Weight Updates (Online SGD/RL):** Permanently excluded from live sessions for determinism and safety (`ADR-C05-04`). Retraining runs strictly offline via C11 Lane 3 weekend DAGs and promotes via DR-OPE + 5-regime gate + 20-day shadow probation + C18 TOTP.
- **Tick-Level LLM Trade Scoring:** Permanently excluded due to latency and non-determinism.
- **Pure-Rust Neural Encoder Extension (`ModelBackend::CandleMetal`):** Included in v1 via `candle-core 0.11.1` + `candle-nn 0.11.1` Safetensors graphs under the identical `MlInferenceEngine` trait (`< 1.0 ms` p99, `< 1e-4` Metal/CPU parity; `ort`/`ONNX`/`burn-tch`/`burn-flex` permanently banned in `deny.toml`).

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates & Modules
- `crates/tf-ml/src/lib.rs` — `MlDecision`, `ExecStyle`, `LifecycleAction`, `SafetyClamp`, `DriftState`, `ModelManifest`.
- `crates/tf-ml/src/gbdt_fast.rs` — Zero-allocation compiled tree ensemble evaluator (`< 250 µs` p99 inside C09).
- `crates/tf-ml/src/drift.rs` — Rolling PSI (10-bin) and Brier Score monitors emitting Prometheus metrics.
- `services/ml-service/src/train/` — `triple_barrier.rs`, `meta_gbdt.rs`, `quantile_mae_mfe.rs`, `survival_hazard.rs`, `cql_offline_rl.rs` (Metal GPU via C15 `ComputeBackend`).
- `services/ml-service/src/serve/` — Model registry loader, BLAKE3-256 verifier, Champion/Challenger shadow router, gRPC/in-process FFI bridge.

### 6.2 Exact Rust Structs, Enums & Traits
```rust
use tf_core::{Price, Side, TickL5};
use tf_regime::RegimeVector;
use tf_strategy::BaseSignal;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecStyle { PassiveTouch, StepInLimit, AggressiveCross }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LifecycleAction {
    Hold,
    TightenTrail { tighten_bps: u16 },
    TrailToBreakeven,
    PartialBook { close_bps: u16 },
    AddHedge { hedge_delta_bps: u16 },
    EarlyExit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelHealth { Healthy, WarnPsi, FallbackDegraded }

/// Canonical ML decision emitted by C05 from (BaseSignal + RegimeVector + TickL5) -> C09/C07.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MlDecision {
    pub ml_model_hash: [u8; 32],
    pub health: ModelHealth,
    pub take_trade_prob: f32,           // Calibrated win probability in [0.0, 1.0]
    pub payoff_ratio_b: f32,            // Bounded [0.25, 5.0]
    pub size_multiplier: f32,           // Strictly clamped [0.0, 1.0]
    pub pred_mae_bps: f32,              // Quantile MAE_q75 (maps to C08 ml_pred_mae_bps)
    pub pred_mfe_bps: f32,              // Quantile MFE_q75 (maps to C08 ml_pred_mfe_bps)
    pub pred_mae_q90_bps: f32,
    pub pred_mfe_q90_bps: f32,
    pub recommended_sl_price: Price,    // Fixed-point i64 * 10_000
    pub recommended_tp_price: Price,    // Fixed-point i64 * 10_000
    pub exec_style: ExecStyle,
    pub entry_max_wait_ms: u32,
    pub hazard_prob: f32,
    pub lifecycle_action: LifecycleAction,
}

/// Assembles the shared 64-dimensional causal state_vec matching C04 & C08 pgvector vector(64) / Parquet RL.
pub fn build_state_vec_64(
    signal: &BaseSignal,
    regime: &RegimeVector,
    pos_margin_slots: &[f32; 8],
) -> [f32; 64] {
    let mut state_vec = signal.feature_vec;             // [0..31] C04, [40..47] L5, [48..55] Greeks
    state_vec[32..40].copy_from_slice(&regime.to_state_slots()); // [32..39] C06 RegimeVector context
    state_vec[56..64].copy_from_slice(pos_margin_slots);         // [56..63] C07/C03/C09 live context
    state_vec
}

pub fn apply_safety_clamp(
    raw: &MlDecision,
    signal: &BaseSignal,
    prev_sl_price: Price,
    c03_c16_max_mult: f32,
) -> ClampedMlDecision {
    let size_final = raw.size_multiplier.clamp(0.0, c03_c16_max_mult.min(1.0));
    let sl_final = match signal.direction {
        Side::Buy  => Price(prev_sl_price.0.max(signal.base_sl_price.0).max(raw.recommended_sl_price.0)),
        Side::Sell => Price(prev_sl_price.0.min(signal.base_sl_price.0).min(raw.recommended_sl_price.0)),
    };
    ClampedMlDecision {
        size_final,
        sl_final,
        tp_final: raw.recommended_tp_price,
        exec_style: raw.exec_style,
        action: raw.lifecycle_action,
    }
}
```

### 6.3 Exact PostgreSQL 17 DDL + Valkey / NATS / Parquet Contracts
```sql
CREATE TABLE ml_models (
    ml_model_hash         BYTEA PRIMARY KEY CHECK (octet_length(ml_model_hash) = 32),
    strategy_id           UUID NOT NULL REFERENCES strategy_catalog(strategy_id),
    model_family          TEXT NOT NULL CHECK (model_family IN ('META_GBDT', 'QUANTILE_MAE_MFE', 'EXEC_TIMING', 'SURVIVAL_CQL')),
    role                  TEXT NOT NULL CHECK (role IN ('TRAINING', 'CHALLENGER', 'CHAMPION', 'FALLBACK_DEGRADED', 'RETIRED')),
    feature_schema_hash   BYTEA NOT NULL CHECK (octet_length(feature_schema_hash) = 32),
    dataset_snapshot_hash BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    val_brier_baseline    DOUBLE PRECISION NOT NULL,
    val_pr_auc            DOUBLE PRECISION NOT NULL,
    oos_sharpe_lift       DOUBLE PRECISION NOT NULL,
    calibration_spec      JSONB NOT NULL,
    artifact_uri          TEXT NOT NULL,
    created_at            TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX idx_one_champion_per_strat_family
    ON ml_models (strategy_id, model_family) WHERE role = 'CHAMPION';

CREATE TABLE ml_drift_metrics (
    ts                    TIMESTAMPTZ NOT NULL,
    ml_model_hash         BYTEA NOT NULL REFERENCES ml_models(ml_model_hash),
    window_signals        INTEGER NOT NULL,
    psi                   DOUBLE PRECISION NOT NULL,
    brier_live            DOUBLE PRECISION NOT NULL,
    brier_delta           DOUBLE PRECISION NOT NULL,
    health_state          TEXT NOT NULL CHECK (health_state IN ('HEALTHY', 'WARN_PSI', 'FALLBACK_DEGRADED')),
    PRIMARY KEY (ts, ml_model_hash)
);

CREATE TABLE ml_shadow_comparisons (
    comparison_id         UUID PRIMARY KEY,
    strategy_id           UUID NOT NULL,
    champion_hash         BYTEA NOT NULL REFERENCES ml_models(ml_model_hash),
    challenger_hash       BYTEA NOT NULL REFERENCES ml_models(ml_model_hash),
    shadow_days           INTEGER NOT NULL,
    shadow_trades         INTEGER NOT NULL,
    champion_net_paise    BIGINT NOT NULL,
    challenger_net_paise  BIGINT NOT NULL,
    p_value_diff          DOUBLE PRECISION NOT NULL,
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT now()
);
```
- **Valkey Keys (`tf:c05:*`):** `tf:c05:health:{strategy_id}` (Hash: `state`, `psi`, `brier_delta`, `updated_ts`, no TTL — updated every 60s); `tf:c05:active_champion:{strategy_id}` (32-byte hash).
- **NATS JetStream Subjects (`tf.*`):** Consumes `tf.ticks.l5.*`, `tf.regime.state`, `tf.ledger.events` (realized trade outcomes for rolling Brier), `tf.certs.updated`; publishes `tf.ml.drift.alert`, `tf.ml.shadow.decision`, `tf.alerts.emit.p1` (PSI `>= 0.25`, Brier delta `>= +0.05`, or timeout outage), and `tf.alerts.emit.p0` (BLAKE3-256 tamper).
- **Parquet Layout (C13 Gold / C08 RL):** `gold/c05_training/strategy={UUID}/snapshot={HASH}/triple_barrier.parquet` and C08 `gold/rl_trajectories/date=YYYY-MM-DD/strategy_id={strategy_id}/part-{uuid}.parquet` (Zstd level 3, `state_vec: FixedSizeList<Float32, 64>`, `coverage_pct >= 98.0%`, `>= 5%` stratified skipped signals).

### 6.4 Exact Internal & OpenAPI 3.1 Interfaces
- **Internal Rust Trait (`crates/tf-ml`):**
  - `MlRuntime::score_entry(&self, signal: &BaseSignal, regime: &RegimeVector, tick: &TickL5) -> Result<MlDecision, MlError>`
  - `MlRuntime::score_open_position(&self, pos: &ManagedPosition, state_vec: &[f32; 64], regime: &RegimeVector, tick: &TickL5) -> Result<MlDecision, MlError>`
- **REST / OpenAPI 3.1 (`api-gateway` -> `ml-service`):**
  - `GET /api/v1/ml/models/{strategy_id}` — List Champion, Challenger, and Retired models with calibration & lift scorecards.
  - `GET /api/v1/ml/drift/{ml_model_hash}` — Return rolling PSI bin breakdown, live Brier vs baseline, and current `ModelHealth`.
  - `POST /api/v1/ml/models/{ml_model_hash}/clear-fallback` — Operator TOTP-authenticated reset after reviewing drift cause (logged in `app-audit`).

### 6.5 Cross-Cluster Integration & Handshake Matrix
| Direction | Peer Component | Exact Struct / Trait / NATS / Valkey / SQL Handshake | Failure-Propagation & Fallback Behavior |
|---|---|---|---|
| **Upstream Producer** | [C04 Strategy Discovery](C04_automated_strategy_discovery.md) | Consumes `BaseSignal { strategy_id, strategy_ir_hash, instrument_key, direction, payoff_template, base_sl_price, base_tp_price, feature_vec: [f32; 64], as_of_ts_ns }` | `feature_schema_hash` mismatch blocks model attach (`MlAttachError::SchemaMismatch`) and runs clean base C04 rules |
| **Upstream Producer** | [C06 Market Regime Engine](C06_market_regime_engine.md) | Consumes `RegimeVector` (`macro_probs[6]`, `intraday_probs[4]`, GEX, `calendar_flags`, `changepoint_prob`) via in-process C09 & `tf.regime.state` into `state_vec[32..39]` | Missing/stale macro slot marginalized cleanly; `unknown_tail_flag` or `DrainOnly`/`HaltedHedge` caps or blocks entries downstream |
| **Upstream Producer** | [C01 Broker Gateway](C01_broker_gateway_market_data.md) | Consumes `#[repr(C, align(128))] TickL5` (`tf.ticks.l5.*`) for `ExecStyle` microstructure timing and adaptive trailing SL | Partial/crossed L5 tick disables `PassiveTouch`/`StepInLimit` and clamps safely to base C04 rules |
| **Bidirectional** | [C08 Decision Ledger & RL](C08_decision_ledger_post_exit_rl.md) | Consumes `gold/rl_trajectories/...` (`state_vec: [f32; 64]`, `coverage_pct >= 98.0%`, `>= 5%` skipped signals, exact reward `r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps)`) + `tf.ledger.events` (Brier); logs `ml_model_hash`, `ml_prob_bps`, `ml_pred_mae_bps`, `ml_pred_mfe_bps`, `ML_FILTER_REJECT` | Missing `>= 5%` skipped signals or `< 98.0%` coverage blocks CQL RL training while preserving GBDT Meta-Labeling |
| **Upstream Producer** | [C15 Apple Silicon Compute](C15_apple_silicon_compute_engine.md) | Uses `ComputeBackend::train_step_metal` / `infer_batch` during offline training & cross-backend parity check (`abs(p_metal - p_cpu) < 1e-4`); tile/batch caps adapt automatically via single-host **`host_probe`** (`MetalBackend` on macOS, `CpuSimdBackend` on Linux cloud VM — works on M2 Air, M4 Pro, M5 Max, or any unknown host) with **identical numerical accuracy and trained model quality** | Parity violation blocks promotion to `ChallengerShadow`; live hot path uses deterministic in-process Rust GBDT (`< 250 µs`); zero multi-Mac LAN assumption |
| **Upstream Producer** | [C22 Instrument Screener](C22_autonomous_instrument_screener.md) | Training/evaluation universe sourced strictly from C22 `ActiveUniverseSnapshot` (**Top-20 active intraday `MIS` candidates per broker, `<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX**; excluding `PCA`/`T2T`/`ASM`/`GSM` & MCX agri) | Pins snapshot hash into training manifest so ML models train only on capital-feasible, liquid intraday `MIS` instruments across the 3 segment-locked brokers |
| **Downstream Consumer** | [C09 Unified Kernel](C09_unified_deterministic_kernel.md) | Invokes `score_entry` / `score_open_position` at Step 6, runs `apply_safety_clamp`, and enforces `5_000 µs` (`5 ms`) live timeout via `KernelEvent::Timer(MlResponse \| MlTimeout)` in binary `TFWL` WAL | `MlTimeout`, crash, or non-finite feature reverts tick to base C04 `BaseSignal` (`size_multiplier = 1.0`, `base_sl_price`) bit-identically in replay |
| **Downstream Consumer** | [C07 Position Management](C07_position_management.md) | Consumes clamped `MlDecision` (`take_trade_prob`, `size_multiplier`, `recommended_sl_price`, `recommended_tp_price`, `lifecycle_action`) for pyramid confirmation (`P_cont >= 0.58`), core-runner trailing SL, `PartialBook`, and `AddHedge` | On `FallbackDegraded`, C07 disables ML-confirmed pyramids and manages open positions strictly on base C04/House-Money stops |
| **Downstream Consumer** | [C17 AutoFactory](C17_autonomous_alpha_loop.md) & [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md) | C17 Stage 5 enforces exact Ablation Lift Gate (`enhanced_oos_sharpe >= raw_oos_sharpe + 0.10` AND `enhanced_max_dd_bps <= raw_max_dd_bps` AND `enhanced_trade_count >= 0.50 * raw_trade_count`); C18 pins 32B `ml_model_hash` into Ed25519 `PromotionCert` | Failed ablation reverts to raw C04 (`ABLATION_REJECTED_BLOAT`); any 1-byte hash tamper blocks load + fires `tf.alerts.emit.p0` |
| **Downstream Consumer** | [C12 Notification & Alerting](C12_notification_alerting_engine.md) | Publishes `tf.ml.drift.alert`, `tf.ml.shadow.decision`, `tf.alerts.emit.p1` (PSI `>= 0.25` / Brier `>= +0.05` / timeout), and `tf.alerts.emit.p0` (hash tamper) | `FallbackDegraded` remains latched until operator TOTP-authenticated `/clear-fallback` reset |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

#### Annotated Crate & Service File Tree (`#![forbid(unsafe_code)]`)
```text
crates/tf-ml/
├── Cargo.toml                         # [lints] workspace = true; training deps gated under feature = "train"
└── src/
    ├── lib.rs                         # MlDecision, ExecStyle, LifecycleAction, ModelHealth, build_state_vec_64
    ├── gbdt_fast.rs                   # 16-byte #[repr(C, align(16))] FlatTreeNode compiler & zero-alloc evaluator (< 120-250 us)
    ├── clamp.rs                       # Non-bypassable apply_safety_clamp (size in [0, 1], monotonic non-widening SL)
    ├── drift.rs                       # 10-bin Laplace-smoothed PSI + 50-trade rolling Brier monitor + Valkey state emitter
    ├── triple_barrier.rs              # Deterministic C09 Record-mode Triple-Barrier labeler & concurrency weights
    └── cql.rs                         # 64 -> 128 -> 128 -> 6 discrete CQL MLP inference & reward validation

services/ml-service/
├── Cargo.toml                         # Wraps app-ml + tf-ml(train) + forust-ml + candle-core/nn + ndarray 0.17
└── src/
    ├── main.rs                        # Native macOS com.truefill.ml-service (:3001) / Linux Docker truefill-ml-service
    ├── train/
    │   ├── meta_gbdt.rs               # forust-ml 0.8.1 histogram GBDT -> FlatTreeNode JSON/binary export + Isotonic/Platt
    │   ├── quantile_mae_mfe.rs        # Pinball-loss MAE_q75/q90 & MFE_q75/q90 forust-ml regressors
    │   ├── survival_hazard.rs         # Custom 120-line partial-likelihood survival objective on forust-ml or candle-nn head
    │   └── cql_offline_rl.rs          # candle-core/nn Metal CQL trainer (< 400 ms / 1M-row epoch, CPU parity < 1e-4)
    └── serve/
        ├── registry.rs                # BLAKE3-256 artifact verifier against C18 ml_model_hash + atomic swap
        └── shadow_server.rs           # 5_000 us bounded remote inference & async E-core Challenger shadow scorer
```

#### Explicit Pure-Rust GBDT & Metal/Neural CQL Reconciliation ([Pillar 4](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md))
TrueFill executes **zero Python** across training, calibration, and live serving by pairing two `deny.toml`-verified pure-Rust engines and explicitly banning broken Burn backends:
1. **Pure-Rust GBDT (`forust-ml 0.8.1` -> `16B` `FlatTreeNode` Evaluator in `crates/tf-ml`):**
   - `forust-ml 0.8.1` (`MIT`, `deny.toml`-verified) trains histogram-binned Meta-Labeling, Quantile MAE/MFE (pinball loss), and Entry-Timing GBDTs with L1/L2 regularization, missing-value handling, and monotonic constraints. (For discrete-time survival hazard, C05 uses a closed-form 120-line partial-likelihood gradient/Hessian over `forust-ml`'s objective trait or a `candle-nn` survival MLP head.)
   - Exported trees compile into contiguous 16-byte `#[repr(C, align(16))] FlatTreeNode` arrays (`split_value: f32`, `left_child: u32`, `right_child: u32`, `feature_idx: u16`, `missing_goes_left: u8`, `_pad: u8`). A full `500`-tree depth-6 ensemble (`~28,000` nodes) occupies **`~448 KiB`** — fitting **100% inside Apple Silicon P-Core L2 cache (`16 MiB`)** — and evaluates `3,000` contiguous branches in **`~40–120 µs` (`< 250 µs` p99 budget)** with `0` heap allocations inside `tf-trading-engine`.
2. **Pure-Rust Metal / Neural CQL Offline RL (`candle-core 0.11.1` + `candle-nn 0.11.1` + `ndarray 0.17`):**
   - Uses `candle-core 0.11.1` + `candle-nn 0.11.1` (`MIT OR Apache-2.0`, `metal` feature on macOS ARM64, pure CPU on Linux CI) paired with scaffold-pinned `ndarray 0.17` (`MIT OR Apache-2.0`) to train compact `64 -> 128 -> 128 -> 6` CQL MLPs over C08 Parquet trajectories (`< 400 ms` per 1M-row epoch on M-series Metal GPU; mandatory `abs(p_metal - p_cpu) < 1e-4` parity gate).
   - **Explicit `deny.toml` Ban on `burn-tch`, `burn-flex`, `gemm-f16`, `ort` & `pyo3`:** Grounded inspection of `rust-app-scaffold v1.2.3/Cargo.toml` proved `burn-tensor -> burn-tch -> zip 0.6.6` (security advisory & NCL `.spn.zip` conflict plus `libtorch` C++ friction) and `burn-flex -> gemm-f16` (ARM64 inline-asm build failure on Apple Silicon). Together with `ort` (no ONNX C++ runtime; pure-Rust stack uses `forust-ml 0.8.1` + `candle-core 0.11.1`/`candle-nn 0.11.1`), `pyo3`, and `openssl-sys`, all are permanently denied in `deny.toml` (`[bans.deny]`) per [Pillar 4](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md).
- **Scaffold Crate Reuse:** Wraps scaffold's `app-ml` (shared model health/lifecycle DTOs and `ndarray 0.17`), extends `services/ml-service` cleanly, uses `app-jobs` (C11 fenced `CheckpointCursor::C05Training` checkpointing every fold/epoch into `_staging/ml/`), `app-pools` (`tf_autofactory_role` for training; `tf_live_role` read-only model metadata in engine), `app-audit` (TOTP `/clear-fallback` log), `app-telemetry` (`tf_c05_*` Prometheus metrics), and `app-migrations` (`m0014_tf_c04_strategy_and_c05_ml.rs` at `FACTORY_ANCHOR:migration_mods` / `migration_list`).
- **`crates/arch-tests` Enforcement:** `ARCH-01` bans ambient time/RNG/HashMap/I/O inside `crates/tf-ml/src/{gbdt_fast,clamp,drift}`; `ARCH-02` enforces `#![forbid(unsafe_code)]`; `ARCH-12` enforces `cargo deny check` (blocking `burn-tch`, `burn-flex`, `gemm-f16`, `ort`, `pyo3`, `openssl-sys`).
- **Hybrid Runtime Overlay (`compose.native.yaml`):** On macOS Apple Silicon, native `com.truefill.ml-service` binds `127.0.0.1:3001` with Metal GPU + E-Core QoS while Docker `truefill-ml-service` is parked under `profiles: ["linux-ml-only"]` for Linux CI and VPS parity.
- **Scaffold Lifecycle & Hygiene:** `crates/tf-ml` and `services/ml-service` set `publish = false` (`S1`); `tf-ml-service` and `tf-trading-engine` boot via `app_config::bootstrap_service_config`, flush/drain on `app_http::shutdown_signal`, and wrap async training/shadow tasks with `tracing::Instrument`.
- **Deep Math & Implementation Plan:** [C05 / C06 / C07 Sub-Spec](subspecs/C05_C06_C07_ml_regime_position_math.md) | [Phase 4 — C05 ML, C06 Regime & C17 AutoFactory](../implementation_plan/phase4/P4_f1_f2_c05_strategy_ml.md) (`tf-p4-f1..f2`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Sub-ms Inference, Safety Clamp & Drift Fallback Pipeline
```mermaid
flowchart LR
  C04["C04 BaseSignal + C06 RegimeVector\n+ Live TickL5 Snapshot"] --> FEAT["Shared 64D state_vec[f32; 64]\n(100% Train/Serve Parity w/ C08)"]
  FEAT --> DRIFT{"Model Health & 5_000 us WAL Check\nPSI < 0.25 & Brier Delta < +0.05"}
  DRIFT -->|"Drifted / MlTimeout / Hash Err"| BASE["Safe Fallback:\nBase C04 Rules (Size 1.0x)\n+ tf.ml.drift.alert / tf.alerts.emit.p1"]
  DRIFT -->|"Healthy / Warn (MlResponse)"| INF["In-Process ML Scoring (< 1 ms)\nMeta GBDT + Fractional Kelly\nQuantile MAE/MFE + Exec + CQL RL"]
  INF --> CLAMP["Hard apply_safety_clamp (C09)\nsl_final = max/min(base_sl_price, ml)\nsize_multiplier in [0.0, 1.0]"]
  CLAMP --> C09["C09 Kernel -> C07/C16/C03/C02\n(Execute or Skip + Log C08)"]
  C08["C08 Parquet RL Store\n(coverage >= 98%, >= 5% Skips\nr = net_ret - 0.5*mae - 0.25*max(0,regret))"] -. "Nightly/Weekly Offline Retrain\n(C11 Lane 3 + C15 Metal)" .-> TRN["Purged WFO + C17 Stage 5 Ablation\n(Sharpe >= +0.10 & DD <= Raw)"]
  TRN -. "Beats Champion +\nC18 Human TOTP Gate" .-> INF

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ml fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef risk fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef safe fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef exec fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d

  class C04,FEAT in
  class INF,TRN,C08 ml
  class DRIFT,CLAMP risk
  class BASE safe
  class C09 exec
```

### 7.2 Model Lifecycle State Machine
```mermaid
stateDiagram-v2
  [*] --> Training
  Training --> Evaluated : Purged WFO + C02 L5 Backtest
  Evaluated --> Rejected : No net lift / Coverage < 20% / Parity fail
  Evaluated --> ChallengerShadow : Beats baseline net of costs
  ChallengerShadow --> Rejected : Underperforms Champion in shadow
  ChallengerShadow --> PendingGate : Min shadow days & trades passed
  PendingGate --> Champion : C18 human approves hash-pinned cert
  Champion --> WarnPsi : 0.15 <= PSI < 0.25 (size cap 0.75x)
  WarnPsi --> Champion : PSI < 0.12 for 2 consecutive windows
  WarnPsi --> FallbackDegraded : PSI >= 0.25 or Brier delta >= +0.05
  Champion --> FallbackDegraded : PSI >= 0.25 or Brier >= +0.05 or Hash err
  FallbackDegraded --> Champion : Operator TOTP clear after root-cause check
  Champion --> Retired : Superseded by new Champion or C18 retire
  Rejected --> [*]
  Retired --> [*]

  classDef ok fill:#dcfce7,stroke:#15803d,color:#14532d
  classDef ml fill:#f3e8ff,stroke:#7e22ce,color:#581c87
  classDef warn fill:#fef3c7,stroke:#b45309,color:#78350f
  classDef bad fill:#ffe4e6,stroke:#be123c,color:#881337

  class Champion ok
  class Training,Evaluated,ChallengerShadow,PendingGate ml
  class WarnPsi warn
  class FallbackDegraded,Rejected,Retired bad
```

### 7.3 Microstructure Entry Timing & Wait-Timer Sequence
```mermaid
sequenceDiagram
  autonumber
  participant C09 as C09 Kernel
  participant C05 as C05 ML Runtime
  participant C02 as C02 OMS
  participant C08 as C08 Ledger

  rect rgb(243, 232, 255)
    C09->>C05: score_entry(BaseSignal, RegimeVector, TickL5) [5_000 us WAL deadline]
    C05-->>C09: KernelEvent::Timer(MlResponse -> MlDecision) or Timer(MlTimeout -> C04 base)
  end
  rect rgb(254, 243, 199)
    C09->>C09: apply_safety_clamp(size_multiplier in [0.0, 1.0], sl_final >= base_sl_price)
    C09->>C02: Place Limit @ bid_1 (start 3000ms timer)
  end
  alt Filled Within 3000 ms
    rect rgb(220, 252, 231)
      C02-->>C09: Full Fill (zero spread crossing paid)
      C09->>C08: Log Entry + Positive Execution Alpha
    end
  else Timer Expires (3000 ms) With Partial / Unfilled Qty
    rect rgb(219, 234, 254)
      C09->>C05: Re-check live prob & drift vs max_chase_bps (8 bps)
      C05-->>C09: Chase OK -> AGGRESSIVE_CROSS OR Drift > 8bps -> ABORT_UNFILLED
      C09->>C02: Cross Remainder OR Cancel Unfilled
      C09->>C08: Log Final Fill / Skipped Remainder
    end
  end
```

### 7.4 State Transition Guard Table
| From State | To State | Exact Guard Condition | Side Effect & Audit Target |
|---|---|---|---|
| `Training` | `Evaluated` | Purged WFO complete AND Metal/CPU parity delta `< 1e-4` | Compute `val_brier_baseline`, `oos_sharpe_lift`, `coverage_ratio` |
| `Evaluated` | `ChallengerShadow` | C17 Stage 5 Ablation Gate: `enhanced_oos_sharpe >= raw_oos_sharpe + 0.10` AND `enhanced_max_dd_bps <= raw_max_dd_bps` AND `enhanced_trade_count >= 0.50 * raw_trade_count` | Attach silently in C09 shadow slot (`0` capital); publish `tf.ml.shadow.decision` |
| `ChallengerShadow` | `PendingGate` | `shadow_days >= 10` (`15` under C17 AutoFactory) AND `shadow_trades >= 30` AND `challenger_net > champion_net` | Open C18 approval request with 32-byte `ml_model_hash` |
| `PendingGate` | `Champion` | Valid OpenBao Ed25519 C18 Promotion Certificate signed with TOTP | Atomic hot-swap on next flat boundary; log `app-audit` |
| `Champion` | `WarnPsi` | `0.15 <= PSI < 0.25` over `>= 50` signals | Clamp `max_mult = 0.75`; publish `tf.ml.drift.alert` + C12 P2 alert |
| `Champion` / `WarnPsi` | `FallbackDegraded` | `PSI >= 0.25` OR `Brier_live - Brier_val >= 0.05` OR BLAKE3-256 mismatch | Disable ML overlay; run base C04 rules; publish `tf.ml.drift.alert` + `tf.alerts.emit.p1` (`p0` on hash err) |
| `FallbackDegraded` | `Champion` | Operator TOTP confirmation after drift investigation + clean re-check | Restore `Champion` active flag; log `app-audit` |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Edge Case & Failure Mode Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C05-01` | `ml-service` crashes or exceeds `5_000 µs` (`5 ms`) inference timeout | C09 outer shell deadline fires and records `KernelEvent::Timer(MlTimeout)` in binary `TFWL` WAL | Bypass ML deterministically for that tick; execute base C04 `BaseSignal` rule (or skip if `ml_required = true`); drop any late reply | Auto-restart `ml-service` supervisor + `tf.alerts.emit.p1`; Owner: `ml-service`/C09 |
| `EC-C05-02` | Corrupted model outputs `size_multiplier = 3.5` or widens SL | Hard `apply_safety_clamp` check triggers anomaly counter | Clamp `size_final <= 1.0`, `sl_final = max/min(base_sl, ml_sl)` | Increment `tf_c05_clamp_override_total`; alert P2 if `> 5/day`; Owner: C09/C05 |
| `EC-C05-03` | Silent covariate drift after exchange tick-size or VIX shift | Rolling 10-bin `PSI >= 0.25` over `window_signals >= 50` | Auto-transition to `FallbackDegraded`, disable ML overlay, fire C12 P1 | Trigger C11 Lane 3 retrain on fresh C08/C13 data; Owner: C05/C17 |
| `EC-C05-04` | Probabilities remain well-ordered but become overconfident | Rolling 50-trade `Brier_live - Brier_val >= +0.05` | Auto-transition to `FallbackDegraded`, drop ML overlay, fire C12 P1 | Recalibrate isotonic/Platt layer offline; Owner: `ml-service` |
| `EC-C05-05` | Severe class imbalance (rare crash-regime winners `< 5%`) | Label balance verifier detects minority ratio `< 0.15` | Apply concurrency-weighted class balance + Platt scaling; gate on PR-AUC & Brier | Reject models predicting constant `p` across all inputs; Owner: `ml-service` |
| `EC-C05-06` | Floating-point mismatch between Metal training & CPU serving | CI cross-backend parity test detects `abs(p_metal - p_cpu) >= 1e-4` | Block model from entering `ChallengerShadow` | Fix quantized/f32 operator divergence in C15/candle; Owner: C15/C05 |
| `EC-C05-07` | Meta-model cheats by skipping `98%` of trades (`5` lucky wins) | Validation coverage check `pass_rate < 0.20` and `oos_trades < 200` | Reject candidate during `Evaluated` stage | Tune `min_prob` or widen training horizon; Owner: C05 |
| `EC-C05-08` | Model overfits a calm 2-week low-VIX stretch | Multi-regime purged WFO slice evaluation | Require positive lift on *both* `VIX < 15` and `VIX >= 18` folds | Reject single-regime overfitters automatically; Owner: C05 |
| `EC-C05-09` | Tampered or truncated model binary on NVMe disk | Startup BLAKE3-256 hash mismatch vs C18 `ml_model_hash` | Refuse binary load; fall back to base C04 rules + fire C12 P0 alert | Restore verified binary from `app-storage` backup; Owner: Operator/C18 |
| `EC-C05-10` | Passive touch limit sits unfilled during runaway breakout | `entry_max_wait_ms (3_000 ms)` timer expires | Check live `p >= min_prob` and drift `<= 8 bps` -> cross or `ABORT_UNFILLED` | Log opportunity cost to C08 for entry-timing retrain; Owner: C05/C08 |
| `EC-C05-11` | `NaN` or missing feature value enters inference vector | Pre-inference `is_finite()` sanitizer inside `tf-ml` | Substitute `FallbackDegraded` for that tick (`size = 1.0` base C04); never pass `NaN` | Inspect upstream C04/C13 feature gap; Owner: C04/C05 |
| `EC-C05-12` | Empty histogram bin in PSI causes `ln(0)` or `div-by-zero` | Zero count in live decile bin `actual_i == 0` | Apply Laplace floor `eps = 1e-6` to both `actual_i` and `expected_i` before log | Mathematically stable PSI under all bin counts; Owner: `tf-ml` |
| `EC-C05-13` | CQL Offline RL learns reckless hold-through-drawdown policy | Offline reward evaluation shows elevated tail MAE | Enforce exact C08 reward `r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps)` (`RFC-C05-01`) + hard SL clamp | Reject RL candidate failing tail-risk bound; Owner: C05/C08 |
| `EC-C05-14` | Challenger shadow logs slow down live P-core trading loop | Shadow inference queue depth `> 64` or latency `> 200 µs` | Run Challenger scoring asynchronously on E-core worker via lock-free ring buffer | Drop shadow sample (never live tick!) if queue full; Owner: C09/C15 |
| `EC-C05-15` | Payoff ratio `b` explodes (`b = 50`) when `pred_mae_bps` nears `0` | Division guard checks `pred_mae_bps < 5.0` | Floor denominator at `max(pred_mae_bps, 5.0)` and clamp `b in [0.25..5.0]` | Keeps fractional Kelly sizing smooth and bounded; Owner: `tf-ml` |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped Concurrency & Race Condition Controls ([Concurrency & Continuity Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Scenario Affecting C05 | Exact Mitigation Protocol | Proof Gate |
|---|---|---|---|
| **`RACE-13`** | Live remote `ml-service` call (`RequestMlInference(req_id)`) exceeds `5_000 µs` (`5 ms`) deadline and its delayed HTTP response arrives at `12 ms` | At `5_000 µs`, C09's Tokio outer shell appends `KernelEvent::Timer(TimerEvent::MlTimeout { req_id })` to the binary `TFWL` WAL before pushing onto `inbound_events` (priority `5`). Inside `step()`, C09 removes `req_id` from `state.pending_ml` and executes clean base C04 fallback rules; when the `12 ms` reply arrives, `req_id` is absent and deterministically dropped (`0` duplicate intents, bit-exact WAL replay). | C09 ML timeout parity drill (`0` duplicate orders, `100%` identical `state_hash`) |
| **`RACE-11`** | Live C18 `PromotionCert` revoking or rotating `ml_model_hash` arrives mid-session concurrently with an entry signal and an open-position `EarlyExit` | `tf:c18:rev_epoch` increments and pushes Priority-3 `CertPolicyUpdate` ahead of Priority-6 `TickL5`. Stage 10a (`< 200 ns`) returns `HardBlock` on `OrderIntent::Opening \| ScaleIn` for any drifted/revoked `ml_model_hash` while returning `AllowRiskReducingOnly` so `TightenTrail`/`EarlyExit` protective exits still execute. | [C20 Drill 07](C20_chaos_verification_harness.md) (`0` uncertified openings, `100%` protective exits honored) |
| **`RACE-14`** | `08:40 IST` C17 soft-stop / `08:45 IST` C11 Lane 3 hard preemption hits `com.truefill.ml-service` mid-epoch during `forust-ml` or `candle-metal` training | `CheckpointCursor::C05Training` writes temporary weights strictly into `_staging/ml/*.tmp -> fsync -> rename` after each fold/epoch and releases Metal command buffers cleanly within the `30 s` grace window before `SIGTERM`/`SIGKILL`. | Lane 3 `SIGKILL` drill (`0` half-written artifacts, `100%` GPU freed `< 08:45 IST`) |
| **`RACE-09`** | Stalled `tf-ml-service` training worker resumes after `90 s` C11 lease expiry and attempts to register a stale model artifact | Fenced SQL update `WHERE job_id = $1 AND state = 'RUNNING' AND lease_token = $5` returns `0` rows, aborting before writing `ml_models` or touching `idx_one_champion_per_strat_family`. | C11 fenced lease test (`0` dual-champion races) |
| **`RACE-16`** | `60 s` PostgreSQL outage occurs right as live PSI breaches `>= 0.25` or a `ml_model_hash` tamper is detected | `FallbackDegraded` activates strictly in-process inside C09 P-core RAM (zero DB round-trip required), `tf.ml.drift.alert` publishes over NATS, and C12 fires `P0`/`P1` alerts via its `< 2 s` in-memory direct-fire bypass without waiting on Postgres. | [C20 Drill 10](C20_chaos_verification_harness.md) (`P0/P1 < 2 s`, `0` P-core stall) |

#### Deterministic Continuity & Restart Recovery Proofs
1. **Live Inference & Drift Continuity (`tf-trading-engine`):** On crash restart (`RACE-17`), C09 restores `state.pending_ml`, the rolling 10-bin PSI counters (`window_signals = 200`), the 50-trade rolling Brier ring buffer, and active `ModelHealth` (`HEALTHY | WARN_PSI | FALLBACK_DEGRADED`) directly from `kernel_checkpoints` + `TFWL` WAL replay (`< 3.0 s`), cross-checked against Valkey `tf:c05:health:{strategy_id}` and `ml_drift_metrics`. Before loading any compiled `FlatTreeNode` or `candle` Safetensors weight file, `tf-ml` re-computes its 32-byte BLAKE3-256 digest (`blake3 1.8.9`) and verifies byte-for-byte equality against C18 `CertCache` (`PRE-C05-02`); any mismatch immediately latches `FallbackDegraded` + C12 `P0`.
2. **Offline Training Resume Continuity (`tf-ml-service`):** Interrupted `forust-ml` / `candle-metal` runs resume from the exact `(model_family, fold_idx, epoch, best_val_brier_1e6, temp_weights_path)` recorded in `CheckpointCursor::C05Training` without discarding prior CPCV folds.

#### Quantitative Performance, Memory & Data-Integrity Bounds ([Perf & Integrity Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **Latency & Cache-Footprint Bounds:** Inline `crates/tf-ml` `FlatTreeNode` scoring (`500` trees × depth `6`, `~448 KiB` resident in P-Core L2 cache) executes in **`~40–120 µs` (`< 250 µs` p99 budget, `0` heap allocations)** inside `C09::step()`; remote `tf-ml-service` calls are hard-capped at **`<= 5,000 µs` (`5 ms`)**; Apple Silicon Metal CQL training runs **`< 400 ms` per 1M-row epoch** strictly within `c15.max_gpu_mem_pct = 50%` VRAM and `08:45 IST` preemption.
- **Data-Integrity Conservation Laws Enforced:**
  - **Law 5 (Train/Serve Parity & Zero Leakage):** Training consumes strictly `C09_RECORD_L5` datasets (`PRE-C05-01`) sharing the compiled Rust `tf-strategy` feature pipeline (`max_abs_diff <= 1e-12`), C08 Parquet RL trajectories with `coverage_pct >= 98.0%` and `>= 5%` stratified skipped signals (`PRE-C05-05`), and cross-backend Metal-vs-CPU prediction parity `< 1e-4`.
  - **Law 6 (Cryptographic Artifact Pinning):** Every promoted `ml_model_hash` (`32` bytes) is pinned inside C18's Ed25519-signed 283-byte `TRUEFILL-CERT-V1` (`bytes [116..148]`) and verified `< 200 ns` on every live order dispatch.

---

## 9. ADRs & RFCs

### `ADR-C05-01` — Strategy-Conditioned Meta-Labeling Over Raw Directional Price Prediction
- **Context:** End-to-end neural models trained to predict raw tick direction consistently overfit noisy Indian market microstructure and offer no clean safety fallback.
- **Decision:** Restrict C05 v1 exclusively to strategy-conditioned models (Meta-Labeling, Quantile MAE/MFE, Entry Timing, Survival/Hazard + CQL Offline RL) layered on top of explainable C04 base strategies.
- **Alternatives Considered:** Standalone Transformer/LSTM directional predictors (rejected: high variance, poor explainability, zero structural fallback).
- **Consequences:** Dramatically higher signal-to-noise ratio, built-in fallback to base C04 rules, and clear attribution between base strategy edge and ML lift.

### `ADR-C05-02` — Non-Blocking Automatic Fallback to Base C04 Rules
- **Context:** ML overlays degrade faster than structural price/options rules during sudden policy or macro shocks.
- **Decision:** Keep the underlying C04 base strategy active as an automatic zero-ML safety fallback on timeout (`> 5_000 µs` recorded as `KernelEvent::Timer(MlTimeout)` in C09 WAL), crash, hash mismatch, PSI `>= 0.25`, or Brier degradation `>= +0.05`.
- **Alternatives Considered:** Hard-halting the entire strategy on any ML fault (available strictly as an opt-in `ml_required = true` flag, not default).
- **Consequences:** Preserves orderly trade management and stop-loss protection during unexpected model failures while alerting the operator on `tf.ml.drift.alert` and `tf.alerts.emit.p1`.

### `ADR-C05-03` — In-Process Compiled Rust GBDT Evaluator for Live P-Core Inference
- **Context:** Sending RPC/HTTP calls to a separate Python ML server adds 5–20 ms network jitter, serialization overhead, and train/serve feature drift.
- **Decision:** Compile trained GBDT/quantile/hazard ensembles into flat, zero-allocation Rust decision arrays loaded directly inside `trading-engine` (`< 250 µs` p99), reserving `services/ml-service` for offline Metal GPU training and shadow evaluation.
- **Alternatives Considered:** Live gRPC inference calls to Python FastAPI/PyTorch (rejected: violates `< 1 ms` p99 budget and adds failure modes).
- **Consequences:** Deterministic sub-millisecond inference with identical execution in multi-year C09 backtests and live sessions.

### `ADR-C05-04` — Safe Closed-Loop Offline RL (CQL/IQL + Contextual Bandits), Doubly-Robust OPE 95% LCB & 5-Regime Anti-Catastrophic-Forgetting Gate
- **Context:** Naive offline RL retraining on biased live fills or unstratified backtests risks out-of-distribution Q-value overestimation, catastrophic forgetting of rare crash regimes, overconfident calibration, and silent alpha regression on live capital.
- **Decision:** Standardize C05's closed-loop learning strictly in pure Rust around: (1) **Contextual Bandits (`LinUCB` / Thompson Sampling)** for regime-conditioned arm selection plus **`CQL` / `IQL`** discrete exit/management policies trained on [C08](C08_decision_ledger_post_exit_rl.md) Unified Weighted Replay Buffer manifests (`rl_replay_manifests`: `LIVE = 1.0`, `PAPER = 0.65`, `JOURNAL_COUNTERFACTUAL = 0.40`, `>= 5%` stratified skipped signals); (2) tail-aware reward `r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps) - 0.30 * cvar_tail_penalty_bps`; (3) **Doubly-Robust Off-Policy Evaluation (`DR-OPE`) 95% bootstrap LCB** persisted in `rl_ope_evaluations` (`m0023`); (4) **5-regime anti-catastrophic-forgetting matrix** allowing at most `-5%` drop on any single C06 regime bucket; (5) **`ECE <= 0.04`** / Brier calibration gate; and (6) **20-day Paper Shadow probation** + human TOTP promotion via C18 + instant rollback (`POST /api/v1/rl/rollback/{policy_id}`). Full spec in [C02 / C05 / C17 Sub-Spec](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md).
- **Alternatives Considered:** Online mid-session SGD (rejected: non-deterministic runaway risk); raw importance-sampling OPE alone (rejected: high variance on small live samples); unstratified replay without skipped signals (rejected: severe survivorship bias).
- **Consequences:** Safe, auditable, mathematically bounded self-improvement across weekend C11 DAGs with zero unsupervised live risk expansion and `< 100 ms` rollback recovery.

### `RFC-C05-01` — Offline RL Reward Shaping Spec (Aligned Verbatim With C08)
- **Proposal:** Standardize the per-step CQL/IQL Offline RL reward verbatim with [C08 `FR-C08-05`](C08_decision_ledger_post_exit_rl.md) as `r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps) - 0.30 * cvar_tail_penalty_bps` (`rl_lambda_mae = 0.50`, `rl_lambda_regret = 0.25`, `rl_lambda_cvar = 0.30`, trained strictly on `state_vec: [f32; 64]` episodes with `coverage_pct >= 98.0%` and `>= 5%` stratified skipped signals).

### `RFC-C05-02` — Conformal Prediction Intervals for Quantile MAE/MFE Stops
- **Proposal:** Wrap Quantile MAE/MFE regressors with split-conformal calibration residuals computed on the most recent purged validation fold (`q_cal = quantile(|y_i - y_hat_i|, 1 - alpha)`), providing finite-sample coverage guarantees for dynamic stop placement when volatility shifts abruptly.

### `RFC-C05-03` — Multi-Step Counterfactual Importance-Weighted Offline RL Advantage Estimation
- **Proposal:** Extend single-step `DR-OPE` inside `rl_ope_evaluations` (`m0023`) with clipped multi-step **Weighted Doubly-Robust (`WDR`)** advantage estimation over C08 post-exit counterfactual trajectories (`+5m..EXPIRY`), capping per-step importance ratios (`rho_t <= 5.0`) to stabilize variance for multi-hour option-spread holding policies while maintaining conservative 95% bootstrap LCB gating. See [C02 / C05 / C17 Sub-Spec](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md).

---

## 10. Verification & Acceptance Criteria

### 10.1 Unit & Property Tests
- [ ] **Hard Safety Clamp Exhaustive Tests:** `10_000` randomized `MlDecision` fuzz inputs confirm `0` stop-loss widenings (long or short), `0` direction flips, and `0` `size_multiplier > 1.0`.
- [ ] **Fractional Kelly & Edge Math Tests:** Verify exact output against analytical hand-calculated cases including `p < min_prob -> 0.0`, negative edge `-> 0.0`, and clamping at `max_mult`.
- [ ] **PSI & Brier Edge Tests:** Verify Laplace-smoothed PSI handles empty bins cleanly and triggers `WarnPsi` at `0.150` and `FallbackDegraded` at `0.250` exact boundaries.

### 10.2 Integration & Parity Tests
- [ ] **10,000-Tick Train/Serve Parity Test:** Assert `100%` identical feature vectors (`max_abs_diff <= 1e-12`) between C09 Record mode and live `trading-engine` inference.
- [ ] **Metal-to-CPU Cross-Backend Parity:** Assert `max_abs_diff < 1e-4` on `10_000` validation samples between C15 Metal GPU training export and in-process CPU inference.
- [ ] **C18 Hash-Mismatch Lockout Test:** Corrupting 1 byte of the model artifact blocks load, fires C12 P0, and reverts cleanly to base C04.

### 10.3 Performance & Load Benchmarks
- [ ] **Live Inference Latency:** `< 1.0 ms` p99 across full pipeline (`< 250 µs` p99 for Meta + Quantile GBDT stack) with `0` heap allocations on hot path.
- [ ] **Record-Mode Labeling Throughput:** Generates Triple-Barrier labels for `1_000_000` candidate events across C09 in `< 90` seconds on Apple Silicon.

### 10.4 Statistical, Shadow & Chaos Acceptance Gates
- [ ] **Drift-Injection Chaos Drill:** Injecting a `+2.0 sigma` covariate shift trips `PSI >= 0.25`, transitions to `FallbackDegraded` within `1` cycle, reverts orders to base C04, and dispatches C12 P1 alert.
- [ ] **Timeout Chaos Drill:** Artificially stalling `ml-service` by `15 ms` triggers the `5_000 µs` guard, appends `KernelEvent::Timer(MlTimeout)` to C09 WAL, drops the late reply, and replays bit-identically with zero P-core frame drops.
- [ ] **Walk-Forward Ablation Proof (C17 Stage 5 Gate):** Champion ML overlay satisfies `enhanced_oos_sharpe >= raw_oos_sharpe + 0.10` **AND** `enhanced_max_dd_bps <= raw_max_dd_bps` **AND** `enhanced_trade_count >= 0.50 * raw_trade_count` over unassisted C04 baseline net of L5 slippage and Indian statutory fees across both low-VIX and high-VIX folds.

### 10.5 Component Definition of Done (DoD — 8 Mandatory Gates)
Aligned verbatim with [Pillar — Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) Section 5, C05 is complete only when all 8 automated gates pass with recorded evidence:

| Gate | Name | Exact Verification Command & C05 Quantitative Pass Criteria |
|---|---|---|
| **Gate 1** | **Spec Parity** | Triple-Barrier, Meta-Labeling + Kelly, Quantile MAE/MFE, `ExecStyle`, CQL (`r = net_ret_bps - 0.50*mae_bps - 0.25*max(0,regret_bps)`), `apply_safety_clamp`, PSI/Brier thresholds, `ml_models`/`ml_drift_metrics`/`ml_shadow_comparisons` DDL, `tf:c05:*` Valkey keys, and `tf.ml.*` NATS subjects match this spec 1:1. |
| **Gate 2** | **Code Hygiene** | `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock` in `crates/tf-ml` and `services/ml-service`; structured `tracing` spans carry `decision_id`, `strategy_id`, and `mode`; typed `thiserror 2.0` errors only. |
| **Gate 3** | **Static, Arch & Deny** | `cargo clippy --workspace --all-targets -- -D warnings` (`0` warnings); `cargo test -p arch-tests` passes (`ARCH-01`, `ARCH-02`, `ARCH-12`); `cargo deny check` confirms `forust-ml 0.8.1`, `candle-core 0.11.1`, `candle-nn 0.11.1`, `ndarray 0.17` pass and `burn-tch`/`burn-flex`/`gemm-f16`/`ort`/`pyo3` remain banned; macOS ARM64 & Linux CI builds green. |
| **Gate 4** | **Unit, Property & Causality** | `cargo test -p tf-ml --lib` passes `100%`; `10_000`-input `proptest` on `apply_safety_clamp` proves `0` SL widenings, `0` direction flips, `0` `size_multiplier > 1.0`; PSI empty-bin Laplace tests and monotonic isotonic bounds pass. |
| **Gate 5** | **Real-Infra Integration** | Integration tests against PG17, Valkey 8, NATS JS, and C08 Parquet verify reversible `m0014` (`make check-migrations`), unique Champion partial index, `PRE-C05-02` 1-byte BLAKE3-256 lockout + P0 alert, `PRE-C05-05` `>= 98%` RL coverage gate, and TOTP `/clear-fallback` `app-audit` entry. |
| **Gate 6** | **Benchmarks & SLAs** | `criterion 0.8` proves `c05_gbdt_inline < 250 µs` (`~40–120 µs` typical, `dhat` `0` allocs), full C05 `< 1.0 ms` p99, `candle-metal` CQL `< 400 ms/epoch`, train/serve feature parity `<= 1e-12`, and Metal-vs-CPU prediction parity `< 1e-4`. |
| **Gate 7** | **Docs & OpenAPI** | `scripts/dump-and-diff-openapi.sh` + `make contracts` prove `0` drift for `GET /api/v1/ml/models/{strategy_id}`, `GET /api/v1/ml/drift/{ml_model_hash}`, and `POST /api/v1/ml/models/{ml_model_hash}/clear-fallback`; ADRs/RFCs synced in [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md). |
| **Gate 8** | **Solo-Ops & Chaos Ready** | Prometheus `tf_c05_*` latency/PSI/Brier/clamp counters scraped; C12 `P0`/`P1`/`P2` alerts wired; `RACE-13` `15 ms` timeout WAL replay drill, `+2.0σ` PSI drift drill, and C17 Stage-5 ablation lift (`>= +0.10` Sharpe) all pass. |

### 10.6 AI & Market Mood Paper UI Reference Screens (`64` Artboards / `16` Pages)
Rendered full-page scrollable references bundled in [`design/paper/screens/08-ai-and-market-mood/`](../design/paper/screens/08-ai-and-market-mood/):

![AI & Market Mood — Full-Page Active Models](../design/paper/screens/08-ai-and-market-mood/08-1-ai-market-mood-full-page-active-models.png)
![AI & Market Mood — Edge Cases & Safety Fallbacks](../design/paper/screens/08-ai-and-market-mood/08-2-ai-market-mood-edge-cases-safety-fallbacks.png)
![AI & Market Mood — Empty, Loading & Error States](../design/paper/screens/08-ai-and-market-mood/08-3-ai-market-mood-empty-loading-error-states.png)
![AI & Market Mood — Popups, Drawers & Interactions](../design/paper/screens/08-ai-and-market-mood/08-4-ai-market-mood-popups-drawers-interactions.png)

---

## 11. Traversal

- **Previous:** [C04 — Automated Strategy Discovery](C04_automated_strategy_discovery.md) | **Next:** [C06 — Market Regime Engine](C06_market_regime_engine.md)
- **Deep Recursive Sub-Spec:** [C05 / C06 / C07 Sub-Spec — ML Tree Compiler, CQL RL, Causal Regime & House-Money Position Math](subspecs/C05_C06_C07_ml_regime_position_math.md)
- **Related Deep Sub-Specs:** [C04 Sub-Spec — Causal Features & Gauntlet](subspecs/C04_causal_features_ir_and_gauntlet_math.md) | [C09 Sub-Spec — Kernel WAL & Replay](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)
- **Implementation Plans & Beads:** [P4 — C05 ML, C06 Regime & C17 AutoFactory](../implementation_plan/phase4/P4_f1_f2_c05_strategy_ml.md) (`tf-p4-f1..f2`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Coding & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Perf & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [API Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md) | [Async Events & Jobs](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Connected:** [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C07 Position Mgmt](C07_position_management.md) | [C08 Ledger & RL](C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C15 Apple Silicon](C15_apple_silicon_compute_engine.md) | [C16 Constraints](C16_user_constraints_policy_engine.md) | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C22 Instrument Screener](C22_autonomous_instrument_screener.md) | [C23 Data Analytics](C23_data_analytics_and_readiness.md)

---

## Paper UI Permutation Design Captures

### 08.5 · AI & Market Mood — Live Market Structure & Regime Weighting

![08.5 · AI & Market Mood — Live Market Structure & Regime Weighting](../design/paper/screens/08-ai-and-market-mood/08-5-ai-market-structure-regime-weights.png)

### 08.6 · AI & Market Mood — Model Training, Calibration & RL/OPE Gate

![08.6 · AI & Market Mood — Model Training, Calibration & RL/OPE Gate](../design/paper/screens/08-ai-and-market-mood/08-6-ai-model-training-calibration-rl-ope.png)
