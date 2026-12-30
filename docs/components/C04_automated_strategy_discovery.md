# C04 — Automated Strategy Discovery & Creation Engine

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C04` |
| **Build Phase** | Phase 3 |
| **Primary Crate** | `crates/tf-strategy` |
| **Helper Modules** | `tf_strategy::features`, `tf_strategy::ir`, `tf_strategy::payoff`, `tf_strategy::evolution`, `tf_strategy::gauntlet` |
| **Service Binaries** | `tf-research-worker` (`services/research-worker` — discovery, IC screening, 6-stage gauntlet); `tf-trading-engine` (`services/trading-engine` — compiled `< 15 µs` `StrategyIr` evaluation inside C09) |
| **Docker / macOS `launchd`** | Native macOS `com.truefill.research-worker` (E-Core `QOS_CLASS_UTILITY` + Metal) & `com.truefill.trading-engine` (P-Core `QOS_CLASS_USER_INTERACTIVE`); optional host-native **Splash** / **oMLX** (`http://127.0.0.1:8000/v1`, `ADR-C15-05`, `$0` local default) or legacy Docker `truefill-ollama` (`--profile llm`, `:11434`) |
| **SeaORM Migration ID(s)** | `m0014_tf_c04_strategy_and_c05_ml.rs` ([Database Pillar](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) — exact 3-table C04 DDL: `strategy_catalog`, `gauntlet_reports`, `feature_ic_stats`); consumes `rl_feedback_directives` from `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` |
| **Lint Policy** | `[lints] workspace = true` — `#![forbid(unsafe_code)]`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `await_holding_lock = "deny"`, `exit = "deny"`, `dbg_macro = "deny"` (`ARCH-01` & `ARCH-02`) |
| **Profitability Pillar** | Primary: **(A) Alpha Generation** \| Secondary: **(B) Execution, Cost & Tax Leakage Reduction** ([Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Deep Recursive Sub-Spec** | [C04 Sub-Spec — Causal Features, `StrategyIr` Grammar & Gauntlet Math](subspecs/C04_causal_features_ir_and_gauntlet_math.md) |
| **Scaffold Reuse** | `app-llm` (optional `$0` host-native **Splash**/**oMLX** co-pilot or legacy Ollama), `app-jobs` (C11 fenced `CheckpointCursor::C04Discovery`), `app-pools`, `PostgreSQL 17`, `Arrow/DataFusion` |
| **Upstream Deps** | [C01 Black-76](C01_broker_gateway_market_data.md), [C10 Market Rules](C10_bitemporal_market_rules_ledger.md), [C13 Lakehouse](C13_medallion_data_pipeline.md), [C14 Registry](C14_permutation_search_registry.md), [C15 Apple Silicon](C15_apple_silicon_compute_engine.md), [C16 Constraints](C16_user_constraints_policy_engine.md), [C22 Instrument Screener](C22_autonomous_instrument_screener.md), [C23 Data Analytics](C23_data_analytics_and_readiness.md) (`C23::BACKTESTING == PASS` gate) |
| **Downstream Users** | [C05 ML](C05_strategy_ml_runtime_management.md), [C06 Regime](C06_market_regime_engine.md), [C07 Position Mgmt](C07_position_management.md), [C08 Ledger](C08_decision_ledger_post_exit_rl.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C17 AutoFactory](C17_autonomous_alpha_loop.md) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Problem Statement & Plain-English Overview
Writing trading strategies by hand is slow, prone to cognitive bias, and easily misses repeatable edges hidden inside [L5 Orderbook Depth](../GLOSSARY.md), [Black-76](../GLOSSARY.md) options Greeks, or Indian market session structure. Conversely, naive brute-force strategy generators suffer from **overfitting** (also called *data snooping*): if you test thousands of random rules on historical data, pure luck produces eye-catching backtests that immediately lose real money.

**C04 solves both halves of this problem.** First, it provides a single, strictly **causal** feature engine covering all 7 major Indian-market signal families—where "causal" means any feature computed at timestamp `t` uses *only* data available at or before `t` and never repaints when future bars arrive. Second, it expresses every candidate strategy in a clean, readable, dimension-checked **Strategy Intermediate Representation (`StrategyIr`)** so the exact same rule tree runs identically in multi-year backtests and live trading. Third, it subjects every candidate to a **6-stage statistical Anti-Overfitting Gauntlet** that accounts for every strategy TrueFill has ever tested across all sessions via [C14's global trial count `N`](C14_permutation_search_registry.md).

### 1.2 Target User Stories & Personas
- **Quant Researcher:** Wants one deterministic, zero-repaint feature engine covering technical indicators, confirmed-pivot chart patterns, market structure, L5 order flow, Black-76 options microstructure, payoff templates, and point-in-time fundamentals.
- **Systematic Trader:** Wants every discovered strategy expressed as a human-inspectable rule tree paired with an explicit Indian-market payoff structure (cash equity, futures, vertical spread, iron condor, hedged strangle, or calendar spread)—never opaque black-box scripts.
- **Risk Owner:** Wants weak, fragile, low-trade-count, synthetic-artifact, or data-snooped strategies automatically rejected using [CPCV](../GLOSSARY.md), [WFO](../GLOSSARY.md), [DSR](../GLOSSARY.md), [PBO](../GLOSSARY.md), parameter-plateau perturbation, and `2×` cost/latency stress before they ever reach paper shadow.

### 1.3 Success Outcomes & Measurable Business Goals
1. **Zero Look-Ahead Guarantee:** `100%` of features across all 7 families pass automated prefix-truncation causality checks in CI.
2. **False-Discovery Rejection:** `>= 99%` of strategies evolved on 1,000 pure random-walk / shuffled synthetic series are rejected by the 6-stage gauntlet.
3. **True-Edge Recovery:** `>= 90%` recovery rate on planted-edge synthetic L5 benchmarks (planted signal-to-noise ratio `>= 1.5`).
4. **Zero-Drift Execution:** Bit-exact identical signal timestamps and order intents between `research-worker` backtests and `trading-engine` paper/live execution inside [C09 Kernel](C09_unified_deterministic_kernel.md).
5. **Broker-Capital Readiness on Every Winner:** Every winning `StrategyIr` emits a typed `StrategyCapitalSpec` (`min_lot_margin_paise`, `min_cash_component_paise`, `recommended_drawdown_buffer_paise >= 2.5 × max_dd_1_lot`, `min_required_broker_capital_paise`, `scaling_step_margin_paise`) so AutoFactory and live position sizing compare real broker capital against true minimum-lot margin and drawdown headroom.

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Per [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), C04 is the primary alpha-generation defense against the single highest-probability capital destroyer for a solo systematic trader: **deploying curve-fit or repainting strategies that bleed `₹1.0L–₹2.5L` over two months before being detected.** C04 enforces durable net-of-cost-and-tax compounding with zero manual babysitting through four concrete mechanisms:
1. **Honest Multiple-Testing Survival (`DSR >= 0.95` on C14 `global_n`, `PBO <= 0.10`):** Prevents amnesia overfitting across overnight research runs (see the worked `N = 25,000` proof in [C04 Sub-Spec](subspecs/C04_causal_features_ir_and_gauntlet_math.md), where naive local `N = 50` falsely passes `0.9574` while honest C14 `N` rejects at `0.7010`).
2. **Real Indian Friction, Budget 2026 Hurdle & Unified Rate-Limit/OTR Simulation:** Stage 5 stresses every candidate at `2.0×` C02 L5 queue slippage and `+80 ms` latency alongside C03/C10 **Budget 2026 statutory charges (`0.05%` FUT STT / `0.15%` OPT STT effective Apr 1, 2026; MCX CTT `0.01%` fut sell / `0.05%` opt sell / `0.01%` exercised; `18%` GST, stamp duty)** and runs **unified per-broker rate-limit & SEBI OTR `<= 35:1` (`20:1` target) simulation inside the gauntlet**, enforcing `stress_2x_sharpe >= 0.80` so live cost+slippage drag stays `<= 25%` of gross alpha. Every automated template is **100% pure intraday `MIS`** (zero `CNC`, `NRML`, swing, overnight, or BTST carry; zero CAS windows) across all 3 segment-locked brokers (`Dhan = 1` F&O, `Zerodha = 2` EQ, `Fyers = 3` MCX — zero AngelOne/Upstox) and **[C22's Top-20 active intraday MIS candidates per broker (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX)](C22_autonomous_instrument_screener.md)**, requiring **2021–2026 survivorship-free F&O membership** (incl. Aug 30, 2024 SEBI eligibility: `MQSOS ₹75L`, `MWPL ₹1,500Cr`, `ADDV ₹35Cr`) and feeding balanced `corr <= 0.65` diversification.
3. **High-Conviction Top-20 Output & Zero-Babysitting Discovery (`<= 60 min/week` Governance):** Runs unattended overnight inside `com.truefill.research-worker` on Apple Silicon E-Cores + Metal (`$0` cloud GPU rent, `$0` host-native **Splash**/**oMLX** on `:8000/v1` with `mlx-community/Qwen3.6-35B-A3B-6bit` per `ADR-C15-05`, or optional legacy `truefill-ollama`), automatically pruning C14 dead zones and `180d` retired zombies, emitting **Top-20 ranked ideas per broker** clearing a high-conviction floor (`>= 75%` / `7_500 bps`), and outputting human-readable `StrategyIr` trees (`<= 24` nodes, `<= 6` entry predicates) that the solo operator can audit in under 2 minutes during weekend C18 review.
4. **Strict Zero-Repaint Causality:** Confirmation-lag pivots (`t = p + k_confirm`), `T+1 09:15 IST` FII/DII PIT stamping, and Stage-6 `real_only_sharpe >= 0.80` ensure winning backtests survive live `09:15–15:30 IST` execution without parameter babysitting.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C04-*`)

#### `FR-C04-01` — Strictly Causal Multi-Modal Feature Engine (All 7 Families)
All prices use fixed-point `Price(i64)` scaled by `10_000` (`₹245.50 = 2_455_000`), monetary totals use `Paise(i64)` (`₹1.00 = 100`), ticks arrive in `#[repr(C, align(128))] TickL5` with `Provenance` (`LIVE_REAL=1, HIST_REAL=2, BACKFILL_SYNTH=3, FULL_SYNTH=4`), and contracts use canonical `InstrumentId` (`{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}`) interned to `InstrumentKey(u64)`. Floating-point intermediate math runs in `f64` for final verification (optional `f32` on C15 Metal screening). Warm-up bars are strictly masked (`FeatureStatus::Warmup`) so no strategy evaluates until every referenced feature's warm-up count is met.

**Family 1 — Technical Indicators (Resampled from `TickL5` into deterministic Time, Volume, Tick, or Range bars):**
| Feature | Exact Causal Mathematical Formula | Default Params & Valid Range | Warm-Up Bars |
|---|---|---|---|
| `EMA(x, n)` | `alpha = 2 / (n + 1)`; `EMA_t = alpha * x_t + (1 - alpha) * EMA_{t-1}`; seeded with `SMA(x_{0..n-1})` | `n = 20` `[3..400]` | `3 * n` |
| `RSI(C, n)` | `u_t = max(C_t - C_{t-1}, 0)`, `d_t = max(C_{t-1} - C_t, 0)`; Wilder smoothing `avg_u_t = ((n - 1) * avg_u_{t-1} + u_t) / n`, symmetric `avg_d_t`; `RSI_t = 100 - 100 / (1 + avg_u_t / max(avg_d_t, 1e-12))` | `n = 14` `[2..100]` | `2 * n + 1` |
| `ATR(n)` | `TR_t = max(H_t - L_t, abs(H_t - C_{t-1}), abs(L_t - C_{t-1}))`; Wilder `ATR_t = ((n - 1) * ATR_{t-1} + TR_t) / n` | `n = 14` `[2..100]` | `2 * n` |
| `SuperTrend(n, m)` | `mid = (H_t + L_t) / 2`; `ub_raw = mid + m * ATR_t`; `lb_raw = mid - m * ATR_t`; `ub_t = ub_raw` if `(ub_raw < ub_{t-1} \|\| C_{t-1} > ub_{t-1})` else `ub_{t-1}`; `lb_t` symmetric; trend `dir_t = +1` if `C_t > ub_{t-1}`, `-1` if `C_t < lb_{t-1}`, else `dir_{t-1}` | `n = 10` `[5..50]`, `m = 3.0` `[1.0..6.0]` | `2 * n + 1` |
| `AnchoredVWAP` | `AVWAP_t = sum_{i=anchor..t}(typical_i * vol_i) / max(sum_{i=anchor..t}(vol_i), 1)`, `typical_i = (H_i + L_i + C_i) / 3`; anchors: `SESSION_OPEN (09:15 IST)`, `WEEK_OPEN`, or `LAST_CONFIRMED_PIVOT` | `anchor = SESSION_OPEN` | `1` bar post-anchor |
| `Bollinger(n, k)` | `mid = SMA(C, n)`; `sigma = sqrt((1 / n) * sum_{i=0..n-1}(C_{t-i} - mid)^2)`; `upper = mid + k * sigma`; `lower = mid - k * sigma`; `pct_b = (C_t - lower) / max(upper - lower, 1e-12)`; `bw_bps = (upper - lower) / max(mid, 1e-12) * 10_000` | `n = 20` `[5..200]`, `k = 2.0` `[1.0..4.0]` | `n` |
| `Keltner(n_e, n_a, k)` | `mid = EMA(C, n_e)`; `upper = mid + k * ATR(n_a)`; `lower = mid - k * ATR(n_a)` | `n_e = 20` `[5..100]`, `n_a = 14` `[5..50]`, `k = 2.0` `[0.5..4.0]` | `max(3 * n_e, 2 * n_a)` |
| `ADX(n)` | `+DM_t = (H_t - H_{t-1}) if (H_t - H_{t-1} > L_{t-1} - L_t && H_t > H_{t-1}) else 0`; `-DM_t` symmetric; `+DI = 100 * Wilder(+DM, n) / ATR_n`; `-DI` symmetric; `DX = 100 * abs(+DI - -DI) / max(+DI + -DI, 1e-12)`; `ADX = Wilder(DX, n)` | `n = 14` `[5..60]` | `3 * n` |

**Family 2 — Confirmed-Pivot Chart Patterns & Trendlines (Strictly Zero-Repaint):**
| Feature | Exact Causal Mathematical Formula | Default Params & Valid Range | Warm-Up Bars |
|---|---|---|---|
| `SwingZigZag(k, m_atr)` | Bar `p = t - k_confirm` is confirmed as a Swing High **at timestamp `t`** iff `H_p == max(H_{p-k..p+k})` AND `(H_p - last_swing_low) >= m_atr * ATR_p` (strictly never back-dated onto `p`); Swing Low symmetric | `k_confirm = 3` `[2..10]`, `m_atr = 1.0` `[0.5..4.0]` | `2 * k_confirm + 2 * n_atr` |
| `RansacTrendline(W, tol)` | Using confirmed pivots inside causal window `[t - W + 1 .. t]` (`>= 3` pivots), evaluates all deterministic pairs `(p_i, p_j)` (capped at 64 seeded pairs) for `y(tau) = slope * tau + b`, scores inliers with `abs(y_p - y(tau_p)) <= tol * ATR_t`, refits OLS on max-inlier set; emits `slope_bps_bar`, `dist_atr`, `inlier_cnt`, `r2` | `W = 60` `[20..250]`, `tol = 0.25` `[0.10..1.00]` | `W + 2 * k_confirm` |
| `BreakoutRetest` | `breakout_up_t = (C_{t-1} <= line_{t-1}) && (C_t > line_t + buf * ATR_t) && (vol_t >= v_mult * SMA(vol, 20))`; `retest_hold_t` fires within `retest_bars` if `L_t <= line_t + 0.30 * ATR_t && C_t > line_t` | `buf = 0.20` `[0.05..1.0]`, `v_mult = 1.5` `[1.0..4.0]`, `retest_bars = 10` `[3..30]` | `W + 20` |
| `DoubleTopBottom` | Two confirmed Swing Highs `(H1, H2)` separated by `sep in [min_sep..max_sep]` bars with `abs(H2 - H1) <= tol * ATR_t` and neckline `N = min(L between H1..H2)`; fires when `C_t < N - 0.10 * ATR_t` (Double Bottom symmetric) | `min_sep = 8` `[4..30]`, `max_sep = 60` `[20..150]`, `tol = 0.35` `[0.10..1.0]` | `max_sep + 2 * k_confirm` |
| `TriangleFlag` | Upper resistance slope `s_u`, lower support slope `s_l`; Symmetrical Triangle iff `s_u < -1 bps/bar && s_l > +1 bps/bar` with apex inside `1.5 * W`; Bull Flag iff prior impulse `C_{t-f} - C_{t-f-imp} >= 2.5 * ATR` followed by `f in [5..20]` bar channel with `width <= 1.2 * ATR` and `s_u <= 0` | `imp = 8` `[3..20]`, `f_max = 20` `[5..40]` | `W + 20` |

**Family 3 — Market Structure & Indian Session Reference Levels:**
| Feature | Exact Causal Mathematical Formula | Default Params & Valid Range | Warm-Up Bars |
|---|---|---|---|
| `BOS` / `CHoCH` | Uptrend active when latest confirmed pivots form `HH` and `HL`: `BOS_up` fires at `t` when `C_t > last_confirmed_SH`; `CHoCH_dn` fires when `C_t < last_confirmed_HL` (downtrend symmetric) | Uses `SwingZigZag(k_confirm = 3)` | `2 * k_confirm + 10` |
| `FVG` (Fair Value Gap) | Evaluated causally on bar `t`: `bull_fvg_t = (L_t - H_{t-2}) >= min_fvg_atr * ATR_t`; `bear_fvg_t = (L_{t-2} - H_t) >= min_fvg_atr * ATR_t`; tracks active unmitigated zones until price fills `>= 50%` of gap | `min_fvg_atr = 0.25` `[0.10..1.50]` | `max(3, 2 * n_atr)` |
| `LiquiditySweep` | `bull_sweep_t = (L_t < prior_SL - sweep_ticks * tick_size) && (C_t > prior_SL)` (bearish sweep symmetric above `prior_SH`) | `sweep_ticks = 2` `[1..20]` | `2 * k_confirm + 1` |
| `Indian ORB` | `ORB_H = max(H)`, `ORB_L = min(L)` over `09:15:00..09:30:00 IST` (15m NSE/BSE opening range; MCX uses session open + 15m from C10); masked until `09:30:00 IST` closes | `orb_mins = 15` `[5..30]` | `orb_mins` of 1m bars |
| `Indian IB` | `IB_H = max(H)`, `IB_L = min(L)` over `09:15:00..10:15:00 IST` (60m Initial Balance); masked until `10:15:00 IST` closes | `ib_mins = 60` `[30..90]` | `ib_mins` of 1m bars |
| `PDH / PDL / PDC` | Prior trading session High, Low, Close adjusted by C10 overnight split/bonus factor | C10 adjusted prior session | `1` prior session |
| `CPR` | `Pivot = (PDH + PDL + PDC) / 3`; `BC = (PDH + PDL) / 2`; `TC = (Pivot - BC) + Pivot`; `cpr_width_bps = abs(TC - BC) / Pivot * 10_000` (narrow `< 25 bps` flags trend-day setup) | Deterministic from prior session | `1` prior session |

**Family 4 — L5 Order Flow & Microstructure (Derived from `TickL5`):**
| Feature | Exact Causal Mathematical Formula | Default Params & Valid Range | Warm-Up |
|---|---|---|---|
| `OBI_L1..L5` | `OBI(k) = (sum_{i=1..k} w_i * bid_qty_i - sum_{i=1..k} w_i * ask_qty_i) / max(sum_{i=1..k} w_i * (bid_qty_i + ask_qty_i), 1)` with `w_i = exp(-0.5 * (i - 1))`; also exposes unweighted `OBI_L1` and `OBI_L5` in `[-1.0, +1.0]` | `decay = 0.50` `[0.0..1.5]` | `1` tick |
| `MicroPrice` | `P_micro = (bid_px_1 * ask_qty_1 + ask_px_1 * bid_qty_1) / max(bid_qty_1 + ask_qty_1, 1)`; `micro_skew_bps = (P_micro - P_mid) / P_mid * 10_000` | Fixed formula | `1` tick |
| `DepthDelta` | `d_bid = sum_{i=1..5} bid_qty_{i,t} - sum_{i=1..5} bid_qty_{i,t-1}`; `d_ask` symmetric; `net_depth_delta = d_bid - d_ask` (rolling sum over `W_d` ticks) | `W_d = 20` ticks `[5..200]` | `W_d` ticks |
| `CVD` | `sign_t = +1 if ltp_t >= ask_1_{t-1}, -1 if ltp_t <= bid_1_{t-1}, else sign(ltp_t - ltp_{t-1})`; `CVD_t = CVD_{t-1} + sign_t * trade_qty_t`, reset daily at session open | Daily session reset | `1` tick |
| `SpreadZScore` | `spread_bps_t = (ask_1 - bid_1) / P_mid * 10_000`; `z_spread = (spread_bps_t - SMA(spread_bps, W_s)) / max(STD(spread_bps, W_s), 1e-6)` | `W_s = 60` bars `[20..300]` | `W_s` bars |
| `AggressiveSweep` | Fires `+1` (buy sweep) or `-1` (sell sweep) when a burst within `<= 250 ms` clears `>= 2` consecutive L5 levels with `burst_qty >= v_sweep * SMA(trade_qty, 60)` | `v_sweep = 3.0` `[1.5..10.0]` | `60` ticks |

**Family 5 — Black-76 Greeks, Volatility & Options Microstructure (from C01 `tf-black76`):**
| Feature | Exact Causal Mathematical Formula | Default Params & Valid Range | Warm-Up |
|---|---|---|---|
| `IVRank` / `IVP` | Using rolling `W_iv = 252` trading days of constant-maturity 30-DTE ATM IV: `IVR = (IV_t - min(IV)) / max(max(IV) - min(IV), 1e-6) * 100`; `IVP = (100 / W_iv) * sum_{i=1..W_iv} 1[IV_{t-i} < IV_t]` | `W_iv = 252` `[60..504]` days | `252` days (`60` min) |
| `Skew25D` | `skew_25d = IV(25Δ Put) - IV(25Δ Call)` (in annualized volatility points) | Front & next expiry | `1` chain snapshot |
| `TermStructure` | `ts_slope = IV(ATM, next_expiry) - IV(ATM, front_expiry)` (positive = contango, negative = backwardation/event stress) | Front vs next expiry | `1` chain snapshot |
| `DealerGEX` | `GEX = sum_{k in ATM±15} (OI_k * Gamma_k * ContractMult * Spot^2 * 0.01 * s_k)` where `s_k = +1` for Call (`CE`) and `s_k = -1` for Put (`PE`); also normalized `gex_adv_ratio = GEX / ADV_20d_notional` | `strike_band = 15` `[8..30]` strikes | `1` chain snapshot |
| `OIBuildup4Q` | On Futures/Options bar: `+2` `LONG_BUILDUP` (`dP > 0 && dOI > 0`), `-2` `SHORT_BUILDUP` (`dP < 0 && dOI > 0`), `+1` `SHORT_COVERING` (`dP > 0 && dOI < 0`), `-1` `LONG_UNWINDING` (`dP < 0 && dOI < 0`) | Bar-over-bar delta | `2` bars |
| `PCR` | `PCR_OI = sum(OI_PE) / max(sum(OI_CE), 1)`; `PCR_Vol = sum(Vol_PE) / max(sum(Vol_CE), 1)` over active expiry chain | Active expiry chain | `1` chain snapshot |
| `VRP` | `VRP = IV_ATM_ann - RV_20`, where `RV_20 = sqrt((252 / 20) * sum_{i=0..19} ln(C_{t-i} / C_{t-i-1})^2)` | `rv_window = 20` `[10..60]` days | `21` trading days |

**Family 6 — Position & Payoff Templates (8 Explicit 100% Pure Intraday `MIS` Templates — Zero `CNC`, `NRML`, Swing, Overnight, BTST, Zero CAS Windows):**
> **Hard Execution Product Invariant (`MIS`-Only):** Every automated C04 template runs **strictly intraday `MIS`**. `CNC`, `NRML`, swing, overnight carry, and BTST strategies are **explicitly forbidden** in automated execution. Mandatory hard-flat windows: `EQ_DIRECTIONAL` (`Zerodha`) flat by **`15:10 IST`** (`15:05–15:10 IST`); F&O (`Dhan`) flat by **`15:10 IST`** (**`15:05 IST`** on expiry days, `15:00–15:05 IST`); MCX Non-Agri (`Fyers`) flat by **`23:00 IST`** (`22:55–23:00 IST`). **Zero Closing Auction Session (CAS) windows** — no new entries, modifies, or holds may cross into CAS lockouts.

1. `EQ_DIRECTIONAL`: Long/Short NSE/BSE Cash Equity — **strictly `MIS` intraday**, flat by **`15:10 IST`** (`CNC` / delivery / BTST **forbidden**).
2. `FUT_DIRECTIONAL`: Single-leg Index, Stock, or MCX Non-Agri Futures (front or next expiry) — **strictly `MIS` intraday**, flat by **`15:10 IST`** (`15:05 IST` expiry) / **`23:00 IST`** MCX.
3. `SINGLE_OPT_LONG`: Single-leg long Call (`CE`) or Put (`PE`) selected by target Black-76 delta (`default |delta| = 0.50`, `[0.25..0.75]`) — strictly intraday `MIS`, flat by `15:10 IST` (`15:05 IST` expiry).
4. `VERTICAL_DEBIT_SPREAD`: Bull Call / Bear Put spread (long ATM/ITM leg + short OTM leg `d_width` strikes away; bounded max loss = net debit; strictly intraday `MIS`, flat by `15:10`/`15:05 IST`).
5. `VERTICAL_CREDIT_SPREAD`: Bull Put / Bear Call spread (short OTM leg at `|delta| = 0.25` + protective long wing; dispatched hedge-first via C02; strictly intraday `MIS`, flat by `15:10`/`15:05 IST`).
6. `IRON_CONDOR`: 4-leg defined-risk neutral structure (short OTM Call + short OTM Put + long Call wing + long Put wing; hedge-first via C02; strictly intraday `MIS`, flat by `15:10`/`15:05 IST`).
7. `SHORT_STRANGLE_HEDGED`: Short OTM Call (`0.16Δ`) + short OTM Put (`0.16Δ`) paired with deep-OTM `0.03Δ` tail-protection long wings to cap C03 SPAN tail risk (strictly intraday `MIS`, flat by `15:10`/`15:05 IST`; expiry `+2%` ELM budgeted).
8. `CALENDAR_DIAGONAL_SPREAD`: Sell front-expiry option and buy next-expiry option at matching (Calendar) or offset (Diagonal) strike to capture intraday term-structure and theta decay differentials (strictly intraday `MIS`, flat by `15:10`/`15:05 IST`; **zero calendar-spread margin benefit assumed on expiry day**).

**Family 7 — Point-in-Time Fundamentals, FII/DII & Event Tags:**
Strictly joined via C13 Gold with invariant `available_at_ts <= event_ts`. Features: `fii_net_fut_oi_z60` (60-day z-score of EOD FII index futures net contracts, stamped `available_at_ts = 19:30 IST` for next session; warm-up `60` days), `fii_dii_cash_net_ratio` (daily net institutional cash flow divided by NIFTY cash turnover; warm-up `20` days), `sector_rs_20d` (stock 20d return minus NIFTY 50 20d return; warm-up `20` days), `days_to_earnings` (`i32`, capped at `90`; warm-up `0`), and `event_flags: u16` bitmask from C10 (`WEEKLY_EXPIRY`, `MONTHLY_EXPIRY`, `RBI_MPC`, `UNION_BUDGET`, `INDEX_REBAL`, `CORP_ACTION_EXDATE`, `RESULTS_WINDOW`; warm-up `0`).

#### `FR-C04-02` — Typed `StrategyIr` AST Grammar & Dimensional Type-Checker
Every strategy compiles to an immutable, canonicalized, dimensionally type-checked Abstract Syntax Tree ([AST](../GLOSSARY.md)) with five mandatory slots:
```ebnf
StrategyIr   := RegimeFilter "->" EntryExpr "->" PayoffSpec "->" SizingSpec "->" ExitSpec
BoolExpr     := And(BoolExpr, BoolExpr) | Or(BoolExpr, BoolExpr) | Not(BoolExpr)
              | Cmp(CmpOp, NumExpr<D>, NumExpr<D>)     (* identical DimType D required *)
              | Cross(CrossOp, NumExpr<D>, NumExpr<D>) (* causal t-1 vs t check *)
              | FlagSet(EventFlagMask)
NumExpr<D>   := FeatureRef(FeatureId, ParamBind, LagBars) -> D
              | Const(f64, D)
              | BinArith(Add|Sub, NumExpr<D>, NumExpr<D>) -> D
              | RatioDiv(NumExpr<D>, NumExpr<D>) -> Ratio
              | Scale(NumExpr<D>, NumExpr<Ratio>) -> D
DimType      := Price | Ratio | Bps | Vol | Count | Bool
```
**Dimensional Type-Checker Invariants:** Rejects dimensional nonsense at parse/mutation time (for example: `Price + Ratio`, `RSI < ATR`, or `GEX == SpreadBps` all fail compilation with `TypeError::DimensionMismatch`). Canonicalization delegates to [C14's exact 7-pass deterministic AST rewriter](C14_permutation_search_registry.md) (flatten associative ops, fold double negations/dead constants, orient comparisons, quantize numeric params to `grid_step`, deduplicate idempotent operands, lexicographically sort commutative operands, strip metadata, encode via RFC 8949 Deterministic CBOR, and BLAKE3-hash under domain `"truefill:c14:ast:v1"`) so `StrategyIr.canonical_ast_hash == BaseSignal.strategy_ir_hash` identically across C04, C08, C14, C17, and C18.

#### `FR-C04-03` — Three Complementary Discovery Engines & Evolutionary Operators
1. **Stage-1 IC Signal Screening:** Before evolving multi-rule trees, evaluates every candidate feature's forward Spearman rank [Information Coefficient (IC)](../GLOSSARY.md) across horizons `{5m, 15m, 60m, 1d}` and regimes; keeps features with `|IC| >= 0.02`, `t_stat >= 2.0`, and sign consistency across `>= 70%` of rolling 6-month blocks.
2. **Evolutionary Typed-AST Search:** Maintains a population (`pop_size = 200`, `[50..1_000]`) over `max_generations = 50` (`[10..300]`) seeded deterministically from `C14` run seed, pre-fetching C14 `DeadZonePrior` parameter hyperboxes (`fetch_dead_zone_priors()`) to prune failed regions and querying Valkey `tf:c14:zombie:{canonical_ast_hex}` to block C18-retired zombie strategies (`ClaimOutcome::BlockedZombieRetired`) before spending any backtest compute:
   - *Tournament Selection:* `tournament_k = 5` (`[2..15]`).
   - *Type-Preserving Subtree Crossover (`p_crossover = 0.70`, `[0.30..0.90]`):* Swaps randomly selected subtrees strictly sharing the same `DimType` and respecting `max_ast_nodes = 24` (`[6..40]`) and `max_entry_predicates = 6` (`[1..10]`).
   - *Mutation (`p_mutation = 0.25`, `[0.05..0.50]`):* Equal probability of (a) numeric parameter Gaussian shift `delta ~ N(0, 0.10 * (max - min))` snapped to step & clamped to `[min..max]`, (b) same-dimension operator flip (`Gt <-> Lt`, `And <-> Or`), or (c) type-safe subtree replacement from IC-screened feature pool.
   - *Elitism:* Top `elitism_pct = 5%` (`[1%..15%]`) survive unmodified into next generation.
   - *Parsimony-Penalized Fitness:* `fitness = raw_score - lambda_nodes * (node_count as f64)` where `lambda_nodes = 0.03` (`[0.005..0.20]`) and `raw_score` is provenance-weighted OOS Sharpe (see `RFC-C04-01`).
3. **Optional LLM Hypothesis Co-Pilot (`app-llm`):** Host-native OpenAI-compatible **Splash** (`M3+` DFlash2) or **oMLX** (`http://127.0.0.1:8000/v1`, `mlx-community/Qwen3.6-35B-A3B-6bit` on `>= 64 GB` Macs, `$0` default, per `ADR-C15-05`; legacy Docker `truefill-ollama` optional) proposes economically grounded Indian-market hypotheses serialized strictly into JSON Schema `StrategyIr` (deterministic `<think>…</think>` stripping enabled). Every LLM proposal passes the exact same dimensional type-checker, C14 anti-zombie & deduplication check, C16 feasibility filter, and 6-stage gauntlet (max `2` compiler-error repair retries per proposal).

#### `FR-C04-04` — Six-Stage Anti-Overfitting Gauntlet (Exact Formulas & Thresholds)
Every candidate must clear all 6 stages sequentially (early-exit on first failure; exact 9-variant [C14 `FailReason`](C14_permutation_search_registry.md) committed atomically to C14). All gauntlet thresholds match [C18 Promotion Dossier prerequisites](C18_lifecycle_broker_approval_gates.md) (`tf.c18.dsr_min = 0.95`, `tf.c18.pbo_max = 0.10`) and [C17 AutoFactory Stage 4](C17_autonomous_alpha_loop.md) gates verbatim — and are **100% identical on every single-host `host_probe` target** (M2 Air, M4 Pro, M5 Max, or any unknown Linux/macOS cloud VM; detected hardware changes only throughput/tile sizing, never `DSR >= 0.95`, `PBO <= 0.10`, `WFE >= 0.50`, or `real_only_sharpe >= 0.80`). Discovery enforces **100% pure intraday `MIS`** (rejecting `CNC`/`NRML`/swing/overnight/BTST and zero CAS windows), **Budget 2026 round-trip cost hurdle (`0.05%` FUT STT / `0.15%` OPT STT)**, **unified per-broker rate-limit & SEBI OTR `<= 35:1` (`20:1` target) simulation inside the gauntlet**, **2021–2026 survivorship-free F&O membership** (incl. Aug 30, 2024 SEBI eligibility: `MQSOS ₹75L`, `MWPL ₹1,500Cr`, `ADDV ₹35Cr`), and outputs **Top-20 ranked ideas per broker** with a **high-conviction floor (`>= 75%` / `7_500 bps`)** scoped strictly to the **`3` segment-locked brokers** (`Dhan = 1` F&O, `Zerodha = 2` EQ, `Fyers = 3` MCX) and **[C22's Top-20 active intraday MIS universe per broker (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX)](C22_autonomous_instrument_screener.md)**. Every passing `StrategyIr` attaches a validated `StrategyCapitalSpec` computed from 1-lot C03 margin (incl. expiry `+2%` ELM / zero calendar-spread benefit), cash-component floor, and `>= 2.5 × max_dd_1_lot` drawdown buffer:
1. **Stage 1 — Fast Filter & C16 Feasibility:** Confirm warm-up masking, C16 capital/SPAN/holding-style/max-DD compatibility, positive raw expectancy (`<= 0` fails `FailReason::NegativeAlpha`), and minimum trade count `oos_trades >= min_oos_trades` (default `100`, `[30..500]`; `< 100` fails `FailReason::LowTradeCount`).
2. **Stage 2 — Combinatorial Purged Cross-Validation ([CPCV](../GLOSSARY.md)):** Partition dataset into `N_groups = 6` (`[4..10]`) contiguous equal-time blocks and hold out `k_test = 2` (`[1..3]`) blocks per split, producing `C(6, 2) = 15` train/test paths. Apply **Purge** (drop every training sample whose trade exit overlaps any test block boundary) and **Embargo** (`embargo_pct = 1.0%` `[0.5%..5.0%]` of total bars immediately following each test block). **Pass:** median CPCV Sharpe `>= 1.0`, `>= 80%` (`12/15`) paths positive Sharpe (failure -> `FailReason::FailedCpcv`).
3. **Stage 3 — Walk-Forward Optimization ([WFO](../GLOSSARY.md)):** Rolling `180` trading-day train / `60` trading-day OOS test stepped every `60` days across trending, choppy, high-VIX, low-VIX, and expiry regimes. Compute WFO Efficiency Ratio `WFE = ann_return_oos / max(ann_return_is, 1e-6)`. **Pass:** `WFE >= 0.50` (`[0.30..0.85]`; failure -> `FailReason::FailedCpcv` with detail `WFO_EFFICIENCY_LOW`).
4. **Stage 4 — Multiple-Testing Correction ([DSR](../GLOSSARY.md) & [PBO](../GLOSSARY.md)):**
   - Fetch strictly monotonic `cumulative_unique_trials_n` (`N`) from [C14 `registry_global_counters`](C14_permutation_search_registry.md). Compute expected maximum spurious Sharpe under `N` trials:
     `SR_0 = sqrt(Var_trials) * ((1 - gamma) * Phi^{-1}(1 - 1 / N) + gamma * Phi^{-1}(1 - 1 / (N * e)))` where `gamma = 0.5772156649`.
     Compute Deflated Sharpe Ratio:
     `DSR = Phi( ((SR_hat - SR_0) * sqrt(T - 1)) / sqrt(1 - skew * SR_hat + ((kurt - 1) / 4) * SR_hat^2) )`.
     **Pass:** `DSR >= dsr_min` (`0.95`, `[0.90..0.99]`; matches C18 `tf.c18.dsr_min = 0.95` and C17 Stage 4). Failure -> `FailReason::FailedDsrOrPbo`.
   - Compute PBO from the 15 CPCV paths using OOS relative rank `omega_c` of the IS-winning configuration and logit `lambda_c = ln(omega_c / (1 - omega_c))`:
     `PBO = (1 / 15) * sum_{c=1..15} 1[lambda_c < 0]`.
     **Pass:** `PBO <= pbo_max` (6-pillar gauntlet hard ceiling `PBO < 0.20`; TrueFill stricter active default `0.10`, `[0.01..0.20]`; matches C18 `tf.c18.pbo_max = 0.10` and C17 Stage 4). Failure -> `FailReason::FailedDsrOrPbo`.
   - **6-Pillar Anti-Overfitting Gauntlet Summary (`PIT` + `CPCV` + `WFO` + `DSR` + `PBO < 0.20` + 1,000-Resample Block-Bootstrap Monte Carlo):** All candidates additionally clear a **1,000-resample stationary Block-Bootstrap Monte Carlo** test (`mean_block_len = 20` bars, Philox4x32-10 deterministic seed via C15) requiring the **95% bootstrap LCB of annualized Sharpe `>= 0.50`** and **95th-percentile bootstrap MaxDD `<= c16_max_dd`**. Single-crate feature parity across backtest, C05 ML, and live C09 is locked to `crates/tf-strategy/src/features.rs` (**`delta <= 1e-12`**).
5. **Stage 5 — Parameter Plateau + `1.5× / 2× / 3×` Cost, RTT, Partial-Fill & Reject Stress Matrix:**
   - Perturb every numeric parameter independently by `-20%, -10%, +10%, +20%` plus 20 deterministic Latin-hypercube joint perturbations. **Pass:** `plateau_ratio = mean_perturbed_sharpe / base_sharpe >= 0.70` (`>= 70%`, `[0.50..0.90]`) AND `min_±10pct_sharpe / base_sharpe >= 0.70` (failure -> `FailReason::FragileParamCliff`).
   - Re-run C02/C09 backtest across the full **`1.5× / 2× / 3×` slippage + RTT latency + partial-fill + reject stress matrix** alongside C03 SPAN margin (incl. expiry **`+2%` ELM / zero calendar-spread benefit**), C10 date-versioned **Budget 2026 statutory fees (`0.05%` FUT STT / `0.15%` OPT STT; MCX CTT `0.01%` fut / `0.05%` opt / `0.01%` exercised)**, and **unified broker rate-limit & SEBI OTR `<= 35:1` (`20:1` target) simulation** (rejecting any strategy breaching `OTR > 35:1` or broker per-sec/per-min API quotas with `FailReason::KilledBySlippageFees` / detail `RATE_LIMIT_OR_OTR_BREACH`):
     - **`1.5×` stress:** `1.5×` L5 queue-slippage, `+40 ms` RTT, `10%` partial-fill rate, `2%` transient reject injection -> must stay net positive (`stress_1_5x_sharpe >= 1.00`).
     - **`2.0×` primary gate:** `2.0×` L5 queue-slippage multiplier, `+80 ms` (`2.0×`) RTT latency, `20%` partial-fill rate, `5%` transient reject injection -> **Pass:** `stress_2x_sharpe >= 0.80` (`[0.50..1.50]`) and net PnL `> 0` (failure -> `FailReason::KilledBySlippageFees`).
     - **`3.0×` ruin-survival stress:** `3.0×` L5 queue-slippage, `+160 ms` RTT, `35%` partial-fill rate, `10%` reject injection -> must survive without breaching `c16_max_dd` (`stress_3x_max_dd <= c16_max_dd`).
6. **Stage 6 — Provenance Split + Black-76 Synthetic Shock + Single-Shot Holdout:**
   - **Provenance Split:** Score trades exclusively occurring on `LIVE_REAL (1)` and `HIST_REAL (2)` ticks. **Pass:** `real_only_sharpe >= 0.80` (`[0.50..1.50]`, rejects `BACKFILL_SYNTH=3` / `FULL_SYNTH=4` artifacts; failure -> `FailReason::SyntheticShockFail` with detail `SYNTHETIC_BIAS_DETECTED`).
   - **Black-76 Synthetic Shock:** Simulate across 100 unseen C01 Black-76 stress scenarios including C18's mandatory `-5% spot / +40% IV` dossier tail check plus extreme `±8%` overnight gap, `+150%` IV spike, and `3×` spread widening. **Pass:** `worst_shock_dd <= min(synth_shock_max_dd, c16_max_dd)` (default `15.0%`, `[5.0%..25.0%]`; failure -> `FailReason::SyntheticShockFail` with detail `SHOCK_TAIL_BREACH`).
   - **Single-Shot Untouched Holdout:** Atomically call `C14::consume_holdout_token` (`touch_holdout()` enforcing `max_holdout_touches = 1` in `registry_holdout_touches`) on the sealed final `20%` chronological window. **Pass:** `holdout_sharpe >= 0.80` (failure -> `FailReason::NegativeAlpha`) AND `holdout_max_dd <= c16_max_dd` (failure -> `FailReason::ExcessDrawdown`).

#### `FR-C04-05` — Deterministic `BaseSignal` Emission & Shared 64-Dimensional Causal State Embedding
Whenever a compiled `StrategyIr` evaluates `true` on a warmed-up bar or `TickL5` inside [C09 Kernel](C09_unified_deterministic_kernel.md) (`< 15 µs` p99, zero heap allocations), C04 emits an exact `BaseSignal` containing `strategy_id`, `strategy_ir_hash`, `instrument_key`, `direction`, `payoff_template`, `base_sl_price`, `base_tp_price`, `feature_vec: [f32; 64]`, and `as_of_ts_ns`.
- **Shared 64-Dimensional Causal State Layout (`state_vec: [f32; 64]`):** Aligned 1-to-1 with [C05](C05_strategy_ml_runtime_management.md) inference inputs and [C08](C08_decision_ledger_post_exit_rl.md) `pgvector vector(64)` / Parquet RL trajectory `state_vec: FixedSizeList<Float32, 64>`:
  - Slots `[0..31]` (`32` floats): C04 normalized causal features across Families 1–3 & 7 (zero-filled for unused slots, finite-checked).
  - Slots `[32..39]` (`8` floats): Populated downstream by [C06 `RegimeVector`](C06_market_regime_engine.md) (6 Macro probs, `changepoint_prob`, `gex_adv_ratio` / intraday encoding; `0.0` at C04 emission before C06 enrichment).
  - Slots `[40..47]` (`8` floats): C04 Family 4 L5 orderbook microstructure (`OBI_L1`, `OBI_L5`, `micro_skew_bps`, `spread_bps`, `z_spread`, `depth_delta`, `cvd_norm`, `sweep_flag`).
  - Slots `[48..55]` (`8` floats): C04 Family 5 Black-76 options Greeks & volatility (`iv_bps`, `ivr`, `skew_25d`, `ts_slope`, `delta`, `gamma`, `vega`, `vrp`).
  - Slots `[56..63]` (`8` floats): Populated downstream by [C07](C07_position_management.md)/[C03](C03_indian_rms_span_charges.md)/[C09](C09_unified_deterministic_kernel.md) live position, SPAN utilization, cash ratio, and session time-to-close before C05 inference and C08 persistence.

### 2.2 Configurable Parameters Specification
| Config Key | Type | Default | Unit | Valid `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `c04.ast.max_nodes` | `u16` | `24` | AST nodes | `[6..40]` | Mutations/crossovers exceeding cap are rejected before scoring |
| `c04.ast.max_entry_predicates` | `u8` | `6` | predicates | `[1..10]` | Hard rejection with `AstError::ComplexityExceeded` |
| `c04.evo.lambda_nodes` | `f64` | `0.03` | Sharpe/node | `[0.005..0.20]` | Clamped to range at config load; subtracted linearly from fitness |
| `c04.gauntlet.min_oos_trades` | `u32` | `100` | trades | `[30..500]` | `< min_oos_trades` immediately fails with `FailReason::LowTradeCount` |
| `c04.gauntlet.cpcv_n_groups` | `u8` | `6` | groups | `[4..10]` | Must satisfy `k_test < n_groups`; `C(6,2)=15` paths at default |
| `c04.gauntlet.cpcv_k_test` | `u8` | `2` | groups | `[1..3]` | Startup error if `k_test >= n_groups` |
| `c04.gauntlet.embargo_pct` | `f64` | `0.01` | fraction | `[0.005..0.05]` | `ceil(total_bars * embargo_pct)` bars dropped after each test block |
| `c04.gauntlet.wfo_min_efficiency` | `f64` | `0.50` | ratio | `[0.30..0.85]` | `< 0.50` fails with `FailReason::FailedCpcv` (detail `WFO_EFFICIENCY_LOW`) |
| `c04.gauntlet.dsr_min` | `f64` | `0.95` | probability | `[0.90..0.99]` | `< 0.95` fails with `FailReason::FailedDsrOrPbo` (matches C18 `tf.c18.dsr_min = 0.95`) |
| `c04.gauntlet.pbo_max` | `f64` | `0.10` | probability | `[0.01..0.25]` | `> 0.10` fails with `FailReason::FailedDsrOrPbo` (matches C18 `tf.c18.pbo_max = 0.10`) |
| `c04.gauntlet.plateau_min_retention` | `f64` | `0.70` | ratio | `[0.50..0.90]` | `< 0.70` (`< 70%`) fails with `FailReason::FragileParamCliff` |
| `c04.gauntlet.stress_2x_min_sharpe` | `f64` | `0.80` | Sharpe | `[0.50..1.50]` | `< 0.80` fails with `FailReason::KilledBySlippageFees` |
| `c04.gauntlet.real_only_min_sharpe` | `f64` | `0.80` | Sharpe | `[0.50..1.50]` | `< 0.80` fails with `FailReason::SyntheticShockFail` (detail `SYNTHETIC_BIAS_DETECTED`) |
| `c04.gauntlet.synth_shock_max_dd` | `f64` | `0.15` | fraction | `[0.05..0.25]` | `> min(synth_shock_max_dd, c16_max_dd)` fails with `FailReason::SyntheticShockFail` (detail `SHOCK_TAIL_BREACH`) |
| `c04.llm.max_repair_retries` | `u8` | `2` | attempts | `[0..5]` | After `2` failed type-check retries, drops proposal and logs warning |

### 2.3 Non-Functional Requirements (`NFR-C04-*`)
| Metric | Exact Target | Measurement Method |
|---|---|---|
| Feature causality guarantee | `100%` zero look-ahead (`0` mismatches) | Prefix-truncation CI test across all 7 families |
| Feature compute throughput | `>= 10_000_000` feature evals/sec | C15 Apple Silicon Metal + NEON benchmark on 1M `TickL5` |
| Live single-bar `StrategyIr` evaluation | `< 15 µs` p99 (zero heap allocations) | Criterion benchmark inside C09 single-thread loop |
| Deterministic reproducibility | `100%` bit-identical `GauntletReport` | Same `(dataset_snapshot_hash, rng_seed, cumulative_unique_trials_n)` replay |

---

## 3. Out of Scope

| Responsibility | Owning Component | Boundary Contract |
|---|---|---|
| Executing L5 orderbook fills, slippage walks, and order FSM | [C02 OMS](C02_oms_l5_simulator.md) & [C09 Kernel](C09_unified_deterministic_kernel.md) | C04 hands compiled `StrategyIr` to C09; C09 calls C02 |
| Meta-labeling ML filters, quantile SL/TP, and exit RL | [C05 Strategy ML](C05_strategy_ml_runtime_management.md) | C05 wraps C04 base signals after C04 passes gauntlet |
| Live regime routing and portfolio volatility allocation | [C06 Regime Engine](C06_market_regime_engine.md) | C04 produces regime-tagged affinity inputs; C06 allocates |
| Pyramiding, partial booking, and F&O leg rolling | [C07 Position Mgmt](C07_position_management.md) | C04 references `PositionMgmtSpec` ID; C07 runs adjustments |
| Deduplication cache and monotonic global trial counter `N` | [C14 Registry](C14_permutation_search_registry.md) | C04 calls C14 before evaluation and commits outcomes |
| Scheduling overnight autonomous discovery campaigns | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | C17 invokes C04 workers on C11 Lane 3 |
| Human approval and Ed25519 certificates for live trading | [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md) | C04 graduates only into `PAPER_SHADOW` candidate queue |

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Precondition | Exact Startup / Runtime Verification | Exact Deterministic Fallback if Violated |
|---|---|---|---|
| `PRE-C04-01` | C13 Gold dataset has valid snapshot hash & PIT timestamps | Verify `dataset_snapshot_hash` BLAKE3-256 (`blake3 1.8.9`), assert `COUNT(*) WHERE available_at_ts > event_ts == 0`, and check fail-closed **`C23::BACKTESTING == PASS`** ([C23 Data Analytics](C23_data_analytics_and_readiness.md)) before campaign start | Abort campaign immediately with `DiscoveryError::PitViolation` (or `ReadinessGateBlocked`); emit C12 P1 alert on `tf.alerts.emit.p1` |
| `PRE-C04-02` | C14 Registry reachable, anti-zombie cache live & `cumulative_unique_trials_n >= 1` | Query C14 `registry_global_counters.cumulative_unique_trials_n` and verify `tf:c14:zombie:{canonical_ast_hex}` lookup + `trg_prevent_counter_decrement` at boot and prior to Stage-4 DSR | Halt gauntlet progression (`Fail-Closed`); never substitute a local `N = 1` fallback |
| `PRE-C04-03` | Corporate action adjustment factors loaded from C10 | Verify C10 rules snapshot hash covers `[start_date..end_date]` with zero missing split/bonus gaps | Refuse equity/stock-F&O feature build; mark symbol `UNADJUSTED_SKIPPED` |
| `PRE-C04-04` | C16 User Constraint PolicySet is loaded and valid | Validate `c16_max_dd`, `deployable_capital_paise`, and allowed segments via `tf-constraints` | Block discovery start until valid C16 `PolicySet` is bound |
| `PRE-C04-05` | Minimum real-tick coverage for Provenance Split | Verify `>= 30%` of backtest bars (or `>= 60` trading days) have `Provenance in {LIVE_REAL=1, HIST_REAL=2}` (on-the-fly Black-76 synthetic L5 materialization for `TIER_B_1S_L1` preserves real/synth provenance tags identically and never inflates real-tick counts) | Tag campaign `SYNTH_ONLY_EXPLORATORY`; strictly forbid graduation past `RESEARCH_ONLY` |
| `PRE-C04-06` | Option chain snapshots contain ATM `±15` strikes for GEX | Runtime check per snapshot: `valid_strikes >= 12` with positive IV and non-NaN Gamma | Mark `DealerGEX` feature `FeatureStatus::Degraded`; skip GEX-dependent predicates on that bar |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All v1 functional requirements (`FR-C04-01` through `FR-C04-05`), all 7 causal feature families consolidated in the **single shared pure-Rust feature pipeline `crates/tf-strategy/src/features.rs`** (`delta <= 1e-12` parity across backtest, C05 ML, and live C09), the complete `StrategyIr` grammar and dimensional type-checker, evolutionary search operators consuming **Loop 3 `rl_feedback_directives`** discovery priors (`m0023`), and the full **6-pillar anti-overfitting gauntlet** (`PIT`, `CPCV`, `WFO`, `DSR`, `PBO < 0.20` with stricter `0.10` default, 1,000-resample Block-Bootstrap Monte Carlo, and `1.5×/2×/3×` slippage + RTT + partial-fill + reject stress matrix) are **100% specified in v1 with zero omissions**.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Arbitrary Generated Code (Python/Lua/Dynamic Rust):** Permanently excluded by design (`ADR-C04-01`). All strategies compile strictly through `StrategyIr`.
- **External PIT Signal & Cross-Instrument Feature Slots (Included in v1 Extension Schema):** `FeatureFamily::ExternalPitSignal(u16)` and `FeatureRef::CrossInstrument` ship directly inside `crates/tf-strategy/src/features.rs` in v1, allowing any strictly PIT-stamped (`available_at_ts <= event_ts`) C13 Gold column or cross-asset series to be bound with zero AST grammar change.
- **Closed-Loop Discovery Priors Hook (`rl_feedback_directives`, Included in v1):** Stage-1 IC screening and evolutionary mutation weights consume weekly Loop 3 `rl_feedback_directives` rows (`m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs`) generated from C08 `JournalLearningBrief` and C17 AutoFactory — strictly preserving C14's monotonic `global_n` counter without ever relaxing gauntlet thresholds.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates & Modules
- `crates/tf-strategy/src/features/` — `indicators.rs`, `patterns.rs`, `structure.rs`, `orderflow.rs`, `greeks.rs`, `fundamentals.rs`, `mod.rs` (causal ring-buffered state machines, zero heap allocations on hot path).
- `crates/tf-strategy/src/ir/` — `ast.rs` (`StrategyIr`, `ExprNode`), `typecheck.rs` (`DimType` verifier), `canonicalize.rs` (normalizer + BLAKE3-256 canonical AST hash), `eval.rs` (compiled stack-VM evaluator for C09).
- `crates/tf-strategy/src/discovery/` — `ic_screen.rs`, `evolution.rs`, `llm_copilot.rs` (via `app-llm`), `constraints_prefilter.rs`.
- `crates/tf-strategy/src/gauntlet/` — `cpcv.rs`, `wfo.rs`, `dsr_pbo.rs`, `plateau.rs`, `stress.rs`, `holdout.rs`, `runner.rs`.
- `services/research-worker/src/c04_handler.rs` — C11 Lane 3 checkpointed worker dispatching parallel backtests via C15 `ComputeBackend`.

### 6.2 Exact Rust Structs, Enums & Traits
```rust
use tf_core::{InstrumentKey, Paise, Price, Segment, Side};
use tf_ledger::registry::{DeadZonePrior, FailReason}; // Exact 9-variant C14 FailReason enum

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DimType { Price, Ratio, Bps, Vol, Count, Bool }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PayoffTemplate {
    EqDirectional, FutDirectional, SingleOptLong, VerticalDebitSpread,
    VerticalCreditSpread, IronCondor, ShortStrangleHedged, CalendarDiagonalSpread,
}

/// Canonical signal emitted by compiled StrategyIr inside C09 Kernel -> C06 -> C05 -> C07.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaseSignal {
    pub strategy_id: uuid::Uuid,
    pub strategy_ir_hash: [u8; 32],        // Equals canonical_ast_hash (BLAKE3, C14 7-pass CBOR)
    pub instrument_key: InstrumentKey,
    pub direction: Side,                   // Side::Buy (+1) | Side::Sell (-1)
    pub payoff_template: PayoffTemplate,
    pub base_sl_price: Price,              // Fixed-point i64 * 10_000
    pub base_tp_price: Price,              // Fixed-point i64 * 10_000
    pub feature_vec: [f32; 64],            // Shared 64D causal state_vec aligned with C05 & C08 vector(64)
    pub as_of_ts_ns: i64,
}

/// Mandatory capital-readiness spec emitted on every winning StrategyIr (consumed by C17/C07/C18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyCapitalSpec {
    pub min_lot_margin_paise: Paise,             // C03 SPAN + exposure (or EQ margin) for 1 minimum lot
    pub min_cash_component_paise: Paise,         // SEBI 50:50 cash-collateral floor for 1 minimum lot
    pub recommended_drawdown_buffer_paise: Paise,// Hard invariant: >= 2.5 * max_dd_1_lot_paise
    pub min_required_broker_capital_paise: Paise,// min_lot_margin + recommended_drawdown_buffer
    pub scaling_step_margin_paise: Paise,        // Incremental margin required per +1 lot/tranche step
}

impl StrategyCapitalSpec {
    pub fn validate(&self, max_dd_1_lot_paise: Paise) -> bool {
        let min_buf = (max_dd_1_lot_paise.0 as i128 * 5 + 1) / 2; // ceil(2.5 * max_dd_1_lot)
        self.min_lot_margin_paise.0 > 0
            && self.min_cash_component_paise.0 >= 0
            && (self.recommended_drawdown_buffer_paise.0 as i128) >= min_buf
            && self.min_required_broker_capital_paise.0
                >= self.min_lot_margin_paise.0 + self.recommended_drawdown_buffer_paise.0
            && self.scaling_step_margin_paise.0 > 0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyIr {
    pub ir_version: u16,
    pub strategy_id: uuid::Uuid,
    pub canonical_ast_hash: [u8; 32],
    pub universe_segment: Segment,
    pub bar_spec: BarSpec,
    pub regime_filter: ExprNode,
    pub entry_long_expr: Option<ExprNode>,
    pub entry_short_expr: Option<ExprNode>,
    pub payoff_spec: PayoffSpec,
    pub sizing_spec: SizingSpec,
    pub exit_spec: ExitSpec,
    pub capital_spec: Option<StrategyCapitalSpec>, // Mandatory (Some) on every winning/graduated StrategyIr
    pub params: BTreeMap<String, ParamSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParamSpec {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub dim: DimType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GauntletReport {
    pub strategy_id: uuid::Uuid,
    pub canonical_ast_hash: [u8; 32],
    pub dataset_snapshot_hash: [u8; 32],
    pub cumulative_unique_trials_n: u64,   // Monotonic C14 registry_global_counters value
    pub oos_trade_count: u32,
    pub cpcv_median_sharpe: f64,
    pub cpcv_positive_paths: u8,
    pub wfo_efficiency: f64,
    pub dsr: f64,                          // Gate: >= 0.95 (matches C18 & C17)
    pub pbo: f64,                          // Gate: <= 0.10 (matches C18 & C17)
    pub plateau_retention: f64,            // Gate: >= 0.70 (70%)
    pub stress_2x_sharpe: f64,             // Gate: >= 0.80
    pub real_only_sharpe: f64,             // Gate: >= 0.80
    pub synth_shock_max_dd: f64,           // Gate: <= min(0.15, c16_max_dd)
    pub holdout_sharpe: Option<f64>,       // Gate: >= 0.80 via C14 consume_holdout_token
    pub capital_spec: Option<StrategyCapitalSpec>, // Mandatory when verdict == PASS
    pub verdict: GauntletVerdict,
    pub fail_reason: Option<FailReason>,   // Exact 9-variant C14 FailReason
    pub fail_detail: Option<String>,
}

pub trait CausalFeature: Send + Sync {
    fn warmup_bars(&self) -> u32;
    fn output_dim(&self) -> DimType;
    fn update(&mut self, tick_or_bar: &MarketInput) -> FeatureSample;
    fn reset(&mut self);
}
```

### 6.3 Exact PostgreSQL 17 DDL + Valkey / NATS / Parquet Contracts
```sql
CREATE TABLE strategy_catalog (
    strategy_id         UUID PRIMARY KEY,
    canonical_ast_hash  BYTEA NOT NULL UNIQUE CHECK (octet_length(canonical_ast_hash) = 32),
    ir_version          SMALLINT NOT NULL,
    origin              TEXT NOT NULL CHECK (origin IN ('EVOLUTION', 'LLM', 'MANUAL')),
    payoff_template     TEXT NOT NULL,
    ast_node_count      SMALLINT NOT NULL CHECK (ast_node_count BETWEEN 1 AND 40),
    ir_json             JSONB NOT NULL,
    c14_trial_id        UUID NOT NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE gauntlet_reports (
    report_id                  UUID PRIMARY KEY,
    strategy_id                UUID NOT NULL REFERENCES strategy_catalog(strategy_id),
    dataset_snapshot_hash      BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    cumulative_unique_trials_n BIGINT NOT NULL CHECK (cumulative_unique_trials_n >= 1),
    oos_trade_count            INTEGER NOT NULL,
    cpcv_median_sharpe         DOUBLE PRECISION NOT NULL,
    cpcv_positive_paths        SMALLINT NOT NULL,
    wfo_efficiency             DOUBLE PRECISION NOT NULL,
    dsr                        DOUBLE PRECISION NOT NULL,
    pbo                        DOUBLE PRECISION NOT NULL,
    plateau_retention          DOUBLE PRECISION NOT NULL,
    stress_2x_sharpe           DOUBLE PRECISION NOT NULL,
    real_only_sharpe           DOUBLE PRECISION NOT NULL,
    synth_shock_max_dd         DOUBLE PRECISION NOT NULL,
    holdout_sharpe             DOUBLE PRECISION,
    capital_spec_json          JSONB,      -- StrategyCapitalSpec (mandatory NOT NULL when verdict = 'PASS')
    verdict                    TEXT NOT NULL CHECK (verdict IN ('PASS', 'FAIL')),
    fail_reason                TEXT CHECK (fail_reason IS NULL OR fail_reason IN (
                                   'NEGATIVE_ALPHA', 'KILLED_BY_SLIPPAGE_FEES', 'FAILED_CPCV',
                                   'FAILED_DSR_OR_PBO', 'FRAGILE_PARAM_CLIFF', 'EXCESS_DRAWDOWN',
                                   'LOW_TRADE_COUNT', 'SYNTHETIC_SHOCK_FAIL', 'RETIRED_WITH_REASON'
                               )),
    fail_detail                TEXT,
    evaluated_at               TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_gauntlet_verdict_dsr ON gauntlet_reports (verdict, dsr DESC);

CREATE TABLE feature_ic_stats (
    feature_id            TEXT NOT NULL,
    segment               TEXT NOT NULL,
    regime_key            TEXT NOT NULL,
    horizon_sec           INTEGER NOT NULL,
    dataset_snapshot_hash BYTEA NOT NULL,
    spearman_ic           DOUBLE PRECISION NOT NULL,
    t_stat                DOUBLE PRECISION NOT NULL,
    sign_stability        DOUBLE PRECISION NOT NULL,
    computed_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (feature_id, segment, regime_key, horizon_sec, dataset_snapshot_hash)
);
```
- **Valkey Keys (`tf:c04:*` + C14 reads):** `tf:c04:ic_cache:{segment}:{dataset_hash}` (JSON hash, TTL `24h`); `tf:c04:campaign:{id}:progress` (Hash, TTL `7d`); reads C14 `tf:c14:zombie:{canonical_ast_hex}` (anti-zombie gate) and `tf:c14:fp:{blake3_hex}` (O(1) dedup cache).
- **NATS JetStream Subjects (`tf.*`):** Consumes `tf.ticks.l5.*`, `tf.bars.*`, `tf.greeks.*`, `tf.rules.snapshot.updated`, `tf.lakehouse.partition.sealed`; publishes `tf.strategy.candidate.passed`, `tf.strategy.campaign.event`, and `tf.alerts.emit.p1` (on PIT violation `PRE-C04-01`).
- **Parquet Layout (C13 Gold):** `gold/c04_features/segment={SEG}/date={YYYY-MM-DD}/part-*.parquet` (Zstd level 3, columns strictly stamped with `as_of_ts_ns`, `provenance`, `feature_schema_hash`).

### 6.4 Exact Internal & OpenAPI 3.1 Interfaces
- **Internal Rust API (`crates/tf-strategy`):**
  - `StrategyCompiler::compile(ir: &StrategyIr) -> Result<CompiledStrategy, CompileError>` (runs `DimType` checker + C14 7-pass canonicalizer + flattens AST to stack bytecode).
  - `CompiledStrategy::evaluate(&mut self, input: &MarketInput, as_of_ts_ns: i64) -> Option<BaseSignal>` (zero-alloc `< 15 µs` hot-path evaluation inside C09 emitting `BaseSignal` with populated `feature_vec: [f32; 64]`).
  - `GauntletRunner::evaluate(&self, ir: &StrategyIr, ctx: &GauntletContext) -> Result<GauntletReport, GauntletError>`.
- **REST / OpenAPI 3.1 (`api-gateway` -> `research-worker`):**
  - `POST /api/v1/discovery/campaigns` — Launch C11 Lane 3 campaign with C16 `policy_id`, target `segment`, `payoff_templates`, and `dataset_snapshot_hash`.
  - `GET /api/v1/strategies/{strategy_id}/ir` — Return human-readable typed `StrategyIr` and dimensional AST tree.
  - `GET /api/v1/strategies/{strategy_id}/gauntlet` — Return full 6-stage `GauntletReport` with per-path CPCV, plateau surface, and provenance breakdown.

### 6.5 Cross-Cluster Integration & Handshake Matrix
| Direction | Peer Component | Exact Struct / Trait / NATS / Valkey / SQL Handshake | Failure-Propagation & Fallback Behavior |
|---|---|---|---|
| **Upstream Producer** | [C01 Broker Gateway & Black-76](C01_broker_gateway_market_data.md) | Consumes `#[repr(C, align(128))] TickL5` (`tf.ticks.l5.*`) and option chain Greeks (`tf.greeks.*`) with `Provenance` (`1..4`) | Missing strikes (`< 12`) mark `DealerGEX` `FeatureStatus::Degraded`; dependent predicates evaluate `false` |
| **Upstream Producer** | [C10 Bi-Temporal Rules](C10_bitemporal_market_rules_ledger.md) | Queries `RulesProvider` (`corporate_actions`, session calendars, `event_flags: u16`) and consumes `tf.rules.snapshot.updated` | Missing split/bonus factor skips symbol (`UNADJUSTED_SKIPPED`); shortened `< 60m` Muhurat session masks `ORB`/`IB` |
| **Upstream Producer** | [C13 Medallion Lakehouse](C13_medallion_data_pipeline.md) | Consumes sealed Silver/Gold Parquet via `dataset_snapshot_hash` and `tf.lakehouse.partition.sealed` | Any `available_at_ts > event_ts` PIT breach aborts campaign immediately (`DiscoveryError::PitViolation`) + `tf.alerts.emit.p1` |
| **Upstream Producer** | [C22 Instrument Screener](C22_autonomous_instrument_screener.md) | Selects discovery symbols strictly from the **Top-20 active intraday `MIS` candidates per broker (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX)** inside `ActiveUniverseSnapshot` (excluding `PCA`/`T2T`/`ASM`/`GSM` & MCX agri; 2021–2026 survivorship-free F&O membership) | Scoped to the `3` segment-locked brokers (`Dhan=1`, `Zerodha=2`, `Fyers=3`); snapshot hash pinned into campaign metadata; `PRE-C04-05` (`>= 30%` or `>= 60` trading days real ticks) and Stage-6 `real_only_sharpe >= 0.80` apply identically |
| **Bidirectional** | [C14 Permutation Registry](C14_permutation_search_registry.md) | Reads `tf:c14:zombie:{canonical_ast_hex}`, `tf:c14:fp:{blake3_hex}`, `DeadZonePrior`, and `cumulative_unique_trials_n`; calls `consume_holdout_token` (`touch_holdout`); commits 9-variant `FailReason` | C14 unreachable halts gauntlet (`Fail-Closed`, never falls back to local `N = 1`); C11 checkpoints cleanly for resume |
| **Upstream Producer** | [C15 Apple Silicon Compute](C15_apple_silicon_compute_engine.md) | Invokes `ComputeBackend::screen_features_batch` / `price_black76_batch` (`f32` Metal screening) | CPU `f64` C09 verification is sole authoritative verdict (`ADR-C15-02`); GPU divergence `> 0.05` Sharpe flags C15 CI |
| **Upstream Producer** | [C16 User Constraints](C16_user_constraints_policy_engine.md) | Reads `PolicySet` (`max_dd`, `deployable_capital_paise`, `allowed_segments`) at Stage 1 feasibility filter | Invalid or missing `PolicySet` blocks campaign launch before any trial runs |
| **Downstream Consumer** | [C06 Market Regime Engine](C06_market_regime_engine.md) | Consumes `BaseSignal` + `DealerGEX` / `VRP` features; enriches `state_vec[32..39]` and applies `DeploymentDirective` | If C06 flags `DrainOnly`/`HaltedHedge`/`Shadow`, C04 entry `BaseSignal` is suppressed at C09 Step 5 and logged skipped to C08 |
| **Downstream Consumer** | [C05 Strategy ML](C05_strategy_ml_runtime_management.md) | Consumes `BaseSignal { strategy_id, strategy_ir_hash, instrument_key, direction, payoff_template, base_sl_price, base_tp_price, feature_vec: [f32; 64], as_of_ts_ns }` | On C05 timeout (`5_000 µs` `MlTimeout`), drift (`PSI >= 0.25`), or hash error, C09 executes clean base C04 `BaseSignal` rules (`size_multiplier = 1.0`, `base_sl_price`) |
| **Downstream Consumer** | [C07 Position Management](C07_position_management.md) & [C09 Kernel](C09_unified_deterministic_kernel.md) | C09 Step 4 runs `CompiledStrategy::evaluate` -> `BaseSignal`; C07 consumes C04 `BOS` / `PDH/PDL/CPR` / `ATR_14` and `PayoffTemplate` | Zero-alloc hot path (`< 15 µs`); warm-up masking guarantees zero premature signals on engine restart |
| **Downstream Consumer** | [C08 Decision Ledger](C08_decision_ledger_post_exit_rl.md) | Persists `strategy_ir_hash` and shared 64D `feature_vec` into `decision_ledger.setup_embedding vector(64)` and Parquet RL `state_vec` | Non-finite feature sanitized prior to emission; `NaN` never enters C08 or C05 |
| **Downstream Consumer** | [C17 AutoFactory](C17_autonomous_alpha_loop.md) & [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md) | Publishes `tf.strategy.candidate.passed` + `GauntletReport` (`dsr >= 0.95`, `pbo <= 0.10`, `plateau >= 70%`, `stress_2x >= 0.80`, `real_only >= 0.80`) + validated `StrategyCapitalSpec` flowing **`C04` → `C17` → `C18` → `C03`/`C16`** (and `C07` Top-20 decreasing-conviction dynamic sizing) | Zero passing candidates is valid (`0` threshold relaxation); C18 refuses `PENDING_GATE` if any C04/C14 gate fails or `capital_spec` is missing/invalid |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

#### Annotated Crate & Service File Tree (`#![forbid(unsafe_code)]`)
```text
crates/tf-strategy/
├── Cargo.toml                         # [lints] workspace = true; pure-Rust deps only (zero I/O in hot modules)
└── src/
    ├── lib.rs                         # BaseSignal, StrategyIr, GauntletReport, CausalFeature exports
    ├── features/                      # All 7 causal families (zero-alloc ring buffers; prefix-invariance tested)
    │   ├── mod.rs                     # FeatureCatalog, DimType, FeatureStatus::{Warmup, Ready, Degraded}
    │   ├── indicators.rs              # Family 1: EMA, RSI, ATR, SuperTrend, AnchoredVWAP, Bollinger, Keltner, ADX
    │   ├── patterns.rs                # Family 2: SwingZigZag(k_confirm), RansacTrendline, BreakoutRetest, DoubleTop, Triangle
    │   ├── structure.rs               # Family 3: BOS/CHoCH, FVG, LiquiditySweep, ORB, IB, PDH/PDL/PDC, CPR
    │   ├── orderflow.rs               # Family 4: OBI_L1..L5, MicroPrice, DepthDelta, CVD, SpreadZScore, Sweep
    │   ├── greeks.rs                  # Family 5: IVR/IVP, Skew25D, TermStructure, DealerGEX, OIBuildup4Q, PCR, VRP
    │   └── fundamentals.rs            # Family 7: PIT FII/DII (T+1 09:15 IST), sector_rs_20d, days_to_earnings, event_flags
    ├── payoff.rs                      # Family 6: 8 PayoffTemplate builders + leg delta/width specs
    ├── ir/
    │   ├── ast.rs                     # StrategyIr, ExprNode, ParamSpec (BTreeMap-only for deterministic ordering)
    │   ├── typecheck.rs               # Formal DimType unit-inference checker (rejects Price + Ratio, lag < 0)
    │   ├── canonicalize.rs            # Bridges tf_ledger::registry::canonicalize_7pass (ciborium RFC 8949 + blake3)
    │   └── eval.rs                    # Compiled stack-VM ([VmOp; 64], [f64; 32], < 15 us, 0 heap allocs in C09)
    ├── evolution/
    │   ├── ic_screen.rs               # Stage-1 Spearman rank IC + t-stat + 6m sign stability (statrs + rayon)
    │   ├── genetic.rs                 # Seeded ChaCha8Rng tournament, type-safe crossover, 3-way mutation, parsimony
    │   ├── llm_copilot.rs             # app-llm -> host Splash/oMLX (:8000/v1, $0 default, <think> strip) JSON StrategyIr + 2-retry repair
    │   └── prefilter.rs               # C16 feasibility + C14 DeadZonePrior + Valkey tf:c14:zombie:* pre-check
    └── gauntlet/
        ├── cpcv.rs                    # N=6, k=2 (15 paths) purge + 1% embargo parallelized via rayon
        ├── wfo.rs                     # 180d train / 60d test rolling WFE >= 0.50
        ├── dsr_pbo.rs                 # Bailey-Lopez de Prado DSR(C14 global_n) & PBO logits via statrs
        ├── plateau.rs                 # +-10%/+-20% + 20-draw Latin-hypercube perturbation sweep
        ├── stress.rs                  # 2x L5 slippage / +80ms RTT + real-only provenance + Black-76 shock paths
        └── runner.rs                  # Sequential 6-stage coordinator + C14 single-shot holdout token consumer

services/research-worker/src/c04_handler.rs   # C11 Lane 3 CheckpointCursor::C04Discovery micro-batch (32) executor
services/trading-engine/src/strategy_slot.rs  # Loads compiled StrategyIr into C09 P-core step() slot
```

#### `deny.toml`-Verified Pure-Rust Crate Stack ([Pillar 4](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md))
| Crate (Workspace Pinned) | License (`deny.toml`) | Exact C04 Responsibility | Dual-Arch Parity & Constraint |
|---|---|---|---|
| `ciborium 0.2.2` | `Apache-2.0` (**PASS**) | RFC 8949 Deterministic CBOR encoding of canonicalized `StrategyIr` AST (Pass 7; bytewise `cmp_value_rfc8949`, optional `cbor2 1.0.6` drop-in) | Pure Rust; identical byte stream across `aarch64-apple-darwin` & `x86_64-linux` |
| `blake3 1.8.9` | `CC0-1.0 OR Apache-2.0` (**PASS**) | Domain-separated `"truefill:c14:ast:v1"` `canonical_ast_hash` (`== BaseSignal.strategy_ir_hash`) | Pure Rust SIMD; zero OpenSSL dependency |
| `statrs 0.19.1` | `MIT` (**PASS**) | Normal CDF $\Phi$, inverse CDF $\Phi^{-1}$ (Stage-4 DSR), Spearman rank IC, and $t$-statistics | Pure Rust IEEE-754 `f64` |
| `rand_chacha 0.10.1` | `MIT OR Apache-2.0` (**PASS**) | Deterministic seeded `ChaCha8Rng` for evolutionary crossover/mutation, RANSAC pair stride, and Latin-hypercube draws | Zero ambient `thread_rng` (`ARCH-01` enforced) |
| `rayon` | `MIT OR Apache-2.0` (**PASS**) | Parallel E-core (`QOS_CLASS_UTILITY`) evaluation across 15 CPCV paths, plateau grids, and IC feature sweeps | Bounded worker pool respecting `08:45 IST` Lane 3 preemption |
| `app-llm` (scaffold) | Workspace OSS (**PASS**) | Optional `$0` host-native **Splash** / **oMLX** (`:8000/v1`, `ADR-C15-05`, legacy `--profile llm` Ollama optional) hypothesis co-pilot | Strict JSON Schema `StrategyIr` output (`<think>` stripped) validated by `typecheck.rs`; `0` runtime dependency on external paid APIs |
| `tf-core`, `tf-black76`, `tf-compute`, `tf-ledger` | Workspace safe (**PASS**) | Fixed-point `Price(i64)`/`Paise(i64)`, Black-76 Greeks/GEX, Metal `f32` Stage-1 screen (`<= 1e-5` parity), C14 7-pass canonicalizer | `100%` `#![forbid(unsafe_code)]`; `C09` CPU `f64`/`i64` verification is sole authoritative verdict (`ADR-C15-02`) |

#### `rust-app-scaffold v1.2.3` Reuse & Governance Anchors
- **Workspace & Toolchain Inheritance:** Compiles under Rust `1.100.1`, Edition `2024`, Cargo `resolver = "3"`, `rust-version = "1.95"`, inheriting root `[workspace.lints]` (`unsafe_code = "forbid"`, zero `.unwrap()`/`.expect()`/`panic!`). Registered at `# FACTORY_ANCHOR:workspace_members` ([Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md)).
- **Scaffold Crate Reuse:** Reuses `app-llm` (optional host-native **Splash**/**oMLX** OpenAI-compatible co-pilot per `ADR-C15-05` with legacy Ollama fallback), `app-jobs` (extended by C11 with fenced `lease_token` and `CheckpointCursor::C04Discovery` saving every `32` candidates), `app-pools` (bounded PG17/Valkey/NATS pools under `tf_autofactory_role` & `tf_autofactory_nats`), `app-telemetry` (`tf_c04_*` metrics + OTLP spans), and `app-migrations` (`m0014_tf_c04_strategy_and_c05_ml.rs` anchored at `FACTORY_ANCHOR:migration_mods` / `FACTORY_ANCHOR:migration_list`, passing reversible `make check-migrations`).
- **`crates/arch-tests` Enforcement:** `ARCH-01` (`syn 2.0` AST ban on `SystemTime`/`Instant::now`/`HashMap`/`thread_rng`/I/O across `crates/tf-strategy/src/{features,ir}`), `ARCH-02` (`unsafe_code = "forbid"`), `ARCH-04` (`services/research-worker` zero transitive edge to `tf-brokers` live submitters or OpenBao cert signing), and `ARCH-12` (`cargo deny check` + layer hygiene).
- **Hybrid Runtime Topology:** Discovery runs strictly on native macOS `com.truefill.research-worker` (E-Core `QOS_CLASS_UTILITY` + Metal GPU, `c15.max_gpu_mem_pct = 50%`) and `services/research-worker` Linux CI fallback; compiled `StrategyIr` runs inline inside P-Core `com.truefill.trading-engine` (`tf-trading-engine`).
- **Scaffold Lifecycle & Hygiene:** `crates/tf-strategy` sets `publish = false` (`S1`); host binaries (`tf-research-worker`, `tf-trading-engine`) boot via `app_config::bootstrap_service_config`, checkpoint and drain on `app_http::shutdown_signal`, and wrap async C11 discovery/LLM tasks with `tracing::Instrument`.
- **Implementation Plan & Bead Tracking:** [Phase 3 — C04 Strategy, C07 Position Mgmt, C08 Ledger & UI3](../implementation_plan/phase3/P3_f4_f5_c04_strategy_and_c07_position.md) (`tf-p3-f4`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 End-to-End Discovery & 6-Stage Gauntlet Pipeline
```mermaid
flowchart TB
  C13["C13 Gold/Silver Data\n(Snapshot Hash + PIT Check)"] --> FEAT["7-Family Causal Feature Engine\n(Indicators | Patterns | Structure |\nL5 Flow | Black-76 | Payoffs | PIT Fund.)"]
  FEAT --> IC["Stage 1: IC Signal Screening\n(|IC| >= 0.02, t >= 2.0, Stab >= 70%)"]
  IC --> DISC["Discovery Engines\n(Evolutionary AST + Optional Host Splash/oMLX or Ollama LLM)"]
  C14["C14 Registry\n(tf:c14:zombie:* | DeadZonePrior |\ncumulative_unique_trials_n)"] <--> DISC
  DISC --> TC["Dimensional Type-Checker\n(Price | Ratio | Bps | Vol | Count | Bool)\n+ C16 Feasibility Filter"]
  TC --> SIM["C02/C09 Parallel L5 Backtest\n(Emits BaseSignal[64D] -> C06 -> C05 -> C07)"]
  SIM --> G23["Stages 2-3: CPCV (6/2, 15 Paths, 1% Embargo)\n& WFO (Efficiency >= 0.50)"]
  G23 -->|"Fail (C14 FailReason)"| C14
  G23 --> G45["Stages 4-5: DSR(N) >= 0.95 | PBO <= 0.10\nPlateau +-20% >= 70% | 2x Cost >= 0.80"]
  G45 -->|"Fail (C14 FailReason)"| C14
  G45 --> G6{"Stage 6: Real-Only >= 0.80\nBlack-76 Shock <= 15% DD\nSingle-Shot Holdout >= 0.80"}
  G6 -->|"Fail (C14 FailReason)"| C14
  G6 -->|"Pass (tf.strategy.candidate.passed)"| OUT["Graduate to C05/C07 Enhancement\n& C17/C18 PAPER_SHADOW Queue"]

  classDef data fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef alpha fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef pass fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef reg fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class C13,FEAT data
  class IC,DISC,TC alpha
  class G23,G45,G6 gate
  class OUT pass
  class C14,SIM reg
```

### 7.2 Strategy Candidate Lifecycle State Machine
```mermaid
stateDiagram-v2
  [*] --> Drafted
  Drafted --> TypeChecked : DimType + AST cap <= 24 valid
  Drafted --> Rejected : TypeError / ParseError
  TypeChecked --> Deduplicated : C14 canonical AST unseen
  TypeChecked --> Rejected : Duplicate AST in C14
  Deduplicated --> Screened : C16 feasible + trades >= 100
  Deduplicated --> Rejected : C16 infeasible / LowTradeCount
  Screened --> GauntletRunning : CPCV / WFO / DSR / PBO / Plateau / Stress
  GauntletRunning --> Rejected : Failed any Stage 2-6a gate
  GauntletRunning --> HoldoutEval : Passed Stages 2-6a + token acquired
  HoldoutEval --> Rejected : Failed single-shot holdout
  HoldoutEval --> ShadowCandidate : Passed holdout -> C05/C06/C07/C18
  Rejected --> [*]
  ShadowCandidate --> [*]

  classDef ok fill:#dcfce7,stroke:#15803d,color:#14532d
  classDef run fill:#dbeafe,stroke:#1d4ed8,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,color:#78350f
  classDef rej fill:#ffe4e6,stroke:#be123c,color:#881337

  class ShadowCandidate ok
  class Drafted,TypeChecked,Deduplicated,Screened run
  class GauntletRunning,HoldoutEval gate
  class Rejected rej
```

### 7.3 Discovery-to-C14-to-C09 Evaluation Sequence
```mermaid
sequenceDiagram
  autonumber
  participant RW as C04 Research Worker
  participant TC as DimType Checker
  participant C14 as C14 Registry
  participant C16 as C16 Policy
  participant C09 as C09 Kernel (C02/C03)

  rect rgb(243, 232, 255)
    RW->>TC: Propose candidate StrategyIr (Evo or LLM)
    TC-->>RW: CompiledStrategy + canonical_ast_hash
  end
  rect rgb(241, 245, 249)
    RW->>C14: check_zombie(tf:c14:zombie:{canonical_ast_hex}) & claim_or_lookup(fp)
    C14-->>RW: Claimed(trial_id, cumulative_unique_trials_n)
    RW->>C16: prefilter_feasibility(payoff_spec, capital, max_dd)
    C16-->>RW: Feasible
  end
  rect rgb(219, 234, 254)
    RW->>C09: Run CPCV (15 paths) + WFO + Plateau + 2x Stress + Shock (BaseSignal)
    C09-->>RW: BacktestMetrics (real vs synth split, trades, returns)
  end
  rect rgb(254, 243, 199)
    RW->>RW: Compute DSR(cumulative_unique_trials_n) >= 0.95 & PBO <= 0.10
    RW->>C14: consume_holdout_token(candidate_family_id, dataset_snapshot_hash)
    RW->>C09: Single-shot sealed holdout backtest
    C09-->>RW: HoldoutMetrics
  end
  rect rgb(220, 252, 231)
    RW->>C14: finalize_trial(Pass / exact 9-variant FailReason -> DeadZonePrior)
  end
```

### 7.4 State Transition Guard Table
| From State | To State | Exact Guard Condition | Side Effect & Audit Target |
|---|---|---|---|
| `Drafted` | `TypeChecked` | `DimType` valid on every node AND `ast_nodes <= 24` AND `entry_predicates <= 6` | Compute canonical BLAKE3-256 AST hash |
| `TypeChecked` | `Deduplicated` | `tf:c14:zombie:{canonical_ast_hex}` absent AND `C14::claim_or_lookup` returns `Claimed` AND outside `DeadZonePrior` | Reserve 30m C14 trial lease; read `cumulative_unique_trials_n` |
| `Deduplicated` | `Screened` | C16 policy feasible AND `oos_trade_count >= 100` AND all warm-up bars masked | Persist `strategy_catalog` row |
| `Screened` | `GauntletRunning` | C11 Lane 3 checkpoint acquired and dataset hash locked | Begin Stages 2–6a sequentially |
| `GauntletRunning` | `HoldoutEval` | `CPCV >= 1.0`, `WFE >= 0.50`, `DSR >= 0.95`, `PBO <= 0.10`, `plateau >= 0.70`, `stress_2x >= 0.80`, `real_only >= 0.80`, `shock_dd <= 15%` | Atomically call `C14::consume_holdout_token` |
| `HoldoutEval` | `ShadowCandidate` | `holdout_sharpe >= 0.80` AND `holdout_dd <= c16_max_dd` | Persist `gauntlet_reports(PASS)`, publish `tf.strategy.candidate.passed` |
| Any Active | `Rejected` | Any guard violated | Persist `gauntlet_reports(FAIL, FailReason)` & update C14 `DeadZonePrior` + monotonic `+1` `cumulative_unique_trials_n` |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Edge Case & Failure Mode Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C04-01` | Subtle repainting in swing/pattern/RANSAC detector | CI prefix-truncation test (`feat(data[..t])[t] != feat(data[..t+k])[t]`) | Emit pivots strictly at `t = p + k_confirm`; ban any future slice indexing | CI hard-blocks merge; Owner: `tf-strategy` maintainer |
| `EC-C04-02` | LLM emits malformed JSON, `<think>` preamble, or dimension mismatch (`Price + RSI`) | `strip_thinking_blocks` + `StrategyCompiler::compile` returns `DimTypeMismatch` | Reject pre-execution; feed exact compiler diagnostic back to host Splash/oMLX (or Ollama) (max `2` retries) | Deterministic evolutionary engine continues unaffected; Owner: `research-worker` |
| `EC-C04-03` | Survivor bias in historical NSE F&O / NIFTY 50 stock universe | C10 symbol lineage check flags post-date constituents | Active discovery consumes C22 `ActiveUniverseSnapshot` (Top-20 intraday `MIS` candidates per broker, `<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX, excluding `PCA`/`T2T`/`ASM`/`GSM` & MCX agri); historical **2021–2026 survivorship-free evaluation** queries C10 bitemporal constituent membership `as_of(bar_date)` including delisted/excluded stocks and Aug 30, 2024 SEBI eligibility (`MQSOS ₹75L`, `MWPL ₹1,500Cr`, `ADDV ₹35Cr`) | Re-run affected campaign on corrected universe; Owner: C10/C22/C04 |
| `EC-C04-04` | Narrow overfit parameter spike (`Sharpe 3.2` at `RSI=14`, `0.4` at `RSI=15`) | Stage-5 `±10%/±20%` sweep reports `plateau_retention < 0.70` | Reject as `FailReason::FragileParamCliff` (`FRAGILE_PARAM_CLIFF`); register `DeadZonePrior` box in C14 | Evolutionary search steers away automatically; Owner: C04/C14 |
| `EC-C04-05` | Tiny-sample fluke (`12 wins / 12 trades`, `Sharpe 4.5`) | Stage-1 check `oos_trade_count < 100` | Reject immediately as `FailReason::LowTradeCount` (`LOW_TRADE_COUNT`) before CPCV | No manual action; prevents low-power candidates; Owner: C04 |
| `EC-C04-06` | Repeatedly re-testing candidates against the untouched holdout | C14 `registry_holdout_touches` shows token already consumed for `(candidate_family_id, dataset_snapshot_hash)` | Block holdout re-use via `consume_holdout_token` with `HoldoutBudgetExhausted` | Wait for fresh forward market data & new C13 snapshot; Owner: C14/Operator |
| `EC-C04-07` | Strategy exploits `BACKFILL_SYNTH=3` / `FULL_SYNTH=4` generator quirks | Stage-6 Provenance Split shows `real_only_sharpe < 0.80` despite high blended Sharpe | Reject as `FailReason::SyntheticShockFail` (`SYNTHETIC_SHOCK_FAIL`, detail `SYNTHETIC_BIAS_DETECTED`); down-weight offending feature family | Inspect C01 Black-76 backfill calibration; Owner: C01/C04 |
| `EC-C04-08` | AST rule bloat into 25-predicate spaghetti | `ast_node_count > 24` or parsimony fitness drops below threshold | Hard-reject mutations exceeding cap; apply `-0.03 * node_count` penalty | Maintains 2–6 rule explainable trees; Owner: C04 |
| `EC-C04-09` | Unadjusted stock split / 1:1 bonus creates fake `-50%` crash candle | C10 corporate-action audit mismatch on bar open vs adjusted prior close | Apply C10 exact split/bonus price & strike multiplier before feature build | Re-compact affected C13 Silver partition; Owner: C10/C13 |
| `EC-C04-10` | Missing option strikes around ATM corrupt `DealerGEX` | Snapshot strike count `< 12` or `Gamma == NaN` | Set `DealerGEX = FeatureStatus::Degraded`; treat dependent predicate as `false` | Log data gap metric to C13 quality report; Owner: C01/C13 |
| `EC-C04-11` | `f32` Metal GPU screening diverges from `f64` CPU verification | Stage-2 CPU verify differs from GPU screen Sharpe by `> 0.05` | Always treat `f64` CPU C09 result as sole authoritative gauntlet verdict (`ADR-C15-02`) | Flag GPU kernel precision bug in C15 CI; Owner: C15 |
| `EC-C04-12` | Look-ahead leak in FII/DII EOD numbers used intraday at `09:15 IST` | PIT verifier detects `available_at_ts (19:30 IST) > event_ts` | Shift EOD FII/DII availability strictly to `T+1 09:15 IST` in C13 Gold | Reject dataset until C13 Gold pipeline fixed; Owner: C13 |
| `EC-C04-13` | `NaN` / division-by-zero when flat market produces `ATR == 0` or `STD == 0` | Denominator guard `max(denom, 1e-12)` triggers | Clamp denominator with `1e-12` epsilon; return `0.0` ratio instead of `NaN` | Zero runtime panics; unit-tested on flat-price fixtures; Owner: `tf-strategy` |
| `EC-C04-14` | Expiry-day `ORB`/`IB` evaluated on shortened Muhurat / special session | C10 session calendar duration `< 90 min` | Mask `IB` when session `< 60 min`; disable `ORB` breakout on `<= 60 min` Muhurat sessions | Handled automatically via C10 session metadata; Owner: C10/C04 |
| `EC-C04-15` | `C14` PostgreSQL unavailable mid-campaign | Connection timeout `> 2_000 ms` on `check_and_reserve` | Pause C11 Lane 3 campaign checkpoint cleanly; never run untracked trials | Auto-resume from last checkpoint once Postgres recovers; Owner: C11/C14 |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped Concurrency & Race Condition Controls ([Concurrency & Continuity Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Scenario Affecting C04 | Exact Mitigation Protocol | Proof Gate |
|---|---|---|---|
| **`RACE-10`** | 16 parallel `tf-research-worker` threads mutate equivalent ASTs that canonicalize to the identical 32-byte BLAKE3 fingerprint and miss Valkey simultaneously | After 7-pass `ciborium` CBOR canonicalization, all 16 threads execute atomic `INSERT INTO registry_trials (...) ON CONFLICT (fingerprint) DO NOTHING RETURNING trial_id` with a `30 min` (`1_800 s`) lease. Exactly `1` thread evaluates; `15` skip; trigger-locked `cumulative_unique_trials_n` increments `+1` strictly once on terminal completion. | C14 16-thread contention test (`evaluations == 1`, `delta(global_n) == 1`) |
| **`RACE-14`** | Overnight C17/C11 Lane 3 preemption (`08:40 IST` soft-stop / `08:45 IST` hard preemption with `30 s` grace -> `SIGTERM` -> `SIGKILL`) strikes mid-write of Gold `c04_features` Parquet or `C04Discovery` checkpoint | Every Parquet write uses atomic staging (`_staging/<uuid>.parquet.tmp -> fsync -> rename -> fsync(parent_dir)` -> PG commit). At `08:40 IST`, `c04_handler.rs` stops claiming new trials and flushes fenced `CheckpointCursor::C04Discovery`; orphan `.tmp` files are swept on next boot (`PRE-C13-03`). | C17/C13 `SIGKILL` preemption drill (`0` corrupt Parquet files, `100%` VRAM freed `< 08:45 IST`) |
| **`RACE-09`** | Stalled `tf-research-worker` wakes after `90 s` C11 lease expiry and attempts to overwrite a newer discovery generation checkpoint | Every `CheckpointCursor::C04Discovery` update enforces monotonic fencing `WHERE job_id = $1 AND state = 'RUNNING' AND lease_token = $5`; `0` rows updated immediately aborts the zombie worker without mutating `strategy_catalog` or `gauntlet_reports`. | C11 fenced lease unit & integration suite (`0` stale overwrites) |
| **`RACE-15`** | Midnight UTC rollover (`18:30 UTC`) and US-DST MCX close shift (`23:30` vs `23:55 IST`) during Indian `ORB`/`IB`/session bar anchoring | All internal timestamps run strictly in UTC `i64` nanoseconds via `tf-core::time`; session opens/closes, `ORB`/`IB` windows, and `PDH/PDL/PDC` roll boundaries come exclusively from C10's immutable `Arc<RulesSnapshot>` (`America/New_York` offset checked at `17:00 IST`). | C10 `2020–2030` calendar & US-DST fixture suite (`100%` exact) |

#### Deterministic Continuity & Restart Recovery Proofs
1. **Live Indicator & Pivot State Reconstruction (`tf-trading-engine`):** On mid-day crash (`RACE-17`) or cold boot, `C09` restores the latest `kernel_checkpoints` snapshot + replays `TFWL` binary WAL frames (`CRC32C` verified, `< 3.0 s`) to rebuild every `CausalFeature` ring buffer (`EMA`, Wilder `RSI`/`ATR`/`ADX`, `SwingZigZag(k_confirm)`, `RansacTrendline`, `CVD`, `ORB`/`IB`) with bit-exact identical BLAKE3 `state_hash`. If booting cold without an intraday checkpoint, `DAG_PRE_MARKET_READINESS` (`C09 Hydrate`) replays trailing C13 Silver bars covering `max(W_min)` (`>= 252` daily bars for `IVR/IVP`, `>= 3 * n` intraday bars) and keeps `FeatureStatus::Warmup` masked until every referenced feature reaches `W_min`, guaranteeing zero premature signals.
2. **Discovery Campaign Resume Continuity (`tf-research-worker`):** `CheckpointCursor::C04Discovery` persists `{schema_version, campaign_id, generation, candidate_cursor, total_candidates, passed_gauntlet, global_trial_n_snapshot}` every `32`-candidate micro-batch. On resume, C04 re-fetches current monotonic `cumulative_unique_trials_n` from C14 (`PRE-C04-02`), skips already-committed fingerprints via `tf:c14:fp:*` / `registry_trials`, and preserves identical seeded `ChaCha8Rng` stream coordinates.

#### Quantitative Performance, Memory & Data-Integrity Bounds ([Perf & Integrity Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **Latency & Allocation Bounds:** Compiled `StrategyIr` stack-VM (`eval.rs`) executes in **`< 15 µs` p99** with **`0` heap allocations** per bar/tick (`dhat` verified) inside C09's `< 36.21 µs` deterministic core dispatch; batch feature screening sustains **`>= 10,000,000` feature evals/sec** via C15 Apple Silicon Metal + NEON while honoring `c15.max_gpu_mem_pct = 50%` and `256 MiB` tile caps.
- **Data-Integrity Conservation Laws Enforced:**
  - **Law 3 (Black-76 & SVI):** Family 5 options features (`IVR`, `Skew25D`, `TermStructure`, `DealerGEX`, `VRP`) rely strictly on arbitrage-free `tf-black76` Greeks (`<= 1 tick` put-call parity; Metal `f32` vs CPU `f64` parity `<= 1e-5`, with CPU `f64` C09 replay as sole authoritative gauntlet verdict).
  - **Law 5 (PIT Prefix-Truncation Causality):** $\forall t \ge W_{\min},\; |\mathcal{F}(X_{0..t})[t] - \mathcal{F}(X_{0..t+k})[t]| \le 10^{-12}$ verified across all 7 families, enforced jointly with C13 `CHECK (pit_leak_count = 0)` and `T+1 09:15 IST` FII/DII availability.
  - **Law 6 (Cryptographic Lineage):** Every `GauntletReport` pins 32-byte `canonical_ast_hash`, 32-byte C13 `dataset_snapshot_hash` (Merkle root embedding C10 `rules_snapshot_hash`), and monotonic C14 `cumulative_unique_trials_n` directly into downstream C18 `PromotionDossier` / 283-byte `TRUEFILL-CERT-V1`.

---

## 9. ADRs & RFCs

### `ADR-C04-01` — Typed, Dimension-Checked `StrategyIr` DAG Over Generated Code
- **Context:** Letting an LLM or genetic algorithm generate raw Python/Rust code introduces security risks, nondeterminism, slow compilation, and breaks AST deduplication.
- **Decision:** Express every discovered and manual strategy strictly as a typed, serializable `StrategyIr` DAG checked against `DimType` (`Price`, `Ratio`, `Bps`, `Vol`, `Count`, `Bool`) and compiled to a zero-allocation stack evaluator inside C09.
- **Alternatives Considered:** Embedded Lua or Rhai scripts (rejected: weaker dimensional safety, slower hot-path execution, harder canonical hashing).
- **Consequences:** Enables instant C14 deduplication, zero-drift live/backtest parity, human-readable UI inspection, and sub-15 µs live evaluation.

### `ADR-C04-02` — Mandatory Cumulative Global Trial Count `N` Inside DSR
- **Context:** Computing Deflated Sharpe Ratio using only a single run's trial count (`N = 50`) when 20,000 strategies were tested over prior weeks creates severe "amnesia overfitting".
- **Decision:** Every Stage-4 DSR computation must query C14's strictly monotonic `cumulative_unique_trials_n` (`N`) for the market scope and fail closed if C14 is unreachable.
- **Alternatives Considered:** Per-campaign `N` (rejected: invalidates multiple-testing statistics).
- **Consequences:** Significantly fewer strategies pass the gauntlet, drastically increasing the real-money survival rate of graduates.

### `ADR-C04-03` — Strict Causal Confirmation Lag (`k_confirm`) Over Zero-Lag Peak Labeling
- **Context:** Classic ZigZag and chart-pattern libraries back-date swing highs/lows to the exact peak bar, silently leaking `k_confirm` future bars into backtests.
- **Decision:** Every swing pivot, RANSAC trendline, BOS/CHoCH, and double top/bottom emits *strictly* at confirmation bar `t = p + k_confirm`, never retroactively mutating history.
- **Alternatives Considered:** Post-hoc pivot labeling with manual offset rules in strategy code (rejected: fragile and prone to accidental leakage).
- **Consequences:** Signals fire `k_confirm` bars later than idealized hindsight charts, but backtest and live entries match `100%` identically.

### `RFC-C04-01` — Provenance-Weighted Fitness Scoring (`REAL` vs `BACKFILL_SYNTH`)
- **Proposal:** Weight per-trade returns inside evolutionary `raw_score` by tick provenance: `w(LIVE_REAL=1) = 1.00`, `w(HIST_REAL=2) = 0.95`, `w(BACKFILL_SYNTH=3) = 0.60`, `w(FULL_SYNTH=4) = 0.25`. Combined with the hard Stage-6 `real_only_sharpe >= 0.80` gate, this extracts multi-year structural information from Black-76 backfilled chains while penalizing synthetic-only artifacts during search.

### `RFC-C04-02` — Regime-Stratified IC Feature Selection Prior
- **Proposal:** Rather than selecting features solely on unconditional full-sample IC (which hides regime-conditional edges such as negative-GEX breakouts or positive-GEX mean reversion), compute `feature_ic_stats` conditioned on each C06 Macro and Intraday regime and feed regime-tagged feature priors directly into evolutionary subtree mutation when targeting underserved C06 cells.

---

## 10. Verification & Acceptance Criteria

### 10.1 Unit & Property Tests
- [ ] **100% Prefix-Truncation Causality Suite:** For every feature across all 7 families, assert `eval(series[0..=t])[t] == eval(series[0..=t+50])[t]` to `1e-12` tolerance across `10_000` ticks/bars.
- [ ] **Dimensional Type-Checker Property Tests:** `10_000` randomly generated invalid-dimension ASTs produce `0` false accepts; canonicalizer produces identical 32-byte hashes for commutative permutations.
- [ ] **Flat-Market & Zero-Volume Fuzzing:** `0` panics, `0` `NaN`s, and `0` `Inf`s across all 7 feature families on constant-price and zero-volume inputs.

### 10.2 Integration & Parity Tests
- [ ] **C09 Backtest-to-Paper Signal Parity:** Compiled `StrategyIr` produces `100%` identical entry/exit timestamps and `Price(i64)` intents on `100_000` replayed `TickL5` packets in Backtest vs Paper mode.
- [ ] **C14 Holdout Token Enforcement:** Attempting a second `consume_holdout_token` call on the same `(candidate_family_id, dataset_snapshot_hash)` returns `HoldoutBudgetExhausted`.
- [ ] **Provenance Split Rejection Test:** A planted strategy crafted to exploit a `BACKFILL_SYNTH=3` artifact is deterministically rejected at Stage 6 with `FailReason::SyntheticShockFail` (detail `SYNTHETIC_BIAS_DETECTED`).

### 10.3 Performance & Load Benchmarks
- [ ] **Feature Throughput:** `>= 10_000_000` causal feature evaluations/sec on Apple Silicon M-series via C15.
- [ ] **Live Hot-Path Evaluation:** `< 15 µs` p99 per bar with `0` heap allocations inside `CompiledStrategy::eval`.
- [ ] **CPCV Parallel Throughput:** Complete full 15-path CPCV + plateau sweep for `100` candidates over 3 years of 1m + L5 data in `< 5` minutes on native `research-worker`.

### 10.4 Statistical & Chaos Acceptance Gates
- [ ] **Planted-Edge Benchmark:** Rediscovers `>= 9/10` planted-edge strategies embedded in realistic L5 noise (`SNR >= 1.5`).
- [ ] **Random-Walk False-Positive Gate:** Rejects `>= 990/1_000` (`>= 99%`) candidates evolved on shuffled/random-walk series via the 6-stage DSR/PBO/Plateau gauntlet.
- [ ] **C14 Disconnect Chaos Drill:** Killing Postgres mid-campaign cleanly checkpoints C11 Lane 3 and logs `0` uncounted trials.

### 10.5 Component Definition of Done (DoD — 8 Mandatory Gates)
Aligned verbatim with [Pillar — Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) Section 5, C04 is complete only when all 8 automated gates pass with recorded evidence:

| Gate | Name | Exact Verification Command & C04 Quantitative Pass Criteria |
|---|---|---|
| **Gate 1** | **Spec Parity** | All 7 feature families, 8 `PayoffTemplate`s, `StrategyIr` EBNF, `c04.*` `[min..max]` bounds, 3 SQL tables (`strategy_catalog`, `gauntlet_reports`, `feature_ic_stats`), `tf:c04:*` Valkey keys, and `tf.strategy.*` NATS subjects match this spec and [C04 Sub-Spec](subspecs/C04_causal_features_ir_and_gauntlet_math.md) 1:1. |
| **Gate 2** | **Code Hygiene** | `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock` in `crates/tf-strategy` and `services/research-worker/src/c04_handler.rs`; all campaign spans log `strategy_id`, `decision_id`, and `mode`; typed `thiserror 2.0` errors only. |
| **Gate 3** | **Static, Arch & Deny** | `cargo clippy --workspace --all-targets -- -D warnings` (`0` warnings); `cargo test -p arch-tests` passes (`ARCH-01`, `ARCH-02`, `ARCH-04`, `ARCH-12`); `cargo deny check` clean (`ciborium`, `blake3`, `statrs`, `rand_chacha`, `rayon` 100% OSS); both `aarch64-apple-darwin` and Linux CI builds green. |
| **Gate 4** | **Unit, Property & Causality** | `cargo test -p tf-strategy --lib` passes `100%`; prefix-truncation causality (`<= 1e-12`) passes all 7 families; `proptest` (`10_000` invalid ASTs) rejects `100%` of `DimType` violations; 7-pass CBOR canonicalizer yields bit-exact hashes; golden Stage-4 DSR (`0.9574` vs `0.7010` vs `0.9563`) & PBO (`1/15` vs `2/15`) tests pass. |
| **Gate 5** | **Real-Infra Integration** | Integration tests against Docker PG17, Valkey 8, NATS JS, and NVMe Parquet prove reversible `m0014` (`make check-migrations`), `RACE-10` 16-thread `ON CONFLICT` single evaluation, C14 holdout token exhaustion, and `PRE-C04-01` PIT leak abort. |
| **Gate 6** | **Benchmarks & SLAs** | `criterion 0.8` proves `CompiledStrategy::evaluate < 15 µs` p99 (`dhat` `0` allocs/bar), `>= 10M` feature evals/sec on C15, and 100-candidate 15-path CPCV + plateau `< 5 min`; random-walk false-positive rejection `>= 99%` & planted-edge recovery `>= 90%`. |
| **Gate 7** | **Docs & OpenAPI** | `scripts/dump-and-diff-openapi.sh` + `make contracts` confirm `0` drift for `POST /api/v1/discovery/campaigns`, `GET /api/v1/strategies/{strategy_id}/ir`, and `GET /api/v1/strategies/{strategy_id}/gauntlet`; all ADRs/RFCs synced in [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md). |
| **Gate 8** | **Solo-Ops & Chaos Ready** | Prometheus `tf_c04_*` metrics scraped; `tf.alerts.emit.p1` wired for PIT breach (`PRE-C04-01`) and C14 disconnect; `RACE-14` `SIGKILL` preemption drill and Postgres-kill C11 resume drill pass with `0` corrupt Parquet files and `0` uncounted trials. |

### 10.6 Strategy Discovery Paper UI Reference Screens (`64` Artboards / `16` Pages)
Rendered full-page scrollable references bundled in [`design/paper/screens/06-strategy-discovery/`](../design/paper/screens/06-strategy-discovery/):

![Strategy Discovery — Full-Page Backtest Results](../design/paper/screens/06-strategy-discovery/06-1-strategy-discovery-full-page-backtest-results.png)
![Strategy Discovery — Edge Cases & Zero Winners](../design/paper/screens/06-strategy-discovery/06-2-strategy-discovery-edge-cases-zero-winners.png)
![Strategy Discovery — Empty, Loading & Error States](../design/paper/screens/06-strategy-discovery/06-3-strategy-discovery-empty-loading-error-states.png)
![Strategy Discovery — Popups, Drawers & Interactions](../design/paper/screens/06-strategy-discovery/06-4-strategy-discovery-popups-drawers-interactions.png)

---

## 11. Traversal

- **Previous:** [C03 — Enterprise Indian RMS & SPAN](C03_indian_rms_span_charges.md) | **Next:** [C05 — Strategy-Conditioned ML](C05_strategy_ml_runtime_management.md)
- **Deep Recursive Sub-Spec:** [C04 Sub-Spec — Causal Features, `StrategyIr` Grammar & Gauntlet Math](subspecs/C04_causal_features_ir_and_gauntlet_math.md)
- **Implementation Plans & Beads:** [P3 — C04 Strategy, C07 Position Mgmt, C08 Ledger & UI3](../implementation_plan/phase3/P3_f4_f5_c04_strategy_and_c07_position.md) (`tf-p3-f4`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Coding & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Perf & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [API Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md) | [Async Events & Jobs](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Connected:** [C01 Black-76](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C06 Regime](C06_market_regime_engine.md) | [C07 Position Mgmt](C07_position_management.md) | [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | [C13 Lakehouse](C13_medallion_data_pipeline.md) | [C14 Registry](C14_permutation_search_registry.md) | [C15 Apple Silicon](C15_apple_silicon_compute_engine.md) | [C16 Constraints](C16_user_constraints_policy_engine.md) | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C22 Instrument Screener](C22_autonomous_instrument_screener.md) | [C23 Data Analytics](C23_data_analytics_and_readiness.md)

---

## Paper UI Permutation Design Captures

### 06.5 · Strategy Discovery — Top-20 Ranked Conviction Queue & Live Capital Fit

![06.5 · Strategy Discovery — Top-20 Ranked Conviction Queue & Live Capital Fit](../design/paper/screens/06-strategy-discovery/06-5-strategy-top20-conviction-queue.png)

### 06.6 · Strategy Discovery — 6-Pillar Gauntlet, Execution-Stress & Rate-Limit Matrix

![06.6 · Strategy Discovery — 6-Pillar Gauntlet, Execution-Stress & Rate-Limit Matrix](../design/paper/screens/06-strategy-discovery/06-6-strategy-gauntlet-stress-ratelimits.png)
