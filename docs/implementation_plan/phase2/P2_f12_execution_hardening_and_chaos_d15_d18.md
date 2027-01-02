# TrueFill Implementation Plan — Phase 2 (`tf-p2-f12`): Execution Hardening & Chaos Drills `D15..D18`

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p2-f12` (mandatory SEBI-compliant Collared Marketable Limit Orders `MPP`; Exchange-Resident `Disaster SL-L` mirror + `RACE-21` double-exit guard; `RACE-22` partial-fill resize ordering; 3-step Partial-Fill Chase Ladder; SEBI `OTR 35:1` hard brake with options `±40%` / `±₹20` exemption; 4-step Disconnect Reconnect Barrier, orphan-hedge unwind, NTP clock-skew probe & Indian expiry/MIS cutoffs; Realized Slippage Circuit Breaker + C19 external cloud dead-man heartbeat; 2 execution-protection REST endpoints + C12 alerts; Chaos Drills `D15..D18`; and `cargo-mutants` safety-crate mutation gate + incident-to-drill WAL sanitizer).

## Module Feature Flow

```mermaid
flowchart LR
  T1["t1: MPP Collared\nLimit Orders"]
  T2["t2: Disaster SL-L &\nRACE-21 Double-Exit"]
  T3["t3: RACE-22 Resize\n& C07 Pos Sync"]
  T4["t4: 3-Step Chase\nLadder"]
  T5["t5: SEBI OTR 35:1\nHard Brake"]
  T6["t6: Reconnect Barrier,\nNTP & Cutoffs"]
  T7["t7: Slippage Breaker,\nLog & Cloud Heartbeat"]
  T8["t8: Protection APIs &\nAlert P0-P2 Alerts"]
  T9["t9: Drills D15 & D16"]
  T10["t10: Drills D17 & D18"]
  T11["t11: cargo-mutants &\nWAL Sanitizer"]

  T1 --> T2 --> T3 --> T4 --> T9
  T1 --> T5 --> T7 --> T8
  T2 --> T6 --> T8
  T6 --> T9
  T5 --> T9
  T7 --> T9
  T9 --> T10 --> T11

  classDef oms fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef guard fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef chaos fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef gate fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class T1,T2,T3,T4 oms
  class T5,T6,T7,T8 guard
  class T9,T10 chaos
  class T11 gate
```

---
### Feature `tf-p2-f12` — Build Execution Hardening, SEBI Brakes & Chaos Drills `D15..D18`

#### `tf-p2-f12` — Build Execution Hardening and Chaos D15-D18

- **Bead ID:** `tf-p2-f12`
- **Parent:** `tf-p2`
- **Type:** `feature`
- **Estimated Effort:** `~55 min` (`11` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C02, C03, C07, C09, C12, C19, C20 (`crates/tf-oms`, `crates/tf-kernel`, `crates/tf-governance`, `crates/tf-chaos`, `services/api-gateway`, `services/trading-engine`)

##### Objective
Harden live Indian order execution against slippage spikes, blind market orders, double-exit races (`RACE-21`), partial-fill SL desync (`RACE-22`), SEBI `OTR 35:1` penalties, ISP/power blackouts, clock drift, and unvetted RL policies — completing intermediate `18/18` C20 Chaos Drills (`D01..D18`; expanded to **`20/20` `D01..D20`** in `tf-p2-f13-t8`), adding the C19 external cloud dead-man heartbeat (resolving former `RFC-C19-01`), adding the `cargo-mutants` safety-crate gate (resolving former `RFC-C20-02`), and automating incident-to-drill WAL sanitization.

##### Description
Layered directly onto `m0023` (`oms_disaster_sl_links`, `oms_otr_and_slippage_guards`, `oms_execution_incident_log`) and C02/C09/C19/C20. Guarantees zero uncollared `MARKET` orders ever exit TrueFill, every live risk-opening position maintains an exchange-resident `Disaster SL-L` mirror protected against double exits (`RACE-21`) and stale quantities (`RACE-22`), and every execution incident can be sanitized into a deterministic loopback chaos drill inside `fixtures/regressions/`.

##### Context
Grounded in [C02 OMS & L5 Sim](../../spec/components/C02_oms_l5_simulator.md), [C09 Deterministic Kernel](../../spec/components/C09_unified_deterministic_kernel.md), [C19 Kill Switch](../../spec/components/C19_failsafe_kill_switch.md), [C20 Chaos Harness](../../spec/components/C20_chaos_verification_harness.md), [CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md](../../spec/pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) (`RACE-21`, `RACE-22`, `RACE-23`), and [P1_f13](../phase1/P1_f13_segregated_ws_lanes_and_storage_v2.md) (`m0023`).

##### Priority
`P0` (Capital-protection hard requirement before autonomous live scaling).

##### Dependencies
- `tf-p1-f13` (`m0023` tables & `RACE-23` failover)
- `tf-p2-f1` (C02 11-state OMS & primitives)
- `tf-p2-f2` (C03 RMS / margin guards)
- `tf-p2-f4` (C09 deterministic kernel)
- `tf-p2-f5` (C19 watchdog & kill latch)
- `tf-p2-f7` (Fyers MCX & SEBI pre-trade checks)
- `tf-p2-f9` (Existing `D01..D14` chaos drills)

##### Predecessors
- `tf-p1-f13`, `tf-p2-f1`, `tf-p2-f2`, `tf-p2-f4`, `tf-p2-f5`, `tf-p2-f7`, `tf-p2-f9`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms -p tf-kernel -p tf-chaos --all-targets && make chaos`

