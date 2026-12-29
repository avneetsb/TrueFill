# TrueFill — Cross-Cutting Pillar: Database, Schema & Storage Architecture

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md) | [Libraries (LIB-00..04)](libraries/README.md) | [Solo-Ops Runbook](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Async Events & Updaters](ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [API & Contracts](API_DESIGN_AND_CONTRACTS.md)

---

## 1. Plain-English Purpose & Data Architecture Principles

TrueFill is an autonomous single-user algorithmic trading, research, risk, and Indian income tax system built to deliver consistent net profitability across **NSE, BSE, NFO, BFO, and MCX** via three segment-locked live Indian brokers (`Dhan = 1` F&O, `Zerodha = 2` EQ, `Fyers = 3` MCX; `Sim = 255`; `AngelOne` and `Upstox` pruned with zero quality loss per `ADR-C01-04`). Every rupee of realized profit depends on **exact financial arithmetic, point-in-time historical truth, zero paper-to-live contamination, and crash-proof durability**.

This cross-cutting pillar defines the single authoritative schema, migration, indexing, partitioning, role-isolation, and retention contract spanning all **120 unique TrueFill PostgreSQL 17 tables** (`18` migrations: `m0007..m0024`), **Valkey 8.1 hot state**, and the **ultra-lean `CompactL5Codec` v2 Parquet Medallion Lakehouse** (`~42–60 MB/trading day` = **`~15.0 GB/yr` live + `~14.0 GB` cold 4-yr `2021–2024` = `~29 GB` 5-yr bootstrap**, hard ceiling **`<= 45 GB`** on `256 GB` SSD) + **`< 120 MB/yr` permanent PG metadata** + **`< 25 MB` 5-yr historical rules corpus** + **`0 GB` permanent Gold features**.

> **Authoritative Spec Baseline:** `106` total `.md` docs (incl. `context/*.md` & `design/paper/README.md`) · `102` Paper screens (`16` pages, `13` UI views, `93` semantic tokens, `20` shared components) · `3` live brokers (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX; `Sim=255`) · `24` components (`C01..C23 + UI`) · `22` workspace `crates/tf-*` (`20` safe + `2` unsafe; single shared pure-Rust feature pipeline in `crates/tf-strategy/src/features.rs`) · `18` migrations (`m0007..m0024`) · `120` unique tables · `93` ADRs · `58` RFCs · `26` races (`RACE-01..RACE-26`) · `14` `ARCH-*` (`ARCH-01..ARCH-14`) · `20` C20 Chaos Drills (`D01..D20`) · `18` external updaters · `370` total beads (`298` atomic `< 5 min` tasks).

### 1.1 Five Non-Negotiable Persistence Invariants
1. **Exact Integer Money & Fixed-Point Prices:** Every database price column stores `Price(i64)` scaled by `10_000` (`_1e4`, where `₹1.00 = 10_000` and `₹0.05 = 500`), and every monetary ledger, margin, fee, PnL, and tax column stores `Paise(i64)` (`_paise`, where `₹1.00 = 100`). Floating-point `REAL`/`DOUBLE PRECISION` is forbidden for money or fill prices and reserved strictly for statistical telemetry (`sharpe`, `dsr`, `pbo`, `psi`, `health_score`).
2. **Polyglot Tier Separation (`PG17` vs `Valkey 8.1` vs `NVMe Parquet`):** PostgreSQL 17 (`truefill-db`) owns transactional state, bi-temporal rules, orders, fills, governance, jobs, audit trails, `pgvector` embeddings, and Indian ITR tax ledgers. High-frequency tick streams (`250_000` ticks/sec bursts) never write row-by-row to PostgreSQL; they land in immutable **Bronze** `.bin.zst` and compacted **Silver/Gold** Parquet ([C13](../components/C13_medallion_data_pipeline.md)), federated optionally into SQL analytics through `pg_duckdb`.
3. **Database-Enforced Safety Walls:** Critical domain invariants live inside PostgreSQL constraints, triggers, and SQL roles — never solely in application code:
   - Non-overlapping bi-temporal history enforced via `EXCLUDE USING gist` (`btree_gist`) in [C10](../components/C10_bitemporal_market_rules_ledger.md).
   - Monotonic multiple-testing trial counter `N` enforced via `BEFORE UPDATE OR DELETE` trigger in [C14](../components/C14_permutation_search_registry.md).
   - Zero-paise attribution waterfall (`CHECK` invariant) in [C08](../components/C08_decision_ledger_post_exit_rl.md).
   - `LIVE`-only, non-virtual-netting tax isolation (`CHECK (mode = 'LIVE')` and `CHECK (is_virtual_netting = FALSE)`) in [C21](../components/C21_indian_itr_tax_accounting.md).
   - `REVOKE ALL` SQL role walls isolating [C17 AutoFactory](../components/C17_autonomous_alpha_loop.md) and `PAPER` mode from live order/certificate tables.
4. **Non-Destructive Forward-Only Migration Safety:** All TrueFill schema evolution lives inside `rust-app-scaffold v1.2.3`'s `crates/app-migrations/src/lib.rs` starting at **`m0007_...`** through **`m0023_...`** (`17` migrations, `112` tables), strictly compliant with `make check-migrations` (zero `DROP TABLE`, zero `DROP COLUMN`, zero destructive `TRUNCATE` in `up()`, deterministic reversible `down()` for clean CI rollbacks).
5. **Verified Offsite Recovery:** Every backup is useless until restored. Weekly automated `make restore-drill` and [C13](../components/C13_medallion_data_pipeline.md) Sunday `rclone crypt` drills verify SHA-256 and BLAKE3 checksums end-to-end.

### 1.2 Polyglot Storage & Isolation Topology
```mermaid
flowchart LR
  subgraph RUNTIME["Runtime Services & Role Isolation"]
    LIVE["trading-engine + market-ingestor\nRole: tf_live_role\n(Read/Write Live OMS, RMS, WAL, Ledger)"]
    PAPER["trading-engine (PAPER)\nRole: tf_paper_role\n(Denied Live Certs & Live Broker Creds)"]
    AUTO["research-worker (C17 AutoFactory)\nRole: tf_autofactory_role\n(REVOKE promotion_certificates & live OMS)"]
    TAX["event-worker (C21 Tax Engine)\nRole: tf_tax_role\n(LIVE & !virtual_netting Only)"]
  end

  subgraph PG["PostgreSQL 17 (truefill-db) — 120 Tables (m0007..m0024)"]
    PG_B["Bi-Temporal Rules & Catalog\n(btree_gist EXCLUDE | C10, C01, C13)"]
    PG_O["Monthly Partitioned Ledger\n(oms_orders | oms_fills |\ndecision_ledger | trade_actions)"]
    PG_V["pgvector HNSW (vector 64)\n+ pg_duckdb Parquet Federation"]
    PG_G["Governance, Kill, Tax, Screener, Analytics & Host\n(C16, C18, C19, C21, C22, C23, host_session_locks)"]
  end

  subgraph HOT["Valkey 8.1 (truefill-redis | Auto-Probed)"]
    VK_NO["Safety & Nonce Partition (noeviction)\ntf:c19:kill:* | tf:c18:cert:* | tf:notify:nonce:*"]
    VK_LRU["Hot Cache Partition (allkeys-lru)\ntf:l5:latest:* | tf:c14:fp:* | tf:c22:* | tf:host:*"]
  end

  subgraph LAKE["Single-Host SSD + Offline Portable Backup"]
    NVME["Bronze (7d/14d/30d, 3 zstd 0.13 dicts) ->\nSilver CompactL5Codec v2 (~15.0 GB/yr live, >90d ATM+-6, >180d ZSTD19)\n+ Cold 2021-2024 (~14.0 GB, on-the-fly Black-76 L5) ->\nGold (0 GB permanent rolling features | <=45 GB cap)"]
    OFF["Tier-0: usb_vault_crypt (/Volumes/TrueFillVault)\nOpt Tier-1: gdrive_ultra_crypt (20 TB, zero lock-in)"]
  end

  LIVE --> PG_B & PG_O & PG_G & VK_NO & VK_LRU
  PAPER --> PG_B & PG_O & VK_LRU
  AUTO --> PG_B & PG_V & VK_LRU & NVME
  TAX --> PG_B & PG_G & VK_LRU
  PG_V -. "Zero-copy SQL read" .-> NVME
  NVME -->|"02:00 IST rclone copy"| OFF

  classDef live fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef paper fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef auto fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef tax fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef kill fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef stor fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class LIVE live
  class PAPER paper
  class AUTO auto
  class TAX tax
  class VK_NO kill
  class PG_B,PG_O,PG_V,PG_G,VK_LRU,NVME,OFF stor
```

---

## 2. SeaORM 2.0 Master Migration Map (`m0007` through `m0024`)

### 2.1 Alignment With `rust-app-scaffold v1.2.3`
`rust-app-scaffold v1.2.3` owns foundation migrations `m0001` through `m0006` inside `crates/app-migrations/src/lib.rs` (covering `app-auth` operator accounts/sessions/TOTP, `app-audit` immutable hash-chained audit logs, `app-jobs` base queue primitives, `app-notify`/`app-webhooks` base channels, and `app-storage` object metadata). TrueFill appends **18 strictly dependency-ordered SeaORM 2.0 migrations (`m0007`–`m0024`)** mapping all **120 domain tables** verbatim from component specs [C01](../components/C01_broker_gateway_market_data.md) through [C23](../components/C23_data_analytics_and_readiness.md), [C10 Historical Rules & Auto-Updater Sub-Spec](../components/subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md), [C03/C16 Pre-Market Risk & Top-20 Allocator Sub-Spec](../components/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md), and [UI](../components/UI_operator_command_center.md).

### 2.2 Complete Dependency-Ordered Migration Registry (All 120 Tables)

| Migration Module (`crates/app-migrations/src/`) | Component(s) | Exact Tables Created (Count = 120) | Extensions, Triggers, Constraints & Dependencies | Reversible `down()` Strategy |
|---|---|---|---|---|
| `m0007_tf_extensions_and_c10_bitemporal_rules.rs` | [C10](../components/C10_bitemporal_market_rules_ledger.md) | `market_holidays`, `market_session_slots`, `broker_session_windows`, `bitemporal_contract_rules`, `bitemporal_fee_schedules`, `bitemporal_tax_rules`, `surveillance_lists`, `symbol_lineage`, `corporate_actions`, `grandfathered_fmv_20180131`, `circular_impact_reports` (**11**) | Enables `btree_gist`, `vector` (`pgvector`), and `pg_duckdb`; creates 6 `EXCLUDE USING gist` bi-temporal range constraints (`[)` half-open `TSTZRANGE`). | Drops the 11 tables in reverse FK order (`market_session_slots` before `market_holidays`); leaves shared extensions intact. |
| `m0008_tf_c01_brokers_and_instruments.rs` | [C01](../components/C01_broker_gateway_market_data.md) ([Sub-Spec](../components/subspecs/C01_broker_wire_protocols_and_black76_math.md)) | `broker_accounts`, `instrument_master`, `broker_token_map`, `reconciliation_diffs`, `broker_health_events` (**5**) | Enforces `broker_id IN (1,2,3,255)` (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX, `Sim=255`), `vault_secret_path LIKE 'secret/truefill/c01/brokers/%'`, `idx_inst_chain`, `idx_recon_open`. | Drops `broker_health_events`, `reconciliation_diffs`, `broker_token_map`, `instrument_master`, `broker_accounts`. |
| `m0009_tf_c13_lakehouse_catalog.rs` | [C13](../components/C13_medallion_data_pipeline.md) | `lakehouse_partitions`, `lakehouse_snapshots`, `lakehouse_snapshot_files`, `data_quality_issues`, `offsite_restore_drills` (**5**) | Pins 32-byte `BYTEA` `dataset_snapshot_hash` and `rules_snapshot_hash`, `CHECK (pit_leak_count = 0)`, `idx_lh_part_lookup`, `idx_lh_part_backup`, `idx_dq_date_status`. | Drops `offsite_restore_drills`, `data_quality_issues`, `lakehouse_snapshot_files`, `lakehouse_snapshots`, `lakehouse_partitions`. |
| `m0010_tf_c11_jobs_and_c12_alerts.rs` | [C11](../components/C11_resumable_job_workflow_engine.md), [C12](../components/C12_notification_alerting_engine.md) | `job_dag_runs`, `jobs`, `job_dag_edges`, `job_dlq`, `notifications`, `notification_deliveries`, `notification_routes`, `notification_nonces`, `notification_digest_buffer` (**9**) | Creates `SKIP LOCKED` claim index `idx_jobs_claim_lane_run_after`, `idx_jobs_stale_lease`, `idx_notifications_active_p0`, `idx_notif_nonces_expiry`. | Drops C12 child tables (`notification_digest_buffer`, `notification_deliveries`, `notification_nonces`, `notification_routes`, `notifications`) then C11 (`job_dlq`, `job_dag_edges`, `jobs`, `job_dag_runs`). |
| `m0011_tf_c02_oms_and_l5_sim.rs` | [C02](../components/C02_oms_l5_simulator.md) ([Sub-Spec](../components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md)) | `oms_baskets`, `oms_orders`, `oms_fills`, `oms_virtual_positions`, `oms_paper_capital_ledger`, `oms_sim_calibration` (**6**) | Declarative monthly `PARTITION BY RANGE` on `oms_orders` & `oms_fills` (pre-creates current + next 2 monthly partitions), 11-state FSM `CHECK`, `is_virtual_netting`, `idx_oms_orders_active`, `idx_oms_orders_broker_uid`. | Drops `oms_sim_calibration`, `oms_paper_capital_ledger`, `oms_virtual_positions`, `oms_fills`, `oms_orders`, `oms_baskets`. |
| `m0012_tf_c03_rms_and_c16_constraints.rs` | [C03](../components/C03_indian_rms_span_charges.md) ([Sub-Spec](../components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md)), [C16](../components/C16_user_constraints_policy_engine.md) | `rms_span_files`, `rms_limit_profiles`, `rms_broker_margin_snapshots`, `rms_risk_events`, `user_policies`, `policy_change_log`, `policy_runtime_state` (**7**) | Single-active policy invariant `uq_user_policies_single_active`, `idx_rms_margin_acct_ts`, `idx_rms_risk_events_ts`. | Drops C16 (`policy_runtime_state`, `policy_change_log`, `user_policies`) then C03 (`rms_risk_events`, `rms_broker_margin_snapshots`, `rms_limit_profiles`, `rms_span_files`). |
| `m0013_tf_c09_kernel_and_c19_kill_switch.rs` | [C09](../components/C09_unified_deterministic_kernel.md) ([Sub-Spec](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md)), [C19](../components/C19_failsafe_kill_switch.md) ([Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)) | `kernel_wal_segments`, `kernel_checkpoints`, `kernel_reconciliation_runs`, `kill_switch_state`, `kill_switch_events`, `kill_rearm_challenges` (**6**) | Seeds fail-closed default `global:all` row in `kill_switch_state` (paired with `384 B` `3 × 128 B` `#[repr(C, align(128))]` `WatchdogShmRegion` `/tf_kill_watchdog_v1` in `crates/tf-shm`); indexes `idx_kernel_wal_shard_date`, `idx_kernel_cp_latest`; `octet_length(recon_snapshot_hash) = 32`. | Drops C19 (`kill_rearm_challenges`, `kill_switch_events`, `kill_switch_state`) then C09 (`kernel_reconciliation_runs`, `kernel_checkpoints`, `kernel_wal_segments`). |
| `m0014_tf_c04_strategy_and_c05_ml.rs` | [C04](../components/C04_automated_strategy_discovery.md) ([Sub-Spec](../components/subspecs/C04_causal_features_ir_and_gauntlet_math.md)), [C05](../components/C05_strategy_ml_runtime_management.md) | `strategy_catalog`, `gauntlet_reports`, `feature_ic_stats`, `ml_models`, `ml_drift_metrics`, `ml_shadow_comparisons` (**6**) | `strategy_catalog` precedes `gauntlet_reports` and `ml_models` FKs; enforces `idx_one_champion_per_strat_family` partial unique index and `idx_gauntlet_verdict_dsr`. | Drops C05 (`ml_shadow_comparisons`, `ml_drift_metrics`, `ml_models`) then C04 (`feature_ic_stats`, `gauntlet_reports`, `strategy_catalog`). |
| `m0015_tf_c06_regime_and_c07_position_mgmt.rs` | [C06](../components/C06_market_regime_engine.md), [C07](../components/C07_position_management.md) | `regime_history`, `regime_affinity_matrix`, `regime_transitions`, `position_mgmt_specs`, `managed_positions`, `position_adjustment_events` (**6**) | `position_mgmt_specs` precedes `managed_positions` and `position_adjustment_events`; creates `idx_pos_adj_position_ts`. | Drops C07 (`position_adjustment_events`, `managed_positions`, `position_mgmt_specs`) then C06 (`regime_transitions`, `regime_affinity_matrix`, `regime_history`). |
| `m0016_tf_c08_decision_ledger_pgvector.rs` | [C08](../components/C08_decision_ledger_post_exit_rl.md) ([Sub-Spec](../components/subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md)) | `decision_ledger`, `trade_actions`, `post_exit_outcomes` (**3**) | Declarative monthly `PARTITION BY RANGE` on `decision_ledger` & `trade_actions` (pre-creates current + next 2 monthly partitions); `vector(64)` HNSW index (`m = 16, ef_construction = 64`), `chk_waterfall_exact_zero`, `chk_live_cert_present`, `idx_decision_ledger_skip_coalesce`. | Drops `post_exit_outcomes`, `trade_actions`, `decision_ledger`. |
| `m0017_tf_c14_registry_and_c15_compute.rs` | [C14](../components/C14_permutation_search_registry.md), [C15](../components/C15_apple_silicon_compute_engine.md) | `registry_global_counters`, `registry_holdout_touches`, `registry_trials`, `registry_memo_cache`, `compute_parity_runs` (**5**) | Installs `fn_prevent_counter_decrement()` + `trg_prevent_counter_decrement` (`BEFORE UPDATE OR DELETE` anti-reset trigger); creates 7D coverage, stale-lease, and LRU memo indexes. | Drops trigger and function, then drops `compute_parity_runs`, `registry_memo_cache`, `registry_trials`, `registry_holdout_touches`, `registry_global_counters`. |
| `m0018_tf_c18_governance_and_c17_autofactory.rs` | [C18](../components/C18_lifecycle_broker_approval_gates.md) ([Sub-Spec](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)), [C17](../components/C17_autonomous_alpha_loop.md) | `strategy_broker_deployments`, `promotion_dossiers`, `promotion_certificates`, `cert_revocations`, `retirement_postmortems`, `autofactory_config`, `autofactory_campaigns`, `autofactory_funnel_events`, `autofactory_shadow_slots` (**9**) | Creates C18 tables first (`octet_length(canonical_payload) = 283`, `octet_length(ed25519_sig) = 64`), then C17 tables with singleton `autofactory_config` (`singleton_id = 1`). | Drops C17 (`autofactory_shadow_slots`, `autofactory_funnel_events`, `autofactory_campaigns`, `autofactory_config`) then C18 (`retirement_postmortems`, `cert_revocations`, `promotion_certificates`, `promotion_dossiers`, `strategy_broker_deployments`). |
| `m0019_tf_c21_indian_itr_tax.rs` | [C21](../components/C21_indian_itr_tax_accounting.md) ([Sub-Spec](../components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)) | `tax_entities`, `tax_trade_fills`, `tax_fifo_lots`, `tax_matched_disposals`, `tax_business_pnl`, `tax_business_expenses`, `tax_recon_diffs`, `tax_fy_snapshots` (**8**) | Enforces `chk_tax_fills_live_only` (`CHECK (mode = 'LIVE')`), `chk_tax_fills_no_virtual_netting` (`CHECK (is_virtual_netting = FALSE)`), `CHECK (broker_id IN (1,2,3))`, `idx_tax_fills_pan_isin_ts`, `idx_tax_fifo_open`. | Drops `tax_fy_snapshots`, `tax_recon_diffs`, `tax_business_expenses`, `tax_business_pnl`, `tax_matched_disposals`, `tax_fifo_lots`, `tax_trade_fills`, `tax_entities`. |
| `m0020_tf_c20_chaos_ui_and_sql_roles.rs` | [C20](../components/C20_chaos_verification_harness.md), [UI](../components/UI_operator_command_center.md), RBAC | `chaos_scorecards`, `ui_operator_preferences`, `ui_push_subscriptions`, `ui_saved_views` (**4**) | Creates `BRIN` indexes on monotonic `ts_ns` columns; provisions and grants/revokes `tf_live_role`, `tf_paper_role`, `tf_autofactory_role`, and `tf_tax_role` across the base 90 tables (`m0021` extends RBAC to 96 tables; `m0022` extends RBAC to all 104 tables). | Revokes privileges, drops BRIN indexes, and drops `ui_saved_views`, `ui_push_subscriptions`, `ui_operator_preferences`, `chaos_scorecards`. |
| `m0021_tf_c22_screener_and_host_runtime.rs` | [C22 Autonomous Screener](../components/C22_autonomous_instrument_screener.md) (`SUB-C22`), Single-Host Runtime | `screener_runs`, `screener_scores`, `active_universe_members`, `screener_tier_budgets`, `host_runtime_profiles`, `host_session_locks` (**6**) | Single-row fenced lock on `host_session_locks` (`CHECK (lock_id = 1)`, `host_fingerprint_hash`, monotonic `lock_epoch`); auto-probed host RAM/disk/memo/backend telemetry in `host_runtime_profiles` (FK -> `screener_tier_budgets`, written from `tf-cli host detect` / `infra/.env.host-auto`); pure-integer `total_score_bps` (`0..=10_000`) & tier caps on `screener_tier_budgets`; RBAC grants to **`tf_live_role`**, **`tf_paper_role`**, **`tf_autofactory_role`**, **`tf_tax_role`**. | Revokes `m0021` grants, then drops `host_session_locks`, `host_runtime_profiles`, `screener_tier_budgets`, `active_universe_members`, `screener_scores`, `screener_runs`. |
| `m0022_tf_c23_data_analytics_and_journal_rollups.rs` | [C08](../components/C08_decision_ledger_post_exit_rl.md), [C23](../components/C23_data_analytics_and_readiness.md) ([Sub-Spec](../components/subspecs/C23_coverage_gap_and_readiness_gates_spec.md)) | `journal_period_rollups`, `trade_timing_counterfactuals`, `rl_learning_snapshots`, `data_coverage_daily`, `data_coverage_gaps`, `option_chain_health_daily`, `pipeline_readiness_gates`, `feed_quality_anomalies_daily` (**8**) | Zero raw ticks in PG (`< 20 MB/yr` C08 rollups/timing arrays + `< 15 MB/yr` C23 coverage/readiness rollups); `chk_c23_prov_sum_10000` (exact provenance bps sum), `uq_c23_gap_window`, `chk_ttc_net_exact`, GIN indexes on `playbook_tags`/`mistake_tags`, partial indexes for low coverage/open gaps/`Float16` saturation; RBAC grants to `tf_live_role` (RW), `tf_paper_role` & `tf_autofactory_role` (RO gate reads on C23), `tf_tax_role` (`REVOKE ALL` on C23). | Revokes `m0022` grants, then drops `feed_quality_anomalies_daily`, `pipeline_readiness_gates`, `option_chain_health_daily`, `data_coverage_gaps`, `data_coverage_daily`, `rl_learning_snapshots`, `trade_timing_counterfactuals`, `journal_period_rollups`. |
| `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` | [C01](../components/C01_broker_gateway_market_data.md) ([Lanes Sub-Spec](../components/subspecs/C01_segregated_ws_lanes_and_storage_v2_spec.md)), [C02](../components/C02_oms_l5_simulator.md), [C05](../components/C05_strategy_ml_runtime_management.md), [C17](../components/C17_autonomous_alpha_loop.md) ([Exec & RL Sub-Spec](../components/subspecs/C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md)) | `ws_lane_assignments`, `ws_lane_failover_events`, `oms_disaster_sl_links`, `oms_otr_and_slippage_guards`, `oms_execution_incident_log`, `rl_replay_manifests`, `rl_ope_evaluations`, `rl_feedback_directives` (**8**) | 4-lane WS isolation (`EXEC_HOT`/`QUORUM_PEER`/`ARCHIVE_BULK`/`HIST_BACKFILL`), monotonic `sl_resize_seq` (`RACE-22`) & `CANCEL_PENDING_BEFORE_EXIT` (`RACE-21`), SEBI `OTR >= 35:1` hard brake, `>= 5%` skipped-signal floor (`skipped_fraction_bps >= 500`), `global_n_after >= global_n_before` anti-reset check, RBAC grants extending isolation to 112 tables. | Revokes `m0023` grants, then drops `rl_feedback_directives`, `rl_ope_evaluations`, `rl_replay_manifests`, `oms_execution_incident_log`, `oms_otr_and_slippage_guards`, `oms_disaster_sl_links`, `ws_lane_failover_events`, `ws_lane_assignments`. |
| `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs` | [C10](../components/C10_bitemporal_market_rules_ledger.md) ([Rules 2021–2026 Sub-Spec](../components/subspecs/C10_historical_rules_2021_2026_and_auto_updater_spec.md)), [C03](../components/C03_indian_rms_span_charges.md), [C16](../components/C16_user_constraints_policy_engine.md) ([Pre-Market & Top-20 Sub-Spec](../components/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md)) | `historical_rule_change_events`, `autonomous_rule_updater_runs`, `contiguous_trading_windows`, `premarket_broker_risk_plans`, `broker_conviction_rankings`, `short_margin_audit_logs`, `rate_limit_simulation_profiles`, `rate_limit_audit_snapshots` (**8**) | `2021–2026` bi-temporal rule ledger (`< 25 MB` 5-yr corpus), Budget 2026 STT (`0.05%/0.15%`), CAS lockout windows, `08:45 IST` per-broker fail-closed risk plans (`RACE-25`), Top-20 decreasing-conviction ranking queue (`RACE-26`), MIS short-margin audit trail, unified rate-limit simulation profiles & live snapshots; extends RBAC isolation across all **120** tables (`tf_live_role`, `tf_paper_role`, `tf_autofactory_role`, `tf_tax_role`). | Revokes `m0024` grants, drops indexes, then drops `rate_limit_audit_snapshots`, `rate_limit_simulation_profiles`, `short_margin_audit_logs`, `broker_conviction_rankings`, `premarket_broker_risk_plans`, `contiguous_trading_windows`, `autonomous_rule_updater_runs`, `historical_rule_change_events`. |

### 2.3 Full PostgreSQL 17 DDL for `m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs` (8 New Tables)
```sql
-- 1. C01 Segregated 4-Lane WS Assignment Table (ADR-C01-05, RFC-C01-03)
CREATE TABLE ws_lane_assignments (
    assignment_id       UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    broker_id           SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)), -- 1=Dhan, 2=Zerodha, 3=Fyers
    broker_account_id   UUID NOT NULL,
    lane_kind           TEXT NOT NULL CHECK (lane_kind IN (
                            'EXEC_HOT', 'QUORUM_PEER', 'ARCHIVE_BULK', 'HIST_BACKFILL'
                        )),
    socket_shard_idx    SMALLINT NOT NULL CHECK (socket_shard_idx >= 0),
    plan_tier           TEXT NOT NULL DEFAULT 'DEFAULT' CHECK (plan_tier IN ('DEFAULT', 'STANDARD', 'PRIME')),
    os_qos_class        TEXT NOT NULL CHECK (os_qos_class IN (
                            'USER_INTERACTIVE', 'USER_INITIATED', 'UTILITY', 'BACKGROUND'
                        )),
    is_private_order_ws BOOLEAN NOT NULL DEFAULT FALSE,
    is_dhan_20depth_ws  BOOLEAN NOT NULL DEFAULT FALSE,
    instrument_key      BIGINT, -- NULL for HIST_BACKFILL or private order-stream wildcard
    tier_label          TEXT CHECK (tier_label IN ('PINNED_ACTIVE', 'TIER_A', 'TIER_B', 'REST_BUDGET')),
    max_rps_budget      NUMERIC(5,2) NOT NULL DEFAULT 0 CHECK (max_rps_budget >= 0),
    shed_priority       SMALLINT NOT NULL CHECK (shed_priority BETWEEN 0 AND 3), -- 3=sheds first, 0=never sheds
    assigned_epoch      BIGINT NOT NULL CHECK (assigned_epoch >= 1),
    active              BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at_ns       BIGINT NOT NULL
);
CREATE UNIQUE INDEX uq_ws_lane_assignment
    ON ws_lane_assignments (broker_account_id, lane_kind, socket_shard_idx, COALESCE(instrument_key, 0));
CREATE INDEX idx_ws_lane_active_broker
    ON ws_lane_assignments (broker_id, lane_kind, active) WHERE active = TRUE;

-- 2. C01 Failover & Monotonic Watermark Audit Log (RACE-23)
CREATE TABLE ws_lane_failover_events (
    failover_id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date            DATE NOT NULL,
    instrument_key          BIGINT NOT NULL,
    from_broker_id          SMALLINT NOT NULL CHECK (from_broker_id IN (1, 2, 3)),
    to_broker_id            SMALLINT NOT NULL CHECK (to_broker_id IN (1, 2, 3)),
    from_lane               TEXT NOT NULL CHECK (from_lane IN ('EXEC_HOT', 'QUORUM_PEER')),
    to_lane                 TEXT NOT NULL CHECK (to_lane IN ('EXEC_HOT', 'QUORUM_PEER')),
    monotonic_lane_epoch    BIGINT NOT NULL CHECK (monotonic_lane_epoch >= 1),
    watermark_exchange_ns   BIGINT NOT NULL,
    switchover_latency_us   INTEGER NOT NULL CHECK (switchover_latency_us >= 0),
    stale_ticks_dropped     INTEGER NOT NULL DEFAULT 0 CHECK (stale_ticks_dropped >= 0),
    trigger_reason          TEXT NOT NULL CHECK (trigger_reason IN (
                                'SOCKET_STALL_500MS', 'TCP_RST', 'OUTLIER_DEMOTION', 'FAILBACK_RECOVERED', 'MANUAL_OVERRIDE'
                            )),
    ts_ns                   BIGINT NOT NULL
);
CREATE INDEX idx_ws_failover_date_inst
    ON ws_lane_failover_events (trading_date DESC, instrument_key, ts_ns DESC);
CREATE INDEX idx_ws_failover_ts_brin
    ON ws_lane_failover_events USING brin (ts_ns) WITH (pages_per_range = 32, autosummarize = on);

-- 3. C02 Exchange-Resident Disaster SL-L Links (RACE-21, RACE-22)
CREATE TABLE oms_disaster_sl_links (
    link_id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    mode                TEXT NOT NULL CHECK (mode IN ('LIVE', 'PAPER')),
    broker_id           SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    broker_account_id   UUID NOT NULL,
    strategy_id         INTEGER NOT NULL,
    instrument_key      BIGINT NOT NULL,
    position_net_qty    BIGINT NOT NULL,
    sl_order_id         UUID NOT NULL,
    sl_broker_order_id  TEXT,
    sl_qty              BIGINT NOT NULL CHECK (sl_qty >= 0),
    trigger_px_1e4      BIGINT NOT NULL CHECK (trigger_px_1e4 > 0),
    limit_px_1e4        BIGINT NOT NULL CHECK (limit_px_1e4 > 0),
    sl_resize_seq       BIGINT NOT NULL DEFAULT 1 CHECK (sl_resize_seq >= 1),
    state               TEXT NOT NULL CHECK (state IN (
                            'ATTACH_PENDING', 'ACTIVE', 'MODIFY_PENDING',
                            'CANCEL_PENDING_BEFORE_EXIT', 'FILLED_RACE', 'CONFIRMED_DEAD'
                        )),
    updated_at_ns       BIGINT NOT NULL,
    UNIQUE (mode, broker_account_id, strategy_id, instrument_key, sl_order_id)
);
CREATE INDEX idx_disaster_sl_active
    ON oms_disaster_sl_links (mode, broker_account_id, instrument_key)
    WHERE state IN ('ATTACH_PENDING', 'ACTIVE', 'MODIFY_PENDING', 'CANCEL_PENDING_BEFORE_EXIT');

-- 4. C02 SEBI OTR 35:1 Hard Brake & Realized Slippage Circuit Breaker
CREATE TABLE oms_otr_and_slippage_guards (
    guard_id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date            DATE NOT NULL,
    broker_id               SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    exchange                TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    segment                 TEXT NOT NULL CHECK (segment IN ('EQ', 'FNO', 'COM')),
    underlying              TEXT NOT NULL,
    strategy_id             INTEGER NOT NULL,
    total_orders_modifies   BIGINT NOT NULL DEFAULT 0 CHECK (total_orders_modifies >= 0),
    otr_exempt_orders       BIGINT NOT NULL DEFAULT 0 CHECK (otr_exempt_orders >= 0), -- ±40% LTP or ±20 INR
    total_trades            BIGINT NOT NULL DEFAULT 0 CHECK (total_trades >= 0),
    effective_otr           NUMERIC(10,2) NOT NULL DEFAULT 0,
    raw_otr                 NUMERIC(10,2) NOT NULL DEFAULT 0,
    otr_brake_tripped       BOOLEAN NOT NULL DEFAULT FALSE, -- >= 35.0 hard brake
    baseline_slip_bps       NUMERIC(8,2) NOT NULL DEFAULT 0,
    rolling_5_slip_bps      NUMERIC(8,2) NOT NULL DEFAULT 0,
    consecutive_rejects     SMALLINT NOT NULL DEFAULT 0 CHECK (consecutive_rejects >= 0),
    slip_circuit_tripped    BOOLEAN NOT NULL DEFAULT FALSE, -- >= 2.5x median OR 3 rejects
    updated_at_ns           BIGINT NOT NULL,
    UNIQUE (trading_date, broker_id, exchange, underlying, strategy_id)
);
CREATE INDEX idx_otr_guards_tripped
    ON oms_otr_and_slippage_guards (trading_date DESC, broker_id)
    WHERE otr_brake_tripped = TRUE OR slip_circuit_tripped = TRUE;

-- 5. C02 / C20 Forensic Execution Incident Log (feeds Incident-to-Drill WAL Sanitizer)
CREATE TABLE oms_execution_incident_log (
    incident_id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date        DATE NOT NULL,
    severity            TEXT NOT NULL CHECK (severity IN ('P0', 'P1', 'P2')),
    incident_kind       TEXT NOT NULL CHECK (incident_kind IN (
                            'SLIPPAGE_CIRCUIT', 'CONSECUTIVE_REJECTS', 'OTR_BRAKE',
                            'ORPHAN_HEDGE_UNWIND', 'DISASTER_SL_RACE', 'CLOCK_SKEW_BLOCK',
                            'ISP_BLACKOUT_RECOVERY', 'EMPTY_BOOK_BLOCK'
                        )),
    broker_id           SMALLINT CHECK (broker_id IN (1, 2, 3, 255)),
    strategy_id         INTEGER,
    instrument_key      BIGINT,
    wal_segment_ref     TEXT,
    sanitized_drill_ref TEXT, -- Populated by v1 Incident-to-Drill WAL Sanitizer (C20)
    details_json        JSONB NOT NULL,
    resolved_at         TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_exec_incident_date
    ON oms_execution_incident_log (trading_date DESC, severity);
CREATE INDEX idx_exec_incident_unresolved
    ON oms_execution_incident_log (severity, created_at DESC)
    WHERE resolved_at IS NULL;

-- 6. C05 / C17 Unified Weighted Offline RL Replay Buffer Manifests
CREATE TABLE rl_replay_manifests (
    manifest_id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    dataset_snapshot_hash   BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    feature_schema_hash     BYTEA NOT NULL CHECK (octet_length(feature_schema_hash) = 32),
    live_rows               BIGINT NOT NULL CHECK (live_rows >= 0),
    paper_rows              BIGINT NOT NULL CHECK (paper_rows >= 0),
    counterfactual_rows     BIGINT NOT NULL CHECK (counterfactual_rows >= 0),
    skipped_rows            BIGINT NOT NULL CHECK (skipped_rows >= 0),
    skipped_fraction_bps    INTEGER NOT NULL CHECK (skipped_fraction_bps >= 500), -- >= 5.00%
    weight_live             NUMERIC(4,2) NOT NULL DEFAULT 1.00 CHECK (weight_live = 1.00),
    weight_paper            NUMERIC(4,2) NOT NULL DEFAULT 0.65 CHECK (weight_paper = 0.65),
    weight_counterfactual   NUMERIC(4,2) NOT NULL DEFAULT 0.40 CHECK (weight_counterfactual = 0.40),
    reward_formula_version  TEXT NOT NULL DEFAULT 'V1_CVAR_MAE_REGRET',
    manifest_blake3_hex     CHAR(64) NOT NULL UNIQUE,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 7. C05 / C18 DR-OPE Safety Gate & 5-Regime Evaluation Registry
CREATE TABLE rl_ope_evaluations (
    eval_id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    manifest_id             UUID NOT NULL REFERENCES rl_replay_manifests(manifest_id),
    algorithm               TEXT NOT NULL CHECK (algorithm IN ('CQL', 'IQL', 'LINUCB', 'THOMPSON')),
    candidate_model_hash    BYTEA NOT NULL CHECK (octet_length(candidate_model_hash) = 32),
    incumbent_model_hash    BYTEA NOT NULL CHECK (octet_length(incumbent_model_hash) = 32),
    dr_ope_estimate_bps     NUMERIC(10,3) NOT NULL,
    dr_ope_lcb95_bps        NUMERIC(10,3) NOT NULL, -- Must be > 0 and beat incumbent
    incumbent_ope_bps       NUMERIC(10,3) NOT NULL,
    regime_deltas_json      JSONB NOT NULL,         -- 5-regime matrix; min delta >= -5.0%
    min_regime_delta_pct    NUMERIC(6,2) NOT NULL,
    ece_score               NUMERIC(6,4) NOT NULL,  -- Must be <= 0.0400
    brier_score             NUMERIC(6,4) NOT NULL,
    passed_all_gates        BOOLEAN NOT NULL,
    paper_probation_days    SMALLINT NOT NULL DEFAULT 0 CHECK (paper_probation_days >= 0),
    totp_cert_hash          BYTEA CHECK (totp_cert_hash IS NULL OR octet_length(totp_cert_hash) = 32),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_rl_ope_passed
    ON rl_ope_evaluations (algorithm, passed_all_gates, created_at DESC);

-- 8. C17 -> C04/C05/C02 Weekly JournalLearningBrief Feedback Directives
CREATE TABLE rl_feedback_directives (
    directive_id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    source_eval_id          UUID REFERENCES rl_ope_evaluations(eval_id),
    trading_week_end        DATE NOT NULL,
    target_component        TEXT NOT NULL CHECK (target_component IN ('C04_DISCOVERY', 'C05_ML', 'C02_SIM_CAL')),
    global_n_before         BIGINT NOT NULL CHECK (global_n_before >= 0),
    global_n_after          BIGINT NOT NULL CHECK (global_n_after >= global_n_before), -- Strictly monotonic!
    brief_json              JSONB NOT NULL, -- JournalLearningBrief payload
    applied_at              TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_rl_directives_week
    ON rl_feedback_directives (trading_week_end DESC, target_component);

-- Retention & Role Walls (m0023):
--   * High-churn telemetry (ws_lane_failover_events, resolved oms_execution_incident_log > 90d)
--     archives to C13 cold Parquet (`silver/pg_archive/`) keeping permanent PG < 120 MB/yr.
--   * tf_autofactory_role: SELECT/INSERT/UPDATE on rl_*; REVOKE ALL on oms_disaster_sl_links,
--     oms_otr_and_slippage_guards, oms_execution_incident_log.
--   * tf_paper_role: RLS mode = 'PAPER' on oms_disaster_sl_links; SELECT-only on rl_ope_evaluations.
--   * tf_tax_role: REVOKE ALL on all 8 m0023 tables.
```

### 2.4 Full PostgreSQL 17 DDL for `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs` (8 New Tables, `120` Total)
```sql
-- UP MIGRATION: m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs
-- 1. C10 2021-2026 Historical Rule Change Events (Budget 2026 STT 0.05%/0.15%, Lots, Expiry, CAS)
CREATE TABLE historical_rule_change_events (
    event_id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    exchange            TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'NFO', 'BFO', 'MCX', 'SEBI', 'CBDT')),
    rule_domain         TEXT NOT NULL CHECK (rule_domain IN (
                            'STT_CTT', 'LOT_SIZE', 'EXPIRY_DAY', 'FREEZE_QTY',
                            'CAS_LOCKOUT', 'MIS_MARGIN', 'STRIKE_STEP', 'OTR_RULE',
                            'EXCHANGE_TXN_FEE', 'STAMP_DUTY', 'SEBI_FEE'
                        )),
    symbol_or_scope     TEXT NOT NULL,
    circular_ref        TEXT NOT NULL,
    source_url          TEXT,
    raw_pdf_blake3_hex  CHAR(64),
    effective_from      TIMESTAMPTZ NOT NULL,
    effective_until     TIMESTAMPTZ,
    known_from          TIMESTAMPTZ NOT NULL DEFAULT now(),
    old_value_json      JSONB,
    new_value_json      JSONB NOT NULL,
    review_status       TEXT NOT NULL DEFAULT 'PENDING_HUMAN_REVIEW' CHECK (review_status IN (
                            'AUTO_DRAFT', 'PENDING_HUMAN_REVIEW', 'APPROVED_ACTIVE', 'REJECTED', 'SUPERSEDED'
                        )),
    approved_by_totp    BOOLEAN NOT NULL DEFAULT FALSE,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (effective_until IS NULL OR effective_until > effective_from),
    CHECK (review_status <> 'APPROVED_ACTIVE' OR approved_by_totp = TRUE)
);
CREATE UNIQUE INDEX uq_hist_rule_circular_scope
    ON historical_rule_change_events (exchange, rule_domain, symbol_or_scope, circular_ref, effective_from);
CREATE INDEX idx_hist_rule_effective
    ON historical_rule_change_events (exchange, rule_domain, effective_from DESC);
CREATE INDEX idx_hist_rule_pending_review
    ON historical_rule_change_events (review_status, created_at DESC)
    WHERE review_status IN ('AUTO_DRAFT', 'PENDING_HUMAN_REVIEW');

-- 2. C10 Autonomous Rule Updater Runs (4 New Circular Watchers: NSE/BSE/MCX/SEBI)
CREATE TABLE autonomous_rule_updater_runs (
    run_id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    watcher_source      TEXT NOT NULL CHECK (watcher_source IN (
                            'NSE_CIRCULAR_RSS', 'BSE_NOTICE_BOARD', 'MCX_CIRCULAR_FEED', 'SEBI_MARGIN_WATCHER'
                        )),
    trigger_kind        TEXT NOT NULL CHECK (trigger_kind IN ('SCHEDULED_0730', 'HOURLY_POLL', 'MANUAL_CHECK', 'BUDGET_WATCH')),
    http_status         SMALLINT,
    items_fetched       INTEGER NOT NULL DEFAULT 0 CHECK (items_fetched >= 0),
    new_drafts_created  INTEGER NOT NULL DEFAULT 0 CHECK (new_drafts_created >= 0),
    run_status          TEXT NOT NULL CHECK (run_status IN ('OK', 'DEGRADED_RETRY', 'FAILED', 'SCHEMA_DRIFT')),
    error_summary       TEXT,
    started_at          TIMESTAMPTZ NOT NULL,
    finished_at         TIMESTAMPTZ,
    CHECK (finished_at IS NULL OR finished_at >= started_at)
);
CREATE INDEX idx_rule_updater_runs_recent
    ON autonomous_rule_updater_runs (watcher_source, started_at DESC);

-- 3. C10/C03 Contiguous Intraday Trading Windows & CAS Lockout Schedule
CREATE TABLE contiguous_trading_windows (
    window_id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date            DATE NOT NULL,
    exchange                TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'NFO', 'BFO', 'MCX')),
    segment                 TEXT NOT NULL CHECK (segment IN ('EQ_MIS', 'FNO_MIS', 'COM_MIS')),
    open_ist                TIME NOT NULL,
    last_new_entry_ist      TIME NOT NULL,
    cas_lockout_start_ist   TIME,          -- Closing Auction Session lockout start (zero new entries)
    auto_flat_trigger_ist   TIME NOT NULL, -- Hard auto-flat: 15:05 EQ/FNO, 15:00 expiry ITM, 22:55 MCX
    broker_cutoff_ist       TIME NOT NULL,
    us_dst_active           BOOLEAN NOT NULL DEFAULT FALSE,
    is_special_session      BOOLEAN NOT NULL DEFAULT FALSE,
    rules_snapshot_hash     BYTEA NOT NULL CHECK (octet_length(rules_snapshot_hash) = 32),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (trading_date, exchange, segment),
    CHECK (open_ist < last_new_entry_ist),
    CHECK (last_new_entry_ist <= auto_flat_trigger_ist),
    CHECK (auto_flat_trigger_ist < broker_cutoff_ist)
);
CREATE INDEX idx_contig_windows_date
    ON contiguous_trading_windows (trading_date DESC, exchange, segment);

-- 4. C03/C16 08:45 IST Pre-Market Per-Broker Risk Plans (RACE-25)
CREATE TABLE premarket_broker_risk_plans (
    plan_id                     UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date                DATE NOT NULL,
    broker_id                   SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)), -- 1=Dhan F&O, 2=Zerodha EQ, 3=Fyers MCX
    broker_account_id           UUID NOT NULL,
    derived_at                  TIMESTAMPTZ NOT NULL,
    funds_fetch_status          TEXT NOT NULL CHECK (funds_fetch_status IN ('OK_FRESH', 'PARTIAL_FAILURE', 'STALE_FAIL_CLOSED')),
    cash_available_paise        BIGINT NOT NULL CHECK (cash_available_paise >= 0),
    collateral_effective_paise  BIGINT NOT NULL CHECK (collateral_effective_paise >= 0),
    free_margin_paise           BIGINT NOT NULL CHECK (free_margin_paise >= 0),
    daily_loss_budget_paise     BIGINT NOT NULL CHECK (daily_loss_budget_paise >= 0),
    max_order_risk_paise        BIGINT NOT NULL CHECK (max_order_risk_paise >= 0),
    max_concurrent_positions    SMALLINT NOT NULL CHECK (max_concurrent_positions BETWEEN 0 AND 20),
    opening_entries_allowed     BOOLEAN NOT NULL DEFAULT FALSE,
    block_reason                TEXT,
    plan_blake3_hex             CHAR(64) NOT NULL,
    UNIQUE (trading_date, broker_id, broker_account_id),
    CHECK (funds_fetch_status = 'OK_FRESH' OR opening_entries_allowed = FALSE),
    CHECK (daily_loss_budget_paise <= free_margin_paise OR free_margin_paise = 0)
);
CREATE INDEX idx_premarket_plan_date
    ON premarket_broker_risk_plans (trading_date DESC, broker_id);

-- 5. C16/C03 Top-20 Decreasing-Conviction Allocator Queue (RACE-26)
CREATE TABLE broker_conviction_rankings (
    ranking_id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date                DATE NOT NULL,
    cycle_seq                   BIGINT NOT NULL CHECK (cycle_seq >= 1),
    broker_id                   SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    rank_position               SMALLINT NOT NULL CHECK (rank_position BETWEEN 1 AND 20),
    strategy_id                 INTEGER NOT NULL,
    instrument_key              BIGINT NOT NULL,
    underlying                  TEXT NOT NULL,
    conviction_score_bps        INTEGER NOT NULL CHECK (conviction_score_bps BETWEEN 0 AND 10000),
    required_margin_paise       BIGINT NOT NULL CHECK (required_margin_paise > 0),
    allocated_margin_paise      BIGINT NOT NULL DEFAULT 0 CHECK (allocated_margin_paise >= 0),
    dispatch_status             TEXT NOT NULL CHECK (dispatch_status IN (
                                    'QUEUED', 'DISPATCHED', 'SKIPPED_INSUFFICIENT_MARGIN',
                                    'SKIPPED_RATE_LIMIT', 'SKIPPED_CAS_LOCKOUT', 'SKIPPED_RISK_CAP',
                                    'SKIPPED_SINGLE_SYMBOL_LOCK'
                                )),
    ranked_at_ns                BIGINT NOT NULL,
    UNIQUE (trading_date, cycle_seq, broker_id, rank_position)
);
CREATE INDEX idx_conviction_rank_active
    ON broker_conviction_rankings (trading_date DESC, broker_id, cycle_seq DESC, rank_position ASC);

-- 6. C03 Intraday MIS Short-Margin Audit Logs
CREATE TABLE short_margin_audit_logs (
    audit_id                    UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date                DATE NOT NULL,
    broker_id                   SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    instrument_key              BIGINT NOT NULL,
    strategy_id                 INTEGER NOT NULL,
    order_intent                TEXT NOT NULL CHECK (order_intent IN ('OPENING', 'SCALE_IN', 'RISK_REDUCING', 'EMERGENCY_FLATTEN')),
    short_qty                   BIGINT NOT NULL CHECK (short_qty > 0),
    span_margin_paise           BIGINT NOT NULL CHECK (span_margin_paise >= 0),
    exposure_margin_paise       BIGINT NOT NULL CHECK (exposure_margin_paise >= 0),
    mis_leverage_cap_bps        INTEGER NOT NULL CHECK (mis_leverage_cap_bps BETWEEN 10000 AND 50000),
    broker_free_margin_paise    BIGINT NOT NULL CHECK (broker_free_margin_paise >= 0),
    headroom_after_paise        BIGINT NOT NULL,
    verdict                     TEXT NOT NULL CHECK (verdict IN ('ALLOW', 'BLOCK_SHORT_MARGIN', 'BLOCK_CASH_RATIO_50_50')),
    ts_ns                       BIGINT NOT NULL
);
CREATE INDEX idx_short_margin_date_verdict
    ON short_margin_audit_logs (trading_date DESC, broker_id, verdict);
CREATE INDEX idx_short_margin_ts_brin
    ON short_margin_audit_logs USING brin (ts_ns) WITH (pages_per_range = 32, autosummarize = on);

-- 7. C01/C02 Unified Broker Rate-Limit Simulation Profiles
CREATE TABLE rate_limit_simulation_profiles (
    profile_id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    broker_id                   SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    profile_name                TEXT NOT NULL,
    orders_per_sec_cap          NUMERIC(5,2) NOT NULL CHECK (orders_per_sec_cap > 0),
    data_req_per_sec_cap        NUMERIC(5,2) NOT NULL CHECK (data_req_per_sec_cap > 0),
    burst_bucket_capacity       SMALLINT NOT NULL CHECK (burst_bucket_capacity >= 1),
    emergency_reserve_pct       SMALLINT NOT NULL CHECK (emergency_reserve_pct BETWEEN 20 AND 50),
    strike_cooldown_secs        INTEGER NOT NULL DEFAULT 60 CHECK (strike_cooldown_secs >= 10),
    active                      BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (broker_id, profile_name)
);

-- 8. C01/C02 Live Rate-Limit Token-Bucket & 3-Strike Audit Snapshots
CREATE TABLE rate_limit_audit_snapshots (
    snapshot_id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date                DATE NOT NULL,
    broker_id                   SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    profile_id                  UUID REFERENCES rate_limit_simulation_profiles(profile_id),
    tokens_remaining            SMALLINT NOT NULL CHECK (tokens_remaining >= 0),
    http_429_count_1m           SMALLINT NOT NULL DEFAULT 0 CHECK (http_429_count_1m >= 0),
    fyers_strike_count          SMALLINT NOT NULL DEFAULT 0 CHECK (fyers_strike_count BETWEEN 0 AND 3),
    throttled_dispatches        INTEGER NOT NULL DEFAULT 0 CHECK (throttled_dispatches >= 0),
    backpressure_state          TEXT NOT NULL CHECK (backpressure_state IN ('GREEN', 'AMBER_THROTTLE', 'RED_COOLDOWN_LOCK')),
    ts_ns                       BIGINT NOT NULL
);
CREATE INDEX idx_rl_audit_date_broker
    ON rate_limit_audit_snapshots (trading_date DESC, broker_id, ts_ns DESC);
CREATE INDEX idx_rl_audit_ts_brin
    ON rate_limit_audit_snapshots USING brin (ts_ns) WITH (pages_per_range = 32, autosummarize = on);

-- RBAC Grants & Role Isolation (m0024 — extends matrix to all 120 tables)
GRANT SELECT, INSERT, UPDATE ON historical_rule_change_events, autonomous_rule_updater_runs,
    contiguous_trading_windows, premarket_broker_risk_plans, broker_conviction_rankings,
    short_margin_audit_logs, rate_limit_simulation_profiles, rate_limit_audit_snapshots
    TO tf_live_role;
GRANT SELECT ON historical_rule_change_events, autonomous_rule_updater_runs,
    contiguous_trading_windows, rate_limit_simulation_profiles
    TO tf_paper_role, tf_autofactory_role;
GRANT SELECT, INSERT, UPDATE ON broker_conviction_rankings, short_margin_audit_logs,
    rate_limit_audit_snapshots TO tf_paper_role;
REVOKE ALL ON premarket_broker_risk_plans, short_margin_audit_logs,
    rate_limit_audit_snapshots FROM tf_autofactory_role;
GRANT SELECT ON historical_rule_change_events, contiguous_trading_windows TO tf_tax_role;
REVOKE ALL ON autonomous_rule_updater_runs, premarket_broker_risk_plans,
    broker_conviction_rankings, short_margin_audit_logs,
    rate_limit_simulation_profiles, rate_limit_audit_snapshots FROM tf_tax_role;

-- DOWN MIGRATION (Deterministic Reversible Rollback):
-- REVOKE ALL ON rate_limit_audit_snapshots, rate_limit_simulation_profiles, short_margin_audit_logs,
--     broker_conviction_rankings, premarket_broker_risk_plans, contiguous_trading_windows,
--     autonomous_rule_updater_runs, historical_rule_change_events
--     FROM tf_live_role, tf_paper_role, tf_autofactory_role, tf_tax_role;
-- DROP TABLE IF EXISTS rate_limit_audit_snapshots, rate_limit_simulation_profiles,
--     short_margin_audit_logs, broker_conviction_rankings, premarket_broker_risk_plans,
--     contiguous_trading_windows, autonomous_rule_updater_runs, historical_rule_change_events;
```

### 2.5 `make check-migrations` Compliance Contract
`rust-app-scaffold v1.2.3`'s `make check-migrations` gate inspects every `m0007..m0024` file in CI before merging:
- **Zero Destructive DDL in `up()`:** No `DROP TABLE`, `DROP COLUMN`, `ALTER COLUMN ... TYPE` causing full-table rewrites, or `TRUNCATE` in forward migrations. Schema changes after initial launch follow the **Expand-and-Contract** pattern (add nullable column -> backfill via C11 Lane 2 job -> add `NOT VALID` constraint -> `VALIDATE CONSTRAINT` without `ACCESS EXCLUSIVE` write locks).
- **Lock-Safe Index Builds:** Production post-v1 index additions use SeaORM raw `CREATE INDEX CONCURRENTLY` outside transactions (`transaction = false` per SeaORM 2.0 migration metadata).
- **Idempotent Seed Data:** Seeded static rows (`kill_switch_state` `'global:all'`, `autofactory_config` `singleton_id = 1`, `bitemporal_fee_schedules`, `bitemporal_tax_rules`) use `ON CONFLICT DO NOTHING` so repeated runs remain safe.
- **Deterministic Rollback Proof:** CI runs `migrator up -> migrator down (to m0006) -> migrator up` against ephemeral PostgreSQL 17 on every PR.

---

## 3. Core Entity-Relationship Diagrams (`erDiagram`)

### 3.1 Domain A — Market Rules, Brokers, Lakehouse & Jobs (`C01`, `C10`, `C13`, `C11`, `C12`)
```mermaid
erDiagram
  market_holidays ||--o{ market_session_slots : "defines slots"
  market_holidays {
    uuid holiday_id PK
    text exchange
    date trading_date
    tstzrange known_range
  }
  market_session_slots {
    uuid slot_id PK
    uuid holiday_id FK
    time open_ist
    time close_ist
  }
  bitemporal_contract_rules {
    uuid rule_id PK
    text underlying
    text rule_kind
    tstzrange valid_range
    tstzrange known_range
  }
  bitemporal_fee_schedules {
    uuid fee_id PK
    text fee_kind
    bigint rate_1e8
    tstzrange valid_range
  }
  bitemporal_tax_rules {
    uuid tax_rule_id PK
    text tax_rule_kind
    bigint value_i64
    tstzrange valid_range
  }
  broker_accounts ||--o{ reconciliation_diffs : "reconciles"
  broker_accounts ||--o{ broker_health_events : "telemetry"
  instrument_master ||--o{ broker_token_map : "daily token"
  instrument_master ||--o{ reconciliation_diffs : "contract"
  broker_accounts {
    uuid broker_account_id PK
    smallint broker_id
    text vault_secret_path
  }
  instrument_master {
    bigint instrument_key PK
    text canonical_id UK
    bigint strike_1e4
    text isin
  }
  broker_token_map {
    smallint broker_id PK
    date trading_date PK
    text broker_token PK
    bigint instrument_key FK
  }
  reconciliation_diffs {
    bigserial diff_id PK
    uuid broker_account_id FK
    bigint instrument_key FK
    text diff_kind
  }
  broker_health_events {
    bigserial event_id PK
    uuid broker_account_id FK
    real health_score
  }
  lakehouse_snapshots ||--|{ lakehouse_snapshot_files : "Merkle leaves"
  lakehouse_partitions ||--o{ lakehouse_snapshot_files : "included in"
  lakehouse_partitions ||--o{ offsite_restore_drills : "verified by"
  lakehouse_partitions {
    uuid partition_id PK
    text layer
    text relative_path UK
    char file_blake3_hex
  }
  lakehouse_snapshots {
    bytea dataset_snapshot_hash PK
    bytea rules_snapshot_hash
    real coverage_pct
    bigint pit_leak_count
  }
  lakehouse_snapshot_files {
    bytea dataset_snapshot_hash PK
    integer leaf_order PK
    uuid partition_id FK
  }
  offsite_restore_drills {
    bigserial drill_id PK
    uuid partition_id FK
    boolean passed
  }
  job_dag_runs ||--o{ jobs : "orchestrates"
  job_dag_runs ||--o{ job_dag_edges : "wires edges"
  jobs ||--o{ job_dag_edges : "parent or child"
  jobs ||--o| job_dlq : "quarantines"
  job_dag_runs {
    uuid dag_run_id PK
    text dag_name
    text state
  }
  jobs {
    uuid job_id PK
    uuid dag_run_id FK
    smallint lane
    text idempotency_key UK
    bigint lease_token
  }
  job_dag_edges {
    uuid dag_run_id PK
    uuid parent_job_id PK
    uuid child_job_id PK
    text failure_policy
  }
  job_dlq {
    uuid dlq_id PK
    uuid job_id FK
    uuid replayed_job_id FK
    boolean poison_pill
  }
```

### 3.2 Domain B — Execution, RMS, Constraints, Governance & Kill Switch (`C02`, `C03`, `C09`, `C16`, `C18`, `C19`)
```mermaid
erDiagram
  oms_baskets ||--o{ oms_orders : "groups legs"
  oms_orders ||--o{ oms_fills : "executes"
  oms_fills ||--o| oms_fills : "virtual counterparty"
  oms_baskets {
    uuid basket_id PK
    text mode
    text kind
  }
  oms_orders {
    uuid order_id PK
    date created_month PK
    uuid parent_basket_id FK
    char client_order_id
    char broker_tag
    text order_intent
    bytea cert_hash
  }
  oms_fills {
    uuid fill_id PK
    date fill_month PK
    uuid order_id FK
    uuid counterparty_fill FK
    boolean is_virtual_netting
    bigint fill_price_1e4
  }
  oms_virtual_positions {
    text mode PK
    smallint broker_account_id PK
    integer strategy_id PK
    bigint instrument_key PK
    bigint net_qty
  }
  user_policies ||--o{ policy_change_log : "audits"
  user_policies {
    integer version PK
    text status
    jsonb policy_json
  }
  policy_change_log {
    uuid change_id PK
    integer old_version FK
    integer new_version FK
    boolean is_loosening
  }
  policy_runtime_state {
    date trading_date PK
    text scope_type PK
    text scope_id PK
    bigint realized_loss_paise
  }
  rms_span_files {
    uuid span_file_id PK
    text exchange
    date effective_date
  }
  rms_broker_margin_snapshots {
    bigserial snapshot_id PK
    smallint broker_account_id
    bigint cash_avail_paise
    bigint used_margin_paise
  }
  promotion_dossiers ||--o{ promotion_certificates : "authorizes"
  promotion_certificates ||--o| cert_revocations : "revoked by"
  strategy_broker_deployments ||--o{ promotion_dossiers : "tracks cell"
  strategy_broker_deployments {
    uuid strategy_id PK
    uuid broker_account_id PK
    text stage
    bytea active_cert_hash
  }
  promotion_dossiers {
    uuid dossier_id PK
    uuid strategy_id
    text target_stage
    bytea dataset_snapshot_hash
  }
  promotion_certificates {
    uuid cert_id PK
    uuid dossier_id FK
    bytea canonical_payload
    bytea ed25519_sig
  }
  cert_revocations {
    uuid cert_id PK
    text reason_code
    timestamptz revoked_at
  }
  kill_switch_state {
    text scope_key PK
    smallint mode
    bigint latch_epoch
  }
  kill_switch_events {
    uuid event_id PK
    text scope_key
    text action
  }
  kill_rearm_challenges {
    uuid challenge_id PK
    bytea recon_snapshot_hash
    timestamptz expires_at
  }
  kernel_wal_segments {
    uuid segment_id PK
    text mode
    smallint shard_id
    bigint start_seq
  }
```

### 3.3 Domain C — Discovery, ML, Regime, Ledger, Registry, AutoFactory & Indian ITR Tax (`C04`–`C08`, `C14`, `C17`, `C21`)
```mermaid
erDiagram
  strategy_catalog ||--o{ gauntlet_reports : "evaluated by"
  strategy_catalog ||--o{ ml_models : "conditioned on"
  ml_models ||--o{ ml_drift_metrics : "monitored by"
  ml_models ||--o{ ml_shadow_comparisons : "compared against"
  strategy_catalog {
    uuid strategy_id PK
    bytea canonical_ast_hash
    text strategy_family
  }
  gauntlet_reports {
    uuid report_id PK
    uuid strategy_id FK
    real dsr
    real pbo
    bigint global_n_used
  }
  ml_models {
    bytea ml_model_hash PK
    uuid strategy_id FK
    text model_family
    text role
  }
  ml_drift_metrics {
    timestamptz ts PK
    bytea ml_model_hash PK
    real psi_score
  }
  ml_shadow_comparisons {
    uuid comparison_id PK
    bytea champion_hash FK
    bytea challenger_hash FK
  }
  position_mgmt_specs ||--o{ managed_positions : "governs"
  managed_positions ||--o{ position_adjustment_events : "tranches"
  position_mgmt_specs {
    bytea spec_hash PK
    text pyramid_mode
  }
  managed_positions {
    uuid position_id PK
    bytea spec_hash FK
    bigint locked_risk_paise
  }
  position_adjustment_events {
    uuid event_id PK
    uuid position_id FK
    text event_kind
    bigint delta_pnl_paise
  }
  decision_ledger ||--o{ trade_actions : "fills"
  decision_ledger ||--o{ post_exit_outcomes : "+5m..Expiry"
  decision_ledger {
    uuid decision_id PK
    date signal_month PK
    text mode
    vector setup_embedding
    bigint net_pnl_paise
  }
  trade_actions {
    uuid action_id PK
    date action_month PK
    uuid decision_id FK
    boolean is_virtual_netting
    bigint statutory_fee_paise
  }
  post_exit_outcomes {
    uuid decision_id PK
    text horizon PK
    bigint exit_regret_paise
  }
  autofactory_campaigns ||--o{ autofactory_funnel_events : "funnel"
  autofactory_campaigns {
    uuid campaign_id PK
    text state
    smallint current_stage
    bytea dataset_snapshot_hash
  }
  autofactory_funnel_events {
    bigserial event_id PK
    uuid campaign_id FK
    smallint stage
  }
  registry_global_counters {
    text universe_key PK
    text dataset_family PK
    bigint cumulative_unique_trials_n
  }
  registry_trials {
    uuid trial_id PK
    bytea composite_fp_hash UK
    text verdict
  }
  tax_entities ||--o{ tax_trade_fills : "LIVE fills"
  tax_entities ||--o{ tax_fifo_lots : "ISIN lots"
  tax_entities ||--o{ tax_matched_disposals : "CG match"
  tax_entities ||--o{ tax_business_pnl : "BP PnL"
  tax_entities ||--o{ tax_fy_snapshots : "FY lock"
  tax_trade_fills ||--o{ tax_fifo_lots : "buy lot"
  tax_trade_fills ||--o{ tax_matched_disposals : "sell fill"
  tax_fifo_lots ||--o{ tax_matched_disposals : "FIFO consume"
  tax_entities {
    uuid pan_entity_id PK
    text entity_type
    text default_tax_regime
  }
  tax_trade_fills {
    uuid tax_fill_id PK
    uuid pan_entity_id FK
    text mode
    boolean is_virtual_netting
    text isin
  }
  tax_fifo_lots {
    uuid lot_id PK
    uuid pan_entity_id FK
    uuid origin_fill_id FK
    bigint remaining_qty
  }
  tax_matched_disposals {
    uuid disposal_id PK
    uuid sell_fill_id FK
    uuid buy_lot_id FK
    text gain_class
    bigint gain_paise
  }
  tax_business_pnl {
    uuid bp_row_id PK
    uuid pan_entity_id FK
    text business_head
    bigint net_pnl_paise
  }
  tax_fy_snapshots {
    uuid snapshot_id PK
    uuid pan_entity_id FK
    text fy_label
    char export_manifest_sha256
  }
```

### 3.4 Domain D — Autonomous Screener & Single-Host Runtime (`C22`, `m0021`)
```mermaid
erDiagram
  screener_runs ||--o{ screener_scores : "ranks contracts"
  screener_runs ||--o{ active_universe_members : "publishes active set"
  screener_tier_budgets ||--o{ host_runtime_profiles : "bounds host"
  host_runtime_profiles ||--o| host_session_locks : "holds fenced lock"
  screener_runs {
    uuid run_id PK
    date as_of_date
    text run_kind
    text status
    timestamptz created_at
  }
  screener_scores {
    uuid run_id PK
    text exchange PK
    text underlying PK
    integer total_score_bps
    text assigned_tier
  }
  screener_tier_budgets {
    text budget_tier_code PK
    smallint tier_a_max_underlyings
    smallint tier_b_max_underlyings
    integer daily_silver_cap_mb
    smallint local_bronze_days
    smallint pg_cold_offload_days
    integer max_total_disk_gb
  }
  active_universe_members {
    text exchange PK
    text underlying PK
    text tier
    uuid last_run_id FK
    text pinned_reason
  }
  host_runtime_profiles {
    text host_fingerprint_hash PK
    text budget_tier_code FK
    integer docker_mem_cap_mb
    integer active_disk_cap_gb
    smallint c14_memo_cap_gib
    boolean has_metal_gpu
    boolean ollama_enabled
    boolean is_battery_powered
    boolean is_fanless_laptop
    smallint thermal_duty_pct
    timestamptz last_seen_at
  }
  host_session_locks {
    smallint lock_id PK
    text host_fingerprint_hash FK
    bigint lock_epoch
    text lock_state
    timestamptz heartbeat_at
    timestamptz expires_at
  }
```

### 3.5 Domain E — Data Analytics, Readiness Gates & C08 Journal Rollups (`C08`, `C23`, `m0022`)
```mermaid
erDiagram
  rl_learning_snapshots ||--o{ rl_learning_snapshots : "parent lineage"
  journal_period_rollups {
    text calendar_mode PK
    text period_type PK
    date period_start_date PK
    text mode PK
    text group_by_dim PK
    bigint net_pnl_paise
  }
  trade_timing_counterfactuals {
    uuid decision_id PK
    uuid strategy_id
    date closed_date
    text efficiency_quadrant
    bigint waterfall_check_delta_paise
  }
  rl_learning_snapshots {
    uuid snapshot_id PK
    uuid parent_snapshot_id FK
    text entity_kind
    text entity_id
    integer generation_num
  }
  data_coverage_daily {
    date trade_date PK
    text exchange PK
    text segment PK
    text underlying PK
    integer coverage_bps
    integer live_real_bps
    bytea rules_snapshot_hash
  }
  data_coverage_gaps {
    uuid gap_id PK
    date trade_date
    text exchange
    text underlying
    text gap_kind
    text severity
    text backfill_status
  }
  option_chain_health_daily {
    date trade_date PK
    text exchange PK
    text underlying PK
    date expiry_date PK
    integer completeness_bps
    text health_status
  }
  pipeline_readiness_gates {
    uuid eval_id PK
    text run_kind
    text stage
    text status
    integer open_p0_gaps
    integer float16_sat_clips
  }
  feed_quality_anomalies_daily {
    date trade_date PK
    text exchange PK
    text underlying PK
    integer max_broker_diff_bps
    integer float16_inf_count
    integer float16_nan_count
    integer float16_sat_clips
  }
```

---

## 4. Indexing, Partitioning, Constraints & SQL Role Isolation

### 4.1 Specialized Index Architecture
TrueFill avoids indiscriminate B-tree bloat on append-heavy trading logs by pairing exact index access methods with real query patterns:

| Index Class | Tables & Columns | PostgreSQL Definition / Parameters | Target Query & SLA |
|---|---|---|---|
| **Bi-Temporal GiST (`btree_gist`)** | `market_holidays`, `broker_session_windows`, `bitemporal_contract_rules`, `bitemporal_fee_schedules`, `bitemporal_tax_rules`, `symbol_lineage` | `EXCLUDE USING gist (... WITH =, valid_range WITH &&, known_range WITH &&)` on half-open `[)` `TSTZRANGE` | Physically prevents overlapping rules (`SQLSTATE 23P01`) and serves `as_of(eff, know)` snapshot builds in `< 15 ms`. |
| **`pgvector` HNSW** | `decision_ledger (setup_embedding)` | `USING hnsw (setup_embedding vector_cosine_ops) WITH (m = 16, ef_construction = 64)`; runtime `SET LOCAL hnsw.ef_search = 64` | Top-20 cosine-similar historical setups for [C08](../components/C08_decision_ledger_post_exit_rl.md) replay in `< 50 ms` across 500k+ decisions. |
| **Monotonic `BRIN`** | `oms_orders (created_ts_ns)`, `oms_fills (fill_ts_ns)`, `rms_broker_margin_snapshots (ts_ns)`, `rms_risk_events (ts_ns)`, `regime_history (ts_ns)`, `broker_health_events (recorded_at)`, `decision_ledger (signal_ts_ns)`, `trade_actions (ts_ns)` | `USING brin (ts_ns) WITH (pages_per_range = 32, autosummarize = on)` | Time-window range scans over multi-year append-only logs at `< 0.5%` the RAM/disk cost of B-trees. |
| **Hot Partial Indexes** | `jobs`, `oms_orders`, `notifications`, `notification_nonces`, `registry_trials`, `registry_memo_cache`, `tax_fifo_lots`, `lakehouse_partitions` | `WHERE state IN ('QUEUED','RETRYING')`; `WHERE state IN ('SUBMITTED','AMBIGUOUS','ACKED','PARTIALLY_FILLED')`; `WHERE remaining_qty > 0`; `WHERE severity = 0 AND state = 'ESCALATING'` | Keeps active working-set indexes under `4 MiB` so `SKIP LOCKED` claims, open-order lookups, and open FIFO lot scans stay `100%` RAM-resident. |
| **Singleton & Uniqueness Guards** | `user_policies`, `ml_models`, `decision_ledger`, `oms_orders` | `uq_user_policies_single_active ON ((1)) WHERE status = 'ACTIVE'`; `idx_one_champion_per_strat_family WHERE role = 'CHAMPION'`; `idx_oms_orders_broker_uid WHERE broker_order_id IS NOT NULL` | Eliminates split-brain active policies, dual ML champions, and duplicate broker order IDs atomically. |

### 4.2 Monthly Declarative Partitioning Architecture
Four highest-growth operational tables use PostgreSQL 17 declarative `PARTITION BY RANGE` keyed by calendar month (`YYYY-MM-01` UTC/IST boundary column) so multi-year data never degrades `VACUUM` or index locality:

| Partitioned Table | Partition Key | Partition Naming & Horizon | Composite Key & FK Contract | Cold Detach / Archive Rule |
|---|---|---|---|---|
| `oms_orders` | `created_month DATE NOT NULL` (`date_trunc('month', ...)::DATE`) | `oms_orders_y2026m12` (pre-created `T+3` months ahead) | `PRIMARY KEY (order_id, created_month)`; unique indexes include `created_month`. | Partitions `> 24 months` exported to C13 Parquet (`silver/pg_archive/`) before optional `DETACH PARTITION`. |
| `oms_fills` | `fill_month DATE NOT NULL` | `oms_fills_y2026m12` | `PRIMARY KEY (fill_id, fill_month)`; `FOREIGN KEY (order_id, order_month) REFERENCES oms_orders(order_id, created_month)`; `UNIQUE (mode, broker_account_id, broker_fill_id, fill_month)`. | Retained hot `>= 36 months` for contract-note & tax cross-checks; never dropped while FY unlocked. |
| `decision_ledger` | `signal_month DATE NOT NULL` | `decision_ledger_y2026m12` | `PRIMARY KEY (decision_id, signal_month)`; local per-partition HNSW index (`m = 16, ef_construction = 64`) keeps graph build fast and bounds memory. | Retained hot `>= 36 months`; RL tensors simultaneously archived in C13 Gold `rl_trajectories/`. |
| `trade_actions` | `action_month DATE NOT NULL` | `trade_actions_y2026m12` | `PRIMARY KEY (action_id, action_month)`; `FOREIGN KEY (decision_id, decision_month) REFERENCES decision_ledger(decision_id, signal_month)`. | Mirrors `decision_ledger` lifecycle 1:1. |

- **Automated Partition Maintenance (C11 Lane 2 Monthly Job):** Migrations `m0011` and `m0016` pre-create the **current + next 2 monthly partitions** (`T`, `T+1`, `T+2`) on bootstrap. Thereafter, the Lane 2 monthly job runs on the 1st of every month at `03:00 IST` (`FIXED_IST(03:00)`) to verify and `CREATE TABLE IF NOT EXISTS ... PARTITION OF ... FOR VALUES FROM (...) TO (...)` up through `T+3`. If `T+1` is missing within 7 days of month-end, C12 fires a `P1` alert. A `DEFAULT` safety partition is deliberately attached only as an emergency overflow catch-net that triggers a `P0` alert if any row lands in it.
- **Partitioned Table Export & Overflow `DEFAULT` Migration Rules (`rust-app-scaffold v1.2.3` S5):**
  1. **Logical Export (`\COPY`):** PostgreSQL rejects direct `\COPY public.<table> TO ...` on declarative partitioned parents. Every export, audit dump, and drill script MUST use the query form:
     ```sql
     \COPY (SELECT * FROM public.<table>) TO '/path/export.csv' WITH CSV HEADER
     ```
  2. **Draining Overflow `DEFAULT` Partition Rows:** Whenever a row lands in `<parent>_default`, drain it into a newly created monthly child partition inside a single transaction using a staging temp table (`LIKE parent` + CTE `DELETE ... RETURNING *`):
     ```sql
     BEGIN;
     CREATE TEMP TABLE _t (LIKE oms_orders) ON COMMIT DROP;
     WITH moved AS (
       DELETE FROM oms_orders_default
       WHERE created_month >= '2026-12-01' AND created_month < '2027-01-01'
       RETURNING *
     )
     INSERT INTO _t SELECT * FROM moved;
     CREATE TABLE IF NOT EXISTS oms_orders_y2026m12 PARTITION OF oms_orders
       FOR VALUES FROM ('2026-12-01') TO ('2027-01-01');
     INSERT INTO oms_orders SELECT * FROM _t;
     COMMIT;
     ```
     **Forbidden Pattern:** Never write `CREATE TEMP TABLE _t AS DELETE FROM ... RETURNING *` (PostgreSQL rejects DDL `CREATE TABLE AS` wrapping a data-modifying `DELETE`).

### 4.3 Hard Domain Triggers & Check Constraints
1. **C14 Anti-Reset Monotonic Counter Trigger (`m0017`):** `trg_prevent_counter_decrement` executes `BEFORE UPDATE OR DELETE ON registry_global_counters` and raises an exception on any `DELETE` or any `UPDATE` where `NEW.cumulative_unique_trials_n < OLD.cumulative_unique_trials_n`, preserving Deflated Sharpe Ratio honesty permanently.
2. **C08 Zero-Paise Attribution Waterfall Check (`m0016`):** `chk_waterfall_exact_zero` enforces `base_signal_paise + regime_routing_paise + ml_entry_exit_paise + position_mgmt_paise - l5_slippage_paise - statutory_charges_paise = net_pnl_paise` on every closed trade row.
3. **C21 Tax Purity Guards (`m0019`):** `tax_trade_fills` enforces three simultaneous hard checks:
   - `CONSTRAINT chk_tax_fills_live_only CHECK (mode = 'LIVE')`
   - `CONSTRAINT chk_tax_fills_no_virtual_netting CHECK (is_virtual_netting = FALSE)`
   - `CHECK (broker_id IN (1, 2, 3))` (`Dhan=1`, `Zerodha=2`, `Fyers=3`; physically rejecting `Sim = 255`)
   - Plus `CHECK (segment <> 'EQ_DELIVERY' OR (isin IS NOT NULL AND isin ~ '^IN[A-Z0-9]{10}$'))`.
4. **C18 Certificate Binary Length Checks (`m0018`):** `promotion_certificates` enforces `CHECK (octet_length(canonical_payload) = 283)` and `CHECK (octet_length(ed25519_sig) = 64)`.

### 4.4 Four-Role PostgreSQL Isolation Matrix (`m0020`, extended by `m0021` & `m0022`)
Each runtime service connects via its dedicated `deadpool` / `sqlx` credentials fetched from OpenBao — never as the `postgres` superuser (reserved exclusively for the one-shot `migrator` container):

| PostgreSQL Role | Assigned Service(s) | Granted Table Privileges | Explicit Hard `REVOKE` Walls |
|---|---|---|---|
| `tf_live_role` | `trading-engine` (`LIVE`), `market-ingestor`, `api-gateway` (live paths), `event-worker` (C23/C08 rollups), `bins/tf-watchdog` (`tf-watchdog`) | `SELECT/INSERT/UPDATE` on C01, C02, C03, C06, C07, C08 (incl. `m0022` `journal_period_rollups`, `trade_timing_counterfactuals`, `rl_learning_snapshots`), C09, C12, C16, C18, C19, C22, C23 (`m0022` 5 analytics tables), UI; `SELECT` on C10, C13, C04, C05. | `REVOKE DELETE` on `decision_ledger`, `oms_fills`, `kill_switch_events`, `promotion_certificates`, `tax_*`; `REVOKE UPDATE/DELETE` on `registry_global_counters`. |
| `tf_paper_role` | `trading-engine` (`PAPER`) | `SELECT/INSERT/UPDATE` on C02/C08/C09/C03 filtered to `mode = 'PAPER'` via Row-Level Security (RLS) policy `mode = 'PAPER'`; `SELECT` on C01, C04–C07, C10, C13, C16, C19, C22, and C23 (`m0022` read-only gate checks). | `REVOKE ALL` on `promotion_certificates`, `cert_revocations`, `tax_*`, `broker_accounts` (secret path column restricted via view); `REVOKE INSERT/UPDATE/DELETE` on C23 analytics tables; RLS blocks any `mode = 'LIVE'` write. |
| `tf_autofactory_role` | `research-worker` ([C17 AutoFactory](../components/C17_autonomous_alpha_loop.md), C04, C14), `ml-service` (C05, C06) | `SELECT/INSERT/UPDATE` on C04, C05, C06, C07 (`specs`), C14, C15, C17; `SELECT` on C08, C10, C13, C16, C18 (`strategy_broker_deployments`), C22, and C23 (`m0022` read-only gate checks); `SELECT, INSERT` ONLY on `promotion_dossiers` (with `CHECK (status = 'OPEN')`). | **`REVOKE ALL ON promotion_certificates, cert_revocations, oms_orders, oms_fills, oms_baskets, kill_switch_state, kill_rearm_challenges, tax_trade_fills, tax_fy_snapshots FROM tf_autofactory_role;`** + `REVOKE INSERT, UPDATE, DELETE` on all 5 C23 analytics tables (`m0022`). |
| `tf_tax_role` | `event-worker` ([C21 ITR Tax](../components/C21_indian_itr_tax_accounting.md) Lane 2 jobs) | `SELECT/INSERT/UPDATE` on all 8 `tax_*` tables; `SELECT` ONLY on `oms_fills` (read-only audit view filtered `mode = 'LIVE' AND is_virtual_netting = FALSE`), `C10` (`bitemporal_tax_rules`, `corporate_actions`, `grandfathered_fmv_20180131`, `symbol_lineage`), and `instrument_master`. | `REVOKE ALL` on `oms_orders`, `promotion_certificates`, `kill_switch_state`, `user_policies`, `autofactory_*`, and all 5 C23 analytics tables (`m0022`); `REVOKE DELETE` on `tax_fy_snapshots` (immutable once locked). |

#### Concrete SQL Isolation & `pg_duckdb` Federation Contract (`m0020`)
```sql
-- 1. Triple-Wall SQL Role Enforcement (C17 AutoFactory & C21 Tax Purity)
REVOKE ALL ON promotion_certificates, cert_revocations, oms_orders, oms_fills,
              oms_baskets, kill_switch_state, kill_rearm_challenges,
              tax_trade_fills, tax_fy_snapshots FROM tf_autofactory_role;
GRANT SELECT, INSERT ON promotion_dossiers TO tf_autofactory_role;
ALTER TABLE oms_orders ENABLE ROW LEVEL SECURITY;
CREATE POLICY paper_role_only ON oms_orders FOR ALL TO tf_paper_role
    USING (mode = 'PAPER') WITH CHECK (mode = 'PAPER');

-- 2. Read-Only pg_duckdb Analytical Federation (Ad-Hoc Parquet + PG Joins, Off-Hot-Path Only)
-- Executed strictly on research/operator sessions (statement_timeout = '15s', never on trading-engine):
SET duckdb.force_execution = true;
SELECT d.strategy_id, count(*) AS trades, sum(d.net_pnl_paise) AS net_paise
FROM decision_ledger d
JOIN read_parquet('/var/lib/truefill/lakehouse/gold/regime_vectors/underlying=NIFTY/year=2026/*.parquet') r
  ON r.ts_ns = d.signal_ts_ns
WHERE d.mode = 'LIVE' AND d.taken = true
GROUP BY d.strategy_id;
```

---

## 5. Storage, `autovacuum`, Valkey Memory & 5-Year Backup Sizing

### 5.1 Single-User 5-Year Indian F&O Storage Sizing Budget (`~15 GB/yr` Live / `~29 GB` 5-Yr Bootstrap, `<= 45 GB` Ceiling)
Assuming an active solo operator trading NSE/NFO/BSE/BFO/MCX (`250` trading days/year, `1_250` days over 5 years) bounded by **20 Zerodha EQ MIS + 4 Dhan Index Chains + 16 Dhan Stock F&O + 12 Fyers MCX** (`~42–60 MB/trading day`) on a `256 GB` SSD (`<= 45 GB` hard ceiling for 5-yr live + cold bootstrap):

| Storage Engine / Tier | Daily / Unit Growth | 1-Year Live | 5-Year Bootstrap (`2021–2026`) | Dominant Contributors & Compression |
|---|---|---|---|---|
| **PostgreSQL 17 (`truefill-db`)** | `~10–25 MiB/day` active | **`< 2.5 GB` active** + **`< 120 MB/yr` permanent PG metadata** + **`< 25 MB` 5-yr rules corpus** | `< 2.5 GB` online (`< 600 MB` permanent 5-yr meta) | `C21` tax (`< 50 MB/yr`), `C08` rollups, `C23` analytics, `m0023` summaries, `m0024` rules/risk/Top-20 (`< 25 MB` 5-yr corpus). Non-tax high-churn rows offload to cold Parquet at `90d`. |
| **Valkey 8.1 (`truefill-redis`)** | Bounded steady-state | `~450 MiB` active | Auto-capped inside `Docker RAM = clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)` | `tf:l5:latest:*`, `tf:c14:fp:*` LRU, `tf:c18/c19` safety keys (`< 5 MiB`), `tf:c22:*`, `tf:c23:*`, `tf:host:*`. |
| **Live Lakehouse (`CompactL5Codec` v2)** | `~42–60 MB/trading day` | **`~15.0 GB/yr`** (`3.2` Zerodha EQ + `7.0` Dhan Index + `2.4` Dhan Stock F&O + `2.4` Fyers MCX) | **`~15.0 GB`** (current yr live) | Lossless `DeltaTickDedup`, `>90d` `ATM ± 6` outer-wing aging, `>180d` `ZSTD(19)` + `DELTA_BINARY_PACKED`. |
| **Cold 4-Yr Historical (`2021–2024`)** | `~3.5 GB/yr × 4` | On-the-fly Black-76 L5 synthesis | **`~14.0 GB`** | Zero permanent Gold features (`0 GB`); compact parametric gap descriptors in `synth_gap_descriptors`. |
| **Total 5-Yr Local SSD Budget** | **`<= 45 GB` ceiling** | **`~15.0 GB/yr` live** | **`~29.0 GB` total** (`15.0` live + `14.0` cold) | Fits comfortably inside `<= 45 GB` ceiling on `256 GB` SSD (`16 GB` safety headroom below cap!). |

### 5.2 PostgreSQL 17 Tuning & `autovacuum` Profile
PostgreSQL 17 runs inside `truefill-db` with explicit configuration tuned for mixed low-latency OLTP (`jobs`, `oms_orders`, `kill_switch_state`) and periodic analytical reads (`pgvector`, `pg_duckdb`):
- **Core Memory & WAL:** `shared_buffers = 4GB`, `effective_cache_size = 12GB`, `work_mem = 32MB`, `maintenance_work_mem = 1GB` (speeds HNSW index maintenance), `wal_level = replica`, `synchronous_commit = on` (never disabled for OMS/kill/tax writes), `max_wal_size = 4GB`, `checkpoint_completion_target = 0.9`, `random_page_cost = 1.1` (NVMe).
- **Per-Table `autovacuum` Overrides (High-Churn Queues & Hot State):**
  - `jobs`, `policy_runtime_state`, `oms_virtual_positions`, `kill_switch_state`: `autovacuum_vacuum_scale_factor = 0.01`, `autovacuum_vacuum_threshold = 50`, `autovacuum_analyze_scale_factor = 0.01`, `autovacuum_vacuum_cost_delay = 2ms`, `fillfactor = 80` (enables PostgreSQL HOT updates without index churn!).
  - Partitioned append-mostly tables (`oms_orders`, `oms_fills`, `decision_ledger`, `trade_actions`): `autovacuum_vacuum_insert_scale_factor = 0.05` so visibility maps stay frozen for index-only scans and fast `BRIN` summarization.
  - **Global `autovacuum` & Connection Budget (`rust-app-scaffold v1.2.3` S5):** `autovacuum_max_workers = 4` and `autovacuum_naptime = 15s`. In `compose.yaml`, `truefill-db` bumps PostgreSQL **`max_connections = 150`** to leave headroom for `migrator`, nightly `pg_dump`/`pg_basebackup`, `pg_duckdb` research sessions, and health probes. Application runtime pools enforce a hard per-service `DB_POOL_MAX_CONNECTIONS` ceiling summing strictly to **`64 <= 100`**, and `AppConfig::validate()` rejects any pool cap `> 64` or any acquire/statement/idle timeout set to `0`:

| Service | `DB_POOL_MAX_CONNECTIONS` | Primary PostgreSQL Role | Headroom Rationale |
|---|---|---|---|
| `api-gateway` (`:3000`) | `16` | `tf_live_role` (scoped) | Concurrent UI REST + auth + operator dossier queries. |
| `event-worker` | `16` | `tf_live_role` / `tf_tax_role` | C11 Lanes 1–2 (`4 + 6` workers), C08 ledger batch, C12 alerts, C21 sync. |
| `trading-engine` | `8` | `tf_live_role` / `tf_paper_role` | Off-hot-path async WAL checkpoint, OMS/recon persistence, C19 boot quorum. |
| `market-ingestor` | `6` | `tf_live_role` | Instrument master upserts, health events, reconciliation diffs. |
| `research-worker` | `10` | `tf_autofactory_role` | C14 `ON CONFLICT` trial claim pool + C17 campaign/funnel persistence. |
| `ml-service` (`:3001`) | `6` | `tf_autofactory_role` | C05 model metadata, drift metrics, shadow comparison writes. |
| `tf-watchdog` | `2` | `tf_live_role` (minimal) | Emergency kill-switch state persistence & re-arm check only. |
| **Total Application Pool Sum** | **`64`** (`<= 100`) | — | Leaves **`86` connections** inside `max_connections = 150` for migrator, backups, DuckDB & ops. |

### 5.3 Valkey 8.1 (`truefill-redis`) Dual-Namespace Memory Isolation & `app-cache` Discipline (S6)
Valkey runs with `deadpool-redis 0.23` (RESP3) and a hard memory ceiling of **`maxmemory = 2 GiB`**. Because an LRU eviction of a Kill Switch latch, active Promotion Certificate revocation epoch, or Telegram command replay nonce would be catastrophic, TrueFill separates safety keys from cache keys using **two dedicated Valkey configurations (or two lightweight Valkey instances in Compose: `truefill-redis-safety` at `256 MiB` `noeviction` + AOF `appendfsync everysec`, and `truefill-redis-cache` at `1792 MiB` `allkeys-lru`)**:

- **Mandatory `app-cache` Adapter Rules (`rust-app-scaffold v1.2.3` S6; [LIB-04](libraries/LIB_04_scaffold_runtime_ui_and_ops.md)):**
  1. All hot-cache reads/fills on `truefill-redis-cache` execute exclusively through **`app_cache::get_or_load_json`** (paired with **`app_cache::SingleFlightGroup`** for stampede suppression on option-chain snapshots and C10 rules loads) enforcing **`ttl > 0`**, **`±10%` stampede jitter**, and **`MAX_CACHE_VALUE_BYTES = 1 MiB`** (oversized payloads bypass Valkey to avoid head-of-line blocking and log a metric warning).
  2. Cache adapters construct exclusively via **`PooledRedisCache::new(pool, service_name)`** so key prefixes, timeouts, and observability labels remain uniform across all 7 services.
  3. **`FLUSHALL`, `FLUSHDB`, and `cmd("KEYS")` are strictly banned** workspace-wide and enforced mechanically in CI by **`arch-tests::no_dangerous_redis_commands`**. Use bounded `SCAN` or explicit versioned key prefixes for invalidation.
  4. **`cache_ops_total` metrics are recorded solely inside `CacheStore` adapters** — never duplicated in domain services or HTTP handlers, eliminating double-counted hit/miss ratios.
  5. Local CA export packs and WAL snapshots persist through **`app_storage::LocalFsBlobStore`** (`path.ancestors()` traversal check built in), and database/broker credentials wrap **`app_core::SecretString`** end-to-end.

| Valkey Pool | Max Memory | Eviction Policy | Persistence | Exact Key Prefixes Owned |
|---|---|---|---|---|
| **Safety & Nonce Pool (`truefill-redis-safety`)** | `256 MiB` | **`noeviction`** (returns OOM error rather than evicting; triggers `P0` at `70%` RSS!) | RDB + AOF (`everysec`) | `tf:c19:kill:*`, `tf:c19:epoch`, `tf:c18:cert:*`, `tf:c18:rev_epoch`, `tf:c16:policy:active`, `tf:c16:counters:*`, `tf:c17:autonomy_enabled`, `tf:c02:webhook:seen:*`, `tf:notify:nonce:*`, `tf:broker:session:*`, `tf:broker:ratelimit:*`, `tf:rules:snapshot:latest_hash`, `tf:jobs:market_state`, `tf:api:idem:*` (`24 h` API idempotency). |
| **Hot Cache Pool (`truefill-redis-cache`)** | `1_792 MiB` | **`allkeys-lru`** (graceful cache miss falls back to PG/NVMe) | Ephemeral (no disk sync) | `tf:l5:latest:*`, `tf:greeks:latest:*`, `tf:lakehouse:bar:building:*`, `tf:lakehouse:disk:free_pct`, `tf:c02:approval:queue:*`, `tf:c02:cal:active:*`, `tf:c03:margin:*`, `tf:c03:stress:*`, `tf:c08:parity:*`, `tf:c08:skip:*`, `tf:c14:fp:*`, `tf:c14:zombie:*`, `tf:c15:autotune:*`, `tf:c15:pressure:*`, `tf:c17:campaign:active`, `tf:c22:*`, `tf:c23:*`, `tf:host:*`, `tf:jobs:worker:*:hb`, `tf:notify:coalesce:*`, `tf:tax:fy_summary:*`. |

### 5.4 Offline Portable Backup, Retention & Weekly `make restore-drill` Protocol
1. **PostgreSQL 17 Continuous, Cold Offload & Nightly Backup (`01:30 IST` C11 Lane 2, `JOB_PORTABLE_ENCRYPTED_BACKUP`):**
   - Nightly logical + physical dump (`pg_dump --format=custom --compress=zstd:9` + `pg_basebackup` with WAL archive) encrypted client-side to Tier-0 **`usb_vault_crypt`** (`/Volumes/TrueFillVault` via `tf-cli portable export/import`) plus optional Tier-1 **`gdrive_ultra_crypt`** (Google AI Ultra 20 TB plan, zero lock-in via `tf-cli archive migrate-off-gdrive`; keys exclusively in OpenBao `secret/truefill/c13/rclone_crypt`).
   - Non-tax operational partitions offload to cold Parquet at **`90d`** (keeping active PG **`< 2.5 GB`**); **`C21` tax tables remain permanently online (`< 50 MB/yr`)** with `8`-year statutory Indian Income Tax Sec 149 retention of every locked `tax_fy_snapshots` CA export bundle.
2. **Parquet Medallion Retention, Tier-B Aging & C14 Memo Pruning (`02:00`–`02:30 IST` C11 Lane 2):**
   - Nightly offline portable export (`usb_vault_crypt` `/Volumes/TrueFillVault`) + optional `rclone copy --checksum --transfers 4 --bwlimit 25M` (`gdrive_ultra_crypt`) mirrors every `SEALED` Bronze/Silver/Gold partition and daily manifest (`manifests/date={YYYY-MM-DD}/manifest.json` + `.sha256`).
   - Local Bronze pruning is strictly gated on verified backup AND disk-tiered **`7d` / `14d` / `30d`** retention (followed by `ZSTD(15)` cold compaction on `CompactL5Codec` v2 Silver archives).
   - At **`02:30 IST`**, Tier-B partitions **`> 180d`** age from L5 → **`CompactL1Summary` (`~1.9 B/row`)** guarded by active snapshot pins (Tier-A `12` elite underlyings remain 100% lossless `CompactL5Codec` v2 permanently), and **`C14` losing-trial memo blobs** older than **`90d`** are TTL-pruned (`100%` of BLAKE3 hashes, param vectors, and summary metrics retained forever; cap `clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`).
3. **Weekly Sunday Restore Drill (`03:00 IST` PG `make restore-drill` + `03:30 IST` C13 Parquet Drill):**
   - **`03:00 IST` (`make restore-drill`):** Pulls the latest encrypted `pg_dump` from the active `StorageRemoteProfile` (`usb_vault_crypt` / optional `gdrive_ultra_crypt`), decrypts into an isolated ephemeral Postgres 17 container, runs `SELECT count(*)` and checksum validation on critical tables (`tax_fy_snapshots`, `promotion_certificates`, `registry_global_counters`, `bitemporal_tax_rules`, `decision_ledger`, `host_session_locks`, `pipeline_readiness_gates`, `oms_disaster_sl_links`, `rl_ope_evaluations`, `historical_rule_change_events`, `premarket_broker_risk_plans`, `broker_conviction_rankings`), verifies **`m0007..m0024`** schema parity (`120` tables), tears down the ephemeral container, and records pass/fail in `app-audit`.
   - **`03:30 IST` (C13 Parquet Restore Drill):** Downloads one random `SEALED` partition, verifies Parquet footer, row count, and BLAKE3 digest against `lakehouse_partitions`, and logs the result in `offsite_restore_drills`. Any mismatch immediately fires a **C12 `P0` alert**, clears `offsite_verified_at`, and halts local Bronze pruning.

---

## 6. Cross-Cutting Verification Checklist
- [ ] All `18` SeaORM migrations (`m0007`–`m0024`) pass `make check-migrations` and `up -> down -> up` round-trip in CI with zero warnings.
- [ ] All `120` unique tables match their owning component specifications ([C01](../components/C01_broker_gateway_market_data.md)–[C23](../components/C23_data_analytics_and_readiness.md), [UI](../components/UI_operator_command_center.md), `m0023`, and `m0024` sub-specs) verbatim in names, PKs, FKs, and `CHECK` constraints.
- [ ] SQL role isolation test proves `tf_autofactory_role` receives `permission denied` on `promotion_certificates`, `oms_orders`, `kill_switch_state`, `tax_trade_fills`, and write ops on C23 tables, while `tf_tax_role` physically rejects `mode = 'PAPER'` and `is_virtual_netting = TRUE` inserts; `m0021`/`m0022` RBAC grants cover `tf_live_role`, `tf_paper_role`, `tf_autofactory_role`, `tf_tax_role`.
- [ ] `EXCLUDE USING gist` overlap tests reject overlapping `valid_range`/`known_range` rows (`SQLSTATE 23P01`), and `trg_prevent_counter_decrement` rejects any decrement or delete on `registry_global_counters`.
- [ ] Monthly partition auto-creator pre-provisions `T+3` partitions for `oms_orders`, `oms_fills`, `decision_ledger`, and `trade_actions`, and `make restore-drill` passes end-to-end against encrypted `rclone crypt` storage.

---

## 7. Cross-Cutting Traversal
- **Sibling Pillars:** [Async Eventing, Jobs & External Updaters](ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) | [API Design & Contracts](API_DESIGN_AND_CONTRACTS.md) | [Solo-Ops Runbook & Disaster Recovery](SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Public Libraries (`LIB-00..04`):** [Libraries Registry (LIB-00)](libraries/README.md) ([LIB-01 Lakehouse & Apple Silicon](libraries/LIB_01_lakehouse_compute_and_apple_silicon.md) · [LIB-02 ML & Quant Math](libraries/LIB_02_ml_statistics_and_quant_math.md) · [LIB-03 Brokers, Wire & Security](libraries/LIB_03_brokers_wire_security_and_formats.md) · [LIB-04 Scaffold, UI & Ops](libraries/LIB_04_scaffold_runtime_ui_and_ops.md))
- **Master Docs:** [Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)
- **Primary Schema Owners:** [C01](../components/C01_broker_gateway_market_data.md) | [C02](../components/C02_oms_l5_simulator.md) | [C08](../components/C08_decision_ledger_post_exit_rl.md) | [C10](../components/C10_bitemporal_market_rules_ledger.md) | [C13](../components/C13_medallion_data_pipeline.md) | [C14](../components/C14_permutation_search_registry.md) | [C18](../components/C18_lifecycle_broker_approval_gates.md) | [C21](../components/C21_indian_itr_tax_accounting.md)
- **Implementation Plan & Bead Ledger:** [Implementation Plan](../implementation_plan/README.md) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Recursive Component Sub-Specs:** [C01 Wire & Black-76](../components/subspecs/C01_broker_wire_protocols_and_black76_math.md) | [C02 OMS FSM & STP](../components/subspecs/C02_oms_fsm_l5_simulator_and_stp_proofs.md) | [C03 SPAN & Charges](../components/subspecs/C03_span_16_scenario_and_indian_charges_tables.md) | [C04 Causal & Gauntlet](../components/subspecs/C04_causal_features_ir_and_gauntlet_math.md) | [C05/C06/C07 ML, Regime & PosMgmt](../components/subspecs/C05_C06_C07_ml_regime_position_math.md) | [C08/C14/C17 Ledger, Registry & AutoFactory](../components/subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) | [C09 TFWL WAL & Replay](../components/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) | [C10/C11/C12/C13 Rules, Jobs, Alerts & Lakehouse](../components/subspecs/C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [C15/C20 Apple Silicon & Chaos](../components/subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) | [C18/C19 Crypto & Flatten](../components/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md) | [C21 FIFO, 112A & CA Pack](../components/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md)
