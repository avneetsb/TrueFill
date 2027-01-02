# C02 / C05 / C17 Sub-Spec — Live Execution Hardening & 3-Loop Closed-Loop RL

[Home](../../README.md) | [C02 OMS](../components/C02_oms_l5_simulator.md) | [C03 RMS](../components/C03_indian_rms_span_charges.md) | [C05 Strategy ML](../components/C05_strategy_ml_runtime_management.md) | [C17 AutoFactory](../components/C17_autonomous_alpha_loop.md) | [C19 Kill Switch](../components/C19_failsafe_kill_switch.md) | [C20 Chaos](../components/C20_chaos_verification_harness.md) | [ADRs & RFCs](../../adr/ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Sub-Spec ID** | `SUB-C02-C05-C17-EXEC-RL` |
| **Governing Components** | [C02](../components/C02_oms_l5_simulator.md), [C03](../components/C03_indian_rms_span_charges.md), [C04](../components/C04_automated_strategy_discovery.md), [C05](../components/C05_strategy_ml_runtime_management.md), [C08](../components/C08_decision_ledger_post_exit_rl.md), [C09](../components/C09_unified_deterministic_kernel.md), [C14](../components/C14_permutation_search_registry.md), [C17](../components/C17_autonomous_alpha_loop.md), [C18](../components/C18_lifecycle_broker_approval_gates.md), [C19](../components/C19_failsafe_kill_switch.md), [C20](../components/C20_chaos_verification_harness.md) |
| **Governing Decisions** | `ADR-C02-04`, `ADR-C02-05`, `RFC-C02-03`, `ADR-C05-04`, `RFC-C05-03`, `ADR-C17-04`, `RFC-C17-03` (`RACE-21`, `RACE-22`, `RACE-24`) |
| **Database Migration** | `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` (`17` migrations `m0007..m0023`, `112` unique tables total; adds `oms_disaster_sl_links`, `oms_otr_and_slippage_guards`, `oms_execution_incident_log`, `rl_replay_manifests`, `rl_ope_evaluations`, `rl_feedback_directives` here) |
| **Shared Feature Crate** | Single shared pure-Rust feature pipeline in `crates/tf-strategy/src/features.rs` (`22` workspace `crates/tf-*`) |
| **Global Metrics** | `97` `.md` docs · `24` components · `87` ADRs · `54` RFCs · `24` races (`RACE-01..RACE-24`) · `18` C20 Chaos Drills (`D01..D18`) · `~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD) · `347` beads · `102` Paper screens |
| **Status** | Accepted — **100% v1 Mandatory Scope** |

---

## 1. Plain-English Objective

Two failure modes destroy algorithmic trading accounts in real Indian markets:
1. **Live Execution Fragility:** Sending blind `MARKET` orders into thin option books, leaving open positions without an exchange-resident protective stop during an ISP blackout, accidentally double-exiting into a reversed position, chasing partial fills without an Order-to-Trade Ratio (`OTR`) brake, or continuing to fire orders into runaway slippage.
2. **Stale Open-Loop Models:** Training ML/RL models once on historical backtest data without systematically feeding back real Paper/Live slippage, queue depletion, skipped-signal counterfactuals, and journal insights — or deploying updated RL policies without rigorous off-policy safety gates.

This sub-spec defines the **complete v1 Execution Hardening Suite (`ADR-C02-04`, `ADR-C02-05`, `RFC-C02-03`)** and the **3-Loop Autonomous Closed-Loop RL & Sim-to-Paper-to-Live Architecture (`ADR-C05-04`, `RFC-C05-03`, `ADR-C17-04`, `RFC-C17-03`)**.

---

## 2. Part A — Live Execution Hardening (`C02` / `C03` / `C09` / `C19`)

### 2.1 Mandatory Collared Marketable Limit Orders (`MPP`) — Zero Blind `MARKET` Orders
In strict compliance with SEBI's retail algorithmic trading circular (and eliminating illiquid option market-order freak prints), **TrueFill emits ZERO blind `MARKET` orders on NSE, BSE, or MCX** — including during `OrderIntent::EmergencyFlatten`. Every aggressive order converts deterministically to a **Collared Marketable Limit (`MPP`)** order rounded strictly to C10 `tick_size`:

```text
collar_1e4 = max(tick_size_1e4 * 2, min(spread_1e4 * 2, (ltp_1e4 * mpp_bps) / 10_000))

BUY  limit_1e4 = min(upper_circuit_1e4, ceil_tick(ask_0_1e4 + collar_1e4, tick_size_1e4))
SELL limit_1e4 = max(lower_circuit_1e4, floor_tick(bid_0_1e4 - collar_1e4, tick_size_1e4))
```

- **Default `mpp_bps` ceilings (C10 exchange/segment-aware):** `EQ/FUT = 50 bps` (`0.50%`), `Liquid Options >= ₹20 = 150 bps` (`1.50%`), `Low-Priced Options < ₹20 = 300 bps` (`3.00%`).
- If `ask_0_1e4 == 0` (BUY) or `bid_0_1e4 == 0` (SELL), fall back to `ltp_1e4` before clamping to exchange DPR/circuit band; empty opposite book blocks `Opening`/`ScaleIn` immediately (`EmptyOppositeBook`).

### 2.2 Exchange-Resident `Disaster SL-L` Mirror (`oms_disaster_sl_links`)
Whenever a live position opens (or scales), C02 immediately places a **server-side Exchange-Resident `SL-L` (Stop-Loss Limit) order** at the broker/exchange covering **100% of the open live quantity** (`sum(sl_qty) == abs(live_net_qty)`). Even if your Mac loses power, ISP disconnects completely, and `tf-watchdog` is unreachable, the exchange itself caps catastrophic tail loss.

- **Trigger-to-Limit Buffer:**
  - `trigger_px` = catastrophic emergency level (default `max(strategy_hard_sl_px, entry_px ± disaster_sl_pct)` rounded to `tick_size`).
  - `limit_px` = `trigger_px + buffer` (BUY-to-cover) or `trigger_px - buffer` (SELL-to-close), where `buffer = max(tick_size * 4, ceil_tick(trigger_px * disaster_buf_bps / 10_000))`, clamped inside exchange circuit bands.
- **Exact Lifecycle:** `OPEN_FILL -> ATTACH_SL_L -> ACTIVE -> MODIFY_ON_SCALE -> CANCEL_ON_EXIT -> CONFIRMED_DEAD`.
- **Two Mandatory Concurrency Proofs:**
  - **`RACE-21` — Atomic Cancel-or-Replace Double-Exit Proof:** Before C02 submits a normal target/stop exit (or C19 submits `FLATTEN_ALL`), it MUST **first cancel the linked `Disaster SL-L`** (entering `CANCEL_PENDING_BEFORE_EXIT`) and await broker `CancelAck`. If the exchange reports the `Disaster SL-L` already filled (`FILLED_RACE`) during the cancel round-trip, C02 **immediately aborts the exit submission** — mathematically proving zero accidental double-exit or reversed opposite position!
  - **`RACE-22` — Partial-Fill Resize Ordering Proof:** While scaling in/out via partial fills, `oms_disaster_sl_links` serializes `MODIFY_SL_L` operations behind a per-position monotonic `sl_resize_seq` counter (`expected_qty = abs(confirmed_filled_net_qty)`). Out-of-order stale resize ACKs with `ack_seq < current_sl_resize_seq` are ignored idempotently; concurrent fills coalesce into one strictly monotonic resize strictly `<= abs(live_net_qty)`.

### 2.3 Deterministic Partial-Fill Chase Ladder
When a collared `MPP` entry/exit fills only partially or misses on a fast move:
- **Max Steps:** Strictly **`3` steps**:
  - **Step 1 (`t = +1.5 s`):** Re-quote unfilled remainder to fresh top-of-book `MPP` collar if drift `<= max_chase_bps / 2` and `OTR < 0.80 * cap`.
  - **Step 2 (`t = +3.0 s`):** Re-quote unfilled remainder to fresh top-of-book `MPP` collar if drift `<= max_chase_bps` and `OTR < 0.90 * cap`.
  - **Step 3 (`abort-or-flatten`):** For `OrderIntent::Opening`/`ScaleIn`, **cancel remainder and abort** (never chase past `max_chase_bps`, default `35 bps` EQ/FUT / `100 bps` options). For `OrderIntent::RiskReducing`/`EmergencyFlatten`, **step progressively wider** (`±2% -> ±5% -> circuit_band`) until flat while paging C12 `P0`.

### 2.4 SEBI Order-to-Trade Ratio (`OTR`) Hard Brake (`35:1` Cap)
Tracked continuously inside `oms_otr_and_slippage_guards` per `(broker_id, exchange, segment, underlying, trading_date)`:
- Tracks `total_orders_and_modifies`, `total_trades`, and exact **NSE/BSE options exemption rule**: limit orders placed within **`±40%` of LTP OR `±₹20`** of LTP are classified as `otr_exempt_count` where exchange circular permits, while **simultaneously tracking strict un-exempted `raw_otr = orders / max(1, trades)`** as the conservative safety floor.
- **Hard Brake Thresholds:**
  - `effective_otr >= 20.0`: **Target ceiling** — soft warning alert (`C12 P2`) + chase ladder suppressed to `1` step (preferred operating zone `< 20:1`, keeping broker API utilization well below Fyers 3-strike guard).
  - **`effective_otr >= 35.0` (`OTR` Hard Brake):** Immediately blocks all new `OrderIntent::Opening` / `ScaleIn` / non-emergency `MODIFY` orders on the breached underlying (`RiskRejectCode::OtrHardBrake`), while strictly preserving `RiskReducing` and `EmergencyFlatten` exits.

### 2.5 Orphan-Hedge Unwind Protocol
If a multi-leg `HedgeFirstBasket` experiences partial fill failure leaving dust long-option hedges with `0` active short legs (or an unhedged imbalance after `oms_hedge_confirm_timeout_ms = 3,000 ms`):
1. Cancel all unfilled working Tier-1 and Tier-2 slices immediately.
2. Re-query live broker `positions()`.
3. Execute **reverse short-first** exit for any filled short excess (`BUY`-to-close immediately using `MPP`).
4. For orphaned long-option dust (`scaled_short_lots == 0`), wait `dust_flatten_timeout_ms = 5,000 ms`; if not absorbed by an active retry, flatten via collared `MPP` limit exit and record incident in `oms_execution_incident_log` (`C12 P1`).

### 2.6 4-Step Disconnect Reconnect Barrier & ISP Blackout Recovery
Whenever `EXEC_HOT` disconnects, drops heartbeats `>= 5,000 ms`, or recovers from an ISP blackout:

```mermaid
flowchart LR
    B0["Disconnect / ISP Blackout\n(Exchange Disaster SL-L Active!)"] --> B1["Step 1: Pause Entries\n(HALT_NEW_ENTRIES in C19)"]
    B1 --> B2["Step 2: Verify Health\nEXEC_HOT + QUORUM_PEER +\nFresh LiveBrokerAccountState"]
    B2 --> B3["Step 3: Reconcile State\nResolve Ambiguous Orders +\nAudit 100% Disaster SL-L Links"]
    B3 --> B4["Step 4: Resume Trading\n3 Clean Ticks + Operator Clear\n(If Position Drift Occurred)"]
```

- **ISP Blackout Guarantee:** While the local host is offline, **exchange-resident `Disaster SL-L` orders protect 100% of open live positions** at the exchange server. Simultaneously, the v1 **External Cloud Dead-Man Heartbeat** ([C19](../components/C19_failsafe_kill_switch.md)) fires a `P0` mobile alert within `60–90 s` so the operator knows connectivity dropped. Upon ISP return, the 4-Step Barrier runs before a single new entry leaves the machine.

### 2.7 Realized Slippage Circuit Breaker & Incident Log
Tracked per `(strategy_id, broker_id, underlying)` in `oms_otr_and_slippage_guards`:
- Computes rolling `5`-fill median realized slippage vs `L5` arrival mid (`realized_slip_bps`).
- **Trip Conditions (whichever hits first):**
  1. `rolling_5_median_slip_bps >= 2.5 * baseline_median_slip_bps` (with minimum floor `10 bps` to prevent tiny-spread false positives), **OR**
  2. **`3` consecutive broker order rejects** (`InsufficientMargin`, `InvalidPrice`, `ExchangeReject`, excluding operator manual cancels).
- **Action:** Immediately halts new strategy entries (`SLIPPAGE_CIRCUIT_TRIPPED`), writes immutable forensic row to **`oms_execution_incident_log`**, and emits **C12 `P1` alert**. Auto-wired into the v1 **Incident-to-Drill WAL Sanitizer** ([C20](../components/C20_chaos_verification_harness.md)) so every real incident converts cleanly into a permanent regression fixture.

### 2.8 Indian Market Edge-Case Enforcement Matrix
| Edge Case | Deterministic Enforcement |
|---|---|
| **Weekly / Monthly Expiry Cutoff** | Enforces **100% pure intraday `MIS`**, **`+2%` short-option ELM & zero calendar-spread benefit** on expiry days, zero CAS windows, and mandatory hard flat at **`15:00–15:05 IST` expiry days** (Budget 2026 STT: `0.05%` FUT / `0.15%` OPT effective Apr 1, 2026). |
| **MIS Auto-Square-Off** | Forces internal collared `MPP` hard flat **strictly before broker MIS cutoffs**: **`15:05–15:10 IST` EQ/F&O**, **`15:00–15:05 IST` expiry days**, **`22:55–23:00 IST` MCX Non-Agri** (zero CAS window exposure, preventing broker ₹50+GST penalty charges). |
| **Circuit Band Lock** | Halts chase ladder & entry dispatch at upper/lower circuit (`asks[0]==0` / `bids[0]==0`); keeps `Disaster SL-L` monitored. |
| **Freeze Qty Slicing** | Exact integer lot-aligned slices `<= C10 freeze_qty` paced via C01 OPS bucket (`20%` reserved for emergency). |
| **Tick Size Divisibility** | `floor_tick` / `ceil_tick` strictly against C10 `tick_size_1e4` (`₹0.05` / `₹0.01`) on every `MPP` and `Disaster SL-L` price. |
| **NTP Clock Skew** | **`> 250 ms` = `WARN` (`C12 P1` + `FLAG_CLOCK_SKEW`)**; **`> 1,000 ms` = `HARD BLOCK` new live entries (`CLOCK_SKEW_BLOCK`)** until NTP converges `< 200 ms` (`RiskReducing`/`EmergencyFlatten` stay open). |

---

## 3. Part B — 3-Loop Autonomous Closed-Loop RL & Sim-to-Paper-to-Live (`C05` / `C17`)

All features consumed by C04, C05, C09, and RL training flow through the **single shared pure-Rust feature pipeline in `crates/tf-strategy/src/features.rs`** (`0.0` train/serve skew!).

```mermaid
flowchart TB
    L1["LOOP 1: Weekly Sim-to-Paper-to-Live Auto-Calibrator\n(Slippage | Fill-Rate | RTT | Queue Depletion)"]
    L2["LOOP 2: Unified Weighted Offline RL Replay Buffer\n(LIVE=1.0 | PAPER=0.65 | JOURNAL_CF=0.40 | Skipped >= 5%)"]
    ALG["Pure-Rust Offline RL Learners\nCQL + IQL (candle-core / candle-nn) + Contextual Bandit (LinUCB / Thompson)"]
    L3["LOOP 3: Safety Gate (DR-OPE + 5-Regime Matrix + ECE<=0.04)\n-> 20d Paper Probation (C18) -> Human TOTP -> Live"]
    JLB["JournalLearningBrief (rl_feedback_directives)\n-> C04 Discovery Priors (C14 global_n Strictly Monotonic!)"]

    EXEC["Live + Paper Fills (C02/C08) & L5 Logs (C13)"] --> L1
    L1 -->|"Bounded Calibration Update (<=25%/wk)"| SIM["C02 L5 Matching Simulator"]
    EXEC --> L2
    SIM --> L2
    L2 --> ALG
    ALG --> L3
    L3 -->|"PASS -> 20d Paper + TOTP Cert"| C18["C18 Promotion Certificate"]
    L3 -->|"Rollback on Live Drift"| PREV["Instant Revert to Incumbent Policy"]
    L2 --> JLB
    JLB -->|"Search Priors Only (Never Decrements global_n)"| C04["C04 Discovery & C14 Registry"]
```

### 3.1 Loop 1 — Weekly Sim-to-Paper-to-Live Auto-Calibrator
- Scheduled every Saturday `06:00 IST` via C11 Lane 2 (never mid-session).
- Compares simulated fills vs **Paper** fills vs **Live** fills across four execution realism metrics:
  1. **Realized Slippage (bps)** vs arrival L5 mid,
  2. **Fill Rate (%)** by order aggressiveness & liquidity bucket,
  3. **Order-to-Ack RTT Histogram (ms)** (p50/p95/p99),
  4. **Passive Limit Queue Depletion Factor** (`trade_through_alpha`, `p_cancel_ahead`).
- Updates `oms_sim_calibration` bounded by `<= 25%` max step change per week; flags `PENDING_REVIEW` if live-vs-sim median drift exceeds `15%`.

### 3.2 Loop 2 — Unified Weighted Offline RL Replay Buffer (`rl_replay_manifests`)
Combines all three evidence sources with explicit immutable importance weights stored inside `rl_replay_manifests`:
- **`LIVE = 1.00`** (real broker fills and real market impact),
- **`PAPER = 0.65`** (live feeds + calibrated `L5MatchingSimulator`),
- **`JOURNAL_COUNTERFACTUAL = 0.40`** (post-exit counterfactuals & skipped signals from [C08](../components/C08_decision_ledger_post_exit_rl.md)).
- **Anti-Selection-Bias Floor:** Mandatory **stratified skipped signals `>= 5%`** (`skipped_fraction_bps >= 500`) across regimes so the RL critic learns when *not* to trade.
- **Exact Risk-Adjusted Reward Function (basis points, deterministic `f64` offline / fixed-point audit copy):**
  ```text
  r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0.0, regret_bps) - 0.30 * cvar_tail_penalty_bps
  ```
- **Pure-Rust Learning Algorithms (`crates/tf-ml`, zero Python on hot path):**
  - **Conservative Q-Learning (`CQL`)** & **Implicit Q-Learning (`IQL`)** implemented in pure Rust via **`candle-core` / `candle-nn`** (Metal GPU accelerated on Apple Silicon, CPU deterministic fallback).
  - **Contextual Bandit (`LinUCB` / Thompson Sampling)** for fast online-bounded parameter/sleeve weighting inside pre-approved C18 bounds.

### 3.3 Loop 3 — Safety Gate (`rl_ope_evaluations`), Rollback & `JournalLearningBrief`
No RL policy or bandit update may ever self-promote to live trading. Every candidate MUST pass all 4 gates persisted in `rl_ope_evaluations`:
1. **Doubly-Robust Off-Policy Evaluation (`DR-OPE`):** **`95%` bootstrap lower confidence bound `> 0`** AND strictly beats the incumbent policy's `DR-OPE` point estimate.
2. **5-Regime Anti-Catastrophic-Forgetting Matrix:** Evaluated across all 5 market regimes (**Trending Up**, **Trending Down**, **Range-Bound**, **High-Vol Shock**, **Expiry**); maximum allowed degradation in *any* single regime is **`-5%`** (`min_regime_delta_pct >= -5.0`).
3. **Calibration Gate:** Expected Calibration Error **`ECE <= 0.04`** and Brier score strictly `<= incumbent_brier + 0.005`.
4. **Probation & Human Approval:** Mandatory **`20` trading days of `PAPER_SHADOW` probation** ([C18](../components/C18_lifecycle_broker_approval_gates.md)) followed by **human TOTP-signed promotion certificate**. Live drift breach (`2×` expected drawdown or `DR-OPE` live proxy `< 0` over rolling `10` days) triggers **instant rollback** to the last signed incumbent (`0` manual code deploy).
- **`JournalLearningBrief` (`rl_feedback_directives`):** Weekly digest synthesizing worst-slippage setups, regime losses, and skipped-signal alpha feeds [C04](../components/C04_automated_strategy_discovery.md) discovery priors — **strictly preserving C14's `global_n` as monotonically non-decreasing** (`global_n_after >= global_n_before`, never resetting multiple-testing penalty counters!).

---

## 4. Database Schema DDL (`m0023` Execution Hardening & RL Tables)

The following six tables complete `crates/app-migrations/src/m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` (`6` + `2` from C01 sub-spec = **`8` new tables**; **`17` migrations `m0007..m0023`, `112` unique tables total**):

```sql
CREATE TABLE oms_disaster_sl_links (
    link_id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    mode                TEXT NOT NULL CHECK (mode IN ('LIVE', 'PAPER')),
    broker_id           SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    broker_account_id   UUID NOT NULL,
    strategy_id         INTEGER NOT NULL,
    instrument_key      BIGINT NOT NULL,
    position_net_qty    BIGINT NOT NULL,
    sl_order_id         UUID NOT NULL,
    sl_broker_order_id  TEXT,
    sl_qty              BIGINT NOT NULL CHECK (sl_qty >= 0),
    trigger_px_1e4      BIGINT NOT NULL CHECK (trigger_px_1e4 > 0),
    limit_px_1e4        BIGINT NOT NULL CHECK (limit_px_1e4 > 0),
    sl_resize_seq       BIGINT NOT NULL DEFAULT 1 CHECK (sl_resize_seq >= 1),
    state               TEXT NOT NULL CHECK (state IN (
                            'ATTACH_PENDING', 'ACTIVE', 'MODIFY_PENDING',
                            'CANCEL_PENDING_BEFORE_EXIT', 'FILLED_RACE', 'CONFIRMED_DEAD'
                        )),
    updated_at_ns       BIGINT NOT NULL,
    UNIQUE (mode, broker_account_id, strategy_id, instrument_key, sl_order_id)
);
CREATE INDEX idx_disaster_sl_active ON oms_disaster_sl_links (mode, broker_account_id, instrument_key)
    WHERE state IN ('ATTACH_PENDING', 'ACTIVE', 'MODIFY_PENDING', 'CANCEL_PENDING_BEFORE_EXIT');

