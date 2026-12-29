# C07 — Active Position Management Engine

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C07` |
| **Build Phase** | Phase 3 |
| **Primary Crate** | `crates/tf-position` |
| **Helper Modules** | `tf_position::spec`, `tf_position::state`, `tf_position::pyramid`, `tf_position::scale_out`, `tf_position::options_roll`, `tf_position::hedge` |
| **Service Binaries** | `tf-trading-engine` (`services/trading-engine` — live/paper `< 10 µs` inline evaluator inside C09); `tf-research-worker` (`services/research-worker` — identical C09 backtest & C17 ablation evaluator) |
| **Docker / macOS `launchd`** | Native macOS `com.truefill.trading-engine` (P-Core `QOS_CLASS_USER_INTERACTIVE`) & `com.truefill.research-worker` (E-Core `QOS_CLASS_UTILITY`); Linux Docker CI fallback via identical `tf-position` crate |
| **SeaORM Migration ID(s)** | `m0015_tf_c06_regime_and_c07_position_mgmt.rs` ([Database Pillar](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) — exact 3-table C07 DDL: `position_mgmt_specs`, `managed_positions`, `position_adjustment_events`) |
| **Lint Policy** | `[lints] workspace = true` — `#![forbid(unsafe_code)]`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `await_holding_lock = "deny"`, `exit = "deny"`, `dbg_macro = "deny"` (`ARCH-01`, `ARCH-02`, `ARCH-09`) |
| **Profitability Pillar** | Primary: **(A) Alpha Generation** \| Secondary: **(C) Capital Survival & Tail Protection** ([Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Deep Recursive Sub-Spec** | [C05 / C06 / C07 Sub-Spec — ML Tree Compiler, CQL RL, Causal Regime & House-Money Position Math](subspecs/C05_C06_C07_ml_regime_position_math.md) |
| **Related Deep Sub-Specs** | [C02 OMS & Hedge-First Sub-Spec](subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) \| [C03 SPAN & Charges Sub-Spec](subspecs/C03_span_16_scenario_and_indian_charges_tables.md) \| [C09 Kernel WAL Sub-Spec](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) |
| **Scaffold Reuse** | Pure domain reuse of `tf-core` (`i128 -> Paise(i64)`), `tf-black76` (C01), `tf-oms` (C02), `tf-rms` (C03), `tf-rules` (C10), `tf-constraints` (C16); `app-pools` & `app-telemetry` at service shell |
| **Upstream Deps** | [C01 Black-76](C01_broker_gateway_market_data.md), [C03 RMS](C03_indian_rms_span_charges.md), [C04 Strategies](C04_automated_strategy_discovery.md), [C05 ML](C05_strategy_ml_runtime_management.md), [C06 Regime](C06_market_regime_engine.md), [C10 Rules](C10_bitemporal_market_rules_ledger.md), [C16 Constraints](C16_user_constraints_policy_engine.md) |
| **Downstream Users** | [C02 OMS](C02_oms_l5_simulator.md), [C08 Decision Ledger](C08_decision_ledger_post_exit_rl.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C12 Alerts](C12_notification_alerting_engine.md), [C14 Registry](C14_permutation_search_registry.md), [C17 AutoFactory](C17_autonomous_alpha_loop.md), [C22 Instrument Screener](C22_autonomous_instrument_screener.md) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Problem Statement & Plain-English Overview
Finding a good trade entry is only half of systematic trading. In practice, a large share of long-term risk-adjusted return comes from **what happens after the entry fills**: safely pressing big trend winners with decreasing-size pyramiding, harvesting partial profits into resistance while letting a core runner ride, rolling threatened or decaying Indian F&O option legs before gamma explodes, locking winning long options into zero-risk vertical spreads, and hedging excess Delta/Gamma only when risk reduction clearly beats brokerage, STT, and L5 slippage.

**C07 turns active position management into deterministic, backtest-proven, typed playbooks (`PositionMgmtSpec`).** Every playbook executes inside [C09 Kernel](C09_unified_deterministic_kernel.md) identically during multi-year L5 backtests and live sessions, tracks every tranche in exact fixed-point `Price(i64)` (`10_000` scale) and `Paise(i64)` (`₹1.00 = 100`), blocks destructive martingale averaging down by default, and pre-validates every proposed adjustment through [C03 RMS](C03_indian_rms_span_charges.md) and [C16 User Constraints](C16_user_constraints_policy_engine.md) before [C02 OMS](C02_oms_l5_simulator.md) sends an order.

### 1.2 Target User Stories & Personas
- **Trend / Momentum Trader:** Wants to scale into winners (`1.0x -> 0.5x -> 0.25x`) strictly after prior tranches lock breakeven plus round-trip exit costs ([House-Money Pyramiding](../GLOSSARY.md)), and book partial gains at `1.5R` and `3.0R` while letting a `34%` core runner trail on C05's adaptive stop.
- **Indian F&O Options Trader:** Wants automated untested-side rolls, tested-side defensive rolls, `T-1 14:00 IST` expiry calendar rolls, free-trade vertical/butterfly conversions, and cost-aware Delta/Gamma rebalancing—all respecting C10 lot sizes, freeze quantities, F&O bans, and C02 hedge-first sequencing.
- **Risk-Conscious Operator:** Wants averaging down on losing positions hard-blocked by default (`allow_averaging_down = false`) and every adjustment logged separately in [C08](C08_decision_ledger_post_exit_rl.md) so TrueFill proves whether each C07 playbook actually adds net alpha.

### 1.3 Success Outcomes & Measurable Business Goals
1. **Strict Worst-Case Risk Bound:** `0` violations of the House-Money invariant (worst-case combined stop-out loss never exceeds initial `-1.0R`, net of L5 slippage and Indian statutory fees).
2. **Zero Unintended Martingale:** `100%` of losing-position add requests blocked unless dual opt-in + hard bounded grid caps are explicitly verified.
3. **Sub-10 µs Adjustment Evaluation:** `< 10 µs` p99 per tick/bar inside C09 P-core loop with zero heap allocations on hot path.
4. **Clean Attribution & Ablation:** Every `PositionMgmtSpec` is canonical-hashed into [C14](C14_permutation_search_registry.md), enabling exact `Base Strategy` vs `Base + C07 Playbook` net-of-cost ablation.

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Per [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), solo traders routinely lose compounding edge in two opposite directions: exiting winning trends far too early out of fear while letting short F&O options drift unrolled into expiry-day gamma or `0.125%` ITM exercise STT traps (`₹25k–₹1.5L` single-expiry loss). C07 systematizes post-entry trade management for durable net-of-cost compounding with zero intraday babysitting:
1. **Asymmetric Convexity Under Strict `<= 1.0R` Risk Cap:** Exact `i128 -> Paise(i64)` House-Money pyramiding (`1.0× -> 0.5× -> 0.25×`) scales into trending winners *only* after prior tranches lock `>= ₹0.00` net of exit slippage and Indian statutory fees, while hard default `allow_averaging_down = false` structurally eliminates martingale account blowups (`< 0.1%` Risk-of-Ruin mission bound).
2. **Automated Indian F&O Trap Avoidance & Cost-Aware Hedging:** Automated `T-4 14:00 IST` (physically-settled stock F&O) and `T-1 14:00 IST` (index F&O) hedge-first expiry rolls prevent physical-delivery margin penalties and ITM exercise STT shocks automatically. Meanwhile, the `2.5×` cost-benefit Delta/Gamma hedge hurdle and `max_rolls_per_cycle = 3` cap prevent fee/STT micro-churn, holding total slippage + fee drag `<= 25%` of gross alpha.
3. **Evidence-Only Playbook Retention:** Every C07 action emits discrete `trade_actions` attribution (`position_mgmt_paise`) into [C08](C08_decision_ledger_post_exit_rl.md) with `0 paise` waterfall error and pins its canonical `spec_hash` into C14/C18, ensuring only playbooks that measurably beat base C04 net of Indian charges survive C17 Stage-5 ablation.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C07-*`)

#### `FR-C07-01` — Four Exact Safe Pyramiding Schemes
All contracts are addressed via canonical `InstrumentId` (`{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}`) interned to `InstrumentKey(u64)`, evaluated on `#[repr(C, align(128))] TickL5` depth with `Provenance` (`LIVE_REAL=1, HIST_REAL=2, BACKFILL_SYNTH=3, FULL_SYNTH=4`), and strictly aligned to C10 `lot_size` (`as_of(ts_ns)`): `qty_k = floor((base_qty * w_k) / lot_size) * lot_size` (skipped if `qty_k < lot_size`). Let `s in {+1 (Long), -1 (Short)}`, point value per unit `V_paise`, and `initial_1R_paise` be the risk of Tranche 1 at initial stop:

1. **Upright (Decreasing-Weight) Pyramiding:**
   - Schedule `W = [1.0, 0.5, 0.25]` (`max_tranches = 3`, `[1..5]`; strict invariant `w_{k+1} < w_k` so average entry `P_avg = sum(qty_j * entry_j) / sum(qty_j)` stays well behind current price).
2. **House-Money Breakeven-Lock Pyramiding (Hard Mathematical Inequality):**
   - Tranche `k + 1` is **strictly unlocked iff BOTH exact integer-paise inequalities hold** when moving combined stop-loss to `sl_new` (evaluated with worst-case exit slippage buffer `sl_slip_bps = 10 bps` and C03/C10 statutory charges `est_exit_costs_paise`):
     - *Prior Breakeven Lock:*
       `locked_prior_paise = sum_{j=1..k} (qty_j * s * (sl_new - entry_j) * V_paise / 10_000) - est_prior_exit_costs_paise >= 0`
     - *Combined Risk Cap (`<= 1.0R`):*
       `locked_prior_paise + (qty_{k+1} * s * (sl_new - P_fill_{k+1}) * V_paise / 10_000) - est_new_exit_costs_paise >= -initial_1R_paise`
   - Moving the stop to `sl_new` executes **atomically prior to or alongside** sending Tranche `k + 1` so worst-case stop-out loss never exceeds `-1.0R`.
3. **ATR-Spaced Pyramiding:**
   - Requires price progression from the immediately preceding tranche fill `entry_k`:
     `s * (P_now - entry_k) >= spacing_atr * ATR_14` where `spacing_atr = 0.75` (`[0.50..2.00]`), plus cooldown `elapsed_since_last_add_sec >= min_add_interval_sec` (`300 s`, `[30..3_600]`).
4. **Structure / ML-Confirmed Pyramiding:**
   - Requires ALL four gates simultaneously: (a) C04 causal `BOS` or confirmed trendline retest in direction `s`, (b) C05 live continuation probability `P_cont >= ml_pyramid_min_prob` (`0.58`, `[0.50..0.85]`), (c) visible C01 L5 depth `visible_l5_qty >= 2 * qty_{k+1}`, and (d) live `spread_bps <= max_add_spread_bps` (`15 bps`, `[3..50]`).

#### `FR-C07-02` — Hard Anti-Martingale Guard (Averaging Down Blocked by Default)
- **Hard Default:** `allow_averaging_down: bool = false`. Any add proposal when unrealized PnL `< 0` (`s * (P_now - P_avg) < 0`) is unconditionally rejected with `AdjustReject::AveragingDownBlocked` and logged to C08.
- **Bounded Mean-Reversion Grid Opt-In (Dual Consent Required):** Allowed **only** when BOTH `PositionMgmtSpec.allow_averaging_down == true` AND C16 `PolicySet.allow_bounded_grid == true`, subject to four non-negotiable caps:
  1. `grid_max_levels <= 3` (`[2..3]`, total entries including initial).
  2. Non-martingale weights: `w_{k+1} <= w_k` (strictly forbids `2×` doubling).
  3. Hard combined stop-loss pre-placed at `worst_case_grid_loss_paise <= 1.5 * initial_1R_paise`.
  4. Full worst-case SPAN margin for *all* grid levels reserved upfront in C03 at Tranche 1 entry.

#### `FR-C07-03` — Staged Scale-Out Ladder & Core Runner
- **Default 3-Stage Scale-Out Schedule** (applied to `initial_qty`, lot-rounded down, minimum `1` lot per fill):
  1. **Stage 1 (`33%` / `3_300 bps`):** Book when `R_multiple >= scale1_r` (`1.5R`, `[0.75..3.0]`) OR price tags C04 `PDH/PDL/CPR` with hostile L5 exhaustion (`s * obi_l5 <= -0.35`). Simultaneously ratchets combined SL to breakeven + round-trip costs.
  2. **Stage 2 (`33%` / `3_300 bps`):** Book when `R_multiple >= scale2_r` (`3.0R`, `[1.5..6.0]`).
  3. **Stage 3 (`34%` / `3_400 bps` Core Runner):** Zero fixed target; rides within the contiguous intraday session until C05 adaptive trailing SL (`sl_final_t`), C06 regime shift (`DrainOnly`/`HaltedHedge`), CAS lockout guard, or **mandatory hard flat (`15:05–15:10 IST` EQ/F&O, `15:00–15:05 IST` expiry days, `22:55–23:00 IST` MCX Non-Agri)** — **100% pure intraday `MIS` ONLY** (zero overnight/swing/BTST carry).
- **Single-Lot Collapse Rule:** When total open quantity equals `1` lot (cannot split partially), Stages 1–2 skip partial orders, ratchet the stop to breakeven at `1.5R`, and exit `100%` cleanly on the Core Runner trailing stop (never emits invalid zero-lot or fractional-lot orders).

#### `FR-C07-04` — Indian F&O Option Rolling Algorithms
All multi-leg rolls execute strictly through [C02 OMS](C02_oms_l5_simulator.md) hedge-first basket sequencing so short exposure never spikes mid-roll, using live C01 Black-76 Greeks and C10 lot/freeze/ban tables:
1. **Untested-Side Roll (Theta Harvest on Strangles / Iron Condors):**
   - *Trigger:* Short leg absolute Black-76 Delta `|delta_short| <= untested_roll_delta` (default `0.10`, `[0.04..0.18]`) AND remaining mark premium `<= 25%` of initial credit AND expected net credit gain `(credit_new - debit_close) > 2.5 * est_roll_cost_paise`.
   - *Action:* Buy-to-close far-OTM short leg and sell closer strike targeting `|delta_target| = 0.20` (`[0.15..0.30]`), strictly clamped so the rolled strike **never crosses past the opposite short strike** (maximum tightening = Iron Fly, preventing inversion).
2. **Tested-Side Roll (Defensive Escape):**
   - *Trigger:* Short leg `|delta_short| >= tested_roll_delta` (default `0.45`, `[0.35..0.60]`) OR underlying spot breaches short strike (`s_opt * (Spot - K_short) >= 0`).
   - *Action:* Attempt hedge-first roll to next weekly/monthly expiry at equal or safer strike for `net_credit >= -max_roll_debit_bps` (`50 bps` of initial credit, `[0..200]`); if IV/skew prevents a credit or bounded-debit roll, escalate cleanly to `CLOSE_LEG` (never blindly pay massive debits).
3. **Expiry-Day Intraday Management & Calendar Roll Guard (100% Pure Intraday `MIS`):**
   - Automated strategies operate strictly intraday `MIS` (`0` overnight/carry positions; **never hold across expiry**). On expiry days, C03 enforces **`+2%` short-option ELM** and **zero calendar-spread margin benefit**, and C07 executes mandatory hard flat in **`15:00–15:05 IST`** (`15:05–15:10 IST` non-expiry EQ/F&O, `22:55–23:00 IST` MCX Non-Agri). If any legacy/manual external roll simulation or physically-settled stock F&O contract reaches **`T - 1 14:00 IST`** (index) or **`T - 4 14:00 IST`** (stock F&O, Day 1 of [C03's NSE physical-delivery margin ramp](C03_indian_rms_span_charges.md): `T-4: 10%`, `T-3: 25%`, `T-2: 45%`, `T-1: 70%` with C03 hard auto-square-off at `14:30 IST`, `T-0: 100%`), C07 rolls/closes strictly via C02 `HedgeFirstBasket` (`oms_baskets.kind = 'HEDGE_FIRST'`, Tier-1 protective legs before Tier-2 short legs): `buy-to-close near short (OrderIntent::RiskReducing) -> buy far protective wing (OrderIntent::RiskReducing) -> sell far short (OrderIntent::Opening) -> sell-to-close near protective wing (OrderIntent::RiskReducing)`.
4. **Anti-Churn Roll Cap:** Maximum `max_rolls_per_cycle = 3` (`[1..6]`) per position lifecycle with cooldown `roll_cooldown_sec = 1_800` (`30 min`, `[300..14_400]`). Reaching `max_rolls_per_cycle` forces clean `CLOSE_OR_CONVERT` instead of endless rolling.

#### `FR-C07-05` — Free-Trade Vertical Spread & Butterfly Conversion Inequality
When holding a winning long option at strike `K_1` (initial entry debit `initial_debit_paise`, quantity `Q`), C07 continuously evaluates selling an OTM same-expiry option at strike `K_2` (Vertical Spread) or executing a `K_1 / 2*K_2 / K_3` Butterfly when the exact **Free-Trade Conversion Inequality** is met using executable L5 bid prices:
`credit_collected_paise >= initial_debit_paise + roundtrip_costs_paise`
where `roundtrip_costs_paise = entry_fees_paise + conversion_fees_paise + est_expiry_exit_fees_paise + l5_slippage_buffer_paise`.
Once filled, worst-case PnL at expiry is mathematically `>= ₹0.00` (literally risk-free!) while preserving `(abs(K_2 - K_1) * Q * V_paise / 10_000)` maximum upside.

#### `FR-C07-06` — Cost-Aware Dynamic Delta & Gamma Rebalancing
Monitors live net Greeks (`net_delta` in underlying shares, `net_gamma_notional` in paise per 1% spot move) from C01 `tf-black76`:
- **Cost-Scaled Delta Deadband (`RFC-C07-01`):**
  `band_delta = max(min_delta_band, k_cost * (spread_bps + fee_bps) / max(iv_daily_bps, 1.0))`
  where `min_delta_band = 0.15` lot-delta (`[0.05..0.35]`) and `k_cost = 0.02` (`[0.005..0.10]`).
- **Dual Trigger Condition (Rebalance fires iff BOTH hold):**
  1. *Risk Breach:* `|net_delta| > band_delta` OR `|net_gamma_notional| > max_gamma_notional_paise`
  2. *Cost-Benefit Hurdle:* `expected_risk_reduction_paise > cost_benefit_mult * est_hedge_cost_paise`
     where `cost_benefit_mult = 2.5` (`[1.5..5.0]`), `expected_risk_reduction_paise = 0.5 * sigma_horizon * |delta_hedged| * Spot_paise`, and `sigma_horizon = iv_ann * sqrt(T_reb_min / (252 * 375))` (`T_reb_min = 30 min`).

#### `FR-C07-07` — Top-20 Per-Broker Intraday `MIS` Scaling, Pre-Market Risk Plan, Regime-Adaptive Playbook Toggle & `OrderIntent` Tagging
- **Top-20 Active Intraday `MIS` Per Broker (`<= 52` Active Symbols Total, Zero CAS):** Across the `3` segment-locked brokers (`Zerodha = 2` up to `20` EQ `MIS`, `Dhan = 1` up to `20` F&O `MIS` [`4` Index Chains + `16` Stock F&O], `Fyers = 3` up to `12` MCX Non-Agri `MIS` — zero AngelOne/Upstox; replacing prior `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`), C07 manages concurrent intraday `MIS` positions strictly **inside contiguous non-CAS trading windows**. Capital allocates in **strictly decreasing `conviction_bps` order** from `C16` Top-20 ranking (`>= 7_500 bps` floor), bounded by each broker's **`08:45 IST` pre-market `allocatable_margin`** and **`daily_max_loss`**. Signals below rank cutoff or budget exhaustion emit `BlockReason::ConvictionRankCutoff`, `BlockReason::PreMarketBudgetExhausted`, or `BlockReason::CasLockoutActive` to C08.
- **Dynamic Scaling via Live Broker Capital + Conviction + House-Money (`<= 1.0R`):** On eligible Top-20 intraday `MIS` symbols, C07 sizes initial and pyramid/scale-in tranches dynamically using:
  - Live broker-fetched **`LiveBrokerAccountState.free_margin_paise`** bounded by the `08:45 IST` pre-market **`allocatable_margin`** and **`daily_max_loss`** (plus expiry `+2%` ELM / zero calendar-spread benefit; stale snapshots emit `BlockReason::StaleBrokerCapital` and insufficient headroom emits `INSUFFICIENT_LIVE_CAPITAL`).
  - Live **C05 ML conviction** (`conviction_bps`, `take_trade_prob`, `size_multiplier` in `[0.0, 1.0]`) multiplied by **C06 regime conviction** (`regime_compat_bps`, `structure_align_bps`, `DeploymentDirective::Active` / `Scaled(w)`).
  - Exact integer-paise **House-Money Pyramiding (`<= 1.0R`)** strictly inside contiguous intraday windows before mandatory hard flat (`15:05–15:10 IST` EQ/F&O, `15:00–15:05 IST` expiry, `22:55–23:00 IST` MCX Non-Agri) so adding lots never raises combined worst-case stop-out loss above initial `-1.0R`.
- **Consumes `ManagedPosition` + C06 `RegimeVector` + C06 `DeploymentDirective` + C05 `MlDecision`:**
  - Trending regimes (`LowVolTrend`, `HighVolTrend`, `NegGexAmp`) with `DeploymentDirective::Active | Scaled(w)` enable Pyramiding and Core Runners.
  - Choppy / Positive-GEX regimes (`CalmMeanRevert`, `PosGexPin`) shift to faster Scale-Out ladders and Option Rolling.
  - **`DeploymentDirective::DrainOnly` or `HaltedHedge` immediately freezes all new pyramid adds (`OrderIntent::ScaleIn` blocked)** while permitting scale-outs, trailing stops, and risk-reducing hedges/rolls (`OrderIntent::RiskReducing` / `EmergencyFlatten`).
- **Canonical `OrderIntent` Tagging into C16/C03/C18/C02:** Every emitted `AdjustmentCommand` is wrapped with canonical [`OrderIntent::{Opening, ScaleIn, RiskReducing, EmergencyFlatten}`](C16_user_constraints_policy_engine.md) so C16 exempts `RiskReducing`/`EmergencyFlatten` from entry throttles/cool-offs/time windows (`ADR-C16-01`), C03 permits `RiskReducing` exits during F&O MWPL ban (`FR-C03-06`), and C18 permits `RiskReducing` wind-downs during `DRAIN_ONLY` (`FR-C18-08`). Every proposed adjustment passes [C16 User Constraints](C16_user_constraints_policy_engine.md) and [C03 RMS](C03_indian_rms_span_charges.md) (SPAN margin, 50:50 cash collateral, freeze qty, F&O ban list, worst-case stop-out loss) before [C02 OMS](C02_oms_l5_simulator.md) execution.

### 2.2 Configurable Parameters Specification
| Config Key | Type | Default | Unit | Valid `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `c07.pyramid.weights` | `Vec<f32>` | `[1.0, 0.5, 0.25]` | mult | len `[1..5]`, `w_{k+1} < w_k` | Startup error if non-decreasing or empty |
| `c07.broker.max_active_underlyings_per_broker` | `u8` | `20` | symbols | `[1..20]` (`<= 52` total) | Top-20 per broker (`20` Zerodha EQ, `20` Dhan F&O [`4` Index + `16` Stock], `12` Fyers MCX Non-Agri); blocks overflow with `BlockReason::ConvictionRankCutoff` / `PreMarketBudgetExhausted` |
| `c07.pyramid.spacing_atr` | `f64` | `0.75` | ATR | `[0.50..2.00]` | Rejects add if `s*(P_now - entry_k) < spacing_atr * ATR_14` |
| `c07.pyramid.min_add_interval_sec` | `u32` | `300` | sec | `[30..3_600]` | Enforces minimum cooldown between consecutive adds |
| `c07.pyramid.ml_min_prob` | `f32` | `0.58` | prob | `[0.50..0.85]` | Rejects Structure/ML add if C05 `P_cont < 0.58` |
| `c07.pyramid.max_add_spread_bps` | `u16` | `15` | bps | `[3..50]` | Rejects illiquid option/stock add when L5 spread `> 15 bps` |
| `c07.anti_martingale.allow_avg_down` | `bool` | `false` | flag | `{false, true}` | Hard-blocks losing adds unless `true` AND C16 `allow_bounded_grid` |
| `c07.scale_out.stage1_r` | `f64` | `1.5` | R-mult | `[0.75..3.0]` | Books `33%` (`3_300 bps`) & locks breakeven SL |
| `c07.scale_out.stage2_r` | `f64` | `3.0` | R-mult | `[1.5..6.0]` | Must satisfy `stage2_r > stage1_r`; books next `33%` |
| `c07.roll.untested_delta` | `f32` | `0.10` | delta | `[0.04..0.18]` | Rolls untested short leg closer to `0.20` delta (no inversion) |
| `c07.roll.tested_delta` | `f32` | `0.45` | delta | `[0.35..0.60]` | Triggers defensive out-in-time / away-in-strike roll |
| `c07.roll.expiry_cutoff_ist` | `String` | `"14:00"` | HH:MM | `["10:00".."15:00"]` | Fires on `T-1` (index) or `T-4` (physical stock F&O) |
| `c07.roll.max_rolls_per_cycle` | `u8` | `3` | rolls | `[1..6]` | Reaching cap escalates next trigger to `CLOSE_OR_CONVERT` |
| `c07.roll.cooldown_sec` | `u32` | `1_800` | sec | `[300..14_400]` | Suppresses repeated rolls on oscillating spot |
| `c07.hedge.min_delta_band` | `f32` | `0.15` | delta | `[0.05..0.35]` | Floor of cost-scaled Delta rebalance deadband |
| `c07.hedge.cost_benefit_mult` | `f64` | `2.5` | ratio | `[1.5..5.0]` | Blocks hedge unless `expected_risk_reduction > 2.5 * est_cost` |

### 2.3 Non-Functional Requirements (`NFR-C07-*`)
| Metric | Exact Target | Measurement Method |
|---|---|---|
| Adjustment evaluation latency | `< 10 µs` p99 per tick/bar | Criterion benchmark inside `tf-position` |
| Worst-case risk invariant (House-Money) | Net stop-out PnL `>= -1.0R` (`0` violations) | Property-based test across 50,000 simulated paths |
| Accounting precision | Exact integer `Price(i64)` & `Paise(i64)` (`0` drift) | Reconciliation vs C08 & C21 FIFO lots |
| Backtest-to-Live parity | `100%` identical `AdjustmentCommand` sequence | C09 deterministic replay suite |

---

## 3. Out of Scope

| Responsibility | Owning Component | Boundary Contract |
|---|---|---|
| Initial entry signal generation | [C04 Strategy Discovery](C04_automated_strategy_discovery.md) | C07 manages positions only after Tranche 1 opens |
| Predicting continuation probability or trailing SL distance | [C05 Strategy ML](C05_strategy_ml_runtime_management.md) | C07 consumes C05 scores & adaptive trail prices |
| Portfolio-level regime probabilities & capital budgets | [C06 Regime Engine](C06_market_regime_engine.md) | C07 obeys C06 `DeploymentDirective` (`DRAIN_ONLY`, `HALTED_HEDGE`) |
| Computing SPAN margin, ban list, or statutory charges | [C03 RMS](C03_indian_rms_span_charges.md) | C07 submits proposed delta to C03 before execution |
| Freeze-qty splitting, STP, and hedge-first order dispatch | [C02 OMS](C02_oms_l5_simulator.md) | C07 emits structured `AdjustmentCommand`; C02 sequences fills |
| Persisting trade attribution & post-exit counterfactuals | [C08 Decision Ledger](C08_decision_ledger_post_exit_rl.md) | C07 emits discrete ledger events per adjustment action |

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Precondition | Exact Startup / Runtime Verification | Exact Deterministic Fallback if Violated |
|---|---|---|---|
| `PRE-C07-01` | C02 supports hedge-first basket sequencing for rolls | Assert `oms_capabilities.hedge_first_baskets == true` at engine boot | Disable automated short-option rolls; permit closing exits only + C12 P1 alert |
| `PRE-C07-02` | Live Black-76 Greeks fresh for all open option legs | Check `now_ns - leg.greeks_ts_ns <= 5_000_000_000` (5 s) before roll/hedge | Skip non-urgent untested roll & Delta rebalance; keep hard price SL active |
| `PRE-C07-03` | C10 lot sizes, freeze quantities, and ban list loaded `as_of(ts)` | Query `C10::contract_spec(instrument_key, ts)` prior to sizing every adjustment | Reject add/roll with `AdjustReject::MissingContractSpec` + C12 P1 alert |
| `PRE-C07-04` | Visible L5 book depth valid before pyramiding or rolling | Check `ask_1 > bid_1 > 0` AND `visible_l5_qty >= 2 * order_qty` | Defer pyramid add (`AdjustReject::InsufficientL5Depth`); allow emergency risk-reducing exit |
| `PRE-C07-05` | `initial_1R_paise > 0` recorded on Tranche 1 fill | Assert `pos.initial_1r_paise > 0` when initializing `ManagedPosition` | Disable `HouseMoney` pyramiding and R-multiple scale-outs; rely strictly on base C04/C05 SL |
| `PRE-C07-06` | Combined stop-loss modification acknowledged before add fills | Require `stop_lock_confirmed == true` before releasing House-Money Tranche `k+1` | Abort Tranche `k+1` proposal cleanly if stop-update fails C02/C03 check |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All v1 functional requirements (`FR-C07-01` through `FR-C07-07`), all 4 pyramiding schemes with exact integer-paise House-Money inequalities, anti-martingale guards, 3-stage scale-out + core runner rules, Indian F&O option rolling algorithms (untested, tested, expiry, roll cap), Free-Trade vertical/butterfly conversion inequality, cost-aware dynamic Delta/Gamma rebalancing, **5-regime C05 contextual-bandit/RL playbook hooks** (`ADR-C05-04`), and **atomic partial-fill resize sync with C02 `Disaster SL-L` (`oms_disaster_sl_links`, `RACE-22`)** are **100% specified in v1 with zero omissions**.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Unbounded Martingale / Loss-Recovery Grids:** Permanently excluded from TrueFill by design (`ADR-C07-01`).
- **Pair-Ratio Rebalancing Enum Hook (Included in v1 Schema):** `AdjustmentCommand::RebalancePairRatio` is wired cleanly inside `tf-position` enum with zero schema break for cointegration playbooks.
- **Regime-Conditioned Bandit/RL & `Disaster SL-L` Resize Sync (`RACE-22`, Included in v1):** Consumes C05 `LinUCB`/IQL playbook hints conditioned on C06's **5-regime anti-forgetting vector** (`TREND`, `CALM_MEAN_REVERT`, `HIGH_VOL_CHOP`, `CRASH_PANIC`, `EVENT_EXPIRY`) strictly under `apply_safety_clamp` (never widening stops or averaging down), and on every partial fill (`AddTranche` / `ScaleOut` / `RollLegBasket`) synchronously emits a `ResizeDisasterSl` instruction to [C02 OMS](C02_oms_l5_simulator.md) so broker-resident **`Disaster SL-L`** links in `oms_disaster_sl_links` (`m0023`) always match exact live open quantity (`0` over-sized ghost stops, `RACE-22`).

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates & Modules
- `crates/tf-position/src/spec.rs` — `PositionMgmtSpec`, `PyramidScheme`, `ScaleOutSpec`, `OptionRollSpec`, `DeltaHedgeSpec`, canonical BLAKE3-256 (`blake3 1.8.9`) hash for C14/C18.
- `crates/tf-position/src/state.rs` — `ManagedPosition`, `Tranche` (exact `Price(i64)` & `Paise(i64)`), `LegGreeks`, `RollHistory`.
- `crates/tf-position/src/pyramid.rs` — Upright, House-Money breakeven-lock inequality solver, ATR-spaced, Structure/ML-confirmed, and Anti-Martingale guard.
- `crates/tf-position/src/scale_out.rs` — 3-stage R-multiple / structure exhaustion scale-out ladder + single-lot collapse logic.
- `crates/tf-position/src/options_roll.rs` — Untested/tested/expiry F&O rolling, Free-Trade spread/butterfly conversion check, anti-churn roll cap.
- `crates/tf-position/src/hedge.rs` — Cost-scaled Delta deadband & `2.5×` cost-benefit dynamic Delta/Gamma rebalancer.

### 6.2 Exact Rust Structs, Enums & Traits
```rust
use tf_constraints::OrderIntent; // Canonical: Opening | ScaleIn | RiskReducing | EmergencyFlatten
use tf_core::{InstrumentKey, Paise, Price, Side, TickL5};
use tf_ml::MlDecision;
use tf_regime::{DeploymentDirective, RegimeVector};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PyramidScheme {
    None,
    Upright { weights: Vec<f32>, spacing_atr: f64 },
    HouseMoney { weights: Vec<f32>, spacing_atr: f64, sl_slip_bps: u16 },
    StructureMlConfirmed { weights: Vec<f32>, min_ml_prob: f32, max_spread_bps: u16 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PositionMgmtSpec {
    pub spec_hash: [u8; 32],
    pub pyramid: PyramidScheme,
    pub allow_averaging_down: bool, // hard default: false
    pub scale_out_stages: Vec<ScaleOutStage>, // default: [(1.5, 3300), (3.0, 3300)]
    pub roll_spec: Option<OptionRollSpec>,
    pub enable_free_trade_conversion: bool,
    pub delta_hedge_spec: Option<DeltaHedgeSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tranche {
    pub tranche_idx: u8,
    pub instrument: InstrumentKey,
    pub side: Side,
    pub qty: i64,
    pub entry_price: Price,        // i64 * 10_000
    pub entry_fees_paise: Paise,   // i64 paise
    pub opened_ts_ns: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagedPosition {
    pub position_id: uuid::Uuid,
    pub strategy_id: uuid::Uuid,
    pub tranches: Vec<Tranche>,
    pub initial_1r_paise: Paise,
    pub combined_stop: Price,
    pub locked_risk_paise: Paise,
    pub realized_partial_pnl_paise: Paise,
    pub scale_stages_completed: u8,
    pub roll_count: u8,
    pub last_roll_ts_ns: i64,
    pub net_delta: f64,
    pub net_gamma_notional_paise: Paise,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollLegSpec {
    pub instrument: InstrumentKey,
    pub side: Side,
    pub qty: i64,
    pub intent: OrderIntent, // Close/protective wing = RiskReducing; new short leg = Opening
    pub basket_tier: u8,     // Tier 1 = protective/close legs, Tier 2 = new short leg (C02 HedgeFirstBasket)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AdjustmentCommand {
    NoOp,
    AddTranche { instrument: InstrumentKey, side: Side, qty: i64, new_combined_stop: Price },
    ScaleOut { instrument: InstrumentKey, close_qty: i64, new_combined_stop: Option<Price>, stage: u8 },
    MoveCombinedStop { new_stop: Price },
    RollLegBasket { legs: Vec<RollLegSpec>, roll_kind: RollKind },
    ConvertFreeTradeSpread { short_leg: InstrumentKey, qty: i64, min_credit_price: Price },
    DeltaGammaHedge { hedge_instrument: InstrumentKey, side: Side, qty: i64 },
    EmergencyClose { instrument: InstrumentKey, close_qty: i64, reason: String },
}

/// Every non-NoOp C07 command carries canonical OrderIntent into C16 -> C03 -> C18 -> C02.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaggedAdjustment {
    pub command: AdjustmentCommand,
    pub intent: OrderIntent, // Opening | ScaleIn | RiskReducing | EmergencyFlatten
}

impl AdjustmentCommand {
    pub const fn canonical_intent(&self) -> OrderIntent {
        match self {
            Self::NoOp | Self::ScaleOut { .. } | Self::MoveCombinedStop { .. }
            | Self::ConvertFreeTradeSpread { .. } | Self::DeltaGammaHedge { .. } => OrderIntent::RiskReducing,
            Self::AddTranche { .. } => OrderIntent::ScaleIn,
            Self::RollLegBasket { .. } => OrderIntent::Opening, // Per-leg RollLegSpec.intent governs Tier-1 RiskReducing vs Tier-2 Opening
            Self::EmergencyClose { .. } => OrderIntent::EmergencyFlatten,
        }
    }
}
```

### 6.3 Exact PostgreSQL 17 DDL + Valkey / NATS / Parquet Contracts
```sql
CREATE TABLE position_mgmt_specs (
    spec_hash             BYTEA PRIMARY KEY CHECK (octet_length(spec_hash) = 32),
    name                  TEXT NOT NULL,
    allow_averaging_down  BOOLEAN NOT NULL DEFAULT FALSE,
    spec_json             JSONB NOT NULL,
    created_at            TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE managed_positions (
    position_id                UUID PRIMARY KEY,
    strategy_id                UUID NOT NULL,
    spec_hash                  BYTEA NOT NULL REFERENCES position_mgmt_specs(spec_hash),
    state                      TEXT NOT NULL CHECK (state IN ('OPEN', 'SCALING_OUT', 'CONVERTED_FREE', 'CLOSED')),
    initial_1r_paise           BIGINT NOT NULL CHECK (initial_1r_paise > 0),
    combined_stop_1e4          BIGINT NOT NULL,
    locked_risk_paise          BIGINT NOT NULL,
    realized_partial_pnl_paise BIGINT NOT NULL DEFAULT 0,
    tranche_count              SMALLINT NOT NULL DEFAULT 1,
    roll_count                 SMALLINT NOT NULL DEFAULT 0,
    opened_at                  TIMESTAMPTZ NOT NULL,
    closed_at                  TIMESTAMPTZ
);

CREATE TABLE position_adjustment_events (
    event_id              UUID PRIMARY KEY,
    position_id           UUID NOT NULL REFERENCES managed_positions(position_id),
    ts_ns                 BIGINT NOT NULL,
    action_type           TEXT NOT NULL CHECK (action_type IN (
        'ADD_TRANCHE', 'SCALE_OUT', 'MOVE_STOP', 'ROLL_UNTESTED',
        'ROLL_TESTED', 'ROLL_EXPIRY', 'CONVERT_FREE_SPREAD', 'DELTA_HEDGE', 'REJECTED'
    )),
    order_intent          TEXT NOT NULL CHECK (order_intent IN ('OPENING', 'SCALE_IN', 'RISK_REDUCING', 'EMERGENCY_FLATTEN')),
    outcome               TEXT NOT NULL CHECK (outcome IN ('EXECUTED', 'BLOCKED_C03', 'BLOCKED_C16', 'BLOCKED_GUARD')),
    reject_reason         TEXT,
    est_cost_paise        BIGINT NOT NULL,
    delta_pnl_paise       BIGINT NOT NULL DEFAULT 0,
    payload_json          JSONB NOT NULL
);
CREATE INDEX idx_pos_adj_position_ts ON position_adjustment_events (position_id, ts_ns);
```

#### Exact C07 -> C08 `tf.ledger.events` / `trade_actions` Event Mapping
Every discrete C07 event published onto `tf.ledger.events` maps deterministically into [C08 `trade_actions`](C08_decision_ledger_post_exit_rl.md) (and `decision_ledger` skipped/blocked telemetry) so `position_mgmt_paise` reconciles with `0 paise` drift:
| C07 `position_adjustment_events.action_type` | Canonical `OrderIntent` | Target C08 `trade_actions.action_kind` / Record | Required `payload_json` Tag |
|---|---|---|---|
| `ADD_TRANCHE` | `ScaleIn` | `PYRAMID_ADD` | `{"tranche_idx", "locked_risk_paise", "combined_stop_1e4"}` |
| `SCALE_OUT` | `RiskReducing` | `SCALE_OUT` | `{"stage", "close_bps", "r_multiple"}` |
| `MOVE_STOP` | `RiskReducing` | `SL_UPDATE` | `{"prev_stop_1e4", "new_stop_1e4", "source": "HOUSE_MONEY\|ML_TRAIL"}` |
| `ROLL_UNTESTED` / `ROLL_TESTED` / `ROLL_EXPIRY` | Tier-1 `RiskReducing`, Tier-2 `Opening` | `LEG_ROLL` | `{"roll_kind": "ROLL_UNTESTED\|ROLL_TESTED\|ROLL_EXPIRY", "roll_count", "basket_id"}` |
| `CONVERT_FREE_SPREAD` | `RiskReducing` | `FREE_TRADE_CONVERT` | `{"short_leg", "credit_paise", "roundtrip_costs_paise"}` |
| `DELTA_HEDGE` | `RiskReducing` | `LEG_ROLL` (tagged `c07_action = "DELTA_HEDGE"`) | `{"c07_action": "DELTA_HEDGE", "net_delta_before", "band_delta", "cost_benefit_ratio"}` |
| `REJECTED` | Proposed `OrderIntent` | Skipped/blocked ledger telemetry (`outcome = BLOCKED_*`) | `{"outcome", "reject_reason", "block_reason"}` |

- **Valkey Keys (`tf:c07:*`):** `tf:c07:pos:{position_id}` (Hash: live `tranche_count`, `combined_stop_1e4`, `locked_risk_paise`, `roll_count`, `net_delta` — fast UI read).
- **NATS JetStream Subjects (`tf.*`):** Consumes `tf.ticks.l5.*`, `tf.greeks.*`, `tf.regime.state`, `tf.regime.directives`, `tf.rules.snapshot.updated`; publishes discrete adjustment attribution events onto `tf.ledger.events` (consumed by C08 and UI) and urgent execution/roll failures onto `tf.alerts.emit.p1`.
- **Parquet Layout (C13 Gold):** `gold/c07_adjustments/date={YYYY-MM-DD}/part-*.parquet` (Zstd level 3, enables exact `Base Entry PnL` vs `C07 Management Alpha` analytics).

### 6.4 Exact Internal & OpenAPI 3.1 Interfaces
- **Internal Rust API (`crates/tf-position`):**
  - `PositionManager::evaluate(&self, pos: &ManagedPosition, regime: &RegimeVector, directive: DeploymentDirective, ml: &MlDecision, tick: &TickL5) -> TaggedAdjustment`
  - `verify_house_money_lock(pos: &ManagedPosition, new_tranche: &ProposedTranche, sl_new: Price, est_costs: Paise) -> Result<Paise, GuardError>`
- **REST / OpenAPI 3.1 (`api-gateway` -> `trading-engine`):**
  - `GET /api/v1/positions/{position_id}/tranches` — Tranche breakdown, exact weighted average entry, `combined_stop`, `locked_risk_paise`, and roll history.
  - `GET /api/v1/positions/{position_id}/attribution` — Separated `Base Entry PnL` vs `Pyramid Alpha` vs `Scale-Out Alpha` vs `Roll/Hedge PnL` (in exact paise).

### 6.5 Cross-Cluster Integration & Handshake Matrix
| Direction | Peer Component | Exact Struct / Trait / NATS / Valkey / SQL Handshake | Failure-Propagation & Fallback Behavior |
|---|---|---|---|
| **Upstream Producer** | [C04 Strategy Discovery](C04_automated_strategy_discovery.md) | Consumes `BaseSignal.payoff_template`, `ATR_14`, `BOS`, and `PDH/PDL/CPR` levels inside C09 | Missing `initial_1r_paise > 0` disables House-Money pyramiding & R-scale-outs (`PRE-C07-05`); falls back to base SL |
| **Upstream Producer** | [C06 Market Regime Engine](C06_market_regime_engine.md) | Consumes `RegimeVector` + `DeploymentDirective::{Active, Scaled(f32), DrainOnly, Shadow, HaltedHedge}` (`tf.regime.state`, `tf.regime.directives`) | Trending -> Pyramiding/Runners; Choppy/Pos-GEX -> Scale-Out/Rolling; `DrainOnly`/`HaltedHedge` freezes all `ScaleIn` adds immediately |
| **Upstream Producer** | [C05 Strategy ML](C05_strategy_ml_runtime_management.md) | Consumes clamped `MlDecision` (`take_trade_prob`, `recommended_sl_price`, `lifecycle_action`: `TightenTrail`, `TrailToBreakeven`, `PartialBook`, `AddHedge`, `EarlyExit`) | On C05 `MlTimeout` or `FallbackDegraded`, disables ML-confirmed pyramids and uses deterministic base C04/House-Money stops |
| **Upstream Producer** | [C01 Black-76](C01_broker_gateway_market_data.md) & [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | Consumes `TickL5` (`tf.ticks.l5.*`), live Greeks (`tf.greeks.*`), and `RulesProvider` (`lot_size`, `freeze_qty`, `is_fno_banned`, expiry dates `T-4` stock / `T-1` index, corporate actions) | Stale Greeks (`> 5 s`) skip non-urgent rolls/hedges (`PRE-C07-02`); missing contract spec blocks add/roll + `tf.alerts.emit.p1` |
| **Downstream Consumer** | [C16 User Constraints](C16_user_constraints_policy_engine.md) | Passes `TaggedAdjustment` carrying canonical `OrderIntent::{Opening, ScaleIn, RiskReducing, EmergencyFlatten}` plus Top-20 `MIS` decreasing-conviction check (`<= 52` active symbols), pre-market `allocatable_margin`/`daily_max_loss`, & `StrategyCapitalSpec` headroom into C09 Step 8 | C16 blocks `ScaleIn` during cool-off/loss-cap/CAS lockout and rejects out-of-rank or over-budget adds (`BlockReason::ConvictionRankCutoff`, `PreMarketBudgetExhausted`, `CasLockoutActive`), while strictly exempting `RiskReducing` & `EmergencyFlatten` (`ADR-C16-01`) |
| **Downstream Consumer** | [C03 Indian RMS & SPAN](C03_indian_rms_span_charges.md) | Submits proposed legs & `OrderIntent` against live `LiveBrokerAccountState.free_margin_paise` + embedded `StrategyCapitalSpec` to 5-level gate (SPAN, 50:50 collateral, MWPL ban, `T-4..T-0` physical delivery ramp, `7×3` stress) | Stale `> 30 s` snapshot emits `BlockReason::StaleBrokerCapital`; insufficient funds emit `INSUFFICIENT_LIVE_CAPITAL`; `BLOCKED_C03` aborts add cleanly & logs `REJECTED` to C08; `T-4 14:00 IST` stock-F&O roll fires cleanly ahead of C03 `T-1 14:30 IST` square-off |
| **Downstream Consumer** | [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md) & [C02 OMS](C02_oms_l5_simulator.md) | C18 verifies `position_mgmt_hash` in Ed25519 `PromotionCert`; C02 executes `RollLegBasket` via `HedgeFirstBasket` (`kind = 'HEDGE_FIRST'`) and slices `> freeze_qty` via `SplitOrder` | Partial roll failure cancels unfilled new short leg (zero naked short) + `tf.alerts.emit.p1`; stop-modify reject atomically aborts `AddTranche` (`PRE-C07-06`) |
| **Downstream Consumer** | [C08 Decision Ledger](C08_decision_ledger_post_exit_rl.md) & [C14 Registry](C14_permutation_search_registry.md) | Publishes discrete adjustment events (`ADD_TRANCHE`, `SCALE_OUT`, `MOVE_STOP`, `ROLL_*`, `CONVERT_FREE_SPREAD`, `DELTA_HEDGE`, `REJECTED`) on `tf.ledger.events` -> C08 `trade_actions`; pins 32B `spec_hash` into C14 fingerprint | Guarantees exact `0 paise` waterfall reconciliation in C08 `position_mgmt_paise` and clean C17 Stage 5 ablation |
| **Downstream Consumer** | [C09 Unified Kernel](C09_unified_deterministic_kernel.md) & [C12 Alerts](C12_notification_alerting_engine.md) | Executes pure `< 10 µs` `PositionManager::evaluate` at C09 Step 7; emits critical failures on `tf.alerts.emit.p1` | `100%` bit-exact replay across Backtest, Paper, and Live sessions |
| **Downstream Consumer** | [C22 Instrument Screener](C22_autonomous_instrument_screener.md) | Live open `ManagedPosition` legs emit `pinned_reason = 'OPEN_POSITION'` into C22's `PRE-C22-03` demotion query (`RACE-20`) | If an open-position underlying breaches exit score or surveillance rules, C22 latches `PENDING_DEMOTION` and keeps full L5 feeds live until flat + unpinned |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

#### Annotated Crate & Service File Tree (`#![forbid(unsafe_code)]`)
```text
crates/tf-position/
├── Cargo.toml                         # [lints] workspace = true; pure deterministic domain crate (zero I/O)
└── src/
    ├── lib.rs                         # PositionManager, TaggedAdjustment, AdjustmentCommand::canonical_intent
    ├── spec.rs                        # PositionMgmtSpec, PyramidScheme, ScaleOutSpec, OptionRollSpec, DeltaHedgeSpec, CBOR+BLAKE3 hash
    ├── state.rs                       # ManagedPosition, Tranche (Price(i64), Paise(i64)), LegGreeks, RollHistory
    ├── pyramid.rs                     # Upright, exact i128->Paise(i64) House-Money solver, ATR-spaced, ML-confirmed, Anti-Martingale
    ├── scale_out.rs                   # 3-stage R-multiple / exhaustion ladder (33%/33%/34%) + single-lot collapse rule
    ├── options_roll.rs                # Untested (<=0.10d), tested (>=0.45d), T-4/T-1 14:00 IST expiry rolls, Free-Trade spread, 3-roll cap
    └── hedge.rs                       # Cost-scaled Delta deadband (RFC-C07-01) & 2.5x cost-benefit Delta/Gamma rebalancer

services/trading-engine/src/position_slot.rs  # C09 Step-7 inline caller (< 10 us p99) -> C16/C03/C18/C02 + Valkey tf:c07:*
services/research-worker/src/c07_ablation.rs  # Re-evaluates Base C04 vs Base + C07 specs inside C09 for C17 Stage 5 ablation
```

#### `deny.toml`-Verified Pure-Rust Crate Stack ([Pillar 4](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md))
| Crate (Workspace Pinned) | License (`deny.toml`) | Exact C07 Responsibility | Precision & Allocation Contract |
|---|---|---|---|
| `tf-core` (`fixed_point`) | Workspace safe (**PASS**) | Exact `i128 -> Paise(i64)` checked math (`round_half_up_u128` for statutory exit/roll fees, `round_half_even_i128` for tranche PnL & split adjustments), `Price(i64)` (`1e-4`), `InstrumentKey(u64)`, `TickL5` | Zero `f32`/`f64` inside money/risk-lock inequalities (`ADR-C07-03`, `ARCH-09`) |
| `tf-black76` (C01) | Workspace safe (**PASS**) | Live option leg Delta/Gamma/Vega and expiry target strike selection (`0.20Δ` untested roll, `0.45Δ` tested trigger, `net_gamma_notional_paise`) | Pure math crate; zero duplicate option-pricing code inside `tf-position` |
| `tf-rms` (C03), `tf-oms` (C02), `tf-rules` (C10), `tf-constraints` (C16) | Workspace safe (**PASS**) | Reuses exact C03 statutory fee & SPAN delta estimator (`est_exit_costs_paise`, `est_roll_cost_paise`), C02 `HedgeFirstBasket` / `SplitOrder`, C10 `lot_size`/`freeze_qty`/ban/expiry (`T-4`/`T-1`), and C16 `OrderIntent` | Single source of truth for Indian market rules and fee arithmetic |
| `ciborium 0.2.2` + `blake3 1.8.9` | `Apache-2.0` / `CC0-1.0 OR Apache-2.0` (**PASS**) | Deterministic RFC 8949 CBOR serialization (bytewise `cmp_value_rfc8949`, optional `cbor2 1.0.6` drop-in) + 32-byte BLAKE3 `spec_hash` (`position_mgmt_hash`) for C14 dedup and C18 283-byte `TRUEFILL-CERT-V1` | Pure Rust; bit-identical hash on macOS ARM64 & Linux CI |
| `smallvec` | `MIT OR Apache-2.0` (**PASS**) | Zero-alloc stack storage for `RollLegSpec` baskets (`<= 4` legs) and tranche vectors (`<= 5` tranches) on the P-core hot path | Enforces `0` heap allocations inside `PositionManager::evaluate` (`< 10 µs`) |

#### `rust-app-scaffold v1.2.3` Reuse & Governance Anchors
- **Workspace & Toolchain Inheritance:** Rust `1.100.1`, Edition `2024`, Cargo `resolver = "3"`, `rust-version = "1.95"`, `[lints] workspace = true` registered at `# FACTORY_ANCHOR:workspace_members` ([Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md)).
- **Scaffold Crate Reuse:** Pure library crate `crates/tf-position` keeps zero direct infrastructure dependencies; outer service shells (`services/trading-engine`, `services/research-worker`, `services/api-gateway`) wire `app-pools`, `app-telemetry` (`tf_c07_*` counters & `decision_id`/`client_order_id`/`strategy_id` tracing spans), `app-http` (`observe_router` + `--dump-openapi`), and `app-migrations` (`m0015_tf_c06_regime_and_c07_position_mgmt.rs` anchored at `FACTORY_ANCHOR:migration_mods` / `migration_list`, reversible under `make check-migrations`).
- **`crates/arch-tests` Enforcement:** `ARCH-01` (`syn 2.0` AST ban on `SystemTime`/`Instant::now`/`HashMap`/`thread_rng`/I/O in `crates/tf-position/src/**`), `ARCH-02` (`unsafe_code = "forbid"`), `ARCH-09` (strictly integer `Price`/`Paise` risk-lock accounting), and `ARCH-12` (`cargo deny check` + layer hygiene).
- **Hybrid Runtime Topology:** Runs inline at C09 Step 7 inside native P-Core `com.truefill.trading-engine` (`tf-trading-engine`) and E-Core `com.truefill.research-worker` (`tf-research-worker`), with `100%` identical Linux CI execution.
- **Scaffold Lifecycle & Hygiene:** `crates/tf-position` sets `publish = false` (`S1`); host binaries (`tf-trading-engine`, `tf-research-worker`) boot via `app_config::bootstrap_service_config`, drain cleanly on `app_http::shutdown_signal`, and propagate spans across async persistence/ablation tasks with `tracing::Instrument`.
- **Deep Math & Implementation Plan:** [C05 / C06 / C07 Sub-Spec](subspecs/C05_C06_C07_ml_regime_position_math.md) | [Phase 3 — C04 Strategy, C07 Position Mgmt, C08 Ledger & UI3](../implementation_plan/phase3/P3_f4_f5_c04_strategy_and_c07_position.md) (`tf-p3-f5`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Playbook Evaluation, Anti-Blowup Guard & RMS Pre-Check Pipeline
```mermaid
flowchart TB
  POS["Open ManagedPosition\n(Tranches, Stops, 1R, Net Greeks)"] --> REG["C06 RegimeVector & DeploymentDirective\n+ C05 MlDecision (Prob, SL, Action)"]
  REG --> EVAL{"C07 Playbook Evaluator\n(Inside C09 Kernel, < 10 us)"}
  EVAL -->|"Unrealized PnL < 0 or DrainOnly"| BLK["Anti-Martingale / DrainOnly Guard\n(Hard Block Averaging Down & Adds)"]
  EVAL -->|"Trending + HouseMoney Locked >= 0"| PYR["AddTranche (OrderIntent::ScaleIn)\n(1.0x -> 0.5x -> 0.25x, Risk <= 1.0R)"]
  EVAL -->|"1.5R / 3.0R / Choppy Exhaustion"| SCL["ScaleOut (OrderIntent::RiskReducing)\n(33% / 33% + 34% Runner)"]
  EVAL -->|"Delta <= 0.10 / >= 0.45 / T-4 Stock / T-1 Idx"| ROL["RollLegBasket / Free-Trade Spread\n(Tier-1 RiskReducing -> Tier-2 Opening)"]
  EVAL -->|"abs(Delta) > Band & Reduc > 2.5x Cost"| HDG["DeltaGammaHedge\n(OrderIntent::RiskReducing)"]

  PYR --> GATE{"C16 Policy -> C03 RMS -> C18 Cert\n(OrderIntent Exemptions, SPAN, Ban, Cap)"}
  SCL --> GATE
  ROL --> GATE
  HDG --> GATE
  GATE -->|"Allowed"| C02["C02 OMS\n(HedgeFirstBasket / SplitOrder)\n-> tf.ledger.events (C08 trade_actions)"]
  GATE -->|"Blocked"| LOG["C08 Skipped-Action Ledger\n(tf.ledger.events: REJECTED)"]
  BLK --> LOG

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef act fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef blk fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef log fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class POS,REG in
  class PYR,SCL,ROL,HDG,C02 act
  class EVAL,GATE gate
  class BLK blk
  class LOG log
```

### 7.2 House-Money Tranche & Risk-Lock Progression State Machine
```mermaid
stateDiagram-v2
  [*] --> Tranche1Open : Fill 1.0x (Worst-Case Risk = -1.0R)
  Tranche1Open --> BreakevenLocked : Move >= +0.75 ATR -> SL locked >= BE + Costs
  BreakevenLocked --> Tranche2Open : Add 0.5x (Combined Worst-Case Risk <= -1.0R)
  Tranche2Open --> ProfitLocked : Move >= +1.50 ATR -> SL locks Tranche 1 profit
  ProfitLocked --> Tranche3Open : Add 0.25x (Combined Risk <= -0.5R)
  Tranche3Open --> ScalingOut : Book 33% @ 1.5R + 33% @ 3.0R
  Tranche2Open --> ScalingOut : Target / Exhaustion reached early
  Tranche1Open --> ScalingOut : Target / Exhaustion reached (no pyramid)
  ScalingOut --> CoreRunner : 34% Runner on C05 Adaptive Trail
  CoreRunner --> Closed : Adaptive Trail SL / Regime Exit / MIS Cutoff
  Tranche1Open --> Closed : Initial SL hit (-1.0R max)
  BreakevenLocked --> Closed : Breakeven SL hit (>= 0R)
  Closed --> [*]

  classDef open fill:#dbeafe,stroke:#1d4ed8,color:#1e3a8a
  classDef lock fill:#fef3c7,stroke:#b45309,color:#78350f
  classDef run fill:#dcfce7,stroke:#15803d,color:#14532d
  classDef done fill:#f1f5f9,stroke:#334155,color:#0f172a

  class Tranche1Open,Tranche2Open,Tranche3Open open
  class BreakevenLocked,ProfitLocked lock
  class ScalingOut,CoreRunner run
  class Closed done
```

### 7.3 Hedge-First Indian F&O Option Roll Sequence
```mermaid
sequenceDiagram
  autonumber
  participant C09 as C09 Kernel
  participant C07 as C07 Position Mgmt
  participant C03 as C03 RMS & C10 Rules
  participant C02 as C02 OMS (Hedge-First)
  participant C08 as C08 Ledger

  rect rgb(219, 234, 254)
    C09->>C07: Option tick update (Short CE delta = 0.47 >= 0.45, rolls = 1/3)
    C07->>C07: Check roll cooldown (1800s OK) & credit >= -50 bps
    C07-->>C09: TaggedAdjustment(RollLegBasket: Tier-1 RiskReducing -> Tier-2 Opening)
  end
  rect rgb(254, 243, 199)
    C09->>C03: Pre-check C16 OrderIntent + C03 net SPAN delta, ban list, freeze qty
    C03-->>C09: Approved
  end
  rect rgb(220, 252, 231)
    C09->>C02: Dispatch C02 HedgeFirstBasket (kind=HEDGE_FIRST)
    C02-->>C09: Tier-1 Close & Far Hedge Filled -> Tier-2 New Short Filled
    C09->>C08: Publish tf.ledger.events (ROLL_TESTED -> C08 trade_actions LEG_ROLL)
  end
```

### 7.4 State Transition Guard Table
| From State | To State | Exact Guard Condition | Side Effect & Audit Target |
|---|---|---|---|
| `Tranche1Open` | `BreakevenLocked` | `s*(P_now - entry_1) >= 0.75 * ATR_14` AND `sl_new` locks `>= 0` paise net of exit costs | Update `combined_stop`; log `MOVE_STOP` in C08 |
| `BreakevenLocked` | `Tranche2Open` | `locked_prior >= 0` AND combined worst-case `>= -1.0R` AND `C06 != DRAIN_ONLY` AND `C03/C16 OK` AND `L5_qty >= 2*qty_2` | Submit `AddTranche (0.5x)`; log `ADD_TRANCHE` |
| `ProfitLocked` | `Tranche3Open` | Same House-Money + ATR + L5 + C03/C16 guards AND `tranche_count < max_tranches (3)` | Submit `AddTranche (0.25x)`; log `ADD_TRANCHE` |
| Any Open | `ScalingOut` | `R_multiple >= 1.5` (Stage 1) OR `R_multiple >= 3.0` (Stage 2) AND `open_qty >= 2 * lot_size` | Submit `ScaleOut (33%)`; ratchet SL to BE+costs |
| Any Open Option | `ConvertedFree` | `credit_collected_paise >= initial_debit_paise + roundtrip_costs_paise` | Submit `ConvertFreeTradeSpread`; log `CONVERT_FREE_SPREAD` |
| `ScalingOut` | `CoreRunner` | Stage 1 & Stage 2 booked (remaining `34%`) | Hand runner trail strictly to C05 adaptive SL |
| Any Open | `Closed` | Combined SL filled OR `roll_count == 3` breach exit OR **mandatory hard flat (`15:05–15:10 IST` EQ/F&O, `15:00–15:05 IST` expiry, `22:55–23:00 IST` MCX Non-Agri)** | Finalize `ManagedPosition`, write attribution to C08 |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Edge Case & Failure Mode Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C07-01` | Freak intraday halt/gap re-open jumps straight past combined pyramid SL (`0` automated overnight `NRML`/`CNC` carry) | Next contiguous intraday tick `s * (price - combined_stop) < 0` | C02 simulates exact realistic jump fill; `100%` `MIS` intraday mandate eliminates overnight gap carry completely | Keep all tranches strictly inside contiguous non-CAS windows; Owner: C07/C16 |
| `EC-C07-02` | Pyramid add triggers while stock enters NSE F&O MWPL Ban | C03 queries C10 ban table -> returns `Reject::FnOBan` | Block add cleanly; log `BLOCKED_C03` to C08; preserve existing tranches & stops intact | Existing position remains protected (closes allowed); Owner: C03/C07 |
| `EC-C07-03` | Option roll closes old short leg, fails to fill new short leg | C02 partial basket timeout / slippage cap breach | Cancel unfilled new-short leg; leave position flat or reduced (never naked unhedged short!) | Fire C12 P1 alert for operator visibility; Owner: C02/C07 |
| `EC-C07-04` | Chasing micro Delta/Gamma hedges drains account via STT & spreads | Dual cost-benefit check `expected_risk_reduction <= 2.5 * est_cost` | Suppress rebalance cleanly; widen deadband automatically as `spread_bps + fee_bps` rises | Zero micro-churn waste; Owner: C07 |
| `EC-C07-05` | Pyramiding triggered on illiquid deep-OTM option strike | L5 check shows `visible_l5_qty < 2 * qty_{k+1}` OR `spread_bps > 15` | Reject add with `AdjustReject::InsufficientL5Depth`; log skipped event in C08 | Prevents severe market-impact slippage; Owner: C07 |
| `EC-C07-06` | C06 shifts strategy to `DeploymentDirective::DrainOnly` or `HaltedHedge` mid-pyramid | C07 checks `directive` on every evaluation | Immediately freeze all `OrderIntent::ScaleIn` pyramid adds; permit `OrderIntent::RiskReducing` scale-outs, stops, and protective rolls only | Graceful wind-down to flat -> `Shadow`; Owner: C06/C07 |
| `EC-C07-07` | Oscillating spot repeatedly triggers option rolls | `roll_count >= 3` OR `elapsed_sec < 1_800` cooldown | Block excess roll; at `roll_count == 3`, escalate to clean `CLOSE_OR_CONVERT` | Prevents death-by-a-thousand-rolls; Owner: C07 |
| `EC-C07-08` | Pyramid add exceeds remaining C18 live capital cap | C03/C16/C18 pre-check returns partial headroom `rem_qty` | Clamp `qty_{k+1}` down to `floor(rem_qty / lot_size) * lot_size`; skip if `< 1` lot | Strictest-wins cap always preserved; Owner: C03/C18 |
| `EC-C07-09` | Strategy holds only `1` lot when Stage-1 `33%` scale-out triggers | `floor(1 * 0.33) == 0` lots | Collapse partial ladder: move SL to BE+costs, skip `0`-lot order, manage full lot as runner | Prevents invalid zero-quantity broker rejects; Owner: `tf-position` |
| `EC-C07-10` | Untested-side roll attempts to invert past opposite short strike | Candidate `K_new` crosses `K_tested` (`K_new_CE < K_short_PE`) | Clamp `K_new = K_tested` (Iron Fly limit); skip roll if already at Iron Fly | Prevents creating inverted high-margin strangle; Owner: `tf-position` |
| `EC-C07-11` | Physically-settled stock F&O nears expiry without roll | C10 physical-delivery calendar flags `T - 4` at `14:00 IST` (Day 1 of C03 `10%/25%/45%/70%/100%` ramp) | Force expiry roll or square-off strictly at `T - 4 14:00 IST` ahead of C03 `T - 1 14:30 IST` hard square-off | Avoids physical delivery obligation & penalties; Owner: C03/C07/C10 |
| `EC-C07-12` | Free-Trade conversion bid vanishes between quote and fill | L5 bid drops so `credit < initial_debit + roundtrip_costs` | Submit strictly as limit order at `min_credit_price` (never market order!) | Unfilled conversion leaves profitable long intact; Owner: C07/C02 |
| `EC-C07-13` | Add quantity exceeds NSE/BSE single-order Freeze Quantity | C10 check shows `qty_{k+1} > freeze_qty` | Hand full lot-aligned quantity to C02 OMS smart freeze-qty splitter | C02 slices seamlessly under broker OPS cap; Owner: C02/C07 |
| `EC-C07-14` | Stop-loss ratchet update fails broker modify before pyramid add | C02 returns `ModifyRejected` on `MoveCombinedStop` | Abort `AddTranche` immediately (`PRE-C07-06`); never add without confirmed stop lock | Retry stop modify + fire C12 P1 if persistent; Owner: C02/C07 |
| `EC-C07-15` | Corporate action (dividend/bonus) changes option strike mid-trade | C10 emits overnight strike/lot adjustment event before `09:00 IST` | Re-index `Tranche.entry_price`, `qty`, and `combined_stop` deterministically from C10 factor | Preserves exact `initial_1R_paise` across ex-date; Owner: C10/C07 |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped Concurrency & Race Condition Controls ([Concurrency & Continuity Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Scenario Affecting C07 | Exact Mitigation Protocol | Proof Gate |
|---|---|---|---|
| **`RACE-04`** | Partial fill on Tier-1 protective/closing leg (`+4/10` lots) or primary broker WS drop mid-`RollLegBasket` before Tier-2 new short leg dispatches | C02 `HedgeFirstBasket` holds Tier-2 short legs until Tier-1 confirms and scales Tier-2 strictly via exact integer floor $\lfloor L_{\text{short}} \times \min_h(\text{filled}_h / \text{target}_h) \rfloor$; unfilled new short legs cancel cleanly so `short_qty <= long_hedge_qty` holds on every tick. | [C20 Drill 01](C20_chaos_verification_harness.md) + partial-roll chaos drill (`0` naked short excess) |
| **`RACE-05` & `RACE-06`** | C19 `FLATTEN_ALL` trips while an `AddTranche` or `RollLegBasket` order is in flight on the wire, OR operator manually closes a rolled leg on the broker mobile app | C19 Stage-1 SHM latch (`< 10 ns`) halts new C07 commands immediately; Phase 2 cancels all working orders (catching in-flight tranche/roll legs); Phase 3 polls live broker `positions` directly before unwinding, skipping `net_qty == 0` legs (`0` accidental reverse positions) and closing Short Options strictly before Long Hedges. | [C20 Drill 02](C20_chaos_verification_harness.md) + C19 flatten suite (`0` reverse fills) |
| **`RACE-11`** | Mid-session C18 `PromotionCert` revocation or `position_mgmt_hash` rotation races with a House-Money `AddTranche` (`ScaleIn`) and a `ScaleOut` / `MoveCombinedStop` / `DeltaGammaHedge` (`RiskReducing`) | Priority-3 `CertPolicyUpdate` executes before Step-7 C07 evaluation. Stage 10a (`< 200 ns`) returns `HardBlock` for `OrderIntent::ScaleIn` / Tier-2 `Opening` while returning `AllowRiskReducingOnly` so `RiskReducing` scale-outs, stops, closing roll legs, and protective hedges always execute cleanly. | [C20 Drill 07](C20_chaos_verification_harness.md) (`0` post-revocation adds, `100%` exits honored) |
| **`RACE-15`** | Midnight UTC rollover (`18:30 UTC`), US-DST MCX close shifts (`23:30` vs `23:55 IST`), or `T-4` / `T-1` `14:00 IST` expiry cutoff during open multi-tranche positions | All roll cooldowns (`1_800 s`), add intervals (`300 s`), **mandatory `15:05–15:10 IST` EQ/F&O (`15:00–15:05 IST` expiry) & `22:55–23:00 IST` MCX Non-Agri hard flats**, zero CAS windows, and `T-4`/`T-1 14:00 IST` expiry triggers resolve strictly from C10 `Arc<RulesSnapshot>` in UTC `i64` nanoseconds (`0` ambient wall-clock calls). | C10 `2020–2030` calendar & US-DST suite + `T-4` physical delivery test |
| **`RACE-17`** | `kill -9` crash mid-`TFWL` WAL frame right after a `MoveCombinedStop` or partial `ScaleOut` fill | On boot, C09 truncates partial trailing EOF frame (`CRC32C`), replays checkpoint + WAL (`< 3.0 s`) to rebuild every `ManagedPosition` tranche and stop, and performs mandatory C01 REST `order_book`/`trade_book`/`positions` reconciliation — entering `HaltedMismatch` + C19 `HALT_NEW_ENTRIES` if any broker leg or working stop disagrees. | [C20 Drill 06](C20_chaos_verification_harness.md) (`< 3.0 s` recovery, `0` silent position drift) |
| **`RACE-20`** | Daily/weekly [C22](C22_autonomous_instrument_screener.md) screener demotion attempts to unsubscribe an underlying while `ManagedPosition` still holds open tranches or option legs | C22 checks live `pinned_reason IN ('OPEN_POSITION', 'ACTIVE_CERT', 'PAPER_SHADOW', 'OPERATOR_PIN')` inside the same read snapshot (`PRE-C22-03`). Any open C07 position transitions the symbol to `PENDING_DEMOTION` — keeping full L5 feed live for stops/rolls/hedges while blocking *new* entries — until completely flat and unpinned. | C22 pinned-demotion drill (`0` unsubscribes while `OPEN_POSITION` active) |

#### Deterministic Continuity & Restart Recovery Proofs
1. **Bit-Exact `ManagedPosition` Rebuild (`tf-trading-engine`):** Every `ManagedPosition` (`tranches[]`, `initial_1r_paise`, `combined_stop`, `locked_risk_paise`, `realized_partial_pnl_paise`, `scale_stages_completed`, `roll_count`, `last_roll_ts_ns`) lives strictly inside C09's single-writer `BTreeMap` `KernelState` (never in an external uncoordinated cache). Checkpoint snapshots + `TFWL` WAL replay (`< 3.0 s`) reconstruct `100%` identical tranche math and BLAKE3 `state_hash`, verified against live C01 REST broker positions before lifting `fail_closed_boot_lock`.
2. **Atomic Stop-Before-Add Continuity (`PRE-C07-06`):** Because `AddTranche` requires broker confirmation of `MoveCombinedStop` prior to releasing Tranche `k + 1`, a crash or broker `ModifyRejected` between stop ratchet and add leaves the existing position safely protected at its prior or tighter stop with `0` unhedged excess tranches.
3. **Overnight Corporate Action Continuity (`EC-C07-15`):** Before `09:00 IST`, `DAG_PRE_MARKET_READINESS` loads C10 split/bonus/dividend strike multipliers and re-indexes open `Tranche.entry_price`, `qty`, and `combined_stop` via `round_half_even_i128`, preserving exact `initial_1r_paise` across ex-dates.

#### Quantitative Performance, Memory & Data-Integrity Bounds ([Perf & Integrity Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **Latency & Allocation Bounds:** `PositionManager::evaluate()` executes in **`< 10 µs` p99** with **`0` heap allocations** (`dhat` verified, stack-allocated `SmallVec` legs/tranches) inside C09's `< 36.21 µs` deterministic dispatch budget; offline `research-worker` ablation replays `10` `PositionMgmtSpec` variants over 3 years of trades in **`< 30 s`**.
- **Data-Integrity Conservation Laws Enforced:**
  - **Law 4 (Zero-Paise Integer Conservation):** All House-Money inequalities (`locked_prior_paise >= 0`, combined worst-case `>= -initial_1R_paise`), Free-Trade conversions (`credit_collected_paise >= initial_debit_paise + roundtrip_costs_paise`), and C08 `trade_actions` attribution (`position_mgmt_paise`) run strictly in checked `i128 -> Paise(i64)` arithmetic (`0 paise` waterfall drift, `0` `f32`/`f64` in accounting paths).
  - **Law 6 (Cryptographic Lineage):** Every `PositionMgmtSpec` canonical BLAKE3 `spec_hash` (`32` bytes) is pinned into C14's 12-field composite fingerprint and C18's Ed25519-signed 283-byte `TRUEFILL-CERT-V1` (`bytes [148..180]`), preventing uncertified playbook drift live.

---

## 9. ADRs & RFCs

### `ADR-C07-01` — Decreasing House-Money Pyramiding & Default Anti-Martingale Block
- **Context:** Equal-size pyramiding pushes average entry dangerously close to current price, and martingale averaging down on losers is the leading cause of systematic account blowups.
- **Decision:** Enforce decreasing tranche weights (`[1.0, 0.5, 0.25]`), require exact integer-paise breakeven lock (`>= 0` net of exit costs) plus combined worst-case risk `<= 1.0R` before unlocking Tranche `k+1`, and set `allow_averaging_down = false` as a hard default requiring dual C07+C16 opt-in and strict bounded grid caps.
- **Alternatives Considered:** Unconstrained signal-based scaling or open-ended recovery grids (rejected: unbounded tail-loss risk).
- **Consequences:** Captures asymmetric convexity on trend days while strictly capping downside losses.

### `ADR-C07-02` — Discrete C08 Ledger Attribution for Every Adjustment Event
- **Context:** Collapsing pyramid fills, scale-outs, option rolls, and Delta hedges into one aggregate trade PnL hides whether active management helped or hurt after brokerage and STT.
- **Decision:** Publish every C07 action (executed or blocked) as a separate typed event on `tf.ledger.events` mapped deterministically into [C08 `trade_actions`](C08_decision_ledger_post_exit_rl.md) so reporting cleanly attributes `Base Entry PnL` vs `Pyramid Alpha` vs `Scale-Out Alpha` vs `Option Roll/Hedge Alpha`.
- **Alternatives Considered:** Tracking net position PnL only (rejected: masks unprofitable over-management).
- **Consequences:** Enables rigorous ablation in C14/C17 so C07 playbooks earn their keep purely on net-of-cost evidence.

### `ADR-C07-03` — Exact Integer Paise Risk-Lock Math Over Floating-Point PnL Checks
- **Context:** Floating-point accumulation across multi-tranche partial closes, Indian STT/stamp rounding, and multi-leg option rolls introduces paise drift and off-by-one stop errors.
- **Decision:** Perform all tranche accounting, House-Money lock inequalities, Free-Trade conversion checks, and realized PnL attribution strictly in integer `Price(i64)` (`10_000` scale) and `Paise(i64)` (`₹1.00 = 100`).
- **Alternatives Considered:** `f64` position accounting (rejected: rounding drift vs C03 fees and C21 FIFO tax lots).
- **Consequences:** Bit-exact reconciliation with C02 fills, C03 charges, C08 ledger, and C21 ITR tax accounting.

### `RFC-C07-01` — Cost-Aware Dynamic Delta-Hedge Deadband Sizing
- **Proposal:** Scale the Delta rebalance deadband dynamically as `band_delta = max(min_delta_band, k_cost * (spread_bps + fee_bps) / max(iv_daily_bps, 1.0))` (inspired by Whalley-Wilmott asymptotic hedging theory). In tight liquid index options during high IV, deadbands tighten to control gamma risk; in wide illiquid stock options during low IV, deadbands widen automatically to eliminate costly whipsaw hedges.

### `RFC-C07-02` — Intraday Core + Satellite Re-Entry Around Anchored VWAP
- **Proposal:** Add an optional v1.1 `CoreSatelliteSpec` that retains a `50%` core trend tranche while trimming `50%` at `+2.5 * ATR` overextension above Anchored VWAP and re-adding strictly once price pulls back to within `0.5 * ATR` of Anchored VWAP with C05 continuation `p >= 0.60` and House-Money stop protection intact.

---

## 10. Verification & Acceptance Criteria

### 10.1 Unit & Property Tests
- [ ] **House-Money Invariant Property Suite:** `50_000` randomized multi-tranche price/slippage/fee scenarios confirm `0` cases where combined worst-case stop-out loss exceeds `-initial_1R_paise`.
- [ ] **Anti-Martingale Lockout Tests:** `100%` of losing-position add attempts rejected when `allow_averaging_down == false`; dual opt-in bounded grid strictly enforces `levels <= 3`, `w_{k+1} <= w_k`, and `max_loss <= 1.5R`.
- [ ] **Free-Trade Spread & Single-Lot Tests:** Verify conversion fires iff `credit >= debit + roundtrip_costs` to exact 1-paise precision, and 1-lot positions produce `0` fractional/zero-lot scale-out orders.

### 10.2 Integration & Parity Tests
- [ ] **Hedge-First Option Roll Integration Test:** Verify untested, tested, and `T-1 14:00 IST` expiry rolls execute through C02 hedge-first baskets with zero naked-short margin spike and exact C08 event attribution.
- [ ] **C03/C10 F&O Ban & Physical-Delivery Test:** Verify adds are blocked during F&O ban and stock-F&O expiry rolls fire strictly at `T - 4 14:00 IST`.
- [ ] **C06 `DRAIN_ONLY` Freeze Test:** Confirm pyramid adds halt immediately on `DRAIN_ONLY` while trailing stops, scale-outs, and protective rolls remain active.

### 10.3 Performance & Load Benchmarks
- [ ] **Evaluation Latency:** `< 10 µs` p99 per `PositionManager::evaluate` call with `0` heap allocations on hot path.
- [ ] **Ablation Replay Speed:** Re-evaluate `10` distinct `PositionMgmtSpec` variants over 3 years of trades in `< 30` seconds on `research-worker`.

### 10.4 Statistical & Chaos Acceptance Gates
- [ ] **Partial Roll Failure Chaos Drill:** Injecting a simulated fill rejection on the new-short leg leaves the account flat/reduced (zero unhedged short) and dispatches C12 P1 alert.
- [ ] **Stop-Modify Reject Chaos Drill:** Rejecting the pre-add stop ratchet atomically aborts `AddTranche` (`0` unprotected adds).
- [ ] **Net-of-Cost Ablation Proof:** C09 backtest cleanly separates `Base Strategy` vs `Base + C07 Playbook` net of L5 slippage and C03/C10 Indian charges, verifying C14 hashes every `PositionMgmtSpec` distinctly.

### 10.5 Component Definition of Done (DoD — 8 Mandatory Gates)
Aligned verbatim with [Pillar — Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) Section 5, C07 is complete only when all 8 automated gates pass with recorded evidence:

| Gate | Name | Exact Verification Command & C07 Quantitative Pass Criteria |
|---|---|---|
| **Gate 1** | **Spec Parity** | All 4 pyramiding schemes, exact integer-paise House-Money inequalities, `allow_averaging_down = false`, 3-stage scale-out + 1-lot collapse, 3 F&O roll algorithms + 3-roll cap, Free-Trade inequality, `2.5×` Delta/Gamma hedge hurdle, `OrderIntent` tagging, 3 SQL tables (`position_mgmt_specs`, `managed_positions`, `position_adjustment_events`), `tf:c07:*` Valkey keys, and C08 `trade_actions` mappings match this spec 1:1. |
| **Gate 2** | **Code Hygiene** | `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock` in `crates/tf-position`; structured `tracing` spans carry `decision_id`, `client_order_id`, `strategy_id`, and `mode`; typed `thiserror 2.0` errors only. |
| **Gate 3** | **Static, Arch & Deny** | `cargo clippy --workspace --all-targets -- -D warnings` (`0` warnings); `cargo test -p arch-tests` passes (`ARCH-01`, `ARCH-02`, `ARCH-09`, `ARCH-12`); `cargo deny check` clean (`ciborium`, `blake3`, `smallvec` 100% OSS); macOS ARM64 & Linux CI builds green. |
| **Gate 4** | **Unit, Property & Causality** | `cargo test -p tf-position --lib` passes `100%`; `50_000`-path House-Money `proptest` proves `0` breaches of `-initial_1R_paise`; `100%` anti-martingale block tests, 1-paise Free-Trade boundary tests, 1-lot collapse tests, and no-inversion roll clamp tests pass. |
| **Gate 5** | **Real-Infra Integration** | Integration tests against PG17, Valkey 8, NATS JS, and C02/C03/C08/C10 verify reversible `m0015` (`make check-migrations`), C02 `HedgeFirstBasket` rolls, C03/C10 MWPL ban & `T-4 14:00 IST` stock-F&O rolls, C06 `DrainOnly` add freeze, and `0 paise` C08 `position_mgmt_paise` waterfall reconciliation. |
| **Gate 6** | **Benchmarks & SLAs** | `criterion 0.8` proves `PositionManager::evaluate < 10 µs` p99 (`dhat` `0` heap allocs/tick) and 10-spec 3-year ablation replay `< 30 s` on `tf-research-worker`. |
| **Gate 7** | **Docs & OpenAPI** | `scripts/dump-and-diff-openapi.sh` + `make contracts` prove `0` drift for `GET /api/v1/positions/{position_id}/tranches` and `GET /api/v1/positions/{position_id}/attribution`; ADRs/RFCs synced in [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md). |
| **Gate 8** | **Solo-Ops & Chaos Ready** | Prometheus `tf_c07_*` adjustment/reject/roll counters scraped; `tf.alerts.emit.p1` wired for partial roll failure & stop-modify reject; [C20 Drill 01](C20_chaos_verification_harness.md) (`RACE-04`), partial-roll abort drill, and stop-modify reject drill (`PRE-C07-06`) all pass. |

### 10.6 Trade Journal Attribution Paper UI Reference Screens (`102` Artboards / `16` Pages)
Full gallery in [C08](C08_decision_ledger_post_exit_rl.md#106-trade-journal-paper-ui-reference-screens-64-artboards--16-pages); key position-management attribution & edge-case views:

![Trade Journal — Full-Page Periods, Grouping, Timing & RL](../design/paper/screens/07-trade-journal/07-1-trade-journal-full-page-periods-grouping-timing-rl.png)
![Trade Journal — Edge Cases, Timing Leaks & Reconciliation](../design/paper/screens/07-trade-journal/07-2-trade-journal-edge-cases-timing-leaks-reconciliation.png)

---

## 11. Traversal

- **Previous:** [C06 — Market Regime Engine](C06_market_regime_engine.md) | **Next:** [C08 — Decision Ledger & Post-Exit RL](C08_decision_ledger_post_exit_rl.md)
- **Deep Recursive Sub-Spec:** [C05 / C06 / C07 Sub-Spec — ML Tree Compiler, CQL RL, Causal Regime & House-Money Position Math](subspecs/C05_C06_C07_ml_regime_position_math.md)
- **Related Deep Sub-Specs:** [C02 Sub-Spec — OMS & Hedge-First](subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) | [C03 Sub-Spec — SPAN & Charges](subspecs/C03_span_16_scenario_and_indian_charges_tables.md) | [C09 Sub-Spec — Kernel WAL & Replay](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)
- **Implementation Plans & Beads:** [P3 — C04 Strategy, C07 Position Mgmt, C08 Ledger & UI3](../implementation_plan/phase3/P3_f4_f5_c04_strategy_and_c07_position.md) (`tf-p3-f5`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Coding & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Perf & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [API Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md) | [Async Events & Jobs](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Connected:** [C01 Black-76](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C04 Strategies](C04_automated_strategy_discovery.md) | [C05 ML](C05_strategy_ml_runtime_management.md) | [C06 Regime](C06_market_regime_engine.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C14 Registry](C14_permutation_search_registry.md) | [C16 Constraints](C16_user_constraints_policy_engine.md) | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C22 Instrument Screener](C22_autonomous_instrument_screener.md)
