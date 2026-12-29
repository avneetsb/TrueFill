# TrueFill — Cross-Cutting Pillar: Concurrency, Race Conditions & Operational Continuity

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md) | [Libraries (LIB-00..04)](libraries/README.md) | [Solo-Ops Runbook](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Coding & Repo Structure](CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Perf & Data Integrity](PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md)

---

## 1. Concurrency Model & Single-Writer Determinism Principles

### 1.1 Why Distributed Locks Destroy Live Trading Safety
In real-money algorithmic trading, the costliest incidents are rarely broken indicators — they are **concurrency and split-brain failures**: a retried HTTP timeout placing duplicate short options, a kill switch racing with an in-flight fill, a manual mobile-app close colliding with automated `FLATTEN_ALL`, a hung trading engine never cancelling working orders, or a zombie background worker overwriting a newer checkpoint.

TrueFill eliminates ad-hoc shared locking across its entire architecture through four hard structural principles:
1. **Single-Writer Pure State Machine ([C09](../components/C09_unified_deterministic_kernel.md), [C09 Sub-Spec](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)):** One pinned Performance Core exclusively owns `KernelState` per shard (`00..99`). Zero `Mutex` or `RwLock` guards exist inside `step()`. Every external signal, fill, timer, cert update, or kill latch enters sequentially through `inbound_events` (safe `rtrb 0.3.1` `SpscRing128`), strictly ordered by `(ts_ns, priority 0..7, seq_id)`. Immutable rule/SPAN snapshots swap lock-free via `arc-swap 1.9.5`.
2. **Cache-Line Isolated Cross-Process Atomics ([C19](../components/C19_failsafe_kill_switch.md), [C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md), [C15](../components/C15_apple_silicon_compute_engine.md)):** Cross-process IPC between `trading-engine` and standalone `bins/tf-watchdog` occupies exactly `384 B` (`3 × 128 B` strictly isolated cache lines, `#[repr(C, align(128))]`) in `mlock`ed POSIX shared memory (`/tf_kill_watchdog_v1`, `WatchdogShmRegion`, `crates/tf-shm`) synchronized via `Ordering::Acquire` / `Ordering::Release` atomics.
3. **Database-Enforced Fencing & Idempotency ([C11](../components/C11_resumable_job_workflow_engine.md), [C14](../components/C14_permutation_search_registry.md), [C02](../components/C02_oms_l5_simulator.md)):** Multi-worker coordination relies strictly on PostgreSQL atomic primitives (`FOR UPDATE SKIP LOCKED`, monotonic `lease_token`, `INSERT ... ON CONFLICT DO NOTHING`, and `UNIQUE` fill constraints) — never application-level advisory locks.
4. **Fail-Closed Ambiguity Resolution:** Whenever network, database, or broker state becomes uncertain, TrueFill halts new risk (`OrderState::Ambiguous`, `KILLED_FAIL_CLOSED`, `HaltedMismatch`, `MISSING_OPENING_LOT`) and queries authoritative broker/ledger state before taking action.

### 1.2 System-Wide Concurrency & Ownership Topology

```mermaid
flowchart TB
  subgraph IO["Async Tokio Outer Shell (Network, NATS, REST, Disk)"]
    WS["C01 Multi-Broker WS + REST\n(18-char broker_tag + 20% Reserve)"]
    ML["C05 Remote ml-service\n(Hard 5_000us Timeout -> WAL)"]
    DB["C08 Spill WAL + Postgres 17\n+ C12 Direct-Fire P0 Bypass"]
  end

  subgraph RINGS["4 Isolated 128B SpscRing128 Channels (Lock-Free)"]
    RIN["inbound_events (65536)\nPriority 0..7 Ordered"]
    REX["outbound_exec (4096)\nNever Stalled by DB/UI"]
    RPS["outbound_persist (32768)\nC08 Ledger + WAL CP + C12"]
    RMT["outbound_metrics (16384)\nLossy Drop-Oldest"]
  end

  subgraph PCORE["Single-Writer P-Core (Zero Mutexes)"]
    KRN["C09 Pure step() Kernel\nTFWL WAL (CRC32C) + BLAKE3 state_hash"]
  end

  subgraph SHM["POSIX SHM /tf_kill_watchdog_v1 (384B: 3x 128B Cache Lines)"]
    CL0["Line 0: KillLatchBlock\n(<10ns AtomicU64 Bitmap)"]
    CL1["Line 1: EngineHeartbeatBlock\n(Engine-Only Write, <=10ms)"]
    CL2["Line 2: WatchdogStatusBlock\n(Watchdog-Only Write, 250ms)"]
  end

  subgraph BG["Multi-Worker Background & Control Planes"]
    WD["tf-watchdog (Separate OS Process)\n3_000ms Timeout -> Direct C01 Cancel"]
    C11W["C11 Fenced Workers (lease_token)\n+ C14 16-Thread ON CONFLICT Pool"]
    QUO["C19 Boot Quorum\n(Valkey tf:c19:* + PG kill_switch_state)"]
  end

  WS & ML --> RIN --> KRN
  KRN --> REX --> WS & ML
  KRN --> RPS --> DB
  KRN --> RMT
  CL0 -->|"Acquire Load"| KRN
  KRN -->|"Release Store"| CL1
  CL1 -->|"Monitor"| WD
  WD -->|"Release Store"| CL2 & CL0
  WD -->|"Direct REST Cancel"| WS
  QUO --> KRN & WD
  C11W <--> DB

  classDef io fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ring fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef kern fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef kill fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef bg fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class WS,ML,DB io
  class RIN,REX,RPS,RMT ring
  class KRN kern
  class CL0,CL1,CL2,WD kill
  class C11W,QUO bg
```

### 1.3 Atomic Memory Ordering & Deterministic Priority Tie-Break Specification
Because `tf-kernel` executes strictly on one Performance Core and communicates with async Tokio workers and `tf-watchdog` without locks, correctness depends on two exact ordering rules:

1. **Cross-Process POSIX SHM Ordering (`/tf_kill_watchdog_v1`, `WatchdogShmRegion` — `384 B`, `3 × 128 B` cache lines, `#[repr(C, align(128))]`, `crates/tf-shm`; [C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)):**
   - **Cache Line 0 (`0..128 B`, `KillLatchBlock`):** Any kill trigger (`bins/tf-watchdog`, `truefill kill` via `bins/tf-cli`, OOB HTTP) writes escalated mode bits via `fetch_update(Ordering::AcqRel, Ordering::Acquire)` using bitwise monotonic `max` plus `latch_epoch` increment. `C09::step()` reads `kill_bitmap.load(Ordering::Acquire)` as Stage 1 (`< 10 ns`).
   - **Cache Line 1 (`128..256 B`, `EngineHeartbeatBlock`):** Written **exclusively** by `trading-engine` (`last_ts_ns.store(..., Ordering::Relaxed)` followed by `heartbeat_seq.fetch_add(1, Ordering::Release)` every `<= 10 ms`); read by `tf-watchdog` with `heartbeat_seq.load(Ordering::Acquire)` first so `last_ts_ns` and `engine_state` are guaranteed consistent without mutexes.
   - **Cache Line 2 (`256..384 B`, `WatchdogStatusBlock`):** Written **exclusively** by `tf-watchdog` (`watchdog_heartbeat_seq.fetch_add(1, Ordering::Release)` every `250 ms`); read by `trading-engine` every `5 s` (`PRE-C19-02`) to detect silent watchdog death and auto-halt new entries.
2. **Exact Total Ordering Inside `C09` (`EventSortKey(ts_ns, priority, seq_id)`):** When two events share the exact same UTC nanosecond timestamp `ts_ns`, the strict priority table (`0..7`) guarantees safety and position accounting always precede signal generation:

| Priority | `KernelEvent` Variant | Why This Exact Precedence Eliminates Ordering Races |
|---|---|---|
| **`0`** | `KillLatch` | Emergency brake preempts every fill, order update, and market tick at the same `ts_ns`. |
| **`1`** | `Fill` | Updates live positions and realized cash BEFORE any new entry signal evaluates exposure. |
| **`2`** | `OrderAckReject` | Resolves `Ambiguous`, `CancelAck` (`RACE-03`), and rejects before modifying working state. |
| **`3`** | `CertPolicyUpdate` | Applies C18 cert revocations (`RACE-11`), C16 policy tightenings, and operator approvals before ticks. |
| **`4`** | `RulesSpanUpdate` | Loads C10 ban lists, session phase transitions (`RACE-15`), and C03 SPAN updates before signals. |
| **`5`** | `Timer` | Processes `MlResponse` / `MlTimeout` (`RACE-13`), `SimRttArrival`, `PeakMarginSnapshot`, and `ExpirySttScan`. |
| **`6`** | `TickL5` | Evaluates market updates against 100% current positions, rules, certs, policies, and kill state. |
| **`7`** | `BarClose` | Synthesizes completed bar features after all constituent ticks at that timestamp have landed. |

---

## 2. Exhaustive Catalog of 26 Real-World Race Conditions & Split-Brain Scenarios (`RACE-01` – `RACE-26`)

### 2.1 Master Quick-Reference Index of All 26 Races

