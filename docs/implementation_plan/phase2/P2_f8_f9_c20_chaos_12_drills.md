# TrueFill Implementation Plan — Phase 2 (`tf-p2-f8`, `tf-p2-f9`): C20 Chaos Harness & 14 Nightmare Drills (`m0020`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p2-f8, tf-p2-f9` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P2_F8["tf-p2-f8\n(Atomic Leaf Beads)"]
  TF_P2_F9["tf-p2-f9\n(Atomic Leaf Beads)"]
  TF_P2_F8 --> TF_P2_F9
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P2_F8 f0
  class TF_P2_F9 f1
```

---
### Feature `tf-p2-f8` — Build C20 chaos runner harness

#### `tf-p2-f8` — Build C20 chaos harness
- **Bead ID:** `tf-p2-f8`
- **Parent:** `tf-p2`
- **Type:** `feature`
- **Estimated Effort:** `3 atomic tasks (~15 min total)`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos`, `bins/tf-chaos-runner`, `crates/app-migrations`, `crates/arch-tests`)

##### Objective
Build the hermetically isolated loopback-only chaos verification harness (`m0020` `chaos_scorecards`, `crates/tf-chaos`, `bins/tf-chaos-runner`) physically incapable of dialing any live broker endpoint (`exit 4`) or entering production binaries (`ARCH-03`).

##### Description
Provides the 3 stateful loopback Axum REST + `tokio-tungstenite 0.30.0` WS mock brokers (`127.0.0.1:19101..19103`: `Dhan=1`, `Zerodha=2`, `Fyers=3`), seeded fault-injection script engine, ephemeral `compose.test.yaml` sandbox lifecycle with `Drop` cleanup, atomic `scorecard.json`/`.md` writer, and strict CI exit codes `0..5`.

##### Context
- Spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) `FR-C20-01`, `FR-C20-02`, `FR-C20-05`, §6.

##### Priority
`P0`

##### Dependencies
- `tf-p1-f3-t6` (ephemeral `compose.test.yaml` foundation), `tf-p2-f6-t1` (prior migrations).

##### Predecessors
- `tf-p1-f3-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f8`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-chaos -p tf-chaos-runner --all-targets && cargo test -p arch-tests -- arch_03`

##### Activity Log
- `2026-12-27`: Decomposed `tf-p2-f8` into 3 atomic task beads `tf-p2-f8-t1..t3`.

##### Decisions
- Enforced DNS-resolved `IpAddr::is_loopback()` panic guard (exit `4`) and `ARCH-03` production binary exclusion test in CI.

---

#### `tf-p2-f8-t1` — Add C20 m0020 chaos_scorecards migration
- **Bead ID:** `tf-p2-f8-t1`
- **Parent:** `tf-p2-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/app-migrations/src/m0020_tf_chaos_ui_and_sql_roles.rs`)

##### Objective
Create `chaos_scorecards` CI audit table in reversible SeaORM 2.0 migration `m0020_tf_chaos_ui_and_sql_roles.rs` (plus read-only `GET /api/v1/chaos/scorecards` endpoint).

##### Description
Define `chaos_scorecards` (`run_id UUID PK`, `kernel_version`, `git_sha`, `master_seed`, `overall_status CHECK IN ('PASS','FAIL')`, `ci_exit_code SMALLINT CHECK (0..5)`, `drills_passed`, `drills_total`, `duration_ms`, `scorecard_json JSONB`, `created_at`). Expose strictly read-only `GET /api/v1/chaos/scorecards` (zero fault-injection HTTP routes in `api-gateway`). Verify clean `up -> down -> up`.

##### Context
- Schema DDL: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) §6.3, [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) §2.2 row `m0020`.

##### Priority
`P1`

##### Dependencies
- `tf-p2-f6-t1`

##### Predecessors
- `tf-p2-f6-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f8-t1`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p app-migrations -- m0020_chaos_scorecards`

##### Activity Log
- `2026-12-27`: Created atomic bead for `chaos_scorecards` table in `m0020`.

##### Decisions
- Enforced zero fault-injection endpoints inside `services/api-gateway` so production binaries can never inject mock faults.

---

#### `tf-p2-f8-t2` — Build tf-chaos loopback mock broker
- **Bead ID:** `tf-p2-f8-t2`
- **Parent:** `tf-p2-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos/src/{loopback_guard,mock_broker,fault_script,sandbox}.rs`)

