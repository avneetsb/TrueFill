# TrueFill Implementation Plan — Phase 2 (`tf-p2-f1`): C02 OMS 11-State FSM & L5 Simulator (`m0011`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p2-f1` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P2_F1["tf-p2-f1\n(Atomic Leaf Beads)"]
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P2_F1 f0
```

---
### Feature `tf-p2-f1` — Build C02 OMS and L5 simulator

#### `tf-p2-f1` — Build C02 OMS simulation subsystem
- **Bead ID:** `tf-p2-f1`
- **Parent:** `tf-p2`
- **Type:** `feature`
- **Estimated Effort:** `7 atomic tasks (~35 min total)`
- **Research Completed:** `yes`
- **Owning Component(s):** `C02` (`crates/tf-oms`, `crates/app-migrations`, `services/api-gateway`)

##### Objective
Implement TrueFill's single deterministic 11-state OMS, bijective 18-char `broker_tag` codec, smart execution primitives, `RFC-C02-02` virtual internal netting, HMAC webhook ingress, and `>= 1.5M ticks/s` self-calibrating L5 matching simulator.

##### Description
Delivers `m0011_tf_oms_and_l5_sim.rs` (6 tables with monthly `T-1..T+3` S5 partitions on `oms_orders`/`oms_fills` and `is_virtual_netting`), pure `crates/tf-oms` with zero `tokio`/`sqlx`/`reqwest` dependencies, enforcement of `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` (`BlockReason::BrokerSingleSymbolLock`), `LiveBrokerAccountState` (`<= 5 s` pre-order freshness, `> 30 s` fail-closed `BlockReason::StaleBrokerCapital`), CNC holdings verification preventing short delivery on Zerodha EQ, `app-webhooks` HMAC-SHA256 ingress (`±30 s` replay window, `600 s` Valkey dedup), **Approvals & Alerts** queue APIs, and `proptest` FSM/STP invariants.

##### Context
- Spec: [C02_oms_l5_simulator.md](../../spec/components/C02_oms_l5_simulator.md), [C02 Sub-Spec](../../spec/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md).
- Config keys: `oms.split.min_pace_ms=120`, `oms.hedge.confirm_timeout_ms=3000`, `oms.stp.mode=NET_INTERNALLY`, `oms.webhook.replay_window_secs=30`, `oms.webhook.dedup_ttl_secs=600`.

##### Priority
`P0`

##### Dependencies
- `tf-p1-f1-t6` (C10 `Arc<RulesSnapshot>` contract specs), `tf-p1-f2-t7` (C11/C12 alert & job spine), `tf-p1-f5-t6` (C01 `BrokerExecutionAdapter` + `TickL5`).

##### Predecessors
- `tf-p1-f1-t6`, `tf-p1-f2-t7`, `tf-p1-f5-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f1`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms --all-targets && make check-migrations`

##### Activity Log
- `2026-12-27`: Decomposed `tf-p2-f1` into 7 atomic task beads `tf-p2-f1-t1..t7`.

##### Decisions
- Enforced single shared `tf-oms` crate across Backtest, Optimization, Paper, and Live modes with `is_virtual_netting` defaulting to `FALSE` on external broker fills.

---

#### `tf-p2-f1-t1` — Add C02 m0011 partitioned OMS migration
- **Bead ID:** `tf-p2-f1-t1`
- **Parent:** `tf-p2-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C02` (`crates/app-migrations/src/m0011_tf_oms_and_l5_sim.rs`)

##### Objective
Create reversible SeaORM 2.0 migration `m0011_tf_oms_and_l5_sim.rs` defining all 6 C02 tables with monthly `T-1..T+3` S5 range partitions on `oms_orders` and `oms_fills`.

##### Description
Register `m0011` at `FACTORY_ANCHOR:migration_mods` and `migration_list` creating `oms_baskets`, `oms_orders` (11-state `CHECK`, `client_order_id CHAR(22) UNIQUE`, `broker_tag CHAR(18) UNIQUE`, `order_intent CHECK`, `cert_hash` 32B `CHECK`), `oms_fills` (`is_virtual_netting BOOLEAN NOT NULL DEFAULT FALSE`, `UNIQUE (mode, broker_account_id, broker_fill_id)`), `oms_virtual_positions`, `oms_paper_capital_ledger`, and `oms_sim_calibration`. Provision initial monthly range partitions covering current + next 2 monthly partitions minimum (`T-1..T+3`, previous month through +3 months) using nanosecond epoch bounds, attach the `DEFAULT` overflow drain rule (`CREATE TEMP TABLE _t (LIKE parent) ON COMMIT DROP;` + `WITH moved AS (DELETE FROM <parent>_default ... RETURNING *) INSERT INTO _t SELECT * FROM moved;`, never `CREATE TEMP TABLE _t AS DELETE`), create `idx_oms_orders_active` and `idx_oms_orders_broker_uid`, and drop all 6 tables cleanly in reverse FK order in `down()`.

