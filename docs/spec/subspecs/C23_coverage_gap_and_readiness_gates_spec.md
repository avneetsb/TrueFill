# C23 Sub-Spec — Coverage, Gap Classification & 4-Stage Readiness Gates

[Home](../../README.md) | [Parent Spec: C23](../components/C23_data_analytics_and_readiness.md) | [Architecture](../../ARCHITECTURE.md) | [Glossary](../../GLOSSARY.md)

| Metadata | Value |
|---|---|
| **Sub-Spec ID** | `SUB-C23` |
| **Parent Specification** | [C23 — Data Analytics, Coverage Ledger & 4-Stage Readiness Gates](../components/C23_data_analytics_and_readiness.md) |
| **Implementation Plan** | [P1 — C23 Data Analytics & Readiness](../../implementation_plan/phase1/P1_f12_c23_data_analytics.md) (`tf-p1-f12`, `tf-p1-f12-t1..t8`) |
| **Target Crates** | `crates/tf-analytics` (`#![forbid(unsafe_code)]`), `crates/app-migrations` (`m0022_tf_data_analytics_and_journal_rollups.rs`), `crates/tf-cli` (`analytics` subcommands) |
| **Numeric & Safety Policy** | Pure integer `i128` -> `i32` `bps` (`0..=10_000`), `Paise(i64)`, and `u32`/`u64` counts; zero tick duplication; fail-closed gate caching |
| **Verification Gates** | Exact 4-stage truth tables, zero-copy footer scan `< 12 s`, PG footprint `< 15 MB/yr`, `Float16` saturation detection (`0` leaks) |

---

## 1. Exact Mathematical Formulas (Zero-Float Integer Basis Points)

All coverage, provenance, option-chain residual, and cross-broker divergence calculations run strictly in integer arithmetic (`i128` intermediates, zero `f32`/`f64` rounding drift).

### 1.1 Session Expected Duration (`expected_session_secs`) Anchored to [C10](../components/C10_bitemporal_market_rules_ledger.md)
`C23` never hardcodes static calendar assumptions; it queries `C10::session_slots(exchange, segment, trade_date)` and sums all `CONTINUOUS` / `CONTINUOUS_MORNING` / `CONTINUOUS_EVENING` / `MUHURAT` / `SPECIAL_OPEN` slot lengths:

| Exchange / Segment | Session Slot Window (IST) | Exact `expected_session_secs` | Notes |
|---|---|---|---|
| **NSE / BSE (`EQ`, `FNO`)** | `09:15:00–15:30:00` | **`22_500 s`** (`6h 15m`) | Regular weekday continuous session |
| **MCX `COM` (US DST / EDT)** | `09:00:00–23:30:00` (`52_200 s` full) / `09:30:00–23:30:00` (**`50_400 s`** effective) | **`50_400 s`** *(eff. 14h 00m)* / `52_200 s` *(full C10 14h 30m)* | `America/New_York` UTC-4; C10 resolves slot boundaries dynamically |
| **MCX `COM` (US Std / EST)** | `09:00:00–23:55:00` (`53_700 s` full) / `09:30:00–23:55:00` (**`51_900 s`** effective) | **`51_900 s`** *(eff. 14h 25m)* / `53_700 s` *(full C10 14h 55m)* | `America/New_York` UTC-5 (`+1_500 s` = `+25 min` vs EDT) |
| **MCX `AGRI`** | `09:00:00–17:00:00` | **`28_800 s`** (`8h 00m`) | Fixed year-round regardless of US DST |
| **Diwali Muhurat (`MUHURAT`)** | Exchange-notified slot (e.g., `18:00:00–19:00:00`) | Slot length (e.g., **`3_600 s`**) | Exact C10 slot; pre-open excluded |
| **Holiday / Weekend** | Closed | **`0 s`** | Marked `NON_TRADING_DAY`; never generates gap rows or `0 bps` penalty |

*(Split holidays such as MCX Morning closed + Evening `17:00–23:30/23:55 IST` open sum only the open slot duration from C10.)*

### 1.2 Coverage Basis Points (`coverage_bps`)
For any trading day with `expected_session_secs > 0`:
$$\text{coverage\_bps} = \left\lfloor \frac{\text{present\_secs} \times 10{,}000}{\text{expected\_session\_secs}} \right\rfloor \in [0, 10{,}000]$$
Where `present_secs` counts unique covered 1-second session buckets (or 60-second buckets × `60` for `TIER_C_1M_BARS`) intersected strictly with active C10 continuous session windows. Duplicates never inflate `present_secs` (`present_secs <= expected_session_secs`).

