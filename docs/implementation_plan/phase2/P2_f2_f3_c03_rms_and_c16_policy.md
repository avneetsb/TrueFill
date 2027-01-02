# TrueFill Implementation Plan — Phase 2 (`tf-p2-f2`, `tf-p2-f3`): C03 Indian RMS/SPAN & C16 Policy (`m0012`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p2-f2, tf-p2-f3` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P2_F2["tf-p2-f2\n(Atomic Leaf Beads)"]
  TF_P2_F3["tf-p2-f3\n(Atomic Leaf Beads)"]
  TF_P2_F2 --> TF_P2_F3
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P2_F2 f0
  class TF_P2_F3 f1
```

---
### Feature `tf-p2-f2` — Build C03 Indian RMS and charges

#### `tf-p2-f2` — Build C03 Indian RMS engine
- **Bead ID:** `tf-p2-f2`
- **Parent:** `tf-p2`
- **Type:** `feature`
- **Estimated Effort:** `6 atomic tasks (~30 min total)`
- **Research Completed:** `yes`
- **Owning Component(s):** `C03` (`crates/tf-rms`, `crates/app-migrations`, `services/event-worker`, `services/api-gateway`)

##### Objective
Implement TrueFill's Indian exchange risk engine: `m0012` RMS tables, streaming `< 20 MB` RAM `.spn` parser, 3-broker (`Dhan`, `Zerodha`, `Fyers`) basket-margin fallback (`+10%` haircut), `LiveBrokerAccountState` freshness check (`<= 5 s` pre-order, `> 30 s` `StaleBrokerCapital`), 16-scenario SPAN + 50:50 collateral + 4-snapshot peak margin (`<= 85%`), `7×3` Black-76 stress + delivery ramp, and exact `i128 -> Paise` statutory charges (`±₹0.05`).

##### Description
Delivers `tf-rms` pure deterministic crate (zero floats in `charges.rs` per `ARCH-09`, zero `tokio`/`sqlx`/`HashMap` per `ARCH-01`), `m0012` C03 tables, pre-trade 5-level hard gate (`< 20 µs` p99) with full SEBI pre-trade compliance (`50:50`, 4-snapshot peak margin `<= 85%`, hedge-first, freeze-qty, read-only CNC holdings check), prior `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` (**superseded in `tf-p2-f13-t6` by Top-20 decreasing-conviction allocator `RACE-26`**; intraday `MIS`-only enforced by `IntradayMisOrder` & `ARCH-14`), intraday escalation hysteresis FSM, and `>= 30` anonymized 3-broker golden contract-note fixtures.

##### Context
- Spec: [C03_indian_rms_span_charges.md](../../spec/components/C03_indian_rms_span_charges.md), [C03 Sub-Spec](../../spec/subspecs/C03_span_16_scenario_and_indian_charges_tables.md).

##### Priority
`P0`

##### Dependencies
- `tf-p1-f1-t6` (C10 fee schedules, ban lists, expiry calendars), `tf-p1-f6-t6` (C13 Bronze `.spn` drop path), `tf-p1-f5-t6` (C01 `tf-black76` & broker `margins()`).

##### Predecessors
- `tf-p1-f1-t6`, `tf-p1-f5-t6`, `tf-p1-f6-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f2`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-rms --all-targets && make check-migrations`

##### Activity Log
- `2026-12-27`: Decomposed `tf-p2-f2` into 6 atomic task beads `tf-p2-f2-t1..t6`.

##### Decisions
- Enforced `ARCH-09` zero-float rule inside `tf-rms::charges` and `is_virtual_netting == true -> ChargeBreakdown::ZERO`.

---

#### `tf-p2-f2-t1` — Add C03 m0012 RMS tables migration
- **Bead ID:** `tf-p2-f2-t1`
- **Parent:** `tf-p2-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C03` (`crates/app-migrations/src/m0012_tf_rms_and_policy_constraints.rs`)

