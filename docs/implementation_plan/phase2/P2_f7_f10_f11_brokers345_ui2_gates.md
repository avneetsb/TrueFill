# TrueFill Implementation Plan — Phase 2 (`tf-p2-f7`, `tf-p2-f10`, `tf-p2-f11`): Fyers MCX, Live Capital, SEBI Guards, UI v2 & `HG-04..05`

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p2-f7` (repurposed cleanly after pruning AngelOne & Upstox: **Fyers MCX** `BrokerId=3`, `LiveBrokerAccountState`, `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05, superseding legacy = 1)`, and full SEBI pre-trade compliance), `tf-p2-f10` (UI v2 Safety Cockpit — plain-English labels, zero `C01..C23` in UI strings, `design/paper/` assets per `ADR-UI-04`), and `tf-p2-f11` (`HG-04` / `HG-05`). Filename retained to preserve external links.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P2_F7["tf-p2-f7\n(Atomic Leaf Beads)"]
  TF_P2_F10["tf-p2-f10\n(Atomic Leaf Beads)"]
  TF_P2_F7 --> TF_P2_F10
  TF_P2_F11["tf-p2-f11\n(Atomic Leaf Beads)"]
  TF_P2_F10 --> TF_P2_F11
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P2_F7 f0
  class TF_P2_F10 f1
  class TF_P2_F11 f2
```

---
### Feature `tf-p2-f7` — Complete Fyers MCX, Live Capital, Single-Symbol Lock & SEBI Guards

#### `tf-p2-f7` — Complete 3rd broker & live compliance
- **Bead ID:** `tf-p2-f7`
- **Parent:** `tf-p2`
- **Type:** `feature`
- **Estimated Effort:** `4 atomic tasks (~20 min total)`
- **Research Completed:** `yes`
- **Owning Component(s):** `C01`, `C02`, `C03` (`crates/tf-brokers/src/adapters/fyers.rs`, `crates/tf-brokers/src/account_state.rs`, `crates/tf-oms/src/smart.rs`, `crates/tf-rms/src/gate.rs`)

##### Objective
Complete the `3`-broker segment-locked architecture (`Dhan=1` F&O, `Zerodha=2` EQ, **`Fyers=3` MCX**) by implementing the Fyers MCX adapter (`broker-fyers`, HSM v3 + Protobuf TBT top-5 L5), the `LiveBrokerAccountState` live-capital/funds/holdings fetcher, `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05, superseding legacy = 1)` enforcement + `StrategyCapitalSpec` scaling, and full SEBI pre-trade compliance verification (50:50, 4-snapshot peak margin `<= 85%`, hedge-first, freeze-qty, CNC holdings check). AngelOne & Upstox are permanently pruned.

##### Description
Repurposes `tf-p2-f7-t1..t4` cleanly (keeping bead IDs contiguous with zero broken refs) to deliver true live-capital safety across all `3` segment-locked brokers instead of redundant broker adapters. Every hot-path decoder preserves `0` heap allocations into `256 B` `#[repr(C, align(128))]` `TickL5` slots, `18`-char `broker_tag` echoing, and fail-closed `> 30 s` `BlockReason::StaleBrokerCapital` protection.

##### Context
- Spec: [C01_broker_gateway_market_data.md](../../spec/components/C01_broker_gateway_market_data.md) `FR-C01-01`, [C01 Sub-Spec](../../spec/subspecs/C01_broker_wire_protocols_and_black76_math.md) §1.6, [C03](../../spec/components/C03_indian_rms_span_charges.md).

##### Priority
`P0`

##### Dependencies
- `tf-p1-f5-t6` (Phase 1 `tf-brokers` traits, `Dhan=1` F&O, `Zerodha=2` EQ, L5 aggregator), `tf-p0-f3-t8` (Phase 0 infra & `prost` verification).

##### Predecessors
- `tf-p1-f5-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`; AngelOne & Upstox fully pruned)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f7`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers --all-features --test three_broker_contracts && cargo test -p tf-rms --test sebi_pretrade_compliance`

##### Activity Log
- `2026-12-27`: Decomposed `tf-p2-f7` into 4 atomic task beads `tf-p2-f7-t1..t4`.
- `2026-12-28`: Pruned AngelOne & Upstox (`5` -> `3` segment-locked brokers) and repurposed `tf-p2-f7-t1..t4` cleanly for Fyers MCX (`BrokerId=3`), `LiveBrokerAccountState`, `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05, superseding legacy = 1)`, and full SEBI pre-trade compliance verification.

