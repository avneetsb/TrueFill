# C10 / C11 / C12 / C13 Sub-Spec — Bi-Temporal Rules, Fenced Jobs, Redacted Alerts & Lakehouse Safety

[Home](../../README.md) | [Architecture](../../ARCHITECTURE.md) | [Lifecycle](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | [Glossary](../../GLOSSARY.md) | [ADRs & RFCs](../../adr/ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Sub-Spec ID** | `SUB-C10-C11-C12-C13` |
| **Parent Specifications** | [C10 — Bi-Temporal Market Rules](../components/C10_bitemporal_market_rules_ledger.md) \| [C11 — Resumable Job Engine](../components/C11_resumable_job_workflow_engine.md) \| [C12 — Notification & Alerting Engine](../components/C12_notification_alerting_engine.md) \| [C13 — Medallion Data Pipeline](../components/C13_medallion_data_pipeline.md) \| [C22 — Autonomous Instrument Screener](../components/C22_autonomous_instrument_screener.md) \| [C10 2021–2026 Sub-Spec](C10_historical_rules_2021_2026_and_auto_updater_spec.md) |
| **Phase 1 Plan Links** | [P1 — C10 Bi-Temporal Rules (`tf-p1-f1`)](../../implementation_plan/phase1/P1_f1_c10_rules.md) \| [P1 — C10 5-Yr Rules & 18-Source Auto-Updater](../../implementation_plan/phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md) \| [P1 — C11 Jobs & C12 Alerting (`tf-p1-f2..f3`)](../../implementation_plan/phase1/P1_f2_f3_c11_jobs_and_c12_alerts.md) \| [P1 — C13 Lakehouse & Updaters (`tf-p1-f6..f7`)](../../implementation_plan/phase1/P1_f6_f7_c13_lakehouse_and_updaters.md) \| [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Target Crates** | `crates/tf-core` (`time` facade), `crates/tf-rules`, `crates/app-jobs`, `crates/app-notify`, `crates/tf-lakehouse`, `crates/app-migrations` (`m0007`, `m0009`, `m0010`, **`m0024` — `18` migrations, `120` unique tables**) |
| **Service Binaries** | `tf-event-worker`, `tf-research-worker`, `tf-market-ingestor`, `tf-api-gateway` |
| **Scaffold Baseline** | `rust-app-scaffold v1.2.3` (`edition = "2024"`, `resolver = "3"`, `rust-version = "1.95"`, `[workspace.lints.rust] unsafe_code = "forbid"`) |
| **Profitability Pillars** | [Solo Profitability Mission](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) — **(B) Cost & Tax Leakage**, **(C) Capital Survival**, **(D) Solo-Ops Automation (`<= 15 min/day`)** |
| **Verification Gates** | `SQLSTATE 23P01` overlap block, `2020–2030` US-DST exact table, `< 100 ns` `RulesSnapshot`, zero `sys.*` steal, `< 2 s` P0 direct-fire, `0` leaked secrets, `0` PIT leaks, `0` SSRF/path escapes |

---

## 1. Purpose, Scope, Out-of-Scope, Preconditions & v2+ Deferrals

### 1.1 Purpose (Simplified English)
This deep sub-specification locks every SQL constraint, binary layout, regex rule, concurrency lock, security check, and mathematical formula for TrueFill's four Phase 1 platform spine components:
1. **[C10](../components/C10_bitemporal_market_rules_ledger.md):** Bi-temporal PostgreSQL 17 market rules ledger (`m0007` + **`m0024`** — `18` migrations, `120` unique tables), **`2021–2026+` historical corpus (`< 25 MB` permanent, Budget 2026 STT `0.05%/0.15%`, Sep 1, 2025 Tue NSE / Thu BSE expiry, `NSE/FAOP/70616` lots)**, **`18`-source autonomous circular watcher (`07:30 IST` + hourly)**, CAS/contiguous safe windows, `2020–2030` US-DST MCX close table, exact corporate-action adjustment math, `tf-core::time` migration facade (`RUSTSEC-2026-0543` -> `jiff 1.1.1`; `app-*` stays on `chrono 0.4`), and `< 100 ns` `Arc<RulesSnapshot>` memory layout. See [SUB-C10-HIST-2021-2026](C10_historical_rules_2021_2026_and_auto_updater_spec.md).
2. **[C11](../components/C11_resumable_job_workflow_engine.md):** Crash-safe `app-jobs` claim SQL filtered by `&self.registry.kinds()` (S7 pitfall guard), fenced `lease_token` commit SQL, `JobStore::touch_lease(id)` heartbeat, `SELECT ... FOR UPDATE` cancel-vs-complete lock, stale recurring schedule recovery, all 8 `CheckpointCursor` schemas, DAG `HARD_BLOCK`/`DEGRADED_CONTINUE` FSM, **`07:30 IST` + hourly `18`-source circular watcher**, **`08:45:00 IST` `sys.premarket_risk_derive`**, **`15:05/15:00/22:55 IST` hard auto-flat jobs**, and `08:40`/`08:45 IST` Lane 3 preemption.
3. **[C12](../components/C12_notification_alerting_engine.md):** 8-class `SecretScrubber` -> `RedactedText` rules (regex + Shannon entropy), P0 `< 2 s` in-memory direct-fire cascade (`Telegram -> PWA -> ntfy -> Email`), `300 s` single-use Telegram HMAC nonce protocol, and Alertmanager v4 label mapping.
4. **[C13](../components/C13_medallion_data_pipeline.md):** Bronze `.bin.zst` frame header/footer (`3 × 112 KiB` `zstd 0.13` dicts, `host_probe`-scaled `7d`/`14d`/`30d`), `80%` emergency spill WAL, JetStream ACK-after-commit (`WritePool<PendingEvent>`), Silver **`CompactL5Codec` (`ticks_l5_compact_v2`)** Parquet (`~5.80 B/row`, `~44×` under `ZSTD(9)` hot / `ZSTD(15)` cold, `FLAG_SUBTICK_EXACT = 0x0020`), **Gold feature virtualization (`0 B` on disk for rolling indicators) + `Float16` (`2 B` + `BYTE_STREAM_SPLIT` + `ZSTD(15)`) non-monetary analytics (`Int64` paise/`Price(i64)` strictly untouched)**, **Honest Top-20 Intraday Storage Budget (`ADR-C13-07`: `~15.0 GB/yr` live capture / `~29 GB` 5-yr bootstrap / `<= 45 GB` cap on `256 GB` SSD, zero CAS/overnight ticks stored, `2021–2024` cold 1m OHLCV `~14.0 GB` with on-the-fly Black-76 L5 = `0 GB`, `< 25 MB` rules corpus, `< 120 MB/yr` permanent PG metadata)**, `DQ-01..DQ-07` exact thresholds, `ASOF JOIN` PIT proof, BLAKE3 Merkle `dataset_snapshot_hash`, dial-time `reqwest::dns::Resolve` SSRF validator (S8 pitfall), `path.ancestors()` canonical prefix check (S8 pitfall), and pluggable zero-lock-in **`StorageRemoteProfile`** (`usb_vault_crypt` `/Volumes/TrueFillVault` + optional `gdrive_ultra_crypt`).

### 1.2 Explicit Scope vs Out-of-Scope
| In Scope (This Sub-Spec) | Out of Scope (Owning Spec) |
|---|---|
| Exact `m0007` DDL, `EXCLUDE USING gist` overlap math, `2020–2030` US-DST table, rational corp-action math, `tf-core::time` facade, `Arc<RulesSnapshot>` binary layout | Broker WebSocket wire decoding and Black-76 pricing ([C01](C01_broker_wire_protocols_and_black76_math.md)) |
| Exact `app-jobs` SQL (`SKIP LOCKED` with `registry.kinds()`, fencing, heartbeat, cancel-vs-complete lock, recurring recovery), 8 cursor schemas, DAG FSM, Lane 3 preemption | Live order execution FSM and L5 fill simulation ([C02](C02_oms_fsm_l5_simulator_and_stp_proofs.md)) |
| Exact `SecretScrubber` 8 classes + entropy gate, P0 direct-fire cascade, Telegram `300 s` HMAC nonce protocol, Alertmanager v4 label map | OpenBao Ed25519 cert wire format and C19 `FLATTEN_ALL` ([C18/C19](C18_C19_governance_crypto_and_flatten_protocol.md)) |
| Exact Bronze `.bin.zst` layout (`3 × 112 KiB` dicts, `7d`/`14d`/`30d`), `80%` spill WAL, `WritePool<PendingEvent>`, `CompactL5Codec` v2 (`~44×`, `ZSTD(9/15)`), zero materialized synth L5, `DQ-01..07`, PIT proof, Merkle hash, SSRF DNS resolver, `path.ancestors()`, `StorageRemoteProfile` drill | Apple Silicon `16_384 B` Metal/AMX kernels, `host_probe` unknown-host scaling, and Chaos Drills `D01..D14` ([C15/C20](C15_C20_apple_silicon_and_chaos_drills_spec.md)) |

### 1.3 Verified Preconditions
| ID | Component | Precondition | Startup / Runtime Verification | Fail-Closed Action |
|---|---|---|---|---|
| `PRE-SUB-01` | C10 | PostgreSQL 17 has `btree_gist`, `vector`, `pg_duckdb` installed (`m0007`) | `SELECT extname FROM pg_extension WHERE extname = 'btree_gist'` | Abort boot (`EX_CONFIG`, exit `78`); zero rule writes without GiST exclusion |
| `PRE-SUB-02` | C10 | `tf-core::time` resolves `America/New_York` DST shifts for `2020–2030` | Boot self-test asserts `2026-03-08 -> 23:30 IST` and `2026-11-01 -> 23:55 IST` | Abort boot; prevents silent 25-minute MCX evening gap |
| `PRE-SUB-03` | C11 | Worker registers explicit non-empty `job_kind` allowlist (`&self.registry.kinds()`) | Boot assertion `assert!(!registry.kinds().is_empty())` and rejects `sys.*` prefix | Reject boot; never steal scaffold `sys.*` maintenance jobs |
| `PRE-SUB-04` | C12 | `SecretScrubber` passes 12-canary boot test and `>= 2` P0 channels configured | Runs `SCRUB-01..08` + entropy test on 12 canaries; checks `notification_routes` | Abort boot on canary leak (`EX_SOFTWARE`); block green readiness on single P0 channel |
| `PRE-SUB-05` | C13 | NVMe mount writable, `>= 15.0%` free, orphan `*.tmp` swept, spill WAL replayed | `statvfs()` + `_staging/.probe` + `PRE-C13-03` sweep before serving | Pause C11 Lane 3 at `< 15.0%`; emit C12 `P0` alert |
| `PRE-SUB-06` | C13 | Outbound connector uses `SsrfSafeResolver` + `Envoy` proxy (`:3128`) | Boot check binds `reqwest::ClientBuilder::dns_resolver(Arc::new(SsrfSafeResolver))` | Reject non-allowlisted or private/loopback/metadata IP at dial time |

### 1.4 Intentional v2+ Deferrals (Zero v1 Omissions)
| Deferred Item | Reason Deferred to v2+ | Built-In v1 Extension Hook |
|---|---|---|
| LLM PDF exchange circular parser | Ambiguous footnotes cannot auto-mutate live statutory rules | Manual override API accepts `draft_source: "OPERATOR" \| "LLM_DRAFT"` (TOTP mandatory) |
| Distributed multi-node Temporal/Airflow replacement | Single-host PG17 `SKIP LOCKED` handles `>= 500` queued jobs at `< 5 ms` p99 | `jobs.worker_id` stores `{hostname}:{service}:{pid}` for future horizontal scaling |
| SMS / automated voice failover (`Twilio` / `Exotel`) | Keeps v1 fixed messaging cost at zero | `ChannelKind::SmsTwilio` and `ChannelKind::VoiceExotel` plug into `ChannelSender` |
| External OLAP cluster (`ClickHouse` / `Iceberg`) | Embedded `datafusion 56.0.0` + `ZSTD(9)` Parquet scans `15M` rows in `< 500 ms` on NVMe | `LakehouseQueryEngine` trait and `lakehouse_partitions` Iceberg-compatible manifest columns |

---

## 2. Canonical Cross-Cluster Dataflow Diagram

```mermaid
flowchart TB
  subgraph EX["External Feeds & Operator Edge"]
    FEED["NSE / BSE / MCX HTTP\n(SSRF Guarded Resolver + Envoy)"]
    TG["Telegram 2-Way Webhook\n(300s Single-Use HMAC Nonce)"]
    AM["Prometheus Alertmanager v4\n(/internal/alerts/alertmanager)"]
  end

  subgraph LAKEHOUSE_B["C13 Medallion Safety Pipeline"]
    BRZ["Bronze .bin.zst Archive\n(80% Ring -> Emergency Spill WAL)"]
    WP["WritePool of PendingEvent\n(JetStream ACK After Commit)"]
    SLV["Silver ZSTD-9 Parquet\n(128 MiB / 500k RG + DQ-01..07)"]
    GLD["Gold PIT ASOF JOIN\n(available_at_ts <= event_ts)"]
  end

  subgraph RULES_B["C10 Bi-Temporal Rules"]
    PG10["PG17 m0007 btree_gist\n(EXCLUDE USING gist)"]
    SNAP["Arc RulesSnapshot\n(BLAKE3 Hash, < 100 ns)"]
  end

  subgraph WORKFLOW_B["C11 Fenced Jobs Spine"]
    CLAIM["SKIP LOCKED Claim SQL\n(Filter: registry.kinds()!)"]
    DAG["DAG FSM + 8 Cursors\n(HARD_BLOCK | DEGRADED_CONTINUE)"]
    PRE["Lane 3 Preemption\n(08:40 / 08:45 IST, 30s -> 40s KILL)"]
  end

  subgraph ALERT_B["C12 Redacted Alerts"]
    SCRUB["8-Class SecretScrubber\n(RedactedText Newtype)"]
    P0["P0 Direct-Fire Cascade\n(TG -> PWA -> ntfy -> Email < 2s)"]
  end

  FEED --> BRZ
  BRZ --> WP --> SLV --> GLD
  FEED --> PG10 --> SNAP
  SNAP --> DAG
  CLAIM --> DAG --> PRE
  PRE -. "PAUSE_LANE" .-> SLV
  AM --> SCRUB
  TG --> SCRUB
  DAG --> SCRUB
  SLV --> SCRUB
  SCRUB --> P0

  classDef ext fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef stor fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef proc fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class FEED,TG,AM ext
  class CLAIM,WP,SCRUB gate
  class BRZ,SLV,PG10 stor
  class SNAP,GLD ok
  class P0,PRE err
  class DAG proc
```

---

## 3. C10 — Bi-Temporal Market Rules, US-DST, Corp-Action Math, `tf-core::time` & `< 100 ns` Snapshot

### 3.1 PostgreSQL 17 `btree_gist` `[)` `TSTZRANGE` Exclusion Constraints (`m0007`)
Migration `crates/app-migrations/src/m0007_tf_extensions_and_bitemporal_rules.rs` (anchored at `FACTORY_ANCHOR`) installs `btree_gist`, `vector`, and `pg_duckdb`, then enforces half-open `[)` non-empty UTC `TSTZRANGE` intervals across **all 6 exclusion constraints** covering the 11 C10 tables:

```sql
CREATE EXTENSION IF NOT EXISTS btree_gist;
CREATE EXTENSION IF NOT EXISTS vector;
CREATE EXTENSION IF NOT EXISTS pg_duckdb;

-- Shared canonical invariant enforced on every bi-temporal range column r:
--   CHECK (NOT isempty(r) AND lower_inc(r) AND NOT upper_inc(r))
-- Half-open [start, end) means adjacent periods [T1, T2) and [T2, T3) NEVER overlap,
-- while any overlap on BOTH valid_range AND known_range throws SQLSTATE 23P01 (exclusion_violation).
```

| # | Table (`m0007`) | Constraint Name | Exact `EXCLUDE USING gist` Equality Keys + Range Columns |
|---|---|---|---|
| `1` | `market_holidays` | `ex_holidays_no_overlap` | `(exchange WITH =, segment WITH =, trading_date WITH =, known_range WITH &&)` |
| `2` | `broker_session_windows` | `ex_broker_win_no_overlap` | `(broker_id WITH =, exchange WITH =, segment WITH =, valid_range WITH &&, known_range WITH &&)` |
| `3` | `bitemporal_contract_rules` | `ex_contract_rules_no_overlap` | `(exchange WITH =, segment WITH =, underlying WITH =, rule_kind WITH =, valid_range WITH &&, known_range WITH &&)` |
| `4` | `bitemporal_fee_schedules` | `ex_fee_sched_no_overlap` | `(exchange WITH =, segment WITH =, instrument_kind WITH =, side WITH =, fee_kind WITH =, valid_range WITH &&, known_range WITH &&)` |
| `5` | `bitemporal_tax_rules` | `ex_tax_rules_no_overlap` | `(rule_scope WITH =, tax_rule_kind WITH =, valid_range WITH &&, known_range WITH &&)` |
| `6` | `symbol_lineage` | `ex_symbol_lineage_no_overlap` | `(exchange WITH =, symbol WITH =, valid_range WITH &&, known_range WITH &&)` |

Companion non-exclusion tables in `m0007` (totaling `11` tables): `market_session_slots` (FK cascade on `market_holidays`, `CHECK (open_ist < mis_warn_ist AND mis_warn_ist <= mis_cutoff_ist AND mis_cutoff_ist < close_ist)`), `surveillance_lists` (`PK (trading_date, exchange, symbol, flag)`), `corporate_actions` (`CHECK (ratio_num > 0 AND ratio_den > 0 AND demerged_cost_bps BETWEEN 0 AND 10000)`), `grandfathered_fmv_20180131` (`PK isin ~ '^IN[A-Z0-9]{10}$'`, `CHECK (fmv_high_1e4 > 0)`), and `circular_impact_reports` (`UNIQUE (rule_id, milestone)` for `T-7d`, `T-3d`, `T-1d`).

**Atomic Superseding Write Transaction (Amending a Future Circular):**
```sql
-- Executes inside one ACID transaction alongside app-audit row insertion.
-- Never DELETE or overwrite known_range in place!
WITH closed AS (
    UPDATE bitemporal_contract_rules
    SET known_range = tstzrange(lower(known_range), $now_utc, '[)')
    WHERE rule_id = $old_rule_id
      AND upper(known_range) = 'infinity'::timestamptz
    RETURNING rule_id
)
INSERT INTO bitemporal_contract_rules (
    rule_id, exchange, segment, underlying, rule_kind, value_json,
    valid_range, known_range, source_ref, override_by, override_reason
)
SELECT
    $new_rule_id, $exchange, $segment, $underlying, $rule_kind, $value_json,
    tstzrange($valid_from, $valid_until, '[)'),
    tstzrange($now_utc, 'infinity'::timestamptz, '[)'),
    $source_ref, $override_by, $override_reason
FROM closed;
-- Zero rows inserted if another operator concurrently superseded $old_rule_id.
-- Overlapping valid_range against any other live row aborts with SQLSTATE 23P01 -> HTTP 409.
```

### 3.2 `America/New_York` US-DST MCX `23:30` / `23:55 IST` Transition Table (`2020–2030`)
MCX `COM` (Bullion, Energy, Metals) evening close shifts automatically based on the `America/New_York` UTC offset evaluated at **`17:00:00 IST` (`11:30:00 UTC`)** on each trading date:
- **US EDT (`UTC-4`, `-14_400 s`):** Evening `17:00:00–23:30:00 IST` (`84_600 s`), `MIS_WARNING` `23:05:00 IST`, `MIS_CUTOFF` `23:15:00 IST`, C11 `MCX_CLOSE+10m` = `23:40:00 IST` (same date), C13 Updater #3 `MCX_CLOSE+15m` = `23:45:00 IST`.
- **US EST (`UTC-5`, `-18_000 s`):** Evening `17:00:00–23:55:00 IST` (`86_100 s`), `MIS_WARNING` `23:30:00 IST`, `MIS_CUTOFF` `23:40:00 IST`, C11 `MCX_CLOSE+10m` = `00:05:00 IST` (next calendar day), C13 Updater #3 `MCX_CLOSE+15m` = `00:10:00 IST`.
- **Transition Moment:** Spring-forward fires on the 2nd Sunday of March at `07:00 UTC` (`12:30 IST`, `5.5 h` before `17:00 IST`); fall-back fires on the 1st Sunday of November at `06:00 UTC` (`11:30 IST`, `5.5 h` before `17:00 IST`). Monday always opens on the new close time.

| Year | Spring-Forward Sunday (EDT `-14_400 s` -> `23:30 IST`) | First Weekday at `23:30 IST` | Fall-Back Sunday (EST `-18_000 s` -> `23:55 IST`) | First Weekday at `23:55 IST` |
|---|---|---|---|---|
| `2020` | `2020-03-08` (`12:30 IST`) | `2020-03-09` (Mon) | `2020-11-01` (`11:30 IST`) | `2020-11-02` (Mon) |
| `2021` | `2021-03-14` (`12:30 IST`) | `2021-03-15` (Mon) | `2021-11-07` (`11:30 IST`) | `2021-11-08` (Mon) |
| `2022` | `2022-03-13` (`12:30 IST`) | `2022-03-14` (Mon) | `2022-11-06` (`11:30 IST`) | `2022-11-07` (Mon) |
| `2023` | `2023-03-12` (`12:30 IST`) | `2023-03-13` (Mon) | `2023-11-05` (`11:30 IST`) | `2023-11-06` (Mon) |
| `2024` | `2024-03-10` (`12:30 IST`) | `2024-03-11` (Mon) | `2024-11-03` (`11:30 IST`) | `2024-11-04` (Mon) |
| `2025` | `2025-03-09` (`12:30 IST`) | `2025-03-10` (Mon) | `2025-11-02` (`11:30 IST`) | `2025-11-03` (Mon) |
| `2026` | `2026-03-08` (`12:30 IST`) | `2026-03-09` (Mon) | `2026-11-01` (`11:30 IST`) | `2026-11-02` (Mon) |
| `2027` | `2027-03-14` (`12:30 IST`) | `2027-03-15` (Mon) | `2027-11-07` (`11:30 IST`) | `2027-11-08` (Mon) |
| `2028` | `2028-03-12` (`12:30 IST`) | `2028-03-13` (Mon) | `2028-11-05` (`11:30 IST`) | `2028-11-06` (Mon) |
| `2029` | `2029-03-11` (`12:30 IST`) | `2029-03-12` (Mon) | `2029-11-04` (`11:30 IST`) | `2029-11-05` (Mon) |
| `2030` | `2030-03-10` (`12:30 IST`) | `2030-03-11` (Mon) | `2030-11-03` (`11:30 IST`) | `2030-11-04` (Mon) |

MCX `AGRI` remains fixed at `17:00:00 IST` (`61_200 s`) year-round (`MIS_WARNING 16:35`, `MIS_CUTOFF 16:45`).

### 3.3 Corporate-Action Rational Adjustment Formulas (Exact `i128` Arithmetic)
All price inputs use canonical `Price(i64)` (`1e-4` INR), tax totals use `Paise(i64)` (`1e-2` INR), and ratios remain exact rational pairs `(num: u128, den: u128)` before a single final half-up tick/unit round:

| Action Type | Exact Rational Factor $F = \frac{N}{D}$ | Equity Back-Adjusted Price & Qty | F&O Strike $K_{\text{new}}$ & Lot $L_{\text{new}}$ | C21 FIFO Cost Basis & Date Rule |
|---|---|---|---|---|
| **`SPLIT`** (`old_fv : new_fv`, e.g. `10:2`) | $N = \text{ratio\_num},\; D = \text{ratio\_den}$ (e.g. `10/2 = 5/1`) | $P_{\text{adj}} = \text{round\_half\_up}\!\left(\frac{P_{\text{raw}} \cdot D}{N}\right)$, $Q_{\text{adj}} = \left\lfloor \frac{Q_{\text{raw}} \cdot N}{D} \right\rfloor$ | $K_{\text{new}} = \text{round\_tick}\!\left(\frac{K_{\text{old}} \cdot D}{N}\right)$, $L_{\text{new}} = \text{round}\!\left(\frac{L_{\text{old}} \cdot N}{D}\right)$ | Cost/share scaled by $D/N$; total lot cost conserved (`0 Paise` delta); original `buy_date` preserved |
| **`BONUS`** (`bonus_num : held_den`, e.g. `1:1`) | $N = \text{ratio\_num} + \text{ratio\_den},\; D = \text{ratio\_den}$ (e.g. `2/1`) | Same exact formula as `SPLIT` | Same exact formula as `SPLIT` | Original lot retains `cost_basis` & `buy_date`; bonus shares create new lot with `cost = 0 Paise` & `buy_date = ex_date` (IT Act Sec 55(2)(aa)(iiia)) |
| **`EXTRA_DIV`** (SEBI threshold: $100 \cdot D_{\text{div}} \ge T \cdot P_{\text{close\_decl}}$; $T = 2$ from Jun 2022, $T = 5$ prior) | Total-return EQ divisor $F_{\text{div}} = \frac{P_{\text{cum}} - D_{\text{div}}}{P_{\text{cum}}}$ | $P_{\text{adj}} = \text{round\_half\_up}\!\left(\frac{P_{\text{raw}} \cdot (P_{\text{cum}} - D_{\text{div}})}{P_{\text{cum}}}\right)$ | Options: $K_{\text{new}} = \max\!\left(\text{tick},\; \text{round\_tick}(K_{\text{old}} - D_{\text{div}})\right)$; Futures: $F_{\text{base,new}} = F_{\text{settle,prev}} - D_{\text{div}}$; **$L_{\text{new}} = L_{\text{old}}$** | Cash dividend taxed as Income from Other Sources (no FIFO cost change) |
| **`ORDINARY_DIV`** ($< T\%$) | Unadjusted (`1/1`) | Optional total-return series only | Unchanged | Cash dividend taxed at slab |
| **`RENAME`** (`ZOMATO -> ETERNAL`) | Unchanged (`1/1`) | Unchanged; resolves to same `entity_id` | Unchanged; resolves to same `entity_id` | Unbroken FIFO lot chain across ticker rename |
| **`DEMERGER`** (Sec 47(vid)) | Parent bps $10000 - b$, Child bps $b = \text{demerged\_cost\_bps} \in [0..10000]$ | Parent price uses exchange discovery ratio | Per circular | Parent lot cost $= \left\lfloor \frac{C \cdot (10000 - b)}{10000} \right\rfloor$; Child lot on `target_isin` gets $C - C_{\text{parent}}$ (exact `0 Paise` conservation!), preserving original `buy_date` |
| **Sec 112A Grandfathering** (`buy_date < 2018-02-01`) | Lookup `grandfathered_fmv_20180131(isin).fmv_high_1e4` | N/A | N/A | $\text{Cost}_{\text{eff}} = \max\!\left(\text{Cost}_{\text{actual}},\; \min(\text{SalePrice},\; \text{FMV}_{2018-01-31})\right)$ |

### 3.4 `tf-core::time` Facade (`RUSTSEC-2026-0543` -> `jiff 1.1.1` Migration Path)
To keep `rust-app-scaffold v1.2.3`'s `chrono 0.4` compatibility (used by `app-*` crates) while mitigating **`RUSTSEC-2026-0543`** (timezone/parsing hardening advisory) and enabling a 1-file upgrade to **`jiff 1.1.1`** for TrueFill domain logic:
1. **Strict Import Ban (`crates/arch-tests`):** Zero domain crates (`tf-rules`, `tf-kernel`, `tf-oms`, `tf-rms`, `tf-lakehouse`, `tf-tax`) may import `chrono_tz` or call `chrono::DateTime::parse_from_str` directly. All imports route through `crates/tf-core/src/time.rs`.
2. **Hardened Fixed-Format Parsing (Default Feature):** Rejects arbitrary RFC-2822/named-offset strings. Accepts strictly `YYYY-MM-DD` (exact 10 ASCII bytes), `YYYYMMDD` (exact 8 ASCII digits), or checked `i64` Unix nanoseconds inside `[2000-01-01..=2099-12-31]`.
3. **One-File `jiff 1.1.1` Swap (`--features time-jiff`):**

```rust
// crates/tf-core/src/time.rs — exact public contract unchanged across backends
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(transparent)]
pub struct UtcNanos(pub i64);

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct TradingDate { pub year: i16, pub month: u8, pub day: u8 }

#[inline]
pub fn mcx_evening_close_ist_sec(date: TradingDate) -> u32 {
    let probe_utc_sec = ist_to_utc_sec(date, 17 * 3600); // 17:00:00 IST == 11:30:00 UTC
    let ny_offset_sec = ny_utc_offset_sec(probe_utc_sec);
    if ny_offset_sec == -14_400 { 84_600 } else { 86_100 } // EDT: 23:30 IST | EST: 23:55 IST
}

#[cfg(not(feature = "time-jiff"))]
fn ny_utc_offset_sec(utc_sec: i64) -> i32 {
    use chrono::Offset;
    use chrono_tz::America::New_York;
    chrono::DateTime::from_timestamp(utc_sec, 0)
        .map(|dt| dt.with_timezone(&New_York).offset().fix().local_minus_utc())
        .unwrap_or(-18_000) // Fail-conservative EST (wider close) if out-of-range
}

#[cfg(feature = "time-jiff")]
fn ny_utc_offset_sec(utc_sec: i64) -> i32 {
    jiff::Timestamp::from_second(utc_sec)
        .map(|ts| ts.to_zoned(jiff::tz::TimeZone::get("America/New_York").expect("bundled IANA")).offset().seconds())
        .unwrap_or(-18_000)
}
```
*(In production builds, the `jiff::tz::TimeZone::get` static lookup uses `once_cell` initialized in `PRE-SUB-02` with zero runtime `expect()` per workspace lint policy.)*

### 3.5 `< 100 ns` Immutable `Arc<RulesSnapshot>` Memory Layout
- **Zero-Lock Read Path:** Stored inside `arc_swap::ArcSwap<RulesSnapshot>` in `tf-trading-engine`, `tf-market-ingestor`, and `tf-research-worker`. Updating on NATS `tf.rules.snapshot.updated` swaps one pointer atomically via C09 Priority `4` (`KernelEvent::RulesSpanUpdate`).
- **Sorted Contiguous Flat Vectors (Zero `HashMap`, Zero Heap Allocs on Lookup):**
  - `contract_keys: Box<[ContractKey]>` sorted by `(exchange: u8, segment: u8, underlying_id: u32, rule_kind: u8, valid_start_ns: i64, known_start_ns: i64)` with parallel `contract_ranges: Box<[BiTempSpan]>` (`valid_end_ns: i64`, `known_end_ns: i64`, `value_idx: u32`).
  - `fee_rows: Box<[FeeSpanRow]>` (`24 bytes` cache-dense packed struct), `tax_rows: Box<[TaxSpanRow]>`, `holidays: Box<[HolidayEntry]>`, `broker_windows: Box<[BrokerAmoRow]>`, `ban_bitmap: Box<[u64]>` indexed by compact `symbol_id` per active date, `entity_lineage: Box<[LineageRow]>`, `fmv_2018: Box<[(Isin12, i64)]>` sorted lexicographically.
- **Exact Memory Budget & Lookup Latency Proof:**
  - `50,000` 10-year rule rows × `~64 B` average = **`~3.2 MiB`** active arrays (`< 32 MiB` hard ceiling including `symbol_id` string arena and `circular_impact` cache).
  - Binary search `partition_point` over `50,000` entries performs `ceil(log2(50_000)) = 16` integer comparisons inside L2 cache (`~20–35 ns` p50, **`< 100 ns` p99**).
- **Deterministic 32-Byte BLAKE3 `rules_snapshot_hash`:**
  `blake3("TF_RULES_SNAP_V1\0" || schema_ver_u16_le || canonical_bytes(all sorted arrays))` — identical across macOS ARM64 and Linux x86_64, pinned verbatim into C09 WAL checkpoints, C13 `lakehouse_snapshots`, C14 fingerprints, and C18 dossiers.

---

## 4. C11 — Fenced `app-jobs` SQL, 8 `CheckpointCursor` Schemas, DAG FSM & Lane 3 Preemption

### 4.1 Atomic `SKIP LOCKED` Claim SQL (**S7 Scaffold Pitfall: Never Steal `sys.*` Jobs!**)
**S7 Pitfall Guard:** `rust-app-scaffold`'s shared `jobs` table may hold internal scaffold maintenance jobs (`sys.audit_prune`, `sys.webhook_gc`, `sys.session_sweep`). Any worker that claims solely by `lane = ANY($1)` will accidentally **steal and fail `sys.*` jobs** it has no handler registered for, exhausting their retries into `job_dlq`! Therefore, **every claim query MUST bind `&self.registry.kinds()` as `$5::TEXT[]`**:

```sql
-- crates/app-jobs/src/schema.rs :: JobStore::claim_next(&self, allowed_lanes, nvme_low, worker_id, lease_secs)
-- `$5` MUST be `&self.registry.kinds()` (validated non-empty and excluding 'sys.%' for domain workers).
WITH candidate AS (
    SELECT job_id
    FROM jobs
    WHERE lane = ANY($1::SMALLINT[])
      AND job_kind = ANY($5::TEXT[])                         -- S7 GUARD: prevents stealing sys.* or foreign jobs!
      AND state IN ('QUEUED', 'RETRYING')
      AND pause_requested = FALSE
      AND cancel_requested = FALSE
      AND run_after <= NOW()
      AND ($2::BOOLEAN = FALSE OR requires_nvme_headroom = FALSE)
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
    lease_expires_at = NOW() + make_interval(secs => $4::INT), -- default 90 s
    updated_at       = NOW()
FROM candidate
WHERE j.job_id = candidate.job_id
RETURNING j.*;
```

### 4.2 Fenced `lease_token` Commit, `JobStore::touch_lease(id)` Heartbeat & Cancel-vs-Complete Lock
```sql
-- 1. Fenced Mid-Job Checkpoint Commit (0 rows => LeaseLostError; worker aborts immediately!)
UPDATE jobs
SET checkpoint_json  = $2::JSONB,
    progress_pct     = $3::NUMERIC(5,2),
    heartbeat_at     = NOW(),
    lease_expires_at = NOW() + make_interval(secs => $4::INT),
    updated_at       = NOW()
WHERE job_id      = $1::UUID
  AND state       = 'RUNNING'
  AND lease_token = $5::BIGINT
RETURNING pause_requested, cancel_requested, lease_token;

-- 2. JobStore::touch_lease(id, lease_token, lease_secs) — called every 30 s (<= 1/3 of 90 s lease!)
UPDATE jobs
SET heartbeat_at     = NOW(),
    lease_expires_at = NOW() + make_interval(secs => $3::INT),
    updated_at       = NOW()
WHERE job_id      = $1::UUID
  AND state       = 'RUNNING'
  AND lease_token = $2::BIGINT
RETURNING pause_requested, cancel_requested;
-- If 0 rows returned OR pause_requested/cancel_requested = TRUE, heartbeat task signals CancellationToken immediately.
```

**Cancel-vs-Complete Race Lock (`SELECT ... FOR UPDATE`):**
Both `cancel_job(job_id)` and `complete_job(job_id, lease_token)` serialize on the exact same row lock before mutating terminal state:
```sql
-- Inside explicit BEGIN ... COMMIT transaction:
SELECT state, lease_token, worker_id
FROM jobs
WHERE job_id = $1::UUID
FOR UPDATE;

-- Case A: complete_job checks:
--   IF row.state != 'RUNNING' OR row.lease_token != $expected_token THEN ROLLBACK + return LeaseLostOrCancelled
--   ELSE UPDATE jobs SET state = 'SUCCEEDED', progress_pct = 100.00, worker_id = NULL, updated_at = NOW() WHERE job_id = $1;

-- Case B: cancel_job checks:
--   IF row.state IN ('SUCCEEDED', 'DEAD_LETTER', 'CANCELLED', 'SKIPPED_HOLIDAY') THEN return AlreadyTerminal(row.state)
--   ELSE IF row.state = 'RUNNING' THEN UPDATE jobs SET state = 'CANCELLED', pause_requested = TRUE, lease_token = lease_token + 1, worker_id = NULL, updated_at = NOW() WHERE job_id = $1;
--   ELSE UPDATE jobs SET state = 'CANCELLED', updated_at = NOW() WHERE job_id = $1;
-- Incrementing lease_token on cancel guarantees the exiting worker's final fenced write sees 0 rows!
```

### 4.3 Recurring `interval` / `cron` Stale Recovery Rule
When the host wakes from sleep or `tf-event-worker` restarts after a crash:
1. **Stale `RUNNING` Lease Reaper (Every `15 s`):** Scans `idx_jobs_stale_lease` for `state = 'RUNNING' AND NOW() > lease_expires_at`.
   - If `consecutive_crashes + 1 >= poison_pill_crash_limit` (`3`): moves atomically to `DEAD_LETTER`, inserts `job_dlq (poison_pill = TRUE)`, emits C12 `P1` (Lanes 1–2) or `P3` (Lane 3).
   - Else: increments `consecutive_crashes`, sets `state = 'RETRYING'`, clears `worker_id`, schedules `run_after = NOW() + min(300, 2^attempt * 2) + uniform(0..1.0) s`.
2. **Stale Recurring Schedule Catch-Up Rule:** Compares `last_fired_at` against `RulesCalendar::next_fire_utc(spec, last_fired_at)`:
   - **`COALESCE_LATEST`** (daily syncs, compaction, backups, Pre-Market DAG): collapses all missed fires into **exactly 1** enqueue anchored to the latest trading date; idempotency key `"{schedule_id}:{latest_date_ist}"` prevents double-enqueues (`SQLSTATE 23505` -> HTTP `200 deduplicated: true`).
   - **`RUN_EACH`** (C08 post-exit `+5m..Expiry` horizons, tick backfills): enqueues every distinct missed fire up to a hard storm cap of `24` missed intervals; excess intervals emit C12 `P1` for operator review.
   - **Holiday Short-Circuit:** If `C10` marks the resolved date `FULL_HOLIDAY` for the trigger's exchange, inserts terminal row `SKIPPED_HOLIDAY` (advancing `last_fired_at`) without spawning workers.

### 4.4 All 8 Exact `CheckpointCursor` Schemas (`<= 65_536 B` JSON Cap)
Tagged enum `#[serde(tag = "job_type", rename_all = "snake_case")] pub enum CheckpointCursor` (`advances_past(&prev)` gates poison-pill classification; `#[serde(deny_unknown_fields)]` rejects schema drift):

| # | Variant (`job_type`) | Exact Rust Fields & Types | Unit Commit Cadence | Default Lane |
|---|---|---|---|---|
| `1` | `backfill` | `schema_version: u16, broker: BrokerId, instrument: InstrumentKey, last_completed_date: NaiveDate, last_event_ts_ns: i64, rows_written: u64` | Every `1` trading day or `50_000` rows | Lane 2 |
| `2` | `compaction` | `schema_version: u16, tier: MedallionTier, partition_date: NaiveDate, last_parquet_file: String, files_compacted: u32, bytes_written: u64` | Every `1` compacted shard file | Lane 2 |
| `3` | `backtest_opt_sweep` | `schema_version: u16, study_id: Uuid, trial_cursor: u64, total_trials: u64, best_trial_id: Option<u64>, best_sharpe_1e4: i64` | Every `25` trials or `30 s` | Lane 3 |
| `4` | `discovery` | `schema_version: u16, campaign_id: Uuid, generation: u32, candidate_cursor: u64, total_candidates: u64, passed_gauntlet: u32, global_trial_n_snapshot: u64` | Every `1` generation micro-batch (`<= 60 s`) | Lane 3 |
| `5` | `ml_training` | `schema_version: u16, model_family: String, fold_idx: u16, total_folds: u16, epoch: u32, best_val_brier_1e6: i64, temp_weights_path: String` | Every `1` epoch (`fsync` temp weights first!) | Lane 3 |
| `6` | `ledger_post_exit` | `schema_version: u16, last_decision_id: Uuid, horizon_code: String, processed_decisions: u64, total_decisions: u64` | Every `100` evaluated decisions | Lane 2 |
| `7` | `autofactory_auto_factory` | `schema_version: u16, campaign_id: Uuid, stage_num: u8, stage_item_cursor: u64, survivors_count: u32, shadow_promoted_count: u32` | Every stage boundary or `50` items | Lane 3 |
| `8` | `tax_reconcile` | `schema_version: u16, pan_entity_id: Uuid, fy_label: String, broker: BrokerId, last_fill_seq: i64, reconciled_paise: Paise, diff_records_flagged: u32` | Every `500` fills committed | Lane 2 |

Any serialized cursor `> workflow.checkpoint.max_payload_bytes` (`65_536 B`) fails validation *before* PostgreSQL write (`CheckpointTooLargeError`), preventing TOAST bloat. Incompatible `schema_version` upgrades quarantine to `job_dlq` (`CHECKPOINT_SCHEMA_MISMATCH`) rather than resetting progress to zero.

### 4.5 DAG `HARD_BLOCK` / `DEGRADED_CONTINUE` FSM & Lane 3 Preemption Timeline
```mermaid
stateDiagram-v2
  [*] --> WaitingDeps : DAG inserted (Kahn cycle-checked)
  WaitingDeps --> SkippedHoliday : C10 FULL_HOLIDAY short-circuit
  WaitingDeps --> ReadyNode : All HARD_BLOCK parents SUCCEEDED
  WaitingDeps --> CancelledBlock : Any HARD_BLOCK parent DEAD_LETTER or CANCELLED
  ReadyNode --> RunningNode : SKIP LOCKED (registry.kinds() + lease_token++)
  RunningNode --> NodeSucceeded : Fenced final commit (100%)
  RunningNode --> NodeDegraded : DEGRADED_CONTINUE parent exhausted retries
  RunningNode --> NodeHardFail : HARD_BLOCK parent exhausted retries
  NodeDegraded --> ReadyNode : Mark broker OFFLINE + C12 P0, healthy siblings continue
  NodeHardFail --> CancelledBlock : Halt downstream -> DAG state FAILED + C12 P0
  NodeSucceeded --> DagSucceeded : Zero degraded nodes
  NodeSucceeded --> DagDegradedOk : >=1 DEGRADED_CONTINUE node failed (e.g. 2/3 brokers)
  DagDegradedOk --> [*]
  DagSucceeded --> [*]
  CancelledBlock --> [*]
  SkippedHoliday --> [*]

  classDef init fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef run fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef deg fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class WaitingDeps,SkippedHoliday init
  class ReadyNode,RunningNode run
  class NodeDegraded warn
  class NodeHardFail,CancelledBlock err
  class NodeSucceeded,DagSucceeded ok
  class DagDegradedOk deg
```

**Exact Lane 3 Preemption Ladder:**
1. **`08:40:00 IST` (C17 Soft-Stop):** C17 stops queueing new overnight trials, drains active micro-batch, commits fenced cursor, frees Unified Memory.
2. **`08:45:00 IST` (`NSE_OPEN - 30m`, C11 Cooperative Pause) — OR Immediately at Any Hour on C15 `MEMORYPRESSURE_CRITICAL` / C13 `tf:lakehouse:disk:free_pct < 15.0`:**
   - `t = 0 s`: DB sets `pause_requested = TRUE` on all `RUNNING` Lane 3 rows; Core NATS publishes `PAUSE_LANE` on `tf.jobs.control.3`.
   - `t = 0..30 s` (`cooperative_grace_secs = 30 s`): Worker exits work loop cleanly, commits fenced cursor, sets `state = 'PAUSED'`, clears `worker_id` (typical yield `< 10 s`).
   - `t = 30 s`: Unresponsive subprocess receives **`SIGTERM`**.
   - `t = 40 s` (`+10 s`, `sigterm_to_sigkill_secs = 10 s`): Unresponsive subprocess receives **`SIGKILL`**; row marked `PAUSED` at last committed fenced cursor + C12 `P2` alert emitted.
3. **Resume Hysteresis:** Lane 3 resumes strictly when ALL hold: market closed (`NSE_CLOSE+15m` = `15:45 IST`), `tf:lakehouse:disk:free_pct >= 17.0%` (`min + 2.0%` hysteresis), AND C15 memory pressure `NORMAL` continuously for `30 s`.

---

## 5. C12 — 8-Class `SecretScrubber`, P0 Direct-Fire, Telegram Nonce & Alertmanager v4

### 5.1 8-Class `SecretScrubber` -> `RedactedText` (Regex + Shannon Entropy Rules)
`AlertEnvelope` fields accept **only** `RedactedText` (`ARCH-10` enforced by `crates/arch-tests`). `SecretScrubber::scrub(raw: &str) -> RedactedText` runs `SCRUB-01..08` in strict order, **followed by a Shannon entropy fallback** over opaque token assignments:

| Rule ID | Secret Class | Exact Regex / Detection Rule | Replacement Token |
|---|---|---|---|
| `SCRUB-01` | Bearer / JWT Tokens | `(?i)(bearer\s+)[A-Za-z0-9\-_]+\.[A-Za-z0-9\-_]+\.[A-Za-z0-9\-_]+` | `[REDACTED:JWT]` |
| `SCRUB-02` | OpenBao Root / Service Tokens | `\b(hvs\|hvb\|hvr\|s)\.[A-Za-z0-9]{20,120}\b` | `[REDACTED:OPENBAO_TOKEN]` |
| `SCRUB-03` | Telegram Bot Token | `\bbot[0-9]{8,12}:[A-Za-z0-9_-]{35}\b` | `[REDACTED:TG_BOT_TOKEN]` |
| `SCRUB-04` | Broker API Key / Secret / Access Token / HMAC Secret | `(?i)(api_key\|api_secret\|access_token\|enctoken\|client_secret\|webhook_secret\|hmac_secret)\s*[:=]\s*["']?[^\s"',}]{8,}["']?` | `$1=[REDACTED:SECRET]` |
| `SCRUB-05` | TOTP Base32 Seeds | `(?i)(totp_seed\|otp_secret\|base32_seed)\s*[:=]\s*["']?[A-Z2-7=]{16,64}["']?` | `$1=[REDACTED:TOTP_SEED]` |
| `SCRUB-06` | MPIN / PIN / Password / SMTP Pass | `(?i)(mpin\|pin\|password\|passwd\|smtp_pass)\s*[:=]\s*["']?[^\s"',}]{4,}["']?` | `$1=[REDACTED:CRED]` |
| `SCRUB-07` | Ed25519 / PEM Private Keys | `-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----` | `[REDACTED:PRIVATE_KEY]` |
| `SCRUB-08` | Indian PAN | `\b[A-Z]{5}[0-9]{4}[A-Z]\b` (masked outside explicit `C21` encrypted export logs) | `[REDACTED:PAN]` |
| `ENTROPY` | Unlabeled High-Entropy Secret Fallback | Token matches `^[A-Za-z0-9+/=_-]{24,}$` AND Shannon entropy $H(s) = -\sum_c p_c \log_2 p_c \ge 4.2$ bits/char AND is NOT a known UUID, hex SHA/BLAKE3 hash, or `InstrumentId` | `[REDACTED:HIGH_ENTROPY]` |

**Boot Canary Gate (`PRE-C12-04`):** Service refuses to start (`EX_SOFTWARE`) if any of 12 built-in synthetic canaries spanning `SCRUB-01..08` + `ENTROPY` survives unredacted.

### 5.2 P0 `< 2 s` In-Memory Direct-Fire Cascade & Escalation Loop
```mermaid
sequenceDiagram
  autonumber
  participant C19 as C19 Kill / Infra P0
  participant MEM as C12 In-Memory P0 Fast Listener
  participant TG as 1. Telegram (3000ms)
  participant PWA as 2. PWA Web Push
  participant NTFY as 3. ntfy Backup (5000ms)
  participant SMTP as 4. Email SMTP (5000ms)
  participant DB as PG17 + C11 Retry (Async)

  C19->>MEM: NATS Core tf.kill.latch or tf.alerts.emit.p0 (0s coalesce, quiet-hours bypassed)
  par Zero-DB-Blocking Primary Cascade
    MEM->>TG: HTTPS POST via Envoy :3128 (timeout 3000ms)
    MEM->>PWA: VAPID Web Push + Audio Siren (0ms conflation bypass)
  and Async Durable Audit
    MEM-->>DB: Persist notification + app-audit (buffers up to 10k RAM rows if PG down!)
  end
  alt Telegram Timeout (> 3000ms) or HTTP 5xx / 429
    MEM->>NTFY: Immediate Parallel Failover (< 5000ms total)
    MEM->>SMTP: Parallel TLS SMTP Failover (< 5000ms total)
  end
  loop Unacked Escalation (120s default; 30s floor for C19 residual flatten; max 10 repeats)
    MEM->>TG: [REPEAT k/10] Unacknowledged P0!
    MEM->>NTFY: Backup Escalation Repeat
  end
```
- **Exact Cascade Order:** `Telegram` -> `PWA Web Push` -> `ntfy` -> `Email (SMTP)`.
- **Offline Buffer Rule (`alert.offline.buffer_max_rows = 10_000`):** Evicts oldest `P3` rows first; **`P0` and `P1` are never dropped**.
- **Exhaustion Rule:** At `escalation_repeats == 10` (`20 min` default), sets `state = 'FAILED_EXHAUSTED'`, writes `app-audit`, sends one final summary email, and pins a persistent crimson banner in the UI header.

### 5.3 `300 s` Single-Use Telegram HMAC Nonce Protocol
Every inbound `POST /webhooks/v1/telegram` (alias: `POST /api/v1/webhooks/telegram`) validates:
1. Constant-time (`subtle::ConstantTimeEq`) match on header `X-Telegram-Bot-Api-Secret-Token` against OpenBao `secret/truefill/alert/channels/telegram`.
2. Numeric `i64` membership check on **both** `message.chat.id` AND `message.from.id` (`@username` strings banned). Failure returns empty `HTTP 200`, writes `app-audit`, emits `ALERT_UNAUTHORIZED_TELEGRAM_CMD` (`P1`).
3. **Action Nonce Generation (for `/approve` and `/reject` buttons):**
   - `nonce_id = Uuid::new_v7()`, `expires_at = now_utc + 300 s`.
   - `hmac_digest = HMAC-SHA256(key = openbao_webhook_hmac_key, msg = b"TF-TG-NONCE-V1\0" || nonce_id[16] || action_type || "\0" || target_request_id[16] || "\0" || expires_unix_s_be[8])`.
   - Stored dual-layer in `truefill-redis-safety` (**`noeviction`** pool, `tf:notify:nonce:{nonce_id}`, `TTL = 300 s`) AND PostgreSQL `notification_nonces`.
4. **Atomic Single-Use Verification & Consume:**
   - Reject if `now_utc > expires_at` -> reply `[EXPIRED_ACTION]`.
   - Recompute `hmac_digest` and compare with `subtle::ConstantTimeEq`.
   - Execute `UPDATE notification_nonces SET consumed_at = NOW() WHERE nonce_id = $1 AND consumed_at IS NULL AND NOW() <= expires_at RETURNING action_type, target_request_id` (`0` rows => `NONCE_ALREADY_CONSUMED`).
   - `/approve` additionally validates `6-digit` RFC 6238 TOTP before forwarding to `POST /api/v1/action-center/{req_id}/approve` (`C02`).
5. **Instant Emergency `/kill <scope> <mode>`:** Skips nonce & TOTP friction; dispatches straight to `api-gateway`'s isolated non-rate-limited `POST /oob-kill/trip` -> `http://127.0.0.1:9199/oob-kill/trip` (`Bearer secret/truefill/kill_switch/emergency_token`).

### 5.4 Alertmanager v4 Label Mapping (`POST /internal/alerts/alertmanager`)
| Incoming Alertmanager v4 Field | Deterministic C12 Mapping | Exact Behavior |
|---|---|---|
| `labels.severity == "critical"` | `Severity::P0Critical` (`0`) | `bypass_quiet_hours = true`, `0 s` coalesce, P0 direct-fire cascade + `120 s` repeat |
| `labels.severity == "warning"` AND `labels.service` IN `["trading-engine","market-ingestor","openbao","postgres"]` | `Severity::P1Actionable` (`1`) | `bypass_quiet_hours = true`, `3 s` coalesce, `Telegram -> ntfy` |
| `labels.severity == "warning"` (other services) | `Severity::P1Actionable` (`1`) | `bypass_quiet_hours = false`, `3 s` coalesce |
| `labels.severity == "info"` | `Severity::P3ResearchDigest` (`3`) | Buffered into `09:00` / `15:45` / Sunday `18:00 IST` digest |
| `alert.fingerprint` | `group_key = "alertmanager:{fingerprint}"` | Repeated `30 s` firing webhooks increment `coalesced_count` (zero spam) |
| `alert.status == "resolved"` | Single `[RESOLVED]` update | Closes active group cleanly without triggering repeat alarms |

---

## 6. C13 — Bronze Framing, ACK-After-Commit, Silver Sorting, DQ, PIT, Merkle, SSRF, Path & Backup

### 6.1 Bronze `.bin.zst` Frame Header/Footer, `80%` Spill WAL & `WritePool<PendingEvent>`
**Raw Uncompressed Binary Record Layout (Inside `ZSTD(level=3)` Stream):**
| Byte Offset | Size (B) | Field | Type & Endianness | Semantics |
|---|---|---|---|---|
| `0..8` | `8` | `recv_ts_ns` | `i64` LE | Host UTC nanoseconds at socket read |
| `8..9` | `1` | `broker_id` | `u8` | `Dhan=1` (F&O), `Zerodha=2` (EQ), `Fyers=3` (MCX) |
| `9..10` | `1` | `socket_id` | `u8` | Socket shard identifier (`0..=255`) |
| `10..14` | `4` | `payload_len` | `u32` LE | Exact byte length `L` of raw broker binary/JSON frame (`<= 1_048_576`) |
| `14..(14 + L)` | `L` | `raw_payload_bytes` | `[u8; L]` | Untouched wire payload for 100% deterministic re-parsing |

- **Bronze Footer / Trailer:** On graceful `SIGTERM` or hourly rotation (`hour={HH}`), `BronzeWriter` emits a valid Zstd end-of-frame trailer via `encoder.finish()`, `fsync()`s the file, computes `blake3` + `sha256`, and registers `lakehouse_partitions`.
- **`80%` Emergency Spill WAL:** `bronze_ring` holds `131_072` frames (`32.0 MiB`, absorbing `524.29 ms` at `250k ticks/s`). At **`>= 80%` (`104_857` frames)**, overflow writes sequentially to `_staging/emergency_spill_{ts_ns}.wal` and fires C12 `P0` — **zero backpressure reaches C01 or C09**.
- **JetStream ACK-After-Commit (`WritePool<PendingEvent>`):**

```rust
// Holds pending JetStream messages alongside buffered Arrow rows until durable commit finishes.
pub struct PendingEvent {
    pub ack_msg: async_nats::jetstream::Message,
    pub tick: TickL5,
}

pub struct WritePool {
    pending: Vec<PendingEvent>, // Bounded to TF_LAKEHOUSE_MICROBATCH_MAX_ROWS (500_000)
    flushed_at: std::time::Instant,
}

// Strict ACK-after-commit order (crash at ANY step replays cleanly with zero silent loss):
//   1. Write Arrow RecordBatch -> _staging/{uuid}.parquet.tmp (ZSTD-3 hot)
//   2. tmp_file.sync_all() (fsync data + metadata)
//   3. Re-open Parquet footer & assert row_count == batch.num_rows()
//   4. std::fs::rename(tmp_path, silver_path) + fsync(parent_dir)
//   5. INSERT INTO lakehouse_partitions (...) VALUES (...) ON CONFLICT (relative_path) DO NOTHING
//   6. ONLY NOW loop pending.drain(..) and call msg.ack().await for each PendingEvent!
```

### 6.2 Silver `CompactL5Codec` (`ticks_l5_compact_v2`) Sorting, 3-Tier Storage Budget & Encodings
| Property | Intraday Hot Micro-Batch | Nightly Compacted Warm File | Cold Archive (`> 30d`) |
|---|---|---|---|
| Path Pattern | `silver/ticks_l5_compact_v2/tier={A\|B}/.../part-{seq:05}-{blake3_8}.parquet` | `silver/ticks_l5_compact_v2/tier={A\|B}/.../compact-{shard:03}-{blake3_8}.parquet` | Re-compacted cold partition (`ZSTD(15)`) + `StorageRemoteProfile` |
| Flush / Sort Rule | Every `180 s` OR `500_000` rows | Globally sorted **`(instrument_key ASC, exchange_ts_ns ASC, seq_no ASC)`** | Immutable sorted (`128 MiB` / `500k` rows) |
| Compression Codec | `ZSTD(level=3)` | **`ZSTD(level=9)`** (`~5.8 B/row`, **`~44×`** vs `256 B` `TickL5`) | **`ZSTD(level=15)`** (lossless, `FLAG_SUBTICK_EXACT = 0x0020`) |
| Synthetic L5 Storage | **Zero materialized `FULL_SYNTH`/`BACKFILL_SYNTH` L5 on disk** | Only compact 1m OHLCV+OI+IV anchors + `synth_gap_descriptors` Parquet | Reconstructed on-the-fly in memory/Metal via `ChaCha8Rng` + Black-76 + SVI |
| DataPage & Indexes | DataPage v2 (`1 MiB`), tick-quantized delta + spread + lot-multiple `DELTA_BINARY_PACKED`, `RLE_DICTIONARY` | Same + **Bloom filter on `instrument_key` (`fpp = 0.01`)** + min/max stats | Same + BLAKE3 Merkle verified |
| Swap Safety | `_staging/*.tmp` -> `fsync` -> `rename` | Atomic delete of intraday `part-*.parquet` only **after** `compact-*.parquet` commits in PG17 | Verified against `offsite_verified_at` |

**Honest Top-20 Intraday Storage Budget (`ADR-C13-07`, supersedes prior `ADR-C13-06` `~14 GB/yr` / `ADR-C13-05` `~20 GB/yr`):**
- **Live Capture (`~15.0 GB/yr`, `~42–60 MB/trading day`, zero CAS/overnight ticks stored):** `20` Zerodha EQ MIS (`~3.2 GB/yr`) + `4` Dhan Index Chains (`~7.0 GB/yr`, `ATM ± 6` full L5 permanent after `>90d` outer-wing aging from `ATM ± 10`) + `16` Dhan Stock F&O (`~2.4 GB/yr`) + `12` Fyers MCX (`~2.4 GB/yr`) = **`~15.0 GB/yr`** across `<= 52` active Top-20 symbols using lossless `DeltaTickDedup` + `CompactL5Codec v2` (`ZSTD(19)` + `DELTA_BINARY_PACKED` cold `>180d`). Optional `30` Tier-B watchlist backups keep 100% lossless L5 for `180d`, then nightly **`02:30 IST`** roll `>180d` L5 into lossless **`CompactL1Summary` (`~1.9 B/row`)** atomically (blocked while any promotion backtest or C14/C18 snapshot holds a pin).
- **Cold 4-Yr Archive (`~14.0 GB` `2021–2024`):** `~3.5 GB/yr × 4` yrs of compressed 1m OHLCV + Bhavcopy + EOD OI with **on-the-fly Black-76 L5 synthesis** (`0 GB` pre-expanded synthetic ticks on disk) → **`~29.0 GB` 5-yr bootstrap**, strictly inside the **`<= 45 GB` ceiling on a `256 GB` SSD**.
- **Virtualized Gold Features (`0 GB` permanent):** Trivial rolling indicators (`EMA`, `RSI`, `ATR`, `VWAP`, `MACD`, `SuperTrend`, `Bollinger`) recompute on-the-fly in RAM/Metal GPU (`< 15 ms/year`, `0 GB` permanent on disk). Bounded non-monetary analytics/Greeks in optional snapshots use **`Float16` (`2 B` + `BYTE_STREAM_SPLIT` + `ZSTD(19)` cold)** (`<= 0.0005` rel error, saturated to `±65504.0`, `NaN` rejected); **all monetary/price/strike/GEX/cash/tax columns remain strictly lossless `Int64` paise / `Price(i64)` (`ARCH-02` untouched)**.
- **PG Cold Offload & Rules Corpus:** Active PostgreSQL stays **`< 2.5 GB`** (`90d` cold offload to `gold/platform_ops/`); permanent PG metadata stays **`< 120 MB/yr`** (`C21` tax + `C08` journal + `C23` analytics + `m0023`/`m0024` permanent records) plus **`< 25 MB`** permanent 5-yr C10 rules corpus. *(Prior `ADR-C13-06` `12 Tier-A` / `~11.8 GB/yr` Silver + `~2.0 GB/yr` Gold estimates are superseded.)*

**Cross-Component C22/Host-Core Notes:**
- **C10:** C22 consumes ASM/GSM/ESM/T2T/MWPL-ban/corporate-action feeds (`FR-C22-01`); C10 calendar drives C22 daily (`16:45 IST`) & weekly (`Sunday 18:00 IST`) runs.
- **C11:** Runs C22 daily (`16:45 IST`) & weekly (`Sunday 18:00 IST`) Lane 2 DAGs, `host_probe`-scaled Bronze `7d`/`14d`/`30d` prune, `ZSTD(15)` cold compaction & **Tier-B `> 180d` `CompactL1Summary` aging (`02:30 IST`)**, `90d` PG cold Parquet offload (`Sun 03:15 IST`, keeping active PG `< 2.5 GB`), and battery-powered fanless laptop AC-only Lane 3 guard.
- **C12:** Emits **`DISK_CAP_WARNING`** (`P1`, `< 20%` free of host SSD budget), **`STALE_BROKER_CAPITAL`** (`P0`, `> 30 s`), **`BROKER_SINGLE_SYMBOL_LOCK_BLOCK`** (`P2`, optional legacy `= 1` lock mode only; superseded by `ADR-C16-05` Top-20 cap), **`STALE_HOST_SESSION_LOCK`** (`P0`, concurrent second-host boot attempt, `host_session_locks`, `RACE-19`), and **`SCREENER_UNIVERSE_CHANGED`** (`P3`, weekly digest).

### 6.3 Exact `DQ-01..DQ-07` Numeric Threshold Table
| Rule | Check Name | Exact Numeric Condition | Action on Violation |
|---|---|---|---|
| `DQ-01` | Crossed / Locked Book | `bid_px_0 > ask_px_0` (both `> 0`); `bid_px_0 == ask_px_0` in `CONTINUOUS` | Crossed -> `_quarantine/reason=crossed_book/`; Locked -> set `FLAG_LOCKED_BOOK` |
| `DQ-02` | Zero / Orphan Depth | `ltp <= 0` OR any `px < 0` OR `(px > 0 && qty == 0)` OR `(px == 0 && qty > 0)` | `_quarantine/reason=zero_price/` |
| `DQ-03` | Circuit & Single-Tick Jump | Outside C10 circuit band OR unconfirmed `\|ltp - prev\| / prev` `> 0.15` (EQ/FUT), `> 0.25` (opt `>= ₹20`), `> 0.50` (opt `< ₹20`) within `500 ms` | `_quarantine/reason=circuit_breach/` |
| `DQ-04` | Depth Price Monotonicity | Bids not strictly descending OR asks not strictly ascending (non-zero levels) | `_quarantine/reason=depth_order/` |
| `DQ-05` | Volume Monotonicity | `volume_t < volume_{t-1}` beyond `100 ms` dual-broker dedup window | `_quarantine/reason=volume_regress/` |
| `DQ-06` | Timestamp Skew | `\|recv_ts_ns - exchange_ts_ns\| > 5_000_000_000 ns` (`5 s`) | Flag `CLOCK_SKEW` + record `data_quality_issues` |
| `DQ-07` | Session Coverage SLA | `real_coverage_pct = 100.0 * (LIVE_REAL + HIST_REAL buckets) / total_active_buckets < 99.5%` (`375` NSE; `870`/`895` MCX) | Auto-enqueue C11 backfill (`REST -> C01 Black-76`), merge strictly `1 > 2 > 3 > 4`; C12 `P1` if post-backfill `< 99.0%` real or `< 99.9%` total |

### 6.4 `ASOF JOIN` Point-in-Time Anti-Leakage Proof
Every non-tick reference table stores `available_at_ts_ns` (NSE EOD FII/DII stamped `max(fetch_ts_ns, trading_date 19:30:00 IST)`; unknown second-level filings add `TF_LAKEHOUSE_PIT_DEFAULT_LAG_SEC = 60 s`). For every event $e$ and reference stream $R$:
$$r^*(e) = \arg\max_{r.\text{available\_at\_ts\_ns}} \left\{ r \in R \;\middle|\; r.\text{entity\_id} = e.\text{entity\_id} \;\wedge\; r.\text{available\_at\_ts\_ns} \le e.\text{exchange\_ts\_ns} \;\wedge\; e.\text{exchange\_ts\_ns} - r.\text{available\_at\_ts\_ns} \le \Delta_{\max} \right\}$$
- **Invariant Proof:** For any future filing $r'$ published after $e.\text{exchange\_ts\_ns}$, $r'.\text{available\_at\_ts\_ns} > e.\text{exchange\_ts\_ns}$ excludes $r'$ from the feasible set; truncating $R$ at $e.\text{exchange\_ts\_ns}$ yields bit-identical $r^*(e)$.
- **Post-Join Hard Gate:** Before promoting any Gold file from `_staging/`, query executes `SELECT COUNT(*) FROM gold_batch WHERE right_available_at_ts_ns > event_ts_ns`. Non-zero count discards `_staging/`, blocks promotion (`QualityHalted`), keeps `lakehouse_snapshots.sla_certified = FALSE`, and emits C12 `P1` (`DATA_LEAKAGE_BLOCKED`). PostgreSQL enforces `CHECK (pit_leak_count = 0)`.

### 6.5 Merkle BLAKE3 `dataset_snapshot_hash` Algorithm
1. Select all `SEALED` `lakehouse_partitions` in scope; sort strictly by UTF-8 byte order on `relative_path ASC`.
2. Leaf hash: `leaf_i = blake3("TF_SNAP_LEAF_V1\0" || relative_path || "\0" || file_blake3_hex || "\0" || row_count_u64_be || "\0" || min_ts_ns_i64_be || "\0" || max_ts_ns_i64_be)`.
3. Pairwise binary Merkle fold (odd final node duplicated `hash(x || x)`): `parent = blake3("TF_SNAP_NODE_V1\0" || left_32b || right_32b)`.
4. Root bound to C10's 32-byte `rules_snapshot_hash`: `dataset_snapshot_hash = blake3("TF_SNAP_ROOT_V1\0" || rules_snapshot_hash_hex || "\0" || merkle_root_32b)`.
5. Stored as raw `BYTEA(32)` primary key in `lakehouse_snapshots` (matching C04/C14/C17/C18 1:1) with indexed `dataset_snapshot_hash_hex CHAR(64)`.

### 6.6 S8 Security Pitfalls: Dial-Time SSRF `reqwest::dns::Resolve` & `path.ancestors()` Check
**S8 Pitfall #1 — Dial-Time SSRF Guard (Defeats DNS Rebinding & Redirect Bypass):** Checking a URL string before calling `reqwest::get()` is vulnerable to DNS rebinding (first lookup returns public IP, dial lookup returns `169.254.169.254` or `127.0.0.1`) and HTTP `302` redirects. Therefore, `crates/tf-lakehouse/src/connectors.rs` MUST invoke `app_pools::validate_external_url_with_proxy` before dialing **and** attach `SsrfSafeResolver` directly to `reqwest::ClientBuilder::dns_resolver(...)` **and** restrict redirects to allowlisted domains:

```rust
use std::net::IpAddr;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};

pub struct SsrfSafeResolver {
    allowed_hosts: &'static [&'static str], // nsearchives.nseindia.com, www.nseindia.com, www.bseindia.com, api.bseindia.com, www.mcxindia.com
}

fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback() || v4.is_private() || v4.is_link_local()
                || v4.is_broadcast() || v4.is_unspecified()
                || v4.octets()[0] == 100 && (64..=127).contains(&v4.octets()[1]) // CGNAT 100.64.0.0/10
                || v4.octets() == [169, 254, 169, 254]                           // Cloud metadata
        }
        IpAddr::V6(v6) => {
            v6.is_loopback() || v6.is_unspecified()
                || (v6.segments()[0] & 0xfe00) == 0xfc00                         // ULA fc00::/7
                || (v6.segments()[0] & 0xffc0) == 0xfe80                         // Link-local fe80::/10
                || v6.to_ipv4_mapped().is_some_and(|m| is_forbidden_ip(IpAddr::V4(m)))
        }
    }
}

impl Resolve for SsrfSafeResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_ascii_lowercase();
        let allowed = self.allowed_hosts.iter().any(|h| *h == host);
        Box::pin(async move {
            if !allowed {
                return Err(Box::new(ConnectorSecurityError::HostNotAllowlisted(host)) as _);
            }
            let addrs: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host.as_str(), 443)).await?.collect();
            if addrs.is_empty() || addrs.iter().any(|a| is_forbidden_ip(a.ip())) {
                return Err(Box::new(ConnectorSecurityError::ForbiddenResolvedIp(host)) as _);
            }
            Ok(Box::new(addrs.into_iter()) as Addrs)
        })
    }
}
```
Additionally, outbound traffic routes strictly through `truefill-egress` (`envoyproxy/envoy:v1.40.0` on `:3128`, `EGRESS_PROXY_URL=http://egress:3128`), giving defense-in-depth domain enforcement (`HTTP 403` + `tf_egress_denied_total`). Half-open circuit breaker probe slots release deterministically via RAII `CircuitProbeGuard::drop`, and read-only external fetches retry and trip on HTTP `408` / `429` (honoring `Retry-After`).

**S8 Pitfall #2 — Canonical `path.ancestors()` Prefix Check (Defeats Sibling Prefix & Symlink Escape):** Naive string matching `target.starts_with("/var/lib/truefill/lakehouse")` is bypassed by sibling directory `/var/lib/truefill/lakehouse_evil/secret`, and uncanonicalized paths allow `../../etc/passwd` or symlink escapes. Artifact and archive writes reuse `app_storage::LocalFsBlobStore` (which enforces the `path.ancestors()` + canonical root prefix check built in); direct `tf-lakehouse` file resolution follows the identical invariant:

```rust
use std::path::{Component, Path, PathBuf};

pub fn resolve_safe_lakehouse_path(root: &Path, untrusted_rel: &str) -> Result<PathBuf, PathSecurityError> {
    let rel = Path::new(untrusted_rel);
    if rel.is_absolute() || rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(PathSecurityError::TraversalRejected(untrusted_rel.to_owned()));
    }
    let canon_root = std::fs::canonicalize(root)?;
    let candidate = canon_root.join(rel);
    // For existing files, canonicalize candidate; for new files, canonicalize deepest existing parent.
    let canon_check = if candidate.exists() {
        std::fs::canonicalize(&candidate)?
    } else {
        let parent = candidate.parent().ok_or(PathSecurityError::MissingParent)?;
        std::fs::canonicalize(parent)?.join(candidate.file_name().ok_or(PathSecurityError::MissingFileName)?)
    };
    // Exact Path-component ancestor check (immune to '/lakehouse_evil' sibling prefix trick!):
    if !canon_check.ancestors().any(|anc| anc == canon_root) {
        return Err(PathSecurityError::EscapedRoot(canon_check));
    }
    Ok(canon_check)
}
```

### 6.7 Zero-Lock-In `StorageRemoteProfile` Encrypted Vault & Weekly Sunday Restore Drill
Pluggable remote tiers for offline single-host portability (`tf-cli portable export` / `import`): Tier-0 **`usb_vault_crypt`** (`/Volumes/TrueFillVault`) + optional Tier-1 **`gdrive_ultra_crypt`** (Google AI Ultra 20 TB, strictly optional with 1-command **`tf-cli archive migrate-off-gdrive`**).

```mermaid
flowchart LR
  SEAL["02:00 IST Sealed Partitions\n(manifest.json + manifest.sha256)"] --> KEY["Fetch Keys from OpenBao\nsecret/truefill/lakehouse/rclone_crypt\n(Abort if Unreachable!)"]
  KEY --> UP["rclone copy --checksum --transfers 4\n--bwlimit 25M --retries 3\n(StorageRemoteProfile)"]
  UP --> CHK["Daily rclone check --one-way (100%)\n+ rclone check --download (10% Sample)"]
  CHK -->|"Pass"| MARK["SET offsite_verified_at = now()"]
  CHK -->|"Fail"| P0["C12 P0 + Block Local Bronze Prune"]
  MARK --> SUN["Sunday 03:30 IST Restore Drill\n(1 Random Sealed Partition -> _restore_verify/)"]
  SUN --> VER["Verify Parquet Footer + Row Count\n+ BLAKE3 == lakehouse_partitions"]
  VER -->|"Pass"| LOG["INSERT offsite_restore_drills(passed=true)\nDelete _restore_verify/"]
  VER -->|"Mismatch"| CLR["Clear offsite_verified_at + C12 P0"]

  classDef init fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef sec fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef stor fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class SEAL,UP init
  class KEY sec
  class CHK,SUN,VER gate
  class MARK,LOG ok
  class P0,CLR err
```
- **Host-Scaled Local Bronze Pruning Guard:** Eligible strictly when `layer == 'BRONZE'`, `age > 7d` (`<= 300 GB`), `> 14d` (`301–600 GB`), or `> 30d` (`> 600 GB`) per `host_probe`, AND `offsite_verified_at IS NOT NULL` (accelerated when SSD free `< 20.0%` triggers `DISK_CAP_WARNING`). Uses `3 × 112 KiB` `zstd 0.13` trained dictionaries (`Dhan`, `Zerodha`, `Fyers`). Cold Silver re-compacts to `ZSTD(15)`; `C21` tax tables stay permanently online (`< 50 MB/yr`).

---

## 7. Verification Matrix & Acceptance Gates

| Test ID | Target Pitfall / Contract | Exact Assertion |
|---|---|---|
| `V-C10-01` | `m0007` `EXCLUDE USING gist` | Overlapping `(valid_range, known_range)` insert returns `SQLSTATE 23P01` on all 6 constraints |
| `V-C10-02` | `2020–2030` US-DST table | Every date `2020-01-01..2030-12-31` matches exact `23:30` / `23:55 IST` transition Sundays |
| `V-C10-03` | Corporate action rational math | `10:2` split, `1:1` bonus, `>= 2%` extra-div, `demerged_cost_bps` (`0 Paise` loss), `2018-01-31` FMV exact |
| `V-C10-04` | `tf-core::time` (`RUSTSEC-2026-0543`) | Identical results with default `chrono` and `--features time-jiff`; `arch-tests` bans direct `chrono_tz` |
| `V-C10-05` | `Arc<RulesSnapshot>` latency | `criterion` `< 100 ns` p99 (`< 35 ns` p50), `0` allocs, `< 32 MiB` RAM over `50,000` rows |
| `V-C11-01` | S7 `registry.kinds()` filter | Seeded `sys.audit_prune` row is NEVER claimed by domain worker (`0` stolen rows) |
| `V-C11-02` | Fenced `lease_token` & `touch_lease` | Stale token returns `0` rows -> `LeaseLostError`; `cancel` bumps `lease_token` blocking racing `complete` |
| `V-C11-03` | Preemption & `DEGRADED_CONTINUE` | `08:40` C17 soft-stop, `08:45` pause (`30 s` grace -> `40 s SIGKILL`), Drill 11 `Fyers(3)` `DEGRADED_SUCCEEDED` |
| `V-C12-01` | 8-class `SecretScrubber` + entropy | `0` leaks across `500` fuzz inputs + 12 boot canaries; Shannon `>= 4.2` catches unlabeled secrets |
| `V-C12-02` | P0 cascade + `300 s` nonce | `< 2 s` primary during `60 s` PG pause, `< 5 s` backup failover, replay nonce -> `NONCE_ALREADY_CONSUMED` |
| `V-C13-01` | `WritePool` ACK-after-commit | `SIGKILL` before rename leaves `0` corrupt Parquet files; JetStream redelivers `100%` of unacked frames |
| `V-C13-02` | S8 SSRF dial-time + `path.ancestors()` | Rebound `169.254.169.254` & `127.0.0.1` rejected at dial time; `/lakehouse_evil` & `../` rejected |
| `V-C13-03` | `DQ-01..07`, PIT & Merkle | `pit_leak_count == 0` enforced; 1-byte tamper alters `dataset_snapshot_hash`; Sunday restore drill passes |

---

## 8. Traversal

- **Parent Specifications:** [C10 — Bi-Temporal Market Rules](../components/C10_bitemporal_market_rules_ledger.md) | [C11 — Resumable Job Engine](../components/C11_resumable_job_workflow_engine.md) | [C12 — Notification & Alerting Engine](../components/C12_notification_alerting_engine.md) | [C13 — Medallion Data Pipeline](../components/C13_medallion_data_pipeline.md)
- **Sibling Sub-Specs:** [C01 Wire & Black-76](C01_broker_wire_protocols_and_black76_math.md) | [C09 WAL & Replay](C09_kernel_wal_wire_format_and_replay_spec.md) | [C15/C20 Apple Silicon & Chaos](C15_C20_apple_silicon_and_chaos_drills_spec.md) | [C18/C19 Governance & Flatten](C18_C19_governance_crypto_and_flatten_protocol.md) | [C21 ITR Tax Pack](C21_indian_itr_fifo_112a_and_ca_pack_spec.md) | [SUB-C22 Screener & Portable Sync](C22_screener_scoring_storage_and_fleet_sync_spec.md)
- **Implementation Plan:** [P1 — C10 Bi-Temporal Rules (`tf-p1-f1`)](../../implementation_plan/phase1/P1_f1_c10_rules.md) | [P1 — C11 Jobs & C12 Alerting (`tf-p1-f2..f3`)](../../implementation_plan/phase1/P1_f2_f3_c11_jobs_and_c12_alerts.md) | [P1 — C13 Lakehouse & 18 Updaters (`tf-p1-f6..f7`)](../../implementation_plan/phase1/P1_f6_f7_c13_lakehouse_and_updaters.md) | [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Async Eventing & Updaters](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [Rust Ecosystem & Feasibility](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Performance & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [API Design & Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md)
- **Root Docs:** [README.md](../../README.md) | [ARCHITECTURE.md](../../ARCHITECTURE.md) | [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | [GLOSSARY.md](../../GLOSSARY.md) | [ADR_RFC_INDEX.md](../../adr/ADR_RFC_INDEX.md)
