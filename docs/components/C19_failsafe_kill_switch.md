# C19 — Fail-Safe Multi-Level Kill Switch & Emergency Watchdog

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C19` |
| **Build Phase** | Phase 2 |
| **Primary Crates** | `crates/tf-governance` (safe latch, flatten, quorum & re-arm logic), `crates/tf-shm` (quarantined POSIX `/tf_kill_watchdog_v1` FFI leaf crate), `bins/tf-watchdog`, `bins/tf-cli` |
| **Helper Modules** | `tf_governance::{kill_switch, watchdog_ipc, flatten_engine, quorum, rearm}` (canonical registry aliases: `tf_governance::{kill_latch, flatten}`) + `tf_shm::{WatchdogShmRegion, ShmKillLatch}` |
| **Service Binary** | Standalone `tf-watchdog`, embedded latch in `tf-trading-engine`, isolated OOB proxy in `tf-api-gateway`, triple-path CLI `tf-cli` (`truefill kill`) |
| **Docker / `launchd` Topology** | macOS `launchd`: `com.truefill.watchdog` (P-Core, boots first, creates/mlocks `/tf_kill_watchdog_v1`), `com.truefill.trading-engine` (P-Core); Docker: `truefill-api-gateway` (zero-rate-limit `/oob-kill/trip` proxy behind `truefill-ingress` Caddy), `truefill-egress` (Envoy static-IP emergency cancel), `truefill-db`, `truefill-redis-safety` / `truefill-redis`, `truefill-nats`, `truefill-openbao` |
| **SeaORM Migration ID(s)** | [`m0013_tf_c09_kernel_and_c19_kill_switch.rs`](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`kill_switch_state`, `kill_switch_events`, `kill_rearm_challenges` in `crates/app-migrations/src/`) |
| **Lint Policy** | `crates/tf-governance`, `bins/tf-watchdog`, and `bins/tf-cli` stay `100%` `#![forbid(unsafe_code)]` via `[lints] workspace = true`; raw POSIX `/tf_kill_watchdog_v1` `shm_open`/`fchmod(0600)`/`ftruncate(384)`/`mmap`/`mlock`/`munmap` and `kill(pid, 0)` calls are quarantined strictly inside audited leaf crate `crates/tf-shm` (`~200 LOC`) with `#![deny(unsafe_op_in_unsafe_fn)]`, `#![deny(clippy::undocumented_unsafe_blocks)]`, zero `pub unsafe fn`, and `crates/arch-tests` `ARCH-02` allowlist |
| **Profitability Pillar** | Primary **(C) Capital Survival & Tail Protection** \| Secondary **(D) Solo-Ops Automation** ([Pillar 1: Solo Profitability Mission](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Deep Recursive Sub-Spec** | [SUB-C18-C19 — Governance Cryptography, Shared-Memory Latch & Flatten Protocol](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) \| [C03/C16 Pre-Market Risk, MIS Short Margins & Top-20 Allocator](subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) |
| **Implementation Plan** | [P2 — C09 Kernel, C18 Certs & C19 Kill (`tf-p2-f5`)](../implementation_plan/phase2/P2_f5_f6_c19_kill_and_c18_certs.md) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Primary Services** | Independent `tf-watchdog` OS process + `< 10 ns` atomic shared-memory latch inside `services/trading-engine` ([C09](C09_unified_deterministic_kernel.md)) + out-of-band localhost/Tailnet listener (`127.0.0.1:9199/oob-kill/trip`) & isolated zero-rate-limit `api-gateway` proxy (`POST /oob-kill/trip`) |
| **Scaffold Reuse** | `Valkey 8`, `PostgreSQL 17`, `NATS JetStream`, `app-audit`, `app-auth` (TOTP re-arm), `OpenBao` |
| **Upstream Deps** | [C01 Brokers](C01_broker_gateway_market_data.md), [C03 RMS](C03_indian_rms_span_charges.md), [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) (freeze qty & circuit bands), [C12 Alerts](C12_notification_alerting_engine.md), [C16 Constraints](C16_user_constraints_policy_engine.md), [C18 Gates](C18_lifecycle_broker_approval_gates.md) |
| **Downstream Users** | [C02 OMS](C02_oms_l5_simulator.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C17 AutoFactory](C17_autonomous_alpha_loop.md), [C20 Chaos Harness](C20_chaos_verification_harness.md), [UI](UI_operator_command_center.md) |

---

## 1. PRD

### 1.1 Plain-English Problem Statement
When a runaway order loop floods a broker API, a market flash-crash hits while holding short options, or `trading-engine` deadlocks in an infinite loop, you **cannot** rely on the React web UI, `api-gateway`, NATS queues, or `trading-engine` itself to save your capital. Normal software paths fail at the exact moment an emergency begins.

**C19 is TrueFill's independent emergency brake — engineered to work even when every other service is degraded, congested, or frozen.** It runs as the **very first gate (`< 10 ns`)** inside [C09 Kernel](C09_unified_deterministic_kernel.md) via a 384-byte (`3 × 128 B` cache-line-aligned, `#[repr(C, align(128))]`) POSIX shared-memory `WatchdogShmRegion` (Cache Line 0 = 128B `AtomicU64` kill bitmap, Line 1 = 128B heartbeat, Line 2 = 128B watchdog status), persists **strictly fail-closed** across crashes using a Valkey + PostgreSQL quorum, executes **hedge-safe, freeze-qty-sliced `FLATTEN_ALL`** square-offs that never drop protective long hedges before short option legs, deploys a completely separate **[Dead-Man's Watchdog](../GLOSSARY.md) OS binary (`tf-watchdog`)** that cancels open broker orders if `trading-engine` freezes or dies, and enforces **zero-friction tripping with strict 2-step TOTP + broker-reconciliation human re-arming**.

### 1.2 Personas & User Stories
- **Live Options Seller:** *"When I hit `FLATTEN_ALL`, TrueFill must cancel working orders immediately, query live broker positions so it never reverses a manually closed leg, close my short CE/PE legs before my protective long hedges, slice past NSE freeze quantities, fall back to stepped marketable limit orders if a broker blocks raw market orders, and keep retrying past HTTP 500 errors while paging me at P0."*
- **Panic-Ready Solo Operator:** *"If my browser freezes or `api-gateway` stalls, I want instant zero-TOTP kill triggers via Telegram `/kill`, SSH CLI (`truefill kill --scope global --mode flatten`), and an out-of-band localhost/Tailnet HTTP endpoint that skips every rate limiter and queue."*
- **Risk-Averse Capital Owner:** *"If `trading-engine` hangs in a deadlock, I want an independent OS watchdog (`tf-watchdog`) to detect missed heartbeats in 3 seconds and cancel every working order directly at the brokers. And if the server reboots after a kill or while Postgres is down, TrueFill must boot **STILL KILLED** until I reconcile and enter my 6-digit TOTP code."*

### 1.3 Success KPIs & Measurable Outcomes
| KPI | Measurement Method | Target |
|---|---|---|
| C09 hot-path latch evaluation latency | Criterion benchmark of `KillLatchShm::check_order()` | `< 10 ns` p99 (`1` atomic `Acquire` load on clear path) |
| Local out-of-band trip-to-latch-set latency | CLI / `127.0.0.1:9199` -> C09 shared-memory bit flip | `< 50 ms` p99 (`< 5 ms` via direct SHM CLI) |
| Telegram `/kill` end-to-end trip latency | Telegram webhook -> C12 -> C19 latch flip | `< 500 ms` p95 |
| `tf-watchdog` hang detection & cancel start | C20 Drill 06 (`SIGSTOP` / `kill -9` on `trading-engine`) | `< 5,000 ms` (default `3,000 ms` heartbeat timeout) |
| Silent live resumption after crash/split-brain | Fail-closed boot matrix tests (9/9 cells) | `0` unauthorized armed boots |
| Naked short or accidental reversal during `FLATTEN_ALL` | C20 Drill 02 (`HTTP 500` + illiquid option market reject) | `0` unhedged excess / `0` reverse positions |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
C19 is the non-negotiable survival floor of TrueFill's [Pillar 1 North Star](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), holding `P(Drawdown >= 25%) < 0.1%` while allowing one solo operator to trade multi-broker Indian F&O and evening MCX sessions inside `<= 15 min/day` active effort:
1. **Preventing Single-Event Ruin (`-₹2,50,000` to `-₹6,00,000` Cost Avoidance):** On a leveraged `₹25,00,000` options book, a hung trading engine, runaway strategy loop, or ill-ordered square-off that closes long protective hedges before short legs can erase half a year of net alpha in seconds. C19's `< 10 ns` `AtomicU64` latch, standalone `tf-watchdog` (`< 15 MB` RSS, `3,000 ms` dead-man timer cancelling open orders in `< 5 s`), and 7-phase short-first hedge-safe `FLATTEN_ALL` contain worst-case operational tail risk mechanically.
2. **Zero-Friction Panic Brake, Zero-Drift Resumption:** Tripping requires zero TOTP across five independent channels (UI Sticky Safety Header `/oob-kill/trip`, raw-HTML crash fallback, Telegram `/kill`, CLI `truefill kill`, and direct `127.0.0.1:9199/oob-kill/trip`), whereas re-arming enforces the 9-cell fail-closed boot quorum plus 2-step live C01 reconciliation and single-use RFC 6238 TOTP so the system never silently resumes on stale positions.
3. **True Autonomous Sleep & Intraday Peace of Mind:** Automatic circuit breakers (runaway OPS `> 20/s`, 3-broker blackout `> 15 s`, C03/C16 hard breaches, C18 `DRAIN_ONLY` `3,600 s` expiry) act faster than human reflexes, letting the operator stay focused on weekly `<= 60 min` strategy governance rather than terminal babysitting.

---

## 2. Requirements & Scope

### 2.1 Detailed Functional Requirements (`FR-C19-*`)
- **`FR-C19-01` — 4 Scopes × 3 Action Modes Precedence & Lock-Free Bitmask:**
  - **4 Scopes:** `Global` (all live trading + sets `c17_autonomy_halted`), `BrokerAccount(BrokerId, slot 0..15)`, `Segment(NSE_EQ|BSE_EQ|NFO|BFO|MCX)`, and `Strategy(slot 0..255)`.
  - **3 Escalating Action Modes:**
    - `0b00` = `ARMED` (normal operation).
    - `0b01` = `HALT_NEW_ENTRIES` (blocks all `Opening`/`ScaleIn` orders; permits `RiskReducing` stops/exits).
    - `0b10` = `CANCEL_ALL` (implies `HALT_NEW_ENTRIES` + cancels every working/open/trigger-pending order in scope via C01 priority lane).
    - `0b11` = `FLATTEN_ALL` (implies `CANCEL_ALL` + executes the 7-phase hedge-safe emergency square-off in `FR-C19-04`).
  - **Strict Precedence Rule:** Modes escalate monotonically (`ARMED < HALT_NEW_ENTRIES < CANCEL_ALL < FLATTEN_ALL`). Effective mode for any order is:
    $$M_{\text{eff}} = \max\!\big(M_{\text{Global}},\; M_{\text{Broker}}(b),\; M_{\text{Segment}}(g),\; M_{\text{Strategy}}(s)\big)$$
    A narrower `ARMED` scope can **never** override a broader `KILLED` scope, and a lower mode can **never** silently downgrade an active higher mode without formal 2-step re-arm.
- **`FR-C19-02` — `< 10 ns` 384-Byte (`3 × 128 B` Cache-Line-Aligned, `#[repr(C, align(128))]`) `WatchdogShmRegion` Latch:** Pack `global_mode` (2 bits), 5 segments (10 bits), 16 broker slots (32 bits), `any_strategy_killed_flag` (1 bit), `c17_autonomy_halted` (1 bit), `fail_closed_boot_lock` (1 bit), `watchdog_tripped` (1 bit), and monotonic `latch_epoch` (16 bits) into Cache Line 0 (`128 B` kill bitmap `AtomicU64`) of the 384-byte (`3 × 128 B` cache-line-aligned) POSIX shared-memory `WatchdogShmRegion` `/tf_kill_watchdog_v1` (Cache Line 0 = 128B kill bitmap, Line 1 = 128B heartbeat, Line 2 = 128B watchdog status). On the normal clear path, C09 performs **one** `AtomicU64::load(Ordering::Acquire)` and checks `(bits & 0x0000_FFFF_FFFF_FFFF) == 0` in `< 5 ns`, skipping the secondary `[AtomicU64; 8]` 256-strategy bitmap completely.
- **`FR-C19-03` — Independent Dead-Man's Watchdog (`tf-watchdog`) & IPC Heartbeat Ring:** Run `tf-watchdog` as a minimal, standalone OS binary supervised independently by `launchd` (macOS) or `systemd`/Docker (Linux) with zero shared runtime, Tokio reactor, or memory allocator with `trading-engine`. `trading-engine` updates cache-line-isolated `heartbeat_seq: AtomicU64`, `last_ts_ns: AtomicI64` (`CLOCK_MONOTONIC`), and `open_working_orders: AtomicU32` on every kernel iteration (and at least every `<= 10 ms` idle tick, matching C09 `kernel.heartbeat.interval_ms = 10`). If `now_mono_ns - last_ts_ns > watchdog_timeout_ms * 1_000_000` (default `3_000 ms`, valid `[1_000..15_000]`) OR `kill(engine_pid, 0) == ESRCH` without `engine_state == SHUTDOWN_CLEAN (3)`, `tf-watchdog` immediately:
  1. Sets `watchdog_tripped = 1` and `global_mode = CANCEL_ALL` directly in Cache Line 0 (`128 B` kill bitmap) of the 384-byte (`3 × 128 B` cache-line-aligned) POSIX shared-memory `/tf_kill_watchdog_v1` (`WatchdogShmRegion`).
  2. Persists `CANCEL_ALL` to Valkey (`tf:c19:kill:global:all` + `tf:c19:epoch`) and Postgres (`kill_switch_state` + `kill_switch_events`).
  3. Cancels every working broker order directly via C01 REST using read-only emergency broker session tokens from OpenBao (`secret/truefill/c01/sessions/*`, KV v2 API `secret/data/truefill/c01/sessions/*`) when `open_working_orders > 0` or broker state uncertain.
  4. Fires a **C12 P0 alert** directly (and via fallback HTTPS webhook if `event-worker` is down).
- **`FR-C19-04` — Deterministic 7-Phase Hedge-Safe `FLATTEN_ALL` Algorithm:**
  1. **Latch First (`< 10 ns`):** Atomically set `FLATTEN_ALL` (`0b11`) in SHM bitmap, mirror to Valkey + Postgres, and publish `tf.kill.latch`.
  2. **Cancel Working Orders:** Query live broker `order_book` via C01 priority lane; cancel every working/open/SL-trigger order in scope; await confirmation up to `cancel_confirm_timeout_ms` (`2_000 ms`).
  3. **Fetch Fresh Live Positions:** Query live broker `positions` REST API directly from C01 (never trust stale local cache alone); filter legs matching scope with `net_qty != 0`. If `net_qty == 0`, skip (idempotent — zero accidental reverse positions).
  4. **Hedge-Safe Sort Order (Monotonic Margin Reduction):** Partition open legs into three strict buckets:
     - **Bucket 1 (Highest Priority):** `Short Options` (`CE`/`PE` with `net_qty < 0`), sorted by descending SPAN margin / absolute gamma exposure.
     - **Bucket 2:** `Futures & Equities` (`FUT`/`EQ`, both short and long).
     - **Bucket 3 (Lowest Priority):** `Long Protective Hedges` (`CE`/`PE` with `net_qty > 0`) — dispatched **strictly after** Bucket 1 short options on the same underlying are confirmed filled (`net_qty == 0`), OR as a broker-native atomic spread-close basket where supported.
  5. **Slice by C10 `freeze_qty`:** Split any leg with `abs(net_qty) > c10.freeze_qty(instrument_key, now_ns)` into lot-aligned child slices `<= freeze_qty`, paced through C01's reserved emergency OPS lane.
  6. **Submit `MARKET` with 4-Stage Step-Limit Fallback:** Dispatch each slice as `MARKET` (`OrderIntent::EmergencyFlatten`). If the broker rejects `MARKET` (e.g., SEBI/broker illiquid option restriction), immediately resubmit progressive marketable `LIMIT` slices spaced by `step_limit_retry_ms` (`500 ms`), rounded to exchange tick size:
     - Stage 1: `mid - 1%` (sell) / `mid + 1%` (buy-to-cover)
     - Stage 2: `mid - 2%` (sell) / `mid + 2%` (buy-to-cover)
     - Stage 3: `mid - 5%` (sell) / `mid + 5%` (buy-to-cover)
     - Stage 4: `lower_circuit_band` (sell) / `upper_circuit_band` (buy-to-cover)
  7. **Verify Zero Exposure + P0 Escalation:** Re-query broker `positions` using exponential backoff (`250 ms -> 500 ms -> 1_000 ms -> 2_000 ms -> 5_000 ms`, up to `flatten_verify_attempts = 12`) until `net_qty == 0` across every scoped leg. If any leg remains open or broker returns repeated HTTP 5xx, fire **C12 P0 continuous escalation** every `30 s` detailing exact `BrokerId`, `InstrumentId`, remaining `net_qty`, and broker error code.
- **`FR-C19-05` — Multi-Channel Out-of-Band Triggers & Automatic Breakers:**
  - *Manual (Zero TOTP required to trip — close-only operator controls):* Sticky red header bar in [UI](UI_operator_command_center.md) (**`EMERGENCY STOP`** & **`Flatten All`** — zero automated `NRML`/`CNC`/`BTST` reopen controls, pure `IntradayMisOrder` `ARCH-14` alignment), authenticated Telegram `/kill [global|broker|segment|strategy] [halt|cancel|flatten]` ([C12](C12_notification_alerting_engine.md)), local CLI (`truefill kill --scope global --mode flatten`), direct out-of-band HTTP listener on `tf-watchdog` / `trading-engine` (`POST http://127.0.0.1:9199/oob-kill/trip`, optional Tailnet IP) authenticated with OpenBao bearer token `secret/truefill/c19/emergency_token`, and an isolated zero-rate-limit proxy on `services/api-gateway` (`POST /oob-kill/trip` -> `http://127.0.0.1:9199/oob-kill/trip`) for UI, Tailnet PWA, and Telegram `/kill` bypassing normal queues and rate limiters.
  - *CAS Boundary Safe-Flatten:* Automatically preempts broker auto-square-off and Closing Auction Sessions (`15:30–15:45 IST` CAS, `15:40–16:00 IST` Post-Close) by initiating safe contiguous flat inside `15:05–15:10 IST` (EQ/F&O), `15:00–15:05 IST` (expiry F&O), and `22:55–23:00 IST` (MCX).
  - *Automatic Circuit Breakers:* Runaway strategy OPS (`> runaway_ops_per_sec = 20` orders in `1 s` -> auto-trips `Strategy` `CANCEL_ALL` in `< 10 ms`), C03 hard max-loss or peak-margin breach, `RACE-25` `08:45 IST` pre-market broker funds fetch failure, C16 hard drawdown/loss breach, unexplainable C01/C02 reconciliation discrepancy, total 3-broker feed blackout (`> feed_blackout_kill_secs = 15 s`) while holding open short options, and C18 `DRAIN_ONLY` `100%` (`3_600 s`) wind-down expiry (trips scoped `KillScope::Strategy { slot }` `KillMode::FlattenAll`).
- **`FR-C19-06` — Strict Fail-Closed Boot Quorum Matrix (Valkey + PostgreSQL + `host_session_locks`):** At startup, `trading-engine` sets `fail_closed_boot_lock = 1` immediately, runs `host_probe` (single-host auto-detection working on M2 Air, M4 Pro, M5 Max, or any unknown cloud Linux/macOS VM), and acquires/verifies **`host_session_locks`** (`m0021_tf_c22_screener_and_host_runtime.rs`: if another live host already holds the lock or the lock epoch is stale, halts immediately as **`KILLED_FAIL_CLOSED: HOST_LOCK_HELD`** *before* opening broker sockets or unlatching live orders), alongside evaluating BOTH Valkey (`tf:c19:kill:*`) and PostgreSQL (`kill_switch_state`):

| Valkey State | PostgreSQL State | Epoch & Recon Check | Resulting Boot State | Alert Emitted |
|---|---|---|---|---|
| `CLEAR` | `CLEAR` | Epochs equal AND clean C01 recon | **`ARMED`** (`fail_closed_boot_lock = 0`) | C12 P2 Ready |
| `CLEAR` | `CLEAR` | Epoch mismatch OR C01 recon mismatch | **`KILLED_FAIL_CLOSED (HALT)`** | C12 P0 Split-Brain / Recon |
| `KILLED (any mode)` | `CLEAR` | Any | **`KILLED_FAIL_CLOSED (max mode)`** | C12 P0 Store Divergence |
| `CLEAR` | `KILLED (any mode)` | Any | **`KILLED_FAIL_CLOSED (max mode)`** | C12 P0 Persisted Kill |
| `KILLED` | `KILLED` | Any | **`KILLED_FAIL_CLOSED (max mode)`** | C12 P1 Persisted Kill |
| `UNREACHABLE` | `CLEAR` | Any | **`KILLED_FAIL_CLOSED (HALT)`** | C12 P0 Valkey Down |
| `CLEAR` | `UNREACHABLE` | Any | **`KILLED_FAIL_CLOSED (HALT)`** | C12 P0 Postgres Down |
| `UNREACHABLE` | `KILLED` | Any | **`KILLED_FAIL_CLOSED (max mode)`** | C12 P0 Valkey Down + Killed |
| `KILLED` / `UNREACHABLE` | `UNREACHABLE` | Any | **`KILLED_FAIL_CLOSED (HALT)`** | C12 P0 Quorum Unreachable |

- **`FR-C19-07` — Strict 2-Step Human Re-Arm Workflow:**
  - *Step 1 (`POST /api/v1/kill/rearm/preflight`):* Executes live C01/C02 broker order & position reconciliation across every broker in scope, verifies Valkey + Postgres quorum health and live feed freshness, and issues a short-lived `rearm_challenge_id` (TTL `120 s`) cryptographically bound to `recon_snapshot_hash`. Fails if ANY open discrepancy exists.
  - *Step 2 (`POST /api/v1/kill/rearm/confirm`):* Operator submits `rearm_challenge_id`, valid single-use RFC 6238 **6-Digit Phone Code (Authenticator App)** (`app-auth` offline 30-second rolling TOTP code from Apple Passwords / Google Authenticator / 1Password / Authy — **never** an SMS OTP, **never** required to trip Emergency Stop, required strictly to resume after Emergency Stop), and mandatory non-empty `reason` (`12..500` trimmed chars). Atomically writes immutable `app-audit` record, updates Postgres + Valkey, clears scoped bitmask + increments `latch_epoch`, publishes `tf.kill.latch`, and fires C12 P1 confirmation.
- **`FR-C19-08` — External Cloud Dead-Man Heartbeat (v1 Mandatory) & ISP Blackout Coordination with Exchange-Resident `Disaster SL-L`:**
  - `tf-watchdog` emits a lightweight HTTPS heartbeat every `30 s` (`tf.c19.external_ping_url`, **mandatory v1 scope**) to an independent external uptime monitor during C10 active market hours. If the entire local machine loses power or suffers an ISP blackout while holding open live positions, the external monitor pages the operator (`P0`) within `60–90 s`.
  - **Exchange-Resident `Disaster SL-L` Coordination:** Because every open live position carries a server-side `Disaster SL-L` mirrored in `oms_disaster_sl_links` (`m0023`, [SUB-C02-C05-C17-EXEC-RL](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)), catastrophic downside remains capped at the exchange even during total host power/ISP loss. On recovery, C02's **4-Step Disconnect Reconnect Barrier** pauses entries, verifies `EXEC_HOT` + `QUORUM_PEER` + fresh `LiveBrokerAccountState`, reconciles `Ambiguous` orders and all `Disaster SL-L` links (`RACE-21`/`RACE-22`), and resumes only after clean verification.

### 2.2 Non-Functional Requirements & SLAs (`NFR-C19-*`)
| Metric | Exact Target | Enforcement |
|---|---|---|
| C09 hot-path latch check | `< 10 ns` p99 (`< 20 ns` p99.9) | Single `AtomicU64::load(Ordering::Acquire)` on aligned cache line |
| Out-of-band CLI / localhost trip latency | `< 50 ms` p99 (`< 5 ms` SHM write) | Direct SHM + `127.0.0.1:9199` bypassing `api-gateway` & NATS |
| Telegram `/kill` trip latency | `< 500 ms` p95 | Priority C12 webhook straight to `127.0.0.1:9199` |
| `tf-watchdog` memory footprint | `< 15 MB` RSS | Minimal statically-linked Rust binary (`mlock`ed SHM) |
| Silent armed resume on ambiguity | `0` | 9-cell quorum truth table defaults fail-closed |
| Re-arm TOTP replay resistance | `0` replays | Single-use TOTP window tracking in `app-auth` + `rearm_challenge_id` |

### 2.3 Configuration Reference Table
| Config Key (`tf.c19.*`) | Type | Default | Unit | Valid `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `tf.c19.watchdog_timeout_ms` | `u32` | `3000` | milliseconds | `[1000..15000]` | Watchdog trips `CANCEL_ALL` when `now_mono_ns - last_ts_ns > value * 1_000_000` |
| `tf.c19.watchdog_poll_interval_ms` | `u32` | `250` | milliseconds | `[50..1000]` | Sleep cadence of `tf-watchdog` polling loop |
| `tf.c19.engine_heartbeat_max_gap_ms` | `u32` | `10` | milliseconds | `[1..500]` | Idle timer inside C09 loop guarantees heartbeat bump at least every `<= 10 ms` (matching C09 `kernel.heartbeat.interval_ms = 10`) |
| `tf.c19.oob_http_bind_addr` | `String` | `"127.0.0.1:9199"` | `ip:port` | Loopback or Tailnet `100.64.0.0/10` | Refuses startup if bound to `0.0.0.0` or public NIC |
| `tf.c19.cancel_confirm_timeout_ms` | `u32` | `2000` | milliseconds | `[500..10000]` | Max wait for cancel ACKs before proceeding to Phase 3 live position fetch |
| `tf.c19.step_limit_retry_ms` | `u32` | `500` | milliseconds | `[200..3000]` | Delay between step-limit stages (`1% -> 2% -> 5% -> circuit_band`) on unfilled exit |
| `tf.c19.flatten_backoff_initial_ms` | `u32` | `250` | milliseconds | `[100..2000]` | Initial retry wait for Phase 7 position re-query & HTTP 5xx recovery |
| `tf.c19.flatten_backoff_max_ms` | `u32` | `5000` | milliseconds | `[1000..30000]` | Exponential backoff cap during Phase 7 verify loop |
| `tf.c19.flatten_verify_attempts` | `u8` | `12` | attempts | `[3..30]` | Escalates to continuous P0 pager if `net_qty != 0` after `value` attempts |
| `tf.c19.p0_escalation_interval_secs` | `u32` | `30` | seconds | `[10..300]` | Repeat P0 alert interval while residual open legs remain unflattened |
| `tf.c19.runaway_ops_per_sec` | `u16` | `20` | orders/sec | `[5..200]` | Auto-trips `Strategy` `CANCEL_ALL` when rolling 1-sec orders `> value` |
| `tf.c19.feed_blackout_kill_secs` | `u16` | `15` | seconds | `[5..120]` | Auto-trips `Global` `HALT_NEW_ENTRIES` (`FLATTEN_ALL` if naked short) when all 3 broker feeds stale `> value` |
| `tf.c19.rearm_challenge_ttl_secs` | `u32` | `120` | seconds | `[30..300]` | Step-1 preflight challenge expires after `value` seconds; forces fresh recon |
| `tf.c19.rearm_reason_min_chars` | `u16` | `12` | characters | `[12..100]` | Step-2 re-arm rejects whitespace-only or shorter audit notes with HTTP `400` |
| `tf.c19.shm_segment_name` | `String` | `"/tf_kill_watchdog_v1"` | POSIX SHM path | Valid POSIX name | Created `0600` owned by service UID; `mlock`ed into RAM |

---

## 3. Out of Scope

### 3.1 Explicit Component Boundary Matrix
| Excluded Responsibility | Reason Excluded from C19 | Owning Component |
|---|---|---|
| Normal gradual strategy retirement or `DRAIN_ONLY` lifecycle transitions | Governed deployment lifecycle (only escalates to C19 if wind-down deadline breaches) | [C18 Lifecycle & Approval Gates](C18_lifecycle_broker_approval_gates.md) |
| Personal consecutive-loss cool-offs, daily trade counts, entry time windows | Planned personal constitution rules (hard loss breaches may trip C19) | [C16 User Constraints](C16_user_constraints_policy_engine.md) |
| Routine SPAN margin calculation, 50:50 collateral math, MWPL ban monitoring | Risk measurement engine feeding hard-breach triggers into C19 | [C03 Indian RMS & SPAN](C03_indian_rms_span_charges.md) |
| Multi-channel Telegram/PWA/Discord/Email transport delivery & retries | Alerting transport invoked by C19 (with direct fallback if event-worker is dead) | [C12 Notification & Alerting Engine](C12_notification_alerting_engine.md) |
| Broker REST/WS wire adapters, OAuth/TOTP login, OPS bucket management | Execution connectivity layer exposing priority emergency cancel/flatten lane | [C01 Broker Gateway](C01_broker_gateway_market_data.md) |
| Automated fault-injection drills validating `FLATTEN_ALL` and `tf-watchdog` | Verification harness testing C19 under HTTP 500, `kill -9`, and `SIGSTOP` | [C20 Chaos & Verification Harness](C20_chaos_verification_harness.md) |

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Precondition | Verification Timing | Exact Check Mechanism | Fail-Closed Fallback if Violated |
|---|---|---|---|---|
| `PRE-C19-01` | POSIX shared memory `/tf_kill_watchdog_v1` is initialized, `0600` permission-checked, and `mlock`ed | Startup (`trading-engine` & `tf-watchdog`) | Verify `magic == 0x5446_4B49_4C4C_5631`, `abi_version == 1`, file mode `0600`, and `mlock()` return `0` | Refuse to arm live trading; exit with non-zero error + C12 P0 alert |
| `PRE-C19-02` | `tf-watchdog` is alive and actively heartbeating before `trading-engine` arms | Startup & every `5 s` runtime | Check `watchdog_pid != 0`, `kill(watchdog_pid, 0) == 0`, and `now_mono_ns - watchdog_last_ts_ns < 5_000_000_000` | Boot/transition to `HALT_NEW_ENTRIES` + C12 P0 alert (`WATCHDOG_MISSING`) |
| `PRE-C19-03` | Valkey AND PostgreSQL quorum both agree `CLEAR` before lifting `fail_closed_boot_lock` | Startup (`trading-engine`) | Query both stores within `3,000 ms`, compare `latch_epoch` and bitmaps per Section 2.1 truth table | Leave `fail_closed_boot_lock = 1` (`KILLED_FAIL_CLOSED`) + C12 P0 alert |
| `PRE-C19-04` | Out-of-band HTTP listener binds ONLY to loopback (`127.0.0.1`) or Tailnet (`100.64.0.0/10`) | Startup (`trading-engine` & `tf-watchdog`) | Parse `SocketAddr`; assert `ip.is_loopback() || is_cgnat_tailnet(ip)` before `TcpListener::bind` | Panic at startup before opening any network socket |
| `PRE-C19-05` | Emergency broker session tokens are accessible read-only to `tf-watchdog` via OpenBao | Pre-market C11 DAG (`08:45 IST`) | `tf-watchdog` verifies valid read-only lease on `secret/truefill/c01/sessions/*` (KV v2 API `secret/data/truefill/c01/sessions/*`) and `secret/truefill/c19/emergency_token` before `09:00 IST` readiness | Mark pre-market readiness `RED` (`WATCHDOG_NO_BROKER_SESSION`) + C12 P0 alert |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All 4 scopes × 3 action modes, the 384-byte (`3 × 128 B` cache-line-aligned, `#[repr(C, align(128))]`) `WatchdogShmRegion` layout (Cache Line 0 = 128B `AtomicU64` kill bitmap, Line 1 = 128B heartbeat, Line 2 = 128B watchdog status), POSIX IPC heartbeat ring with `tf-watchdog`, 7-phase hedge-safe `FLATTEN_ALL` algorithm with 4-stage step-limit fallback, out-of-band HTTP + CLI binary, 9-cell fail-closed boot quorum matrix, and 2-step TOTP + recon re-arm workflow are **100% specified for v1**.

### 5.2 Full v1 Scope Confirmation (Zero Deferrals)
All C19 emergency protections — `< 10 ns` `AtomicU64` 384-byte `WatchdogShmRegion` latch, standalone `tf-watchdog`, 7-phase hedge-safe `FLATTEN_ALL` (coordinated with C02's **Exchange-Resident `Disaster SL-L`** and **`RACE-21`** cancel-before-exit), **v1 External Cloud Dead-Man Heartbeat** (`tf.c19.external_ping_url` for host power/ISP blackouts), 9-cell fail-closed boot quorum, and 2-step TOTP + recon re-arm — are **100% in v1 scope with zero deferrals**. `BrokerAdapter::invoke_broker_native_kill` and `127.0.0.1:9199/oob-kill/trip` remain open adapter hooks for optional external hardware triggers.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates & Module Layout
```text
crates/tf-shm/                  # QUARANTINED LEAF CRATE #2 (~200 LOC; ARCH-02 allowlist ONLY)
└── src/
    ├── lib.rs                  # #![deny(unsafe_op_in_unsafe_fn)], safe RAII ShmKillLatch & WatchdogShmRegion (384B)
    └── posix.rs                # Audited shm_open, fchmod(0600), ftruncate(384), mmap, mlock, munmap, kill(pid, 0)

crates/tf-governance/src/       # 100% #![forbid(unsafe_code)] — consumes safe tf_shm::ShmKillLatch ONLY
├── kill_switch.rs              # Bitmask math, monotonic CAS escalation & <10ns effective_mode() / allows_intent()
├── watchdog_ipc.rs             # Safe monotonic heartbeat protocol & SHUTDOWN_CLEAN(3) sentinel over tf_shm
├── flatten_engine.rs           # 7-phase hedge-safe FLATTEN_ALL orchestrator + 4-stage tick-rounded step-limit
├── quorum.rs                   # 9-cell Valkey + Postgres fail-closed boot & state persistence
└── rearm.rs                    # 2-step preflight recon challenge + TOTP verify + app-audit commit

bins/tf-watchdog/src/main.rs    # Standalone tiny OS daemon (<15 MB RSS; com.truefill.watchdog; zero tf-kernel)
bins/tf-cli/src/kill.rs         # `tf-cli kill` / `truefill kill --scope <..> --mode <..>` triple-path CLI
```

### 6.2 Exact Rust Structs, Enums & Traits
```rust
use std::sync::atomic::{AtomicI64, AtomicU32, AtomicU64, Ordering};
use tf_core::{BrokerId, OrderIntent, Segment};

// Canonical shared enum from tf-core (identical across C02, C03, C09, C16, C18, C19):
// pub enum OrderIntent { Opening = 0, ScaleIn = 1, RiskReducing = 2, EmergencyFlatten = 3 }

pub const SHM_MAGIC: u64 = 0x5446_4B49_4C4C_5631; // "TFKILLV1"
pub const SHM_ABI_VERSION: u32 = 1;
pub const ENGINE_STATE_SHUTDOWN_CLEAN: u32 = 3;   // Graceful post-close exit sentinel

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum KillMode {
    Armed = 0b00,
    HaltNewEntries = 0b01,
    CancelAll = 0b10,
    FlattenAll = 0b11,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum KillScope {
    Global,
    BrokerAccount { broker_id: BrokerId, slot: u8 }, // slot 0..16
    Segment(Segment),                                // 0..5
    Strategy { slot: u16 },                          // slot 0..256
}

/// Primary bit layout of `kill_bitmap: AtomicU64`:
/// - Bits  0..=1 : global_mode (2 bits)
/// - Bits  2..=11: segment_modes[0..5] (5 * 2 bits: NSE_EQ, BSE_EQ, NFO, BFO, MCX)
/// - Bits 12..=43: broker_slot_modes[0..16] (16 * 2 bits)
/// - Bit  44     : any_strategy_killed_flag (fast-path skip bit)
/// - Bit  45     : c17_autonomy_halted
/// - Bit  46     : fail_closed_boot_lock (1 until verified startup quorum clears)
/// - Bit  47     : watchdog_tripped
/// - Bits 48..=63: latch_epoch (16-bit monotonic wrap-safe generation counter)
pub const FAST_CLEAR_MASK: u64 = 0x0000_FFFF_FFFF_FFFF;

/// Cache-line-isolated (128B for Apple Silicon M-series) POSIX shared-memory block.
#[repr(C, align(128))]
pub struct KillLatchBlock {
    pub magic: u64,
    pub abi_version: u32,
    pub engine_pid: AtomicU32,
    pub kill_bitmap: AtomicU64,
    pub strategy_modes: [AtomicU64; 8], // 256 strategies * 2 bits = 64 bytes
    pub _pad0: [u8; 40],                // Pads Cache Line 0 to exact 128 bytes
}

#[repr(C, align(128))]
pub struct EngineHeartbeatBlock {
    pub heartbeat_seq: AtomicU64,       // Bumped every kernel step or <=10ms idle tick
    pub last_ts_ns: AtomicI64,          // CLOCK_MONOTONIC nanoseconds
    pub open_working_orders: AtomicU32,
    pub open_short_option_legs: AtomicU32,
    pub engine_state: AtomicU32,        // 0=Booting, 1=Running, 2=Draining, 3=SHUTDOWN_CLEAN
    pub watchdog_timeout_ms: AtomicU32, // Default 3_000, [1_000..15_000]
    pub _pad1: [u8; 96],                // Pads Cache Line 1 to exact 128 bytes
}

#[repr(C, align(128))]
pub struct WatchdogStatusBlock {
    pub watchdog_pid: AtomicU32,
    pub watchdog_action_state: AtomicU32, // 0=Watching, 1=TrippedCancelling, 2=Confirmed, 3=PartialFail
    pub watchdog_heartbeat_seq: AtomicU64,
    pub watchdog_last_ts_ns: AtomicI64,
    pub _pad2: [u8; 104],                 // Pads Cache Line 2 to exact 128 bytes
}

/// Exact 384-byte (3 x 128 B cache-line-aligned) POSIX shared-memory region:
/// Cache Line 0 = 128B kill bitmap, Line 1 = 128B heartbeat, Line 2 = 128B watchdog status.
#[repr(C, align(128))]
pub struct WatchdogShmRegion {
    pub latch: KillLatchBlock,          // Offset 0..128
    pub engine: EngineHeartbeatBlock,   // Offset 128..256 (written ONLY by trading-engine)
    pub watchdog: WatchdogStatusBlock,  // Offset 256..384 (written ONLY by tf-watchdog)
}

impl KillLatchBlock {
    /// <10ns hot-path gate called FIRST inside C09 Kernel before any order dispatch.
    #[inline(always)]
    pub fn effective_mode(&self, broker_slot: u8, seg_idx: u8, strat_slot: u16) -> KillMode {
        let bits = self.kill_bitmap.load(Ordering::Acquire);
        if (bits & FAST_CLEAR_MASK) == 0 {
            return KillMode::Armed; // Single branch-predicted load (~3-5ns)
        }
        let mut m = (bits & 0b11) as u8;
        if ((bits >> 46) & 1) == 1 { m = m.max(KillMode::HaltNewEntries as u8); }
        if ((bits >> 47) & 1) == 1 { m = m.max(KillMode::CancelAll as u8); }
        let seg_m = ((bits >> (2 + (seg_idx as u64) * 2)) & 0b11) as u8;
        let brk_m = ((bits >> (12 + (broker_slot as u64) * 2)) & 0b11) as u8;
        m = m.max(seg_m).max(brk_m);
        if ((bits >> 44) & 1) == 1 {
            let word = self.strategy_modes[(strat_slot as usize) / 32].load(Ordering::Acquire);
            let strat_m = ((word >> (((strat_slot as usize) % 32) * 2)) & 0b11) as u8;
            m = m.max(strat_m);
        }
        match m {
            0 => KillMode::Armed,
            1 => KillMode::HaltNewEntries,
            2 => KillMode::CancelAll,
            _ => KillMode::FlattenAll,
        }
    }

    /// Exact OrderIntent gating under active KillMode (required Stage 1 check in C09::step()).
    #[inline(always)]
    pub const fn allows_intent(mode: KillMode, intent: OrderIntent) -> bool {
        match (mode, intent) {
            (KillMode::Armed, _) => true,
            (KillMode::HaltNewEntries, OrderIntent::RiskReducing | OrderIntent::EmergencyFlatten) => true,
            (KillMode::CancelAll | KillMode::FlattenAll, OrderIntent::EmergencyFlatten) => true,
            _ => false,
        }
    }
}
```

### 6.3 Exact PostgreSQL 17 DDL, Valkey Keys, NATS Subjects & OpenBao Paths
```sql
CREATE TABLE kill_switch_state (
    scope_key          TEXT PRIMARY KEY, -- 'global:all' | 'broker:2:acct1' | 'segment:NFO' | 'strategy:<uuid>'
    scope_type         TEXT NOT NULL CHECK (scope_type IN ('GLOBAL','BROKER','SEGMENT','STRATEGY')),
    target_id          TEXT NOT NULL,
    mode               SMALLINT NOT NULL CHECK (mode BETWEEN 0 AND 3),
    latch_epoch        BIGINT NOT NULL,
    tripped_by         TEXT,
    trigger_channel    TEXT,             -- 'UI'|'TELEGRAM'|'CLI'|'OOB_HTTP'|'WATCHDOG'|'AUTO_BREAKER'
    reason             TEXT,
    updated_at_ns      BIGINT NOT NULL
);

CREATE TABLE kill_switch_events (
    event_id           UUID PRIMARY KEY,
    action             TEXT NOT NULL CHECK (action IN ('TRIP','ESCALATE','FLATTEN_PHASE','WATCHDOG_TRIP','REARM_PREFLIGHT','REARM_CONFIRM')),
    scope_key          TEXT NOT NULL,
    from_mode          SMALLINT NOT NULL,
    to_mode            SMALLINT NOT NULL,
    latch_epoch        BIGINT NOT NULL,
    actor              TEXT NOT NULL,
    trigger_channel    TEXT NOT NULL,
    reason             TEXT NOT NULL,
    recon_snapshot_hash BYTEA,
    totp_verified      BOOLEAN NOT NULL DEFAULT FALSE,
    details_json       JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE kill_rearm_challenges (
    challenge_id       UUID PRIMARY KEY,
    scope_key          TEXT NOT NULL,
    recon_snapshot_hash BYTEA NOT NULL CHECK (octet_length(recon_snapshot_hash) = 32),
    expires_at_ns      BIGINT NOT NULL,
    consumed           BOOLEAN NOT NULL DEFAULT FALSE,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
```
- **Valkey Keys (`tf:c19:*`):**
  - `tf:c19:kill:{scope}:{target}` -> JSON `{mode, latch_epoch, tripped_by, updated_at_ns}` (no TTL; persists until explicit re-arm).
  - `tf:c19:epoch` -> monotonic `u64` global latch epoch mirrored transactionally alongside Postgres.
- **NATS JetStream Subjects (`tf.*`):**
  - `tf.kill.latch` -> published immediately on every trip, escalation, watchdog fire, or re-arm (`{scope_key, mode, latch_epoch, trigger_channel, ts_ns}`).
  - `tf.alerts.emit.p0` / `tf.alerts.emit.p1` -> P0 continuous escalation on trip/watchdog/residual flatten; P1 on clean re-arm.
- **OpenBao Paths:**
  - `secret/truefill/c19/emergency_token` (KV v2 API `secret/data/truefill/c19/emergency_token`) -> 256-bit bearer token authenticating direct OOB `127.0.0.1:9199/oob-kill/*`, `api-gateway` proxy forwarding, and `truefill kill` CLI.
  - `secret/truefill/c01/sessions/*` (KV v2 API `secret/data/truefill/c01/sessions/*`) -> read-only policy granted to `tf-watchdog` strictly for emergency `CANCEL_ALL`.

### 6.4 Exact Internal & OpenAPI 3.1 Interfaces
| Interface | Endpoint / CLI Command | Auth & Contract |
|---|---|---|
| Direct Out-of-Band Trip (`tf-watchdog` / `trading-engine`) | `POST http://127.0.0.1:9199/oob-kill/trip` | Bearer `secret/truefill/c19/emergency_token` (NO TOTP); Body: `{scope, target, mode: HALT\|CANCEL\|FLATTEN, reason}`; returns `{latch_epoch, shm_flipped_ns}` in `< 50 ms` |
| Isolated Gateway OOB Proxy (`api-gateway`) | `POST /oob-kill/trip` -> `127.0.0.1:9199/oob-kill/trip` & `OPTIONS /oob-kill/health` | Zero-rate-limit, zero-queue-wait proxy (`src/routes/oob_kill.rs`) serving UI Sticky Safety Header, Tailnet PWA, and C12 Telegram `/kill` (NO TOTP) |
| Out-of-Band Status | `GET http://127.0.0.1:9199/oob-kill/status` | Bearer `emergency_token`; returns raw SHM bitmap, `heartbeat_seq`, `open_working_orders`, and `watchdog_action_state` |
| Local Emergency CLI | `truefill kill --scope global --mode flatten [--target <id>] [--reason <msg>]` | Triple-path write: SHM direct flip + `127.0.0.1:9199/oob-kill/trip` HTTP + Valkey/Postgres persist |
| CLI Status & Re-Arm | `truefill kill status` / `truefill kill rearm --scope global --totp <6-digits> --reason "<>=12 chars>"` | Executes 2-step preflight + TOTP confirm against `api-gateway` |
| Re-Arm Step 1 (Preflight) | `POST /api/v1/kill/rearm/preflight` | `app-auth` session; runs live C01/C02 recon; returns `{rearm_challenge_id, recon_snapshot_hash, expires_at_ns}` or `409` on mismatch |
| Re-Arm Step 2 (Confirm) | `POST /api/v1/kill/rearm/confirm` | `app-auth` + 6-digit TOTP; Body: `{rearm_challenge_id, totp_code, reason}`; returns `{armed: true, latch_epoch}` |

### 6.5 Cross-Cluster Integration & Handshake Matrix

| Peer Component | Direction | Exact Contract / Subject / Interface | Payload & Key Invariants | Latency Budget | Failure Propagation |
|---|---|---|---|---|---|
| **[C09 Kernel](C09_unified_deterministic_kernel.md)** | Upstream Gate (Stage 1) | Required `Kernel::new(&WatchdogShmRegion)`; 384-byte (`3 × 128 B` cache-line-aligned) POSIX SHM `/tf_kill_watchdog_v1`; NATS `tf.kill.latch` | Cache Line 0 = `128 B` `AtomicU64` kill bitmap; Line 1 = `128 B` engine heartbeat (`<= 10 ms`, `watchdog_timeout_ms = 3_000`, `SHUTDOWN_CLEAN = 3`); Line 2 = `128 B` watchdog status | **`< 10 ns`** (`~5 ns` clear path) | `SIGSTOP`/`kill -9` trips `tf-watchdog` in `3_000 ms` (`< 5_000 ms` cancel); bad quorum boots `HaltedKilled` |
| **[C02 OMS & L5 Sim](C02_oms_l5_simulator.md)** | Downstream | `OrderIntent::EmergencyFlatten` + C02 hedge-safe `CloseAll` & `SplitOrder` | Respects C10 `freeze_qty` and Bucket 1 (`Short Opt`) -> Bucket 2 (`Fut/EQ`) -> Bucket 3 (`Long Hedge`) ordering | `< 5 µs` C02 FSM | Rejects any `Opening`/`ScaleIn` immediately; never retries blind `Ambiguous` orders |
| **[C01 Broker Gateway](C01_broker_gateway_market_data.md)** | Downstream | Reserved emergency OPS lane; direct REST `order_book`, `positions`, `cancel_order`, `place_order` | `tf-watchdog` reads OpenBao `secret/truefill/c01/sessions/*` read-only for direct `CANCEL_ALL` | `< 50 ms` local dispatch | HTTP 5xx retries with `250ms..5s` backoff + live position re-query to prevent double-reverse; P0 every `30 s` |
| **[C03 RMS](C03_indian_rms_span_charges.md) & [C16 Constraints](C16_user_constraints_policy_engine.md)** | Upstream Trigger | Auto-breaker escalations (`C03 AutoFlatten` at `98%` util / `100%` daily loss; C16 hard loss/DD breach) | Trips `HALT_NEW_ENTRIES` or `FLATTEN_ALL` monotonically (`max` mode) | `< 50 ms` trip | Latch persists across restarts; C16 entry throttles exempt `EmergencyFlatten` |
| **[C18 Approval Gates](C18_lifecycle_broker_approval_gates.md)** | Upstream Trigger | `DRAIN_ONLY` `100%` (`3_600 s`) wind-down expiry -> `POST http://127.0.0.1:9199/oob-kill/trip` | Triggers scoped `KillScope::Strategy { slot }` + `KillMode::FlattenAll` cleanly | `< 50 ms` trip | Flattens stuck strategy without halting unrelated healthy strategies |
| **[UI Cockpit](UI_operator_command_center.md) & [C12 Alerts](C12_notification_alerting_engine.md)** | Bidirectional | `api-gateway` zero-rate-limit `POST /oob-kill/trip` -> `127.0.0.1:9199/oob-kill/trip`; NATS Core `tf.kill.latch` & `tf.alerts.emit.p0` | Zero-TOTP trip from Sticky Safety Header / Telegram `/kill`; `0 ms` UI conflation bypass on latch flip | `< 50 ms` OOB / `< 500 ms` Telegram | Works even if React routes crash (`SafetyHeaderErrorBoundary` raw HTML button) or Postgres is down |
| **[C10 Rules](C10_bitemporal_market_rules_ledger.md) & [C20 Chaos](C20_chaos_verification_harness.md)** | Upstream / Verifier | `freeze_qty` + circuit bands (C10); Drills 02 & 06 (`HTTP 500` flatten & `SIGSTOP` watchdog) | 4-stage step-limit fallback (`±1%/±2%/±5%/circuit_band`); `tf-chaos` loopback-only guard | `< 100 ns` C10 lookup | Exchange halt pauses retries until C10 reopen while paging P0 every `30 s` |

- **Cluster 2B End-to-End Hot-Path Latency Budget Sum:** `C19 (< 10 ns) + C09 pure kernel core incl. C02 (< 10 µs) + C16 (< 5 µs) + C03 (< 20 µs) + C18 (< 200 ns) + C08 SPSC (< 1 µs)` = **`< 36.21 µs`** deterministic signal-to-dispatch budget.

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

#### Exact Workspace File Tree, `tf-shm` Quarantine & Daemon Wiring
Complete 384-byte SHM field offsets, two-word ARM64 CAS memory-ordering proof, 7-phase `FLATTEN_ALL` walkthrough, 9-cell boot matrix, and 2-step TOTP challenge sequence live in [SUB-C18-C19](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md). Tracked by [P2 — C09 Kernel, C18 Certs & C19 Kill (`tf-p2-f5`)](../implementation_plan/phase2/P2_f5_f6_c19_kill_and_c18_certs.md) and the [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md).
- **Scaffold v1.2.3 Seam `S5` (`DB_POOL_MAX_CONNECTIONS` Budget):** `tf-watchdog` enforces `DB_POOL_MAX_CONNECTIONS=2` (validated `<= 64` by `AppConfig::validate()` with non-zero acquire/statement/idle timeouts), keeping the 7-service TrueFill sum strictly at `64 <= 100` (`api-gateway:16`, `event-worker:16`, `trading-engine:8`, `market-ingestor:6`, `research-worker:10`, `ml-service:6`, `tf-watchdog:2`) under PostgreSQL 17 `max_connections = 150`.
```text
crates/tf-shm/                            # [TF 21/21] QUARANTINED FFI LEAF #2 (~200 LOC; ARCH-02 allowlist ONLY)
├── Cargo.toml                            # unsafe_code = "allow", unsafe_op_in_unsafe_fn = "deny", undocumented_unsafe_blocks = "deny"
├── src/{lib.rs, posix.rs}                # shm_open/fchmod(0600)/ftruncate(384)/mmap/mlock/munmap/kill(pid,0); const 128B/384B asserts
└── tests/cross_process_fork_kill.rs      # Real fork + kill -9 + 0600 permission + ABI version mismatch proofs

crates/tf-governance/                     # [TF 10/21] 100% #![forbid(unsafe_code)] via [lints] workspace = true
├── src/{kill_switch.rs, watchdog_ipc.rs, flatten_engine.rs, quorum.rs, rearm.rs}
├── benches/c19_latch.rs                  # criterion 0.8: c19_latch_clear (<10ns p99) & strategy_killed (<20ns)
└── tests/quorum_and_flatten.rs           # 9/9 boot matrix + 10k bitmap proptest + hedge-safe step-limit tests

bins/tf-watchdog/                         # Standalone minimal OS daemon (runtime service role `tf-watchdog` / `com.truefill.watchdog`)
├── Cargo.toml                            # 100% #![forbid(unsafe_code)]; NO tf-kernel, NO UI; depends on tf-shm, tf-governance, reqwest
└── src/{main.rs, oob_server.rs}          # 250ms CLOCK_MONOTONIC loop + 127.0.0.1:9199/oob-kill/{trip,status}
bins/tf-cli/src/kill.rs                   # `tf-cli kill` / `truefill kill` triple-path CLI (SHM + OOB HTTP + Quorum)
services/api-gateway/src/routes/oob_kill.rs  # Dedicated unthrottled Tokio branch: POST /oob-kill/trip + /api/v1/kill/rearm/*
infra/launchd/com.truefill.watchdog.plist # Interactive P-Core agent (KeepAlive=true, ThrottleInterval=1, boots FIRST)
crates/app-migrations/src/m0013_tf_c09_kernel_and_c19_kill_switch.rs  # Reversible SeaORM 2.0 migration (3 C19 tables + seeded global:all)
```

#### Pinned OSS Crates & `rust-app-scaffold v1.2.3` Reuse Anchors
- **Pinned `crates.io` OSS Dependencies (`deny.toml` compliant per [Pillar 4](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)):**
  - Safe crates (`tf-governance`, `tf-watchdog`, `tf-cli`): `blake3 1.8.9` (`recon_snapshot_hash`), `zeroize 1.9` (`SecretString` for `emergency_token` & broker session tokens), `totp-rs 6.0.0` (via `app-auth`), `thiserror 2.0`, `serde 1.0`, `reqwest 0.13` (`rustls` via Envoy `TF_EGRESS_PROXY_URL` for direct cancel), `axum 0.8` (OOB loopback listener), `proptest 1.6`, `criterion 0.8`.
  - Quarantined `crates/tf-shm` ONLY: `nix` / `libc` strictly for POSIX `shm_open`, `fchmod`, `ftruncate`, `mmap`, `mlock`, `munmap`, `close`, and `kill(pid, 0)`.
- **Scaffold Foundation Anchors ([Pillar 3](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) & [Coding Pillar](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)):**
  - `crates/app-secrets` (OpenBao `secret/truefill/c19/emergency_token` and read-only `secret/truefill/c01/sessions/*` policy for `tf-watchdog`), `crates/app-auth` (single-use RFC 6238 `X-TOTP-Code` on re-arm Step 2), and `crates/app-audit` (immutable trip/re-arm compliance log).
  - `crates/app-pools` (`ARCH-05`: Postgres 17 `kill_switch_state`, `truefill-redis-safety` `256 MiB` `noeviction` + AOF `everysec` for `tf:c19:kill:*` & `tf:c19:epoch`, and Core NATS `tf.kill.latch` with `0 ms` conflation bypass).
  - `infra/caddy/Caddyfile` (`handle /oob-kill/trip` Priority 1 route with `flush_interval -1`) + `compose.native.yaml` (`TF_WATCHDOG_OOB_URL: "http://host.docker.internal:9199/oob-kill/trip"`).
  - `crates/app-migrations` (`FACTORY_ANCHOR:migration_mods` / `migration_list`: [`m0013_tf_c09_kernel_and_c19_kill_switch.rs`](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) seeding fail-closed `global:all` + `octet_length(recon_snapshot_hash) = 32` check).
  - `crates/arch-tests` compile-time guards: `ARCH-02` (exact 2-crate `unsafe` allowlist `["tf-sys-apple", "tf-shm"]`, zero `pub unsafe fn`, `// SAFETY:` proofs), `ARCH-06` (`observe_router` + `--dump-openapi`), `ARCH-08` (mandatory `&WatchdogShmRegion` in `Kernel::new()`), `ARCH-10` (`SecretString`/`RedactedText`), and `ARCH-12` (`cargo deny check`).
- **Canonical OpenAPI 3.1 & CLI Linkage ([API Pillar](../pillars/API_DESIGN_AND_CONTRACTS.md) §3.17, §4.3 & §5):** `POST /oob-kill/trip` (`OOB`, zero TOTP, `RL_OOB_BYPASS` unlimited -> `127.0.0.1:9199/oob-kill/trip`), `GET 127.0.0.1:9199/oob-kill/status`, `POST /api/v1/kill/rearm/preflight` (`CSRF`, `RL_MUTATE_TOTP`), `POST /api/v1/kill/rearm/confirm` (`TOTP`, `X-Idempotency-Key`, `RL_MUTATE_TOTP`; active trip returns RFC 7807 `423 ERR_KILL_SWITCH_TRIPPED` on live openings), plus `tf-cli kill {trip|status|rearm}` and `tf-cli doctor` verifying SHM `0600` & watchdog liveness.

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Startup & Fail-Closed Quorum Initialization
1. `tf-watchdog` starts first under OS supervisor (`launchd`/`systemd`), creates/maps `/tf_kill_watchdog_v1` (`0600`, `mlock`), sets `fail_closed_boot_lock = 1`, and begins bumping `watchdog_heartbeat_seq` every `250 ms`.
2. `trading-engine` attaches to `/tf_kill_watchdog_v1`, verifies `magic`, `abi_version`, and live `watchdog_heartbeat_seq`, writes `engine_pid` and `engine_state = Booting`.
3. `trading-engine` runs `host_probe` (single-host auto-detection across M2 Air, M4 Pro, M5 Max, or any unknown cloud Linux/macOS VM), validates **`host_session_locks`** (`m0021_tf_c22_screener_and_host_runtime.rs`: concurrent second-host lock or stale epoch halts immediately as **`KILLED_FAIL_CLOSED: HOST_LOCK_HELD`** before opening any broker socket), queries BOTH Valkey (`tf:c19:kill:*`, `tf:c19:epoch`) and Postgres (`kill_switch_state`), and runs live C01 reconciliation.
4. ONLY if `host_session_locks` is exclusively held by this host AND the 9-cell quorum matrix evaluates to `(Valkey=CLEAR, Postgres=CLEAR, epoch_match, clean_c01_recon)` does `trading-engine` clear `fail_closed_boot_lock = 0`, set `engine_state = Running`, and enter `ARMED`. Otherwise it remains `KILLED_FAIL_CLOSED` and pages C12 P0.

### 7.2 Multi-Channel Trip & 7-Phase Hedge-Safe `FLATTEN_ALL` Flows

```mermaid
flowchart TB
  subgraph TRIG["Zero-Friction Out-of-Band Triggers"]
    T1["UI Sticky Red Bar"]
    T2["Telegram /kill (C12)"]
    T3["CLI: truefill kill\n(Direct SHM + OOB HTTP)"]
    T4["OOB HTTP 127.0.0.1:9199/oob-kill/trip\n(and api-gateway /oob-kill/trip Proxy)"]
    T5["Auto Breakers\n(Runaway OPS | C03 | C16 | C18 Drain | Recon | Blackout)"]
  end

  subgraph CORE["C19 Independent Safety Layer"]
    SHM["POSIX SHM WatchdogShmRegion\n(/tf_kill_watchdog_v1 | 384B = 3x128B Aligned | <10ns Gate)"]
    WD["tf-watchdog OS Binary\n(3000ms Heartbeat Monitor)"]
    QUO["Fail-Closed Quorum Store\n(Valkey tf:c19:* + Postgres + NATS tf.kill.latch)"]
  end

  subgraph MODE["Action Escalation"]
    M1["0b01: HALT_NEW_ENTRIES"]
    M2["0b10: CANCEL_ALL\n(Priority Broker Cancels)"]
    M3["0b11: FLATTEN_ALL\n(7-Phase Hedge-Safe Square-Off)"]
  end

  T1 & T2 & T3 & T4 & T5 --> SHM
  T1 & T2 & T3 & T4 & T5 --> QUO
  WD -->|"Missed Heartbeat > 3000ms"| SHM
  WD -->|"Direct C01 REST Cancel"| M2
  SHM --> M1
  SHM --> M2
  SHM --> M3
  M2 & M3 --> C01["C01 Broker REST\n(Reserved Emergency OPS Lane)"]
  M1 & M2 & M3 --> C12["C12 P0 Multi-Channel\nContinuous Escalation (30s)"]

  classDef trig fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef kill fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef act fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef out fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class T1,T2,T3,T4,T5 trig
  class SHM,WD,QUO kill
  class M1,M2,M3 act
  class C01,C12 out
```

```mermaid
flowchart LR
  P1["1. Flip SHM Latch\n(<10ns) + Persist"] --> P2["2. Cancel All Working\nOrders (<=2000ms)"]
  P2 --> P3["3. Fetch Live Broker\nPositions (Idempotent)"]
  P3 --> P4["4. Hedge-Safe Sort\nShort Opt -> Fut/EQ -> Long Hedge"]
  P4 --> P5["5. Slice by C10\nfreeze_qty (Lot-Aligned)"]
  P5 --> P6["6. Submit MARKET\n(Fallback: -1%/-2%/-5%/Circuit Limit)"]
  P6 --> P7{"7. Re-Query Positions\nnet_qty == 0?"}
  P7 -->|"Yes"| DONE["Verified Flat\n(Hold KILLED_FAIL_CLOSED)"]
  P7 -->|"No (Retry <=12x\n250ms..5s Backoff)"| P6
  P7 -->|"Attempts Exhausted\nor HTTP 5xx"| P0["C12 P0 Pager Every 30s\n(Exact Residual Legs)"]

  classDef init fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef proc fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef sort fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class P1,P0 init
  class P2,P3,P5,P6 proc
  class P4 sort
  class P7 gate
  class DONE ok
```

### 7.3 Degraded Mode, Crash Recovery & Graceful Shutdown
- **NATS / `api-gateway` / UI Dead:** `truefill kill` writes directly into POSIX SHM (`/tf_kill_watchdog_v1`) and dials `127.0.0.1:9199/oob-kill/trip`, halting C09 in `< 5 ms` with zero dependency on NATS or `api-gateway`.
- **`trading-engine` Frozen (`SIGSTOP`) or Crashed (`kill -9`):** `tf-watchdog` observes `now_mono_ns - last_ts_ns > 3_000 ms` (or `ESRCH`), flips `watchdog_tripped` in SHM, cancels all working orders directly via C01 REST, persists kill state to Valkey/Postgres, and fires P0 alert.
- **Graceful Shutdown (Post-Close):** `trading-engine` confirms `open_working_orders == 0`, writes `engine_state = SHUTDOWN_CLEAN (3)` to Cache Line 1 (`128 B` heartbeat block) of the 384-byte (`3 × 128 B` cache-line-aligned) `/tf_kill_watchdog_v1` `WatchdogShmRegion` so `tf-watchdog` does NOT false-trip, flushes WAL, and exits cleanly.

### 7.4 State Machine & Transition Guard Table

```mermaid
stateDiagram-v2
  [*] --> BootQuorumCheck : Process startup with fail_closed_boot_lock=1
  BootQuorumCheck --> Armed : Valkey=Clear + Postgres=Clear + Clean C01 Recon
  BootQuorumCheck --> KilledFailClosed : Any store killed, unreachable, or recon diff

  Armed --> Halted : HALT_NEW_ENTRIES tripped
  Armed --> CancellingAll : CANCEL_ALL or Watchdog tripped
  Armed --> FlatteningAll : FLATTEN_ALL tripped
  Halted --> CancellingAll : Escalate to CANCEL_ALL
  Halted --> FlatteningAll : Escalate to FLATTEN_ALL
  CancellingAll --> FlatteningAll : Escalate to FLATTEN_ALL

  Halted --> KilledFailClosed : Durable write confirmed
  CancellingAll --> KilledFailClosed : Cancels confirmed or timeout reached
  FlatteningAll --> KilledFailClosed : Positions verified zero or P0 escalated

  KilledFailClosed --> RearmPreflight : Operator requests Step 1 preflight
  RearmPreflight --> KilledFailClosed : Recon mismatch or challenge expired
  RearmPreflight --> Armed : Step 2 valid TOTP + reason >= 12 chars

  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef kill fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef proc fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class Armed ok
  class BootQuorumCheck,RearmPreflight gate
  class Halted,CancellingAll,FlatteningAll proc
  class KilledFailClosed kill
```

| From State | To State | Exact Transition Guard | Actor | Side Effects |
|---|---|---|---|---|
| `BootQuorumCheck` | `Armed` | `Valkey==CLEAR && Postgres==CLEAR && epoch_eq && clean_recon && watchdog_alive` | Auto | Clear `fail_closed_boot_lock`; emit C12 P2 Ready |
| `BootQuorumCheck` | `KilledFailClosed` | Any failure in quorum, epoch, recon, or watchdog check | Auto | Hold `HALT_NEW_ENTRIES` (or persisted higher mode); emit C12 P0 |
| `Armed` / `Halted` | `CancellingAll` | Any `CANCEL_ALL` trigger OR `tf-watchdog` missed heartbeat `> 3_000 ms` | Human / Auto / Watchdog | Flip SHM `0b10`; persist quorum; cancel working orders via C01; C12 P0 |
| `Armed` / `Halted` / `CancellingAll` | `FlatteningAll` | Any `FLATTEN_ALL` trigger OR C18 wind-down breach | Human / Auto | Flip SHM `0b11`; persist quorum; execute 7-phase hedge-safe flatten; C12 P0 |
| `KilledFailClosed` | `RearmPreflight` | Live C01 recon shows `0` unknown working orders & `0` position diffs; stores healthy | Human | Mint `rearm_challenge_id` (TTL `120 s`) bound to `recon_snapshot_hash` |
| `RearmPreflight` | `Armed` | Unexpired `rearm_challenge_id`, `recon_hash` unchanged, valid single-use 6-digit TOTP, `reason.len() >= 12` | **Human + TOTP** | Write `app-audit`; clear Postgres+Valkey+SHM bits; bump `latch_epoch`; publish `tf.kill.latch`; C12 P1 |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Exhaustive Edge-Case & Failure Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C19-01` | Broker returns HTTP `500`/`503` or TCP timeout during `FLATTEN_ALL` | C01 REST error / timeout on Phase 6 exit order | **Never abandon silently:** re-query live `positions`/`order_book` first (avoid duplicate reverse!), retry with backoff `250ms..5s` up to 12 attempts, page C12 P0 every `30 s` | Verify on broker portal if outage persists; Operator |
| `EC-C19-02` | Broker rejects `MARKET` exit order on illiquid deep-OTM/ITM option | Broker error code matching illiquid-market-order block | Immediately fall back to 4-stage marketable `LIMIT` (`mid ± 1% -> ± 2% -> ± 5% -> circuit_band`) every `500 ms` | Automatic; C19 Flatten Engine |
| `EC-C19-03` | Closing protective long option hedge before short leg triggers margin spike rejection | Bucket sorting inside Phase 4 (`Short Options -> Futures/EQ -> Long Hedges`) | Strictly awaits Bucket 1 short option fill (`net_qty == 0`) before submitting Bucket 3 long hedge close on same underlying | Zero accidental peak-margin reject; C19 |
| `EC-C19-04` | `trading-engine` freezes in deadlock or `SIGSTOP` with `12` open working orders | `tf-watchdog` observes `now_mono_ns - last_ts_ns > 3_000 ms` | Watchdog flips `watchdog_tripped` in SHM, cancels all `12` orders via C01 REST, persists kill state, fires C12 P0 | Diagnose hang from core dump/logs, restart & 2-step re-arm; Operator |
| `EC-C19-05` | Position was already closed manually on broker web app 2 seconds before `FLATTEN_ALL` fires | Phase 3 live broker `positions` fetch returns `net_qty == 0` | Skip submission completely for that instrument — mathematically prevents opening an accidental opposite position | Automatic idempotent flatten; C19 |
| `EC-C19-06` | Valkey and Postgres are BOTH unreachable during server reboot after power outage | Boot quorum query returns error / timeout (`3,000 ms`) | Boot strictly `KILLED_FAIL_CLOSED (HALT_NEW_ENTRIES)` (`fail_closed_boot_lock = 1`) + C12 P0 alert | Restore DB/Valkey quorum, then 2-step re-arm; Operator |
| `EC-C19-07` | Split-brain reboot: Valkey restarted empty (`CLEAR`) while Postgres holds `KILLED (FLATTEN_ALL)` | Quorum check sees `Valkey != Postgres` (`max` mode = `FLATTEN_ALL`) | Boot `KILLED_FAIL_CLOSED`, repair Valkey from Postgres truth, emit C12 P0 `STORE_DIVERGENCE` | Operator verifies flat positions & runs 2-step re-arm |
| `EC-C19-08` | React UI tab freezes and `api-gateway` container is OOM-killed during crash | Out-of-band redundancy (`127.0.0.1:9199/oob-kill/trip` + `truefill kill` + Telegram `/kill`) | Operator kills directly via CLI SHM write or Telegram `/kill` without touching browser or `api-gateway` | Independent safety plane; Operator |
| `EC-C19-09` | Runaway bug in strategy fires `500` orders in `1` second | Rolling 1-second OPS counter exceeds `runaway_ops_per_sec (20)` inside C09 | Auto-trips `KillScope::Strategy` to `CANCEL_ALL` in `< 10 ms`, cancels working orders, fires C12 P0 | Fix bug, verify recon, re-arm strategy; Operator |
| `EC-C19-10` | Open short position (`3,600` NIFTY qty) exceeds NSE `freeze_qty` (`1,800`) during `FLATTEN_ALL` | Phase 5 checks `abs(net_qty) > c10.freeze_qty` | Slices deterministically into two `1,800`-qty child orders paced within broker OPS budget | Automatic; C19 + C10 |
| `EC-C19-11` | `tf-watchdog` itself crashes silently while `trading-engine` is running | `trading-engine` checks `watchdog_heartbeat_seq` every `5 s` (`PRE-C19-02`) | `trading-engine` auto-halts new entries (`HALT_NEW_ENTRIES`) + fires C12 P0 `WATCHDOG_MISSING` | OS supervisor restarts `tf-watchdog`; Operator re-arms |
| `EC-C19-12` | Operator trips `Global HALT` and 3 seconds later escalates to `Global FLATTEN_ALL` | Atomic bitwise max (`0b01 -> 0b11`) + `latch_epoch` increment | Smooth monotonic escalation with zero race window; never drops back to `ARMED` | Automatic; C19 |
| `EC-C19-13` | Operator accidentally attempts to re-arm using a stale `rearm_challenge_id` after a new manual broker fill occurred | Step 2 re-computes live `recon_snapshot_hash` and compares against challenge hash | Rejects re-arm with HTTP `409 ERR_RECON_CHANGED` and forces fresh Step 1 preflight | Re-run preflight + fresh TOTP; Operator |
| `EC-C19-14` | Re-arm attempted with empty reason (`"   "`) or replayed 6-digit TOTP from 10 seconds ago | `reason.trim().len() < 12` check + `app-auth` single-use TOTP replay cache | Rejects with HTTP `400` / `401`; latch stays strictly `KILLED_FAIL_CLOSED` | Wait for next 30s TOTP code + provide audit note; Operator |
| `EC-C19-15` | `FLATTEN_ALL` runs during NSE circuit-breaker market halt (no fills possible for 45 min) | Exchange returns `MARKET_HALTED` reject on exit orders | Keeps latch `FLATTEN_ALL`, switches retry cadence to C10 resume-aware polling, escalates C12 P0 every `30 s` until exchange re-opens and flattens | Automatic resume on market reopen + Operator oversight |
| `EC-C19-16` | Host wall clock jumps backward (`NTP` skew) during `tf-watchdog` heartbeat monitoring | Heartbeat ring uses strictly monotonic `CLOCK_MONOTONIC` (`last_ts_ns`) | Completely immune to NTP / DST wall-clock jumps — zero false watchdog trips | Built-in OS monotonic clock guarantee; C19 |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped Concurrency & Race-Condition Matrix ([Concurrency Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Scenario Affecting C19 | Exact Concurrency & Fail-Closed Resolution | Verification Proof |
|---|---|---|---|
| **`RACE-05`** | Kill Switch tripped microseconds while an order is in flight on the wire | Phase 1 atomically flips `global_mode = FLATTEN_ALL` in 128B Cache Line 0 (`< 10 ns`), blocking all subsequent orders; Phase 2 cancels live broker `order_book` (`<= 2,000 ms`); Phase 3 re-queries fresh live broker `positions` *after* cancels finish, catching any order that filled on the wire. | C19 flatten race suite + [SUB-C18-C19](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) §5 |
| **`RACE-06`** | `FLATTEN_ALL` racing against a manual broker mobile-app close | Phase 3 live broker `positions` fetch skips any leg where `net_qty == 0` (`0` accidental reversals); Phase 4 executes Bucket 1 (`Short Options`) strictly before Bucket 3 (`Long Protective Hedges`); Phase 6 re-queries `positions`/`order_book` before every HTTP `500` retry. | [C20 Drill 02](C20_chaos_verification_harness.md) |
| **`RACE-07`** | `trading-engine` hangs (`SIGSTOP`/deadlock) vs standalone `tf-watchdog` emergency cancel | Three cache-line-isolated `128 B` blocks (`384 B` `/tf_kill_watchdog_v1`): Line 1 written exclusively by `trading-engine` (`CLOCK_MONOTONIC` `<= 10 ms` + `ENGINE_STATE_SHUTDOWN_CLEAN = 3` post-close sentinel); Line 2 written exclusively by `tf-watchdog` (`250 ms`). Timeout `> 3,000 ms` or `ESRCH` without sentinel `3` sets `watchdog_tripped` + cancels working orders via C01 REST (`< 5 s`). | [C20 Drill 06](C20_chaos_verification_harness.md) + `tf-shm` fork/kill test |
| **`RACE-08`** | Valkey vs PostgreSQL split-brain on C19 startup after crash or outage | `trading-engine` boots with `fail_closed_boot_lock = 1` and evaluates the 9-cell quorum truth table (`Valkey tf:c19:*` × `PG kill_switch_state` × `epoch` × C01 recon); 8/9 cells boot strictly `KILLED_FAIL_CLOSED`. | C19 9-cell boot quorum suite (`9/9` cells) |
| **`RACE-17`** | `kill -9` crash mid-`TFWL` binary WAL frame write | Rebooted engine truncates trailing incomplete WAL frame via `CRC32C`, replays checkpoint + WAL (`< 3.0 s`), runs mandatory C01 REST recon, and remains `KILLED_FAIL_CLOSED` until 2-step TOTP re-arm (`recon_snapshot_hash` re-verified at Step 2). | [C20 Drill 06](C20_chaos_verification_harness.md) |

#### Operational Continuity & Performance/Integrity Bounds ([Performance Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **Continuity Checks:** (1) *Cold Boot:* `com.truefill.watchdog` starts first (`ThrottleInterval = 1`), initializes & `mlock`s `/tf_kill_watchdog_v1`, and enforces `PRE-C19-01..05`. (2) *Degraded Linux / Low `RLIMIT_MEMLOCK` Fallback:* `tf-shm` logs C12 P1 and degrades cleanly to unlocked `MAP_SHARED` + Valkey `noeviction` quorum + fail-closed file sentinel. (3) *ISP / Browser / `api-gateway` OOM Outage:* UI `SafetyHeaderErrorBoundary` exposes raw-HTML `/oob-kill/trip`, `truefill kill` writes POSIX SHM + `127.0.0.1:9199` directly (`< 5 ms`), and Telegram `/kill` bypasses rate limiters (`< 500 ms`).
- **Hot-Path Latency, Memory & Hardware Alignment Bounds:** Criterion gate `c19_latch_clear` `< 10.0 ns` p99 (`~4 ns` p50, `0` heap allocs via `dhat`) as Stage 1 of the `< 36.21 µs` Cluster 2B dispatch budget; OOB HTTP `127.0.0.1:9199/oob-kill/trip` `< 15 ms` p99 (`< 20 ms` via `api-gateway` proxy); `tf-watchdog` RSS `< 15 MB`; static compile-time assertions prove `size_of::<KillLatchBlock>() == 128`, `align_of::<KillLatchBlock>() == 128`, and `size_of::<WatchdogShmRegion>() == 384` (`0` Apple Silicon cache-line false sharing); Core NATS `tf.kill.latch` flushes with `0 ms` conflation bypass; `tf:c19:kill:*` & `tf:c19:epoch` reside strictly inside `truefill-redis-safety` (`256 MiB`, `noeviction` + AOF `everysec`).

---

## 9. ADRs & RFCs

### 9.1 Architecture Decision Records (`ADR-C19-*`)

#### `ADR-C19-01` — Zero-Friction Trip, Strict 2-Step TOTP + Recon Re-Arm
- **Context:** Putting TOTP prompts in front of a kill switch wastes critical seconds during panic; making re-arm a single click invites accidental resumption onto broken broker state.
- **Decision:** All authenticated local/out-of-band channels (`127.0.0.1:9199/oob-kill/trip`, `api-gateway` zero-rate-limit `POST /oob-kill/trip` proxy, `truefill kill`, Telegram `/kill`) trip C19 instantly with zero TOTP; re-arming requires clean live C01 reconciliation (`recon_snapshot_hash`), single-use RFC 6238 TOTP, and a mandatory `>= 12`-char audit note.
- **Alternatives Considered:** Symmetric TOTP for trip and re-arm (rejected: dangerous delay in emergencies).
- **Consequences:** Fastest possible emergency brake paired with highest safety on resumption.

#### `ADR-C19-02` — Independent Standalone `tf-watchdog` OS Binary Over In-Process Health Task
- **Context:** A Tokio task or health thread inside `trading-engine` hangs or dies together with the process it monitors (deadlock, allocator lock, `SIGSTOP`, OOM kill).
- **Decision:** Deploy `tf-watchdog` as a tiny, separate OS binary communicating strictly over the `mlock`ed 384-byte (`3 × 128 B` cache-line-aligned, `#[repr(C, align(128))]`) POSIX shared-memory `WatchdogShmRegion` (`/tf_kill_watchdog_v1`: Cache Line 0 = 128B kill bitmap, Line 1 = 128B heartbeat `<= 10 ms` / `watchdog_timeout_ms = 3_000` / `SHUTDOWN_CLEAN = 3` graceful exit sentinel, Line 2 = 128B watchdog status) with independent read-only OpenBao `secret/truefill/c01/sessions/*` C01 REST cancel authority.
- **Alternatives Considered:** In-process watchdog thread (rejected: shares failure domain).
- **Consequences:** Genuine out-of-process failure isolation surviving hangs and `kill -9`.

#### `ADR-C19-03` — Single-Word `AtomicU64` Fast-Path Bitmap for Sub-10ns Hot-Path Enforcement
- **Context:** Checking multiple locks, maps, or Valkey keys before every order breaks C09's deterministic budget and introduces I/O failure points.
- **Decision:** Pack Global, 5 Segment, 16 Broker, boot-lock, watchdog, and `any_strategy_killed` summary bits into one cache-line-aligned `AtomicU64` checked via a single `Acquire` load as Stage 1 of `C09::step()`.
- **Alternatives Considered:** `RwLock<KillState>` (rejected: lock contention & watchdog cross-process impossibility).
- **Consequences:** `< 5 ns` clear-path latency (`< 10 ns` SLA), zero locks, safe across OS process boundaries.

### 9.2 Requests for Comments (`RFC-C19-*`)

#### `RFC-C19-01` — External Cloud Dead-Man Heartbeat (Host Power/ISP Blackout Guard)
- **Proposal:** Add an optional lightweight HTTPS heartbeat from `tf-watchdog` every `30 s` to an external uptime check (Healthchecks.io / Cloudflare Worker) during C10 active market hours that pages the operator via Telegram/phone if the entire local machine loses power or internet while holding open positions.

#### `RFC-C19-02` — Broker-Native Kill Switch API Integration
- **Proposal:** Standardize an optional Phase-4 hook calling broker-side account lock endpoints (where offered by Dhan/Zerodha/Fyers) during `Global FLATTEN_ALL` to lock order entry at the broker server itself.

---

## 10. Verification & Acceptance Criteria

### 10.0 Approved Paper UI References (Safety Modals, Offline Recovery & Mobile Emergency Stop)
| Screen | Preview |
|---|---|
| `14-1` Emergency Stop & Resume Checklist | ![14-1 Emergency Stop](../design/paper/screens/14-safety-modals-and-error-states/14-1-emergency-stop-resume-checklist.png) |
| `14-2` Phone Code, Paper/Live & Quick Search | ![14-2 Phone Code Modal](../design/paper/screens/14-safety-modals-and-error-states/14-2-phone-code-paper-live-quick-search.png) |
| `14-3` Error Screens & Offline Recovery Bar | ![14-3 Offline Recovery Bar](../design/paper/screens/14-safety-modals-and-error-states/14-3-error-screens-offline-recovery-bar.png) |
| `15-4` Mobile Emergency Stop & 13-View Menu | ![15-4 Mobile Emergency Stop](../design/paper/screens/15-mobile-and-tablet/15-4-mobile-emergency-stop-13-view-menu.png) |

### 10.1 Unit & Property Tests
- [ ] `proptest` across `10,000` random `(Global, Broker, Segment, Strategy)` mode tuples confirms `effective_mode()` strictly equals `max(...)` with zero bit-overlap corruption across all 64 bits and 256 strategy slots.
- [ ] `WatchdogShmRegion` layout static assertions (`const _: () = assert!(size_of::<KillLatchBlock>() == 128 && align_of::<KillLatchBlock>() == 128 && size_of::<WatchdogShmRegion>() == 384 && align_of::<WatchdogShmRegion>() == 128);`) prove exact 384-byte (`3 × 128 B`) cache-line isolation with zero false sharing between kill bitmap (Line 0), engine heartbeat (Line 1), and watchdog status (Line 2) on Apple Silicon.
- [ ] 9-cell boot quorum unit tests exhaustively verify all 9 `(Valkey × Postgres)` combinations — only 1 cell (`CLEAR/CLEAR/epoch_eq/clean_recon`) yields `ARMED`; the other 8 boot `KILLED_FAIL_CLOSED`.
- [ ] Hedge-safe sort unit test verifies mixed portfolios (`Short CE`, `Short PE`, `Long Futures`, `Long CE Hedge`, `Long PE Hedge`) always emit `Short Options` before `Long Hedges` and slice accurately at C10 `freeze_qty`.

### 10.2 Integration & Contract Tests
- [ ] Out-of-band CLI test (`truefill kill --scope global --mode cancel`) flips SHM bit, persists Valkey + Postgres, and stops `trading-engine` even while `api-gateway` and NATS are stopped (`docker pause`).
- [ ] 2-step Re-Arm API test confirms re-arm fails on C01 position mismatch (`409`), fails on expired challenge (`410`), fails on short reason `< 12` chars (`400`), fails on replayed TOTP (`401`), and succeeds with valid TOTP + clean recon (`200`).
- [ ] Runaway OPS integration test injects `25` orders in `200 ms` for Strategy A and confirms Strategy A enters `CANCEL_ALL` in `< 10 ms` while Strategy B remains `ARMED`.

### 10.3 Benchmarks & Performance Gates
- [ ] Criterion benchmark `bench_c19_latch_check_clear` achieves `< 5 ns` p99 (`< 10 ns` p99.9).
- [ ] Criterion benchmark `bench_c19_latch_check_strategy_killed` achieves `< 10 ns` p99 (`< 20 ns` p99.9).
- [ ] Out-of-band HTTP `POST 127.0.0.1:9199/oob-kill/trip` latency measures `< 15 ms` p99 (well below `50 ms` SLA) and `api-gateway` `POST /oob-kill/trip` proxy responds `< 20 ms` p99 under load.

### 10.4 Chaos & Fault-Injection Gates
- [ ] **C20 Drill 02 (`HTTP 500` During `FLATTEN_ALL`):** First `3` exit calls return HTTP `500`/timeout + `MARKET` rejected on illiquid option; verifies position re-check, step-limit fallback, short-before-long exit order, `0` accidental reversals, and P0 alert.
- [ ] **C20 Drill 06 (`kill -9` & `SIGSTOP` Watchdog Drill):** Freezes `trading-engine` with `SIGSTOP` while holding `5` open mock orders; verifies `tf-watchdog` cancels all `5` orders in `< 5,000 ms`, sets `watchdog_tripped`, and rebooted engine starts strictly `KILLED_FAIL_CLOSED`.

### 10.5 Component Definition of Done (DoD)
Aligned to the 8 mandatory gates in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) §5:
- [ ] **Gate 1 (Spec Parity):** All 4 scopes × 3 modes, exact 384-byte `WatchdogShmRegion` (`3 × 128 B` cache lines in [SUB-C18-C19](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)), 64-bit `kill_bitmap`, 7-phase `FLATTEN_ALL`, 9-cell boot quorum, 3 Postgres tables (`m0013`), `tf:c19:*` keys, Core NATS `tf.kill.latch`, and OpenBao `secret/truefill/c19/emergency_token` match this spec 1:1.
- [ ] **Gate 2 (Code Hygiene):** `cargo fmt --all -- --check` green; `0` `.unwrap()`/`.expect()`/`panic!`/`await_holding_lock` in `tf-governance`, `tf-shm`, `tf-watchdog`, and `tf-cli`; all tokens wrapped in `SecretString` (`zeroize 1.9`); every `unsafe` block in `crates/tf-shm` (`~200 LOC`) carries an audited `// SAFETY:` proof.
- [ ] **Gate 3 (Static, Arch & Deny Gates):** `make check` (`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p arch-tests` passing `ARCH-02` 2-crate quarantine allowlist, `ARCH-05`, `ARCH-06`, `ARCH-08`, `ARCH-10`, `ARCH-12`, and `cargo deny check`) passes on macOS ARM64 (`com.truefill.watchdog`) and Linux CI.
- [ ] **Gate 4 (Unit & Property Proofs):** `10,000`-tuple bitmask `proptest 1.6`, compile-time `128 B`/`384 B` layout assertions, `9/9` boot quorum matrix tests, two-word ARM64 CAS strategy-trip ordering tests, and hedge-safe bucket sort + tick-rounded step-limit tests pass `100%`.
- [ ] **Gate 5 (Real-Infra Integration):** `make check-migrations` (`m0013` `up -> down -> up`), cross-process `fork`/`kill -9` `tf-shm` tests, `truefill kill` with paused `api-gateway` & NATS, and 2-step `/api/v1/kill/rearm/{preflight,confirm}` TOTP/replay/recon-change tests pass against real PG17, `truefill-redis-safety`, NATS, and OpenBao.
- [ ] **Gate 6 (Benchmarks & Zero-Alloc SLAs):** `criterion 0.8` passes `c19_latch_clear` (`< 10 ns` p99, `0` allocs via `dhat`), `127.0.0.1:9199/oob-kill/trip` (`< 15 ms` p99), `api-gateway` `/oob-kill/trip` (`< 20 ms` p99), and `tf-watchdog` RSS `< 15 MB`.
- [ ] **Gate 7 (Docs & OpenAPI Contracts):** `make contracts` (`api-gateway --dump-openapi` + `ui/src/api/schema.d.ts`) produces `0` diff across `/oob-kill/trip` and `/api/v1/kill/rearm/*` with `Caddyfile` zero-rate-limit bypass verified.
- [ ] **Gate 8 (Solo-Ops & Chaos Readiness):** Prometheus `tf_c19_*` metrics (`tf_c19_kill_latch_state`, watchdog heartbeat lag) and C12 `30 s` P0 continuous escalation alerts are wired; `make chaos` passes **`20/20` drills (`D01..D20`)** incl. Drills 02, 05, 06, 08, **`D19`** (CAS boundary safe-flatten & broker auto-square-off preemption), and **`D20`** (`08:45 IST` fetch fail & expiry shock) (`exit code 0`), and `make release-gate` is green.

---

## 11. Traversal

- **Previous:** [C18 — Lifecycle & Broker Approval Gates](C18_lifecycle_broker_approval_gates.md) | **Next:** [C20 — Chaos & Verification Harness](C20_chaos_verification_harness.md)
- **Deep Recursive Sub-Spec:** [SUB-C18-C19 — Governance Cryptography, Shared-Memory Latch & Flatten Protocol](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)
- **Implementation Plan:** [P2 — C09 Kernel, C18 Certs & C19 Kill (`tf-p2-f5`)](../implementation_plan/phase2/P2_f5_f6_c19_kill_and_c18_certs.md) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [API & Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md) | [Async Eventing & Jobs](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [Coding Practices](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Perf & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Connected:** [C01 Brokers](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C16 Constraints](C16_user_constraints_policy_engine.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C20 Chaos](C20_chaos_verification_harness.md) | [UI](UI_operator_command_center.md)

---

## Paper UI Permutation Design Captures

### 14.4 · Safety Modals — Pre-Market Warning, CAS Lockout, Rate-Limit & Close-Only Flatten

![14.4 · Safety Modals — Pre-Market Warning, CAS Lockout, Rate-Limit & Close-Only Flatten](../design/paper/screens/14-safety-modals-and-error-states/14-4-safety-modals-premarket-cas-ratelimit.png)