##### Activity Log
- `2026-12-29`: Feature bead `tf-p2-f12` created with 11 atomic leaves `tf-p2-f12-t1..t11` (`MPP`, `Disaster SL-L`, `RACE-21/22`, `OTR 35:1`, cloud dead-man, `D15..D18`, `cargo-mutants`, WAL sanitizer).

##### Decisions
- Implemented `D18` inside `tf-chaos` against a deterministic synthetic RL policy artifact fixture so Phase 2 stays strictly acyclic (zero forward dependency on Phase 4 `tf-p4-f10`).
- Promoted `RFC-C19-01` (cloud dead-man heartbeat), `RFC-C20-02` (`cargo-mutants` gate), and automated incident-to-drill WAL sanitizer directly into v1.

---

#### `tf-p2-f12-t1` — Implement Mandatory Collared Marketable Limit Orders (`MPP`)

- **Bead ID:** `tf-p2-f12-t1`
- **Parent:** `tf-p2-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C02 (`crates/tf-oms/src/mpp_collar.rs`)

##### Objective
Replace blind `MARKET` order emission across `tf-oms` with SEBI-compliant Market Price Protection (`MPP`) Collared Marketable Limit Orders computed strictly in integer `Price(i64)` `_1e4` snapped to exchange tick size.

##### Description
Add `compute_mpp_limit_price(side, ltp_1e4, best_opp_1e4, tick_size_1e4, collar_bps, circuit_low_1e4, circuit_high_1e4) -> Result<Price, OmsError>` in `mpp_collar.rs` using `i128` intermediates. Clamp aggressively inside exchange DPR/circuit bands (`[circuit_low, circuit_high]`), snap conservative-to-side to `tick_size_1e4`, reject stale/zero reference prices (`OmsError::MissingMppReference`), and fail compile-time or runtime dispatch if any live route attempts uncollared `OrderType::Market` (emergency flatten uses bounded escalating `MPP` ladder).

##### Context
SEBI retail-algo compliance forbids uncollared blind `MARKET` orders that cause freak-trade fills on thin NSE/MCX option books.

##### Priority
`P0` (Blocks `Disaster SL-L`, Chase Ladder, and `OTR` brake).

##### Dependencies
- `tf-p2-f1-t3` (C02 execution primitives)
- `tf-p2-f7-t4` (SEBI pre-trade compliance baseline)

##### Predecessors
- `tf-p2-f1-t3`, `tf-p2-f7-t4`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms mpp_collar::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for mandatory `MPP` Collared Marketable Limit Orders.

##### Decisions
- Enforced `OrderType::Market` denial inside `tf-oms` dispatch layer so no upstream strategy or manual quick-ticket can bypass `MPP` protection.

---

#### `tf-p2-f12-t2` — Implement Exchange-Resident `Disaster SL-L` & `RACE-21` Guard

- **Bead ID:** `tf-p2-f12-t2`
- **Parent:** `tf-p2-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C02 (`crates/tf-oms/src/disaster_sl.rs`)

