# TrueFill — Cross-Cutting Pillar: Async Eventing, Jobs & Automated External Updaters

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md) | [Libraries (LIB-00..04)](libraries/README.md) | [Solo-Ops Runbook](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](DATABASE_AND_SCHEMA_DESIGN.md) | [API & Contracts](API_DESIGN_AND_CONTRACTS.md)

---

## 1. Plain-English Purpose & Zero-Babysitting Philosophy

An autonomous single-user trading system fails in Indian markets if the operator must wake up early every morning to download broker instrument masters, fetch NSE/BSE/MCX Bhavcopies, pull NCL SPAN `.spn` files, check the F&O MWPL ban list, or manually pause overnight research before the `09:15 IST` opening bell. Equally, if a slow WebSocket UI tab, a Parquet compaction job, or an NSE HTTP `403` rate-limit hiccup stalls live order execution, profits evaporate instantly.

This cross-cutting pillar defines TrueFill's complete **event streaming backbone (NATS 2.15 Core + JetStream via `async-nats 0.53`)**, **crash-resumable job & DAG orchestrator ([C11](../components/C11_resumable_job_workflow_engine.md))**, and **18 self-healing automated external data updaters** (`14` core feeds + `4` circular watchers: NSE Circular RSS/JSON, BSE Notice Board, MCX Circular feed, SEBI Derivative/Margin Circular watcher) — engineered across **`106` total `.md` docs / `102` Paper screens (`16` pages, `13` UI views, `93` semantic tokens, `20` shared components) / `3` live brokers (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX; `Sim=255`) / `24` components (`C01..C23 + UI`) / `18` migrations (`m0007..m0024`) / `120` unique tables / `93` ADRs / `58` RFCs / `26` races (`RACE-01..RACE-26`) / `14` `ARCH-*` / `20` C20 Chaos Drills (`D01..D20`) / `370` total beads (`298` atomic `< 5 min` tasks) / `~15 GB/yr` live & `~29 GB` 5-yr bootstrap (`<= 45 GB` cap)** so TrueFill runs 250 Indian trading days a year with zero routine babysitting while isolating live execution from every slow consumer and external failure.

### 1.1 Dual-Plane Event & ACL Isolation Topology
```mermaid
flowchart TB
  subgraph HOT["Plane 1: NATS Core (Zero-Fsync Memory Hot Path, < 1 ms)"]
    TICKS["tf.ticks.l5.{ex}.{und}.{key}\n(256B TickL5, 250k/s Burst)"]
    KILL["tf.kill.latch & tf.alerts.ack\n(Zero-Conflation Priority Bypass)"]
    CTRL["tf.jobs.control.{1|2|3}\ntf.broker.sub.{add|remove}\ntf.compute.telemetry"]
  end

  subgraph JS["Plane 2: NATS 2.15 JetStream (7 Durable Streams)"]
    S1["TF_TICKS_LIVE\nFile | 4h | 8 GiB | DiscardOld"]
    S2["TF_BARS_AND_GREEKS\nFile | 24h | 2 GiB | DiscardOld"]
    S3["TF_BROKER_EVENTS\nFile | 7d | 1 GiB | DiscardNew"]
    S4["TF_KERNEL_WAL\nFile | 30d | 16 GiB | DiscardNew"]
    S5["TF_OMS_LEDGER\nFile | 30d | 16 GiB | DiscardNew"]
    S6["TF_GOVERNANCE_RISK\nFile | 30d | 4 GiB | DiscardNew"]
    S7["TF_JOBS_ALERTS\nFile | 7d | 2 GiB | DiscardNew (P0)"]
  end

  subgraph CONSUMERS["ACL-Isolated Consumers & Slow-Consumer Guards"]
    C09["trading-engine (P-Core)\ntf_live_nats | Unthrottled"]
    BRZ["market-ingestor Bronze Writer\n131_072 Ring -> 80% NVMe Spill WAL"]
    UIW["api-gateway WS Proxy\n150 ms Conflation | 1_024 Drop-Oldest"]
    RES["research-worker (C17 AutoFactory)\ntf_autofactory_nats\nDENIED tf.oms.events.live & tf.governance.cert.sign"]
    EVW["event-worker (C11 Lanes 1-2)\ntf_event_worker_nats | AckExplicit"]
  end

  TICKS --> C09 & BRZ & UIW & S1
  KILL --> C09 & UIW & RES & S6
  CTRL --> EVW & RES & BRZ
  S2 & S3 & S4 & S5 & S6 & S7 --> EVW
  S3 & S6 --> C09
  S6 --> RES

  classDef hot fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef kill fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef js fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef safe fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef auto fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef stor fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class TICKS,C09 hot
  class KILL kill
  class S1,S2,S3,S4,S5,S6,S7 js
  class CTRL,UIW,EVW safe
  class RES auto
  class BRZ stor
```

---

## 2. Complete NATS 2.15 Core & JetStream Architecture (`truefill-nats`)

TrueFill connects to `truefill-nats` using `async-nats 0.53` (`rust-app-scaffold v1.2.3`) with TLS and per-role NKey/JWT credentials stored in OpenBao. All subject names follow the canonical `tf.<domain>.<entity>` namespace defined in [ARCHITECTURE.md](../ARCHITECTURE.md).

### 2.1 Master JetStream Stream Registry (All 7 Streams)

| Stream Name | Exact Subject Filters | Storage / Retention | `max_age` | `max_bytes` | Discard Policy | `duplicate_window` | Consumer Ack Policy (`ack_wait` / `max_deliver` / `max_ack_pending`) |
|---|---|---|---|---|---|---|---|
| **`TF_TICKS_LIVE`** | `tf.ticks.l5.>` | `File` / `Limits` | `4 h` | `8 GiB` | `DiscardOld` | `2 min` | `AckExplicit` (`30 s` / `5` / `8_192`); intraday crash-recovery mirror for Bronze/Silver catch-up (`C09` reads Core NATS directly). |
| **`TF_BARS_AND_GREEKS`** | `tf.bars.>`, `tf.greeks.>` | `File` / `Limits` | `24 h` | `2 GiB` | `DiscardOld` | `2 min` | `AckExplicit` (`30 s` / `5` / `2_048`); feeds C04/C06/C07/UI option-chain and bar consumers. |
| **`TF_BROKER_EVENTS`** | `tf.broker.updates.>`, `tf.broker.health.>` | `File` / `Limits` | `7 d` | `1 GiB` | **`DiscardNew`** | `5 min` | `AckExplicit` (`15 s` / `10` / `1_024`); never drops real broker fills (`P0` alert at `85%` stream fullness per `EC-C13-15`). |
| **`TF_KERNEL_WAL`** | `tf.kernel.wal.>` (`tf.kernel.wal.{mode}.{shard_id}`) | `File` / `Limits` | `30 d` | `16 GiB` | **`DiscardNew`** | `5 min` | `AckExplicit` (`60 s` / `10` / `512`); off-host durable mirror of C09 binary `TFWL` WAL segments ([C09 Sub-Spec](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)) for bit-exact replay and C20 audits. |
| **`TF_OMS_LEDGER`** | `tf.oms.events.>`, `tf.oms.approval.cmd.>`, `tf.oms.webhook.in`, `tf.ledger.events`, `tf.ledger.dlq`, `tf.ledger.tax.live_fills`, `tf.tax.fy_recomputed` | `File` / `Limits` | `30 d` | `16 GiB` | **`DiscardNew`** | `5 min` | `AckExplicit` (`30 s` / `10` / `1_024`); consolidates C02 OMS FSM ([C02 Sub-Spec](../components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md)), C08 ledger (`TF_LEDGER`), and C21 `LIVE`-only tax fill feeds ([C21 Sub-Spec](../components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)) with zero silent loss. |
| **`TF_GOVERNANCE_RISK`** | `tf.rules.>`, `tf.risk.>`, `tf.policy.updated`, `tf.certs.updated`, `tf.kill.latch`, `tf.ml.>`, `tf.regime.>`, `tf.strategy.>`, `tf.registry.events`, `tf.autofactory.events`, `tf.lakehouse.partition.sealed`, `tf.screener.universe_updated`, `tf.analytics.>`, `tf.journal.rollups.updated`, `tf.host.lock_changed`, `tf.brokers.ws_lane.failover`, `tf.oms.incident.recorded`, `tf.rl.policy.changed` | `File` / `Limits` | `30 d` | `4 GiB` | **`DiscardNew`** | `5 min` | `AckExplicit` (`30 s` / `10` / `512`); immutable audit trail of every rule, policy, 283 B Ed25519 cert, kill trip ([C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)), regime shift, C22 universe update, C23 analytics/readiness update, C08 journal rollup refresh, 4-lane WS failover (`RACE-23`), execution incident, RL policy promotion/rollback, host session lock transition, and sealed snapshot. |
| **`TF_JOBS_ALERTS`** | `tf.jobs.events`, `tf.alerts.emit.>`, `tf.alerts.ack` | `File` / `Limits` | `7 d` | `2 GiB` | **`DiscardNew`** (`P0` protected; `P2`/`P3` pruned at `80%`) | `2 min` | `AckExplicit` (`15 s` / `8` / `1_024`); backs C11 (`TF_JOBS`) progress events and C12 durable alert failover (`P0` also direct-fires in `< 2 s`). |

- **Startup Precondition (`PRE-C13-02`):** Every service calls idempotent `jetstream::get_or_create_stream` at boot and verifies `DiscardNew` on `TF_BROKER_EVENTS`, `TF_KERNEL_WAL`, `TF_OMS_LEDGER`, and `TF_GOVERNANCE_RISK`; boot aborts fail-closed if a stream is misconfigured to `DiscardOld`.
- **Stream Utilization Guard:** Prometheus scrapes NATS JetStream `/jsz` every `15 s`; any `DiscardNew` stream exceeding `85%` of `max_bytes` fires a **C12 `P0` alert** immediately so operators can drain stalled consumers long before publish rejection occurs.

#### Canonical `nats-server.conf` JetStream & NKey Role Isolation Snippet
```hcl
jetstream {
  store_dir: "/data/jetstream"
  max_memory_store: 1G
  max_file_store: 60G
}

authorization {
  users = [
    {
      user: "tf_autofactory_nats"
      permissions = {
        publish = {
          allow = [
            "tf.autofactory.events", "tf.strategy.>", "tf.ml.>", "tf.regime.>",
            "tf.registry.events", "tf.compute.telemetry", "tf.jobs.events",
            "tf.alerts.emit.p1", "tf.alerts.emit.p3"
          ]
          deny = [
            "tf.oms.events.live", "tf.oms.live.>", "tf.governance.cert.sign",
            "tf.broker.updates.>", "tf.ledger.tax.live_fills"
          ]
        }
        subscribe = {
          allow = [
            "tf.jobs.control.3", "tf.kill.latch", "tf.compute.telemetry",
            "tf.lakehouse.partition.sealed", "tf.rules.snapshot.updated", "tf.ledger.events"
          ]
        }
      }
    }
  ]
}
```

#### Canonical `async-nats 0.53` Durable Pull Consumer Contract
All durable JetStream consumers (`event-worker`, `C08`, `C12`, `C21`) use **pull-based durable consumers** with explicit acknowledgment (`AckExplicit`) and strict backpressure ceilings so transient Postgres pauses never trigger silent message drops:
- **`max_ack_pending`:** Bounded (`512`–`8_192` per stream table above) to prevent unbounded worker heap growth.
- **`ack_wait` & Heartbeat:** `15 s` (`TF_BROKER_EVENTS`, `TF_JOBS_ALERTS`), `30 s` (`TF_OMS_LEDGER`, `TF_GOVERNANCE_RISK`, `TF_TICKS_LIVE`, `TF_BARS_AND_GREEKS`), `60 s` (`TF_KERNEL_WAL`). Long batch writers invoke `msg.ack_with(AckKind::Progress)` every `10 s`.
- **Poison Message Routing:** When `num_delivered >= max_deliver`, the consumer records the raw payload + failure stack into `tf.ledger.dlq` or PostgreSQL `job_dlq`, acknowledges the JetStream message to unblock the partition, and fires a C12 `P1` alert.
- **ACK-After-Commit via `WritePool<PendingEvent>` (`rust-app-scaffold v1.2.3` S7):** Every batched JetStream sink (PostgreSQL ledger writer, Parquet micro-batcher, tax fill consumer) MUST carry the owned `jetstream::Message` inside **`WritePool<PendingEvent>`** and invoke **`msg.ack().await` strictly *after*** the durable PostgreSQL `COMMIT` or atomic Parquet `_staging/*.tmp -> rename()` succeeds. On any commit/IO error, invoke **`msg.ack_with(AckKind::Nak(None)).await`** so JetStream redelivers deterministically — never pre-ACKing before persistence.

