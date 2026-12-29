# C02 — TrueFill OMS & Self-Calibrating L5 Simulator

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C02` |
| **Build Phase** | Phase 2 |
| **Primary Crates** | `crates/tf-oms` (depends on `tf-core`, `tf-rules`, `tf-rms`) |
| **Helper Modules** | `tf_oms::fsm`, `tf_oms::id`, `tf_oms::smart`, `tf_oms::split`, `tf_oms::options`, `tf_oms::basket`, `tf_oms::synthetic`, `tf_oms::stp_netting`, `tf_oms::l5_sim`, `tf_oms::calibration`, `tf_oms::ports`, `tf_oms::webhook_schema` |
| **Service Binary (`tf-*`)** | `tf-trading-engine` (Live/Paper), `tf-research-worker` (Backtest/Optimize), `tf-api-gateway` (Inbound Webhooks & Action Center) |
| **Docker / macOS `launchd`** | macOS `launchd`: `com.truefill.trading-engine` (`Interactive` P-Core), `com.truefill.research-worker` (`Background` E-Core + Metal) \| Docker: `truefill-api-gateway`, `truefill-db`, `truefill-redis` (`truefill-redis-safety` / `truefill-redis-cache`), `truefill-nats`, `truefill-openbao` |
| **SeaORM Migration ID(s)** | `m0011` (`m0011_tf_c02_oms_and_l5_sim.rs`: monthly range-partitioned `oms_orders` & `oms_fills`, `oms_baskets`, `oms_virtual_positions`, `oms_paper_capital_ledger`, `oms_sim_calibration`) + `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` (`oms_disaster_sl_links`, `oms_otr_and_slippage_guards`, `oms_execution_incident_log`) + `m0024_tf_premarket_risk_mis_short_top20_and_ratelimits.rs` (`premarket_broker_risk_plans`, `short_margin_audit_logs`, `broker_conviction_rankings`, `rate_limit_simulation_profiles`, `rate_limit_audit_snapshots`; `18` migrations `m0007..m0024`, `120` unique tables) |
| **Lint Policy** | `[lints] workspace = true` (`#![forbid(unsafe_code)]`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `await_holding_lock = "deny"`, `exit = "deny"`, `dbg_macro = "deny"`, `float_cmp = "deny"`) |
| **Profitability Pillar** | Primary: **(B) Execution, Cost & Tax Leakage Reduction** \| Secondary: **(C) Capital Survival & Tail Protection** ([Solo PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md)) |
| **Deep Recursive Sub-Spec** | [C02 Sub-Spec — OMS 11-State FSM, L5 Simulator & STP Proofs](subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) \| [C02/C05/C17 Execution Hardening & Closed-Loop RL](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) \| [C03/C16 Pre-Market Risk, MIS Short Margins & Top-20 Allocator](subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) |
| **Scaffold Reuse** | `app-webhooks`, `app-audit`, `app-cache`, `app-events`, `app-migrations`, `app-pools`, `app-secrets`, `PostgreSQL 17`, `Valkey 8.1`, `NATS JetStream`, `rayon` |
| **Upstream Deps** | [C01 Broker Gateway](C01_broker_gateway_market_data.md), [C03 RMS & SPAN](C03_indian_rms_span_charges.md), [C10 Market Rules](C10_bitemporal_market_rules_ledger.md), [C16 Constraints](C16_user_constraints_policy_engine.md), [C18 Lifecycle Gates](C18_lifecycle_broker_approval_gates.md), [C19 Kill Switch](C19_failsafe_kill_switch.md) |
| **Downstream Users** | [C08 Decision Ledger](C08_decision_ledger_post_exit_rl.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C14 Registry](C14_permutation_search_registry.md), [C21 Tax Engine](C21_indian_itr_tax_accounting.md), [UI Command Center](UI_operator_command_center.md) |

---

## 1. PRD

### 1.1 Plain-English Problem Statement
Most retail trading platforms split research from live execution. Their backtesters assume every order fills instantly at the last traded price with zero slippage, no queue waiting, and unlimited liquidity. In real Indian equity, futures, and options (F&O) markets, four harsh realities break those naive backtests:
1. **Exchange Freeze Limits:** Sending an order larger than NSE/BSE/MCX [Freeze Quantity](../GLOSSARY.md) triggers an instant broker rejection unless sliced and paced within per-broker order-per-second (OPS) limits.
2. **Hedge-First Margin Sequencing:** Selling an option leg before its protective long hedge fills causes immediate [SPAN Margin](../GLOSSARY.md) rejection or leaves dangerous naked short risk if the hedge only fills partially.
3. **Self-Trade Penalties & Fee Waste:** Running multiple strategies on one broker account can place opposing buy and sell orders that match against each other, violating SEBI [STP](../GLOSSARY.md) rules and wasting brokerage and [STT/CTT](../GLOSSARY.md).
4. **Orderbook Slippage & Queue Realism:** Market orders on thin option strikes walk through all five visible [L5 Orderbook Depth](../GLOSSARY.md) levels and beyond, while passive limit orders must wait behind resting volume before filling.

**C02 is the Order Management System (OMS) and Self-Calibrating L5 Simulator that gave TrueFill its name.** It runs one single deterministic order state machine across **Backtest, Optimization, Paper (Analyzer), and Live Trading**, swapping only the execution venue (`LiveBrokerRouter` vs. `L5MatchingSimulator`), the clock, and the backing store.

### 1.2 User Personas, Stories & Acceptance Outcomes
| Persona | User Story | Explicit Acceptance Outcome |
|---|---|---|
| **Live Solo Trader** | I want every order written durably before it leaves for the broker, with automatic resolution if my internet or server restarts mid-order. | `0` duplicate orders across network timeout, `kill -9`, and broker retry drills; ambiguous orders lock in `Ambiguous` until reconciled via C01 `order_book`. |
| **Indian Options Seller** | I want multi-leg iron condors and strangles to buy protective hedges first, scale down short legs if hedges fill partially, and slice orders above freeze quantity. | Short leg dispatch waits for Tier-1 hedge confirmation; `40%` hedge fill scales Tier-2 short lots down by `floor(0.40 * L)` with zero naked excess; orders above freeze qty split cleanly to lot multiples. |
| **Multi-Strategy Operator** | I want opposing orders across strategies on the same broker account to net internally without triggering SEBI wash trades or paying extra fees. | `0` crossing orders leave C01 for the same `(broker_account_id, instrument_key)`; virtual strategy positions sum exactly to broker actual position at every step. |
| **Quant Researcher** | I want backtests and paper trading to walk real L5 depth, model limit queue position and broker latency, and self-calibrate weekly against live fills. | Median simulated [Implementation Shortfall](../GLOSSARY.md) stays within `±15%` of live broker fills; single-core replay exceeds `1,500,000` ticks/sec. |
| **Semi-Auto / Webhook Trader** | I want TradingView and Chartink alerts routed safely into smart position-delta execution or a one-click approval queue without double-firing. | Duplicate webhooks within `600s` or outside the `±30s` HMAC window are rejected; `PlaceSmartOrder` guarantees zero overshoot against target position. |

### 1.3 Success KPIs
| KPI | Measurement Method | Target |
|---|---|---|
| Duplicate Order Rate | Count of duplicate live orders placed under timeout/restart faults ([C20](C20_chaos_verification_harness.md)) | `0` per `100,000` orders |
| Self-Trade Escape Rate | Count of opposing same-account crossing orders dispatched to C01 | `0` |
| Implementation Shortfall Error | Weekly median `|IS_sim - IS_live| / max(100 paise, |IS_live|)` across live fills | `<= 15.0%` post-calibration |
| Hot-Path OMS Latency | Criterion p99 latency of one `OmsEngine::apply()` transition | `< 5 µs` |
| Backtest L5 Simulator Speed | Single Apple Silicon P-core throughput on 5M-tick Gold dataset | `>= 1,500,000` ticks/sec |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
C02 directly enforces [Pillar 1 — Solo Profitability Mission](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) by turning execution realism and order-state discipline into compounded net-of-cost rupees while keeping weekday human intervention at **`<= 15 min/day`** (and weekend governance `<= 60 min/week`):

