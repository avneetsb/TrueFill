# C22 Sub-Spec — Scoring Math, `CompactL5Codec`, Auto-Host Scaling & Portable Sync Spec

[Home](../../README.md) | [Parent Spec: C22](../components/C22_autonomous_instrument_screener.md) | [Architecture](../../ARCHITECTURE.md) | [Glossary](../../GLOSSARY.md)

| Metadata | Value |
|---|---|
| **Sub-Spec ID** | `SUB-C22` |
| **Parent Specification** | [C22 — Autonomous Instrument Screener, Ultra-Lean Storage & Single-Host Runtime Orchestrator](../components/C22_autonomous_instrument_screener.md) |
| **Implementation Plan** | [P1-f10 — C22 Screener & Fleet Storage](../../implementation_plan/phase1/P1_f10_c22_screener_and_fleet_storage.md) \| [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Target Crates** | `crates/tf-screener`, `crates/tf-lakehouse` (`CompactL5Codec` + `synth_gap_descriptors` iterator), `crates/tf-compute::host_probe`, `crates/tf-cli` (`host`, `portable` & `archive` commands) |
| **Lint & Numeric Rules** | `#![forbid(unsafe_code)]`; integer `i128` bps math (`0..=10_000`) for scoring; lossless bit-exact `CompactL5Codec` round-trip (`proptest` `100,000` ticks) |
| **Verification Gates** | 4 golden scoring vectors, `44×` compression (`~5.8 B/row` `ZSTD(9)`), `0 B` synthetic L5 on disk, `RACE-19` fencing drill, zero-loss offboarding command |

---

## 1. Exact Fixed-Point Integer Formulas for All 7 C22 Scoring Factors

All C22 scoring executes strictly in signed `i128` intermediates with final values clamped to `[0..=10_000]` basis points (`bps`). Define the integer piecewise-linear ramp helper `clamp_lerp(val, lo, hi)`:
```rust
/// Returns 0 if val <= lo, 10_000 if val >= hi, else floor((val - lo) * 10_000 / (hi - lo)).
#[inline]
pub const fn clamp_lerp_i128(val: i128, lo: i128, hi: i128) -> i32 {
    if val <= lo { return 0; }
    if val >= hi { return 10_000; }
    (((val - lo) * 10_000) / (hi - lo)) as i32
}

/// Inverted ramp: returns 10_000 if val <= best_lo, 0 if val >= worst_hi.
#[inline]
pub const fn inv_lerp_i128(val: i128, best_lo: i128, worst_hi: i128) -> i32 {
    10_000 - clamp_lerp_i128(val, best_lo, worst_hi)
}
```

### 1.1 Exact Composite Formula & Sub-Score Definitions
$$\text{Score\_bps} = \left\lfloor \frac{2500 \cdot S_{\text{liq}} + 2000 \cdot S_{\text{spread\_l5}} + 1500 \cdot S_{\text{vol\_trad}} + 1500 \cdot S_{\text{opt\_chain}} + 1000 \cdot S_{\text{cap\_fit}} + 1000 \cdot S_{\text{regime\_fit}} + 500 \cdot S_{\text{edge\_probe}}}{10{,}000} \right\rfloor$$

| Factor | Weight | Exact Integer Formula (`0..=10_000` bps) | Inputs (all trailing 20 trading days unless noted) |
|---|---|---|---|
| **`S_liq`** | `2_500` (`25%`) | `(6_500 * clamp_lerp(turn_cr, turn_floor, turn_cap) + 3_500 * clamp_lerp(consist_days, 10, 20)) / 10_000` | `turn_floor`: EQ=`50 Cr`, F&O=`250 Cr`, MCX=`150 Cr`; `turn_cap`: EQ=`1_000 Cr`, F&O=`10_000 Cr`, MCX=`3_000 Cr`; `consist_days` = days exceeding floor |
| **`S_spread_l5`** | `2_000` (`20%`) | `(6_000 * inv_lerp(med_spread_bps, 1, spread_max) + 4_000 * clamp_lerp(l5_depth_mult_x10, 50, 500)) / 10_000` | `spread_max`: EQ/FUT=`15 bps`, ATM opt=`80 bps`; `l5_depth_mult_x10` = `10 × (min(bid_d, ask_d) within 10 bps / target_lot)` |
| **`S_vol_trad`** | `1_500` (`15%`) | `(6_000 * tent_bps(hv20_bps, 1_200, 2_800, 6_500) + 4_000 * clamp_lerp(er20_bps, 1_500, 6_000)) / 10_000` | `tent_bps(x, lo, peak, hi)` ramps `0->10_000` on `[lo..peak]` and `10_000->0` on `[peak..hi]`; `er20_bps` = Kaufman Efficiency Ratio × `10_000` |
| **`S_opt_chain`** | `1_500` (`15%`) | `(5_000 * clamp_lerp(active_strikes, 0, 17) + 3_000 * inv_lerp(atm_iv_spread_bps, 10, 80) + 2_000 * clamp_lerp(oi_conc_bps, 1_000, 7_000)) / 10_000` | `active_strikes` in `ATM ± 8` (`0..=17` quoted both CE/PE); EQ-only non-F&O forces `S_opt_chain = 0` |
| **`S_cap_fit`** | `1_000` (`10%`) | `(7_000 * inv_lerp(margin_pct_bps, 500, max_margin_bps) + 3_000 * clamp_lerp(lot_gran_score, 0, 10_000)) / 10_000` | `margin_pct_bps = single_lot_margin * 10_000 / deployable_cap`; `max_margin_bps = 3_500` (`35%` default) |
| **`S_regime_fit`** | `1_000` (`10%`) | `sum_{r=0..5} (p_macro_bps[r] * static_affinity_bps[segment_class][r]) / 10_000` | Uses [C06](../components/C06_market_regime_engine.md) 6-state Macro vector; Phase 1 bootstrap returns neutral **`5_000 bps`** |
| **`S_edge_probe`** | `500` (`5%`) | `(5_000 * clamp_lerp(vrp_or_autocorr_bps, 0, 10_000) + 5_000 * clamp_lerp(intraday_follow_bps, 0, 10_000)) / 10_000` | **Zero-tuning fixed formula.** No sweeps, no holdout access, **0** writes to C14 `registry_trials`, **0** increments to `global_n`. |

**Deterministic Tie-Break:** `tiebreak_hash = blake3("truefill:screener:tiebreak:v1" || as_of_yyyymmdd || underlying_utf8)`; lower digest wins.

### 1.2 Four Complete Worked Numeric Examples (Verified Exact Integers)
Assume solo account `deployable_capital = ₹25,00,000` (`max_single_trade_margin_pct = 35%` -> ceiling `₹8,75,000` / single lot).

| Metric / Factor | Weight | Example 1: **`NIFTY`** (Core Index, `TIER_A`) | Example 2: **`RELIANCE`** (NSE Stock F&O, `TIER_A`) | Example 3: **`CRUDEOIL`** (MCX Commodity, `TIER_A`) | Example 4: **`XYZMIDCAP`** (ASM-II + Illiquid, `DISQUALIFIED`) |
|---|---|---|---|---|---|
| **`FR-C22-01` Disqualifiers** | Gate | All 6 PASS (`0` ASM, `0` ban, `₹1.45L` lot margin = `5.8%`, `₹42,000 Cr` med turnover, `0.6 bps` fut spread) | All 6 PASS (`0` ASM, `0` ban, `₹1.12L` lot margin = `4.5%`, `₹3,450 Cr` med turnover, `2.1 bps` fut spread) | All 6 PASS (`0` ASM, `0` ban, `₹2.45L` lot margin = `9.8%`, `₹1,950 Cr` med turnover, `3.4 bps` fut spread) | **FAIL** (`ASM_STAGE_ACTIVE` Stage II + `LOW_MEDIAN_TURNOVER_20D`: `₹18 Cr < ₹50 Cr` + `WIDE_MEDIAN_SPREAD_20D`: `34 bps > 15 bps`) |
| `S_liq` (`× 0.25`) | `2_500` | `9_800` -> **`2_450`** | `8_400` -> **`2_100`** | `7_900` -> **`1_975`** | `1_800` -> *(450 ref only)* |
| `S_spread_l5` (`× 0.20`) | `2_000` | `9_600` -> **`1_920`** | `8_100` -> **`1_620`** | `7_400` -> **`1_480`** | `1_200` -> *(240 ref only)* |
| `S_vol_trad` (`× 0.15`) | `1_500` | `8_200` -> **`1_230`** | `7_200` -> **`1_080`** | `8_600` -> **`1_290`** | `4_500` -> *(675 ref only)* |
| `S_opt_chain` (`× 0.15`) | `1_500` | `9_900` -> **`1_485`** | `7_600` -> **`1_140`** | `6_800` -> **`1_020`** | `1_000` -> *(150 ref only)* |
| `S_cap_fit` (`× 0.10`) | `1_000` | `9_000` -> **`900`** | `8_200` -> **`820`** | `6_900` -> **`690`** | `3_000` -> *(300 ref only)* |
| `S_regime_fit` (`× 0.10`) | `1_000` | `8_500` -> **`850`** | `7_400` -> **`740`** | `7_800` -> **`780`** | `2_500` -> *(250 ref only)* |
| `S_edge_probe` (`× 0.05`) | `500` | `6_800` -> **`340`** | `6_200` -> **`310`** | `6_500` -> **`325`** | `4_000` -> *(200 ref only)* |
| **Composite `total_score_bps`** | `10_000` | **`9_175 bps`** | **`7_810 bps`** | **`7_560 bps`** | **`0` persisted** *(raw `2_265` discarded)* |
| **Allocated Tier** | — | **`TIER_A_FULL_L5`** (`Dhan` F&O slot `#1/20` [4 Idx + 16 Stk F&O], `ATM ± 8`) | **`TIER_A_FULL_L5`** (`Zerodha` EQ slot `#1/20`, `ATM ± 8`) | **`TIER_A_FULL_L5`** (`Fyers` MCX slot `#1/12`, `ATM ± 8`) | **REJECTED** (even with TOTP pin -> HTTP `422`) |

---

## 2. Byte-Level `CompactL5Codec` (`ticks_l5_compact_v2`) Parquet Schema & Proof Contract

In memory inside [C09](../components/C09_unified_deterministic_kernel.md) / [C01](../components/C01_broker_gateway_market_data.md), each `#[repr(C, align(128))] TickL5` struct occupies **`256 B`** (`2 × 128 B` cache lines, including padding and redundant absolute prices). `CompactL5Codec` stores **one Parquet file per `(exchange, instrument_key, date)`** with tick-normalized integer deltas so Parquet `DELTA_BINARY_PACKED` / `RLE` + `ZSTD` crush redundant zeros and common tick steps down to **`~5.80 B/row` (`44.1×` compression vs `256 B`)**.

### 2.1 Column-by-Column Schema & Byte Budget (`ticks_l5_compact_v2`)
| Parquet Column | Physical Type | Encoding (Before ZSTD) | Logical Bytes / Row | `ZSTD(9)` Hot (B/row) | Exact Meaning / Transform |
|---|---|---|---|---|---|
| `exchange_ts_ns` | `INT64` | `DELTA_BINARY_PACKED` | `8 B` | `0.25 B` | Monotonic exchange timestamp (`ns` since Unix epoch) |
| `recv_delta_us` | `INT32` | `DELTA_BINARY_PACKED` | `4 B` | `0.55 B` | `(local_recv_ts_ns - exchange_ts_ns) / 1_000` (signed; preserves clock skew) |
| `ltp_ticks` | `INT32` | `DELTA_BINARY_PACKED` | `4 B` | `0.30 B` | `ltp_price_1e4 / tick_size_1e4` (base tick recorded in file footer) |
| `bid_0_offset` | `INT16` | `RLE` / `DELTA` | `2 B` | `0.12 B` | `bid_0_ticks - ltp_ticks` (usually `-1`, `0`, or `+1`) |
| `spread_ticks` | `UINT16` | `RLE` / `DELTA` | `2 B` | `0.18 B` | `ask_0_ticks - bid_0_ticks` (usually `1..4`) |
| `bid_step_1..4` | `4 × UINT16` | `RLE` / `DELTA` | `8 B` | `0.45 B` | `bid_{i-1}_ticks - bid_i_ticks` for levels `1..4` (`0` = empty level) |
| `ask_step_1..4` | `4 × UINT16` | `RLE` / `DELTA` | `8 B` | `0.45 B` | `ask_i_ticks - ask_{i-1}_ticks` for levels `1..4` (`0` = empty level) |
| `bid_qty_lots_0..4` | `5 × UINT32` | `DELTA_BINARY_PACKED` | `20 B` | `1.05 B` | Exact `bid_qty_i / lot_size` (lot recorded in Parquet metadata) |
| `ask_qty_lots_0..4` | `5 × UINT32` | `DELTA_BINARY_PACKED` | `20 B` | `1.05 B` | Exact `ask_qty_i / lot_size` |
| `bid_ord_0..4` | `5 × UINT16` | `DELTA_BINARY_PACKED` | `10 B` | `0.42 B` | Order counts at bid levels `0..4` |
| `ask_ord_0..4` | `5 × UINT16` | `DELTA_BINARY_PACKED` | `10 B` | `0.42 B` | Order counts at ask levels `0..4` |
| `ltq_lots` | `UINT32` | `RLE` / `DELTA` | `4 B` | `0.15 B` | Last traded quantity in lots |
| `vol_delta_lots` | `UINT32` | `DELTA_BINARY_PACKED` | `4 B` | `0.18 B` | Cumulative session volume delta since prior tick (lots) |
| `oi_delta_lots` | `INT32` | `RLE` / `DELTA` | `4 B` | `0.12 B` | Open interest delta since prior tick (lots; signed) |
| `flags_u16` | `UINT16` | `RLE_DICTIONARY` | `2 B` | `0.03 B` | Bitmask incl. **`FLAG_SUBTICK_EXACT = 0x0020`** & `FLAG_PROVENANCE_*` |
| `subtick_escape_side` | Sparse Side-Col (`BYTE_ARRAY`) | Nullable `ZSTD` | `0 B` (common case) | `0.08 B` | **Lossless escape table** populated ONLY when `flags_u16 & 0x0020 != 0` storing exact raw `i64` `1e-4` prices / sub-lot quantities / `u64` order overflows |
| **TOTAL** | — | — | **`110 B` logical** *(in **`256 B`** aligned struct)* | **`5.80 B/row`** *(**`44.1×`** vs `256 B`)* | Cold archive **`ZSTD(15)`** trims `~12%` further -> **`~5.10 B/row` (`50.2×`)** |

**Lossless Escape Guarantee (`FLAG_SUBTICK_EXACT = 0x0020`):** Whenever any price is not an exact integer multiple of `tick_size_1e4` (e.g., auction/closing VWAP prints, corporate-action adjusted prices), any qty is not divisible by `lot_size`, any step overflows `i16`/`u16`, or `recv_delta_us` loses sub-microsecond bits, the encoder sets `flags_u16 |= 0x0020` and appends exact raw field tuples `(field_tag: u8, exact_value: i64)` into `subtick_escape_side` keyed by row index.

**Tier-A Daily Sizing & Tier-B `> 180d` `CompactL1Summary` Aging (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `<= 45 GB` cap on `256 GB` SSD):**
- **Active Top-20 Intraday `MIS` Universe (`<= 52` active symbols total; prior `12` Tier-A superseded):** **`20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX Non-Agri** — **permanent exclusion** of `PCA`/`T2T`/`ASM`/`GSM` stocks and MCX agri contracts, aligned with **2021–2026 bitemporal F&O additions/removals** and **Aug 30, 2024 SEBI F&O eligibility (`MQSOS ₹75L`, `MWPL ₹1,500Cr`, `ADDV ₹35Cr`)**. Lossless `DeltaTickDedup` + `CompactL5Codec v2` retained permanently for active Tier-A symbols, with cold `>180d` partitions repacked via `ZSTD(19)` + `DELTA_BINARY_PACKED` and **2021–2024 cold archive synthesized on-the-fly via Black-76 L5**.
- **Tier-B (`30` watchlist backups) `> 180d` Aging → Lossless `CompactL1Summary` (`~1.9 B/row`):** Retains 100% lossless L5 for `180` days, then nightly **`02:30 IST`** rolls `> 180d` Tier-B L5 partitions into lossless **`CompactL1Summary`** (**`~1.9 B/row`**: `exchange_ts_ns`, `ltp_ticks`, `bid_0_offset`, `spread_ticks`, `bid_qty_lots_0`, `ask_qty_lots_0`, `obi_l5_imbalance_i16`, `total_bid_qty_l5_delta`, `total_ask_qty_l5_delta`, `vol_delta_lots`, `oi_delta_lots`, `flags_u16` — `BYTE_STREAM_SPLIT`/`DELTA_BINARY_PACKED` + `ZSTD(19)`) while keeping `1s`/`1m` OHLCV intact. Aging executes atomically (`_staging/*.parquet.tmp` → `fsync` → BLAKE3/row-count verify → POSIX `rename()` → PG commit before dropping source L5) and **blocks on any active promotion backtest / C14 / C18 snapshot pin or Tier-A promotion**.
- **Combined Annual Footprint (`ADR-C13-07`: `~15.0 GB/yr` live / `~29.0 GB` 5-yr bootstrap, `<= 45 GB` cap):** **`~15.0 GB/yr` live** (`20` Zerodha EQ `~3.2` + `4` Dhan Index `~7.0` + `16` Dhan Stock F&O `~2.4` + `12` Fyers MCX `~2.4` = `~42–60 MB/trading day`, zero CAS/overnight ticks stored) + **`~14.0 GB` cold 4-yr `2021–2024`** (`~3.5 GB/yr × 4`, on-the-fly Black-76 L5 synthesis = `0 GB` pre-expanded synthetic ticks) + **`< 120 MB/yr` permanent PG** + **`< 25 MB` 5-yr rules corpus** + **`0 GB` permanent Gold features** = **`~29.0 GB` 5-yr bootstrap** (`<= 45 GB` hard ceiling on `256 GB` SSD; prior `~12.6`/`~2.2`, `~14 GB/yr`, `~20 GB/yr`, and `~32 GB/yr` estimates superseded). Optional non-monetary analytics/Greeks snapshots use **`Float16` (`2 B` + `BYTE_STREAM_SPLIT` + `ZSTD(19)` cold)** (`<= 0.0005` rel error, saturated to `±65504.0`). **ALL monetary/price/strike/GEX/cash/tax columns remain strictly lossless `Int64` paise / `Price(i64)` (`ARCH-02` untouched).**

### 2.2 Mandatory `proptest` Bit-Exact Round-Trip Proof Contract
CI gate (`crates/tf-lakehouse/tests/compact_l5_roundtrip.rs`) MUST run **`100,000` generated ticks** spanning:
- Normal tick-grid `NIFTY`/`BANKNIFTY`/`RELIANCE`/`CRUDEOIL` books
- Sub-tick auction/VWAP prints (`FLAG_SUBTICK_EXACT = 0x0020`)
- Empty/one-sided circuit-freeze order books (`0` bid or ask depth)
- Extreme `i16`/`u16` spread jumps & negative clock-skew `recv_delta_us`
- Sub-lot quantities & `oi_delta_lots` large block rolls

```rust
proptest! {
    #![proptest_config(ProptestConfig::with_cases(100_000))]
    #[test]
    fn compact_l5_codec_is_bit_exact(batch in arb_tick_l5_batch(1..=256)) {
        let parquet_bytes = CompactL5Codec::encode_zstd9(&batch, &test_meta())?;
        let decoded = CompactL5Codec::decode(&parquet_bytes)?;
        prop_assert_eq!(batch.len(), decoded.len());
        for (orig, dec) in batch.iter().zip(decoded.iter()) {
            prop_assert_eq!(orig.to_raw_bytes(), dec.to_raw_bytes()); // Exact 256 B match!
        }
    }
}
```

---

## 3. On-the-Fly Deterministic Synthetic L5 Materializer (`0 B` on Disk)

Pre-materializing synthetic L5 option chains (for pre-live years or outage gaps) would burn tens of gigabytes of SSD for data that is `100%` mathematically reproducible. Instead, [C13](../components/C13_medallion_data_pipeline.md) stores only compact **`synth_gap_descriptors`** rows (`~100 B` per gap window) and streams synthetic ticks in memory inside `DataFusion` / `tf-lakehouse`.

### 3.1 `synth_gap_descriptors` Parquet Schema
| Column | Type | Meaning |
|---|---|---|
| `gap_id` | `BYTE_ARRAY (16)` | Deterministic UUIDv7 / hash of `(instrument_key, start_ts_ns, end_ts_ns)` |
| `instrument_key` | `UINT64` | Interned canonical instrument identifier |
| `start_ts_ns` / `end_ts_ns` | `INT64` | Exact half-open gap interval `[start, end)` |
| `provenance` | `UINT8` | `BACKFILL_SYNTH = 3` or `FULL_SYNTH = 4` (never masquerades as `LIVE_REAL=1`) |
| `rng_seed_u64` | `UINT64` | First 8 bytes of `blake3("truefill:synth:v1" || gap_id || rules_snapshot_hash)` |
| `svi_params_cbor` | `BYTE_ARRAY` | Calibrated SVI surface parameters `(a, b, rho, m, sigma)` from [C01/C15](../components/C01_broker_gateway_market_data.md) |
| `spread_model_id` | `UINT16` | Reference empirical spread/depth curve ID calibrated per segment & moneyness |
| `cadence_ms` | `UINT32` | Deterministic emission step (`e.g. 1_000 ms`) |

### 3.2 Streaming Iterator Execution Contract
- **Invocation:** `DataFusion` `TableProvider` in `crates/tf-lakehouse` merges real `ticks_l5_compact_v2` partitions with `SynthL5StreamIter` ordered strictly by `exchange_ts_ns`.
- **Math Engine:** Calls [C01/C15](../components/C15_apple_silicon_compute_engine.md) **Black-76 + SVI** forward pricing and **`ChaCha8Rng::seed_from_u64(rng_seed_u64)`** to emit realistic `bid/ask` L5 ladders and order counts strictly in RAM.
- **Disk Footprint:** **`0 B`** synthetic L5 written to disk.
- **Replay Parity:** Two backtest runs over the same `dataset_snapshot_hash` produce **`100%` bit-identical** synthetic tick streams and PnL hashes on both macOS ARM64 and Linux CI.

---

## 4. Automatic Unknown-Host Hardware Detection (`tf-compute::host_probe`) & Continuous Scaling

TrueFill runs on **ONE machine at a time** — today an M2 Air, M4 Pro, or M5 Max, and tomorrow any unknown macOS or Linux cloud VM. Running `tf-cli host detect` (invoked automatically at boot) probes `os`, `arch`, `total_ram_gb`, `p_cores`/`e_cores`/`vcpus`, `usable_free_disk_gb`, `has_metal_gpu`, `is_battery_powered`, `is_fanless_laptop`, and `host_fingerprint_hash`, then generates **`infra/.env.host-auto`** via continuous formulas:
- **Docker Infra RAM:** `clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`; `TF_LOCAL_AI_ENGINE_MODE = auto` (host-native **Splash**/**oMLX** per `ADR-C15-05`; legacy `TF_OLLAMA_ENABLED` fallback).
- **Compute Backend:** `MetalBackend` + `Accelerate AMX` on macOS Apple Silicon (VRAM soft cap `35%/40%/50%`, tiles `64/128/256–512 MiB`); automatic **`CpuSimdBackend` + `faer 0.21.6`** on any unknown Linux cloud VM.
- **Thermal / Battery:** `70%` duty + AC-only Lane 3 on battery-powered fanless laptops (`M2 Air`), `90%` on active-cooled laptops (`M4 Pro`), `100%` on desktops/cloud VMs (`M5 Max`, Linux cloud).
- **Storage & Memo (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `<= 45 GB` ceiling on `256 GB` SSD):** `active_disk_cap_gb = min(45 GB on 256 GB SSD, floor(usable_free_disk_gb * 0.65))`, Bronze `7d` (`<= 300 GB`) / `14d` (`301–600 GB`) / `30d` (`> 600 GB`), C14 memo **`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`** (`~60%` smaller + `90d` losing-trial trace-blob TTL pruning), active PG **`< 2.5 GB`** via `90d` cold offload (`< 120 MB/yr` permanent PG records online).

