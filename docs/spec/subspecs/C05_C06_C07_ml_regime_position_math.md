# C05 / C06 / C07 Sub-Spec — ML Tree Compiler, CQL RL, Causal Regime & House-Money Position Math

[Home](../../README.md) | [Parent Specs: C05](../components/C05_strategy_ml_runtime_management.md) · [C06](../components/C06_market_regime_engine.md) · [C07](../components/C07_position_management.md) | [Architecture](../../ARCHITECTURE.md) | [Glossary](../../GLOSSARY.md)

| Metadata | Value |
|---|---|
| **Sub-Spec ID** | `SUB-C05-C06-C07` |
| **Parent Specifications** | [C05 — Strategy-Conditioned ML](../components/C05_strategy_ml_runtime_management.md) \| [C06 — Market Regime Engine](../components/C06_market_regime_engine.md) \| [C07 — Active Position Management](../components/C07_position_management.md) |
| **Implementation Plans & Beads** | [P3 — C04 / C07 / C08 / UI3](../../implementation_plan/phase3/P3_f4_f5_c04_strategy_and_c07_position.md) (`tf-p3-f5`) \| [P4 — C05 / C06 / C17 AutoFactory](../../implementation_plan/phase4/P4_f1_f2_c05_strategy_ml.md) (`tf-p4-f1..f3`) \| [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Target Crates** | `crates/tf-ml`, `crates/tf-regime`, `crates/tf-position`, `services/ml-service` |
| **SeaORM Migrations** | `m0014_tf_discovery_strategy_and_ml.rs` (`C05`) \| `m0015_tf_regime_and_position_mgmt.rs` (`C06`, `C07`) |
| **Locked Tech Stack** | `Price(i64)` (`1e-4`), `Paise(i64)` (`1e-2`), `i128` checked math, `forust-ml 0.8.1`, `candle-core 0.11.1`, `candle-nn 0.11.1`, `ndarray 0.17`, `statrs 0.19.1`, `Accelerate/AMX` (`accelerate-src 0.3.2`) + `faer 0.21.6`, `ciborium 0.2.2` (`cmp_value_rfc8949`, optional `cbor2 1.0.6`), `blake3 1.8.9` |
| **Lint & Arch Policy** | `#![forbid(unsafe_code)]`, `ARCH-01` (determinism), `ARCH-02` (safe Rust), `ARCH-09` (float-free money), `ARCH-11` (no `Paise` in Metal), `ARCH-12` (`cargo deny`) |
| **Cross-Cutting Pillars** | [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) \| [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) \| [Rust Ecosystem](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) \| [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) \| [Perf & Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) \| [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) |
| **North Star** | Zero-Python, strictly causal, integer-exact runtime trade management, regime routing, and position sizing for consistent net profitability in Indian markets |

---

## 1. Scope, Out-of-Scope, Verified Preconditions & v2 Deferrals

### 1.1 Explicit Scope
This recursive specification locks every byte offset, mathematical formula, numerical stability rule, state-machine guard, worked calculation, and cross-component invariant for:
- **C05 (`crates/tf-ml`, `services/ml-service`):** `forust-ml 0.8.1` to exact 16-byte `FlatTreeNode` compilation, zero-allocation `< 250 µs` inline inference, Triple-Barrier labeling, meta-labeling calibration (Isotonic / Platt), pinball-loss quantile MAE/MFE regression, adaptive trailing stop-loss, microstructure `ExecStyle` timing, `candle-core 0.11.1` / `candle-nn 0.11.1` Metal CQL Offline RL aligned verbatim with [C08](../components/C08_decision_ledger_post_exit_rl.md) `Reward_RL`, 10-bin PSI + rolling Brier drift equations with hysteresis, hard `apply_safety_clamp`, and `5_000 µs` `TFWL` WAL timeout fallback.
- **C06 (`crates/tf-regime`):** Forward-only Multivariate Student-t (`df = 5`) HMM log-space recursion (zero backward smoother leakage), Adams-MacKay BOCPD run-length recursion (`R_max = 250`, asymmetric shock bypass `P(r_t <= 2) >= 0.85`), Dealer GEX inputs and marginalization, Normal-Inverse-Gamma (NIG) conjugate posterior updates for the `(Strategy x ML x Regime)` Affinity Matrix, hysteresis (`0.70 / 0.45`) and dwell timers (`900 s / 1 d`), and AMX / `faer 0.21.6` correlation-capped (`<= 0.65`) volatility-targeted (`12%`) portfolio allocator.
- **C07 (`crates/tf-position`):** Integer-paise (`i128 -> Paise(i64)`) House-Money pyramiding (`locked_prior_paise >= 0`, combined worst-case loss `<= 1.0R`) strictly inside **contiguous non-CAS intraday `MIS` windows**, **Top-20 active intraday `MIS` candidates per broker (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX Non-Agri)** allocating strictly in decreasing `conviction_bps` order (replacing prior `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`) bounded by `08:45 IST` pre-market `allocatable_margin`, `daily_max_loss`, expiry `+2%` ELM / zero calendar-spread benefit, and mandatory hard flats (`15:05–15:10 IST` EQ/F&O, `15:00–15:05 IST` expiry, `22:55–23:00 IST` MCX Non-Agri), all four pyramiding schemes, hard anti-martingale block (`allow_averaging_down = false`), 3-stage scale-out ladder plus single-lot collapse, Indian F&O expiry roll timing and basis checks, Free-Trade vertical/butterfly conversion inequality, cost-aware Delta/Gamma deadband hedging, and canonical `OrderIntent` tagging.

### 1.2 Explicit Out-of-Scope
| Responsibility | Owning Component | Boundary Contract |
|---|---|---|
| Primary directional entry signal generation | [C04 — Strategy Discovery](../components/C04_automated_strategy_discovery.md) | C05/C06/C07 never originate entries without a C04 `BaseSignal` |
| Order execution, freeze-qty slicing, STP, and `HedgeFirstBasket` dispatch | [C02 — OMS & L5 Simulator](../components/C02_oms_l5_simulator.md) | C07 emits `TaggedAdjustment`; C02 executes Tier-1 before Tier-2 |
| Statutory charges, SPAN margin, MWPL ban, and `T-4..T-0` physical ramp | [C03 — Indian RMS & SPAN](../components/C03_indian_rms_span_charges.md) | C07 calls `tf-rms` fee/SPAN helpers; C03 enforces hard pre-trade caps |
| Counterfactual `+5m..Expiry` replay and Parquet RL packing | [C08 — Decision Ledger](../components/C08_decision_ledger_post_exit_rl.md) | C08 exports `gold/rl_trajectories/` with `coverage_pct >= 98.0%` |
| Promotion certificates and live capital sovereignty | [C18 — Approval Gates](../components/C18_lifecycle_broker_approval_gates.md) | Pins 32-byte `ml_model_hash` and `position_mgmt_hash` in `TRUEFILL-CERT-V1` |
| Emergency kill latch and cross-process flatten | [C19 — Kill Switch](../components/C19_failsafe_kill_switch.md) | C06 `HaltedHedge` never overrides C19 `KILLED_FAIL_CLOSED` |

### 1.3 Verified Preconditions
| ID | Precondition | Verification Check | Fail-Closed Action |
|---|---|---|---|
| `PRE-SUB-01` | C05 training datasets originate solely from C09 Record mode (`KERNEL_RECORD_L5`) | Header check `dataset_origin == 'KERNEL_RECORD_L5'` + `dataset_snapshot_hash` | Abort with `TrainError::UnverifiedDatasetOrigin` |
| `PRE-SUB-02` | Loaded model binary matches C18 32-byte `ml_model_hash` | BLAKE3-256 (`blake3 1.8.9`) recomputed over `FlatTreeNode` / Safetensors bytes at load | Refuse load, run base C04, emit `tf.alerts.emit.p0` |
| `PRE-SUB-03` | C08 RL dataset meets coverage and skipped-signal stratification | Verify `coverage_pct >= 98.0%`, `skipped_fraction >= 0.05`, `[f32; 64]` schema | Block CQL training; allow Meta-GBDT only |
| `PRE-SUB-04` | C06 HMM transition matrix `A` is row-stochastic and `Sigma_j` is PD | Assert row sums `1.0 ± 1e-6` and Cholesky success on boot | Reject artifact, keep last verified model, emit `tf.alerts.emit.p1` |
| `PRE-SUB-05` | C06 hysteresis deadband width satisfies `enter_prob - exit_prob >= 0.15` | Startup config validator (`0.70 - 0.45 = 0.25 >= 0.15`) | Fail fast with `ConfigError::InvalidHysteresisBand` |
| `PRE-SUB-06` | C06 option chain provides `valid_gex_strikes >= 12` | Per-snapshot strike counter on `NIFTY`, `BANKNIFTY`, `FINNIFTY`, `SENSEX` | Marginalize GEX dimension in Student-t likelihood, scale `0.75x` |
| `PRE-SUB-07` | C07 `initial_1r_paise > 0` and C02 `hedge_first_baskets == true` | Asserted on `ManagedPosition` init and engine boot | Disable House-Money/R-scale-out or short-option rolls; emit `tf.alerts.emit.p1` |
| `PRE-SUB-08` | C07 stop-modify confirmed prior to House-Money Tranche `k + 1` | `stop_lock_confirmed == true` returned from C02/C03 | Abort `AddTranche` atomically; preserve prior stop |

### 1.4 Intentional v2+ Deferrals
- **Online Mid-Session ML / RL Weight Updates:** Permanently barred from live sessions for determinism; offline retraining runs strictly on C11 Lane 3 behind C18 human TOTP gates.
- **DeepLOB Transformer Orderbook Encoders:** Deferred to v2+ behind `ModelBackend::CandleMetal` under the identical `MlInferenceEngine` trait (`< 1.0 ms` p99, `< 1e-4` Metal/CPU parity).
- **Global Cross-Market Regime Feeds (SPX, CBOE VIX, DXY, US 10Y):** Deferred to v2+ via nullable `MacroObsVector` dimensions marginalized cleanly when absent.
- **Unconstrained Markowitz Mean-Variance Optimization:** Permanently excluded in favor of correlation-capped inverse-volatility targeting with Ledoit-Wolf shrinkage.
- **Unbounded Martingale / Loss-Recovery Grids & Cross-Asset Pair-Ratio Rebalancing:** Martingale permanently excluded (`ADR-C07-01`); pair-ratio rebalancing deferred to v2+ via reserved `AdjustmentCommand::RebalancePairRatio`.

---

## 2. C05 — `forust-ml 0.8.1` Tree Compiler, Calibration, Quantiles & Metal CQL RL

### 2.1 Shared 64-Dimensional Causal Input Vector (`state_vec: [f32; 64]`)
C04, C05, C06, and C08 share one exact 64-float vector layout so train, backtest, live inference, and `pgvector vector(64)` similarity search achieve `delta <= 1e-12` parity.

| Slot Range | Count | Producer | Exact Signal / Context Contents |
|---|---|---|---|
| `[0..32]` | `32` | [C04](../components/C04_automated_strategy_discovery.md) | Normalized causal strategy features (`EMA/ATR/RSI/BOS/VWAP/CVD` ratios) |
| `[32..40]` | `8` | [C06](../components/C06_market_regime_engine.md) | `macro_probs[0..6]`, `changepoint_prob`, `gex_adv_ratio.clamp(-5.0, 5.0)` |
| `[40..48]` | `8` | [C01](../components/C01_broker_gateway_market_data.md) | Live `TickL5` `obi_l5`, `spread_bps`, `spread_ticks`, `depth_thin_ratio`, top-5 ratios |
| `[48..56]` | `8` | [C01](../components/C01_broker_gateway_market_data.md) | Black-76 `iv`, `delta`, `gamma`, `theta`, `vega`, `iv_crush_flag`, `vrp`, `moneyness` |
| `[56..64]` | `8` | C07 / C03 / C09 | Position `r_multiple`, `hold_bars`, `margin_util`, `time_to_close`, `win_streak_z20`, cash ratio, drawdown, lot ratio |

### 2.2 `forust-ml 0.8.1` -> Exact `16 B` `FlatTreeNode` Compiler & Zero-Alloc Evaluator
Training executes strictly in pure Rust inside `services/ml-service/src/train/` using `forust-ml 0.8.1` (`MIT`, `deny.toml`-verified) with histogram binning, L1/L2 regularization, missing-value branch directions, and optional monotonic constraints. After training, the tree compiler converts each pointer-based or JSON tree into a single contiguous array of 16-byte `#[repr(C, align(16))]` nodes (`crates/tf-ml/src/gbdt_fast.rs`):

| Byte Offset | Size | Field | Rust Type | Encoding & Invariant |
|---|---|---|---|---|
| `0..4` | `4 B` | `split_value` | `f32` | Internal node: split threshold. Leaf node (`left_child == 0`): leaf contribution in log-odds or bps |
| `4..8` | `4 B` | `left_child` | `u32` | Index into `nodes[]` slice for `x[feature_idx] < split_value`. Strictly `0` denotes a **leaf node** |
| `8..12` | `4 B` | `right_child` | `u32` | Index into `nodes[]` slice for `x[feature_idx] >= split_value`. Ignored when `left_child == 0` |
| `12..14` | `2 B` | `feature_idx` | `u16` | Feature index strictly in `0..64` (validated at compile and load time; zero bounds panic) |
| `14..15` | `1 B` | `missing_goes_left` | `u8` | `1` sends missing/non-finite feature to `left_child`; `0` sends to `right_child` |
| `15..16` | `1 B` | `_pad` | `u8` | Strictly `0x00` for deterministic BLAKE3-256 `ml_model_hash` pinning |

**Compiler Ordering & Cache-Footprint Proof:**
1. **BFS Pre-Order Layout:** Each tree's root is placed at `tree_offsets[t]`. Children are laid out in breadth-first order so depths `0..3` sit within the first `16` nodes (`256 B` = exactly `2` Apple Silicon `128 B` cache lines).
2. **Exact Memory Footprint:** A `500`-tree, depth-`6` binary ensemble contains at most `500 * 63 = 31_500` nodes (typically `~28_000` nodes after pruning). At `16 B/node`, `28_000 * 16 B = 448_000 B` (`~437.5 KiB`, bounded `<= 504 KiB` worst case), fitting **100%** inside Apple Silicon P-Core L2 cache (`16 MiB`).
3. **Deterministic Evaluation Loop (`0` Heap Allocations, `< 250 µs` Budget):**
   - `500` trees × `<= 6` branch steps = `<= 3_000` contiguous array lookups.
   - At `~13–40 ns` per L2-resident node step, full ensemble scoring takes **`~40–120 µs`** typical and stays strictly **`< 250 µs` p99** with `0` heap allocations (`dhat`-verified).
   - Non-finite input guard: before entering the tree loop, `if state_vec.iter().any(|v| !v.is_finite())` returns `Err(MlError::NonFiniteFeature)`, triggering clean `FallbackDegraded` for that tick (`EC-C05-11`).
   - Leaf-index safety proof: during load, the compiler verifies for every node `i` that either `left_child == 0` (leaf) OR `(left_child > i && left_child < len && right_child > i && right_child < len && feature_idx < 64)`. Because child indices strictly increase (`child > i`), evaluation is **mathematically guaranteed to terminate in `<= depth` steps with zero cycles and zero out-of-bounds reads**.

### 2.3 Triple-Barrier Labeling, Meta-Labeling Calibration & Fractional Kelly Math
- **Triple-Barrier Construction (`FR-C05-01`):** Run C09 in Record mode over C13 Gold ticks (`TickL5`, `Provenance` tags `LIVE_REAL=1, HIST_REAL=2, BACKFILL_SYNTH=3, FULL_SYNTH=4`). Let `sigma_t = max(EWMA_50_logret, 0.0010)` (`10 bps` floor), `s in {+1, -1}`, round-trip fractional cost `c_rt = (l5_entry_slip + l5_exit_slip + brokerage + stt_ctt + exchange_txn + stamp + sebi + gst) / notional_paise`:
  - Upper profit barrier: `B_up = P_0 * (1.0 + s * (k_tp * sigma_t + c_rt))` (`k_tp = 2.0`, `[0.5..6.0]`).
  - Lower stop barrier: `B_dn = P_0 * (1.0 - s * (k_sl * sigma_t))` (`k_sl = 1.0`, `[0.3..3.0]`).
  - Vertical time barrier: `t_max = min(t_0 + T_max, session_squareoff_ts)` (`T_max = 60` intraday bars `[5..375]`; **100% pure intraday `MIS` hard-capped at `15:10 IST` EQ/F&O, `15:05 IST` expiry, `23:00 IST` MCX Non-Agri** — zero overnight/swing/BTST carry and zero CAS windows; post-Budget-2026 STT `0.05%` FUT / `0.15%` OPT).
  - First-touch realized net return at `t* = min(t_up, t_dn, t_max)`: `r_net = s * (P_{t*} - P_0) / P_0 - c_rt_actual`. Binary meta-label `y = 1` iff `r_net > min_edge_bps / 10_000` (default `5 bps`).
  - Concurrency uniqueness weight: `w_i = 1.0 / mean_concurrency_i` over `[t_0, t*]`, ensuring overlapping signals do not inflate effective sample count.
- **Out-of-Fold Probability Calibration (`FR-C05-02`):** Raw GBDT log-odds `z = base_score + sum_{t=0..T-1} leaf_t(state_vec)` is calibrated strictly on purged out-of-fold validation predictions:
  - **Platt Scaling (`n_val < 1_000`):** Fit `(a, b)` by minimizing weighted negative log-likelihood with L2 regularization:
    `p = 1.0 / (1.0 + exp(a * z + b))`
    asserting `a < 0.0` (monotonic increasing in `z`) and `p in [0.0, 1.0]`.
  - **Isotonic Regression (`n_val >= 1_000`):** Fit piecewise-constant non-decreasing knot pairs `[(z_0, p_0), ..., (z_m, p_m)]` using the Pool Adjacent Violators Algorithm (PAVA) over concurrency-weighted labels. Load-time precondition `PRE-C05-04` verifies `p_0 <= p_1 <= ... <= p_m` and `p_j in [0.0, 1.0]`. Serve-time lookup uses binary search + linear interpolation between adjacent knots.
- **Payoff Odds Ratio & Fractional Kelly Sizing:**
  - `b = clamp(max(MFE_q75, 1.0) / max(MAE_q75, 5.0), 0.25, 5.0)` (flooring denominator at `5.0 bps` prevents explosive `b` when `MAE_q75` approaches zero).
  - If `p < ml.meta.min_prob` (`0.52`, `[0.40..0.85]`) OR `p * b - (1.0 - p) <= 0.0`, emit `size_multiplier = 0.0` (skip and record `ML_FILTER_REJECT` in C08).
  - Else: `size_multiplier = clamp(kelly_frac * (p - (1.0 - p) / b), 0.0, max_mult)` where `kelly_frac = 0.25` and `max_mult = 1.00`.
  - **Worked Examples:**
    - `p = 0.60`, `MFE_q75 = 120 bps`, `MAE_q75 = 80 bps` -> `b = 120 / 80 = 1.50`, expected edge `0.60 * 1.50 - 0.40 = +0.50 > 0`, full Kelly `0.60 - 0.40 / 1.50 = 0.3333`, `size_multiplier = 0.25 * 0.3333 = 0.0833`.
    - `p = 0.72`, `MFE_q75 = 160 bps`, `MAE_q75 = 80 bps` -> `b = 2.00`, full Kelly `0.72 - 0.28 / 2.00 = 0.5800`, `size_multiplier = 0.25 * 0.5800 = 0.1450`.
    - `p = 0.90`, `b = 5.00` (clamped cap) -> full Kelly `0.90 - 0.10 / 5.00 = 0.8800`, `size_multiplier = 0.25 * 0.8800 = 0.2200`. Every output strictly satisfies `0.0 <= size_multiplier <= 1.0`.

### 2.4 Quantile MAE/MFE Pinball Loss, Adaptive Trail & `ExecStyle` Rules
Four `forust-ml 0.8.1` GBDT regressors optimize the exact asymmetric pinball loss for `q in {0.75, 0.90}`:
\[L_q(y, \hat{y}) = \max\big(q(y - \hat{y}),\;(q - 1)(y - \hat{y})\big)\]
Using a smooth pseudo-Huber / subgradient approximation (`delta_h = 0.5 bps`) strictly for second-order Hessian stability inside histogram splits:
- Initial dynamic SL/TP:
  - `sl_dist_ml = min(base_sl_dist_bps, 1.10 * MAE_q75)` (`k_mae = 1.10`, `[0.80..1.50]`).
  - `tp_dist_ml = clamp(MFE_q75, 1.20 * sl_dist_ml, base_tp_dist_bps)`.
- Adaptive trailing SL (evaluated each bar/tick `t` from favorable peak `P_peak`):
  - `tighten_t = min(0.65, 0.25 * max(0.0, -s * obi_l5) + 0.20 * depth_thin_ratio + 0.20 * gamma_urgency + 0.15 * iv_crush_flag)`.
  - `trail_dist_t = max(min_trail_dist_bps, base_trail_dist_bps * (1.0 - tighten_t))`.
  - `ml_sl_t = P_peak - s * round_tick(P_peak * trail_dist_t / 10_000)`.
- Microstructure `ExecStyle` thresholds (`entry_max_wait_ms = 3_000`, `entry_max_chase_bps = 8`):
  - `PassiveTouch`: `spread_bps >= 4.0 && s * obi_l5 <= 0.25 && fill_prob_3s >= 0.65 && alpha_decay <= 0.30` -> join `bid_1` (buy) / `ask_1` (sell).
  - `StepInLimit`: `(0.25 < s * obi_l5 <= 0.60 || fill_prob_3s in [0.35, 0.65)) && spread_ticks >= 2` -> `1` tick inside spread.
  - `AggressiveCross`: `s * obi_l5 > 0.60 || spread_bps < 1.5 || alpha_decay > 0.30 || fill_prob_3s < 0.35` -> marketable limit at `ask_1 + max_cross_ticks` / `bid_1 - max_cross_ticks`.

### 2.5 `candle-core 0.11.1` / `candle-nn 0.11.1` Metal CQL Offline RL Objective (Aligned With C08)
CQL Offline RL runs strictly in pure Rust inside `services/ml-service/src/train/cql_offline_rl.rs` using `candle-core 0.11.1` + `candle-nn 0.11.1` (`metal` feature on Apple Silicon ARM64 via C15; pure CPU backend on Linux CI) and scaffold-pinned `ndarray 0.17`. `burn-tch`, `burn-flex`, `gemm-f16`, `ort`, and `pyo3` remain permanently banned in `deny.toml` (`ARCH-12`).

- **Network Architecture:** Compact MLP `64 -> 128 (ReLU) -> 128 (ReLU) -> 6` emitting Q-values for `{Hold, TightenTrail(bps), TrailToBreakeven, PartialBook(close_bps), AddHedge(hedge_delta_bps), EarlyExit}`.
- **Training Data Contract (`PRE-C05-05`):** Consumes C08 Parquet Gold trajectories `gold/rl_trajectories/strategy={strategy_id}/date={YYYY-MM-DD}/traj-{blake3_8}.parquet` verifying `coverage_pct >= 98.0%` and `skipped_fraction >= 0.05` (`>= 5%` stratified skipped signals).
- **Exact C08-Aligned Reward Formula (`Reward_RL`):**
  \[r = \text{net\_ret\_bps} - 0.50 \cdot \text{mae\_bps} - 0.25 \cdot \max(0,\;\text{regret\_bps})\]
  (`ml.rl.lambda_mae = ledger.rl_lambda_mae = 0.50`, `ml.rl.lambda_regret = ledger.rl_lambda_regret = 0.25`). Because `net_ret_bps` is net of C02 L5 slippage and C03/C10 statutory fees, positive reward cannot be inflated by fee-ignoring churn.
- **Exact Conservative Q-Learning (CQL) Bellman Objective:**
  With discount `gamma = 0.98` (`[0.90..0.999]`), conservatism weight `alpha_cql = 1.0` (`[0.1..10.0]`), and Polyak-averaged target network `Q_target` (`tau = 0.005`):
  \[y_i = r_i + (1 - d_i)\,\gamma \max_{a' \in \mathcal{A}} Q_{\bar{\theta}}(s'_i, a')\]
  \[\mathcal{L}_{\text{CQL}}(\theta) = \frac{1}{2}\,\mathbb{E}_{(s,a,r,s',d)\sim\mathcal{D}}\!\left[\big(Q_\theta(s, a) - y\big)^2\right] + \alpha_{\text{cql}}\left(\mathbb{E}_{s\sim\mathcal{D},\,a\sim\text{Uniform}(\mathcal{A})}\big[Q_\theta(s, a)\big] - \mathbb{E}_{(s,a)\sim\mathcal{D}}\big[Q_\theta(s, a)\big]\right)\]
- **Execution & Parity Bounds:** `< 400 ms` per 1M-row epoch on M-series Metal GPU (within `compute.max_gpu_mem_pct = 50%`); mandatory CI cross-backend parity check asserts `max_abs_diff(p_metal, p_cpu) < 1e-4` before promotion to `ChallengerShadow`.
- **Survival/Hazard Gate on `EarlyExit`:** Discrete-time survival head outputs `h_t = P(adverse_reversal >= 0.5 * ATR within next 10 bars)`. `EarlyExit` triggers only when `h_t >= 0.80` AND `Q(EarlyExit) - Q(Hold) >= exit_advantage_min` (`0.05R`, `[0.01..0.25]`).

### 2.6 Exact 10-Bin PSI, Rolling Brier Drift Equations & Fallback Hysteresis
- **Population Stability Index (PSI) — 10 Fixed Training-Quantile Bins:** Over rolling `psi_window = 200` live signals (inactive until `N >= 50` signals), using Laplace smoothing floor `eps = 1e-6` to prevent `ln(0)` or division by zero (`EC-C05-12`):
  \[\text{expected}_i = \frac{\text{train\_share}_i + \epsilon}{1 + 10\epsilon}, \qquad \text{actual}_i = \frac{\text{live\_share}_i + \epsilon}{1 + 10\epsilon}\]
  \[\text{PSI} = \sum_{i=1}^{10} (\text{actual}_i - \text{expected}_i)\,\ln\!\left(\frac{\text{actual}_i}{\text{expected}_i}\right)\]
- **Rolling Brier Score Calibration Monitor:** Over rolling `brier_window = 50` closed trades (`o_k in {0, 1}` realized net-of-cost profit, `p_k` predicted calibrated probability):
  \[\text{Brier}_{\text{live}} = \frac{1}{N}\sum_{k=1}^{N}(p_k - o_k)^2, \qquad \Delta\text{Brier} = \text{Brier}_{\text{live}} - \text{Brier}_{\text{val\_baseline}}\]
- **Exact State-Transition Hysteresis Table:**
  | From State | To State | Exact Condition | Action & Alert |
  |---|---|---|---|
  | `Healthy` | `WarnPsi` | `0.15 <= PSI < 0.25` (`N >= 50`) | Clamp `max_mult = 0.75`; publish `tf.ml.drift.alert` + C12 P2 |
  | `WarnPsi` | `Healthy` | `PSI < 0.12` for `2` consecutive windows (deadband `0.03`) | Restore `max_mult = 1.00`; clear warning |
  | `Healthy` / `WarnPsi` | `FallbackDegraded` | `PSI >= 0.25` OR `Delta_Brier >= +0.05` OR BLAKE3-256 mismatch | Disable ML overlay immediately; run base C04 (`1.0x`); publish `tf.ml.drift.alert` + `tf.alerts.emit.p1` (`p0` on hash tamper) |
  | `FallbackDegraded` | `Healthy` | Operator TOTP-authenticated `POST /api/v1/ml/models/{hash}/clear-fallback` + clean re-check | Reset latch, record `app-audit` entry |

### 2.7 Hard Safety Clamps & `5_000 µs` C09 WAL Timeout Fallback
Inside C09 Step 6, every `MlDecision` passes through pure Rust `apply_safety_clamp`:
- `size_final = ml_decision.size_multiplier.clamp(0.0, rms_policy_max_mult.min(1.0))` (never `> 1.0`).
- Long (`Side::Buy`): `sl_final = Price(prev_sl.0.max(signal.base_sl_price.0).max(ml.recommended_sl_price.0))` (monotonically non-decreasing).
- Short (`Side::Sell`): `sl_final = Price(prev_sl.0.min(signal.base_sl_price.0).min(ml.recommended_sl_price.0))` (monotonically non-increasing).
- Direction lock: `sign(final_order) == sign(signal.direction)`. Zero API exists to open a trade without a C04 `BaseSignal`.
- **Live Remote Timeout (`RACE-13`):** If `RequestMlInference(req_id)` exceeds `5_000 µs` (`5 ms`), C09's outer shell appends `KernelEvent::Timer(MlTimeout { req_id })` to the binary `TFWL` WAL before `step()`, removes `req_id` from `pending_ml`, executes clean base C04 rules (or skips if `ml_required = true`), and deterministically drops any late HTTP response arriving after `MlTimeout`.

### 2.8 Diagram 1 — C05 `FlatTreeNode` Compilation, CQL Training & Safety-Clamp Drift Loop
```mermaid
flowchart LR
  subgraph TRAIN["Offline Pure-Rust Training (E-Core / Metal)"]
    C08P["C08 Parquet RL Store\n(coverage >= 98%, >= 5% Skips)"]
    FR["forust-ml 0.8.1 GBDT\n(Meta + Pinball q75/q90 + Hazard)"]
    CQL["candle-core/nn 0.11.1 Metal CQL\n(64 -> 128 -> 128 -> 6 MLP)"]
    COMP["16B FlatTreeNode Compiler\n(BFS Layout, ~448 KiB L2)"]
  end

  subgraph HOT["Inline C09 P-Core Hot Path (0 Alloc)"]
    SV["64D state_vec[f32; 64]\n+ IsFinite Sanitizer"]
    EVAL["Zero-Alloc Tree Evaluator\n(< 250 us p99, <= 3000 steps)"]
    TO["5_000 us WAL Deadline\n(MlResponse vs MlTimeout)"]
    CLAMP["Hard apply_safety_clamp\n(size in [0,1], non-widening SL)"]
  end

  subgraph DRIFT["Drift & Safety Guard"]
    MON["10-Bin Laplace PSI (win=200)\n+ Brier Delta (win=50)"]
    FB["FallbackDegraded:\nBase C04 (1.0x) + P1/P0 Alert"]
  end

  C08P --> FR
  C08P --> CQL
  FR --> COMP
  COMP -->|"BLAKE3-256 == C18 Cert"| EVAL
  CQL -->|"parity < 1e-4"| EVAL
  SV --> EVAL
  EVAL --> TO
  TO -->|"MlResponse"| CLAMP
  TO -->|"MlTimeout / NaN"| FB
  CLAMP --> MON
  MON -->|"PSI >= 0.25 or dBrier >= 0.05"| FB

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ml fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef store fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class SV,C08P in
  class FR,CQL,COMP ml
  class TO,CLAMP,MON gate
  class EVAL ok
  class FB err
```

---

## 3. C06 — Causal Student-t HMM, BOCPD, GEX, NIG Affinity & AMX/`faer` Allocator

### 3.1 Forward-Only Multivariate Student-t HMM in Log-Space (Zero Leakage)
Runtime crate `crates/tf-regime/src/hmm_forward.rs` implements **strictly forward filtering** (`K = 6` Macro states: `LowVolTrend=0, HighVolTrend=1, CalmMeanRevert=2, HighVolChop=3, CrashPanic=4, EventExpiry=5`; `K = 4` Intraday states: `OpenDrive=0, PosGexPin=1, NegGexAmp=2, LiquidityStress=3`). Backward recursion `beta_t`, Baum-Welch smoothed marginals `gamma_t`, and Viterbi decoding do not exist in `crates/tf-regime`.

For observation vector `x_t` of dimension `D_obs` (using only the active non-marginalized subset of dimensions `d_t <= D` when VIX or GEX is stale/sparse), state `j` carries mean `mu_j`, positive-definite covariance `Sigma_j` (Cholesky factor `L_j`), and degrees of freedom `nu = 5.0`:
1. **Mahalanobis Distance Squared** (computed via forward substitution `L_j * z = (x_t - mu_j)`):
   \[d_{M,j}^2(x_t) = \|L_j^{-1}(x_t - \mu_j)\|_2^2\]
2. **Student-t Log Emission Density** (heavy tails prevent underflow on `10–20σ` Indian overnight gaps):
   \[\ln b_j(x_t) = \ln\Gamma\!\left(\frac{\nu + d_t}{2}\right) - \ln\Gamma\!\left(\frac{\nu}{2}\right) - \frac{d_t}{2}\ln(\nu\pi) - \sum_{m=1}^{d_t}\ln L_{j,mm} - \frac{\nu + d_t}{2}\ln\!\left(1 + \frac{d_{M,j}^2(x_t)}{\nu}\right)\]
3. **Log-Space Forward Prediction + Update (`log-sum-exp` trick):**
   Let `ell_{t-1}(i) = ln(max(alpha_{t-1}(i), 1e-300))`. For each state `j in 0..K-1`:
   \[m_j = \max_i\big(\ell_{t-1}(i) + \ln A_{ij}\big)\]
   \[\ln \tilde{\alpha}_t(j) = \ln b_j(x_t) + m_j + \ln\sum_{i=0}^{K-1}\exp\big(\ell_{t-1}(i) + \ln A_{ij} - m_j\big)\]
4. **C10 Causal Calendar Tilt (`EVENT_EXPIRY = 5`):** When `calendar_flags != 0` (`WEEKLY_EXPIRY`, `MONTHLY_EXPIRY`, `RBI_MPC`, `UNION_BUDGET`, or opening `GAP >= 1.5%`), add `ln(3.0)` (`w_event = 3.0`) to `ln alpha_tilde_t(5)` before normalization.
5. **Simplex Normalization:**
   \[M = \max_j \ln \tilde{\alpha}_t(j), \qquad \ln c_t = M + \ln\sum_{j=0}^{K-1}\exp(\ln\tilde{\alpha}_t(j) - M), \qquad \alpha_t(j) = \exp(\ln\tilde{\alpha}_t(j) - \ln c_t)\]
   Guarantees `abs(sum_j alpha_t(j) - 1.0) <= 1e-6` and `0` `NaN`/`Inf` even under `20σ` synthetic shocks (`EC-C06-09`).
6. **Unknown-Tail Guard:** If `min_j sqrt(d_{M,j}^2(x_t)) > 4.5` (`regime.hmm.tail_mahalanobis_max`), set `unknown_tail_flag = true` and cap strategy deployment at `DeploymentDirective::Scaled(0.25)`.

### 3.2 Adams-MacKay BOCPD Run-Length Recursion (`R_max = 250`)
Evaluated on standardized innovation scalar `y_t` (composite of log-return, realized-vol z-score, and spread z-score) with prior `(mu_0 = 0.0, kappa_0 = 1.0, alpha_0 = 1.0, beta_0 = 1.0)`, constant hazard `H(r) = 1.0 / lambda_hazard` (`lambda_hazard = 80.0` intraday `[20..300]`; `30.0` macro `[10..120]`), and fixed-size arrays capped at `R_max = 250` (`0` heap allocations, `< 20 µs`):

1. **Predictive Student-t Density** for each active run-length `r in 0..=R_max`:
   \[\nu_r = 2\alpha_r, \qquad \sigma_r^2 = \frac{\beta_r(\kappa_r + 1)}{\alpha_r \kappa_r}, \qquad \pi_t^{(r)} = \text{StudentT}_{\nu_r}\!\big(y_t \mid \mu_r, \sigma_r^2\big)\]
2. **Growth & Changepoint Recursion:**
   \[P_{\text{raw}}(r_t = r + 1) = P(r_{t-1} = r \mid y_{1:t-1}) \cdot \pi_t^{(r)} \cdot (1 - H)\]
   \[P_{\text{raw}}(r_t = 0) = \sum_{r=0}^{R_{\max}} P(r_{t-1} = r \mid y_{1:t-1}) \cdot \pi_t^{(r)} \cdot H\]
   Probability mass transitioning past `R_max` folds into bin `R_max` (`P_raw(R_max) += P_raw(R_max + 1)`).
3. **Normalization:** `Z_t = sum_{r=0..=R_max} P_raw(r_t = r)`, `P(r_t = r | y_{1:t}) = P_raw(r_t = r) / max(Z_t, 1e-300)`.
4. **Conjugate NIG Sufficient Statistic Shift** (`r = 0` resets to prior `(mu_0, kappa_0, alpha_0, beta_0)`; surviving `r + 1` updates):
   \[\kappa_{r+1} = \kappa_r + 1, \quad \mu_{r+1} = \frac{\kappa_r\mu_r + y_t}{\kappa_{r+1}}, \quad \alpha_{r+1} = \alpha_r + \frac{1}{2}, \quad \beta_{r+1} = \beta_r + \frac{\kappa_r(y_t - \mu_r)^2}{2\kappa_{r+1}}\]
5. **Recent-Shock Trigger & Asymmetric Bypass:**
   \[\text{changepoint\_prob} = \sum_{r=0}^{2} P(r_t = r \mid y_{1:t})\]
   Whenever `changepoint_prob >= 0.85` (`regime.bocpd.shock_bypass_prob`), C06 immediately bypasses the `900 s` / `1 d` dwell timer **strictly for de-risking** (`Active`/`Scaled` -> `DrainOnly` or `HaltedHedge`) and emits `tf.alerts.emit.p1`. Normal ramp-ups (`Shadow -> Active`) always require `prob >= 0.70` AND full dwell elapsed.

### 3.3 Dealer GEX Inputs & Marginalization Rules
Consumed from [C01](../components/C01_broker_gateway_market_data.md) / [C04](../components/C04_automated_strategy_discovery.md) across `ATM ± 15` strikes per index (`NIFTY`, `BANKNIFTY`, `FINNIFTY`, `SENSEX`):
\[\text{GEX}_{\text{paise}} = \sum_{k} \Gamma_k \cdot \text{OI}_k \cdot \text{LotSize} \cdot S^2 \cdot 0.01 \cdot s_k\]
where `s_k = +1` for Call OI (dealer assumed long call gamma under Indian retail/institutional flow proxy) and `s_k = -1` for Put OI. Normalize via `gex_adv_ratio = GEX_paise / ADV_20d_notional_paise` and feed `gex_adv_ratio.clamp(-5.0, 5.0)` into `state_vec[39]` for C05. Apply a neutral deadband `[-gex_neutral_band..+gex_neutral_band]` so expiry-day ATM oscillations do not ping-pong `PosGexPin <-> NegGexAmp` (`EC-C06-12`). If `valid_gex_strikes < 12` (`PRE-SUB-06`), marginalize out the GEX dimension and apply `0.75x` uncertainty scale.

### 3.4 Normal-Inverse-Gamma (NIG) Conjugate Posterior Affinity Matrix
Each cell `(strategy_id, ml_model_hash, regime_key)` tracks net-of-cost R-multiple outcomes `x_k` under a skeptical prior `(mu_0 = 0.0, kappa_0 = 20.0, alpha_0 = 3.0, beta_0 = 2.0)`:
- Effective sample count: `n_eff = 0.5 * min(n_oos, 30) + n_live` (caps backtest influence at `15` pseudo-trades so live data dominates cleanly).
- Posterior updates given sample mean `x_bar` and centered sum of squares `S`:
  \[\kappa_n = \kappa_0 + n_{\text{eff}}, \qquad \mu_n = \frac{\kappa_0\mu_0 + n_{\text{eff}}\bar{x}}{\kappa_n}, \qquad \alpha_n = \alpha_0 + \frac{n_{\text{eff}}}{2}, \qquad \beta_n = \beta_0 + \frac{S}{2} + \frac{\kappa_0 n_{\text{eff}}(\bar{x} - \mu_0)^2}{2\kappa_n}\]
- Predictive variance and conservative Lower Confidence Bound (`z_conf = 1.28`, `[0.50..2.50]`):
  \[\sigma_{\text{pred}}^2 = \frac{\beta_n(\kappa_n + 1)}{\alpha_n\kappa_n}, \qquad \text{affinity\_lcb} = \mu_n - z_{\text{conf}}\sqrt{\frac{\sigma_{\text{pred}}^2}{\kappa_n}}\]
- **Worked Small-Sample Shrinkage Check:** A brand-new strategy with `n_oos = 30`, `n_live = 0`, `x_bar = +0.50R`, `S = 14.0` yields `n_eff = 15.0`, `kappa_n = 35.0`, `mu_n = (0 + 7.5) / 35 = +0.2143R` (shrunk `57%` toward zero!), `alpha_n = 10.5`, `beta_n = 2.0 + 7.0 + (20 * 15 * 0.25) / 70 = 10.0714`, `sigma_pred^2 = (10.0714 * 36) / (10.5 * 35) = 0.9866`, and `affinity_lcb = 0.2143 - 1.28 * sqrt(0.9866 / 35) = -0.0006R`. Because `affinity_lcb <= 0`, it remains in `Shadow` or low-weight `Scaled` probe until live C08 wins confirm the edge.

### 3.5 AMX / `faer 0.21.6` Correlation-Capped (`<= 0.65`) Vol-Targeted (`12%`) Allocator
Solves in `< 200 µs` p99 for `M <= 64` C18-approved strategies (unapproved strategies are forced strictly to `DeploymentDirective::Shadow`, `capital_budget_paise = 0`):
1. **EWMA Covariance (`halflife = 20` trading days):** Via [C15 `ComputeBackend::matmul_cov_amx()`](../components/C15_apple_silicon_compute_engine.md) (`Accelerate.framework` `cblas_dsyrk` quarantined in `tf-sys-apple` on macOS ARM64; pure-Rust `faer 0.21.6` exact `f64` fallback on Linux CI).
2. **Ledoit-Wolf Diagonal Shrinkage (`delta_lw = 0.20`):**
   \[\Sigma_{\text{shrunk}} = (1 - \delta_{\text{lw}})\,\Sigma + \delta_{\text{lw}}\,\text{diag}(\Sigma), \qquad \text{Corr}_{ij} = \frac{\Sigma_{\text{shrunk},ij}}{\sqrt{\Sigma_{\text{shrunk},ii}\,\Sigma_{\text{shrunk},jj}}}\]
3. **Regime-Blended Inverse-Vol Raw Weights:**
   \[u_i = \sum_{r} P_r \cdot \max\big(0.0,\;\text{affinity\_lcb}(i, r)\big), \qquad w_{\text{raw},i} = \frac{u_i}{\max(\sqrt{\Sigma_{\text{shrunk},ii}},\;\sigma_{\text{floor}})}\]
   Normalize so `sum_i w_raw_i <= 1.0`. If `sum_i u_i == 0.0`, allocate `0.0%` (`100%` cash / `DrainOnly`) and export `UnderservedRegimeReport` to C17 Stage 1.
4. **Correlation Cluster Cap (`max_portfolio_corr = 0.65`, `max_cluster_weight = 0.35`):** Build connected components over edges `(i, j)` where `Corr_ij > 0.65` (matches [C18](../components/C18_lifecycle_broker_approval_gates.md) `tf.governance.max_portfolio_corr = 0.65`). For every cluster with `sum w_m > 0.35`, trim the lowest-`u_i` member first down to `0.0` until `sum_{m in cluster} w_m <= 0.35`.
5. **Portfolio Volatility Target (`target_ann_vol = 0.12`, Never Auto-Leverages):**
   \[\sigma_p = \sqrt{w^\top \Sigma_{\text{shrunk}} w} \cdot \sqrt{252}, \qquad k_{\text{vol}} = \min\!\left(1.0,\;\frac{0.12}{\max(\sigma_p, 10^{-6})}\right), \qquad w_{\text{final}} = k_{\text{vol}}\,w\]
   Clamped strictly downstream by C03 SPAN headroom and C16 per-strategy/global capital caps.

### 3.6 Diagram 2 — C06 Forward-Only HMM, BOCPD Shock Bypass & AMX/`faer` Allocation Pipeline
```mermaid
flowchart TB
  subgraph OBS["Causal Observations (UTC i64)"]
    MAC["Macro: VIX, VRP, Hurst,\nBreadth, FII/DII"]
    MIC["Micro: L5 Spread/Depth,\nGEX (strikes >= 12)"]
    CAL["C10 calendar_flags: u16\n(w_event = 3.0)"]
  end

  subgraph FLT["Zero-Alloc Causal Filters (< 50 us p99)"]
    HMM["Forward Student-t HMM (df=5)\nLog-Sum-Exp (No Backward/Viterbi)"]
    TAIL{"min Mahalanobis\n> 4.5 sigma?"}
    BOCPD["Adams-MacKay BOCPD\n(R_max=250, NIG Update)"]
  end

  subgraph DEC["Hysteresis & Capital Allocator (< 200 us)"]
    HYS{"0.70 / 0.45 Band\n+ 15m / 1d Dwell\nOR P(r<=2) >= 0.85?"}
    SHK["Asymmetric Brake:\nDrainOnly / HaltedHedge\n+ tf.alerts.emit.p1"]
    NIG["NIG Affinity Matrix\n(kappa_0=20, z=1.28 LCB)"]
    ALLOC["AMX / faer Cov (delta_lw=0.20)\nCorr <= 0.65 | Cluster <= 0.35\nVol Target <= 12% (k_vol <= 1)"]
  end

  MAC --> HMM
  MIC --> HMM
  CAL --> HMM
  MIC --> BOCPD
  HMM --> TAIL
  TAIL -->|"Yes"| SHK
  TAIL -->|"No"| HYS
  BOCPD --> HYS
  HYS -->|"P(r<=2) >= 0.85"| SHK
  HYS -->|"Confirmed"| NIG
  NIG --> ALLOC
  ALLOC --> OUT["RegimeVector [32..39] -> C05\nDeploymentDirective -> C07"]
  SHK --> OUT

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ml fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class MAC,MIC,CAL in
  class HMM,BOCPD,NIG ml
  class TAIL,HYS,ALLOC gate
  class SHK err
  class OUT ok
```

---

## 4. C07 — Integer-Paise House-Money Math, Option Rolling & Cost-Aware Hedging

### 4.1 Exact `i128 -> Paise(i64)` House-Money Pyramiding Inequalities
Every C07 risk check uses integer `Price(i64)` (`₹1.00 = 10_000`) and `Paise(i64)` (`₹1.00 = 100`), with intermediate products widened to `i128` (`ARCH-09`, zero `f32`/`f64`). Rounding uses `round_half_up_u128` for statutory exit/roll fees (conservative) and `round_half_even_i128` for tranche PnL cashflows. Let `s in {+1 (Long), -1 (Short)}`, `V_paise = 100` for standard 1-unit cash/F&O contracts (paise per `₹1.00` price move), `sl_slip_bps = 10` (`0.10%` adverse stop-slip buffer), and `initial_1R_paise > 0` be Tranche 1's initial worst-case loss at entry stop.

Let `sl_exec_new` be the slippage-adjusted stop fill:
- Long (`s = +1`): `sl_exec_new = sl_new - round_half_up_i128(sl_new * sl_slip_bps, 10_000)`
- Short (`s = -1`): `sl_exec_new = sl_new + round_half_up_i128(sl_new * sl_slip_bps, 10_000)`

Define integer tranche PnL at `sl_exec_new`:
\[\text{tranche\_pnl\_paise}(j) = \text{round\_half\_even\_i128}\!\Big(\text{qty}_j \cdot s \cdot (\text{sl\_exec\_new} - \text{entry}_j) \cdot V_{\text{paise}},\; 10\_000\Big)\]

Tranche `k + 1` (lot-aligned `qty_{k+1} = floor(base_qty * w_{k+1} / lot_size) * lot_size`, skipped if `< lot_size`) is **unlocked iff BOTH inequalities hold atomically**:
1. **Prior Breakeven Lock:**
   \[\text{locked\_prior\_paise} = \sum_{j=1}^{k} \text{tranche\_pnl\_paise}(j) - \text{est\_prior\_exit\_costs\_paise} \ge 0\]
2. **Combined Worst-Case Risk Cap (`locked_risk_paise <= 1.0R`):**
   \[\text{combined\_net\_paise} = \text{locked\_prior\_paise} + \text{tranche\_pnl\_paise}(k+1) - \text{est\_new\_exit\_costs\_paise} \ge -\text{initial\_1R\_paise}\]
   Equivalently, `locked_risk_paise = max(0, -combined_net_paise) <= initial_1R_paise`.

**Worked Integer-Paise Verification (NIFTY Futures, `lot_size = 75`, `V_paise = 100`):**
- Tranche 1 Long: `qty_1 = 150` (`2` lots), `entry_1 = 24_000_0000` (`₹24,000.00`), initial stop `sl_1 = 23_900_0000` (`₹23,900.00`, risk `₹100/unit`). Entry+exit fees+slip `= ₹180.00` (`18_000` paise). So `initial_1R_paise = 150 * 100 * 100 + 18_000 = 1_518_000` paise (`₹15,180.00`).
- Spot rallies to `₹24,180.00` (`24_180_0000`). Propose Tranche 2 (`w_2 = 0.5 -> qty_2 = 75`, `1` lot) at `P_fill_2 = 24_180_0000` and move combined stop to `sl_new = 24_030_0000` (`₹24,030.00`).
- With `sl_slip_bps = 10`: `sl_exec_new = 24_030_0000 - 24_0300 = 24_005_9700` (`₹24,005.97`).
- Check 1 (Prior Lock): `tranche_pnl_1 = 150 * (24_005_9700 - 24_000_0000) * 100 / 10_000 = +89_550` paise (`+₹895.50`). Subtract `est_prior_exit_costs_paise = 18_000` -> `locked_prior_paise = +71_550` paise (`+₹715.50 >= 0` -> **PASS**).
- Check 2 (Combined Cap): `tranche_pnl_2 = 75 * (24_005_9700 - 24_180_0000) * 100 / 10_000 = -1_305_225` paise (`-₹13,052.25`). Subtract `est_new_exit_costs_paise = 9_500` -> `combined_net_paise = +71_550 - 1_305_225 - 9_500 = -1_243_175` paise (`-₹12,431.75`). So `locked_risk_paise = 1_243_175 <= 1_518_000` (`0.819R <= 1.0R` -> **PASS**).
- Ordering rule (`PRE-SUB-08`): `MoveCombinedStop(24_030_0000)` must be confirmed by C02 **before** `AddTranche(75)` releases.

### 4.2 Four Pyramiding Schemes & Hard Anti-Martingale Block
| Scheme | Exact Unlock Rule | Hard Caps |
|---|---|---|
| **1. Upright** | `W = [1.0, 0.5, 0.25]` (`w_{k+1} < w_k` strictly) | `max_tranches = 3` (`[1..5]`), lot-rounded down |
| **2. House-Money** | Inequalities (1) & (2) above + stop confirm | `locked_risk_paise <= initial_1R_paise` |
| **3. ATR-Spaced** | `s * (P_now - entry_k) >= 0.75 * ATR_14` | Cooldown `elapsed_sec >= 300 s` |
| **4. Structure/ML** | C04 `BOS`/retest + C05 `P_cont >= 0.58` + `L5_qty >= 2 * qty_{k+1}` + `spread_bps <= 15` | Disabled on C05 `FallbackDegraded` or `MlTimeout` |

- **Anti-Martingale Hard Block (`allow_averaging_down = false`):** Any add when `s * (P_now - P_avg) < 0` returns `AdjustReject::AveragingDownBlocked` and logs to C08.
- **Bounded Mean-Reversion Grid Opt-In (Dual Consent):** Permitted strictly when BOTH `PositionMgmtSpec.allow_averaging_down == true` AND C16 `PolicySet.allow_bounded_grid == true`, enforcing all 4 caps: (a) `grid_max_levels <= 3`, (b) `w_{k+1} <= w_k` (no `2x` doubling), (c) `worst_case_grid_loss_paise <= 1.5 * initial_1R_paise`, and (d) full SPAN for all grid levels reserved upfront in C03 at Tranche 1.

### 4.3 Scale-Out Ladder, Indian F&O Expiry Rolls & Free-Trade Conversion
- **3-Stage Scale-Out Ladder:** Stage 1 books `33%` (`3_300 bps`) at `R_multiple >= 1.5R` (or `PDH/PDL/CPR` with `s * obi_l5 <= -0.35`) and ratchets SL to breakeven + exit costs; Stage 2 books `33%` (`3_300 bps`) at `R_multiple >= 3.0R`; Stage 3 (`34%` Core Runner) rides strictly on C05 adaptive trailing SL, C06 `DrainOnly`/`HaltedHedge`, CAS lockout guard, or **mandatory hard flat (`15:05–15:10 IST` EQ/F&O, `15:00–15:05 IST` expiry, `22:55–23:00 IST` MCX Non-Agri)**.
- **Single-Lot Collapse Rule:** If `open_qty == lot_size`, `floor(1 * 0.33) == 0` lots; skip partial order, ratchet SL to breakeven + costs at `1.5R`, and exit `100%` cleanly on the Core Runner stop.
- **Indian F&O Roll Algorithms (C02 `HedgeFirstBasket`, `max_rolls_per_cycle = 3`, `roll_cooldown_sec = 1_800 s`):**
  1. **Untested-Side Roll:** Trigger `|delta_short| <= 0.10` AND mark premium `<= 25%` of initial credit AND `(credit_new - debit_close) > 2.5 * est_roll_cost_paise`. Roll toward `|delta_target| = 0.20`, clamped so `K_new` never crosses opposite short strike (`Iron Fly` max tightening, zero inversion).
  2. **Tested-Side Roll:** Trigger `|delta_short| >= 0.45` OR spot breaches short strike. Roll to next expiry for `net_credit >= -50 bps` of initial credit; else escalate to `CLOSE_LEG`.
  3. **Expiry Roll Timing & Basis Check:** Cash-settled index F&O rolls at **`T - 1` trading day `14:00 IST`**; physically-settled stock F&O rolls at **`T - 4` trading days `14:00 IST`** — Day 1 of [C03's physical-delivery ramp](../components/C03_indian_rms_span_charges.md) (`T-4: 10%`, `T-3: 25%`, `T-2: 45%`, `T-1: 70%` with C03 hard auto-square-off `14:30 IST`, `T-0: 100%`). Basis check verifies annualized calendar roll basis `((F_far - F_near) / F_near) * (365 / d_days)` stays within C10 funding bounds before accepting far-month leg prices.
  4. **Mandatory Tiered Execution (`RACE-04`):** Tier-1 legs (`buy-to-close near short`, `buy far protective wing`) carry `OrderIntent::RiskReducing` and fill **before** Tier-2 `sell far short` (`OrderIntent::Opening`). On partial Tier-1 fill, Tier-2 scales strictly by `floor(L_short * min_h(filled_h / target_h))` — guaranteeing `0` naked short excess.
- **Free-Trade Vertical Spread / Butterfly Conversion Inequality:** For winning long option `K_1` (entry debit `initial_debit_paise`), selling OTM `K_2` (or `K_1 / 2*K_2 / K_3` butterfly) fires strictly via **limit order** at `min_credit_price` when executable L5 bid satisfies:
  \[\text{credit\_collected\_paise} \ge \text{initial\_debit\_paise} + \text{roundtrip\_costs\_paise}\]
  where `roundtrip_costs_paise = entry_fees + conversion_fees + est_expiry_exit_fees + l5_slippage_buffer` (all exact `Paise(i64)`).

### 4.4 Cost-Aware Dynamic Delta/Gamma Deadband Hedging (`RFC-C07-01`)
Rebalancing fires **iff BOTH** Risk Breach AND Cost-Benefit Hurdle hold:
1. **Cost-Scaled Delta Deadband:**
   \[\text{band\_delta} = \max\!\left(0.15,\; 0.02 \cdot \frac{\text{spread\_bps} + \text{fee\_bps}}{\max(\text{iv\_daily\_bps},\; 1.0)}\right)\]
   Risk Breach: `|net_delta| > band_delta` OR `|net_gamma_notional_paise| > max_gamma_notional_paise`.
2. **2.5× Cost-Benefit Hurdle (`T_reb_min = 30 min`):**
   \[\sigma_{\text{horizon}} = \text{iv\_ann} \cdot \sqrt{\frac{30}{252 \cdot 375}}, \qquad \text{expected\_risk\_reduction\_paise} = 0.5 \cdot \sigma_{\text{horizon}} \cdot |\Delta_{\text{hedged}}| \cdot \text{Spot\_paise}\]
   Fire hedge iff `expected_risk_reduction_paise > 2.5 * est_hedge_cost_paise` (`OrderIntent::RiskReducing`, tagged `position_action = "DELTA_HEDGE"` in C08 `trade_actions`).

### 4.5 Diagram 3 — C07 House-Money Risk-Lock & Anti-Martingale State Machine
```mermaid
stateDiagram-v2
  [*] --> Tranche1Open : Fill 1.0x (Risk = 1.0R)
  Tranche1Open --> AveragingBlocked : Unrealized PnL < 0 (allow_avg_down=false)
  AveragingBlocked --> Tranche1Open : Reject Logged to C08
  Tranche1Open --> BreakevenLocked : Move >= 0.75 ATR & SL Locks >= 0 Paise
  BreakevenLocked --> Tranche2Open : Stop Confirmed & Add 0.5x (Risk <= 1.0R)
  Tranche2Open --> ProfitLocked : SL Locks Tranche 1 Profit Net of Costs
  ProfitLocked --> Tranche3Open : Add 0.25x (Risk <= 1.0R)
  Tranche1Open --> ScalingOut : 1.5R / 3.0R or Exhaustion
  Tranche2Open --> ScalingOut : 1.5R / 3.0R or DrainOnly
  Tranche3Open --> ScalingOut : 33% @ 1.5R + 33% @ 3.0R
  Tranche1Open --> ConvertedFree : Credit >= Debit + Roundtrip Costs
  ScalingOut --> CoreRunner : 34% Runner (or 1-Lot Collapse)
  CoreRunner --> Closed : C05 Trail / Regime Exit / Hard Flat (15:10/15:05/23:00)
  ConvertedFree --> Closed : Expiry or Target
  Closed --> [*]

  classDef open fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef lock fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef run fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef blk fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef done fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class Tranche1Open,Tranche2Open,Tranche3Open open
  class BreakevenLocked,ProfitLocked lock
  class ScalingOut,CoreRunner,ConvertedFree run
  class AveragingBlocked blk
  class Closed done
```

### 4.6 Diagram 4 — End-to-End C05 / C06 / C07 Inline C09 Execution & `HedgeFirstBasket` Sequence
```mermaid
sequenceDiagram
  autonumber
  participant C09 as C09 Kernel (P-Core)
  participant C06 as C06 Regime (< 50 us)
  participant C05 as C05 ML (< 250 us)
  participant C07 as C07 Position (< 10 us)
  participant C02 as C02 OMS / C03 RMS
  participant C08 as C08 Ledger

  rect rgb(219, 234, 254)
    C09->>C06: Step 5: RegimeEngine::step(obs)
    C06-->>C09: RegimeVector [32..39] + DeploymentDirective
  end
  rect rgb(243, 232, 255)
    C09->>C05: Step 6: FlatTreeNode score (5_000 us WAL deadline)
    C05-->>C09: MlResponse or MlTimeout -> apply_safety_clamp
  end
  rect rgb(254, 243, 199)
    C09->>C07: Step 7: evaluate(pos, regime, directive, ml, TickL5)
    C07-->>C09: TaggedAdjustment (OrderIntent + RollLegSpec tiers)
  end
  rect rgb(220, 252, 231)
    C09->>C02: C16 -> C03 -> C18 -> HedgeFirstBasket (Tier-1 before Tier-2)
    C02-->>C08: Fill & charge events -> tf.ledger.events (0 paise waterfall)
  end
```

---

## 5. Verification Checklist & Acceptance Gates

- [ ] **C05 `FlatTreeNode` ABI & Performance:** Static compile checks prove `size_of::<FlatTreeNode>() == 16`, `align_of::<FlatTreeNode>() == 16`, `child_idx > parent_idx` acyclicity, `~448 KiB` footprint for `500` depth-`6` trees, `0` heap allocs, and `< 250 µs` p99 (`~40–120 µs` typical).
- [ ] **C05 Calibration, CQL & Drift Tests:** Isotonic PAVA monotonicity (`PRE-SUB-04`), `ECE <= 0.04`, exact C08 reward alignment (`r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps) - 0.30 * cvar_tail_penalty_bps` minus churn penalty `-lambda_churn * max(0, est_otr - 20.0)`), Metal/CPU parity `< 1e-4` (identical accuracy/model quality across single-host `host_probe` auto-scaled tile/batch caps on `MetalBackend` macOS or `CpuSimdBackend` Linux cloud VM), training/evaluation universe bound strictly to [C22](../components/C22_autonomous_instrument_screener.md) `ActiveUniverseSnapshot` (**Top-20 active intraday `MIS` candidates per broker, `<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX Non-Agri**), `10_000`-input `apply_safety_clamp` fuzz (`0` SL widenings), `RACE-13` `5_000 µs` WAL timeout replay, and `PSI >= 0.25` / `dBrier >= +0.05` fallback tests pass.
- [ ] **C06 Causality, BOCPD & Allocator Tests:** `50_000`-bar prefix-truncation test (`<= 1e-7`), `20σ` simplex test (`1.0 ± 1e-6`, `0` `NaN`/`Inf`), synthetic `-3%` / `+40%` VIX shock (`P(r_t <= 2) >= 0.85` within `<= 3` bars), NIG `kappa_0 = 20` shrinkage check, `0.65` correlation cluster cap (`<= 0.35`), `12%` vol target (`k_vol <= 1.0`, `< 200 µs` AMX/`faer` via single-host `host_probe`), CAS lockout regime guard (`DrainOnly`), and training/regime universe bound strictly to [C22](../components/C22_autonomous_instrument_screener.md) `ActiveUniverseSnapshot` (`<= 52` active symbols feeding `regime_compat_bps`, `structure_align_bps`).
- [ ] **C07 Integer-Paise, Top-20 Decreasing-Conviction Scaling, Roll & Hedge Tests:** `50_000`-path House-Money `proptest` (`0` breaches of `-initial_1R_paise`), Top-20 per-broker allocation test (`BlockReason::ConvictionRankCutoff`, `BlockReason::PreMarketBudgetExhausted`, `BlockReason::CasLockoutActive`), expiry `+2%` ELM / zero calendar-spread benefit test, live `free_margin_paise` + pre-market `allocatable_margin`/`daily_max_loss` + C05/C06 conviction scaling test (`BlockReason::StaleBrokerCapital` / `INSUFFICIENT_LIVE_CAPITAL`), hard anti-martingale lockout, `1`-lot collapse rule, mandatory hard flats (`15:05–15:10 IST` EQ/F&O, `15:00–15:05 IST` expiry, `22:55–23:00 IST` MCX Non-Agri), `1`-paise Free-Trade conversion boundary, `2.5×` Delta/Gamma cost-benefit hedge hurdle, and [C22](../components/C22_autonomous_instrument_screener.md) `OPEN_POSITION` pinning (`RACE-20`: `0` unsubscribes while open).

---

## 6. Traversal

- **Parent Specs:** [C05 — Strategy-Conditioned ML](../components/C05_strategy_ml_runtime_management.md) | [C06 — Market Regime Engine](../components/C06_market_regime_engine.md) | [C07 — Active Position Management](../components/C07_position_management.md)
- **Implementation Plans & Beads:** [P3 — C04 / C07 / C08 / UI3](../../implementation_plan/phase3/P3_f4_f5_c04_strategy_and_c07_position.md) (`tf-p3-f5`) | [P4 — C05 / C06 / C17 AutoFactory](../../implementation_plan/phase4/P4_f1_f2_c05_strategy_ml.md) (`tf-p4-f1..f3`) | [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Related Sub-Specs:** [C01 Wire & Black-76](C01_broker_wire_protocols_and_black76_math.md) | [C02 OMS & Hedge-First](C02_oms_fsm_l5_simulator_and_stp_proofs.md) | [C03 SPAN & Charges](C03_span_16_scenario_and_indian_charges_tables.md) | [C04 Features & Gauntlet](C04_causal_features_ir_and_gauntlet_math.md) | [C08/C14/C17 Sub-Spec](C08_C14_C17_ledger_registry_autofactory_spec.md) | [C09 Kernel WAL](C09_kernel_wal_wire_format_and_replay_spec.md) | [C18/C19 Governance & Kill](C18_C19_governance_crypto_and_flatten_protocol.md) | [C22 Screener, CompactL5 & Single-Host Storage](C22_screener_scoring_storage_and_fleet_sync_spec.md)
- **Root Wiki:** [README.md](../../README.md) | [ARCHITECTURE.md](../../ARCHITECTURE.md) | [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | [GLOSSARY.md](../../GLOSSARY.md) | [ADR_RFC_INDEX.md](../../adr/ADR_RFC_INDEX.md)
- **Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Rust Ecosystem](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Perf & Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Coding & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)
