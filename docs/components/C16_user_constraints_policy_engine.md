# C16 — User-Defined Constraints & Policy Engine

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C16` |
| **Build Phase** | Phase 2 |
| **Primary Crates** | `crates/tf-constraints` |
| **Helper Modules** | `tf_constraints::{schema, validate, intersect, evaluator, anti_tilt, runtime_state, dry_run}` (canonical registry aliases: `tf_constraints::{policy, table, anti_tilt, dry_run}`) |
| **Service Binary** | Embedded in `tf-trading-engine`, `tf-research-worker`, and `tf-api-gateway` |
| **Docker / `launchd` Topology** | Docker: `truefill-api-gateway` (backed by `truefill-db`, `truefill-redis-safety` / `truefill-redis`, `truefill-nats`, `truefill-openbao`); macOS `launchd`: `com.truefill.trading-engine` (P-Core), `com.truefill.research-worker` (E-Core) |
| **SeaORM Migration ID(s)** | [`m0012_tf_c03_rms_and_c16_constraints.rs`](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`user_policies`, `policy_change_log`, `policy_runtime_state` in `crates/app-migrations/src/`) + `m0024_tf_premarket_risk_mis_short_top20_and_ratelimits.rs` (`premarket_broker_risk_plans`, `short_margin_audit_logs`, `broker_conviction_rankings`, `rate_limit_simulation_profiles`, `rate_limit_audit_snapshots`; `18` migrations `m0007..m0024`, `120` unique tables) |
| **Lint Policy** | `#![forbid(unsafe_code)]` via `[lints] workspace = true` (`unwrap_used`, `expect_used`, `panic`, `await_holding_lock`, `exit`, `dbg_macro` = `"deny"`; `arch-tests` `ARCH-01`, `ARCH-02`, `ARCH-08`, `ARCH-09`, `ARCH-12`, `ARCH-14`) |
| **Profitability Pillar** | Primary **(C) Capital Survival & Tail Protection** \| Secondary **(D) Solo-Ops Automation** ([Pillar 1: Solo Profitability Mission](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Deep Recursive Sub-Spec** | [C03/C16 Pre-Market Risk, MIS Short Margins & Top-20 Allocator](subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) \| governance/flatten handoff detailed in [SUB-C18-C19](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) |
| **Implementation Plan** | [P2 — C02 OMS, C03 RMS & C16 Policy (`tf-p2-f3`)](../implementation_plan/phase2/P2_f2_f3_c03_rms_and_c16_policy.md) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Primary Services** | Embedded pure evaluator inside `services/trading-engine` & `services/research-worker` via [C09 Kernel](C09_unified_deterministic_kernel.md); CRUD, dry-run & Anti-Tilt API in `services/api-gateway` |
| **Scaffold Reuse** | `PostgreSQL 17`, `Valkey 8`, `NATS JetStream`, `app-audit`, `app-auth` (TOTP on policy activation/override — shown in UI as **"6-Digit Phone Code (Authenticator App)"**, offline 30s rolling code, never SMS OTP) |
| **Upstream Deps** | [C03 RMS](C03_indian_rms_span_charges.md) (baseline exchange/broker caps), [C08 Ledger](C08_decision_ledger_post_exit_rl.md) (dry-run replay data), [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) (active session hours & lot sizes) |
| **Downstream Users** | [C02 OMS](C02_oms_l5_simulator.md), [C04 Discovery](C04_automated_strategy_discovery.md), [C07 Position Mgmt](C07_position_management.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C12 Alerts](C12_notification_alerting_engine.md), [C17 AutoFactory](C17_autonomous_alpha_loop.md), [C18 Gates](C18_lifecycle_broker_approval_gates.md), [C19 Kill Switch](C19_failsafe_kill_switch.md), [UI](UI_operator_command_center.md) |

---

## 1. PRD

### 1.1 Plain-English Problem Statement
[C03 RMS](C03_indian_rms_span_charges.md) enforces *what Indian exchanges and brokers legally allow* (SPAN margin, MWPL F&O ban lists, and freeze quantities). However, an exchange will happily let a trader lose 40% of their account in one emotional afternoon or open 60 revenge trades in a choppy session.

**C16 enforces the operator's personal "Trading Constitution"** — hard, declarative rules covering capital budgets, daily/weekly/monthly loss ceilings, losing-streak cool-off breaks, allowed clock windows, instrument allowlists and blocklists, human-approval notional thresholds, and offline research budgets. Every rule is declared once as a typed, versioned policy document and enforced **identically inside [C09 Kernel](C09_unified_deterministic_kernel.md)** across Backtest, Optimization, Paper, and Live modes. Because research runs under the exact same constitution as live trading, TrueFill never wastes compute discovering strategies that violate personal risk tolerance.

### 1.2 Personas & User Stories
- **Solo Capital Owner:** *"I want to declare once: risk at most `1.00%` per trade, keep `20.00%` free cash unencumbered, pause a strategy for `120 minutes` after `3` consecutive losing stops, never open trades between `09:15–09:20 IST` or after `14:45 IST`, and automatically route any order `>= ₹2,00,000` to my Action Center — enforced in under `5 µs` with zero chance a strategy overrides it."*
- **Disciplined Intraday Operator:** *"I want an optional [Anti-Tilt Lock](../GLOSSARY.md) that physically rejects any attempt by me to widen my daily loss limit or remove a cool-off timer while Indian markets are open, while always letting me tighten limits immediately or pull the [C19 Kill Switch](C19_failsafe_kill_switch.md)."*
- **Quant Researcher:** *"Before tightening my spread filter or lowering `max_entries_per_day`, I want to dry-run the exact candidate policy against my historical [C08 Decision Ledger](C08_decision_ledger_post_exit_rl.md) to see how many past winning and losing trades would have been blocked or clamped."*

### 1.3 Success KPIs & Measurable Outcomes
| KPI | Measurement Method | Target |
|---|---|---|
| Hot-path policy evaluation latency | Criterion benchmark of `evaluate_order_intent()` inside C09 | `< 5 µs` p99 (`< 10 µs` p99.9) |
| Policy tightening live propagation | Wall-clock delta from API save to C09 active `PolicySet` swap | `< 100 ms` p99 |
| Research-to-live constraint drift | C20 parity test comparing backtest vs live WAL blocks | `0` divergent decisions |
| Unintended risk-reducing exit blocks | Exhaustive property tests across all `OrderIntent::RiskReducing` cases | `0` blocked exits |
| Mid-session Anti-Tilt bypasses | Security & API negative test suite with `anti_tilt_enabled = true` | `0` successful loosenings |
| Crash counter preservation | C20 `kill -9` recovery drill verifying daily loss & cool-off timers | `100%` exact counter parity |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
C16 directly protects the solo operator's [Pillar 1 North Star](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) (`P(Drawdown >= 25%) < 0.1%`, active ops `<= 15 min/day`, weekend governance `<= 60 min/week`):
1. **Eliminating Emotional Revenge Drawdowns (`-₹1,50,000` to `-₹5,00,000` Cost Avoidance):** On a representative `₹25,00,000` Indian F&O account, one tilted afternoon raising a daily loss cap or removing a losing-streak pause destroys months of compounding. Server-enforced `is_loosening()` Anti-Tilt Lock makes mid-session limit relaxation physically impossible (`HTTP 409 ERR_ANTI_TILT_LOCKED`) while preserving instant limit tightening (`< 100 ms`) and C19 emergency kills.
2. **Mathematical Risk-of-Ruin Containment (`< 0.1%`):** Combining `min_free_cash_buffer_bps = 2000` (`>= 20%` unencumbered cash), hard daily (`-2.0%`), weekly (`-5.0%`), monthly (`-10.0%`), and trailing drawdown (`-8.0%`) locks with automated `drawdown_step_down` sizing (`-3% -> 0.75x`, `-5% -> 0.50x`, and Pillar 1 portfolio ladder `-5%..-10% -> 0.50x`, `-10%..-15% -> 0.25x`, `>= -15% -> Global HALT`) bounds tail ruin while `OrderIntent::{RiskReducing, EmergencyFlatten}` exemptions guarantee open risk is never trapped.
3. **Zero Wasted Research Compute & `<= 60 min/week` Governance:** Because `C09::Kernel::new()` requires `PolicySet` across Backtest, Optimization, Paper, and Live modes, [C04](C04_automated_strategy_discovery.md) and [C17](C17_autonomous_alpha_loop.md) discard spread-violating or over-leveraged candidates automatically. The operator reviews candidate rule edits once per weekend via `< 1,500 ms` [C08](C08_decision_ledger_post_exit_rl.md) historical dry-run diffs instead of babysitting intraday risk manually.

---

## 2. Requirements & Scope

### 2.1 Detailed Functional Requirements (`FR-C16-*`)
- **`FR-C16-01` — Five Declarative Constraint Domains:** Every `PolicyRule` governs five complete domains:
  1. **Capital & Allocation (`CapitalPolicy`):** Zero assumed live capital — static `deployable_capital_paise` is **removed** from live decisioning (live caps derive from C03's authoritative `LiveBrokerAccountState` fetched from `Dhan`, `Zerodha`, and `Fyers`; stale `> 30 s` fails closed with `BlockReason::StaleBrokerCapital`). `backtest_initial_capital_paise` applies **strictly to offline sims**, and `optional_max_deploy_cap_paise: Option<Paise>` sets an optional operator ceiling. Also governs per-broker cap, per-strategy cap, per-segment caps (`NSE_EQ`, `BSE_EQ`, `NFO`, `BFO`, `MCX`), mandatory unencumbered free-cash buffer (`bps`), single-order notional cap, and capital base calculation mode (`CompoundingLiveEquity`, `Fixed`, `HighWatermarkCapped`).
  1a. **Top-20 Ranked Conviction Ideas Per Segment-Locked Broker (`MAX_CANDIDATE_IDEAS_PER_BROKER = 20`, `RACE-26`, supersedes `ADR-C16-04`):** Each broker (`Dhan = 1` NFO/BFO, `Zerodha = 2` NSE/BSE Cash EQ, `Fyers = 3` MCX COM) scores its locked universe for pure intraday `MIS` ideas (`IntradayMisOrder`, `ARCH-14`) and passes at most the **Top 20** ranked by decreasing `conviction_bps = f(strategy_edge, ml_prob, live_regime_compatibility_C06, live_market_structure_alignment, post_budget2026_net_expectancy)` above strict floor **`min_conviction_bps = 7_500` (`75%`)**. Single-threaded C09 allocates sequentially in strict decreasing `conviction_bps` order respecting `08:45 IST` `premarket_broker_risk_plans` (`RACE-25`: `allocatable_margin`, `daily_max_loss` headroom, `per_trade_risk_budget`), pairwise correlation cap (`<= 0.65`), and unified rate-limit/OTR budgets (`broker_conviction_rankings`, `m0024`). High-conviction selectivity is preferred even at low trade count.
  2. **Risk, Loss & Cool-Off Mandates (`RiskLossPolicy`):** Per-trade max risk (minimum of rupee cap and `%` of live equity), daily/weekly/monthly realized-plus-MTM loss ceilings, max trailing drawdown from equity peak, consecutive-loss cool-off trigger count and duration (`seconds`, evaluated on C09's deterministic `Clock`), end-of-day (EOD) lockout after repeated cool-offs, overnight exposure cap, naked-short option notional cap, and optional drawdown step-down sizing ladder.
  3. **Trade & Market-Behavior Rules (`TradeBehaviorPolicy`):** Distinct `max_entries_per_day` (opening signals), `max_total_orders_per_day` (entries + scale-ins + modifications), `max_entries_per_hour`, `max_concurrent_positions`, allowed IST entry time windows (`[start_sec, end_sec)` half-open intervals), allowed segments, option permission flags (expiry-day naked short, non-expiry naked short, overnight short options), explicit instrument allowlist/blocklist and underlying blocklist, minimum top-5 [L5 orderbook depth](../GLOSSARY.md) quantity, and maximum L5 bid-ask spread in basis points (`bps`).
  4. **Autonomy & Approval Thresholds (`AutonomyPolicy`):** Execution mode (`ShadowOnly`, `PaperOnly`, `SemiAuto`, `Auto`), auto-execute maximum order notional (`Paise`; orders strictly greater than or equal to this cutoff queue in the Action Center), Action Center approval expiry TTL (`seconds`), and auto-pyramiding permission flag.
  5. **Research & Discovery Budgets (`ResearchBudgetPolicy`):** Daily trial budget for [C04](C04_automated_strategy_discovery.md)/[C17](C17_autonomous_alpha_loop.md), daily LLM spend ceiling (`Paise`), minimum out-of-sample Sharpe floor (`bps`), minimum completed trade count floor, and maximum acceptable candidate drawdown ceiling (`bps`).
- **`FR-C16-02` — Exact Mathematical `Strictest-Wins` Composition:** For every candidate order `(strategy_id, broker_id, segment, instrument_key)`, C16 computes the effective rule as the deterministic four-way intersection:
  $$P_{\text{eff}} = P_{\text{C03}} \cap P_{\text{Global}} \cap P_{\text{Broker}}(b) \cap P_{\text{Strategy}}(s)$$
  Every field uses one unambiguous mathematical operator:

| Field Category | Exact Fields | Intersection Operator (`a ⊗ b`) | Boundary Rule |
|---|---|---|---|
| **Upper Caps & Ceilings** | `optional_max_deploy_cap_paise` (live ceiling; `backtest_initial_capital_paise` offline-only), `max_candidate_ideas_per_broker` (`= 20`, superseding legacy `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`, `ADR-C16-05`), `max_broker_allocation_paise`, `max_strategy_allocation_paise`, `max_segment_allocation_paise[seg]`, `max_single_order_notional`, `max_risk_per_trade_paise`, `max_risk_per_trade_bps`, `max_daily_loss_paise`, `max_daily_loss_bps`, `max_weekly_loss_paise`, `max_monthly_loss_paise`, `max_trailing_drawdown_bps`, `consec_loss_cooloff_trigger`, `cooloff_eod_after_triggers`, `max_overnight_exposure_paise`, `max_naked_short_notional`, `max_entries_per_day`, `max_total_orders_per_day`, `max_entries_per_hour`, `max_concurrent_positions`, `max_l5_spread_bps`, `auto_execute_max_notional`, `action_center_approval_ttl_secs`, `max_daily_trials`, `max_daily_llm_spend_paise`, `max_candidate_dd_bps` | `min(a, b)` | Breached when live value `>= cap` (for counts/loss/DD) or projected post-order value `> cap` (for allocations/notional). |
| **Lower Floors & Buffers** | `min_free_cash_buffer_bps`, `consec_loss_cooloff_secs`, `min_l5_top5_qty`, `min_candidate_sharpe_bps`, `min_candidate_trades` | `max(a, b)` | Breached when live value `< floor` (strictly below minimum). |
| **Boolean Permissions** | `allow_naked_short_expiry_day`, `allow_naked_short_non_expiry`, `allow_overnight_short_options`, `allow_pyramiding_auto` | `a && b` (logical AND) | Denied unless every layer permits (`true`). |
| **Autonomy Rank** | `execution_mode` (`ShadowOnly=0 < PaperOnly=1 < SemiAuto=2 < Auto=3`) | `min_by_rank(a, b)` | Lower autonomy rank always dominates. |
| **Capital Base** | `capital_base_mode` (`CompoundingLiveEquity`, `Fixed`, `HighWatermarkCapped`) | `effective_base = min(cap_a, cap_b)` evaluated on live equity | Shrinking live equity always lowers effective sizing base when `CompoundingLiveEquity` is present in any layer. |
| **Allowlists** | `allowed_segments`, `instrument_allowlist` (`None` = universal set $U$) | Set intersection `A ∩ B` (`U ∩ B = B`) | Instrument must belong to resulting intersection; empty intersection blocks all openings. |
| **Time Windows** | `allowed_entry_windows_ist: Vec<[start_s, end_s)>` | Interval intersection $\bigcup_{i,j} [\max(s_i,s_j), \min(e_i,e_j))$ | Allowed iff `start_s <= ist_sec_of_day < end_s`. |
| **Blocklists** | `instrument_blocklist`, `underlying_blocklist` | Set union `A ∪ B` | Any match in union blocks opening immediately (overrides allowlist). |
| **Drawdown Ladder** | `drawdown_step_down: Vec<(dd_bps, mult_bps)>` | Point-wise `min(mult_a(dd), mult_b(dd))` | Evaluated step-down multiplier clamps order quantity down to nearest valid C10 lot multiple. |

- **`FR-C16-03` — `OrderIntent` Exemption Matrix (Never Trap Open Risk):** Every order entering C16 MUST carry an explicit `OrderIntent` enum computed from current broker position vs order side/quantity:

| Constraint Check | `Opening` (New Position) | `ScaleIn` (Pyramid Add) | `RiskReducing` (SL / TP / Partial Close) | `EmergencyFlatten` (C19) |
|---|---|---|---|---|
| Capital & Allocation Caps | Enforce (Clamp or Block) | Enforce (Clamp or Block) | **EXEMPT** | **EXEMPT** |
| Free Cash Buffer Floor | Enforce (Block) | Enforce (Block) | **EXEMPT** | **EXEMPT** |
| Daily / Weekly / Monthly Loss Lock | Enforce (Block) | Enforce (Block) | **EXEMPT** | **EXEMPT** |
| Trailing Drawdown & Step-Down | Enforce (Clamp or Block) | Enforce (Clamp or Block) | **EXEMPT** | **EXEMPT** |
| Consecutive-Loss Cool-Off Timer | Enforce (Block) | Enforce (Block) | **EXEMPT** | **EXEMPT** |
| `max_entries_per_day` / `per_hour` | Enforce (Block) | Enforce (`max_total_orders_per_day`) | **EXEMPT** | **EXEMPT** |
| `max_concurrent_positions` | Enforce (Block) | **EXEMPT** (same position) | **EXEMPT** | **EXEMPT** |
| Allowed Entry Time Windows (IST) | Enforce (Block) | Enforce (Block) | **EXEMPT** | **EXEMPT** |
| Segment / Instrument Allowlist & Blocklist | Enforce (Block) | Enforce (Block) | **EXEMPT** | **EXEMPT** |
| L5 Min Depth & Max Spread Gate | Enforce (Block) | Enforce (Block) | **EXEMPT** | **EXEMPT** |
| Autonomy Notional Cutoff (Action Center) | Enforce (`RequireApproval`) | Enforce (`RequireApproval` if `!allow_pyramiding_auto`) | **EXEMPT** (Auto-execute immediately) | **EXEMPT** (Auto-execute immediately) |
| Position Flip Guard (`qty <= abs(open_pos)`) | N/A | N/A | **ENFORCED** (Clamp to `abs(open_pos)`; excess re-evaluated as `Opening`) | **ENFORCED** (Clamp to live C01 `abs(net_qty)`) |

- **`FR-C16-04` — Hard Non-Override & Mandatory Kernel Binding:** `tf-kernel`'s `Kernel::new()` constructor strictly requires a validated `PolicySet` (C16) alongside `CertCache` (C18), `&WatchdogShmRegion` (C19), `Arc<RulesSnapshot>` (C10), and `SpanSnapshot` (C03). Inside C09's exact 10-stage `step()` pipeline (`C19 < 10 ns -> C10 -> C02(In) -> C04 -> C06 -> C05 -> C07 -> C16 < 5 µs -> C03 < 20 µs -> C18 < 200 ns -> C02(Out) -> C08`), C16 runs at Stage 8 (`< 5 µs`) immediately before C03 and C18. [C04](C04_automated_strategy_discovery.md), [C05](C05_strategy_ml_runtime_management.md), [C06](C06_market_regime_engine.md), and [C07](C07_position_management.md) hold only read-only references to `EffectivePolicy` and cannot mutate, weaken, or bypass any C16 rule.
- **`FR-C16-05` — Anti-Tilt Lock (`is_loosening` Comparator):** When `active.anti_tilt_enabled == true` and [C10](C10_bitemporal_market_rules_ledger.md) reports any exchange with live deployments in `PRE_OPEN`, `CONTINUOUS`, or `CLOSING` state, C16 executes deterministic field-by-field comparison `is_loosening(&active, &candidate) -> LooseningReport`. If ANY field loosens (including flipping `anti_tilt_enabled: true -> false`, deleting a stricter strategy/broker override, raising a cap, lowering a floor, widening a time window, enabling a boolean option flag, or removing a blocklist symbol), the API **rejects activation with HTTP `409 Conflict` (`ERR_C16_ANTI_TILT_ACTIVE`)**. Tightening edits activate immediately (`< 100 ms`). Loosening edits may optionally be saved as `SCHEDULED_NEXT_SESSION` to activate at the next C10 trading day `PRE_OPEN - 30m` pre-market check.
- **`FR-C16-06` — Policy Dry-Run Simulation (via C08):** Before saving any edit, the operator may run `POST /api/v1/policies/dry-run` against historical [C08](C08_decision_ledger_post_exit_rl.md) executed + skipped decisions over `[1..365]` trading days, receiving an exact diff report (`PolicyDryRunReport`) plus shadowed-rule warnings (e.g., strategy cap `₹10L` shadowed by global cap `₹5L`).
- **`FR-C16-07` — Crash-Safe Intraday Counter Persistence & Escalation:** Every realized fill, order attempt, and cool-off trigger updates counters inside C09 WAL (`PolicyCounterDelta`) and asynchronously mirrors to PostgreSQL `policy_runtime_state` and Valkey `tf:c16:counters:{trading_date}:{scope_key}`. Hard breaches of `max_daily_loss`, `max_weekly_loss`, `max_monthly_loss`, or `max_trailing_drawdown` emit `tf.risk.events` and optionally auto-trip [C19 Kill Switch](C19_failsafe_kill_switch.md) (`HALT_NEW_ENTRIES` by default, or `FLATTEN_ALL` if `hard_loss_triggers_flatten = true`).

### 2.2 Non-Functional Requirements & SLAs (`NFR-C16-*`)
| Metric | Exact Target | Enforcement & Measurement |
|---|---|---|
| Hot-path `Strictest-Wins` check latency | `< 5 µs` p99, `< 10 µs` p99.9 | Pre-computed per-`(Strategy, Broker, Segment)` effective table swapped atomically on `PolicyUpdated`; zero heap allocations on hot path |
| Policy tightening activation latency | `< 100 ms` p99 | Postgres commit -> NATS `tf.policy.updated` -> C09 SPSC `PolicyUpdated` event |
| Dry-run preview runtime (`30d` / `50,000` C08 rows) | `< 1,500 ms` p95 | Streamed read-only C08 scan in `api-gateway` worker pool |
| Anti-Tilt bypass paths | `0` | Server-side Rust enforcement + Postgres trigger rejecting `active` loosening during open session |
| Intraday counter durability | Zero loss across `kill -9` | Rebuilt bit-exactly from C09 checkpoint + WAL, cross-checked against `policy_runtime_state` |
| Backtest / discovery throughput overhead | `< 2%` CPU delta | Compiled pure Rust evaluator with cached `EffectivePolicy` |

### 2.3 Configuration Reference Table
| Config Key (`tf.c16.*`) | Type | Default | Unit | Valid `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `tf.c16.min_free_cash_buffer_bps` | `u16` | `2000` | bps (`100 = 1%`) | `[500..9000]` | Blocks `Opening`/`ScaleIn` if `projected_free_cash_bps < value`; exact equality is allowed |
| `tf.c16.max_risk_per_trade_bps` | `u16` | `100` | bps of equity | `[10..1000]` | Clamps qty down to lot multiple so `risk_paise <= equity * value / 10_000`; blocks if `< 1` lot |
| `tf.c16.max_daily_loss_bps` | `u16` | `200` | bps of equity | `[25..2000]` | Trips `DailyLocked` when `daily_net_loss_paise >= threshold`; triggers C19 if breach occurs |
| `tf.c16.max_weekly_loss_bps` | `u16` | `500` | bps of equity | `[50..3500]` | Trips `WeeklyLocked` when rolling Mon–Fri loss `>= threshold`; resets Monday `00:00 IST` |
| `tf.c16.max_monthly_loss_bps` | `u16` | `1000` | bps of equity | `[100..5000]` | Trips `MonthlyLocked` when calendar-month loss `>= threshold`; resets 1st of month `00:00 IST` |
| `tf.c16.max_trailing_drawdown_bps` | `u16` | `800` | bps from peak | `[100..5000]` | Trips `DrawdownLocked` + C19 `HALT_NEW_ENTRIES` when `(peak - equity) * 10_000 / peak >= value` |
| `c16.max_single_trade_margin_pct` | `f64` | `0.35` | fraction (`35%`) | `[0.05..0.80]` | Consumed by [C22](C22_autonomous_instrument_screener.md) hard disqualifier (`FR-C22-01`) and enforced by `ARCH-13`: disqualifies any symbol whose 1-lot SPAN+ELM margin exceeds `value * live_or_backtest_capital` (`LiveBrokerAccountState` capped by `optional_max_deploy_cap_paise` in Live; `backtest_initial_capital_paise` in offline sim) |
| `tf.c16.max_candidate_ideas_per_broker` | `u8` | `20` | ideas/broker | `[1..20]` | Supersedes `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` (`ADR-C16-05` replaces `ADR-C16-04`): caps per-broker ranked Top-20 intraday `MIS` candidates evaluated sequentially by C09 (`RACE-26`) |
| `tf.c16.min_conviction_bps` | `u16` | `7500` | bps (`75%`) | `[7000..9500]` | Strict high-conviction selectivity floor (`75%` default): candidates below floor log `SKIPPED_LOW_CONVICTION` even if `allocatable_margin` is idle |
| `tf.c16.max_pairwise_corr_bps` | `u16` | `6500` | bps (`0.65`) | `[3000..9000]` | Blocks correlated Top-20 additions exceeding pairwise `<= 0.65` rolling intraday return correlation (`SKIPPED_CORRELATION_CAP`) |
| `tf.c16.consec_loss_cooloff_trigger` | `u8` | `3` | consecutive stops | `[1..20]` | Trips `CoolOffPaused` when `consec_losses == value`; resets to `0` on any net-profitable trade (`pnl > 0`) |
| `tf.c16.consec_loss_cooloff_secs` | `u32` | `7200` | seconds | `[300..86400]` | Blocks openings while `clock.now_ns() < cooloff_until_ns`; unblocks at `>= cooloff_until_ns` |
| `tf.c16.cooloff_eod_after_triggers` | `u8` | `2` | triggers/day | `[1..5]` | Upgrades cool-off to `DailyLocked` (until next C10 session) when daily trigger count `>= value` |
| `tf.c16.max_entries_per_day` | `u16` | `15` | opening trades | `[1..500]` | Blocks new `Opening` when `entries_today >= value`; `RiskReducing` remains exempt |
| `tf.c16.max_total_orders_per_day` | `u16` | `60` | non-exit orders | `[1..2000]` | Blocks `Opening`/`ScaleIn` when `orders_today >= value`; prevents runaway pyramid loops |
| `tf.c16.max_entries_per_hour` | `u16` | `5` | rolling 60m count | `[1..100]` | Rolling 3,600-second ring window on C09 `Clock`; blocks when count `>= value` |
| `tf.c16.max_concurrent_positions` | `u16` | `8` | open positions | `[1..100]` | Blocks new `Opening` on an instrument with zero current position when `open_positions >= value` |
| `tf.c16.min_l5_top5_qty` | `u32` | `500` | units/shares | `[1..1000000]` | Blocks `Opening`/`ScaleIn` if sum of opposing 5 book levels `< value` |
| `tf.c16.max_l5_spread_bps` | `u16` | `25` | bps of mid | `[1..500]` | Blocks `Opening`/`ScaleIn` if `(ask0 - bid0) * 10_000 / mid > value` (`ask0 == 0` or `bid0 == 0` always blocks) |
| `tf.c16.sebi_otr_warn_ratio` | `u16` | `28` | orders/trade | `[10..34]` | Emits C12 `P1` `C02_SEBI_OTR_WARN` when rolling SEBI Order-to-Trade Ratio `>= value` (`oms_otr_and_slippage_guards`, `m0023`) |
| `tf.c16.sebi_otr_hard_max_ratio` | `u16` | `35` | orders/trade | `[15..35]` | Hard SEBI `OTR 35:1` ceiling: blocks non-essential `Opening`/`ScaleIn`/cancel-replace churn and fires C12 `P0` `C02_SEBI_OTR_BRAKE` (`RiskReducing` exempt) |
| `tf.c16.mpp_collar_bps` | `u16` | `50` | bps of LTP | `[10..200]` | Market Price Protection (`MPP`) collar bounds converting market intents to marketable limits inside `±value bps` (`0` unprotected market orders) |
| `tf.c16.realized_slippage_circuit_bps` | `u16` | `25` | bps | `[5..100]` | Rolling realized slippage circuit breaker ceiling; tripping pauses `Opening`/`ScaleIn` on affected broker/symbol and logs `oms_execution_incident_log` + C12 `P1` |
| `tf.c16.auto_execute_max_notional_paise` | `i64` | `20000000` | `Paise` (`₹2,00,000`) | `[0..10000000000]` | Orders with `notional >= value` return `RequireApproval`; `0` forces all openings to Action Center |
| `tf.c16.action_center_approval_ttl_secs` | `u32` | `60` | seconds | `[10..600]` | Queued `SemiAuto` intent auto-expires as `Skipped(ApprovalExpired)` if unapproved after `value` seconds |
| `tf.c16.anti_tilt_enabled` | `bool` | `true` | boolean | `{false, true}` | When `true`, rejects loosening edits while any active C10 exchange session is open |
| `tf.c16.hard_loss_triggers_flatten` | `bool` | `false` | boolean | `{false, true}` | `false` trips C19 `HALT_NEW_ENTRIES` on hard daily/DD breach; `true` escalates to C19 `FLATTEN_ALL` |
| `tf.c16.dry_run_default_lookback_days` | `u16` | `30` | trading days | `[1..365]` | Default lookback window for C08 policy simulation preview |

---

## 3. Out of Scope

### 3.1 Explicit Component Boundary Matrix
| Excluded Responsibility | Reason Excluded from C16 | Owning Component |
|---|---|---|
| Exchange SPAN margin, Exposure margin, 50:50 collateral math, MWPL F&O ban list, statutory brokerage/STT fees | Exchange/broker regulatory mechanics (feed into C16 as the `P_C03` baseline input) | [C03 Indian RMS & SPAN](C03_indian_rms_span_charges.md) |
| Bi-temporal exchange holiday calendar, exact market open/close hours, lot sizes, freeze quantities | Historical and live exchange calendar truth queried by C16 | [C10 Bi-Temporal Market Rules](C10_bitemporal_market_rules_ledger.md) |
| Cryptographic `(Strategy x Broker)` promotion permits, decay probation, retirement | Human-signed deployment governance layer separate from personal risk ceilings | [C18 Lifecycle & Broker Approval Gates](C18_lifecycle_broker_approval_gates.md) |
| `< 10 ns` emergency kill switch, dead-man's watchdog, hedge-safe `FLATTEN_ALL` execution | Emergency safety circuit that C16 hard loss breaches may trigger | [C19 Fail-Safe Kill Switch](C19_failsafe_kill_switch.md) |
| Order state machine, freeze-qty order slicing, STP self-trade prevention, L5 matching | Execution mechanics after C16 approves or clamps quantity | [C02 OMS & L5 Simulator](C02_oms_l5_simulator.md) |
| Storing pre/post-trade decision snapshots & computing counterfactual PnL | Historical ledger queried read-only by C16 dry-run preview | [C08 Decision Ledger & RL](C08_decision_ledger_post_exit_rl.md) |
| Multi-channel Telegram/PWA/Email alert delivery for policy breaches | Alert routing and formatting after C16 emits `tf.risk.events` | [C12 Notification & Alerting Engine](C12_notification_alerting_engine.md) |

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Precondition | Verification Timing | Exact Check Mechanism | Fail-Closed Fallback if Violated |
|---|---|---|---|---|
| `PRE-C16-01` | Valid, schema-compliant active `PolicySet` exists before C09 processes any tick | Startup (`trading-engine` & `research-worker`) | Load latest `status = 'ACTIVE'` row from `user_policies`, verify BLAKE3 `policy_hash`, run `PolicySet::validate()` (checks `max_daily_loss <= max_weekly_loss <= max_monthly_loss`, `max_candidate_ideas_per_broker == 20` [`ADR-C16-05`], sorted non-overlapping time windows, valid `[min..max]` ranges; live capital comes strictly from C03 `LiveBrokerAccountState` bounded by `optional_max_deploy_cap_paise`) | Refuse to arm `trading-engine` (boot in C19 `KILLED_FAIL_CLOSED` + C12 P0 alert); abort backtest with typed error |
| `PRE-C16-02` | Cool-off and hourly-entry timers use deterministic C09 `Clock` (never wall clock directly) | Compile time (`arch-tests` `syn` AST check) | `arch-tests` forbids `std::time::SystemTime`, `std::time::Instant`, and `chrono::Utc::now()` inside `crates/tf-constraints` | CI build fails immediately; PR blocked from merge |
| `PRE-C16-03` | C10 exchange session state is reachable before allowing any loosening policy edit | Runtime (on every `PUT /api/v1/policies/activate`) | Query C10 `session_state_all_exchanges(now_ns)` with `250 ms` deadline | Assume market is **OPEN** (fail-closed Anti-Tilt): block loosening edits until C10 responds cleanly |
| `PRE-C16-04` | Intraday runtime counters match WAL replay after restart | Startup recovery (`trading-engine`) | Replay C09 WAL from last checkpoint; compare resulting `PolicyRuntimeCounters` against Postgres `policy_runtime_state` | Take the **stricter** (`max` of loss/counts/cooloff_until) value per counter, log C12 P1 warning, and persist reconciled snapshot |
| `PRE-C16-05` | Quantity clamping respects C10 contract lot size | Runtime (`evaluate_order_intent`) | Query `lot_size = c10.lot_size(instrument_key, now_ns)`; floor clamped quantity via `(clamped_qty / lot_size) * lot_size` | If floored quantity equals `0`, upgrade decision from `ClampQty` to `Block(BelowMinLotAfterClamp)` |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All five constraint domains, the exact mathematical `Strictest-Wins` intersection over `(C03, Global, Broker, Strategy)`, **`SEBI OTR 35:1` hard bound (`>= 28:1` warn), `MPP` collar bps bounds, and realized slippage circuit breaker bounds** (`oms_otr_and_slippage_guards`, `m0023`), `OrderIntent` risk-reducing exemptions, field-by-field Anti-Tilt `is_loosening` enforcement, C08 dry-run simulation diffing, crash-safe intraday counter persistence, and C09 kernel integration are **100% specified in v1 with zero open design questions**.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **LLM Bypass of Validator / Anti-Tilt Gates:** Permanently prohibited. `POST /api/v1/policies/dry-run` accepts any candidate `PolicySet` JSON strictly through the identical validator, dry-run diff, and Anti-Tilt lock.
- **Extensible Governance & Regime Fields (Included in v1 Schema):** `policy_change_log.approvals_json` (array structure, cardinality `1` solo operator) and `RiskLossPolicy.regime_multipliers: BTreeMap<RegimeId, u16>` (defaulting to `10_000` bps = `1.0x`) ship directly in v1 with zero schema break.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates & Module Layout
```text
crates/tf-constraints/
├── Cargo.toml                  # Zero network/FS/tokio deps; pure Rust + serde + blake3
└── src/
    ├── lib.rs                  # Public exports & PolicyEngine facade
    ├── schema.rs               # PolicySet, PolicyRule, 5 domain structs, JSON schema version
    ├── validate.rs             # Cross-field sanity checks & shadowed-rule warning detector
    ├── intersect.rs            # Pure Strictest-Wins 4-layer compiler -> EffectivePolicyTable
    ├── evaluator.rs            # <5us zero-alloc evaluate_order_intent() & OrderIntent exemptions
    ├── anti_tilt.rs            # Exact field-by-field is_loosening(old, new) -> LooseningReport
    ├── runtime_state.rs        # Intraday counters, rolling 1h ring buffer, cool-off FSM
    └── dry_run.rs              # Pure C08 decision replay comparator -> PolicyDryRunReport
```
- **Hot-Path Embedding:** `services/trading-engine` embeds `tf-constraints` directly inside `tf-kernel` ([C09](C09_unified_deterministic_kernel.md)).
- **Control-Plane API:** `services/api-gateway` hosts policy CRUD, Anti-Tilt validation, C08 dry-run simulation, and `app-audit` persistence, publishing `tf.policy.updated` over NATS JetStream.

### 6.2 Exact Rust Structs, Enums & Traits
```rust
use std::collections::{BTreeMap, BTreeSet};
use tf_core::{BrokerId, InstrumentId, InstrumentKey, OrderIntent, Paise, Price, Segment, StrategyId};

// Canonical shared enum from tf-core (identical across C02, C03, C09, C16, C18, C19):
// pub enum OrderIntent { Opening = 0, ScaleIn = 1, RiskReducing = 2, EmergencyFlatten = 3 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum AutonomyMode { ShadowOnly = 0, PaperOnly = 1, SemiAuto = 2, Auto = 3 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum CapitalBaseMode { CompoundingLiveEquity = 0, Fixed = 1, HighWatermarkCapped = 2 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct TimeWindowIst {
    pub start_sec_ist: u32, // inclusive, 0..=86_399 (e.g., 09:20:00 = 33_600)
    pub end_sec_ist: u32,   // exclusive, 1..=86_400 (e.g., 14:45:00 = 53_100)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DrawdownTier {
    pub drawdown_bps: u16,      // trigger when rolling DD >= drawdown_bps
    pub size_multiplier_bps: u16, // e.g., 7_500 = 0.75x, 5_000 = 0.50x
}

pub const MAX_CANDIDATE_IDEAS_PER_BROKER: u8 = 20; // Supersedes legacy MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1 (ADR-C16-05)
pub const DEFAULT_MIN_CONVICTION_BPS: u16 = 7_500; // 75% strict high-conviction selectivity floor
pub const DEFAULT_MAX_PAIRWISE_CORR_BPS: u16 = 6_500; // <= 0.65 pairwise correlation cap

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CapitalPolicy {
    pub backtest_initial_capital_paise: Paise,           // Offline backtest/sim ONLY; ignored in Live
    pub optional_max_deploy_cap_paise: Option<Paise>,    // Optional hard ceiling over LiveBrokerAccountState
    pub max_candidate_ideas_per_broker: u8,              // Locked <= 20 (Top-20 Ranked Conviction Allocator, RACE-26)
    pub min_conviction_bps: u16,                         // Default 7_500 (75% selectivity floor)
    pub max_pairwise_corr_bps: u16,                      // Default 6_500 (<= 0.65)
    pub max_broker_allocation_paise: Paise,
    pub max_strategy_allocation_paise: Paise,
    pub max_segment_allocation_paise: BTreeMap<Segment, Paise>,
    pub min_free_cash_buffer_bps: u16,
    pub capital_base_mode: CapitalBaseMode,
    pub max_single_order_notional: Paise,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RiskLossPolicy {
    pub max_risk_per_trade_paise: Paise,
    pub max_risk_per_trade_bps: u16,
    pub max_daily_loss_paise: Paise,
    pub max_daily_loss_bps: u16,
    pub max_weekly_loss_paise: Paise,
    pub max_monthly_loss_paise: Paise,
    pub max_trailing_drawdown_bps: u16,
    pub consec_loss_cooloff_trigger: u8,
    pub consec_loss_cooloff_secs: u32,
    pub cooloff_eod_after_triggers: u8,
    pub max_overnight_exposure_paise: Paise,
    pub max_naked_short_notional: Paise,
    pub hard_loss_triggers_flatten: bool,
    pub drawdown_step_down: Vec<DrawdownTier>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TradeBehaviorPolicy {
    pub max_entries_per_day: u16,
    pub max_total_orders_per_day: u16,
    pub max_entries_per_hour: u16,
    pub max_concurrent_positions: u16,
    pub allowed_entry_windows_ist: Vec<TimeWindowIst>,
    pub allowed_segments: BTreeSet<Segment>,
    pub allow_naked_short_expiry_day: bool,
    pub allow_naked_short_non_expiry: bool,
    pub allow_overnight_short_options: bool,
    pub instrument_allowlist: Option<BTreeSet<InstrumentId>>, // None = all allowed
    pub instrument_blocklist: BTreeSet<InstrumentId>,
    pub underlying_blocklist: BTreeSet<String>,
    pub min_l5_top5_qty: u32,
    pub max_l5_spread_bps: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AutonomyPolicy {
    pub execution_mode: AutonomyMode,
    pub auto_execute_max_notional: Paise,
    pub action_center_approval_ttl_secs: u32,
    pub allow_pyramiding_auto: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ResearchBudgetPolicy {
    pub max_daily_trials: u32,
    pub max_daily_llm_spend_paise: Paise,
    pub min_candidate_sharpe_bps: i32,
    pub min_candidate_trades: u32,
    pub max_candidate_dd_bps: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PolicyRule {
    pub capital: CapitalPolicy,
    pub risk: RiskLossPolicy,
    pub behavior: TradeBehaviorPolicy,
    pub autonomy: AutonomyPolicy,
    pub research: ResearchBudgetPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PolicySet {
    pub schema_version: u16, // 1
    pub version: u64,
    pub anti_tilt_enabled: bool,
    pub global: PolicyRule,
    pub by_broker: BTreeMap<BrokerId, PolicyRule>,
    pub by_strategy: BTreeMap<StrategyId, PolicyRule>,
    pub policy_hash: [u8; 32], // BLAKE3 over canonical serialized fields
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstraintDecision {
    Allow,
    ClampQty { clamped_qty: u32, reason: ClampReason },
    RequireApproval { ttl_secs: u32, notional: Paise },
    Block { reason: BlockReason, trip_kill_mode: Option<u8> },
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LooseningViolation {
    pub scope: String,        // "global" | "broker:2" | "strategy:<uuid>"
    pub field_path: String,   // e.g., "risk.max_daily_loss_paise"
    pub old_value: String,
    pub new_value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LooseningReport {
    pub is_loosening: bool,
    pub violations: Vec<LooseningViolation>,
}

/// Pure comparator powering Anti-Tilt Lock. Deterministic, side-effect free.
pub fn is_loosening(old: &PolicySet, new: &PolicySet) -> LooseningReport { /* ... */ }
```

#### Canonical JSON Schema Snapshot (`PolicySet` v1)
```json
{
  "schema_version": 1, "version": 14, "anti_tilt_enabled": true,
  "global": {
    "capital": { "backtest_initial_capital_paise": 250000000, "optional_max_deploy_cap_paise": null, "max_candidate_ideas_per_broker": 20, "max_broker_allocation_paise": 150000000, "max_strategy_allocation_paise": 75000000, "max_segment_allocation_paise": { "NFO": 150000000, "NSE_EQ": 100000000 }, "min_free_cash_buffer_bps": 2000, "capital_base_mode": "CompoundingLiveEquity", "max_single_order_notional": 50000000 },
    "risk": { "max_risk_per_trade_paise": 2500000, "max_risk_per_trade_bps": 100, "max_daily_loss_paise": 5000000, "max_daily_loss_bps": 200, "max_weekly_loss_paise": 12500000, "max_monthly_loss_paise": 25000000, "max_trailing_drawdown_bps": 800, "consec_loss_cooloff_trigger": 3, "consec_loss_cooloff_secs": 7200, "cooloff_eod_after_triggers": 2, "max_overnight_exposure_paise": 50000000, "max_naked_short_notional": 0, "hard_loss_triggers_flatten": false, "drawdown_step_down": [{ "drawdown_bps": 300, "size_multiplier_bps": 7500 }, { "drawdown_bps": 500, "size_multiplier_bps": 5000 }] },
    "behavior": { "max_entries_per_day": 15, "max_total_orders_per_day": 60, "max_entries_per_hour": 5, "max_concurrent_positions": 8, "allowed_entry_windows_ist": [{ "start_sec_ist": 33600, "end_sec_ist": 53100 }], "allowed_segments": ["NSE_EQ", "NFO"], "allow_naked_short_expiry_day": false, "allow_naked_short_non_expiry": false, "allow_overnight_short_options": false, "instrument_allowlist": null, "instrument_blocklist": [], "underlying_blocklist": ["IDEA", "YESBANK"], "min_l5_top5_qty": 500, "max_l5_spread_bps": 25 },
    "autonomy": { "execution_mode": "Auto", "auto_execute_max_notional": 20000000, "action_center_approval_ttl_secs": 60, "allow_pyramiding_auto": true },
    "research": { "max_daily_trials": 25000, "max_daily_llm_spend_paise": 50000, "min_candidate_sharpe_bps": 15000, "min_candidate_trades": 100, "max_candidate_dd_bps": 1500 }
  },
  "by_broker": {}, "by_strategy": {}
}
```

### 6.3 Exact PostgreSQL 17 DDL, Valkey Keys, NATS Subjects & OpenBao Paths
```sql
CREATE TABLE user_policies (
    version            BIGINT PRIMARY KEY,
    schema_version     SMALLINT NOT NULL CHECK (schema_version = 1),
    status             TEXT NOT NULL CHECK (status IN ('ACTIVE','SUPERSEDED','SCHEDULED_NEXT_SESSION','DRAFT')),
    anti_tilt_enabled  BOOLEAN NOT NULL,
    policy_json        JSONB NOT NULL,
    policy_hash        BYTEA NOT NULL CHECK (octet_length(policy_hash) = 32),
    effective_from_ns  BIGINT NOT NULL,
    created_by         TEXT NOT NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX uq_user_policies_single_active ON user_policies ((1)) WHERE status = 'ACTIVE';

CREATE TABLE policy_change_log (
    change_id          UUID PRIMARY KEY,
    from_version       BIGINT REFERENCES user_policies(version),
    to_version         BIGINT NOT NULL REFERENCES user_policies(version),
    is_loosening       BOOLEAN NOT NULL,
    violations_json    JSONB NOT NULL DEFAULT '[]'::jsonb,
    diff_json          JSONB NOT NULL,
    dry_run_report_id  UUID,
    reason             TEXT NOT NULL CHECK (length(trim(reason)) >= 8),
    market_open_at_req BOOLEAN NOT NULL,
    outcome            TEXT NOT NULL CHECK (outcome IN ('APPLIED_IMMEDIATE','SCHEDULED','REJECTED_ANTI_TILT')),
    approved_by        TEXT NOT NULL,
    totp_verified      BOOLEAN NOT NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE policy_runtime_state (
    trading_date       DATE NOT NULL,
    scope_type         TEXT NOT NULL CHECK (scope_type IN ('GLOBAL','BROKER','STRATEGY')),
    scope_id           TEXT NOT NULL,
    realized_loss_paise BIGINT NOT NULL DEFAULT 0,
    mtm_loss_paise     BIGINT NOT NULL DEFAULT 0,
    weekly_loss_paise  BIGINT NOT NULL DEFAULT 0,
    monthly_loss_paise BIGINT NOT NULL DEFAULT 0,
    peak_equity_paise  BIGINT NOT NULL DEFAULT 0,
    entries_today      INTEGER NOT NULL DEFAULT 0,
    total_orders_today INTEGER NOT NULL DEFAULT 0,
    consec_losses      SMALLINT NOT NULL DEFAULT 0,
    cooloff_triggers   SMALLINT NOT NULL DEFAULT 0,
    cooloff_until_ns   BIGINT NOT NULL DEFAULT 0,
    locked_until_eod   BOOLEAN NOT NULL DEFAULT FALSE,
    last_wal_seq_id    BIGINT NOT NULL,
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (trading_date, scope_type, scope_id)
);
```
- **Valkey Keys (`tf:c16:*`):**
  - `tf:c16:policy:active` -> serialized active `PolicySet` bytes + `policy_hash` (no TTL; overwritten atomically on activation).
  - `tf:c16:counters:{YYYYMMDD}:{scope_type}:{scope_id}` -> hash of intraday counters mirrored from C09 (`EXPIRE 604800` = 7d).
- **NATS JetStream Subjects (`tf.*`):**
  - `tf.policy.updated` -> published on every active `PolicySet` swap (`{version, policy_hash, effective_from_ns, is_tightening}`).
  - `tf.risk.events` -> published on every cool-off trigger, daily/weekly/monthly/DD lock, or clamp/block event.
  - `tf.alerts.emit.{p0|p1|p2}` -> sent to [C12](C12_notification_alerting_engine.md) on Anti-Tilt rejection, cool-off pause, or hard loss breach.
- **OpenBao Paths:** None owned directly by C16; operator TOTP verification delegates to `app-auth` (`transit/keys/app-auth-totp`).

### 6.4 Exact Internal & OpenAPI 3.1 Interfaces
| Interface | Method & Path / Signature | Request / Response Contract |
|---|---|---|
| Active Policy Read | `GET /api/v1/policies/active` | Returns active `PolicySet`, compiled `EffectivePolicy` summary, and any `SCHEDULED_NEXT_SESSION` pending version |
| Dry-Run Preview | `POST /api/v1/policies/dry-run` | Body: `{candidate: PolicySet, lookback_days: u16}`; Returns `PolicyDryRunReport` + `LooseningReport` + `shadowed_warnings` |
| Activate Policy | `PUT /api/v1/policies/activate` | Body: `{candidate: PolicySet, reason: String, totp_code: String, schedule_if_anti_tilt: bool}`; `200 OK` (applied), `202 Accepted` (scheduled next session), or `409 Conflict` (`ERR_C16_ANTI_TILT_ACTIVE`). *Plain-English UI prompt:* **"6-Digit Phone Code (Authenticator App)"** (offline 30s rolling code via Apple Passwords / Google Authenticator / 1Password / Authy; **never** SMS OTP, **never** required to tighten limits or trip Emergency Stop, required only when loosening limits). |
| Live Counter Read | `GET /api/v1/policies/runtime-state` | Returns real-time daily/weekly/monthly loss, trade counts, active cool-off countdowns, and active drawdown step-down multiplier |
| C09 Pure Evaluator | `PolicyEngine::evaluate(&self, ctx: &OrderEvalCtx, state: &PolicyRuntimeState, now_ns: i64) -> ConstraintDecision` | Pure `< 5 µs` hot-path check called inside `tf-kernel::step()` |

#### Exact `PolicyDryRunReport` Output Schema
```json
{
  "dry_run_id": "01941234-abcd-7000-8000-000000000016", "baseline_version": 14, "candidate_version": 15, "lookback_days": 30,
  "executed_trades_analyzed": 184, "skipped_signals_analyzed": 412,
  "trades_newly_blocked": 22, "trades_newly_clamped": 9, "trades_newly_queued_approval": 5, "skipped_signals_newly_allowed": 0,
  "projected_net_pnl_delta_paise": 485000, "projected_max_dd_delta_bps": -140, "projected_sharpe_delta_bps": 2100,
  "loosening_report": { "is_loosening": false, "violations": [] },
  "shadowed_warnings": [{ "scope": "strategy:strat-nifty-ironfly", "field_path": "capital.max_strategy_allocation_paise", "declared_value": 100000000, "effective_value": 75000000, "shadowed_by": "global" }],
  "top_impacted_decisions": [{ "decision_id": "01940001-0000-7000-8000-000000001022", "instrument": "NFO:NIFTY:OPT:20261231:245000000:CE", "old_outcome": "EXECUTED", "new_outcome": "BLOCKED:MAX_L5_SPREAD_EXCEEDED", "realized_pnl_paise": -142500 }]
}
```

### 6.5 Cross-Cluster Integration & Handshake Matrix

| Peer Component | Direction | Exact Contract / Subject / Interface | Payload & Key Invariants | Latency Budget | Failure Propagation |
|---|---|---|---|---|---|
| **[C09 Kernel](C09_unified_deterministic_kernel.md)** | Host Loop (Stage 8) | Required `Kernel::new(PolicySet)`; NATS `tf.policy.updated` -> `CertPolicyUpdate` (prio `3`) | Zero-alloc `EffectivePolicyTable`; WAL-persisted `PolicyRuntimeState` counters; `arch-tests` bans wall clock | **`< 5 µs`** (p99, `0` alloc) | Invalid/missing `PolicySet` boots C09 fail-closed (`HaltedKilled`); Postgres outage leaves in-memory table active while rejecting API edits (`503`) |
| **[C03 RMS & SPAN](C03_indian_rms_span_charges.md)** | Upstream & Downstream (Stage 8 -> 9) | Imports `RmsBaselinePolicy` (`P_C03`) into `Strictest-Wins`; passes `Allow`/`ClampQty` intents to C03 | `P_eff = P_C03 ∩ P_Global ∩ P_Broker ∩ P_Strategy`; Anti-Tilt also guards `rms_limit_profiles` loosening | `< 20 µs` (C03 stage) | C16 `Block` short-circuits before heavy SPAN calc; `ClampQty` enforces C10 lot alignment |
| **[C18 Approval Gates](C18_lifecycle_broker_approval_gates.md)** | Downstream (Stage 8 -> 10a) | Intersects `P_eff` capital/lot ceilings with `PromotionCert` caps & supplies `C_global` for zero-overlap migration | `used(Old) + allowed(New) <= C_global`; C16 drawdown breach triggers C18 `DRAIN_ONLY` | **`< 200 ns`** (C18 stage) | Effective runtime cap equals `min(C16 cap, C18 cert cap)` |
| **[C02 OMS & L5 Sim](C02_oms_l5_simulator.md)** | Downstream (Stage 8 -> 10b) | `ConstraintDecision::{Allow, ClampQty, RequireApproval, Block}` | `RequireApproval` routes to C02 `PendingApproval` Action Center queue (`ttl_secs`) | `< 5 µs` (C02 FSM) | Expired approval transitions to `Expired` & logs C08 skipped signal |
| **[C19 Kill Switch](C19_failsafe_kill_switch.md)** | Downstream | Hard breach of daily/weekly/monthly loss or trailing DD | Trips C19 `HALT_NEW_ENTRIES` (`FLATTEN_ALL` if `hard_loss_triggers_flatten = true`) + `tf.risk.events` | `< 10 ns` latch / `< 50 ms` trip | Non-bypassable fail-closed halt; `RiskReducing` & `EmergencyFlatten` always exempt from entry throttles |
| **[C10 Market Rules](C10_bitemporal_market_rules_ledger.md)** | Upstream | `session_state_all_exchanges(now_ns)` + `lot_size` + `is_expiry_day` | Drives scoped Anti-Tilt lock (fail-closed `OPEN` if C10 unreachable within `250 ms`) and lot-floor clamp | `< 100 ns` kernel / `< 250 ms` API | C10 unreachable on API activation assumes market `OPEN` and blocks loosening (`409`) |
| **[C08 Decision Ledger](C08_decision_ledger_post_exit_rl.md)** | Bidirectional | Read-only scan for `POST /api/v1/policies/dry-run`; receives C16 `Block`/`ClampQty` records | Exact `Paise` PnL/DD diff preview (`30 d` / `50k` rows `< 1_500 ms`); unbiased skipped-signal ledger | `< 1 µs` SPSC emit / `< 1.5 s` dry-run | Dry-run failure never affects live C09 evaluation |
| **[C12 Alerts](C12_notification_alerting_engine.md) & OpenBao** | Downstream / Auth | NATS `tf.alerts.emit.{p0\|p1\|p2}`; `app-auth` TOTP via `transit/keys/app-auth-totp` | TOTP verified on policy activation; P1/P0 alerts on Anti-Tilt reject, cool-off, or hard loss lock | `< 100 ms` propagation | Invalid TOTP rejects policy activation (`401`); C12 alert failure never blocks hot-path enforcement |
| **[C22 Instrument Screener](C22_autonomous_instrument_screener.md)** | Downstream (Disqualifier) | Exports `c16.max_single_trade_margin_pct` (default `0.35`) checked by `FR-C22-01` & `ARCH-13` | Disqualifies symbols where 1-lot SPAN+ELM margin `> 0.35 * live_or_backtest_capital` (`LiveBrokerAccountState` in Live; `backtest_initial_capital_paise` offline) prior to Tier A/B admission | Off-hot-path batch check | Missing policy blocks screener run fail-closed; tightening immediately disqualifies over-margined candidates on next sweep |

- **Cluster 2B End-to-End Hot-Path Latency Budget Sum:** `C19 (< 10 ns) + C09 pure kernel core incl. C02 (< 10 µs) + C16 (< 5 µs) + C03 (< 20 µs) + C18 (< 200 ns) + C08 SPSC (< 1 µs)` = **`< 36.21 µs`** deterministic signal-to-dispatch budget.

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

- **Phase Beads & Ledger:** Tracked by [P2 — C02 OMS, C03 RMS & C16 Policy (`tf-p2-f3`)](../implementation_plan/phase2/P2_f2_f3_c03_rms_and_c16_policy.md) and the [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md).

#### Exact Workspace File Tree & Crate Boundaries
```text
crates/tf-constraints/                    # [TF 09/21] 100% #![forbid(unsafe_code)], zero I/O, BTreeMap-only
├── Cargo.toml                            # [lints] workspace = true; deps: tf-core, tf-rules, blake3, serde, thiserror
├── src/
│   ├── lib.rs                            # PolicyEngine facade & EffectivePolicyTable atomic handle
│   ├── schema.rs                         # PolicySet v1, 5 domains (Capital/Risk/Behavior/Autonomy/Research)
│   ├── validate.rs                       # Cross-field bounds validator & ShadowedRuleWarning detector
│   ├── intersect.rs                      # Pure Strictest-Wins 4-layer compiler (P_C03 ∩ P_Global ∩ P_Broker ∩ P_Strategy)
│   ├── evaluator.rs                      # <5us zero-alloc evaluate_order_intent() + OrderIntent flip guard
│   ├── anti_tilt.rs                      # Pure field-by-field is_loosening(old, new) -> LooseningReport
│   ├── runtime_state.rs                  # Intraday counters, 3_600s rolling entry ring, cool-off FSM
│   └── dry_run.rs                        # Pure C08 decision stream comparator -> PolicyDryRunReport
├── benches/c16_hot_path.rs               # criterion 0.8: c16_strictest_wins (<5us) & c16_dry_run_50k (<1500ms)
└── tests/strictest_wins_proptest.rs      # proptest 1.6 (10k 4-tuples + 5k is_loosening pairs + flip-guard)

services/api-gateway/src/routes/policies.rs  # Axum 0.8 + utoipa 6.0 routes (GET active, POST dry-run, PUT activate, GET runtime-state)
crates/app-migrations/src/m0012_tf_c03_rms_and_c16_constraints.rs  # Reversible SeaORM 2.0 migration (user_policies, policy_change_log, policy_runtime_state)
```

#### Pinned OSS Crates & `rust-app-scaffold v1.2.3` Reuse Anchors
- **Pinned `crates.io` OSS Dependencies (`deny.toml` compliant per [Pillar 4](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)):** `blake3 1.8.9` (`policy_hash`), `serde 1.0`, `thiserror 2.0` (`PolicyError`), `proptest 1.6`, `criterion 0.8`, `zeroize 1.9` (inherited via `tf-core`), `sea-orm 2.0` + `axum 0.8` + `utoipa 6.0` (control plane in `services/api-gateway`), `totp-rs 6.0.0` (via `app-auth`).
- **Scaffold Foundation Anchors ([Pillar 3](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) & [Coding Pillar](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)):**
  - `crates/app-auth` (`transit/keys/app-auth-totp` single-use RFC 6238 `X-TOTP-Code` on risk-loosening activation) and `crates/app-audit` (hash-chained `policy_change_log` + compliance audit records).
  - `crates/app-pools` (`ARCH-05`: mandatory bounded Postgres 17, `truefill-redis-safety` `noeviction` Valkey pool for `tf:c16:policy:active` & `tf:c16:counters:*`, and `TF_GOVERNANCE_RISK` JetStream stream for `tf.policy.updated`).
  - `crates/app-migrations` (`FACTORY_ANCHOR:migration_mods` / `migration_list`: [`m0012_tf_c03_rms_and_c16_constraints.rs`](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) enforcing `uq_user_policies_single_active`, verified by `make check-migrations`).
  - `crates/arch-tests` compile-time guards: `ARCH-01` (zero ambient clocks/`HashMap`/I/O in `tf-constraints`), `ARCH-02` (`unsafe_code = "forbid"`), `ARCH-06` (`observe_router` + `--dump-openapi`), `ARCH-08` (mandatory `PolicySet` parameter in `Kernel::new()`), `ARCH-09` (zero `f32`/`f64` money math), and `ARCH-12` (`cargo deny check` + layer hygiene).
- **Canonical OpenAPI 3.1 Contract Linkage ([API Pillar](../pillars/API_DESIGN_AND_CONTRACTS.md) §3.16):** `GET /api/v1/policies/active` (`SESSION`, `RL_READ_FAST`), `POST /api/v1/policies/dry-run` (`SESSION`, `RL_READ_HEAVY`), `PUT /api/v1/policies/activate` (`TOTP` if loosening / `CSRF` if tightening, `X-Idempotency-Key`, `RL_MUTATE_TOTP`, returning RFC 7807 `409 ERR_ANTI_TILT_LOCKED` on intraday loosening or `503 ERR_DEPENDENCY_UNAVAILABLE` if Postgres/C10 unreachable), and `GET /api/v1/policies/runtime-state` (`SESSION`, `RL_READ_FAST`). All DTOs derive `utoipa::ToSchema` and sync into `ui/src/api/schema.d.ts` via `make contracts`.

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Startup & Initialization Flow
1. `trading-engine` loads the single `ACTIVE` `PolicySet` from Postgres `user_policies` (falling back to Valkey only to detect mismatch — never bypassing Postgres truth) and validates BLAKE3 `policy_hash` and cross-field invariants.
2. C16 checks for any `SCHEDULED_NEXT_SESSION` policy whose `effective_from_ns <= now_ns` before market open; if present and market is still closed, promotes it atomically to `ACTIVE` and records `app-audit`.
3. C16 pre-compiles `EffectivePolicyTable` (intersecting `P_C03 ∩ P_Global ∩ P_Broker ∩ P_Strategy` for all registered deployments) into a contiguous flat lookup array indexed by `(strategy_slot, broker_slot, segment_idx)` for O(1) cache-warm access.
4. C09 replays checkpoint + WAL to reconstruct `PolicyRuntimeState`, cross-checks against Postgres `policy_runtime_state`, and takes the stricter (`max`) counter on any discrepancy.

### 7.2 Steady-State Hot-Path & Control-Plane Flow

```mermaid
flowchart TB
  C03["C03 Exchange/Broker RMS Baseline"] --> COMP
  G["C16 Global Mandate"] --> COMP
  B["C16 Broker Policy"] --> COMP
  S["C16 Strategy Policy"] --> COMP

  COMP["Strictest-Wins Pre-Compiler\n(min caps | max floors | AND flags | set intersect)"] --> TAB["Flat EffectivePolicyTable\n(Zero-Alloc Cache-Warm Lookup)"]

  ORD["Order Candidate + OrderIntent"] --> INT{"Intent == RiskReducing\nor EmergencyFlatten?"}
  INT -->|"Yes"| FLIP{"qty <= abs(open_pos)?"}
  FLIP -->|"Yes"| PASS["Allow Immediately\n(Never Trap Open Risk)"]
  FLIP -->|"Exceeds Open Pos"| SPLIT["Clamp RiskReducing to abs(open_pos)\nRe-Eval Excess as Opening"]
  INT -->|"No (Opening / ScaleIn)"| EVAL["<5us Pure Evaluator\n(Loss | CoolOff | Window | Caps | L5 | Autonomy)"]
  SPLIT --> EVAL
  TAB --> EVAL

  EVAL -->|"Pass"| C03_OUT["C03 RMS & SPAN Hard Gate (<20us)\n-> C18 Cert (<200ns) -> C02 Out -> C08"]
  EVAL -->|"Exceeds Qty/DD Step"| CLM["ClampQty (Lot-Aligned)\n(Block if 0 Lots)"]
  EVAL -->|"Notional >= Cutoff"| ACT["RequireApproval\n(Action Center Queue + TTL)"]
  EVAL -->|"Loss / CoolOff / Window / L5"| BLK["Block + C08 Skipped Ledger\n(+ C12 Alert / C19 Kill if Hard)"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef comp fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class C03,G,B,S,ORD in
  class COMP,TAB comp
  class INT,FLIP,EVAL gate
  class PASS,C03_OUT,CLM ok
  class SPLIT,ACT,BLK err
```

```mermaid
flowchart LR
  OP["Operator Drafts\nCandidate PolicySet"] --> VAL["Schema & Sanity Validator\n(+ Shadowed Warnings)"]
  VAL --> DRY["C08 Dry-Run Simulator\n(30d Historical Diff)"]
  DRY --> CMP["is_loosening(old, new)\nField-by-Field Comparator"]
  CMP --> MKT{"anti_tilt_enabled &&\nC10 Market Open &&\nis_loosening?"}
  MKT -->|"Yes"| REJ["HTTP 409 ERR_C16_ANTI_TILT_ACTIVE\n(Optional: Schedule Next Session)"]
  MKT -->|"No (Tightening or Off-Hours)"| TOTP["app-auth TOTP Verify\n+ Mandatory Reason"]
  TOTP --> DB["Postgres Atomic Commit\n+ app-audit + Valkey"]
  DB --> NATS["NATS tf.policy.updated\n(<100ms C09 Atomic Swap)"]
  NATS --> C12["C12 P1/P2 Policy Audit Alert"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef proc fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class OP in
  class VAL,DRY,CMP proc
  class MKT,TOTP gate
  class DB,NATS,C12 ok
  class REJ err
```

### 7.3 Degraded Mode, Crash Recovery & Graceful Shutdown
- **Postgres Unreachable During Live Session:** C09 continues evaluating the active in-memory `EffectivePolicyTable` with zero interruption. Policy edits via `api-gateway` fail closed (`503 Service Unavailable`). Intraday counter deltas continue recording to C09's local Parquet/JetStream WAL and flush to `policy_runtime_state` automatically when Postgres reconnects.
- **Crash Recovery (`kill -9`):** On reboot, C09 replays WAL events since the last checkpoint, restoring exact `realized_loss_paise`, `entries_today`, `total_orders_today`, hourly timestamp ring, `consec_losses`, and `cooloff_until_ns`. Replaying the same day produces identical block/allow decisions down to the nanosecond.
- **Graceful Shutdown (Post-Close):** Flush final `policy_runtime_state` row to Postgres with `last_wal_seq_id`, mirror to Valkey, and verify zero pending unpersisted audit records.

### 7.4 State Machine & Transition Guard Table

```mermaid
stateDiagram-v2
  [*] --> Active : Startup validated PolicySet
  Active --> CoolOffPaused : Consecutive losses hit trigger
  CoolOffPaused --> Active : Clock reaches cooloff_until_ns
  CoolOffPaused --> DailyLocked : Daily cooloff triggers hit eod cap
  Active --> DailyLocked : Daily loss or entry cap hit
  Active --> WeeklyLocked : Weekly loss cap hit
  Active --> MonthlyLocked : Monthly loss or DD cap hit
  DailyLocked --> Active : Next C10 trading day opens
  WeeklyLocked --> Active : Next Monday trading session opens
  MonthlyLocked --> Active : First trading day of next month
  Active --> MonthlyLocked : Trailing drawdown ceiling breached

  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class Active ok
  class CoolOffPaused warn
  class DailyLocked,WeeklyLocked,MonthlyLocked err
```

| From State | To State | Exact Transition Guard | Risk-Reducing Exits Allowed? | Side Effect |
|---|---|---|---|---|
| `Active` | `CoolOffPaused` | `consec_losses >= consec_loss_cooloff_trigger` AND `cooloff_triggers + 1 < cooloff_eod_after_triggers` | Yes (Always) | Set `cooloff_until_ns = now_ns + secs * 1e9`; emit `tf.risk.events` + C12 P1 |
| `CoolOffPaused` | `Active` | `clock.now_ns() >= cooloff_until_ns` | Yes (Always) | Reset `consec_losses = 0`; log resume event |
| `Active` / `CoolOffPaused` | `DailyLocked` | `daily_net_loss_paise >= max_daily_loss` OR `cooloff_triggers >= cooloff_eod_after_triggers` OR `entries_today >= max_entries_per_day` | Yes (Always) | Set `locked_until_eod = true`; if hard loss breach, trip C19 `HALT_NEW_ENTRIES` (or `FLATTEN_ALL` if configured) |
| `Active` | `WeeklyLocked` | `weekly_loss_paise >= max_weekly_loss_paise` | Yes (Always) | Lock scope until Monday `00:00 IST` C10 session; emit C12 P0 |
| `Active` | `MonthlyLocked` | `monthly_loss_paise >= max_monthly_loss_paise` OR `trailing_dd_bps >= max_trailing_drawdown_bps` | Yes (Always) | Lock scope + trip C19 `HALT_NEW_ENTRIES`; require explicit human review before new month unlock if trailing DD triggered |
| `DailyLocked` | `Active` | C10 `NewTradingDay` event (strictly new IST date) | Yes (Always) | Reset daily counters; preserve weekly, monthly, and peak equity counters |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Exhaustive Edge-Case & Failure Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C16-01` | Operator attempts to double `max_daily_loss_paise` mid-drawdown | `is_loosening(old, new)` detects `new > old` while `anti_tilt_enabled == true` and C10 session is open | Reject activation immediately with HTTP `409 ERR_C16_ANTI_TILT_ACTIVE`; record rejected attempt in `policy_change_log` + C12 P1 alert | Wait until post-close or schedule for next session; Operator |
| `EC-C16-02` | Operator tries to disable `anti_tilt_enabled` (`true -> false`) mid-session to bypass lock | `is_loosening()` explicitly flags `anti_tilt_enabled: true -> false` as a loosening violation | Reject with HTTP `409 ERR_C16_ANTI_TILT_ACTIVE`; cannot turn off Anti-Tilt while markets are open | Wait until post-close; Operator |
| `EC-C16-03` | Operator deletes a stricter strategy override (`by_strategy.remove(s)`) mid-session | `is_loosening()` compares effective intersected rule for every deployed strategy before and after edit | Detect effective loosening on strategy `s` and reject with HTTP `409` during market hours | Tighten or wait until post-close; Operator |
| `EC-C16-04` | Stop-loss or take-profit order fires after `max_entries_per_day` or cool-off trips | `OrderIntent::RiskReducing` tag verified against current open position | **Hard exemption:** bypasses cool-off, entry window, count, spread, and loss locks; executes immediately | Automatic; C09 Kernel |
| `EC-C16-05` | Oversized exit order tries to close `100` lots when open position is `50` lots (accidental flip) | `order_qty (100) > abs(open_pos) (50)` inside `RiskReducing` flip guard | Clamp `RiskReducing` slice to `50` lots (allowed immediately); re-evaluate remaining `50` lots strictly as `Opening` | Automatic split/block; C09 Kernel |
| `EC-C16-06` | Strategy attempts to bypass `max_entries_per_day` via 40 rapid pyramid scale-in orders | Distinct monotonic `max_total_orders_per_day` counter incremented on every `Opening` and `ScaleIn` | Block further `ScaleIn` once `total_orders_today >= max_total_orders_per_day` + C12 P1 alert | Automatic; C09 Kernel |
| `EC-C16-07` | `trading-engine` crashes (`kill -9`) mid-day right after triggering a 2-hour cool-off | Startup compares WAL replay `PolicyRuntimeState` with Postgres `policy_runtime_state` | Restore exact `cooloff_until_ns`, `consec_losses`, and `daily_loss_paise` (stricter `max` wins on skew) | Automatic boot recovery; C09/C16 |
| `EC-C16-08` | Contradictory policy sets strategy cap `₹10L` while global cap is `₹5L` | `validate()` detects shadowed field; `intersect()` evaluates `min(10L, 5L) = 5L` | Enforce `₹5L` cleanly and return `ShadowedRuleWarning` in dry-run and UI | Operator cleans up redundant value |
| `EC-C16-09` | Quantity clamping reduces a NIFTY order from `150` qty to `50` qty when C10 lot size is `75` | Floor division `(50 / 75) * 75 == 0` | Convert `ClampQty(0)` into `Block(BelowMinLotAfterClamp)` — never send non-lot-multiple or zero-qty order | Automatic; C16 Evaluator |
| `EC-C16-10` | L5 orderbook has `ask0 == 0` (upper circuit / empty ask side) during spread check | `bid0 <= 0 || ask0 <= 0 || ask0 < bid0` guard before division | Immediately return `Block(InvalidOrEmptyL5Book)` — zero divide-by-zero panic | Automatic; C16 Evaluator |
| `EC-C16-11` | Compounding account suffers a `-12%` losing month; stale high-watermark would oversize trades | `CapitalBaseMode::CompoundingLiveEquity` computes sizing base from current live net equity | Position sizing shrinks automatically in lockstep with live equity (plus any drawdown step-down tier) | Automatic; C16 + C03 |
| `EC-C16-12` | Tightening `max_concurrent_positions` from `8` to `4` while `6` positions are already open | `PolicyUpdated` swaps active table mid-session | Blocks new `Opening` orders while `open_positions >= 4`; leaves existing `6` positions intact and closable via `RiskReducing` | Automatic; Operator closes organically |
| `EC-C16-13` | Action Center approval arrives 5 seconds after `action_center_approval_ttl_secs` (`60s`) | Approval timestamp `now_ns > intent.created_at_ns + ttl_secs * 1e9` | Reject stale approval cleanly (`ERR_APPROVAL_EXPIRED`), log to C08 Skipped Ledger — prevents chasing moved prices | Operator re-evaluates fresh signal |
| `EC-C16-14` | Expiry-day naked short option blocked on Thursday, but NSE shifts weekly expiry to Wednesday holiday | C16 queries C10 `is_expiry_day(instrument_key, today)` instead of hardcoding weekday | Correctly identifies shifted expiry day and blocks `Opening` naked short when `allow_naked_short_expiry_day == false` | Automatic via C10 |
| `EC-C16-15` | Multi-exchange session (NSE closed at `15:30 IST`, MCX open until `23:30 IST`) during Anti-Tilt check | C10 per-exchange session check for affected policy scope | Blocks loosening of `global` or `MCX` rules until `23:30 IST`, while permitting `NSE_EQ`/`NFO`-only strategy edits post-`15:30 IST` | Scoped Anti-Tilt precision; C16 + C10 |
| `EC-C16-16` | Partial fill sequence closes a losing trade in 3 fills (`-₹500`, `-₹500`, `-₹500`) | Consecutive-loss counter increments **per closed parent position/trade**, NOT per partial fill | Increments `consec_losses` by `1` (not `3`), preventing false hair-trigger cool-offs on split fills | Automatic; C08/C16 trade aggregator |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped Concurrency & Race-Condition Matrix ([Concurrency Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Scenario Affecting C16 | Exact Concurrency & Fail-Closed Resolution | Verification Proof |
|---|---|---|---|
| **`RACE-12`** | Zero-overlap broker migration (`Broker_Old` drain vs `Broker_New` ramp) racing against C16 `C_global` | C16 supplies immutable `C_global` ceiling intersected with C18 `dynamic_capital_cap_paise` inside single-writer C09; `used(Old) + dynamic_cap(New) <= C_global` holds atomically on every tick (`0` paise excess). | C18/C16 migration property test (`1,000` fills) |
| **`RACE-15`** | Midnight / IST boundary & US-DST MCX close shift (`23:30` vs `23:55 IST`) during Anti-Tilt & daily counter resets | C16 never reads wall-clock `Utc::now()` (`ARCH-01`); daily/weekly/monthly resets and scoped Anti-Tilt session checks evaluate strictly on C09 `Clock` + C10 `Arc<RulesSnapshot>` (`America/New_York` `17:00 IST` offset). | C10 `2020–2030` US-DST fixture + `EC-C16-15` test |
| **`RACE-16`** | PostgreSQL `60 s` live outage while `trading-engine` enforces policies and operator attempts policy edit | C09 executes `EffectivePolicyTable` in memory (`< 5 µs`, `0` DB dependency) while `api-gateway` rejects `PUT /api/v1/policies/activate` fail-closed (`HTTP 503`) with zero `tf.policy.updated` emit. | [C20 Drill 10](C20_chaos_verification_harness.md) |
| **`RACE-17`** | `kill -9` crash mid-`TFWL` WAL frame right after a cool-off or daily-loss increment | On reboot, C09 truncates partial EOF WAL frame via hardware `CRC32C`, replays `PolicyRuntimeState`, and reconciles against Postgres `policy_runtime_state` taking the stricter `max()` per counter (`PRE-C16-04`). | [C20 Drill 06](C20_chaos_verification_harness.md) |

#### Operational Continuity & Performance/Integrity Bounds ([Performance Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **Continuity Checks:** (1) *Cold Boot:* validates `ACTIVE` `PolicySet` BLAKE3 hash & promotes any due `SCHEDULED_NEXT_SESSION` policy prior to `PRE_OPEN`; missing/corrupt policy boots C19 `KILLED_FAIL_CLOSED`. (2) *Mid-Day Swap:* policy tightenings enter C09 at Priority `3` (`CertPolicyUpdate`, strictly ahead of Priority `6` `TickL5`) via atomic table swap (`< 100 ms`). (3) *Storage Protection:* `tf:c16:policy:active` and `tf:c16:counters:*` reside in `truefill-redis-safety` (`256 MiB`, `noeviction` + AOF `everysec`) so cache pressure never evicts active caps or daily counters.
- **Hot-Path Latency, Memory & Conservation Bounds:** Criterion gate `c16_strictest_wins` `< 5.0 µs` p99 (`~1 µs` p50, `< 10 µs` p99.9) inside the `< 36.21 µs` Cluster 2B dispatch budget; `0` heap allocations per `TickL5` verified by `dhat`; `100%` integer `Paise(i64)` / `Price(i64)` arithmetic (`ARCH-09`); `PolicySet::policy_hash` binds into Law 6 cryptographic lineage; `fillfactor = 80` + aggressive `autovacuum` (`scale_factor = 0.01`) on `policy_runtime_state` prevents index bloat during high-frequency counter updates.

---

## 9. ADRs & RFCs

### 9.1 Architecture Decision Records (`ADR-C16-*`)

#### `ADR-C16-01` — Risk-Reducing Orders Exempt From Entry Throttles
- **Context:** Applying uniform trade-count, cool-off, or time-window blocks to all orders traps open losing positions when a stop-loss triggers after the limit is hit.
- **Decision:** Classify every order into canonical `OrderIntent::{Opening, ScaleIn, RiskReducing, EmergencyFlatten}`. Exempt `RiskReducing` and `EmergencyFlatten` from all entry throttles while enforcing the `qty <= abs(open_pos)` position-flip guard.
- **Alternatives Considered:** Blocking all orders uniformly once daily limits hit (rejected: catastrophic trapped tail risk).
- **Consequences:** Protective exits always execute cleanly; accidental position flips remain impossible.

#### `ADR-C16-02` — Mandatory `PolicySet` Parameter in `tf-kernel::Kernel::new()`
- **Context:** Optional policy middleware in `api-gateway` gets skipped by backtest runners, optimizers, and internal strategy loops, causing research-to-live divergence.
- **Decision:** Require a validated `PolicySet` directly in `C09::Kernel::new()` (alongside `CertCache`, `&WatchdogShmRegion`, `Arc<RulesSnapshot>`, and `SpanSnapshot`) and run `Strictest-Wins` inside the pure deterministic loop at Stage 8 (`< 5 µs`).
- **Alternatives Considered:** API-gateway-only policy enforcement (rejected: breaks backtest/discovery parity).
- **Consequences:** Compile-time guarantee that Backtest, Optimization, Paper, and Live enforce the exact same personal constitution.

#### `ADR-C16-03` — Pre-Compiled Flat `EffectivePolicyTable` Over Dynamic Tree Traversal
- **Context:** Intersecting four nested maps (`C03 ∩ Global ∩ Broker ∩ Strategy`) with set intersections on every tick would allocate heap memory and threaten the `< 5 µs` hot-path budget.
- **Decision:** Pre-compile the 4-layer `Strictest-Wins` intersection into an immutable flat table whenever `PolicyUpdated` or `RulesSpanUpdate` arrives; swap atomically in C09.
- **Alternatives Considered:** Per-order map lookups and set clones (rejected: heap allocations & p99 jitter).
- **Consequences:** Sub-microsecond O(1) hot-path lookups with zero allocations.

#### `ADR-C16-04` — [SUPERSEDED by ADR-C16-05] Single Active Underlying Per Segment-Locked Broker (`MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`)
- **Status:** **SUPERSEDED by `ADR-C16-05`** (retained strictly for historical decision lineage).
- **Context:** Originally restricted each segment-locked broker (`Dhan = 1` NFO/BFO, `Zerodha = 2` NSE/BSE Cash EQ, `Fyers = 3` MCX COM) to `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` to avoid capital fragmentation.
- **Decision (Superseded):** Rejected concurrent multi-symbol openings via `BlockReason::BrokerSingleSymbolLock`. Replaced by `ADR-C16-05`, which unlocks Top-20 ranked intraday `MIS` conviction ideas per broker gated by `min_conviction_bps = 7_500`, `allocatable_margin`, `daily_max_loss` headroom, pairwise correlation `<= 0.65`, and rate-limit budgets.

#### `ADR-C16-05` — Top-20 Ranked Conviction Ideas Per Broker, Capital-Allocated in Decreasing Conviction Order with Live Regime & Structure Weighting
- **Context:** A hard `1`-symbol lock per broker discards uncorrelated `>= 75%` high-conviction intraday setups during strong trend/dispersion regimes while creating idle capital drag once the first trade settles into low risk.
- **Decision:** Replace `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` with **`MAX_CANDIDATE_IDEAS_PER_BROKER = 20`** (`broker_conviction_rankings`, `RACE-26`, `m0024`) over pure intraday `MIS` (`IntradayMisOrder`, `ARCH-14`). Score every eligible idea per broker via `conviction_bps = f(strategy_edge, ml_prob, live_regime_compatibility_C06, live_market_structure_alignment, post_budget2026_net_expectancy)` and enforce a strict **`min_conviction_bps = 7_500` (`75%`)** floor. Allocate sequentially inside single-threaded `C09::step()` in strict decreasing `conviction_bps` order respecting `08:45 IST` `premarket_broker_risk_plans` (`RACE-25`: `allocatable_margin`, `daily_max_loss` headroom, `per_trade_risk_budget`), pairwise correlation cap (`<= 0.65`), and unified broker/SEBI rate-limit budgets.
- **Alternatives Considered:** Static equal-weight splitting across 20 signals (rejected: dilutes Rank-1 alpha into mediocre Rank-18 trades) or keeping `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` (rejected: misses uncorrelated high-conviction setups).
- **Consequences:** Concentrates capital into highest-conviction post-Budget-2026 setups while preserving diversification (`<= 0.65` corr) and zero race double-spends (`RACE-26`). Full specification in [SUB-C03-C16-PREMARKET-MIS-TOP20](subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md).

### 9.2 Requests for Comments (`RFC-C16-*`)

#### `RFC-C16-01` — Declarative Drawdown Step-Down Auto-Scaler
- **Proposal:** Standardize the `drawdown_step_down` ladder inside `RiskLossPolicy` (default: `-3%` DD -> `0.75x`, `-5%` DD -> `0.50x`, `-8%` DD -> `0.0x` halt) with hysteresis recovery (`+50%` of drawdown recovered before stepping back up) to eliminate sizing whipsaw near tier boundaries.

#### `RFC-C16-02` — Scoped Anti-Tilt Cooling Period for Scheduled Loosenings
- **Proposal:** Introduce an optional `anti_tilt_cooling_hours` (default `0`, optional `[0..72]`) requiring scheduled loosenings to sit uncancelled for `N` off-market hours before activating, giving operators a deliberate night's sleep before raising risk ceilings.

#### `RFC-C16-03` — High-Conviction Selectivity Floor & Correlation-Capped Intraday Scaling
- **Proposal:** Formalize high-conviction selectivity (`min_conviction_bps` default `7_500`, configurable `[7_000..9_500]`) preferring `0–3` surgical trades over high-churn marginal entries, combined with rolling `20`-day `5m` return pairwise correlation capping (`<= 0.65`) across simultaneous broker allocations. Verify continuously via `broker_conviction_rankings` audits and C20 Chaos Drills `D19`/`D20`.

---

## 10. Verification & Acceptance Criteria

### 10.1 Unit & Property Tests
- [ ] `proptest` across `10,000` random 4-tuples `(P_C03, P_Global, P_Broker, P_Strategy)` proves `Strictest-Wins` is commutative, associative, idempotent, and never exceeds the tightest bound on any of the 35 fields.
- [ ] `proptest` across `5,000` random `(old, new)` `PolicySet` pairs proves `is_loosening()` detects every single-field relaxation (caps, floors, booleans, sets, time windows, enum ranks, removed overrides, `anti_tilt_enabled`) with `0` false negatives.
- [ ] Risk-reducing matrix test verifies all 11 entry throttles pass `OrderIntent::RiskReducing` and clamp oversized flips (`qty > abs(open_pos)`) accurately.
- [ ] Consecutive-loss unit test verifies partial fills of one losing trade increment `consec_losses` exactly once and a `+₹1` net winning trade resets it to `0`.

### 10.2 Integration & Contract Tests
- [ ] Anti-Tilt API test confirms loosening `max_daily_loss_paise` during mocked C10 `CONTINUOUS` session returns HTTP `409 ERR_C16_ANTI_TILT_ACTIVE` and writes `REJECTED_ANTI_TILT` to `policy_change_log`, while tightening returns `200 OK` and updates C09 within `100 ms`.
- [ ] C08 dry-run test runs a tightened `max_l5_spread_bps` candidate against a `1,000`-trade seeded C08 fixture and verifies exact `trades_newly_blocked` count and `projected_net_pnl_delta_paise` to the exact `Paise`.
- [ ] C09 parity test runs identical `PolicySet` + tick stream in Backtest and Live-Sim modes and asserts `100%` identical `ConstraintDecision` log and `state_hash`.

### 10.3 Benchmarks & Performance Gates
- [ ] Criterion benchmark `bench_c16_evaluate_hot_path` achieves `< 5 µs` p99 (`< 10 µs` p99.9) with `0` heap allocations verified via custom counting allocator.
- [ ] Criterion benchmark `bench_c16_dry_run_50k` processes `50,000` C08 decision rows in `< 1,500 ms`.

### 10.4 Chaos & Fault-Injection Gates
- [ ] Crash recovery test executes `kill -9` on `trading-engine` mid-cool-off (`consec_losses = 3`, `entries_today = 11`, `daily_loss = ₹38,000`) and verifies rebooted engine preserves every counter to exact parity.
- [ ] Postgres outage drill pauses Postgres for `60 s` mid-session and confirms C09 enforces active `EffectivePolicyTable` uninterrupted while `api-gateway` rejects policy edits fail-closed (`503`).

### 10.5 Component Definition of Done (DoD)
Aligned to the 8 mandatory gates in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) §5:
- [ ] **Gate 1 (Spec Parity):** All 5 `PolicyRule` domains, 35 `Strictest-Wins` operators, `OrderIntent` exemption matrix, `user_policies`/`policy_change_log`/`policy_runtime_state` DDL (`m0012`), `tf:c16:*` Valkey keys, and `tf.policy.updated` / `tf.risk.events` NATS subjects match this spec 1:1.
- [ ] **Gate 2 (Code Hygiene):** `cargo fmt --all -- --check` green; `0` `.unwrap()`/`.expect()`/`panic!`/`await_holding_lock`; typed `PolicyError` (`thiserror 2.0`); structured `tracing` spans attach `decision_id`, `client_order_id`, `broker_tag`, `strategy_id`, and `mode`.
- [ ] **Gate 3 (Static, Arch & Deny Gates):** `make check` (`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p arch-tests` passing `ARCH-01`, `ARCH-02`, `ARCH-05`, `ARCH-06`, `ARCH-08`, `ARCH-09`, `ARCH-12`, and `cargo deny check`) passes on both `aarch64-apple-darwin` and Linux CI.
- [ ] **Gate 4 (Unit & Property Proofs):** `10,000`-tuple `Strictest-Wins` and `5,000`-pair `is_loosening` `proptest 1.6` suites, `OrderIntent::RiskReducing` flip-guard tests, and C10 US-DST scoped Anti-Tilt tests pass `100%`.
- [ ] **Gate 5 (Real-Infra Integration):** `make check-migrations` (`m0012` `up -> down -> up` round-trip) passes against real PostgreSQL 17, `truefill-redis-safety`, NATS JetStream, and OpenBao TOTP, proving HTTP `409 ERR_ANTI_TILT_LOCKED` intraday rejections and `< 100 ms` tightening swaps.
- [ ] **Gate 6 (Benchmarks & Zero-Alloc SLAs):** `criterion 0.8` passes `c16_strictest_wins` (`< 5 µs` p99) and `bench_c16_dry_run_50k` (`< 1,500 ms`); `dhat` verifies `0` hot-path heap allocations per evaluation.
- [ ] **Gate 7 (Docs & OpenAPI Contracts):** `make contracts` (`api-gateway --dump-openapi` + `ui/src/api/schema.d.ts`) produces `0` diff across all 4 `/api/v1/policies/*` routes with zero floating-point money fields.
- [ ] **Gate 8 (Solo-Ops & Chaos Readiness):** Prometheus `tf_c16_*` counters/histograms and C12 `P0`/`P1`/`P2` breach alerts are wired; `make chaos` passes Drills 05, 06, and 10 (`exit code 0`), and `make release-gate` is green.

---

## 11. Traversal

- **Previous:** [C15 — Apple Silicon Compute Engine](C15_apple_silicon_compute_engine.md) | **Next:** [C17 — Autonomous Alpha Loop](C17_autonomous_alpha_loop.md)
- **Deep Sub-Spec Cross-Ref:** [SUB-C18-C19 — Governance Cryptography, Shared-Memory Latch & Flatten Protocol](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)
- **Implementation Plan:** [P2 — C02 OMS, C03 RMS & C16 Policy (`tf-p2-f3`)](../implementation_plan/phase2/P2_f2_f3_c03_rms_and_c16_policy.md) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [API & Contracts](../pillars/API_DESIGN_AND_CONTRACTS.md) | [Coding Practices](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Perf & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Connected:** [C02 OMS](C02_oms_l5_simulator.md) | [C03 RMS](C03_indian_rms_span_charges.md) | [C04 Discovery](C04_automated_strategy_discovery.md) | [C07 Position Mgmt](C07_position_management.md) | [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](C19_failsafe_kill_switch.md) | [UI](UI_operator_command_center.md)
