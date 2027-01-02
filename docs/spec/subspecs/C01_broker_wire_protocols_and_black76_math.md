# C01 Sub-Spec — Broker Wire Protocols, Auth Flows & Black-76 Math

[Home](../../README.md) | [Parent Spec](../components/C01_broker_gateway_market_data.md) | [Architecture](../../ARCHITECTURE.md) | [Glossary](../../GLOSSARY.md)

| Metadata | Value |
|---|---|
| **Parent Component** | [C01 — Broker Gateway, Auth & Consolidated L5 Market Data](../components/C01_broker_gateway_market_data.md) |
| **Implementation Plans & Beads** | [P1 — C01 Schema, Black-76, Dhan & Zerodha](../../implementation_plan/phase1/P1_f4_f5_c01_brokers_and_black76.md) (`tf-p1-f4..f5`) \| [P2 — C01 Fyers MCX, C20 Chaos & UI2](../../implementation_plan/phase2/P2_f7_f10_f11_brokers345_ui2_gates.md) (`tf-p2-f7`) \| [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Scope** | Byte-level 3-broker WS decoders (`Dhan=F&O`, `Zerodha=EQ`, `Fyers=MCX`), `TickL5` memory layout, `LiveBrokerAccountState` protocol, RFC 6238 TOTP & OAuth recovery, Black-76 + hybrid IV solver, SVI no-arbitrage & `BACKFILL_SYNTH` |
| **Target Crates** | `crates/tf-core`, `crates/tf-black76`, `crates/tf-brokers` (single canonical broker crate with internal modules `src/adapters/{dhan,zerodha,fyers}.rs` & `proto/`; 1 of `22` total `crates/tf-*` workspace crates alongside `crates/tf-screener` & `crates/tf-analytics`) |
| **North Star** | Zero-allocation multi-broker real L5 feeds and arbitrage-free synthetic backfills powering consistent net profitability in Indian markets |

---

## 1. Zero-Allocation `TickL5` Memory Layout & Broker Wire Decoders

### 1.1 Exact 256-Byte `#[repr(C, align(128))] TickL5` Byte-Offset Map
Apple Silicon M-series P-cores use `128`-byte L1/L2 cache lines. Aligning `TickL5` to `128` bytes and packing it to exactly `256` bytes (`2` cache lines) eliminates false sharing across lock-free `SpscRing128<TickL5>` slots ([C15](../components/C15_apple_silicon_compute_engine.md)) and guarantees `0` heap allocations on the hot path (`NFR-C01-03`).

| Byte Range | Size | Rust Field | Type | Unit / Encoding Invariant |
|---|---|---|---|---|
| `0..8` | `8 B` | `instrument_key` | `u64` | `Blake3("TF_INST_V1\0" \|\| canonical_id)[0..8]` Little-Endian |
| `8..16` | `8 B` | `exchange_ts_ns` | `i64` | Exchange event UTC nanoseconds (`0` triggers fallback to `recv_ts_ns`) |
| `16..24` | `8 B` | `recv_ts_ns` | `i64` | Host monotonic-anchored UTC nanoseconds captured on socket read |
| `24..32` | `8 B` | `agg_out_ts_ns` | `i64` | Aggregator emission UTC nanoseconds (`agg_out_ts_ns >= recv_ts_ns`) |
| `32..40` | `8 B` | `ltp` | `i64` | Fixed-point `Price(i64)` (`₹1.00 = 10_000`, `₹0.05 = 500`, strictly `> 0`) |
| `40..48` | `8 B` | `atp` | `i64` | Average Traded Price in `1e-4` INR (`0` if exchange omits ATP) |
| `48..56` | `8 B` | `volume` | `u64` | Session cumulative traded volume (monotone non-decreasing per session) |
| `56..64` | `8 B` | `oi` | `u64` | Open Interest in units (`0` for `EQ` cash segment) |
| `64..68` | `4 B` | `ltq` | `u32` | Last Traded Quantity in units |
| `68..72` | `4 B` | `total_buy_qty` | `u32` | Exchange-reported total buy book depth |
| `72..76` | `4 B` | `total_sell_qty` | `u32` | Exchange-reported total sell book depth |
| `76..78` | `2 B` | `flags` | `u16` | Bitmask: `0x0001` CROSSED, `0x0002` OUTLIER, `0x0004` PARTIAL_L5, `0x0008` CLOCK_SKEW, `0x0010` PRE_OPEN, `0x0020` `FLAG_SUBTICK_EXACT` (reserved for lossless `CompactL5Codec` v2 Parquet round-trip; keeps in-memory `TickL5` `256 B align(128)` untouched) |
| `78..79` | `1 B` | `broker_id` | `BrokerId` (`u8`) | `Dhan=1` (F&O), `Zerodha=2` (EQ), `Fyers=3` (MCX), `Sim=255` |
| `79..80` | `1 B` | `provenance` | `Provenance` (`u8`) | `LIVE_REAL=1`, `HIST_REAL=2`, `BACKFILL_SYNTH=3`, `FULL_SYNTH=4` |
| `80..88` | `8 B` | `seq_no` | `u64` | Monotonic per-instrument aggregator sequence counter |
| `88..96` | `8 B` | `_reserved` | `[u8; 8]` | Strictly zeroed bytes reserved for future v2 wire flags |
| `96..176` | `80 B` | `bids` | `[DepthLevel; 5]` | `5 × 16 B` levels; non-zero `price` strictly descending (`bids[0]` best bid) |
| `176..256` | `80 B` | `asks` | `[DepthLevel; 5]` | `5 × 16 B` levels; non-zero `price` strictly ascending (`asks[0]` best ask) |

Each `DepthLevel` (`#[repr(C)]`, exact `16 B`) lays out: `0..8: price (i64, 1e-4 INR)`, `8..12: qty (u32)`, `12..14: orders (u16)`, `14..16: _pad (u16 = 0)`. Cache Line 0 (`0..128`) packs the entire header (`0..96`) plus `bids[0]` (`96..112`) and `bids[1]` (`112..128`); Cache Line 1 (`128..256`) packs `bids[2..5]` (`128..176`) and `asks[0..5]` (`176..256`).

> **Wire-to-Storage, Live Account State & Single-Host Integration Notes:**
> - **C22 Tiered WS Subscription Wiring:** Live socket shards and priority tiers (`TIER_A_FULL_L5` = `12` elite underlyings: `4` Dhan F&O + `5` Zerodha EQ + `3` Fyers MCX, Near+Next `ATM ± 8`; `TIER_B_1S_L1` = `30` runner-ups; `TIER_C_1M_BARS` = broad market) consume [C22 Screener](../components/C22_autonomous_instrument_screener.md)'s `ActiveUniverseSnapshot`; open positions, C18-certified strategies, and `PAPER_SHADOW` legs are hard-pinned in `TIER_A_FULL_L5` and never unsubscribed (`RACE-20`, `ARCH-13`).
> - **`LiveBrokerAccountState` Wire Contract:** `C01` fetches authoritative funds/margins/positions/holdings (`available_cash_paise`, `collateral_margin_paise`, `utilized_margin_paise`, `free_margin_paise`, `live_positions[]`, `live_holdings[]`, `fetched_at_ns`) from `Zerodha`, `Dhan`, and `Fyers` on boot (`08:45 IST`), every `15 s` (`TTL <= 30 s`), and synchronously (`<= 5 s` freshness) before every `OrderIntent::Opening`/`ScaleIn`. Age `> 30 s` fails closed (`BlockReason::StaleBrokerCapital`, C12 `P0` `STALE_BROKER_CAPITAL`).
> - **`host_session_locks` Boot Pre-Flight (`RACE-19`):** `tf-market-ingestor` verifies exclusive single-host `host_session_locks` ownership before opening any live broker socket; concurrent second-host boot aborts fail-closed and triggers `STALE_HOST_SESSION_LOCK` (`P0`, Drill `D13`).
> - **Swappable Static Egress (`TF_EGRESS_PROXY_URL`):** Any Google AI Ultra GCP `asia-south1` static-IP credit is strictly optional; `TF_EGRESS_PROXY_URL` swaps cleanly to an OCI Always Free Mumbai instance, Indian VPS, or ISP static IP with zero wire-protocol changes.
> - **Lossless `CompactL5Codec` Bit (`FLAG_SUBTICK_EXACT = 0x0020`):** Reserved in `flags` so [C13](../components/C13_medallion_data_pipeline.md) `ticks_l5_compact_v2` preserves sub-tick prices verbatim (`ADR-C13-05`: Tier-A permanent lossless L5; Tier-B `> 180d` rolled nightly `02:30 IST` to lossless `CompactL1Summary` `~1.9 B/row`; Gold non-monetary Greeks in `Float16`, **all prices/strikes/GEX/cash strictly `Int64`**) while leaving in-memory `TickL5` strictly `256 B align(128)` untouched.

### 1.2 Endianness Proof & Zero-Allocation Decode Pipeline Across All 3 Live Brokers
Every broker decoder borrows `&[u8]` directly from the pre-allocated WebSocket read slab, validates exact frame length before slicing, parses fields using Rust's fixed-endian primitives (`from_le_bytes` or `from_be_bytes`) with zero `unsafe` pointer casts, and writes directly into an `&mut TickL5` slot obtained from the SPSC ring.

```mermaid
flowchart LR
  subgraph WIRE["3 Segment-Locked Broker Binary / Protobuf WebSocket Streams"]
    B1["Dhan HQ v2 (BrokerId=1, F&O)\nLE Binary: 8B+154B Full (162B)\n& 12B+320B 20-Depth (332B)"]
    B2["Zerodha Kite v3 (BrokerId=2, EQ)\nBE Packed: u16 count + u16 len\n+ 184B Full Mode (5 Bid/Ask)"]
    B3["Fyers v3 (BrokerId=3, MCX)\nBE HSM v3 Data (dp 5-Level)\n& Prost Protobuf TBT Delta/Snap"]
  end

  subgraph DEC["Zero-Alloc Stack Decoders (crates/tf-brokers/src/adapters/*)"]
    D1["Fixed-Endian Slice Reader\n(from_le_bytes / from_be_bytes)"]
    D2["Reusable Prost Buffer +\n50-Level Ring Ladder (Fyers TBT)"]
    NORM["Price(i64) 1e-4 Scaler +\nDepth Truncation to Top-5 +\nSanity & Cross-Book Check"]
  end

  subgraph OUT["SPSC Ring Output (0 Heap Alloc)"]
    T5["TickL5 (256B, align(128))\nExact Byte Offsets 0..255"]
    Q["Bad-Tick Quarantine\n(FLAG_INVALID_DROP -> C13 Bronze)"]
  end

  B1 --> D1
  B2 --> D1
  B3 --> D1
  B3 --> D2
  D1 --> NORM
  D2 --> NORM
  NORM -->|"Valid (ltp > 0, uncrossed)"| T5
  NORM -->|"Overflow / NaN / ltp <= 0"| Q

  classDef data fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef kern fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef synth fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef risk fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class B1,B2,B3 data
  class D1,NORM neutral
  class D2 synth
  class T5 kern
  class Q risk
```

### 1.3 Broker 1 — Dhan HQ v2 (`BrokerId = 1`, Little-Endian Binary WS)
Subscription uses JSON (`{"RequestCode": 21, "InstrumentCount": N, "InstrumentList": [{"ExchangeSegment": "NSE_FNO", "SecurityId": "..."}]}` for Full mode, or `RequestCode: 23` on the 20-Depth socket). Dhan emits **Little-Endian** binary packets in two distinct layouts:

#### 1.3.1 Dhan Full Mode (`code = 8`, Exact `162 B`, `8 B` Header + `154 B` Payload)
| Byte Offset | Wire Type (LE) | Field | Exact Mapping to `TickL5` |
|---|---|---|---|
| `0` | `u8` | `response_code` | Must equal `8` (`Full Packet`); `50` triggers disconnect handler |
| `1..3` | `i16 LE` | `msg_len` | Must equal `162`; mismatch drops frame and logs `tf_broker_decode_errors_total` |
| `3` | `u8` | `exch_seg` | Exchange enum (`1=NSE_EQ`, `2=NSE_FNO`, `4=BSE_EQ`, `5=MCX_COMM`, `8=BSE_FNO`) |
| `4..8` | `u32 LE` | `security_id` | Looked up via O(1) `FxHashMap<(u8, u32), InstrumentKey>` -> `instrument_key` |
| `8..12` | `f32 LE` | `ltp` | Reject if `!val.is_finite() \|\| val <= 0.0`; else `(val as f64 * 10_000.0).round() as i64` |
| `12..14` | `i16 LE` | `ltq` | `val.max(0) as u32` -> `ltq` |
| `14..18` | `u32 LE` | `ltt_sec` | `(val as i64) * 1_000_000_000` -> `exchange_ts_ns` (normalized from IST/UTC per Dhan epoch) |
| `18..22` | `f32 LE` | `atp` | `(val as f64 * 10_000.0).round() as i64` -> `atp` |
| `22..26` | `u32 LE` | `volume` | `val as u64` -> `volume` |
| `26..30` | `u32 LE` | `total_sell_qty` | Direct copy -> `total_sell_qty` |
| `30..34` | `u32 LE` | `total_buy_qty` | Direct copy -> `total_buy_qty` |
| `34..38` | `u32 LE` | `oi` | `val as u64` -> `oi` |
| `38..62` | `2×u32 + 4×f32 LE` | `day_hi/lo_oi, O/C/H/L` | Ignored on L5 hot path; raw frame archived to C13 Bronze |
| `62..162` | `5 × 20 B` | `depth[0..5]` | Per level `i`: `0..4: bid_qty (i32 LE)`, `4..8: ask_qty (i32 LE)`, `8..10: bid_ord (i16 LE)`, `10..12: ask_ord (i16 LE)`, `12..16: bid_px (f32 LE)`, `16..20: ask_px (f32 LE)` -> `bids[i]`, `asks[i]` |

#### 1.3.2 Dhan 20-Depth Mode (`code = 41` Bid / `51` Ask, Exact `332 B`, `12 B` Header + `320 B` Payload)
| Byte Offset | Wire Type (LE) | Field | Exact Mapping to `TickL5` |
|---|---|---|---|
| `0..2` | `i16 LE` | `msg_len` | Must equal `332` (`12 + 20 * 16`) |
| `2` | `u8` | `response_code` | `41` populates `bids[0..5]`; `51` populates `asks[0..5]` in per-instrument L5 state |
| `3` | `u8` | `exch_seg` | Exchange segment enum |
| `4..8` | `u32 LE` | `security_id` | Interned to `instrument_key` |
| `8..12` | `u32 LE` | `seq_reserved` | Monotonic sequence verification (`seq_reserved > last_seq`) |
| `12..92` | `5 × 16 B` | `top_5_levels` | Per level `i in 0..5`: `0..8: price (f64 LE -> (p * 10_000.0).round() as i64)`, `8..12: qty (u32 LE)`, `12..16: orders (u32 LE -> min(u16::MAX))` |
| `92..332` | `15 × 16 B` | `levels_5_to_19` | Skipped in O(1) on hot path (zero iteration); full raw packet preserved in Bronze |

### 1.4 Broker 2 — Zerodha Kite v3 (`BrokerId = 2`, Big-Endian Packed Binary WS)
Subscription uses JSON (`{"a": "subscribe", "v": [tokens]}` and `{"a": "mode", "v": ["full", [tokens]]}`). Zerodha uses **Network Byte Order (Big-Endian)** exclusively. A single WebSocket binary frame packs multiple variable-length packets:
- Bytes `0..2`: `packet_count: u16 BE`. Frames with length `<= 1` byte are keepalive heartbeats (ignored cleanly).
- For `p in 0..packet_count`: read `pkt_len: u16 BE`, verify `cursor + pkt_len <= frame.len()`, dispatch by `pkt_len` (`8` = LTP, `44` = Quote, `184` = Full Mode).

| Byte Offset (inside 184 B) | Wire Type (BE) | Field | Exact Mapping to `TickL5` |
|---|---|---|---|
| `0..4` | `u32 BE` | `instrument_token` | `FxHashMap<u32, InstrumentKey>` -> `instrument_key` (CDS currency tokens use divisor `10_000`, EQ/FNO/MCX use `100`) |
| `4..8` | `i32 BE` | `ltp_paise` | Non-CDS: `(val as i64).checked_mul(100)` -> `ltp`; CDS: `val as i64` directly |
| `8..12` | `u32 BE` | `ltq` | Direct copy -> `ltq` |
| `12..16` | `i32 BE` | `atp_paise` | `(val as i64).checked_mul(100)` -> `atp` |
| `16..20` | `u32 BE` | `volume` | `val as u64` -> `volume` |
| `20..24` | `u32 BE` | `total_buy_qty` | Direct copy -> `total_buy_qty` |
| `24..28` | `u32 BE` | `total_sell_qty` | Direct copy -> `total_sell_qty` |
| `28..44` | `4 × i32 BE` | `O, H, L, C` | Not copied to `TickL5`; retained in Bronze |
| `44..48` | `u32 BE` | `last_trade_ts` | Fallback timestamp if `exchange_ts == 0` |
| `48..60` | `3 × u32 BE` | `oi, oi_hi, oi_lo` | `oi as u64` -> `oi` |
| `60..64` | `u32 BE` | `exchange_ts` | `(val as i64) * 1_000_000_000` -> `exchange_ts_ns` |
| `64..124` | `5 × 12 B` | `bids[0..5]` | Per level: `0..4: qty (u32 BE)`, `4..8: price_paise (i32 BE -> * 100)`, `8..10: orders (u16 BE)`, `10..12: _pad (u16)` |
| `124..184` | `5 × 12 B` | `asks[0..5]` | Identical `12 B` Big-Endian entry layout -> `asks[0..5]` |

**Endianness Safety Proof:** On Apple Silicon (`aarch64`, Little-Endian), `u32::from_be_bytes` compiles to a single `rev` instruction; `i32::from_be_bytes` followed by `checked_mul(100)` handles full `₹2.14 Cr` price range without overflow (`i32::MAX * 100 = 2.147 × 10^{11} << i64::MAX`).

### 1.5 Broker 3 — Fyers v3 (`BrokerId = 3`, MCX Lock, Data Socket `dp` & Prost Protobuf TBT)
Fyers runs two binary transports, both subscribed via JSON (`{"T": "SUB_L2", "SLIST": [...], "SUB_T": 1}` on Data Socket; channel JSON on TBT Socket):

| Transport | Wire Framing & Endianness | Decoding Rules into `TickL5` |
|---|---|---|
| **Data Socket (`dp` 5-Level)** | **Big-Endian** HSM v3 frame: `0..2: msg_len (u16 BE)`, `2: msg_type (u8 = 6)`, `3..5: scrip_count (u16 BE)`. Each scrip carries `data_type (u8: 'S'=83 snapshot, 'U'=85 update)`, `topic_id (u16 BE)`, `field_count (u8)`, then `field_count × i32 BE` values scaled by per-scrip `multiplier` (`100` EQ/FNO/MCX, `10_000` CDS). | Lookup `topic_id -> (InstrumentKey, price_scale_mul)` in flat `Vec` indexed by `topic_id`. Snapshot (`'S'`) overwrites full `TickL5` cache slot; Update (`'U'`) patches only present field IDs (`ltp`, `ltq`, `ltt`, `atp`, `vol`, `oi`, `tot_buy`, `tot_sell`, `bid_px[0..5]`, `bid_qty[0..5]`, `bid_ord[0..5]`, `ask_px[0..5]`, `ask_qty[0..5]`, `ask_ord[0..5]`) and copies the updated `256 B` struct into the SPSC ring. |
| **TBT Socket (50-Level Protobuf)** | Length-delimited Protobuf (`prost 0.14.6`, `xtask` pregenerated `.rs` in `crates/tf-brokers/src/proto_gen/` from `crates/tf-brokers/proto/fyers_tbt.proto`; no `protoc` in CI). | Reuses a thread-local `FyersTbtMessage` buffer via `Message::clear()` + `merge()` (`0` steady-state heap allocs). On `is_snapshot == true`, loads full sorted ladder into pre-allocated `[DepthLevel; 50]` arrays; on `is_snapshot == false`, applies price-level delta updates in-place (`qty == 0` deletes level and shifts left) and copies top `5` bid/ask slots into `TickL5`. |

---

## 2. Daily OAuth & RFC 6238 TOTP Auth State Machine & Error Recovery

### 2.1 RFC 6238 TOTP Algorithm & `< 3 s` Boundary Sleep Rule
Every automated login reads credentials strictly from OpenBao KV v2 logical path `secret/truefill/broker/brokers/{broker_account_id}` (HTTP API `secret/data/truefill/broker/brokers/{broker_account_id}`) into `tf_core::SecretString` (re-export of `app_core::SecretString`, `ZeroizeOnDrop`). TOTP generation enforces:
1. Compute `utc_sec = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs()`, `rem = 30 - (utc_sec % 30)`.
2. **Boundary Guard:** If `rem < TF_BROKER_TOTP_MIN_REMAINING_SEC` (default `3 s`, valid `[1..10]`), execute `tokio::time::sleep(Duration::from_secs(rem + 1)).await` and re-read `utc_sec` so the 6-digit OTP never expires in flight across `:29/:30` or `:59/:00`.
3. Compute `counter = (utc_sec / 30).to_be_bytes()`, `digest = HMAC_SHA1(base32_decode(totp_seed), counter)`, `offset = (digest[19] & 0x0F) as usize`, `bin_code = u32::from_be_bytes(digest[offset..offset+4]) & 0x7FFF_FFFF`, `otp = format!("{:06}", bin_code % 1_000_000)` wrapped in `SecretString`.

### 2.2 Per-Broker Daily Authentication Steps & Error Recovery Table
| Broker | Automated Morning Flow (`08:45 IST`) | Session Artifact Written to OpenBao (`sessions/{id}`, 24h TTL) | Retry & Manual Handoff Trigger |
|---|---|---|---|
| **Dhan (`1`, F&O)** | `POST /v2/RenewToken` (if active token valid) or OAuth consent flow with `client_id` + `api_key` + `api_secret` + TOTP -> 24h JWT. | `{access_token, client_id, expires_at_utc}` | HTTP `401/403` after `TF_BROKER_AUTH_MAX_AUTO_RETRIES` (`2`) -> `ManualAuthRequired` + C12 `P0` UI URL. |
| **Zerodha (`2`, EQ)** | `POST /api/login` (`user_id`, `password`) -> `POST /api/twofa` (`request_id`, RFC 6238 `totp`) -> follow redirect for `request_token` -> `POST /session/token` with `SHA256(api_key \|\| request_token \|\| api_secret)`. | `{access_token, public_token, api_key, expires_at_utc}` | Any Cloudflare/Turnstile/reCAPTCHA HTML marker or `403` -> **0 retries**, immediate `ManualAuthRequired`. |
| **Fyers (`3`, MCX)** | Multi-step OTP: `send_login_otp` -> `verify_otp` (TOTP) -> `verify_pin` -> `token` (`auth_code`) -> `validate-authcode` with `SHA256(app_id \|\| secret_id)`. | `{access_token, refresh_token, app_id, expires_at_utc}` | Step failure retries once if transient `5xx`; CAPTCHA or `403` -> immediate `ManualAuthRequired` + `P0`. |

```mermaid
stateDiagram-v2
  [*] --> LoadSecrets
  LoadSecrets --> CheckTotpWindow : OpenBao KV v2 OK (PRE-C01-01)
  LoadSecrets --> FailedClosed : OpenBao sealed or unreachable
  CheckTotpWindow --> SleepBoundary : rem < 3s (TF_BROKER_TOTP_MIN_REMAINING_SEC)
  SleepBoundary --> ComputeTotp : Slept (rem + 1)s cleanly
  CheckTotpWindow --> ComputeTotp : rem >= 3s
  ComputeTotp --> SubmitAuth : 6-digit RFC 6238 OTP ready
  SubmitAuth --> StoreSession : 200 OK & Token Validated
  SubmitAuth --> RetryWait : Transient 5xx or TOTP skew (attempt < 2)
  RetryWait --> CheckTotpWindow : Backoff elapsed
  SubmitAuth --> ManualAuthRequired : HTTP 403 / CAPTCHA / attempt == 2
  ManualAuthRequired --> StoreSession : Operator completes UI OAuth (Lane 1)
  StoreSession --> Online : OpenBao sessions/{id} saved & Valkey metadata updated
  Online --> [*]
  FailedClosed --> [*]

  classDef init fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef synth fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class LoadSecrets,CheckTotpWindow,ComputeTotp init
  class SleepBoundary,RetryWait neutral
  class SubmitAuth synth
  class ManualAuthRequired warn
  class FailedClosed err
  class StoreSession,Online ok
```

**Strict Anti-CAPTCHA & Partial-Broker Isolation Rule:** TrueFill NEVER attempts to solve, bypass, or wait out a CAPTCHA, Cloudflare Turnstile, or anti-bot challenge. Upon detection, that single broker account transitions to `ManualAuthRequired` (`OFFLINE` for routing) while peer brokers continue under [C11](../components/C11_resumable_job_workflow_engine.md) `DEGRADED_CONTINUE`. When the operator completes the one-click UI OAuth callback (`POST /api/v1/brokers/{id}/manual-auth`), a C11 Lane 1 re-auth task promotes the broker to `Online` without restarting `trading-engine`.

---

## 3. Black-76 Pricing, All 5 Greeks & Hybrid Newton-Raphson + Brent IV Solver

### 3.1 Exact Black-76 Equations & Cody Standard Normal CDF (`crates/tf-black76`)
Indian F&O options (NSE/BSE/MCX) price off the synchronous futures price $F > 0$ using Black-76 (`ACT/365F`). Let $K > 0$ be strike (INR), $T = \max(\Delta t_{\text{sec}} / 31\_536\_000.0,\; 10^{-8})$ be time to expiry in years, $r$ be the risk-free rate from [C10](../components/C10_bitemporal_market_rules_ledger.md) (default `0.068` = `680 bps`), $\sigma > 0$ be annualized implied volatility, $D = e^{-rT}$, and $\nu_T = \sigma\sqrt{T}$:

$$d_1 = \frac{\ln(F / K) + \frac{1}{2}\sigma^2 T}{\sigma\sqrt{T}}, \qquad d_2 = d_1 - \sigma\sqrt{T}$$

$$C = D \cdot \bigl(F \cdot N(d_1) - K \cdot N(d_2)\bigr), \qquad P = D \cdot \bigl(K \cdot N(-d_2) - F \cdot N(-d_1)\bigr)$$

where $n(x) = \frac{1}{\sqrt{2\pi}} e^{-x^2/2}$ and $N(x) = \frac{1}{2}\operatorname{erfc}(-x / \sqrt{2})$ is evaluated via Cody's rational Chebyshev approximation (`max |err| < 1e-15` across $x \in [-37, +37]$, returning exact `0.0` for $x < -37$ and `1.0` for $x > 37$ so underflow never generates subnormal stalls).

| Greek | Call Formula | Put Formula | Operational Scaling |
|---|---|---|---|
| **Delta ($\Delta$)** | $D \cdot N(d_1)$ | $-D \cdot N(-d_1)$ | Unitless; satisfies exact $\Delta_C - \Delta_P = D$ |
| **Gamma ($\Gamma$)** | $\dfrac{D \cdot n(d_1)}{F \sigma \sqrt{T}}$ | $\dfrac{D \cdot n(d_1)}{F \sigma \sqrt{T}}$ | Identical for Call & Put; INR delta change per `₹1` futures move |
| **Vega ($\mathcal{V}$)** | $D \cdot F \cdot n(d_1) \cdot \sqrt{T}$ | $D \cdot F \cdot n(d_1) \cdot \sqrt{T}$ | Reported per `+1%` IV point as $\mathcal{V}_{1\%} = \mathcal{V} / 100$ |
| **Theta ($\Theta$)** | $-\dfrac{D F n(d_1) \sigma}{2\sqrt{T}} + r C$ | $-\dfrac{D F n(d_1) \sigma}{2\sqrt{T}} + r P$ | Reported per calendar day as $\Theta_{\text{day}} = \Theta / 365$ |
| **Rho ($\rho$)** | $-T \cdot C$ | $-T \cdot P$ | Reported per `+1%` rate shift as $\rho_{1\%} = \rho / 100$ |

**Worked Numerical Verification (ATM NIFTY Weekly Option):**
Given $F = 24{,}500.00$, $K = 24{,}500.00$, $T = 7 / 365 = 0.01917808$ yr, $r = 0.068$, $\sigma = 0.145$:
- $D = 0.99869674$, $d_1 = +0.01004016$, $d_2 = -0.01004016$
- $C = P = ₹196.007675$ (`|(C - P) - D(F - K)| = 0.00000000`, exact put-call parity!)
- $\Delta_C = +0.503349$, $\Delta_P = -0.495348$ ($\Delta_C - \Delta_P = 0.998697 = D$)
- $\Gamma = 0.00080981$, $\mathcal{V}_{1\%} = ₹13.5173$, $\Theta_{\text{day}} = -₹13.9636$/day, $\rho_{1\%} = -₹0.0376$.

### 3.2 Hybrid Newton-Raphson (`8` iter, `|f| < 1e-8`) + Brent (`64` iter, `[1e-4, 5.0]`) IV Solver
Let $s = +1$ for Call, $s = -1$ for Put, and define normalized dimensionless price residual $f(\sigma) = \frac{V_{\text{B76}}(\sigma) - V_{\text{mkt}}}{D \cdot F}$ and dimensionless vega $f'(\sigma) = \frac{\mathcal{V}(\sigma)}{D \cdot F} = n(d_1)\sqrt{T}$.

1. **Arbitrage & Zero-Time-Value Guard:**
   - Compute $V_{\text{intr}} = D \cdot \max(s(F - K), 0)$ and upper bound $V_{\max} = D \cdot F$ (Call) or $D \cdot K$ (Put).
   - If $V_{\text{mkt}} \le V_{\text{intr}} + 10^{-6}$ (zero/negative time value on deep-ITM or stale expiry quotes) OR $V_{\text{mkt}} \ge V_{\max} - 10^{-6}$, return `Err(IvError::BoundaryClamped)` immediately without dividing by zero or emitting `NaN`.
2. **Initial Guess ($\sigma_0$):**
   - Warm start: reuse prior tick's converged $\sigma_{\text{prev}}$ clamped to `[1e-4, 5.0]`.
   - Cold start (Brenner-Subrahmanyam ATM approximation): $\sigma_0 = \operatorname{clamp}\bigl(\sqrt{2\pi / T} \cdot \frac{V_{\text{mkt}}}{D \cdot F},\; 0.05,\; 3.00\bigr)$.
3. **Phase A — Newton-Raphson (up to `8` iterations):**
   - Iterate $\sigma_{k+1} = \sigma_k - f(\sigma_k) / f'(\sigma_k)$.
   - Stop with `Ok(sigma)` as soon as $|f(\sigma_k)| < 10^{-8}$ AND $|V_{\text{B76}}(\sigma_k) - V_{\text{mkt}}| \le 10^{-6}$ INR.
   - Abort Phase A early and jump to Phase B if $f'(\sigma_k) \le 10^{-12}$ (or raw $\mathcal{V}(\sigma_k) \le 10^{-8}$), or if $\sigma_{k+1} \notin [10^{-4}, 5.0]$.
4. **Phase B — Guaranteed-Convergence Brent's Method (up to `64` iterations over `[1e-4, 5.0]`):**
   - Because $V_{\text{B76}}(\sigma)$ is strictly monotone increasing in $\sigma$, evaluate $f_{\text{lo}} = f(10^{-4})$ and $f_{\text{hi}} = f(5.0)$.
   - If $f_{\text{lo}} \ge 0$, return `Err(IvError::BelowMinVol)`; if $f_{\text{hi}} \le 0$, return `Err(IvError::AboveMaxVol)`.
   - Run Brent's inverse quadratic interpolation + secant + bisection safeguard until $|f(\sigma)| < 10^{-8}$ OR $|\sigma_{\text{hi}} - \sigma_{\text{lo}}| \le 10^{-7}$ OR $|V(\sigma) - V_{\text{mkt}}| \le 10^{-6}$ INR.
   - Operational clamp for downstream SVI/Greeks storage: `sigma_out = sigma.clamp(0.005, 5.00)` (recording raw root when `sigma < 0.005` in diagnostic telemetry).

### 3.3 Numerical Edge-Case Matrix (Deep-OTM, Zero Time Value & Near-Expiry `T < 60 s`)
| Edge Case | Detection Predicate | Exact Numerical Handling |
|---|---|---|
| **Deep-OTM (`|k| > 0.25`, `Vega < 1e-8`)** | $\mathcal{V}(\sigma_k) \le 10^{-8}$ or $|d_1| > 6.5$ | Newton-Raphson step overflows; solver bypasses directly to Brent `[1e-4, 5.0]`, using log-space guard so `n(d1) = 0.0` never divides by zero. |
| **Zero / Negative Time Value** | $V_{\text{mkt}} \le V_{\text{intr}} + 10^{-6}$ | Returns `Err(IvError::BoundaryClamped)`; callers fall back to SVI smile $w(k)/T$ or ATM IV (`PRE-C03-04`). |
| **Near-Expiry (`T < 60 s`, i.e., `T < 1.90e-6` yr)** | $\Delta t_{\text{sec}} < 60$ (`15:29:00..15:30:00 IST`) | Floor $T_{\text{eff}} = \max(\Delta t_{\text{sec}} / 31\_536\_000.0,\; 10^{-8})$. If $|F - K| / F > 0.002$, switch to intrinsic payoff limit ($\Delta \in \{0, \pm D\}$, $\Gamma = 0$, $\mathcal{V} = 0$, $\Theta = 0$); if ATM ($|F - K| / F \le 0.002$), cap $\Gamma \le 1 / (F \cdot \text{tick\_size})$ to prevent explosive hedging/GEX spikes. |
| **Upper Arbitrage Violation** | $V_{\text{mkt}} \ge V_{\max} - 10^{-6}$ | Returns `Err(IvError::BoundaryClamped)` and flags source tick for C01 outlier quarantine. |

---

## 4. SVI Volatility Surface, No-Arbitrage & `BACKFILL_SYNTH` L5 Synthesis

### 4.1 Raw SVI Parameterization & Gatheral Butterfly / Calendar No-Arbitrage Checks
For expiry time $T$ and log-moneyness $k = \ln(K / F)$, total implied variance $w(k) = \sigma_{\text{imp}}^2(k) \cdot T$ follows the 5-parameter Raw SVI curve $\chi = (a, b, \rho, m, \sigma_{\text{svi}})$:

$$w(k) = a + b\left(\rho(k - m) + \sqrt{(k - m)^2 + \sigma_{\text{svi}}^2}\right)$$

Its first two analytical derivatives with respect to $k$ are:

$$w'(k) = b\left(\rho + \frac{k - m}{\sqrt{(k - m)^2 + \sigma_{\text{svi}}^2}}\right), \qquad w''(k) = \frac{b\,\sigma_{\text{svi}}^2}{\left((k - m)^2 + \sigma_{\text{svi}}^2\right)^{3/2}}$$

Every calibrated surface must pass **all 3 no-arbitrage checks** before acceptance:
1. **Parameter & Wing Bounds (Sufficient Conditions):**
   - $b \ge 0$, $|\rho| \le 0.999$, $\sigma_{\text{svi}} \ge 10^{-4}$
   - Strictly non-negative vertex variance: $w_{\min} = a + b\sigma_{\text{svi}}\sqrt{1 - \rho^2} \ge 0$
   - Lee wing slope bound: $b(1 + |\rho|) \le \min(2.0,\; 4.0 / T)$ (satisfies both Rogers-Lee total-variance asymptotic bound `<= 2` and C01's `FR-C01-06` `<= 4/T` bound).
2. **Gatheral-Durrleman Butterfly Density Check (No Static Strike Arbitrage):**
   Evaluate on a dense `101`-point grid $k \in [-0.50, +0.50]$:
   $$g(k) = \left(1 - \frac{k\,w'(k)}{2\,w(k)}\right)^2 - \frac{w'(k)^2}{4}\left(\frac{1}{w(k)} + \frac{1}{4}\right) + \frac{w''(k)}{2} \ge 0$$
   Any grid point with $g(k) < 0$ rejects the fit and triggers penalty-barrier re-optimization (L-BFGS-B); if `RMSE > 0.03` IV, retain the last converged SVI parameters for up to `15 min` and emit `SVI_CALIB_FALLBACK`.
3. **Calendar-Spread No-Arbitrage Check (Across Consecutive Expiries $T_1 < T_2$):**
   Verify $w(k, T_2) \ge w(k, T_1) - 10^{-8}$ for all $k \in [-0.50, +0.50]$. If violated on a short-dated event expiry (e.g., Union Budget / RBI MPC), clamp $w_{\text{eff}}(k, T_2) = \max(w(k, T_2), w(k, T_1) + 10^{-6})$ during synthetic chain generation so no synthetic calendar arbitrage exists.

**Worked SVI Check (`T = 7/365`, `F = 24,500`, `K = 25,000`):**
With $a = 0.00038$, $b = 0.012$, $\rho = -0.35$, $m = 0.005$, $\sigma_{\text{svi}} = 0.04$:
- $k = \ln(25000 / 24500) = +0.020203$, $w_{\min} = 0.00082964 > 0$, $b(1 + |\rho|) = 0.016200 \le 2.0$.
- $w(k) = 0.00082965 \implies \sigma_{\text{imp}}(k) = \sqrt{0.00082965 / (7/365)} = 20.80\%$ annualized.

### 4.2 Constrained Brownian-Bridge & Futures-Driven `BACKFILL_SYNTH` Algorithm
Triggered strictly when **all** subscribed brokers miss `>= TF_BROKER_GAP_THRESHOLD_MS` (`5_000 ms`) during a C10 `CONTINUOUS` session. Existing `LIVE_REAL (1)` or `HIST_REAL (2)` ticks are NEVER overwritten.

```mermaid
flowchart TB
  GAP["All-Broker Gap >= 5000 ms\n[gap_start_ns .. gap_end_ns]"] --> SEED["Deterministic Seed:\nChaCha8Rng(Blake3('TF_BRIDGE_V1\\0' || inst_key || start || end))"]
  SEED --> FUTQ{"Real Futures Ticks\nAvailable in Gap?"}
  FUTQ -->|"Yes (Option Gap Only)"| REALF["Use Real LIVE_REAL Futures F(t)"]
  FUTQ -->|"No (All-Feed Outage)"| REST["Fetch 1m REST OHLCV [O,H,L,C,V]\nRun Barrier-Reflected Brownian Bridge\nAnchored at (P_start, P_end) inside [L, H]"]
  REST --> REALF
  REALF --> IVS{"Boundary Strike\nIVs Observed?"}
  IVS -->|"Yes"| LINIV["Linear IV Interp:\nsigma(t) = (1-alpha)*sigma_0 + alpha*sigma_1"]
  IVS -->|"No (Missing Strike)"| SVIV["Evaluate Calibrated SVI Smile:\nsigma(k,t) = sqrt(w(k) / T(t))"]
  LINIV --> B76["Black-76 Mid M(t) +\n5 Greeks (Delta, Gamma, Vega, Theta, Rho)"]
  SVIV --> B76
  B76 --> L5S["Greeks-Aware L5 Synthesizer:\nUncrossed Bids/Asks + Lot-Aligned Qtys"]
  L5S --> STAMP["Stamp Provenance = BACKFILL_SYNTH (3)\nPublish to C13 Silver (Never Overwrites LIVE_REAL)"]

  classDef data fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef kern fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef synth fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef risk fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class GAP risk
  class SEED,REST neutral
  class FUTQ,IVS warn
  class REALF data
  class LINIV,SVIV,B76,L5S synth
  class STAMP kern
```

**Exact Step-by-Step Bridge & L5 Synthesis Procedure:**
1. **Constrained Futures Bridge (when Futures also missed):** Partition each 1-minute REST bar `[O, H, L, C, V]` into $M = 60$ one-second steps (`dt = 1.0 s`). Sample two distinct interior indices $i_H, i_L \in \{1..M-1\}$ from `ChaCha8Rng` (`i_H < i_L` when `C < O`, `i_L < i_H` when `C >= O`), forcing the piecewise Brownian bridge to hit exact anchor waypoints `(0, O) -> (i_1, E_1) -> (i_2, E_2) -> (M, C)` where $\{E_1, E_2\} = \{H, L\}$. Between consecutive anchors $(t_a, P_a)$ and $(t_b, P_b)$, draw standard Brownian bridge increments with $\sigma_{\text{bar}} = (H - L) / (2\sqrt{M})$ and apply barrier reflection $P_j \leftarrow \text{reflect}_{[L, H]}(P_j)$ so every tick strictly satisfies $L \le P_j \le H$ and reproduces exact `[O, H, L, C]`.
2. **Option Theoretical Mid:** Compute $M(t) = V_{\text{B76}}(F(t), K, T(t), r, \sigma(t))$ using synchronized Futures $F(t)$ so all strikes share identical underlying dynamics and satisfy put-call parity within `1 tick` (`₹0.05 = 500`).
3. **Greeks-Aware Half-Spread & Top-of-Book Quantization:**
   $$h(t) = \max\left(\frac{\text{tick}}{2},\; \frac{s_0 M(t) + c_\gamma \Gamma F \sigma \sqrt{\Delta t} + c_\nu \mathcal{V}_{1\%}}{2}\right)$$
   with exact defaults $s_0 = 0.0015$, $c_\gamma = 0.25$, $c_\nu = 0.05$, $\Delta t = 1.0\text{ s}$.
   - `bid_px_0 = floor_tick(M(t) - h(t))` (clamped `>= tick`)
   - `ask_px_0 = max(bid_px_0 + tick, ceil_tick(M(t) + h(t)))` (proves strict `bid_px_0 < ask_px_0`)
   - Using our ATM Call example (`M = ₹196.0077`): $h = (0.0015 \times 196.0077 + 0.25 \times 0.00080981 \times 24500 \times 0.145 \times 1.0 + 0.05 \times 13.5173) / 2 = ₹0.8445$, yielding `bid_px_0 = ₹195.15` (`1_951_500`) and `ask_px_0 = ₹196.90` (`1_969_000`).
4. **Deeper Levels (`l in 0..4`) & Lot-Aligned Depth:**
   - `step_ticks = if |k| <= 0.03 { 1 } else { ceil(1.0 + 10.0 * |k|) }`
   - `bid_px[l] = max(tick, bid_px_0 - l * step_ticks * tick)`, `ask_px[l] = ask_px_0 + l * step_ticks * tick`
   - `qty[l] = lot_size * max(1, round(Q_base * (1.0 + 0.35 * l) * exp(-2.5 * |k|) * (1.0 + u_l)))` with $u_l \sim \mathcal{U}[-0.15, +0.15]$ from `ChaCha8Rng`
   - `orders[l] = clamp(round(qty[l] / (lot_size * 4)), 1, 50)`.

---

## 5. Verification Checklist

- [ ] Static compile assertions verify every byte offset `0..255` in `TickL5` (`size_of == 256`, `align_of == 128`, `size_of::<DepthLevel>() == 16`).
- [ ] Golden wire-capture fixtures verify Dhan (`162 B` Full & `332 B` 20-Depth), Zerodha (`184 B` BE Full), and Fyers (`dp` BE & `prost` TBT) with `0` heap allocations on hot path.
- [ ] `LiveBrokerAccountState` tests verify boot fetch, `15 s` refresh, synchronous `<= 5 s` pre-order gate, and `> 30 s` `BlockReason::StaleBrokerCapital` fail-closed block.
- [ ] Property tests (`10_000` tuples) verify Black-76 parity (`<= 1e-8` INR), IV round-trip (`<= 1e-6`), near-expiry `T < 60 s` stability (`0` `NaN`/`Inf`), SVI Gatheral `g(k) >= 0`, and strictly uncrossed lot-aligned `BACKFILL_SYNTH` books.

---

## 6. Traversal

- **Parent Spec:** [C01 — Broker Gateway, Auth & Consolidated L5 Market Data](../components/C01_broker_gateway_market_data.md)
- **Implementation Plans & Beads:** [P1 — C01 Schema, Black-76, Dhan & Zerodha](../../implementation_plan/phase1/P1_f4_f5_c01_brokers_and_black76.md) (`tf-p1-f4..f5`) | [P2 — C01 Fyers MCX, C20 Chaos & UI2](../../implementation_plan/phase2/P2_f7_f10_f11_brokers345_ui2_gates.md) (`tf-p2-f7`) | [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Next Sub-Spec:** [C02 Sub-Spec — OMS FSM, L5 Simulator & STP Proofs](C02_oms_fsm_l5_simulator_and_stp_proofs.md)
- **Cross-Cutting Pillars:** [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Home:** [README.md](../../README.md) | **Architecture:** [ARCHITECTURE.md](../../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../../adr/ADR_RFC_INDEX.md)
- **Connected Specs:** [C02 OMS](../components/C02_oms_l5_simulator.md) | [C03 RMS](../components/C03_indian_rms_span_charges.md) | [C09 Kernel](../components/C09_unified_deterministic_kernel.md) | [C10 Market Rules](../components/C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](../components/C11_resumable_job_workflow_engine.md) | [C12 Alerts](../components/C12_notification_alerting_engine.md) | [C13 Lakehouse](../components/C13_medallion_data_pipeline.md) | [C15 Compute](../components/C15_apple_silicon_compute_engine.md) | [C18 Gates](../components/C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](../components/C19_failsafe_kill_switch.md) | [C22 Screener](../components/C22_autonomous_instrument_screener.md) | [SUB-C22](C22_screener_scoring_storage_and_fleet_sync_spec.md)
