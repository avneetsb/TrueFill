# TrueFill Database Schema & Migration Guide

All PostgreSQL 17 schema changes are governed strictly by **reversible SeaORM 2.0 migrations** in `crates/app-migrations`. Raw ad-hoc `ALTER TABLE` statements outside migrations are prohibited and audited by `cargo factory check-migrations`. For the complete 120-table TrueFill domain schema (`m0007`–`m0024`), ER diagrams, bi-temporal `EXCLUDE USING gist` constraints, HNSW `vector(64)` indexes, and 4 SQL RBAC roles, see [spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md](spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md).

## Migration & Entity Schema Flow

```mermaid
flowchart LR
  Spec["Domain Schema Spec (DATABASE_AND_SCHEMA_DESIGN.md)"] --> Mig["crates/app-migrations/src/m00NN_*.rs"]
  Mig --> Lint["cargo factory check-migrations (Syn AST Safety Gate)"]
  Lint --> Reg["Migrator::migrations() (FACTORY_ANCHOR)"]
  Reg --> Container["truefill-migrator One-Shot Container"]
  Container --> DB["truefill-db (PostgreSQL 17 + pgvector + pg_duckdb)"]
  DB -- "service_completed_successfully" --> Svcs["api-gateway, event-worker, ml-service, trading-engine"]
  DB --> Backup["scripts/backup.sh + make restore-drill"]
```

## Step-by-Step Procedure

1. Add a reversible migration `crates/app-migrations/src/m00NN_tf_<scope>.rs` implementing both `up()` and `down()` in `MigrationTrait`.
2. Register the module and `Box::new(...)` entry at `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list` in `crates/app-migrations/src/lib.rs`.
3. Add corresponding SeaORM entities and transactional helpers in `crates/app-db` (or the owning `crates/tf-*` crate behind its `db` feature).
4. Validate via `cargo factory check-migrations` and ephemeral PostgreSQL `up -> down -> up` round-trip tests (`make test-integration`).
5. Take a safety backup (`make backup`) before applying production migrations via `truefill-migrator`.

## Current Active Migrations (`m0001`–`m0024`)

