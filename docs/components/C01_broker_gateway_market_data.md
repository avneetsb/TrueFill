# C01 — Broker Gateway, Auth & Consolidated L5 Market Data

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C01` |
| **Build Phase** | Phase 1 (Dhan F&O + Zerodha EQ first), Phase 2 (Fyers MCX) |
| **Primary Crates** | `crates/tf-core`, `crates/tf-black76`, `crates/tf-brokers` (single canonical broker crate with internal modules `src/adapters/{dhan,zerodha,fyers}.rs` behind feature flags `broker-{dhan,zerodha,fyers}`; 1 of `22` total `crates/tf-*` workspace crates alongside `crates/tf-screener` & `crates/tf-analytics`) |
| **Helper Modules** | `tf_core::{fixed_point, instrument, market_data, broker, order, codec, time}`, `tf_black76::{pricing, greeks, iv_solver, svi, gex}`, `tf_brokers::{traits, auth, l5_agg, reconciler, ws_proxy, adapters::{dhan, zerodha, fyers}}` |
| **Service Binary (`tf-*`)** | `tf-market-ingestor` (`services/market-ingestor`), `tf-api-gateway` (`services/api-gateway`) |
| **Docker Container / macOS `launchd` Daemon** | Native macOS P-core `com.truefill.market-ingestor` (`~/Library/LaunchAgents/com.truefill.market-ingestor.plist`, `QOS_CLASS_USER_INTERACTIVE`) + Docker `truefill-api-gateway` & `truefill-egress` (`envoyproxy/envoy:v1.40.0`) |
| **SeaORM Migration ID(s)** | `m0008_tf_c01_brokers_and_instruments.rs` (`5` tables: `broker_accounts`, `instrument_master`, `broker_token_map`, `reconciliation_diffs`, `broker_health_events`) + `m0023` (`ws_lane_assignments`, `ws_lane_failover_events`); repo baseline **`18` migrations `m0007..m0024`, `120` unique tables** |
| **Lint Policy** | `100% #![forbid(unsafe_code)]`; zero `.unwrap()` / `.expect()` / `panic!` / `unimplemented!` / `await_holding_lock` / `exit` / `dbg_macro` via `[lints] workspace = true` (`tf-core` & `tf-black76` zero-I/O enforced by `crates/arch-tests`) |
| **Profitability Pillar** | Primary: **(B) Execution, Cost & Tax Leakage Reduction** \| Secondary: **(C) Capital Survival & Tail Protection** ([Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Deep Recursive Sub-Spec** | [C01 Wire Protocols, Auth Flows & Black-76 Math](subspecs/C01_broker_wire_protocols_and_black76_math.md) \| [C01/C13 Segregated WS Lanes & Top-20 Storage Budget (`ADR-C13-07`)](subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md) \| [C03/C16 Pre-Market Risk, MIS Short Margins & Top-20 Allocator](subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) \| [C10 2021–2026 Historical Rules & 18-Source Auto-Updater](subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md) |
| **Scaffold Reuse** | `OpenBao`, `app-pools`, `app-secrets`, `app-auth`, `app-audit`, `app-resilience`, `app-telemetry`, `truefill-egress` (Envoy 1.40 static IP), `truefill-nats` (NATS 2.15), `truefill-redis` (Valkey 8.1), `truefill-db` (PostgreSQL 17), `truefill-prometheus` / `truefill-tempo` |
| **Upstream Deps** | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md), [C11 Jobs](C11_resumable_job_workflow_engine.md), [C12 Alerts](C12_notification_alerting_engine.md), [C22 Screener](C22_autonomous_instrument_screener.md) (`ActiveUniverseSnapshot`) |
| **Downstream Users** | [C02 OMS](C02_oms_l5_simulator.md), [C03 RMS](C03_indian_rms_span_charges.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C13 Lakehouse](C13_medallion_data_pipeline.md), [C15 Compute](C15_apple_silicon_compute_engine.md), [C18 Gates](C18_lifecycle_broker_approval_gates.md), [C19 Kill Switch](C19_failsafe_kill_switch.md), [C22 Screener](C22_autonomous_instrument_screener.md), [UI](UI_operator_command_center.md) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Plain-English Problem Statement
Indian retail and professional trading brokers — **Dhan, Zerodha (Kite), and Fyers** — do not share a common API standard. Every broker uses different instrument token numbers (which rotate daily for F&O contracts), incompatible binary [L5 Orderbook Depth](../GLOSSARY.md) packet layouts, distinct SEBI-mandated daily 2FA login flows, separate WebSocket symbol caps, different REST rate limits, and inconsistent error codes.

If trading strategies, risk checks, or order managers talked directly to broker APIs, adding a second broker or recovering from a dropped feed would be brittle and unsafe. **C01 is TrueFill's single universal front door to all three segment-locked Indian brokers (`Dhan=F&O`, `Zerodha=EQ`, `Fyers=MCX`).** It solves four concrete operational problems:

1. **One Universal Language:** Translates all three live brokers behind a single Rust hexagonal adapter interface for live L5 depth, historical bars, daily instrument masters, sessions, orders, positions, holdings, and live account state/margins.
2. **Continuous Multi-Broker L5 Data:** Connects to multiple brokers at the same time, merges ticks with fastest-arrival deduplication, quarantines corrupt spikes, and reconstructs genuine all-broker gaps using arbitrage-free [Black-76](../GLOSSARY.md) math permanently stamped with a [Provenance Tag](../GLOSSARY.md).
3. **Hands-Free Morning Authentication:** Automates daily SEBI 2FA ([TOTP (RFC 6238)](../GLOSSARY.md) and OAuth token exchange) using secrets fetched from **OpenBao**, while gracefully alerting the operator for one-click UI login if a broker introduces a CAPTCHA or login challenge.
4. **SEBI Retail Algo Compliance & Drift Safety:** Routes all live execution through an Envoy static whitelisted egress IP, enforces per-broker Order-Per-Second (OPS) caps, tags every order with an [AlgoID](../GLOSSARY.md), exposes a reference-counted WebSocket Proxy so external tools never exhaust broker socket limits, and reconciles broker REST state every 15–30 seconds.

### 1.2 User Personas & Stories
| Persona | User Story | Explicit Acceptance Outcome |
|---|---|---|
| **Solo Operator** | At `08:45 IST`, I want TrueFill to log in to all configured brokers and download fresh F&O master files automatically. | All configured accounts obtain valid sessions by `08:50 IST`, zero plaintext secrets appear in logs, and any CAPTCHA challenge fires a `P0` [C12](C12_notification_alerting_engine.md) alert with a UI manual-login link within `5 s`. |
| **Live Trader** | If Broker A's WebSocket freezes during a NIFTY expiry spike, I want Broker B's ticks to take over immediately without stalling my execution engine. | Failover to peer broker completes in `< 50 ms`; [C09 Kernel](C09_unified_deterministic_kernel.md) continues receiving `LIVE_REAL` ticks with zero heap allocations and zero dropped orders. |
| **Live Trader** | If I manually close a position from my broker's mobile app, I want TrueFill to detect it immediately instead of trading against stale local state. | The REST reconciler detects `EXTERNAL_MANUAL_ORDER` or `POSITION_QTY_DRIFT` within `20 s`, emits a `P0` alert, blocks new entries on the drifted instrument, and never silently overwrites local [C02](C02_oms_l5_simulator.md) state. |
| **Quant Researcher** | I want clean L5 option chains with realistic [Black-76](../GLOSSARY.md) gap reconstruction and clear provenance labels so backtests never confuse real ticks with synthetic fills. | Every tick carries `Provenance` (`1..4`); `BACKFILL_SYNTH` satisfies put-call parity within `1 tick` (`₹0.05 = 500`) and is never written over existing `LIVE_REAL` ticks. |
| **External Tool User** | I want my React UI and local Python notebooks to stream live L5 prices for 300 option strikes without opening extra broker WebSockets. | All external clients attach to `api-gateway`'s WS proxy (`wss://<host>/ws/v1/market-data`), sharing one reference-counted upstream subscription per `InstrumentKey`. |

### 1.3 Success KPIs
| KPI | Measurement Method | Target |
|---|---|---|
| Pre-market auth success rate (non-CAPTCHA days) | Ratio of automated `08:45 IST` logins succeeding before `08:55 IST` over 60 trading days | `>= 99.0%` |
| Live multi-broker real-tick completeness | Percentage of active 1-minute C10 session buckets with `LIVE_REAL` ticks across priority contracts | `>= 99.90%` |
| End-to-end decode & aggregate latency | Prometheus histogram `tf_c01_decode_agg_ns` (`ws_recv` to NATS publish) | `< 20 µs` p99 |
| Broker failover switchover time | Measured during [C20](C20_chaos_verification_harness.md) WS blackhole drills | `< 50 ms` |
| Secret leakage incidents | Automated CI + runtime regex scanner over logs, traces, metrics, and HTTP error bodies | `0` |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Per [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), **C01** directly drives **Pillar (B) Execution, Cost & Tax Leakage Reduction** and **Pillar (C) Capital Survival & Tail Protection** while keeping active weekday operator time strictly **`<= 15 min/day`**:

1. **Segment-Locked Broker Specialization & Read-Only Feed Quorum:** Connecting three focused Indian brokers — **`Dhan=1` (NSE/BSE Equity & Index F&O — NFO/BFO)**, **`Zerodha=2` (NSE/BSE Cash Equities — EQ, `₹0` delivery)**, and **`Fyers=3` (MCX Commodities — COM)** — routes live execution strictly to the lowest-friction, deepest-history specialist per asset class (**Top-20 conviction intraday MIS per broker, `<= 52` active live symbols total** under `ADR-C16-05`, superseding legacy `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`) while maintaining read-only live L5 WebSocket cross-subscription quorum (`Dhan + Zerodha` on EQ/NFO, `Fyers + Dhan` on MCX) for `< 50 ms` failover and `>= 99.90%` real-tick completeness (`<= 25%` slippage + fee drag target).
2. **Preventing Catastrophic Execution Loss & Stale Capital Trading:** Zero-blind-retry `OrderState::Ambiguous` reconciliation on the lossless 18-char `broker_tag` prevents accidental `2×` leverage during broker HTTP `504` timeouts (`-₹75,000` to `-₹3,00,000` avoided per incident). Live broker-fetched `LiveBrokerAccountState` (`TTL <= 30 s`, synchronous `<= 5 s` pre-order refresh) fails closed on stale capital (`BlockReason::StaleBrokerCapital`), and reserving **`20%`** of every broker's OPS token bucket exclusively for `OrderIntent::EmergencyFlatten` and [C19](C19_failsafe_kill_switch.md) `tf-watchdog` `CANCEL_ALL` guarantees protective unwinds never stall behind entry bursts.
3. **Zero-Babysitting Morning Readiness (`<= 15 min/day` Ops):** The `08:30–08:45 IST` [C11](C11_resumable_job_workflow_engine.md) Pre-Market DAG runs OpenBao RFC 6238 TOTP/OAuth login, 3-broker instrument master sync, and initial `LiveBrokerAccountState` bootstrap automatically. If one broker injects a CAPTCHA, C01 isolates only that account under `DEGRADED_CONTINUE`, lets healthy peers trade uninterrupted, and delivers a `< 2 s` [C12](C12_notification_alerting_engine.md) `P0` deep-link for a `< 30 s` one-click browser OAuth recovery with zero restart of `tf-trading-engine`.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements

#### `FR-C01-01` — Three-Broker Segment-Locked Hexagonal Adapter Suite & Capability Matrix
- **Inputs:** Broker account configuration in PostgreSQL (`broker_accounts`) and secrets in OpenBao (`secret/truefill/c01/brokers/{broker_account_id}`; OpenBao KV v2 mount translates logical `secret/truefill/...` to HTTP API `secret/data/truefill/...`).
- **Processing Logic:** Implement all three live hexagonal Rust broker adapters inside the single canonical workspace crate `crates/tf-brokers` as internal modules (`src/adapters/{dhan,zerodha,fyers}.rs`, feature-gated via `broker-{dhan,zerodha,fyers}` within the `22` total `crates/tf-*` workspace crates) plus `Sim` (`BrokerId = 255`) behind five traits: `BrokerSessionAuth`, `InstrumentMasterAdapter`, `LiveFeedAdapter`, `HistoricalAdapter`, and `BrokerExecutionAdapter`. **Execution is strictly segment-locked** (`Dhan` → `NFO/BFO` F&O only, `Zerodha` → `NSE/BSE EQ` Cash only, `Fyers` → `MCX COM` Commodities only) with **Top-20 conviction intraday MIS per broker (`<= 52` active live symbols total under `ADR-C16-05`, superseding legacy `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`)**; **read-only live L5 WebSocket cross-subscription quorum** (`Dhan + Zerodha` on EQ/NFO, `Fyers + Dhan` on MCX) preserves `< 50 ms` failover and `>= 99.90%` real-tick completeness. Every adapter exposes a typed `C01::BrokerCapabilities` struct verified at startup by [C02](C02_oms_l5_simulator.md) (`PRE-C02-01`) and [C03](C03_indian_rms_span_charges.md) (`PRE-C03-02`). Rationale for the 3-broker architecture is recorded in [`ADR-C01-04`](#adr-c01-04--three-segment-locked-brokers-dhanfo-zerodhaeq-fyersmcx--removing-redundant-angelone--upstox).
- **Exact Broker Capability Matrix:**

| Capability | Dhan (`BrokerId=1`) — **F&O Specialist** | Zerodha (`BrokerId=2`) — **EQ Specialist** | Fyers (`BrokerId=3`) — **MCX Specialist** |
|---|---|---|---|
| **Locked Execution Segment** | **`NSE/BSE Equity & Index F&O (NFO/BFO)`** | **`NSE/BSE Cash Equities (EQ)`** | **`MCX Commodities (COM)`** |
| **Read-Only L5 Quorum Peer** | Primary NFO/BFO; read-only peer for EQ & MCX | Primary EQ; read-only peer for NFO | Primary MCX; read-only peer for MCX (`Fyers + Dhan`) |
| **Max Active Underlyings (Exec)** | **Top-20 conviction intraday MIS** (`4` Index Chains + `16` Stock F&O = `20`; `ADR-C16-05`, superseding prior `1`) | **Top-20 conviction intraday MIS** (`20` EQ; `ADR-C16-05`, superseding prior `1`) | **Top-20 conviction intraday MIS** (`12` MCX active cap; `ADR-C16-05`, superseding prior `1`) |
| **Brokerage & Historical Edge** | `₹20`/order, native hedge-basket margin, Data `5/s`, `100,000/day` (budget `<= 3/s`, 5-yr intraday + OI + expired rolling options `/v2/charts/rollingoption` `ATM ± 10`), Option Chain `1/3s` (`10` scrips/`8s`) | `₹0` Delivery, `0.03%`/`₹20` MIS, cleanest demat/CDSL holdings & Tax P&L, **MPP + static IP**, Quote **`1/s`** (`500` syms/batch), Historical **`3/s`** (budget `<= 2/s`) | `₹20`/order, MCX expired/continuous F&O 1m (`100d` 1m / `366d` 1d / `30d` 1s + expired F&O Greeks/OI, `cont_flag=1`/`oi_flag=1`) |
| **WS L5 Tokens / Socket** | `5,000` (`100` syms/request message) + `1` **20-Level Depth WS** (`wss://depth-api-feed.dhan.co/twentydepth`, `50` instruments) | `3,000` | Plan-tiered: **Standard = `100` DataSocket symbols + `1` TBT 50-depth symbol**; **FYERS Prime = `5,000` DataSocket symbols + `15` TBT symbols across `3×5` sockets** |
| **Max WS Sockets / Account** | `5` L5 WS (`25,000` max) + `1` 20-Depth WS (`50` instruments) + private Order WS | `3` WS × `3,000` (`9,000` max) | Plan-tiered across all connections + separate **General WebSocket** for private Order/Trade/Position updates |
| **REST Order RPS & Daily Caps** | **`10 ord/s`**, **`20 non-trade/s`**, **`250/min`**, **`1,000/hr`**, **`7,000/day`** | **`10 ord/s`**, `400/min`, `5,000/day` (**MPP + static IP**) | **`10 ord/s`**; **`200/min` Std / `500/min` Prime**; **`100k/day` Std / `500k/day` Prime** — **`80%` per-min guard against 3-breach/day ban** |
| **REST Quote RPS Cap** | Option Chain `1/3s` (`10` scrips/`8s`) | **`1 quote/s`** (`500` syms/batch) | Included in plan-tiered DataSocket/REST Data quota |
| **REST Historical RPS Cap** | Data `5/s`, `100,000/day` (`HIST_BACKFILL` budget `<= 3/s`) | Historical **`3 hist/s`** (`HIST_BACKFILL` budget `<= 2/s`) | **Standard:** `5/s`, `200/min` (`80%` guard `<= 160/min`), `100k/day` (`HIST_BACKFILL <= 4/s`); **FYERS Prime:** `10/s`, `500/min` (`80%` guard `<= 400/min`), `500k/day` (`HIST_BACKFILL <= 7/s`) |
| **SEBI Retail Algo Envelope** | **`< 10 ord/s`** · **`OTR <= 35:1` hard / `<= 20:1` target** | **`< 10 ord/s`** · **`OTR <= 35:1` hard / `<= 20:1` target** | **`< 10 ord/s`** · **`OTR <= 35:1` hard / `<= 20:1` target** |
| **Auth Flow Type** | TOTP/PIN token refresh or OAuth consent -> 24h JWT | Automated OAuth redirect + TOTP + SHA-256 `api_key+req+secret` | Multi-step OTP + TOTP + PIN -> auth_code -> SHA-256 token |
| **Binary WS Wire Format** | Little-endian Dhan HQ v2: Full (`code=8`, `8 B` hdr + `154 B` = `162 B`) & 20-Depth (`code=41` Bid / `51` Ask, `12 B` hdr + `320 B` = `332 B`, O(1) top-5 -> L5) | Big-endian Kite v3 packed (`u16` count + `u16` len + `184 B` Full: `token:u32`, `i32` paise `/100`, `5` bid + `5` ask `12 B`) | Big-endian HSM v3 `dp` 5-level (`topic_id:u16`, scaled `i32` `'S'`/`'U'`) + `prost` Protobuf TBT 50-level ladder -> top-5 L5 |
| **`supports_client_tag`** (C02 `PRE-C02-01`) | `true` (`correlationId <= 30`, fits 18-char `broker_tag`) | `true` (`tag <= 20`, fits 18-char `broker_tag`) | `true` (`orderTag <= 30`, fits 18-char `broker_tag`) |
| **`splits_cash_collateral`** (C03 `PRE-C03-02`) | `true` (`availabelBalance` vs `collateralAmount`) | `true` (`live_balance` vs `collateral`) | `true` (`Clear Balance` vs `Collaterals`) |
| **AlgoID / Order Tag Field** | `correlationId` (`18-char broker_tag`) + static IP | `tag` (`18-char broker_tag`) + static IP | `orderTag` (`18-char broker_tag`) + static IP |

- **Outputs:** Normalized `TickL5`, `BrokerOrderAck`, `BrokerOrderState`, `BrokerPosition`, `BrokerHolding`, `BrokerMarginSnapshot`.
- **Error Cases:** Unknown broker packet opcode -> increment `tf_c01_decode_errors_total`, archive raw frame to [C13](C13_medallion_data_pipeline.md) Bronze, drop frame without panicking.

#### `FR-C01-02` — Canonical Instrument Identification & Daily Master Sync
- **Inputs:** Daily broker instrument CSV/JSON master files downloaded between `08:30 IST` and `08:45 IST` (via [C11](C11_resumable_job_workflow_engine.md) pre-market DAG).
- **Processing Logic:**
  1. Parse every active contract across exchanges `NSE`, `BSE`, `MCX` and segments `EQ` (Equity CM), `FNO` (NFO/BFO Equity & Index Derivatives), `COM` (MCX Commodities).
  2. Build the exact **Canonical `InstrumentId`** string:
     `{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}`
     Examples: `NSE:RELIANCE:EQ:PERP:0:EQ`, `NSE:NIFTY:FNO:20261231:245000000:CE`, `NSE:NIFTY:FNO:20261231:0:FUT`, `MCX:CRUDEOIL:COM:20261119:62000000:PE`.
  3. Intern each `InstrumentId` deterministically to a 64-bit `InstrumentKey(u64)` via `Blake3("TF_INST_V1\0" || canonical_id)[0..8]` (little-endian `u64`), persisted in `instrument_master` with collision check against existing rows.
  4. Atomically upsert `broker_token_map` inside a single PostgreSQL transaction, cross-validating `lot_size`, `tick_size`, and `freeze_qty` against [C10](C10_bitemporal_market_rules_ledger.md) `as_of(today)`.
  5. Build O(1) in-memory chain index `(underlying, expiry_yyyymmdd) -> sorted Vec<(strike_1e4, ce_key, pe_key)>` supporting instant ATM, ITM (`±1..20`), and OTM (`±1..20`) lookups.
- **Outputs:** Versioned `InstrumentRegistrySnapshot` published to `market-ingestor`, `trading-engine`, and `api-gateway`.
- **Error Cases:** Missing/corrupt master file or `lot_size` mismatch vs C10 -> retry up to `3` times with `10 s` backoff; if still failing at `08:55 IST`, fire `P0` C12 alert and block live trading on the affected broker.

#### `FR-C01-03` — Fixed-Point `TickL5` Normalization & Cache-Line Layout
- **Inputs:** Raw binary WebSocket frames from all active broker adapters.
- **Processing Logic:**
  1. Convert all prices to `Price(i64)` scaled by `10_000` (`₹1.00 = 10_000`, `₹0.05 = 500`, `₹0.01 = 100`). For Dhan `f32` prices, use `(val as f64 * 10_000.0).round() as i64`; for Zerodha paise integers, multiply by `100` (`i64::checked_mul(100)`).
  2. Stamp `recv_ts_ns` via monotonic clock anchored to NTP-synced UTC epoch (`clock_gettime`) immediately on socket read; normalize broker `exchange_ts` into UTC nanoseconds `exchange_ts_ns`.
  3. Populate `TickL5` (`#[repr(C, align(128))]`, exact size `256` bytes = 2 Apple Silicon cache lines) in pre-allocated SPSC ring slots with zero heap allocations.
  4. If a broker only streams L1 (`ltp` + top-of-book) for an instrument, leave levels `1..4` zeroed and set `FLAG_PARTIAL_DEPTH` (`0x0004`); NEVER fabricate L2–L5 inside `LIVE_REAL`.
- **Outputs:** Canonical `TickL5` structs pushed into the lock-free aggregator ring.
- **Error Cases:** Integer overflow, `NaN`/`Inf` float price, or `ltp <= 0` -> set `FLAG_INVALID_DROP`, increment broker bad-tick counter, quarantine to Bronze.

#### `FR-C01-04` — OpenBao Secret Management & RFC 6238 TOTP Autologin
- **Inputs:** Pre-market schedule (`08:45 IST`) or manual operator re-auth command.
- **Processing Logic:**
  1. Authenticate `market-ingestor` to OpenBao via AppRole/short-lived token; read KV v2 logical path `secret/truefill/c01/brokers/{broker_account_id}` (HTTP API `secret/data/truefill/c01/brokers/{broker_account_id}`) containing `{api_key, api_secret, client_id, password_or_mpin, totp_seed_base32, redirect_uri, algo_id, static_egress_ip}`.
  2. Wrap every sensitive value in `tf_core::SecretString` (re-export of `app_core::SecretString`; implements `zeroize::ZeroizeOnDrop`; `Debug`/`Display` always prints `"[REDACTED]"`).
  3. **RFC 6238 TOTP Generation:** Decode `totp_seed_base32`, compute `step = floor(utc_unix_sec / 30)` and remaining seconds `rem = 30 - (utc_unix_sec % 30)`. **Boundary Rule:** if `rem < TF_C01_TOTP_MIN_REMAINING_SEC` (default `3 s`), asynchronously sleep `(rem + 1) s` before computing `HMAC-SHA1(key, step.to_be_bytes())`, dynamic-truncate 31 bits, and format `% 1_000_000` zero-padded to 6 digits.
  4. Execute broker-specific auth flow. Store active daily session token in OpenBao KV v2 logical path `secret/truefill/c01/sessions/{broker_account_id}` (HTTP API `secret/data/truefill/c01/sessions/{broker_account_id}`, TTL `24 h`, auto-purged at `00:30 IST`, also granted **read-only** to [C19](C19_failsafe_kill_switch.md) `tf-watchdog` strictly for emergency `CANCEL_ALL`) and write **metadata only** (status, `expires_at_utc`, `last_auth_ts`, never raw token) to Valkey key `tf:broker:session:{broker_account_id}`.
  5. **Strict Anti-CAPTCHA Rule:** If any HTTP login response returns HTTP `403`, Cloudflare/Turnstile/reCAPTCHA HTML, or fails authentication `TF_C01_AUTH_MAX_AUTO_RETRIES` (`2`) times, **immediately halt automated retries**, transition account to `ManualAuthRequired` (`OFFLINE` for routing so healthy peer brokers continue under [C11](C11_resumable_job_workflow_engine.md) `DEGRADED_CONTINUE`), and fire a `P0` [C12](C12_notification_alerting_engine.md) alert containing the one-click UI OAuth URL. Once resolved mid-morning, a C11 Lane 1 re-auth brings the broker `ONLINE` with zero restart of `trading-engine`.
- **Outputs:** Validated `BrokerSessionHandle` in memory + `tf.broker.health.{broker_account_id}` event.
- **Error Cases:** OpenBao sealed/unreachable -> fire `P0` alert, remain in `Booting` fail-closed state; never read credentials from `.env` or local plaintext files in live mode.

#### `FR-C01-05` — Simultaneous Multi-Broker L5 Aggregation, Sharding & Outlier Quarantine
- **Inputs:** Concurrent `TickL5` streams from 1–3 live broker adapters (read-only cross-subscription quorum: `Dhan + Zerodha` on EQ/NFO, `Fyers + Dhan` on MCX).
- **Processing Logic:**
  1. **Priority Tiering, 4 Segregated Broker Lanes & Sharding (Wired to [C22](C22_autonomous_instrument_screener.md) `ActiveUniverseSnapshot`):** Live WebSocket connections are strictly isolated into **4 Segregated Broker Lanes** ([SUB-C01-LANES-STORAGE-V2](subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md), `ADR-C01-05`, `ws_lane_assignments` / `ws_lane_failover_events`): **`EXEC_HOT`** (active Top-20 conviction intraday MIS underlyings + hedges + private order/trade/position updates incl. FYERS General WS, zero drop, `SO_RCVBUF` tuned, `QOS_CLASS_USER_INTERACTIVE`), **`QUORUM_PEER`** (cross-broker read-only L5 peer feed for `< 50 ms` failover with strict monotonic sequence watermark **`RACE-23`**), **`ARCHIVE_BULK`** (**`<= 52` active Top-20 symbols** [`20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX] + `30` Tier-B option chains/depth snapshots incl. Dhan 20-Depth top-5 extraction; sheds FIRST under pressure — never touches `EXEC_HOT`), and **`HIST_BACKFILL`** (rate-budgeted REST historical fetcher: Zerodha `<= 2/s`, Dhan `<= 3/s`, FYERS `<= 4/s` Standard / `<= 7/s` Prime; pauses automatically on `EXEC_HOT` reconnect storms). Under the honest Top-20 Intraday Storage Budget (**`ADR-C13-07`: `~15.0 GB/yr` live capture + `~14.0 GB` cold `2021–2024` = `~29.0 GB` 5-yr bootstrap, `<= 45 GB` cap on `256 GB` SSD**, superseding prior `ADR-C13-06` `~14 GB/yr` / `12 Tier-A` model), active Top-20 contracts retain `ATM ± 6` full L5 permanently (`>90d` outer wings age to `1m CompactL1Summary`), **`TIER_B_1S_L1`** (`30` runner-ups) rolls `> 180d` L5 into `CompactL1Summary`, and **`TIER_C_1M_BARS`** uses 1m bars/REST snapshots, all sharded at `0.90 * max_tokens_per_socket` headroom. **Hard Pin Invariant (`RACE-20`, `ARCH-13`):** instruments carrying open positions, active C18 Promotion Certificates, or active `PAPER_SHADOW` assignments are **hard-pinned in `TIER_A_FULL_L5` and can NEVER be demoted or unsubscribed** by a C22 universe refresh.
  2. **Deduplication Key:** Compute `dedup_key = (instrument_key, exchange_ts_ns / (TF_C01_DEDUP_BUCKET_MS * 1_000_000), ltp, volume, l5_digest)` where `l5_digest = xxhash64(&bids[..], &asks[..])` and `TF_C01_DEDUP_BUCKET_MS = 50 ms`. Maintain an O(1) fixed-size per-instrument ring of the last `16` seen keys; emit the **fastest arrival** immediately and drop identical duplicates.
  3. **Cross-Broker Outlier Quarantine:** For dual-subscribed instruments, track rolling median `M_peer` across healthy brokers over the last `2_000 ms`. If a tick from Broker `B` has `|ltp - M_peer| / M_peer > TF_C01_OUTLIER_BPS / 10_000.0` (default `150 bps = 1.50%`) OR has a crossed book (`bid_px_0 >= ask_px_0` while both `> 0`), quarantine the tick (set `FLAG_OUTLIER_QUARANTINED`, do not publish to `tf.ticks.l5.*`, write to Bronze + quarantine counter) and emit the peer broker's tick. If Broker `B` emits `> TF_C01_BAD_TICK_ALERT_PER_MIN` (`5`) quarantined ticks in `60 s`, fire `P1` C12 alert and demote Broker `B`'s priority score.
- **Outputs:** Consolidated `LIVE_REAL` stream published to NATS `tf.ticks.l5.{exchange}.{underlying}.{instrument_key}` and latest snapshot cached in Valkey `tf:l5:latest:{instrument_key}` (TTL `86_400 s`).
- **Error Cases:** All brokers silent for an active Tier-1 instrument for `> TF_C01_STALE_FEED_MS` (`5_000 ms`) during C10 `CONTINUOUS` -> emit `FeedStaleEvent` on `tf.broker.health.global`, alert C09/C19 (`P0`), and record a gap window for `FR-C01-06`.

#### `FR-C01-06` — Black-76 Pricing, IV Solver, SVI Surface & Synthetic Backfill Engine
- **Inputs:** Gap windows where **all** subscribed brokers missed `> TF_C01_GAP_THRESHOLD_MS` (`5_000 ms`) (`BACKFILL_SYNTH`), or offline historical synthesis requests (`FULL_SYNTH`), plus real Futures ticks `F(t)` and boundary ticks/1m REST candles.
- **Exact Black-76 Formulas (`crates/tf-black76`):**
  Let $F > 0$ be the underlying futures price (rupees), $K > 0$ be strike price (rupees), $T = \max(\Delta t_{\text{sec}} / 31\_536\_000.0, 10^{-8})$ be time to expiry (`ACT/365F`), $r$ be the risk-free rate from C10 (default `0.068` = 6.80% 91-day India T-Bill), $\sigma \in [0.005, 5.00]$ be annualized implied volatility, $D = e^{-rT}$, $n(x) = \frac{1}{\sqrt{2\pi}} e^{-x^2/2}$, and $N(x)$ be the standard normal CDF (Cody rational approximation, max error `< 1e-15`):
  - $d_1 = \frac{\ln(F/K) + \frac{1}{2}\sigma^2 T}{\sigma\sqrt{T}}, \quad d_2 = d_1 - \sigma\sqrt{T}$
  - $C = D \cdot \left(F \cdot N(d_1) - K \cdot N(d_2)\right), \quad P = D \cdot \left(K \cdot N(-d_2) - F \cdot N(-d_1)\right)$
  - **Greeks:**
    - $\Delta_{\text{call}} = D \cdot N(d_1), \quad \Delta_{\text{put}} = -D \cdot N(-d_1)$
    - $\Gamma = \frac{D \cdot n(d_1)}{F \sigma \sqrt{T}}$
    - $\mathcal{V} = D \cdot F \cdot n(d_1) \cdot \sqrt{T}$ (per 1% IV move: $\mathcal{V}_{1\%} = \mathcal{V} / 100$)
    - $\Theta_{\text{call}} = -\frac{D F n(d_1) \sigma}{2\sqrt{T}} + r C, \quad \Theta_{\text{put}} = -\frac{D F n(d_1) \sigma}{2\sqrt{T}} + r P$ (per calendar day: $\Theta_{\text{day}} = \Theta / 365$)
    - $\rho_{\text{call}} = -T \cdot C, \quad \rho_{\text{put}} = -T \cdot P$ (per 1% rate move: $\rho_{1\%} = \rho / 100$)
- **Hybrid Newton-Raphson + Brent IV Solver:**
  1. Check arbitrage bounds: $V_{\text{intr}} = D \cdot \max(s(F - K), 0)$ ($s = +1$ Call, $-1$ Put), $V_{\max} = D \cdot F$ (Call) or $D \cdot K$ (Put). If $V_{\text{mkt}} \le V_{\text{intr}} + 10^{-6}$ or $V_{\text{mkt}} \ge V_{\max} - 10^{-6}$, return `Err(IvError::BoundaryClamped)` (never `NaN`).
  2. Warm-start $\sigma_0$ from previous tick IV, or cold-start $\sigma_0 = \text{clamp}(\sqrt{2\pi/T} \cdot V_{\text{mkt}}/(D F), 0.05, 3.00)$.
  3. Run up to `8` Newton-Raphson steps $\sigma_{k+1} = \sigma_k - (V(\sigma_k) - V_{\text{mkt}}) / \mathcal{V}(\sigma_k)$ while $\mathcal{V}(\sigma_k) > 10^{-8}$ and $\sigma_{k+1} \in [0.005, 5.00]$.
  4. If not converged, fall back to Brent's method over $[0.005, 5.00]$ for up to `64` iterations until $|V(\sigma) - V_{\text{mkt}}| \le 10^{-6}$ INR OR $|\sigma_{\text{hi}} - \sigma_{\text{lo}}| \le 10^{-7}$.
- **SVI Volatility Smile Surface (`FULL_SYNTH` & Missing Strikes):**
  - Log-moneyness $k = \ln(K / F)$; total implied variance $w(k) = \sigma_{\text{imp}}^2(k) \cdot T$: `w(k) = a + b*(rho*(k-m) + sqrt((k-m)^2 + sigma^2))` ($w(k) = a + b(\rho(k-m) + \sqrt{(k-m)^2 + \sigma_{\text{svi}}^2})$).
  - Gatheral no-butterfly bounds: $b \ge 0$, $|\rho| \le 0.999$, $\sigma_{\text{svi}} \ge 10^{-4}$, $a + b\sigma_{\text{svi}}\sqrt{1-\rho^2} \ge 0$, and Lee wing bound $b(1 + |\rho|) \le 4 / T$.
- **Constrained Brownian-Bridge + Futures-Driven Backfill (`BACKFILL_SYNTH = 3`):**
  1. Seed deterministic `ChaCha8Rng` with `Blake3("TF_BRIDGE_V1\0" || instrument_key || gap_start_ns || gap_end_ns)`.
  2. For missing underlying Futures/EQ ticks, fetch broker 1m REST OHLCV `[O, H, L, C, V]` and generate a discrete Brownian bridge anchored at `(t_start, P_start)` and `(t_end, P_end)` with barrier reflection inside `[L, H]` and deterministic interior touch points at `H` and `L`.
  3. For missing Option ticks, use **real** Futures ticks $F(t)$ (or bridged $F(t)$ only if Futures also missed), linearly interpolate IV $\sigma(t) = (1 - \alpha)\sigma_{\text{start}} + \alpha \sigma_{\text{end}}$ (falling back to SVI $w(k)/T$ if boundary strike is missing), compute theoretical mid $M(t)$ via Black-76, and quantize to `tick_size` (`500` = `₹0.05`).
- **L5 Spread & Depth Synthesis Formulas (strictly for `BACKFILL_SYNTH` / `FULL_SYNTH`):**
  - Half-spread: $h(t) = \max\left(\frac{\text{tick}}{2},\; \frac{s_0 M(t) + c_\gamma \Gamma F \sigma \sqrt{\Delta t} + c_\nu \mathcal{V}_{1\%}}{2}\right)$ with defaults $s_0 = 0.0015$, $c_\gamma = 0.25$, $c_\nu = 0.05$, $\Delta t = 1.0\text{ s}$.
  - Top of book: `bid_px_0 = floor_tick(M(t) - h(t))`, `ask_px_0 = max(bid_px_0 + tick, ceil_tick(M(t) + h(t)))` (strictly uncrossed).
  - Deeper levels $l \in \{0..4\}$: `step_ticks = if |k| <= 0.03 { 1 } else { ceil(1.0 + 10.0 * |k|) }`, `bid_px[l] = max(tick, bid_px_0 - l * step_ticks * tick)`, `ask_px[l] = ask_px_0 + l * step_ticks * tick`.
  - Lot-aligned quantities: `qty[l] = lot_size * max(1, round(Q_base * (1.0 + 0.35 * l) * exp(-2.5 * |k|) * (1.0 + u_l)))` where $u_l \in [-0.15, +0.15]$ from `ChaCha8Rng` and `orders[l] = clamp(round(qty[l] / (lot_size * 4)), 1, 50)`.
- **Outputs:** Arbitrage-free `TickL5` events stamped `Provenance::BACKFILL_SYNTH` or `Provenance::FULL_SYNTH`.
- **Error Cases:** SVI fit fails convergence (`RMSE > 0.03` IV) -> retain last converged SVI parameters for up to `15 min` and log `SVI_CALIB_FALLBACK`.

#### `FR-C01-07` — Unified Execution Gateway, Static Egress IP & Reserved Emergency OPS Buckets
- **Inputs:** `BrokerOrderCommand` from [C02 OMS](C02_oms_l5_simulator.md) (pre-authorized by [C18](C18_lifecycle_broker_approval_gates.md) & [C19](C19_failsafe_kill_switch.md), carrying `OrderIntent` and `cert_hash`).
- **Processing Logic:**
  1. Route 100% of outbound broker REST calls through Envoy's static egress IP proxy (`TF_EGRESS_PROXY_URL`, `http://127.0.0.1:3128` native / `http://egress:3128` Docker); refuse live order dispatch if Envoy health check reports non-whitelisted egress IP. *Zero cloud lock-in:* any optional Google AI Ultra GCP `asia-south1` static-IP credit is strictly optional — `TF_EGRESS_PROXY_URL` swaps cleanly with zero code changes to an OCI Always Free Mumbai instance, an Indian VPS, or an ISP-assigned static IP. For `OrderIntent::Opening` and `OrderIntent::ScaleIn`, enforce defense-in-depth by rejecting any live command with all-zero `cert_hash`.
  2. Enforce priority token buckets per `(broker_account_id, endpoint_class)`: reserve **`TF_C01_EMERGENCY_OPS_RESERVE_PCT` (`20%`)** of each broker's order/cancel OPS bucket **strictly for `OrderIntent::EmergencyFlatten` and [C19](C19_failsafe_kill_switch.md) `tf-watchdog` direct `CANCEL_ALL`**. The remaining `80%` serves `P1` orders (`OrderIntent::RiskReducing` preempts `Opening`/`ScaleIn`) and `P2` historical/reconciliation polls so entry storms can never starve emergency flattening or watchdog cancels.
  3. Mirror [C02](C02_oms_l5_simulator.md)'s lossless 1:1 order-ID codec inside `BrokerExecutionAdapter`: accept the 22-char canonical `client_order_id` (`TF-{mode_1}-{epoch_day_5}-{shard_2}-{seq_8}`, e.g., `TF-L-20456-01-00000042`) paired with the exact **18-char ASCII alphanumeric `broker_tag`** (`TF{mode_1}{epoch_day_5}{shard_2}{seq_8}`, e.g., `TFL204560100000042`, strictly `<= 20 chars` for Zerodha/Dhan/Fyers), attach `broker_tag` + SEBI `AlgoID` before wire dispatch, and verify the broker echoes `broker_tag` in `order_book()`.
  4. **Segment-Lock & Top-20 Intraday MIS Allocation Guard:** Reject any live `BrokerOrderCommand` whose `(exchange, segment)` does not match the broker's locked segment (`Dhan` → `NFO/BFO`, `Zerodha` → `NSE/BSE EQ`, `Fyers` → `MCX COM`). For `OrderIntent::Opening`/`ScaleIn`, enforce **Top-20 conviction intraday MIS caps per broker (`<= 52` active live symbols total, `ADR-C16-05`; superseding legacy `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`)**, verify contiguous safe window clearance (zero CAS/MCX-pre-open orders per [SUB-C10-HIST-2021-2026](subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md)), enforce SEBI **`< 10 ord/s`** + **`OTR <= 35:1` hard / `<= 20:1` target** + Fyers **`80%` per-min guard** (preventing 3-breach/day ban), and verify `LiveBrokerAccountState` freshness **`<= 5 s`** synchronously (fail closed with `BlockReason::StaleBrokerCapital` if `> 30 s` stale).
  5. Stream broker execution WebSocket updates to NATS `tf.broker.updates.{broker_account_id}` within `< 5 ms`.
- **Outputs:** `BrokerOrderAck` (or normalized `BrokerError` taxonomy: `RateLimited`, `InsufficientMargin`, `InvalidPriceTick`, `CircuitLimit`, `MarketClosed`, `AuthExpired`, `RejectedExchange`, `TransportTimeout`).
- **Error Cases:** HTTP `429` -> pause `P1`/`P2` queues for `Retry-After` (default `1_000 ms`), allow `OrderIntent::EmergencyFlatten` and C19 `CANCEL_ALL` on the reserved `20%` emergency lane with jittered `250 ms` retry; HTTP `5xx`/timeout on `place_order` -> **never blind-retry** (risk of double execution); mark `AMBIGUOUS_ACK` and trigger immediate `order_book` poll matching the 18-char `broker_tag` (mapped 1:1 to `client_order_id`).

#### `FR-C01-08` — External Reference-Counted WebSocket Proxy
- **Inputs:** Client WebSocket connections to `api-gateway` (`wss://<host>/ws/v1/market-data`).
- **Processing Logic:** Authenticate via `app-auth` JWT/API key; track per-`InstrumentKey` reference counts across connected clients. Transition `0 -> 1` requests upstream subscription via NATS `tf.broker.sub.add`; transition `1 -> 0` (when not pinned by C09) waits `TF_C01_WS_PROXY_UNSUB_GRACE_SEC` (`30 s`) before issuing `tf.broker.sub.remove`. Conflate per-client updates at requested `conflate_ms` (default `100 ms`) inside a bounded queue (`1_024` frames, drop-oldest on slow client).
- **Outputs:** Binary `TickL5` frames or JSON snapshots to React UI, Python notebooks, and external tools.
- **Error Cases:** Client exceeds `TF_C01_WS_PROXY_MAX_SYMS_PER_CLIENT` (`500`) -> return JSON `ack` with `rejected: [{code: "LIMIT_EXCEEDED"}]`.

#### `FR-C01-09` — Continuous 15–30s Broker State Reconciler
- **Inputs:** Periodic timer every `TF_C01_RECON_INTERVAL_SEC` (`20 s`) during C10 active market sessions, plus immediate trigger `5 s` after any broker WS reconnect.
- **Processing Logic:** Poll broker REST `order_book`, `trade_book`, `positions`, `holdings`, and `margins`; compare against [C02 OMS](C02_oms_l5_simulator.md) and [C03 RMS](C03_indian_rms_span_charges.md) state after excluding orders younger than `TF_C01_RECON_INFLIGHT_GRACE_MS` (`5_000 ms`). Classify every discrepancy into the 9-variant `ReconciliationDiffKind` taxonomy:
  - `MISSED_WS_FILL` -> emit recovered fill to C09 WAL + `P2` alert.
  - `MISSED_WS_REJECT_OR_CANCEL` -> reconcile C02 FSM + `P2` alert.
  - `GHOST_LOCAL_ORDER` -> mark `UNKNOWN_INVESTIGATE` + `P0` alert to C12/C19.
  - `EXTERNAL_MANUAL_ORDER` (missing valid 18-char `TF{L|P|B|O}{epoch_day_5}{shard_2}{seq_8}` `broker_tag`) -> **never silently overwrite C02**; fire `P0` alert + optionally trigger C19 strategy/broker halt if `TF_C01_HALT_ON_EXTERNAL_TRADE = true`.
  - `BROKER_AUTO_SQOFF` -> ingest closing fill into C09/C08 + `P1` alert.
  - `POSITION_QTY_DRIFT` -> fire `P0` alert + block new entries on instrument via C03/C19 until operator reconciles.
  - `POSITION_AVG_PRICE_DRIFT` (`> 1 tick`) -> persist diff + `P2` alert.
  - `MARGIN_MISMATCH` (`> 5.0%` vs C03 estimate) -> refresh C03 margin cache + `P1` alert if 50:50 cash ratio breached.
  - `HOLDINGS_CORPORATE_DRIFT` -> cross-check C10 corporate actions (`P2` expected, `P1` unexplained).
- **Outputs:** Rows written to PostgreSQL `reconciliation_diffs`, C09 recovery events, and C12 alerts.

#### `FR-C01-10` — Per-Broker Latency & Health Telemetry
- **Inputs:** Every decoded tick (`exchange_ts_ns`, `recv_ts_ns`, `agg_out_ts_ns`) and every REST order round-trip (`dispatch_ts_ns`, `ack_ts_ns`).
- **Processing Logic:** Maintain rolling `60 s` p50/p95/p99 histograms, bad-tick rate, disconnect count, and socket saturation per broker. Compute health score `H in [0.0, 100.0]` and publish every `5 s` to `tf.broker.health.{broker_account_id}` and Prometheus.

#### `FR-C01-11` — Live Broker-Fetched Account State (`LiveBrokerAccountState`)
- **Inputs:** Broker REST endpoints for margins/funds, positions, and holdings across `Dhan (1)`, `Zerodha (2)`, and `Fyers (3)`.
- **Processing Logic:**
  1. Never trust local database capital fields as authoritative in live mode. Fetch **`LiveBrokerAccountState`** (`broker_id`, `available_cash_paise`, `collateral_margin_paise`, `utilized_margin_paise`, `free_margin_paise`, `live_positions[]`, `live_holdings[]`, `fetched_at_ns`) directly from all three brokers on boot (`08:45 IST`), every **`15 s`** (`TTL <= 30 s` in Valkey `tf:broker:account_state:{broker_account_id}`), and **synchronously (`<= 5 s` freshness)** immediately before EVERY `OrderIntent::Opening` or `OrderIntent::ScaleIn`.
  2. Cache freshness gate: if `now_ns - fetched_at_ns > 30_000_000_000` (`30 s`), **fail closed** returning `BlockReason::StaleBrokerCapital` and fire [C12](C12_notification_alerting_engine.md) `P0` **`STALE_BROKER_CAPITAL`**. Protective `OrderIntent::RiskReducing` and `EmergencyFlatten` orders bypass the freshness block so open exposure can always be closed.
- **Outputs:** Authoritative `LiveBrokerAccountState` published to [C03](C03_indian_rms_span_charges.md), [C18](C18_lifecycle_broker_approval_gates.md), and [UI](UI_operator_command_center.md).
- **Error Cases:** Broker funds API returns HTTP `5xx`/timeout -> retain last timestamped snapshot solely for UI display marked `STALE`, hard-block `Opening`/`ScaleIn` past `30 s`, and retry on `5 s` backoff.

### 2.2 Non-Functional Requirements & SLA Table
| ID | Metric | Target SLA | Verification Method |
|---|---|---|---|
| `NFR-C01-01` | WS binary decode + normalize + dedup latency | `< 20 µs` p99 (`< 5 µs` p50) | Criterion microbenchmark on M-series P-core |
| `NFR-C01-02` | Aggregate multi-broker L5 throughput | `>= 250_000` `TickL5`/sec burst (expiry day) | Synthetic 3-broker binary replay load test |
| `NFR-C01-03` | Hot-path heap allocations per tick | `0` bytes / `0` `malloc` calls | Custom counting global allocator in unit test |
| `NFR-C01-04` | Black-76 single-contract price + all 5 Greeks | `< 60 ns` CPU (`< 5 ns`/contract batched Metal via [C15](C15_apple_silicon_compute_engine.md)) | Criterion + Metal parity benchmark |
| `NFR-C01-05` | Hybrid IV solver latency (warm start / cold start) | `< 180 ns` warm / `< 900 ns` cold p99 | Criterion benchmark across 100k strikes |
| `NFR-C01-06` | Peer-broker failover switchover | `< 50 ms` on heartbeat stall or TCP RST | [C20](C20_chaos_verification_harness.md) WS blackhole fault drill |
| `NFR-C01-07` | Order REST dispatch overhead (C02 -> wire) | `< 500 µs` p99 (excluding network RTT) | Integration latency trace via Tempo |
| `NFR-C01-08` | Secret leakage in logs, traces, errors, Valkey | `0` occurrences | Automated regex/canary secret leak suite |

### 2.3 Configuration & Tuning Reference
| Key Name | Type | Default | Unit | Valid Range | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `TF_C01_TOTP_MIN_REMAINING_SEC` | `u8` | `3` | seconds | `[1..10]` | If `rem < val`, sleep `(rem + 1) s` and regenerate; values outside range fail startup validation. |
| `TF_C01_AUTH_MAX_AUTO_RETRIES` | `u8` | `2` | retries | `[1..3]` | On reaching max retries, halt auto-login immediately and transition to `ManualAuthRequired`. |
| `TF_C01_WS_SHARD_HEADROOM_RATIO` | `f64` | `0.90` | ratio | `[0.50..0.98]` | Opens a new socket when shard hits `floor(cap * ratio)`; rejects new Tier-2 subs if all sockets full. |
| `TF_C01_DEDUP_BUCKET_MS` | `u64` | `50` | ms | `[10..500]` | Bucketizes `exchange_ts_ns`; `<= 9` rejected at boot; `500` coarsens dedup to half-second. |
| `TF_C01_OUTLIER_BPS` | `u32` | `150` | bps | `[25..1000]` | Deviation `> val` bps vs peer median quarantines tick; `== val` is accepted. |
| `TF_C01_BAD_TICK_ALERT_PER_MIN` | `u32` | `5` | ticks/min | `[1..100]` | Strictly `> val` quarantined ticks in rolling 60s fires C12 `P1` and demotes broker rank. |
| `TF_C01_ZOMBIE_SOCKET_MS` | `u64` | `5000` | ms | `[1000..30000]` | During C10 `CONTINUOUS`, zero frames for `>= val` forces TCP close + jittered reconnect. |
| `TF_C01_GAP_THRESHOLD_MS` | `u64` | `5000` | ms | `[1000..60000]` | All-broker silence `>= val` marks `FeedStale` and triggers `BACKFILL_SYNTH` upon recovery. |
| `TF_C01_RECON_INTERVAL_SEC` | `u64` | `20` | seconds | `[10..60]` | Exact polling period during active sessions; clamped/rejected outside `[10..60]` at boot. |
| `TF_C01_RECON_INFLIGHT_GRACE_MS` | `u64` | `5000` | ms | `[1000..15000]` | Orders submitted `< val` ms ago are skipped in drift check to avoid false `GHOST_LOCAL_ORDER`. |
| `TF_C01_RECON_MARGIN_DRIFT_PCT` | `f64` | `5.0` | percent | `[0.5..25.0]` | Triggers `MARGIN_MISMATCH` when `|broker_avail - c03_avail| / max(1, broker_avail) * 100 > val`. |
| `TF_C01_HALT_ON_EXTERNAL_TRADE` | `bool` | `true` | flag | `{true, false}` | If `true`, `EXTERNAL_MANUAL_ORDER` auto-triggers C19 broker-scope `HALT_NEW_ENTRIES`. |
| `TF_C01_WS_PROXY_CONFLATE_MS` | `u64` | `100` | ms | `[0..5000]` | `0` disables conflation (raw stream); `> 0` emits latest tick per key each interval. |
| `TF_C01_WS_PROXY_CLIENT_QUEUE` | `usize` | `1024` | frames | `[64..16384]` | Full queue drops oldest frame for that client only; increments drop metric. |
| `TF_C01_WS_PROXY_UNSUB_GRACE_SEC` | `u64` | `30` | seconds | `[5..300]` | Waits `val` seconds at `ref_count == 0` before sending upstream broker unsubscribe. |
| `TF_C01_WS_PROXY_MAX_SYMS_PER_CLIENT` | `usize` | `500` | symbols | `[10..3000]` | Excess symbols in subscribe frame are rejected with `LIMIT_EXCEEDED`. |
| `TF_C01_NTP_MAX_SKEW_MS` | `u64` | `250` | ms | `[50..1000]` | Host NTP drift `> val` fires C12 `P1` and marks latency samples `FLAG_CLOCK_SKEW`. |
| `TF_C01_EMERGENCY_OPS_RESERVE_PCT` | `u8` | `20` | percent | `[10..40]` | Reserves `val%` of each broker's order/cancel OPS bucket strictly for `OrderIntent::EmergencyFlatten` and C19 `tf-watchdog` `CANCEL_ALL`. |
| `TF_C01_ACCOUNT_STATE_POLL_SEC` | `u64` | `15` | seconds | `[5..20]` | Background refresh cadence for `LiveBrokerAccountState` across Dhan, Zerodha, and Fyers. |
| `TF_C01_ACCOUNT_STATE_TTL_SEC` | `u64` | `30` | seconds | `[15..60]` | Strictly `> val` s age fails closed (`BlockReason::StaleBrokerCapital`) and fires C12 `P0` `STALE_BROKER_CAPITAL`. |
| `TF_C01_PRE_ORDER_FRESHNESS_SEC` | `u64` | `5` | seconds | `[1..10]` | Max snapshot age allowed before synchronous REST refresh ahead of `Opening`/`ScaleIn`. |
| `TF_C01_MAX_ACTIVE_UNDERLYINGS_PER_BROKER` | `u8` | `20` | symbols | `[1..20]` | Top-20 conviction intraday MIS cap per broker (`ADR-C16-05`, `<= 52` active live symbols total: `20` Zerodha EQ, `20` Dhan F&O, `12` Fyers MCX; setting `1` enables optional legacy single-symbol lock firing C12 `P2` `BROKER_SINGLE_SYMBOL_LOCK_BLOCK`). |

---

## 3. Out of Scope

| Excluded Responsibility | Owning Component | Boundary Contract |
|---|---|---|
| Multi-year Parquet storage, nightly compaction, Bronze/Silver/Gold retention, DataFusion SQL | [C13 Medallion Data Pipeline](C13_medallion_data_pipeline.md) | C01 publishes `tf.ticks.l5.*` and raw binary frames; C13 owns persistence and compaction. |
| Order lifecycle FSM, Smart/Split/Hedge-First Basket execution, Self-Trade Prevention (STP), L5 fill simulator | [C02 OMS & L5 Simulator](C02_oms_l5_simulator.md) | C02 issues single-leg `BrokerOrderCommand`s to C01; C01 translates and routes them verbatim. |
| Local SPAN margin calculation, 50:50 collateral rules, statutory fee formulas | [C03 Indian RMS & SPAN](C03_indian_rms_span_charges.md) | C01 supplies live broker `BrokerMarginSnapshot`; C03 enforces risk rules. |
| Exchange holiday calendars, AMO window rules, historical lot/freeze/ban/corporate-action schedules | [C10 Bi-Temporal Market Rules](C10_bitemporal_market_rules_ledger.md) | C01 reads C10's `as_of(ts)` session state and contract specs; never hardcodes holidays. |
| Strategy signal generation, alpha indicators, ML model inference | [C04 Strategy Discovery](C04_automated_strategy_discovery.md), [C05 Strategy ML](C05_strategy_ml_runtime_management.md) | C04/C05 consume Silver/Gold ticks and live NATS streams downstream. |
| Promotion Certificate signing and verification, atomic kill-switch latch | [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md), [C19 Kill Switch](C19_failsafe_kill_switch.md) | C01 refuses live orders without a valid `C18` authorization token forwarded by C09/C02. |
| Solving or bypassing CAPTCHAs, Cloudflare Turnstile, or anti-bot challenges | **Prohibited System-Wide** | Immediately halts automated login and escalates to operator UI login via [C12](C12_notification_alerting_engine.md). |

---

## 4. Assumptions & Verified Preconditions

### 4.1 Explicit Verified Preconditions & Runtime Checks
Every dependency C01 relies on is verified programmatically at startup and continuously at runtime — zero blind assumptions are allowed:

| ID | Precondition | Verification Mechanism & Cadence | Deterministic Fallback if Violated |
|---|---|---|---|
| `PRE-C01-01` | OpenBao is unsealed and holds valid secret bundles for enabled accounts. | Startup probe `GET /v1/sys/health` + KV v2 schema read for every enabled `broker_account_id`; rechecked every `300 s`. | Fail-closed: refuse `Authenticating` transition, fire `P0` C12 alert, expose `OPENBAO_UNAVAILABLE` health status. |
| `PRE-C01-02` | Host wall clock is NTP-synchronized within `±250 ms` of UTC. | Startup + `60 s` check via `chronyc tracking` / NTP stratum probe + median offset against broker `exchange_ts_ns`. | Switch internal sequencing purely to `Instant::now()`, set `FLAG_CLOCK_SKEW` on latency metrics, fire `P1` C12 alert. |
| `PRE-C01-03` | Envoy static egress IP matches the SEBI-whitelisted IP registered in OpenBao. | Startup + `300 s` probe through Envoy egress check endpoint comparing resolved public IPv4 against `static_egress_ip`. | Allow read-only market data; **hard-block live order placement** (`EGRESS_IP_MISMATCH`) and fire `P0` C12 alert. |
| `PRE-C01-04` | [C10](C10_bitemporal_market_rules_ledger.md) calendar snapshot for today is loaded and fresh. | Startup check comparing `c10_snapshot.trading_date == today_ist`. | Block automated session transitions and live orders; fire `P1` C12 alert and trigger C11 C10-sync retry. |
| `PRE-C01-05` | Broker exposes full L5 depth on subscribed contracts. | Per-packet depth-level inspection during binary decoding (`bids[1..4]` / `asks[1..4]`). | Never fabricate depth in `LIVE_REAL`; set `FLAG_PARTIAL_DEPTH` and prefer peer broker with complete L5 depth in aggregator. |
| `PRE-C01-06` | Active broker API plan exposes required capabilities (`supports_client_tag`, `splits_cash_collateral`, WS & Historical entitlements). | Startup capability handshake (`/profile` + tag metadata check + margin field check + 1-symbol test subscribe + 1-candle test fetch) populating `C01::BrokerCapabilities`. | If `supports_client_tag == false`, refuse `Live` mode (C02 `PRE-C02-01`); if `splits_cash_collateral == false`, flag C03 conservative 50:50 override (`PRE-C03-02`); disable missing WS/historical flag and alert `P2`. |
| `PRE-C01-07` | Single-host active session lock (`host_session_locks`, `RACE-19`) is owned exclusively by this machine before opening live broker sockets or placing orders. | Boot pre-flight queries PostgreSQL `host_session_locks` verifying `host_fingerprint_hash == current_host_fingerprint` (or expired TTL takeover completed atomically with bumped `lock_epoch`). | **Fail-closed concurrent-session rejection:** refuse live broker auth/sockets, emit C12 `P0` **`STALE_HOST_SESSION_LOCK`** alert, and exit cleanly (verified by C20 Drill `D13`). |
| `PRE-C01-08` | Authoritative `LiveBrokerAccountState` is fetched live (`TTL <= 30 s`, synchronous `<= 5 s` before `Opening`/`ScaleIn`). | Boot (`08:45 IST`), `15 s` background poll, and synchronous pre-order freshness check against `fetched_at_ns`. | Fail-closed: return `BlockReason::StaleBrokerCapital`, fire C12 `P0` **`STALE_BROKER_CAPITAL`**, keep `RiskReducing`/`EmergencyFlatten` enabled. |

---

## 5. Omissions & Planned Deferrals

### 5.1 Confirmation of Zero v1 Specification Omissions
All v1 functional requirements, 3-broker segment-locked adapter capabilities, live account-state contracts, fixed-point `TickL5` memory layout, OpenBao secret layout, RFC 6238 TOTP timing guards, Black-76 + SVI math, L5 synthesis formulas, Envoy egress controls, WS Proxy wire frames, and 9-case REST reconciliation taxonomy are **100% specified** in this document with concrete defaults and zero placeholders.

### 5.2 Full v1 Scope Confirmation (Zero Deferrals)
All broker-gateway capabilities, wire decoders (including Dhan 20-Level Depth top-5 extraction and FYERS General WebSocket private order streams), plan-tier auto-detection (`STANDARD` vs `PRIME`), **4 Segregated Broker Lanes (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`)**, `RACE-23` monotonic sequence watermark failover, and `ws_lane_assignments` / `ws_lane_failover_events` persistence (`m0023`) are **100% in v1 scope with zero deferrals**. `BrokerId` reserves values `4..254` and `BrokerExecutionAdapter` stays protocol-agnostic purely as clean hexagonal architecture boundaries inside `crates/tf-brokers/src/adapters/`.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crate & Module Layout
```text
crates/
├── tf-core/src/
│   ├── instrument.rs      # Canonical InstrumentId parser/formatter, InstrumentKey(u64) Blake3 interner
│   ├── price.rs           # Price(i64) (1e-4 INR), Paise(i64) (1e-2 INR), checked arithmetic & tick rounding
│   ├── tick.rs            # #[repr(C, align(128))] TickL5 (256 B), DepthLevel (16 B), Provenance, flags
│   ├── broker_types.rs    # BrokerId, Exchange, Segment, Side, OrderType, Product, Validity, OrderStatus, BrokerError
│   └── secret.rs          # SecretString (ZeroizeOnDrop + redacted Debug/Display)
├── tf-black76/src/
│   ├── pricing.rs         # Black-76 C/P pricing, all 5 Greeks, put-call parity verifier
│   ├── iv_solver.rs       # Hybrid Newton-Raphson (8 iter) + Brent (64 iter) IV solver
│   ├── svi.rs             # SVI smile w(k) calibrator + Gatheral/Lee no-arbitrage validator
│   └── backfill.rs        # ChaCha8Rng Brownian bridge + Futures-driven Black-76 + L5 spread/depth synthesizer
└── tf-brokers/                # Single canonical broker crate (1 of 22 crates/tf-*); isolated from tf-research-worker (ARCH-04)
    ├── proto/                 # Checked-in fyers_tbt.proto (Fyers TBT)
    └── src/
        ├── traits.rs          # BrokerSessionAuth, InstrumentMasterAdapter, LiveFeedAdapter, HistoricalAdapter, BrokerExecutionAdapter
        ├── auth.rs            # OpenBao KV v2 client, RFC 6238 TOTP (<3s boundary wait), CAPTCHA circuit breaker
        ├── l5_agg.rs          # Multi-broker sharding, fastest-arrival dedup, cross-broker outlier quarantine
        ├── rate_limiter.rs    # Priority token buckets (20% reserved strictly for EmergencyFlatten & C19 tf-watchdog CANCEL_ALL)
        ├── reconciler.rs      # 15-30s REST poller & 9-variant ReconciliationDiffKind engine
        ├── ws_proxy.rs        # Reference-counted external WS proxy & per-client conflation ring
        └── adapters/          # 3 internal broker modules (feature flags broker-{dhan,zerodha,fyers})
            ├── dhan.rs        # Dhan HQ v2 (F&O lock): auth, master, LE binary WS decoder, REST exec & rolling options
            ├── zerodha.rs     # Zerodha Kite v3 (EQ lock): auth, master, BE binary WS decoder, REST exec & historical
            └── fyers.rs       # Fyers v3 (MCX lock): auth, master, HSM BE + Prost TBT WS decoder, REST exec & cont_flag historical
services/
├── market-ingestor/       # Native macOS P-core binary: runs C01 Aggregator + Auth + Reconciler + C13 Hot Publisher
└── api-gateway/           # Docker service: exposes External WS Proxy + Operator Manual-Auth & Broker Health API
```

### 6.2 Core Rust Structs, Enums & Traits
```rust
#[repr(transparent)] #[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Price(pub i64); // Scaled by 10_000 (₹1.00 = 10_000, ₹0.05 = 500, ₹0.01 = 100)
#[repr(transparent)] #[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Paise(pub i64); // Monetary ledger totals (₹1.00 = 100)
#[repr(transparent)] #[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct InstrumentKey(pub u64); // Blake3("TF_INST_V1\0" || canonical_id)[0..8] LE
#[repr(u8)] #[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub enum BrokerId { Dhan = 1, Zerodha = 2, Fyers = 3, Sim = 255 }
#[repr(u8)] #[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub enum Provenance { LIVE_REAL = 1, HIST_REAL = 2, BACKFILL_SYNTH = 3, FULL_SYNTH = 4 }
#[repr(C)] #[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub struct DepthLevel { pub price: i64, pub qty: u32, pub orders: u16, pub _pad: u16 } // Exact 16 B; price=0 => empty

/// Exact 256-byte, 128-byte cache-line aligned market tick (2 Apple Silicon cache lines).
/// Invariants: size_of::<TickL5>() == 256, align_of::<TickL5>() == 128.
#[repr(C, align(128))]
#[derive(Copy, Clone, Debug)]
pub struct TickL5 {
    pub instrument_key: u64,    // offset 0  (8B)
    pub exchange_ts_ns: i64,    // offset 8  (8B) UTC nanoseconds from exchange
    pub recv_ts_ns: i64,        // offset 16 (8B) Host UTC nanoseconds on socket read
    pub agg_out_ts_ns: i64,     // offset 24 (8B) Aggregator emission timestamp
    pub ltp: i64,               // offset 32 (8B) Last Traded Price (1e-4 INR)
    pub atp: i64,               // offset 40 (8B) Average Traded Price (1e-4 INR)
    pub volume: u64,            // offset 48 (8B) Session cumulative volume
    pub oi: u64,                // offset 56 (8B) Open Interest (0 for EQ)
    pub ltq: u32,               // offset 64 (4B) Last Traded Quantity
    pub total_buy_qty: u32,     // offset 68 (4B) Exchange total buy depth
    pub total_sell_qty: u32,    // offset 72 (4B) Exchange total sell depth
    pub flags: u16,             // offset 76 (2B) 0x0001=CROSSED,0x0002=OUTLIER,0x0004=PARTIAL_L5,0x0008=CLOCK_SKEW,0x0010=PRE_OPEN,0x0020=FLAG_SUBTICK_EXACT (CompactL5Codec v2)
    pub broker_id: BrokerId,    // offset 78 (1B)
    pub provenance: Provenance, // offset 79 (1B)
    pub seq_no: u64,            // offset 80 (8B) Monotonic per-instrument aggregator sequence
    pub _reserved: [u8; 8],     // offset 88 (8B) Zeroed future extension bytes
    pub bids: [DepthLevel; 5],  // offset 96  (80B) Strictly descending non-zero prices
    pub asks: [DepthLevel; 5],  // offset 176 (80B) Strictly ascending non-zero prices
}

#[repr(u8)] #[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub enum OrderIntent { Opening = 0, ScaleIn = 1, RiskReducing = 2, EmergencyFlatten = 3 }

/// Authoritative live account state fetched from Dhan, Zerodha, and Fyers REST APIs.
#[derive(Clone, Debug)]
pub struct LiveBrokerAccountState {
    pub broker_id: BrokerId,               // Dhan=1, Zerodha=2, Fyers=3
    pub available_cash_paise: Paise,
    pub collateral_margin_paise: Paise,
    pub utilized_margin_paise: Paise,
    pub free_margin_paise: Paise,
    pub live_positions: Vec<BrokerPosition>,
    pub live_holdings: Vec<BrokerHolding>,
    pub fetched_at_ns: i64,                // > 30s stale -> BlockReason::StaleBrokerCapital
}

/// Static + startup-verified broker adapter capabilities consumed by C02 (PRE-C02-01) and C03 (PRE-C03-02).
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct BrokerCapabilities {
    pub broker_id: BrokerId,
    pub locked_segment: Segment,        // Dhan=FNO, Zerodha=EQ, Fyers=COM
    pub max_active_underlyings: u8,     // Default 20 per broker (ADR-C16-05; <= 52 active total; optional legacy = 1)
    pub supports_client_tag: bool,      // Must be true for Live mode (C02 PRE-C02-01: 18-char broker_tag echo)
    pub max_client_tag_len: u8,         // 20 (Zerodha), 30 (Dhan/Fyers)
    pub splits_cash_collateral: bool,   // Consumed by C03 PRE-C03-02 (SEBI 50:50 cash vs pledged split)
    pub ws_max_tokens_per_socket: u32,
    pub ws_max_sockets: u8,
    pub order_rps_cap: u16,
    pub emergency_ops_reserve_pct: u8,  // Default 20% reserved strictly for EmergencyFlatten & C19 CANCEL_ALL
    pub supports_l5_depth: bool,
    pub supports_historical_rest: bool,
}

/// Outbound execution command mirroring C02's 1:1 22-char client_order_id <-> 18-char broker_tag codec.
#[derive(Clone, Debug)]
pub struct BrokerOrderCommand {
    pub client_order_id: [u8; 22],      // "TF-{mode_1}-{epoch_day_5}-{shard_2}-{seq_8}"
    pub broker_tag: [u8; 18],           // "TF{mode_1}{epoch_day_5}{shard_2}{seq_8}" (<= 20 chars alphanumeric)
    pub broker_account_id: uuid::Uuid,
    pub instrument_key: InstrumentKey,
    pub side: Side,
    pub order_type: OrderType,
    pub product: Product,
    pub validity: Validity,
    pub qty: u32,
    pub limit_price: Price,
    pub trigger_price: Price,
    pub intent: OrderIntent,            // EmergencyFlatten routes via 20% reserved emergency OPS bucket
    pub cert_hash: [u8; 32],            // C18 Ed25519 cert hash (must be non-zero for live Opening/ScaleIn)
    pub algo_id: String,
}

#[async_trait::async_trait]
pub trait BrokerExecutionAdapter: Send + Sync {
    fn broker_id(&self) -> BrokerId;
    fn capabilities(&self) -> BrokerCapabilities;
    async fn place_order(&self, cmd: &BrokerOrderCommand) -> Result<BrokerOrderAck, BrokerError>;
    async fn modify_order(&self, cmd: &BrokerModifyCommand) -> Result<BrokerOrderAck, BrokerError>;
    async fn cancel_order(&self, broker_order_id: &str) -> Result<BrokerCancelAck, BrokerError>;
    async fn cancel_all(&self) -> Result<Vec<BrokerCancelAck>, BrokerError>;
    async fn order_book(&self) -> Result<Vec<BrokerOrderState>, BrokerError>;
    async fn trade_book(&self) -> Result<Vec<BrokerTrade>, BrokerError>;
    async fn positions(&self) -> Result<Vec<BrokerPosition>, BrokerError>;
    async fn holdings(&self) -> Result<Vec<BrokerHolding>, BrokerError>;
    async fn margins(&self) -> Result<BrokerMarginSnapshot, BrokerError>;
}
```

### 6.3 Storage, Cache, Stream & OpenBao Contracts

#### PostgreSQL 17 DDL (`crates/app-migrations/src/m0008_tf_c01_brokers_and_instruments.rs`)
```sql
CREATE TABLE broker_accounts (
    broker_account_id UUID PRIMARY KEY, broker_id SMALLINT NOT NULL CHECK (broker_id IN (1,2,3,255)),
    account_label TEXT NOT NULL UNIQUE, client_code TEXT NOT NULL,
    vault_secret_path TEXT NOT NULL CHECK (vault_secret_path LIKE 'secret/truefill/c01/brokers/%'),
    static_egress_ip INET NOT NULL, algo_id TEXT NOT NULL,
    ws_max_tokens_sock INTEGER NOT NULL CHECK (ws_max_tokens_sock BETWEEN 100 AND 10000),
    ws_max_sockets SMALLINT NOT NULL CHECK (ws_max_sockets BETWEEN 1 AND 10),
    order_rps_cap SMALLINT NOT NULL CHECK (order_rps_cap BETWEEN 1 AND 100),
    is_enabled BOOLEAN NOT NULL DEFAULT TRUE, is_live_execution BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE instrument_master (
    instrument_key BIGINT PRIMARY KEY, canonical_id TEXT NOT NULL UNIQUE,
    exchange TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')), underlying TEXT NOT NULL,
    segment TEXT NOT NULL CHECK (segment IN ('EQ','FNO','COM')),
    instrument_type TEXT NOT NULL CHECK (instrument_type IN ('EQ','FUT','CE','PE')),
    expiry_date DATE, strike_1e4 BIGINT NOT NULL DEFAULT 0 CHECK (strike_1e4 >= 0), isin TEXT,
    lot_size INTEGER NOT NULL CHECK (lot_size >= 1), tick_size_1e4 BIGINT NOT NULL CHECK (tick_size_1e4 >= 1),
    freeze_qty INTEGER NOT NULL CHECK (freeze_qty >= 0), active_on_date DATE NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_inst_chain ON instrument_master (exchange, underlying, expiry_date, strike_1e4, instrument_type);
CREATE TABLE broker_token_map (
    broker_id SMALLINT NOT NULL CHECK (broker_id IN (1,2,3)), trading_date DATE NOT NULL,
    broker_token TEXT NOT NULL, broker_trading_sym TEXT NOT NULL,
    instrument_key BIGINT NOT NULL REFERENCES instrument_master(instrument_key),
    PRIMARY KEY (broker_id, trading_date, broker_token), UNIQUE (broker_id, trading_date, instrument_key)
);
CREATE TABLE reconciliation_diffs (
    diff_id BIGSERIAL PRIMARY KEY, detected_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    broker_account_id UUID NOT NULL REFERENCES broker_accounts(broker_account_id),
    diff_kind TEXT NOT NULL CHECK (diff_kind IN (
        'MISSED_WS_FILL','MISSED_WS_REJECT_OR_CANCEL','GHOST_LOCAL_ORDER',
        'EXTERNAL_MANUAL_ORDER','BROKER_AUTO_SQOFF','POSITION_QTY_DRIFT',
        'POSITION_AVG_PRICE_DRIFT','MARGIN_MISMATCH','HOLDINGS_CORPORATE_DRIFT'
    )),
    instrument_key BIGINT REFERENCES instrument_master(instrument_key),
    broker_order_id TEXT, client_order_id CHAR(22), broker_tag CHAR(18), local_state_json JSONB NOT NULL, broker_state_json JSONB NOT NULL,
    severity TEXT NOT NULL CHECK (severity IN ('P0','P1','P2')),
    resolution_state TEXT NOT NULL DEFAULT 'OPEN' CHECK (resolution_state IN ('OPEN','AUTO_HEALED','OPERATOR_RESOLVED')),
    resolved_at TIMESTAMPTZ
);
CREATE INDEX idx_recon_open ON reconciliation_diffs (broker_account_id, resolution_state, detected_at DESC);
CREATE TABLE broker_health_events (
    event_id BIGSERIAL PRIMARY KEY, recorded_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    broker_account_id UUID NOT NULL REFERENCES broker_accounts(broker_account_id),
    auth_state TEXT NOT NULL, feed_p95_us INTEGER NOT NULL, order_rtt_p95_ms INTEGER NOT NULL,
    bad_ticks_1m INTEGER NOT NULL, active_sockets SMALLINT NOT NULL, subscribed_tokens INTEGER NOT NULL,
    health_score REAL NOT NULL CHECK (health_score BETWEEN 0.0 AND 100.0)
);
```

#### Valkey Keys, NATS Subjects & OpenBao Paths
- **OpenBao KV v2 Paths** *(note: OpenBao's KV v2 mount translates logical path `secret/truefill/...` to HTTP API path `secret/data/truefill/...`)*:
  - `secret/truefill/c01/brokers/{broker_account_id}` (API: `secret/data/truefill/c01/brokers/{broker_account_id}`) -> static credentials (`api_key`, `api_secret`, `client_id`, `password_or_mpin`, `totp_seed_base32`, `redirect_uri`, `algo_id`, `static_egress_ip`).
  - `secret/truefill/c01/sessions/{broker_account_id}` (API: `secret/data/truefill/c01/sessions/{broker_account_id}`) -> active daily session/feed tokens (TTL `24 h`, auto-purged at `00:30 IST`; also granted **read-only** to [C19](C19_failsafe_kill_switch.md) `tf-watchdog` strictly for emergency `CANCEL_ALL`).
- **Valkey Keys (`tf:<domain>:<key>`):**
  - `tf:l5:latest:{instrument_key}` -> raw 256-byte binary `TickL5` snapshot (TTL `86_400 s`).
  - `tf:greeks:latest:{underlying}` -> latest 1-second Black-76 option-chain Greeks + SVI snapshot (TTL `300 s`).
  - `tf:broker:session:{broker_account_id}` -> JSON metadata `{state, expires_at_utc, last_auth_utc, auth_mode}` (zero secrets; TTL `86_400 s`).
  - `tf:broker:ratelimit:{broker_account_id}:{endpoint_class}` -> token-bucket telemetry mirror (including reserved `20%` emergency OPS headroom).
  - `tf:broker:account_state:{broker_account_id}` -> latest `LiveBrokerAccountState` JSON snapshot (`TTL <= 30 s`; stale `> 30 s` triggers `BlockReason::StaleBrokerCapital`).
- **NATS Subjects (`tf.<domain>.<entity>`):**
  - `tf.ticks.l5.{exchange}.{underlying}.{instrument_key}` -> 256-byte binary `TickL5` (NATS Core hot path + `TF_TICKS_LIVE` JetStream mirror).
  - `tf.greeks.{underlying}` -> batched option chain Greeks + SVI surface frame (`1 s` cadence).
  - `tf.broker.updates.{broker_account_id}` -> real-time WS order/trade/position JSON/MsgPack updates (`TF_BROKER_EVENTS` JetStream `DiscardNew`).
  - `tf.broker.health.{broker_account_id}` -> `5 s` health telemetry, `OFFLINE`/`ONLINE` auth state & failover notices.
  - `tf.broker.sub.add` / `tf.broker.sub.remove` -> internal WS proxy subscription RPCs.

### 6.4 Internal & OpenAPI 3.1 Interfaces
| Interface | Method / Path | Request / Payload | Response / Error Codes |
|---|---|---|---|
| **Broker Health Summary** | `GET /api/v1/brokers/health` | Query `?broker_account_id=` | `200 OK` array of `{broker_account_id, auth_state, feed_p95_us, order_rtt_p95_ms, active_sockets, subscribed_tokens, health_score}` |
| **Manual OAuth Callback** | `POST /api/v1/brokers/{id}/manual-auth` | `{request_token_or_code, totp_operator_confirm}` | `200 OK {state: "ACTIVE", expires_at}` / `401 AUTH_FAILED` / `409 CAPTCHA_REQUIRED` |
| **Instrument Chain Lookup** | `GET /api/v1/instruments/chain` | `?exchange=NSE&underlying=NIFTY&expiry=20261231&strikes_around_atm=10` | `200 OK {spot_or_fut_ltp, atm_strike_1e4, strikes: [{strike_1e4, ce_key, pe_key, lot_size}]}` |
| **Reconciliation Diffs** | `GET /api/v1/brokers/reconciliation/diffs` | `?state=OPEN&severity=P0` | `200 OK` paginated `ReconciliationDiff` records; `POST .../resolve` (requires TOTP + audit reason) |
| **External WS Proxy** | `WSS /ws/v1/market-data` | JSON control frames: `{"op":"auth","token":"..."}`, `{"op":"subscribe","instruments":[...],"mode":"l5|l5_json|ltp","conflate_ms":100}`, `{"op":"unsubscribe","instruments":[...]}` | Binary frame `[ver:u8=1][type:u8=1][count:u16][count*256B TickL5]` or JSON `ack`/`pong`/`error` (`AUTH_REQUIRED`, `LIMIT_EXCEEDED`, `UNKNOWN_INSTRUMENT`) |

### 6.5 Cross-Cluster Integration & Handshake Matrix

| Peer Component | Direction | Exact Handshake Channel (NATS / Valkey / SQL / OpenBao / Trait) | Contract Invariant & Payload | Failure-Propagation Behavior |
|---|---|---|---|---|
| **[C10 Market Rules](C10_bitemporal_market_rules_ledger.md)** | Upstream Producer | NATS `tf.rules.snapshot.updated`, `tf.rules.session.transition`; Rust `RulesProvider` (`Arc<RulesSnapshot>`) | Validates `lot_size`, `tick_size_1e4`, `freeze_qty`, `strike_step_1e4`, and active `(exchange, segment)` `SessionPhase` during master sync and live staleness watchdogs. | Stale or missing C10 snapshot blocks automated session transitions and live orders (`PRE-C01-04`), fires C12 `P1`, and triggers C11 C10-sync retry. |
| **[C11 Jobs](C11_resumable_job_workflow_engine.md)** | Upstream Producer | Pre-Market DAG (`08:30/08:45 IST`, per-broker `DEGRADED_CONTINUE`); Lane 1 mid-morning re-auth job; NATS `tf.broker.health.{broker_account_id}` | Orchestrates morning auth, daily master sync, `LiveBrokerAccountState` bootstrap, and backfill jobs. Single broker auth failure (e.g., `Fyers(3)`) marks that broker `OFFLINE` while healthy brokers complete warming. | Failed broker blocks routing (`0` leaked orders) and fires C12 `P0`; mid-morning Lane 1 re-auth restores broker `ONLINE` with zero restart of `trading-engine` (C20 Drill 11). |
| **[C13 Lakehouse](C13_medallion_data_pipeline.md)** | Downstream Consumer | NATS `tf.ticks.l5.{exchange}.{underlying}.{instrument_key}`, `tf.greeks.{underlying}`, `tf.broker.updates.{broker_account_id}`, `tf.broker.health.{broker_account_id}`; Valkey `tf:l5:latest:{instrument_key}`, `tf:greeks:latest:{underlying}` | Receives zero-backpressure 256B `TickL5`, raw binary Bronze frames, execution updates (`TF_BROKER_EVENTS` `DiscardNew`), and `BACKFILL_SYNTH` gap patches. | Bronze disk spill never stalls C01/C09 live hot path; C13 EOD `DQ-07` triggers C01 REST historical + Black-76 backfill if coverage `< 99.5%`. |
| **[C02 OMS](C02_oms_l5_simulator.md)** | Bidirectional | Rust `BrokerExecutionAdapter` (`BrokerOrderCommand`, `BrokerCapabilities::supports_client_tag`); NATS `tf.broker.updates.{broker_account_id}` | Enforces 1:1 22-char `client_order_id` (`TF-{m}-{d5}-{s2}-{seq8}`) <-> 18-char alphanumeric `broker_tag` (`<= 20 chars`). Refuses `Live` mode if `supports_client_tag == false` (`PRE-C02-01`). | Network `5xx`/timeout returns `TransportTimeout` (`AMBIGUOUS_ACK`); C01 never blind-retries `place_order`, polling `order_book()` by `broker_tag` instead. |
| **[C03 RMS](C03_indian_rms_span_charges.md)** | Downstream Consumer | Rust `BrokerExecutionAdapter::margins()` + `BrokerCapabilities::splits_cash_collateral`; `reconciliation_diffs` (`MARGIN_MISMATCH`) | Supplies 15–20 s live `BrokerMarginSnapshot` splitting cash vs pledged collateral (`PRE-C03-02`) for dual-truth `max(Local SPAN, Broker Used)` enforcement. | If `splits_cash_collateral == false`, C03 enforces conservative 50:50 override; corrupt `> 50%` jump discarded by C03 anomaly guard without crashing C01. |
| **[C15 Compute](C15_apple_silicon_compute_engine.md)** | Upstream Provider | Rust `tf_compute::ComputeBackend::price_black76_batch`, `SpscRing128<TickL5>`, `pin_current_thread_qos(ThreadQosRole::LiveHotPath)` | Pins WS aggregator to Apple Silicon P-cores (`0x21`) with 128B-aligned SPSC rings; dispatches large Black-76 batches (`>= 2_048` contracts) to Metal GPU. | Metal fault or parity breach downgrades cleanly to `CpuSimdBackend` (`< 50 ms`) with zero feed stall. |
| **[C18 Gates](C18_lifecycle_broker_approval_gates.md) & [C19 Kill Switch](C19_failsafe_kill_switch.md)** | Upstream / Safety Peer | OpenBao `secret/truefill/c01/sessions/{broker_account_id}` (API `secret/data/truefill/c01/sessions/{broker_account_id}`, read-only for `tf-watchdog`); `20%` emergency OPS lane; `cert_hash` | Rejects live `Opening`/`ScaleIn` lacking non-zero C18 `cert_hash`; routes `OrderIntent::EmergencyFlatten` and `tf-watchdog` `CANCEL_ALL` strictly through reserved `20%` emergency OPS headroom. | Watchdog trip (`> 3_000 ms` missed heartbeat) bypasses `trading-engine` and fires direct C01 REST `CANCEL_ALL` using OpenBao read-only session token; `EXTERNAL_MANUAL_ORDER` trips C19 broker-scope `HALT_NEW_ENTRIES`. |
| **[C22 Screener](C22_autonomous_instrument_screener.md)** | Upstream Producer / Peer | `ActiveUniverseSnapshot` (NATS `tf.screener.universe.updated` + PG/Parquet snapshot); pin check (`RACE-20`, `ARCH-13`) | Drives live WS subscription list & tiering (`TIER_A_FULL_L5`, `TIER_B_1S_L1`, `TIER_C_1M_BARS`); hard position/C18-cert/`PAPER_SHADOW` pins are **never** unsubscribed or demoted. | Invalid or stale C22 snapshot retains previous active universe; attempted demotion of a pinned contract is hard-rejected (`ARCH-13`, `P1` alert) and verified by C20 Drill `D14`. |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

#### Canonical Workspace Crate & Service Tree
Aligned verbatim with [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) and [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) (`22` total `crates/tf-*` workspace crates, including `crates/tf-screener` and `crates/tf-analytics`), all three live broker adapters live inside the single canonical crate `crates/tf-brokers` as internal modules `src/adapters/{dhan,zerodha,fyers}.rs` behind additive Cargo feature flags `broker-{dhan,zerodha,fyers}` (allowing future crate splitting with zero trait or API changes):

```text
crates/
├── tf-core/src/                # Zero-I/O foundation (ARCH-02, rule_tf_core_zero_io)
│   ├── fixed_point.rs          # Price(i64) (1e-4 INR), Paise(i64), checked i128 math
│   ├── instrument.rs           # 6-part InstrumentId parser & BLAKE3 InstrumentKey(u64)
│   ├── market_data.rs          # #[repr(C, align(128))] TickL5 (256 B), DepthLevel (16 B), Provenance
│   ├── broker.rs               # BrokerId(u8), BrokerCapabilities, BrokerError taxonomy
│   ├── order.rs                # OrderIntent::{Opening, ScaleIn, RiskReducing, EmergencyFlatten}
│   ├── codec.rs                # Lossless 22-char client_order_id <-> 18-char alphanumeric broker_tag
│   ├── time.rs                 # Clock facade isolating jiff 1.1.1 (TrueFill domain logic; app-* stays on chrono 0.4)
│   └── secret.rs               # Re-export of app_core::SecretString (zeroize::ZeroizeOnDrop + "[REDACTED]" Debug/Display)
├── tf-black76/src/             # Pure math (zero I/O; depends only on tf-core)
│   ├── pricing.rs              # Black-76 C/P & Cody normal CDF (max |err| < 1e-15)
│   ├── greeks.rs               # Delta, Gamma, Vega_1%, Theta_day, Rho_1%
│   ├── iv_solver.rs            # Hybrid Newton-Raphson (8 iter) + Brent (64 iter, [1e-4, 5.0])
│   ├── svi.rs                  # Raw SVI smile w(k), Gatheral butterfly g(k) >= 0 & calendar check
│   ├── gex.rs                  # Dealer Gamma Exposure & ATM VRP helpers
│   └── backfill.rs             # ChaCha8Rng Brownian bridge + Futures-driven BACKFILL_SYNTH L5 builder
└── tf-brokers/                 # Isolated from tf-research-worker (ARCH-04)
    ├── proto/                  # Checked-in fyers_tbt.proto (Fyers TBT)
    └── src/
        ├── traits.rs           # 5 hexagonal broker traits + BrokerCapabilities handshake
        ├── auth.rs             # OpenBao KV v2 client, totp-rs (<3 s wait), strict Anti-CAPTCHA gate
        ├── l5_agg.rs           # Tier-A dual-broker quorum sharding, 50 ms xxhash64 dedup, 150 bps quarantine
        ├── rate_limiter.rs     # Per-broker OPS token buckets with 20% emergency C19 reserve
        ├── reconciler.rs       # 15 s LiveBrokerAccountState poll + 20 s REST reconciler & 9-variant diff classifier
        ├── ws_proxy.rs         # Reference-counted external WS proxy & 1_024-frame conflation ring
        └── adapters/{dhan,zerodha,fyers}.rs
services/
├── market-ingestor/            # Binary tf-market-ingestor | macOS com.truefill.market-ingestor (P-Core 0x21)
└── api-gateway/                # Binary tf-api-gateway | Docker truefill-api-gateway (observe_router + --dump-openapi)
```

#### Verified `crates.io` OSS Dependencies (`deny.toml`-Compliant)
| Crate & Pinned Version | License (`deny.toml`) | Exact Role in C01 |
|---|---|---|
| `tokio-tungstenite 0.30.0` (`rustls-tls-webpki-roots`) | `MIT` | Pure-Rust TLS WebSocket client for all 3 live Indian brokers (bans `openssl-sys`). |
| `reqwest 0.13` (`rustls`) | `MIT OR Apache-2.0` | Envoy-proxied broker REST execution, live account state/margins, historical candles, and daily master downloads. |
| `prost 0.14.6` (`xtask` pregenerated `.rs`) | `Apache-2.0` | Zero-steady-state-alloc Protobuf decoding for Fyers v3 TBT (`crates/tf-brokers/src/proto_gen/`, no `protoc` in CI). |
| `flate2 1.1` | `MIT OR Apache-2.0` | Optional gzip/zlib decompression for compressed broker frames and master CSV payloads. |
| `totp-rs 6.0.0` (`gen_secret`) | `MIT` | RFC 6238 6-digit TOTP generation wrapped in `SecretString` with `< 3 s` window-boundary sleep. |
| `blake3 1.8.9` | `CC0-1.0 OR Apache-2.0` | Deterministic `InstrumentKey(u64)` interning and `ChaCha8Rng` backfill seeding. |
| `zeroize 1.9` | `Apache-2.0 OR MIT` | `ZeroizeOnDrop` backing `app_core::SecretString` (re-exported as `tf_core::SecretString`) across all OpenBao tokens and credentials. |
| `rtrb 0.3.1` (via `tf-compute::SpscRing128`) | `MIT OR Apache-2.0` | Lock-free `#[repr(align(128))]` SPSC handoff (`0` workspace `unsafe`) to `tf-trading-engine`. |
| `csv 1.3`, `rand_chacha 0.10.1`, `jiff 1.1.1` | `MIT` / `Apache-2.0` | Master CSV parsing (`Dhan`/`Zerodha`/`Fyers`), deterministic bridge PRNG, and `tf-core::time` facade (`app-*` stays on `chrono 0.4`). |
| `sea-orm 2.0`, `async-nats 0.53`, `deadpool-redis 0.23` | `MIT OR Apache-2.0` / `Apache-2.0` | `m0008` catalog persistence, NATS Core/JetStream publishing, and `tf:l5:*`/`tf:broker:*` Valkey state. |

#### Explicit `rust-app-scaffold v1.2.3` Reuse & Anchoring
- **`app-pools` (`ARCH-05`) & `app-cache`:** Supplies all bounded PostgreSQL 17, Valkey 8.1 (`truefill-redis-safety` for `tf:broker:session:*` & `tf:broker:ratelimit:*`; `truefill-redis-cache` for `tf:l5:latest:*`), NATS 2.15, and Envoy-proxied `reqwest 0.13` pools. Pre-dial outbound validation reuses `app_pools::validate_external_url_with_proxy`; option-chain snapshot reads coalesce via `app_cache::SingleFlightGroup` (`MAX_SINGLE_FLIGHT_LOCKS = 1024`).
- **`app-secrets`:** Wraps OpenBao KV v2 (`secret/truefill/c01/brokers/{id}` & `sessions/{id}`) with least-privilege HCL policies denying `tf_autofactory_role` and `PAPER` mode.
- **`app-migrations` (`FACTORY_ANCHOR`):** Registers reversible `m0008_tf_c01_brokers_and_instruments.rs` at `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list` ([Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md)).
- **`app-auth`, `app-audit`, `app-resilience`, `app-telemetry`, `truefill-egress`:** Enforces operator TOTP on `/manual-auth` and diff resolution, immutable audit trails, `app_resilience::RateLimiter` (`DEFAULT_RATE_LIMITER_MAX_ENTRIES = 10_000`) for in-process API rate limiting alongside broker OPS buckets, read-only circuit breakers/retries (`CircuitProbeGuard` RAII release + `408`/`429` retry on read-only calls only; explicitly forbidden on `place_order`), `observe_router` + `--dump-openapi`, and Envoy 1.40 static-IP domain allowlisting (`api.dhan.co`, `api-feed.dhan.co`, `auth.dhan.co`, `api.kite.trade`, `ws.kite.trade`, `kite.zerodha.com`, `api-t1.fyers.in`, `socket.fyers.in`, `data-socket.fyers.in`, plus static master hosts).
- **Scaffold Lifecycle & Hygiene (`S1`–`S8`):** `tf-core`, `tf-black76`, `tf-brokers`, `services/market-ingestor`, and `services/api-gateway` set `publish = false` (`S1`, checked by `ARCH-12`); service entrypoints boot via `app_config::bootstrap_service_config` (`ExitCode::from(78)` on fatal config error) and drain rings/sockets on `app_http::shutdown_signal`; spawned async broker tasks propagate context with `tracing::Instrument`; Updater #11 master archive fetches enforce `S8` (`SsrfSafeResolver` dial-time pinning, `path.ancestors()` archive extraction check, `CircuitProbeGuard`).
- **Implementation Plans & Bead Tracking:** [Phase 1 — C01 Schema, Black-76, Dhan & Zerodha](../implementation_plan/phase1/P1_f4_f5_c01_brokers_and_black76.md) (`tf-p1-f4..f5`) | [Phase 2 — C01 Fyers MCX, C20 Chaos & UI2](../implementation_plan/phase2/P2_f7_f10_f11_brokers345_ui2_gates.md) (`tf-p2-f7`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)

#### Reconciled 3-Broker Wire Protocols (Authoritative Evidence)
Byte-exact wire layouts, endianness proofs, auth flows, Black-76 formulas, and SVI no-arbitrage proofs are defined in [C01 Wire Protocols, Auth Flows & Black-76 Math](subspecs/C01_broker_wire_protocols_and_black76_math.md):
1. **Dhan HQ v2 (`BrokerId=1`, F&O Lock):** Little-Endian binary — Full Mode `code=8` (`8 B` hdr + `154 B` = `162 B`) and 20-Depth Mode `code=41` Bid / `51` Ask (`12 B` hdr + `320 B` = `332 B`, O(1) top-5 slice -> L5).
2. **Zerodha Kite v3 (`BrokerId=2`, EQ Lock):** Big-Endian packed binary (`u16 BE` count + `u16 BE` len + `184 B` Full mode, `i32 BE` paise `* 100` -> `Price(i64)`).
3. **Fyers v3 (`BrokerId=3`, MCX Lock):** Big-Endian HSM v3 Data Socket (`dp` 5-level `'S'`/`'U'`) plus `prost 0.14.6` (`proto_gen/`) Protobuf TBT Socket (reusable buffer + 50-level ladder truncated to top-5 L5).

#### Automated External Data Source Updaters (Zero Babysitting)
Wired directly into [Async Eventing, Jobs & External Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) Section 4.3:
- **Updater #11 — 3 Broker Daily Instrument Masters (`08:30 IST`, `HARD_BLOCK` per broker):** Downloads `images.dhan.co`, `api.kite.trade/instruments`, and `public.fyers.in` through Envoy, archives raw payloads to [C13](C13_medallion_data_pipeline.md) Bronze before parsing, cross-checks `lot_size`/`tick_size_1e4`/`freeze_qty` against [C10](C10_bitemporal_market_rules_ledger.md), and atomically updates `instrument_master` & `broker_token_map`. One broker failure isolates only that broker `OFFLINE` (`DEGRADED_SUCCEEDED` on healthy peers).
- **Updater #12 — 3 Broker Daily Auth Sessions (`08:30–08:45 IST` + mid-morning Lane 1 recovery):** Executes OpenBao TOTP/OAuth through Envoy static IP (`24 h` TTL, purged `00:30 IST`), halting auto-retries immediately on HTTP `403`/CAPTCHA (`ADR-C01-03`) and delivering a `< 2 s` `P0` one-click OAuth link.
- **Updater #10 — Live India VIX Failover:** Consumes `NSE:INDIAVIX:EQ:PERP:0:EQ` across all active brokers; if all brokers drop VIX `> 5_000 ms`, computes 30-day ATM NIFTY IV via `tf-black76` tagged `BACKFILL_SYNTH = 3` so [C06](C06_market_regime_engine.md) never ingests `NaN`.

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Startup, Pre-Market Initialization & Steady-State Architecture
1. **Boot (`08:25 IST`):** `market-ingestor` verifies `PRE-C01-01..06` (OpenBao unsealed, NTP skew `< 250 ms`, Envoy static egress IP verified, C10 today's calendar loaded).
2. **Pre-Market Auth (`08:45 IST`):** Authenticates every enabled broker in parallel using OpenBao secrets and RFC 6238 TOTP (`< 3 s` boundary wait). Any CAPTCHA/OAuth failure fires `P0` immediately without blocking peer brokers.
3. **Master Sync (`08:48 IST`):** Downloads daily broker masters, validates `lot_size`/`tick_size`/`freeze_qty` against C10, atomically swaps `broker_token_map`, and shards Priority Tier 1 (dual-broker) and Tier 2 subscriptions across WS sockets.
4. **Steady-State Hot Path (`09:00–15:30 IST` NSE/BSE; `09:00–23:30/23:55 IST` MCX):** Zero-copy binary decoders write `TickL5` to lock-free SPSC rings -> Multi-broker aggregator deduplicates and filters outliers -> fans out to NATS `tf.ticks.l5.*`, Valkey `tf:l5:latest:*`, and External WS Proxy.

```mermaid
flowchart TB
  subgraph AUTH["Pre-Market Auth & Master Sync (08:30-08:55 IST)"]
    OB["OpenBao KV v2\n(secret/truefill/c01/brokers/*\n& sessions/*)"] --> AM["Auth Manager\n(RFC 6238 TOTP <3s Wait / OAuth)"]
    AM -->|"24h Session Tokens"| BR["3 Segment-Locked Brokers\n(Dhan F&O | Zerodha EQ | Fyers MCX)"]
    C10["C10 Rules Snapshot\n(Session & Lot Validation)"] --> IM["Daily Instrument Master Sync\n(Canonical InstrumentKey u64)"]
    BR --> IM
  end

  subgraph HOT["Live Multi-Broker L5 Hot Path (Zero-Alloc P-Core)"]
    BR -->|"Sharded Binary WS"| DEC["Zero-Copy Binary Decoders\n(Per-Broker Wire Format -> 256B TickL5)"]
    DEC --> AGG["Multi-Broker Aggregator\n(50ms Dedup + Fastest-Arrival +\n150bps Outlier Quarantine)"]
    AGG -->|"All-Broker Gap >= 5s"| B76["Black-76 + SVI Backfill Engine\n(Real Futures + Brownian Bridge)"]
    B76 -->|"Provenance = BACKFILL_SYNTH"| OUT["Consolidated TickL5 Stream"]
    AGG -->|"Provenance = LIVE_REAL"| OUT
    OUT --> NATS["NATS Core & JetStream\n(tf.ticks.l5.*)"]
    OUT --> VK["Valkey 8 Cache\n(tf:l5:latest:*)"]
    OUT --> WSP["External WS Proxy\n(Ref-Counted + Conflated)"]
  end

  subgraph RECON["SEBI Compliance & Continuous Safety"]
    ENV["Envoy Static Egress IP\n+ 20% Emergency OPS Reserve\n+ 18-char broker_tag + AlgoID"] <--> BR
    RC["20s REST Reconciler\n(9-Case Diff Taxonomy)"] <--> BR
    RC -->|"P0/P1 Drift Detected"| AL["C12 Alerting +\nC02/C19 Safety Notify"]
  end

  classDef auth fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef data fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef kern fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef synth fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef risk fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class OB,AM,IM auth
  class BR,DEC,NATS,VK,WSP data
  class AGG,OUT kern
  class B76 synth
  class ENV,RC,AL risk
  class C10 neutral
```

### 7.2 End-to-End Operational Sequence (Dual-Broker Tick, Outlier Quarantine & Gap Backfill)
```mermaid
sequenceDiagram
  autonumber
  participant B1 as Broker A (Dhan WS)
  participant B2 as Broker B (Zerodha WS)
  participant DEC as C01 Zero-Copy Decoders
  participant AGG as C01 Aggregator & Quarantine
  participant B76 as C01 Black-76 Backfill
  participant NATS as C13 NATS (tf.ticks.l5.*)
  participant C09 as C09 Kernel & C12 Alerts

  B1->>DEC: Binary Full-Depth Frame (162 B)
  DEC->>AGG: TickL5 (NIFTY 24500 CE, ltp=142.50, broker=Dhan)
  AGG->>AGG: Check dedup ring (miss) & peer median (ok)
  AGG->>NATS: Publish LIVE_REAL TickL5 (<20 us)
  NATS->>C09: Zero-backpressure delivery

  B2->>DEC: Binary Full-Depth Frame (184 B, 8 ms later)
  DEC->>AGG: TickL5 (NIFTY 24500 CE, ltp=142.50, broker=Zerodha)
  AGG->>AGG: Dedup key hit within 50ms bucket -> Drop duplicate

  B1->>DEC: Corrupt Spike Frame (ltp=198.00, +38% vs peer)
  DEC->>AGG: TickL5 (ltp=198.00)
  AGG->>AGG: Deviation 3800 bps > 150 bps -> Quarantine to Bronze
  AGG->>C09: Increment bad_ticks_1m (alert P1 if >5/min)

  Note over B1,B2: Both WS sockets stall >= 5000 ms during CONTINUOUS session
  AGG->>C09: Emit FeedStale (P0 Alert + C19 blocks new entries)
  B2->>DEC: Reconnected TickL5 (gap closed)
  AGG->>B76: Request gap bridge (real Futures ticks + boundary IVs)
  B76-->>NATS: Emit BACKFILL_SYNTH TickL5 (L5 synthesized, uncrossed)
```

### 7.3 Degraded Mode, Recovery & Graceful Shutdown Flows
- **Degraded Mode (1..N-1 Brokers Down):** Remaining healthy brokers immediately serve `LIVE_REAL` ticks with zero interruption; execution commands pinned to a down broker fail closed with `BrokerError::BrokerUnavailable` (never silently rerouted to an uncertified broker, honoring [C18](C18_lifecycle_broker_approval_gates.md)). Dead sockets reconnect via exponential backoff (`1 s -> 2 s -> 4 s -> 8 s -> 30 s max` plus `±20%` jitter).
- **All-Broker Stall Recovery:** Upon first peer reconnect, immediately run a REST reconciliation sweep (`FR-C01-09`), clear `FeedStale` only after `3` consecutive clean ticks arrive, and dispatch `BACKFILL_SYNTH` asynchronously to [C13](C13_medallion_data_pipeline.md) Silver without blocking live hot-path delivery.
- **Graceful Shutdown (`SIGTERM` / Market Close):**
  1. Wait for C10 `POST_CLOSE` (or operator shutdown signal).
  2. Reject new external WS proxy subscriptions; flush pending `reconciliation_diffs` and final `broker_health_events` to PostgreSQL.
  3. Send clean WS close frames (`1000 Normal Closure`) to all broker sockets and external clients.
  4. Zeroize all in-memory `SecretString` tokens and exit with code `0` within `5 s`.

### 7.4 Component Lifecycle State Machine & Transition Guard Table
```mermaid
stateDiagram-v2
  [*] --> Booting
  Booting --> Authenticating : Preconditions PRE-C01-01..06 PASS & C10 trading day
  Booting --> HaltedFailClosed : OpenBao or Egress IP check FAIL
  Authenticating --> SyncingMaster : At least 1 required broker authenticated
  Authenticating --> ManualAuthRequired : CAPTCHA or 2x auth failure (C12 P0)
  ManualAuthRequired --> SyncingMaster : Operator completes UI auth
  SyncingMaster --> Subscribing : Atomic token map built & C10 verified
  Subscribing --> Active : Tier-1 dual-broker sockets streaming L5
  Active --> Degraded : 1+ brokers dropped or stalled >= 5s
  Degraded --> Active : Dropped brokers reconnected & reconciled
  Degraded --> FeedStale : All subscribed brokers stalled >= 5s (C12 P0)
  FeedStale --> Backfilling : First broker recovers & streams 3 clean ticks
  Backfilling --> Active : Gap backfill dispatched & REST reconciled
  Active --> MarketClosed : C10 active segments enter POST_CLOSE
  MarketClosed --> [*]

  classDef init fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef done fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class Booting,Authenticating,SyncingMaster,Subscribing init
  class Active ok
  class Degraded,Backfilling,ManualAuthRequired warn
  class HaltedFailClosed,FeedStale err
  class MarketClosed done
```

| From State | To State | Exact Guard Condition | Deterministic Side Effects |
|---|---|---|---|
| `Booting` | `Authenticating` | `PRE-C01-01..04` pass AND C10 confirms non-holiday segment | Emit `C01_BOOT_OK`; start parallel OpenBao auth workers |
| `Booting` | `HaltedFailClosed` | OpenBao unreachable OR static egress IP mismatch | Fire C12 `P0`; block order dispatch; keep `/health` degraded |
| `Authenticating` | `ManualAuthRequired` | Auth returns CAPTCHA/403 OR `2` auto-retries fail | Stop retries immediately; publish UI OAuth URL via C12 `P0` |
| `SyncingMaster` | `Subscribing` | `broker_token_map` committed AND zero C10 lot-size conflicts | Publish `InstrumentRegistrySnapshot`; open sharded WS sockets |
| `Active` | `Degraded` | `>= 1` enabled broker disconnects or triggers `5_000 ms` watchdog | Route reads via surviving brokers; start jittered reconnect |
| `Degraded` | `FeedStale` | `0` healthy brokers feeding Tier-1 instruments for `>= 5_000 ms` | Fire C12 `P0`; notify C09/C19 to halt new live entries |
| `FeedStale` | `Backfilling` | Peer reconnects AND emits `3` valid non-outlier ticks | Trigger immediate REST reconciler + async Black-76 backfill |
| `Active` | `MarketClosed` | All subscribed C10 segments enter `POST_CLOSE` | Final EOD REST reconciliation; flush telemetry; zeroize tokens |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Exhaustive Edge-Case & Failure-Mode Matrix

| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C01-01` | **Broker inserts CAPTCHA / Turnstile on morning login** | HTTP `403`, challenge HTML marker, or `2` consecutive login rejections | Immediately halt automated retries (never solve/bypass CAPTCHA); mark account `ManualAuthRequired`; fire C12 `P0`. | Operator completes one-click UI login; peer brokers feed uninterrupted (`Owner: Operator`). |
| `EC-C01-02` | **RFC 6238 TOTP `:29`/`:59` window boundary rejection** | `30 - (utc_sec % 30) < 3` pre-check OR `INVALID_TOTP` error | Pre-wait `(rem + 1) s` before sending; if rejected anyway, wait for next 30s window and retry once. | Automatic within `4 s` (`Owner: C01 AuthManager`). |
| `EC-C01-03` | **Daily F&O broker token rotation (expired/new weekly strikes)** | Pre-market master checksum or `trading_date != today` | Rebuild `broker_token_map` in a single Postgres transaction before activating live WS shards. | Pre-market C11 DAG gate blocks trading until swap completes (`Owner: C01`). |
| `EC-C01-04` | **Broker WS hits max symbol cap (e.g., Fyers 200 L5)** | Pre-subscribe counter `>= floor(cap * 0.90)` | Open additional socket up to `ws_max_sockets`; spill Tier-B/read-only strikes to peer broker (`Dhan`/`Zerodha`) with spare quota; alert `P2` if global quota saturated. | Operator trims watchlist or adjusts Tier-A/B cap (`Owner: C01 / Operator`). |
| `EC-C01-05` | **Silent "zombie" WebSocket (TCP ESTABLISHED, zero ticks)** | Per-socket watchdog `now - last_frame_ts >= 5_000 ms` during C10 `CONTINUOUS` | Force TCP close, fail reads over to peer broker in `< 50 ms`, reconnect with exponential backoff + jitter. | Auto re-subscribe full shard + 3-tick health verification (`Owner: C01`). |
| `EC-C01-06` | **Single-broker bad tick spike or crossed book (`bid >= ask`)** | `|ltp - M_peer|/M_peer > 150 bps` OR `bid_px_0 >= ask_px_0` | Quarantine tick (do not publish to `tf.ticks.l5.*`), archive to Bronze, emit peer broker tick; fire `P1` if `> 5` bad ticks/min. | Auto-demote broker priority score for 15 min (`Owner: C01`). |
| `EC-C01-07` | **All brokers drop simultaneously during live trading** | Global Tier-1 silence `>= 5_000 ms` during C10 `CONTINUOUS` | Emit `FeedStale`, fire C12 `P0`, notify C09/C19 to block new entries (protecting naked short exposure). | Auto-reconcile + Black-76 `BACKFILL_SYNTH` once first broker recovers (`Owner: C01 / C19`). |
| `EC-C01-08` | **REST HTTP `429` rate limit burst during expiry order storm** | HTTP `429` status or local token bucket exhaustion | `OrderIntent::EmergencyFlatten` and C19 `tf-watchdog` `CANCEL_ALL` consume the reserved **`20%`** emergency OPS lane immediately; normal `P1`/`P2` queues wait for `Retry-After` (default `1_000 ms`). | Log rate-limit metric; throttle historical pulls automatically (`Owner: C01`). |
| `EC-C01-09` | **HTTP `502`/`504` timeout on `place_order` (ambiguous execution)** | Network timeout or `5xx` after request bytes left Envoy | **Never blind-retry** (prevents double fills); mark `AMBIGUOUS_ACK`, immediately query `order_book` matching the 18-char `broker_tag` (`1:1` with `client_order_id`). | Reconcile exact broker status within `2 s` or escalate `P0` (`Owner: C01 / C02`). |
| `EC-C01-10` | **Manual trade placed via broker mobile/web app** | `20 s` REST poll finds order/trade lacking valid 18-char `TF{L\|P\|B\|O}` `broker_tag` | Record `EXTERNAL_MANUAL_ORDER`, fire `P0` alert, optionally trip C19 broker-scope `HALT_NEW_ENTRIES`; **never silently overwrite C02**. | Operator reconciles in UI Action Center (`Owner: Operator / C19`). |
| `EC-C01-11` | **Broker auto-squares off MIS position at `15:15–15:20 IST`** | REST poll detects broker-originated closing order near C10 `MIS_CUTOFF` | Ingest fill cleanly as `BROKER_AUTO_SQOFF` into C09 & [C08](C08_decision_ledger_post_exit_rl.md) so PnL and positions match reality; fire `P1`. | C10 `15:10 IST` warning prevents recurrence (`Owner: C01 / C10`). |
| `EC-C01-12` | **Host NTP clock skew (`recv_ts_ns < exchange_ts_ns` or drift `> 250 ms`)** | NTP probe drift `> 250 ms` OR negative latency across `>= 10` ticks | Sequence internally via monotonic clock; set `FLAG_CLOCK_SKEW`; fire `P1` C12 alert. | Host `chronyd` resyncs clock; alert clears below `100 ms` (`Owner: Infra / C01`). |
| `EC-C01-13` | **Envoy static egress IP changes unexpectedly (ISP/VPS failover)** | `300 s` egress IP check `resolved_ip != static_egress_ip` | Hard-block all live order placement (`EGRESS_IP_MISMATCH`); keep read-only feeds running; fire `P0` alert. | Operator verifies static egress route or updates SEBI whitelist (`Owner: Operator`). |
| `EC-C01-14` | **Far-OTM option missing from REST 1m historical candles during backfill** | Empty or HTTP `404` candle response for gap window | Calibrate SVI smile across peer liquid strikes, evaluate $w(k)$ at target strike, price via Black-76 from real Futures, stamp `BACKFILL_SYNTH`. | Logged in [C13](C13_medallion_data_pipeline.md) quality report (`Owner: C01 / C13`). |
| `EC-C01-15` | **Broker sends L1-only packet for an illiquid stock option** | `bids[1..4]` and `asks[1..4]` are all zero in binary packet | Keep `bids[1..4] = 0`, set `FLAG_PARTIAL_DEPTH` (`0x0004`), never fabricate levels inside `LIVE_REAL`; prefer peer broker with L5. | Automatic peer selection (`Owner: C01`). |
| `EC-C01-16` | **External WS proxy client stalls (slow Python notebook)** | Per-client outbound channel hits `1_024` frame limit | Drop oldest queued frame for that single client only; increment `tf_c01_ws_proxy_drops_total`; zero backpressure to C09 or other clients. | Client adjusts `conflate_ms` higher or reconnects (`Owner: C01`). |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped Concurrency & Race Conditions ([Concurrency & Continuity Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Failure Scenario in C01 | Exact Protection & Recovery Contract | Verification Proof |
|---|---|---|---|
| **`RACE-01`** | Broker HTTP `place_order` timeout (`504`/TCP reset) after broker accepted | Persist `client_order_id` + 18-char `broker_tag` before wire send; **0 blind retries**; lock in `OrderState::Ambiguous` and poll `order_book()` + `trade_book()` every `1_500 ms` (`3` clean absent confirms required before release). | [C20 Drill 04](C20_chaos_verification_harness.md) |
| **`RACE-02`** | Duplicate & out-of-order WS + `20 s` REST reconciler fills | Idempotent deduplication on `UNIQUE (mode, broker_account_id, broker_fill_id)` paired with C02 monotonic 11-state FSM (`0` double-booked positions). | [C20 Drill 03](C20_chaos_verification_harness.md) |
| **`RACE-03`** | Cancel-before-net race in C02 SEBI STP virtual netting | C01 delivers authoritative broker `CancelAck` / `ModifyAck` confirming freed qty `q_freed` before C02 commits internal virtual netting. | C02 STP `proptest` |
| **`RACE-05` & `RACE-06`** | C19 `FLATTEN_ALL` racing with in-flight wire order or manual broker mobile-app close | Phase 2 executes `CANCEL_ALL` via reserved `20%` emergency OPS bucket; Phase 3 polls fresh live broker `positions()` via C01 REST skipping `net_qty == 0` legs (`0` accidental reverse positions). | [C20 Drill 02](C20_chaos_verification_harness.md) |
| **`RACE-07`** | `tf-trading-engine` hangs (`SIGSTOP`/deadlock) vs `tf-watchdog` | Standalone `tf-watchdog` reads OpenBao read-only `secret/truefill/c01/sessions/{id}` and calls direct C01 REST `CANCEL_ALL` via Envoy (`< 5 s` cancel SLA). | [C20 Drill 06](C20_chaos_verification_harness.md) |
| **`RACE-17`** | `kill -9` mid-`TFWL` binary WAL frame write | On reboot, C09 runs mandatory C01 REST `order_book` + `trade_book` + `positions` reconciliation after EOF CRC32C truncation; any orphan or qty drift halts in `HaltedMismatch` + C12 `P0`. | [C20 Drill 06](C20_chaos_verification_harness.md) |
| **`RACE-19`** | Accidental concurrent second-host boot attempt with live `host_session_locks` | Boot pre-flight (`PRE-C01-07`) checks `host_session_locks` in PG17; conflicting non-expired lock blocks live WS/order sockets and fires C12 `P0` `STALE_HOST_SESSION_LOCK`. | [C20 Drill 13](C20_chaos_verification_harness.md) |
| **`RACE-20`** | C22 screener universe refresh attempts to demote/unsubscribe a pinned position, cert, or shadow instrument | Aggregator enforces `ARCH-13` hard-pin set before applying `ActiveUniverseSnapshot` diff (`0` unsubscribed live/cert/shadow legs). | [C20 Drill 14](C20_chaos_verification_harness.md) |
| **`RACE-23`** | Out-of-order / stale tick regression during `< 50 ms` `EXEC_HOT` ↔ `QUORUM_PEER` failover | Monotonic `(exchange_ts_ns, monotonic_lane_epoch, seq_no)` watermark strictly drops lagging peer/late primary packets and records switchover in `ws_lane_failover_events` (`30 s` hysteresis on failback). | [C20 Drill 17](C20_chaos_verification_harness.md) & [SUB-C01-LANES-STORAGE-V2](subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md) |

#### Operational Continuity Verification Checks
- **Cold Boot & Partial-Broker Degraded Start:** Verifies `PRE-C01-01..08` (OpenBao unsealed, NTP `<= ±250 ms`, Envoy static egress IP match, C10 today's calendar, `host_session_locks`, live `LiveBrokerAccountState`); under [C20 Drill 11](C20_chaos_verification_harness.md), `1/3` failed broker stays isolated `OFFLINE` (`0` leaked orders) while `2/3` healthy brokers trade and mid-morning C11 Lane 1 re-auth promotes the recovered broker `ONLINE` with zero engine restart.
- **Broker Outage & All-3-Broker Blackout:** Single-broker WS drop fails over in `< 50 ms`; all-3-broker silence `>= 5_000 ms` emits `FeedStale` (`P0`) and `> 15 s` blackout trips C19 locally (`0` orders placed during blackout, `BACKFILL_SYNTH` on recovery per [C20 Drill 08](C20_chaos_verification_harness.md)).
- **Day-Rollover Hygiene:** Clean post-close WS `1000` close, final EOD recon, `ZeroizeOnDrop` memory scrub, and automatic `00:30 IST` OpenBao session token purge.

#### Quantitative Performance & Data-Integrity Bounds ([Performance & Integrity Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **Expiry-Day Burst & Ring Headroom:** Peak `250,000 ticks/s × 256 B = 64.0 MB/s` (`61.04 MiB/s`, `< 0.032%` Apple Silicon memory bandwidth); `C09 inbound_events` (`65,536 × 256 B = 16.0 MiB`) absorbs `262.14 ms` stall with `0` drops; `C13 bronze_ring` (`131,072 × 256 B = 32.0 MiB`) absorbs `524.29 ms` stall before `80%` spill WAL.
- **Hot-Path Latency & Memory Ceiling:** Decode + normalize + 50 ms dedup `< 20 µs` p99 (`~4 µs` p50), `0` heap allocs (`dhat`-gated), Core NATS fan-out `< 1 ms`, `SpscRing128` handoff `< 1 µs`; resident `tf-market-ingestor` RAM `~512 MB` pinned on P-core (`QOS_CLASS_USER_INTERACTIVE = 0x21`).
- **Conservation Laws 1, 2 & 3:** NTP warning at `±5 ms` (`tf_c01_ntp_offset_ms`) and hard `CLOCK_MONOTONIC` + `FLAG_CLOCK_SKEW` fallback at `±250 ms`; `DQ-01..06` quarantine (`|ltp - M_peer| / M_peer > 150 bps` or crossed book); strict provenance precedence `LIVE_REAL (1) > HIST_REAL (2) > BACKFILL_SYNTH (3) > FULL_SYNTH (4)`; Black-76 put-call parity `<= 1 tick` (`₹0.05 = 500`), Gatheral SVI `g(k) >= 0`, calendar monotonicity, and Metal `f32` vs CPU `f64` parity `<= 1e-5` (`>= 100M` prices/sec).

---

## 9. ADRs & RFCs

### `ADR-C01-01` — Fixed-Point `Price(i64)` (`1e-4`) and 128-Byte Aligned 256-Byte `TickL5`
- **Context:** Indian equities and F&O trade on `₹0.05` ticks (and MCX commodities vary down to `₹0.01` / `₹0.05`). IEEE-754 `f64` introduces rounding drift in spreads, deduplication hashes, and PnL sums. Additionally, Apple Silicon M-series chips use **128-byte L1/L2 cache lines** (unlike x86's 64-byte lines); unaligned structs cause false sharing across P-core SPSC ring buffers.
- **Decision:** Represent all prices as `Price(i64)` scaled by `10_000` (`₹0.05 = 500`), ledger sums as `Paise(i64)` (`₹1.00 = 100`), and lay out `TickL5` as `#[repr(C, align(128))]` totaling exactly `256` bytes (two full cache lines).
- **Alternatives Considered:** (1) `f64` prices — rejected due to binary float inaccuracy and unstable dedup hashing; (2) `rust_decimal` (16 bytes/price) — rejected because it inflates `TickL5` past `400` bytes and disables single-cycle integer SIMD; (3) `align(64)` — rejected due to Apple Silicon cache-line false sharing.
- **Quantified Consequences:** Exact integer equality/hashing (`0` rounding errors), `0` heap allocations per tick, `< 20 µs` p99 decode+agg latency, and clean `256 B` stride across SPSC rings and Arrow batch builders.
- **Reversibility:** Low (foundational wire/storage contract shared with C02, C09, C13, C15); requires versioned migration if ever changed.

### `ADR-C01-02` — Multi-Broker Live Aggregation Before Black-76 Synthetic Backfill
- **Context:** Single retail Indian broker WebSockets routinely drop bursts on NIFTY weekly expiry days. Filling gaps with independent random Brownian bridges across option strikes breaks put-call parity and creates illusory arbitrage signals in backtests.
- **Decision:** Simultaneously connect to multiple brokers for Tier-1 instruments first; trigger `BACKFILL_SYNTH` only when *all* subscribed brokers miss `>= 5_000 ms`, deriving option mids from real Futures ticks via Black-76 + SVI and permanently stamping `Provenance`.
- **Alternatives Considered:** (1) Single primary broker with REST-only backfill — rejected because REST 1m candles lack L5 depth and omit illiquid strikes; (2) Independent strike-by-strike Brownian bridge — rejected because it violates put-call parity and monotonicity across strikes.
- **Quantified Consequences:** Raises real-tick completeness from `~97.5%` (single broker) to `>= 99.90%` (dual broker); synthetic gaps remain arbitrage-free within `1 tick` (`₹0.05`) and are transparently filterable via `provenance`.
- **Reversibility:** High — backfill engine is modular behind `BackfillStrategy` trait.

### `ADR-C01-03` — OpenBao Secrets + Strict Anti-CAPTCHA Manual Fallback
- **Context:** Daily SEBI 2FA requires automated TOTP/OAuth at `08:45 IST`, yet storing MPINs or TOTP seeds in `.env` files risks credential theft, and attempting to defeat broker CAPTCHAs violates security policy and causes account lockouts.
- **Decision:** Store all broker credentials exclusively in OpenBao (`secret/truefill/c01/brokers/{broker_account_id}`) and daily sessions in `secret/truefill/c01/sessions/{broker_account_id}` (KV v2 API `secret/data/truefill/c01/...`, read-only to C19 `tf-watchdog` for emergency `CANCEL_ALL`), wrap runtime secrets in `ZeroizeOnDrop` `SecretString`, apply `< 3 s` RFC 6238 boundary waiting, and immediately halt retries upon CAPTCHA/403 in favor of a C12 `P0` manual UI login flow.
- **Alternatives Considered:** (1) Encrypted local TOML file — rejected (weak auditability and key rotation); (2) Headless browser scraping for OAuth/CAPTCHA — rejected (brittle, violates anti-bot rules, risks SEBI/broker ban).
- **Quantified Consequences:** Zero plaintext secrets on disk or in Valkey/logs; deterministic `< 5 s` operator notification whenever a broker modifies its login UI.
- **Reversibility:** Medium — swapping secret stores only touches `crates/tf-brokers/src/auth.rs`.

### `ADR-C01-04` — Three Segment-Locked Brokers (`Dhan=F&O`, `Zerodha=EQ`, `Fyers=MCX`) — Removing Redundant AngelOne & Upstox
- **Context:** Maintaining five concurrent retail broker adapters (`Dhan`, `Zerodha`, `AngelOne`, `Fyers`, `Upstox`) imposed redundant daily SEBI 2FA/TOTP auth failures, extra instrument-master sync pipelines, `2` additional `112 KiB` `zstd` Bronze dicts, and unnecessary surface area in Envoy allowlists and Protobuf codegen without adding unique asset-class execution capability or deeper historical coverage.
- **Decision:** Prune **`AngelOne`** and **`Upstox`** from all active adapter code, feature flags (`broker-{dhan,zerodha,fyers}` only), capability tables, auth flows, wire protocols, health checks, and `zstd` Bronze dicts (`3 × 112 KiB`). Lock execution strictly to three best-in-class segment specialists *(historical v1 default `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`, superseded by `ADR-C16-05` Top-20 conviction intraday MIS per broker, `<= 52` active live symbols total)*:
  1. **`Dhan = 1` → `NSE/BSE Equity & Index F&O (NFO/BFO)`:** 5-yr 1m expired rolling options (`/v2/charts/rollingoption` `ATM ± 10`), `25,000` L5 tokens, `25/s` order RPS, `₹20`/order, native hedge-basket margin.
  2. **`Zerodha = 2` → `NSE/BSE Cash Equities (EQ)`:** `₹0` Delivery brokerage, `0.03%`/`₹20` MIS, Kite v3 `9,000` L5 tokens, cleanest demat/CDSL holdings & Tax P&L.
  3. **`Fyers = 3` → `MCX Commodities (COM)`:** MCX expired/continuous F&O 1m Oct 2018+ (`cont_flag=1`/`oi_flag=1`), `10/s` historical RPS, `₹20`/order, HSM v3 + Protobuf TBT top-5 L5.
  Maintain **read-only live L5 WebSocket cross-subscription quorum** (`Dhan + Zerodha` on EQ/NFO, `Fyers + Dhan` on MCX) for `< 50 ms` failover and `>= 99.90%` real-tick completeness (`Sim = 255` unchanged).
- **Alternatives Considered:** (1) Retaining all 5 brokers for theoretical order-routing optionality — rejected due to `67%` higher daily auth/CAPTCHA babysitting overhead and zero unique segment/history advantage over `Dhan + Zerodha + Fyers`; (2) Single all-in-one broker — rejected because it eliminates read-only L5 feed quorum and forfeits Zerodha `₹0` EQ delivery and Fyers Oct-2018+ MCX continuous history.
- **Quantified Consequences:** Zero loss in data quality, failover SLA (`< 50 ms`), or historical depth (`5 yr` expired options + Oct-2018+ MCX continuous + cleanest EQ tax ledger); `40%` fewer daily auth failure surfaces, `40%` fewer `zstd` Bronze dicts (`5 → 3 × 112 KiB`), and simpler single-operator runbook (`<= 15 min/day`).
- **Reversibility:** High — `BrokerId` reserves `4..254`; any future broker re-enters cleanly as an additive `crates/tf-brokers/src/adapters/<name>.rs` module behind its own `broker-<name>` Cargo feature flag.

### `RFC-C01-01` — Dynamic Latency-Ranked Broker Priority for Market Data & Certified Execution
- **Open Parameters:** Rolling window length `W` (candidate: `60 s` vs `300 s`), health score weights `(w_feed_p95 = 0.40, w_rtt_p95 = 0.30, w_bad_ticks = 0.20, w_disconnects = 0.10)`, minimum score lead `delta_H = 10.0` before shifting default read broker, and hysteresis cooldown `300 s`.
- **Experimental Protocol:** Run in shadow-logging mode across 30 live trading days comparing actual fastest-arrival win rate against dynamically ranked primary broker while restricting any future order-routing hints strictly to `(Strategy x Broker)` pairs holding valid [C18](C18_lifecycle_broker_approval_gates.md) Promotion Certificates.
- **Graduation Criteria:** Reduces median tick arrival latency by `>= 15%` with `<= 2` broker switches per trading day and zero C18 certificate violations across 30 consecutive market days.

### `RFC-C01-02` — Binary WebSocket Proxy Compression (`zstd` Streaming Frame Mode)
- **Open Parameters:** Frame batch size (`16` vs `64` `TickL5` structs = `4 KiB` vs `16 KiB`), dictionary training cadence, and remote WAN/VPN bandwidth threshold (`< 5 Mbps`).
- **Experimental Protocol:** Benchmark CPU overhead vs bandwidth savings for remote WAN/VPN PWA clients subscribing to `500` active option contracts at peak expiry rate (`5_000` conflated ticks/sec).
- **Graduation Criteria:** Achieves `>= 3.0x` wire bandwidth reduction while keeping proxy encode latency `< 200 µs` p99 on `api-gateway`.

### `ADR-C01-05` — 4 Segregated Broker Lanes (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`) & Plan-Tier Auto-Allocation
- **Context:** Mixing live active-underlying ticks and private order callbacks with bulk Tier-A/B option-chain archival and REST historical backfills on shared sockets causes head-of-line blocking during expiry spikes, and FYERS enforces strict plan-tiered symbol caps (`Standard: 100` vs `Prime: 5,000`).
- **Decision:** Segregate all broker traffic across 4 dedicated lanes (`EXEC_HOT` zero-drop P-core + FYERS General WS private orders, `QUORUM_PEER` `< 50 ms` read-only failover with `RACE-23` monotonic watermark, `ARCHIVE_BULK` sheds-first incl. Dhan 20-Depth top-5 extraction, and `HIST_BACKFILL` rate-budgeted REST pausing automatically during reconnect storms), persisting assignments and failovers in `ws_lane_assignments` and `ws_lane_failover_events` (`m0023`).
- **Alternatives Considered:** Shared multi-purpose broker WebSocket per account (rejected: bulk option-chain bursts stall stop-loss ticks and order callbacks).
- **Quantified Consequences:** Zero head-of-line interference on `EXEC_HOT`, strict compliance with verified Zerodha/Dhan/FYERS limits, and automatic FYERS `STANDARD`/`PRIME` allocation.
- **Reversibility:** High — lane routing lives inside `crates/tf-brokers/src/l5_agg.rs`.

### `RFC-C01-03` — Dynamic `EXEC_HOT` Reconnect-Storm Cooldown & `QUORUM_PEER` Failback Hysteresis
- **Open Parameters:** Reconnect-storm threshold (`>= 2` reconnects in `60 s`), `QUORUM_PEER` silence trigger (`500 ms`), failback consecutive clean ticks (`3`), and failback hysteresis cooldown (`30 s`).
- **Experimental Protocol:** Validate under simulated expiry-day packet-loss bursts (`C20 Drill D17`) verifying zero stale ticks bypass `RACE-23` watermark and `HIST_BACKFILL` resumes cleanly once `EXEC_HOT` stays stable for `60 s`.
- **Graduation Criteria:** `< 50 ms` failover p99, `0` stale ticks accepted, and `<= 2` lane switches per session under transient jitter.

---

## 10. Verification & Acceptance Criteria

### 10.0 Approved Paper UI References (Home & Option Chain Views)
| Screen | Preview |
|---|---|
| `01-1` Home — Live Money | ![01-1 Home Live Money](../design/paper/screens/01-home/01-1-home-full-page-live-money.png) |
| `01-2` Home — Degraded & Warnings | ![01-2 Home Degraded](../design/paper/screens/01-home/01-2-home-edge-cases-warnings-degraded.png) |
| `01-3` Home — Empty / First-Time / Skeleton / Error | ![01-3 Home Empty](../design/paper/screens/01-home/01-3-home-empty-first-time-skeleton-error.png) |
| `01-4` Home — Popups / Drawers / Interactions | ![01-4 Home Drawers](../design/paper/screens/01-home/01-4-home-popups-drawers-collapsed-interactions.png) |
| `02-1` Option Chain — NIFTY Live | ![02-1 Option Chain Live](../design/paper/screens/02-option-chain/02-1-option-chain-full-page-nifty-live.png) |
| `02-2` Option Chain — Degraded & Warnings | ![02-2 Option Chain Degraded](../design/paper/screens/02-option-chain/02-2-option-chain-edge-cases-warnings-degraded.png) |
| `02-3` Option Chain — Empty / Skeleton / Error | ![02-3 Option Chain Empty](../design/paper/screens/02-option-chain/02-3-option-chain-empty-first-time-skeleton-error.png) |
| `02-4` Option Chain — Popups / Drawers / Interactions | ![02-4 Option Chain Drawers](../design/paper/screens/02-option-chain/02-4-option-chain-popups-drawers-collapsed-interactions.png) |

### 10.1 Unit & Property Tests
- [ ] Static compile-time assertions verify `size_of::<TickL5>() == 256`, `align_of::<TickL5>() == 128`, and `size_of::<DepthLevel>() == 16`.
- [ ] Property test (`proptest`, `10_000` random `(F, K, T, r, sigma)` tuples) proves Black-76 satisfies put-call parity $|(C - P) - e^{-rT}(F - K)| \le 10^{-8}$ INR and quantized ticks satisfy parity within `1 tick` (`₹0.05 = 500`).
- [ ] Property test (`10_000` random cases) proves Hybrid Newton-Raphson + Brent IV solver recovers input $\sigma$ within `1e-6` across moneyness $k \in [-0.40, +0.40]$ and $T \in [1\text{ min}, 1\text{ yr}]$ with zero `NaN`s.
- [ ] Property test proves `L5` synthetic book generator ALWAYS satisfies `bid_px_0 < ask_px_0`, strictly descending bids, strictly ascending asks, and lot-size-multiple quantities.
- [ ] RFC 6238 TOTP test vector suite (RFC 6238 Appendix B) passes 100%, and mock clock test verifies `< 3 s` boundary sleep behavior.
- [ ] Counting-allocator test confirms `0` heap allocations during `100_000` consecutive `TickL5` decode + dedup + aggregate iterations.

### 10.2 Integration & Contract Tests
- [ ] Recorded binary WS & REST contract fixtures pass 100% for all 3 live brokers (`Dhan`, `Zerodha`, `Fyers`).
- [ ] `LiveBrokerAccountState` tests verify boot fetch, `15 s` background poll, synchronous `<= 5 s` pre-order refresh, and `> 30 s` `BlockReason::StaleBrokerCapital` fail-closed block (`STALE_BROKER_CAPITAL` `P0`) while allowing `RiskReducing`/`EmergencyFlatten`.
- [ ] Segment-lock and Top-20 conviction intraday MIS cap tests (`<= 52` active live symbols under `ADR-C16-05`, plus optional legacy `= 1` lock mode emitting `BROKER_SINGLE_SYMBOL_LOCK_BLOCK` `P2`) reject cross-segment commands and excess slots.
- [ ] OpenBao integration test confirms secret retrieval, `ZeroizeOnDrop` memory wipe, and `0` leaked secret substrings across `tracing` logs, Prometheus metrics, Valkey keys, and HTTP error responses.
- [ ] External WS Proxy test verifies `0 -> 1` upstream subscribe, shared multi-client ref-counting, `30 s` unsubscribe grace delay, and `500`-symbol per-client rejection (`LIMIT_EXCEEDED`).
- [ ] Reconciler integration test exercises all 9 `ReconciliationDiffKind` cases against a mock broker server and verifies PostgreSQL persistence plus exact C12 severities (`P0`/`P1`/`P2`).

### 10.3 Performance Benchmarks
- [ ] Criterion benchmark proves `TickL5` binary decode + normalize + 50ms dedup runs `< 20 µs` p99 (`< 5 µs` p50).
- [ ] Replay load test sustains `>= 250_000` `TickL5`/sec burst across 3 simulated broker sockets with `< 1 ms` end-to-end fan-out to NATS Core.
- [ ] Criterion benchmark proves Black-76 price + 5 Greeks executes in `< 60 ns`/contract on Apple Silicon P-core and `< 5 ns`/contract batched on Metal ([C15](C15_apple_silicon_compute_engine.md)).

### 10.4 Chaos & Failure Drills ([C20](C20_chaos_verification_harness.md))
- [ ] **Zombie WS Blackhole Drill:** Drop all packets on Broker A while keeping TCP open -> watchdog detects in `5_000 ms`, peer Broker B covers live stream in `< 50 ms`, Broker A reconnects and re-subscribes cleanly.
- [ ] **CAPTCHA Injection Drill:** Inject Cloudflare challenge HTML on Broker B morning login -> retries halt immediately after 1st challenge, `P0` C12 alert delivered in `< 5 s`, Broker A proceeds to `Active`.
- [ ] **HTTP `504` Ambiguous Order Drill:** Drop response after mock broker accepts order -> C01 never sends duplicate order, reconciles `client_order_id` via `order_book` within `2 s`.
- [ ] **5-Day Live Paper Soak:** 5 consecutive NSE + MCX sessions run with `>= 99.90%` real-tick completeness and `0` unresolved reconciliation diffs.

### 10.5 Component Definition of Done (DoD)
Aligned with the universal 8-gate contract in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md):
1. **Gate 1 — Spec Parity:** 256B `align(128)` `TickL5` offsets (`0..255`), `BrokerCapabilities`, 22-char <-> 18-char `broker_tag` codec, `m0008` 5-table schema, `tf.ticks.l5.*`/`tf.broker.*`, `tf:l5:*`/`tf:broker:*`, and `secret/truefill/c01/*` match C01 and [C01 Sub-Spec](subspecs/C01_broker_wire_protocols_and_black76_math.md) 1:1.
2. **Gate 2 — Code Hygiene:** `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; all credentials wrapped in `SecretString`; structured `tracing` spans carry `client_order_id`, `broker_tag`, and `mode`.
3. **Gate 3 — Static, Arch & Supply-Chain:** `make check` (`clippy -D warnings`), `make arch` (`ARCH-02`, `ARCH-04`, `ARCH-05`, `ARCH-10`, `ARCH-12`, `rule_tf_core_zero_io`), and `make deny` (`cargo deny check`, zero `openssl-sys`, 100% OSS) pass on both native `aarch64-apple-darwin` and Linux Docker CI.
4. **Gate 4 — Unit, Property & Math Proofs:** `make verify` passes RFC 6238 TOTP vectors, 3-broker golden packet captures (Dhan 20-depth, Zerodha BE Full, Fyers TBT), `LiveBrokerAccountState` `30 s` fail-closed checks, and `10,000`-tuple `proptest` Black-76/IV/SVI/L5 suites.
5. **Gate 5 — Real-Infra Integration & Migrations:** `make check-migrations` passes `m0008` `up -> down -> up` round-trip against PostgreSQL 17; OpenBao KV v2, Envoy `403` egress allowlist test, 9-variant reconciler, and WS proxy ref-counting tests pass.
6. **Gate 6 — Benchmarks & Zero-Alloc Gates:** `criterion 0.8` (`RUSTFLAGS="-C target-cpu=native"`) confirms `< 20 µs` p99 decode+dedup, `< 60 ns` CPU Black-76, `250k/s` burst throughput; `dhat` proves `0` heap allocs per `TickL5`.
7. **Gate 7 — OpenAPI Contracts & Docs:** `make contracts` (`scripts/dump-and-diff-openapi.sh` + `tf-api-gateway --dump-openapi`) produces `0` diff across `/api/v1/brokers/*`, `/api/v1/instruments/chain`, and `/ws/v1/market-data`; zero broken relative links.
8. **Gate 8 — Solo-Ops Runbook, Metrics & Chaos Drills:** `tf_c01_*` Prometheus metrics and C12 `P0`–`P2` alerts wired; C20 Drills `01`, `02`, `03`, `04`, `06`, `08`, and `11` pass; solo runbook covers manual OAuth deep-link recovery and egress-IP remediation.

---

## 11. Traversal

- **Next:** [C02 — TrueFill OMS & L5 Simulator](C02_oms_l5_simulator.md)
- **Deep Sub-Spec:** [C01 Wire Protocols, Auth Flows & Black-76 Math](subspecs/C01_broker_wire_protocols_and_black76_math.md) | [C01/C13 Segregated WS Lanes & Storage v2](subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md)
- **Implementation Plans & Beads:** [P1 — C01 Schema, Black-76, Dhan & Zerodha](../implementation_plan/phase1/P1_f4_f5_c01_brokers_and_black76.md) (`tf-p1-f4..f5`) | [P2 — C01 Fyers MCX, C20 Chaos & UI2](../implementation_plan/phase2/P2_f7_f10_f11_brokers345_ui2_gates.md) (`tf-p2-f7`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Async Events & Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [API & Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md) | [Coding & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Perf & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Connected Components:** [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C13 Lakehouse](C13_medallion_data_pipeline.md) | [C15 Apple Silicon](C15_apple_silicon_compute_engine.md) | [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](C19_failsafe_kill_switch.md) | [C20 Chaos](C20_chaos_verification_harness.md) | [C22 Screener](C22_autonomous_instrument_screener.md) | [UI Cockpit](UI_operator_command_center.md)

---

## Paper UI Permutation Design Captures

### 02.5 · Option Chain — Expiry Day Mode (+2% Short ELM & Spread Relief Off)

![02.5 · Option Chain — Expiry Day Mode (+2% Short ELM & Spread Relief Off)](../design/paper/screens/02-option-chain/02-5-option-chain-expiry-day-elm.png)

### 02.6 · Option Chain — MCX Commodities (CRUDEOILM / GOLDM via Fyers MIS)

![02.6 · Option Chain — MCX Commodities (CRUDEOILM / GOLDM via Fyers MIS)](../design/paper/screens/02-option-chain/02-6-option-chain-mcx-commodities.png)
