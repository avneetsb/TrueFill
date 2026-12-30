# C08 — Decision Ledger, Trade Journal & Post-Exit RL Engine

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C08` |
| **Build Phase** | Phase 3 |
| **Primary Crates** | `crates/tf-ledger` (shared with [C14](C14_permutation_search_registry.md)) |
| **Helper Modules** | `tf_ledger::waterfall`, `tf_ledger::counterfactual`, `tf_ledger::rl_pack`, `tf_ledger::similarity`, `tf_ledger::postmortem`, `tf_ledger::journal_rollups`, `tf_ledger::timing_cf`, `tf_ledger::evolution`, `tf_ledger::compare` (backed by `ingestion`, `attribution`, `counterfactual`, `rl`, `postmortem`, `journal`) |
| **Service Binaries** | `tf-event-worker` (`services/event-worker`: async WAL writer, C11 post-exit DAG, RL Parquet packer, grounded post-mortems); `tf-api-gateway` (`services/api-gateway`: journal, replay, `pgvector` similarity APIs); lock-free ring emitter linked into `tf-trading-engine` (`services/trading-engine`) |
| **Docker Containers / macOS `launchd` Daemons** | Docker: `truefill-event-worker`, `truefill-api-gateway`, `truefill-db`, `truefill-redis` (`truefill-redis-safety` + `truefill-redis-cache`), `truefill-nats`, optional legacy `truefill-ollama` (`--profile llm`); Host-native AI bridge: `host.docker.internal:8000/v1` (**Splash**/**oMLX**, `$0` default, `ADR-C15-05`); Native macOS producer: `com.truefill.trading-engine` (`QOS_CLASS_USER_INTERACTIVE`, P-Core) |
| **SeaORM Migration ID(s)** | `m0016_tf_c08_decision_ledger_pgvector.rs` (monthly partitioned `decision_ledger` & `trade_actions`, `post_exit_outcomes`, `pgvector` HNSW `m=16, ef_construction=64`, `chk_waterfall_exact_zero`, `chk_live_cert_present`) + `m0020_tf_c20_chaos_ui_and_sql_roles.rs` (`BRIN` indexes on `signal_ts_ns`/`ts_ns` & 4-role isolation) + `m0022_tf_c23_data_analytics_and_journal_rollups.rs` (`3` C08 tables: `journal_period_rollups`, `trade_timing_counterfactuals`, `rl_learning_snapshots` + `5` [C23](C23_data_analytics_and_readiness.md) tables = `8` tables total) + `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` (`rl_replay_manifests`, `rl_ope_evaluations`, `rl_feedback_directives`; **`< 120 MB/yr` total permanent PG records budget** per `ADR-C13-06`) |
| **Lint Policy** | `#![forbid(unsafe_code)]` (`[lints] workspace = true`: `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `await_holding_lock`, `exit`, `dbg_macro`, `float_cmp` = `"deny"`; `crates/arch-tests` **`ARCH-09`** float-free money in `tf-ledger::waterfall`) |
| **Deep Recursive Sub-Spec** | [C08 / C14 / C17 Sub-Spec — Decision Ledger Waterfall, Canonical Registry & AutoFactory Isolation](subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) |
| **Implementation Plan & Beads** | [P3 — C04 / C07 / C08 / UI3](../implementation_plan/phase3/P3_f6_f7_f8_c08_ledger_and_ui3.md) (`tf-p3-f6..f7`) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Profitability Pillar** | **(A) Alpha Generation** (Primary) + **(B) Execution, Cost & Tax Leakage Reduction** (Secondary) — per [Pillar 1](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) |
| **Scaffold Reuse** | `PostgreSQL 17 + pgvector + pg_duckdb`, `NATS JetStream` (`TF_EXECUTION_LEDGER`, `TF_TAX_LIVE_FILLS`), `Valkey 8`, `app-pools`, `app-jobs` (C11), `app-audit`, `app-llm` (host **Splash**/**oMLX** via `host.docker.internal:8000/v1` or legacy Ollama), `app-io`, `app-telemetry`, `Arrow/Parquet` |
| **Upstream Deps** | [C01 Market Data](C01_broker_gateway_market_data.md), [C02 OMS](C02_oms_l5_simulator.md), [C03 RMS](C03_indian_rms_span_charges.md), [C04 Strategies](C04_automated_strategy_discovery.md), [C05 ML](C05_strategy_ml_runtime_management.md), [C06 Regime](C06_market_regime_engine.md), [C07 Position Mgmt](C07_position_management.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C10 Rules](C10_bitemporal_market_rules_ledger.md), [C11 Jobs](C11_resumable_job_workflow_engine.md), [C13 Lakehouse](C13_medallion_data_pipeline.md) |
| **Downstream Users** | [C05 ML](C05_strategy_ml_runtime_management.md), [C06 Regime](C06_market_regime_engine.md), [C12 Alerts](C12_notification_alerting_engine.md), [C17 AutoFactory](C17_autonomous_alpha_loop.md), [C18 Gates](C18_lifecycle_broker_approval_gates.md), [C21 Tax Engine](C21_indian_itr_tax_accounting.md), [C23 Data Analytics](C23_data_analytics_and_readiness.md), [UI](UI_operator_command_center.md) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Plain-English Problem Statement
Ordinary trading journals only save four numbers: entry time, entry price, exit time, and exit price. That summary hides almost every fact needed to improve a trading system. It cannot tell you whether your stop-loss was slightly too tight, whether your [Meta-Labeling](../GLOSSARY.md) filter accidentally blocked your biggest winning trades, how much money leaked into [L5 Orderbook Depth](../GLOSSARY.md) slippage versus Indian statutory taxes ([STT / CTT](../GLOSSARY.md)), or what happened in the market five minutes after you exited.

**C08 turns TrueFill into an honest, continuously learning journal and feedback engine.** For every signal that fires—whether the system **took** the trade or **skipped/blocked** it—C08 freezes the exact market, Greek, regime, ML, and margin picture at decision time, tracks every fill and adjustment while the trade is open, attributes every single paisa of final profit or loss into six clean buckets, watches real prices *after* exit to run [Counterfactual Analysis](../GLOSSARY.md), and packs verified histories into columnar [Parquet](../GLOSSARY.md) experience tables for [Offline RL](../GLOSSARY.md).

### 1.2 Target User Stories & Operator Outcomes
- **Trade Replay & Ghost Curve (Solo Trader):** Open any historical `LIVE`, `PAPER`, or `SHADOW` trade in the [UI](UI_operator_command_center.md) and scrub tick-by-tick through the L5 orderbook, [Black-76](../GLOSSARY.md) Greeks, [C06](C06_market_regime_engine.md) regime probabilities, [C07](C07_position_management.md) pyramids/rolls, trailing stop-loss path, exact rupee attribution waterfall, and a post-exit **"what happened next" ghost curve**.
- **Unbiased Filter Audit (ML Engineer):** Inspect every signal blocked by [C05](C05_strategy_ml_runtime_management.md), [C06](C06_market_regime_engine.md), [C03](C03_indian_rms_span_charges.md), [C16](C16_user_constraints_policy_engine.md), [C18](C18_lifecycle_broker_approval_gates.md), or [C19](C19_failsafe_kill_switch.md), scored through real slippage and fees, to prove whether each filter is genuinely saving drawdown or silently deleting edge.
- **Instant Historical Analogs (Live Operator):** Query `pgvector` for the 20 past trades whose market structure, L5 flow, Greeks, and regime looked most like the current setup, seeing their real win rate, [MAE / MFE](../GLOSSARY.md), and post-exit regret in under 50 milliseconds.
- **Grounded Daily & Weekly Post-Mortems (Risk Owner):** Receive a plain-English daily end-of-day (EOD) and weekly summary via [C12](C12_notification_alerting_engine.md) highlighting slippage leaks, top missed setups, live-vs-shadow parity drift, and strategy decay—where every single number is computed in deterministic Rust and verified before display.

### 1.3 Success Metrics
| Outcome Metric | Concrete Target | Measurement Source |
|---|---|---|
| Exact accounting integrity | `0 paise` waterfall discrepancy across `100%` of closed trades | Rust invariant check on close + Postgres `CHECK` |
| Executed-trade durability | `0` dropped `taken = true` records across DB/network outages | C20 Postgres pause chaos drill |
| Post-exit counterfactual completeness | `>= 99.0%` of eligible closed/skipped decisions scored by `EOD + 1` trading day | C11 post-exit DAG SLA metric |
| RL dataset cleanliness | `100%` of exported RL episodes have `coverage_pct >= 98.0%` and zero future-leak fields | Parquet Gold schema & coverage validator |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Under [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), a single operator running a `₹25 Lakh`–`₹1 Crore` Indian equity/F&O/MCX book has strictly **`<= 15 minutes / day`** for weekday operations and **`<= 60 minutes / week`** for weekend governance. C08 compounds solo net-of-cost profitability without manual spreadsheet journaling through four closed-loop mechanisms:
1. **Zero-Paise Slippage & Fee Leak Attribution:** In real Indian derivatives unit economics, letting combined L5 implementation shortfall plus statutory charges drift from `18%` to `40%` of gross alpha destroys `~₹1.47 Lakh/year` on a `₹25 Lakh` portfolio. C08's exact integer waterfall (`0 paise` delta enforced by Rust `verify_zero_discrepancy()` and SQL `chk_waterfall_exact_zero`) immediately pinpoints whether a live strategy's dip came from signal decay, regime mismatch, ML sizing, C07 exit timing, L5 slippage (`> 35%` cost drag triggers [C18](C18_lifecycle_broker_approval_gates.md) `PROBATION`), or statutory fees.
2. **Post-Exit Counterfactual Compounding Loop:** Instead of guessing whether stops are too tight or exits leave money on the table, C08's unattended C11 Lane 2 job replays `+5m..EXPIRY` horizons and `4` alternative actions through real [C02](C02_oms_l5_simulator.md) L5 depth and [C03](C03_indian_rms_span_charges.md) statutory fees, packing strictly causal `>= 98.0%`-coverage experience rows (with `>= 5%` stratified skipped signals) into Parquet Gold so [C05](C05_strategy_ml_runtime_management.md) Offline RL improves exits continuously with zero manual labeling.
3. **5-Minute Post-Close & 15-Minute Weekend Review:** Grounded `app-llm` (host-native **Splash**/**oMLX** via `host.docker.internal:8000/v1`, `$0.00` default, `ADR-C15-05`; optional legacy `truefill-ollama`) daily EOD (`15:45–16:00 IST`) and weekly post-mortems strip `<think>…</think>` blocks and pass the deterministic Rust Hallucination Guard before reaching [C12](C12_notification_alerting_engine.md), letting the solo operator spot slippage drift, filter-missed winners, and live-vs-shadow decay inside the `<= 5 min` post-close scan and `<= 60 min/week` governance window.
4. **Zero-Contamination Statutory Tax Handoff:** Emitting strictly `mode = 'LIVE' AND is_virtual_netting = false AND broker_id IN (1..3)` (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX — zero AngelOne/Upstox) fills with separated `stt_ctt` and verified 12-char `ISIN` onto `tf.ledger.tax.live_fills` keeps [C21](C21_indian_itr_tax_accounting.md) audit-ready every night without manual broker-statement reconciliation.

### 1.5 World-Class Trade Journaling Research Benchmark (4 Leaders vs TrueFill)
To guarantee `C08` operates as a complete, institutional-grade trade journal—not merely a raw audit log—its schema and analytics were benchmarked against the four leading retail/pro trade journaling platforms and upgraded to meet and exceed every capability natively in safe Rust (`Int64` paise, real Indian L5 orderbook depth, exact statutory charges, and closed-loop offline RL):

| Platform | Best-in-Class Reference Capabilities | How TrueFill `C08` Meets & Exceeds Natively |
|---|---|---|
| **TradesViz** | 5-second / tick-level MAE & MFE; theoretical vs running P&L excursion; risk-bounded exit simulator (`Exit Efficiency = Actual / Best Exit` within original stop envelope); multi-variable scatter analytics. | Tick-accurate **L5-executable** MAE/MFE (`bid_1`/`ask_1` walk, not midpoint candles); dual theoretical-vs-realized excursion waterfall; **14-point risk-bounded exit simulator** clamped to original stop-loss envelope (`exit_offset_pnl_paise INT[]`); multi-dimensional rollups across 11 `group_by` keys (`journal_period_rollups`) feeding [C23](C23_data_analytics_and_readiness.md) & UI scatter matrices. |
| **TraderSync** | *Price* vs *Position* MAE/MFE (handling pyramiding/scaling); Best Exit & **Rolling Time-Forward Exits** (`+5m, +10m, +15m, +30m, +60m, EOD`); behavioral leak tracking. | Explicit **both** `price_mae/mfe` (per-unit underlying move) **and** `position_mae/mfe` (equity-curve excursion accounting for [C07](C07_position_management.md) pyramids, scale-outs & option rolls); rolling forward exits inside the 14-point vector **plus** `+1d` and `EXPIRY` horizons in `post_exit_outcomes`; automated behavioral leak tagging (`mistake_tags[]`). |
| **TradeZella** | Clean Daily / Weekly / Monthly calendar P&L heatmap; automated broker sync; multi-playbook tagging; tick-by-tick replay with L2/L5 depth & time-and-sales. | **Daily / Weekly / Monthly / Yearly** rollups in **both Calendar (`Jan–Dec`) and Indian Financial Year (`Apr–Mar`)** modes; automated real-time sync from `Dhan=1`, `Zerodha=2`, `Fyers=3` (zero CSV uploads); structured `playbook_tags[]` + `entry_reason_code` / `exit_reason_code`; deterministic L5 depth + Black-76 Greeks + ghost-curve tick replay. |
| **Edgewonk** | Rule-break & mistake tagging; qualitative *"What if I followed my stop/plan?"* impact simulator; Trade Management Optimizer score. | Quantified `rule_break_flag` + `mistake_tags[]` + exact `what_if_followed_plan_delta_paise` priced via [C02](C02_oms_l5_simulator.md) L5 + [C03](C03_indian_rms_span_charges.md) statutory fees; **Execution Efficiency Quadrant** (`OPTIMAL` / `EARLY_PREMATURE` / `GOOD_ENTRY_LEAKY_EXIT` / `CHASED_ENTRY_GREAT_RESCUE`) with `entry_efficiency_bps`, `exit_efficiency_bps`, `edge_ratio_bps`, and `giveback_bps`. |