##### Objective
Create the 4 C03 RMS tables inside reversible migration `m0012_tf_rms_and_policy_constraints.rs` with `BIGINT` `Paise(i64)` columns and exact indexes.

##### Description
Add `rms_span_files` (`UNIQUE (exchange, effective_date, session_slot)`, `sha256_hex CHAR(64)`), `rms_limit_profiles` (5 levels, `direction_policy CHECK`, `UNIQUE (level, target_key)`), `rms_broker_margin_snapshots` (`idx_rms_margin_acct_ts`, `anomaly_discarded BOOLEAN`), and `rms_risk_events` (`idx_rms_risk_events_ts`, `BRIN` index on `ts_ns`). Pair cleanly inside `m0012` with C16 table creation (`tf-p2-f3-t1`) so `down()` drops C16 then C03 in reverse order.

##### Context
- Schema DDL: [C03_indian_rms_span_charges.md](../../spec/components/C03_indian_rms_span_charges.md) §6.3, [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) §2.2 row `m0012`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f1-t1` (sequential migration slot after `m0011`).

##### Predecessors
- `tf-p2-f1-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f2-t1`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p app-migrations -- m0012_rms_tables`

##### Activity Log
- `2026-12-27`: Created atomic bead for the 4 C03 tables in `m0012`.

##### Decisions
- Kept C03 (`rms_*`) and C16 (`user_policies`, `policy_*`) in shared migration `m0012` matching the exact `17`-migration map (`m0007..m0023`).

---

#### `tf-p2-f2-t2` — Build streaming quick-xml SPAN parser
- **Bead ID:** `tf-p2-f2-t2`
- **Parent:** `tf-p2-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C03` (`crates/tf-rms/src/span/parser.rs`)

##### Objective
Implement a streaming `quick-xml 0.37` + `zip 9.10.1` (with `app_storage::LocalFsBlobStore` built-in `path.ancestors()` member guard) NCL/ICCL/MCXCCL `.spn` XML parser converting 200 MB exchange archives into `SpanSnapshot` using `< 20 MB` peak RAM.

##### Description
Verify ZIP CRC32 (`crc32fast`) and SHA-256 digest (`sha2`), stream XML tokens without building a DOM tree, extract `<pointInTime>`, `<ccDef>`, `<intraTiers>`, `<dSpread>`, `<somRate>`, `<futPf>`, and `<oopPf>` 16-scenario arrays (`ra[1..16]`) plus composite delta (`delta_1e4`), convert directly to `Paise(i64)` (`* 100`), and store in `BTreeMap<InstrumentKey, SpanRiskArray>`. Return typed `RmsError::InvalidSpanXml` on malformed files. Add peak-memory test confirming `< 20 MB` RSS delta on a 200 MB synthetic `.spn` fixture.

##### Context
- XML mapping: [C03 Sub-Spec](../../spec/subspecs/C03_span_16_scenario_and_indian_charges_tables.md) §1.1.
- Spike baseline: `tf-p0-f3-t8` (Phase 0 `quick-xml` spike).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f3-t8` (Phase 0 NCL `.spn` `quick-xml` spike), `tf-p1-f6-t6` (C13 Bronze `.spn` archive URI).

##### Predecessors
- `tf-p2-f2-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f2-t2`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-rms --lib span::parser`

##### Activity Log
- `2026-12-27`: Created atomic bead for streaming `.spn` XML parser (`< 20 MB` RAM).

##### Decisions
- Used `zip 9.10.1` (`deflate`) + `quick-xml 0.37` streaming event reader to avoid legacy `zip 0.6.6` advisories and DOM OOM spikes.

---

#### `tf-p2-f2-t3` — Implement 3-broker basket calibration fallback
- **Bead ID:** `tf-p2-f2-t3`
- **Parent:** `tf-p2-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C03` (`crates/tf-rms/src/span/calibration.rs`, `services/event-worker/src/jobs/span_sync.rs`)