### 2.2 Core NATS Zero-Fsync & Zero-Conflation Subjects
To preserve [C09](../components/C09_unified_deterministic_kernel.md)'s `< 36.21 µs` deterministic dispatch budget and [C19](../components/C19_failsafe_kill_switch.md)'s emergency response SLA, five control/tick channels traverse **NATS Core memory** without waiting for JetStream disk `fsync`:
1. **`tf.ticks.l5.{exchange}.{underlying}.{instrument_key}`:** Delivered directly from `market-ingestor` to `trading-engine` in `< 1 ms` p99 (`pending_msgs_limit = 65_536`, `pending_bytes_limit = 64 MiB`) while asynchronously mirrored into `TF_TICKS_LIVE`.
2. **`tf.kill.latch` (Zero-Conflation Bypass):** Broadcast immediately on Core NATS (with parallel audit capture in `TF_GOVERNANCE_RISK`); `api-gateway` bypasses its `150 ms` WebSocket conflation bucket (`0 ms` delay) so every browser tab locks immediately.
3. **`tf.alerts.ack` (Zero-Conflation Bypass):** Instant cross-device siren silencing across desktop, tablet, and mobile PWA tabs (`0 ms` delay).
4. **`tf.jobs.control.{1|2|3}`:** Sub-10 ms cooperative pause (`PAUSE_LANE`), resume (`RESUME_LANE`), worker wake (`WAKE`), and job cancel (`CANCEL_JOB`) signals from C11/C15/C10.
5. **`tf.broker.sub.{add|remove}` & `tf.compute.telemetry`:** Ephemeral reference-counted external WS proxy subscriptions (`C01`) and Apple Silicon GCD memory-pressure pulses (`C15`).
6. **4-Lane Segregated Broker WS Isolation Subjects (`ADR-C01-05`, `m0023`):**
   - `tf.ticks.lane.exec_hot.{broker}.{ex}.{key}` — `P0` zero-drop (`QOS_CLASS_USER_INTERACTIVE`), active underlying + protective hedges + private order/trade/position updates (incl. FYERS General WS). Never shares lock or queue with bulk/backfill lanes.
   - `tf.ticks.lane.quorum_peer.{broker}.{ex}.{key}` — `P1` read-only failover mirror (`< 50 ms` switchover enforcing `RACE-23` monotonic `(exchange_ts_ns, monotonic_lane_epoch, seq_no)` watermark; `30 s` hysteresis cooldown on fail-back).
   - `tf.ticks.lane.archive_bulk.{broker}.{ex}.{key}` — `P2` `12` Tier-A + `30` Tier-B option chains (incl. Dhan 20-Depth top-5 extraction); sheds FIRST when CPU `> 80%`, RAM `> 80%`, or ring depth `> 75%`.
   - `tf.jobs.hist_backfill.{broker}` — `P3` token-bucketed REST historical backfill enforcing verified per-broker ceilings (**Zerodha `<= 2/s`**, **Dhan `<= 3/s`**, **Fyers `<= 4/s` Standard / `<= 7/s` Prime**). Auto-pauses `< 50 ms` whenever `EXEC_HOT` experiences `>= 2` reconnects within `60 s`.

### 2.3 NATS Server ACL & Multi-Role Isolation Matrix
NATS 2.15 enforces hard publish/subscribe permissions per NKey user so compromised or buggy research/paper code can never inject a live fill, live order, or certificate signing command:

| NATS Principal | Owning Service | Allowed Publish Subjects | Allowed Subscribe Subjects | Explicit Hard Deny Rules |
|---|---|---|---|---|
| `tf_live_nats` | `trading-engine` (`LIVE`), `market-ingestor` | `tf.ticks.l5.>`, `tf.bars.>`, `tf.greeks.>`, `tf.broker.>`, `tf.kernel.wal.live.>`, `tf.oms.events.live`, `tf.risk.>`, `tf.ledger.>`, `tf.alerts.emit.>`, `tf.host.lock_changed` | `tf.ticks.l5.>`, `tf.broker.>`, `tf.rules.>`, `tf.policy.updated`, `tf.certs.updated`, `tf.kill.latch`, `tf.oms.approval.cmd.live`, `tf.oms.webhook.in`, `tf.regime.>`, `tf.ml.>`, `tf.screener.universe_updated`, `tf.host.lock_changed` | Denied `tf.governance.cert.sign`, `tf.autofactory.events`. |
| `tf_paper_nats` | `trading-engine` (`PAPER`) | `tf.kernel.wal.paper.>`, `tf.oms.events.paper`, `tf.ledger.events`, `tf.alerts.emit.p2`, `tf.alerts.emit.p3` | `tf.ticks.l5.>`, `tf.bars.>`, `tf.greeks.>`, `tf.rules.>`, `tf.policy.updated`, `tf.kill.latch`, `tf.oms.approval.cmd.paper`, `tf.regime.>` | **Denied `tf.oms.events.live`, `tf.oms.live.>`, `tf.broker.updates.>`, `tf.ledger.tax.live_fills`, `tf.governance.cert.sign`.** |
| **`tf_autofactory_nats`** | `research-worker` ([C17](../components/C17_autonomous_alpha_loop.md), C04, C14), `ml-service` | `tf.autofactory.events`, `tf.strategy.>`, `tf.ml.>`, `tf.regime.>`, `tf.registry.events`, `tf.compute.telemetry`, `tf.jobs.events`, `tf.alerts.emit.p1`, `tf.alerts.emit.p3` | `tf.jobs.control.3`, `tf.kill.latch`, `tf.compute.telemetry`, `tf.lakehouse.partition.sealed`, `tf.rules.snapshot.updated`, `tf.ledger.events` | **Explicitly denied publish on `tf.oms.events.live`, `tf.oms.live.>`, `tf.governance.cert.sign`, `tf.broker.updates.>`, `tf.ledger.tax.live_fills`.** |
| `tf_watchdog_nats` | `bins/tf-watchdog` (`tf-watchdog`, [C19](../components/C19_failsafe_kill_switch.md), [C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)) | `tf.kill.latch`, `tf.alerts.emit.p0` | `tf.kill.latch`, `tf.broker.health.>` | Minimal blast radius; monitors `384 B` (`3 × 128 B` cache lines, `#[repr(C, align(128))]`) `WatchdogShmRegion` (`/tf_kill_watchdog_v1`, `crates/tf-shm`) and issues direct broker cancel via OpenBao read-only session path. |
| `tf_gateway_nats` | `api-gateway` | `tf.oms.approval.cmd.>`, `tf.oms.webhook.in`, `tf.policy.updated`, `tf.certs.updated`, `tf.kill.latch`, `tf.alerts.ack`, `tf.broker.sub.>`, `tf.jobs.control.>` | `tf.>` (read-only conflated proxy + status fan-out) | Denied `tf.ledger.tax.live_fills`, `tf.kernel.wal.>`. |
| `tf_event_worker_nats` | `event-worker` (C11 Lanes 1–2, C08, C10, C12, C13, C21, C22, C23) | `tf.rules.>`, `tf.lakehouse.partition.sealed`, `tf.jobs.>`, `tf.alerts.emit.>`, `tf.ledger.tax.live_fills`, `tf.tax.fy_recomputed`, `tf.screener.universe_updated`, `tf.analytics.>`, `tf.journal.rollups.updated`, `tf.host.lock_changed` | `tf.>` | Denied `tf.oms.live.>`, `tf.governance.cert.sign`. |

### 2.4 Slow-Consumer Conflation & Overflow Protection
1. **Tier 1 Unthrottled Hot Consumers (`C09 trading-engine`, `BronzeWriter`, `SilverMicroBatcher`):** Connected via dedicated subscriptions backed by safe `rtrb 0.3.1` lock-free `128`-byte cache-line SPSC rings (`SpscRing128`; [C09 Sub-Spec](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)). If disk latency fills `BronzeWriter`'s `131_072`-frame ring to **`80%` (`104_857` frames)**, `BronzeWriter` spills frames asynchronously to an append-only NVMe emergency WAL (`_staging/emergency_spill_*.wal`) and fires a **C12 `P0` alert** — never blocking `market-ingestor` or `C09`.
2. **Tier 2 Conflated Consumers (`api-gateway` UI WS Proxy & External `/ws/v1/market-data`):** Maintain per-client conflation maps keyed by `InstrumentKey(u64)` emitting only the newest `TickL5` per `150 ms` (UI default; configurable `50–1_000 ms`) or `100 ms` (external WS proxy) into a bounded `1_024`-frame client queue with drop-oldest eviction. Slow browser tabs drop stale visual frames cleanly and never backpressure NATS or `C09`.

---

## 3. Complete Async Job & DAG Catalog ([C11](../components/C11_resumable_job_workflow_engine.md))

### 3.1 24-Hour Indian Market Cycle & Lane Preemption Timeline
```mermaid
flowchart LR
  M0830["08:30 IST (NSE_OPEN-45m)\nLane 1-2 Pre-Market DAG\nAuth | Masters | SPAN | Ban"] --> M0840["08:40 IST\nC17 AutoFactory\nSoft-Stop Queueing"]
  M0840 --> M0845["08:45 IST (NSE_OPEN-30m)\nC11 Lane 3 Hard Pause\n(30s Grace -> SIGKILL 40s)"]
  M0845 --> M0900["09:00 IST\nC12 Green-Light Card\n+ NSE Pre-Open"]
  M0900 --> LIVE["09:15 - 15:30 IST Live Market\nLane 1 ONLY: 20s Recon,\n15s Margin, 180s Silver Flush,\n14:30 T-1 / 15:00 ITM / 15:10 MIS"]
  LIVE --> M1545["15:45 IST (NSE_CLOSE+15m)\nLane 2 EOD Summary,\nDQ-07 Audit & C21 Tax Sync"]
  M1545 --> M1615["16:15 IST\nLane 2 Exchange Updaters\nBhavcopy | FII-DII | SPAN | Ban"]
  M1615 --> M1645["16:45 IST\nC22 Daily Screener\n(tf.screener.universe_updated)"]
  M1645 --> M1700["17:00 IST\nLane 2 CompactL5Codec v2\nCompaction & Gold Build"]
  M1700 --> M1800["18:00 IST\nLane 2 C08 Post-Exit\n(+5m..Expiry) & RL Pack"]
  M1800 --> M2000["20:00 - 08:40 IST\nLane 3 C17 AutoFactory\n(Auto-Probed AC-Only Guard)"]
  M2000 --> M0005["23:40 / 00:05 IST (MCX_CLOSE+10m)\nUS-DST MCX Post-Close + 02:30 Prune/ZSTD15\n+ usb_vault_crypt & Opt rclone crypt"]

  classDef l1 fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef l2 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef live fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef l3 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f

  class M0840,M0845 warn
  class M0830,M0900,LIVE live
  class M1545,M1615,M1700,M1800,M0005 l2
  class M2000 l3
```

### 3.2 Pre-Market (`08:30 IST`) & EOD/Overnight DAG Dependency Graph
```mermaid
flowchart TB
  subgraph PRE["DAG_PRE_MARKET_READINESS (08:30 IST | NSE_OPEN-45m)"]
    HOL{"C10 Holiday Check\n(Per Exchange)"}
    HOL -->|"Full Holiday"| SKIP["SKIPPED_HOLIDAY\n(C12 P3 Quiet Note)"]
    HOL -->|"Trading Day"| AUTH["C01 3-Broker TOTP/OAuth\n(Lane 1 | DEGRADED_CONTINUE)"]
    HOL -->|"Trading Day"| MAST["C01 Instrument Masters\n(Lane 2 | HARD_BLOCK)"]
    HOL -->|"Trading Day"| SPAN["C03 NCL SPAN .spn\n(Lane 2 | HARD_BLOCK)"]
    HOL -->|"Trading Day"| RULES["C10 Ban / Freeze / CorpAct\n(Lane 2 | HARD_BLOCK)"]
    AUTH & MAST & SPAN & RULES --> MRG["C03 Live Margin &\n50:50 Collateral Sync"]
    MRG --> L3P["Verify Lane 3 Paused\n(08:40 C17 -> 08:45 C11)"]
    L3P --> WARM["C06 Warmup + C09 Hydrate +\nC19 Latch Check -> 09:00 Card"]
  end

  subgraph EOD["EOD & Overnight Pipeline (15:45 - 02:00 IST)"]
    E1["15:45 IST: C12 EOD Card +\nC13 DQ-07 Audit + C21 Tax Sync"] --> E2["16:15 IST: NSE/BSE Bhavcopy,\nFII-DII, SPAN, Next-Day Ban"]
    E2 --> E2B["16:45 IST: C22 Daily Screener\n(Top-20 <=52 Active / 30 Tier-B / Tier-C 1m)"]
    E2B --> E3["17:00 IST: CompactL5Codec v2\nSilver + PIT Gold + Merkle Seal"]
    E3 --> E4["18:00 IST: C08 Post-Exit\n(+5m..Expiry) + RL Parquet Pack"]
    E3 -->|"tf.lakehouse.partition.sealed"| E5["20:00 - 08:40 IST (Lane 3)\nC17 AutoFactory (Auto-Probed AC-Only)"]
    E4 --> E6["01:30 PG + 02:00 usb_vault_crypt\n+ 02:30 Bronze Prune / Tier-B >180d L1 / C14 90d TTL\n+ 03:15 90d PG Offload + Opt crypt"]
  end

  classDef l1 fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef l2 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef l3 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f

  class AUTH,L3P warn
  class MAST,SPAN,RULES,E1,E2,E3,E4,E6 l2
  class MRG,WARM ok
  class E5 l3
  class HOL,SKIP l1
```