**TrueFill Unique Institutional Advantages (Beyond Every Commercial Journal):**
1. **Exact Indian L5 Orderbook Walk + `0 Paise` Budget 2026 Statutory Charge Waterfall:** Every fill and counterfactual prices market impact through calibrated [C02](C02_oms_l5_simulator.md) L5 book walking and exact date-versioned [C03](C03_indian_rms_span_charges.md) Indian statutory taxes (`Brokerage`, **Budget 2026 `STT/CTT`: `0.05%` FUT STT / `0.15%` OPT STT effective Apr 1, 2026; MCX CTT `0.01%` fut / `0.05%` opt / `0.01%` exercised**, `Exchange Txn`, `SEBI`, `Stamp Duty`, `IPFT`, `DP`, `GST`) with a mathematically enforced `0 paise` integer check (`ARCH-09`).
2. **Both Taken AND Skipped Signals (Top-20 `MIS` Conviction & Pre-Market Budget Attribution):** Burst-coalesced rejected/filtered signals (`ML_FILTER_REJECT`, `REGIME_INACTIVE`, `RMS_MARGIN_OR_BAN`, `POLICY_CONSTRAINT`, `STALE_BROKER_CAPITAL`, **`CONVICTION_RANK_CUTOFF`**, **`PRE_MARKET_BUDGET_EXHAUSTED`**, **`CAS_LOCKOUT_ACTIVE`**, `INSUFFICIENT_LIVE_CAPITAL`) quantify **winners blocked vs losses dodged** in exact paise alongside **rate-limit / OTR utilization (`<= 35:1`, `20:1` target)** and **`08:45 IST` pre-market risk plan attribution** — eliminating survivorship bias completely.
3. **Bidirectional Entry Earlier/Later + Exit Earlier/Later Counterfactuals:** Not just exit hindsight—`C08` evaluates a **13-point Entry timing vector** (`-15m` to `+15m`) with a 13-bit `entry_stop_out_mask` *and* a **14-point Risk-Bounded Exit timing vector** (`-15m` to `EOD`) in only `108 B/trade` of array payload (`< 20 MB/yr` total PG17 footprint).
4. **Closed-Loop Offline RL Evolution (`v1 → vN`):** Generations of ML/RL policies and strategies are tracked in `rl_learning_snapshots` with delta Brier, delta Sharpe, delta Entry/Exit Efficiency, and top learned adjustments—feeding directly back into [C05](C05_strategy_ml_runtime_management.md) offline training behind [C18](C18_lifecycle_broker_approval_gates.md) gates.
5. **100% Automated, Zero-Manual-Entry Operation:** Built for a solo trader with `<= 15 min/day`—zero spreadsheet exports, zero manual entry typing, automated reason codes, and hallucination-guarded plain-English EOD/weekly post-mortems.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C08-*`)
- **`FR-C08-01` — Immutable Pre-Trade Snapshot:** At signal generation timestamp `ts_ns`, capture an immutable `PreTradeSnapshot` containing: `decision_id` (UUIDv7), canonical `InstrumentId` (`{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}`) interned to `InstrumentKey(u64)`, execution mode (`LIVE | PAPER | SHADOW`), C04 `strategy_id` and `strategy_ir_hash`, C18 `cert_hash` (required when `mode == LIVE`), C05 `ml_model_hash`, probability in basis points (`0..=10_000`), predicted MAE/MFE in bps, C06 8-slot regime vector, C04 32-slot normalized feature vector, C03 [SPAN Margin](../GLOSSARY.md) & free-margin state in `Paise(i64)`, C16 `policy_version`, a compact L5 book snapshot tagged with [Provenance Tag](../GLOSSARY.md) (`LIVE_REAL=1`, `HIST_REAL=2`, `BACKFILL_SYNTH=3`, `FULL_SYNTH=4`), and compact Black-76 option Greeks.
- **`FR-C08-02` — Lossless Taken Ledger & Burst-Coalesced Skipped Signal Ledger:**
  - Persist `100%` of executed (`taken = true`) decisions losslessly; dropping a taken trade is strictly forbidden (local disk [WAL](../GLOSSARY.md) spill precedes any backpressure).
  - Persist blocked/skipped (`taken = false`) signals with the exact `BlockReason` enum (`ML_FILTER_REJECT`, `REGIME_INACTIVE`, `RMS_MARGIN_OR_BAN`, `POLICY_CONSTRAINT`, `NO_VALID_CERT`, `KILL_SWITCH_ACTIVE`, `STP_BLOCKED`, `LIQUIDITY_SPREAD_CAP`, **`STALE_BROKER_CAPITAL`**, **`CONVICTION_RANK_CUTOFF`**, **`PRE_MARKET_BUDGET_EXHAUSTED`**, **`CAS_LOCKOUT_ACTIVE`**, **`INSUFFICIENT_LIVE_CAPITAL`**) scoped to **100% pure intraday `MIS` Top-20 candidates per broker (`<= 52` active symbols)**.
  - **Burst-Coalescing Rule:** Identical skipped signals matching `(strategy_id, instrument_key, bar_epoch_sec, block_reason)` within `skip_coalesce_window_sec` are coalesced into a single row retaining the first complete `PreTradeSnapshot`, incrementing `skip_count: u32`, updating `last_seen_ts_ns`, and recording `max_signal_strength_bps`.
- **`FR-C08-03` — In-Trade Action Ledger & Zero-Paise Attribution Waterfall:** Record every discrete in-trade fill and [C07](C07_position_management.md) adjustment action (`ENTRY_FILL`, `ADD_TRANCHE`, `SCALE_OUT`, `MOVE_STOP`, `ROLL_UNTESTED`, `ROLL_TESTED`, `ROLL_EXPIRY`, `CONVERT_FREE_SPREAD`, `DELTA_HEDGE`, `REJECTED`, `FINAL_EXIT_FILL`, `EXTERNAL_MANUAL_FILL`) with `Price(i64)` (`1e-4` INR), fill quantity, [Implementation Shortfall](../GLOSSARY.md), order RTT latency breakdown, itemized C03 statutory fees (`ChargeBreakdownPaise` in `Paise(i64)`), and tick-accurate MFE/MAE. On position flat, compute the exact integer attribution waterfall:
  ```text
  base_signal_paise
    + regime_routing_paise
    + ml_entry_exit_paise
    + position_mgmt_paise
    - l5_slippage_paise
    - statutory_charges_paise
    == net_pnl_paise   (exact 0 paise discrepancy)
  ```
  Where exact fixed-point integer formulas are:
  - Let `cashflow_paise(dir: i64, qty: i64, p_from: Price, p_to: Price) -> Paise` compute `round_half_even_i128((dir as i128 * qty as i128 * (p_to.0 - p_from.0) as i128), 100)` (dividing `1e-4` INR units by `100` yields exact `1e-2` INR `Paise`).
  - `gross_realized_paise` = exact half-even rounded sum over all actual fills `k` of `(-fill_k.signed_qty as i128 * fill_k.fill_price.0 as i128) / 100` (signed quantity positive for buy, negative for sell).
  - `statutory_charges_paise` = exact C03 total (brokerage + STT/CTT + exchange txn + SEBI turnover + GST + stamp duty), always `>= 0`.
  - `net_pnl_paise = gross_realized_paise - statutory_charges_paise`.
  - `theoretical_mid_pnl_paise` = exact half-even rounded sum over all actual fills `k` of `(-fill_k.signed_qty as i128 * fill_k.signal_mid_price.0 as i128) / 100`.
  - `base_signal_paise = cashflow_paise(dir, base_qty, entry_signal_mid, base_exit_mid)`.
  - `regime_routing_paise = cashflow_paise(dir, regime_qty - base_qty, entry_signal_mid, base_exit_mid)`.
  - `ml_entry_exit_paise = cashflow_paise(dir, ml_qty - regime_qty, entry_signal_mid, base_exit_mid) + cashflow_paise(dir, ml_qty, base_exit_mid, ml_exit_mid)`.
  - `position_mgmt_paise = theoretical_mid_pnl_paise - (base_signal_paise + regime_routing_paise + ml_entry_exit_paise)` (captures exact mid-price value added by C07 pyramids, partial exits, rolls, and spread conversions).
  - `l5_slippage_paise = theoretical_mid_pnl_paise - gross_realized_paise` (positive = adverse execution slippage; negative = favorable price improvement; absorbs exact fill-vs-mid integer delta so the telescoping sum equals `net_pnl_paise` with **0 paise** rounding drift).
- **`FR-C08-04` — Post-Exit Counterfactual Horizon Engine (via C11 DAG):** For every closed taken trade and every coalesced skipped signal, evaluate **6 deterministic post-exit horizons** anchored to C10 exchange calendars (`NSE/BSE` close `15:30:00 IST`, `MCX` close `23:30:00` or `23:55:00 IST` per US-DST):
  1. `+5m`: `t_ref + 300s` (capped at session close or contract expiry).
  2. `+15m`: `t_ref + 900s` (capped at session close or contract expiry).
  3. `+1h`: `t_ref + 3_600s` (capped at session close or contract expiry).
  4. `EOD`: same-day session close minus `60s` auction buffer (or contract expiry if earlier).
  5. `+1d`: exact clock timestamp on the next valid C10 trading day `T+1` (or `EXPIRY_SETTLEMENT` tagged `TRUNCATED_AT_EXPIRY` if contract expires first).
  6. `EXPIRY`: C10 final contract settlement timestamp for `FUT/CE/PE`, or `T + 5` trading days tagged `PERP_5D_CAP` for `PERP` equities.
  For each horizon `H`, using executable C01/C13 L5 quotes (`bid_1` for long exit, `ask_1` for short exit):
  - `exit_regret_paise(H) = max(0, cashflow_paise(dir, qty, exit_fill_vwap, best_fav_exec_price(H)) - sim_exit_slip_delta_paise - sim_exit_fee_delta_paise)` (missed upside after exit).
  - `saved_dd_paise(H) = max(0, cashflow_paise(dir, qty, worst_adv_exec_price(H), exit_fill_vwap))` (adverse excursion avoided after exit).
  - **4 Mandatory Alternative-Action Replays** (each priced through C02 L5 orderbook walk + C03 date-versioned statutory charges):
    1. `WiderSL_Plus05ATR`: Replay entry with initial stop-loss widened by `+0.5 * ATR_14`, capped by C16 per-trade max risk.
    2. `TighterTrail`: Replay entry switching to `0.75 * base_trail_distance` once unrealized favorable move reaches `+1.0 * initial_risk_r`.
    3. `HoldToNextHorizon`: Suppress actual exit trigger and hold until horizon `H` boundary (obeying mandatory MIS EOD square-off and expiry settlement), exiting via C02 L5 walk at `t_H`.
    4. `TakeSkippedSignal`: For `taken == false`, simulate entering `base_qty` at `t_sig + broker_median_rtt_ms` via C02 L5 walk, applying C04 base SL/TP/EOD rules and C03 charges.
- **`FR-C08-05` — Unified Weighted Replay Buffer & Offline RL Experience Store (`rl_replay_manifests`, `m0023`):** Pack strictly causal transitions into immutable Zstd-compressed Parquet partitions with exact schema `(episode_id, step_idx, ts_ns, state_vec[f32; 64], action_id, reward_f32, next_state_vec[f32; 64], done, regret_f32, cvar_tail_penalty_bps, sample_weight, source_tier, coverage_pct)`. Compute the tail-aware shaped reward verbatim with [C05 `ADR-C05-04`](C05_strategy_ml_runtime_management.md):
  `r = net_ret_bps - rl_lambda_mae * mae_bps - rl_lambda_regret * max(0.0, regret_bps) - rl_lambda_cvar * cvar_tail_penalty_bps`
  (defaults: `r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps) - 0.30 * cvar_tail_penalty_bps`). Every weekly manifest written to **`rl_replay_manifests`** (`m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs`) combines three source tiers with exact fixed weights: **`LIVE = 1.0`**, **`PAPER = 0.65`**, and **`JOURNAL_COUNTERFACTUAL = 0.40`**, retains **`>= 5%` stratified skipped signals** (`skipped_fraction >= 0.05` across `BlockReason` buckets and C06 regimes), enforces `coverage_pct >= 98.0%`, and publishes **Sim-to-Paper-to-Live gap telemetry** (slippage bps delta, fill-rate delta, latency RTT delta, Sharpe gap) feeding Loop 1 auto-calibration and weekly **`JournalLearningBrief`** rows into **`rl_feedback_directives`** (`m0023`) for C04/C17 discovery priors.
- **`FR-C08-06` — Setup Similarity Search (`pgvector` HNSW):** Store normalized 64-dimensional `setup_embedding vector(64)` (unit L2-normalized combination of C06 regime, L5 OBI/spread, Black-76 Greeks, and C04 structural features) indexed via `pgvector` HNSW (`vector_cosine_ops`, `m = 16`, `ef_construction = 64`) to return top-K similar past setups and aggregate outcome stats.
- **`FR-C08-07` — Grounded `app-llm` Post-Mortems with Hallucination Guard:** Generate daily EOD (16:00 IST NSE/BSE, 00:15 IST MCX) and weekly (Saturday 09:00 IST) narrative summaries via `app-llm`. Deterministic Rust computes a complete `PostMortemFactsJson` payload first; the LLM only formats verified facts into a constrained JSON schema. A deterministic Rust **Hallucination-Guard Verifier** validates 100% of cited `decision_id`s and numeric tokens (`±0.01` rounding tolerance) before publication; on failure after 1 retry, C08 falls back to a deterministic Rust markdown template and increments `tf_c08_llm_hallucination_rejected_total`.
- **`FR-C08-08` — Authoritative Downstream Feeds:**
  - **C21 Live Tax Fill Feed (`tf.ledger.tax.live_fills`):** Emit **strictly** executed fills satisfying `mode = 'LIVE' AND is_virtual_netting = false AND broker_id IN (1..3)` (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX; zero AngelOne/Upstox; excluding `PAPER`, `SHADOW`, `Sim = 255`, and [C02](C02_oms_l5_simulator.md) internal SEBI STP virtual-netted fills). Every record carries itemized `ChargeBreakdownPaise` (separating `stt_ctt` for Indian Income Tax Sec 36(1)(xv) Schedule CG disallowance vs Schedule BP deduction), validated 12-character `ISIN` (`^IN[A-Z0-9]{10}$`) mandatory on `EQ_DELIVERY`, and C02's 18-char `broker_tag`, 22-char `client_order_id`, `broker_order_id`, and `exchange_trade_id` for contract-note reconciliation in [C21](C21_indian_itr_tax_accounting.md).
  - **C18 & C17 Sliding-Window Parity Feed (`tf:c08:parity:{strategy_id}`):** Update sliding-window parity metrics matching [C18](C18_lifecycle_broker_approval_gates.md) Gate/CUSUM/probation checks and [C17](C17_autonomous_alpha_loop.md) Stage 6/7 verbatim (`slippage_drift_pct`, `win_rate_drift_pp`, `rolling_sharpe`, `rolling_30d_sharpe_shadow`, `mean_slippage_delta_bps`, `realized_max_dd_bps`, `shadow_days`, `shadow_trades`, `updated_ts_ns`).
  - **C05, C06 & C02 Outcome Feedback:** Stream finalized trade outcomes on `tf.ledger.events` for [C05](C05_strategy_ml_runtime_management.md) rolling Brier drift monitors, [C06](C06_market_regime_engine.md) Bayesian NIG Affinity Matrix updates, and [C02](C02_oms_l5_simulator.md) weekly L5 simulator calibration.
- **`FR-C08-09` — Multi-Period Rollups, Bidirectional Timing Counterfactuals, RL Evolution & Comparison Matrices (`m0022`):**
  - **Multi-Period Calendar & Indian-FY Rollups (`journal_period_rollups`):** Materialize `DAILY`, `WEEKLY`, `MONTHLY`, and `YEARLY` rollups in **both** `CALENDAR` (`Jan–Dec`) and `INDIAN_FY` (`Apr–Mar`) modes across 11 `group_by` dimensions: `ALL`, `BROKER` (`Dhan=1`, `Zerodha=2`, `Fyers=3`), `STRATEGY`, `SYMBOL`, `SEGMENT` (`EQ`/`FNO`/`COM`), `REGIME` (`C06`), `DAY_OF_WEEK`, `HOUR_IST`, `SIDE` (`LONG`/`SHORT`), `PLAYBOOK_TAG`, and `MISTAKE_TAG`. Metrics include trade count, win/loss/breakeven counts, win rate bps, gross/fees/slippage/net paise (`BIGINT`), profit factor, expectancy `R`, Sharpe, Sortino, max drawdown, avg entry/exit efficiency bps, avg edge ratio bps, avg hold secs, skipped-signal count, winners-blocked paise, and losses-dodged paise.
  - **Bidirectional Entry & Exit Timing Counterfactuals (`trade_timing_counterfactuals`):** For every closed taken trade, compute and store:
    - *Was Entry Perfect?* `entry_efficiency_bps` (`0..=10_000`), `entry_verdict` (`PERFECT_TOP_DECILE | GOOD | EARLY | LATE | CHASED`), **13-point Entry Earlier vs Later vector** `[-15m, -10m, -5m, -2m, -1m, -30s, 0 (Actual), +30s, +1m, +2m, +5m, +10m, +15m]` as `entry_offset_pnl_paise INT[]` priced through [C02](C02_oms_l5_simulator.md) L5 + [C03](C03_indian_rms_span_charges.md) fees, and `entry_stop_out_mask INT` (13-bit mask: bit `i == 1` iff shifting entry to slot `i` would have hit the original stop-loss envelope).
    - *Was Exit Perfect?* `exit_efficiency_bps` (`0..=10_000`), `exit_verdict` (`PERFECT_TOP_DECILE | GOOD | PREMATURE | HELD_TOO_LONG | STOP_HUNTED`), `edge_ratio_bps` (`MFE / max(MAE, 1)` scaled × `10_000`), `giveback_bps`, **Price MAE/MFE** (underlying per-unit excursion) + **Position MAE/MFE** (multi-lot equity excursion including [C07](C07_position_management.md) pyramids/scale-outs), and **14-point Risk-Bounded Exit Earlier vs Later vector** `[-15m, -10m, -5m, -2m, -1m, 0 (Actual), +1m, +2m, +5m, +10m, +15m, +30m, +60m, EOD]` as `exit_offset_pnl_paise INT[]` strictly bounded by the original stop-loss envelope (eliminating hindsight bias).
    - *Execution Efficiency Quadrant:* `OPTIMAL` (High Entry `>= 6_500 bps` / High Exit `>= 6_500 bps`), `EARLY_PREMATURE` (Low Entry / Low Exit), `GOOD_ENTRY_LEAKY_EXIT` (High Entry / Low Exit), `CHASED_ENTRY_GREAT_RESCUE` (Low Entry / High Exit).
    - *Per-Trade Itemized Fees, Slippages & Exact Check:* `brokerage_paise`, `stt_ctt_paise`, `exchange_txn_paise`, `sebi_fee_paise`, `stamp_duty_paise`, `ipft_paise`, `gst_paise`, `dp_charges_paise`, `total_fees_paise`, `decision_to_arrival_slip_paise`, `market_impact_slip_paise`, `spread_cost_paise`, `total_slippage_paise`, `gross_pnl_paise`, `net_pnl_paise`, `fee_drag_bps`, and `waterfall_check_delta_paise = 0` (`CHECK`).
    - *Structured Reasons, Tags & What-If Simulator:* `entry_reason_code`, `exit_reason_code`, human-readable `rationale_text`, `playbook_tags TEXT[]`, `mistake_tags TEXT[]`, `rule_break_flag`, and `what_if_followed_plan_delta_paise`.
  - **RL & Model/Strategy Evolution Tracking (`rl_learning_snapshots`):** Record generation-over-generation (`v1 → v2 → ... → vN`) metrics for every `MODEL` and `STRATEGY` including Brier score, accuracy bps, profit factor, win rate, Sharpe, Sortino, max DD bps, avg entry/exit efficiency bps, avg slippage bps, net expectancy `R`, `rl_episodes_trained`, `skipped_fraction_bps`, and structured `top_learned_adjustments_json`.
  - **Model & Strategy Comparison Statistics Matrices:** Expose side-by-side statistical comparisons (`Model A vs Model B vs Rule-Only Baseline` and `Strategy A vs Strategy B`) with deltas, paired p-value / DSR (referencing [C14](C14_permutation_search_registry.md) `global_n`), Calmar, Sortino, regime affinity, and pairwise return correlation matrices.

### 2.2 Non-Functional Requirements (`NFR-C08-*`)
| Metric | Exact Target | Verification Method |
|---|---|---|
| C09 hot-path emission overhead | `< 1.0 µs` p99.9 (lock-free 128B-aligned ring push, zero heap alloc on P-core) | Criterion micro-benchmark + C09 jitter histogram |
| Taken-trade durability | `0` lost events across 60s Postgres outage or worker crash | C20 Postgres kill & local WAL replay drill |
| Attribution sum accuracy | `0 paise` delta on `100%` of closed trades | Property test (`10_000` randomized multi-leg trades) |
| Counterfactual SLA | `>= 99.0%` of horizons `+5m..+1d` completed by `EOD + 1` 07:00 IST | C11 DAG telemetry & acceptance fixture |
| `pgvector` top-20 query latency | `< 50 ms` p99 at `1_000_000` indexed decisions | Postgres `EXPLAIN (ANALYZE, BUFFERS)` benchmark |
| RL Parquet packing throughput | `>= 250_000` transitions/sec on Apple Silicon NVMe | Integration benchmark on 1M-step fixture |
| Audit immutability | Append-only journal; updates restricted to sealing attribution & horizon status via `app-audit` | Postgres role privilege + trigger test |

### 2.3 Configuration Parameters & Strict Bounds
Every configurable parameter in `crates/tf-ledger` (`[c08]` config section) is validated at service startup; any value outside `[min..max]` causes a hard fail-closed startup error (`ConfigValidationError`).

| Config Key | Type | Default | Unit | Valid Range `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `c08.ring_capacity_events` | `usize` | `65_536` | events | `[4_096..1_048_576]` (power of 2) | Non-power-of-2 rejected at startup; when `>= 80%` full, spill writer flushes immediately to local WAL |
| `c08.wal_spill_max_mb` | `u32` | `4_096` | MiB | `[256..65_536]` | At `>= 85%` triggers C12 P1 alert; at `100%` pauses non-essential skipped-signal capture while keeping 100% of taken trades writing |
| `c08.skip_coalesce_window_sec` | `u32` | `60` | seconds | `[1..3_600]` | Bucket key is `floor(ts_sec / window) * window`; boundary timestamp belongs to the new bucket (`[start, start + window)`) |
| `c08.max_coalesced_skips_per_day` | `u32` | `50_000` | rows/day | `[1_000..500_000]` | At exact cap, emit C12 P2 `SKIP_STORM_DETECTED` and switch further skipped signals to counter-only telemetry until next IST midnight |
| `c08.rl_lambda_mae` | `f32` | `0.50` | weight | `[0.00..5.00]` | At `0.00` MAE penalty is disabled; at `5.00` heavy drawdown aversion; NaN/Inf rejected at startup |
| `c08.rl_lambda_regret` | `f32` | `0.25` | weight | `[0.00..5.00]` | Applied strictly to `max(0.0, regret_bps)`; negative regret never adds artificial bonus |
| `c08.rl_min_coverage_pct` | `f32` | `98.0` | percent | `[80.0..100.0]` | Inclusive lower bound (`coverage_pct >= threshold`); episodes strictly below threshold are tagged `EXCLUDED_LOW_COVERAGE` |
| `c08.rl_min_skipped_fraction` | `f32` | `0.05` | fraction | `[0.05..0.50]` | Inclusive lower bound matching [C05](C05_strategy_ml_runtime_management.md) `PRE-C05-05`; stratified skipped-signal share in every RL Parquet manifest must be `>= threshold` or CQL manifest seal blocks with C12 P2 alert |
| `c08.rl_allow_backfill_synth` | `bool` | `false` | flag | `[false, true]` | `false` admits only `LIVE_REAL(1)` and `HIST_REAL(2)`; `true` also admits `BACKFILL_SYNTH(3)` (never `FULL_SYNTH(4)`) |
| `c08.hnsw_ef_search` | `u16` | `64` | candidates | `[16..512]` | Applied per query via `SET LOCAL hnsw.ef_search`; higher values raise recall at bounded latency cost |
| `c08.similarity_default_k` | `u16` | `20` | neighbors | `[1..100]` | Clamped on API query if omitted; values `> 100` return HTTP `400 Bad Request` |
| `c08.postmortem_llm_max_retries` | `u8` | `1` | retries | `[0..3]` | `0` falls back immediately on first hallucination mismatch; exceeding max retries emits deterministic Rust template |
| `c08.postmortem_num_tolerance` | `f64` | `0.01` | abs diff | `[0.0001..0.10]` | Any LLM-cited number differing by `> tolerance` from all grounded facts fails the hallucination guard |