CREATE TABLE oms_otr_and_slippage_guards (
    guard_id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date            DATE NOT NULL,
    broker_id               SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    exchange                TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    segment                 TEXT NOT NULL CHECK (segment IN ('EQ', 'FNO', 'COM')),
    underlying              TEXT NOT NULL,
    strategy_id             INTEGER NOT NULL,
    total_orders_modifies   BIGINT NOT NULL DEFAULT 0 CHECK (total_orders_modifies >= 0),
    otr_exempt_orders       BIGINT NOT NULL DEFAULT 0 CHECK (otr_exempt_orders >= 0), -- +-40% LTP or +-20 INR
    total_trades            BIGINT NOT NULL DEFAULT 0 CHECK (total_trades >= 0),
    effective_otr           NUMERIC(10,2) NOT NULL DEFAULT 0,
    raw_otr                 NUMERIC(10,2) NOT NULL DEFAULT 0,
    otr_brake_tripped       BOOLEAN NOT NULL DEFAULT FALSE, -- >= 35.0 hard brake
    baseline_slip_bps       NUMERIC(8,2) NOT NULL DEFAULT 0,
    rolling_5_slip_bps      NUMERIC(8,2) NOT NULL DEFAULT 0,
    consecutive_rejects     SMALLINT NOT NULL DEFAULT 0 CHECK (consecutive_rejects >= 0),
    slip_circuit_tripped    BOOLEAN NOT NULL DEFAULT FALSE, -- >= 2.5x median OR 3 rejects
    updated_at_ns           BIGINT NOT NULL,
    UNIQUE (trading_date, broker_id, exchange, underlying, strategy_id)
);