##### Context
- Migration registry: [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) §2.2 row `m0011`.
- Table DDL: [C02_oms_l5_simulator.md](../../spec/components/C02_oms_l5_simulator.md) §6.3.

##### Priority
`P0`

##### Dependencies
- `tf-p1-f1-t6`, `tf-p1-f3-t6` (foundation migrations `m0007..m0010` registered cleanly).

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
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f1-t1`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p app-migrations -- m0011_up_down_up_partitions`

##### Activity Log
- `2026-12-27`: Created atomic bead from C02 §6.3 and DB pillar `m0011`.

##### Decisions
- Used declarative monthly `PARTITION BY RANGE (created_ts_ns)` / `(ts_ns)` for `T-1..T+3` S5 partitions with zero destructive DDL in `up()`.

---

#### `tf-p2-f1-t2` — Implement 11-state FSM codec module
- **Bead ID:** `tf-p2-f1-t2`
- **Parent:** `tf-p2-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C02` (`crates/tf-oms/src/fsm.rs`, `crates/tf-oms/src/id.rs`)

##### Objective
Implement the forward-only 11-state `OrderState` FSM (including `Ambiguous` and orthogonal `InflightOp`) and zero-allocation bijective 22-char `client_order_id` ↔ 18-char `broker_tag` codec.

##### Description
Write `OrderState` (`Created..Expired`, rank `0..7`), `InflightOp::{PendingModify, PendingCancel}`, `OrderRecord`, and all 28 valid transitions in `fsm.rs` enforcing monotonic rank progress, stale-echo idempotent drop (`tf_oms_stale_event_dropped_total`), `FxHashSet<BrokerFillId>` fill dedup, and `OmsError::IllegalTransition` on backward edges. Write `encode_broker_tag(&[u8; 22]) -> Result<[u8; 18], CodecError>` and `decode_broker_tag(&[u8; 18]) -> Result<[u8; 22], CodecError>` in `id.rs` for `TF-{L|P|B|O}-{epoch_day_5}-{shard_2}-{seq_8}` ↔ `TF{mode_1}{epoch_day_5}{shard_2}{seq_8}`.

##### Context
- Formal proofs: [C02 Sub-Spec](../../spec/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) §1–§2.
- Zero `tokio`/`sqlx`/`HashMap`/`SystemTime` (`ARCH-01`).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t8` (`tf-core` canonical types `Price`, `Paise`, `OrderIntent`, `BrokerId`).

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
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f1-t2`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms --lib fsm id`

##### Activity Log
- `2026-12-27`: Created atomic bead covering 11-state FSM and bijective 18-char `broker_tag`.

##### Decisions
- Enforced `seq_8 == 99_999_999` overflow sentinel returning `OmsError::SequenceExhausted` to latch C19 `HALT_NEW_ENTRIES` prior to wrap.

---

#### `tf-p2-f1-t3` — Implement smart basket execution primitives
- **Bead ID:** `tf-p2-f1-t3`
- **Parent:** `tf-p2-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C02` (`crates/tf-oms/src/primitives/{smart,split,options,basket,synthetic}.rs`)

##### Objective
Implement `PlaceSmartOrder`, freeze-qty `SplitOrder`, ATM/ITM/OTM `OptionsOrder`, `HedgeFirstBasket` integer-floor proportional scaler, and server-side OCO/Bracket/Trailing-SL synthetics.

##### Description
Implement `smart.rs` (`delta_qty = target - (filled + working)`, cancel-conflicting-first, `InvalidLotMultiple` check, prior `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` hook **superseded in `tf-p2-f13-t6` by Top-20 decreasing-conviction allocator `RACE-26`**, read-only CNC holdings check preventing short delivery on legacy EQ sells while automated dispatch enforces `IntradayMisOrder` per `tf-p2-f13-t3`), `split.rs` (`max_slice = (min(freeze, override) / lot) * lot`, deterministic pace timers), `options.rs` (exact half-up integer ATM rounding in `Price(i64)` `1e-4` units, `oms.options.allow_otm_snap`), `basket.rs` (Tier-1 long hedges first, `scaled_lots_s = (L_s * r_num) / r_den` integer floor strictly never rounding up, reverse short-first `CloseAll`), and `synthetic.rs` (gap-safe SL-before-target OCO trigger).

##### Context
- Spec: [C02_oms_l5_simulator.md](../../spec/components/C02_oms_l5_simulator.md) `FR-C02-03` & `FR-C02-04`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f1-t2`, `tf-p1-f1-t6` (C10 `lot_size`, `freeze_qty`, `strike_step`).