### 3.3 Priority Lanes, Fenced Leases & Preemption Rules
- **Lane 1 (`CriticalOps`, `max_workers = 4`, `QOS_CLASS_USER_INITIATED = 0x19`):** Never auto-paused; runs inside `services/event-worker` with `< 250 ms` p99 claim-to-start latency. Handles 3-broker TOTP/OAuth auth and mid-morning re-auth, live `LiveBrokerAccountState` margin sync (`ADR-C03-04`), broker reconciliation, C12 alert failover, and expiry cutoff checks.
- **Lane 2 (`MarketLifecycle`, `max_workers = 6`, `QOS_CLASS_USER_INITIATED = 0x19`):** Session-orchestrated on `services/event-worker`; pauses disk-writing tasks automatically if `tf:lakehouse:disk:free_pct < 15.0%` (resuming at `>= 17.0%`).
- **Lane 3 (`HeavyResearch`, `max_workers = 2`, `QOS_CLASS_UTILITY = 0x11`, memory cap auto-derived from `infra/.env.host-auto`):** Runs on `services/research-worker` (E-cores + tiled `MetalBackend` on Apple Silicon or `CpuSimdBackend` on any unknown Linux cloud VM, capped at `<= 50%` Unified Memory / `Docker RAM = clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`). Automatically preempted via `tf.jobs.control.3` at `08:45 IST` (following C17's `08:40 IST` soft-stop), immediately on `MEMORYPRESSURE_CRITICAL` (`tf.compute.telemetry`), immediately on `< 15.0%` SSD free space, or on any **battery-powered host's AC-only Lane 3 guard** (`host_probe` sets `TF_AC_ONLY_LANE3 = true`).
- **Fenced Lease Token (`lease_token`):** Every `FOR UPDATE SKIP LOCKED` claim increments `lease_token` (`lease_expires_at = NOW() + 90 s`). Every checkpoint commit (`CheckpointCursor::{Backfill, Compaction, BacktestOptSweep, C04Discovery, C05Training, C08PostExit, C17AutoFactory, C21TaxReconcile}`) verifies `WHERE job_id = $1 AND state = 'RUNNING' AND lease_token = $5`. Zero rows updated forces immediate abort, eliminating zombie-worker duplicate writes.
- **Host-Downtime Catch-Up Policy (`catch_up_policy`):** Market-calendar schedules use `COALESCE_LATEST` (default for pre-market, EOD compaction, and nightly backups so a weekend reboot fires once rather than queuing a backlog) or `RUN_EACH` (used for sequential day-by-day historical backfills and corporate-action scans where every trading date must execute in order).

#### 3.3.1 Complete `CheckpointCursor` Schema Registry (All 8 Long-Running Job Types)
| # | `CheckpointCursor` Variant | Owning Component(s) | Exact Persisted Cursor Fields (`checkpoint_json`) | Checkpoint Cadence & Resume Invariant |
|---|---|---|---|---|
| **1** | `Backfill` | [C01](../components/C01_broker_gateway_market_data.md), [C13](../components/C13_medallion_data_pipeline.md) | `schema_version`, `broker`, `instrument`, `last_completed_date`, `last_event_ts_ns`, `rows_written` | Checkpoints every completed trading date or `100_000` ticks; merges idempotently by provenance `1 > 2 > 3 > 4`. |
| **2** | `Compaction` | [C13](../components/C13_medallion_data_pipeline.md) | `schema_version`, `tier` (`Bronze\|Silver\|Gold`), `partition_date`, `last_parquet_file`, `files_compacted`, `bytes_written` | Checkpoints after every atomic `_staging/*.tmp -> rename()` sealed Parquet file; zero corrupt partial files on crash. |
| **3** | `BacktestOptSweep` | [C02](../components/C02_oms_l5_simulator.md) | `schema_version`, `study_id`, `trial_cursor`, `total_trials`, `best_trial_id`, `best_sharpe_1e4` | Checkpoints every `25` completed parameter trials; resumes strictly at `trial_cursor + 1`. |
| **4** | `C04Discovery` | [C04](../components/C04_automated_strategy_discovery.md) ([Sub-Spec](../components/subspecs/C04_causal_features_ir_and_gauntlet_math.md)) | `schema_version`, `campaign_id`, `generation`, `candidate_cursor`, `total_candidates`, `passed_gauntlet`, `global_trial_n_snapshot` | Checkpoints every micro-batch of `32` candidates; re-reads monotonic C14 `global_n` on resume. |
| **5** | `C05Training` | [C05](../components/C05_strategy_ml_runtime_management.md) | `schema_version`, `model_family`, `fold_idx`, `total_folds`, `epoch`, `best_val_brier_1e6`, `temp_weights_path` | Checkpoints after every CPCV fold / training epoch; stores temporary weights under `_staging/ml/`. |
| **6** | `C08PostExit` | [C08](../components/C08_decision_ledger_post_exit_rl.md) | `schema_version`, `last_decision_id`, `horizon_code` (`+5m..EXPIRY`), `processed_decisions`, `total_decisions` | Checkpoints every `200` scored decisions; upserts `post_exit_outcomes (decision_id, horizon)` idempotently. |
| **7** | `C17AutoFactory` | [C17](../components/C17_autonomous_alpha_loop.md) | `schema_version`, `campaign_id`, `stage_num` (`1..7`), `stage_item_cursor`, `survivors_count`, `shadow_promoted_count` | Checkpoints at every stage boundary and micro-batch; cleanly suspends at `08:40`/`08:45 IST` and resumes at `NSE_CLOSE+15m`. |
| **8** | `C21TaxReconcile` | [C21](../components/C21_indian_itr_tax_accounting.md) | `schema_version`, `pan_entity_id`, `fy_label`, `broker`, `last_fill_seq`, `reconciled_paise`, `diff_records_flagged` | Checkpoints per broker batch (`LIVE` & `!is_virtual_netting`); resumes deterministically without double-matching FIFO lots. |

#### 3.3.2 Exact Lane 3 Cooperative Preemption Escalation Protocol
1. **Trigger Events:** `08:40 IST` C17 soft-stop (stops queueing new trials), `08:45 IST` (`NSE_OPEN - 30m`) C11 mandatory Lane 3 pause, `MEMORYPRESSURE_CRITICAL` on `tf.compute.telemetry` ([C15](../components/C15_apple_silicon_compute_engine.md)), or `tf:lakehouse:disk:free_pct < 15.0` ([C13](../components/C13_medallion_data_pipeline.md)).
2. **T+0 s (`PAUSE_LANE` Broadcast):** C11 updates `jobs.pause_requested = TRUE` for all `RUNNING` Lane 3 rows and broadcasts `{"cmd":"PAUSE_LANE"}` on Core NATS `tf.jobs.control.3` (`< 10 ms`).
3. **T+0..30 s (Cooperative Grace):** `research-worker` finishes its current micro-batch (`<= 5 s` typical), flushes its fenced `CheckpointCursor`, releases Metal GPU buffers, transitions `RUNNING -> PAUSED`, and exits idle.
4. **T+30 s -> T+40 s (Hard Escalation):** If any Lane 3 worker still holds a live lease at `+30 s`, the C11 supervisor sends `SIGTERM` (`+30 s`) and hard `SIGKILL` (`+40 s`), revoking the stale `lease_token`, resetting the job to `PAUSED` at its last verified checkpoint, and firing a `P2` alert (escalating to `P0` if live RSS remains at `08:50 IST`).

#### 3.3.3 Atomic `FOR UPDATE SKIP LOCKED` Claim, `app-jobs` Pitfall Guards (S7) & Fenced Checkpoint Contract
TrueFill enforces all four `rust-app-scaffold v1.2.3` **`app-jobs` safety invariants (S7)** across every worker in `event-worker` and `research-worker`:
1. **Explicit Kind Allowlist (`&self.registry.kinds()`):** Always pass `&self.registry.kinds()` into **`JobStore::claim_due`** (`AND job_kind = ANY($5::TEXT[])`) so domain workers never claim, fail, or kill `sys.*` scaffold jobs (or jobs registered exclusively on another service binary).
2. **Cancel Check Inside Terminal Transaction:** In both **`mark_completed`** and **`mark_failed`**, re-read `cancel_requested` via **`SELECT ... FOR UPDATE`** inside the same database transaction `tx` before finalizing status so a concurrent operator cancel is never silently overwritten with `COMPLETED` or `RETRYING`.
3. **Race-Free Lease Heartbeats (`JobStore::touch_lease(id)`):** Background heartbeat tasks MUST call **`JobStore::touch_lease(id)`** (updating only `heartbeat_at` / `lease_expires_at`) rather than rewriting full job rows or `progress_pct`, preventing heartbeat ticks from regressing checkpoint progress written concurrently by the worker loop.
4. **Recurring Schedule Preservation on Stale Recovery:** When the stale-lease reaper recovers a crashed recurring **`interval`/`cron`** job, reset it strictly to **`state = 'QUEUED'`, `attempt = 0`, `run_after = NOW()`** (matching `m0010` DDL names; never leaving it `DEAD`/`FAILED` or exhausting its retry budget permanently across future market days).

```sql
-- 1. Atomic Lane Claim (NVMe guard $2 blocks disk-heavy jobs when free space < 15.0%;
--    $5 = &self.registry.kinds() prevents stealing/killing sys.* or foreign-worker jobs)
WITH candidate AS (
  SELECT job_id FROM jobs
  WHERE lane = ANY($1::SMALLINT[]) AND state IN ('QUEUED', 'RETRYING')
    AND job_kind = ANY($5::TEXT[])
    AND pause_requested = FALSE AND cancel_requested = FALSE AND run_after <= NOW()
    AND ($2::BOOLEAN = FALSE OR requires_nvme_headroom = FALSE)
  ORDER BY lane ASC, run_after ASC, created_at ASC
  FOR UPDATE SKIP LOCKED LIMIT 1
)
UPDATE jobs j
SET state = 'RUNNING', attempt = j.attempt + 1, worker_id = $3,
    lease_token = j.lease_token + 1, heartbeat_at = NOW(),
    lease_expires_at = NOW() + make_interval(secs => $4), updated_at = NOW()
FROM candidate WHERE j.job_id = candidate.job_id
RETURNING j.*;

-- 2. Fenced Checkpoint Commit (0 rows returned => stale zombie lease => immediate abort!)
UPDATE jobs
SET checkpoint_json = $2::JSONB, progress_pct = $3, heartbeat_at = NOW(),
    lease_expires_at = NOW() + INTERVAL '90 seconds', updated_at = NOW()
WHERE job_id = $1 AND state = 'RUNNING' AND lease_token = $4
RETURNING pause_requested, cancel_requested, lease_token;
```

#### 3.3.4 Market-Calendar Cron DSL Grammar (Coupled to [C10](../components/C10_bitemporal_market_rules_ledger.md))
```ebnf
schedule_expr ::= anchor [ ("+" | "-") digits ("m" | "h") ] *( ";" modifier ) ;
anchor        ::= "NSE_OPEN" | "NSE_CLOSE" | "NSE_PRE_OPEN"
                | "BSE_OPEN" | "BSE_CLOSE" | "MCX_OPEN" | "MCX_CLOSE"
                | "FIXED_IST(" HH ":" MM ")" ;
modifier      ::= "TRADING_DAYS_ONLY" | "EXPIRY_DAY_ONLY" | "SKIP_HOLIDAYS"
                | "EXCHANGE=" ("NSE" | "BSE" | "MCX")
                | "CATCHUP=" ("COALESCE_LATEST" | "RUN_EACH") ;
```
- **Holiday & US-DST Resolution:** On any `FULL_HOLIDAY` for the job's `EXCHANGE`, C11 marks `job_dag_runs.state = 'SKIPPED_HOLIDAY'` and emits a quiet `P3` confirmation without waking broker auth or compaction nodes. On split holidays (NSE closed, MCX evening open), only MCX-scoped nodes run. On US DST transition Sundays (`America/New_York`), `MCX_CLOSE+10m` shifts automatically between `23:40 IST` (EDT) and `00:05 IST` (EST) with zero config edits.

### 3.4 Master Recurring & Event-Driven Job / DAG Schedule Catalog (Across `C01`–`C21`)

| Job / DAG Name | Owner | Lane | C10 Market-Calendar Cron DSL / Event Trigger | `CheckpointCursor` Variant | Timeout | Retry Policy (Full Jitter) | Failure Escalation (`C12`) |
|---|---|---|---|---|---|---|---|
| **`DAG_PRE_MARKET_READINESS`** (`08:30 IST`: Holiday check -> 3-Broker Auth [`DEGRADED_CONTINUE`] + Master Sync [`HARD_BLOCK`] + SPAN [`HARD_BLOCK`] + Ban/Freeze/CorpActions [`HARD_BLOCK`] -> `LiveBrokerAccountState` Sync -> C06 Warmup -> C09 Hydrate) | C11 / C01 / C03 / C10 | `1` & `2` | `NSE_OPEN-45m;TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE;CATCHUP=COALESCE_LATEST` | Node-level idempotent DB commits | `20 min` total | `3` retries (`10 s`, `20 s`, `40 s`); `0` auto-retries on CAPTCHA | Single broker auth fail -> `P0` + `DEGRADED_SUCCEEDED` (healthy 2/3 continue); master/SPAN/ban fail -> `P0` `HARD_BLOCK` halting live open. |
| **`JOB_C17_PRE_OPEN_SOFT_STOP` & `JOB_C11_LANE3_PREEMPT`** | C17 / C11 | `1` | `FIXED_IST(08:40)` (C17 soft-stop) & `NSE_OPEN-30m;TRADING_DAYS_ONLY;EXCHANGE=NSE` (`08:45 IST`) | `C17AutoFactory` / `C04Discovery` / `C05Training` | `40 s` hard ceiling | `1` retry -> `SIGTERM` (+30s) -> `SIGKILL` (+40s) | `P2` if `SIGKILL` required; `P0` if Lane 3 RSS still alive at `08:50 IST`. |
| **`sys.premarket_risk_derive`** (`08:45 IST` per-broker live funds fetch, collateral haircut, daily loss cap & Top-20 margin budget derivation -> `premarket_broker_risk_plans`, `m0024`) | C03 / C16 | `1` | `FIXED_IST(08:45);TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE;CATCHUP=COALESCE_LATEST` | Stateless atomic `premarket_broker_risk_plans` commit | `45 s` | `3` retries (`5 s`, `10 s`, `15 s`); fail-closed on partial failure (`RACE-25`) | **`P0`** if any live broker fails funds fetch -> `opening_entries_allowed = FALSE` (`STALE_FAIL_CLOSED`). |
| **`JOB_C10_CIRCULAR_POLL_HOURLY`** (`07:30 IST` morning sweep + hourly poll across `4` circular watchers #15–#18 -> `autonomous_rule_updater_runs` & `historical_rule_change_events`, `m0024`) | C10 | `2` | `FIXED_IST(07:30)` + hourly `08:30–20:30 IST` (`CATCHUP=COALESCE_LATEST`) | `Backfill` | `10 min` | `3` retries (`2 min` backoff); read-only draft inserts only | `P1` when new circular draft impacts Budget 2026 STT/lot/expiry/CAS/margin (`requires_human_confirm = TRUE`); `P2` on transient HTTP `403`. |
| **`JOB_MIS_HARD_AUTOFLAT_EQ_FNO_COM`** (Hard intraday **100% MIS** auto-flat: **`15:05 IST`** NSE/BSE EQ & F&O, **`15:00 IST`** expiry-day ITM options, **`22:55 IST`** MCX EDT/EST adjusted; zero overnight carry, zero CAS entry) | C03 / C02 / C19 | `1` | `FIXED_IST(15:05)` (EQ/F&O), `EXPIRY_DAY_ONLY 15:00` (ITM), `MCX_CLOSE-35m` (`22:55 IST` EDT / US-DST aware) | Stateless idempotent close-only sweep | `10 min` | Continuous `15 s` retry with step-limit fallback until `net_qty == 0` | **`P0`** immediate escalation if any MIS leg remains open `2 min` past trigger. |
| **`JOB_C12_PREMARKET_GREENLIGHT_CARD`** | C12 | `1` | `NSE_OPEN-15m;TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE` (`09:00 IST`) | Stateless idempotent key | `30 s` | `5` retries across channel failover | `P1` failover to backup channel (PWA/ntfy/Email) if Telegram fails. |
| **`JOB_C01_INTRADAY_BROKER_RECON`** | C01 / C02 | `1` | Continuous `20 s` (`TF_C01_RECON_INTERVAL_SEC`) during active C10 sessions + `5 s` post-WS reconnect | Stateless (per-account watermark) | `12 s` | Exponential backoff `2 s..15 s` | `P0` on `GHOST_LOCAL_ORDER`, `EXTERNAL_MANUAL_ORDER`, or `POSITION_QTY_DRIFT`; `P2` on auto-healed `MISSED_WS_FILL`. |
| **`JOB_C03_LIVE_MARGIN_SYNC`** | C03 / C01 | `1` | Continuous `15 s` (`rms.broker_sync.interval_secs`) during active C10 sessions | Stateless | `10 s` | `3` retries; ignores single `> 50%` anomaly spike | `P1` after `3` consecutive anomalies or 50:50 cash shortfall; `P2` on `> 5%` SPAN drift. |
| **`JOB_C13_SILVER_MICROBATCH_FLUSH`** | C13 | `1` (in-process) | Event-driven every `180 s` OR `500_000` rows (`TF_C13_MICROBATCH_*`) | Atomic `_staging/*.tmp` rename | `45 s` | `3` retries; `80%` ring spills to emergency WAL | `P0` on spill WAL activation or `< 15%` NVMe free space. |
| **`JOB_C03_PHYS_DELIVERY_T1_CUTOFF`** | C03 / C07 | `1` | `NSE_CLOSE-60m;TRADING_DAYS_ONLY;EXCHANGE=NSE` (`14:30 IST` on stock F&O `T-1` / `T-0`) | Stateless | `60 s` | `3` retries | `P1` warning at `09:30 IST` (`T-2`); `P0` if auto-square-off fails by `14:45 IST`. |
| **`JOB_C03_EXPIRY_ITM_STT_GUARD`** | C03 / C02 | `1` | `NSE_CLOSE-30m;EXPIRY_DAY_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE` (`15:00 IST`, auto-close `15:25 IST`) | Stateless | `25 min` window | Continuous `30 s` retry until flat | **`P0`** immediate alert on any open long ITM option at `15:00 IST`. |
| **`JOB_C10_MIS_WARNING_AND_CUTOFF`** | C10 / C02 | `1` | `NSE_CLOSE-20m;TRADING_DAYS_ONLY;EXCHANGE=NSE` (`15:10 IST` NSE/BSE; `16:35` MCX Agri; `MCX_CLOSE-25m` MCX Com) | Stateless | `10 min` | `3` retries | `P1` MIS square-off warning (`15:10 IST`); `P0` if MIS position still open at broker cutoff (`15:15–15:25 IST`). |
| **`DAG_EOD_SUMMARY_AUDIT_AND_TAX`** (`15:45 IST`: C12 EOD PnL card + C13 `DQ-07` coverage audit + auto-backfill + C21 nightly `LIVE` FIFO & BP sync) | C11 / C12 / C13 / C21 | `2` | `NSE_CLOSE+15m;TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE;CATCHUP=COALESCE_LATEST` (`15:45 IST`) | `Backfill`, `C21TaxReconcile` | `30 min` | `5` retries (`30 s..10 min`) | `P1` if post-backfill coverage `< 99.0%` or C21 diff `> ₹1.00`; `P0` on any paper/virtual tax contamination attempt. |
| **`DAG_EOD_EXCHANGE_FEEDS_SYNC`** (Bhavcopy CM/FO, FII/DII, India VIX, EOD SPAN `.spn`, Next-Day MWPL Ban, Corp Actions) | C13 / C10 / C03 | `2` | `NSE_CLOSE+45m;TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE` (`16:15 IST`, staggered retry up to `20:30 IST` for late NSE uploads) | `Backfill` | `45 min` | `6` retries (`5 min`, `10 min`, `20 min`, `30 min`) | `P1` if critical feed (`span_xml`, `mwpl_ban`, `bhavcopy_fo`) still missing by `20:30 IST` or schema drifts (`PRE-C13-05`). |
| **`DAG_NIGHTLY_PARQUET_COMPACT_GOLD`** (Silver `ZSTD(9)` `128 MiB` compaction + PIT Gold chains/features/regime + Merkle `dataset_snapshot_hash` seal) | C13 / C06 | `2` | `NSE_CLOSE+90m;TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE` (`17:00 IST`) | `Compaction` | `90 min` | `3` retries; pauses if NVMe `< 15%` | `P1` on PIT anti-leakage block (`DATA_LEAKAGE_BLOCKED`) or compaction failure (C17 Stage 1 aborts cleanly `ABORTED_DATA_SLA`). |
| **`JOB_C08_POST_EXIT_AND_RL_PACK`** (`+5m..Expiry` counterfactual scoring, zero-paise waterfall verify, Gold RL Parquet export) | C08 | `2` | `NSE_CLOSE+150m;TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE` (`18:00 IST`) | `C08PostExit` | `60 min` | `5` retries | `P1` on orphan `trade_actions` or RL coverage `< 98%`; `P2` on attribution mismatch. |
| **`JOB_C17_OVERNIGHT_AUTOFACTORY`** (7-stage discovery, C04/C14 dedup, C15 Metal screening, C05/C07 ablation, C18 dossier handoff) | C17 / C04 / C05 / C14 / C15 | `3` | Event `tf.lakehouse.partition.sealed` (not before `FIXED_IST(20:00)`) through `08:40 IST` soft-stop | `C17AutoFactory`, `C04Discovery`, `C05Training`, `BacktestOptSweep` | `12.5 h` bounded | `3` retries; auto-pauses at `08:45 IST` / RAM / NVMe | `P3` overnight digest (or `C17_ZERO_WINNERS_REPORT`); `P1` on new `C18_PROMOTION_DOSSIER_READY` or `C13_COVERAGE_SLA_BREACH`. |
| **`JOB_MCX_POST_CLOSE_PIPELINE`** (MCX `DQ-07` audit, Bhavcopy/tender sync, MCX Silver compaction) | C13 / C10 / C11 | `2` | `MCX_CLOSE+10m;TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=MCX;CATCHUP=COALESCE_LATEST` (`23:40 IST` EDT / `00:05 IST` EST) | `Compaction`, `Backfill` | `45 min` | `4` retries | `P1` on MCX coverage `< 99.0%` or missed US-DST shift check. |
| **`DAG_C22_SCREENER_DAILY`** (Pure-integer zero-unsafe `crates/tf-screener` refresh of Hot/Warm/Cold universe within SSD/RAM/WS budgets; publishes `tf.screener.universe_updated`) | C22 (`SUB-C22`) | `2` | `FIXED_IST(16:45);TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE;CATCHUP=COALESCE_LATEST` | Stateless atomic `screener_runs` commit | `15 min` | `3` retries (`2 min` backoff) | `P1` on failed tier budget refresh (retains previous day's active universe). |
| **`JOB_C22_SCREENER_WEEKLY_REBALANCE`** (Full NSE/BSE/NFO/BFO/MCX liquidity/vol/cost scoring & `screener_tier_budgets` rebalance) | C22 (`SUB-C22`) | `2` | `FIXED_IST(18:00)` every Sunday (`CATCHUP=COALESCE_LATEST`) | Stateless atomic `screener_runs` commit | `30 min` | `3` retries | `P3` weekly universe diff card; `P1` on hard budget breach. |
| **`JOB_C13_BRONZE_PRUNE_AND_ZSTD15_COMPACT`** (Disk-tiered `7d`/`14d`/`30d` Bronze prune + lossless `DeltaTickDedup` + `>90d` outer-wing aging **`ATM ± 10` → `ATM ± 6` full L5** [wings → `1m CompactL1Summary`, snapshot-pin guarded] + **`>180d` `ZSTD(19)` + `DELTA_BINARY_PACKED` + `BYTE_STREAM_SPLIT` + `Float16` cold compaction** on `CompactL5Codec` v2 Silver/Gold Parquet + **`C14` `90d` losing-trial memo blob TTL prune**, gated on verified backup — **`~15.0 GB/yr` live / `~29.0 GB` 5-yr / `<= 45 GB` cap, `ADR-C13-07`; prior `~14 GB/yr` `ADR-C13-06` superseded**) | C13 / C14 | `2` | `FIXED_IST(02:30)` daily (`CATCHUP=COALESCE_LATEST`) | `Compaction` | `60 min` | `3` retries | `P1` if pruning blocked by unverified portable/cloud backup or pin hold `> 3d`; `P0` if SSD `< 15%`. |
| **`JOB_C13_WEEKEND_ZSTD19_AND_AGING_SWEEP`** (Dedicated weekend sweep verifying `>90d` `ATM ± 6` outer-wing roll-down, `>180d` `ZSTD(19)` cold rewrite checksum parity, `DeltaTickDedup` volume conservation, and zero `Float16` `Inf`/`NaN` clips; atomic `_staging/` → `fsync` → BLAKE3 → `rename()`) | C13 / C23 | `2` | `FIXED_IST(02:00)` every Sunday (`CATCHUP=COALESCE_LATEST`) | `Compaction` | `90 min` | `2` retries | `P1` on skipped pinned partitions `> 7d`; `P0` on any checksum or `Int64` monetary delta. |
| **`DAG_C05_LOOP1_SIM_CALIBRATION`** (Loop 1 Weekly Sim-to-Paper-to-Live Auto-Calibrator: realized slippage, fill rate, RTT histogram, passive queue depletion; updates `oms_sim_calibration` bounded `<= 25%/wk`) | C02 / C05 | `2` | `FIXED_IST(06:00)` every Saturday (`CATCHUP=COALESCE_LATEST`) | `BacktestOptSweep` | `45 min` | `2` retries | `P1` (`PENDING_REVIEW`) if live-vs-sim median drift `> 15%`. |
| **`DAG_C05_LOOP2_RL_REPLAY_AND_TRAIN`** (Loop 2 Unified Weighted Offline RL Replay Buffer [`LIVE=1.00`, `PAPER=0.65`, `JOURNAL_CF=0.40`, `skipped >= 5%`], builds immutable `rl_replay_manifests`, runs pure-Rust `CQL`+`IQL` [`candle-core`/`candle-nn`] & `LinUCB`/Thompson bandit using shared `crates/tf-strategy/src/features.rs`) | C05 / C08 / C17 | `3` | `FIXED_IST(22:00)` every Saturday (`CATCHUP=COALESCE_LATEST`) | `C05Training` | `180 min` | `2` retries; preempts on RAM/thermal/AC-only | `P1` on failed manifest integrity or `skipped_fraction_bps < 500`. |
| **`DAG_C05_LOOP3_DR_OPE_AND_BRIEF`** (Loop 3 Safety Gate: `DR-OPE` `95%` LCB `> 0`, 5-regime matrix `min_delta >= -5.0%`, `ECE <= 0.04` -> `rl_ope_evaluations`, emits `JournalLearningBrief` into `rl_feedback_directives` preserving monotonic `global_n`, queues `20d` Paper probation + C18 TOTP gate) | C05 / C17 / C18 | `2` | Event after `DAG_C05_LOOP2_RL_REPLAY_AND_TRAIN` (`FIXED_IST(05:00)` Sun fallback) | `C05Training` | `30 min` | `2` retries | `P1` on candidate ready for `20d` Paper probation; `P2` on blocked gate. |
| **`JOB_C10_CIRCULAR_PDF_PARSER`** (Fetches official SEBI/NSE/BSE/MCX regulatory PDF circulars, extracts text/tables via pure-Rust `lopdf` / `pdf-extract` — zero Python! — hashes raw PDF into Bronze, writes read-only draft diff rows into `circular_impact_reports`; **never** auto-mutates fee/tax rules) | C10 / C13 | `2` | `FIXED_IST(19:15)` daily + Union Budget watch (`CATCHUP=COALESCE_LATEST`) | `Backfill` | `15 min` | `3` retries (`5 min` backoff) | `P1` when matching circular draft requires operator review (`requires_human_confirm = true`); `P2` on malformed/scanned PDF fallback. |
| **`DAG_C23_ANALYTICS_NIGHTLY`** (Zero-copy Parquet footer scan across Tier-A/B/C, gap classification, `ATM ± 10` option-chain health, `Float16` saturation audit, C08 journal rollups, & 4-stage readiness persistence; publishes `tf.analytics.*` & `tf.journal.rollups.updated`) | [C23](../components/C23_data_analytics_and_readiness.md) / C08 | `2` | `FIXED_IST(02:45)` daily (`CATCHUP=COALESCE_LATEST`) | `Compaction` | `15 min` | `3` retries (`2 min` backoff) | `P0` on corrupt Parquet checksum or `Float16` `Inf`/`NaN` clip; `P1` on open `P1` gaps or `< 99.0%` coverage. |
| **`DAG_C23_READINESS_PREMARKET`** (Pre-market 4-stage Go/No-Go readiness gate refresh across `BACKTESTING`, `MODEL_TRAINING`, `PAPER_TRADING`, `LIVE_TRADING` checking broker WS/capital freshness, prior-day coverage, open `P0` gaps & C21 recon; updates `tf:c23:readiness:*`) | [C23](../components/C23_data_analytics_and_readiness.md) | `1` | `FIXED_IST(08:40);TRADING_DAYS_ONLY;SKIP_HOLIDAYS;EXCHANGE=NSE;CATCHUP=COALESCE_LATEST` | Stateless atomic `pipeline_readiness_gates` write | `3 min` | `2` retries (`15 s` backoff) | `P0` if `LIVE_TRADING` blocked by open `P0` gap or stale capital; `P1` if `MODEL_TRAINING`/`BACKTESTING` blocked. |
| **`JOB_DB_PG_COLD_PARQUET_OFFLOAD`** (Offloads `90d` non-tax PG partitions to cold Parquet keeping active PG **`< 2.5 GB`**; **`C21` tax tables permanently online `< 50 MB/yr`**) | DB / C13 | `2` | `FIXED_IST(03:15)` every Sunday (`CATCHUP=COALESCE_LATEST`) | `Compaction` | `45 min` | `3` retries | `P1` on offload verification mismatch; zero deletion before BLAKE3 parity passes. |
| **`JOB_PORTABLE_ENCRYPTED_BACKUP`** (`01:30 IST` PG `pg_dump` + `02:00 IST` Tier-0 offline portable **`usb_vault_crypt`** `/Volumes/TrueFillVault` via `tf-cli portable export/import` + optional Tier-1 `rclone crypt` `gdrive_ultra_crypt` Google Ultra 20 TB, zero lock-in via `tf-cli archive migrate-off-gdrive`) | C13 / DB | `2` | `FIXED_IST(01:30)` (PG) & `FIXED_IST(02:00)` (USB Vault + Opt `rclone crypt`) | `Compaction` | `120 min` | `3` retries (`--bwlimit 25M` remote) | `P1` if Tier-0 `usb_vault_crypt` export fails (blocks Bronze `7d`/`14d`/`30d` pruning); `P2` on optional cloud hiccup. |
| **`JOB_WEEKLY_CALIBRATION_AND_DIGESTS`** (C02 Huber L5 simulator calibration + C08 weekly LLM post-mortem + C10 30-day Circular Radar) | C02 / C08 / C10 / C12 | `2` | `FIXED_IST(18:00)` every Sunday (`CATCHUP=COALESCE_LATEST`) | `C08PostExit` | `45 min` | `3` retries | `P3` weekly operator card; `P1` if C10 detects upcoming `< 7d` lot-size/expiry change requiring C18 re-gate. |
| **`JOB_WEEKLY_SUNDAY_RESTORE_DRILL`** (`03:00 IST` PG `make restore-drill` + `03:30 IST` C13 random Parquet `rclone` restore & BLAKE3 verify) | DB / C13 | `2` | `FIXED_IST(03:00)` & `FIXED_IST(03:30)` every Sunday | Stateless (writes `offsite_restore_drills`) | `45 min` | `2` retries | **`P0`** immediate alert on any checksum mismatch; clears `offsite_verified_at` and freezes Bronze pruning. |
| **`JOB_MONTHLY_PARTITIONS_AND_RULES`** (Pre-create `T+3` PG partitions + NSE/BSE monthly freeze qty & lot size master sync + FMV 2018 checksum audit) | DB / C10 | `2` | 1st of month `FIXED_IST(03:00)` + 1st trading day `NSE_OPEN-45m` | Stateless | `20 min` | `3` retries | `P1` if `T+1` partition missing or lot/freeze diff breaks active C16 risk caps. |
| **`JOB_QUARTERLY_ADVANCE_TAX_REMINDER`** (Indian Sec 234B/234C Advance Tax installment cards: `15%` Jun 15, `45%` Sep 15, `75%` Dec 15, `100%` Mar 15) | C21 / C12 | `2` | `T-10d`, `T-3d`, `T-1d` before `06-15`, `09-15`, `12-15`, `03-15` at `FIXED_IST(09:00)` | `C21TaxReconcile` | `10 min` | `3` retries | `P1` actionable tax payment card with exact projected liability in `Paise(i64)`. |

---

## 4. Automated External Data Source Updater Catalog (18 Sources — Zero Manual Babysitting)

Every external download executes through `services/event-worker` (or `market-ingestor` for live WS), egressing strictly through **Envoy 1.40's domain allowlist**, archiving the untouched raw response into **C13 Bronze** *before* parsing (`ADR-C13-02`), validating header signatures (`PRE-C13-05`) and checksums, and executing deterministic non-CAPTCHA fallbacks on HTTP `403`/`404` or exchange schema drift.

### 4.1 Self-Healing External Acquisition & Bronze Archival Flow
```mermaid
flowchart TB
  SCHED["C11 Market-Calendar Trigger\n(Lane 1 Auth / Lane 2 Feeds)"] --> ENV["Envoy 1.40 Egress Proxy\n(Domain Allowlist + Static IP +\nPer-Domain Rate Limiter)"]
  ENV --> FETCH{"HTTP Fetch + Cookie Warm-Up\n(e.g. www.nseindia.com Session Jar\nfor NSE APIs; Direct HTTPS for Archives)"}

  FETCH -->|"HTTP 200 OK"| BRZ["1. Immutable C13 Bronze Write\nbronze/exchange_files/.../*.zst\n(Record SHA-256 & BLAKE3)"]
  FETCH -->|"HTTP 403 / 429 / CAPTCHA"| ANTI{"Anti-CAPTCHA & Backoff Gate\n(NEVER Solve/Bypass Bot Gates!)"}
  FETCH -->|"HTTP 404 (Late Exchange Upload)"| RETRY["C11 Jittered Retry\n(5m -> 10m -> 20m -> 30m)\nUntil Cut-Off Deadline"]

  ANTI -->|"Broker Login 403/CAPTCHA"| MAN["Halt Auto-Login Immediately\nMark ManualAuthRequired (OFFLINE)\nFire C12 P0 One-Click OAuth URL"]
  ANTI -->|"Exchange Feed 403 / Timeout"| FALL["Deterministic Source Fallback\n(Secondary Mirror / Broker Master /\nBroker Basket Margin / Prior+Buffer)"]

  BRZ --> SCHEMA{"PRE-C13-05 Schema Signature &\nRow/Checksum Validator"}
  SCHEMA -->|"Valid"| COMMIT["Atomic Upsert into C10 Bi-Temporal PG\n+ C13 Silver Parquet + Refresh Snapshot Hash"]
  SCHEMA -->|"Header / Column Drift"| QUAR["Preserve Raw Bronze Untouched\nAbort Silver/C10 Parse (Zero Partial Write)\nFire C12 P1 SCHEMA_DRIFT + Fallback"]

  classDef trig fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef crit fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef stor fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class SCHED,ENV trig
  class BRZ,COMMIT ok
  class FETCH,RETRY,SCHEMA,FALL,QUAR warn
  class ANTI,MAN crit
```

### 4.2 Standard HTTP Acquisition, Cookie Warm-Up & Envoy Allowlist Rules
- **NSE Cookie Warm-Up Protocol (Public Static/JSON Endpoints Only):** Direct `nsearchives.nseindia.com` static archives require standard browser `User-Agent`, `Accept: */*`, `Accept-Encoding: gzip, deflate`, and `Referer: https://www.nseindia.com/`. JSON endpoints on `www.nseindia.com/api/*` first perform one polite `GET https://www.nseindia.com/` (`timeout = 10 s`, max `1` req/`2 s`) to receive standard session cookies in an in-memory `reqwest` jar. **Strict Rule:** If any endpoint returns a CAPTCHA, Turnstile, Akamai bot challenge, or repeated HTTP `403` after `2` polite attempts, TrueFill **never** attempts to bypass or solve it; it switches immediately to the documented fallback path and alerts the operator via C12.
- **Resilience, SSRF & Path-Safety Guards (`rust-app-scaffold v1.2.3` S8):**
  1. **Cancellation-Safe Circuit Breakers (`CircuitProbeGuard`):** Every external updater and broker read-only HTTP client acquires probe slots exclusively via **`app_resilience::CircuitBreaker::allow_guard()`** returning an RAII **`CircuitProbeGuard`** with cooldown expiry. If a Tokio task is cancelled mid-flight (timeout or Lane 3 preemption), `Drop` releases the Half-Open probe slot automatically so the circuit never deadlocks permanently in `HalfOpen`.
  2. **HTTP `408` / `429` Retry & Trip Policy:** Read-only external feed calls (`GET` Bhavcopy, SPAN, MWPL, FII/DII, holidays, instrument masters) explicitly retry and trip the circuit breaker on **HTTP `408` Request Timeout** and **HTTP `429` Too Many Requests** (honoring the upstream **`Retry-After`** header up to the job retry cap). Non-idempotent live order `POST`s never blind-retry (`RACE-01`).
  3. **Outbound Pool & Dial-Time SSRF Protection (`app_pools::HttpClientPool` + `validate_external_url_with_proxy`):** All C13 external updater `reqwest 0.13` clients construct via **`app_pools::HttpClientPool`** (configured with `http://egress:3128`), validate dynamic targets through **`app_pools::validate_external_url_with_proxy`**, and attach **`SsrfSafeResolver: reqwest::dns::Resolve`** checking every resolved IP at dial time (rejecting loopback, RFC 1918 private, link-local, CGNAT, and cloud-metadata CIDRs before TCP connect), defeating DNS-rebinding TOCTOU attacks even on allowlisted hostnames.
  4. **Parquet / Blob Path Canonicalization (`app_storage::LocalFsBlobStore`):** Artifact and archive writes reuse **`app_storage::LocalFsBlobStore`** (which already walks **`path.ancestors()`** to the deepest existing ancestor, runs `canonicalize()` + root-prefix check, and rejects `..` / root / prefix tail components) — eliminating symlink escape and path-traversal bugs.

#### 4.2.1 Envoy 1.40 Outbound Egress Allowlist & Per-Domain Rate Policy
Every external domain outside this allowlist is denied with HTTP `403` at the Envoy 1.40 egress proxy, preventing accidental secret exfiltration or rogue research network calls:

| Allowlisted Domain Pattern | Sources Served | Static Egress IP Required | Rate Ceiling | Connect / Read Timeout |
|---|---|---|---|---|
| `nsearchives.nseindia.com` | Sources 1, 4, 5, 6, 9, 10, 14 | No (shared egress) | `2 req/s` burst `4` | `10 s` / `45 s` |
| `www.nseindia.com` | Sources 7, 8, 9, 10, 13 (cookie warm-up + JSON) | No (shared egress) | `0.5 req/s` burst `2` | `10 s` / `20 s` |
| `www.bseindia.com`, `api.bseindia.com` | Sources 2, 5, 6, 7, 8, 13 | No (shared egress) | `1 req/s` burst `3` | `10 s` / `30 s` |
| `www.mcxindia.com` | Sources 3, 8, 13 | No (shared egress) | `1 req/s` burst `2` | `10 s` / `30 s` |
| `www.sebi.gov.in`, `incometaxindia.gov.in` | Source 13 (read-only circular RSS/watch) | No (shared egress) | `0.2 req/s` burst `2` | `10 s` / `20 s` |
| `images.dhan.co`, `public.fyers.in` | Source 11 (daily static broker instrument masters: Dhan, Fyers) | No (shared egress) | `2 req/s` burst `4` | `10 s` / `60 s` |
| `api.dhan.co`, `api.kite.trade`, `kite.zerodha.com`, `api-t1.fyers.in` | Sources 11 (Zerodha master), 12 (auth), C01 live orders/recon, Source 4 margin fallback (`AngelOne` & `Upstox` pruned per `ADR-C01-04`) | **Yes (SEBI static IP)** | Per-broker OPS cap (`20%` emergency reserve) | `3 s` / `8 s` |

### 4.3 Master Catalog of All 18 Automated External Data Source Updaters (`14` Core Feeds + `4` Circular Watchers)

| # | External Data Source | Exact URL / API Family | Fetch Headers, Cookie Warm-Up & Envoy Allowlist | C11 Schedule (Cron DSL) | C13 Bronze Archival Path | Schema Parser & Checksum Verification | Exact Fallback on HTTP `403` / `404` / Schema Change | C12 Alert Severity |
|---|---|---|---|---|---|---|---|---|
| **1** | **NSE UDiFF Cash & F&O Bhavcopy** | `https://nsearchives.nseindia.com/content/cm/BhavCopy_NSE_CM_0_0_0_{YYYYMMDD}_F_0000.csv.zip` & `.../content/fo/BhavCopy_NSE_FO_0_0_0_{YYYYMMDD}_F_0000.csv.zip` | Standard `User-Agent`, `Accept-Encoding: gzip`, `Referer: https://www.nseindia.com/`; allowlist `nsearchives.nseindia.com`. | `NSE_CLOSE+45m` (`16:15 IST`, retries until `20:30 IST`) | `bronze/exchange_files/exchange=NSE/feed=bhavcopy_{cm\|fo}/date={YYYY-MM-DD}/BhavCopy_NSE_*.zip.zst` | Verify ZIP CRC32 + UDiFF 34-column ISO 20022 header (`TradDt,BizDt,Sgmt,Src,FinInstrmTp,ISIN,ClsPric,SttlmPric,OpnIntrst`); cross-check `>= 1_800` CM rows & `>= 25_000` FO rows; BLAKE3 hash. | On `404`: retry up to `20:30 IST`. On `403`/schema drift: derive provisional EOD OHLCV/settlement from C13 Silver `LIVE_REAL` ticks + Broker REST daily candles (`provenance = HIST_REAL`); hold Gold Bhavcopy seal until manual CSV upload via UI. | `P1` (`SCHEMA_DRIFT` or missing past `20:30 IST`); `P3` on delayed retry success. |
| **2** | **BSE Cash & F&O Bhavcopy** | `https://www.bseindia.com/download/BhavCopy/Equity/BhavCopy_BSE_CM_0_0_0_{YYYYMMDD}_F_0000.CSV` & `.../Derivative/BhavCopy_BSE_FO_0_0_0_{YYYYMMDD}_F_0000.CSV` | Standard `User-Agent`, `Referer: https://www.bseindia.com/`; allowlist `www.bseindia.com`. | `NSE_CLOSE+60m` (`16:30 IST`, retries until `20:30 IST`) | `bronze/exchange_files/exchange=BSE/feed=bhavcopy_{cm\|fo}/date={YYYY-MM-DD}/BhavCopy_BSE_*.csv.zst` | Verify UDiFF ISO 20022 header (`TradDt,Sgmt,FinInstrmId,ISIN,ClsPric,OpnIntrst`), non-zero SENSEX/BANKEX FO rows, BLAKE3 digest. | On `403`/`404`/schema drift: fall back to C13 Silver BSE ticks + Zerodha/Dhan historical daily candles for SENSEX/BANKEX; preserve raw Bronze file on drift and prompt manual import. | `P1` (missing past `20:30 IST` or schema drift); `P2` on transient `404`. |
| **3** | **MCX Bhavcopy & Tender-Period Circulars** | `https://www.mcxindia.com/market-data/bhavcopy` (JSON POST `Date`, `InstrumentName=ALL`) & `https://www.mcxindia.com/circulars/clearing-settlement` | `User-Agent`, `Referer: https://www.mcxindia.com/market-data/bhavcopy`, `X-Requested-With: XMLHttpRequest`; allowlist `www.mcxindia.com`. | `MCX_CLOSE+15m` (`23:45` EDT / `00:10` EST) + Pre-market `08:30 IST` check | `bronze/exchange_files/exchange=MCX/feed=bhavcopy_fo/date={YYYY-MM-DD}/mcx_bhav_{YYYYMMDD}.json.zst` | Validate JSON schema (`Symbol,ExpiryDate,StrikePrice,OptionType,Close,OpenInterest`), verify active CRUDEOIL/GOLD/SILVER/NATURALGAS contracts + tender dates against `bitemporal_contract_rules`. | On `403`/`404`/drift: reconstruct settlement from C13 MCX Silver ticks + Dhan/Fyers MCX master; retain prior C10 tender schedule + block new entries on contracts within `T-5` of expiry until verified. | `P1` (missing or tender drift); `P0` if an open MCX position enters an unverified tender period. |
| **4** | **NSE Clearing / NCL SPAN `.spn` XML (`s` + `i1..i5`)** | `https://nsearchives.nseindia.com/archives/nsccl/span/nsccl.{YYYYMMDD}.s.zip` (EOD) & `nsccl.{YYYYMMDD}.i{1..5}.zip` (intraday slots) | Standard archive headers (`Accept-Encoding: gzip`); allowlist `nsearchives.nseindia.com`. | Pre-market `08:30 IST` (`s`), intraday `11:15`, `12:45`, `14:15`, `15:35` (`i1..i5`), EOD `18:30 IST` | `bronze/exchange_files/exchange=NSE/feed=span_xml/date={YYYY-MM-DD}/nsccl.{YYYYMMDD}.{slot}.zip.zst` | Verify ZIP + XML root `<spanFile>`, `16` scenario `<ra>` vectors per active underlying (`NIFTY`, `BANKNIFTY`, `FINNIFTY`, stock F&O), upsert `rms_span_files` (`UNIQUE (exchange, effective_date, session_slot)`). | **2-Stage Fallback:** (1) Apply prior trading day's SPAN with `+15%` (`rms.span.stale_fallback_buffer_bps = 1500`) AND calibrate live scaling factor against **3-Broker Basket Margin APIs** (`max(local_buffered, broker_api)`); (2) If stale `> 2` trading days (`rms.span.max_stale_trading_days`), **hard-block new F&O entries**. | `P1` on `1–2d` stale fallback; **`P0`** on `> 2d` stale (live F&O entries blocked). |
| **5** | **NSE/BSE Daily MWPL & F&O Ban List CSV** | `https://nsearchives.nseindia.com/content/fo/fo_secban_{DDMMYYYY}.csv` & `https://nsearchives.nseindia.com/archives/nsccl/mwpl/combineoi_{DDMMYYYY}.zip` (+ BSE ban notice) | Standard archive headers; allowlist `nsearchives.nseindia.com`, `www.bseindia.com`. | EOD `18:00 IST` (next-day ban) + Pre-market `08:30 IST` verify (`PRE-C10-03`) | `bronze/exchange_files/exchange=NSE/feed=mwpl_ban/date={YYYY-MM-DD}/fo_secban_{DDMMYYYY}.csv.zst` | Verify title date matches `today_ist`, parse banned symbols (`MWPL >= 95%`) + percentage values into `surveillance_lists` (`flag = 'FNO_BAN'`), rebuild `Arc<RulesSnapshot>`. | If delayed past `08:45 IST` (`EC-C10-11`): carry forward yesterday's `FNO_BAN` list AND mark all stocks with prior-day `MWPL >= 85%` as conservative `SOFT_BAN` (blocking new `Opening`/`ScaleIn` until fresh CSV arrives); cross-check broker margin/order rejection codes. | `P1` at `08:45 IST` (conservative ban guard active); `P0` if broker rejects live order for unlisted ban. |
| **6** | **NSE/BSE Monthly Freeze Qty & Lot Size Master** | `https://nsearchives.nseindia.com/content/fo/qtyfreeze.xls`, `https://nsearchives.nseindia.com/content/fo/fo_mktlots.csv`, `sos_scheme.xls` (+ BSE `ContractMaster`) | Standard archive headers; allowlist `nsearchives.nseindia.com`, `www.bseindia.com`. | 1st trading day of month `08:30 IST` + weekly Monday `08:30 IST` diff check | `bronze/exchange_files/exchange=NSE/feed=corp_actions/date={YYYY-MM-DD}/fo_mktlots_{YYYYMMDD}.csv.zst` | Verify headers (`UNDERLYING,SYMBOL,MONTH1..MONTH3`, `VOL_FRZ_QTY > 0`); cross-check against all 3 daily broker masters; insert bi-temporal `bitemporal_contract_rules` (`LOT_SIZE`, `FREEZE_QTY`) + run C10 Circular Radar (`>= 20%` delta triggers `requires_c18_regate`). | On `403`/`404`/XLS parser drift: cross-vote `lot_size` and `freeze_qty` across all `3` healthy live broker instrument masters (`Dhan`, `Zerodha`, `Fyers`); block contracts where broker consensus disagrees with C10 until operator confirms. | `P1` on fallback or `>= 20%` lot change (`T-7d/T-3d/T-1d` radar); `P0` on live lot mismatch. |
| **7** | **NSE/BSE Corporate Actions** (Splits, Bonuses, Mergers, Demergers, Extra Div `>= 2%`, Renames) | `https://www.nseindia.com/api/corporates-corporateActions?index=equities` & `?index=fno` + `https://api.bseindia.com/BseIndiaAPI/api/DefaultData/w` | NSE cookie warm-up (`www.nseindia.com`) + `Accept: application/json`; BSE `Referer: https://www.bseindia.com/`; allowlist `www.nseindia.com`, `api.bseindia.com`. | Pre-market `08:30 IST` + EOD `17:30 IST` | `bronze/exchange_files/exchange=NSE/feed=corp_actions/date={YYYY-MM-DD}/corp_actions_{YYYYMMDD}.json.zst` | Validate JSON keys (`symbol,series,exDate,purpose,isin`), classify `SPLIT|BONUS|EXTRA_DIV|ORDINARY_DIV|RENAME|MERGER|DEMERGER`, compute `dividend_1e4 / decl_close_1e4 >= 0.02` for F&O strike adjustment, upsert `corporate_actions` & `symbol_lineage` (`entity_id`). | On NSE `403`: fall back to BSE corporate-actions JSON API + broker ISIN/symbol diff detector (detects renames/splits automatically from broker masters). Any unparsed ratio parks in `circular_impact_reports` requiring TOTP confirmation before `ex_date` open. | `P1` on `403` fallback or unparsed ratio; `P0` if open live position has unconfirmed `ex_date == today_ist` action. |
| **8** | **Exchange Holiday, Muhurat & Special Session Calendars (+ US-DST)** | `https://www.nseindia.com/api/holiday-master?type=trading` & `type=clearing`, BSE holiday API, MCX trading-holidays API + `jiff 1.1.1` (`tf-core::time`) `America/New_York` | NSE cookie warm-up; BSE/MCX standard JSON headers; allowlist `www.nseindia.com`, `www.bseindia.com`, `www.mcxindia.com`. | Weekly Sunday `06:00 IST` + daily `PRE-C11-02` `30 d` coverage check (`verify_coverage`) | `bronze/exchange_files/exchange=NSE/feed=holidays/date={YYYY-MM-DD}/holidays_{YYYY}.json.zst` | Parse per-`(exchange, segment)` holiday dates & `SETTLEMENT_HOLIDAY` rows into `market_holidays` (`EXCLUDE USING gist`); run `jiff 1.1.1` (`tf-core::time`) `America/New_York` offset check (`-4h` -> MCX `23:30 IST`, `-5h` -> `23:55 IST`). | Retain last verified annual calendar in PostgreSQL `market_holidays`; operator enters unscheduled holidays/Muhurat/Saturday DR slots via TOTP-gated `POST /api/v1/rules/overrides`. If `30 d` coverage drops below threshold (`PRE-C11-02`), suspend automatic cron firing. | `P2` on transient weekly fetch fail; **`P0`** if `< 7 d` calendar coverage remains. |
| **9** | **NSE Daily FII/DII Cash & Participant-Wise OI CSV** | `https://nsearchives.nseindia.com/content/nsccl/fao_participant_oi_{DDMMYYYY}.csv` & `https://www.nseindia.com/api/fiidiiTradeReact` | Archive headers for `nsearchives`; cookie warm-up for `fiidiiTradeReact`; allowlist `nsearchives.nseindia.com`, `www.nseindia.com`. | `NSE_CLOSE+240m` (`19:30 IST`, retries until `22:00 IST`) | `bronze/exchange_files/exchange=NSE/feed=fii_dii/date={YYYY-MM-DD}/fao_participant_oi_{DDMMYYYY}.csv.zst` | Verify 4 participant rows (`Client,DII,FII,Pro`) + `Total` sum identity; **mandatory PIT stamp `available_at_ts_ns = {date} 19:30:00 IST`** (invisible during same-day `09:15–15:30` bars); write `silver/exchange_ref/feed=fii_dii/`. | On `403`/`404`: retry up to `22:00 IST`; if still missing, carry forward prior session's FII/DII regime feature with explicit `is_stale_fii_dii = true` flag (bounded staleness `max_staleness = 3 trading days` in C13 `pit_asof_join`). | `P2` on 1-day delay; `P1` if stale `>= 2` consecutive trading days. |
| **10** | **India VIX Daily / Intraday Reference** | Live: Broker WS India VIX index token (`NSE:INDIAVIX:EQ:PERP:0:EQ`); EOD: `https://nsearchives.nseindia.com/content/indices/ind_close_all_{DDMMYYYY}.csv` & `www.nseindia.com/api/allIndices` | Archive headers / cookie warm-up; allowlist `nsearchives.nseindia.com`, `www.nseindia.com`. | Intraday real-time via C01 WS; EOD `16:30 IST` reconciliation | `bronze/exchange_files/exchange=NSE/feed=vix/date={YYYY-MM-DD}/ind_close_all_{DDMMYYYY}.csv.zst` | Verify `Index Name == "India VIX"`, `Closing Index Value in [5.0, 95.0]`, zero NaN; write `silver/exchange_ref/feed=vix/` and feed C06 Macro Regime HMM. | Intraday: failover across all 3 live brokers' index tokens; if all brokers drop VIX, compute synthetic 30-day ATM NIFTY Black-76 implied volatility (`tf-black76`) tagged `BACKFILL_SYNTH`. EOD: fall back to Silver `15:30 IST` closing tick. | `P2` on EOD archive fallback; `P1` if both live VIX and ATM IV unavailable. |
| **11** | **3 Broker Daily Instrument Masters** (`Dhan`, `Zerodha`, `Fyers`) | Dhan: `https://images.dhan.co/api-data/api-scrip-master-detailed.csv`; Zerodha: `https://api.kite.trade/instruments`; Fyers: `https://public.fyers.in/sym_details/{NSE_CM,NSE_FO,BSE_CM,BSE_FO,MCX_COM}.csv` | Direct HTTPS `Accept-Encoding: gzip` (no auth cookies required); allowlist all 3 static asset domains. | `NSE_OPEN-45m` (`08:30 IST`) inside Pre-Market DAG (`HARD_BLOCK` per broker) | `bronze/broker_rest/broker={id}/endpoint=master/date={YYYY-MM-DD}/resp_{ts_ns}_{req_id}.json.zst` | Parse into 6-part canonical `InstrumentId` -> BLAKE3 `InstrumentKey(u64)`; cross-validate `lot_size`, `tick_size_1e4`, `freeze_qty` against C10 `as_of(today)`; atomic upsert into `instrument_master` & `broker_token_map`. | Retry `3` times (`10 s` backoff). If 1 broker's master fails or drifts past `08:55 IST`: isolate and mark that broker `OFFLINE` (preventing bad token routing) while healthy brokers continue trading (`DEGRADED_SUCCEEDED`). Never reuse yesterday's expired weekly tokens. | **`P0`** if any live-certified broker master fails by `08:55 IST` or fails C10 lot cross-check. |
| **12** | **3 Broker Daily Auth Sessions** (TOTP / OAuth via OpenBao) | Dhan (`api.dhan.co`, F&O), Zerodha (`kite.zerodha.com` / `api.kite.trade`, EQ), Fyers (`api-t1.fyers.in`, MCX) | Envoy static whitelisted egress IP (`http://egress:3128` via `app_pools::HttpClientPool`); secrets from OpenBao KV v2 `secret/truefill/c01/brokers/{id}`; RFC 6238 TOTP (`totp-rs 6.0.0`, `rem < 3 s` boundary sleep). | `NSE_OPEN-45m` (`08:30–08:45 IST`) + mid-morning Lane 1 recovery | Metadata only in Valkey `tf:broker:session:{id}`; token exclusively in OpenBao `secret/truefill/c01/sessions/{id}` (`24 h` TTL, purged `00:30 IST`) | Validate session with lightweight `profile()` / `margins()` call; zero raw secrets ever written to Bronze, logs, or Postgres (`app_core::SecretString` / `RedactedText`). | **Strict Anti-CAPTCHA Rule (`ADR-C01-03`):** On HTTP `403`, Cloudflare/Turnstile/reCAPTCHA HTML, or `2` failed attempts (`TF_C01_AUTH_MAX_AUTO_RETRIES = 2`), **halt auto-retries immediately**, mark account `ManualAuthRequired` (`OFFLINE` under C11 `DEGRADED_CONTINUE`), and deliver one-click UI OAuth link (`POST /api/v1/brokers/{id}/manual-auth`). | **`P0`** (direct-fire `< 2 s` via C12 with one-click OAuth callback link). |
| **13** | **Statutory Indian Fee & Union Budget Tax Circular Watch (+ Pure-Rust PDF Extractor)** | SEBI RSS (`https://www.sebi.gov.in/sebirss.xml`), NSE/BSE/MCX transaction-charge circular PDFs, CBDT/Income Tax India circulars (`incometaxindia.gov.in`) | Standard RSS/HTTPS `User-Agent`; allowlist `www.sebi.gov.in`, `www.nseindia.com`, `www.bseindia.com`, `www.mcxindia.com`, `incometaxindia.gov.in`. | Daily `FIXED_IST(19:00)` + `19:15 IST` `JOB_C10_CIRCULAR_PDF_PARSER` + Union Budget Day watch | `bronze/exchange_files/exchange=NSE/feed=corp_actions/date={YYYY-MM-DD}/regulatory_feed_{YYYYMMDD}.xml.zst` (+ `.pdf.zst`) | Pure-Rust `lopdf` / `pdf-extract` (`#![forbid(unsafe_code)]`, zero Python) + keyword/regex filter (`STT`, `CTT`, `Transaction Charges`, `SEBI Turnover`, `Stamp Duty`, `111A`, `112A`, `44AB`, `Lot Size`, `Expiry Day`, `OTR`) generates a **read-only draft diff** in `circular_impact_reports`. **NEVER auto-mutates `bitemporal_fee_schedules` or `bitemporal_tax_rules`!** | On HTTP `403`/scanned PDF/layout change: preserve raw PDF/XML in Bronze untouched, keep current verified C10 bi-temporal fee/tax rows intact, and emit review card for manual TOTP-gated `POST /api/v1/rules/overrides`. | `P1` when a matching statutory circular draft is detected (`requires_human_confirm = true`); `P2` on feed unreachable `> 3 d` or scanned image PDF. |
| **14** | **Jan 31, 2018 FMV Grandfathered Reference List (Sec 112A / 55(2)(ac))** | Official archived NSE & BSE `2018-01-31` cash Bhavcopies (`BhavCopy_NSE_CM_20180131` + `EQ310118_CSV.ZIP`) seeded once into `grandfathered_fmv_20180131` | Offline/verified static seed archive (no daily external polling required); checksum manifest pinned in repo & OpenBao/Bronze. | One-time seed + Monthly 1st `03:00 IST` & pre-C21 FY Lock integrity check | `bronze/exchange_files/exchange=NSE/feed=bhavcopy_cm/date=2018-01-31/fmv_20180131_verified.csv.zst` | Verify exact SHA-256 & BLAKE3 checksum of `grandfathered_fmv_20180131` rows (`ISIN ~ '^IN[A-Z0-9]{10}$'`, `fmv_high_1e4 > 0`, NSE-preferred when listed on both exchanges per Sec 55(2)(ac)). | If any pre-`2018-02-01` equity disposal lacks an `ISIN` match (for example post-2018 demerger/merger ISIN re-issue), C21 flags `MISSING_FMV_2018` and blocks `POST /api/v1/tax/fy/{fy}/lock` (`409 Conflict`) until operator supplies verified FMV via C10 override. | `P1` on missing ISIN FMV during tax rebuild; **`P0`** on unexpected table checksum drift. |
| **15** | **NSE Circular RSS / JSON Watcher** (`NSE_CIRCULAR_RSS`, `m0024`) | `https://www.nseindia.com/api/circulars` & `https://nsearchives.nseindia.com/content/circulars/*` | Cookie warm-up (`www.nseindia.com`), `Accept: application/json`, Envoy allowlist. | `07:30 IST` + hourly `08:30–20:30 IST` (`JOB_C10_CIRCULAR_POLL_HOURLY`) | `bronze/exchange_files/exchange=NSE/feed=circulars/date={YYYY-MM-DD}/nse_circ_*.zst` | Pure-Rust `lopdf` / JSON extractor logs run in `autonomous_rule_updater_runs`, inserts draft diff in `historical_rule_change_events` (`PENDING_HUMAN_REVIEW`; never auto-mutates active rules). | Keep last TOTP-approved `Arc<RulesSnapshot>`; log `DEGRADED_RETRY` on HTTP `403`/`429`; surface P1 review card for manual TOTP verification. | `P1` on new lot/expiry/CAS/fee/STT draft; `P2` on `3` consecutive fetch fails. |
| **16** | **BSE Notice Board Watcher** (`BSE_NOTICE_BOARD`, `m0024`) | `https://www.bseindia.com/markets/MarketInfo/NoticesCirculars.aspx` / JSON API | `Referer: https://www.bseindia.com/`, Envoy allowlist (`1 req/s` cap). | `07:30 IST` + hourly `08:30–20:30 IST` (`JOB_C10_CIRCULAR_POLL_HOURLY`) | `bronze/exchange_files/exchange=BSE/feed=circulars/date={YYYY-MM-DD}/bse_notice_*.zst` | Parses SENSEX/BANKEX lot, expiry, freeze, CAS, & transaction-charge notices into `autonomous_rule_updater_runs` + read-only `historical_rule_change_events` draft rows. | Retain prior verified BSE rules; mark `SCHEMA_DRIFT` in updater log and alert operator on HTML/JSON drift. | `P1` on matching derivative/CAS/fee draft; `P2` on parser drift. |
| **17** | **MCX Circular Feed Watcher** (`MCX_CIRCULAR_FEED`, `m0024`) | `https://www.mcxindia.com/circulars/all-circulars` (JSON endpoint) | `Referer: https://www.mcxindia.com/`, `X-Requested-With: XMLHttpRequest`, Envoy allowlist. | `07:30 IST` + hourly `08:30–20:30 IST` (`JOB_C10_CIRCULAR_POLL_HOURLY`) | `bronze/exchange_files/exchange=MCX/feed=circulars/date={YYYY-MM-DD}/mcx_circ_*.zst` | Detects MCX tender dates, US-DST session adjustments, CTT changes, & margin updates -> `historical_rule_change_events` draft rows. | Preserve active MCX tender & US-DST schedule; block new entries within `T-5` of unverified tender boundary. | `P1` on matching circular; **`P0`** if open MCX contract enters unverified tender. |
| **18** | **SEBI Derivative / Margin Circular Watcher** (`SEBI_MARGIN_WATCHER`, `m0024`) | `https://www.sebi.gov.in/sebirss.xml` + circular PDF downloads | Standard RSS/PDF headers, Envoy allowlist (`0.2 req/s` cap). | `07:30 IST` + hourly `08:30–20:30 IST` + Budget Day watch | `bronze/exchange_files/exchange=SEBI/feed=circulars/date={YYYY-MM-DD}/sebi_circ_*.zst` | Pure-Rust `lopdf` parses PDFs for `STT`, `MIS`, `Peak Margin`, `OTR`, `CAS`, `50:50 Cash`, & `Weekly Expiry` keywords -> `historical_rule_change_events` (`APPROVED_ACTIVE` requires TOTP). | Preserve raw PDF in Bronze on scanned/image PDF; keep prior verified rules active and flag manual review card. | `P1` on matching SEBI derivative/margin/tax draft; `P2` on scanned PDF fallback. |

### 4.4 Operational Runbook: Exchange Bhavcopies, FII/DII & India VIX (Sources 1, 2, 3, 9, 10)
1. **UDiFF ISO 20022 Schema Lock (Sources 1 & 2):** Both NSE and BSE now publish unified ISO 20022 UDiFF Bhavcopy schemas (`TradDt,BizDt,Sgmt,Src,FinInstrmTp,FinInstrmId,ISIN,TckrSymb,SctySrs,XpryDt,FininstrmActlXpryDt,StrkPric,OptnTp,OpnPric,HghPric,LwPric,ClsPric,LastPric,PrvsClsgPric,SttlmPric,OpnIntrst,ChngInOpnIntrst,TtlTradgVol,TtlTrfVal`). The parser hashes the normalized header line before reading row `1`. Any column rename or missing field trips `PRE-C13-05` (`SCHEMA_DRIFT`), leaving the raw `.zip.zst` preserved in Bronze while keeping prior Silver/Gold views completely uncorrupted.
2. **Strict Point-in-Time (`PIT`) Timestamping (Source 9):** NSE publishes daily Participant-Wise OI and FII/DII net cash flows after market close (typically `18:30–19:30 IST`). Every row written into `silver/exchange_ref/feed=fii_dii/` is stamped with `available_at_ts_ns = max(fetch_ts_ns, trading_date 19:30:00 IST)` so [C13](../components/C13_medallion_data_pipeline.md)'s `pit_asof_join` physically prevents same-day `09:15–15:30 IST` strategy bars from reading evening FII/DII flows.
3. **MCX Dual-Close & Tender Guard (Source 3):** Because MCX commodity trading ends at `23:30 IST` during US EDT and `23:55 IST` during US EST, `JOB_MCX_POST_CLOSE_PIPELINE` resolves its trigger dynamically via C10 `MCX_CLOSE+15m`. Tender-period circular dates populate `bitemporal_contract_rules` (`rule_kind = 'MCX_TENDER_SCHEDULE'`), blocking new `Opening` orders on staggered-delivery contracts before tender open.
4. **India VIX Multi-Broker Failover (Source 10):** During live sessions, India VIX streams through C01's multi-broker aggregator across all subscribed accounts. If every broker's index token stalls for `> 5_000 ms`, C01 computes synthetic 30-day ATM NIFTY implied volatility via `tf-black76` tagged `BACKFILL_SYNTH = 3` so [C06 Regime Engine](../components/C06_market_regime_engine.md) stays continuous without feeding `NaN` into the Student-t HMM.

### 4.5 Operational Runbook: SPAN `.spn`, MWPL Ban & Monthly Freeze/Lot Masters (Sources 4, 5, 6)
1. **NCL SPAN `.spn` XML + 3-Broker Margin Calibration (Source 4; [C03 Sub-Spec](../components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md)):** The EOD (`nsccl.{YYYYMMDD}.s.zip`) and 5 intraday (`i1..i5`) SPAN archives contain 16 risk-array scenarios per underlying, decoded in streaming mode via `zip 9.10.1` + `quick-xml 0.37` (`< 20 MB` RAM). On parser success, C03 hot-reloads the new `SpanParamSet` (`RFC-C03-02` via `arc-swap 1.9.5`) without restarting `trading-engine`. If NSE Archives returns HTTP `403` or `404` during morning pre-market:
   - *Day 1–2 Fallback:* Retain prior trading day's SPAN parameters multiplied by `+15%` (`rms.span.stale_fallback_buffer_bps = 1500`) AND invoke each active broker's **Basket Margin REST API** to compute a live calibration scalar `max(local_buffered, broker_basket_margin)`.
   - *Day 3 Hard Stop:* Exceeding `rms.span.max_stale_trading_days = 2` fires a C12 `P0` alert and blocks all new `Opening`/`ScaleIn` F&O orders while allowing `RiskReducing` exits.
2. **Conservative MWPL Ban Guard (Source 5):** If `fo_secban_{DDMMYYYY}.csv` is delayed past `08:45 IST`, C10 automatically carries over yesterday's banned symbols AND promotes every symbol whose prior-day `combineoi` MWPL crossed `>= 85%` into a temporary `SOFT_BAN` state blocking new F&O entries until the official CSV arrives and reconciles `surveillance_lists`.
3. **3-Broker Master Consensus for Lot & Freeze Qty (Source 6):** On NSE `qtyfreeze.xls` or `fo_mktlots.csv` fetch failure or XLS format change, C10 cross-votes `lot_size` and `freeze_qty` across all 3 live broker masters (`Dhan`, `Zerodha`, `Fyers`). Contracts where all available brokers agree and match C10 proceed cleanly; any discrepancy flags `circular_impact_reports` and blocks live entries on that underlying until operator review.

### 4.6 Operational Runbook: Corporate Actions, Holidays, Statutory Circulars & 2018 FMV (Sources 7, 8, 13, 14)
1. **Corporate Action Adjustment Math (Source 7):** Extraordinary dividends (`dividend_1e4 / decl_close_1e4 >= 0.02`), splits (`ratio_num:ratio_den`), bonuses, mergers, demergers (`demerged_cost_bps`), and ticker renames (`ZOMATO -> ETERNAL`) are archived to Bronze and linked to persistent `symbol_lineage.entity_id`. On `ex_date`, C10 updates F&O strike/lot rules and feeds [C21](../components/C21_indian_itr_tax_accounting.md)'s rational FIFO lot cost adjustments with exact half-up integer arithmetic.
2. **US-DST & Special Session Calendar Verifier (Source 8):** Every Sunday at `06:00 IST`, TrueFill reconciles NSE, BSE, and MCX trading and settlement holidays into `market_holidays` (`EXCLUDE USING gist`) and validates `jiff 1.1.1` (`tf-core::time`, replacing `chrono-tz 0.10` / solving `RUSTSEC-2026-0543` while keeping `app-*` on `chrono 0.4`) `America/New_York` transitions across the next 30 trading days (`PRE-C11-02`). Unscheduled state-election holidays, Diwali Muhurat windows, or Saturday DR switchover multi-slots enter through TOTP-gated `POST /api/v1/rules/overrides`.
3. **Human-Confirmed Statutory Fee & Tax Watch (Source 13):** SEBI RSS, exchange transaction-charge circulars, and CBDT/Union Budget updates are **strictly read-only advisory feeds**. Detected changes create a structured diff row in `circular_impact_reports` (`P1` alert) and **never** overwrite `bitemporal_fee_schedules` or `bitemporal_tax_rules` automatically — guaranteeing zero hallucinated tax rates or silent brokerage drift.
4. **Immutable Sec 112A Grandfathering Integrity (Source 14; [C21 Sub-Spec](../components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)):** `grandfathered_fmv_20180131` is seeded once from verified `2018-01-31` NSE/BSE Bhavcopies archived in Bronze. Its full-table BLAKE3/SHA-256 digest is checked on the 1st of every month (`03:00 IST`) and immediately before every C21 FY Lock (`POST /api/v1/tax/fy/{fy}/lock`). Any unexpected modification fires a `P0` tamper alert.

### 4.7 Operational Runbook: 3-Broker Instrument Masters & Anti-CAPTCHA Auth (Sources 11 & 12; [C01 Sub-Spec](../components/subspecs/C01_broker_wire_protocols_and_black76_math.md))
1. **Per-Broker Master Ingestion (`08:30 IST`, Source 11):** Each broker adapter parses its exact native schema (`Dhan` detailed CSV, `Zerodha` flat CSV, `Fyers` 5-segment CSVs) into the 6-part canonical `InstrumentId` -> BLAKE3 `InstrumentKey(u64)`. Every master load verifies `lot_size` and `tick_size_1e4` against C10 `as_of(today)` inside one atomic Postgres transaction updating `instrument_master` and `broker_token_map`.
2. **TOTP Timing & Strict Anti-CAPTCHA Boundary (Source 12):** Pre-market login reads credentials solely from OpenBao KV v2 `secret/truefill/c01/brokers/{broker_account_id}` wrapped in `app_core::SecretString` (re-exported by `tf-core`). Before computing RFC 6238 TOTP (`totp-rs 6.0.0`), the authenticator checks remaining seconds `rem = 30 - (utc_unix_sec % 30)`; if `rem < 3`, it sleeps `(rem + 1) s` so the 6-digit code never expires in flight. If any broker returns HTTP `403`, Cloudflare Turnstile, reCAPTCHA, or `2` auth failures, TrueFill **stops automated retries immediately** (zero CAPTCHA solving or bypass!), marks that single account `ManualAuthRequired` (`OFFLINE`) so healthy peer brokers continue under C11 `DEGRADED_CONTINUE`, and sends a direct-fire `< 2 s` `P0` alert containing the one-click manual OAuth URL (`POST /api/v1/brokers/{id}/manual-auth`). Daily session tokens in `secret/truefill/c01/sessions/{broker_account_id}` auto-purge at `00:30 IST`.

---

## 5. Failure Containment, Observability SLOs & Replay Guarantees

### 5.1 End-to-End Idempotency & Replay Contract
1. **NATS Message Deduplication:** Every JetStream publish sets `Nats-Msg-Id` deterministically (for example `c08-fill-{mode}-{broker_account_id}-{broker_fill_id}` or `c12-alert-{dedup_key}-{bucket}`), ensuring network retries within `duplicate_window` (`2–5 min`) produce zero duplicate messages.
2. **PostgreSQL Job Idempotency:** Every C11 job carries a unique `idempotency_key` (for example `dag:pre_market:NSE:2026-12-28` or `updater:nse_bhavcopy_fo:2026-12-28`). Re-triggering an already succeeded updater is a clean no-op unless explicitly replayed via `POST /api/v1/jobs/dlq/{dlq_id}/replay` with a fresh suffix.
3. **NATS / Valkey Outage Degradation (`PRE-C11-07`):** If `truefill-nats` or `truefill-redis` suffers a transient restart, C11 workers automatically fall back to direct PostgreSQL `FOR UPDATE SKIP LOCKED` polling (`100 ms` Lane 1, `500 ms` Lane 2, `2_000 ms` Lane 3), guaranteeing zero missed pre-market or EOD jobs.
4. **Poison-Pill Quarantine:** Any job crashing `3` consecutive times without advancing `checkpoint_json` is marked `poison_pill = true` inside `job_dlq`, halting infinite crash loops and alerting the operator via C12 (`P1` for Lanes 1–2, `P3` for Lane 3).

### 5.2 Key Prometheus Metrics & Alertmanager Bridges
| Metric Name | Owner | Target / Alert Threshold | Alertmanager -> C12 Severity |
|---|---|---|---|
| `tf_nats_stream_bytes_ratio{stream}` | C13 / NATS | `> 0.85` on any `DiscardNew` stream | **`P0`** (immediate consumer drain required) |
| `tf_c13_bronze_ring_fill_ratio` | C13 | `>= 0.80` (`104_857 / 131_072` frames -> emergency spill WAL) | **`P0`** (NVMe write stall detected) |
| `tf_c11_job_claim_latency_ms{lane="1"}` | C11 | p99 `>= 250 ms` | `P1` (`event-worker` Lane 1 saturation) |
| `tf_c11_lane3_active_during_market` | C11 | `== 1` after `08:46 IST` on NSE trading day | **`P0`** (Lane 3 preemption violation) |
| `tf_c11_dlq_unreplayed_total{lane}` | C11 | `> 0` (`lane` 1–2) / `>= 3` (`lane` 3) | `P1` (Lanes 1–2) / `P3` (Lane 3) |
| `tf_updater_freshness_age_sec{source}` | C10 / C13 | Exceeds source SLA (`08:45 IST` ban/master/SPAN; `20:30 IST` Bhavcopy) | `P0` (master / `> 2d` SPAN) / `P1` (others) |
| `tf_updater_schema_drift_total{source}` | C13 | `> 0` (`PRE-C13-05` header mismatch) | `P1` (raw Bronze preserved; parser halted) |
| `tf_lakehouse_nvme_free_pct` | C13 | `< 20.0%` (`P1` + prune check) / `< 15.0%` (Lane 3 pause) | `P1` (`< 20%`) / **`P0`** (`< 15%`) |

### 5.3 C12 Alert Severity Routing, Direct-Fire & Quiet-Hours Matrix
Every event emitted onto `tf.alerts.emit.{p0|p1|p2|p3}` passes through [C12](../components/C12_notification_alerting_engine.md)'s compile-time `RedactedText` 8-class secret scrubber before persistence or network dispatch:

| Severity | Delivery Latency Target | Dispatch Path & Failover Order | Repeat & Quiet-Hours Behavior | Typical Triggers From Updaters & Jobs |
|---|---|---|---|---|
| **`P0` Critical** | `< 2 s` direct-fire (`< 5 s` failover) | Direct-fire bypass (parallel to `TF_JOBS_ALERTS`) -> `Telegram -> PWA Push -> ntfy -> Email -> Webhook` | **Ignores C10 quiet hours**; repeats every `120 s` until `tf.alerts.ack`; bypasses UI `150 ms` WS conflation (`0 ms`). | Broker auth CAPTCHA/failure, master sync fail at `08:55 IST`, SPAN `> 2 d` stale, `DiscardNew` stream `> 85%`, NVMe `< 15%`, Sunday restore checksum mismatch, ITM expiry trap. |
| **`P1` Actionable** | `< 15 s` via C11 Lane 1 | `Telegram -> PWA Push -> Discord/Slack -> Email` | Ignores quiet hours during market/pre-market; coalesces burst keys via `tf:notify:coalesce:*`. | Exchange `SCHEMA_DRIFT`, Bhavcopy missing past `20:30 IST`, MWPL ban delayed past `08:45 IST`, C18 Promotion Dossier ready, SEBI/Budget circular draft detected, quarterly Advance Tax due. |
| **`P2` Advisory** | `< 60 s` via C11 Lane 1 | `PWA Push -> Discord/Slack` (buffered into digest during quiet hours) | Respects C10 quiet hours (`22:00–07:30 IST` on non-MCX days). | Transient `404` retried cleanly, `> 5%` SPAN drift, Lane 3 `SIGKILL` preemption, FII/DII 1-day delay. |
| **`P3` Digest** | Scheduled card (`09:00` / `15:45` / Sun `18:00 IST`) | Buffered in `notification_digest_buffer` -> `Telegram + PWA + Email` | Strictly suppressed during quiet hours; zero phone buzz. | Pre-market green-light card, EOD PnL summary, `C17_ZERO_WINNERS_REPORT`, weekly C10 Circular Radar & C08 post-mortem. |

---

## 6. Cross-Cutting Verification Checklist
- [ ] All 7 NATS JetStream streams boot via idempotent reconciliation with `DiscardNew` verified on `TF_BROKER_EVENTS`, `TF_KERNEL_WAL`, `TF_OMS_LEDGER`, and `TF_GOVERNANCE_RISK`.
- [ ] NATS ACL integration test confirms `tf_autofactory_nats` receives authorization error on publish to `tf.oms.events.live`, `tf.oms.live.orders`, and `tf.governance.cert.sign`.
- [ ] C11 preemption drill verifies `08:40 IST` C17 soft-stop, `08:45 IST` Lane 3 cooperative pause (`<= 30 s` grace), and immediate pause on injected `MEMORYPRESSURE_CRITICAL` and `tf:lakehouse:disk:free_pct = 14.5`.
- [ ] All 18 external updaters (`14` core feeds + `4` circular watchers #15–#18) archive raw responses to Bronze before parsing, enforce `PRE-C13-05` schema drift protection, respect strict anti-CAPTCHA non-bypass rules, and execute documented fallbacks under fault-injected HTTP `403`/`404` tests.
- [ ] FII/DII and corporate-action updaters stamp exact `available_at_ts_ns` (`19:30:00 IST` for EOD FII/DII) and pass C13 `pit_asof_join` zero-leakage validation.

---

## 7. Cross-Cutting Traversal
- **Sibling Pillars:** [Database & Schema Design](DATABASE_AND_SCHEMA_DESIGN.md) | [API Design & Contracts](API_DESIGN_AND_CONTRACTS.md) | [Solo-Ops Runbook & Disaster Recovery](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Public Libraries (`LIB-00..04`):** [Libraries Registry (LIB-00)](libraries/README.md) ([LIB-01 Lakehouse & Apple Silicon](libraries/LIB_01_lakehouse_compute_and_apple_silicon.md) · [LIB-02 ML & Quant Math](libraries/LIB_02_ml_statistics_and_quant_math.md) · [LIB-03 Brokers, Wire & Security](libraries/LIB_03_brokers_wire_security_and_formats.md) · [LIB-04 Scaffold, UI & Ops](libraries/LIB_04_scaffold_runtime_ui_and_ops.md))
- **Master Docs:** [Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)
- **Primary Event & Job Owners:** [C01](../components/C01_broker_gateway_market_data.md) | [C03](../components/C03_indian_rms_span_charges.md) | [C08](../components/C08_decision_ledger_post_exit_rl.md) | [C10](../components/C10_bitemporal_market_rules_ledger.md) | [C11](../components/C11_resumable_job_workflow_engine.md) | [C12](../components/C12_notification_alerting_engine.md) | [C13](../components/C13_medallion_data_pipeline.md) | [C17](../components/C17_autonomous_alpha_loop.md) | [C19](../components/C19_failsafe_kill_switch.md) | [C21](../components/C21_indian_itr_tax_accounting.md)
- **Implementation Plan & Bead Ledger:** [Implementation Plan](../implementation_plan/README.md) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Recursive Component Sub-Specs:** [C01 Wire & Black-76](../components/subspecs/C01_broker_wire_protocols_and_black76_math.md) | [C02 OMS FSM & STP](../components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) | [C03 SPAN & Charges](../components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md) | [C04 Causal & Gauntlet](../components/subspecs/C04_causal_features_ir_and_gauntlet_math.md) | [C05/C06/C07 ML, Regime & PosMgmt](../components/subspecs/C05_C06_C07_ml_regime_position_math.md) | [C08/C14/C17 Ledger, Registry & AutoFactory](../components/subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) | [C09 TFWL WAL & Replay](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) | [C10/C11/C12/C13 Rules, Jobs, Alerts & Lakehouse](../components/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [C15/C20 Apple Silicon & Chaos](../components/subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) | [C18/C19 Crypto & Flatten](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) | [C21 FIFO, 112A & CA Pack](../components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)
