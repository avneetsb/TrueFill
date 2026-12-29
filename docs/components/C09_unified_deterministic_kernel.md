# C09 — Unified Deterministic Event Loop & State Machine Kernel

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C09` |
| **Build Phase** | Phase 2 |
| **Primary Crates** | `crates/tf-kernel`, `crates/arch-tests` (`syn 2.0` compile-time determinism & safety fitness suite) |
| **Helper Modules** | `tf_kernel::step` (`pipeline`), `tf_kernel::event`, `tf_kernel::command`, `tf_kernel::state` (`state_hash` BLAKE3), `tf_kernel::rng` (`prng`, 4-stream `ChaCha8Rng`), `tf_kernel::wal` (`TFWL` CRC32C), `tf_kernel::checkpoint`, `tf_kernel::replay`, `tf_kernel::recon` |
| **Service Binary (`tf-*`)** | `tf-trading-engine` (Live/Paper pinned P-Core shell), `tf-research-worker` (parallel `rayon` Backtest/Train/Optimize shards), `tf-cli` (`truefill replay verify\|counterfactual\|bisect`) |
| **Docker / macOS `launchd`** | macOS `launchd`: `com.truefill.trading-engine` (`Interactive` / `QOS_CLASS_USER_INTERACTIVE = 0x21` P-Core), `com.truefill.research-worker` (`Background` / `QOS_CLASS_UTILITY = 0x11` E-Core + Metal), paired with `com.truefill.watchdog` (`/tf_kill_watchdog_v1`) \| Docker: `truefill-api-gateway`, `truefill-db`, `truefill-redis` (`truefill-redis-safety` / `truefill-redis-cache`), `truefill-nats` (`TF_KERNEL_WAL` `DiscardNew`), `truefill-prometheus`, `truefill-tempo` |
| **SeaORM Migration ID(s)** | [`m0013_tf_c09_kernel_and_c19_kill_switch.rs`](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`crates/app-migrations/src/`, creating `kernel_wal_segments`, `kernel_checkpoints`, `kernel_reconciliation_runs` alongside C19's 3 kill-switch tables) + `m0024_tf_premarket_risk_mis_short_top20_and_ratelimits.rs` (`premarket_broker_risk_plans`, `short_margin_audit_logs`, `broker_conviction_rankings`, `rate_limit_simulation_profiles`, `rate_limit_audit_snapshots`; `18` migrations `m0007..m0024`, `120` unique tables) |
| **Lint Policy** | `[lints] workspace = true` (`#![forbid(unsafe_code)]`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `await_holding_lock = "deny"`, `exit = "deny"`, `dbg_macro = "deny"`, `float_cmp = "deny"`; `ARCH-01` bans ambient clocks/RNG/`HashMap`/I/O; `ARCH-02` restricts `unsafe` exclusively to `tf-sys-apple` & `tf-shm`; `ARCH-08` enforces mandatory 5-arg `Kernel::new`) |
| **Profitability Pillar** | Primary: **(B) Execution, Cost & Tax Leakage Reduction** \| Secondary: **(C) Capital Survival & Tail Protection** ([Solo PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Deep Recursive Sub-Spec** | [C09 Sub-Spec — Kernel WAL Wire Format, SPSC Memory Proofs & Deterministic Replay](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) \| [C03/C16 Pre-Market Risk, MIS Short Margins & Top-20 Allocator](subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) |
| **Implementation Plan & Beads** | [P2 — C09 Kernel / C18 Certs / C19 Kill](../implementation_plan/phase2/P2_f4_c09_deterministic_kernel.md) (`tf-p2-f4`) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Scaffold Reuse** | `NATS JetStream` (`TF_KERNEL_WAL` `DiscardNew`), `Parquet` (Replay WAL archive), `SpscRing128` (`rtrb 0.3.1` + `#[repr(C, align(128))]` in `tf-compute`), `PostgreSQL 17`, `Valkey 8.1`, `app-config::bootstrap_service_config` (`S3`), `app-http::shutdown_signal` (`S3`), `app-migrations`, `app-pools` (`DB_POOL_MAX_CONNECTIONS=8`, `S5`), `app-events`, `app-telemetry`, `crates/arch-tests` |
| **Upstream Deps** | [C01 Market Data](C01_broker_gateway_market_data.md), [C02 OMS](C02_oms_l5_simulator.md), [C03 RMS](C03_indian_rms_span_charges.md), [C04 Strategy IR](C04_automated_strategy_discovery.md), [C05 ML](C05_strategy_ml_runtime_management.md), [C06 Regime](C06_market_regime_engine.md), [C07 Position Mgmt](C07_position_management.md), [C10 Market Rules](C10_bitemporal_market_rules_ledger.md), [C16 Constraints](C16_user_constraints_policy_engine.md), [C18 Certs](C18_lifecycle_broker_approval_gates.md), [C19 Latch](C19_failsafe_kill_switch.md) |
| **Downstream Users** | [C08 Decision Ledger](C08_decision_ledger_post_exit_rl.md), [C12 Alerts](C12_notification_alerting_engine.md), [C14 Registry](C14_permutation_search_registry.md), [C20 Chaos Harness](C20_chaos_verification_harness.md), [UI Command Center](UI_operator_command_center.md) |

---

## 1. PRD

### 1.1 Plain-English Problem Statement
The most expensive bug in algorithmic trading is **research-to-live drift**. Most trading stacks run backtests in Python, train ML models in notebooks, simulate paper trades in one async script, and execute live orders in another microservice. Subtle differences in event timing, rounding, random number seeds, `HashMap` iteration order, or async lock races cause strategies that earn money in backtests to lose money live — and make post-incident bugs impossible to reproduce.

**C09 is the architectural crown jewel of TrueFill.** It guarantees by construction — and enforces at compile time via automated `syn` AST tests — that **Backtest, Model Training / RL Recording, Optimization, Paper Trading, and Live Trading all execute the exact same single pure Rust transition function**:
`step(&mut KernelState, KernelEvent) -> SmallVec<[KernelCommand; 8]>`
Zero ambient clocks, zero OS randomness, zero hidden I/O, and zero async locks exist inside `tf-kernel`. Every live input event is written to a checksummed [WAL](../GLOSSARY.md) before `step()` runs, so any live trading day can be replayed offline to produce the **exact same orders, positions, PnL to the paisa, and Blake3 state hash**.

### 1.2 User Personas, Stories & Acceptance Outcomes
| Persona | User Story | Explicit Acceptance Outcome |
|---|---|---|
| **Quant Researcher** | I want mathematical proof that replaying a recorded live day offline reproduces the exact live orders and rupee PnL down to the last paisa. | Replaying a 5M-event live WAL 10 times produces bit-identical final Blake3 `state_hash`, exact order stream, and `0 paise` PnL discrepancy. |
| **ML / RL Engineer** | I want training features, Triple-Barrier labels, and `(s, a, r, s')` trajectories emitted from the exact same code path that runs live. | Train/serve feature skew equals `0.0`; live async ML timeouts (`5 ms`) record deterministic `MlTimeout` events into the WAL for exact replay. |
| **Live Trader** | I want sub-10µs jitter-free decision latency on Apple Silicon P-cores and sub-3-second crash recovery if my machine loses power mid-trade. | Hot-path `step()` runs `< 10 µs` p99.9; `kill -9` recovery loads checkpoint + replays full-day WAL + reconciles C01 broker books in `< 3 seconds`. |
| **Systems Maintainer** | I want CI to block any pull request that accidentally introduces `SystemTime::now()`, `HashMap`, or `tokio` inside `tf-kernel`. | `crates/arch-tests` (`syn` AST walker) fails CI immediately on any forbidden API inside pure domain crates. |

### 1.3 Success KPIs
| KPI | Measurement Method | Target |
|---|---|---|
| Determinism & Replay Parity | Bit-exact Blake3 `state_hash` match across 10 replays of 5M-event WAL | `100%` (`0` divergences) |
| Hot-Path `step()` Latency | Criterion p99.9 latency (excluding network/ML HTTP) | `< 10 µs` |
| Single-Core Replay Throughput | Criterion benchmark on one Apple Silicon P-core | `>= 1,000,000` events/sec |
| Live Crash Recovery Time | Checkpoint load + 1 full trading day WAL replay + C01 REST recon | `< 3.0 seconds` |
| Nondeterminism Static Guard | Forbidden API occurrences inside pure kernel crate graph | `0` (CI hard fail) |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
C09 directly delivers the zero-drift engineering guarantee of [Pillar 1 — Solo Profitability Mission](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), turning one compiled codebase into reproducible live edge while keeping solo operational overhead at **`<= 15 min/day`** (and weekend governance `<= 60 min/week`):

| Profitability & Solo-Ops Lever | Quantified Compounding / Risk-of-Ruin Impact | Solo-Maintainer Automation Guarantee (`<= 15 min/day`) |
|---|---|---|
| **Zero Backtest-to-Live Implementation Drift** | Eliminates the `0.3–1.2` Sharpe decay caused by Python-research vs Rust-live rewrites, `HashMap` ordering variance, or ambient clock drift (`0 paise` delta across `10×` 5M-event WAL replays; `0.0` ML train/serve skew). | One single `step()` binary runs Backtest, Train/RL, Optimize, Paper, and Live; `crates/arch-tests` (`ARCH-01`, `ARCH-08`) blocks nondeterministic PRs automatically in CI. |
| **Millisecond-Class Crash Recovery (`< 3.0 s`)** | Cuts unplanned live-session blind time from `10–30 minutes` of manual restart debugging down to **`< 3.0 s`** (checkpoint load + `TFWL` CRC32C WAL replay + C01 REST recon) while booting strictly fail-closed (`HaltedKilled` / `HaltedMismatch`) on any broker discrepancy. | `com.truefill.trading-engine` auto-recovers checkpoint + `4`-stream `ChaCha8Rng` `word_pos` + C01 positions and writes `kernel_reconciliation_runs` automatically. |
| **Sub-36.21 µs Jitter-Free P-Core Dispatch** | Keeps local tick-to-order processing to **`< 1.06 ms`** end-to-end (`< 36.21 µs` pure Cluster 2B core, `< 2.7%` of a `40 ms` broker RTT) even during `250,000 ticks/s` expiry bursts (`16 MiB` `inbound_events` absorbs `262.14 ms` stall with `0` drops). | Isolated `outbound_exec` (`4_096` slots) ensures DB pauses or Prometheus stalls never delay live stop-losses or hedges. |
| **`< 10 s` Automated Divergence Root-Causing** | Saves hours of solo debugging whenever a refactor or candidate ML model shifts live PnL (`tf-cli replay bisect` pinpoints the exact offending `seq_id` and `BTreeMap` field across `5,000,000` events in `<= 9` binary-search steps). | Replaces manual log archaeology with one CLI command (`truefill replay bisect --wal <file>`) during the `<= 60 min/week` governance window. |

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C09-*`)

- **`FR-C09-01` — Pure Functional Core & Exact 10-Stage Pipeline Execution Order:**
  - *Signature:* `pub fn step(state: &mut KernelState, event: KernelEvent) -> SmallVec<[KernelCommand; 8]>`
  - *Canonical Pipeline Order (immutable across all 5 execution modes):*
    `C19 (<10 ns) -> C10 -> C02(In) -> C04 -> C06 -> C05 -> C07 -> C16 (<5 µs) -> C03 (<20 µs) -> C18 (<200 ns) -> C02(Out) -> C08`
  - *Exact Deterministic Execution Steps inside `step()` (never reordered):*
    1. **Clock & Sequence Guard:** Verify `event.ts_ns >= state.clock_ns` (late out-of-order ticks clamp or drop per `kernel.late_tick_policy`); set `state.clock_ns = event.ts_ns`; increment `state.seq_processed += 1`.
    2. **Stage 1 — `C19` Kill Switch Latch (`crates/tf-governance`):** Check Cache Line 0 (`128 B` kill bitmap `AtomicU64`) of the lock-free 384-byte (`3 × 128 B` cache-line-aligned, `#[repr(C, align(128))]`) `WatchdogShmRegion` (`< 10 ns` clear path) and `state.kill_state` FIRST. Apply `KillLatch` transitions immediately. If `Global` is `CANCEL_ALL`/`FLATTEN_ALL`, skip signal modules (Stages 4–8) and process only state-bookkeeping (`Fill`, `OrderAckReject`, `RulesSpanUpdate`) and `OrderIntent::EmergencyFlatten` unwind commands.
    3. **Stage 2 — `C10` Bi-Temporal Rules (`crates/tf-rules`):** Apply `RulesSpanUpdate` immutable `Arc<RulesSnapshot>` updates; update exchange session phase (`PRE_OPEN`, `CONTINUOUS`, `CLOSE_AUCTION`, `POST_CLOSE`, `HOLIDAY`).
    4. **Stage 3 — `C02(In)` OMS Inbound State Updates (`crates/tf-oms`):** Apply `Fill`, `OrderAckReject`, `OperatorApproval`, or `SimRttArrival` FIRST so open positions, working orders, and reserved margins are 100% current before evaluating new signals.
    5. **Stage 4 — `C04` Strategy IR & Causal Features (`crates/tf-strategy`):** On `TickL5` or `BarClose`, update strictly causal incremental features (L5 OBI, VWAP, Black-76 IV/Greeks) and evaluate active Strategy IR ASTs to produce raw `SignalIntent`s.
    6. **Stage 5 — `C06` Market Regime Engine (`crates/tf-regime`):** Update HMM/BOCPD/GEX regime state; apply `(Strategy × Regime)` affinity multiplier and hysteresis filter (`ALLOW | SCALE | SUPPRESS`).
    7. **Stage 6 — `C05` Strategy ML Runtime (`crates/tf-ml` & `services/ml-service`):** For compiled in-process `forust-ml` `FlatTreeNode` binary GBDT/quantile/hazard models (`crates/tf-ml`, `< 250 µs`, `0` heap allocs), score synchronously across Backtest, Paper, and Live; for remote `services/ml-service` (`candle-metal` safetensors CQL/neural Metal GPU) calls in Live mode, emit `KernelCommand::RequestMlInference` with hard deadline `clock_ns + 5_000_000 ns` (`5_000 µs` = `5 ms`) and park intent in `state.pending_ml` until `KernelEvent::Timer(MlResponse | MlTimeout)` arrives from WAL (on `MlTimeout`, apply safe C04 base-rule fallback).
    8. **Stage 7 — `C07` Position Management (`crates/tf-position`):** Apply house-money pyramiding, scale-out runners, option leg rolling, or delta rebalancing to build concrete `OrderPlan`s tagged with canonical `OrderIntent::{Opening, ScaleIn, RiskReducing, EmergencyFlatten}`.
    9. **Stage 8 — `C16` User Constraints (`crates/tf-constraints`):** Evaluate pre-compiled `Strictest-Wins` operator rules (`< 5 µs`): capital caps, daily/weekly/monthly drawdown, loss-streak cool-offs, time-of-day windows, L5 spread/depth, and autonomy notional cutoffs (`OrderIntent::RiskReducing` and `EmergencyFlatten` exempt from entry throttles).
    10. **Stage 9 — `C03` Indian RMS & SPAN (`crates/tf-rms`):** Evaluate 5-level hard gate (`< 20 µs`): MWPL ban, physical delivery ramp, fat-finger collar, incremental 16-scenario SPAN + Exposure + SEBI 50:50 collateral + `7×3` Black-76 stress matrix.
    11. **Stage 10 — `C18` Certificates (`< 200 ns`) -> `C02(Out)` OMS Dispatch -> `C08` Decision Ledger:** Verify pre-validated 283-byte Ed25519 hash-pinned `PromotionCert` (`strategy_ir_hash`, `ml_model_hash`, `position_mgmt_hash`, `kernel_version`) in `CertCache` (`Live` mode), run C02 STP/Smart/Split/Hedge-First dispatch (`< 5 µs`), emit `SubmitOrder`/`CancelOrder`, push `PersistLedger` to C08 (`< 1 µs` SPSC), and update rolling Blake3 `state_hash`.

- **`FR-C09-02` — Exact `KernelEvent` Priority Classes (`0..7`) & Deterministic Tie-Break Comparator:**
  - Every `KernelEvent` maps to an exact integer priority `0..7` (lower number = processed FIRST when timestamps tie):
    - **`0` — `KillLatch`:** C19 kill switch armed, tripped, or re-armed.
    - **`1` — `Fill`:** Broker or simulator execution fill (always updates positions before new signals).
    - **`2` — `OrderAckReject`:** Broker/sim `Ack`, `BrokerReject`, `CancelAck`, `ModifyAck`, `ModifyReject`, `Expire`, or `AmbiguousResolved`.
    - **`3` — `CertPolicyUpdate`:** C18 Promotion Certificate update/revocation, C16 User Constraint edit, or operator Action Center approval/reject.
    - **`4` — `RulesSpanUpdate`:** C10 rules/ban/session-phase update, C03 intraday SPAN hot-reload, or C01 broker margin sync snapshot.
    - **`5` — `Timer`:** Deterministic timers — `SimRttArrival`, `SplitSlicePace`, `ApprovalTimeout`, `CoolOffExpired`, `MlResponse`, `MlTimeout`, `PeakMarginSnapshot`, `ExpirySttScan`.
    - **`6` — `TickL5`:** Consolidated `TickL5` (`#[repr(C, align(128))]`) with `Provenance` (`LIVE_REAL=1`, `HIST_REAL=2`, `BACKFILL_SYNTH=3`, `FULL_SYNTH=4`).
    - **`7` — `BarClose`:** Synthesized `1m/5m/15m/1d` OHLCV bar close event.
  - **Strict Total Tie-Break Comparator:** **`(ts_ns, priority, seq_id)`** (`i64`, `u8`, `u64`). Because `seq_id` is strictly monotonic per shard, no two distinct events can ever tie or reorder across machines.

- **`FR-C09-03` — Seeded Deterministic PRNG (`ChaCha8Rng`):**
  - *Derivation:* At kernel init, compute `seed_bytes: [u8; 32] = blake3::hash(&[run_id.as_bytes(), &user_seed.to_le_bytes()].concat()).into()`. Instantiate independent sub-streams via `ChaCha8Rng::from_seed(seed_bytes)` with fixed `set_stream(domain_id)`:
    - Stream `0`: `rng_sim_rtt` (L5 simulator RTT sampling)
    - Stream `1`: `rng_sim_queue` (optional stochastic passive queue draws)
    - Stream `2`: `rng_rms_peak` (SEBI 4-snapshot intraday peak-margin timestamps)
    - Stream `3`: `rng_strategy` (any randomized strategy tie-breaker)
  - *Checkpoint Continuity:* Persist `get_word_pos() -> u128` for all 4 streams inside every checkpoint so crash recovery produces identical random numbers.

- **`FR-C09-04` — Five Execution Modes Over One Exact Compiled Kernel:**
  1. **Backtest Shell:** Memory-mapped C13 Parquet/Arrow stream + `SimulatedClock` + C02 `L5MatchingSimulator` + `InMemoryStore`.
  2. **Model Training & RL Record Shell:** Same as Backtest, capturing point-in-time C04 features, C05 Triple-Barrier labels, and C08 `(s, a, r, s')` trajectories.
  3. **Optimization & Discovery Shell (`rayon`):** Spawns `N` independent `KernelState` shards across CPU cores reading one zero-copy shared Arrow buffer.
  4. **Paper (Analyzer) Shell:** Live `tf.ticks.l5.*` via NATS + `WallClock` + `L5MatchingSimulator` + isolated Postgres `mode='PAPER'` ledger + WAL.
  5. **Live Shell (P-Core):** Live `tf.ticks.l5.*` + `WallClock` + C01 `LiveBrokerRouter` + **Binary WAL + NATS JetStream mirror** + C19 Watchdog heartbeat.

- **`FR-C09-05` — Checksummed Binary WAL Frame Format & Rolling Blake3 `state_hash`:**
  - *Exact Binary WAL Frame Layout (little-endian):*
    - Bytes `0..4`: `magic: [u8; 4]` = `b"TFWL"` (`0x54, 0x46, 0x57, 0x4C`)
    - Bytes `4..8`: `frame_len: u32` (byte length of `payload`; hard max `16_777_216` bytes)
    - Bytes `8..16`: `seq_id: u64` (strictly monotonic event sequence)
    - Bytes `16..24`: `ts_ns: i64` (UTC nanoseconds)
    - Bytes `24..28`: `crc32c: u32` (hardware Castagnoli CRC32C over bytes `[4..24] || flags || payload || optional_state_hash`)
    - Bytes `28..30`: `flags: u16` (bits `0..7` = format version `1`, bit `8` = `HAS_STATE_HASH`, bit `9` = `ZSTD_PAYLOAD`)
    - Bytes `30..(30 + frame_len)`: `payload: [u8; frame_len]` (canonical `postcard` bytes of `KernelEvent`)
    - Optional 32-byte footer (present whenever `seq_id % kernel.wal.hash_checkpoint_every_n == 0` [default `N = 10_000`], AND on every `Fill` or `KillLatch` event): `state_hash_checkpoint: [u8; 32]` (Blake3 digest).
  - *Rolling & Full Canonical `state_hash` Construction:*
    - Every `step()` updates rolling hash: `rolling_hash = blake3(rolling_hash || seq_id_le || ts_ns_le || event_blake3 || cmds_blake3)`.
    - **WAL Coverage for `Disaster SL-L`, WS Lane Failover Tag & Zero-Divergence Guarantee:** Every `KernelEvent::OrderAckReject` and `KernelCommand` affecting an exchange-resident `Disaster SL-L` (`ATTACH_PENDING`, `ACTIVE`, `MODIFY_PENDING`, `CANCEL_PENDING_BEFORE_EXIT`, `FILLED_RACE`, `CONFIRMED_DEAD` with monotonic `sl_resize_seq` — **`RACE-21` / `RACE-22`**) and every `TickL5` / failover event carrying the active broker lane tag (`EXEC_HOT` vs `QUORUM_PEER` + `monotonic_lane_epoch` — **`RACE-23`**) is written sequentially into the `TFWL` binary WAL *before* `step()` executes. Coupled with **`RACE-24`** (monotonic RL policy/manifest hash verification prior to `CertPolicyUpdate`), offline WAL replay reproduces **100% zero-divergence** `Disaster SL-L` state, failover decisions, and `state_hash` (`0 paise` delta).
    - Every `N` events (`10_000`) and on checkpoints, compute full canonical Blake3 hash over deterministic `BTreeMap`-ordered `KernelState` (`domain_tag || kernel_version || clock_ns || seq_processed || kill_state || rng_positions || oms_orders || oms_vpos || rms_state || strategy_state || regime_state || certs || c16_state`). Replay metadata embeds the [C22](C22_autonomous_instrument_screener.md) `ActiveUniverseSnapshot` hash (`active_universe_snapshot_hash`) cleanly so every backtest/paper/live run pins the exact screened Tier A/B universe.
    - **Startup Pre-Flight (`host_session_locks` — `m0021_tf_c22_screener_and_host_runtime.rs`):** Before opening broker sockets or unlatching live execution, `trading-engine` runs `host_probe` (single-host auto-detection working on M2 Air, M4 Pro, M5 Max, or any unknown cloud Linux/macOS VM) and acquires/validates the exclusive PostgreSQL/Valkey **`host_session_locks`** row; an accidental concurrent second-host lock or stale lock epoch halts immediately as **`KILLED_FAIL_CLOSED: HOST_LOCK_HELD`**.

- **`FR-C09-06` — 128-Byte-Aligned SPSC Ring Buffer Bridge & Dedicated P-Core Loop:**
  - Isolate the synchronous kernel thread on an Apple Silicon **Performance Core** (`QOS_CLASS_USER_INTERACTIVE`, or Linux `sched_setaffinity`) communicating with async Tokio I/O workers strictly through **4 bounded 128-byte cache-line-aligned SPSC ring buffers** (matching Apple Silicon's 128B L1/L2 cache line to prevent false sharing):
    1. `inbound_events` (`65_536` slots): Tokio I/O -> Kernel.
    2. `outbound_exec` (`4_096` slots): Kernel -> C01 Broker Execution (critical `Submit/Modify/Cancel/Kill` lane — NEVER blocked by DB/UI lag!).
    3. `outbound_persist` (`32_768` slots): Kernel -> Postgres/C08/C12 Alerts.
    4. `outbound_metrics` (`16_384` slots): Kernel -> Prometheus (lossy drop-oldest under backpressure).
  - Bump POSIX shared-memory `/tf_kill_watchdog_v1` (384-byte `3 × 128 B` cache-line-aligned `WatchdogShmRegion`, `#[repr(C, align(128))]`: Cache Line 0 = 128B kill bitmap, Line 1 = 128B heartbeat, Line 2 = 128B watchdog status) Line 1 `EngineHeartbeatBlock.heartbeat_seq` and `last_ts_ns` (`CLOCK_MONOTONIC`) on every loop iteration (`<= 10 ms` max idle sleep during quiet seconds; `watchdog_timeout_ms = 3_000`; writes `SHUTDOWN_CLEAN = 3` sentinel on graceful post-close exit).

- **`FR-C09-07` — Live ML Timeout (`5_000 µs` / `5 ms`) Deterministic WAL Recording:**
  - In-process compiled `forust-ml` `FlatTreeNode` binary GBDT/quantile/hazard models (`crates/tf-ml`, `< 250 µs`) execute synchronously inside `step()` across all modes. When Live mode invokes out-of-process `services/ml-service` (`candle-metal` safetensors CQL/neural Metal GPU models), the outer shell enforces a strict `5_000 µs` (`5 ms`, matching `c05.runtime.inference_timeout_us = 5_000`) timeout and writes the exact outcome — either `KernelEvent::Timer(TimerEvent::MlResponse)` (within `5_000 µs`) or `KernelEvent::Timer(TimerEvent::MlTimeout)` (at `5_000 µs`) — into the binary `TFWL` WAL *before* feeding it back into `step()`. Late responses arriving after `MlTimeout` are deterministically dropped (`req_id` already removed from `state.pending_ml`). Offline WAL replay therefore sees the **exact same ML prediction or timeout fallback**!

- **`FR-C09-08` — Compile-Time `syn` AST Forbidden-API Enforcement (`crates/arch-tests`):**
  - Automatically parse every `.rs` file inside `tf-kernel`, `tf-oms`, `tf-rms`, `tf-strategy`, `tf-position`, `tf-regime`, `tf-constraints`, and pure modules of `tf-governance` using `syn::visit::Visit` in CI.
  - **Hard-Forbidden Symbols/Paths:** `SystemTime`, `Instant`, `Utc::now`, `Local::now`, `thread_rng`, `rand::random`, `getrandom`, `fastrand`, `HashMap`, `HashSet`, `std::net`, `std::fs`, `std::env`, `std::process`, `tokio`, `reqwest`, `sqlx`, `async_nats`, `redis`. Any match fails `cargo test -p arch-tests` immediately.

### 2.2 Non-Functional Requirements & SLA Table (`NFR-C09-*`)
| ID | Metric | Target SLA | Measurement / Gate |
|---|---|---|---|
| `NFR-C09-01` | Hot-path `step()` latency (all 10 modules) | `< 10 µs` p99.9 | Criterion benchmark |
| `NFR-C09-02` | Single-core replay throughput | `>= 1,000,000` events/sec | Criterion on 5M-event WAL |
| `NFR-C09-03` | Determinism parity across repeated runs | `100%` identical Blake3 `state_hash` | 10-run replay determinism gate |
| `NFR-C09-04` | Crash recovery (checkpoint + 1 day WAL + C01 recon) | `< 3.0 seconds` | C20 `kill -9` chaos drill |
| `NFR-C09-05` | Heap allocations per `TickL5` inside `step()` | `0` allocations (`SmallVec<[KernelCommand; 8]>`) | `dhat` allocation test |
| `NFR-C09-06` | C19 Watchdog heartbeat cadence during quiet periods | `<= 10 ms` interval | Watchdog IPC monitor |
| `NFR-C09-07` | Live ML remote inference deadline | `5 ms` hard timeout (`<= 5_000 µs`) | Deterministic `MlTimeout` test |

### 2.3 Configuration & Tuning Reference
| Exact Key Name | Type | Default | Unit | Valid Range | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `kernel.shard_id` | `u8` | `0` | shard idx | `[0..99]` | Embedded into C02 `client_order_id` `shard_2`; startup fails if `> 99`. |
| `kernel.wal.hash_checkpoint_every_n` | `u64` | `10_000` | events | `[100..1_000_000]` | Writes full canonical Blake3 `state_hash` footer every `N` events (plus every Fill/Kill). |
| `kernel.wal.snapshot_interval_secs` | `u64` | `300` | secs | `[30..3600]` | Emits `PersistWalCheckpoint` every `5 min` so crash replay stays `< 3s`. |
| `kernel.wal.fsync_mode` | `enum` | `SYNC_CRITICAL` | enum | `SYNC_EVERY_FRAME\|SYNC_CRITICAL\|GROUP_COMMIT_1MS` | `SYNC_CRITICAL` calls `fdatasync` synchronously on `KillLatch`, `Fill`, `OrderAckReject`, and order dispatches; group-commits `TickL5` every `1 ms`. |
| `kernel.wal.max_frame_bytes` | `u32` | `16_777_216` | bytes (`16 MiB`) | `[65_536..67_108_864]` | Rejects corrupt/oversized WAL frames during replay. |
| `kernel.ring.inbound_capacity` | `usize` | `65_536` | slots | `[1024..1_048_576]` (pow2) | Must be power of 2; startup fails otherwise. |
| `kernel.ring.outbound_exec_capacity` | `usize` | `4_096` | slots | `[256..65_536]` (pow2) | Dedicated critical execution ring; `>= 80%` fill triggers C12 P1 backpressure alert. |
| `kernel.ring.outbound_persist_capacity` | `usize` | `32_768` | slots | `[1024..262_144]` (pow2) | `>= 85%` fill triggers C12 P1 alert; never stalls `outbound_exec`. |
| `kernel.ring.outbound_metrics_capacity` | `usize` | `16_384` | slots | `[1024..131_072]` (pow2) | Drop-oldest policy when full; increments `tf_kernel_metrics_dropped_total`. |
| `kernel.ml.live_timeout_us` | `u64` | `5_000` | µs (`5 ms`) | `[1_000..50_000]` | Hard ceiling before shell injects deterministic `MlTimeout` into WAL. |
| `kernel.late_tick_policy` | `enum` | `CLAMP_TS_AND_TAG` | enum | `CLAMP_TS_AND_TAG\|DROP_LATE` | When `event.ts_ns < clock_ns`, clamps to `clock_ns` + stamps `LATE_TICK` flag (or drops cleanly). |
| `kernel.pcore.busy_poll_market_hours` | `bool` | `true` | flag | `true\|false` | Spins `128` cycles then parks `<= 100 µs` during `CONTINUOUS`; parks `10 ms` outside market hours. |
| `kernel.heartbeat.interval_ms` | `u64` | `10` | ms | `[1..500]` | Maximum gap between C19 shared-memory heartbeat increments. |
| `kernel.recon.position_mismatch_action` | `enum` | `HALT_NEW_ENTRIES` | enum | `HALT_NEW_ENTRIES\|CANCEL_ALL` | Never silently resumes live entries if broker positions diverge from WAL state. |

---

## 3. Out of Scope

| Excluded Responsibility | Owning Component | Architectural Boundary Rationale |
|---|---|---|
| Broker WebSockets, REST HTTP clients, TOTP auth, static egress IP | [C01 Broker Gateway](C01_broker_gateway_market_data.md) | All network I/O stays outside `tf-kernel` inside Tokio shell workers. |
| Order FSM details, STP netting, and L5 simulator matching math | [C02 OMS & L5 Sim](C02_oms_l5_simulator.md) | C02 implements order logic as a pure crate invoked by C09 `step()`. |
| SPAN margin math, 50:50 collateral, and Indian statutory charges | [C03 RMS & SPAN](C03_indian_rms_span_charges.md) | C03 implements risk/charges as a pure crate invoked by C09 `step()`. |
| Parquet compaction, Bronze/Silver/Gold tiering, and DataFusion SQL | [C13 Medallion Lakehouse](C13_medallion_data_pipeline.md) | C13 manages disk archives and feeds memory-mapped Arrow buffers into C09 shells. |
| Metal GPU shader execution & Apple Silicon hardware profiling | [C15 Compute Engine](C15_apple_silicon_compute_engine.md) | C15 provides the 128B ring buffer primitives and Metal backend invoked outside/behind pure traits. |
| Independent out-of-process Dead-Man's Watchdog binary (`tf-watchdog`) | [C19 Kill Switch](C19_failsafe_kill_switch.md) | Runs as a separate OS process monitoring C09's shared-memory heartbeat. |
| React 19 Operator Cockpit UI & HTTP/OpenAPI routing | [UI Command Center](UI_operator_command_center.md) & `api-gateway` | UI reads Valkey/Postgres projections and sends commands via NATS; never blocks C09. |

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Explicit Precondition | Startup / Runtime Verification Mechanism | Exact Fallback / Action if Violated |
|---|---|---|---|
| `PRE-C09-01` | Every embedded crate (`tf-oms`, `tf-rms`, `tf-strategy`, `tf-position`, `tf-regime`, `tf-constraints`, `tf-governance`) is strictly pure and free of ambient clocks, OS RNG, `HashMap`, and I/O. | Automated `crates/arch-tests` (`syn` AST walk) + `clippy::disallowed_types/methods` on every CI build. | Compile/CI hard failure; PR cannot merge. |
| `PRE-C09-02` | `kernel_version` (`git_sha` + `Cargo.lock` Blake3 hash) matches when deserializing a binary state checkpoint. | Checked in checkpoint header (`CheckpointHeader::kernel_version`) on startup. | Reject incompatible checkpoint cleanly; rebuild state by replaying today's WAL from genesis (or fresh C01 broker reconciliation) + P1 alert. |
| `PRE-C09-03` | Live WAL storage has sufficient NVMe free space (`>= 5 GiB`) and NATS JetStream stream `TF_KERNEL_WAL` is reachable. | Checked at startup and every `60s` by shell health monitor. | If local NVMe `< 1 GiB`, latch C19 `HALT_NEW_ENTRIES` + P0 alert; if NATS JetStream transiently down, local NVMe WAL continues synchronously and backfills JetStream on reconnect. |
| `PRE-C09-04` | C19 fail-closed kill latch and `/tf_kill_watchdog_v1` `WatchdogShmRegion` are readable from Valkey + Postgres before opening the live loop. | Startup state `LatchVerify` reads Valkey `tf:c19:kill:global:all` (and `tf:c19:kill:{scope}:{target}` + `tf:c19:epoch`), Postgres `kill_switch_state`, and `/tf_kill_watchdog_v1`. | If unreadable OR either store shows killed OR epochs diverge, boot strictly in `HaltedKilled` (`fail_closed_boot_lock = 1`) and refuse live orders. |
| `PRE-C09-05` | Host CPU architecture cache line size is `<= 128` bytes (`128B` on Apple Silicon, `64B` on x86_64). | Compile-time `const_assert!(align_of::<SpscRing<KernelEvent>>() == 128)`. | Compile error if alignment invariant breaks. |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All v1 functional requirements (`FR-C09-01` through `FR-C09-08`), the exact `0..7` `KernelEvent` priority table, `KernelCommand` enum, `(ts_ns, priority, seq_id)` comparator, 10-module `step()` pipeline order, `ChaCha8Rng` Blake3 stream seeding, binary WAL frame layout, canonical `BTreeMap` Blake3 `state_hash`, 128B SPSC ring architecture, `syn` AST forbidden-API list, crash-recovery reconciliation FSM, and `5 ms` live ML timeout WAL recording are **100% specified with zero omissions**.

### 5.2 Full v1 Scope Confirmation (Zero Deferrals)
All deterministic kernel capabilities — pure 10-stage `step()` pipeline, `TFWL` binary WAL covering `Disaster SL-L` transitions and `EXEC_HOT`/`QUORUM_PEER` lane failover tags (`RACE-21`..`RACE-24`), `5 ms` live ML timeout WAL recording, `128 B` `SpscRing128`, `syn` AST guards, `tf-cli replay bisect`, and `< 3.0 s` crash recovery — are **100% in v1 scope with zero deferrals**. `shard_id` (`00..99`) and `CertPolicyUpdate` preserve clean single-host determinism without restricting future scaling.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crate & Module Layout
```text
crates/tf-kernel/
├── Cargo.toml                  # Pure core: smallvec, blake3, rand_chacha, postcard, crc32c
├── src/
│   ├── lib.rs                  # Public API: KernelState, step(), run_replay()
│   ├── event.rs                # KernelEvent (priority 0..7), EventSortKey(ts_ns, prio, seq)
│   ├── command.rs              # KernelCommand (4 priority lanes)
│   ├── state.rs                # Canonical BTreeMap-only KernelState + rolling/full Blake3 hash
│   ├── prng.rs                 # ChaCha8Rng 4-stream derivation from blake3(run_id || seed)
│   ├── pipeline.rs             # Pure 10-module step() orchestrator
│   ├── wal.rs                  # Binary TFWL frame codec, CRC32C verifier, truncation recovery
│   ├── checkpoint.rs           # Versioned state checkpoint serializer & validator
│   └── recon.rs                # Crash-recovery & C01 broker reconciliation FSM
crates/arch-tests/
└── tests/
    └── kernel_determinism.rs   # syn::visit::Visit AST test forbidding ambient clocks/RNG/IO/HashMap
services/trading-engine/
└── src/
    ├── main.rs                 # Live/Paper outer Tokio shell + P-core pinned kernel thread
    ├── spsc_bridge.rs          # 4x 128B-aligned SPSC ring buffers + C19 heartbeat writer
    └── ml_client.rs            # Bounded 5ms ML HTTP/IPC caller injecting MlResponse/MlTimeout
```

### 6.2 Core Rust Structs, Enums & Traits (Types, Units & Invariants)
  - **Canonical Shared Types (`tf-core`):** Fixed-point `Price(i64)` (`₹1.00 = 10_000`, `₹0.05 = 500`, `₹0.01 = 100`); monetary totals `Paise(i64)` (`₹1.00 = 100`); canonical `InstrumentId` `{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}` interned to `InstrumentKey(u64)`; `TickL5` (`#[repr(C, align(128))]`); `Provenance` (`LIVE_REAL = 1`, `HIST_REAL = 2`, `BACKFILL_SYNTH = 3`, `FULL_SYNTH = 4`); `BrokerId` (`Dhan = 1` [NFO/BFO], `Zerodha = 2` [NSE/BSE Cash EQ], `Fyers = 3` [MCX COM], `Sim = 255`); canonical `OrderIntent` (`Opening = 0`, `ScaleIn = 1`, `RiskReducing = 2`, `EmergencyFlatten = 3`). Every automated order enforces the compile-time **`IntradayMisOrder`** typestate (`ARCH-14`, `product_type = 'MIS'`, zero automated `NRML`/`CNC`/`MTF`/`BTST` orders) and C10's contiguous non-CAS window guard (rejecting Pre-Open CAS `09:00–09:15`, Special Pre-Open, CAS `15:30–15:45`, Post-Close `15:40–16:00`, MCX Pre-Open, and `PCA`/`T2T`/`ASM`/`GSM` ticks/entries). Every live `Opening`/`ScaleIn` runs against the **`RACE-25`** `08:45 IST` `premarket_broker_risk_plans` barrier (fails closed if any broker fetch fails) + C03's `LiveBrokerAccountState` (`<= 5 s` sync; `> 30 s` -> `BlockReason::StaleBrokerCapital`), allocates sequentially single-threaded via **`RACE-26`** Top-20 decreasing-conviction reservation (`MAX_CANDIDATE_IDEAS_PER_BROKER = 20`, `min_conviction_bps = 7_500`, correlation `<= 0.65`, superseding `ADR-C16-04`), and shares unified token-bucket rate-limit parity (`rate_limit_simulation_profiles` / `rate_limit_audit_snapshots`) across Backtest, `C05` ML training, Paper, and Live.

```rust
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum OrderIntent {
    Opening = 0,
    ScaleIn = 1,
    RiskReducing = 2,
    EmergencyFlatten = 3,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct EventSortKey {
    pub ts_ns: i64,
    pub priority: u8,     // Exact 0..7 mapping below
    pub seq_id: u64,      // Strictly monotonic per shard -> total strict ordering
}

#[derive(Clone, Debug)]
pub enum KernelEvent {
    KillLatch(KillLatchEvent),               // priority = 0
    Fill(FillEvent),                         // priority = 1
    OrderAckReject(OrderStatusEvent),        // priority = 2
    CertPolicyUpdate(CertPolicyEvent),       // priority = 3 (C18 certs, C16 policy, UI approvals)
    RulesSpanUpdate(RulesSpanEvent),         // priority = 4 (C10 rules, C03 SPAN, C01 margin sync)
    Timer(TimerEvent),                       // priority = 5 (SimRtt, MlResponse, MlTimeout, PeakSnap)
    TickL5(Box<TickL5>),                     // priority = 6 (#[repr(C, align(128))], Provenance 1..4)
    BarClose(BarCloseEvent),                 // priority = 7
}

impl KernelEvent {
    #[inline(always)]
    pub const fn priority(&self) -> u8 {
        match self {
            Self::KillLatch(_) => 0,
            Self::Fill(_) => 1,
            Self::OrderAckReject(_) => 2,
            Self::CertPolicyUpdate(_) => 3,
            Self::RulesSpanUpdate(_) => 4,
            Self::Timer(_) => 5,
            Self::TickL5(_) => 6,
            Self::BarClose(_) => 7,
        }
    }
}

#[derive(Clone, Debug)]
pub enum KernelCommand {
    SubmitOrder(OrderDispatchCmd),           // Ring: outbound_exec (Lane 0)
    ModifyOrder(OrderModifyCmd),             // Ring: outbound_exec (Lane 0)
    CancelOrder(OrderCancelCmd),             // Ring: outbound_exec (Lane 0)
    TriggerEmergencyFlatten(FlattenCmd),     // Ring: outbound_exec (Lane 0)
    RequestMlInference(MlInferenceReq),      // Ring: outbound_exec (Lane 1, deadline=5ms)
    PersistWalCheckpoint(CheckpointCmd),     // Ring: outbound_persist (Lane 2)
    PersistLedger(LedgerWriteCmd),           // Ring: outbound_persist (Lane 2)
    EmitAlert(AlertCmd),                     // Ring: outbound_persist (Lane 2)
    EmitMetric(MetricSample),                // Ring: outbound_metrics (Lane 3, drop-oldest)
}

#[repr(C, align(128))]
pub struct CacheLinePadded<T>(pub T);

#[repr(C, align(128))]
pub struct SpscRing<T, const N: usize> {     // N MUST be power of 2
    head: CacheLinePadded<AtomicUsize>,      // Consumer owns cache line 0 (128B)
    tail: CacheLinePadded<AtomicUsize>,      // Producer owns cache line 1 (128B)
    buf: [UnsafeCell<MaybeUninit<T>>; N],
}

pub struct KernelState {
    pub kernel_version: [u8; 32],            // blake3(git_sha || Cargo.lock)
    pub shard_id: u8,
    pub mode: ExecutionMode,
    pub clock_ns: i64,
    pub seq_processed: u64,
    pub rolling_state_hash: [u8; 32],        // Updated every step() via Blake3
    pub rng_streams: [ChaCha8Rng; 4],        // Seeded from blake3(run_id || seed)
    pub kill_state: KillState,               // Mirrors C19 WatchdogShmRegion bitmap
    pub oms: OmsState,                       // BTreeMap-only orders & virtual positions
    pub rms: RmsState,                       // BTreeMap-only SpanSnapshot, margins & escalation
    pub rules: Arc<RulesSnapshot>,           // Immutable C10 as_of snapshot
    pub strategies: BTreeMap<u32, StrategyRuntimeState>,
    pub regimes: BTreeMap<InstrumentKey, RegimeState>,
    pub pending_ml: BTreeMap<u64, PendingMlIntent>,
    pub certs: CertCache,                    // C18 pre-verified 283B Ed25519 PromotionCerts
    pub constraints: ConstraintsState,       // C16 compiled EffectivePolicyTable from PolicySet
}

/// Compile-time enforcement: Kernel cannot be constructed without all 5 safety/rule inputs.
pub struct Kernel<'a> {
    pub state: KernelState,
    pub watchdog_shm: &'a WatchdogShmRegion, // C19 /tf_kill_watchdog_v1: 384-byte (3x128B cache-line-aligned) SHM
}

impl<'a> Kernel<'a> {
    pub fn new(
        config: KernelConfig,
        policy: PolicySet,                   // Required C16 personal constitution
        certs: CertCache,                    // Required C18 pre-verified Ed25519 cert cache
        watchdog_shm: &'a WatchdogShmRegion, // Required C19 384-byte (3x128B cache-line-aligned) POSIX SHM region
        rules: Arc<RulesSnapshot>,           // Required C10 immutable bi-temporal market rules
        span: SpanSnapshot,                  // Required C03 16-scenario SPAN & exposure table
    ) -> Result<Self, KernelInitError> { /* validates all 5 inputs before arming */ }
}
```

### 6.3 Storage, Cache & Messaging Contracts (PostgreSQL 17 DDL, Valkey Keys, NATS Subjects)
```sql
CREATE TABLE kernel_wal_segments (
    segment_id         UUID PRIMARY KEY,
    mode               TEXT NOT NULL CHECK (mode IN ('LIVE', 'PAPER')),
    shard_id           SMALLINT NOT NULL CHECK (shard_id >= 0 AND shard_id <= 99),
    trading_date       DATE NOT NULL,
    kernel_version     CHAR(64) NOT NULL,
    run_id             UUID NOT NULL,
    rng_seed           BIGINT NOT NULL,
    seq_start          BIGINT NOT NULL CHECK (seq_start >= 0),
    seq_end            BIGINT NOT NULL CHECK (seq_end >= seq_start),
    final_state_hash   CHAR(64) NOT NULL,
    local_wal_path     TEXT NOT NULL,
    parquet_archive_uri TEXT,
    sealed             BOOLEAN NOT NULL DEFAULT FALSE,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_kernel_wal_shard_date ON kernel_wal_segments (mode, shard_id, trading_date DESC);

CREATE TABLE kernel_checkpoints (
    checkpoint_id      UUID PRIMARY KEY,
    mode               TEXT NOT NULL CHECK (mode IN ('LIVE', 'PAPER')),
    shard_id           SMALLINT NOT NULL CHECK (shard_id >= 0 AND shard_id <= 99),
    kernel_version     CHAR(64) NOT NULL,
    seq_id             BIGINT NOT NULL CHECK (seq_id >= 0),
    clock_ns           BIGINT NOT NULL,
    full_state_hash    CHAR(64) NOT NULL,
    rolling_state_hash CHAR(64) NOT NULL,
    storage_path       TEXT NOT NULL,
    sha256_hex         CHAR(64) NOT NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_kernel_cp_latest ON kernel_checkpoints (mode, shard_id, seq_id DESC);

CREATE TABLE kernel_reconciliation_runs (
    recon_id           UUID PRIMARY KEY,
    shard_id           SMALLINT NOT NULL,
    boot_ts_ns         BIGINT NOT NULL,
    recovered_seq_id   BIGINT NOT NULL,
    wal_truncated_bytes BIGINT NOT NULL DEFAULT 0 CHECK (wal_truncated_bytes >= 0),
    orphan_orders_cnt  INTEGER NOT NULL DEFAULT 0 CHECK (orphan_orders_cnt >= 0),
    ghost_orders_cnt   INTEGER NOT NULL DEFAULT 0 CHECK (ghost_orders_cnt >= 0),
    pos_mismatch_cnt   INTEGER NOT NULL DEFAULT 0 CHECK (pos_mismatch_cnt >= 0),
    outcome            TEXT NOT NULL CHECK (outcome IN ('READY', 'HALTED_MISMATCH', 'HALTED_KILLED')),
    diff_json          JSONB NOT NULL
);
```

- **Valkey Keys (`tf:c09:*`):**
  - `tf:c09:status:{mode}:{shard_id}` — live kernel health (`state`, `seq_processed`, `rolling_state_hash`, `p99_step_us`, `ring_depths`, TTL `30s`).
  - `tf:c09:replay:job:{replay_id}` — progress & parity diff status for offline counterfactual replay jobs.
- **NATS Subjects (`tf.kernel.*` and consumed canonical subjects):**
  - *Consumes:* `tf.ticks.l5.*`, `tf.rules.snapshot.updated`, `tf.risk.span.updated`, `tf.policy.updated`, `tf.certs.updated`, `tf.kill.latch`, `tf.broker.updates.*` (plus operator/webhook command channels `tf.oms.approval.cmd.{mode}`, `tf.oms.webhook.in`).
  - *Publishes:* `tf.kernel.wal.{mode}.{shard_id}` (NATS JetStream mirror of binary `TFWL` frames), `tf.oms.events.{mode}`, `tf.risk.events`, `tf.ledger.events`.

### 6.4 Internal & OpenAPI 3.1 Interfaces
- **Kernel Diagnostics & Replay API (`api-gateway`):**
  - `GET /api/v1/kernel/{mode}/shards/{shard_id}/status` — returns `kernel_version`, `seq_processed`, `rolling_state_hash`, 4 SPSC ring utilizations, `p99_step_us`, and C19 heartbeat age.
  - `POST /api/v1/kernel/replay/verify` — body `{ "segment_id": "...", "counterfactual_override": null | { "strategy_id": 42, "candidate_model_hash": "..." } }` -> runs deterministic offline replay, returning `state_hash_match: bool`, `first_divergent_seq_id`, and PnL delta in `Paise`.
  - `POST /api/v1/kernel/{mode}/shards/{shard_id}/checkpoint` — triggers an immediate out-of-cycle `PersistWalCheckpoint` without pausing the hot loop.

### 6.5 Cross-Cluster Integration & Handshake Matrix

| Peer Component | Direction | Exact Contract / Subject / Interface | Payload & Key Invariants | Latency Budget | Failure Propagation |
|---|---|---|---|---|---|
| **[C19 Kill Switch](C19_failsafe_kill_switch.md)** | Upstream (Stage 1) | POSIX SHM `/tf_kill_watchdog_v1` (384-byte `3 × 128 B` cache-line-aligned `&WatchdogShmRegion`, `#[repr(C, align(128))]`: Line 0 = 128B kill bitmap, Line 1 = 128B heartbeat, Line 2 = 128B watchdog status); Valkey `tf:c19:kill:{scope}:{target}` + `tf:c19:epoch`; Postgres `kill_switch_state`; NATS `tf.kill.latch` | `KillLatchBlock::effective_mode()` + `EngineHeartbeatBlock` (`<= 10 ms` cadence, `watchdog_timeout_ms = 3_000`, `SHUTDOWN_CLEAN = 3`) | **`< 10 ns`** (`~5 ns` clear path) | Fail-closed boot lock (`HaltedKilled`) if quorum or watchdog missing; `tf-watchdog` cancels orders directly if kernel stalls `> 3_000 ms` |
| **[C10 Market Rules](C10_bitemporal_market_rules_ledger.md)** | Upstream (Stage 2) | `Kernel::new(Arc<RulesSnapshot>)`; NATS `tf.rules.snapshot.updated` -> `RulesSpanUpdate` (prio `4`) | Immutable `as_of(ts)` lot size, freeze qty, tick size, F&O ban, session phase, `rules_snapshot_hash` | `< 100 ns` lookup | Rejects order if contract spec missing; never falls back to hardcoded defaults |
| **[C01 Broker Gateway](C01_broker_gateway_market_data.md)** | Bidirectional | Consumes NATS `tf.ticks.l5.*` & `tf.broker.updates.*`; dispatches via `outbound_exec` SPSC ring | `TickL5` (`#[repr(C, align(128))]`, `Provenance 1..4`); 18-char `broker_tag`; startup REST recon | `< 1 µs` ring handoff | `FeedStale >= 5 s` / blackout `> 15 s` trips C19; transport timeout moves order to `C02::Ambiguous` |
| **[C05 Strategy ML](C05_strategy_ml_runtime_management.md)** | Bidirectional (Stage 6) | Embedded `crates/tf-ml` GBDT (sync) OR remote `services/ml-service` via `RequestMlInference` | Hard `5_000 µs` (`5 ms`) remote deadline; WAL records `KernelEvent::Timer(MlResponse \| MlTimeout)` | `< 250 µs` embedded / `<= 5_000 µs` remote | `MlTimeout` or drift falls back deterministically to base C04 rule; late replies dropped |
| **[C16 User Constraints](C16_user_constraints_policy_engine.md)** | Upstream (Stage 8) | `Kernel::new(PolicySet)`; NATS `tf.policy.updated` -> `CertPolicyUpdate` (prio `3`) | Pre-compiled `EffectivePolicyTable` (`P_C03 ∩ P_Global ∩ P_Broker ∩ P_Strategy`); `OrderIntent` exemptions | **`< 5 µs`** (p99, `0` alloc) | `Block` logs C08 skipped signal; hard loss/DD breach trips C19; `RiskReducing`/`EmergencyFlatten` never trapped |
| **[C03 RMS & SPAN](C03_indian_rms_span_charges.md)** | Upstream (Stage 9) | `Kernel::new(SpanSnapshot)`; NATS `tf.risk.span.updated` -> `RulesSpanUpdate` (prio `4`); emits `tf.risk.events` | 5-level hard gate, 16-scenario incremental SPAN, 50:50 collateral, `7×3` Black-76 stress, `₹0` charge on virtual netting | **`< 20 µs`** gate (`< 100 µs` 100-leg recalc) | Margin/ban/collar violation rejects order; `>= 98%` util or `100%` daily loss triggers C19 `FLATTEN_ALL` |
| **[C18 Approval Gates](C18_lifecycle_broker_approval_gates.md)** | Upstream (Stage 10a) | `Kernel::new(CertCache)`; NATS `tf.certs.updated` -> `CertPolicyUpdate` (prio `3`) | 283-byte `TRUEFILL-CERT-V1` Ed25519 cert pinning `strategy_ir_hash`, `ml_model_hash`, `position_mgmt_hash`, `kernel_version` | **`< 200 ns`** (p99, `0` alloc) | Invalid sig, revocation, or hash drift hard-blocks `Opening`/`ScaleIn` + C12 P0 tamper alert |
| **[C02 OMS & L5 Sim](C02_oms_l5_simulator.md)** | Embedded (Stages 3 & 10b) | Pure `crates/tf-oms` invoked inside `step()`; emits `tf.oms.events.{mode}` | 11-state FSM, `OrderIntent`, STP virtual netting (`is_virtual_netting`), Split/Hedge-First, L5 Sim | `< 5 µs` FSM (within `< 10 µs` core) | Illegal transitions trigger P1; `Ambiguous` blocks retries until C01 recon |
| **[C08 Decision Ledger](C08_decision_ledger_post_exit_rl.md)** | Downstream (Stage 10c) | `outbound_persist` 128B SPSC ring -> NATS `tf.ledger.events` | UUIDv7 `decision_id`, pre/post/skipped snapshots, `cert_hash`, `is_virtual_netting` | `< 1 µs` SPSC push | `outbound_persist >= 85%` fires C12 P1 & spills to NVMe; **never stalls `outbound_exec`** |

- **Cluster 2B End-to-End Hot-Path Latency Budget Sum:**
  - *Non-Order Tick Path (`TickL5` feature/regime update):* `C19 (< 10 ns) + C10 (< 100 ns) + C02(In) + C04 + C06` = **`< 10 µs`** p99.9 (`0` heap allocations).
  - *Full Order-Dispatch Path (10-Stage Pure Core, excl. async remote `services/ml-service` & broker network RTT):* **`< 10 ns` (C19) + `< 10 µs` (C09 pure kernel core incl. C10/C04/C06/C07 & `< 5 µs` C02 FSM) + `< 5 µs` (C16) + `< 20 µs` (C03) + `< 200 ns` (C18) + `< 1 µs` (C08 SPSC push) = `< 36.21 µs`** total deterministic budget (optional embedded `crates/tf-ml` GBDT adds `< 250 µs`; remote `services/ml-service` executes asynchronously off the P-core bounded at `5_000 µs`).

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration
- **Execution Plan & Beads:** [P2 — C09 Kernel / C18 Certs / C19 Kill](../implementation_plan/phase2/P2_f4_c09_deterministic_kernel.md) (`tf-p2-f4`), [C09 Sub-Spec](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md), and [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md).
- **Scaffold Seams `S3` & `S5` Runtime Contracts (`services/trading-engine`):** Boot uses `app-config::bootstrap_service_config` (exit code `78` on invalid config) and graceful exit uses `app-http::shutdown_signal` (draining `outbound_exec`, flushing final `PersistWalCheckpoint`, and writing `SHUTDOWN_CLEAN = 3` into `/tf_kill_watchdog_v1` Line 1 before stopping heartbeats — seam `S3`). The async shell's PostgreSQL pool enforces **`DB_POOL_MAX_CONNECTIONS=8`** via `app-pools` so background persistence cannot exhaust connections shared with `api-gateway` or `event-worker` (seam `S5`).

C09 builds strictly on **`rust-app-scaffold v1.2.3`** (Rust `1.100.1`, Edition `2024`, Cargo `resolver = "3"`, `rust-version = "1.95"`; see [Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md), [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md), and [C09 Sub-Spec](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)):

- **Zero-Workspace-`unsafe` 128B SPSC Alignment Note:** While Section 6.2 shows the conceptual cache-line layout of `SpscRing`, under `rust-app-scaffold v1.2.3`'s global `[workspace.lints.rust] unsafe_code = "forbid"`, the production implementation in `crates/tf-compute/src/spsc.rs` (`SpscRing128`) wraps audited pure-Rust **`rtrb 0.3.1`** (`rtrb::RingBuffer<T>`) inside `#[repr(C, align(128))]` `AlignedProducer<T>` and `AlignedConsumer<T>` newtypes — delivering **`0` lines of `unsafe`** in `tf-kernel`, `tf-compute`, and `services/trading-engine` (preserving the strict 2-crate FFI quarantine: ONLY `crates/tf-sys-apple` for `QOS_CLASS_USER_INTERACTIVE` P-core pinning and `crates/tf-shm` for `/tf_kill_watchdog_v1` POSIX SHM).
- **Exact Workspace Integration Tree:**
  ```text
  crates/tf-kernel/                         # #![forbid(unsafe_code)], BTreeMap-only, zero async/I/O
  ├── Cargo.toml                            # [lints] workspace = true; deps: tf-core, tf-rules, tf-oms, tf-rms, tf-strategy,
  │                                         #   tf-ml, tf-regime, tf-position, tf-constraints, tf-governance
  └── src/
      ├── lib.rs                            # Kernel::new(config, policy, certs, watchdog_shm, rules, span), step(), run_replay()
      ├── event.rs                          # KernelEvent (priority 0..7), EventSortKey(ts_ns, priority, seq_id)
      ├── command.rs                        # KernelCommand mapped onto 4 isolated SPSC ring lanes
      ├── state.rs                          # BTreeMap-only KernelState + rolling/full BLAKE3 state_hash
      ├── prng.rs                           # Re-exported as rng: 4-stream ChaCha8Rng (blake3(run_id || user_seed_le))
      ├── pipeline.rs                       # Re-exported as step: immutable 10-stage C19->C10->C02->C04->C06->C05->C07->C16->C03->C18->C02->C08
      ├── wal.rs                            # Binary TFWL frame codec (30B header + postcard + Castagnoli crc32c + 32B BLAKE3 footer)
      ├── checkpoint.rs                     # Versioned kernel_version + [u128; 4] ChaCha8Rng word_pos snapshot codec
      ├── replay.rs                         # Offline deterministic replay & counterfactual runner
      └── recon.rs                          # 8-state Crash-Recovery & C01 broker reconciliation FSM
  crates/arch-tests/tests/                  # All 13 syn 2.0 + cargo_metadata fitness tests (ARCH-01..ARCH-13)
  services/trading-engine/src/              # Native macOS P-core daemon (com.truefill.trading-engine / tf-trading-engine)
  ├── main.rs                               # Live/Paper Tokio shell, P-core QoS pin via tf-sys-apple, C19 boot quorum
  ├── spsc_bridge.rs                        # 4x SpscRing128 (rtrb 0.3.1): inbound(65536), exec(4096), persist(32768), metrics(16384)
  ├── wal_writer.rs                         # Local NVMe TFWL fdatasync (SYNC_CRITICAL) + NATS TF_KERNEL_WAL mirror
  └── ml_client.rs                          # Bounded 5_000 us remote ml-service client writing MlResponse/MlTimeout to WAL
  services/research-worker/src/runner.rs    # Parallel rayon C09 shards over shared mmap Arrow buffers (com.truefill.research-worker)
  bins/tf-cli/src/replay.rs                 # truefill replay verify | counterfactual | bisect (< 10s 5M-event localization)
  crates/app-migrations/src/                # m0013_tf_c09_kernel_and_c19_kill_switch.rs (canonical C09 WAL/checkpoints/recon + C19 migration)
  ```
- **Pinned `crates.io` OSS Dependencies (`deny.toml`-Verified) & `rust-app-scaffold v1.2.3` Reuse:**
  - `rtrb 0.3.1` (lock-free SPSC rings with `0` workspace `unsafe`), `postcard` (canonical `KernelEvent` binary WAL serialization), `crc32c` (hardware Castagnoli CRC32C for `TFWL` frames), `blake3 1.8.9` (rolling/full `state_hash` + `kernel_version` + PRNG seed derivation), `rand_chacha 0.10.1` (4 orthogonal `ChaCha8Rng` streams), `smallvec` (`SmallVec<[KernelCommand; 8]>` zero-alloc return), `rayon` (parallel research shards), `thiserror 2.0` (`KernelInitError`, `WalError`, `ReconError`), `syn 2.0` + `quote 1.0` (`crates/arch-tests`), `proptest 1.6`, `criterion 0.8`.
  - Reuses `rust-app-scaffold v1.2.3` crates verbatim: `app-config`, `app-telemetry` (OTLP `:4318` + `tf_c09_*` metrics), `app-pools` (`ARCH-05` mandatory Postgres/Valkey/NATS pools), `app-events` (`async-nats 0.53` JetStream `TF_KERNEL_WAL` `DiscardNew` with `Nats-Msg-Id` dedup), `app-cache` (`truefill-redis-safety` for C19 quorum & `host_session_locks`; `truefill-redis-cache` for `tf:c09:*`), `app-migrations` (`m0007..m0024`, `18` migrations / `120` unique tables incl. `m0021`, `m0022`, `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs`, and `m0024_tf_premarket_risk_mis_short_top20_and_ratelimits.rs`, `22` `crates/tf-*` workspace crates), `app-audit`, and `crates/arch-tests` (`ARCH-01` AST determinism ban, `ARCH-02` 2-crate `unsafe` allowlist, `ARCH-03` `tf-chaos` prod ban, `ARCH-04` C17 live isolation, `ARCH-05` `app-pools`, `ARCH-07` reversible migrations, `ARCH-08` mandatory 5-arg `Kernel::new` & no `Default`, `ARCH-11` zero `tf-sys-apple` edge in `tf-kernel`, `ARCH-12` `cargo deny`, `ARCH-13` C22 universe/margin-disqualifier & single-host lock guards, `ARCH-14` `IntradayMisOrder` typestate & zero-CAS contiguous-window invariant).
- **Implementation Sequence (Phase 2 Build Order):**
  1. Land `crates/arch-tests` (`ARCH-01`, `ARCH-02`, `ARCH-08`, `ARCH-11`) FIRST so CI enforces determinism from line one, alongside the canonical SeaORM migration [`m0013_tf_c09_kernel_and_c19_kill_switch.rs`](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`kernel_wal_segments`, `kernel_checkpoints`, `kernel_reconciliation_runs`) verified via `make check-migrations`.
  2. Implement `tf_kernel::{event, command, prng, state, wal, checkpoint}` (exact 30B `TFWL` header, `flags` `version = 1` + `priority 0..7`, `CRC32C` EOF truncation vs mid-file halt, `[u128; 4]` `word_pos`).
  3. Wire `pipeline.rs` (`step()` 10-stage order) and `recon.rs` (8-state boot/reconciliation FSM) and pass `10×` 5M-event cross-OS (`aarch64` vs `x86_64`) bit-exact BLAKE3 replay.
  4. Wire `services/trading-engine` (`4×` `SpscRing128` via `rtrb`, `QOS_CLASS_USER_INTERACTIVE`, `<= 10 ms` `/tf_kill_watchdog_v1` heartbeat, `5_000 µs` ML WAL recorder) and `bins/tf-cli` (`replay verify|counterfactual|bisect`).

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Startup, Outer Shells & 128B SPSC Architecture
```mermaid
flowchart TB
  subgraph SHELLS["5 Swappable Outer Runner Shells (All Async I/O Lives Here)"]
    S1["Backtest Shell\nParquet + SimClock + L5 Sim"]
    S2["Train / RL Record Shell\nParquet + Trajectory Export"]
    S3["Optimize Shell (rayon)\nZero-Copy Shared Arrow"]
    S4["Paper Shell (Isolated DB)\nLive NATS + L5 Sim + WAL"]
    S5["Live Shell (Tokio I/O)\nLive NATS + C01 Broker + WAL"]
  end

  subgraph RINGS["4x 128B Cache-Line-Aligned SPSC Rings (Lock-Free)"]
    R_IN["inbound_events (65536)\nPriority 0..7 Ordered"]
    R_EX["outbound_exec (4096)\nSubmit | Modify | Cancel | Kill"]
    R_PS["outbound_persist (32768)\nC08 Ledger | WAL CP | C12 Alerts"]
    R_MT["outbound_metrics (16384)\nLossy Drop-Oldest Telemetry"]
  end

  subgraph CORE["tf-kernel (Pinned Apple Silicon P-Core — Pure Zero-I/O Rust)"]
    STEP["Pure step(state, event) -> SmallVec of 8 KernelCommands\nOrder: (ts_ns, priority 0..7, seq_id)"]
    PIPE["1.C19 (<10ns) -> 2.C10 -> 3.C02(In) -> 4.C04 -> 5.C06\n-> 6.C05 -> 7.C07 -> 8.C16 (<5us) -> 9.C03 (<20us) -> 10.C18 (<200ns) -> C02(Out) -> C08"]
    HASH["Rolling + Periodic Full Blake3 state_hash\n(BTreeMap Only + Seeded ChaCha8Rng)"]
    STEP --> PIPE --> HASH
  end

  SHELLS --> R_IN --> STEP
  HASH --> R_EX --> S5
  HASH --> R_PS --> S4
  HASH --> R_MT --> S5

  classDef shell fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef live fill:#fef3c7,stroke:#b45309,stroke-width:2px,color:#78350f
  classDef ring fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef core fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class S1,S2,S3,S4 shell
  class S5 live
  class R_IN,R_EX,R_PS,R_MT ring
  class STEP,PIPE,HASH core
```

### 7.2 Steady-State Live ML 5 ms Deterministic Timeout & WAL Recording Flow
```mermaid
sequenceDiagram
  autonumber
  participant K as C09 Kernel (P-Core)
  participant W as Binary WAL (TFWL + JetStream)
  participant SH as Tokio Outer Shell
  participant ML as ml-service (C05 Metal)

  K->>SH: KernelCommand::RequestMlInference (req_id=88, deadline=+5ms)
  SH->>ML: HTTP/IPC Predict(features) with 5ms timeout
  alt ML responds within <= 5ms
    ML-->>SH: Score(prob=0.72, size_mult=1.2x)
    SH->>W: Append TFWL Frame: Timer::MlResponse(req_id=88) + CRC32C
    SH->>K: Push MlResponse via inbound_events ring
    K->>K: step() consumes MlResponse -> C07/C16/C03/C18/C02
  else ML exceeds 5ms deadline
    SH->>W: Append TFWL Frame: Timer::MlTimeout(req_id=88, 5000us) + CRC32C
    SH->>K: Push MlTimeout via inbound_events ring
    K->>K: step() removes req_id=88 -> C05 safe fallback to base C04 rule
    ML-->>SH: Late response at 12ms (Deterministically dropped!)
  end
```

### 7.3 Degraded Operation, Crash Recovery & Graceful Shutdown
- **WAL Tail Corruption on Power Loss:** On boot, `wal.rs` reads sequential `TFWL` frames validating `magic == b"TFWL"`, `frame_len <= 16 MiB`, and hardware `crc32c`. If the final frame was half-written during power loss, truncate cleanly to the exact byte boundary of the last valid frame, log `wal_truncated_bytes` in `kernel_reconciliation_runs`, and mandate full C01 broker REST reconciliation. Never skip a corrupt frame in the middle of a WAL (halt and alert P0).
- **Graceful Shutdown (Post-Close):** Wait for `outbound_exec` ring to drain to `0`, emit final `PersistWalCheckpoint`, `fdatasync` and seal active `TFWL` segment, trigger async Parquet archival to C13, verify `0` `Ambiguous` orders, and write `engine_state = SHUTDOWN_CLEAN (3)` into Cache Line 1 (`128 B` heartbeat block) of the 384-byte (`3 × 128 B` cache-line-aligned) `/tf_kill_watchdog_v1` `WatchdogShmRegion` before stopping heartbeats so `tf-watchdog` does not misinterpret clean exit as a hang.

### 7.4 Crash-Recovery & Broker-Reconciliation State Machine & Guard Table
```mermaid
stateDiagram-v2
  [*] --> Booting
  Booting --> LatchVerify : Config & C10 rules loaded
  LatchVerify --> HaltedKilled : C19 latch KILLED or unreadable
  LatchVerify --> LoadingCheckpoint : C19 latch CLEAR
  LoadingCheckpoint --> ReplayingWal : Version match OK or genesis fallback
  ReplayingWal --> VerifyingHash : WAL tail clean or truncated
  VerifyingHash --> HaltedMismatch : Mid-WAL CRC fail OR state_hash mismatch
  VerifyingHash --> BrokerReconciling : Rolling & full Blake3 hashes verified
  BrokerReconciling --> Ready : Exact order & position match with C01
  BrokerReconciling --> HaltedMismatch : Orphan order or position diff detected
  Ready --> [*] : Graceful post-close shutdown
  HaltedMismatch --> [*] : Operator audit + C19 TOTP re-arm required
  HaltedKilled --> [*] : Operator C19 TOTP re-arm required

  classDef init fill:#dbeafe,stroke:#1d4ed8,color:#1e3a8a
  classDef proc fill:#fef3c7,stroke:#b45309,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,color:#14532d
  classDef halt fill:#ffe4e6,stroke:#be123c,color:#881337

  class Booting,LatchVerify init
  class LoadingCheckpoint,ReplayingWal,VerifyingHash,BrokerReconciling proc
  class Ready ok
  class HaltedMismatch,HaltedKilled halt
```

| CurrentState | Event / Condition | NextState | Deterministic Action | Invariant |
|---|---|---|---|---|
| `Booting` | Config, `PolicySet`, `CertCache`, `RulesSnapshot`, and `SpanSnapshot` loaded | `LatchVerify` | Read Valkey `tf:c19:kill:global:all` (`tf:c19:kill:{scope}:{target}` + `tf:c19:epoch`) + Postgres `kill_switch_state` + `/tf_kill_watchdog_v1` | Zero orders allowed |
| `LatchVerify` | Latch is `KILLED` OR either store unreachable | `HaltedKilled` | Fail-closed! Emit C12 P0 notice; block all entries | Fail-closed guarantee |
| `LatchVerify` | Both stores confirm latch `CLEAR` | `LoadingCheckpoint` | Load latest `kernel_checkpoints` row for shard | `sha256_hex` verified |
| `LoadingCheckpoint` | `kernel_version` matches | `ReplayingWal` | Restore `KernelState` + 4 `ChaCha8Rng` word positions | `clock_ns` and `seq_id` restored |
| `LoadingCheckpoint` | `kernel_version` mismatch | `ReplayingWal` | Discard incompatible checkpoint; replay day WAL from `seq=0` | Never deserialize stale binary layout |
| `ReplayingWal` | Valid frames replayed; partial tail truncated | `VerifyingHash` | Record `wal_truncated_bytes`; compare every `N`-th Blake3 hash | Every frame passed `crc32c` |
| `VerifyingHash` | Mid-file CRC error OR Blake3 checkpoint mismatch | `HaltedMismatch` | Abort auto-start; fire C12 P0 with exact divergent `seq_id` | Zero silent corruption |
| `VerifyingHash` | All checkpoint hashes match `100%` | `BrokerReconciling` | Fetch C01 `order_book`, `trade_book`, and `positions` | Local state cryptographically intact |
| `BrokerReconciling` | `0` orphan orders, `0` position diffs (ghosts resolved) | `Ready` | Start P-core hot loop; emit C19 Watchdog `Ready` heartbeat | `sum(vpos) == broker_pos` |
| `BrokerReconciling` | Orphan broker order OR position qty mismatch | `HaltedMismatch` | Latch C19 `HALT_NEW_ENTRIES`, adopt orphan for visibility, fire P0 | Human recon + TOTP re-arm required |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Edge-Case & Failure-Mode Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C09-01` | Developer calls `SystemTime::now()`, `Instant::now()`, or `thread_rng()` in pure crate | `cargo test -p arch-tests` (`syn` AST walker) + `clippy` disallowed lint | **CI fails immediately** with exact file, line, and banned symbol path. | Replace with `state.clock_ns` or `state.rng_streams[k]` (Owner: C09/CI). |
| `EC-C09-02` | Developer introduces `std::collections::HashMap` inside `KernelState` | `arch-tests` flags `HashMap`/`HashSet` import or type usage | **CI fails immediately** (random `RandomState` breaks bit-exact iteration & `state_hash`). | Replace with `BTreeMap` / `BTreeSet` (Owner: C09/CI). |
| `EC-C09-03` | Two events arrive at exact same `ts_ns` (e.g., `Fill` + `TickL5` + `KillLatch`) | Equal `ts_ns` in `EventSortKey` comparison | Deterministic comparator `(ts_ns, priority 0..7, seq_id)` processes `KillLatch(0)` -> `Fill(1)` -> `TickL5(6)`. | Guaranteed identical order in Live and Replay (Owner: C09). |
| `EC-C09-04` | Power loss leaves partial un-flushed WAL frame at EOF | `wal.rs` reads truncated header or `crc32c` mismatch at final offset | Truncate cleanly to previous valid frame boundary; force full C01 REST broker reconciliation on boot. | Logs `wal_truncated_bytes` in `kernel_reconciliation_runs` (Owner: C09). |
| `EC-C09-05` | Disk bit-rot corrupts a frame in the *middle* of a WAL segment | `crc32c` fails while additional valid bytes follow in file | NEVER skip a mid-file frame; halt in `HaltedMismatch` + P0 alert and recover segment from NATS JetStream mirror. | Verify JetStream mirror CRC32C and re-run replay (Owner: C09/C13). |
| `EC-C09-06` | Postgres or UI analytics worker slows down during expiry burst | `outbound_persist` ring utilization exceeds `85%` | `outbound_exec` ring is completely isolated — orders/cancels continue `< 10 µs`; fire C12 P1 backpressure alert. | Spill `PersistLedger` to local NVMe queue if ring reaches `98%` (Owner: C09). |
| `EC-C09-07` | Prometheus scraper stalls and `outbound_metrics` ring fills `100%` | `outbound_metrics.try_push()` returns `Full` | Drop oldest metric sample cleanly and increment atomic drop counter; NEVER block kernel thread. | Self-heals when scraper resumes (Owner: C09). |
| `EC-C09-08` | Kernel hits an unexpected panic or infinite loop on an edge tick | Independent `tf-watchdog` (C19) misses `/tf_kill_watchdog_v1` heartbeat for `> watchdog_timeout_ms` (`3_000 ms` default) | Watchdog cancels all open broker orders directly via C01 REST (`< 5_000 ms` total SLA) + latches C19 `CANCEL_ALL` + fires C12 P0. | Fails safe even if `trading-engine` is dead/frozen (Owner: C19/C09). |
| `EC-C09-09` | Engine binary upgrade changes struct layout (incompatible checkpoint) | `CheckpointHeader::kernel_version != current_kernel_version` | Reject old checkpoint without deserializing garbage memory; rebuild state via WAL replay or fresh C01 recon. | Safe zero-corruption upgrade path (Owner: C09). |
| `EC-C09-10` | `ml-service` stalls for `18 ms` during Metal GPU thermal throttle | Tokio ML client hits `5_000 µs` hard deadline | Shell appends deterministic `Timer::MlTimeout` to WAL and sends to kernel; C05 falls back to base C04 rule; late 18ms reply dropped. | Offline replay reproduces exact same fallback at exact `seq_id` (Owner: C09/C05). |
| `EC-C09-11` | Out-of-order network tick arrives with `exchange_ts_ns < state.clock_ns` | Pre-step monotonicity check detects negative time delta | Under default `CLAMP_TS_AND_TAG`, clamp `effective_ts = state.clock_ns` and set `TickFlags::LATE_TICK` so clock never runs backward. | Preserves strict monotonicity for features & WAL (Owner: C09/C01). |
| `EC-C09-12` | Startup broker recon detects manual phone-app trade not in WAL | `broker_pos[acct, inst] != sum(vpos)` during `BrokerReconciling` | Transition to `HaltedMismatch`, latch C19 `HALT_NEW_ENTRIES`, display exact position diff in UI, fire P0 alert. | Operator reconciles discrepancy and re-arms via TOTP (Owner: C09/C19). |
| `EC-C09-13` | Startup broker recon finds orphan working order on broker absent from local OMS | `broker_order_id` present in C01 `order_book` but missing in `oms.orders` | Adopt orphan into OMS blotter for visibility, transition to `HaltedMismatch` + `HALT_NEW_ENTRIES`, fire P0 alert. | Operator cancels or adopts intentionally before TOTP re-arm (Owner: C09/C02). |
| `EC-C09-14` | Local NVMe disk drops below `1 GiB` free during high-volume expiry day | 60s shell disk-space watchdog trips threshold | Immediately latch C19 `HALT_NEW_ENTRIES` + C12 P0 alert while reserving `256 MiB` emergency space for exit/cancel WAL frames. | Operator clears old cold archives via C13 before re-arming (Owner: C09/C13). |
| `EC-C09-15` | Counterfactual replay swaps a candidate ML model and compares against live WAL | `ReplayConfig::counterfactual_override.is_some()` | Stamp run header `COUNTERFACTUAL_REPLAY` so it never triggers false parity-failure alerts; emit exact rupee delta vs live baseline. | Clean isolated research comparison (Owner: C09/C08). |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds
C09's single-writer concurrency architecture maps verbatim to [Concurrency, Race Conditions & Operational Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) and its hardware/data-integrity guarantees map verbatim to [Performance Modeling & Data Integrity Engineering](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md):

| Race ID | Exact Concurrency Hazard | Deterministic C09 / Cross-Component Defense | Verification Proof |
|---|---|---|---|
| **`RACE-05`** | C19 Kill Switch tripped microseconds while an order is in flight on the wire | `KillLatch` carries priority `0` + Stage 1 `< 10 ns` `Acquire` load on Cache Line 0 (`128 B` kill bitmap) of the 384-byte (`3 × 128 B` cache-line-aligned) `/tf_kill_watchdog_v1` `WatchdogShmRegion` blocks new orders; C19 Phase 2/3 cancels working orders and polls fresh broker `positions`. | C19 flatten & C09 priority tests |
| **`RACE-07`** | `trading-engine` hangs (`SIGSTOP`/deadlock) vs `tf-watchdog` emergency cancel | Cache Line 1 (`EngineHeartbeatBlock`) bumps `CLOCK_MONOTONIC` `last_ts_ns` every `<= 10 ms` (`0` NTP drift false trips); graceful close writes `SHUTDOWN_CLEAN = 3`; silence `> 3_000 ms` triggers `tf-watchdog` direct broker cancel `< 5 s`. | [C20 Drill 06](C20_chaos_verification_harness.md) |
| **`RACE-08`** | Valkey vs PostgreSQL split-brain on C19 boot | `LatchVerify` evaluates the 9-cell fail-closed quorum truth table (`fail_closed_boot_lock = 1` default); `8` of `9` cells boot strictly `HaltedKilled` until 2-step TOTP re-arm. | C19 9-cell quorum matrix test |
| **`RACE-11`** | Live C09 order racing with concurrent C18 cert revocation or expiry mid-session | `CertPolicyUpdate` (`priority = 3`) executes strictly ahead of `TickL5` (`priority = 6`); Stage 10a (`< 200 ns`) blocks `Opening`/`ScaleIn` while returning `AllowRiskReducingOnly` for protective exits. | [C20 Drill 07](C20_chaos_verification_harness.md) |
| **`RACE-13`** | Live ML `5_000 µs` (`5 ms`) timeout racing with late HTTP response (`12–18 ms`) | Tokio outer shell writes `Timer::MlTimeout { req_id }` into `TFWL` WAL before pushing to `inbound_events`; `step()` removes `req_id` from `pending_ml` and runs base C04 fallback; late HTTP reply is dropped deterministically. | C09 ML timeout parity test + [Sub-Spec Section 6.3](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) |
| **`RACE-15`** | Midnight/IST boundary & US-DST MCX close shift during open positions | Strict UTC `i64` nanosecond `clock_ns` + `CLAMP_TS_AND_TAG` late-tick guard + priority-4 `RulesSpanUpdate` from C10 `America/New_York` schedule (`23:30` EDT / `23:55` EST). | C10 `2020–2030` DST test suite |
| **`RACE-16`** | PostgreSQL `60 s` live outage vs C08 ledger & C12 P0 alerts | `outbound_exec` (`4_096` slots) is physically isolated from `outbound_persist` (`32_768` slots); C09 dispatches orders `< 10 µs` while C08 spills `taken = true` trades to NVMe WAL and C12 direct-fires `P0` in `< 2 s`. | [C20 Drill 10](C20_chaos_verification_harness.md) |
| **`RACE-17`** | `kill -9` crash mid-`TFWL` binary WAL frame write | Hardware Castagnoli `CRC32C` cleanly truncates partial EOF tail (`wal_truncated_bytes`), halts `HaltedMismatch` on mid-file bit-rot (recovering from JetStream `TF_KERNEL_WAL`), and mandates C01 REST recon (`< 3.0 s`). | [C20 Drill 06](C20_chaos_verification_harness.md) + [Sub-Spec Section 2.4](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) |
| **`RACE-21` / `RACE-22`** | `Disaster SL-L` cancel-before-exit double-exit & partial-fill resize ordering | `TFWL` WAL records every `Disaster SL-L` state transition and monotonic `sl_resize_seq` verbatim; zero-divergence replay proves `0` accidental reverse positions. | [C20 Drill 15](C20_chaos_verification_harness.md) |
| **`RACE-23` / `RACE-24`** | WS failover stale-tick regression & RL policy/manifest hot-swap skew | Every `TickL5` WAL frame records `(lane_kind, monotonic_lane_epoch)` dropping stale peer ticks; `CertPolicyUpdate` pins `manifest_blake3_hex` & `dr_ope_lcb95_bps > 0` before activating any RL policy. | [C20 Drills 17 & 18](C20_chaos_verification_harness.md) |
| **`RACE-25` / `RACE-26`** | Partial `08:45 IST` broker funds fetch & concurrent Top-20 capital double-spend | Single-threaded `RACE-25` barrier requires all 3 `premarket_broker_risk_plans` (`Zerodha`, `Dhan`, `Fyers`) or holds `0` live entries; `RACE-26` reserves sequentially inside `step()` in strict decreasing `conviction_bps` order (`>= 7_500 bps`, corr `<= 0.65`, rate-limit budget). **`26` total `RACE-01..RACE-26`**. | [C20 Drills 19 & 20](C20_chaos_verification_harness.md) (`20/20` drills) |

- **Continuity Checks Across Operational Transitions:**
  - *Zero-False-Sharing Ring Handoff (`rtrb` ARM64 `Acquire`/`Release`):* `inbound_events` (`65_536 × 256 B = 16.0 MiB`) absorbs **`262.14 ms`** of peak `250,000 ticks/s` expiry burst (`64.0 MB/s`) with `0` dropped events while a single P-core drains at `>= 1,000,000 events/s` (`4.0×` burst rate).
  - *Checkpoint & Upgrade Continuity:* `CheckpointHeader::kernel_version` (`blake3(git_sha || Cargo.lock)`) mismatch cleanly discards stale binary checkpoints and rebuilds from today's `TFWL` WAL + C01 REST recon; `[u128; 4]` `ChaCha8Rng` `word_pos` restoration guarantees bit-exact post-crash PRNG continuity.
- **Performance & Cryptographic Integrity Bounds (`PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md`):**
  - *Hot-Path Latency:* Non-order `step()` **`< 10.0 µs`** p99.9 (`0` heap allocs via `dhat`); full Cluster 2B deterministic dispatch **`< 36.21 µs`** (`C19 < 10 ns + C09/C02 < 10 µs + C16 < 5 µs + C03 < 20 µs + C18 < 200 ns + C08 < 1 µs`); `SpscRing128` handoff `< 120 ns` median (`< 1.0 µs` p99.9, `>= 10M ops/s`).
  - *Conservation Laws 1, 4 & 6:* Law 1 (NTP `±5 ms` warn / `±250 ms` `FLAG_CLOCK_SKEW` + strict `(ts_ns, priority 0..7, seq_id)` total order); Law 4 (`0 paise` replay PnL difference across `10×` cross-OS runs); Law 6 (unbroken `C10 rules_snapshot_hash -> C13 dataset_snapshot_hash -> C14 fingerprint -> C18 283B Ed25519 cert -> C09 TFWL CRC32C + BLAKE3 state_hash` lineage).

---

## 9. ADRs & RFCs

### 9.1 Architecture Decision Records (`ADR-C09-*`)

#### `ADR-C09-01` — Single-Threaded Pure Functional Core (`step`) with Swappable Outer I/O Shells
- **Context:** Splitting trading logic across async microservices communicating over message brokers creates microsecond-to-millisecond race conditions, makes exact backtest parity impossible, and prevents deterministic post-mortem replay.
- **Decision:** Embed all 10 trading/risk/governance modules inside one single-threaded, pure Rust state machine (`crates/tf-kernel`) with signature `step(&mut KernelState, KernelEvent) -> SmallVec<[KernelCommand; 8]>`, bridged to async Tokio shells via 4 lock-free 128B-aligned SPSC ring buffers.
- **Alternatives Considered:** Event-driven async Tokio actors per component (rejected: nondeterministic scheduling, lock contention, impossible bit-exact replay).
- **Consequences:** Sub-10µs p99.9 latency, zero heap allocations per tick, `>= 1M` events/sec replay, and guaranteed 1:1 parity across Backtest, Train, Optimize, Paper, and Live.

#### `ADR-C09-02` — Compile-Time `syn` AST Nondeterminism Guard & `BTreeMap`-Only Kernel State
- **Context:** Relying on human code review alone fails — one accidental `HashMap` or `Instant::now()` silently destroys replay determinism and Blake3 `state_hash` parity.
- **Decision:** Enforce deterministic state via `BTreeMap`-only collections, 4-stream `ChaCha8Rng` seeded from `blake3(run_id || seed)`, and an automated `crates/arch-tests` `syn` AST walker (plus `clippy::disallowed_types/methods`) banning ambient clocks, OS RNG, `HashMap`, and all I/O crates from the pure kernel dependency graph.
- **Alternatives Considered:** Runtime determinism checks only (rejected: bugs caught too late and hard to localize).
- **Consequences:** Slight ergonomic cost (using `BTreeMap` instead of `HashMap`); mathematically airtight reproducibility enforced on every commit.

#### `ADR-C09-03` — Dual-Tier WAL Durability (Local Binary `TFWL` + NATS JetStream Mirror) & Recorded Live ML Timeouts
- **Context:** Relying solely on NATS for WAL makes local network blips fatal, whereas omitting live async ML outcomes from the WAL makes live days un-replayable.
- **Decision:** Write every live `KernelEvent` (including `Timer::MlResponse` and `5 ms` `Timer::MlTimeout`) first to a CRC32C-checksummed local NVMe `TFWL` binary WAL with periodic full-state Blake3 hashes every `10_000` events, mirrored asynchronously to NATS JetStream and archived to C13 Parquet at close.
- **Alternatives Considered:** Postgres row-per-event WAL (rejected: `100×` too slow for `250k` ticks/sec bursts).
- **Consequences:** Microsecond WAL append latency, `< 3s` crash recovery, and 100% replayable live ML fallback decisions.

### 9.2 Requests for Comments (`RFC-C09-*`)

#### `RFC-C09-01` — Multi-Shard Horizontal Scaling Across Apple Silicon Performance Cores
- **Proposal:** One pinned P-core comfortably processes `>= 1,000,000` events/sec (`4×` NSE expiry-day burst). If multi-account strategy portfolios ever approach `70%` single-core utilization, partition cleanly by independent `broker_account_id` onto shards `00..99` (each with its own P-core thread, SPSC rings, `TFWL` WAL stream, and `shard_2` namespace inside C02 `client_order_id`), preserving 100% lock-free single-threaded determinism per shard.

#### `RFC-C09-02` — Automated Binary-Search Divergence Debugger (`truefill replay bisect`)
- **Proposal:** When an offline code refactor changes behavior on a historical live WAL, `truefill replay bisect --wal <file>` compares rolling and every-`10_000`-event canonical Blake3 `state_hash` checkpoints between old and new `kernel_version`s, pinpointing the exact `seq_id`, `KernelEvent`, and mutated `KernelState` subfield where behavior diverged in `< 10 seconds`.

---

## 10. Verification & Acceptance Criteria

### 10.0 Approved Paper UI References (Replay-Parity Visual Anchors)
| Screen | Replay-Parity Caption | Preview |
|---|---|---|
| `01-1` Home — Live Money | Operator surfaces live `seq_processed`, rolling BLAKE3 `state_hash` parity, active `EXEC_HOT`/`QUORUM_PEER` lane status, and P&L reconciled verbatim to `TFWL` replay (`0 paise` diff). | ![01-1 Home Replay Parity](../design/paper/screens/01-home/01-1-home-full-page-live-money.png) |
| `02-1` Option Chain — NIFTY Live | Option-chain ladder, Greeks, and `Disaster SL-L` indicators mirror deterministic `TickL5` frames stamped with exact `monotonic_lane_epoch` (`RACE-23`). | ![02-1 Option Chain Replay Parity](../design/paper/screens/02-option-chain/02-1-option-chain-full-page-nifty-live.png) |

### 10.1 Unit & Property Tests
- [ ] `crates/arch-tests` (`syn` AST test): proves `0` occurrences of `SystemTime`, `Instant`, `Utc::now`, `thread_rng`, `getrandom`, `HashMap`, `HashSet`, `std::net`, `std::fs`, `tokio`, `reqwest`, `sqlx`, `async_nats`, or `redis` across all pure domain crates.
- [ ] Comparator property test (`50,000` random event triples): proves strict total ordering over `(ts_ns, priority 0..7, seq_id)` and exact priority precedence `KillLatch(0) < Fill(1) < ... < BarClose(7)`.
- [ ] `ChaCha8Rng` checkpoint test: proves saving/restoring `rng_word_pos` across all 4 sub-streams produces `100%` identical random draws over `1,000,000` iterations.
- [ ] `TFWL` WAL codec & CRC32C test: verifies round-trip serialization, clean EOF tail truncation on partial write, and hard failure on mid-file single-bit flip.

### 10.2 Integration & End-to-End Tests
- [ ] 10× Replay Determinism Gate: replay a 5,000,000-event multi-instrument fixture 10 times across macOS `aarch64` and Linux `x86_64` -> `100%` identical final Blake3 `state_hash`, exact emitted `KernelCommand` list, and `0 paise` PnL difference.
- [ ] Live `5 ms` ML Timeout Parity Test: inject `15 ms` stall in mock `ml-service` during live shell run -> verifies `MlTimeout` recorded in WAL, base C04 fallback taken, late reply dropped, and offline WAL replay yields identical `state_hash`.
- [ ] Broker Reconciliation Test Matrix: verifies all 4 outcomes (`Ready`, `OrphanBrokerOrder -> HaltedMismatch`, `PositionQtyDiff -> HaltedMismatch`, `KillLatchActive -> HaltedKilled`).

### 10.3 Performance & Throughput Benchmarks
- [ ] Criterion hot-path `step()` benchmark (full 10-module pipeline): `< 10 µs` p99.9 with `0` heap allocations per `TickL5`.
- [ ] Criterion single-core replay benchmark on 5M-event `TFWL` WAL: `>= 1,000,000` events/sec on Apple Silicon P-core.
- [ ] SPSC 128B ring throughput benchmark (Tokio producer -> P-core consumer): `>= 10,000,000` ops/sec with zero cache-line bouncing.

### 10.4 Chaos & Fault-Injection Drills ([C20](C20_chaos_verification_harness.md))
- [ ] Mid-session `kill -9` crash drill with 1-day WAL + checkpoint: recovers exact state and reconciles with mock C01 broker in `< 3.0 seconds`.
- [ ] `SIGSTOP` kernel freeze drill: independent `tf-watchdog` (C19) detects missed `/tf_kill_watchdog_v1` heartbeat (`watchdog_timeout_ms = 3_000` default; configurable `2_000 ms` in C20 Drill 06), cancels working mock orders within `< 5_000 ms`, and triggers P0 alert.
- [ ] Postgres + Prometheus total outage drill: `outbound_exec` continues dispatching orders/cancels `< 10 µs` with zero stalls while `outbound_metrics` drops oldest cleanly.

### 10.5 Component Definition of Done (DoD)
C09 is accepted for Phase 2 exit only when all **8 mandatory gates** from [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) pass with recorded CI artifacts:

| Gate | C09 Acceptance Proof & Command | Pass Threshold |
|---|---|---|
| **Gate 1: Spec Parity** | Exact 10-stage pipeline order, `0..7` `KernelEvent` priorities, `4` SPSC ring capacities, 30B `TFWL` wire layout + `flags` bits, `3` Postgres tables, `tf:c09:*` keys, `tf.kernel.wal.*` subjects, and `14` config bounds match C09 & [C09 Sub-Spec](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) 1:1. | `0` wire/schema drift |
| **Gate 2: Code Hygiene** | `cargo fmt --all -- --check`; `0` `.unwrap()`/`.expect()`/`panic!`/`exit()`/`await_holding_lock`; all kernel spans attach `decision_id`, `client_order_id`, `broker_tag`, `strategy_id`, `mode`; `thiserror 2.0` error enums. | `0` hygiene violations |
| **Gate 3: Static, Arch & Deny** | `make check` (`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p arch-tests` [`ARCH-01`..`ARCH-14`, incl. `ARCH-01` AST determinism, `ARCH-02` 2-crate `unsafe` allowlist, `ARCH-08` 5-arg `Kernel::new`, `ARCH-11` zero `tf-sys-apple` edge, `ARCH-13` C22/fleet lease guards, `ARCH-14` `IntradayMisOrder` & zero-CAS invariant], `cargo deny check`) green on macOS ARM64 & Linux CI. | `0` warnings; `14/14` `arch-tests` pass |
| **Gate 4: Unit & Property** | `cargo test -p tf-kernel --lib`: `50_000`-triple `EventSortKey` `proptest`, `1_000_000`-draw 4-stream `ChaCha8Rng` `word_pos` restore test, `TFWL` CRC32C EOF-truncate vs mid-file bit-flip test, and `10×` 5M-event cross-OS (`aarch64` vs `x86_64`) bit-exact BLAKE3 replay (`make parity`). | `100%` bit-exact; `0 paise` delta |
| **Gate 5: Real-Infra Integration** | `make check-migrations` (reversible PG17 `up -> down -> up`), JetStream `TF_KERNEL_WAL` `DiscardNew` + `Nats-Msg-Id` reconciliation, `5_000 µs` live ML timeout WAL parity test, 4-outcome broker recon matrix, and `tf-cli replay bisect` `< 10 s` 1-bp mutation test. | `100%` real-infra green |
| **Gate 6: Benchmarks & Zero-Alloc** | `cargo bench -p tf-kernel -- c09_full_dispatch` (`< 36.21 µs` full Cluster 2B; `< 10.0 µs` non-order `step()`), `>= 1,000,000 events/s` single-core replay, `>= 10M ops/s` `SpscRing128`, and `dhat` (`0` heap allocs/`TickL5`). | `0` allocs/tick; SLAs met |
| **Gate 7: Docs & OpenAPI Contracts** | `make contracts` (`api-gateway --dump-openapi` + TS SDK diff == `0`) covering `/api/v1/kernel/*`; ADR/RFC index synchronized; zero broken relative markdown links. | `0` OpenAPI/UI diff |
| **Gate 8: Solo-Ops & Chaos Drills** | `tf_c09_*` Prometheus metrics wired, C12 `P0`/`P1` backpressure & recon alerts verified, and `make chaos` / `make verify` (`tf-chaos-runner`) passes [C20 Drills 06, 07, and 10](C20_chaos_verification_harness.md) (`< 3.0 s` `kill -9` recovery, `< 5.0 s` `SIGSTOP` watchdog cancel, `60 s` DB pause isolation). | `100%` drills green |

---

## 11. Traversal

- **Previous:** [C08 — Decision Ledger & Post-Exit RL](C08_decision_ledger_post_exit_rl.md) | **Next:** [C10 — Bi-Temporal Market Rules Ledger](C10_bitemporal_market_rules_ledger.md)
- **Deep Recursive Sub-Spec:** [C09 Sub-Spec — Kernel WAL Wire Format, SPSC Memory Proofs & Deterministic Replay](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)
- **Implementation Plan & Beads:** [P2 — C09 Kernel / C18 Certs / C19 Kill](../implementation_plan/phase2/P2_f4_c09_deterministic_kernel.md) (`tf-p2-f4`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Performance & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md)
- **Connected:** [C01 Broker Gateway](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C04 Strategies](C04_automated_strategy_discovery.md) | [C05 ML](C05_strategy_ml_runtime_management.md) | [C06 Regime](C06_market_regime_engine.md) | [C07 Position Mgmt](C07_position_management.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C13 Lakehouse](C13_medallion_data_pipeline.md) | [C14 Registry](C14_permutation_search_registry.md) | [C15 Compute](C15_apple_silicon_compute_engine.md) | [C16 Constraints](C16_user_constraints_policy_engine.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](C19_failsafe_kill_switch.md) | [C20 Chaos](C20_chaos_verification_harness.md) | [UI Command Center](UI_operator_command_center.md)