### 1.3 Exact 5-Bucket Provenance Mix (`provenance_mix_bps`)
Every covered second carries a single dominant provenance code:
- `LIVE_REAL = 1` (live WebSocket tick captured in-session)
- `HIST_REAL = 2` (verified exchange Bhavcopy / broker historical REST)
- `BACKFILL_SYNTH = 3` (deterministic `synth_gap_descriptors` patch)
- `FULL_SYNTH = 4` (fully synthesized option chain period)
- `MISSING = 0` (`expected_session_secs - sum(covered_secs_1..4)`)

To guarantee the SQL constraint `live_real_bps + hist_real_bps + backfill_synth_bps + full_synth_bps + missing_bps == 10_000` with zero drift, use **largest-remainder integer apportionment**:
1. For each bucket $k \in \{1, 2, 3, 4, 0\}$, compute:
   $$q_k = \left\lfloor \frac{s_k \times 10{,}000}{E} \right\rfloor, \qquad r_k = (s_k \times 10{,}000) \bmod E$$
2. Compute remainder deficit $D = 10{,}000 - \sum_k q_k$.
3. Award `+1 bps` to the top $D$ buckets sorted by `(r_k DESC, bucket_priority ASC)` where priority order is `(MISSING, FULL_SYNTH, BACKFILL_SYNTH, HIST_REAL, LIVE_REAL)` (conservative bias: rounding dust never inflates `LIVE_REAL`!).

### 1.4 Option-Chain SVI Residual (`svi_residual_bps`)
For each quoted liquid strike $k$ inside `ATM ± 10` (`21` strikes × CE/PE) with observed Black-76 implied volatility $\sigma_{\text{obs},k}$ and calibrated SVI surface implied volatility $\sigma_{\text{svi},k}$ (both quantized to `1e-4` volatility units in `i64`):
$$\text{svi\_residual\_bps}_k = \left|\sigma_{\text{obs},k,\text{1e4}} - \sigma_{\text{svi},k,\text{1e4}}\right|$$
Example: observed IV `14.52%` (`1452`) vs SVI fit `14.18%` (`1418`) yields **`34 bps`** residual. Daily row persists exact `p95` (`svi_p95_residual_bps`) and `max` (`svi_max_residual_bps`) across all valid two-sided strikes in the expiry.

### 1.5 Cross-Broker Mid-Price Divergence (`cross_broker_mid_diff_bps`)
For concurrent reference ticks from two active segment brokers $A, B \in \{\text{Dhan}(1), \text{Zerodha}(2), \text{Fyers}(3)\}$ matched inside the exchange-timestamp alignment bucket (`±500 ms`):
$$m_{\text{ref}} = \frac{m_A + m_B}{2} \quad (\text{in } \texttt{Price(i64)}, \text{1e-4 INR})$$
$$\text{cross\_broker\_mid\_diff\_bps} = \left\lfloor \frac{|m_A - m_B| \times 10{,}000}{m_{\text{ref}}} \right\rfloor \quad (\text{computed in } \texttt{i128}; \text{ guard } m_{\text{ref}} > 0)$$
Example: `NIFTY` fut mid `24_500.00` (`245_000_000`) vs `24_506.25` (`245_062_500`): `|diff| = 62_500`, `m_ref = 245_031_250` → `floor(625_000_000 / 245_031_250)` = **`2 bps`** (`< 25 bps` alert threshold).

---

## 2. Exact Boolean Go/No-Go Equations (4-Stage Fail-Closed Readiness Gates)

Every stage evaluates to `BLOCKED` if **any** hard term evaluates `false`, throws an I/O error, or exceeds cache TTL (`readiness_cache_ttl_sec = 120 s`).

### 2.1 Stage 1 — `BACKTESTING` (Consumed by [C04](../components/C04_automated_strategy_discovery.md), [C17](../components/C17_autonomous_alpha_loop.md))
```text
BACKTESTING_PASS :=
    (coverage_bps >= 9_500)
    AND (live_plus_hist_real_bps >= 8_500)
    AND (zero_corrupt_checksums == true)
    AND ((is_options_strategy == false) OR (atm_chain_completeness_bps >= 9_000))
    AND (rules_snapshot_present == true)
```
- **Soft `WARN` (still usable with badge):** `svi_p95_residual_bps > 150` OR `coverage_bps IN [9_500..9_799]`.
- **Example Fail Reason:** `BLOCKED: coverage_bps=9320 < 9500` or `BLOCKED: corrupt_files=1 on NSE:NIFTY:2026-12-18`.

