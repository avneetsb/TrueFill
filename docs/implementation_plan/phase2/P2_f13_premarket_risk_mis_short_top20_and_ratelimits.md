# TrueFill Implementation Plan — Phase 2 (`tf-p2-f13`): Pre-Market Risk, Intraday MIS Short, Top-20 Conviction & Rate-Limit Simulator (`m0024` Part 2)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p2-f13` (`m0024_tf_5yr_rules_premarket_top20_and_ratelimits.rs` Part 2 adding `5` tables -> `18` migrations / `120` total PostgreSQL 17 tables + RBAC + reverse-FK `down()`; `08:45 IST` pre-market live funds fetch & fail-closed risk derivation engine `RACE-25`; `IntradayMisOrder` typestate + `ARCH-14` fitness test banning automated `NRML`/`CNC`/overnight & manual order endpoints; exact SEBI+broker short margin engine; zero-CAS window hard gate & `15:05/15:00/22:55 IST` hard auto-flat; regime-conditioned Top-20 conviction scorer & decreasing-conviction `RACE-26` allocator superseding `ADR-C16-04`; unified Zerodha/Dhan/Fyers 80% 3-strike guard & SEBI `<10/s` `OTR 35:1` token-bucket simulator across Backtest/ML/Paper/Live; and C20 Chaos Drills `D19` & `D20` passing **`20/20`** + Post-Budget-2026 cost-hurdle regression suite).

## Module Feature Flow

```mermaid
flowchart LR
  T1["t1: m0024 Part 2\n(5 Tables | 18 mig / 120 tot)"]
  T2["t2: 08:45 IST Funds &\nFail-Closed Plan (RACE-25)"]
  T3["t3: IntradayMisOrder +\nARCH-14 (No NRML/CNC/Manual)"]
  T4["t4: SEBI+Broker Short\nMargin & Hedge-Leg-First"]
  T5["t5: Zero-CAS Gate &\n15:05/15:00/22:55 Auto-Flat"]
  T6["t6: Top-20 Conviction &\nRACE-26 (Supersedes C16-04)"]
  T7["t7: Unified Rate-Limit Sim\n(80% 3-Strike | <10/s OTR)"]
  T8["t8: Chaos D19 & D20 (20/20)\n& Post-Budget-2026 Suite"]

  T1 --> T2 --> T6 --> T8
  T1 --> T3 --> T4 --> T6
  T3 --> T5 --> T8
  T1 --> T7 --> T8
  T4 --> T8

  classDef ddl fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef risk fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef alloc fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef sim fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef gate fill:#f3e8ff,stroke:#7e22ce,stroke-width:2px,color:#581c87

  class T1 ddl
  class T2,T3,T4,T5 risk
  class T6 alloc
  class T7 sim
  class T8 gate
```

---
### Feature `tf-p2-f13` — Build Pre-Market Risk, Intraday MIS Short, Top-20 Allocator & Rate-Limit Simulator

#### `tf-p2-f13` — Build Pre-Market Risk MIS Short Top-20 and Rate-Limits

