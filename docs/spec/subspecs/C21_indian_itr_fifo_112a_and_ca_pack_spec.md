# C21 Sub-Spec — Indian ITR Cross-Broker FIFO, Sec 112A, Statutory Walkthroughs & 8-File CA Pack

[Home](../../README.md) | [Parent Spec: C21](../components/C21_indian_itr_tax_accounting.md) | [Architecture](../../ARCHITECTURE.md) | [Glossary](../../GLOSSARY.md)

| Metadata | Value |
|---|---|
| **Sub-Spec ID** | `SUB-C21` |
| **Parent Specification** | [C21 — Indian ITR-Compliant Tax & Multi-Broker Accounting Engine](../components/C21_indian_itr_tax_accounting.md) |
| **Implementation Plan** | [P4 — C21 Indian Tax & UI-4 Cockpit (`tf-p4-f6..f7`)](../../implementation_plan/phase4/P4_f6_f7_c21_indian_itr_tax.md) \| [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Target Crates** | `crates/tf-tax`, `crates/app-io` (RFC 4180 CSV / JSON / ZIP manifest), `crates/app-audit` |
| **Scaffold Baseline** | `rust-app-scaffold v1.2.3` (`unsafe_code = "forbid"`, exact `Price(i64)` / `Paise(i64)` / `i128` arithmetic, `app-io` export pipeline) |
| **North Star** | Solo-maintained autonomous system whose sole mission is consistent net profitability in Indian markets |
| **Verification Gates** | `0 Paise` cost-conservation drift, `0` paper/virtual-netting leaks (`SQLSTATE 23514`), C20 Drill 12 golden parity |

---

## 1. Exact Integer Accounting Primitives, Isolation & Rounding Reference

### 1.1 Fixed-Point Arithmetic Rules (`ADR-C21-03`)
`crates/tf-tax` bans IEEE-754 floating-point math (`f32`/`f64`) inside every rupee, cost-basis, tax, turnover, and interest calculation (`NFR-C21-01`). All computations execute in exact integer `i128` intermediates outputting canonical `tf-core` primitives:
- `Price(i64)`: scaled by `10_000` (`₹1.0000 = 10_000`, `₹0.05 = 500`, `₹0.01 = 100`).
- `Paise(i64)`: scaled by `100` (`₹1.00 = 100`).
- **Zero-Paise Rational Cost Conservation Law:** Whenever a lot with remaining integer cost `rem_cost_paise` and remaining quantity `rem_qty` is split across a demerger or partial sales $q_1, q_2, \dots, q_m$ ($\sum q_i = \text{rem\_qty}$), each tranche $i$ computes:
  $$\text{tranche\_cost}_i = \text{round\_half\_even}\!\left(\text{rem\_cost}_{i-1} \times q_i,\; \text{rem\_qty}_{i-1}\right), \qquad \text{rem\_cost}_i = \text{rem\_cost}_{i-1} - \text{tranche\_cost}_i$$
  On the final tranche ($q_m = \text{rem\_qty}_{m-1}$), `tranche_cost_m == rem_cost_{m-1}` identically, proving mathematically that $\sum \text{tranche\_cost}_i \equiv \text{original\_lot\_cost\_paise}$ with **`0 Paise` rounding drift**.

### 1.2 Hard Isolation Guard (`LIVE` Only, Non-Virtual Only, 100% Automated `MIS` Intraday)
Every fill entering C21 passes through the Rust `LiveFillOnly` newtype (`mode == Live`, `is_virtual_netting == false`, `broker_id in 1..=3`) AND PostgreSQL constraints `chk_tax_fills_live_only CHECK (mode = 'LIVE')`, `chk_tax_fills_no_virtual_netting CHECK (is_virtual_netting = FALSE)`, and `CHECK (broker_id IN (1, 2, 3))` (`Dhan=1`, `Zerodha=2`, `Fyers=3`; `SQLSTATE 23514`, `C20 Drill 12`).

- **Automated Engine Tax Classification (100% Intraday `MIS`):** TrueFill's automated engine generates **zero** `CNC`/`NRML`/overnight positions. All automated Cash Equity `MIS` trades classify as **Speculative Business Income** under **Sec 43(5)**; all automated F&O and MCX Non-Agri `MIS` trades classify as **Non-Speculative Business Income** under **Sec 43(5) proviso (d)/(e)**. Manual external holdings, if ever imported for ITR reconciliation, remain strictly **read-only tax import only** (`Schedule CG`, Sec 112A grandfathering below).
- **Date-Versioned Budget 2023 / 2024 / 2026 STT & MCX CTT:** Resolved strictly via `C10::bitemporal_tax_rules` `as_of(trade_date)`: incl. **Union Budget 2026 STT effective Apr 1, 2026 (`FUT 0.05%`, `OPT 0.15%` sell-side/intrinsic)** and **MCX CTT (`0.01%` futures sell, `0.05%` option sell, `0.01%` option exercised)**.

### 1.3 Safe Rust Reference Implementation (`crates/tf-tax/src/math.rs`)
```rust
/// Bankers' half-to-even integer division for non-negative `num` and positive `den`.
#[inline]
pub const fn round_half_even_i128(num: i128, den: i128) -> i128 {
    let q = num / den;
    let r = num % den;
    let twice_r = r * 2;
    if twice_r > den || (twice_r == den && (q & 1) != 0) { q + 1 } else { q }
}

/// Allocates cost basis on a partial FIFO sale while guaranteeing 0-paise conservation across all tranches.
pub fn consume_fifo_tranche(rem_cost_paise: &mut i64, rem_qty: &mut i64, sell_qty: i64) -> Paise {
    debug_assert!(sell_qty > 0 && sell_qty <= *rem_qty);
    let tranche = if sell_qty == *rem_qty {
        *rem_cost_paise
    } else {
        round_half_even_i128((*rem_cost_paise as i128) * (sell_qty as i128), *rem_qty as i128) as i64
    };
    *rem_cost_paise -= tranche;
    *rem_qty -= sell_qty;
    Paise(tranche)
}

/// Splits lot cost across a statutory demerger (`demerged_cost_bps` in `0..=10_000`) with 0-paise drift.
pub fn split_demerger_cost(total_cost_paise: Paise, demerged_cost_bps: i64) -> (Paise, Paise) {
    let new_isin_cost = round_half_even_i128(
        (total_cost_paise.0 as i128) * (demerged_cost_bps as i128),
        10_000,
    ) as i64;
    let orig_isin_cost = total_cost_paise.0 - new_isin_cost;
    (Paise(orig_isin_cost), Paise(new_isin_cost))
}
```

---

## 2. Five End-to-End Worked Statutory Indian Tax Walkthroughs

### 2.1 Walkthrough 1 — Cross-Broker `(PAN, ISIN)` FIFO + 2:1 Split + 1:2 Bonus + Demerger (`demerged_cost_bps`) + Symbol Rename
Entity PAN `ABCDE1234F`, Equity Delivery ISIN `INE009A01021` (`NSE:INFY:EQ:PERP:0:EQ`). Note: **C20 Drill 12** verifies Steps 1, 3, and a `120`-share sell on `Dhan=1` @ `₹900.00` directly (`sale = ₹1,08,000.00`, split-adjusted cost `120 × ₹700.00 = ₹84,000.00`, gross STCG = `₹24,000.00` @ `20%`, remaining `80` shares @ `₹700.00`). Below is the complete corporate-action chain proving **`0 Paise`** rational remainder conservation:

| Step | Date (IST) | Event & Broker / C10 Source | Lot State Before (`qty`, `rem_cost_paise`, `buy_date`) | Exact `i128` Calculation | Lot State After (`0 Paise` Conserved) |
|---|---|---|---|---|---|
| `1` | `2024-05-10` | `LIVE` Buy `100` @ `₹1,400.00` (`Zerodha=2`) | *(empty)* | `100 * 14_000_000 / 100 = 14_000_000` paise (`₹1,40,000.00`) | **Lot A (`INE009A01021`):** `qty=100`, `cost=14_000_000`, `unit=14_000_000`, `buy=2024-05-10` |
| `2` | `2024-05-20` | `LIVE` Buy `3` @ `₹1,400.01` (`Zerodha=2`) | Lot A | `3 * 14_000_100 / 100 = 420_003` paise (`₹4,200.03`) | **Lot B (`INE009A01021`):** `qty=3`, `cost=420_003`, `unit=14_000_100`, `buy=2024-05-20` |
| `3` | `2024-06-15` | `C10::corporate_actions` **`2:1` Split** (`num=2, den=1`) | Lot A (`100`), Lot B (`3`) | `qty * 2 / 1`; `unit * 1 / 2` -> Lot A `₹700.0000`, Lot B `₹700.0050` (`7_000_050` in `1e-4` preserves half-paisa!) | **Lot A:** `qty=200`, `cost=14_000_000`, `buy=2024-05-10`; **Lot B:** `qty=6`, `cost=420_003`, `buy=2024-05-20` |
| `4` | `2024-07-01` | `C10::corporate_actions` **`1:2` Bonus** (`1/2`, allotment `2024-07-01`) | Total open `206` shares | `floor(206 * 1 / 2) = 103` new bonus shares at `₹0.00` cost; original lots untouched | **Lot C (`INE009A01021`):** `qty=103`, `cost=0`, `unit=0`, **`buy=2024-07-01`** (allotment date!) |
| `5` | `2024-07-10` | `C10::corporate_actions` **Demerger** (`new_isin=INE999Z01010`, `1:1`, `demerged_cost_bps = 3115` = `31.15%`) | Lot A (`14_000_000`), Lot B (`420_003`), Lot C (`0`) | **Lot A:** `round_half_even(14_000_000 * 3115, 10_000) = 4_361_000` (`₹43,610.00`); orig `14_000_000 - 4_361_000 = 9_639_000` (`₹96,390.00`). **Lot B:** `round_half_even(420_003 * 3115, 10_000) = round_half_even(1_308_309_345, 10_000) = 130_831` (`₹1,308.31`); orig `420_003 - 130_831 = 289_172` (`₹2,891.72`). Check: `130_831 + 289_172 = 420_003` (`0 paise` drift!) | **Orig `INE009A01021`:** A1 (`200`, `9_639_000`, `2024-05-10`), B1 (`6`, `289_172`, `2024-05-20`), C1 (`103`, `0`, `2024-07-01`). **New `INE999Z01010`:** A2 (`200`, `4_361_000`, **`2024-05-10`** Sec 47(vid)), B2 (`6`, `130_831`, **`2024-05-20`**), C2 (`103`, `0`, `2024-07-01`). |
| `6` | `2024-07-20` | `C10::symbol_lineage` **Symbol Rename** (`INFY -> INFYTECH`) | All 6 lots | Linked by immutable `entity_id` and `isin`; zero disposal triggered | Display symbol updated; `0` gain/loss; all dates & costs unchanged |
| `7` | `2024-08-05` | `LIVE` Sell `206` shares of `INE009A01021` on **`Dhan=1`** in 4 slices (`200` from A1 + `2 + 2 + 2` from B1) | A1 (`200`, `9_639_000`), B1 (`6`, `289_172`) | A1 consumes `9_639_000`. B1 partial sales (`2`, `2`, `2`): `s1 = round_half_even(289_172 * 2, 6) = 96_391` (`rem=192_781, qty=4`); `s2 = round_half_even(192_781 * 2, 4) = 96_390` (even tie!); `s3 = 96_391`. Sum: `96_391 + 96_390 + 96_391 = 289_172` (`0 paise` drift!) | A1 & B1 closed (`STCG_111A`, `holding_days = 87 & 77 <= 365`, post-23 Jul rate `20%`); Bonus Lot C1 (`103` @ `₹0`) remains open. |

### 2.2 Walkthrough 2 — Sec 112A Grandfathering (`buy_date < 2018-02-01`) Across All 3 Price Orderings
Formula (`sec_112a_unit_cost` in `crates/tf-tax/src/fifo.rs`):
$$\text{grandfathered\_unit\_cost} = \max\!\Big(\text{actual\_unit\_cost},\; \min\!\big(\text{fmv\_2018\_01\_31},\; \text{sale\_unit\_price}\big)\Big)$$
All 3 cases: `100` listed equity shares bought on `2016-04-15` (`holding_days > 365`, STT paid), sold on `2024-09-10`, transfer expenses excl. STT = `₹0.00`:

| Ordering Case | `actual_unit_cost` (`Price`) | `fmv_2018_01_31` (`C10`) | `sale_unit_price` (`Price`) | `min(FMV, sale)` | `grandfathered_unit_cost` | `100`-Share Cost (`Paise`) | `100`-Share LTCG/LTCL (`Paise`) | Statutory Rationale |
|---|---|---|---|---|---|---|---|---|
| **Case A** (`sale > FMV > cost`) | `₹500.00` (`5_000_000`) | `₹800.00` (`8_000_000`) | `₹1,200.00` (`12_000_000`) | `₹800.00` | **`₹800.00`** | `8_000_000` (`₹80,000.00`) | **`+4_000_000` (`+₹40,000.00`)** | Pre-31 Jan 2018 gain (`₹30,000`) is exempt; only post-Jan-2018 appreciation taxed. |
| **Case B** (`FMV > sale > cost`) | `₹500.00` (`5_000_000`) | `₹1,000.00` (`10_000_000`) | `₹850.00` (`8_500_000`) | `₹850.00` | **`₹850.00`** | `8_500_000` (`₹85,000.00`) | **`0` (`₹0.00`)** | Sec 55(2)(ac) prevents using high Jan-31 FMV to fabricate an artificial loss when sold above actual cost. |
| **Case C** (`sale < cost < FMV`) | `₹500.00` (`5_000_000`) | `₹900.00` (`9_000_000`) | `₹400.00` (`4_000_000`) | `₹400.00` | **`₹500.00`** | `5_000_000` (`₹50,000.00`) | **`-1_000_000` (`-₹10,000.00`)** | Actual economic loss (`₹400 - ₹500`) is fully preserved as `LTCL` eligible for 8-AY carry-forward. |

### 2.3 Walkthrough 3 — Mid-FY Union Budget Split (`23 Jul 2024`, FY2024-25)
Assume one PAN (`NEW_115BAC` regime, high-income taxpayer whose total income exceeds `₹2 Cr`, where normal slab surcharge is `25%`, but Sec 111A/112A surcharge is statutorily **capped at `15%`**) realizes four equity delivery disposals across `FY2024-25`:
- Pre-`2024-07-23` STCG (`Sec 111A` @ `15%` from `C10::bitemporal_tax_rules`): `₹2,00,000.00` (`20_000_000` paise) -> Base Tax = **`₹30,000.00`** (`3_000_000` paise).
- On/Post-`2024-07-23` STCG (`Sec 111A` @ `20%`): `₹3,00,000.00` (`30_000_000` paise) -> Base Tax = **`₹60,000.00`** (`6_000_000` paise).
- Pre-`2024-07-23` LTCG (`Sec 112A` @ `10%`): `₹80,000.00` (`8_000_000` paise).
- On/Post-`2024-07-23` LTCG (`Sec 112A` @ `12.5%`): `₹2,20,000.00` (`22_000_000` paise).
- **Aggregate Annual Sec 112A Exemption Cap (`FY2024-25`):** `₹1,25,000.00` (`12_500_000` paise) across the *entire* FY (never `₹1,00,000 + ₹1,25,000`).
  - **Optimal Exemption Allocation (Default, Higher Rate First):** Apply full `₹1,25,000.00` to post-23-Jul `12.5%` LTCG -> taxable post-23-Jul LTCG = `₹95,000.00` @ `12.5%` = `₹11,875.00` (`1_187_500` paise); pre-23-Jul LTCG = `₹80,000.00` @ `10%` = `₹8,000.00` (`800_000` paise).
  - *(CA Note Recorded in File `01`: Chronological ITD utility allocation applying `₹80,000` pre-Jul + `₹45,000` post-Jul yields `₹1,75,000 @ 12.5% = ₹21,875.00`, a `+₹2,000.00` variance surfaced explicitly for CA verification.)*
- **Exact Surcharge Cap & `4%` Health & Education Cess Computation (`i128`):**
  1. Total Special-Rate Base Tax = `3_000_000 + 6_000_000 + 800_000 + 1_187_500` = **`10_987_500` paise (`₹1,09,875.00`)**.
  2. Surcharge (`15%` Statutory Cap on Sec 111A/112A) = `round_half_even(10_987_500 * 15, 100)` = **`1_648_125` paise (`₹16,481.25`)**.
  3. Subtotal (`Tax + Surcharge`) = `12_635_625` paise (`₹1,26,356.25`).
  4. Health & Education Cess (`4%`) = `round_half_even(12_635_625 * 4, 100)` = **`505_425` paise (`₹5,054.25`)**.
  5. Total Capital Gains Tax Liability = **`13_141_050` paise (`₹1,31,410.50`)** (rounded to `₹1,31,410` on ITR portal per Sec 288B).

### 2.4 Walkthrough 4 — Speculative vs Non-Speculative Schedule BP, ICAI Turnover, Sec 36(1)(xv), Sec 44AB & ITM Physical Delivery

#### A. ICAI Turnover & Sec 36(1)(xv) STT Split
| Segment & Trade | Gross PnL (`Paise`) | STT / CTT (`Paise`) | Other Charges (`Paise`) | Net PnL (`Paise`) | 2022 Revised ICAI Turnover (`\|Gross PnL\|`) | Legacy Option-Sale Toggle (`+Sale Prem`) |
|---|---|---|---|---|---|---|
| **EQ Intraday (`SPECULATIVE_INTRADAY`):** Trade 1 (`+₹45,000`), Trade 2 (`-₹30,000`) | `+1_500_000` (`+₹15,000`) | `125_000` (`₹1,250`) **ALLOWED** | `45_000` (`₹450`) | `+1_330_000` (`+₹13,300`) | `4_500_000 + 3_000_000 = 7_500_000` (`₹75,000`) | N/A (EQ Intraday) |
| **NFO Futures (`NON_SPECULATIVE`):** Trade 1 (`+₹2,50,000`), Trade 2 (`-₹1,80,000`) | `+7_000_000` (`+₹70,000`) | `310_000` (`₹3,100`) **ALLOWED** | `90_000` (`₹900`) | `+6_600_000` (`+₹66,000`) | `25_000_000 + 18_000_000 = 43_000_000` (`₹4,30,000`) | Same (`₹4,30,000`) |
| **NFO Options (`NON_SPECULATIVE`):** Sell `10` lots @ `₹120` (`sale_prem = ₹6,00,000`), Buy back @ `₹160` (`pnl = -₹2,00,000`) | `-20_000_000` (`-₹2,00,000`) | `60_000` (`₹600`) **ALLOWED** | `35_000` (`₹350`) | `-20_095_000` (`-₹2,00,950`) | `20_000_000` (`₹2,00,000`) | `20_000_000 + 60_000_000 = 80_000_000` (`₹8,00,000`) |
| **MCX Futures (`NON_SPECULATIVE`):** Crude Oil (`+₹1,10,000`) | `+11_000_000` (`+₹1,10,000`) | `140_000` (`₹1,400` CTT) **ALLOWED** | `40_000` (`₹400`) | `+10_820_000` (`+₹1,08,200`) | `11_000_000` (`₹1,10,000`) | Same (`₹1,10,000`) |
| **EQ Delivery (`Schedule CG`, Contrast):** Buy + Sell `₹5,00,000` | `+5_000_000` | `100_000` (**DISALLOWED!**) | `30_000` | `+4_970_000` (CG) | Excluded from Business Turnover | Excluded |

- **Sec 44AB Audit Decision Rules (`FR-C21-04`):**
  1. **Digital Ratio Check:** All broker/exchange trades settle via electronic banking (`digital_txn_pct = 100.0% >= 95.0%` floor `tax.sec44ab.digital_txn_pct_floor`). Active turnover limit = **`₹10,00,00,000` (`10_000_000_000` paise)** (drops to `₹1,00,00,000` if cash receipts/payments exceed `5%`). C12 P1 alerts fire once at `80%` (`₹8 Cr`), `95%` (`₹9.5 Cr`), and `100%` (`₹10 Cr`).
  2. **Sec 44AD `< 6%` Profit Trigger:** If turnover is `<= ₹3,00,00,000` (`<= ₹2 Cr` if cash `> 5%`), net business profit is `< 6.0%` of digital turnover (including any net F&O loss!), total taxable income exceeds the basic exemption (`₹3,00,000` New / `₹2,50,000` Old), **and** operator opted out of Sec 44AD within the prior 5 FYs (`44AD(4)`), flag `AUDIT_REQUIRED_44AB_E`.

#### B. ITM Stock-Option Physical Delivery Settlement Booking (`FR-C21-03`, `EC-C21-08`)
Long `1` lot (`250` shares) `RELIANCE 2900 CE` bought at `₹40.00` (`₹10,000.00` premium) expires ITM with NSE final settlement price `S_T = ₹3,000.00`:
1. **Derivative Leg (`NON_SPECULATIVE_FNO_MCX`):** Intrinsic settlement value `(3_000 - 2_900) × 250 = ₹25,000.00` minus premium `₹10,000.00` = **`+₹15,000.00` (`+1_500_000` paise)** gross BP profit (minus option brokerage/exchange/GST; ICAI turnover `= ₹15,000.00`).
2. **Linked Equity Delivery Lot (`EQ_DELIVERY`, `source = 'PHYSICAL_SETTLEMENT'`):** Insert FIFO buy lot for `250` shares of `INE002A01018` at settlement price **`₹3,000.00`** (`cost_paise = 75_000_000`) plus non-STT acquisition charges (stamp duty `0.015% = ₹112.50`, brokerage/exchange/GST). Physical delivery STT (`0.1% = ₹750.00`) is **excluded** from CG cost basis.
3. **Zero Double-Counting Proof:** Cash paid = `₹10,000` (premium) + `₹7,25,000` (strike `2_900 × 250`) = `₹7,35,000`. If sold next day at `₹3,000.00` (`₹7,50,000` cash received), true economic profit = `+₹15,000`. Ledger sum = `BP (+₹15,000) + CG (₹7,50,000 - ₹7,50,000 = ₹0)` = **`+₹15,000.00`** (`0 Paise` discrepancy).

### 2.5 Walkthrough 5 — Loss Set-Off Waterfall & Quarterly Advance Tax (Sec 234B / 234C)

#### A. Deterministic Statutory Loss Set-Off & Carry-Forward Algorithm
```mermaid
flowchart TB
  IN["Current-FY Net Heads:\nSpeculative BP | Non-Speculative BP | STCG/STCL | LTCG/LTCL"] --> S1["Step 1: Intra-Head Set-Off\n- Spec Loss -> Spec Profit ONLY\n- Non-Spec Loss -> Non-Spec Profit, then Spec Profit\n- LTCL -> LTCG ONLY\n- STCL -> STCG first (higher 20%/15% rate), then LTCG"]
  S1 --> S2["Step 2: Inter-Head Set-Off (Same FY)\n- Residual Non-Spec Loss -> Other Non-Salary Heads\n  (CG inter-head off by default; CA election flag preserves special rates)\n- Spec Loss, STCL, LTCL: STRICTLY NO Inter-Head Set-Off"]
  S2 --> S3["Step 3: Brought-Forward Loss Absorption (Oldest AY First)\n- BF Spec Loss (<=4 AYs) -> Remaining Spec Profit ONLY\n- BF Non-Spec Loss (<=8 AYs) -> Remaining Spec & Non-Spec Profit\n- BF STCL (<=8 AYs) -> Remaining STCG, then LTCG\n- BF LTCL (<=8 AYs) -> Remaining LTCG ONLY"]
  S3 --> S4{"ITR Filed on or before\nSec 139(1) Due Date?"}
  S4 -->|"Yes"| S5["Seal Carry-Forward Ledger\n(Spec 4y | NonSpec 8y | STCL 8y | LTCL 8y)\nApply Sec 112A Rs 1,25,000 Exemption"]
  S4 -->|"No (Belated Sec 139(4))"| S6["Forfeit Current-FY Loss Carry-Forward\n(Retain Prior-AY Valid BF Balances)"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef calc fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class IN in
  class S1,S2,S3 calc
  class S4 gate
  class S5 ok
  class S6 err
```

- **Worked Example (`EC-C21-14`):** Current FY has Speculative Profit `+₹1,00,000`, Non-Speculative F&O Loss `-₹4,00,000`, STCL `-₹50,000`, and LTCG `+₹2,00,000`:
  1. Non-Speculative Loss (`-₹4,00,000`) absorbs Speculative Profit (`+₹1,00,000`) -> Speculative net = `₹0`; remaining Non-Speculative Loss = `-₹3,00,000`.
  2. STCL (`-₹50,000`) sets off against LTCG (`+₹2,00,000`) -> net LTCG = `+₹1,50,000` (minus `₹1,25,000` Sec 112A exemption -> taxable LTCG = `₹25,000`).
  3. Residual Non-Speculative Loss (`-₹3,00,000`) does not waste itself against `12.5%` LTCG by default (configurable CA election) and carries forward for **`8` Assessment Years** (if filed on or before Sec 139(1) due date).

#### B. Quarterly Advance Tax & Sec 234B / 234C Worked Calculation
Net assessed tax after TDS = **`₹4,00,000.00`** (`>= ₹10,000` Sec 208 trigger):
- `₹3,00,000.00` from regular F&O business income across the year.
- `₹1,00,000.00` from Equity STCG realized on **`20 March`** (after Q4 `15 Mar`!), paid **in full on `28 March`** (`Sec 234C(1)` first proviso applies -> `₹0` Sec 234C interest on the `20 March` capital gain!).
- Return filed and final balance paid on **`15 July`** (`4` months: Apr, May, Jun, Jul; Rule 119A rounds shortfalls down to multiples of `₹100`).

| Installment | Due Date | Statutory Target (on `₹3,00,000` Regular Tax) | Safe Harbor Floor | Cumulative Paid | Shortfall (`Rule 119A`) | Sec 234C Formula | Sec 234C Interest |
|---|---|---|---|---|---|---|---|
| **Q1** | `15 Jun` | `15%` (`₹45,000`) | **`12%` (`₹36,000`)** | `₹36,000` (`12.0%`) | **`₹0`** (safe harbor met!) | `0` | **`₹0.00`** |
| **Q2** | `15 Sep` | `45%` (`₹1,35,000`) | **`36%` (`₹1,08,000`)** | `₹90,000` (`30.0%`) | `₹1,35,000 - ₹90,000 = ₹45,000` | `₹45,000 × 1% × 3 mo` | **`₹1,350.00`** |
| **Q3** | `15 Dec` | `75%` (`₹2,25,000`) | None (`75%`) | `₹2,25,000` (`75.0%`) | `₹0` | `0` | **`₹0.00`** |
| **Q4** | `15 Mar` | `100%` (`₹3,00,000`) | None (`100%`) | `₹2,50,000` | `₹3,00,000 - ₹2,50,000 = ₹50,000` | `₹50,000 × 1% × 1 mo` | **`₹500.00`** |
| **Post-Q4 CG** | `31 Mar` | `100%` of `20 Mar` STCG (`₹1,00,000`) | Proviso `100%` by `31 Mar` | `+₹1,00,000` paid `28 Mar` | `₹0` (proviso met, `EC-C21-15`) | `0` | **`₹0.00`** |
| **Total 234C** | — | — | — | `₹3,50,000` by `31 Mar` | — | — | **`₹1,850.00`** |

- **Sec 234B Default Check:** Total paid by `31 Mar` = `₹3,50,000` (`87.5%` of `₹4,00,000` total assessed tax) `< 90%` (`₹3,60,000`). Unpaid balance = `₹50,000`. Simple interest for `4` months (Apr–Jul) = `₹50,000 × 1% × 4` = **`₹2,000.00`**.
- **Combined Statutory Interest Payable:** `₹1,850.00 (234C) + ₹2,000.00 (234B)` = **`₹3,850.00`** (`385_000` paise).

### 2.6 Contract-Note CSV Ingestion, SHA-256 Dedup & Reconciliation Thresholds
- **Deterministic Deduplication Hash (`tax_trade_fills.dedup_sha256`):**
  `sha256(pan_entity_id | broker_id | exchange | exchange_trade_id | order_id | canonical_instrument_or_isin | trade_ts_utc_ms | side | qty | price_1e4)`.
- **Tolerance & Lock Blocker Rules:** Any per-trade or segment charge delta `abs(truefill_net_paise - broker_net_paise) > 100` (`> ₹1.00`, `tax.recon.diff_tolerance_paise`) creates an `AMOUNT_DIFF_GT_1INR` row in `tax_recon_diffs`. Any FIFO sell underflow creates `MISSING_OPENING_LOT` (never guessing `₹0` cost). Both block `POST /api/v1/tax/fy/{fy}/lock` with HTTP `409 Conflict` until resolved with audit note (`EC-C21-11`, `EC-C21-12`).

---

## 3. Exact Column-by-Column Schema for All 8 Files in the `app-io` CA Export Pack

### 3.1 Bundle Packaging, Encoding & Integrity Pipeline
```mermaid
flowchart LR
  LOCK["TOTP-Gated FY Lock\n(0 Unresolved >Rs.1 Diffs &\n0 MISSING_OPENING_LOT)"] --> GEN["crates/tf-tax/src/export.rs\nRender Files 01..07 via app-io\n(UTF-8, CRLF RFC 4180, Exact Paise/INR)"]
  GEN --> HASH["Compute SHA-256 Digest\nfor Each File 01..07"]
  HASH --> MAN["Write File 08 JSON:\nRecon Diffs + 7 File Digests +\nSnapshot Version & C10 Rules Hash"]
  MAN --> ZIP["Stream Signed ZIP:\ntruefill_tax_pan_fy_vN.zip"]
  ZIP --> AUD["Seal export_manifest_sha256 in\ntax_fy_snapshots + app-audit"]

  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef proc fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef hash fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef infra fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class LOCK gate
  class GEN proc
  class HASH,MAN hash
  class ZIP infra
  class AUD ok
```

- **Bundle Filename (verbatim from [C21](../components/C21_indian_itr_tax_accounting.md) Section 6.2):** `truefill_tax_{pan_masked}_{fy}_v{ver}.zip`.
- **Plain-English FY Lock Prompt (`ADR-UI-04` / `ADR-UI-05`):** Locking or amending an FY snapshot requires RFC 6238 TOTP labeled in rendered UI copy strictly as **"6-Digit Phone Code (Authenticator App)"** (offline 30s rolling code via Apple Passwords / Google Authenticator / 1Password / Authy — **never** SMS OTP, **never** required for Emergency Stop or tightening risk limits).
- **CSV Rules (`app-io`):** RFC 4180 compliant, UTF-8 without BOM, `\r\n` line endings, IST dates (`YYYY-MM-DD`), monetary `*_inr` columns formatted to exact 2 decimals with zero thousands commas (direct import into Excel, Winman, CompuTax, ClearTax), accompanied by exact integer `*_paise` columns for machine verification.

### 3.2 File `01` — `01_summary_pnl_and_tax_computation.csv`
| Col # | Column Name | Type / Format | Exact Source / Statutory Rule |
|---|---|---|---|
| `1` | `section_code` | `ENUM` | `CG_STCG_111A`, `CG_LTCG_112A`, `BP_SPEC`, `BP_NONSPEC`, `LOSS_SETOFF`, `TAX_COMP`, `SEC_44AB` |
| `2` | `line_item` | `TEXT` | Exact schedule line label (e.g., `STCG On/After 23-Jul-2024`, `Sec 112A Exemption Applied`) |
| `3` | `fy_label` | `TEXT` | IST Financial Year (`FY2024-25`) |
| `4` | `sub_period` | `ENUM` | `PRE_2024_07_23`, `POST_2024_07_23`, or `FULL_FY` |
| `5` | `gross_amount_inr` | `DECIMAL(16,2)` | Exact gross gain/profit before expenses (paise `/ 100`) |
| `6` | `deductible_expenses_inr` | `DECIMAL(16,2)` | Transfer exp excl. STT (CG) or all charges + overheads incl. STT (BP) |
| `7` | `stt_ctt_treatment` | `ENUM` | `ALLOWED_36_1_XV`, `DISALLOWED_CG`, or `NA` |
| `8` | `net_taxable_inr` | `DECIMAL(16,2)` | Taxable base after loss set-off and Sec 112A exemption |
| `9` | `applied_rate_bps` | `INT` | Rate in basis points from `C10::bitemporal_tax_rules` (`1500`, `2000`, `1000`, `1250`, `400`) |
| `10` | `computed_tax_inr` | `DECIMAL(16,2)` | Computed tax, surcharge (`<= 15%` cap on CG), or `4%` cess |

### 3.3 File `02` — `02_schedule_112a_scripwise.csv`
| Col # | Column Name | Type / Format | Exact Source / Statutory Rule |
|---|---|---|---|
| `1` | `isin` | `CHAR(12)` | Validated `^IN[A-Z0-9]{10}$` |
| `2` | `scrip_name` | `TEXT` | Current display symbol via `C10::symbol_lineage` |
| `3` | `broker_sell` | `TEXT` | Selling broker name (`Dhan`, `Zerodha`, `Fyers`) |
| `4` | `broker_buy` | `TEXT` | Buying broker name (may differ under cross-broker FIFO) |
| `5` | `buy_date_ist` | `DATE` | Acquisition date (preserves original date on split/demerger; allotment date on bonus) |
| `6` | `sell_date_ist` | `DATE` | Transfer date in `Asia/Kolkata` |
| `7` | `holding_days` | `INT` | `sell_date_ist - buy_date_ist` (strictly `> 365`) |
| `8` | `units_sold` | `BIGINT` | Exact matched integer quantity |
| `9` | `sale_unit_price_inr` | `DECIMAL(14,4)` | `Price(i64) / 10_000` |
| `10` | `full_sale_value_inr` | `DECIMAL(16,2)` | Full consideration received (`Paise / 100`) |
| `11` | `actual_unit_cost_inr` | `DECIMAL(14,4)` | Corporate-action adjusted acquisition cost per unit |
| `12` | `actual_cost_inr` | `DECIMAL(16,2)` | Conserved integer tranche cost (`Paise / 100`) |
| `13` | `fmv_2018_01_31_unit_inr` | `DECIMAL(14,4)` | Official Jan 31, 2018 high from `C10::grandfathered_fmv_20180131` (blank if `buy_date >= 2018-02-01`) |
| `14` | `fmv_capped_cost_inr` | `DECIMAL(16,2)` | `units_sold * min(fmv_2018_01_31, sale_unit_price)` |
| `15` | `grandfathered_cost_inr` | `DECIMAL(16,2)` | `max(actual_cost_inr, fmv_capped_cost_inr)` |
| `16` | `transfer_exp_excl_stt_inr` | `DECIMAL(16,2)` | `deductible_for_capital_gains()` — strictly excludes STT |
| `17` | `net_ltcg_inr` | `DECIMAL(16,2)` | `full_sale_value_inr - grandfathered_cost_inr - transfer_exp_excl_stt_inr` |
| `18` | `budget_sub_period` | `ENUM` | `PRE_2024_07_23` (`10%`) or `POST_2024_07_23` (`12.5%`) |

### 3.4 File `03` — `03_schedule_cg_stcg_ltcg_detail.csv`
| Col # | Column Name | Type / Format | Exact Source / Statutory Rule |
|---|---|---|---|
| `1–3` | `disposal_id`, `sell_fill_id`, `buy_lot_id` | `UUID` | Exact relational keys linking `tax_matched_disposals`, `tax_trade_fills`, `tax_fifo_lots` |
| `4–5` | `sell_broker_id`, `buy_broker_id` | `SMALLINT` | Canonical `BrokerId` (`1..3`; never `255`) |
| `6–7` | `sell_exchange_trade_id`, `buy_exchange_trade_id` | `TEXT` | Exchange-assigned trade numbers matching broker contract notes |
| `8–9` | `isin`, `symbol` | `TEXT` | 12-char ISIN and C10 canonical display symbol |
| `10` | `matched_qty` | `BIGINT` | Exact integer shares matched from `buy_lot_id` |
| `11–13` | `buy_date_ist`, `sell_date_ist`, `holding_days` | `DATE` / `INT` | IST dates and exact holding duration |
| `14` | `gain_class` | `ENUM` | `STCG_111A` (`<= 365d`) or `LTCG_112A` (`> 365d`) |
| `15–16` | `sale_value_paise`, `cost_basis_paise` | `BIGINT` | Exact integer paise (`0 Paise` conservation invariant) |
| `17–18` | `transfer_exp_excl_stt_paise`, `stt_disallowed_paise` | `BIGINT` | Explicit audit proof that STT is tracked separately and excluded from deduction |
| `19–20` | `net_gain_paise`, `applied_rate_bps` | `BIGINT` / `INT` | `sale - cost - transfer_exp_excl_stt`, paired with C10 `as_of(sell_date_ist)` rate |

### 3.5 File `04` — `04_schedule_bp_speculative_intraday.csv`
| Col # | Column Name | Type / Format | Exact Source / Statutory Rule |
|---|---|---|---|
| `1` | `bp_row_id` | `UUID` | Primary key from `tax_business_pnl` (`SPECULATIVE_INTRADAY`) |
| `2–5` | `broker_id`, `exchange`, `symbol`, `isin` | `SMALLINT` / `TEXT` | Broker (`1..3`), `NSE`/`BSE`, symbol, 12-char ISIN |
| `6–8` | `trade_date_ist`, `buy_order_id`, `sell_order_id` | `DATE` / `TEXT` | Same-day IST settlement date and broker order IDs |
| `9–11` | `qty`, `buy_value_paise`, `sell_value_paise` | `BIGINT` | Exact squared-off intraday quantity and gross leg values |
| `12` | `gross_pnl_paise` | `BIGINT` | `sell_value_paise - buy_value_paise` |
| `13–14` | `stt_deducted_paise`, `other_charges_paise` | `BIGINT` | STT **allowed** under Sec 36(1)(xv) + brokerage/stamp/exchange/SEBI/IPFT/GST |
| `15–16` | `net_pnl_paise`, `icai_turnover_paise` | `BIGINT` | `gross_pnl - stt - other_charges`; ICAI speculative turnover `= abs(gross_pnl_paise)` |

### 3.6 File `05` — `05_schedule_bp_nonspeculative_fno_mcx.csv`
| Col # | Column Name | Type / Format | Exact Source / Statutory Rule |
|---|---|---|---|
| `1–5` | `bp_row_id`, `broker_id`, `exchange`, `segment`, `instrument_id` | `UUID` / `TEXT` | `NON_SPECULATIVE_FNO_MCX`, `FO_FUT\|FO_OPT\|MCX_FUT\|MCX_OPT`, canonical `InstrumentId` |
| `6–8` | `close_date_ist`, `client_order_id`, `broker_tag` | `DATE` / `CHAR` | IST close date, C02 22-char `client_order_id`, 18-char `broker_tag` |
| `9–11` | `qty`, `buy_value_paise`, `sell_value_paise` | `BIGINT` | Closed contract quantity and gross buy/sell values |
| `12–15` | `gross_pnl_paise`, `stt_ctt_deducted_paise`, `other_charges_paise`, `net_pnl_paise` | `BIGINT` | Exact BP profit with STT/CTT **allowed** under Sec 36(1)(xv) |
| `16` | `icai_turnover_paise` | `BIGINT` | Revised ICAI `abs(gross_pnl_paise)` (plus option sale premium if legacy toggle active) |
| `17–18` | `physical_delivery_settled`, `icai_legacy_opt_prem_used` | `BOOL` | Flags ITM physical-delivery settlement link and legacy ICAI mode |

### 3.7 File `06` — `06_closing_holdings_fifo_balance_sheet.csv`
| Col # | Column Name | Type / Format | Exact Source / Statutory Rule |
|---|---|---|---|
| `1–3` | `lot_id`, `origin_fill_id`, `origin_broker_id` | `UUID` / `SMALLINT` | Open lot identity as of `31 Mar 23:59:59 IST` (`remaining_qty > 0`) |
| `4–6` | `isin`, `symbol`, `buy_date_ist` | `TEXT` / `DATE` | Cross-broker `(pan_entity_id, isin)` carry-forward acquisition metadata |
| `7–8` | `original_qty`, `remaining_qty` | `BIGINT` | Split-adjusted original quantity and unsold balance |
| `9–10` | `adjusted_unit_cost_1e4`, `remaining_cost_paise` | `BIGINT` | Exact remaining cost basis (`sum == total closing inventory cost`, `0 Paise` drift) |
| `11` | `fmv_2018_01_31_1e4` | `BIGINT` (nullable) | Pre-2018 FMV preserved across years until disposal |
| `12–13` | `corp_action_count`, `corp_action_lineage_json` | `INT` / `JSON` | Full ordered audit log of every split, bonus, demerger, merger, or rename applied |

### 3.8 File `07` — `07_business_expenses_and_advance_tax.csv`
| Col # | Column Name | Type / Format | Exact Source / Statutory Rule |
|---|---|---|---|
| `1–2` | `record_type`, `record_id` | `ENUM` / `UUID` | `BUSINESS_EXPENSE`, `STT_CTT_ROLLUP`, `ADVANCE_TAX_QUARTER`, `INTEREST_234B`, `INTEREST_234C` |
| `3–4` | `category_or_quarter`, `incurred_or_due_date_ist` | `TEXT` / `DATE` | Overhead category (`DATA_FEED`, `VPS_INTERNET`, `HARDWARE_DEPR`, `ADVISORY_CA`, `SOFTWARE`, `OTHER`) or `Q1..Q4` |
| `5–7` | `amount_required_paise`, `amount_paid_or_claimed_paise`, `shortfall_paise` | `BIGINT` | Statutory target, actual challan/expense, and Rule 119A shortfall |
| `8–9` | `interest_months`, `computed_interest_paise` | `INT` / `BIGINT` | `1%/month` multiplier and exact calculated Sec 234B / 234C interest |
| `10–12` | `receipt_or_challan_sha256`, `statutory_section`, `notes` | `TEXT` | Immutable receipt/challan hash, IT Act citation (`Sec 36(1)(xv)`, `Sec 37(1)`, `Sec 234B/C`), notes |

### 3.9 File `08` — `08_reconciliation_diffs_and_sha256_manifest.json`
Machine-verifiable JSON reconciliation report and cryptographic manifest matching `tax_fy_snapshots.export_manifest_sha256` and `app-audit`:
```json
{
  "schema_version": 1,
  "pan_masked": "ABCDEXXXXF",
  "fy_label": "FY2024-25",
  "snapshot_version": 1,
  "snapshot_state": "LOCKED",
  "locked_at_utc": "2025-05-12T10:30:00Z",
  "locked_by_totp_audit_id": "0196c8e0-7c10-7a11-8f2a-123456789abc",
  "rules_snapshot_hash": "blake3_64_hex_chars",
  "integrity_assertions": {
    "non_live_fills_count": 0,
    "virtual_netting_fills_count": 0,
    "missing_opening_lot_count": 0,
    "unresolved_diffs_gt_100_paise": 0,
    "fifo_cost_conservation_drift_paise": 0
  },
  "sec44ab_assessment": {
    "digital_txn_pct": 100.0,
    "active_threshold_paise": 10000000000,
    "total_bp_icai_turnover_paise": 81500000,
    "audit_required": false
  },
  "reconciliation_diffs": [],
  "files_sha256": {
    "01_summary_pnl_and_tax_computation.csv": "sha256_hex_01",
    "02_schedule_112a_scripwise.csv": "sha256_hex_02",
    "03_schedule_cg_stcg_ltcg_detail.csv": "sha256_hex_03",
    "04_schedule_bp_speculative_intraday.csv": "sha256_hex_04",
    "05_schedule_bp_nonspeculative_fno_mcx.csv": "sha256_hex_05",
    "06_closing_holdings_fifo_balance_sheet.csv": "sha256_hex_06",
    "07_business_expenses_and_advance_tax.csv": "sha256_hex_07"
  }
}
```

---

## 4. Verification Checklist & Acceptance Gates

- [ ] **Golden Fixture Suite (All 5 Walkthroughs):** Unit tests assert exact `0 Paise` parity on (1) Split + Bonus + Demerger (`3115 bps`) + `2+2+2` partial-sale remainder conservation (`289_172` paise exact), (2) all 3 Sec 112A grandfathering cases (`+₹40,000`, `₹0`, `-₹10,000`), (3) Mid-FY `23 Jul 2024` Budget split with `15%` surcharge cap and `4%` cess (`₹1,31,410.50`), (4) ICAI turnover + Sec 36(1)(xv) STT split + ITM physical delivery (`+₹15,000` exact), and (5) Loss Set-Off + Sec 234B/234C (`₹1,850 + ₹2,000 = ₹3,850`).
- [ ] **C20 Drill 12 Hard Constraint Proof:** Verify `SQLSTATE 23514` rejection on `mode = 'PAPER'` and `is_virtual_netting = TRUE`, exact `₹24,000.00` STCG @ `20%`, and `0 Paise` diff across all 8 `app-io` files.
- [ ] **SHA-256 Manifest Verification:** Unzip exported pack, recompute SHA-256 for files `01`–`07`, assert `100%` equality against File `08` and `tax_fy_snapshots.export_manifest_sha256`.

---

## 5. Traversal

- **Parent Spec:** [C21 — Indian ITR-Compliant Tax & Multi-Broker Accounting Engine](../components/C21_indian_itr_tax_accounting.md)
- **Implementation Plan:** [P4 — C21 Indian Tax & UI-4 Cockpit (`tf-p4-f6..f7`)](../../implementation_plan/phase4/P4_f6_f7_c21_indian_itr_tax.md) | [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Sub-Specs:** [C09 — Kernel WAL Wire Format & Replay Spec](C09_kernel_wal_wire_format_and_replay_spec.md) | [C18/C19 — Governance Crypto & Flatten Protocol](C18_C19_governance_crypto_and_flatten_protocol.md)
- **Cross-Cutting Pillars:** [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Home:** [README.md](../../README.md) | **Architecture:** [ARCHITECTURE.md](../../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../../adr/ADR_RFC_INDEX.md)
- **Connected Components:** [C01 Broker Gateway](../components/C01_broker_gateway_market_data.md) | [C02 OMS](../components/C02_oms_l5_simulator.md) | [C03 RMS](../components/C03_indian_rms_span_charges.md) | [C08 Decision Ledger](../components/C08_decision_ledger_post_exit_rl.md) | [C10 Market Rules](../components/C10_bitemporal_market_rules_ledger.md) | [C12 Alerts](../components/C12_notification_alerting_engine.md) | [C20 Chaos Harness](../components/C20_chaos_verification_harness.md) | [UI Command Center](../components/UI_operator_command_center.md)
