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

## Current Active Migrations (`m0001`–`m0006`)

| Version | Table / Purpose |
|---------|-----------------|
| `m0001` | `items` (OLTP UUIDv7 primary entity) |
| `m0002` | `item_embeddings` (`pgvector` vector similarity) |
| `m0003` | `telemetry_events` (partitioned time-series + BRIN) |
| `m0004` | `telemetry_hourly_summary` (OLAP materialized view) |
| `m0005` | `background_jobs` + `job_runs` (`app-jobs` scheduler) |
| `m0006` | `audit_logs` + `trash_bin` (`app-audit` immutable log & soft-delete restore) |
<!-- FACTORY_ANCHOR:migrations_table -->

## Planned TrueFill Domain Migrations (`m0007`–`m0024`, 120 Tables + 4 SQL Roles)

Phases 1–4 append 18 dependency-ordered reversible TrueFill migrations (`m0007_tf_extensions_and_c10_bitemporal_rules.rs` through `m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs`) covering `C01..C23 + UI` and provisioning least-privilege SQL roles (`tf_live_role`, `tf_paper_role`, `tf_autofactory_role`, `tf_tax_role`). See [pillars/DATABASE_AND_SCHEMA_DESIGN.md](pillars/DATABASE_AND_SCHEMA_DESIGN.md) and [pillars/SCAFFOLD_INTEGRATION_GUIDE.md](pillars/SCAFFOLD_INTEGRATION_GUIDE.md#42-complete-18-migration-ledger-m0007m0024-canonical-match-to-database_and_schema_designmd).

Export tables cleanly via `infra/db/export.sh` (uses `\COPY (SELECT * FROM ...) TO ...` for partitioned tables).
