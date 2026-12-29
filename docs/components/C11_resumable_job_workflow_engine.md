# C11 — Durable Async Resumable Job & Workflow Engine

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C11` |
| **Build Phase** | Phase 1 (Core Checkpoints, DAG, Priority Lanes), expanded in Phases 2–4 |
| **Primary Crates** | Extends `rust-app-scaffold/crates/app-jobs` (`crates/app-jobs`) in-place |
| **Helper Modules** | `app_jobs::{schema, checkpoint, fenced_lease, cron_dsl, dag, lanes, backoff, worker}` |
| **Service Binary (`tf-*`)** | `tf-event-worker` (`services/event-worker`, Lanes 1–2), `tf-research-worker` (`services/research-worker`, Lane 3), `tf-api-gateway` (`services/api-gateway`, `JobsView` API) |
| **Docker Container / macOS `launchd` Daemon** | Docker `truefill-event-worker`, `truefill-api-gateway` \| Native macOS E-core + Metal `com.truefill.research-worker` (`~/Library/LaunchAgents/com.truefill.research-worker.plist`, `QOS_CLASS_UTILITY = 0x11`) |
| **SeaORM Migration ID(s)** | `m0010_tf_c11_jobs_and_c12_alerts.rs` (`crates/app-migrations`, anchored at `FACTORY_ANCHOR`; extends `app_jobs` with 4 C11 tables: `job_dag_runs`, `jobs`, `job_dag_edges`, `job_dlq` alongside 5 C12 alert tables) |
| **Lint Policy** | `100% #![forbid(unsafe_code)]`; zero `.unwrap()` / `.expect()` / `panic!` / `unimplemented!` / `await_holding_lock` / `exit` / `dbg_macro` via `[lints] workspace = true` (`research-worker` live-broker/cert isolation enforced by `crates/arch-tests` `ARCH-04`) |
| **Profitability Pillar** | Primary: **(D) Solo-Ops Automation** \| Secondary: **(C) Capital Survival & Tail Protection** ([Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Governing Cross-Cutting Specs** | [Async Eventing, Jobs & External Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) \| [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) \| [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) |
| **Deep Recursive Sub-Spec** | [C10 / C11 / C12 / C13 Sub-Spec — Rules, Jobs, Alerts & Lakehouse Spec](subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) |
| **Implementation Plan & Beads** | [P1 — C11 Jobs & C12 Alerting](../implementation_plan/phase1/P1_f2_f3_c11_jobs_and_c12_alerts.md) (`tf-p1-f2`) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Scaffold Reuse** | `app-jobs` (`FOR UPDATE SKIP LOCKED`, retries, stale-lock recovery, `JobsView` UI, seam `S7` guards), `app-pools`, `app-db`, `app-migrations`, `app-audit`, `app-cache`, `app-events`, `app-http`, `truefill-db` (`PostgreSQL 17`), `truefill-redis` (`Valkey 8.1`), `truefill-nats` (`NATS 2.15`), `truefill-prometheus` |
| **Upstream Deps** | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md), [C15 Apple Silicon Compute](C15_apple_silicon_compute_engine.md) |
| **Downstream Users** | All components `C01`–`C23` (pre-market DAG, C22 daily/weekly screener, **C23 `02:45 IST` nightly coverage/gap/health scan & `08:40 IST` pre-market readiness refresh**, host-scaled Bronze `7d`/`14d`/`30d` prune & `ZSTD(15)` cold compaction, `90d`/`180d` PG cold offload, post-exit counterfactuals, AutoFactory, tax reconciliation, alert failover) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Plain-English Problem Statement & Core Promise
TrueFill runs dozens of background tasks every trading week. Some finish in two seconds (daily broker login, ban-list sync, SPAN file fetch); others run for six hours (multi-year [L5 Orderbook Depth](../GLOSSARY.md) backfills, [C04](C04_automated_strategy_discovery.md) strategy discovery sweeps, [C05](C05_strategy_ml_runtime_management.md) machine-learning training, [C08](C08_decision_ledger_post_exit_rl.md) post-exit [Counterfactual Analysis](../GLOSSARY.md), and [C17](C17_autonomous_alpha_loop.md) overnight research loops). Without durable state, two severe failures occur:
1. **Wasted Compute on Crashes:** A 6-hour optimization job that crashes at 92% progress due to a macOS reboot or memory spike restarts from 0%, losing an entire night of research.
2. **Live Trading Interference:** Heavy background compression or GPU training running during NSE/BSE/MCX market hours competes for CPU, unified memory, and NVMe bandwidth, causing tail-latency spikes inside the [C09 Unified Deterministic Kernel](C09_unified_deterministic_kernel.md).

**C11 upgrades `rust-app-scaffold`'s native `app-jobs` crate into a crash-proof, mid-job checkpointed, market-calendar-aware workflow engine.** Every long job saves typed progress cursors in PostgreSQL 17, resumes cleanly from the exact last committed unit after any crash, obeys directed acyclic graph (DAG) parent-child dependencies, skips Indian market holidays via [C10](C10_bitemporal_market_rules_ledger.md), and **automatically pauses heavy Lane 3 compute before live market open**.

### 1.2 Target User Stories & Operational Scenarios
- **Automated Pre-Market Readiness:** As a solo operator, I want the entire **Daily Pre-Market DAG** to trigger at `NSE_OPEN-30m` (`08:45 IST` on regular NSE days, `08:30 IST` for early prep), skip exchange holidays automatically, isolate a single broker login failure without halting healthy brokers, and trigger a single `09:00 IST` green-light readiness card via [C12](C12_notification_alerting_engine.md).
- **Zero-Waste Crash Recovery:** As a quant researcher, I want a 10,000-trial [WFO](../GLOSSARY.md) sweep or multi-year Parquet compaction job that dies at trial `8,450` to resume automatically at trial `8,451` with zero duplicate writes.
- **Protected Live Trading Headroom:** As a live trader, I want heavy Lane 3 jobs to yield cooperatively before NSE pre-open (`09:00 IST`) and automatically resume after market close (`NSE_CLOSE+15m`) so Performance Cores stay 100% dedicated to live ticks and order execution.
- **Single-Click Inspection & Replay:** As an operator supervising the [UI Command Center](UI_operator_command_center.md), I want live progress percentages, estimated completion times, pause/resume/cancel controls, and one-click replay of Dead-Letter Queue (DLQ) jobs.

### 1.3 Measurable Operational Outcomes
| Outcome | Baseline Without C11 | Target With C11 |
|---|---|---|
| Lost work after mid-job crash | Up to 100% of job runtime | `<= 1` checkpoint unit (`< 60 seconds` of work) |
| Live-kernel p99 jitter caused by Lane 3 jobs | Unbounded spikes (`> 5 ms`) | `0 µs` impact (Lane 3 paused before `PRE_OPEN`) |
| Duplicate runs on double-click or host wake | Frequent race conditions | `0` (unique `idempotency_key` + `COALESCE_LATEST`) |
| Pre-market manual intervention steps | 6+ manual scripts daily | `0` on normal trading days |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Per [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), **C11** is the operational backbone of **Pillar (D) Solo-Ops Automation** and **Pillar (C) Capital Survival & Tail Protection**, compressing weekday operator overhead strictly to **`<= 15 min/day`**:

1. **Zero-Babysitting 24-Hour Indian Market Cycle:** Orchestrates all **`18` external data updaters** (`+4` circular watchers `#15–#18` polling at `07:30 IST` + hourly intraday per [SUB-C10-HIST-2021-2026](subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md)), the `08:30 IST` Pre-Market DAG, the **`08:45:00 IST` per-broker risk derivation cron (`sys.premarket_risk_derive`)**, intraday Lane 1 reconciliation/margin/expiry cutoffs, **`15:05/15:00/22:55 IST` hard auto-flat jobs** (mandatory flat `15:10/15:05/23:00 IST`), `15:45–18:00 IST` EOD audit/compaction/counterfactual/tax syncs, `20:00–08:40 IST` overnight [C17](C17_autonomous_alpha_loop.md) AutoFactory discovery, US-DST-aware MCX post-close compaction, nightly encrypted backups, and weekly Sunday restore drills without manual scripts.
2. **Protecting Live Alpha From Background Jitter:** Hard cooperative preemption at `08:45 IST` (`NSE_OPEN - 30m`, following C17's `08:40 IST` soft-stop) plus immediate runtime pause on [C15](C15_apple_silicon_compute_engine.md) `MEMORYPRESSURE_CRITICAL` or [C13](C13_medallion_data_pipeline.md) `< 15.0%` NVMe keeps Apple Silicon Performance Cores `100%` isolated for [C09](C09_unified_deterministic_kernel.md)'s `< 36.21 µs` live dispatch path.
3. **Preserving Overnight Research & Capital Continuity:** Fenced `lease_token` `CheckpointCursor` persistence across all 8 long-running job families caps lost compute at `<= 1` checkpoint unit (`< 60 s`) on crashes, while `DEGRADED_CONTINUE` DAG isolation keeps `4/5` healthy brokers compounding even when one broker suffers a morning auth failure.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C11-*`)
- **`FR-C11-01` — Typed Mid-Job Checkpointing & Fenced Idempotent Resume:** Every long-running job commits a strongly typed JSON `CheckpointCursor` (with schema version and `progress_pct` in `[0.00..100.00]`) inside PostgreSQL 17 using a monotonic `lease_token` fencing check. On worker crash or stale-lock takeover, the next worker resumes strictly from the next uncommitted work unit with zero duplicate side effects.
- **`FR-C11-02` — Directed Acyclic Graph (DAG) Workflow Orchestration & Partial-Failure Degraded-Continue Policy:** Support fan-out (`A -> [B, C, D]`), fan-in (`[B, C, D] -> E`), cycle rejection at DAG registration time, conditional holiday short-circuiting (`SKIPPED_HOLIDAY`), and per-edge failure semantics (`HardBlock` halts downstream nodes; `DegradedContinue` isolates a failed node while healthy branches proceed). In the `08:30 IST` Pre-Market DAG (verified by [C20 Drill 11](C20_chaos_verification_harness.md)), each broker auth node (`Dhan=1`, `Zerodha=2`, `Fyers=3`) uses `DEGRADED_CONTINUE`: if `Fyers(3)` fails all retries, it is marked `OFFLINE` in [C01](C01_broker_gateway_market_data.md) (`0` leaked orders) with a [C12](C12_notification_alerting_engine.md) `P0` alert naming `Fyers(3)`, while the remaining `2/3` healthy brokers complete margin/account-state sync, kernel hydration, and L5 WS subscription before `09:00 IST` (`DEGRADED_SUCCEEDED`). Mid-morning recovery runs a standalone **Lane 1 (`CriticalOps`) re-auth job** that transitions `Fyers(3)` back `ONLINE` cleanly with **zero restart** of `trading-engine`.
- **`FR-C11-03` — Market-Calendar Cron DSL (Coupled to C10):** Schedule recurring jobs and DAGs using an explicit Indian market-relative DSL evaluated daily against [C10](C10_bitemporal_market_rules_ledger.md) (`NSE_OPEN-30m`, `NSE_CLOSE+15m`, `MCX_CLOSE+10m` with US-DST awareness, `TRADING_DAYS_ONLY`, `EXPIRY_DAY_ONLY`, `SKIP_HOLIDAYS`, plus catch-up mode `COALESCE_LATEST` or `RUN_EACH`).
- **`FR-C11-04` — Three Priority Lanes & Live-Market Protection:**
  - **Lane 1 (`CriticalOps`, Never Paused):** Broker TOTP/OAuth re-auth (including mid-morning recovery of an `OFFLINE` broker without engine restart), live margin/position reconciliation, live tick-gap backfill, [C12](C12_notification_alerting_engine.md) P0/P1 notification failover retries.
  - **Lane 2 (`MarketLifecycle`, Session-Orchestrated):** Pre-market instrument/SPAN/ban/corporate-action syncs, [C22 Screener](C22_autonomous_instrument_screener.md) daily (`16:45 IST`) & weekly (`Sunday 18:00 IST`) universe refresh DAGs, EOD [Medallion Lakehouse](../GLOSSARY.md) `CompactL5Codec` v2 compaction, `host_probe`-scaled Bronze **`7d` (`<= 300 GB`) / `14d` (`301–600 GB`) / `30d` (`> 600 GB`)** prune & `ZSTD(15)` cold compaction DAG, `90d`/`180d` PostgreSQL cold Parquet offload DAG (`C21` tax tables permanently online, `< 50 MB/yr`), [C08](C08_decision_ledger_post_exit_rl.md) post-exit horizon trackers, and nightly [C21](C21_indian_itr_tax_accounting.md) tax ledger syncs.
  - **Lane 3 (`HeavyResearch`, Auto-Pausable):** [C02](C02_oms_l5_simulator.md) optimization sweeps, [C04](C04_automated_strategy_discovery.md) strategy discovery, [C05](C05_strategy_ml_runtime_management.md) ML/RL training, [C17](C17_autonomous_alpha_loop.md) AutoFactory loops. Enforces `host_probe`-adaptive worker count and RSS RAM ceilings, and **auto-pauses on a coordinated pre-market timeline plus immediate runtime pressure & battery guards**:
    1. **`08:40 IST` (`C17` Soft-Stop):** [C17 AutoFactory](C17_autonomous_alpha_loop.md) stops queueing new overnight trials (`c17.preempt_before_open_ist = "08:40"`), drains its active micro-batch, checkpoints, and releases Unified Memory.
    2. **`08:45 IST` (`NSE_OPEN - 30m`, `C11` Cooperative Pause):** C11 enforces cooperative pause (`30 s` grace) across all `RUNNING` Lane 3 jobs ahead of the `08:55 IST` pre-open gate and `09:00 IST` `PRE_OPEN` (unless `c11.lane3.allow_ecore_live_override = true`, in which case [C15](C15_apple_silicon_compute_engine.md) pins threads strictly to Efficiency Cores via `ThreadQosRole::BatchResearch` / `QOS_CLASS_UTILITY` and disables Metal GPU dispatch).
    3. **Immediate Runtime Pressure & AC-Only Battery Guard (Any Hour):** C11 pauses Lane 3 **immediately** whenever [C15](C15_apple_silicon_compute_engine.md) publishes `MEMORYPRESSURE_CRITICAL` on NATS `tf.compute.telemetry`, [C13](C13_medallion_data_pipeline.md) reports Valkey `tf:lakehouse:disk:free_pct < 15.0` (with `< 20.0%` triggering `DISK_CAP_WARNING` `P1` and verified `host_probe`-scaled `7d`/`14d`/`30d` Bronze prune), **OR** when `crates/tf-compute::host_probe` detects `is_battery_powered && is_fanless_laptop` running on **battery power** (`c11.lane3.ac_only_on_battery_guard = true` defers/pauses Lane 3 until AC adapter power is restored).
- **`FR-C11-05` — Cooperative Pause Escalation Protocol:** At `NSE_OPEN - 30m` (`08:45 IST`), on `MEMORYPRESSURE_CRITICAL` (`tf.compute.telemetry`), on `tf:lakehouse:disk:free_pct < 15.0`, or on operator pause, C11 sets `pause_requested = true` and emits `PAUSE_LANE` on `tf.jobs.control.3`. Workers check the cancellation token between work units, flush their checkpoint, and exit cleanly within `c11.preempt.cooperative_grace_secs` (`30 s`). If a Lane 3 subprocess does not yield within `30 s`, the supervisor sends `SIGTERM`, waits `c11.preempt.sigterm_to_sigkill_secs` (`10 s`), and then sends `SIGKILL`, leaving the last committed checkpoint intact for post-close resume.
- **`FR-C11-06` — Pre-Flight & Continuous NVMe Free-Space & Memory-Pressure Guard:** Before claiming any disk-writing job (Backfill, Compaction, C05 Training, C17 AutoFactory) and before every checkpoint flush, workers evaluate both local `statvfs()` and [C13](C13_medallion_data_pipeline.md)'s Valkey gauge `tf:lakehouse:disk:free_pct`, while `research-worker` subscribes continuously to [C15](C15_apple_silicon_compute_engine.md)'s NATS `tf.compute.telemetry`. If `tf:lakehouse:disk:free_pct < c11.disk.nvme_min_free_pct` (`15.0`), C11 auto-pauses all Lane 3 and non-critical disk-writing Lane 2 jobs immediately and emits a `P1` alert via [C12](C12_notification_alerting_engine.md) (resuming only at `>= 17.0%`). If `tf.compute.telemetry` emits `MEMORYPRESSURE_CRITICAL`, C11 pauses Lane 3 immediately (resuming only once memory pressure returns to `NORMAL` for `30 s`).
- **`FR-C11-07` — Idempotency, Exponential Backoff with Full Jitter & Dead-Letter Queue (DLQ):** Enforce unique `idempotency_key` deduplication across active and recent jobs. Retry transient failures using exact capped exponential backoff with jitter: `delay_secs = min(c11.retry.max_delay_secs, 2^attempt * c11.retry.base_delay_secs) + uniform(0.0, c11.retry.jitter_max_ms / 1000.0)` with max `5` retries for Lanes 1–2 and `3` retries for Lane 3. Quarantine permanently failed or poison-pill jobs into `job_dlq` and emit `P1` (Lanes 1–2) or `P3` (Lane 3) via [C12](C12_notification_alerting_engine.md).
- **`FR-C11-08` — Operator Control & Real-Time Observability:** Expose REST endpoints and NATS progress events (`tf.jobs.events`) powering `JobsView` in [UI Command Center](UI_operator_command_center.md) for live progress bars, ETA computation, pause/resume/cancel, retry-from-checkpoint, DLQ payload inspection, and replay.

### 2.2 Non-Functional Requirements (`NFR-C11-*`)
| Requirement ID | Metric | Exact Target | Measurement Method |
|---|---|---|---|
| `NFR-C11-01` | Checkpoint commit latency | `< 5 ms` p99 (`< 15 ms` p99.9) | Prometheus histogram `tf_c11_checkpoint_commit_ms` |
| `NFR-C11-02` | Duplicate execution of committed checkpoint unit | `0` | Transactional `FOR UPDATE SKIP LOCKED` + `lease_token` fencing test |
| `NFR-C11-03` | Lane 1 job claim-to-start latency | `< 250 ms` p99 | `started_at - created_at` histogram on Lane 1 queue |
| `NFR-C11-04` | Cooperative Lane 3 pause reaction time | `< 10 s` target (`<= 30 s` grace, `<= 40 s` hard `SIGKILL` ceiling) | Market-open transition integration test |
| `NFR-C11-05` | Stale lease recovery detection time | `<= 90 s` after dead worker's last heartbeat | Crash-injection test with `SIGKILL` |
| `NFR-C11-06` | Sustained concurrent active jobs | `>= 500` queued / `>= 12` active workers on single Postgres 17 node | Load benchmark with `< 15%` Postgres CPU |
| `NFR-C11-07` | NVMe free-space protection floor | `>= 15.0%` free space preserved | Pre-flight & mid-job disk-pressure test |

### 2.3 Complete Configuration Parameter Contract
Every configurable parameter in C11 is validated at service startup; any out-of-range value aborts boot with a structured configuration error (`ConfigValidationError`).

| Parameter Key | Type | Default | Unit | Valid Range `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `c11.lease.heartbeat_interval_secs` | `u32` | `30` | seconds | `[5..60]` | Inclusive; worker extends lease every `N` seconds. Must satisfy `stale_takeover_secs >= 3 * heartbeat_interval_secs`. |
| `c11.lease.stale_takeover_secs` | `u32` | `90` | seconds | `[30..600]` | Inclusive; job becomes reclaimable when `NOW() > lease_expires_at` (`heartbeat_at + stale_takeover_secs`). |
| `c11.retry.base_delay_secs` | `u32` | `2` | seconds | `[1..30]` | Inclusive; exponent base multiplier in `min(max_delay, 2^attempt * base_delay) + jitter`. |
| `c11.retry.max_delay_secs` | `u32` | `300` | seconds | `[30..3600]` | Inclusive; hard cap on deterministic exponential portion before adding uniform jitter. |
| `c11.retry.jitter_max_ms` | `u32` | `1000` | milliseconds | `[0..5000]` | Inclusive; `0` disables jitter (used only in deterministic unit tests); runtime adds `rand(0..=jitter_max_ms)`. |
| `c11.retry.max_attempts_lane1_2` | `u16` | `5` | attempts | `[1..10]` | Inclusive; attempt count starts at `1`. When `attempt >= max_attempts_lane1_2` fails, row moves to `job_dlq`. |
| `c11.retry.max_attempts_lane3` | `u16` | `3` | attempts | `[1..10]` | Inclusive; when `attempt >= max_attempts_lane3` fails, row moves to `job_dlq` with `P3` alert. |
| `c11.retry.poison_pill_crash_limit` | `u16` | `3` | crashes | `[2..5]` | Inclusive; consecutive hard worker deaths (stale lease expiry without error message) at `== limit` force immediate DLQ quarantine. |
| `c11.preempt.cooperative_grace_secs` | `u32` | `30` | seconds | `[5..120]` | Inclusive; timer starts when `pause_requested` is set; at `== grace_secs` supervisor sends `SIGTERM`. |
| `c11.preempt.sigterm_to_sigkill_secs` | `u32` | `10` | seconds | `[3..30]` | Inclusive; elapsed seconds after `SIGTERM` before supervisor sends `SIGKILL`. |
| `c11.disk.nvme_min_free_pct` | `f64` | `15.0` | percent | `[5.0..40.0]` | Strictly-below trigger (`free_pct < min_free_pct` trips guard); auto-resumes only after `free_pct >= min_free_pct + 2.0` hysteresis. |
| `c11.lane1.max_workers` | `u16` | `4` | workers | `[1..16]` | Inclusive; concurrency slots inside `services/event-worker` dedicated solely to Lane 1. |
| `c11.lane2.max_workers` | `u16` | `6` | workers | `[1..32]` | Inclusive; concurrency slots inside `services/event-worker` dedicated solely to Lane 2. |
| `c11.lane3.max_workers` | `u16` | `2` | workers | `[1..8]` | Inclusive; concurrency slots inside `services/research-worker` dedicated solely to Lane 3. |
| `c11.lane3.max_rss_mib` | `u64` | `16384` | MiB | `[2048..65536]` | Inclusive; if process RSS `> max_rss_mib` for `5` consecutive seconds, supervisor triggers cooperative checkpoint-and-restart. |
| `c11.lane3.allow_ecore_live_override` | `bool` | `false` | flag | `[false..true]` | When `false`, Lane 3 is 100% paused during active exchange hours; when `true`, runs strictly on E-cores with `0` Metal GPU threads. |
| `c11.lane3.ac_only_on_battery_guard` | `bool` | `true` | flag | `[false..true]` | When `host_probe` reports a battery-powered fanless laptop (e.g., M2 Air), pauses/defers Lane 3 immediately on battery power (`IOPSCopyPowerSourcesInfo`); resumes only after AC power is attached. |
| `c11.poll.lane1_interval_ms` | `u32` | `100` | milliseconds | `[25..500]` | Inclusive; fallback poll interval when NATS wake signal is absent. |
| `c11.poll.lane2_interval_ms` | `u32` | `500` | milliseconds | `[100..5000]` | Inclusive; fallback poll interval for Lane 2. |
| `c11.poll.lane3_interval_ms` | `u32` | `2000` | milliseconds | `[500..15000]` | Inclusive; fallback poll interval for Lane 3. |
| `c11.checkpoint.max_payload_bytes` | `u32` | `65536` | bytes | `[4096..262144]` | Inclusive; checkpoint JSON exceeding limit fails validation before SQL write to prevent Postgres TOAST bloat. |

---

## 3. Out of Scope

### 3.1 Explicit Non-Goals & Component Ownership Boundaries
- **Sub-Millisecond Live Market Data or Order Execution:** Owned exclusively by [C01 Broker Gateway](C01_broker_gateway_market_data.md) and [C09 Unified Deterministic Kernel](C09_unified_deterministic_kernel.md). Live ticks and orders never touch PostgreSQL job queues.
- **Trading Strategy Logic, Feature Computation & ML Algorithms:** Owned by [C04](C04_automated_strategy_discovery.md), [C05](C05_strategy_ml_runtime_management.md), [C06](C06_market_regime_engine.md), and [C17](C17_autonomous_alpha_loop.md). C11 orchestrates execution, retries, and checkpoints; it treats job math as a trait implementation.
- **Alert Channel Delivery & Escalation Logic:** Owned by [C12 Notification & Alerting Engine](C12_notification_alerting_engine.md). C11 provides the durable Lane 1 retry substrate and emits lifecycle alerts onto NATS.
- **Holiday & Exchange Timing Authority:** Owned by [C10 Bi-Temporal Market Rules Ledger](C10_bitemporal_market_rules_ledger.md). C11 queries C10; it never hardcodes Indian holiday lists or MCX DST rules.

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
Every operational assumption is converted into an explicit startup or continuous runtime verification check:

| Precondition ID | Explicit Precondition | Exact Verification Check | Enforcement Cadence | Deterministic Failure Action |
|---|---|---|---|---|
| `PRE-C11-01` | PostgreSQL 17 supports `FOR UPDATE SKIP LOCKED` and required C11 migrations are applied | Query `server_version_num >= 170000` and verify schema migration version in `seaql_migrations` | Boot (blocking) | Abort worker startup with exit code `78` (`EX_CONFIG`) and structured log |
| `PRE-C11-02` | [C10](C10_bitemporal_market_rules_ledger.md) calendar tables are populated for the current and next 30 calendar days | Call `C10Calendar::verify_coverage(today, today + 30d)` | Boot + daily `00:05 IST` | Emit `P0` alert via C12; suspend automatic cron schedule firing until calendar is synced |
| `PRE-C11-03` | Every registered Lane 3 job implements cooperative checkpointing | Compile-time trait bound `J: ResumableJob + Send + Sync` plus startup registry assertion that `supports_checkpoint() == true` for Lane 3 | Compile-time + Boot | Reject job registration at startup; never execute uncheckpointed Lane 3 work |
| `PRE-C11-04` | Registered DAG templates contain zero dependency cycles | Run Kahn's topological sort across all `job_dag_edges` definitions on load | Boot + DAG upsert | Reject cyclic DAG with `DagCycleDetected { nodes }` error |
| `PRE-C11-05` | Host clock is synchronized within `500 ms` of UTC via NTP | Check `chrony` / macOS `sntp` drift via health probe (`abs(drift_ms) <= 500`) | Every `60 s` | Emit `P1` alert via C12; pause market-relative cron triggers if drift `> 5000 ms` |
| `PRE-C11-06` | Local NVMe storage has `>= 15.0%` free capacity and Unified Memory is not in `CRITICAL` pressure | Check both `statvfs(lakehouse_data_dir)` / Valkey `tf:lakehouse:disk:free_pct >= 15.0` AND C15 `tf.compute.telemetry` (`!= MEMORYPRESSURE_CRITICAL`) | Pre-claim + every `30 s` + event-driven NATS | Auto-pause Lane 3 immediately (and disk-writing Lane 2 jobs on NVMe `< 15.0`); emit `P1` alert via C12 |
| `PRE-C11-07` | Valkey 8 and NATS JetStream are reachable for fast control/wake signals | `PING` Valkey and check NATS JetStream stream `TF_JOBS` | Boot + every `10 s` | If NATS/Valkey drop transiently, degrade seamlessly to Postgres polling intervals (`c11.poll.*`) and emit `P1` |

---

## 5. Omissions & Planned Deferrals

### 5.1 Confirmation of Zero v1 Spec Omissions
All v1 functional requirements (`FR-C11-01` through `FR-C11-08`), database schemas, claim SQL, typed checkpoint cursors for all 8 long-running TrueFill job families, Market-Calendar Cron DSL grammar, lane resource quotas, cooperative pause/kill escalation, NVMe free-space guard, **weekend closed-loop DAGs (Loop 1 Sim-to-Paper-to-Live Auto-Calibration, Loop 2 Offline RL + DR-OPE, Loop 3 `JournalLearningBrief`, and cold `>180d` `ZSTD(19)` compaction + `>90d` `ATM ± 6` outer-wing aging)**, and DLQ replay mechanics are completely specified in v1 with zero open placeholders.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Third-Party External Workflow Orchestrators (Temporal / Airflow / Prefect):** Permanently excluded to keep the platform 100% pure Rust on `rust-app-scaffold`.
- **Distributed Worker Addressability & Read-Only DAG UI (Included in v1):** `jobs.worker_id` already encodes `{hostname}:{service}:{pid}` and `JobsView` renders interactive read-only DAG status graphs and live log tails version-controlled in Rust/TOML — zero external scheduler required.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates, Modules & Service Ownership
| Crate / Service | Module Path | Exact Responsibility |
|---|---|---|
| `crates/app-jobs` | `src/schema.rs` | SeaORM entities & raw SQL queries for `jobs`, `job_dag_runs`, `job_dag_edges`, `job_dlq`, `job_schedules` |
| `crates/app-jobs` | `src/checkpoint.rs` | Typed `CheckpointCursor` enum, JSON size guard (`<= 65536` bytes), fenced transactional commit helper |
| `crates/app-jobs` | `src/cron_dsl.rs` | Market-Calendar Cron DSL parser, validator, and C10 next-fire resolver (`NSE_OPEN-30m`, `MCX_CLOSE+10m`) |
| `crates/app-jobs` | `src/dag.rs` | Kahn topological validator, fan-out/fan-in resolver, `HardBlock` vs `DegradedContinue` edge evaluator |
| `crates/app-jobs` | `src/lanes.rs` | `PriorityLane` scheduler, `LaneQuota` enforcer, live-market preemption monitor, NVMe disk guard |
| `crates/app-jobs` | `src/backoff.rs` | Capped exponential backoff with full jitter & poison-pill crash classifier |
| `crates/app-jobs` | `src/worker.rs` | Generic worker runtime loop, heartbeat refresher (`30 s`), cooperative cancellation token, `SIGTERM`/`SIGKILL` supervisor |
| `services/event-worker` | `src/main.rs` | Hosts Lane 1 (`4` workers) + Lane 2 (`6` workers) + Market-Calendar Scheduler + Stale-Lock Reaper |
| `services/research-worker` | `src/main.rs` | Hosts Lane 3 (`2` workers) natively on macOS ARM64 with C15 E-Core/Metal hooks and `16384 MiB` RSS guard |
| `services/api-gateway` | `src/routes/jobs.rs` | OpenAPI 3.1 REST endpoints for `JobsView` (list, DAG status, pause, resume, cancel, DLQ replay) |

### 6.2 Exact Rust Structs, Enums & Traits

#### Core Types, Lanes & Market-Calendar Cron DSL
```rust
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// Canonical TrueFill shared primitives (tf-core):
// InstrumentId = "{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}"
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(transparent)]
pub struct InstrumentKey(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(transparent)]
pub struct Price(pub i64); // Scaled by 10_000 (₹1.0000 = 10_000)

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(transparent)]
pub struct Paise(pub i64); // Monetary total (₹1.00 = 100)

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum BrokerId { Dhan = 1, Zerodha = 2, Fyers = 3, Sim = 255 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(i16)]
pub enum PriorityLane {
    CriticalOps = 1,     // Never auto-paused; max_workers=4; max_retries=5
    MarketLifecycle = 2, // Session-orchestrated; max_workers=6; max_retries=5
    HeavyResearch = 3,   // Auto-paused in live market; max_workers=2; max_retries=3
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaneQuota {
    pub lane: PriorityLane,
    pub max_workers: u16,
    pub max_retries: u16,
    pub max_rss_mib: Option<u64>,     // Some(16384) for Lane 3; None for Lanes 1-2
    pub preempt_on_market_open: bool, // false for Lanes 1-2; true for Lane 3
    pub cpu_qos: ThreadQosRole,       // InteractiveBackground (Lanes 1-2, 0x19) | BatchResearch (Lane 3, 0x11)
}

// Re-exported from crates/tf-compute (C15): InteractiveBackground = 2 (0x19), BatchResearch = 3 (0x11)
pub use tf_compute::ThreadQosRole;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobState { Queued, WaitingDeps, Running, Paused, Retrying, Succeeded, DeadLetter, Cancelled, SkippedHoliday }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DagFailurePolicy { HardBlock, DegradedContinue }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CatchUpPolicy { CoalesceLatest, RunEach }
```

#### Formal Market-Calendar Cron DSL Grammar (EBNF)
```ebnf
schedule_expr  ::= anchor [ offset ] *( ";" modifier ) ;
anchor         ::= "NSE_OPEN" | "NSE_CLOSE" | "NSE_PRE_OPEN"
                 | "BSE_OPEN" | "BSE_CLOSE"
                 | "MCX_OPEN" | "MCX_CLOSE"
                 | "FIXED_IST(" HH ":" MM ")" ;
offset         ::= ("+" | "-") digits ("m" | "h") ;
modifier       ::= "TRADING_DAYS_ONLY"
                 | "EXPIRY_DAY_ONLY"
                 | "SKIP_HOLIDAYS"
                 | "EXCHANGE=" ("NSE" | "BSE" | "MCX")
                 | "CATCHUP=" ("COALESCE_LATEST" | "RUN_EACH") ;
```
Concrete canonical examples validated by `crates/app-jobs/src/cron_dsl.rs`:
- Pre-Market DAG: `NSE_OPEN-30m;TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE;CATCHUP=COALESCE_LATEST` (fires at `08:45 IST` on NSE trading days; `08:30 IST` early auth uses `NSE_OPEN-45m`).
- EOD Compaction & Tax Sync: `NSE_CLOSE+15m;TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE;CATCHUP=COALESCE_LATEST` (`15:45 IST`).
- MCX Post-Close Compaction (US-DST automatic via C10): `MCX_CLOSE+10m;TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=MCX;CATCHUP=COALESCE_LATEST` (`23:40 IST` during US DST, `00:05 IST` next day during US Standard Time).
- C22 Screener Daily Universe Refresh (Lane 2): `NSE_CLOSE+75m;TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE;CATCHUP=COALESCE_LATEST` (`16:45 IST`).
- [C23 Data Analytics](C23_data_analytics_and_readiness.md) Nightly Coverage/Gap/Health Scan (Lane 2): `FIXED_IST(02:45);CATCHUP=COALESCE_LATEST` (zero-copy Parquet footer scan + C08 journal rollups).
- [C23 Data Analytics](C23_data_analytics_and_readiness.md) Pre-Market Readiness Refresh (Lane 1): `FIXED_IST(08:40);TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE;CATCHUP=COALESCE_LATEST` (refreshes `tf:c23:readiness:*`).
- C22 Screener Weekly Re-Rank & Digest (Lane 2): `FIXED_IST(18:00);EXCHANGE=NSE;CATCHUP=COALESCE_LATEST` (Sundays `18:00 IST`, publishes `C22_SCREENER_UNIVERSE_CHANGED` `P3` digest).
- Bronze Prune & `ZSTD(15)` Cold Compaction (Lane 2): `FIXED_IST(02:30);CATCHUP=COALESCE_LATEST` (prunes verified Bronze using `host_probe` retention: `> 7d` `<= 300 GB`, `> 14d` `301–600 GB`, `> 30d` `> 600 GB`; compacts cold Silver to `ZSTD(15)`).
- PostgreSQL `90d`/`180d` Cold Parquet Offload (Lane 2): `FIXED_IST(03:15);CATCHUP=COALESCE_LATEST` (weekly Sunday offload of terminal ops/telemetry rows; **`C21` tax tables permanently online, `< 50 MB/yr`**).
- Expiry Physical-Settlement Sweep: `NSE_CLOSE-45m;EXPIRY_DAY_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE;CATCHUP=COALESCE_LATEST` (`14:45 IST` on expiry days only).

#### Exact Typed `CheckpointCursor` Enum (All 8 Long-Running Job Types)
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MedallionTier { Bronze, Silver, Gold }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "job_type", rename_all = "snake_case")]
pub enum CheckpointCursor {
    /// 1. C01/C13 Historical L5 & Option-Chain Backfill
    Backfill { schema_version: u16, broker: BrokerId, instrument: InstrumentKey, last_completed_date: NaiveDate, last_event_ts_ns: i64, rows_written: u64 },
    /// 2. C13 Medallion Bronze -> Silver -> Gold Parquet Compaction
    Compaction { schema_version: u16, tier: MedallionTier, partition_date: NaiveDate, last_parquet_file: String, files_compacted: u32, bytes_written: u64 },
    /// 3. C02 Walk-Forward & Parameter Optimization Sweep
    BacktestOptSweep { schema_version: u16, study_id: Uuid, trial_cursor: u64, total_trials: u64, best_trial_id: Option<u64>, best_sharpe_1e4: i64 },
    /// 4. C04 Automated Strategy Discovery Evolutionary Search
    C04Discovery { schema_version: u16, campaign_id: Uuid, generation: u32, candidate_cursor: u64, total_candidates: u64, passed_gauntlet: u32, global_trial_n_snapshot: u64 },
    /// 5. C05 ML / Meta-Labeling / Offline RL Model Training
    C05Training { schema_version: u16, model_family: String, fold_idx: u16, total_folds: u16, epoch: u32, best_val_brier_1e6: i64, temp_weights_path: String },
    /// 6. C08 Post-Exit Counterfactual Horizon Evaluator (+5m..Expiry)
    C08PostExit { schema_version: u16, last_decision_id: Uuid, horizon_code: String, processed_decisions: u64, total_decisions: u64 },
    /// 7. C17 7-Stage Autonomous Alpha Loop (AutoFactory)
    C17AutoFactory { schema_version: u16, campaign_id: Uuid, stage_num: u8, stage_item_cursor: u64, survivors_count: u32, shadow_promoted_count: u32 },
    /// 8. C21 Multi-Broker Financial Year Tax Reconciliation & FIFO Rebuild
    C21TaxReconcile { schema_version: u16, pan_entity_id: Uuid, fy_label: String, broker: BrokerId, last_fill_seq: i64, reconciled_paise: Paise, diff_records_flagged: u32 },
}