##### Decisions
- Kept all `3` segment-locked adapters (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX) inside single canonical crate `crates/tf-brokers` (`22` `tf-*` crate topology).

---

#### `tf-p2-f7-t1` — Implement Fyers MCX adapter (`BrokerId=3`)
- **Bead ID:** `tf-p2-f7-t1`
- **Parent:** `tf-p2-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C01` (`crates/tf-brokers/src/adapters/fyers.rs`, `crates/tf-brokers/proto/fyers_tbt.proto`, `crates/tf-brokers/src/proto_gen/`)

##### Objective
Implement Fyers v3 (`broker-fyers`, `BrokerId=3`, locked exclusively to **MCX Commodities**) dual-transport decoder: Big-Endian HSM v3 `dp` 5-level snapshots/updates (`'S'`/`'U'`) and reusable `prost 0.14.6` Protobuf 50-level TBT truncated to top-5 `TickL5`.

##### Description
Decode BE HSM v3 frames (`msg_len`, `msg_type=6`, `scrip_count`, `'S'=83`/`'U'=85`, `topic_id`, scaled `i32` fields with `100` MCX multiplier). For TBT Protobuf (`xtask` pregenerated `.rs` committed in `crates/tf-brokers/src/proto_gen/`), reuse a thread-local `FyersTbtMessage` buffer via `clear()` + `merge()` maintaining sorted `[DepthLevel; 50]` arrays and projecting top-5 into `TickL5` with zero steady-state heap allocs. Enforce segment lock rejecting non-MCX orders (`Err(BrokerError::SegmentLocked)`), OTP/TOTP/PIN token exchange, `Clear Balance` vs `Collaterals`, and `orderTag` (18-char `broker_tag`).

##### Context
- Wire spec: [C01 Sub-Spec](../../spec/subspecs/C01_broker_wire_protocols_and_black76_math.md) §1.6 & §2.2.

##### Priority
`P0`

##### Dependencies
- `tf-p1-f5-t6`

