# C10 Sub-Spec — 5-Year Historical Rules Corpus (`2021–2026+`), CAS Safe Windows & 18-Source Autonomous Updater

[Home](../../README.md) | [C10 Market Rules](../components/C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](../components/C11_resumable_job_workflow_engine.md) | [C13 Lakehouse](../components/C13_medallion_data_pipeline.md) | [C03/C16 Pre-Market & Top-20 Sub-Spec](C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) | [ADRs & RFCs](../../adr/ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Sub-Spec ID** | `SUB-C10-HIST-2021-2026` |
| **Governing Decisions** | `ADR-C10-04`, `RFC-C10-03` (extends `ADR-C10-01..03`, `RFC-C10-01..02`) |
| **Parent Component** | [C10 — Bi-Temporal Market Rules Ledger](../components/C10_bitemporal_market_rules_ledger.md) |
| **Implementation Plan** | [P1 — C10 5-Year Historical Rules & Auto-Updater](../../implementation_plan/phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md) |
| **Migration** | `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs` (`3` C10 tables of `8` total in `m0024`; `18` migrations `m0007..m0024`, `120` unique tables total) |
| **Permanent Corpus Footprint** | **`< 25 MB` permanent** (`2021-01-01` through `2026+`, PostgreSQL 17 + compact Parquet snapshot + SHA-256 receipts) |
| **Primary Crate** | `crates/tf-rules` (`#![forbid(unsafe_code)]`; Postgres loader & HTTP watchers behind `db` / `updater` features) |
| **Services** | `tf-event-worker` (`07:30 IST` daily + hourly intraday circular poll), `tf-api-gateway` (diff review & TOTP approval), in-process `Arc<RulesSnapshot>` in `tf-trading-engine`, `tf-market-ingestor`, `tf-research-worker` |
| **Status** | Accepted — **100% v1 Mandatory Scope** |

---

## 1. Plain-English Objective & Scope

Backtesting Indian equities, index/stock F&O, and MCX commodities across **`2021-01-01` through `2026+`** with today's rules silently destroys research honesty. Over those 5+ years, SEBI, NSE, BSE, and MCX changed:
- **Index lot sizes** multiple times (Apr 2024, Jul 2023, Aug 2024, Nov 20, 2024 ₹15L–₹20L mandate with multi-lot coexistence, Apr–Jul 2025, Dec 28–30, 2025 `NSE/FAOP/70616`, and Oct 30, 2026 BSE notice for Jan 2027+).
- **Weekly & monthly expiry weekdays** (multi-day weekly calendar -> Nov 20, 2024 single benchmark weekly per exchange -> Sep 1, 2025 Tuesday NSE / Thursday BSE).
- **Statutory STT, CTT, and SEBI True-to-Label flat exchange fees** (Budget 2023, Oct 1, 2024 Budget 2024 + flat True-to-Label, and **Apr 1, 2026 Union Budget 2026** `0.05%` Futures / `0.15%` Options STT).
- **F&O stock eligibility & survivorship bias** (Aug 30, 2024 SEBI overhaul raising `MQSOS`, `MWPL`, `ADDV`, and PSF review cadence on the 16th of every month).
- **Auction & surveillance microstructure** (Pre-Open CAS, Special Pre-Open, Closing Auction Session `15:30:00–15:45:00 IST` for F&O stocks, Post-Close, PCA/T2T/ASM/GSM exclusions, MCX pre-open block, and strict broker-safe **contiguous intraday MIS windows**).

This sub-spec defines:
1. The complete, verified **5+ year historical rules corpus (`2021-01-01` to `2026+`, `< 25 MB` permanent)** encoded bi-temporally so `rules.as_of(event_ts, event_ts)` returns exact point-in-time truth with zero look-ahead bias and zero survivorship bias.
2. Exact **CAS & contiguous safe intraday MIS trading windows** per broker (`Zerodha`, `Dhan`, `Fyers`).
3. The **18-source Autonomous Rules Updater** (`+4` new regulatory circular watchers on top of the existing `14` updaters), running daily at `07:30 IST` plus hourly intraday polls with SHA-256 receipts, deterministic auto-apply for non-structural updates, and human-gated `C12` P1 staging before `08:45 IST` for structural tax/expiry shifts.

---

## 2. Exact Verified Historical Rules Corpus (`2021-01-01` to `2026+`, `< 25 MB` Permanent)

### 2.1 Index Derivatives Lot Size History & Multi-Lot Coexistence Rule

| Era / Circular Reference | Effective Window | `NIFTY` | `BANKNIFTY` | `FINNIFTY` | `MIDCPNIFTY` | `NIFTYNXT50` | `SENSEX` | `BANKEX` | Operational Notes |
|---|---|---|---|---|---|---|---|---|---|
| **Pre-Nov 2024 Baseline & Revisions** | `2021-01-01` to `2024-11-19` | `50 -> 25` (Apr 2024) | `25 -> 15` (Jul 2023) | `40 -> 25` (Aug 2024) | `75 -> 50` | `10` | `10` | `15` | Individual circular effective dates pinned per contract series in `bitemporal_contract_rules`. |
| **SEBI ₹15L–₹20L Contract Value Mandate** | `2024-11-20` onward | **`25 -> 75`** | **`15 -> 30`** | **`25 -> 65`** | **`50 -> 120`** | **`10 -> 25`** | **`10 -> 20`** | **`15 -> 30`** | **Multi-lot coexistence rule:** existing quarterly/half-yearly expiries kept prior lot sizes until they ran off; newly introduced contracts carried revised lot sizes. |
| **Mid-2025 Exchange Rebalancing** | `Apr–Jul 2025` | `75` | **`30 -> 35`** | `65` | **`120 -> 140`** | `25` | `20` | `30` | Applied cleanly on new contracts per exchange effective circular date. |
| **`NSE/FAOP/70616` Revision** | `Dec 28–30, 2025` | **`75 -> 65`** | **`35 -> 30`** | **`65 -> 60`** | **`140 -> 120`** | **`25`** (unchanged) | `20` | `30` | NSE index F&O downward adjustment aligned to updated notional bands. |
| **BSE Notice (`Oct 30, 2026`)** | `Jan 2027+` expiries | `65` | `30` | `60` | `120` | `25` | **`20 -> 25`** | `30` | Pre-staged in `bitemporal_contract_rules` with `known_range` starting `2026-10-30`, `valid_range` starting Jan 2027 expiry series. |

**Multi-Lot Coexistence Key Rule:** During transition windows (especially Nov 20, 2024 – Dec 2025), **never** resolve lot size by `(exchange, underlying, date)` alone when an expiry contract carries an explicit contract-series override. The lookup precedence is:
1. Contract-specific `contract_series_key = (exchange, underlying, expiry_date)` in `bitemporal_contract_rules` (`LOT_SIZE_BY_SERIES`).
2. Underlying-default `LOT_SIZE` active on `effective_ts` and known on `knowledge_ts`.
3. Cross-check against daily broker instrument master (`C01 PRE-C01-04`); mismatch blocks new entries on that expiry series and emits `C12 P1`.

### 2.2 MCX Commodity Mini & Standard Lot Sizes

| Underlying | Contract Class | Standard Lot Size | Unit | Notes |
|---|---|---|---|---|
| `GOLDM` | Gold Mini | **`100`** | grams (`g`) | Primary liquid intraday MIS bullion mini |
| `SILVERM` | Silver Mini | **`5`** | kilograms (`kg`) | Mini silver contract (`5 kg` = `5,000 g`) |
| `CRUDEOILM` | Crude Oil Mini | **`10`** | barrels (`BBL`) | Mini energy contract matching intraday risk cap |
| `NATURALGAS` | Natural Gas Std | **`1,500`** | `MMBtu` | Standard NG contract (tracked carefully for volatility spikes) |
| `NATGASMINI` | Natural Gas Mini | **`250`** | `MMBtu` | Mini NG contract for tight position sizing |

### 2.3 Weekly & Monthly Expiry Weekday Shifts (`2021–2026+`)

| Era / Circular | Effective Window | NSE Weekly Expiries | BSE Weekly Expiries | Discontinued / Consolidated | Holiday Rollback Rule |
|---|---|---|---|---|---|
| **Multi-Day Weekly Era** | `2021-01-01` to `2024-11-19` | `MIDCPNIFTY` **Mon**, `FINNIFTY` **Tue**, `BANKNIFTY` **Wed**, `NIFTY` **Thu** | `BANKEX` **Mon**, `SENSEX` **Fri -> Tue** | None (all 6 indices ran weekly expiries) | Preceding trading day if expiry weekday is an exchange holiday |
| **SEBI Single-Benchmark Weekly Mandate** | `2024-11-20` to `2025-08-31` | **`NIFTY` ONLY** (Thu) | **`SENSEX` ONLY** | **Discontinued weekly:** `BANKNIFTY`, `FINNIFTY`, `MIDCPNIFTY`, `BANKEX` (monthly only) | Preceding trading day if holiday |
| **SEBI `May 26, 2025` Expiry Harmonization** | **`2025-09-01` onward** | **ALL NSE equity derivatives: `Tuesday`** | **`SENSEX`: `Thursday`** | Exchange-level expiry day lock across all equity derivatives | Preceding trading day if holiday (recursively resolved via `RulesCalendar`) |

### 2.4 Statutory STT, CTT & SEBI True-to-Label Fee History (`2021–2026+`)

| Effective Date | Source / Act | Instrument / Fee | Previous Rate | **New Rate (`rate_1e8`)** | Tax Base & Side | Notes |
|---|---|---|---|---|---|---|
| `2021-01-01` | Pre-2023 Baseline | NSE/BSE FUT STT | `0.01%` | `0.01000%` (`10_000`) | Sell turnover | Legacy baseline (`stt_exercise_base = INTRINSIC_VALUE` from `2019-09-01`) |
| `2021-01-01` | Pre-2023 Baseline | NSE/BSE OPT STT | `0.05%` | `0.05000%` (`50_000`) | Sell premium | Legacy baseline |
| **`2023-04-01`** | **Union Budget 2023** | NSE/BSE FUT STT | `0.01%` | **`0.0125%`** (`12_500`) | Sell turnover | Finance Act 2023 (+25% increase) |
| **`2023-04-01`** | **Union Budget 2023** | NSE/BSE OPT STT | `0.05%` | **`0.0625%`** (`62_500`) | Sell premium | Finance Act 2023 (+25% increase) |
| **`2024-10-01`** | **Union Budget 2024** | NSE/BSE FUT STT | `0.0125%` | **`0.02%`** (`20_000`) | Sell turnover | Finance (No. 2) Act 2024 |
| **`2024-10-01`** | **Union Budget 2024** | NSE/BSE OPT STT | `0.0625%` | **`0.10%`** (`100_000`) | Sell premium | Finance (No. 2) Act 2024 |
| **`2024-10-01`** | **SEBI True-to-Label** | NSE CM Exchange Txn | Slab-based | **`₹2.97 / Lakh`** (`0.00297%`, `2_970`) | Both sides turnover | Flat rate; **zero slab rebates**; 18% GST applies |
| **`2024-10-01`** | **SEBI True-to-Label** | NSE FUT Exchange Txn | Slab-based | **`₹1.73 / Lakh`** (`0.00173%`, `1_730`) | Both sides turnover | Flat rate; **zero slab rebates**; 18% GST applies |
| **`2024-10-01`** | **SEBI True-to-Label** | NSE OPT Exchange Txn | Slab-based | **`₹35.03 / Lakh`** (`0.03503%`, `35_030`) | Both sides premium | Flat rate; **zero slab rebates**; 18% GST applies |
| **`2024-10-01`** | **SEBI True-to-Label** | MCX FUT Exchange Txn | Slab-based | **`₹2.10 / Lakh`** (`0.0021%`, `2_100`) | Both sides turnover | Flat rate; **zero slab rebates**; 18% GST applies |
| **`2024-10-01`** | **SEBI True-to-Label** | MCX OPT Exchange Txn | Slab-based | **`₹41.80 / Lakh`** (`0.0418%`, `41_800`) | Both sides premium | Flat rate; **zero slab rebates**; 18% GST applies |
| Ongoing | Non-Agri CTT | MCX Non-Agri FUT | `0.01%` | **`0.01%`** (`10_000`) | Sell turnover | GST exempt |
| Ongoing | Non-Agri CTT | MCX Non-Agri OPT (Sell) | `0.05%` | **`0.05%`** (`50_000`) | Sell premium | GST exempt |
| Ongoing | Non-Agri CTT | MCX Non-Agri OPT (Exercised) | `0.01%` | **`0.01%`** (`10_000`) | Buy settlement | Historical non-agri exercise CTT (`0.0001%` legacy row preserved where circular-scoped) |
| **`2026-04-01`** | **Union Budget 2026** | NSE/BSE FUT STT | `0.02%` | **`0.05%`** (`50_000`) | **Traded price (sell)** | **+150% jump vs Oct 2024!** Invalidates stale pre-2026 futures scalping edges |
| **`2026-04-01`** | **Union Budget 2026** | NSE/BSE OPT STT | `0.10%` | **`0.15%`** (`150_000`) | **Sell premium & exercise intrinsic/settlement** | **+50% jump vs Oct 2024!** Mandatory in C03/C04/C02/C21 from `2026-04-01` |

*Unchanged companion statutory charges preserved bi-temporally:* SEBI regulatory fee (`₹10/Cr` = `0.0001%` non-agri, `₹0.50/Cr` agri), Stamp Duty buy-side only (`0.015%` EQ CNC, `0.003%` EQ MIS, `0.002%` FUT, `0.003%` OPT), IPFT (`₹10/Cr` EQ/FUT, `₹50/Cr` OPT premium), and `18%` GST on `(Brokerage + Exchange Txn + SEBI + IPFT)`.

### 2.5 SEBI F&O Stock Eligibility Overhaul (`Aug 30, 2024`) & Zero Survivorship Bias

Effective **`2024-08-30`**, SEBI tightened single-stock F&O entry/exit thresholds and introduced Product Success Framework (PSF) monthly/quarterly reviews evaluated on the **16th of each month**:

| Metric | Pre-Aug 30, 2024 Threshold | **Post-Aug 30, 2024 Threshold** | Multiplier |
|---|---|---|---|
| **Median Quarter-Sigma Order Size (`MQSOS`)** | `₹25 Lakh` | **`₹75 Lakh`** | `3.0×` |
| **Market-Wide Position Limit (`MWPL`)** | `₹500 Crore` | **`₹1,500 Crore`** | `3.0×` |
| **Average Daily Delivery Value (`ADDV`)** | `₹10 Crore` | **`₹35 Crore`** | `3.5×` |
| **PSF Review Cadence** | Semi-annual / ad-hoc | **Monthly / quarterly review on the 16th of each month** | Continuous exit enforcement |

**Zero Survivorship Bias (`active_fno_membership`):** Every stock addition and removal from `2021-01-01` onward is recorded bi-temporally with `(entity_id, exchange, symbol, isin, valid_range, known_range, circular_ref, exit_reason)`. Any backtest on date $t$ may only trade stock F&O contracts where `active_fno_membership` contains `(valid_range @> t AND known_range @> t)`.

### 2.6 Margin Rule History (Key Corpus Milestones)
- **Peak Margin Phase-In (`2021`):** `25% -> 50% -> 75% -> 100%` intraday peak-margin reporting (`4` random exchange snapshots per session).
- **SEBI Expiry-Day Tail Protection (`Nov 2024+`):** **`+2%` additional Extreme Loss Margin (ELM)** on short index/stock options on expiry day; **zero calendar-spread margin benefit** on expiry day (enforced in [C03](../components/C03_indian_rms_span_charges.md) via `ADR-C03-05`).
- **Physical Delivery Ramp (`T-4..T-0`):** Progressive stock F&O expiry-week delivery margin (`10% -> 25% -> 45% -> 70% -> 100%`).

---

## 3. CAS Windows & Contiguous Safe Intraday MIS Trading Windows

Auction and surveillance sessions produce discontinuous equilibrium discovery, wide spreads, and non-continuous fills. TrueFill **never places new orders** inside auction windows and **stores zero CAS or overnight ticks as tradable market data**.

| Window Class | Exact IST Time Window | Scope & Rule |
|---|---|---|
| **Pre-Open CAS** | `09:00:00 – 09:15:00 IST` | NSE/BSE Equity call auction; blocked for all new orders & excluded from tradable L5 capture |
| **Special Pre-Open** | Exchange-notified (`IPO` / relisting / demerger discovery) | Blocked for new strategy orders until `CONTINUOUS` opens |
| **Closing Auction Session (CAS)** | `15:30:00 – 15:45:00 IST` | Applicable to F&O-eligible stocks; blocked for all new orders & excluded from tradable L5 capture |
| **Post-Close Session** | `15:40:00 – 16:00:00 IST` | Fixed closing-price session; read-only settlement bookkeeping only |
| **MCX Pre-Open** | Pre-`09:00:00 IST` | **Permanently blocked** (zero pre-open orders permitted) |
| **Permanent Surveillance Exclusions** | All day | **`PCA`, `T2T`, `ASM` (all stages), `GSM` (all stages)** permanently excluded from Top-20 intraday MIS selection |

### 3.1 Per-Broker Contiguous Safe Intraday MIS Windows (`contiguous_trading_windows`)

| Broker (`BrokerId`) | Segment | **New MIS Entries Allowed (IST)** | **TrueFill Auto-Flat Trigger (IST)** | **Mandatory Hard Flat Deadline (IST)** | Broker Auto-SqOff (IST) | Headroom Buffer |
|---|---|---|---|---|---|---|
| **Zerodha (`2`)** | `NSE/BSE EQ` MIS | **`09:20:00 – 14:45:00`** | **`15:05:00`** | **`15:10:00`** | `15:20:00` | `10 min` hard margin |
| **Dhan (`1`)** | `NSE/BSE F&O` MIS (non-expiry) | **`09:20:00 – 14:45:00`** | **`15:05:00`** | **`15:10:00`** | `15:25:00` | `15 min` hard margin |
| **Dhan (`1`)** | `NSE/BSE F&O` MIS (**expiry day**) | **`09:20:00 – 14:45:00`** | **`15:00:00`** | **`15:05:00`** | `15:25:00` | `20 min` expiry margin |
| **Fyers (`3`)** | `MCX COM` non-agri MIS | **`09:10:00 – 22:30:00`** | **`22:55:00`** | **`23:00:00`** | `23:30`/`23:55` DST close (`25–30 min` broker sq-off) | `30–55 min` DST-safe margin |

*(Note: After `14:45:00` on NSE/BSE or `22:30:00` on MCX, only `OrderIntent::RiskReducing` and `EmergencyFlatten` are permitted. `C11` schedules hard auto-flat jobs at `15:05:00`, `15:00:00` (expiry), and `22:55:00` IST.)*

---

## 4. 18-Source Autonomous Rules Updater (`+4` New Circular Watchers)

Upgrades TrueFill's automated updater fleet from `14` to **`18` total sources** by adding **4 dedicated regulatory & exchange circular watchers**:

| Source # | Watcher Name | Endpoint / Feed Format | Poll Schedule (IST) | Diff Parser & Receipt | Auto-Apply vs Stage Policy |
|---|---|---|---|---|---|
| `#1–#14` | Existing core updaters | Bhavcopy (NSE/BSE/MCX), NCL SPAN `.spn`, MWPL ban, lot/freeze, corp actions, holidays, FII/DII, India VIX, 3-broker masters, fee/tax watch, 2018 FMV hash | Per `C11` / `C13` schedule | Existing parsers + Bronze `.zst` | Unchanged safety rules |
| **`#15` (NEW)** | **NSE Circular RSS/JSON Watcher** | Official NSE circular RSS/JSON feed (`nsearchives.nseindia.com` / `www.nseindia.com` via Envoy) | **`07:30 IST` daily + hourly intraday** | JSON/CSV/`lopdf` text extraction + SHA-256 receipt | **Auto-apply** deterministic updates (daily ban/freeze/holiday confirmations, routine contract lot rollouts); **stage** structural tax/expiry shifts |
| **`#16` (NEW)** | **BSE Notice Board Watcher** | Official BSE notices feed (`api.bseindia.com` / `www.bseindia.com` via Envoy) | **`07:30 IST` daily + hourly intraday** | JSON/HTML table/`lopdf` diff + SHA-256 receipt | Auto-apply deterministic lot/tick/corp-action notices (e.g., `Oct 30, 2026` `SENSEX 20->25` pre-staging); stage structural shifts |
| **`#17` (NEW)** | **MCX Circular Feed Watcher** | Official MCX circular index (`www.mcxindia.com` via Envoy) | **`07:30 IST` daily + hourly intraday** | HTML/CSV/`lopdf` diff + SHA-256 receipt | Auto-apply tender schedule/contract spec confirmations; stage fee/expiry/lot structural changes |
| **`#18` (NEW)** | **SEBI Derivative & Margin Circular Watcher** | Official SEBI circular feed (`www.sebi.gov.in` via Envoy) | **`07:30 IST` daily + hourly intraday** | PDF `lopdf` extraction + structured JSON diff + SHA-256 receipt | **Always staged** — NEVER auto-mutates STT/CTT/tax/expiry-day/margin policy without operator TOTP review + **`C12` P1 alert before `08:45 IST`** |

### 4.1 Pipeline Architecture & Approval Flow

```mermaid
flowchart TB
  subgraph WATCH["4 New Circular Watchers (#15-#18) | 07:30 IST + Hourly"]
    W15["#15 NSE Circular RSS/JSON"]
    W16["#16 BSE Notice Board"]
    W17["#17 MCX Circular Feed"]
    W18["#18 SEBI Derivative / Margin Feed"]
  end

  subgraph PROC["Deterministic Diff & Verification Pipeline"]
    BRZ["C13 Bronze Immutable Archive\n(Raw PDF/JSON/CSV + SHA-256 Receipt)"]
    PARSE["lopdf / CSV / JSON Diff Engine\n(Compare vs Active Arc RulesSnapshot)"]
    CLS{"Classify Change\nMateriality"}
  end

  subgraph APPLY["Bi-Temporal Apply vs Human Gate"]
    AUTO["Auto-Apply Deterministic Update\n(Supersede known_range + app-audit)"]
    STAGE["Stage Structural Shift Draft\n(Tax / STT / Expiry / Margin / Lot >20%)"]
    ALERT["C12 P1 Alert Before 08:45 IST\n(TOTP Diff Review in UI)"]
    SNAP["Recompile Arc RulesSnapshot\n(BLAKE3 Hash + NATS Broadcast)"]
  end

  W15 & W16 & W17 & W18 --> BRZ
  BRZ --> PARSE --> CLS
  CLS -->|"Deterministic & Verified"| AUTO --> SNAP
  CLS -->|"Structural Tax / Expiry / Margin"| STAGE --> ALERT
  ALERT -->|"Operator TOTP Sign-Off"| AUTO

  classDef src fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef proc fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef alt fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class W15,W16,W17,W18 src
  class BRZ,PARSE proc
  class CLS gate
  class AUTO,SNAP ok
  class STAGE,ALERT alt
```

```mermaid
sequenceDiagram
  autonumber
  participant C11 as C11 Scheduler (07:30 IST / Hourly)
  participant UPD as C10 18-Source Auto-Updater
  participant BRZ as C13 Bronze + SHA-256
  participant PG as PG17 (m0024 + btree_gist)
  participant C12 as C12 Alerts (P1)
  participant OP as Operator (UI + TOTP)

  C11->>UPD: Trigger circular_watch_run (sources #15-#18)
  UPD->>BRZ: Fetch via Envoy SSRF guard & store raw payload + SHA-256
  BRZ-->>UPD: Receipt confirmed (dedup if SHA-256 already processed)
  UPD->>UPD: Extract candidate diff via lopdf / CSV / JSON
  alt Deterministic non-structural update
    UPD->>PG: Atomic supersede + historical_rule_change_events + app-audit
    UPD->>PG: Update autonomous_rule_updater_runs (status = AUTO_APPLIED)
    UPD-->>C12: Emit P3 informational digest
  else Structural shift (STT/CTT/tax/expiry/ELM/lot >20%)
    UPD->>PG: Insert STAGED_PENDING_APPROVAL row (zero live mutation)
    UPD->>C12: Fire P1 alert before 08:45 IST with diff summary
    OP->>PG: Inspect diff & approve via RFC 6238 TOTP
    PG-->>UPD: Commit supersede + recompile Arc RulesSnapshot
  end
```

---

## 5. PostgreSQL 17 Schema Notes (`m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs`)

Migration `m0024` brings TrueFill to **`18` migrations (`m0007..m0024`)** and **`120` unique tables** (`8` total tables in `m0024`: the `3` C10 tables below plus `premarket_broker_risk_plans`, `broker_conviction_rankings`, `short_margin_audit_logs`, `rate_limit_simulation_profiles`, and `rate_limit_audit_snapshots` owned by C03/C16 — see [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) Section 2.4). The three C10 tables in `m0024` are:

```sql
CREATE TABLE historical_rule_change_events (
    event_id            UUID PRIMARY KEY,
    rule_domain         TEXT NOT NULL CHECK (rule_domain IN (
                            'LOT_SIZE','LOT_SIZE_BY_SERIES','EXPIRY_WEEKDAY','STT_CTT',
                            'EXCHANGE_TXN_FEE','SEBI_FEE','FNO_ELIGIBILITY','MARGIN_ELM','CAS_WINDOW'
                        )),
    exchange            TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX','SEBI')),
    underlying          TEXT,
    expiry_series_date  DATE,
    old_value_json      JSONB,
    new_value_json      JSONB NOT NULL,
    circular_ref        TEXT NOT NULL,
    source_sha256_hex   CHAR(64) NOT NULL,
    apply_mode          TEXT NOT NULL CHECK (apply_mode IN ('SEEDED_CORPUS','AUTO_APPLIED','STAGED_PENDING_APPROVAL','OPERATOR_APPROVED','REJECTED')),
    effective_from      TIMESTAMPTZ NOT NULL,
    announced_at        TIMESTAMPTZ NOT NULL,
    approved_by         TEXT,
    approved_at         TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_hist_rule_events_domain_eff ON historical_rule_change_events (rule_domain, effective_from DESC);
CREATE INDEX idx_hist_rule_events_staged ON historical_rule_change_events (apply_mode, effective_from) WHERE apply_mode = 'STAGED_PENDING_APPROVAL';

CREATE TABLE autonomous_rule_updater_runs (
    run_id              UUID PRIMARY KEY,
    source_number       SMALLINT NOT NULL CHECK (source_number BETWEEN 1 AND 18),
    source_code         TEXT NOT NULL,
    poll_slot_ist       TEXT NOT NULL,
    started_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    finished_at         TIMESTAMPTZ,
    http_status         SMALLINT,
    payload_sha256_hex  CHAR(64),
    bronze_path         TEXT,
    diffs_detected      INTEGER NOT NULL DEFAULT 0 CHECK (diffs_detected >= 0),
    diffs_auto_applied  INTEGER NOT NULL DEFAULT 0 CHECK (diffs_auto_applied >= 0),
    diffs_staged        INTEGER NOT NULL DEFAULT 0 CHECK (diffs_staged >= 0),
    status              TEXT NOT NULL CHECK (status IN ('OK_UNCHANGED','AUTO_APPLIED','STAGED_ALERTED','FETCH_ERROR','SCHEMA_DRIFT','SKIPPED_HOLIDAY')),
    error_message       TEXT
);
CREATE INDEX idx_updater_runs_source_time ON autonomous_rule_updater_runs (source_number, started_at DESC);

CREATE TABLE contiguous_trading_windows (
    window_id               UUID PRIMARY KEY,
    broker_id               SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    exchange                TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    segment                 TEXT NOT NULL CHECK (segment IN ('EQ','FNO','COM')),
    is_expiry_day           BOOLEAN NOT NULL DEFAULT FALSE,
    is_us_dst_edt           BOOLEAN, -- NULL for NSE/BSE; TRUE=23:30 close, FALSE=23:55 close for MCX
    entry_open_ist          TIME NOT NULL,
    entry_close_ist         TIME NOT NULL,
    auto_flat_ist           TIME NOT NULL,
    mandatory_flat_ist      TIME NOT NULL,
    broker_sqoff_ist        TIME NOT NULL,
    cas_blocked_ranges_json JSONB NOT NULL,
    excluded_surveillance   TEXT[] NOT NULL DEFAULT ARRAY['PCA','T2T','ASM','GSM'],
    valid_range             TSTZRANGE NOT NULL,
    known_range             TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    CHECK (entry_open_ist < entry_close_ist AND entry_close_ist < auto_flat_ist AND auto_flat_ist <= mandatory_flat_ist AND mandatory_flat_ist < broker_sqoff_ist),
    CHECK (NOT isempty(valid_range) AND lower_inc(valid_range) AND NOT upper_inc(valid_range)),
    CHECK (NOT isempty(known_range) AND lower_inc(known_range) AND NOT upper_inc(known_range)),
    CONSTRAINT ex_contiguous_win_no_overlap EXCLUDE USING gist (
        broker_id WITH =, exchange WITH =, segment WITH =, is_expiry_day WITH =,
        COALESCE(is_us_dst_edt, FALSE) WITH =, valid_range WITH &&, known_range WITH &&
    )
);
```

---

## 6. Core Rust Types (`crates/tf-rules/src/auto_updater.rs`)

```rust
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum CircularSourceId {
    NseCircularFeed = 15,
    BseNoticeBoard = 16,
    McxCircularFeed = 17,
    SebiDerivativeCircular = 18,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ChangeApplyPolicy {
    AutoApplyDeterministic,
    StageRequiresTotpApproval,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CircularDiffReceipt {
    pub source: CircularSourceId,
    pub circular_ref: String,
    pub payload_sha256_hex: String,
    pub bronze_path: String,
    pub apply_policy: ChangeApplyPolicy,
    pub effective_from_ns: i64,
    pub announced_at_ns: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContiguousWindowVerdict {
    AllowedNewEntry,
    RiskReducingOnly,
    AutoFlatTriggered,
    MandatoryFlatTriggered,
    BlockedCasWindow,
    BlockedSurveillance,
}
```

---

## 7. Edge Cases & Failure Modes

| Edge Case | Detection | Deterministic Handling |
|---|---|---|
| **Multi-lot coexistence during Nov 2024 – Dec 2025** | Contract expiry carries `LOT_SIZE_BY_SERIES` override | Exact `(exchange, underlying, expiry_date)` wins over underlying default; zero mixed-lot rejections |
| **Circular fetched twice on hourly poll** | Identical `payload_sha256_hex` in `autonomous_rule_updater_runs` | Short-circuit with `OK_UNCHANGED`; zero duplicate `historical_rule_change_events` |
| **Exchange PDF layout changes (unparseable `lopdf` output)** | Missing mandatory numeric field or confidence `< 0.90` | Save untouched raw PDF in Bronze, record `SCHEMA_DRIFT`, emit `C12 P1` alert before `08:45 IST`, never auto-mutate |
| **SEBI circular announces mid-month STT/expiry change** | `source == SebiDerivativeCircular` OR domain in `STT_CTT`/`EXPIRY_WEEKDAY`/`MARGIN_ELM` | Hard-forced `STAGED_PENDING_APPROVAL`; operator must inspect diff & sign with RFC 6238 TOTP |
| **Holiday shifts Tuesday NSE / Thursday BSE expiry** | `RulesCalendar` reports `FULL_HOLIDAY` on expiry date | Recursive rollback to immediately preceding trading day; auto-switches Dhan F&O `is_expiry_day = true` (`15:00/15:05` flat) |
| **Backtest queries delisted/removed F&O stock from 2022** | `active_fno_membership` returns active for `2022` and inactive post-Aug-2024 exit | Zero survivorship bias; stock trades legally in `2022` backtest and is blocked after exit date |
| **Corpus disk growth drift** | Monthly audit of `historical_rule_change_events` + exported Parquet | Hard alert if permanent 5-yr rules corpus exceeds `25 MB` |

---

## 8. Verification & Definition of Done (DoD)

- [ ] Point-in-time test suite verifies **every** lot-size transition (`NIFTY` `50->25->75->65`, `BANKNIFTY` `25->15->30->35->30`, `FINNIFTY` `40->25->65->60`, `MIDCPNIFTY` `75->50->120->140->120`, `NIFTYNXT50` `10->25`, `SENSEX` `10->20->25`, `BANKEX` `15->30`) and multi-lot coexistence window.
- [ ] MCX mini/std lot tests verify `GOLDM=100g`, `SILVERM=5 kg`, `CRUDEOILM=10 BBL`, `NATURALGAS=1,500 MMBtu`, `NATGASMINI=250 MMBtu`.
- [ ] Expiry-weekday test suite covers pre-Nov 2024 multi-day weekly, Nov 20, 2024 single benchmark weekly, and Sep 1, 2025 Tuesday NSE / Thursday BSE with holiday rollback.
- [ ] Statutory fee tests verify Budget 2023 (`0.0125%/0.0625%`), Oct 1, 2024 Budget 2024 + True-to-Label (`0.02%/0.10%`, `₹2.97/L`, `₹1.73/L`, `₹35.03/L`, `₹2.10/L`, `₹41.80/L`, MCX CTT `0.01%/0.05%/0.01%`), and **Apr 1, 2026 Budget 2026 (`0.05%` FUT / `0.15%` OPT)**.
- [ ] `active_fno_membership` test confirms `Aug 30, 2024` thresholds (`MQSOS ₹75L`, `MWPL ₹1,500Cr`, `ADDV ₹35Cr`, PSF 16th) and zero survivorship bias.
- [ ] `contiguous_trading_windows` test confirms Pre-Open CAS, Special Pre-Open, Closing Auction `15:30–15:45`, Post-Close `15:40–16:00`, MCX pre-open blocked, PCA/T2T/ASM/GSM excluded, and exact per-broker windows (`Zerodha 09:20–14:45 / 15:05 / 15:10`, `Dhan 09:20–14:45 / 15:05(15:00 exp) / 15:10(15:05 exp)`, `Fyers 09:10–22:30 / 22:55 / 23:00`).
- [ ] `18`-source updater mock test proves SHA-256 deduplication, deterministic auto-apply, mandatory `STAGED_PENDING_APPROVAL` + `C12 P1` alert before `08:45 IST` for structural shifts, and `m0024` reversible `up -> down -> up` migration.
- [ ] Exported 5-year corpus size verified `< 25 MB` permanent.

## 9. Traversal

- **Parent:** [C10 — Bi-Temporal Market Rules Ledger](../components/C10_bitemporal_market_rules_ledger.md)
- **Sibling Sub-Specs:** [C10/C11/C12/C13 Rules, Jobs, Alerts & Lakehouse](C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [C03/C16 Pre-Market Risk, MIS Short Margins & Top-20 Allocator](C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) | [C01/C13 Segregated WS Lanes & Storage v2](C01_segregated_ws_lanes_and_storage_v2_spec.md)
- **Implementation Plan:** [P1 — C10 5-Year Historical Rules & Auto-Updater](../../implementation_plan/phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md)