| Race ID | Scenario | Owners | Exact Concurrency / Safety Mechanism | Proof / C20 Drill |
|---|---|---|---|---|
| `RACE-01` | HTTP `place_order` timeout after broker accepted | C01, C02 | `OrderState::Ambiguous` + 18-char `broker_tag` REST poll (`0` blind retry) | [C20 Drill 04](../components/C20_chaos_verification_harness.md) |
| `RACE-02` | Duplicate & out-of-order WS + REST fills | C01, C02 | `UNIQUE (mode, broker_account_id, broker_fill_id)` + monotonic 11-state FSM | [C20 Drill 03](../components/C20_chaos_verification_harness.md) |
| `RACE-03` | Cancel-before-net race in SEBI STP virtual netting | C02, C01 | `RFC-C02-02` `StpNettingPending` lock-out until broker `CancelAck` confirmed | C02 STP unit + `proptest` |
| `RACE-04` | Partial hedge-leg fill vs short-leg dispatch | C02, C03 | `HedgeFirstBasket` Tier-1 wait + integer-floor proportional scaling `floor(L * r)` | [C20 Drill 01](../components/C20_chaos_verification_harness.md) |
| `RACE-05` | C19 Kill Switch tripped while order is in flight on wire | C19, C01, C09 | `384 B` (`3 × 128 B`) `WatchdogShmRegion` `AtomicU64` (Line 0) + Phase 2 `CANCEL_ALL` + Phase 3 fresh broker `positions` poll | C19 flatten tests |
| `RACE-06` | `FLATTEN_ALL` vs manual broker mobile-app close | C19, C01 | Phase 3 live broker `positions` re-fetch skips `net_qty == 0` legs (`0` reverse) | [C20 Drill 02](../components/C20_chaos_verification_harness.md) |
| `RACE-07` | `trading-engine` hangs (`SIGSTOP`/deadlock) vs `bins/tf-watchdog` | C19, C09 | `384 B` (`3 × 128 B`) `/tf_kill_watchdog_v1` `WatchdogShmRegion` `CLOCK_MONOTONIC` + `SHUTDOWN_CLEAN = 3` | [C20 Drill 06](../components/C20_chaos_verification_harness.md) |
| `RACE-08` | Valkey vs Postgres split-brain on C19 boot | C19, C09 | 9-cell fail-closed quorum truth table (`fail_closed_boot_lock = 1` default) | C19 9-cell quorum suite |
| `RACE-09` | Zombie C11 worker wakes after lease expiry | C11 | Monotonic fenced `lease_token` SQL (`WHERE lease_token = $5` -> `0` rows aborts) | C11 fenced lease test |
| `RACE-10` | 16 parallel `research-worker` threads submit identical AST | C14, C04 | `INSERT ... ON CONFLICT DO NOTHING` + `30 min` lease + single `global_n` bump | C14 16-thread test |
| `RACE-11` | Live C09 order vs concurrent C18 cert revocation/expiry | C18, C09 | `tf:c18:rev_epoch` + Priority-3 `CertPolicyUpdate` + `RiskReducing` exit exemption | [C20 Drill 07](../components/C20_chaos_verification_harness.md) |
| `RACE-12` | Zero-overlap broker migration (`Old` drain vs `New` ramp) | C18, C16 | `New` starts `cap = 0`; unlocks delta `dC` under `used(Old) + cap(New) <= C_global` | C18 migration invariant |
| `RACE-13` | Live ML `5 ms` timeout racing with late HTTP response | C09, C05 | `Timer::MlTimeout` written to `TFWL` WAL; `req_id` removed; late reply dropped | C09 ML timeout parity |
| `RACE-14` | Overnight C17 preemption (`08:40`/`08:45 IST`) vs mid-write & `02:30 IST` Tier-B `>180d` aging pin guard | C17, C11, C13 | `_staging/*.tmp -> fsync -> rename` + snapshot-pin guard + `30 s` grace -> `SIGTERM`/`SIGKILL` | C17/C13 `SIGKILL` drill |
| `RACE-15` | Midnight/IST boundary & US-DST MCX close shift | C10, C09, C21 | UTC `i64` clock + dynamic `America/New_York` (`17:00 IST`) + `Asia/Kolkata` FY | C10 `2020–2030` suite |
| `RACE-16` | Postgres `60 s` live outage vs C08 ledger & C12 P0 alerts | C08, C09, C12 | Isolated `outbound_exec` + NVMe spill WAL + C12 `< 2 s` in-memory P0 direct-fire | [C20 Drill 10](../components/C20_chaos_verification_harness.md) |
| `RACE-17` | `kill -9` crash mid-`TFWL` binary WAL frame write | C09, C01 | Hardware `CRC32C` EOF truncation + mid-file halt + mandatory C01 REST recon | [C20 Drill 06](../components/C20_chaos_verification_harness.md) |
| `RACE-18` | Cross-broker same-day EQ sell before legacy buy CSV import | C21 | FIFO underflow aborts `₹0` guess -> `MISSING_OPENING_LOT` + HTTP `409` FY lock block | C21 FY-lock test |
| `RACE-19` | Single-host accidental stale-session collision (post-crash/portable switch) + `> 30 s` `StaleBrokerCapital` | C22, C19, C01, C03, C09 | `host_session_locks` DB lock + broker active-session check (`KILLED_FAIL_CLOSED: STALE_HOST_SESSION_LOCK`) + `> 30 s` `BlockReason::StaleBrokerCapital` | C20 `D13` |
| `RACE-20` | C22 screener demotion while active position, cert, paper shadow, or single-symbol lock exists | C22, C01, C03, C17, C18 | `pinned_reason` guard (`OPEN_POSITION`/`ACTIVE_CERT`/`PAPER_SHADOW`/`OPERATOR_PIN`) + `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05)` queues `PENDING_DEMOTION` | C20 `D14` |
| `RACE-21` | Exchange-resident `Disaster SL-L` vs online Trailing-SL/TP double-exit race | C02, C07, C19 | `CANCEL_PENDING_BEFORE_EXIT` atomic cancel-before-exit; `FILLED_RACE` aborts exit (`0` reverse pos) | C20 `D15` |
| `RACE-22` | Partial-fill resize vs `Disaster SL-L` modify ordering race | C02, C01 | Per-position monotonic `sl_resize_seq` coalescing; stale acks dropped (`sl_qty == abs(net_qty)`) | C20 `D15` |
| `RACE-23` | Segregated WS lane `EXEC_HOT` vs `QUORUM_PEER` failover out-of-order sequence race | C01, C09 | Monotonic `(exchange_ts_ns, monotonic_lane_epoch, seq_no)` watermark + `30 s` hysteresis | C20 `D17` |
| `RACE-24` | Offline RL / backtest-calibrator policy swap mid-campaign reproducibility race | C05, C17, C14, C18 | Immutable `rl_replay_manifests` BLAKE3 pin + `feature_schema_hash` + `global_n` monotonic | C20 `D18` |
| `RACE-25` | Pre-Market `08:45 IST` Live Funds Fetch Partial-Failure / Stale Balance Race | C03, C16, C01 | Per-broker `premarket_broker_risk_plans` (`CHECK (funds_fetch_status = 'OK_FRESH' OR opening_entries_allowed = FALSE)`) isolates partial failures fail-closed | C20 `D19` |
| `RACE-26` | Concurrent Top-20 Decreasing-Conviction Shared Margin & Rate-Limit Token-Bucket Dispatch Race | C16, C03, C02, C01 | Single serialized cycle snapshot (`broker_conviction_rankings` `cycle_seq`) reserves margin + rate-limit tokens monotonically rank `1 -> 20` | C20 `D20` |

---

### 2.2 Execution, Orderbook & Basket Races (`RACE-01` – `RACE-04`)

#### `RACE-01` — Broker HTTP `place_order` Timeout After Broker Accepted
- **Race Window:** `C01` transmits `POST /orders` to `Dhan` (F&O), `Zerodha` (Cash EQ), or `Fyers` (MCX COM); the broker accepts and routes the order to the exchange, but TCP resets (`EOF` / HTTP `504`) before returning `broker_order_id`.
- **Naive Failure:** Automatic HTTP retry places a second identical order, doubling market exposure or creating naked short options.
- **Exact TrueFill Protocol ([C01](../components/C01_broker_gateway_market_data.md), [C01 Sub-Spec](../components/subspecs/C01_broker_wire_protocols_and_black76_math.md), [C02](../components/C02_oms_l5_simulator.md), [C02 Sub-Spec](../components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md)):** Before any bytes hit the socket, `C02` persists `OrderRecord` with a deterministic 22-char `client_order_id` (`TF-{m}-{d5}-{s2}-{q8}`) mapped 1:1 to an **18-char alphanumeric `broker_tag`** (`TF{m}{d5}{s2}{q8}`). On transport timeout, `C02` **forbids blind retries**, transitions `Submitted -> OrderState::Ambiguous` keeping C03 margin reserved, and polls `C01::order_book()` + `trade_book()` every `1,500 ms` matching `broker_tag`. Only after `3` consecutive clean broker polls confirm absence does `Ambiguous` transition to `Rejected(ReconciledAbsent)` and release margin.
- **Safety Invariant & Proof:** `placed_orders_at_broker == 1` (`0` duplicates). Verified by [C20 Drill 04](../components/C20_chaos_verification_harness.md).

#### `RACE-02` — Duplicate & Out-of-Order WebSocket + REST Fill Arrival
- **Race Window:** Three partial fills (`50 + 50 + 50`) arrive simultaneously via broker WebSocket (`5×` duplicated) and the `15–30 s` REST reconciler (`2×` duplicated), shuffled so Fill #3 arrives before Fill #1 and an `Acked` update arrives after `Filled`.
- **Naive Failure:** Double-booked positions (`300` instead of `150`) or backward FSM transition unlocking erroneous cancellation.
- **Exact TrueFill Protocol ([C02](../components/C02_oms_l5_simulator.md)):** Every fill is keyed idempotently in memory and PostgreSQL by `UNIQUE (mode, broker_account_id, broker_fill_id)`. The 11-state FSM enforces strictly forward transitions (`Created(0) -> ... -> Filled(7)|Cancelled(8)|Rejected(9)|Expired(10)`); stale lower-rank events increment `tf_oms_stale_event_dropped_total` and are ignored cleanly, preserving `0 <= filled_qty <= qty`.
- **Safety Invariant & Proof:** Final `net_qty == 150`, exact `0 paise` attribution. Verified by [C20 Drill 03](../components/C20_chaos_verification_harness.md) + `10,000`-permutation `proptest`.

#### `RACE-03` — Cancel-Before-Net Race in C02 SEBI STP Virtual Internal Netting
- **Race Window:** Strategy A holds a resting live BUY limit order at NSE on Broker Account 1; Strategy B generates an opposing SELL order crossing Strategy A's price. Booking an immediate internal virtual fill while Strategy A still rests at NSE risks the exchange filling Strategy A in the same millisecond — creating an unintended double position and potential SEBI self-trade breach.
- **Exact TrueFill Protocol ([C02 `RFC-C02-02`](../components/C02_oms_l5_simulator.md), [C02 Sub-Spec](../components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md)):** C02 parks Strategy B's crossing quantity inside a lock-out `StpNettingPending` buffer and dispatches `CancelOrder` (or qty-reducing `ModifyOrder`) for Strategy A to C01 **first**. Only after receiving broker `CancelAck` / `ModifyAck` confirming the exact freed quantity `q_freed` does C02 commit the atomic double-entry virtual fill (`is_virtual_netting = true`, `₹0` statutory fee). If NSE filled Strategy A before cancellation arrived, `q_freed == 0` and Strategy B routes cleanly as a normal external order.
- **Safety Invariant & Proof:** `0` crossing same-account orders reach NSE/BSE; `sum(vpos) == broker_pos` holds on every tick.

#### `RACE-04` — Partial Hedge-Leg Fill vs Short-Leg Dispatch in `HedgeFirstBasket`
- **Race Window:** A multi-leg options basket submits Tier-1 protective long hedges (`+10` lots) that fill only partially (`+4` lots = `40%`), or the primary broker WebSocket drops immediately after Tier-1 fills before Tier-2 short legs dispatch.
- **Naive Failure:** Dispatching the full `-10` short lots creates `-6` unhedged naked short option lots, causing SPAN margin spike rejection or catastrophic tail risk.
- **Exact TrueFill Protocol ([C02](../components/C02_oms_l5_simulator.md), [C02 Sub-Spec](../components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md), [C03 Sub-Spec](../components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md)):** `HedgeFirstBasket` holds Tier-2 short legs until Tier-1 long hedges reach terminal status (or `<= 3 s` partial confirmation) and bounds dispatched short lots via exact integer-floor proportional scaling:
  $$\text{Tier2\_lots} = \left\lfloor L_{\text{short}} \times \min_{h \in \text{Tier1}}\!\left(\frac{\text{filled}_h}{\text{target}_h}\right) \right\rfloor$$
  If the primary broker drops mid-basket, Tier-2 routes only to a pre-certified standby broker or aborts safely with zero naked excess.