##### Objective
Implement `LoopbackOnlyEndpoint` DNS-resolved `IpAddr::is_loopback()` panic guard, 3 scriptable fault-injecting mock brokers (`127.0.0.1:19101..19103`), and ephemeral `tf-chaos-<run_id>` sandbox cleanup.

##### Description
Implement `LoopbackOnlyEndpoint::parse_and_resolve()` rejecting `https://`/`wss://` and panicking immediately if ANY DNS-resolved IP fails `ip.is_loopback()`. Build Axum REST + Tungstenite WS mocks supporting `HttpStatus`, `DelayMs`, `DropTcpAfterAccept`, `RejectMarketOrder`, `PartialFillThenReject`, `DisconnectImmediate`, `SilentStallMs`, `DuplicateAndShuffleFills`, and `InjectFlashGap`. Add sandbox provisioner using isolated ports (`15432`, `16379`, `14222`, `18200`) and Rust `Drop` cleanup.

##### Context
- Spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) `FR-C20-01`, `FR-C20-02`, §6.2.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t1`

##### Predecessors
- `tf-p2-f8-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f8-t2`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-chaos --lib loopback_guard mock_broker fault_script`

##### Activity Log
- `2026-12-27`: Created atomic bead for `LoopbackOnlyEndpoint` and 5-broker fault-injecting mock.
- `2026-12-28`: Updated to 3 segment-locked mock brokers (`127.0.0.1:19101..19103`: `Dhan=1`, `Zerodha=2`, `Fyers=3`).

##### Decisions
- Verified negative tests passing external domain/IP (`8.8.8.8`, `https://api.kite.trade`) panic before opening any TCP socket.

---

#### `tf-p2-f8-t3` — Build tf-chaos-runner CLI verify ARCH-03
- **Bead ID:** `tf-p2-f8-t3`
- **Parent:** `tf-p2-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`bins/tf-chaos-runner/src/main.rs`, `crates/tf-chaos/src/scorecard.rs`, `crates/arch-tests/tests/prod_no_chaos.rs`)

##### Objective
Build `bins/tf-chaos-runner` emitting atomic `scorecard.json`/`.md` with exact exit codes `0..5` and verify `ARCH-03` excludes `tf-chaos` from all 9 production binaries.

##### Description
Parse `--drill 1..12|all`, `--seed <u64>`, `--max-runtime-secs 180`, write forensic failure bundles (`wal.parquet`, `mock_*.jsonl`, `alert_events.json`) under `artifacts/chaos/<run_id>/<drill_id>/` on any failure, persist `scorecard.json` matching §6.4 schema, and return exact exit code (`0=PASS`, `1=drill fail`, `2=determinism/parity`, `3=infra`, `4=loopback violation`, `5=timeout`). Verify `cargo metadata` in `arch-tests` confirms `tf-chaos` has zero edges from any of the 9 production binaries.

##### Context
- Spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) `FR-C20-05`, §6.4, `ARCH-03`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t2`

##### Predecessors
- `tf-p2-f8-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f8-t3`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-chaos-runner --all-targets && cargo test -p arch-tests -- arch_03`

##### Activity Log
- `2026-12-27`: Created atomic bead for `tf-chaos-runner` CLI, scorecard JSON, and `ARCH-03` guard.

##### Decisions
- Kept passing artifact bundles unpersisted by default (`keep_passing_artifacts=false`) to keep CI disk usage lean while preserving full reproducers on failure.

---

---

### Feature `tf-p2-f9` — Execute 14 nightmare chaos drills

#### `tf-p2-f9` — Pass 14 nightmare chaos drills
- **Bead ID:** `tf-p2-f9`
- **Parent:** `tf-p2`
- **Type:** `feature`
- **Estimated Effort:** `13 atomic drill tasks (~65 min total)`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos/src/drills/d01..d14*.rs`)

##### Objective
Implement and pass all 14 deterministic Indian-market nightmare drills (`seed 1001..1014`, incl. `D13` accidental second-host `host_session_locks` conflict `RACE-19` + `> 30 s` `StaleBrokerCapital` fail-closed & `D14` `256 GB` `<= 125 GB` cap prune + screener position-pinning guard `RACE-20`) inside the isolated loopback sandbox in `< 210 s` total runtime (`ci_exit_code == 0`).

##### Description
Each drill runs as an isolated atomic bead (`tf-p2-f9-t01..t12` covering `D01..D12` plus `tf-p2-f9-t13` covering `D13` & `D14`) testing one distinct production catastrophe class across C01, C02, C03, C06, C08, C09, C11, C12, C13, C16, C18, C19, C22, and the `oms_fills.is_virtual_netting` tax contract (Drill 12 full `m0019` `SQLSTATE 23514` FIFO tax run re-executes in Phase 4 `tf-p4-f9`).

