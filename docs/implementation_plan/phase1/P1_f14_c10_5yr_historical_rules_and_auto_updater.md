# TrueFill Implementation Plan — Phase 1 (`tf-p1-f14`): C10 5-Year Historical Rules & Autonomous Auto-Updater (`m0024` Part 1)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p1-f14` (`m0024_tf_5yr_rules_premarket_top20_and_ratelimits.rs` Part 1 creating `3` tables for historical rule change events, autonomous updater runs, and contiguous trading windows; 2021–2026 index/MCX lot sizes & multi-lot coexistence loader; 2021–2026 expiry day shifts Nov 2024/Sep 2025 + Budget 2023/2024/2026 STT/CTT/True-to-Label fee seed; 2021–2026 F&O stock additions/removals & Aug 2024 SEBI eligibility + PCA/T2T/ASM/GSM exclusion table; 4 new circular watchers bringing total to `18` automated updaters with SHA-256 diff staging & `C12` P1 alert; and contiguous safe windows verifier + cold 2021–2024 `1m` OHLCV on-the-fly Black-76 L5 synthesis parity test).

## Module Feature Flow

```mermaid
flowchart LR
  T1["t1: m0024 Part 1\n(3 Rules/Window Tables)"]
  T2["t2: 2021-2026 Lot Sizes\n& Multi-Lot Coexistence"]
  T3["t3: Expiry Shifts & Budget\n2023/2024/2026 Fee Seed"]
  T4["t4: F&O Hist Eligibility\n& PCA/T2T/ASM/GSM Table"]
  T5["t5: 4 Circular Watchers\n(14 -> 18 Updaters | P1)"]
  T6["t6: Contiguous Windows &\n2021-2024 B76 L5 Parity"]

  T1 --> T2 --> T6
  T1 --> T3 --> T6
  T1 --> T4 --> T6
  T1 --> T5 --> T6

  classDef ddl fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef seed fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef watch fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef test fill:#f3e8ff,stroke:#7e22ce,stroke-width:2px,color:#581c87

  class T1 ddl
  class T2,T3,T4 seed
  class T5 watch
  class T6 test
```

---
### Feature `tf-p1-f14` — Build C10 5-Year Historical Rules Ledger & 18-Updater Autonomous Watcher

#### `tf-p1-f14` — Build C10 5-Year Historical Rules and Auto-Updater

