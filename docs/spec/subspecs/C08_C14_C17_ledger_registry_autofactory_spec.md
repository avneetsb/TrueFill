# C08 / C14 / C17 Sub-Spec — Decision Ledger Waterfall, Canonical Registry & AutoFactory Isolation

[Home](../../README.md) | [Parent Specs: C08](../components/C08_decision_ledger_post_exit_rl.md) · [C14](../components/C14_permutation_search_registry.md) · [C17](../components/C17_autonomous_alpha_loop.md) | [Architecture](../../ARCHITECTURE.md) | [Glossary](../../GLOSSARY.md)

| Metadata | Value |
|---|---|
| **Sub-Spec ID** | `SUB-C08-C14-C17` |
| **Parent Specifications** | [C08 — Decision Ledger & Post-Exit RL](../components/C08_decision_ledger_post_exit_rl.md) \| [C14 — Permutation Search Registry](../components/C14_permutation_search_registry.md) \| [C17 — Autonomous Alpha Loop](../components/C17_autonomous_alpha_loop.md) |
| **Implementation Plans & Beads** | [P3 — C15 / C14 Registry](../../implementation_plan/phase3/P3_f3_c14_permutation_registry.md) (`tf-p3-f3`) \| [P3 — C04 / C07 / C08 / UI3](../../implementation_plan/phase3/P3_f6_f7_f8_c08_ledger_and_ui3.md) (`tf-p3-f6..f7`) \| [P4 — C05 / C06 / C17 AutoFactory](../../implementation_plan/phase4/P4_f3_f4_c06_regime_c17_autofactory.md) (`tf-p4-f4`) \| [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Target Crates / Services** | `crates/tf-ledger` (shared C08 + C14), `services/event-worker`, `services/research-worker`, `services/api-gateway`, `crates/arch-tests` |
| **SeaORM Migrations** | `m0016_tf_decision_ledger_pgvector.rs` (`C08`) \| `m0017_tf_registry_and_compute.rs` (`C14`) \| `m0018_tf_governance_and_autofactory.rs` (`C17`) \| `m0020_tf_chaos_ui_and_sql_roles.rs` (4-role isolation + BRIN) \| `m0022_tf_data_analytics_and_journal_rollups.rs` (`3` C08 journal tables + `5` [C23](../components/C23_data_analytics_and_readiness.md) tables = `8` tables, `< 20 MB/yr`) |
| **Locked Tech Stack** | `Price(i64)` (`1e-4`), `Paise(i64)` (`1e-2`), `i128` checked math, `ciborium 0.2.2` (`cmp_value_rfc8949`, optional `cbor2 1.0.6`), `blake3 1.8.9`, `pgvector` HNSW `vector(64)`, `arrow 60.1.0` / `parquet 60.3.0` (Zstd), host **Splash**/**oMLX** (`:8000/v1`, `$0.00`, `ADR-C15-05`, legacy `truefill-ollama` optional), `forust-ml 0.8.1` / `candle-core 0.11.1` / `candle-nn 0.11.1` / `ndarray 0.17` consumers |
| **Lint & Arch Policy** | `#![forbid(unsafe_code)]`, `ARCH-02` (safe Rust), `ARCH-03` (no `tf-chaos`), `ARCH-04` (live isolation + OpenBao HCL deny), `ARCH-07` (`trg_prevent_counter_decrement`), `ARCH-09` (float-free money), `ARCH-10` (`RedactedText`) |
| **Cross-Cutting Pillars** | [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) \| [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) \| [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) \| [Perf & Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) \| [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) \| [Async Events & Jobs](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) |
| **North Star** | Zero-paise accounting honesty, unbreakable anti-p-hacking trial memory, and human-sovereign autonomous overnight alpha discovery for consistent net profitability in Indian markets |

---

## 1. Scope, Out-of-Scope, Verified Preconditions & v2 Deferrals

### 1.1 Explicit Scope
This recursive specification locks every integer accounting identity, wire format, SQL trigger, canonicalization pass, concurrency lease protocol, state-machine transition, preemption timer, and security isolation wall for:
- **C08 (`crates/tf-ledger`, `services/event-worker`):** 6-term telescoping zero-paise attribution waterfall (`round_half_even_i128`, SQL `chk_waterfall_exact_zero`), `+5m..Expiry` ghost counterfactual L5 replay (6 horizons + 4 alternative-action replays), exact `Reward_RL` aligned verbatim with [C05](../components/C05_strategy_ml_runtime_management.md), 64-dim `setup_embedding` (`v1`, `vector(64)` `pgvector` HNSW `m = 16, ef_construction = 64`), NVMe spill WAL (`4_096 MiB`) during Postgres outage, grounded `truefill-ollama` post-mortem hallucination guard, strict `LIVE`-only tax fill stream (`tf.ledger.tax.live_fills`), and **`m0022` institutional trade journal** (`journal_period_rollups` Calendar + Indian FY, `trade_timing_counterfactuals` 13-pt Entry + 14-pt Risk-Bounded Exit = `108 B/trade` vectors, `rl_learning_snapshots` `v1 → vN` evolution, Model/Strategy statistical comparison matrices; `< 20 MB/yr` total PG17 footprint).
- **C14 (`crates/tf-ledger::registry`, `services/research-worker`):** 7-pass canonical CBOR AST normalization (associative flatten, constant fold + dead-branch strip, alias/comparison normalization, numeric quantization, idempotent dedup, commutative sort, metadata strip + RFC 8949 `ciborium 0.2.2` encoding with `cmp_value_rfc8949`, optional `cbor2 1.0.6`), 9-dimension BLAKE3 trial fingerprint, atomic `ON CONFLICT` 30-minute lease claim, `trg_prevent_counter_decrement` SQL proof (with [C22](../components/C22_autonomous_instrument_screener.md) zero-tuning `S_edge_probe` explicitly excluded from incrementing `cumulative_unique_trials_n`), **`90d` TTL pruning of verbose trade-trace memo blobs on pruned/losing trials** (keeping 100% of BLAKE3 hashes, parameter vectors, and summary metrics forever), continuous auto-scaled LRU NVMe memo cache eviction **`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`** (`ADR-C13-05`, `~60%` smaller: `7 GiB` at `256 GB` free SSD, `15 GiB` at `512 GB` free SSD, capped at `16 GiB`; `90% -> 75%`), and `180 d` anti-zombie cooldown block.
- **C17 (`services/research-worker::autofactory`):** 7-stage AutoFactory FSM scoped strictly to the **`3` segment-locked brokers** (`Zerodha = 2` EQ `MIS`, `Dhan = 1` F&O `MIS`, `Fyers = 3` MCX Non-Agri `MIS` — zero AngelOne/Upstox) and **Top-20 active intraday `MIS` candidates per broker (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX Non-Agri)** executing the **`08:45 IST` pre-market risk plan → Top-20 conviction ranking (`>= 7_500 bps` floor) → strictly decreasing-conviction allocation** (replacing prior `12` Tier-A / `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`), mandatory **`StrategyCapitalSpec`** on every winning `StrategyIr` matched against live **`LiveBrokerAccountState`**, **zero CAS windows**, **Budget 2026 round-trip statutory costs (`0.05%` FUT / `0.15%` OPT STT)**, **`OTR <= 35:1` (`20:1` target)**, 18-source rules updater awareness, single-host `host_probe` auto-scaling (zero multi-Mac LAN assumption; works on M2 Air, M4 Pro, M5 Max, or any unknown Linux/macOS cloud VM), Stage 1 `gap_score` objective, overnight budget accounting (`5_000` trials, `6.0` GPU hours, `$0.00` LLM default), Triple-Wall live isolation (`ARCH-04` + OpenBao HCL deny, `tf_autofactory_role`, `tf_autofactory_nats`), `PAPER_SHADOW <= 10` slot tournament with grace/hysteresis, `08:40 IST` / `08:45 IST` preemption, and C18 `PromotionDossierHandoff` compilation.

### 1.2 Explicit Out-of-Scope
| Responsibility | Owning Component | Boundary Contract |
|---|---|---|
| Training GBDT or CQL Offline RL models | [C05 — Strategy ML](../components/C05_strategy_ml_runtime_management.md) | C08 exports verified Parquet Gold; C05 trains offline |
| Issuing Ed25519 promotion certs or retiring live capital | [C18 — Approval Gates](../components/C18_lifecycle_broker_approval_gates.md) | C17 stops strictly at `OPEN` `promotion_dossiers` |
| Live order routing, STP virtual netting, and broker auth | [C01](../components/C01_broker_gateway_market_data.md) & [C02](../components/C02_oms_l5_simulator.md) | C17 has zero dependency on `tf-brokers` |
| Emergency kill latch and cross-process flatten | [C19 — Kill Switch](../components/C19_failsafe_kill_switch.md) | C17 `tf:autonomy_enabled` is independent of `tf:kill:global:all` |
| FIFO Indian ITR tax lots, Schedule 112A, and Sec 44AB audit | [C21 — Indian ITR Tax](../components/C21_indian_itr_tax_accounting.md) | Consumes `tf.ledger.tax.live_fills` (`LIVE`, non-virtual, brokers `1..=3`: `Dhan=1`, `Zerodha=2`, `Fyers=3`) |

### 1.3 Verified Preconditions
| ID | Precondition | Startup / Runtime Verification Check | Fail-Closed Action |
|---|---|---|---|
| `PRE-SUB-01` | PostgreSQL 17 ships `pgvector >= 0.7.0` | `SELECT extversion FROM pg_extension WHERE extname = 'vector'` on boot | Hard fail startup (`MissingExtensionError`) |
| `PRE-SUB-02` | C08 `tf-oms` / `tf-rms` versions match `trading-engine` | Startup checksum compare of `kernel_version` and C10 `rules_snapshot_hash` | Reject counterfactual batch + emit `tf.alerts.emit.p1` |
| `PRE-SUB-03` | C08 RL dataset retains `>= 5%` stratified skipped signals | Manifest check `coverage_pct >= 98.0 && skipped_fraction >= 0.05` | Block CQL manifest seal + emit `tf.alerts.emit.p2` |
| `PRE-SUB-04` | C14 trigger `trg_prevent_counter_decrement` is active | Query `pg_trigger` confirming `tgenabled = 'O'` on boot | Hard fail startup (`MissingIntegrityTriggerError`) |
| `PRE-SUB-05` | C14 rejects zero / mismatched C13 & C10 snapshot hashes | Verify `dataset_snapshot_hash` in `lakehouse_snapshots` with matching `rules_snapshot_hash` | Return `RegistryError::InvalidDatasetOrRulesSnapshot` |
| `PRE-SUB-06` | C17 runs under least-privilege `tf_autofactory_role` | Boot probe asserts `has_table_privilege('promotion_certificates', 'INSERT') == false` | Hard fail startup (`ExitCode(78)`) |
| `PRE-SUB-07` | C13 SLA certificate valid before C17 Stage 1 launches | Verify `coverage_pct >= 99.0%` and `pit_leak_count == 0` | Abort campaign `ABORTED_DATA_SLA` + emit `tf.alerts.emit.p1` |

### 1.4 Intentional v2+ Deferrals
- **Voice-Note & Chart-Screenshot Manual Journaling (C08):** Deferred to v2.0; `decision_ledger.attachments_json JSONB DEFAULT '[]'` column reserved.
- **Multi-Currency FX Attribution Bucket (C08):** Deferred to v2.5; `currency_code CHAR(3) DEFAULT 'INR'` column reserved.
- **Live Intraday RL Policy Weight Updates (C08/C05):** Permanently prohibited in live execution.
- **Behavioral Return-Stream MinHash Deduplication (C14):** Deferred to v1.5 (`RFC-C14-01`); nullable `registry_trials.return_sketch BYTEA` column reserved.
- **Distributed Multi-Host Memoization Cache (C14):** Deferred to v2.0 (v1 is strictly single-host with no multi-Mac LAN assumption); `registry_memo_cache.host_id TEXT DEFAULT 'local'` column reserved.
- **Opt-In Capped Micro-Live Auto-Allocation (C17):** Permanently disabled in v1; locked by SQL `CHECK (auto_approve_eligible = false)` on `promotion_dossiers`.
- **Bandit Multi-Objective Overnight Budget Allocator (C17):** Deferred to v1.5 (`RFC-C17-02`); `autofactory_campaigns.objective_weights_json JSONB` column reserved.

---

## 2. C08 — Zero-Paise Waterfall, Counterfactual RL, `pgvector`, Spill WAL & Hallucination Guard

### 2.1 Six-Term Telescoping Zero-Paise Attribution Waterfall (`ARCH-09`)
Every closed trade computes all 6 attribution terms strictly in widened `i128` arithmetic rounded to `Paise(i64)` (`₹1.00 = 100`) using deterministic **round-half-to-even** (`round_half_even_i128(num: i128, den: i128) -> i64`):
- `den` is strictly positive (`100` to convert `Price(i64)` `1e-4` INR units to `Paise(i64)` `1e-2` INR).
- Compute `q = num / den`, `r = num % den`, `abs_2r = 2 * r.abs()`.
- If `abs_2r > den` OR (`abs_2r == den` AND `q.abs() % 2 == 1`), adjust `q` by `+1` (if `num >= 0`) or `-1` (if `num < 0`).

Define `cashflow_paise(dir, qty, p_from, p_to) = round_half_even_i128(dir as i128 * qty as i128 * (p_to.0 - p_from.0) as i128, 100)`. On position flat (`net_qty == 0`), compute:
1. `gross_realized_paise = round_half_even_i128(sum_k(-fill_k.signed_qty as i128 * fill_k.fill_price.0 as i128), 100)`
2. `statutory_charges_paise = sum(ChargeBreakdownPaise)` (always `>= 0`; includes `brokerage + stt_ctt + exchange_txn + sebi_fee + stamp_duty + ipft + dp_charges + gst`)
3. `net_pnl_paise = gross_realized_paise - statutory_charges_paise`
4. `theoretical_mid_pnl_paise = round_half_even_i128(sum_k(-fill_k.signed_qty as i128 * fill_k.signal_mid_price.0 as i128), 100)`
5. Exact 6 telescoping buckets:
   - `base_signal_paise = cashflow_paise(dir, base_qty, entry_signal_mid, base_exit_mid)`
   - `regime_routing_paise = cashflow_paise(dir, regime_qty - base_qty, entry_signal_mid, base_exit_mid)`
   - `ml_entry_exit_paise = cashflow_paise(dir, ml_qty - regime_qty, entry_signal_mid, base_exit_mid) + cashflow_paise(dir, ml_qty, base_exit_mid, ml_exit_mid)`
   - `position_mgmt_paise = theoretical_mid_pnl_paise - (base_signal_paise + regime_routing_paise + ml_entry_exit_paise)`
   - `l5_slippage_paise = theoretical_mid_pnl_paise - gross_realized_paise` *(positive = adverse slippage; negative = price improvement)*

**Algebraic Cancellation Proof:**
`base_signal + regime_routing + ml_entry_exit + (theoretical_mid - base - regime - ml) - (theoretical_mid - gross_realized) - statutory_charges = gross_realized - statutory_charges = net_pnl_paise` (**exact `0 paise` delta**).

**Worked Numerical Example (Long NIFTY Futures, `base_qty=150, regime_qty=150, ml_qty=75`, C07 added `75` pyramid lots later):**
- Entry `signal_mid = 24_000_0000` (`₹24,000.00`), actual fills avg `24_000_2500` (`₹24,000.25`); C04 `base_exit_mid = 24_080_0000`, C05 `ml_exit_mid = 24_100_0000`; actual blended exit mid `24_115_0000`, actual exit fill `24_114_5000`; `statutory_charges_paise = 22_500` (`₹225.00`).
- `gross_realized_paise = 150 * (24_114_5000 - 24_000_2500) / 100 = 150 * 1_142_500 / 100 = +1_713_750` paise (`₹17,137.50`).
- `net_pnl_paise = 1_713_750 - 22_500 = +1_691_250` paise (`₹16,912.50`).
- `theoretical_mid_pnl_paise = 150 * (24_115_0000 - 24_000_0000) / 100 = +1_725_000` paise (`₹17,250.00`).
- `base_signal_paise = 150 * 800_000 / 100 = +1_200_000`; `regime_routing_paise = 0`; `ml_entry_exit_paise = -75 * 800_000 / 100 + 75 * 200_000 / 100 = -600_000 + 150_000 = -450_000`; `position_mgmt_paise = 1_725_000 - (1_200_000 + 0 - 450_000) = +975_000`; `l5_slippage_paise = 1_725_000 - 1_713_750 = +11_250`.
- Check: `1_200_000 + 0 - 450_000 + 975_000 - 11_250 - 22_500 = +1_691_250 == net_pnl_paise` (**`0 paise` delta**).

**Dual Enforcement (Rust + PostgreSQL 17 `m0016` — declarative monthly `PARTITION BY RANGE` on `decision_ledger(signal_month)` & `trade_actions(action_month)` pre-creating `T`, `T+1`, `T+2` + `DEFAULT` safety overflow, extended rolling to `T+3` by C11 Lane 2):**
```sql
CONSTRAINT chk_live_cert_present CHECK (mode <> 'LIVE' OR taken = false OR cert_hash IS NOT NULL),
CONSTRAINT chk_waterfall_exact_zero CHECK (
    net_pnl_paise IS NULL OR (
        base_signal_paise + regime_routing_paise + ml_entry_exit_paise
        + position_mgmt_paise - l5_slippage_paise - statutory_charges_paise = net_pnl_paise
    )
)
```

### 2.2 `+5m..Expiry` Ghost Counterfactual L5 Replay & Exact `Reward_RL` (Aligned With C05)
C11 Lane 2 (`CheckpointCursor::LedgerPostExit`) evaluates **6 calendar-anchored horizons** via C10 `resolve_horizon_ts()`: `+5m` (`+300 s`), `+15m` (`+900 s`), `+1h` (`+3_600 s`), `EOD` (session close `-60 s`), `+1d` (next C10 trading day, split-adjusted), and `EXPIRY` (final settlement for `FUT/CE/PE` or `T + 5` trading days tagged `PERP_5D_CAP` for `PERP` equities). Early caps record `truncation_flag in {'NONE', 'TRUNCATED_AT_EXPIRY', 'PERP_5D_CAP', 'SESSION_CLOSE_CAP'}`.

Using C13 Silver `TickL5` executable quotes (`bid_1` for long exit, `ask_1` for short exit) and C02/C03 exact simulators:
- `exit_regret_paise(H) = max(0, cashflow_paise(dir, qty, exit_fill_vwap, best_fav_exec_price(H)) - sim_exit_slip_delta_paise - sim_exit_fee_delta_paise)`
- `saved_dd_paise(H) = max(0, cashflow_paise(dir, qty, worst_adv_exec_price(H), exit_fill_vwap))`
- **4 Mandatory Alternative-Action Replays:**
  1. `WiderSL_Plus05ATR`: widen initial stop by `+0.5 * ATR_14`, capped by C16 max per-trade risk.
  2. `TighterTrail`: switch to `0.75 * base_trail_distance` once unrealized favorable excursion hits `+1.0R`.
  3. `HoldToNextHorizon`: suppress exit trigger until `t_H` (respecting MIS EOD square-off and expiry settlement).
  4. `TakeSkippedSignal`: for `taken == false`, enter `base_qty` at `t_sig + broker_median_rtt_ms` via C02 L5 walk and C03 charges (illiquid overflow marked `PARTIAL_DEPTH_CAPPED` with `2x` spread penalty).
- **Exact `Reward_RL` Formula (Identical Verbatim to [C05 `FR-C05-05`](../components/C05_strategy_ml_runtime_management.md)):**
  \[r = \text{net\_ret\_bps} - 0.50 \cdot \text{mae\_bps} - 0.25 \cdot \max(0,\;\text{regret\_bps})\]
  Exported to `gold/rl_trajectories/strategy={strategy_id}/date={YYYY-MM-DD}/traj-{blake3_8}.parquet` (`Zstd` level 3, row-group `65_536`) **iff** `coverage_pct >= 98.0%`, `provenance` in allowlist (`LIVE_REAL=1`, `HIST_REAL=2`; optional `BACKFILL_SYNTH=3`, never `FULL_SYNTH=4`), AND sibling `manifest.json` satisfies **`skipped_fraction >= 0.05`** stratified across `BlockReason` and C06 regimes (`PRE-SUB-03`).

### 2.3 64-Dimensional Setup Embedding (`v1`, `pgvector` HNSW `m = 16, ef_construction = 64`)
- **Vector Packing:** Shares the exact 64D slot layout with C04/C05/C06 (`[0..32]` C04 features, `[32..40]` C06 regime/shock/GEX, `[40..48]` L5 OBI/spread/depth, `[48..56]` Black-76 Greeks/IV, `[56..64]` position/margin/time-to-close/win-streak).
- **Sanitization & L2 Normalization:** Any non-finite (`NaN`/`Inf`) slot is clamped to `0.0`, sets its bit in `feature_sanitized_mask`, and excludes the row from RL export. Compute `norm = sqrt(sum_i v_i^2)`; if `norm > 1e-12`, store `v_i / norm` (unit vector); else reject non-informative zero embedding.
- **Schema Versioning (`RFC-C08-02`):** Versioned via `embedding_version SMALLINT NOT NULL DEFAULT 1` (`v1`); similarity queries filter strictly to the active version so future C04 feature changes never mix vector spaces.
- **HNSW Index & Latency Envelope:**
  `CREATE INDEX idx_decision_ledger_setup_hnsw ON decision_ledger USING hnsw (setup_embedding vector_cosine_ops) WITH (m = 16, ef_construction = 64);`
  Per-query `SET LOCAL hnsw.ef_search = 64` (valid `[16..512]`), top-`20` default (max `100`). Sizes to `~32 MiB` at `100_000` rows (`100%` resident in `shared_buffers = 4 GiB`); achieves **`< 50 ms` p99** at `1_000_000` rows with `>= 95%` recall@20 (weekly Lane 3 `REINDEX INDEX CONCURRENTLY` if recall probe `< 95%`).

### 2.4 NVMe Spill WAL During PostgreSQL Outage (`RACE-16`)
- **Hot-Path Isolation:** `tf-trading-engine` pushes events via `try_push` (`< 1.0 µs` p99.9, `0` heap allocs) into `outbound_persist` `SpscRing128` (`32_768` slots × `~512 B` = `16.0 MiB` contiguous RAM), strictly isolated from `outbound_exec` (`4_096` slots).
- **Watermarks & Spill Framing:** Ring `>= 85%` fires C12 `P1`; `>= 98%` (or PG outage) triggers immediate fsynced local NVMe spill (`wal_spill_max_mb = 4_096 MiB`). Each spill record frames `[len: u32 LE][crc32c: u32 LE][payload_cbor: bytes]` with `fsync`.
- **Degradation Priority:** At `>= 85%` of `4_096 MiB`, emit C12 `P1` (`LEDGER_WAL_SPILL_HIGH`); at `100%`, pause non-essential skipped-signal snapshot capture while keeping **`100%` of `taken = true` trades lossless**.
- **Recovery Replay:** Upon PG reconnect, `event-worker` validates `crc32c`, replays sequentially at `>= 10_000` events/s using `INSERT ... ON CONFLICT (decision_id) DO NOTHING` (`trade_actions`: `UNIQUE (decision_id, seq_no)`), and publishes `LIVE`-only fills to `tf.ledger.tax.live_fills` strictly matching `mode = 'LIVE' AND is_virtual_netting = false AND broker_id IN (1..3)` (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX; zero AngelOne/Upstox). Skipped-signal events cleanly persist `BlockReason::StaleBrokerCapital`, `BlockReason::ConvictionRankCutoff`, `BlockReason::PreMarketBudgetExhausted`, `BlockReason::CasLockoutActive`, and `INSUFFICIENT_LIVE_CAPITAL` telemetry (`102` Paper screens `07.1..07.13` cover all Trade Journal views incl. pre-market risk attribution, OTR utilization, entry/exit reasons, and RL learning snapshots).

### 2.5 Grounded Host Local AI (`Splash` / `oMLX` or Ollama) Post-Mortem Hallucination Guard
Daily EOD (`16:00 IST` NSE/BSE, `00:15 IST` MCX) and weekly (`Saturday 09:00 IST`) summaries run in two decoupled steps:
1. **Deterministic Rust Facts Builder:** Computes `PostMortemFactsJson` containing exact integer `Paise`, bps, win-rates, slippage drag, parity drift, and `decision_id` UUIDv7 references; computes SHA-256 `facts_hash`.
2. **Constrained LLM Formatting + Verifier:** Sends `PostMortemFactsJson` to host-native **Splash** / **oMLX** (`http://host.docker.internal:8000/v1`, `mlx-community/Qwen3.6-35B-A3B-6bit`, `$0.00` default, `ADR-C15-05`; legacy `truefill-ollama` `--profile llm` `:11434` optional) returning strict JSON Schema `{headline, bullets, cited_numbers[], cited_decision_ids[]}` after deterministic `<think>…</think>` stripping. The Rust **Hallucination Guard** verifies:
   - Every UUID in `cited_decision_ids` (and any regex-extracted UUID in prose) exists verbatim in `PostMortemFactsJson.decision_ids`.
   - Every numeric token extracted from `headline`/`bullets`/`cited_numbers` matches at least one number in `PostMortemFactsJson` within absolute tolerance `ledger.postmortem_num_tolerance` (`0.01`, valid `[0.0001..0.10]`) with matching sign.
   - On any mismatch: retry at most `ledger.postmortem_llm_max_retries` (`1`, passing exact offending token list). On second failure: discard LLM text, emit guaranteed-accurate deterministic Rust markdown template onto `tf.alerts.emit.p3`, and increment `tf_ledger_llm_hallucination_rejected_total`.

### 2.6 Diagram 1 — C08 Spill WAL, 0-Paise Waterfall, Counterfactual RL & Hallucination Guard
```mermaid
flowchart TB
  C09["C09 P-Core\nSpscRing128 (32_768 slots, < 1 us)"] --> WAL["NVMe CRC32C Spill WAL\n(<= 4_096 MiB, 0 Taken Drops)"]
  WAL -->|"taken=false"| COAL["Valkey Skip Coalescer\n(tf:ledger:skip:*, 60s win)"]
  WAL -->|"taken=true"| WF["i128 Waterfall Engine\n(round_half_even_i128, 0 Paise)"]
  COAL --> PG["PG17 + pgvector (v1)\nHNSW m=16, ef_construction=64"]
  WF -->|"chk_waterfall_exact_zero"| PG
  WF -->|"LIVE & !virtual & 1..3"| TAX["tf.ledger.tax.live_fills\n(C21 stt_ctt + ISIN)"]
  PG --> CF["C11 Lane 2 Post-Exit DAG\n(+5m..EXPIRY | 4 Alt Replays)"]
  CF -->|"cov >= 98% & skips >= 5%"| RL["Parquet Gold RL Store\nr = net_ret_bps - 0.50*mae_bps - 0.25*max(0,regret_bps)"]
  PG --> FB["Rust PostMortemFactsJson\n(SHA-256) -> Splash/oMLX or Ollama"]
  FB --> HG{"Hallucination Guard\nUUIDs + Numbers +/- 0.01"}
  HG -->|"Pass"| P3["C12 tf.alerts.emit.p3"]
  HG -->|"Fail after 1 retry"| TPL["Deterministic Rust Template\n+ reject_total++"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef store fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ml fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class C09 in
  class WAL,COAL,PG store
  class WF,HG gate
  class CF,RL,FB ml
  class TAX,P3,TPL ok
```

### 2.7 `m0022` Institutional Trade Journal, Bidirectional Timing Counterfactuals & RL Evolution (`< 20 MB/yr`)
Co-shipped in **`m0022_tf_data_analytics_and_journal_rollups.rs`** (`3` C08 tables + `5` [C23](../components/C23_data_analytics_and_readiness.md) analytics tables = `8` tables total; exact SQL DDL locked verbatim in [C08 §6.3](../components/C08_decision_ledger_post_exit_rl.md)):

| `m0022` C08 Table | Exact Structural & Mathematical Contract | Enforced DB Constraints & Footprint |
|---|---|---|
| **`journal_period_rollups`** | `calendar_mode IN ('CALENDAR','INDIAN_FY')` (`Jan–Dec` & `Apr–Mar`), `period_type IN ('DAILY','WEEKLY','MONTHLY','YEARLY')`, 11 `group_by_dim` values (`ALL`, `BROKER` `1/2/3`, `STRATEGY`, `SYMBOL`, `SEGMENT` `EQ/FNO/COM`, `REGIME`, `DAY_OF_WEEK`, `HOUR_IST`, `SIDE`, `PLAYBOOK_TAG`, `MISTAKE_TAG`). Stores win/loss/breakeven counts, `win_rate_bps`, `gross/total_fees/total_slippage/net_pnl_paise` (`BIGINT`), `profit_factor_bps`, `expectancy_r_bps`, `sharpe_100x`, `sortino_100x`, `max_drawdown_paise/bps`, `avg_entry/exit_efficiency_bps`, `avg_edge_ratio_bps`, `avg_hold_secs`, `skipped_signal_count`, `winners_blocked_paise`, `losses_dodged_paise`. | `UNIQUE (calendar_mode, period_type, period_key, mode, group_by_dim, group_by_val)`; `chk_rollup_counts_sum`; `chk_rollup_net_eq` (`gross - fees = net`). `~15k–25k` rows/yr × `~240 B` = **`3.6–6.0 MB/yr`**. |
| **`trade_timing_counterfactuals`** | **Entry (13-pt):** `entry_efficiency_bps` (`0..=10_000`), `entry_verdict` (`PERFECT_TOP_DECILE \| GOOD \| EARLY \| LATE \| CHASED`), `entry_offset_pnl_paise INT[13]` (`[-15m,-10m,-5m,-2m,-1m,-30s,0,+30s,+1m,+2m,+5m,+10m,+15m]` = `52 B`, priced via C02 L5 + C03 fees), `entry_stop_out_mask INT` (13-bit mask `0..=8_191`). **Exit (14-pt risk-bounded):** `exit_efficiency_bps` (`0..=10_000`), `exit_verdict` (`PERFECT_TOP_DECILE \| GOOD \| PREMATURE \| HELD_TOO_LONG \| STOP_HUNTED`), `edge_ratio_bps` (`MFE/MAE`), `giveback_bps`, dual **Price** + **Position** `mae/mfe` (`bps` & `paise`, capturing C07 pyramids/scale-outs), `exit_offset_pnl_paise INT[14]` (`[-15m,-10m,-5m,-2m,-1m,0,+1m,+2m,+5m,+10m,+15m,+30m,+60m,EOD]` = `56 B`, strictly clamped to original SL envelope), `offset_overflow_flag`. **Quadrant:** `OPTIMAL \| EARLY_PREMATURE \| GOOD_ENTRY_LEAKY_EXIT \| CHASED_ENTRY_GREAT_RESCUE` (threshold `6_500 bps`). **Fees & Slippages (`BIGINT` paise):** `brokerage`, `stt_ctt`, `exchange_txn`, `sebi_fee`, `stamp_duty`, `ipft`, `dp_charges`, `gst`, `total_fees`; `decision_to_arrival_slip`, `market_impact_slip`, `spread_cost`, `total_slippage`; `gross/net_pnl_paise`, `fee_drag_bps`, `waterfall_check_delta_paise = 0`. **Reasons & Tags:** `entry_reason_code`, `exit_reason_code`, `rationale_text`, `playbook_tags[]`, `mistake_tags[]`, `rule_break_flag`, `what_if_followed_plan_delta_paise`. | `chk_ttc_fee_sum`, `chk_ttc_slip_sum`, `chk_ttc_net_exact`, `waterfall_check_delta_paise = 0`, `array_length = 13 / 14`, `entry_stop_out_mask BETWEEN 0 AND 8191`. Vector payload = **`108 B/trade`** (`52 + 56 B`); full row + indexes `~420 B/trade` × `10k–30k` trades/yr = **`4.2–12.6 MB/yr`**. |
| **`rl_learning_snapshots`** | Tracks `v1 → v2 → ... → vN` evolution for every `MODEL` and `STRATEGY`: `generation_num`, `version_label`, `model_or_ir_hash` (`32 B`), `parent_snapshot_id`, `eval_window_start/end`, `brier_score`, `accuracy_bps`, `profit_factor_bps`, `win_rate_bps`, `sharpe_100x`, `sortino_100x`, `max_dd_bps`, `avg_entry/exit_efficiency_bps`, `avg_slippage_bps`, `net_expectancy_r_bps`, `rl_episodes_trained`, `skipped_fraction_bps`, `trades_evaluated`, `net_pnl_paise`, `top_learned_adjustments_json`. | `UNIQUE (entity_kind, entity_id, generation_num)`. `~1_040` rows/yr × `~1 KB` = **`~1.0 MB/yr`**. |

- **Combined `m0022` C08 Annual PG17 Budget:** `4.2–12.6 + 3.6–6.0 + 1.0 =` **`8.8–19.6 MB/yr` (`< 20 MB/yr`)**, keeping all interactive journal heatmaps, timing vectors, and `v1 → vN` RL curves 100% resident in `shared_buffers`.
- **Scalar vs Offset Vector Arithmetic Guard (`ARCH-09`):** All scalar totals, itemized fees, and slippages use `BIGINT` (`Int64` paise). Relative offset delta arrays `entry_offset_pnl_paise` / `exit_offset_pnl_paise` use checked `INT4` (`±₹21,474,836.47` single-trade offset capacity); any delta exceeding `±2_147_483_647` paise saturates cleanly and sets `offset_overflow_flag = true`.
- **Comparison Matrices & Statistical Tests (`crates/tf-ledger::journal::compare`):**
  - **Model A vs Model B vs Rule-Only Baseline:** Matched-decision `delta_win_rate_bps`, `delta_brier`, `delta_mae_bps`, `delta_mfe_bps`, `delta_entry/exit_eff_bps`, `delta_net_pnl_paise`, Jobson-Korkie-Memmel paired Sharpe `z_jkm` (`p_value`), and `DSR` using C14 `cumulative_unique_trials_n`.
  - **Strategy A vs Strategy B:** Aligned IST daily series computing `net_return_bps`, annualized `sharpe`/`sortino`/`calmar`, `max_dd_bps`, `profit_factor`, `fee_drag_bps`, `slippage_bps`, C06 `regime_affinity_json`, and symmetric Pearson `rho_ij` correlation matrix (`> 0.65` flagged for C17/C18).

```mermaid
flowchart LR
  TTC["trade_timing_counterfactuals\n13-pt Entry (52 B) + 14-pt Exit (56 B)\n= 108 B/trade Vectors"] --> STOP["13-bit entry_stop_out_mask\n& Risk-Bounded SL Envelope"]
  TTC --> QUAD["Efficiency Quadrant\n(High >= 6500 bps)"]
  TTC --> FEE["0-Paise Itemized Check\nFees + Slips = Gross - Net"]
  QUAD --> JPR["journal_period_rollups\nCalendar & Indian FY (Apr-Mar)\n11 dims (3.6-6.0 MB/yr)"]
  QUAD --> RLS["rl_learning_snapshots\nv1 -> v2 -> ... -> vN\n(~1.0 MB/yr)"]
  JPR --> CMP["Model & Strategy Compare\nJKM p-value, DSR, Rho Matrix"]
  RLS --> CMP

  classDef vec fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef ml fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class TTC vec
  class STOP,QUAD,FEE gate
  class JPR,CMP ok
  class RLS ml
```

---

## 3. C14 — 7-Pass Canonical CBOR AST, 9-Field Fingerprint, Lease Claim & Auto-Scaled Memo

### 3.1 Exact 7-Pass Canonical CBOR AST Normalization (`crates/tf-ledger/src/registry/canonicalize.rs`)
Before hashing any C04 `StrategyIr` (`max_ast_nodes = 256`), apply these 7 exact deterministic rewrite passes in strict sequential order:

| Pass | Name | Exact Algebraic Rewrite Rule | Equivalence / Rejection Example |
|---|---|---|---|
| `1` | **Associative Flatten** | Flatten nested associative N-ary nodes (`AND`, `OR`, `ADD`, `MUL`) into sorted-arity flat vectors | `AND(AND(a, b), c)` -> `AND[a, b, c]` |
| `2` | **Constant Fold & Dead-Branch Strip** | Eliminate double negation (`NOT(NOT(x)) -> x`), fold literals (`AND(x, true) -> x`, `AND(x, false) -> false`, `OR(x, true) -> true`, `OR(x, false) -> x`), and strip unreachable dead branches | `IF(false, A, B)` -> `B`; `NOT(NOT(x))` -> `x` |
| `3` | **Alias & Comparison Normalization** | Canonicalize indicator aliases to registry IDs (e.g., `EMA_FAST` -> `EMA(period)`), orient comparisons so indicators precede literals and smaller keys precede larger keys | `30 < RSI(14)` -> `RSI(14) > 30` |
| `4` | **Numeric Quantization** | Snap floats to declared `grid_step` (or `default_param_epsilon = 1e-6`) via `round(v / step) * step`; coerce `-0.0` to `+0.0`; reject `NaN`/`Inf` | `0.30000000004` -> `0.3`; `-0.0` -> `+0.0` |
| `5` | **Idempotent Dedup & Tautology Check** | Remove duplicate operands inside `AND`/`OR`; simplify `AND[a, NOT(a)] -> false`, `OR[a, NOT(a)] -> true`; reject constant root (`DegenerateConstantAst`) | `AND[a, a, b]` -> `AND[a, b]` |
| `6` | **Commutative Sort** | Recursively sort operands of commutative nodes (`AND`, `OR`, `ADD`, `MUL`, `EQ`, `NEQ`, `MIN`, `MAX`) lexicographically by their canonical byte encoding | `(B AND A)` -> `(A AND B)` |
| `7` | **Metadata Strip & RFC 8949 CBOR** | Strip UI node IDs, labels, comments, and timestamps; encode via `ciborium 0.2.2` RFC 8949 Deterministic CBOR (`cmp_value_rfc8949`; sorted map keys, minimal-length numerics, definite-length containers; optional `cbor2 1.0.6`); hash with `blake3 1.8.9` (`"truefill:registry:ast:v1"`) | Outputs immutable 32-byte `canonical_ast_hash` |

### 3.2 Exact 9-Dimension Composite Trial Fingerprint (`blake3 1.8.9`)
Computes `fingerprint: [u8; 32]` over a fixed, length-prefixed, domain-separated concatenation (`"truefill:registry:fp:v1"`):

| # | Field | Byte Size / Framing | Source Component |
|---|---|---|---|
| `0` | Domain Separator | `18 B` literal `"truefill:registry:fp:v1"` | C14 constant |
| `1` | `canonical_ast_hash` | `32 B` raw BLAKE3 | Pass 7 canonicalizer |
| `2` | `normalized_params_cbor` | `u64 LE len` + canonical CBOR bytes | C04/C05/C07 params |
| `3` | `ml_spec_hash` | `32 B` raw BLAKE3 (`[0u8; 32]` if none) | C05 model spec |
| `4` | `regime_spec_hash` | `32 B` raw BLAKE3 | C06 HMM/BOCPD spec |
| `5` | `pos_mgmt_hash` | `32 B` raw BLAKE3 | C07 `PositionMgmtSpec` |
| `6` | `rms_fee_spec_hash` | `32 B` raw BLAKE3 | C03 fee/SPAN config |
| `7` | `dataset_snapshot_hash` | `32 B` raw BLAKE3 | C13 `lakehouse_snapshots` |
| `8` | `rules_snapshot_hash` | `32 B` raw BLAKE3 | C10 bi-temporal rules |
| `9` | `kernel_version` | `u32 LE len` + UTF-8 `blake3(git_sha \|\| Cargo.lock)` | C09 kernel build |
| `10` | `rules_epoch_id` | `u32 LE len` + UTF-8 epoch ID (`2021–2026+` lot/expiry/STT/eligibility) | C10 rules epoch |
| `11` | `rate_limit_profile_hash` | `32 B` raw BLAKE3 | C01 unified rate-limit / OTR profile |
| `12` | `execution_product_mode` | `u32 LE len` + UTF-8 `"MIS_INTRADAY_ONLY"` | Enforces 100% `MIS` intraday constraint |

Mutating **any single bit** in any of dimensions `1..=12` yields a completely distinct `fingerprint` so stale pre-Budget-2026 winners are **never** conflated with post-Budget-2026 results. Upgrading C10 rules or C09 kernel flags old rows `is_stale = true` and flushes Valkey without deleting lineage or reducing `cumulative_unique_trials_n`.

### 3.3 Atomic `ON CONFLICT` Lease Claim Protocol (`RACE-10`) & Anti-Reset Trigger Proof
1. **Zombie Guard (`< 0.5 ms`, `S6` `app-cache`):** Check Valkey `tf:registry:zombie:{canonical_ast_hex}` in `truefill-redis-cache` (`1_792 MiB`, `allkeys-lru`; TTL `180 * 86_400 = 15_552_000 s` matching C18 `tf.governance.retirement_cooldown_days = 180`). Hits return `ClaimOutcome::BlockedZombieRetired` immediately (`0` CPU). Post-cooldown re-entry requires a **new `feature_set_id` or `regime_spec_hash`** (or explicit operator TOTP override).
2. **Read-Through Dedup (`< 0.5 ms`, `S6` `app-cache`):** Check Valkey `tf:registry:fp:{blake3_hex}` via `app_cache::get_or_load_json` (`<= 1 MiB` payload cap, `±10%` jittered TTL on `86_400 s` base, **no `KEYS`** / `arch-tests::no_dangerous_redis_commands`, invalidations use indexed `UNLINK` batches). Validate embedded `kernel_version` and `rules_snapshot_hash` plus `is_stale == false`. Terminal hits return `ClaimOutcome::CachedHit`.
3. **Atomic PostgreSQL Claim (`< 5.0 ms` p99 at `5M` rows):**
   ```sql
   INSERT INTO registry_trials (fingerprint, ..., verdict, lease_owner, lease_expires_at, counted_in_global_n)
   VALUES ($1, ..., 'IN_FLIGHT', $2, now() + interval '1800 seconds', false)
   ON CONFLICT (fingerprint) DO NOTHING
   RETURNING trial_id;
   ```
   - `1` row returned: worker owns the `1_800 s` (`30 min`) lease; renews via heartbeat every `300 s`.
   - `0` rows returned: peer either finalized (return `CachedHit`), holds an active lease (return `InFlightByPeer`), or crashed past `lease_expires_at` -> atomically steal with `UPDATE registry_trials SET lease_owner = $2, lease_expires_at = now() + interval '1800 seconds', attempt_count = attempt_count + 1 WHERE fingerprint = $1 AND verdict = 'IN_FLIGHT' AND lease_expires_at < now()`.
4. **Finalize Exactly Once:** Single SQL transaction sets `verdict IN ('PASSED','FAILED')`, flips `counted_in_global_n = true` (`WHERE counted_in_global_n = false AND lease_owner = $2`), and increments `registry_global_counters.cumulative_unique_trials_n += 1` **strictly once**. [C22](../components/C22_autonomous_instrument_screener.md) `S_edge_probe` uses zero parameter tuning and **NEVER** calls finalize or increments `cumulative_unique_trials_n`.
5. **`trg_prevent_counter_decrement` SQL Proof (`m0017`, `ARCH-07`):**
   - `BEFORE UPDATE OR DELETE ON registry_global_counters` raises `ERRCODE = 'check_violation'` on:
     1. Any `DELETE` operation.
     2. `NEW.cumulative_unique_trials_n < OLD.cumulative_unique_trials_n`.
     3. `NEW.holdout_touches_count < OLD.holdout_touches_count`.
   - Paired with `registry_holdout_touches` `CHECK (touches_used <= max_touches_allowed)` (`max_holdout_touches = 1`) — second peek at untouched holdout returns `HoldoutBudgetExhausted` + C12 `P2` alert (`HOLDOUT_PEEK_BLOCKED`).

### 3.4 Auto-Scaled NVMe LRU Memoization Eviction & Integrity Rules
- Keyed by `memo_key = blake3("truefill:registry:memo:v1" || dataset_snapshot_hash || layer_kind || layer_spec_hash || rules_snapshot_hash)` across `ResampledBars`, `FeatureTensor`, `BaseSignalStream`, and `RegimeTrajectory`.
- **Atomic Write:** Write `{memo_key_hex}.parquet.tmp.{pid}` -> `sync_all()` -> POSIX `rename()` -> `fsync(parent_dir)` -> record `blake3_file_checksum` in `registry_memo_cache`.
- **Bit-Rot Self-Heal:** Verify `blake3_file_checksum` on read; mismatch deletes file, marks `evicted_at = now()`, increments `tf_registry_memo_corrupt_total`, and rebuilds cleanly from C13 (`EC-C14-10`).
- **Continuous Auto-Scaled LRU Eviction & `90d` Trace-Blob TTL Policy (`ADR-C13-05`):** Retain **100% of permutation BLAKE3 hashes, parameter vectors, and summary metrics forever**, while pruning verbose trade-trace memo blobs of **pruned/losing trials after `90d`**. `registry.max_memo_gb` is computed dynamically at startup via `host_probe` using **`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`** (`~60%` smaller: **`7 GiB`** on `256 GB` free SSD, **`12 GiB`** on `400 GB` free SSD, **`15 GiB`** on `512 GB` free SSD, up to the **`16 GiB`** hard cap; works uniformly on M2 Air, M4 Pro, M5 Max, or any Linux/macOS cloud VM). When active bytes reach `>= 90%`, the sweeper evicts expired `90d` losing-trial trace blobs first, then oldest `last_accessed_at` Parquet files until usage `<= 75%` within `<= 60 s`. PostgreSQL `registry_trials` hashes/params/metrics and `registry_global_counters` are never deleted.

### 3.5 Diagram 2 — C14 7-Pass Canonicalization, 9-Field Fingerprint, Atomic Lease & Memo Cache
```mermaid
flowchart LR
  AST["Raw StrategyIr AST\n(<= 256 nodes)"] --> P7["7-Pass Canonicalizer\nFlatten -> Fold/Strip -> Norm ->\nQuantize -> Dedup -> Sort -> CBOR"]
  P7 --> FP["9-Field BLAKE3 Fingerprint\n(truefill:registry:fp:v1)"]
  FP --> ZMB{"Valkey Zombie?\n(180d Cooldown)"}
  ZMB -->|"Hit"| BLK["BlockedZombieRetired\n(0 CPU)"]
  ZMB -->|"Clear"| VK{"Valkey Verdict?\n(tf:registry:fp:*)"}
  VK -->|"Hit"| HIT["CachedHit (< 0.5 ms)"]
  VK -->|"Miss"| PG["PG17 ON CONFLICT\n(30m Lease, 16-Worker Safe)"]
  PG -->|"Peer Owns"| SKIP["InFlightByPeer"]
  PG -->|"Lease Won"| MEMO{"NVMe Memo Cache\n(clamp(free*3%,2,16)G, 90d TTL)"}
  MEMO -->|"Hit (BLAKE3 OK)"| RUN["Delta Layer Eval\n(>= 5x C07 Speedup)"]
  MEMO -->|"Miss / Corrupt"| FULL["Full Eval + .tmp->rename"]
  RUN --> FIN["Tx: Verdict + global_n += 1\n(trg_prevent_counter_decrement)"]
  FULL --> FIN

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef skip fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef out fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class AST,P7,FP in
  class ZMB,VK,PG,MEMO gate
  class BLK err
  class HIT,SKIP skip
  class RUN,FULL ok
  class FIN out
```

---

## 4. C17 — 7-Stage AutoFactory FSM, Budgets, Triple-Wall Isolation & Shadow Tournament

### 4.1 Complete 7-Stage AutoFactory FSM & Stage 1 Gap-Score Objective
Every overnight campaign runs as a resumable [C11](../components/C11_resumable_job_workflow_engine.md) Lane 3 DAG (`CheckpointCursor::AutoFactory`, `CpuQosHint::UtilityECore`):

| Stage | Name | Exact Formula / Exit Gate | C11 Cursor Key & Failure Mode |
|---|---|---|---|
| `1` | `STAGE_1_DIAGNOSE` | C13 SLA `coverage >= 99.0% && pit_leak == 0`; score `gap_score = regime_freq * (1 - active_strategy_coverage) * diversification_weight * capacity_fit` (`regime_freq >= 0.05`, `gap_score >= 0.15`, top `3` objectives; decaying live regime gets `+0.25` boost capped at `1.0`) | `scored_cells`, `selected_objectives`; SLA fail -> `ABORTED_DATA_SLA` + P1 |
| `2` | `STAGE_2_DISCOVER` | C04 AST mutation + IC pre-screen + optional `$0.00` host **Splash**/**oMLX** (or legacy `truefill-ollama`) (`candidate_batch_size = 256`, range `[32..2_048]`) | `objective_idx`, `generation`, `rng_seed`, `llm_usd_spent`; LLM fail -> pure Rust |
| `3` | `STAGE_3_EVALUATE` | C14 7-pass dedup/atomic claim + NVMe memo + C15 Metal coarse screen + exact `i64`/`f64` C09 L5 sim | `batch_idx`, `cursor_candidate_idx`, `trials_executed`, `gpu_seconds_used`; `MEMORYPRESSURE_CRITICAL` -> CPU/pause |
| `4` | `STAGE_4_GAUNTLET` | C04 CPCV + WFO (`WFE >= 0.50`) + `DSR >= 0.95` (C14 `global_n`) + `PBO <= 0.10` + `±20%` plateau (`>= 70%`) + `2x` cost (`stress_2x_sharpe >= 0.80`) + `real_only_sharpe >= 0.80` (`PRE-C04-05`) + Black-76 shock (`-5%` / `+40%` IV) + mandatory **`StrategyCapitalSpec`** (`recommended_drawdown_buffer_paise >= 2.5 × max_dd_1_lot`) — **100% identical across every single-host `host_probe` target**; **zero winners is valid** | `eval_idx`, `passed_trial_ids`, `failed_by_reason`; never lowers thresholds |
| `5` | `STAGE_5_ENHANCE` | Train C05 ML + sweep C07 strictly on Stage 4 survivors; keep ONLY if `enhanced_oos_sharpe >= raw + 0.10 && enhanced_max_dd_bps <= raw_max_dd_bps && enhanced_trade_count >= 0.50 * raw_trade_count` | `survivor_idx`, `kept_enhanced`, `reverted_to_raw`; fail -> `ABLATION_REJECTED_BLOAT` (revert raw) |
| `6` | `STAGE_6_SHADOW` | Zero-capital C02 `PAPER_SHADOW` (`<= 10` slots); graduate when `shadow_days >= 10 && shadow_trades >= 30 && slippage_drift_pct <= 25% && win_rate_drift_pp <= 8.0 && corr <= 0.65 && cash_headroom >= 20%` | `active_slots`, `graduated_ids`, `evicted_ids`; DD `> 1.50x` -> `SHADOW_FAILED` |
| `7` | `STAGE_7_DOSSIER` | Insert `OPEN` row in C18 `promotion_dossiers` (`from='PAPER_SHADOW'`, `target='MICRO_LIVE'`, 4 × 32B BLAKE3 hashes, 6 hard checks) + emit P1 `GOVERNANCE_PROMOTION_DOSSIER_READY` + P3 `AutoFactoryNightlyDigest`; watch C08 decay (`rolling_sharpe < 0` 20d / `CUSUM >= 4.00`) | `dossiers_opened`, `decay_reviews_triggered`, `digest_emitted`; `30 d` unreviewed -> `EXPIRED` |

### 4.2 Overnight Budget Accounting & `08:40` / `08:45 IST` Preemption
- **Hard Nightly Caps (`autofactory_config`):**
  - `max_trials_per_night = 5_000` (`[100..100_000]`): stops queueing once `trials_executed >= 5_000`; finishes current micro-batch (`<= 32` trials -> max `5_032`), saves cursor, enters `BUDGET_REACHED`.
  - `max_gpu_hours = 6.0` (`[0.5..18.0]`): stops Metal dispatch once `gpu_seconds_used >= 21_600` (`<= 50%` Unified Memory cap).
  - `max_llm_usd_per_day = 0.0` (`[0.0..50.0]`): blocks paid remote LLM APIs `100%`; host **Splash**/**oMLX** (and legacy `truefill-ollama`) run at `$0.00`.
- **Two-Tier Pre-Market Preemption:**
  - **`08:40:00 IST` Cooperative Soft-Stop (`autofactory.preempt_before_open_ist`):** Stops queueing trials, finishes active `<= 32`-trial micro-batch, writes C11 JSON cursor, drains Metal command buffers, frees Unified Memory, emits `AutoFactoryNightlyDigest` (`tf.alerts.emit.p3`), enters `PAUSED_MARKET_HOURS` within `<= 30 s`.
  - **`08:45:00 IST` C11 Hard Lane 3 Preemption:** Issues `30 s` grace -> `SIGTERM` -> `+10 s` `SIGKILL` guaranteeing `0 GB` research compute and `0%` GPU utilization before NSE pre-open.
- **Independent Operator Pause:** Toggling `autonomy_enabled = false` (`tf:autonomy_enabled` in `truefill-redis-safety`) pauses Stages 1–5 within `<= 5.0 s` without touching live C09 or Stage 6 shadow observation.

### 4.3 `PAPER_SHADOW <= 10` Slot Tournament Rules
When `active_shadow_slots == 10`, rank incumbents older than `shadow_evict_grace_days = 5` trading days using normalized `[0.0..1.0]` terms (new challengers start at `shadow_parity_score = 0.50`):
\[\text{shadow\_priority\_score} = 0.40 \cdot \text{norm\_dsr} + 0.30 \cdot \text{diversification\_weight} + 0.20 \cdot \text{shadow\_parity\_score} + 0.10 \cdot \text{capacity\_fit}\]
- **Hysteresis Eviction:** Evict the lowest-ranked eligible incumbent (`EVICTED_LOW_RANK`) **only if** `challenger_score >= incumbent_score + 0.05`.
- **Fail-Fast Override:** Any slot breaching `shadow_max_dd_bps > 1.50 * backtest_max_dd_bps` bypasses the 5-day grace period immediately and demotes to `SHADOW_FAILED`.

### 4.4 Triple-Wall Live Isolation Verification Proof
| Wall | Mechanism | Exact Enforced Rule | Negative Verification Test |
|---|---|---|---|
| **Wall 1** | Compile-Time `ARCH-04` + `ARCH-03` + OpenBao HCL | `services/research-worker/Cargo.toml` has **zero** transitive dep on `tf-brokers`, `tf-shm` writers, OpenBao Ed25519 signers, or `tf-chaos`; `infra/openbao/policies/autofactory.hcl` explicitly sets `deny` on `secret/truefill/broker/*`, `transit/keys/truefill-cert-signer`, and `transit/sign/truefill-cert-signer` | `cargo test -p arch-tests` fails build on any forbidden dep or missing HCL `deny` |
| **Wall 2** | PostgreSQL `tf_autofactory_role` (`m0020` + `PRE-SUB-06`) | `REVOKE ALL ON promotion_certificates, cert_revocations, oms_orders, oms_fills, oms_baskets, kill_switch_state, kill_rearm_challenges, tax_trade_fills, tax_fy_snapshots`; `GRANT SELECT, INSERT ON promotion_dossiers` constrained by `CHECK (status = 'OPEN')` and `CHECK (auto_approve_eligible = false)` | `INSERT INTO promotion_certificates` fails with SQL permission denied; over-privileged boot exits `ExitCode(78)` |
| **Wall 3** | NATS `tf_autofactory_nats` Account ACL | Explicit `DENY publish` on `tf.oms.events.live`, `tf.oms.live.>`, `tf.governance.cert.sign`, `tf.broker.updates.>`, and `tf.ledger.tax.live_fills`; permits `tf.autofactory.events` and `tf.alerts.emit.{p1,p3}` | Publishing to any of the 5 denied subjects returns NATS authorization violation |

### 4.5 Diagram 3 — C17 7-Stage AutoFactory & Preemption State Machine
```mermaid
stateDiagram-v2
  [*] --> IDLE
  IDLE --> STAGE_1_DIAGNOSE : autonomy_enabled=true (Lane 3)
  STAGE_1_DIAGNOSE --> ABORTED_DATA_SLA : C13 SLA < 99.0% (+P1)
  STAGE_1_DIAGNOSE --> STAGE_2_DISCOVER : gap_score >= 0.15
  STAGE_2_DISCOVER --> STAGE_3_EVALUATE : Batch <= 256 ASTs Ready
  STAGE_3_EVALUATE --> STAGE_4_GAUNTLET : C14 Claimed + Evaluated
  STAGE_4_GAUNTLET --> STAGE_5_ENHANCE : Survivors >= 1 (0 OK -> Digest)
  STAGE_5_ENHANCE --> STAGE_6_SHADOW : Ablation +0.10 Sharpe / Raw Revert
  STAGE_6_SHADOW --> STAGE_7_DOSSIER : >= 10d, >= 30 Trades, Parity OK
  STAGE_7_DOSSIER --> COMPLETED : OPEN Dossier + P1 + P3 Digest
  STAGE_3_EVALUATE --> PAUSED_MARKET_HOURS : 08:40 IST Soft-Stop / 08:45 Hard
  STAGE_4_GAUNTLET --> PAUSED_MARKET_HOURS : 08:40 IST Soft-Stop / 08:45 Hard
  PAUSED_MARKET_HOURS --> STAGE_3_EVALUATE : Post-Close Cursor Resume
  STAGE_3_EVALUATE --> PAUSED_OPERATOR : autonomy_enabled=false (<= 5s)
  PAUSED_OPERATOR --> STAGE_3_EVALUATE : autonomy_enabled=true
  STAGE_3_EVALUATE --> BUDGET_REACHED : 5000 Trials or 6.0 GPUh
  ABORTED_DATA_SLA --> IDLE
  BUDGET_REACHED --> IDLE
  COMPLETED --> IDLE

  classDef idle fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef plan fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef run fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class IDLE idle
  class STAGE_1_DIAGNOSE,STAGE_2_DISCOVER plan
  class STAGE_3_EVALUATE,STAGE_5_ENHANCE run
  class STAGE_4_GAUNTLET,STAGE_6_SHADOW,PAUSED_MARKET_HOURS,PAUSED_OPERATOR,BUDGET_REACHED gate
  class ABORTED_DATA_SLA err
  class STAGE_7_DOSSIER,COMPLETED ok
```

### 4.6 Diagram 4 — C17 Triple-Wall Live Isolation Verification Architecture
```mermaid
flowchart TB
  AF["tf-research-worker\n(C17 AutoFactory, E-Core + Metal)"]

  subgraph W1["Wall 1: Compile-Time & OpenBao HCL"]
    A4["ARCH-04 / ARCH-03\nNo tf-brokers / tf-shm / tf-chaos"]
    HCL["autofactory.hcl DENY:\nsecret/truefill/broker/*\ntransit/keys/truefill-cert-signer\ntransit/sign/truefill-cert-signer"]
  end

  subgraph W2["Wall 2: PostgreSQL 17 Role Wall"]
    ROLE["tf_autofactory_role (m0020)\nPRE-SUB-06 Boot Probe (ExitCode 78)"]
    DENYDB["REVOKE ALL:\npromotion_certificates, oms_*,\nkill_*, tax_*"]
    OPENDB["GRANT INSERT (status='OPEN'):\npromotion_dossiers\n(auto_approve_eligible=false)"]
  end

  subgraph W3["Wall 3: NATS Account ACL Wall"]
    NATS["tf_autofactory_nats"]
    DENYN["DENY Publish:\ntf.oms.events.live, tf.oms.live.>\ntf.governance.cert.sign\ntf.broker.updates.>, tf.ledger.tax.live_fills"]
    ALLOWN["ALLOW Publish:\ntf.autofactory.events\ntf.alerts.emit.p1 / p3"]
  end

  HUMAN["C18 Human TOTP Gate\n(Only Path to Live Cert)"]

  AF --> W1
  AF --> W2
  AF --> W3
  ROLE --> DENYDB
  ROLE --> OPENDB
  NATS --> DENYN
  NATS --> ALLOWN
  OPENDB --> HUMAN
  ALLOWN --> HUMAN

  classDef src fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef wall fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef deny fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef allow fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef gate fill:#f3e8ff,stroke:#7e22ce,stroke-width:2px,color:#581c87

  class AF src
  class A4,ROLE,NATS wall
  class HCL,DENYDB,DENYN deny
  class OPENDB,ALLOWN allow
  class HUMAN gate
```

---

## 5. Verification Checklist & Acceptance Gates

- [ ] **C08 Waterfall, Counterfactual & RL Tests:** `10_000`-trade `proptest` verifies `0 paise` delta in `verify_zero_discrepancy()` and SQL `chk_waterfall_exact_zero`; `6` horizons + `4` alt-action replays match C02/C03 standalone calls; RL Parquet manifest enforces `coverage_pct >= 98.0%`, `skipped_fraction >= 0.05`, and exact C05-aligned reward `r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps)`.
- [ ] **C08 `pgvector`, Spill WAL & Hallucination Tests:** `1_000_000`-row HNSW (`m = 16, ef_construction = 64`) top-20 query hits `< 50 ms` p99 (`>= 95%` recall@20); `60 s` PG outage drill loses `0` of `500` taken trades; `100/100` mutated LLM outputs rejected by Hallucination Guard (`±0.01` tol) with deterministic template fallback; `tf.ledger.tax.live_fills` blocks `PAPER`, `SHADOW`, `Sim=255`, and virtual-netted fills.
- [ ] **C08 `m0022` Journal Rollups, Bidirectional Timing & `< 20 MB/yr` Proof:** `m0022_tf_data_analytics_and_journal_rollups.rs` (`up -> down -> up`) creates `journal_period_rollups`, `trade_timing_counterfactuals`, and `rl_learning_snapshots` alongside `5` C23 tables; Calendar (`Jan–Dec`) & Indian FY (`Apr–Mar`) rollup `CHECK` constraints pass; 13-slot Entry + 14-slot Risk-Bounded Exit vectors enforce original SL envelope clamping, exact 13-bit `entry_stop_out_mask`, `waterfall_check_delta_paise == 0`, and dual Price/Position MAE/MFE; `pg_total_relation_size()` across `30_000` trades + `25_000` rollups + `1_040` RL snapshots asserts `< 20 MB/yr`.
- [ ] **C14 Canonicalization, Trigger & Memo Tests:** `5_000`-case `proptest` proves 7-pass CBOR AST equivalence + 9-field sensitivity; `16`-thread `RACE-10` claim yields `1` run and `delta(global_n) == 1`; C22 `S_edge_probe` leaves `cumulative_unique_trials_n` untouched; negative SQL `UPDATE`/`DELETE` triggers `check_violation` on `trg_prevent_counter_decrement`; `180 d` `tf:registry:zombie:*` blocks retired ASTs; `90d` TTL prunes verbose losing-trial trace blobs while preserving 100% of BLAKE3 hashes/params/metrics; auto-scaled LRU sweeper (`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`) trims `90% -> 75%` in `<= 60 s` and auto-heals corrupt BLAKE3 memo files.
- [ ] **C17 FSM, Triple-Wall & Preemption Tests:** Triple-wall negative suite blocks forbidden Cargo deps, OpenBao HCL paths, SQL `promotion_certificates` inserts, and NATS `tf.oms.events.live` / `tf.oms.live.>` / `tf.governance.cert.sign` / `tf.broker.updates.>` / `tf.ledger.tax.live_fills` publishes; random-walk fixture produces `0` winners with `0` threshold relaxations; `08:40`/`08:45 IST` preemption frees Metal within `<= 30 s`; Stage 6 enforces `<= 10` slots, `5 d` grace, `+0.05` hysteresis, and Stage 7 stops strictly at `OPEN` `promotion_dossiers` (`30 d` safe expiry).

---

## 6. Traversal

- **Parent Specs:** [C08 — Decision Ledger & Post-Exit RL](../components/C08_decision_ledger_post_exit_rl.md) | [C14 — Permutation Search Registry](../components/C14_permutation_search_registry.md) | [C17 — Autonomous Alpha Loop](../components/C17_autonomous_alpha_loop.md)
- **Implementation Plans & Beads:** [P3 — C15 / C14 Registry](../../implementation_plan/phase3/P3_f3_c14_permutation_registry.md) (`tf-p3-f3`) | [P3 — C04 / C07 / C08 / UI3](../../implementation_plan/phase3/P3_f6_f7_f8_c08_ledger_and_ui3.md) (`tf-p3-f6..f7`) | [P4 — C05 / C06 / C17 AutoFactory](../../implementation_plan/phase4/P4_f3_f4_c06_regime_c17_autofactory.md) (`tf-p4-f4`) | [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Related Sub-Specs:** [C05/C06/C07 Math Sub-Spec](C05_C06_C07_ml_regime_position_math.md) | [C04 Features & Gauntlet](C04_causal_features_ir_and_gauntlet_math.md) | [C09 Kernel WAL](C09_kernel_wal_wire_format_and_replay_spec.md) | [C18/C19 Governance & Kill](C18_C19_governance_crypto_and_flatten_protocol.md) | [C21 Indian ITR Tax](C21_indian_itr_fifo_112a_and_ca_pack_spec.md) | [C22 Screener, CompactL5 & Single-Host Storage](C22_screener_scoring_storage_and_fleet_sync_spec.md) | [C23 Data Analytics](../components/C23_data_analytics_and_readiness.md)
- **Root Wiki:** [README.md](../../README.md) | [ARCHITECTURE.md](../../ARCHITECTURE.md) | [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | [GLOSSARY.md](../../GLOSSARY.md) | [ADR_RFC_INDEX.md](../../adr/ADR_RFC_INDEX.md)
- **Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Perf & Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Async Events & Jobs](../pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [Coding & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)