##### Context
- Exact drill matrix: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) §2.1 (`FR-C20-03`).

##### Priority
`P0`

##### Dependencies
- `tf-p2-f4-t7` (C09 kernel + WAL + replay), `tf-p2-f5-t7` (C19 + `tf-watchdog` + CLI), `tf-p2-f6-t5` (C18 Ed25519 certs), `tf-p2-f7-t4` (3 brokers + SEBI compliance), `tf-p2-f8-t3` (`tf-chaos-runner`).

##### Predecessors
- `tf-p2-f4-t7`, `tf-p2-f5-t7`, `tf-p2-f6-t5`, `tf-p2-f7-t4`, `tf-p2-f8-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f9`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-chaos-runner --drill all --seed 20261227 --max-runtime-secs 210`

##### Activity Log
- `2026-12-27`: Decomposed `tf-p2-f9` into 12 atomic drill beads `tf-p2-f9-t01..t12`.
- `2026-12-28`: Added `tf-p2-f9-t13` covering Chaos Drills `D13` (`RACE-19`) and `D14` (`RACE-20`), updating exam suite to `14/14` drills.

##### Decisions
- Assigned one atomic bead per nightmare drill so regressions isolate directly to a single drill ID and seed.

---

#### `tf-p2-f9-t01` — Verify Drill 01 partial hedge fill
- **Bead ID:** `tf-p2-f9-t01`
- **Parent:** `tf-p2-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos/src/drills/d01_ws_drop_basket.rs`)

##### Objective
Verify Drill 01 (`seed 1001`, timeout `15 s`): partial/WS-dropped hedge leg inside `HedgeFirstBasket` leaves zero unhedged short excess at every tick.

##### Description
Setup NIFTY `245000000:CE` Long Hedge (`150` qty) + `242000000:CE` Short (`150` qty) on `Dhan(1)` with pre-certified standby `Zerodha(2)`. Drop `Dhan(1)` WS + stall REST `100 ms` right after hedge fills before short leg dispatches. Assert `short_qty <= long_hedge_qty` at every tick, clean standby failover or safe floor-scaled abort, zero naked margin spike on `tf.risk.events`, and `SINGLE_BROKER_FAILOVER` `P1` alert.

##### Context
- Drill spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) Drill 01.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t3`, `tf-p2-f4-t7`, `tf-p2-f7-t4`

##### Predecessors
- `tf-p2-f8-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f9-t01`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-chaos-runner --drill 1 --seed 1001 --max-runtime-secs 15`

##### Activity Log
- `2026-12-27`: Created atomic bead for C20 Drill 01.

##### Decisions
- Pinned deterministic `seed 1001` matching C20 specification verbatim.

---

#### `tf-p2-f9-t02` — Verify Drill 02 resilient FLATTEN_ALL unwind
- **Bead ID:** `tf-p2-f9-t02`
- **Parent:** `tf-p2-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos/src/drills/d02_flatten_500_illiquid.rs`)

##### Objective
Verify Drill 02 (`seed 1002`, timeout `25 s`): `FLATTEN_ALL` survives HTTP `500` errors, skips manual `0`-qty mobile close, slices past `freeze_qty`, and exits short legs before long hedges via step-limit fallback.

##### Description
Setup open `Zerodha(2)` Iron Condor (`-3,600` Short `24200 CE` > `1,800` `freeze_qty`, `+3,600` Long `24500 CE`, manual `0`-qty `24000 PE`). Trip `truefill kill --scope global --mode flatten` with mock returning HTTP `500` on calls `1..3` plus `ERR_ILLIQUID_MARKET_BLOCKED` on `MARKET`. Assert `tf:kill:global:all == FLATTEN_ALL`, `0` reversal on `24000 PE`, `1,800+1,800` short-first tick-aligned step-limit fills strictly before long exit, final `net_qty == 0`, `P0` alert, and `KILLED_FAIL_CLOSED` state.

##### Context
- Drill spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) Drill 02.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t3`, `tf-p2-f5-t7`