### 4.1 Illustrative Auto-Scaled Outputs Across Reference Hosts
| Attribute | **M2 Air** (`24 GB`, `256 GB` free, fanless) | **M4 Pro** (`24 GB`, `256 GB` free, active) | **M5 Max** (`128 GB`, `512 GB` free, desktop) | **Unknown Linux Cloud VM** (`32 GB`, `400 GB` free) |
|---|---|---|---|---|
| **Docker RAM (`infra/.env.host-auto`)** | **`5 GB`** (`OLLAMA=false`) | **`5 GB`** (`OLLAMA=false`) | **`16 GB`** (`OLLAMA=true`) | **`7 GB`** (`OLLAMA=false`) |
| **Thermal Duty-Cycle** | **`70%`** + **AC-only Lane 3 guard** | **`90%`** | **`100%`** | **`100%`** |
| **Compute Backend / VRAM / Tile** | `Metal` / `35%` / `64 MiB` | `Metal` / `40%` / `128 MiB` | `Metal` / `50%` / `256–512 MiB` | **`CpuSimdBackend` + `faer 0.21.6`** |
| **C14 NVMe Memo Cap (`0.03×`, `2–16 GiB`)** | **`7 GiB`** | **`7 GiB`** | **`15 GiB`** *(cap `16 GiB`)* | **`12 GiB`** |
| **Local Disk Cap (`~15 GB/yr` live, `~29 GB` 5-yr)** | **`<= 45 GB` ceiling** (`>= 211 GB` free on `256 GB` SSD) | **`<= 45 GB` ceiling** (`>= 211 GB` free on `256 GB` SSD) | **`<= 234 GB`** (`>= 278 GB` / **`54%` free**) | **`<= 260 GB`** (`>= 140 GB` free) |
| **Bronze Retention / PG Offload** | **`7d`** / **`90d`** (`< 2.5 GB` PG) | **`7d`** / **`90d`** (`< 2.5 GB` PG) | **`14d`** / **`90d`** (`< 2.5 GB` PG) | **`14d`** / **`90d`** (`< 2.5 GB` PG) |
| **Multi-Year Local History Runway** | **`8+` full years** locally | **`8+` full years** locally | **`16+` full years** locally | **`16+` full years** locally |