##### Objective
Implement the 2-stage missing-SPAN fallback combining prior-day `.spn` buffer (`+15%`) with 3-broker (`Dhan`, `Zerodha`, `Fyers`) basket-margin REST calibration applying a conservative `+10%` haircut, plus `LiveBrokerAccountState` freshness enforcement (`15 s` poll, `<= 5 s` pre-order, `> 30 s` fail-closed `BlockReason::StaleBrokerCapital`).

##### Description
When today's `BEGIN_DAY` `.spn` fails download (`<= 2` trading days stale), load prior-day `SpanSnapshot` with `+15%` (`1500 bps`) buffer AND query authenticated segment-locked broker basket-margin endpoints (`Dhan /margincalculator`, `Zerodha /margins/basket`, `Fyers` margin endpoint; AngelOne & Upstox pruned), applying a conservative `+10%` (`1000 bps`) haircut multiplier (`cal_factor = max(1_000, broker_basket / local_span * 1_100)`) while firing C12 `P1`. When staleness exceeds `rms.span.max_stale_trading_days` (`2`), return `RiskRejectCode::StaleSpanParameters` blocking all new F&O entries with C12 `P0`. Verify live funds/holdings freshness via `LiveBrokerAccountState`: `> 30 s` stale fails closed with `BlockReason::StaleBrokerCapital`.

##### Context
- Spec: [C03_indian_rms_span_charges.md](../../spec/components/C03_indian_rms_span_charges.md) `PRE-C03-01`, [RUST_ECOSYSTEM_AND_FEASIBILITY.md](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) line 207.

##### Priority
`P1`

##### Dependencies
- `tf-p2-f2-t2`, `tf-p1-f5-t6` (C01 broker margin REST endpoints).

##### Predecessors
- `tf-p2-f2-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f2-t3`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-rms --lib span::calibration`

##### Activity Log
- `2026-12-27`: Created atomic bead for 5-broker basket-margin calibration fallback (`+10%` haircut).
- `2026-12-28`: Updated to 3 segment-locked brokers (`Dhan`, `Zerodha`, `Fyers`) and `LiveBrokerAccountState` freshness check (`StaleBrokerCapital`).

##### Decisions
- Enforced conservative `+10%` haircut on broker-calibrated fallback and hard entry block past `2` stale trading days.

---

#### `tf-p2-f2-t4` — Implement SPAN collateral peak calculators
- **Bead ID:** `tf-p2-f2-t4`
- **Parent:** `tf-p2-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C03` (`crates/tf-rms/src/span/{calculator,incremental}.rs`, `collateral.rs`, `peak_margin.rs`)

##### Objective
Implement the 16-scenario SPAN + Exposure calculator, incremental hedge-close guard, SEBI 50:50 cash-collateral dual-truth sync, and 4-snapshot intraday peak-margin simulator.

##### Description
Implement `ScanningRisk`, `InterMonthSpread`, `ShortOptionMin`, `NOV`, `TotalSpan`, `ExposureMargin` (`1/3` rate on matched futures calendar spreads), upfront long-option cash rule (`InsufficientCashForOptionBuy`), `HedgeCloseViolatesMargin` guard, and `effective_used = max(local, broker)` with `> 50%` glitch-discard (`anomaly_discarded`) + `> 5%` drift `P2` alert. Implement `peak_margin.rs` sampling 4 deterministic timestamps per NSE/BSE/MCX session via C09 Stream `2` `ChaCha8Rng` and computing `50/100/500 bps` SEBI penalty slabs. Assert exact worked fixture: Naked Strangle `₹1,47,009.00` vs Hedged Iron Condor `₹1,08,819.75` (`-51.95%` SPAN).

##### Context
- Worked math: [C03 Sub-Spec](../../spec/subspecs/C03_span_16_scenario_and_indian_charges_tables.md) §1.3 & §2.
- Spec: [C03_indian_rms_span_charges.md](../../spec/components/C03_indian_rms_span_charges.md) `FR-C03-02..04`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f2-t2`