##### Predecessors
- `tf-p2-f8-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f9-t02`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-chaos-runner --drill 2 --seed 1002 --max-runtime-secs 25`

##### Activity Log
- `2026-12-27`: Created atomic bead for C20 Drill 02.

##### Decisions
- Verified exact `exit_order_sequence.json` timestamp ordering proves zero Bucket-3 long-hedge exit precedes Bucket-1 completion.

---

#### `tf-p2-f9-t03` — Verify Drill 03 duplicate fill idempotency
- **Bead ID:** `tf-p2-f9-t03`
- **Parent:** `tf-p2-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos/src/drills/d03_dup_shuffled_fills.rs`)

##### Objective
Verify Drill 03 (`seed 1003`, timeout `10 s`): duplicate out-of-order WS plus REST fill floods book exact single `net_qty == 150` with `0` FSM errors.

##### Description
Place working BUY `150` qty `NFO:NIFTY:FUT:20261231:0:FUT` on `Dhan(1)` (`Price(24_350_0000)`). Inject 3 partial fills (`50/50/50`) duplicated `5×` on WS and `2×` on REST recon, shuffled so fill `#3` arrives before fill `#1`. Assert final `net_qty == 150`, exact `Paise` avg price and margin, terminal `OrderState::Filled`, and `0` invalid transition errors on `tf.oms.events.live`.

##### Context
- Drill spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) Drill 03.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t3`, `tf-p2-f1-t7`

##### Predecessors
- `tf-p2-f8-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f9-t03`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-chaos-runner --drill 3 --seed 1003 --max-runtime-secs 10`

##### Activity Log
- `2026-12-27`: Created atomic bead for C20 Drill 03.

##### Decisions
- Asserted `0`-paise avg-price delta regardless of message delivery permutation.

---

#### `tf-p2-f9-t04` — Verify Drill 04 HTTP 504 reconciliation
- **Bead ID:** `tf-p2-f9-t04`
- **Parent:** `tf-p2-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos/src/drills/d04_ambiguous_timeout.rs`)

##### Objective
Verify Drill 04 (`seed 1004`, timeout `12 s`): `DropTcpAfterAccept` / HTTP `504` timeout after order accept transitions to `Ambiguous` and reconciles via 18-char `broker_tag` with `0` duplicate orders.

##### Description
Submit BUY `75` qty `NFO:NIFTY:FUT:20261231:0:FUT` to mock `Fyers(3)` configured with `DropTcpAfterAccept` (accepts order in mock book then RSTs socket / returns `504`). Assert C02 transitions strictly to `OrderState::Ambiguous`, queries `GET /order_book` matching exact 18-char `broker_tag` (`TFL...`) before any retry, mock broker total placed orders `== 1`, and final reconciled state is `OrderState::Filled` (`net_qty == 75`).

##### Context
- Drill spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) Drill 04.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t3`, `tf-p2-f1-t2`

##### Predecessors
- `tf-p2-f8-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f9-t04`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-chaos-runner --drill 4 --seed 1004 --max-runtime-secs 12`

##### Activity Log
- `2026-12-27`: Created atomic bead for C20 Drill 04.

##### Decisions
- Verified mock order count strictly equals `1` to prove zero blind HTTP retry after transport EOF/504.

---

#### `tf-p2-f9-t05` — Verify Drill 05 flash crash halt
- **Bead ID:** `tf-p2-f9-t05`
- **Parent:** `tf-p2-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos/src/drills/d05_flash_crash_circuit.rs`)

##### Objective
Verify Drill 05 (`seed 1005`, timeout `15 s`): expiry-day `-5%` NIFTY flash crash with empty L5 bid book triggers spread/depth block, circuit lock, and `0` phantom fills.

##### Description
Inject `-5.00%` price gap over `90` simulated seconds on `NSE:RELIANCE:EQ:PERP:0:EQ` and `NFO:NIFTY:FUT:20261231:0:FUT`, wipe all 5 L5 bid levels to `0` qty, and lock lower circuit band. Assert C16 empty-book/spread gate blocks all `Opening` entries (`InvalidOrEmptyL5Book`), C03 stress gate + C19 auto-trip halt new risk, and C02 L5 simulator produces `0` phantom fills at empty bids or below circuit band (BOCPD `<= 5`-tick assertion hooks cleanly once C06 lands in Phase 4).

##### Context
- Drill spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) Drill 05.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t3`, `tf-p2-f1-t6`, `tf-p2-f2-t5`, `tf-p2-f3-t3`

##### Predecessors
- `tf-p2-f8-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f9-t05`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-chaos-runner --drill 5 --seed 1005 --max-runtime-secs 15`

##### Activity Log
- `2026-12-27`: Created atomic bead for C20 Drill 05.

