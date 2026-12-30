# C22 — Autonomous Instrument Screener, Ultra-Lean Storage & Single-Host Runtime Orchestrator

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C22` |
| **Build Phase** | **Phase 1** (schema, `tf-screener` crate, daily/weekly DAGs, single-host `host_session_locks` guard) + wired into Phase 3–4 ([C17](C17_autonomous_alpha_loop.md), [C06](C06_market_regime_engine.md), [C18](C18_lifecycle_broker_approval_gates.md), [UI](UI_operator_command_center.md)) |
| **Primary Crate** | `crates/tf-screener` (**1 of `22`** `crates/tf-*` workspace crates) |
| **Helper Modules** | `tf_screener::{config, types, disqualifiers, scoring, edge_probe, allocator, hysteresis, snapshot, host_runtime, overrides}` |
| **Service Binaries** | `tf-event-worker` (`services/event-worker`: C11 Lane 2 daily `16:45 IST` / weekly `Sunday 18:00 IST` DAGs); `tf-api-gateway` (`services/api-gateway`: `/api/v1/screener/*` & `/api/v1/host/*`); `tf-cli` (`bins/tf-cli`: `tf-cli screener`, `tf-cli host detect`, `tf-cli portable export|import`, `tf-cli archive`) |
| **Docker Containers / macOS `launchd` Daemons** | Native macOS `launchd`: `com.truefill.market-ingestor` (consumes `ActiveUniverseSnapshot`), `com.truefill.research-worker` (respects `host_probe` thermal/Metal caps); Docker: `truefill-event-worker`, `truefill-api-gateway`, `truefill-db`, `truefill-redis` (`tf:c22:*`), `truefill-nats` |
| **SeaORM Migration ID(s)** | `m0021_tf_c22_screener_and_host_runtime.rs` (**6 tables**: `screener_runs`, `screener_scores`, `active_universe_members`, `screener_tier_budgets`, `host_runtime_profiles`, `host_session_locks`) |
| **Lint Policy** | `#![forbid(unsafe_code)]` (`[lints] workspace = true`: `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `await_holding_lock`, `exit`, `dbg_macro` = `"deny"`; integer fixed-point `0..=10_000` bps scoring — zero floating-point drift) |
| **Profitability Pillar** | **(D) Solo-Ops Automation** (Primary) + **(B) Cost & Storage Leakage Reduction** & **(A) Alpha Focus** ([Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Deep Recursive Sub-Spec** | [SUB-C22 — C22 Scoring Math, `CompactL5Codec`, Auto-Host Scaling & Portable Sync Spec](subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md) |
| **Implementation Plan & Beads** | [P1-f10 — C22 Screener & Fleet Storage](../implementation_plan/phase1/P1_f10_c22_screener_and_fleet_storage.md) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Scaffold Reuse** | `PostgreSQL 17`, `Valkey 8` (`tf:c22:*`), `NATS JetStream` (`tf.screener.*`), `arc-swap` (`ActiveUniverseSnapshot`), `blake3`, `app-jobs` (C11 Lane 2), `app-audit`, `app-auth` (TOTP pin gate), `app-http`, `app-telemetry` |
| **Upstream Deps** | [C01 Market Data](C01_broker_gateway_market_data.md), [C03 RMS/SPAN](C03_indian_rms_span_charges.md), [C10 Market Rules](C10_bitemporal_market_rules_ledger.md), [C11 Jobs](C11_resumable_job_workflow_engine.md), [C13 Lakehouse](C13_medallion_data_pipeline.md), [C15 Compute](C15_apple_silicon_compute_engine.md), [C16 Constraints](C16_user_constraints_policy_engine.md) |
| **Downstream Users** | [C01 Ingestor](C01_broker_gateway_market_data.md), [C04 Discovery](C04_automated_strategy_discovery.md), [C05 ML](C05_strategy_ml_runtime_management.md), [C06 Regime](C06_market_regime_engine.md), [C12 Alerts](C12_notification_alerting_engine.md), [C13 Lakehouse](C13_medallion_data_pipeline.md), [C14 Registry](C14_permutation_search_registry.md), [C17 AutoFactory](C17_autonomous_alpha_loop.md), [C18 Gates](C18_lifecycle_broker_approval_gates.md), [C19 Kill Switch](C19_failsafe_kill_switch.md), [C20 Chaos](C20_chaos_verification_harness.md), [C23 Data Analytics](C23_data_analytics_and_readiness.md) (consumes Tier-A/B/C universe list), [UI](UI_operator_command_center.md) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Plain-English Problem Statement
Capturing full 5-level order-book ticks (`L5`) for every listed NSE stock, BSE index, and MCX commodity creates three silent failures for a solo trader running TrueFill on **one machine at a time** (M2 Air `24 GB`/`256 GB`, M4 Pro `24 GB`/`256 GB`, M5 Max `128 GB`/`512 GB`, or any future unknown Linux/macOS cloud VM):
1. **Runaway Disk & Memory Bloat:** Recording L5 books for `2,000+` symbols including illiquid options fills a `256 GB` SSD within weeks — leaving zero room for research, Postgres, or safe OS swap headroom.
2. **Wasted Compute & Capital on Dead/Surveillance Symbols:** Backtesting and live-trading stocks stuck in **ASM/GSM/ESM/T2T**, chronic **MWPL F&O bans**, wide bid-ask spreads, or contracts whose single-lot SPAN+ELM margin eats `> 35%` of solo capital burns overnight research hours and leaks slippage into real PnL.
3. **Churned Subscriptions & Accidental Concurrent Second-Host Boot:** Ad-hoc symbol lists cause mid-week churn (accidentally unsubscribing an instrument while a live position or certified strategy still holds risk — **`RACE-20`**) and risk dual-active brokers if a second host accidentally boots against the same DB/vault (**`RACE-19`**).

**C22 is TrueFill's autonomous gatekeeper for what we record, what we research, and which single host owns the live session.** Every evening (`16:45 IST`) and Sunday (`18:00 IST`), C22 screens the entire NSE/BSE/MCX universe using deterministic integer rules, **permanently excludes `PCA`/`T2T`/`ASM`/`GSM` stocks & MCX agri contracts**, enforces **2021–2026 bitemporal F&O additions/removals & Aug 30, 2024 SEBI eligibility (`MQSOS ₹75L`, `MWPL ₹1,500Cr`, `ADDV ₹35Cr`)**, ranks survivors with a 7-factor `0..10_000 bps` score, allocates **Top-20 active intraday `MIS` candidates per broker (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX)** inside **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)** *(prior `~14 GB/yr` / `~20 GB/yr` estimates superseded)*, shields open positions and active certificates from demotion, and enforces single-writer **`host_session_locks`** fencing.

### 1.2 Target User Stories & Personas
- **Solo Operator (`<= 15 min/day`):** Wants TrueFill to automatically pick the cleanest liquid indices, stock F&O, and MCX contracts every evening with zero manual spreadsheet curation — and safely pin or exclude a symbol from the CLI or UI cockpit in seconds.
- **Data & Storage Engineer (`256 GB` / `512 GB`+ SSD Owner):** Wants an honest **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)** ceiling paired with `CompactL5Codec v2` (`44×` compression), cold `>180d` **`ZSTD(19)`** compaction, **`>90d` `ATM ± 6` outer-wing** aging, on-the-fly Black-76 L5 synthesis for 2021–2024 cold archive, Gold feature virtualization + `Float16` non-monetary analytics, and automatic `host_probe` scaling.
- **Risk Owner:** Wants hard automated bans on ASM/GSM/MWPL-ban/over-margin instruments, guaranteed hard-pinning for any symbol carrying live positions or active C18 certificates (`RACE-20`), and fail-closed fencing if a second host accidentally starts with a stale lock (`RACE-19`).
- **Quant Researcher ([C17 AutoFactory](C17_autonomous_alpha_loop.md)):** Wants an objective ranked feed of liquid, regime-suitable underlyings without polluting [C14's `global_n`](C14_permutation_search_registry.md) multiple-testing counter.

### 1.3 Success Metrics
| Outcome Metric | Concrete Target | Verification Method |
|---|---|---|
| Daily combined ingestion volume | **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)** *(prior `~14 GB/yr` / `~20 GB/yr` superseded)* | 30-day rolling Parquet manifest audit |
| Disqualified symbol leakage (ASM/GSM/ESM/T2T/MWPL/margin) | `0` admitted to `TIER_A_FULL_L5` or `TIER_B_1S_L1` | Unit + C10 snapshot integration tests |
| Premature demotion of pinned positions/certs (`RACE-20`) | `0` unsubscribes while `pinned_reason` is active | Fault-injection demotion stress test |
| Accidental concurrent second-host live boot (`RACE-19`) | `0` overlapping live broker writers | Stale-lock drill (`KILLED_FAIL_CLOSED: STALE_HOST_SESSION_LOCK`, Drill `D13`) |
| `S_edge_probe` C14 contamination | `0` increments to `registry_global_counters.cumulative_unique_trials_n` | SQL delta assertion across full screener DAG run |
| Full universe daily screen latency (`~2,500` symbols) | `< 15 s` p99 (C11 Lane 2 batch) | Criterion + integration benchmark |
| `ActiveUniverseSnapshot` swap latency (`ArcSwap`) | `< 1 ms` lock-free atomic pointer swap | Hot-path read benchmark in `tf-screener` |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Under [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), a solo operator cannot afford to babysit symbol lists, debug `disk full` alerts at `09:10 IST`, or pay hidden slippage taxes in illiquid stocks. C22 protects the mission's **`<= 15 min/day` weekday ops** and **`<= 60 min/week` governance** budgets through four concrete guarantees:
1. **Zero Wasted Disk, RAM, or Compute:** Focuses `80%+` of L5 capture bandwidth and overnight [C17 AutoFactory](C17_autonomous_alpha_loop.md) compute on the **Top-20 active intraday `MIS` candidates per broker (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX, permanent lossless `CompactL5Codec v2`)**, while rolling Tier-B `> 180d` L5 into lossless **`CompactL1Summary` (`~1.9 B/row`)** nightly at `02:30 IST` and virtualizing Gold rolling indicators (`ADR-C13-05`), holding **`~29 GB` 5-yr bootstrap + `~15 GB/yr` live (`<= 45 GB` cap on `256 GB` SSD)**.
2. **Zero Slippage Bleed on Dead Books:** Enforcing strict trailing 20d turnover, spread, and L5 depth thresholds plus **Aug 30, 2024 SEBI F&O eligibility (`MQSOS ₹75L`, `MWPL ₹1,500Cr`, `ADDV ₹35Cr`)** keeps strategies out of thin books where transaction costs + impact devour gross edge.
3. **Zero Unintended Margin Lockup:** Rejecting any contract whose single-lot SPAN+ELM margin (incl. expiry `+2%` ELM) exceeds `c16.max_single_trade_margin_pct * deployable_capital` (default `35%`) guarantees every Top-20 instrument is actually tradable at the solo account size, while live execution allocates strictly across **Top-20 active intraday `MIS` candidates per broker** in decreasing-conviction order (`conviction_bps >= 7_500`).
4. **Offline Single-Host Portability (Zero Cloud Lock-In):** Move cleanly between any laptop, desktop, or unknown Linux/macOS cloud VM via **`tf-cli portable export` / `tf-cli portable import`** (`usb_vault_crypt` `/Volumes/TrueFillVault` or optional `gdrive_ultra_crypt` + `tf-cli archive migrate-off-gdrive`), with `tf-cli host detect` auto-scaling every resource limit on arrival.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C22-*`)

#### `FR-C22-01` — Hard Eligibility Disqualifiers (Fail-Closed Gate)
Before any symbol enters scoring, it MUST pass **all 6** deterministic disqualifier gates evaluated against the pinned [C10 `rules_snapshot_hash`](C10_bitemporal_market_rules_ledger.md), [C03 margin tables](C03_indian_rms_span_charges.md), [C16 capital policy](C16_user_constraints_policy_engine.md), and trailing 20-trading-day [C13 Silver](C13_medallion_data_pipeline.md) statistics. Any failure marks `eligibility_status = 'DISQUALIFIED'` with exact `disqualify_reason`:
1. **Permanent Regulatory Exclusion & SEBI F&O Eligibility (2021–2026 Bitemporal):** **Permanent exclusion of `PCA`, `T2T` (Trade-to-Trade), `ASM Stage I–IV`, `GSM` stocks, and ALL MCX agricultural (`AGRI`) contracts**, plus **chronic MWPL F&O ban** (`mwpl_ban_days_60d >= 3` ban days in trailing `60` trading days). Historical 2021–2026 F&O membership tracks exact bitemporal **additions & removals** and enforces **Aug 30, 2024 SEBI F&O eligibility** (`MQSOS >= ₹75L`, `MWPL >= ₹1,500Cr`, `ADDV >= ₹35Cr`).
2. **Single-Lot Margin Concentration:** [C03](C03_indian_rms_span_charges.md) single-lot `SPAN + ELM` margin `> c16.max_single_trade_margin_pct * deployable_capital` (default `35%` = `3_500 bps` of deployable capital).
3. **Minimum Trailing 20d Median Turnover:** Segment-specific floor:
   - NSE/BSE Cash Equity (`EQ`): `< ₹50 Cr` (`50_000_000_000` paise = `₹500,000,000`)
   - Index / Stock F&O (`FUT`/`OPT`): `< ₹250 Cr` (`250_000_000_000` paise)
   - MCX Commodities (`COMMODITY`): `< ₹150 Cr` (`150_000_000_000` paise)
4. **Maximum Median Bid-Ask Spread:** Trailing 20d median quoted spread `> 15 bps` for `EQ` / `FUT`, or `> 80 bps` for `ATM` options.
5. **Minimum L5 Book Depth:** Trailing 20d median cumulative bid+ask depth (each side) within `10 bps` of mid-price `< 5×` target lot size (for `EQ`, target lot = `min(₹50,000 notional qty, default_lot)`).
6. **Unresolved Corporate Action Data Gap:** Any unresolved [C10](C10_bitemporal_market_rules_ledger.md) corporate action adjustment (`split`, `bonus`, `demerger`, `symbol_rename`) lacking verified continuity hash inside the trailing lookback window.

#### `FR-C22-02` — 7-Factor Integer Fixed-Point Scoring (`0..=10_000` bps)
Every eligible symbol receives a deterministic `i32` composite score in `[0..=10_000]` basis points computed purely with integer arithmetic (`i128` intermediates, zero `f32`/`f64`):
```text
Score_bps = (2_500 * S_liq
           + 2_000 * S_spread_l5
           + 1_500 * S_vol_tradability
           + 1_500 * S_opt_chain
           + 1_000 * S_cap_fit
           + 1_000 * S_regime_fit
           +   500 * S_edge_probe) / 10_000
```
Each sub-score lies strictly in `[0..=10_000]` bps:
- `S_liq` (`0.25`): Trailing 20d median turnover & volume consistency (days meeting floor).
- `S_spread_l5` (`0.20`): Tightness of median bid-ask spread + L5 depth-to-lot ratio within `10 bps`.
- `S_vol_tradability` (`0.15`): Sweet-spot realized volatility (ATR% / HV20) + intraday efficiency ratio (penalizes dead flat books and erratic circuit-prone spikes).
- `S_opt_chain` (`0.15`): Option chain completeness (`ATM ± 8` active quoted strikes, tight ATM IV spread, OI concentration; EQ-only non-F&O symbols score `0`).
- `S_cap_fit` (`0.10`): Headroom of single-lot margin vs `c16.max_single_trade_margin_pct * deployable_capital` and lot-sizing granularity.
- `S_regime_fit` (`0.10`): Alignment with the active [C06 Macro Regime](C06_market_regime_engine.md) probability vector (falls back to neutral `5_000 bps` during Phase 1 before C06 is live).
- `S_edge_probe` (`0.05`): **Zero-tuning fixed-formula sanity probe** (fixed non-parameterized directional persistence + mean-reversion z-score + VRP spread check). **HARD ISOLATION INVARIANT:** `S_edge_probe` tunes **zero** parameters, reads **no** holdout split, writes **nothing** to `registry_trials`, and **NEVER** increments [C14 `global_n`](C14_permutation_search_registry.md).
- **Deterministic Tie-Break:** Exact score ties break by `blake3("truefill:c22:tiebreak:v1" || run_date_yyyymmdd || underlying_symbol)` ascending — `100%` reproducible across macOS ARM64 and Linux CI.

*(Full integer formulas and 4 worked numeric examples — `NIFTY`, `RELIANCE`, `CRUDEOIL`, and a disqualified ASM/illiquid midcap — live in [SUB-C22 Section 1](subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md).)*

#### `FR-C22-03` — Top-20 Intraday `MIS` Universe & Honest Storage Allocation (`~15 GB/yr` Live / `~29 GB` 5-Yr Bootstrap, `<= 45 GB` Cap on `256 GB` SSD)
| Tier Enum | Default Underlying Cap | Contract / Strike Scope | Capture Cadence, Aging & Codec | Amortized Annual Volume |
|---|---|---|---|---|
| **`TIER_A_FULL_L5` (Active Intraday `MIS` Universe)** | **Top-20 per broker (`<= 52` active symbols):** **`20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX Non-Agri** | Near + Next expiry `ATM ± 8` strikes + spot/fut (zero `PCA`/`T2T`/`ASM`/`GSM`, zero MCX agri) | Tick-by-tick full L5 under **`CompactL5Codec v2`** (`ZSTD(9)` hot / **`ZSTD(19)` cold `>180d`**); **`>90d` `ATM ± 6` outer-wing** aging; **2021–2024 cold archive via on-the-fly Black-76 L5 synthesis** | Permanent core L5 |
| **`TIER_B_1S_L1`** | **`30` runner-ups** | Near expiry `ATM ± 4` strikes + spot/fut | Lossless L5 for **`180d`**, then nightly **`02:30 IST`** aged to lossless **`CompactL1Summary` (`~1.9 B/row`)**; `1s`/`1m` OHLCV intact | Rolled `> 180d` |
| **`TIER_C_1M_BARS`** | Broad NSE Nifty-500 / F&O / MCX Non-Agri list (cap `c22.tier_c_max_symbols = 650`) | Underlying spot + front-month futures + EOD Bhavcopy chain summary | `1`-minute OHLCV + OI + EOD Bhavcopy (`ZSTD(9)`/`ZSTD(19)` cold) | Compact `1m` bars |
| **Combined Silver + Gold + PG** | — | Full local Lakehouse + permanent PG (`< 120 MB/yr`) | `~15 GB/yr` live incremental; `~29 GB` 5-yr bootstrap (`2021–2026`) | **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)** |

Core index slots (`NIFTY`, `BANKNIFTY`, `SENSEX`, `FINNIFTY`) occupy the `4` Dhan Index Chain slots unless an unresolved C10 regulatory halt exists. Live execution allocates across the **Top-20 active intraday `MIS` candidates per broker (`<= 52` active symbols)** strictly in **decreasing-conviction order** (`conviction_bps >= 7_500`) inside each broker's `08:45 IST` pre-market `allocatable_margin` and `daily_max_loss` (zero `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` single-symbol lock).

#### `FR-C22-04` — Anti-Churn Hysteresis & Hard Position-Pinning (`RACE-20`)
To prevent noisy score oscillations around rank `12` or `42` from thrashing WebSocket subscriptions and fragmenting continuous L5 histories:
- **Entry Threshold:** An unpromoted eligible symbol enters `TIER_A_FULL_L5` (or `TIER_B_1S_L1`) only if `score_bps >= c22.entry_score_bps` (default `7_000 bps`, `[5_500..9_000]`) AND its segment cap has an open slot (or an unpinned incumbent has completed demotion cooldown).
- **Exit Threshold & Minimum Dwell:** An incumbent leaves its tier only when `score_bps < c22.exit_score_bps` (default `5_800 bps`, `[3_500..7_500]`; invariant `entry_score_bps - exit_score_bps >= 500 bps`) for **`>= c22.min_dwell_days` consecutive trading days** (default `10`, range `[5..60]`).
- **Hard Position/Cert Pinning (`RACE-20` Guard):** C22 **NEVER** demotes or unsubscribes any underlying carrying `pinned_reason IN ('OPEN_POSITION', 'ACTIVE_CERT', 'PAPER_SHADOW', 'OPERATOR_PIN')` (queried live from C02/C03/C18 + operator overrides). If a pinned symbol breaches exit criteria (or even experiences a mid-session surveillance shock), its state transitions to **`PENDING_DEMOTION`**, keeping full L5 feed live for risk management & exits while blocking *new* research promotion; actual demotion fires only after it is flat AND retired/unpinned.

#### `FR-C22-05` — Daily & Weekly C11 Lane 2 Screener DAGs + Atomic Snapshot Distribution
- **Daily Screener DAG (`16:45 IST`, Mon–Fri trading days):** Runs on [C11 Lane 2](C11_resumable_job_workflow_engine.md) after EOD Bhavcopy/settlement ingest completes (`16:30 IST`). Refreshes turnover/spread/L5 stats, checks hard disqualifiers + mid-session ASM/MWPL changes, updates dwell counters, respects hard pins, writes `screener_runs` / `screener_scores` / `active_universe_members`, and atomically swaps `ActiveUniverseSnapshot` (`ArcSwap`, BLAKE3 `snapshot_hash`).
- **Weekly Rebalance DAG (`Sunday 18:00 IST`):** Re-evaluates `S_edge_probe`, `S_regime_fit`, `screener_tier_budgets` against active `host_runtime_profiles` SSD/RAM ceilings (populated by `crates/tf-compute::host_probe`), executes eligible Tier-A/Tier-B swaps (outside market hours so Monday `08:30 IST` ingestor startup picks up the clean contract list), and prepares [C17 AutoFactory](C17_autonomous_alpha_loop.md)'s weekly research target queue.
- **Publication Contracts:** Atomically stores JSON+hash in Valkey `tf:c22:universe:active` (no TTL expiry — replaced atomically, verified by `snapshot_hash`) and publishes `UniverseUpdatedEvent` on NATS JetStream subject `tf.screener.universe_updated` so `market-ingestor` (`ArcSwap`), `trading-engine`, `research-worker`, and UI update within `< 100 ms`.

#### `FR-C22-06` — Single-Host Auto-Detected Runtime Profile & Concurrent-Session Guard
C22 persists the auto-detected hardware capability record (`host_runtime_profiles`, populated by **`crates/tf-compute::host_probe`** / `tf-cli host detect`) and single-writer active session lock (`host_session_locks`) — zero multi-Mac cluster or LAN/Tailscale sync assumptions (full continuous scaling formulas, `infra/.env.host-auto`, offline `tf-cli portable export`/`import`, pluggable storage remotes, and `TF_EGRESS_PROXY_URL` live in [SUB-C22 Sections 4–5](subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md)):
- **Automatic Unknown-Host Scaling:** Docker RAM `clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`, `TF_LOCAL_AI_ENGINE_MODE = auto` (probing host-native **Splash**/**oMLX** on `127.0.0.1:8000` per `ADR-C15-05`; `TF_OLLAMA_ENABLED` retained as legacy `--profile llm` fallback), `active_disk_cap_gb = floor(usable_free_disk_gb * 0.65)`, Bronze `7d` (`<= 300 GB`) / `14d` (`301–600 GB`) / `30d` (`> 600 GB`), C14 memo **`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`** (`ADR-C13-05`, `~60%` smaller), active PG `< 2.5 GB` (`90d` cold offload, `C21` tax online `< 50 MB/yr`), `MetalBackend` + `Accelerate AMX` on macOS Apple Silicon vs **`CpuSimdBackend` + `faer 0.21.6`** on any unknown Linux cloud VM.
- **Single-Host Concurrent-Session Guard (`RACE-19`):** `host_session_locks` enforces a singleton row (`lock_id = 1`) carrying monotonic `lock_epoch` (`BIGINT`) and `host_fingerprint_hash`. Before connecting live broker sockets or submitting orders, `trading-engine` verifies its local `host_fingerprint_hash` and `lock_epoch` match PostgreSQL; an accidental second-host boot trips `KILLED_FAIL_CLOSED: STALE_HOST_SESSION_LOCK` via [C19](C19_failsafe_kill_switch.md).