| Profitability Lever | Quantified Rupee / Sharpe Impact (`₹25L` Solo Account Baseline) | Solo-Ops Automation Mechanism (`<= 15 min/day`) |
|---|---|---|
| **Honest Self-Calibrating L5 Fills** | Prevents naive LTP backtests from overstating strategy Sharpe by `0.5–1.5`; keeps portfolio slippage + fee drag `<= 25%` of gross alpha (`<= 2 bps` live-vs-sim median parity, `<= 15%` weekly IS error). | Automated Saturday `06:00 IST` Huber-loss fit (`oms.cal.max_step_pct = 25%`) proposes a `PENDING_REVIEW` calibration version for 2-minute weekend UI sign-off. |
| **Zero STP Double-Fees & Wash-Trade Risk** | Saves **`₹30,000–₹90,000/year`** in unnecessary round-trip brokerage, STT/CTT, exchange fees, stamp duty, and `18%` GST across concurrent strategies on one account (`is_virtual_netting = true` -> `₹0` statutory charge in C03, excluded from C21 ITR). | Cancel-Before-Net (`RFC-C02-02`) executes automatically in `tf-oms` with zero operator intervention and exact `sum(vpos) == broker_pos` conservation. |
| **Hedge-First Margin Acceptance & Zero Naked Orphans** | Eliminates **`-₹2,50,000` to `-₹6,00,000`** (`-10%` to `-24%`) unhedged short-option gap losses and unlocks `-51.95%` SPAN reduction on Iron Condors (`₹35,319.75` vs `₹73,509.00` naked strangle) via integer-floor Tier-2 scaling. | Tier-1 long hedges dispatch first automatically; partial fills scale Tier-2 short lots down via `floor(L_s * r_num / r_den)` and `CloseAll` unwinds short legs first. |
| **Zero Duplicate Orders Under Broker Timeouts** | Avoids **`-₹75,000` to `-₹3,00,000`** (`2×` unintended leverage) from blind HTTP `504`/EOF retries by locking orders in `OrderState::Ambiguous` and matching the bijective 18-char `broker_tag`. | Background `1,500 ms` C01 `order_book` reconciliation resolves `99.9%+` of transient timeouts without waking the operator; escalates C12 `P0` only after `10` unresolved polls. |

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C02-*`)

- **`FR-C02-01` — 11-State Deterministic Order Finite State Machine (FSM):**
  - *Inputs:* Internal order creation intent tagged with canonical `OrderIntent::{Opening, ScaleIn, RiskReducing, EmergencyFlatten}`, upstream gate outcomes from C09's exact 10-stage pipeline (`C19 < 10 ns -> ... -> C16 < 5 µs -> C03 < 20 µs -> C18 < 200 ns -> C02(Out)`), operator approval events, broker/simulator status events (`Ack`, `Fill`, `PartialFill`, `CancelAck`, `BrokerReject`, `Expire`), and timeout/reconciliation signals.
  - *Processing Logic:* Strictly enforce forward-only transitions across **11 states**: `Created`, `RiskChecked`, `PendingApproval`, `Submitted`, `Ambiguous`, `Acked`, `PartiallyFilled`, `Filled`, `Cancelled`, `Rejected`, `Expired`. Track in-flight modifications/cancellations via an orthogonal `inflight_op: Option<InflightOp>` field on `Acked`/`PartiallyFilled` so a rejected `MODIFY` leaves the working order untouched.
  - *Outputs:* Updated `OrderRecord`, emitted `OmsEvent`, and margin reservation/release delta passed to [C03](C03_indian_rms_span_charges.md).
  - *Error Cases:* Out-of-order stale updates (e.g., `Acked` arriving after `Filled`) are ignored idempotently and counted in `tf_oms_stale_event_dropped_total`; illegal backward transitions return `OmsError::IllegalTransition` and trigger a C12 P1 alert.

- **`FR-C02-02` — Idempotent `client_order_id` & Write-Before-Send Durability:**
  - *Inputs:* Execution mode (`Live`, `Paper`, `Backtest`, `Optimize`), UTC epoch day, C09 shard ID, and per-shard monotonic sequence counter.
  - *Processing Logic:* Generate canonical `client_order_id` in exact format **`TF-{mode_1}-{epoch_day_5}-{shard_2}-{seq_8}`** where `mode_1` is `L|P|B|O`, `epoch_day_5` is zero-padded `unix_secs / 86_400` (`00000..99999`), `shard_2` is `00..99`, and `seq_8` is `00000001..99999999` (22 chars readable). Because Indian brokers cap order tags at 20 alphanumeric characters (Zerodha `20`, Dhan `25`/`30`, Fyers `30` alphanumeric-only), C02 projects the lossless 1:1 compact broker wire tag **`TF{mode_1}{epoch_day_5}{shard_2}{seq_8}`** (**exact 18 ASCII alphanumeric chars**, strictly `<= 20 chars`). In `Live` and `Paper`, persist the `Created`/`Submitted` intent to the C09 [WAL](../GLOSSARY.md) and `oms_orders` *before* dispatching HTTP to C01.
  - *Outputs:* Unique `client_order_id` + 18-char `broker_tag` attached to every outbound C01 `place_order`.
  - *Error Cases:* Sequence overflow (`seq_8 == 99_999_999`) latches `HALT_NEW_ENTRIES` via C19; DB/WAL write failure aborts dispatch before any socket write.

- **`FR-C02-03` — Smart Execution Primitives (`PlaceSmartOrder`, `SplitOrder`, `OptionsOrder`, `HedgeFirstBasket`, `ClosePosition`/`CloseAll`):**
  - **`PlaceSmartOrder` Delta Formula:**
    - Compute `effective_qty = filled_net_qty + working_net_qty` for `(strategy_id, broker_account_id, instrument_key)` where `working_net_qty = sum(sign(o.side) * (o.qty - o.filled_qty))` over active orders.
    - Compute `delta_qty = target_net_qty - effective_qty`.
    - If `delta_qty == 0`: return `SmartOrderResult::NoOp`.
    - If active working orders have opposite sign to `delta_qty` or overshoot `target_net_qty`: emit `CancelOrder` for conflicting working orders first, await `Cancelled`, recompute `delta_qty = target_net_qty - filled_net_qty`, then emit `Buy` (`delta_qty > 0`) or `Sell` (`delta_qty < 0`) for `abs(delta_qty)`. Reject with `OmsError::InvalidLotMultiple` if `abs(delta_qty) % lot_size != 0`.
  - **`SplitOrder` Freeze-Qty Slicing & Pacing:**
    - Fetch `lot = rules.lot_size(instrument_key, as_of)` and `freeze = rules.freeze_qty(instrument_key, as_of)` from [C10](C10_bitemporal_market_rules_ledger.md).
    - Compute `max_slice = (min(freeze, config.oms_max_slice_qty_override) / lot) * lot`.
    - Slice count `K = ceil(total_qty / max_slice)`. Slice `k` (`0..K`) gets `min(max_slice, remaining_qty)`.
    - Pace child slice dispatch by `pace_ms = max(config.oms_split_min_pace_ms, ceil(1000 / broker_ops_cap) + config.oms_split_safety_margin_ms)` via C09 deterministic timers. Abort remaining unsubmitted slices immediately if any prior slice rejects with `InsufficientMargin` or `CircuitLocked`.
  - **`OptionsOrder` Dynamic Strike Rounding Formula:**
    - Fetch `strike_step` (in `Price(i64)` `1e-4` INR units, e.g., NIFTY `₹50.00 = 500_000`, BANKNIFTY `₹100.00 = 1_000_000`) from C10 and reference price `ref_px` (`UNDERLYING_FUT_MID` default, or `INDEX_SPOT_LTP`).
    - Exact integer half-up ATM strike: `atm_strike = ((ref_px.0 + strike_step.0 / 2) / strike_step.0) * strike_step.0`.
    - Moneyness offset `n >= 0` steps:
      - `CE`: `ATM -> atm_strike`, `ITM(n) -> atm_strike - n * strike_step`, `OTM(n) -> atm_strike + n * strike_step`.
      - `PE`: `ATM -> atm_strike`, `ITM(n) -> atm_strike + n * strike_step`, `OTM(n) -> atm_strike - n * strike_step`.
    - Resolve to canonical `InstrumentKey(u64)`. If the exact strike is unlisted on sparse outer grids, snap `±1` step outward (OTM) when `oms_options_allow_otm_snap == true`, otherwise reject with `OmsError::StrikeNotListed`.
  - **`HedgeFirstBasket` Proportional Partial-Fill Scaling:**
    - Partition legs into **Tier 1** (protective long `BUY` options / margin-reducing legs) and **Tier 2** (short `SELL` options / margin-increasing legs).
    - Dispatch all Tier 1 legs first and await fills up to `oms_hedge_confirm_timeout_ms`.
    - Compute exact rational minimum hedge ratio `r_num / r_den = min_{h in Tier1}(filled_qty_h / requested_qty_h)`.
    - Scale every Tier 2 leg `s` with requested lots `L_s = requested_qty_s / lot_size_s` strictly using **integer floor** (never round up): `scaled_lots_s = (L_s * r_num) / r_den`, `scaled_qty_s = scaled_lots_s * lot_size_s`.
    - If `scaled_lots_s == 0`, cancel unfilled Tier 1 remainders and skip Tier 2 completely (zero naked short exposure).
    - On `ClosePosition` / `CloseAll` / basket unwind: **reverse sequencing** — close Tier 2 short legs (`BUY`-to-close) FIRST, await confirmation, then close Tier 1 long hedges scaled by exact integer floor of closed short ratio.

- **`FR-C02-04` — Server-Side Synthetic Order Types (OCO, Bracket, Trailing SL):**
  - *Inputs:* Live/simulated `TickL5` stream and parent-child synthetic order specification.
  - *Processing Logic:* Maintain synthetic triggers purely inside `tf-oms` state (`trigger_price: Price`, `trail_step: Price`, `watermark_price: Price`, `limit_offset: Price`). When `best_bid`/`best_ask` crosses trigger, convert into an immediate aggressive limit order (`trigger_price ± limit_offset`, clamped to DPR/circuit bands) and atomically cancel the linked OCO sibling leg.
  - *Outputs:* Child order dispatch + sibling cancel commands.
  - *Error Cases:* If both legs trigger simultaneously on a gap tick, execute stop-loss leg first and cancel profit target.

- **`FR-C02-05` — SEBI Self-Trade Prevention (STP) & Virtual Internal Netting:**
  - *Inputs:* Candidate order `O` on `(broker_account_id, instrument_key)` and all active resting orders `R` on the same `(broker_account_id, instrument_key)` with side `!O.side`.
  - *Processing Logic:*
    - **Crossing Check:** Using `Price(i64::MAX)` for `BUY MARKET` and `Price(0)` for `SELL MARKET`, `O` crosses `R` iff `(O.side == Buy && O.eff_price >= R.eff_price) || (O.side == Sell && O.eff_price <= R.eff_price)`.
    - **Handling Policy (`oms_stp_mode`):**
      - `NET_INTERNALLY` (default, requires matching `product == 'MIS'` across automated strategies; `NRML`/`CNC`/`MTF` remain disabled for automated execution under `ARCH-14`): compute `q_net = min(O.remaining_qty, R.remaining_qty)` (exact lot multiple). Transfer price `P_xfer = clamp(R.limit_price, l5.best_bid, l5.best_ask)`. Issue `CancelOrder`/`ModifyOrder` to reduce `R` by `q_net` at the broker FIRST and wait for broker confirmation before recording the virtual fill (eliminating exchange double-fill race).
      - `CANCEL_RESTING`: cancel `R` at broker, wait for `Cancelled`, then submit `O`.
      - `REJECT_INCOMING`: reject `O` with `OmsError::StpCrossRejected`.
    - **Double-Entry Virtual Accounting Equations:**
      - `vpos[buyer_strat].net_qty += q_net`; `vpos[seller_strat].net_qty -= q_net`
      - `transfer_paise = (q_net as i128 * P_xfer.0 as i128 + 50) / 100`
      - `vpos[buyer_strat].cost_paise += transfer_paise`; `vpos[seller_strat].cost_paise -= transfer_paise`
      - **Conservation Invariants (verified after every netting event):**
        - `sum_{s} vpos[s, acct, inst].net_qty == broker_actual_pos[acct, inst].net_qty`
        - `sum_{s} virtual_cash_delta[s] == 0 paise`
      - External remainder `q_ext = O.remaining_qty - q_net` dispatches normally to C01. Virtual fills carry `oms_fills.is_virtual_netting = true` so [C03](C03_indian_rms_span_charges.md) books strictly **`₹0` statutory charge** (`charge_total_paise = 0`) on internal transfers, and [C08](C08_decision_ledger_post_exit_rl.md) (`tf.ledger.tax.live_fills`) & [C21](C21_indian_itr_tax_accounting.md) strictly filter `is_virtual_netting = false` for statutory tax turnover while C08 retains virtual fills for exact per-strategy PnL attribution.

- **`FR-C02-06` — Semi-Auto Action Center Approval Queue:**
  - *Inputs:* Risk-checked orders where `strategy.exec_mode == SEMI_AUTO` OR `order_notional_paise > config.oms_auto_notional_cap_paise`.
  - *Processing Logic:* Park order in `PendingApproval` with expiry timer `now_ns + config.oms_approval_timeout_secs * 1e9`. Publish `tf.oms.events.{mode}` notification so React UI and Telegram ([C12](C12_notification_alerting_engine.md)) display one-click Approve/Reject actions. On Approve, re-verify C03/C16/C18/C19 freshness and current L5 price collar before dispatching.
  - *Outputs:* Transition to `Submitted` on approve, `Cancelled` on operator reject, or `Expired` on timeout.

- **`FR-C02-07` — TrueFill L5 Matching Simulator (Backtest, Optimize & Paper):**
  - *Inputs:* `TickL5` (`#[repr(C, align(128))]`), C10 rules `as_of(ts)`, calibration snapshot `SimCalibration`, and seeded `ChaCha8Rng` from C09.
  - *Processing Logic:*
    1. **Sampled RTT Delay Queue:** Every `Submit`/`Modify`/`Cancel` enters a deterministic min-heap keyed by `(arrival_ts_ns, seq_id)` where `arrival_ts_ns = submit_ts_ns + sampled_rtt_ns`. In `FIXED` mode, `sampled_rtt_ns = oms_sim_fixed_rtt_ms * 1_000_000`; in `EMPIRICAL_HISTOGRAM` mode, sample uniformly via C09's seeded `ChaCha8Rng` over the frozen C01 broker RTT empirical CDF (`[5 ms .. 2000 ms]`). Orders never match ticks with `exchange_ts_ns < arrival_ts_ns`.
    2. **Circuit Lock & Exchange Guards:** Reject orders violating C10 `tick_size`, `lot_size`, or `freeze_qty`. If `BUY` sees `asks[0].qty == 0` (upper circuit) or `SELL` sees `bids[0].qty == 0` (lower circuit), refuse phantom fills (remain resting for `DAY`, cancel remainder for `IOC`).
    3. **L5 Orderbook Walk (Market & Aggressive Limit):** Walk `levels[0..5]` (asks for `BUY`, bids for `SELL`). At level `i`, stop if `LIMIT` price is violated. Available quantity `avail_i = round_down_lot(floor(level[i].qty * alpha_liq), lot_size)` (minimum `lot_size` if `level[i].qty >= lot_size`). Fill `take_i = min(remaining_qty, avail_i)` at `level[i].price`.
    4. **Convex Overflow Impact (when `remaining_qty > 0` after exhausting all 5 L5 levels on a `MARKET` order):**
       - `overflow_qty = remaining_qty`; `avg_l5_qty = max(lot_size, sum_{i=0..4} level[i].qty)`.
       - **`slippage_bps = min(max_overflow_slippage_bps, base_bps + k * (overflow_qty / avg_l5_qty)^gamma)`**.
       - Compute overflow execution price from `ref_px = level[4].price`:
         - `BUY`: `round_up_tick(ref_px * (10_000 + slippage_bps) / 10_000, tick_size)` (clamped `<= upper_circuit`).
         - `SELL`: `round_down_tick(ref_px * (10_000 - slippage_bps) / 10_000, tick_size)` (clamped `>= lower_circuit`).
       - Stamp `FillFlags::OVERFLOW_L5_EST` on the fill record.
    5. **Passive Limit Queue Model (`q_ahead` + Trade Depletion + Cancellation Probability):**
       - On arrival at resting price `P_lim`: if matching level `i`, `q_ahead = floor(level[i].qty * q_init_fraction)`; if improving best quote, `q_ahead = 0`; if deeper than level 4, `q_ahead = floor(sum_{0..4} level[i].qty * q_deep_multiplier)`.
       - On each tick with `dV = max(0, tick.volume - prev_tick.volume)`:
         - *Price-Through:* If `BUY` and `tick.asks[0].price < P_lim` (or `SELL` and `tick.bids[0].price > P_lim`), fill immediately up to available opposite depth / `dV`.
         - *At-Price Depletion (`tick.ltp == P_lim`):* `trade_dep = floor(dV * trade_through_alpha)`. Estimate non-trade cancellations `d_depth = max(0, prev_level_qty - curr_level_qty - dV)` and `cancel_dep = floor(d_depth * p_cancel_ahead)` (deterministic expectation by default, or seeded binomial draw when `oms_sim_stochastic_queue == true`). Update `q_ahead_new = max(0, q_ahead - trade_dep - cancel_dep)`. Any excess volume beyond `q_ahead` fills our order in whole `lot_size` multiples at exact `P_lim`.

- **`FR-C02-08` — Weekly Self-Calibration Loop:**
  - *Inputs:* Trailing `oms_cal_window_days` (default `28` trading days) of live C08 fills paired with L5 snapshots at decision time, grouped by `(exchange, segment, liquidity_bucket)`.
  - *Processing Logic:* Scheduled every Saturday at `06:00 IST` via [C11](C11_resumable_job_workflow_engine.md) (never mid-day). Require `>= oms_cal_min_fills` (`50`) live fills per bucket. Minimize bounded Huber objective over `theta = (base_bps, k, gamma, alpha_liq, trade_through_alpha, p_cancel_ahead)`:
    `L(theta) = 0.60 * Huber_10bps(IS_sim(theta) - IS_live) + 0.25 * Huber_0.5(ln(1 + t_sim) - ln(1 + t_live)) + 0.15 * (pf_sim - pf_live)^2 + 0.05 * ||theta - theta_prev||_2^2`
    Clamp every parameter to hard bounds (`base_bps: [0.5..50.0]`, `k: [1.0..150.0]`, `gamma: [1.0..2.5]`, `alpha_liq: [0.40..1.00]`, `trade_through_alpha: [0.30..1.00]`, `p_cancel_ahead: [0.05..0.80]`) and cap step change to `<= 25%` per weekly cycle.
  - *Outputs:* New immutable row in `oms_sim_calibration` (`status = PENDING_REVIEW` by default; active C04/C17 campaigns pin an immutable `calibration_version`).

- **`FR-C02-09` — High-Speed Parallel Backtest & Optimization Runner:**
  - *Inputs:* Shared read-only Arrow/Parquet memory-mapped tick buffers ([C13](C13_medallion_data_pipeline.md)), parameter grid/Sobol/Bayesian/WFO schedule, pinned `calibration_version`, and `OmsStateStore::InMemory`.
  - *Processing Logic:* Fan out isolated C09+C02 runs across CPU cores via `rayon` with zero DB/NATS I/O, emitting exact tearsheets (CAGR, Sharpe, Sortino, Calmar, Max DD, Profit Factor, fee drag, slippage drag, `OVERFLOW_L5_EST` fill count, and peak-margin breach count).

- **`FR-C02-10` — Signed Inbound Webhooks (`app-webhooks`) & Paper DB Isolation:**
  - *Inputs:* HTTPS `POST /api/v1/webhooks/oms/{source_id}` from TradingView, Chartink, or operator scripts.
  - *Processing Logic:* Verify `X-TrueFill-Signature` (`HMAC-SHA256(secret, "{ts}.{raw_body}")`), enforce strict **`±30s`** timestamp replay window (`|now_utc_sec - X-TrueFill-Timestamp| <= 30`), deduplicate `X-TrueFill-Delivery-Id` in Valkey `tf:c02:webhook:seen:{source_id}:{delivery_id}` (TTL `600s`), validate strict JSON schema, and route through C09 (`C19 -> C16 -> C03 -> C18 -> C02`). Enforce **100% Analyzer (Paper) DB isolation** via `mode IN ('LIVE', 'PAPER')` discriminator on all OMS tables, separate `oms_paper_capital_ledger`, and compile-time/runtime separation ensuring `Paper` is denied OpenBao access to `secret/truefill/c01/brokers/*` and `secret/truefill/c01/sessions/*`.

