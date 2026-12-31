# TrueFill — Master ADR & RFC Index

[Home](README.md) | [Architecture](ARCHITECTURE.md) | [Lifecycle](DEVELOPMENT_LIFECYCLE.md) | [Glossary](GLOSSARY.md)

---

This master index catalogs **every single Architecture Decision Record (94 ADRs)** and **Request for Comments (58 RFCs)** across all 23 TrueFill components (`C01..C23`) and the Operator Command Center UI (`24` components total). Every row links directly to the owning specification containing full context, alternatives considered, quantified consequences, and graduation criteria.

## Decision Architecture Map

```mermaid
flowchart LR
  IDX["ADR_RFC_INDEX.md\n94 ADRs + 58 RFCs\n(100% Verified)"] --> C2A["Cluster 2A: Data, Jobs, Screener & Analytics\n(C01, C10, C13, C11, C22, C23)\n25 ADRs + 15 RFCs"]
  IDX --> C2B["Cluster 2B: Core & Safety\n(C09, C02, C03, C16, C18, C19)\n25 ADRs + 15 RFCs"]
  IDX --> C2C["Cluster 2C: Alpha & ML\n(C04, C05, C06, C07)\n13 ADRs + 9 RFCs"]
  IDX --> C2D["Cluster 2D: Learning & Compute\n(C08, C14, C15, C17)\n16 ADRs + 10 RFCs"]
  IDX --> C2E["Cluster 2E: Ops, Tax & UI\n(C12, C20, C21, UI)\n15 ADRs + 9 RFCs"]

  classDef hub fill:#dbeafe,stroke:#1d4ed8,stroke-width:2px,color:#1e3a8a
  classDef d fill:#e0f2fe,stroke:#0369a1,stroke-width:1.5px,color:#0c4a6e
  classDef e fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef r fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef p fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f

  class IDX hub
  class C2A d
  class C2B e
  class C2C,C2D r
  class C2E p
```

---

## 1. Complete ADR Registry (94 ADRs)