#### `FR-C22-07` — Operator Pin / Exclude Override API & Audit Trail
Operators manage universe overrides via `api-gateway` (`/api/v1/screener/*`) and `tf-cli screener`:
- **Tighten / Exclude (TOTP-free, fail-safe):** Operator may immediately exclude any symbol (`MANUAL_EXCLUDE`) or trigger an emergency Tier-B squeeze (`disk pressure`) without TOTP. Excluded symbols with open positions enter `PENDING_DEMOTION` (never abruptly blinding live stop/hedge feeds).
- **Manual Pin (TOTP-gated, eligible-only):** Operator may pin a symbol (`OPERATOR_PIN`) **strictly if it already passes all hard disqualifiers (`FR-C22-01`)**. Manual pinning **CANNOT** bypass `ASM/GSM/ESM/T2T`, chronic `MWPL` bans, unresolved corporate actions, or [C16](C16_user_constraints_policy_engine.md) margin caps — attempting to do so returns `422 Unprocessable Entity` (`HARD_DISQUALIFIER_NON_OVERRIDABLE`). Every override records actor, reason, timestamp, and before/after snapshot hash in `app-audit`.

### 2.2 Configurable Parameters Specification
All parameters reside under `[c22]` and are strictly validated at startup; out-of-range values or broken invariants abort startup cleanly (`ConfigValidationError`).