### 2.2 Stage 2 — `MODEL_TRAINING` (Consumed by [C05](../components/C05_strategy_ml_runtime_management.md), [C17](../components/C17_autonomous_alpha_loop.md))
```text
MODEL_TRAINING_PASS :=
    (trading_days >= min_days_for_segment)       -- 250 Tier-A EQ/Index, 180 MCX
    AND (coverage_bps >= 9_800)
    AND (live_plus_hist_real_bps >= 9_500)
    AND (distinct_regimes >= 3)                  -- C06 distinct market regimes in window
    AND (float16_saturation_clips == 0)          -- |x| >= 65504.0, Inf, NaN all zero
    AND (pit_leak_count == 0)                    -- C04/C10 point-in-time leak check
    AND (zero_corrupt_checksums == true)
    AND ((is_rl_training == false) OR (rl_skipped_fraction_bps >= 500)) -- C08 >= 5% skipped
```
- **Note on `float16_saturation_clips`:** Includes finite saturation at `±65504.0` as well as any `Inf`/`NaN` (`float16_inf_count + float16_nan_count + float16_sat_clips == 0`).

### 2.3 Stage 3 — `PAPER_TRADING` (Consumed by [C02](../components/C02_oms_l5_simulator.md), [C17](../components/C17_autonomous_alpha_loop.md), [C18](../components/C18_lifecycle_broker_approval_gates.md))
```text
PAPER_TRADING_PASS :=
    (active_universe_fresh == true)              -- C22 snapshot hash valid & <= 1 trading day
    AND (broker_live_ws_connected >= 2)             -- At least 2 of 3 brokers (Dhan/Zerodha/Fyers)
    AND (rules_calendar_today_valid == true)       -- C10 rules_snapshot covers today
    AND (last_tick_age_ms < 3_000)               -- Strict < 3s freshness
```

### 2.4 Stage 4 — `LIVE_TRADING` (Consumed by [C18](../components/C18_lifecycle_broker_approval_gates.md), [C19](../components/C19_failsafe_kill_switch.md), [UI](../components/UI_operator_command_center.md))
```text
LIVE_TRADING_PASS :=
    (PAPER_TRADING == PASS)
    AND (all_3_brokers_healthy == true)          -- Dhan=1 F&O, Zerodha=2 EQ, Fyers=3 MCX all UP
    AND (broker_capital_age_ms <= 30_000)        -- Matches C03 LiveBrokerAccountState 30s TTL
    AND (prev_day_coverage_bps >= 9_900)         -- Tier-A prior trading day >= 99.00%
    AND (open_p0_gaps == 0)                      -- Zero unresolved P0 data/checksum gaps
    AND (sebi_checklist_ok == true)              -- C18/C10 SEBI compliance checklist verified
    AND (tax_recon_prev_day_ok == true)          -- C21 prior-day live fills reconciled
```

---

## 3. Rust Zero-Copy Parquet Footer Metadata Reader Pattern (`parquet 60.3.0`)

`crates/tf-analytics/src/scanner.rs` inspects Parquet files strictly via footer metadata (`SerializedFileReader::metadata()`), **never** invoking `get_row_iter` or allocating Arrow `RecordBatch` tick arrays:

