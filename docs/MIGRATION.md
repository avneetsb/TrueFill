# TrueFill Database Schema & Migration Guide

All PostgreSQL 17 schema changes are governed strictly by **reversible SeaORM 2.0 migrations** in `crates/app-migrations`. Raw ad-hoc `ALTER TABLE` statements outside migrations are prohibited and audited by `cargo factory check-migrations`. For the complete 120-table TrueFill domain schema (`m0007`–`m0024`), ER diagrams, bi-temporal `EXCLUDE USING gist` constraints, HNSW `vector(64)` indexes, and 4 SQL RBAC roles, see [pillars/DATABASE_AND_SCHEMA_DESIGN.md](pillars/DATABASE_AND_SCHEMA_DESIGN.md).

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
<!-- FACTORY_ANCHOR:migrations_table -->

## Active TrueFill Domain Migrations (`m0007`–`m0024`, 120 Tables + 4 SQL Roles)

All 18 dependency-ordered reversible TrueFill migrations (`m0007_tf_extensions_and_c10_bitemporal_rules.rs` through `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs`) are active in `crates/app-migrations`, covering `C01..C23 + UI` (`120` domain tables) and provisioning least-privilege SQL roles (`tf_live_role`, `tf_paper_role`, `tf_autofactory_role`, `tf_tax_role`) with `oms_orders` RLS. See [pillars/DATABASE_AND_SCHEMA_DESIGN.md](pillars/DATABASE_AND_SCHEMA_DESIGN.md) and [pillars/SCAFFOLD_INTEGRATION_GUIDE.md](pillars/SCAFFOLD_INTEGRATION_GUIDE.md#42-complete-18-migration-ledger-m0007m0024-canonical-match-to-database_and_schema_designmd).

Export tables cleanly via `infra/db/export.sh` (uses `\COPY (SELECT * FROM ...) TO ...` for partitioned tables).