---

## 3. Out of Scope

- **Training ML or Offline RL Models:** Owned by [C05 Strategy ML](C05_strategy_ml_runtime_management.md) (`ml-service`). C08 produces verified, strictly causal Parquet Gold experience stores.
- **Deduplicating Backtest Parameter Permutations & Global Trial Count `N`:** Owned by [C14 Permutation Registry](C14_permutation_search_registry.md).
- **Issuing Promotion Certificates or Retiring Live Capital:** Owned by [C18 Lifecycle & Approval Gates](C18_lifecycle_broker_approval_gates.md) (consumes C08 parity and decay feeds).
- **Computing Indian Income Tax FIFO Lots, Schedule 112A, or Sec 44AB Audits:** Owned by [C21 Indian ITR Tax Engine](C21_indian_itr_tax_accounting.md) (consumes C08 `mode = 'LIVE'` fill records).
- **Executing Orders or Simulating Live Broker Connections:** Owned by [C02 OMS](C02_oms_l5_simulator.md) and [C01 Broker Gateway](C01_broker_gateway_market_data.md).

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
Every assumption below is enforced by an automated startup, compile-time, or per-event runtime check—never left to convention.

| ID | Precondition | Exact Runtime / Startup Verification Check | Failure Action |
|---|---|---|---|
| `PRE-C08-01` | C09 attaches a globally unique deterministic `decision_id` (UUIDv7) to every taken/skipped signal and propagates it to C02 orders, C07 adjustments, and C03 fees. | `event-worker` rejects any `TradeActionEvent` with nil UUID or missing parent `decision_id` (except reconciled `EXTERNAL_MANUAL` fills). | Dead-letter to `tf.ledger.dlq` + C12 P1 alert (`ORPHAN_TRADE_ACTION`). |
| `PRE-C08-02` | C13 Lakehouse preserves L5 tick archives across all post-exit horizons (`+5m` through `EXPIRY`). | C11 counterfactual job checks C13 partition manifest & computes exact tick `coverage_pct` across `[t_exit, t_H]` before scoring. | If `coverage_pct < 98.0%`, persist score with `low_coverage = true` and exclude from RL Parquet export. |
| `PRE-C08-03` | C10 bi-temporal exchange calendar is loaded for the trade date and next 10 trading days. | Horizon scheduler calls `C10::resolve_horizon_ts(exchange, instrument_key, t_exit, horizon)` and verifies non-null valid calendar version. | Defer C11 job with exponential backoff (`60s..900s`) and emit C12 P2 alert (`CALENDAR_MISSING`). |
| `PRE-C08-04` | PostgreSQL 17 has `pgvector` extension (`>= 0.7.0`) installed before `migrator` completes. | `event-worker` and `api-gateway` execute `SELECT extversion FROM pg_extension WHERE extname = 'vector'` at startup. | Hard fail startup with `MissingExtensionError("pgvector")`. |
| `PRE-C08-05` | C08 hot-path writer never blocks C09 P-core execution loop. | `arch-tests` CI lint bans blocking SQL/HTTP/file-sync calls inside `crates/tf-kernel`; ring push uses `try_push` into 128B-aligned SPSC + local WAL thread. | CI fails on lint violation; runtime spills to local NVMe WAL if downstream Postgres stalls. |
| `PRE-C08-06` | C02 L5 slippage simulator and C03 fee calculator are available as pure deterministic Rust libraries inside `event-worker`. | Unit & startup checksum check verifies `tf-oms` and `tf-rms` `kernel_version` + C10 `rules_snapshot_hash` match `trading-engine`. | Reject counterfactual batch on version mismatch; emit C12 P1 alert (`VERSION_DRIFT_C08`). |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All v1 functional and non-functional requirements (`FR-C08-01` through `FR-C08-09`, `NFR-C08-*`) — including the **Unified Weighted Replay Buffer (`rl_replay_manifests`: `LIVE = 1.0`, `PAPER = 0.65`, `JOURNAL_COUNTERFACTUAL = 0.40`, `>= 5%` stratified skipped signals)**, **`-0.30 * cvar_tail_penalty_bps` reward term**, weekly **`JournalLearningBrief` (`rl_feedback_directives`)**, **Sim-to-Paper-to-Live gap telemetry**, and **`< 120 MB/yr` permanent PG rollup budget** (`ADR-C13-06`) — are **100% specified in v1 with zero omissions**.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Live Online (Intraday) RL Policy Weight Updates:** Permanently prohibited in live sessions (`ADR-C05-04`). Online intraday gradient updates risk catastrophic runaway policy collapse; C08 exports read-only Parquet Gold manifests and C05 retrains strictly offline behind DR-OPE + 5-regime + 20d shadow + C18 TOTP gates.
- **Attachments & Multi-Currency Columns (Included in v1 DDL):** `decision_ledger.attachments_json JSONB DEFAULT '[]'` (for optional chart snapshots via `app-storage`) and `decision_ledger.currency_code CHAR(3) NOT NULL DEFAULT 'INR'` are shipped directly inside v1 `m0016` DDL.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates & Module Layout
```text
crates/tf-ledger/
├── Cargo.toml                  # deps: tf-core, tf-oms, tf-rms, tf-rules, arrow, parquet, blake3, sqlx, serde_json
└── src/
    ├── lib.rs                  # Public facade & C08/C14 module exports
    ├── config.rs               # C08Config with strict [min..max] validator
    ├── ingestion/
    │   ├── ring_emitter.rs     # <1µs P-core non-blocking emitter (128B SPSC -> WAL -> NATS)
    │   ├── wal_spill.rs        # Durable local NVMe WAL spill & lossless Postgres replayer
    │   └── skip_coalescer.rs   # Deterministic (strategy, instrument, bar, block_reason) burst coalescer
    ├── attribution/
    │   ├── waterfall.rs        # Exact i128->Paise(i64) 6-bucket attribution + 0-paise assertion
    │   └── parity_tracker.rs   # Rolling LIVE vs PAPER_SHADOW parity & decay telemetry for C18/C17
    ├── counterfactual/
    │   ├── horizons.rs         # C10-calendar +5m/+15m/+1h/EOD/+1d/EXPIRY resolver
    │   ├── evaluator.rs        # Exit regret, saved DD, and 4 alt-action C02/C03 replays
    │   └── coverage.rs         # C13 tick coverage & provenance validator
    ├── rl/
    │   ├── state_encoder.rs    # Deterministic [f32; 64] state vector + L2-normalized pgvector embedding
    │   ├── reward.rs           # r = net_ret_bps - 0.50*mae_bps - 0.25*max(0, regret_bps)
    │   └── parquet_packer.rs   # Partitioned Arrow/Parquet Zstd writer
    └── postmortem/
        ├── facts_builder.rs    # Pure Rust deterministic PostMortemFactsJson builder
        ├── llm_prompt.rs       # Grounded app-llm prompt & JSON response parser
        └── hallucination_guard.rs # Numeric + decision_id verifier + deterministic fallback template
    └── journal/
        ├── rollups.rs          # Calendar (Jan-Dec) & Indian FY (Apr-Mar) 11-dim rollup aggregator
        ├── timing_cf.rs        # 13-pt entry + 14-pt risk-bounded exit vectors, 13-bit stop mask, quadrants
        ├── evolution.rs        # v1->vN RL / model / strategy generation snapshot writer
        └── compare.rs          # Model A vs B vs Rule-Only & Strategy A vs B statistical matrices
```
- **`services/event-worker`:** Consumes `tf.ledger.events` from NATS JetStream, writes to PostgreSQL 17, runs C11 Lane 2 post-exit counterfactual DAGs, packs daily RL Parquet Gold partitions, and runs EOD/weekly `app-llm` post-mortems.
- **`services/api-gateway`:** Exposes authenticated OpenAPI 3.1 endpoints for trade replay, attribution breakdown, `pgvector` top-K similarity search, operator tags, and `app-io` CSV/JSON/Parquet exports.

### 6.2 Exact Rust Structs, Enums & Traits
```rust
use tf_core::{InstrumentId, InstrumentKey, Paise, Price, Provenance};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum ExecutionMode { Live = 1, Paper = 2, Shadow = 3 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum BlockReason {
    None = 0, MlFilterReject = 1, RegimeInactive = 2, RmsMarginOrBan = 3,
    PolicyConstraint = 4, NoValidCert = 5, KillSwitchActive = 6, StpBlocked = 7, LiquiditySpreadCap = 8,
    StaleBrokerCapital = 9,     // LiveBrokerAccountState snapshot stale/missing before sizing
    ConvictionRankCutoff = 10,  // Outside Top-20 MIS conviction rank or below 7_500 bps floor
    InsufficientLiveCapital = 11,// INSUFFICIENT_LIVE_CAPITAL vs StrategyCapitalSpec.min_required_broker_capital_paise
    PreMarketBudgetExhausted = 12,// 08:45 IST allocatable_margin or daily_max_loss exhausted
    CasLockoutActive = 13,      // Blocked during Closing Auction Session (CAS) lockout window
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum CounterfactualHorizon { Plus5m = 1, Plus15m = 2, Plus1h = 3, Eod = 4, Plus1d = 5, Expiry = 6 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum RlActionId {
    Hold = 0, EnterLong = 1, EnterShort = 2, Skip = 3, PyramidAdd = 4,
    ScaleOutHalf = 5, TightenTrail = 6, RollLeg = 7, ExitFlat = 8,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PreTradeSnapshot {
    pub decision_id: Uuid, pub ts_ns: i64, pub mode: ExecutionMode,
    pub taken: bool, pub block_reason: BlockReason, pub skip_count: u32,
    pub instrument_key: InstrumentKey, pub instrument_id: InstrumentId, // {EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}
    pub strategy_id: String, pub strategy_ir_hash: [u8; 32], pub broker_account_id: String,
    pub cert_hash: Option<[u8; 32]>, pub ml_model_hash: Option<[u8; 32]>,
    pub ml_prob_bps: u16, pub ml_pred_mae_bps: i32, pub ml_pred_mfe_bps: i32, // ml_prob_bps in 0..=10_000
    pub regime_id: u16, pub regime_vector: [f32; 8], pub feature_vector: [f32; 32],
    pub rms_span_paise: Paise, pub rms_free_margin_paise: Paise, pub rms_cash_ratio_bps: u16,
    pub policy_version: u32, pub provenance: Provenance, // LIVE_REAL=1, HIST_REAL=2, BACKFILL_SYNTH=3, FULL_SYNTH=4
    pub l5_bids_price: [Price; 5], pub l5_bids_qty: [i64; 5],
    pub l5_asks_price: [Price; 5], pub l5_asks_qty: [i64; 5],
    pub iv_bps: u32, pub delta_1e4: i32, pub gamma_1e6: i32,
    pub theta_paise: Paise, pub vega_paise: Paise, pub gex_millions: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AttributionWaterfall {
    pub base_signal_paise: Paise, pub regime_routing_paise: Paise, pub ml_entry_exit_paise: Paise,
    pub position_mgmt_paise: Paise, pub l5_slippage_paise: Paise, // positive = adverse cost
    pub statutory_charges_paise: Paise, pub net_pnl_paise: Paise, // statutory_charges_paise >= 0
}

impl AttributionWaterfall {
    pub fn verify_zero_discrepancy(&self) -> Result<(), i64> {
        let sum = self.base_signal_paise.0 + self.regime_routing_paise.0 + self.ml_entry_exit_paise.0
            + self.position_mgmt_paise.0 - self.l5_slippage_paise.0 - self.statutory_charges_paise.0;
        let delta = sum - self.net_pnl_paise.0;
        if delta == 0 { Ok(()) } else { Err(delta) }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AltActionReplayScores {
    pub wider_sl_plus_05_atr_net_paise: Paise, pub tighter_trail_net_paise: Paise,
    pub hold_to_next_horizon_net_paise: Paise, pub take_skipped_signal_net_paise: Option<Paise>,
    pub sim_l5_slippage_paise: Paise, pub sim_statutory_charges_paise: Paise,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum TradeActionKind {
    EntryFill = 1,
    AddTranche = 2,          // C07 pyramid add
    ScaleOut = 3,            // C07 staged scale-out
    MoveStop = 4,            // C07 / C05 combined SL ratchet
    RollUntested = 5,        // C07 untested option leg roll
    RollTested = 6,          // C07 tested option leg roll
    RollExpiry = 7,          // C07 expiry / T-4 physical-settlement roll
    ConvertFreeSpread = 8,   // C07 free-trade spread/butterfly conversion
    DeltaHedge = 9,          // C07 cost-aware dynamic delta/gamma hedge
    Rejected = 10,           // C07 adjustment rejected by C03/C16/guard
    FinalExitFill = 11,
    ExternalManualFill = 12, // C01 reconciled manual broker-app fill
}

/// Exact itemized statutory charges matching C03 & C21 (stt_ctt separated for Sec 36(1)(xv)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChargeBreakdownPaise {
    pub brokerage: Paise,
    pub stt_ctt: Paise,       // Disallowed in C21 Schedule CG; allowed in Schedule BP per Sec 36(1)(xv)
    pub exchange_txn: Paise,
    pub sebi_fee: Paise,
    pub stamp_duty: Paise,
    pub ipft: Paise,
    pub dp_charges: Paise,
    pub gst: Paise,
}

/// Authoritative LIVE-only external fill published on `tf.ledger.tax.live_fills` for C21.
/// Hard invariants enforced before publish: mode == Live, is_virtual_netting == false, broker_id in 1..=3.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LiveTaxFillEvent {
    pub fill_id: Uuid,
    pub decision_id: Uuid,
    pub mode: ExecutionMode,          // MUST be ExecutionMode::Live
    pub is_virtual_netting: bool,     // MUST be false (SEBI STP internal crosses excluded)
    pub broker_id: u8,                // MUST be in 1..=3 (Dhan=1 F&O, Zerodha=2 EQ, Fyers=3 MCX; Sim=255 rejected)
    pub broker_account_id: String,
    pub exchange: String,             // NSE | BSE | MCX
    pub segment: String,              // EQ_DELIVERY | EQ_INTRADAY | FO_FUT | FO_OPT | MCX_FUT | MCX_OPT
    pub instrument_id: InstrumentId,
    pub isin: Option<String>,         // Mandatory 12-char ^IN[A-Z0-9]{10}$ when segment == EQ_DELIVERY
    pub broker_tag: [u8; 18],         // C02 18-char bijective broker tag for contract-note reconciliation
    pub client_order_id: [u8; 22],    // C02 22-char canonical client_order_id
    pub broker_order_id: String,
    pub exchange_trade_id: String,
    pub side: i8,                     // +1 BUY, -1 SELL
    pub qty: i64,
    pub fill_price: Price,            // 1e-4 INR
    pub charges: ChargeBreakdownPaise,
    pub trade_ts_ns: i64,
}

/// Sliding-window parity telemetry written to Valkey `tf:c08:parity:{strategy_id}` for C18 & C17.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct ParityTelemetrySnapshot {
    pub slippage_drift_pct: f64,      // Realized vs C02 L5 sim slippage % drift (C18 cap <=25%, drain >60%)
    pub win_rate_drift_pp: f64,       // |realized_wr_pct - backtest_wr_pct| in pp (C18 Gate 1 cap <=8.0)
    pub rolling_sharpe: f64,          // Trailing 30d live Sharpe (C17 Stage 7 decay & C18 monitor)
    pub rolling_30d_sharpe_shadow: f64,
    pub mean_slippage_delta_bps: f64,
    pub realized_max_dd_bps: i32,
    pub shadow_days: u16,
    pub shadow_trades: u32,
    pub updated_ts_ns: i64,
}

#[derive(Debug, Clone)]
pub struct RlTransitionRow {
    pub episode_id: String, pub step_idx: u32, pub ts_ns: i64,
    pub state_vec: [f32; 64], pub action_id: RlActionId, pub reward_f32: f32,
    pub next_state_vec: [f32; 64], pub done: bool, pub regret_f32: f32, pub coverage_pct: f32,
}

pub trait DecisionLedgerSink: Send + Sync {
    fn emit_pre_snapshot(&self, snap: PreTradeSnapshot) -> Result<(), LedgerEmitError>;
    fn emit_trade_action(&self, action: TradeActionRecord) -> Result<(), LedgerEmitError>;
    fn seal_closed_trade(&self, decision_id: Uuid, waterfall: AttributionWaterfall) -> Result<(), LedgerEmitError>;
}
```

### 6.3 Exact PostgreSQL 17 DDL, Valkey, NATS & Parquet Contracts