- **`FR-C02-11` — Live Execution Hardening Suite (`MPP`, `Disaster SL-L`, Chase Ladder, `OTR 35:1`, Slippage Breaker & Reconnect Barrier):**
  - Specified in full inside [SUB-C02-C05-C17-EXEC-RL](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md):
    1. **Mandatory Collared Marketable Limit (`MPP`):** ZERO blind `MARKET` orders sent live (SEBI retail algo compliant); collar = `max(tick*2, min(spread*2, ltp*mpp_bps/10000))`.
    2. **Exchange-Resident `Disaster SL-L` Mirror (`oms_disaster_sl_links`):** Attaches server-side `SL-L` covering `100%` of every live open position with exact trigger-to-limit buffer, **`RACE-21`** atomic Cancel-or-Replace double-exit proof, and **`RACE-22`** monotonic `sl_resize_seq` partial-fill resize ordering.
    3. **Deterministic Partial-Fill Chase Ladder:** Max `3` steps (`1.5 s` / `3.0 s` / `abort-or-flatten`), bounded by `max_chase_bps` and OTR budget.
    4. **SEBI `OTR` Hard Brake (`35:1` cap):** Tracks `oms_otr_and_slippage_guards` with exact options `±40%` LTP or `±₹20` exemption tracking; blocks new openings/modifies at `>= 35.0` while preserving exits.
    5. **Orphan-Hedge Unwind, 4-Step Disconnect Reconnect Barrier & Realized Slippage Circuit Breaker:** Reverse short-first / `5 s` dust flatten timeout; 4-step reconnect barrier (`pause -> verify EXEC_HOT/QUORUM_PEER/LiveBrokerAccountState -> reconcile Ambiguous + Disaster SL-L -> resume`); trips at `2.5×` rolling `5`-fill median slippage OR `3` consecutive rejects logging to `oms_execution_incident_log` + C12 `P1`; NTP skew `> 250 ms` warn / `> 1,000 ms` hard block.

### 2.2 Non-Functional Requirements & SLA Table (`NFR-C02-*`)
| ID | Metric | Target SLA | Measurement / Gate |
|---|---|---|---|
| `NFR-C02-01` | Hot-path OMS FSM transition latency | `< 5 µs` p99, `< 15 µs` p99.9 | Criterion micro-benchmark |
| `NFR-C02-02` | L5 Simulator replay throughput (single P-core) | `>= 1,500,000` ticks/sec | Criterion benchmark on 5M-tick Gold file |
| `NFR-C02-03` | Heap allocations per `TickL5` in simulator hot loop | `0` allocations | `dhat` / custom global allocator test |
| `NFR-C02-04` | Duplicate live orders on crash/timeout/webhook retry | `0` | C20 chaos fault-injection suite |
| `NFR-C02-05` | Post-calibration Implementation Shortfall median error | `<= 15%` vs live C08 fills | Weekly C11 calibration validation report |
| `NFR-C02-06` | Paper vs Live database/credential isolation | `100%` isolated | Integration & OpenBao policy tests |
| `NFR-C02-07` | Webhook HMAC verification + schema parse latency | `< 2 ms` p99 | `api-gateway` load test |

### 2.3 Configuration & Tuning Reference
| Exact Key Name | Type | Default | Unit | Valid Range | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `oms.split.min_pace_ms` | `u64` | `120` | ms | `[50..5000]` | Clamped to `50` at config load if lower; rejects startup if `> 5000`. |
| `oms.split.safety_margin_ms` | `u64` | `20` | ms | `[0..1000]` | Added to `ceil(1000 / broker_ops_cap)` before pacing timer. |
| `oms.split.wait_for_prev_ack` | `bool` | `false` | flag | `true\|false` | When `true`, slice `k+1` waits for slice `k` `Acked` AND timer. |
| `oms.hedge.confirm_timeout_ms` | `u64` | `3000` | ms | `[500..30000]` | On expiry, scales Tier-2 short lots to `floor` of filled Tier-1 ratio; cancels unfilled Tier-1. |
| `oms.hedge.unwind_on_zero_short` | `bool` | `false` | flag | `true\|false` | When `true` and scaled Tier-2 lots equal `0`, immediately exits filled Tier-1 dust. |
| `oms.options.ref_price_source` | `enum` | `UNDERLYING_FUT_MID` | enum | `UNDERLYING_FUT_MID\|INDEX_SPOT_LTP` | Invalid enum string fails startup validation immediately. |
| `oms.options.allow_otm_snap` | `bool` | `true` | flag | `true\|false` | When `false`, missing exact strike rejects order with `StrikeNotListed`. |
| `oms.stp.mode` | `enum` | `NET_INTERNALLY` | enum | `NET_INTERNALLY\|CANCEL_RESTING\|REJECT_INCOMING` | Falls back from `NET_INTERNALLY` to `CANCEL_RESTING` if product types (`MIS`/`NRML`) differ. |
| `oms.approval.auto_notional_cap_paise` | `i64` | `50_000_000` | paise (`₹5L`) | `[0..10_000_000_000]` | `0` forces ALL live orders to `PendingApproval`; `>` cap parks order for operator approval. |
| `oms.approval.timeout_secs` | `u64` | `60` | secs | `[5..900]` | On exact expiry, transitions `PendingApproval -> Expired` and releases C03 margin. |
| `oms.ambiguous.recon_poll_ms` | `u64` | `1500` | ms | `[500..10000]` | Polls C01 `order_book` every interval up to `oms.ambiguous.max_polls` (`10`) before P0 alert. |
| `oms.sim.rtt_mode` | `enum` | `EMPIRICAL_HISTOGRAM` | enum | `FIXED\|EMPIRICAL_HISTOGRAM` | Falls back to `FIXED` if empirical CDF has `< 20` samples. |
| `oms.sim.fixed_rtt_ms` | `u64` | `35` | ms | `[1..2000]` | Minimum `1 ms` enforced (`0 ms` forbidden to prevent zero-latency fantasy fills). |
| `oms.sim.overflow_base_bps` | `f64` | `5.0` | bps | `[0.5..50.0]` | Applied only when `MARKET` order overflows all 5 visible depth levels. |
| `oms.sim.overflow_k` | `f64` | `12.0` | coeff | `[1.0..150.0]` | Multiplies `(overflow_qty / avg_l5_qty)^gamma`. |
| `oms.sim.overflow_gamma` | `f64` | `1.5` | exp | `[1.0..2.5]` | Values `< 1.0` rejected at startup (impact must be linear or strictly convex). |
| `oms.sim.max_overflow_slippage_bps` | `f64` | `500.0` | bps | `[25.0..2000.0]` | Hard ceiling on simulated overflow slippage before circuit-band clamp. |
| `oms.sim.alpha_liq` | `f64` | `1.0` | ratio | `[0.40..1.00]` | Fraction of displayed L5 level qty assumed genuinely fillable. |
| `oms.sim.q_init_fraction` | `f64` | `1.0` | ratio | `[0.0..1.0]` | `1.0` places passive limit at strict back of visible queue. |
| `oms.sim.q_deep_multiplier` | `f64` | `1.5` | ratio | `[1.0..5.0]` | Multiplier over total L5 depth for orders placed deeper than level 4. |
| `oms.sim.trade_through_alpha` | `f64` | `1.0` | ratio | `[0.30..1.00]` | Fraction of at-price volume `dV` credited to queue depletion. |
| `oms.sim.p_cancel_ahead` | `f64` | `0.35` | prob | `[0.05..0.80]` | Share of non-trade depth drops credited to cancellations ahead of our order. |
| `oms.sim.stochastic_queue` | `bool` | `false` | flag | `true\|false` | `false` uses deterministic expectation; `true` uses seeded `ChaCha8Rng` binomial draw. |
| `oms.cal.window_days` | `u16` | `28` | days | `[7..90]` | Trailing trading days included in weekly Saturday calibration fit. |
| `oms.cal.min_fills` | `u32` | `50` | fills | `[20..500]` | Buckets below `min_fills` retain prior `calibration_version` unchanged. |
| `oms.cal.max_step_pct` | `u8` | `25` | % | `[5..50]` | Max relative change allowed per parameter per weekly refit. |
| `oms.webhook.replay_window_secs` | `u64` | `30` | secs | `[5..120]` | Rejects any webhook with `|now_utc - header_ts| > 30s` with HTTP `401`. |
| `oms.webhook.dedup_ttl_secs` | `u64` | `600` | secs | `[60..86400]` | Valkey TTL for `X-TrueFill-Delivery-Id` idempotency key. |

---

## 3. Out of Scope

| Excluded Responsibility | Owning Component | Architectural Boundary Rationale |
|---|---|---|
| Broker HTTP/WS protocols, TOTP/OAuth login, static egress IP, OPS token buckets | [C01 Broker Gateway](C01_broker_gateway_market_data.md) | C02 emits broker-agnostic commands; C01 translates to the 3 segment-locked APIs: Dhan (`1`, NFO/BFO), Zerodha (`2`, NSE/BSE Cash EQ), and Fyers (`3`, MCX COM). |
| SPAN + Exposure margin math, 50:50 collateral check, F&O ban list, statutory fee calculation | [C03 RMS & SPAN](C03_indian_rms_span_charges.md) | C02 calls C03 pre-trade and on fill; C02 never computes margins or STT independently. |
| Strategy signal discovery, indicators, and ML sizing probabilities | [C04 Strategy](C04_automated_strategy_discovery.md), [C05 ML](C05_strategy_ml_runtime_management.md) | C02 executes approved intents; it never invents directional alpha. |
| Pyramiding, scale-out runners, and option leg rolling rules | [C07 Position Mgmt](C07_position_management.md) | C07 decides *when* to roll or pyramid and submits a basket/smart intent to C02. |
| Long-term trade journaling, post-exit counterfactuals, and RL reward store | [C08 Decision Ledger](C08_decision_ledger_post_exit_rl.md) | C02 emits `OmsEvent`s; C08 persists enriched snapshots and computes counterfactuals. |
| Bi-temporal lot size, freeze qty, tick size, and exchange calendar storage | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | C02 queries immutable C10 `as_of(ts)` snapshots; it never hardcodes contract rules. |
| User capital caps, drawdown limits, cool-offs, and anti-tilt locks | [C16 User Constraints](C16_user_constraints_policy_engine.md) | C16 gates intents before C02 transitions `Created -> RiskChecked`. |
| Signed Ed25519 promotion certificates per `(Strategy × Broker)` | [C18 Lifecycle Gates](C18_lifecycle_broker_approval_gates.md) | C18 authorizes live dispatch; C02 stamps `cert_hash` onto every live order. |
| Nanosecond `AtomicBool` kill latch & independent Dead-Man's Watchdog | [C19 Kill Switch](C19_failsafe_kill_switch.md) | C19 overrides C02 immediately and calls C02's hedge-safe `CloseAll` during `FLATTEN_ALL`. |
| Annual Indian ITR FIFO Schedule CG/112A & ICAI F&O tax accounting | [C21 Tax Engine](C21_indian_itr_tax_accounting.md) | C21 consumes external (non-virtual) fills from C02/C08 and reconciles broker contract notes. |

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Explicit Precondition | Startup / Runtime Verification Mechanism | Exact Fallback / Action if Violated |
|---|---|---|---|
| `PRE-C02-01` | Every enabled live broker supports attaching an 18-char alphanumeric `broker_tag` and returning it in `order_book`. | Startup capability handshake against `C01::BrokerCapabilities::supports_client_tag` + daily dry-check on sandbox/master metadata. | Refuse to enable that broker account for `Live` mode; emit C12 P0 alert (`BrokerTagUnsupported`). |
| `PRE-C02-02` | Valid C10 rules snapshot (`lot_size > 0`, `freeze_qty >= lot_size`, `tick_size > 0`, `strike_step > 0`) exists for every traded instrument. | Checked on every `OrderIntent` creation via `rules.contract_spec(instrument_key, ts_ns)`. | Reject order immediately (`OmsError::MissingContractSpec`); never default to `lot_size = 1`. |
| `PRE-C02-03` | Live L5 tick snapshot is fresh (`now_ns - tick.recv_ts_ns <= 2_000_000_000` ns) before `OptionsOrder` ATM resolution or STP price clamping. | Checked inside C02 resolver against latest `TickL5` in C09 state. | Reject with `OmsError::StaleMarketData` and fire C12 P1 alert; never resolve ATM against stale prices. |
| `PRE-C02-04` | `Paper` mode process holds zero OpenBao broker-execution credentials. | Startup check asserts `ExecutionMode::Paper` cannot instantiate `LiveBrokerRouter` and verifies OpenBao token policy explicitly denies `secret/truefill/c01/brokers/*` and `secret/truefill/c01/sessions/*` (KV v2 API `secret/data/truefill/c01/brokers/*`, `secret/data/truefill/c01/sessions/*`). | Fatal startup panic (`SecurityIsolationViolation`) before binding ports. |
| `PRE-C02-05` | `oms_virtual_positions` sums match broker actual positions on live startup. | C09 startup reconciliation checks `sum_s vpos[s] == broker_pos` per `(broker_account_id, instrument_key)`. | Latch C19 `HALT_NEW_ENTRIES` + C12 P0 alert until operator resolves mismatch. |
| `PRE-C02-06` | All `L5MatchingSimulator` calibration parameters satisfy configured `[min..max]` invariants. | Validated by `SimCalibration::validate()` on load from DB or config file. | Reject invalid calibration row; fall back to previous verified `calibration_version` and fire C12 P1 alert. |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All v1 functional requirements (`FR-C02-01` through `FR-C02-10`), the complete 11-state FSM transition matrix, `client_order_id` encoding, all five smart execution primitives, SEBI STP double-entry netting equations, L5 orderbook walk + convex impact + passive queue + RTT delay equations, weekly self-calibration objective/bounds, Paper DB isolation, and inbound webhook HMAC schemas are **100% specified with zero omissions**.