##### Predecessors
- `tf-p1-f5-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift; MCX segment lock enforced; zero AngelOne/Upstox code)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f7-t1`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers --features broker-fyers --lib adapters::fyers`

##### Activity Log
- `2026-12-28`: Repurposed `tf-p2-f7-t1` for Fyers MCX adapter (`broker-fyers`, `BrokerId=3`).

##### Decisions
- Used thread-local `clear()` + `merge()` message reuse to satisfy `NFR-C01-03` (`0` steady-state allocations/tick) and enforced strict MCX segment lock.

---

#### `tf-p2-f7-t2` — Build `LiveBrokerAccountState` capital fetcher
- **Bead ID:** `tf-p2-f7-t2`
- **Parent:** `tf-p2-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C01`, `C03` (`crates/tf-brokers/src/account_state.rs`)

##### Objective
Implement the `LiveBrokerAccountState` live-capital, funds, collateral, and CNC holdings fetcher across `Dhan=1`, `Zerodha=2`, and `Fyers=3` enforcing `15 s` background poll, `<= 5 s` pre-order freshness, and fail-closed `> 30 s` `BlockReason::StaleBrokerCapital`.

##### Description
Poll authenticated broker funds/margins/positions/holdings endpoints every `15 s` (`TF_BROKER_CAPITAL_POLL_SEC=15`) through Envoy (`egress:3128`) storing separate `available_cash_paise`, `collateral_paise`, `used_margin_paise`, `cnc_holdings` (by ISIN for short-delivery prevention), and monotonic `fetched_at_ns`. Before any `Opening`/`ScaleIn` order, require snapshot age `<= 5 s` (triggering immediate single-flight refresh if `5 s < age <= 30 s`). If snapshot age exceeds `30 s` (`> 30 s`) or refresh fails, fail closed immediately returning `BlockReason::StaleBrokerCapital` and emit C12 `P1` alert (`RiskReducing`/`EmergencyFlatten` remain unblocked).

##### Context
- Guarantees TrueFill trades exclusively against verified real broker cash/collateral/holdings — never stale static config budgets.

##### Priority
`P0`

##### Dependencies
- `tf-p1-f5-t6`, `tf-p2-f7-t1`

##### Predecessors
- `tf-p1-f5-t6`, `tf-p2-f7-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact `LiveBrokerAccountState` contract (`15 s` poll, `<= 5 s` pre-order freshness, `> 30 s` fail-closed `StaleBrokerCapital`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit tests verify `4 s` pass, `12 s` refresh-then-allow, `31 s` fail-closed `BlockReason::StaleBrokerCapital`, and unblocked `RiskReducing` exit
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f7-t2`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers --all-features --lib account_state`

##### Activity Log
- `2026-12-28`: Repurposed `tf-p2-f7-t2` for `LiveBrokerAccountState` live-capital/funds/holdings fetcher.

##### Decisions
- Kept `RiskReducing` and `EmergencyFlatten` exempt from `StaleBrokerCapital` so exiting risk is never blocked by a broker funds-API blip.

---

#### `tf-p2-f7-t3` — Enforce single-underlying lock & capital scaling
- **Bead ID:** `tf-p2-f7-t3`
- **Parent:** `tf-p2-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C02`, `C03`, `C04` (`crates/tf-oms/src/broker_lock.rs`, `crates/tf-core/src/capital_spec.rs`)

##### Objective
Enforce prior `ADR-C16-04` `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05, superseding legacy = 1)` baseline (**superseded in `tf-p2-f13-t6` by regime-conditioned Top-20 decreasing-conviction allocator `RACE-26`**) paired with integer-exact `StrategyCapitalSpec` live-capital scaling retained across both paths.

##### Description
Implement `BrokerSymbolLockGuard` tracking the active underlying per broker account (`Dhan=1`, `Zerodha=2`, `Fyers=3`) across open positions, working `Opening` orders, and active C18 deployments. Any `Opening`/`ScaleIn` intent targeting a different underlying on the same broker returns `BlockReason::BrokerSingleSymbolLock` (allowing `RiskReducing`/`EmergencyFlatten` on existing symbols and permitting switch only after `net_qty == 0` and `0` working orders). Implement `StrategyCapitalSpec` scaling lot sizing dynamically against live `LiveBrokerAccountState.available_cash_paise` using integer floor division (never rounding up past `85%` peak margin headroom).

##### Context
- Prevents cross-underlying margin interference and guarantees clean, deterministic capital scaling per segment-locked broker account.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f7-t2` (`LiveBrokerAccountState`)

##### Predecessors
- `tf-p2-f7-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05, superseding legacy = 1)` enforced across all 3 brokers (`BlockReason::BrokerSingleSymbolLock`)
- [ ] `StrategyCapitalSpec` uses exact integer `i128` floor scaling with zero `f32`/`f64`
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass)
- [ ] Unit tests prove conflicting symbol rejected, switch allowed once flat, and capital scaling scales linearly with `LiveBrokerAccountState`
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f7-t3`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms --lib broker_lock && cargo test -p tf-core --lib capital_spec`

##### Activity Log
- `2026-12-28`: Repurposed `tf-p2-f7-t3` for `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05, superseding legacy = 1)` and `StrategyCapitalSpec` scaling.

##### Decisions
- Releasing a broker's active underlying lock requires both `net_qty == 0` and `0` working/ambiguous orders to prevent race conditions during unwinds.

---

#### `tf-p2-f7-t4` — Verify SEBI pre-trade compliance & 3-broker fixtures
- **Bead ID:** `tf-p2-f7-t4`
- **Parent:** `tf-p2-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C01`, `C02`, `C03` (`crates/tf-brokers/tests/three_broker_contracts.rs`, `crates/tf-rms/tests/sebi_pretrade_compliance.rs`)

##### Objective
Verify all `3` segment-locked broker adapters (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX) against golden fixtures and prove end-to-end **full SEBI pre-trade compliance** (`50:50`, 4-snapshot peak margin `<= 85%`, hedge-first, freeze-qty, CNC holdings short-delivery check).

##### Description
Run two comprehensive integration suites:
1. `three_broker_contracts.rs`: decodes captured golden binary/Protobuf/REST frames for `Dhan=1`, `Zerodha=2`, and `Fyers=3` asserting uncrossed books, exact `Price(i64)` scaling, `FLAG_PARTIAL_L5`, malformed-frame drop without panic (`tf_broker_decode_errors_total`), segment lock enforcement, `supports_client_tag == true` (18-char `broker_tag`), `splits_cash_collateral == true`, and `20%` emergency OPS bucket preemption.
2. `sebi_pretrade_compliance.rs`: proves pre-trade gate blocks (a) `< 50%` cash-to-collateral breach, (b) 4-snapshot peak margin exceeding `<= 85%`, (c) naked short before hedge-first long leg fill, (d) unsplit quantity exceeding `freeze_qty`, and (e) Zerodha EQ CNC sell exceeding verified `LiveBrokerAccountState.cnc_holdings` (preventing short delivery auction penalty).

##### Context
- Capability matrix & SEBI controls: [C01](../../spec/components/C01_broker_gateway_market_data.md) `FR-C01-01`, [C03](../../spec/components/C03_indian_rms_span_charges.md).

##### Priority
`P0`

##### Dependencies
- `tf-p2-f7-t1`, `tf-p2-f7-t2`, `tf-p2-f7-t3`

##### Predecessors
- `tf-p2-f7-t1`, `tf-p2-f7-t2`, `tf-p2-f7-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] All 3 broker contract fixtures pass (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX); zero AngelOne/Upstox tests remain
- [ ] All 5 SEBI pre-trade compliance checks (`50:50`, 4-snapshot peak margin `<= 85%`, hedge-first, freeze-qty, CNC short-delivery block) pass deterministically
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f7-t4`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-brokers --all-features --test three_broker_contracts && cargo test -p tf-rms --test sebi_pretrade_compliance`