### 4.2 Exact Per-Layer Ultra-Lean SSD Breakdown (`~15 GB/yr` Live / `~29 GB` 5-Yr Bootstrap, `<= 45 GB` Cap on `256 GB` SSD)
| Storage Layer | `256 GB` Free SSD (`<= 45 GB` Cap, 5-Yr Bootstrap + Live) | `512 GB` Free SSD (`<= 234 GB`, `15+` Yr) |
|---|---|---|
| **Bronze Raw Spool** (`3 × 112 KiB` `zstd 0.13` dicts: `Dhan`, `Zerodha`, `Fyers`) | `4 GB` (`7d` rolling) | `8 GB` (`14d` rolling) |
| **Silver Tier-A/B/C** (`DeltaTickDedup` + `CompactL5Codec v2` `<= 52` active symbols `~15.0 GB/yr` live + `~14.0 GB` cold `2021–2024` on-the-fly Black-76 L5) | `~29 GB` (`5-yr`) | `195 GB` (`13+ yr`) |
| **Permanent Gold Features** (virtualized on-the-fly `< 15 ms/yr`; zero permanent rolling features on disk) | **`0 GB`** | **`0 GB`** |
| **C14 NVMe Memo Cache** (`clamp(free * 0.03, 2, 16) GiB` + `90d` losing-trace TTL) | `~4 GB` *(capped under `45 GB`)* | `15 GB` |
| **Active PostgreSQL 17** (`90d` cold offload + `< 120 MB/yr` permanent records online) | `< 2.5 GB` | `< 2.5 GB` |
| **Docker Images, Logs & WAL** | `5 GB` | `8 GB` |
| **TOTAL TrueFill Disk Footprint** | **`~44.5 GB <= 45 GB`** | **`~233.5 GB <= 234 GB`** |
| **Guaranteed Free SSD Headroom** | **`>= 211 GB` free** | **`>= 278 GB` (`54%` free)** |

