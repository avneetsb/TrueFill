# C03 / C16 Sub-Spec — 08:45 IST Pre-Market Risk Derivation, Pure Intraday MIS Short Margins, Top-20 Conviction Allocator & Rate-Limit Parity

[Home](../../README.md) | [Architecture](../../ARCHITECTURE.md) | [Lifecycle](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | [Glossary](../../GLOSSARY.md) | [ADRs & RFCs](../../adr/ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Sub-Spec ID** | `SUB-C03-C16-PREMARKET-MIS-TOP20` |
| **Parent Specifications** | [C03 — Enterprise Indian RMS, SPAN Margin & Charges Engine](../components/C03_indian_rms_span_charges.md) \| [C16 — User-Defined Constraints & Policy Engine](../components/C16_user_constraints_policy_engine.md) |
| **Coupled Execution Specs** | [C02 — TrueFill OMS & L5 Simulator](../components/C02_oms_l5_simulator.md) \| [C09 — Unified Deterministic Kernel](../components/C09_unified_deterministic_kernel.md) \| [C19 — Fail-Safe Kill Switch](../components/C19_failsafe_kill_switch.md) \| [C20 — Chaos Harness](../components/C20_chaos_verification_harness.md) |
| **SeaORM Migration** | `m0024_tf_premarket_risk_mis_short_top20_and_ratelimits.rs` (`premarket_broker_risk_plans`, `short_margin_audit_logs`, `broker_conviction_rankings`, `rate_limit_simulation_profiles`, `rate_limit_audit_snapshots`; `18` migrations `m0007..m0024`, `120` unique tables) |
| **Architecture & Race IDs** | `ARCH-14` (compile-time `IntradayMisOrder` typestate + zero-CAS contiguous-window guard), `RACE-25` (`08:45 IST` pre-market per-broker risk fetch barrier), `RACE-26` (single-threaded C09 Top-20 decreasing-conviction reservation) |
| **Governing Decisions** | Implements `ADR-C02-06`, `ADR-C03-05`, `RFC-C03-03`, `ADR-C16-05` (supersedes `ADR-C16-04`), and `RFC-C16-03` |
| **Target Crates** | `crates/tf-core`, `crates/tf-rms`, `crates/tf-constraints`, `crates/tf-oms`, `crates/tf-kernel`, `crates/arch-tests` |
| **Profitability Pillars** | Primary: **(C) Capital Survival & Tail Protection** \| Secondary: **(B) Execution, Cost & Tax Leakage Reduction** & **(A) Strategy Edge & Conviction Selectivity** ([Solo PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Verification Gates** | Chaos Drills `D19` & `D20` (`20/20` drills `D01..D20`), `ARCH-01..ARCH-14`, `0` automated `NRML`/`CNC`/`BTST` orders, `0` CAS-window entries, `0`-paise post-Budget-2026 cost parity |

---

## 1. Purpose, Scope & Governing Principles

### 1.1 Plain-English Mission
This sub-specification defines TrueFill's **strictly intraday, zero-overnight, high-conviction multi-broker risk and allocation architecture** across all three segment-locked Indian brokers:
- **Zerodha (`BrokerId = 2`)** — NSE/BSE Cash Equity (`EQ`, intraday `MIS` long & short)
- **Dhan (`BrokerId = 1`)** — NSE/BSE Derivatives (`NFO`/`BFO`, intraday `MIS` futures & options)
- **Fyers (`BrokerId = 3`)** — MCX Commodities (`COMM`, intraday `MIS` futures & options)

Six non-negotiable rules govern every trading day across **Backtest, ML Training (`C05`), Paper, and Live**:
1. **`08:45:00 IST` Independent Per-Broker Risk Derivation (`RACE-25`):** Never assume static capital. Fetch live cash, pledged collateral, and utilized margin independently from Zerodha, Dhan, and Fyers every morning; derive an immutable daily risk envelope per broker (`premarket_broker_risk_plans`). If **any** broker's fetch fails, fail closed (`0` live entries across the platform until reconciled).
2. **100% Pure Intraday (`MIS`) Mandate (`ARCH-14`):** Zero automated `NRML`, `CNC`, `MTF`, `BTST`, or overnight carry positions. Enforced at **compile time** by the Rust typestate `IntradayMisOrder` (`product_type = 'MIS'`).
3. **Exact SEBI + Broker Short Margin Proofs (`short_margin_audit_logs`):** Full cash-EQ `max(VaR + ELM, 20%)`, full F&O `100% SPAN + ELM` with **+2% extra expiry-day ELM on short options** and **zero expiry-day calendar-spread margin relief** for **both** index and single-stock derivatives, mandatory **Hedge-Leg-First** sequencing, and MCX `100% SPAN + ELM + Tender Margin` with zero tender-period entries.
4. **Top-20 Ranked Conviction Allocator (`RACE-26`, superseding `ADR-C16-04`):** Replace the former `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` cap with **`MAX_CANDIDATE_IDEAS_PER_BROKER = 20`**, filtering strictly at `min_conviction_bps >= 7_500` (`75%`) and allocating sequentially in a single-threaded C09 pass in strict decreasing `conviction_bps` order under margin, daily-loss, correlation (`<= 0.65`), and rate-limit budgets.
5. **Unified Rate-Limit & OTR Simulation:** Enforce identical per-broker token buckets and SEBI `< 10 ord/s` / `OTR <= 35:1` hard (`<= 20:1` target) inside `C02`/`C09` backtests, `C05` ML training reward shaping, Paper, and Live.
6. **Zero Call Auction Sessions (CAS) & Contiguous Safe Windows:** Hard-block Pre-Open CAS, Special Pre-Open, Closing Auction Session (`15:30–15:45 IST`), Post-Close (`15:40–16:00 IST`), MCX Pre-Open, and `PCA`/`T2T`/`ASM`/`GSM` stocks — preempting broker auto-square-offs cleanly.

### 1.2 Explicit Out-of-Scope (Disabled for Automated Execution)
| Path / Product | Automated Status | Rationale |
|---|---|---|
| `NRML` overnight F&O / MCX carry | **DISABLED / OUT-OF-SCOPE** | Eliminates overnight gap-risk ruin, `50:50` overnight delayed-payment interest, and physical delivery assignment overnight. |
| `CNC` equity delivery / `BTST` / `MTF` | **DISABLED / OUT-OF-SCOPE** | Read-only visibility of pre-existing manual broker holdings stays permitted for reconciliation; `0` automated `CNC`/`BTST`/`MTF` orders may be constructed. |
| Broker auto-square-off reliance | **PROHIBITED** | TrueFill flattens strictly inside safe contiguous windows (`15:05–15:10 IST` EQ/F&O, `15:00–15:05 IST` expiry F&O, `22:55–23:00 IST` MCX) to avoid broker RMS penalties and `20%` short-delivery auction penalties. |
| Call Auction Sessions (`CAS`) & Special Pre-Open | **HARD-BLOCKED** | Non-contiguous auction price discovery causes erratic fill slippage, phantom L5 depth, and zero reliable intraday stop-loss protection. |

### 1.3 Verified Preconditions
| ID | Precondition | Verification Mechanism | Fail-Closed Behavior |
|---|---|---|---|
| `PRE-SUB-PM-01` | All 3 live brokers return HTTP `200` valid funds/collateral/margin payload at `08:45:00 IST` (`<= 30 s` retry window) | `RACE-25` pre-market barrier writes `3` immutable rows to `premarket_broker_risk_plans` | **If ANY broker fetch fails:** `trading_armed = false`, `0` live entries across all brokers, C12 `P0` alert (`PREMARKET_FUNDS_FETCH_FAIL`). |
| `PRE-SUB-PM-02` | `IntradayMisOrder` cannot be constructed with `NRML`, `CNC`, `MTF`, or `BTST` | Private `product_type` field + `ARCH-14` `syn 2.0` AST ban on raw order constructors outside `tf-oms::mis_typestate` | Compile error / CI `arch-tests` hard failure. |
| `PRE-SUB-PM-03` | Live C10 snapshot supplies non-PCA/T2T/ASM/GSM eligible lists, Zerodha MIS-shortable list, expiry flags, and MCX tender start dates | Checked at `08:45 IST` before building Top-20 universe and on every order | Missing eligibility metadata rejects the instrument fail-closed. |
| `PRE-SUB-PM-04` | Post-Budget-2026 fee schedule row (`effective_from = 2026-04-01`) exists in C10 `bitemporal_fee_schedules` | Startup fee schedule completeness check | Hard startup abort (`MissingFeeSchedule`); never assume `0` or stale STT. |

---

## 2. `08:45 IST` Pre-Market Per-Broker Risk Derivation (`premarket_broker_risk_plans`, `RACE-25`)

### 2.1 Exact Per-Broker Daily Risk Envelope Formula (All Integer `i128 -> Paise(i64)`)
At `08:45:00 IST` on every C10 trading day, `services/event-worker` (invoked by C11 Pre-Market DAG) independently queries each broker's authoritative funds, collateral, and utilized margin endpoints:
- **Zerodha (`2`):** `GET /user/margins/equity` (`available.live_balance`, `available.collateral`, `utilised.debits`)
- **Dhan (`1`):** `GET /v2/fundlimit` (`availabelBalance`, `collateralAmount`, `utilizedAmount`)
- **Fyers (`3`):** `GET /api/v3/funds` (`Clear Balance`, `Collaterals`, `Utilized Amount`)

For each broker $b \in \{\text{Zerodha}, \text{Dhan}, \text{Fyers}\}$, compute deterministically in `i128` -> `Paise(i64)`:
1. **`raw_equity_paise`**: `cash_available_paise + pledged_collateral_paise` (optionally clamped by `optional_max_deploy_cap_paise`).
2. **`effective_collateral_paise`**: `min(pledged_collateral_paise, cash_available_paise)` (strict SEBI `50:50` cash-to-collateral parity).
3. **`usable_5050_margin_paise`**: `cash_available_paise + effective_collateral_paise - preexisting_utilized_margin_paise` (floored at `0`).
4. **`mtm_shock_buffer_paise`** (default `1_500 bps` = **`15%`**):
   `mtm_shock_buffer_paise = half_up_div(usable_5050_margin_paise * 1_500, 10_000)`
5. **`allocatable_margin_paise`**:
   `allocatable_margin_paise = usable_5050_margin_paise - mtm_shock_buffer_paise` (`85%` of `usable_5050_margin_paise`; zero further margin may be reserved beyond this ceiling).
6. **`daily_max_loss_paise`** (`daily_max_loss_bps` % of **live broker equity**, default `200 bps` = `2.00%`, configurable `[50..500]` bps):
   `daily_max_loss_paise = half_up_div(raw_equity_paise * daily_max_loss_bps, 10_000)`
7. **`per_trade_risk_budget_paise`** (`per_trade_risk_bps` % of live broker equity, default `50 bps` = `0.50%`, clamped `<= daily_max_loss_paise / 2`):
   `per_trade_risk_budget_paise = min(half_up_div(raw_equity_paise * per_trade_risk_bps, 10_000), daily_max_loss_paise / 2)`
8. **`short_margin_haircut_bps`**: Broker-specific conservative short margin buffer (`Zerodha EQ`: `500 bps` = `5%` over `max(VaR+ELM, 20%)`; `Dhan F&O`: `200 bps` = `2%` baseline or `400 bps` on expiry day capturing the statutory `+2%` extra short-option ELM; `Fyers MCX`: `500 bps` = `5%` above `SPAN + ELM`).
9. **Immutability & Digest:** Persist with `UNIQUE (trading_date, broker_id)` and `snapshot_blake3` digest. Intraday funds top-ups do **not** widen `daily_max_loss_paise` or `allocatable_margin_paise` mid-session (anti-tilt safety); only live **losses/drawdowns** reduce remaining intraday headroom.

### 2.2 `RACE-25` Pre-Market Risk Derivation Sequence
```mermaid
sequenceDiagram
  autonumber
  participant C11 as C11 Pre-Market DAG (08:45 IST)
  participant C01 as C01 Broker Adapters
  participant Z as Zerodha EQ API
  participant D as Dhan F&O API
  participant F as Fyers MCX API
  participant DB as PG17 premarket_broker_risk_plans
  participant K as C09 Kernel (RACE-25 Barrier)
  participant C12 as C12 P0 Alerts

  C11->>C01: Trigger independent parallel funds fetch (timeout 30s)
  par Independent Per-Broker Live Fetches
    C01->>Z: GET /user/margins/equity
    Z-->>C01: cash, collateral, utilised
  and
    C01->>D: GET /v2/fundlimit
    D-->>C01: availabelBalance, collateralAmount, utilizedAmount
  and
    C01->>F: GET /api/v3/funds
    F-->>C01: Clear Balance, Collaterals, Utilized Amount
  end
  alt All 3 brokers succeeded & validated
    C11->>C11: Compute usable_5050, 15% mtm_shock_buffer, allocatable_margin, daily_max_loss, per_trade_risk_budget, short_margin_haircut
    C11->>DB: Atomic txn: INSERT 3 immutable rows + BLAKE3 snapshot_blake3
    C11->>K: Publish KernelEvent::PremarketRiskPlanLoaded (priority 4, WAL-journaled)
    K->>K: Unlock RACE-25 barrier (all 3 broker plans verified)
  else ANY broker fetch failed / timed out / invalid
    C11->>DB: Record FAILED barrier audit row (status = FETCH_FAILED)
    C11->>K: Latch RACE-25 fail-closed (0 live entries permitted)
    C11->>C12: Fire P0 PREMARKET_FUNDS_FETCH_FAIL naming exact broker
  end
```

---

## 3. 100% Pure Intraday (`MIS`) Mandate & `ARCH-14` Rust Typestate

### 3.1 Compile-Time `IntradayMisOrder` Typestate (`crates/tf-core/src/mis.rs`)
Raw `OrderRecord` construction with arbitrary `Product` enums is forbidden for outbound automated dispatch. Every automated entry, scale-in, hedge, and exit path across `tf-oms`, `tf-kernel`, and `tf-broker` adapters accepts **only** `IntradayMisOrder`:

```rust
/// Strictly pure intraday product proof (`ARCH-14`).
/// Field `product` is private and can ONLY equal `Product::Mis`.
/// Automated NRML / CNC / MTF / BTST / overnight order construction is unrepresentable.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IntradayMisOrder {
    product: Product,                 // Always Product::Mis; zero public constructor for other variants
    pub broker_id: BrokerId,          // Zerodha(2) EQ | Dhan(1) F&O | Fyers(3) MCX
    pub instrument_key: InstrumentKey,
    pub side: Side,
    pub intent: OrderIntent,          // Opening | ScaleIn | RiskReducing | EmergencyFlatten
    pub qty: u32,                     // qty > 0, qty % lot_size == 0
    pub limit_price: Price,           // Mandatory collared MPP limit (zero blind MARKET orders)
    pub session_window_tag: SessionWindowTag, // Verified contiguous non-CAS window
    pub client_order_id: [u8; 22],
    pub broker_tag: [u8; 18],
    pub conviction_bps: u16,          // >= 7_500 for Opening/ScaleIn; exempt for RiskReducing/EmergencyFlatten
    pub margin_audit_id: u128,        // Links exact short_margin_audit_logs row on SHORT legs
}

impl IntradayMisOrder {
    /// Only valid constructor for automated strategies & OMS primitives.
    pub fn try_new_mis(
        req: MisOrderRequest,
        rules: &RulesSnapshot,
        clock_ns: i64,
    ) -> Result<Self, MisGuardError> {
        if req.product != Product::Mis {
            return Err(MisGuardError::NonIntradayProductForbidden(req.product));
        }
        let window = rules.verify_contiguous_safe_window(req.broker_id, req.intent, clock_ns)?;
        if rules.is_cas_or_auction_window(req.broker_id, clock_ns) {
            return Err(MisGuardError::CallAuctionWindowBlocked);
        }
        if rules.is_excluded_surveillance_stock(req.instrument_key, clock_ns) {
            return Err(MisGuardError::SurveillanceStockExcluded); // PCA / T2T / ASM / GSM
        }
        Ok(Self {
            product: Product::Mis,
            broker_id: req.broker_id,
            instrument_key: req.instrument_key,
            side: req.side,
            intent: req.intent,
            qty: req.qty,
            limit_price: req.limit_price,
            session_window_tag: window,
            client_order_id: req.client_order_id,
            broker_tag: req.broker_tag,
            conviction_bps: req.conviction_bps,
            margin_audit_id: req.margin_audit_id,
        })
    }

    #[inline(always)]
    pub const fn product(&self) -> Product { self.product } // Guaranteed Product::Mis
}
```

### 3.2 `ARCH-14` Static Fitness Rule (`crates/arch-tests`)
`cargo test -p arch-tests` enforces:
1. Zero references to `Product::Nrml`, `Product::Cnc`, or `Product::Mtf` inside outbound automated dispatch modules (`tf-oms::primitives`, `tf-oms::fsm`, `tf-strategy`, `tf-position`, `tf-kernel`).
2. `BrokerRouter::submit_live_order` and `L5MatchingSimulator::submit_mis` accept `&IntradayMisOrder`, never raw `&OrderRecord` with mutable `product`.
3. Every `KernelEvent::TickL5` in CAS / Pre-Open / Special Pre-Open / Post-Close / MCX Pre-Open is rejected from signal generation (`Entry`) by the contiguous-window guard inside C09 Stage 2 (`C10`).

---

## 4. Exact SEBI + Broker Short Margin Proofs (`short_margin_audit_logs`)

Every short-initiating `MIS` order (`Sell` opening or scale-in) persists an immutable proof row in `short_margin_audit_logs` verifying **conservative max-of-local-and-broker** margin before dispatch:

### 4.1 Cash Equity Short — `Zerodha MIS` (`NSE` / `BSE` EQ)
- **Exact Formula (SEBI Peak Margin `<= 5×` leverage cap):**
  $$\text{var\_elm\_pct} = \text{VaR\_rate\_bps} + \text{ELM\_rate\_bps}$$
  $$\text{required\_margin\_paise} = \text{half\_up\_div}\bigl(\text{notional\_paise} \times \max(\text{var\_elm\_pct},\; 2\_000),\; 10\_000\bigr)$$
  where `2_000 bps = 20%` floor ensures maximum leverage never exceeds **`5.0×`**.
- **Eligibility Filter (Fail-Closed):**
  - Stock MUST appear on Zerodha's daily **broker-approved MIS-shortable** list synced at `08:45 IST`.
  - **Excluded unconditionally:** `PCA` (Prompt Corrective Action), `T2T` (Trade-to-Trade `BE`/`BZ`), `ASM` (Stages 1–4), `GSM` (Stages 1–6), illiquid/Z-group stocks, and stocks on corporate-action ex-date auction lock.
- **Dual-Truth Enforcement:** `enforced_margin_paise = max(local_var_elm_floor_paise, zerodha_margin_api_paise)`.
- **Mandatory Flat Cutoff (`15:10:00 IST`):** All Zerodha `MIS` short EQ positions flatten inside **`15:05:00–15:10:00 IST`**. Leaving an equity short open past close risks a **short-delivery auction penalty (`~20%` of close-out value + brokerage/charges)** if the stock hits upper circuit or cannot be covered intraday.

### 4.2 Derivatives Short Fut/Opt — `Dhan MIS` (`NFO` / `BFO` F&O)
- **Exact Formula (Zero Peak-Margin Intraday Discount):**
  - **Non-Expiry Day:** `local_span_elm = TotalSpan + ExposureMargin` (`100%` upfront; zero legacy intraday `40%`/`50%` discount).
  - **Expiry Day (`is_expiry_day == true` — applies to BOTH Index AND Single-Stock derivatives):**
    1. **`+2%` Extra ELM on ALL Short Options:** `extra_expiry_elm_paise = half_up_div(short_option_notional_paise * 200, 10_000)` added on top of baseline `SPAN + ELM` for every short `CE`/`PE`.
    2. **Zero Calendar-Spread Margin Relief on Expiry Day:** `inter_month_spread_credit = 0` and exposure calendar reduction (`1/3` factor) is **disabled (`1.0×` full exposure charged on BOTH legs)** for **BOTH** index (`NIFTY`, `BANKNIFTY`, `FINNIFTY`, `MIDCPNIFTY`, `SENSEX`, `BANKEX`) and single-stock derivatives when the near leg expires today.
- **50:50 Cash/Collateral Verification:** `cash_available >= ceil(0.5 * required_margin)` verified pre-trade alongside `usable_5050_margin` from `premarket_broker_risk_plans`.
- **Mandatory Hedge-Leg-First Sequencing:**
  - **Entry:** `BUY` protective long hedge leg MUST reach confirmed `OrderState::Filled` (with integer-floor partial-fill scaling `floor(L_s * r_num / r_den)`) **before** any `SELL` short leg is transmitted.
  - **Exit:** Reverse strictly — `BUY`-to-close short leg MUST confirm `Filled` **before** `SELL`-to-close protective long hedge leg transmits.
- **Dual-Truth Enforcement:** `enforced_margin_paise = max(local_span_elm_expiry_paise, live_dhan_margin_api_paise)`.
- **Mandatory Flat Cutoff:** Standard day **`15:05:00–15:10:00 IST`**; expiry day **`15:00:00–15:05:00 IST`** (eliminates `0.125%` ITM exercise STT trap and expiry-hour freak volatility).

### 4.3 Commodity Short — `Fyers MIS` (`MCX` COMM)
- **Exact Formula:**
  $$\text{local\_mcx\_margin} = \text{SPAN} + \text{ELM} + \text{DeliveryTenderMargin}$$
  - Baseline intraday margin profiles (always verified dynamically against live Fyers margin API & MCX `.spn`):
    - **Bullion (`GOLDM`, `SILVERM`):** `~9–10%` of contract notional (`SPAN + ELM`).
    - **Energy (`CRUDEOILM`, `NATURALGAS`):** `~25–33%` of contract notional (`SPAN + ELM`, scaling higher during OPEC/EIA volatility surges).
- **Zero Tender-Period Contracts:** Hard-block any MCX contract within **`>= 5` trading days prior to tender period start** (`days_to_tender_start < 5` -> rejected fail-closed with `PhysicalDeliveryBlocked`).
- **Dual-Truth Enforcement:** `enforced_margin_paise = max(local_mcx_margin_paise, fyers_margin_api_paise)`.
- **Mandatory Flat Cutoff:** **`22:55:00–23:00:00 IST`** (dynamically shifted to `exchange_close - 30 min` when US-DST closes MCX at `23:30 IST`, i.e., still `22:55–23:00 IST`!).

### 4.4 Cross-Broker Short Margin Matrix Summary
| Broker / Segment | Short Margin Formula | Intraday Discount | Expiry / Tender Rule | Sequencing | Hard Flat Window (IST) |
|---|---|---|---|---|---|
| **Zerodha (`2`) EQ `MIS`** | `max(VaR + ELM, 20%)` (`<= 5×`) | None beyond `5×` peak cap | Approved MIS-shortable; zero PCA/T2T/ASM/GSM | Single-leg + `Disaster SL-L` | `15:05–15:10` (avoids `20%` auction) |
| **Dhan (`1`) F&O `MIS`** | `max(local_span_elm, dhan_api)` | **`0%`** (`100%` upfront) | **`+2%` ELM** all short opts; **zero calendar-spread relief** (Index **&** Stock) | **Hedge-Leg-First** (`BUY` -> `SELL`; reverse exit) | `15:05–15:10` (expiry `15:00–15:05`) |
| **Fyers (`3`) MCX `MIS`** | `max(local_span_tender, fyers_api)` | **`0%`** (`100%` upfront) | Bullion `~9–10%`, Energy `~25–33%`; **`0` tender contracts (`>= 5d` prior)** | Single-leg / spread hedge-first | `22:55–23:00` |

---

## 5. Top-20 Ranked Conviction Allocator (`broker_conviction_rankings`, `RACE-26`)

> **Supersedes `ADR-C16-04`:** The previous `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` rule is **superseded by `ADR-C16-05`**. Each segment-locked broker now evaluates up to **`MAX_CANDIDATE_IDEAS_PER_BROKER = 20`** ranked intraday MIS ideas per cycle, preserving high-conviction selectivity via `min_conviction_bps >= 7_500` (`75%`).

### 5.1 Conviction Scoring Function (`conviction_bps` in `0..=10_000`)
At each C09 evaluation cycle (for every broker independently over its locked C22 universe — `Zerodha EQ`, `Dhan F&O`, `Fyers MCX`), rank eligible intraday `MIS` candidates using deterministic fixed-point integer math (`bps` in `[0..10_000]`):

$$\text{conviction\_bps} = \text{clamp}_{[0,10000]}\!\left( w_e \cdot E_{\text{strat}} + w_m \cdot P_{\text{ml}} + w_r \cdot R_{\text{C06}} + w_s \cdot S_{\text{struct}} + w_c \cdot N_{\text{budget2026}} \right)$$

| Component Term | Source | Default Weight (`sum = 1.00`) | Description |
|---|---|---|---|
| $E_{\text{strat}}$ (`strategy_edge`) | C04 / C14 | `0.25` (`2_500 bps`) | Walk-forward validated strategy edge percentile (shrinkage-adjusted). |
| $P_{\text{ml}}$ (`ml_prob`) | C05 | `0.25` (`2_500 bps`) | Calibrated Triple-Barrier success probability (`ECE <= 0.04`). |
| $R_{\text{C06}}$ (`live_regime_compatibility`) | C06 | `0.20` (`2_000 bps`) | Live HMM/BOCPD/GEX regime affinity score for `(Strategy × Regime)`. |
| $S_{\text{struct}}$ (`live_market_structure_alignment`) | C04 / L5 | `0.15` (`1_500 bps`) | Intraday VWAP/ORB/L5-OBI/depth structure alignment & non-extended entry. |
| $N_{\text{budget2026}}$ (`post_budget2026_net_expectancy`) | C03 | `0.15` (`1_500 bps`) | Expected rupee expectancy **net of Budget 2026 STT (`0.05%` FUT / `0.15%` OPT), MCX CTT & True-to-Label, stamp, GST, and L5 slippage**. |

- **High-Conviction Selectivity Floor:** Default **`min_conviction_bps = 7_500` (`75.00%`)**, configurable `[7_000..9_500]`. Candidates below `7_500 bps` are **rejected and logged as `SKIPPED_LOW_CONVICTION`** even if `allocatable_margin` sits 100% idle — **0 trades is preferred over mediocre trades**.
- **Top-20 Cap:** Take at most the top `20` passing ideas per broker (`MAX_CANDIDATE_IDEAS_PER_BROKER = 20`), sorted by deterministic total key **`(Reverse(conviction_bps), Reverse(post_budget2026_net_expectancy_paise), instrument_key)`**.

### 5.2 Sequential Single-Threaded `C09` Reservation Algorithm (`RACE-26`)
Inside single-threaded `C09::step()` (eliminating any multi-thread TOCTOU double-spend across competing signals on the same broker), iterate over the sorted Top-20 list from rank `1` to `20`:

```mermaid
flowchart TB
  PRE["Loaded 08:45 IST premarket_broker_risk_plans\n(allocatable_margin, daily_max_loss_headroom,\nper_trade_risk_budget, short_margin_haircut)"] --> RANK["Score Eligible Broker Universe\n(Zerodha EQ | Dhan F&O | Fyers MCX)\nKeep Top <= 20 by Decreasing conviction_bps"]
  RANK --> LOOP["Next Idea i (Rank 1 -> 20)\nSingle-Threaded C09 Pass (RACE-26)"]
  LOOP --> FLR{"conviction_bps >=\n7_500 (min floor)?"}
  FLR -->|"No"| SK_CONV["Log SKIPPED_LOW_CONVICTION\n(High-Conviction Selectivity)"]
  FLR -->|"Yes"| CORR{"Max Pairwise Corr\nvs Open + Reserved <= 0.65?"}
  CORR -->|"No (> 0.65)"| SK_CORR["Log SKIPPED_CORRELATION_CAP"]
  CORR -->|"Yes"| RATE{"Broker & SEBI Token Bucket\n+ OTR <= 20:1 Target?"}
  RATE -->|"No"| SK_RATE["Log SKIPPED_RATE_LIMIT"]
  RATE -->|"Yes"| MARG{"enforced_margin <= rem_allocatable\nAND trade_risk <= rem_daily_loss\nAND trade_risk <= per_trade_budget?"}
  MARG -->|"No"| SK_MGN["Log SKIPPED_MARGIN_OR_RISK_HEADROOM"]
  MARG -->|"Yes"| RES["Reserve Atomically:\nrem_allocatable -= enforced_margin\nrem_daily_loss -= trade_risk\nEmit IntradayMisOrder (Hedge-First if Opt)"]
  RES --> NEXT{"More in Top 20?"}
  SK_CONV & SK_CORR & SK_RATE & SK_MGN --> NEXT
  NEXT -->|"Yes"| LOOP
  NEXT -->|"No"| AUD["Persist broker_conviction_rankings\nSnapshot + WAL Hash"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef skip fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef out fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class PRE,RANK in
  class FLR,CORR,RATE,MARG,NEXT gate
  class RES ok
  class SK_CONV,SK_CORR,SK_RATE,SK_MGN skip
  class LOOP,AUD out
```

- **Pairwise Correlation Cap (`<= 0.65`):** Computed over trailing `20` trading days of intraday `5m` returns (updated pre-market). Any candidate whose `max(|corr(candidate, existing)|) > 0.65` against an already-open or earlier-reserved position on the same broker is skipped (`SKIPPED_CORRELATION_CAP`) so correlated equity/F&O bets cannot stack into one disguised mega-bet.
- **No Starvation of Rank 1:** Because allocation runs in strict decreasing `conviction_bps` order inside one atomic `step()`, a Rank-15 idea can **never** consume `allocatable_margin` or `daily_max_loss` headroom ahead of a Rank-1 idea even when both signals arrive on the same tick.

---

## 6. Unified Rate-Limit & OTR Simulator (`rate_limit_simulation_profiles`, `rate_limit_audit_snapshots`)

The **exact same token-bucket limiter struct** (`crates/tf-oms/src/rate_limiter.rs`) runs identically in **`C02`/`C09` Backtests**, **`C05` ML Training Reward Shaping** (penalizing policy actions that would saturate rate limits or spike OTR), **Paper**, and **Live**.

| Entity | Order Rate (`ord/s`) | Non-Trade / Data / REST Limits | Per-Min / Hour / Day Caps | Protective Guardrail |
|---|---|---|---|---|
| **Zerodha (`2`)** | `10 ord/s` | `3 hist/s`, `1 quote/s` | Broker daily caps tracked | `80%` soft-throttle (`8 ord/s`), `100%` emergency reserve for `RiskReducing`/`EmergencyFlatten` |
| **Dhan (`1`)** | `10 ord/s` | `20 non-trade/s` | `250/min`, `1,000/hr`, `7,000/day` | Soft-warn at `80%`; block new `Opening`/`ScaleIn` at `90%` minute/hour/day bucket |
| **Fyers (`3`)** | `10 ord/s` | Combined API rate | `200/min` **Std** / `500/min` **Prime**; `100k/day` **Std** / `500k/day` **Prime** | **`80%` per-min guard** (`160/min` Std, `400/min` Prime) prevents **3-breach/day account ban** |
| **SEBI Exchange Rule** | **`< 10 ord/s`** (retail algo) | — | **`OTR <= 35:1` hard** / **`<= 20:1` target** | Warn & throttle modifies at `20:1`; hard brake `Opening`/`ScaleIn`/`MODIFY` at `35:1` (exits exempt) |

- **Priority Reservation:** `10%–20%` of every per-second and per-minute token bucket is reserved exclusively for `OrderIntent::RiskReducing` and `OrderIntent::EmergencyFlatten` (never starved by `Opening` or `ScaleIn`).
- **ML Reward Penalty (`C05`):** Training environments penalize simulated rate-limit hits (`-λ_rl * throttled_orders`) and excess OTR above `20:1` (`-λ_otr * max(0, otr - 20.0)`), teaching RL/GBDT models to prefer clean, sparse, high-conviction executions.

---

## 7. Zero CAS Windows & Contiguous Safe Intraday Sessions

### 7.1 Blocked Non-Contiguous & Surveillance Windows
The following sessions and instrument categories are **hard-blocked** for automated orders in Backtest, Paper, and Live (`ARCH-14`):
- **Pre-Open CAS:** `09:00:00–09:15:00 IST` (NSE/BSE order collection, matching, and buffer)
- **Special Pre-Open Sessions:** Muhurat/IPO/re-listing/index-rebalance special pre-open windows (flagged in C10)
- **Closing Auction Session (CAS):** `15:30:00–15:45:00 IST`
- **Post-Close Session:** `15:40:00–16:00:00 IST`
- **MCX Pre-Open Session:** `08:45:00–09:00:00 IST`
- **Excluded Surveillance Equities:** `PCA`, `T2T` (`BE`/`BZ`), `ASM` (Stages 1–4), `GSM` (Stages 1–6)

### 7.2 Safe Contiguous Intraday Session State Machine
```mermaid
stateDiagram-v2
  [*] --> BlockedPreMarket : Before 08:45 IST
  BlockedPreMarket --> PremarketRiskFetch : 08:45:00 IST (RACE-25)
  PremarketRiskFetch --> HaltedFetchFail : Any broker fetch fails
  PremarketRiskFetch --> BlockedCasPreOpen : 3/3 broker plans locked
  BlockedCasPreOpen --> SafeEntryWindow : Zerodha/Dhan 09:20 | Fyers 09:10 IST
  SafeEntryWindow --> ManageOnlyWindow : Zerodha/Dhan 14:45 | Fyers 22:30 IST
  ManageOnlyWindow --> MandatoryFlatten : Zerodha/Dhan 15:05 (Exp 15:00) | Fyers 22:55 IST
  MandatoryFlatten --> FlatVerified : net_qty == 0 across all MIS legs
  FlatVerified --> BlockedCasPostClose : 15:10 (Exp 15:05) | Fyers 23:00 IST
  BlockedCasPostClose --> BlockedPreMarket : EOD recon & audit seal

  classDef blk fill:#ffe4e6,stroke:#be123c,color:#881337
  classDef pm fill:#dbeafe,stroke:#1d4ed8,color:#1e3a8a
  classDef safe fill:#dcfce7,stroke:#15803d,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,color:#78350f
  classDef done fill:#f1f5f9,stroke:#334155,color:#0f172a

  class BlockedPreMarket,HaltedFetchFail,BlockedCasPreOpen,BlockedCasPostClose blk
  class PremarketRiskFetch pm
  class SafeEntryWindow safe
  class ManageOnlyWindow,MandatoryFlatten warn
  class FlatVerified done
```

| Broker / Segment | Safe Entry Window (IST) | Manage/Exit-Only Window | Mandatory Flat Window (IST) | Hard Flat Deadline | Blocked Windows |
|---|---|---|---|---|---|
| **Zerodha (`2`) EQ `MIS`** | `09:20:00–14:45:00` | `14:45:00–15:05:00` | **`15:05:00–15:10:00`** | **`15:10:00`** (avoids `20%` auction) | `09:00–09:15`, `09:15–09:20` open-noise, `15:30–15:45` CAS, `15:40–16:00` post-close |
| **Dhan (`1`) F&O `MIS`** | `09:20:00–14:45:00` | `14:45:00–15:05:00` (expiry `15:00:00`) | **`15:05:00–15:10:00`** (expiry **`15:00:00–15:05:00`**) | **`15:10:00`** (expiry **`15:05:00`**) | `09:00–09:15`, `09:15–09:20`, `15:30–15:45` CAS, `15:40–16:00` post-close |
| **Fyers (`3`) MCX `MIS`** | `09:10:00–22:30:00` | `22:30:00–22:55:00` | **`22:55:00–23:00:00`** | **`23:00:00`** | `08:45–09:00` MCX pre-open, `09:00–09:10` open-noise, `>= 23:00` close ramp |

---

## 8. Database Schema Contract (`m0024_tf_premarket_risk_mis_short_top20_and_ratelimits.rs`)

```sql
-- 1. Immutable 08:45 IST per-broker live risk plans (RACE-25)
CREATE TABLE premarket_broker_risk_plans (
    plan_id                     UUID PRIMARY KEY,
    trading_date                DATE NOT NULL,
    broker_id                   SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    fetch_status                TEXT NOT NULL CHECK (fetch_status IN ('OK', 'FETCH_FAILED')),
    cash_available_paise        BIGINT NOT NULL CHECK (cash_available_paise >= 0),
    pledged_collateral_paise    BIGINT NOT NULL CHECK (pledged_collateral_paise >= 0),
    utilized_margin_paise       BIGINT NOT NULL CHECK (utilized_margin_paise >= 0),
    usable_5050_margin_paise    BIGINT NOT NULL CHECK (usable_5050_margin_paise >= 0),
    mtm_shock_buffer_bps        SMALLINT NOT NULL DEFAULT 1500 CHECK (mtm_shock_buffer_bps BETWEEN 1000 AND 3000),
    mtm_shock_buffer_paise      BIGINT NOT NULL CHECK (mtm_shock_buffer_paise >= 0),
    allocatable_margin_paise    BIGINT NOT NULL CHECK (allocatable_margin_paise >= 0),
    daily_max_loss_bps          SMALLINT NOT NULL CHECK (daily_max_loss_bps BETWEEN 50 AND 500),
    daily_max_loss_paise        BIGINT NOT NULL CHECK (daily_max_loss_paise >= 0),
    per_trade_risk_budget_paise BIGINT NOT NULL CHECK (per_trade_risk_budget_paise >= 0),
    short_margin_haircut_bps    SMALLINT NOT NULL CHECK (short_margin_haircut_bps BETWEEN 0 AND 1500),
    snapshot_blake3             CHAR(64) NOT NULL,
    fetched_at_ns               BIGINT NOT NULL,
    UNIQUE (trading_date, broker_id)
);

-- 2. Exact SEBI + broker short margin verification proofs
CREATE TABLE short_margin_audit_logs (
    audit_id                    UUID PRIMARY KEY,
    trading_date                DATE NOT NULL,
    mode                        TEXT NOT NULL CHECK (mode IN ('LIVE', 'PAPER', 'BACKTEST')),
    broker_id                   SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    instrument_key              BIGINT NOT NULL,
    product_type                TEXT NOT NULL CHECK (product_type = 'MIS'),
    is_expiry_day               BOOLEAN NOT NULL DEFAULT FALSE,
    is_tender_window            BOOLEAN NOT NULL DEFAULT FALSE,
    local_margin_paise          BIGINT NOT NULL CHECK (local_margin_paise >= 0),
    extra_expiry_elm_paise      BIGINT NOT NULL DEFAULT 0 CHECK (extra_expiry_elm_paise >= 0),
    calendar_relief_paise       BIGINT NOT NULL DEFAULT 0 CHECK (calendar_relief_paise = 0 OR NOT is_expiry_day),
    broker_margin_api_paise     BIGINT NOT NULL CHECK (broker_margin_api_paise >= 0),
    enforced_margin_paise       BIGINT NOT NULL CHECK (enforced_margin_paise >= GREATEST(local_margin_paise, broker_margin_api_paise)),
    hedge_leg_order_id          UUID,
    decision                    TEXT NOT NULL CHECK (decision IN ('ALLOW', 'REJECT')),
    reject_reason               TEXT,
    ts_ns                       BIGINT NOT NULL
);

-- 3. Top-20 ranked conviction allocator snapshots (RACE-26, supersedes ADR-C16-04)
CREATE TABLE broker_conviction_rankings (
    ranking_id                  UUID PRIMARY KEY,
    trading_date                DATE NOT NULL,
    cycle_seq_id                BIGINT NOT NULL,
    broker_id                   SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    rank_idx                    SMALLINT NOT NULL CHECK (rank_idx BETWEEN 1 AND 20),
    instrument_key              BIGINT NOT NULL,
    strategy_id                 INTEGER NOT NULL,
    conviction_bps              SMALLINT NOT NULL CHECK (conviction_bps BETWEEN 0 AND 10000),
    min_conviction_bps          SMALLINT NOT NULL DEFAULT 7500,
    post_budget2026_ev_paise    BIGINT NOT NULL,
    max_pairwise_corr_bps       SMALLINT NOT NULL CHECK (max_pairwise_corr_bps BETWEEN 0 AND 10000),
    reserved_margin_paise       BIGINT NOT NULL CHECK (reserved_margin_paise >= 0),
    allocation_status           TEXT NOT NULL CHECK (allocation_status IN ('RESERVED', 'SKIPPED_LOW_CONVICTION', 'SKIPPED_CORRELATION_CAP', 'SKIPPED_MARGIN_OR_RISK_HEADROOM', 'SKIPPED_RATE_LIMIT')),
    created_at_ns               BIGINT NOT NULL
);

-- 4. Unified rate-limit simulation profiles (Backtest/ML/Paper/Live parity)
CREATE TABLE rate_limit_simulation_profiles (
    profile_id                  TEXT PRIMARY KEY, -- e.g., 'ZERODHA_EQ', 'DHAN_FNO', 'FYERS_STD', 'FYERS_PRIME'
    broker_id                   SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    tier                        TEXT NOT NULL CHECK (tier IN ('STANDARD', 'PRIME')),
    ord_per_sec_cap             SMALLINT NOT NULL CHECK (ord_per_sec_cap <= 10),
    non_trade_per_sec_cap       SMALLINT NOT NULL,
    hist_per_sec_cap            SMALLINT NOT NULL,
    quote_per_sec_cap           SMALLINT NOT NULL,
    per_min_cap                 INTEGER NOT NULL,
    per_hour_cap                INTEGER,
    per_day_cap                 INTEGER NOT NULL,
    guard_pct                   SMALLINT NOT NULL DEFAULT 80 CHECK (guard_pct BETWEEN 50 AND 95),
    sebi_otr_target             SMALLINT NOT NULL DEFAULT 20,
    sebi_otr_hard_cap           SMALLINT NOT NULL DEFAULT 35 CHECK (sebi_otr_hard_cap <= 35)
);

-- 5. Rate-limit & OTR telemetry snapshots
CREATE TABLE rate_limit_audit_snapshots (
    snapshot_id                 BIGSERIAL PRIMARY KEY,
    mode                        TEXT NOT NULL CHECK (mode IN ('LIVE', 'PAPER', 'BACKTEST', 'ML_TRAIN')),
    broker_id                   SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    window_ts_ns                BIGINT NOT NULL,
    peak_ord_per_sec            SMALLINT NOT NULL,
    min_bucket_used             INTEGER NOT NULL,
    day_bucket_used             INTEGER NOT NULL,
    ban_strike_count            SMALLINT NOT NULL DEFAULT 0 CHECK (ban_strike_count <= 3),
    throttled_count             INTEGER NOT NULL DEFAULT 0,
    otr_ratio_1e2               INTEGER NOT NULL
);
```

---

## 9. Edge Cases, Chaos Drills (`D19` / `D20`) & Definition of Done

### 9.1 Critical Edge Cases
| ID | Edge Case | Deterministic Handling |
|---|---|---|
| `EC-PM-01` | One broker (`Fyers`) fails `08:45 IST` funds fetch while `Zerodha` & `Dhan` succeed | `RACE-25` barrier fails closed globally (`0` live entries allowed until all 3 verified or operator explicitly overrides to degraded mode with C12 `P0` audit). |
| `EC-PM-02` | Expiry-day calendar spread looks cheap under non-expiry SPAN | Expiry-day rule sets `inter_month_spread_credit = 0` and exposure multiplier `1.0×` for **both** index and single-stock derivatives plus **`+2%` extra ELM** on all short options. |
| `EC-PM-03` | Zerodha EQ stock hits upper circuit at `15:06 IST` while short `MIS` is open | C02 switches to aggressive collared `MPP` buy-to-cover up to upper circuit inside `15:05–15:10 IST` + C12 `P0` alert to avoid `20%` short-delivery auction penalty. |
| `EC-PM-04` | Rank-1 & Rank-2 Top-20 ideas have pairwise correlation `0.82 > 0.65` | Rank-1 reserves; Rank-2 logs `SKIPPED_CORRELATION_CAP`; allocator continues to Rank-3..20 for uncorrelated diversification. |
| `EC-PM-05` | Fyers Standard API hits `160/min` (`80%` of `200/min`) | Soft-throttle pauses non-essential `Opening`/`ScaleIn` and data polls until bucket drains, preventing **3-breach/day ban**. |
| `EC-PM-06` | Signal fires at `15:32:00 IST` (CAS) or on `PCA`/`ASM` stock | `IntradayMisOrder::try_new_mis` rejects deterministically (`CallAuctionWindowBlocked` / `SurveillanceStockExcluded`). |

### 9.2 Verification via C20 Chaos Drills `D19` & `D20`
- **`D19` — CAS Window Boundary, PCA Exclusion & Broker Auto-Square-Off Preemption Drill:** Injects signals during `09:00–09:15`, Special Pre-Open, `15:30–15:45` CAS, `15:40–16:00` Post-Close, MCX Pre-Open, and on `PCA`/`T2T`/`ASM`/`GSM` equities; verifies `0` accepted entries and verifies automated flat completion strictly inside `15:05–15:10 IST` (EQ/F&O), `15:00–15:05 IST` (expiry F&O), and `22:55–23:00 IST` (MCX).
- **`D20` — Expiry-Day `+2%` Short ELM, Calendar-Spread Relief Removal, `08:45 IST` Fetch Fail & Fyers 3-Strike Rate-Limit Surge Drill:** Verifies (a) `+2%` extra ELM and `0` calendar-spread relief on **both** index and single-stock derivatives on expiry day, (b) `0` live entries when any 1 of 3 brokers fails `08:45 IST` fetch (`RACE-25`), and (c) Fyers `80%` per-min guard halts openings cleanly preventing a 3-breach/day ban while keeping `RiskReducing`/`EmergencyFlatten` active.

### 9.3 Definition of Done (DoD)
- [ ] `m0024` migration passes `up -> down -> up` with all `CHECK` constraints (`product_type = 'MIS'`, `calendar_relief_paise = 0 OR NOT is_expiry_day`, `enforced_margin_paise >= GREATEST(...)`).
- [ ] `ARCH-14` AST check guarantees `IntradayMisOrder` typestate across all automated dispatch paths (`0` `NRML`/`CNC`/`MTF`/`BTST` orders).
- [ ] `RACE-25` pre-market barrier test and `RACE-26` single-threaded Top-20 decreasing-conviction allocator property tests pass `100%`.
- [ ] Unified rate-limit token bucket produces identical throttle counts across `C02`/`C09` Backtest, `C05` ML training, Paper, and Live.
- [ ] Chaos Drills **`D19` & `D20`** pass cleanly inside the **`20/20`** (`D01..D20`) C20 verification suite (`exit code 0`).

---

## 10. Traversal

- **Parent Specifications:** [C03 — Enterprise Indian RMS, SPAN & Charges](../components/C03_indian_rms_span_charges.md) | [C16 — User-Defined Constraints & Policy Engine](../components/C16_user_constraints_policy_engine.md)
- **Sibling Sub-Specs:** [C02 OMS FSM & L5 Proofs](C02_oms_fsm_l5_simulator_and_stp_proofs.md) | [C03 SPAN 16-Scenario & Charges Tables](C03_span_16_scenario_and_indian_charges_tables.md) | [C09 Kernel WAL & Replay](C09_kernel_wal_wire_format_and_replay_spec.md) | [C15/C20 Compute & Chaos Drills](C15_C20_apple_silicon_and_chaos_drills_spec.md)
- **Connected Specs:** [C01 Broker Gateway](../components/C01_broker_gateway_market_data.md) | [C02 OMS](../components/C02_oms_l5_simulator.md) | [C05 ML Runtime](../components/C05_strategy_ml_runtime_management.md) | [C06 Regime](../components/C06_market_regime_engine.md) | [C09 Kernel](../components/C09_unified_deterministic_kernel.md) | [C10 Market Rules](../components/C10_bitemporal_market_rules_ledger.md) | [C19 Kill Switch](../components/C19_failsafe_kill_switch.md) | [C20 Chaos Harness](../components/C20_chaos_verification_harness.md)