```rust
use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::file::statistics::Statistics;
use std::fs::File;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FooterScanSummary {
    pub num_rows: u64,
    pub file_bytes: u64,
    pub min_ts_ns: Option<i64>,
    pub max_ts_ns: Option<i64>,
    pub float16_inf_or_nan: u32,
    pub float16_sat_clips: u32,
    pub provenance_counts_hint: Option<String>,
}

/// Zero-copy footer-only inspection using `parquet 60.3.0`.
/// Reads ONLY file metadata tail bytes; zero row-group page decompression.
pub fn scan_parquet_footer(path: &Path) -> Result<FooterScanSummary, FooterScanError> {
    let file = File::open(path)?;
    let file_bytes = file.metadata()?.len();
    let reader = SerializedFileReader::new(file)?; // Reads magic + footer + thrift metadata only
    let meta = reader.metadata();
    let file_meta = meta.file_metadata();

    let mut min_ts_ns: Option<i64> = None;
    let mut max_ts_ns: Option<i64> = None;
    let mut float16_inf_or_nan: u32 = 0;
    let mut float16_sat_clips: u32 = 0;

    for rg in meta.row_groups() {
        for col in rg.columns() {
            let col_name = col.column_descr().name();
            if let Some(stats) = col.statistics() {
                match (col_name, stats) {
                    ("exchange_ts_ns", Statistics::Int64(s)) => {
                        if let (Some(lo), Some(hi)) = (s.min_opt(), s.max_opt()) {
                            min_ts_ns = Some(min_ts_ns.map_or(*lo, |prev| prev.min(*lo)));
                            max_ts_ns = Some(max_ts_ns.map_or(*hi, |prev| prev.max(*hi)));
                        }
                    }
                    (_, Statistics::Float(s)) if is_float16_analytics_col(col_name) => {
                        if let (Some(lo), Some(hi)) = (s.min_opt(), s.max_opt()) {
                            if !lo.is_finite() || !hi.is_finite() {
                                float16_inf_or_nan = float16_inf_or_nan.saturating_add(1);
                            }
                            if lo.abs() >= 65_504.0 || hi.abs() >= 65_504.0 {
                                float16_sat_clips = float16_sat_clips.saturating_add(1);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    // Read pre-computed provenance histogram written by C13 into key_value_metadata
    let provenance_counts_hint = file_meta
        .key_value_metadata()
        .and_then(|kv| kv.iter().find(|e| e.key == "tf.provenance_hist_json"))
        .and_then(|e| e.value.clone());

    Ok(FooterScanSummary {
        num_rows: file_meta.num_rows().max(0) as u64,
        file_bytes,
        min_ts_ns,
        max_ts_ns,
        float16_inf_or_nan,
        float16_sat_clips,
        provenance_counts_hint,
    })
}

fn is_float16_analytics_col(name: &str) -> bool {
    matches!(
        name,
        "iv" | "delta" | "gamma" | "vega_1pct" | "theta_day" | "rho_1pct" | "svi_residual_iv"
    )
}
```
- **Note on Exact `Float16` Detection:** When `tf.float16_clip_count` is written directly into `key_value_metadata` by [C13](../components/C13_medallion_data_pipeline.md) at encode time, `scanner.rs` sums the exact count in `O(1)` without decompressing pages; the `Statistics::Float` check above acts as a second independent defense-in-depth guard.

---

## 4. Exact `< 15 MB/yr` PostgreSQL 17 Footprint Byte Proof

Assuming **Top-20 active intraday `MIS` candidates per broker (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX Non-Agri)** plus watchlist buckets × `252` trading days/yr (`13,104` base rows/yr) plus `6` compact Tier-C segment-agg buckets (`__TIER_C_AGG__` × `252` = `1,512` rows/yr). Heap estimates include PostgreSQL 17 `24 B` tuple header + `MAXALIGN` padding + item pointer (`4 B`); index estimates include B-tree leaf header + key bytes.

**5-Year Historical Rules & Data Readiness Matrix (`2021–2026+`):** Tracks per-epoch readiness across bitemporal `2021–2026+` lot/expiry/STT/eligibility snapshots (incl. Aug 30, 2024 SEBI `MQSOS ₹75L`, `MWPL ₹1,500Cr`, `ADDV ₹35Cr` and Apr 1, 2026 Budget 2026 STT `0.05%` FUT / `0.15%` OPT), **on-the-fly Black-76 L5 synthesis readiness** for `2021–2024` cold archive, **4-lane WS health (`<= 52` active symbols)**, and **CAS exclusion audit metrics** (`0` trades inside CAS windows).