---

## 5. Offline Portable Switch (`tf-cli portable export`/`import`), Concurrent-Host Guard (`RACE-19`) & Egress

### 5.1 Single-Host Offline Portable Switch & `host_session_locks` Guard
TrueFill does NOT use a peer-to-peer LAN/Tailscale cluster. When moving permanently or temporarily to another machine, execute the clean offline switch:
1. **Export on Current Host (`tf-cli portable export --dest usb_vault_crypt`):** Verifies flat/safe state, transitions `host_session_locks.lock_state = 'EXPORTING'`, flushes C09 WAL, takes consistent PG17 dump + Parquet delta + BLAKE3 manifest, encrypts via `rclone crypt` to `/Volumes/TrueFillVault` (or optional `gdrive_ultra_crypt`), disconnects broker sockets, and sets `lock_state = 'RELEASED'`.
2. **Import & Auto-Scale on New Host (`tf-cli portable import --src usb_vault_crypt`):** Runs `tf-cli host detect` (`host_probe` -> writes `infra/.env.host-auto`), restores PG17 + Parquet deltas verifying `100%` BLAKE3 parity, atomically bumps `host_session_locks.lock_epoch = lock_epoch + 1` with the new `host_fingerprint_hash`, reconciles live broker state (`LiveBrokerAccountState`), and starts clean.
3. **Accidental Concurrent Second-Host Guard (`RACE-19`, Drill `D13`):** If a second machine accidentally boots against the same DB while `lock_state = 'ACTIVE'` and `expires_at > now()`, `PRE-C01-07` fails closed immediately as **`KILLED_FAIL_CLOSED: STALE_HOST_SESSION_LOCK`** and emits C12 **`P0` `STALE_HOST_SESSION_LOCK`** (`0` live WS sockets opened, `0` orders dispatched).