##### Predecessors
- `tf-p2-f2-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f2-t4`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-rms --lib span::calculator collateral peak_margin`

##### Activity Log
- `2026-12-27`: Created atomic bead for 16-scenario SPAN, 50:50 sync, and 4-snapshot peak margin.

##### Decisions
- Enforced exact ceiling integer math `required_cash_half = (overnight_margin + 1) / 2` and `5000`-case `proptest` on collateral ratios.

---

#### `tf-p2-f2-t5` — Implement stress matrix regulatory guards
- **Bead ID:** `tf-p2-f2-t5`
- **Parent:** `tf-p2-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C03` (`crates/tf-rms/src/{stress,guards,gate,escalation}.rs`)

##### Objective
Implement the `7×3` Spot×IV Black-76 stress matrix, physical delivery ramp (`T-4..T-0`), ITM expiry STT trap guard, MWPL ban check, fat-finger collar, and `< 20 µs` 5-level pre-trade hard gate.

##### Description
Evaluate `[-1000, -500, -200, 0, +200, +500, +1000]` bps spot × `[-2000, 0, +2000]` bps relative IV shocks using `tf-black76` (`< 100 µs` for 100 legs), aggregate net Delta/Gamma/Vega/Theta, implement single-stock expiry delivery ramp (`10%/25%/45%/70%/100%`) + `15:00 IST` ITM option alert / `15:25 IST` auto-close hook, full SEBI pre-trade compliance (`50:50` cash:collateral, 4-snapshot peak margin `<= 85%`, hedge-first, freeze-qty, CNC holdings check preventing short delivery), `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` (`BlockReason::BrokerSingleSymbolLock`), MWPL ban blocking `Opening`/`ScaleIn` while allowing `RiskReducing`/`EmergencyFlatten`, fat-finger price collar (`300/1500/3000 bps`), and escalation hysteresis (`75%/68%` Warn, `90%` Block, `98%` AutoFlatten).

##### Context
- Spec: [C03_indian_rms_span_charges.md](../../spec/components/C03_indian_rms_span_charges.md) `FR-C03-05..07`, `NFR-C03-01..03`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f2-t4`, `tf-p1-f5-t6` (`tf-black76`).

##### Predecessors
- `tf-p2-f2-t4`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f2-t5`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-rms --lib stress guards gate escalation`

##### Activity Log
- `2026-12-27`: Created atomic bead for `7×3` stress matrix, delivery ramp, and 5-level hard gate.

##### Decisions
- Clamped shocked IV strictly to `[0.01, 5.00]` with fallback to ATM IV (`stale_iv_flag = true`) so stress matrix can never produce `NaN`.

---

#### `tf-p2-f2-t6` — Implement exact i128 statutory charges
- **Bead ID:** `tf-p2-f2-t6`
- **Parent:** `tf-p2-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C03` (`crates/tf-rms/src/charges.rs`, `crates/tf-rms/tests/charges_golden_3brokers.rs`)

##### Objective
Implement zero-float `i128 -> Paise(i64)` Indian statutory charges across all 6 segments with `is_virtual_netting -> ₹0` short-circuit and `>= 30` 3-broker (`Dhan`, `Zerodha`, `Fyers`) golden contract-note tests (`±₹0.05`).

##### Description
Compute `brokerage_paise` (flat ₹20 booked once on first fill of `broker_order_id`), `stt_ctt_paise` (date-versioned from C10, including `2024-09-30` vs `2024-10-01` STT switch and `0.125%` ITM option exercise on intrinsic value / pre-2019 contract value), `exchange_txn_paise`, `sebi_fee_paise`, `ipft_paise`, `stamp_duty_paise` (BUY-side only), and `gst_paise = (gst_base * 1800 + 5000) / 10_000` where `gst_base` excludes STT/CTT and Stamp Duty. Short-circuit immediately to `ChargeBreakdown::ZERO` when `is_virtual_netting == true`. Verify `>= 30` golden contract notes across `Dhan` (F&O), `Zerodha` (EQ), and `Fyers` (MCX) within `±5 paise` (`±₹0.05`).