- **Safety Invariant & Proof:** `short_qty <= long_hedge_qty` on every tick. Verified by [C20 Drill 01](../components/C20_chaos_verification_harness.md).

```mermaid
sequenceDiagram
  autonumber
  participant SA as Strategy A / B (C09)
  participant OMS as C02 OMS FSM & STP
  participant C01 as C01 Broker Gateway
  participant BR as Indian Broker / NSE

  rect rgb(219, 234, 254)
    Note over SA,BR: RACE-01: HTTP Timeout After Broker Accept (Zero Blind Retry)
    SA->>OMS: OrderIntent::Opening (BUY 75 NIFTY FUT)
    OMS->>OMS: Persist Created -> Submitted (broker_tag=TFL204560100000042)
    OMS->>C01: place_order(broker_tag)
    C01->>BR: POST /orders
    BR--xC01: Accepted at NSE, then TCP Reset / HTTP 504!
    C01-->>OMS: TransportTimeout
    OMS->>OMS: Lock in OrderState::Ambiguous (Margin Reserved, 0 Retries)
    OMS->>C01: Poll GET /order_book + /trade_book (every 1500ms)
    C01->>BR: Lookup broker_tag=TFL204560100000042
    BR-->>C01: Found broker_order_id=99812 (OPEN)
    C01-->>OMS: ReconciledAck(99812) -> Ambiguous -> Acked
  end

  rect rgb(243, 232, 255)
    Note over SA,BR: RACE-03: RFC-C02-02 Cancel-Before-Net STP Protocol
    SA->>OMS: Strategy B SELL 150 crossing Strategy A resting BUY 150
    OMS->>OMS: Park Strategy B in StpNettingPending (Lock-Out Until CancelAck)
    OMS->>C01: CancelOrder(Strategy A resting order)
    C01->>BR: DELETE /orders/A
    alt Broker Confirms Cancel (q_freed = 150)
      BR-->>C01: CancelAck(A, cancelled_qty=150)
      C01-->>OMS: CancelAck(A)
      OMS->>OMS: Atomic Double-Entry Virtual Fill (is_virtual_netting=true, Rs 0 fee)
    else Exchange Filled Strategy A First (q_freed = 0)
      BR-->>C01: Fill(A, 150) + CancelReject(AlreadyFilled)
      C01-->>OMS: Fill(A) -> Release Strategy B to External Broker Routing
    end
  end
```

---

### 2.3 Emergency Kill Switch, Watchdog & Boot Quorum Races (`RACE-05` – `RACE-08`)

#### `RACE-05` — C19 Kill Switch Tripped Microseconds While an Order Is In Flight on the Wire
- **Race Window:** `C09` reads `KillMode::Armed` at `t = 0 µs` and pushes an order onto `outbound_exec`; at `t = 50 µs`, while the HTTPS POST is mid-flight to the broker, the operator triggers `FLATTEN_ALL` via `127.0.0.1:9199/oob-kill/trip`.
- **Naive Failure:** Flattening only local positions known at `t = 0 µs` misses the newly filled in-flight order, leaving live exposure open after the kill switch reports completion.
- **Exact TrueFill Protocol ([C19 `FR-C19-04`](../components/C19_failsafe_kill_switch.md), [C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)):** Phase 1 atomically flips `global_mode = FLATTEN_ALL` in Cache Line 0 of the `384 B` (`3 × 128 B` cache lines, `#[repr(C, align(128))]`) `WatchdogShmRegion` (`/tf_kill_watchdog_v1`, `crates/tf-shm`) (`< 10 ns`), blocking every subsequent order. Phase 2 queries **live broker `order_book`** and cancels every working order (`cancel_confirm_timeout_ms = 2,000 ms`), catching the in-flight order if still resting. Phase 3 then polls **fresh live broker `positions`** directly via C01 REST *after* Phase 2 completes, catching the in-flight order if it filled on the wire, and Phase 7 verifies `net_qty == 0` across up to `12` retries (`250 ms .. 5 s` backoff) with `30 s` C12 `P0` escalation on residuals.
- **Safety Invariant & Proof:** Every wire-in-flight order is caught in Phase 2 or flattened in Phases 4–7.

#### `RACE-06` — `FLATTEN_ALL` vs Manual Broker Mobile-App Close
- **Race Window:** Operator manually closes a short `-150` PE option on the broker mobile app 2 seconds before firing `FLATTEN_ALL` in TrueFill.
- **Naive Failure:** Blindly unwinding from stale local OMS position cache submits a BUY `150` order against a `0`-qty leg, creating an accidental `+150` reversed position.
- **Exact TrueFill Protocol ([C19](../components/C19_failsafe_kill_switch.md)):** Phase 3 always fetches authoritative live broker `positions` via C01 REST immediately before generating exit slices and skips any leg where `net_qty == 0`. Whenever an HTTP `500` or timeout occurs during Phase 6 exit submission, C19 re-queries live broker `positions` + `order_book` before retrying, executes Bucket 1 (`Short Options`) strictly before Bucket 3 (`Long Protective Hedges`), slices past C10 `freeze_qty`, and steps through tick-aligned marketable limit stages (`±1% -> ±2% -> ±5% -> circuit_band`) if `MARKET` is rejected.
- **Safety Invariant & Proof:** `0` accidental reverse positions; `0` long-before-short margin spikes. Verified by [C20 Drill 02](../components/C20_chaos_verification_harness.md).

#### `RACE-07` — `trading-engine` Hangs (`SIGSTOP` / Deadlock) vs `tf-watchdog` Emergency Cancel
- **Race Window:** `trading-engine` hangs (`SIGSTOP`, kernel deadlock, or OS freeze) with `5` active working orders; conversely, `trading-engine` shuts down cleanly post-close or experiences a host NTP clock jump.
- **Naive Failure:** An in-process watchdog dies with the hung engine; a naive external watchdog triggers spurious cancellations on clean shutdown or NTP adjustments.
- **Exact TrueFill Protocol ([C19](../components/C19_failsafe_kill_switch.md), [C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md), [C09](../components/C09_unified_deterministic_kernel.md)):** `bins/tf-watchdog` (`tf-watchdog`) runs as a separate minimal OS binary (`< 15 MB` RSS) sharing the `384 B` (`3 × 128 B` cache lines, `#[repr(C, align(128))]`) `WatchdogShmRegion` (`crates/tf-shm`) in `mlock`ed `/tf_kill_watchdog_v1`. `trading-engine` bumps Cache Line 1 (`heartbeat_seq` + `CLOCK_MONOTONIC` `last_ts_ns`) every `<= 10 ms`. Because `CLOCK_MONOTONIC` never steps backward, NTP skew causes `0` false trips. On graceful post-close exit, `trading-engine` writes `engine_state = ENGINE_STATE_SHUTDOWN_CLEAN (3)`. If `now_mono_ns - last_ts_ns > 3_000 ms` OR `kill(engine_pid, 0) == ESRCH` without sentinel `3`, `tf-watchdog` sets `watchdog_tripped = 1` + `CANCEL_ALL` in SHM, cancels every working broker order directly via C01 REST using read-only OpenBao session tokens (`secret/truefill/c01/sessions/*`), persists kill state to Valkey + Postgres, and fires C12 `P0`.
- **Safety Invariant & Proof:** Hung-engine open orders cancelled `< 5,000 ms`; `0` false trips on clean shutdown. Verified by [C20 Drill 06](../components/C20_chaos_verification_harness.md).

#### `RACE-08` — Valkey vs PostgreSQL Split-Brain on C19 Boot
- **Race Window:** After a power outage or container restart, Valkey comes up empty (`CLEAR`) while PostgreSQL stores `KILLED (FLATTEN_ALL)`, or one store is unreachable, or their `latch_epoch` values diverge.
- **Naive Failure:** Reading only Valkey silently boots `trading-engine` in `ARMED` mode right after an emergency halt.
- **Exact TrueFill Protocol ([C19 `FR-C19-06`](../components/C19_failsafe_kill_switch.md)):** `trading-engine` boots with `fail_closed_boot_lock = 1` and evaluates the **9-cell fail-closed quorum truth table** over `(Valkey tf:c19:kill:* + tf:c19:epoch) × (Postgres kill_switch_state)`. Only **1 of 9 cells** lifts `fail_closed_boot_lock = 0`; all other 8 cells boot strictly `KILLED_FAIL_CLOSED`, requiring 2-step `/api/v1/kill/rearm/preflight` + single-use RFC 6238 TOTP `/confirm` with `>= 12`-char audit note:

| # | Valkey State (`tf:c19:*`) | PostgreSQL State (`kill_switch_state`) | Epoch & C01 Recon Check | Resulting Boot State | C12 Alert Emitted |
|---|---|---|---|---|---|
| 1 | `CLEAR` | `CLEAR` | Epochs equal + clean recon + watchdog alive | **`ARMED`** (`fail_closed_boot_lock = 0`) | `P2` System Ready |
| 2 | `CLEAR` | `CLEAR` | Epoch mismatch OR C01 recon mismatch | **`KILLED_FAIL_CLOSED (HALT)`** | `P0` Split-Brain / Recon |
| 3 | `KILLED (any)` | `CLEAR` | Any | **`KILLED_FAIL_CLOSED (max mode)`** | `P0` Store Divergence |
| 4 | `CLEAR` | `KILLED (any)` | Any | **`KILLED_FAIL_CLOSED (max mode)`** | `P0` Persisted Kill |
| 5 | `KILLED` | `KILLED` | Any | **`KILLED_FAIL_CLOSED (max mode)`** | `P1` Persisted Kill |
| 6 | `UNREACHABLE` | `CLEAR` | Any | **`KILLED_FAIL_CLOSED (HALT)`** | `P0` Valkey Down |
| 7 | `CLEAR` | `UNREACHABLE` | Any | **`KILLED_FAIL_CLOSED (HALT)`** | `P0` Postgres Down |
| 8 | `UNREACHABLE` | `KILLED` | Any | **`KILLED_FAIL_CLOSED (max mode)`** | `P0` Valkey Down + Killed |
| 9 | `KILLED` / `UNREACHABLE` | `UNREACHABLE` | Any | **`KILLED_FAIL_CLOSED (HALT)`** | `P0` Quorum Unreachable |