| Config Key | Type | Default | Unit | Valid `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `c22.tier_a_max_underlyings` | `u16` | `52` | symbols | `[4..60]` | **Top-20 per broker (`<= 52` active: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX Non-Agri)** |
| `c22.tier_a_max_stocks` | `u16` | `20` | symbols | `[0..35]` | Caps `Zerodha` Cash EQ `MIS` candidates (`20`) |
| `c22.tier_a_max_mcx` | `u16` | `12` | symbols | `[0..15]` | Caps `Fyers` MCX Non-Agri commodities (`12`; agri permanently excluded) |
| `c22.tier_a_atm_wings` | `u8` | `8` | strikes/side | `[4..16]` | `ATM ± 8` = `17` strikes × `2` (CE/PE) × `2` expiries (Near+Next) |
| `c22.tier_b_max_underlyings` | `u16` | `30` | symbols | `[10..150]` | Automatically squeezed by disk-pressure guard before touching Tier-A |
| `c22.tier_b_atm_wings` | `u8` | `4` | strikes/side | `[2..8]` | Near-expiry `ATM ± 4` at `1s` L1 conflation |
| `c22.tier_c_max_symbols` | `u16` | `650` | symbols | `[100..2_500]` | Covers Nifty-500 + F&O + MCX `1m` OHLCV + EOD Bhavcopy |
| `c22.min_turnover_eq_cr` | `u32` | `50` | ₹ Crore | `[10..500]` | Trailing 20d median turnover `< floor` disqualifies `EQ` |
| `c22.min_turnover_fno_cr` | `u32` | `250` | ₹ Crore | `[50..2_000]` | Trailing 20d median turnover `< floor` disqualifies Index/Stock F&O |
| `c22.min_turnover_mcx_cr` | `u32` | `150` | ₹ Crore | `[25..1_000]` | Trailing 20d median turnover `< floor` disqualifies MCX |
| `c22.max_median_spread_eq_fut_bps` | `u16` | `15` | bps | `[2..50]` | `> 15 bps` disqualifies `EQ`/`FUT` |
| `c22.max_median_spread_opt_atm_bps` | `u16` | `80` | bps | `[20..250]` | `> 80 bps` disqualifies `ATM` option underlying |
| `c22.min_l5_depth_lot_mult` | `u16` | `5` | × target lot | `[2..25]` | Cumulative L5 depth within `10 bps` `< 5×` lot disqualifies |
| `c22.mwpl_chronic_ban_days_60d` | `u8` | `3` | trading days | `[1..15]` | `>= 3` ban days in trailing `60d` disqualifies |
| `c22.entry_score_bps` | `i32` | `7_000` | bps | `[5_500..9_000]` | Must satisfy `entry_score_bps - exit_score_bps >= 500` |
| `c22.exit_score_bps` | `i32` | `5_800` | bps | `[3_500..7_500]` | Triggers dwell counter increment while `< exit_score_bps` |
| `c22.min_dwell_days` | `u8` | `10` | trading days | `[5..60]` | Consecutive trading days `< exit_score_bps` required for unpinned demotion |
| `c22.daily_storage_budget_mb` | `u32` | `60` | MB/day | `[35..1_000]` | Honest **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)**; crossing `100%` alerts P2, `120%` triggers Tier-B auto-squeeze |
| `c22.session_lock_ttl_sec` | `u32` | `90` | seconds | `[30..300]` | Heartbeat every `session_lock_ttl_sec / 3` (`30s`); expiry fences stale concurrent hosts |
| `c22.session_heartbeat_sec` | `u32` | `30` | seconds | `[10..100]` | Startup invariant: `session_heartbeat_sec <= session_lock_ttl_sec / 3` |

### 2.3 Non-Functional Requirements (`NFR-C22-*`)
| Metric | Exact Target | Verification Method |
|---|---|---|
| Daily screening runtime (`~2,500` symbols) | `< 15 s` p99 (single Mac E-core) | C11 Lane 2 integration benchmark |
| Snapshot hot-path lookup (`ArcSwap`) | `< 1 µs` wait-free read, `< 1 ms` swap | Criterion micro-benchmark |
| Scoring determinism | `100%` bit-identical across macOS ARM64 & Linux x86_64 | Golden integer test suite (`i128` only) |
| Storage footprint compliance | **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)** *(prior `~14 GB/yr` / `~20 GB/yr` superseded)* | Daily Lakehouse manifest byte check |
| Disk headroom safety | `>= 131 GB` free (`256 GB` SSD, `<= 125 GB` cap, `51%` free) / `>= 278 GB` free (`512 GB` SSD, `16+ yrs`) | `host_runtime_profiles` telemetry + C12 P1 alert |
| `S_edge_probe` zero-leak guarantee | `0` C14 `global_n` mutations, `0` holdout peeks | SQL invariant + `arch-tests` check |

---

## 3. Out of Scope

- **Raw Broker WebSocket Framing & Order Execution:** Owned by [C01 Broker Gateway](C01_broker_gateway_market_data.md) and [C02 OMS](C02_oms_l5_simulator.md) (C22 publishes *which* contracts to subscribe).
- **CompactL5Codec Disk Encoding & Medallion Compaction:** Executed inside [C13 Medallion Pipeline](C13_medallion_data_pipeline.md) using the `CompactL5Codec` Parquet schema specified in [SUB-C22](subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md).
- **Strategy Discovery, ML Training, & Multiple-Testing Accounting:** Owned by [C04](C04_automated_strategy_discovery.md), [C05](C05_strategy_ml_runtime_management.md), [C14](C14_permutation_search_registry.md), and [C17](C17_autonomous_alpha_loop.md).
- **Per-Trade Margin Blocking & Pre-Trade RMS:** Owned by [C03 RMS/SPAN](C03_indian_rms_span_charges.md) and [C16 Constraints](C16_user_constraints_policy_engine.md).
- **Automated Cloud-to-Cloud Compute Bursting:** TrueFill is local-first on Apple Silicon; optional cloud storage/egress proxies are strictly pluggable backup/IP adapters documented in [SUB-C22](subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md).

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Precondition | Exact Runtime / Startup Verification Check | Failure Action |
|---|---|---|---|
| `PRE-C22-01` | Valid [C10 `rules_snapshot_hash`](C10_bitemporal_market_rules_ledger.md) loaded with ASM/GSM/ESM/T2T, MWPL ban, and corporate action tables. | Screener DAG queries `tf:rules:snapshot:latest_hash` and confirms non-zero hash + freshness `<= 26h` (trading days). | Abort run (`STALE_C10_RULES`), keep prior `ActiveUniverseSnapshot`, emit C12 P2 alert. |
| `PRE-C22-02` | Trailing 20 trading days of [C13](C13_medallion_data_pipeline.md) Silver OHLCV/spread/L5 stats exist (minimum `10` days for new IPO/listing bootstrap). | Reject symbols with `< 10` sessions; if all `4` core indices lack data, halt universe swap completely. | Preserve previous valid snapshot (`FALLBACK_PRIOR_SNAPSHOT`) + C12 P1 alert. |
| `PRE-C22-03` | Live pinned-symbol query to C02/C03/C18 succeeds before executing any demotion step. | Check DB connectivity and read open positions + `ACTIVE`/`CANARY` certs + `PAPER_SHADOW` strategies inside the same read snapshot. | Skip ALL demotions for this run (promotions allowed if within storage cap) — fail-safe `RACE-20` protection. |
| `PRE-C22-04` | Auto-detected host row exists in `host_runtime_profiles` via `crates/tf-compute::host_probe`. | Startup check runs `host_probe` and upserts `host_fingerprint_hash` + continuous scaling fields (`infra/.env.host-auto`). | Refresh runtime record automatically (`tf-cli host detect`). |
| `PRE-C22-05` | Singleton `host_session_locks` row (`lock_id = 1`) exists and matches `tf-trading-engine` `lock_epoch` in `LIVE` mode. | Live boot verifies `host_fingerprint_hash == self && lock_epoch == local_epoch && expires_at > now()`. | Trigger C19 `KILLED_FAIL_CLOSED: STALE_HOST_SESSION_LOCK` immediately (`RACE-19`). |
| `PRE-C22-06` | [C16](C16_user_constraints_policy_engine.md) `deployable_capital_paise` and `max_single_trade_margin_pct` are populated and non-zero. | Screener reads C16 policy snapshot prior to `FR-C22-01` Gate 2 check. | Fail closed (`MISSING_C16_POLICY`); refuse to admit unvetted symbols. |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All v1 functional and non-functional requirements (`FR-C22-01` through `FR-C22-07`, `NFR-C22-*`), all 6 `m0021` PostgreSQL tables with RBAC grants and reversible `down()`, the 7-factor integer scoring math, `CompactL5Codec`, synthetic L5 on-the-fly materializer, `host_probe` unknown-host continuous auto-scaling, offline portable switch (`tf-cli portable export`/`import`), and pluggable storage/egress adapters are **100% specified** across this document and [SUB-C22](subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md). Zero v1 gaps remain.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Unbounded Multi-Host Concurrent Active-Active Sharding:** Permanently excluded for solo-operator single-host simplicity (`host_session_locks` enforces single live writer, `RACE-19`; `host_runtime_profiles.role_mode` schema tracks `'ACTIVE_LIVE'`, `'OFFLINE_STANDBY'`, and `'RETIRED'`).
- **Extensible Promotion & Sector Columns (Included in v1 DDL):** `active_universe_members.promoted_via` (`'INTRADAY_VOL_SHOCK'`) and `screener_scores.sector_code` ship directly in v1 `m0021` DDL with zero future migration required.

---

## 6. Architecture, Diagrams & `rust-app-scaffold` Mapping

### 6.1 Component Architecture & Dataflow
```mermaid
flowchart TB
    classDef ext fill:#1e293b,stroke:#64748b,color:#f8fafc,stroke-width:1.5px;
    classDef core fill:#0f766e,stroke:#2dd4bf,color:#f0fdfa,stroke-width:2px;
    classDef store fill:#1d4ed8,stroke:#60a5fa,color:#eff6ff,stroke-width:1.5px;
    classDef host fill:#7c2d12,stroke:#fb923c,color:#fff7ed,stroke-width:1.5px;
    classDef gate fill:#6d28d9,stroke:#a78bfa,color:#f5f3ff,stroke-width:1.5px;

    subgraph UP["Upstream Truth Sources"]
        C10["C10 Rules & Surveillance\n(ASM/GSM/MWPL/CorpAct)"]:::ext
        C13["C13 Silver Stats\n(20d Turnover/Spread/L5)"]:::ext
        C03["C03/C16 Margin & Cap\n(SPAN+ELM, 35% Limit)"]:::ext
        C06["C06 Macro Regime\n(Prob Vector / Neutral)"]:::ext
        PIN["C02/C18 Live Pins\n(Open Pos, Active Cert)"]:::ext
    end

    subgraph C22["crates/tf-screener (C11 Lane 2: 16:45 IST Daily / Sun 18:00 IST Weekly)"]
        DISQ["FR-C22-01\nHard Disqualifier Gate\n(6 Fail-Closed Checks)"]:::core
        SCORE["FR-C22-02\n7-Factor Integer Scorer\n(0..10_000 bps + Hash Tie)"]:::core
        PROBE["S_edge_probe (5%)\nZero-Tuning Fixed Probe\n(Isolated from C14 N)"]:::gate
        ALLOC["FR-C22-03\n3-Tier Storage Allocator\n(A:12 / B:30 / C:650)"]:::core
        HYST["FR-C22-04\nAnti-Churn Hysteresis\n(& Hard Position Pinning)"]:::gate
        SNAP["FR-C22-05\nActiveUniverseSnapshot\n(ArcSwap + BLAKE3 Hash)"]:::core
    end

    subgraph INFRA["Persistence, Bus & Single-Host Fencing"]
        PG["PostgreSQL 17 (m0021)\n6 Screener & Host Tables"]:::store
        VK["Valkey 8\n(tf:c22:universe:active)"]:::store
        NATS["NATS JetStream\n(tf.screener.universe_updated)"]:::store
        LOCK["host_session_locks (RACE-19)\nSingle-Host Auto-Detected"]:::host
    end

    subgraph DOWN["Downstream Consumers"]
        ING["C01 market-ingestor\n(CompactL5Codec ~55-80 MB/d)"]:::ext
        C17["C17 AutoFactory\n(Tier-A Alpha Queue)"]:::ext
        UI["UI Cockpit & tf-cli\n(/api/v1/screener/*)"]:::ext
        C19["C19 Kill Switch\n(STALE_HOST_SESSION_LOCK)"]:::host
    end

    C10 & C13 & C03 --> DISQ
    DISQ --> SCORE
    C06 --> SCORE
    PROBE -.->|"fixed 0.05 weight\n(NO C14 global_n)"| SCORE
    SCORE --> ALLOC
    PIN --> HYST
    ALLOC --> HYST
    HYST --> SNAP
    SNAP --> PG & VK & NATS
    NATS --> ING & C17 & UI
    UI -.->|"Pin/Exclude API"| HYST
    LOCK -->|"verify epoch"| ING
    LOCK -.->|"mismatch"| C19
