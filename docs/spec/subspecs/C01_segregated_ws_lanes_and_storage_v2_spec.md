# C01 / C13 Sub-Spec — 4 Segregated Broker Lanes & Top-20 Intraday Storage Budget (`ADR-C13-07`)

[Home](../../README.md) | [C01 Broker Gateway](../components/C01_broker_gateway_market_data.md) | [C13 Lakehouse](../components/C13_medallion_data_pipeline.md) | [C22 Screener](../components/C22_autonomous_instrument_screener.md) | [C23 Analytics](../components/C23_data_analytics_and_readiness.md) | [ADRs & RFCs](../../adr/ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Sub-Spec ID** | `SUB-C01-LANES-STORAGE-V2` |
| **Governing Components** | [C01](../components/C01_broker_gateway_market_data.md), [C13](../components/C13_medallion_data_pipeline.md), [C09](../components/C09_unified_deterministic_kernel.md), [C22](../components/C22_autonomous_instrument_screener.md), [C23](../components/C23_data_analytics_and_readiness.md) |
| **Governing Decisions** | `ADR-C01-05`, `RFC-C01-03`, `ADR-C13-06` *(budget superseded by **`ADR-C13-07`**)*, `ADR-C16-05` (`RACE-23`, `RACE-24`) |
| **Database Migration** | `m0023` (`ws_lane_assignments`, `ws_lane_failover_events`) + `m0024` (**`18` migrations `m0007..m0024`, `120` unique tables total**) |
| **Global Metrics** | `106` `.md` docs · `24` components · `22` `crates/tf-*` · `93` ADRs · `58` RFCs · `26` races (`RACE-01..RACE-26`) · `20` C20 Chaos Drills (`D01..D20`) · **`~15 GB/yr` live / `~29 GB` 5-yr / `<= 45 GB` cap (`256 GB` SSD)** · `370` beads · `102` Paper screens |
| **Status** | Accepted — **100% v1 Mandatory Scope** |

---

## 1. Plain-English Objective

Mixing live order-critical quotes, peer failover feeds, bulk option-chain archival, and REST historical backfills on one shared WebSocket socket or thread pool causes **head-of-line blocking**: a 52-symbol expiry-day option-chain burst delays your active stop-loss tick or private order-fill notification. Simultaneously, retaining unchanged L5 quote repeats and deep far-OTM wings forever bloats single-host SSD storage (`ADR-C13-07` carries forward `ADR-C13-06` lossless compaction mechanics into the honest **`~15.0 GB/yr` live / `~29.0 GB` 5-yr / `<= 45 GB` cap** Top-20 budget).

This sub-spec locks in two v1 foundations:
1. **4 Strictly Segregated Broker Lanes (`ADR-C01-05`, `RFC-C01-03`):** Dedicated sockets, SPSC rings, reader tasks, and backpressure shedding policies across `Dhan`, `Zerodha`, and `FYERS`, guaranteeing zero head-of-line interference against live execution.
2. **Honest Top-20 Storage Budget (`ADR-C13-07`, carrying forward `ADR-C13-06` codecs):** Lossless `DeltaTickDedup`, `>90d` outer-wing option aging (`ATM ± 10` → `ATM ± 6` full L5), cold `>180d` `ZSTD(19)` + `DELTA_BINARY_PACKED` + `BYTE_STREAM_SPLIT` + `Float16` non-monetary columns, `0 GB` permanent Gold features, and on-the-fly Black-76 L5 synthesis for `2021–2024` cold data — **`~15.0 GB/yr` live + `~14.0 GB` cold 4-yr = `~29.0 GB` 5-yr bootstrap (`<= 45 GB` ceiling on `256 GB` SSD)**.

---

## 2. Verified Official Broker Limits & Entitlement Matrix

| Capability | **Zerodha Kite Connect** (`Zerodha=2`, NSE/BSE EQ) | **DhanHQ v2** (`Dhan=1`, NFO/BFO F&O) | **FYERS API v3** (`Fyers=3`, MCX COM) |
|---|---|---|---|
| **Locked Execution Segment** | `NSE/BSE Cash Equities (EQ)` | `NSE/BSE Equity & Index F&O (NFO/BFO)` | `MCX Commodities (COM)` |
| **WebSocket Capacity (Total)** | `3` WS connections × `3,000` tokens (`9,000` max) | `5` L5 WS connections × `5,000` tokens (`25,000` max, `100` syms/request message) + `1` **20-Level Depth WS** (`wss://depth-api-feed.dhan.co/twentydepth`, `50` instruments) | Plan-tiered across all connections: **Standard = `100` DataSocket symbols + `1` TBT 50-depth symbol**; **FYERS Prime = `5,000` DataSocket symbols + `15` TBT symbols across `3×5` sockets** |
| **Private Order/Trade WS** | Binary order postback on Kite WS | Dedicated Dhan live order update WS | Separate **General WebSocket** for private Order/Trade/Position updates |
| **REST Order Limits** | **`10 ord/s`**, `400/min`, `5,000/day` (**MPP + static IP**) | **`10 ord/s`**, **`20 non-trade/s`**, **`250/min`**, **`1,000/hr`**, **`7,000/day`** | **`10 ord/s`**; **`200/min` Std / `500/min` Prime**; **`100k/day` Std / `500k/day` Prime** (`80%` per-min guard vs **3-breach/day ban**) |
| **REST Historical / Data Limits** | Historical **`3 hist/s`** (budget `<= 2/s`); Quote **`1 quote/s`** (`500` syms/batch) | Data `5/s`, `100,000/day` (budget `<= 3/s`, 5-yr intraday + OI + expired rolling options); Option Chain `1/3s` (`10` scrips/`8s`) | **Standard:** `5/s`, `200/min` (`80%` guard `<= 160/min`), `100k/day`; **FYERS Prime:** `10/s`, `500/min` (`80%` guard `<= 400/min`), `500k/day` |
| **SEBI Retail Algo Envelope** | **`< 10 ord/s`** · **`OTR <= 35:1` hard / `<= 20:1` target** | **`< 10 ord/s`** · **`OTR <= 35:1` hard / `<= 20:1` target** | **`< 10 ord/s`** · **`OTR <= 35:1` hard / `<= 20:1` target** |
| **Active Live Symbol Allocation** | **`20` Zerodha EQ MIS** (`<= 52` total active across 3 brokers) | **`4` Dhan Index Chains + `16` Dhan Stock F&O** | **`12` Fyers MCX COM** (zero CAS/overnight ticks stored as tradable) |
| **`HIST_BACKFILL` Safe Budget** | `<= 2/s` | `<= 3/s` | `<= 4/s` (Standard) / `<= 7/s` (Prime) |
| **Startup Plan-Tier Auto-Detect** | Fixed Kite Connect v3 entitlement | Fixed DhanHQ v2 + 20-Depth check | Auto-probed at boot (`STANDARD` vs `PRIME`) |

---

## 3. Architecture of the 4 Segregated Broker Lanes (`ADR-C01-05`)

```mermaid
flowchart TB
    subgraph BROKERS["Verified Broker Endpoints (Dhan=1 | Zerodha=2 | Fyers=3)"]
        DH["DhanHQ v2 (5x L5 WS + 20-Depth WS + Order WS)"]
        ZK["Zerodha Kite v3 (3x WS + Postback)"]
        FY["FYERS v3 (DataSocket + TBT + General Order WS)"]
    end

    subgraph LANES["4 Strictly Segregated Broker Lanes (Dedicated Socket + SPSC + QoS)"]
        L1["LANE 1: EXEC_HOT (P0 Zero-Drop | QOS_CLASS_USER_INTERACTIVE)"]
        L2["LANE 2: QUORUM_PEER (P1 Read-Only Failover | Watermark RACE-23)"]
        L3["LANE 3: ARCHIVE_BULK (P2 Sheds First | <=52 Active Top-20 + 30 Tier-B)"]
        L4["LANE 4: HIST_BACKFILL (P3 Off-Peak REST | Auto-Pause on Reconnect)"]
    end

    subgraph CONSUMERS["Deterministic Downstream Planes"]
        C09["C09 Kernel (P-Core step Loop)"]
        C02["C02 OMS (Order Updates & Disaster SL-L)"]
        C13B["C13 Bronze + Silver DeltaTickDedup"]
        C13R["C13 Backfill & Cold Reconciler"]
    end

    DH -->|"Active F&O Underlying + Hedges + Order WS"| L1
    ZK -->|"Active EQ Underlying + Postback"| L1
    FY -->|"Active MCX Underlying + General Order WS"| L1

    ZK -.->|"Read-Only L5 Peer (EQ/NFO)"| L2
    DH -.->|"Read-Only L5 Peer (EQ/NFO/MCX)"| L2
    FY -.->|"Read-Only L5 Peer (MCX)"| L2

    DH -->|"Option Chains + 20-Depth Top-5"| L3
    ZK -->|"Tier-A/B EQ Snapshots"| L3
    FY -->|"Plan-Tiered MCX Chains"| L3

    DH & ZK & FY -->|"Rate-Budgeted REST Historical"| L4

    L1 -->|"0-Alloc SpscRing128"| C09
    L1 -->|"Priority Order Stream"| C02
    L2 -->|"Monotonic Watermark Switch (<50ms)"| C09
    L3 -->|"Lossy Shed First Under Pressure"| C13B
    L4 -->|"Pauses on EXEC_HOT Storm"| C13R
```

### 3.1 Lane Isolation & Operational Guarantees

| Lane | Priority & OS QoS | Subscriptions & Traffic | Socket / Buffer Tuning | Backpressure & Shedding Policy |
|---|---|---|---|---|
| **`EXEC_HOT`** | `P0` — `QOS_CLASS_USER_INTERACTIVE` (`0x21`) P-core reader task | **`<= 52` active Top-20 conviction intraday MIS symbols** across 3 brokers (`20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX, `ADR-C16-05`) + protective hedges + private order/trade/position updates (incl. FYERS **General WebSocket**) | Dedicated socket; `SO_RCVBUF` tuned (`4 MiB`), `TCP_NODELAY = true`, dedicated `SpscRing128` (`16,384` slots) | **Zero drop.** Zero CAS/overnight ticks captured as tradable. Never shares lock, mutex, or queue with `ARCHIVE_BULK` or `HIST_BACKFILL`. Any socket stall triggers immediate `QUORUM_PEER` promotion (`< 50 ms`). |
| **`QUORUM_PEER`** | `P1` — `QOS_CLASS_USER_INITIATED` | Cross-broker read-only L5 peer feed (`Dhan+Zerodha` on EQ/NFO, `Fyers+Dhan` on MCX) mirroring `EXEC_HOT` active instruments | Dedicated peer socket (`SO_RCVBUF` `2 MiB`), dedicated peer watermark ring | Promotes to active feed inside `< 50 ms` on `EXEC_HOT` silence `>= 500 ms` or TCP RST, enforcing **strict monotonic sequence watermark (`RACE-23`)** so stale/replayed ticks from a lagging peer cannot regress `exchange_ts_ns` or `seq_no`. |
| **`ARCHIVE_BULK`** | `P2` — `QOS_CLASS_UTILITY` | **`<= 52` active Top-20 symbols** (`20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX) + `30` Tier-B option chains & depth snapshots for Bronze/Silver capture, backtesting, and ML gathering | Separate socket pool (`0.90` headroom cap); uses **Dhan 20-Depth WS** (`50` instruments) top-5 extraction for Tier-A high-liquidity strikes | **Sheds FIRST** under CPU `> 80%`, RAM `> 80%`, or ring depth `> 75%` (drops Tier-B snapshots before Tier-A outer wings). **Never touches `EXEC_HOT` or `QUORUM_PEER`.** |
| **`HIST_BACKFILL`** | `P3` — `QOS_CLASS_BACKGROUND` | Off-peak / rate-budgeted REST historical fetcher (gaps, expired rolling options, Bhavcopy corroboration) | Token-bucket HTTP client via Envoy static egress proxy | Zerodha `<= 2/s`, Dhan `<= 3/s`, FYERS `<= 4/s` (Standard) / `<= 7/s` (Prime). **Automatically pauses** whenever `EXEC_HOT` enters reconnect storm or emits `>= 2` reconnects within `60 s`. |

### 3.2 `RACE-23` — Monotonic Sequence Watermark Failover Proof
During a `< 50 ms` failover from `EXEC_HOT` (primary broker $B_1$) to `QUORUM_PEER` (peer broker $B_2$):
1. Each instrument tracks `last_accepted_watermark = (exchange_ts_ns, monotonic_lane_epoch, seq_no)`.
2. When `EXEC_HOT` stalls (`now_mono - last_recv_mono >= failover_threshold_ms`), aggregator bumps `monotonic_lane_epoch += 1`, inserts a row into `ws_lane_failover_events`, and marks `active_source = QUORUM_PEER`.
3. Any tick arriving from `QUORUM_PEER` (or late packet from recovering `EXEC_HOT`) with `tick.exchange_ts_ns < last_accepted_watermark.exchange_ts_ns` is **deterministically dropped** (`tf_broker_failover_stale_dropped_total += 1`).
4. Fail-back from `QUORUM_PEER` to recovered `EXEC_HOT` requires `3` consecutive clean non-outlier ticks advancing strictly past `last_accepted_watermark`, bumping `monotonic_lane_epoch += 1` again (zero flapping via `30 s` hysteresis cooldown).

### 3.3 Broker-Specific Lane Wiring Rules
- **FYERS Plan-Tier Auto-Detection (`STANDARD` vs `PRIME`):** At `08:30 IST` boot, C01 probes FYERS account entitlement metadata and writes the detected tier into `ws_lane_assignments.plan_tier`.
  - **`STANDARD`:** Allocates `<= 100` DataSocket symbols (`EXEC_HOT` + `QUORUM_PEER` first; remaining slots to Tier-A MCX active expiry) and `1` TBT 50-depth symbol (pinned to the active MCX underlying), capping `HIST_BACKFILL` at **`<= 4/s`** (`50/min`, `5,000/day`).
  - **`PRIME`:** Allocates up to `5,000` DataSocket symbols (`3×5` socket shards) and `15` TBT symbols (active underlying + near ATM strikes), raising `HIST_BACKFILL` budget to **`<= 7/s`** (`500/min`, `500,000/day`).
- **Dhan 20-Level Depth Top-5 Extraction:** On `wss://depth-api-feed.dhan.co/twentydepth` (`code=41` Bid / `code=51` Ask, `12 B` header + `320 B` = `332 B`, up to `50` instruments), `dhan.rs` extracts top-5 levels (`levels[0..5]`) in O(1) directly into canonical 256-byte `TickL5` for `ARCHIVE_BULK` / `EXEC_HOT` while retaining 20-level micro-liquidity imbalance (`obi_l20_bps`) as an optional sideband summary for C04/C05 without bloating `TickL5`.
- **FYERS General WebSocket Private Order Stream:** Dedicated TLS connection inside `EXEC_HOT` carrying exclusively private Order/Trade/Position callbacks. Completely isolated from DataSocket reconnect loops and TBT bursts, keeping fill acknowledgment delivery `< 5 ms`.

---

## 4. Database Schema DDL (`m0023` Lane Tables)

The following two tables are created inside migration `crates/app-migrations/src/m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` (`2` of `8` new tables in `m0023`, which brought schema to `17` migrations / `112` tables prior to `m0024`; current repo baseline is **`18` migrations `m0007..m0024` and `120` unique tables**):

```sql
CREATE TABLE ws_lane_assignments (
    assignment_id       UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    broker_id           SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)), -- 1=Dhan, 2=Zerodha, 3=Fyers
    broker_account_id   UUID NOT NULL,
    lane_kind           TEXT NOT NULL CHECK (lane_kind IN (
                            'EXEC_HOT', 'QUORUM_PEER', 'ARCHIVE_BULK', 'HIST_BACKFILL'
                        )),
    socket_shard_idx    SMALLINT NOT NULL CHECK (socket_shard_idx >= 0),
    plan_tier           TEXT NOT NULL DEFAULT 'DEFAULT' CHECK (plan_tier IN ('DEFAULT', 'STANDARD', 'PRIME')),
    os_qos_class        TEXT NOT NULL CHECK (os_qos_class IN (
                            'USER_INTERACTIVE', 'USER_INITIATED', 'UTILITY', 'BACKGROUND'
                        )),
    is_private_order_ws BOOLEAN NOT NULL DEFAULT FALSE,
    is_dhan_20depth_ws  BOOLEAN NOT NULL DEFAULT FALSE,
    instrument_key      BIGINT, -- NULL for HIST_BACKFILL or private order-stream wildcard
    tier_label          TEXT CHECK (tier_label IN ('PINNED_ACTIVE', 'TIER_A', 'TIER_B', 'REST_BUDGET')),
    max_rps_budget      NUMERIC(5,2) NOT NULL DEFAULT 0 CHECK (max_rps_budget >= 0),
    shed_priority       SMALLINT NOT NULL CHECK (shed_priority BETWEEN 0 AND 3), -- 3=sheds first, 0=never sheds
    assigned_epoch      BIGINT NOT NULL CHECK (assigned_epoch >= 1),
    active              BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at_ns       BIGINT NOT NULL,
    UNIQUE (broker_account_id, lane_kind, socket_shard_idx, COALESCE(instrument_key, 0))
);
CREATE INDEX idx_ws_lane_active_broker ON ws_lane_assignments (broker_id, lane_kind, active) WHERE active = TRUE;

CREATE TABLE ws_lane_failover_events (
    failover_id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date            DATE NOT NULL,
    instrument_key          BIGINT NOT NULL,
    from_broker_id          SMALLINT NOT NULL CHECK (from_broker_id IN (1, 2, 3)),
    to_broker_id            SMALLINT NOT NULL CHECK (to_broker_id IN (1, 2, 3)),
    from_lane               TEXT NOT NULL CHECK (from_lane IN ('EXEC_HOT', 'QUORUM_PEER')),
    to_lane                 TEXT NOT NULL CHECK (to_lane IN ('EXEC_HOT', 'QUORUM_PEER')),
    monotonic_lane_epoch    BIGINT NOT NULL CHECK (monotonic_lane_epoch >= 1),
    watermark_exchange_ns   BIGINT NOT NULL,
    switchover_latency_us   INTEGER NOT NULL CHECK (switchover_latency_us >= 0),
    stale_ticks_dropped     INTEGER NOT NULL DEFAULT 0 CHECK (stale_ticks_dropped >= 0),
    trigger_reason          TEXT NOT NULL CHECK (trigger_reason IN (
                                'SOCKET_STALL_500MS', 'TCP_RST', 'OUTLIER_DEMOTION', 'FAILBACK_RECOVERED', 'MANUAL_OVERRIDE'
                            )),
    ts_ns                   BIGINT NOT NULL
);
CREATE INDEX idx_ws_failover_date_inst ON ws_lane_failover_events (trading_date DESC, instrument_key, ts_ns DESC);
```

---

## 5. Honest Top-20 Storage Budget (`ADR-C13-07`, Carrying Forward `ADR-C13-06` Codecs)

`ADR-C13-07` (**`~15.0 GB/yr` live + `~14.0 GB` cold `2021–2024` = `~29.0 GB` 5-yr bootstrap, `<= 45 GB` ceiling on `256 GB` SSD**) supersedes the earlier `~14 GB/yr` (`ADR-C13-06`) and `~20 GB/yr` (`ADR-C13-05`) estimates while preserving all three lossless-where-it-matters compression mechanics introduced in `ADR-C13-06`:

### 5.1 Three New Compression & Aging Mechanisms

1. **Lossless `DeltaTickDedup` (Silver Hot/Warm Ingest):**
   - Many broker WS frames repeat identical L5 prices and quantities with only an updated local arrival timestamp or heartbeat flag.
   - `DeltaTickDedup` skips writing exact repeated `(bid_px[0..4], bid_qty[0..4], ask_px[0..4], ask_qty[0..4], ltp, oi)` snapshots while **strictly preserving**: (a) every trade volume tick (`volume_t > volume_{t-1}` or `ltq > 0`), (b) periodic heartbeat frames (`<= 1,000 ms` max silence gap inside active `CONTINUOUS`), (c) state-transition flags (`CROSSED`, `LOCKED`, `PRE_OPEN`), and (d) an updated `blake3` partition seal + `dedup_skipped_count` footer metadata for exact auditability.
   - Measured Silver tick-row reduction: **`~26%–32%`** with **zero information loss** on orderbook transitions, fills, or queue depletion math.

2. **`>90d` Outer-Wing Option Aging (`ATM ± 10` → `ATM ± 6` Full L5):**
   - Active and recent (`<= 90d`) Tier-A options keep full L5 depth across `ATM ± 10` (`21` strikes × CE/PE = `42` contracts/expiry).
   - Once an option partition ages **`> 90` days** (and holds zero open positions, active C14/C18 pins, or pending promotion backtests):
     - **`ATM ± 6` (`13` strikes × CE/PE = `26` contracts/expiry)** retains **100% full lossless `CompactL5Codec v2` forever**.
     - **Outer wings (`|strike_offset| in 7..=10`, `16` contracts/expiry)** roll down atomically (`_staging/` → `fsync` → footer/row-count & Blake3 verify → `rename()`) to **`1m CompactL1Summary`** (BBO + 5-level imbalance + spread + OHLCV + OI + IV).
   - Eliminates `~38%` of deep-wing illiquid option L5 storage past 90 days while keeping 100% full L5 fidelity across every traded `ATM ± 6` strike forever.

3. **Cold `>180d` `ZSTD(19)` + `DELTA_BINARY_PACKED` + `BYTE_STREAM_SPLIT` + `Float16`:**
   - Nightly `02:30 IST` cold compaction rewrites unpinned partitions older than `> 180` days using:
     - **`ZSTD(level=19)`** (maximum lossless compression dictionary ratio; reads remain `< 550 ms` cold / `< 120 ms` warm on Apple Silicon hardware decompressors),
     - **`DELTA_BINARY_PACKED`** on all monotonic timestamps, tick-quantized prices, spreads, and lot-multiple quantities,
     - **`BYTE_STREAM_SPLIT` + `Float16`** exclusively on bounded **non-monetary** analytics/Greeks/ratios (`iv`, `delta`, `gamma`, `vega_1pct`, `theta_day`, `rho_1pct`, `obi_l5_*`, `real_tick_ratio`, `svi_residual_iv`, clamped finite to `±65504.0`, `NaN` rejected).
   - **Strict Monetary Boundary (`ARCH-02` untouched):** ALL prices (`Price(i64)`), strikes, cash, margins, fees, taxes, and GEX (`Int64` paise) remain **100% lossless integer**.

### 5.2 Annualized Storage Budget Proof (`ADR-C13-07` Honest Top-20 Baseline vs Historical `ADR-C13-06` `~14 GB/yr`)

| Storage Component (`ADR-C13-07` Canonical Baseline) | Active Symbols / Scope | Annual / Total Footprint | Notes |
|---|---|---|---|
| **Zerodha EQ MIS Live Capture** | `20` active symbols | **`~3.2 GB/yr`** | Zero CAS/overnight ticks captured as tradable |
| **Dhan Index Option Chains Live Capture** | `4` index chains | **`~7.0 GB/yr`** | `ATM ± 6` full L5 permanent; `>90d` outer wings aged to `1m CompactL1Summary` |
| **Dhan Stock F&O Live Capture** | `16` active symbols | **`~2.4 GB/yr`** | `DeltaTickDedup` + `CompactL5Codec v2` |
| **Fyers MCX COM Live Capture** | `12` active symbols | **`~2.4 GB/yr`** | Contiguous non-agri window only (MCX pre-open blocked) |
| **Total Live Annual Capture** | **`<= 52` active symbols** | **`~15.0 GB/yr`** (`~42–60 MB/trading day`) | Supersedes prior `ADR-C13-06` `~14 GB/yr` & `ADR-C13-05` `~20 GB/yr` |
| **`2021–2024` Cold Bootstrap** | 1m OHLCV + Bhavcopy + EOD OI | **`~14.0 GB`** (`~3.5 GB/yr × 4`) | On-the-fly Black-76 L5 synthesis = **`0 GB`** pre-expanded synthetic ticks |
| **5-Year Rules Corpus + PG Metadata + Gold Rolling** | C10 corpus + C21/rollups + virtualized indicators | **`< 25 MB` + `< 120 MB/yr` + `0 GB`** | `Gold` rolling features recomputed on-the-fly (`< 15 ms/yr`) |
| **Total 5-Year Bootstrap & Local SSD Cap** | `256 GB` NVMe SSD baseline | **`~29 GB` 5-yr / `<= 45 GB` cap** | Preserves `>= 211 GB` free for OS, Docker, PG WAL & scratch |

*Historical comparison rows preserved below for audit lineage (`ADR-C13-05` → `ADR-C13-06`):*

| Storage Layer | Historical Prior (`ADR-C13-05`) | Historical (`ADR-C13-06`) | Primary Reduction Mechanism |
|---|---|---|---|
| **Silver Layer** (Tier-A/B `CompactL5Codec v2` + `1m CompactL1Summary` + bars + gap descriptors) | `~17.2 GB/yr` | **`~11.8 GB/yr`** (`-31.4%`) | `DeltaTickDedup` + `>90d` outer-wing aging (`ATM ± 10` → `ATM ± 6` full L5) + `>180d` `ZSTD(19)` |
| **Gold Layer** (option chains, regime vectors, RL trajectories; virtualized rolling indicators `0 B`) | `~2.8 GB/yr` | **`~2.0 GB/yr`** (`-28.6%`) | `>180d` `ZSTD(19)` + `BYTE_STREAM_SPLIT` + `Float16` non-monetary columns |
| **Permanent PG 17 Records** (C21 tax + C23 rollups + `m0023` audit summaries; `90d` cold offload) | `< 150 MB/yr` | **`< 120 MB/yr`** (`< 0.12 GB/yr`) | Compact integer rollups; terminal telemetry/logs offloaded after `90d` |
| **Total Annual Steady-State Growth** | `~20.0 GB/yr` *(prior)* | **`~14.0 GB/yr`** (`~13.92 GB/yr`) | **`-30%` reduction vs `~20 GB/yr`** |
| **256 GB Free SSD Runway** (`~115–125 GB` active cap, keeping `>= 50%` free for OS/Docker/PG/WAL) | `5+` yrs | **`8+` yrs** (`8 × 14 = 112 GB <= 125 GB`) | Leaves `>= 131 GB` free headroom |
| **512 GB Free SSD Runway** (`~225–250 GB` active cap, keeping `>= 50%` free) | `10+` yrs | **`16+` yrs** (`16 × 14 = 224 GB <= 250 GB`) | Full career multi-cycle archive locally |

### 5.3 Backpressure & Safety Verification Checklist
- [ ] `ARCHIVE_BULK` ring saturation (`> 75%`) drops Tier-B snapshots with `0` latency spike (`< 2 µs` delta) on `EXEC_HOT`.
- [ ] `HIST_BACKFILL` halts HTTP requests immediately (`< 50 ms`) when `EXEC_HOT` triggers a reconnect storm.
- [ ] `QUORUM_PEER` failover switches in `< 50 ms` and drops `100%` of out-of-order ticks behind `watermark_exchange_ns` (`RACE-23`).
- [ ] `DeltaTickDedup` preserves `100%` of trade volume ticks (`sum(delta_v) == session_volume`), `<= 1,000 ms` heartbeats, and Blake3 seal parity.
- [ ] `>90d` outer-wing aging skips any pinned/open-position/snapshot-referenced partition (`0` broken C14/C18 manifests).
- [ ] `>180d` `ZSTD(19)` rewrite preserves exact bit-identical `Int64` monetary columns and zero `Inf`/`NaN` in `Float16` columns.