##### Activity Log
- `2026-12-28`: Repurposed `tf-p2-f7-t4` for full SEBI pre-trade compliance verification and 3-broker contract fixture tests.

##### Decisions
- Verified malformed/truncated frames increment drop metrics cleanly with zero panics and blocked CNC short-delivery sells fail closed before reaching Zerodha REST.

---

---

### Feature `tf-p2-f10` — Build UI v2 safety cockpit

#### `tf-p2-f10` — Build UI v2 safety cockpit
- **Bead ID:** `tf-p2-f10`
- **Parent:** `tf-p2`
- **Type:** `feature`
- **Estimated Effort:** `4 atomic tasks (~20 min total)`
- **Research Completed:** `yes`
- **Owning Component(s):** `UI` (`ui/src/shell/*`, `ui/src/views/*`)

##### Objective
Deliver UI v2 safety cockpit on top of UI v1 (plain-English non-technical labels, **zero `C01..C23` in UI strings**, styled from bundled `design/paper/` — `64` base boards expanded to **`102` Paper screens** in `tf-p4-f11-t6`, high-detail plain-English progressive disclosure, `"6-Digit Phone Code (Authenticator App)"` — per `ADR-UI-04`/`ADR-UI-05`): Sticky Safety Header with `SafetyHeaderErrorBoundary` raw-HTML kill fallback, **Approvals & Alerts** queue, **Risk & Rules** editor, and **Live Promotions** (`Strategy × 3 Brokers`) matrix view.

##### Description
Strictly zero trading/risk/Greek calculation in TypeScript (`Paise(i64)` / `Price(i64)` integer formatting only), typed DTOs from `make contracts` (`0` drift), `Shift+Escape` Kill modal, `0 ms` conflation bypass on `tf.kill.latch` and `tf.alerts.ack`, and `NetworkOnly` Service Worker rules on `/api/*`, `/ws/*`, `/oob-kill/*`, and `/auth/*`.

##### Context
- Spec: [UI_operator_command_center.md](../../spec/components/UI_operator_command_center.md) `FR-UI-01`, `FR-UI-05`, Views 3, 4, 9.

##### Priority
`P0`

##### Dependencies
- `tf-p1-f9-t4` (UI v1 shell, `ConflatedStreamClient`, `sw.ts`), `tf-p2-f1-t5`, `tf-p2-f3-t5`, `tf-p2-f5-t6`, `tf-p2-f6-t4`.

##### Predecessors
- `tf-p1-f9-t4`, `tf-p2-f5-t6`, `tf-p2-f6-t4`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f10`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `make contracts && make ui-check`

##### Activity Log
- `2026-12-27`: Decomposed `tf-p2-f10` into 4 atomic task beads `tf-p2-f10-t1..t4`.

##### Decisions
- Mounted `SafetyHeaderErrorBoundary` outside all route boundaries so even a total JS crash across views leaves a working raw-HTML `/oob-kill/trip` button.

---

#### `tf-p2-f10-t1` — Build Sticky Safety Header boundary
- **Bead ID:** `tf-p2-f10-t1`
- **Parent:** `tf-p2-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `UI` (`ui/src/shell/SafetyHeader.tsx`, `ui/src/shell/ErrorBoundaries.tsx`)

