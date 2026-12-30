# C10 — Bi-Temporal Market Calendar, Rules & Exchange Change Ledger

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C10` |
| **Build Phase** | Phase 1 |
| **Primary Crates** | `crates/tf-rules` |
| **Helper Modules** | `tf_rules::{bitemporal, calendar, amo, fees, tax_rules, corporate_actions, radar, snapshot, repo}` |
| **Service Binary (`tf-*`)** | `tf-event-worker` (`services/event-worker`), `tf-api-gateway` (`services/api-gateway`); immutable `Arc<RulesSnapshot>` loaded in-process by `tf-trading-engine`, `tf-market-ingestor`, and `tf-research-worker` |
| **Docker Container / macOS `launchd` Daemon** | Docker `truefill-event-worker`, `truefill-api-gateway`, `truefill-db` (`PostgreSQL 17` + `btree_gist`) \| Native macOS consumers `com.truefill.trading-engine`, `com.truefill.market-ingestor`, `com.truefill.research-worker` |
| **SeaORM Migration ID(s)** | `m0007_tf_extensions_and_c10_bitemporal_rules.rs` (`11` tables) + `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs` (`3` C10 tables of `8` total: `historical_rule_change_events`, `autonomous_rule_updater_runs`, `contiguous_trading_windows`; **`18` migrations `m0007..m0024`, `120` unique tables**) |
| **Lint Policy** | `100% #![forbid(unsafe_code)]`; zero `.unwrap()` / `.expect()` / `panic!` / `unimplemented!` / `await_holding_lock` / `exit` / `dbg_macro` via `[lints] workspace = true` (pure snapshot lookups zero-I/O; Postgres loader behind `db` feature; enforced by `crates/arch-tests`) |
| **Profitability Pillar** | Primary: **(B) Execution, Cost & Tax Leakage Reduction** \| Secondary: **(C) Capital Survival & Tail Protection** ([Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Governing Cross-Cutting Specs** | [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) \| [Async Eventing & External Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) |
| **Deep Recursive Sub-Spec** | [C10 / C11 / C12 / C13 Sub-Spec — Rules, Jobs, Alerts & Lakehouse Spec](subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) \| [C10 5-Year Historical Rules (`2021–2026+`), CAS Windows & 18-Source Auto-Updater](subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md) |
| **Implementation Plan & Beads** | [P1 — C10 Bi-Temporal Rules](../implementation_plan/phase1/P1_f1_c10_rules.md) (`tf-p1-f1`) \| [P1 — C10 5-Yr Rules & Auto-Updater](../implementation_plan/phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Scaffold Reuse** | `truefill-db` (`PostgreSQL 17` + `btree_gist`), `truefill-redis` (`Valkey 8.1`), `truefill-nats` (`NATS 2.15`), `app-pools`, `app-db`, `app-migrations`, `app-audit`, `app-auth`, `app-jobs` (via C11), `app-http` |
| **Upstream Deps** | [C11 Jobs](C11_resumable_job_workflow_engine.md), [C13 Data Pipeline](C13_medallion_data_pipeline.md) |
| **Downstream Users** | [C01 Brokers](C01_broker_gateway_market_data.md), [C02 OMS](C02_oms_l5_simulator.md), [C03 RMS](C03_indian_rms_span_charges.md), [C04 Strategies](C04_automated_strategy_discovery.md), [C06 Regime](C06_market_regime_engine.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C11 Scheduler](C11_resumable_job_workflow_engine.md), [C12 Alerts](C12_notification_alerting_engine.md), [C18 Gates](C18_lifecycle_broker_approval_gates.md), [C21 Tax Engine](C21_indian_itr_tax_accounting.md), [C22 Screener](C22_autonomous_instrument_screener.md), [UI](UI_operator_command_center.md) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Plain-English Problem Statement
Indian financial markets change their structural rules continuously. Over just a few years, SEBI, NSE, BSE, and MCX have revised **NIFTY and BANKNIFTY lot sizes**, **weekly expiry weekdays** (shifting expiries across Thursday, Tuesday, Wednesday, and Monday), **exchange freeze quantities**, **STT/CTT and flat exchange transaction fee schedules**, **daily F&O MWPL ban lists**, **corporate actions** (splits, bonuses, extraordinary dividends adjusting F&O strikes), **company symbol renames** (such as `ZOMATO` to `ETERNAL`), **special Saturday Disaster Recovery sessions**, **Diwali Muhurat sessions**, and **MCX evening closing times** (which shift by 25 minutes twice a year when the United States enters or exits Daylight Saving Time).

If a trading platform stores rules in simple overwriteable tables, two severe bugs occur automatically:
1. **Corrupted Historical Research:** A backtest running over 2023 data accidentally uses *2026* lot sizes, *2026* STT rates, and *2026* ticker names — creating fake profitability and broken tax calculations.
2. **Live Trading Blindsides:** An unannounced or newly effective circular changes lot size, freeze quantity, or expiry day on Monday morning, breaking strategy sizing, triggering exchange rejections, or running equity jobs on a holiday when only MCX Evening is open.

**C10 is TrueFill's [Bi-Temporal](../GLOSSARY.md) "time-machine truth anchor."** Every market rule, fee, holiday, surveillance flag, and corporate action is stored with **two distinct timelines**: *when the rule takes effect in the real world* (`valid_range = [effective_from, effective_until)`) and *when TrueFill learned about it* (`known_range = [announced_at, superseded_at)`). PostgreSQL range exclusion constraints physically make overlapping contradictory rules impossible.

### 1.2 User Personas & Stories
| Persona | User Story | Explicit Acceptance Outcome |
|---|---|---|
| **Quant Researcher** | When replaying `2023-06-15`, I want `rules.as_of(event_ts, event_ts)` to return the exact NIFTY lot size, freeze quantity, STT rate, F&O ban list, and ticker lineage active and publicly known on that date. | Every multi-year backtest runs with `< 100 ns` in-memory point-in-time lookups, zero look-ahead bias, and bit-identical rule results pinned by a Blake3 `rules_snapshot_hash`. |
| **Live Trader** | Before a SEBI/NSE circular changes lot sizes, expiry weekdays, or STT next week, I want advance warning showing *which* live strategies will break capital or lot caps. | The Upcoming Circular Radar fires structured [C12](C12_notification_alerting_engine.md) alerts at `T-7d`, `T-3d`, and `T-1d`, listing impacted strategies, new minimum 1-lot risk vs [C16](C16_user_constraints_policy_engine.md) caps, and [C18](C18_lifecycle_broker_approval_gates.md) re-gate flags. |
| **Solo Operator** | On days when NSE/BSE is closed (such as Diwali morning or Guru Nanak Jayanti) while MCX Evening (`17:00–23:30/23:55 IST`) is open, or on Special Saturday DR sessions, I want jobs and bots to follow exact exchange hours without editing crons. | Separate `(exchange, segment)` calendars drive [C01](C01_broker_gateway_market_data.md), [C02](C02_oms_l5_simulator.md), [C11](C11_resumable_job_workflow_engine.md), and [C12](C12_notification_alerting_engine.md) deterministically, auto-switching MCX close between `23:30 IST` and `23:55 IST` on US DST transitions. |
| **Tax Accountant / Operator** | When a stock renames (`ZOMATO -> ETERNAL`) or splits `10:2`, I want multi-year FIFO delivery lots and F&O strikes to stay linked without phantom PnL jumps. | Persistent `entity_id` lineage and exact adjustment formulas keep [C04](C04_automated_strategy_discovery.md) continuous price series and [C21](C21_indian_itr_tax_accounting.md) FIFO cost basis unbroken. |

### 1.3 Success KPIs
| KPI | Measurement Method | Target |
|---|---|---|
| Ambiguous or overlapping rule rows in PostgreSQL | Enforced by `EXCLUDE USING gist` database constraints | `0` (physically impossible) |
| In-memory `rules.as_of(eff, know)` lookup latency | Criterion benchmark on compiled `RulesSnapshot` | `< 100 ns` p99 |
| Exchange schedule & US-DST accuracy | Automated test covering 2020–2030 NSE/BSE/MCX + US DST boundaries | `100%` exact to the second |
| Pre-market rule freshness before `08:45 IST` | Daily C11 job audit verifying ban list, freeze qty, and corp actions synced | `>= 99.8%` on-time |
| Rule mutation audit coverage | `app-audit` immutable log verification on every DB write / manual override | `100%` append-only |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Per [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), **C10** anchors **Pillar (B) Execution, Cost & Tax Leakage Reduction** and **Pillar (C) Capital Survival & Tail Protection** while holding active weekday ops **`<= 15 min/day`** and weekend governance **`<= 60 min/week`**:

1. **Honest Net-of-Cost & Net-of-Tax Compounding:** Date-versioned `bitemporal_fee_schedules` (`rate_1e8: i64`, including pre/post-Oct-1-2024 STT hikes and pre/post-Sept-1-2019 `CONTRACT_VALUE` vs `INTRINSIC_VALUE` exercise STT) and `bitemporal_tax_rules` (`2024-07-23` Budget STCG `15%->20%`, LTCG `10%->12.5%`, `₹1.25L` exemption, Sec 44AB/44AD thresholds) ensure every backtest and live trade reflects exact statutory friction inside the **`<= 25%` cost-drag KPI**.
2. **Preventing Regulatory & Expiry-Week Traps:** Bi-temporal `PHYSICAL_DELIVERY_RAMP` (`T-4..T-0`), `STOCK_FNO_ROLL_CUTOFF_IST` (`T-4 14:00 IST`), `MCX_TENDER_SCHEDULE`, daily MWPL F&O ban lists, and the `T-7d/T-3d/T-1d` Upcoming Circular Radar (`requires_c18_regate`) eliminate surprise lot-size cap breaches, physical delivery margin spikes, and exchange ban rejections before market open.
3. **Zero-Babysitting Multi-Segment Calendars (`<= 15 min/day` Ops):** Independent `(Exchange, Segment)` calendars handle NSE/BSE split holidays, Muhurat slots, multi-slot Saturday DR sessions, and automatic US-DST MCX `23:30 <-> 23:55 IST` transitions with zero manual cron edits twice a year. Advisory SEBI/CBDT circular watches surface structured diffs without ever auto-mutating statutory fees or tax rates.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements

#### `FR-C10-01` — Exact Per-Segment Indian Exchange Session Schedules & US-DST MCX Close
- **Inputs:** Official NSE, BSE, and MCX annual holiday circulars ingested via [C13](C13_medallion_data_pipeline.md), plus `jiff 1.1.1` (behind `tf-core::time`; `app-*` stays on `chrono 0.4`) `America/New_York` DST rules and `Asia/Kolkata` (`IST = UTC+05:30`) conversion.
- **Processing Logic:** Maintain independent session calendars per `(Exchange, Segment)` (`NSE:EQ`, `NSE:FNO`, `BSE:EQ`, `BSE:FNO`, `MCX:COM`, `MCX:AGRI`). Never collapse all markets into one global boolean.
- **Exact Regular Trading Session Schedules (all times in `IST = UTC+05:30`):**

| Exchange & Segment | Exact Session Phase Windows (IST) | Key Operational Rules |
|---|---|---|
| **NSE `EQ` & BSE `EQ`** | `09:00:00–09:07:00` `PRE_OPEN_ENTRY` -> `09:07:00–09:08:00` `PRE_OPEN_RANDOM_CLOSE` -> `09:08:00–09:12:00` `PRE_OPEN_MATCH` -> `09:12:00–09:15:00` `PRE_OPEN_BUFFER` -> `09:15:00–15:30:00` `CONTINUOUS` (`15:10:00` `MIS_WARNING`, `15:15:00–15:20:00` `MIS_CUTOFF`) -> `15:30:00–15:40:00` `CLOSE_CALC` -> `15:40:00–16:00:00` `CLOSING_SESSION` -> `POST_CLOSE` | New pre-open limit/market orders blocked after `09:06:55` (`5 s` guard before random close). TrueFill internal MIS hard unwind triggers at `15:15:00` before broker square-off (`15:15–15:20`). |
| **NSE `FNO` & BSE `FNO`** | `09:00:00–09:15:00` `PRE_MARKET_PREP` (no exchange pre-open auction) -> `09:15:00–15:30:00` `CONTINUOUS` (`15:10:00` `MIS_WARNING`, `15:15:00–15:20:00` `MIS_CUTOFF`) -> `15:30:00–16:00:00` `POST_CLOSE` | Exercise/assignment instructions processed in `POST_CLOSE`; physical-delivery stock F&O guarded by [C03](C03_indian_rms_span_charges.md) from `T-4` expiry days. |
| **MCX `COM` (Bullion, Energy, Metals)** | `09:00:00–17:00:00` `CONTINUOUS_MORNING` -> `17:00:00–23:30:00` **during US DST (EDT, UTC-4)** OR `17:00:00–23:55:00` **during US Standard Time (EST, UTC-5)** (`CONTINUOUS_EVENING`) | US DST checked dynamically on the trading date at `17:00 IST` using `America/New_York` UTC offset (`-14_400 s` => `23:30 IST`; `-18_000 s` => `23:55 IST`). `MIS_WARNING` at `close - 25 min` (`23:05`/`23:30`); `MIS_CUTOFF` at `close - 15 min` (`23:15`/`23:40`). Supports split holidays where Morning is `CLOSED` and Evening (`17:00–close`) is `OPEN`. |
| **MCX `AGRI`** | `09:00:00–17:00:00` `CONTINUOUS_MORNING` -> `POST_CLOSE` | Fixed `17:00:00 IST` close year-round regardless of US DST. `MIS_WARNING` `16:35`, `MIS_CUTOFF` `16:45`. |
| **Muhurat Trading (`MUHURAT`)** | Exchange-notified annual Diwali slot (typical `17:45–18:00` Pre-Open, `18:00–19:00` Continuous, `18:45` MIS Cutoff) | Overrides holiday status strictly for the explicit slot in `market_session_slots`. |
| **Special Saturday (`SPECIAL_OPEN`)** | Exchange-notified Budget Day or DR Live Switchover (supports multiple slots per date, e.g., Primary `09:15–10:00` + DR `11:30–12:30`) | Overrides weekend skip logic; every slot in `market_session_slots` emits normal state transitions. |

- **Outputs:** Deterministic `SessionPhase` and next-transition UTC nanosecond timestamp for any `(exchange, segment, ts_ns)`.
- **Error Cases:** Date beyond loaded calendar horizon (`> max_calendar_date`) -> fall back to conservative weekday regular template, set `CALENDAR_UNVERIFIED` flag, and fire `P1` [C12](C12_notification_alerting_engine.md) alert.

#### `FR-C10-02` — Exact Per-Broker AMO (After Market Order) & MIS Cutoff Registry
- **Inputs:** `(broker_id, exchange, segment, utc_ts_ns)`.
- **Processing Logic:** Evaluate broker-specific [AMO](../GLOSSARY.md) acceptance windows and broker MIS auto-square-off cutoffs stored bi-temporally in `broker_session_windows`, applying a configurable safety buffer `TF_C10_AMO_SAFETY_BUFFER_SEC` (default `120 s`) before window close so [C02 OMS](C02_oms_l5_simulator.md) never races an expiring broker AMO gate.
- **Exact Per-Broker AMO & MIS Cutoff Schedule (IST):**

| Broker (`BrokerId`) | NSE/BSE `EQ` AMO Window | NSE/BSE `FNO` AMO Window | MCX `COM` AMO Window | Broker MIS Auto-SqOff Cutoff (EQ/FNO) |
|---|---|---|---|---|
| **Dhan (`1`, F&O)** | `15:45 – 08:57` (next trading day) | `15:45 – 08:57` | `close+5m – 08:57` | `15:20:00 IST` |
| **Zerodha (`2`, EQ)** | `15:45 – 08:57` (closed settlement holidays) | `15:45 – 09:10` | `close+5m – 08:57` | `15:20:00 IST` |
| **Fyers (`3`, MCX)** | `16:00 – 08:55` | `16:00 – 08:55` | `00:00 – 08:55` | `15:15:00 IST` |

- **Outputs:** `AmoEligibility { allowed: bool, window_opens_ns: i64, safe_cutoff_ns: i64, rejection_reason: Option<AmoRejectReason> }`.
- **Error Cases:** Attempted AMO submission during `08:55–09:15` blackout or on settlement holiday when broker forbids AMOs -> returns `allowed = false` with `AmoRejectReason::BlackoutWindow` or `SettlementHoliday`.

#### `FR-C10-03` — Bi-Temporal Contract Specifications, Delivery Ramps & Surveillance Ledger
- **Inputs:** Daily exchange files (`sos_scheme.xls`, `fo_mktlots.csv`, `qtyfreeze.xls`, `fo_secban_*.csv`, ASM/GSM/ESM lists, circuit bands, MCX tender circulars) plus operator circular entries.
- **Processing Logic:** Persist every changing contract rule in `bitemporal_contract_rules` and `surveillance_lists` with half-open UTC intervals `valid_range = [effective_from, effective_until)` and `known_range = [announced_at, superseded_at)`:
  - `LOT_SIZE`: e.g., `NIFTY` `50 -> 25 -> 75 -> 65` (`NSE/FAOP/70616` Dec 28–30, 2025), `BANKNIFTY` `25 -> 15 -> 30 -> 35 -> 30`, `SENSEX` `10 -> 20 -> 25` (Oct 30, 2026 BSE notice for Jan 2027+). See [SUB-C10-HIST-2021-2026](subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md) for the complete multi-lot coexistence table.
  - `TICK_SIZE`: fixed-point `1e-4` INR (e.g., `500` = `₹0.05`, or `100` = `₹0.01` for sub-₹250 equities per NSE/BSE circulars).
  - `STRIKE_STEP`: fixed-point `1e-4` INR option strike grid interval (e.g., NIFTY `500_000` = `₹50.00`, BANKNIFTY `1_000_000` = `₹100.00`, consumed by [C02](C02_oms_l5_simulator.md) `OptionsOrder` & `PRE-C02-02`).
  - `FREEZE_QTY`: per-underlying max single-order quantity (e.g., NIFTY `1_800`, BANKNIFTY `900`, FINNIFTY `1_800`).
  - `EXPIRY_RULE`: weekly/monthly weekday rule (`MON|TUE|WED|THU|FRI`), holiday rollback policy (`PREV_TRADING_DAY`), and weekly-eligibility flag.
  - `PHYSICAL_DELIVERY_RAMP`: single-stock F&O expiry-week physical delivery notional margin ramp (`T-4: 10%`, `T-3: 25%`, `T-2: 45%`, `T-1: 70%`, `T-0: 100%` -> bps `[1000, 2500, 4500, 7000, 10000]`), consumed directly by [C03](C03_indian_rms_span_charges.md) `FR-C03-06`.
  - `STOCK_FNO_ROLL_CUTOFF_IST`: default `T-4 14:00 IST` mandatory pre-delivery expiry roll cutoff for physically-settled stock F&O (and `T-1 14:00 IST` for cash-settled index F&O), consumed directly by [C07](C07_position_management.md) `FR-C07-04`.
  - `MCX_TENDER_SCHEDULE`: MCX deliverable commodity tender-period progressive margin schedule (`T-5: 25%`, `T-4: 50%`, `T-3: 75%`, `T-2: 100%` + `T-2 21:00 IST` auto-square-off) for `GOLD`, `GOLDM`, `SILVER`, `CRUDEOIL`, `NATURALGAS`, consumed by [C03](C03_indian_rms_span_charges.md).
  - `FNO_BAN`, `ASM_STAGE_1..4`, `GSM_STAGE_1..4`, `ESM_STAGE_1..2`, `T2T` (trade-to-trade), `CIRCUIT_BAND` (`5%|10%|20%|DYNAMIC_FO`): daily effective surveillance state with `mwpl_pct` — consumed directly by [C03](C03_indian_rms_span_charges.md) and by [C22 Screener](C22_autonomous_instrument_screener.md) (`FR-C22-01`) alongside `corporate_actions` to exclude restricted/banned/illiquid issuers from tier promotion.
- **Outputs:** Unambiguous single record for any `(key, effective_ts, knowledge_ts)`.
- **Error Cases:** Conflicting effective/known overlap on insert -> physically rejected by PostgreSQL `EXCLUDE USING gist` constraint (`SQLSTATE 23P01`).

#### `FR-C10-04` — Bi-Temporal Indian Statutory Fee & Income Tax Schedule
- **Inputs:** Finance Act / Union Budget / SEBI / NSE / BSE / MCX circulars stored in `bitemporal_fee_schedules` and `bitemporal_tax_rules`.
- **Processing Logic:**
  1. **Transaction Fees (`bitemporal_fee_schedules`):** Store every statutory fee rate in exact scaled units (`rate_1e8: i64`, where `1.0% = 1_000_000`, `1 bp = 10_000`, `₹10/crore = 100`) so [C03](C03_indian_rms_span_charges.md) and [C21](C21_indian_itr_tax_accounting.md) compute exact paise fees with zero floating-point drift across any historical date. For `OPT_EXERCISE` STT rows, explicitly version `stt_exercise_base` (`'CONTRACT_VALUE'` prior to `2019-09-01`, `'INTRINSIC_VALUE'` from `2019-09-01` onward) so historical pre-Sept-2019 backtests compute exact statutory exercise STT.
  2. **Income Tax & Audit Rules (`bitemporal_tax_rules`):** Store date-versioned Indian Income Tax rates, exemptions, surcharge caps, cess, and Sec 44AB/44AD turnover thresholds exposed via `C10::tax_rules_as_of(transfer_date)` and `C10::verify_tax_rule_continuity(fy_start, fy_end)` for [C21](C21_indian_itr_tax_accounting.md):
     - **Union Budget `2024-07-23` Split:** Listed Equity STCG (Sec 111A) `15.0% -> 20.0%` (`1500 -> 2000 bps`), Listed Equity LTCG (Sec 112A) `10.0% -> 12.5%` (`1000 -> 1250 bps`), and annual Sec 112A exemption `₹1,00,000 -> ₹1,25,000` (`10_000_000 -> 12_500_000 paise`).
     - **Surcharge & Cess:** Max surcharge cap on Sec 111A/112A capital gains `15.0%` (`1500 bps`); Health & Education Cess `4.0%` (`400 bps`) on `(Tax + Surcharge)`.
     - **Sec 44AB / 44AD Turnover Thresholds:** Sec 44AB digital (`>= 95%` digital receipts/payments) `₹10 Crore` (`10_000_000_000 paise`), non-digital `₹1 Crore` (`1_000_000_000 paise`); Sec 44AD presumptive `₹2 Crore` (`2_000_000_000 paise`) standard and `₹3 Crore` (`3_000_000_000 paise`, `<= 5%` cash receipts from FY2023-24).
| **Exact Indian Statutory Fee Baseline (Current Budget 2026 Schedule from `2026-04-01`; prior `2024-10-01` Budget 2024 + True-to-Label, `2023-04-01` Budget 2023, `2021-01-01`, and pre-`2019-09-01` rows preserved bi-temporally — see [SUB-C10-HIST-2021-2026](subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md)):**

| Fee Kind | Segment & Product | Applicable Side & Tax Base | Exact Rate (`%` / `rate_1e8`) | GST 18% Taxable? |
|---|---|---|---|---|
| **STT** | `NSE:EQ` / `BSE:EQ` (`CNC` Delivery) | Both Buy & Sell on Turnover | `0.10000%` (`100_000`) | No |
| **STT** | `NSE:EQ` / `BSE:EQ` (`MIS` Intraday) | Sell Only on Turnover | `0.02500%` (`25_000`) | No |
| **STT** | `NSE:FNO` / `BSE:FNO` (Futures) | Sell Only on Traded Price (`0.01%` pre-2023 → `0.0125%` Apr 2023 → `0.02%` Oct 2024 → **`0.05%` Apr 1, 2026**) | **`0.05000%` (`50_000`)** | No |
| **STT** | `NSE:FNO` / `BSE:FNO` (Options) | Sell Only on Premium (`0.05%` pre-2023 → `0.0625%` Apr 2023 → `0.10%` Oct 2024 → **`0.15%` Apr 1, 2026**) | **`0.15000%` (`150_000`)** | No |
| **STT** | `NSE:FNO` / `BSE:FNO` (ITM Exercise) | Buy Exercised (`INTRINSIC_VALUE` from `2019-09-01`; `CONTRACT_VALUE` prior; **`0.15%` Apr 1, 2026** on intrinsic/settlement) | **`0.15000%` (`150_000`)** | No |
| **CTT** | `MCX:COM` Non-Agri Futures | Sell Only on Turnover | `0.01000%` (`10_000`) | No |
| **CTT** | `MCX:COM` Non-Agri Options | Sell on Premium / Exercise Buy on Settlement | `0.05000%` (`50_000`) / `0.01000%` (`10_000`) | No |
| **Exchange Txn** | `NSE:EQ` / `BSE:EQ` (Group A/B) | Both Sides on Turnover (SEBI true-to-label flat) | `0.00297%` (`2_970`) / `0.00375%` (`3_750`) | **Yes** |
| **Exchange Txn** | `NSE:FNO` Fut / Opt | Both Sides (Turnover / Premium) | `0.00173%` (`1_730`) / `0.03503%` (`35_030`) | **Yes** |
| **Exchange Txn** | `BSE:FNO` Fut / Opt | Both Sides (Turnover / Premium) | `0.00000%` (`0`) / `0.03250%` (`32_500`) | **Yes** |
| **Exchange Txn** | `MCX:COM` Fut / Opt | Both Sides (Turnover / Premium) | `0.00210%` (`2_100`) / `0.04180%` (`41_800`) | **Yes** |
| **SEBI Fee** | All Segments (Non-Agri / Agri MCX) | Both Sides (`₹10/crore` / `₹0.50/crore`) | `0.00010%` (`100`) / `0.000005%` (`5`) | **Yes** |
| **IPFT** | `NSE:EQ` & `NSE:FNO` Fut / Opt | Both Sides (`₹10/cr` EQ & Fut; `₹50/cr` Opt Prem) | `0.00010%` (`100`) / `0.00050%` (`500`) | **Yes** |
| **Stamp Duty** | EQ Delivery / EQ Intraday / Fut / Opt | **Buy Side ONLY** (Uniform Indian Stamp Act) | `0.015%` / `0.003%` / `0.002%` / `0.003%` | No |
| **GST** | All Segments | Applied ONLY to `(Brokerage + Exch Txn + SEBI + IPFT)` | `18.0000%` (`18_000_000`) | N/A |

- **Outputs:** `FeeScheduleSnapshot` and `TaxRuleSet` queried by [C03](C03_indian_rms_span_charges.md) and [C21](C21_indian_itr_tax_accounting.md).
- **Error Cases:** Missing fee or tax rule entry on query date -> return `Err(RulesError::MissingFeeSchedule)` / `Err(RulesError::MissingTaxRuleWindow)` and block live order submission or FY tax computation (fail closed).

#### `FR-C10-05` — Corporate Actions Adjustment Math, `entity_id` Lineage & Sec 112A FMV Table
- **Inputs:** Daily NSE/BSE corporate action circulars (`SPLIT`, `BONUS`, `EXTRA_DIV`, `ORDINARY_DIV`, `RENAME`, `MERGER`, `DEMERGER`) and verified NSE/BSE `2018-01-31` Bhavcopy highs.
- **Processing Logic:**
  1. **Persistent Issuer Lineage (`entity_id: UUID`):** Assign every listed company an immutable `entity_id`. Map `(entity_id, exchange, symbol, isin, valid_range)` in `symbol_lineage`. When `ZOMATO` renames to `ETERNAL` on `ex_date`, both tickers resolve to the same `entity_id`, preserving multi-year feature history and [C21](C21_indian_itr_tax_accounting.md) FIFO lots.
  2. **Stock Split (`old_fv : new_fv` -> `ratio_num / ratio_den`, e.g., `10:2 => F_adj = 5.0`):**
     - Historical back-adjusted EQ price: $P_{\text{adj}} = \text{round}(P_{\text{raw}} / F_{\text{adj}})$; historical qty: $Q_{\text{adj}} = Q_{\text{raw}} \cdot F_{\text{adj}}$.
     - F&O strike & lot adjustment on `ex_date`: $K_{\text{new}} = \text{round\_tick}(K_{\text{old}} / F_{\text{adj}})$, $L_{\text{new}} = \text{round}(L_{\text{old}} \cdot F_{\text{adj}})$.
  3. **Bonus Issue (`bonus_num : held_den`, e.g., `1:1 => F_adj = (1 + 1)/1 = 2.0`):**
     - Same exact formula as Split: $F_{\text{adj}} = (\text{bonus\_num} + \text{held\_den}) / \text{held\_den}$; $K_{\text{new}} = \text{round\_tick}(K_{\text{old}} / F_{\text{adj}})$; $L_{\text{new}} = \text{round}(L_{\text{old}} \cdot F_{\text{adj}})$.
  4. **Extraordinary Dividend F&O Adjustment (SEBI threshold: $D_{\text{div}} / P_{\text{close\_decl}} \ge 0.02$, bi-temporally versioned because threshold was `>= 0.05` prior to June 2022):**
     - **Options:** Reduce every open strike by exact dividend amount: $K_{\text{new}} = \max(\text{tick\_size},\; \text{round\_tick}(K_{\text{old}} - D_{\text{div}}))$; market lot $L_{\text{new}} = L_{\text{old}}$ (unchanged).
     - **Futures:** Reduce prior day's settlement base price: $F_{\text{base\_new}} = F_{\text{settle\_prev}} - D_{\text{div}}$; market lot $L_{\text{new}} = L_{\text{old}}$.
     - **Total-Return Back-Adjustment Factor (EQ charts):** $F_{\text{div}} = (P_{\text{cum}} - D_{\text{div}}) / P_{\text{cum}}$.
  5. **Demerger Cost Split (`DEMERGER`, Sec 47(vid)):** Record company-published `demerged_cost_bps` (`0..=10_000`) and `target_isin` in `corporate_actions` so [C21](C21_indian_itr_tax_accounting.md) allocates `(10_000 - demerged_cost_bps) / 10_000` of cost basis to the parent ISIN and `demerged_cost_bps / 10_000` to `target_isin` while preserving the original `buy_date`.
  6. **Sec 112A Grandfathering Reference (`grandfathered_fmv_20180131`):** Persist verified `2018-01-31` highest traded prices (`fmv_high_1e4`) per listed ISIN (Sec 55(2)(ac)), queried directly by [C21](C21_indian_itr_tax_accounting.md) for pre-`2018-02-01` equity disposals.
- **Outputs:** Deterministic `CorporateActionAdjustment` records, `entity_id` lookups, and `fmv_2018_01_31(isin)` lookups.
- **Error Cases:** Ratio denominator `<= 0`, `demerged_cost_bps` outside `[0..10_000]`, or `F_adj <= 0` -> rejected by Postgres `CHECK` constraint and validator; alerts `P1`.

#### `FR-C10-06` — Point-in-Time `as_of(effective_ts, knowledge_ts)` Semantics & Immutable Snapshots
- **Inputs:** Two UTC nanosecond timestamps `(effective_ts, knowledge_ts)` plus rule domain key.
- **Processing Logic:**
  1. SQL & in-memory lookup evaluates `valid_range @> effective_ts AND known_range @> knowledge_ts`.
  2. **Backtest Default:** Always passes `as_of(event_ts, event_ts)` so a rule announced on `2024-07-23` effective `2024-10-01` is invisible during a `2024-06-01` backtest and takes effect precisely at `2024-10-01 00:00:00 IST`.
  3. **What-If / Future Circular Impact Mode:** Passes `as_of(future_effective_ts, now_utc_ts)` to simulate tomorrow's announced circular under today's knowledge.
  4. Compile active & historical rules into a sorted immutable `RulesSnapshot` (`Arc<RulesSnapshot>`) in Rust memory with a deterministic 64-char Blake3 `rules_snapshot_hash` pinned into every [C09](C09_unified_deterministic_kernel.md) run and [C13](C13_medallion_data_pipeline.md) dataset snapshot.
- **Outputs:** `O(log N)` binary-searched rule values (`< 100 ns`).

#### `FR-C10-07` — Upcoming Circular Radar (`T-7d`, `T-3d`, `T-1d`) & Audited Manual Override
- **Inputs:** Daily `07:30 IST` C11 job scanning all current rows (`upper(known_range) = 'infinity'`) where `lower(valid_range) > now()` and `lower(valid_range) <= now() + INTERVAL '7 days'`.
- **Processing Logic:**
  1. Bucket each upcoming change into milestone `T-7d` (`(144h..168h]`), `T-3d` (`(48h..72h]`), or `T-1d` (`(0h..24h]`). Deduplicate so each `(rule_id, milestone)` fires exactly once.
  2. Cross-query [C18](C18_lifecycle_broker_approval_gates.md) active/certified strategies, [C02](C02_oms_l5_simulator.md) open positions, and [C16](C16_user_constraints_policy_engine.md) capital/lot caps to compute a structured `CircularImpactReport`:
     - `affected_strategy_ids`, `open_position_count`, `min_lot_notional_delta_pct`, `breaches_c16_max_risk_per_trade`, and `requires_c18_regate` (`true` if lot size increases `> 20%`, expiry weekday changes, or strategy's minimum 1-lot risk exceeds C16 cap).
  3. Dispatch [C12](C12_notification_alerting_engine.md) alert (`P2` at `T-7d`, `P1` at `T-3d` and `T-1d`).
  4. **Audited Manual Override UI:** Allow operator to insert emergency circular or holiday overrides via `api-gateway` (`TOTP` + mandatory `reason >= 12 chars` + `source_circular_ref`), closing the superseded row's `known_range` upper bound (`superseded_at = now()`) and inserting the new revision atomically inside `app-audit`.
- **Outputs:** `circular_impact_reports` rows, C12 alerts, and hot-reloaded `RulesSnapshot` broadcast via NATS `tf.rules.snapshot.updated`.

### 2.2 Non-Functional Requirements & SLA Table
| ID | Metric | Target SLA | Verification Method |
|---|---|---|---|
| `NFR-C10-01` | In-memory `rules.as_of(eff, know)` lookup latency | `< 100 ns` p99 (`< 35 ns` p50) | Criterion microbenchmark on 50,000-row snapshot |
| `NFR-C10-02` | Snapshot compilation & Blake3 hash build time | `< 250 ms` for 10-year rules ledger | Integration benchmark on PostgreSQL 17 |
| `NFR-C10-03` | Calendar & fee historical coverage | `2018-01-01` through `current_year + 1` | Schema seed & completeness test |
| `NFR-C10-04` | Overlapping rule conflicts in DB | `0` rows (hard DB `EXCLUDE USING gist`) | Postgres conflict insertion test suite |
| `NFR-C10-05` | Audit trail completeness on rule writes | `100%` recorded in `app-audit` | Transactional trigger + integration audit test |
| `NFR-C10-06` | Memory footprint of in-memory `RulesSnapshot` | `< 32 MiB` resident RAM | Heap profiler during 10-year ledger load |

### 2.3 Configuration & Tuning Reference
| Key Name | Type | Default | Unit | Valid Range | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `TF_C10_PREOPEN_ORDER_CUTOFF_GUARD_SEC` | `u16` | `5` | seconds | `[1..30]` | Blocks new EQ pre-open entries at `09:07:00 - val` (`09:06:55` default) before random close. |
| `TF_C10_MIS_WARNING_LEAD_MIN` | `u16` | `20` | minutes | `[5..60]` | Emits `MIS_WARNING` at `continuous_end - val` (`15:10 IST` for `15:30` NSE close). |
| `TF_C10_MIS_HARD_CUTOFF_LEAD_MIN` | `u16` | `15` | minutes | `[5..30]` | Emits `MIS_CUTOFF` at `continuous_end - val` (`15:15 IST` NSE; `23:15`/`23:40` MCX); must be `< MIS_WARNING_LEAD_MIN`. |
| `TF_C10_AMO_SAFETY_BUFFER_SEC` | `u16` | `120` | seconds | `[30..600]` | Rejects AMO orders within `val` seconds of broker AMO cutoff; `== cutoff - val` rejected. |
| `TF_C10_EXTRA_DIV_THRESHOLD_PCT` | `f64` | `2.0` | percent | `[0.5..10.0]` | Default SEBI current threshold (`>= 2.0%` triggers F&O adjustment; historical dates read bi-temporal rule row). |
| `TF_C10_RADAR_HORIZON_DAYS` | `u16` | `7` | days | `[1..30]` | Upcoming Circular Radar scans `lower(valid_range) <= now() + val days`. |
| `TF_C10_RADAR_REGATE_LOT_DELTA_PCT` | `f64` | `20.0` | percent | `[5.0..100.0]` | Sets `requires_c18_regate = true` if `|new_lot - old_lot| / old_lot * 100 >= val`. |
| `TF_C10_FRESHNESS_MAX_AGE_HOURS` | `u16` | `20` | hours | `[1..48]` | Pre-market check fails if latest daily sync (`ban_list`, `corp_actions`) is older than `val` hours. |
| `TF_C10_OVERRIDE_MIN_REASON_CHARS` | `usize` | `12` | chars | `[8..100]` | Manual override API returns HTTP `422` if trimmed reason length `< val`. |
| `TF_C10_DEFAULT_RISK_FREE_RATE_BPS` | `u32` | `680` | bps | `[100..1500]` | Fallback India 91-day T-Bill rate (`6.80%`) if bi-temporal rate table lacks exact date entry. |

---

## 3. Out of Scope

| Excluded Responsibility | Owning Component | Boundary Contract |
|---|---|---|
| Downloading raw CSV/XLS/XML files from NSE/BSE/MCX portals and archiving raw Bronze copies | [C13 Medallion Data Pipeline](C13_medallion_data_pipeline.md) | C13 connectors save untouched files to Bronze and pass parsed typed payloads to C10's ingestion validator. |
| Calculating rupee brokerage, GST, STT sums per fill, or SPAN margin requirements | [C03 Indian RMS & SPAN](C03_indian_rms_span_charges.md) | C03 queries C10's `bitemporal_fee_schedules` and `surveillance_lists` via `as_of(ts)`. |
| Executing cron timers, DAG retries, or lane pausing against C10 calendars | [C11 Resumable Job Engine](C11_resumable_job_workflow_engine.md) | C11 asks C10 for `next_session_transition(exchange, segment, offset)` to compute exact UTC wakeups. |
| Applying corporate action adjustments to FIFO equity tax lots and Schedule 112A | [C21 Indian ITR Tax Engine](C21_indian_itr_tax_accounting.md) | C21 reads C10's `corporate_actions` and `symbol_lineage` (`entity_id`) tables. |
| Translating broker-specific daily numeric tokens to `InstrumentKey` | [C01 Broker Gateway](C01_broker_gateway_market_data.md) | C01 cross-checks its daily broker master against C10's `LOT_SIZE`/`FREEZE_QTY`/`TICK_SIZE`. |
| Sending Telegram/PWA/Email alert messages | [C12 Notification & Alerting](C12_notification_alerting_engine.md) | C10 publishes structured `CircularImpactReport` events to C12; C12 handles delivery and failover. |

---

## 4. Assumptions & Verified Preconditions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Precondition | Verification Mechanism & Cadence | Deterministic Fallback if Violated |
|---|---|---|---|
| `PRE-C10-01` | PostgreSQL 17 has the `btree_gist` extension installed for bi-temporal exclusion indexes. | Checked in `migrator` and at `tf-rules` pool boot (`SELECT 1 FROM pg_extension WHERE extname = 'btree_gist'`). | Hard boot abort with explicit migration error; never start without overlap protection. |
| `PRE-C10-02` | `jiff 1.1.1` bundled IANA timezone database (behind `tf-core::time`) includes current `Asia/Kolkata` and `America/New_York` DST rules. | Startup self-test asserting US spring-forward (`23:30 IST`) and fall-back (`23:55 IST`) dates for current and next year. | Hard boot abort if timezone assertion fails; prevents silent 25-minute MCX blind spot. |
| `PRE-C10-03` | Daily surveillance (`FNO_BAN`), freeze quantity, and corporate action feeds synced before `08:45 IST`. | Pre-market freshness check (`last_sync_ts >= now() - 20 h` AND `ban_list_date == today_ist`). | Fail conservative: fire `P1` C12 alert, block opening *new* stock F&O entries until ban list is fresh, allow exits/hedges. |
| `PRE-C10-04` | Annual holiday calendars for NSE, BSE, and MCX cover today through `+30 days`. | Daily `07:30 IST` coverage check verifying `max(calendar_date) >= today + 30 days` for all 3 exchanges. | Fire `P2` alert at `<= 30 days` (`P1` at `<= 7 days`); prompt operator to ingest next year's exchange holiday circular. |
| `PRE-C10-05` | Active statutory fee schedule and income-tax rules cover all enabled segments (`EQ`, `FNO`, `COM`) and active FYs with zero gaps. | Snapshot compiler verifies continuous `valid_range` coverage across `bitemporal_fee_schedules` AND runs `verify_tax_rule_continuity(fy_start, fy_end)` over `bitemporal_tax_rules` (`PRE-C21-01`). | Reject snapshot publish; keep prior valid snapshot and fire `P0` C12 alert blocking live orders on unpriced segments or FY tax computation. |

---

## 5. Omissions & Planned Deferrals

### 5.1 Confirmation of Zero v1 Specification Omissions
Every Indian exchange session window (NSE/BSE Pre-Open random close, Continuous, MIS cutoffs, Closing, MCX Morning/Evening US-DST switch, Muhurat, Special Saturday), all 3 live brokers' AMO windows (`Dhan=F&O`, `Zerodha=EQ`, `Fyers=MCX`), PostgreSQL `EXCLUDE USING gist` bi-temporal DDL, complete statutory fee schedule, corporate action adjustment math, `entity_id` lineage, `as_of(effective_ts, knowledge_ts)` semantics, **`T-7d/T-3d/T-1d` Upcoming Circular Radar**, and the **semi-automated exchange circular PDF draft extractor (`lopdf`/`pdf-extract`, human-gated TOTP commit)** are **100% specified and included in v1** with zero omissions.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Unattended Auto-Commit of Parsed Exchange PDF Circulars:** Permanently prohibited by design (`RFC-C10-02`). The **semi-automated exchange circular PDF draft extractor (`lopdf` / `pdf-extract` pure-Rust parser)** ships **inside v1** strictly producing *unapplied drafts* (`draft_source = "PDF_EXTRACT_DRAFT"` / `"LLM_DRAFT"`) that can **never** commit to PostgreSQL without explicit operator diff review and TOTP approval.
- **International Exchange & Broker-Plan Extensions (Schema-Ready in v1):** `market_holidays.exchange`/`tz_name` and optional `bitemporal_fee_schedules.broker_id` scoping are built directly into v1 `m0007` DDL with zero future migration required.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crate & Module Layout
```text
crates/tf-rules/src/
├── lib.rs                 # RulesSnapshot (immutable Arc), Blake3 rules_snapshot_hash builder
├── calendar.rs            # NSE/BSE/MCX session state machine, US-DST MCX close resolver, Muhurat/Saturday slots
├── amo.rs                 # Per-broker AMO window evaluator & safety buffer guard
├── bitemporal.rs          # as_of(effective_ts, knowledge_ts) binary-search index & interval validation
├── fees.rs                # Statutory fee schedule loader & gapless coverage validator
├── corporate_actions.rs   # entity_id lineage resolver, Split/Bonus/Extra-Div F&O strike & lot adjustment math
├── radar.rs               # T-7d / T-3d / T-1d Upcoming Circular Radar & C16/C18 impact analyzer
└── repo.rs                # PostgreSQL 17 sqlx repository + atomic superseding write helper (app-audit)
services/
├── event-worker/          # Runs C11 daily C10 sync jobs (07:30 & 08:35 IST) + Upcoming Circular Radar
└── api-gateway/           # Exposes /api/v1/rules/* read endpoints + TOTP-gated manual override endpoint
```

### 6.2 Core Rust Structs, Enums & Traits
```rust
#[repr(u8)]
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub enum SessionPhase {
    Holiday = 0,
    PreMarketPrep = 1,
    PreOpenEntry = 2,        // 09:00:00 - 09:07:00 IST (orders blocked after 09:06:55)
    PreOpenRandomClose = 3,  // 09:07:00 - 09:08:00 IST
    PreOpenMatch = 4,        // 09:08:00 - 09:12:00 IST
    PreOpenBuffer = 5,       // 09:12:00 - 09:15:00 IST
    Continuous = 6,          // NSE/BSE 09:15-15:30; MCX Morning 09:00-17:00 & Evening 17:00-23:30/23:55
    MisWarning = 7,          // 15:10 IST (NSE/BSE); close - 25m (MCX)
    MisCutoff = 8,           // 15:15-15:20 IST (NSE/BSE); close - 15m (MCX)
    CloseCalc = 9,           // 15:30-15:40 IST (EQ)
    ClosingSession = 10,     // 15:40-16:00 IST (EQ post-close orders)
    PostClose = 11,
    AmoWindow = 12,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BiTemporalPoint {
    pub effective_ts_ns: i64,  // UTC nanoseconds: when rule applies in the real world
    pub knowledge_ts_ns: i64,  // UTC nanoseconds: when TrueFill knew about the rule
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum SttExerciseBase { IntrinsicValue, ContractValue } // CONTRACT_VALUE pre-2019-09-01; INTRINSIC_VALUE from 2019-09-01

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct McxTenderSchedule {
    pub ramp_bps: [u16; 4],            // [T-5: 2500, T-4: 5000, T-3: 7500, T-2: 10000]
    pub autoclose_ist: String,         // Default "T-2 21:00"
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContractRule {
    pub lot_size: u32,
    pub tick_size_1e4: i64,            // Price(1e-4 INR), e.g., 500 = ₹0.05
    pub strike_step_1e4: i64,          // e.g., NIFTY 500_000 (₹50), BANKNIFTY 1_000_000 (₹100) for C02
    pub freeze_qty: u32,
    pub expiry_weekday: u8,            // 1=Mon .. 5=Fri
    pub is_weekly_enabled: bool,
    pub physical_delivery_ramp_bps: Option<[u16; 5]>, // [T-4:1000, T-3:2500, T-2:4500, T-1:7000, T-0:10000] for C03
    pub stock_fno_roll_cutoff_ist: Option<String>,    // Default "T-4 14:00" for C07 stock F&O rolls
    pub mcx_tender_schedule: Option<McxTenderSchedule>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaxRuleSet {
    pub stcg_111a_rate_bps: u16,               // 1500 (<= 2024-07-22) | 2000 (>= 2024-07-23)
    pub ltcg_112a_rate_bps: u16,               // 1000 (<= 2024-07-22) | 1250 (>= 2024-07-23)
    pub ltcg_112a_exemption_paise: i64,        // 10_000_000 (₹1L) | 12_500_000 (₹1.25L)
    pub cg_surcharge_cap_bps: u16,             // 1500 (15.0% max surcharge on Sec 111A/112A)
    pub health_ed_cess_bps: u16,               // 400 (4.0% cess)
    pub sec_44ab_digital_limit_paise: i64,     // 10_000_000_000 (₹10 Cr at >=95% digital)
    pub sec_44ab_non_digital_limit_paise: i64, // 1_000_000_000 (₹1 Cr)
    pub sec_44ad_limit_paise: i64,             // 2_000_000_000 (₹2 Cr) | 3_000_000_000 (₹3 Cr <=5% cash)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CorporateActionResult {
    pub entity_id: uuid::Uuid,
    pub price_divisor: f64,            // P_adj = P_raw / price_divisor
    pub qty_multiplier: f64,           // Q_adj = Q_raw * qty_multiplier
    pub fno_strike_sub_1e4: i64,       // Non-zero for EXTRA_DIV (>= 2%): K_new = K_old - fno_strike_sub_1e4
    pub fno_lot_multiplier: f64,       // >1.0 for SPLIT/BONUS; 1.0 for EXTRA_DIV
    pub demerged_cost_bps: Option<u16>,// 0..=10_000 bps allocated to target_isin for C21 Sec 47(vid)
    pub target_isin: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActiveSessionState {
    pub nse_eq: SessionPhase,
    pub nse_fno: SessionPhase,
    pub bse_eq: SessionPhase,
    pub bse_fno: SessionPhase,
    pub mcx_com: SessionPhase,
    pub mcx_agri: SessionPhase,
    pub any_live_exchange_active: bool,
    pub is_quiet_hours: bool,          // Drives C12 P2/P3 quiet-hours suppression
    pub next_transition_utc: chrono::DateTime<chrono::Utc>,
}

/// Calendar facade consumed directly by C11 (PRE-C11-02, Cron DSL, Lane 3 preemption) and C12 (quiet hours).
pub trait C10Calendar: Send + Sync {
    fn verify_coverage(&self, from: chrono::NaiveDate, to: chrono::NaiveDate) -> Result<(), RulesError>;
    fn next_fire_utc(&self, spec: &MarketTriggerSpec, after: chrono::DateTime<chrono::Utc>) -> Result<Option<chrono::DateTime<chrono::Utc>>, RulesError>;
    fn active_session_state(&self, now: chrono::DateTime<chrono::Utc>) -> ActiveSessionState;
}

pub trait RulesProvider: C10Calendar + Send + Sync {
    fn snapshot_hash(&self) -> [u8; 32];
    fn session_phase(&self, exchange: Exchange, segment: Segment, utc_ts_ns: i64) -> SessionPhase;
    fn mcx_evening_close_ist_sec(&self, trading_date: chrono::NaiveDate) -> u32; // 84_600 (23:30) or 86_100 (23:55)
    fn amo_eligibility(&self, broker: BrokerId, exchange: Exchange, segment: Segment, utc_ts_ns: i64) -> AmoEligibility;
    fn contract_rule_as_of(&self, exchange: Exchange, segment: Segment, underlying: &str, at: BiTemporalPoint) -> Option<ContractRule>;
    fn fee_schedule_as_of(&self, exchange: Exchange, segment: Segment, at: BiTemporalPoint) -> Result<FeeSchedule, RulesError>;
    fn tax_rules_as_of(&self, transfer_date: chrono::NaiveDate, knowledge_ts_ns: i64) -> Result<TaxRuleSet, RulesError>;
    fn verify_tax_rule_continuity(&self, fy_start: chrono::NaiveDate, fy_end: chrono::NaiveDate) -> Result<(), RulesError>;
    fn fmv_2018_01_31(&self, isin: &str) -> Option<i64>; // Highest traded Price(1e-4) on 2018-01-31 for C21 Sec 112A
    fn is_fno_banned(&self, exchange: Exchange, symbol: &str, trading_date: chrono::NaiveDate) -> bool;
    fn resolve_entity_id(&self, exchange: Exchange, symbol: &str, at: BiTemporalPoint) -> Option<uuid::Uuid>;
}
```

### 6.3 Storage, Cache & Stream Contracts

#### PostgreSQL 17 Bi-Temporal DDL (`crates/app-migrations/src/m0007_tf_extensions_and_c10_bitemporal_rules.rs`)
```sql
CREATE EXTENSION IF NOT EXISTS btree_gist;

CREATE TABLE market_holidays (
    holiday_id      UUID PRIMARY KEY,
    exchange        TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    segment         TEXT NOT NULL CHECK (segment IN ('EQ', 'FNO', 'COM', 'AGRI')),
    trading_date    DATE NOT NULL,
    session_type    TEXT NOT NULL CHECK (session_type IN (
        'FULL_HOLIDAY','MORNING_CLOSED_EVENING_OPEN','HALF_DAY','MUHURAT','SPECIAL_OPEN','SETTLEMENT_HOLIDAY'
    )),
    source_ref      TEXT NOT NULL,
    known_range     TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    CHECK (NOT isempty(known_range) AND lower_inc(known_range) AND NOT upper_inc(known_range)),
    CONSTRAINT ex_holidays_no_overlap EXCLUDE USING gist (
        exchange WITH =, segment WITH =, trading_date WITH =, known_range WITH &&
    )
);

CREATE TABLE market_session_slots (
    slot_id         UUID PRIMARY KEY,
    holiday_id      UUID NOT NULL REFERENCES market_holidays(holiday_id) ON DELETE CASCADE,
    slot_index      SMALLINT NOT NULL CHECK (slot_index >= 1),
    pre_open_ist    TIME,
    open_ist        TIME NOT NULL,
    mis_warn_ist    TIME NOT NULL,
    mis_cutoff_ist  TIME NOT NULL,
    close_ist       TIME NOT NULL,
    CHECK (open_ist < mis_warn_ist AND mis_warn_ist <= mis_cutoff_ist AND mis_cutoff_ist < close_ist),
    UNIQUE (holiday_id, slot_index)
);

CREATE TABLE broker_session_windows (
    window_id       UUID PRIMARY KEY,
    broker_id       SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 4, 5)),
    exchange        TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    segment         TEXT NOT NULL CHECK (segment IN ('EQ', 'FNO', 'COM', 'AGRI')),
    amo_open_ist    TIME NOT NULL,
    amo_close_ist   TIME NOT NULL,
    mis_cutoff_ist  TIME NOT NULL,
    allow_settle_hol BOOLEAN NOT NULL DEFAULT FALSE,
    valid_range     TSTZRANGE NOT NULL,
    known_range     TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    source_ref      TEXT NOT NULL,
    CHECK (NOT isempty(valid_range) AND lower_inc(valid_range) AND NOT upper_inc(valid_range)),
    CHECK (NOT isempty(known_range) AND lower_inc(known_range) AND NOT upper_inc(known_range)),
    CONSTRAINT ex_broker_win_no_overlap EXCLUDE USING gist (
        broker_id WITH =, exchange WITH =, segment WITH =, valid_range WITH &&, known_range WITH &&
    )
);

CREATE TABLE bitemporal_contract_rules (
    rule_id         UUID PRIMARY KEY,
    exchange        TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    segment         TEXT NOT NULL CHECK (segment IN ('EQ', 'FNO', 'COM', 'AGRI')),
    underlying      TEXT NOT NULL,
    rule_kind       TEXT NOT NULL CHECK (rule_kind IN (
        'LOT_SIZE','TICK_SIZE','STRIKE_STEP','FREEZE_QTY','EXPIRY_RULE',
        'PHYSICAL_DELIVERY_RAMP','STOCK_FNO_ROLL_CUTOFF_IST','MCX_TENDER_SCHEDULE',
        'RISK_FREE_RATE','EXTRA_DIV_PCT'
    )),
    value_json      JSONB NOT NULL,
    valid_range     TSTZRANGE NOT NULL,
    known_range     TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    source_ref      TEXT NOT NULL,
    override_by     TEXT,
    override_reason TEXT,
    CHECK (NOT isempty(valid_range) AND lower_inc(valid_range) AND NOT upper_inc(valid_range)),
    CHECK (NOT isempty(known_range) AND lower_inc(known_range) AND NOT upper_inc(known_range)),
    CONSTRAINT ex_contract_rules_no_overlap EXCLUDE USING gist (
        exchange WITH =, segment WITH =, underlying WITH =, rule_kind WITH =,
        valid_range WITH &&, known_range WITH &&
    )
);

CREATE TABLE bitemporal_fee_schedules (
    fee_id          UUID PRIMARY KEY,
    exchange        TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    segment         TEXT NOT NULL CHECK (segment IN ('EQ', 'FNO', 'COM', 'AGRI')),
    instrument_kind TEXT NOT NULL CHECK (instrument_kind IN ('EQ_CNC','EQ_MIS','FUT','OPT','OPT_EXERCISE','ALL')),
    side            TEXT NOT NULL CHECK (side IN ('BUY','SELL','BOTH')),
    fee_kind        TEXT NOT NULL CHECK (fee_kind IN ('STT','CTT','EXCHANGE_TXN','SEBI_FEE','STAMP_DUTY','IPFT','GST')),
    rate_1e8        BIGINT NOT NULL CHECK (rate_1e8 >= 0),
    stt_exercise_base TEXT CHECK (stt_exercise_base IN ('INTRINSIC_VALUE', 'CONTRACT_VALUE')),
    gst_taxable     BOOLEAN NOT NULL,
    valid_range     TSTZRANGE NOT NULL,
    known_range     TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    source_ref      TEXT NOT NULL,
    CHECK (NOT isempty(valid_range) AND lower_inc(valid_range) AND NOT upper_inc(valid_range)),
    CHECK (NOT isempty(known_range) AND lower_inc(known_range) AND NOT upper_inc(known_range)),
    CONSTRAINT ex_fee_sched_no_overlap EXCLUDE USING gist (
        exchange WITH =, segment WITH =, instrument_kind WITH =, side WITH =, fee_kind WITH =,
        valid_range WITH &&, known_range WITH &&
    )
);

CREATE TABLE bitemporal_tax_rules (
    tax_rule_id     UUID PRIMARY KEY,
    rule_scope      TEXT NOT NULL CHECK (rule_scope IN ('INDIVIDUAL', 'HUF', 'ALL')),
    tax_rule_kind   TEXT NOT NULL CHECK (tax_rule_kind IN (
        'STCG_111A_RATE_BPS','LTCG_112A_RATE_BPS','LTCG_112A_EXEMPTION_PAISE',
        'CG_SURCHARGE_CAP_BPS','HEALTH_ED_CESS_BPS',
        'SEC_44AB_DIGITAL_LIMIT_PAISE','SEC_44AB_NON_DIGITAL_LIMIT_PAISE',
        'SEC_44AD_STANDARD_LIMIT_PAISE','SEC_44AD_CASH_LTE5PCT_LIMIT_PAISE'
    )),
    value_i64       BIGINT NOT NULL CHECK (value_i64 >= 0), -- Exact bps (e.g. 1500/2000/1000/1250/400) or Paise
    valid_range     TSTZRANGE NOT NULL,                    -- e.g. [2024-07-23 00:00:00+05:30, infinity)
    known_range     TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    source_ref      TEXT NOT NULL,                         -- e.g. 'FINANCE_ACT_NO2_2024_SEC_111A_112A'
    CHECK (NOT isempty(valid_range) AND lower_inc(valid_range) AND NOT upper_inc(valid_range)),
    CHECK (NOT isempty(known_range) AND lower_inc(known_range) AND NOT upper_inc(known_range)),
    CONSTRAINT ex_tax_rules_no_overlap EXCLUDE USING gist (
        rule_scope WITH =, tax_rule_kind WITH =, valid_range WITH &&, known_range WITH &&
    )
);

CREATE TABLE surveillance_lists (
    trading_date DATE NOT NULL, exchange TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    symbol TEXT NOT NULL, flag TEXT NOT NULL CHECK (flag IN ('FNO_BAN','ASM_1','ASM_2','GSM_1','GSM_2','ESM_1','ESM_2','CIRCUIT_BAND')),
    mwpl_pct REAL CHECK (mwpl_pct >= 0.0), lower_band_1e4 BIGINT, upper_band_1e4 BIGINT,
    synced_at TIMESTAMPTZ NOT NULL DEFAULT now(), PRIMARY KEY (trading_date, exchange, symbol, flag)
);
CREATE TABLE symbol_lineage (
    lineage_id UUID PRIMARY KEY, entity_id UUID NOT NULL,
    exchange TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')), symbol TEXT NOT NULL, isin TEXT NOT NULL,
    valid_range TSTZRANGE NOT NULL, known_range TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    CHECK (NOT isempty(valid_range) AND lower_inc(valid_range) AND NOT upper_inc(valid_range)),
    CHECK (NOT isempty(known_range) AND lower_inc(known_range) AND NOT upper_inc(known_range)),
    CONSTRAINT ex_symbol_lineage_no_overlap EXCLUDE USING gist (exchange WITH =, symbol WITH =, valid_range WITH &&, known_range WITH &&)
);
CREATE TABLE corporate_actions (
    action_id UUID PRIMARY KEY, entity_id UUID NOT NULL, exchange TEXT NOT NULL CHECK (exchange IN ('NSE','BSE')),
    symbol_old TEXT NOT NULL, symbol_new TEXT NOT NULL, isin TEXT NOT NULL, target_isin TEXT, ex_date DATE NOT NULL,
    action_type TEXT NOT NULL CHECK (action_type IN ('SPLIT','BONUS','EXTRA_DIV','ORDINARY_DIV','RENAME','MERGER','DEMERGER')),
    ratio_num BIGINT NOT NULL DEFAULT 1 CHECK (ratio_num > 0), ratio_den BIGINT NOT NULL DEFAULT 1 CHECK (ratio_den > 0),
    dividend_1e4 BIGINT NOT NULL DEFAULT 0 CHECK (dividend_1e4 >= 0), decl_close_1e4 BIGINT NOT NULL DEFAULT 0 CHECK (decl_close_1e4 >= 0),
    demerged_cost_bps INTEGER CHECK (demerged_cost_bps BETWEEN 0 AND 10000),
    fno_adjusted BOOLEAN NOT NULL DEFAULT FALSE, known_range TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    source_ref TEXT NOT NULL
);
CREATE TABLE grandfathered_fmv_20180131 (
    isin             TEXT PRIMARY KEY CHECK (isin ~ '^IN[A-Z0-9]{10}$'),
    entity_id        UUID NOT NULL,
    exchange         TEXT NOT NULL CHECK (exchange IN ('NSE','BSE')),
    symbol_on_date   TEXT NOT NULL,
    fmv_high_1e4     BIGINT NOT NULL CHECK (fmv_high_1e4 > 0), -- Highest traded price on 2018-01-31 (Sec 55(2)(ac))
    source_ref       TEXT NOT NULL,
    verified_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE circular_impact_reports (
    report_id UUID PRIMARY KEY, rule_id UUID NOT NULL, milestone TEXT NOT NULL CHECK (milestone IN ('T-7d','T-3d','T-1d')),
    effective_from TIMESTAMPTZ NOT NULL, impact_json JSONB NOT NULL, emitted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (rule_id, milestone)
);
```

#### Valkey Keys & NATS Subjects
- **Valkey Keys (`tf:<domain>:<key>`):**
  - `tf:rules:snapshot:latest_hash` -> 64-char Blake3 `rules_snapshot_hash` (updated atomically on rule change).
  - `tf:rules:session:{exchange}:{segment}` -> cached current `SessionPhase` + `next_transition_utc_ns` (TTL `300 s`).
- **NATS Subjects (`tf.<domain>.<entity>`):**
  - `tf.rules.snapshot.updated` -> `{rules_snapshot_hash, changed_tables, published_at_ns}` triggering live snapshot hot-reload in `trading-engine`, `market-ingestor`, and `research-worker`.
  - `tf.rules.session.transition` -> `{exchange, segment, from_phase, to_phase, utc_ts_ns}` driving C01/C09/C11/C12 session reactions.
  - `tf.rules.circular.radar` -> `CircularImpactReport` events routed into [C12](C12_notification_alerting_engine.md) and UI Action Center.

### 6.4 Internal & OpenAPI 3.1 Interfaces
| Interface | Method / Path | Request / Payload | Response / Error Codes |
|---|---|---|---|
| **Point-in-Time Rule Query** | `GET /api/v1/rules/as-of` | `?exchange=NSE&segment=FNO&underlying=NIFTY&effective_ts=...&knowledge_ts=...` | `200 OK {rules_snapshot_hash, contract_rule, fee_schedule, session_phase, surveillance_flags}` / `404 RULE_NOT_FOUND` |
| **Session & AMO Check** | `GET /api/v1/rules/session` | `?exchange=MCX&segment=COM&broker_id=1&ts_ns=...` | `200 OK {phase, mcx_close_ist, next_transition_ns, amo_eligibility}` |
| **Upcoming Circular Radar** | `GET /api/v1/rules/upcoming` | `?horizon_days=30` | `200 OK` list of upcoming circulars with `days_until_effective`, `impact_json`, and `requires_c18_regate` |
| **Audited Manual Override** | `POST /api/v1/rules/overrides` | `{table, key_fields, value_json, valid_from, valid_until, source_circular_ref, reason, operator_totp}` | `201 Created {rule_id, superseded_rule_id, rules_snapshot_hash}` / `401 INVALID_TOTP` / `409 OVERLAP_REJECTED` / `422 REASON_TOO_SHORT` |

### 6.5 Cross-Cluster Integration & Handshake Matrix

| Peer Component | Direction | Exact Handshake Channel (NATS / Valkey / SQL / Trait) | Contract Invariant & Payload | Failure-Propagation Behavior |
|---|---|---|---|---|
| **[C13 Lakehouse](C13_medallion_data_pipeline.md)** | Bidirectional | Upstream raw exchange files (Bronze -> C10 validator); Downstream `rules_snapshot_hash` (`[u8; 32]`) bound into C13 `lakehouse_snapshots`; NATS `tf.rules.snapshot.updated` | Every sealed C13 dataset snapshot binds C10's 32-byte Blake3 `rules_snapshot_hash`; C13 resampler anchors time bars strictly to C10 `continuous_start_ist`. | Exchange CSV schema drift halts Silver/C10 parse while preserving untouched Bronze file and retaining prior verified `RulesSnapshot` (`P1`). |
| **[C01 Broker Gateway](C01_broker_gateway_market_data.md)** | Downstream Consumer | NATS `tf.rules.snapshot.updated`, `tf.rules.session.transition`; `RulesProvider::contract_rule_as_of` | Cross-checks daily broker instrument master (`lot_size`, `tick_size_1e4`, `freeze_qty`) and drives live WS zombie-socket/gap watchdogs per active `(exchange, segment)`. | Missing today's snapshot or lot-size conflict blocks automated live activation (`PRE-C01-04`) and fires C12 `P0`/`P1`. |
| **[C11 Jobs](C11_resumable_job_workflow_engine.md)** | Downstream Consumer | Rust `C10Calendar::{verify_coverage, next_fire_utc, active_session_state}`; NATS `tf.rules.session.transition`, `tf.rules.snapshot.updated` | Compiles Market-Calendar Cron DSL (`NSE_OPEN-30m`, `MCX_CLOSE+10m` US-DST), short-circuits holidays (`SKIPPED_HOLIDAY`), and triggers `08:45 IST` Lane 3 preemption. | If `verify_coverage(today, today+30d)` fails (`PRE-C11-02`), C11 emits C12 `P0` and suspends automatic cron firing until calendar is synced. |
| **[C03 RMS](C03_indian_rms_span_charges.md)** | Downstream Consumer | Rust `RulesProvider::{fee_schedule_as_of, contract_rule_as_of, is_fno_banned}` (`stt_exercise_base`, `physical_delivery_ramp`, `mcx_tender_schedule`) | Supplies gapless date-versioned STT/CTT/GST schedules (including pre-Sept-2019 `CONTRACT_VALUE` exercise STT), F&O MWPL ban lists, and `T-4..T-0` / MCX tender ramps. | Missing fee schedule (`PRE-C03-03`) rejects live orders fail-closed; stale ban list (`PRE-C10-03`) blocks new single-stock F&O entries while permitting exits. |
| **[C07 Position Mgmt](C07_position_management.md) & [C02 OMS](C02_oms_l5_simulator.md)** | Downstream Consumer | Rust `RulesProvider::contract_rule_as_of` (`strike_step_1e4`, `freeze_qty`, `stock_fno_roll_cutoff_ist = "T-4 14:00"`); `amo_eligibility` | Drives C02 `OptionsOrder` strike rounding, `SplitOrder` freeze slicing, AMO cutoffs, and C07 mandatory `T-4 14:00 IST` stock F&O pre-delivery rolls. | Missing contract spec rejects order/adjustment immediately (`PRE-C02-02` / `PRE-C07-03`) without defaulting to `lot_size = 1`. |
| **[C09 Kernel](C09_unified_deterministic_kernel.md) & [C12 Alerts](C12_notification_alerting_engine.md)** | Downstream Consumer | NATS `tf.rules.snapshot.updated`, `tf.rules.session.transition`, `tf.rules.circular.radar`; `C10Calendar::active_session_state` | Hot-swaps immutable `Arc<RulesSnapshot>` into C09 (`KernelEvent::RulesSpanUpdate`, priority `4`) for `< 100 ns` deterministic lookups; drives C12 quiet-hours and `T-7d/T-3d/T-1d` radar cards. | PostgreSQL outage leaves C09 serving resident `Arc<RulesSnapshot>` at `< 100 ns` uninterrupted; manual override API fails closed with `503`. |
| **[C21 Tax Engine](C21_indian_itr_tax_accounting.md)** | Downstream Consumer | SQL `bitemporal_tax_rules`, `corporate_actions` (`demerged_cost_bps`), `symbol_lineage`, `grandfathered_fmv_20180131`; `tax_rules_as_of`, `verify_tax_rule_continuity`, `fmv_2018_01_31` | Supplies date-versioned STCG/LTCG/112A rates (`2024-07-23` Budget split), surcharge cap `15%`, cess `4%`, Sec 44AB/44AD thresholds, demerger cost splits, and `2018-01-31` FMVs. | Any date gap in `bitemporal_tax_rules` aborts FY tax compute fail-closed (`PRE-C21-01`); missing demerger cost ratio flags `PENDING_COST_RATIO`. |
| **[C22 Screener](C22_autonomous_instrument_screener.md)** | Downstream Consumer | `surveillance_lists` (ASM/GSM/ESM/T2T/MWPL-ban), `corporate_actions`, `C10Calendar` | Supplies eligibility filters (`FR-C22-01`) excluding banned/surveilled/corporate-action-distorted names, and drives C22 daily (`16:45 IST`) & weekly (`Sunday 18:00 IST`) scheduled runs via C11. | Stale surveillance feed (`PRE-C10-03`) keeps prior universe active conservatively and skips destructive tier removals (`P1`). |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

- **Execution Plan & Beads:** [P1 — C10 Bi-Temporal Rules](../implementation_plan/phase1/P1_f1_c10_rules.md) (`tf-p1-f1`), [C10 / C11 / C12 / C13 Sub-Spec](subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md), and [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md).

#### Canonical Workspace Crate & Feature-Gated Architecture
Aligned verbatim with [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) and [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md), `crates/tf-rules` splits pure deterministic snapshot queries (linked into `tf-kernel` under `ARCH-01`) from PostgreSQL ingestion (gated behind Cargo feature `db` inside `services/event-worker` and `services/api-gateway`):

```text
crates/tf-rules/src/
├── lib.rs                 # RulesProvider + C10Calendar traits, feature-gated exports
├── bitemporal.rs          # BiTemporalPoint, half-open [) interval binary-search index (< 100 ns)
├── calendar.rs            # Per-(Exchange, Segment) schedules, Muhurat/Saturday slots, US-DST MCX via tf-core::time
├── amo.rs                 # Per-broker AMO windows & 120 s safety buffer evaluator
├── fees.rs                # bitemporal_fee_schedules (rate_1e8: i64, stt_exercise_base) & gapless coverage check
├── tax_rules.rs           # bitemporal_tax_rules (2024-07-23 Budget split, 44AB/44AD) & verify_tax_rule_continuity
├── corporate_actions.rs   # entity_id symbol_lineage, Split/Bonus/Extra-Div (>= 2%)/Demerger math, 2018-01-31 FMV
├── snapshot.rs            # Immutable Arc<RulesSnapshot> compiler & 32-byte BLAKE3 rules_snapshot_hash
├── radar.rs               # T-7d / T-3d / T-1d Upcoming Circular Radar & C16/C18 impact analyzer
└── repo.rs                # #[cfg(feature = "db")] SeaORM 2.0 atomic supersede writer + app-audit hook
services/
├── event-worker/          # Binary tf-event-worker | Docker truefill-event-worker (C11 daily sync & radar jobs)
└── api-gateway/           # Binary tf-api-gateway | Docker truefill-api-gateway (/api/v1/rules/* & TOTP overrides)
```

#### Verified `crates.io` OSS Dependencies (`deny.toml`-Compliant)
| Crate & Pinned Version | License (`deny.toml`) | Exact Role in C10 |
|---|---|---|
| `sea-orm 2.0` + `sea-orm-migration 2.0` | `MIT OR Apache-2.0` | Reversible `m0007` DDL (`btree_gist` `EXCLUDE USING gist`) and atomic superseding transactions (`db` feature). |
| `blake3 1.8.9` | `CC0-1.0 OR Apache-2.0` | Deterministic 32-byte `rules_snapshot_hash` pinned into C09, C13, C14, and C18. |
| `tf-core::time` (`jiff 1.1.1`) | `MIT OR Apache-2.0` | Strict facade for `Asia/Kolkata` and `America/New_York` US-DST MCX resolution (`app-*` stays on `chrono 0.4`). |
| `csv 1.3`, `quick-xml 0.37`, `zip 9.10.1` (`deflate`) | `MIT` | Deterministic parsing of NSE/BSE/MCX ban lists, lot/freeze masters, and holiday/circular feeds handed off from C13 Bronze. |
| `reqwest 0.13` (`rustls`), `async-nats 0.53`, `deadpool-redis 0.23` | `MIT OR Apache-2.0` / `Apache-2.0` | Envoy-proxied regulatory watch, `tf.rules.*` broadcast, and `tf:rules:*` safety-pool caching. |
| `serde 1.0`, `thiserror 2.0`, `uuid 1.30` (`v4,v7`) | `MIT OR Apache-2.0` | Typed rule payloads, closed `RulesError` enum, and deterministic audit identifiers. |

#### Explicit `rust-app-scaffold v1.2.3` Reuse & Anchoring
- **`app-migrations` (`FACTORY_ANCHOR`):** Registers `m0007_tf_extensions_and_c10_bitemporal_rules.rs` first at `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list`, installing `btree_gist`, `vector`, and `pg_duckdb` and creating all 11 C10 tables cleanly with reversible `down()` ([Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md)).
- **`app-pools` (`ARCH-05`) & `app-db`:** Supplies bounded PostgreSQL 17, Valkey 8.1 (`truefill-redis-safety` `noeviction` pool holding `tf:rules:snapshot:latest_hash`), and NATS 2.15 pools (`TF_GOVERNANCE_RISK` `DiscardNew`).
- **`app-auth` & `app-audit`:** Gates `POST /api/v1/rules/overrides` via RFC 6238 TOTP (`transit/keys/app-auth-totp`) and writes an immutable append-only `app-audit` record inside the exact PostgreSQL transaction closing the prior `known_range`.
- **`app-jobs` (C11) & `app-http`:** Runs daily `07:30`/`08:35 IST` syncs and circular radar on Lane 2 (`truefill-event-worker`); exposes OpenAPI 3.1 endpoints via `observe_router` + `--dump-openapi`.

#### Automated External Data Source Updaters (18 Sources Total — Zero Babysitting)
Directly mapped to [Async Eventing, Jobs & External Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) Section 4.3 and [SUB-C10-HIST-2021-2026](subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md) (`+4` new circular watchers `#15–#18` polling at `07:30 IST` daily + hourly intraday with SHA-256 receipts; every raw payload archived into [C13](C13_medallion_data_pipeline.md) Bronze before validation):
- **Updaters `#15–#18` (New Circular Watchers, `07:30 IST` + Hourly Intraday):** `#15` NSE Circular RSS/JSON Watcher, `#16` BSE Notice Board Watcher, `#17` MCX Circular Feed Watcher, and `#18` SEBI Derivative/Margin Circular Watcher. Deterministic updates auto-apply with `app-audit`; structural tax/STT/expiry/margin/ELM/lot-`>20%` shifts **stage** in `historical_rule_change_events` (`m0024`) with a `C12` P1 alert before `08:45 IST` pending operator TOTP review.
- **Updater #5 — NSE/BSE Daily MWPL & F&O Ban List (`18:00 IST` + `08:30 IST` verify):** `fo_secban_{DDMMYYYY}.csv` & `combineoi_{DDMMYYYY}.zip`; if delayed past `08:45 IST`, carries prior bans forward and flags prior `MWPL >= 85%` stocks as conservative `SOFT_BAN`.
- **Updater #6 — NSE/BSE Monthly Freeze Qty & Lot Size Master (1st trading day + Mon `08:30 IST`):** `qtyfreeze.xls`, `fo_mktlots.csv`, `sos_scheme.xls`; fallback cross-votes `>= 2/3` healthy broker masters (`Dhan`, `Zerodha`, `Fyers`) and blocks mismatched underlyings.
- **Updater #7 — NSE/BSE Corporate Actions (`08:30` & `17:30 IST`):** Splits, bonuses, extraordinary dividends (`>= 2%`), renames (`ZOMATO -> ETERNAL`), mergers, and demergers (`demerged_cost_bps`); NSE `403` falls back to BSE API + broker ISIN/symbol diff detector.
- **Updater #8 — Exchange Holiday, Muhurat & Special Session Calendars + US-DST (`Sun 06:00 IST` + daily `30 d` coverage check):** Reconciles NSE/BSE/MCX trading & settlement holidays and verifies `America/New_York` offsets.
- **Updater #13 — Statutory Fee & Union Budget Circular Watch (`19:00 IST` + Budget Day):** Strictly read-only advisory feed (`www.sebi.gov.in`, exchanges, `incometaxindia.gov.in`) emitting `circular_impact_reports` drafts (`P1`); **never auto-mutates** `bitemporal_fee_schedules` or `bitemporal_tax_rules`.
- **Updater #14 — Jan 31, 2018 Grandfathered FMV Integrity Check (1st of month `03:00 IST` & pre-C21 FY Lock):** Verifies full-table BLAKE3/SHA-256 digest of `grandfathered_fmv_20180131` (`P0` on tamper).

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Startup, Daily Sync & Upcoming Circular Radar Architecture
1. **Boot Validation:** `tf-rules` verifies `btree_gist`, runs US-DST self-tests (`PRE-C10-02`), compiles the full `RulesSnapshot`, computes Blake3 `rules_snapshot_hash`, and verifies gapless fee coverage (`PRE-C10-05`).
2. **Daily Sync (`07:30 IST` & `08:35 IST`):** [C11](C11_resumable_job_workflow_engine.md) invokes [C13](C13_medallion_data_pipeline.md) exchange connectors -> raw files land in Bronze -> C10 validates non-overlapping ranges -> supersedes modified rows cleanly inside PostgreSQL -> broadcasts `tf.rules.snapshot.updated`.
3. **Upcoming Circular Radar (`07:30 IST`):** Scans all changes `<= 7 d` away, checks [C16](C16_user_constraints_policy_engine.md)/[C18](C18_lifecycle_broker_approval_gates.md) impact, and fires `T-7d`/`T-3d`/`T-1d` alerts via [C12](C12_notification_alerting_engine.md).

```mermaid
flowchart TB
  EX["Official NSE / BSE / MCX\nDaily Files & Circulars"] --> C13["C13 Ingestion Connectors\n(Immutable Bronze Archive)"]
  MAN["Operator Manual Override\n(TOTP + Reason + Circular Ref)"] --> VAL
  C13 --> VAL["Bi-Temporal Overlap & Schema Validator\n(Supersede Old known_range Atomically)"]
  VAL --> PG["PostgreSQL 17 Bi-Temporal Ledger\n(EXCLUDE USING gist on valid_range && known_range)"]
  PG --> SNAP["Compiled Immutable RulesSnapshot\n(Blake3 rules_snapshot_hash, <100ns Lookup)"]
  SNAP --> C09["C09 Kernel & C03 RMS\n(as_of(eff, know): Lot | Freeze | Ban | Fees)"]
  SNAP --> C11["C01 Gateways & C11 Scheduler\n(Per-Segment Sessions | AMO | MCX US-DST)"]
  SNAP --> C21["C21 Indian ITR Tax Engine\n(entity_id Lineage & Corp Actions)"]
  PG --> RADAR{"Upcoming Circular Radar\n(T-7d | T-3d | T-1d Scan)"}
  RADAR -->|"Breaches C16 or Changes Lot/Expiry"| C12["C12 P1/P2 Alert +\nC18 Re-Gate Flag"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef stor fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef out fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef alt fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef tax fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class EX,C13,MAN in
  class VAL,RADAR gate
  class PG,SNAP stor
  class C09,C11 out
  class C12 alt
  class C21 tax
```

### 7.2 End-to-End Operational Sequence (Circular Amendment, Snapshot Broadcast & Radar Impact)
```mermaid
sequenceDiagram
  autonumber
  participant OP as Operator / C13 Sync
  participant C10 as C10 Rules Engine
  participant PG as PostgreSQL 17 (btree_gist)
  participant C18 as C16/C18 Policy & Certs
  participant C12 as C12 Alerts & NATS Bus
  participant C09 as C09 Kernel & C01 Gateway

  OP->>C10: Submit NSE Circular (NIFTY Lot 25 -> 75 effective T+7d)
  C10->>C10: Verify TOTP + reason >= 12 chars + valid_range non-empty
  C10->>PG: BEGIN TX: Close prior open-ended valid_range & insert new row
  PG->>PG: Enforce EXCLUDE USING gist (zero overlap guaranteed)
  PG-->>C10: COMMIT OK + app-audit row written
  C10->>C10: Recompile immutable RulesSnapshot + Blake3 hash
  C10->>C12: Publish tf.rules.snapshot.updated
  C12->>C09: Atomic ArcSwap(RulesSnapshot) (zero lock stall)
  C10->>C18: Evaluate Radar T-7d impact against active NIFTY strategies
  C18-->>C10: Strategy S04 1-lot risk jumps +200% (breaches C16 cap)
  C10->>C12: Emit P2 T-7d CircularImpactReport (requires_c18_regate=true)
```

### 7.3 Degraded Mode, Recovery & Graceful Shutdown Flows
- **Stale Daily Sync (Exchange Portal Outage):** If NSE/BSE portal fails at `08:35 IST`, C10 retains the previous verified `RulesSnapshot`, marks `surveillance_fresh = false`, fires `P1` C12 alert, and instructs [C03](C03_indian_rms_span_charges.md) to block *new* F&O entries on single-stock derivatives (preventing accidental F&O ban-list violations) while permitting exits and index derivatives. C11 retries every `5 min`.
- **Database Unavailability:** `trading-engine` and `market-ingestor` continue serving `< 100 ns` lookups from their resident `Arc<RulesSnapshot>` without interruption; manual overrides return `503 SERVICE_UNAVAILABLE` until PostgreSQL reconnects.
- **Graceful Shutdown:** Flush any in-flight `circular_impact_reports` transaction, publish final snapshot heartbeat, and close DB pools cleanly within `3 s`.

### 7.4 Component Lifecycle State Machine & Transition Guard Table (Daily Per-Segment Session)
```mermaid
stateDiagram-v2
  [*] --> CheckCalendar : 00:01 IST per (Exchange, Segment)
  CheckCalendar --> Holiday : FULL_HOLIDAY (segment closed all day)
  CheckCalendar --> MorningClosedMcx : MCX MORNING_CLOSED_EVENING_OPEN
  CheckCalendar --> PreOpenEntry : NSE/BSE EQ 09:00 IST (or MUHURAT pre-open)
  CheckCalendar --> PreMarketPrep : NSE/BSE FNO 09:00 IST / MCX 08:45 IST
  PreOpenEntry --> PreOpenRandomClose : 09:07:00 IST (entries blocked 09:06:55)
  PreOpenRandomClose --> PreOpenMatch : 09:08:00 IST
  PreOpenMatch --> PreOpenBuffer : 09:12:00 IST
  PreOpenBuffer --> Continuous : 09:15:00 IST
  PreMarketPrep --> Continuous : 09:15:00 IST (FNO) / 09:00:00 IST (MCX)
  MorningClosedMcx --> Continuous : 17:00:00 IST (MCX Evening open)
  Continuous --> MisWarning : 15:10 IST (NSE/BSE) / close-25m (MCX)
  MisWarning --> MisCutoff : 15:15 IST (NSE/BSE) / close-15m (MCX)
  MisCutoff --> CloseCalc : 15:30:00 IST (EQ)
  MisCutoff --> PostClose : 15:30 IST (FNO) / 23:30 or 23:55 IST (MCX)
  CloseCalc --> ClosingSession : 15:40:00 IST
  ClosingSession --> PostClose : 16:00:00 IST
  PostClose --> AmoWindow : Broker AMO window opens (15:45/16:00/close+5m)
  Holiday --> AmoWindow : Next-day AMO allowed (except settlement holidays)
  AmoWindow --> CheckCalendar : 00:01 IST next day

  classDef chk fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef pre fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef live fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef cut fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef post fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class CheckCalendar,Holiday,MorningClosedMcx chk
  class PreOpenEntry,PreOpenRandomClose,PreOpenMatch,PreOpenBuffer,PreMarketPrep pre
  class Continuous live
  class MisWarning warn
  class MisCutoff cut
  class CloseCalc,ClosingSession,PostClose,AmoWindow post
```

| From State | To State | Exact Guard Condition | Deterministic Side Effects |
|---|---|---|---|
| `CheckCalendar` | `Holiday` | `market_holidays.session_type == 'FULL_HOLIDAY'` for `(ex, seg, date)` | C11 cancels pre-market jobs for `(ex, seg)` only; sibling exchanges unaffected |
| `CheckCalendar` | `MorningClosedMcx` | `exchange == 'MCX' AND session_type == 'MORNING_CLOSED_EVENING_OPEN'` | Suppress `09:00–17:00` alerts/feeds; schedule MCX auth & ingest at `16:30 IST` |
| `PreOpenEntry` | `PreOpenRandomClose` | `ist_time >= 09:07:00` (entry guard already active at `09:06:55`) | C02 rejects new pre-open orders until `Continuous` |
| `Continuous` | `MisWarning` | `ist_time == continuous_end - 20m` (`15:10` NSE; `23:05`/`23:30` MCX) | Fire `P1` C12 warning; C09 begins graceful MIS unwind |
| `MisWarning` | `MisCutoff` | `ist_time == continuous_end - 15m` (`15:15` NSE; `23:15`/`23:40` MCX) | C02 blocks new MIS entries; C09 forces market exit of remaining MIS positions |
| `PostClose` | `AmoWindow` | `ist_time >= broker.amo_open_ist` AND `!is_blocked_settlement_holiday` | C02 enables AMO order queueing up to `amo_close_ist - 120 s` |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Exhaustive Edge-Case & Failure-Mode Matrix

| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C10-01` | **Sudden unscheduled holiday (state election / municipal polling)** | Exchange circular / operator notice | Operator enters `FULL_HOLIDAY` via TOTP manual override -> snapshot broadcasts in `< 1 s`, C11 cancels pre-market DAG. | Audited in `app-audit`; reversible by superseding `known_range` (`Owner: Operator`). |
| `EC-C10-02` | **NSE/BSE Equity closed while MCX Evening (`17:00–23:30/23:55`) is OPEN** | Per-segment calendar query returns `NSE=Holiday`, `MCX=MorningClosedMcx` | Keep Equity/NFO halted; boot MCX ingestor & trading cleanly at `16:30 IST` for `17:00` open. | Automatic per-segment state machine (`Owner: C10 / C11`). |
| `EC-C10-03` | **US Daylight Saving Time shift moves MCX close `23:30 <-> 23:55 IST`** | `America/New_York` UTC offset transitions `-4h <-> -5h` on Mar/Nov Sunday | `mcx_evening_close_ist_sec()` recomputes close dynamically per date (`23:30` EDT / `23:55` EST) + shifts MIS cutoffs identically. | Zero manual config changes twice a year (`Owner: C10`). |
| `EC-C10-04` | **Special Saturday DR Live Switchover (two intraday trading slots)** | `session_type = 'SPECIAL_OPEN'` with 2 rows in `market_session_slots` | Overrides Saturday weekend check; opens slot 1 (`09:15–10:00`), pauses (`10:00–11:30`), reopens slot 2 (`11:30–12:30`). | Full audit + pre-market DAG executes normally (`Owner: C10 / C11`). |
| `EC-C10-05` | **Diwali Muhurat 1-hour evening session** | `session_type = 'MUHURAT'` with custom `pre_open_ist` & `open_ist..close_ist` | Transitions `PreOpenEntry -> Continuous -> MisCutoff -> PostClose` strictly inside the notified 60-minute slot. | Normal C13 partition sealing after `19:00 IST` (`Owner: C10`). |
| `EC-C10-06` | **Company ticker rename (`ZOMATO -> ETERNAL`, `MINDTREE -> LTIM`)** | NSE/BSE `RENAME` corporate action circular | Preserve persistent `entity_id`, close old `symbol_lineage.valid_range`, open new symbol range on `ex_date`. | Backtests & [C21](C21_indian_itr_tax_accounting.md) FIFO lots stay continuous (`Owner: C10`). |
| `EC-C10-07` | **Extraordinary dividend (`>= 2%` of close price) adjusts F&O strikes** | `dividend_1e4 / decl_close_1e4 >= 0.02` on `EXTRA_DIV` record | Subtract `dividend_1e4` from open option strikes & futures base price (lot size unchanged); fire `P1` if open positions exist. | Prevents phantom overnight gap signals & bad Greeks (`Owner: C10 / C03`). |
| `EC-C10-08` | **Retroactive circular amendment before effective date** | New circular revises a previously announced future `valid_range` | Close prior row's `known_range` (`superseded_at = now()`) and insert new row with `known_range = [now(), infinity)` in one TX. | `as_of(eff, old_know)` still reproduces old knowledge; `as_of(eff, now)` sees revision (`Owner: C10`). |
| `EC-C10-09` | **Conflicting overlapping `valid_range` insert attempt** | PostgreSQL `SQLSTATE 23P01` (`exclusion_violation`) | Database physically aborts transaction; API returns HTTP `409 OVERLAP_REJECTED` with conflicting `rule_id`. | Operator resolves via explicit supersede endpoint (`Owner: C10`). |
| `EC-C10-10` | **Lot-size hike breaks active strategy's C16 max risk per trade** | Upcoming Circular Radar `T-7d` scan (`min_lot_notional_delta_pct >= 20%`) | Marks `breaches_c16 = true` and `requires_c18_regate = true`; fires `P2` (`T-7d`) escalating to `P1` (`T-3d`/`T-1d`). | Operator resizes or drains strategy before `effective_from` (`Owner: Operator / C18`). |
| `EC-C10-11` | **Daily F&O MWPL ban list file delayed past `08:45 IST`** | `PRE-C10-03` freshness check fails (`ban_list_date != today_ist`) | Fire `P1` C12 alert; instruct C03 to fail conservative (block *new* single-stock F&O entries while permitting exits and index F&O). | C11 retries every `5 min`; lifts block automatically on clean sync (`Owner: C10 / C11`). |
| `EC-C10-12` | **Weekly expiry falls on a national holiday (e.g., Thursday holiday)** | Expiry date resolver hits `FULL_HOLIDAY` for `(NSE, FNO, expiry_date)` | Rolls expiry backward to previous valid `NSE:FNO` trading day (`Wednesday`); updates `days_to_expiry` for C01 Black-76 & C06 calendar features. | Automatic recursive rollback (`Owner: C10`). |
| `EC-C10-13` | **Settlement holiday (market open for trading, clearing/T+1 closed)** | `session_type = 'SETTLEMENT_HOLIDAY'` row | Allow regular trading; enforce Zerodha/broker AMO restrictions (`allow_settle_hol = false`) and warn C03 about BTST/margin credit delay. | Clear at next settlement day (`Owner: C10 / C03`). |
| `EC-C10-14` | **EQ Pre-Open order sent at `09:07:12 IST` during random close** | `session_phase == PreOpenRandomClose` (or `>= 09:06:55` guard) | C02 immediately rejects/queues order locally until `09:15:00` rather than risking random exchange rejection. | Automatic transition at `09:15:00 IST` (`Owner: C10 / C02`). |
| `EC-C10-15` | **Backtest queries a date before Oct 1, 2024 STT/exchange fee hike** | `as_of(2023-06-15, 2023-06-15)` hits historical `valid_range` row | Returns exact legacy rates (`0.0625%` opt STT, `0.0125%` fut STT) instead of post-Oct-2024 rates (`0.10%`/`0.02%`). | Zero silent cost-model distortion (`Owner: C10`). |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped Concurrency & Race Conditions ([Concurrency & Continuity Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Failure Scenario in C10 | Exact Protection & Recovery Contract | Verification Proof |
|---|---|---|---|
| **`RACE-15`** | Midnight / IST boundary & US-DST MCX `23:30 <-> 23:55 IST` shift during open positions | Internal clocks stay strictly UTC `i64`; C10 evaluates `America/New_York` dynamically at `17:00 IST` (`-14_400 s` => `23:30 IST`, `-18_000 s` => `23:55 IST`) and assigns Indian FY boundaries strictly in `Asia/Kolkata` (`+19_800 s`). | `2020–2030` US-DST property suite |
| **`RACE-16`** | PostgreSQL `60 s` outage during live trading | `tf-trading-engine` and `tf-market-ingestor` keep serving resident immutable `Arc<RulesSnapshot>` at `< 100 ns` with zero DB I/O; manual override API fails closed (`HTTP 503`). | [C20 Drill 10](C20_chaos_verification_harness.md) |
| **`RACE-18`** | Missing pre-2018 FMV or unconfirmed demerger cost ratio during C21 FY lock | C10 surfaces missing `grandfathered_fmv_20180131` ISIN or `PENDING_COST_RATIO` to C21, blocking `POST /api/v1/tax/fy/{fy}/lock` (`HTTP 409 Conflict`) until resolved via audited override. | C21 FY-lock test |
| **Concurrent Rule Supersede vs Live Tick** | Simultaneous circular supersede write or snapshot hot-swap mid-tick | PostgreSQL `EXCLUDE USING gist` (`SQLSTATE 23P01`) physically prevents overlapping writes; live updates enter C09 as `KernelEvent::RulesSpanUpdate` at **Priority `4`** (strictly ahead of `TickL5` Priority `6`) via atomic `ArcSwap`. | PG `23P01` + C09 priority suite |

#### Operational Continuity Verification Checks
- **Cold Boot & Daily Pre-Market:** Verifies `PRE-C10-01..05` (`btree_gist` present, US-DST self-test, `30 d` holiday horizon, gapless fee & tax continuity) before publishing `rules_snapshot_hash`.
- **Day-Rollover, Split Holidays & Special Sessions:** Per-`(Exchange, Segment)` state machine keeps NSE halted on equity holidays while opening MCX Evening at `17:00 IST`, runs multi-slot Saturday DR sessions, and broadcasts emergency TOTP holiday overrides in `< 1 s`.
- **Financial Year Rollover (`31 Mar -> 01 Apr IST`):** Runs `verify_tax_rule_continuity(fy_start, fy_end)` and full-table BLAKE3/SHA-256 verification of `grandfathered_fmv_20180131` before sealing any FY tax pack.

#### Quantitative Performance & Data-Integrity Bounds ([Performance & Integrity Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **Lookup & Compile Budgets:** In-memory `as_of(eff, know)` `< 100 ns` p99 (`< 35 ns` p50), `0` heap allocs inside C09's `< 36.21 µs` deterministic loop; 10-year PostgreSQL -> `RulesSnapshot` compile `< 250 ms` using `< 32 MiB` RAM; database GiST `as_of` query `< 15 ms`.
- **Conservation Laws 4, 5, 6 & 7:** Exact `rate_1e8: i64` integer fee scaling (`<= ±5 paise` contract-note accuracy), `EXCLUDE USING gist` mathematically preventing overlapping/leaked truths (`Law 5` PIT), 32-byte BLAKE3 `rules_snapshot_hash` chained into C13 `dataset_snapshot_hash` & C14 fingerprints (`Law 6`), and unbroken `entity_id` lineage + gapless `bitemporal_tax_rules` + `grandfathered_fmv_20180131` (`Law 7`).

---

## 9. ADRs & RFCs

### `ADR-C10-01` — PostgreSQL 17 `EXCLUDE USING gist` Bi-Temporal Tables (`valid_range` + `known_range`)
- **Context:** Overwriteable config tables or Git YAML files fail to enforce non-overlapping history across daily ban lists, amended SEBI circulars, and multi-year tax/backtest audits.
- **Decision:** Store all changing market rules, fee schedules, income-tax rules, holidays, broker windows, and symbol lineages in PostgreSQL 17 with half-open `TSTZRANGE` columns `valid_range` and `known_range` guarded by `EXCLUDE USING gist` constraints (`btree_gist`).
- **Alternatives Considered:** (1) Versioned YAML files in Git — rejected because daily MWPL ban lists and intraday manual overrides clutter Git and lack DB-enforced overlap prevention; (2) Single valid-time column only (`effective_from`) — rejected because amended future circulars erase what TrueFill knew earlier.
- **Quantified Consequences:** Mathematically guarantees at most `1` matching row per `(key, effective_ts, knowledge_ts)` query, `0` overlapping rule corruptions, and full 10-year snapshot compilation in `< 250 ms`.
- **Reversibility:** Low — foundational schema for C03, C09, C13, and C21.

### `ADR-C10-02` — Independent Per-`(Exchange, Segment)` Calendars with Dynamic IANA US-DST MCX Close
- **Context:** Indian markets do not open or close together: NSE/BSE Equity has a 15-minute random-close pre-open, F&O does not, MCX trades until `23:30 IST` during US EDT and `23:55 IST` during US EST, MCX Agri closes at `17:00 IST`, and split holidays close Equity while leaving MCX Evening open.
- **Decision:** Model sessions strictly per `(Exchange, Segment)` using `jiff 1.1.1` (via `tf-core::time`; `app-*` stays on `chrono 0.4`) `Asia/Kolkata` and `America/New_York` DST resolution plus child `market_session_slots` for Muhurat and multi-slot Special Saturday sessions.
- **Alternatives Considered:** (1) Global `is_market_open` flag — rejected (breaks MCX evening, split holidays, and pre-open); (2) Hardcoded March/November MCX close dates — rejected (drifts every year because US DST uses "second Sunday of March / first Sunday of November").
- **Quantified Consequences:** `100%` accurate scheduling across all 4 Indian market schedules and `0` DST shift outages across 2018–2035.
- **Reversibility:** High — isolated inside `crates/tf-rules/src/calendar.rs`.

### `ADR-C10-03` — Compiled Immutable `Arc<RulesSnapshot>` with Blake3 Hash Pinning
- **Context:** Executing SQL queries inside [C09 Kernel](C09_unified_deterministic_kernel.md) during live trading or million-tick backtests would destroy determinism and add millisecond latency.
- **Decision:** Compile PostgreSQL bi-temporal tables into a read-only sorted in-memory `RulesSnapshot` (`< 32 MiB`) hashed with Blake3 (`rules_snapshot_hash`), hot-swapped atomically via `ArcSwap` on `tf.rules.snapshot.updated`.
- **Alternatives Considered:** (1) Valkey lookup per tick — rejected (`~200 µs` network hop and breaks offline backtest determinism); (2) Direct SQLx queries — rejected (`> 1 ms` latency and non-deterministic if DB mutates mid-backtest).
- **Quantified Consequences:** `< 100 ns` p99 point-in-time lookup, zero runtime DB dependency on the hot trading path, and cryptographic reproducibility pinned into [C13](C13_medallion_data_pipeline.md) snapshots and [C18](C18_lifecycle_broker_approval_gates.md) dossiers.
- **Reversibility:** High — hidden behind `RulesProvider` trait.

### `RFC-C10-01` — Weekly "Market Rules Changelog & Next-30-Day Radar" Operator Card
- **Open Parameters:** Digest schedule (candidate: Sunday `18:00 IST`), minimum materiality filter (`all circulars` vs `only instruments in active watchlists/positions`), and UI diff formatting (side-by-side old vs new fee/lot table).
- **Experimental Protocol:** Generate weekly summary payloads from `bitemporal_contract_rules`, `bitemporal_fee_schedules`, `bitemporal_tax_rules`, and `corporate_actions` over 8 live weeks and evaluate operator noise vs actionable catch rate in [C12](C12_notification_alerting_engine.md) digest cards.
- **Graduation Criteria:** `100%` of upcoming lot/expiry/fee/tax changes caught `>= 7 days` ahead with `< 1` false-positive alert per month.

### `RFC-C10-02` — Semi-Automated Exchange Circular PDF Draft Extractor (v1 Shipped, Human-Gated Only)
- **Status:** Promoted into **v1 Scope** (pure-Rust `lopdf` / `pdf-extract` text extraction + optional host-native **Splash**/**oMLX** `app-llm` field structurer via `host.docker.internal:8000/v1` with `<think>` stripping & JSON Schema per `ADR-C15-05`, or legacy Ollama; hard human TOTP commit gate).
- **Extraction Pipeline:** Parses downloaded NSE/BSE/MCX/SEBI circular PDFs deterministically into candidate JSON diffs (`effective_from`, `underlying`, `rule_kind`, numeric value, `source_circular_ref`), attaches extraction confidence (`>= 0.90` recommended badge), and queues strictly as an *unapplied draft* inside the [UI Risk & Rules](UI_operator_command_center.md) diff review screen.
- **Hard Safety Invariant:** Zero automated DB writes; every draft requires explicit operator diff inspection + RFC 6238 TOTP sign-off before closing the prior `known_range` and inserting the new bi-temporal row.
- **Acceptance Criteria:** `>= 98%` exact field extraction across 50 historical NSE/SEBI PDF circulars (2022–2025) with `0` unapproved commits.

### `ADR-C10-04` — 5-Year Historical Rules Corpus (`2021–2026+`), CAS/Contiguous Safe Windows & 18-Source Autonomous Rules Collector
- **Context:** Multi-year Indian F&O/EQ/MCX backtests across `2021–2026+` silently corrupt when evaluated under current rules: index lot sizes changed repeatedly (pre-Nov 2024, Nov 20, 2024 ₹15L–₹20L mandate with multi-lot coexistence, Apr–Jul 2025, Dec 28–30, 2025 `NSE/FAOP/70616`, Oct 30, 2026 BSE notice for Jan 2027+ `SENSEX 20->25`), expiry weekdays shifted (multi-day weekly -> Nov 20, 2024 single benchmark -> **Sep 1, 2025 NSE Tuesday / BSE Thursday**), STT jumped across **Budget 2023 (`0.0125%/0.0625%`)**, **Oct 1, 2024 Budget 2024 + True-to-Label (`0.02%/0.10%` + flat fees)**, and **Apr 1, 2026 Union Budget 2026 (`0.05%` FUT / `0.15%` OPT)**, SEBI overhauled F&O eligibility on Aug 30, 2024 (`MQSOS ₹75L`, `MWPL ₹1,500Cr`, `ADDV ₹35Cr`, PSF 16th review), and CAS auction windows (`09:00–09:15`, `15:30–15:45`) disrupt fills.
- **Decision:** Ship a permanent `< 25 MB` bi-temporal **`2021–2026+` historical rules corpus**, enforce strict per-broker **`contiguous_trading_windows`** (`Zerodha EQ MIS 09:20–14:45 / 15:05 / 15:10 vs 15:20`; `Dhan F&O MIS 09:20–14:45 / 15:05(15:00 exp) / 15:10(15:05 exp) vs 15:25`; `Fyers MCX non-agri MIS 09:10–22:30 / 22:55 / 23:00 vs 23:30/23:55 DST`; zero orders & zero tradable ticks during CAS/post-close/MCX pre-open; `PCA`/`T2T`/`ASM`/`GSM` permanently excluded), and expand the updater fleet from `14` to **`18` sources** (`07:30 IST` + hourly circular poll, SHA-256 receipts, auto-apply deterministic vs stage structural shifts with `C12` P1 alert before `08:45 IST`) backed by migration `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs` (`8` tables in `m0024`, `18` migrations, `120` unique tables). See [SUB-C10-HIST-2021-2026](subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md).
- **Alternatives Considered:** (1) Current-day-only rule snapshot — rejected (catastrophic look-ahead/survivorship bias); (2) Unattended auto-commit of SEBI/tax PDFs — rejected (risk of bad parse corrupting live STT/expiry rules).
- **Quantified Consequences:** `< 25 MB` permanent 5-yr corpus, zero survivorship bias via `active_fno_membership`, exact Budget 2026 cost realism, zero CAS-window fill errors, and zero blindside circular surprises before `08:45 IST`.
- **Reversibility:** Medium — additive `m0024` tables extending `m0007` bi-temporal semantics.

### `RFC-C10-03` — Automated Exchange Circular Diff Pipeline & Multi-Lot Coexistence Replay
- **Open Parameters:** `lopdf` extraction confidence floor (`0.90` vs `0.95`), multi-lot coexistence lookback horizon (`12` vs `18` months of concurrent quarterly/half-yearly expiries), and hourly poll jitter (`±120 s`).
- **Experimental Protocol:** Replay historical circular archives (`2021–2026`, incl. `NSE/FAOP/70616`, SEBI May 26, 2025 expiry shift, and Oct 30, 2026 BSE notice) through the `18`-source diff engine measuring precision/recall on candidate JSON diffs and zero duplicate SHA-256 receipts.
- **Graduation Criteria:** `>= 98%` exact deterministic diff accuracy on lot/expiry/fee notices, `0` false auto-applies on structural changes, and `100%` contract-series exactness across multi-lot coexistence backtests.

---

## 10. Verification & Acceptance Criteria

### 10.1 Unit & Property Tests
- [ ] Unit tests verify `rules.as_of(eff, know)` across historical NIFTY/BANKNIFTY lot-size revisions, pre/post-Oct-1-2024 STT and exchange fee schedules, pre/post-Sept-1-2019 `stt_exercise_base` (`CONTRACT_VALUE` -> `INTRINSIC_VALUE`), `2024-07-23` Union Budget `bitemporal_tax_rules` split (`STCG 15%->20%`, `LTCG 10%->12.5%`, `112A ₹1L->₹1.25L`, surcharge `15%`, cess `4%`, Sec 44AB/44AD limits), symbol rename (`ZOMATO -> ETERNAL`), 10:2 split, 1:1 bonus, demerger `demerged_cost_bps`, `grandfathered_fmv_20180131`, `physical_delivery_ramp` (`T-4..T-0`), `stock_fno_roll_cutoff_ist` (`T-4 14:00 IST`), `mcx_tender_schedule`, and `>= 2%` extraordinary dividend F&O strike reductions.
- [ ] `C10Calendar` contract tests verify `verify_coverage()`, `next_fire_utc()`, and `active_session_state()` across C11 Cron DSL specs and C12 quiet-hours boundaries.
- [ ] US-DST property test across every day from `2020-01-01` to `2030-12-31` proves MCX evening close switches accurately between `23:30 IST` (EDT) and `23:55 IST` (EST) on exact spring-forward/fall-back Sundays.
- [ ] Pre-open boundary test verifies `09:06:54` allows EQ pre-open entry, `09:06:55` blocks entry, `09:08:00` enters `PreOpenMatch`, and `09:15:00` enters `Continuous`.
- [ ] AMO test verifies exact broker-specific open/close windows and `120 s` safety cutoff across all 3 live brokers (`Dhan`, `Zerodha`, `Fyers`) plus settlement-holiday blocking.

### 10.2 Integration & Contract Tests
- [ ] PostgreSQL 17 constraint test confirms inserting overlapping `(valid_range, known_range)` rows returns `SQLSTATE 23P01` across all 5 bi-temporal tables.
- [ ] Atomic superseding test proves amending a future circular closes prior `known_range`, preserves `as_of(eff, old_know)`, updates `as_of(eff, now)`, and writes an `app-audit` record.
- [ ] Holiday split test confirms `NSE=FULL_HOLIDAY` + `MCX=MORNING_CLOSED_EVENING_OPEN` skips NSE C11 jobs while executing MCX evening jobs at `16:30/17:00 IST`.
- [ ] Upcoming Circular Radar test seeds a `+7d` NIFTY lot-size hike and verifies `T-7d`, `T-3d`, `T-1d` idempotent alerts with `requires_c18_regate = true`.

### 10.3 Performance Benchmarks
- [ ] Criterion benchmark proves `RulesSnapshot::contract_rule_as_of()` and `fee_schedule_as_of()` run `< 100 ns` p99 (`< 35 ns` p50) over a 50,000-row 10-year dataset.
- [ ] Full PostgreSQL -> `RulesSnapshot` compilation + Blake3 hashing completes in `< 250 ms` using `< 32 MiB` RAM.

### 10.4 Chaos & Failure Drills ([C20](C20_chaos_verification_harness.md))
- [ ] **Stale Ban-List Drill:** Block NSE portal at `08:35 IST` -> `PRE-C10-03` fires `P1`, C03 blocks new stock F&O entries while permitting exits/index F&O; restoring mock portal auto-heals on next `5 min` retry.
- [ ] **PostgreSQL Outage Drill:** Stop Postgres mid-session -> `trading-engine` continues `< 100 ns` lookups from resident `Arc<RulesSnapshot>` with zero errors; manual override API returns `503`.
- [ ] **Emergency Holiday Override Drill:** Operator inserts today as `FULL_HOLIDAY` at `08:40 IST` with TOTP -> NATS broadcasts new snapshot in `< 1 s` and C11 aborts `08:45` pre-market login cleanly.

### 10.5 Component Definition of Done (DoD)
Aligned with the universal 8-gate contract in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md):
1. **Gate 1 — Spec Parity:** All 11 `m0007` tables, 6 `EXCLUDE USING gist` constraints, `C10Calendar`/`RulesProvider` traits, `tf.rules.*`, and `tf:rules:*` match C10 and [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) 1:1.
2. **Gate 2 — Code Hygiene:** `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; all datetime/timezone logic routed strictly through `tf-core::time`; typed `RulesError` (`thiserror 2.0`).
3. **Gate 3 — Static, Arch & Supply-Chain:** `make check`, `make arch` (`ARCH-01` pure snapshot determinism, `ARCH-02`, `ARCH-05`, `ARCH-07` verifying `EXCLUDE USING gist`, `ARCH-12`), and `make deny` pass on both native macOS ARM64 and Linux Docker CI.
4. **Gate 4 — Unit, Property & Causality Tests:** `make verify` passes `2020–2030` US-DST MCX suite, `2024-07-23` Budget & Oct-2024/Sept-2019 fee splits, corporate-action math, AMO windows, and `as_of(eff, know)` PIT tests.
5. **Gate 5 — Real-Infra Integration & Migrations:** `make check-migrations` passes reversible `m0007` (`up -> down -> up`) on PostgreSQL 17 with `btree_gist`; `SQLSTATE 23P01` overlap rejection, atomic supersede + `app-audit`, and TOTP override tests pass.
6. **Gate 6 — Benchmarks & Memory Bounds:** `criterion 0.8` proves `as_of()` `< 100 ns` p99 (`0` allocs via `dhat`) and 10-year snapshot compile `< 250 ms` under `< 32 MiB` RAM.
7. **Gate 7 — OpenAPI Contracts & Docs:** `make contracts` (`scripts/dump-and-diff-openapi.sh`) yields `0` diff on `/api/v1/rules/{as-of,session,upcoming,overrides}`; zero broken relative links.
8. **Gate 8 — Solo-Ops Runbook, Metrics & Chaos Drills:** `tf_c10_*` / `tf_updater_*` Prometheus metrics and C12 `P0`–`P2` alerts wired; stale ban-list, Postgres-outage (C20 Drill 10), and emergency holiday override drills pass; solo runbook covers TOTP circular override and 2018 FMV verification.

---

## 11. Traversal

- **Previous:** [C09 — Unified Deterministic Kernel](C09_unified_deterministic_kernel.md) | **Next:** [C11 — Resumable Job & Workflow Engine](C11_resumable_job_workflow_engine.md)
- **Deep Recursive Sub-Spec:** [C10 / C11 / C12 / C13 Sub-Spec — Rules, Jobs, Alerts & Lakehouse Spec](subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [C10 5-Year Historical Rules (`2021–2026+`), CAS Windows & 18-Source Auto-Updater](subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md)
- **Implementation Plan & Beads:** [P1 — C10 Bi-Temporal Rules](../implementation_plan/phase1/P1_f1_c10_rules.md) (`tf-p1-f1`) | [P1 — C10 5-Yr Rules & Auto-Updater](../implementation_plan/phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Async Events & Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [API & Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md) | [Coding & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Perf & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Connected Components:** [C01 Brokers](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C04 Strategies](C04_automated_strategy_discovery.md) | [C06 Regime](C06_market_regime_engine.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C13 Lakehouse](C13_medallion_data_pipeline.md) | [C16 Constraints](C16_user_constraints_policy_engine.md) | [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md) | [C20 Chaos](C20_chaos_verification_harness.md) | [C21 Tax Engine](C21_indian_itr_tax_accounting.md) | [C22 Screener](C22_autonomous_instrument_screener.md) | [UI Cockpit](UI_operator_command_center.md)

---

## Paper UI Permutation Design Captures

### 05.5 · Daily Tasks — Autonomous 5-Year Historical Rules Ledger (2021–2026+)

![05.5 · Daily Tasks — Autonomous 5-Year Historical Rules Ledger (2021–2026+)](../design/paper/screens/05-daily-tasks-and-storage/05-5-daily-tasks-5yr-historical-rules.png)

### 05.6 · Daily Tasks — Job Run History, Logs & Resumable Checkpoints

![05.6 · Daily Tasks — Job Run History, Logs & Resumable Checkpoints](../design/paper/screens/05-daily-tasks-and-storage/05-6-daily-tasks-job-history-checkpoints.png)
