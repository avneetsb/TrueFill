# C03 Sub-Spec — SPAN 16-Scenario Math & Indian Statutory Charges Tables

[Home](../../README.md) | [Parent Spec](../components/C03_indian_rms_span_charges.md) | [Architecture](../../ARCHITECTURE.md) | [Glossary](../../GLOSSARY.md)

| Metadata | Value |
|---|---|
| **Parent Component** | [C03 — Enterprise Indian RMS, SPAN Margin & Charges Engine](../components/C03_indian_rms_span_charges.md) \| Coupled: [C03/C16 Pre-Market Risk, MIS Short Margins & Top-20 Allocator](C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) |
| **Implementation Plans & Beads** | [P2 — C02 OMS, C03 RMS & C16 Policy](../../implementation_plan/phase2/P2_f2_f3_c03_rms_and_c16_policy.md) (`tf-p2-f2`) \| [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Scope** | NSE/BSE/MCX `.spn` XML schema mapping, 16-scenario Iron Condor vs Naked Strangle worked proof, dual-source SPAN & 50:50 collateral workflow, complete 6-segment statutory charge tables (current + historical), `i128 -> Paise(i64)` contract-note proofs, physical delivery & MCX tender schedules |
| **Target Crates** | `crates/tf-rms` (`span/{parser,calculator,incremental}.rs`, `collateral.rs`, `peak_margin.rs`, `guards.rs`, `charges.rs`) |
| **North Star** | Zero SEBI peak-margin or ban penalties and exact paisa-accurate fee drag protecting consistent net profitability |

---

## 1. NSE/BSE/MCX SPAN `.spn` XML Schema Mapping & 16-Scenario Worked Proof

### 1.1 Exact `.spn` XML Schema Mapping to `SpanRiskArray`
Clearing corporations — **NCL** (NSE Clearing), **ICCL** (BSE Clearing), and **MCXCCL** (MCX Clearing) — publish zipped XML SPAN risk parameter files (`nsccl.YYYYMMDD.i[1..5|s].spn.zip`, `bse_span_YYYYMMDD.spn.zip`, `mcx_span_YYYYMMDD.spn.zip`). `crates/tf-rms/src/span/parser.rs` parses these streaming XML files directly into compact `SpanSnapshot` structures (`BTreeMap<InstrumentKey, SpanRiskArray>`):

| `.spn` XML Path | Exchange Meaning | Target Rust Struct / Field (`crates/tf-rms`) | Exact Fixed-Point Normalization Rule |
|---|---|---|---|
| `<spanFile><pointInTime><date>` | Effective trading date (`YYYYMMDD`) | `SpanSnapshot.effective_date_yyyymmdd: u32` | Verified against C10 `today_ist` (`PRE-C03-01`) |
| `<pointInTime><isSetl>` / `<fileId>` | Session slot (`BEGIN_DAY`, `INTRA_1..5`, `EOD`) | `SpanSnapshot.session_slot: u8` (`0..6`) | Mapped to `rms_span_files.session_slot` enum |
| `<clearingOrg><ccDef><cc>` | Combined Commodity code (`NIFTY`, `RELIANCE`, `CRUDEOIL`) | `SpanRiskArray.combined_commodity_id: u32` | Interned via deterministic Blake3 CC ID table |
| `<ccDef><intraTiers><tier><tn>` | Expiry tier bucket (`1`=Near, `2`=Next, `3`=Far) | `SpanRiskArray.expiry_tier: u8` | Used for `InterMonthSpread` delta pairing |
| `<ccDef><dSpread><rate><val>` | Inter-month calendar spread charge rate | `SpanTable.inter_month_spread_paise[(cc, t1, t2)]` | `(val_inr * 100.0).round() as i64` (`Paise`) |
| `<ccDef><somRate><val>` | Short Option Minimum (SOM) charge per short unit | `SpanRiskArray.som_per_unit_paise: i64` | Normalized per 1 contract unit (`lot_som / lot_size`) |
| `<futPf><fut>` / `<oopPf><series><opt>` | Contract `(pe, k, o=C\|P)` -> canonical `InstrumentId` | `SpanRiskArray.instrument_key: InstrumentKey` | Resolved via C01 `InstrumentRegistrySnapshot` |
| `<opt><p>` or `<fut><p>` | Reference settlement / mark price (INR) | Used to validate `NOV` baseline | Converted to `Paise(i64)` (`* 100`) |
| `<opt><ra><a>` (16 child elements) | 16-scenario loss array for **1 long unit** (`+` = loss, `-` = gain) | `SpanRiskArray.scenarios_paise: [i64; 16]` | `(a_s * 100.0).round() as i64`; Scenarios 15–16 already carry exchange `0.35` extreme-move scaling |
| `<opt><ra><d>` | Composite probability-weighted SPAN Delta | `SpanRiskArray.delta_1e4: i64` | `(d * 10_000.0).round() as i64` |

### 1.2 Standard 16 SPAN Price × Volatility Risk Scenarios
Every Combined Commodity `CC` defines a **Price Scan Range (`PSR`)** (e.g., `6%` of NIFTY spot) and a **Volatility Scan Range (`VSR`)** (e.g., `±15%` relative IV shift). Scenarios 1–14 cover normal 1-day price/volatility shocks with weight `1.00`; Scenarios 15–16 cover extreme `±2 × PSR` tail jumps scaled by the clearing corporation's **`35%` (`0.35`)** coverage factor:

| Scenario ID | Price Shift (`× PSR`) | Volatility Shift (`× VSR`) | Extreme Weight | Dominant Risk Exposed |
|---|---|---|---|---|
| `S01` / `S02` | `0` | `+1.0` / `-1.0` | `1.00` | Pure Vega (vol expansion / crush) |
| `S03` / `S04` | `+1/3` | `+1.0` / `-1.0` | `1.00` | Mild upside + Vega |
| `S05` / `S06` | `-1/3` | `+1.0` / `-1.0` | `1.00` | Mild downside + Vega |
| `S07` / `S08` | `+2/3` | `+1.0` / `-1.0` | `1.00` | Medium upside + Short Call Gamma |
| `S09` / `S10` | `-2/3` | `+1.0` / `-1.0` | `1.00` | Medium downside + Short Put Gamma |
| `S11` / `S12` | `+3/3` (`+1.0`) | `+1.0` / `-1.0` | `1.00` | Full upside scan (Call wing stress) |
| `S13` / `S14` | `-3/3` (`-1.0`) | `+1.0` / `-1.0` | `1.00` | Full downside scan (Put wing stress) |
| `S15` / `S16` | `+2.0` / `-2.0` | `0.0` | `0.35` | Extreme tail jump (`35%` deep-OTM short trap) |

### 1.3 Worked Numerical Proof — NIFTY Iron Condor vs Naked Strangle
**Setup (`lot_size = 75`, Spot/Futures `F = ₹24,500`, `T = 7/365` yr, `r = 6.80%`, `PSR = ₹1,470` (`6%`), `VSR = 15%`, `SOM = 5_000 paise` (`₹50`) / short unit, Index Exposure Rate = `200 bps` = `2.0%`):**
- **Portfolio A — Naked Short Strangle:** `-75` NIFTY `25000 CE` (mark `₹36.83` = `3_683 p`, IV `14.0%`) and `-75` NIFTY `24000 PE` (mark `₹46.66` = `4_666 p`, IV `15.5%`).
- **Portfolio B — Hedged Iron Condor:** Add protective long wings `+75` NIFTY `25500 CE` (mark `₹3.80` = `380 p`, IV `14.2%`) and `+75` NIFTY `23500 PE` (mark `₹7.36` = `736 p`, IV `16.5%`).

All table values below are exact **`Paise(i64)`** (`100 paise = ₹1.00`); positive risk-array value = loss for 1 long unit (`(V_0 - V_s) * weight * 100`), so a short position (`qty = -75`) loses when `ra_i[s] < 0`:

| Scen | `25000 CE` (`ra` / 1u) | `24000 PE` (`ra` / 1u) | `25500 CE` (`ra` / 1u) | `23500 PE` (`ra` / 1u) | **Strangle Loss (`p`)** | **Iron Condor Loss (`p`)** |
|---|---|---|---|---|---|---|
| `S01` | `-1,790` | `-2,084` | `-491` | `-777` | `+290,550` | `+195,450` |
| `S02` | `+1,517` | `+1,810` | `+264` | `+471` | `-249,525` | `-194,400` |
| `S03` | `-18,025` | `+3,382` | `-5,416` | `+529` | `+1,098,225` | `+731,700` |
| `S04` | `-12,234` | `+4,457` | `-1,943` | `+726` | `+583,275` | `+492,000` |
| `S05` | `+2,928` | `-18,447` | `+313` | `-6,534` | `+1,163,925` | `+697,350` |
| `S06` | `+3,589` | `-12,289` | `+378` | `-2,392` | `+652,500` | `+501,450` |
| `S07` | `-50,402` | `+4,512` | `-21,602` | `+718` | `+3,441,750` | `+1,875,450` |
| `S08` | `-46,813` | `+4,659` | `-15,615` | `+736` | `+3,161,550` | `+2,045,625` |
| `S09` | `+3,632` | `-50,087` | `+378` | `-22,891` | `+3,484,125` | `+1,795,650` |
| `S10` | `+3,682` | `-46,200` | `+380` | `-16,475` | `+3,188,850` | `+1,981,725` |
| `S11` | `-94,210` | `+4,654` | `-53,452` | `+735` | `+6,716,700` | `+2,762,925` |
| `S12` | `-93,340` | `+4,666` | `-49,550` | `+736` | `+6,650,550` | **`+2,989,500` (MAX)** |
| `S13` | `+3,681` | `-93,344` | `+380` | `-53,953` | **`+6,724,725` (MAX)** | `+2,706,750` |
| `S14` | `+3,683` | `-92,384` | `+380` | `-49,683` | `+6,652,575` | `+2,954,850` |
| `S15` | `-84,000` | `+1,633` | `-67,679` | `+258` | `+6,177,525` | `+1,120,950` |
| `S16` | `+1,289` | `-83,656` | `+133` | `-67,554` | `+6,177,525` | `+1,120,950` |

**Exact SPAN + Exposure Margin Comparison (`FR-C03-02`):**

| Margin Component | Formula Applied | Naked Strangle (`Paise` / `₹`) | Hedged Iron Condor (`Paise` / `₹`) | Hedge Benefit Delta |
|---|---|---|---|---|
| **Scanning Risk** | `max(0, max_{s=1..16}(sum qty_i * ra_i[s]))` | `6,724,725 p` (`₹67,247.25`, `S13`) | `2,989,500 p` (`₹29,895.00`, `S12`) | **`-₹37,352.25` (`-55.54%`)** |
| **Inter-Month Spread** | `sum matched_delta * spread_rate` (same expiry = `0`) | `0 p` (`₹0.00`) | `0 p` (`₹0.00`) | `₹0.00` |
| **Short Option Min (`SOM`)** | `150 short units × 5_000 p` | `750,000 p` (`₹7,500.00`) | `750,000 p` (`₹7,500.00`) | `₹0.00` |
| **Net Option Value (`NOV`)** | `sum qty_i * option_ltp_paise_i` | `-626,175 p` (`-₹6,261.75`) | `-542,475 p` (`-₹5,424.75`) | **`+₹837.00` NOV offset** |
| **`TotalSpan`** | `max(0, max(Scan + Inter, SOM) - NOV)` | **`7,350,900 p` (`₹73,509.00`)** | **`3,531,975 p` (`₹35,319.75`)** | **`-₹38,189.25` (`-51.95%`)** |
| **`ExposureMargin`** | `200 bps × 150 short qty × ₹24,500` (long options = `₹0`) | `7,350,000 p` (`₹73,500.00`) | `7,350,000 p` (`₹73,500.00`) | `₹0.00` |
| **`TotalMargin`** | `TotalSpan + ExposureMargin + DeliveryMargin` | **`14,700,900 p` (`₹1,47,009.00`)** | **`10,881,975 p` (`₹1,08,819.75`)** | **`-₹38,189.25` (`-25.98%`)** |

**Key Structural Takeaways Illustrated by the Proof:**
1. **Scenario Shift on Spreads:** For the Naked Strangle, worst-case loss occurs under volatility expansion (`S13`: `-100% PSR, +100% VSR`). Once hedged into an Iron Condor, worst-case shifts to volatility contraction (`S12`: `+100% PSR, -100% VSR`) because falling IV hurts the protective long wing faster than the ITM short leg — proving why evaluating all 16 scenarios is irreplaceable.
2. **Hedge-Close Guard Proof (`RiskRejectCode::HedgeCloseViolatesMargin`):** If an account holding the Iron Condor has `total_usable_margin = ₹1,20,000.00`, attempting to close the `+75` `25500 CE` and `+75` `23500 PE` wings first computes `M_before = ₹1,08,819.75`, `M_after = ₹1,47,009.00`, `M_delta = +₹38,189.25`, breaching `₹1,20,000.00` -> hard rejected before dispatch!
3. **Inter-Month Futures Calendar Spread Example:** Holding `+75` NIFTY Near-Month Fut (`expiry_tier = 1`, `delta = +75`) and `-75` NIFTY Next-Month Fut (`expiry_tier = 2`, `delta = -75`) cancels Scanning Risk to near `₹0`, charges `InterMonthSpread = 75 * spread_rate(1, 2)` (e.g., `75 × ₹175 = ₹13,125.00`), and applies **`1/3` Exposure Margin** on the matched legs (`200 bps / 3` on one leg = `₹12,250.00` instead of `₹73,500.00`). **Expiry-Day Override (`ADR-C03-05`):** On expiry day, calendar-spread margin relief is strictly **`₹0` (`calendar_relief_paise = 0`)** for **BOTH** index and single-stock derivatives alongside `+2%` extra ELM on all short options.

---

## 2. Dual-Source SPAN Acquisition, Broker Calibration & 50:50 Collateral Workflow

### 2.1 Dual-Source SPAN Acquisition & Failsafe Fallback Pipeline
```mermaid
flowchart TB
  subgraph SRC["Primary Exchange SPAN Feed (C11 / C13)"]
    EX["NCL / ICCL / MCXCCL .spn ZIP\n(BEGIN_DAY 08:30 | INTRA_1..5 | EOD)"] --> HASH["SHA-256 Verify &\nXML Parse -> Arc SpanSnapshot"]
    HASH -->|"Valid Today"| HOT["Publish tf.risk.span.updated\n(C09 Hot-Reload Zero Restart)"]
    HASH -->|"Download Failed (<= 2 Trading Days Stale)"| FB1["Load Prior Day SpanSnapshot\n+15% (1500 bps) Buffer + C12 P1"]
    HASH -->|"Stale > 2 Trading Days"| FB2["Hard Block All New F&O Entries\n(StaleSpanParameters) + C12 P0"]
  end

  subgraph DUAL["Live Dual-Truth Reconciliation (15s Broker Sync)"]
    HOT --> LOC["Local C03 16-Scenario SPAN\n(< 100 us per 100 legs)"]
    FB1 --> LOC
    BRK["3-Broker REST margins() (15s)\n+ Live Funds, Positions & Holdings Sync"] --> ANOM{"Jump > 50%\nwith 0 Fills?"}
    ANOM -->|"Yes"| DISC["Discard Glitch Reading\nRetain Prior + Alert P1 on 3x"]
    ANOM -->|"No"| MAXM["Dual-Truth Floor:\neffective_used = max(local, broker)"]
    LOC --> MAXM
    MAXM --> DRFT{"Drift > 5%\n(500 bps)?"}
    DRFT -->|"Yes"| P2["Emit C12 P2 SpanDriftAlert\nTrust Higher Conservative Margin"]
    DRFT -->|"No"| GATE["5-Level Pre-Trade Gate (< 20 us)\n+ SEBI 50:50 Cash-Collateral Check"]
  end

  classDef data fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef kern fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef synth fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef risk fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class EX,BRK data
  class HASH,LOC neutral
  class FB1,ANOM,DRFT,P2 warn
  class FB2,DISC risk
  class HOT,MAXM synth
  class GATE kern
```

### 2.2 SEBI 50:50 Cash-Collateral Worked Proof & 4-Snapshot Peak-Margin Slabs
**Worked 50:50 Example:** Suppose an account holds `cash_available = ₹4,00,000` (`40_000_000 p`), `pledged_collateral = ₹6,00,000` (`60_000_000 p`), and `overnight_margin = ₹9,00,000` (`90_000_000 p`):
- `effective_collateral = min(60_000_000, 40_000_000) = 40_000_000 p` (`₹4,00,000`; excess `₹2,00,000` pledged shares cannot fund F&O margin).
- `total_usable_margin = 40_000_000 + 40_000_000 = 80_000_000 p` (`₹8,00,000`).
- `required_cash_half = (90_000_000 + 1) / 2 = 45_000_000 p` (`₹4,50,000`).
- `cash_shortfall = max(0, 45_000_000 - 40_000_000) = 5_000_000 p` (`₹50,000`), `cash_ratio_bps = 4444` (`44.44% < 50%`).
- Daily delayed-payment interest warning (`1800 bps` = `18% p.a.`): `(5_000_000 * 1800) / (10_000 * 365) = 2_465 p` (`₹24.65/day`). New margin-deficient entries block immediately (`CashCollateralRatioBreach`; note: automated execution is pure intraday `MIS` with zero automated `NRML` carry under `ARCH-14`).
- **Upfront Option Buy Cash Rule:** Buying options costing `₹4,20,000` premium when `cash_available = ₹4,00,000` rejects with `InsufficientCashForOptionBuy` even when `total_usable_margin = ₹8,00,000`.

### 2.3 Three-Broker Live Margin API Field Mapping (`PRE-C03-02` & `LiveBrokerAccountState`)
> **Zero Assumed Live Capital:** Every broker poll populates `LiveBrokerAccountState` (`available_cash_paise`, `collateral_margin_paise`, `utilized_margin_paise`, `free_margin_paise`, `live_positions[]`, `live_holdings[]`, `fetched_at_ns`) on boot (`08:45 IST`), every `15 s` (`TTL <= 30 s`), and synchronously (`<= 5 s` freshness) before EVERY `OrderIntent::Opening`/`ScaleIn`. State older than `> 30 s` fails closed with **`BlockReason::StaleBrokerCapital`**. Static `deployable_capital_paise` is excluded from live decisioning.

| Broker (`BrokerId`) | Segment Lock | Live Margin Endpoint | Cash Available Field | Pledged Collateral Field | `splits_cash_collateral` | Anomaly / Fallback Behavior |
|---|---|---|---|---|---|---|
| **Dhan (`1`)** | NSE/BSE F&O (`NFO`/`BFO`) | `GET /v2/fundlimit` | `availabelBalance` (exact Dhan key spelling) | `collateralAmount` | `true` | Enforce `max(local, utilizedAmount)` |
| **Zerodha (`2`)** | NSE/BSE Cash (`EQ`) | `GET /user/margins/equity` | `available.live_balance` | `available.collateral` | `true` | Also fetch `live_holdings[]` for CNC short-delivery guard |
| **Fyers (`3`)** | MCX Commodities (`COM`) | `GET /api/v3/funds` | `Clear Balance` | `Collaterals` | `true` | Reconcile utilized margin & MCX positions every `15 s` |

### 2.4 Worked `7×3` Spot×IV Black-76 Stress Matrix & 5-Level Gate Reference
Using the exact same `NIFTY` Iron Condor vs Naked Strangle positions from Section 1.3 (`Spot = ₹24,500`, `T = 7/365`, `r = 6.80%`), `crates/tf-rms/src/stress.rs` evaluates all 21 cells (`[-1000, -500, -200, 0, +200, +500, +1000]` bps Spot × `[-2000, 0, +2000]` bps relative IV) in exact `Paise(i64)`:

| Spot Shock (`bps` / Futures) | Condor IV `-20%` (`₹`) | Condor IV `0%` (`₹`) | Condor IV `+20%` (`₹`) | Strangle IV `-20%` (`₹`) | Strangle IV `0%` (`₹`) | Strangle IV `+20%` (`₹`) |
|---|---|---|---|---|---|---|
| **`-1000 bps` (`22,050`)** | `-32,024.25` | `-31,995.75` | `-31,872.00` | `-1,39,797.75` | `-1,39,797.75` | `-1,39,803.75` |
| **`-500 bps` (`23,275`)** | `-26,397.75` | `-24,397.50` | `-22,742.25` | `-48,491.25` | `-49,350.00` | `-50,661.75` |
| **`-200 bps` (`24,010`)** | `-4,640.25` | `-6,035.25` | `-7,275.75` | `-5,726.25` | `-9,004.50` | `-12,555.75` |
| **`0 bps` (`24,500`)** | `+2,555.25` | `0.00` | `-2,585.25` | `+3,213.00` | `0.00` | `-3,945.75` |
| **`+200 bps` (`24,990`)** | `-4,484.25` | `-6,153.75` | `-7,692.00` | `-5,050.50` | `-8,301.75` | `-11,923.50` |
| **`+500 bps` (`25,725`)** | `-26,959.50` | `-25,075.50` | `-23,537.25` | `-48,419.25` | `-49,192.50` | `-50,430.75` |
| **`+1000 bps` (`26,950`)** | **`-32,025.00` (WORST)** | `-31,998.00` | `-31,884.75` | `-1,39,797.75` | `-1,39,797.75` | **`-1,39,805.25` (WORST)** |

- **Tail-Risk Gate Proof (`RiskRejectCode::TailStressLimitExceeded`):** Under `profile.max_tail_stress_loss_paise = 5_000_000` (`₹50,000`), the Naked Strangle (`-worst_case = ₹1,39,805.25`) is hard-rejected, whereas adding the `25500 CE` and `23500 PE` wings caps worst-case loss to **`₹32,025.00`** (**`77.09%` tail-risk reduction**), passing cleanly.

| Gate Level | Checks Executed (Sequential `< 20 µs` Total) | Exact `RiskRejectCode` Values Triggered |
|---|---|---|
| **Level 1: Global Portfolio** | Global margin util %, global daily MTM loss, global `7×3` `worst_case_paise`, `SpanSnapshot` freshness (`<= 2` days) | `InsufficientMargin (201)`, `TailStressLimitExceeded (301)`, `EscalationEntryBlocked (402)`, `StaleSpanParameters (501)` |
| **Level 2: Broker Account** | `max(local, broker)` SPAN, SEBI 50:50 cash ratio, upfront long-option cash rule, hedge-close guard | `InsufficientMargin (201)`, `InsufficientCashForOptionBuy (202)`, `CashCollateralRatioBreach (203)`, `HedgeCloseViolatesMargin (204)` |
| **Level 3: Strategy Profile** | Strategy margin cap, allowed direction policy (`LONG_ONLY`, `HEDGED_SPREAD_ONLY`, `NAKED_SHORT_ALLOWED`, `LONG_SHORT_PAIR`) | `InsufficientMargin (201)`, `ProfileDirectionForbidden (401)` |
| **Level 4: Underlying** | C10 MWPL F&O ban list (blocks `Opening`/`ScaleIn`; allows `RiskReducing`/`EmergencyFlatten`), physical delivery ramp, per-underlying Delta/Vega/Gamma caps | `FnoBanNewEntryBlocked (101)`, `PhysicalDeliveryBlocked (102)`, `GreeksCapExceeded (302)` |
| **Level 5: Single Order** | C10 lot multiple, raw `freeze_qty`, tiered fat-finger price collar (`300 / 1500 / 3000 bps`), max single-order notional, C10 fee schedule presence | `FatFingerPriceCollar (103)`, `ExceedsFreezeQty (104)`, `MissingFeeSchedule (502)` |

### 2.5 Intraday Escalation Hysteresis Matrix & C18 Dossier Fitness Contract
To prevent alert flapping when intraday margin oscillates around `75%` or `90%`, `escalation.rs` enforces strict dead-band hysteresis (`700 bps` clear margin on `Warning`, `800 bps` + human ack on `EntryBlocked`):

| Transition | Exact Trigger Predicate | `OrderIntent` Allowed After Transition | Automated Side Effect |
|---|---|---|---|
| `Normal -> Warning` | `util_bps >= 7500` OR `loss_pct >= 70` OR `cash_shortfall > 0` | All `4` intents (subject to 5-level gate) | Emit `tf.risk.events` WARN + C12 `P1` alert |
| `Warning -> Normal` | `util_bps <= 6800` AND `loss_pct <= 60` AND `cash_shortfall == 0` | All `4` intents | Clear warning banner; log recovery event |
| `Warning -> EntryBlocked` | `util_bps >= 9000` OR `loss_pct >= 85` OR `tail_stress > cap` | **`RiskReducing` & `EmergencyFlatten` ONLY** (`Opening`/`ScaleIn` -> `402`) | Block margin-increasing legs; emit C12 `P1` |
| `EntryBlocked -> Warning` | `util_bps <= 8200` AND `loss_pct <= 78` AND `operator_ack` | All `4` intents (under `Warning`) | Audited operator unlock via `app-audit` |
| `EntryBlocked -> AutoFlatten` | `util_bps >= 9800` OR `loss_pct >= 100` OR `delivery_cutoff` | **`EmergencyFlatten` ONLY** | Non-bypassable [C19](../components/C19_failsafe_kill_switch.md) `FLATTEN_ALL` (Short Options -> Fut/EQ -> Long Hedges) + C12 `P0` |

**C18 Promotion Dossier Fitness Check (`POST /api/v1/rms/what-if/margin`):** Before [C18](../components/C18_lifecycle_broker_approval_gates.md) opens a Promotion Dossier or signs a 283-byte `TRUEFILL-CERT-V1` certificate, C03 runs an exact what-if simulation returning `DossierFitnessReport`:
- `broker_cash_headroom_pct_bps = ((cash_available_after - required_cash_half_after) * 10_000) / max(1, cash_available_before)` MUST satisfy **`>= 2_000 bps` (`>= 20.00%`)**.
- `sebi_5050_compliant == true` AND `-stress_worst_case_paise <= profile.max_tail_stress_loss_paise` (verified across the `7×3` grid plus C18's `-5% spot / +40% IV` dossier check).

**SEBI 4-Snapshot Intraday Peak-Margin Penalty Slabs (Backtest `FR-C03-04`):**
| Shortfall Condition (`peak_k - available_margin_k > 0`) | Penalty Rate | Backtest Accounting (`rms.sim.deduct_peak_penalty = true`) |
|---|---|---|
| `shortfall < ₹1,00,000` (`10_000_000 p`) AND `< 10%` of required margin | `50 bps` (`0.5%`) | Deduct `round_bps(shortfall, 50)` + `18%` GST from backtest cash |
| `shortfall >= ₹1,00,000` OR `>= 10%` of required margin | `100 bps` (`1.0%`) | Deduct `round_bps(shortfall, 100)` + `18%` GST |
| `> 3` consecutive trading days OR `> 5` instances in calendar month | `500 bps` (`5.0%`) | Deduct `round_bps(shortfall, 500)` + `18%` GST + tearsheet breach flag |

---

## 3. Complete Indian Statutory Charge Tables (`2021–2026` incl. Budget 2026) & `i128 -> Paise(i64)` Proofs

### 3.1 Master Statutory Rate Schedule Across All 6 Segments (Current Budget 2026 & Historical `2021–2026`)
All rates live bi-temporally in [C10](../components/C10_bitemporal_market_rules_ledger.md) `bitemporal_fee_schedules` in `rate_1e8: i64` (`1.0% = 1_000_000`, `1 bp = 10_000`, `1 ppm = 100`), matching `FR-C03-08`, `RFC-C03-03`, and `FR-C10-04` verbatim (automated entries strictly use `MIS` via `IntradayMisOrder`; `NRML`/`CNC`/`MTF`/`BTST` remain disabled for automated trading):

| Segment & Era (`effective_from .. effective_to`) | Side & Tax Base | STT / CTT (`rate_1e8` / `%`) | Exch Txn True-to-Label (`rate_1e8` / `%`) | SEBI Fee (`rate_1e8`) | IPFT (`rate_1e8`) | Stamp Duty (BUY ONLY) | GST `18%` Taxable Base |
|---|---|---|---|---|---|---|---|
| **1. EQ Delivery (`CNC`, read-only/manual recon)** | Both on Turnover | `100_000` (`0.100%`) | NSE `2_970` (`0.00297%`) / BSE `3_750` (`0.00375%`) | `100` (`1 ppm`) | NSE `100` / BSE `0` | `15_000` (`0.015%`) | `Brok + Exch + SEBI + IPFT` |
| **2. EQ Intraday (`MIS`)** | STT Sell; Stamp Buy; Rest Both | `25_000` (`0.025%` Sell) | NSE `2_970` / BSE `3_750` | `100` (`1 ppm`) | NSE `100` / BSE `0` | `3_000` (`0.003%`) | `Brok + Exch + SEBI + IPFT` |
| **3a. Equity Futures (`NFO/BFO`) — Budget 2026 (`>= 2026-04-01`)** | STT Sell; Stamp Buy; Rest Both | **`50_000` (`0.050%` Sell)** | NSE `1_730` (`0.00173%`) / BSE `0` | `100` (`1 ppm`) | NSE `100` / BSE `0` | `2_000` (`0.002%`) | `Brok + Exch + SEBI + IPFT` |
| **3b. Equity Futures — Budget 2024 (`2024-10-01 .. 2026-03-31`)** | STT Sell; Rest Both | `20_000` (`0.020%` Sell) | NSE `1_730` (`0.00173%`) / BSE `0` | `100` (`1 ppm`) | NSE `100` / BSE `0` | `2_000` (`0.002%`) | `Brok + Exch + SEBI + IPFT` |
| **3c. Equity Futures — Finance Act 2023 (`2023-04-01 .. 2024-09-30`)** | STT Sell; Rest Both | **`12_500` (`0.0125%` Sell)** | Legacy C10 NSE/BSE slab row | `100` (`1 ppm`) | NSE `100` / BSE `0` | `2_000` (`0.002%`) | `Brok + Exch + SEBI + IPFT` |
| **3d. Equity Futures — Legacy (`2021-01-01 .. 2023-03-31`)** | STT Sell; Rest Both | `10_000` (`0.010%` Sell) | Legacy C10 NSE/BSE slab row | `100` (`1 ppm`) | NSE `100` / BSE `0` | `2_000` (`0.002%`) | `Brok + Exch + SEBI + IPFT` |
| **4a. Equity Options (`NFO/BFO`) — Budget 2026 (`>= 2026-04-01`)** | STT Sell Prem; Stamp Buy Prem | **`150_000` (`0.150%` Sell)** | NSE `35_030` (`0.03503%`) / BSE `32_500` (`0.03250%`) | `100` (`1 ppm`) | NSE `500` / BSE `0` | `3_000` (`0.003%`) | `Brok + Exch + SEBI + IPFT` |
| **4b. Equity Options — Budget 2024 (`2024-10-01 .. 2026-03-31`)** | STT Sell Prem; Stamp Buy Prem | `100_000` (`0.100%` Sell) | NSE `35_030` (`0.03503%`) / BSE `32_500` (`0.03250%`) | `100` (`1 ppm`) | NSE `500` / BSE `0` | `3_000` (`0.003%`) | `Brok + Exch + SEBI + IPFT` |
| **4c. Equity Options — Finance Act 2023 (`2023-04-01 .. 2024-09-30`)** | STT Sell Prem | **`62_500` (`0.0625%` Sell)** | Legacy C10 NSE/BSE slab row | `100` (`1 ppm`) | NSE `500` / BSE `0` | `3_000` (`0.003%`) | `Brok + Exch + SEBI + IPFT` |
| **4d. Equity Options — Legacy (`2021-01-01 .. 2023-03-31`)** | STT Sell Prem | `50_000` (`0.050%` Sell) | Legacy C10 NSE/BSE slab row | `100` (`1 ppm`) | NSE `500` / BSE `0` | `3_000` (`0.003%`) | `Brok + Exch + SEBI + IPFT` |
| **5a. ITM Option Exercise (`>= 2019-09-01`)** | Buyer Exercised on **Intrinsic Value** | **`125_000` (`0.125%`)** | `0` (settlement exercise) | `0` | `0` | `0` | `₹0` (STT exempt from GST) |
| **5b. ITM Option Exercise (`< 2019-09-01` Trap)** | Buyer Exercised on **`CONTRACT_VALUE`** (`qty * settle`) | **`125_000` (`0.125%`)** | `0` | `0` | `0` | `0` | `₹0` (C10 `stt_exercise_base = CONTRACT_VALUE`) |
| **6a. MCX Non-Agri Futures (`COMM`)** | CTT Sell; Stamp Buy | **`10_000` (`0.010%` Sell)** | **`2_100` (`₹2.10/L`, `0.00210%`)** | `100` (`1 ppm`) | `0` | `2_000` (`0.002%`) | `Brok + Exch + SEBI` |
| **6b. MCX Non-Agri Options (`COMM`)** | CTT Sell Prem / Exercise Buy | **`50_000` (`0.050%` Sell) / `10_000` (`0.010%` Exer)** | **`41_800` (`₹41.80/L`, `0.04180%`)** | `100` (`1 ppm`) | `0` | `3_000` (`0.003%`) | `Brok + Exch + SEBI` |
| **6c. MCX Agri Futures (`COMM`)** | CTT `0%`; Stamp Buy | `0` (`0.000%`) | Group B C10 row | `5` (`0.05 ppm`) | `0` | `2_000` (`0.002%`) | `Brok + Exch + SEBI` |
| **7. Virtual Netting (`is_virtual_netting=true`)** | Internal C02 STP transfer | **`0`** | **`0`** | **`0`** | **`0`** | **`0`** | **`ChargeBreakdown::ZERO` (`₹0`, C21 excluded)** |

### 3.1a Exact Pure Intraday (`MIS`) Short Margin Overrides (`short_margin_audit_logs`, `m0024`)
- **Cash EQ Short (`Zerodha MIS`):** `margin = max(VaR + ELM, 20%)` (`<= 5×` SEBI Peak Margin), broker-approved MIS-shortable non-PCA/T2T/ASM/GSM stocks only, hard flat `15:05–15:10 IST` (avoids `~20%` NSE short-delivery auction penalty).
- **F&O Short Fut/Opt (`Dhan MIS`):** `100% SPAN + ELM` upfront (zero intraday discount), **`+2%` extra ELM on all short options on expiry day**, **zero calendar-spread margin relief on expiry day** for **BOTH** index and single-stock derivatives (`calendar_relief_paise = 0`), `50:50` cash/collateral check, mandatory **Hedge-Leg-First** sequencing, `enforced_margin = max(local_span_elm, live_dhan_api)`.
- **MCX Commodity Short (`Fyers MIS`):** `100% SPAN + ELM + Delivery Tender Period Margins` (`~9–10%` Bullion `GOLDM/SILVERM`, `~25–33%` Energy `CRUDEOILM/NATURALGAS`), zero tender-period contracts (`>= 5` trading days prior), `enforced_margin = max(local_span_tender, fyers_margin_api)`.

### 3.2 Exact `i128 -> Paise(i64)` Arithmetic & Half-Up Rounding Proofs
Every fee computation runs in exact 128-bit integer arithmetic (`crates/tf-rms/src/charges.rs`) with half-up rounding `half_up(num, den) = (num + den / 2) / den` (`turnover_paise = (qty as i128 * fill_price.0 as i128 + 50) / 100`):

#### 3.2.1 Proof A — NSE Options SELL Across 3 Partial Fills (Flat-₹20 Brokerage Allocation)
**Order:** 1 `broker_order_id`, SELL `300` qty NIFTY CE @ `₹142.50` (`Price = 1_425_000`) on `2026-06-15` (**post-`2026-04-01` Budget 2026 `0.15%` option sell STT**), executed in 3 partial fills (`75`, `150`, `75`). Flat broker plan: `₹20` (`2_000 p`) charged strictly on Fill 1 (`0 p` on Fills 2 & 3).

| Fill (`qty`) | `turnover_p` | `brok_p` | `stt_p` (`150_000/1e8`) | `exch_p` (`35_030/1e8`) | `sebi_p` (`100/1e8`) | `ipft_p` (`500/1e8`) | `stamp_p` | `gst_base_p` | `gst_p` (`18%`) | **`total_p`** |
|---|---|---|---|---|---|---|---|---|---|---|
| Fill 1 (`75`) | `1,068,750` | **`2,000`** | `1,603` | `374` | `1` | `5` | `0` | `2,380` | `428` | **`4,411 p`** (`₹44.11`) |
| Fill 2 (`150`) | `2,137,500` | **`0`** | `3,206` | `749` | `2` | `11` | `0` | `762` | `137` | **`4,105 p`** (`₹41.05`) |
| Fill 3 (`75`) | `1,068,750` | **`0`** | `1,603` | `374` | `1` | `5` | `0` | `380` | `68` | **`2,051 p`** (`₹20.51`) |
| **Order Sum** | **`4,275,000`** | **`2,000`** | **`6,412`** | **`1,497`** | **`4`** | **`21`** | **`0`** | **`3,522`** | **`633`** | **`10,567 p`** (`₹105.67`) |

- **GST Verification:** `gst_base = 2000 + 1497 + 4 + 21 = 3522 p` (STT `6412 p` legally excluded); `(3522 * 1800 + 5000) / 10_000 = 634 p` vs sum of per-fill rounded GSTs `633 p` (`1 paisa` delta, strictly inside `±5 paise` SLA `NFR-C03-05`).
- **EOD Statutory Nearest-Rupee STT Reconciliation (`C21`):** `((6_412 + 50) / 100) * 100 = 6_400 p` (`₹64.00`, statutory rupee rounding matches NSE contract note). Note: the prior Budget 2024 window (`2024-10-01 .. 2026-03-31`) yields `stt_p = 4_276 p`, `total_p = 8_431 p`. Naive per-fill flat brokerage would have mischarged `₹60.00 + ₹10.80 GST` (`+₹47.20` error!).

#### 3.2.2 Proof B — ITM Option Exercise `0.125%` Trap (Post-2019 vs Pre-2019)
- **Case 1 (Shallow ITM `24500 CE`, `75` qty, Settlement `₹24,502.00`, Intrinsic = `₹2.00`):**
  - Post-`2019-09-01` (`INTRINSIC_VALUE`): `intr_turn = 75 × ₹2.00 = 15_000 p` (`₹150.00`) -> `STT = half_up(15_000 * 125_000, 1e8) = 19 p` (`₹0.19`).
  - Pre-`2019-09-01` (`CONTRACT_VALUE`): `contract_turn = 75 × ₹24,502.00 = 183_765_000 p` (`₹18,37,650.00`) -> **`STT = half_up(183_765_000 * 125_000, 1e8) = 229_706 p` (`₹2,297.06` tax on a `₹150.00` payoff!)**.
- **Case 2 (Deep ITM `24000 CE`, `75` qty, Settlement `₹24,502.00`, Intrinsic = `₹502.00`):**
  - Post-2019 Exercise STT (`0.125%`): `half_up(3_765_000 * 125_000, 1e8) = 4_706 p` (`₹47.06`) vs closing in market before automated expiry flat `15:00–15:05 IST` (backstop `15:25 IST` for residual/manual lots): under Budget 2024 (`2024-10-01 .. 2026-03-31`) `0.10%` sell STT = `3_765 p` (`₹37.65`, saving `25%` STT); post-`2026-04-01` Budget 2026 sell STT is **`0.15%` of option premium**, and early flat avoids physical delivery risk on stock options and CAS/auto-square-off windows.

#### 3.2.3 Proof C — EQ Delivery (`CNC`) Buy & MCX Non-Agri Crude Oil Futures Sell
- **EQ Delivery (`CNC`) BUY `100` RELIANCE @ `₹2,500.00` (`turnover = 25_000_000 p` = `₹2,50,000`, `₹0` CNC brokerage plan):**
  - `stt = 25_000 p` (`₹250.00`), `exch = 743 p` (`₹7.43`), `sebi = 25 p`, `ipft = 25 p`, `stamp = 3_750 p` (`₹37.50`), `gst_base = 0 + 743 + 25 + 25 = 793 p` -> `gst = 143 p` (`₹1.43`), **`total = 29_686 p` (`₹296.86`)**. Note: under Indian Sec 36(1)(xv) ([C21](../components/C21_indian_itr_tax_accounting.md)), `stt = ₹250.00` is strictly disallowed as a Schedule CG deduction.
- **MCX Non-Agri `CRUDEOIL` Futures SELL `100` qty @ `₹6,200.00` (`turnover = 62_000_000 p` = `₹6,20,000`, `₹20` flat brokerage):**
  - `brok = 2_000 p`, `ctt = 6_200 p` (`₹62.00`), `exch = 1_302 p` (`₹13.02`), `sebi = 62 p`, `ipft = 0 p`, `stamp = 0 p`, `gst_base = 2000 + 1302 + 62 = 3_364 p` -> `gst = 606 p` (`₹6.06`), **`total = 10_170 p` (`₹101.70`)**.

#### 3.2.4 Deterministic `i128 -> Paise(i64)` Reference Kernel (`crates/tf-rms/src/charges.rs`)
```rust
#[inline]
fn half_up_div(num: i128, den: i128) -> i64 {
    debug_assert!(num >= 0 && den > 0);
    ((num + (den / 2)) / den) as i64
}

pub fn compute_fill_charges(fill: &FillInput, sched: &FeeScheduleRow, is_first_fill_of_order: bool) -> ChargeBreakdown {
    if fill.is_virtual_netting { return ChargeBreakdown::ZERO; } // SEBI STP internal transfer: strictly ₹0
    let turn: i128 = ((fill.qty as i128) * (fill.fill_price.0 as i128) + 50) / 100;
    let brok = if is_first_fill_of_order {
        let pct_fee = half_up_div(turn * (sched.brokerage_rate_1e8 as i128), 100_000_000);
        sched.brokerage_flat_cap_paise.min(pct_fee)
    } else { 0 };
    let stt_base: i128 = if fill.is_option_exercise {
        match sched.stt_exercise_base {
            SttExerciseBase::IntrinsicValue => ((fill.qty as i128) * (fill.intrinsic_1e4 as i128) + 50) / 100,
            SttExerciseBase::ContractValue  => ((fill.qty as i128) * (fill.settle_price_1e4 as i128) + 50) / 100,
        }
    } else { turn };
    let stt   = half_up_div(stt_base * (sched.stt_ctt_rate_1e8 as i128), 100_000_000);
    let exch  = half_up_div(turn * (sched.exchange_txn_rate_1e8 as i128), 100_000_000);
    let sebi  = half_up_div(turn * (sched.sebi_rate_1e8 as i128), 100_000_000);
    let ipft  = half_up_div(turn * (sched.ipft_rate_1e8 as i128), 100_000_000);
    let stamp = if fill.side == Side::Buy { half_up_div(turn * (sched.stamp_rate_1e8 as i128), 100_000_000) } else { 0 };
    let gst_base = (brok as i128) + (exch as i128) + (sebi as i128) + (ipft as i128); // Excludes STT/CTT & Stamp
    let gst   = half_up_div(gst_base * 1_800, 10_000);
    ChargeBreakdown {
        brokerage_paise: Paise(brok), stt_ctt_paise: Paise(stt), exchange_txn_paise: Paise(exch),
        sebi_fee_paise: Paise(sebi), ipft_paise: Paise(ipft), stamp_duty_paise: Paise(stamp),
        gst_paise: Paise(gst), total_paise: Paise(brok + stt + exch + sebi + ipft + stamp + gst),
    }
}
```

---

## 4. Physical Delivery Margin Ramp (`T-4..T-0`) & MCX Tender Schedule (`T-5..T-2`)

### 4.1 Single-Stock F&O Physical Delivery Margin Ramp (`NSE` / `BSE`)
Applies to all physically settled single-stock futures and ITM or near-ATM options (`|strike - spot| / spot <= rms.phys_delivery.near_atm_band_bps`, default `200 bps = ±2%`). `DeliveryMargin = round_bps(abs(qty) * strike_or_spot_paise, ramp_bps)`.

| Expiry Countdown | Ramp Rate (`bps` / `%`) | New Entries Allowed? | Mandatory C03 / C07 / C12 Automated Action |
|---|---|---|---|
| **`T-4`** | `1_000 bps` (`10%`) | Allowed (with ramp added to `TotalMargin`) | [C07](../components/C07_position_management.md) mandatory stock F&O roll cutoff at **`T-4 14:00 IST`** (`STOCK_FNO_ROLL_CUTOFF_IST`) |
| **`T-3`** | `2_500 bps` (`25%`) | Allowed only if margin + 50:50 cash holds | Continuous near-ATM (`±2%`) strike surveillance enabled |
| **`T-2`** | `4_500 bps` (`45%`) | Restricted (high incremental delivery charge) | Emit C12 **`P1`** physical-delivery warning at **`T-2 09:30 IST`** |
| **`T-1`** | `7_000 bps` (`70%`) | Blocked for ITM / near-ATM stock options | Mandatory auto-square-off at **`T-1 14:30 IST`** (`rms.phys_delivery.autoclose_cutoff_ist`) |
| **`T-0` (Expiry)** | `10_000 bps` (`100%`) | **Hard Blocked** (`PhysicalDeliveryBlocked`) | Automated `MIS` hard flat `15:00–15:05 IST` + `15:00 IST` P0 / `15:25 IST` defensive backstop for residual/manual ITM options |

### 4.2 MCX Deliverable Commodity Tender-Period Margin Schedule (`T-5..T-2`)
Applies to MCX deliverable contracts (`GOLD`, `GOLDM`, `SILVER`, `CRUDEOIL`, `NATURALGAS`) sourced from C10 `MCX_TENDER_SCHEDULE` (`RFC-C03-01`):

| Tender Countdown | Progressive Tender Margin (`bps` / `%`) | New Entries Allowed? | Automated Guardrail Action |
|---|---|---|---|
| **`T-5`** | `2_500 bps` (`25%`) | **Blocked** (`PhysicalDeliveryBlocked`) | Block all new entries on expiring tender contract; emit C12 `P2` roll notice |
| **`T-4`** | `5_000 bps` (`50%`) | Blocked | Emit C12 `P1` warning; add `50%` tender margin to `DeliveryMargin` |
| **`T-3`** | `7_500 bps` (`75%`) | Blocked | Escalate C12 `P1` reminder for any remaining open lots |
| **`T-2`** | `10_000 bps` (`100%`) | Blocked | Mandatory auto-square-off at **`T-2 21:00 IST`** (`autoclose_ist`) prior to physical warehouse tender allocation |

```mermaid
flowchart LR
  subgraph STK["NSE / BSE Single-Stock F&O Physical Delivery Ramp"]
    S4["T-4: 10% (1000 bps)\nPosition Roll Cutoff 14:00 IST"] --> S3["T-3: 25% (2500 bps)\nNear-ATM +-2% Watch"]
    S3 --> S2["T-2: 45% (4500 bps)\nAlert P1 Warning 09:30 IST"]
    S2 --> S1["T-1: 70% (7000 bps)\nAuto-SqOff 14:30 IST"]
    S1 --> S0["T-0: 100% (10000 bps)\nHard Block + 15:00-15:05 Flat (15:25 Backstop)"]
  end

  subgraph MCX["MCX Deliverable Commodity Tender Schedule (RFC-C03-01)"]
    M5["T-5: 25% (2500 bps)\nBlock New Entries"] --> M4["T-4: 50% (5000 bps)\nAlert P1 Warning"]
    M4 --> M3["T-3: 75% (7500 bps)\nEscalate Open Lots"]
    M3 --> M2["T-2: 100% (10000 bps)\nAuto-SqOff 21:00 IST"]
  end

  classDef data fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef kern fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef synth fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef risk fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class S4,M5 data
  class S3,M4 neutral
  class S2,M3 warn
  class S1 synth
  class S0,M2 risk
```

---

## 5. Verification Checklist

- [ ] Unit tests reproduce the exact 16-scenario Strangle (`₹1,47,009.00`) vs Iron Condor (`₹1,08,819.75`, `-51.95%` SPAN) table and assert `HedgeCloseViolatesMargin` when closing long wings first.
- [ ] Golden contract-note tests assert exact `Paise(i64)` match (`<= ±5 paise`) on Proofs A (Budget 2026 `10_567 p` / Budget 2024 `8_431 p`), B (`19 p` vs `229_706 p`), C (`29_686 p` EQ CNC, `10_170 p` MCX), and `ChargeBreakdown::ZERO` for `is_virtual_netting = true`.
- [ ] Calendar tests verify exact `T-4..T-0` NSE/BSE physical delivery ramp and `T-5..T-2` MCX tender schedule cutoffs.

---

## 6. Traversal

- **Parent Spec:** [C03 — Enterprise Indian RMS, SPAN Margin & Charges Engine](../components/C03_indian_rms_span_charges.md)
- **Implementation Plans & Beads:** [P2 — C02 OMS, C03 RMS & C16 Policy](../../implementation_plan/phase2/P2_f2_f3_c03_rms_and_c16_policy.md) (`tf-p2-f2`) | [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Previous Sub-Spec:** [C02 Sub-Spec — OMS FSM, L5 Simulator & STP Proofs](C02_oms_fsm_l5_simulator_and_stp_proofs.md) | **Next Sub-Spec:** [C04 Sub-Spec — Causal Features, IR & Gauntlet Math](C04_causal_features_ir_and_gauntlet_math.md)
- **Cross-Cutting Pillars:** [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Home:** [README.md](../../README.md) | **Architecture:** [ARCHITECTURE.md](../../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../../adr/ADR_RFC_INDEX.md)
- **Connected Specs:** [C01 Broker Gateway](../components/C01_broker_gateway_market_data.md) | [C02 OMS](../components/C02_oms_l5_simulator.md) | [C07 Position Mgmt](../components/C07_position_management.md) | [C09 Kernel](../components/C09_unified_deterministic_kernel.md) | [C10 Market Rules](../components/C10_bitemporal_market_rules_ledger.md) | [C16 Constraints](../components/C16_user_constraints_policy_engine.md) | [C18 Gates](../components/C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](../components/C19_failsafe_kill_switch.md) | [C21 Tax Engine](../components/C21_indian_itr_tax_accounting.md)