```

### 6.2 Symbol Tier Lifecycle & `RACE-20` Pinning State Machine
```mermaid
stateDiagram-v2
    [*] --> CANDIDATE_UNIVERSE : Loaded from NSE/BSE/MCX master

    CANDIDATE_UNIVERSE --> DISQUALIFIED : Fails FR-C22-01 (ASM/GSM/MWPL/Margin/Liq/Spread/Gap)
    DISQUALIFIED --> CANDIDATE_UNIVERSE : Cleared in later C10/C13 EOD snapshot

    CANDIDATE_UNIVERSE --> TIER_C_1M_BARS : Passes basic listing + 1m bar eligible
    TIER_C_1M_BARS --> TIER_B_1S_L1 : Score >= 7_000 bps & Tier-B slot free
    TIER_B_1S_L1 --> TIER_A_FULL_L5 : Score >= 7_000 bps & segment cap free (or core index)
    TIER_C_1M_BARS --> TIER_A_FULL_L5 : Fast promotion on free slot + Score >= 7_000 bps

    TIER_A_FULL_L5 --> DWELL_WATCH : Score < 5_800 bps (day 1..9 of min_dwell_days=10)
    DWELL_WATCH --> TIER_A_FULL_L5 : Score recovers >= 5_800 bps (counter reset to 0)

    DWELL_WATCH --> PENDING_DEMOTION : Dwell >= 10d AND pinned_reason IS NOT NULL (RACE-20!)
    TIER_A_FULL_L5 --> PENDING_DEMOTION : Mid-session ASM/Manual Exclude while pinned
    PENDING_DEMOTION --> TIER_A_FULL_L5 : Unpinned & score recovers >= 5_800 bps
    PENDING_DEMOTION --> TIER_B_1S_L1 : Flat & retired & unpinned (safe unsubscribe!)

    DWELL_WATCH --> TIER_B_1S_L1 : Dwell >= 10d AND unpinned
    TIER_B_1S_L1 --> TIER_C_1M_BARS : Dwell >= 10d (< 5_800 bps) & unpinned
    TIER_B_1S_L1 --> TIER_C_1M_BARS : Emergency disk-pressure squeeze (unpinned only)
    TIER_A_FULL_L5 --> TIER_C_1M_BARS : Post-flat DISQUALIFIED removal
```

### 6.3 Daily Screening (`16:45 IST`) & Offline Portable Switch Sequence
```mermaid
sequenceDiagram
    autonumber
    participant C11 as "C11 Lane 2 Scheduler"
    participant SCR as "tf-screener (event-worker)"
    participant C10 as "C10 / C13 / C03 / C16"
    participant PG as "PostgreSQL 17 (m0021)"
    participant BUS as "Valkey 8 + NATS"
    participant ING as "C01 market-ingestor"
    participant C17 as "C17 AutoFactory"

    C11->>SCR: Trigger ScreenerDailyRun (16:45 IST)
    SCR->>C10: Load pinned rules_snapshot_hash, 20d Silver stats, SPAN margins, C16 cap
    SCR->>PG: Query live pins (OPEN_POSITION, ACTIVE_CERT, PAPER_SHADOW, OPERATOR_PIN)
    SCR->>SCR: Run FR-C22-01 (disqualifiers) + FR-C22-02 (7-factor i128 bps score)
    SCR->>SCR: Run FR-C22-03/04 (3-tier cap, 10d dwell, RACE-20 pinning -> PENDING_DEMOTION)
    SCR->>PG: Single TX: insert screener_runs, screener_scores, upsert active_universe_members
    SCR->>BUS: Atomic Valkey SET tf:c22:universe:active + NATS tf.screener.universe_updated
    BUS-->>ING: ArcSwap ActiveUniverseSnapshot (< 1 ms swap, apply diff next session/safe window)
    BUS-->>C17: Refresh Tier-A target queue (0 mutations to C14 global_n)
    Note over SCR,PG: Weekly Sun 18:00 IST repeats with full S_edge_probe + tier budget check
    Note over PG,ING: Host move uses offline tf-cli portable export/import (see SUB-C22 Sec 5)