##### Decisions
- Marked optional C06 BOCPD sub-assertion clearly for full activation in Phase 4 while enforcing all Phase 2 circuit/empty-book/zero-phantom-fill gates strictly now.

---

#### `tf-p2-f9-t06` — Verify Drill 06 SIGSTOP WAL recovery
- **Bead ID:** `tf-p2-f9-t06`
- **Parent:** `tf-p2-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos/src/drills/d06_sigstop_kill9_wal.rs`)

##### Objective
Verify Drill 06 (`seed 1006`, timeout `30 s`): `trading-engine` `SIGSTOP` triggers `tf-watchdog` cancels in `< 5 s`, and `kill -9` reboot recovers checkpoint + WAL bit-exactly in `< 3 s` staying `KILLED_FAIL_CLOSED`.

##### Description
Run `trading-engine` + `tf-watchdog` (`watchdog_timeout_ms=2000`) with `5` open mock orders on `Dhan(1)`/`Zerodha(2)` and active C16 cool-off counter. Phase A sends `SIGSTOP` asserting `tf-watchdog` flips SHM/Valkey, cancels all `5` orders `< 5,000 ms`, publishes `tf.kill.latch`, and fires `KILL_SWITCH_WATCHDOG_DEADMAN_FIRED` `P0`. Phase B sends `kill -9`, restarts engine, and asserts `< 3,000 ms` replay, bit-exact `state_hash`, preserved C16 cool-off counter, and `KILLED_FAIL_CLOSED` boot until 2-step TOTP re-arm.

##### Context
- Drill spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) Drill 06.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t3`, `tf-p2-f4-t6`, `tf-p2-f5-t5`

##### Predecessors
- `tf-p2-f8-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f9-t06`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-chaos-runner --drill 6 --seed 1006 --max-runtime-secs 30`

##### Activity Log
- `2026-12-27`: Created atomic bead for C20 Drill 06.

##### Decisions
- Used real OS `SIGSTOP` and `SIGKILL` signals against child test processes inside isolated SHM namespace `/tf_kill_watchdog_chaos_<run_id>`.

---

#### `tf-p2-f9-t07` — Verify Drill 07 tampered cert rejection
- **Bead ID:** `tf-p2-f9-t07`
- **Parent:** `tf-p2-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos/src/drills/d07_tampered_revoked_cert.rs`)

##### Objective
Verify Drill 07 (`seed 1007`, timeout `10 s`): tampered or revoked 283-byte Ed25519 `PromotionCert` rows trigger `InvalidEd25519Signature`, `0` dispatched orders, and `< 500 ms` `P0` tamper alert.

##### Description
Mint a valid OpenBao `MICRO_LIVE` cert (`max_lots=2`) for `(Strat_A, Zerodha(2))`. Mutate `max_lots=200` and `stage='FULL_LIVE'` directly in PostgreSQL `promotion_certificates`, broadcast `tf.certs.updated`, and submit a `50`-lot order. Assert `verify_strict()` rejects (`InvalidEd25519Signature`), `0` mock orders reach `Zerodha(2)`, `P0` tamper alert fires `< 500 ms`, 1-bit `strategy_ir_hash` drift returns `ArtifactHashMismatch`, and revoked cert via `tf:governance:rev_epoch` blocks new entries.

##### Context
- Drill spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) Drill 07.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t3`, `tf-p2-f6-t5`

##### Predecessors
- `tf-p2-f8-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f9-t07`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-chaos-runner --drill 7 --seed 1007 --max-runtime-secs 10`

##### Activity Log
- `2026-12-27`: Created atomic bead for C20 Drill 07.

##### Decisions
- Tested both direct SQL row mutation and `rev_epoch` revocation in one deterministic 10-second run.

---

#### `tf-p2-f9-t08` — Verify Drill 08 three-broker blackout failover
- **Bead ID:** `tf-p2-f9-t08`
- **Parent:** `tf-p2-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos/src/drills/d08_three_broker_blackout.rs`)

##### Objective
Verify Drill 08 (`seed 1008`, timeout `30 s`): simultaneous 3-broker WS blackout (`20 s` across `Dhan=1`, `Zerodha=2`, `Fyers=3`) auto-trips C19 at `15 s`, sends `0` orders, and fills gap strictly tagged `BACKFILL_SYNTH`.