##### Objective
Maintain an exchange-resident `Disaster SL-L` protective stop order mirror persisted in `oms_disaster_sl_links` and enforce the `RACE-21` atomic Cancel-or-Replace double-exit guard so a manual/strategy exit and broker SL-L trigger can never accidentally flip the position.

##### Description
On every filled risk-opening entry, submit a collared exchange-resident `SL-L` order at the strategy's hard disaster bound and record the link in `oms_disaster_sl_links` (`state = 'ARMED'`). Before issuing any normal exit or target close on the same leg, transition the link atomically to `'CANCEL_PENDING'` and either cancel-and-wait-terminal (`CONFIRMED`) before firing the exit order, or convert the existing SL-L via single broker `MODIFY` (atomic Cancel-or-Replace). If the broker reports the SL-L already `FILLED`/`TRIGGERED`, abort the redundant exit order immediately and decrement remaining qty strictly to `0` (`RACE-21`).

##### Context
Protects live positions during total host power loss or ISP blackout while eliminating the classic double-exit accidental reverse-position bug.

##### Priority
`P0` (Critical tail-loss protection verified by `D15`).

##### Dependencies
- `tf-p1-f13-t1` (`oms_disaster_sl_links` table)
- `tf-p2-f1-t2` (11-state OMS FSM)
- `tf-p2-f12-t1` (`MPP` collar pricing)

##### Predecessors
- `tf-p1-f13-t1`, `tf-p2-f1-t2`, `tf-p2-f12-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms disaster_sl::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for `Disaster SL-L` mirror and `RACE-21` double-exit guard.

##### Decisions
- Always use `SL-L` (never `SL-M`, prohibited on NSE options) with collared limit offset derived from `mpp_collar.rs`.

---

#### `tf-p2-f12-t3` — Implement `RACE-22` Partial-Fill Resize -> `Disaster SL-L` Sync

- **Bead ID:** `tf-p2-f12-t3`
- **Parent:** `tf-p2-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C02, C07, C09 (`crates/tf-oms/src/disaster_sl_resize.rs`, `crates/tf-kernel/src/oms_sync.rs`)

##### Objective
Enforce `RACE-22` causal ordering so every partial fill or scale-out updates net open position state before modifying `oms_disaster_sl_links` quantity — keeping exchange-resident `Disaster SL-L` qty strictly equal to `abs(net_open_qty)` inside C07/C09.

##### Description
Serialize partial-fill resize events per `(broker_id, instrument_key)` using monotonic `position_seq`. On `PARTIAL_FILL` or `PARTIAL_CLOSE`, apply the fill into C07/C09 position ledger first, compute exact `desired_sl_qty = abs(net_open_qty)`, coalesce rapid consecutive fills (`<= 100 ms` debounce when safe) into a single `MODIFY` on the active `Disaster SL-L` (`state = 'RESIZING'`), and reconcile any out-of-order broker ack against `position_seq` — immediately cancelling stale excess SL qty when `net_open_qty == 0`.

##### Context
Eliminates `RACE-22` where concurrent partial fills cause an oversized `Disaster SL-L` that flips a position or an undersized SL-L that leaves unhedged exposure.

##### Priority
`P0` (Required for `D16` partial-fill verification).

##### Dependencies
- `tf-p2-f12-t2` (`Disaster SL-L` links & `RACE-21`)
- `tf-p2-f4-t3` (C09 deterministic OMS stage ordering)

