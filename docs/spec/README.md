# Specifications

Technical specifications define exact API, schema, SLA, and operational contracts.

## TrueFill Specifications (24 Components + 17 Sub-Specs + 11 Pillars)

- [TrueFill Master Specification Hub](../README.md)
- [System Architecture](../ARCHITECTURE.md)
- [Paper UI Design Book (102 Screens)](../design/paper/README.md)
- [Recursive Beads Implementation Plan (370 Beads)](../implementation_plan/README.md)

## Scaffold Foundation Specifications

- [SPEC-0001: Platform Core Contracts & SLAs](0001-platform-spec.md)

## Specification Layout

```mermaid
flowchart TB
  SPEC["docs/spec/"] --> COMP["components/ (29 specs: C01..C27 + UI + C24-C27 pack)"]
  SPEC --> SUB["subspecs/ (21 recursive sub-specs incl. CP_01..CP_04)"]
  SPEC --> PIL["pillars/ (11 cross-cutting pillars)"]
  PIL --> LIB["pillars/libraries/ (LIB_01..LIB_04 + registry)"]
  COMP -. "ADR/RFC records extracted to" .-> ADR["docs/adr/ + docs/rfc/"]
```

Every component spec keeps its `ADRs & RFCs` section headings; each record body now lives in its own file under [docs/adr](../adr/README.md) or [docs/rfc](../rfc/README.md), catalogued in the unified [ADR & RFC Registry](../adr/ADR_RFC_INDEX.md).

## Component Specifications (`components/`)

- [C01 — Broker Gateway, Auth & Consolidated L5 Market Data](components/C01_broker_gateway_market_data.md)
- [C02 — TrueFill OMS & Self-Calibrating L5 Simulator](components/C02_oms_l5_simulator.md)
- [C03 — Enterprise Indian RMS, SPAN Margin & Charges Engine](components/C03_indian_rms_span_charges.md)
- [C04 — Automated Strategy Discovery & Creation Engine](components/C04_automated_strategy_discovery.md)
- [C05 — Strategy-Conditioned ML & Runtime Trade Management](components/C05_strategy_ml_runtime_management.md)
- [C06 — Market Regime Engine & Dynamic Deployment Orchestrator](components/C06_market_regime_engine.md)
- [C07 — Active Position Management Engine](components/C07_position_management.md)
- [C08 — Decision Ledger, Trade Journal & Post-Exit RL Engine](components/C08_decision_ledger_post_exit_rl.md)
- [C09 — Unified Deterministic Event Loop & State Machine Kernel](components/C09_unified_deterministic_kernel.md)
- [C10 — Bi-Temporal Market Calendar, Rules & Exchange Change Ledger](components/C10_bitemporal_market_rules_ledger.md)
- [C11 — Durable Async Resumable Job & Workflow Engine](components/C11_resumable_job_workflow_engine.md)
- [C12 — Multi-Channel Notification & Alerting Engine](components/C12_notification_alerting_engine.md)
- [C13 — Real-Time & Medallion Lakehouse Data Pipeline](components/C13_medallion_data_pipeline.md)
- [C14 — Experiment, Permutation & Search-Space Registry](components/C14_permutation_search_registry.md)
- [C15 — Apple Silicon Compute & Execution Optimization Engine](components/C15_apple_silicon_compute_engine.md)
- [C16 — User-Defined Constraints & Policy Engine](components/C16_user_constraints_policy_engine.md)
- [C17 — Autonomous Alpha Discovery & Lifecycle Loop (`AutoFactory`)](components/C17_autonomous_alpha_loop.md)
- [C18 — Strategy Lifecycle, Approval Gates & Broker Deployment Governance](components/C18_lifecycle_broker_approval_gates.md)
- [C19 — Fail-Safe Multi-Level Kill Switch & Emergency Watchdog](components/C19_failsafe_kill_switch.md)
- [C20 — Chaos Engineering & Verification Harness](components/C20_chaos_verification_harness.md)
- [C21 — Indian ITR-Compliant Tax & Multi-Broker Accounting Engine](components/C21_indian_itr_tax_accounting.md)
- [C22 — Autonomous Instrument Screener, Ultra-Lean Storage & Single-Host Runtime Orchestrator](components/C22_autonomous_instrument_screener.md)
- [C23 — Data Analytics, Coverage Ledger & 4-Stage Readiness Gates](components/C23_data_analytics_and_readiness.md)
- [C24–C27 Harmonized Architecture, Storage & Ecosystem Pack](components/C24_C27_harmonized_architecture_storage_and_ecosystem_pack.md)
- [C24 — Broker Integration Hub & Unified Auth Console](components/C24_broker_integration_hub_and_auth_console.md)
- [C25 — OpenBao Secret Vault Control Center](components/C25_openbao_secret_vault_control_center.md)
- [C26 — Unified Observability, Live Logs & System Monitor](components/C26_unified_observability_logs_and_monitoring.md)
- [C27 — Global Auth, Sessions & Zero-Trust Perimeter](components/C27_global_auth_sessions_and_zero_trust_perimeter.md)
- [UI — Plain-English Operator Command Center (React 19 Visual Cockpit)](components/UI_operator_command_center.md)

## Recursive Sub-Specifications (`subspecs/`)