- **Safety Invariant & Proof:** `0` unauthorized armed boots across all 8 split-brain/degraded cells.

```mermaid
sequenceDiagram
  autonumber
  participant ENG as trading-engine (P-Core)
  participant SHM as POSIX SHM /tf_kill_watchdog_v1
  participant WD as tf-watchdog (Standalone OS)
  participant BR as Broker REST (C01)
  participant OP as Operator / Mobile App

  rect rgb(254, 243, 199)
    Note over ENG,OP: RACE-05 & RACE-06: In-Flight Wire Order + Manual Mobile Close vs FLATTEN_ALL
    ENG->>BR: In-flight BUY 150 NIFTY CE (dispatched at t=0us)
    OP->>BR: Manual mobile-app close of 24000 PE (broker net_qty -> 0)
    OP->>WD: POST 127.0.0.1:9199/oob-kill/trip (FLATTEN_ALL, 0 TOTP)
    WD->>SHM: AtomicU64 Store: global_mode=FLATTEN_ALL (<10ns blocks new orders)
    WD->>BR: Phase 2: GET /order_book + CANCEL all working orders (<=2000ms)
    WD->>BR: Phase 3: Fresh GET /positions (sees 24000 PE=0 [SKIP!], sees filled CE)
    WD->>BR: Phase 4-6: Close Short Opt -> Fut/EQ -> Long Hedge (Step-Limit fallback)
    WD->>BR: Phase 7: Verify GET /positions == 0 across all scoped legs
  end

  rect rgb(255, 228, 230)
    Note over ENG,BR: RACE-07: trading-engine SIGSTOP / Deadlock vs Standalone tf-watchdog
    ENG->>SHM: Cache Line 1 heartbeat_seq++ (CLOCK_MONOTONIC every <=10ms)
    Note over ENG: SIGSTOP / Allocator Deadlock! Heartbeats freeze!
    WD->>SHM: Poll Cache Line 1 every 250ms -> delta > 3_000ms & state != SHUTDOWN_CLEAN(3)
    WD->>SHM: Set watchdog_tripped=1 + global_mode=CANCEL_ALL
    WD->>BR: Direct C01 REST Cancel All Working Orders (Read-Only OpenBao Session, <5s SLA)
    WD->>OP: C12 P0 Direct-Fire Alert (C19_WATCHDOG_DEADMAN_FIRED)
  end
```

---

### 2.4 Background Jobs, Research Concurrency & Governance Races (`RACE-09` – `RACE-13`)

#### `RACE-09` — Zombie C11 Job Worker Waking Up After Lease Expiry
- **Race Window:** Worker A claims a C11 job (`lease_token = 7`), stalls for `120 s` (exceeding `90 s` lease TTL), and Worker B steals the expired lease (`lease_token = 8`) and advances progress to `65%`. Worker A then unfreezes and tries to save its stale `40%` checkpoint.
- **Naive Failure:** Stale Worker A clobbers `65% -> 40%` and duplicates Parquet partitions or notifications.
- **Exact TrueFill Protocol ([C11 `ADR-C11-03`](../components/C11_resumable_job_workflow_engine.md), [C10–C13 Sub-Spec](../components/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md)):** Every `FOR UPDATE SKIP LOCKED` claim passes **`&self.registry.kinds()`** into **`JobStore::claim_due`** (`AND kind IN (...)` so workers never steal/kill `sys.*` jobs) and increments `lease_token = j.lease_token + 1`. Heartbeat renewals call **`JobStore::touch_lease(id)`** (avoiding progress regression races against checkpoint updates). Both **`mark_completed`** and **`mark_failed`** re-read `cancel_requested` via **`SELECT ... FOR UPDATE`** inside `tx` so concurrent cancellations are never clobbered. Stale-lease recovery preserves recurring **`interval`/`cron`** jobs by resetting **`status = 'pending'`, `attempts = 0`, `next_run_at = NOW()`**. Every checkpoint commit enforces monotonic fencing inside PostgreSQL:
  ```sql
  UPDATE jobs
  SET checkpoint_json = $2, progress_pct = $3, heartbeat_at = NOW(),
      lease_expires_at = NOW() + make_interval(secs => $4), updated_at = NOW()
  WHERE job_id = $1 AND state = 'RUNNING' AND lease_token = $5
  RETURNING pause_requested, lease_token;
  ```
  Worker A receives **`0` rows** for stale `lease_token = 7` and immediately aborts without writing downstream outputs.
- **Safety Invariant & Proof:** `0` stale checkpoint overwrites; `0` progress regressions; `0` stolen `sys.*` jobs; `0` duplicate committed work units.

#### `RACE-10` — 16 Parallel `research-worker` Threads Submitting Identical C14 Fingerprints
- **Race Window:** Sixteen concurrent `research-worker` threads mutate equivalent ASTs that canonicalize to the exact same 32-byte BLAKE3 fingerprint and miss Valkey simultaneously.
- **Naive Failure:** All 16 threads run the same expensive backtest and increment `cumulative_unique_trials_n` by `+16`, distorting DSR multiple-testing statistics.
- **Exact TrueFill Protocol ([C14 `FR-C14-03`, `FR-C14-06`](../components/C14_permutation_search_registry.md)):** After 7-pass RFC 8949 Deterministic CBOR canonicalization (`ciborium 0.2.2` with explicit `cmp_value_rfc8949` bytewise map key sort; `cbor2 1.0.6` optional drop-in) and `blake3 1.8.9` hashing, all 16 threads execute an atomic Postgres claim (`30 min` = `1_800 s` lease):
  ```sql
  INSERT INTO registry_trials (fingerprint, verdict, lease_expires_at, ...)
  VALUES ($1, 'IN_FLIGHT', NOW() + INTERVAL '1800 seconds', ...)
  ON CONFLICT (fingerprint) DO NOTHING
  RETURNING trial_id;
  ```
  Exactly **1** thread wins `trial_id`; the other **15** receive `0` rows and skip (`0` compute wasted). Trigger-locked `cumulative_unique_trials_n` (`trg_prevent_counter_decrement`) increments by `+1` **exactly once** upon terminal completion (`IN_FLIGHT -> PASSED | FAILED`); stale lease takeovers bump `attempt_count` without double-counting `global_n`.
- **Safety Invariant & Proof:** Across 16 threads, `evaluations == 1` and `delta(global_n) == 1`.

#### `RACE-11` — Live C09 Order vs Concurrent C18 Certificate Revocation or Expiry Mid-Session
- **Race Window:** Strategy X holds an open short option while its 283-byte Ed25519 `PromotionCert` expires or is revoked mid-session via `tf.certs.updated` (`rev_epoch++`), simultaneously with a new `Opening` signal and a protective `RiskReducing` stop-loss exit.
- **Naive Failure:** Either stale cache permits post-revocation `Opening` orders, OR a blanket block traps the open short option by rejecting its stop-loss exit.
- **Exact TrueFill Protocol ([C18](../components/C18_lifecycle_broker_approval_gates.md), [C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md), [C09](../components/C09_unified_deterministic_kernel.md)):** Revocation increments `tf:c18:rev_epoch` and pushes `KernelEvent::CertPolicyUpdate` at priority `3` (strictly ahead of `TickL5` priority `6`). Stage 10a (`< 200 ns`) returns `HardBlock` for `OrderIntent::Opening | ScaleIn` whenever revoked, expired, or hash-drifted, while returning **`AllowRiskReducingOnly`** for `OrderIntent::RiskReducing | EmergencyFlatten` so stops and `DRAIN_ONLY` exits execute cleanly.
- **Safety Invariant & Proof:** `0` post-revocation/tampered `Opening` orders; `100%` of `RiskReducing` exits honored ([C20 Drill 07](../components/C20_chaos_verification_harness.md)).

#### `RACE-12` — Zero-Overlap Broker Migration Race (`OldBroker` Drain vs `NewBroker` Ramp)
- **Race Window:** Operator migrates Strategy X from `Zerodha(2)` (`₹8L` live exposure) to `Dhan(1)` under a C16 global cap `C_global = ₹10L`.
- **Naive Failure:** Both brokers allocate up to `₹10L` simultaneously, briefly doubling exposure to `₹20L` (`2× C_global`).
- **Exact TrueFill Protocol ([C18](../components/C18_lifecycle_broker_approval_gates.md), [C16](../components/C16_user_constraints_policy_engine.md)):** Zero-Overlap Migration mints `(X, Broker_New)` with `dynamic_capital_cap_paise = 0` and simultaneously switches `(X, Broker_Old)` to `DRAIN_ONLY` (`0` new entries). Only as verified exits on `Broker_Old` release capital delta `dC` does C18 atomically unlock `dC` on `Broker_New` (`tf.certs.updated` `MIGRATION_HEADROOM`), strictly upholding:
  $$\text{used\_capital}(\text{Broker\_Old}) + \text{dynamic\_cap}(\text{Broker\_New}) \;\le\; C_{\text{global}}$$
  Full certified cap unlocks on `Broker_New` only after live C01 positions verify `open_qty(Broker_Old) == 0` and `Broker_Old`'s cert is revoked.
- **Safety Invariant & Proof:** Combined live exposure never exceeds `C_global` by even `1 paisa`.

#### `RACE-13` — Live ML `5 ms` Timeout Racing With Late HTTP Response
- **Race Window:** Live C09 sends `RequestMlInference(req_id = 88)` to remote `services/ml-service` (Metal GPU) with `kernel.ml.live_timeout_us = 5_000`. The shell times out at `5.0 ms`; the delayed HTTP response arrives at `12.0 ms`.
- **Naive Failure:** Late reply triggers a second order or makes offline WAL replay diverge from live behavior.
- **Exact TrueFill Protocol ([C09 `FR-C09-07`](../components/C09_unified_deterministic_kernel.md), [C05](../components/C05_strategy_ml_runtime_management.md)):** At `5_000 µs`, the outer Tokio shell appends `KernelEvent::Timer(TimerEvent::MlTimeout { req_id: 88 })` into the binary `TFWL` WAL before pushing it into `inbound_events`. Inside `step()`, C09 removes `req_id = 88` from `state.pending_ml` and executes the safe base C04 fallback rule. When the `12 ms` reply arrives, `req_id = 88` is gone from `state.pending_ml` and is deterministically dropped.
- **Safety Invariant & Proof:** `0` duplicate intents; offline WAL replay yields `100%` identical `state_hash` and fallback decision.

---

### 2.5 Scheduling, Timezone, Infrastructure & Crash Continuity Races (`RACE-14` – `RACE-18`)