##### Context
- Spec: [C03_indian_rms_span_charges.md](../../spec/components/C03_indian_rms_span_charges.md) `FR-C03-08`, `ARCH-09` (no `f32`/`f64` inside `charges.rs`).

##### Priority
`P0`

##### Dependencies
- `tf-p2-f2-t1`, `tf-p1-f1-t6` (C10 `bitemporal_fee_schedules`).

##### Predecessors
- `tf-p2-f2-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f2-t6`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-rms --test charges_golden_3brokers`

##### Activity Log
- `2026-12-27`: Created atomic bead for exact `i128 -> Paise` charges and golden tests.
- `2026-12-28`: Scoped golden contract notes to 3 segment-locked brokers (`Dhan`, `Zerodha`, `Fyers`).

##### Decisions
- Enforced half-up integer rounding `(num + den / 2) / den` and zero floating-point types via `ARCH-09`.

---

---

### Feature `tf-p2-f3` — Build C16 user constraints engine

#### `tf-p2-f3` — Build C16 policy engine
- **Bead ID:** `tf-p2-f3`
- **Parent:** `tf-p2`
- **Type:** `feature`
- **Estimated Effort:** `5 atomic tasks (~25 min total)`
- **Research Completed:** `yes`
- **Owning Component(s):** `C16` (`crates/tf-constraints`, `crates/app-migrations`, `services/api-gateway`)

##### Objective
Implement the operator's 5-domain Trading Constitution (`PolicySet`) with `< 5 µs` flat `EffectivePolicyTable` evaluation, `Strictest-Wins` composition, Anti-Tilt `is_loosening` lock, `RiskReducing` exemptions, and historical dry-run API.

##### Description
Delivers the 3 C16 tables inside `m0012`, pure `crates/tf-constraints` (zero `SystemTime`/`Instant`/`HashMap`/`tokio` per `ARCH-01`), TOTP-protected policy activation routes returning `409 Conflict` (`ERR_POLICY_ANTI_TILT_ACTIVE`) on mid-session loosening, and `POST /api/v1/policies/dry-run`.

##### Context
- Spec: [C16_user_constraints_policy_engine.md](../../spec/components/C16_user_constraints_policy_engine.md).

##### Priority
`P0`

##### Dependencies
- `tf-p2-f2-t4` (C03 `RmsBaselinePolicy` `P_RMS`), `tf-p1-f1-t6` (C10 exchange session state + lot sizes).

##### Predecessors
- `tf-p2-f2-t4`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f3`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-constraints --all-targets && make check-migrations`

##### Activity Log
- `2026-12-27`: Decomposed `tf-p2-f3` into 5 atomic task beads `tf-p2-f3-t1..t5`.

##### Decisions
- Enforced server-side Anti-Tilt lock failing closed (`OPEN`) if C10 session state is unreachable within `250 ms`.

---

#### `tf-p2-f3-t1` — Add C16 m0012 policy tables migration
- **Bead ID:** `tf-p2-f3-t1`
- **Parent:** `tf-p2-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C16` (`crates/app-migrations/src/m0012_tf_rms_and_policy_constraints.rs`)

##### Objective
Add the 3 C16 policy tables to `m0012_tf_rms_and_policy_constraints.rs` enforcing single-active policy uniqueness and 32-byte `policy_hash` checks.

##### Description
Create `user_policies` (`schema_version = 1`, `status CHECK`, `policy_hash BYTEA CHECK (octet_length = 32)`, partial unique index `uq_user_policies_single_active ON user_policies ((1)) WHERE status = 'ACTIVE'`), `policy_change_log` (`reason >= 8` chars, `is_loosening`, `outcome CHECK`, `totp_verified`), and `policy_runtime_state` (`PRIMARY KEY (trading_date, scope_type, scope_id)`, `last_wal_seq_id`). Verify `m0012` `up -> down -> up` cleanly across all 7 tables (4 C03 + 3 C16).

##### Context
- Schema DDL: [C16_user_constraints_policy_engine.md](../../spec/components/C16_user_constraints_policy_engine.md) §6.3.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f2-t1`