##### Description
Stream `LIVE_REAL` L5 ticks across all 3 mock brokers (`Dhan=1`, `Zerodha=2`, `Fyers=3`) with open short `NFO:NIFTY:OPT:20261231:242000000:PE`. Silence all 3 WS feeds simultaneously for `20 s` (`> feed_blackout_kill_secs=15 s`), then restore. Assert C01 flags all feeds `STALE`, C19 auto-trips at `15 s` + `P0` `ALL_FEEDS_DOWN_OPEN_POS`, `0` orders dispatched during blackout, and recovered gap ticks carry strictly `Provenance::BACKFILL_SYNTH` (never `LIVE_REAL`).

##### Context
- Drill spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) Drill 08.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t3`, `tf-p2-f7-t4`, `tf-p2-f5-t5`

##### Predecessors
- `tf-p2-f8-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f9-t08`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-chaos-runner --drill 8 --seed 1008 --max-runtime-secs 30`

##### Activity Log
- `2026-12-27`: Created atomic bead for C20 Drill 08.

##### Decisions
- Verified `provenance == 3` (`BACKFILL_SYNTH`) on every reconstructed gap tick after feed restore.

---

#### `tf-p2-f9-t09` — Verify Drill 09 expiry STT trap
- **Bead ID:** `tf-p2-f9-t09`
- **Parent:** `tf-p2-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos/src/drills/d09_expiry_itm_stt_trap.rs`)

##### Objective
Verify Drill 09 (`seed 1009`, timeout `10 s`): expiry `T-1` ITM stock-option physical delivery cutoff and `T-0 15:00 IST` long ITM index-option STT trap trigger C03 blocks, `P0` alert, and pre-`15:15 IST` auto-close.

##### Description
Seed open long ITM `NFO:INFY:OPT:20261231:15000000:CE` (`T-1 14:00 IST`) and long ITM `NFO:NIFTY:OPT:20261231:240000000:CE` (`T-0 15:00 IST`) under `SimulatedClock` advancing past `T-1 14:30 IST` and `T-0 15:00 IST`. Assert: (1) C03 blocks new `T-1` ITM stock-option openings and fires `RMS_ITM_PHYS_SETTL_TRAP` (`P0`) before physical delivery margin penalty, (2) C03/C07 closes long ITM `NIFTY CE` before `15:15 IST` avoiding the `0.125%` exercise-value STT trap, and (3) exact `stt_ctt_paise` matches golden statutory math. (C19 divergent boot quorum `RACE-08` is verified by `tf-p2-f5-t3`'s 9-cell quorum suite and Drill 06.)

##### Context
- Drill spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) Drill 09 & [SUB-C15-C20](../../spec/subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) §3.3 Drill 09 (`seed 1009`, timeout `10 s`).

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t3`, `tf-p2-f2-t5`, `tf-p2-f2-t6`

##### Predecessors
- `tf-p2-f8-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f9-t09`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-chaos-runner --drill 9 --seed 1009 --max-runtime-secs 10`

##### Activity Log
- `2026-12-27`: Created atomic bead for C20 Drill 09.
- `2026-12-27`: Aligned `tf-p2-f9-t09` 1:1 with `C20` & `SUB-C15-C20` Drill 09 (`Expiry T-1 Delivery & 15:00 IST ITM STT Trap`, `seed 1009`, `10 s`, `d09_expiry_itm_stt_trap.rs`).

##### Decisions
- Aligned Drill 09 exclusively to the canonical C03 `T-1` physical delivery / `15:00 IST` ITM STT trap spec; C19 9-cell boot quorum (`RACE-08`) remains enforced in `tf-p2-f5-t3` and Drill 06.

---

#### `tf-p2-f9-t10` — Verify Drill 10 Postgres 60s outage
- **Bead ID:** `tf-p2-f9-t10`
- **Parent:** `tf-p2-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos/src/drills/d10_postgres_60s_outage.rs`)

##### Objective
Verify Drill 10 (`seed 1010`, timeout `80 s`): pausing PostgreSQL 17 for `60 s` during live ticks causes `0` kernel drops, lossless WAL spill replay on unpause, direct-fire `P0`, and fail-closed `503` on policy edits.

##### Description
Stream `1,000 ticks/sec` with `20` fills across `Dhan(1)` and `Zerodha(2)`. Run `docker pause` on ephemeral Postgres container for `60 s`, attempt `PUT /api/v1/policies/activate`, then `docker unpause`. Assert kernel `p99 < 10 µs` with `0` dropped orders, `20/20` fills recovered losslessly in Postgres `< 10 s` after unpause (`0` duplicates), `INFRA_POSTGRES_DOWN` `P0` delivered during outage, and policy edit rejected `503` with zero `tf.policy.updated`.