#### `RACE-14` — Overnight C17 Lane 3 Preemption (`08:40`/`08:45 IST`) vs Mid-Write Parquet / Checkpoint
- **Race Window:** `research-worker` is halfway through writing a `128 MiB` Parquet file or Stage 3 checkpoint when C17's `08:40 IST` soft-stop or C11's `08:45 IST` hard preemption fires (`30 s` grace -> `SIGTERM` -> `10 s` -> `SIGKILL`).
- **Naive Failure:** `SIGKILL` leaves partial unreadable Parquet files in Silver/Gold that break DataFusion scans.
- **Exact TrueFill Protocol ([C11](../components/C11_resumable_job_workflow_engine.md), [C13](../components/C13_medallion_data_pipeline.md), [C17](../components/C17_autonomous_alpha_loop.md), [C10–C13 Sub-Spec](../components/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md)):** Every Parquet and manifest write reuses **`app_storage::LocalFsBlobStore`** (which already walks **`path.ancestors()`** to the deepest existing ancestor before canonical root-prefix verification, `S8`), then executes atomic staging: write `_staging/<uuid>.parquet.tmp` -> `file.sync_all()` (`fsync`) -> atomic POSIX `rename()` into final Hive path -> `fsync(parent_dir)` -> Postgres `lakehouse_partitions` commit. External read-only updater HTTP clients run through **`app_pools::HttpClientPool`** (`http://egress:3128`) + **`app_pools::validate_external_url_with_proxy`**, acquire probe slots via **`app_resilience::CircuitBreaker::allow_guard()`** (**`CircuitProbeGuard`** with cooldown expiry so cancelled Half-Open probes never deadlock), retry/trip on HTTP **`408`/`429`** (`Retry-After`), and validate resolved IPs at dial time via a custom **`reqwest::dns::Resolve`** (`S8`). At `08:40 IST`, C17 stops queuing new trials, flushes its fenced C11 checkpoint, and releases Metal Unified Memory; at `08:45 IST`, C11 enforces `30 s` cooperative grace before `SIGTERM`/`SIGKILL`. `PRE-C13-03` sweeps orphan `.tmp` files on startup.
- **Safety Invariant & Proof:** `0` corrupt Parquet files across `SIGKILL` drills (`NFR-C13-05`); `100%` GPU freed before `08:45 IST`.
- **Snapshot-Pin Guard on `02:30 IST` Tier-B / `>90d` Outer-Wing Aging (`ADR-C13-06`):** Before nightly `02:30 IST` compaction ages a partition older than `90d` (`ATM ± 10` → `ATM ± 6` full L5) or `180d` (`ZSTD(19)`), or prunes expired `C14` `90d` losing-trial memo blobs, C13 acquires a read check against active `lakehouse_snapshot_pins` (held by running C04/C02 backtests, C17 campaigns, or open C18 promotion dossier verifications). Any pinned partition is skipped (`DEFERRED_PIN_HELD`) and retried the following night — guaranteeing zero `ENOENT` mid-read failures or broken snapshot Merkle roots (total race catalog: `24` races `RACE-01..RACE-24`).

#### `RACE-15` — Midnight / IST Session Boundary & US-DST MCX Shift During Open Positions
- **Race Window:** MCX commodities trade until `23:30 IST` (US EDT, UTC-4) or `23:55 IST` (US EST, UTC-5), straddling UTC midnight (`18:30 UTC`) and shifting close time by `25 minutes` twice per year on US DST Sundays; Indian FY boundaries switch strictly at `23:59:59 IST` on `31 Mar`.
- **Naive Failure:** UTC date truncation splits one MCX session across two dates; hardcoded `23:30 IST` fires premature MIS unwinds during winter EST.
- **Exact TrueFill Protocol ([C10 `FR-C10-01`](../components/C10_bitemporal_market_rules_ledger.md), [C21 `PRE-C21-05`](../components/C21_indian_itr_tax_accounting.md)):** Internal clocks are strictly UTC nanoseconds (`i64`). C10's immutable `ArcSwap<RulesSnapshot>` (`arc-swap 1.9.5`) evaluates `jiff 1.1.1` (behind `tf-core::time`, replacing `chrono-tz 0.10` / solving `RUSTSEC-2026-0543` while keeping `app-*` on `chrono 0.4`) `America/New_York` UTC offset dynamically at `17:00 IST` (`-14_400 s` => `23:30 IST`; `-18_000 s` => `23:55 IST`) to drive exact MIS warnings (`close - 25m`) and cutoffs (`close - 15m`). C21 maps every live fill strictly through `Asia/Kolkata` (`+19_800 s`) for Indian FY assignment.
- **Safety Invariant & Proof:** `100%` second-exact schedule accuracy across `2020–2030` NSE/BSE/MCX and US-DST transition fixtures.

#### `RACE-16` — PostgreSQL 60-Second Outage During Live Market vs C08 Ledger & C12 P0 Alerts
- **Race Window:** PostgreSQL 17 pauses or stalls for `60 s` during live trading while `1,000 ticks/sec` and `20` live fills occur.
- **Naive Failure:** Synchronous DB writes freeze order dispatch; DB-queued `P0` alerts fail to page the operator; UI policy edits partially apply without DB durability.
- **Exact TrueFill Protocol ([C08](../components/C08_decision_ledger_post_exit_rl.md), [C09](../components/C09_unified_deterministic_kernel.md), [C12](../components/C12_notification_alerting_engine.md), [C16](../components/C16_user_constraints_policy_engine.md)):** `C09` isolates `outbound_exec` (`4_096` slots) completely from `outbound_persist` (`32_768` slots) so live dispatch stays `< 10 µs`. `C08` carries each owned **`jetstream::Message`** inside **`WritePool<PendingEvent>`** (`S7`) so messages are **ACKed strictly after PostgreSQL/Parquet commit** and **NAKed on failure** — during an outage, `100%` of `taken = true` trades spill losslessly to local NVMe spill WAL / remain un-ACKed in NATS `tf.ledger.events` and replay idempotently (`ON CONFLICT (decision_id) DO NOTHING`) within `< 10 s` of DB recovery. `C12` delivers `P0` `INFRA_POSTGRES_DOWN` via its **in-memory direct-fire bypass (`< 2 s`)** without touching Postgres. `C16` rejects policy edits fail-closed (`HTTP 503`).
- **Safety Invariant & Proof:** `0` dropped orders, `0` lost `taken = true` trades, `0` duplicates post-recovery, `P0` delivered `< 2 s`. Verified by [C20 Drill 10](../components/C20_chaos_verification_harness.md).

#### `RACE-17` — `kill -9` Crash Mid-`TFWL` WAL Frame Write
- **Race Window:** `trading-engine` suffers `kill -9` or power loss halfway through writing a `TFWL` binary WAL frame on NVMe while `5` orders are active.
- **Naive Failure:** Corrupt trailing bytes abort startup recovery, or silent skipping hides missed fills and desynchronizes local positions from brokers.
- **Exact TrueFill Protocol ([C09 `FR-C09-05`, Section 7.3–7.4](../components/C09_unified_deterministic_kernel.md), [C09 Sub-Spec](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)):** Every `TFWL` frame stores `magic = b"TFWL"`, `frame_len <= 16 MiB`, and hardware Castagnoli `crc32c`. On boot, `wal.rs` cleanly truncates an incomplete trailing EOF frame (`wal_truncated_bytes` recorded in `kernel_reconciliation_runs`), halts in `HaltedMismatch` on any mid-file CRC error (recovering from NATS JetStream mirror), restores checkpoint + WAL (`< 3.0 s`), and runs mandatory **C01 REST broker reconciliation** (`order_book`, `trade_book`, `positions`). Any orphan order or position mismatch halts in `HaltedMismatch` + C19 `HALT_NEW_ENTRIES` + `P0` alert.
- **Safety Invariant & Proof:** `< 3.0 s` recovery, `100%` bit-exact BLAKE3 `state_hash`, `0` silent corruption. Verified by [C20 Drill 06](../components/C20_chaos_verification_harness.md).

#### `RACE-18` — Cross-Broker Same-Day EQ Sell Before Legacy Buy CSV Import in C21 FIFO
- **Race Window:** Operator sells `120` shares of `NSE:INFY` (`INE009A01021`) on `Dhan(1)` bought earlier on `Zerodha(2)` prior to TrueFill installation, before importing legacy buy holdings.
- **Naive Failure:** Tax engine fabricates `₹0` acquisition cost (overpaying tax) or seals a defective FY ITR pack.
- **Exact TrueFill Protocol ([C21 `PRE-C21-03`, `FR-C21-08`](../components/C21_indian_itr_tax_accounting.md), [C21 Sub-Spec](../components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)):** Cross-broker `(pan_entity_id, isin)` FIFO checks `sell_qty <= sum(open_lots.remaining_qty)`. On underflow, C21 aborts cost estimation, inserts a blocking `MISSING_OPENING_LOT` row into `tax_recon_diffs`, and enforces `c21.fy_lock.require_zero_unresolved_diffs = true` so `POST /api/v1/tax/fy/{fy}/lock` returns **`HTTP 409 Conflict`** until the operator imports the missing lot (buy date, qty, cost, and Jan 31, 2018 FMV if pre-2018).
- **Safety Invariant & Proof:** `0` fabricated `₹0` cost bases; `0` defective FY packs sealed.

```mermaid
sequenceDiagram
  autonumber
  participant W1 as C11 Worker A / C14 Thread 1..16
  participant PG as PostgreSQL 17 (Fenced / Unique)
  participant WAL as C09 TFWL WAL (NVMe + JS)
  participant ENG as Rebooted trading-engine
  participant C01 as C01 Broker REST

  rect rgb(220, 252, 231)
    Note over W1,PG: RACE-09 & RACE-10: Fenced C11 lease_token & Atomic C14 ON CONFLICT
    W1->>PG: Worker A (stale lease_token=7): UPDATE jobs ... WHERE lease_token=7
    PG-->>W1: 0 rows returned! (Worker B owns lease_token=8) -> Worker A aborts cleanly
    W1->>PG: 16 C14 threads race: INSERT registry_trials ... ON CONFLICT (fingerprint) DO NOTHING
    PG-->>W1: Exactly 1 thread wins 30m lease -> 15 threads skip (0 GPU waste, +1 global_n once)
  end

  rect rgb(219, 234, 254)
    Note over WAL,C01: RACE-17: kill -9 Mid-TFWL Frame -> CRC32C Truncate -> C01 Recon (<3s)
    Note over WAL: Crash leaves partial bytes at EOF of segment_today.tfwl
    ENG->>ENG: Boot with fail_closed_boot_lock=1 -> Check C19 9-Cell Quorum
    ENG->>WAL: Load latest checkpoint (verify kernel_version) + scan TFWL frames
    WAL-->>ENG: Truncate half-written EOF frame cleanly (record wal_truncated_bytes); verify BLAKE3 hash
    ENG->>C01: Mandatory REST GET /order_book + /trade_book + /positions
    alt Exact Match (0 orphans, 0 pos diff) AND Quorum CLEAR
      C01-->>ENG: Clean Recon -> Ready (<3.0s total recovery)
    else Any Orphan Order OR Position Diff OR Quorum Killed
      C01-->>ENG: Mismatch -> HaltedMismatch / KILLED_FAIL_CLOSED + C12 P0 (2-Step TOTP Re-Arm)
    end
  end
```