```

### 6.4 Exact Rust Crate Layout (`crates/tf-screener`)
```text
crates/tf-screener/
├── Cargo.toml            # publish = false, #![forbid(unsafe_code)], workspace lints
└── src/
    ├── lib.rs            # Public UniverseScreener facade & error types
    ├── config.rs         # ScreenerConfig ([c22] validation, exact [min..max] invariants)
    ├── types.rs          # TierCode, PinnedReason, DisqualifyReason, HostRuntimeProfile, ActiveUniverseSnapshot
    ├── disqualifiers.rs  # FR-C22-01 6 fail-closed hard disqualifier gates (pure integer)
    ├── scoring.rs        # FR-C22-02 7-factor i128 bps scorer + BLAKE3 deterministic tie-break
    ├── edge_probe.rs     # Fixed zero-tuning 5% S_edge_probe (compile-time isolated from tf-ledger/C14)
    ├── allocator.rs      # FR-C22-03 3-tier allocation & core-index reservation + disk-squeeze logic
    ├── hysteresis.rs     # FR-C22-04 7000/5800 bps dwell counter + RACE-20 hard pinning guard
    ├── snapshot.rs       # ArcSwap lock-free reader, BLAKE3 snapshot digest, Valkey/NATS codecs
    ├── host_runtime.rs   # FR-C22-06 host_runtime_profiles & host_session_locks fencing (host_probe)
    └── overrides.rs      # FR-C22-07 operator pin/exclude rules (blocks non-eligible hard pins)