##### Predecessors
- `tf-p2-f12-t2`, `tf-p2-f4-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms disaster_sl_resize::tests:: && cargo test -p tf-kernel oms_sync::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for `RACE-22` partial-fill resize and C07/C09 sync.

##### Decisions
- Ordered SL-L `MODIFY` strictly after C07/C09 fill commit using `position_seq` monotonicity to prevent stale acks from reverting resized SL qty.

---

#### `tf-p2-f12-t4` — Implement 3-Step Partial-Fill Chase Ladder

- **Bead ID:** `tf-p2-f12-t4`
- **Parent:** `tf-p2-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C02 (`crates/tf-oms/src/chase_ladder.rs`)

##### Objective
Implement the deterministic 3-step Partial-Fill Chase Ladder (`1.5 s` Step 1 re-price -> `3.0 s` Step 2 wider MPP re-price -> Step 3 abort remaining entry OR flatten exit) bounded by a hard `max_chase_bps` cap.

##### Description
Add a timer-driven (injectable deterministic kernel clock — zero `std::time::Instant` per `ARCH-01`) state machine inside `chase_ladder.rs` tracking unfilled remainder qty on working collared limit orders:
- At `+1_500 ms`, cancel/modify remaining qty to updated best quote snapped to tick size if drift `<= max_chase_bps / 2`.
- At `+3_000 ms`, re-price within full `max_chase_bps` ceiling (still clamped to exchange DPR via `mpp_collar.rs`).
- Beyond `+3_000 ms` (or if `max_chase_bps` would be breached), entries cancel remaining qty (`ABORT_REMAINDER`) while risk-reducing exits escalate cleanly to `FLATTEN_MPP`. Every step increments `OTR` modify counters before sending.

##### Context
Balances fill rate on fast Indian options/MCX bursts against runaway slippage and SEBI `OTR` penalties.

##### Priority
`P0` (Verified by `D16` and consumed by `tf-p3-f9-t3` stress matrix).

##### Dependencies
- `tf-p2-f12-t1` (`MPP` collar pricing)
- `tf-p2-f12-t3` (Partial-fill SL resize sync)

##### Predecessors
- `tf-p2-f12-t1`, `tf-p2-f12-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms chase_ladder::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for deterministic 3-step Partial-Fill Chase Ladder.

##### Decisions
- Distinguished `ABORT_REMAINDER` (entries) from `FLATTEN_MPP` (exits) so risk-opening orders never chase bad fills while risk-reducing exits guarantee closure.

---

#### `tf-p2-f12-t5` — Implement SEBI `OTR 35:1` Hard Brake & Options Exemption Tracker

- **Bead ID:** `tf-p2-f12-t5`
- **Parent:** `tf-p2-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C03, C02 (`crates/tf-oms/src/otr_brake.rs`)

##### Objective
Enforce a hard `OTR 35:1` pre-trade brake persisted in `oms_otr_and_slippage_guards` tracking per-instrument `(orders + modifies + cancels) / max(trades, 1)` plus exchange options `±40%` LTP / `±₹20` exemption accounting.

##### Description
Evaluate `OtrBrake::check_order_action()` synchronously inside pre-trade dispatch before any non-flatten entry or chase modify. Track intraday counters (`orders_sent`, `modifies_sent`, `cancels_sent`, `trades_filled`, `options_exempt_hits`) in integer math (`otr_ratio_bps`). Exclude qualifying deep-limit options orders outside `±40%` of LTP (or `±₹20` for premiums `<= ₹50`) strictly per C10 effective rule snapshot. At `>= 25:1`, emit C12 `P2` warning and disable speculative chase Step 2; at `>= 35:1` (`THROTTLED` / `HALTED`), block all new entries and non-essential modifies while preserving risk-reducing exits and `Disaster SL-L` cancels.

##### Context
SEBI/NSE penalizes excessive order-to-trade ratios (`> 50:1` daily penalty tiers); halting at `35:1` maintains wide operational safety margin.

##### Priority
`P0` (Required for SEBI compliance and `D16` chaos drill).