##### Predecessors
- `tf-p2-f2-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f3-t1`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p app-migrations -- m0012_policy_single_active_unique`

##### Activity Log
- `2026-12-27`: Created atomic bead for the 3 C16 tables in `m0012`.

##### Decisions
- Enforced single-active row strictly in PostgreSQL via partial unique index `uq_user_policies_single_active`.

---

#### `tf-p2-f3-t2` — Define 5-domain PolicySet bounds validator
- **Bead ID:** `tf-p2-f3-t2`
- **Parent:** `tf-p2-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C16` (`crates/tf-constraints/src/{schema,validate}.rs`)

##### Objective
Implement the 5-domain `PolicySet` Rust schema with canonical BLAKE3 `policy_hash` computation, cross-field bounds validation, and shadowed-rule warning detection.

##### Description
Implement `CapitalPolicy`, `RiskLossPolicy`, `TradeBehaviorPolicy`, `AutonomyPolicy`, `ResearchBudgetPolicy`, `PolicyRule`, `PolicySet` (`schema_version = 1`, `global`, `by_broker`, `by_strategy`), and `validate()` checking `max_daily_loss <= max_weekly_loss <= max_monthly_loss <= total_deployable_capital`, non-overlapping sorted `TimeWindowIst` intervals, every `[min..max]` bound from C16 §2.3, and shadowed override diagnostics (e.g., strategy cap exceeding global cap).

##### Context
- Spec: [C16_user_constraints_policy_engine.md](../../spec/components/C16_user_constraints_policy_engine.md) `FR-C16-01`, §2.3, §6.2.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t8` (`tf-core` types).

##### Predecessors
- `tf-p2-f3-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f3-t2`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-constraints --lib schema validate`

##### Activity Log
- `2026-12-27`: Created atomic bead for 5-domain `PolicySet` schema and validator.

##### Decisions
- Used canonical JSON serialization sorted via `BTreeMap` / `BTreeSet` before BLAKE3 hashing for cross-platform hash parity.

---

#### `tf-p2-f3-t3` — Compile flat EffectivePolicyTable evaluator
- **Bead ID:** `tf-p2-f3-t3`
- **Parent:** `tf-p2-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C16` (`crates/tf-constraints/src/{intersect,evaluator,runtime_state}.rs`)

##### Objective
Compile the 4-layer intersection `P_RMS ∩ P_Global ∩ P_Broker ∩ P_Strategy` into a flat zero-alloc `EffectivePolicyTable` evaluating `evaluate_order_intent()` in `< 5 µs` p99.

##### Description
Implement exact `Strictest-Wins` operators (`min` caps, `max` floors, `&&` booleans, `min_by_rank` autonomy, interval/allowlist intersection, blocklist union, pointwise `min` drawdown ladder). Implement `PolicyRuntimeState` with rolling 3,600s entry ring buffer on C09 deterministic `Clock`, consecutive-loss cool-off timer, and `evaluate()` returning `ConstraintDecision::{Allow, ClampQty, RequireApproval, Block}` while flooring clamped quantities to C10 `lot_size` (`0` lot upgrades to `Block(BelowMinLotAfterClamp)`). Add Criterion bench confirming `< 5 µs` p99 and `0` heap allocs.

##### Context
- Spec: [C16_user_constraints_policy_engine.md](../../spec/components/C16_user_constraints_policy_engine.md) `FR-C16-02`, `FR-C16-03`, `NFR-C16-01`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f3-t2`, `tf-p2-f2-t4` (`RmsBaselinePolicy`).