### 5.2 Full v1 Scope Confirmation (Zero Deferrals)
All live execution hardening primitives — mandatory collared **`MPP`** limits (zero blind `MARKET`), exchange-resident **`Disaster SL-L`** mirrors (`oms_disaster_sl_links`, `RACE-21`/`RACE-22`), 3-step chase ladder, **SEBI `OTR 35:1` hard brake** (`oms_otr_and_slippage_guards`), orphan-hedge unwind, 4-step disconnect reconnect barrier, realized slippage circuit breaker (`oms_execution_incident_log`), and self-calibrating L5 matching — are **100% in v1 scope with zero deferrals**. `ExecutionRouter`, `ParentBasketKind`, and `ExecutionVenue` remain clean trait hooks inside `crates/tf-oms` for extensibility.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crate & Module Layout
```text
crates/tf-oms/
├── Cargo.toml                  # Zero tokio/sqlx/reqwest deps; pure no_io hot core
├── src/
│   ├── lib.rs                  # Public facade: OmsEngine, OrderCommand, OmsEvent
│   ├── fsm.rs                  # 11-state OrderState enum & pure transition table
│   ├── id.rs                   # client_order_id + 18-char broker_tag bijective codec
│   ├── primitives/
│   │   ├── smart.rs            # PlaceSmartOrder delta resolver
│   │   ├── split.rs            # Freeze-qty SplitOrder slicer & pacer
│   │   ├── options.rs          # ATM/ITM/OTM OptionsOrder strike resolver
│   │   ├── basket.rs           # HedgeFirstBasket Tier-1/Tier-2 proportional scaler
│   │   └── synthetic.rs        # Server-side OCO, Bracket, Trailing SL manager
│   ├── stp.rs                  # SEBI STP cross-detector & double-entry virtual netting
│   ├── simulator/
│   │   ├── mod.rs              # L5MatchingSimulator implementing ExecutionVenue
│   │   ├── book_walk.rs        # L5 walk + convex overflow slippage math
│   │   ├── queue.rs            # Passive limit q_ahead depletion & cancellation model
│   │   ├── rtt_queue.rs        # Seeded empirical/fixed RTT delay min-heap
│   │   └── calibrate.rs        # Weekly Huber-loss parameter optimizer & bounds guard
│   ├── ports.rs                # ExecutionVenue, OmsStateStore, ApprovalSink traits
│   └── webhook_schema.rs       # Strict serde schema for app-webhooks ingestion
```

### 6.2 Core Rust Structs, Enums & Traits (Types, Units & Invariants)
  - **Canonical Shared Types (`tf-core`):** Fixed-point `Price(i64)` (`₹1.00 = 10_000`, `₹0.05 = 500`, `₹0.01 = 100`); monetary totals `Paise(i64)` (`₹1.00 = 100`); canonical `InstrumentId` `{EXCHANGE}:{UNDERLYING}:{SEGMENT}:{EXPIRY_YYYYMMDD|PERP}:{STRIKE_1E4|0}:{EQ|FUT|CE|PE}` interned to `InstrumentKey(u64)`; `TickL5` (`#[repr(C, align(128))]`); `Provenance` (`LIVE_REAL = 1`, `HIST_REAL = 2`, `BACKFILL_SYNTH = 3`, `FULL_SYNTH = 4`); `BrokerId` (`Dhan = 1` [NFO/BFO], `Zerodha = 2` [NSE/BSE Cash EQ], `Fyers = 3` [MCX COM], `Sim = 255`); canonical `OrderIntent` (`Opening = 0`, `ScaleIn = 1`, `RiskReducing = 2`, `EmergencyFlatten = 3`). Automated outbound dispatch strictly requires the **`IntradayMisOrder`** typestate (`ARCH-14`, `product_type = 'MIS'`, zero automated `NRML`/`CNC`/`MTF`/`BTST` orders, zero CAS/auction/PCA entries). Every live `OrderIntent::Opening`/`ScaleIn` dispatch depends on C03's `08:45 IST` `premarket_broker_risk_plans` (`RACE-25`) + synchronous `LiveBrokerAccountState` (`<= 5 s` freshness; `> 30 s` fails closed with `BlockReason::StaleBrokerCapital` — zero assumed `deployable_capital_paise`) and C16's Top-20 Ranked Conviction Allocator (`MAX_CANDIDATE_IDEAS_PER_BROKER = 20`, `min_conviction_bps = 7_500`, `RACE-26`, superseding `ADR-C16-04`). Unified token-bucket rate limiting (`rate_limit_simulation_profiles` / `rate_limit_audit_snapshots`) enforces identical Zerodha (`10 ord/s`, `3 hist/s`, `1 quote/s`), Dhan (`10 ord/s`, `20 non-trade/s`, `250/min`, `1,000/hr`, `7,000/day`), Fyers (`10 ord/s`, `200/min` Std / `500/min` Prime, `100k/day` / `500k/day`, `80%` guard vs 3-breach/day ban), and SEBI (`< 10 ord/s`, `OTR <= 35:1` hard / `<= 20:1` target) limits across Backtest, `C05` ML training, Paper, and Live.

```rust
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum OrderIntent { Opening = 0, ScaleIn = 1, RiskReducing = 2, EmergencyFlatten = 3 }

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u8)]
pub enum OrderState {
    Created = 0, RiskChecked = 1, PendingApproval = 2, Submitted = 3, Ambiguous = 4,
    Acked = 5, PartiallyFilled = 6,
    Filled = 7, Cancelled = 8, Rejected = 9, Expired = 10, // Terminal states
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum ExecutionMode { Live = 1, Paper = 2, Backtest = 3, Optimize = 4 }

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum InflightOp { PendingModify { new_limit: Price, new_qty: u32, req_ts_ns: i64 }, PendingCancel { req_ts_ns: i64 } }

#[derive(Clone, Debug)]
pub struct OrderRecord {
    pub order_id: u128, pub parent_basket_id: Option<u128>,     // UUIDv7 monotonic keys
    pub client_order_id: [u8; 22], pub broker_tag: [u8; 18],    // "TF-L-20456-01-00000042" <-> "TFL204560100000042"
    pub broker_order_id: Option<String>,                        // Assigned by C01 on Ack
    pub strategy_id: u32, pub broker_account_id: u16, pub broker_id: BrokerId, pub mode: ExecutionMode,
    pub intent: OrderIntent,                                    // Opening | ScaleIn | RiskReducing | EmergencyFlatten
    pub instrument_key: InstrumentKey, pub side: Side, pub order_type: OrderType, pub product: Product, pub validity: Validity,
    pub qty: u32, pub filled_qty: u32,                          // Invariants: qty > 0, qty % lot == 0, filled_qty <= qty
    pub limit_price: Price, pub avg_fill_price: Price,          // Fixed-point Price(i64) * 10_000 (0 for Market)
    pub state: OrderState, pub inflight_op: Option<InflightOp>,
    pub cert_hash: [u8; 32], pub reserved_margin_paise: Paise,  // BLAKE3 of 283B C18 TRUEFILL-CERT-V1 payload; Paise(i64) margin
    pub created_ts_ns: i64, pub updated_ts_ns: i64,
}

#[derive(Copy, Clone, Debug)]
pub struct SimCalibration {
    pub version: u32, pub base_bps: f64, pub k: f64, pub gamma: f64, pub alpha_liq: f64,
    pub q_init_fraction: f64, pub trade_through_alpha: f64, pub p_cancel_ahead: f64, pub max_overflow_slippage_bps: f64,
}

pub trait ExecutionVenue {
    fn submit(&mut self, order: &OrderRecord, now_ns: i64) -> VenueDispatchResult;
    fn modify(&mut self, order: &OrderRecord, new_price: Price, new_qty: u32, now_ns: i64) -> VenueDispatchResult;
    fn cancel(&mut self, order: &OrderRecord, now_ns: i64) -> VenueDispatchResult;
}
```

### 6.3 Storage, Cache & Messaging Contracts (PostgreSQL 17 DDL, Valkey Keys, NATS Subjects)
```sql
CREATE TABLE oms_baskets (
    basket_id UUID PRIMARY KEY, mode TEXT NOT NULL CHECK (mode IN ('LIVE','PAPER')),
    kind TEXT NOT NULL CHECK (kind IN ('HEDGE_FIRST','SPLIT_FREEZE','OCO','BRACKET','CLOSE_ALL')),
    strategy_id INTEGER NOT NULL, broker_account_id SMALLINT NOT NULL,
    hedge_ratio_num BIGINT NOT NULL DEFAULT 0 CHECK (hedge_ratio_num >= 0),
    hedge_ratio_den BIGINT NOT NULL DEFAULT 1 CHECK (hedge_ratio_den > 0),
    status TEXT NOT NULL CHECK (status IN ('ACTIVE','COMPLETED','PARTIAL','CANCELLED','FAILED')),
    created_ts_ns BIGINT NOT NULL
);

CREATE TABLE oms_orders (
    order_id UUID PRIMARY KEY, mode TEXT NOT NULL CHECK (mode IN ('LIVE','PAPER')),
    client_order_id CHAR(22) NOT NULL UNIQUE, broker_tag CHAR(18) NOT NULL UNIQUE,
    broker_order_id TEXT, parent_basket_id UUID REFERENCES oms_baskets(basket_id),
    strategy_id INTEGER NOT NULL, broker_account_id SMALLINT NOT NULL,
    broker_id SMALLINT NOT NULL CHECK (broker_id IN (1,2,3,255)),
    instrument_id TEXT NOT NULL, instrument_key BIGINT NOT NULL,
    order_intent TEXT NOT NULL CHECK (order_intent IN ('OPENING','SCALE_IN','RISK_REDUCING','EMERGENCY_FLATTEN')),
    side TEXT NOT NULL CHECK (side IN ('BUY','SELL')),
    order_type TEXT NOT NULL CHECK (order_type IN ('MARKET','LIMIT','SL','SLM')),
    product TEXT NOT NULL CHECK (product IN ('MIS','NRML','CNC','MTF')),
    validity TEXT NOT NULL CHECK (validity IN ('DAY','IOC')),
    qty INTEGER NOT NULL CHECK (qty > 0),
    filled_qty INTEGER NOT NULL DEFAULT 0 CHECK (filled_qty >= 0 AND filled_qty <= qty),
    limit_price_1e4 BIGINT NOT NULL CHECK (limit_price_1e4 >= 0),
    avg_fill_price_1e4 BIGINT NOT NULL DEFAULT 0 CHECK (avg_fill_price_1e4 >= 0),
    state TEXT NOT NULL CHECK (state IN ('CREATED','RISK_CHECKED','PENDING_APPROVAL','SUBMITTED','AMBIGUOUS',
                                         'ACKED','PARTIALLY_FILLED','FILLED','CANCELLED','REJECTED','EXPIRED')),
    cert_hash BYTEA NOT NULL CHECK (octet_length(cert_hash) = 32),
    reserved_margin_paise BIGINT NOT NULL DEFAULT 0 CHECK (reserved_margin_paise >= 0),
    routing_policy TEXT NOT NULL DEFAULT 'DESIGNATED_EXCHANGE',
    created_ts_ns BIGINT NOT NULL, updated_ts_ns BIGINT NOT NULL
);
CREATE INDEX idx_oms_orders_active ON oms_orders (mode, broker_account_id, instrument_key)
    WHERE state IN ('SUBMITTED','AMBIGUOUS','ACKED','PARTIALLY_FILLED','PENDING_APPROVAL');
CREATE UNIQUE INDEX idx_oms_orders_broker_uid ON oms_orders (mode, broker_account_id, broker_order_id)
    WHERE broker_order_id IS NOT NULL;

CREATE TABLE oms_fills (
    fill_id UUID PRIMARY KEY, mode TEXT NOT NULL CHECK (mode IN ('LIVE','PAPER')),
    order_id UUID NOT NULL REFERENCES oms_orders(order_id), broker_account_id SMALLINT NOT NULL,
    broker_fill_id TEXT NOT NULL, is_virtual_netting BOOLEAN NOT NULL DEFAULT FALSE, -- TRUE => C03 ₹0 charge; C08 tax feed & C21 filter FALSE
    counterparty_fill UUID REFERENCES oms_fills(fill_id),
    qty INTEGER NOT NULL CHECK (qty > 0), price_1e4 BIGINT NOT NULL CHECK (price_1e4 > 0),
    l5_mid_at_sig_1e4 BIGINT NOT NULL CHECK (l5_mid_at_sig_1e4 >= 0),
    slippage_paise BIGINT NOT NULL, fill_flags SMALLINT NOT NULL DEFAULT 0,
    charge_total_paise BIGINT NOT NULL CHECK (charge_total_paise >= 0), ts_ns BIGINT NOT NULL,
    UNIQUE (mode, broker_account_id, broker_fill_id)
);

CREATE TABLE oms_virtual_positions (
    mode TEXT NOT NULL CHECK (mode IN ('LIVE','PAPER')), broker_account_id SMALLINT NOT NULL,
    strategy_id INTEGER NOT NULL, instrument_key BIGINT NOT NULL,
    product TEXT NOT NULL CHECK (product IN ('MIS','NRML','CNC','MTF')),
    net_qty BIGINT NOT NULL DEFAULT 0, cost_paise BIGINT NOT NULL DEFAULT 0,
    realized_paise BIGINT NOT NULL DEFAULT 0, updated_ts_ns BIGINT NOT NULL,
    PRIMARY KEY (mode, broker_account_id, strategy_id, instrument_key, product)
);

CREATE TABLE oms_paper_capital_ledger (
    entry_id UUID PRIMARY KEY, paper_account_id SMALLINT NOT NULL,
    cash_paise BIGINT NOT NULL, margin_used_paise BIGINT NOT NULL CHECK (margin_used_paise >= 0),
    realized_pnl_paise BIGINT NOT NULL, reason TEXT NOT NULL, ts_ns BIGINT NOT NULL
);

CREATE TABLE oms_sim_calibration (
    calibration_version SERIAL PRIMARY KEY, exchange TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    segment TEXT NOT NULL CHECK (segment IN ('CM','FO','CDS','COMM')),
    liquidity_bucket TEXT NOT NULL CHECK (liquidity_bucket IN ('HIGH','MED','LOW')),
    params_json JSONB NOT NULL, sample_fills INTEGER NOT NULL CHECK (sample_fills >= 20),
    median_is_err_pct NUMERIC(6,2) NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('PENDING_REVIEW','ACTIVE','ARCHIVED','REJECTED')),
    fitted_at TIMESTAMPTZ NOT NULL DEFAULT NOW(), approved_by TEXT
);
```