```mermaid
sequenceDiagram
    autonumber
    participant OP as "Operator (tf-cli)"
    participant H1 as "Current Host (epoch=7)"
    participant PG as "PostgreSQL 17 (host_session_locks)"
    participant VAULT as "Portable Vault (USB / opt GDrive)"
    participant H2 as "New Host (unknown Mac / Linux VM)"
    participant C19 as "C19 Kill Switch (on H1)"

    OP->>H1: tf-cli portable export --dest usb_vault_crypt (TOTP)
    H1->>PG: SET lock_state='EXPORTING', flush WAL (BLAKE3)
    H1->>VAULT: Encrypted PG dump + Parquet delta + manifest
    H1->>PG: Disconnect WS, SET lock_state='RELEASED'
    OP->>H2: tf-cli portable import --src usb_vault_crypt
    H2->>H2: tf-cli host detect (writes infra/.env.host-auto)
    H2->>VAULT: Restore & verify 100% BLAKE3 parity
    H2->>PG: Atomic UPDATE host_fp=H2, epoch=8, lock_state='ACTIVE'
    Note over H1,C19: Scenario: H1 accidentally starts again with local_epoch=7
    H1->>PG: verify_host_session_lock(H1, local_epoch=7)
    PG-->>H1: REJECT (db_epoch=8, holder=H2)
    H1->>C19: Trip KILLED_FAIL_CLOSED: STALE_HOST_SESSION_LOCK
    C19-->>OP: C12 P0 Alert (0 dual-active orders!)
```