##### Predecessors
- `tf-p2-f1-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f1-t3`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms --lib primitives`

##### Activity Log
- `2026-12-27`: Created atomic bead for all 5 C02 smart execution primitives.

##### Decisions
- Used exact integer floor division `(L_s * r_num) / r_den` so Tier-2 short lots can never exceed confirmed Tier-1 protective hedge ratio.

---

#### `tf-p2-f1-t4` — Implement RFC-C02-02 STP virtual netting
- **Bead ID:** `tf-p2-f1-t4`
- **Parent:** `tf-p2-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C02` (`crates/tf-oms/src/stp.rs`)

##### Objective
Implement the `RFC-C02-02` `StpNettingPending` Cancel-Before-Net protocol and double-entry virtual position netting conserving exact quantities and cash across strategies.

##### Description
Detect crossing same-`(broker_account_id, instrument_key)` orders using `Price(i64::MAX)` for `BUY MARKET` and `Price(0)` for `SELL MARKET`. In `NET_INTERNALLY` mode (matching `product`), park crossing qty in `StpNettingPending`, dispatch `CancelOrder`/`ModifyOrder` on resting order `R` FIRST, and wait for broker `CancelAck`/`ModifyAck` reporting exact freed qty `q_freed`. Commit double-entry virtual fill (`is_virtual_netting = true`, `P_xfer = clamp(R.limit_price, bid0, ask0)`, `transfer_paise = (q_freed * P_xfer + 50) / 100`) and assert `sum_s vpos[s].net_qty == broker_pos.net_qty` and `sum_s virtual_cash_delta[s] == 0 paise`. Fall back to `CANCEL_RESTING` if product types differ.

##### Context
- Race mitigation `RACE-03`: [C02 Sub-Spec](../../spec/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) §5, [CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md](../../spec/pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md).

##### Priority
`P0`

##### Dependencies
- `tf-p2-f1-t2`

##### Predecessors
- `tf-p2-f1-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f1-t4`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms --lib stp`

##### Activity Log
- `2026-12-27`: Created atomic bead for `RFC-C02-02` STP virtual internal netting.

##### Decisions
- Never book virtual netting before broker `CancelAck` confirms `q_freed`, eliminating exchange double-fill race completely.

---

#### `tf-p2-f1-t5` — Wire Action Center webhook ingress
- **Bead ID:** `tf-p2-f1-t5`
- **Parent:** `tf-p2-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C02` (`crates/tf-oms/src/webhook_schema.rs`, `services/api-gateway/src/routes/oms.rs`)

##### Objective
Wire the Semi-Auto Action Center approval APIs and constant-time HMAC-SHA256 inbound webhook ingress (`app-webhooks`) enforcing `±30 s` replay window and `600 s` Valkey dedup.

##### Description
Expose `POST /api/v1/webhooks/oms/{source_id}` verifying `X-TrueFill-Signature` (`hmac 0.13` + `sha2 0.11` + `subtle 2.6` constant-time compare over `"{ts}.{raw_body}"` using OpenBao `secret/truefill/oms/webhooks/{source_id}`), rejecting `|now_utc - X-TrueFill-Timestamp| > 30 s` with HTTP `401`, and deduplicating `X-TrueFill-Delivery-Id` on `truefill-redis-safety` (`noeviction`) key `tf:oms:webhook:seen:{source_id}:{delivery_id}` (`NX EX 600`, HTTP `409` on replay). Expose `GET /api/v1/oms/{mode}/approvals` and `POST /api/v1/oms/{mode}/approvals/{order_id}/decide` (re-verifies C03/C16/C18/C19 freshness on Approve; rejects Paper OpenBao access to `secret/truefill/broker/*`).

##### Context
- Spec: [C02_oms_l5_simulator.md](../../spec/components/C02_oms_l5_simulator.md) `FR-C02-06`, `FR-C02-10`, `PRE-C02-04`.
- Guard: `ARCH-06` (`observe_router` + `--dump-openapi`) and `ARCH-10` (`SecretString`).

##### Priority
`P1`

##### Dependencies
- `tf-p2-f1-t1`, `tf-p2-f1-t2`, `tf-p1-f2-t7` (`app-webhooks` / `app-audit` / `truefill-redis-safety`).