| Version | Table / Purpose |
|---------|-----------------|
| `m0001` | `items` (OLTP UUIDv7 primary entity) |
| `m0002` | `item_embeddings` (`pgvector` vector similarity) |
| `m0003` | `telemetry_events` (partitioned time-series + BRIN) |
| `m0004` | `telemetry_hourly_summary` (OLAP materialized view) |
| `m0005` | `background_jobs` + `job_runs` (`app-jobs` scheduler) |
| `m0006` | `audit_logs` + `trash_bin` (`app-audit` immutable log & soft-delete restore) |
| `m0007` | Extensions (`btree_gist`, conditional `vector`/`pg_duckdb`) + C10 bi-temporal rules (11 tables, 6 `EXCLUDE USING gist`) |
| `m0008` | C01 broker accounts, instrument master, token map, recon diffs & health events (5 tables) |
| `m0009` | C13 lakehouse partitions, Merkle snapshots, DQ issues & offsite restore drills (5 tables) |
| `m0010` | C11 resumable fenced-lease job engine & C12 P0/P1/P2 alerting tables (9 tables) |
| `m0011` | C02 partitioned OMS (`oms_orders`, `oms_fills`), baskets, virtual positions & L5 sim (6 tables) |
| `m0012` | C03 Indian RMS SPAN/margin snapshots & C16 5-domain policy constraints (7 tables) |
| `m0013` | C09 deterministic kernel WAL/checkpoints & C19 emergency kill switch / re-arm (6 tables) |
| `m0014` | C04 strategy catalog/gauntlet/IC stats & C05 ML models/drift/shadow comparisons (6 tables) |
| `m0015` | C06 market regime history/affinity/transitions & C07 managed position lifecycles (6 tables) |
| `m0016` | C08 partitioned decision ledger (`vector(64)` HNSW), trade actions & post-exit outcomes (3 tables) |
| `m0017` | C14 anti-overfitting research registry & C15 Metal/CPU parity audit runs (5 tables) |
| `m0018` | C18 Ed25519 promotion governance certificates/dossiers & C17 AutoFactory funnel (9 tables) |
| `m0019` | C21 live-only (`mode='LIVE'`, `is_virtual_netting=FALSE`) Indian ITR FIFO tax ledger (8 tables) |
| `m0020` | C20 chaos scorecards, UI operator prefs/push/views, BRIN indexes, RLS & 4 SQL roles (4 tables) |
| `m0021` | C22 dynamic universe screener, tier budgets & single-host `host_probe` locks (6 tables) |
| `m0022` | C23 data coverage/gaps/option-chain health, readiness gates & journal rollups (8 tables) |
| `m0023` | Segregated 4-lane WS failover, OMS disaster SL/OTR guards & RL feedback loop (8 tables) |
| `m0024` | 5-yr historical rules/watchers, contiguous windows, pre-market risk, Top-20 & rate limits (8 tables) |
| `m0025` | C24 Broker Integration Hub additive `broker_accounts` metadata + OAuth/probe/IP/audit tables (4 tables) |
| `m0026` | C25 OpenBao Secret Vault Control Center non-secret metadata, audit events & USB snapshots (3 tables) |
| `m0027` | C26 Unified Observability metadata views, incident bookmarks & `<= 1.28 GB` storage audits (3 tables) |
| `m0028` | C27 Global Auth, rotating dual-cookie sessions, passkeys, recovery codes & scoped API keys (6 tables) |
| `m0029` | C27 auth hardening: `needs_totp_repair`, `auth_method`, immutable `auth_security_events` trigger, delete grants & indexes (0 new tables) |
| `m0030` | Approvals & Alerts hardening: additive `notifications`/`notification_routes` columns + `oms_approval_queue`, append-only `approval_decision_audit` trigger & `inbound_webhook_receipts` (3 new tables) |
| `m0031` | C18 Live Promotions hardening: singleton promotion rules, zero-overlap broker migrations table, additive UI display columns, append-only immutability triggers, indexes & least-privilege RBAC (2 new tables) |
| `m0032` | C08 Trade Journal hardening: `embedding_version`, `sealed_at`, `postmortem_reports`, `journal_exports`, `journal_statement_reconciliations`, financial immutability triggers, `LIVE`/`PAPER` RLS & sequence grant (3 new tables) |
| `m0034` | C25 OpenBao Secret Vault hardening: additive JSONB field-mask/version-history/metadata columns, snapshot pruned count, append-only `vault_lifecycle_events` trigger, sequence grant & action index (0 new tables) |
| `m0033` | C24 Broker Hub hardening: additive non-secret telemetry columns on `broker_accounts`/`broker_capability_probes`, `vault_secret_path` check expansion, immutable `broker_auth_audit_events` trigger, grants & indexes (0 new tables) |
| `m0040` | C21 Indian ITR Tax hardening: additive `tax_entities`/`tax_fy_snapshots`/`tax_recon_diffs`/`tax_business_expenses` columns, `tax_fy_snapshots` immutability trigger, `tax_advance_challans`, `tax_carry_forward_losses`, `tax_ais_tis_reconciliations`, `tax_fy_settings` & RBAC grants/revokes (4 new tables) |
| `m0039` | C22 Dynamic Universe Screener hardening: additive `weights_json`/`swap_decisions_json`, `canonical_id`/`broker_segment`/`five_yr_bytes`/`pending_approval_lock`, manual-exclude index & guarded RBAC (0 new tables) |
<!-- FACTORY_ANCHOR:migrations_table -->

## Active TrueFill Domain Migrations (`m0007`–`m0024`, 120 Tables + 4 SQL Roles)