| ID | Component | Decision Title | Status |
|---|---|---|---|
| `ADR-C01-01` | [C01 Brokers](components/C01_broker_gateway_market_data.md) | Fixed-Point `Price(i64)` (`1e-4`) and 128-Byte Aligned 256-Byte `TickL5` | Proposed |
| `ADR-C01-02` | [C01 Brokers](components/C01_broker_gateway_market_data.md) | Multi-Broker Live Aggregation Before Black-76 Synthetic Backfill | Proposed |
| `ADR-C01-03` | [C01 Brokers](components/C01_broker_gateway_market_data.md) | OpenBao Secrets + Strict Anti-CAPTCHA Manual Fallback | Proposed |
| `ADR-C01-04` | [C01 Brokers](components/C01_broker_gateway_market_data.md) | Three Segment-Locked Brokers (`Dhan=F&O`, `Zerodha=EQ`, `Fyers=MCX`) — Removing Redundant AngelOne & Upstox | Proposed |
| `ADR-C01-05` | [C01 Brokers](components/C01_broker_gateway_market_data.md) · [SUB-C01-WS](components/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md) | Segregated 4-Lane Broker Streaming (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`) & Plan-Tiered Load Distribution | Proposed |
| `ADR-C02-01` | [C02 OMS](components/C02_oms_l5_simulator.md) | Single Compiled OMS Core with Swappable `ExecutionVenue` & `OmsStateStore` | Proposed |
| `ADR-C02-02` | [C02 OMS](components/C02_oms_l5_simulator.md) | Mandatory 11-State FSM with Explicit `Ambiguous` Reconciliation State | Proposed |
| `ADR-C02-03` | [C02 OMS](components/C02_oms_l5_simulator.md) | Default-On Hedge-First Basket Execution & Pre-Trade SEBI STP Netting | Proposed |
| `ADR-C02-04` | [C02 OMS](components/C02_oms_l5_simulator.md) · [SUB-EXEC-RL](components/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) | Mandatory Collared Marketable Limit Orders (`MPP`) & Exchange-Resident `Disaster SL-L` Mirror (Zero Blind Market Orders / Zero Unprotected Disconnects) | Proposed |
| `ADR-C02-05` | [C02 OMS](components/C02_oms_l5_simulator.md) · [SUB-EXEC-RL](components/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) | Deterministic Partial-Fill Chase Ladder, SEBI OTR Hard Brake (`35:1`), Orphan-Hedge Unwind & Realized-Slippage Circuit Breaker | Proposed |
| `ADR-C02-06` | [C02 OMS](components/C02_oms_l5_simulator.md) · [SUB-C03-C16-PREMKT](components/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) | Zero CAS Windows, Strict Contiguous Intraday Sessions & Unified Backtest Rate-Limit Governor | Accepted |
| `ADR-C03-01` | [C03 RMS](components/C03_indian_rms_span_charges.md) | Dual-Truth Margin Enforcement (`max(Local SPAN, Live Broker Margin)`) | Proposed |
| `ADR-C03-02` | [C03 RMS](components/C03_indian_rms_span_charges.md) | Fixed-Point `i128 -> Paise(i64)` Charge Arithmetic Sourced from C10 | Proposed |
| `ADR-C03-03` | [C03 RMS](components/C03_indian_rms_span_charges.md) | Deterministic 4-Snapshot SEBI Peak-Margin Modeling Inside Backtests | Proposed |
| `ADR-C03-04` | [C03 RMS](components/C03_indian_rms_span_charges.md) | Zero Assumed Live Capital — Authoritative Live Broker Funds, Margin, Positions & Holdings Gate | Proposed |
| `ADR-C03-05` | [C03 RMS](components/C03_indian_rms_span_charges.md) · [SUB-C03-C16-PREMKT](components/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) | 100% Pure Intraday `MIS` Mandate, Exact Short Margin Rules & `08:45 IST` Pre-Market Per-Broker Risk Derivation | Accepted |
| `ADR-C04-01` | [C04 Strategy](components/C04_automated_strategy_discovery.md) | Typed, Dimension-Checked `StrategyIr` DAG Over Generated Code | Proposed |
| `ADR-C04-02` | [C04 Strategy](components/C04_automated_strategy_discovery.md) | Mandatory Cumulative Global Trial Count `N` Inside DSR | Proposed |
| `ADR-C04-03` | [C04 Strategy](components/C04_automated_strategy_discovery.md) | Strict Causal Confirmation Lag (`k_confirm`) Over Zero-Lag Peak Labeling | Proposed |
| `ADR-C05-01` | [C05 ML](components/C05_strategy_ml_runtime_management.md) | Strategy-Conditioned Meta-Labeling Over Raw Directional Price Prediction | Proposed |
| `ADR-C05-02` | [C05 ML](components/C05_strategy_ml_runtime_management.md) | Non-Blocking Automatic Fallback to Base C04 Rules | Proposed |
| `ADR-C05-03` | [C05 ML](components/C05_strategy_ml_runtime_management.md) | In-Process Compiled Rust GBDT Evaluator for Live P-Core Inference | Proposed |
| `ADR-C05-04` | [C05 ML](components/C05_strategy_ml_runtime_management.md) · [SUB-EXEC-RL](components/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) | Safe Closed-Loop Offline RL (`CQL`/`IQL` + Contextual Bandits), Doubly-Robust OPE 95% LCB & 5-Regime Anti-Catastrophic-Forgetting Gate | Proposed |
| `ADR-C06-01` | [C06 Regime](components/C06_market_regime_engine.md) | Probabilistic Forward-Only Vectors + Hysteresis Over Binary Regime Rules | Proposed |
| `ADR-C06-02` | [C06 Regime](components/C06_market_regime_engine.md) | Asymmetric BOCPD Shock Bypass (Fast Brake, Slow Gas Pedal) | Proposed |
| `ADR-C06-03` | [C06 Regime](components/C06_market_regime_engine.md) | Normal-Inverse-Gamma Affinity Shrinkage + Correlation-Capped Vol Targeting | Proposed |
| `ADR-C07-01` | [C07 Position](components/C07_position_management.md) | Decreasing House-Money Pyramiding & Default Anti-Martingale Block | Proposed |
| `ADR-C07-02` | [C07 Position](components/C07_position_management.md) | Discrete C08 Ledger Attribution for Every Adjustment Event | Proposed |
| `ADR-C07-03` | [C07 Position](components/C07_position_management.md) | Exact Integer Paise Risk-Lock Math Over Floating-Point PnL Checks | Proposed |
| `ADR-C08-01` | [C08 Ledger](components/C08_decision_ledger_post_exit_rl.md) | Record Skipped Signals Alongside Taken Trades with Burst Coalescing | Proposed |
| `ADR-C08-02` | [C08 Ledger](components/C08_decision_ledger_post_exit_rl.md) | Dual Store: PostgreSQL 17 + `pgvector` for Interactive Replay and Parquet Gold for Offline RL | Proposed |
| `ADR-C08-03` | [C08 Ledger](components/C08_decision_ledger_post_exit_rl.md) | Telescoping Integer Attribution Waterfall with Zero-Paise Invariant Gate | Proposed |
| `ADR-C08-04` | [C08 Ledger](components/C08_decision_ledger_post_exit_rl.md) | Institutional Trade Journal Rollups, Bidirectional Entry/Exit Timing Counterfactuals & RL Evolution Tracking (< 20 MB/yr) | Proposed |
| `ADR-C09-01` | [C09 Kernel](components/C09_unified_deterministic_kernel.md) | Single-Threaded Pure Functional Core (`step`) with Swappable Outer I/O Shells | Proposed |
| `ADR-C09-02` | [C09 Kernel](components/C09_unified_deterministic_kernel.md) | Compile-Time `syn` AST Nondeterminism Guard & `BTreeMap`-Only Kernel State | Proposed |
| `ADR-C09-03` | [C09 Kernel](components/C09_unified_deterministic_kernel.md) | Dual-Tier WAL Durability (Local Binary `TFWL` + NATS JetStream Mirror) & Recorded Live ML Timeouts | Proposed |
| `ADR-C10-01` | [C10 Rules](components/C10_bitemporal_market_rules_ledger.md) | PostgreSQL 17 `EXCLUDE USING gist` Bi-Temporal Tables (`valid_range` + `known_range`) | Proposed |
| `ADR-C10-02` | [C10 Rules](components/C10_bitemporal_market_rules_ledger.md) | Independent Per-`(Exchange, Segment)` Calendars with Dynamic IANA US-DST MCX Close | Proposed |
| `ADR-C10-03` | [C10 Rules](components/C10_bitemporal_market_rules_ledger.md) | Compiled Immutable `Arc<RulesSnapshot>` with Blake3 Hash Pinning | Proposed |
| `ADR-C10-04` | [C10 Rules](components/C10_bitemporal_market_rules_ledger.md) · [SUB-C10-HIST](components/subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md) | 5-Year Historical Rules Corpus (`2021–2026+`), CAS/Contiguous Windows & 18-Source Autonomous Rules Collector | Accepted |
| `ADR-C11-01` | [C11 Jobs](components/C11_resumable_job_workflow_engine.md) | Extend Native `app-jobs` (Postgres `SKIP LOCKED`) Over External Orchestrator | Proposed |
| `ADR-C11-02` | [C11 Jobs](components/C11_resumable_job_workflow_engine.md) | Mandatory Live-Market & Resource-Pressure Preemption for Lane 3 Heavy Research | Proposed |
| `ADR-C11-03` | [C11 Jobs](components/C11_resumable_job_workflow_engine.md) | Monotonic Fencing Token (`lease_token`) on Every Checkpoint Commit | Proposed |
| `ADR-C12-01` | [C12 Alerts](components/C12_notification_alerting_engine.md) | Dual-Path P0 Direct-Fire Bypass + Durable C11 Failover Queue | Proposed |
| `ADR-C12-02` | [C12 Alerts](components/C12_notification_alerting_engine.md) | Numeric Allowlist + Single-Use Nonce + Existing `api-gateway` Gates for Two-Way Controls | Proposed |
| `ADR-C12-03` | [C12 Alerts](components/C12_notification_alerting_engine.md) | Compile-Time Enforced `RedactedText` Newtype Pre-Persistence Gate | Proposed |
| `ADR-C13-01` | [C13 Lakehouse](components/C13_medallion_data_pipeline.md) | Embedded Arrow + Zstd Parquet + Apache DataFusion Instead of External OLAP DB | Proposed |
| `ADR-C13-02` | [C13 Lakehouse](components/C13_medallion_data_pipeline.md) | Mandatory Immutable Bronze Layer Prior to All Transformations | Proposed |
| `ADR-C13-03` | [C13 Lakehouse](components/C13_medallion_data_pipeline.md) | Dual-Plane NATS Core (Live C09) + JetStream (`TF_TICKS_LIVE` / `TF_BROKER_EVENTS`) | Proposed |
| `ADR-C13-04` | [C13 Lakehouse](components/C13_medallion_data_pipeline.md) | Lossless `CompactL5Codec` v2 + Zero Materialized Synthetic L5 On Disk + Pluggable Zero-Lock-In Tiered Vault *(Storage budget superseded by `ADR-C13-05`)* | Proposed |
| `ADR-C13-05` | [C13 Lakehouse](components/C13_medallion_data_pipeline.md) | Ultra-Lean `~20 GB/yr` Storage: Gold Feature Virtualization, `Float16` Non-Monetary Analytics, Tier-B `> 180d` `CompactL1Summary` Aging & C14 Memo TTL *(Storage budget superseded by `ADR-C13-06`)* | Proposed |
| `ADR-C13-06` | [C13 Lakehouse](components/C13_medallion_data_pipeline.md) · [SUB-C01-WS](components/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md) | Ultra-Lean `~14 GB/yr` Storage v2: Lossless `DeltaTickDedup`, `>90d` Outer-Wing Option Aging (`ATM ± 6`) & Cold `>180d` `ZSTD(19)` Delta Packing *(Storage budget superseded by `ADR-C13-07`)* | Proposed |
| `ADR-C13-07` | [C13 Lakehouse](components/C13_medallion_data_pipeline.md) · [SUB-C10-HIST](components/subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md) | Honest Top-20 Intraday Storage Budget (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap / `<= 45 GB` cap) | Accepted |
| `ADR-C14-01` | [C14 Registry](components/C14_permutation_search_registry.md) | Strictly Monotonic Global Trial Counter `N` Enforced by PostgreSQL Trigger | Proposed |
| `ADR-C14-02` | [C14 Registry](components/C14_permutation_search_registry.md) | 7-Pass Canonical AST Hashing with Explicit Version-Dimension Columns | Proposed |
| `ADR-C14-03` | [C14 Registry](components/C14_permutation_search_registry.md) | Atomic PostgreSQL Lease Claim Paired with Valkey O(1) Read-Through Cache | Proposed |
| `ADR-C15-01` | [C15 Compute](components/C15_apple_silicon_compute_engine.md) | Hybrid Native macOS ARM64 Workers + Docker Compose Stateful Infrastructure | Proposed |
| `ADR-C15-02` | [C15 Compute](components/C15_apple_silicon_compute_engine.md) | `f32` Metal GPU Screening Paired with Mandatory `i64`/`f64` CPU Final Verification | Proposed |
| `ADR-C15-03` | [C15 Compute](components/C15_apple_silicon_compute_engine.md) | `16_384`-Byte Page-Aligned Arrow Buffers and `128`-Byte Cache-Line SPSC Rings | Proposed |
| `ADR-C15-04` | [C15 Compute](components/C15_apple_silicon_compute_engine.md) | Automatic Unknown-Host Hardware Detection & Continuous Scaling (`Metal` vs `CpuSimdBackend`) | Proposed |
| `ADR-C15-05` | [C15 Compute](components/C15_apple_silicon_compute_engine.md) · [P3_f10](implementation_plan/phase3/P3_f10_host_local_ai_engines.md) | Host-Native OpenAI-Compatible Local AI Engines (`Splash` & `oMLX`) With Shared MLX Checkpoints Over Mandatory Docker Ollama | Accepted |
| `ADR-C16-01` | [C16 Constraints](components/C16_user_constraints_policy_engine.md) | Risk-Reducing Orders Exempt From Entry Throttles | Proposed |
| `ADR-C16-02` | [C16 Constraints](components/C16_user_constraints_policy_engine.md) | Mandatory `PolicySet` Parameter in `tf-kernel::Kernel::new()` | Proposed |
| `ADR-C16-03` | [C16 Constraints](components/C16_user_constraints_policy_engine.md) | Pre-Compiled Flat `EffectivePolicyTable` Over Dynamic Tree Traversal | Proposed |
| `ADR-C16-04` | [C16 Constraints](components/C16_user_constraints_policy_engine.md) | Single Active Underlying Per Segment-Locked Broker (`MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`) | Superseded by `ADR-C16-05` |
| `ADR-C16-05` | [C16 Constraints](components/C16_user_constraints_policy_engine.md) · [SUB-C03-C16-PREMKT](components/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) | Top-20 Ranked Conviction Ideas Per Broker, Capital-Allocated in Decreasing Conviction Order *(supersedes `ADR-C16-04`)* | Accepted |
| `ADR-C17-01` | [C17 AutoFactory](components/C17_autonomous_alpha_loop.md) | Autonomous Discovery Through `PAPER_SHADOW`, Human-Sovereign Live Capital | Proposed |
| `ADR-C17-02` | [C17 AutoFactory](components/C17_autonomous_alpha_loop.md) | "Zero Winners Is a Valid Result" — Immutable Statistical Thresholds | Proposed |
| `ADR-C17-03` | [C17 AutoFactory](components/C17_autonomous_alpha_loop.md) | Compile-Time, SQL-Role & NATS-ACL Isolation of AutoFactory from Live Paths | Proposed |
| `ADR-C17-04` | [C17 AutoFactory](components/C17_autonomous_alpha_loop.md) · [SUB-EXEC-RL](components/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) | Three-Loop Autonomous Improvement Architecture (Sim-to-Paper-to-Live Auto-Calibrator, Weighted Paper+Live+Journal Offline RL & Journal-Guided Discovery Priors) | Proposed |
| `ADR-C18-01` | [C18 Gates](components/C18_lifecycle_broker_approval_gates.md) | Cryptographically Signed 283-Byte Canonical Certificates Over Mutable DB Flags | Proposed |
| `ADR-C18-02` | [C18 Gates](components/C18_lifecycle_broker_approval_gates.md) | Asymmetric Authority (Human Gas Pedal, Automatic Brake) | Proposed |
| `ADR-C18-03` | [C18 Gates](components/C18_lifecycle_broker_approval_gates.md) | Separate Mutable Revocation Set Rather Than Short-Lived 5-Minute Certs | Proposed |
| `ADR-C19-01` | [C19 Kill Switch](components/C19_failsafe_kill_switch.md) | Zero-Friction Trip, Strict 2-Step TOTP + Recon Re-Arm | Proposed |
| `ADR-C19-02` | [C19 Kill Switch](components/C19_failsafe_kill_switch.md) | Independent Standalone `tf-watchdog` OS Binary Over In-Process Health Task | Proposed |
| `ADR-C19-03` | [C19 Kill Switch](components/C19_failsafe_kill_switch.md) | Single-Word `AtomicU64` Fast-Path Bitmap for Sub-10ns Hot-Path Enforcement | Proposed |
| `ADR-C20-01` | [C20 Chaos](components/C20_chaos_verification_harness.md) | Mandatory 14-Drill Chaos Gate Before Any Live Capital Deployment *(expanded to 20 drills `D01..D20`)* | Proposed |
| `ADR-C20-02` | [C20 Chaos](components/C20_chaos_verification_harness.md) | DNS-Resolved Loopback-Only Hard Guard (`IpAddr::is_loopback()`) | Proposed |
| `ADR-C20-03` | [C20 Chaos](components/C20_chaos_verification_harness.md) | Seeded Deterministic Fault Scripts With Full WAL Failure Bundles | Proposed |
| `ADR-C21-01` | [C21 Tax](components/C21_indian_itr_tax_accounting.md) | Cross-Broker FIFO Keyed by `(pan_entity_id, isin)` With Hard SQL `CHECK (mode = 'LIVE')` & `CHECK (is_virtual_netting = FALSE)` | Proposed |
| `ADR-C21-02` | [C21 Tax](components/C21_indian_itr_tax_accounting.md) | Date-Versioned Tax Rules in C10 + Immutable Versioned FY Locking | Proposed |
| `ADR-C21-03` | [C21 Tax](components/C21_indian_itr_tax_accounting.md) | Exact Integer `Price(i64)` / `Paise(i64)` Accounting With Rational Corporate-Action Rounding | Proposed |
| `ADR-C22-01` | [C22 Screener](components/C22_autonomous_instrument_screener.md) | Storage-Budgeted 3-Tier Autonomous Universe Screening *(updated by `ADR-C13-07`: `~15 GB/yr` live / `~29 GB` 5-yr / `<= 45 GB` cap)* | Proposed |
| `ADR-C22-02` | [C22 Screener](components/C22_autonomous_instrument_screener.md) | Position/Cert-Pinned Anti-Churn Hysteresis Guard (`RACE-20`) | Proposed |
| `ADR-C22-03` | [C22 Screener](components/C22_autonomous_instrument_screener.md) | Zero-Tuning Lightweight Edge Probe Isolated From C14 `global_n` | Proposed |
| `ADR-C23-01` | [C23 Analytics](components/C23_data_analytics_and_readiness.md) | Dedicated `C23` Data Analytics & 4-Stage Fail-Closed Readiness Gate Component (`crates/tf-analytics`) | Proposed |
| `ADR-C23-02` | [C23 Analytics](components/C23_data_analytics_and_readiness.md) | Zero-Copy Parquet Footer & Manifest Scanning (Zero Duplicated Ticks, `< 15 MB/yr` PG Rollups) | Proposed |
| `ADR-C23-03` | [C23 Analytics](components/C23_data_analytics_and_readiness.md) | Separate Coverage Thresholds & Provenance Rules Across Backtest, ML Training, Paper & Live Stages | Proposed |
| `ADR-UI-01` | [UI Cockpit](components/UI_operator_command_center.md) | Server-Coalesced Live Stream (`150 ms`) & Zero Browser Trading Math | Proposed |
| `ADR-UI-02` | [UI Cockpit](components/UI_operator_command_center.md) | Isolated Sticky Safety Bar Above All Error Boundaries | Proposed |
| `ADR-UI-03` | [UI Cockpit](components/UI_operator_command_center.md) | Strict `NetworkOnly` PWA Rules for Live & Safety Paths | Proposed |
| `ADR-UI-04` | [UI Cockpit](components/UI_operator_command_center.md) | Plain-English Non-Technical Visual-First Operator Interface — Zero Internal Spec Identifiers & Bundled Paper Artifacts | Proposed |
| `ADR-UI-05` | [UI Cockpit](components/UI_operator_command_center.md) | Full-Page Scrollable Canvas, High-Detail Plain-English Progressive Disclosure & 64-Artboard Exhaustive Coverage *(expanded to `102` screens by `ADR-UI-06`)* | Proposed |
| `ADR-UI-06` | [UI Cockpit](components/UI_operator_command_center.md) · [P4_f11](implementation_plan/phase4/P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md) | Zero Manual Custom Trade UI & Exhaustive 102-Screen Full-Page Permutation Spec | Accepted |

---

## 2. Complete Open RFC Registry (58 RFCs — Design Notes & Graduation Paths)

| ID | Component | RFC Title |
|---|---|---|
| `RFC-C01-01` | [C01 Brokers](components/C01_broker_gateway_market_data.md) | Dynamic Latency-Ranked Broker Priority for Market Data & Certified Execution |
| `RFC-C01-02` | [C01 Brokers](components/C01_broker_gateway_market_data.md) | Binary WebSocket Proxy Compression (`zstd` Streaming Frame Mode) |
| `RFC-C01-03` | [C01 Brokers](components/C01_broker_gateway_market_data.md) · [SUB-C01-WS](components/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md) | Dynamic Broker Plan-Tier Discovery & Auto-Sharding Across Dhan 20-Depth & Fyers TBT Sockets |
| `RFC-C02-01` | [C02 OMS](components/C02_oms_l5_simulator.md) | Weekly Self-Calibration Governance & Campaign Reproducibility Pinning |
| `RFC-C02-02` | [C02 OMS](components/C02_oms_l5_simulator.md) | Cancel-Before-Net Race Elimination Protocol for Virtual Internal Netting |
| `RFC-C02-03` | [C02 OMS](components/C02_oms_l5_simulator.md) · [SUB-EXEC-RL](components/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) | Broker-Native Modify-vs-Cancel-Replace Latency Profiler for Minimal OTR Footprint |
| `RFC-C03-01` | [C03 RMS](components/C03_indian_rms_span_charges.md) | MCX Commodity Tender-Period & Staggered Delivery Guardrails |
| `RFC-C03-02` | [C03 RMS](components/C03_indian_rms_span_charges.md) | Intraday SPAN Parameter Hot-Reload Without Engine Restart |
| `RFC-C03-03` | [C03 RMS](components/C03_indian_rms_span_charges.md) · [SUB-C03-C16-PREMKT](components/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) | Post-Budget-2026 Statutory Cost Engine & Expiry-Day Margin Shock Stress Test |
| `RFC-C04-01` | [C04 Strategy](components/C04_automated_strategy_discovery.md) | Provenance-Weighted Fitness Scoring (`REAL` vs `BACKFILL_SYNTH`) |
| `RFC-C04-02` | [C04 Strategy](components/C04_automated_strategy_discovery.md) | Regime-Stratified IC Feature Selection Prior |
| `RFC-C05-01` | [C05 ML](components/C05_strategy_ml_runtime_management.md) | Offline RL Reward Shaping Spec (Aligned Verbatim With C08) |
| `RFC-C05-02` | [C05 ML](components/C05_strategy_ml_runtime_management.md) | Conformal Prediction Intervals for Quantile MAE/MFE Stops |
| `RFC-C05-03` | [C05 ML](components/C05_strategy_ml_runtime_management.md) · [SUB-EXEC-RL](components/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) | Multi-Step Counterfactual Importance-Weighted Offline RL Advantage Estimation |
| `RFC-C06-01` | [C06 Regime](components/C06_market_regime_engine.md) | Underserved Regime Discovery Feedback Signal to C17 AutoFactory |
| `RFC-C06-02` | [C06 Regime](components/C06_market_regime_engine.md) | Multi-Underlying Cross-Index Regime Consensus |
| `RFC-C07-01` | [C07 Position](components/C07_position_management.md) | Cost-Aware Dynamic Delta-Hedge Deadband Sizing |
| `RFC-C07-02` | [C07 Position](components/C07_position_management.md) | Intraday Core + Satellite Re-Entry Around Anchored VWAP |
| `RFC-C08-01` | [C08 Ledger](components/C08_decision_ledger_post_exit_rl.md) | Counterfactual Reward Calibration Against Real L5 Slippage & C03 Charges |
| `RFC-C08-02` | [C08 Ledger](components/C08_decision_ledger_post_exit_rl.md) | Setup Embedding Schema Versioning & Zero-Downtime Re-Indexing |
| `RFC-C09-01` | [C09 Kernel](components/C09_unified_deterministic_kernel.md) | Multi-Shard Horizontal Scaling Across Apple Silicon Performance Cores |
| `RFC-C09-02` | [C09 Kernel](components/C09_unified_deterministic_kernel.md) | Automated Binary-Search Divergence Debugger (`truefill replay bisect`) |
| `RFC-C10-01` | [C10 Rules](components/C10_bitemporal_market_rules_ledger.md) | Weekly "Market Rules Changelog & Next-30-Day Radar" Operator Card |
| `RFC-C10-02` | [C10 Rules](components/C10_bitemporal_market_rules_ledger.md) | Semi-Automated Exchange Circular PDF Draft Extractor (Human-Gated Only) |
| `RFC-C10-03` | [C10 Rules](components/C10_bitemporal_market_rules_ledger.md) · [SUB-C10-HIST](components/subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md) | Automated Exchange Circular Diff Pipeline & Multi-Lot Coexistence Replay |
| `RFC-C11-01` | [C11 Jobs](components/C11_resumable_job_workflow_engine.md) | 90-Day Job Checkpoint Retention & C13 Parquet Cold Archival |
| `RFC-C11-02` | [C11 Jobs](components/C11_resumable_job_workflow_engine.md) | Adaptive Lane 3 Thermal & Memory Pressure Throttling on Apple Silicon |
| `RFC-C12-01` | [C12 Alerts](components/C12_notification_alerting_engine.md) | Distinct Audio & Browser Notification Profiles for P0–P3 in the PWA Cockpit |
| `RFC-C12-02` | [C12 Alerts](components/C12_notification_alerting_engine.md) | Cross-Device `ACK` & Notification Read-State Synchronization |
| `RFC-C13-01` | [C13 Lakehouse](components/C13_medallion_data_pipeline.md) | Adaptive Zstd Dictionary Training for Intraday Bronze Binary Streams |
| `RFC-C13-02` | [C13 Lakehouse](components/C13_medallion_data_pipeline.md) | Live Streaming Gold Option-Chain Materialization (1-Second Micro-Greeks) |
| `RFC-C13-03` | [C13 Lakehouse](components/C13_medallion_data_pipeline.md) | Automated Cold-Partition Remote-Vault Prefetcher & Learned Zstd Dictionary Rotation Cadence |
| `RFC-C14-01` | [C14 Registry](components/C14_permutation_search_registry.md) | Behavioral Return-Stream Correlation Deduplication (MinHash / Sketch) |
| `RFC-C14-02` | [C14 Registry](components/C14_permutation_search_registry.md) | Cross-Dataset Warm-Start Transfer of Dead-Zone Priors |
| `RFC-C15-01` | [C15 Compute](components/C15_apple_silicon_compute_engine.md) | Adaptive 2-Second Startup CPU-vs-Metal Crossover Auto-Tuner |
| `RFC-C15-02` | [C15 Compute](components/C15_apple_silicon_compute_engine.md) | Shared Deterministic Philox4x32-10 Counter-Based PRNG Across Metal and Rust CPU |
| `RFC-C15-03` | [C15 Compute](components/C15_apple_silicon_compute_engine.md) | Battery/Thermal-Aware Cooperative Research Yield & Dynamic Tile Scaling |
| `RFC-C16-01` | [C16 Constraints](components/C16_user_constraints_policy_engine.md) | Declarative Drawdown Step-Down Auto-Scaler |
| `RFC-C16-02` | [C16 Constraints](components/C16_user_constraints_policy_engine.md) | Scoped Anti-Tilt Cooling Period for Scheduled Loosenings |
| `RFC-C16-03` | [C16 Constraints](components/C16_user_constraints_policy_engine.md) · [SUB-C03-C16-PREMKT](components/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) | High-Conviction Selectivity Floor & Correlation-Capped Intraday Scaling |
| `RFC-C17-01` | [C17 AutoFactory](components/C17_autonomous_alpha_loop.md) | Diversification-Aware Stage 1 Gap Objective Weighting |
| `RFC-C17-02` | [C17 AutoFactory](components/C17_autonomous_alpha_loop.md) | Adaptive Overnight Budget Reallocation Across Multiple High-Value Gaps |
| `RFC-C17-03` | [C17 AutoFactory](components/C17_autonomous_alpha_loop.md) · [SUB-EXEC-RL](components/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) | Automated Sim-to-Paper-to-Live Gap Attribution Scorecard & Drift Trigger |
| `RFC-C18-01` | [C18 Gates](components/C18_lifecycle_broker_approval_gates.md) | Batch Kernel-Patch Renewal Dossier |
| `RFC-C18-02` | [C18 Gates](components/C18_lifecycle_broker_approval_gates.md) | Multi-Horizon Regime-Conditioned Decay Baselines |
| `RFC-C19-01` | [C19 Kill Switch](components/C19_failsafe_kill_switch.md) | External Cloud Dead-Man Heartbeat (Host Power/ISP Blackout Guard) |
| `RFC-C19-02` | [C19 Kill Switch](components/C19_failsafe_kill_switch.md) | Broker-Native Kill Switch API Integration |
| `RFC-C20-01` | [C20 Chaos](components/C20_chaos_verification_harness.md) | Monthly Live-Shadow Operator Fire Drill |
| `RFC-C20-02` | [C20 Chaos](components/C20_chaos_verification_harness.md) | Automated Mutation Testing Gate for Safety Crates |
| `RFC-C21-01` | [C21 Tax](components/C21_indian_itr_tax_accounting.md) | Multi-Entity / Family PAN Partitioning Inside One TrueFill Installation |
| `RFC-C21-02` | [C21 Tax](components/C21_indian_itr_tax_accounting.md) | Optional Automated Dividend & AIS/TIS JSON Reconciliation Helper |
| `RFC-C22-01` | [C22 Screener](components/C22_autonomous_instrument_screener.md) | Intraday Volatility-Shock Fast-Track Promotion to Tier-B Watchlist |
| `RFC-C22-02` | [C22 Screener](components/C22_autonomous_instrument_screener.md) | Sector-Concentration Cap & Factor-Neutral Stock F&O Diversification |
| `RFC-C23-01` | [C23 Analytics](components/C23_data_analytics_and_readiness.md) | Unified Gap Classification Taxonomy & One-Click C11 Backfill Orchestration Protocol |
| `RFC-C23-02` | [C23 Analytics](components/C23_data_analytics_and_readiness.md) | Option Chain `ATM ± 10` Completeness & Cross-Broker Divergence Scorecard |
| `RFC-UI-01` | [UI Cockpit](components/UI_operator_command_center.md) | Read-Only `Cmd+K` Quick Jump & Keyboard Replay Scrubber |
| `RFC-UI-02` | [UI Cockpit](components/UI_operator_command_center.md) | Colorblind-Safe High-Contrast Palette Toggle |
| `RFC-UI-03` | [UI Cockpit](components/UI_operator_command_center.md) · [P4_f11](implementation_plan/phase4/P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md) | OpenAPI-Backed Journal/Risk/Top-20/Rules Permutation Contract |

---

## 3. Traversal

- **Phase 5 Control Plane ADRs & RFCs (`ADR-C24..C27-01..05`, `RFC-CP-01..06`):** [CP_03 20-ADR & 6-RFC Register](components/subspecs/CP_03_20_adr_and_6_rfc_register.md) | [C24–C27 Harmonized Pack](components/C24_C27_harmonized_architecture_storage_and_ecosystem_pack.md) | [C24 Broker Hub](components/C24_broker_integration_hub_and_auth_console.md) | [C25 Secret Vault](components/C25_openbao_secret_vault_control_center.md) | [C26 Observability](components/C26_unified_observability_logs_and_monitoring.md) | [C27 Global Auth](components/C27_global_auth_sessions_and_zero_trust_perimeter.md) | [CP_01](components/subspecs/CP_01_architecture_er_schema_and_async_eventing.md) | [CP_02](components/subspecs/CP_02_rust_ecosystem_scaffold_coding_and_runbooks.md) | [CP_04](components/subspecs/CP_04_186_screen_paper_to_backend_parity_matrix.md)
- **Home:** [README.md](README.md) | **Architecture:** [ARCHITECTURE.md](ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](GLOSSARY.md)
- **Context Docs:** [PROJECT_CONTEXT.md](context/PROJECT_CONTEXT.md) | [DECISION_LEDGER.md](context/DECISION_LEDGER.md) | [PITFALLS_LEDGER.md](context/PITFALLS_LEDGER.md) | [STYLE_GUIDE.md](STYLE_GUIDE.md)
- **Cross-Cutting Engineering Pillars:** [Mission PRD](pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming Registry](pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold v1.2.3 Guide](pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem & Feasibility](pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Database & Schema](pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Async & Updaters](pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [API Contracts](pillars/API_DESIGN_AND_CONTRACTS.md) | [Coding & DoD](pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Perf & Integrity](pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Races & Continuity](pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Recursive Component Sub-Specs (All 17):** [SUB-C01](components/subspecs/C01_broker_wire_protocols_and_black76_math.md) | [SUB-C01-WS](components/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md) | [SUB-C02](components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) | [SUB-EXEC-RL](components/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md) | [SUB-C03](components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md) | [SUB-C03-C16-PREMKT](components/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) | [SUB-C04](components/subspecs/C04_causal_features_ir_and_gauntlet_math.md) | [SUB-C05–C07](components/subspecs/C05_C06_C07_ml_regime_position_math.md) | [SUB-C08/C14/C17](components/subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) | [SUB-C09](components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) | [SUB-C10–C13](components/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [SUB-C10-HIST](components/subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md) | [SUB-C15/C20](components/subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) | [SUB-C18/C19](components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) | [SUB-C21](components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) | [SUB-C22](components/subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md) | [SUB-C23](components/subspecs/C23_coverage_gap_and_readiness_gates_spec.md)
- **Implementation Plan & Libraries:** [implementation_plan/README.md](implementation_plan/README.md) | [BEAD_DEPENDENCY_LEDGER.md](implementation_plan/BEAD_DEPENDENCY_LEDGER.md) | [Libraries Registry](pillars/libraries/README.md) | [Solo Runbook](pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