##### Objective
Implement the persistent Sticky Safety Header (`LIVE` `#be123c` / `PAPER` `#1d4ed8` / `KILLED` lock ribbon) wrapped in `SafetyHeaderErrorBoundary` with a raw-HTML `POST /oob-kill/trip` fallback button.

##### Description
Render mode badge, MTM (`₹`), net `Δ/Γ/ν`, Margin `%`, `50:50` ratio pill (crimson `< 52%`), Regime pill, 3-broker latency dots (`Dhan`, `Zerodha`, `Fyers`), alert bell, `3,000 ms` `STALE DATA` ribbon, and right-pinned `>= 44×44 px` crimson `KILL SWITCH` button (`Shift+Escape` opens Scope/Mode modal; `0 ms` bypass on `tf.kill.latch` and `tf.alerts.ack`; `BroadcastChannel` tab sync). On JS throw inside the header, `SafetyHeaderErrorBoundary` renders a zero-dependency bare HTML `<button>` calling `fetch('/oob-kill/trip', { method: 'POST' })`.

##### Context
- Spec: [UI_operator_command_center.md](../../spec/components/UI_operator_command_center.md) `FR-UI-01`, `FR-UI-05`, §6.2.

##### Priority
`P0`

##### Dependencies
- `tf-p1-f9-t4`, `tf-p2-f5-t6`

##### Predecessors
- `tf-p1-f9-t4`, `tf-p2-f5-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f10-t1`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- SafetyHeader`

##### Activity Log
- `2026-12-27`: Created atomic bead for Sticky Safety Header and `SafetyHeaderErrorBoundary`.

##### Decisions
- Kept zero single-key order shortcuts mapped globally to prevent accidental live submissions.

---

#### `tf-p2-f10-t2` — Build Action Center approval view
- **Bead ID:** `tf-p2-f10-t2`
- **Parent:** `tf-p2-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `UI` (`ui/src/views/ActionCenterView.tsx`)

##### Objective
Build View 3 **Approvals & Alerts** (`/action-center`, shortcut `g 3`, zero `C01..C23` codes in UI strings) showing pending Semi-Auto approvals with expiry countdown, inbound HMAC webhook log, reconciliation diffs, and unacked alerts.

##### Description
Wire typed `GET /api/v1/oms/{mode}/approvals`, `/api/v1/brokers/reconciliation/diffs`, `/api/v1/notifications`, `POST /api/v1/action-center/{id}/approve` (`TOTP` modal in `LIVE` + `X-Idempotency-Key` + disable-on-submit), downward-only qty modify, Reject-with-reason, and `ACK` alert button clearing P0 audio siren across tabs via `tf.alerts.ack`.

##### Context
- Spec: [UI_operator_command_center.md](../../spec/components/UI_operator_command_center.md) View 3 (`Action Center`).

##### Priority
`P1`

##### Dependencies
- `tf-p2-f10-t1`, `tf-p2-f1-t5`

##### Predecessors
- `tf-p2-f10-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f10-t2`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- ActionCenterView`

##### Activity Log
- `2026-12-27`: Created atomic bead for UI v2 Action Center view.

##### Decisions
- Enforced downward-only qty override in Action Center UI so an operator can reduce exposure quickly without increasing risk past RMS check.

---

#### `tf-p2-f10-t3` — Build RMS stress policy editor view
- **Bead ID:** `tf-p2-f10-t3`
- **Parent:** `tf-p2-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `UI` (`ui/src/views/RmsPolicyView.tsx`)

##### Objective
Build View 4 **Risk & Rules** (`/rms`, shortcut `g 4`, zero `C01..C23` codes in UI strings) rendering 16-scenario SPAN + `7×3` stress matrix, What-If margin calculator, F&O ban / delivery ramp radar, SEBI compliance strip, and Policy editor with Anti-Tilt badge.