All 18 dependency-ordered reversible TrueFill migrations (`m0007_tf_extensions_and_bitemporal_rules.rs` through `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs`) are active in `crates/app-migrations`, covering `C01..C23 + UI` (`120` domain tables) and provisioning least-privilege SQL roles (`tf_live_role`, `tf_paper_role`, `tf_autofactory_role`, `tf_tax_role`) with `oms_orders` RLS. See [spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md](spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) and [spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md](spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md#42-complete-18-migration-ledger-m0007m0024-canonical-match-to-database_and_schema_designmd).

Export tables cleanly via `infra/db/export.sh` (uses `\COPY (SELECT * FROM ...) TO ...` for partitioned tables).

## Upgrade Notes: Component-ID-Free Identifiers (Breaking)

Source code, logs, API payloads and UI copy no longer embed documentation component IDs (`C01`..`C27`, `ADR-*`, `FR-*`, `PRE-*`, `EC-*`, `SUB-*`). Those IDs stay in the specifications under [spec/](spec/README.md) and the decision records in [adr/](adr/README.md) / [rfc/](rfc/README.md). The rename changed persisted and wire-level names, so **existing installations cannot be upgraded in place**.

```mermaid
flowchart LR
  A["Back up (scripts/backup.sh)"] --> B["Recreate PostgreSQL schema (fresh m0001..m00NN run)"]
  B --> C["Move OpenBao secrets to new paths"]
  C --> D["Rename env vars in .env / compose overrides"]
  D --> E["Flush Valkey + reissue API keys, sessions and recovery codes"]
  E --> F["Update Grafana/Prometheus queries to new metric names"]
```

### What Changed

- **SeaORM migration module names** (stored in `seaql_migrations`), DB constraint/index/function names, check-constraint values (e.g. `BLOCKED_C03` -> `BLOCKED_RMS`) and column names (e.g. `c16_policy_version` -> `policy_version`).
- **OpenBao paths**: `secret/truefill/cNN/...` -> `secret/truefill/<component>/...` (e.g. `c01` -> `broker`, `c19` -> `kill_switch`, `c21` -> `tax`); HCL policies under `infra/openbao/policies` match.
- **Valkey keys**: `tf:cNN:*` -> `tf:<component>:*` (e.g. `tf:c18:rev_epoch` -> `tf:governance:rev_epoch`).
- **BLAKE3 domain-separation contexts** (`truefill-c27-access-jwt-v1` -> `truefill-auth-access-jwt-v1`, etc.): API-key hashes, refresh tokens, recovery codes, secret fingerprints and hash-pinned artefacts derived with the old contexts no longer verify.
- **Job kinds, NATS consumer names, alert codes and error codes** (e.g. `ERR_C16_ANTI_TILT_ACTIVE` -> `ERR_POLICY_ANTI_TILT_ACTIVE`, `c26-log-archiver` -> `monitor-log-archiver`).
- **Prometheus metrics**: `tf_cNN_*` -> `tf_<component>_*`.
- **Kernel fingerprint** `KERNEL_VERSION_V1` is now `TRUEFILL_KERNEL_V1_0000000000001`, so WAL/snapshot files recorded by the old kernel are rejected as a different kernel version.

### Renamed Migration Modules

| Old module | New module |
|---|---|
| `m0007_tf_extensions_and_c10_bitemporal_rules` | `m0007_tf_extensions_and_bitemporal_rules` |
| `m0008_tf_c01_brokers_and_instruments` | `m0008_tf_brokers_and_instruments` |
| `m0009_tf_c13_lakehouse_catalog` | `m0009_tf_lakehouse_catalog` |
| `m0010_tf_c11_jobs_and_c12_alerts` | `m0010_tf_workflow_jobs_and_alerts` |
| `m0011_tf_c02_oms_and_l5_sim` | `m0011_tf_oms_and_l5_sim` |
| `m0012_tf_c03_rms_and_c16_constraints` | `m0012_tf_rms_and_policy_constraints` |
| `m0013_tf_c09_kernel_and_c19_kill_switch` | `m0013_tf_kernel_and_kill_switch` |
| `m0014_tf_c04_strategy_and_c05_ml` | `m0014_tf_discovery_strategy_and_ml` |
| `m0015_tf_c06_regime_and_c07_position_mgmt` | `m0015_tf_regime_and_position_mgmt` |
| `m0016_tf_c08_decision_ledger_pgvector` | `m0016_tf_decision_ledger_pgvector` |
| `m0017_tf_c14_registry_and_c15_compute` | `m0017_tf_registry_and_compute` |
| `m0018_tf_c18_governance_and_c17_autofactory` | `m0018_tf_governance_and_autofactory` |
| `m0019_tf_c21_indian_itr_tax` | `m0019_tf_indian_itr_tax` |
| `m0020_tf_c20_chaos_ui_and_sql_roles` | `m0020_tf_chaos_ui_and_sql_roles` |
| `m0021_tf_c22_screener_and_host_runtime` | `m0021_tf_screener_and_host_runtime` |
| `m0022_tf_c23_data_analytics_and_journal_rollups` | `m0022_tf_data_analytics_and_journal_rollups` |
| `m0025_tf_c24_broker_integration_hub` | `m0025_tf_broker_integration_hub` |
| `m0026_tf_c25_vault_manager` | `m0026_tf_vault_manager` |
| `m0027_tf_c26_observability_console` | `m0027_tf_observability_console` |
| `m0028_tf_c27_global_auth_sessions` | `m0028_tf_global_auth_sessions` |
| `m0029_tf_c27_auth_hardening` | `m0029_tf_auth_hardening` |
| `m0031_tf_c18_promotions_hardening` | `m0031_tf_governance_promotions_hardening` |
| `m0032_tf_c08_journal_hardening` | `m0032_tf_journal_hardening` |
| `m0032_tf_c21_tax_hardening` | `m0040_tf_tax_hardening` |
| `m0033_tf_c24_broker_hub_hardening` | `m0033_tf_broker_hub_hardening` |
| `m0034_tf_c25_vault_hardening` | `m0034_tf_vault_hardening` |
| `m0039_tf_c22_screener_hardening` | `m0039_tf_screener_hardening` |

### Renamed Environment Variables

| Old variable | New variable |
|---|---|
| `C18_REQUIRE_OPENBAO_SIGNER` | `GOVERNANCE_REQUIRE_OPENBAO_SIGNER` |
| `C23_READINESS_CACHE_TTL_SECS` | `READINESS_CACHE_TTL_SECS` |
| `TF_C01_AUTH_MAX_AUTO_RETRIES` | `TF_BROKER_AUTH_MAX_AUTO_RETRIES` |
| `TF_C01_CAPITAL_POLL_SEC` | `TF_BROKER_CAPITAL_POLL_SEC` |
| `TF_C01_RECON_INFLIGHT_GRACE_MS` | `TF_BROKER_RECON_INFLIGHT_GRACE_MS` |
| `TF_C01_RECON_INTERVAL_SEC` | `TF_BROKER_RECON_INTERVAL_SEC` |
| `TF_C01_TOTP_MIN_REMAINING_SEC` | `TF_BROKER_TOTP_MIN_REMAINING_SEC` |
| `TF_C10_AMO_SAFETY_BUFFER_SEC` | `TF_RULES_AMO_SAFETY_BUFFER_SEC` |
| `TF_C10_OVERRIDE_MIN_REASON_CHARS` | `TF_RULES_OVERRIDE_MIN_REASON_CHARS` |
| `TF_C10_PREOPEN_ORDER_CUTOFF_GUARD_SEC` | `TF_RULES_PREOPEN_ORDER_CUTOFF_GUARD_SEC` |
| `TF_C13_BRONZE_RETENTION_DAYS` | `TF_LAKEHOUSE_BRONZE_RETENTION_DAYS` |
| `TF_C13_LAKEHOUSE_ROOT` | `TF_LAKEHOUSE_ROOT` |
| `TF_C13_NVME_CRITICAL_FREE_PCT` | `TF_LAKEHOUSE_NVME_CRITICAL_FREE_PCT` |
| `TF_C13_NVME_WARN_FREE_PCT` | `TF_LAKEHOUSE_NVME_WARN_FREE_PCT` |
| `TF_C14_MEMO_GIB` | `TF_REGISTRY_MEMO_GIB` |

## Live Promotions Hardening (`m0031_tf_governance_promotions_hardening`)

- Extends `strategy_broker_deployments` with display metadata, `max_lots`, `open_positions_count`, `pnl_30d_paise`, `live_trading_days`, and `pending_resize_json`.
- Extends `promotion_dossiers` with `strategy_name` and `expires_at` (`7-day` TTL).
- Adds singleton `governance_promotion_rules` and `governance_broker_migrations` (`CHECK (old_used_paise + new_cap_paise <= c_global_paise)`).
- Adds append-only immutability triggers (`tf_forbid_c18_immutable_mutation()`) on `promotion_certificates`, `cert_revocations`, and `retirement_postmortems`.
- Fully reversible via `down()`.

## Trade Journal Hardening (`m0032_tf_journal_hardening`)

- Extends `decision_ledger` with `embedding_version SMALLINT NOT NULL DEFAULT 1` and `sealed_at TIMESTAMPTZ`.
- Adds `postmortem_reports`, `journal_exports`, and `journal_statement_reconciliations`.
- Adds financial immutability triggers (`ERRCODE = 'insufficient_privilege'`) on `decision_ledger`, `trade_actions`, and `trade_timing_counterfactuals`.
- Enables PostgreSQL Row-Level Security isolating `LIVE` vs `PAPER` on `decision_ledger`, `trade_actions`, `post_exit_outcomes`, `journal_period_rollups`, and `trade_timing_counterfactuals`.
- Grants sequence usage on `journal_period_rollups_rollup_id_seq` to `tf_live_role` (and `tf_live_rw` when present).
- Fully reversible via `down()`.

## Secret Vault Hardening (`m0034_tf_vault_hardening`)

- Extends `vault_secret_catalog_meta` with additive non-secret JSONB columns: `field_masks`, `version_history`, and `non_secret_meta`.
- Extends `vault_snapshot_runs` with `pruned_count INT NOT NULL DEFAULT 0`.
- Adds append-only immutability trigger (`tf_forbid_vault_lifecycle_events_mutation()` / `trg_vault_lifecycle_events_immutable`) on `vault_lifecycle_events`.
- Grants sequence usage on `vault_lifecycle_events_event_id_seq` to `tf_live_rw` and `tf_live_role`.
- Adds targeted action lookup index `idx_vault_lifecycle_events_action_created`.
- Fully reversible via `down()`.