- [C01 Sub-Spec — Broker Wire Protocols, Auth Flows & Black-76 Math](subspecs/C01_broker_wire_protocols_and_black76_math.md)
- [C01 / C13 Sub-Spec — 4 Segregated Broker Lanes & Top-20 Intraday Storage Budget (`ADR-C13-07`)](subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md)
- [C02 / C05 / C17 Sub-Spec — Live Execution Hardening & 3-Loop Closed-Loop RL](subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)
- [C02 Sub-Spec — OMS 11-State FSM, L5 Simulator & STP Proofs](subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md)
- [C03 / C16 Sub-Spec — 08:45 IST Pre-Market Risk Derivation, Pure Intraday MIS Short Margins, Top-20 Conviction Allocator & Rate-Limit Parity](subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md)
- [C03 Sub-Spec — SPAN 16-Scenario Math & Indian Statutory Charges Tables](subspecs/C03_span_16_scenario_and_indian_charges_tables.md)
- [C04 Sub-Spec — Causal Features, `StrategyIr` Grammar & Gauntlet Math](subspecs/C04_causal_features_ir_and_gauntlet_math.md)
- [C05 / C06 / C07 Sub-Spec — ML Tree Compiler, CQL RL, Causal Regime & House-Money Position Math](subspecs/C05_C06_C07_ml_regime_position_math.md)
- [C08 / C14 / C17 Sub-Spec — Decision Ledger Waterfall, Canonical Registry & AutoFactory Isolation](subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md)
- [C09 Sub-Spec — Kernel WAL Wire Format, SPSC Memory Proofs & Deterministic Replay](subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)
- [C10 / C11 / C12 / C13 Sub-Spec — Bi-Temporal Rules, Fenced Jobs, Redacted Alerts & Lakehouse Safety](subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md)
- [C10 Sub-Spec — 5-Year Historical Rules Corpus (`2021–2026+`), CAS Safe Windows & 18-Source Autonomous Updater](subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md)
- [C15 / C20 Sub-Spec — Apple Silicon Metal/AMX Compute & 20 Nightmare Chaos Drills](subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md)
- [C18 / C19 Sub-Spec — Governance Cryptography, Shared-Memory Latch & Flatten Protocol](subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)
- [C21 Sub-Spec — Indian ITR Cross-Broker FIFO, Sec 112A, Statutory Walkthroughs & 8-File CA Pack](subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)
- [C22 Sub-Spec — Scoring Math, `CompactL5Codec`, Auto-Host Scaling & Portable Sync Spec](subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md)
- [C23 Sub-Spec — Coverage, Gap Classification & 4-Stage Readiness Gates](subspecs/C23_coverage_gap_and_readiness_gates_spec.md)
- [CP_01 — Control Plane Architecture, ER Schema & Async Eventing (`C24`–`C27`)](subspecs/CP_01_architecture_er_schema_and_async_eventing.md)
- [CP_02 — Rust Ecosystem, Scaffold Integration, Coding Practices & Operator Runbooks](subspecs/CP_02_rust_ecosystem_scaffold_coding_and_runbooks.md)
- [CP_03 — Phase 5 Control Plane 20-ADR & 6-RFC Register](subspecs/CP_03_20_adr_and_6_rfc_register.md)
- [CP_04 — 187-Screen Paper-to-Backend Parity Matrix (`00`–`19`)](subspecs/CP_04_186_screen_paper_to_backend_parity_matrix.md)

## Cross-Cutting Engineering Pillars (`pillars/`)

- [TrueFill — Cross-Cutting Pillar: API Design, Wire Protocols & CLI Contracts](pillars/API_DESIGN_AND_CONTRACTS.md)
- [TrueFill — Cross-Cutting Pillar: Async Eventing, Jobs & Automated External Updaters](pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md)
- [TrueFill — Cross-Cutting Pillar: Coding Practices, Pure-Rust Standards & Monorepo Structure](pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md)
- [TrueFill — Cross-Cutting Pillar: Concurrency, Race Conditions & Operational Continuity](pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- [TrueFill — Cross-Cutting Pillar: Database, Schema & Storage Architecture](pillars/DATABASE_AND_SCHEMA_DESIGN.md)
- [Pillar 2 — Authoritative Naming & Topology Registry](pillars/NAMING_AND_TOPOLOGY_REGISTRY.md)
- [TrueFill — Cross-Cutting Pillar: Performance Modeling & Data Integrity Engineering](pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md)
- [Pillar 1 — Solo Profitability Mission & Product Requirements Document (PRD)](pillars/PRD_SOLO_PROFITABILITY_MISSION.md)
- [Pillar 4 — Rust Ecosystem Evaluation & Technical Feasibility Proofs](pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)
- [Pillar 3 — `rust-app-scaffold v1.2.3` Integration Guide](pillars/SCAFFOLD_INTEGRATION_GUIDE.md)
- [Day-2 Solo-Maintainer Runbook & Disaster Recovery Guide](pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

### Library Deep-Dives (`pillars/libraries/`)

- [LIB-01 — Lakehouse, Compute & Apple Silicon Libraries](pillars/libraries/LIB_01_lakehouse_compute_and_apple_silicon.md)
- [LIB-02 — Deep Integration Guide: ML, Statistics & Quant Math](pillars/libraries/LIB_02_ml_statistics_and_quant_math.md)
- [LIB-03 — Deep Integration Guide: Brokers, Wire Protocols, Security & Exchange Formats](pillars/libraries/LIB_03_brokers_wire_security_and_formats.md)
- [Library Deep Guide 04 — `rust-app-scaffold v1.2.3` Crates, Web Runtime, React 19 UI & Containers](pillars/libraries/LIB_04_scaffold_runtime_ui_and_ops.md)
- [TrueFill — Master Public Packages & Libraries Registry](pillars/libraries/README.md)