```

### 6.5 Key Rust Structs, Enums & Traits
```rust
use chrono::NaiveDate;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum TierCode {
    TierC1mBars = 1,
    TierB1sL1 = 2,
    TierAFullL5 = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum SegmentClass {
    CoreIndex = 1,
    NseStockEqFno = 2,
    McxCommodity = 3,
    CashEquityOnly = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PinnedReason {
    OpenPosition,
    ActiveCert,
    PaperShadow,
    OperatorPin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum DisqualifyReason {
    AsmStageActive,
    GsmActive,
    EsmActive,
    T2tSegment,
    ChronicMwplBan60d,
    SingleLotMarginCapExceeded,
    LowMedianTurnover20d,
    WideMedianSpread20d,
    ThinL5DepthWithin10Bps,
    UnresolvedCorpActionGap,
    InsufficientHistory,
    ManualExclude,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum BudgetTierCode {
    Compact256g,
    Standard512g,
    Large1tPlus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum HostComputeBackend {
    MetalAppleSilicon,
    CpuSimdLinux,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FactorScoresBps {
    pub s_liq: i32,
    pub s_spread_l5: i32,
    pub s_vol_tradability: i32,
    pub s_opt_chain: i32,
    pub s_cap_fit: i32,
    pub s_regime_fit: i32,
    pub s_edge_probe: i32, // Zero-tuning fixed probe; NEVER touches C14 global_n
    pub total_bps: i32,    // Exact i128 weighted sum in 0..=10_000
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UniverseMember {
    pub underlying: String,
    pub exchange: String,
    pub segment_class: SegmentClass,
    pub tier: TierCode,
    pub atm_wings: u8,
    pub score_bps: i32,
    pub consecutive_below_exit_days: u16,
    pub pinned_reason: Option<PinnedReason>,
    pub pending_demotion: bool,
    pub est_daily_bytes: u64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ActiveUniverseSnapshot {
    pub run_id: Uuid,
    pub as_of_date: NaiveDate,
    pub rules_snapshot_hash: [u8; 32],
    pub snapshot_hash: [u8; 32], // BLAKE3("truefill:c22:universe:v1" || canonical_members)
    pub members: Vec<UniverseMember>,
    pub est_total_daily_bytes: u64,
}

#[async_trait::async_trait]
pub trait UniverseScreener: Send + Sync {
    async fn run_screen(&self, run_kind: RunKind, as_of_date: NaiveDate) -> Result<ActiveUniverseSnapshot, ScreenerError>;
    fn current_snapshot(&self) -> std::sync::Arc<ActiveUniverseSnapshot>;
    async fn apply_operator_override(&self, req: OverrideRequest) -> Result<UniverseMember, ScreenerError>;
    async fn verify_host_session_lock(&self, host_fp: &str, local_epoch: i64) -> Result<(), ScreenerError>;
}
```

### 6.6 Exact PostgreSQL 17 DDL — `m0021_tf_c22_screener_and_host_runtime.rs` (6 Tables)
All migrations implement reversible `up()` and `down()` inside `crates/app-migrations/src/m0021_tf_c22_screener_and_host_runtime.rs`.

```sql
-- 1. screener_runs: Immutable audit header per daily/weekly/manual run
CREATE TABLE screener_runs (
    run_id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    run_kind                TEXT NOT NULL CHECK (run_kind IN ('DAILY_EOD','WEEKLY_REBALANCE','MANUAL_DRY_RUN','EMERGENCY_DISK_SQUEEZE')),
    as_of_date              DATE NOT NULL,
    rules_snapshot_hash     BYTEA NOT NULL CHECK (octet_length(rules_snapshot_hash) = 32),
    c13_snapshot_hash       BYTEA NOT NULL CHECK (octet_length(c13_snapshot_hash) = 32),
    c16_policy_version      INTEGER NOT NULL CHECK (c16_policy_version >= 1),
    deployable_cap_paise    BIGINT NOT NULL CHECK (deployable_cap_paise > 0),
    c06_macro_regime        TEXT NOT NULL DEFAULT 'NEUTRAL_BOOTSTRAP',
    universe_snapshot_hash  BYTEA NOT NULL UNIQUE CHECK (octet_length(universe_snapshot_hash) = 32),
    candidates_evaluated    INTEGER NOT NULL CHECK (candidates_evaluated >= 0),
    disqualified_count      INTEGER NOT NULL CHECK (disqualified_count >= 0),
    tier_a_count            INTEGER NOT NULL CHECK (tier_a_count >= 0),
    tier_b_count            INTEGER NOT NULL CHECK (tier_b_count >= 0),
    tier_c_count            INTEGER NOT NULL CHECK (tier_c_count >= 0),
    pinned_kept_count       INTEGER NOT NULL DEFAULT 0 CHECK (pinned_kept_count >= 0),
    est_daily_bytes         BIGINT NOT NULL CHECK (est_daily_bytes >= 0),
    status                  TEXT NOT NULL CHECK (status IN ('COMPLETED','FALLBACK_PRIOR','FAILED')),
    duration_ms             INTEGER NOT NULL CHECK (duration_ms >= 0),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_screener_runs_date_kind ON screener_runs (as_of_date DESC, run_kind);

-- 2. screener_scores: Per-symbol disqualifier verdict + exact 7-factor integer bps score
CREATE TABLE screener_scores (
    run_id                  UUID NOT NULL REFERENCES screener_runs(run_id) ON DELETE CASCADE,
    underlying              TEXT NOT NULL,
    exchange                TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    segment_class           TEXT NOT NULL CHECK (segment_class IN ('CORE_INDEX','NSE_STOCK_EQ_FNO','MCX_COMMODITY','CASH_EQUITY_ONLY')),
    sector_code             TEXT NOT NULL DEFAULT 'UNKNOWN', -- Extension hook for RFC-C22-02
    eligible                BOOLEAN NOT NULL,
    disqualify_reason       TEXT CHECK (disqualify_reason IS NULL OR disqualify_reason IN (
                                'ASM_STAGE_ACTIVE','GSM_ACTIVE','ESM_ACTIVE','T2T_SEGMENT',
                                'CHRONIC_MWPL_BAN_60D','SINGLE_LOT_MARGIN_CAP_EXCEEDED',
                                'LOW_MEDIAN_TURNOVER_20D','WIDE_MEDIAN_SPREAD_20D',
                                'THIN_L5_DEPTH_WITHIN_10BPS','UNRESOLVED_CORP_ACTION_GAP',
                                'INSUFFICIENT_HISTORY','MANUAL_EXCLUDE'
                            )),
    s_liq_bps               INTEGER NOT NULL DEFAULT 0 CHECK (s_liq_bps BETWEEN 0 AND 10000),
    s_spread_l5_bps         INTEGER NOT NULL DEFAULT 0 CHECK (s_spread_l5_bps BETWEEN 0 AND 10000),
    s_vol_trad_bps          INTEGER NOT NULL DEFAULT 0 CHECK (s_vol_trad_bps BETWEEN 0 AND 10000),
    s_opt_chain_bps         INTEGER NOT NULL DEFAULT 0 CHECK (s_opt_chain_bps BETWEEN 0 AND 10000),
    s_cap_fit_bps           INTEGER NOT NULL DEFAULT 0 CHECK (s_cap_fit_bps BETWEEN 0 AND 10000),
    s_regime_fit_bps        INTEGER NOT NULL DEFAULT 0 CHECK (s_regime_fit_bps BETWEEN 0 AND 10000),
    s_edge_probe_bps        INTEGER NOT NULL DEFAULT 0 CHECK (s_edge_probe_bps BETWEEN 0 AND 10000),
    total_score_bps         INTEGER NOT NULL DEFAULT 0 CHECK (total_score_bps BETWEEN 0 AND 10000),
    tiebreak_hash           BYTEA NOT NULL CHECK (octet_length(tiebreak_hash) = 32),
    rank_in_segment         INTEGER CHECK (rank_in_segment IS NULL OR rank_in_segment >= 1),
    median_turnover_paise   BIGINT NOT NULL DEFAULT 0 CHECK (median_turnover_paise >= 0),
    median_spread_bps       INTEGER NOT NULL DEFAULT 0 CHECK (median_spread_bps >= 0),
    single_lot_margin_paise BIGINT NOT NULL DEFAULT 0 CHECK (single_lot_margin_paise >= 0),
    mwpl_ban_days_60d       SMALLINT NOT NULL DEFAULT 0 CHECK (mwpl_ban_days_60d >= 0),
    assigned_tier           TEXT CHECK (assigned_tier IS NULL OR assigned_tier IN ('TIER_A_FULL_L5','TIER_B_1S_L1','TIER_C_1M_BARS')),
    PRIMARY KEY (run_id, exchange, underlying)
);
CREATE INDEX idx_screener_scores_rank ON screener_scores (run_id, eligible, total_score_bps DESC, tiebreak_hash ASC);
CREATE INDEX idx_screener_scores_sector ON screener_scores (run_id, sector_code) WHERE eligible = true;

-- 3. active_universe_members: Live materialized universe with dwell state & RACE-20 pinning
CREATE TABLE active_universe_members (
    exchange                    TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    underlying                  TEXT NOT NULL,
    segment_class               TEXT NOT NULL CHECK (segment_class IN ('CORE_INDEX','NSE_STOCK_EQ_FNO','MCX_COMMODITY','CASH_EQUITY_ONLY')),
    tier                        TEXT NOT NULL CHECK (tier IN ('TIER_A_FULL_L5','TIER_B_1S_L1','TIER_C_1M_BARS')),
    atm_wings                   SMALLINT NOT NULL CHECK (atm_wings BETWEEN 0 AND 16),
    promoted_via                TEXT NOT NULL CHECK (promoted_via IN ('CORE_RESERVE','SCORE_PROMOTION','OPERATOR_PIN','INTRADAY_VOL_SHOCK')),
    latest_score_bps            INTEGER NOT NULL CHECK (latest_score_bps BETWEEN 0 AND 10000),
    consecutive_below_exit_days SMALLINT NOT NULL DEFAULT 0 CHECK (consecutive_below_exit_days >= 0),
    pinned_reason               TEXT CHECK (pinned_reason IS NULL OR pinned_reason IN ('OPEN_POSITION','ACTIVE_CERT','PAPER_SHADOW','OPERATOR_PIN')),
    pending_demotion            BOOLEAN NOT NULL DEFAULT false,
    manual_excluded             BOOLEAN NOT NULL DEFAULT false,
    override_actor              TEXT,
    override_reason             TEXT,
    est_daily_bytes             BIGINT NOT NULL DEFAULT 0 CHECK (est_daily_bytes >= 0),
    entered_tier_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_run_id                 UUID NOT NULL REFERENCES screener_runs(run_id),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (exchange, underlying),
    CONSTRAINT chk_pin_cannot_silently_drop CHECK (
        NOT (pending_demotion = true AND pinned_reason IS NULL AND manual_excluded = false)
    )
);
CREATE INDEX idx_active_universe_tier ON active_universe_members (tier, pending_demotion);

-- 4. screener_tier_budgets: Auto-scaled storage & symbol slot caps (host_probe)
CREATE TABLE screener_tier_budgets (
    budget_tier_code        TEXT PRIMARY KEY CHECK (budget_tier_code IN ('COMPACT_256G','STANDARD_512G','LARGE_1T_PLUS')),
    tier_a_max_underlyings  SMALLINT NOT NULL CHECK (tier_a_max_underlyings BETWEEN 4 AND 50),
    tier_a_max_stocks       SMALLINT NOT NULL CHECK (tier_a_max_stocks BETWEEN 0 AND 35),
    tier_a_max_mcx          SMALLINT NOT NULL CHECK (tier_a_max_mcx BETWEEN 0 AND 12),
    tier_a_atm_wings        SMALLINT NOT NULL CHECK (tier_a_atm_wings BETWEEN 4 AND 16),
    tier_b_max_underlyings  SMALLINT NOT NULL CHECK (tier_b_max_underlyings BETWEEN 10 AND 150),
    tier_b_atm_wings        SMALLINT NOT NULL CHECK (tier_b_atm_wings BETWEEN 2 AND 8),
    tier_c_max_symbols      SMALLINT NOT NULL CHECK (tier_c_max_symbols BETWEEN 100 AND 2500),
    daily_silver_cap_mb     INTEGER NOT NULL CHECK (daily_silver_cap_mb BETWEEN 60 AND 1000),
    local_bronze_days       SMALLINT NOT NULL CHECK (local_bronze_days BETWEEN 3 AND 90),
    pg_cold_offload_days    SMALLINT NOT NULL CHECK (pg_cold_offload_days BETWEEN 30 AND 730),
    max_total_disk_gb       INTEGER NOT NULL CHECK (max_total_disk_gb BETWEEN 80 AND 2000),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 5. host_runtime_profiles: Auto-detected single-host hardware record (tf-compute::host_probe)
CREATE TABLE host_runtime_profiles (
    host_fingerprint_hash   TEXT PRIMARY KEY,
    display_name            TEXT NOT NULL,
    os_name                 TEXT NOT NULL,
    arch_name               TEXT NOT NULL,
    budget_tier_code        TEXT NOT NULL REFERENCES screener_tier_budgets(budget_tier_code),
    role_mode               TEXT NOT NULL CHECK (role_mode IN ('ACTIVE_LIVE','OFFLINE_STANDBY','RETIRED')),
    total_ram_gb            SMALLINT NOT NULL CHECK (total_ram_gb >= 8),
    p_cores                 SMALLINT NOT NULL DEFAULT 0,
    e_cores                 SMALLINT NOT NULL DEFAULT 0,
    vcpus                   SMALLINT NOT NULL CHECK (vcpus >= 1),
    usable_free_disk_gb     INTEGER NOT NULL CHECK (usable_free_disk_gb >= 64),
    active_disk_cap_gb      INTEGER NOT NULL CHECK (active_disk_cap_gb >= 32),
    docker_mem_cap_mb       INTEGER NOT NULL CHECK (docker_mem_cap_mb >= 3072),
    has_metal_gpu           BOOLEAN NOT NULL DEFAULT false,
    ollama_enabled          BOOLEAN NOT NULL DEFAULT false, -- legacy Docker Ollama flag; host Splash/oMLX preferred per ADR-C15-05 (local_ai_engine_mode)
    is_battery_powered      BOOLEAN NOT NULL DEFAULT false,
    is_fanless_laptop       BOOLEAN NOT NULL DEFAULT false,
    thermal_duty_pct        SMALLINT NOT NULL CHECK (thermal_duty_pct BETWEEN 40 AND 100),
    metal_mem_cap_pct       SMALLINT NOT NULL CHECK (metal_mem_cap_pct BETWEEN 0 AND 70),
    c14_memo_cap_gib        SMALLINT NOT NULL CHECK (c14_memo_cap_gib BETWEEN 2 AND 16),
    egress_proxy_profile    TEXT NOT NULL DEFAULT 'ISP_STATIC_IP',
    archive_remote_profile  TEXT NOT NULL DEFAULT 'usb_vault_crypt',
    last_free_ssd_gb        INTEGER,
    last_seen_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 6. host_session_locks: Singleton fencing lock preventing accidental concurrent second-host boot (RACE-19)
CREATE TABLE host_session_locks (
    lock_id                 SMALLINT PRIMARY KEY CHECK (lock_id = 1),
    host_fingerprint_hash   TEXT NOT NULL REFERENCES host_runtime_profiles(host_fingerprint_hash),
    lock_epoch              BIGINT NOT NULL CHECK (lock_epoch >= 1),
    lock_state              TEXT NOT NULL CHECK (lock_state IN ('ACTIVE','EXPORTING','RELEASED')),
    last_wal_seq            BIGINT NOT NULL DEFAULT 0 CHECK (last_wal_seq >= 0),
    last_wal_blake3         BYTEA NOT NULL CHECK (octet_length(last_wal_blake3) = 32),
    acquired_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    heartbeat_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at              TIMESTAMPTZ NOT NULL
);

-- SQL RBAC Grants (extending m0020 4-role isolation)
GRANT SELECT, INSERT, UPDATE ON screener_runs, screener_scores, active_universe_members,
    screener_tier_budgets, host_runtime_profiles, host_session_locks TO tf_live_role;
GRANT SELECT ON screener_runs, screener_scores, active_universe_members,
    screener_tier_budgets, host_runtime_profiles, host_session_locks TO tf_paper_role;
GRANT SELECT ON screener_runs, screener_scores, active_universe_members,
    screener_tier_budgets, host_runtime_profiles TO tf_autofactory_role;
REVOKE INSERT, UPDATE, DELETE ON screener_runs, screener_scores, active_universe_members,
    host_session_locks FROM tf_autofactory_role; -- AutoFactory can NEVER manipulate live universe or session lock
REVOKE ALL ON screener_runs, screener_scores, active_universe_members,
    screener_tier_budgets, host_runtime_profiles, host_session_locks FROM tf_tax_role;
```

**Reversible `down()`:** Revokes role grants above, then drops `host_session_locks`, `host_runtime_profiles`, `screener_tier_budgets`, `active_universe_members`, `screener_scores`, `screener_runs` in exact FK-safe reverse order.

### 6.7 Valkey 8, NATS JetStream, REST & CLI Contracts
- **Valkey 8 Keyspace (`truefill-redis-cache`, payload `<= 1 MiB`, no `KEYS`):**
  - `tf:c22:universe:active` -> Canonical JSON `ActiveUniverseSnapshot` (atomic `SET` + `snapshot_hash`).
  - `tf:host:session_lock` -> Cached read-only mirror of `host_session_locks` (`TTL = session_lock_ttl_sec`; PostgreSQL remains authoritative for fencing!).
- **NATS JetStream (`TF_GOVERNANCE_RISK`):**
  - `tf.screener.universe_updated` — Publishes `{run_id, run_kind, as_of_date, universe_snapshot_hash, tier_a_count, tier_b_count, est_daily_bytes, pinned_kept_count}`.
  - `tf.host.session_lock_changed` — Publishes `{host_fingerprint_hash, lock_epoch, lock_state}`.
- **REST OpenAPI 3.1 Endpoints (`api-gateway`):**

| Endpoint | Method | Purpose | Auth / Gate |
|---|---|---|---|
| `/api/v1/screener/universe` | `GET` | Current `ActiveUniverseSnapshot` (filter by `tier`, `pinned_reason`, `pending_demotion`) | Operator JWT |
| `/api/v1/screener/runs` | `GET` | Paginated `screener_runs` audit history & daily byte estimates | Operator JWT |
| `/api/v1/screener/runs/{run_id}/scores` | `GET` | Ranked 7-factor `i32` bps scores & disqualifier reasons | Operator JWT |
| `/api/v1/screener/runs/trigger` | `POST` | Run `MANUAL_DRY_RUN` or `EMERGENCY_DISK_SQUEEZE` | Operator JWT (no TOTP) |
| `/api/v1/screener/overrides/exclude` | `POST` | Immediately exclude symbol (`MANUAL_EXCLUDE`; pinned -> `PENDING_DEMOTION`) | Operator JWT (no TOTP) |
| `/api/v1/screener/overrides/pin` | `POST` | Pin **already-eligible** symbol (`OPERATOR_PIN`; blocks disqualified with `422`) | Operator JWT + **TOTP** |
| `/api/v1/host/status` | `GET` | Auto-detected `host_runtime_profiles`, live SSD/RAM telemetry, current `host_session_locks` | Operator JWT |
| `/api/v1/host/portable-export` | `POST` | Export encrypted portable snapshot to `usb_vault_crypt` (or optional `gdrive_ultra_crypt`) | Operator JWT + **TOTP** |

- **CLI Subcommands (`bins/tf-cli`):**
  - `tf-cli screener status` | `tf-cli screener explain <SYMBOL>` | `tf-cli screener run --dry-run`
  - `tf-cli screener exclude <SYMBOL> --reason "..."` | `tf-cli screener pin <SYMBOL> --totp <CODE> --reason "..."`
  - `tf-cli host detect` *(probes hardware + writes `infra/.env.host-auto`)* | `tf-cli portable export` | `tf-cli portable import`
  - `tf-cli archive sync` | `tf-cli archive migrate-off-gdrive --dest usb_vault_crypt`

### 6.8 Cross-Cluster Integration & Handshake Matrix
| Peer Component | Direction | Exact Handshake Contract | Failure-Propagation Invariant |
|---|---|---|---|
| [C01 Market Data](C01_broker_gateway_market_data.md) | C22 -> C01 | `ActiveUniverseSnapshot` via NATS `tf.screener.universe_updated` + `ArcSwap` | Subscribes exact Tier-A `ATM ± 8` L5 + Tier-B `ATM ± 4` `1s` L1 + Tier-C `1m`; keeps `PENDING_DEMOTION` feeds alive. |
| [C03 RMS/SPAN](C03_indian_rms_span_charges.md) & [C16 Constraints](C16_user_constraints_policy_engine.md) | C03/C16 -> C22 | Single-lot SPAN+ELM margin + `deployable_capital_paise` + `max_single_trade_margin_pct` | Fail closed (`PRE-C22-06`): never admits unvetted margin contract; operator pin cannot bypass `35%` cap. |
| [C06 Regime](C06_market_regime_engine.md) | C06 -> C22 | Latest Macro Regime probabilities feeding `S_regime_fit` (`10%`) | Defaults cleanly to neutral `5_000 bps` during Phase 1 bootstrap before C06 deploys. |
| [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | C10 -> C22 | `rules_snapshot_hash`, ASM/GSM/ESM/T2T, MWPL bans (`60d`), corp actions | Stale or missing C10 snapshot aborts DAG (`FALLBACK_PRIOR`), keeping last good universe. |
| [C11 Jobs](C11_resumable_job_workflow_engine.md) & [C12 Alerts](C12_notification_alerting_engine.md) | Bidirectional | Runs `ScreenerDailyRun` (`16:45 IST`) / `ScreenerWeeklyRebalance` (`Sun 18:00 IST`) on Lane 2; emits P1/P2 alerts | Alerts on `STALE_C10_RULES`, `DISK_SQUEEZE_ACTIVE`, `PINNED_ASM_SHOCK`, `STALE_HOST_SESSION_LOCK`. |
| [C13 Lakehouse](C13_medallion_data_pipeline.md) | Bidirectional | Reads 20d Silver stats; writes daily universe partition tags for `CompactL5Codec v2`, cold `>180d` `ZSTD(19)` compaction & `>90d` `ATM ± 6` outer-wing aging | Enforces **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)** |
| [C14 Registry](C14_permutation_search_registry.md) & [C17 AutoFactory](C17_autonomous_alpha_loop.md) | C22 -> C17 (isolated from C14) | Feeds ranked Tier-A universe into C17 Stage 1 search queue | `S_edge_probe` **0** writes to `registry_trials`, **0** increments to `cumulative_unique_trials_n`. |
| [C04 Discovery](C04_automated_strategy_discovery.md), [C05 ML](C05_strategy_ml_runtime_management.md), [C15 Compute](C15_apple_silicon_compute_engine.md) | Bidirectional | C22 reads `host_runtime_profiles` (`host_probe`) Metal cap (`35%`/`40%`/`50%`), thermal duty (`70%`/`90%`/`100%`), C14 memo cap (`clamp(floor(usable_free_disk_gb*0.03), 2, 16) GiB`) | AC-only Lane 3 guard enforced on battery-powered fanless laptops (`M2 Air`). |
| [C18 Gates](C18_lifecycle_broker_approval_gates.md) & [C19 Kill Switch](C19_failsafe_kill_switch.md) | Bidirectional | C18 supplies `ACTIVE_CERT`/`PAPER_SHADOW` pins; C19 enforces `KILLED_FAIL_CLOSED: STALE_HOST_SESSION_LOCK` | Dual-layer defense against `RACE-19` & `RACE-20`. |
| [C20 Chaos](C20_chaos_verification_harness.md), [C23 Data Analytics](C23_data_analytics_and_readiness.md) & [UI](UI_operator_command_center.md) | Bidirectional | C20 drills `RACE-19`/`RACE-20`/`CompactL5Codec` round-trip; C23 consumes Tier-A/B/C universe list (`12`/`30`/`<= 650`) for daily coverage/gap rollups; UI renders Universe, Overrides & Host Runtime tab | TOTP required for pin/portable export; zero-TOTP exclude/squeeze. |

---

## 7. Comprehensive Edge Cases & Failure Modes (`EC-C22-01..12`)

| ID | Edge Case / Failure Mode | Detection Signal | Deterministic Handling & Recovery |
|---|---|---|---|
| `EC-C22-01` | **`RACE-20` Pinned Demotion:** Tier-A stock drops `< 5_800 bps` for `10d` while holding an open live position or active C18 cert | `pinned_reason IS NOT NULL` during dwell expiry | Set `pending_demotion = true`, keep full L5 feed live, block new entries/R&D, demote only after flat + unpinned/retired. |
| `EC-C22-02` | **Mid-Session ASM/GSM or MWPL Ban Shock:** Exchange puts a held Tier-A stock into ASM Stage I or MWPL ban | C10 urgent rules update during or after session | Immediately mark `eligible = false`; if flat -> demote next safe window; if held -> `PENDING_DEMOTION` + C12 `P1` (`PINNED_ASM_SHOCK`), halt new entries via C03/C18. |
| `EC-C22-03` | **Expiry-Roll ATM Shift:** Weekly/monthly expiry day shifts `ATM` strike by `±500 pts` | C01 option chain spot-anchor delta `> 2` strike steps | Re-center `ATM ± 8` (Tier-A) / `ATM ± 4` (Tier-B) dynamically within existing contract budget; old expired series auto-drops post-`15:30 IST`. |
| `EC-C22-04` | **Unresolved Corporate Action Split / Demerger:** Broker feed reports `2:1` split before C10 ledger ratio is verified | `FR-C22-01` Gate 6 (`UNRESOLVED_CORP_ACTION_GAP`) | Disqualify from new promotion until C10 verifies ratio; if pinned, keep L5 live + block strategy signals + emit C12 P1. |
| `EC-C22-05` | **Insufficient Core Index Data:** C13 Silver ingest fails, leaving `< 10d` stats for `NIFTY`/`BANKNIFTY`/`SENSEX`/`FINNIFTY` | `PRE-C22-02` sanity check fails | Abort swap, record `screener_runs.status = 'FALLBACK_PRIOR'`, retain prior `ActiveUniverseSnapshot`, fire C12 P1 alert. |
| `EC-C22-06` | **Disk-Pressure Emergency Tier-B Squeeze:** Free SSD drops below host budget (`active_disk_cap_gb = floor(usable_free_disk_gb * 0.65)`) or daily bytes `> 120%` budget | Storage monitor / C11 trigger | Run `EMERGENCY_DISK_SQUEEZE`: demote unpinned `TIER_B_1S_L1` to `TIER_C_1M_BARS` (starting lowest score), prune expired verified Bronze (`7d`/`14d`/`30d`), emit C12 P1; **never** drop `TIER_A_FULL_L5` pinned symbols. |
| `EC-C22-07` | **Exact Score Tie at Rank 25 / Rank 75 Boundary:** Two eligible stocks both score `7_420 bps` | Identical `total_score_bps` in allocator sort | Break deterministically by `blake3("truefill:c22:tiebreak:v1" || run_date || underlying)` ascending — identical across ARM64 & Linux. |
| `EC-C22-08` | **Stale Valkey / NATS Snapshot on Ing-Boot:** `market-ingestor` restarts while Valkey is cold | Valkey `tf:c22:universe:active` miss or hash mismatch | Fall back directly to PostgreSQL `active_universe_members` + latest `COMPLETED` `screener_runs` row; repopulate Valkey atomically. |
| `EC-C22-09` | **`S_edge_probe` Zero-Leak Guarantee Test:** Future developer accidentally adds a parameter sweep or C14 call inside `edge_probe.rs` | `arch-tests` import ban (`tf-screener` forbidden from importing `tf-ledger::registry`) + SQL check | Compile-time build failure in CI + post-DAG check asserts `Δ cumulative_unique_trials_n == 0`. |
| `EC-C22-10` | **Accidental Concurrent Second-Host Boot (`RACE-19`):** A second machine starts against the same DB while `lock_epoch` is held | `verify_host_session_lock()` detects `host_fingerprint_hash != holder` or `local_epoch != db_epoch` | Instantly trip C19 `KILLED_FAIL_CLOSED: STALE_HOST_SESSION_LOCK`, prevent broker WS connect / order submit, push P0 alert. |
| `EC-C22-11` | **Operator Attempts to Pin Disqualified ASM/Over-Margin Stock:** Manual `POST /api/v1/screener/overrides/pin` with TOTP on ASM stock | `overrides.rs` runs `FR-C22-01` before accepting pin | Reject with HTTP `422` (`HARD_DISQUALIFIER_NON_OVERRIDABLE`), write denied attempt to `app-audit`. |
| `EC-C22-12` | **Fanless Laptop Running Heavy Research on Battery Power:** Unplugged laptop (`is_battery_powered && is_fanless_laptop`) attempts Lane 3 compute | `host_runtime_profiles` + macOS `IOPSCopyPowerSourcesInfo` check | Pause Lane 3 C17/C14 sweeps gracefully until AC power restored; keep live/monitoring lightweight daemons healthy. |

---

## 8. ADRs & RFCs

### `ADR-C22-01` — Honest Top-20 Intraday Universe Screening (`ADR-C13-07`: `~15.0 GB/yr` Live / `~29.0 GB` 5-Yr / `<= 45 GB` Cap)
- **Status:** Accepted (v1)
- **Context:** Full-market L5 tick capture for `2,000+` NSE/BSE/MCX symbols overwhelms `256 GB` / `512 GB` SSDs and wastes compute on illiquid, wide-spread, or surveillance-restricted symbols.
- **Decision:** Allocate symbols into Top-20 active intraday `MIS` candidates per broker (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX Non-Agri, permanent exclusion of `PCA`/`T2T`/`ASM`/`GSM` & MCX agri, 2021–2026 bitemporal F&O additions/removals & Aug 30, 2024 SEBI eligibility `MQSOS ₹75L`, `MWPL ₹1,500Cr`, `ADDV ₹35Cr`), `TIER_B_1S_L1`: `30` runner-ups, and `TIER_C_1M_BARS`: `<= 650`. Budget **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)** with on-the-fly Black-76 L5 synthesis for 2021–2024 cold archive *(prior `12` Tier-A / `~14 GB/yr` / `~20 GB/yr` / `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` superseded)*.
- **Alternatives Considered:** (1) Record full NSE/MCX L5 universe (rejected: overflows `256 GB` SSD in `< 6 weeks`). (2) Hardcode static list of 10 tickers forever (rejected: misses rotating liquid stock F&O and commodity regimes).
- **Consequences:** `~29.0 GB` 5-yr bootstrap (`~15.0 GB/yr` live + `~14.0 GB` cold `2021–2024` on-the-fly Black-76 L5 synthesis) stays inside the **`<= 45 GB` ceiling on a `256 GB` SSD** (`>= 211 GB` free headroom), with `0 GB` permanent Gold features and zero quality loss on the active Top-20 universe.

### `ADR-C22-02` — Position/Cert-Pinned Anti-Churn Hysteresis Guard (`RACE-20`)
- **Status:** Accepted (v1)
- **Context:** Naive daily top-N ranking flips borderline symbols every week, fragmenting L5 history and risking blind live positions if a symbol exits top-25 mid-trade.
- **Decision:** Require `>= 7_000 bps` to enter, `< 5_800 bps` for `>= 10` consecutive trading days to exit, and hard-pin any underlying with `OPEN_POSITION`, `ACTIVE_CERT`, `PAPER_SHADOW`, or `OPERATOR_PIN` inside `PENDING_DEMOTION` until flat and retired.
- **Alternatives Considered:** (1) Immediate daily rank-swap (rejected: severe subscription churn and live-risk blindness). (2) Manual unsubscribe confirmations (rejected: violates `<= 15 min/day` solo ops target).
- **Consequences:** Zero orphaned live feeds (`RACE-20`) and stable continuous L5 datasets for backtesting.

### `ADR-C22-03` — Zero-Tuning Lightweight Edge Probe Isolated From C14 `global_n`
- **Status:** Accepted (v1)
- **Context:** Screening candidates with optimized backtests before C04/C17 discovery silently introduces selection bias (p-hacking) that escapes [C14 `cumulative_unique_trials_n`](C14_permutation_search_registry.md).
- **Decision:** Cap `S_edge_probe` at `5%` (`500 bps`) using a fixed, zero-parameter statistical formula evaluated strictly on rolling causal windows; forbid `tf-screener` from importing `tf-ledger::registry` or touching holdout splits.
- **Alternatives Considered:** (1) Run mini-WFO sweeps during screening (rejected: explodes multiple-testing bias and overnight compute). (2) Omit tradability signal completely (rejected: wastes Tier-A slots on structurally noisy untradable names).
- **Consequences:** Mild tie-break signal for genuinely tradable instruments with zero contamination of C14 DSR math.

### `RFC-C22-01` — Intraday Volatility-Shock Fast-Track Promotion to Tier-B Watchlist
- **Problem:** Sudden mid-session news catalysts (earnings shock, RBI surprise, crude geopolitics) can turn a Tier-C symbol explosively liquid before the `16:45 IST` EOD screener runs.
- **Proposal:** Allow `market-ingestor` to emit a rate-limited promotion request (max `3` symbols/day, non-ASM/MWPL-clean only, spare storage headroom required) into `TIER_B_1S_L1` (`1s` L1, `+~1.5 MB/day`), tagging `promoted_via = 'INTRADAY_VOL_SHOCK'`.
- **Target:** v1 Phase 4 (optional config flag, default off).

### `RFC-C22-02` — Sector-Concentration Cap & Factor-Neutral Stock F&O Diversification
- **Problem:** In banking or IT rallies, pure liquidity + vol scoring can pack `10+` of the `16` NSE Stock F&O Tier-A slots with correlated private banks, reducing portfolio diversification for [C06](C06_market_regime_engine.md).
- **Proposal:** Add an optional soft sector cap (`max_stocks_per_sector = 3`) using the already-populated `screener_scores.sector_code` column once 90 days of live multi-stock attribution data exists.
- **Target:** v1 Phase 4 (optional config flag, default off).

---

## 9. Verification & Component Definition of Done (8-Gate Contract)

Aligned with the universal 8-gate contract in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md), `C22` is complete when all 8 gates pass:
1. **Gate 1 — Spec Parity:** All `FR-C22-01..07`, `[c22]` bounds, `m0021` 6-table DDL + RBAC grants, `ActiveUniverseSnapshot`, Valkey/NATS keys, REST/CLI commands, and [SUB-C22](subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md) contracts match 1:1.
2. **Gate 2 — Code Hygiene:** `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; zero `f32`/`f64` inside `scoring.rs`, `disqualifiers.rs`, `hysteresis.rs`.
3. **Gate 3 — Static, Arch & Deny Gates:** `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test -p arch-tests` enforces `#![forbid(unsafe_code)]` and forbids `tf-screener` from depending on `tf-ledger::registry` (`ADR-C22-03`); `cargo deny check` green.
4. **Gate 4 — Unit & Property Tests:** Exact match on all 4 worked numeric examples (`NIFTY=9175`, `RELIANCE=7810`, `CRUDEOIL=7560`, `MIDCAP_ASM=DISQUALIFIED`); tie-break determinism across shuffled inputs; `CompactL5Codec` `100,000`-tick `proptest` bit-exact round-trip proof (`SUB-C22`).
5. **Gate 5 — Real-Infra Integration Tests:** `m0021` (`m0021_tf_c22_screener_and_host_runtime.rs`) `up -> down -> up` on PostgreSQL 17; `tf_autofactory_role` denied write on `host_session_locks` & `active_universe_members`; Valkey fallback read-through; NATS publish verification.
6. **Gate 6 — Benchmarks & Latency SLAs:** Full `~2,500`-symbol screen `< 15 s` p99; `ArcSwap` read `< 1 µs`; combined Silver+Gold+PG **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD)**.
7. **Gate 7 — Docs & OpenAPI Contracts:** `scripts/dump-and-diff-openapi.sh` zero diff on `/api/v1/screener/*` & `/api/v1/host/*`; ADRs/RFCs synced in [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md).
8. **Gate 8 — Solo-Ops Drills & Alerts:** `RACE-20` pinned-demotion drill passes (`0` unsubscribes); `RACE-19` concurrent second-host drill triggers `KILLED_FAIL_CLOSED: STALE_HOST_SESSION_LOCK` (Drill `D13`); `EMERGENCY_DISK_SQUEEZE` drill shrinks Tier-B while protecting Tier-A (Drill `D14`); `Δ global_n == 0` verified after full DAG run.

### 9.1 Symbol Picker Paper UI Reference Screens (`64` Artboards / `16` Pages)
Rendered full-page scrollable references bundled in [`design/paper/screens/11-symbol-picker/`](../design/paper/screens/11-symbol-picker/):

![Symbol Picker — Full-Page Top 12 Picks](../design/paper/screens/11-symbol-picker/11-1-symbol-picker-full-page-top-12-picks.png)
![Symbol Picker — Edge Cases & Review Warnings](../design/paper/screens/11-symbol-picker/11-2-symbol-picker-edge-cases-review-warnings.png)
![Symbol Picker — Empty, First-Time, Loading & Error States](../design/paper/screens/11-symbol-picker/11-3-symbol-picker-empty-first-time-loading-error.png)
![Symbol Picker — Popups, Drawers & Interactions](../design/paper/screens/11-symbol-picker/11-4-symbol-picker-popups-drawers-interactions.png)

---

## 10. Traversal

- **Previous:** [C21 — Indian ITR Tax Engine](C21_indian_itr_tax_accounting.md) | **Next:** [UI — Operator Command Center](UI_operator_command_center.md)
- **Deep Recursive Sub-Spec:** [SUB-C22 — Scoring Math, `CompactL5Codec`, Auto-Host Scaling & Portable Sync Spec](subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md)
- **Implementation Plan:** [P1-f10 — C22 Screener & Fleet Storage](../implementation_plan/phase1/P1_f10_c22_screener_and_fleet_storage.md) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Connected Components:** [C01 Market Data](C01_broker_gateway_market_data.md) | [C04 Discovery](C04_automated_strategy_discovery.md) | [C05 ML](C05_strategy_ml_runtime_management.md) | [C06 Regime](C06_market_regime_engine.md) | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C13 Lakehouse](C13_medallion_data_pipeline.md) | [C14 Registry](C14_permutation_search_registry.md) | [C15 Compute](C15_apple_silicon_compute_engine.md) | [C16 Constraints](C16_user_constraints_policy_engine.md) | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](C19_failsafe_kill_switch.md) | [C20 Chaos](C20_chaos_verification_harness.md) | [C23 Data Analytics](C23_data_analytics_and_readiness.md) | [UI Cockpit](UI_operator_command_center.md)

---

## Paper UI Permutation Design Captures

### 11.5 · Symbol Picker — Excluded & Blocked Instruments (PCA / T2T / F&O Ban)

![11.5 · Symbol Picker — Excluded & Blocked Instruments (PCA / T2T / F&O Ban)](../design/paper/screens/11-symbol-picker/11-5-symbol-picker-excluded-pca-t2t-ban.png)

### 11.6 · Symbol Picker — Historical F&O Additions, Removals & Lot Changes (2021–2026)

![11.6 · Symbol Picker — Historical F&O Additions, Removals & Lot Changes (2021–2026)](../design/paper/screens/11-symbol-picker/11-6-symbol-picker-historical-fno-changes.png)