##### Context
- Drill spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) Drill 10.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t3`, `tf-p2-f4-t6`, `tf-p2-f3-t5`

##### Predecessors
- `tf-p2-f8-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f9-t10`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-chaos-runner --drill 10 --seed 1010 --max-runtime-secs 80`

##### Activity Log
- `2026-12-27`: Created atomic bead for C20 Drill 10 (`60 s` Postgres outage).

##### Decisions
- Asserted `outbound_exec` ring latency stays completely unaffected by `outbound_persist` backpressure during the 60-second DB pause.

---

#### `tf-p2-f9-t11` — Verify Drill 11 partial broker auth
- **Bead ID:** `tf-p2-f9-t11`
- **Parent:** `tf-p2-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos/src/drills/d11_partial_broker_auth.rs`)

##### Objective
Verify Drill 11 (`seed 1011`, timeout `20 s`): `1`-of-`3` broker (`Fyers(3)` MCX) auth failure finishes Pre-Market DAG in `DEGRADED_SUCCEEDED` for `2/3` brokers (`Dhan=1`, `Zerodha=2`) and recovers mid-morning with zero engine restart.

##### Description
Configure mock `Fyers(3)` auth endpoint to return HTTP `401 Invalid TOTP` during C11 `08:30 IST` Pre-Market DAG while `Dhan(1)` and `Zerodha(2)` succeed. Assert DAG finishes `DEGRADED_SUCCEEDED`, `Fyers(3)` marked `OFFLINE` with `0` routed orders, `BROKER_AUTH_FAIL_PRE_0905` `P0` names `Fyers(3)`, and clearing the fault at `09:35 IST` promotes `Fyers(3)` `ONLINE` via Lane 1 re-auth with `0` restart of `trading-engine`.

##### Context
- Drill spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) Drill 11.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t3`, `tf-p2-f7-t4`, `tf-p1-f2-t7` (C11 `DEGRADED_CONTINUE` Pre-Market DAG).

##### Predecessors
- `tf-p2-f8-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f9-t11`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-chaos-runner --drill 11 --seed 1011 --max-runtime-secs 20`

##### Activity Log
- `2026-12-27`: Created atomic bead for C20 Drill 11 (`1`-of-`5` degraded broker start).
- `2026-12-28`: Updated to `1`-of-`3` degraded broker start (`Fyers(3)` MCX offline; `Dhan(1)` & `Zerodha(2)` online).

##### Decisions
- Verified zero leaked orders to `Fyers(3)` during offline window and zero PID change on `trading-engine` after `09:35 IST` recovery.

---

#### `tf-p2-f9-t12` — Verify Drill 12 virtual netting guard
- **Bead ID:** `tf-p2-f9-t12`
- **Parent:** `tf-p2-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20` (`crates/tf-chaos/src/drills/d12_fifo_tax_paper_guard.rs`)

##### Objective
Verify Drill 12 (`seed 1012`, timeout `15 s`): validate Phase 2 `oms_fills.is_virtual_netting` + `mode` tax-isolation contract (and full `m0019` `SQLSTATE 23514` FIFO check when `m0019` is present).

##### Description
Stream concurrent `LIVE` fills, `500` `PAPER` fills, and `25` C02 STP virtual-netting fills (`is_virtual_netting = true`). Assert: (1) `C03` charges strictly `₹0` (`charge_total_paise == 0`) on all `25` virtual-netting rows, (2) `oms_fills` strictly partitions `mode IN ('LIVE','PAPER')`, (3) Phase 2 tax-feed predicate (`mode = 'LIVE' AND is_virtual_netting = FALSE`) drops `100%` of `PAPER` and virtual-netting rows, and (4) conditionally detects `tax_trade_fills` (`m0019`) to execute direct `SQLSTATE 23514` negative INSERT proofs once Phase 4 `tf-p4-f9` lands `m0019` (reporting `"phase2_contract": "PASS", "m0019_full_fifo": "PENDING_PHASE4"` cleanly in Phase 2 scorecard).

##### Context
- Drill spec: [C20_chaos_verification_harness.md](../../spec/components/C20_chaos_verification_harness.md) Drill 12; Phase 4 full FIFO re-execution: `tf-p4-f9`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t3`, `tf-p2-f1-t4`, `tf-p2-f2-t6`

##### Predecessors
- `tf-p2-f8-t3`

##### Impediments
- Full `m0019` `tax_trade_fills` `SQLSTATE 23514` + `2:1` split FIFO golden export awaits Phase 4 (`tf-p4-f9`).

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f9-t12`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `tf-chaos-runner --drill 12 --seed 1012 --max-runtime-secs 15`