- **Bead ID:** `tf-p1-f14`
- **Parent:** `tf-p1`
- **Type:** `feature`
- **Estimated Effort:** `~30 min` (`6` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C10, C12, C13 (`crates/app-migrations`, `crates/tf-rules`, `crates/tf-lakehouse`, `services/event-worker`, `services/api-gateway`)

##### Objective
Extend TrueFill's bi-temporal rules ledger with Part 1 of the `18th` SeaORM migration (`m0024_tf_5yr_rules_premarket_top20_and_ratelimits.rs`, `+3` tables -> `115` intermediate tables, completing `18` migrations / `120` total tables after `tf-p2-f13-t1`), load complete 2021–2026 Indian historical market/lot/expiry/STT/CTT/True-to-Label/F&O-eligibility/surveillance rules, expand autonomous external updaters from `14` to `18` (NSE/BSE/MCX/SEBI circular watchers with SHA-256 diff staging and `C12` P1 alerting), and prove contiguous safe trading-window verification plus cold 2021–2024 `1m` OHLCV on-the-fly Black-76 L5 synthesis parity within the `~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap) storage budget.

##### Description
Eliminates lookahead bias and stale-rule backtesting distortion across the full 5-year Indian market regime (2021–2026), capturing multi-lot coexistence transitions during index/MCX contract revisions, weekly expiry shifts (Nov 2024 rationalization and Sep 2025 weekday alignment), Union Budget 2023/2024/2026 STT/CTT revisions, SEBI True-to-Label flat exchange transaction fee changes, historical F&O inclusion/exclusion lists under Aug 2024 eligibility criteria, and PCA/T2T/ASM/GSM exclusions. Adds four continuous circular feed watchers so every future exchange/SEBI change lands as a SHA-256-verified staged diff with mandatory `C12` P1 operator visibility before mutating active bi-temporal ranges.

##### Context
Grounded in [C10 Bi-Temporal Rules](../../spec/components/C10_bitemporal_market_rules_ledger.md), [C12 Alerting](../../spec/components/C12_notification_alerting_engine.md), [C13 Medallion Data Pipeline](../../spec/components/C13_medallion_data_pipeline.md), [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0024`), [ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md](../../spec/pillars/ASYNC_EVENTING_JOBS_AND_EXTERNAL_UPDATERS.md) (`18` updaters), and [P1_f13_segregated_ws_lanes_and_storage_v2.md](P1_f13_segregated_ws_lanes_and_storage_v2.md) (`m0023`).

##### Priority
`P0` (Required for truthful 5-year historical backtesting, Post-Budget-2026 cost-hurdle regression, and `m0024` Part 2 in `tf-p2-f13`).

##### Dependencies
- `tf-p1-f1` (C10 bi-temporal rules ledger, `m0007`, `Arc<RulesSnapshot>`)
- `tf-p1-f13` (`m0023` migration sequence, C10 circular PDF draft extractor, Storage v2)

##### Predecessors
- `tf-p1-f1`, `tf-p1-f13`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `make check-migrations && make contracts && cargo test -p tf-rules -p tf-lakehouse --all-targets`

##### Activity Log
- `2026-12-29`: Feature bead `tf-p1-f14` created with 6 atomic leaves `tf-p1-f14-t1..t6` (`m0024` Part 1, 2021–2026 Indian rule seeds, `18` automated updaters, contiguous safe windows, cold 2021–2024 Black-76 L5 synthesis parity).

##### Decisions
- Split `m0024_tf_5yr_rules_premarket_top20_and_ratelimits.rs` across `tf-p1-f14-t1` (`3` rules/window tables) and `tf-p2-f13-t1` (`5` premarket/top-20/short-margin/rate-limit tables + RBAC + reverse-FK `down()`) so Phases 1 and 2 build sequentially inside a single `18th` migration reaching `120` total PostgreSQL 17 tables.
- Preserved human-gated activation on all `18` automated circular watchers: watchers stage SHA-256 diffs and alert via `C12` P1 without silently mutating `bitemporal_contract_rules` or `bitemporal_tax_rules`.

---

#### `tf-p1-f14-t1` — Author `m0024` Migration Part 1 (3 Historical Rules & Window Tables)

- **Bead ID:** `tf-p1-f14-t1`
- **Parent:** `tf-p1-f14`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C10 (`crates/app-migrations/src/m0024_tf_5yr_rules_premarket_top20_and_ratelimits.rs`)

##### Objective
Create reversible SeaORM 2.0 migration `m0024_tf_5yr_rules_premarket_top20_and_ratelimits.rs` (Part 1) registering the `18th` migration slot and creating `historical_rule_change_events`, `autonomous_rule_updater_runs`, and `contiguous_trading_windows` with indexes, `CHECK` constraints, and reverse-FK `down()`.

##### Description
Register `m0024_tf_5yr_rules_premarket_top20_and_ratelimits` at `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list` directly after `m0023`. Create these `3` Part 1 tables in FK-safe order:
1. `historical_rule_change_events` (`event_id UUID PK`, `domain CHECK IN ('LOT_SIZE','EXPIRY_DAY','STT_CTT','EXCHANGE_FEE','FO_ELIGIBILITY','SURVEILLANCE','STAMP_GST','CAS_WINDOW')`, `exchange CHECK IN ('NSE','NFO','BSE','BFO','MCX','SEBI')`, `instrument_key TEXT`, `effective_range TSTZRANGE NOT NULL`, `old_value_json JSONB NOT NULL`, `new_value_json JSONB NOT NULL`, `source_circular_ref TEXT NOT NULL`, `source_sha256 BYTEA CHECK (octet_length = 32)`, `coexistence_group_id UUID`, `status CHECK IN ('SEEDED','STAGED_REVIEW','APPLIED','SUPERSEDED')`, `created_at TIMESTAMPTZ NOT NULL`).
2. `autonomous_rule_updater_runs` (`run_id UUID PK`, `updater_id SMALLINT CHECK (updater_id BETWEEN 1 AND 18)`, `feed_source CHECK IN ('NSE','BSE','MCX','SEBI','BHAVCOPY','SPAN','MWPL','CORP_ACTION','HOLIDAY','FII_VIX','MASTER','FMV')`, `started_at TIMESTAMPTZ NOT NULL`, `finished_at TIMESTAMPTZ`, `fetched_sha256 BYTEA CHECK (octet_length = 32)`, `prior_sha256 BYTEA CHECK (octet_length = 32)`, `diff_count INT NOT NULL CHECK (diff_count >= 0)`, `alert_emitted BOOL NOT NULL DEFAULT FALSE`, `outcome CHECK IN ('NO_CHANGE','DIFF_STAGED','FAILED_RETRYABLE','FAILED_TERMINAL')`, `error_redacted TEXT`).
3. `contiguous_trading_windows` (`window_id UUID PK`, `exchange CHECK IN ('NSE','NFO','BSE','BFO','MCX')`, `instrument_key TEXT`, `rule_regime_tag TEXT NOT NULL`, `window_start_date DATE NOT NULL`, `window_end_date DATE NOT NULL CHECK (window_end_date >= window_start_date)`, `is_gap_free BOOL NOT NULL`, `data_tier CHECK IN ('COLD_1M_SYNTH','SILVER_L5','MIXED')`, `min_rule_version_hash BYTEA CHECK (octet_length = 32)`, `verified_at TIMESTAMPTZ NOT NULL`).
Add indexes on `(domain, effective_range)`, `(updater_id, started_at DESC)`, and `(exchange, window_start_date, window_end_date)`. Implement Part 1 `down()` dropping these `3` tables in reverse FK order (extended in `tf-p2-f13-t1` with Part 2's `5` tables and full 4-role RBAC grants).

##### Context
Opens `m0024` cleanly under `ARCH-07` reversible migration verification, advancing schema from `17` migrations / `112` tables toward `18` migrations / `120` tables once `tf-p2-f13-t1` lands Part 2.

##### Priority
`P0` (Blocks `tf-p1-f14-t2..t6` and `tf-p2-f13-t1`).

##### Dependencies
- `tf-p1-f13-t1` (`m0023` precedes `m0024` sequentially in `app-migrations`)
- `tf-p1-f1-t1` (C10 `m0007` base bi-temporal tables & `btree_gist`)

##### Predecessors
- `tf-p1-f13-t1`, `tf-p1-f1-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `make check-migrations && psql "$DATABASE_URL" -Atc "SELECT count(*) FROM information_schema.tables WHERE table_schema='public' AND table_name IN ('historical_rule_change_events','autonomous_rule_updater_runs','contiguous_trading_windows')" | grep -qx 3`

##### Activity Log
- `2026-12-29`: Leaf created authoring `m0024` Part 1 (`3` tables for 5-year historical rules, updater runs, and contiguous trading windows).

##### Decisions
- Used `TSTZRANGE` half-open intervals matching `m0007` conventions plus `coexistence_group_id` so overlapping old/new lot-size contract series are modeled truthfully without violating `ex_contract_rules_no_overlap`.

---

#### `tf-p1-f14-t2` — Build 2021–2026 Index/MCX Lot Sizes & Multi-Lot Coexistence Seed Loader

- **Bead ID:** `tf-p1-f14-t2`
- **Parent:** `tf-p1-f14`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C10 (`crates/tf-rules/src/seeds/lot_sizes_2021_2026.rs`, `crates/tf-rules/data/lot_sizes_2021_2026.json`)

##### Objective
Implement the deterministic, idempotent 2021–2026 Indian index (`NIFTY`, `BANKNIFTY`, `FINNIFTY`, `MIDCPNIFTY`, `SENSEX`, `BANKEX`) and MCX (`CRUDEOIL`, `CRUDEOILM`, `NATURALGAS`, `NATGASMINI`, `GOLD`, `GOLDM`, `SILVER`, `SILVERM`) lot-size revision and multi-lot coexistence seed loader.

##### Description
Store versioned JSON fixtures with exact circular reference IDs and SHA-256 checksums covering every 2021–2026 contract revision (e.g., `NIFTY` `75 -> 50 -> 25 -> 75 -> 65`, `BANKNIFTY` `25 -> 15 -> 30 -> 35`, `FINNIFTY` `40 -> 25 -> 65 -> 60`, `MIDCPNIFTY` `75 -> 50 -> 120 -> 140`, `SENSEX` `10 -> 20`, plus MCX mini/main lot multipliers). Support multi-lot coexistence per `(underlying, expiry_month, contract_series)` so old monthly/quarterly contracts retain legacy lot sizes while newly issued weekly/monthly expiries carry revised lot sizes during transition windows. Emit `historical_rule_change_events` rows idempotently keyed by `(domain, instrument_key, source_sha256)`.

##### Context
Replaces static single-lot assumptions that corrupt 5-year historical notional sizing, freeze-qty slicing, and per-lot brokerage/slippage backtests.

##### Priority
`P0` (Required for truthful 2021–2026 notional sizing and `tf-p1-f14-t6`).

##### Dependencies
- `tf-p1-f14-t1` (`historical_rule_change_events` table)
- `tf-p1-f1-t3` (C10 bi-temporal contract lookup API)

##### Predecessors
- `tf-p1-f14-t1`, `tf-p1-f1-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-rules seeds::lot_sizes_2021_2026::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for 2021–2026 index/MCX lot sizes and multi-lot coexistence seed loader.

##### Decisions
- Keyed coexistence by `(underlying, expiry_date, contract_series_code)` rather than trade date alone so same-day live positions spanning old and new expiries resolve exact contract lot sizes in `< 100 ns`.

---

#### `tf-p1-f14-t3` — Build 2021–2026 Expiry Shifts & Budget 2023/2024/2026 Fee/Tax Seed

- **Bead ID:** `tf-p1-f14-t3`
- **Parent:** `tf-p1-f14`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C10 (`crates/tf-rules/src/seeds/expiries_and_fees_2021_2026.rs`, `crates/tf-rules/data/expiries_and_fees_2021_2026.json`)

##### Objective
Seed all 2021–2026 Indian expiry day shifts (including Nov 2024 weekly rationalization and Sep 2025 NSE/BSE Tuesday/Thursday expiry alignment) plus Union Budget 2023, 2024, and 2026 STT/CTT rates and SEBI True-to-Label flat exchange transaction fee schedules strictly in integer basis points (`bps` / `1e-6`).

##### Description
Encode exact effective dates and circular citations for:
1. Weekly/monthly expiry weekday schedules per exchange/index (discontinuation of non-benchmark weekly contracts effective Nov 2024; NSE Tuesday & BSE Thursday expiry realignment effective Sep 2025; holiday preponement rules).
2. Union Budget 2023 (Apr 2023 STT hike on option/future sells), Union Budget 2024 (Oct 2024 STT hike: options sell `0.0625% -> 0.10%`, futures sell `0.0125% -> 0.02%`), and Union Budget 2026 (exact post-Budget-2026 STT/CTT statutory rates with zero `f32`/`f64`).
3. SEBI Oct 2024 True-to-Label flat slab replacement of tiered exchange transaction charges for NSE, BSE, and MCX, plus GST `18%`, SEBI turnover fees, IPFT, and stamp duty schedules.
Insert idempotently into `bitemporal_fee_schedules`, `bitemporal_tax_rules`, and `historical_rule_change_events`.

##### Context
Ensures C03 charge computation and C04/C09 backtests measure true net-of-cost edge across every historical and post-Budget-2026 tax regime.

##### Priority
`P0` (Required for Post-Budget-2026 cost-hurdle regression in `tf-p2-f13-t8` and exact short-margin/expiry ELM windows).

##### Dependencies
- `tf-p1-f14-t1` (`historical_rule_change_events` table)
- `tf-p1-f1-t2` (C10 calendar & expiry resolution engine)

##### Predecessors
- `tf-p1-f14-t1`, `tf-p1-f1-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-rules seeds::expiries_and_fees_2021_2026::tests::`

##### Activity Log
- `2026-12-29`: Leaf created seeding Nov 2024/Sep 2025 expiry shifts and Budget 2023/2024/2026 STT/CTT/True-to-Label fee schedules.

##### Decisions
- Represented all STT, CTT, stamp, GST, and exchange fee rates exclusively as integer `RatePpm(i64)` / `bps` constants multiplied via `i128` (`ARCH-09` float-free money).

---

#### `tf-p1-f14-t4` — Build 2021–2026 F&O Stock Eligibility & Surveillance Exclusion Table

- **Bead ID:** `tf-p1-f14-t4`
- **Parent:** `tf-p1-f14`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C10, C22 (`crates/tf-rules/src/seeds/fo_eligibility_2021_2026.rs`, `crates/tf-rules/src/exclusions.rs`)

##### Objective
Seed 2021–2026 NSE F&O stock additions/removals and Aug 2024 SEBI enhanced eligibility rules alongside bi-temporal `PCA`, `T2T` (Trade-to-Trade), `ASM` (Stage I–IV), and `GSM` (Stage I–IV) exclusion lookups eliminating survivorship and un-shortable-stock bias.

##### Description
Load point-in-time F&O universe membership intervals (inclusions, exclusions, mergers/delistings, symbol renames linked to `symbol_lineage`) and Aug 2024 SEBI eligibility thresholds (MWS, MWPL, median quarter sigma order size, average daily delivery value). Implement `ExclusionChecker::is_tradable_intraday_mis(instrument_key, trade_date, side) -> Result<(), ExclusionReason>` inside `exclusions.rs` rejecting `PCA`, `T2T`, `ASM` (Stage II+ / configured Stage I+), `GSM`, `FO_BAN` (fresh entry), and non-F&O short-intraday ineligible symbols before `C04`, `C22`, and `C03` accept candidates.

##### Context
Prevents backtests from trading delisted/excluded stocks as if they were permanently eligible and prevents live/paper engines from attempting illegal intraday short sales on T2T/GSM/PCA stocks.

##### Priority
`P0` (Eliminates survivorship bias across 5-year research and enforces `UI` Symbol Picker exclusions in `tf-p4-f11-t5`).

##### Dependencies
- `tf-p1-f14-t1` (`historical_rule_change_events` table)
- `tf-p1-f1-t3` (C10 `surveillance_lists` & `symbol_lineage` lookup APIs)

##### Predecessors
- `tf-p1-f14-t1`, `tf-p1-f1-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-rules exclusions::tests:: seeds::fo_eligibility_2021_2026::tests::`

##### Activity Log
- `2026-12-29`: Leaf created for 2021–2026 F&O stock additions/removals, Aug 2024 SEBI eligibility, and PCA/T2T/ASM/GSM exclusion table.

##### Decisions
- Evaluated `is_tradable_intraday_mis` strictly point-in-time (`as_of_date`) so historical simulations respect exclusions active on that exact session date while blocking future leakage.

---

#### `tf-p1-f14-t5` — Add 4 Circular Watchers (14 -> 18 Updaters) with SHA-256 Diff & C12 P1 Alert

- **Bead ID:** `tf-p1-f14-t5`
- **Parent:** `tf-p1-f14`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C10, C12, C13 (`crates/tf-lakehouse/src/updaters/circular_watchers.rs`, `services/event-worker/src/jobs/rule_updater_watch.rs`)

##### Objective
Add `4` new SSRF-hardened circular watchers (`#15` NSE, `#16` BSE, `#17` MCX, `#18` SEBI feeds) expanding TrueFill's autonomous external updater fleet from `14` to **`18` updaters**, hashing payloads via SHA-256, staging diffs in `historical_rule_change_events`, logging every run in `autonomous_rule_updater_runs`, and firing a `C12` `P1` operator alert on any detected change.

##### Description
Reuse `http_guard.rs` (`S8` SSRF allowlist via Envoy `egress:3128`) and `circular_pdf.rs` (`tf-p1-f13-t7`, `<= 25 MiB` / `<= 100` pages) inside `circular_watchers.rs`. Register 4 scheduled C11 Lane 2 watchers:
- `#15 NSE Circular Watcher`: lot sizes, freeze quantities, expiry revisions, F&O inclusion/exclusion, ASM/GSM/T2T/PCA notices.
- `#16 BSE Circular Watcher`: SENSEX/BANKEX lot/expiry/fee updates & surveillance circulars.
- `#17 MCX Circular Watcher`: tender-period, energy-contract buffer, lot multiplier, and CTT updates.
- `#18 SEBI Circular Watcher`: margin/ELM, True-to-Label fee, algo/OTR, and CAS window regulatory circulars.
Compute canonical SHA-256 against `prior_sha256`; on mismatch, persist `DIFF_STAGED` in `autonomous_rule_updater_runs`, stage candidate rows in `historical_rule_change_events` (`status = 'STAGED_REVIEW'`), and emit a redacted `C12` `P1` alert carrying the source circular ID and effective date. Zero silent auto-mutation of live ledgers.

##### Context
Guarantees TrueFill detects future Indian regulatory and exchange rule revisions automatically within 24 hours without risking unverified live rule corruption.

##### Priority
`P0` (Completes the `18`-updater autonomous regulatory watchtower).

##### Dependencies
- `tf-p1-f14-t1` (`autonomous_rule_updater_runs` & `historical_rule_change_events`)
- `tf-p1-f7-t4` (Existing circular/holiday updater base & SSRF guard)
- `tf-p1-f13-t7` (Pure-Rust circular PDF draft extractor)

##### Predecessors
- `tf-p1-f14-t1`, `tf-p1-f7-t4`, `tf-p1-f13-t7`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse updaters::circular_watchers::tests::`

##### Activity Log
- `2026-12-29`: Leaf created adding NSE/BSE/MCX/SEBI watchers (`14 -> 18` updaters) with SHA-256 diff staging and `C12` P1 alerting.

##### Decisions
- Kept all `4` new watchers strictly behind Envoy `:3128` allowlist (`S8`) with `DIFF_STAGED` -> human-gated approval flow so spoofed or malformed PDFs cannot alter active margins, fees, or lot sizes.

---

#### `tf-p1-f14-t6` — Add Contiguous Safe Windows Verifier & 2021–2024 Cold B76 L5 Synthesis Parity Test

- **Bead ID:** `tf-p1-f14-t6`
- **Parent:** `tf-p1-f14`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C10, C13 (`crates/tf-rules/src/contiguous_windows.rs`, `crates/tf-lakehouse/tests/cold_b76_l5_parity.rs`)

##### Objective
Implement the `contiguous_trading_windows` verifier ensuring zero undetected rule/data discontinuities across 2021–2026 and prove cold 2021–2024 `1m` OHLCV on-the-fly Black-76 L5 synthesis parity within exact integer `Price(i64)` bounds and the `~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap) footprint.

##### Description
In `contiguous_windows.rs`, scan `bitemporal_contract_rules`, `bitemporal_fee_schedules`, `bitemporal_tax_rules`, `historical_rule_change_events`, and C13 coverage summaries to materialize maximal contiguous gap-free windows per `(exchange, instrument_key, rule_regime_tag)` into `contiguous_trading_windows` (flagging any missing day, rule break, or coexistence boundary explicitly). In `cold_b76_l5_parity.rs`, feed a deterministic 2021–2024 `1m` OHLCV + IV/spot golden fixture into the on-the-fly Black-76 L5 synthesizer (no persistent bloated L5 files on disk), asserting: (1) uncrossed monotonic 5-level books, (2) put-call parity within `<= 1 tick` (`500` `1e-4`), (3) deterministic identical output across repeated runs, (4) provenance strictly tagged `SYNTH_COLD_1M`, and (5) projected 5-year bootstrap `<= 29.5 GB` (`<= 45 GB` hard cap) + live annual `<= 15.5 GB/yr`.

##### Context
Exit-gate proof for Feature `tf-p1-f14`, enabling honest 5-year walk-forward backtests without storing bloated 2021–2024 raw tick archives.

##### Priority
`P0` (Exit-gate proof for `tf-p1-f14` and dependency for `tf-p2-f13-t8`).

##### Dependencies
- `tf-p1-f14-t2` (2021–2026 lot sizes)
- `tf-p1-f14-t3` (2021–2026 expiry shifts & fee/tax seed)
- `tf-p1-f14-t4` (2021–2026 F&O eligibility & exclusions)
- `tf-p1-f14-t5` (18 updaters)
- `tf-p1-f13-t6` (Storage v2 `DeltaTickDedup` & `ZSTD(19)`)

##### Predecessors
- `tf-p1-f14-t2`, `tf-p1-f14-t3`, `tf-p1-f14-t4`, `tf-p1-f14-t5`, `tf-p1-f13-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] CodeGraph checked for reuse (zero redundancy); implemented via `crates/*` helpers and `app-pools` matching exact component contracts
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-14` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests cover happy path + edge cases with zero warnings (`-D warnings`)
- [ ] Structured async logging, graceful errors, zero hardcoded secrets, and zero placeholder stubs (`unwrap`/`expect`/`panic` denied)
- [ ] `./scripts/check-all.sh` passes and clean commit is ready for Beads closure (no unapproved pushes)
- [ ] **Single Machine Verifier:** `cargo test -p tf-rules contiguous_windows::tests:: && cargo test -p tf-lakehouse --test cold_b76_l5_parity`

##### Activity Log
- `2026-12-29`: Leaf created for contiguous safe windows verification and cold 2021–2024 `1m` OHLCV Black-76 L5 synthesis parity test.

##### Decisions
- Tagged synthesized 2021–2024 depth books strictly lower-rank than `HIST_REAL`/`LIVE_REAL` so synthesis never overwrites captured broker ticks and stays inside the `<= 45 GB` local SSD cap.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P1_f1_c10_rules.md](P1_f1_c10_rules.md) | [P1_f13_segregated_ws_lanes_and_storage_v2.md](P1_f13_segregated_ws_lanes_and_storage_v2.md)
- **Downstream Consumer:** [P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md](../phase2/P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md) | [P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md](../phase4/P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md)