| Table (`m0022`) | Annual Row Formula | Est. Heap B/row | Heap MB/yr | Index B/row (All Idxs) | Index MB/yr | **Total MB/yr** |
|---|---|---|---|---|---|---|
| `data_coverage_daily` | `42 × 252 + 6 × 252 = 12,096` | `196 B` | `2.37 MB` | `110 B` (`PK` + 2 idx) | `1.33 MB` | **`3.70 MB`** |
| `data_coverage_gaps` | `~3,000` (burst upper bound; typical `< 800`) | `264 B` | `0.79 MB` | `160 B` (`PK` + `UQ` + 2 idx) | `0.48 MB` | **`1.27 MB`** |
| `option_chain_health_daily` | `(12 × 2 + 30 × 1) × 252 = 13,608` | `176 B` | `2.39 MB` | `104 B` (`PK` + 1 idx) | `1.42 MB` | **`3.81 MB`** |
| `pipeline_readiness_gates` | `4 stages × 3 runs/day × 252 = 3,024` | `464 B` *(incl. JSONB)* | `1.40 MB` | `96 B` (`PK` + 1 idx) | `0.29 MB` | **`1.69 MB`** |
| `feed_quality_anomalies_daily` | `42 × 252 = 10,584` | `152 B` | `1.61 MB` | `88 B` (`PK` + partial idx) | `0.93 MB` | **`2.54 MB`** |
| **Subtotal (Net)** | **`42,312` rows/yr** | — | **`8.56 MB`** | — | **`4.45 MB`** | **`13.01 MB/yr`** |
| **Autovacuum / Fillfactor (1.10×)** | — | — | — | — | — | **`14.31 MB/yr < 15 MB/yr`** |

*(Typical steady-state year with `~800` gap rows and sparse partial indexes consumes **`~10.8 MB/yr`** — well below the `15 MB/yr` cap. Tier-C per-symbol daily views are served directly via zero-copy Parquet footer scanning with `0 B` permanent PG growth.)*

---

## 5. C11 Lane 2 DAG Specs (`02:45 IST` Nightly & `08:40 IST` Pre-Market)

### 5.1 Nightly Deep Analytics DAG (`02:45 IST` Mon–Sat — Runs After `02:30 IST` Tier-B Aging)
1. **Pre-Flight Check (`PRE-C23-01..04`):** Confirm `tier_b_aging_in_progress == false` (retry `180 s` × `3` if locked), verify C10 snapshot hash and C22 universe snapshot.
2. **Zero-Copy Footer Sweep:** Scan newly sealed/compacted Silver (`CompactL5Codec v2` Tier-A, `CompactL1Summary` Tier-B, `1m` Tier-C) & Gold (`option_chains`, `features`) Parquet files via `scan_parquet_footer()`.
3. **Coverage & Gap Reconciliation:** Compute integer `coverage_bps` + largest-remainder `ProvenanceMixBps`; detect & classify gaps `>= 60 s` against C10 slots; persist `data_coverage_daily` and `data_coverage_gaps`.
4. **Option-Chain & Feed Quality Rollup:** Update `option_chain_health_daily` (`ATM ± 10`, SVI `p95`/`max` residuals) and `feed_quality_anomalies_daily` (cross-broker divergence, clock skew, `Float16` clips).
5. **Storage & PG Self-Audit:** Verify lakehouse **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` ceiling on `256 GB` SSD)** trajectory and C23 PG annualized size `< 15 MB/yr` (alert `P2` at `>= 85%`), plus 4-lane WS health (`<= 52` symbols) and CAS exclusion audit (`0` CAS trades).
6. **Evaluate All 4 Readiness Gates:** Write `pipeline_readiness_gates` (`run_kind = 'NIGHTLY_0245'`), refresh Valkey (`TTL = 120 s`), emit `tf.analytics.readiness.updated` and any new `tf.analytics.gap.detected` (`P0`/`P1` -> [C12](../components/C12_notification_alerting_engine.md)).

### 5.2 Pre-Market Readiness Refresh DAG (`08:40 IST` Mon–Fri — Target SLA `< 3 s`)
1. **Live Broker & Capital Probe:** Read [C01](../components/C01_broker_gateway_market_data.md) WS connectivity (`Dhan=1`, `Zerodha=2`, `Fyers=3`), `last_tick_age_ms`, and [C03](../components/C03_indian_rms_span_charges.md) `broker_capital_age_ms`.
2. **Governance & Recon Probe:** Read C10 calendar validity today, C22 universe freshness, `open_p0_gaps`, C18 `sebi_checklist_ok`, and C21 `tax_recon_prev_day_ok`.
3. **Gate Re-Evaluation & Atomic Publish:** Evaluate `PAPER_TRADING` and `LIVE_TRADING` (plus refresh `BACKTESTING` & `MODEL_TRAINING` cached summaries), persist `run_kind = 'PREMARKET_0840'`, set `tf:readiness:{stage}` (`TTL = 120 s`), and publish `tf.analytics.readiness.updated`.

### 5.3 Scheduled DAG Sequence Diagram
```mermaid
sequenceDiagram
    autonumber
    participant C11 as "C11 Lane 2 Scheduler"
    participant C23 as "tf-analytics (event-worker)"
    participant FS as "C13 Lakehouse (Parquet Footers)"
    participant C10 as "C10 / C22 / C08 / C21"
    participant PG as "PostgreSQL 17 (m0022)"
    participant BUS as "Valkey 8 + NATS"
    participant C12 as "C12 Alerts & UI View 13"

    Note over C11,FS: Nightly 02:45 IST (after 02:30 IST Tier-B aging)
    C11->>C23: Trigger AnalyticsNightlyScan (02:45 IST)
    C23->>C10: Verify aging lock free + load C10 calendar & C22 universe
    C23->>FS: scan_parquet_footer() (zero-copy tail metadata only)
    FS-->>C23: row_count, ts bounds, Float16 stats, provenance hints
    C23->>PG: Upsert coverage, gaps, opt_chain_health, feed_quality, gates
    C23->>BUS: SET tf:readiness:* (TTL 120s) + PUB tf.analytics.*
    BUS-->>C12: Route P0/P1 gaps & update UI View 13

    Note over C11,C12: Pre-Market 08:40 IST (SLA < 3s)
    C11->>C23: Trigger AnalyticsPremarketReadiness (08:40 IST)
    C23->>C10: Probe C01 WS/tick age, C03 capital age, SEBI & C21 flags
    C23->>PG: Insert pipeline_readiness_gates (PREMARKET_0840)
    C23->>BUS: Atomic refresh tf:readiness:* + PUB readiness.updated
    BUS-->>C12: Live Go/No-Go banner ready before 09:00 IST pre-open