#### PostgreSQL 17 + `pgvector` DDL (`m0016` — `decision_ledger(signal_month)` & `trade_actions(action_month)` declaratively partitioned `PARTITION BY RANGE` with pre-created `T`, `T+1`, `T+2` + `DEFAULT` safety overflow; C11 Lane 2 extends rolling to `T+3` per [Database & Schema §4.2](../pillars/DATABASE_AND_SCHEMA_DESIGN.md))
```sql
CREATE EXTENSION IF NOT EXISTS vector;

CREATE TABLE decision_ledger (
    decision_id             UUID PRIMARY KEY,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    signal_ts_ns            BIGINT NOT NULL,
    closed_ts_ns            BIGINT,
    mode                    TEXT NOT NULL CHECK (mode IN ('LIVE', 'PAPER', 'SHADOW')),
    lifecycle_state         TEXT NOT NULL CHECK (lifecycle_state IN (
                                'CAPTURED_PRE','SKIPPED_TRACKING','OPEN_TRACKING',
                                'CLOSED_ATTRIBUTING','POST_EXIT_PENDING','HORIZON_COMPLETE','PACKED_FOR_RL'
                            )),
    taken                   BOOLEAN NOT NULL,
    block_reason            TEXT NOT NULL,
    skip_count              INTEGER NOT NULL DEFAULT 1 CHECK (skip_count >= 1),
    skip_coalesce_key       TEXT,
    last_seen_ts_ns         BIGINT NOT NULL,
    strategy_id             TEXT NOT NULL,
    strategy_ir_hash        BYTEA NOT NULL CHECK (octet_length(strategy_ir_hash) = 32),
    broker_account_id       TEXT NOT NULL,
    instrument_key          BIGINT NOT NULL,
    instrument_id           TEXT NOT NULL,
    ml_model_hash           BYTEA CHECK (ml_model_hash IS NULL OR octet_length(ml_model_hash) = 32),
    cert_hash               BYTEA CHECK (cert_hash IS NULL OR octet_length(cert_hash) = 32),
    provenance_code         SMALLINT NOT NULL CHECK (provenance_code IN (1, 2, 3, 4)),
    currency_code           CHAR(3) NOT NULL DEFAULT 'INR',
    pre_snapshot_json       JSONB NOT NULL,
    setup_embedding         vector(64) NOT NULL,
    attribution_json        JSONB,
    base_signal_paise       BIGINT,
    regime_routing_paise    BIGINT,
    ml_entry_exit_paise     BIGINT,
    position_mgmt_paise     BIGINT,
    l5_slippage_paise       BIGINT,
    statutory_charges_paise BIGINT CHECK (statutory_charges_paise IS NULL OR statutory_charges_paise >= 0),
    net_pnl_paise           BIGINT,
    mae_bps                 INTEGER,
    mfe_bps                 INTEGER,
    operator_tags           TEXT[] NOT NULL DEFAULT '{}',
    operator_notes          TEXT NOT NULL DEFAULT '',
    attachments_json        JSONB NOT NULL DEFAULT '[]',
    CONSTRAINT chk_live_cert_present CHECK (mode <> 'LIVE' OR taken = false OR cert_hash IS NOT NULL),
    CONSTRAINT chk_waterfall_exact_zero CHECK (
        net_pnl_paise IS NULL OR (
            base_signal_paise + regime_routing_paise + ml_entry_exit_paise
            + position_mgmt_paise - l5_slippage_paise - statutory_charges_paise = net_pnl_paise
        )
    )
);

CREATE INDEX idx_decision_ledger_strategy_ts ON decision_ledger (strategy_id, signal_ts_ns DESC);
CREATE INDEX idx_decision_ledger_mode_closed ON decision_ledger (mode, closed_ts_ns DESC) WHERE taken = true;
CREATE UNIQUE INDEX idx_decision_ledger_skip_coalesce ON decision_ledger (skip_coalesce_key)
    WHERE taken = false AND skip_coalesce_key IS NOT NULL;
CREATE INDEX idx_decision_ledger_setup_hnsw ON decision_ledger
    USING hnsw (setup_embedding vector_cosine_ops) WITH (m = 16, ef_construction = 64);

CREATE TABLE trade_actions (
    action_id               UUID PRIMARY KEY,
    decision_id             UUID NOT NULL REFERENCES decision_ledger(decision_id),
    seq_no                  INTEGER NOT NULL CHECK (seq_no >= 1),
    ts_ns                   BIGINT NOT NULL,
    action_kind             TEXT NOT NULL CHECK (action_kind IN (
                                'ENTRY_FILL','ADD_TRANCHE','SCALE_OUT','MOVE_STOP',
                                'ROLL_UNTESTED','ROLL_TESTED','ROLL_EXPIRY',
                                'CONVERT_FREE_SPREAD','DELTA_HEDGE','REJECTED',
                                'FINAL_EXIT_FILL','EXTERNAL_MANUAL_FILL'
                            )),
    broker_id               SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)), -- Dhan=1, Zerodha=2, Fyers=3, Sim=255
    is_virtual_netting      BOOLEAN NOT NULL DEFAULT false,
    broker_tag              CHAR(18),
    broker_order_id         TEXT,
    client_order_id         CHAR(22),
    exchange_trade_id       TEXT,
    isin                    TEXT CHECK (isin IS NULL OR isin ~ '^IN[A-Z0-9]{10}$'),
    side                    SMALLINT NOT NULL CHECK (side IN (-1, 0, 1)),
    qty                     BIGINT NOT NULL,
    signal_mid_price_1e4    BIGINT NOT NULL,
    fill_price_1e4          BIGINT,
    shortfall_paise         BIGINT NOT NULL DEFAULT 0,
    statutory_fee_paise     BIGINT NOT NULL DEFAULT 0 CHECK (statutory_fee_paise >= 0),
    charge_breakdown_json   JSONB NOT NULL DEFAULT '{}',
    rtt_latency_us          INTEGER NOT NULL DEFAULT 0 CHECK (rtt_latency_us >= 0),
    payload_json            JSONB NOT NULL DEFAULT '{}',
    UNIQUE (decision_id, seq_no)
);

CREATE TABLE post_exit_outcomes (
    decision_id             UUID NOT NULL REFERENCES decision_ledger(decision_id),
    horizon                 TEXT NOT NULL CHECK (horizon IN ('+5m','+15m','+1h','EOD','+1d','EXPIRY')),
    horizon_end_ts_ns       BIGINT NOT NULL,
    truncation_flag         TEXT NOT NULL DEFAULT 'NONE' CHECK (truncation_flag IN ('NONE','TRUNCATED_AT_EXPIRY','PERP_5D_CAP','SESSION_CLOSE_CAP')),
    coverage_pct            REAL NOT NULL CHECK (coverage_pct >= 0.0 AND coverage_pct <= 100.0),
    provenance_mask         SMALLINT NOT NULL,
    exit_regret_paise       BIGINT NOT NULL CHECK (exit_regret_paise >= 0),
    saved_dd_paise          BIGINT NOT NULL CHECK (saved_dd_paise >= 0),
    alt_action_scores_json  JSONB NOT NULL,
    evaluated_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (decision_id, horizon)
);
```

#### PostgreSQL 17 Complete Trade Journal DDL (`m0022_tf_c23_data_analytics_and_journal_rollups.rs` — 3 C08 Tables + 5 [C23](C23_data_analytics_and_readiness.md) Tables = 8 Tables)
`m0022_tf_c23_data_analytics_and_journal_rollups.rs` co-lands the 3 compact `C08` journaling tables below alongside the 5 analytics tables owned by [C23 Data Analytics](C23_data_analytics_and_readiness.md). All scalar monetary totals and itemized fees use `BIGINT` (`Int64` paise, `ARCH-02`/`ARCH-09`); only the fixed-width relative offset vectors `entry_offset_pnl_paise` (13 slots) and `exit_offset_pnl_paise` (14 slots) use `INT[]` (`±₹2.14 Cr` per-trade offset delta, guarded by `offset_overflow_flag`) to lock the **`108 B/trade`** timing-vector payload.

```sql
-- 1/3 (m0022): Multi-period Calendar (Jan-Dec) & Indian FY (Apr-Mar) rollups across 11 group_by keys
CREATE TABLE journal_period_rollups (
    rollup_id                   BIGSERIAL PRIMARY KEY,
    calendar_mode               TEXT NOT NULL CHECK (calendar_mode IN ('CALENDAR','INDIAN_FY')),
    period_type                 TEXT NOT NULL CHECK (period_type IN ('DAILY','WEEKLY','MONTHLY','YEARLY')),
    period_key                  TEXT NOT NULL,          -- e.g. '2026-12-29', '2026-W52', '2026-12', 'FY2026-27'
    period_start_date           DATE NOT NULL,
    period_end_date             DATE NOT NULL CHECK (period_end_date >= period_start_date),
    mode                        TEXT NOT NULL CHECK (mode IN ('LIVE','PAPER','SHADOW')),
    group_by_dim                TEXT NOT NULL CHECK (group_by_dim IN (
                                    'ALL','BROKER','STRATEGY','SYMBOL','SEGMENT','REGIME',
                                    'DAY_OF_WEEK','HOUR_IST','SIDE','PLAYBOOK_TAG','MISTAKE_TAG'
                                )),
    group_by_val                TEXT NOT NULL,          -- 'ALL', '1' (Dhan), '2' (Zerodha), '3' (Fyers), 'EQ', 'FNO', 'COM', etc.
    trade_count                 INTEGER NOT NULL DEFAULT 0 CHECK (trade_count >= 0),
    win_count                   INTEGER NOT NULL DEFAULT 0 CHECK (win_count >= 0),
    loss_count                  INTEGER NOT NULL DEFAULT 0 CHECK (loss_count >= 0),
    breakeven_count             INTEGER NOT NULL DEFAULT 0 CHECK (breakeven_count >= 0),
    win_rate_bps                INTEGER NOT NULL DEFAULT 0 CHECK (win_rate_bps BETWEEN 0 AND 10000),
    gross_pnl_paise             BIGINT NOT NULL DEFAULT 0,
    total_fees_paise            BIGINT NOT NULL DEFAULT 0 CHECK (total_fees_paise >= 0),
    total_slippage_paise        BIGINT NOT NULL DEFAULT 0,
    net_pnl_paise               BIGINT NOT NULL DEFAULT 0,
    profit_factor_bps           INTEGER NOT NULL DEFAULT 0 CHECK (profit_factor_bps >= 0),
    expectancy_r_bps            INTEGER NOT NULL DEFAULT 0,
    sharpe_100x                 INTEGER NOT NULL DEFAULT 0,
    sortino_100x                INTEGER NOT NULL DEFAULT 0,
    max_drawdown_paise          BIGINT NOT NULL DEFAULT 0 CHECK (max_drawdown_paise >= 0),
    max_drawdown_bps            INTEGER NOT NULL DEFAULT 0 CHECK (max_drawdown_bps >= 0),
    avg_entry_efficiency_bps    INTEGER NOT NULL DEFAULT 0 CHECK (avg_entry_efficiency_bps BETWEEN 0 AND 10000),
    avg_exit_efficiency_bps     INTEGER NOT NULL DEFAULT 0 CHECK (avg_exit_efficiency_bps BETWEEN 0 AND 10000),
    avg_edge_ratio_bps          INTEGER NOT NULL DEFAULT 0 CHECK (avg_edge_ratio_bps >= 0),
    avg_hold_secs               INTEGER NOT NULL DEFAULT 0 CHECK (avg_hold_secs >= 0),
    skipped_signal_count        INTEGER NOT NULL DEFAULT 0 CHECK (skipped_signal_count >= 0),
    winners_blocked_paise       BIGINT NOT NULL DEFAULT 0 CHECK (winners_blocked_paise >= 0),
    losses_dodged_paise         BIGINT NOT NULL DEFAULT 0 CHECK (losses_dodged_paise >= 0),
    computed_at                 TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (calendar_mode, period_type, period_key, mode, group_by_dim, group_by_val),
    CONSTRAINT chk_rollup_counts_sum CHECK (win_count + loss_count + breakeven_count = trade_count),
    CONSTRAINT chk_rollup_net_eq CHECK (gross_pnl_paise - total_fees_paise = net_pnl_paise)
);

CREATE INDEX idx_jpr_lookup ON journal_period_rollups (calendar_mode, period_type, period_start_date DESC, mode, group_by_dim);

-- 2/3 (m0022): Bidirectional Entry (13-pt) & Risk-Bounded Exit (14-pt) Timing Counterfactuals (~108 B vectors/trade)
CREATE TABLE trade_timing_counterfactuals (
    decision_id                         UUID PRIMARY KEY REFERENCES decision_ledger(decision_id),
    mode                                TEXT NOT NULL CHECK (mode IN ('LIVE','PAPER','SHADOW')),
    broker_id                           SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)), -- Dhan=1, Zerodha=2, Fyers=3, Sim=255
    strategy_id                         TEXT NOT NULL,
    closed_date                         DATE NOT NULL,
    hold_secs                           INTEGER NOT NULL DEFAULT 0 CHECK (hold_secs >= 0),

    -- Entry Timing ("Was Entry Perfect?")
    entry_efficiency_bps                SMALLINT NOT NULL CHECK (entry_efficiency_bps BETWEEN 0 AND 10000),
    entry_verdict                       TEXT NOT NULL CHECK (entry_verdict IN (
                                            'PERFECT_TOP_DECILE','GOOD','EARLY','LATE','CHASED'
                                        )),
    -- 13-pt: [-15m,-10m,-5m,-2m,-1m,-30s,0(Actual),+30s,+1m,+2m,+5m,+10m,+15m] = 52 B raw INT4
    entry_offset_pnl_paise              INT[] NOT NULL CHECK (array_length(entry_offset_pnl_paise, 1) = 13),
    -- 13-bit mask: bit i (0..12) = 1 iff shifted entry i would hit original stop-loss envelope
    entry_stop_out_mask                 INT NOT NULL DEFAULT 0 CHECK (entry_stop_out_mask BETWEEN 0 AND 8191),

    -- Exit Timing ("Was Exit Perfect?")
    exit_efficiency_bps                 SMALLINT NOT NULL CHECK (exit_efficiency_bps BETWEEN 0 AND 10000),
    exit_verdict                        TEXT NOT NULL CHECK (exit_verdict IN (
                                            'PERFECT_TOP_DECILE','GOOD','PREMATURE','HELD_TOO_LONG','STOP_HUNTED'
                                        )),
    edge_ratio_bps                      INTEGER NOT NULL DEFAULT 0 CHECK (edge_ratio_bps >= 0),  -- MFE/MAE * 10_000
    giveback_bps                        INTEGER NOT NULL DEFAULT 0 CHECK (giveback_bps >= 0),
    -- Dual Price vs Position MAE/MFE (C07 pyramids & scale-outs)
    price_mae_bps                       INTEGER NOT NULL DEFAULT 0 CHECK (price_mae_bps >= 0),
    price_mfe_bps                       INTEGER NOT NULL DEFAULT 0 CHECK (price_mfe_bps >= 0),
    price_mae_paise                     BIGINT NOT NULL DEFAULT 0 CHECK (price_mae_paise >= 0),
    price_mfe_paise                     BIGINT NOT NULL DEFAULT 0 CHECK (price_mfe_paise >= 0),
    position_mae_bps                    INTEGER NOT NULL DEFAULT 0 CHECK (position_mae_bps >= 0),
    position_mfe_bps                    INTEGER NOT NULL DEFAULT 0 CHECK (position_mfe_bps >= 0),
    position_mae_paise                  BIGINT NOT NULL DEFAULT 0 CHECK (position_mae_paise >= 0),
    position_mfe_paise                  BIGINT NOT NULL DEFAULT 0 CHECK (position_mfe_paise >= 0),
    -- 14-pt risk-bounded: [-15m,-10m,-5m,-2m,-1m,0(Actual),+1m,+2m,+5m,+10m,+15m,+30m,+60m,EOD] = 56 B raw INT4
    exit_offset_pnl_paise               INT[] NOT NULL CHECK (array_length(exit_offset_pnl_paise, 1) = 14),
    offset_overflow_flag                BOOLEAN NOT NULL DEFAULT false, -- true if any slot clamped to +-2_147_483_647 paise

    -- Execution Efficiency Quadrant
    efficiency_quadrant                 TEXT NOT NULL CHECK (efficiency_quadrant IN (
                                            'OPTIMAL','EARLY_PREMATURE','GOOD_ENTRY_LEAKY_EXIT','CHASED_ENTRY_GREAT_RESCUE'
                                        )),

    -- Per-Trade Itemized Fees & Slippages (Int64 paise, 0-paise exact check)
    gross_pnl_paise                     BIGINT NOT NULL,
    brokerage_paise                     BIGINT NOT NULL DEFAULT 0 CHECK (brokerage_paise >= 0),
    stt_ctt_paise                       BIGINT NOT NULL DEFAULT 0 CHECK (stt_ctt_paise >= 0),
    exchange_txn_paise                  BIGINT NOT NULL DEFAULT 0 CHECK (exchange_txn_paise >= 0),
    sebi_fee_paise                      BIGINT NOT NULL DEFAULT 0 CHECK (sebi_fee_paise >= 0),
    stamp_duty_paise                    BIGINT NOT NULL DEFAULT 0 CHECK (stamp_duty_paise >= 0),
    ipft_paise                          BIGINT NOT NULL DEFAULT 0 CHECK (ipft_paise >= 0),
    dp_charges_paise                    BIGINT NOT NULL DEFAULT 0 CHECK (dp_charges_paise >= 0),
    gst_paise                           BIGINT NOT NULL DEFAULT 0 CHECK (gst_paise >= 0),
    total_fees_paise                    BIGINT NOT NULL DEFAULT 0 CHECK (total_fees_paise >= 0),
    decision_to_arrival_slip_paise      BIGINT NOT NULL DEFAULT 0,
    market_impact_slip_paise            BIGINT NOT NULL DEFAULT 0,
    spread_cost_paise                   BIGINT NOT NULL DEFAULT 0,
    total_slippage_paise                BIGINT NOT NULL DEFAULT 0,
    net_pnl_paise                       BIGINT NOT NULL,
    fee_drag_bps                        INTEGER NOT NULL DEFAULT 0 CHECK (fee_drag_bps >= 0),
    waterfall_check_delta_paise         BIGINT NOT NULL DEFAULT 0 CHECK (waterfall_check_delta_paise = 0),

    -- Structured Entry/Exit Reasons, Playbook/Mistake Tags & Edgewonk-Style What-If
    entry_reason_code                   TEXT NOT NULL CHECK (entry_reason_code IN (
                                            'BREAKOUT','VWAP_RECLAIM','IV_CRUSH','ORDER_FLOW_IMBALANCE',
                                            'REGIME_SWITCH','MEAN_REVERSION','MOMENTUM_CONTINUATION',
                                            'VOL_EXPANSION','GAMMA_SCALP','MANUAL_ENTRY'
                                        )),
    exit_reason_code                    TEXT NOT NULL CHECK (exit_reason_code IN (
                                            'TARGET_HIT','TRAIL_STOP','HARD_SL','TIME_EXIT','EOD_SQUARE_OFF',
                                            'ML_EXIT_ALERT','REGIME_FLIP','MANUAL_CLOSE','KILL_SWITCH'
                                        )),
    rationale_text                      TEXT NOT NULL DEFAULT '',
    playbook_tags                       TEXT[] NOT NULL DEFAULT '{}',
    mistake_tags                        TEXT[] NOT NULL DEFAULT '{}',
    rule_break_flag                     BOOLEAN NOT NULL DEFAULT false,
    what_if_followed_plan_delta_paise   BIGINT NOT NULL DEFAULT 0,
    evaluated_at                        TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT chk_ttc_fee_sum CHECK (
        brokerage_paise + stt_ctt_paise + exchange_txn_paise + sebi_fee_paise
        + stamp_duty_paise + ipft_paise + dp_charges_paise + gst_paise = total_fees_paise
    ),
    CONSTRAINT chk_ttc_slip_sum CHECK (
        decision_to_arrival_slip_paise + market_impact_slip_paise + spread_cost_paise = total_slippage_paise
    ),
    CONSTRAINT chk_ttc_net_exact CHECK (
        gross_pnl_paise - total_fees_paise = net_pnl_paise
    )
);

CREATE INDEX idx_ttc_strategy_date ON trade_timing_counterfactuals (strategy_id, closed_date DESC, mode);
CREATE INDEX idx_ttc_quadrant ON trade_timing_counterfactuals (efficiency_quadrant, closed_date DESC);
CREATE INDEX idx_ttc_playbook_gin ON trade_timing_counterfactuals USING gin (playbook_tags);
CREATE INDEX idx_ttc_mistake_gin ON trade_timing_counterfactuals USING gin (mistake_tags);

-- 3/3 (m0022): Generation-over-generation RL / Model / Strategy Evolution Tracking (v1 -> v2 -> ... -> vN)
CREATE TABLE rl_learning_snapshots (
    snapshot_id                     UUID PRIMARY KEY,
    entity_kind                     TEXT NOT NULL CHECK (entity_kind IN ('MODEL','STRATEGY')),
    entity_id                       TEXT NOT NULL,
    generation_num                  INTEGER NOT NULL CHECK (generation_num >= 1),
    version_label                   TEXT NOT NULL,          -- 'v1', 'v2', ..., 'vN'
    model_or_ir_hash                BYTEA NOT NULL CHECK (octet_length(model_or_ir_hash) = 32),
    parent_snapshot_id              UUID REFERENCES rl_learning_snapshots(snapshot_id),
    eval_window_start               DATE NOT NULL,
    eval_window_end                 DATE NOT NULL CHECK (eval_window_end >= eval_window_start),
    brier_score                     REAL CHECK (brier_score IS NULL OR (brier_score >= 0.0 AND brier_score <= 1.0)),
    accuracy_bps                    INTEGER NOT NULL DEFAULT 0 CHECK (accuracy_bps BETWEEN 0 AND 10000),
    profit_factor_bps               INTEGER NOT NULL DEFAULT 0 CHECK (profit_factor_bps >= 0),
    win_rate_bps                    INTEGER NOT NULL DEFAULT 0 CHECK (win_rate_bps BETWEEN 0 AND 10000),
    sharpe_100x                     INTEGER NOT NULL DEFAULT 0,
    sortino_100x                    INTEGER NOT NULL DEFAULT 0,
    max_dd_bps                      INTEGER NOT NULL DEFAULT 0 CHECK (max_dd_bps >= 0),
    avg_entry_efficiency_bps        INTEGER NOT NULL DEFAULT 0 CHECK (avg_entry_efficiency_bps BETWEEN 0 AND 10000),
    avg_exit_efficiency_bps         INTEGER NOT NULL DEFAULT 0 CHECK (avg_exit_efficiency_bps BETWEEN 0 AND 10000),
    avg_slippage_bps                INTEGER NOT NULL DEFAULT 0,
    net_expectancy_r_bps            INTEGER NOT NULL DEFAULT 0,
    rl_episodes_trained             BIGINT NOT NULL DEFAULT 0 CHECK (rl_episodes_trained >= 0),
    skipped_fraction_bps            INTEGER NOT NULL DEFAULT 0 CHECK (skipped_fraction_bps BETWEEN 0 AND 10000),
    trades_evaluated                INTEGER NOT NULL DEFAULT 0 CHECK (trades_evaluated >= 0),
    net_pnl_paise                   BIGINT NOT NULL DEFAULT 0,
    top_learned_adjustments_json    JSONB NOT NULL DEFAULT '[]',
    created_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (entity_kind, entity_id, generation_num)
);

CREATE INDEX idx_rls_entity_gen ON rl_learning_snapshots (entity_kind, entity_id, generation_num DESC);
```