---

### 2.6 Single-Host Session Lock & C22 Screener Races (`RACE-19` – `RACE-20`)

#### `RACE-19` — Single-Host Accidental Stale-Session Collision (`host_session_locks` + Broker Active-Session Check)
- **Race Window:** After an unclean shutdown, OS restart, or offline portable machine switch (`tf-cli portable export` -> USB-C `/Volumes/TrueFillVault` -> `tf-cli portable import` on a new Mac or unknown Linux cloud VM), either a leftover local daemon holds a stale session lock or the old offline machine is mistakenly booted while the new host holds an active broker login. (No peer-to-peer LAN/Tailscale cluster exists.)
- **Naive Failure:** A second local process or stale un-drained host reconnects to `Dhan`, `Zerodha`, or `Fyers` WebSockets with cached tokens — kicking off the live session or issuing competing orders against the same account.
- **Exact TrueFill Protocol (`C22` / `SUB-C22`, `C19`, `ARCH-13`, `m0021_tf_c22_screener_and_host_runtime.rs`):** PostgreSQL `host_session_locks` (`CHECK (lock_id = 1)`) stores a single-row monotonic `lock_epoch: BIGINT`, `host_fingerprint_hash`, `lock_state` (`ACTIVE | EXPORTING | RELEASED`), `last_wal_seq`, `last_wal_blake3`, `heartbeat_at`, and `expires_at`. On boot, wake-from-sleep, portable import, and pre-flight dispatch (`ARCH-13`), the engine verifies BOTH: (1) local `host_session_locks` ownership matches `(self.host_fingerprint_hash, self.lock_epoch)` with `expires_at > now()`, and (2) an active-session probe against each segment-locked broker (`Dhan = 1` F&O, `Zerodha = 2` EQ, `Fyers = 3` MCX) confirms no unexpected conflicting session owns the account (and `LiveBrokerAccountState` is fresh — aging **`> 30 s`** fails closed with **`BlockReason::StaleBrokerCapital`** + C12 `P0` `STALE_BROKER_CAPITAL` while still allowing `RiskReducing`/`EmergencyFlatten`). Any lock mismatch immediately flips POSIX SHM `/tf_kill_watchdog_v1` to **`KILLED_FAIL_CLOSED: STALE_HOST_SESSION_LOCK`**, drops cached broker tokens without placing or cancelling orders, and emits a `C12 P0` alert (`STALE_HOST_SESSION_LOCK`).
- **Safety Invariant & Proof:** At most **`1`** live engine instance ever binds a broker session on the host; stale un-drained or duplicate launches halt fail-closed cleanly, and `> 30 s` stale capital blocks opening orders (`D13`).

```mermaid
sequenceDiagram
  autonumber
  participant OLD as "Stale Process / Un-Drained Host"
  participant PG as PostgreSQL host_session_locks
  participant NEW as "Active Host (Current Host, lock_epoch=42)"
  participant BR as "3 Segment-Locked Brokers (C01)"
  participant SHM as Local SHM /tf_kill_watchdog_v1

  NEW->>PG: Acquire host_session_locks (lock_epoch=42, host_fingerprint_hash, lock_state='ACTIVE')
  NEW->>BR: Broker active-session check PASS -> Connect Dhan/Zerodha/Fyers
  Note over OLD: Stale local restart or forgotten old machine boots!
  OLD->>PG: Pre-flight guard (ARCH-13): lock free OR matches self?
  PG-->>OLD: MISMATCH! Live owner="NEW", lock_epoch=42
  OLD->>SHM: Flip KILLED_FAIL_CLOSED: STALE_HOST_SESSION_LOCK (<10ns)
  OLD--xBR: Drop cached broker tokens (0 orders placed, 0 cancels sent!)
  OLD->>NEW: Emit C12 P0 Alert (STALE_HOST_SESSION_LOCK)
```

