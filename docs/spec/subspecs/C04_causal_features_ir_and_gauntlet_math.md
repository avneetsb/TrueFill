# C04 Sub-Spec — Causal Features, `StrategyIr` Grammar & Gauntlet Math

[Home](../../README.md) | [Parent Spec](../components/C04_automated_strategy_discovery.md) | [Architecture](../../ARCHITECTURE.md) | [Glossary](../../GLOSSARY.md)

| Metadata | Value |
|---|---|
| **Parent Component** | [C04 — Automated Strategy Discovery & Creation Engine](../components/C04_automated_strategy_discovery.md) |
| **Implementation Plans & Beads** | [P3 — C04 Strategy, C07 Position Mgmt, C08 Ledger & UI3](../../implementation_plan/phase3/P3_f4_f5_c04_strategy_and_c07_position.md) (`tf-p3-f4`) \| [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Scope** | Exhaustive math, `W_min` warm-up & causal lag proofs for all 7 feature families, formal `StrategyIr` EBNF & dimensional unit-inference rules, 7-pass C14 CBOR canonicalization, and full 6-stage Anti-Overfitting Gauntlet derivations with worked numeric PASS/FAIL proofs |
| **Target Crates** | `crates/tf-strategy` (`features/*`, `ir/*`, `gauntlet/*`), `crates/tf-ledger` (`registry/canonicalize.rs`) |
| **North Star** | Zero-repaint causal alpha discovery passing honest multiple-testing statistics (`N` from C14) for durable real-money profitability |

---

## 1. Exhaustive Mathematical Specification & Causality Proofs for All 7 Feature Families

### 1.1 Formal Prefix-Invariance Causality Theorem & Warm-Up Masking
Let $X_{0..T}$ be a time-ordered stream of `TickL5` or resampled bars with timestamps $t_0 \le t_1 \le \dots \le t_T$. A feature operator $\mathcal{F}$ with exact warm-up horizon $W_{\min} \in \mathbb{N}$ is **strictly causal** iff:
1. **Warm-Up Masking Invariant:** $\forall t < W_{\min}:\; \mathcal{F}(X_{0..t})[t] = \text{FeatureStatus::Warmup}$ (no predicate in `StrategyIr` may evaluate `true` while any referenced feature returns `Warmup`).
2. **Prefix-Invariance (Zero-Repaint) Theorem:** $\forall t \ge W_{\min},\; \forall k \ge 1:\; \bigl|\mathcal{F}(X_{0..t})[t] - \mathcal{F}(X_{0..t+k})[t]\bigr| \le 10^{-12}$.
3. **Zero-NaN Denominator Guard:** Every ratio or volatility denominator $d$ applies $d_{\text{safe}} = \max(|d|, 10^{-12})$ (returning `0.0` on flat zero-range sessions rather than `NaN`/`Inf`).

### 1.2 Family 1 — Technical Indicators (Causal State Recursions)
| Feature | Exact Causal Formula (`t` uses strictly `<= t`) | Output `DimType` | Default Params (`[min..max]`) | Exact Warm-Up `W_min` | Causality Justification |
|---|---|---|---|---|---|
| `EMA(x, n)` | $\alpha = \frac{2}{n+1}$; $E_t = \alpha x_t + (1-\alpha) E_{t-1}$; seeded $E_{n-1} = \frac{1}{n}\sum_{i=0}^{n-1} x_i$ | Matches `x` | `n=20` `[3..400]` | `3 * n` | Forward IIR recursion; `3n` decays seed weight to $(1-\alpha)^{2n} < 0.018$. |
| `RSI(C, n)` | $u_t = \max(C_t - C_{t-1}, 0)$, $d_t = \max(C_{t-1} - C_t, 0)$; Wilder $\bar{u}_t = \frac{(n-1)\bar{u}_{t-1} + u_t}{n}$; $\text{RSI}_t = 100 - \frac{100}{1 + \bar{u}_t / \max(\bar{d}_t, 10^{-12})}$ | `Ratio` | `n=14` `[2..100]` | `2 * n + 1` | Uses only $(C_{t-1}, C_t)$ and prior Wilder state; `2n+1` stabilizes seed. |
| `ATR(n)` | $\text{TR}_t = \max(H_t - L_t, |H_t - C_{t-1}|, |L_t - C_{t-1}|)$; Wilder $\text{ATR}_t = \frac{(n-1)\text{ATR}_{t-1} + \text{TR}_t}{n}$ | `Price` | `n=14` `[2..100]` | `2 * n` | Strictly backward 1-bar close + current bar high/low. |
| `SuperTrend(n, m)` | $\text{ub}_{\text{raw}} = \frac{H_t+L_t}{2} + m\,\text{ATR}_t$; $\text{ub}_t = \text{ub}_{\text{raw}}$ if $(\text{ub}_{\text{raw}} < \text{ub}_{t-1} \lor C_{t-1} > \text{ub}_{t-1})$ else $\text{ub}_{t-1}$; $\text{lb}_t$ symmetric; $\text{dir}_t = +1$ if $C_t > \text{ub}_{t-1}$, $-1$ if $C_t < \text{lb}_{t-1}$, else $\text{dir}_{t-1}$ | `Price` / `Count` | `n=10` `[5..50]`, `m=3.0` `[1.0..6.0]` | `2 * n + 1` | Band latch depends solely on `t-1` band and `C_t`. |
| `AnchoredVWAP` | $\text{AVWAP}_t = \frac{\sum_{i=a}^t ((H_i+L_i+C_i)/3)\cdot V_i}{\max(\sum_{i=a}^t V_i, 1)}$ (`SESSION_OPEN`, `WEEK_OPEN`, or `LAST_CONFIRMED_PIVOT`) | `Price` | `SESSION_OPEN` | `1` post-anchor | Anchor index $a \le t$ is fixed causally; pivot anchor resets only at confirmation bar $t = p + k_{\text{confirm}}$. |
| `Bollinger(n, k)` | $\mu_t = \text{SMA}(C, n)$; $\sigma_t = \sqrt{\frac{1}{n}\sum_{i=0}^{n-1}(C_{t-i}-\mu_t)^2}$; $\text{pct\_b} = \frac{C_t - (\mu_t - k\sigma_t)}{\max(2k\sigma_t, 10^{-12})}$; $\text{bw\_bps} = \frac{2k\sigma_t}{\max(\mu_t, 10^{-12})}\cdot 10^4$ | `Price` / `Ratio` / `Bps` | `n=20` `[5..200]`, `k=2.0` `[1.0..4.0]` | `n` | Trailing `n`-bar ring buffer; exact finite-impulse response. |
| `Keltner(n_e, n_a, k)` | $\text{mid} = \text{EMA}(C, n_e)$; $\text{upper} = \text{mid} + k\,\text{ATR}(n_a)$; $\text{lower} = \text{mid} - k\,\text{ATR}(n_a)$ | `Price` | `n_e=20`, `n_a=14`, `k=2.0` | `max(3*n_e, 2*n_a)` | Composition of causal `EMA` and causal `ATR`. |
| `ADX(n)` | $+DM_t = (H_t-H_{t-1})$ if $(H_t-H_{t-1} > L_{t-1}-L_t \land H_t > H_{t-1})$ else `0`; $-DM_t$ symmetric; $\pm DI = 100\cdot\text{Wilder}(\pm DM, n)/\text{ATR}_n$; $DX = 100\frac{|+DI - -DI|}{\max(+DI + -DI, 10^{-12})}$; $\text{ADX} = \text{Wilder}(DX, n)$ | `Ratio` | `n=14` `[5..60]` | `3 * n` | Nested Wilder smoothing (`n` bars ATR + `n` bars DX + `n` bars ADX). |

### 1.3 Family 2 — Confirmed-Pivot Chart Patterns & Causal RANSAC Trendlines
**Confirmation-Lag Proof (`ADR-C04-03`):** A pivot candidate at bar $p$ requires comparing $H_p$ against $k_{\text{confirm}}$ bars on its left ($[p - k_{\text{confirm}} .. p - 1]$) and $k_{\text{confirm}}$ bars on its right ($[p + 1 .. p + k_{\text{confirm}}]$). Therefore the right boundary $p + k_{\text{confirm}}$ is not observed until timestamp $t = p + k_{\text{confirm}}$. TrueFill emits `ConfirmedPivot { pivot_bar: p, confirmed_at: t, price: H_p }` **exclusively at bar $t$** and NEVER back-writes bar $p$. Appending future bars $t+1, \dots, t+50$ cannot alter any decision made on $[0..t]$, proving exact prefix invariance.

| Feature | Exact Causal Formulation | Output `DimType` | Default Params | Exact `W_min` |
|---|---|---|---|---|
| `SwingZigZag(k, m_atr)` | At bar $t$, inspect $p = t - k_{\text{confirm}}$: confirm Swing High iff $H_p = \max(H_{p-k..p+k})$ AND $(H_p - \text{last\_SL}) \ge m_{\text{atr}}\,\text{ATR}_p$; Swing Low symmetric. | `Price` / `Count` | `k=3` `[2..10]`, `m_atr=1.0` `[0.5..4.0]` | `2 * k + 2 * n_atr` |
| `RansacTrendline(W, tol)` | Collect confirmed pivots with `confirmed_at in [t - W + 1 .. t]` (`>= 3` pivots). Enumerate deterministic pairs $(p_i, p_j)$ (capped at `64` pairs via seeded stride), fit $y(\tau) = s\tau + b$, count inliers with $|y_p - y(\tau_p)| \le \text{tol}\cdot\text{ATR}_t$, refit exact OLS on max-inlier set; emit `slope_bps_bar`, `dist_atr`, `inlier_cnt`, `r2`. | `Bps` / `Ratio` / `Count` | `W=60` `[20..250]`, `tol=0.25` `[0.10..1.00]` | `W + 2 * k` |
| `BreakoutRetest` | `breakout_up_t = (C_{t-1} <= line_{t-1}) && (C_t > line_t + buf * ATR_t) && (V_t >= v_mult * SMA(V, 20))`; `retest_hold_t` fires within `retest_bars` if `L_t <= line_t + 0.30 * ATR_t && C_t > line_t`. | `Bool` | `buf=0.20`, `v_mult=1.5`, `retest_bars=10` | `W + 20` |
| `DoubleTopBottom` | Confirmed Swing Highs `(H1, H2)` with `sep in [min_sep..max_sep]`, `|H2 - H1| <= tol * ATR_t`, neckline `N = min(L between H1..H2)`; triggers at $t$ when `C_t < N - 0.10 * ATR_t` (Double Bottom symmetric). | `Bool` | `min_sep=8`, `max_sep=60`, `tol=0.35` | `max_sep + 2 * k` |
| `TriangleFlag` | Symmetrical Triangle: `s_u < -1 bps/bar && s_l > +1 bps/bar` with apex inside `1.5 * W`; Bull Flag: prior impulse `C_{t-f} - C_{t-f-imp} >= 2.5 * ATR` followed by `f in [5..20]` channel of width `<= 1.2 * ATR` and `s_u <= 0`. | `Bool` | `imp=8`, `f_max=20` | `W + 20` |

### 1.4 Family 3 — Market Structure & Indian Session Reference Levels
| Feature | Exact Causal Formulation | Output `DimType` | Exact `W_min` | Indian Session Edge Handling |
|---|---|---|---|---|
| `BOS` / `CHoCH` | Uptrend (`HH` + `HL` on confirmed pivots): `BOS_up` fires at $t$ iff $C_t > \text{last\_confirmed\_SH}$; `CHoCH_dn` iff $C_t < \text{last\_confirmed\_HL}$ (downtrend symmetric). | `Bool` | `2 * k + 10` | Never references unconfirmed right-hand pivots. |
| `FVG` | `bull_fvg_t = (L_t - H_{t-2}) >= min_fvg_atr * ATR_t`; `bear_fvg_t = (L_{t-2} - H_t) >= min_fvg_atr * ATR_t`; active until `>= 50%` mitigated. | `Bool` / `Price` | `max(3, 2 * n_atr)` | Strictly evaluated at bar $t$ closing (`H_{t-2}` and `L_t` both known). |
| `LiquiditySweep` | `bull_sweep_t = (L_t < prior_SL - sweep_ticks * tick_size) && (C_t > prior_SL)` (bearish sweep symmetric). | `Bool` | `2 * k + 1` | Uses C10 exact `tick_size` (`500` = `₹0.05` or `100` = `₹0.01`). |
| `Indian ORB` | `ORB_H = max(H)`, `ORB_L = min(L)` over `09:15:00..09:30:00 IST` (15m NSE/BSE; MCX open + 15m via C10). | `Price` | `orb_mins` (`15` 1m bars) | Masked (`Warmup`) until `09:30:00 IST` closes; disabled on `<= 60m` Muhurat sessions (`EC-C04-14`). |
| `Indian IB` | `IB_H = max(H)`, `IB_L = min(L)` over `09:15:00..10:15:00 IST` (`60m` Initial Balance). | `Price` | `ib_mins` (`60` 1m bars) | Masked until `10:15:00 IST` closes; masked on `< 60m` special sessions. |
| `PDH / PDL / PDC` | Prior session High, Low, Close divided by C10 overnight corporate-action split/bonus factor $F_{\text{adj}}$. | `Price` | `1` prior session | Zero artificial `-50%` gap on 1:1 bonus (`EC-C04-09`). |
| `CPR` | `Pivot = (PDH+PDL+PDC)/3`, `BC = (PDH+PDL)/2`, `TC = 2*Pivot - BC`, `cpr_width_bps = |TC - BC| / Pivot * 10_000`. | `Price` / `Bps` | `1` prior session | Narrow `cpr_width_bps < 25` flags high-probability trend day. |

### 1.5 Family 4 — L5 Order Flow & Microstructure (`TickL5` Zero-Alloc)
| Feature | Exact Causal Mathematical Formula | Output `DimType` | Default Params | Exact `W_min` |
|---|---|---|---|---|
| `OBI_L1..L5` | $\text{OBI}(k) = \frac{\sum_{i=1}^k w_i b_i - \sum_{i=1}^k w_i a_i}{\max(\sum_{i=1}^k w_i(b_i + a_i), 1)}$, $w_i = e^{-0.5(i-1)}$; also unweighted `OBI_L1`, `OBI_L5` $\in [-1, +1]$. | `Ratio` | `decay=0.50` `[0.0..1.5]` | `1` tick |
| `MicroPrice` | $P_{\text{micro}} = \frac{\text{bid}_1 \cdot a_1 + \text{ask}_1 \cdot b_1}{\max(b_1 + a_1, 1)}$; $\text{micro\_skew\_bps} = \frac{P_{\text{micro}} - P_{\text{mid}}}{\max(P_{\text{mid}}, 10^{-12})}\cdot 10^4$. | `Price` / `Bps` | Fixed | `1` tick |
| `DepthDelta` | $\Delta B_t = \sum_{i=1}^5 (b_{i,t} - b_{i,t-1})$, $\Delta A_t = \sum_{i=1}^5 (a_{i,t} - a_{i,t-1})$; rolling sum $\sum_{j=0}^{W_d-1}(\Delta B_{t-j} - \Delta A_{t-j})$. | `Count` | `W_d=20` ticks `[5..200]` | `W_d` ticks |
| `CVD` | Quote-rule trade sign $s_t = +1$ if $\text{ltp}_t \ge \text{ask}_{1,t-1}$, $-1$ if $\text{ltp}_t \le \text{bid}_{1,t-1}$, else $\text{sign}(\text{ltp}_t - \text{ltp}_{t-1})$; $\text{CVD}_t = \text{CVD}_{t-1} + s_t \cdot \text{ltq}_t$ (reset daily at session open). | `Count` | Daily reset | `1` tick |
| `SpreadZScore` | $\text{spr}_t = \frac{\text{ask}_1 - \text{bid}_1}{P_{\text{mid}}}\cdot 10^4$; $z_t = \frac{\text{spr}_t - \text{SMA}(\text{spr}, W_s)}{\max(\text{STD}(\text{spr}, W_s), 10^{-6})}$. | `Ratio` | `W_s=60` bars `[20..300]` | `W_s` bars |
| `AggressiveSweep` | Emits `+1` (buy) / `-1` (sell) iff trades within `<= 250 ms` clear `>= 2` consecutive L5 levels with `burst_qty >= v_sweep * SMA(ltq, 60)`. | `Count` | `v_sweep=3.0` `[1.5..10.0]` | `60` ticks |

### 1.6 Family 5 — Black-76 Volatility & Options Microstructure (`tf-black76`)
| Feature | Exact Causal Mathematical Formula | Output `DimType` | Default Params | Exact `W_min` |
|---|---|---|---|---|
| `IVRank` / `IVP` | Over rolling `W_iv = 252` trading days of 30-DTE constant-maturity ATM IV: $\text{IVR} = \frac{\text{IV}_t - \min}{\max(\max - \min, 10^{-6})}\cdot 100$; $\text{IVP} = \frac{100}{W_{\text{iv}}}\sum_{i=1}^{W_{\text{iv}}} \mathbf{1}[\text{IV}_{t-i} < \text{IV}_t]$. | `Ratio` | `W_iv=252` (`60` min) | `252` days (`60` min) |
| `Skew25D` | $\text{skew}_{25\Delta} = \text{IV}(25\Delta\text{ Put}) - \text{IV}(25\Delta\text{ Call})$ (annualized vol points). | `Vol` | Front & next expiry | `1` chain snapshot |
| `TermStructure` | $\text{ts\_slope} = \text{IV}(\text{ATM}, T_{\text{next}}) - \text{IV}(\text{ATM}, T_{\text{front}})$ (`> 0` contango; `< 0` event backwardation). | `Vol` | Front vs next | `1` chain snapshot |
| `DealerGEX` | $\text{GEX} = \sum_{k \in \text{ATM}\pm 15} (\text{OI}_k \cdot \Gamma_k \cdot \text{Mult} \cdot S^2 \cdot 0.01 \cdot s_k)$ ($s_k = +1$ CE, $-1$ PE); $\text{gex\_adv\_ratio} = \text{GEX} / \text{ADV}_{20\text{d}}$. | `Price` / `Ratio` | `strike_band=15` (`>= 12` valid strikes `PRE-C04-06`) | `1` chain snapshot |
| `OIBuildup4Q` | `+2` `LONG_BUILDUP` ($\Delta P > 0, \Delta\text{OI} > 0$), `-2` `SHORT_BUILDUP` ($\Delta P < 0, \Delta\text{OI} > 0$), `+1` `SHORT_COVERING` ($\Delta P > 0, \Delta\text{OI} < 0$), `-1` `LONG_UNWINDING` ($\Delta P < 0, \Delta\text{OI} < 0$). | `Count` | Bar-over-bar delta | `2` bars |
| `PCR` | $\text{PCR}_{\text{OI}} = \frac{\sum \text{OI}_{\text{PE}}}{\max(\sum \text{OI}_{\text{CE}}, 1)}$; $\text{PCR}_{\text{Vol}} = \frac{\sum V_{\text{PE}}}{\max(\sum V_{\text{CE}}, 1)}$. | `Ratio` | Active expiry chain | `1` chain snapshot |
| `VRP` | $\text{VRP} = \text{IV}_{\text{ATM,ann}} - \text{RV}_{20}$, where $\text{RV}_{20} = \sqrt{\frac{252}{20}\sum_{i=0}^{19} \ln(C_{t-i} / C_{t-i-1})^2}$. | `Vol` | `rv_window=20` `[10..60]` | `21` trading days |

### 1.7 Family 6 (8 Payoff Templates) & Family 7 (PIT Fundamentals + 64D `state_vec`)
| # | `PayoffTemplate` | Legs | Strike / Delta Construction | C02 Dispatch Mode | C03 Margin Profile |
|---|---|---|---|---|---|
| `1` | `EQ_DIRECTIONAL` | `1` | Cash Equity **strictly `MIS` intraday** (long/short; flat by **`15:10 IST`**; `CNC`/`NRML`/overnight/swing/BTST forbidden in automated execution) | Single / `SplitOrder` | `INTRADAY_MIS_ONLY` (zero CAS) |
| `2` | `FUT_DIRECTIONAL` | `1` | Front or next expiry Index, Stock, or MCX Futures | Single / `SplitOrder` | SPAN + Exposure (`200+` bps) |
| `3` | `SINGLE_OPT_LONG` | `1` | Long `CE`/`PE` at target Black-76 $|\Delta| = 0.50$ `[0.25..0.75]` | `OptionsOrder` | Upfront cash premium (`₹0` Exposure) |
| `4` | `VERTICAL_DEBIT_SPREAD` | `2` | Long ATM/ITM + Short OTM `d_width` strikes away | `HedgeFirstBasket` | Defined max loss = net debit |
| `5` | `VERTICAL_CREDIT_SPREAD` | `2` | Short OTM ($0.25\Delta$) + Long protective wing | `HedgeFirstBasket` (Tier 1 wing first) | `HEDGED_SPREAD_ONLY` SPAN credit |
| `6` | `IRON_CONDOR` | `4` | Short OTM CE + Short OTM PE + 2 Long protective wings | `HedgeFirstBasket` (2 wings -> 2 shorts) | `HEDGED_SPREAD_ONLY` (`~52%` SPAN save) |
| `7` | `SHORT_STRANGLE_HEDGED` | `4` | Short `0.16Δ` CE/PE + deep-OTM `0.03Δ` tail wings | `HedgeFirstBasket` (tail wings first) | Caps C03 `7×3` tail stress |
| `8` | `CALENDAR_DIAGONAL_SPREAD` | `2` | Short front expiry + Long next expiry (same/offset strike) | `HedgeFirstBasket` (long back-month first) | Captures `TermStructure` & theta edge |

**Family 7 — Strictly Point-in-Time Fundamentals, FII/DII & Event Tags (`available_at_ts <= event_ts`, `PRE-C04-01`):**
- `fii_net_fut_oi_z60` (`Ratio`, `W_min = 60` trading days; EOD `19:30 IST` release strictly stamped available at **`T+1 09:15 IST`** per `EC-C04-12`).
- `fii_dii_cash_net_ratio` (`Ratio`, `W_min = 20` trading days; daily net FII+DII cash / NIFTY cash turnover, `T+1 09:15 IST`).
- `sector_rs_20d` (`Ratio`, `W_min = 20` trading days; stock 20d return minus NIFTY 50 20d return).
- `days_to_earnings` (`Count`, `W_min = 0`; `i32` clamped to `[0..90]`, sourced from C13 PIT corporate calendar).
- `event_flags` (`u16` bitmask, `W_min = 0`; `WEEKLY_EXPIRY | MONTHLY_EXPIRY | RBI_MPC | UNION_BUDGET | INDEX_REBAL | CORP_ACTION_EXDATE | RESULTS_WINDOW`).

**Shared 64-Dimensional Causal `state_vec: [f32; 64]` Layout (C04 -> C06 -> C05 -> C08 `vector(64)`):**
- `[0..31]` (`32` floats): C04 normalized Families 1–3 & 7 features (zero-filled, finite-checked).
- `[32..39]` (`8` floats): Populated downstream by [C06 `RegimeVector`](../components/C06_market_regime_engine.md) (`0.0` at C04 emission).
- `[40..47]` (`8` floats): Family 4 L5 orderflow (`OBI_L1`, `OBI_L5`, `micro_skew_bps`, `spread_bps`, `z_spread`, `depth_delta`, `cvd_norm`, `sweep_flag`).
- `[48..55]` (`8` floats): Family 5 Black-76 (`iv_bps`, `ivr`, `skew_25d`, `ts_slope`, `delta`, `gamma`, `vega`, `vrp`).
- `[56..63]` (`8` floats): Populated downstream by [C07](../components/C07_position_management.md)/[C03](../components/C03_indian_rms_span_charges.md)/[C09](../components/C09_unified_deterministic_kernel.md) live position, SPAN util, cash ratio, and session time-to-close.

---

## 2. Formal `StrategyIr` EBNF, Dimensional Inference & 7-Pass C14 CBOR Canonicalization

### 2.1 Complete Formal EBNF Grammar (`crates/tf-strategy/src/ir/ast.rs`)
```ebnf
StrategyIr   := RegimeFilter "->" EntryBlock "->" PayoffSpec "->" SizingSpec "->" ExitSpec ;
RegimeFilter := BoolExpr ;
EntryBlock   := "LONG:" OptBoolExpr "SHORT:" OptBoolExpr ;
OptBoolExpr  := "NONE" | BoolExpr ;

BoolExpr     := "And(" BoolExpr ("," BoolExpr)+ ")"
              | "Or("  BoolExpr ("," BoolExpr)+ ")"
              | "Not(" BoolExpr ")"
              | "Cmp(" CmpOp "," NumExpr<D> "," NumExpr<D> ")"
              | "Cross(" CrossOp "," NumExpr<D> "," NumExpr<D> ")"
              | "FlagSet(" EventFlagMask ")" ;

CmpOp        := "Lt" | "Le" | "Gt" | "Ge" | "Eq" | "Neq" ;
CrossOp      := "CrossAbove" | "CrossBelow" ; (* causal: (a_{t-1} <= b_{t-1} && a_t > b_t) *)

NumExpr<D>   := "FeatureRef(" FeatureId "," ParamBindList "," LagBars ")"
              | "Const(" FiniteF64 "," D ")"
              | "BinArith(" ("Add" | "Sub") "," NumExpr<D> "," NumExpr<D> ")"
              | "RatioDiv(" NumExpr<D> "," NumExpr<D> ")"
              | "Scale(" NumExpr<D> "," NumExpr<Ratio> ")"
              | "MinMax(" ("Min" | "Max") "," NumExpr<D> "," NumExpr<D> ")" ;

DimType      := "Price" | "Ratio" | "Bps" | "Vol" | "Count" | "Bool" ;
LagBars      := "0" | "1" | "2" | "3" | "4" | "5" ; (* strictly non-negative causal lag *)
```

Structural bounds checked at compile time: `ast_node_count <= 24` (`discovery.ast.max_nodes`, `[6..40]`), `entry_predicates <= 6` (`discovery.ast.max_entry_predicates`, `[1..10]`), and every numeric literal satisfies `val.is_finite()`.

### 2.2 Dimensional Unit-Inference Rules (`typecheck.rs`)
Let $\Gamma \vdash e : D$ assert expression $e$ has valid dimension $D \in \{\text{Price}, \text{Ratio}, \text{Bps}, \text{Vol}, \text{Count}, \text{Bool}\}$:

| Construct | Premise Judgments | Conclusion Type | Rejected Nonsense Counterexamples (`TypeError::DimensionMismatch`) |
|---|---|---|---|
| `FeatureRef(id, p, lag)` | `catalog[id].dim == D` and `lag >= 0` | $\Gamma \vdash e : D$ | `lag < 0` rejected (`CausalViolation`); unknown `id` rejected |
| `BinArith(Add\|Sub, a, b)` | $\Gamma \vdash a : D$ AND $\Gamma \vdash b : D$ AND $D \ne \text{Bool}$ | $\Gamma \vdash e : D$ | `Price + Ratio`, `ATR + RSI`, `Bps - Vol` -> **Compile Error** |
| `RatioDiv(a, b)` | $\Gamma \vdash a : D$ AND $\Gamma \vdash b : D$ AND $D \ne \text{Bool}$ | $\Gamma \vdash e : \text{Ratio}$ | `Price / Count`, `Vol / Bps` -> **Compile Error** |
| `Scale(a, r)` | $\Gamma \vdash a : D$ ($D \ne \text{Bool}$) AND $\Gamma \vdash r : \text{Ratio}$ | $\Gamma \vdash e : D$ | `Scale(ATR, Price)` -> **Compile Error** (`2.5 * ATR` valid since `2.5 : Ratio`) |
| `Cmp(op, a, b)` | $\Gamma \vdash a : D$ AND $\Gamma \vdash b : D$ AND $D \ne \text{Bool}$ | $\Gamma \vdash e : \text{Bool}$ | `RSI(14) < ATR(14)`, `DealerGEX == SpreadBps` -> **Compile Error** |
| `Cross(op, a, b)` | $\Gamma \vdash a : D$ AND $\Gamma \vdash b : D$ AND $D \ne \text{Bool}$ | $\Gamma \vdash e : \text{Bool}$ | `CrossAbove(EMA(20), OBI_L5)` -> **Compile Error** |
| `And / Or / Not` | All child expressions have type $\text{Bool}$ | $\Gamma \vdash e : \text{Bool}$ | `And(RSI(14), FlagSet(0x01))` -> **Compile Error** |

### 2.3 Exact 7-Pass C14 CBOR Canonicalization Pipeline & Worked AST Equivalence Trace
```mermaid
flowchart LR
  AST["Type-Checked StrategyIr AST\n(<= 24 Nodes, <= 6 Predicates)"] --> P12["Passes 1-2:\nFlattenAssociative (AND/OR/ADD/MUL)\nEliminateDoubleNeg & DeadConst"]
  P12 --> P34["Passes 3-4:\nNormalizeComparisons (Ind < Lit)\nQuantizeNumericParams (grid_step, -0->+0)"]
  P34 --> P56["Passes 5-6:\nDeduplicateIdempotentOperands\nSortCommutativeOperands (Lex Bytes)"]
  P56 --> P7["Pass 7:\nStripMetadata + RFC 8949 Deterministic CBOR\nBlake3('truefill:registry:ast:v1' || cbor)"]
  P7 --> ZOM{"Valkey Anti-Zombie\ntf:registry:zombie:{hex}"}
  ZOM -->|"Retired (< 180d)"| BLK["BlockedZombieRetired\n(0 Compute Spent)"]
  ZOM -->|"Clear"| FP["C14 9-Field Composite Fingerprint\nBlake3('truefill:registry:fp:v1' || ...)"]
  FP -->|"Cache Hit"| SKIP["CachedHit (< 0.5 ms)\nSkip Duplicate Backtest"]
  FP -->|"Unseen"| CLAIM["Atomic Postgres Lease Claim\nRead Monotonic Global N"]

  classDef data fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef kern fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef synth fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef risk fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class AST data
  class P12,P34,P56 synth
  class P7,FP neutral
  class ZOM warn
  class BLK risk
  class SKIP,CLAIM kern
```

**Worked Equivalence Trace:**
- **Raw Candidate 1 (Evolution):** `And(And(Cmp(Gt, Const(30.0000001, Ratio), FeatureRef(RSI, 14)), Not(Not(Cmp(Gt, FeatureRef(OBI_L5), Const(0.25, Ratio))))), Const(true, Bool))`
- **Raw Candidate 2 (LLM Co-Pilot):** `And(Cmp(Gt, FeatureRef(OBI_L5), Const(0.25000000004, Ratio)), Cmp(Lt, FeatureRef(RSI, 14), Const(30.0, Ratio)), Cmp(Lt, FeatureRef(RSI, 14), Const(30.0, Ratio)))`
- **Stepwise Convergence:**
  1. `Pass 1 (FlattenAssociative)` flattens nested `And` in Candidate 1 into 3 siblings.
  2. `Pass 2 (EliminateDoubleNegAndDeadConst)` drops `Not(Not(...))` and `Const(true)`.
  3. `Pass 3 (NormalizeComparisons)` flips `30.0 > RSI(14)` to `RSI(14) < 30.0`.
  4. `Pass 4 (QuantizeNumericParams)` snaps `30.0000001 -> 30.0` (`grid_step = 0.5`) and `0.25000000004 -> 0.25` (`grid_step = 0.05`).
  5. `Pass 5 (DeduplicateIdempotentOperands)` collapses duplicate `RSI(14) < 30.0` in Candidate 2.
  6. `Pass 6 (SortCommutativeOperands)` sorts `[OBI_L5 > 0.25, RSI(14) < 30.0]` lexicographically by canonical CBOR bytes.
  7. `Pass 7 (StripMetadataAndCanonicalCbor)` strips node IDs/labels, emits identical RFC 8949 Deterministic CBOR (`ciborium 0.2.2`, bytewise `cmp_value_rfc8949`, optional `cbor2 1.0.6`), and hashes with `blake3 1.8.9` (`"truefill:registry:ast:v1"`) -> **bit-exact identical `canonical_ast_hash` (`== BaseSignal.strategy_ir_hash`)**, preventing duplicate compute and double-counting in C14 `N`.

### 2.4 Compiled Zero-Allocation Stack-VM Evaluator (`eval.rs`, `< 15 µs` in C09)
To guarantee bit-exact parity between `research-worker` backtests and `trading-engine` live execution with `0` heap allocations (`NFR-C04`), `StrategyCompiler::compile()` flattens the canonical `StrategyIr` DAG in post-order into a fixed-capacity bytecode array (`[VmOp; 64]`, value stack `[f64; 32]`, boolean stack `[bool; 16]`):

| Opcode (`#[repr(u8)]`) | Stack Effect | Semantics & Zero-NaN Guarantee |
|---|---|---|
| `LoadFeature { slot_idx, lag }` | `-> val: f64` | Reads ring slot `feature_ring[slot_idx][t - lag]`; aborts evaluation with `None` if `FeatureStatus != Ready` |
| `LoadConst { val }` | `-> val: f64` | Pushes quantized finite `f64` constant |
| `Add / Sub / Scale` | `a, b -> res: f64` | Fixed-order IEEE-754 `f64` arithmetic (no FMA variance across CPU builds) |
| `RatioDiv` | `a, b -> res: f64` | Returns `if b.abs() < 1e-12 { 0.0 } else { a / b }` (strictly zero `NaN`/`Inf`) |
| `Cmp(op)` | `a, b -> bit: bool` | Evaluates `<, <=, >, >=, ==, !=` over same-dimension operands |
| `Cross(op)` | `a_prev, b_prev, a, b -> bool` | Causal cross check: `CrossAbove := (a_prev <= b_prev) && (a > b)` |
| `FlagSet(mask)` | `-> bit: bool` | `(rules_event_flags & mask) == mask` |
| `BoolAnd / BoolOr / BoolNot` | `bool... -> bool` | Flat boolean combinators; short-circuits `RegimeFilter == false` in `< 200 ns` |

---

## 3. Discovery Engines: Stage-1 IC Screening & Evolutionary Typed-AST Math

### 3.1 Stage-1 Rank IC Screening & Regime-Stratified Priors (`RFC-C04-02`)
Before evolving multi-predicate trees, `ic_screen.rs` scores every candidate feature $x_t$ against forward log-returns $r_{t \to t+h} = \ln(P_{t+h} / P_t)$ across horizons $h \in \{5\text{m}, 15\text{m}, 60\text{m}, 1\text{d}\}$ and [C06](../components/C06_market_regime_engine.md) regime slices using Spearman rank correlation $\rho_s$:

$$\rho_s = 1 - \frac{6 \sum_{i=1}^{M} d_i^2}{M(M^2 - 1)}, \qquad t_{\text{stat}} = \rho_s \sqrt{\frac{M - 2}{\max(1 - \rho_s^2,\; 10^{-12})}}$$

A feature enters the active mutation pool strictly if it clears all three filters:
1. **Signal Strength:** $|\rho_s| \ge 0.02$ (`feature_ic_stats.spearman_ic`).
2. **Statistical Significance:** $|t_{\text{stat}}| \ge 2.0$ (`feature_ic_stats.t_stat`).
3. **Temporal Stability:** Identical sign of $\rho_s$ in `>= 70%` of non-overlapping rolling 6-month blocks (`feature_ic_stats.sign_stability >= 0.70`).

### 3.2 Evolutionary Typed-AST Operators & Anti-Zombie / Dead-Zone Filtering
| Parameter / Operator | Exact Configuration | Deterministic Behavior |
|---|---|---|
| **Population & Generations** | `pop_size = 200` `[50..1_000]`, `max_generations = 50` `[10..300]` | Seeded strictly from C14 run seed (`ChaCha8Rng`) |
| **Selection & Elitism** | `tournament_k = 5` `[2..15]`, `elitism_pct = 5%` (`10` elites) | Top `10` individuals copied verbatim into next generation |
| **Subtree Crossover** | `p_crossover = 0.70` `[0.30..0.90]` | Swaps two subtrees strictly matching `DimType` while enforcing `nodes <= 24` and `predicates <= 6` |
| **3-Way Mutation** | `p_mutation = 0.25` `[0.05..0.50]` (`1/3` each mode) | (a) Gaussian param shift $\delta \sim \mathcal{N}(0,\; 0.10(\max-\min))$ snapped to `step` & clamped; (b) same-dim operator flip (`Gt <-> Lt`, `And <-> Or`); (c) IC-prior subtree replacement |
| **C14 Dead-Zone & Zombie Pruning** | Pre-fetched `DeadZonePrior` hyperboxes + `tf:registry:zombie:{hex}` | Rejects candidate pre-backtest if inside hard-exclusion box (`weight = 1.0`, `>= 3` contiguous failures) or within `180d` C18 retirement cooldown |
| **Host LLM Co-Pilot (`Splash`/`oMLX` or Ollama)** | `app-llm` OpenAI-compatible JSON Schema `StrategyIr` (`<think>` stripped, `ADR-C15-05`) + `discovery.llm.max_repair_retries = 2` | Passes identical `DimType` check, C14 dedup, C16 filter, and 6-stage gauntlet; compiler error sent back up to `2` times |

---

## 4. Six-Stage Anti-Overfitting Gauntlet: Derivations & Worked Numeric Proofs

### 4.1 Complete 6-Stage Sequential Gate & `FailReason` Mapping
```mermaid
flowchart TB
  CAND["Unseen Candidate\n(C14 Claimed + Global N Read)"] --> S1["Stage 1: Fast Filter & C16 Feasibility\noos_trades >= 100 | raw_exp > 0"]
  S1 -->|"Fail"| F1["LowTradeCount / NegativeAlpha"]
  S1 --> S2["Stage 2: CPCV (N=6, k=2 -> 15 Paths)\nPurge + 1% Embargo | Med SR >= 1.0 | >=12/15 Pos"]
  S2 -->|"Fail"| F2["FailedCpcv"]
  S2 --> S3["Stage 3: WFO (180d Train / 60d Test)\nWFE = ann_oos / ann_is >= 0.50"]
  S3 -->|"Fail"| F2
  S3 --> S4["Stage 4: Multiple-Testing Correction\nDSR(C14 N) >= 0.95 AND PBO <= 0.10 (<=1/15 neg)"]
  S4 -->|"Fail"| F4["FailedDsrOrPbo"]
  S4 --> S5["Stage 5: Plateau +-10%/+-20% >= 70%\nAND 2x Slippage/+80ms Latency SR >= 0.80"]
  S5 -->|"Fail"| F5["FragileParamCliff / KilledBySlippageFees"]
  S5 --> S6["Stage 6: Real-Only SR >= 0.80 +\nBlack-76 Shock DD <= 15% + Single-Shot Holdout >= 0.80"]
  S6 -->|"Fail"| F6["SyntheticShockFail / ExcessDrawdown / NegativeAlpha"]
  S6 -->|"PASS"| GRAD["Emit tf.strategy.candidate.passed\n-> C05/C07 Enhancement & C17/C18 PAPER_SHADOW"]

  classDef data fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef kern fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef synth fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef risk fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class CAND data
  class S1,S2,S3 neutral
  class S4,S5 synth
  class S6 warn
  class F1,F2,F4,F5,F6 risk
  class GRAD kern
```

### 4.2 Stage 1 (Fast Filter, Provenance Weights & Parsimony) and Stage 2 (CPCV `N=6, k=2`)
- **Stage 1 Fitness & Feasibility:** During evolutionary search (`FR-C04-03`, `RFC-C04-01`), each trade return is weighted by tick provenance (`LIVE_REAL=1.00`, `HIST_REAL=0.95`, `BACKFILL_SYNTH=0.60`, `FULL_SYNTH=0.25`) and penalized by AST complexity: $\text{fitness} = \text{raw\_score} - 0.03 \times \text{node\_count}$. Before entering Stage 2, candidates must clear C16 capital/SPAN/max-DD feasibility, `raw_expectancy > 0` (`FailReason::NegativeAlpha`), and `oos_trade_count >= 100` (`FailReason::LowTradeCount`).
- **Stage 2 — Combinatorial Purged Cross-Validation (CPCV, `N_groups = 6`, `k_test = 2`):**
  1. Partition chronological dataset of $B$ bars (excluding the sealed final `20%` holdout) into $N = 6$ contiguous equal-time blocks $G_1, \dots, G_6$.
  2. Enumerate all $\binom{6}{2} = \frac{6 \times 5}{2} = 15$ holdout test pairs $(G_i, G_j)$ (`15` paths). Every block appears in $\frac{k}{N}\binom{N}{k} = \frac{2}{6}\times 15 = 5$ distinct test paths, assembling `5` complete non-overlapping OOS backtest histories.
  3. **Purge Rule:** Remove every training trade $m$ whose holding interval $[t_{\text{entry}, m}, t_{\text{exit}, m}]$ overlaps any test block boundary $[t_{\text{start}}(G_{\text{test}}), t_{\text{end}}(G_{\text{test}})]$.
  4. **Embargo Rule:** Drop `ceil(B * 0.01)` (`1.0%` of total bars) immediately following the end of every test block from the subsequent training block so serial autocorrelation in intraday volatility cannot leak backward.
  5. **Numeric Gate:** Median path Sharpe `>= 1.00` AND positive-Sharpe paths `>= 12 / 15` (`80%`). *Worked Pass:* median `1.42`, `14/15` (`93.3%`) positive -> PASS. *Worked Fail:* median `1.15`, `10/15` (`66.7%`) positive -> FAIL (`FailReason::FailedCpcv`).

### 4.3 Stage 3 — Walk-Forward Optimization (`WFO`)
Roll `180` trading-day train / `60` trading-day OOS test windows stepped by `60` trading days across trending, choppy, high-VIX, low-VIX, and expiry regimes. Compute Walk-Forward Efficiency:
$$\text{WFE} = \frac{\text{ann\_return}_{\text{OOS}}}{\max(\text{ann\_return}_{\text{IS}}, 10^{-6})} \ge 0.50$$
*Worked Pass:* `ann_return_is = 28.0%`, `ann_return_oos = 17.5%` -> `WFE = 0.625 >= 0.50`. *Worked Fail:* `ann_return_is = 42.0%`, `ann_return_oos = 14.0%` -> `WFE = 0.333 < 0.50` -> FAIL (`FailReason::FailedCpcv`, detail `WFO_EFFICIENCY_LOW`).

### 4.4 Stage 4 — Bailey-López de Prado DSR (with C14 Cumulative `N`) & PBO Worked Proofs
**Deflated Sharpe Ratio (`DSR`) Exact Formula:**
Let $T$ be the number of return observations (daily bars, e.g., $T = 756$ = `3` Indian trading years), $\widehat{\text{SR}} = \text{SR}_{\text{ann}} / \sqrt{252}$ be the per-period observed Sharpe ratio, $\gamma_3$ (`skew`) and $\gamma_4$ (`kurt`, raw kurtosis where normal $= 3.0$) be sample return moments, $N = \text{cumulative\_unique\_trials\_n}$ fetched strictly from [C14](../components/C14_permutation_search_registry.md) (`PRE-C04-02`, fail-closed), $\text{Var}_{\text{trials}}$ be the cross-trial variance of per-period Sharpes across the C14 search scope, and $\gamma = 0.5772156649$ be the Euler-Mascheroni constant:

$$\text{SR}_0 = \sqrt{\text{Var}_{\text{trials}}}\left[(1 - \gamma)\,\Phi^{-1}\!\left(1 - \frac{1}{N}\right) + \gamma\,\Phi^{-1}\!\left(1 - \frac{1}{N e}\right)\right]$$

$$\text{DSR} = \Phi\!\left(\frac{(\widehat{\text{SR}} - \text{SR}_0)\sqrt{T - 1}}{\sqrt{1 - \gamma_3\,\widehat{\text{SR}} + \frac{\gamma_4 - 1}{4}\,\widehat{\text{SR}}^2}}\right) \ge 0.95$$

**Worked Numeric DSR Comparison (`T = 756` days, `std_trials_ann = 0.40` => `Var_trials = 0.40^2 / 252 = 0.00063492`):**

| Candidate | Annualized `SR_ann` (`daily SR_hat`) | Moments (`skew`, `kurt`) | Trial Count `N` | `SR_0` (`ann`) | Non-Normal Denom | `z_stat` | **Exact `DSR`** | **Stage-4 Verdict (`>= 0.95`)** |
|---|---|---|---|---|---|---|---|---|
| **Candidate B (Naive `N=50` Bug)** | `1.95` (`0.122838`) | `-0.60`, `6.0` | `50` (Local amnesia!) | `0.057357` (`0.9105`) | `1.045258` | `+1.7213` | **`0.9574`** | **FALSE PASS (Why `ADR-C04-02` forbids local `N`!)** |
| **Candidate B (Honest C14 `N`)** | `1.95` (`0.122838`) | `-0.60`, `6.0` | **`25,000` (C14)** | `0.102785` (`1.6317`) | `1.045258` | `+0.5272` | **`0.7010`** | **REJECTED (`FailReason::FailedDsrOrPbo`)** |
| **Candidate A (Genuine Edge)** | `2.65` (`0.166934`) | `-0.25`, `4.2` | **`25,000` (C14)** | `0.102785` (`1.6317`) | `1.031517` | `+1.7088` | **`0.9563`** | **PASS (`>= 0.95`, matches C18 `tf.governance.dsr_min`)** |

**Probability of Backtest Overfitting (`PBO <= 0.10`):**
Across the `15` CPCV splits $c \in \{1..15\}$, let $n^*(c)$ be the configuration maximizing In-Sample Sharpe on split $c$, let $\omega_c \in (0, 1)$ be its Out-of-Sample relative percentile rank among all candidate configurations evaluated on split $c$ (clamped away from `{0, 1}` by `(rank - 0.5) / M`), and define logit $\lambda_c = \ln\bigl(\omega_c / (1 - \omega_c)\bigr)$. Notice $\lambda_c < 0 \iff \omega_c < 0.50$ (the IS winner fell below the OOS median):

$$\text{PBO} = \frac{1}{15}\sum_{c=1}^{15} \mathbf{1}[\lambda_c < 0] \le 0.10$$

- **Discrete Threshold Consequence:** With `15` paths, `0/15 = 0.000` and `1/15 = 0.0667 <= 0.10` **PASS**, whereas `2/15 = 0.1333 > 0.10` immediately **FAILS** (`FailReason::FailedDsrOrPbo`, matching C18 `tf.governance.pbo_max = 0.10`).

**Complete Worked 15-Path CPCV & PBO Logit Table (Candidate A — PASS: Median SR `1.42`, `14/15` Positive, `PBO = 1/15 = 0.0667`):**

| Path `c` | Held-Out Test Pair `(G_i, G_j)` | OOS Path Sharpe | IS Winner OOS Rank $\omega_c$ | Exact Logit $\lambda_c = \ln\bigl(\frac{\omega_c}{1-\omega_c}\bigr)$ | Overfit Flag ($\lambda_c < 0$?) |
|---|---|---|---|---|---|
| `01` / `02` / `03` | `(G1,G2)` / `(G1,G3)` / `(G1,G4)` | `+1.45` / `+1.62` / `+1.18` | `0.78` / `0.82` / `0.65` | `+1.2657` / `+1.5163` / `+0.6190` | No / No / No |
| `04` / `05` / `06` | `(G1,G5)` / `(G1,G6)` / `(G2,G3)` | `+1.88` / `+1.35` / `+1.54` | `0.91` / `0.72` / `0.85` | `+2.3136` / `+0.9445` / `+1.7346` | No / No / No |
| **`07`** / `08` / `09` | **`(G2,G4)`** / `(G2,G5)` / `(G2,G6)` | **`-0.18`** / `+1.42` / `+1.71` | **`0.42`** / `0.74` / `0.88` | **`-0.3228`** / `+1.0460` / `+1.9924` | **Yes (`1`)** / No / No |
| `10` / `11` / `12` | `(G3,G4)` / `(G3,G5)` / `(G3,G6)` | `+1.26` / `+1.50` / `+1.39` | `0.69` / `0.80` / `0.76` | `+0.8001` / `+1.3863` / `+1.1527` | No / No / No |
| `13` / `14` / `15` | `(G4,G5)` / `(G4,G6)` / `(G5,G6)` | `+1.05` / `+1.66` / `+1.29` | `0.61` / `0.84` / `0.70` | `+0.4473` / `+1.6582` / `+0.8473` | No / No / No |

### 4.5 Stage 5 (`±10%/±20%` Parameter Plateau & `2×` Cost/Latency Stress) and Stage 6 (Real-Only, Shock & Single-Shot Holdout)
| Stage | Sub-Gate | Exact Mathematical Condition | Worked PASS Example | Worked FAIL Example & `FailReason` |
|---|---|---|---|---|
| **Stage 5a** | **Parameter Plateau** | Perturb each numeric param by `{-20%, -10%, +10%, +20%}` + `20` seeded Latin-hypercube joint draws: `mean_perturbed / base >= 0.70` AND `min_±10pct / base >= 0.70`. | `base = 2.10`, `mean_pert = 1.68` (`80.0%`), `min_±10pct = 1.55` (`73.8%`) -> **PASS** | `base = 3.20` (`RSI=14`), `RSI=15 -> 0.40` (`12.5% < 70%`) -> **`FragileParamCliff`** (`DeadZonePrior` saved in C14) |
| **Stage 5b** | **`2×` Cost & Latency Stress** | Re-run C02/C09 with **Budget 2026 round-trip statutory hurdle (`0.05%` FUT STT / `0.15%` OPT STT effective Apr 1, 2026)**, `2.0×` L5 queue-slippage multiplier, `+80 ms` (`2.0×`) RTT injection, **unified rate-limit & `OTR <= 35:1` (`20:1` target) simulation**, and **zero CAS windows**: `stress_2x_sharpe >= 0.80` AND `net_pnl > 0`. | `stress_2x_sharpe = 1.18 >= 0.80`, `net_pnl = +₹4.2L` -> **PASS** | Gross Sharpe `2.2`, `stress_2x_sharpe = 0.41` -> **`KilledBySlippageFees`** |
| **Stage 6a** | **Real-Only Provenance Split** | Score strictly trades on `Provenance in {LIVE_REAL=1, HIST_REAL=2}` (excluding `BACKFILL_SYNTH=3`, `FULL_SYNTH=4`; on-the-fly deterministic Black-76 synthetic L5 materialization for 2021–2024 cold archive across [C22](../components/C22_autonomous_instrument_screener.md)'s **Top-20 active intraday `MIS` candidates per broker (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX Non-Agri)** using **2021–2026 survivorship-free F&O membership & Aug 30, 2024 SEBI eligibility (`MQSOS ₹75L`, `MWPL ₹1,500Cr`, `ADDV ₹35Cr`)** stays tagged `BACKFILL_SYNTH`/`FULL_SYNTH` and preserves `PRE-C04-05` — `>= 30%` of backtest bars or `>= 60` trading days real ticks — identically): `real_only_sharpe >= 0.80`. **All gauntlet thresholds (`DSR >= 0.95`, `PBO <= 0.10`, `WFE >= 0.50`, `real_only_sharpe >= 0.80`, conviction floor `>= 7_500 bps`) are 100% identical across every single-host `host_probe` target (M2 Air, M4 Pro, M5 Max, or any unknown Linux/macOS cloud VM).** | Blended `1.95`, Real-Only `1.62 >= 0.80` -> **PASS** | Blended `2.10`, Real-Only `0.35 < 0.80` -> **`SyntheticShockFail`** (`SYNTHETIC_BIAS_DETECTED`) |
| **Stage 6b** | **Black-76 Synthetic Shock** | Simulate `100` unseen C01 Black-76 stress paths (including C18 `-5% spot / +40% IV`, `±8%` overnight gap, `+150%` IV spike, `3×` spread widening): `worst_shock_dd <= min(0.15, policy_max_dd)`. | `worst_shock_dd = 11.4% <= 15.0%` -> **PASS** | Unhedged tail blows to `22.8% > 15.0%` -> **`SyntheticShockFail`** (`SHOCK_TAIL_BREACH`) |
| **Stage 6c** | **Single-Shot Holdout & `StrategyCapitalSpec`** | Atomically call `C14::consume_holdout_token` (`max_holdout_touches = 1`) on sealed final `20%` chronological window: `holdout_sharpe >= 0.80` AND `holdout_max_dd <= policy_max_dd`. On pass, compute and attach mandatory **`StrategyCapitalSpec`** (`min_lot_margin_paise`, `min_cash_component_paise`, `recommended_drawdown_buffer_paise >= 2.5 × max_dd_1_lot`, `min_required_broker_capital_paise`, `scaling_step_margin_paise`). | Token `1/1`, `holdout_sharpe = 1.34`, `dd = 8.9% <= 12.0%`, `StrategyCapitalSpec` valid -> **PASS -> `PAPER_SHADOW`** | `holdout_sharpe = 0.52` -> **`NegativeAlpha`**; `dd = 14.5% > 12.0%` -> **`ExcessDrawdown`**; 2nd attempt -> `HoldoutBudgetExhausted` |

### 4.6 Complete `FailReason` Audit Matrix, `StrategyCapitalSpec` Derivation & Provenance-Weighted Fitness Proof
Every winning `StrategyIr` emits a `StrategyCapitalSpec` scoped to its target segment-locked broker (`Dhan = 1` F&O, `Zerodha = 2` EQ, `Fyers = 3` MCX):
- `min_lot_margin_paise`: C03 1-lot SPAN+exposure margin (or cash equity margin) as of `dataset_snapshot_hash`.
- `min_cash_component_paise`: SEBI 50:50 cash-collateral floor for `min_lot_margin_paise`.
- `recommended_drawdown_buffer_paise = ceil(2.5 * max_dd_1_lot_paise)` (strictly `>= 2.5 × max_dd_1_lot`).
- `min_required_broker_capital_paise = min_lot_margin_paise + recommended_drawdown_buffer_paise`.
- `scaling_step_margin_paise`: incremental margin required for each additional lot/tranche step inside C07 single-symbol scaling.
*Worked Example (NIFTY 1-lot Iron Condor on `Dhan = 1`):* `min_lot_margin_paise = 5_500_000` (`₹55,000`), `min_cash_component_paise = 2_750_000` (`₹27,500`), `max_dd_1_lot_paise = 1_200_000` (`₹12,000`), so `recommended_drawdown_buffer_paise = 3_000_000` (`₹30,000`), `min_required_broker_capital_paise = 8_500_000` (`₹85,000`), and `scaling_step_margin_paise = 5_500_000` (`₹55,000`).

Every rejection commits atomically to [C14](../components/C14_permutation_search_registry.md) `registry_trials`, increments `cumulative_unique_trials_n` strictly by `+1`, and feeds contiguous failures (`>= 3` trials) into `DeadZonePrior` hyperboxes (`weight = 1.0`):

| C14 `FailReason` Variant (`u8`) | Originating C04 Stage | Exact Numeric Trigger Condition | C14 Dead-Zone / Anti-Zombie Action |
|---|---|---|---|
| `NegativeAlpha (1)` | Stage 1 or Stage 6c | `raw_expectancy <= 0` OR `holdout_sharpe < 0.80` | Record box in `DeadZonePrior` |
| `KilledBySlippageFees (2)` | Stage 5b | `stress_2x_sharpe < 0.80` OR `net_pnl_2x <= 0` | Penalize high-turnover AST skeleton |
| `FailedCpcv (3)` | Stage 2 or Stage 3 | `cpcv_med_sr < 1.0` OR `pos_paths < 12` OR `WFE < 0.50` | Record box in `DeadZonePrior` |
| `FailedDsrOrPbo (4)` | Stage 4 | `DSR(N) < 0.95` OR `PBO > 0.10` (`>= 2/15` neg logits) | Record box; honest `N` strictly preserved |
| `FragileParamCliff (5)` | Stage 5a | `plateau_retention < 0.70` OR `min_±10pct / base < 0.70` | Hard-exclude unstable parameter cliff |
| `ExcessDrawdown (6)` | Stage 1 or Stage 6c | `max_dd > policy_max_dd` | Enforce C16 risk ceiling pre-filter |
| `LowTradeCount (7)` | Stage 1 | `oos_trade_count < 100` (`discovery.gauntlet.min_oos_trades`) | Reject low-statistical-power fluke |
| `SyntheticShockFail (8)` | Stage 6a or Stage 6b | `real_only_sharpe < 0.80` (`SYNTHETIC_BIAS_DETECTED`) OR `shock_dd > min(15%, policy_max_dd)` | Reject synthetic artifact or tail blowup |
| `RetiredWithReason (9)` | C18 Live Retirement | Live decay/breach stamped by C18 (`cooldown_days = 180`) | Block via `tf:registry:zombie:{hex}` across param tweaks |

**Worked Provenance-Weighted Parsimony Fitness Example (`RFC-C04-01`):**
Consider two competing evolutionary candidates with identical unweighted OOS Sharpe `1.80`:
- **Tree X (Compact, Mostly Real Ticks):** `8` AST nodes; `85%` of trade return mass on `LIVE_REAL/HIST_REAL` (`w = 1.00 / 0.95`) and `15%` on `BACKFILL_SYNTH` (`w = 0.60`) -> weighted `raw_score = 1.80 * (0.85 * 0.975 + 0.15 * 0.60) = 1.6538`; parsimony penalty `0.03 * 8 = 0.2400`; **`fitness(X) = 1.4138`**.
- **Tree Y (Bloated, Synthetic-Heavy):** `22` AST nodes; `40%` on `HIST_REAL` (`w = 0.95`) and `60%` on `FULL_SYNTH` (`w = 0.25`) -> weighted `raw_score = 1.80 * (0.40 * 0.95 + 0.60 * 0.25) = 0.9540`; parsimony penalty `0.03 * 22 = 0.6600`; **`fitness(Y) = 0.2940`**.
Tournament selection (`k = 5`) cleanly selects compact, real-data-grounded **Tree X** over bloated synthetic **Tree Y** long before Stage 6.

---

## 5. Verification Checklist

- [ ] Prefix-truncation CI test verifies `|eval(series[0..=t])[t] - eval(series[0..=t+50])[t]| <= 1e-12` across 100% of features in Families 1–7, including `SwingZigZag`, `RansacTrendline`, `ORB`/`IB`, and `T+1 09:15 IST` FII/DII alignment.
- [ ] `proptest` (`10_000` invalid ASTs) confirms `0` dimensional violations pass `typecheck.rs`, and the 7-pass C14 canonicalizer hashes semantically equivalent ASTs identically.
- [ ] Golden statistical tests verify exact Stage-4 DSR numbers (`0.9574` naive vs `0.7010` honest `N=25,000`, `0.9563` true pass), `1/15` vs `2/15` PBO threshold, Stage-5 plateau/2× Budget 2026 cost + `OTR <= 35:1` (`20:1` target) stress, C14 single-shot holdout token exhaustion, and `StrategyCapitalSpec` invariant (`recommended_drawdown_buffer_paise >= 2.5 × max_dd_1_lot`) across the **Top-20 active intraday `MIS` candidates per broker (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX Non-Agri)** with **2021–2026 survivorship-free F&O membership**.

---

## 6. Traversal

- **Parent Spec:** [C04 — Automated Strategy Discovery & Creation Engine](../components/C04_automated_strategy_discovery.md)
- **Implementation Plans & Beads:** [P3 — C04 Strategy, C07 Position Mgmt, C08 Ledger & UI3](../../implementation_plan/phase3/P3_f4_f5_c04_strategy_and_c07_position.md) (`tf-p3-f4`) | [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Previous Sub-Spec:** [C03 Sub-Spec — SPAN 16-Scenario & Indian Charges Tables](C03_span_16_scenario_and_indian_charges_tables.md)
- **Cross-Cutting Pillars:** [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Home:** [README.md](../../README.md) | **Architecture:** [ARCHITECTURE.md](../../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../../adr/ADR_RFC_INDEX.md)
- **Connected Specs:** [C01 Black-76](../components/C01_broker_gateway_market_data.md) | [C02 OMS](../components/C02_oms_l5_simulator.md) | [C05 Strategy ML](../components/C05_strategy_ml_runtime_management.md) | [C06 Regime](../components/C06_market_regime_engine.md) | [C07 Position Mgmt](../components/C07_position_management.md) | [C08 Decision Ledger](../components/C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](../components/C09_unified_deterministic_kernel.md) | [C10 Market Rules](../components/C10_bitemporal_market_rules_ledger.md) | [C13 Lakehouse](../components/C13_medallion_data_pipeline.md) | [C14 Registry](../components/C14_permutation_search_registry.md) | [C15 Compute](../components/C15_apple_silicon_compute_engine.md) | [C16 Constraints](../components/C16_user_constraints_policy_engine.md) | [C17 AutoFactory](../components/C17_autonomous_alpha_loop.md) | [C18 Gates](../components/C18_lifecycle_broker_approval_gates.md) | [C22 Screener](../components/C22_autonomous_instrument_screener.md)