#### `< 20 MB/yr` PostgreSQL 17 Footprint Proof (`m0022` C08 Tables)
| Table | Per-Row Payload Math | Realistic Solo Annual Volume | Annual PG17 Size (Heap + Indexes) |
|---|---|---|---|
| `trade_timing_counterfactuals` | Timing vectors = `13 × 4 B + 14 × 4 B =` **`108 B/trade`** raw `INT4`; full tuple + headers + scalars + PK/indexes ≈ `~420 B/trade` | `10_000–30_000` trades/yr (`40–120` taken+shadow trades/day × `250` NSE days) | `1.08–3.24 MB/yr` vectors \| **`4.2–12.6 MB/yr`** full table + indexes |
| `journal_period_rollups` | Fixed rollup metrics + unique key ≈ `~240 B/row` | `~15_000–25_000` rows/yr (Calendar + Indian FY × Daily/Weekly/Monthly/Yearly × 11 dims) | **`3.6–6.0 MB/yr`** |
| `rl_learning_snapshots` | Compact metrics + `top_learned_adjustments_json` ≈ `~1_024 B/row` | `~1_040` rows/yr (`~20` models/strategies × `~52` weekly/gen snapshots) | **`~1.0 MB/yr`** |
| **Total `m0022` C08 + `m0023` RL Loop Permanent PG Footprint** | Compact `108 B/trade` vectors + weekly manifests/briefs | `10k–30k` trades/yr + `52` weekly RL manifests | **`~8.8–19.6 MB/yr` (`m0022`) + `< 120 MB/yr` combined permanent PG records budget (inside `~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `<= 45 GB` cap on `256 GB` SSD; incl. C21 tax `< 50 MB/yr`)** |

> **Why `108 B/trade` Avoids Bloat:** Naive tick-by-tick counterfactual tables duplicate thousands of bars per trade (`~500 KB/trade` → `15 GB/yr`). By keeping raw L5 ticks strictly inside [C13](C13_medallion_data_pipeline.md) Silver Parquet and storing only the exact **13-slot Entry + 14-slot Risk-Bounded Exit delta vectors** (`108 B/trade`) in PG17, interactive UI timing curves load in `< 5 ms` with **`< 20 MB/yr`** storage growth.

#### Bidirectional Timing Counterfactuals & Execution Efficiency Quadrant Diagram
```mermaid
flowchart LR
  TR["Closed Trade + C13 L5 Ticks\n(C02 Book Walk + C03 Fees)"] --> ENT["13-pt Entry Timing Vector\n(-15m..-30s | 0 | +30s..+15m)\n+ 13-bit Stop-Out Mask"]
  TR --> EXT["14-pt Risk-Bounded Exit Vector\n(-15m..-1m | 0 | +1m..EOD)\n(Clamped to Original SL Envelope)"]
  ENT --> EFF["Entry Eff bps (0..10000)\nPERFECT | GOOD | EARLY | LATE | CHASED"]
  EXT --> XEF["Exit Eff bps (0..10000)\nPrice & Position MAE/MFE\nEdge Ratio & Giveback"]
  EFF --> Q{"Efficiency Quadrant\n(>= 6500 bps High)"}
  XEF --> Q
  Q --> Q1["OPTIMAL\n(High Entry / High Exit)"]
  Q --> Q2["GOOD_ENTRY_LEAKY_EXIT\n(High Entry / Low Exit)"]
  Q --> Q3["CHASED_ENTRY_GREAT_RESCUE\n(Low Entry / High Exit)"]
  Q --> Q4["EARLY_PREMATURE\n(Low Entry / Low Exit)"]
  Q1 --> RL["rl_learning_snapshots\n(v1 -> v2 -> ... -> vN)\n& journal_period_rollups"]
  Q2 --> RL
  Q3 --> RL
  Q4 --> RL

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef vec fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef warn fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef ml fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class TR in
  class ENT,EXT,EFF,XEF vec
  class Q gate
  class Q1 ok
  class Q2,Q3,Q4 warn
  class RL ml
```

#### Valkey 8, NATS JetStream & Parquet Gold Contracts
- **NATS JetStream Stream `TF_LEDGER`:**
  - `tf.ledger.events` — Ordered per-strategy event stream (`PreSnapshot`, `TradeAction`, `CloseSeal`, including all C07 adjustment events); `WorkQueue` / `Limits` retention `7d`, max `16 GiB`, replicated/fsynced; consumed by C05 (rolling Brier drift) and C06 (Bayesian NIG Affinity Matrix updates).
  - `tf.ledger.dlq` — Malformed/orphan events routed for operator audit.
  - `tf.ledger.tax.live_fills` — Authoritative `LiveTaxFillEvent` feed consumed by [C21](C21_indian_itr_tax_accounting.md). **Hard Publisher Filter:** emits **strictly** `mode = 'LIVE' AND is_virtual_netting = false AND broker_id IN (1..3)` (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX; zero AngelOne/Upstox) with itemized `ChargeBreakdownPaise` (separating `stt_ctt` for Sec 36(1)(xv)), 12-char `ISIN` mandatory on `EQ_DELIVERY`, and C02's `broker_tag` + `client_order_id` + `broker_order_id` + `exchange_trade_id` for contract-note reconciliation.
  - `tf.alerts.emit.p1` / `tf.alerts.emit.p2` / `tf.alerts.emit.p3` — Redacted [C12](C12_notification_alerting_engine.md) `AlertEnvelope`s: `C08_ORPHAN_TRADE_ACTION` / `C08_WAL_SPILL_HIGH` (`P1`), `C08_ATTRIBUTION_MISMATCH` / `C08_SKIP_STORM_DETECTED` (`P2`), and `C08_POST_EXIT_WEEKLY_LLM_POSTMORTEM` (`P3`).
- **Valkey 8 Keyspace:**
  - `tf:c08:skip:{strategy_id}:{instrument_key}:{bar_bucket}:{block_reason}` -> `decision_id` (TTL `skip_coalesce_window_sec + 30s`) for O(1) burst coalescing.
  - `tf:c08:parity:{strategy_id}` -> Hash `{slippage_drift_pct, win_rate_drift_pp, rolling_sharpe, rolling_30d_sharpe_shadow, mean_slippage_delta_bps, realized_max_dd_bps, shadow_days, shadow_trades, updated_ts_ns}` read by [C18](C18_lifecycle_broker_approval_gates.md) (CUSUM/probation & Gate 1/2/3 checks) and [C17](C17_autonomous_alpha_loop.md) (Stage 6/7 graduation & decay detection).
- **Parquet Gold RL Experience Store:**
  - Path (aligned with [C13](C13_medallion_data_pipeline.md)): `gold/rl_trajectories/strategy={strategy_id}/date={YYYY-MM-DD}/traj-{blake3_8}.parquet` plus sibling `manifest.json` (`skipped_fraction >= 0.05` stratified across `BlockReason` buckets and C06 regimes, matching [C05](C05_strategy_ml_runtime_management.md) `PRE-C05-05`; Zstd level 3, row-group `65_536` rows).
  - Exact Arrow Schema:
    - `episode_id: Utf8` (not null, equals `decision_id` string)
    - `step_idx: UInt32` (not null, monotonic `0..N-1`)
    - `ts_ns: Int64` (not null)
    - `state_vec: FixedSizeList<Float32, 64>` (not null; `[0..31]` C04 features, `[32..39]` C06 regime, `[40..47]` L5 OBI/spread/depth, `[48..55]` Black-76 Greeks/IV, `[56..63]` position/margin/time-to-close)
    - `action_id: UInt8` (not null, `RlActionId`)
    - `reward_f32: Float32` (not null, shaped reward `r`)
    - `next_state_vec: FixedSizeList<Float32, 64>` (not null)
    - `done: Boolean` (not null)
    - `regret_f32: Float32` (not null, horizon-normalized regret in bps)
    - `coverage_pct: Float32` (not null, guaranteed `>= 98.0`)

### 6.4 Exact Internal & OpenAPI 3.1 Interfaces
| Endpoint / Internal RPC | Method | Request / Parameters | Response Payload | Auth / SLO |
|---|---|---|---|---|
| `/api/v1/ledger/decisions` | `GET` | `mode, strategy_id, taken, from_ts, to_ts, cursor, limit<=200` | Paginated summary rows + aggregate attribution waterfall | Operator JWT; `< 40 ms` p99 |
| `/api/v1/ledger/decisions/{decision_id}/replay` | `GET` | `include_ghost_ticks=true` | Full `PreTradeSnapshot`, `trade_actions[]`, `AttributionWaterfall`, `post_exit_outcomes[]`, L5 ghost curve | Operator JWT; `< 120 ms` p99 |
| `/api/v1/ledger/decisions/{decision_id}/similar` | `POST` | `{k: 20, mode_filter?, min_coverage_pct?: 98.0}` | Top-K cosine-nearest historical setups (`distance, net_pnl_paise, mae_bps, mfe_bps, exit_regret_paise`) + aggregate win-rate | Operator JWT; `< 50 ms` p99 |
| `/api/v1/ledger/decisions/{decision_id}/tags` | `PATCH` | `{tags: string[], notes: string}` | Updated metadata (audited in `app-audit`; financial columns immutable) | Operator JWT + CSRF |
| `/api/v1/ledger/postmortems/latest` | `GET` | `cadence=DAILY\|WEEKLY` | Verified `PostMortemFactsJson` + grounded narrative + `hallucination_guard_passed: bool` | Operator JWT; `< 30 ms` p99 |
| `/api/v1/ledger/exports` | `POST` | `{format: CSV\|NDJSON\|PARQUET, from_date, to_date, mode}` | Async C11 `app-io` export job handle + SHA-256 checksum | Operator JWT |
| `/api/v1/journal/rollups` | `GET` | `period=daily\|weekly\|monthly\|yearly, calendar=fy\|cal, group_by=broker\|strategy\|symbol\|segment\|regime\|dow\|hour\|side\|playbook\|mistake, from, to` | Calendar/FY rollup rows (`trade_count`, `win_rate_bps`, `gross/fees/slippage/net_paise`, `expectancy_r_bps`, `sharpe_100x`, `avg_entry/exit_eff_bps`, `skipped_signal_count`, `winners_blocked_paise`, `losses_dodged_paise`) | Operator JWT; `< 35 ms` p99 |
| `/api/v1/journal/calendar` | `GET` | `year, calendar=fy\|cal` | Daily net P&L (`Paise(i64)`), trade count, skipped count, best/worst day for Monthly P&L Heatmap SVG | Operator JWT; `< 25 ms` p99 |
| `/api/v1/journal/trades/{decision_id}/timing-counterfactual` | `GET` | `decision_id` | Full `trade_timing_counterfactuals` row: 13-pt entry vector + 13-bit stop mask, 14-pt risk-bounded exit vector, Price+Position MAE/MFE, quadrant, itemized fees/slippages, reason codes & what-if delta | Operator JWT; `< 20 ms` p99 |
| `/api/v1/journal/rl-evolution` | `GET` | `entity_type=model\|strategy, entity_id` | Ordered `v1 → vN` `rl_learning_snapshots[]` with generation-over-generation deltas & `top_learned_adjustments_json` | Operator JWT; `< 30 ms` p99 |
| `/api/v1/journal/comparisons/models` | `GET` | `window, regime` | Side-by-side Model A vs Model B vs Rule-Only Baseline statistics matrix (deltas, paired t-stat / p-value, DSR) | Operator JWT; `< 80 ms` p99 |
| `/api/v1/journal/comparisons/strategies` | `GET` | `window, regime` | Strategy A vs Strategy B performance matrix + regime affinity breakdown + pairwise daily return correlation matrix | Operator JWT; `< 80 ms` p99 |
| `/api/v1/journal/trades/{decision_id}/tags` | `PATCH` | `{playbook_tags: string[], mistake_tags: string[], notes: string}` | Updated journal tags/notes (financial columns strictly immutable; emits `tf.journal.rollups.updated`) | Operator JWT + CSRF |

#### Model & Strategy Comparison Statistical Formulas
- **Model A vs Model B vs Rule-Only Baseline (`GET /api/v1/journal/comparisons/models`):** Computed strictly over matched decision timestamps (`decision_id` or common bar window) using net-of-cost outcomes:
  - `delta_win_rate_bps = wr_a_bps - wr_b_bps`; `delta_brier = brier_a - brier_b` (negative = better calibration); `delta_mae_bps`, `delta_mfe_bps`, `delta_entry_eff_bps`, `delta_exit_eff_bps`, `delta_net_pnl_paise = sum_net_a - sum_net_b`.
  - **Paired Sharpe Difference & Significance:** Jobson-Korkie-Memmel z-statistic (`z_jkm`) over daily net return series `(r_a, r_b)` returning two-sided `p_value`; **Deflated Sharpe Ratio (`DSR`)** computed via [C14](C14_permutation_search_registry.md) authoritative `cumulative_unique_trials_n`.
- **Strategy A vs Strategy B (`GET /api/v1/journal/comparisons/strategies`):** Computed over aligned IST trading dates:
  - `net_return_bps`, annualized `sharpe` (`sqrt(252) * mean / std`), `sortino` (`sqrt(252) * mean / downside_std`), `calmar` (`annualized_ret / max_dd`), `max_dd_bps`, `profit_factor` (`sum_win_paise / max(sum_loss_paise, 1)`), `fee_drag_bps` (`total_fees / max(abs(gross_pnl), 1) * 10_000`), `slippage_bps`, **Regime Affinity** (net expectancy `R` keyed by [C06](C06_market_regime_engine.md) `regime_id`), and symmetric **Pairwise Return Correlation Matrix** (Pearson `rho_ij` in `[-1.0..+1.0]`, flagging `rho_ij > 0.65` for [C17](C17_autonomous_alpha_loop.md)/[C18](C18_lifecycle_broker_approval_gates.md) concentration limits).

### 6.5 Cross-Cluster Integration & Handshake Matrix
| Peer Component | Direction | Exact Handshake Contract (Struct / NATS / Valkey / SQL / Parquet) | Invariants & Failure-Propagation Behavior |
|---|---|---|---|
| [C09 Kernel](C09_unified_deterministic_kernel.md) & [C15 Compute](C15_apple_silicon_compute_engine.md) | Upstream -> C08 | Lock-free `C09` `outbound_persist` `SpscRing128` (`32_768` slots, `align(128)`) -> local NVMe WAL -> NATS `tf.ledger.events` (`PreTradeSnapshot`, `TradeActionRecord`) | `< 1.0 µs` P-core ring push; if Postgres stalls, WAL spills up to `4_096 MiB` and replays idempotently (`0` taken-trade drops, `0` C09 stall). |
| [C02 OMS](C02_oms_l5_simulator.md) & [C03 RMS](C03_indian_rms_span_charges.md) | Bidirectional | Consumes `oms_fills` (`broker_tag`, `client_order_id`, `is_virtual_netting`, `broker_id`) and C03 `ChargeBreakdownPaise`; feeds realized slippage diagnostics back to C02 weekly calibration; calls C02/C03 libraries for counterfactual replays | Version mismatch on `kernel_version` or C10 `rules_snapshot_hash` aborts counterfactual batch (`PRE-C08-06`, C12 P1); virtual-netted fills stay in journal attribution but are excluded from `tf.ledger.tax.live_fills`. |
| [C07 Position Mgmt](C07_position_management.md) | Upstream -> C08 | Discrete `position_adjustment_events` on `tf.ledger.events` mapped 1:1 to `trade_actions.action_kind` (`ADD_TRANCHE`, `SCALE_OUT`, `MOVE_STOP`, `ROLL_UNTESTED`, `ROLL_TESTED`, `ROLL_EXPIRY`, `CONVERT_FREE_SPREAD`, `DELTA_HEDGE`, `REJECTED`) | Every adjustment writes a monotonic `seq_no` row; `position_mgmt_paise` isolates exact C07 alpha with `0 paise` waterfall discrepancy. |
| [C05 ML](C05_strategy_ml_runtime_management.md) | Bidirectional | Consumes `ml_model_hash`, `ml_prob_bps`, predicted MAE/MFE; exports `gold/rl_trajectories/strategy={strategy_id}/date={YYYY-MM-DD}/traj-{blake3_8}.parquet` + `manifest.json` (`coverage_pct >= 98.0%`, `skipped_fraction >= 0.05`) and streams `tf.ledger.events` for rolling Brier | If stratified `skipped_fraction < 0.05`, C08 blocks CQL manifest seal (`PRE-C05-05`) and fires C12 P2 while allowing GBDT Meta-Labeling to proceed. |
| [C06 Regime](C06_market_regime_engine.md) | Bidirectional | Consumes 8-slot `regime_vector` & `regime_id` into `PreTradeSnapshot` and `setup_embedding`; streams finalized closed-trade outcomes on `tf.ledger.events` to update `regime_affinity_matrix` | Non-finite regime features are zero-sanitized (`EC-C08-13`), flagged in `pre_snapshot_json`, and excluded from RL Parquet packs. |
| [C10 Rules](C10_bitemporal_market_rules_ledger.md) & [C13 Lakehouse](C13_medallion_data_pipeline.md) | Upstream -> C08 | Calls `C10::resolve_horizon_ts()` + corporate-action split factors; scans C13 Silver `ticks_l5` (`16_384`B page-aligned Arrow) for `+5m..EXPIRY` replays & `coverage_pct` checks | Missing C10 calendar defers C11 horizon job (`60s..900s` backoff, C12 P2); C13 coverage `< 98.0%` scores UI outcome with badge but excludes RL export. |
| [C11 Jobs](C11_resumable_job_workflow_engine.md) | Orchestrator | Lane 2 resumable DAG using `CheckpointCursor::C08PostExit` for 6 post-exit horizons, RL Parquet packing, and EOD/weekly post-mortems | Worker crash resumes cleanly at exact `horizon_code` with idempotent `PRIMARY KEY (decision_id, horizon)` writes. |
| [C17 AutoFactory](C17_autonomous_alpha_loop.md) & [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md) | C08 -> Downstream | Writes `ParityTelemetrySnapshot` to Valkey `tf:c08:parity:{strategy_id}` (`slippage_drift_pct`, `win_rate_drift_pp`, `rolling_sharpe`, `shadow_days`, `shadow_trades`, `realized_max_dd_bps`) and closed-trade residuals for C18 CUSUM | Attribution mismatch (`verify_zero_discrepancy != Ok`) blocks seal and prevents unverified PnL from corrupting C18 CUSUM or C17 Stage 6/7 graduation. |
| [C21 Tax Engine](C21_indian_itr_tax_accounting.md) | C08 -> Downstream | Publishes `LiveTaxFillEvent` on `tf.ledger.tax.live_fills` strictly matching `mode = 'LIVE' AND is_virtual_netting = false AND broker_id IN (1..3)` with `ChargeBreakdownPaise`, 12-char `ISIN` (`EQ_DELIVERY`), `broker_tag`, and `client_order_id` | Missing/invalid `ISIN` on `EQ_DELIVERY` quarantines fill to `tf.ledger.dlq` + C12 P1; `PAPER`/`SHADOW`/virtual-netted fills are physically blocked from C21. |
| [C23 Data Analytics](C23_data_analytics_and_readiness.md) | Shared `m0022` + C08 -> C23 | Co-owns migration `m0022_tf_c23_data_analytics_and_journal_rollups.rs` (`3` C08 tables + `5` C23 tables = `8` tables); feeds `journal_period_rollups`, `trade_timing_counterfactuals`, and `rl_learning_snapshots` into C23 readiness/diagnostic dashboards | Strict `Int64` paise totals + `chk_ttc_net_exact` keep C23 executive analytics reconciled to C08 with `0 paise` drift. |
| [C12 Alerts](C12_notification_alerting_engine.md) & [UI](UI_operator_command_center.md) | C08 -> Downstream | Publishes hallucination-verified digests on `tf.alerts.emit.p3` (`C08_POST_EXIT_WEEKLY_LLM_POSTMORTEM`) and operational alerts on `p1`/`p2`; serves replay, waterfall, and `pgvector` top-K APIs (`< 50 ms`) | LLM hallucination fails back after 1 retry to deterministic Rust markdown template so zero fabricated numbers ever reach C12 or UI. |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

- **Execution Plan & Beads:** [P3 — C04 / C07 / C08 / UI3](../implementation_plan/phase3/P3_f6_f7_f8_c08_ledger_and_ui3.md) (`tf-p3-f6..f7`), [C08 / C14 / C17 Sub-Spec](subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md), and [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md).
- **Scaffold Seam `S5` Partition, Cold Offload & Export Constraints (`m0016`):** `m0016_tf_c08_decision_ledger_pgvector.rs` pre-creates the **current month + next 2 monthly child partitions** (`T`, `T+1`, `T+2`, plus `DEFAULT` safety overflow; rolling C11 Lane 2 job extends to `T+3` on the 1st of each month at `03:00 IST`). Because PostgreSQL forbids direct `COPY <table> TO` on declarative partitioned parent tables, all `app-io` CSV/NDJSON/Parquet bulk exports and archives execute **`\COPY (SELECT ... FROM decision_ledger WHERE ...)`** (and equivalent `trade_actions` query form) against bounded date predicates. **Single-Host SSD Auto-Scaled Cold Offload:** Recent monthly `decision_ledger`/`trade_actions` partitions plus active HNSW `vector(64)` cosine indexes remain hot on NVMe; cold retention window scales dynamically via `host_probe` usable free disk (`> 90d` on smaller `~256 GB` SSDs up to `> 180d` on `>= 512 GB` SSDs, any macOS host or Linux cloud VM — zero multi-Mac LAN assumption) before offloading cleanly to checksummed ZSTD Parquet archives via `StorageRemoteProfile` (RL Parquet continues using `CompactL5`/compact vectors) prior to detach.

#### Workspace Crate & Service File Map
C08 lives inside safe domain crate `crates/tf-ledger` (shared with [C14](C14_permutation_search_registry.md), `100% #![forbid(unsafe_code)]`) and is hosted asynchronously by `services/event-worker` (`tf-event-worker`) and `services/api-gateway` (`tf-api-gateway`), consuming lock-free events emitted from `services/trading-engine` (`tf-trading-engine`):

```text
crates/tf-ledger/
├── Cargo.toml                           # [lints] workspace = true (unsafe_code = "forbid", zero unwrap/panic)
└── src/
    ├── lib.rs                           # Re-exports canonical helpers: waterfall, counterfactual, rl_pack, similarity, postmortem, registry
    ├── config.rs                        # C08Config strict [min..max] validator via app-config (figment 0.10)
    ├── ingestion/
    │   ├── ring_emitter.rs              # <1us SpscRing128 (rtrb) producer wired into tf-trading-engine outbound_persist
    │   ├── wal_spill.rs                 # Local NVMe CRC32C spill WAL (4_096 MiB cap) & idempotent PG17 replayer
    │   └── skip_coalescer.rs            # Valkey tf:c08:skip:* O(1) burst coalescer (taken=true never coalesced)
    ├── waterfall.rs                     # ARCH-09 float-free i128 -> Paise(i64) round_half_even_i128 6-bucket attribution
    ├── counterfactual.rs                # C10 +5m..EXPIRY calendar resolver, C13 coverage gate, C02/C03 4 alt-action replays
    ├── rl_pack.rs                       # [f32; 64] encoder, shaped reward r, Arrow 60.1.0 / Parquet 60.3.0 Zstd Gold writer
    ├── similarity.rs                    # L2-normalized vector(64) HNSW top-K query builder (ef_search=64)
    └── postmortem.rs                    # Deterministic PostMortemFactsJson + app-llm (Splash/oMLX or Ollama, <think> strip) + Hallucination Guard

services/event-worker/src/c08/
├── ledger_consumer.rs                   # NATS JetStream TF_EXECUTION_LEDGER consumer -> PG17 + tf.ledger.tax.live_fills
├── post_exit_dag.rs                     # C11 Lane 2 resumable CheckpointCursor::C08PostExit worker
└── rl_and_postmortem_jobs.rs            # Nightly Parquet Gold packer + EOD/weekly grounded post-mortem publisher
```

#### `deny.toml`-Verified OSS Crates & `rust-app-scaffold v1.2.3` Reuse
All external dependencies inherit root `Cargo.toml` pins (`edition = "2024"`, `resolver = "3"`, `rust-version = "1.95"`, toolchain `1.100.1`) and pass `cargo deny check` (`MIT` / `Apache-2.0` / `BSD` / `CC0-1.0` exclusively; `wildcards = "deny"`, `yanked = "deny"`):
- **Storage, Vector & Columnar Stack:** `sea-orm 2.0` (`app-db` + `app-pools`), `pgvector` (`>= 0.7.0`, HNSW `vector(64)` cosine index in `truefill-db`, formatted via `app_db::format_vector_literal(&[f32])`), `pg_duckdb` (off-hot-path ad-hoc joins against Gold Parquet), `arrow 60.1.0` (`Metadata` type) + `parquet 60.3.0` (`zstd` feature) + `datafusion 56.0.0` (`Apache-2.0`), `deadpool-redis 0.23` (`app-cache`), `async-nats 0.53` (`app-events`).
- **Hashing, Time, Errors & Testing:** `blake3 1.8.9` (`CC0-1.0 OR Apache-2.0`), `uuid 1.30` (`v7`), `thiserror 2.0`, `serde 1.0`, `serde_json 1.0`, `proptest 1.6`, `criterion 0.8`.
- **Scaffold Foundation Crates (Zero Reinvention):**
  - `app-pools` (**`ARCH-05`**): All Postgres, Valkey, and NATS pools originate exclusively from `app-pools` (direct pool constructors banned).
  - `app-migrations`: Registers **`m0016_tf_c08_decision_ledger_pgvector.rs`** (declarative monthly `PARTITION BY RANGE` on `decision_ledger(signal_month)` & `trade_actions(action_month)` with scaffold seam `S5` pre-created current + next 2 monthly child partitions extended to `T+3` by C11, local HNSW index, `chk_waterfall_exact_zero`, `chk_live_cert_present`), **`m0020_tf_c20_chaos_ui_and_sql_roles.rs`** (`BRIN` indexes on monotonic `signal_ts_ns`/`ts_ns` and 4-role isolation blocking `DELETE` on `decision_ledger`), and **`m0022_tf_c23_data_analytics_and_journal_rollups.rs`** (`journal_period_rollups`, `trade_timing_counterfactuals`, `rl_learning_snapshots` + `5` [C23](C23_data_analytics_and_readiness.md) tables = `8` tables total, `< 20 MB/yr`).
  - `app-jobs` ([C11](C11_resumable_job_workflow_engine.md)): Runs post-exit counterfactual DAGs, nightly RL packing, and weekly HNSW `REINDEX CONCURRENTLY` using fenced `lease_token` checkpoints.
  - `app-llm`: Connects to host-native **Splash** / **oMLX** via `http://host.docker.internal:8000/v1` (`$0.00` default, `ADR-C15-05`, deterministic `<think>` stripping; optional legacy `truefill-ollama` `--profile llm` `:11434`) for daily/weekly post-mortems strictly gated by `postmortem.rs`'s deterministic Hallucination Guard.
  - `app-io` & `app-audit`: Streams CSV/NDJSON/Parquet journal exports using `\COPY (SELECT ...)` (required for declarative partitioned parent tables under `S5`) and records immutable operator tag edits.
  - `app-http` & `app-telemetry` (**`ARCH-06`**): Exposes C08 OpenAPI 3.1 routes in `tf-api-gateway` through `observe_router` + `--dump-openapi`, attaching canonical `tracing` fields (`decision_id`, `client_order_id`, `broker_tag`, `strategy_id`, `mode`).

#### Ordered Implementation Steps (Phase 3)
1. Land reversible SeaORM migration `m0016_tf_c08_decision_ledger_pgvector.rs` and verify `make check-migrations` (`up -> down -> up`) plus `S5` pre-created current + next 2 monthly partitions (and C11 `T+3` monthly pre-creator).
2. Implement float-free `tf_ledger::waterfall` (`round_half_even_i128` + `verify_zero_discrepancy()`) and lock `10_000`-case `proptest` proving `0 paise` discrepancy under `ARCH-09`.
3. Implement `ingestion::{ring_emitter, wal_spill, skip_coalescer}` wired to `tf-trading-engine`'s `outbound_persist` `SpscRing128` (`32_768` slots) and `tf-event-worker` JetStream consumer with strict `LiveTaxFillEvent` filter (`mode == Live && !is_virtual_netting && broker_id in 1..=3`).
4. Build `counterfactual.rs` (C10 calendar horizons, C13 coverage gate, C02/C03 4 alt-action replays) as a resumable C11 Lane 2 DAG and wire `tf:c08:parity:{strategy_id}` updates for C17/C18.
5. Build `rl_pack.rs` (`[f32; 64]` Arrow/Parquet Zstd Gold writer with `>= 5%` stratified skipped-signal manifest check), `similarity.rs` (`pgvector` HNSW `< 50 ms`), `postmortem.rs` (`app-llm` + Hallucination Guard), and `tf-api-gateway` OpenAPI 3.1 endpoints.

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 End-to-End Ingestion, Attribution, Counterfactual & RL Packing Architecture
```mermaid
flowchart TB
  C09["C09 Kernel (P-Core)\nSignals, Skips, Fills, Rolls"] -->|"128B SPSC (<1us)"| WAL["Local NVMe WAL Spill\n& NATS tf.ledger.events"]
  WAL --> WR["C08 Ledger Writer\n(event-worker)"]
  WR -->|"taken=false"| COAL["Burst Coalescer\n(Valkey tf:c08:skip:*)"]
  WR -->|"taken=true"| FULL["100% Lossless Writer\n(Zero Drop Invariant)"]
  COAL --> PG["PostgreSQL 17 + pgvector\n(HNSW m=16, ef_construction=64)"]
  FULL --> ATTR["Integer Attribution Engine\n(0-Paise Exact Waterfall Check)"]
  ATTR --> PG
  PG -->|"Close / Skip Trigger"| C11["C11 Post-Exit DAG\n(+5m | +15m | +1h | EOD | +1d | EXPIRY)"]
  C13["C13 Lakehouse L5 Archive"] --> C11
  C10["C10 Exchange Calendars"] --> C11
  C11 --> CF["Counterfactual Engine\n(C02 L5 Walk + C03 Fees\nRegret | Saved DD | 4 Alt Actions)"]
  CF --> PG
  CF -->|"coverage >= 98%"| RL["Parquet Gold RL Store\n(state[64], action, r, next_state[64])"]
  RL --> C05["C05 Offline RL & Retrain"]
  PG --> PM["Deterministic Facts Builder\n-> app-llm -> Hallucination Guard"]
  PM --> C12["C12 P3 Digest & UI Cockpit"]
  PG --> C18["C18 Parity/Decay Monitor\n& C21 Live Tax Feed"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef stor fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ml fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d

  class C09,C13,C10 in
  class WAL,WR,COAL,FULL,PG stor
  class ATTR,C11,PM gate
  class CF,RL,C05 ml
  class C12,C18 ok
```

### 7.2 Decision Record Lifecycle State Machine
```mermaid
stateDiagram-v2
  [*] --> CAPTURED_PRE : Signal emitted (taken or skipped)
  CAPTURED_PRE --> SKIPPED_TRACKING : Blocked by C03/C05/C06/C16/C18/C19
  CAPTURED_PRE --> OPEN_TRACKING : Entry fill received from C02
  OPEN_TRACKING --> OPEN_TRACKING : C07 pyramid / scale-out / roll / SL move
  OPEN_TRACKING --> CLOSED_ATTRIBUTING : Net position reaches 0
  CLOSED_ATTRIBUTING --> POST_EXIT_PENDING : 0-paise waterfall verified & locked
  SKIPPED_TRACKING --> POST_EXIT_PENDING : Coalesce window closed & C11 DAG queued
  POST_EXIT_PENDING --> HORIZON_COMPLETE : All 6 horizons (+5m..EXPIRY) persisted
  HORIZON_COMPLETE --> PACKED_FOR_RL : coverage >= 98% & Parquet written
  HORIZON_COMPLETE --> [*] : Excluded from RL (low coverage / synth)
  PACKED_FOR_RL --> [*]

  classDef pre fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef live fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef wait fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef rl fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef skip fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class CAPTURED_PRE pre
  class OPEN_TRACKING live
  class CLOSED_ATTRIBUTING,POST_EXIT_PENDING wait
  class HORIZON_COMPLETE,PACKED_FOR_RL rl
  class SKIPPED_TRACKING skip
```

### 7.3 Grounded `app-llm` Post-Mortem & Hallucination-Guard Sequence
```mermaid
sequenceDiagram
  autonumber
  participant C11 as C11 EOD/Weekly Job
  participant FB as Rust Facts Builder
  participant PG as PostgreSQL 17
  participant LLM as app-llm (Ollama/API)
  participant HG as Hallucination Guard
  participant C12 as C12 P3 Digest

  rect rgb(219, 234, 254)
    C11->>PG: Query sealed trades, skipped regrets, slippage, parity
    PG-->>FB: Exact integer Paise & bps rows
    FB->>FB: Build canonical PostMortemFactsJson (SHA-256 hashed)
  end
  rect rgb(243, 232, 255)
    FB->>LLM: Grounded prompt + strict JSON schema + PostMortemFactsJson
    LLM-->>HG: Narrative JSON {headline, bullets, cited_numbers, cited_decision_ids}
    HG->>HG: Regex extract all numbers & UUIDs; verify 100% match within 0.01
  end
  alt Guard Passed
    rect rgb(220, 252, 231)
      HG->>PG: Persist verified post-mortem + facts hash
      HG->>C12: Publish verified P3 digest on tf.alerts.emit.p3
    end
  else Mismatch Detected (Retry <= 1)
    rect rgb(255, 228, 230)
      HG->>LLM: Retry once with exact mismatched token list
      LLM-->>HG: Second narrative attempt
      HG->>HG: Re-verify; on second failure switch to Rust Template Fallback
      HG->>C12: Publish guaranteed-accurate Rust template digest + metric alert
    end
  end
```

### 7.4 State Transition & Guard Table
| From State | To State | Trigger Event | Deterministic Guard Condition | Side Effects |
|---|---|---|---|---|
| `[*]` | `CAPTURED_PRE` | C09 signal event | Valid UUIDv7 `decision_id`, valid `InstrumentKey`, `cert_hash` present if `LIVE` + `taken=true` | Insert `decision_ledger` + 64D `setup_embedding` |
| `CAPTURED_PRE` | `SKIPPED_TRACKING` | `taken == false` | Valid non-`None` `BlockReason`; coalesce check via Valkey `tf:c08:skip:*` | Either insert row or atomically `skip_count = skip_count + 1` |
| `CAPTURED_PRE` | `OPEN_TRACKING` | `ENTRY_FILL` from C02 | `fill_qty > 0`, `fill_price_1e4 > 0`, monotonic `seq_no` | Append `trade_actions` row; emit `LiveTaxFillEvent` to `tf.ledger.tax.live_fills` strictly if `mode = 'LIVE' AND is_virtual_netting = false AND broker_id IN (1..3)` |
| `OPEN_TRACKING` | `OPEN_TRACKING` | C07 action or partial fill | Position net qty `!= 0`, monotonic `seq_no` | Append `trade_actions`; update running MAE/MFE watermark |
| `OPEN_TRACKING` | `CLOSED_ATTRIBUTING` | `FINAL_EXIT_FILL` | Net position qty `== 0` across all legs of `decision_id` | Lock fill sequence; invoke `AttributionWaterfall::compute` |
| `CLOSED_ATTRIBUTING` | `POST_EXIT_PENDING` | Waterfall computed | `verify_zero_discrepancy() == Ok(())` AND `statutory_charges_paise >= 0` | Persist waterfall columns; enqueue C11 6-horizon DAG |
| `SKIPPED_TRACKING` | `POST_EXIT_PENDING` | Coalesce window elapsed | `now_ns >= first_seen_ts_ns + skip_coalesce_window_sec * 1e9` | Enqueue C11 6-horizon DAG with `TakeSkippedSignal` replay |
| `POST_EXIT_PENDING` | `HORIZON_COMPLETE` | 6th horizon written | All 6 rows (`+5m..EXPIRY`) exist in `post_exit_outcomes` | Update rolling C18 parity cache `tf:c08:parity:{strategy_id}` |
| `HORIZON_COMPLETE` | `PACKED_FOR_RL` | Daily RL pack job | `coverage_pct >= 98.0` AND provenance in allowlist | Write Zstd Parquet Gold partition; record manifest hash |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Exhaustive Failure Mode & Recovery Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C08-01` | **Option contract expires before `+1d` horizon** | C10 returns `expiry_ts_ns < t_exit + 1 trading day` | Clamp horizon end to `EXPIRY_SETTLEMENT`, compute settlement payout via C10 official close, stamp `truncation_flag = 'TRUNCATED_AT_EXPIRY'`. | Automatic; zero manual work (`event-worker`). |
| `EC-C08-02` | **Signal storm generates `100_000` skipped signals in 5 minutes** | `tf:c08:skip:*` burst rate or daily count `>= max_coalesced_skips_per_day` (`50_000`) | Coalesce identical `(strategy, instrument, bar_bucket, block_reason)` with `skip_count`; beyond daily cap drop snapshots to counter-only telemetry while keeping `100%` of taken trades lossless. | C12 P2 alert `SKIP_STORM_DETECTED`; operator inspects misconfigured strategy rule. |
| `EC-C08-03` | **Attribution waterfall fails `0 paise` invariant check** | `verify_zero_discrepancy()` returns `Err(delta != 0)` | Refuse to seal `POST_EXIT_PENDING`; keep record in `CLOSED_ATTRIBUTING`; log exact leg breakdown; emit C12 P2 alert `ATTRIBUTION_MISMATCH`. | Engineer fixes bug, re-runs idempotent attribution reseal CLI (`tf-ledger reseal`). |
| `EC-C08-04` | **PostgreSQL unreachable for 60s during live market** | `sqlx` pool checkout timeout / connection refused in `event-worker` | C09 P-core never stalls; `wal_spill.rs` buffers all events to fsynced local NVMe WAL (`wal_spill_max_mb = 4_096`) and NATS JetStream retains unacked messages. | Automatic ordered replay with idempotent `ON CONFLICT DO NOTHING` once Postgres returns (`event-worker`). |
| `EC-C08-05` | **Post-exit C11 job crashes after completing `+15m` horizon** | C11 checkpoint cursor shows `last_done = Plus15m` | Resume strictly at `Plus1h`; `PRIMARY KEY (decision_id, horizon)` prevents duplicate horizon rows on retry. | Automatic via C11 resumable DAG (`event-worker`). |
| `EC-C08-06` | **Broker outage leaves 12% missing ticks in `+1h` window** | C13 tick coverage validator reports `coverage_pct = 88.0% < 98.0%` | Still record horizon outcome for UI display with clear coverage badge, but exclude episode from Parquet Gold RL export (`EXCLUDED_LOW_COVERAGE`). | Automatic; backfill via C13 Silver repair allows optional re-score (`event-worker`). |
| `EC-C08-07` | **Manual phone/broker-app trade has no C04 signal** | C01 end-of-minute reconciliation detects unknown `broker_order_id` | Synthesize `EXTERNAL_MANUAL` ledger record (`strategy_id = 'EXTERNAL_MANUAL'`, `action_kind = 'EXTERNAL_MANUAL_FILL'`, zeroed feature vector) so PnL and C21 tax stay 100% complete. | C12 P2 notice; operator adds manual tags in UI. |
| `EC-C08-08` | **`app-llm` hallucinates a fake profit number or wrong `decision_id`** | `hallucination_guard.rs` finds token absent from `PostMortemFactsJson` beyond `±0.01` | Reject output, retry once with mismatch report; if retry also fails, publish deterministic Rust template summary and increment `tf_c08_llm_hallucination_rejected_total`. | Automatic safe fallback; zero false numbers ever sent (`event-worker`). |
| `EC-C08-09` | **Partial fill + broker cancel leaves reduced open qty before exit** | `FINAL_EXIT_FILL` closes exact filled quantity (`qty_filled < qty_ordered`) | Waterfall uses actual filled quantity in `ml_qty` / `gross_realized_paise`; unfilled quantity delta appears transparently inside `position_mgmt_paise` / `l5_slippage_paise` with zero discrepancy. | Automatic (`tf-ledger`). |
| `EC-C08-10` | **Corporate action (stock split/bonus) occurs between `EOD` and `+1d` horizon** | C10 bi-temporal corporate-action check detects ex-date on `T+1` | Apply C10 exact split adjustment factor to `T+1` price before computing `exit_regret_paise` and `saved_dd_paise` so split drops are never miscounted as crashes. | Automatic via C10 lookup (`event-worker`). |
| `EC-C08-11` | **Multi-leg option roll changes `instrument_key` mid-decision** | `ROLL_UNTESTED`, `ROLL_TESTED`, or `ROLL_EXPIRY` action references new `instrument_key` under same `decision_id` | Attribution sums exact cashflows across all legs under the parent `decision_id`; counterfactual tracks the final active rolled contract at exit. | Automatic (`tf-ledger`). |
| `EC-C08-12` | **`pgvector` HNSW index degrades or returns stale recall after bulk insert** | Nightly recall probe on 100 golden vectors drops below `95%` | Run concurrent `REINDEX INDEX CONCURRENTLY idx_decision_ledger_setup_hnsw` during C11 Lane 3 weekend maintenance window. | Automated C11 maintenance job (`event-worker`). |
| `EC-C08-13` | **NaN or Inf appears in C04 feature or Black-76 Greek at signal time** | `state_encoder.rs` finite-check before writing `setup_embedding` | Replace non-finite feature with `0.0`, set `feature_sanitized_mask` bit in `pre_snapshot_json`, log `FEATURE_NON_FINITE` metric, and exclude from RL pack. | Prevents `pgvector` index corruption; engineer audits C04 feature (`C04` owner). |
| `EC-C08-14` | **NATS JetStream delivers duplicate event during reconnect** | Unique constraint on `decision_ledger(decision_id)` and `trade_actions(decision_id, seq_no)` | `INSERT ... ON CONFLICT DO NOTHING` makes every ingestion write strictly idempotent; WAL offset advances cleanly. | Automatic; zero duplicate rows (`event-worker`). |
| `EC-C08-15` | **Counterfactual `TakeSkippedSignal` hits illiquid L5 book with insufficient depth** | C02 L5 walk exhausts all 5 book levels before filling `base_qty` | Mark alt-action score as `PARTIAL_DEPTH_CAPPED`, price remaining qty at worst L5 level + `2x` spread penalty, and flag `illiquid_counterfactual = true`. | Automatic conservative scoring prevents phantom RL rewards (`event-worker`). |
| `EC-C08-16` | **Operator attempts to edit historical PnL or fee column via API** | OpenAPI schema exposes only `operator_tags` and `operator_notes`; DB trigger blocks financial column `UPDATE` after seal | HTTP `403` / Postgres trigger `ERRCODE = 'insufficient_privilege'` preserves immutable tax and audit integrity. | Audit entry recorded in `app-audit` (`api-gateway`). |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped System Race Conditions ([Concurrency & Continuity Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Scenario Affecting C08 | Exact Concurrency & Integrity Defense | Verification Proof |
|---|---|---|---|
| **`RACE-16`** | PostgreSQL `60 s` live outage while `1,000 ticks/s` and `20+` live fills execute | `tf-trading-engine` isolates `outbound_exec` (`4_096` slots) from `outbound_persist` (`32_768` slots = `16.0 MiB`); `wal_spill.rs` flushes `100%` of `taken = true` events to fsynced local NVMe spill WAL (`<= 4_096 MiB`) + NATS `TF_EXECUTION_LEDGER` and replays idempotently (`ON CONFLICT (decision_id) DO NOTHING`) within `< 10 s` of DB recovery while C12 delivers `P0` `< 2 s`. | [C20 Drill 10](C20_chaos_verification_harness.md) (`0` dropped taken trades, `0` duplicates, `0` C09 stall) |
| **`RACE-09`** | Zombie C11 Lane 2 worker wakes after lease expiry and attempts to overwrite newer counterfactual progress | Every C08 post-exit checkpoint commit executes `WHERE lease_token = $5`; stale worker receives `0` rows and aborts cleanly, while `PRIMARY KEY (decision_id, horizon)` prevents duplicate horizon writes. | C11 fenced `lease_token` negative test |
| **`RACE-02`** | Duplicate & out-of-order WS + REST fills arrive during live reconciliation | `trade_actions` enforces `UNIQUE (decision_id, seq_no)` and C02 deduplicates `broker_fill_id` upstream before emitting `TradeActionRecord`; idempotent `ON CONFLICT DO NOTHING` guarantees exact single-counted cashflows. | [C20 Drill 03](C20_chaos_verification_harness.md) + `10_000`-case `proptest` |
| **`RACE-15`** | Midnight UTC boundary & US-DST MCX `23:30` vs `23:55 IST` session close shift during open trades | All `decision_ledger` timestamps are UTC `i64` nanoseconds; `counterfactual.rs` resolves `EOD` and `+1d` boundaries strictly via C10's dynamic `America/New_York` (`17:00 IST`) snapshot so MCX counterfactuals never truncate `25 min` early. | C10 `2020–2030` US-DST fixture suite |
| **`RACE-17`** | `kill -9` crash mid-`TFWL` WAL write during active positions | Upon C09 boot recovery (`< 3.0 s`) and mandatory C01 REST recon, any reconciled fills absent from Postgres replay deterministically via `tf.ledger.events` or synthesize `EXTERNAL_MANUAL_FILL` so C08 and C21 stay complete. | [C20 Drill 06](C20_chaos_verification_harness.md) |

#### Continuity Proofs & Performance / Data-Integrity Bounds ([Perf & Integrity Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **Zero-Drop Outage & Monthly Partition Continuity:** `decision_ledger` (`signal_month`) and `trade_actions` (`action_month`) pre-provision `T+3` monthly child partitions via C11 Lane 2 (`03:00 IST` on the 1st; `P1` if `T+1` missing within `7 d` of month-end). Spill WAL recovery drains at `>= 10_000` events/s with `0` duplicate rows.
- **Exact Memory, Storage & Latency Envelopes:**
  - **P-Core Hot-Path Push:** `< 1.0 µs` p99.9 (`~100 ns` typical), `0` heap allocations (`dhat`-verified) into `outbound_persist` `SpscRing128` (`32_768` slots × `~512 B` = `16.0 MiB` contiguous RAM; `>= 85%` fires C12 `P1`, `>= 98%` activates immediate NVMe spill).
  - **PostgreSQL 17 & `pgvector` Footprint:** `decision_ledger` + `vector(64)` HNSW (`m = 16, ef_construction = 64`) sizes to `~32 MiB` at `100_000` rows (`100%` resident in `shared_buffers = 4 GiB`) and `~15 GiB` over `5 years`, holding `< 50 ms` p99 top-20 cosine similarity at `1_000_000` rows (`>= 95%` recall@20).
  - **Valkey Memory Partitioning:** `tf:c08:parity:*` and `tf:c08:skip:*` reside strictly in `truefill-redis-cache` (`1_792 MiB`, `allkeys-lru`), never competing with `truefill-redis-safety` (`256 MiB`, `noeviction`).
  - **Conservation Laws Enforced:** **Law 4** (`0 paise` telescoping waterfall via `round_half_even_i128` + SQL `chk_waterfall_exact_zero`), **Law 5** (strictly causal RL `[f32; 64]` export requiring `coverage_pct >= 98.0%` and `>= 5%` stratified skipped signals), and **Law 7** (`tf.ledger.tax.live_fills` strictly `mode = 'LIVE' AND is_virtual_netting = false AND broker_id IN (1..3)`).

---

## 9. ADRs & RFCs

### `ADR-C08-01` — Record Skipped Signals Alongside Taken Trades with Burst Coalescing
- **Status:** Accepted (v1)
- **Context:** Logging only executed trades creates severe survivorship/selection bias: C05 ML filters, C06 regime switches, and C16 constraints can silently reject profitable setups without anyone noticing. Conversely, logging raw uncoalesced skips during volatile choppy markets can flood PostgreSQL with tens of thousands of identical rejected ticks per minute.
- **Decision:** Persist all blocked signals alongside taken trades and score them through the exact same C11 post-exit counterfactual pipeline, while coalescing identical `(strategy_id, instrument_key, bar_epoch_sec, block_reason)` skips within `skip_coalesce_window_sec` (`60s` default) and preserving exact `skip_count`. Taken trades remain `100%` lossless and never coalesce.
- **Alternatives Considered:** (1) Log taken trades only (rejected: makes ML/filter ROI unmeasurable). (2) Store every raw skipped tick without coalescing (rejected: risk of Postgres write amplification during signal storms).
- **Consequences:** Honest counterfactual evaluation of every filter in TrueFill with bounded disk growth (`<= 50_000` coalesced skip rows/day).

### `ADR-C08-02` — Dual Store: PostgreSQL 17 + `pgvector` for Interactive Replay and Parquet Gold for Offline RL
- **Status:** Accepted (v1)
- **Context:** Trade journaling, UI scrubbing, C18 parity queries, C21 tax joins, and `pgvector` top-20 setup similarity search require ACID transactions and low-latency indexed SQL (`< 50 ms`). Offline RL training in C05/C15 sequentially scans millions of 64-float transition vectors into Arrow/Metal Unified Memory.
- **Decision:** Use PostgreSQL 17 + `pgvector` (`HNSW m=16, ef_construction=64`) as the transactional source of truth for interactive journaling and similarity search, and export quality-filtered (`coverage_pct >= 98.0%`) causal transitions into immutable Zstd Parquet Gold partitions for Offline RL.
- **Alternatives Considered:** (1) PostgreSQL alone for RL training (rejected: 10×–30× slower sequential float-array scans and no zero-copy Arrow/Metal mmap). (2) Parquet alone (rejected: poor single-row update ergonomics for closing trades and no ACID uniqueness guarantees).
- **Consequences:** Fast UI replay (`< 50 ms` similarity) AND high-throughput zero-copy Apple Silicon RL training (`>= 250k` rows/sec).

### `ADR-C08-03` — Telescoping Integer Attribution Waterfall with Zero-Paise Invariant Gate
- **Status:** Accepted (v1)
- **Context:** Floating-point PnL decomposition routinely produces `₹0.03`–`₹1.40` unexplained residuals across multi-leg option pyramids and partial exits, eroding operator trust and complicating tax reconciliation against C21.
- **Decision:** Compute all 6 attribution buckets in exact `i128 -> Paise(i64)` integer arithmetic using telescoping mid-price differences where `l5_slippage_paise` captures the exact integer difference between theoretical mid-price fills and realized fill cashflows. Enforce `BaseSignal + RegimeRouting + MlEntryExit + PositionMgmt - L5Slippage - StatutoryCharges == NetPnL` in both Rust (`verify_zero_discrepancy`) and PostgreSQL (`CHECK` constraint).
- **Alternatives Considered:** (1) Independent `f64` bucket estimates with a `"misc/rounding"` plug bucket (rejected: hides real accounting bugs).
- **Consequences:** Guaranteed `0 paise` attribution discrepancy on every single trade, from simple equity scalps to 4-leg rolled option spreads.

### `ADR-C08-04` — Institutional Trade Journal Rollups, Bidirectional Entry/Exit Timing Counterfactuals & RL Evolution Tracking (< 20 MB/yr)
- **Status:** Accepted (v1)
- **Context:** Retail journals such as TradesViz, TraderSync, TradeZella, and Edgewonk prove that solo profitability depends on multi-period P&L heatmaps, dual *Price* vs *Position* MAE/MFE, risk-bounded exit efficiency, mistake/playbook tagging, and structured timing reviews. However, storing full bar-by-bar counterfactual curves inside PostgreSQL explodes database size (`~10–20 GB/yr`), while naive unconstrained post-exit "best price" metrics introduce severe hindsight bias.
- **Note on Paper UI & Top-20 `MIS` Alignment:** Trade Journal UI spans **`102` Paper screens (`07.1..07.13`)** covering Daily/Weekly/Monthly/Yearly FY+Cal views, Group by Broker/Strategy/Symbol/Mood/Day-Hour/Playbook-Mistake/Model-vs-Strategy, Top-20 `MIS` intraday attribution, **`08:45 IST` pre-market risk plan attribution**, **rate-limit / OTR (`<= 35:1`, `20:1` target) utilization**, **Budget 2026 fee+slippage waterfall**, entry/exit reasons, and RL learnings over time (storage target: `~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `<= 45 GB` cap on `256 GB` SSD).
- **Decision:** Add three compact tables in **`m0022_tf_c23_data_analytics_and_journal_rollups.rs`** (co-shipped with 5 [C23](C23_data_analytics_and_readiness.md) analytics tables = 8 tables total): (1) `journal_period_rollups` supporting both `CALENDAR` (`Jan–Dec`) and `INDIAN_FY` (`Apr–Mar`) across `DAILY`/`WEEKLY`/`MONTHLY`/`YEARLY` and 11 `group_by` dimensions; (2) `trade_timing_counterfactuals` compressing bidirectional timing curves into fixed **13-point Entry (`52 B`) + 14-point Risk-Bounded Exit (`56 B`) = `108 B/trade`** `INT[]` delta vectors priced through C02 L5 + C03 fees, plus a 13-bit `entry_stop_out_mask`, dual Price/Position MAE/MFE, efficiency quadrant, structured reason codes, and itemized `0 paise` fees/slippages; and (3) `rl_learning_snapshots` tracking `v1 → vN` generation evolution for every `MODEL` and `STRATEGY`.
- **Alternatives Considered:** (1) Store raw tick/candle slices per trade in PostgreSQL (rejected: redundant with C13 Silver Parquet and blows past `10+ GB/yr`). (2) Compute rollups and timing curves ad-hoc on every UI request (rejected: multi-second SQL scans and no historical RL generation archive). (3) Allow unconstrained post-exit peak lookup without stop-loss clamping (rejected: rewards reckless stop-less holding).
- **Consequences:** Full institutional trade journaling matching and exceeding TradesViz/TraderSync/TradeZella/Edgewonk with **`< 20 MB/yr`** PG17 growth (`~8.8–19.6 MB/yr` at `10k–30k` trades/yr), zero hindsight bias, zero manual entry, and closed-loop comparison matrices (`Model A vs B vs Rule-Only` and `Strategy A vs B`).