#### `RACE-20` — C22 Screener Demotion While Active Position, Cert, Paper Shadow, or Single-Symbol Lock Exists
- **Race Window:** Sunday or intraday `C22` screener run scores an option underlying or cash symbol below the Tier-A (`12`) / Tier-B (`30`) liquidity threshold and proposes dropping it from `ActiveUniverseSnapshot` — at the exact moment an open live position, signed C18 `PromotionCert`, active C17 `PAPER_SHADOW` slot, or **`MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05)`** execution lock depends on its live L5 feed for stops, delta hedging, or shadow verification.
- **Naive Failure:** Immediately unsubscribing the symbol blinds C07 stop-losses, C03 `LiveBrokerAccountState` margin updates, and C19 `FLATTEN_ALL`, trapping live risk without live quotes.
- **Exact TrueFill Protocol (`C22` / `SUB-C22`, `C01`, `C03`, `C17`, `C18`, `ARCH-13`):** Every `ActiveUniverseSnapshot` transition computes an active-risk & pin check inside `tf-screener` before removing any instrument: if `open_live_qty != 0`, an unrevoked C18 `PromotionCert` references the symbol, a C17 `PAPER_SHADOW` slot holds it, or an operator manual pin exists (alongside C01's `MAX_CANDIDATE_IDEAS_PER_BROKER = 20 (ADR-C16-05)` live lock), `tf-screener` sets **`pinned_reason`** (`OPEN_POSITION | ACTIVE_CERT | PAPER_SHADOW | OPERATOR_PIN`), sets **`pending_demotion = true`** (`PENDING_DEMOTION`), and never drops the feed even on manual `/api/v1/screener/overrides/exclude` (which succeeds without TOTP as a fail-safe exclusion while holding pinned feeds alive). `C01` keeps the L5 feed subscribed strictly until all pins clear (`open_qty == 0` AND cert drained/revoked AND shadow closed AND unpinned), then atomically unsubscribes on the next snapshot transition.
- **Safety Invariant & Proof:** `0` unsubscribed live positions, active C18 certs, C17 shadow slots, or single-symbol-locked underlyings across any screener cycle (`D14`).

> **Note — [C23 Data Analytics](../components/C23_data_analytics_and_readiness.md) Read-Only Manifest Scan & Atomic Backfill Lock (No New Race Added):**
> - **Read-Only Footer Scan:** C23's nightly `02:45 IST` scanner reads only sealed Parquet footers and manifest metadata (skipping `_staging/*.tmp` and deferring around C13 `02:30 IST` Tier-B / `>90d` `ATM ± 6` outer-wing aging locks) — zero writes into Silver/Gold/hot paths and zero contention with `C09`.
> - **Atomic Gap Backfill Lock:** One-click gap backfills acquire Valkey `SET tf:c23:backfill_lock:{gap_id} NX EX 1800` before enqueueing a deduplicated C11 Lane 2 job (returning `409 Conflict` if already queued/running), preventing duplicate concurrent backfills.
> - **Fail-Closed Readiness Reads:** Expired or missing `tf:c23:readiness:{stage}` (`120 s` TTL) evaluates strictly to `BLOCKED` inside `C04`, `C05`, `C17`, and `C18` consumers.

```mermaid
sequenceDiagram
  autonumber
  participant C22 as "C22 Screener (tf-screener)"
  participant RISK as "Risk & Pin Check (C02/C03/C18/C17)"
  participant DB as m0021 active_universe_members
  participant C01 as C01 Broker Feed Subs

  C22->>C22: Score run drops SYMBOL_X below Tier-B cutoff
  C22->>RISK: Query open_live_qty, active certs, PAPER_SHADOW, operator pins
  alt Active Pin Exists (e.g. OPEN_POSITION / ACTIVE_CERT / PAPER_SHADOW)
    RISK-->>C22: PINNED (open_live_qty = 150, cert_id = 88)
    C22->>DB: SET pending_demotion=true, pinned_reason='OPEN_POSITION'
    C22-->>C01: ActiveUniverseSnapshot KEEPS SYMBOL_X subscribed!
    Note over RISK,C01: Stop-losses, RMS SPAN & FLATTEN_ALL retain live L5
    RISK->>C22: Later: position flat (qty=0), cert drained, lock released
    C22->>DB: Clear pin -> DEMOTED
    C22-->>C01: Next snapshot safely unsubscribes SYMBOL_X (0 blind risk)
  else Zero Pins Held
    RISK-->>C22: CLEAR (0 active positions, certs, shadows, or locks)
    C22->>DB: SET status='DEMOTED'
    C22-->>C01: Unsubscribe SYMBOL_X cleanly (frees WS slot & MB/day budget)
  end
```

---

### 2.7 Execution Hardening, Segregated WS Lanes & Closed-Loop RL Races (`RACE-21` – `RACE-24`)

#### `RACE-21` — Exchange-Resident `Disaster SL-L` vs Online Trailing-SL/TP Double-Exit Race
- **Race Window:** A live long/short position is protected by an exchange-resident `Disaster SL-L` (`oms_disaster_sl_links`, `m0023`). During a fast spike, the online Trailing-SL/TP (or C19 `FLATTEN_ALL`) attempts to submit a closing order in the exact same millisecond the exchange triggers the `Disaster SL-L`.
- **Naive Failure:** Both the `Disaster SL-L` and the online exit execute, closing the position twice and accidentally opening a naked opposite position.
- **Exact TrueFill Protocol ([Exec & RL Sub-Spec](../components/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md), `ADR-C02-04`, `m0023`):** Before dispatching any normal exit or `FLATTEN_ALL` slice, `C02` **MUST first transition the linked `oms_disaster_sl_links` row to `CANCEL_PENDING_BEFORE_EXIT`** and send `CancelOrder(sl_broker_order_id)`.
  - If broker returns `CancelAck`: proceed immediately with the collared `MPP` exit order (setting link state `CONFIRMED_DEAD`).
  - If broker reports the `Disaster SL-L` already filled (`FILLED_RACE`) during the cancel round-trip: **immediately abort the online exit** and emit `DISASTER_SL_RACE` into `oms_execution_incident_log` + C12 `P1`.
- **Safety Invariant & Proof:** `0` double-exits and `0` accidental reverse positions across all simulated and live spike tests (`C20 Drill D15`).

#### `RACE-22` — Partial-Fill Resize vs `Disaster SL-L` Modify Ordering Race
- **Race Window:** A multi-lot order fills partially in rapid bursts (`+2`, `+3`, `+2` lots), firing overlapping `MODIFY_SL_L` requests whose HTTP ACKs return out of order (for example qty=`2` ACK arrives *after* qty=`5` ACK).
- **Naive Failure:** Stale ACK or delayed retry overwrites `sl_qty` downward (`7 -> 2`) leaving `5` lots unprotected at the exchange, or upward (`5 -> 7`) risking excess over-close on spike.
- **Exact TrueFill Protocol (`ADR-C02-04`, `m0023`):** Every `oms_disaster_sl_links` row maintains a strictly monotonic per-position **`sl_resize_seq BIGINT`** counter. Only **one** `MODIFY_PENDING` resize may be in flight per link; rapid partial fills coalesce into `expected_qty = abs(confirmed_filled_net_qty)`. Any broker ACK/reject with `ack_seq < current_sl_resize_seq` is dropped idempotently, and steady-state invariant **`sl_qty == abs(live_net_qty)`** is verified continuously by `C01` `20 s` reconciliation.
- **Safety Invariant & Proof:** Zero stale resize regressions; `sl_qty == abs(live_net_qty)` holds after every coalesced burst (`C20 Drill D15`).

#### `RACE-23` — Segregated WS Lane `EXEC_HOT` vs `QUORUM_PEER` Failover Out-of-Order Sequence Race
- **Race Window:** Primary `EXEC_HOT` stalls (`>= 500 ms` silence or TCP RST) and `C01` promotes read-only `QUORUM_PEER` in `< 50 ms`. The peer socket may deliver slightly lagged ticks, or the recovering `EXEC_HOT` socket may flush buffered stale packets ahead of current quotes.
- **Naive Failure:** Regressing `exchange_ts_ns` or replayed stale quotes trigger phantom stop-losses, corrupt bar closes, or oscillate between brokers (`flapping`).
- **Exact TrueFill Protocol ([WS Lanes Sub-Spec](../components/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md), `ADR-C01-05`, `m0023`):** Every instrument maintains `last_accepted_watermark = (exchange_ts_ns, monotonic_lane_epoch, seq_no)`. Failover increments `monotonic_lane_epoch += 1` and logs a `ws_lane_failover_events` row. Any tick (from either peer or recovering primary) with `tick.exchange_ts_ns < last_accepted_watermark.exchange_ts_ns` is **deterministically dropped** (`stale_ticks_dropped += 1`). Fail-back requires `3` consecutive clean ticks advancing strictly past the watermark after a **`30 s` hysteresis cooldown**.
- **Safety Invariant & Proof:** Strictly non-decreasing `exchange_ts_ns` across `< 50 ms` failovers; `0` flapping oscillations (`C20 Drill D17`).

#### `RACE-24` — Offline RL / Backtest-Calibrator Policy Swap Mid-Campaign Reproducibility Race
- **Race Window:** While a `C17` overnight discovery campaign, `C04` backtest sweep, or `C05` `DR-OPE` evaluation is executing, Loop 1 updates `oms_sim_calibration` or Loop 3 attempts to swap an incumbent RL policy / feature pipeline version mid-run.
- **Naive Failure:** First half of a campaign scores under Policy A / Simulator v1 and second half under Policy B / Simulator v2 — invalidating apples-to-apples rankings, breaking BLAKE3 replay hashes, and corrupting `C14` trial comparisons.
- **Exact TrueFill Protocol (`ADR-C05-04`, `ADR-C17-04`, `m0023`):** Every campaign and RL training job pins an immutable **`rl_replay_manifests` row** locking `dataset_snapshot_hash`, `feature_schema_hash` (single shared `crates/tf-strategy/src/features.rs`), source weights (`1.00`/`0.65`/`0.40`), `skipped_fraction_bps >= 500`, and `oms_sim_calibration` version at start. Loop 1 writes run strictly Saturday `06:00 IST` (never mid-session); Loop 3 candidate promotions require `20` trading days of `PAPER_SHADOW` probation + human TOTP cert (`C18`); and `rl_feedback_directives` enforces `CHECK (global_n_after >= global_n_before)` inside PostgreSQL.
- **Safety Invariant & Proof:** `100%` bit-reproducible campaign comparisons; `0` mid-campaign policy swaps; `global_n` strictly non-decreasing (`C20 Drill D18`).

```mermaid
sequenceDiagram
  autonumber
  participant C02 as "C02 OMS / C19 Flatten"
  participant DB as "m0023 oms_disaster_sl_links"
  participant BR as "Broker / Exchange"
  participant AGG as "C01 4-Lane Aggregator"

  rect rgb(255, 228, 230)
    Note over C02,BR: RACE-21: Atomic Cancel-Before-Exit Double-Exit Proof
    C02->>DB: Transition ACTIVE -> CANCEL_PENDING_BEFORE_EXIT
    C02->>BR: CancelOrder(sl_broker_order_id)
    alt Disaster SL-L Already Filled (Race!)
      BR-->>C02: Fill(sl_broker_order_id) / CancelReject(AlreadyFilled)
      C02->>DB: State -> FILLED_RACE + Log oms_execution_incident_log
      C02--xBR: ABORT normal exit! (0 double-exit, 0 reverse pos)
    else Broker Confirms Cancel
      BR-->>C02: CancelAck(sl_broker_order_id)
      C02->>DB: State -> CONFIRMED_DEAD
      C02->>BR: Submit Collared MPP Exit Order
    end
  end

  rect rgb(219, 234, 254)
    Note over AGG,BR: RACE-23: Monotonic Watermark EXEC_HOT -> QUORUM_PEER (<50ms)
    AGG->>AGG: EXEC_HOT silence >= 500ms -> monotonic_lane_epoch += 1
    AGG->>AGG: Promote QUORUM_PEER; drop ticks < watermark_exchange_ns
    Note over AGG: Fail-back requires 3 clean advancing ticks + 30s hysteresis
  end
```

---

### 2.8 Pre-Market `08:45 IST` Risk Plan & Top-20 Conviction Dispatch Races (`RACE-25` – `RACE-26`)

#### `RACE-25` — Pre-Market `08:45 IST` Live Funds Fetch Partial-Failure / Stale Balance Race
- **Race Window:** At `08:45 IST`, `sys.premarket_risk_derive` queries live cash/collateral/margin balances across all `3` segment-locked brokers (`Dhan = 1`, `Zerodha = 2`, `Fyers = 3`). One broker returns HTTP `503` / partial JSON (e.g., cash present, collateral haircut missing), or a cached `T-1` balance leaks while live `09:15 IST` open approaches.
- **Naive Failure:** Deriving `daily_loss_budget_paise` or `max_order_risk_paise` from partial/stale funds over-allocates margin, breaches SEBI 50:50 cash-collateral ratios, or unlocks entries on an unverified broker balance.
- **Exact TrueFill Protocol ([C03/C16 Pre-Market Sub-Spec](../components/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md), `m0024`):** Every broker derives an isolated row in `premarket_broker_risk_plans` (`UNIQUE (trading_date, broker_id, broker_account_id)`). Database check constraint `CHECK (funds_fetch_status = 'OK_FRESH' OR opening_entries_allowed = FALSE)` makes it physically impossible to unlock new `Opening`/`ScaleIn` entries on `PARTIAL_FAILURE` or `STALE_FAIL_CLOSED`. Healthy peer brokers continue independently; the failed broker stays blocked fail-closed until a complete atomic re-fetch succeeds and records a fresh `plan_blake3_hex`.
- **Safety Invariant & Proof:** `0` entries dispatched against partial or `T-1` stale balances (`C20 Drill D19`).

#### `RACE-26` — Concurrent Top-20 Decreasing-Conviction Shared Margin & Rate-Limit Token-Bucket Dispatch Race
- **Race Window:** Multiple signals inside a broker's Top-20 queue (`broker_conviction_rankings`, `rank_position 1..20`) fire simultaneously within the same `150 ms` bar close. Concurrent async tasks read the same `free_margin_paise` and `tokens_remaining` snapshot, allowing rank `#7` or `#12` to consume margin or rate-limit tokens ahead of rank `#1` or causing double-spent margin / Fyers `3`-strike HTTP `429` lockouts.
- **Naive Failure:** Low-conviction setups starve rank `#1` of margin or push broker requests past `orders_per_sec_cap`, tripping `RED_COOLDOWN_LOCK`.
- **Exact TrueFill Protocol ([C03/C16 Pre-Market Sub-Spec](../components/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md), `m0024`, `ARCH-14`):** All candidate `IntradayMisOrder` entries for a broker pass strictly sequentially inside the single-threaded C09 dispatch cycle keyed by `cycle_seq`, sorted strictly by **`conviction_score_bps DESC, rank_position ASC`**. Each accepted candidate atomically deducts `required_margin_paise` from the cycle's remaining `free_margin_paise` AND consumes `1` token from the unified token bucket (`rate_limit_audit_snapshots`, preserving `>= 20%` emergency flatten reserve). Exhaustion marks lower ranks deterministically as `SKIPPED_INSUFFICIENT_MARGIN` or `SKIPPED_RATE_LIMIT` without blocking higher ranks or close-only exits.
- **Safety Invariant & Proof:** Zero margin double-spend; strict decreasing-conviction priority order; `>= 20%` emergency rate-limit reserve always preserved (`C20 Drill D20`).

### 3.1 Complete Continuity Verification Matrix (All 6 Operational Transitions)

| Continuity Scenario | Trigger / Event | Automated Containment & State Preservation | Exact Recovery SLA & Verification Proof | Operator Action / Runbook |
|---|---|---|---|---|
| **1. Startup & Cold Boot** | Workstation reboot, binary upgrade, or `08:30 IST` Pre-Market DAG | Boots strictly with `fail_closed_boot_lock = 1`; verifies `PRE-C19-01..05` (SHM `0600`+`mlock`, live `tf-watchdog`, 9-cell quorum), `host_session_locks` + broker active-session check (`RACE-19`), `LiveBrokerAccountState` freshness (`<= 5 s` pre-order), Envoy static IP (`PRE-C01-03`), OpenBao seal (`PRE-C01-01`), C10 date (`PRE-C01-04`), and C11 `DEGRADED_CONTINUE` per-broker auth DAG. | Clean arming `< 5 s`; `kernel_version` mismatch safely replays day WAL from genesis; [C20 Drill 11](../components/C20_chaos_verification_harness.md) proves `2/3` healthy brokers trade while `1/3` failed broker stays isolated `OFFLINE`. | `0` steps on green `09:00 IST` C12 card; if `KILLED_FAIL_CLOSED`, run `truefill kill status` + 2-step TOTP re-arm. |
| **2. Mid-Day Crash (`kill -9` / `SIGSTOP` / Power Loss)** | Process crash, hang, or sudden host power loss during open market | Standalone `tf-watchdog` catches missed `CLOCK_MONOTONIC` heartbeat (`> 3,000 ms`) or `ESRCH` (absent `SHUTDOWN_CLEAN = 3`), sets `watchdog_tripped`, cancels open broker orders via C01 REST (`< 5 s`), and fires C12 `P0`. Restart truncates partial EOF `TFWL` frame, replays WAL, restores C16 cool-offs, and reconciles C01 REST. | Watchdog cancel `< 5.0 s`; checkpoint + WAL + recon `< 3.0 s`; `100%` identical BLAKE3 `state_hash`; boots strictly `KILLED_FAIL_CLOSED` ([C20 Drill 06](../components/C20_chaos_verification_harness.md)). | Inspect `kernel_reconciliation_runs`, verify broker positions, run `truefill kill rearm --scope global --totp <6d> --reason "<note>"`. |
| **3. Broker Outage & Partial Failure** | Single-broker WS drop, HTTP `500` during flatten, or all-3-broker blackout | Single-broker drop isolates that segment cleanly while bounding Tier-2 short legs (`RACE-04`, Drill 01). HTTP `500` during `FLATTEN_ALL` triggers live position re-check + 4-stage step-limit fallback + `30 s` P0 escalation (Drill 02). All-3-broker silence `> 15 s` trips C19 kill + C12 `P0`, backfilling `BACKFILL_SYNTH` on restore (Drill 08). | `0` naked short excess; `0` accidental reversals; `0` orders sent during blackout; mid-morning C11 Lane 1 re-auth brings recovered broker `ONLINE` with `0` restart of `trading-engine` (Drill 11). | Watch `C12` P0/P1 alerts; intervene manually on broker portal only if broker outage persists beyond `12` flatten retries. |
| **4. Network / ISP Cut & Tailnet Disconnect** | Local broadband drop, browser tab freeze, or `api-gateway` (`:3000`) OOM | `UI` (`:8080` nginx) Sticky Safety Header mounts above 3-tier `ErrorBoundary` (`3 s` stale banner + raw HTML `/oob-kill/trip` button). Local CLI (`truefill kill`) writes POSIX SHM directly + dials `127.0.0.1:9199/oob-kill/trip` (`< 5 ms`). `15 s` total feed loss auto-trips C19 locally; `RFC-C19-01` external cloud heartbeat detects full host blackout. For moving machines, use offline `tf-cli portable export/import` (zero peer networking). | Local OOB trip `< 50 ms` (`< 5 ms` SHM); Telegram `/kill` `< 500 ms`; C12 P0 multi-channel failover (`Telegram -> ntfy/Email/PWA`) `< 5 s`. | Use mobile Telegram `/kill GLOBAL FLATTEN` or broker mobile app if home ISP is severed. See [Solo-Ops Runbook](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md). |
| **5. Day-Rollover & Midnight / US-DST Transition** | `15:30 IST` NSE close -> `23:30`/`23:55 IST` MCX close -> overnight C17 -> `08:30 IST` DAG | `15:15 IST` NSE MIS cutoff & dynamic US-DST MCX MIS cutoff (`close - 15m`) flatten intraday legs (`RACE-15`). Graceful restart writes `SHUTDOWN_CLEAN = 3` and seals `TFWL` WAL. C11 Lane 2 runs `DQ-07` backfill, `ZSTD(9)` Parquet compaction, Gold PIT build, C08 counterfactuals, C21 nightly sync, and `02:00 IST` `rclone crypt` backup. C17 preempts at `08:40`/`08:45 IST` (`RACE-14`). | `100%` US-DST accuracy (`2020–2030`); `0` corrupt Parquet files; `0 µs` live P-core jitter at `09:00 IST`; `09:00` & `15:45 IST` C12 cards delivered automatically. | Review `09:00` / `15:45` C12 cards and approve/reject any `PENDING_GATE` C18 Promotion Dossiers. |
| **6. Financial Year (`31 Mar -> 01 Apr IST`) Rollover** | Indian FY boundary, corporate actions, Advance Tax quarters, and CA ITR sealing | C21 assigns FY strictly in `Asia/Kolkata` (`+19_800 s`), carries cross-broker `(PAN, ISIN)` FIFO open lots across `31 Mar -> 01 Apr`, enforces `CHECK (mode = 'LIVE')` & `CHECK (is_virtual_netting = FALSE)` (`SQLSTATE 23514`, Drill 12), and blocks FY lock on any `MISSING_OPENING_LOT` or `> ₹1.00` diff (`RACE-18`). | `100,000`-fill FY recompute `< 2,000 ms`; signed 8-file `app-io` CA ZIP pack exported `< 2 s` with SHA-256 manifest + immutable `app-audit` lock. | Upload broker contract-note CSVs, resolve any `> ₹1` / `MISSING_OPENING_LOT` diffs, seal FY via TOTP. |

### 3.2 Emergency Solo-Operator CLI Verification Commands
```bash
# 1. Inspect live SHM kill latch, watchdog heartbeat age, and working order count (zero DB/NATS dep)
curl -sf -H "Authorization: Bearer $TF_C19_OOB_TOKEN" http://127.0.0.1:9199/oob-kill/status

# 2. Instant zero-TOTP triple-path global emergency flatten via bins/tf-cli (installed as `truefill`: SHM + OOB HTTP + Quorum)
truefill kill --scope global --mode flatten --reason "Emergency operator flatten"

# 3. Verify bit-exact offline replay of today's live TFWL WAL against live BLAKE3 state_hash (bins/tf-cli)
truefill replay verify --mode live --shard 0 --date "$(TZ=Asia/Kolkata date +%F)"

# 4. Run full 20-drill C20 chaos & determinism exam (D01..D20, incl. D15..D20 WS lanes, Disaster SL-L, OTR/slippage, RL OPE, MIS/Top-20 & CAS) before live release
cargo run --release --bin tf-chaos-runner -- --seed 20261227 --timeout-secs 240
```

### 3.3 Post-Incident Forensic Continuity SQL Audit Queries
After any mid-day crash, broker outage, or pre-market degraded boot, the operator runs these four read-only PostgreSQL 17 checks before executing a 2-step TOTP re-arm:
```sql
-- 1. Verify zero stuck AMBIGUOUS live orders remaining before re-arm (RACE-01)
SELECT client_order_id, broker_tag, broker_id, state, qty, filled_qty, updated_ts_ns
FROM oms_orders
WHERE mode = 'LIVE' AND state IN ('AMBIGUOUS', 'SUBMITTED')
ORDER BY updated_ts_ns DESC;

-- 2. Inspect latest crash-recovery WAL truncation & broker reconciliation diff (RACE-17)
SELECT recon_id, shard_id, recovered_seq_id, wal_truncated_bytes,
       orphan_orders_cnt, ghost_orders_cnt, pos_mismatch_cnt, outcome
FROM kernel_reconciliation_runs
ORDER BY boot_ts_ns DESC LIMIT 5;

-- 3. Audit active C19 kill switch latches & watchdog/auto-breaker history (RACE-05..08)
SELECT scope_key, mode, latch_epoch, trigger_channel, reason, updated_at_ns
FROM kill_switch_state
WHERE mode > 0
ORDER BY updated_at_ns DESC;

-- 4. Check C11 DLQ, unresolved C21 FY tax blockers & single-host session lock (RACE-09, RACE-18, RACE-19)
SELECT host_fingerprint_hash, lock_epoch, lock_state, heartbeat_at, expires_at
FROM host_session_locks;

SELECT job_kind, lane, attempts_made, failure_reason, quarantined_at
FROM job_dlq
WHERE replayed_at IS NULL
ORDER BY quarantined_at DESC LIMIT 10;

SELECT pan_entity_id, fy_label, isin, diff_code, diff_paise, status
FROM tax_recon_diffs
WHERE status <> 'RESOLVED'
ORDER BY created_at DESC;
```

---

## 4. Cross-Cutting Traversal

- **Previous Cross-Cutting Pillar:** [Performance Modeling & Data Integrity Engineering](PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md)
- **Sibling Pillars:** [Coding Practices & Repo Structure](CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Solo Profitability PRD](PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology Registry](NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration Guide](SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem & Feasibility](RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Database & Schema Design](DATABASE_AND_SCHEMA_DESIGN.md) | [API Design & Contracts](API_DESIGN_AND_CONTRACTS.md) | [Async Eventing & Jobs](ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [Solo-Ops Runbook & Disaster Recovery](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Public Libraries (`LIB-00..04`):** [Libraries Registry (LIB-00)](libraries/README.md) ([LIB-01 Lakehouse & Apple Silicon](libraries/LIB_01_lakehouse_compute_and_apple_silicon.md) · [LIB-02 ML & Quant Math](libraries/LIB_02_ml_statistics_and_quant_math.md) · [LIB-03 Brokers, Wire & Security](libraries/LIB_03_brokers_wire_security_and_formats.md) · [LIB-04 Scaffold, UI & Ops](libraries/LIB_04_scaffold_runtime_ui_and_ops.md))
- **Master Navigation:** [README.md](../README.md) | [ARCHITECTURE.md](../ARCHITECTURE.md) | [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | [GLOSSARY.md](../GLOSSARY.md) | [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Key Connected Specs:** [C01 Brokers](../components/C01_broker_gateway_market_data.md) | [C02 OMS](../components/C02_oms_l5_simulator.md) | [C05 ML](../components/C05_strategy_ml_runtime_management.md) | [C08 Ledger](../components/C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](../components/C09_unified_deterministic_kernel.md) | [C10 Rules](../components/C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](../components/C11_resumable_job_workflow_engine.md) | [C12 Alerts](../components/C12_notification_alerting_engine.md) | [C13 Lakehouse](../components/C13_medallion_data_pipeline.md) | [C14 Registry](../components/C14_permutation_search_registry.md) | [C16 Constraints](../components/C16_user_constraints_policy_engine.md) | [C17 AutoFactory](../components/C17_autonomous_alpha_loop.md) | [C18 Gates](../components/C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](../components/C19_failsafe_kill_switch.md) | [C20 Chaos](../components/C20_chaos_verification_harness.md) | [C21 Tax](../components/C21_indian_itr_tax_accounting.md) | [UI Cockpit](../components/UI_operator_command_center.md)
- **Implementation Plan & Bead Ledger:** [Implementation Plan](../implementation_plan/README.md) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Recursive Component Sub-Specs:** [C01 Wire & Black-76](../components/subspecs/C01_broker_wire_protocols_and_black76_math.md) | [C02 OMS FSM & STP](../components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) | [C03 SPAN & Charges](../components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md) | [C04 Causal & Gauntlet](../components/subspecs/C04_causal_features_ir_and_gauntlet_math.md) | [C05/C06/C07 ML, Regime & PosMgmt](../components/subspecs/C05_C06_C07_ml_regime_position_math.md) | [C08/C14/C17 Ledger, Registry & AutoFactory](../components/subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) | [C09 TFWL WAL & Replay](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) | [C10/C11/C12/C13 Rules, Jobs, Alerts & Lakehouse](../components/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [C15/C20 Apple Silicon & Chaos](../components/subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) | [C18/C19 Crypto & Flatten](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) | [C21 FIFO, 112A & CA Pack](../components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)