- **Bead ID:** `tf-p2-f13`
- **Parent:** `tf-p2`
- **Type:** `feature`
- **Estimated Effort:** `~40 min` (`8` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C02, C03, C06, C09, C16, C20 (`crates/app-migrations`, `crates/arch-tests`, `crates/tf-oms`, `crates/tf-rms`, `crates/tf-constraints`, `crates/tf-kernel`, `crates/tf-brokers`, `crates/tf-chaos`, `services/trading-engine`, `services/event-worker`)

##### Objective
Complete TrueFill's `18th` reversible SeaORM migration (`m0024` Part 2, `+5` tables -> **`120` total PostgreSQL 17 tables**), lock automated execution strictly to **intraday `MIS` only** (`IntradayMisOrder` typestate + `ARCH-14` banning automated `NRML`/`CNC`/overnight and manual order endpoints), derive per-broker daily risk caps fail-closed from `08:45 IST` live funds (`RACE-25`), enforce exact Indian SEBI+broker short-margin rules and zero-CAS-window hard auto-flat cutoffs (`15:05/15:00/22:55 IST`), supersede `ADR-C16-04` with a regime-conditioned Top-20 decreasing-conviction allocator (`RACE-26`), unify Zerodha/Dhan/Fyers 80% 3-strike & SEBI `<10/s` `OTR 35:1` rate-limit simulation across Backtest/ML/Paper/Live, and pass **`20/20` C20 Chaos Drills (`D01..D20`)** plus Post-Budget-2026 cost-hurdle regression tests.

##### Description
Hardens TrueFill from a single-symbol-per-broker v1 model into a strictly intraday, fully autonomous, capital-aware multi-symbol Indian trading engine with zero overnight risk, zero human discretionary order entry, exact broker margin modeling across EQ/F&O/MCX shorts, and identical rate-limit physics across simulation and live execution. Resolves `RACE-25` (stale/divergent pre-market capital plan) and `RACE-26` (concurrent Top-20 allocation race), adds `ARCH-14` as an executable compile/AST architecture fitness rule (`14` total `ARCH-*` rules), and extends C20 Chaos verification from `18` to `20` drills (`D19` & `D20`).

##### Context
Grounded in [C02 OMS & L5 Sim](../../spec/components/C02_oms_l5_simulator.md), [C03 RMS & SPAN](../../spec/components/C03_indian_rms_span_charges.md), [C06 Regime Engine](../../spec/components/C06_market_regime_engine.md), [C09 Deterministic Kernel](../../spec/components/C09_unified_deterministic_kernel.md), [C16 Constraints](../../spec/components/C16_user_constraints_policy_engine.md), [C20 Chaos Harness](../../spec/components/C20_chaos_verification_harness.md), [CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md](../../spec/pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) (`RACE-25`, `RACE-26`), [P1_f14](../phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md) (`m0024` Part 1), and [P2_f12](P2_f12_execution_hardening_and_chaos_d15_d18.md) (`D15..D18`).

##### Priority
`P0` (Mandatory capital-safety, SEBI compliance, and intraday-only enforcement before autonomous scaling).

##### Dependencies
- `tf-p1-f14` (`m0024` Part 1, 2021–2026 Indian rule seeds, `18` updaters)
- `tf-p2-f12` (Execution hardening `MPP`, `Disaster SL-L`, `OTR 35:1`, `D15..D18`)

##### Predecessors
- `tf-p1-f14`, `tf-p2-f12`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p arch-tests -p tf-oms -p tf-rms -p tf-constraints -p tf-kernel -p tf-chaos --all-targets && make chaos`

##### Activity Log
- `2026-12-29`: Feature bead `tf-p2-f13` created with 8 atomic leaves `tf-p2-f13-t1..t8` (`m0024` Part 2, `RACE-25`, `IntradayMisOrder` + `ARCH-14`, SEBI short margins, zero-CAS auto-flat, Top-20 `RACE-26`, unified rate-limit simulator, `D19`/`D20` `20/20` chaos drills).

##### Decisions
- Superseded `ADR-C16-04` (`MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`) in favor of `Top-20` decreasing-conviction dynamic allocation (`RACE-26`) bounded strictly by live `08:45 IST` per-broker funds and margin headroom.
- Enforced strictly intraday `MIS`-only automated trading at the Rust type level (`IntradayMisOrder`) plus AST/route fitness gate `ARCH-14` prohibiting automated `NRML`/`CNC`/overnight orders and any manual order-entry HTTP route.

---

#### `tf-p2-f13-t1` — Extend `m0024` Part 2 (5 Tables + RBAC + Reverse-FK `down()`)

- **Bead ID:** `tf-p2-f13-t1`
- **Parent:** `tf-p2-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C02, C03, C16 (`crates/app-migrations/src/m0024_tf_5yr_rules_premarket_top20_and_ratelimits.rs`)

##### Objective
Complete `m0024_tf_5yr_rules_premarket_top20_and_ratelimits.rs` (Part 2) adding the remaining `5` PostgreSQL 17 tables (`18` migrations / **`120` total tables**), least-privilege grants across all `4` SQL roles, and complete reverse-FK `down()`.

##### Description
Extend `m0024` created in `tf-p1-f14-t1` with these `5` tables in FK-safe order:
1. `premarket_broker_risk_plans` (`plan_id UUID PK`, `trade_date DATE NOT NULL`, `broker_id SMALLINT CHECK (broker_id IN (1,2,3))`, `fetched_at TIMESTAMPTZ NOT NULL`, `cash_paise BIGINT NOT NULL CHECK (cash_paise >= 0)`, `collateral_paise BIGINT NOT NULL CHECK (collateral_paise >= 0)`, `usable_margin_paise BIGINT NOT NULL`, `daily_loss_cap_paise BIGINT NOT NULL CHECK (daily_loss_cap_paise >= 0)`, `max_deployable_paise BIGINT NOT NULL`, `status CHECK IN ('DERIVED','STALE_FAIL_CLOSED','HALTED','SUPERSEDED')`, `plan_hash BYTEA CHECK (octet_length = 32)`, `UNIQUE (trade_date, broker_id, status)` partial/indexed).
2. `broker_conviction_rankings` (`ranking_id UUID PK`, `trade_date DATE NOT NULL`, `broker_id SMALLINT CHECK (broker_id IN (1,2,3))`, `rank_pos SMALLINT CHECK (rank_pos BETWEEN 1 AND 20)`, `instrument_key TEXT NOT NULL`, `regime_id TEXT NOT NULL`, `conviction_bps INT NOT NULL CHECK (conviction_bps BETWEEN 0 AND 10000)`, `allocated_margin_paise BIGINT NOT NULL CHECK (allocated_margin_paise >= 0)`, `allocation_state CHECK IN ('QUEUED','ALLOCATED','SKIPPED_MARGIN','SKIPPED_RULE','DRAINING')`, `snapshot_ts TIMESTAMPTZ NOT NULL`).
3. `short_margin_audit_logs` (`audit_id UUID PK`, `client_order_id CHAR(22) NOT NULL`, `broker_id SMALLINT CHECK (broker_id IN (1,2,3))`, `segment CHECK IN ('EQ','FO_INDEX','FO_STOCK','MCX')`, `rule_applied TEXT NOT NULL`, `base_margin_paise BIGINT NOT NULL`, `expiry_elm_paise BIGINT NOT NULL DEFAULT 0`, `tender_buffer_paise BIGINT NOT NULL DEFAULT 0`, `calendar_spread_benefit_paise BIGINT NOT NULL DEFAULT 0 CHECK (calendar_spread_benefit_paise = 0 OR segment = 'MCX')`, `hedge_leg_verified BOOL NOT NULL`, `evaluated_at TIMESTAMPTZ NOT NULL`).
4. `rate_limit_simulation_profiles` (`profile_id TEXT PK`, `broker_id SMALLINT CHECK (broker_id IN (1,2,3))`, `orders_per_sec_cap SMALLINT NOT NULL CHECK (orders_per_sec_cap <= 10)`, `otr_ratio_cap SMALLINT NOT NULL CHECK (otr_ratio_cap <= 35)`, `burst_limit SMALLINT NOT NULL`, `strike_warn_pct SMALLINT NOT NULL CHECK (strike_warn_pct = 80)`, `strike_max_count SMALLINT NOT NULL CHECK (strike_max_count = 3)`, `updated_at TIMESTAMPTZ NOT NULL`).
5. `rate_limit_audit_snapshots` (`snapshot_id UUID PK`, `run_mode CHECK IN ('BACKTEST','ML_TRAIN','PAPER','LIVE')`, `broker_id SMALLINT CHECK (broker_id IN (1,2,3))`, `window_start TIMESTAMPTZ NOT NULL`, `tokens_consumed INT NOT NULL`, `throttled_events INT NOT NULL`, `strike_count SMALLINT NOT NULL CHECK (strike_count BETWEEN 0 AND 3)`, `otr_peak_bps INT NOT NULL`, `cool_off_entered BOOL NOT NULL`).
Apply least-privilege RBAC across `tf_live_role`, `tf_paper_role`, `tf_autofactory_role` (read-only on `rate_limit_simulation_profiles`; zero writes to `premarket_broker_risk_plans`, `short_margin_audit_logs`), and `tf_tax_role` (`REVOKE ALL`). Drop all `8` `m0024` tables in reverse FK order in `down()`.

##### Context
Completes TrueFill's `18`-migration / `120`-table PostgreSQL 17 schema under `ARCH-07`.

##### Priority
`P0` (Blocks `tf-p2-f13-t2..t8` and `tf-p4-f11-t1`).

##### Dependencies
- `tf-p1-f14-t1` (`m0024` Part 1 `3` tables)
- `tf-p2-f2-t1` (C03 `m0012` RMS tables)
- `tf-p2-f3-t1` (C16 `m0012` policy tables)

##### Predecessors
- `tf-p1-f14-t1`, `tf-p2-f2-t1`, `tf-p2-f3-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `make check-migrations && psql "$DATABASE_URL" -Atc "SELECT count(*) FROM information_schema.tables WHERE table_schema='public' AND table_name IN ('historical_rule_change_events','autonomous_rule_updater_runs','contiguous_trading_windows','premarket_broker_risk_plans','broker_conviction_rankings','short_margin_audit_logs','rate_limit_simulation_profiles','rate_limit_audit_snapshots')" | grep -qx 8`

##### Activity Log
- `2026-12-29`: Leaf created completing `m0024` Part 2 (`8` tables in `m0024` -> `18` migrations / `120` total tables).

##### Decisions
- Enforced `calendar_spread_benefit_paise = 0` for `EQ`, `FO_INDEX`, and `FO_STOCK` directly in SQL `CHECK` constraint so zero unapproved calendar-spread offsets can ever be logged on NSE/BSE expiry/intraday legs.

---

#### `tf-p2-f13-t2` — Implement `08:45 IST` Pre-Market Per-Broker Live Funds & Fail-Closed Engine (`RACE-25`)

- **Bead ID:** `tf-p2-f13-t2`
- **Parent:** `tf-p2-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C03, C11, C16 (`crates/tf-rms/src/premarket_risk.rs`, `services/event-worker/src/jobs/premarket_risk_plan.rs`)

##### Objective
Implement the `08:45 IST` per-broker live funds fetch and fail-closed risk-plan derivation engine persisting immutable `premarket_broker_risk_plans` snapshots and preventing **`RACE-25`** (trading on stale, partial, or concurrent mid-fetch capital plans).

##### Description
At `08:45 IST` on every C10 trading session, fetch live funds, cash, and collateral balances from `Dhan=1`, `Zerodha=2`, and `Fyers=3`. Compute `usable_margin_paise`, `daily_loss_cap_paise`, and `max_deployable_paise` strictly using integer `i128` floor arithmetic respecting the `50:50` cash-to-collateral ratio and `<= 85%` peak-margin cap. Commit each broker's plan atomically under a per-`(trade_date, broker_id)` epoch version (`plan_hash = blake3(...)`) swapped lock-free into `ArcSwap<PremarketRiskSnapshot>`. If any broker fetch fails, times out (`> 10 s`), returns stale timestamps (`> 30 s`), or detects a concurrent overwrite (`RACE-25`), mark that broker `STALE_FAIL_CLOSED` (blocking `Opening` intents strictly for that broker while isolating healthy brokers) and fire a `C12` `P1` alert.

##### Context
Eliminates assumed static capital configs and closes `RACE-25` between pre-market risk derivation and `09:15 IST` market open order dispatch.

##### Priority
`P0` (Required for Top-20 allocator `tf-p2-f13-t6` and Chaos Drill `D19`).

##### Dependencies
- `tf-p2-f13-t1` (`premarket_broker_risk_plans` table)
- `tf-p2-f7-t2` (`LiveBrokerAccountState` live funds fetcher)

##### Predecessors
- `tf-p2-f13-t1`, `tf-p2-f7-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-rms premarket_risk::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for `08:45 IST` pre-market per-broker live funds fetch and fail-closed derivation engine (`RACE-25`).

##### Decisions
- Scoped `STALE_FAIL_CLOSED` per broker account so a Fyers MCX API timeout halts MCX openings without unnecessarily blocking healthy Dhan F&O or Zerodha EQ plans.

---

#### `tf-p2-f13-t3` — Implement `IntradayMisOrder` Typestate & `ARCH-14` Fitness Gate

- **Bead ID:** `tf-p2-f13-t3`
- **Parent:** `tf-p2-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C02, Arch (`crates/tf-oms/src/mis_typestate.rs`, `crates/arch-tests/tests/mis_only_and_no_manual_trade.rs`)

##### Objective
Enforce **intraday `MIS`-only automated execution** at compile time via the `IntradayMisOrder` typestate and add executable fitness test **`ARCH-14`** (`crates/arch-tests`) rejecting any automated `NRML`, `CNC`, overnight-carry emission, or manual trade-entry endpoint across the entire workspace.

##### Description
Define `IntradayMisOrder<State>` in `mis_typestate.rs` holding private validated `ProductType::Mis` with zero public constructor accepting `NRML`, `CNC`, `BO`, `CO`, or `MTF` for automated order dispatch (broker wire encoders accept `&IntradayMisOrder<Approved>` exclusively for automated opening legs; `RiskReducing` emergency flatten accepts matching leg product type solely to close accidental external/legacy positions). Author `ARCH-14` (`mis_only_and_no_manual_trade.rs`, bringing `crates/arch-tests` to `14` executable fitness tests `ARCH-01..ARCH-14`) scanning: (1) all non-test Rust sources under `crates/tf-*` and `services/*` for prohibited automated `ProductType::Nrml` / `ProductType::Cnc` order builders, and (2) all `api-gateway` routes and OpenAPI spec entries rejecting `/orders/manual` or discretionary `Buy Call` / `Sell Call` order handlers.

##### Context
Physically prevents TrueFill from accidentally opening overnight carried risk or exposing manual retail order-entry backdoors that bypass automated risk/CAS/policy gates.

##### Priority
`P0` (Hard compile-time and CI invariant; establishes `ARCH-14`).

##### Dependencies
- `tf-p2-f13-t1` (`m0024` Part 2)
- `tf-p2-f12-t1` (`MPP` collared marketable limit order contract)

##### Predecessors
- `tf-p2-f13-t1`, `tf-p2-f12-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms mis_typestate::tests:: && cargo test -p arch-tests --test mis_only_and_no_manual_trade`

##### Activity Log
- `2026-12-29`: Leaf created enforcing `IntradayMisOrder` typestate and `ARCH-14` fitness test (no automated NRML/CNC/overnight, zero manual order endpoints).

##### Decisions
- Retained `cnc_holdings` read-only fetch solely inside reconciliation/legacy-tax inspection while forbidding automated `CNC` or `NRML` order dispatch in `ARCH-14`.

---

#### `tf-p2-f13-t4` — Build Exact SEBI + Broker Short-Margin Engine (EQ / F&O / MCX)

- **Bead ID:** `tf-p2-f13-t4`
- **Parent:** `tf-p2-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C03 (`crates/tf-rms/src/short_margin.rs`)

##### Objective
Implement the exact SEBI + broker intraday short-margin engine covering EQ `max(VaR + ELM, 20%)`, F&O **`+2%` expiry ELM** with **zero calendar-spread benefit** on both index and stock derivatives, MCX tender/energy delivery buffers, and mandatory **Hedge-Leg-First** verification logged to `short_margin_audit_logs`.

##### Description
Add `compute_short_margin_paise(intent, market_ctx, rules_snapshot) -> Result<ShortMarginAudit, RmsError>` in `short_margin.rs` using pure `i128` integer arithmetic (`ARCH-09` zero floats):
- **EQ intraday short (`Zerodha=2`):** require `max(VaR + ELM, 20% of notional)` and block excluded `T2T`/`PCA`/`ASM`/`GSM` stocks via `tf-rules::exclusions`.
- **F&O index & stock (`Dhan=1`):** add `+2%` extreme loss margin (`ELM`) on expiry day for short options; enforce **zero calendar-spread margin benefit (`0 paise`)** on expiry/intraday calculations for both index and stock F&O per current SEBI rules; require confirmed `HedgeLegFirst` long-leg fill before releasing short-leg dispatch.
- **MCX (`Fyers=3`):** apply tender-period escalating margin ramps and energy-contract volatility buffers from C10.
Persist every evaluation atomically to `short_margin_audit_logs`.

##### Context
Prevents peak-margin shortfall penalties across short EQ, short index/stock options, and MCX futures/options on volatile expiry and tender sessions.

##### Priority
`P0` (Required for `tf-p2-f13-t6` Top-20 margin sizing and Chaos Drill `D19`).

##### Dependencies
- `tf-p2-f13-t1` (`short_margin_audit_logs` table)
- `tf-p2-f13-t3` (`IntradayMisOrder` typestate)
- `tf-p2-f2-t4` (Base SPAN + 50:50 + peak-margin calculator)
- `tf-p1-f14-t3` (Historical expiry shifts & fee/tax rules)

##### Predecessors
- `tf-p2-f13-t1`, `tf-p2-f13-t3`, `tf-p2-f2-t4`, `tf-p1-f14-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-rms short_margin::tests::`

##### Activity Log
- `2026-12-29`: Leaf created implementing EQ `max(VaR+ELM,20%)`, F&O `+2%` expiry ELM with zero calendar-spread benefit for index & stock, MCX tender/energy buffers, and Hedge-Leg-First.

##### Decisions
- Hard-denied calendar-spread offset on both index and stock F&O in both Rust and SQL `CHECK` constraint so backtest and live margins remain strictly conservative.

---

#### `tf-p2-f13-t5` — Enforce Zero-CAS Window Hard Gate & `15:05/15:00/22:55 IST` Auto-Flat

- **Bead ID:** `tf-p2-f13-t5`
- **Parent:** `tf-p2-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C02, C09, C16 (`crates/tf-constraints/src/cas_gate.rs`, `crates/tf-kernel/src/auto_flat.rs`)

##### Objective
Enforce a hard **zero-CAS (Call Auction / Closing Auction Session) window gate** across `C02`, `C09`, and `C16`, paired with deterministic intraday hard auto-flat cutoffs at **`15:05 IST` (Zerodha EQ)**, **`15:00 IST` (Dhan F&O)**, and **`22:55 IST` (Fyers MCX, US-DST aware)**.

##### Description
Add `cas_gate.rs` returning `BlockReason::CasWindowLockout` on any opening, modify, or non-emergency order during exchange pre-open/CAS/closing-auction windows sourced from C10 `market_session_slots`. Wire `auto_flat.rs` into the C09 deterministic clock tick step so at:
- **`15:00 IST`** (Dhan F&O): reject new openings earlier per buffer, cancel all working entry orders, and execute escalating collared `MPP` flatten on every open F&O position (with short-leg-first / risk-reducing priority preserving hedge until short closes).
- **`15:05 IST`** (Zerodha EQ): execute mandatory `MIS` auto-flat strictly ahead of broker RMS square-off penalties (avoiding closing auction volatility).
- **`22:55 IST`** (Fyers MCX, adjusting automatically for US-DST session end via `tf_core::time`): flatten all intraday MCX positions before session close.
Zero `RiskReducing`/`EmergencyFlatten` orders are ever blocked by the CAS gate during emergency unwinds.

##### Context
Guarantees zero accidental carry past session close, zero broker auto-square-off charges, and zero distorted fills inside Indian Call Auction / Closing Auction windows.

##### Priority
`P0` (Critical intraday survival invariant tested by Chaos Drill `D20`).

##### Dependencies
- `tf-p2-f13-t3` (`IntradayMisOrder` typestate)
- `tf-p2-f12-t6` (Reconnect barrier, NTP check & base cutoff harness)

##### Predecessors
- `tf-p2-f13-t3`, `tf-p2-f12-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-constraints cas_gate::tests:: && cargo test -p tf-kernel auto_flat::tests::`

##### Activity Log
- `2026-12-29`: Leaf created enforcing zero-CAS window hard gate in C02/C09/C16 and hard auto-flat at `15:05/15:00/22:55 IST`.

##### Decisions
- Ordered F&O auto-flat (`15:00 IST`) ahead of EQ auto-flat (`15:05 IST`) and placed both strictly outside closing auction windows so broker-initiated square-off fees never occur.

---

#### `tf-p2-f13-t6` — Build Top-20 Regime-Conditioned Conviction Scorer & `RACE-26` Allocator

- **Bead ID:** `tf-p2-f13-t6`
- **Parent:** `tf-p2-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C03, C06, C16 (`crates/tf-constraints/src/top20_allocator.rs`, `crates/tf-rms/src/conviction_scorer.rs`)

##### Objective
Supersede `ADR-C16-04` (`MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`) with a deterministic **Top-20 conviction scorer** conditioned on live `C06` market regime & structure and a decreasing-conviction margin allocator guarded against **`RACE-26`**.

##### Description
In `conviction_scorer.rs`, score eligible non-excluded symbols per broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`) strictly in integer bps (`0..=10000`) conditioned on live `C06` regime label, volatility state, market structure trend/range alignment, liquidity depth, and post-Budget-2026 cost-hurdle edge, persisting the ranked Top-20 queue into `broker_conviction_rankings`. In `top20_allocator.rs`, allocate available `premarket_broker_risk_plans.max_deployable_paise` strictly in **decreasing conviction order** (`rank 1 -> 20`), checking `short_margin.rs` per candidate and skipping candidates that exceed remaining headroom (`SKIPPED_MARGIN`). Serialize allocation mutations under an atomic `(trade_date, broker_id, epoch)` Compare-And-Swap reservation table preventing **`RACE-26`** (two concurrent signals double-spending the same broker's margin pool).

##### Context
Allows high-conviction diversification across multiple eligible intraday instruments per broker strictly within verified live capital instead of an artificially rigid 1-symbol ceiling.

##### Priority
`P0` (Supersedes `ADR-C16-04` cleanly and eliminates `RACE-26` margin double-spend).

##### Dependencies
- `tf-p2-f13-t1` (`broker_conviction_rankings` table)
- `tf-p2-f13-t2` (`08:45 IST` pre-market risk plan)
- `tf-p2-f13-t4` (SEBI+broker short-margin engine)
- `tf-p2-f7-t3` (Prior single-symbol lock replaced cleanly while keeping `StrategyCapitalSpec` floor scaling)

##### Predecessors
- `tf-p2-f13-t1`, `tf-p2-f13-t2`, `tf-p2-f13-t4`, `tf-p2-f7-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-rms conviction_scorer::tests:: && cargo test -p tf-constraints top20_allocator::tests::`

##### Activity Log
- `2026-12-29`: Leaf created superseding `ADR-C16-04` with regime-conditioned Top-20 conviction scorer and decreasing-conviction `RACE-26` margin allocator.

##### Decisions
- Kept deterministic integer-bps tie-breaking (`conviction_bps DESC, instrument_key ASC`) so concurrent replay across Backtest, Paper, and Live produces identical Top-20 allocations (`0 paise` drift).

---

#### `tf-p2-f13-t7` — Build Unified Broker Rate-Limit Simulator (80% 3-Strike, `<10/s`, `OTR 35:1`)

- **Bead ID:** `tf-p2-f13-t7`
- **Parent:** `tf-p2-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01, C02, C09 (`crates/tf-brokers/src/rate_limit_sim.rs`, `crates/tf-oms/src/rate_limit_hook.rs`)

##### Objective
Implement one shared Zerodha/Dhan/Fyers token-bucket rate-limit simulator enforcing the **80% 3-strike cool-off guard**, **SEBI `< 10 orders/s` hard ceiling**, and **`OTR 35:1` cap** wired identically into **Backtest, ML training, Paper, and Live**.

##### Description
Build `UnifiedRateLimitGovernor` inside `rate_limit_sim.rs` driven solely by the deterministic C09 clock (`jiff` / sim-time nanos, zero `std::time::Instant` on hot path) and seeded from `rate_limit_simulation_profiles`. Enforce per-broker token buckets strictly `< 10/s` (default operational cap `8/s` leaving emergency flatten reserve), track `80%` window utilization (`strike_count += 1`; at `3` consecutive strikes enter deterministic cool-off blocking non-risk-reducing entries), and integrate `OTR 35:1` ratio tracking from `tf-p2-f12-t5`. Persist rolling telemetry into `rate_limit_audit_snapshots` across all 4 run modes (`BACKTEST`, `ML_TRAIN`, `PAPER`, `LIVE`) so strategies trained or backtested under unrealistic burst order rates are throttled identically before reaching live money.

##### Context
Eliminates sim-to-live gap caused by chase ladders or micro-scalpers flooding broker REST APIs beyond SEBI retail algo limits.

##### Priority
`P0` (Required for sim-to-live fidelity and Chaos Drill `D20`).

##### Dependencies
- `tf-p2-f13-t1` (`rate_limit_simulation_profiles` & `rate_limit_audit_snapshots`)
- `tf-p2-f12-t5` (SEBI `OTR 35:1` hard brake)

##### Predecessors
- `tf-p2-f13-t1`, `tf-p2-f12-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers rate_limit_sim::tests:: && cargo test -p tf-oms rate_limit_hook::tests::`

##### Activity Log
- `2026-12-29`: Leaf created unifying Zerodha/Dhan/Fyers 80% 3-strike guard and SEBI `<10/s` `OTR 35:1` token-bucket simulator across Backtest, ML training, Paper, and Live.

##### Decisions
- Reserved dedicated emergency priority tokens strictly for `RiskReducing`/`EmergencyFlatten` so a 3-strike opening cool-off never delays stop-loss or `15:00/15:05/22:55 IST` auto-flat exits.

---

#### `tf-p2-f13-t8` — Implement Chaos Drills `D19` & `D20` (20/20 Pass) & Post-Budget-2026 Regression

- **Bead ID:** `tf-p2-f13-t8`
- **Parent:** `tf-p2-f13`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C03, C20 (`crates/tf-chaos/src/drills/d19_d20.rs`, `crates/tf-rms/tests/post_budget_2026_cost_hurdle.rs`)

##### Objective
Implement C20 Chaos Drills **`D19`** (stale `08:45 IST` funds `RACE-25` + concurrent Top-20 margin double-spend `RACE-26` + expiry `+2%` ELM shortfall) and **`D20`** (CAS window entry lockout + `15:00/15:05/22:55 IST` auto-flat + `80%` 3-strike `<10/s` rate-limit cool-off), achieving **`20/20` passing chaos drills (`D01..D20`)**, plus the Post-Budget-2026 cost-hurdle regression suite.

##### Description
Add deterministic loopback drills in `d19_d20.rs`:
- **`D19`:** Inject Fyers `08:45 IST` timeout (`STALE_FAIL_CLOSED` isolating MCX while Dhan/Zerodha stay open), spawn `16` concurrent Top-20 allocation signals verifying zero margin double-spend (`RACE-26`), and trigger an expiry-day index/stock short verifying `+2%` ELM + `0 paise` calendar-spread offset + `HedgeLegFirst`.
- **`D20`:** Inject entry orders inside a C10 CAS window asserting `BlockReason::CasWindowLockout`, advance deterministic clock across `15:00/15:05/22:55 IST` verifying `0` remaining open positions, and blast `12 orders/s` across mock brokers asserting `80%` 3-strike cool-off and hard `<10/s` enforcement while emergency flatten completes.
Add `post_budget_2026_cost_hurdle.rs` proving strategies with marginal gross alpha fail exact post-Budget-2026 STT/CTT/True-to-Label break-even hurdles while high-edge fixtures pass with `0 paise` drift.

##### Context
Exit-gate proof for Feature `tf-p2-f13`, expanding C20 exam coverage from `18/18` to **`20/20` (`D01..D20`)**.

##### Priority
`P0` (Exit-gate proof for `tf-p2-f13` and updated `P2-G5` `20/20` chaos exam).

##### Dependencies
- `tf-p2-f13-t2` (`08:45 IST` risk plan `RACE-25`)
- `tf-p2-f13-t3` (`IntradayMisOrder` & `ARCH-14`)
- `tf-p2-f13-t4` (SEBI+broker short-margin engine)
- `tf-p2-f13-t5` (Zero-CAS & auto-flat)
- `tf-p2-f13-t6` (Top-20 allocator `RACE-26`)
- `tf-p2-f13-t7` (Unified rate-limit simulator)
- `tf-p2-f12-t10` (`D17..D18` runner harness)
- `tf-p1-f14-t6` (2021–2026 rule seed & contiguous windows)

##### Predecessors
- `tf-p2-f13-t2`, `tf-p2-f13-t3`, `tf-p2-f13-t4`, `tf-p2-f13-t5`, `tf-p2-f13-t6`, `tf-p2-f13-t7`, `tf-p2-f12-t10`, `tf-p1-f14-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-chaos d19_premarket_top20_margin d20_cas_autoflat_ratelimit && cargo test -p tf-rms --test post_budget_2026_cost_hurdle && cargo run -p tf-chaos-runner -- --all-drills --seed 20261229`

##### Activity Log
- `2026-12-29`: Leaf created implementing C20 Chaos Drills `D19` & `D20` (`20/20` drills passing) and Post-Budget-2026 cost-hurdle regression suite.

##### Decisions
- Verified all `20/20` drills inside the loopback-only `tf-chaos-runner` (`ARCH-03`) with fixed seed `20261229` so regressions remain reproducible bit-for-bit in CI.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Upstream Input:** [P1_f14_c10_5yr_historical_rules_and_auto_updater.md](../phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md) | [P2_f12_execution_hardening_and_chaos_d15_d18.md](P2_f12_execution_hardening_and_chaos_d15_d18.md)
- **Downstream Consumer:** [P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md](../phase4/P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md)