##### Predecessors
- `tf-p2-f1-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f1-t5`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p api-gateway --test oms_webhooks_and_approvals`

##### Activity Log
- `2026-12-27`: Created atomic bead for Action Center and `app-webhooks` ingress.

##### Decisions
- Placed `tf:oms:webhook:seen:*` on `truefill-redis-safety` (`noeviction`) so dedup keys can never evict under cache pressure.

---

#### `tf-p2-f1-t6` — Build self-calibrating L5 simulator
- **Bead ID:** `tf-p2-f1-t6`
- **Parent:** `tf-p2-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C02` (`crates/tf-oms/src/simulator/{mod,book_walk,queue,rtt_queue,calibrate}.rs`)

##### Objective
Implement the zero-alloc `L5MatchingSimulator` meeting `>= 1.5M ticks/sec` single-core throughput with RTT delay min-heap, convex overflow slippage, passive queue depletion, and bounded Huber calibration.

##### Description
Implement `book_walk.rs` (walks `levels[0..5]` respecting `alpha_liq`, circuit lock zero-qty guard, convex overflow `base_bps + k * (overflow_qty / avg_l5_qty)^gamma` capped at `max_overflow_slippage_bps`, `FillFlags::OVERFLOW_L5_EST`), `queue.rs` (`q_ahead` depletion via `trade_through_alpha` and `p_cancel_ahead`), `rtt_queue.rs` (seeded `rand_chacha 0.10.1` `ChaCha8Rng` empirical CDF / fixed `>= 1 ms` min-heap), and `calibrate.rs` (Huber-loss optimizer capped at `<= 25%` step change per weekly refit, `oms.cal.min_fills=50`, outputs `PENDING_REVIEW`). Add Criterion benchmark `l5_sim_throughput_5m` verifying `>= 1,500,000 ticks/s` and `0` allocations per `TickL5`.

##### Context
- Spec: [C02_oms_l5_simulator.md](../../spec/components/C02_oms_l5_simulator.md) `FR-C02-07`, `FR-C02-08`, `NFR-C02-02`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f1-t2`, `tf-p0-f2-t8` (`TickL5` 256B `align(128)`).

##### Predecessors
- `tf-p2-f1-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f1-t6`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms --lib simulator && cargo bench -p tf-oms -- l5_sim_throughput_5m --test`

##### Activity Log
- `2026-12-27`: Created atomic bead for C02 L5 simulator and weekly Huber calibrator.

##### Decisions
- Forbade `0 ms` RTT in `rtt_queue.rs` (`fixed_rtt_ms >= 1`) to eliminate zero-latency backtest fantasy fills.

---

#### `tf-p2-f1-t7` — Add C02 proptest FSM suite
- **Bead ID:** `tf-p2-f1-t7`
- **Parent:** `tf-p2-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C02` (`crates/tf-oms/tests/fsm_stp_proptest.rs`)

##### Objective
Prove acyclicity, zero duplicate fills under shuffled WS/REST permutations, bijective `broker_tag` round-trips, and STP conservation laws via `proptest` suites.

##### Description
Write randomized property tests generating `10,000` event sequences covering: (1) all 11 `OrderState` variants verifying `rho(s') >= rho(s)` and absorbing terminal states, (2) arbitrary duplicated/shuffled `Fill`/`PartialFill`/`Ack` streams asserting exact `filled_qty` and `avg_fill_price`, (3) `decode_broker_tag(encode_broker_tag(cid)) == cid`, and (4) 4-outcome `RFC-C02-02` `StpNettingPending` simulations asserting `sum_s vpos[s].net_qty == broker_pos.net_qty` and `sum_s virtual_cash_delta[s] == 0 paise`. Include integer-floor `HedgeFirstBasket` partial-fill tests verifying zero naked short excess.

##### Context
- Formal theorems: [C02 Sub-Spec](../../spec/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) §1.3, §2.2, §5.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f1-t3`, `tf-p2-f1-t4`, `tf-p2-f1-t6`

##### Predecessors
- `tf-p2-f1-t3`, `tf-p2-f1-t4`, `tf-p2-f1-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f1-t7`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-oms --test fsm_stp_proptest`

##### Activity Log
- `2026-12-27`: Created atomic verification bead covering C02 FSM and STP proofs.

##### Decisions
- Pinned deterministic `PROPTEST_CASES=10000` in test harness config for repeatable CI verification.

---

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P2_f2_f3_c03_rms_and_c16_policy](P2_f2_f3_c03_rms_and_c16_policy.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