##### Activity Log
- `2026-12-27`: Created atomic bead for C20 Drill 12 (`is_virtual_netting` contract in Phase 2; full `m0019` FIFO in Phase 4 `tf-p4-f9`).

##### Decisions
- Kept `m0019` strictly inside Phase 4 per `DATABASE_AND_SCHEMA_DESIGN.md` while proving the exact upstream `oms_fills.is_virtual_netting` and `₹0` charge invariant in Phase 2.

---

#### `tf-p2-f9-t13` — Verify Drills D13 host lock/stale capital & D14 cap prune
- **Bead ID:** `tf-p2-f9-t13`
- **Parent:** `tf-p2-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20`, `C22`, `C13`, `C01`, `C09`, `C19` (`crates/tf-chaos/src/drills/{d13_host_lock_and_stale_capital,d14_disk_prune_pin_guard}.rs`)

##### Objective
Verify Chaos Drills **`D13`** (Accidental Second-Host `host_session_locks` Conflict `RACE-19` **+** `> 30 s` `BlockReason::StaleBrokerCapital` Fail-Closed, `seed 1013`) and **`D14`** (`256 GB` `<= 125 GB` Cap Prune + Screener Position-Pinned Demotion Guard — `RACE-20`, `seed 1014`), completing `14/14` C20 Nightmare Drills.

##### Description
- **Drill D13 (`seed 1013`, timeout `15 s` — `RACE-19` + `StaleBrokerCapital`):** Part A launches an accidental second host presenting stale `lock_epoch = 4` against active `host_session_locks` (`lock_epoch = 5`) in the loopback sandbox. Assert the stale host fails pre-flight locking in `C01`/`C09`/`C19`, enters `STANDBY_LOCKED`, dispatches `0` broker REST/WS calls, and emits C12 `P0` `HOST_SESSION_LOCK_CONFLICT`. Part B freezes mock funds endpoints for `35 s` (`> 30 s`) and submits an `Opening` intent; assert fail-closed `BlockReason::StaleBrokerCapital` with `0` dispatched orders while `RiskReducing` exits stay unblocked.
- **Drill D14 (`seed 1014`, timeout `20 s` — `RACE-20`):** Simulate `256 GB` host lakehouse crossing the `<= 125 GB` cap ceiling simultaneously with score collapse on an active `OPEN_POS` / `LIVE_CERT` / `SHADOW_SLOT` symbol. Assert emergency prune sheds ONLY verified non-`C21` cold Bronze/unpinned cache bytes back under `<= 125 GB`, C22 preserves every pinned symbol in `TIER_A_FULL_L5` (`0` pinned demotions), `C21` tax tables remain untouched (`0` deleted rows), and C12 emits `P1` `SCREENER_PINNED_SATURATION`.

##### Context
Note on ID: assigned collision-free zero-padded `tf-p2-f9-t13` following existing `tf-p2-f9-t01..t12` numbering. Closes `RACE-19` and `RACE-20` under full C20 chaos examination.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f8-t3`, `tf-p1-f10-t4`, `tf-p1-f11-t3`, `tf-p1-f11-t4`

##### Predecessors
- `tf-p2-f8-t3`, `tf-p1-f10-t4`, `tf-p1-f11-t4`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact `RACE-19` / `RACE-20` / `m0021` contracts.
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass).
- [ ] `D13` proves `0` stale-lease broker calls and `D14` proves `0` pinned-symbol demotions + `0` deleted `C21` tax rows.
- [ ] Clean commit ready for Beads closure — no unapproved pushes.
- [ ] **Single Machine Verifier:** `tf-chaos-runner --drill 13 --seed 1013 --max-runtime-secs 15 && tf-chaos-runner --drill 14 --seed 1014 --max-runtime-secs 20`

##### Activity Log
- `2026-12-28`: Created atomic bead covering Chaos Drills `D13` (`RACE-19`) and `D14` (`RACE-20`) bringing exam suite to `14/14`.

##### Decisions
- Assigned `tf-p2-f9-t13` (zero-padded after `t01..t12`) to avoid confusion with `tf-p2-f9-t07` (tampered cert rejection).

---

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P2_f7_f10_f11_brokers345_ui2_gates](P2_f7_f10_f11_brokers345_ui2_gates.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