##### Dependencies
- `tf-p1-f13-t1` (`oms_otr_and_slippage_guards` table)
- `tf-p2-f2-t4` (C03 RMS pre-trade check chain)
- `tf-p2-f12-t1` (`MPP` pricing)

##### Predecessors
- `tf-p1-f13-t1`, `tf-p2-f2-t4`, `tf-p2-f12-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms otr_brake::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for SEBI `OTR 35:1` hard brake and options exemption tracker.

##### Decisions
- Kept risk-reducing exits exempt from `OTR 35:1` blocking so compliance throttling can never trap open risk.

---

#### `tf-p2-f12-t6` — Implement 4-Step Reconnect Barrier, Orphan Unwind, NTP & Cutoffs

- **Bead ID:** `tf-p2-f12-t6`
- **Parent:** `tf-p2-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C09, C02, C10 (`crates/tf-kernel/src/reconnect_barrier.rs`, `services/trading-engine/src/clock_probe.rs`)

##### Objective
Implement the 4-step Disconnect Reconnect Barrier, orphan-hedge atomic unwind, pure-Rust `sntpc` NTP clock-skew probe (`> 250 ms` warn / `> 1_000 ms` block new entries), and Indian expiry/MIS square-off cutoffs driven by C10 sessions.

##### Description
On broker WS/REST reconnect, block new entries behind a strict 4-step barrier: (1) fetch live broker orders, (2) fetch live broker trades/positions & `oms_disaster_sl_links`, (3) resolve every `AMBIGUOUS` order & detect any orphan hedge leg (unwinding or re-hedging atomically within `3_000 ms`), and (4) verify fresh `EXEC_HOT` tick + `NTP` skew `< 1_000 ms` before releasing `BARRIER_OPEN`. Run `sntpc` periodic probes against redundant pool servers logging skew into `oms_execution_incident_log` (`> 250 ms` C12 `P2`, `> 1_000 ms` `HALT_NEW_ENTRIES` + `P1`). Enforce hard C10-driven MIS auto-square-off (`15:10 IST` NSE/NFO, `23:15/23:40 IST` US-DST MCX) and physical-settlement stock-option expiry cutoff guards.

##### Context
Closes disconnect recovery, unhedged leg drift, clock-skew timestamp corruption, and broker auto-square-off penalties.

##### Priority
`P0` (Required for `D15` ISP blackout drill).

##### Dependencies
- `tf-p2-f12-t2` (`Disaster SL-L` link reconciliation)
- `tf-p2-f4-t4` (C09 WAL/startup recovery)
- `tf-p1-f1-t2` (C10 US-DST MCX & NSE session slots)

##### Predecessors
- `tf-p2-f12-t2`, `tf-p2-f4-t4`, `tf-p1-f1-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-kernel reconnect_barrier::tests:: && cargo test -p tf-trading-engine clock_probe::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for 4-step reconnect barrier, orphan-hedge unwind, `sntpc` NTP probe, and Indian MIS/expiry cutoffs.

##### Decisions
- Used pure-Rust `sntpc` (OSS, zero `unsafe`) running outside the hot dispatch loop so C09 retains zero network syscalls (`ARCH-01`).

---

#### `tf-p2-f12-t7` — Implement Slippage Breaker, Incident Log & Cloud Dead-Man Heartbeat

- **Bead ID:** `tf-p2-f12-t7`
- **Parent:** `tf-p2-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C02, C19 (`crates/tf-oms/src/slippage_breaker.rs`, `crates/tf-governance/src/cloud_deadman.rs`)

##### Objective
Implement the Realized Slippage Circuit Breaker (`2.5×` rolling median slippage OR `3` consecutive broker rejects), structured redacted writes to `oms_execution_incident_log`, and C19's external cloud dead-man heartbeat (resolving former `RFC-C19-01`).