- **Valkey Keys (`tf:c02:*`):**
  - `tf:c02:webhook:seen:{source_id}:{delivery_id}` — value `"1"`, TTL `600s` (replay/dedup guard).
  - `tf:c02:approval:queue:{mode}` — Hash of `order_id -> serialized ApprovalCard` for instant UI Action Center hydration.
  - `tf:c02:cal:active:{exchange}:{segment}:{bucket}` — cached active `SimCalibration` JSON.
- **NATS Subjects (`tf.oms.*`):**
  - *Publishes:* `tf.oms.events.{mode}` (on every FSM state change, fill, virtual netting event, and approval request; `mode` = `live|paper`).
  - *Consumes (via C09 shell):* `tf.ticks.l5.*`, `tf.broker.updates.*`, `tf.oms.approval.cmd.{mode}` (operator Approve/Reject commands from `api-gateway` or C12 Telegram bot), `tf.oms.webhook.in` (verified, deduplicated webhook intents from `api-gateway`).
- **OpenBao Paths & Isolation Policy:**
  - `Paper` mode OpenBao policy explicitly **denies** `secret/truefill/c01/brokers/*` and `secret/truefill/c01/sessions/*` (KV v2 API `secret/data/truefill/c01/brokers/*`, `secret/data/truefill/c01/sessions/*`).
  - Inbound webhook HMAC signing secrets reside under `secret/truefill/c02/webhooks/{source_id}` (KV v2 API `secret/data/truefill/c02/webhooks/{source_id}`).

### 6.4 Internal & OpenAPI 3.1 Interfaces
- **Webhook Ingress (`POST /api/v1/webhooks/oms/{source_id}`):**
  - Required Headers: `X-TrueFill-Timestamp` (UTC epoch secs, verified `|now - ts| <= 30`), `X-TrueFill-Signature` (`sha256=<64-hex>`), `X-TrueFill-Delivery-Id` (UUIDv4).
  - Strict JSON Payload (`additionalProperties: false`):
    ```json
    { "schema_version": 1, "strategy_id": 42, "broker_account_id": 1, "mode": "LIVE",
      "action": "SMART_ORDER", "instrument_id": "NFO:NIFTY:FO:20261231:245000000:CE",
      "target_net_qty": -150, "order_type": "LIMIT", "limit_price_1e4": 1425000,
      "product": "NRML", "validity": "DAY", "signal_ts_ns": 1798350600000000000, "tag": "tv_ic_entry" }
    ```
  - Responses: `202 Accepted` (`{ "order_id": "...", "state": "PENDING_APPROVAL|SUBMITTED" }`), `400 Bad Request` (schema/lot/instrument invalid), `401 Unauthorized` (bad HMAC or `|delta_t| > 30s`), `409 Conflict` (duplicate `X-TrueFill-Delivery-Id`).
- **Action Center & Calibration APIs (`api-gateway`):**
  - `GET /api/v1/oms/{mode}/approvals` (active `PendingApproval` cards + live L5 mid) | `POST /api/v1/oms/{mode}/approvals/{order_id}/decide` (`APPROVE|REJECT` + `reason`).
  - `GET /api/v1/oms/{mode}/orders?state=&strategy_id=` (paginated blotter) | `POST /api/v1/oms/calibration/{version}/approve` (activates weekly `PENDING_REVIEW` calibration in `app-audit`).

### 6.5 Cross-Cluster Integration & Handshake Matrix

| Peer Component | Direction | Exact Contract / Subject / Interface | Payload & Key Invariants | Latency Budget | Failure Propagation |
|---|---|---|---|---|---|
| **[C09 Kernel](C09_unified_deterministic_kernel.md)** | Host Loop (Stages 3 & 10b) | Pure `crates/tf-oms` embedded inside `step()`; emits `tf.oms.events.{mode}` | Runs `C02(In)` before signals and `C02(Out)` after `C19 -> C16 -> C03 -> C18` gates | **`< 5 µs`** FSM (within `< 10 µs` C09 core) | `IllegalTransition` triggers C12 P1; `Created`/`Submitted` WAL write precedes any C01 I/O |
| **[C01 Broker Gateway](C01_broker_gateway_market_data.md)** | Downstream / Upstream | `LiveBrokerRouter` via `outbound_exec` SPSC ring; consumes `tf.broker.updates.*` & `tf.ticks.l5.*` | 18-char `broker_tag`, `client_order_id`, REST `order_book`/`trade_book`/`positions` recon | `< 1 µs` ring push (excl. broker RTT) | HTTP timeout transitions `Submitted -> Ambiguous` (zero blind retries; polls `order_book` every `1_500 ms`) |
| **[C10 Market Rules](C10_bitemporal_market_rules_ledger.md)** | Upstream | `Arc<RulesSnapshot>` `as_of(ts)` passed via `C09::Kernel::new()` | `lot_size`, `freeze_qty`, `tick_size`, `strike_step`, circuit bands | `< 100 ns` lookup | Missing contract spec immediately rejects order (`MissingContractSpec`) |
| **[C16 User Constraints](C16_user_constraints_policy_engine.md)** | Upstream (Stage 8) | `ConstraintDecision` (`Allow \| ClampQty \| RequireApproval \| Block`) | `OrderIntent::{Opening, ScaleIn, RiskReducing, EmergencyFlatten}`; Action Center TTL | **`< 5 µs`** | `ClampQty` floors to C10 lot multiple; `RequireApproval` parks in `PendingApproval` |
| **[C03 RMS & SPAN](C03_indian_rms_span_charges.md)** | Bidirectional (Stage 9) | Pre-trade `RiskDecision` + post-fill `ChargeBreakdown` | Margin reserve/release; **`is_virtual_netting = true` books `₹0` statutory charge** | **`< 20 µs`** pre-trade gate | Reject releases margin cleanly; hedge-close guard blocks unhedged long-leg close |
| **[C18 Approval Gates](C18_lifecycle_broker_approval_gates.md)** | Upstream (Stage 10a) | `CertCache::authorize()` (`PromotionCert` 283B `TRUEFILL-CERT-V1`) | Stamps `cert_hash` (pinning `strategy_ir_hash`, `ml_model_hash`, `position_mgmt_hash`, `kernel_version`; dossier binds `dataset_snapshot_hash`/`rules_snapshot_hash`) | **`< 200 ns`** | Missing/revoked/drifted cert blocks `Opening`/`ScaleIn` while permitting `RiskReducing` exits |
| **[C19 Kill Switch](C19_failsafe_kill_switch.md)** | Upstream (Stage 1) | `WatchdogShmRegion` `/tf_kill_watchdog_v1` & `OrderIntent::EmergencyFlatten` | Invokes C02 hedge-safe `CloseAll` (`Short Options -> Fut/EQ -> Long Hedges`) | **`< 10 ns`** latch | `CANCEL_ALL`/`FLATTEN_ALL` preempts all new submissions immediately |
| **[C08 Ledger](C08_decision_ledger_post_exit_rl.md) & [C21 Tax](C21_indian_itr_tax_accounting.md)** | Downstream | `oms_fills`, `oms_virtual_positions`, NATS `tf.ledger.events` / `tf.ledger.tax.live_fills` | C08 records all fills for per-strategy PnL; **C08 tax export & C21 strictly filter `mode = 'LIVE' AND is_virtual_netting = false`** | `< 1 µs` SPSC emit | C08/Postgres slowdown isolated to `outbound_persist`; never stalls `outbound_exec` |
| **[C22 Instrument Screener](C22_autonomous_instrument_screener.md)** | Downstream (Pinning) | Hard pin signal on non-zero `oms_virtual_positions` (`pinned_reason = 'OPEN_POSITION'`, `RACE-20`) | While any live/paper open leg exists for an underlying, C22 cannot demote it below `TIER_A_FULL_L5` (`PENDING_DEMOTION` held until `net_qty == 0`) | Off-hot-path async sync | Demotion blocked fail-closed (`RACE-20`); open positions never lose live L5 feed |

- **Cluster 2B End-to-End Hot-Path Latency Budget Sum:** `C19 (< 10 ns) + C09 pure kernel core incl. C02 (< 10 µs, with C02 FSM < 5 µs) + C16 (< 5 µs) + C03 (< 20 µs) + C18 (< 200 ns) + C08 SPSC (< 1 µs)` = **`< 36.21 µs`** deterministic signal-to-dispatch budget (excluding async remote C05 ML and broker network RTT).

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration
C02 builds strictly on **`rust-app-scaffold v1.2.3`** (Rust `1.100.1`, Edition `2024`, Cargo `resolver = "3"`, `rust-version = "1.95"`; see [Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md), and [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)):

- **Exact Workspace Integration Tree (Domain Core + Hosting Services + Migrations + Fitness Gates):**
  ```text
  crates/tf-oms/                            # #![forbid(unsafe_code)], zero tokio/sqlx/reqwest
  ├── Cargo.toml                            # [lints] workspace = true; deps: tf-core, tf-rules, tf-rms
  └── src/
      ├── lib.rs                            # Facade + canonical module exports (tf_oms::{fsm,smart,split,basket,stp_netting,l5_sim,calibration})
      ├── fsm.rs                            # 11-state OrderState + orthogonal InflightOp
      ├── id.rs                             # Zero-alloc bijective 22-char client_order_id <-> 18-char broker_tag codec
      ├── primitives/{smart,split,options,basket,synthetic}.rs
      ├── stp.rs                            # Re-exported as stp_netting (Cancel-Before-Net RFC-C02-02)
      ├── simulator/{mod,book_walk,queue,rtt_queue,calibrate}.rs  # Re-exported as l5_sim & calibration
      ├── ports.rs                          # ExecutionVenue, OmsStateStore, ApprovalSink traits
      └── webhook_schema.rs                 # Strict serde JSON schema for app-webhooks ingress
  services/trading-engine/src/              # Hosts tf-oms inside C09 P-core step() (com.truefill.trading-engine)
  ├── spsc_bridge.rs                        # 4x SpscRing128 (rtrb 0.3.1 + #[repr(C, align(128))]): outbound_exec (4096) & outbound_persist (32768)
  └── oms_router.rs                         # Swaps LiveBrokerRouter (LIVE) vs L5MatchingSimulator (PAPER)
  services/research-worker/src/backtest.rs  # Parallel rayon shards over shared Arrow buffers (com.truefill.research-worker)
  services/api-gateway/src/routes/oms.rs    # app-webhooks HMAC ingress, Action Center approvals, calibration approve (truefill-api-gateway)
  crates/app-migrations/src/m0011_tf_c02_oms_and_l5_sim.rs  # Anchored at m0011 inside m0007..m0024 (monthly partitioned oms_orders/oms_fills)
  crates/arch-tests/tests/                  # ARCH-01 (determinism), ARCH-02 (forbid unsafe), ARCH-07 (migrations), ARCH-12 (deny/layers)
  ```
- **Pinned `crates.io` OSS Dependencies (`deny.toml`-Verified, Zero Non-OSS Licenses):**
  - `smallvec` (stack-allocated command slices, `0` hot-path heap allocs), `rand_chacha 0.10.1` (C09 Stream `0` `rng_sim_rtt` and Stream `1` `rng_sim_queue`), `blake3 1.8.9` (state/calibration digests), `postcard` (deterministic `TFWL` WAL event encoding via C09), `serde 1.0`, `thiserror 2.0` (`OmsError`, `CodecError`), `rayon` (multi-core backtest/opt fan-out in `tf-research-worker`), `proptest 1.6` (`10_000`-permutation FSM/STP property suite), `criterion 0.8` (`< 5 µs` FSM & `>= 1.5M ticks/s` L5 simulator benchmarks).
  - Cross-thread ring transport uses `rtrb 0.3.1` wrapped in `crates/tf-compute/src/spsc.rs` (`SpscRing128`, `#[repr(C, align(128))]`) — **zero `unsafe` lines in our workspace**.
- **Explicit `rust-app-scaffold v1.2.3` Reuse Anchors:**
  - **Lints & Quarantine:** Inherits `[workspace.lints]` (`unsafe_code = "forbid"`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `await_holding_lock = "deny"`). `crates/arch-tests` enforces `ARCH-01` (zero `SystemTime`/`Instant`/`HashMap`/`tokio` inside `tf-oms`), `ARCH-02` (zero `unsafe`), `ARCH-05` (mandatory `app-pools`), `ARCH-06` (`observe_router` + `--dump-openapi` on `api-gateway`), `ARCH-07` (`m0011` up/down reversibility), `ARCH-10` (`SecretString` for webhook HMAC keys), and `ARCH-12` (`cargo deny check`).
  - **Scaffold Crates:** `app-webhooks` (`hmac 0.13` + `sha2 0.11` + `subtle 2.6` constant-time HMAC & `±30 s` window), `app-audit` (immutable Action Center & calibration approval ledger), `app-cache` (`deadpool-redis 0.23` placing `tf:c02:webhook:seen:*` on `truefill-redis-safety` [`noeviction`] and `tf:c02:approval:queue:*` / `tf:c02:cal:active:*` on `truefill-redis-cache` [`allkeys-lru`]), `app-events` (`async-nats 0.53` JetStream `TF_OMS_LEDGER` `DiscardNew`), `app-migrations` (`m0011` at `FACTORY_ANCHOR`), and `app-secrets` (OpenBao `secret/truefill/c02/webhooks/{source_id}`; Paper role strictly denied `secret/truefill/c01/*` plus RLS policy `mode = 'PAPER'` on `oms_orders` in `m0020`).
  - **Scaffold Lifecycle & `S5` Partition Export Rules:** `crates/tf-oms` sets `publish = false` (`S1`, checked by `ARCH-12`); host binaries (`tf-trading-engine`, `tf-research-worker`, `tf-api-gateway`) boot via `app_config::bootstrap_service_config`, drain queues on `app_http::shutdown_signal`, and attach `tracing::Instrument` across async persistence/webhook tasks. Per scaffold seam `S5`, `m0011` pre-creates current + next `2` monthly partitions minimum (initial `T-1..T+3` window on `oms_orders` & `oms_fills`), attaches any emergency `DEFAULT` overflow partition strictly with the temp-table drain pattern (`CREATE TEMP TABLE _t (LIKE parent) ON COMMIT DROP;` + `WITH moved AS (DELETE FROM <parent>_default ... RETURNING *) INSERT INTO _t SELECT * FROM moved;`, never `CREATE TEMP TABLE _t AS DELETE FROM ... RETURNING *`), and bulk exports/backups on partitioned parent tables use `COPY (SELECT ...)` / `\COPY (SELECT ...)` rather than bare table `COPY` (which PostgreSQL rejects on partitioned parents). **Cold Partition Offload (Single-Host `256 GB` SSD Cap):** Active and recent monthly `oms_orders`/`oms_fills` partitions stay hot in PostgreSQL 17 on NVMe; on the auto-detected single host (`host_probe` via `m0021_tf_c22_screener_and_host_runtime.rs` across M2 Air, M4 Pro, M5 Max, or any unknown cloud Linux/macOS VM, **`~14 GB/yr` Ultra-Lean Storage v2** [`~11.8 GB/yr` Silver + `~2.0 GB/yr` Gold + `< 120 MB/yr` permanent PG], reduced from `~20 GB/yr`, fitting `8+` yrs on `256 GB` SSD and `16+` yrs on `512 GB` SSD), cold partitions older than `> 90d` offload cleanly to checksummed `ZSTD(19)` Parquet archives via C11/C13 `StorageRemoteProfile` before detach (leaving historical audit lineage intact and queryable via DuckDB/`pg_duckdb`).