#[async_trait::async_trait]
pub trait ResumableJob: Send + Sync {
    fn job_kind(&self) -> &'static str;
    fn default_lane(&self) -> PriorityLane;
    fn requires_nvme_headroom(&self) -> bool;
    async fn execute(&self, ctx: &mut JobContext, resume_cursor: Option<CheckpointCursor>) -> Result<JobOutcome, JobError>;
}
```

### 6.3 Exact PostgreSQL 17 DDL, Claim Query, Valkey & NATS Contracts

#### PostgreSQL 17 DDL (`crates/app-migrations/src/m0010_tf_c11_jobs_and_c12_alerts.rs`)
```sql
CREATE TABLE job_dag_runs (
    dag_run_id        UUID PRIMARY KEY,
    dag_name          TEXT NOT NULL,
    trading_date      DATE NOT NULL,
    exchange          TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX', 'ALL')),
    state             TEXT NOT NULL CHECK (state IN (
                        'PENDING','RUNNING','PAUSED','SKIPPED_HOLIDAY','DEGRADED_SUCCEEDED','SUCCEEDED','FAILED','CANCELLED'
                      )),
    triggered_by      TEXT NOT NULL,
    started_at        TIMESTAMPTZ,
    finished_at       TIMESTAMPTZ,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (dag_name, trading_date, exchange)
);