##### Description
Connect `GET /api/v1/rms/accounts/{id}/{margin,stress}`, `POST /api/v1/rms/what-if/margin`, `GET /api/v1/policies/{active,runtime-state}`, `POST /api/v1/policies/dry-run`, and `PUT /api/v1/policies/activate` (instant tightening; TOTP modal on loosening; displays clear `409 ERR_POLICY_ANTI_TILT_ACTIVE` banner + optional `schedule_if_anti_tilt` toggle when market is open). Format every rupee value from integer `Paise(i64)` DTOs with `en-IN` grouping and zero browser math.

##### Context
- Spec: [UI_operator_command_center.md](../../spec/components/UI_operator_command_center.md) View 4 (`RMS, Constraints & Market Rules`).

##### Priority
`P1`

##### Dependencies
- `tf-p2-f10-t1`, `tf-p2-f2-t5`, `tf-p2-f3-t5`

##### Predecessors
- `tf-p2-f10-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f10-t3`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- RmsPolicyView`

##### Activity Log
- `2026-12-27`: Created atomic bead for UI v2 RMS, Stress, What-If, and C16 Policy editor view.

##### Decisions
- Kept all `7×3` cell P&L values and cash-ratio percentages computed strictly server-side in Rust.

---

#### `tf-p2-f10-t4` — Build C18 strategy broker matrix view
- **Bead ID:** `tf-p2-f10-t4`
- **Parent:** `tf-p2-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `UI` (`ui/src/views/LifecycleMatrixView.tsx`)

##### Objective
Build View 9 **Live Promotions** (`/lifecycle`, shortcut `g 9`, zero `C01..C23` codes in UI strings) displaying the `(Strategy × 3 Brokers)` 9-stage matrix (`Dhan` F&O, `Zerodha` EQ, `Fyers` MCX), slide-over Promotion Dossier drawer, live cash headroom freshness indicator, and TOTP-gated approval/revoke controls.

##### Description
Connect `GET /api/v1/governance/matrix` + WS `tf.certs.updated` showing active stages, cert expiry countdowns, and 283-byte cert hash badges. Slide-over Dossier drawer displays machine-check statuses (`dsr_min=0.95`, `pbo_max=0.10`, `min_shadow_days=10`, `min_shadow_trades=30`, `max_portfolio_corr=0.65`, `min_broker_cash_headroom_pct=20%`, 4 artifact hashes, C20 scorecard), disabling Approve until all pass. Require TOTP + `X-Idempotency-Key` on Approve; expose zero-TOTP `DRAIN_ONLY`/`RETIRED` brake button.

##### Context
- Spec: [UI_operator_command_center.md](../../spec/components/UI_operator_command_center.md) View 9 (`C18 Lifecycle & Broker Matrix`).

##### Priority
`P1`

##### Dependencies
- `tf-p2-f10-t1`, `tf-p2-f6-t4`

##### Predecessors
- `tf-p2-f10-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f10-t4`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- LifecycleMatrixView`

##### Activity Log
- `2026-12-27`: Created atomic bead for UI v2 C18 Strategy×Broker Matrix view.

##### Decisions
- Physically hid/disabled Approve button whenever `machine_checks_passed === false` matching `FR-C18-03`.

---

---

### Feature `tf-p2-f11` — Close Phase 2 human gates

#### `tf-p2-f11` — Close Phase 2 human gates
- **Bead ID:** `tf-p2-f11`
- **Parent:** `tf-p2`
- **Type:** `feature`
- **Estimated Effort:** `2 human decision gates (~10 min operator time)`
- **Research Completed:** `yes`
- **Owning Component(s):** `Operator Governance` (`HG-04`, `HG-05`)

##### Objective
Execute final human-in-the-loop verification gates (`HG-04` 1-lot manual micro-live trade reconciliation within `±₹0.05` and `HG-05` Phase 2 exit sign-off after **`20/20` chaos exam `D01..D20`** including `tf-p2-f13-t8`).

##### Description
Blocks transition from Phase 2 (`tf-p2`) to live capital allocation and marks the mandatory hard-capital checkpoint specified in [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md).

##### Context
- Hard capital rule: [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) §1 & Phase 2 Exit Gates.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f9` (all 12 chaos drills passing), `tf-p2-f10` (UI v2 safety cockpit green).

##### Predecessors
- `tf-p2-f9`, `tf-p2-f10`