##### Predecessors
- `tf-p2-f3-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f3-t3`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-constraints --lib intersect evaluator runtime_state && cargo bench -p tf-constraints -- policy_eval --test`

##### Activity Log
- `2026-12-27`: Created atomic bead for `< 5 µs` `EffectivePolicyTable` compiler and evaluator.

##### Decisions
- Kept `evaluate()` strictly pure with zero wall-clock reads (`ARCH-01`) by passing explicit `now_ns: i64` from C09.

---

#### `tf-p2-f3-t4` — Implement Anti-Tilt is_loosening comparator
- **Bead ID:** `tf-p2-f3-t4`
- **Parent:** `tf-p2-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C16` (`crates/tf-constraints/src/anti_tilt.rs`, `crates/tf-constraints/tests/anti_tilt_exemptions.rs`)

##### Objective
Implement deterministic field-by-field `is_loosening(old, new) -> LooseningReport` powering the Anti-Tilt Lock while proving `OrderIntent::RiskReducing` and `EmergencyFlatten` are never blocked.

##### Description
Compare every field across `global`, `by_broker`, and `by_strategy` scopes flagging any raised cap, lowered floor, widened `TimeWindowIst`, enabled boolean flag, deleted stricter override, removed blocklist symbol, raised autonomy rank, or `anti_tilt_enabled: true -> false`. Add exhaustive property tests proving: (1) zero false negatives across single-field loosenings, (2) immediate tightening always passes, and (3) `0` blocked `OrderIntent::RiskReducing` or `EmergencyFlatten` orders across active daily locks, cool-offs, and blocklists (position flip guard clamps strictly to `abs(open_pos)`).

##### Context
- Spec: [C16_user_constraints_policy_engine.md](../../spec/components/C16_user_constraints_policy_engine.md) `FR-C16-03`, `FR-C16-05`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f3-t3`

##### Predecessors
- `tf-p2-f3-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f3-t4`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-constraints --test anti_tilt_exemptions`

##### Activity Log
- `2026-12-27`: Created atomic bead for Anti-Tilt comparator and `RiskReducing` exemption proofs.

##### Decisions
- Enforced position flip guard even on `RiskReducing` orders so excess quantity re-evaluates as `Opening` instead of flipping short/long accidentally.

---

#### `tf-p2-f3-t5` — Wire policy dry-run activation APIs
- **Bead ID:** `tf-p2-f3-t5`
- **Parent:** `tf-p2-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C16` (`crates/tf-constraints/src/dry_run.rs`, `services/api-gateway/src/routes/policies.rs`)

##### Objective
Expose `GET /api/v1/policies/active`, `GET /api/v1/policies/runtime-state`, `POST /api/v1/policies/dry-run`, and TOTP-protected `PUT /api/v1/policies/activate` with unit and HTTP integration tests.

##### Description
Implement `dry_run.rs` producing `PolicyDryRunReport` (blocked/clamped/queued deltas, `projected_net_pnl_delta_paise`, `shadowed_warnings`, `LooseningReport`) over `[1..365]` day decision streams (returning clean zero-row summary before C08 `m0016` lands in Phase 3). Wire Axum `routes/policies.rs` enforcing `app-auth` TOTP on activation, fail-closed `OPEN` assumption when C10 session lookup exceeds `250 ms`, HTTP `409 ERR_POLICY_ANTI_TILT_ACTIVE` on mid-session loosening (`202` if `schedule_if_anti_tilt=true`), HTTP `503` on Postgres outage without emitting `tf.policy.updated`, and immediate NATS `tf.policy.updated` broadcast on tightening.

##### Context
- Spec: [C16_user_constraints_policy_engine.md](../../spec/components/C16_user_constraints_policy_engine.md) `FR-C16-06`, §6.4.

##### Priority
`P1`

##### Dependencies
- `tf-p2-f3-t4`, `tf-p1-f1-t6` (C10 session query).

##### Predecessors
- `tf-p2-f3-t4`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f3-t5`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p api-gateway --test policies_dry_run_and_anti_tilt`

##### Activity Log
- `2026-12-27`: Created atomic bead for C16 policy dry-run and activation HTTP APIs.

##### Decisions
- Kept `dry_run.rs` decoupled behind a `DecisionRecordSource` trait so Phase 3 C08 (`m0016`) plugs in directly with zero API contract changes.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P2_f1_c02_oms_and_l5_sim](P2_f1_c02_oms_and_l5_sim.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
