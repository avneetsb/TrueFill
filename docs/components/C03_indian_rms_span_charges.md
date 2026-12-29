# C03 — Enterprise Indian RMS, SPAN Margin & Charges Engine

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C03` |
| **Build Phase** | Phase 2 |
| **Primary Crates** | `crates/tf-rms`, `crates/tf-black76` (depends on `tf-core`, `tf-rules`) |
| **Helper Modules** | `tf_rms::span` (`parser`, `calculator`, `incremental`), `tf_rms::collateral` (`50:50` + `peak_margin`), `tf_rms::stress` (`7×3` Black-76), `tf_rms::delivery_ramp` (`guards`), `tf_rms::gate`, `tf_rms::escalation`, `tf_rms::charges` |
| **Service Binary (`tf-*`)** | `tf-trading-engine` (Live/Paper hot path), `tf-research-worker` (Backtest/Optimize), `tf-event-worker` (daily/intraday SPAN `.spn` sync & EOD recon), `tf-api-gateway` (`what-if/margin`, `profiles`) |
| **Docker / macOS `launchd`** | macOS `launchd`: `com.truefill.trading-engine` (`Interactive` P-Core), `com.truefill.research-worker` (`Background` E-Core + Metal) \| Docker: `truefill-event-worker`, `truefill-api-gateway`, `truefill-egress` (Envoy 1.40 static-IP SPAN/broker proxy), `truefill-db`, `truefill-redis`, `truefill-nats` |
| **SeaORM Migration ID(s)** | `m0012` (`m0012_tf_c03_rms_and_c16_constraints.rs` in `crates/app-migrations`, creating `rms_span_files`, `rms_limit_profiles`, `rms_broker_margin_snapshots`, `rms_risk_events`) + `m0024_tf_premarket_risk_mis_short_top20_and_ratelimits.rs` (`premarket_broker_risk_plans`, `short_margin_audit_logs`, `broker_conviction_rankings`, `rate_limit_simulation_profiles`, `rate_limit_audit_snapshots`; `18` migrations `m0007..m0024`, `120` unique tables) with exact `BIGINT` `Paise(i64)` columns and `BRIN` indexes on `ts_ns` |
| **Lint Policy** | `[lints] workspace = true` (`#![forbid(unsafe_code)]`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `await_holding_lock = "deny"`, `exit = "deny"`, `dbg_macro = "deny"`, `float_cmp = "deny"`; `ARCH-09` forbids `f32`/`f64` inside `tf-rms::charges`) |
| **Profitability Pillar** | Primary: **(C) Capital Survival & Tail Protection** \| Secondary: **(B) Execution, Cost & Tax Leakage Reduction** ([Solo PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Deep Recursive Sub-Spec** | [C03 Sub-Spec — SPAN 16-Scenario Math & Indian Statutory Charges Tables](subspecs/C03_span_16_scenario_and_indian_charges_tables.md) \| [C03/C16 Pre-Market Risk, MIS Short Margins & Top-20 Allocator](subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) |
| **Scaffold Reuse** | `PostgreSQL 17`, `Valkey 8.1`, `NATS JetStream`, `app-audit`, `app-cache`, `app-events`, `app-migrations`, `app-pools`, `app-jobs` (via C11), `Prometheus` |
| **Upstream Deps** | [C01 Broker Gateway](C01_broker_gateway_market_data.md), [C10 Market Rules](C10_bitemporal_market_rules_ledger.md), [C11 Jobs](C11_resumable_job_workflow_engine.md), [C13 Lakehouse](C13_medallion_data_pipeline.md) |
| **Downstream Users** | [C02 OMS](C02_oms_l5_simulator.md), [C07 Position Mgmt](C07_position_management.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C12 Alerts](C12_notification_alerting_engine.md), [C18 Lifecycle Gates](C18_lifecycle_broker_approval_gates.md), [C19 Kill Switch](C19_failsafe_kill_switch.md), [C21 Tax Engine](C21_indian_itr_tax_accounting.md) |

---

## 1. PRD

### 1.1 Plain-English Problem Statement
Indian derivatives trading is governed by strict exchange and SEBI risk rules that punish naive automation immediately:
1. **Portfolio SPAN + Exposure Margin:** Selling naked options requires heavy margin, whereas hedged spreads receive massive [SPAN Margin](../GLOSSARY.md) discounts — and closing the hedge before the short leg triggers an instant margin spike and SEBI peak-margin penalty.
2. **SEBI 50:50 Cash-Collateral Rule:** At least half of overnight F&O margin must come from real cash (or cash-equivalent liquid funds); letting cash dip below 50% triggers delayed-payment interest (~18% p.a.) and broker rejections under the [50:50 Cash-Collateral Rule](../GLOSSARY.md).
3. **Intraday Peak-Margin Penalties & Surveillance Bans:** Clearing corporations take **4 random intraday snapshots** every session; breaching margin mid-day incurs penalties up to 5%. Meanwhile, opening new positions in a stock on the NSE/BSE [F&O Ban List](../GLOSSARY.md) triggers automatic penalty fines, and holding ITM single-stock options into expiry week triggers steep physical delivery margins (`10%` ramping to `100%`).
4. **Complex, Date-Changing Indian Charges:** Brokerage, [STT/CTT](../GLOSSARY.md) (including the brutal `0.125%` ITM option exercise trap!), exchange transaction fees, SEBI turnover fees, IPFT, stamp duty, and `18%` GST differ by exchange, segment, side, and historical Union Budget effective date.

**C03 is TrueFill's single deterministic engine for Indian exchange risk, local SPAN margin, Greeks tail-stress testing, regulatory guards, and exact statutory charges.** Running identically in Backtesting and Live Trading ensures strategies never look artificially profitable by ignoring margin shortfalls, ban lists, or statutory fee hikes.

### 1.2 User Personas, Stories & Acceptance Outcomes
| Persona | User Story | Explicit Acceptance Outcome |
|---|---|---|
| **Options Seller** | I want sub-millisecond pre-trade SPAN + 50:50 collateral checks before any order dispatches, reconciled continuously against my broker's live margin. | Pre-trade hard gate runs `< 20 µs` p99; local SPAN matches live broker margin within `±5%` median; Live mode enforces `max(local_span, broker_margin)`. |
| **Multi-Asset Portfolio Risk Manager** | I want live portfolio Delta/Gamma/Vega/Theta and an instant `7×3` Spot×IV tail-shock stress matrix across NSE, BSE, and MCX. | `tf-black76` computes full 21-cell stress matrix in `< 100 µs` (for up to 100 legs) and rejects orders breaching configured worst-case rupee loss caps. |
| **Stock F&O Trader** | I want automatic protection against F&O ban penalties, physical delivery margin spikes, and expiring ITM option STT traps. | New entries on banned stocks reject `100%` of the time; expiry-week delivery margin ramps `10% -> 25% -> 45% -> 70% -> 100%`; ITM long options trigger P0 alert at `15:00 IST` on expiry day. |
| **Quant Researcher & Tax Filer** | I want backtests and live contract notes to compute exact fixed-point rupee charges using the historical fee circular active on each trade date. | Exact `Paise(i64)` calculation matches real Dhan/Zerodha/Fyers contract notes within `±₹0.05` (`5 paise`); backtests simulate all 4 SEBI peak-margin snapshots per day. |

### 1.3 Success KPIs
| KPI | Measurement Method | Target |
|---|---|---|
| Pre-Trade 5-Level Hard Gate Latency | Criterion p99 across full gate stack | `< 20 µs` |
| Local SPAN Full-Portfolio Recalc | Criterion p99 for 100 active option/future legs | `< 100 µs` |
| Local vs Live Broker SPAN Accuracy | Median relative drift across live sync snapshots | `<= 5.0%` |
| Statutory Charge Exactness | Golden test comparison vs real broker contract notes | `<= ±5 paise` (`±₹0.05`) |
| Regulatory Violation Escape Rate | Ban-list entries, unhedged close spikes, or missing collars | `0` |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
C03 directly anchors [Pillar 1 — Solo Profitability Mission](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) by making Indian exchange margin rules, statutory fee drag, and expiry traps impossible to overlook — keeping Risk-of-Ruin **`< 0.1%`** while operating within **`<= 15 min/day`** human time:

| Survival / Cost-Avoidance Lever | Quantified Rupee Impact (`₹25L` Solo Account Baseline) | Solo-Ops Automation Mechanism (`<= 15 min/day`) |
|---|---|---|
| **Exact Local 16-Scenario SPAN + Dual-Truth Floor** | Unlocks `-51.95%` SPAN savings on hedged spreads while `max(local_span, broker_used)` and `HedgeCloseViolatesMargin` prevent up to `5.0%` SEBI peak-margin penalties (`50/100/500 bps` slabs) and forced broker liquidations. | Automated `08:30 IST` + intraday `INTRA_1..5` `.spn` sync (`tf.risk.span.updated`) hot-reloads C09 with zero restarts; 15s C01 margin sync runs hands-off. |
| **SEBI 50:50 Cash-Collateral & Option-Buy Cash Gate** | Eliminates `18% p.a.` delayed-payment interest drag on any overnight/margin shortfall (note: automated execution is 100% pure intraday `MIS` with zero automated `NRML` carry under `ARCH-14`) and prevents `100%` of pledged-collateral option-buy rejections before dispatch. | Continuously tracks `cash_shortfall = max(0, ceil(0.5 * overnight) - cash)` and surfaces live cash headroom (`>= 20%` required for C18 promotions) on the `09:00 IST` green-light card. |
| **ITM Option Expiry STT Trap & Physical Delivery Ramp** | Prevents **`-₹25,000` to `-₹1,50,000`** per expiry mistake from `0.125%` ITM exercise STT (`25%` costlier vs Budget 2024 `0.10%` sell STT; post-`2026-04-01` Budget 2026 option sell STT is `0.15%` of premium) and `T-4..T-0` (`10% -> 100%`) single-stock physical delivery / MCX `T-5..T-2` tender traps. | Automated `MIS` strategies hard-flat on expiry days inside **`15:00–15:05 IST`** (`15:05–15:10 IST` non-expiry EQ/F&O, `22:55–23:00 IST` MCX); C11 Lane 1 timers also enforce `T-2 09:30 IST` warning, `T-1 14:30 IST` stock F&O auto-square-off, `15:00 IST` P0 ITM alert, and `15:25 IST` defensive backstop for any residual/manual external ITM lot. |
| **Exact `i128 -> Paise(i64)` Statutory Fee Drag** | Prevents `~₹40,500–₹60,300/year` (`9%` of gross alpha) of Indian STT/CTT, exchange, SEBI, IPFT, stamp duty, and `18%` GST friction from being hidden in backtests; prevents `3×` flat-₹20 overcounting on partial fills (`±₹0.05` vs broker contract notes). | Bi-temporal C10 fee schedules adapt automatically across Union Budget dates (`2024-10-01` STT hikes) and feed C08 zero-paise waterfalls and C21 FY tax ledgers directly. |

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C03-*`)

- **`FR-C03-01` — Complete Indian Exchange, Segment & Pure Intraday (`MIS`) Product Matrix:**
  - *Coverage:* Exchanges `NSE` (`CM`, `FO`, `CDS`), `BSE` (`CM`, `FO`), `MCX` (`COMM`); instruments `EQ`, `FUT`, `CE`, `PE` across indices (`NIFTY`, `BANKNIFTY`, `FINNIFTY`, `MIDCPNIFTY`, `SENSEX`, `BANKEX`), stock F&O, and MCX commodities (`GOLD`, `GOLDM`, `SILVER`, `SILVERM`, `CRUDEOIL`, `CRUDEOILM`, `NATURALGAS`, `COPPER`, `ZINC`, `ALUMINIUM`, `LEAD`).
  - **100% Pure Intraday (`MIS`) Automated Execution Mandate (`ARCH-14`):** All automated strategies execute strictly as **`MIS`** via the `IntradayMisOrder` typestate (`product_type = 'MIS'`). Automated **`NRML`, `CNC`, `MTF`, `BTST`, and overnight carry execution paths are explicitly DISABLED / OUT-OF-SCOPE** for automated trading (read-only broker holdings remain inspectable strictly for reconciliation if manually held).
  - **Exact Short Margin Enforcement (`short_margin_audit_logs`, `m0024`):**
    - *Cash EQ Short (`Zerodha MIS`):* `margin = max(VaR + ELM, 20%)` (`<= 5×` SEBI Peak Margin), broker-approved MIS-shortable non-PCA/T2T/ASM/GSM equities only, hard flat inside `15:05–15:10 IST` (by `15:10:00 IST` avoids `~20%` NSE short-delivery auction penalty).
    - *F&O Short Fut/Opt (`Dhan MIS`):* `100% SPAN + ELM` upfront (zero peak-margin intraday discount), **`+2%` extra ELM on all short options on expiry day**, **zero calendar-spread margin relief on expiry day** for **BOTH** index and single-stock derivatives, `50:50` cash/collateral check, mandatory **Hedge-Leg-First** sequencing (`BUY` hedge confirmed before `SELL` short leg; reverse on exit), `enforced_margin = max(local_span_elm, live_broker_margin_api)`.
    - *MCX Commodity Short (`Fyers MIS`):* `100% SPAN + ELM + Delivery Tender Period Margins` (`~9–10%` Bullion `GOLDM/SILVERM`, `~25–33%` Energy `CRUDEOILM/NATURALGAS`), zero tender-period contracts (`>= 5` trading days prior), `enforced_margin = max(local_span, fyers_margin_api)`.
  - **`08:45 IST` Pre-Market Per-Broker Risk Derivation (`premarket_broker_risk_plans`, `RACE-25`):** Independent live funds/collateral/margin fetch per broker (`Zerodha`, `Dhan`, `Fyers`) computing immutable `usable_5050_margin`, `mtm_shock_buffer` (`15%`), `allocatable_margin`, `daily_max_loss` (% of live broker equity), `per_trade_risk_budget`, and `short_margin_haircut`. Fails closed (`0` live entries) if **any** broker's fetch fails.
  - *Precision:* All prices use `Price(i64)` (`₹1.00 = 10_000`), all monetary margins/charges use `Paise(i64)` (`₹1.00 = 100`), intermediates use `i128` to eliminate overflow.

- **`FR-C03-02` — Local NSE/BSE/MCX SPAN 16-Scenario Risk-Array & Exposure Engine:**
  - *Inputs:* Official daily/intraday NSE/BSE/MCX SPAN parameter file (`.spn` XML/ZIP ingested via C11/C13 into C10/C03 snapshot), current signed portfolio quantities `qty_i` (positive = long, negative = short), live `TickL5` option premiums, and C10 exposure rates `as_of(ts)`.
  - *Processing Logic (per Combined Commodity `CC`):*
    - Each contract `i` carries a 16-element per-unit Risk Array `ra_i[1..16]` (in `Paise(i64)`, where positive = loss for 1 long unit across the 16 price/volatility shock scenarios, including Scenarios 15–16 extreme moves already scaled by exchange 35% coverage factor).
    - **Scanning Risk:** `ScanningRisk = max(0, max_{s=1..16}( sum_{i in CC} qty_i * ra_i[s] ))`
    - **Inter-Month Spread Charge:** Pair offsetting net deltas across distinct expiry tiers `(t1, t2)` inside `CC`: `InterMonthSpread = sum_{(t1,t2)} matched_delta(t1, t2) * spread_rate(t1, t2)`.
    - **Inter-Commodity Spread Credit:** `InterCommodityCredit` applied only when explicitly enabled in C10 SPAN circular (`0` by default for conservative single-commodity safety).
    - **Short Option Minimum (SOM):** `ShortOptionMin = sum_{i: opt && qty_i < 0} abs(qty_i) * som_rate_per_unit(CC)`.
    - **Net Option Value (NOV):** `NOV = sum_{i: opt} qty_i * option_ltp_paise_i` (long options pay upfront premium -> positive NOV credit; short options receive premium -> negative NOV debit).
    - **Total SPAN Margin:** `TotalSpan = max(0, max(ScanningRisk + InterMonthSpread - InterCommodityCredit, ShortOptionMin) - NOV)`.
    - **Exposure Margin:** `0` for long options (`qty > 0`); for futures and short options: `ExposureMargin = sum_{i} round(abs(qty_i) * underlying_spot_paise * exposure_rate_bps(CC, as_of) / 10_000)` (e.g., `200 bps` = 2% for index F&O, `>= 350 bps` = 3.5% for stock F&O, with `1/3` rate on matched futures calendar spreads).
    - **Total Margin:** **`TotalMargin = TotalSpan + ExposureMargin + DeliveryMargin`**.
  - *Incremental (Marginal) Margin Algorithm:*
    - Given effective portfolio `P_eff` (open positions + worst-case open working orders) and candidate order/basket `Delta`:
      - `M_before = TotalMargin(P_eff)`
      - `M_after = TotalMargin(P_eff + Delta)`
      - `M_delta = M_after - M_before` (negative when adding a protective hedge or closing a short leg).
    - Also enforce **Upfront Long-Option Cash Rule:** `option_buy_premium_paise = sum_{buy_opt in Delta} qty * limit_price_paise` MUST be funded strictly from `cash_available`, never pledged collateral.
    - Also enforce **Hedge-Close Guard:** If `Delta` closes a long option while short options remain open in the same `CC` and `M_after > total_usable_margin`, reject immediately with `RiskRejectCode::HedgeCloseViolatesMargin`.

- **`FR-C03-03` — Zero Assumed Live Capital (`LiveBrokerAccountState`), Margin Sync & SEBI 50:50 Cash-Collateral Enforcement:**
  - *No Static Live Capital Assumption:* Static `deployable_capital_paise` is **removed** from live RMS/OMS decisioning (`backtest_initial_capital_paise` is strictly for offline backtests, plus an optional `optional_max_deploy_cap_paise` ceiling). Live RMS reads **authoritative `LiveBrokerAccountState`** fetched directly from the 3 segment-locked brokers (`Dhan = 1` NFO/BFO, `Zerodha = 2` NSE/BSE Cash EQ, `Fyers = 3` MCX COM): `available_cash_paise`, `collateral_margin_paise`, `utilized_margin_paise`, `free_margin_paise`, `live_positions[]`, `live_holdings[]`, and `fetched_at_ns`.
  - *Freshness & Fail-Closed SLA:* Refreshed at boot (`08:45 IST`), polled every `rms.broker_sync_interval_secs` (`15 s`, `TTL <= 30 s`), and fetched synchronously (`<= 5 s` freshness) before **every** `OrderIntent::Opening` / `OrderIntent::ScaleIn`. Any state older than `> 30 s` fails closed with **`BlockReason::StaleBrokerCapital`** (`RiskRejectCode::StaleBrokerCapital = 503`).
  - *Inputs:* C01 live `LiveBrokerAccountState`, local SPAN estimate, and operator cash-ratio override (only if a broker merges cash and collateral fields).
  - *50:50 Cash-Collateral Formulas:*
    - `effective_collateral = min(pledged_collateral, cash_available)`
    - `total_usable_margin = cash_available + effective_collateral`
    - `required_cash_half = (overnight_margin + 1) / 2` (exact integer ceiling of `0.5 * overnight_margin`)
    - **`cash_shortfall = max(0, required_cash_half - cash_available)`**
    - `cash_ratio_bps = if overnight_margin > 0 { (cash_available * 10_000) / overnight_margin } else { 10_000 }`
    - Daily delayed-payment interest warning: `daily_interest_paise = (cash_shortfall * rms_shortfall_interest_bps) / (10_000 * 365)` (default `1800 bps` = 18% p.a.).
  - *Dual-Truth Rule:* In `Live` mode, always enforce `effective_used_margin = max(local_total_margin, broker_used_margin)`. If `|local - broker| / max(1, broker) > rms.span_drift_alert_bps` (`500 bps` = 5%), emit a C12 P2 drift alert.

- **`FR-C03-04` — SEBI 4-Snapshot Intraday Peak-Margin Simulation (Backtest & Paper):**
  - *Inputs:* C09 seeded `ChaCha8Rng` stream (`stream_id = 2`, `rng_rms_peak`), trading session calendar from C10, and intraday portfolio margin state.
  - *Processing Logic:* At each trading day open in Backtest/Paper, sample 4 deterministic snapshot timestamps — one uniformly inside each official exchange window:
    - NSE/BSE: `[09:15..11:00)`, `[11:00..12:30)`, `[12:30..14:00)`, `[14:00..15:30)` IST.
    - MCX: `[09:00..12:30)`, `[12:30..16:00)`, `[16:00..19:30)`, `[19:30..close)` IST.
  - At each snapshot `k in 1..4`, record `peak_k = TotalMargin(positions_at_t_k)`. Set `daily_peak_margin = max_{k=1..4}(peak_k)`.
  - If `shortfall = max(0, peak_k - available_margin_k) > 0`: compute SEBI penalty slab (`50 bps` if `shortfall < ₹1,00,000` AND `shortfall < 10%` of required margin; `100 bps` if `>= ₹1,00,000` OR `>= 10%`; `500 bps` if `> 3` consecutive days or `> 5` instances in calendar month), deduct penalty if `rms.sim.deduct_peak_penalty == true`, and record breach in tearsheet.

- **`FR-C03-05` — Portfolio Greeks & `7×3` Spot×IV Black-76 Stress Matrix:**
  - *Inputs:* Active positions across all legs, current underlying futures/spot prices, live Black-76 IVs (`tf-black76`).
  - *Processing Logic:*
    - Aggregate net portfolio `Delta` (rupee-delta), `Gamma`, `Vega` (per +1% IV), and `Theta` (per calendar day) per underlying and globally.
    - Evaluate exact **`7×3` Spot×IV Stress Grid**:
      - 7 Spot shocks: `[-1000, -500, -200, 0, +200, +500, +1000]` bps (`-10%, -5%, -2%, 0%, +2%, +5%, +10%`).
      - 3 Relative IV shocks: `[-2000, 0, +2000]` bps (`-20%, 0%, +20%`, with `iv_shocked = max(0.01, iv * (1 + shock_bps / 10_000))`).
      - For each cell `(r, c)`, compute `pnl_grid[r][c] = sum_i qty_i * (reprice_black76_paise(i, spot_r, iv_c) - current_price_paise(i))`.
      - `worst_case_paise = min_{r in 0..7, c in 0..3} pnl_grid[r][c]`.
    - Reject proposed orders whose post-trade `-worst_case_paise` exceeds `profile.max_tail_stress_loss_paise` (`RiskRejectCode::TailStressLimitExceeded`).

- **`FR-C03-06` — Indian F&O Regulatory Guards (MWPL Ban, Physical Delivery Ramp, ITM Expiry STT Trap, Fat-Finger Collar):**
  - **MWPL F&O Ban Guard:** Query `c10.is_fno_banned(underlying, as_of)`. If banned, reject ANY `OrderIntent::Opening` or `OrderIntent::ScaleIn` order that increases `abs(net_qty)` (`RiskRejectCode::FnoBanNewEntryBlocked`); strictly allow `OrderIntent::RiskReducing` and `OrderIntent::EmergencyFlatten` exits (`abs(net_qty + delta) < abs(net_qty)`).
  - **Physical Delivery Margin Ramp (Single-Stock F&O Expiry Week):** Configurable via C10, defaulting to exact schedule on contract notional `abs(qty) * strike_or_spot`:
    - **`T-4`: `10%` (`1000 bps`)**
    - **`T-3`: `25%` (`2500 bps`)**
    - **`T-2`: `45%` (`4500 bps`)** (emit C12 P1 warning at `09:30 IST`)
    - **`T-1`: `70%` (`7000 bps`)** (mandatory auto-square-off at `rms.phys_delivery.cutoff_ist`, default `14:30 IST` if enabled)
    - **`T-0` (Expiry Day): `100%` (`10000 bps`)** (hard block on new stock F&O entries; immediate flatten if open ITM/near-ATM within `±200 bps` of spot).
  - **ITM Option Expiry STT Trap Guard:** Automated `MIS` expiry-day positions hard-flat inside **`15:00–15:05 IST`** (`ARCH-14`). At `15:00 IST` on expiry day, scan all long ITM options (`intrinsic_value > 0`). Compute projected exercise STT (`0.125%` of intrinsic value — or full contract value for pre-2019 historical backtests via C10). Fire C12 P0 alert immediately and run defensive backstop auto-close before `rms.expiry_itm_autoclose_ist` (`15:25 IST`) for any residual/manual external ITM lot when `rms.expiry_itm_autoclose_enabled == true`.
  - **Fat-Finger Price Collar & Freeze Qty Guard:** Reject any `LIMIT` order with `|limit_price - l5_mid| * 10_000 / l5_mid > collar_bps` (default `300 bps` = 3% for EQ/FUT, `1500 bps` = 15% for low-priced options `>= ₹10`, `3000 bps` for options `< ₹10`). Reject any raw unsliced order exceeding C10 `freeze_qty`.

- **`FR-C03-07` — Hierarchical 5-Level Pre-Trade Gate & Intraday Risk Escalation:**
  - *Pipeline Position:* Executes at Stage 9 (`< 20 µs`) inside [C09 Kernel](C09_unified_deterministic_kernel.md) (`C19 < 10 ns -> C10 -> C02(In) -> C04 -> C06 -> C05 -> C07 -> C16 < 5 µs -> C03 < 20 µs -> C18 < 200 ns -> C02(Out) -> C08`), evaluating every candidate order tagged with canonical `OrderIntent::{Opening, ScaleIn, RiskReducing, EmergencyFlatten}`. Also exports baseline exchange/broker limits (`P_C03`) into C16's `Strictest-Wins` pre-compiler and live `broker_cash_headroom_pct` + incremental SPAN + `7×3` stress impact into C18 Promotion Dossiers.
  - **Full SEBI Compliance Pre-Trade Checklist (All 13 Mandatory Checks):**
    1. **SEBI 50:50 Cash-Collateral Rule** (`cash_available >= ceil(0.5 * overnight_margin)`).
    2. **4-Snapshot Peak Margin `<= 85%`** (intraday utilization ceiling preventing 50/100/500 bps slabs).
    3. **Hedge-First Basket Ordering** (long protective legs confirmed filled before short legs; standalone hedge close blocked by `HedgeCloseViolatesMargin`).
    4. **Freeze-Qty Slicing** (child orders strictly `<= C10 freeze_qty` and lot-aligned).
    5. **100% Cash Option-Buy** (long option premium funded exclusively from `available_cash_paise`, never pledged collateral).
    6. **Live CNC Holdings Verification** (verifies `live_holdings[]` from `LiveBrokerAccountState` before EQ delivery sells, preventing short-delivery auction penalties on Zerodha Cash EQ).
    7. **MWPL `>= 95%` F&O Ban** (blocks `Opening`/`ScaleIn` on banned symbols; permits `RiskReducing`/`EmergencyFlatten`).
    8. **Physical-Delivery Ramp** (`T-4..T-0` single-stock `10% -> 100%` + MCX `T-5..T-2` tender ramp).
    9. **Exchange Price Bands & Circuits** (fat-finger price collar + lower/upper circuit lock checks).
    10. **STP Self-Trade Netting** (internal C02 virtual netting preventing self-trade wash rejections; `₹0` charge when `is_virtual_netting = true`).
    11. **Static IP + SEBI AlgoID** (enforced on C01 outbound egress Envoy proxy and broker order headers).
    12. **SEBI `OTR 35:1` Hard Brake & Mandatory Collared `MPP` Compliance** (verifies zero blind `MARKET` orders and checks `oms_otr_and_slippage_guards` — including exact options `±40%` LTP or `±₹20` exemption tracking — blocking new `Opening`/`ScaleIn`/non-emergency `MODIFY` at `>= 35.0` while preserving `RiskReducing`/`EmergencyFlatten`; see [SUB-C02-C05-C17-EXEC-RL](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)).
    13. **NTP Clock-Skew Guard** (`> 250 ms` emits `P1` warning + `FLAG_CLOCK_SKEW`; `> 1,000 ms` hard-blocks new live entries until clock converges `< 200 ms`).
    - *Storage Note:* All permanent C03 risk/margin metadata participates in Ultra-Lean Storage v2 (**`ADR-C13-06`: `~14 GB/yr`**, `< 120 MB/yr` permanent PG records; reduced from `~20 GB/yr`).
  - *5-Level Evaluation Order (`< 20 µs` total):*
    1. **Level 1 (Global Portfolio):** Total utilization %, global tail stress loss, global daily MTM loss.
    2. **Level 2 (Broker Account):** Broker available cash, 50:50 collateral ratio, `max(local, broker)` SPAN utilization.
    3. **Level 3 (Strategy Profile):** Strategy margin cap, allowed product/direction profile (`LONG_ONLY`, `HEDGED_SPREAD_ONLY`, `NAKED_SHORT_ALLOWED`, `LONG_SHORT_PAIR`).
    4. **Level 4 (Underlying / Index):** F&O ban status, physical delivery ramp, per-underlying Delta/Vega/Gamma caps.
    5. **Level 5 (Single Order):** Lot multiple, freeze qty, fat-finger price collar, max single-order notional.
  - *`OrderIntent` Gate Behavior:* Under `EntryBlocked`, `OrderIntent::Opening` and `OrderIntent::ScaleIn` reject (`EscalationEntryBlocked`), whereas `OrderIntent::RiskReducing` (subject to hedge-close guard) and `OrderIntent::EmergencyFlatten` (C19 hedge-safe unwind) remain permitted.
  - *Intraday Escalation Hysteresis:*
    - `Normal -> Warning`: utilization `>= 75%` OR daily loss `>= 70%` of hard cap OR `cash_shortfall > 0`.
    - `Warning -> Normal`: utilization `<= 68%` AND daily loss `<= 60%` AND `cash_shortfall == 0` (prevents alert flapping!).
    - `Warning -> EntryBlocked`: utilization `>= 90%` OR daily loss `>= 85%` OR tail stress breach.
    - `EntryBlocked -> AutoFlatten`: utilization `>= 98%` OR daily loss `>= 100%` -> invokes [C19](C19_failsafe_kill_switch.md) `FLATTEN_ALL` (hedge-safe).

- **`FR-C03-08` — Exact Date-Versioned Indian Statutory Charges & Rounding Engine:**
  - *Inputs:* Executed fill (`exchange`, `segment`, `instrument_type`, `product`, `side`, `qty`, `fill_price: Price`, `is_virtual_netting: bool`, `is_option_exercise: bool`, `settlement_price: Option<Price>`, `broker_id`, `ts_ns`), plus C10 `FeeSchedule::as_of(ts_ns)`.
  - *SEBI STP Virtual Internal Netting Exemption (`is_virtual_netting == true`):* When C02 marks `oms_fills.is_virtual_netting = true` (zero-exchange internal strategy transfer), `ChargeEngine` short-circuits immediately and returns `ChargeBreakdown::ZERO` (**`₹0` brokerage, STT/CTT, exchange txn, SEBI fee, IPFT, stamp duty, and GST**); [C08](C08_decision_ledger_post_exit_rl.md) live tax export (`tf.ledger.tax.live_fills`) and [C21](C21_indian_itr_tax_accounting.md) strictly filter `is_virtual_netting = false`.
  - *Exact Formula & Rounding Order (all integer `i128` intermediates -> `Paise(i64)` outputs, half-up `(num + den/2) / den`):*
    - `turnover_paise = ((qty as i128) * (fill_price.0 as i128) + 50) / 100`
    1. **Brokerage (`brokerage_paise`):** Per broker plan in C10:
       - Flat F&O / Intraday plan (Dhan/Zerodha/Fyers default): `min(flat_cap_paise, round_bps(turnover_paise, pct_bps))` (e.g., flat `2000 paise` = `₹20` per broker order; for EQ Delivery CNC `0 paise` on zero-brokerage plans or `min(2000, 10 bps)`). Flat per-order brokerage is booked on the first fill of a `broker_order_id` (`0` on subsequent partial fills of the same `broker_order_id`) so contract-note totals match to the exact paisa.
    2. **STT / CTT (`stt_ctt_paise`)** (bi-temporal C10 historical + **Union Budget 2026 effective `2026-04-01`** rates; exact dates resolved via `FeeSchedule::as_of(ts_ns)`):
       - **EQ Delivery (`CNC`, read-only/manual recon only — disabled for automated entries):** BUY `1000 ppm` (`0.10%`) AND SELL `1000 ppm` (`0.10%`) of turnover.
       - **EQ Intraday (`MIS`):** SELL only `250 ppm` (`0.025%`) of turnover (`0` BUY).
       - **Futures (`NFO/BFO FUT`):** SELL only **`500 ppm` (`0.05%`)** post-`2026-04-01` Budget 2026 (`200 ppm` / `0.02%` for `2024-10-01..2026-03-31`; `125 ppm` / `0.0125%` for `2023-04-01..2024-09-30`; `100 ppm` / `0.01%` prior to `2023-04-01`).
       - **Options (`NFO/BFO CE/PE` trade):** SELL only **`1500 ppm` (`0.15%`)** of option premium post-`2026-04-01` Budget 2026 (`1000 ppm` / `0.10%` for `2024-10-01..2026-03-31`; `625 ppm` / `0.0625%` for `2023-04-01..2024-09-30`; `500 ppm` / `0.05%` prior to `2023-04-01`).
       - **ITM Option Exercise (`is_option_exercise == true`, BUYER exercised):** **`1250 ppm` (`0.125%`) of Intrinsic Value** `qty * max(0, sign * (settlement_price - strike))` (for historical pre-`2019-09-01` dates, C10 flag `stt_exercise_base = CONTRACT_VALUE` automatically switches base to `qty * settlement_price`).
       - **MCX Commodities (`CTT`):** SELL only `100 ppm` (`0.01%`) non-agri futures (`0` agri), SELL only `500 ppm` (`0.05%`) commodity options, and **`100 ppm` (`0.01%`)** on exercised options.
       - Contract-note rupee rounding: store exact paise per fill AND compute statutory nearest-rupee (`100 paise`) aggregate rounding on EOD contract-note reconciliation (`((sum_stt_paise + 50) / 100) * 100`).
    3. **Exchange Transaction Fee (`exchange_txn_paise`):** `round_ppm(turnover_paise, exch_txn_ppm)` (True-to-Label flat slabs: NSE CM `29.7 ppm`, NSE FUT `17.3 ppm`, NSE OPT `350.3 ppm`, BSE OPT `325.0 ppm`, **MCX FUT `21.0 ppm` (`₹2.10/L`)**, **MCX OPT `418.0 ppm` (`₹41.80/L`)** — exact date-versioned C10 rows).
    4. **SEBI Turnover Fee (`sebi_fee_paise`):** `round_ppm(turnover_paise, 1.0)` (`₹10 per crore = 1 ppm`; MCX agri `0.05 ppm`).
    5. **IPFT (`ipft_paise`):** NSE only — `1.0 ppm` (`₹10/cr`) CM/FUT, `5.0 ppm` (`₹50/cr`) OPT premium; `0` on BSE/MCX.
    6. **Stamp Duty (`stamp_duty_paise`, BUY side ONLY):** EQ Delivery `150 ppm` (`0.015%`), EQ Intraday `30 ppm` (`0.003%`), Futures `20 ppm` (`0.002%`), Options `30 ppm` (`0.003%` of premium), MCX Futures `20 ppm`, MCX Options `30 ppm`.
    7. **GST (`gst_paise` at exact `18%` = `1800 bps`):**
       - **`gst_base_paise = brokerage_paise + exchange_txn_paise + sebi_fee_paise + ipft_paise`** (STT/CTT and Stamp Duty are legally excluded from GST!).
       - **`gst_paise = (gst_base_paise * 1800 + 5000) / 10_000`**.
    8. **Total Charges:** `total_paise = brokerage_paise + stt_ctt_paise + exchange_txn_paise + sebi_fee_paise + ipft_paise + stamp_duty_paise + gst_paise`.

### 2.2 Non-Functional Requirements & SLA Table (`NFR-C03-*`)
| ID | Metric | Target SLA | Measurement / Gate |
|---|---|---|---|
| `NFR-C03-01` | 5-level pre-trade hard gate latency | `< 20 µs` p99, `< 40 µs` p99.9 | Criterion benchmark |
| `NFR-C03-02` | Local SPAN + Exposure full portfolio recalc (100 legs) | `< 100 µs` p99 | Criterion benchmark |
| `NFR-C03-03` | `7×3` Spot×IV Black-76 stress matrix (100 legs) | `< 100 µs` p99 (CPU) / `< 15 µs` (Metal via C15) | Criterion benchmark |
| `NFR-C03-04` | Local SPAN vs live broker reported margin drift | `<= 5.0%` median | Live reconciliation telemetry |
| `NFR-C03-05` | Statutory charges accuracy vs broker contract notes | `<= ±5 paise` (`±₹0.05`) across all segments | Golden contract-note test suite |
| `NFR-C03-06` | Hot-path heap allocations per pre-trade gate check | `0` allocations | `dhat` allocation gate |

### 2.3 Configuration & Tuning Reference
| Exact Key Name | Type | Default | Unit | Valid Range | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `rms.margin.warn_util_bps` | `u16` | `7500` | bps (`75%`) | `[4000..9500]` | Triggers `Normal -> Warning`; must be `< block_util_bps`. |
| `rms.margin.warn_clear_hysteresis_bps` | `u16` | `700` | bps (`7%`) | `[100..2000]` | Must drop below `warn_util_bps - hysteresis` (`68%`) to clear Warning. |
| `rms.margin.block_util_bps` | `u16` | `9000` | bps (`90%`) | `[6000..9800]` | Triggers `EntryBlocked`; rejects all margin-increasing orders. |
| `rms.margin.flatten_util_bps` | `u16` | `9800` | bps (`98%`) | `[8500..10000]` | Invokes C19 `FLATTEN_ALL` (hedge-safe). |
| `rms.mtm.warn_loss_pct` | `u8` | `70` | % of daily cap | `[30..95]` | Triggers `Warning` + C12 P1 alert. |
| `rms.mtm.block_loss_pct` | `u8` | `85` | % of daily cap | `[50..99]` | Triggers `EntryBlocked`. |
| `rms.span.stale_fallback_buffer_bps` | `u16` | `1500` | bps (`+15%`) | `[500..5000]` | Applied to prior day's SPAN if morning SPAN download fails. |
| `rms.span.max_stale_trading_days` | `u8` | `2` | days | `[1..5]` | If SPAN file older than `2` trading days, block all new F&O entries + P0 alert. |
| `rms.span.drift_alert_bps` | `u16` | `500` | bps (`5%`) | `[100..2000]` | Fires C12 P2 alert when `|local - broker| > 5%`; always trusts `max(local, broker)`. |
| `rms.broker_sync.interval_secs` | `u64` | `15` | secs | `[5..120]` | Broker margin REST sync cadence during market hours. |
| `rms.broker_sync.anomaly_jump_bps` | `u16` | `5000` | bps (`50%`) | `[2000..9000]` | Ignores single anomalous reading jumping `> 50%` without fills; P1 alert after `3` consecutive anomalies. |
| `rms.collateral.shortfall_interest_bps` | `u16` | `1800` | bps p.a. (`18%`) | `[600..3600]` | Used to compute daily cash-shortfall interest warning under 50:50 rule. |
| `rms.collar.eq_fut_bps` | `u16` | `300` | bps (`3%`) | `[50..1500]` | Max limit-price distance from L5 mid for EQ and Futures. |
| `rms.collar.opt_normal_bps` | `u16` | `1500` | bps (`15%`) | `[200..5000]` | Max limit-price distance for options with L5 mid `>= ₹10.00` (`100_000`). |
| `rms.collar.opt_penny_bps` | `u16` | `3000` | bps (`30%`) | `[500..10000]` | Max limit-price distance for options with L5 mid `< ₹10.00`. |
| `rms.phys_delivery.near_atm_band_bps` | `u16` | `200` | bps (`±2%`) | `[50..1000]` | Single-stock options within `±2%` of spot treated as delivery-risky in expiry week. |
| `rms.phys_delivery.autoclose_cutoff_ist` | `string` | `"T-1 14:30"` | IST | `T-3..T-0 09:30..15:20` | Mandatory auto-square-off deadline for physical-delivery ITM stock options. |
| `rms.expiry_itm.alert_time_ist` | `string` | `"15:00"` | IST | `14:00..15:20` | Expiry-day scan alerting P0 on long ITM option exercise STT trap. |
| `rms.expiry_itm.autoclose_time_ist` | `string` | `"15:25"` | IST | `15:05..15:28` | Defensive backstop auto-close for any residual/manual external long ITM option (automated `MIS` expiry positions hard-flat in `15:00–15:05 IST`). |
| `rms.sim.deduct_peak_penalty` | `bool` | `true` | flag | `true\|false` | Deducts simulated SEBI 4-snapshot peak-margin penalty from backtest PnL. |

---

## 3. Out of Scope

| Excluded Responsibility | Owning Component | Architectural Boundary Rationale |
|---|---|---|
| Personal capital caps, loss-streak cool-offs, trading windows, anti-tilt locks | [C16 User Constraints](C16_user_constraints_policy_engine.md) | C03 enforces exchange/regulatory/margin risk; C16 enforces operator personal discipline rules. |
| Order splitting, hedge-first sequencing, STP netting, L5 simulation | [C02 OMS & L5 Sim](C02_oms_l5_simulator.md) | C02 orchestrates orders and calls C03 for pre-trade validation and fill charges. |
| Storing bi-temporal fee circulars, F&O ban lists, lot sizes, and holiday calendars | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | C10 is the time-versioned ledger; C03 consumes immutable C10 `as_of(ts)` snapshots. |
| Fetching raw NSE/BSE/MCX SPAN ZIP/XML files from exchange URLs | [C13 Data Pipeline](C13_medallion_data_pipeline.md) & [C11 Jobs](C11_resumable_job_workflow_engine.md) | C13/C11 land verified raw blobs; C03 parses and evaluates SPAN math. |
| Annual ITR FIFO Schedule CG/112A, Spec/Non-Spec BP, ICAI 44AB audit, Advance Tax | [C21 Tax Engine](C21_indian_itr_tax_accounting.md) | C21 aggregates C03 `ChargeBreakdown` rows across the Indian Financial Year. |
| Lock-free `AtomicBool` kill latch & independent Dead-Man's Watchdog | [C19 Kill Switch](C19_failsafe_kill_switch.md) | C03 triggers C19 `FLATTEN_ALL` upon hard escalation; C19 executes emergency isolation. |

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Explicit Precondition | Startup / Runtime Verification Mechanism | Exact Fallback / Action if Violated |
|---|---|---|---|
| `PRE-C03-01` | Valid SPAN risk parameter file exists for the current trading date (or prior trading day). | Startup verifies `rms_span_files` SHA-256 hash and `effective_date` against C10 trading calendar. | If today's file is missing (`<= 1` day stale), load prior day's SPAN with `+15%` (`1500 bps`) conservative buffer + P1 alert; if `> 2` trading days stale, block all new F&O entries + P0 alert. |
| `PRE-C03-02` | Broker margin API cleanly separates cash vs pledged non-cash collateral. | Checked against `C01::BrokerCapabilities::splits_cash_collateral` at account registration. | If broker merges fields, require explicit `rms.broker_cash_ratio_override_bps` (default conservative `5000 bps` = 50% cash) and fire P1 warning if unconfigured. |
| `PRE-C03-03` | C10 fee schedule has non-overlapping, gap-free effective rows for every `(exchange, segment, side)` on `trade_ts`. | Checked on `ChargeEngine::compute(as_of)` lookup. | Reject live order (`RiskRejectCode::MissingFeeSchedule`) or abort backtest run immediately; never silently use `0` charges. |
| `PRE-C03-04` | Every option leg has a valid positive Black-76 IV (`0.01 <= iv <= 5.00`) for `7×3` stress computation. | Checked before building `StressMatrix`. | Fall back to underlying ATM IV or previous valid IV snapshot (`stale_iv_flag = true`) and clamp to `[0.01..5.00]`; fire P2 warning. |
| `PRE-C03-05` | Broker margin REST responses are sane and non-corrupt. | Anomaly guard compares live response against prior snapshot and recent fills (`> 50%` unexplained jump). | Discard single corrupt reading; retain last valid snapshot + `max(local_span, last_valid)`; fire P1 alert if `3` consecutive polls fail. |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All v1 functional requirements (`FR-C03-01` through `FR-C03-08`), the complete 16-scenario SPAN + Exposure + Delivery margin formulas, marginal/incremental margin and hedge-close guard, SEBI 50:50 cash-collateral math, 4-snapshot intraday peak-margin backtest simulation, `7×3` Spot×IV Black-76 stress matrix, physical delivery ramp schedule, and segment-by-segment Indian statutory charges + 18% GST base are **100% specified with zero omissions**.

### 5.2 Full v1 Scope Confirmation (Zero Deferrals)
All Indian RMS, 16-scenario SPAN + Exposure + Delivery margin formulas, dual-truth `LiveBrokerAccountState` (`<= 5 s` sync / `> 30 s` `StaleBrokerCapital`), SEBI 50:50 collateral, 4-snapshot peak margin, `7×3` Spot×IV stress, MWPL ban, physical delivery & MCX tender ramps, ITM STT trap, **SEBI `OTR 35:1` hard brake**, **mandatory collared `MPP` check**, and exact `i128 -> Paise(i64)` statutory charges are **100% in v1 scope with zero deferrals**. `SpanPortfolioCalculator` and `Paise(i64)` preserve clean interfaces for future clearing-corporation credits without altering v1 guarantees.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crate & Module Layout
```text
crates/tf-rms/
├── Cargo.toml                  # Zero tokio/sqlx/reqwest deps; pure deterministic crate
├── src/
│   ├── lib.rs                  # Public facade: RmsEngine, RiskDecision
│   ├── span/
│   │   ├── parser.rs           # NSE/BSE/MCX .spn XML/ZIP parser -> compact SpanTable
│   │   ├── calculator.rs       # 16-scenario ScanningRisk, InterMonth, SOM, NOV, Exposure
│   │   └── incremental.rs      # Marginal delta margin + hedge-close guard + option cash rule
│   ├── collateral.rs           # SEBI 50:50 cash-collateral math & dual-truth broker sync
│   ├── peak_margin.rs          # Deterministic 4-snapshot SEBI intraday peak-margin simulator
│   ├── stress.rs               # 7x3 Spot x IV Black-76 stress matrix & portfolio Greeks
│   ├── guards.rs               # MWPL ban, physical delivery ramp, ITM STT trap, price collar
│   ├── gate.rs                 # 5-level hierarchical pre-trade hard gate (<20us)
│   ├── escalation.rs           # Intraday risk escalation FSM with hysteresis
│   └── charges.rs              # Exact i128->Paise Indian statutory charges & 18% GST engine
```

### 6.2 Core Rust Structs, Enums & Traits (Types, Units & Invariants)
- **Canonical Shared Types (`tf-core`):** Fixed-point `Price(i64)` (`₹1.00 = 10_000`, `₹0.05 = 500`, `₹0.01 = 100`); monetary totals `Paise(i64)` (`₹1.00 = 100`); canonical `InstrumentId` `{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}` interned to `InstrumentKey(u64)`; `TickL5` (`#[repr(C, align(128))]`); `Provenance` (`LIVE_REAL = 1`, `HIST_REAL = 2`, `BACKFILL_SYNTH = 3`, `FULL_SYNTH = 4`); `BrokerId` (`Dhan = 1` [NFO/BFO], `Zerodha = 2` [NSE/BSE Cash EQ], `Fyers = 3` [MCX COM], `Sim = 255`); canonical `OrderIntent` (`Opening = 0`, `ScaleIn = 1`, `RiskReducing = 2`, `EmergencyFlatten = 3`).

```rust
/// Authoritative live broker account snapshot replacing static deployable_capital_paise.
/// Fetched at 08:45 IST boot, every 15s (TTL <= 30s), and synchronously (<= 5s) before Opening/ScaleIn.
#[derive(Clone, Debug)]
pub struct LiveBrokerAccountState {
    pub broker_id: BrokerId,               // Dhan=1, Zerodha=2, Fyers=3
    pub available_cash_paise: Paise,
    pub collateral_margin_paise: Paise,
    pub utilized_margin_paise: Paise,
    pub free_margin_paise: Paise,
    pub live_positions: Vec<BrokerPosition>,
    pub live_holdings: Vec<BrokerHolding>, // Required for Zerodha EQ CNC short-delivery guard
    pub fetched_at_ns: i64,                // > 30s stale -> BlockReason::StaleBrokerCapital
}
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum OrderIntent { Opening = 0, ScaleIn = 1, RiskReducing = 2, EmergencyFlatten = 3 }

/// Immutable SPAN + Exposure snapshot passed into C09::Kernel::new() and hot-reloaded on tf.risk.span.updated.
#[derive(Clone, Debug)]
pub struct SpanSnapshot {
    pub effective_date_yyyymmdd: u32,
    pub session_slot: u8,                  // 0=BEGIN_DAY, 1..5=INTRA_1..5, 6=EOD
    pub sha256: [u8; 32],
    pub risk_arrays: BTreeMap<InstrumentKey, SpanRiskArray>,
}

/// Exchange/broker baseline policy (P_C03) supplied to C16 Strictest-Wins pre-compiler.
#[derive(Clone, Debug)]
pub struct RmsBaselinePolicy {
    pub broker_account_id: u16,
    pub max_usable_margin_paise: Paise,
    pub max_single_order_notional_paise: Paise,
    pub min_cash_ratio_bps: u16,           // SEBI 50:50 floor = 5000 bps
    pub banned_underlyings: BTreeSet<String>,
}

/// Live broker capital/margin/stress report supplied to C18 Promotion Dossiers (min_broker_cash_headroom_pct = 20%).
#[derive(Copy, Clone, Debug)]
pub struct DossierFitnessReport {
    pub broker_cash_headroom_pct_bps: u16, // Must be >= 2000 (20.00%) post-incremental margin & 50:50 rule
    pub incremental_span_paise: Paise,
    pub incremental_exposure_paise: Paise,
    pub stress_worst_case_paise: Paise,    // From 7x3 Spot x IV Black-76 stress matrix
    pub sebi_5050_compliant: bool,
}
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum RiskRejectCode {
    FnoBanNewEntryBlocked = 101,
    PhysicalDeliveryBlocked = 102,
    FatFingerPriceCollar = 103,
    ExceedsFreezeQty = 104,
    InsufficientMargin = 201,
    InsufficientCashForOptionBuy = 202,
    CashCollateralRatioBreach = 203,
    HedgeCloseViolatesMargin = 204,
    TailStressLimitExceeded = 301,
    GreeksCapExceeded = 302,
    ProfileDirectionForbidden = 401,
    EscalationEntryBlocked = 402,
    StaleSpanParameters = 501,
    MissingFeeSchedule = 502,
    StaleBrokerCapital = 503,              // LiveBrokerAccountState age > 30s (BlockReason::StaleBrokerCapital)
    InsufficientCncHoldings = 504,         // Live Zerodha EQ CNC holdings < sell qty (short-delivery auction guard)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RiskDecision {
    Allow { incremental_margin_paise: Paise, cash_required_paise: Paise },
    ReduceQty { max_allowed_qty: u32, reason: RiskRejectCode },
    Reject { code: RiskRejectCode, detail: &'static str },
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct SpanRiskArray {
    pub instrument_key: InstrumentKey,
    pub combined_commodity_id: u32,
    pub expiry_tier: u8,
    pub delta_1e4: i64,                    // Composite SPAN delta scaled by 10_000
    pub scenarios_paise: [i64; 16],        // Per-1-long-unit loss in Paise for scenarios 1..16
    pub som_per_unit_paise: i64,           // Short Option Minimum per 1 unit
}

#[derive(Copy, Clone, Debug, Default)]
pub struct MarginSnapshot {
    pub span_paise: Paise,
    pub exposure_paise: Paise,
    pub delivery_paise: Paise,
    pub total_margin_paise: Paise,         // span + exposure + delivery
    pub broker_reported_paise: Paise,
    pub effective_used_paise: Paise,       // max(total_margin, broker_reported) in Live
    pub cash_available_paise: Paise,
    pub pledged_collateral_paise: Paise,
    pub effective_collateral_paise: Paise, // min(pledged, cash_available)
    pub cash_shortfall_paise: Paise,       // max(0, ceil(0.5 * overnight) - cash_available)
    pub cash_ratio_bps: u16,
    pub utilization_bps: u16,
    pub peak_margin_paise: Paise,
    pub span_drift_bps: u16,
}

#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub struct ChargeBreakdown {
    pub brokerage_paise: Paise,
    pub stt_ctt_paise: Paise,
    pub exchange_txn_paise: Paise,
    pub sebi_fee_paise: Paise,
    pub ipft_paise: Paise,
    pub stamp_duty_paise: Paise,
    pub gst_paise: Paise,                  // 18% on (brokerage + exchange_txn + sebi_fee + ipft)
    pub total_paise: Paise,
}

#[derive(Copy, Clone, Debug)]
pub struct StressMatrix {
    pub spot_shocks_bps: [i16; 7],         // [-1000, -500, -200, 0, 200, 500, 1000]
    pub iv_shocks_bps: [i16; 3],           // [-2000, 0, 2000]
    pub pnl_grid_paise: [[i64; 3]; 7],     // Exact Paise PnL per scenario
    pub worst_case_paise: Paise,
    pub net_delta_paise: Paise,
    pub net_gamma_paise: Paise,
    pub net_vega_paise: Paise,
    pub net_theta_paise: Paise,
}
```

### 6.3 Storage, Cache & Messaging Contracts (PostgreSQL 17 DDL, Valkey Keys, NATS Subjects)
```sql
CREATE TABLE rms_span_files (
    span_file_id       UUID PRIMARY KEY,
    exchange           TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    effective_date     DATE NOT NULL,
    session_slot       TEXT NOT NULL CHECK (session_slot IN ('BEGIN_DAY', 'INTRA_1', 'INTRA_2', 'INTRA_3', 'INTRA_4', 'INTRA_5', 'EOD')),
    storage_uri        TEXT NOT NULL,
    sha256_hex         CHAR(64) NOT NULL,
    contract_count     INTEGER NOT NULL CHECK (contract_count > 0),
    ingested_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (exchange, effective_date, session_slot)
);

CREATE TABLE rms_limit_profiles (
    profile_id              UUID PRIMARY KEY,
    level                   TEXT NOT NULL CHECK (level IN ('GLOBAL', 'BROKER_ACCOUNT', 'STRATEGY', 'UNDERLYING', 'ORDER')),
    target_key              TEXT NOT NULL,
    direction_policy        TEXT NOT NULL CHECK (direction_policy IN ('LONG_ONLY', 'HEDGED_SPREAD_ONLY', 'NAKED_SHORT_ALLOWED', 'LONG_SHORT_PAIR')),
    max_margin_paise        BIGINT NOT NULL CHECK (max_margin_paise >= 0),
    max_daily_loss_paise    BIGINT NOT NULL CHECK (max_daily_loss_paise >= 0),
    max_tail_loss_paise     BIGINT NOT NULL CHECK (max_tail_loss_paise >= 0),
    max_abs_delta_paise     BIGINT NOT NULL CHECK (max_abs_delta_paise >= 0),
    max_abs_vega_paise      BIGINT NOT NULL CHECK (max_abs_vega_paise >= 0),
    max_order_notional_paise BIGINT NOT NULL CHECK (max_order_notional_paise > 0),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (level, target_key)
);

CREATE TABLE rms_broker_margin_snapshots (
    snapshot_id             BIGSERIAL PRIMARY KEY,
    broker_account_id       SMALLINT NOT NULL,
    ts_ns                   BIGINT NOT NULL,
    local_span_paise        BIGINT NOT NULL CHECK (local_span_paise >= 0),
    local_exposure_paise    BIGINT NOT NULL CHECK (local_exposure_paise >= 0),
    local_delivery_paise    BIGINT NOT NULL CHECK (local_delivery_paise >= 0),
    broker_used_paise       BIGINT NOT NULL CHECK (broker_used_paise >= 0),
    cash_available_paise    BIGINT NOT NULL,
    pledged_collat_paise    BIGINT NOT NULL CHECK (pledged_collat_paise >= 0),
    cash_shortfall_paise    BIGINT NOT NULL CHECK (cash_shortfall_paise >= 0),
    drift_bps               INTEGER NOT NULL CHECK (drift_bps >= 0),
    anomaly_discarded       BOOLEAN NOT NULL DEFAULT FALSE
);
CREATE INDEX idx_rms_margin_acct_ts ON rms_broker_margin_snapshots (broker_account_id, ts_ns DESC);

CREATE TABLE rms_risk_events (
    event_id           UUID PRIMARY KEY,
    mode               TEXT NOT NULL CHECK (mode IN ('LIVE', 'PAPER')),
    broker_account_id  SMALLINT NOT NULL,
    strategy_id        INTEGER,
    instrument_key     BIGINT,
    severity           TEXT NOT NULL CHECK (severity IN ('INFO', 'WARN', 'BLOCK', 'FLATTEN')),
    code               TEXT NOT NULL,
    detail_json        JSONB NOT NULL,
    ts_ns              BIGINT NOT NULL
);
CREATE INDEX idx_rms_risk_events_ts ON rms_risk_events (ts_ns DESC);
```

- **Valkey Keys (`tf:c03:*`):**
  - `tf:c03:margin:{broker_account_id}` — latest `MarginSnapshot` JSON (TTL `120s`, read by UI & API).
  - `tf:c03:stress:{broker_account_id}` — latest `7×3` `StressMatrix` + portfolio Greeks JSON (TTL `60s`).
  - `tf:c03:escalation:{broker_account_id}` — current escalation state (`NORMAL|WARNING|ENTRY_BLOCKED|AUTO_FLATTEN`).
- **NATS Subjects (`tf.risk.*`):**
  - `tf.risk.events` — published on every risk block, escalation change, 50:50 breach, SPAN drift `> 5%`, or expiry STT warning.
  - `tf.risk.span.updated` — emitted by `event-worker` when a new intraday/EOD SPAN parameter file is validated and ready for C09 kernel ingest.

### 6.4 Internal & OpenAPI 3.1 Interfaces
- **REST & Internal Interfaces (`api-gateway` & `crates/tf-rms`):**
  - `GET /api/v1/rms/accounts/{broker_account_id}/margin` — returns `MarginSnapshot`, 50:50 breakdown, daily interest estimate, and local-vs-broker drift.
  - `GET /api/v1/rms/accounts/{broker_account_id}/stress` — returns live `7×3` `StressMatrix` and per-underlying Greeks.
  - `POST /api/v1/rms/what-if/margin` — body `{ "broker_account_id": 1, "legs": [{ "instrument_id": "...", "side": "SELL", "qty": 75, "limit_price_1e4": 1500000 }] }` -> returns exact `M_before`, `M_after`, `M_delta`, `ChargeBreakdown`, `DossierFitnessReport` (`broker_cash_headroom_pct`, incremental SPAN + Exposure, and `7×3` stress impact), and post-trade `StressMatrix` without placing orders (consumed directly by [C18](C18_lifecycle_broker_approval_gates.md) Promotion Dossier compilation & `approve()` re-validation).
  - `PUT /api/v1/rms/profiles/{level}/{target_key}` — updates limit profile (subject to C16 Anti-Tilt Lock if loosening limits mid-session; logged in `app-audit`).
  - `RmsEngine::export_baseline_policy(&self) -> RmsBaselinePolicy` — supplies `P_C03` exchange/broker baseline limits into [C16](C16_user_constraints_policy_engine.md) `Strictest-Wins` pre-compilation.

### 6.5 Cross-Cluster Integration & Handshake Matrix

| Peer Component | Direction | Exact Contract / Subject / Interface | Payload & Key Invariants | Latency Budget | Failure Propagation |
|---|---|---|---|---|---|
| **[C09 Kernel](C09_unified_deterministic_kernel.md)** | Host Loop (Stage 9) | `Kernel::new(SpanSnapshot)`; consumes `tf.risk.span.updated`; emits `tf.risk.events` | Pure `< 20 µs` 5-level gate (`0` heap alloc); `ChaCha8Rng` stream `2` (`rng_rms_peak`) for 4-snapshot peak margin | **`< 20 µs`** gate (`< 100 µs` 100-leg SPAN) | Reject blocks order before C18/C02; `AutoFlatten` invokes C19 `FLATTEN_ALL` |
| **[C16 User Constraints](C16_user_constraints_policy_engine.md)** | Bidirectional (Stage 8 -> 9) | Exports `RmsBaselinePolicy` (`P_C03`) to C16 `Strictest-Wins` pre-compiler | `P_eff = P_C03 ∩ P_Global ∩ P_Broker ∩ P_Strategy`; C16 filters `OrderIntent` before C03 SPAN calc | `< 5 µs` (C16 precedes C03) | Stricter bound between C03 and C16 always wins; C16 Anti-Tilt guards `rms_limit_profiles` loosening |
| **[C18 Approval Gates](C18_lifecycle_broker_approval_gates.md)** | Downstream (Stage 9 -> 10a & Dossiers) | `DossierFitnessReport` & `POST /api/v1/rms/what-if/margin` | Live `broker_cash_headroom_pct` (`>= 20%`), incremental SPAN + Exposure, `7×3` Black-76 stress worst-case | `< 100 µs` what-if | Headroom `< 20%` or stress breach blocks Promotion Dossier opening and `approve()` re-validation |
| **[C02 OMS & L5 Sim](C02_oms_l5_simulator.md)** | Bidirectional (Stage 9 -> 10b) | Pre-trade margin reserve/release + post-fill `ChargeBreakdown` | **`oms_fills.is_virtual_netting = true` -> `₹0` statutory charge**; flat brokerage charged once per `broker_order_id` | `< 5 µs` C02 FSM | Hedge-close guard rejects standalone long-hedge close if incremental SPAN breaches usable margin |
| **[C10 Market Rules](C10_bitemporal_market_rules_ledger.md)** | Upstream | `Arc<RulesSnapshot>` `as_of(ts)` | MWPL F&O ban list, physical delivery ramp dates, exposure rates, date-versioned STT/CTT/GST fee circulars | `< 100 ns` lookup | Missing fee circular rejects order (`MissingFeeSchedule`); never defaults to `₹0` on external fills |
| **[C01 Broker Gateway](C01_broker_gateway_market_data.md)** | Upstream | `15 s` REST `margins()` sync | Enforces `max(local_total_margin, broker_used_margin)` and SEBI 50:50 cash-collateral rule | Off-hot-path async poll | Discards single `> 50%` glitch anomaly; retains local SPAN floor; fires C12 P1 after 3 failed polls |
| **[C19 Kill Switch](C19_failsafe_kill_switch.md)** | Downstream | Escalation `AutoFlatten` (`util >= 98%` OR `daily_loss >= 100%` OR `delivery_cutoff`) | Triggers C19 `FLATTEN_ALL` (Bucket 1 Short Options -> Bucket 2 Fut/EQ -> Bucket 3 Long Hedges) | `< 10 ns` latch / `< 50 ms` trip | Non-bypassable fail-closed lock until 2-step TOTP + recon re-arm |
| **[C08 Ledger](C08_decision_ledger_post_exit_rl.md) & [C21 Tax](C21_indian_itr_tax_accounting.md)** | Downstream | `ChargeBreakdown` (`Paise(i64)`) + EOD STT rupee-rounding report | External fills ONLY (`is_virtual_netting = false`) exported to C21 FY ITR accounting | `< 1 µs` SPSC emit | Contract-note diff `> ₹1.00` surfaces in C21 audit reconciliation |
| **[C22 Instrument Screener](C22_autonomous_instrument_screener.md)** | Downstream (Feasibility Gate) | Single-lot SPAN+ELM margin check (`FR-C22-01`) | Disqualifies symbols where 1-lot SPAN+ELM margin `> c16.max_single_trade_margin_pct * live_or_backtest_capital` (live fetched `LiveBrokerAccountState` clamped by `optional_max_deploy_cap_paise`, or `backtest_initial_capital_paise` offline; default `35%`) before Tier A/B admission | Off-hot-path batch scan | Missing SPAN file defaults conservatively (retains prior-day `+15%` buffer) so un-affordable F&O lots are never admitted |

- **Cluster 2B End-to-End Hot-Path Latency Budget Sum:** `C19 (< 10 ns) + C09 pure kernel core incl. C02 (< 10 µs) + C16 (< 5 µs) + C03 (< 20 µs) + C18 (< 200 ns) + C08 SPSC (< 1 µs)` = **`< 36.21 µs`** deterministic signal-to-dispatch budget (full 100-leg SPAN + `7×3` stress recalc `< 100 µs` on position change / `< 15 µs` on Apple Silicon Metal via C15).

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration
C03 builds strictly on **`rust-app-scaffold v1.2.3`** (Rust `1.100.1`, Edition `2024`, Cargo `resolver = "3"`, `rust-version = "1.95"`; see [Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md), [Rust Ecosystem & Feasibility](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md), and [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)):

- **Exact Workspace Integration Tree (Pure Core + Dual-Source SPAN Sync + Migrations + Fitness Gates):**
  ```text
  crates/tf-rms/                            # #![forbid(unsafe_code)], zero tokio/sqlx/reqwest
  ├── Cargo.toml                            # [lints] workspace = true; deps: tf-core, tf-black76, tf-rules
  └── src/
      ├── lib.rs                            # Facade: RmsEngine, RiskDecision, SpanSnapshot, DossierFitnessReport
      ├── span/{parser,calculator,incremental}.rs  # Streaming quick-xml .spn parser, 16-scen calc, hedge-close guard
      ├── collateral.rs                     # SEBI 50:50 cash-collateral + Dual-Truth max(local, broker)
      ├── peak_margin.rs                    # 4-snapshot intraday SEBI peak-margin sim (C09 ChaCha8Rng Stream 2)
      ├── stress.rs                         # 7x3 Spot x IV Black-76 stress matrix & portfolio Greeks (tf-black76)
      ├── guards.rs                         # Re-exported as delivery_ramp: MWPL ban, T-4..T-0, MCX T-5..T-2, ITM STT, collar
      ├── gate.rs                           # 5-level hierarchical pre-trade hard gate (< 20 us, 0 allocs)
      ├── escalation.rs                     # 4-state intraday escalation FSM with 700/800 bps hysteresis
      └── charges.rs                        # Exact i128 -> Paise(i64) Indian statutory charges (ARCH-09 float-free!)
  services/event-worker/src/updaters/span.rs       # Dual-source SPAN fetcher + Bronze archiver + tf.risk.span.updated
  services/trading-engine/src/rms_sync.rs          # 15s C01 margins() sync -> SpscRing128 (rtrb 0.3.1, 128B aligned) -> C09
  services/api-gateway/src/routes/rms.rs           # /api/v1/rms/{accounts/*/margin,stress,what-if/margin,profiles}
  crates/app-migrations/src/m0012_tf_c03_rms_and_c16_constraints.rs  # Anchored at m0012 inside m0007..m0024
  crates/arch-tests/tests/                  # ARCH-01 (determinism), ARCH-02 (forbid unsafe), ARCH-07 (m0012), ARCH-09 (0 floats in charges)
  ```
- **Dual-Source SPAN Acquisition & Failsafe Fallback Path ([Async Eventing, Jobs & External Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md), Source 4):**
  1. **Primary — Exchange `.spn` ZIP Archive (`nsearchives.nseindia.com` NCL + ICCL BSE + MCXCCL):** `truefill-event-worker` (C11 Lane 2 at `08:30 IST` `BEGIN_DAY` `nsccl.{YYYYMMDD}.s.zip`, intraday `11:15`/`12:45`/`14:15`/`15:35 IST` `i1..i5`, EOD `18:30 IST`) fetches via `truefill-egress` (`envoyproxy/envoy:v1.40.0` allowlist), archives the untouched raw archive into immutable C13 Bronze (`bronze/exchange_files/exchange=NSE/feed=span_xml/date={YYYY-MM-DD}/`), verifies ZIP CRC32 (`crc32fast`) + SHA-256, parses streaming XML via `quick-xml 0.37` + `zip 9.10.1` (`< 20 MB` RAM for 200 MB `.spn`), records `rms_span_files`, and publishes `tf.risk.span.updated` on JetStream `TF_GOVERNANCE_RISK` (`DiscardNew`) for zero-restart C09 hot-reload.
  2. **Secondary — 3-Broker Basket-Margin API Calibration:** Continuously enforces live Dual-Truth `max(local_total_margin, broker_used_margin)` via 15s `LiveBrokerAccountState` / `margins()` sync; if `.spn` download fails (`403`/Akamai/timeout), calibrates an empirical scaling factor / 16-scenario proxy across the 3 authenticated segment-locked brokers' official basket-margin APIs (`Dhan /margincalculator`, `Zerodha /margins/basket`, `Fyers /span_margin`) on a 12-point canonical option ladder. All read-only `.spn` fetches and basket-margin HTTP calls use scaffold seam `S8` (`app_pools::validate_external_url_with_proxy` + `SsrfSafeResolver` dial-time pinning, `path.ancestors()` ZIP extraction guard, RAII `CircuitProbeGuard` half-open slot release on `Drop`) and allow bounded retry on HTTP `408`/`429` (read-only endpoints only; never on order placement).
  3. **Tertiary — Prior-Day `+15%` Conservative Fallback & Hard Stale Block:** When `<= 2` trading days stale, loads prior day's verified `SpanSnapshot` with `+15%` (`rms.span.stale_fallback_buffer_bps = 1500`) buffer paired with `max(local_buffered, broker_api)` and emits C12 `P1`; if `> 2` trading days stale (`rms.span.max_stale_trading_days`), hard-blocks all new F&O entries (`RiskRejectCode::StaleSpanParameters`) and fires C12 `P0`.
- **Pinned `crates.io` OSS Dependencies (`deny.toml`-Verified) & `rust-app-scaffold v1.2.3` Reuse:**
  - `quick-xml 0.37` (streaming `.spn` XML parser), `zip 9.10.1` (`deflate`, avoiding legacy `zip 0.6.6` advisory), `crc32fast` (ZIP CRC32 verification), `blake3 1.8.9` (`SpanSnapshot` & Combined Commodity ID digests), `rand_chacha 0.10.1` (C09 Stream `2` `rng_rms_peak`), `smallvec` (zero-alloc risk decision payloads), `postcard` (WAL `RulesSpanUpdate` encoding), `rayon` (parallel portfolio backtest sweeps), `thiserror 2.0` (`RmsError`), `proptest 1.6`, `criterion 0.8`.
  - Cross-thread margin/SPAN delivery inside `services/trading-engine` uses `rtrb 0.3.1` wrapped as `SpscRing128` (`#[repr(C, align(128))]`, **zero workspace `unsafe`**).
  - Reuses `app-migrations` (`m0012`), `app-audit` (`PUT /api/v1/rms/profiles/*` Anti-Tilt audit log), `app-cache` (`truefill-redis-cache` `tf:c03:*`), `app-events` (`TF_GOVERNANCE_RISK` `DiscardNew`), `app-jobs` (C11 pre-market/intraday SPAN & `14:30`/`15:00` delivery/ITM jobs), `app-pools`, and `crates/arch-tests` (`ARCH-01`, `ARCH-02`, `ARCH-05`, `ARCH-06`, `ARCH-07`, `ARCH-09` float-free `tf-rms::charges`, `ARCH-12`).
  - **Scaffold Lifecycle & Hygiene:** `crates/tf-rms` sets `publish = false` (`S1`); host binaries (`tf-event-worker`, `tf-trading-engine`, `tf-api-gateway`) boot via `app_config::bootstrap_service_config`, shut down cleanly on `app_http::shutdown_signal`, and propagate spans across async SPAN-sync / `margins()` tasks with `tracing::Instrument`.
- **Implementation Plan & Bead Tracking:** [Phase 2 — C02 OMS, C03 RMS & C16 Policy](../implementation_plan/phase2/P2_f2_f3_c03_rms_and_c16_policy.md) (`tf-p2-f2`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Implementation Sequence (Phase 2 Build Order):**
  1. Register `m0012_tf_c03_rms_and_c16_constraints.rs` (`rms_span_files`, `rms_limit_profiles`, `rms_broker_margin_snapshots`, `rms_risk_events`) and verify `make check-migrations`.
  2. Implement `charges.rs` (`i128 -> Paise(i64)`, `is_virtual_netting -> ZERO`) and pass the `>= 50` anonymized 3-broker golden contract-note suite (`<= ±5 paise`).
  3. Implement `span::{parser, calculator, incremental}`, `collateral.rs`, `peak_margin.rs`, `stress.rs` (`tf-black76`), `guards.rs`, `gate.rs`, and `escalation.rs`; prove `< 20 µs` gate and `< 100 µs` 100-leg SPAN with `0` heap allocs (`dhat`).
  4. Wire `services/event-worker` dual-source SPAN updater, `services/trading-engine` 15s sync + `tf.risk.span.updated` ingest, and `services/api-gateway` `/what-if/margin` (consumed by C18 Promotion Dossiers).

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Startup & Initialization Sequence
1. Load `RmsConfig` and all 5-level `rms_limit_profiles` from Postgres.
2. Load latest validated NSE, BSE, and MCX SPAN snapshots (`rms_span_files`) from local NVMe Parquet/binary cache; verify `PRE-C03-01` staleness rules (apply `+15%` buffer if `1` day stale; halt new F&O entries if `> 2` trading days stale).
3. Load immutable C10 rules snapshot (`as_of`) covering F&O ban list, delivery ramp calendar, exposure rates, and statutory fee schedules.
4. Perform initial C01 `margins()` sync for every live broker account, compute baseline `MarginSnapshot`, `50:50` ratio, and `7×3` `StressMatrix`.

### 7.2 Steady-State 5-Level Pre-Trade Gate & SPAN Pipeline
```mermaid
flowchart TB
  ORD["Proposed Order / Multi-Leg Basket\n(from C07 -> C16 Passed <5us)"] --> L4["Level 4-5 Guards:\nMWPL Ban | Physical Delivery Ramp |\nFreeze Qty | Fat-Finger Collar"]
  L4 -->|"Fail"| REJ["REJECT\n(RiskRejectCode + tf.risk.events)"]
  L4 -->|"Pass"| SPN["Local 16-Scenario SPAN + Exposure\nIncremental Calc (under 100us)"]
  SPN --> HCG{"Hedge-Close &\nOption Buy Cash Check"}
  HCG -->|"Naked Spike / Low Cash"| REJ
  HCG -->|"Pass"| COL{"Dual-Truth Margin &\nSEBI 50:50 Cash Check"}
  COL -->|"Shortfall"| REJ
  COL -->|"Pass"| STR["Black-76 7x3 Spot x IV\nStress Matrix & Greeks Caps"]
  STR -->|"Breaches Cap"| REJ
  STR -->|"Pass"| ALLOW["ALLOW\n(Reserve Margin -> C18 Cert <200ns -> C02 Out -> C08)"]

  SYNC["C01 Live Broker Sync (15s)\nmax(Local, Broker)"] -. "Dual Truth" .-> COL
  C10["C10 Bi-Temporal Rules\nBan | Delivery | Exposure | Fees"] -. "as_of(ts)" .-> L4
  C10 -. "as_of(ts)" .-> SPN

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef pass fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef rej fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef ref fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class ORD in
  class L4,SPN,HCG,COL,STR gate
  class ALLOW pass
  class REJ rej
  class SYNC,C10 ref
```

### 7.3 Degraded Operation, Live Sync Reconciliation & Graceful Shutdown
```mermaid
sequenceDiagram
  autonumber
  participant C11 as C11 Pre-Market / Intraday Job
  participant C03 as C03 RMS Engine
  participant C01 as C01 Broker Sync
  participant C12 as C12 Alerts
  participant C19 as C19 Kill Switch

  C11->>C03: Deliver NSE/BSE/MCX SPAN snapshot (SHA-256 verified)
  loop Every 15s during market session
    C01-->>C03: Broker margin API (cash, collateral, used_margin)
    C03->>C03: Anomaly check (<=50% unexplained jump)
    C03->>C03: Enforce max(local_span, broker_used) & 50:50 rule
    alt Drift > 5%
      C03->>C12: Emit P2 SpanDriftAlert
    end
    alt Utilization >= 98% OR Daily Loss >= 100%
      C03->>C19: Trigger FLATTEN_ALL (Hedge-Safe)
      C03->>C12: Emit P0 HardRiskFlattenAlert
    end
  end
```
- **Graceful Shutdown (Post-Close):** Persist final EOD `MarginSnapshot`, run EOD statutory STT/Stamp-duty rupee-rounding reconciliation across day's fills for C21, archive daily 4-snapshot peak-margin report, and flush all `rms_risk_events`.

### 7.4 Intraday Risk Escalation State Machine & Transition Guard Table
```mermaid
stateDiagram-v2
  [*] --> Normal
  Normal --> Warning : Util >= 75% OR Loss >= 70% OR CashShortfall > 0
  Warning --> Normal : Util <= 68% AND Loss <= 60% AND CashShortfall == 0
  Warning --> EntryBlocked : Util >= 90% OR Loss >= 85% OR StressBreach
  EntryBlocked --> Warning : Util <= 82% AND Loss <= 78% AND OperatorAck
  EntryBlocked --> AutoFlatten : Util >= 98% OR Loss >= 100% OR DeliveryCutoff
  AutoFlatten --> Killed : C19 FLATTEN_ALL confirmed
  Killed --> [*]

  classDef ok fill:#dcfce7,stroke:#15803d,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,color:#78350f
  classDef block fill:#ffe4e6,stroke:#be123c,color:#881337
  classDef term fill:#f1f5f9,stroke:#334155,color:#0f172a

  class Normal ok
  class Warning warn
  class EntryBlocked,AutoFlatten block
  class Killed term
```

| CurrentState | Trigger Condition | NextState | Deterministic Action | Guard / Hysteresis |
|---|---|---|---|---|
| `Normal` | `util_bps >= 7500` OR `loss_pct >= 70` OR `cash_shortfall > 0` | `Warning` | Emit `tf.risk.events` WARN + C12 P1 alert | None (immediate entry) |
| `Warning` | `util_bps <= 6800` AND `loss_pct <= 60` AND `cash_shortfall == 0` | `Normal` | Clear warning banner; log recovery | `700 bps` hysteresis prevents flapping |
| `Warning` | `util_bps >= 9000` OR `loss_pct >= 85` OR `tail_stress > cap` | `EntryBlocked` | Reject all margin/risk-increasing orders; allow exits only | Immediate |
| `EntryBlocked` | `util_bps <= 8200` AND `loss_pct <= 78` AND `operator_ack` | `Warning` | Re-enable entries at reduced warning state | Requires explicit UI/CLI ack |
| `EntryBlocked` | `util_bps >= 9800` OR `loss_pct >= 100` OR `delivery_cutoff` | `AutoFlatten` | Invoke C19 `FLATTEN_ALL` (short legs first!) + C12 P0 | Non-bypassable |
| `AutoFlatten` | All positions flat & C19 latch confirmed | `Killed` | Freeze trading until human TOTP re-arm in C19 | Fail-closed across restarts |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Edge-Case & Failure-Mode Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C03-01` | NSE/BSE/MCX morning SPAN file download fails pre-market | C11 pre-market DAG marks `BEGIN_DAY` SPAN missing at `08:50 IST` | Load prior trading day's SPAN with automatic `+15%` (`1500 bps`) stress buffer; fire C12 P1 alert. | Retry every 15m; if `> 2` trading days stale, block new F&O entries + P0 (Owner: C03/C11). |
| `EC-C03-02` | Stock enters MWPL F&O Ban overnight while strategy holds open position | C10 daily ban sync flags symbol `FNO_BAN` | Block ALL new opening orders and C07 pyramid adds (`FnoBanNewEntryBlocked`); permit strictly net-qty-reducing exits/rolls. | Notify C12 P1 listing impacted strategies and open lots (Owner: C03/C10). |
| `EC-C03-03` | ITM single-stock option nears physical delivery during expiry week | Expiry calendar hits `T-4..T-0` and option is ITM or within `±2%` of spot | Ramp `DeliveryMargin` (`10% -> 25% -> 45% -> 70% -> 100%`), warn P1 at `T-2 09:30 IST`, auto-square-off at `T-1 14:30 IST`. | Prevent physical share delivery obligation and short-delivery auction penalty (Owner: C03/C02). |
| `EC-C03-04` | Long ITM option left open on expiry day (0.125% STT trap) | `15:00 IST` expiry-day scan finds long option with `intrinsic > 0` | Compute `0.125%` intrinsic exercise STT; fire C12 P0 alert; automated `MIS` closes inside `15:00–15:05 IST` with `15:25 IST` defensive backstop if `autoclose_enabled == true`. | Prevents exercise STT and physical delivery traps (Owner: C03/C02). |
| `EC-C03-05` | SEBI 50:50 cash ratio dips below 50% on regulatory/external `NRML` positions (automated engine is pure intraday `MIS`, `ARCH-14`) | `cash_available < ceil(0.5 * overnight_margin)` | Block new margin-deficient entries (`CashCollateralRatioBreach`); compute daily `18% p.a.` interest warning. | Operator transfers cash or trims any manual external `NRML` exposure (Owner: C03/Operator). |
| `EC-C03-06` | Strategy tries to buy options using pledged equity collateral (no free cash) | `option_buy_premium_paise > cash_available_paise` | Reject immediately with `InsufficientCashForOptionBuy` even if `total_usable_margin` looks positive. | Prevents guaranteed broker RMS rejection (Owner: C03). |
| `EC-C03-07` | Strategy attempts to close protective long hedge before closing short leg | Post-trade incremental SPAN spikes `M_after > total_usable_margin` | Reject standalone hedge close (`HedgeCloseViolatesMargin`); require short leg closed first or paired basket. | Protects against intraday peak-margin penalty (Owner: C03/C02). |
| `EC-C03-08` | Union Budget changes STT/exchange fees mid-financial-year (e.g., Oct 1, 2024) | C10 `bitemporal_fee_schedules` holds new row with `effective_from` | `ChargeEngine` picks old rate for `ts < effective_from` and new rate for `ts >= effective_from` with zero redeploy. | Exact continuity across multi-year backtests and C21 ITR (Owner: C03/C10). |
| `EC-C03-09` | Broker margin REST API returns glitchy `0` or `50%+` jump temporarily | `|curr - prev| / prev > 0.50` with zero fills in window | Mark snapshot `anomaly_discarded = true`; retain last valid snapshot + local SPAN floor. | Fire C12 P1 alert if `3` consecutive polls remain anomalous (Owner: C03/C01). |
| `EC-C03-10` | Local SPAN estimate drifts `> 5%` below live broker-reported margin | Continuous diff on 15s broker sync exceeds `500 bps` | Immediately enforce `max(local_span, broker_used)` (conservative higher number); fire C12 P2 alert. | Inspect intraday SPAN slot version or broker haircut update (Owner: C03). |
| `EC-C03-11` | Multiple partial fills execute on one flat-₹20 broker order | `oms_fills` shows `3` fills sharing the same `broker_order_id` | Charge flat `₹20` (`2000 paise`) brokerage ONLY ONCE on the first fill (`0` on fills 2 and 3), avoiding 3× brokerage overcount. | Contract-note brokerage matches to exact `0 paise` error (Owner: C03). |
| `EC-C03-12` | Flash crash (`-8%` spot + `+25%` IV) blows short gamma exposure | `7×3` Black-76 stress matrix recalculates on tick; `worst_case_paise` breaches cap | Escalate immediately to `EntryBlocked` / `AutoFlatten` and trigger C19 hedge-safe unwind. | Caps tail loss before margin call liquidations (Owner: C03/C19). |
| `EC-C03-13` | Broker merges cash and collateral into one field (no split in API) | `C01::BrokerCapabilities::splits_cash_collateral == false` | Apply explicit operator `broker_cash_ratio_override_bps` (conservative `50%` default) to estimate cash portion. | Reconcile weekly against broker ledger statement (Owner: C03/Operator). |
| `EC-C03-14` | MCX commodity contract enters tender period (`T-5` before expiry) | C10 MCX tender-period flag active for contract | Ramp tender margin (`25% -> 50% -> 100%`) and block new entries; auto-square-off at `T-2` cutoff. | Prevents forced physical commodity delivery (Owner: C03/C10). |
| `EC-C03-15` | Far-OTM penny option (`₹2.00`) triggers false fat-finger reject on `₹0.30` move | `3%` EQ collar would reject a `₹0.30` (`15%`) tick on a `₹2` option | Automatically select tiered collar (`rms.collar.opt_penny_bps = 3000 bps` for mid `< ₹10`) so valid exits succeed while `₹50` fat-fingers still block. | Zero stuck penny-option exits (Owner: C03). |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds
C03's concurrency protections map verbatim to [Concurrency, Race Conditions & Operational Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) and its performance and mathematical invariants map verbatim to [Performance Modeling & Data Integrity Engineering](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md):

| Race ID | Exact Concurrency Hazard | Deterministic C03 / Cross-Component Defense | Verification Proof |
|---|---|---|---|
| **`RACE-04`** | Partial Tier-1 hedge-leg fill or standalone hedge close spiking short-option margin | C03 `HedgeCloseViolatesMargin` rejects any standalone long-hedge close where `M_after > total_usable_margin`; pairs with C02 `HedgeFirstBasket` integer-floor scaling (`floor(L_s * r)`). | [C20 Drill 01](C20_chaos_verification_harness.md) + [C03 Sub-Spec Section 1.3](subspecs/C03_span_16_scenario_and_indian_charges_tables.md) |
| **`RACE-05`** | C19 Kill Switch tripped (`AutoFlatten` at `>= 98%` util or `>= 100%` daily loss) while an order is in flight on the wire | C03 escalates to `AutoFlatten`, invoking C19 128B SHM `< 10 ns` latch + Phase 2 live broker cancel + Phase 3 fresh broker `positions` poll before short-first `FLATTEN_ALL`. | C19 flatten & C03 escalation drill |
| **`RACE-11`** | Live C09 order racing with C18 cert revocation or C03 `EntryBlocked` escalation | Priority-3 `CertPolicyUpdate` / C03 `EntryBlocked` blocks `OrderIntent::Opening \| ScaleIn` (`402`) while strictly allowing `OrderIntent::RiskReducing \| EmergencyFlatten` so delivery/ITM auto-exits never trap. | [C20 Drill 07](C20_chaos_verification_harness.md) |
| **`RACE-15`** | Midnight/IST boundary & US-DST MCX close shift (`23:30` EDT vs `23:55` EST) during open positions | C10 `Arc<RulesSnapshot>` dynamically evaluates `America/New_York` offset at `17:00 IST` to drive exact MCX 4-snapshot peak-margin windows, MIS cutoffs (`close - 15m`), and `T-2 21:00 IST` tender square-offs. | C10 `2020–2030` calendar & C03 tender suite |

- **Continuity Checks Across Operational Transitions:**
  - *Pre-Market & Intraday SPAN Continuity (`PRE-C03-01..05`):* Missing `BEGIN_DAY` SPAN activates prior-day `+15%` buffer + 3-broker basket-margin calibration; `> 2` stale trading days hard-blocks F&O entries; single `> 50%` broker REST margin glitch is discarded (`anomaly_discarded = true`) retaining local SPAN floor, escalating `P1` on `3` consecutive anomalies.
  - *Intraday Escalation & Recovery:* Dead-band hysteresis (`700 bps` `Warning -> Normal`, `800 bps` + audited operator ack `EntryBlocked -> Warning`) prevents flapping; intraday `INTRA_1..5` SPAN updates arrive as WAL-journaled `KernelEvent::RulesSpanUpdate` (priority `4`) preserving `100%` offline replay parity.
- **Performance & Financial Conservation Bounds (`PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md`):**
  - *Hot-Path Latency:* 5-level pre-trade hard gate **`< 20.0 µs`** p99 (`0` heap allocs via `dhat`), executing inside Cluster 2B's **`< 36.21 µs`** deterministic dispatch budget; 100-leg local SPAN + `7×3` Black-76 stress recalc **`< 100.0 µs`** p99 on CPU (`< 15.0 µs` on Apple Silicon Metal via C15).
  - *Conservation Law 3 (Black-76 & SVI):* Put-call parity `<= 1 tick` (`₹0.05` = `500` in `1e-4`), Newton-Raphson/Brent IV residual `<= 1e-8` in `<= 25` iterations, Metal `f32` vs CPU `f64` parity `<= 1e-5`.
  - *Conservation Law 4 (Exact Indian Statutory Charges):* All money arithmetic runs in `i128 -> Paise(i64)` (`ARCH-09` zero floats in `tf-rms::charges`); `gst_base = brokerage + exchange_txn + sebi_fee + ipft` (excluding STT/CTT and Stamp Duty); matches 3-broker contract notes within **`<= ±5 paise`** (`±₹0.05`), books strictly **`₹0`** (`ChargeBreakdown::ZERO`) when `oms_fills.is_virtual_netting = true`, and passes `LIVE` non-virtual external fills cleanly to C21 ITR.

---

## 9. ADRs & RFCs

### 9.1 Architecture Decision Records (`ADR-C03-*`)

#### `ADR-C03-01` — Dual-Truth Margin Enforcement (`max(Local SPAN, Live Broker Margin)`)
- **Context:** Calling broker REST margin-calculator endpoints before every order adds `80–250 ms` of latency, exhausts broker rate limits, and is impossible in multi-year backtests. Conversely, local SPAN alone can lag mid-day broker haircut changes.
- **Decision:** Run exact 16-scenario local SPAN inside `tf-rms` for sub-100µs pre-trade gating and 100% backtest parity; in Live mode, sync broker `margins()` every `15s` and enforce `max(local_total_margin, broker_used_margin)`.
- **Alternatives Considered:** Broker REST margin call per order (rejected: breaks latency and backtests); local SPAN without live broker reconciliation (rejected: blind to ad-hoc broker haircuts or manual phone trades).
- **Consequences:** Combines sub-100µs speed with real-world safety; guarantees TrueFill never under-estimates margin.

#### `ADR-C03-02` — Fixed-Point `i128 -> Paise(i64)` Charge Arithmetic Sourced from C10
- **Context:** Floating-point (`f64`) charge math drifts across thousands of fills, and hardcoding STT/exchange rates in Rust breaks historical backtests whenever Indian Union Budgets alter rates.
- **Decision:** Store every statutory and broker rate row bi-temporally in [C10](C10_bitemporal_market_rules_ledger.md) and compute all charges in `tf-rms` using exact integer `i128` intermediates rounded to `Paise(i64)` with explicit GST taxable base (`brokerage + exchange_txn + sebi_fee + ipft`).
- **Alternatives Considered:** Flat 5 bps transaction-cost approximation (rejected: grossly understates option-selling STT and overstates futures).
- **Consequences:** Matches live broker contract notes to `±₹0.05` and directly powers [C21 Indian ITR Tax Accounting](C21_indian_itr_tax_accounting.md).

#### `ADR-C03-03` — Deterministic 4-Snapshot SEBI Peak-Margin Modeling Inside Backtests
- **Context:** A strategy that opens a huge unhedged intraday position and closes it before EOD looks margin-free in naive EOD backtesters, but incurs severe SEBI intraday peak-margin penalties live.
- **Decision:** Sample 4 deterministic intraday timestamps per day from C09's seeded `ChaCha8Rng` (one per official exchange window) and compute full SPAN peak margin + SEBI penalty slabs inside backtests.
- **Alternatives Considered:** Check margin only at EOD (rejected: hides intraday leverage blowups).
- **Consequences:** Backtest PnL and tearsheets reflect true SEBI peak-margin compliance and remain 100% reproducible.

#### `ADR-C03-04` — Zero Assumed Live Capital — Authoritative Live Broker Funds, Margin, Positions & Holdings Gate
- **Context:** Hardcoded or statically configured `deployable_capital_paise` drifts immediately from real broker account reality whenever funds are added/withdrawn, pledged haircuts change, manual phone trades occur, or CNC holdings settle.
- **Decision:** Remove static `deployable_capital_paise` from live RMS/OMS decisioning (retaining `backtest_initial_capital_paise` strictly for offline sims plus an optional `optional_max_deploy_cap_paise` ceiling). Fetch authoritative `LiveBrokerAccountState` (`available_cash_paise`, `collateral_margin_paise`, `utilized_margin_paise`, `free_margin_paise`, `live_positions[]`, `live_holdings[]`, `fetched_at_ns`) from `Dhan`, `Zerodha`, and `Fyers` at boot (`08:45 IST`), every `15 s` (`TTL <= 30 s`), and synchronously (`<= 5 s` freshness) before every `OrderIntent::Opening`/`ScaleIn`. Any state stale `> 30 s` fails closed with `BlockReason::StaleBrokerCapital` (`RiskRejectCode::StaleBrokerCapital = 503`).
- **Alternatives Considered:** Static config capital with manual operator edits (rejected: guarantees drift, margin rejections, and short-delivery auctions).
- **Consequences:** Live sizing, SEBI 50:50 checks, 100% cash option-buy checks, and Zerodha CNC holdings checks always reflect real broker truth.

### 9.2 Requests for Comments (`RFC-C03-*`)

#### `RFC-C03-01` — MCX Commodity Tender-Period & Staggered Delivery Guardrails
- **Proposal:** Mirror NSE single-stock physical delivery ramps onto MCX deliverable futures (`GOLD`, `GOLDM`, `SILVER`, `CRUDEOIL`, `NATURALGAS`) using C10 tender-period dates (`T-5: 25%`, `T-4: 50%`, `T-3: 75%`, `T-2: 100%` + auto-square-off at `T-2 21:00 IST`), preventing accidental physical warehouse tender allocation.

#### `RFC-C03-02` — Intraday SPAN Parameter Hot-Reload Without Engine Restart
- **Proposal:** NSE/BSE publish up to 5 intraday SPAN parameter revisions (`INTRA_1`..`INTRA_5`) during high-volatility sessions. `event-worker` (C11) downloads, verifies SHA-256, builds an immutable `Arc<SpanTable>`, and publishes `tf.risk.span.updated`; C09 kernel ingests it as a `KernelEvent::RulesSpanUpdate` (priority `4`, WAL-journaled), guaranteeing deterministic hot-reload in Live AND bit-exact replay offline.

#### `ADR-C03-05` — 100% Pure Intraday MIS Mandate, Exact Short Margin Rules & `08:45 IST` Pre-Market Per-Broker Risk Derivation
- **Context:** Automated overnight (`NRML`/`CNC`/`BTST`) carry creates uncontrollable gap risk, physical delivery penalties, and delayed-payment interest under SEBI's 50:50 rule. Moreover, relying solely on non-expiry SPAN understates expiry-day short-option margins (`+2%` extra ELM) and calendar-spread charges (zero relief on expiry day for both index and single-stock derivatives), and allowing trading when one broker's morning funds fetch failed leaves capital budgets blind.
- **Decision:** Disable all automated `NRML`, `CNC`, `MTF`, `BTST`, and overnight positions via the compile-time `IntradayMisOrder` typestate (`ARCH-14`, `product_type = 'MIS'`). Execute an independent `08:45:00 IST` live funds/collateral/margin fetch per broker (`Zerodha`, `Dhan`, `Fyers`) writing immutable `premarket_broker_risk_plans` (`RACE-25`: `usable_5050_margin`, `15%` `mtm_shock_buffer`, `allocatable_margin`, `daily_max_loss`, `per_trade_risk_budget`, `short_margin_haircut`) and failing closed (`0` live entries) if **any** broker fetch fails. Enforce exact short-margin proofs in `short_margin_audit_logs` (`m0024`): Zerodha EQ `max(VaR+ELM, 20%)` (`<= 5×`, hard flat `15:10 IST`), Dhan F&O `100% SPAN+ELM` + **`+2%` expiry ELM** + **zero expiry calendar-spread relief (index & single-stock)** + Hedge-Leg-First, and Fyers MCX `100% SPAN+ELM+Tender` (zero tender contracts `>= 5` trading days prior, flat `22:55–23:00 IST`).
- **Alternatives Considered:** Allowing automated overnight carry and estimating expiry margin heuristically (rejected: tail-gap and peak-margin penalty exposure).
- **Consequences:** Zero overnight carry risk, zero short-delivery auction penalties, and exact conservative margin parity (`max(local, broker_api)`). Full specification in [SUB-C03-C16-PREMARKET-MIS-TOP20](subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md).

#### `RFC-C03-03` — Post-Budget-2026 Statutory Cost Engine & Expiry-Day Margin Shock Stress Test
- **Proposal:** Seed bi-temporal Union Budget 2026 rates (`effective_from = 2026-04-01`: FUT STT `0.02% -> 0.05%`, OPT STT `0.10% -> 0.15%`) alongside historical Finance Act 2023 (`0.0125% / 0.0625%`) and Budget 2024 (`0.02% / 0.10%`) rows plus MCX CTT (`0.01%` fut sell, `0.05%` opt sell, `0.01%` exercised) and True-to-Label MCX (`₹2.10/L` fut, `₹41.80/L` opt) so `post_budget2026_net_expectancy` feeds directly into the Top-20 conviction scorer (`ADR-C16-05`). Couple with C20 Chaos Drill **`D20`** stress-testing simultaneous `+2%` expiry ELM, zero calendar-spread relief (index & single-stock), and `08:45 IST` fetch failure.

---

## 10. Verification & Acceptance Criteria

### 10.0 Approved Paper UI References (Risk & Rules View)
| Screen | Preview |
|---|---|
| `04-1` Risk & Rules — Healthy Live Capital | ![04-1 Risk Rules Healthy](../design/paper/screens/04-risk-and-rules/04-1-risk-rules-full-page-healthy-live-capital.png) |
| `04-2` Risk & Rules — Edge Cases & Warning States | ![04-2 Risk Rules Warning](../design/paper/screens/04-risk-and-rules/04-2-risk-rules-edge-cases-warning-states.png) |
| `04-3` Risk & Rules — Empty / Loading / Error | ![04-3 Risk Rules Empty](../design/paper/screens/04-risk-and-rules/04-3-risk-rules-empty-loading-error-states.png) |
| `04-4` Risk & Rules — Popups / Drawers / Interactions | ![04-4 Risk Rules Drawers](../design/paper/screens/04-risk-and-rules/04-4-risk-rules-popups-drawers-interactions.png) |

### 10.1 Unit & Property Tests
- [ ] Golden contract-note suite: `>= 50` real anonymized contract notes across Dhan (`1`), Zerodha (`2`), and Fyers (`3`) covering EQ Delivery, EQ Intraday, Futures, Options, ITM Option Exercise (`0.125%`), and MCX match within `±5 paise` (`±₹0.05`).
- [ ] SPAN 16-scenario unit tests: exact match against official NSE SPAN calculator fixtures for naked short CE/PE, iron condor, ratio spread, strangle, and futures calendar spread (`<= 0.1%` error on identical SPAN file).
- [ ] SEBI 50:50 collateral property tests (`5,000` random cash/collateral/margin tuples): proves `effective_collateral <= cash_available` and `cash_shortfall == max(0, ceil(0.5 * overnight) - cash)`.
- [ ] Physical delivery ramp test: verifies exact `10% -> 25% -> 45% -> 70% -> 100%` progression across `T-4..T-0` and mandatory block on `T-0`.
- [ ] Historical STT circular test: trade on `2024-09-30` applies `0.0625%` option sell STT; trade on `2024-10-01` applies `0.10%` automatically.

### 10.2 Integration & End-to-End Tests
- [ ] Live-vs-local SPAN parity check against live broker margin APIs across 20 multi-leg portfolios: median drift `<= 5.0%`.
- [ ] Hedge-close guard integration test: confirms closing long leg of short strangle is rejected until short leg closes first or in one basket.
- [ ] Backtest 4-snapshot peak-margin test: confirms deterministic penalty deduction on intentionally over-leveraged intraday fixture.

### 10.3 Performance & Throughput Benchmarks
- [ ] Criterion 5-level pre-trade hard gate benchmark: `< 20 µs` p99 (`0` heap allocations).
- [ ] Criterion 100-leg local SPAN recalculation benchmark: `< 100 µs` p99.
- [ ] Criterion 100-leg `7×3` Spot×IV Black-76 stress matrix: `< 100 µs` p99 on CPU (`< 15 µs` on Apple Silicon Metal via C15).

### 10.4 Chaos & Fault-Injection Drills ([C20](C20_chaos_verification_harness.md))
- [ ] Corrupt/zero broker margin API response drill: confirms anomaly discarded, local SPAN floor holds, and P1 alert fires on 3rd consecutive failure.
- [ ] Missing morning SPAN file drill: confirms prior-day SPAN + `+15%` buffer activates cleanly, and `> 2` stale days blocks new F&O entries.
- [ ] Flash-crash `-10%` spot + `+20%` IV drill: confirms `Normal -> Warning -> EntryBlocked -> AutoFlatten -> C19 FLATTEN_ALL` triggers within `< 50 ms`.

### 10.5 Component Definition of Done (DoD)
C03 is accepted for Phase 2 exit only when all **8 mandatory gates** from [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) pass with recorded CI artifacts:

| Gate | C03 Acceptance Proof & Command | Pass Threshold |
|---|---|---|
| **Gate 1: Spec Parity** | All 14 `RiskRejectCode` discriminants, 16-scenario SPAN + Exposure + Delivery math, `7×3` stress matrix, `DossierFitnessReport`, `4` `m0012` tables, `tf:c03:*` keys, `tf.risk.*` subjects, and `20` config bounds match C03 & [C03 Sub-Spec](subspecs/C03_span_16_scenario_and_indian_charges_tables.md) 1:1. | `0` schema or rate drift |
| **Gate 2: Code Hygiene** | `cargo fmt --all -- --check`; `0` `.unwrap()`/`.expect()`/`panic!`/`exit()`; all risk spans log `decision_id`, `client_order_id`, `broker_tag`, `strategy_id`, `mode`; `RmsError` via `thiserror 2.0`. | `0` hygiene violations |
| **Gate 3: Static, Arch & Deny** | `make check` (`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p arch-tests` [`ARCH-01`, `ARCH-02`, `ARCH-05`, `ARCH-06`, `ARCH-07`, `ARCH-09` zero floats in `tf-rms::charges`, `ARCH-12`, `ARCH-13`, `ARCH-14`], `cargo deny check`) green on macOS ARM64 & Linux CI. | `0` warnings; `14/14` `arch-tests` pass |
| **Gate 4: Unit & Property** | `cargo test -p tf-rms --lib`: `>= 50` 3-broker golden contract notes (`<= ±5 paise`), Strangle (`₹1,47,009.00`) vs Iron Condor (`₹1,08,819.75`) 16-scenario fixture, `5_000`-case 50:50 `proptest`, `2024-09-30` vs `2024-10-01` STT switch, `T-4..T-0` & MCX `T-5..T-2` ramps, `StaleBrokerCapital` (`> 30 s`) fail-closed test, and `is_virtual_netting -> ₹0`. | `100%` pass; `<= ±5 paise` error |
| **Gate 5: Real-Infra Integration** | `make check-migrations` (`m0012` `up -> down -> up` on real PG17), streaming `.spn.zip` parse (`< 20 MB` RAM) -> Bronze archival -> `tf.risk.span.updated` hot-reload, plus C18 `/api/v1/rms/what-if/margin` dossier headroom check (`>= 20%`). | `100%` real-infra green |
| **Gate 6: Benchmarks & Zero-Alloc** | `cargo bench -p tf-rms -- c03_rms_gate` (`< 20.0 µs` p99), 100-leg SPAN + `7×3` stress (`< 100.0 µs` CPU / `< 15.0 µs` Metal via `make parity`), and `dhat` (`0` allocs/check), confirming `< 36.21 µs` Cluster 2B budget. | `0` allocs/gate; SLAs met |
| **Gate 7: Docs & OpenAPI Contracts** | `make contracts` (`api-gateway --dump-openapi` + TS SDK diff == `0`) covering `/api/v1/rms/*`; ADR/RFC index synchronized; zero broken relative links. | `0` OpenAPI/UI diff |
| **Gate 8: Solo-Ops & Chaos Drills** | `tf_c03_*` Prometheus metrics wired, C12 `P0`/`P1`/`P2` alerts verified, and `make chaos` / `make verify` passes [C20 Drills 01, 05, and 09](C20_chaos_verification_harness.md) (hedge-close guard, flash-crash `< 50 ms` escalation, ITM expiry trap, missing SPAN `+15%` fallback). | `100%` drills green |

---

## 11. Traversal

- **Previous:** [C02 — TrueFill OMS & L5 Simulator](C02_oms_l5_simulator.md) | **Next:** [C04 — Automated Strategy Discovery](C04_automated_strategy_discovery.md)
- **Deep Recursive Sub-Spec:** [C03 Sub-Spec — SPAN 16-Scenario Math & Indian Statutory Charges Tables](subspecs/C03_span_16_scenario_and_indian_charges_tables.md)
- **Implementation Plans & Beads:** [P2 — C02 OMS, C03 RMS & C16 Policy](../implementation_plan/phase2/P2_f2_f3_c03_rms_and_c16_policy.md) (`tf-p2-f2`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem & Feasibility](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Async Eventing, Jobs & External Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Performance & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md)
- **Connected:** [C01 Broker Gateway](C01_broker_gateway_market_data.md) | [C07 Position Mgmt](C07_position_management.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C13 Lakehouse](C13_medallion_data_pipeline.md) | [C15 Compute](C15_apple_silicon_compute_engine.md) | [C16 Constraints](C16_user_constraints_policy_engine.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](C19_failsafe_kill_switch.md) | [C20 Chaos](C20_chaos_verification_harness.md) | [C21 Tax Engine](C21_indian_itr_tax_accounting.md)

---

## Paper UI Permutation Design Captures

### 04.5 · Risk & Rules — Pre-Market Live Funds Derivation Sheet (08:45 IST)

![04.5 · Risk & Rules — Pre-Market Live Funds Derivation Sheet (08:45 IST)](../design/paper/screens/04-risk-and-rules/04-5-risk-premarket-live-funds-sheet.png)

### 04.6 · Risk & Rules — Contiguous Windows, CAS Blocklist & Rate-Limit Governor

![04.6 · Risk & Rules — Contiguous Windows, CAS Blocklist & Rate-Limit Governor](../design/paper/screens/04-risk-and-rules/04-6-risk-contiguous-windows-cas-ratelimits.png)
