# C06 — Market Regime Engine & Dynamic Deployment Orchestrator

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C06` |
| **Build Phase** | Phase 4 |
| **Primary Crate** | `crates/tf-regime` |
| **Helper Modules** | `tf_regime::taxonomy`, `tf_regime::hmm_forward`, `tf_regime::bocpd`, `tf_regime::hysteresis`, `tf_regime::affinity`, `tf_regime::allocator` |
| **Service Binaries** | `tf-ml-service` (`services/ml-service` — offline purged-WFO Student-t HMM fitting); `tf-trading-engine` (`services/trading-engine` — inline `< 50 µs` causal router inside C09); `tf-research-worker` (`services/research-worker` — identical causal backtest router) |
| **Docker / macOS `launchd`** | Native macOS `com.truefill.ml-service` (`127.0.0.1:3001`, E-Core + AMX), `com.truefill.trading-engine` (P-Core `QOS_CLASS_USER_INTERACTIVE`), & `com.truefill.research-worker` (E-Core); Docker `truefill-ml-service` (`--profile linux-ml-only` Linux CI `faer` fallback) |
| **SeaORM Migration ID(s)** | `m0015_tf_c06_regime_and_c07_position_mgmt.rs` ([Database Pillar](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) — exact 3-table C06 DDL: `regime_history`, `regime_affinity_matrix`, `regime_transitions`) |
| **Lint Policy** | `[lints] workspace = true` — `#![forbid(unsafe_code)]`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `await_holding_lock = "deny"`, `exit = "deny"`, `dbg_macro = "deny"` (`ARCH-01` & `ARCH-02`) |
| **Profitability Pillar** | Primary: **(C) Capital Survival & Tail Protection** \| Secondary: **(A) Alpha Generation** ([Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Deep Recursive Sub-Spec** | [C05 / C06 / C07 Sub-Spec — ML Tree Compiler, CQL RL, Causal Regime & House-Money Position Math](subspecs/C05_C06_C07_ml_regime_position_math.md) |
| **Related Deep Sub-Specs** | [C04 Causal Features & Gauntlet Sub-Spec](subspecs/C04_causal_features_ir_and_gauntlet_math.md) \| [C09 Kernel WAL & Replay Sub-Spec](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) |
| **Scaffold Reuse** | `app-ml` (`ndarray 0.17`), `services/ml-service`, `app-pools`, `app-telemetry`, `PostgreSQL 17`, `Valkey 8`, `NATS JetStream`, `Accelerate/AMX` + `faer 0.21.6` (via C15) |
| **Upstream Deps** | [C01 Black-76](C01_broker_gateway_market_data.md), [C04 Strategy Discovery](C04_automated_strategy_discovery.md), [C05 ML](C05_strategy_ml_runtime_management.md), [C08 Ledger](C08_decision_ledger_post_exit_rl.md), [C10 Market Rules](C10_bitemporal_market_rules_ledger.md), [C13 Lakehouse](C13_medallion_data_pipeline.md), [C15 Apple Silicon](C15_apple_silicon_compute_engine.md), [C16 Constraints](C16_user_constraints_policy_engine.md), [C22 Instrument Screener](C22_autonomous_instrument_screener.md) |
| **Downstream Users** | [C05 ML](C05_strategy_ml_runtime_management.md), [C07 Position Mgmt](C07_position_management.md), [C08 Ledger](C08_decision_ledger_post_exit_rl.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C12 Alerts](C12_notification_alerting_engine.md), [C17 AutoFactory](C17_autonomous_alpha_loop.md), [C18 Gates](C18_lifecycle_broker_approval_gates.md), [UI](UI_operator_command_center.md) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Problem Statement & Plain-English Overview
Every trading strategy has an environment where it shines and an environment where it bleeds. A momentum breakout strategy thrives in trending, negative-gamma sessions and gets chopped to pieces in calm range-bound markets; a hedged short strangle harvests steady premium in calm positive-gamma pinning and suffers violent tail losses during a sudden panic crash.

**C06 acts as TrueFill's portfolio-level brain.** Instead of using brittle on/off binary rules (like "if ADX > 25 turn on breakouts"), C06 continuously calculates **probabilistic regime vectors** across two horizons—6 Macro daily regimes and 4 Intraday microstructure regimes—using a strictly forward-only [Hidden Markov Model (HMM)](../GLOSSARY.md) paired with [Bayesian Online Changepoint Detection (BOCPD)](../GLOSSARY.md). It pairs those probabilities with a Bayesian `(Strategy x ML Model x Regime)` Affinity Matrix and a Correlation-Capped Volatility-Targeted Allocator so capital flows smoothly into the best-suited strategies without whipsawing on noisy ticks or panic-dumping open trades.

### 1.2 Target User Stories & Personas
- **Multi-Strategy Trader:** Wants TrueFill to automatically tilt capital toward trend/pyramiding strategies during `HIGH_VOL_TREND` / `NEG_GEX_AMP` sessions and toward theta/mean-reversion playbooks during `CALM_MEAN_REVERT` / `POS_GEX_PIN` sessions.
- **Risk Manager:** Wants smooth `DRAIN_ONLY` wind-downs (stop new entries while C05/C07 manage exits safely), anti-whipsaw hysteresis bands, and instant BOCPD emergency de-risking when a flash crash strikes.
- **Quant Researcher:** Wants `100%` causal backtest parity inside [C09 Kernel](C09_unified_deterministic_kernel.md) (strictly forbidding future Viterbi/backward smoothing) to prove regime routing outperforms static equal-weight allocation net of switching turnover and L5 slippage.

### 1.3 Success Outcomes & Measurable Business Goals
1. **Strict Causal Backtest Parity:** `0` mismatches in automated prefix-truncation causality tests across all Macro HMM, Intraday HMM, and BOCPD outputs.
2. **Sub-50 µs Online Updates:** `< 50 µs` p99 per bar or dealer-GEX update inside C09 P-core loop.
3. **Shock De-Risking Speed:** Detects synthetic `-3%` flash-crash / `+40%` VIX shock within `<= 3` bars (`<= 3` minutes on 1m bars or `<= 15 s` on 5s micro-bars) and bypasses dwell timers strictly to de-risk.
4. **Portfolio Risk-Adjusted Lift:** Regime-routed multi-strategy portfolio achieves `>= +0.20` OOS Sharpe OR `>= 20%` MaxDD reduction over static equal-weight baseline net of L5 slippage and C03/C10 fees.

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Per [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), no single Indian strategy style compounds consistently across every market environment: short-vol options VRP blows up during VIX spikes, momentum breakouts bleed in positive-GEX chop, and correlated long-NIFTY bets silently stack into one hidden directional wager. C06 protects the mission's `< 0.1%` Risk-of-Ruin bound and `>= 1.20` post-cost portfolio Sharpe without manual regime babysitting:
1. **Asymmetric Tail Survival (Fast Brake, Slow Gas Pedal):** Adams-MacKay BOCPD (`changepoint_prob >= 0.85`) bypasses `15 min` dwell timers strictly to de-risk (`DrainOnly` / `HaltedHedge`) within `<= 3` bars during flash crashes or RBI/Budget shocks, while Mahalanobis unknown-tail detection (`> 4.5σ`) automatically scales weights to `0.25×` — protecting solo capital without waiting for human reaction time.
2. **True Multi-Sleeve Diversification (`corr <= 0.65`, `12%` Vol Target):** Enforces `max_portfolio_corr = 0.65` (`max_cluster_weight = 0.35`) via C15 AMX/`faer` shrunk covariance across all 5 mission sleeves (Options VRP, Directional Momentum, Microstructure Mean-Reversion, MCX Evening Commodities, and Tax-Efficient Equity Delivery) so uncorrelated `0.85–1.00` Sharpe sleeves compound into a `>= 1.50` blended Sharpe with `0` forced leverage (`k_vol <= 1.0`).
3. **Anti-Whipsaw Cost Control & Self-Directing R&D:** `0.70 / 0.45` hysteresis bands, `15m / 1d` dwell timers, and `DrainOnly` transitions prevent costly mid-day strategy thrashing (preserving the `<= 25%` cost+slippage drag cap), while weekly `UnderservedRegimeReport` exports automatically steer overnight [C17 AutoFactory](C17_autonomous_alpha_loop.md) discovery toward thin portfolio regimes with `0` manual research planning.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C06-*`)

#### `FR-C06-01` — Dual-Horizon Probabilistic Regime Taxonomy (6 Macro + 4 Intraday)
Outputs continuous probability vectors summing to `1.0` (`abs(sum - 1.0) <= 1e-6`), derived from fixed-point `Price(i64)` (scaled by `10_000`) bars, `#[repr(C, align(128))] TickL5` microstructure depth, and `Paise(i64)` (`₹1.00 = 100`) dealer GEX & capital budgets. Each vector is stamped with `as_of_ts_ns`, canonical `InstrumentId` (`{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}`) interned to `InstrumentKey(u64)`, and `Provenance` (`LIVE_REAL=1, HIST_REAL=2, BACKFILL_SYNTH=3, FULL_SYNTH=4`):

**6-State Macro Regime Taxonomy (`MacroRegime`, evaluated daily + updated intraday on VIX/drawdown shifts):**
| Index | State Enum | Plain-English Market Character | Primary Observable Signatures |
|---|---|---|---|
| `0` | `LOW_VOL_TREND` | Steady directional grind with muted swings | India VIX `< 15`, 20d Hurst `> 0.58`, Efficiency Ratio `> 0.45`, steady breadth |
| `1` | `HIGH_VOL_TREND` | Strong directional expansion with elevated vol | India VIX `15..24`, 20d Hurst `> 0.58`, expanding ATR & institutional FII flow |
| `2` | `CALM_MEAN_REVERT` | Quiet range-bound chop, rich option premium | India VIX `< 15`, 20d Hurst `< 0.45`, positive [VRP](../GLOSSARY.md) (`IV - RV_20 > +2.0`), balanced breadth |
| `3` | `HIGH_VOL_CHOP` | Wide violent whipsaws with zero net trend | India VIX `>= 18`, 20d Hurst `< 0.45`, Efficiency Ratio `< 0.25`, two-sided gaps |
| `4` | `CRASH_PANIC` | Acute selloff, fear spike, correlation -> 1 | India VIX `>= 25` OR 1d VIX surge `>= +20%` OR intraday drawdown `<= -2.5%` OR BOCPD shock |
| `5` | `EVENT_EXPIRY` | Scheduled binary catalyst or expiry pin/gamma day | C10 deterministic calendar prior boost (`WEEKLY_EXPIRY`, `MONTHLY_EXPIRY`, `RBI_MPC`, `UNION_BUDGET`, `GAP >= 1.5%`) |

**4-State Intraday Microstructure Taxonomy (`IntradayRegime`, evaluated on 1m bars + L5/GEX snapshots):**
| Index | State Enum | Plain-English Microstructure Character | Primary Observable Signatures |
|---|---|---|---|
| `0` | `OPEN_DRIVE` | Opening auction momentum burst | Session `09:15..09:45 IST`, volume `>= 1.8×` 20d session median, persistent `|OBI_L5| >= 0.35` |
| `1` | `POS_GEX_PIN` | Dealer hedging absorbs moves & pins strikes | C04 `DealerGEX > +gex_neutral_band`, tight L5 spreads (`z_spread < 1.0`), muted realized vol |
| `2` | `NEG_GEX_AMP` | Dealer hedging chases spot & amplifies trends | C04 `DealerGEX < -gex_neutral_band`, expanding 5m range, directional CVD momentum |
| `3` | `LIQUIDITY_STRESS` | Thin book, wide spreads, execution hazard | L5 `z_spread >= 2.5` OR top-5 depth `< 35%` of 20d session median OR circuit-limit proximity `< 1.5%` |

**Dual Downstream Runtime Consumption (Cluster 2C Handshake):**
- **[C16 User Constraints](C16_user_constraints_policy_engine.md) Top-20 Dynamic Conviction Ranking:** Alongside `RegimeVector`, C06 emits **`regime_compat_bps: u16`** (`0..=10_000`, strategy-vs-current-regime Bayesian affinity normalized) and **`structure_align_bps: u16`** (`0..=10_000`, live market structure alignment: `BOS/CHoCH`, `ORB/IB`, `GEX` pinning vs amplification, and `CPR` trend width) dynamically across all 3 segment-locked brokers (**`Zerodha EQ`, `Dhan F&O`, `Fyers MCX`**) to feed `C16` Top-20 conviction ranking.
- **CAS Lockout Regime Guard (`cas_lockout_active: bool`):** During any NSE/BSE/MCX **Closing Auction Session (CAS)** lockout window (from C10 calendar snapshot), C06 forces `DeploymentDirective::DrainOnly` (`0` new entries/modifies permitted; strictly flat by `15:10 IST` EQ/F&O, `15:05 IST` expiry, `23:00 IST` MCX Non-Agri).
- **[C05 Strategy ML](C05_strategy_ml_runtime_management.md):** Consumes `RegimeVector` (6 Macro probs, 4 Intraday probs, `gex_paise`/`gex_adv_ratio`, `calendar_flags`, `changepoint_prob`, `cas_lockout_active`) via `RegimeVector::to_state_slots()` to populate slots `[32..39]` of the shared 64-dimensional `state_vec: [f32; 64]` context vector aligned with [C08 `pgvector vector(64)`](C08_decision_ledger_post_exit_rl.md).
- **[C07 Position Management](C07_position_management.md):** Consumes both `RegimeVector` and `DeploymentDirective::{Active, Scaled(f32), DrainOnly, Shadow, HaltedHedge}` to select active playbooks: Trending (`LowVolTrend` / `HighVolTrend` / `NegGexAmp`) enables Pyramiding and Core Runners; Choppy / Positive-GEX (`CalmMeanRevert` / `PosGexPin`) shifts to faster Scale-Out and Option Rolling; `DeploymentDirective::DrainOnly` or `HaltedHedge` **freezes all new pyramid adds immediately** while allowing scale-outs, stops, and risk-reducing hedges/rolls.

#### `FR-C06-02` — Strictly Forward-Only HMM Filtering (Zero Backward Smoothing!)
For each horizon (`K = 6` Macro, `K = 4` Intraday) with offline-fitted transition matrix `A` (`K x K`, rows sum to `1.0`), initial prior `pi`, and heavy-tailed Multivariate Student-t (`df = 5`) emission densities `b_j(x_t)` (preventing Gaussian underflow on Indian overnight gaps):
- **Forward Recursion (exact causal update at bar `t`):**
  1. `alpha_tilde_t(j) = b_j(x_t) * sum_{i=0..K-1} (alpha_{t-1}(i) * A_{ij})` for `j in 0..K-1`
  2. `c_t = sum_{j=0..K-1} alpha_tilde_t(j)` (marginal observation likelihood; `log_lik_t = ln(max(c_t, 1e-30))`)
  3. `alpha_t(j) = alpha_tilde_t(j) / max(c_t, 1e-30)`
- **C10 Calendar Prior Tilt (`EVENT_EXPIRY`):** When C10 sets an event flag for date `d`, apply multiplicative prior boost `w_event = 3.0` to `alpha_tilde_t(EVENT_EXPIRY)` before normalization (strictly causal since exchange calendars are known weeks ahead).
- **Unknown Tail-Regime Detector:** Compute Mahalanobis distance `d_M(x_t)` to nearest state centroid. If `min_j d_M(x_t, j) > tail_mahalanobis_max` (default `4.5`, `[3.5..7.0]`), set `unknown_tail_flag = true` and scale portfolio risk down to defensive cap `0.25x` (`SCALED(0.25)` or `DRAIN_ONLY`).
- **HARD CAUSALITY INVARIANT:** Backward recursion `beta_t`, Baum-Welch smoothed marginals `gamma_t`, and Viterbi path decoding are **strictly forbidden** inside `tf-regime` runtime and C09 backtests (enforced by compile-time module separation and CI prefix-truncation tests). Offline EM fitting runs solely on past training windows inside purged WFO.

#### `FR-C06-03` — Adams-MacKay BOCPD Run-Length Recursion & Asymmetric Shock Bypass
Runs alongside the HMM on standardized log-return + realized-vol + spread-z innovations `y_t` using conjugate Normal-Inverse-Gamma (NIG) sufficient statistics `(mu_r, kappa_r, alpha_r, beta_r)` per run-length `r in [0..R_max]` (`R_max = 250` bars for `O(R_max)` `< 20 µs` execution):
1. **Predictive Density:** `pi_t^{(r)} = StudentT_{2 * alpha_r}(y_t | mu_r, beta_r * (kappa_r + 1) / (alpha_r * kappa_r))`.
2. **Constant Hazard Rate:** `H(r) = 1.0 / lambda_hazard` (`lambda_hazard = 80` bars intraday `[20..300]`; `30` days macro `[10..120]`).
3. **Growth Probability (`r_t = r + 1`):** `P(r_t = r + 1, y_{1:t}) = P(r_{t-1} = r, y_{1:t-1}) * pi_t^{(r)} * (1.0 - H(r))`.
4. **Changepoint Probability (`r_t = 0`):** `P(r_t = 0, y_{1:t}) = sum_{r=0..R_max} P(r_{t-1} = r, y_{1:t-1}) * pi_t^{(r)} * H(r)`.
5. **Normalization:** `Z_t = sum_{r=0..R_max} P(r_t = r, y_{1:t})`, `P(r_t = r | y_{1:t}) = P(r_t = r, y_{1:t}) / max(Z_t, 1e-30)`.
6. **Conjugate Sufficient Statistic Update** for surviving run-lengths `r + 1`:
   - `kappa_{r+1} = kappa_r + 1`
   - `mu_{r+1} = (kappa_r * mu_r + y_t) / kappa_{r+1}`
   - `alpha_{r+1} = alpha_r + 0.5`
   - `beta_{r+1} = beta_r + (kappa_r * (y_t - mu_r)^2) / (2.0 * kappa_{r+1})`
7. **Aggregate Recent Shock Probability:** `changepoint_prob = sum_{r=0..2} P(r_t = r | y_{1:t})`.
8. **Asymmetric Shock Bypass:** Whenever `changepoint_prob >= bocpd_shock_bypass_prob` (default `0.85`, `[0.70..0.98]`), C06 immediately bypasses hysteresis dwell timers **strictly for de-risking** (`ACTIVE/SCALED -> DRAIN_ONLY` or `HALTED_HEDGE`), never for ramping risk upward!

#### `FR-C06-04` — Hysteresis Bands & Smooth Deployment States
To prevent noisy boundary ticks from thrashing strategies ON and OFF:
- **Asymmetric Probability Hysteresis:** A regime transitions `Inactive -> Active` only when `prob >= enter_prob` (default `0.70`, `[0.55..0.90]`), and transitions `Active -> Inactive` only when `prob <= exit_prob` (default `0.45`, `[0.20..0.60]`, startup invariant `enter_prob - exit_prob >= 0.15`).
- **Minimum Dwell Timers:** Normal transitions require elapsed time in current regime `>= min_dwell_intraday_sec` (default `900 s = 15 min`, `[300..3_600]`) for Intraday states and `>= min_dwell_macro_days` (default `1` trading day, `[1..5]`) for Macro states.
- **Five Smooth Deployment Directives (`DeploymentDirective`) per `(Strategy x ML Model)`:**
  1. `DeploymentDirective::Active`: full regime-allocated capital budget (`weight = 1.0` of target slice).
  2. `DeploymentDirective::Scaled(f32)`: reduced budget (`weight in (0.0, 1.0]`, typical `0.15..0.75`) during ambiguous transitions, thin affinity samples, or unknown-tail defense (`Scaled(0.25)`).
  3. `DeploymentDirective::DrainOnly`: blocks all *new* entries and **immediately freezes C07 pyramid adds**; existing open trades remain managed smoothly to exit by C05/C07 (never drops protective legs first).
  4. `DeploymentDirective::Shadow`: zero live capital; tracks counterfactual fills in C08 to update live affinity.
  5. `DeploymentDirective::HaltedHedge`: triggered strictly by `CRASH_PANIC`, `LIQUIDITY_STRESS`, or BOCPD shock (`changepoint_prob >= 0.85`); halts entries, freezes adds, and coordinates protective hedging/flattening with C03/C07.

#### `FR-C06-05` — Bayesian Affinity Matrix (Normal-Inverse-Gamma Posterior Shrinkage)
Every cell `(strategy_id, ml_model_hash, regime_key)` tracks net-of-cost per-trade return `x_k` (in R-multiples) using a skeptical Normal-Inverse-Gamma prior `(mu_0 = 0.0, kappa_0 = 20.0, alpha_0 = 3.0, beta_0 = 2.0)`:
- Effective sample count combining OOS backtest (`n_oos`, capped at `30` with `0.5` decay weight so live data dominates as it grows) and live/shadow trades (`n_live`): `n_eff = 0.5 * min(n_oos, 30) + n_live`.
- Exact posterior updates given effective mean `x_bar` and sum of squared deviations `S`:
  - `kappa_n = kappa_0 + n_eff`
  - `mu_n = (kappa_0 * mu_0 + n_eff * x_bar) / kappa_n` *(automatically shrinks small-`n` cells smoothly toward `0.0`!)*
  - `alpha_n = alpha_0 + 0.5 * n_eff`
  - `beta_n = beta_0 + 0.5 * S + (kappa_0 * n_eff * (x_bar - mu_0)^2) / (2.0 * kappa_n)`
  - Predictive variance `sigma_pred^2 = (beta_n * (kappa_n + 1.0)) / (alpha_n * kappa_n)`
  - Conservative Lower Confidence Bound: `affinity_lcb = mu_n - z_conf * sqrt(sigma_pred^2 / kappa_n)` (`z_conf = 1.28`, `[0.50..2.50]`).

#### `FR-C06-06` — Correlation-Capped Volatility-Targeted Allocator (Via C15 `matmul_cov_amx`)
Allocates capital strictly across C18-approved strategies:
1. **Covariance & Correlation Matrix:** Compute exponentially weighted (`halflife = 20` trading days) strategy daily return covariance matrix `Sigma` (`M x M`) via [C15 `ComputeBackend::matmul_cov_amx()`](C15_apple_silicon_compute_engine.md) (`Accelerate.framework` `cblas_dsyrk` on Apple Silicon AMX / portable exact `f64` `CpuSimdBackend` fallback) with Ledoit-Wolf shrinkage `delta_lw = 0.20` toward diagonal: `Sigma_shrunk = (1 - delta_lw) * Sigma + delta_lw * diag(Sigma)`. Derive pairwise correlations `Corr_ij = Sigma_shrunk_ij / sqrt(Sigma_shrunk_ii * Sigma_shrunk_jj)`.
2. **Regime-Blended Score & Inverse-Vol Raw Weight:** For each eligible strategy `i`, compute regime-expected positive affinity `u_i = sum_r (P_r * max(0.0, affinity_lcb(i, r)))`, raw weight `w_raw_i = u_i / max(sqrt(Sigma_shrunk_ii), vol_floor)`, normalized so `sum_i w_raw_i <= 1.0`.
3. **Portfolio Correlation Cap (`max_portfolio_corr = 0.65`, `[0.40..0.85]`, matching [C18 `tf.c18.max_portfolio_corr = 0.65`](C18_lifecycle_broker_approval_gates.md) verbatim):** Build connected clusters of strategy pairs with `Corr_ij > max_portfolio_corr`. Enforce cluster cap `sum_{m in cluster} w_m <= max_cluster_weight` (default `0.35`, `[0.15..0.60]`), trimming lowest-`u_i` members first so correlated NIFTY directional/Vega bets cannot stack.
4. **Portfolio Volatility Targeting:** Compute annualized portfolio volatility `sigma_p = sqrt(w^T * Sigma_shrunk * w) * sqrt(252.0)`. Scale vector uniformly by `k_vol = min(1.0, target_ann_vol / max(sigma_p, 1e-6))` where `target_ann_vol = 0.12` (`12%` default, `[0.05..0.30]`), yielding `w_final = k_vol * w`, then strictly clamped by C03 SPAN headroom and C16 per-strategy/global capital caps.

### 2.2 Configurable Parameters Specification
| Config Key | Type | Default | Unit | Valid `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `c06.hysteresis.enter_prob` | `f32` | `0.70` | prob | `[0.55..0.90]` | Must satisfy `enter_prob - exit_prob >= 0.15` at startup |
| `c06.hysteresis.exit_prob` | `f32` | `0.45` | prob | `[0.20..0.60]` | Regime exits only when posterior `<= exit_prob` |
| `c06.hysteresis.min_dwell_intraday_sec` | `u32` | `900` | sec | `[300..3_600]` | Blocks non-shock intraday switches until elapsed `>= 900 s` |
| `c06.hysteresis.min_dwell_macro_days` | `u8` | `1` | trading days | `[1..5]` | Blocks non-shock macro switches until elapsed `>= 1` day |
| `c06.bocpd.shock_bypass_prob` | `f32` | `0.85` | prob | `[0.70..0.98]` | `>= 0.85` bypasses dwell strictly for de-risking (`DRAIN_ONLY`/`HALTED_HEDGE`) |
| `c06.bocpd.lambda_hazard_intraday` | `f32` | `80.0` | bars | `[20.0..300.0]` | Higher value = calmer prior expectation of regime length |
| `c06.bocpd.run_length_cap` | `u16` | `250` | bars | `[60..500]` | Truncates tail probability beyond `R_max` and re-normalizes |
| `c06.hmm.tail_mahalanobis_max` | `f32` | `4.5` | sigma | `[3.5..7.0]` | `> 4.5` sets `unknown_tail_flag = true` and caps scale `<= 0.25x` |
| `c06.affinity.prior_kappa0` | `f64` | `20.0` | pseudo-trades | `[5.0..50.0]` | Shrinkage strength toward `mu_0 = 0.0` for small `sample_n` |
| `c06.affinity.lcb_z_conf` | `f64` | `1.28` | z-score | `[0.50..2.50]` | Higher `z` penalizes uncertain/low-sample cells more heavily |
| `c06.alloc.max_portfolio_corr` | `f64` | `0.65` | corr | `[0.40..0.85]` | Matches C18 `tf.c18.max_portfolio_corr = 0.65`; pairs `> 0.65` clustered under `max_cluster_weight` cap |
| `c06.alloc.max_cluster_weight` | `f64` | `0.35` | weight | `[0.15..0.60]` | Hard ceiling on combined correlated cluster capital fraction |
| `c06.alloc.target_ann_vol` | `f64` | `0.12` | ann vol | `[0.05..0.30]` | Scales portfolio down whenever `sigma_p > target_ann_vol` (never leverages `k_vol > 1.0`) |

### 2.3 Non-Functional Requirements (`NFR-C06-*`)
| Metric | Exact Target | Measurement Method |
|---|---|---|
| Online regime update latency | `< 50 µs` p99 per bar/GEX update | Criterion benchmark inside `tf-regime` |
| Covariance / allocator solve time | `< 200 µs` for `M <= 64` strategies | C15 Accelerate/AMX benchmark |
| Causality guarantee | `100%` forward-only (`0` mismatches) | Prefix-truncation CI test over 50,000 bars |
| Portfolio OOS switching lift | Beats static equal-weight net of turnover | Multi-year C09 replay including 2020 crash & expiry days |

---

## 3. Out of Scope

| Responsibility | Owning Component | Boundary Contract |
|---|---|---|
| Per-trade Meta-Labeling, quantile SL/TP, or exit RL | [C05 Strategy ML](C05_strategy_ml_runtime_management.md) | C05 consumes `RegimeVector`; C06 does not alter per-trade stops |
| Discovering new strategies for underserved regimes | [C04 Strategy](C04_automated_strategy_discovery.md) & [C17 AutoFactory](C17_autonomous_alpha_loop.md) | C06 exports underserved cell scores (`RFC-C06-01`); C17 runs discovery |
| Authorizing a `(Strategy x Broker)` for live money | [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md) | C06 allocates *only* within C18-approved active certificates |
| Hard portfolio emergency kill switch & flat-all | [C19 Kill Switch](C19_failsafe_kill_switch.md) | C06 can trigger `HALTED_HEDGE`, never overrides C19 kill latch |
| Computing SPAN margin or statutory fees | [C03 RMS](C03_indian_rms_span_charges.md) | C03 clamps final C06 weights against live SPAN headroom |

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Precondition | Exact Startup / Runtime Verification | Exact Deterministic Fallback if Violated |
|---|---|---|---|
| `PRE-C06-01` | Option chain provides ATM `±15` strikes for GEX | Check `valid_gex_strikes >= 12` per snapshot for `NIFTY`, `BANKNIFTY`, `FINNIFTY`, `SENSEX` | Mask GEX emission dimension (`marginalize out` missing feature in Student-t likelihood) and increase uncertainty penalty `0.75x` |
| `PRE-C06-02` | India VIX & FII/DII inputs are fresh from C13 | Check `now_ns - vix_ts_ns <= 120_000_000_000` (2 min) during market hours | Marginalize missing Macro dimension in HMM forward step + scale cap `0.75x` + fire C12 P2 alert |
| `PRE-C06-03` | HMM parameter matrices valid (`A` stochastic, `Sigma` PD) | Assert every row of `A` sums to `1.0 ± 1e-6` and Cholesky of `Sigma_j` succeeds at startup | Refuse corrupted model; revert to last verified regime artifact + C12 P1 alert |
| `PRE-C06-04` | C10 exchange calendar flags loaded for current trading day | Verify `C10::calendar_as_of(today)` present before `09:00 IST` | Block `EVENT_EXPIRY` prior boost and emit C12 P1 warning |
| `PRE-C06-05` | Hysteresis bands satisfy deadband width `>= 0.15` | Startup assertion `enter_prob - exit_prob >= 0.15` | Fail fast at service boot with `ConfigError::InvalidHysteresisBand` |
| `PRE-C06-06` | Only C18-approved strategies enter live allocation pool | Verify valid C18 Promotion Certificate per strategy before assigning `ACTIVE`/`SCALED` | Force unapproved strategy strictly into `SHADOW` (`0` capital) |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All v1 functional requirements (`FR-C06-01` through `FR-C06-06`), exact 6-state Macro & 4-state Intraday taxonomies (plus the canonical **5-regime anti-catastrophic-forgetting projection** for [C05](C05_strategy_ml_runtime_management.md) contextual bandits & Offline RL: `TREND` = `LOW_VOL_TREND`∪`HIGH_VOL_TREND`, `CALM_MEAN_REVERT`, `HIGH_VOL_CHOP`, `CRASH_PANIC`, `EVENT_EXPIRY`), forward-only HMM filtering, Adams-MacKay BOCPD with asymmetric `>= 0.85` shock bypass, hysteresis bands, Normal-Inverse-Gamma Bayesian Affinity Matrix, and C15 Accelerate/AMX correlation-capped volatility-targeted allocator are **100% specified in v1 with zero omissions**.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Unconstrained Markowitz Mean-Variance Optimization:** Permanently excluded in favor of correlation-capped inverse-volatility targeting to avoid covariance inversion blowups.
- **Optional Nullable Cross-Market Dimensions (Included in v1 Schema):** `MacroObsVector` already accepts optional nullable external macro columns (e.g., global rates/volatility) marginalized cleanly in Student-t log-space when absent — zero v2+ schema migration required.
- **5-Regime Bandit/RL Hook Alignment (`ADR-C05-04`, Included in v1):** Exports canonical `RegimeBucket5` (`0..=4`) alongside `macro_probs[6]` and `intraday_probs[4]` so C05 `LinUCB`/Thompson contextual bandits and the `rl_ope_evaluations` (`m0023`) **5-regime anti-catastrophic-forgetting matrix** (max `-5%` drop per bucket) share exact regime boundaries across backtest, shadow, and live.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates & Modules
- `crates/tf-regime/src/taxonomy.rs` — `MacroRegime` (6 states), `IntradayRegime` (4 states), `RegimeVector`, `DeploymentState`.
- `crates/tf-regime/src/hmm_forward.rs` — Strictly forward-only Student-t HMM filter (zero backward/Viterbi functions compiled into runtime crate).
- `crates/tf-regime/src/bocpd.rs` — Adams-MacKay NIG run-length tracker (`R_max = 250`, zero heap allocations on hot path).
- `crates/tf-regime/src/hysteresis.rs` — Dual-threshold (`0.70 / 0.45`) + dwell timer + asymmetric BOCPD de-risk bypass.
- `crates/tf-regime/src/affinity.rs` — Normal-Inverse-Gamma Bayesian updater + underserved regime reporter (`RFC-C06-01`).
- `crates/tf-regime/src/allocator.rs` — C15 Accelerate/AMX covariance bridge, `0.65` correlation clustering, and `12%` annualized vol targeting.

### 6.2 Exact Rust Structs, Enums & Traits
```rust
use tf_core::{InstrumentKey, Paise};

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MacroRegime {
    LowVolTrend = 0, HighVolTrend = 1, CalmMeanRevert = 2,
    HighVolChop = 3, CrashPanic = 4, EventExpiry = 5,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntradayRegime {
    OpenDrive = 0, PosGexPin = 1, NegGexAmp = 2, LiquidityStress = 3,
}

/// Canonical probabilistic regime snapshot consumed by C05 (context features) and C07 (playbook selection).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RegimeVector {
    pub ts_ns: i64,
    pub underlying: InstrumentKey,
    pub macro_probs: [f32; 6],          // 6 Macro states (sum == 1.0 +/- 1e-6)
    pub intraday_probs: [f32; 4],       // 4 Intraday states (sum == 1.0 +/- 1e-6)
    pub active_macro: MacroRegime,
    pub active_intraday: IntradayRegime,
    pub gex_paise: Paise,               // Dealer GEX from C01/C04
    pub gex_adv_ratio: f32,             // GEX / 20d ADV notional
    pub calendar_flags: u16,            // C10 deterministic event bitmask
    pub changepoint_prob: f32,          // Adams-MacKay BOCPD P(r_t <= 2 | y_{1:t})
    pub shock_bypass_active: bool,
    pub unknown_tail_flag: bool,
    pub cas_lockout_active: bool,       // CAS lockout regime guard (forces DrainOnly, zero new entries)
    pub regime_compat_bps: u16,         // 0..=10_000 -> feeds C16 Top-20 conviction ranking
    pub structure_align_bps: u16,       // 0..=10_000 -> live market structure alignment for Zerodha/Dhan/Fyers
    pub confidence: f32,
}

impl RegimeVector {
    /// Packs C06 regime context into slots [32..39] of the shared C04/C05/C08 64D state_vec.
    pub fn to_state_slots(&self) -> [f32; 8] {
        [
            self.macro_probs[0], self.macro_probs[1], self.macro_probs[2],
            self.macro_probs[3], self.macro_probs[4], self.macro_probs[5],
            self.changepoint_prob, self.gex_adv_ratio.clamp(-5.0, 5.0),
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AffinityCell {
    pub strategy_id: uuid::Uuid,
    pub ml_model_hash: [u8; 32],
    pub regime_key: String, // "HIGH_VOL_TREND|NEG_GEX_AMP"
    pub n_oos: u32,
    pub n_live: u32,
    pub mu_n: f64,
    pub kappa_n: f64,
    pub alpha_n: f64,
    pub beta_n: f64,
    pub affinity_lcb: f64,
}

/// Canonical deployment directive consumed by C09 Kernel and C07 Position Management.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum DeploymentDirective {
    Active,
    Scaled(f32),      // Weight in (0.0, 1.0]
    DrainOnly,        // Blocks new entries & immediately freezes C07 pyramid adds
    Shadow,           // Zero live capital; counterfactual tracking in C08
    HaltedHedge,      // BOCPD >= 0.85 / CrashPanic / LiquidityStress defense
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyAllocation {
    pub ts_ns: i64,
    pub strategy_id: uuid::Uuid,
    pub directive: DeploymentDirective,
    pub capital_budget_paise: Paise,
    pub reason: String,
}

/// Weekly feedback report feeding C17 AutoFactory Stage 1 gap_score calculation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnderservedRegimeReport {
    pub as_of_date_ist: String,
    pub underlying: String,
    pub macro_regime: MacroRegime,
    pub intraday_regime: IntradayRegime,
    pub regime_freq: f32,               // Trailing 252-day time share (C17 Stage 1 factor 1)
    pub active_strategy_coverage: f32,  // min(1.0, active_live / target_per_regime) (factor 2)
    pub max_active_affinity_lcb: f32,
    pub diversification_weight: f32,    // 1.0 - max_abs_corr_with_live_portfolio (factor 3)
}
```

### 6.3 Exact PostgreSQL 17 DDL + Valkey / NATS / Parquet Contracts
```sql
CREATE TABLE regime_history (
    ts_ns                  BIGINT NOT NULL,
    underlying_key         BIGINT NOT NULL,
    macro_probs            REAL[] NOT NULL CHECK (array_length(macro_probs, 1) = 6),
    intraday_probs         REAL[] NOT NULL CHECK (array_length(intraday_probs, 1) = 4),
    active_macro           TEXT NOT NULL,
    active_intraday        TEXT NOT NULL,
    gex_paise              BIGINT NOT NULL,
    gex_adv_ratio          REAL NOT NULL,
    changepoint_prob       REAL NOT NULL,
    shock_bypass_active    BOOLEAN NOT NULL,
    unknown_tail_flag      BOOLEAN NOT NULL,
    calendar_flags         SMALLINT NOT NULL,
    PRIMARY KEY (ts_ns, underlying_key)
);

CREATE TABLE regime_affinity_matrix (
    strategy_id            UUID NOT NULL,
    ml_model_hash          BYTEA NOT NULL CHECK (octet_length(ml_model_hash) = 32),
    regime_key             TEXT NOT NULL,
    n_oos                  INTEGER NOT NULL DEFAULT 0,
    n_live                 INTEGER NOT NULL DEFAULT 0,
    mu_n                   DOUBLE PRECISION NOT NULL,
    kappa_n                DOUBLE PRECISION NOT NULL,
    alpha_n                DOUBLE PRECISION NOT NULL,
    beta_n                 DOUBLE PRECISION NOT NULL,
    affinity_lcb           DOUBLE PRECISION NOT NULL,
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (strategy_id, ml_model_hash, regime_key)
);

CREATE TABLE regime_transitions (
    transition_id          UUID PRIMARY KEY,
    ts_ns                  BIGINT NOT NULL,
    horizon                TEXT NOT NULL CHECK (horizon IN ('MACRO', 'INTRADAY')),
    from_state             TEXT NOT NULL,
    to_state               TEXT NOT NULL,
    trigger_prob           REAL NOT NULL,
    dwell_elapsed_sec      INTEGER NOT NULL,
    bocpd_bypass           BOOLEAN NOT NULL,
    affected_strategies    JSONB NOT NULL
);
```
- **Valkey Keys (`tf:c06:*`):** `tf:c06:regime:latest:{underlying_key}` (JSON `RegimeVector`, no TTL); `tf:c06:directives:active` (Hash: `strategy_id -> StrategyAllocation` carrying `DeploymentDirective`).
- **NATS JetStream Subjects (`tf.*`):** Consumes `tf.ticks.l5.*`, `tf.bars.*`, `tf.greeks.*`, `tf.ledger.events`, `tf.rules.snapshot.updated`, `tf.certs.updated`; publishes `tf.regime.state` (every bar/GEX update & immediate shock alerts), `tf.regime.directives`, and `tf.alerts.emit.p1` (BOCPD shock `>= 0.85` / `HaltedHedge` / corrupt HMM artifact).
- **Parquet Layout (C13 Gold):** `gold/c06_regime_vectors/underlying={SYM}/year={YYYY}/part-*.parquet` (Zstd level 3, bit-exact causal historical regime vectors).

### 6.4 Exact Internal & OpenAPI 3.1 Interfaces
- **Internal Rust API (`crates/tf-regime`):**
  - `RegimeEngine::step(&mut self, obs: &RegimeObs) -> RegimeVector`
  - `PortfolioAllocator::allocate(&self, vec: &RegimeVector, eligible: &[StrategySlot], cov: &CovMatrix) -> Vec<StrategyAllocation>` (computes shrunk covariance via `C15::ComputeBackend::matmul_cov_amx`, enforces `max_portfolio_corr = 0.65`, and emits `DeploymentDirective`)
  - `AffinityMatrix::build_underserved_report(&self, hist_252d: &RegimeHistory) -> Vec<UnderservedRegimeReport>`
- **REST / OpenAPI 3.1 (`api-gateway` -> `trading-engine`):**
  - `GET /api/v1/regime/current` — Live 6-Macro + 4-Intraday probability vectors, GEX, BOCPD `changepoint_prob`, and dwell timers.
  - `GET /api/v1/regime/affinity-matrix` — Full `(Strategy x ML x Regime)` Bayesian posterior table + `UnderservedRegimeReport` rankings.
  - `GET /api/v1/regime/allocations` — Active `StrategyAllocation` / `DeploymentDirective` weights, pairwise correlation clusters (`<= 0.65`), and portfolio annualized vol vs `12%` target.

### 6.5 Cross-Cluster Integration & Handshake Matrix
| Direction | Peer Component | Exact Struct / Trait / NATS / Valkey / SQL Handshake | Failure-Propagation & Fallback Behavior |
|---|---|---|---|
| **Upstream Producer** | [C01 Black-76](C01_broker_gateway_market_data.md) & [C04 Discovery](C04_automated_strategy_discovery.md) | Consumes `TickL5` (`tf.ticks.l5.*`), `tf.bars.*`, `tf.greeks.*`, `DealerGEX`, `VRP`, and `BaseSignal` | `< 12` valid GEX strikes marginalizes missing GEX emission dimension and applies `0.75x` uncertainty scale |
| **Upstream Producer** | [C10 Bi-Temporal Rules](C10_bitemporal_market_rules_ledger.md) & [C13 Lakehouse](C13_medallion_data_pipeline.md) | Consumes `calendar_flags: u16` (`tf.rules.snapshot.updated`) and India VIX / FII-DII feeds (`tf.lakehouse.partition.sealed`) | Stale VIX (`> 2m`) marginalizes Macro feature, caps scale `0.75x`, emits C12 P2; missing calendar disables `EventExpiry` prior boost + P1 |
| **Upstream Producer** | [C15 Apple Silicon Compute](C15_apple_silicon_compute_engine.md) | Calls `ComputeBackend::matmul_cov_amx()` (`cblas_dsyrk` on macOS AMX / exact `f64` `CpuSimdBackend` on Linux cloud VM) for `M x M` shrunk covariance; tile/batch caps adapt automatically via single-host **`host_probe`** (`MetalBackend` on macOS, `CpuSimdBackend` on Linux cloud VM — works on M2 Air, M4 Pro, M5 Max, or any unknown host) with **identical numerical accuracy and trained model quality** | Transparent fallback to `CpuSimdBackend` exact `f64` BLAS (`< 200 µs` for `M <= 64`) with zero precision drift; zero multi-Mac LAN assumption |
| **Upstream Producer** | [C22 Instrument Screener](C22_autonomous_instrument_screener.md) | Regime tracking and Bayesian affinity matrix scope strictly to C22 `ActiveUniverseSnapshot` (**Top-20 active intraday `MIS` candidates per broker, `<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX** across `Zerodha EQ`, `Dhan F&O`, `Fyers MCX`) | Tier demotions remove un-pinned symbols cleanly only after C18/C02/C17 pinning checks clear (`RACE-20`); CAS lockout guard blocks new entries during auction windows |
| **Bidirectional** | [C08 Decision Ledger](C08_decision_ledger_post_exit_rl.md) | Consumes closed live/shadow outcomes (`tf.ledger.events`) to update Bayesian NIG `AffinityCell`; writes `RegimeVector` into `decision_ledger.regime_vector` & `state_vec[32..39]` | Thin live cells (`n_live == 0`) shrink automatically toward `mu_0 = 0.0` via `kappa_0 = 20.0`, entering `Scaled(<= 0.35)` |
| **Downstream Consumer** | [C05 Strategy ML](C05_strategy_ml_runtime_management.md) | Supplies `RegimeVector` in-process (C09) and via `tf.regime.state` to populate `state_vec[32..39]` context features | Deterministic zero-alloc pass inside C09; NATS lag never impacts P-core ML scoring |
| **Downstream Consumer** | [C07 Position Management](C07_position_management.md) | Supplies `RegimeVector` + `DeploymentDirective::{Active, Scaled(f32), DrainOnly, Shadow, HaltedHedge}` (`tf.regime.directives`) for playbook selection | Trending -> Pyramiding/Runners; Choppy/Pos-GEX -> Scale-Out/Rolling; `DrainOnly`/`HaltedHedge` freezes all new adds immediately |
| **Downstream Consumer** | [C09 Unified Kernel](C09_unified_deterministic_kernel.md) | Runs `RegimeEngine::step` + `PortfolioAllocator::allocate` synchronously at Step 5 (`< 50 µs` p99, forward-only causal) | Corrupt HMM matrix rejected at startup (`PRE-C06-03`); falls back to last verified model + `tf.alerts.emit.p1` |
| **Downstream Consumer** | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | Exports weekly `UnderservedRegimeReport` (`regime_freq`, `active_strategy_coverage`, `diversification_weight`) feeding C17 Stage 1 `gap_score` | Regimes with `regime_freq < 0.05` skipped cleanly; `0` positive-LCB cells allocate `100%` cash (`DrainOnly`) and boost C17 gap priority |
| **Bidirectional** | [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md) & [C16 Constraints](C16_user_constraints_policy_engine.md) | Reads `tf.certs.updated` and enforces `max_portfolio_corr = 0.65` matching C18 `tf.c18.max_portfolio_corr = 0.65` + C03/C16 caps | Unapproved strategies forced strictly to `DeploymentDirective::Shadow` (`capital_budget_paise == 0`) |
| **Downstream Consumer** | [C12 Alerts](C12_notification_alerting_engine.md) & [UI](UI_operator_command_center.md) | Publishes `tf.regime.state`, `tf.regime.directives`, `tf.alerts.emit.p1` (BOCPD shock `changepoint_prob >= 0.85`), and Valkey `tf:c06:*` | Asymmetric shock bypass triggers `HaltedHedge` / `DrainOnly` + P1 alert within `<= 3` bars |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

#### Annotated Crate & Service File Tree (`#![forbid(unsafe_code)]`)
```text
crates/tf-regime/
├── Cargo.toml                         # [lints] workspace = true; zero backward/Viterbi code compiled into runtime
└── src/
    ├── lib.rs                         # RegimeEngine, PortfolioAllocator, RegimeVector, DeploymentDirective
    ├── taxonomy.rs                    # MacroRegime (6 states), IntradayRegime (4 states), RegimeVector::to_state_slots
    ├── hmm_forward.rs                 # Strictly forward-only Student-t (df=5) log-sum-exp filter + Mahalanobis tail guard
    ├── bocpd.rs                       # Adams-MacKay NIG run-length recursion (fixed stack/arena R_max=250, 0 allocs)
    ├── hysteresis.rs                  # 0.70/0.45 dual-threshold + 15m/1d dwell + asymmetric BOCPD >= 0.85 de-risk bypass
    ├── affinity.rs                    # Normal-Inverse-Gamma (kappa_0=20) Bayesian updater + UnderservedRegimeReport
    └── allocator.rs                   # Ledoit-Wolf shrinkage via C15 matmul_cov_amx/faer, 0.65 cluster cap, 12% vol target

services/ml-service/src/train/hmm_fit.rs      # Offline purged-WFO Student-t EM parameter fitter (strictly off-hot-path)
services/trading-engine/src/regime_slot.rs    # C09 Step-5 inline caller (< 50 us p99) + Valkey/NATS telemetry fan-out
services/research-worker/src/regime_replay.rs # Bit-identical C09 backtest regime replay & multi-year ablation runner
```

#### `deny.toml`-Verified Pure-Rust Crate Stack ([Pillar 4](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md))
| Crate / Backend (Workspace Pinned) | License (`deny.toml`) | Exact C06 Responsibility | Dual-Arch Parity & Constraint |
|---|---|---|---|
| `ndarray 0.17` (scaffold-pinned) | `MIT OR Apache-2.0` (**PASS**) | Dense `K × K` HMM transition matrices (`6×6`, `4×4`), Cholesky precision factors, and `M × M` strategy return panels | Identical pure-Rust tensor representation on macOS ARM64 & Linux CI |
| `statrs 0.19.1` | `MIT` (**PASS**) | Multivariate Student-t (`df = 5`) log-densities, Gamma/Digamma functions (`bocpd.rs`), and NIG LCB quantiles (`affinity.rs`) | Pure Rust `f64` log-space (`log-sum-exp`) eliminating underflow on `20σ` gaps |
| `tf-compute` -> `Accelerate` AMX (`tf-sys-apple`) + `faer 0.21.6` | `MIT OR Apache-2.0` / `MIT` (**PASS**) | `ComputeBackend::matmul_cov_amx()` (`cblas_dsyrk` on Apple Silicon AMX; pure-Rust `faer 0.21.6` SIMD BLAS on Linux CI / fallback) for `M <= 64` covariance (`< 200 µs`) | `tf-regime` stays `100%` `#![forbid(unsafe_code)]`; macOS AMX FFI strictly quarantined in `tf-sys-apple` |
| `tf-core`, `tf-rules`, `tf-black76` | Workspace safe (**PASS**) | Fixed-point `Price(i64)` / `Paise(i64)`, `InstrumentKey(u64)`, C10 `calendar_flags: u16`, and ATM NIFTY IV fallback (`BACKFILL_SYNTH = 3`) | Zero ambient clocks or I/O (`ARCH-01` enforced) |

#### `rust-app-scaffold v1.2.3` Reuse & Governance Anchors
- **Workspace & Toolchain Inheritance:** Rust `1.100.1`, Edition `2024`, Cargo `resolver = "3"`, `rust-version = "1.95"`, `[lints] workspace = true` registered at `# FACTORY_ANCHOR:workspace_members` ([Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md)).
- **Scaffold Crate Reuse:** Reuses `app-ml` (`ndarray 0.17` & artifact version metadata), `services/ml-service` (offline purged-WFO HMM fitting on `com.truefill.ml-service` / `truefill-ml-service`), `app-pools` (PG17/Valkey/NATS pools), `app-telemetry` (`tf_c06_*` Prometheus gauges & transition traces), and `app-migrations` (`m0015_tf_c06_regime_and_c07_position_mgmt.rs` anchored at `FACTORY_ANCHOR:migration_mods` / `migration_list`, reversible under `make check-migrations`).
- **`crates/arch-tests` Enforcement:** `ARCH-01` (`syn 2.0` AST ban on `SystemTime`/`Instant::now`/`HashMap`/`thread_rng`/I/O in `crates/tf-regime/src/**`), `ARCH-02` (`unsafe_code = "forbid"` — zero direct `unsafe` in `tf-regime`), `ARCH-11` (no `Paise` in Metal kernels), and `ARCH-12` (`cargo deny check` + layer hygiene).
- **Pre-Market Warmup & Hybrid Runtime:** Runs inline on P-Core `com.truefill.trading-engine` (`< 50 µs` p99, hydrated by `DAG_PRE_MARKET_READINESS` `C06 Warmup` node at `08:30–08:50 IST`) while offline EM re-fitting runs exclusively on E-Core `com.truefill.ml-service` (or Docker `truefill-ml-service` in Linux CI).
- **Scaffold Lifecycle & Hygiene:** `crates/tf-regime` sets `publish = false` (`S1`); host binaries (`tf-ml-service`, `tf-trading-engine`, `tf-research-worker`) boot via `app_config::bootstrap_service_config`, shut down cleanly on `app_http::shutdown_signal`, and attach `tracing::Instrument` to async HMM-fit/telemetry tasks.
- **Deep Math & Implementation Plan:** [C05 / C06 / C07 Sub-Spec](subspecs/C05_C06_C07_ml_regime_position_math.md) | [Phase 4 — C05 ML, C06 Regime & C17 AutoFactory](../implementation_plan/phase4/P4_f3_f4_c06_regime_c17_autofactory.md) (`tf-p4-f3`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Causal Dual-Horizon Detection & Correlation-Capped Allocation Pipeline
```mermaid
flowchart TB
  subgraph INPUTS["Strictly Causal Live / Replay Inputs"]
    MKT["Macro: India VIX | VRP |\nHurst | Breadth | FII-DII"]
    MIC["Micro: L5 Spread/Depth |\nBlack-76 GEX | Session Phase"]
    CAL["C10 Calendar Flags:\nExpiry | RBI | Budget | Gap"]
  end

  MKT --> HMM["Forward-Only Student-t HMM\nalpha_t(j) = b_j(x_t) * sum(alpha_{t-1} * A)"]
  MIC --> BOCPD["Adams-MacKay BOCPD\n(Run-Length NIG Recursion, R_max=250)"]
  CAL --> VEC["RegimeVector\n(6 Macro + 4 Intraday + GEX +\nCalendar Flags + changepoint_prob)"]
  HMM --> VEC
  BOCPD --> VEC

  VEC --> HYS{"Hysteresis (0.70 / 0.45)\n& Dwell Guard (15m / 1d)\nOR changepoint_prob >= 0.85?"}
  HYS -->|"Below Band / Dwell Active"| KEEP["Hold Current Allocation\n(Zero Boundary Whipsaw)"]
  HYS -->|"Confirmed Shift"| AFF["Bayesian NIG Affinity Matrix\n(Small-n Shrinkage -> LCB Score)"]
  HYS -->|"changepoint_prob >= 0.85 (De-Risk)"| SHOCK["Fast Asymmetric Brake:\nDrainOnly / HaltedHedge\n+ tf.alerts.emit.p1"]
  AFF --> CORR["C15 matmul_cov_amx (cblas_dsyrk)\nmax_portfolio_corr <= 0.65 | 12% Vol"]
  CORR --> DIR["DeploymentDirective:\nActive | Scaled(f32) | DrainOnly | Shadow"]
  DIR --> C09["C09 Kernel -> C05 (Context [32..39])\n& C07 (Playbook / Freeze Adds)"]
  SHOCK --> C09

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ml fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef exec fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef shock fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef hold fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class MKT,MIC,CAL in
  class HMM,BOCPD,VEC,AFF ml
  class HYS,CORR gate
  class DIR,C09 exec
  class SHOCK shock
  class KEEP hold
```

### 7.2 Per-Strategy Deployment Lifecycle State Machine
```mermaid
stateDiagram-v2
  [*] --> Shadow
  Shadow --> Active : Affinity LCB > 0 + Regime >= 0.70 + Dwell OK + C18 Cert
  Shadow --> Scaled : Ambiguous regime or thin n_eff < 15 + C18 Cert
  Active --> Scaled : Confidence dips or Unknown-Tail (cap 0.25x)
  Scaled --> Active : Regime >= 0.70 + Dwell elapsed + Corr OK
  Active --> DrainOnly : Regime <= 0.45 + Dwell elapsed (unfavorable)
  Scaled --> DrainOnly : Regime <= 0.45 + Dwell elapsed (unfavorable)
  Active --> HaltedHedge : BOCPD >= 0.85 or CRASH_PANIC / LIQUIDITY_STRESS
  Scaled --> HaltedHedge : BOCPD >= 0.85 or CRASH_PANIC / LIQUIDITY_STRESS
  HaltedHedge --> DrainOnly : Shock subsides (< 0.45) + Dwell elapsed
  DrainOnly --> Shadow : Open positions cleanly closed to flat
  DrainOnly --> [*]

  classDef ok fill:#dcfce7,stroke:#15803d,color:#14532d
  classDef scale fill:#dbeafe,stroke:#1d4ed8,color:#1e3a8a
  classDef drain fill:#fef3c7,stroke:#b45309,color:#78350f
  classDef halt fill:#ffe4e6,stroke:#be123c,color:#881337
  classDef shad fill:#f1f5f9,stroke:#334155,color:#0f172a

  class Active ok
  class Scaled scale
  class DrainOnly drain
  class HaltedHedge halt
  class Shadow shad
```

### 7.3 Asymmetric Shock De-Risking Sequence (BOCPD Bypass)
```mermaid
sequenceDiagram
  autonumber
  participant C01 as C01 L5 / Greeks
  participant C06 as C06 Regime Engine
  participant C09 as C09 Kernel
  participant C07 as C07 Position Mgmt
  participant C12 as C12 Alerting

  rect rgb(219, 234, 254)
    C01->>C06: Flash-crash bar (-1.8% in 2m, VIX +22%, spread z=3.4)
  end
  rect rgb(255, 228, 230)
    C06->>C06: BOCPD run-length resets -> changepoint_prob = 0.91 (>= 0.85)
    C06->>C06: Bypass 15m dwell strictly for de-risking (never ramp-up!)
    C06->>C09: Publish tf.regime.state + tf.regime.directives (HaltedHedge / DrainOnly)
    C06->>C12: Fire P1 Alert on tf.alerts.emit.p1 (BOCPD Shock Detected)
  end
  rect rgb(254, 243, 199)
    C09->>C07: Freeze pyramid adds; evaluate protective hedges / orderly wind-down
    C07-->>C09: Risk-reducing hedge/exit orders via C03 -> C02
  end
```

### 7.4 State Transition Guard Table
| From State | To State | Exact Guard Condition | Side Effect & Audit Target |
|---|---|---|---|
| `Shadow` | `Active` | Valid C18 cert AND `active_prob >= 0.70` AND `dwell_ok` AND `affinity_lcb > 0` AND `n_eff >= 15` | Allocate weight via C15 allocator; record `regime_transitions` |
| `Shadow` | `Scaled` | Valid C18 cert AND `active_prob >= 0.55` AND (`n_eff < 15` OR ambiguous top-2 states) | Allocate capped probe weight `<= 0.35` |
| `Active` | `Scaled` | `unknown_tail_flag == true` OR `corr_cluster_cap` trims weight OR `0.45 < prob < 0.70` | Reduce new-entry budget smoothly; keep open positions untouched |
| `Active` / `Scaled` | `DrainOnly` | `prob <= 0.45` AND `dwell_ok` (OR `BOCPD >= 0.85` for medium-risk strategies) | Block new entries; allow C05/C07 exits & risk-reducing rolls |
| `Active` / `Scaled` | `HaltedHedge` | `changepoint_prob >= 0.85` OR `CRASH_PANIC >= 0.70` OR `LIQUIDITY_STRESS >= 0.70` | Immediate dwell bypass; emit `tf.alerts.emit.p1`; notify C07/C03 hedge rules |
| `HaltedHedge` | `DrainOnly` | `changepoint_prob < 0.45` AND `CRASH_PANIC < 0.45` AND `dwell >= 15m` | Transition to orderly wind-down (no abrupt re-entry) |
| `DrainOnly` | `Shadow` | `open_position_qty == 0` for all legs of strategy | Release capital budget; continue counterfactual shadow tracking |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Edge Case & Failure Mode Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C06-01` | Backward smoother (`beta_t` / Viterbi) accidentally introduced in backtest | CI prefix-truncation test (`vec(bars[..t])[t] != vec(bars[..t+50])[t]`) | Compile-time separation: `tf-regime` runtime crate exports forward filter only | CI hard-fails build immediately; Owner: `tf-regime` |
| `EC-C06-02` | Boundary flip-flop whipsaw (`prob` oscillating `0.51 <-> 0.49`) | Regime transition counter `> 4/day` | Hysteresis deadband (`0.70` enter / `0.45` exit) + dwell timers (`15m` / `1d`) | Eliminates boundary churn automatically; Owner: C06 |
| `EC-C06-03` | Sudden RBI / Budget / Flash-Crash shock occurs mid-dwell | `changepoint_prob >= 0.85` | Asymmetric bypass skips dwell timer strictly to enter `DeploymentDirective::DrainOnly`/`HaltedHedge` | Fire `tf.alerts.emit.p1`; require normal dwell to re-arm; Owner: C06/C12 |
| `EC-C06-04` | Unseen extreme tail event (2020 `-10%` lower circuit) | `min_j Mahalanobis(x_t, j) > 4.5` | Set `unknown_tail_flag = true`; clamp all active weights to `DeploymentDirective::Scaled(0.25)` defensive cap | Operator reviews; C17 logs regime coverage gap; Owner: C06/Operator |
| `EC-C06-05` | Three approved strategies stack identical long NIFTY Delta/Vega | C15 `matmul_cov_amx` (`cblas_dsyrk`) correlation matrix shows `Corr_ij > max_portfolio_corr (0.65)` | Group into single cluster capped at `max_cluster_weight = 0.35`, trimming weakest LCB | Preserves true portfolio diversification (matches C18 `0.65` gate); Owner: C06 |
| `EC-C06-06` | India VIX or FII/DII feed stalls or lags `> 2 min` | C13 freshness monitor flags stale timestamp | Marginalize missing feature in Student-t density; clamp scale `<= 0.75x`; C12 P2 alert | Auto-restores full dimensions when feed resumes; Owner: C13/C06 |
| `EC-C06-07` | Transition to `DRAIN_ONLY` while holding 4-leg Iron Condor | Strategy has open multi-leg option position | Block *new* entries while allowing C05/C07 to roll/close legs hedge-safely via C02 | Moves to `SHADOW` once net qty hits `0`; Owner: C06/C07 |
| `EC-C06-08` | Affinity cell has strong backtest (`Sharpe 2.5`) but `0` live trades | `n_live == 0`, `n_eff <= 15` | NIG shrinkage pulls `mu_n` toward `0.0` & widens uncertainty -> starts in `SCALED` probe | Scales smoothly to `ACTIVE` as C08 logs live/shadow wins; Owner: C06/C08 |
| `EC-C06-09` | Numerical underflow in HMM emission density on extreme `10-sigma` gap | `c_t = sum(alpha_tilde_t) < 1e-30` | Use heavy-tailed Student-t (`df = 5`) in log-space (`log-sum-exp` trick) | `0` `NaN`/`Inf` outputs even at `20-sigma` synthetic shock; Owner: `tf-regime` |
| `EC-C06-10` | BOCPD run-length array grows unbounded over multi-year backtest | `run_length > R_max (250)` | Truncate tail past `R_max = 250`, fold residual mass into bin `250`, re-normalize | Constant `O(250)` memory & `< 20 µs` update time forever; Owner: `tf-regime` |
| `EC-C06-11` | Near-singular covariance matrix when two strategies have identical returns | Cholesky / eigenvalue check `< 1e-8` | Apply Ledoit-Wolf shrinkage `delta_lw = 0.20` toward diagonal + `vol_floor = 0.02` | Always positive-definite, smooth weights; Owner: `tf-regime` |
| `EC-C06-12` | Expiry-day GEX flips sign rapidly around ATM strike pin | GEX crosses `0` multiple times within 10 minutes | Neutral deadband `[-gex_neutral_band..+gex_neutral_band]` + `15m` intraday dwell | Avoids false `POS_GEX_PIN <-> NEG_GEX_AMP` ping-pong; Owner: C06 |
| `EC-C06-13` | All strategies have `affinity_lcb <= 0` in `HIGH_VOL_CHOP` | Sum of positive raw weights `== 0.0` | Allocate `0.0%` capital (`100%` cash / `DRAIN_ONLY`), report underserved cell to C17 | Cash is an explicit valid regime allocation; Owner: C06/C17 |
| `EC-C06-14` | Portfolio vol `sigma_p` is tiny (`2%` ann) tempting `6×` leverage | `target_ann_vol / sigma_p > 1.0` | Strictly clamp `k_vol = min(1.0, target_ann_vol / sigma_p)` (never auto-leverages above `1.0x`) | Respects C03/C16 unleveraged capital ceiling; Owner: C06 |
| `EC-C06-15` | NATS `tf.regime.state` subscriber lags behind live trading loop | Subscriber backlog alert | C09 calls `tf-regime` synchronously in-process; NATS is pub-only telemetry/UI fan-out | Zero impact on live P-core decisions; Owner: C09/C06 |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped Concurrency & Race Condition Controls ([Concurrency & Continuity Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Scenario Affecting C06 | Exact Mitigation Protocol | Proof Gate |
|---|---|---|---|
| **`RACE-15`** | Midnight UTC rollover (`18:30 UTC`), NSE/BSE expiry days, or US-DST MCX close shifts (`23:30` vs `23:55 IST`) racing with `EVENT_EXPIRY` calendar prior boosts and `OPEN_DRIVE` (`09:15–09:45 IST`) session detection | `tf-regime` consumes strictly UTC `i64` timestamps and C10's immutable `Arc<RulesSnapshot>` `calendar_flags: u16` delivered at C09 Priority `4` (`RulesSpanUpdate`, strictly ahead of Priority `6` `TickL5` and Priority `7` `BarClose`). Session boundaries never use wall clocks (`ARCH-01`). | C10 `2020–2030` calendar & US-DST fixture suite (`100%` exact) |
| **`RACE-11`** | Concurrent C18 `PromotionCert` revocation or expiry arrives while C06 is computing new `StrategyAllocation` weights | Priority-3 `CertPolicyUpdate` runs strictly before Step-5 C06 allocation inside `C09::step()`; any strategy without a valid verified `CertCache` entry is unconditionally coerced to `DeploymentDirective::Shadow` (`capital_budget_paise = 0`, `PRE-C06-06`). | [C20 Drill 07](C20_chaos_verification_harness.md) + C06 C18-gate test (`0` uncertified allocations) |
| **`RACE-14`** | Overnight `DAG_NIGHTLY_PARQUET_COMPACT_GOLD` (`gold/c06_regime_vectors/`) or offline HMM EM re-fit in `com.truefill.ml-service` collides with `08:45 IST` Lane 3 preemption | Parquet writes and fitted HMM parameter artifacts commit strictly via `_staging/*.tmp -> fsync -> rename`; running `tf-trading-engine` loads HMM parameters only at explicit flat pre-market boundaries after Cholesky & stochasticity verification (`PRE-C06-03`). | Lane 3 `SIGKILL` drill (`0` corrupt Gold Parquet or HMM files) |
| **`RACE-17`** | `kill -9` mid-day crash truncates a trailing `TFWL` WAL frame during an active `HaltedHedge` / BOCPD shock transition | Boot truncates incomplete EOF frame (`CRC32C`), replays checkpoint + WAL (`< 3.0 s`) to restore exact HMM `alpha_t`, BOCPD run-lengths, and dwell timers, and leaves C19 `KILLED_FAIL_CLOSED` latched until operator TOTP re-arm. | [C20 Drill 06](C20_chaos_verification_harness.md) (`100%` identical BLAKE3 `state_hash`) |

#### Deterministic Continuity & Restart Recovery Proofs
1. **Exact HMM & BOCPD State Reconstruction on Restart:** On mid-day restart (`RACE-17`), C09 deserializes `RegimeEngine` state (`macro_alpha: [f64; 6]`, `intraday_alpha: [f64; 4]`, `bocpd_run_probs: [f64; 251]`, NIG `(mu_r, kappa_r, alpha_r, beta_r)` arrays, `active_macro`, `active_intraday`, `dwell_start_ts_ns`) from `kernel_checkpoints` and replays subsequent `TFWL` WAL bars bit-identically. On cold morning start, `DAG_PRE_MARKET_READINESS` executes the `C06 Warmup` node (`08:30–08:50 IST`) feeding trailing C13 Silver bars + C10 `calendar_flags` + `regime_affinity_matrix` NIG posteriors into `RegimeEngine::step()` so `alpha_t` and `R_max = 250` BOCPD statistics are 100% warmed before `09:15 IST`.
2. **India VIX & GEX Feed-Loss Continuity ([Async Pillar](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md)):** If all 3 segment-locked brokers (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX) drop the live `NSE:INDIAVIX:EQ:PERP:0:EQ` token for `> 5_000 ms`, C01 seamlessly substitutes synthetic 30-day ATM NIFTY Black-76 implied volatility (`tf-black76`, tagged `BACKFILL_SYNTH = 3`). If both live VIX and ATM IV are unavailable (`> 2 min`, `PRE-C06-02`) or `< 12` option strikes are valid (`PRE-C06-01`), `hmm_forward.rs` marginalizes out the missing dimension cleanly in Student-t log-space and applies the `0.75×` uncertainty scale cap with zero `NaN` propagation.

#### Quantitative Performance, Memory & Data-Integrity Bounds ([Perf & Integrity Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **Latency & Bounded Memory:** `RegimeEngine::step()` (6-state Macro + 4-state Intraday Student-t HMM + Adams-MacKay BOCPD truncated at `R_max = 250`) executes in **`< 50 µs` p99** with **`0` heap allocations** and constant **`O(250)` stack/struct memory (`< 16 KiB` total per underlying)**; `PortfolioAllocator::allocate()` solves `64 × 64` Ledoit-Wolf shrunk covariance via C15 `matmul_cov_amx` / `faer` in **`< 200 µs` p99**.
- **Data-Integrity Conservation Laws Enforced:**
  - **Law 1 (Monotonic Time):** Backward or late ticks clamped via `CLAMP_TS_AND_TAG` so dwell timers and BOCPD never observe negative $\Delta t$.
  - **Law 5 (Strict Forward-Only Causality):** Backward `beta_t`, Baum-Welch `gamma_t`, and Viterbi decoding do not exist inside `crates/tf-regime`; prefix-truncation CI asserts `|vec(bars[0..=t])[t] - vec(bars[0..=t+100])[t]| <= 1e-7` across `50,000` bars.
  - **Simplex & Numerical Conservation:** `abs(sum(macro_probs) - 1.0) <= 1e-6`, `abs(sum(intraday_probs) - 1.0) <= 1e-6`, `0` `NaN`/`Inf` under `20σ` shocks, `k_vol <= 1.0` (zero auto-leverage), and `sum_{m in corr_cluster} w_m <= 0.35`.

---

## 9. ADRs & RFCs

### `ADR-C06-01` — Probabilistic Forward-Only Vectors + Hysteresis Over Binary Regime Rules
- **Context:** Hard threshold switches (`ADX > 25`, `VIX > 20`) flip violently on boundary ticks, causing excessive switching slippage, fees, and broken multi-leg option structures.
- **Decision:** Model Macro (6-state) and Intraday (4-state) regimes via continuous forward-filtered Student-t HMM + BOCPD probability vectors guarded by `0.70/0.45` hysteresis bands, `15m/1d` dwell timers, and `DeploymentDirective::DrainOnly` transitions.
- **Alternatives Considered:** Rule-based ADX/VIX regime classifier (rejected: brittle, whipsaw-prone, poor shock response).
- **Consequences:** Smooth capital rotation, drastically lower turnover, and bit-identical causal backtest-to-live replay.

### `ADR-C06-02` — Asymmetric BOCPD Shock Bypass (Fast Brake, Slow Gas Pedal)
- **Context:** Enforcing a symmetric 15-minute dwell timer during a flash crash or sudden policy announcement exposes short-option and leveraged futures portfolios to catastrophic tail drawdowns.
- **Decision:** Permit `changepoint_prob >= 0.85` to bypass all dwell timers **strictly for de-risking** (`DeploymentDirective::DrainOnly` / `HaltedHedge`), while retaining full dwell + `0.70` probability confirmation for ramping capital up.
- **Alternatives Considered:** Symmetric short dwell (`2m`) for all switches (rejected: causes massive re-entry whipsaw).
- **Consequences:** Seconds-fast crash defense without sacrificing calm-market stability.

### `ADR-C06-03` — Normal-Inverse-Gamma Affinity Shrinkage + Correlation-Capped Vol Targeting
- **Context:** Naive Markowitz optimization over small-sample strategy cells over-allocates to noisy lucky backtests and stacks correlated directional bets.
- **Decision:** Shrink every `(Strategy x ML x Regime)` cell toward a `0.0` prior via Normal-Inverse-Gamma LCB scoring, cap correlated clusters (`Corr > max_portfolio_corr = 0.65` -> `<= 0.35` weight) using C15 `matmul_cov_amx` (`cblas_dsyrk`), and cap portfolio vol at `12%` annualized (`k_vol <= 1.0`).
- **Alternatives Considered:** Unconstrained Markowitz MVO or equal-weight top-N selection (rejected: unstable weights and hidden correlation concentration).
- **Consequences:** Robust out-of-sample portfolio Sharpe and controlled drawdown under regime shifts.

### `RFC-C06-01` — Underserved Regime Discovery Feedback Signal to C17 AutoFactory
- **Proposal:** Publish a weekly `UnderservedRegimeReport` exporting exact `(underlying, regime_id, regime_freq, active_strategy_coverage, max_active_affinity_lcb, diversification_weight)` tuples directly into [C17 AutoFactory Stage 1](C17_autonomous_alpha_loop.md), which computes the exact canonical `gap_score = regime_freq * (1.0 - active_strategy_coverage) * diversification_weight * capacity_fit` (skipping regimes with `regime_freq < 0.05`) to target C04 discovery campaigns where portfolio coverage is weakest.

### `RFC-C06-02` — Multi-Underlying Cross-Index Regime Consensus
- **Proposal:** Combine independent `NIFTY`, `BANKNIFTY`, and `SENSEX` intraday `RegimeVector` estimates via liquidity-weighted consensus (`0.50 * NIFTY + 0.35 * BANKNIFTY + 0.15 * SENSEX`) so a single-index constituent spike (for example, one bank earnings gap) does not falsely trigger portfolio-wide `CRASH_PANIC` for equity or MCX strategies.

---

## 10. Verification & Acceptance Criteria

### 10.1 Unit & Property Tests
- [ ] **100% Prefix-Truncation Causality Suite:** Feed `50_000` bars through `RegimeEngine::step`; assert `vec(bars[0..=t])[t] == vec(bars[0..=t+100])[t]` to `1e-7` tolerance for HMM and BOCPD.
- [ ] **Probability Simplex & Log-Space Stability Tests:** `10_000` fuzz inputs including `20-sigma` spikes produce `0` `NaN`/`Inf` and `abs(sum(probs) - 1.0) <= 1e-6`.
- [ ] **NIG Shrinkage & Correlation Cap Unit Tests:** Verify `n = 0` cell yields `mu_n == 0.0`, and two strategies with `Corr = 0.90` never exceed combined weight `0.35`.

### 10.2 Integration & Parity Tests
- [ ] **C09 Replay Parity:** Live `trading-engine` and offline `research-worker` produce bit-identical `RegimeVector` and `DeploymentDirective` streams over identical WAL replays.
- [ ] **C18 Gate Enforcement Test:** Unapproved strategies are forced strictly to `SHADOW` (`capital_budget_paise == 0`) regardless of high affinity score.
- [ ] **C07 `DRAIN_ONLY` Coordination Test:** Shifting an active Iron Condor strategy to `DRAIN_ONLY` blocks new entries while permitting risk-reducing hedge/exit orders.

### 10.3 Performance & Load Benchmarks
- [ ] **Online Update Latency:** `< 50 µs` p99 per `RegimeEngine::step` (both HMM + BOCPD `R_max = 250`) with `0` heap allocations on hot path.
- [ ] **Allocator Throughput:** `< 200 µs` p99 for `64 x 64` shrunk covariance + correlation clustering + vol-target solve on Apple Silicon via C15 AMX.

### 10.4 Statistical & Chaos Acceptance Gates
- [ ] **Flash-Crash Replay Drill:** Replaying a synthetic `-3%` 5-minute crash + `+40%` VIX spike trips `changepoint_prob >= 0.85` within `<= 3` bars, bypasses `15m` dwell, emits `DeploymentDirective::HaltedHedge`, and dispatches `tf.alerts.emit.p1`.
- [ ] **Boundary Whipsaw Noise Test:** Feeding synthetic `0.50 ± 0.12` noisy probability oscillation produces `0` ON/OFF transitions over 1,000 bars due to `0.70/0.45` hysteresis.
- [ ] **Multi-Year Portfolio Ablation:** Full C09 portfolio backtest (including 2020 crash, 2023 low-VIX grind, and expiry days) proves C06 Regime Router beats Static Equal-Weight by `>= +0.20` OOS Sharpe OR `>= 20%` MaxDD reduction net of turnover, L5 slippage, and C03/C10 fees.

### 10.5 Component Definition of Done (DoD — 8 Mandatory Gates)
Aligned verbatim with [Pillar — Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) Section 5, C06 is complete only when all 8 automated gates pass with recorded evidence:

| Gate | Name | Exact Verification Command & C06 Quantitative Pass Criteria |
|---|---|---|
| **Gate 1** | **Spec Parity** | 6-Macro / 4-Intraday enums, Student-t HMM forward recursion, Adams-MacKay BOCPD (`R_max = 250`, `>= 0.85` asymmetric bypass), `0.70/0.45` hysteresis, NIG `kappa_0 = 20`, `max_portfolio_corr = 0.65`, `12%` vol target, 3 SQL tables (`regime_history`, `regime_affinity_matrix`, `regime_transitions`), `tf:c06:*` Valkey keys, and `tf.regime.*` NATS subjects match this spec 1:1. |
| **Gate 2** | **Code Hygiene** | `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock` in `crates/tf-regime` and `services/ml-service/src/train/hmm_fit.rs`; spans log `strategy_id`, `decision_id`, and `mode`; typed `thiserror 2.0` errors only. |
| **Gate 3** | **Static, Arch & Deny** | `cargo clippy --workspace --all-targets -- -D warnings` (`0` warnings); `cargo test -p arch-tests` passes (`ARCH-01`, `ARCH-02`, `ARCH-11`, `ARCH-12`); `cargo deny check` confirms `ndarray 0.17`, `statrs 0.19.1`, `faer 0.21.6` pass; macOS ARM64 (`Accelerate` AMX) & Linux CI (`faer`) builds green. |
| **Gate 4** | **Unit, Property & Causality** | `cargo test -p tf-regime --lib` passes `100%`; `50_000`-bar prefix-truncation causality (`<= 1e-7`) passes; `10_000`-input `20σ` fuzz proves simplex `1.0 ± 1e-6` with `0` `NaN`/`Inf`; `0.65` correlation clustering, NIG shrinkage, and `enter_prob - exit_prob >= 0.15` startup assertions pass. |
| **Gate 5** | **Real-Infra Integration** | Integration tests against PG17, Valkey 8, NATS JS, and C13 Parquet prove reversible `m0015` (`make check-migrations`), C09 WAL bit-exact replay parity, C18 unapproved-strategy `Shadow` lock, C07 `DrainOnly` handoff, and `DAG_PRE_MARKET_READINESS` `C06 Warmup` hydration. |
| **Gate 6** | **Benchmarks & SLAs** | `criterion 0.8` proves `RegimeEngine::step < 50 µs` p99 (`dhat` `0` allocs) and `64 × 64` `PortfolioAllocator::allocate < 200 µs` p99 via C15 AMX/`faer`; multi-year ablation beats static equal-weight by `>= +0.20` OOS Sharpe OR `>= 20%` MaxDD reduction. |
| **Gate 7** | **Docs & OpenAPI** | `scripts/dump-and-diff-openapi.sh` + `make contracts` prove `0` drift for `GET /api/v1/regime/current`, `GET /api/v1/regime/affinity-matrix`, and `GET /api/v1/regime/allocations`; ADRs/RFCs synced in [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md). |
| **Gate 8** | **Solo-Ops & Chaos Ready** | Prometheus `tf_c06_*` regime/BOCPD/corr gauges scraped; `tf.alerts.emit.p1` wired for BOCPD shock `>= 0.85` and corrupt HMM rejection (`PRE-C06-03`); synthetic `-3%` / `+40%` VIX flash-crash drill (`<= 3` bars), boundary whipsaw drill (`0` flips), and VIX failover test all pass. |

### 10.6 Market Mood Paper UI Reference Screens (`64` Artboards / `16` Pages)
Full gallery in [C05](C05_strategy_ml_runtime_management.md#106-ai--market-mood-paper-ui-reference-screens-64-artboards--16-pages); primary regime & fallback views:

![AI & Market Mood — Active Models & Regime Vectors](../design/paper/screens/08-ai-and-market-mood/08-1-ai-market-mood-full-page-active-models.png)
![AI & Market Mood — Edge Cases & Safety Fallbacks](../design/paper/screens/08-ai-and-market-mood/08-2-ai-market-mood-edge-cases-safety-fallbacks.png)

---

## 11. Traversal

- **Previous:** [C05 — Strategy-Conditioned ML](C05_strategy_ml_runtime_management.md) | **Next:** [C07 — Position Management Engine](C07_position_management.md)
- **Deep Recursive Sub-Spec:** [C05 / C06 / C07 Sub-Spec — ML Tree Compiler, CQL RL, Causal Regime & House-Money Position Math](subspecs/C05_C06_C07_ml_regime_position_math.md)
- **Related Deep Sub-Specs:** [C04 Sub-Spec — Causal Features & Gauntlet](subspecs/C04_causal_features_ir_and_gauntlet_math.md) | [C09 Sub-Spec — Kernel WAL & Replay](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)
- **Implementation Plans & Beads:** [P4 — C05 ML, C06 Regime & C17 AutoFactory](../implementation_plan/phase4/P4_f3_f4_c06_regime_c17_autofactory.md) (`tf-p4-f3`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Coding & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Perf & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [API Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md) | [Async Events & Jobs](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Connected:** [C01 Black-76](C01_broker_gateway_market_data.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C04 Strategy Discovery](C04_automated_strategy_discovery.md) | [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C13 Lakehouse](C13_medallion_data_pipeline.md) | [C15 Apple Silicon](C15_apple_silicon_compute_engine.md) | [C16 Constraints](C16_user_constraints_policy_engine.md) | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C22 Instrument Screener](C22_autonomous_instrument_screener.md) | [UI Cockpit](UI_operator_command_center.md)