CREATE TABLE jobs (
    job_id                  UUID PRIMARY KEY,
    job_kind                TEXT NOT NULL,
    lane                    SMALLINT NOT NULL CHECK (lane IN (1, 2, 3)),
    state                   TEXT NOT NULL CHECK (state IN (
                              'QUEUED','WAITING_DEPS','RUNNING','PAUSED','RETRYING',
                              'SUCCEEDED','DEAD_LETTER','CANCELLED','SKIPPED_HOLIDAY'
                            )),
    dag_run_id              UUID REFERENCES job_dag_runs(dag_run_id) ON DELETE CASCADE,
    node_key                TEXT,
    idempotency_key         TEXT NOT NULL UNIQUE,
    payload_json            JSONB NOT NULL,
    checkpoint_json         JSONB,
    progress_pct            NUMERIC(5,2) NOT NULL DEFAULT 0.00 CHECK (progress_pct >= 0.00 AND progress_pct <= 100.00),
    market_trigger_spec     TEXT,
    catch_up_policy         TEXT NOT NULL DEFAULT 'COALESCE_LATEST' CHECK (catch_up_policy IN ('COALESCE_LATEST', 'RUN_EACH')),
    attempt                 SMALLINT NOT NULL DEFAULT 0 CHECK (attempt >= 0),
    max_attempts            SMALLINT NOT NULL CHECK (max_attempts BETWEEN 1 AND 10),
    consecutive_crashes     SMALLINT NOT NULL DEFAULT 0 CHECK (consecutive_crashes >= 0),
    pause_requested         BOOLEAN NOT NULL DEFAULT FALSE,
    cancel_requested        BOOLEAN NOT NULL DEFAULT FALSE,
    requires_nvme_headroom  BOOLEAN NOT NULL DEFAULT FALSE,
    run_after               TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    worker_id               TEXT,
    lease_token             BIGINT NOT NULL DEFAULT 0,
    heartbeat_at            TIMESTAMPTZ,
    lease_expires_at        TIMESTAMPTZ,
    last_error              TEXT,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_jobs_claim_lane_run_after
    ON jobs (lane ASC, run_after ASC, created_at ASC)
    WHERE state IN ('QUEUED', 'RETRYING');

CREATE INDEX idx_jobs_stale_lease
    ON jobs (lease_expires_at ASC)
    WHERE state = 'RUNNING';

CREATE INDEX idx_jobs_dag_run
    ON jobs (dag_run_id, node_key)
    WHERE dag_run_id IS NOT NULL;

CREATE TABLE job_dag_edges (
    dag_run_id        UUID NOT NULL REFERENCES job_dag_runs(dag_run_id) ON DELETE CASCADE,
    parent_job_id     UUID NOT NULL REFERENCES jobs(job_id) ON DELETE CASCADE,
    child_job_id      UUID NOT NULL REFERENCES jobs(job_id) ON DELETE CASCADE,
    failure_policy    TEXT NOT NULL CHECK (failure_policy IN ('HARD_BLOCK', 'DEGRADED_CONTINUE')),
    PRIMARY KEY (dag_run_id, parent_job_id, child_job_id),
    CHECK (parent_job_id <> child_job_id)
);

CREATE TABLE job_dlq (
    dlq_id            UUID PRIMARY KEY,
    job_id            UUID NOT NULL UNIQUE REFERENCES jobs(job_id),
    job_kind          TEXT NOT NULL,
    lane              SMALLINT NOT NULL CHECK (lane IN (1, 2, 3)),
    payload_json      JSONB NOT NULL,
    last_checkpoint   JSONB,
    failure_reason    TEXT NOT NULL,
    error_stack       TEXT NOT NULL,
    attempts_made     SMALLINT NOT NULL,
    poison_pill       BOOLEAN NOT NULL DEFAULT FALSE,
    replayed_job_id   UUID REFERENCES jobs(job_id),
    replayed_at       TIMESTAMPTZ,
    quarantined_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_job_dlq_unreplayed ON job_dlq (quarantined_at DESC) WHERE replayed_at IS NULL;
```

#### Atomic `FOR UPDATE SKIP LOCKED` Claim, `touch_lease` & Fenced Checkpoint SQL (Scaffold Seam `S7`)
```sql
-- 1. Atomic Worker Claim Query (filtered by &self.registry.kinds() so workers never claim unknown kinds)
WITH candidate AS (
    SELECT job_id
    FROM jobs
    WHERE lane = ANY($1::SMALLINT[])
      AND state IN ('QUEUED', 'RETRYING')
      AND pause_requested = FALSE
      AND cancel_requested = FALSE
      AND job_kind = ANY($5::TEXT[]) -- S7: &self.registry.kinds(); return early with 0 DB queries if empty
      AND run_after <= NOW()
      AND ($2::BOOLEAN = FALSE OR requires_nvme_headroom = FALSE) -- $2 = nvme_low_space_guard_active
    ORDER BY lane ASC, run_after ASC, created_at ASC
    FOR UPDATE SKIP LOCKED
    LIMIT 1
)
UPDATE jobs j
SET state            = 'RUNNING',
    attempt          = j.attempt + 1,
    worker_id        = $3::TEXT,
    lease_token      = j.lease_token + 1,
    heartbeat_at     = NOW(),
    lease_expires_at = NOW() + make_interval(secs => $4::INT), -- default 90s
    updated_at       = NOW()
FROM candidate
WHERE j.job_id = candidate.job_id
RETURNING j.*;

-- 2. Fenced Checkpoint Commit Query (prevents zombie overwrite if lease expired)
UPDATE jobs
SET checkpoint_json  = $2::JSONB,
    progress_pct     = $3::NUMERIC(5,2),
    heartbeat_at     = NOW(),
    lease_expires_at = NOW() + make_interval(secs => $4::INT),
    updated_at       = NOW()
WHERE job_id = $1::UUID
  AND state = 'RUNNING'
  AND lease_token = $5::BIGINT
RETURNING pause_requested, cancel_requested, lease_token;
-- Zero rows returned => LeaseLostError::StaleFenceToken! Worker MUST abort immediately without writing downstream outputs.

-- 3. Fenced Lease Heartbeat (JobStore::touch_lease every 30s for 90s TTL)
UPDATE jobs
SET heartbeat_at     = NOW(),
    lease_expires_at = NOW() + make_interval(secs => $2::INT),
    updated_at       = NOW()
WHERE job_id = $1::UUID
  AND state = 'RUNNING'
  AND lease_token = $3::BIGINT
RETURNING cancel_requested, pause_requested;
```
- **S7 Transactional Cancel Lock (`SELECT ... FOR UPDATE`):** Every cancel request executes inside a single PostgreSQL transaction locking the target row via `SELECT state, lease_token FROM jobs WHERE job_id = $1 FOR UPDATE`: queued/retrying/paused rows transition immediately to `CANCELLED`, running rows set `cancel_requested = TRUE`, and an immutable `app-audit` entry commits atomically in the same transaction.
- **S7 Recurring Stale Recovery (`reap_stale_leases`):** Scans `idx_jobs_stale_lease` (`state = 'RUNNING' AND lease_expires_at < NOW()`), quarantines rows hitting `3` consecutive crashes without advancing `checkpoint_json` into `job_dlq` (`poison_pill = TRUE`), re-queues transient crashes with capped full-jitter backoff, and resets stuck recurring `interval`/`cron` jobs honoring `COALESCE_LATEST` vs `RUN_EACH` `catch_up_policy`.

#### NATS Subjects & Valkey Key Schema
| Transport | Subject / Key | Payload & TTL | Purpose |
|---|---|---|---|
| NATS JetStream | `tf.jobs.events` | JSON `{ event_id, job_id, dag_run_id, lane, state, progress_pct, eta_secs, ts_ns }` | Drives live `JobsView` progress updates and audit stream |
| NATS Core | `tf.jobs.control.{lane}` | JSON `{ cmd: "WAKE" \| "PAUSE_LANE" \| "RESUME_LANE" \| "CANCEL_JOB", job_id?, reason }` | Sub-10ms preemption (`08:45 IST`, `MEMORYPRESSURE_CRITICAL`, NVMe `< 15.0%`) and instant worker wake |
| NATS JetStream | `tf.alerts.emit.{severity}` | JSON `AlertEnvelope` (`p0` for Pre-Market `DEGRADED_CONTINUE` broker auth failure / `HARD_BLOCK`; `p1` for Lanes 1–2 DLQ / NVMe guard; `p3` for Lane 3 DLQ) | Notifies [C12](C12_notification_alerting_engine.md) |
| NATS (Consumed) | `tf.rules.session.transition`, `tf.rules.snapshot.updated` | From [C10](C10_bitemporal_market_rules_ledger.md) | Drives session-driven DAG triggers, holiday short-circuits, and `08:45 IST` (`NSE_OPEN - 30m`) Lane 3 preemption |
| NATS (Consumed) | `tf.compute.telemetry` | From [C15](C15_apple_silicon_compute_engine.md) (`MemoryPressureChanged`) | Triggers immediate Lane 3 cooperative pause on `MEMORYPRESSURE_CRITICAL` |
| NATS (Consumed) | `tf.lakehouse.partition.sealed`, `tf.broker.health.{broker_account_id}` | From [C13](C13_medallion_data_pipeline.md) & [C01](C01_broker_gateway_market_data.md) | Triggers downstream overnight research DAGs and monitors `OFFLINE`/`ONLINE` broker recovery |
| Valkey 8 | `tf:jobs:market_state` | JSON `{ nse_open, bse_open, mcx_open, lane3_preempted, updated_at }` (`TTL = 120 s`) | Fast shared read of live-market preemption flag |
| Valkey 8 | `tf:jobs:worker:{worker_id}:hb` | JSON `{ pid, lane, rss_mib, active_jobs }` (`TTL = 60 s`) | Real-time worker health and RSS telemetry |
| Valkey 8 (Consumed) | `tf:lakehouse:disk:free_pct`, `tf:c15:pressure:research-worker` | Written by [C13](C13_medallion_data_pipeline.md) (`60 s`) & [C15](C15_apple_silicon_compute_engine.md) (`60 s`) | Drives `< 15.0` NVMe pause (`>= 17.0` resume hysteresis) and `CRITICAL` memory-pressure guard |

### 6.4 Exact Internal & Cross-Component Interfaces
- **REST API (OpenAPI 3.1 via `services/api-gateway`):**
  - `GET /api/v1/jobs?lane={1|2|3}&state={state}&limit={1..200}` — paginated job table with progress and ETA.
  - `GET /api/v1/jobs/dags/{dag_run_id}` — returns nodes, edges, statuses, and `DegradedContinue` warnings.
  - `POST /api/v1/jobs/{job_id}/pause` | `/resume` | `/cancel` — mutates `pause_requested` / `state` and publishes `tf.jobs.control.{lane}`.
  - `POST /api/v1/jobs/dlq/{dlq_id}/replay` — clones failed job with a fresh `idempotency_key` (optionally preserving `last_checkpoint`) and sets `replayed_job_id`.
- **C10 Interface:** `C10Calendar::{verify_coverage, next_fire_utc, active_session_state}` (`verify_coverage(today, today + 30d)`, `next_fire_utc(spec, after)`, `active_session_state(now)`).
- **C15 Interface:** `tf_compute::pin_current_thread_qos(ThreadQosRole::BatchResearch)` (`QOS_CLASS_UTILITY = 0x11`) for Lane 3 inside `services/research-worker` and `ThreadQosRole::InteractiveBackground` (`QOS_CLASS_USER_INITIATED = 0x19`) for Lanes 1–2 inside `services/event-worker`.

### 6.5 Cross-Cluster Integration & Handshake Matrix

| Peer Component | Direction | Exact Handshake Channel (NATS / Valkey / SQL / Trait) | Contract Invariant & Payload | Failure-Propagation Behavior |
|---|---|---|---|---|
| **[C10 Market Rules](C10_bitemporal_market_rules_ledger.md)** | Upstream Producer | Rust `C10Calendar::{verify_coverage, next_fire_utc, active_session_state}`; NATS `tf.rules.session.transition`, `tf.rules.snapshot.updated` | Evaluates Market-Calendar Cron DSL (`NSE_OPEN-30m`, `MCX_CLOSE+10m` US-DST), holiday short-circuits (`SKIPPED_HOLIDAY`), and exact `08:45 IST` (`NSE_OPEN - 30m`) Lane 3 preemption. | Coverage gap (`PRE-C11-02`) emits C12 `P0` and suspends automatic cron firing until C10 calendar is synced. |
| **[C01 Broker Gateway](C01_broker_gateway_market_data.md)** | Downstream / Peer | Pre-Market DAG Lane 1 auth & master sync nodes (`DEGRADED_CONTINUE` per broker); mid-morning Lane 1 re-auth; NATS `tf.broker.health.{broker_account_id}` | Runs parallel 3-broker auth (`Dhan`, `Zerodha`, `Fyers`) and `HARD_BLOCK` instrument master sync; mid-morning Lane 1 re-auth restores `OFFLINE` broker with zero engine restart. | Single broker failure (e.g., `Fyers(3)` in C20 Drill 11) marks that broker `OFFLINE` + C12 `P0` while healthy `2/3` brokers finish warming (`DEGRADED_SUCCEEDED`); master sync failure halts DAG fail-closed. |
| **[C13 Lakehouse](C13_medallion_data_pipeline.md)** | Bidirectional | Lane 2 jobs (exchange connectors, EOD `DQ-07` backfill, `CompactL5Codec` v2 compaction, Bronze `7d`/`14d`/`30d` prune & `ZSTD(15)` cold compaction, `90d`/`180d` PG cold Parquet offload, Gold build, `02:00 IST` pluggable `StorageRemoteProfile` sync, Sunday restore drill); Valkey `tf:lakehouse:disk:free_pct`; NATS `tf.lakehouse.partition.sealed` | Persists `CheckpointCursor::{Backfill, Compaction}` fenced by `lease_token`; watches `tf:lakehouse:disk:free_pct` before every claim & checkpoint. | `< 20.0%` triggers `DISK_CAP_WARNING` (`P1`) & eligible `7d`/`14d`/`30d` Bronze prune; `< 15.0%` immediately pauses Lane 3 & disk-writing Lane 2 jobs + C12 `P0`/`P1`, resuming only at `>= 17.0%` hysteresis. |
| **[C22 Screener](C22_autonomous_instrument_screener.md)** | Downstream Consumer | Lane 2 DAGs: daily `16:45 IST` (`NSE_CLOSE+75m`) & weekly `Sunday 18:00 IST`; NATS `tf.screener.universe_updated` | Computes tiered `ActiveUniverseSnapshot` (`TIER_A_FULL_L5`, `TIER_B_1S_L1`, `TIER_C_1M_BARS`) enforcing hard pin protection (`RACE-20`, `ARCH-13`) and emits weekly `C22_SCREENER_UNIVERSE_CHANGED` (`P3`). | Failed run keeps prior `ActiveUniverseSnapshot` active conservatively; pinned open positions/certs/shadow legs are never demoted. |
| **[C15 Compute](C15_apple_silicon_compute_engine.md)** | Upstream / Telemetry Peer | Rust `pin_current_thread_qos(ThreadQosRole::BatchResearch)`; NATS `tf.compute.telemetry` (`MEMORYPRESSURE_CRITICAL`); Valkey `tf:c15:pressure:research-worker` | Isolates Lane 3 threads onto Apple Silicon E-cores (`0x11`) and receives live macOS GCD memory-pressure transitions. | `MEMORYPRESSURE_CRITICAL` immediately triggers cooperative Lane 3 pause (`30 s` grace) via `tf.jobs.control.3`, protecting P-core live trading & Unified Memory. |
| **[C17 AutoFactory](C17_autonomous_alpha_loop.md)** | Downstream Consumer | Lane 3 `CheckpointCursor::C17AutoFactory`; coordinated `08:40 IST` -> `08:45 IST` preemption handoff; NATS `tf.jobs.control.3` | C17 soft-stops new trial queueing at `08:40 IST`; C11 enforces hard cooperative pause (`30 s` grace, `SIGTERM` +30s, `SIGKILL` +40s) at `08:45 IST` (`NSE_OPEN - 30m`). | Hung C17 subprocess killed cleanly at `08:45:40 IST` leaving last fenced checkpoint intact for `NSE_CLOSE+15m` resume (`P2` alert). |
| **[C12 Alerts](C12_notification_alerting_engine.md) & [C20 Chaos](C20_chaos_verification_harness.md)** | Downstream / Verifier | NATS `tf.alerts.emit.{p0\|p1\|p2\|p3}`; Lane 1 durable retry substrate; C20 Drill 11 verification fixture | Emits `09:00 IST` readiness card, `P0` Pre-Market DAG alerts, `P1`/`P3` DLQ notifications, and executes C12 channel-failover retries on Lane 1. | If NATS/Valkey drop transiently (`PRE-C11-07`), C11 degrades seamlessly to PostgreSQL `SKIP LOCKED` polling intervals (`100 ms`/`500 ms`/`2000 ms`) with zero lost jobs. |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

- **Execution Plan & Beads:** [P1 — C11 Jobs & C12 Alerting](../implementation_plan/phase1/P1_f2_f3_c11_jobs_and_c12_alerts.md) (`tf-p1-f2`), [C10 / C11 / C12 / C13 Sub-Spec](subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md), and [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md).
- **Mandatory Scaffold Seam `S7` `app-jobs` Safeguards:** (1) Filter claims by `AND job_kind = ANY($5::TEXT[])` populated from `&self.registry.kinds()` (returning immediately if empty so workers never steal sibling binary kinds); (2) guard `cancel_requested` inside a `SELECT ... FOR UPDATE` transaction paired with `app-audit`; (3) run `JobStore::touch_lease()` (`30 s` pulse, `90 s` TTL) fenced on `lease_token` (`0` rows -> `LeaseError::StaleFenceToken` abort); and (4) run recurring `interval`/`cron` stale recovery inside `reap_stale_leases()` obeying `COALESCE_LATEST` vs `RUN_EACH`.

#### Canonical Workspace Crate & Service Tree
Aligned verbatim with [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md), [Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md), and [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md), C11 extends scaffold's `crates/app-jobs` in-place rather than introducing a redundant orchestration crate:

```text
crates/app-jobs/src/
├── schema.rs              # SeaORM 2.0 entities + FOR UPDATE SKIP LOCKED claim queries (m0010)
├── checkpoint.rs          # Typed 8-variant CheckpointCursor enum + <= 65_536 B payload guard
├── fenced_lease.rs        # Monotonic lease_token fencing commit & LeaseLostError immediate abort
├── cron_dsl.rs            # EBNF Market-Calendar Cron DSL coupled to tf_rules::C10Calendar
├── dag.rs                 # Kahn topological cycle checker, fan-out/fan-in & HardBlock/DegradedContinue
├── lanes.rs               # Lanes 1-3 quotas, 08:45 IST preemption, <15% NVMe & MEMORYPRESSURE_CRITICAL guards
├── backoff.rs             # Capped exponential backoff with full jitter & 3-crash poison-pill quarantine
└── worker.rs              # Heartbeat loop (30 s), cooperative cancel token, SIGTERM (+30s)/SIGKILL (+40s) supervisor
services/
├── event-worker/          # Binary tf-event-worker | Docker truefill-event-worker (Lanes 1-2 + Scheduler + Reaper)
├── research-worker/       # Binary tf-research-worker | macOS com.truefill.research-worker (Lane 3 E-Core 0x11 + Metal; ARCH-04 live-isolated)
└── api-gateway/src/routes/jobs.rs  # Binary tf-api-gateway | Docker truefill-api-gateway (JobsView OpenAPI 3.1 API)
```

#### Verified `crates.io` OSS Dependencies (`deny.toml`-Compliant)
| Crate & Pinned Version | License (`deny.toml`) | Exact Role in C11 |
|---|---|---|
| `sea-orm 2.0` + `sea-orm-migration 2.0` | `MIT OR Apache-2.0` | `m0010` reversible migrations, `FOR UPDATE SKIP LOCKED` claims, and fenced `lease_token` commits. |
| `tokio 1.55` | `MIT` | Async worker pools, cooperative cancellation tokens, and bounded `SIGTERM`/`SIGKILL` preemption timers. |
| `async-nats 0.53` | `Apache-2.0` | Core NATS `tf.jobs.control.{1\|2\|3}` (`< 10 ms` preemption/wake) and JetStream `TF_JOBS_ALERTS` (`tf.jobs.events`). |
| `deadpool-redis 0.23` | `MIT OR Apache-2.0` | Reads `tf:lakehouse:disk:free_pct` & `tf:c15:pressure:*`; writes `tf:jobs:market_state` & `tf:jobs:worker:*:hb`. |
| `cron 0.17` + `tf-core::time` (`jiff 1.1.1`) | `MIT` / `MIT OR Apache-2.0` | Base schedule primitives extended by EBNF Market-Calendar Cron DSL resolving Indian holidays & US-DST MCX windows via C10 (`app-*` stays on `chrono 0.4`). |
| `uuid 1.30` (`v4,v7`), `serde 1.0`, `serde_json 1.0`, `thiserror 2.0`, `rand_chacha 0.10.1` | `MIT OR Apache-2.0` | Time-ordered job IDs, typed `CheckpointCursor` serialization, closed `JobError`, and deterministic test jitter. |
| `tracing 0.1`, `metrics 0.25`, `opentelemetry 0.33` | `MIT` / `Apache-2.0` | `tf_c11_*` Prometheus metrics and Tempo spans across every DAG node and worker claim. |

#### Explicit `rust-app-scaffold v1.2.3` Reuse & Anchoring
- **`app-jobs` (In-Place Upgrade):** Preserves scaffold's `FOR UPDATE SKIP LOCKED` queue semantics, stale-lock recovery, and React `JobsView` DTO compatibility while layering fenced checkpoints, DAG edges, priority lanes, and C10 calendar scheduling.
- **`app-migrations` (`FACTORY_ANCHOR`):** Registers reversible `m0010_tf_c11_jobs_and_c12_alerts.rs` at `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list`, configuring per-table PostgreSQL 17 tuning on `jobs` (`autovacuum_vacuum_scale_factor = 0.01`, `autovacuum_vacuum_threshold = 50`, `fillfactor = 80` for HOT updates) per [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md).
- **`app-pools` (`ARCH-05`), `app-cache`, `app-events`, `app-audit`, `app-http`:** Enforces bounded DB/Valkey/NATS pools (isolating `tf:jobs:market_state` in `truefill-redis-safety` `noeviction`), immutable `app-audit` rows on DLQ replay and operator pause/cancel, and `observe_router` + `--dump-openapi` on `tf-api-gateway`.
- **Triple-Wall Research Isolation (`ARCH-04`):** `services/research-worker` (`com.truefill.research-worker`, Lane 3) connects strictly via `tf_autofactory_role` (Postgres) and `tf_autofactory_nats` (NATS ACL) with zero transitive Cargo dependency on live broker order submitters or Ed25519 cert signers.

#### Automated External Data Source Updater & 24-Hour DAG Orchestration
C11 schedules and supervises all **`18` automated external data updaters** (`#1–#14` core feeds + `#15–#18` circular watchers polling at `07:30 IST` daily & hourly intraday per [SUB-C10-HIST-2021-2026](subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md)) and recurring pipelines cataloged in [Async Eventing, Jobs & External Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) Sections 3.4 & 4.3 (`m0024`, **`18` migrations / `120` unique tables**):
- **`07:30 IST` + Hourly Intraday (`JOB_C10_CIRCULAR_WATCH_18`, Lane 2):** Runs circular watchers `#15` (NSE RSS/JSON), `#16` (BSE notices), `#17` (MCX circulars), and `#18` (SEBI derivative/margin circulars) with SHA-256 receipts, auto-applying deterministic updates and staging structural tax/expiry/margin shifts with `C12` P1 alert **before `08:45 IST`**.
- **`08:30 IST` (`DAG_PRE_MARKET_READINESS`, Lanes 1–2):** Holiday check -> Updaters #12 (3-broker auth, `DEGRADED_CONTINUE`), #11 (3-broker masters, `HARD_BLOCK`), #4 (NCL SPAN `.spn`), #5 (MWPL ban), #6 (monthly lot/freeze), #7 (corporate actions) -> C01 `LiveBrokerAccountState` & C03 margin sync -> C06/C09 warmup -> `09:00 IST` C12 Green-Light Card.
- **`08:45:00 IST` (`sys.premarket_risk_derive`, Lane 1 — Mandatory Gate):** Derives per-broker MIS margin budgets, expiry-day `+2%` short-option ELM & zero calendar-spread benefit flags, Budget 2026 STT (`0.05%/0.15%`) economics, and Top-20 conviction intraday MIS slot allocations across `Dhan=1`, `Zerodha=2`, and `Fyers=3` prior to first contiguous entry (`09:10 IST` MCX / `09:20 IST` NSE/BSE). See [C03/C16 Pre-Market Risk Sub-Spec](subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md).
- **`08:40` / `08:45 IST` Preemption, Live Guards & Hard Auto-Flat Jobs (Lane 1):** `JOB_C17_PRE_OPEN_SOFT_STOP` (`08:40`) -> `JOB_C11_LANE3_PREEMPT` (`08:45`) -> continuous `20 s` C01 recon, `15 s` C01 `LiveBrokerAccountState` & C03 margin sync, `14:30` T-1 delivery, and mandatory contiguous **hard auto-flat triggers**: **`15:05:00 IST`** (Zerodha EQ & Dhan F&O non-expiry; mandatory flat `15:10:00`), **`15:00:00 IST`** (Dhan F&O expiry day; mandatory flat `15:05:00`), and **`22:55:00 IST`** (Fyers MCX non-agri; mandatory flat `23:00:00`).
- **`15:45–03:30 IST` EOD, Overnight & Periodic Jobs (Lanes 2–3):** `15:45` EOD card + `DQ-07` backfill + C21 nightly tax sync; `16:15–20:30` Updaters #1, #2, #4, #5, #7, #9 (`19:30` PIT FII-DII), #10 (VIX); **`16:45` C22 daily screener DAG (`NSE_CLOSE+75m`)**; `17:00` Parquet `CompactL5Codec` v2 `ZSTD(9)` compaction + Gold Merkle seal; `18:00` C08 post-exit counterfactuals; `19:00` advisory regulatory watch (Updater #13); `20:00–08:40` Lane 3 C17 AutoFactory (deferred on battery for fanless laptops via `host_probe`); `MCX_CLOSE+10m` US-DST MCX pipeline (Updater #3); `01:30`/`02:00` PG dump + `StorageRemoteProfile` sync (`usb_vault_crypt` `/Volumes/TrueFillVault` / optional `gdrive_ultra_crypt`); **`02:30` Bronze `7d`/`14d`/`30d` prune & `ZSTD(15)` cold compaction DAG**; Sun `03:00`/`03:15`/`03:30` restore drills, **`90d`/`180d` PG cold Parquet offload (`C21` tax + permanent PG records `< 120 MB/yr` kept online per `ADR-C13-07`)**, & `06:00` holiday sync (Updater #8); **Weekend Closed-Loop & Top-20 Storage DAGs (`m0023`–`m0024`, `ADR-C13-07`):**
  - **Sat `09:00 IST` — `DAG_LOOP1_SIM_CALIBRATION` (Lane 3):** Loop 1 Sim-to-Paper-to-Live Auto-Calibration (compares C08 slippage/RTT/fill-rate telemetry against C02 L5 simulator parameters; queues human-gated calibration PRs).
  - **Sat `11:00 IST` — `DAG_LOOP2_OFFLINE_RL_DROPE` (Lane 3):** Loop 2 Offline RL (`CQL`/`IQL` + `LinUCB`/Thompson) training over C08 `rl_replay_manifests` (`LIVE=1.0`, `PAPER=0.65`, `JOURNAL_COUNTERFACTUAL=0.40`, `>= 5%` skips) followed by **DR-OPE 95% bootstrap LCB** (`rl_ope_evaluations`), **5-regime anti-catastrophic-forgetting matrix** (max `-5%` drop), and `ECE <= 0.04` check.
  - **Sat `14:00 IST` — `DAG_LOOP3_JOURNAL_LEARNING_BRIEF` (Lane 2):** Generates weekly `JournalLearningBrief` and writes Loop 3 discovery priors into `rl_feedback_directives` (`m0023`) for C04/C17 (strictly preserving C14 monotonic `global_n`).
  - **Sun `04:00 IST` — `DAG_STORAGE_V2_COLD_COMPACT` (Lane 2):** Honest Top-20 Intraday Storage Budget (`ADR-C13-07`: **`~15.0 GB/yr` live capture / `~29 GB` 5-yr bootstrap / `<= 45 GB` local active cap on `256 GB` SSD**, zero CAS/overnight ticks stored, `< 120 MB/yr` permanent PG) — re-compresses cold **`> 180d`** Silver Parquet partitions with **`ZSTD(19)`** and ages **`> 90d` outer-wing** option strikes cleanly to compact summaries while keeping core `ATM ± 6` and spot/fut lossless.
  - **Sun `18:00 IST`** C22 weekly screener DAG & digest; monthly 1st `03:00` `T+3` PG partition pre-creator & FMV 2018 checksum check (Updater #14); quarterly Sec 234B/234C Advance Tax cards.

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Daily Pre-Market DAG Orchestration (C11 + C10 + C01 + C03 + C12)
```mermaid
flowchart TB
  TRIG["08:30 IST Trigger\n(NSE_OPEN-45m Cron DSL)"] --> HOL{"C10 Holiday Check\n(Per Exchange)"}
  HOL -->|"Full Holiday"| SKIP["Mark DAG SKIPPED_HOLIDAY\n(Emit C12 P3 Quiet Note)"]
  HOL -->|"MCX Only Day"| MCX_B["Run MCX Nodes Only\n(Skip NSE/BSE Nodes)"]
  HOL -->|"Trading Day"| WAVE1["Parallel Lane 1-2 Wave"]

  WAVE1 --> J1["C01 3-Broker TOTP/OAuth\n(DegradedContinue: e.g. Fyers(3) OFFLINE\n-> Healthy 2/3 Continue + Mid-Morning Lane 1 Re-Auth)"]
  WAVE1 --> J2["C01 Instrument Master Sync\n(HardBlock)"]
  WAVE1 --> J3["C03 SPAN Risk File Download\n(HardBlock)"]
  WAVE1 --> J4["C10 Ban / Freeze / CorpAction Sync\n(HardBlock)"]

  J1 & J2 & J3 & J4 --> MRG["C03 Live Broker Margin\n& 50:50 Collateral Sync"]
  MRG --> PREEMPT["Verify Lane 3 Auto-Paused\n(08:40 C17 Soft-Stop -> 08:45 C11 Pause)"]
  PREEMPT --> WARM["C06 Regime Warmup &\nC09 Kernel Hydration"]
  WARM --> SUB["C01 Priority L5 WS Subscribe\n& C19 Latch Verified"]
  SUB --> CARD["C12 09:00 IST Green-Light\nReadiness Card"]

  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ops fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef warn fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef skip fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class TRIG,HOL gate
  class WAVE1,J1,J2,J3,J4,MRG,WARM,SUB,MCX_B ops
  class PREEMPT warn
  class CARD ok
  class SKIP skip
```

### 7.2 Checkpointed Job Lifecycle State Machine
```mermaid
stateDiagram-v2
  [*] --> WaitingDeps : Enqueued with unfinished DAG parents
  [*] --> Queued : Enqueued with zero parents
  WaitingDeps --> Queued : All HardBlock parents SUCCEEDED
  WaitingDeps --> Cancelled : Any HardBlock parent FAILED
  WaitingDeps --> SkippedHoliday : C10 holiday short-circuit
  Queued --> Running : Claimed via SKIP LOCKED (lease_token++)
  Running --> Paused : Operator pause OR Live-Market Lane 3 preempt
  Paused --> Queued : Operator resume OR Market close (keeps checkpoint)
  Running --> Retrying : Transient error and attempt < max_attempts
  Retrying --> Queued : run_after backoff timer elapsed
  Running --> Succeeded : Final checkpoint committed (100.00%)
  Running --> DeadLetter : Max attempts OR poison_pill_crash_limit hit
  DeadLetter --> Queued : Operator replays from UI (new job linked)
  Running --> Cancelled : Operator cancel confirmed
  Succeeded --> [*]
  Cancelled --> [*]
  SkippedHoliday --> [*]

  classDef run fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef idle fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class Running,Queued run
  class Succeeded ok
  class Paused,Retrying,WaitingDeps warn
  class DeadLetter err
  class Cancelled,SkippedHoliday idle
```

### 7.3 Live-Market & Pressure Lane 3 Preemption & Crash-Resume Sequence
```mermaid
sequenceDiagram
  autonumber
  participant C17 as C17 AutoFactory
  participant C10 as C10 Calendar / C15 / C13
  participant SCH as C11 Scheduler
  participant PG as PostgreSQL 17
  participant RW as research-worker (Lane 3)
  participant C12 as C12 Alerts

  C17->>RW: 08:40 IST Soft-Stop (no new trials queued; drain micro-batch)
  alt Scheduled Pre-Market Gate (08:45 IST = NSE_OPEN - 30m)
    C10->>SCH: NSE_OPEN - 30m trigger (08:45 IST)
  else Runtime Resource Pressure (Any Hour)
    C10->>SCH: C15 MEMORYPRESSURE_CRITICAL (tf.compute.telemetry) OR C13 tf:lakehouse:disk:free_pct < 15.0
  end
  SCH->>PG: UPDATE jobs SET pause_requested=TRUE WHERE lane=3 AND state='RUNNING'
  SCH->>RW: Publish tf.jobs.control.3 (PAUSE_LANE, grace=30s)
  alt Cooperative Yield Within 30s
    RW->>PG: Fenced checkpoint commit (trial_cursor=8450, lease_token=7)
    RW->>PG: UPDATE jobs SET state='PAUSED', worker_id=NULL
    RW-->>SCH: Ack PAUSED cleanly in 4.2s
  else Subprocess Hung Beyond 30s Grace
    SCH->>RW: Send SIGTERM (wait 10s) -> Send SIGKILL
    SCH->>PG: Mark job PAUSED at last committed cursor (8440)
    SCH->>C12: Emit P2 warning (Forced Lane 3 Preemption)
  end
  Note over RW: Live Market Hours (08:45-15:45 IST): 0 Lane 3 CPU/GPU usage
  C10->>SCH: NSE_CLOSE+15m (15:45 IST) AND Memory NORMAL (30s) AND disk:free_pct >= 17.0
  SCH->>PG: UPDATE jobs SET state='QUEUED', pause_requested=FALSE WHERE lane=3 AND state='PAUSED'
  RW->>PG: Claim via SKIP LOCKED (lease_token=8) and resume from trial 8451
```

### 7.4 State Transition Guard Table
| From State | Trigger / Event | Exact Guard Condition | Target State | Side Effects & Audit |
|---|---|---|---|---|
| `WAITING_DEPS` | Parent job terminates | All `HARD_BLOCK` parents in `SUCCEEDED`; all `DEGRADED_CONTINUE` parents terminal | `QUEUED` | Emit `tf.jobs.control.{lane}` `WAKE` |
| `WAITING_DEPS` | Parent fails | Any `HARD_BLOCK` parent enters `DEAD_LETTER` or `CANCELLED` | `CANCELLED` | Mark `job_dag_runs.state = 'FAILED'`; emit C12 `P1` |
| `QUEUED` | Worker poll / wake | `pause_requested = FALSE` AND `run_after <= NOW()` AND NVMe guard clear | `RUNNING` | Increment `attempt` & `lease_token`; set `lease_expires_at = NOW() + 90s` |
| `RUNNING` | Checkpoint flush | `lease_token == db.lease_token` AND `payload_bytes <= 65536` | `RUNNING` | Persist `checkpoint_json` + `progress_pct`; refresh `lease_expires_at`; emit `tf.jobs.events` |
| `RUNNING` | Pause signal honored | `pause_requested = TRUE` AND current work unit flushed cleanly | `PAUSED` | Clear `worker_id`; retain `checkpoint_json`; emit `tf.jobs.events` |
| `RUNNING` | Transient error | `attempt < max_attempts` AND error is retryable | `RETRYING` | Set `run_after = NOW() + min(300, 2^attempt * 2) + rand(0..1s)` |
| `RUNNING` | Stale lease reaper | `NOW() > lease_expires_at` AND `consecutive_crashes + 1 < poison_pill_crash_limit` | `RETRYING` | Increment `consecutive_crashes`; schedule jittered backoff |
| `RUNNING` | Exhausted / Poison-pill | `attempt >= max_attempts` OR `consecutive_crashes + 1 >= poison_pill_crash_limit` OR fatal error | `DEAD_LETTER` | Insert `job_dlq` row; emit C12 `P1` (Lanes 1–2) or `P3` (Lane 3) |
| `PAUSED` | Market close / pressure clear / UI resume | `tf:lakehouse:disk:free_pct >= 17.0%` (`min + 2%` hysteresis) AND C15 memory pressure `NORMAL` for `30 s` AND market closed (for Lane 3) | `QUEUED` | Set `pause_requested = FALSE`; publish `WAKE` |
| `DEAD_LETTER` | Operator UI replay | Authenticated operator calls `/dlq/{id}/replay` | `QUEUED` (new row) | Insert new `jobs` row linked via `job_dlq.replayed_job_id`; record `app-audit` |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Exhaustive Edge-Case & Failure-Mode Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C11-01` | **Worker crashes mid-job (OOM / power loss / panic)** | `NOW() > jobs.lease_expires_at` (`90 s` after last `30 s` heartbeat) | Stale-lock reaper increments `consecutive_crashes` and transitions row to `RETRYING`; next worker claims via `SKIP LOCKED` and resumes from last committed `checkpoint_json`. | Automatic (`event-worker` reaper); zero duplicate writes due to idempotent sink upserts. |
| `EC-C11-02` | **Zombie worker resumes after macOS sleep past 90s lease expiry** | Fenced `UPDATE jobs ... WHERE lease_token = $5` returns `0` rows | Zombie worker detects `LeaseLostError`, immediately drops its local transaction/file handle, and aborts without committing downstream data. | Automatic; new owner holds `lease_token + 1` and finishes cleanly. |
| `EC-C11-03` | **Two workers race to claim the same queued job** | Concurrent claim queries hit Postgres simultaneously | `FOR UPDATE SKIP LOCKED` locks row exclusively for one transaction and forces the other to skip to the next queued row. | Automatic; zero double execution. |
| `EC-C11-04` | **Lane 3 job ignores cooperative market-open pause signal** | `pause_requested` remains unacknowledged past `c11.preempt.cooperative_grace_secs` (`30 s`) | Supervisor sends `SIGTERM`, waits `10 s`, then sends `SIGKILL`, transitions job to `PAUSED` at last committed checkpoint, and emits C12 `P2` warning. | Automatic; resumes cleanly after `NSE_CLOSE+15m`; operator inspects hung loop code. |
| `EC-C11-05` | **Single broker login fails inside Pre-Market DAG (C20 Drill 11)** | Broker auth node (e.g., `Fyers(3)` HTTP `401 Invalid TOTP`) exhausts retries and enters `DEAD_LETTER` under edge policy `DEGRADED_CONTINUE` | DAG marks `Fyers(3)` `OFFLINE` in C01 (`0` leaked orders routed to `Fyers(3)`), emits C12 `P0` alert naming `Fyers(3)`, and continues warming the `2/3` healthy brokers (`Dhan`, `Zerodha`) to `DEGRADED_SUCCEEDED` before `09:00 IST`. | Mid-morning (e.g., `09:35 IST`), operator resolves auth / submits manual login and Lane 1 re-auth brings `Fyers(3)` `ONLINE` cleanly with **zero restart** of `trading-engine`. |
| `EC-C11-06` | **Hard dependency fails in Pre-Market DAG (e.g., Instrument Master or SPAN download)** | Node with `HARD_BLOCK` edge enters `DEAD_LETTER` | Downstream kernel-warmup and live-subscribe nodes transition to `CANCELLED`; DAG fails closed and emits C12 `P0` alert blocking live auto-start. | Operator resolves network/file source and replays failed DAG node from `JobsView`. |
| `EC-C11-07` | **Duplicate manual + scheduled trigger of the same heavy job** | PostgreSQL `UNIQUE (idempotency_key)` constraint violation (`SQLSTATE 23505`) | Enqueue API catches `23505` and returns the existing `job_id` and state with HTTP `200 OK` (`deduplicated: true`) instead of creating a duplicate run. | Automatic; protects CPU and NVMe I/O. |
| `EC-C11-08` | **Poison-pill job crashes worker process on every attempt** | `consecutive_crashes >= c11.retry.poison_pill_crash_limit` (`3`) | Reaper bypasses remaining retry attempts, moves job directly to `job_dlq` with `poison_pill = TRUE`, and fires C12 `P1` (Lanes 1–2) or `P3` (Lane 3). | Operator inspects crash stack/input payload, patches bug, and clicks Replay. |
| `EC-C11-09` | **Mac wakes from overnight sleep with 12 missed cron triggers** | Scheduler compares `last_fired_at` against `C10` schedule timeline | Applies per-schedule `CatchUpPolicy`: daily syncs (`COALESCE_LATEST`) run exactly once for latest trading date; C08 post-exit trackers (`RUN_EACH`) enqueue every missed horizon (`+5m..Expiry`). | Automatic; eliminates post-sleep job storms. |
| `EC-C11-10` | **NVMe disk free space drops below `15.0%` OR macOS `MEMORYPRESSURE_CRITICAL` fires** | C13 Valkey `tf:lakehouse:disk:free_pct < 15.0` / `statvfs()` `< 15.0%`, OR C15 emits `MEMORYPRESSURE_CRITICAL` on `tf.compute.telemetry` | Immediately publish `PAUSE_LANE` on `tf.jobs.control.3` (`30 s` cooperative grace) pausing all Lane 3 jobs (and disk-writing Lane 2 jobs if NVMe `< 15.0`), and emit C12 `P1` alert. | Automatic pause; resumes only once `tf:lakehouse:disk:free_pct >= 17.0` AND C15 memory pressure stays `NORMAL` for `30 s`. |
| `EC-C11-11` | **Postgres restarts or saturates mid-job during checkpoint flush** | `sqlx` connection timeout or `SQLSTATE 57P01` (`admin_shutdown`) | Worker pauses new unit processing, retries checkpoint write with bounded backoff up to `25 s` (within `90 s` lease); if still down, exits cleanly so stale-lock reaper recovers once DB returns. | Automatic recovery on Postgres restart; C12 `P0` emitted by Alertmanager. |
| `EC-C11-12` | **Checkpoint schema upgraded between binary deployments** | Deserializing `checkpoint_json` finds `schema_version < current` | Run deterministic `migrate_cursor(old) -> CheckpointCursor` converter; if incompatible, quarantine job to `job_dlq` with `CHECKPOINT_SCHEMA_MISMATCH` rather than silently resetting to zero. | Operator verifies migration or replays with `reset_cursor=true`. |
| `EC-C11-13` | **US Daylight Saving Time shifts MCX close from `23:30` to `23:55 IST`** | Daily schedule compilation queries C10 `MCX_CLOSE` for the exact trading date | `MCX_CLOSE+10m` resolves dynamically to `23:40 IST` or `00:05 IST` without any manual cron edits. | Automatic via C10 bi-temporal calendar. |
| `EC-C11-14` | **Special Weekend Session (e.g., Budget Saturday / Muhurat Trading)** | C10 returns `is_trading_day = true` with custom `open_ist`/`close_ist` | Market-Calendar Cron DSL compiles exact offsets relative to the special session open/close and auto-pauses Lane 3 during those special hours. | Automatic via C10 session table. |
| `EC-C11-15` | **Operator cancels an active DAG while 3 parallel nodes are running** | `POST /api/v1/jobs/dags/{id}/cancel` | Transactionally sets `CANCELLED` on all `QUEUED`/`WAITING_DEPS` children, sets `pause_requested=true` + cancel flag on `RUNNING` nodes, and publishes `CANCEL_JOB` over NATS. | Running workers abort at next checkpoint (`<= 30 s`) and release leases. |
| `EC-C11-16` | **Lane 3 research job leaks memory past `16384 MiB` RSS cap** | Supervisor samples `/proc` or macOS `proc_pid_rusage` every `1 s`; `rss_mib > 16384` for `5 s` | Supervisor triggers cooperative checkpoint flush (`PAUSE`), restarts worker subprocess cleanly to reclaim RAM, and re-queues job from exact checkpoint. | Automatic; emits C12 `P2` memory-cap restart notice. |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped Concurrency & Race Conditions ([Concurrency & Continuity Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Failure Scenario in C11 | Exact Protection & Recovery Contract | Verification Proof |
|---|---|---|---|
| **`RACE-09`** | Zombie C11 worker wakes after `90 s` lease expiry and attempts to overwrite newer checkpoint | Every `FOR UPDATE SKIP LOCKED` claim increments `lease_token`; fenced `UPDATE jobs ... WHERE job_id = $1 AND state = 'RUNNING' AND lease_token = $5` returns `0` rows on stale token -> `LeaseLostError` immediate abort (`0` clobbered checkpoints). | C11 fenced lease test |
| **`RACE-14`** | Overnight C17 / Lane 3 preemption (`08:40`/`08:45 IST`) racing with active write | Broadcasts `PAUSE_LANE` on Core NATS `tf.jobs.control.3` (`< 10 ms`); `30 s` cooperative grace -> `SIGTERM` (+30s) -> `SIGKILL` (+40s); paired with C13 `_staging/*.tmp -> rename` and fenced checkpoints (`0` corrupt Parquet files, `100%` GPU freed before `08:45 IST`). | C11/C13/C17 `SIGKILL` preemption drill |
| **`RACE-15`** | Midnight / IST boundary & US-DST MCX `23:30 <-> 23:55 IST` close shift | Market-Calendar Cron DSL resolves `MCX_CLOSE+10m` dynamically via `C10Calendar::next_fire_utc` (`23:40 IST` EDT / `00:05 IST` EST) and short-circuits per-exchange holidays cleanly. | C10/C11 `2020–2030` schedule suite |
| **`RACE-16`** | PostgreSQL `60 s` live outage or transient NATS/Valkey restart | On DB stall, workers pause new units and retry bounded within `90 s` lease (clean stale-lock takeover on DB return); on NATS/Valkey drop (`PRE-C11-07`), C11 degrades automatically to Postgres `SKIP LOCKED` polling (`100 ms`/`500 ms`/`2000 ms`). | [C20 Drill 10](C20_chaos_verification_harness.md) + `PRE-C11-07` test |

#### Operational Continuity Verification Checks
- **Startup & Pre-Market Degraded Start:** Verifies `PRE-C11-01..07` (PG17, `30 d` C10 coverage, checkpoint trait enforcement, Kahn cycle check, NTP `<= 500 ms`, NVMe `>= 15%`, NATS/Valkey); under [C20 Drill 11](C20_chaos_verification_harness.md), single broker auth failure (`DEGRADED_CONTINUE`) completes `DEGRADED_SUCCEEDED` on `4/5` healthy brokers before `09:00 IST` and restores the `5th` via Lane 1 mid-morning re-auth with zero engine restart.
- **Host Sleep & Crash Continuity:** Applies `COALESCE_LATEST` (daily syncs/compaction/backups fire once) vs `RUN_EACH` (C08 post-exit horizons & backfills); `SIGKILL` mid-job resumes via stale-lock reaper (`<= 90 s`) with `0` duplicate/skipped units; `3` consecutive hard crashes quarantine poison pills into `job_dlq`.
- **Resource & Live-Isolation Continuity:** Auto-pauses Lane 3 immediately on `tf:lakehouse:disk:free_pct < 15.0` (resumes `>= 17.0%` hysteresis) or `MEMORYPRESSURE_CRITICAL` (resumes after `30 s` `NORMAL`) and enforces `0` Lane 3 CPU/GPU footprint during `08:45–15:45 IST`.

#### Quantitative Performance & Data-Integrity Bounds ([Performance & Integrity Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **Latency & Concurrency Ceilings:** Checkpoint commit `< 5 ms` p99 (`< 15 ms` p99.9, hard `<= 65_536 B` payload cap); Lane 1 claim-to-start `< 250 ms` p99; `Core NATS` preemption broadcast `< 10 ms`; `< 15%` PostgreSQL 17 CPU under `500` queued jobs and `12` concurrent workers.
- **Storage & Memory Hygiene:** `jobs` table uses `fillfactor = 80` and aggressive `autovacuum_vacuum_scale_factor = 0.01` (`DATABASE_AND_SCHEMA_DESIGN.md`) keeping partial index `idx_jobs_claim_lane_run_after` `< 4 MiB` RAM-resident; Lane 3 RSS capped at `16_384 MiB` (`<= 50%` Apple Silicon Unified Memory ceiling); `0` duplicate claims and `0` stale checkpoint overwrites.

---

## 9. ADRs & RFCs

### `ADR-C11-01` — Extend Native `app-jobs` (Postgres `SKIP LOCKED`) Over External Orchestrator
- **Status:** Accepted (Pending User Review)
- **Context:** External workflow systems (Temporal, Apache Airflow, Prefect, Celery+RabbitMQ) introduce multiple extra databases, Python/Go runtime dependencies, and complex cluster operations that conflict with TrueFill's lean single-host pure-Rust architecture.
- **Decision:** Extend `rust-app-scaffold`'s existing `crates/app-jobs` with typed `CheckpointCursor` persistence, DAG parent/child tables, Indian Market-Calendar Cron DSL, and 3 Priority Lanes backed directly by PostgreSQL 17 `FOR UPDATE SKIP LOCKED`.
- **Alternatives Considered:** Temporal Server (rejected: heavy operational footprint and extra persistence layer); raw Tokio background tasks without Postgres state (rejected: zero crash persistence or DAG visibility).
- **Consequences:** Zero extra infrastructure containers, single ACID transaction boundary between application state and job checkpoints, and direct reuse of the scaffold's `JobsView` React component.

### `ADR-C11-02` — Mandatory Live-Market & Resource-Pressure Preemption for Lane 3 Heavy Research
- **Status:** Accepted (Pending User Review)
- **Context:** Running multi-core backtest sweeps, Parquet Zstd compactions, or Metal GPU training during NSE/BSE/MCX trading hours or under Unified Memory/NVMe stress causes memory bandwidth contention, thermal throttling, and NVMe I/O queues that degrade [C09](C09_unified_deterministic_kernel.md) tick-to-order tail latency.
- **Decision:** Enforce a coordinated pre-market shutdown (`08:40 IST` C17 soft-stop of new trials -> `08:45 IST` `NSE_OPEN - 30m` C11 cooperative pause with `30 s` grace, followed by `SIGTERM` at `+30 s` and `SIGKILL` at `+40 s`) plus immediate Lane 3 pause whenever C15 emits `MEMORYPRESSURE_CRITICAL` on `tf.compute.telemetry` or C13 reports `tf:lakehouse:disk:free_pct < 15.0`. An explicit opt-in flag (`c11.lane3.allow_ecore_live_override = true`) restricts Lane 3 strictly to Apple Silicon E-cores (`ThreadQosRole::BatchResearch` / `QOS_CLASS_UTILITY`) with Metal GPU disabled.
- **Alternatives Considered:** Unthrottled 24x7 research workers (rejected: unacceptable live tail-latency jitter); hard OS-level `SIGSTOP` without checkpointing (rejected: leaves open Postgres locks and stale leases).
- **Consequences:** Guaranteed P-core isolation during market hours while utilizing 100% of overnight and weekend Apple Silicon hardware.

### `ADR-C11-03` — Monotonic Fencing Token (`lease_token`) on Every Checkpoint Commit
- **Status:** Accepted (Pending User Review)
- **Context:** If a worker stalls (macOS sleep, heavy GC/swap, or network partition) for more than `90 s`, the stale-lock reaper reclaims the job for another worker. When the stalled worker wakes up, a naive `UPDATE jobs SET checkpoint_json = ... WHERE job_id = $1` would silently clobber newer progress.
- **Decision:** Increment an atomic `BIGINT lease_token` on every claim and include `AND lease_token = $5` on every checkpoint commit and final completion query. Zero affected rows triggers immediate self-termination (`LeaseLostError`).
- **Alternatives Considered:** Relying solely on `worker_id` equality (rejected: fails if the same worker process restarts with the same ID and re-claims the row).
- **Consequences:** Mathematically eliminates split-brain checkpoint corruption across crashes and pauses.

### `RFC-C11-01` — 90-Day Job Checkpoint Retention & C13 Parquet Cold Archival
- **Problem:** Retaining millions of completed `jobs` and `job_dag_runs` rows indefinitely in PostgreSQL 17 bloats B-tree indexes and slows vacuum cycles.
- **Proposal:** Schedule a weekly Lane 2 C11 maintenance job (`FIXED_IST(03:00);CATCHUP=COALESCE_LATEST` on Sundays) that exports terminal `SUCCEEDED`, `CANCELLED`, and `SKIPPED_HOLIDAY` rows older than `90 days` into partitioned Zstd Parquet files under [C13](C13_medallion_data_pipeline.md) (`gold/platform_ops/jobs/year=YYYY/month=MM/`), verifies row count and SHA-256 checksum, and then deletes archived rows in `5,000`-row chunks. Unreplayed `job_dlq` rows are never pruned.

### `RFC-C11-02` — Adaptive Lane 3 Thermal & Memory Pressure Throttling on Apple Silicon
- **Problem:** Long overnight Metal GPU and multi-core CPU sweeps on fanless or compact Mac Studios can trigger macOS thermal pressure or unified-memory swap thrashing before hitting `MEMORYPRESSURE_CRITICAL` or the hard `16384 MiB` RSS cap.
- **Proposal:** Consume macOS `NSProcessInfo.thermalState` and `MEMORYPRESSURE_WARN` from [C15](C15_apple_silicon_compute_engine.md) (`tf.compute.telemetry`) inside `services/research-worker`. On `ThermalState::Serious` or `MEMORYPRESSURE_WARN`, dynamically halve `c11.lane3.max_workers` (floor `1`) and insert a `250 ms` cool-down pause between trial batches; restore full concurrency once state returns to `Nominal` for `120 s`.

---

## 10. Verification & Acceptance Criteria

### 10.1 Unit & Property Tests
- [ ] `cron_dsl` parser property tests validate all EBNF productions (`NSE_OPEN-30m`, `NSE_CLOSE+15m`, `MCX_CLOSE+10m`, `EXPIRY_DAY_ONLY`, `TRADING_DAYS_ONLY`, `COALESCE_LATEST`, `RUN_EACH`) and reject malformed offsets with zero panics (`100%` branch coverage on parser).
- [ ] `backoff` unit tests confirm `delay_secs` strictly obeys `min(300, 2^attempt * 2) + rand(0..1s)` across attempts `1..=10` and never exceeds `301.0 s`.
- [ ] `dag` Kahn topological sort test detects 2-node, 3-node, and self-loop cycles (`100%` rejection rate).
- [ ] `checkpoint` serializer round-trips all 8 `CheckpointCursor` variants and enforces the `65,536`-byte payload ceiling.

### 10.2 Integration & Contract Tests
- [ ] Pre-Market DAG test (C20 Drill 11) verifies: (a) NSE holiday triggers `SKIPPED_HOLIDAY` in `< 500 ms`, (b) MCX-only holiday runs MCX nodes only, (c) `Fyers(3)` auth failure under `DEGRADED_CONTINUE` marks `Fyers(3)` `OFFLINE` (`0` leaked orders, C12 `P0`), warms the `2/3` healthy brokers to `DEGRADED_SUCCEEDED` before `09:00 IST`, and mid-morning Lane 1 re-auth restores `Fyers(3)` `ONLINE` with zero restart of `trading-engine`, and (d) SPAN download failure under `HARD_BLOCK` halts kernel warmup.
- [ ] Idempotency test fires `50` concurrent enqueue requests with identical `idempotency_key` and asserts exactly `1` `jobs` row is created.
- [ ] Fencing-token test simulates a stalled worker committing with stale `lease_token = 1` after takeover (`lease_token = 2`) and asserts `0` rows updated + `LeaseLostError`.

### 10.3 Performance, Load & Latency Gates
- [ ] Benchmark commits `10,000` sequential `CheckpointCursor` updates against PostgreSQL 17 and verifies `p99 < 5 ms` and `p99.9 < 15 ms`.
- [ ] Lane 1 pickup benchmark under `500` queued Lane 2–3 jobs confirms Lane 1 claim-to-start latency `< 250 ms` p99.
- [ ] Concurrent worker stress test (`12` workers across Lanes 1–3 claiming `1,000` jobs) verifies `0` duplicate claims and `< 15%` Postgres CPU utilization.

### 10.4 Chaos, Crash-Recovery & Fail-Safe Drills
- [ ] Crash-recovery drill sends `SIGKILL` to `research-worker` at `40.00%` progress of a `1,000`-unit `BacktestOptSweep` job, waits for stale-lock takeover (`<= 90 s`), and verifies completion at `100.00%` with exactly `1,000` distinct output records (`0` duplicates, `0` skipped units).
- [ ] Live-market & resource-pressure preemption drill verifies: (a) C17 soft-stops new trials at `08:40 IST`, (b) at `08:45 IST` (`NSE_OPEN - 30m`) C11 enforces cooperative pause (`30 s` grace -> cooperative yield in `< 10 s`, or hung worker `SIGTERM` at `30 s` + `SIGKILL` at `40 s`), and (c) injecting `MEMORYPRESSURE_CRITICAL` on `tf.compute.telemetry` (C15) or `tf:lakehouse:disk:free_pct = 14.2` (C13) pauses Lane 3 immediately until memory pressure returns `NORMAL` (`30 s`) and disk free recovers to `>= 17.0%`.
- [ ] Poison-pill drill injects deterministic panic on every execution and verifies quarantine to `job_dlq` (`poison_pill = true`) after `3` consecutive crashes, C12 alert emitted, and clean UI replay after fix.

### 10.5 Component Definition of Done (DoD)
Aligned with the universal 8-gate contract in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md):
1. **Gate 1 — Spec Parity:** All 8 typed `CheckpointCursor` variants, Market-Calendar Cron DSL EBNF, `m0010` 4 C11 tables + partial indexes, `tf.jobs.*`, and `tf:jobs:*` match C11 and [Async Eventing & External Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) 1:1.
2. **Gate 2 — Code Hygiene:** `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; every job error mapped through `thiserror 2.0`; structured `tracing` spans carry `job_id`, `dag_run_id`, and `lane`.
3. **Gate 3 — Static, Arch & Supply-Chain:** `make check`, `make arch` (`ARCH-02`, `ARCH-04` isolating `research-worker` from live brokers/certs, `ARCH-05`, `ARCH-12`), and `make deny` pass on both native macOS ARM64 and Linux Docker CI.
4. **Gate 4 — Unit & Property Tests:** `make verify` passes Cron DSL EBNF `proptest`, exponential backoff bounds, Kahn cycle rejection, and `CheckpointCursor` `<= 65_536 B` round-trip tests.
5. **Gate 5 — Real-Infra Integration & Migrations:** `make check-migrations` passes reversible `m0010` (`up -> down -> up`) on PostgreSQL 17; `50`-concurrent-enqueue idempotency, fenced `lease_token` rejection (`RACE-09`), and C20 Drill 11 Pre-Market DAG tests pass.
6. **Gate 6 — Benchmarks & Load Gates:** `criterion 0.8` + load harness confirm `< 5 ms` p99 checkpoint commit, `< 250 ms` p99 Lane 1 pickup, and `< 15%` PG17 CPU across `500` queued jobs / `12` active workers with `0` duplicate claims.
7. **Gate 7 — OpenAPI Contracts & Docs:** `make contracts` (`scripts/dump-and-diff-openapi.sh`) yields `0` diff across `/api/v1/jobs/*` and `JobsView` TypeScript bindings; zero broken relative links.
8. **Gate 8 — Solo-Ops Runbook, Metrics & Chaos Drills:** `tf_c11_*` Prometheus metrics wired to C12 `P0`–`P3`; mid-job `SIGKILL`, `08:40`/`08:45 IST` + `MEMORYPRESSURE_CRITICAL` + `< 15%` NVMe preemption, poison-pill DLQ replay, and C20 Drill 11 pass with solo DLQ triage runbook.

---

## 11. Traversal

- **Previous:** [C10 — Bi-Temporal Market Rules Ledger](C10_bitemporal_market_rules_ledger.md) | **Next:** [C12 — Notification & Alerting Engine](C12_notification_alerting_engine.md)
- **Deep Recursive Sub-Spec:** [C10 / C11 / C12 / C13 Sub-Spec — Rules, Jobs, Alerts & Lakehouse Spec](subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md)
- **Implementation Plan & Beads:** [P1 — C11 Jobs & C12 Alerting](../implementation_plan/phase1/P1_f2_f3_c11_jobs_and_c12_alerts.md) (`tf-p1-f2`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Async Events & Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [API & Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md) | [Coding & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Perf & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Connected:** [C01 Brokers](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C04 Strategy](C04_automated_strategy_discovery.md) | [C05 ML](C05_strategy_ml_runtime_management.md) | [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | [C10 Rules](C10_bitemporal_market_rules_ledger.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C13 Lakehouse](C13_medallion_data_pipeline.md) | [C15 Apple Silicon](C15_apple_silicon_compute_engine.md) | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | [C21 Tax](C21_indian_itr_tax_accounting.md) | [C22 Screener](C22_autonomous_instrument_screener.md) | [C23 Data Analytics](C23_data_analytics_and_readiness.md) | [UI Cockpit](UI_operator_command_center.md)
