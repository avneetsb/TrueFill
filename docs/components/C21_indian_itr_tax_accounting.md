# C21 — Indian ITR-Compliant Tax & Multi-Broker Accounting Engine

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C21` |
| **Build Phase** | Phase 4 |
| **Primary Crates** | `crates/tf-tax` (paired with scaffold `crates/app-io`, `crates/app-audit`, `crates/app-auth`) |
| **Helper Modules** | `tf_tax::types`, `tf_tax::math`, `tf_tax::fifo`, `tf_tax::grandfather_112a`, `tf_tax::business`, `tf_tax::icai_turnover`, `tf_tax::sec44ab`, `tf_tax::loss_setoff` (`src/setoff.rs`), `tf_tax::advance_tax`, `tf_tax::recon` (`src/reconcile.rs`), `tf_tax::ca_pack` (`src/export.rs`) |
| **Service Binaries** | `tf-event-worker` (`services/event-worker`: nightly C11 Lane 2 FY ledger sync & quarterly alerts) + `tf-api-gateway` (`services/api-gateway`: `/api/v1/tax/fy/*` Tax Desk & CA export) + `tf-cli` (`bins/tf-cli`, symlink `truefill`: `tf-cli tax export`) |
| **Docker Containers** | `truefill-event-worker`, `truefill-api-gateway`, `truefill-db` (PostgreSQL 17 `tf_tax_role`) |
| **SeaORM Migration ID(s)** | `m0019_tf_c21_indian_itr_tax.rs` (`crates/app-migrations/src/m0019_tf_c21_indian_itr_tax.rs` — 8 `tax_*` tables per [DATABASE_AND_SCHEMA_DESIGN.md](../pillars/DATABASE_AND_SCHEMA_DESIGN.md)) + `m0020_tf_c20_chaos_ui_and_sql_roles.rs` (for `tf_tax_role` SQL RBAC) |
| **Lint Policy** | `#![forbid(unsafe_code)]`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `await_holding_lock = "deny"` (`[lints] workspace = true` on `rust-app-scaffold v1.2.3`) + `ARCH-07` (`LIVE`/`!virtual` SQL guards) + `ARCH-09` (zero `f32`/`f64` floats in accounting modules) |
| **Profitability Pillar** | Primary: **(B) Execution, Cost & Tax Leakage Reduction**; Secondary: **(D) Solo-Ops Automation** ([PRD_SOLO_PROFITABILITY_MISSION.md](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Scaffold Reuse** | `PostgreSQL 17`, `app-io` (RFC 4180 CSV / JSON / NDJSON / Excel-compatible 8-file CA pack), `app-audit`, `app-auth` (TOTP FY lock), `app-jobs` (C11 Lane 2 `C21TaxReconcile`) |
| **Deep Recursive Sub-Spec** | [SUB-C21 — Indian ITR Cross-Broker FIFO, Sec 112A, Statutory Walkthroughs & 8-File CA Pack](subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) |
| **Implementation Plan** | [P4 — C21 Indian Tax & UI-4 Cockpit (`tf-p4-f6..f7`)](../implementation_plan/phase4/P4_f6_f7_c21_indian_itr_tax.md) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Upstream Deps** | [C01 Brokers](C01_broker_gateway_market_data.md), [C02 OMS](C02_oms_l5_simulator.md), [C03 RMS Charges](C03_indian_rms_span_charges.md), [C08 Ledger](C08_decision_ledger_post_exit_rl.md), [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) |
| **Downstream Users** | Solo Operator, Chartered Accountant (CA), [C12 Alerts](C12_notification_alerting_engine.md), [UI Command Center](UI_operator_command_center.md) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Plain-English Problem Statement & Core Promise
Active Indian traders commonly hold accounts across multiple segment-locked brokers (**Dhan, Zerodha, Fyers**). Each broker generates its own isolated tax P&L report — which legally breaks Indian Income Tax filing (**ITR-2 / ITR-3**) in four expensive ways:
1. **Broken Cross-Broker [FIFO](../GLOSSARY.md):** Buying `INFY` on Zerodha in 2023 and selling `INFY` on Dhan in 2026 must match the 2023 Zerodha lot under Indian Income Tax rules (FIFO applies per PAN/ISIN across demat/broker accounts, not per broker).
2. **Corporate-Action & [Grandfathering (Sec 112A)](../GLOSSARY.md) Drift:** Splits, bonuses, demergers, symbol renames, and pre-`2018-02-01` FMV adjustments frequently get dropped when trades span brokers or manual imports.
3. **Wrong Expense & Statutory Threshold Math:** Accidentally deducting [STT / CTT](../GLOSSARY.md) inside Equity Delivery Capital Gains triggers Income Tax scrutiny, while forgetting to claim STT under **Sec 36(1)(xv)** inside F&O/Intraday Business Income overpays tax. Missing **[ICAI F&O Turnover](../GLOSSARY.md)** or **[Sec 44AB](../GLOSSARY.md)** audit thresholds risks penalties under Sec 271B.
4. **Mid-FY Union Budget Rate Changes:** A single Financial Year can span two different tax regimes — such as the **23 July 2024** Union Budget shift where STCG jumped from `15%` to `20%`, LTCG jumped from `10%` to `12.5%`, and the Sec 112A exemption changed from `₹1,00,000` to `₹1,25,000`.

**C21 consolidates *every live trade* across all three segment-locked brokers (plus imported legacy/manual broker tradebooks and contract notes) into one exact, `Paise(i64)`-precise, auditable Indian Financial Year (`April 1 00:00:00 IST` – `March 31 23:59:59 IST`) tax ledger** with hard SQL guards ensuring zero `PAPER`/`SHADOW` contamination.

> [!NOTE]
> **Compliance Scope Notice:** C21 produces mathematically audited, CA-ready schedules, computations, reconciliation diffs, and immutable year-end snapshots. Final ITR classification review and statutory filing remain with a qualified Chartered Accountant (CA).

### 1.2 Target User Stories & Operational Scenarios
- **True Multi-Broker FIFO Matching:** As an investor/trader using 3 segment-locked brokers under one PAN, I want a single `(pan_entity_id, isin)` FIFO engine that automatically handles splits, bonuses, demergers, and Jan 31, 2018 Sec 112A grandfathering.
- **Clean ITR-3 Business Separation & Audit Radar:** As an F&O and MCX trader, I want live separation of **Speculative Business** (Equity Intraday) vs **Non-Speculative Business** (NSE/BSE F&O & MCX), exact ICAI turnover, and early C12 alerts before crossing **Sec 44AB** limits.
- **Zero-Surprise Advance Tax & Harvesting:** As a taxpayer, I want quarterly Advance Tax estimates (`15 Jun`, `15 Sep`, `15 Dec`, `15 Mar`) with Sec 234B/234C interest projection and a March tax-loss harvesting radar showing exact post-charge tax savings.
- **Contract-Note Reconciliation & One-Click CA Pack:** As a year-end filer, I want to upload broker contract-note CSVs, inspect every discrepancy exceeding `₹1.00`, lock the reconciled FY immutably, and download a signed CA-ready `app-io` export pack.

### 1.3 Measurable Operational Outcomes
| Outcome | Target |
|---|---|
| `PAPER` / `SHADOW` / `BACKTEST` or C02 virtual-netting fill leakage into tax tables | `0` (enforced by Rust `LiveFillOnly` newtype + PostgreSQL `CHECK (mode = 'LIVE')` AND `CHECK (is_virtual_netting = FALSE)`) |
| Reconciliation accuracy vs broker annual contract notes | Within `±₹1.00` (`±100` paise) annual rounding across all segments |
| Full FY rebuild speed (`100,000` fills across 3 brokers) | `< 2.0 seconds` deterministic recomputation |
| Mid-FY Union Budget tax-rate split accuracy | `100%` date-versioned via [C10](C10_bitemporal_market_rules_ledger.md) `as_of(transfer_date)` |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Per [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), consistent compounding is measured strictly **net of execution costs and net of Indian Income Tax** while bounding Financial-Year close effort to **`<= 120 minutes/year`**:
- **After-Tax Compounding Optimization:** In India, Equity Delivery (`20%` STCG / `12.5%` LTCG above `₹1.25L` exemption) retains `10–18` percentage points more profit per rupee than top-slab Schedule BP F&O/Intraday (`30%` + surcharge + `4%` cess). C21 exposes live per-sleeve after-tax attribution, flags cross-broker FIFO lots approaching the `365`-day STCG-to-LTCG boundary, and surfaces March Sec 112A & Tax-Loss Harvesting opportunities net of C03 round-trip charges.
- **Zero Statutory Penalty & Audit Leakage (`₹25,000–₹80,000/yr` Avoided):** Automated `15 Jun / 15 Sep / 15 Dec / 15 Mar` Advance Tax alerts (`JOB_QUARTERLY_ADVANCE_TAX_REMINDER`) eliminate avoidable `1%/month` Sec 234B/234C interest; live ICAI turnover tracking against the `₹10 Crore` Sec 44AB limit (`>= 95%` digital) prevents Sec 271B penalties; exact Sec 36(1)(xv) STT deduction in Schedule BP captures every lawful rupee while disallowing STT in Schedule CG to avoid Income Tax scrutiny.
- **One-Click CA Close (`<= 120 min/year`):** Consolidating all 3 segment-locked Indian brokers (`Dhan=1`, `Zerodha=2`, `Fyers=3`) into one `(pan_entity_id, isin)` FIFO ledger and emitting the SHA-256 signed 8-file `app-io` CA ZIP pack in **`< 2.0 s`** eliminates multi-day manual spreadsheet reconciliation every April–July.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C21-*`)
- **`FR-C21-01` — Strict `LIVE`-Only, Non-Virtual Multi-Broker FY Consolidation (`01 Apr 00:00:00 IST` – `31 Mar 23:59:59 IST`):** Consume verified `LIVE` executed fills from [C08](C08_decision_ledger_post_exit_rl.md)'s `tf.ledger.tax.live_fills` stream (originating from external [C02](C02_oms_l5_simulator.md) broker fills carrying `client_order_id`, 18-char `broker_tag`, and [C03](C03_indian_rms_span_charges.md) `ChargeBreakdownPaise` separating `stt_ctt`) plus idempotent CSV imports of legacy/external broker tradebooks (`Dhan`, `Zerodha`, `Fyers`, or generic normalized CSV) partitioned by `pan_entity_id`. Physically forbid non-`LIVE` fills AND internal C02 SEBI STP virtual-netting transfers at both the Rust type layer (`LiveFillOnly`) and PostgreSQL schema (`CHECK (mode = 'LIVE')`, `CHECK (is_virtual_netting = FALSE)`, and `CHECK (broker_id IN (1, 2, 3))`).
- **`FR-C21-02` — Cross-Broker FIFO Engine, Corporate Actions & Sec 112A Grandfathering:**
  - Maintain open buy lots keyed strictly by `(pan_entity_id, isin)` ordered by `(buy_ts_utc ASC, fill_seq ASC)` across *all* brokers under that PAN.
  - Apply bi-temporal corporate actions fetched from `C10::corporate_actions` (`demerged_cost_bps`, `ratio_num`, `ratio_den`, `ex_date`) and `C10::symbol_lineage` (`entity_id`, `isin`) in [C10](C10_bitemporal_market_rules_ledger.md) on exact ex-dates:
    - **Stock Split (`num:den`):** `lot.qty = lot.qty * num / den`, `lot.unit_cost_1e4 = lot.unit_cost_1e4 * den / num` (preserves original `buy_date` and total `lot_cost_paise`).
    - **Bonus Issue (`bonus_num:bonus_den`):** Original lot stays untouched; insert a new lot with `qty = floor(existing_qty * bonus_num / bonus_den)`, `unit_cost_1e4 = 0`, `cost_paise = 0`, `buy_date = allotment_date`.
    - **Demerger / Merger (`demerged_cost_bps` from `C10::corporate_actions`):** Original lot retains `10_000 - demerged_cost_bps` of total cost; newly allotted resulting-company ISIN lot receives `demerged_cost_bps` of total cost while **preserving the original `buy_date`** per Sec 47(vid) & Sec 2(42A).
    - **Symbol Rename:** Continuity via immutable `C10::symbol_lineage.entity_id` and `isin` without triggering a disposal.
  - Apply exact **Sec 112A Grandfathering** for listed equity LTCG (`holding_days > 365`, STT paid, `buy_date < 2018-02-01`) reading official Jan 31, 2018 FMV from `C10::grandfathered_fmv_20180131`:
    `grandfathered_unit_cost = max(actual_unit_cost, min(fmv_2018_01_31, sale_unit_price))`.
  - Fetch date-versioned STCG/LTCG rates, holding periods, exemptions, surcharge caps, and `4%` cess from `C10::bitemporal_tax_rules` via `tax_rules_as_of(transfer_date)`, cleanly splitting mid-FY Union Budget transitions (e.g., **23 Jul 2024**: STCG `15% -> 20%`, LTCG `10% -> 12.5%`, Sec 112A exemption `₹1,00,000 -> ₹1,25,000`).
- **`FR-C21-03` — Mandatory Income Head Classification (100% Automated Intraday `MIS` Engine):**
  - **Cash Equity Intraday (`MIS`, automated `Zerodha` engine):** **Speculative Business Income** (`Schedule BP`, **Sec 43(5)**). Zero overnight `CNC` / `NRML` positions are generated by the automated engine!
  - **NSE/BSE F&O & MCX Non-Agri Intraday (`MIS`, automated `Dhan`/`Fyers` engines):** **Non-Speculative Business Income** (`Schedule BP`, **Sec 43(5) proviso (d)/(e)**).
  - **Statutory STT / CTT Rates (Date-Versioned via C10 `bitemporal_tax_rules` — Budget 2023 / 2024 / 2026):**
    - **Budget 2026 STT (effective Apr 1, 2026):** Futures sell **`0.05%`**, Options sell **`0.15%`** *(prior epochs preserved in C10: Budget 2023/Oct 1, 2024 `FUT 0.02%` / `OPT 0.10%`; pre-Oct 2024 `FUT 0.0125%` / `OPT 0.0625%`)*.
    - **MCX Non-Agri CTT:** Futures sell **`0.01%`**, Options sell **`0.05%`**, Options exercised **`0.01%`**.
  - **Manual External Holdings (Read-Only Tax Import Only):** If legacy or external `EQ_DELIVERY` holdings are ever imported via contract-note CSV for ITR reconciliation, they remain **read-only tax import only** (`Schedule CG` + `Schedule 112A` / ITM physical delivery booking if ever applicable) — TrueFill's automated trading engine never generates overnight `CNC` or `NRML` positions.
- **`FR-C21-04` — Official ICAI Turnover & Sec 44AB Tax Audit Monitor:**
  - **Speculative Turnover (Equity Intraday):** `sum(|trade_pnl_paise|)` across all closed intraday trades in the FY.
  - **Non-Speculative Futures Turnover:** `sum(|trade_pnl_paise|)` across all closed futures contracts.
  - **Non-Speculative Options Turnover:** Per revised ICAI Guidance Note (2022+ default): `sum(|trade_pnl_paise|)` across all closed/expired options trades; optional legacy per-FY toggle (`c21.icai.include_options_sale_premium_legacy`) adds `sum(option_sale_premium_paise)` for pre-2022 FYs or conservative CA instruction.
  - **Sec 44AB Monitors:** Track live FY turnover against: (a) `₹10 Crore` (`10_000_000_000` paise) when digital transaction ratio `>= 95.0%`; (b) `₹2 Crore` / `₹3 Crore` presumptive Sec 44AD thresholds (`<= 5%` cash receipts); and (c) `< 6.0%` net digital profit with total taxable income exceeding basic exemption (`₹3,00,000` New Regime / `₹2,50,000` Old Regime). Emit C12 `P1` alerts at `80%`, `95%`, and `100%` of the active threshold.
- **`FR-C21-05` — Exact Sec 36(1)(xv) STT/CTT & Deductible Expense Split:**
  - **Schedule CG (Equity Delivery):** Strictly **DISALLOW** buy-side and sell-side STT; allow brokerage, stamp duty, exchange txn, SEBI turnover fee, IPFT, DP charges, and GST on eligible charges.
  - **Schedule BP (Intraday, F&O, MCX):** Strictly **ALLOW** STT and CTT under **Sec 36(1)(xv)** plus all statutory charges and operator-entered business overheads (`tax_business_expenses`: data feeds, VPS/internet, hardware depreciation, advisory/CA fees) with receipt hash links.
- **`FR-C21-06` — Indian Loss Set-Off, Carry-Forward & Quarterly Advance Tax Estimator:**
  - Apply the statutory Indian Loss Set-Off & Carry-Forward Matrix (Section 6.2) across intra-head, inter-head, and brought-forward losses (`STCL` 8 yrs, `LTCL` 8 yrs, `Speculative` 4 yrs, `Non-Speculative` 8 yrs).
  - Compute **Quarterly Advance Tax** liability when net annual tax `>= ₹10,000` (`1_000_000` paise): `15 Jun` (`15%`, 234C safe harbor `12%`), `15 Sep` (`45%`, 234C safe harbor `36%`), `15 Dec` (`75%`), `15 Mar` (`100%`), plus exact **Sec 234B** (`1%/month` if paid `< 90%` by 31 Mar) and **Sec 234C** (`1%/month` shortfall interest respecting the capital-gains post-installment proviso) estimators, firing C12 `P1` reminders `7 days` prior to each due date.
- **`FR-C21-07` — Tax-Loss Harvesting (TLH) & 112A Exemption Radar:** During the March harvesting window (and on demand in UI), surface unrealized losing Equity Delivery lots and unused annual Sec 112A exemption (`₹1,25,000`), showing exact estimated tax savings net of C03 round-trip charges — **strictly informational; never auto-generates orders**.
- **`FR-C21-08` — Contract-Note CSV Reconciliation, Immutable FY Lock & CA Export Pack (`app-io`):** Import broker tradebook/contract-note CSVs with SHA-256 deduplication, compare line-by-line against TrueFill fills/charges, flag every discrepancy `> ₹1.00` (`100` paise) or missing opening lot (`MISSING_OPENING_LOT` blocks FY lock!), lock reconciled FYs immutably (requiring TOTP + `app-audit`), and export the 8-file CA-ready pack via `app-io`.

### 2.2 Non-Functional Requirements (`NFR-C21-*`)
| Requirement ID | Metric | Exact Target | Verification Method |
|---|---|---|---|
| `NFR-C21-01` | Monetary arithmetic precision | Exact `Price(i64)` (`1e-4`) and `Paise(i64)` (`₹1 = 100`); `0` `f64` floats in ledger math | Clippy lint + property tests |
| `NFR-C21-02` | Non-live & virtual-netting trade contamination | `0` rows (`SQLSTATE 23514` check-constraint rejection on any `PAPER`/`SHADOW`, `Sim=255`, or `is_virtual_netting = true` insert) | Integration constraint test + C20 Drill 12 |
| `NFR-C21-03` | Full FY recomputation latency (`100,000` fills) | `< 2000 ms` end-to-end including FIFO + BP + Loss Set-Off | Criterion benchmark |
| `NFR-C21-04` | Contract-note annual reconciliation tolerance | `<= ₹1.00` (`100` paise) per trade & FY segment | Golden CA fixture suite |
| `NFR-C21-05` | Export pack integrity | `100%` SHA-256 manifest verification recorded in `app-audit` | Export verification test |

### 2.3 Complete Configuration Parameter Contract
| Parameter Key | Type | Default | Unit | Valid Range `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `c21.recon.diff_tolerance_paise` | `i64` | `100` | paise (`₹0.01`) | `[0..500]` | Strictly-greater trigger: `abs(diff_paise) > 100` (`> ₹1.00`) flags a reconciliation diff row. |
| `c21.icai.include_options_sale_premium_legacy` | `bool` | `false` | flag | `[false..true]` | Per-FY override; `false` uses 2022 revised ICAI `sum(\|pnl\|)`; `true` adds option sale premium for pre-2022 FYs. |
| `c21.sec44ab.digital_txn_pct_floor` | `f64` | `95.0` | percent | `[95.0..100.0]` | Inclusive; digital ratio `>= 95.0%` unlocks the `₹10 Crore` Sec 44AB threshold; below `95.0%` falls back to `₹1 Crore` (`₹2/3 Cr` 44AD). |
| `c21.sec44ab.alert_warn_pct` | `f64` | `80.0` | percent | `[50.0..95.0]` | Inclusive; reaching `>= 80.0%` of active 44AB limit emits C12 `P1` warning once per milestone (`80%`, `95%`, `100%`). |
| `c21.advance_tax.min_liability_paise` | `i64` | `1000000` | paise | `[1000000..1000000]` | Statutory floor `₹10,000` (Sec 208); below this amount quarterly Advance Tax installments & 234B/C are `0`. |
| `c21.advance_tax.reminder_days_before` | `u16` | `7` | days | `[1..30]` | Inclusive; schedules C12 `P1` reminder cards exactly `N` calendar days prior to 15 Jun, 15 Sep, 15 Dec, and 15 Mar. |
| `c21.tax_regime.default_choice` | `String` | `"NEW_115BAC"` | enum string | `["NEW_115BAC", "OLD"]` | Governs business/slab income estimation and basic exemption (`₹3,00,000` New vs `₹2,50,000` Old; STCG/LTCG use special C10 rates). |
| `c21.tlh.min_net_tax_saving_paise` | `i64` | `250000` | paise | `[10000..5000000]` | Inclusive; TLH radar displays candidates whose estimated tax saving minus round-trip charges `>= ₹2,500`. |
| `c21.import.max_csv_size_mib` | `u32` | `50` | MiB | `[1..250]` | Inclusive; CSV uploads exceeding limit return HTTP `413 Payload Too Large` cleanly before parsing. |
| `c21.fy_lock.require_zero_unresolved_diffs` | `bool` | `true` | flag | `[false..true]` | When `true`, `POST /api/v1/tax/fy/{fy}/lock` refuses locking if any `MISSING_OPENING_LOT` or unacknowledged `> ₹1` diff exists. |

---

## 3. Out of Scope

### 3.1 Explicit Non-Goals & Component Ownership Boundaries
- **Direct Income Tax Portal e-Filing / Digital Signature Certificate (DSC) Submission:** Handled by the operator or their CA using TrueFill's exported schedules.
- **Non-Trading Personal Income Heads (Salary, House Property, VDA/Crypto, Foreign RSUs):** Outside TrueFill's automated fill ledger (only an optional manual `other_slab_income_paise` input is accepted for Advance Tax slab estimation).
- **GST Registration or Invoicing Compliance:** Out of scope for individual/HUF retail securities trading accounts.
- **Live Pre-Trade Charge Estimation:** Owned by [C03](C03_indian_rms_span_charges.md); C21 consumes exact realized post-trade charges and reconciles them against actual contract notes.

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| Precondition ID | Explicit Precondition | Exact Verification Check | Enforcement Cadence | Deterministic Failure Action |
|---|---|---|---|---|
| `PRE-C21-01` | [C10](C10_bitemporal_market_rules_ledger.md) holds effective-dated `bitemporal_tax_rules` (including the `2024-07-23` Budget split), `corporate_actions` (`demerged_cost_bps`), `symbol_lineage` (`entity_id`), and `grandfathered_fmv_20180131` | Query `C10::tax_rules_as_of(transfer_date)` continuity over `[fy_start..fy_end]` confirming zero date gaps | Boot + before every FY compute | Abort tax run with `MissingTaxRuleWindow { date }`; emit C12 `P1` |
| `PRE-C21-02` | PostgreSQL `tax_trade_fills` carries active `CHECK (mode = 'LIVE')`, `CHECK (is_virtual_netting = FALSE)`, and `CHECK (broker_id IN (1, 2, 3))` constraints | Verify `chk_tax_fills_live_only` and `chk_tax_fills_no_virtual_netting` exist in `pg_constraint` | Boot (blocking) | Refuse to start `tf-tax` worker (`EX_CONFIG`) |
| `PRE-C21-03` | Historical opening holdings bought prior to TrueFill adoption (plus `C10::grandfathered_fmv_20180131` lookups for pre-`2018-02-01` ISINs) are imported for each active `pan_entity_id` | Run FIFO dry-check verifying `available_lot_qty >= sell_qty` for every equity disposal | Nightly + pre-lock | Flag `MISSING_OPENING_LOT` error; **block FY lock** until supplied |
| `PRE-C21-04` | All live trades carry a valid 12-character ISIN (for EQ) and canonical `InstrumentId` | Validate regex `^IN[A-Z0-9]{10}$` on Equity Delivery fills during ingestion | On every fill ingest | Quarantine fill to `tax_ingest_exceptions` + C12 `P1`; never drop silently |
| `PRE-C21-05` | All timestamps are converted cleanly to `Asia/Kolkata` (`UTC+05:30`) for Indian FY boundary assignment (`Apr 1 00:00:00 IST` – `Mar 31 23:59:59 IST`) | Verify `tzdata` `Asia/Kolkata` offset (`+19800 s`) at boot | Boot | Abort if IST timezone conversion fails sanity check |
| `PRE-C21-06` | Operator's CA confirms entity-level Trader-vs-Investor classification and Sec 44AD prior-5-year opt-out history | Check `tax_entities.ca_profile_confirmed_at IS NOT NULL` before marking FY ready | Pre-lock UI check | Display non-blocking CA confirmation banner inside Tax Desk export modal |

---

## 5. Omissions & Planned Deferrals

### 5.1 Confirmation of Zero v1 Spec Omissions
All v1 functional requirements (`FR-C21-01` through `FR-C21-08`), exact PostgreSQL 17 DDL with `CHECK (mode = 'LIVE')`, **multi-entity/family PAN partitioning (`tax_entities.pan_entity_id` selector)**, **automated dividend + AIS/TIS JSON reconciliation helper** (matching TDS `Sec 194` credits against open FIFO holdings on record dates), cross-broker FIFO & corporate-action equations, Sec 112A grandfathering formula, date-versioned pre/post-23 Jul 2024 tax rates, ICAI turnover equations, Sec 44AB thresholds, Sec 36(1)(xv) STT split, Loss Set-Off & Carry-Forward Matrix, Advance Tax & Sec 234B/234C formulas, CSV import schema, and the 8-file CA export pack are **100% specified in v1 with zero omissions**.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Direct Income Tax Portal e-Filing / DSC Submission:** Permanently out of scope; final statutory filing stays with the operator/CA using TrueFill's signed 8-file CA pack.
- **Multi-Entity/Family PAN Partitioning & AIS/TIS Dividend JSON Reconciliation (Promoted Into v1):** Both the UI entity switcher over `tax_entities.pan_entity_id` (independent FIFO queues, `₹1,25,000` Sec 112A exemption per PAN, independent Sec 44AB thresholds) and the local AIS/TIS JSON dividend + TDS (`Sec 194`) reconciliation parser inside `crates/tf-tax` ship directly inside **v1**.
- **Universal CA Pack Over Volatile ITD Schemas:** v1 exports universal CA-ready CSV/Excel workbooks (`Schedule 112A`, `Schedule CG`, `Schedule BP`) accepted by Winman, CompuTax, ClearTax, and ITD utility, avoiding brittle annual ITD JSON schema churn.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates, Modules & Service Ownership
| Crate / Service | Module Path | Exact Responsibility |
|---|---|---|
| `crates/tf-tax` | `src/types.rs` | `LiveFillOnly`, `PanEntityId`, `FyLabel`, `IncomeHead`, `ChargeBreakdown`, `Paise(i64)`, `Price(i64)` |
| `crates/tf-tax` | `src/fifo.rs` | Cross-broker `(pan_entity_id, isin)` FIFO queue, split/bonus/merger/demerger/rename lot transforms, Sec 112A grandfathering |
| `crates/tf-tax` | `src/business.rs` | Speculative (EQ Intraday) & Non-Speculative (F&O/MCX) P&L, physical delivery booking, ICAI turnover, Sec 36(1)(xv) STT deduction |
| `crates/tf-tax` | `src/setoff.rs` | Statutory Indian Loss Set-Off & Carry-Forward engine (`STCL`, `LTCL`, `Speculative 4y`, `Non-Speculative 8y`) |
| `crates/tf-tax` | `src/advance_tax.rs` | Date-versioned C10 rate calculator, surcharge/cess (`4%`), Sec 44AB threshold monitor, quarterly Advance Tax + Sec 234B/234C estimator |
| `crates/tf-tax` | `src/reconcile.rs` | Multi-broker CSV parsers, SHA-256 deduplication, `> ₹1` diff detector, `MISSING_OPENING_LOT` verifier |
| `crates/tf-tax` | `src/export.rs` | `app-io` 8-file CA export pack builder, SHA-256 manifest generator, immutable FY lock sealer (`app-audit`) |
| `services/event-worker` | `src/tax_jobs.rs` | C11 Lane 2 nightly FY ledger sync (`NSE_CLOSE+15m`) & quarterly Advance Tax / 44AB alert checks |
| `services/api-gateway` | `src/routes/tax.rs` | OpenAPI 3.1 endpoints for UI Tax Desk, CSV import, diff resolution, TOTP-gated FY lock, and CA pack download |

### 6.2 Exact Rust Structs, Statutory Formulas & Matrices

#### Core Rust Types, Sec 112A Grandfathering & Corporate-Action Lot Transforms
```rust
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// Canonical TrueFill primitives (tf-core):
// InstrumentId = "{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}" -> InstrumentKey(u64)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(transparent)]
pub struct InstrumentKey(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(transparent)]
pub struct Price(pub i64); // Scaled by 10_000 (₹1.0000 = 10_000)

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(transparent)]
pub struct Paise(pub i64); // Monetary total (₹1.00 = 100)

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum BrokerId { Dhan = 1, Zerodha = 2, Fyers = 3, Sim = 255 } // Sim=255 rejected by LiveFillOnly

/// Enforced live-only, external-fill newtype consumed from C08 `tf.ledger.tax.live_fills`.
/// Constructor rejects any non-LIVE fill, `BrokerId::Sim`, or C02 `is_virtual_netting == true` fill.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveFillOnly {
    pub tax_fill_id: Uuid,
    pub pan_entity_id: Uuid,
    pub broker_id: BrokerId,              // Strictly 1..=3 (Dhan=1, Zerodha=2, Fyers=3)
    pub is_virtual_netting: bool,         // Invariant: strictly false
    pub client_order_id: Option<String>,  // 22-char C02 ID (required for LIVE_OMS)
    pub broker_tag: Option<String>,       // 18-char C02 tag (required for LIVE_OMS)
    pub exchange_trade_id: String,
    pub order_id: String,
    pub instrument_key: InstrumentKey,
    pub instrument_id: String,
    pub isin: Option<String>,
    pub entity_id: Uuid,                  // From C10::symbol_lineage.entity_id
    pub qty: i64,
    pub price_1e4: Price,
    pub charges: ChargeBreakdownPaise,
    pub trade_ts_utc: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IncomeHead { CapitalGainsStcg, CapitalGainsLtcg112A, SpeculativeBusinessBp, NonSpeculativeBusinessBp }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChargeBreakdownPaise {
    pub brokerage: Paise,
    pub stt_ctt: Paise,       // DISALLOWED in Schedule CG; ALLOWED in Schedule BP (Sec 36(1)(xv))
    pub exchange_txn: Paise,
    pub sebi_fee: Paise,
    pub stamp_duty: Paise,
    pub ipft: Paise,
    pub dp_charges: Paise,
    pub gst: Paise,
}

impl ChargeBreakdownPaise {
    /// Exact deductible transfer/acquisition charges for Schedule CG (strictly excludes STT).
    pub fn deductible_for_capital_gains(&self) -> Paise {
        Paise(
            self.brokerage.0 + self.exchange_txn.0 + self.sebi_fee.0
                + self.stamp_duty.0 + self.ipft.0 + self.dp_charges.0 + self.gst.0,
        )
    }

    /// Exact deductible charges for Schedule BP (includes STT/CTT per Sec 36(1)(xv)).
    pub fn deductible_for_business_bp(&self) -> Paise {
        Paise(self.deductible_for_capital_gains().0 + self.stt_ctt.0)
    }
}

/// Sec 112A Statutory Grandfathering Formula (exact integer Price(i64) arithmetic).
/// Applies ONLY when buy_date < 2018-02-01 and disposal qualifies as listed equity LTCG.
pub fn sec_112a_unit_cost(
    buy_date: NaiveDate,
    actual_unit_cost: Price,
    fmv_2018_01_31: Option<Price>,
    sale_unit_price: Price,
) -> Result<Price, TaxError> {
    let cutoff = NaiveDate::from_ymd_opt(2018, 2, 1).expect("valid static date");
    if buy_date < cutoff {
        let fmv = fmv_2018_01_31.ok_or(TaxError::MissingJan312018Fmv)?;
        // cost = max(actual_cost, min(fmv_2018_01_31, sale_price))
        let capped_fmv = Price(fmv.0.min(sale_unit_price.0));
        Ok(Price(actual_unit_cost.0.max(capped_fmv.0)))
    } else {
        Ok(actual_unit_cost)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CorporateActionTransform {
    /// qty_new = qty * num / den; unit_cost_new = unit_cost * den / num; buy_date unchanged
    Split { num: i64, den: i64 },
    /// Original lot unchanged; inserts new lot: qty = floor(qty * bonus_num / bonus_den), cost = 0, buy_date = allotment_date
    Bonus { bonus_num: i64, bonus_den: i64, allotment_date: NaiveDate },
    /// Demerger: original ISIN keeps (10_000 - demerged_cost_bps)/10_000 of cost; new ISIN gets demerged_cost_bps/10_000 keeping original buy_date
    Demerger { new_isin: String, share_ratio_num: i64, share_ratio_den: i64, demerged_cost_bps: i64 },
    /// Merger: converts old ISIN lots into target ISIN using swap ratio preserving original buy_date and aggregate cost
    Merger { target_isin: String, swap_num: i64, swap_den: i64 },
    /// Symbol rename: updates display symbol via entity_id continuity; zero lot mutation
    SymbolRename { new_symbol: String },
}
```

#### Date-Versioned Indian Capital Gains Rates (Fetched From `C10::bitemporal_tax_rules` via `tax_rules_as_of(transfer_date)`)
| Statutory Rule | Effective `<= 2024-07-22` | Effective `>= 2024-07-23` (Union Budget 2024) | Statutory Citation |
|---|---|---|---|
| Listed Equity STCG Rate (`holding_days <= 365`) | `15.0%` | `20.0%` | Sec 111A |
| Listed Equity LTCG Rate (`holding_days > 365`) | `10.0%` | `12.5%` | Sec 112A |
| Annual Sec 112A LTCG Exemption Limit | `₹1,00,000` (`10_000_000` paise) | `₹1,25,000` (`12_500_000` paise) | Sec 112A(6) |
| Max Surcharge Cap on Sec 111A / 112A Gains | `15.0%` | `15.0%` | Finance Act Surcharge Cap |
| Health & Education Cess (on Tax + Surcharge) | `4.0%` (`400 bps`) | `4.0%` (`400 bps`) | Finance Act |

#### Statutory Indian Loss Set-Off & Carry-Forward Matrix
| Loss Category | Same-FY Intra-Head Set-Off | Same-FY Inter-Head Set-Off | Carry-Forward Max Years | Future-FY Set-Off Allowed Against | Mandatory Filing Rule |
|---|---|---|---|---|---|
| **Short-Term Capital Loss (`STCL`)** | `STCG` and `LTCG` | None (cannot offset Business or Salary) | `8` Assessment Years | `STCG` and `LTCG` | Must file ITR on or before Sec 139(1) due date |
| **Long-Term Capital Loss (`LTCL`)** | `LTCG` **only** | None | `8` Assessment Years | `LTCG` **only** | Must file ITR on or before Sec 139(1) due date |
| **Speculative Business Loss (EQ Intraday)** | `Speculative Profit` **only** | None | `4` Assessment Years | `Speculative Profit` **only** | Must file ITR on or before Sec 139(1) due date |
| **Non-Speculative Business Loss (F&O / MCX)** | `Non-Speculative` and `Speculative` Business | Non-salary heads (e.g., Other Sources, House Property up to statutory cap) | `8` Assessment Years | `Business Income` (Speculative & Non-Speculative) | Must file ITR on or before Sec 139(1) due date |

#### Quarterly Advance Tax Schedule & Sec 234B / 234C Formulas
- Triggered when `estimated_net_tax_after_tds_paise >= 1_000_000` (`₹10,000`).
- **Cumulative Quarterly Schedule:**
  - **Q1 (`15 Jun`):** `15%` required (`>= 12%` avoids Sec 234C Q1 interest). Shortfall interest = `shortfall * 1% * 3 months`.
  - **Q2 (`15 Sep`):** `45%` required (`>= 36%` avoids Sec 234C Q2 interest). Shortfall interest = `shortfall * 1% * 3 months`.
  - **Q3 (`15 Dec`):** `75%` required. Shortfall interest = `shortfall * 1% * 3 months`.
  - **Q4 (`15 Mar`):** `100%` required. Shortfall interest = `shortfall * 1% * 1 month`.
  - **Capital Gains Proviso (Sec 234C(1) first proviso):** No Sec 234C interest is charged on capital gains arising *after* an installment date provided the full tax on those gains is paid across the remaining quarterly installments (or by `31 Mar` if arising after `15 Mar`).
- **Sec 234B Default Interest:** If total Advance Tax paid by `31 Mar` is `< 90%` of final assessed tax, accrue `1%` simple interest per month (or part of month) from `1 Apr` until date of self-assessment tax payment.

#### Contract-Note CSV Import Schema & CA-Ready `app-io` Export Pack
- **Normalized CSV Import Columns:** `broker_name, exchange, segment, symbol, isin, instrument_id, trade_date_ist, trade_time_ist, side, qty, price, order_id, exchange_trade_id, brokerage, stt_ctt, exchange_txn, sebi_fee, stamp_duty, ipft, dp_charges, gst`.
- **Deterministic Deduplication Hash (SHA-256):** `sha256(pan_entity_id | broker_id | exchange | exchange_trade_id | order_id | canonical_instrument_or_isin | trade_ts_utc_ms | side | qty | price_1e4)`. Re-uploading overlapping CSVs cleanly skips duplicate hashes and reports `{ inserted, skipped_duplicates, flagged_diffs }`.
- **8-File CA-Ready `app-io` Export Pack (`truefill_tax_{pan_masked}_{fy}_v{ver}.zip`):**
  1. `01_summary_pnl_and_tax_computation.csv` (Consolidated CG + Speculative BP + Non-Speculative BP + Loss Set-Off + Tax/Surcharge/Cess)
  2. `02_schedule_112a_scripwise.csv` (Exact ITD Schedule 112A columns: ISIN, Scrip Name, Units, Sale Date, Sale Value, Buy Date, Cost, Jan 31 2018 FMV, Transfer Exp excl. STT, LTCG)
  3. `03_schedule_cg_stcg_ltcg_detail.csv` (Split into pre- and post-mid-FY Union Budget sub-periods such as `23 Jul 2024` per C10 effective windows, linked to exact buy/sell trade IDs)
  4. `04_schedule_bp_speculative_intraday.csv` (Trade-level Equity Intraday register + ICAI Turnover + Sec 36(1)(xv) STT)
  5. `05_schedule_bp_nonspeculative_fno_mcx.csv` (Trade-level F&O & MCX register + Physical Delivery tags + ICAI Turnover + Sec 44AB assessment)
  6. `06_closing_holdings_fifo_balance_sheet.csv` (Open Equity Delivery FIFO lots as on `31 Mar 23:59:59 IST` with adjusted cost basis)
  7. `07_business_expenses_and_advance_tax.csv` (Overhead ledger + quarterly Advance Tax & Sec 234B/234C worksheet)
  8. `08_reconciliation_diffs_and_sha256_manifest.json` (Contract-note reconciliation audit + SHA-256 checksums of files `01`–`07` matching `app-audit`)

### 6.3 Exact PostgreSQL 17 DDL, Valkey Keys & NATS Subjects

```sql
CREATE TABLE tax_entities (
    pan_entity_id           UUID PRIMARY KEY,
    display_label           TEXT NOT NULL,
    pan_hash                BYTEA NOT NULL UNIQUE, -- salted SHA-256 for index; encrypted PAN stored in OpenBao
    entity_type             TEXT NOT NULL CHECK (entity_type IN ('INDIVIDUAL', 'HUF')),
    default_tax_regime      TEXT NOT NULL DEFAULT 'NEW_115BAC' CHECK (default_tax_regime IN ('NEW_115BAC', 'OLD')),
    ca_profile_confirmed_at TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE tax_trade_fills (
    tax_fill_id         UUID PRIMARY KEY,
    fill_seq            BIGSERIAL NOT NULL,
    pan_entity_id       UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    mode                TEXT NOT NULL CONSTRAINT chk_tax_fills_live_only CHECK (mode = 'LIVE'), -- HARD GUARD: PAPER/SHADOW/BACKTEST PHYSICALLY IMPOSSIBLE!
    is_virtual_netting  BOOLEAN NOT NULL DEFAULT FALSE CONSTRAINT chk_tax_fills_no_virtual_netting CHECK (is_virtual_netting = FALSE), -- HARD GUARD: C02 SEBI STP VIRTUAL TRANSFERS PHYSICALLY EXCLUDED!
    source              TEXT NOT NULL CHECK (source IN ('LIVE_OMS', 'IMPORTED_CSV', 'OPENING_HOLDING', 'PHYSICAL_SETTLEMENT')),
    broker_id           SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)), -- Dhan=1, Zerodha=2, Fyers=3; Sim=255 excluded
    exchange            TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    segment             TEXT NOT NULL CHECK (segment IN ('EQ_DELIVERY', 'EQ_INTRADAY', 'FO_FUT', 'FO_OPT', 'MCX_FUT', 'MCX_OPT')),
    instrument_id       TEXT NOT NULL,
    isin                TEXT,
    entity_id           UUID NOT NULL, -- C10::symbol_lineage.entity_id
    side                TEXT NOT NULL CHECK (side IN ('BUY', 'SELL')),
    qty                 BIGINT NOT NULL CHECK (qty > 0),
    price_1e4           BIGINT NOT NULL CHECK (price_1e4 >= 0),
    gross_value_paise   BIGINT NOT NULL CHECK (gross_value_paise >= 0),
    brokerage_paise     BIGINT NOT NULL DEFAULT 0,
    stt_ctt_paise       BIGINT NOT NULL DEFAULT 0,
    exchange_txn_paise  BIGINT NOT NULL DEFAULT 0,
    sebi_fee_paise      BIGINT NOT NULL DEFAULT 0,
    stamp_duty_paise    BIGINT NOT NULL DEFAULT 0,
    ipft_paise          BIGINT NOT NULL DEFAULT 0,
    dp_charges_paise    BIGINT NOT NULL DEFAULT 0,
    gst_paise           BIGINT NOT NULL DEFAULT 0,
    client_order_id     CHAR(22), -- C02 canonical 22-char ID (required when source = 'LIVE_OMS')
    broker_tag          CHAR(18), -- C02 bijective 18-char tag (required when source = 'LIVE_OMS')
    exchange_trade_id   TEXT NOT NULL,
    order_id            TEXT NOT NULL,
    trade_ts_utc        TIMESTAMPTZ NOT NULL,
    fy_label            TEXT NOT NULL, -- Derived strictly in Asia/Kolkata: e.g. 'FY2026-27'
    dedup_sha256        BYTEA NOT NULL UNIQUE,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (segment <> 'EQ_DELIVERY' OR (isin IS NOT NULL AND isin ~ '^IN[A-Z0-9]{10}$')),
    CHECK (source <> 'LIVE_OMS' OR (client_order_id IS NOT NULL AND broker_tag IS NOT NULL))
);

CREATE INDEX idx_tax_fills_pan_isin_ts ON tax_trade_fills (pan_entity_id, isin, trade_ts_utc ASC, fill_seq ASC);
CREATE INDEX idx_tax_fills_pan_fy ON tax_trade_fills (pan_entity_id, fy_label, segment);

CREATE TABLE tax_fifo_lots (
    lot_id                  UUID PRIMARY KEY,
    pan_entity_id           UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    isin                    TEXT NOT NULL,
    origin_fill_id          UUID NOT NULL REFERENCES tax_trade_fills(tax_fill_id),
    origin_broker_id        SMALLINT NOT NULL CHECK (origin_broker_id IN (1, 2, 3)),
    buy_date_ist            DATE NOT NULL,
    original_qty            BIGINT NOT NULL CHECK (original_qty > 0),
    remaining_qty           BIGINT NOT NULL CHECK (remaining_qty >= 0),
    adjusted_unit_cost_1e4  BIGINT NOT NULL CHECK (adjusted_unit_cost_1e4 >= 0),
    fmv_2018_01_31_1e4      BIGINT,
    corp_action_lineage     JSONB NOT NULL DEFAULT '[]'::JSONB,
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_tax_fifo_open ON tax_fifo_lots (pan_entity_id, isin, buy_date_ist ASC) WHERE remaining_qty > 0;

CREATE TABLE tax_matched_disposals (
    disposal_id             UUID PRIMARY KEY,
    pan_entity_id           UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    fy_label                TEXT NOT NULL,
    sell_fill_id            UUID NOT NULL REFERENCES tax_trade_fills(tax_fill_id),
    buy_lot_id              UUID NOT NULL REFERENCES tax_fifo_lots(lot_id),
    isin                    TEXT NOT NULL,
    matched_qty             BIGINT NOT NULL CHECK (matched_qty > 0),
    buy_date_ist            DATE NOT NULL,
    sell_date_ist           DATE NOT NULL,
    holding_days            INT NOT NULL CHECK (holding_days >= 0),
    gain_class              TEXT NOT NULL CHECK (gain_class IN ('STCG_111A', 'LTCG_112A')),
    sale_value_paise        BIGINT NOT NULL,
    cost_basis_paise        BIGINT NOT NULL,
    grandfathered_applied   BOOLEAN NOT NULL DEFAULT FALSE,
    transfer_exp_excl_stt   BIGINT NOT NULL CHECK (transfer_exp_excl_stt >= 0),
    net_gain_paise          BIGINT NOT NULL,
    applied_rate_bps        INT NOT NULL -- e.g. 1500, 2000, 1000, 1250 from C10
);

CREATE TABLE tax_business_pnl (
    bp_row_id               UUID PRIMARY KEY,
    pan_entity_id           UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    fy_label                TEXT NOT NULL,
    business_head           TEXT NOT NULL CHECK (business_head IN ('SPECULATIVE_INTRADAY', 'NON_SPECULATIVE_FNO_MCX')),
    instrument_id           TEXT NOT NULL,
    close_date_ist          DATE NOT NULL,
    gross_pnl_paise         BIGINT NOT NULL,
    stt_ctt_deducted_paise  BIGINT NOT NULL CHECK (stt_ctt_deducted_paise >= 0),
    other_charges_paise     BIGINT NOT NULL CHECK (other_charges_paise >= 0),
    net_pnl_paise           BIGINT NOT NULL,
    icai_turnover_paise     BIGINT NOT NULL CHECK (icai_turnover_paise >= 0),
    icai_legacy_opt_prem    BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE TABLE tax_business_expenses (
    expense_id              UUID PRIMARY KEY,
    pan_entity_id           UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    fy_label                TEXT NOT NULL,
    category                TEXT NOT NULL CHECK (category IN ('DATA_FEED','VPS_INTERNET','HARDWARE_DEPR','ADVISORY_CA','SOFTWARE','OTHER')),
    amount_paise            BIGINT NOT NULL CHECK (amount_paise > 0),
    incurred_date_ist       DATE NOT NULL,
    receipt_sha256          TEXT NOT NULL,
    notes                   TEXT NOT NULL,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE tax_recon_diffs (
    diff_id                 UUID PRIMARY KEY,
    pan_entity_id           UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    fy_label                TEXT NOT NULL,
    broker_id               SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    diff_kind               TEXT NOT NULL CHECK (diff_kind IN ('MISSING_IN_TRUEFILL','MISSING_IN_BROKER','AMOUNT_DIFF_GT_1INR','MISSING_OPENING_LOT','CORP_ACTION_MISMATCH')),
    delta_paise             BIGINT NOT NULL,
    details_json            JSONB NOT NULL,
    resolved                BOOLEAN NOT NULL DEFAULT FALSE,
    resolved_by_note        TEXT,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE tax_fy_snapshots (
    snapshot_id             UUID PRIMARY KEY,
    pan_entity_id           UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    fy_label                TEXT NOT NULL,
    version_num             INT NOT NULL CHECK (version_num >= 1),
    state                   TEXT NOT NULL CHECK (state IN ('LOCKED', 'SUPERSEDED_BY_AMENDMENT')),
    summary_json            JSONB NOT NULL,
    export_manifest_sha256  TEXT NOT NULL,
    locked_by_totp_audit_id UUID NOT NULL,
    locked_at               TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (pan_entity_id, fy_label, version_num)
);
```

| Transport | Subject / Key | Purpose |
|---|---|---|
| NATS JetStream (Consume) | `tf.ledger.tax.live_fills` | Verified `mode = 'LIVE'`, `is_virtual_netting = false`, `broker_id IN (1,2,3)` external fill feed emitted by [C08](C08_decision_ledger_post_exit_rl.md) carrying `ChargeBreakdownPaise`, `client_order_id`, and `broker_tag` |
| NATS JetStream (Publish) | `tf.tax.fy_recomputed` | Notifies [UI Tax Desk](UI_operator_command_center.md) after nightly C11 Lane 2 ledger rebuild or CSV import |
| NATS JetStream (Publish) | `tf.alerts.emit.p0` / `tf.alerts.emit.p1` | Emits `P0` on any paper/virtual-netting contamination attempt and `P1` for Sec 44AB thresholds, Advance Tax due dates, and `> ₹1` contract-note diffs to [C12](C12_notification_alerting_engine.md) |
| Valkey 8 | `tf:tax:fy_summary:{pan_entity_id}:{fy_label}` | Caches latest Tax Desk summary card (`TTL = 300 s`, invalidated on fill ingest or CSV upload) |

### 6.4 Exact Internal & Cross-Component Interfaces
- **OpenAPI 3.1 REST Endpoints (`services/api-gateway`):**
  - `GET /api/v1/tax/fy/{fy_label}/summary?pan_entity_id={uuid}` — full CG, BP, ICAI turnover, 44AB status, Loss Set-Off, and Advance Tax DTO.
  - `POST /api/v1/tax/fy/{fy_label}/import-csv` — multipart CSV upload (`<= 50 MiB`), returns `{ inserted, skipped_duplicates, new_diffs }`.
  - `GET /api/v1/tax/fy/{fy_label}/tlh-radar` — unrealized losing EQ Delivery lots + unused Sec 112A exemption.
  - `POST /api/v1/tax/fy/{fy_label}/expenses` — add deductible business overhead row.
  - `POST /api/v1/tax/fy/{fy_label}/lock` — **TOTP-gated** immutable FY snapshot creation (*UI prompt:* **"6-Digit Phone Code (Authenticator App)"**, offline 30-second rolling code via Apple Passwords / Google Authenticator / 1Password / Authy; **never** an SMS OTP, **never** required for Emergency Stop or tightening risk limits; fails if unresolved `MISSING_OPENING_LOT` or `> ₹1` diffs exist).
  - `GET /api/v1/tax/fy/{fy_label}/export-pack` — streams the signed 8-file `app-io` ZIP bundle.

### 6.5 Cross-Cluster Integration & Handshake Matrix
| Direction | Peer Component | Exact Protocol / Key / Subject / Table Handshake | Contract Guarantee & Failure-Propagation Behavior |
|---|---|---|---|
| **Upstream Fill Feed** | [C08 Ledger](C08_decision_ledger_post_exit_rl.md), [C02 OMS](C02_oms_l5_simulator.md), [C03 RMS](C03_indian_rms_span_charges.md) | NATS JetStream `tf.ledger.tax.live_fills` -> `tax_trade_fills` (`mode = 'LIVE'`, `is_virtual_netting = FALSE`, `broker_id IN (1,2,3)`, `ChargeBreakdownPaise`, `client_order_id`, `broker_tag`) | Rejects any `PAPER`/`SHADOW`, `Sim=255`, or C02 STP virtual-netting fill at both Rust `LiveFillOnly` and Postgres `SQLSTATE 23514`, firing C12 `P0` `C21_PAPER_CONTAMINATION_ATTEMPT`. |
| **Upstream Rules & Actions** | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | SQL/API reads of `C10::bitemporal_tax_rules` (`tax_rules_as_of(transfer_date)`), `C10::corporate_actions` (`demerged_cost_bps`), `C10::symbol_lineage` (`entity_id`), and `C10::grandfathered_fmv_20180131` | Any date gap aborts FY compute with `MissingTaxRuleWindow` + C12 `P1`; missing pre-2018 FMV or pending demerger ratio flags `tax_recon_diffs` and blocks FY lock until resolved. |
| **Upstream Scheduler** | [C11 Resumable Jobs](C11_resumable_job_workflow_engine.md) | Lane 2 nightly job (`NSE_CLOSE+15m`) using `CheckpointCursor::C21TaxReconcile` (`pan_entity_id`, `fy_label`, `last_fill_seq`) | Crash-safe incremental rebuild; retries transient DB faults and routes permanent parse/rule failures to C11 `job_dlq` + C12 `P1`. |
| **Downstream Alerting** | [C12 Alerts](C12_notification_alerting_engine.md) | JetStream `tf.alerts.emit.p0` & `tf.alerts.emit.p1` + Sunday `18:00 IST` Weekly Digest feed | Emits `C21_SEC_44AB_THRESHOLD_80PCT` (`80%`/`95%`/`100%`), `C21_ADVANCE_TAX_DUE_7D`, `C21_CONTRACT_NOTE_DIFF`, and `C21_PAPER_CONTAMINATION_ATTEMPT` (`P0`). |
| **Downstream Cockpit** | [UI Tax Desk](UI_operator_command_center.md) | REST `/api/v1/tax/fy/{fy_label}/*` + Valkey `tf:tax:fy_summary:*` + JetStream `tf.tax.fy_recomputed` | Zero tax arithmetic executes in TypeScript; FY Lock/Amend requires TOTP + zero unresolved `MISSING_OPENING_LOT` / `> ₹1` diffs; streams signed 8-file `app-io` CA ZIP pack verified in `app-audit`. |
| **Verification Gate** | [C20 Chaos Harness](C20_chaos_verification_harness.md) | Drill 12 (`PAN ABCDE1234F`, `INE009A01021`, Zerodha buy + C10 `2:1` split + Dhan sell post-23 Jul 2024 + `500` paper + `25` STP virtual fills) | Proves `SQLSTATE 23514` on both `mode = 'PAPER'` and `is_virtual_netting = TRUE`, exact `₹24,000.00` STCG @ `20%`, STT exclusion, and `0 Paise` golden CA fixture parity. |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

#### Exact Rust File Tree & Helper Module Alignment (`crates/tf-tax`, `services/event-worker`, `services/api-gateway`, `bins/tf-cli`)
```text
crates/tf-tax/                              # Safe Domain Crate #17 (#![forbid(unsafe_code)], ARCH-09 zero floats)
├── Cargo.toml                              # Inherits [lints] workspace = true
└── src/
    ├── lib.rs                              # Re-exports canonical modules: types, math, fifo, grandfather_112a, icai_turnover, sec44ab, loss_setoff, advance_tax, recon, ca_pack
    ├── types.rs                            # LiveFillOnly newtype (mode=LIVE, !is_virtual_netting, broker_id 1..=3), ChargeBreakdownPaise, FyLabel
    ├── math.rs                             # round_half_even_i128, consume_fifo_tranche (0-paise law), split_demerger_cost (see SUB-C21)
    ├── fifo.rs                             # Cross-broker (pan_entity_id, isin) FIFO queue + Split/Bonus/Demerger/Merger/Rename transforms
    ├── grandfather_112a.rs                 # Sec 112A max(actual_cost, min(fmv_2018_01_31, sale_price)) over C10::grandfathered_fmv_20180131
    ├── business.rs                         # Speculative (EQ Intraday) & Non-Speculative (F&O/MCX) BP PnL + ITM physical delivery booking
    ├── icai_turnover.rs                    # 2022 revised ICAI sum(|pnl|) + legacy options-sale-premium toggle
    ├── sec44ab.rs                          # Sec 44AB (Rs 10 Cr >=95% digital / Rs 2-3 Cr 44AD / <6% profit) milestone detector (80%/95%/100%)
    ├── setoff.rs                           # Canonical loss_setoff waterfall (STCL 8y, LTCL 8y, Spec 4y, NonSpec 8y, Sec 139(1) guard)
    ├── advance_tax.rs                      # C10 date-versioned rates, 15% CG surcharge cap, 4% cess, quarterly 234B/234C + CG proviso
    ├── reconcile.rs                        # Canonical recon module: 3-broker CSV parsers (Dhan/Zerodha/Fyers), SHA-256 dedup, > Rs 1 diff & MISSING_OPENING_LOT guard
    └── export.rs                           # Canonical ca_pack module: app-io 8-file RFC 4180 CSV + JSON SHA-256 manifest + ZIP sealer
services/event-worker/src/tax_jobs.rs       # tf-event-worker C11 Lane 2 C21TaxReconcile nightly job + Advance Tax / 44AB C12 alerts
services/api-gateway/src/routes/tax.rs      # tf-api-gateway Axum 0.8 + utoipa 6.0 /api/v1/tax/fy/{fy_label}/* handlers
bins/tf-cli/src/cmd_tax.rs                  # tf-cli tax export --fy <FY> --pan <id> --verify-lock local manifest verifier
crates/app-migrations/src/m0019_tf_c21_indian_itr_tax.rs  # Reversible SeaORM 2.0 migration for 8 tax_* tables + SQLSTATE 23514 CHECK guards
```

#### Exact Pinned Crates (`rust-app-scaffold v1.2.3` + `deny.toml` Compliant)
| Dependency | Version | Purpose in C21 |
|---|---|---|
| `csv` + `rust_xlsxwriter` + `serde_json` | `1.3` / `0.107.0` / `1.0` | RFC 4180 CSV import/export (paired with `app-io`), CA workbook output, File `08` manifest JSON, formula-injection cell sanitization (`=`, `+`, `-`, `@`) |
| `sha2` + `zip` (`deflate`) | `0.11` / `9.10.1` | Deterministic fill `dedup_sha256`, per-file SHA-256 manifest digests, and signed `truefill_tax_{pan_masked}_{fy}_v{ver}.zip` archive |
| `tf-core::time` (`chrono 0.4` + `chrono-tz 0.10`) | pinned | Strict `Asia/Kolkata` (`+19_800 s`) FY assignment (`Apr 1 00:00:00 IST – Mar 31 23:59:59 IST`), isolated for zero-churn `jiff 1.1.1` migration (`RUSTSEC-2026-0543`) |
| `sea-orm` + `sea-orm-migration` | `2.0` | Reversible `m0019_tf_c21_indian_itr_tax.rs` persistence + `tf_tax_role` SQL RBAC provisioned in `m0020` |
| `axum` + `utoipa` + `utoipa-axum` | `0.8` / `6.0` / `0.3` | OpenAPI 3.1 Tax Desk DTOs (`_paise: i64`, `_1e4: i64`, zero floats) verified via `make contracts` |
| `app-io` + `app-audit` + `app-auth` | `1.2.3` | Streaming CSV/ZIP writer, immutable FY lock & amendment audit chain, RFC 6238 TOTP lock verification |

#### Scaffold v1.2.3 Reuse Anchors, External Updaters & API Contract Cross-Reference
- **Migrations, Permanent Hot Retention & SQL Role Isolation ([Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md)):** Registered at `FACTORY_ANCHOR:migration_mods` / `FACTORY_ANCHOR:migration_list` in `crates/app-migrations/src/lib.rs` (`m0019_tf_c21_indian_itr_tax.rs` + `m0020_tf_c20_chaos_ui_and_sql_roles.rs`). `tf-event-worker` tax jobs connect strictly as **`tf_tax_role`** (`SELECT/INSERT/UPDATE` on 8 `tax_*` tables; `REVOKE DELETE` on `tax_fy_snapshots`; `REVOKE ALL` on `oms_orders`, `promotion_certificates`, `kill_switch_state`, `autofactory_*`). **Permanent Online Guarantee (Exempt from Cold Offload):** **ALL `C21` Indian ITR tax tables (`tax_trade_fills`, `tax_fifo_lots`, `tax_matched_disposals`, `tax_fy_snapshots`, etc.) remain PERMANENTLY online in PostgreSQL 17 (`< 50 MB/year`, inside `< 120 MB/yr` total permanent PG budget)** and are **never** evicted or detached by the single-host **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` ceiling on `256 GB` SSD)** cold `>180d` `ZSTD(19)` compaction or `>90d` `ATM ± 6` outer-wing aging policies *(prior `~14 GB/yr` / `~20 GB/yr` estimates superseded)* (verified by [C20 Drill 14](C20_chaos_verification_harness.md)).
- **Async Pipeline & External Data Updaters ([Async Eventing & Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md)):** Consumes `TF_OMS_LEDGER` / `TF_TAX_LIVE_FILLS` (`tf.ledger.tax.live_fills`, `DiscardNew`, `400 d` retention), runs nightly inside `DAG_EOD_SUMMARY_AUDIT_AND_TAX` (`NSE_CLOSE+15m` = `15:45 IST`, `CheckpointCursor::C21TaxReconcile`), triggers `JOB_QUARTERLY_ADVANCE_TAX_REMINDER`, and relies on External Sources **7** (NSE/BSE Corporate Actions), **13** (Read-Only Statutory Fee & Union Budget Circular Watch — never auto-mutates `bitemporal_tax_rules`), and **14** (Immutable Jan 31, 2018 FMV seed verified monthly on the 1st at `03:00 IST` and pre-lock).
- **API & CLI Contract Alignment ([API Design & Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md)):** All `/api/v1/tax/fy/{fy_label}/*` endpoints enforce `SESSION` / `CSRF` + `X-Idempotency-Key` (`24 h` `truefill-redis-safety`), with `POST /api/v1/tax/fy/{fy_label}/lock` gated by `RL_MUTATE_TOTP` + `X-TOTP-Code` returning RFC 7807 `409 ERR_TAX_UNRESOLVED_DIFFS` whenever any `MISSING_OPENING_LOT` or `> ₹1.00` diff remains open. **Scaffold v1.2.3 Seam `S4` Route Body-Limit Override:** `POST /api/v1/tax/fy/{fy_label}/import-csv` explicitly overrides the global `2 MiB` `DefaultBodyLimit` with `DefaultBodyLimit::max(50 * 1024 * 1024)` (`50 MiB`), returning RFC 7807 `413 Payload Too Large` (`code: "ERR_PAYLOAD_TOO_LARGE"`) pre-parse above `50 MiB`. Operator CLI `tf-cli tax export --fy <FY> --pan <id> --verify-lock` downloads and verifies the 8-file manifest locally.
- **Worked Math, 8-File Schema & Phase Beads:** Exact `i128` rounding proofs, all 5 end-to-end statutory walkthroughs, and column-by-column schemas for Files `01`–`08` live in [SUB-C21](subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md). Tracked by [P4 — C21 Indian Tax & UI-4 Cockpit (`tf-p4-f6..f7`)](../implementation_plan/phase4/P4_f6_f7_c21_indian_itr_tax.md) and the [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md).

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 End-to-End Multi-Broker Consolidation, Classification & Export Pipeline
```mermaid
flowchart TB
  LIVE["C08 tf.ledger.tax.live_fills\n(LIVE ONLY, is_virtual_netting=FALSE)"] --> NORM["Multi-Broker Consolidator\n(SHA-256 Dedup + IST FY Tag)"]
  CSV["Imported Legacy CSV /\nContract Notes + Opening Lots"] --> NORM
  C10["C10 Bi-Temporal Tables\n(bitemporal_tax_rules | corporate_actions |\ngrandfathered_fmv_20180131)"] --> NORM

  NORM --> CLS{"Segment & Holding Classifier"}
  CLS -->|"EQ Delivery"| FIFO["Cross-Broker FIFO (PAN, ISIN)\n(Split/Bonus/Demerger +\nSec 112A Grandfathering)"]
  CLS -->|"EQ Intraday"| SPEC["Speculative Business BP\n(ICAI sum(|pnl|) + Sec 36(1)(xv))"]
  CLS -->|"F&O / MCX"| NSPEC["Non-Speculative Business BP\n(ICAI Turnover + Phys. Settlement)"]

  FIFO --> SETOFF["Indian Loss Set-Off & Carry-Forward\n(STCL 8y | LTCL 8y | Spec 4y | NonSpec 8y)"]
  SPEC --> SETOFF
  NSPEC --> SETOFF
  EXP["Sec 36(1)(xv) STT/CTT +\nBusiness Overheads"] --> SETOFF

  SETOFF --> MON["Sec 44AB Audit Monitor &\nQuarterly Advance Tax (234B/234C)"]
  SETOFF --> REC["Contract-Note Diff Engine\n(Flag Diff > Rs. 1.00)"]
  MON --> PACK["TOTP-Gated Immutable FY Lock &\napp-io 8-File CA Export Pack"]
  REC --> PACK

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef calc fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef warn fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class LIVE,CSV,C10,EXP in
  class CLS gate
  class NORM,FIFO,SPEC,NSPEC,SETOFF calc
  class MON,REC warn
  class PACK ok
```

### 7.2 Cross-Broker FIFO, Corporate-Action & Sec 112A Grandfathering Pipeline
```mermaid
flowchart LR
  EV["Chronological Event Stream\nper (pan_entity_id, isin)"] --> KIND{"Event Kind"}
  KIND -->|"Buy Fill\n(Any Broker)"| PUSH["Append Lot to FIFO Queue\n(buy_date_ist, qty, unit_cost_1e4)"]
  KIND -->|"Corp Action\n(From C10 Ex-Date)"| CA["Transform Open Lots\n(Split | Bonus=0 Cost | Demerger Ratio)"]
  KIND -->|"Sell Fill\n(Any Broker)"| POP["Dequeue Oldest Lots (FIFO)\nUntil sell_qty == 0"]
  POP --> UNDER{"Queue Underflow?"}
  UNDER -->|"Yes"| ERR["Flag MISSING_OPENING_LOT\n(Block FY Lock)"]
  UNDER -->|"No"| HOLD{"holding_days > 365?"}
  HOLD -->|"No (<=365d)"| STCG["Book STCG (Sec 111A)\nRate from C10 as_of(sell_date)\n(15% pre / 20% post 23-Jul-24)"]
  HOLD -->|"Yes (>365d)"| GF{"buy_date < 2018-02-01?"}
  GF -->|"Yes"| GFC["Apply Sec 112A Grandfathering\nmax(cost, min(FMV_31Jan18, sale))"]
  GF -->|"No"| LTCG["Book LTCG (Sec 112A)\nRate from C10 as_of(sell_date)\n(10% pre / 12.5% post 23-Jul-24)"]
  GFC --> LTCG

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef calc fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class EV,PUSH in
  class KIND,UNDER,HOLD,GF gate
  class CA,POP,GFC calc
  class STCG,LTCG ok
  class ERR err
```

### 7.3 Financial Year (FY) Tax Lifecycle State Machine
```mermaid
stateDiagram-v2
  [*] --> OpenFY : 01 Apr IST (Import carried-forward losses & open FIFO lots)
  OpenFY --> QuarterlyEstimate : 15 Jun / 15 Sep / 15 Dec / 15 Mar Advance Tax dates
  QuarterlyEstimate --> OpenFY : Record challan payment & continue live accrual
  OpenFY --> HarvestingWindow : 01 Mar - 31 Mar (TLH & Sec 112A exemption radar active)
  HarvestingWindow --> Reconciling : 01 Apr next FY (Upload broker contract-note CSVs)
  Reconciling --> Reconciling : Resolve > Rs.1 diffs & MISSING_OPENING_LOT errors
  Reconciling --> LockedExported : TOTP verified, 0 blocking errors, app-io pack signed
  LockedExported --> AmendedVersion : Revised ITR required (creates version_num + 1, old kept)
  AmendedVersion --> LockedExported : Re-lock amended FY snapshot with audit trail
  LockedExported --> [*]

  classDef open fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef rev fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class OpenFY,QuarterlyEstimate open
  class HarvestingWindow,Reconciling warn
  class AmendedVersion rev
  class LockedExported ok
```

### 7.4 State Transition Guard Table
| From State | Event / Trigger | Exact Guard Condition | Target State | Emitted Side Effects & Audit |
|---|---|---|---|---|
| `OpenFY` | Live fill arrives | `mode == 'LIVE'` AND `broker_id != 255` AND `dedup_sha256` unique | `OpenFY` | Insert `tax_trade_fills`; recompute incremental FIFO/BP; invalidate Valkey summary |
| `OpenFY` | Advance Tax date `-7d` | `estimated_net_tax_paise >= 1_000_000` (`₹10,000`) | `QuarterlyEstimate` | Emit C12 `P1` `C21_ADVANCE_TAX_DUE_7D` with exact installment amount |
| `OpenFY` | `01 Mar 00:00 IST` | FY end within 31 days | `HarvestingWindow` | Enable Tax Desk TLH Radar & Sec 112A unused exemption panel |
| `HarvestingWindow` | `01 Apr 00:00 IST` | FY closing timestamp passed | `Reconciling` | Freeze automated live fill accrual for closed FY; open CSV recon workflow |
| `Reconciling` | Operator clicks Lock FY | Valid RFC 6238 **6-Digit Phone Code (Authenticator App)** (offline 30s rolling TOTP, never SMS OTP) AND `0` unresolved `MISSING_OPENING_LOT` AND `0` unresolved `> ₹1` diffs | `LockedExported` | Write `tax_fy_snapshots (version_num=1)`; generate 8-file pack + SHA-256 in `app-audit` |
| `LockedExported` | Operator initiates Revision | Valid TOTP + mandatory `amendment_reason` text (`>= 10` chars) | `AmendedVersion` | Mark prior snapshot `SUPERSEDED_BY_AMENDMENT` (never deleted); increment `version_num` |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Exhaustive Edge-Case & Failure-Mode Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C21-01` | **Paper, Shadow, Backtest, or C02 STP virtual-netting fill attempts entry into tax ledger** | Rust `LiveFillOnly` type check + SQL `CHECK (mode = 'LIVE')`, `CHECK (is_virtual_netting = FALSE)`, and `CHECK (broker_id IN (1, 2, 3))` (`SQLSTATE 23514`) | Transaction rejects immediately with zero rows inserted; logs critical bug alert (`C21_PAPER_CONTAMINATION_ATTEMPT`, `P0`) to C12. | Physically impossible to contaminate statutory FIFO, turnover, or contract-note ledgers. |
| `EC-C21-02` | **Buy `INFY` on Zerodha, sell same `INFY` on Dhan (cross-broker FIFO)** | FIFO queue keyed exclusively by `(pan_entity_id, isin)` | Matches oldest Zerodha lot cleanly against Dhan sale regardless of broker, computing exact holding period and STCG/LTCG. | Automatic; eliminates broken per-broker tax reporting. |
| `EC-C21-03` | **Union Budget changes STCG/LTCG rates mid-FY (`23 Jul 2024`)** | Every disposal queries C10 `tax_rules_as_of(sell_date_ist)` | Splits FY Schedule CG cleanly into pre-`2024-07-23` (`15%`/`10%`) and on/post-`2024-07-23` (`20%`/`12.5%`) buckets while capping aggregate annual Sec 112A exemption at `₹1,25,000`. | Automatic via bi-temporal C10 rate tables. |
| `EC-C21-04` | **Stock split (`1:5`) or bonus (`1:1`) occurs between buy and sell** | C10 `corporate_actions` ex-date falls between `buy_date_ist` and `sell_date_ist` | Split scales `qty * 5` and `unit_cost / 5` keeping original `buy_date`; Bonus creates a separate `₹0`-cost lot dated on `allotment_date`. | Automatic; exact holding period and cost basis preserved. |
| `EC-C21-05` | **Corporate demerger (e.g., ITC / Jio Financial style cost split)** | C10 `Demerger` record carries statutory `demerged_cost_bps` | Splits original lot cost basis proportionally into old & new ISIN lots while preserving the **original `buy_date`** on both lots per Sec 47(vid). | Automatic once C10 circular cost ratio is published; flags `PENDING_COST_RATIO` if company hasn't announced ratio yet. |
| `EC-C21-06` | **Pre-`2018-02-01` equity sold for LTCG (Sec 112A grandfathering)** | `buy_date_ist < 2018-02-01` AND `gain_class == 'LTCG_112A'` | Applies exact formula `max(actual_cost, min(fmv_2018_01_31, sale_price))` reading `C10::grandfathered_fmv_20180131`; if `fmv_2018_01_31` is missing, blocks FY lock with `MISSING_JAN31_2018_FMV`. | Operator supplies NSE/BSE Jan 31, 2018 high price into `C10::grandfathered_fmv_20180131`. |
| `EC-C21-07` | **STT mistakenly included in Equity Delivery transfer expenses** | `ChargeBreakdownPaise::deductible_for_capital_gains()` structurally excludes `stt_ctt` | Disallows buy/sell STT in Schedule CG while automatically claiming STT/CTT in Schedule BP under **Sec 36(1)(xv)**. | Automatic; prevents Income Tax notice. |
| `EC-C21-08` | **ITM stock option settles via physical delivery on expiry** | Broker settlement tag / C03 expiry settlement event | Books derivative leg settlement P&L inside `NON_SPECULATIVE_FNO_MCX` at exchange settlement price and creates a linked `EQ_DELIVERY` buy/sell fill with physical delivery STT (`0.1%`) and stamp duty. | Automatic; verified against expiry contract note CSV. |
| `EC-C21-09` | **Same stock bought & sold intraday AND already held in manual external demat** | Same-day matching buy & sell quantities within automated `MIS` (`EQ_INTRADAY`) vs read-only imported external `CNC` delivery | Separates automated intraday `MIS` square-off quantity into `SPECULATIVE_INTRADAY` (Sec 43(5)) while leaving any read-only imported external `EQ_DELIVERY` FIFO lots untouched (automated engine generates zero `CNC`/`NRML` positions). | Verified against broker contract note settlement type (`INTRA` vs `DELIVERY`). |
| `EC-C21-10` | **Re-uploading an overlapping broker CSV tradebook** | `UNIQUE (dedup_sha256)` constraint hit on existing fills | Skips duplicate hashes idempotently, ingests only new rows, and returns exact `{ inserted, skipped_duplicates }` summary. | Automatic; safe for repeated weekly/monthly imports. |
| `EC-C21-11` | **Selling shares whose legacy buy lot was never imported (`FIFO underflow`)** | `sell_qty > sum(open_lots.remaining_qty)` | Aborts disposal cost guess (never assumes `₹0` cost!), inserts `MISSING_OPENING_LOT` into `tax_recon_diffs`, and **blocks FY lock**. | Operator uploads historical opening lot (buy date, qty, cost, Jan 31 2018 FMV if pre-2018). |
| `EC-C21-12` | **Broker contract note differs from C03 estimate by `₹14.50` (e.g., DP or GST rounding)** | `abs(truefill_net - broker_net) > 100` paise (`₹1.00`) | Flags `AMOUNT_DIFF_GT_1INR` in `tax_recon_diffs`, highlights exact charge column diff in UI Tax Desk, and lets operator accept authoritative contract-note charges with audit note. | Operator reconciles before locking FY. |
| `EC-C21-13` | **Trade executed at `23:45 IST` on `31 March` (MCX evening session)** | Timestamp converted to `Asia/Kolkata` (`2027-03-31 23:45:00+05:30`) | Assigns fill strictly to `FY2026-27` (`<= Mar 31 23:59:59 IST`), never misclassifying to `FY2027-28` due to UTC (`18:15 UTC`). | Automatic via IST FY derivation (`PRE-C21-05`). |
| `EC-C21-14` | **Non-Speculative F&O loss (`-₹4L`) alongside Speculative profit (`+₹1L`) and LTCG (`+₹2L`)** | Loss set-off engine runs priority rules | Sets off Non-Speculative loss against Speculative profit first (`-₹1L`), leaves LTCG untouched (inter-head business loss vs CG allowed where permitted only per CA election — default preserves CG special-rate efficiency), carries forward remaining `-₹3L` Non-Speculative loss for `8` AYs. | Clear set-off waterfall printed in File `01` for CA review. |
| `EC-C21-15` | **Large STCG realized on `20 March` triggers fake Sec 234C Q1–Q3 shortfall** | Realization date `> 15 Mar` checked by Advance Tax engine | Applies Sec 234C(1) capital-gains proviso: zero Q1–Q3 interest if full tax on that capital gain is paid by `31 Mar`. | Automatic; avoids over-estimating interest penalty. |
| `EC-C21-16` | **Operator discovers missed business receipt *after* locking FY** | `tax_fy_snapshots` row is immutable (`LOCKED`) | Blocks in-place edit; operator triggers TOTP-gated `Amend FY` creating `version_num = 2`, superseding `v1` while retaining `v1`'s exact manifest and audit trail forever. | Full forensic history for original vs revised ITR under Sec 139(5). |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds
Exact mapping to [Concurrency, Race Conditions & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) and [Performance & Data Integrity Engineering](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md):

| Canonical ID | Exact Race / Continuity Scenario | C21 Mechanism & Quantitative Bound | Verification Proof |
|---|---|---|---|
| **`RACE-03`** | C02 SEBI STP virtual internal netting (`is_virtual_netting = true`) between two internal strategies on the same broker account | Virtual counterparty transfers are blocked at **both** Rust `LiveFillOnly` and PostgreSQL `chk_tax_fills_no_virtual_netting` (`SQLSTATE 23514`), ensuring zero fictitious trades inflate FIFO disposals or ICAI turnover. | [C20 Drill 12](C20_chaos_verification_harness.md) |
| **`RACE-09`** | Zombie C11 Lane 2 worker wakes after `90 s` lease expiry while nightly `C21TaxReconcile` runs | Monotonic fenced `lease_token` SQL update (`WHERE lease_token = $4`) returns `0` rows to the stale worker and aborts before committing duplicate FIFO matches or duplicate `tax_recon_diffs`. | C11 fenced-lease integration test |
| **`RACE-15`** | Midnight / IST boundary & US-DST MCX evening close (`23:30`/`23:55 IST`) straddling `31 Mar 23:59:59 IST` | Every trade timestamp is stored in UTC nanoseconds (`i64`) and mapped to `fy_label` strictly through `tf-core::time` `Asia/Kolkata` (`+19_800 s`), ensuring a `23:55 IST` `31 Mar` MCX fill lands in the closing FY and `00:02 IST` `01 Apr` lands in the new FY. | IST boundary drill + C10 `2020–2030` suite |
| **`RACE-18`** | Cross-broker same-day equity sell on `Dhan(1)` before legacy buy holdings from `Zerodha(2)` are imported | Cross-broker `(pan_entity_id, isin)` FIFO checks `sell_qty <= sum(open_lots.remaining_qty)` before matching; underflow aborts any `₹0` cost guess, inserts `MISSING_OPENING_LOT` into `tax_recon_diffs`, and blocks `POST /api/v1/tax/fy/{fy}/lock` with HTTP `409 ERR_TAX_UNRESOLVED_DIFFS`. | C21 FY-lock integration test |
| **Continuity Proof (FY Rollover `31 Mar -> 01 Apr` & 8-Year Retention)** | Carry-forward of open `(PAN, ISIN)` FIFO lots, brought-forward losses (`STCL`/`LTCL`/`NonSpec 8y`, `Spec 4y`), and locked `tax_fy_snapshots` across Financial Years | Open lots (`remaining_qty > 0`) and `corp_action_lineage` roll across FY boundaries with **`0 Paise`** drift (`sum(opening + bought_adj) == sum(sold_matched + remaining_open)` — Conservation Law 7); locked CA packs persist for `8` statutory years (Sec 149) inside encrypted `rclone crypt` backups verified by Sunday `03:00 IST` `make restore-drill`. | Conservation Law 7 SQL audit + `make restore-drill` |
| **Performance & Exact Rounding Bounds** | Large FY recomputation, CSV upload, and integer rounding accuracy | `100,000`-fill full FY rebuild **`< 2,000 ms`** (`< 3,000 ms` Linux CI); `50 MiB` CSV import + SHA-256 dedup **`< 5,000 ms`** (`< 256 MiB` RSS); signed 8-file CA ZIP export **`< 2,000 ms`**; Valkey summary cache hit (`tf:tax:fy_summary:*`) **`< 10 ms`**; **`0 Paise`** FIFO rational remainder drift (`round_half_even_i128` in [SUB-C21](subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)) and **`<= ±₹1.00`** (`±100` paise) annual contract-note reconciliation tolerance. | Criterion bench + [SUB-C21](subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) golden suite |

---

## 9. ADRs & RFCs

### 9.1 Architecture Decision Records

#### `ADR-C21-01` — Cross-Broker FIFO Keyed by `(pan_entity_id, isin)` With Hard SQL `CHECK (mode = 'LIVE')` & `CHECK (is_virtual_netting = FALSE)`
- **Status:** Accepted (Pending User Review)
- **Context:** Per-broker tax reports violate Indian FIFO rules whenever the same ISIN is traded across multiple brokers. Meanwhile, TrueFill runs Paper, Shadow, Live, and internal C02 SEBI STP virtual-netting transfers inside the same platform — any accidental leakage of Paper fills or non-exchange STP virtual fills into tax tables would corrupt real tax filings and contract-note reconciliation.
- **Decision:** Enforce a dual barrier (Rust `LiveFillOnly` newtype + PostgreSQL `CHECK (mode = 'LIVE')`, `CHECK (is_virtual_netting = FALSE)`, and `CHECK (broker_id IN (1,2,3))`) and compute Equity Delivery FIFO strictly across all 3 segment-locked brokers per `(pan_entity_id, isin)`.
- **Alternatives Considered:** Summing individual broker tax CSV summaries (rejected: legally inaccurate for cross-broker FIFO and corporate actions); soft boolean `is_paper` or `is_virtual_netting` filter in queries (rejected: easy to forget in an aggregate query).
- **Consequences:** Legally sound multi-broker FIFO with zero possibility of paper, shadow, or STP virtual-netting tax contamination.

#### `ADR-C21-02` — Date-Versioned Tax Rules in C10 + Immutable Versioned FY Locking
- **Status:** Accepted (Pending User Review)
- **Context:** Indian tax rates, exemptions, and audit thresholds change via annual Finance Acts and mid-year Union Budgets (e.g., 23 Jul 2024). Retroactively changing formulas or editing filed FY rows breaks audit traceability during Income Tax scrutiny years later.
- **Decision:** Source every tax rate, exemption limit, surcharge cap, and audit threshold from [C10](C10_bitemporal_market_rules_ledger.md) `as_of(transfer_date)`, and lock reconciled Financial Years into immutable versioned `tax_fy_snapshots` rows with SHA-256 manifests signed in `app-audit`.
- **Alternatives Considered:** Hardcoded constants per software release (rejected: breaks recomputation of historical FYs and mid-FY Budget transitions).
- **Consequences:** Deterministic historical reproducibility matching every filed original and revised ITR.

#### `ADR-C21-03` — Exact Integer `Price(i64)` / `Paise(i64)` Accounting With Rational Corporate-Action Rounding
- **Status:** Accepted (Pending User Review)
- **Context:** IEEE-754 `f64` floats introduce penny drift (`0.1 + 0.2 != 0.3`) across 100,000 fills and split/demerger ratios, causing spurious `> ₹1` reconciliation diffs against broker contract notes.
- **Decision:** Perform all C21 ledger math using exact `i128` intermediate integer arithmetic outputting `Price(i64)` (`1e-4`) and `Paise(i64)` (`1e-2`) with bankers' half-to-even rounding at the final paise boundary.
- **Alternatives Considered:** `f64` with rounding at display time (rejected: fails deterministic reconciliation audits).
- **Consequences:** Exact bit-for-bit reproducible rupee accounting across macOS ARM64 and Linux x86_64.

### 9.2 Requests for Comments

#### `RFC-C21-01` — Multi-Entity / Family PAN Partitioning Inside One TrueFill Installation (Promoted Into v1)
- **Status:** Promoted into **v1 Scope**.
- **Design:** Exposes an entity selector in the UI Tax Desk backed by `tax_entities.pan_entity_id` so each Individual, HUF, or family PAN maintains strict independent FIFO queues, Sec 112A exemptions (`₹1,25,000` per PAN), Sec 44AB thresholds, and CA export packs without installing a second TrueFill stack.

#### `RFC-C21-02` — Automated Dividend & AIS/TIS JSON Reconciliation Helper (Promoted Into v1)
- **Status:** Promoted into **v1 Scope**.
- **Design:** Local pure-Rust parser inside `crates/tf-tax` ingests the user-downloaded AIS/TIS JSON file, matches corporate dividend credits (`Sec 194`) against open C21 FIFO holdings on record dates, flags discrepancies, and adds reconciled dividend income + TDS credits directly into the Advance Tax estimator.

---

## 10. Verification & Acceptance Criteria

### 10.1 Unit & Property Tests
- [ ] Golden CA fixture tests verify exact rupee/paise outputs for: (a) cross-broker FIFO across 3 brokers, (b) `1:5` Split, `1:1` Bonus, and `65%/35%` Demerger cost/date transforms, (c) pre-`2018-02-01` Sec 112A grandfathering across all 3 ordering cases (`FMV < cost`, `cost < FMV < sale`, `sale < FMV`), and (d) mid-FY `23 Jul 2024` STCG (`15% -> 20%`) and LTCG (`10% -> 12.5%`) split with `₹1,25,000` exemption cap (`0` paise error).
- [ ] Sec 36(1)(xv) unit test confirms STT is `0` inside `Schedule CG` deductions and `100%` claimed inside `Schedule BP` deductions.
- [ ] ICAI turnover & Sec 44AB tests verify both 2022 revised (`sum(|pnl|)`) and legacy options-premium toggle, plus exact `₹10 Cr` (`>= 95%` digital) and `₹2/3 Cr` alert triggers.
- [ ] Loss Set-Off & Advance Tax tests verify `STCL`/`LTCL`/`Speculative 4y`/`Non-Speculative 8y` rules, quarterly `15%/45%/75%/100%` installments, Sec 234C safe harbors (`12%`/`36%`), capital-gains proviso, and Sec 234B `< 90%` interest.

### 10.2 Integration & Contract Tests
- [ ] Hard `LIVE`-only and non-virtual constraint test attempts inserting `mode = 'PAPER'`, `mode = 'SHADOW'`, `is_virtual_netting = TRUE`, and `broker_id = 255` into `tax_trade_fills` and asserts `100%` PostgreSQL `SQLSTATE 23514` rejection (matching [C20 Drill 12](C20_chaos_verification_harness.md) verbatim).
- [ ] C20 Drill 12 cross-broker split fixture (`PAN ABCDE1234F`, `INE009A01021`, `LIVE` Buy `100` @ `₹1,400.00` on `Zerodha(2)` on 2024-05-10, `C10::corporate_actions` `2:1` split on 2024-06-15, `LIVE` Sell `120` @ `₹900.00` on `Dhan(1)` on 2024-08-05 with `500` concurrent `PAPER`/`SHADOW` fills and `25` STP virtual transfers) verifies exact `₹84,000.00` cost, `₹1,08,000.00` sale, `₹24,000.00` gross STCG at `20%` (`C10::bitemporal_tax_rules`), `80` remaining shares @ `₹700.00`, STT excluded from Schedule CG, and `0 Paise` diff vs golden CA export.
- [ ] CSV idempotency test imports the same 5,000-row Zerodha/Dhan tradebook CSV 3 times and asserts `5,000` rows on import 1 and `0` new rows (`5,000` skipped) on imports 2 and 3.
- [ ] Reconciliation & FY Lock test verifies that an unresolved `MISSING_OPENING_LOT` or `₹2.50` diff blocks `POST /api/v1/tax/fy/{fy}/lock` with HTTP `409 Conflict`, and succeeds once resolved + valid TOTP supplied, emitting all 8 files in the `app-io` ZIP pack matching SHA-256 checksums.

### 10.3 Performance, Load & Latency Gates
- [ ] Full FY rebuild benchmark over `100,000` mixed live fills (`EQ`, `Intraday`, `F&O`, `MCX`) completes in `< 2000 ms` on Apple Silicon and `< 3000 ms` on CI Linux runners.
- [ ] `50 MiB` contract-note CSV import + deduplication completes in `< 5000 ms` with `< 256 MiB` peak RAM.

### 10.4 Chaos, Security & Fail-Safe Drills
- [ ] IST boundary drill inserts MCX fills at `2027-03-31 23:55:00 IST` (`18:25 UTC`) and `2027-04-01 00:02:00 IST` (`18:32 UTC`) and verifies exact split into `FY2026-27` vs `FY2027-28`.
- [ ] Immutability drill attempts direct update/delete of a `LOCKED` `tax_fy_snapshots` row via API and verifies rejection (`HTTP 409`), confirming amendments always increment `version_num` while keeping `v1` intact.

### 10.5 Component Definition of Done (DoD)
Aligned verbatim with the 8 mandatory gates in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md):
- [ ] **Gate 1 (Spec Parity):** All `FR-C21-01..08`, `c21.*` config bounds, 8 `m0019` PostgreSQL tables + `m0020` `tf_tax_role` RBAC grants, `tf.ledger.tax.live_fills` / `tf.tax.fy_recomputed` subjects, and all 8 CA pack file schemas ([SUB-C21](subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)) match 1:1.
- [ ] **Gate 2 (Code Hygiene):** `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, or `await_holding_lock`; zero raw PAN strings outside encrypted OpenBao storage; structured spans attach `pan_entity_id`, `fy_label`, `tax_fill_id`, and `mode = "LIVE"`.
- [ ] **Gate 3 (Static, Arch & Deny Gates):** `make check` (`cargo clippy --workspace --all-targets -- -D warnings`), `cargo test -p arch-tests` (specifically `ARCH-02`, `ARCH-07` SQL `CHECK` guard audit, `ARCH-09` zero-float accounting ban, `ARCH-12` `cargo deny check`) exit `0` on macOS ARM64 and Linux CI.
- [ ] **Gate 4 (Unit, Property & Golden CA Tests):** `make parity` (`cargo test --release -p tf-tax --test fifo_112a_golden`) passes all 5 statutory walkthroughs in [SUB-C21](subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) with **`0 Paise`** cost-conservation drift, Sec 112A 3-case parity, `23 Jul 2024` Budget split (`₹1,31,410.50`), Sec 36(1)(xv) STT split, ITM physical delivery, and Sec 234B/234C (`₹3,850.00`).
- [ ] **Gate 5 (Real-Infra Integration Tests):** `make check-migrations` passes `m0019` + `m0020` `up -> down -> up`; real PG17 tests prove `SQLSTATE 23514` on `mode = 'PAPER'`, `is_virtual_netting = TRUE`, and `broker_id = 255`, prove `tf_tax_role` cannot delete `tax_fy_snapshots`, and prove `409 ERR_TAX_UNRESOLVED_DIFFS` blocks FY lock on `MISSING_OPENING_LOT` or `> ₹1.00` diff.
- [ ] **Gate 6 (Benchmarks & Latency SLAs):** Criterion verifies `100,000`-fill FY rebuild `< 2,000 ms` (`< 3,000 ms` Linux CI), `50 MiB` CSV dedup import `< 5,000 ms` (`< 256 MiB` RSS), and signed 8-file CA pack stream `< 2,000 ms`.
- [ ] **Gate 7 (Docs & OpenAPI Contracts):** `make contracts` produces `0` diff for `/api/v1/tax/fy/{fy_label}/*` DTOs (zero floating-point INR fields), and `tf-cli tax export --verify-lock` verifies all 7 CSV SHA-256 digests against File `08` and `tax_fy_snapshots.export_manifest_sha256`.
- [ ] **Gate 8 (Solo-Ops Runbook, Metrics & Chaos Drill):** `tf_c21_*` metrics + C12 `P0`/`P1` alerts (`C21_PAPER_CONTAMINATION_ATTEMPT`, `C21_SEC_44AB_THRESHOLD_80PCT`, `C21_ADVANCE_TAX_DUE_7D`, `C21_CONTRACT_NOTE_DIFF`) wired; `make chaos` passes **C20 Drill 12** `100%` green.

### 10.6 Tax & ITR Paper UI Reference Screens (`64` Artboards / `16` Pages)
Rendered full-page scrollable references bundled in [`design/paper/screens/10-tax-and-itr/`](../design/paper/screens/10-tax-and-itr/):

![Tax & ITR — Full-Page Yearly Profit & CA Pack](../design/paper/screens/10-tax-and-itr/10-1-tax-itr-full-page-yearly-profit-ca-pack.png)
![Tax & ITR — Edge Cases & Reconciliation Alerts](../design/paper/screens/10-tax-and-itr/10-2-tax-itr-edge-cases-reconciliation-alerts.png)
![Tax & ITR — Empty, First-Time, Loading & Error States](../design/paper/screens/10-tax-and-itr/10-3-tax-itr-empty-first-time-loading-error.png)
![Tax & ITR — Popups, Drawers & Interactions](../design/paper/screens/10-tax-and-itr/10-4-tax-itr-popups-drawers-interactions.png)

---

## 11. Traversal

- **Previous:** [C20 — Chaos & Verification Harness](C20_chaos_verification_harness.md) | **Next:** [UI — Operator Command Center](UI_operator_command_center.md)
- **Deep Recursive Sub-Spec:** [SUB-C21 — Indian ITR Cross-Broker FIFO, Sec 112A, Statutory Walkthroughs & 8-File CA Pack](subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)
- **Implementation Plan:** [P4 — C21 Indian Tax & UI-4 Cockpit (`tf-p4-f6..f7`)](../implementation_plan/phase4/P4_f6_f7_c21_indian_itr_tax.md) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem & Feasibility](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Async Eventing & Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [API Design & Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md) | [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Performance & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Connected:** [C01 Brokers](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | [C10 Rules](C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C20 Chaos](C20_chaos_verification_harness.md) | [UI Cockpit](UI_operator_command_center.md)

---

## Paper UI Permutation Design Captures

### 10.5 · Tax & ITR — Speculative (EQ MIS) vs Non-Speculative (F&O & MCX MIS)

![10.5 · Tax & ITR — Speculative (EQ MIS) vs Non-Speculative (F&O & MCX MIS)](../design/paper/screens/10-tax-and-itr/10-5-tax-speculative-vs-non-speculative.png)

### 10.6 · Tax & ITR — Contract-Note, AIS/TIS Reconciliation & Family PAN

![10.6 · Tax & ITR — Contract-Note, AIS/TIS Reconciliation & Family PAN](../design/paper/screens/10-tax-and-itr/10-6-tax-ais-tis-reconciliation-family-pan.png)