- **Implementation Plan & Bead Tracking:** [Phase 2 — C02 OMS, C03 RMS & C16 Policy](../implementation_plan/phase2/P2_f1_c02_oms_and_l5_sim.md) (`tf-p2-f1`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Implementation Sequence (Phase 2 Build Order):**
  1. Register `m0011_tf_c02_oms_and_l5_sim.rs` (`oms_baskets`, monthly-partitioned `oms_orders`/`oms_fills`, `oms_virtual_positions`, `oms_paper_capital_ledger`, `oms_sim_calibration`) and verify `make check-migrations`.
  2. Implement `tf_oms::{id, fsm}` (`11` states + orthogonal `InflightOp`), `proptest` `10_000`-permutation suite, and `100_000`-case bijective tag test.
  3. Implement `primitives::{smart, split, options, basket, synthetic}` and `stp` (`RFC-C02-02` Cancel-Before-Net + double-entry virtual netting conservation).
  4. Implement `simulator::{rtt_queue, book_walk, queue, calibrate}` (`0` allocs/tick via `dhat`, `>= 1.5M ticks/s` Criterion gate) and wire `LiveBrokerRouter` vs `L5MatchingSimulator` into `tf-trading-engine` and `tf-research-worker`.
  5. Wire `app-webhooks` ingress and Action Center endpoints into `tf-api-gateway`, verify `make contracts` (`--dump-openapi`), and pass C20 Chaos Drills 01, 03, 04, and 06.

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Startup & Initialization Sequence
1. Load `OmsConfig` and validate every numeric bound (`2.3`).
2. Enforce `PRE-C02-04`: verify `Paper` mode instantiates `L5MatchingSimulator` only and holds zero broker execution credentials.
3. Load latest verified `SimCalibration` per `(exchange, segment, liquidity_bucket)` (or deterministic defaults if none exist).
4. In `Live`/`Paper`: restore open orders and `oms_virtual_positions` from C09 checkpoint + WAL replay; query C01 `order_book` + `positions` to resolve any `Submitted`/`Ambiguous` orders and verify virtual-to-broker position conservation (`PRE-C02-05`).
5. Restore monotonic `seq_8` counter to `max(persisted_seq_8, broker_today_max_seq) + 1`.

### 7.2 Steady-State Execution Flow
```mermaid
flowchart LR
  SIG["Strategy / Webhook\nIntent"] --> RES["Smart / Options /\nSplit Resolver"]
  RES --> STP{"SEBI STP &\nVirtual Netting"}
  STP -->|"Crossing + Same Product"| CXL["Cancel/Reduce Resting\nOrder at Broker First"]
  CXL --> VFILL["Book Double-Entry\nVirtual Fill (0 Fee)"]
  STP -->|"External Qty > 0"| HFB{"Multi-Leg\nHedge-First?"}
  VFILL -->|"Remainder > 0"| HFB
  HFB -->|"Yes"| T1["Tier 1: Dispatch Long\nHedge Legs (Sliced)"]
  T1 --> SCALE["Wait Confirm <= 3s\nFloor-Scale Tier 2 Lots"]
  SCALE --> T2["Tier 2: Dispatch Short\nLegs (Zero Naked Excess)"]
  HFB -->|"No"| GATE
  T2 --> GATE{"ExecutionMode\nRouter"}
  GATE -->|"LIVE"| C01["Persist WAL/DB First\n-> C01 LiveBrokerRouter"]
  GATE -->|"PAPER / BT / OPT"| SIM["TrueFill L5 Simulator\n(RTT Heap + Walk + Queue)"]
  C01 --> LED["C08 Decision Ledger\n& C21 Tax (External Only)"]
  SIM --> LED
  SIM -. "Weekly Sat 06:00 IST" .-> CAL["Self-Calibration Fit\n(Huber Loss + 25% Cap)"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef exec fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef sim fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef out fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class SIG,RES in
  class STP,HFB,GATE gate
  class CXL,VFILL,T1,SCALE,T2,C01 exec
  class SIM,CAL sim
  class LED out
```

### 7.3 Degraded Operation, Crash Recovery & Graceful Shutdown
- **Ambiguous Network Timeout Flow:** When C01 returns an HTTP timeout or connection EOF during `place_order`, C02 **never retries `place_order`**. It transitions `Submitted -> Ambiguous`, keeps C03 margin reserved, and schedules C01 `order_book` polls every `1500 ms` matching `broker_tag` (`18 chars`). Once found, `Ambiguous` transitions cleanly to `Acked`, `PartiallyFilled`, `Filled`, or `Rejected`; if absent after `3` consecutive clean broker polls + `trade_book` check, it marks `Rejected(ReconciledAbsent)` and releases margin.
- **Graceful Shutdown (Post-Close):** Wait for any in-flight `PendingCancel` / `PendingModify` acks (up to `5s`), expire remaining `PendingApproval` cards, flush final virtual position snapshot, verify zero `Ambiguous` orders remain, and hand off clean state to C09 shutdown.

```mermaid
sequenceDiagram
  autonumber
  participant K as C09 Kernel / C02 OMS
  participant DB as WAL + PostgreSQL
  participant C01 as C01 Broker Adapter
  participant B as Indian Broker REST

  K->>DB: Persist OrderRecord (Created -> Submitted, broker_tag=TFL204560100000042)
  K->>C01: place_order(broker_tag)
  C01->>B: POST /orders
  B--xC01: TCP EOF / HTTP 504 Timeout (Unknown Receipt!)
  C01-->>K: TransportTimeout(order_id)
  K->>K: Transition Submitted -> Ambiguous (Zero Blind Retry!)
  loop Every 1500ms (max 10 polls)
    K->>C01: query order_book + trade_book by broker_tag
    C01->>B: GET /orders
    B-->>C01: Found broker_order_id=99812, status=OPEN
  end
  C01-->>K: ReconciledAck(broker_order_id=99812)
  K->>K: Transition Ambiguous -> Acked (Exact State Restored)
```

### 7.4 11-State Order FSM Diagram & Exact Transition Guard Matrix
```mermaid
stateDiagram-v2
  [*] --> Created
  Created --> RiskChecked : Gates OK C03 C16 C18 C19
  Created --> Rejected : Hard gate failed
  RiskChecked --> PendingApproval : Semi-Auto or above Cap
  RiskChecked --> Submitted : Auto dispatch
  PendingApproval --> Submitted : Operator approves
  PendingApproval --> Cancelled : Operator rejects
  PendingApproval --> Expired : Approval TTL elapsed
  Submitted --> Ambiguous : HTTP timeout or crash
  Submitted --> Acked : Broker ack
  Submitted --> Filled : Fast full fill
  Submitted --> Rejected : Broker reject
  Ambiguous --> Acked : Recon found open
  Ambiguous --> PartiallyFilled : Recon found partial
  Ambiguous --> Filled : Recon found filled
  Ambiguous --> Cancelled : Recon found cancelled
  Ambiguous --> Rejected : Recon absent or rejected
  Acked --> PartiallyFilled : Partial fill
  Acked --> Filled : Full fill
  Acked --> Cancelled : Cancel ack
  Acked --> Expired : DAY or IOC expiry
  PartiallyFilled --> PartiallyFilled : Additional partial fill
  PartiallyFilled --> Filled : Remaining qty = 0
  PartiallyFilled --> Cancelled : Remainder cancelled
  PartiallyFilled --> Expired : Remainder expired
  Filled --> [*]
  Cancelled --> [*]
  Rejected --> [*]
  Expired --> [*]

  classDef init fill:#dbeafe,stroke:#1d4ed8,color:#1e3a8a
  classDef wait fill:#fef3c7,stroke:#b45309,color:#78350f
  classDef live fill:#dcfce7,stroke:#15803d,color:#14532d
  classDef warn fill:#ffe4e6,stroke:#be123c,color:#881337
  classDef term fill:#f1f5f9,stroke:#334155,color:#0f172a

  class Created,RiskChecked init
  class PendingApproval,Submitted wait
  class Acked,PartiallyFilled live
  class Ambiguous warn
  class Filled,Cancelled,Rejected,Expired term
```

| CurrentState | Event | NextState | Action | Invariant |
|---|---|---|---|---|
| `Created` | `GatesPassed` | `RiskChecked` | Reserve C03 margin; stamp `cert_hash` | `reserved_margin_paise >= 0`, `filled_qty == 0` |
| `Created` | `GateFailed(code)` | `Rejected` | Record skip/reject in C08; emit `OmsEvent` | `filled_qty == 0`, `reserved_margin_paise == 0` |
| `RiskChecked` | `RequiresApproval` | `PendingApproval` | Arm approval TTL timer; push UI/C12 card | `broker_order_id.is_none()` |
| `RiskChecked` | `AutoDispatch` | `Submitted` | Persist WAL/DB intent; dispatch to `ExecutionVenue` | `client_order_id` persisted before I/O |
| `PendingApproval` | `OperatorApproved` | `Submitted` | Re-verify C03/C16/C18/C19 & collar; persist & dispatch | `now_ns <= approval_deadline_ns` |
| `PendingApproval` | `OperatorRejected` | `Cancelled` | Release C03 reserved margin; log `app-audit` | `filled_qty == 0`, `reserved_margin_paise == 0` |
| `PendingApproval` | `ApprovalTimedOut` | `Expired` | Release C03 reserved margin; remove UI card | `filled_qty == 0`, `reserved_margin_paise == 0` |
| `Submitted` | `TransportTimeout` | `Ambiguous` | Freeze retries; schedule C01 `order_book` recon poll | `reserved_margin_paise` stays locked |
| `Submitted` | `BrokerAck(id)` | `Acked` | Store `broker_order_id`; arm synthetic/TTL watches | `broker_order_id.is_some()`, `filled_qty == 0` |
| `Submitted` | `BrokerReject(code)` | `Rejected` | Release margin; abort child split/basket per policy | `filled_qty == 0`, `reserved_margin_paise == 0` |
| `Submitted` | `Fill(dq == qty)` | `Filled` | Monotonic skip allowed; book fill, fees & C08 ledger | `filled_qty == qty`, `broker_fill_id` unique |
| `Submitted` | `Fill(0 < dq < qty)` | `PartiallyFilled` | Monotonic skip allowed; update `avg_fill_price` | `0 < filled_qty < qty` |
| `Ambiguous` | `ReconOpen(id)` | `Acked` | Attach `broker_order_id`; resume normal tracking | `broker_order_id.is_some()` |
| `Ambiguous` | `ReconPartial(id, f)` | `PartiallyFilled` | Reconcile missing fills from `trade_book` | `0 < filled_qty < qty` |
| `Ambiguous` | `ReconFilled(id, f)` | `Filled` | Reconcile all fills; release excess margin | `filled_qty == qty` |
| `Ambiguous` | `ReconCancelled(id)` | `Cancelled` | Book any partial fills; release remainder margin | `0 <= filled_qty < qty` |
| `Ambiguous` | `ReconAbsentOrRej` | `Rejected` | Confirm absent in `order_book` + `trade_book`; release | `filled_qty == 0`, `reserved_margin_paise == 0` |
| `Acked` | `Fill(0 < dq < qty)` | `PartiallyFilled` | Book fill; update `vpos`; recompute `avg_fill_price` | `0 < filled_qty < qty` |
| `Acked` | `Fill(dq == qty)` | `Filled` | Book fill; clear `inflight_op`; release excess margin | `filled_qty == qty` |
| `Acked` | `CancelAck` | `Cancelled` | Clear `inflight_op`; release reserved margin | `filled_qty == 0` |
| `Acked` | `ModifyReject` | `Acked` | Clear `inflight_op`; preserve old price/qty intact | Working order state unchanged |
| `Acked` | `SessionOrIocExpire` | `Expired` | Release reserved margin; notify parent basket | `filled_qty == 0` |
| `PartiallyFilled` | `Fill(filled+dq < qty)` | `PartiallyFilled` | Accumulate `filled_qty` and VWAP `avg_fill_price` | `0 < filled_qty < qty` |
| `PartiallyFilled` | `Fill(filled+dq == qty)` | `Filled` | Finalize order; trigger Tier-2 basket if Tier-1 done | `filled_qty == qty` |
| `PartiallyFilled` | `CancelAck` | `Cancelled` | Retain booked fills; release margin for `qty - filled` | `0 < filled_qty < qty` |
| `PartiallyFilled` | `SessionOrIocExpire` | `Expired` | Retain booked fills; trigger hedge-ratio recheck | `0 < filled_qty < qty` |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Edge-Case & Failure-Mode Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C02-01` | HTTP 504 / TCP EOF after `place_order` (ambiguous broker receipt) | C01 returns `BrokerError::TransportTimeout` without `broker_order_id` | Transition `Submitted -> Ambiguous`; strictly forbid blind retry; poll `order_book` by 18-char `broker_tag`. | Auto-resolves within `<= 15s`; escalates C12 P0 if unresolved after 10 polls (Owner: C02/C01). |
| `EC-C02-02` | Duplicate fill delivered via both broker WebSocket and 15s REST poll | Duplicate `(mode, broker_account_id, broker_fill_id)` key | Silently deduplicate idempotently; emit zero duplicate position, margin, or C08 updates. | Increment `tf_oms_fill_dedup_total` metric (Owner: C02). |
| `EC-C02-03` | Partial fill (`40%`) on Tier-1 long hedge leg of Iron Condor | `oms_hedge_confirm_timeout_ms` fires with `filled_qty < requested_qty` | Cancel Tier-1 remainder; scale every Tier-2 short leg down via `floor(L_s * r_num / r_den)`; never emit unhedged excess. | Mark basket `PARTIAL`; emit C12 P1 summary (Owner: C02). |
| `EC-C02-04` | Order quantity exceeds exchange freeze quantity (e.g., NIFTY 1800 vs order 5400) | Pre-dispatch check `qty > rules.freeze_qty(inst, as_of)` | Auto-invoke `SplitOrder` into exact lot-aligned slices paced by `pace_ms` and C01 OPS bucket. | Parent `oms_baskets` tracks aggregate fill state across slices (Owner: C02). |
| `EC-C02-05` | Upper/lower circuit lock during market exit | `TickL5` shows `asks[0].qty == 0` (BUY) or `bids[0].qty == 0` (SELL) | Simulator refuses phantom fill; Live queues limit at circuit price and blocks infinite cancel/replace loops. | Fire C12 P0 alert for operator monitoring (Owner: C02/C12). |
| `EC-C02-06` | Out-of-order broker WS messages (`Filled` arrives before `Acked`) | FSM receives `Fill` while in `Submitted` | Allow monotonic forward skip `Submitted -> Filled` backed by unique `broker_fill_id`; drop subsequent stale `Acked`. | Verify totals against next C01 `trade_book` sync (Owner: C02). |
| `EC-C02-07` | Strategy B crosses Strategy A's resting limit on same broker account | STP cross predicate triggers on `(broker_account_id, instrument_key)` | Under `NET_INTERNALLY`, cancel/reduce Strategy A's resting order at broker FIRST; await ack; book zero-fee double-entry virtual fill. | If resting order filled on exchange before cancel completed, drop netting and dispatch Strategy B externally (Owner: C02). |
| `EC-C02-08` | STP cross between `MIS` order and `NRML` resting order | Crossing detected with `O.product != R.product` | Cannot net across distinct broker products; downgrade automatically to `CANCEL_RESTING` (or `REJECT_INCOMING` if configured). | Zero broker product-conversion discrepancy (Owner: C02). |
| `EC-C02-09` | Broker rejects `MODIFY` during volatile spike | C01 returns `ModifyRejected` while `inflight_op == Some(PendingModify)` | Clear `inflight_op` ONLY; keep working order in `Acked`/`PartiallyFilled` at original price/qty (NEVER mark `Cancelled`). | Verify live price on next REST poll; strategy may re-issue modify (Owner: C02). |
| `EC-C02-10` | Market order overflows all 5 visible depth levels in simulator | `remaining_qty > sum(L5_qty)` in `book_walk.rs` | Fill visible L5 levels exactly, then price overflow using convex `base_bps + k * (overflow / avg_l5)^gamma` clamped to circuit band + stamp `OVERFLOW_L5_EST`. | Surface overflow fill ratio in backtest tearsheet warning (Owner: C02). |
| `EC-C02-11` | TradingView webhook fires twice or replays stale alert (`45s` old) | Duplicate `X-TrueFill-Delivery-Id` in Valkey OR `|now - ts| > 30s` | Reject with `409 Conflict` or `401 Unauthorized`; even distinct double alerts hit `PlaceSmartOrder` target-delta yielding `0` extra qty. | Log blocked attempt in `app-audit` (Owner: C02/api-gateway). |
| `EC-C02-12` | Host crash (`kill -9`) between WAL write (`Created`) and HTTP send | Restart replay finds `Created`/`Submitted` row lacking `broker_order_id` | Automatically mark `Ambiguous` on startup and reconcile against C01 `order_book` + `trade_book` before opening trading. | C09 WAL + C01 recon restores exact truth in `< 3s` (Owner: C09/C02). |
| `EC-C02-13` | IOC order fills `30%` on illiquid option strike | Broker emits `PartialFill` followed immediately by `Expired`/`Cancelled` | Book filled lots, release unused C03 margin immediately, and recalculate parent basket hedge balance. | Notify strategy / C07 if basket leg ratio drifted (Owner: C02/C07). |
| `EC-C02-14` | Server-side OCO stop-loss and target both hit during massive gap tick | Gap tick crosses both `sl_trigger` and `target_trigger` simultaneously | Deterministic tie-breaker executes **stop-loss leg** (conservative worst-case in backtest and live protection) and cancels target. | Audit gap event in C08 decision ledger (Owner: C02). |
| `EC-C02-15` | Weekly self-calibration encounters extreme outlier week (budget day) | Fitted parameter shifts `> 25%` or hits hard bound | Clamp parameter movement to `oms.cal.max_step_pct` (`25%`), mark `PENDING_REVIEW`, and never auto-overwrite active campaign pins. | Operator reviews diff in UI before approving (Owner: C02/C11). |
| `EC-C02-16` | Operator clicks Approve on `PendingApproval` card right as price spikes 4% | Pre-dispatch freshness check sees price moved outside C03 fat-finger collar | Reject approval transition cleanly (`PriceMovedOutsideCollar`), transition to `Rejected`, and display fresh L5 quote in UI. | Operator re-submits intentionally if desired (Owner: C02/C03). |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds
C02's concurrency defenses map verbatim to [Concurrency, Race Conditions & Operational Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) and its numeric bounds map verbatim to [Performance Modeling & Data Integrity Engineering](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md):

| Race ID | Exact Concurrency Hazard | Deterministic C02 / Cross-Component Defense | Verification Proof |
|---|---|---|---|
| **`RACE-01`** | Broker HTTP `place_order` timeout (`504`/EOF) after exchange accepted order | Persist `OrderRecord` + 18-char `broker_tag` before socket write; lock in `OrderState::Ambiguous` (`0` blind retries); poll C01 `order_book` + `trade_book` every `1,500 ms` (`3×` clean absent required before `Rejected`). | [C20 Drill 04](C20_chaos_verification_harness.md) (`0` duplicates across `500` timeouts) |
| **`RACE-02`** | Duplicate & out-of-order WS (`5×`) + REST (`2×`) partial fills (`Ack` after `Filled`) | Idempotent `UNIQUE (mode, broker_account_id, broker_fill_id)` + strictly monotone 11-state rank function $\rho(s)$ drops stale lower-rank events (`tf_oms_stale_event_dropped_total`). | [C20 Drill 03](C20_chaos_verification_harness.md) + `10_000`-permutation `proptest` |
| **`RACE-03`** | Cancel-before-net race in SEBI STP virtual internal netting | `RFC-C02-02` parks crossing order in `StpNettingPending` and dispatches `CancelOrder`/`ModifyOrder` on resting order FIRST; commits atomic double-entry virtual fill ONLY on broker `CancelAck` freed qty `q_freed`. | C02 STP 4-case unit suite + [Sub-Spec Section 5](subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) |
| **`RACE-04`** | Partial Tier-1 hedge-leg fill (`40%`) vs Tier-2 short-leg dispatch or WS drop | `HedgeFirstBasket` waits up to `oms.hedge.confirm_timeout_ms` (`3,000 ms`) and bounds short lots strictly by integer floor `floor(L_s * r_num / r_den)` (`0` unhedged short excess). | [C20 Drill 01](C20_chaos_verification_harness.md) |
| **`RACE-05`** | C19 Kill Switch tripped microseconds while a C02 order is in flight on the wire | C19 128B SHM blocks subsequent C02 orders in `< 10 ns`, Phase 2 cancels live broker `order_book`, and Phase 3 re-fetches fresh broker `positions` before C02 short-first `CloseAll`. | C19 7-phase flatten test suite |
| **`RACE-17`** | `kill -9` crash mid-`TFWL` WAL write between `Created` persist and HTTP send | C09 truncates partial EOF `TFWL` frame via hardware `CRC32C`, marks unacked `Created`/`Submitted` orders `Ambiguous`, and completes C01 REST recon + `seq_8` recovery in `< 3.0 s`. | [C20 Drill 06](C20_chaos_verification_harness.md) |
| **`RACE-21`** | Normal exit / `FLATTEN_ALL` double-exiting while exchange-resident `Disaster SL-L` triggers | Mandatory atomic Cancel-or-Replace (`CANCEL_PENDING_BEFORE_EXIT`): cancel `Disaster SL-L` and await `CancelAck` *before* sending exit; `FILLED_RACE` immediately aborts exit (`0` accidental reverse positions). | [C20 Drill 15](C20_chaos_verification_harness.md) |
| **`RACE-22`** | Out-of-order partial-fill resize racing on `Disaster SL-L` quantity | Per-position monotonic `sl_resize_seq` in `oms_disaster_sl_links` ignores stale ACKs and coalesces concurrent fills strictly to `abs(confirmed_filled_net_qty)`. | [C20 Drill 15](C20_chaos_verification_harness.md) |

- **Continuity Checks Across Operational Transitions:**
  - *Startup & Cold Boot:* Restore `seq_8 = max(persisted_seq_8, broker_today_max_seq) + 1`, verify `PRE-C02-04` (Paper denied OpenBao `secret/truefill/c01/*`), and assert `PRE-C02-05` (`sum_s vpos[s] == broker_pos`) before lifting `HALT_NEW_ENTRIES`.
  - *PostgreSQL Pause (`RACE-16`):* `outbound_exec` (`4_096` slots) stays isolated from `outbound_persist` (`32_768` slots) so live order cancels and exits stay `< 10 µs` while `oms_orders`/`oms_fills` mirror durably through `TFWL` WAL + NATS `TF_OMS_LEDGER` (`DiscardNew`).
- **Performance & Zero-Paise Data-Integrity Bounds (`PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md`):**
  - *Hot-Path Latency:* `OmsEngine::apply()` `< 5.0 µs` p99 (`0` heap allocations via `dhat`), executing inside Cluster 2B's **`< 36.21 µs`** deterministic dispatch budget (`C19 < 10 ns + C09/C02 < 10 µs + C16 < 5 µs + C03 < 20 µs + C18 < 200 ns + C08 < 1 µs`).
  - *Throughput:* `L5MatchingSimulator` `>= 1,500,000` ticks/sec (`6.0×` NSE expiry-day `250,000 ticks/s` burst) on 1 Apple Silicon P-core with `0` allocations/tick.
  - *Conservation Law 4 (Zero-Paise Double-Entry):* After every real fill and virtual netting event, `sum_s vpos[b, s, i, p].net_qty == broker_pos[b, i, p].net_qty` AND `sum_s virtual_cash_delta[s] == 0 paise`, with `is_virtual_netting = true` incurring `₹0` statutory fee in C03 and excluded strictly from C21 ITR (`CHECK (is_virtual_netting = FALSE)`).

---

## 9. ADRs & RFCs

### 9.1 Architecture Decision Records (`ADR-C02-*`)

#### `ADR-C02-01` — Single Compiled OMS Core with Swappable `ExecutionVenue` & `OmsStateStore`
- **Context:** Maintaining a separate Python/vectorized backtester and a Rust live OMS inevitably causes subtle divergences in rounding, freeze-qty slicing, partial fills, and hedge ordering.
- **Decision:** Keep one pure, I/O-free `crates/tf-oms` crate shared verbatim across Backtest, Optimization, Paper, and Live modes, swapping only `ExecutionVenue` (`LiveBrokerRouter` vs `L5MatchingSimulator`) and `OmsStateStore` (`DurableStore` vs `InMemoryStore`).
- **Alternatives Considered:** Vectorized Polars/Python backtester + Rust live OMS (rejected: cannot model hedge-first sequencing, STP netting, or passive L5 queues with 1:1 parity).
- **Consequences:** Requires zero-allocation discipline in `tf-oms` so backtests hit `>= 1.5M` ticks/sec; eliminates research-to-live execution drift permanently.

#### `ADR-C02-02` — Mandatory 11-State FSM with Explicit `Ambiguous` Reconciliation State
- **Context:** Treating an HTTP timeout on `place_order` as a failure and retrying causes catastrophic double positions on Indian brokers when the exchange actually received the first request.
- **Decision:** Make `Ambiguous` a first-class state in `OrderState` with an 18-char bijective `broker_tag` (`TF{mode_1}{epoch_day_5}{shard_2}{seq_8}`) guaranteed to fit inside every Indian broker's 20-char tag cap, forbidding retries until `order_book` reconciliation completes.
- **Alternatives Considered:** Blind retry with exponential backoff (rejected: guaranteed duplicate fills under Indian broker gateway congestion).
- **Consequences:** Adds `1.5–4.5s` resolution latency only during transport failures; delivers mathematically proven `0` duplicate orders.

#### `ADR-C02-03` — Default-On Hedge-First Basket Execution & Pre-Trade SEBI STP Netting
- **Context:** Indian brokers reject short option legs lacking hedge margin, and SEBI surveillance penalizes wash/self-trades across concurrent strategies on a single account.
- **Decision:** Enforce Tier-1 hedge-first sequencing (with exact integer-floor proportional scaling on partial hedge fills) and pre-trade STP cross-checking as non-bypassable defaults inside `tf-oms`.
- **Alternatives Considered:** Parallel leg dispatch + per-strategy manual deconfliction (rejected: frequent SPAN rejections, accidental naked short exposure, and wash-trade risk).
- **Consequences:** Adds `~100–250 ms` to multi-leg entry; dramatically lowers margin rejects, saves brokerage/STT via virtual netting, and guarantees zero naked excess.

### 9.2 Requests for Comments (`RFC-C02-*`)

#### `RFC-C02-01` — Weekly Self-Calibration Governance & Campaign Reproducibility Pinning
- **Proposal:** Run simulator self-calibration every Saturday at `06:00 IST` via C11 over a rolling 28-day window of live C08 fills, fitting `(base_bps, k, gamma, alpha_liq, trade_through_alpha, p_cancel_ahead)` under a `25%` per-week step cap. Every C04 discovery / C14 permutation / C17 AutoFactory campaign MUST pin an immutable `calibration_version` at launch so historical trial comparisons never drift mid-campaign.
- **Rollout & Guardrails:** New versions start in `PENDING_REVIEW`; UI shows side-by-side Implementation Shortfall error before/after on held-out live days before activation.

#### `RFC-C02-02` — Cancel-Before-Net Race Elimination Protocol for Virtual Internal Netting
- **Proposal:** When Strategy B crosses Strategy A's resting live broker limit order, never immediately book a virtual fill while Strategy A's order still sits live on NSE/BSE (otherwise the exchange could fill Strategy A at the same millisecond, creating an unhedged double position). Instead, C02 places the crossing intent into a `StpNettingPending` buffer, sends `CancelOrder`/`ModifyOrder` for Strategy A to C01, and executes the atomic double-entry virtual fill **only upon receiving broker cancel/reduce confirmation** (bounding worst-case delay to one broker RTT `~35–80 ms` with zero race risk).

### `ADR-C02-04` — Mandatory Collared Marketable Limit (`MPP`) & Zero Blind `MARKET` Orders
- **Context:** SEBI's retail algorithmic trading circular restricts blind market orders on exchanges, and illiquid Indian option strikes routinely print freak fills when hit with unprotected `MARKET` orders.
- **Decision:** Prohibit blind `MARKET` orders across all live broker adapters (`Dhan`, `Zerodha`, `Fyers`), converting every aggressive order (including `EmergencyFlatten`) into a tick-rounded Collared Marketable Limit (`MPP`) bounded by `max(tick*2, min(spread*2, ltp*mpp_bps/10000))` and clamped inside exchange circuit bands.
- **Alternatives Considered:** Raw `MARKET` orders for speed (rejected: violates SEBI algo norms and exposes thin strikes to extreme freak slippage).
- **Consequences:** Bounded worst-case execution slippage and full SEBI compliance; handled deterministically via the 3-step chase ladder.

### `ADR-C02-05` — Exchange-Resident `Disaster SL-L` Mirror (`RACE-21`/`RACE-22`) & `OTR 35:1` / Slippage Circuit Hard Brakes
- **Context:** If the local host loses power or ISP connectivity during a fast directional move, software-only stop losses cannot execute. Likewise, runaway order loops breach SEBI Order-to-Trade Ratio (`OTR`) thresholds or bleed capital through bad fills.
- **Decision:** Mirror `100%` of live open quantities with an exchange-resident `SL-L` (`oms_disaster_sl_links`) protected by atomic Cancel-or-Replace (`RACE-21`) and monotonic `sl_resize_seq` (`RACE-22`), enforce a `35:1` OTR hard brake (`oms_otr_and_slippage_guards` tracking options `±40%` LTP / `±₹20` exemptions), and trip a realized slippage circuit breaker (`2.5×` rolling `5`-fill median OR `3` consecutive rejects) logging to `oms_execution_incident_log`.
- **Alternatives Considered:** Host-only synthetic stops (rejected: blind during ISP blackout or power loss).
- **Consequences:** Catastrophic tail loss capped at the exchange server even while offline, with zero accidental double-exit reversals.

### `RFC-C02-03` — Deterministic 3-Step Partial-Fill Chase Ladder & 4-Step Disconnect Reconnect Barrier
- **Proposal:** Bound all partial-fill chasing strictly to `3` steps (`1.5 s` / `3.0 s` / `abort-or-flatten` within `max_chase_bps` and OTR headroom), enforce reverse short-first / `5 s` dust flatten for orphan hedges, and mandate a 4-step disconnect reconnect barrier (`pause entries -> verify EXEC_HOT + QUORUM_PEER + LiveBrokerAccountState -> reconcile Ambiguous + Disaster SL-L -> resume`) before resuming live trading after any socket drop or ISP blackout.
- **Rollout & Guardrails:** Mandatory v1 scope; verified continuously by C20 Drills `D15`, `D16`, and `D17` ([SUB-C02-C05-C17-EXEC-RL](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)).

#### `ADR-C02-06` — Zero CAS Windows, Strict Contiguous Intraday Sessions & Unified Backtest Rate-Limit Governor
- **Context:** Non-contiguous Call Auction Sessions (`09:00–09:15` Pre-Open CAS, Special Pre-Open, `15:30–15:45` CAS, `15:40–16:00` Post-Close, MCX Pre-Open) exhibit erratic auction fills and zero reliable stop-loss depth, while backtests and ML training runs without live broker rate-limit simulation learn un-executable high-frequency order bursts that trigger Fyers 3-breach/day bans or SEBI `OTR 35:1` penalties.
- **Decision:** Enforce compile-time `IntradayMisOrder` (`ARCH-14`, `product_type = 'MIS'`, zero automated `NRML`/`CNC`/`MTF`/`BTST` orders) and reject all CAS/auction/PCA/T2T/ASM/GSM entries across Backtest, Paper, and Live — restricting entries strictly to contiguous safe windows (`Zerodha 09:20–14:45` flat `15:05–15:10`; `Dhan 09:20–14:45` flat `15:05–15:10` / expiry `15:00–15:05`; `Fyers 09:10–22:30` flat `22:55–23:00`). Embed one identical token-bucket governor (`rate_limit_simulation_profiles`, `rate_limit_audit_snapshots`, `m0024`) enforcing Zerodha (`10 ord/s`, `3 hist/s`, `1 quote/s`), Dhan (`10 ord/s`, `20 non-trade/s`, `250/min`, `1,000/hr`, `7,000/day`), Fyers (`10 ord/s`, `200/min` Std / `500/min` Prime, `100k/day` / `500k/day`, `80%` guard), and SEBI (`< 10 ord/s`, `OTR <= 35:1` hard / `<= 20:1` target) identically in `C02`/`C09` backtests, `C05` ML reward shaping, Paper, and Live. Coordinate sequentially with `RACE-26` Top-20 decreasing-conviction reservation.
- **Alternatives Considered:** Simulating unlimited OPS in backtests and throttling only in live C01 adapters (rejected: creates severe research-to-live drift and trains ML policies that immediately trip broker bans).
- **Consequences:** 100% session-window and rate-limit parity across all 5 execution modes; verified by C20 Drills `D19` and `D20` (`20/20` drills). Full specification in [SUB-C03-C16-PREMARKET-MIS-TOP20](subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md).

---

## 10. Verification & Acceptance Criteria

### 10.0 Approved Paper UI References (Approvals & Alerts View)
| Screen | Preview |
|---|---|
| `03-1` Approvals & Alerts — Pending Items | ![03-1 Approvals Full Page](../design/paper/screens/03-approvals-and-alerts/03-1-approvals-full-page-pending-items.png) |
| `03-2` Approvals & Alerts — Locked & Edge States | ![03-2 Approvals Edge Cases](../design/paper/screens/03-approvals-and-alerts/03-2-approvals-edge-cases-locked-states.png) |
| `03-3` Approvals & Alerts — Empty / Loading / Error | ![03-3 Approvals Empty](../design/paper/screens/03-approvals-and-alerts/03-3-approvals-empty-loading-error-states.png) |
| `03-4` Approvals & Alerts — Popups / Drawers / Interactions | ![03-4 Approvals Drawers](../design/paper/screens/03-approvals-and-alerts/03-4-approvals-popups-drawers-interactions.png) |

### 10.1 Unit & Property Tests
- [ ] `proptest` (10,000 shuffled event sequences): verifies 11-state FSM never transitions backward, never double-counts `broker_fill_id`, and maintains `0 <= filled_qty <= qty`.
- [ ] `client_order_id` codec test: proves bijective round-trip between 22-char `TF-{m}-{d5}-{s2}-{q8}` and 18-char `[A-Z0-9]{18}` `broker_tag` across `100,000` edge inputs.
- [ ] `OptionsOrder` strike rounding test: verifies exact integer ATM/ITM/OTM strikes for NIFTY (`50`), BANKNIFTY (`100`), FINNIFTY (`50`), SENSEX (`100`) for both `CE` and `PE`.
- [ ] `HedgeFirstBasket` property test: across random Tier-1 fill percentages (`0%..100%`), proves `Tier2_dispatched_lots <= floor(L_s * min_hedge_ratio)` with `0` unhedged short lots.
- [ ] Virtual netting invariant test: across `5,000` random multi-strategy fills/netting transfers, proves `sum_s vpos[s].net_qty == broker_pos.net_qty` and `sum_s transfer_cash == 0 paise`.
- [ ] L5 simulator math tests: exact book walk, convex overflow formula (`base_bps + k*(overflow/avg)^gamma`), circuit-lock non-fill, passive `q_ahead` depletion, and RTT min-heap determinism.

### 10.2 Integration & End-to-End Tests
- [ ] Webhook HMAC integration test: valid signature passes (`202`), timestamp `±31s` returns `401`, tampered body returns `401`, replayed `X-TrueFill-Delivery-Id` returns `409`.
- [ ] Paper isolation test: confirms `Paper` writes only `mode = 'PAPER'` rows + `oms_paper_capital_ledger` and panics if OpenBao execution creds are injected.
- [ ] Weekly calibration integration test: synthetic live fill fixture converges simulated Implementation Shortfall within `<= 10%` error while respecting the `25%` step cap.

### 10.3 Performance & Throughput Benchmarks
- [ ] Criterion hot-path OMS FSM transition benchmark: `< 5 µs` p99 (`< 15 µs` p99.9).
- [ ] Criterion single-core L5 simulator benchmark on 5M-tick Gold Parquet fixture: `>= 1,500,000` ticks/sec with `0` heap allocations per tick.

### 10.4 Chaos & Fault-Injection Drills ([C20](C20_chaos_verification_harness.md))
- [ ] Ambiguous HTTP timeout drill (500 injected EOF/504 faults after broker receipt): `0` duplicate orders placed; `100%` resolved cleanly via `Ambiguous -> Acked/Filled`.
- [ ] Mid-order `kill -9` crash drill between DB persist and HTTP send: restarts cleanly, reconciles via C01, restores exact `oms_virtual_positions` in `< 3s`.
- [ ] Simultaneous resting-order fill + STP netting race drill: `0` double fills and `0` wash trades sent to mock exchange.

### 10.5 Component Definition of Done (DoD)
C02 is accepted for Phase 2 exit only when all **8 mandatory gates** from [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) pass with recorded CI artifacts:

| Gate | C02 Acceptance Proof & Command | Pass Threshold |
|---|---|---|
| **Gate 1: Spec Parity** | All 11 `OrderState` variants, `OrderIntent`, `client_order_id`/`broker_tag` codec, 6 `m0011` tables, `tf:c02:*` Valkey keys, `tf.oms.*` subjects, and `28` config bounds match C02 & [C02 Sub-Spec](subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) 1:1. | `0` schema or config drift |
| **Gate 2: Code Hygiene** | `cargo fmt --all -- --check`; `0` `.unwrap()`/`.expect()`/`panic!`/`exit()`; webhook secrets wrapped in `SecretString`; all OMS spans log `decision_id`, `client_order_id`, `broker_tag`, `strategy_id`, `mode`; `OmsError` via `thiserror 2.0`. | `0` hygiene violations |
| **Gate 3: Static, Arch & Deny** | `make check` (`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p arch-tests` [`ARCH-01`, `ARCH-02`, `ARCH-05`, `ARCH-06`, `ARCH-07`, `ARCH-10`, `ARCH-12`, `ARCH-13`, `ARCH-14`], `cargo deny check`) green on both `aarch64-apple-darwin` and Linux CI. | `0` warnings; `14/14` `arch-tests` pass |
| **Gate 4: Unit & Property** | `cargo test -p tf-oms --lib`: `10_000`-permutation FSM `proptest`, `100_000`-input `22<->18` codec test, `5_000`-case virtual netting zero-paise proof, Worked Examples A & B (`VWAP = ₹42.4875`, `q_ahead: 300->124->0`), and `25%` calibration clamp. | `100%` pass; `0 paise` netting error |
| **Gate 5: Real-Infra Integration** | `make check-migrations` (`m0011` `up -> down -> up` on real PG17 + monthly partitions), `app-webhooks` HMAC `±30 s` + Valkey `NX EX 600` dedup (`401`/`409`/`202`), Paper RLS + OpenBao denial test (`PRE-C02-04`). | `100%` real-infra green |
| **Gate 6: Benchmarks & Zero-Alloc** | `cargo bench -p tf-oms -- c02_oms_apply` (`< 5.0 µs` p99), 5M-tick Gold simulator (`>= 1,500,000 ticks/s`), and `dhat` allocation test (`0` heap allocs/tick), confirming `< 36.21 µs` Cluster 2B budget. | `0` allocs/tick; SLAs met |
| **Gate 7: Docs & OpenAPI Contracts** | `make contracts` (`api-gateway --dump-openapi` + `ui/src/api/` TS SDK diff == `0`) covering `/api/v1/webhooks/oms/{source_id}`, `/api/v1/oms/{mode}/approvals`, and calibration approval; zero broken relative markdown links. | `0` OpenAPI/UI diff |
| **Gate 8: Solo-Ops & Chaos Drills** | `tf_c02_*` Prometheus metrics wired, C12 `P0`/`P1` alerts verified, and `make chaos` / `make verify` (`tf-chaos-runner`) passes [C20 Drills 01, 03, 04, and 06](C20_chaos_verification_harness.md) (`0` dup orders, `0` naked shorts, `0` wash trades). | `100%` drills green |

---

## 11. Traversal

- **Previous:** [C01 — Broker Gateway & Market Data](C01_broker_gateway_market_data.md) | **Next:** [C03 — Enterprise Indian RMS & SPAN](C03_indian_rms_span_charges.md)
- **Deep Recursive Sub-Spec:** [C02 Sub-Spec — OMS 11-State FSM, L5 Simulator & STP Proofs](subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) | [C02/C05/C17 Execution Hardening & Closed-Loop RL](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)
- **Implementation Plans & Beads:** [P2 — C02 OMS, C03 RMS & C16 Policy](../implementation_plan/phase2/P2_f1_c02_oms_and_l5_sim.md) (`tf-p2-f1`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Performance & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md)
- **Connected:** [C07 Position Mgmt](C07_position_management.md) | [C08 Decision Ledger](C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Market Rules](C10_bitemporal_market_rules_ledger.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C14 Registry](C14_permutation_search_registry.md) | [C16 Constraints](C16_user_constraints_policy_engine.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C19 Kill Switch](C19_failsafe_kill_switch.md) | [C20 Chaos](C20_chaos_verification_harness.md) | [C21 Tax Engine](C21_indian_itr_tax_accounting.md) | [UI Command Center](UI_operator_command_center.md)