### `RFC-C08-01` — Counterfactual Reward Calibration Against Real L5 Slippage & C03 Charges
- **Problem:** Naive counterfactual calculators use mid-price differences (`exit_price - future_high`), causing Offline RL policies to learn phantom strategies that "hold longer" or "scalp tiny ticks" that lose money once real orderbook impact and Indian STT/brokerage are paid.
- **Proposal:** Route every `exit_regret_paise` calculation and all 4 standard alternative-action replays (`WiderSL_Plus05ATR`, `TighterTrail`, `HoldToNextHorizon`, `TakeSkippedSignal`) through C02's calibrated L5 book-walking simulator and C03's date-versioned Indian statutory fee engine. Persist `sim_l5_slippage_paise` and `sim_statutory_charges_paise` alongside every alternative score so C05 RL training uses realistic net rewards.
- **Open Validation Question:** Compare simulated `HoldToNextHorizon` slippage against realized exit slippage over 30 days of live/shadow fills to confirm calibration bias stays within `±1.5 bps`.

### `RFC-C08-02` — Setup Embedding Schema Versioning & Zero-Downtime Re-Indexing
- **Problem:** As C04 introduces new features or C06 adjusts regime dimensions across releases, older `setup_embedding vector(64)` rows would inhabit a different vector space than newly recorded trades, degrading `pgvector` cosine similarity accuracy.
- **Proposal:** Attach an explicit `embedding_version SMALLINT NOT NULL DEFAULT 1` column and filter similarity queries strictly to the active version (or dual-write into `setup_embedding_v2` during background backfill via C11 Lane 3 before atomically swapping the active index).
- **Decision Gate:** Lock before v1.1 feature-set expansion.