##### Description
Compute realized slippage in integer bps vs arrival mid/LTP on every fill, updating `oms_otr_and_slippage_guards.median_slippage_bps` and `consecutive_rejects`. Trip circuit breaker to `HALTED` (blocking new entries on that broker/instrument + emitting C12 `P1`) whenever `realized_bps > (median_bps * 25) / 10` (above minimum noise floor) OR `consecutive_rejects >= 3`. Write every breaker trip, `RACE-21/22/23` anomaly, NTP block, and disconnect event into `oms_execution_incident_log` strictly scrubbed via `RedactedText`. Add `cloud_deadman.rs` pushing signed lightweight heartbeats every `60 s` through Envoy to a configurable external dead-man URL (OpenBao-backed, zero positions/secrets in payload) so total host power/ISP blackout alerts the operator's phone externally within `<= 3 min`.

##### Context
Promotes former `RFC-C19-01` directly into v1 so solo operator never suffers silent host outage during live market hours.

##### Priority
`P0` (Required for `D15` blackout detection and `tf-p2-f12-t11` incident-to-drill sanitizer).

##### Dependencies
- `tf-p1-f13-t1` (`oms_execution_incident_log` & `oms_otr_and_slippage_guards`)
- `tf-p2-f5-t5` (C19 watchdog heartbeat publisher)
- `tf-p2-f12-t5` (`OTR` guard state row)

##### Predecessors
- `tf-p1-f13-t1`, `tf-p2-f5-t5`, `tf-p2-f12-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms slippage_breaker::tests:: && cargo test -p tf-governance cloud_deadman::tests::`

##### Activity Log
- `2026-12-29`: Leaf created promoting former `RFC-C19-01` into v1 alongside slippage breaker and incident log.

##### Decisions
- Sent strictly opaque heartbeat sequence + `host_id` hash to the external dead-man URL (zero P&L, positions, or account identifiers ever leave the host).

---

#### `tf-p2-f12-t8` — Expose Execution-Protection APIs & C12 P0–P2 Alerts

- **Bead ID:** `tf-p2-f12-t8`
- **Parent:** `tf-p2-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C02, C12 (`services/api-gateway/src/routes/execution_protection.rs`)

##### Objective
Expose `GET /api/v1/oms/execution-protection` and `GET /api/v1/oms/incidents` via `observe_router` (`ARCH-06`), emit mapped C12 `P0–P2` alerts for all execution-protection events, and regenerate OpenAPI/TS SDK via `make contracts`.

##### Description
Add both endpoints returning live/persisted snapshots of: active `Disaster SL-L` links, `OTR 35:1` ratios & options exemption hits, slippage breaker status, `MPP` collar config, reconnect barrier state, NTP skew ms, cloud dead-man last ack, and paginated redacted rows from `oms_execution_incident_log`. Map severity rules into C12: `P0` (`Disaster SL-L` failure / orphan hedge timeout / external dead-man warning), `P1` (`OTR 35:1` trip / slippage breaker / `NTP > 1000ms`), `P2` (`OTR 25:1` warning / `NTP > 250ms` / chase Step 2).

##### Context
Surfaces all execution-hardening guards in the Operator Command Center and alerts Telegram/PWA immediately on degradation.

##### Priority
`P1` (Required for operator visibility & `make contracts` parity).

##### Dependencies
- `tf-p2-f12-t5` (`OTR 35:1` brake)
- `tf-p2-f12-t6` (Reconnect barrier & NTP probe)
- `tf-p2-f12-t7` (Slippage breaker, incident log, cloud dead-man)
- `tf-p1-f8-t6` (`--dump-openapi` + `make contracts`)

##### Predecessors
- `tf-p2-f12-t5`, `tf-p2-f12-t6`, `tf-p2-f12-t7`, `tf-p1-f8-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-api-gateway execution_protection && make contracts`

##### Activity Log
- `2026-12-29`: Leaf created for execution-protection REST endpoints and C12 alert wiring.

##### Decisions
- Kept both endpoints read-only so emergency actions stay routed exclusively through authenticated kill/approval endpoints.

---

#### `tf-p2-f12-t9` — Implement Chaos Drills `D15` & `D16`

- **Bead ID:** `tf-p2-f12-t9`
- **Parent:** `tf-p2-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C20 (`crates/tf-chaos/src/drills/d15_blackout_sl.rs`, `crates/tf-chaos/src/drills/d16_chase_otr_mpp.rs`)

