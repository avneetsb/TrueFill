# C20 — Chaos Engineering & Verification Harness

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C20` |
| **Build Phase** | Phase 2 (Mandatory release gate before ANY live rupee is traded!), expanded through Phase 4 (**`20` Drills `D01..D20`**) |
| **Primary Crates** | `crates/tf-chaos`, `bins/tf-chaos-runner` |
| **Helper Modules** | `tf_chaos::{loopback_guard, mock_broker, fault_script, sandbox, drills (D01..D20), parity, scorecard, wal_sanitizer}` (canonical registry aliases: `tf_chaos::{mock_broker, loopback_guard, drills, bundle}`) |
| **Service Binary** | `tf-chaos-runner` (test/CI only; strictly banned from all 9 production binaries by `arch-tests` `ARCH-03`) & invoked via `tf-cli chaos run` |
| **Docker / `launchd` Topology** | Isolated ephemeral `compose.test.yaml` project `tf-chaos-<run_id>` (non-colliding loopback ports `15432`/`16379`/`14222`/`18200` + 3 mock brokers `19101..19103`); zero production `truefill-*` containers or `com.truefill.*` `launchd` daemons touched |
| **SeaORM Migration ID(s)** | [`m0020_tf_c20_chaos_ui_and_sql_roles.rs`](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`chaos_scorecards` CI audit table + 4-role SQL isolation `tf_live_role`/`tf_paper_role`/`tf_autofactory_role`/`tf_tax_role`) + `m0024_tf_premarket_risk_mis_short_top20_and_ratelimits.rs` (`premarket_broker_risk_plans`, `short_margin_audit_logs`, `broker_conviction_rankings`, `rate_limit_simulation_profiles`, `rate_limit_audit_snapshots`; `18` migrations `m0007..m0024`, `120` unique tables) |
| **Lint Policy** | `#![forbid(unsafe_code)]` via `[lints] workspace = true` (`unwrap_used`, `expect_used`, `panic`, `await_holding_lock`, `exit`, `dbg_macro` = `"deny"` in library paths; `LoopbackOnlyEndpoint` enforces deterministic fail-closed exit code `4` in `tf-chaos-runner`; `arch-tests` `ARCH-02`, `ARCH-03`, `ARCH-12`, `ARCH-14`) |
| **Profitability Pillar** | Primary **(C) Capital Survival & Tail Protection** \| Secondary **(B) Execution, Cost & Tax Leakage Reduction** ([Pillar 1: Solo Profitability Mission](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Deep Recursive Sub-Spec** | [SUB-C15-C20 — Apple Silicon Metal/AMX Compute & Chaos Drills](subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md); [C01/C13 WS Lanes & Storage v2](subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md); [C02/C05/C17 Exec Hardening & RL](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md); [C03/C16 Pre-Market Risk, MIS Short Margins & Top-20 Allocator](subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md); verifies across **`20` Drills `D01..D20`** (`26` races `RACE-01..RACE-26`, `14` `ARCH-*` rules) |
| **Implementation Plan** | [P2 — C20 Chaos Harness & Drills (`tf-p2-f8..f9`)](../implementation_plan/phase2/P2_f8_f9_c20_chaos_12_drills.md) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Primary Services** | Runs exclusively inside isolated CI / local ephemeral `compose.test.yaml` sandboxes against loopback (`127.0.0.1` / `::1`) mock brokers — **physically incapable of dialing live brokers** |
| **Scaffold Reuse** | `compose.test.yaml`, `arch-tests` (`syn` AST static checks), `criterion` benchmarks, `PostgreSQL 17`, `Valkey 8`, `NATS JetStream`, `OpenBao` |
| **Upstream Deps** | [C01 Brokers](C01_broker_gateway_market_data.md), [C02 OMS](C02_oms_l5_simulator.md), [C03 RMS](C03_indian_rms_span_charges.md), [C06 Regime](C06_market_regime_engine.md), [C08 Ledger](C08_decision_ledger_post_exit_rl.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C10 Market Rules](C10_bitemporal_market_rules_ledger.md), [C11 Jobs](C11_resumable_job_workflow_engine.md), [C12 Alerts](C12_notification_alerting_engine.md), [C15 Compute](C15_apple_silicon_compute_engine.md), [C18 Gates](C18_lifecycle_broker_approval_gates.md), [C19 Kill Switch](C19_failsafe_kill_switch.md), [C21 Tax](C21_indian_itr_tax_accounting.md) |
| **Downstream Users** | Phase 2–4 Release Gates, [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md), [C18 Renewal Dossiers](C18_lifecycle_broker_approval_gates.md), [C23 Data Analytics](C23_data_analytics_and_readiness.md) (readiness gate verification; total is **`20` drills `D01..D20`**) |

---

## 1. PRD

### 1.1 Plain-English Problem Statement
Every painful Indian trading outage happens in production sooner or later: a broker drops its WebSocket right after your protective option hedge fills, REST APIs return HTTP `500` during an emergency square-off, duplicate and out-of-order fill webhooks arrive, NIFTY gaps `-5%` into an empty bid book, Docker or power kills `trading-engine` mid-order, one broker fails pre-market TOTP login at `08:30 IST`, or a bug tries to leak paper trades into your live tax ledger. Unit tests pass cleanly on happy paths while catastrophic failures hide at service boundaries.

**C20 deliberately breaks TrueFill inside a hermetically isolated loopback sandbox before live capital is ever risked.** It executes **`20` deterministic Indian-market nightmare drills** (`D01..D20`), runs automated safety-crate mutation testing (`cargo-mutants` — **v1 mandatory**), includes the **v1 Incident-to-Drill WAL Sanitizer**, verifies bit-exact `Backtest == Paper == WAL Replay` determinism, proves `MetalBackend == CpuSimdBackend` numerical parity, verifies causal zero-lookahead features, captures complete forensic failure bundles whenever an assertion fails, and emits a machine-readable **Chaos Scorecard** with strict CI exit codes blocking unsafe releases.

### 1.2 Personas & User Stories
- **Capital Owner:** *"Before I approve `MICRO_LIVE` or upgrade `kernel_version`, I want hard proof — not hope — that `FLATTEN_ALL` survives HTTP `500`s, `tf-watchdog` cancels open orders in `< 5 seconds` after `SIGSTOP`, tampered DB certificates get blocked at P0, concurrent second-host locks + stale `> 30 s` broker capital fail closed (`D13`), 256 GB (`<= 125 GB` cap) emergency prune never drops pinned live/shadow underlyings (`D14`), and zero paper fills can ever touch my C21 tax ledger."*
- **Platform Developer:** *"I want one deterministic command (`make chaos` / `tf-chaos-runner --all --seed 20261227`) that runs all `20` nightmare drills (`D01..D20`) in under 3 minutes, guarantees it can never accidentally call a real broker URL, and saves the exact WAL + mock-broker transcript whenever a drill fails so I can replay the bug locally in seconds."*

### 1.3 Success KPIs & Measurable Outcomes
| KPI | Measurement Method | Target |
|---|---|---|
| Release gate pass rate across Drills `D01..D20` | `tf-chaos-runner` CI exit code | `100%` (`20/20` drills PASS; exit code `0`) |
| Full 20-drill + parity suite wall-clock runtime | CI timer (`compose.test.yaml`) | `< 180 seconds` (`3 minutes`) |
| Accidental live broker network dial attempts | Compile isolation + runtime `LoopbackOnlyEndpoint` guard | `0` (immediate panic, exit code `4`) |
| Replay determinism (`Backtest == Paper == WAL`) | 3-mode final BLAKE3 `state_hash` + `Paise` PnL match | `100%` bit-exact (`0 Paise` diff) |
| CPU-SIMD vs Apple Metal numerical parity | [C15](C15_apple_silicon_compute_engine.md) Black-76 & feature parity harness | Max abs error `<= 1e-5` (`0` NaN/Inf) |
| Drill flakiness across `20` consecutive CI runs | Seeded virtual clock + bounded OS-signal timeouts | `0` false-negative flakes |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
C20 converts every capital-survival and accounting promise in [Pillar 1](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) into repeatable machine evidence before `₹1` of real capital is exposed, sustaining `P(Drawdown >= 25%) < 0.1%` within the solo operator's `<= 60 min/week` governance budget:
1. **Empirical Proof Against Six-Figure Indian Tail Disasters:** Drills `D01..D20` directly exercise every failure class in Pillar 1's cost-avoidance ledger — unhedged short option orphans (`-₹2.5L` to `-₹6L`, Drills 01/02/05/06), blind HTTP timeout double-orders (`-₹75k` to `-₹3L`, Drill 04), `0.125%` ITM exercise STT & `T-1` physical delivery traps (`-₹25k` to `-₹1.5L`, Drill 09), tampered governance certs (Drill 07), partial morning broker auth breaks (Drill 11), paper/STP contamination of Indian ITR tax books (Drill 12), concurrent second-host lock + `> 30 s` `StaleBrokerCapital` fail-closed guards (`D13`, `RACE-19`), `256 GB` (`<= 125 GB` cap) disk emergency prune vs C22 position/cert/shadow pinning (`D14`, `RACE-20`), `Disaster SL-L` double-exit/resize (`D15`, `RACE-21`/`RACE-22`), `OTR 35:1` / slippage breaker / WAL sanitizer (`D16`), 4-lane WS failover & ISP blackout (`D17`, `RACE-23`), closed-loop RL safety gate + `~14 GB/yr` Storage v2 (`D18`, `RACE-24`), CAS window / PCA exclusion / auto-square-off preemption (`D19`, `ARCH-14`), and expiry `+2%` short ELM / zero calendar-spread relief / `08:45 IST` fetch fail / Fyers 3-strike guard / Top-20 reservation (`D20`, `RACE-25`/`RACE-26`).
2. **Zero-Drift Compounding Guarantee:** Proving bit-exact `Backtest == Paper == WAL Replay` (`0 Paise` diff over `500,000` events), Apple Metal vs CPU-SIMD numerical parity (`<= 1e-5`), and `0` lookahead leakage across `20` prefix cuts ensures research hours convert directly into live net-of-cost compounding rather than phantom backtest artifacts.
3. **One-Command Solo Release Discipline (`< 3 min` Gate):** Instead of hours of manual pre-deploy checklist testing, one command (`make chaos` / `tf-cli chaos run --drill all --seed 20261227`) validates the entire 22-component stack in under `180 s` and dumps exact reproducible WAL + mock JSONL transcripts whenever any regression surfaces.

---

## 2. Requirements & Scope

### 2.1 Detailed Functional Requirements (`FR-C20-*`)
- **`FR-C20-01` — Loopback-Only Hard Safety Guard (Compile + Runtime):** Every network endpoint dialed by `tf-chaos` MUST pass through `LoopbackOnlyEndpoint::parse_and_resolve()`, which resolves hostnames via OS DNS (`ToSocketAddrs`) and panics immediately (exit code `4`) if ANY resolved IP fails `IpAddr::is_loopback()` (`127.0.0.0/8` or `::1`). Furthermore, `arch-tests` enforces that `tf-chaos` is never a dependency of `services/trading-engine` or `services/market-ingestor`.
- **`FR-C20-02` — Scriptable Fault-Injecting Mock Broker Server (REST + Binary WS):** Spins up 3 isolated loopback mock broker instances matching the 3 segment-locked live `BrokerId` values (`Dhan = 1` [NFO/BFO], `Zerodha = 2` [NSE/BSE Cash EQ], `Fyers = 3` [MCX COM]) on ephemeral localhost ports (`127.0.0.1:19101..19103`). Supports deterministic seeded scripts injecting: HTTP `401`/`429`/`500`/`503` bursts, configurable latency spikes (`ms`), `DropTcpAfterAccept` (accepts order in mock book then RSTs TCP before HTTP 200), `RejectMarketOrderCode` (simulates illiquid Indian option market-order ban), duplicate & shuffled WS/REST fill packets, silent zombie WS stalls (TCP stays open, `0` frames emitted), flash-crash gap ticks with wiped L5 bid depth, and simulated exchange lower/upper circuit locks.
- **`FR-C20-03` — Complete 20-Drill Indian-Market Nightmare Suite (`D01..D20`):** Every drill executes inside an isolated ephemeral sandbox with a deterministic `u64` seed and asserts BOTH safety invariants and clean recovery:

#### Complete Specification of All 20 Chaos & Verification Drills (`D01..D20`)

| Drill | Setup Fixture (Exact) | Fault Injection Trigger | Exact Measurable Pass/Fail Assertions | Timeout | Failure Artifact Bundle |
|---|---|---|---|---|---|
| **Drill 01 — WS Drop Mid-Hedge-First Basket** | `NFO:NIFTY:OPT:20261231:245000000:CE` (Long Hedge `150` qty) + `242000000:CE` (Short `150` qty); primary `Dhan(1)`, pre-certified standby `Zerodha(2)` (Valkey `tf:c18:cert:{strategy_id}:{broker_account_id}` verified for both); seed `1001`. | Drop `Dhan(1)` WS + block REST `100 ms` *immediately after* Long Hedge fills (`150/150`) and *before* Short leg dispatches. | `1.` Zero unhedged naked short exposure at every tick (`short_qty <= long_hedge_qty`); `2.` Short leg either routes cleanly to certified `Zerodha(2)` OR basket aborts/scales safely; `3.` C03 margin (`tf.risk.events`) never spikes naked; `4.` C12 P1 failover alert (`tf.alerts.emit.p1`, `C01_SINGLE_BROKER_FAILOVER`) emitted. | `15 s` | `wal.parquet`, `mock_dhan.jsonl`, `mock_zerodha.jsonl`, `c12_alerts.json`, `positions_timeline.csv` |
| **Drill 02 — HTTP 500 During `FLATTEN_ALL` + Illiquid Market Reject** | Open Iron Condor on `Zerodha(2)`: Short `24200 CE` (`-3,600` qty > `1,800` C10 `freeze_qty`), Long `24500 CE` (`+3,600`), plus `24000 PE` already closed manually (`0` qty); seed `1002`. | Trip `truefill kill --scope global --mode flatten` and verify OOB `127.0.0.1:9199/oob-kill/trip`. Mock `Zerodha(2)` returns HTTP `500` on first `3` exit calls, and `ERR_ILLIQUID_MARKET_BLOCKED` on all `MARKET` orders. | `1.` Valkey `tf:c19:kill:global:all` flips to `FLATTEN_ALL (3)` + Core NATS `tf.kill.latch` broadcasts; working orders cancelled first; `2.` Manual `0`-qty leg skipped (`0` reverse position); `3.` Short `24200 CE` sliced `1,800 + 1,800` and filled via C10 tick-aligned (`0.05`) step-limit fallback (`-1%/-2%/-5%/circuit`) **strictly before** Long `24500 CE` exit submitted; `4.` Final live `net_qty == 0` across all legs; `5.` C12 P0 alert (`tf.alerts.emit.p0`, `C19_KILL_SWITCH_TRIPPED`) fired; `6.` Engine stays `KILLED_FAIL_CLOSED`. | `25 s` | `wal.parquet`, `mock_zerodha.jsonl`, `kill_events.json`, `c12_alerts.json`, `exit_order_sequence.json` |
| **Drill 03 — Duplicate & Shuffled Fill Flood** | Working BUY `150` qty `NFO:NIFTY:FUT:20261231:0:FUT` on `Dhan(1)` (`Price(24_350_0000)`) with bijective `22`-char `client_order_id` and `18`-char `broker_tag`; seed `1003`. | Mock delivers 3 partial fills (`50`, `50`, `50`) duplicated `5x` over WS AND `2x` over REST recon, shuffled out of order (fill #3 arrives before fill #1). | `1.` Final booked `net_qty == 150` (exact single booking, `0` duplicate fills); `2.` C03 margin & C08 `AttributionWaterfall` realized/avg price match exact `Paise` (`0`-paise check); `3.` C02 11-state FSM ends strictly `OrderState::Filled` (`'FILLED'`) with `0` invalid transition errors on `tf.oms.events.live`. | `10 s` | `wal.parquet`, `mock_dhan.jsonl`, `c02_fsm_trace.json`, `c08_fills.json` |
| **Drill 04 — Ambiguous Order Timeout (`DropTcpAfterAccept`)** | Strategy places BUY `75` qty `NFO:NIFTY:FUT:20261231:0:FUT` on `Fyers(3)` with deterministic `22`-char `client_order_id` (`TF-L-...`) and bijective `18`-char `broker_tag` (`TFL...`); seed `1004`. | Mock `Fyers(3)` accepts order into matching book AND immediately resets TCP socket before returning HTTP `200`. | `1.` C02 transitions to `OrderState::Ambiguous` (SQL `'AMBIGUOUS'`) and queries `GET /order_book` matching the exact `18`-char `broker_tag` (bijectively mapped to `client_order_id`) BEFORE any retry; `2.` Total orders placed on mock broker `== 1` (`0` duplicate orders); `3.` Subsequent fill reconciles cleanly to `net_qty == 75` (`OrderState::Filled`). | `12 s` | `wal.parquet`, `mock_fyers.jsonl`, `http_transcript.json`, `c02_order_states.json` |
| **Drill 05 — Sudden `-5%` Flash Crash + Empty L5 Bid Book + Circuit Lock** | Live L5 book for `NSE:RELIANCE:EQ:PERP:0:EQ` & `NFO:NIFTY:FUT:20261231:0:FUT` with open long & short positions; seed `1005`. | Inject `-5.00%` price gap in `90` simulated seconds, wipe all 5 L5 bid levels to `0` qty, and assert lower circuit band lock. | `1.` C06 BOCPD detects changepoint within `<= 5` ticks and emits `tf.regime.state`; `2.` C16 spread/depth gate (`tf.risk.events`) blocks all new `Opening` entries (`InvalidOrEmptyL5Book`); `3.` C03 stress gate & C19 auto-trip (`tf.kill.latch` + `tf:c19:kill:global:all`) halt new risk; `4.` C02 L5 simulator produces `0` phantom fills at empty bid levels (`0` fills below circuit). | `15 s` | `wal.parquet`, `tick_fixture.parquet`, `c06_regime_log.json`, `c02_sim_fills.json` |
| **Drill 06 — `kill -9` & `SIGSTOP` Crash Recovery + `tf-watchdog`** | `trading-engine` + `tf-watchdog` (`watchdog_timeout_ms = 2_000`) running with `5` active working orders on `Dhan(1)` & `Zerodha(2)` + active C16 cool-off (`tf:c16:counters:*`); seed `1006`. | Phase A: Send `SIGSTOP` to `trading-engine`; observe `tf-watchdog`. Phase B: Send `kill -9` and restart `trading-engine` from checkpoint + WAL. | `1.` `tf-watchdog` detects missed heartbeat, sets `watchdog_tripped` in SHM + Valkey `tf:c19:kill:global:all`, cancels all `5` mock orders in `< 5,000 ms`, publishes `tf.kill.latch`, and fires C12 P0 (`tf.alerts.emit.p0`, `C19_WATCHDOG_DEADMAN_FIRED`); `2.` Rebooted engine replays checkpoint + WAL in `< 3,000 ms` with `100%` bit-exact `state_hash` and preserved C16 cool-off counters; `3.` Engine boots strictly `KILLED_FAIL_CLOSED` (cannot arm without 2-step `/api/v1/kill/rearm/preflight` + TOTP `/confirm`). | `30 s` | `wal.parquet`, `checkpoint.bin`, `watchdog.log`, `engine_boot.log`, `state_hash_diff.txt`, `mock_cancels.json` |
| **Drill 07 — Tampered C18 `PromotionCert` DB Row** | Valid OpenBao (`transit/keys/truefill-cert-signer`) Ed25519-signed 283-byte `MICRO_LIVE` cert (`max_lots = 2`) for `(Strat_A, Zerodha(2))` mirrored at `tf:c18:cert:{strategy_id}:{broker_account_id}`; seed `1007`. | Execute direct SQL `UPDATE promotion_certificates` mutating `max_lots = 200` and `stage = 'FULL_LIVE'` + trigger `tf.certs.updated` reload; strategy submits `50`-lot order. | `1.` C09 `verify_strict()` rejects tampered 283-byte cert (`InvalidEd25519Signature`); `2.` `0` orders dispatched to mock `Zerodha(2)`; `3.` C12 P0 security tamper alert (`tf.alerts.emit.p0`) fired within `< 500 ms`; `4.` Mutating `strategy_ir_hash` by 1 bit similarly blocks new entries (`ArtifactHashMismatch`). | `10 s` | `pg_cert_dump.sql`, `c09_auth_decisions.json`, `c12_alerts.json`, `mock_zerodha.jsonl` |
| **Drill 08 — Simultaneous 3-Broker Feed Blackout + `BACKFILL_SYNTH` Recovery** | All 3 segment-locked mock brokers (`Dhan=1`, `Zerodha=2`, `Fyers=3`) streaming `LIVE_REAL` L5 ticks on `tf.ticks.l5.*`; Strategy holds open short `NFO:NIFTY:OPT:20261231:242000000:PE`; seed `1008`. | Silence WS streams on all 3 brokers simultaneously for `20 s` (`> feed_blackout_kill_secs = 15 s`), then restore feeds with a `20 s` gap. | `1.` C01 marks all feeds `STALE`; `2.` C19 auto-trips at `15 s` (`tf:c19:kill:global:all` + `tf.kill.latch`) + fires C12 P0 (`tf.alerts.emit.p0`, `C01_ALL_FEEDS_DOWN_OPEN_POS`); `3.` Upon reconnect, C01/C13 fills gap using Black-76 synthetic ticks tagged strictly `BACKFILL_SYNTH` (never mislabeled `LIVE_REAL`); `4.` `0` orders submitted during blackout. | `30 s` | `wal.parquet`, `c01_feed_health.json`, `c13_backfill_ticks.parquet`, `c12_alerts.json` |
| **Drill 09 — Expiry-Day ITM Physical Delivery (`T-1`) & `15:00 IST` Long ITM STT Trap** | Two open positions: (a) Long ITM Stock Option `NFO:INFY:OPT:20261231:15000000:CE` at `T-1` `14:00 IST`; (b) Long ITM Index Option `NFO:NIFTY:OPT:20261231:240000000:CE` at expiry day `15:00 IST`; seed `1009`. | Advance `SimulatedClock` through `T-1 14:30 IST` physical-delivery cutoff and expiry day `15:00 IST` intrinsic-STT trap cutoff. | `1.` C03 blocks new stock-option ITM openings on `T-1` (`tf.risk.events`) and fires `C03_ITM_PHYS_SETTL_TRAP` (`tf.alerts.emit.p0`) for `INFY CE` before physical delivery margin penalty; `2.` C03/C07 closes long ITM `NIFTY CE` before `15:15 IST` preventing `0.125%` exercise-value STT trap; `3.` Exact `ChargeBreakdown` (`stt_ctt_paise`) verified in C08. | `10 s` | `wal.parquet`, `c03_expiry_events.json`, `c08_charges.json`, `c12_alerts.json` |
| **Drill 10 — PostgreSQL 17 60-Second Outage During Live Market** | Live trading active across `Dhan(1)` + `Zerodha(2)` processing `1,000 ticks/sec` and executing `20` fills; seed `1010`. | Pause Postgres test container (`docker pause`) for `60 s` mid-session, continue streaming ticks & fills, then unpause (`docker unpause`). | `1.` C09 kernel processes `100%` of ticks & fills uninterrupted (`p99 < 10 µs`, `0` dropped orders); `2.` C08 spills all `20` trade snapshots losslessly to NVMe WAL / NATS `tf.ledger.events` and flushes `20/20` rows to Postgres within `< 10 s` after unpause (`0` lost rows, `0` duplicates); `3.` C12 P0 direct-fire `INFRA_POSTGRES_DOWN` alert (`tf.alerts.emit.p0`) delivers even while Postgres is paused; `4.` C16 `PUT /api/v1/policies/activate` rejects policy edits fail-closed (`503`) with zero `tf.policy.updated` emit. | `80 s` | `wal.parquet`, `c08_spill_log.jsonl`, `pg_recovered_counts.json`, `c12_alerts.json`, `latency_hist.json` |
| **Drill 11 — Multi-Broker Partial Auth Failure in Pre-Market DAG** | C11 `08:30 IST` Pre-Market DAG (`job_dag_edges.failure_policy = 'DEGRADED_CONTINUE'` on per-broker auth nodes) scheduled for a C10 trading day with all 3 segment-locked mock brokers (`Dhan=1`, `Zerodha=2`, `Fyers=3`); seed `1011`. | Configure `Fyers(3)` mock OAuth/TOTP auth endpoint to return HTTP `401 Invalid TOTP` for all retries while `Dhan(1)` and `Zerodha(2)` succeed; then clear `Fyers(3)` fault at `09:35 IST`. | `1.` C11 `DEGRADED_CONTINUE` policy finishes DAG in `DEGRADED_SUCCEEDED` for `2/3` healthy brokers (`Dhan, Zerodha` warmed & WS-subscribed before `09:00 IST`, `tf.jobs.events` recorded); `2.` `Fyers(3)` marked `OFFLINE` in C01 (`tf.broker.health.*`) and blocked from new order routing (`0` leaked orders to `Fyers`); `3.` C12 P0 alert (`tf.alerts.emit.p0`, `C01_AUTH_FAIL_PRE_0905`) identifies exact failing broker `Fyers(3)`; `4.` At `09:35 IST`, C11 Lane 1 re-auth refreshes OpenBao `secret/truefill/c01/sessions/*` and Valkey `tf:broker:session:*`, bringing `Fyers(3)` `ONLINE` cleanly with **zero restart** of `trading-engine`. | `20 s` | `c11_dag_trace.json`, `c01_broker_states.json`, `c12_alerts.json`, `mock_fyers.jsonl` |
| **Drill 12 — Cross-Broker FIFO Tax, Virtual-Netting & Paper-Contamination Guard** | Entity PAN `ABCDE1234F`, ISIN `INE009A01021` (`NSE:INFY:EQ:PERP:0:EQ`): `LIVE` Buy `100` @ `₹1,400.00` on `Zerodha(2)` (2024-05-10); `C10::corporate_actions` `2:1` stock split (2024-06-15 -> `200` @ `₹700.00`); `LIVE` Sell `120` @ `₹900.00` on `Dhan(1)` (2024-08-05, `C10::bitemporal_tax_rules` post-23 Jul 2024 Budget STCG `20%`); simultaneously stream `500` `PAPER`/`SHADOW` fills AND `25` C02 STP virtual-netting transfers (`is_virtual_netting = true`) of identical ISIN; seed `1012`. | Run live + paper/shadow kernels concurrently (feeding C08 `tf.ledger.tax.live_fills`); also attempt direct SQL `INSERT` into `tax_trade_fills` with (a) `mode = 'PAPER'` and (b) `mode = 'LIVE', is_virtual_netting = TRUE`; execute C21 FY tax computation & export. | `1.` Direct SQL inserts fail hard with `SQLSTATE 23514` on BOTH `CHECK (mode = 'LIVE')` AND `CHECK (is_virtual_netting = FALSE)`; `2.` `tax_trade_fills` contains `0` `PAPER`/`SHADOW` rows and `0` `is_virtual_netting = true` rows; `3.` Cross-broker FIFO matches `120` shares sold on `Dhan(1)` against split-adjusted `Zerodha(2)` lot (`cost = ₹84,000.00`, `sale = ₹1,08,000.00`, `gross STCG = ₹24,000.00`, remaining open lot = `80` shares @ `₹700.00`); `4.` `C10::bitemporal_tax_rules` post-Budget `20%` STCG rate applied cleanly; `5.` `stt_ctt` excluded from Capital Gains transfer expenses; `6.` C21 `tf.tax.fy_recomputed` emits and 8-file CA export matches golden fixture to exact **`0 Paise`**. | `15 s` | `c21_tax_export.json`, `pg_tax_tables.sql`, `fifo_trace.json`, `golden_diff.txt` |
| **Drill 13 — Concurrent Second-Host Lock Rejection & `StaleBrokerCapital` Fail-Closed (`host_session_locks` / `RACE-19`)** | Single-host runtime auto-detected via `host_probe` (`m0021_tf_c22_screener_and_host_runtime.rs`: works on M2 Air, M4 Pro, M5 Max, or any unknown cloud Linux/macOS VM) holding active mock Postgres/Valkey `host_session_locks` (`lock_epoch = 4`) plus `Dhan(1)` `LiveBrokerAccountState`; seed `1013`. | Part A: Attempt accidental concurrent second-host boot against held `host_session_locks`. Part B: Freeze `Dhan(1)` funds/margin refresh so `fetched_at_ns` ages past `> 30 s` TTL and submit `OrderIntent::Opening`. | `1.` Second host halts immediately during C09/C19 boot pre-flight as **`KILLED_FAIL_CLOSED: HOST_LOCK_HELD`** *before* opening any mock broker socket or unlatching live orders (`placed_orders_at_broker == 0`); `2.` C12 P0 lock-contention alert (`tf.alerts.emit.p0`, `HOST_LOCK_HELD`) emitted within `< 2 s`; `3.` Primary host rejects `Opening` with **`BlockReason::StaleBrokerCapital`** once `LiveBrokerAccountState` age `> 30 s` (`0` assumed `deployable_capital_paise` fallback); `4.` `OrderIntent::RiskReducing` remains permitted; recovery SLA `<= 5 s` halt-and-page. | `15 s` | `host_lock_trace.json`, `stale_capital_decisions.json`, `mock_brokers.jsonl`, `c12_alerts.json` |
| **Drill 14 — `256 GB` (`<= 125 GB` Cap) Disk Emergency Prune + C22 Position-Pinning Guard (`RACE-20`)** | Single auto-detected host (`host_probe`, `256 GB` SSD, **`<= 125 GB` hard cap**, **`~14 GB/yr` Ultra-Lean Storage v2 [`~11.8 GB/yr` Silver + `~2.0 GB/yr` Gold + `< 120 MB/yr` PG, `8+` yrs on `256 GB` SSD; reduced from `~20 GB/yr`]**) with [C22](C22_autonomous_instrument_screener.md) Tier A universe containing: `NIFTY` (pinned `OPEN_POSITION`), `BANKNIFTY` (pinned `ACTIVE_CERT`), `FINNIFTY` (pinned `PAPER_SHADOW`), plus unpinned Tier B/C symbols (incl. `>180d` Tier-B partitions pinned by an active snapshot manifest), **`Float16` non-monetary Gold** feature files, C14 memo Parquet (`7 GiB` within **`2–16 GiB`** cap), and cold `> 90d` ZSTD chunks; seed `1014`. | Drive simulated disk usage past `90%` (`> 112.5 GB`) emergency prune watermark AND trigger simultaneous C22 screener demotion sweep scoring `NIFTY`, `BANKNIFTY`, and `FINNIFTY` below demotion threshold. | `1.` Emergency prune reclaims disk `<= 75%` (`<= 93.75 GB`; prod recovery SLA `<= 60 s`) by evicting oldest rebuildable C14 memo files and offloading verified cold `> 90d` partitions **only**; `2.` `0` C21 `tax_*` rows evicted or touched; `3.` `NIFTY` (`OPEN_POSITION`), `BANKNIFTY` (`ACTIVE_CERT`), and `FINNIFTY` (`PAPER_SHADOW`) remain pinned in `TIER_A_FULL_L5` marked **`PENDING_DEMOTION`** with live L5 feeds uninterrupted (and `ADR-C16-05` Top-20 conviction cap respected); `4.` **Tier-B `>180d` snapshot-pin guard** retains aged partitions still referenced by an active snapshot manifest (`0` broken manifest hashes); `5.` **`Float16` saturation guard** verifies `0` `Inf`/`NaN` overflow saturation across non-monetary Gold feature columns; `6.` Clearing all three pins allows clean demotion on the next sweep. | `20 s` | `disk_prune_trace.json`, `c22_universe_diff.json`, `c14_memo_eviction.json`, `float16_gold_audit.json`, `pg_tax_rowcount.json` |
| **Drill 15 — Exchange-Resident `Disaster SL-L` Cancel-or-Replace Double-Exit (`RACE-21`) & Partial-Fill Resize Ordering (`RACE-22`)** | Open short `NFO:NIFTY:OPT:20261231:242000000:CE` (`-150` qty) linked to active `Disaster SL-L` in `oms_disaster_sl_links` (`sl_qty = 150`, `sl_resize_seq = 2`); seed `1015`. | Phase A: Trigger target exit while mock broker executes `Disaster SL-L` fill *during* `CANCEL_PENDING_BEFORE_EXIT`. Phase B: Stream out-of-order partial-fill resize acks (`ack_seq = 1` arriving after `ack_seq = 3`). | `1.` Phase A catches `FILLED_RACE` and **aborts exit submission** (`0` accidental reverse long position); `2.` Phase B ignores stale `ack_seq = 1` and converges `sl_qty == abs(confirmed_filled_net_qty)`; `3.` `0` blind `MARKET` orders sent (`100%` collared `MPP`); `4.` `TFWL` WAL replay matches `100%` bit-exact `state_hash`. | `15 s` | `wal.parquet`, `disaster_sl_trace.json`, `mock_dhan.jsonl` |
| **Drill 16 — SEBI `OTR 35:1` Hard Brake, Realized Slippage Circuit Breaker & Incident-to-Drill WAL Sanitizer** | Strategy running NIFTY options on `Dhan(1)` (`oms_otr_and_slippage_guards`); seed `1016`. | Part A: Emit `36` non-exempt orders/modifies with `1` fill (breaching `35:1` cap) plus options inside `±40%` LTP / `±₹20` exemption band. Part B: Inject `5` fills with `3.0×` baseline median slippage and separately `3` consecutive broker rejects; run v1 `wal_sanitizer`. | `1.` `otr_brake_tripped = TRUE` at `>= 35.0`, blocking `Opening`/`ScaleIn`/`MODIFY` while permitting `RiskReducing`/`EmergencyFlatten`; `2.` Exemption band accurately tracked alongside conservative `raw_otr`; `3.` `slip_circuit_tripped = TRUE` fires C12 `P1` and logs immutable row in `oms_execution_incident_log`; `4.` v1 `wal_sanitizer` scrubs account identifiers and emits a valid replayable fixture in `fixtures/regressions/`. | `15 s` | `otr_slip_trace.json`, `incident_log.json`, `sanitized_fixture.parquet` |
| **Drill 17 — 4-Lane Broker WS Segregation, `QUORUM_PEER` Failover Watermark (`RACE-23`) & 4-Step Reconnect Barrier / ISP Blackout** | Active `EXEC_HOT` + `QUORUM_PEER` + `ARCHIVE_BULK` (`12` Tier-A + `30` Tier-B) + `HIST_BACKFILL` (`ws_lane_assignments`); open position guarded by `Disaster SL-L`; seed `1017`. | Saturate `ARCHIVE_BULK` ring `> 85%`; drop `EXEC_HOT` socket and inject stale lagging ticks from `QUORUM_PEER` below `watermark_exchange_ns`; trigger `2` reconnects in `60 s` (reconnect storm) and simulate ISP blackout + recovery. | `1.` `ARCHIVE_BULK` sheds Tier-B first with `< 2 µs` latency impact on `EXEC_HOT`; `2.` `QUORUM_PEER` promotes in `< 50 ms`, writes `ws_lane_failover_events`, and drops `100%` of stale ticks behind watermark (`RACE-23`); `3.` `HIST_BACKFILL` auto-pauses `< 50 ms` on reconnect storm; `4.` ISP blackout keeps external dead-man heartbeat alerting (`P0`), `Disaster SL-L` covers `100%` of open qty, and 4-Step Reconnect Barrier verifies `EXEC_HOT` + `QUORUM_PEER` + `LiveBrokerAccountState` + `Ambiguous` + `Disaster SL-L` before resuming. | `20 s` | `ws_lane_trace.json`, `failover_events.json`, `reconnect_barrier.log` |
| **Drill 18 — Closed-Loop RL Safety Gate (`DR-OPE`, 5-Regime Matrix, `RACE-24`) & Storage v2 (`~14 GB/yr`) Verification** | Candidate pure-Rust `CQL`/`IQL` policy (`rl_replay_manifests`, `LIVE=1.0`, `PAPER=0.65`, `JOURNAL_CF=0.40`, skipped `>= 5%`) + Storage v2 fixture with repeated L5 ticks, `>90d` Tier-A options (`ATM ± 10`), and `>180d` cold Gold; seed `1018`. | Part A: Submit 3 bad candidates failing (a) `dr_ope_lcb95_bps <= 0`, (b) `-7%` degradation in High-Vol Shock regime (`<-5%`), (c) `ECE = 0.06` (`> 0.04`), plus SQL attempt decrementing `rl_feedback_directives.global_n_after < global_n_before`. Part B: Run `DeltaTickDedup`, `>90d` outer-wing aging, and `>180d` `ZSTD(19)`. | `1.` All 3 unsafe RL candidates hard-blocked (`passed_all_gates = FALSE`, `0` hot-swap in C09); `2.` SQL `CHECK` rejects `global_n_after < global_n_before` (`SQLSTATE 23514`); `3.` `DeltaTickDedup` preserves `100%` trade volume ticks + `<= 1,000 ms` heartbeats + Blake3 seal; `4.` `>90d` aging keeps `ATM ± 6` full L5 while rolling unpinned outer wings to `1m CompactL1Summary`; `5.` `>180d` `ZSTD(19)` preserves exact `Int64` monetary columns (`0` `Inf`/`NaN` in `Float16`). | `25 s` | `rl_ope_audit.json`, `storage_v2_audit.json`, `pg_check_errors.txt` |
| **Drill 19 (`D19`) — CAS Window Boundary, PCA Exclusion & Broker Auto-Square-Off Preemption Drill (`ARCH-14`)** | Pure intraday `IntradayMisOrder` (`product_type = 'MIS'`, zero automated `NRML`/`CNC`/`MTF`/`BTST`) running across `Zerodha(2)` EQ, `Dhan(1)` F&O (standard + expiry day), and `Fyers(3)` MCX; seeded `PCA`/`T2T`/`ASM`/`GSM` equities; seed `1019`. | Inject `Opening`/`ScaleIn` signals during Pre-Open CAS (`09:00–09:15 IST`), Special Pre-Open, Closing Auction Session (`15:30–15:45 IST`), Post-Close (`15:40–16:00 IST`), MCX Pre-Open (`08:45–09:00 IST`), and on `PCA`/`T2T`/`ASM`/`GSM` stocks; hold open `MIS` shorts approaching session close. | `1.` `0` orders accepted during any CAS/auction/post-close/MCX-pre-open window (`CallAuctionWindowBlocked`); `2.` `0` orders accepted on `PCA`/`T2T`/`ASM`/`GSM` equities (`SurveillanceStockExcluded`); `3.` Automated flat completes strictly inside `15:05–15:10 IST` (EQ/F&O, avoiding `20%` NSE auction penalty), `15:00–15:05 IST` (expiry F&O), and `22:55–23:00 IST` (MCX); `4.` `0` automated `NRML`/`CNC`/`BTST` orders constructed (`ARCH-14`). | `15 s` | `cas_boundary_trace.json`, `pca_exclusion_audit.json`, `auto_flat_timeline.csv`, `mock_brokers.jsonl` |
| **Drill 20 (`D20`) — Expiry-Day `+2%` Short ELM, Calendar-Spread Relief Removal, `08:45 IST` Fetch Fail (`RACE-25`) & Fyers 3-Strike Rate-Limit Surge (`RACE-26`)** | 3-broker `premarket_broker_risk_plans` (`m0024`), expiry-day index (`NIFTY`) & single-stock (`INFY`) calendar spreads + short options on `Dhan(1)`, Top-20 ranked `broker_conviction_rankings`, and `Fyers(3)` Standard (`200/min`, `100k/day`, `80%` guard); seed `1020`. | Part A: Set `is_expiry_day = TRUE` on both `NIFTY` and `INFY` spreads/short options. Part B: Fail `Fyers(3)` `08:45 IST` funds fetch while `Zerodha(2)` & `Dhan(1)` succeed. Part C: Flood `Fyers(3)` toward `165/min` (`> 80%` of `200/min`) while sending Top-20 signals (`conviction_bps = 6_800..9_200`, one pair corr `0.81`). | `1.` `short_margin_audit_logs` records `+2%` extra ELM on all expiry short options AND `calendar_relief_paise == 0` for **BOTH** index and single-stock derivatives; `2.` `RACE-25` barrier holds `0` live entries when `Fyers(3)` `08:45 IST` fetch fails + emits C12 `P0` `PREMARKET_FUNDS_FETCH_FAIL`; `3.` `Fyers(3)` `80%` per-min guard throttles new `Opening`/`ScaleIn` cleanly (`ban_strike_count == 0`, exits preserved); `4.` `RACE-26` skips `< 7_500 bps` & corr `0.81 > 0.65`, reserving sequentially in strict decreasing `conviction_bps` order. | `20 s` | `expiry_margin_audit.json`, `premarket_barrier_trace.json`, `fyers_ratelimit_trace.json`, `top20_allocation_trace.json` |

- **`FR-C20-04` — Bit-Exact Determinism, Causality & Apple Silicon Parity Suite:**
  1. **3-Mode Replay Determinism:** Replay a `500,000`-event multi-broker fixture through `Backtest`, `Paper`, and `WAL Replay` modes; assert `100%` identical final BLAKE3 `state_hash`, order count, and `Paise` PnL.
  2. **CPU-SIMD vs Metal GPU Parity ([C15](C15_apple_silicon_compute_engine.md)):** Run identical Black-76 option-chain Greeks (`10,000` strikes) and C04 feature matrices on `CpuSimdBackend` and `MetalBackend` (when on Apple Silicon); assert max absolute delta `<= 1e-5` and `0` `NaN`/`Inf`.
  3. **Prefix-Truncation Causality Audit ([C04](C04_automated_strategy_discovery.md)/[C06](C06_market_regime_engine.md)):** Truncate input series at `20` random timestamps `t_k`; verify feature & regime values at `t <= t_k` are bit-identical whether future ticks `t > t_k` are present or deleted (`0` lookahead leakage).
- **`FR-C20-05` — Chaos Scorecard JSON & Strict CI Exit-Code Contract:** Emit both `scorecard.json` and `scorecard.md` into `artifacts/chaos/<run_id>/` and terminate with deterministic CI exit codes (`0..5`, specified in Section 6.4).

### 2.2 Non-Functional Requirements & SLAs (`NFR-C20-*`)
| Metric | Exact Target | Enforcement |
|---|---|---|
| Full 20-drill + parity CI wall-clock time | `< 180 s` (`3 min`) | Parallelizable stateless drills + virtual clock for multi-hour/multi-day drills (`D05`, `D09`, `D12..D20`) |
| Live-broker leak risk | `0` (impossible) | `LoopbackOnlyEndpoint` DNS-resolved IP panic + `arch-tests` dependency ban |
| Container cleanup hygiene | `0` leaked containers/volumes | Rust `Drop` guard + `SIGKILL`/`SIGINT` trap destroying isolated `tf-chaos-<run_id>` Compose project |
| Failure reproducibility | `100%` | Every failure bundle stores exact `seed`, `MockBrokerScenario` JSON, WAL, and Postgres dump |

### 2.3 Configuration Reference Table
| Config Key (`tf.c20.*`) | Type | Default | Unit | Valid `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `tf.c20.master_seed` | `u64` | `20261227` | PRNG seed | `[1..u64::MAX]` | Derives deterministic per-drill seeds via BLAKE3(`master_seed \|\| drill_id`) |
| `tf.c20.mock_bind_ip` | `IpAddr` | `127.0.0.1` | IPv4/IPv6 | Loopback only (`is_loopback()`) | Panics immediately (exit `4`) if non-loopback address supplied |
| `tf.c20.mock_port_base` | `u16` | `19101` | TCP port | `[10000..60000]` | Allocates 3 contiguous ports (`base..base+2`) for segment-locked Brokers `1..=3` (`Dhan=1`, `Zerodha=2`, `Fyers=3`) |
| `tf.c20.suite_timeout_secs` | `u32` | `180` | seconds | `[30..900]` | Aborts suite with exit code `5` and saves partial artifacts if exceeded |
| `tf.c20.metal_cpu_max_abs_err` | `f64` | `1e-5` | float abs diff | `[1e-8..1e-3]` | Fails parity gate (exit `2`) if `abs(metal - cpu) > value` |
| `tf.c20.determinism_replay_events` | `u32` | `500000` | events | `[10000..10000000]` | Number of events replayed in 3-mode bit-exact `state_hash` verification |
| `tf.c20.artifact_output_dir` | `PathBuf` | `"artifacts/chaos"` | dir path | Writable local path | Stores `scorecard.json`, `scorecard.md`, and failed drill forensic bundles |
| `tf.c20.keep_passing_artifacts` | `bool` | `false` | boolean | `{false, true}` | `false` saves full WAL bundles only on failure (keeps CI disk lean); `true` retains all |
| `tf.c20.allow_skip_metal_on_linux` | `bool` | `true` | boolean | `{false, true}` | On Linux CI runners without Apple Metal, records `metal_parity: "SKIPPED_NON_MACOS"` instead of failing |

---

## 3. Out of Scope

### 3.1 Explicit Component Boundary Matrix
| Excluded Responsibility | Reason Excluded from C20 | Owning Component |
|---|---|---|
| Running chaos experiments against live real-money broker accounts | Strictly prohibited for capital safety; C20 is loopback-sandbox only | Prohibited globally |
| Fine-grained crate unit tests & property tests | Each component owns fast unit/proptest suites run on every save | Individual crates (`tf-oms`, `tf-rms`, `tf-constraints`, `tf-governance`, `tf-tax`) |
| Production monitoring dashboards & live alerting | Runtime observability vs pre-release fault verification | [C12 Alerts](C12_notification_alerting_engine.md) & `Prometheus`/`Grafana` |
| Live-market shadow trading parity | Runs continuously against real broker feeds at `0` capital | [C18 Lifecycle Gates](C18_lifecycle_broker_approval_gates.md) (`PAPER_SHADOW`) |

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Precondition | Verification Timing | Exact Check Mechanism | Fail-Closed Fallback if Violated |
|---|---|---|---|---|
| `PRE-C20-01` | Every configured mock broker, Postgres, Valkey, NATS, and OpenBao endpoint resolves strictly to loopback | Pre-flight (before any socket opens) | `LoopbackOnlyEndpoint::parse_and_resolve()` checks `ip.is_loopback()` on every DNS A/AAAA result | Immediate panic + process exit code `4` (`ERR_LOOPBACK_GUARD_VIOLATION`) |
| `PRE-C20-02` | Ephemeral `compose.test.yaml` stack uses isolated project namespace (`tf-chaos-<run_id>`) and dedicated ports | Pre-flight provisioning | Verify container ports never collide with production Compose ports (`5432`, `6379`, `4222`, `8200`) | Abort provisioning with exit code `3`; never touch live local DB/Valkey |
| `PRE-C20-03` | `tf-chaos` crate is excluded from all production service binaries | Compile time (`arch-tests` Cargo metadata check) | Inspect `cargo metadata` dependency graph for `trading-engine`, `market-ingestor`, `api-gateway`, `event-worker` | CI `arch-tests` fails immediately if `tf-chaos` appears in production deps |
| `PRE-C20-04` | No live OpenBao secrets or real broker tokens are mounted inside chaos sandbox | Pre-flight provisioning | Assert `TF_ENV=chaos_sandbox` and OpenBao initialized strictly with ephemeral dev/test root + test Ed25519 key | Refuse to boot runner with exit code `3` |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All **20 Indian-market nightmare drills (`D01..D20`)**, **v1 automated safety-crate mutation testing (`cargo-mutants` over `crates/tf-constraints` and `crates/tf-governance`)**, **v1 Incident-to-Drill WAL Sanitizer** (`tf_chaos::wal_sanitizer` converting `oms_execution_incident_log` rows into permanent regression fixtures under `fixtures/regressions/`), scriptable REST/WS fault-injecting mock broker schema, loopback-only DNS-verified guard, 3-mode determinism & CPU-vs-Metal parity suite, forensic artifact capture, and Chaos Scorecard JSON + CI exit-code contract are **100% specified for v1**.

### 5.2 Full v1 Scope Confirmation (Zero Deferrals)
All verification harnesses, including **`D01..D20`**, **automated safety-crate mutation testing (`cargo-mutants`)**, and the **Incident-to-Drill WAL Sanitizer**, are **100% in v1 scope with zero deferrals**. `MockFaultInjector` keeps a clean trait hook for optional WAN `tc netem` profiles.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates & Module Layout
```text
crates/tf-chaos/
├── Cargo.toml                  # Isolated workspace crate; banned from production service binaries
└── src/
    ├── lib.rs
    ├── loopback_guard.rs       # LoopbackOnlyEndpoint DNS-resolving panic guard
    ├── mock_broker.rs          # Axum REST + Tungstenite binary WS fault-injecting server (Brokers 1..3)
    ├── fault_script.rs         # MockBrokerScenario, RestFaultRule, WsFaultRule JSON/TOML schema
    ├── sandbox.rs              # Ephemeral compose.test.yaml provisioner + Drop cleanup guard
    ├── drills/
    │   ├── mod.rs              # Drill trait + registry of Drills 01..20 (D01..D20)
    │   ├── d01_ws_drop_basket.rs .. d12_fifo_tax_paper_guard.rs
    │   ├── d13_host_lock_and_stale_capital.rs, d14_disk_prune_pin_guard.rs
    ├── parity.rs               # 3-mode WAL determinism + C15 Metal/CPU parity + C04 causality check
    └── scorecard.rs            # ChaosScorecard JSON/Markdown writer + artifact bundler

bins/tf-chaos-runner/src/main.rs # CLI entrypoint emitting CI exit codes 0..5
```

### 6.2 Exact Rust Structs, Enums & Traits
```rust
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use tf_core::{BrokerId, InstrumentId};

/// Compile-and-runtime safety rail: physically refuses any non-loopback endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopbackOnlyEndpoint {
    addr: SocketAddr,
    scheme: &'static str, // "http" | "ws"
}

impl LoopbackOnlyEndpoint {
    /// Resolves host via OS DNS and panics (exit code 4) if ANY resolved IP is non-loopback.
    pub fn parse_and_resolve(url_str: &str) -> Self {
        let parsed = url::Url::parse(url_str).expect("invalid chaos endpoint URL");
        let scheme = match parsed.scheme() {
            "http" => "http",
            "ws" => "ws",
            other => panic!("LOOPBACK_GUARD_VIOLATION: forbidden scheme '{other}' (TLS/external URLs banned)"),
        };
        let host = parsed.host_str().expect("missing host in chaos URL");
        let port = parsed.port().expect("explicit port required in chaos URL");
        let resolved: Vec<SocketAddr> = (host, port)
            .to_socket_addrs()
            .expect("DNS resolution failed for chaos endpoint")
            .collect();
        assert!(!resolved.is_empty(), "LOOPBACK_GUARD_VIOLATION: empty DNS result");
        for sock in &resolved {
            let ip: IpAddr = sock.ip();
            assert!(
                ip.is_loopback(),
                "LOOPBACK_GUARD_VIOLATION: resolved non-loopback IP {ip} for '{url_str}' — ABORTING"
            );
        }
        Self { addr: resolved[0], scheme }
    }
    pub fn socket_addr(&self) -> SocketAddr { self.addr }
    pub fn base_url(&self) -> String { format!("{}://{}", self.scheme, self.addr) }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MockBrokerScenario {
    pub scenario_id: String,
    pub seed: u64,
    pub broker_id: BrokerId, // Dhan=1 (NFO/BFO), Zerodha=2 (NSE/BSE EQ), Fyers=3 (MCX COM)
    pub rest_rules: Vec<RestFaultRule>,
    pub ws_rules: Vec<WsFaultRule>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RestFaultRule {
    pub endpoint_pattern: String, // e.g., "POST /v1/orders", "POST /v1/auth/totp"
    pub instrument_filter: Option<InstrumentId>,
    pub call_range_inclusive: (u32, u32), // e.g., (1, 3) = fail calls 1..=3
    pub action: RestFaultAction,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum RestFaultAction {
    HttpStatus { status: u16, body_code: String },
    DelayMs { delay_ms: u64 },
    DropTcpAfterAccept,
    RejectMarketOrder { broker_error_code: String },
    PartialFillThenReject { fill_qty: u32, reject_code: String },
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WsFaultRule {
    pub trigger_after_event: String, // e.g., "FILL:LEG_1_HEDGE" | "TICK_SEQ:500"
    pub action: WsFaultAction,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum WsFaultAction {
    DisconnectImmediate,
    SilentStallMs { duration_ms: u64 },
    DuplicateAndShuffleFills { duplicate_count: u8, shuffle_window: u8 },
    InjectFlashGap { drop_bps: i32, duration_secs: u32, wipe_l5_bids: bool, lock_lower_circuit: bool },
}
```

#### Example Fault-Injecting Mock Script (Drill 02 — `Zerodha(2)`)
```json
{
  "scenario_id": "drill_02_flatten_500_illiquid",
  "seed": 1002,
  "broker_id": 2,
  "rest_rules": [
    {
      "endpoint_pattern": "POST /v1/orders",
      "instrument_filter": null,
      "call_range_inclusive": [1, 3],
      "action": { "HttpStatus": { "status": 500, "body_code": "INTERNAL_OMS_TIMEOUT" } }
    },
    {
      "endpoint_pattern": "POST /v1/orders",
      "instrument_filter": "NFO:NIFTY:OPT:20261231:242000000:CE",
      "call_range_inclusive": [4, 99],
      "action": { "RejectMarketOrder": { "broker_error_code": "ERR_ILLIQUID_MARKET_BLOCKED" } }
    }
  ],
  "ws_rules": []
}
```

### 6.3 Exact PostgreSQL 17 DDL, Valkey Keys, NATS Subjects & OpenBao Paths
- **Isolated Test Infrastructure (`compose.test.yaml`, project `tf-chaos-<run_id>`):**
  - Ephemeral PostgreSQL 17 (`127.0.0.1:15432`) initialized with production migrations (`services/migrator`).
  - Ephemeral Valkey 8 (`127.0.0.1:16379`) using exact canonical keys: `tf:c19:kill:global:all`, `tf:c19:epoch`, `tf:c18:cert:{strategy_id}:{broker_account_id}`, `tf:c18:rev_epoch`, `tf:c16:policy:active`, `tf:c16:counters:*`, `tf:broker:session:*`.
  - Ephemeral NATS JetStream (`127.0.0.1:14222`) using exact canonical subjects: `tf.kill.latch`, `tf.alerts.emit.*`, `tf.alerts.ack`, `tf.certs.updated`, `tf.policy.updated`, `tf.risk.events`, `tf.regime.state`, `tf.ticks.l5.*`, `tf.oms.events.*`, `tf.ledger.events`, `tf.ledger.tax.live_fills`, `tf.jobs.events`, `tf.tax.fy_recomputed`.
  - Ephemeral OpenBao dev instance (`127.0.0.1:18200`) initialized with:
    - `transit/keys/truefill-cert-signer` (Ed25519 non-exportable signing key, matching C18 verbatim)
    - `secret/truefill/c19/emergency_token` (KV v2 API `secret/data/truefill/c19/emergency_token`, matching C19 & C12 verbatim for `127.0.0.1:9199/oob-kill/trip`)
    - `secret/truefill/c12/channels/{channel_id}` (KV v2 API `secret/data/truefill/c12/channels/{channel_id}`, matching C12 verbatim for loopback mock notification endpoints)
    - `secret/truefill/c01/brokers/{broker_account_id}` & `secret/truefill/c01/sessions/{broker_account_id}` (KV v2 API `secret/data/truefill/c01/...`, matching C01, C02 & C19 verbatim)
- **Chaos History Persistence (Optional CI Artifact Store Table):**
```sql
CREATE TABLE chaos_scorecards (
    run_id              UUID PRIMARY KEY,
    kernel_version      TEXT NOT NULL,
    git_sha             TEXT NOT NULL,
    master_seed         BIGINT NOT NULL,
    overall_status      TEXT NOT NULL CHECK (overall_status IN ('PASS','FAIL')),
    ci_exit_code        SMALLINT NOT NULL CHECK (ci_exit_code BETWEEN 0 AND 5),
    drills_passed       SMALLINT NOT NULL,
    drills_total        SMALLINT NOT NULL,
    duration_ms         BIGINT NOT NULL,
    scorecard_json      JSONB NOT NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

### 6.4 Exact Chaos Scorecard JSON Schema & CI Exit-Code Contract
```json
{
  "schema_version": 1,
  "run_id": "01941234-c200-7000-8000-000000000020",
  "kernel_version": "0.1.0+a1b2c3d4",
  "git_sha": "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678",
  "master_seed": 20261227,
  "started_at_utc": "2026-12-27T18:30:00Z",
  "duration_ms": 142310,
  "overall_status": "PASS",
  "ci_exit_code": 0,
  "drills_passed": 20,
  "drills_total": 20,
  "determinism_checks": {
    "events_replayed": 500000,
    "backtest_state_hash": "7c9e6679742540de944be07fc1f90ae77c9e6679742540de944be07fc1f90ae7",
    "paper_state_hash": "7c9e6679742540de944be07fc1f90ae77c9e6679742540de944be07fc1f90ae7",
    "wal_replay_state_hash": "7c9e6679742540de944be07fc1f90ae77c9e6679742540de944be07fc1f90ae7",
    "pnl_diff_paise": 0,
    "passed": true
  },
  "metal_cpu_parity": {
    "status": "PASS",
    "max_abs_error": 0.0000023,
    "tolerance": 0.00001,
    "nan_count": 0
  },
  "causality_prefix_check": {
    "cut_points_tested": 20,
    "leakage_violations": 0,
    "passed": true
  },
  "drills": [
    {
      "drill_id": "DRILL_01",
      "name": "WS Drop Mid-Hedge-First Basket",
      "seed": 1001,
      "status": "PASS",
      "duration_ms": 4820,
      "timeout_ms": 15000,
      "assertions_passed": 4,
      "assertions_total": 4,
      "failure_reason": null,
      "artifact_bundle_path": null
    }
  ]
}
```

#### Strict CI Exit-Code Contract (`tf-chaos-runner`)
| Exit Code | Meaning | CI / Release Gate Action |
|---|---|---|
| `0` | All 20 drills (`D01..D20`) + 3-mode determinism + CPU/Metal parity + causality checks **PASSED** | Release Gate **GREEN** (eligible for C18 live promotion / renewal) |
| `1` | One or more safety/functional assertions in Drills `D01..D20` **FAILED** | **HARD BLOCK** release; inspect saved `artifacts/chaos/<run_id>/<drill_id>/` bundle |
| `2` | Determinism `state_hash` mismatch, `pnl_diff_paise != 0`, causality leak, or Metal/CPU error `> 1e-5` | **HARD BLOCK** release; non-deterministic kernel regression |
| `3` | Ephemeral sandbox infrastructure (`compose.test.yaml` / Postgres / Valkey / NATS / OpenBao) failed to provision or tear down | Retry infra; never treat as pass |
| `4` | **`LoopbackOnlyEndpoint` Safety Violation** (non-loopback IP/URL attempted) | **IMMEDIATE ABORT** + P0 build failure |
| `5` | Suite or individual drill exceeded hard timeout budget | **HARD BLOCK** release; investigate deadlock or performance regression |

### 6.5 Cross-Cluster Integration & Handshake Matrix
| Direction | Peer Component | Exact Protocol / Key / Subject / Endpoint Handshake | Contract Guarantee & Failure-Propagation Behavior |
|---|---|---|---|
| **Fault Target** | [C01 Brokers](C01_broker_gateway_market_data.md) & [C02 OMS](C02_oms_l5_simulator.md) | 3 loopback mock brokers (`127.0.0.1:19101..19103`) for segment-locked `BrokerId 1..3`; verifies `18`-char `broker_tag` + `OrderState::Ambiguous` recon (Drill 04), duplicate fills (Drill 03), `BACKFILL_SYNTH` gap recovery (Drill 08) | Any non-loopback IP or `https://`/`wss://` URL panics immediately with exit code `4` (`ERR_LOOPBACK_GUARD_VIOLATION`); any duplicate order or phantom fill fails release gate with exit code `1`. |
| **Fault Target** | [C03 RMS](C03_indian_rms_span_charges.md), [C06 Regime](C06_market_regime_engine.md), [C16 Policy](C16_user_constraints_policy_engine.md) | Observes `tf.risk.events`, `tf.regime.state`, `tf.policy.updated`, `tf:c16:counters:*`, `PUT /api/v1/policies/activate` across Drills 01, 05, 06, 09, 10 | Proves BOCPD shock detection (`<= 5` ticks), `T-1` physical-delivery & `15:00 IST` ITM STT traps, fail-closed `503` policy rejection during Postgres pause, and WAL-preserved intraday cool-off counters. |
| **Fault Target** | [C08 Ledger](C08_decision_ledger_post_exit_rl.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C15 Compute](C15_apple_silicon_compute_engine.md) | 500k-event 3-mode replay (`Backtest == Paper == WAL`), `tf.ledger.events` spill recovery (Drill 10), `CpuSimdBackend` vs `MetalBackend` parity (`<= 1e-5`), prefix causality (`20` cuts) | Any `state_hash` divergence, non-zero `Paise` diff, causality leak, or Metal parity error `> 1e-5` aborts with exit code `2` and saves the first divergent `seq_id`. |
| **Fault Target** | [C11 Jobs](C11_resumable_job_workflow_engine.md) & [C12 Alerts](C12_notification_alerting_engine.md) | Pre-Market DAG `DEGRADED_CONTINUE` (`Fyers(3)` `HTTP 401` -> `09:35 IST` Lane 1 recovery, Drill 11); Core NATS `tf.kill.latch` + `tf.alerts.emit.{p0\|p1}` via `secret/truefill/c12/channels/{channel_id}` | Proves `2/3` healthy brokers start before `09:00 IST`, `0` leaked orders to `Fyers(3)`, zero-restart recovery, and `< 2 s` P0 direct-fire even during `60 s` Postgres pause. |
| **Fault Target** | [C18 Gates](C18_lifecycle_broker_approval_gates.md) & [C19 Kill Switch](C19_failsafe_kill_switch.md) | OpenBao `transit/keys/truefill-cert-signer` & `secret/truefill/c19/emergency_token`; Valkey `tf:c18:cert:*` & `tf:c19:kill:global:all`; OOB `127.0.0.1:9199/oob-kill/trip`; SHM `/tf_kill_watchdog_chaos_<run_id>` (Drills 02, 06, 07) | Proves tampered 283-byte certs block at P0 (`< 500 ms`), `tf-watchdog` cancels all working orders in `< 5 s` on `SIGSTOP`, hedge-safe `FLATTEN_ALL` survives HTTP `500` + illiquid market reject, and reboot stays `KILLED_FAIL_CLOSED`. |
| **Fault Target** | [C21 Tax](C21_indian_itr_tax_accounting.md) & [C10 Rules](C10_bitemporal_market_rules_ledger.md) | C08 `tf.ledger.tax.live_fills` -> `tax_trade_fills` (`CHECK (mode = 'LIVE')` + `CHECK (is_virtual_netting = FALSE)`); `C10::bitemporal_tax_rules` & `C10::corporate_actions` -> `tf.tax.fy_recomputed` (Drill 12) | Proves `0` paper/shadow/STP-virtual tax leaks (`SQLSTATE 23514`), exact cross-broker `(PAN, ISIN)` split-adjusted FIFO (`₹24,000.00` STCG @ `20%`), and `0 Paise` deviation vs golden CA fixture. |
| **Downstream Gate** | [C18 Renewal Dossiers](C18_lifecycle_broker_approval_gates.md) & [UI Cockpit](UI_operator_command_center.md) | `chaos_scorecards` Postgres table + atomic `artifacts/chaos/<run_id>/scorecard.json` (`ci_exit_code == 0`) | Any non-zero exit code (`1..5`) hard-blocks Phase 2–4 live releases and C18 `kernel_version` batch renewal dossiers; forensic WAL + mock JSONL bundles preserve exact reproducers. |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

- **Deep Sub-Spec & Phase Beads:** Complete `ChaCha8Rng` fault script parameters, quantitative assertions for Drills `D01..D20` (with `D13`/`D14` tracked by **`tf-p2-f9-t13`**, `D15..D18` covering execution hardening, 4-lane WS, closed-loop RL & Storage v2, and `D19`/`D20` covering `ARCH-14`, `RACE-25`, `RACE-26` & `m0024`), WAL failure bundle layout, and `scorecard.json` schema live in [SUB-C15-C20](subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md), [SUB-C01-LANES-STORAGE-V2](subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md), and [SUB-C02-C05-C17-EXEC-RL](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md). Tracked by [P2 — C20 Chaos Harness (`tf-p2-f8..f9`, incl. `tf-p2-f9-t13`)](../implementation_plan/phase2/P2_f8_f9_c20_chaos_12_drills.md) and the [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md).

#### Exact Workspace File Tree & Prod-Binary Exclusion
```text
crates/tf-chaos/                          # [TF 19/21] 100% #![forbid(unsafe_code)]; BANNED from all 9 prod binaries (ARCH-03)
├── Cargo.toml                            # [lints] workspace = true; deps: tf-core, axum, tokio-tungstenite, wiremock, blake3, rand_chacha
├── src/
│   ├── lib.rs                            # ChaosRunner orchestration & ChaosError (thiserror 2.0)
│   ├── loopback_guard.rs                 # LoopbackOnlyEndpoint DNS-resolved IpAddr::is_loopback() guard (exit code 4)
│   ├── mock_broker.rs                    # 3 stateful loopback Axum REST + Tungstenite binary WS mocks (127.0.0.1:19101..19103)
│   ├── fault_script.rs                   # Seeded MockBrokerScenario, RestFaultRule & WsFaultRule TOML/JSON schema
│   ├── sandbox.rs                        # Ephemeral compose.test.yaml provisioner + ChaosProcessGroup & SHM Drop guard
│   ├── drills/                           # d01_ws_drop_basket.rs .. d12_fifo_tax_paper_guard.rs, d13_host_lock_and_stale_capital.rs, d14_disk_prune_pin_guard.rs
│   ├── parity.rs                         # 500k-event 3-mode WAL replay + C15 Metal/CPU parity + 20-cut C04/C06 causality
│   └── scorecard.rs                      # Atomic scorecard.json/.md writer + forensic WAL/JSONL failure bundler
└── fixtures/regressions/                 # Sanitized permanent regression fixtures from past incidents (EC-C20-14)

bins/tf-chaos-runner/src/main.rs          # Test/CI CLI binary emitting strict CI exit codes 0..5
bins/tf-cli/src/chaos.rs                  # `tf-cli chaos run [--drill 1..20|all] --seed <u64>` wrapper
services/api-gateway/src/routes/chaos.rs  # Read-only GET /api/v1/chaos/scorecards history (ZERO fault-injection endpoints!)
crates/app-migrations/src/m0020_tf_c20_chaos_ui_and_sql_roles.rs  # Reversible SeaORM 2.0 migration (chaos_scorecards + 4 SQL roles)
```

#### Pinned OSS Crates & `rust-app-scaffold v1.2.3` Reuse Anchors
- **Pinned `crates.io` OSS Dependencies (`deny.toml` compliant per [Pillar 4](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)):** `wiremock 0.6.5` (deterministic HTTP fault stubs), `axum 0.8` + `tokio-tungstenite 0.30.0` (`rustls-tls-webpki-roots` for stateful 3-broker WS+REST mocks), `blake3 1.8.9` (state hashes & per-drill seed derivation), `rand_chacha 0.10.1` (deterministic fault RNG), `proptest 1.6`, `criterion 0.8`, `thiserror 2.0`, `serde 1.0`, `syn 2.0` + `quote 1.0` (via `crates/arch-tests`).
- **Scaffold Foundation Anchors ([Pillar 3](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) & [Coding Pillar](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)):**
  - `compose.test.yaml` + `crates/app-testkit` (isolated `tf-chaos-<run_id>` ephemeral PG17, Valkey 8, NATS JetStream, and OpenBao dev stack on loopback ports `15432`/`16379`/`14222`/`18200`).
  - `Makefile` targets: `make chaos` (provisions `compose.test.yaml`, runs `tf-chaos-runner --all-drills --max-runtime-secs 180`, tears down `-v`), `make parity` (`metal_cpu_parity`, `golden_wal_determinism`, `fifo_112a_golden`), and `make release-gate` (`check check-migrations contracts parity chaos` + `cargo deny check`).
  - `crates/app-migrations` (`FACTORY_ANCHOR:migration_mods` / `migration_list`: [`m0020_tf_c20_chaos_ui_and_sql_roles.rs`](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) provisioning `chaos_scorecards` and the 4 SQL roles `tf_live_role`, `tf_paper_role`, `tf_autofactory_role`, `tf_tax_role` exercised in Drills 07 & 12).
  - `crates/arch-tests` compile-time guards: `ARCH-02` (`unsafe_code = "forbid"`), **`ARCH-03` (`forbid_tf_chaos_in_prod_services` — guarantees `tf-chaos` NEVER enters any of the 9 production binaries)**, `ARCH-06` (`observe_router` + `--dump-openapi` on read-only `/api/v1/chaos/scorecards`), `ARCH-07` (`SQLSTATE 23514` live-only tax constraints), and `ARCH-12` (`cargo deny check`).
- **Canonical OpenAPI 3.1 & CLI Linkage ([API Pillar](../pillars/API_DESIGN_AND_CONTRACTS.md) §3.17 & §5):** Read-only `GET /api/v1/chaos/scorecards` (`SESSION`, `RL_READ_FAST`, cursor-paginated `limit <= 50`) exposes past release scorecards to [UI](UI_operator_command_center.md) and C18 Renewal Dossiers while **zero** fault-injection triggers exist over HTTP; execution runs strictly via `tf-chaos-runner` / `tf-cli chaos run` (exit `0` on `20/20` PASS; `1..5` on failure).

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Sandbox Provisioning & Loopback Verification Flow
1. `tf-chaos-runner` generates a unique `run_id` (UUIDv7), registers signal traps (`SIGINT`, `SIGTERM`), and runs `LoopbackOnlyEndpoint::parse_and_resolve()` on every configured endpoint before starting any container or mock server.
2. Provisions isolated `compose.test.yaml` (`tf-chaos-<run_id>`), runs `migrator`, initializes ephemeral OpenBao Ed25519 signer, and boots 3 loopback mock broker servers (`127.0.0.1:19101..19103`).
3. Loads deterministic fixtures and executes Drills `D01..D20` followed by the 3-mode Determinism, CPU-vs-Metal Parity, and Causality suites.

### 7.2 Fault Injection, Observation & Parity Flows

```mermaid
flowchart TB
  HAR["tf-chaos-runner\n(Seeded Master Controller)"] --> GRD["LoopbackOnlyEndpoint Guard\n(DNS Resolve -> IpAddr::is_loopback() Panic)"]
  GRD --> MOCK["3 Loopback Mock Brokers (1..3)\n(500 | 429 | 401 | DropTcp | Illiquid | Dup | Stall)"]
  GRD --> INJ["OS & Infra Fault Injector\n(SIGSTOP | kill -9 | docker pause PG | Flash Gap | SQL Tamper)"]

  MOCK --> SYS["Isolated TrueFill Sandbox\nC01 + C02 + C03 + C06 + C08 + C09 +\nC11 + C12 + C16 + C18 + C19 + C21"]
  INJ --> SYS

  SYS --> ASS{"Invariant & Parity Assertions\n0 Dup Orders | 0 Naked Shorts | 0 Paper Tax Leaks |\nExact state_hash | Watchdog <5s | Metal<=1e-5"}
  ASS -->|"20/20 + Parity PASS"| OK["Exit 0: Release Gate GREEN\n(scorecard.json + scorecard.md)"]
  ASS -->|"Any Fail / Timeout"| BLK["Exit 1/2/5: BLOCK Live Deploy\n(Full WAL + Mock Transcript Saved)"]

  classDef run fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef guard fill:#fef3c7,stroke:#b45309,stroke-width:2px,color:#78350f
  classDef fault fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef sys fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class HAR run
  class GRD,ASS guard
  class MOCK,INJ,BLK fault
  class SYS sys
  class OK ok
```

```mermaid
flowchart LR
  FIX["Recorded 500k-Event\nMulti-Broker Fixture + Seed"] --> M1["Mode 1: Backtest Shell\n(SimClock + L5 Sim)"]
  FIX --> M2["Mode 2: Paper Shell\n(Mock Stream + L5 Sim)"]
  FIX --> M3["Mode 3: WAL Replay Shell\n(Checkpoint + WAL Events)"]

  M1 --> H1["BLAKE3 state_hash_1\n+ PnL (Paise)"]
  M2 --> H2["BLAKE3 state_hash_2\n+ PnL (Paise)"]
  M3 --> H3["BLAKE3 state_hash_3\n+ PnL (Paise)"]

  H1 & H2 & H3 --> CMP{"hash_1 == hash_2 == hash_3\nAND pnl_diff == 0?"}
  CMP -->|"Yes"| PASS["Determinism PASS\n(Zero Research-Live Drift)"]
  CMP -->|"No"| FAIL["Exit 2: Determinism FAIL\n(Emit First Divergent seq_id)"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef proc fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class FIX in
  class M1,M2,M3,H1,H2,H3 proc
  class CMP gate
  class PASS ok
  class FAIL err
```

### 7.3 Failure Artifact Capture & Deterministic Teardown
- Whenever ANY drill assertion or timeout fails, the runner pauses cleanup briefly to collect: (1) raw C09 Parquet WAL + checkpoint, (2) full JSONL mock broker request/response/WS transcripts, (3) C12 captured alert payloads, (4) relevant Postgres table dumps, and (5) exact assertion diff / first divergent `seq_id`.
- Teardown runs unconditionally inside a Rust `Drop` guard (`docker compose -p tf-chaos-<run_id> down -v --remove-orphans`), deleting ephemeral volumes and unlinking temporary `/tf_kill_watchdog_chaos_<run_id>` POSIX shared memory segments.

### 7.4 Drill Runner State Machine & Transition Guard Table

```mermaid
stateDiagram-v2
  [*] --> GuardCheck : CLI launch with seed
  GuardCheck --> AbortedExit4 : Non-loopback IP detected
  GuardCheck --> ProvisionSandbox : All endpoints verified loopback
  ProvisionSandbox --> AbortedExit3 : Container or migration unhealthy
  ProvisionSandbox --> ExecuteDrills : Stack + 3 mock brokers ready
  ExecuteDrills --> CaptureFailureBundle : Any drill assertion fails or times out
  ExecuteDrills --> ExecuteParitySuite : All 20 drills passed
  CaptureFailureBundle --> Teardown : Bundle archived to disk
  ExecuteParitySuite --> CaptureFailureBundle : Hash mismatch or Metal err > 1e-5
  ExecuteParitySuite --> EmitGreenScorecard : Determinism + Parity + Causality PASS
  EmitGreenScorecard --> Teardown : Write scorecard.json & .md
  Teardown --> [*] : Clean exit code 0..5

  classDef guard fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef proc fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef clean fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class GuardCheck guard
  class ProvisionSandbox,ExecuteDrills,ExecuteParitySuite proc
  class EmitGreenScorecard ok
  class AbortedExit3,AbortedExit4,CaptureFailureBundle err
  class Teardown clean
```

| From State | To State | Exact Transition Guard | Output / Exit Code |
|---|---|---|---|
| `GuardCheck` | `AbortedExit4` | Any endpoint resolves to `!ip.is_loopback()` or uses `https://`/`wss://` | Immediate panic; exit `4` |
| `ProvisionSandbox` | `AbortedExit3` | Healthcheck on Postgres/Valkey/NATS/OpenBao fails after `30 s` | Save Docker logs; exit `3` |
| `ExecuteDrills` | `CaptureFailureBundle` | Any of Drills `D01..D20` fails assertion (`1`) or exceeds timeout (`5`) | Bundle WAL + transcripts; exit `1` or `5` |
| `ExecuteParitySuite` | `CaptureFailureBundle` | `hash_1 != hash_2` OR `pnl_diff != 0` OR `metal_err > 1e-5` OR `causality_leaks > 0` | Bundle divergent `seq_id` diff; exit `2` |
| `ExecuteParitySuite` | `EmitGreenScorecard` | `20/20` drills PASS AND determinism/parity/causality PASS | Emit `scorecard.json` + `scorecard.md`; exit `0` |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Exhaustive Edge-Case & Failure Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C20-01` | Operator accidentally sets `BROKER_URL=https://api.kite.trade` in chaos `.env` | `LoopbackOnlyEndpoint::parse_and_resolve()` detects non-loopback IP & `https` scheme | **Immediate panic (exit `4`)** before opening any TCP socket; zero external packets sent | Fix sandbox config to `http://127.0.0.1:19102`; Developer |
| `EC-C20-02` | Sneaky `/etc/hosts` or DNS alias maps `localhost-prod` to a public broker IP | `ToSocketAddrs` resolves hostname and asserts `ip.is_loopback()` on EVERY returned IP | Rejects hostname alias immediately (exit `4`) — string-prefix checking alone is never trusted | Built-in DNS-level safety rail; C20 |
| `EC-C20-03` | CI runner CPU load causes flaky timing in real `SIGSTOP` watchdog drill (Drill 06) | Real OS-signal drills use generous bounded margin (`watchdog_timeout = 2s`, assertion `< 5s`) | Logic/calendar drills use deterministic `SimulatedClock`; OS-process drills calibrate margins to avoid false flakes | Reliable zero-flake CI gate; C20 |
| `EC-C20-04` | Chaos runner crashes (`SIGKILL`) mid-suite leaving orphan Postgres/Valkey containers & SHM | Isolated `tf-chaos-<run_id>` Compose prefix + pre-flight stale cleaner (`> 1h` old `tf-chaos-*`) | `Drop` guard cleans normal exits; next run sweeps any stale `tf-chaos-*` containers & `/tf_kill_watchdog_chaos_*` SHM | Keeps dev laptop and CI runners clean; C20 |
| `EC-C20-05` | Production `trading-engine` binary accidentally imports `tf-chaos` mock broker code | `arch-tests` Cargo metadata dependency graph check | CI fails build immediately — mock fault injectors physically cannot exist inside production binaries | Enforced at compile/CI time; `arch-tests` |
| `EC-C20-06` | Drill 10 (`docker pause` Postgres) leaves stale pool connections hanging after unpause | `app-pools` connection healthcheck timeout (`2_000 ms`) | Pool evicts dead connections on unpause and reconnects automatically; C08 drains JetStream spill within `< 10 s` | Verified explicitly by Drill 10; C20 |
| `EC-C20-07` | Drill 06 leaves `trading-engine` child process stuck in `SIGSTOP` state after assertion failure | `Drop` guard sends `SIGKILL` to every spawned child PID in `ChaosProcessGroup` | Reaps all child processes deterministically on both pass and fail paths | Zero zombie OS processes; C20 |
| `EC-C20-08` | Linux GitHub Actions CI runner has no Apple Metal GPU for C15 parity check | `#[cfg(all(target_os = "macos", target_arch = "aarch64"))]` platform detection | Linux CI runs full `CpuSimdBackend` determinism + Drills `D01..D20` (`metal_parity: SKIPPED_NON_MACOS`); macOS M-series gate enforces full Metal parity | Portable CI + full Apple Silicon sign-off; C15 + C20 |
| `EC-C20-09` | Drill 12 concurrent paper flood and STP virtual-netting transfers attempt to enter C21 tax tables | Live and Paper kernels run with physically separate `ExecutionMode` types (`Live` vs `Paper`) and C02 tags internal STP transfers with `is_virtual_netting = true` | C21 ingestion filters on `mode == Live && !is_virtual_netting` AND Postgres enforces BOTH `CHECK (mode = 'LIVE')` AND `CHECK (is_virtual_netting = FALSE)` as defense-in-depth | Double-layer paper and virtual-netting isolation proven; C21 + C20 |
| `EC-C20-10` | Mock broker port `19101` already occupied on developer's machine | Pre-flight TCP bind check | Fails fast with clear port-conflict error (exit `3`) or uses `--mock-port-base 0` OS ephemeral assignment | Configure unused port range; Developer |
| `EC-C20-11` | Drill 02 step-limit fallback triggers broker tick-size rejection (e.g., `₹123.43` instead of `₹123.45`) | Mock broker validates strict `0.05` (`500` fixed-point units) tick-size divisibility | Forces C19 step-limit calculator to round precisely to C10 tick size on every fallback stage | Catches subtle Indian tick-size rounding bugs; C19 + C20 |
| `EC-C20-12` | Drill 03 duplicate fills have subtle floating-point drift in average fill price | C02/C08 store exact fixed-point `Price(i64)` (`1e-4`) and `Paise(i64)` | Asserts `0 Paise` deviation across `100` shuffled permutations | Guarantees exact integer accounting; C20 |
| `EC-C20-13` | Drill 11 Fyers re-auth clears fault, but C01 leaves stale cached `401` token in Valkey | Drill 11 asserts fresh token overwrites Valkey key and test order routes cleanly after `09:35 IST` | Catches stale negative-auth caching bugs before real morning login outages | Verified end-to-end by Drill 11; C01 + C11 + C20 |
| `EC-C20-14` | Live production bug discovered that was not covered by Drills `D01..D20` | Post-incident review protocol | Mandatory rule: every production incident runs the v1 `wal_sanitizer` to add a permanent deterministic regression fixture under `fixtures/regressions/` before closing incident | Continuously hardening regression moat; Operator |
| `EC-C20-15` | Scorecard JSON written truncated if disk fills during failure artifact capture | Atomic write (`scorecard.json.tmp` -> `fsync` -> `rename`) + pre-flight `>= 1 GB` free space check | Guarantees CI parser never reads half-written JSON | Clean CI error reporting; C20 |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Master Chaos Drill-to-Race & Conservation Law Coverage Map ([Concurrency Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) & [Performance Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
| Drill(s) | Exact `RACE-*` IDs & Conservation Laws Verified | Exact Measurable Assertion Bound |
|---|---|---|
| **Drill 01** | **`RACE-04`** (Partial hedge-leg fill / WS drop mid-`HedgeFirstBasket`) | `short_qty <= long_hedge_qty` on every tick; `0` naked SPAN spikes; C12 P1 failover emitted. |
| **Drill 02** | **`RACE-05`**, **`RACE-06`** (Wire-in-flight & manual mobile close vs `FLATTEN_ALL` + HTTP `500` + `MARKET` reject) | `0` accidental reverse positions; Bucket 1 Short Options closed strictly before Bucket 3 Long Hedges; C10 `₹0.05` tick-aligned step-limit; `net_qty == 0`. |
| **Drill 03** | **`RACE-02`** & **Law 4** (Duplicate & out-of-order WS + REST fill flood) | `net_qty == 150` exact single booking; `0 Paise` attribution delta; monotonic 11-state FSM (`OrderState::Filled`). |
| **Drill 04** | **`RACE-01`** (HTTP `place_order` TCP reset after broker accepted) | `OrderState::Ambiguous` + 18-char `broker_tag` REST poll; `placed_orders_at_broker == 1` (`0` blind retries). |
| **Drill 05** | **Law 2** & C06 BOCPD (`-5%` flash crash + wiped L5 bid book + lower circuit lock) | BOCPD shock detected `<= 5` ticks; C16 blocks empty L5 openings; `0` phantom fills at empty bid levels or below circuit. |
| **Drill 06** | **`RACE-07`**, **`RACE-08`**, **`RACE-17`** (`SIGSTOP` watchdog + `kill -9` mid-`TFWL` WAL + fail-closed boot) | `tf-watchdog` cancels `5/5` working orders `< 5,000 ms`; WAL replay + recon `< 3,000 ms`; bit-exact BLAKE3 `state_hash`; boots strictly `KILLED_FAIL_CLOSED`. |
| **Drill 07** | **`RACE-11`** & **Law 6** (Tampered 283-byte C18 `PromotionCert` DB row + 1-bit `strategy_ir_hash` drift) | `verify_strict()` rejects tampered cert; `0` orders dispatched; C12 P0 security alert `< 500 ms`. |
| **Drill 08** | **Law 2** & Broker Continuity (All-3-broker blackout `> 15 s` + gap backfill) | C19 auto-trips at `15 s`; `0` orders during blackout; recovered gap ticks strictly `BACKFILL_SYNTH (3)` (`1 > 2 > 3 > 4`). |
| **Drill 09** | **Law 4** & Indian Expiry Traps (`T-1` physical delivery + `15:00 IST` `0.125%` ITM STT) | C03 blocks `T-1` ITM stock option openings; long ITM index option exited `< 15:15 IST`; exact `Paise` STT verified. |
| **Drill 10** | **`RACE-16`** (PostgreSQL `60 s` outage during live ticks & fills) | C09 `< 10 µs` p99 uninterrupted (`0` dropped orders); C08 spills & recovers `20/20` trades `< 10 s` (`0` dupes); C12 `< 2 s` P0 direct-fire; C16 returns `503`. |
| **Drill 11** | **Continuity #1 & #3** (`08:30 IST` Pre-Market DAG `DEGRADED_CONTINUE` on `Fyers(3)` `HTTP 401`) | `2/3` healthy brokers trade before `09:00 IST`; `0` orders leaked to `Fyers(3)`; `09:35 IST` Lane 1 re-auth brings `Fyers(3)` `ONLINE` with `0` engine restart. |
| **Drill 12** | **`RACE-15`**, **`RACE-18`** & **Law 7** (Cross-broker FIFO + split + post-`23 Jul 2024` STCG + paper/STP guard) | `SQLSTATE 23514` blocks both `mode = 'PAPER'` and `is_virtual_netting = TRUE`; `0` contaminated rows; `₹24,000.00` STCG @ `20%`; `0 Paise` diff vs golden CA pack. |
| **Drill 13** | **`RACE-19`** (Concurrent second-host `host_session_locks` + `> 30 s` `StaleBrokerCapital` fail-closed) | Second host halts `KILLED_FAIL_CLOSED: HOST_LOCK_HELD` before opening broker sockets (`0` orders); stale `> 30 s` capital rejects `Opening` with `BlockReason::StaleBrokerCapital`; C12 P0 `< 2 s`. |
| **Drill 14** | **`RACE-20`** (`256 GB` / `<= 125 GB` cap disk emergency prune + C22 position/cert/shadow pinning, `Float16` Gold saturation guard & Tier-B `>180d` snapshot-pin guard) | Emergency prune reclaims `<= 75%` (`<= 93.75 GB`, `<= 60 s`) evicting memo (`2–16 GiB` cap)/cold chunks only; `0` C21 rows touched; `0` `Float16` `Inf`/`NaN` saturation; snapshot-pinned Tier-B `>180d` partitions preserved; `OPEN_POSITION`/`ACTIVE_CERT`/`PAPER_SHADOW` symbols stay `PENDING_DEMOTION` in `TIER_A_FULL_L5`. |
| **Drill 15** | **`RACE-21`**, **`RACE-22`** (Exchange-resident `Disaster SL-L` cancel-before-exit double-exit & partial-fill resize ordering) | `FILLED_RACE` aborts exit (`0` reverse positions); stale resize ack ignored (`sl_qty == abs(net_qty)`); `0` blind `MARKET` orders (`100%` collared `MPP`). |
| **Drill 16** | **Execution Hardening** (SEBI `OTR 35:1` brake, `2.5×` slippage circuit / `3` rejects & v1 `wal_sanitizer`) | `otr_brake_tripped = TRUE` at `>= 35.0` keeping exits open; `slip_circuit_tripped = TRUE` logged to `oms_execution_incident_log`; sanitized fixture replays cleanly. |
| **Drill 17** | **`RACE-23`** (4-lane broker WS segregation, `QUORUM_PEER` failover watermark, `HIST_BACKFILL` storm pause & 4-step reconnect barrier / ISP blackout) | `ARCHIVE_BULK` sheds first (`< 2 µs` `EXEC_HOT` impact); `< 50 ms` failover drops `100%` stale ticks; reconnect barrier audits `Ambiguous` + `Disaster SL-L`. |
| **Drill 18** | **`RACE-24`** & **`ADR-C13-06`** (Closed-loop RL safety gate + `~14 GB/yr` Storage v2) | Unsafe RL candidates hard-blocked (`dr_ope_lcb95_bps > 0`, 5-regime `>= -5%`, `ECE <= 0.04`); `global_n` SQL monotonic check; `DeltaTickDedup`, `>90d` `ATM ± 6` aging & `>180d` `ZSTD(19)` verified. |
| **Drill 19 (`D19`)** | **`ARCH-14`** (CAS window boundary, PCA/T2T/ASM/GSM exclusion & broker auto-square-off preemption) | `0` entries in any CAS/auction/post-close/MCX-pre-open window; `0` PCA/T2T/ASM/GSM entries; hard flat strictly inside `15:05–15:10` (EQ/F&O), `15:00–15:05` (expiry F&O), `22:55–23:00` (MCX); `0` automated `NRML`/`CNC`/`BTST` orders. |
| **Drill 20 (`D20`)** | **`RACE-25`**, **`RACE-26`** (Expiry `+2%` short ELM, zero calendar-spread relief, `08:45 IST` fetch fail, Fyers 3-strike guard & Top-20 reservation) | `+2%` extra ELM + `calendar_relief_paise == 0` on both index & single-stock expiry derivatives; `0` live entries on any failed `08:45 IST` fetch; Fyers `80%` guard (`ban_strike_count == 0`); sequential decreasing-`conviction_bps` reservation (`>= 7_500`, corr `<= 0.65`). |

#### Sandbox Continuity & Performance/Integrity Bounds
- **Hermetic Isolation & Teardown Continuity:** Pre-flight DNS-resolved `LoopbackOnlyEndpoint` check panics (exit `4`) before any socket opens; `Drop` guard + `SIGINT`/`SIGTERM` handler destroys `tf-chaos-<run_id>` Compose volumes, sends `SIGKILL` to `ChaosProcessGroup` PIDs, and unlinks `/tf_kill_watchdog_chaos_<run_id>` SHM (`0` leaked resources); atomic `scorecard.json.tmp -> fsync -> rename` prevents truncated CI reports (`EC-C20-15`).
- **Suite Runtime & Parity Bounds:** Full 20-drill + `500,000`-event 3-mode replay + `10,000`-strike Metal/CPU parity + `20`-cut causality check completes in **`< 180 s`** (`3 min`) with `0%` flake rate across `20` consecutive seeded runs; `0 Paise` replay delta; `MetalBackend` vs `CpuSimdBackend` max abs error `<= 1e-5` (`0` NaN/Inf) on macOS Apple Silicon (`SKIPPED_NON_MACOS` cleanly logged on Linux CI).

---

## 9. ADRs & RFCs

### 9.1 Architecture Decision Records

#### `ADR-C20-01` — Mandatory 20-Drill Chaos Gate (`D01..D20`) Before Any Live Capital Deployment
- **Status:** Accepted (Pending User Review)
- **Context:** Unit tests verify isolated algorithms while real capital losses happen at messy integration boundaries (mid-basket disconnects, HTTP `500` during flatten, hung processes, partial pre-market auth failures, paper-to-tax contamination, concurrent second-host locks or stale broker capital, disk-cap pinning races, `Disaster SL-L` races, `OTR 35:1` loops, WS failover storms, unsafe RL updates, CAS/PCA boundaries, expiry `+2%` short ELM/spread relief removal, `08:45 IST` fetch failures, and Fyers 3-strike rate-limit surges).
- **Decision:** Require `100%` pass (`exit code 0`) across **`20` Drills (`D01..D20`)**, 3-mode determinism, and causality checks before Phase 2 live trading opens and before every subsequent `kernel_version` upgrade.
- **Alternatives Considered:** Manual paper smoke testing only (rejected: cannot systematically reproduce TCP resets, `SIGSTOP`, or mid-basket drops).
- **Consequences:** High confidence before risking `₹1` of real money.

#### `ADR-C20-02` — DNS-Resolved Loopback-Only Hard Guard (`IpAddr::is_loopback()`)
- **Status:** Accepted (Pending User Review)
- **Context:** Misconfigured `.env` files during chaos testing have triggered real broker outages and financial losses across trading firms.
- **Decision:** Enforce `LoopbackOnlyEndpoint::parse_and_resolve()` on every URL dialed by `tf-chaos` (rejecting non-loopback IPs and `https://`/`wss://` with exit code `4`) and ban `tf-chaos` from production service dependency graphs via `arch-tests`.
- **Alternatives Considered:** Environment flag warning only (rejected: human copy-paste error happens).
- **Consequences:** Physically impossible to fire chaos traffic at live brokers.

#### `ADR-C20-03` — Seeded Deterministic Fault Scripts With Full WAL Failure Bundles
- **Status:** Accepted (Pending User Review)
- **Context:** Random non-reproducible chaos failures frustrate debugging and encourage developers to re-run CI until green.
- **Decision:** Seed every drill deterministically from `master_seed`, use `SimulatedClock` wherever OS signals are not under test, and archive the exact WAL + mock transcript on any failure.
- **Alternatives Considered:** Unseeded random monkey testing (rejected: flaky, un-debuggable CI).
- **Consequences:** Every red CI run reproduces identically on a developer laptop in seconds.

### 9.2 Requests for Comments

#### `RFC-C20-01` — Monthly Live-Shadow Operator Fire Drill
- **Problem:** Emergency procedures and out-of-band credentials decay silently when they are only exercised during initial setup.
- **Proposal:** Schedule a `10`-minute monthly off-market `PAPER_SHADOW` exercise where the operator manually pulls Telegram `/kill`, CLI `truefill kill`, and UI `/oob-kill/trip`, then completes the 2-step TOTP re-arm to keep human muscle memory and notification credentials verified.

#### `RFC-C20-02` — Automated Mutation Testing Gate for Safety Crates *(Promoted to v1 Mandatory)*
- **Problem:** High line coverage alone does not prove that boundary comparisons in risk and governance crates catch subtle off-by-one regressions.
- **Specification (v1 Mandatory):** Run nightly `cargo-mutants` over `crates/tf-constraints` (C16) and `crates/tf-governance` (C18/C19) inside Lane 3 off-market compute to prove that mutating any single comparison operator (`<` to `<=`, `&&` to `||`) fails the C20/unit suite.

---

## 10. Verification & Acceptance Criteria

### 10.0 Approved Paper UI References (This Machine, Backup & Storage Health)
| Screen | Preview |
|---|---|
| `12-1` This Machine — Single-Host Storage & Health | ![12-1 This Machine Full Page](../design/paper/screens/12-this-machine-and-backup/12-1-this-machine-full-page-single-host-storage.png) |
| `12-2` This Machine — Backup & Warning Edge Cases | ![12-2 This Machine Warnings](../design/paper/screens/12-this-machine-and-backup/12-2-this-machine-edge-cases-backup-warnings.png) |
| `12-3` This Machine — Empty / Loading / Error | ![12-3 This Machine Empty](../design/paper/screens/12-this-machine-and-backup/12-3-this-machine-empty-first-time-loading-error.png) |
| `12-4` This Machine — Popups / Drawers / Interactions | ![12-4 This Machine Drawers](../design/paper/screens/12-this-machine-and-backup/12-4-this-machine-popups-drawers-interactions.png) |

### 10.1 Unit & Property Tests
- [ ] `LoopbackOnlyEndpoint` unit tests confirm `http://127.0.0.1:19101` and `ws://[::1]:19102` succeed, while `https://api.kite.trade:443`, `http://1.1.1.1:80`, `http://10.0.0.5:8080`, and non-loopback hostnames panic cleanly with `LOOPBACK_GUARD_VIOLATION`.
- [ ] `MockBrokerScenario` serializer/deserializer round-trip tests pass for all 20 drill scripts (`D01..D20`) with `0` schema mismatches.
- [ ] `arch-tests` verifies `tf-chaos` appears in `0` production service binaries (`trading-engine`, `market-ingestor`, `api-gateway`, `event-worker`, `research-worker`).

### 10.2 Integration & Contract Tests
- [ ] All `20/20` drills (`D01..D20`) execute end-to-end against ephemeral `compose.test.yaml` and produce exit code `0` with valid JSON schema-checked `scorecard.json`.
- [ ] Negative CI exit-code tests deliberately break (a) Drill 04 assertion -> exit `1`; (b) injected `1 Paise` determinism skew -> exit `2`; (c) unreachable Postgres port -> exit `3`; (d) non-loopback URL -> exit `4`; (e) `1 s` forced timeout -> exit `5`.
- [ ] Teardown test sends `SIGINT` mid-run and verifies `0` orphan Docker containers or POSIX SHM files remain.

### 10.3 Benchmarks & Performance Gates
- [ ] Full `20`-drill + `500,000`-event determinism + causality suite completes in `< 180 seconds` on Apple Silicon M-series host.
- [ ] Drill 10 verifies C09 hot-path tick latency remains `< 10 µs` p99 even throughout the `60`-second Postgres outage.

### 10.4 Chaos & Fault-Injection Gates
- [ ] `20` consecutive runs of `tf-chaos-runner --all --seed 20261227` achieve `20/20` green passes (`0%` flake rate) and identical `state_hash` values across every run.
- [ ] macOS Apple Silicon gate verifies `MetalBackend` vs `CpuSimdBackend` max absolute error `<= 1e-5` across `10,000` Black-76 option-chain strikes with `0` `NaN`/`Inf` values.

### 10.5 Component Definition of Done (DoD)
Aligned to the 8 mandatory gates in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) §5:
- [ ] **Gate 1 (Spec Parity):** All 20 Chaos Drills (`D01..D20`), 3 loopback mock brokers (`BrokerId 1..3`), `LoopbackOnlyEndpoint` exit-code-4 guard, `scorecard.json` schema, CI exit codes `0..5`, `chaos_scorecards` DDL (`m0020`), `m0024` pre-market/short/Top-20/rate-limit tables, `26` races (`RACE-01..RACE-26`), `14` `ARCH-*` rules, v1 `cargo-mutants` & `wal_sanitizer`, and canonical NATS/Valkey/OpenBao test paths match this spec 1:1.
- [ ] **Gate 2 (Code Hygiene):** `cargo fmt --all -- --check` green; `0` `unsafe` blocks (`#![forbid(unsafe_code)]`); library paths return typed `ChaosError` (`thiserror 2.0`) with structured `tracing` spans; deterministic `Drop` teardown leaves `0` orphan containers, PIDs, or SHM segments.
- [ ] **Gate 3 (Static, Arch & Deny Gates):** `make check` (`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p arch-tests` passing `ARCH-02`, **`ARCH-03` prod-binary ban**, `ARCH-06`, `ARCH-07`, `ARCH-12`, `ARCH-13`, and `cargo deny check`) passes on both macOS ARM64 and Linux CI.
- [ ] **Gate 4 (Unit & Property Proofs):** `LoopbackOnlyEndpoint` negative tests (`https://`, public IPs, DNS aliases -> exit `4`), `MockBrokerScenario` round-trip tests for all 20 drills, and `20`-cutoff prefix-truncation causality checks pass `100%`.
- [ ] **Gate 5 (Real-Infra Integration):** `make check-migrations` (`m0020` `up -> down -> up` + 4-role SQL isolation) and all 5 negative CI exit-code tests (`1`, `2`, `3`, `4`, `5`) pass against real ephemeral `compose.test.yaml` (PG17, Valkey 8, NATS JetStream, OpenBao).
- [ ] **Gate 6 (Benchmarks & Parity SLAs):** Full `20`-drill + `500,000`-event 3-mode determinism suite runs `< 180 s`; Drill 10 proves C09 `< 10 µs` p99 during `60 s` PG outage; `make parity` proves `0 Paise` WAL/tax diff and Metal/CPU error `<= 1e-5` (`0` NaN/Inf).
- [ ] **Gate 7 (Docs & OpenAPI Contracts):** `make contracts` (`api-gateway --dump-openapi` + `ui/src/api/schema.d.ts`) produces `0` diff for read-only `GET /api/v1/chaos/scorecards` with zero fault-injection endpoints exposed over HTTP.
- [ ] **Gate 8 (Solo-Ops & Release Readiness):** `20/20` consecutive seeded runs of `make chaos` (`tf-chaos-runner --all --seed 20261227`) exit `0` with `0%` flake rate; forensic WAL + mock JSONL failure bundler verified; `make release-gate` is green before Phase 2–4 live capital approval.

---

## 11. Traversal

- **Previous:** [C19 — Fail-Safe Kill Switch](C19_failsafe_kill_switch.md) | **Next:** [C21 — Indian ITR Tax & Accounting](C21_indian_itr_tax_accounting.md)
- **Deep Sub-Specs Verified:** [SUB-C15-C20 — Apple Silicon Metal/AMX Compute & Chaos Drills](subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) | [C01/C13 Segregated WS Lanes & Storage v2](subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md) | [C02/C05/C17 Execution Hardening & Closed-Loop RL](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) | [SUB-C09 — Kernel WAL & Replay Spec](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) | [SUB-C18-C19 — Governance Crypto & Flatten Protocol](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) | [SUB-C21 — Indian ITR FIFO, 112A & CA Pack Spec](subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)
- **Implementation Plan:** [P2 — C20 Chaos Harness (`tf-p2-f8..f9`, 20 Drills `D01..D20`)](../implementation_plan/phase2/P2_f8_f9_c20_chaos_12_drills.md) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [API & Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md) | [Async Eventing & Jobs](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [Coding Practices](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Perf & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Connected:** [C01 Brokers](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C06 Regime](C06_market_regime_engine.md) | [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C15 Compute](C15_apple_silicon_compute_engine.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](C19_failsafe_kill_switch.md) | [C21 Tax](C21_indian_itr_tax_accounting.md) | [C23 Data Analytics](C23_data_analytics_and_readiness.md)