### 5.2 Zero-Cloud-Lock-In Pluggable Storage (`StorageRemoteProfile`)
All cold Parquet (`ZSTD(15)`), PostgreSQL WAL/backups, and portable snapshots flow through **`rclone crypt`** (client-side NaCl XSalsa20 + Poly1305 encryption — zero plaintext leaves the host) over two swappable profiles:
| Profile ID | Target Destination | Encryption & Transport | Primary Role |
|---|---|---|---|
| **`usb_vault_crypt`** *(default)* | External APFS/NVMe drive **`/Volumes/TrueFillVault`** | `rclone crypt` (passphrase in OS Keychain / OpenBao) | Sovereign offline archive & `tf-cli portable export`/`import` |
| **`gdrive_ultra_crypt`** *(optional)* | Google AI Ultra **`20 TB`** Drive remote | `rclone crypt` (ciphertext-only opaque filenames) | Optional off-site geo-redundant backup (zero lock-in!) |

#### 1-Command Zero-Loss Offboarding (`tf-cli archive migrate-off-gdrive`)
If you ever cancel Google AI Ultra or prefer 100% offline storage:
```bash
tf-cli archive migrate-off-gdrive --dest usb_vault_crypt --verify-blake3 --flip-default
```
1. Streams every remote encrypted shard from `gdrive_ultra_crypt` -> `usb_vault_crypt` without touching live databases.
2. Verifies **100% file count + BLAKE3 manifest parity** against PostgreSQL `lakehouse_snapshots`.
3. Prints exact missing/mismatch summary (must equal `0` to proceed).
4. Atomically flips `host_runtime_profiles.archive_remote_profile` to `usb_vault_crypt` and leaves the remote intact until you manually confirm deletion.