##### Objective
Implement loopback-only Chaos Drills **`D15`** (total ISP blackout + `Disaster SL-L` reconciliation + `RACE-21` double-exit prevention) and **`D16`** (partial-fill chase ladder + `RACE-22` resize + `OTR 35:1` hard brake + `MPP` collar enforcement).

##### Description
In `D15`, open a mock live hedged position with armed `Disaster SL-L`, sever the loopback broker WS, simulate the exchange filling the `SL-L` during blackout, restore connectivity, and assert: 4-step barrier blocks entries until reconciled, `RACE-21` suppresses duplicate exit (`net_qty == 0`, `0` position flips), NTP skew `> 1000 ms` holds barrier closed, and `cloud_deadman` missed beat triggers `P0`. In `D16`, inject bursty partial fills, volatile price jumps, and rapid chase modifies asserting: exact `1.5 s`/`3.0 s` chase ladder, `sl_qty == abs(net_open_qty)` (`RACE-22`), `OTR 35:1` blocks new entries while exits pass, and `0` blind `MARKET` orders emitted.

##### Context
Extends C20 chaos exam from `14` to `16` drills (with `t10` completing `18/18`).

##### Priority
`P0` (Required for `P2-G5` expanded `18/18` chaos gate).

##### Dependencies
- `tf-p2-f9-t13` (Existing `D01..D14` drill suite)
- `tf-p2-f12-t4` (Chase ladder)
- `tf-p2-f12-t5` (`OTR 35:1` brake)
- `tf-p2-f12-t6` (Reconnect barrier & NTP)
- `tf-p2-f12-t7` (Slippage breaker & cloud dead-man)

##### Predecessors
- `tf-p2-f9-t13`, `tf-p2-f12-t4`, `tf-p2-f12-t5`, `tf-p2-f12-t6`, `tf-p2-f12-t7`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-chaos d15_blackout_sl d16_chase_otr_mpp`

##### Activity Log
- `2026-12-29`: Leaf created for Chaos Drills `D15` and `D16`.

##### Decisions
- Reused deterministic kernel clock inside `D16` so the `1.5 s` / `3.0 s` chase ladder executes in `< 200 ms` real wall time.

---

#### `tf-p2-f12-t10` — Implement Chaos Drills `D17` & `D18`

- **Bead ID:** `tf-p2-f12-t10`
- **Parent:** `tf-p2-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C20 (`crates/tf-chaos/src/drills/d17_ws_lane_failover.rs`, `crates/tf-chaos/src/drills/d18_bad_rl_policy_reject.rs`)

##### Objective
Implement loopback-only Chaos Drills **`D17`** (`EXEC_HOT` silent freeze + `< 50 ms` `QUORUM_PEER` failover + `ARCHIVE_BULK` saturation shed under `RACE-23`) and **`D18`** (corrupted / regressive / uncalibrated RL policy rejection gate).

##### Description
In `D17`, saturate `ARCHIVE_BULK` to `100%` while silently freezing primary `EXEC_HOT` frames and injecting out-of-order replay packets on `QUORUM_PEER`; assert `exec_hot_dropped == 0`, `failover_ms < 50`, `stale_seq_accepted == 0`, and `archive_shed_events > 0`. In `D18`, feed synthetic signed/unsigned RL policy promotion dossiers violating (a) `DR-OPE` 95% LCB `<= 0`, (b) `ECE > 0.04`, (c) `regimes_passed < 5`, and (d) tampered policy hash; assert the C18/RL admission gate rejects `100%` of bad policies with explicit reason codes and leaves the pinned incumbent policy untouched (`RACE-24` contract test).

##### Context
Completes TrueFill's full **`18/18` C20 Chaos Drill exam (`D01..D18`)** with zero forward dependency on Phase 4 crates.