CREATE TABLE oms_execution_incident_log (
    incident_id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date        DATE NOT NULL,
    severity            TEXT NOT NULL CHECK (severity IN ('P0', 'P1', 'P2')),
    incident_kind       TEXT NOT NULL CHECK (incident_kind IN (
                            'SLIPPAGE_CIRCUIT', 'CONSECUTIVE_REJECTS', 'OTR_BRAKE',
                            'ORPHAN_HEDGE_UNWIND', 'DISASTER_SL_RACE', 'CLOCK_SKEW_BLOCK',
                            'ISP_BLACKOUT_RECOVERY', 'EMPTY_BOOK_BLOCK'
                        )),
    broker_id           SMALLINT CHECK (broker_id IN (1, 2, 3, 255)),
    strategy_id         INTEGER,
    instrument_key      BIGINT,
    wal_segment_ref     TEXT,
    sanitized_drill_ref TEXT, -- Populated by v1 Incident-to-Drill WAL Sanitizer (C20)
    details_json        JSONB NOT NULL,
    resolved_at         TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_exec_incident_date ON oms_execution_incident_log (trading_date DESC, severity);

CREATE TABLE rl_replay_manifests (
    manifest_id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    dataset_snapshot_hash   BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    feature_schema_hash     BYTEA NOT NULL CHECK (octet_length(feature_schema_hash) = 32),
    live_rows               BIGINT NOT NULL CHECK (live_rows >= 0),
    paper_rows              BIGINT NOT NULL CHECK (paper_rows >= 0),
    counterfactual_rows     BIGINT NOT NULL CHECK (counterfactual_rows >= 0),
    skipped_rows            BIGINT NOT NULL CHECK (skipped_rows >= 0),
    skipped_fraction_bps    INTEGER NOT NULL CHECK (skipped_fraction_bps >= 500), -- >= 5.00%
    weight_live             NUMERIC(4,2) NOT NULL DEFAULT 1.00 CHECK (weight_live = 1.00),
    weight_paper            NUMERIC(4,2) NOT NULL DEFAULT 0.65 CHECK (weight_paper = 0.65),
    weight_counterfactual   NUMERIC(4,2) NOT NULL DEFAULT 0.40 CHECK (weight_counterfactual = 0.40),
    reward_formula_version  TEXT NOT NULL DEFAULT 'V1_CVAR_MAE_REGRET',
    manifest_blake3_hex     CHAR(64) NOT NULL UNIQUE,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE rl_ope_evaluations (
    eval_id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    manifest_id             UUID NOT NULL REFERENCES rl_replay_manifests(manifest_id),
    algorithm               TEXT NOT NULL CHECK (algorithm IN ('CQL', 'IQL', 'LINUCB', 'THOMPSON')),
    candidate_model_hash    BYTEA NOT NULL CHECK (octet_length(candidate_model_hash) = 32),
    incumbent_model_hash    BYTEA NOT NULL CHECK (octet_length(incumbent_model_hash) = 32),
    dr_ope_estimate_bps     NUMERIC(10,3) NOT NULL,
    dr_ope_lcb95_bps        NUMERIC(10,3) NOT NULL, -- Must be > 0 and beat incumbent
    incumbent_ope_bps       NUMERIC(10,3) NOT NULL,
    regime_deltas_json      JSONB NOT NULL,         -- 5-regime matrix; min delta >= -5.0%
    min_regime_delta_pct    NUMERIC(6,2) NOT NULL,
    ece_score               NUMERIC(6,4) NOT NULL,  -- Must be <= 0.0400
    brier_score             NUMERIC(6,4) NOT NULL,
    passed_all_gates        BOOLEAN NOT NULL,
    paper_probation_days    SMALLINT NOT NULL DEFAULT 0 CHECK (paper_probation_days >= 0),
    totp_cert_hash          BYTEA CHECK (totp_cert_hash IS NULL OR octet_length(totp_cert_hash) = 32),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE rl_feedback_directives (
    directive_id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    source_eval_id          UUID REFERENCES rl_ope_evaluations(eval_id),
    trading_week_end        DATE NOT NULL,
    target_component        TEXT NOT NULL CHECK (target_component IN ('STRATEGY_DISCOVERY', 'ML_RUNTIME', 'OMS_SIM_CAL')),
    global_n_before         BIGINT NOT NULL CHECK (global_n_before >= 0),
    global_n_after          BIGINT NOT NULL CHECK (global_n_after >= global_n_before), -- Strictly monotonic!
    brief_json              JSONB NOT NULL, -- JournalLearningBrief payload
    applied_at              TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

---

## 5. Verification & Acceptance Criteria Checklist
- [ ] **MPP Zero-Blind-Market Audit:** Static test confirms `OrderType::Market` cannot be emitted to live adapters (`Dhan`, `Zerodha`, `Fyers`); 100% of aggressive orders pass `mpp_limit()`.
- [ ] **`RACE-21` Double-Exit Proof:** Mock broker fills `Disaster SL-L` during `CANCEL_PENDING_BEFORE_EXIT` -> C02 aborts normal exit (`0` reverse positions; verified in C20 Drill `D15`).
- [ ] **`RACE-22` Partial-Fill Resize Proof:** Out-of-order stale `MODIFY_SL_L` acks dropped; `sl_qty == abs(live_net_qty)` at steady state (`D15`).
- [ ] **`OTR 35:1` Hard Brake Proof:** Breaching `35:1` blocks `Opening`/`ScaleIn` while keeping `RiskReducing`/`EmergencyFlatten` open (`D16`).
- [ ] **Realized Slippage Breaker Proof:** `2.5×` rolling-5 median OR `3` consecutive rejects trips `slip_circuit_tripped` and logs to `oms_execution_incident_log` (`D16`).
- [ ] **4-Step Reconnect Barrier & ISP Blackout:** Exchange-resident `Disaster SL-L` protects position while offline; reconnect runs Steps 1–4 before allowing entries (`D17`).
- [ ] **Closed-Loop RL Safety Gate (`D18`):** Candidate failing `dr_ope_lcb95_bps > 0`, any regime `<-5%`, or `ECE > 0.04` is hard-blocked; `global_n_after >= global_n_before` enforced at SQL `CHECK` layer; `20d` Paper probation precedes TOTP cert.
