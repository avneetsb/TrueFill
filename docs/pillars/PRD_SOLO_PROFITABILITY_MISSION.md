# Pillar 1 — Solo Profitability Mission & Product Requirements Document (PRD)

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md) | [Implementation Plan](../implementation_plan/README.md) | [Bead Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) | [Pillar 2: Naming & Topology](NAMING_AND_TOPOLOGY_REGISTRY.md) | [Pillar 3: Scaffold Guide](SCAFFOLD_INTEGRATION_GUIDE.md) | [Pillar 4: Rust Ecosystem](RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Library Research](libraries/README.md) | [Solo Ops Runbook & DR](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

---

## 1. North Star Mission & Solo-Maintainer Operating Doctrine

### 1.1 Unambiguous North Star Mission

**TrueFill** is an autonomous, pure-Rust algorithmic trading, quantitative research, risk management, and Indian tax accounting platform built and maintained by a **single user whose sole mission is to become consistently profitable** in Indian financial markets (**NSE**, **BSE**, **NFO**, **BFO**, and **MCX**) across three live regulated retail brokers (`Dhan = 1` F&O, `Zerodha = 2` EQ, `Fyers = 3` MCX; `Sim = 255` — `AngelOne` and `Upstox` pruned with zero quality loss per `ADR-C01-04`).

Every line of code, every crate, every database migration, and every operational workflow in TrueFill must answer one ruthless question:

> **Does this capability increase net-of-cost, net-of-tax compounding, reduce risk of ruin, or cut the solo operator's daily maintenance time?**

If a proposed feature cannot prove a direct path to at least one of those three outcomes, it is rejected from the specification. TrueFill is not a multi-tenant brokerage, not a showcase of speculative AI demos, and not an academic backtester that ignores Indian exchange fees, peak-margin penalties, or tax friction.

### 1.2 Solo-Maintainer Human Time-Budget Contract

A single human operator cannot safely monitor three brokers, four market segments, overnight MCX sessions, continuous strategy research, and Indian Income Tax compliance without aggressive automation. TrueFill enforces two hard operational time budgets:

| Operating Cadence | Hard Human Time Ceiling | Mandatory Outcome | Primary Enabler Components |
|---|---|---|---|
| **Active Weekday Ops** | `<= 15 minutes / day` | Pre-market health verified (`08:45–09:00 IST`), zero manual order babysitting during `09:15–15:30 IST`, post-close reconciliation confirmed (`15:40–15:50 IST`). | [C01](../components/C01_broker_gateway_market_data.md), [C11](../components/C11_resumable_job_workflow_engine.md), [C12](../components/C12_notification_alerting_engine.md), [C19](../components/C19_failsafe_kill_switch.md), [UI](../components/UI_operator_command_center.md) |
| **Weekend Governance Review** | `<= 60 minutes / week` | Review autonomous [C17](../components/C17_autonomous_alpha_loop.md) funnel, approve or reject signed [C18](../components/C18_lifecycle_broker_approval_gates.md) Promotion Dossiers via TOTP, inspect [C08](../components/C08_decision_ledger_post_exit_rl.md) attribution leaks, check [C10](../components/C10_bitemporal_market_rules_ledger.md) circular radar. | [C08](../components/C08_decision_ledger_post_exit_rl.md), [C10](../components/C10_bitemporal_market_rules_ledger.md), [C17](../components/C17_autonomous_alpha_loop.md), [C18](../components/C18_lifecycle_broker_approval_gates.md), [C16](../components/C16_user_constraints_policy_engine.md) |
| **Monthly & Quarterly Audit** | `<= 90 minutes / month` | Review [C02](../components/C02_oms_l5_simulator.md) simulator calibration, [C05](../components/C05_strategy_ml_runtime_management.md) ML drift, [C13](../components/C13_medallion_data_pipeline.md) encrypted backup restore, [C20](../components/C20_chaos_verification_harness.md) shadow fire drill, and quarterly [C21](../components/C21_indian_itr_tax_accounting.md) Advance Tax payment. | [C02](../components/C02_oms_l5_simulator.md), [C05](../components/C05_strategy_ml_runtime_management.md), [C13](../components/C13_medallion_data_pipeline.md), [C20](../components/C20_chaos_verification_harness.md), [C21](../components/C21_indian_itr_tax_accounting.md) |
| **Financial-Year Close (`31 Mar`)** | `<= 120 minutes / year` | Resolve `> ₹1` contract-note variances, verify cross-broker FIFO & Sec 44AB audit status, lock FY, and export the signed 8-file CA pack in `< 2 s`. | [C21](../components/C21_indian_itr_tax_accounting.md), [C10](../components/C10_bitemporal_market_rules_ledger.md) |

### 1.3 Capital Preservation First, Compounding Second

Leveraged Indian F&O markets punish sloppy infrastructure far faster than slow alpha. One unhedged short option leg during a `5%` NIFTY gap, one forgotten ITM long option hit by `0.125%` exercise STT on expiry day, one SEBI 50:50 collateral shortfall penalty, or one broker timeout retry that doubles a position can wipe out six months of steady alpha in ten seconds.

Therefore TrueFill encodes an asymmetric control philosophy across the entire stack:

1. **Human Gas Pedal, Automatic Brake ([C18](../components/C18_lifecycle_broker_approval_gates.md), [C19](../components/C19_failsafe_kill_switch.md)):** No autonomous loop or ML model may ever allocate live capital, loosen a risk limit, or sign a 283-byte `TRUEFILL-CERT-V1` certificate. Conversely, automatic brakes (CUSUM alpha decay, BOCPD flash-crash shock bypass, C16 drawdown throttles, C19 `< 10 ns` kill latch, and `tf-watchdog` emergency cancel) trigger immediately without waiting for human permission.
2. **Fail-Closed Everything:** Any missing rules snapshot, stale feed, unreadable kill-latch quorum, expired promotion certificate, or ambiguous broker timeout blocks **only** `OrderIntent::Opening` and `OrderIntent::ScaleIn` while keeping `OrderIntent::RiskReducing` and `OrderIntent::EmergencyFlatten` permanently unblocked.
3. **Zero-Drift Honesty:** Backtests, model training, paper trading, and live execution run the exact same compiled pure-Rust `step()` kernel ([C09](../components/C09_unified_deterministic_kernel.md)) using exact integer `Price(i64)` (`1e-4`) and `Paise(i64)` (`1e-2`) arithmetic.
4. **100% Intraday MIS, Zero CAS, Zero Manual Custom Trades (`ARCH-14`, `ADR-UI-06`):** TrueFill executes strictly **`IntradayMisOrder`** positions (zero overnight `NRML`/`CNC` carry; hard auto-flat at `15:05 IST` EQ/F&O, `15:00 IST` expiry ITM, `22:55 IST` MCX EDT). **Zero Closing Auction Session (CAS) entries** are permitted. There are **zero manual custom trade buttons or order tickets** (`Buy Call`, `Sell Call`, `Place Order`) — the operator governs strategies (promote/approve/pause/retire) and close-only flatten controls exclusively.
5. **High-Conviction Selectivity & Top-20 Decreasing-Order Allocator (`m0024`, `RACE-25`, `RACE-26`):** At `08:45 IST` every trading day, `sys.premarket_risk_derive` fetches live per-broker funds (`premarket_broker_risk_plans`, fail-closed on partial failure) to size exact daily risk caps. Signals rank into a **Top-20 decreasing-conviction queue** (`broker_conviction_rankings`) consuming margin and rate-limit tokens strictly rank `1 -> 20`. TrueFill optimizes **low drawdown and consistent compounding even at low trade count** — happily taking `0` trades when post-**Budget 2026 STT (`0.05%` futures / `0.15%` options)** net expectancy does not clear conviction hurdles.

### 1.4 Why Three Dedicated Indian Brokers (Segment-Locked) for One Solo Trader?

TrueFill runs **three live Indian brokers locked to one primary segment each** (`Dhan = 1` F&O, `Zerodha = 2` EQ, `Fyers = 3` MCX; `Sim = 255`; `AngelOne` and `Upstox` pruned with zero quality loss per `ADR-C01-04`), enforcing **`MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`** (`ADR-C16-04`) and **live-fetched `LiveBrokerAccountState`** (zero assumed live capital, `ADR-C03-04`):

| Multi-Broker Advantage | Concrete Solo Profitability Impact | Governing Component(s) |
|---|---|---|
| **Feed Continuity & Cross-Check** | Three independent authenticated sockets (`Dhan`, `Zerodha`, `Fyers`) avoid single-broker blind spots on high-volume expiry days and guarantee `>= 99.5%` L5 completeness within our honest Top-20 intraday storage budget (**`~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `<= 45 GB` cap**, `ADR-C13-07`). | [C01](../components/C01_broker_gateway_market_data.md), [C13](../components/C13_medallion_data_pipeline.md) |
| **Segment-Locked Cost Optimization** | Each broker serves the segment where its API, margin, and fee profile excels (`Dhan = 1` NFO/BFO options & futures, `Zerodha = 2` NSE/BSE equity delivery & intraday, `Fyers = 3` MCX evening commodities). Routing `(Strategy x Broker)` certs strictly matches broker strengths and minimizes drag. | [C01](../components/C01_broker_gateway_market_data.md), [C03](../components/C03_indian_rms_span_charges.md), [C18](../components/C18_lifecycle_broker_approval_gates.md) |
| **Broker-Outage Containment** | If one broker triggers an unexpected morning CAPTCHA or suffers an intraday OMS outage, C01 isolates only that broker while certified strategies on the other healthy brokers keep compounding uninterrupted (`DEGRADED_CONTINUE`). | [C01](../components/C01_broker_gateway_market_data.md), [C11](../components/C11_resumable_job_workflow_engine.md), [C19](../components/C19_failsafe_kill_switch.md) |
| **Zero-Overlap Broker Migration & Top-20 Focus Cap** | Top-20 decreasing-conviction intraday MIS allocation per broker (`<= 52` active live symbols total, `ADR-C16-05`, superseding `ADR-C16-04`) diversifies liquid intraday setups within live margin. When migrating brokers, [C18](../components/C18_lifecycle_broker_approval_gates.md) drains the old `(Strategy x Broker_A)` cert to `DRAIN_ONLY` while activating `(Strategy x Broker_B)` without ever doubling open exposure. | [C16](../components/C16_user_constraints_policy_engine.md), [C18](../components/C18_lifecycle_broker_approval_gates.md), [C21](../components/C21_indian_itr_tax_accounting.md) |
| **Unified Cross-Broker PAN Tax Ledger** | Splitting trades across 3 brokers breaks single-broker tax statements under Indian FIFO rules; [C21](../components/C21_indian_itr_tax_accounting.md) consolidates `(pan_entity_id, isin)` FIFO seamlessly across `broker_id IN (1, 2, 3)` so multi-broker execution adds zero year-end tax friction. | [C21](../components/C21_indian_itr_tax_accounting.md) |

---

## 2. Quantifiable Net Profitability KPI Tree & Risk-of-Ruin Bounds

### 2.1 Net Profitability KPI Tree

```mermaid
flowchart TB
  NS["North Star Goal\nConsistent Net-of-Cost & Net-of-Tax CAGR\nwith Risk-of-Ruin < 0.1%"]

  NS --> P1["1. True Out-of-Sample Alpha\nPortfolio Sharpe >= 1.2\nStressed (2x Cost) Sharpe >= 0.8"]
  NS --> P2["2. Execution, Fee & Tax Efficiency\nFee + Slippage Drag <= 25% of Gross Alpha\nZero Penalty Interest (Sec 234B/C)"]
  NS --> P3["3. Capital Survival & Tail Containment\nP(Drawdown >= 25%) < 0.1%\nZero Unhedged Short Orphans"]
  NS --> P4["4. Solo Operator Leverage\nActive Ops <= 15 min/day\nGovernance <= 60 min/week"]

  P1 --> K1A["Honest Discovery (C04 + C14)\nDSR >= 0.95 (Global N)\nPBO <= 0.10 | WFO >= 0.50"]
  P1 --> K1B["Adaptive Sizing & Regimes (C05 + C06 + C07)\nML Ablation >= +0.10 Sharpe\nPairwise Corr <= 0.65 | 12% Vol Target"]

  P2 --> K2A["Execution Precision (C01 + C02 + C03)\nL5 Calib Error <= 2 bps\nSTP Virtual Netting + Hedge-First SPAN"]
  P2 --> K2B["Indian Tax Awareness (C10 + C21)\n30% BP vs 20%/12.5% CG Rules\nExact Cross-Broker FIFO + 112A"]

  P3 --> K3A["Pre-Trade Safety Gate (< 36.21 us)\nC19 (<10ns) + C16 (<5us)\nC03 (<20us) + C18 (<200ns)"]
  P3 --> K3B["Verified Containment (C19 + C20)\ntf-watchdog Cancel < 5s\n20/20 Chaos Drills (D01..D20) Green"]

  P4 --> K4A["Autonomous Overnight Loop (C11 + C15 + C17)\nMetal GPU Speedup >= 10x\n08:45 IST Hard Preemption"]
  P4 --> K4B["Glass-Box Cockpit & Alerts (C08 + C12 + UI)\nP0 Direct-Fire < 2s\n0-Paise Waterfall Replay"]

  classDef goal fill:#dbeafe,stroke:#1d4ed8,stroke-width:2.5px,color:#1e3a8a
  classDef alpha fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef eff fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef safe fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef ops fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef leaf fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class NS goal
  class P1,K1A,K1B alpha
  class P2,K2A,K2B eff
  class P3,K3A,K3B safe
  class P4,K4A,K4B ops
```

### 2.2 Master Financial, Statistical & Operational KPI Targets

| KPI Category | Metric | Hard Acceptance Target | Measurement Owner | Automated Enforcement Action |
|---|---|---|---|---|
| **Net Return Quality** | Live Portfolio Post-Cost Sharpe (annualized, rolling 126 sessions) | `>= 1.20` (after L5 slippage + C03 statutory fees) | [C08](../components/C08_decision_ledger_post_exit_rl.md), [C06](../components/C06_market_regime_engine.md) | Below `0.80` triggers C17 gap diagnosis & portfolio weight trim |
| **Stress Resilience** | Stressed Candidate Sharpe (`2×` slippage & fees in C04 Stage 4) | `>= 0.80` | [C04](../components/C04_automated_strategy_discovery.md), [C18](../components/C18_lifecycle_broker_approval_gates.md) | Hard block on Gate 1 `MICRO` promotion |
| **Net-of-Tax Compounding** | Net-of-cost-and-tax CAGR vs Indian 364-day T-Bill (`~6.8%`) | Excess net-of-tax CAGR `>= +8.0%` (`>= 15%` nominal net-of-tax target on deployed margin at `12%` annualized vol) | [C08](../components/C08_decision_ledger_post_exit_rl.md), [C21](../components/C21_indian_itr_tax_accounting.md) | Quarterly solo governance review; capital rotation away from tax-inefficient churn |
| **Risk-of-Ruin Bound** | Probability of `-25%` peak-to-trough equity drawdown (`10_000` block-bootstrapped Monte Carlo paths) | `< 0.1%` | [C03](../components/C03_indian_rms_span_charges.md), [C06](../components/C06_market_regime_engine.md), [C16](../components/C16_user_constraints_policy_engine.md) | C16 hard daily (`-2.0%`), weekly (`-4.5%`), monthly (`-8.0%`) circuit breakers + drawdown step-down |
| **Cost & Slippage Drag** | `(Implementation Shortfall + Statutory Fees) / Gross Alpha` | `<= 25%` portfolio-wide; `<= 35%` per live strategy | [C02](../components/C02_oms_l5_simulator.md), [C03](../components/C03_indian_rms_span_charges.md), [C08](../components/C08_decision_ledger_post_exit_rl.md) | Exceeding `35%` over `30` live fills moves strategy to C18 `PROBATION` |
| **Anti-Overfitting Proof** | Deflated Sharpe Ratio (`DSR`) using C14 global monotonic `N`, plus `PBO` | `DSR >= 0.95`, `PBO <= 0.10`, `WFO >= 0.50` | [C04](../components/C04_automated_strategy_discovery.md), [C14](../components/C14_permutation_search_registry.md) | Automatic rejection inside C04 Gauntlet; `180d` C14 zombie tag on retired specs |
| **Diversification Discipline** | Pairwise return correlation across active live strategies & free cash reserve | `corr <= 0.65`; unencumbered liquid cash `>= 20%` of total equity | [C06](../components/C06_market_regime_engine.md), [C18](../components/C18_lifecycle_broker_approval_gates.md) | C06 AMX covariance allocator caps correlated clusters; C18 rejects Gate 2/3 scaling |
| **Live Shadow Parity** | Minimum zero-capital `PAPER_SHADOW` validation before Gate 1 | `>= 10` live sessions AND `>= 30` trades; live/sim slippage delta `<= 2 bps` | [C02](../components/C02_oms_l5_simulator.md), [C08](../components/C08_decision_ledger_post_exit_rl.md), [C18](../components/C18_lifecycle_broker_approval_gates.md) | C18 Dossier generator refuses compilation until minimum evidence is satisfied |
| **ML Net Lift** | Out-of-sample Sharpe lift of [C05](../components/C05_strategy_ml_runtime_management.md) ML + [C07](../components/C07_position_management.md) Position Mgmt over base [C04](../components/C04_automated_strategy_discovery.md) | `>= +0.10` net Sharpe lift; PSI `< 0.25`; Brier delta `< +0.05` | [C05](../components/C05_strategy_ml_runtime_management.md), [C17](../components/C17_autonomous_alpha_loop.md) | Automatic fallback to base C04 rules + P1 alert on drift breach |
| **Execution & Containment** | Deterministic dispatch p99, Kill Latch, Watchdog cancel, Feed completeness | `< 36.21 µs` dispatch, `< 10 ns` kill check, `< 5 s` watchdog cancel, `>= 99.5%` ticks | [C01](../components/C01_broker_gateway_market_data.md), [C09](../components/C09_unified_deterministic_kernel.md), [C19](../components/C19_failsafe_kill_switch.md), [C20](../components/C20_chaos_verification_harness.md) | 20/20 C20 Chaos Drills (`D01..D20`) block any live deployment |

### 2.3 Indian Tax Efficiency & After-Tax Alpha Awareness

In India, ignoring tax classification can convert an apparently profitable `22%` pre-tax strategy into a mediocre after-tax return or trigger unexpected statutory interest and audit compliance failures. TrueFill makes tax efficiency a first-class input to portfolio construction and accounting via [C10](../components/C10_bitemporal_market_rules_ledger.md) and [C21](../components/C21_indian_itr_tax_accounting.md):

| Indian Trading Head | ITR Schedule | Effective Statutory Tax Regime (Post-23 Jul 2024 Finance Act, Date-Versioned in C10) | STT / CTT Deductibility | TrueFill Profitability & Portfolio Design Consequence |
|---|---|---|---|---|
| **F&O (NFO, BFO) & Commodities (MCX)** | Schedule BP (Non-Speculative Business) | Marginal slab rate (up to `30%` + surcharge + `4%` cess) | **Deductible** under Sec 36(1)(xv) | Must clear a higher pre-tax Sharpe hurdle (`>= 1.20` net of fees) because net profits face `~31.2%–39%` effective tax. F&O losses can offset non-salary business income and carry forward `8` AYs only if ITR is filed on time. |
| **Intraday Equity (MIS / Same-Day Square-Off)** | Schedule BP (Speculative Business) | Marginal slab rate (up to `30%` + surcharge + `4%` cess) | **Deductible** under Sec 36(1)(xv) | Speculative losses can **only** offset speculative gains (carry forward `4` AYs). TrueFill isolates intraday equity turnover separately so speculative losses never silently trap capital. |
| **Equity Delivery (`<= 365` days, STCG)** | Schedule CG (Sec 111A) | `20%` flat (+ surcharge + `4%` cess; `15%` before `23 Jul 2024`) | **Not deductible** | `10` percentage points cheaper than top-slab Business Profit; C03/C21 model non-deductible `0.1%` delivery STT explicitly so swing strategies do not over-churn. |
| **Equity Delivery (`> 365` days, LTCG)** | Schedule CG (Sec 112A) | `12.5%` above `₹1.25 Lakh` annual exemption (`10%` above `₹1.00 Lakh` before `23 Jul 2024`), with `31 Jan 2018` grandfathering | **Not deductible** | Highest after-tax compounding sleeve; C21 warns before selling a multi-broker FIFO lot within `15` days of crossing the `365`-day STCG-to-LTCG boundary. |

Additional statutory protections built into the mission:

1. **Zero Advance Tax Penalty Leakage:** C21 continuously projects quarterly Advance Tax liability (`15%` by `15 Jun`, `45%` by `15 Sep`, `75%` by `15 Dec`, `100%` by `15 Mar`) and notifies the operator `10` days early via [C12](../components/C12_notification_alerting_engine.md), preventing avoidable `1%/month` Sec 234B/234C interest drag.
2. **Sec 44AB Audit Visibility:** C21 computes exact ICAI F&O turnover daily and alerts at `75%` and `90%` of the `₹10 Crore` digital-turnover audit threshold (and Sec 44AD thresholds), eliminating surprise CA audit bills at year-end.
3. **Pure Live Tax Ledger:** Hard PostgreSQL constraints (`CHECK (mode = 'LIVE')` and `CHECK (is_virtual_netting = FALSE)`) guarantee paper trades and C02 internal STP virtual nettings never corrupt real statutory books.

### 2.4 Worked Indian Profitability & Cost-Drag Unit Economics (Exact Paise Example)

To verify that every KPI target in Section 2.2 is grounded in real Indian market arithmetic rather than abstract theory, consider a representative `₹25,00,000` (`₹25 Lakh`) active solo portfolio split across two tax sleeves (`₹15L` F&O/MCX margin sleeve at `12%` target annualized volatility + `₹10L` equity swing/delivery sleeve):

| Unit Economics Line Item | F&O / MCX Sleeve (`₹15L` Margin) | Equity Delivery Sleeve (`₹10L` Capital) | Combined Portfolio (`₹25L`) | Governing Component(s) |
|---|---|---|---|---|
| **Gross Realized Alpha (Annualized)** | `+₹4,50,000` (`+30.0%` gross) | `+₹2,20,000` (`+22.0%` gross) | `+₹6,70,000` (`+26.8%` gross) | [C04](../components/C04_automated_strategy_discovery.md), [C05](../components/C05_strategy_ml_runtime_management.md), [C06](../components/C06_market_regime_engine.md), [C07](../components/C07_position_management.md) |
| **L5 Implementation Shortfall (Slippage)** | `-₹49,500` (`11.0%` of gross) | `-₹11,000` (`5.0%` of gross) | `-₹60,500` (`9.0%` of gross) | [C02](../components/C02_oms_l5_simulator.md), [C08](../components/C08_decision_ledger_post_exit_rl.md) |
| **Statutory Charges (STT/CTT, Exchange, SEBI, Stamp, Brokerage + 18% GST)** | `-₹40,500` (`9.0%` of gross; STT deductible) | `-₹19,800` (`9.0%` of gross; STT non-deductible) | `-₹60,300` (`9.0%` of gross) | [C03](../components/C03_indian_rms_span_charges.md), [C10](../components/C10_bitemporal_market_rules_ledger.md) |
| **Total Cost + Slippage Drag (% of Gross)** | **`20.0%` (PASS `<= 25%`)** | **`14.0%` (PASS `<= 25%`)** | **`18.0%` (PASS `<= 25%`)** | [C08](../components/C08_decision_ledger_post_exit_rl.md) |
| **Pre-Tax Net Trading Profit** | `+₹3,60,000` (`+24.0%`) | `+₹1,89,200` (`+18.9%`) | `+₹5,49,200` (`+22.0%`) | [C08](../components/C08_decision_ledger_post_exit_rl.md) |
| **Estimated Indian Income Tax (Inc. 4% Cess)** | `-₹1,12,320` (`31.2%` Schedule BP slab) | `-₹26,957` (blended `20%` STCG / `12.5%` LTCG above `₹1.25L` exemption) | `-₹1,39,277` (`25.4%` blended) | [C21](../components/C21_indian_itr_tax_accounting.md) |
| **After-Tax Net Compounding Profit** | **`+₹2,47,680` (`+16.5%` net)** | **`+₹1,62,243` (`+16.2%` net)** | **`+₹4,09,923` (`+16.4%` net-of-tax)** | Mission North Star |

Key takeaway for solo portfolio design:
- Even when gross alpha on Equity Delivery (`+22%`) is `800 bps` lower than F&O (`+30%`), its **after-tax** net return (`+16.2%`) nearly ties F&O (`+16.5%`) because Schedule CG rates (`20%` / `12.5%`) beat Schedule BP (`31.2%+`) while consuming lower brokerage and slippage.
- Any strategy whose combined slippage + statutory cost drag climbs from `18%` to `40%` loses `₹1,47,400/year` directly from compounding — proving why [C02](../components/C02_oms_l5_simulator.md) STP virtual netting, [C03](../components/C03_indian_rms_span_charges.md) exact charge modeling, and [C08](../components/C08_decision_ledger_post_exit_rl.md) zero-paise attribution waterfalls pay for themselves continuously.

### 2.5 Capital Scaling Ladder & Automated Drawdown Step-Down Schedule

Live capital scales strictly through [C18](../components/C18_lifecycle_broker_approval_gates.md) signed gates and automatically steps down under [C16](../components/C16_user_constraints_policy_engine.md) policy rules:

| Stage / Drawdown Band | Strategy Capital Allocation Cap | Max Daily Loss Cap | Max Open Risk / Leverage | Entry Requirement / Automated Action |
|---|---|---|---|---|
| **Stage 0: `PAPER_SHADOW`** | `₹0` real capital (`100%` live-feed paper) | Simulated `-2.0%` | Virtual `1x` | C04 Gauntlet + C05/C07 ablation passed (`>= 10` sessions & `>= 30` trades required). |
| **Stage 1: Gate 1 `MICRO`** | `<= 2%` of total equity (max `1–2` F&O lots) | `-0.5%` portfolio | Defined-risk or hedged only | Human TOTP mints 283B `TRUEFILL-CERT-V1`; requires `>= 20` live trades & parity `<= 2 bps`. |
| **Stage 2: Gate 2 `SCALED`** | `<= 8%` of total equity | `-1.0%` portfolio | C03 `7×3` stress `<= 4%` equity | Human TOTP promotion; `corr <= 0.65`, live Sharpe `>= 1.0`, `0` CUSUM soft alerts. |
| **Stage 3: Gate 3 `FULL`** | Up to C06 AMX target (`<= 20%` per strategy) | `-2.0%` portfolio | `12%` annualized vol target; `>= 20%` free cash | Human TOTP promotion; `>= 60` live sessions across `>= 2` C06 regimes. |
| **Drawdown Step-Down Tier 1 (`-5%` to `-10%` DD)** | Auto-halve new opening size (`0.50×`) | Tighten daily cap to `-1.25%` | Block new `Gate 2`/`Gate 3` promotions | Automatic C16 step-down (`RFC-C16-01`); zero human hesitation. |
| **Drawdown Step-Down Tier 2 (`-10%` to `-15%` DD)** | Auto-quarter new opening size (`0.25×`) | Tighten daily cap to `-0.75%` | `DRAIN_ONLY` on weakest CUSUM strategies | Mandatory weekend C08 root-cause audit before restoring full size. |
| **Hard Capital Floor (`>= -15%` Peak-to-Trough DD)** | **`0%` new openings (Global `HALT`)** | `₹0` new risk | `RiskReducing` & `EmergencyFlatten` only | C19 Global Halt latches automatically; requires full post-mortem + 2-step TOTP re-arm. |

### 2.6 Multi-Sleeve Portfolio Diversification Targets (`corr <= 0.65`)

Consistent profitability cannot rely on a single market regime (for example only short-volatility option selling, which blows up during VIX spikes, or only directional breakouts, which bleed in sideways chop). TrueFill targets balanced exposure across five low-correlation Indian sleeves managed dynamically by [C06](../components/C06_market_regime_engine.md) and fed by [C17](../components/C17_autonomous_alpha_loop.md) Stage 1 gap diagnosis:

| Portfolio Sleeve | Target Market Segment(s) | Favorable C06 Regimes | Target Risk Weight Band | Primary Alpha & Protection Mechanics |
|---|---|---|---|---|
| **1. Index & Stock Options VRP / Defined-Risk Income** | `NFO`, `BFO` | Low-Vol Range, Post-Event Vol Crush | `20%–35%` | Hedge-First SPAN baskets (C02), GEX/VRP filters (C04), delta/expiry auto-rolling (C07), BOCPD crash brake (C06). |
| **2. Directional Intraday & Multi-Day Momentum** | `NFO`, `NSE` | Trending Bull, Trending Bear, Vol Expansion | `15%–30%` | Causal ORB/CPR/BOS + L5 OBI confirmation (C04), House-Money pyramiding `<= 1.0R` (C07), meta-label sizing (C05). |
| **3. Short-Horizon Mean Reversion & Microstructure** | `NSE`, `NFO` | Mean-Reverting Chop, Balanced Range | `10%–20%` | L5 CVD/OBI exhaustion (C04), strict `<= 25%` fee drag cap (C08), STP virtual internal netting (C02). |
| **4. MCX Evening Commodities Diversification** | `MCX` (`GOLD`, `SILVER`, `CRUDEOIL`, `NATURALGAS`) | Macro Inflation / Global FX-Commodity Trends | `10%–20%` | Low equity-beta evening alpha (`17:00–23:30/23:55 IST` US-DST aware via C10), C03 tender-period blocks. |
| **5. Tax-Efficient Equity Delivery Swing / Positional** | `NSE`, `BSE` (CNC Delivery) | Structural Bull, Sector Rotation | `15%–30%` | `20%` STCG / `12.5%` LTCG tax advantage over `30%` BP, C21 `365`-day holding-period cliff awareness, PIT fundamentals. |

Mathematical diversification gain: combining `5` sleeves with individual post-cost Sharpe `0.85–1.00` and enforced pairwise correlation `<= 0.65` (average `~0.25`) raises blended portfolio Sharpe above `1.50` while shrinking `-25%` Risk-of-Ruin probability well below the `< 0.1%` mission ceiling.

---

## 3. Zero-Bloat Proof — Complete 24-Component Profitability Mapping (`C01..C23 + UI`)

> **Authoritative Spec Baseline:** `106` total `.md` docs (incl. `context/*.md` & `design/paper/README.md`) · `102` Paper screens (`16` pages, `13` UI views, `93` semantic tokens, `20` shared components) · `3` live brokers (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX; `Sim=255`) · `24` components (`C01..C23 + UI`) · `22` workspace `crates/tf-*` (`20` `#![forbid(unsafe_code)]` incl. single shared pure-Rust feature pipeline in `crates/tf-strategy/src/features.rs`, `crates/tf-screener`, `crates/tf-analytics` + `2` audited unsafe leaves `tf-sys-apple` & `tf-shm`) · `18` migrations (`m0007..m0024`) · `120` unique tables · `93` ADRs · `58` RFCs · `26` races (`RACE-01..RACE-26`) · `14` `ARCH-*` (`ARCH-01..ARCH-14`) · `20` C20 Chaos Drills (`D01..D20`) · `18` external updaters · `~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD) · `370` total beads (`298` atomic `< 5 min` tasks).

Every single component (`C01`–`C23` and `UI`) exists to serve one or more of four mission pillars:

- **(A) Alpha Generation** — Discovering, validating, and adapting genuine out-of-sample return edge.
- **(B) Execution, Cost & Tax Leakage Reduction** — Retaining gross alpha by minimizing slippage, exchange/broker fees, margin inefficiency, and tax friction.
- **(C) Capital Survival & Tail Protection** — Bounding Risk-of-Ruin `< 0.1%` against market shocks, software bugs, broker failures, and human emotional tilt.
- **(D) Solo-Ops Automation** — Compressing maintenance to `<= 15 min/day` and `<= 60 min/week`.

| ID | Component Spec | Primary Pillar | Secondary Pillar | Direct Profitability / Survival Mechanism | Quantifiable KPI Owned | Financial Damage If Removed |
|---|---|---|---|---|---|---|
| **C01** | [Broker Gateway & Market Data](../components/C01_broker_gateway_market_data.md) | **(B) Cost & Execution** | **(C) Survival** | Aggregates 3 segment-locked live brokers (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX; `Sim=255`) into zero-alloc 256B `TickL5` (`< 20 µs`), automates OpenBao TOTP auth, fetches live `LiveBrokerAccountState` (`ADR-C03-04`), enforces SEBI static-IP/OPS + `20%` emergency reserve. | Feed uptime `>= 99.5%`; decode `< 20 µs`; `0` unrecovered gaps | Single broker WS drop blinds live options books and strands open positions. |
| **C02** | [TrueFill OMS & L5 Simulator](../components/C02_oms_l5_simulator.md) | **(B) Cost & Execution** | **(C) Survival** | Self-calibrating L5 matching prevents fantasy fills in research; `Ambiguous` recon stops duplicate orders; Hedge-First baskets preserve SPAN margin; SEBI STP virtual netting saves `100%` statutory fees on crossing internal strategies. | Sim-vs-live slippage delta `<= 2 bps`; `0` duplicate orders | Backtests overstate Sharpe by `0.5–1.5`; timeouts double live positions; short legs reject for full margin. |
| **C03** | [Enterprise Indian RMS & SPAN](../components/C03_indian_rms_span_charges.md) | **(C) Survival** | **(B) Cost & Execution** | 16-scenario local SPAN (`< 100 µs`) + Dual Truth `max(local, broker)` anchored strictly to live-fetched `LiveBrokerAccountState` (zero assumed capital, `ADR-C03-04`), 50:50 collateral check, 4-snapshot peak-margin sim, `T-4..T0` physical delivery ramp, ITM `0.125%` STT expiry block, exact `i128 -> Paise` charges. | Fee accuracy `±₹0.05`; SPAN within `±5%`; `0` peak-margin penalties | One ITM expiry exercise or 50:50 shortfall triggers severe broker penalties or forced auto-square-off. |
| **C04** | [Automated Strategy Discovery](../components/C04_automated_strategy_discovery.md) | **(A) Alpha** | **(B) Cost & Execution** | Generates strictly causal `StrategyIr` rules across 7 feature families (incl. L5 OBI & Black-76 GEX/VRP) and kills false positives via 6-stage CPCV/WFO/DSR(`N`)/PBO/`2×`-cost gauntlet. | `DSR >= 0.95`; `PBO <= 0.10`; `0` repainting features | Manual guesswork or naive grid search deploys curve-fit strategies that bleed capital immediately live. |
| **C05** | [Strategy-Conditioned ML](../components/C05_strategy_ml_runtime_management.md) | **(A) Alpha** | **(B) Cost & Execution** | Meta-labeling GBDT filters low-EV entries, sizes via fractional Kelly (`0.25`), tunes quantile MAE/MFE stops, and runs compiled `crates/tf-ml` in `< 250 µs` with hard clamps and PSI/Brier auto-fallback. | OOS net Sharpe lift `>= +0.10`; inference `< 250 µs` | Trades take full size in low-edge chop and leave `15–30%` of risk-adjusted return on the table. |
| **C06** | [Market Regime Engine](../components/C06_market_regime_engine.md) | **(C) Survival** | **(A) Alpha** | Forward-only Student-t HMM + Adams-MacKay BOCPD (`>= 0.85` asymmetric brake) routes capital via NIG Affinity and AMX correlation-capped (`0.65`) `12%` vol targeting. | `corr <= 0.65`; flash-crash de-risk in seconds | Trend strategies bleed in range chop; short-vol strategies blow up during sudden volatility spikes. |
| **C07** | [Position Management Engine](../components/C07_position_management.md) | **(A) Alpha** | **(C) Survival** | Integer-paise House-Money pyramiding (`<= 1.0R` locked risk), anti-martingale block, 3-stage runners, delta/expiry F&O rolling, free-trade spreads, and `2.5×` cost-aware Delta/Gamma hedging. | Worst-case add-on risk `<= 1.0R`; net roll savings `> 2.5×` cost | Winners exit too early while option shorts sit unrolled into expiry gamma risk. |
| **C08** | [Decision Ledger & Post-Exit RL](../components/C08_decision_ledger_post_exit_rl.md) | **(A) Alpha** | **(B) Cost & Execution** | Zero-paise telescoping attribution waterfall isolates alpha vs slippage vs fees vs timing; `+5m..Expiry` counterfactuals and `pgvector` HNSW feed C05 Offline RL and weekly diagnosis. | Waterfall error `= 0 paise`; RL coverage `>= 98%` | Operator flies blind on *why* a live strategy underperforms (alpha decay vs slippage vs early exit). |
| **C09** | [Unified Deterministic Kernel](../components/C09_unified_deterministic_kernel.md) | **(B) Cost & Execution** | **(C) Survival** | Single pure-Rust `step()` state machine across Backtest/Train/Optimize/Paper/Live with `TFWL` WAL and `syn` AST nondeterminism ban guarantees zero research-to-live drift. | `0 paise` replay delta; `< 3 s` crash recovery; `< 36.21 µs` dispatch | Subtle research-vs-live divergence silently invalidates every backtest and makes bugs non-reproducible. |
| **C10** | [Bi-Temporal Market Rules Ledger](../components/C10_bitemporal_market_rules_ledger.md) | **(B) Cost & Execution** | **(C) Survival** | `EXCLUDE USING gist` bi-temporal exchange calendars, US-DST MCX hours, historical lot/freeze/ban/fee/tax schedules, and 112A grandfathering eliminate future leakage and stale-rule rejections. | `< 100 ns` snapshot lookup; `0` stale-lot/holiday failures | Exchange lot revisions, statutory STT hikes, or US-DST MCX shifts cause broken orders and false backtests. |
| **C11** | [Resumable Job & Workflow Engine](../components/C11_resumable_job_workflow_engine.md) | **(D) Solo-Ops** | **(C) Survival** | Fenced `lease_token` checkpoints, market-calendar Pre-Market DAG (`08:30 IST`), and Lane 3 preemption at `08:45 IST` / thermal/memory pressure protect live trading while automating 24/7 jobs. | `0` duplicate job commits; `100%` Lane 3 preemption by `08:45 IST` | Crashed backfills restart from zero; background research starves live execution P-cores during market open. |
| **C12** | [Notification & Alerting Engine](../components/C12_notification_alerting_engine.md) | **(D) Solo-Ops** | **(C) Survival** | `< 2 s` P0 direct-fire failover across Telegram/PWA/ntfy/Email, compile-time `RedactedText` secret scrubbing, `09:00`/`15:45` cards, and authenticated 2-way Telegram `/kill` & `/approve`. | P0 delivery `< 2 s` (`< 5 s` failover); `0` secret leaks | Operator misses critical auth failures, margin warnings, or kill trips while away from desktop. |
| **C13** | [Medallion Data Pipeline](../components/C13_medallion_data_pipeline.md) | **(B) Cost & Execution** | **(A) Alpha** | Immutable Bronze + Silver/Gold `16 KiB`-aligned Arrow/Zstd Parquet + DataFusion (`< 500 ms` scans), `DQ-01..07` quality gates, PIT `ASOF JOIN`, BLAKE3 dataset pinning, and `rclone crypt` offsite backup. | `DQ >= 99.5%`; 1-day chain scan `< 500 ms`; `0` lookahead | Corrupted or lookahead-polluted option data poisons every strategy and ML model trained downstream. |
| **C14** | [Permutation & Search Registry](../components/C14_permutation_search_registry.md) | **(A) Alpha** | **(D) Solo-Ops** | 7-pass RFC 8949 CBOR AST dedup, trigger-locked monotonic `global_n` for honest DSR, `2–16 GiB` auto-scaled SSD memoization (`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`, `90d` losing-trial blob TTL, `5×+` speedup), dead-zone priors, and `180d` anti-zombie block. | `>= 5×` research speedup; `0` hidden p-hacking resets | Search wastes compute re-testing equivalent variants and secretly resets `N` to produce false discoveries. |
| **C15** | [Apple Silicon Compute Engine](../components/C15_apple_silicon_compute_engine.md) | **(D) Solo-Ops** | **(A) Alpha** | Single-host unknown-hardware auto-detection via `tf-compute::host_probe` (`tf-cli host detect` -> `infra/.env.host-auto`, `sysinfo 0.33`): `MetalBackend` (`>= 100M` Black-76/sec) + `16 KiB` zero-copy Unified Memory + AMX on Apple Silicon vs `CpuSimdBackend` on any unknown Linux cloud VM (`ADR-C15-04`). | `>= 100M` Black-76/sec (Metal); CPU/Metal parity `<= 1e-5`; `$0` mandatory cloud GPU | Cloud GPU bills erode solo profits; unpinned workloads cause tail-latency jitter on live execution threads. |
| **C16** | [User Constraints & Policy Engine](../components/C16_user_constraints_policy_engine.md) | **(C) Survival** | **(D) Solo-Ops** | `< 5 µs` `Strictest-Wins` 5-domain policy table enforces hard personal loss/capital/segment caps, **`MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`** (`ADR-C16-04`), exempts `RiskReducing`/`EmergencyFlatten`, and enforces server-side Anti-Tilt Lock during market hours. | `< 5 µs` gate; `0` intraday tilt-loosening bypasses; `<= 1` active underlying/broker | Human emotional tilt after a losing morning overrides risk caps and causes catastrophic revenge drawdowns. |
| **C17** | [Autonomous Alpha Loop](../components/C17_autonomous_alpha_loop.md) | **(D) Solo-Ops** | **(A) Alpha** | Runs 7-stage overnight glass-box AutoFactory (`Gap -> C04 -> C14/C15 -> Gauntlet -> C05/C07 Ablation -> 10-slot Shadow -> C18 Dossier`) with triple-wall live isolation and `$0` local Ollama default. | Continuous R&D with `0 min/day` manual sweeps; `0` live breaches | Solo operator lacks hours to manually refresh decaying strategies across changing market regimes. |
| **C18** | [Lifecycle & Broker Approval Gates](../components/C18_lifecycle_broker_approval_gates.md) | **(C) Survival** | **(A) Alpha** | Enforces 9-state `(Strategy x Broker)` progression (`PAPER_SHADOW -> MICRO -> SCALED -> FULL`), OpenBao Ed25519 283B `TRUEFILL-CERT-V1` (`< 200 ns`), CUSUM decay auto-demotion, and zero-overlap broker migration. | `< 200 ns` cert check; `0` uncertified live orders | Unproven or silently decaying strategies continue sizing up real money across wrong broker accounts. |
| **C19** | [Fail-Safe Kill Switch](../components/C19_failsafe_kill_switch.md) | **(C) Survival** | **(D) Solo-Ops** | `< 10 ns` `AtomicU64` `384 B` (`3 × 128 B` cache lines, `#[repr(C, align(128))]`) POSIX SHM `WatchdogShmRegion` (`/tf_kill_watchdog_v1`, `crates/tf-shm`), standalone `bins/tf-watchdog` OS binary (`3 s` dead-man), 7-phase short-first flatten ([C18/C19 Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)), out-of-band `127.0.0.1:9199/oob-kill/trip`, 2-step TOTP re-arm. | `< 10 ns` latch; `< 5 s` orphan cancel; `100%` fail-closed boot | Process hang, infinite order loop, or panic during a crash leaves live orders open and unmonitored. |
| **C20** | [Chaos & Verification Harness](../components/C20_chaos_verification_harness.md) | **(C) Survival** | **(B) Cost & Execution** | Proves 20 Indian-market nightmare drills (`D01..D20`: `kill -9`, `SIGSTOP`, HTTP 500 flatten, flash crash, dup fills, DB pause, tampered cert, ITM trap, FIFO/paper guard, host session lock, screener failover, `Disaster SL-L` race, `OTR 35:1`, ISP blackout, RL DR-OPE rollback, `08:45 IST` pre-market risk/Top-20, expiry `+2%` ELM, CAS lockout & `15:05/15:00/22:55 IST` auto-flat) on loopback-only mocks before any live rupee. | `20/20` drills passing in `< 4 min` CI | Safety mechanisms look right on paper but fail silently the first time a real broker outage hits. |
| **C21** | [Indian ITR Tax & Accounting](../components/C21_indian_itr_tax_accounting.md) | **(B) Cost & Execution** | **(D) Solo-Ops** | Automates cross-broker `(PAN, ISIN)` FIFO, 112A grandfathering, C10 date-versioned rates, ICAI turnover/44AB, Advance Tax 234B/C projections, `> ₹1` contract-note diff, and 8-file CA pack. | `±₹1.00` FY broker parity; `< 2 s` CA pack; `₹0` tax penalties | Multi-broker FIFO chaos causes inaccurate ITR filings, overpaid tax, Sec 234B/C interest, or notice risk. |
| **C22** | [Autonomous Screener](../components/C22_autonomous_instrument_screener.md) (`SUB-C22`, `crates/tf-screener`) | **(D) Solo-Ops** | **(B) Cost & Execution** / **(A) Alpha** | Pure-integer zero-unsafe scorer dynamically ranks NSE/BSE/NFO/BFO/MCX into Top-20 per broker (`<= 52` active live symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX) -> **`~15 GB/yr` live capture (`~42–60 MB/trading day`) + `~14 GB` 2021–2024 cold 1m OHLCV = `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD, `ADR-C13-07`)**. | Bounded tier budgets; `0` wasted illiquid subscriptions; `16:45 IST` daily + Sun `18:00 IST` weekly refresh | Unbounded capture floods host SSDs, wastes broker WS slots, and dilutes alpha across illiquid wide-spread contracts. |
| **C23** | [Data Analytics & Readiness](../components/C23_data_analytics_and_readiness.md) (`SUB-C23`, `crates/tf-analytics`) | **(C) Survival** | **(D) Solo-Ops** / **(B) Cost & Execution** | Zero-copy Parquet footer scanner (`< 15 MB/yr` PG metadata, `0` duplicated ticks), gap classifier + 1-click C11 backfill, `ATM ± 10` option-chain health, `Float16` saturation monitor, and fail-closed 4-stage readiness gates (`BACKTESTING`, `MODEL_TRAINING`, `PAPER_TRADING`, `LIVE_TRADING`) refreshed `02:45 IST` nightly & `08:40 IST` pre-market. | `0` undetected silent gaps or `Float16` clips; `< 15 MB/yr` PG rollups; `100%` fail-closed gate enforcement | Backtests, ML models, or live trades silently run on incomplete, synthetic-polluted, or clipped datasets causing real capital losses. |
| **UI** | [Operator Command Center UI](../components/UI_operator_command_center.md) | **(D) Solo-Ops** | **(C) Survival** | React 19 PWA with error-isolated Sticky Kill Header (`LIVE` `#be123c` vs `PAPER` `#1d4ed8`), `150 ms` server-conflated WS proxy (zero browser math), and 13 progressive views (incl. `Data Analytics`) tailored to `<= 15 min/day` ops. | `60 fps` under `500`-symbol bursts; `0` browser trading math | Slow or confusing UI causes accidental live/paper mistakes or wastes hours digging through raw logs. |

### 3.3 Quantified Cost-Avoidance Ledger (Why Survival Engineering Compounds Faster Than Raw Alpha)

For a solo Indian F&O and equity trader running `₹25L–₹1Cr` capital, preventing **one** catastrophic infrastructure or tax failure per year saves more money than discovering two average strategies:

| Preventable Solo-Trading Disaster | Typical Rupee Impact (`₹25L` Account) | TrueFill Architectural Safeguard | Verified Proof Gate |
|---|---|---|---|
| **Unhedged Short Option Orphan During `5%` Gap** | `-₹2,50,000` to `-₹6,00,000` (`-10%` to `-24%`) | [C02](../components/C02_oms_l5_simulator.md) Hedge-First Baskets + [C19](../components/C19_failsafe_kill_switch.md) 7-phase short-first flatten + `tf-watchdog` `< 5 s` cancel | C20 Drills 1, 2, 5, 6 |
| **Duplicate Position From Blind HTTP Timeout Retry** | `-₹75,000` to `-₹3,00,000` (`2×` unintended leverage) | [C02](../components/C02_oms_l5_simulator.md) `OrderState::Ambiguous` mandatory broker `order_book` recon on 18-char `broker_tag` | C20 Drill 4 |
| **Expiry-Day Long ITM Option Exercise (`0.125%` STT Trap)** | `-₹25,000` to `-₹1,50,000` per expiry mistake | [C03](../components/C03_indian_rms_span_charges.md) ITM expiry block + [C07](../components/C07_position_management.md) automated `T-4`/`T-1 14:00 IST` roll & square-off | C20 Drill 9 |
| **Overfit Strategy Promoted Without Multiple-Testing Penalty** | `-₹1,00,000` to `-₹2,50,000` slow bleed over 2 months | [C14](../components/C14_permutation_search_registry.md) trigger-locked monotonic `global_n` + [C04](../components/C04_automated_strategy_discovery.md) `DSR >= 0.95` & `PBO <= 0.10` + `10`-day shadow gate | C04 & C14 Phase 3 Exit |
| **Emotional Revenge Sizing After Morning Loss** | `-₹1,50,000` to `-₹5,00,000` in one afternoon | [C16](../components/C16_user_constraints_policy_engine.md) server-enforced `is_loosening` Anti-Tilt Lock blocking intraday limit raises | C16 Unit & Integration Suite |
| **Unnecessary Brokerage & STT on Self-Crossing Strategies** | `-₹30,000` to `-₹90,000` / year pure friction | [C02](../components/C02_oms_l5_simulator.md) pre-trade SEBI STP + double-entry virtual internal netting (`₹0` exchange fee, excluded from C21 tax) | C02 + C20 Drill 12 |
| **Late Advance Tax (`Sec 234B/C`) + Messy Multi-Broker FIFO** | `-₹25,000` to `-₹80,000` / year interest & CA cleanup | [C21](../components/C21_indian_itr_tax_accounting.md) quarterly Advance Tax alerts, exact cross-broker `(PAN, ISIN)` FIFO, `< 2 s` 8-file CA pack | C21 Golden FY Parity |

### 3.4 Product Acceptance Criteria Across Phases 1–4 (Solo Operator View)

TrueFill ships real solo value incrementally at the end of every build phase defined in [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md):

| Release Milestone | Solo Operator Capability Unlocked | Mandatory Product Acceptance Proof |
|---|---|---|
| **Milestone 1 (Phase 1 Exit)** | Automated `08:30 IST` pre-market rules + broker login + reliable 3-broker L5 capture + `< 2 s` P0 Telegram/PWA alerts. | `5` consecutive full NSE/NFO/MCX sessions captured at `>= 99.5%` completeness with `<= 5 min/day` human effort and `0` leaked secrets. |
| **Milestone 2 (Phase 2 Exit — First Live Rupee Gate)** | Deterministic pure-Rust trading engine, exact Indian SPAN & statutory fees, personal Anti-Tilt constraints, Ed25519 certs, `< 10 ns` kill switch, standalone `tf-watchdog`. | `0 paise` WAL replay delta, `< 36.21 µs` dispatch, `20/20` C20 Chaos Drills (`D01..D20`) green, and `1`-lot manual live trade reconciled to contract note within `±₹0.05`. |
| **Milestone 3 (Phase 3 Exit — Research Flywheel)** | Apple Silicon Metal GPU sweeps (`>= 100M` Black-76/sec), causal C04 discovery without p-hacking, House-Money pyramiding & option rolling, zero-paise C08 waterfall replay. | Planted synthetic edge rediscovered while `1_000` random walks yield `0` winners; CPU-vs-Metal parity `<= 1e-5`; `0 paise` waterfall delta. |
| **Milestone 4 (Phase 4 Exit — Full Autonomous Compounding)** | Strategy-conditioned `< 250 µs` ML overlays, HMM + BOCPD regime allocation, overnight C17 AutoFactory feeding C18 dossiers, complete FY ITR-2/ITR-3 Tax Desk. | ML ablation `>= +0.10` OOS Sharpe lift; overnight AutoFactory preempts cleanly by `08:45 IST`; C21 matches real broker FY tax P&L within `±₹1.00`. |

---

## 4. Solo Operator Cadence — Daily, Weekly, Monthly & Financial-Year Journeys

### 4.1 Automated + Human 24-Hour & Weekly Cadence Flow

```mermaid
flowchart LR
  subgraph AUTO_AM["08:30-08:55 IST (Automated C11 Pre-Market DAG)"]
    A1["08:40 Soft-Stop\n08:45 Hard Preempt\nC17 Lane 3 Research"]
    A2["08:30 C10 Rules Sync\nHolidays, Lots, Bans,\nSPAN & Fees"]
    A3["08:35 C01 3-Broker\nOpenBao TOTP Auth +\nLiveBrokerAccountState Sync"]
  end

  subgraph HUMAN_AM["08:55-09:05 IST (Human <= 10 min)"]
    H1["Read 09:00 C12\nGreen-Light Card\n(Manual OAuth ONLY if\nBroker CAPTCHA Triggered)"]
  end

  subgraph LIVE_DAY["09:15-15:30 IST (Autonomous Live NSE/BSE/NFO/BFO)"]
    L1["P-Core C09 Kernel\n(<36.21us Dispatch)\nC19 + tf-watchdog Active"]
    L2["Zero Babysitting\nOnly P0/P1 Interrupts\nReach Operator"]
  end

  subgraph CLOSE_MCX["15:30-23:55 IST (Post-Close + MCX + Nightly)"]
    H2["15:45 Human <= 5 min\nScan EOD Attribution\n& Fill Recon Card"]
    A4["16:00-18:00 C13 Silver/Gold\nParquet, C08 Counterfactuals,\nC21 Nightly Tax Ledger"]
    A5["17:00-23:30/23:55 IST\nMCX Live (US-DST Aware)"]
  end

  subgraph NIGHT_WKND["23:55-08:40 IST & Weekend Governance"]
    A6["Overnight E-Core + Metal\nC17 AutoFactory Discovery\nC14 Registry + C05 Training"]
    H3["Weekend <= 60 min\nReview C18 Dossiers (TOTP),\nC08 Leaks & C10 Radar"]
  end

  A1 --> A2 --> A3 --> H1 --> L1 --> L2 --> H2 --> A4 --> A5 --> A6 --> A1
  A6 --> H3 --> A2

  classDef auto fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef human fill:#fef3c7,stroke:#b45309,stroke-width:2px,color:#78350f
  classDef live fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef night fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class A1,A2,A3,A4 auto
  class H1,H2,H3 human
  class L1,L2 live
  class A5,A6 night
```

### 4.2 Weekday Daily Operator Journey (`08:30–23:55 IST` — Human Budget `<= 15 min/day`)

| Time Window (IST) | Actor | Concrete Operations Executed | Failure Handling |
|---|---|---|---|
| `08:30–08:45` | **Autonomous (`C11` Lane 1)** | C10 refreshes NSE/BSE/MCX holiday, lot-size, freeze-qty, MWPL ban, SPAN `.spn`, and statutory fee tables; C17 receives soft-stop at `08:40` and hard Lane 3 preemption at `08:45` so P-cores and Unified Memory are `100%` clear. | If any non-critical secondary feed fails, DAG logs `DEGRADED_CONTINUE`; missing C10 rules or failed SPAN keeps trading halted fail-closed. |
| `08:45–08:55` | **Autonomous (`C01`, `C03`, `C19`)** | C01 performs automated OpenBao TOTP/OAuth login across all 3 live brokers (`Dhan=1`, `Zerodha=2`, `Fyers=3`), syncs live `LiveBrokerAccountState` & cash/collateral 50:50 ratios into C03 (`ADR-C03-04`), verifies `bins/tf-watchdog` heartbeat on the `384 B` (`3 × 128 B` cache lines) `WatchdogShmRegion` (`/tf_kill_watchdog_v1`), and runs pre-open boot quorum. | If a broker presents a CAPTCHA, C01 never attempts bypass (`ADR-C01-03`); C12 sends a P1 Telegram/PWA deep-link for `30 s` manual login while unaffected brokers proceed. |
| `08:55–09:05` | **Solo Human (`<= 10 min`)** | Inspects the `09:00 IST` C12 Green-Light Card and UI Live Overview: verifies active broker count, free cash `>= 20%`, zero stale C18 certs, and zero unexpected overnight position mismatches. | Operator taps manual broker OAuth link if needed, or leaves system armed. Zero manual parameter tweaking. |
| `09:15–15:30` | **Autonomous (`C09`, `C02`, `C03`, `C06`, `C07`, `C19`)** | `tf-market-ingestor` and `tf-trading-engine` execute live certified strategies on Apple Silicon P-cores (`< 36.21 µs` deterministic path); `C01` reconciles fills every `15–30 s`; `C16` enforces Anti-Tilt Lock; `C03` guards `T-4..T0` delivery ramps and `14:00 IST` expiry rolls. | Human is interrupted **only** by P0/P1 alerts (Kill Switch trip, broker disconnect, CUSUM hard breach, margin `> 85%`) with 2-way Telegram `/kill` or Sticky Kill Header. |
| `15:30–15:50` | **Solo Human (`<= 5 min`)** | Scans the `15:45 IST` C12 End-of-Day Summary Card: realized vs unrealized net PnL (exact paise), attribution waterfall (alpha vs slippage vs fees), shadow strategy scores, and broker position parity (`0` discrepancies). | Any `> ₹1` reconciliation mismatch opens an investigation ticket in C08/C21 for evening review. |
| `16:00–18:30` | **Autonomous (`C11` Lane 2, `C13`, `C22`, `C08`, `C21`)** | C13 compacts Bronze ticks (`7d`/`14d`/`30d` disk-tiered retention, `3` `112 KiB` `zstd 0.13` dicts) via `CompactL5Codec` v2 into **`~15 GB/yr` live capture (`~42–60 MB/trading day`, `~29 GB` 5-yr bootstrap, `<= 45 GB` cap, `ADR-C13-07`, `0 GB` permanent Gold)** with `usb_vault_crypt` (`/Volumes/TrueFillVault`) backup (+ optional Tier-1 `gdrive_ultra_crypt`, zero lock-in); **C22 runs daily `16:45 IST` tier refresh**; C08 computes `+5m..EOD/+1d` counterfactuals and `pgvector` embeddings; C21 updates live FY FIFO & tax projections (`< 50 MB/yr` permanently online). | Resumable fenced `lease_token` checkpoints automatically recover across restarts with `0` duplicate writes. |
| `17:00–23:30 / 23:55` | **Autonomous (`C09`, `C10`)** | MCX commodities session executes under C10's dynamic IANA `America/New_York` US-DST close schedule (`23:30 IST` summer, `23:55 IST` winter) with tender-period & staggered-delivery blocks enforced by C03. | Independent MCX segment scope allows halting MCX without affecting next-day NSE setup. |
| `23:55–08:40` | **Autonomous (`C11` Lane 3, `C15`, `C17`)** | On whatever single host is running (auto-sized by `crates/tf-compute::host_probe` -> `infra/.env.host-auto`, `sysinfo 0.33`: `MetalBackend` on Apple Silicon or `CpuSimdBackend` on any unknown Linux cloud VM, AC-only guard on battery-powered laptops), `tf-research-worker` and `tf-ml-service` run Lane 3 overnight research (`Docker RAM = clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`, `C14 memo = clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB` w/ `90d` losing-trial blob TTL): Stage 1 gap diagnosis, C04 causal discovery, C14 deduplicated sweeps, C05/C07 ablation, and shadow candidate promotion prep. | Auto-throttles on `MEMORYPRESSURE_CRITICAL`, battery unplug, or `< 15%` SSD free space; always yields by `08:45 IST`. |

### 4.3 Weekly Governance Journey (Saturday / Sunday — Human Budget `<= 60 min/week`)

1. **Review C18 Promotion Dossiers (`20 min`):** Inspect strategies that cleared C04 Gauntlet, C05/C07 ablation (`>= +0.10` Sharpe), and `>= 10` sessions / `>= 30` trades in `PAPER_SHADOW`. Approve (`Gate 1 MICRO`, `Gate 2 SCALED`, or `Gate 3 FULL`) via RFC 6238 TOTP to mint an OpenBao Ed25519 283-byte `TRUEFILL-CERT-V1`, or reject with a reason code so C14 records dead-zone feedback.
2. **Audit C08 Attribution Waterfall & Skipped-Signal Regret (`15 min`):** Verify portfolio fee+slippage drag stays `<= 25%` of gross alpha, inspect top 3 worst live slippage outliers, and review grounded `app-llm` post-mortems on losing clusters.
3. **Inspect C10 Next-30-Day Market Rules Radar (`10 min`):** Confirm upcoming exchange holidays, Muhurat sessions, F&O lot-size revisions, expiry-day shifts, corporate actions (splits/bonuses/demergers), and SEBI fee circulars.
4. **Adjust C16 Personal Constraints Safely (`15 min`):** Make any deliberate capital allocation or loss-limit updates **strictly outside market hours** so the weekday Anti-Tilt Lock stays inviolable, after running C08's historical dry-run preview.

### 4.4 Monthly, Quarterly & Financial-Year Governance Journeys

- **Monthly (`<= 90 min`):**
  1. Audit C02 L5 simulator weekly Huber recalibration residuals (`<= 2 bps` error target).
  2. Review C05 ML PSI/Brier dashboards and C06 regime affinity shifts; retire persistently decayed strategies (`180`-day C14 anti-zombie block).
  3. Execute one automated `rclone crypt` cold-backup checksum/restore verification and one C20 shadow fire drill (`RFC-C20-01`).
- **Quarterly (`15 Jun`, `15 Sep`, `15 Dec`, `15 Mar`):**
  1. Open C21 Tax Desk `10` days before each installment deadline, verify projected cumulative Advance Tax (`15% / 45% / 75% / 100%`) across Business Profit and Capital Gains heads, and pay online via Challan 280 to keep Sec 234B/234C interest at `₹0`.
- **Financial-Year Close (`01 Apr – 31 Mar`):**
  1. Import final broker tax P&L / contract notes across all 3 live brokers (`Dhan`, `Zerodha`, `Fyers`); resolve every `> ₹1` variance row in C21.
  2. Verify cross-broker `(pan_entity_id, isin)` FIFO lots, Sec 112A Jan 31, 2018 grandfathering, ICAI F&O turnover vs Sec 44AB `₹10 Cr` audit threshold, and loss carry-forward schedules.
  3. TOTP-confirm immutable FY lock and download the signed 8-file CA export pack (`< 2 s`) for ITR-2 or ITR-3 filing.

### 4.5 Solo Operator Incident Runbooks (Top 6 Indian Market Failure Scenarios)

Even with `<= 15 min/day` normal operations, real Indian markets generate sharp edge-case events. Every incident has a deterministic automated first response and a `< 2 min` solo-operator resolution path:

| Incident Scenario | Automated System First Response (`< 5 s`) | Alert Priority & Channel | Solo Operator Action (`<= 2 min`) |
|---|---|---|---|
| **1. Broker Daily CAPTCHA / Login Change at `08:35 IST`** | C01 isolates the affected broker from live routing; remaining `2` brokers stay live (`DEGRADED_CONTINUE`); C09 never dials unauthenticated sessions. | **P1** Telegram + PWA deep-link | Tap official broker OAuth link (`30 s`), authenticate normally (never bypass CAPTCHA), verify green token in UI. |
| **2. Broker HTTP Timeout on Order Submit Mid-Move** | C02 enters `OrderState::Ambiguous` (zero blind retry!), polls broker `order_book` by 18-char `broker_tag` for `15 s`, reconciles fill or confirmed absence before unlocking slot. | **P1** PWA + Telegram if unresolved `> 15 s` | Inspect order row in Action Center; if broker confirms unmatched, approve re-submit or cancel cleanly. |
| **3. Sudden `-5%` NIFTY Flash Crash / Circuit Halt** | C06 Adams-MacKay BOCPD (`>= 0.85`) bypasses dwell timer to de-risk immediately; C16 daily loss limit halts openings while keeping `RiskReducing` exits live; C03 `7×3` stress blocks new shorts. | **P0** Direct-Fire Telegram + ntfy (`< 2 s`) | Confirm open hedges intact in Sticky Safety Header; if broker feeds go erratic, tap single-click `FLATTEN_ALL` (7-phase short-first). |
| **4. `tf-trading-engine` Crash, Hang, or macOS Sleep** | `com.truefill.watchdog` (`bins/tf-watchdog`) detects stale `384 B` `WatchdogShmRegion` (`/tf_kill_watchdog_v1`) heartbeat (`> 3 s`), latches `Global::CancelAll`, cancels all working open orders across 3 live brokers in `< 5 s`, and holds engine halted fail-closed on restart. | **P0** Direct-Fire (`< 2 s`) + `120 s` repeat until ACK | Open UI or run `truefill recon --all-brokers` (`bins/tf-cli`), confirm live broker positions match C09 WAL, complete 2-step TOTP re-arm. |
| **5. Expiry-Day ITM Option Approaching `14:00 IST` (`0.125%` STT Trap)** | C07 auto-rolls or squares off ITM long options at `14:00 IST` (`T-0`); C03 hard-blocks any new ITM opening order within the expiry exercise danger window. | **P1** Telegram + PWA (`13:30 IST` warning, `14:05 IST` confirmation) | Verify `0` remaining long ITM physical/index expiry positions in Positions view before `15:15 IST`. |
| **6. Live Strategy Slippage or Alpha Decay (`CUSUM >= 6.0`)** | C18 automatically transitions `(strategy_id, broker_account_id)` to `DRAIN_ONLY` / `DEMOTED`, increments revocation epoch (`< 200 ns` block in C09), and notifies operator. | **P1** Telegram + UI Lifecycle Banner | Leave demoted during live hours; inspect C08 attribution waterfall during weekend `60 min` governance window. |

### 4.6 Solo Operator Weekly & Quarterly Profitability Scorecard

Every Sunday morning, C08, C17, C18, and C21 compile a single-screen **Solo Mission Scorecard** inside the [UI Command Center](../components/UI_operator_command_center.md) and C12 Weekly Card so the operator measures real progress in `< 5 min`:

| Scorecard Dimension | Green (Compounding On Track) | Amber (Investigate Weekend) | Red (Immediate Action / Halt) |
|---|---|---|---|
| **Rolling 60-Day Post-Cost Sharpe** | `>= 1.20` | `0.80` to `1.19` | `< 0.80` (trim active risk `50%`) |
| **Cost + Slippage Drag (% Gross Alpha)** | `<= 25%` | `25.1%` to `35.0%` | `> 35.0%` (audit C02 execution & strategy turnover) |
| **Live-vs-Shadow Slippage Residual** | `<= 2.0 bps` | `2.1` to `5.0 bps` | `> 5.0 bps` (trigger C02 Huber recalibration) |
| **Free Unencumbered Cash Buffer** | `>= 20%` of equity | `15%` to `19.9%` | `< 15%` (C18 blocks all promotions; trim gross) |
| **Broker Reconciliation & Contract-Note Variance** | `₹0.00` (within `±₹0.05`) | `₹0.06` to `₹1.00` | `> ₹1.00` (quarantine strategy/broker until resolved) |
| **Weekly Human Active Ops Time Logged** | `<= 15 min/day`, `<= 60 min/wk` | `16–25 min/day` | `> 25 min/day` (file automation bead before adding alpha) |

---

## 5. Non-Negotiable Product Trade-Offs & Explicit Scope Boundaries

### 5.1 Deliberate Architectural & Product Trade-Offs

| Decision Axis | TrueFill Choice | Rejected Alternative | Profitability & Solo-Ops Rationale |
|---|---|---|---|
| **Research Output Rate** | Accept `"Zero winners this week"` honestly under immutable `DSR >= 0.95` & `PBO <= 0.10`. | Relax statistical gates to feel productive. | One false-positive live strategy loses more real money than ten quiet research nights. |
| **Live Deployment Authority** | Autonomous loop stops strictly at `PAPER_SHADOW`; human TOTP signs every C18 certificate. | Fully autonomous self-funding AI trading live capital. | Eliminates runaway model/bug capital destruction while costing `< 20 min/week` of human review. |
| **Compute Infrastructure & Hardware Economics** | **Single-Host Unknown-Hardware Auto-Detection** (`crates/tf-compute::host_probe` / `tf-cli host detect` -> `infra/.env.host-auto`, `sysinfo 0.33`): `MetalBackend` on Apple Silicon or `CpuSimdBackend` on any unknown Linux cloud VM (`ADR-C15-04`). | Hardcoded multi-Mac cluster assumptions or mandatory cloud GPU clusters + hosted Snowflake/ClickHouse + managed Airflow. | Recurring `$500–$2,000/mo` SaaS/cloud bills act as guaranteed negative alpha for a solo trader; auto-detection runs cleanly on **any** single host with zero manual tuning. |
| **Storage & Offsite Backup Economics** | Honest Top-20 intraday storage (`CompactL5Codec` v2 + `ADR-C13-07`: **`~15 GB/yr` live capture** `~42–60 MB/trading day` + `~14 GB` 2021–2024 cold 1m OHLCV = **`~29 GB` 5-yr bootstrap**, **`<= 45 GB` cap on `256 GB` SSD**, `0 GB` permanent Gold, `< 25 MB` 5-yr rules, `< 120 MB/yr` permanent PG) + offline portable **`usb_vault_crypt`** (`/Volumes/TrueFillVault`) & optional Tier-1 `gdrive_ultra_crypt` (zero lock-in; `tf-cli portable export/import`, `tf-cli archive migrate-off-gdrive`). | Mandatory `4 TB NVMe`, multi-Mac peer LAN sync, or mandatory cloud object-storage rent. | Fits comfortably inside `<= 45 GB` on a `256 GB` SSD with `$0` mandatory cloud bill. |
| **Language & Runtime** | 100% pure-Rust domain + ML inference monorepo (`rust-app-scaffold v1.2.3`, commit `6a22eaa`). | Python research + C++/Rust live rewrite. | Eliminates train/serve skew and halves maintenance burden for a single developer. |
| **Crash & Fault Behavior** | Fail-closed boot, standalone `bins/tf-watchdog` binary, `Ambiguous` recon before retry. | Optimistic auto-resume and blind HTTP retries. | Missing one profitable trade costs pennies; duplicating one short option order risks ruin. |
| **Access Model** | Single-user private Tailscale HTTPS + RFC 6238 TOTP. | Public internet exposure or multi-user RBAC SaaS. | Minimizes attack surface and eliminates multi-tenant complexity. |

### 5.2 Explicit Out-of-Scope Boundaries (Never Built in TrueFill)

1. **No Multi-Tenant SaaS, Copy-Trading, or Client Advisory Features:** TrueFill serves one private operator (optionally tracking family PAN entities cleanly via `pan_entity_id` per `RFC-C21-01`). No billing, no public sign-up, no external strategy marketplace.
2. **No Exchange Co-Location / Sub-Microsecond FPGA HFT:** TrueFill targets retail API + SEBI static-IP execution (`< 36.21 µs` internal dispatch + `5–40 ms` broker network RTT), competing on statistical edge, disciplined options structuring, regime routing, and cost control — not microwave latency arbitrage.
3. **No CAPTCHA or Bot-Check Bypassing:** Broker login automation uses only official TOTP/OAuth APIs with secrets in OpenBao; any broker CAPTCHA triggers an immediate C12 manual login link (`ADR-C01-03`).
4. **No Online Unconstrained RL Exploration on Live Capital:** All RL policy training runs strictly offline (`C05` CQL over `C08` counterfactual Parquet trajectories) and passes shadow + ablation + human C18 approval before live deployment.
5. **No Browser-Side Trading or Tax Math:** The React 19 UI is a pure projection of server-computed integer `Price(i64)` / `Paise(i64)` truth (`ADR-UI-01`).
6. **No Unregulated Offshore or Crypto Venues:** Domain models, rules, SPAN, and ITR accounting are laser-focused on regulated Indian exchanges (`NSE`, `BSE`, `NFO`, `BFO`, `MCX`) under SEBI and the Indian Income Tax Act.

### 5.3 Solo-Operator Governance Review Checklist (Before Enabling Live Capital)

Before signing the very first live [C18](../components/C18_lifecycle_broker_approval_gates.md) Gate 1 `MICRO` certificate on real capital, the solo operator verifies every item below:

1. **All 20 Chaos Drills Passed:** Latest release commit ran `make chaos` (`bins/tf-chaos-runner`) in `< 4 min` with `20/20` drills (`D01..D20`) green (`0` skipped).
2. **Static Egress IP Verified:** Pluggable `TF_EGRESS_PROXY_URL` via Envoy `truefill-egress` (`envoyproxy/envoy:v1.40.0`, listening on `:3128`, admin `:9901/ready`; optional GCP `asia-south1` credit vs OCI Always Free Mumbai vs Indian VPS vs ISP static IP) verified whitelisted with all active Indian brokers and denying unlisted FQDNs (`403`).
3. **Kill Switch Physical Rehearsal Passed:** Operator manually triggered `/oob-kill/trip` (UI Sticky Header + Telegram `/kill` + `truefill kill` via `bins/tf-cli`) in `PAPER` mode and confirmed `< 10 ns` latch + 2-step TOTP re-arm.
4. **C16 Personal Loss Caps Active:** Daily (`-2.0%`), weekly (`-4.5%`), monthly (`-8.0%`), and drawdown step-down tiers activated outside market hours with Anti-Tilt Lock verified.
5. **Broker Contract-Note Parity Proven:** Single `1`-lot micro-live round-trip matched C03 statutory fees (`STT`, `Exchange`, `SEBI`, `Stamp`, `GST`; [C03 Sub-Spec](../components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md)) within `±₹0.05` and flowed exclusively into C21 `tax_trade_fills` (`m0019`, `mode = 'LIVE'`, `is_virtual_netting = FALSE`; [C21 Sub-Spec](../components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)).
6. **Offline Portable & Optional Cloud Encrypted Backup Verified:** Tier-0 **`usb_vault_crypt`** (`/Volumes/TrueFillVault` via `tf-cli portable export/import`) — plus optional Tier-1 `rclone crypt` (`gdrive_ultra_crypt`, zero lock-in to Google AI Ultra 20 TB plan via `tf-cli archive migrate-off-gdrive`) — restored cleanly onto a scratch directory confirming zero single-point hardware loss risk for WAL, PostgreSQL, OpenBao, and permanently online `C21` tax records (`< 50 MB/yr`).

### 5.4 Solo-Operator Agentic Delivery Loop (`18`-Stage Lifecycle & `cargo factory`)

Keeping engineering maintenance inside the solo operator's human time budget depends on disciplined automation across every code change as well as every trading session. All beads tracked in the [Master Implementation Plan](../implementation_plan/README.md) and [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) run through `rust-app-scaffold v1.2.3`'s **18-stage agentic lifecycle**:
- **Research & Blast Radius:** `codegraph query`, `codegraph explore`, and `codegraph impact` scope every edit before changing code.
- **Transactional Execution:** `cargo factory tx begin` -> `cargo factory env-sync` / `doctor` -> `cargo factory snapshot` (with `undo` rollback on failure) -> `cargo factory verify --json` -> `cargo factory tx pr` -> `cargo factory tx gc`.

---

## 5.5 Hero Operator Command Center Screens (`102` Paper Screens / `16` Pages)

TrueFill specifies **`102` full-page scrollable Paper screens across `16` pages** (`64` baseline + `38` deep permutation screens `01.5..15.8`, `93` semantic tokens, `20` shared components, **zero manual custom trade controls** per `ADR-UI-06` / `ARCH-14`), backed `100%` by live OpenAPI 3.1 REST/WS/OOB endpoints ([API Design & Contracts §3.22–3.23](API_DESIGN_AND_CONTRACTS.md)):

| Home — Live Money Overview (`01-1`) | Complete Trade Journal & RL (`07-1`) |
|---|---|
| ![Home — Live Money Overview](../design/paper/screens/01-home/01-1-home-full-page-live-money.png) | ![Trade Journal — Periods, Grouping, Timing & RL](../design/paper/screens/07-trade-journal/07-1-trade-journal-full-page-periods-grouping-timing-rl.png) |

| Data Analytics, Coverage & Readiness (`13-1`) | Emergency Stop & Resume Checklist (`14-1`) |
|---|---|
| ![Data Analytics — Coverage, Gaps & Readiness](../design/paper/screens/13-data-analytics-and-readiness/13-1-data-analytics-full-page-coverage-gaps-readiness.png) | ![Emergency Stop & Resume Checklist](../design/paper/screens/14-safety-modals-and-error-states/14-1-emergency-stop-resume-checklist.png) |

---

## 6. Cross-References & Sign-Off Gates

- **Next Pillar:** [Pillar 2 — Naming & Topology Registry](NAMING_AND_TOPOLOGY_REGISTRY.md)
- **Scaffold & Build Integration:** [Pillar 3 — Scaffold Integration Guide](SCAFFOLD_INTEGRATION_GUIDE.md)
- **Crate & Technical Feasibility:** [Pillar 4 — Rust Ecosystem & Feasibility](RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Library Research Index](libraries/README.md) ([LIB_01](libraries/LIB_01_lakehouse_compute_and_apple_silicon.md), [LIB_02](libraries/LIB_02_ml_statistics_and_quant_math.md), [LIB_03](libraries/LIB_03_brokers_wire_security_and_formats.md), [LIB_04](libraries/LIB_04_scaffold_runtime_ui_and_ops.md))
- **Operations & Recovery:** [Solo Ops Runbook & Disaster Recovery](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Master Entry & Lifecycle:** [README](../README.md) | [ARCHITECTURE](../ARCHITECTURE.md) | [DEVELOPMENT_LIFECYCLE](../DEVELOPMENT_LIFECYCLE.md) | [GLOSSARY](../GLOSSARY.md) | [ADR_RFC_INDEX](../ADR_RFC_INDEX.md) | [Implementation Plan](../implementation_plan/README.md) | [Bead Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Recursive Component Sub-Specs:** [C01 Wire & Black-76](../components/subspecs/C01_broker_wire_protocols_and_black76_math.md) | [C02 OMS FSM & STP](../components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) | [C03 SPAN & Charges](../components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md) | [C04 Causal & Gauntlet](../components/subspecs/C04_causal_features_ir_and_gauntlet_math.md) | [C05/C06/C07 ML, Regime & Position Math](../components/subspecs/C05_C06_C07_ml_regime_position_math.md) | [C08/C14/C17 Ledger, Registry & AutoFactory](../components/subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) | [C09 TFWL WAL & Replay](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) | [C10/C11/C12/C13 Rules, Jobs, Alerts & Lakehouse](../components/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [C15/C20 Apple Silicon & Chaos Drills](../components/subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) | [C18/C19 Crypto & Flatten](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) | [C21 FIFO, 112A & CA Pack](../components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)