```

### 5.4 One-Click Backfill Orchestration Flowchart
```mermaid
flowchart LR
    classDef op fill:#1e293b,stroke:#64748b,color:#f8fafc,stroke-width:1.5px;
    classDef lock fill:#6d28d9,stroke:#a78bfa,color:#f5f3ff,stroke-width:1.5px;
    classDef job fill:#0f766e,stroke:#2dd4bf,color:#f0fdfa,stroke-width:2px;
    classDef ok fill:#14532d,stroke:#4ade80,color:#f0fdf4,stroke-width:1.5px;
    classDef err fill:#991b1b,stroke:#f87171,color:#fef2f2,stroke-width:1.5px;

    CLICK["UI View 13 / CLI\n(POST /gaps/{id}/backfill)"]:::op --> LOCK["Valkey SET NX EX 1800\n(tf:analytics:backfill_lock:{gap_id})"]:::lock
    LOCK -->|"held"| CONFLICT["HTTP 409 Conflict\n(Return Existing Job ID)"]:::err
    LOCK -->|"acquired"| ENQ["Enqueue C11 Lane 2 Job\n(backfill_status = 'QUEUED')"]:::job
    ENQ --> FETCH["C01/C13 Fetch & Atomic\n_staging/ Rename + BLAKE3"]:::job
    FETCH -->|"ok"| RESCAN["C23 Footer Rescan &\nGate Re-Eval (POST_BACKFILL)"]:::ok
    FETCH -->|"fail"| FAILED["backfill_status = 'FAILED'\n(C12 P1 Alert + Unlock)"]:::err
```

---

## 6. Traversal

- **Parent Specification:** [C23 — Data Analytics, Coverage Ledger & 4-Stage Readiness Gates](../components/C23_data_analytics_and_readiness.md)
- **Implementation Plan:** [P1 — C23 Data Analytics & Readiness](../../implementation_plan/phase1/P1_f12_c23_data_analytics.md) (`tf-p1-f12`, `tf-p1-f12-t1..t8`)
- **Related Sub-Specs:** [C10/C11/C12/C13 Rules, Jobs, Alerts & Lakehouse](C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [C22 Screener, `CompactL5Codec` & Host Scaling](C22_screener_scoring_storage_and_fleet_sync_spec.md) | [C08/C14/C17 Ledger, Registry & AutoFactory](C08_C14_C17_ledger_registry_autofactory_spec.md)
- **Home:** [README.md](../../README.md) | **Architecture:** [ARCHITECTURE.md](../../ARCHITECTURE.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../../adr/ADR_RFC_INDEX.md)