### 5.3 Pluggable Broker Static Egress Adapter (`TF_EGRESS_PROXY_URL`)
Indian brokers require whitelisted static IPs for live order APIs (per SEBI circular). C01/C22 route outbound broker REST/WebSocket traffic through a single config env var **`TF_EGRESS_PROXY_URL`** (with direct mode when unset), supporting 4 interchangeable options with zero code changes:
| Option | Typical Cost | Latency to Mumbai NSE/BSE | Best For |
|---|---|---|---|
| **ISP Static IP (Direct)** | `₹200–₹500/mo` | `~5–35 ms` | Single home desk, lowest operational friction |
| **Indian VPS (WireGuard/SOCKS5)** | `₹400–₹800/mo` | `~3–10 ms` | Portable single-host travel with fixed Mumbai IP |
| **Oracle Always Free Mumbai (`ap-mumbai-1`)** | `₹0/mo` (free tier) | `~3–8 ms` | Zero-cost static IP for solo operator |
| **Optional GCP `asia-south1` Credit** | `₹0` while credit active | `~2–6 ms` | Temporary credit utilization — swap env var instantly when credit ends |

---

## 6. Traversal

- **Parent Specification:** [C22 — Autonomous Instrument Screener, Ultra-Lean Storage & Single-Host Runtime](../components/C22_autonomous_instrument_screener.md)
- **Implementation Plan:** [P1-f10 — C22 Screener & Fleet Storage](../../implementation_plan/phase1/P1_f10_c22_screener_and_fleet_storage.md)
- **Related Sub-Specs:** [C01 Wire Protocols & Black-76](C01_broker_wire_protocols_and_black76_math.md) | [C08/C14/C17 Ledger, Registry & AutoFactory](C08_C14_C17_ledger_registry_autofactory_spec.md) | [C10/C11/C12/C13 Rules, Jobs, Alerts & Lakehouse](C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [C15/C20 Apple Silicon & Chaos Drills](C15_C20_apple_silicon_and_chaos_drills_spec.md)
- **Home:** [README.md](../../README.md) | **Architecture:** [ARCHITECTURE.md](../../ARCHITECTURE.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../../adr/ADR_RFC_INDEX.md)