---

## 10. Verification & Acceptance Criteria

### 10.1 Unit & Mathematical Invariant Tests
- [ ] **Zero-Paise Waterfall Property Test:** `10_000` proptest-generated trades (single-leg EQ, multi-lot FUT, 4-leg CE/PE spreads, C07 pyramids, partial scale-outs, option rolls, negative slippage price improvements) assert `verify_zero_discrepancy() == Ok(())` (`0 paise` delta on `100%` of cases).
- [ ] **Counterfactual Sign & Formula Test:** Synthetic price paths verify `exit_regret_paise > 0, saved_dd_paise == 0` on monotonic post-exit rallies and `exit_regret_paise == 0, saved_dd_paise > 0` on monotonic post-exit crashes, for both LONG and SHORT directions.
- [ ] **Reward Shaping & Coverage Filter Test:** Verify `r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps)` to `1e-6` accuracy; verify episodes with `coverage_pct = 97.99%` are excluded while `98.00%` are included.
- [ ] **Hallucination Guard Unit Test:** Inject `100` mutated LLM outputs (altered rupees, fabricated `decision_id`, flipped sign, rounded > `0.01`); assert `100/100` are rejected and trigger deterministic Rust template fallback.

### 10.2 Integration & Contract Tests
- [ ] **End-to-End 4 Alt-Action Replay Test:** Replay a recorded 1-day NIFTY options L5 fixture through `WiderSL_Plus05ATR`, `TighterTrail`, `HoldToNextHorizon`, and `TakeSkippedSignal`; confirm non-zero C02 L5 slippage and C03 statutory fees match standalone C02/C03 calls bit-for-bit.
- [ ] **Burst Coalescing Contract Test:** Inject `10_000` duplicate skipped signals over 5 minutes; verify Postgres inserts `<= 5` coalesced rows whose `SUM(skip_count) == 10_000`, while `100` interleaved taken trades produce exactly `100` distinct rows.
- [ ] **Parquet Gold Schema & Stratified Skip Contract Test:** Read exported `gold/rl_trajectories/` files and `manifest.json` via Arrow/DataFusion; verify exact column names, types (`FixedSizeList<Float32, 64>`), non-null constraints, partition pruning, and `skipped_fraction >= 0.05` across stratified `BlockReason` buckets (matching C05 `PRE-C05-05`).
- [ ] **Live Tax Fill & Virtual Netting Isolation Test:** Replay mixed `LIVE`, `PAPER`, `SHADOW`, `Sim=255`, and C02 virtual-netted (`is_virtual_netting = true`) fills plus all 9 C07 adjustment kinds; verify `tf.ledger.tax.live_fills` emits **only** `mode = 'LIVE' AND is_virtual_netting = false AND broker_id IN (1..3)` with itemized `ChargeBreakdownPaise` (`stt_ctt` separated), valid 12-char `ISIN` on `EQ_DELIVERY`, and C02's exact `broker_tag` + `client_order_id`.
- [ ] **Top-20 Conviction Cutoff, Pre-Market Budget, CAS Lockout & Broker Capital Skip-Reason Test:** Emit skipped signals carrying `BlockReason::StaleBrokerCapital`, `BlockReason::ConvictionRankCutoff`, `BlockReason::PreMarketBudgetExhausted`, `BlockReason::CasLockoutActive`, and `INSUFFICIENT_LIVE_CAPITAL` (`BlockReason::InsufficientLiveCapital`); verify lossless persistence, burst coalescing by reason, and clean UI/digest aggregation.