##### Priority
`P0` (Completes `18/18` chaos verification gate).

##### Dependencies
- `tf-p1-f13-t4` (`RACE-23` WS failover & shedding)
- `tf-p2-f9-t13` (`D01..D14`)
- `tf-p2-f12-t9` (`D15..D16`)

##### Predecessors
- `tf-p1-f13-t4`, `tf-p2-f9-t13`, `tf-p2-f12-t9`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-chaos d17_ws_lane_failover d18_bad_rl_policy_reject && cargo run -p tf-chaos-runner -- --all-drills --seed 20261229`

##### Activity Log
- `2026-12-29`: Leaf created completing `18/18` C20 Chaos Drills (`D01..D18`).

##### Decisions
- Verified the `D18` RL admission contract using self-contained fixture structs inside `tf-chaos` so `tf-p4-f10-t9` can re-run `D18` against real `candle-nn` outputs without creating a Phase 2 -> Phase 4 cycle.

---

#### `tf-p2-f12-t11` — Implement `cargo-mutants` Safety Gate & Incident-to-Drill WAL Sanitizer

- **Bead ID:** `tf-p2-f12-t11`
- **Parent:** `tf-p2-f12`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C20 (`crates/tf-chaos/src/wal_sanitizer.rs`, `.config/mutants.toml`, `Makefile`)

##### Objective
Add the `cargo-mutants` mutation-testing gate targeting safety-critical crates (`tf-oms`, `tf-rms`, `tf-constraints`, `tf-governance`, `tf-kernel`) and implement an automated incident-to-drill WAL sanitizer exporting anonymized deterministic regression fixtures into `fixtures/regressions/`.

##### Description
Create `.config/mutants.toml` + `make mutants-safety` scoping `cargo-mutants` strictly to safety invariant modules (`mpp_collar`, `disaster_sl`, `otr_brake`, `slippage_breaker`, `fsm`, `kill_latch`, `cert_verify`) with `>= 85%` mutation score threshold and zero unreviewed survivors. Implement `wal_sanitizer.rs` (`tf-cli chaos sanitize-incident <incident_id>`) reading a real `oms_execution_incident_log` + WAL slice, scrubbing all account IDs, PANs, API keys, tokens, and broker order IDs via `SecretScrubber` + keyed BLAKE3 pseudonymization, verifying zero PII substrings, and writing a deterministic loopback replay bundle under `fixtures/regressions/<date>_<kind>.tfwl`. Promotes former `RFC-C20-02` and the automated incident-to-drill deferral directly into v1.

##### Context
Closes the loop between real production anomalies and permanent regression tests while verifying safety tests actually catch injected bugs.

##### Priority
`P1` (Removes final C20 post-v1 deferrals).

##### Dependencies
- `tf-p2-f8-t3` (C20 chaos harness & `ARCH-03`)
- `tf-p2-f12-t7` (`oms_execution_incident_log`)
- `tf-p2-f12-t10` (`D17..D18` drills)

##### Predecessors
- `tf-p2-f8-t3`, `tf-p2-f12-t7`, `tf-p2-f12-t10`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-chaos wal_sanitizer::tests:: && test -f .config/mutants.toml`

##### Activity Log
- `2026-12-29`: Leaf created promoting former `RFC-C20-02` and automated incident-to-drill WAL sanitizer into v1.

##### Decisions
- Used deterministic keyed BLAKE3 pseudonymization inside `wal_sanitizer` so relational references across legs/orders stay intact for C09 replay while scrubbing all personal identifiers.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Upstream Schema:** [P1_f13_segregated_ws_lanes_and_storage_v2](../phase1/P1_f13_segregated_ws_lanes_and_storage_v2.md)
- **Downstream Consumers:** [P3_f9_backtest_hardening_and_compute_autotuner](../phase3/P3_f9_backtest_hardening_and_compute_autotuner.md) | [P4_f10_closed_loop_rl_ope_and_tax_complete](../phase4/P4_f10_closed_loop_rl_ope_and_tax_complete.md)