##### Impediments
- Requires active NSE/NFO market hours and real operator TOTP confirmation for `HG-04`.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f11`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-cli certs verify --check-openbao && test "$(jq -r .ci_exit_code artifacts/chaos/latest/scorecard.json)" = "0"`

##### Activity Log
- `2026-12-27`: Decomposed `tf-p2-f11` into 2 human decision beads `tf-p2-f11-d1` and `tf-p2-f11-d2`.

##### Decisions
- Modeled both gates explicitly as `decision` beads so autonomous agents can never self-approve live capital deployment.

---

#### `tf-p2-f11-d1` — Approve HG-04 1-lot micro-live reconciliation
- **Bead ID:** `tf-p2-f11-d1`
- **Parent:** `tf-p2-f11`
- **Type:** `decision`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `Operator Governance` (`C01`, `C02`, `C03`, `C18`, `C19`)

##### Objective
`HG-04`: Execute one 1-lot manual micro-live trade via a signed 283-byte C18 `PromotionCert` and reconcile broker contract note charges within `±₹0.05` (`±5 paise`).

##### Description
Human operator signs a `MICRO_LIVE` (`max_lots=1`) cert in View 9 (`/lifecycle`) using RFC 6238 TOTP, executes one round-trip 1-lot liquid NSE/NFO trade during market hours, downloads the real broker contract note, verifies `broker_tag` echoed in `order_book`, confirms C03 `ChargeBreakdown` matches every line item (brokerage, STT, exchange txn, SEBI, IPFT, stamp duty, `18%` GST) within `±₹0.05`, and records reconciliation result in `Activity Log`.

##### Context
- Exit gate P2-G6: [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) Phase 2 Exit Gate #5.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f9` (14/14 chaos drills green), `tf-p2-f10` (UI v2 ready).

##### Predecessors
- `tf-p2-f9`, `tf-p2-f10`

##### Impediments
- Human gate: requires real broker account funded for `1` lot and live NSE/NFO trading session.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f11-d1`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-cli certs verify --check-openbao && tf-cli status --mode live --json`

##### Activity Log
- `2026-12-27`: Created `HG-04` human decision bead for 1-lot micro-live contract-note reconciliation.

##### Decisions
- Strictly capped `HG-04` certificate to `max_lots = 1` with `ttl_days = 7`.

---

#### `tf-p2-f11-d2` — Sign HG-05 Phase 2 live readiness
- **Bead ID:** `tf-p2-f11-d2`
- **Parent:** `tf-p2-f11`
- **Type:** `decision`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `Operator Governance` (`tf-p2` Exit Gate)

##### Objective
`HG-05`: Operator reviews Phase 2 quantitative exit scorecard (`5M` replay parity, `< 36.21 µs` budget, **`20/20` chaos drills `D01..D20`**, `ARCH-01..ARCH-14`, `HG-04` `±₹0.05` reconciliation) and signs off before enabling live capital.

##### Description
Operator inspects: (1) `artifacts/chaos/latest/scorecard.json` (`drills_passed == 20`, `ci_exit_code == 0`, `< 240 s`), (2) `determinism_5m` bit-exact BLAKE3 hash report (`0 paise` diff), (3) `kernel_full_dispatch` (`< 36.21 µs` p99) and `l5_sim_throughput_5m` (`>= 1.5M ticks/s`) Criterion outputs, (4) `ARCH-01..ARCH-14` clean CI run, and (5) `HG-04` broker contract note delta `<= ±5 paise`. Closes `tf-p2` only on explicit operator approval.

##### Context
- Exit gates: [Phase 2 README](README.md) §2 (`P2-G1..P2-G7`), [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) §1.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f11-d1` (`HG-04` reconciled green).

##### Predecessors
- `tf-p2-f11-d1`

##### Impediments
- Human gate: awaits explicit operator sign-off after inspecting all Phase 2 evidence artifacts.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f11-d2`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `jq -e '.drills_passed == 20 and .ci_exit_code == 0 and .overall_status == "PASS"' artifacts/chaos/latest/scorecard.json`

##### Activity Log
- `2026-12-27`: Created `HG-05` human sign-off decision bead gating Phase 2 exit and live capital.

##### Decisions
- Kept `tf-p2-f11-d2` mandatory before any scaled live strategy capital is approved beyond `HG-04`.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P2_f8_f9_c20_chaos_12_drills](P2_f8_f9_c20_chaos_12_drills.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