### 10.3 Performance, Scale & Parity Benchmarks
- [ ] **Hot-Path Emitter Benchmark:** Criterion benchmark proves `emit_pre_snapshot` + `emit_trade_action` completes in `< 1.0 µs` p99.9 on Apple Silicon P-core with zero heap allocations after warmup.
- [ ] **`pgvector` Similarity Latency Benchmark:** Populate `1_000_000` synthetic 64D unit vectors with HNSW (`m = 16, ef_construction = 64`); verify top-20 cosine similarity query finishes in `< 50 ms` p99 at `ef_search = 64` with `>= 95%` recall@20 vs exact brute-force scan.
- [ ] **RL Parquet Packing Throughput Benchmark:** Pack `1_000_000` transitions in `<= 4.0 seconds` (`>= 250_000` rows/sec) on Apple Silicon NVMe.

### 10.4 Fault-Injection & Operational Drills
- [ ] **60-Second PostgreSQL Outage Drill (C20):** Pause Postgres container for `60s` while C09 executes `500` live/paper trades; resume Postgres and verify `500/500` taken trades and all `trade_actions` arrive with `0` duplicates and `0` drops.
- [ ] **Mid-DAG Crash Resume Drill:** Kill `event-worker` immediately after `+15m` horizon completes; restart and verify C11 resumes strictly at `+1h` through `EXPIRY` with zero duplicate rows.
- [ ] **Expiry Truncation & Corporate Action Split Drill:** Replay an expiring weekly NIFTY option and a 1:5 equity split ex-date across `EOD -> +1d`; verify `TRUNCATED_AT_EXPIRY` and exact split-adjusted regret values.
- [ ] **`m0022` Complete Trade Journal, Bidirectional Counterfactuals & `< 20 MB/yr` Footprint Test:** Verify `m0022_tf_c23_data_analytics_and_journal_rollups.rs` (`up -> down -> up`) creates all `3` C08 tables (`journal_period_rollups`, `trade_timing_counterfactuals`, `rl_learning_snapshots`) alongside `5` C23 tables; verify `CALENDAR` vs `INDIAN_FY` (`Apr–Mar`) rollup parity (`win + loss + breakeven == trade_count`, `gross - fees == net`); verify 13-slot Entry + 14-slot Risk-Bounded Exit vectors enforce original stop-loss clamping & exact 13-bit `entry_stop_out_mask`; verify `waterfall_check_delta_paise == 0` and itemized fee/slippage sum `CHECK` constraints; verify `rl_learning_snapshots` tracks `v1 -> vN` lineage; verify Model/Strategy comparison matrices compute paired `p_value`, `DSR`, and pairwise correlations; and measure PG17 `pg_total_relation_size()` across `30_000` synthetic trades + `25_000` rollups + `1_040` RL snapshots asserting **`< 20 MB/yr`**.

### 10.5 Component Definition of Done (DoD)
Aligned with the 8-gate universal contract in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md), `C08` is complete only when all 8 gates pass with recorded evidence:
1. **Gate 1 — Spec Parity:** Every Rust struct/enum (`PreTradeSnapshot`, `AttributionWaterfall`, `TradeActionKind`, `LiveTaxFillEvent`, `ParityTelemetrySnapshot`), `[c08]` config bound, `m0016` DDL table/constraint (`chk_waterfall_exact_zero`, `chk_live_cert_present`), NATS subject (`tf.ledger.events`, `tf.ledger.tax.live_fills`, `tf.ledger.dlq`), Valkey key (`tf:c08:skip:*`, `tf:c08:parity:*`), and Parquet Gold RL schema matches this specification 1:1.
2. **Gate 2 — Code Hygiene:** `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` domain errors; every ledger span attaches `decision_id`, `client_order_id`, `broker_tag`, `strategy_id`, and `mode`.
3. **Gate 3 — Static, Arch & Deny Gates:** `cargo clippy --workspace --all-targets -- -D warnings` clean (`0` warnings); `cargo test -p arch-tests` passes (`ARCH-02` `#![forbid(unsafe_code)]`, `ARCH-05` `app-pools`, `ARCH-06` `observe_router`/`--dump-openapi`, `ARCH-09` float-free `tf-ledger::waterfall`, `ARCH-10` `RedactedText`); `cargo deny check` green on macOS ARM64 & Linux.
4. **Gate 4 — Unit, Property & Causality Tests:** `10_000`-trade `proptest` proves `0 paise` waterfall error; counterfactual sign tests, reward-shaping tests, `100/100` Hallucination Guard rejection tests, and prefix-truncation causality tests pass `100%`.
5. **Gate 5 — Real-Infra Integration Tests:** Passes against live Docker `PostgreSQL 17 + pgvector` (`m0016` `up -> down -> up` + pre-created `T`, `T+1`, `T+2` monthly partitions + `DEFAULT` safety overflow, extended rolling to `T+3` by C11 Lane 2), `Valkey 8`, `NATS JetStream`, and NVMe Arrow/Parquet (`>= 5%` stratified skipped-signal RL manifest + strict `LIVE & !is_virtual_netting` tax filter).
6. **Gate 6 — Benchmarks & Latency SLAs:** `criterion 0.8` + `dhat` confirm `< 1.0 µs` p99.9 (`0` allocs) P-core ring emission, `< 50 ms` p99 `pgvector` top-20 similarity at `1M` rows (`>= 95%` recall@20), and `>= 250_000` transitions/sec RL Parquet packing.
7. **Gate 7 — Docs & OpenAPI Contracts:** `scripts/dump-and-diff-openapi.sh` + `make contracts` produce `0` diff for `/api/v1/ledger/*` endpoints and regenerated UI TypeScript types; ADRs/RFCs synced in [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md).
8. **Gate 8 — Solo-Ops Runbook, Metrics & Alert Wiring:** Prometheus metrics (`tf_c08_llm_hallucination_rejected_total`, WAL spill depth, counterfactual SLA), C12 `P1`/`P2`/`P3` alert envelopes, and [C20 Drill 10](C20_chaos_verification_harness.md) (`60 s` Postgres outage) pass `100%`.

### 10.6 Trade Journal Paper UI Reference Screens (`64` Artboards / `16` Pages)
Rendered full-page scrollable references bundled in [`design/paper/screens/07-trade-journal/`](../design/paper/screens/07-trade-journal/):

![Trade Journal — Full-Page Periods, Grouping, Timing & RL](../design/paper/screens/07-trade-journal/07-1-trade-journal-full-page-periods-grouping-timing-rl.png)
![Trade Journal — Edge Cases, Timing Leaks & Reconciliation](../design/paper/screens/07-trade-journal/07-2-trade-journal-edge-cases-timing-leaks-reconciliation.png)
![Trade Journal — Empty, First-Time, Loading & Error States](../design/paper/screens/07-trade-journal/07-3-trade-journal-empty-first-time-loading-error.png)
![Trade Journal — Popups, Drawers & Collapsed Interactions](../design/paper/screens/07-trade-journal/07-4-trade-journal-popups-drawers-collapsed-interactions.png)

---

## 11. Traversal

- **Previous:** [C07 — Position Management Engine](C07_position_management.md) | **Next:** [C09 — Unified Deterministic Kernel](C09_unified_deterministic_kernel.md)
- **Deep Recursive Sub-Spec:** [C08 / C14 / C17 Sub-Spec — Decision Ledger Waterfall, Canonical Registry & AutoFactory Isolation](subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md)
- **Implementation Plan & Beads:** [P3 — C04 / C07 / C08 / UI3](../implementation_plan/phase3/P3_f6_f7_f8_c08_ledger_and_ui3.md) (`tf-p3-f6..f7`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem & Feasibility](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Performance & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Connected Components:** [C01 Market Data](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C04 Discovery](C04_automated_strategy_discovery.md) | [C05 ML](C05_strategy_ml_runtime_management.md) | [C06 Regime](C06_market_regime_engine.md) | [C07 Position Mgmt](C07_position_management.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Rules](C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C13 Lakehouse](C13_medallion_data_pipeline.md) | [C14 Registry](C14_permutation_search_registry.md) | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C21 Tax Engine](C21_indian_itr_tax_accounting.md) | [C23 Data Analytics](C23_data_analytics_and_readiness.md) | [UI Cockpit](UI_operator_command_center.md)

---

## Paper UI Permutation Design Captures

### 07.5 · Trade Journal — Daily Period View (Intraday Timeline & Cost Waterfall)

![07.5 · Trade Journal — Daily Period View (Intraday Timeline & Cost Waterfall)](../design/paper/screens/07-trade-journal/07-5-trade-journal-daily-period.png)

### 07.6 · Trade Journal — Weekly Period View (Mon–Fri & Expiry Isolation)

![07.6 · Trade Journal — Weekly Period View (Mon–Fri & Expiry Isolation)](../design/paper/screens/07-trade-journal/07-6-trade-journal-weekly-period.png)

### 07.7 · Trade Journal — Yearly Period View (FY / Calendar 12-Month Matrix)

![07.7 · Trade Journal — Yearly Period View (FY / Calendar 12-Month Matrix)](../design/paper/screens/07-trade-journal/07-7-trade-journal-yearly-period.png)

### 07.8 · Trade Journal — Grouped by Broker (Zerodha EQ vs Dhan F&O vs Fyers MCX)

![07.8 · Trade Journal — Grouped by Broker (Zerodha EQ vs Dhan F&O vs Fyers MCX)](../design/paper/screens/07-trade-journal/07-8-trade-journal-grouped-by-broker.png)

### 07.9 · Trade Journal — Grouped by Strategy (Conviction vs Net Expectancy)

![07.9 · Trade Journal — Grouped by Strategy (Conviction vs Net Expectancy)](../design/paper/screens/07-trade-journal/07-9-trade-journal-grouped-by-strategy.png)

### 07.10 · Trade Journal — Grouped by Symbol / Instrument (Long vs Short MIS)

![07.10 · Trade Journal — Grouped by Symbol / Instrument (Long vs Short MIS)](../design/paper/screens/07-trade-journal/07-10-trade-journal-grouped-by-symbol.png)

### 07.11 · Trade Journal — Per-Trade Deep Analytics (Entry/Exit Counterfactuals & Fees)

![07.11 · Trade Journal — Per-Trade Deep Analytics (Entry/Exit Counterfactuals & Fees)](../design/paper/screens/07-trade-journal/07-11-trade-journal-per-trade-counterfactuals.png)

### 07.12 · Trade Journal — Model vs Strategy Comparison & Statistics

![07.12 · Trade Journal — Model vs Strategy Comparison & Statistics](../design/paper/screens/07-trade-journal/07-12-trade-journal-model-vs-strategy.png)

### 07.13 · Trade Journal — RL Learnings & System Improvement Over Time

![07.13 · Trade Journal — RL Learnings & System Improvement Over Time](../design/paper/screens/07-trade-journal/07-13-trade-journal-rl-learnings-timeline.png)
