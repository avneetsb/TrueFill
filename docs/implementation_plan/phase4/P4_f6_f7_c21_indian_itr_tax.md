# TrueFill Implementation Plan — Phase 4 (`tf-p4-f6`, `tf-p4-f7`): C21 Indian ITR Tax & `HG-07` (`m0019`/`m0020`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p4-f6, tf-p4-f7` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P4_F6["tf-p4-f6\n(Atomic Leaf Beads)"]
  TF_P4_F7["tf-p4-f7\n(Atomic Leaf Beads)"]
  TF_P4_F6 --> TF_P4_F7
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P4_F6 f0
  class TF_P4_F7 f1
```

---
### Feature `tf-p4-f6` — C21 `m0019` Schema, FIFO, Sec 112A & CSV Importer

#### `tf-p4-f6` — Build C21 Tax Schema, FIFO, CSV Importer

- **Bead ID:** `tf-p4-f6`
- **Parent:** `tf-p4`
- **Type:** `feature`
- **Estimated Effort:** `30 min` (6 atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** `C21` (`crates/tf-tax`, `crates/app-migrations`, `services/api-gateway`)

##### Objective
Deliver C21 `m0019` schema (8 tables with hard live-only/non-virtual guards), exact integer cross-broker `(pan_entity_id, isin)` FIFO matching, pre/post `2024-07-23` STCG/LTCG splitting with Sec 112A grandfathering, `round_half_even_i128` corporate action adjustments, the `50 MiB` broker CSV importer (`S4` route override), and golden FIFO/112A parity (`±₹1.00`).

##### Description
Establishes the exact integer (`Price(i64)` / `Paise(i64)` / `i128`, zero floats enforced by `ARCH-09`) Indian Income Tax accounting core consolidating `Dhan(1)`, `Zerodha(2)`, `Fyers(3)` live fills while physically blocking `PAPER`/`SHADOW`, `Sim=255`, and C02 virtual-netting fills.

##### Context
Grounded in [C21](../../spec/components/C21_indian_itr_tax_accounting.md) §2.1 (`FR-C21-01..02`, `FR-C21-08`), §6.1–6.3, [SUB-C21](../../spec/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) §1–2, and [API_DESIGN_AND_CONTRACTS.md](../../spec/pillars/API_DESIGN_AND_CONTRACTS.md) line 316 (`<= 50 MiB`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p3-f6-t6` (C08 `tf.ledger.tax.live_fills` stream), `tf-p1-f1-t6` (C10 `bitemporal_tax_rules`, `corporate_actions`, `symbol_lineage`, `grandfathered_fmv_20180131`); containment parent: `tf-p4`.

##### Predecessors
- `tf-p3-f8-t4`.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 6 leaves (`tf-p4-f6-t1..t6`) match `m0019` DDL, `SUB-C21` integer math, and `50 MiB` CSV import spec verbatim.
- [ ] **Safety & Lint Compliance:** `ARCH-02`, `ARCH-07` (`LIVE`/`!virtual` guards), and `ARCH-09` (zero `f32`/`f64` in accounting modules) pass.
- [ ] **No Reinvention:** Reuses `tf-core`, `csv 1.3`, `sha2 0.11`, `chrono-tz 0.10` (`Asia/Kolkata`), and `sea-orm-migration 2.0`.
- [ ] **Test & Contract Proof:** `m0019` `up -> down -> up`, `0 Paise` cost-conservation tests, `HTTP 413` over `50 MiB`, and golden FIFO/112A parity (`±₹1.00`) pass.
- [ ] **Clean Commit Readiness:** `git diff` scoped strictly to `crates/tf-tax/`, `m0019`, and tax import route.
- [ ] **Single Machine Verifier:** `cargo test -p tf-tax --all-targets && make check-migrations`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f6` from C21 & SUB-C21 specs.

##### Decisions
- None yet — append with `bd update tf-p4-f6 --append-notes "Decision: ..."`.

---

#### `tf-p4-f6-t1` — Add m0019 C21 eight-table Indian tax migration

- **Bead ID:** `tf-p4-f6-t1`
- **Parent:** `tf-p4-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C21` (`crates/app-migrations`)

##### Objective
Create `crates/app-migrations/src/m0019_tf_indian_itr_tax.rs` defining all 8 `tax_*` tables with `chk_tax_fills_live_only`, `chk_tax_fills_no_virtual_netting`, and `broker_id IN (1, 2, 3)`.

##### Description
Register reversible migration at `FACTORY_ANCHOR:migration_mods`/`migration_list` creating `tax_entities`, `tax_trade_fills` (hard constraints `chk_tax_fills_live_only CHECK (mode = 'LIVE')`, `chk_tax_fills_no_virtual_netting CHECK (is_virtual_netting = FALSE)`, `CHECK (broker_id IN (1, 2, 3))`, ISIN regex check for `EQ_DELIVERY`, `dedup_sha256 UNIQUE`), `tax_fifo_lots` (partial index `idx_tax_fifo_open WHERE remaining_qty > 0`), `tax_matched_disposals`, `tax_business_pnl`, `tax_business_expenses`, `tax_recon_diffs`, and `tax_fy_snapshots`.

##### Context
Exact DDL in [C21](../../spec/components/C21_indian_itr_tax_accounting.md) §6.3; registered in `crates/app-migrations/src/lib.rs`.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p1-f1-t6`, `tf-p3-f6-t6`; containment parent: `tf-p4-f6`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 8 `tax_*` tables, named constraints `chk_tax_fills_live_only` and `chk_tax_fills_no_virtual_netting`, and partial index `idx_tax_fifo_open` exist verbatim in `m0019`.
- [ ] **Safety & Lint Compliance:** `ARCH-07` and `cargo clippy -p app-migrations --all-targets -- -D warnings` pass.
- [ ] **No Reinvention:** Reuses `sea-orm-migration 2.0` helpers and `FACTORY_ANCHOR` registration.
- [ ] **Test & Contract Proof:** `make check-migrations` passes `up -> down -> up`; inserting `PAPER`, `is_virtual_netting = TRUE`, or `broker_id = 255` raises `SQLSTATE 23514`.
- [ ] **Clean Commit Readiness:** `git diff` limited to `crates/app-migrations/`.
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p app-migrations --test m0019_tax_live_only_guards`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f6-t1` from C21 §6.3.

##### Decisions
- None yet — append with `bd update tf-p4-f6-t1 --append-notes "Decision: ..."`.

---

#### `tf-p4-f6-t2` — Implement cross-broker PAN-ISIN FIFO lot matcher

- **Bead ID:** `tf-p4-f6-t2`
- **Parent:** `tf-p4-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C21` (`crates/tf-tax`)

##### Objective
Implement the `LiveFillOnly` newtype and cross-broker `(pan_entity_id, isin)` FIFO lot matcher in `crates/tf-tax/src/fifo.rs` with explicit `MISSING_OPENING_LOT` guard.

##### Description
Key open buy lots strictly by `(pan_entity_id, isin)` ordered `(buy_ts_utc ASC, fill_seq ASC)` spanning all 3 segment-locked brokers (`Dhan=1`, `Zerodha=2`, `Fyers=3`), allocate partial sale costs using `consume_fifo_tranche` (`0 Paise` conservation), reject `mode != LIVE` / `Sim=255` / `is_virtual_netting == true` in `LiveFillOnly::try_new`, and emit `MISSING_OPENING_LOT` into `tax_recon_diffs` on any sell quantity exceeding open lots (never inventing `₹0` cost).

##### Context
Grounded in [C21](../../spec/components/C21_indian_itr_tax_accounting.md) §2.1 (`FR-C21-01`, `FR-C21-02`), §4.1 (`PRE-C21-03`), and [SUB-C21](../../spec/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) §1.2–1.3.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f6-t1`; containment parent: `tf-p4-f6`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `LiveFillOnly` and `fifo.rs` match across brokers by `(pan_entity_id, isin)` and emit `MISSING_OPENING_LOT` on lot underflow.
- [ ] **Safety & Lint Compliance:** `ARCH-02`, `ARCH-07`, and `ARCH-09` (zero `f32`/`f64`) pass cleanly.
- [ ] **No Reinvention:** Reuses `tf-core::{Price, Paise, BrokerId, InstrumentKey}`.
- [ ] **Test & Contract Proof:** Unit tests cover buy-Zerodha/sell-Dhan cross-broker FIFO, partial-tranche `0 Paise` conservation, `LiveFillOnly` rejections, and `MISSING_OPENING_LOT` flagging.
- [ ] **Clean Commit Readiness:** `git diff` limited to `crates/tf-tax/`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-tax --test cross_broker_fifo_matcher`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f6-t2` from C21 `FR-C21-02`.

##### Decisions
- None yet — append with `bd update tf-p4-f6-t2 --append-notes "Decision: ..."`.

---

#### `tf-p4-f6-t3` — Implement pre-post 2024-07-23 STCG-LTCG splitter with Sec 112A

- **Bead ID:** `tf-p4-f6-t3`
- **Parent:** `tf-p4-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C21` (`crates/tf-tax`)

##### Objective
Implement date-versioned pre/post `2024-07-23` STCG/LTCG rate splitting via `C10::tax_rules_as_of(transfer_date)` plus exact Sec 112A grandfathering (`buy_date < 2018-02-01`) in `crates/tf-tax`.

##### Description
Split Schedule CG disposals across Union Budget windows (`<= 2024-07-22`: `15%` STCG / `10%` LTCG; `>= 2024-07-23`: `20%` STCG / `12.5%` LTCG; single aggregate `₹1,25,000` FY exemption applied higher-rate-first with chronological CA variance note; `15%` surcharge cap; `4%` cess), implement `sec_112a_unit_cost = max(actual_cost, min(fmv_2018_01_31, sale_price))` reading `C10::grandfathered_fmv_20180131`, and exclude STT strictly via `deductible_for_capital_gains()`.

##### Context
Grounded in [C21](../../spec/components/C21_indian_itr_tax_accounting.md) §2.1 (`FR-C21-02`, `FR-C21-05`), §6.2, and [SUB-C21](../../spec/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) §2.2–2.3.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f6-t2`, `tf-p1-f1-t6`; containment parent: `tf-p4-f6`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `grandfather_112a.rs` and rate splitter match `SUB-C21` Cases A/B/C and Walkthrough 3 (`₹1,31,410.50` exact) verbatim.
- [ ] **Safety & Lint Compliance:** `ARCH-09` (zero `f32`/`f64`) and `ARCH-02` pass.
- [ ] **No Reinvention:** Queries C10 `bitemporal_tax_rules` and `grandfathered_fmv_20180131` with zero hardcoded statutory rate tables.
- [ ] **Test & Contract Proof:** Unit tests verify `PRE-C21-01` date-gap abort, Cases A/B/C grandfathering, STT exclusion in CG, and `2024-07-23` mid-FY split.
- [ ] **Clean Commit Readiness:** `git diff` limited to `crates/tf-tax/`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-tax --test budget_2024_07_23_and_112a`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f6-t3` from SUB-C21 §2.2–2.3.

##### Decisions
- None yet — append with `bd update tf-p4-f6-t3 --append-notes "Decision: ..."`.

---

#### `tf-p4-f6-t4` — Implement corporate action rational adjuster in i128

- **Bead ID:** `tf-p4-f6-t4`
- **Parent:** `tf-p4-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C21` (`crates/tf-tax`)

##### Objective
Implement exact `round_half_even_i128` corporate-action lot transforms (`Split`, `Bonus`, `Demerger`, `Merger`, `SymbolRename`) in `crates/tf-tax/src/math.rs` and `src/fifo.rs`.

##### Description
Add `round_half_even_i128`, `consume_fifo_tranche`, and `split_demerger_cost` consuming `C10::corporate_actions` (`ratio_num`, `ratio_den`, `demerged_cost_bps`, `ex_date`) and `C10::symbol_lineage.entity_id`: preserve original `buy_date` on splits/demergers/mergers (Sec 47(vid)), set `buy_date = allotment_date` and `cost = 0` on bonus issues, and guarantee `0 Paise` aggregate cost drift.

##### Context
Grounded in [C21](../../spec/components/C21_indian_itr_tax_accounting.md) §2.1 (`FR-C21-02`), §6.2, and [SUB-C21](../../spec/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) §1.1, §1.3, and §2.1 (Walkthrough 1).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f6-t3`; containment parent: `tf-p4-f6`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 5 `CorporateActionTransform` variants implemented with `round_half_even_i128` matching `SUB-C21` §1.3 verbatim.
- [ ] **Safety & Lint Compliance:** `ARCH-09` (zero `f32`/`f64`) and `ARCH-02` pass.
- [ ] **No Reinvention:** Reuses `C10::corporate_actions` and `C10::symbol_lineage` rows directly.
- [ ] **Test & Contract Proof:** `SUB-C21` Walkthrough 1 (`2:1` split, `1:2` bonus, `3115 bps` demerger, rename, 4-slice sell) and `proptest` confirm **`0 Paise`** total cost drift across arbitrary splits/tranches.
- [ ] **Clean Commit Readiness:** `git diff` limited to `crates/tf-tax/`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-tax --test corporate_action_i128_conservation`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f6-t4` from SUB-C21 §1.3 & §2.1.

##### Decisions
- None yet — append with `bd update tf-p4-f6-t4 --append-notes "Decision: ..."`.

---

#### `tf-p4-f6-t5` — Implement 50 MiB broker tradebook CSV importer

- **Bead ID:** `tf-p4-f6-t5`
- **Parent:** `tf-p4-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C21` (`crates/tf-tax`, `services/api-gateway`)

##### Objective
Implement the normalized broker tradebook/contract-note CSV importer with SHA-256 deduplication, `> ₹1.00` diff detection, and the `50 MiB` route body-limit override (`S4`) on `POST /api/v1/tax/fy/{fy_label}/import-csv`.

##### Description
Parse `Dhan`, `Zerodha`, `Fyers`, and generic normalized CSV schemas in `crates/tf-tax/src/reconcile.rs` (AngelOne & Upstox pruned), compute `dedup_sha256`, flag discrepancies `abs(delta_paise) > 100` (`> ₹1.00`) in `tax_recon_diffs`, enforce `DefaultBodyLimit::max(50 * 1024 * 1024)` (`S4` override returning RFC 7807 `HTTP 413 Payload Too Large`, `code: "ERR_PAYLOAD_TOO_LARGE"`, pre-parse above `50 MiB`), validate `ISIN` (`^IN[A-Z0-9]{10}$`), and return `{ inserted, skipped_duplicates, new_diffs }`.

##### Context
Grounded in [C21](../../spec/components/C21_indian_itr_tax_accounting.md) §2.1 (`FR-C21-08`), §2.3 (`tax.import.max_csv_size_mib = 50`), §6.2, and [API_DESIGN_AND_CONTRACTS.md](../../spec/pillars/API_DESIGN_AND_CONTRACTS.md) line 316.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f6-t4`; containment parent: `tf-p4-f6`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `reconcile.rs` supports all 5 Indian brokers + generic CSV; `POST /api/v1/tax/fy/{fy_label}/import-csv` overrides body limit strictly to `50 MiB` (`S4`).
- [ ] **Safety & Lint Compliance:** `ARCH-06`, `ARCH-07`, and `ARCH-09` pass cleanly; malformed rows quarantine cleanly with zero panics.
- [ ] **No Reinvention:** Reuses pinned `csv 1.3`, `sha2 0.11`, and Axum `DefaultBodyLimit`.
- [ ] **Test & Contract Proof:** Uploading duplicate CSV yields `inserted = 0, skipped_duplicates = N`; `50 MiB + 1 B` returns `HTTP 413` pre-parse; `₹1.01` delta flags `AMOUNT_DIFF_GT_1INR`.
- [ ] **Clean Commit Readiness:** `make contracts` emits `0` drift for updated OpenAPI route.
- [ ] **Single Machine Verifier:** `cargo test -p tf-tax -p tf-api-gateway --test csv_importer_50mib`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f6-t5` from C21 `FR-C21-08` & API Pillar S4.

##### Decisions
- None yet — append with `bd update tf-p4-f6-t5 --append-notes "Decision: ..."`.

---

#### `tf-p4-f6-t6` — Verify golden FIFO Sec 112A parity within 1 INR

- **Bead ID:** `tf-p4-f6-t6`
- **Parent:** `tf-p4-f6`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C21` (`crates/tf-tax`)

##### Objective
Verify golden multi-broker FIFO, corporate-action, mid-FY Budget split, and Sec 112A fixtures match reference CA calculations within `±₹1.00` (`±100` paise) and complete `100,000` fills in `< 2.0 s`.

##### Description
Add `crates/tf-tax/tests/fifo_112a_golden.rs` (wired into `make parity`) asserting exact agreement with all `SUB-C21` Walkthroughs 1–3, cross-broker annual rounding `<= 100` paise, `Asia/Kolkata` FY boundary (`2025-03-31T18:29:59Z` -> `FY2024-25`, `2025-03-31T18:30:00Z` -> `FY2025-26`), and full `100,000`-fill FY recompute `< 2_000 ms`.

##### Context
Grounded in [C21](../../spec/components/C21_indian_itr_tax_accounting.md) §1.3, §2.2 (`NFR-C21-03`, `NFR-C21-04`), and [SCAFFOLD_INTEGRATION_GUIDE.md](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) (`make parity`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f6-t5`; containment parent: `tf-p4-f6`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** Golden fixtures cover `SUB-C21` Walkthroughs 1–3, IST FY midnight boundary, and `100,000`-fill benchmark.
- [ ] **Safety & Lint Compliance:** `ARCH-09` and `cargo clippy -p tf-tax --tests -- -D warnings` pass.
- [ ] **No Reinvention:** Reuses `chrono-tz 0.10` (`Asia/Kolkata`) and `criterion 0.8`.
- [ ] **Test & Contract Proof:** All assertions hold within `±100` paise (`0 Paise` cost drift) and `100,000`-fill rebuild finishes in `< 2_000 ms`.
- [ ] **Clean Commit Readiness:** Fixture CSVs compact and checked into `crates/tf-tax/fixtures/`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-tax --test fifo_112a_golden`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f6-t6` from C21 `NFR-C21-03`/`04`.

##### Decisions
- None yet — append with `bd update tf-p4-f6-t6 --append-notes "Decision: ..."`.

---

---

### Feature `tf-p4-f7` — C21 `m0020` Roles, ICAI/44AB/Loss/234B-C, CA ZIP, Drill 12 & `HG-07`

#### `tf-p4-f7` — Build C21 Roles, ICAI, CA ZIP, HG-07

- **Bead ID:** `tf-p4-f7`
- **Parent:** `tf-p4`
- **Type:** `feature`
- **Estimated Effort:** `25 min` (5 atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** `C21`, `C20` (`crates/app-migrations`, `crates/tf-tax`, `services/api-gateway`, `services/event-worker`, `crates/tf-chaos`)

##### Objective
Deliver `m0020` 4-role PostgreSQL RBAC (`tf_tax_role`, `tf_live_role`, `tf_paper_role`, `tf_autofactory_role`) plus `BRIN` indexes, ICAI turnover / Sec 44AB / 8-year loss set-off / Sec 234B-C estimator, TOTP FY lock (`409 ERR_TAX_UNRESOLVED_DIFFS`) with signed 8-file `app-io`/`rust_xlsxwriter` CA ZIP pack (`< 2 s`), live C20 Drill 12 verification, and operator gate `tf-p4-f7-d1` (`HG-07`).

##### Description
Finishes statutory ITR-3 business compliance, database least-privilege walls across the entire platform, one-click CA close automation, and end-to-end Drill 12 tax-purity proof.

##### Context
Grounded in [C21](../../spec/components/C21_indian_itr_tax_accounting.md) §2.1 (`FR-C21-03..08`), §6.2–6.4, [SUB-C21](../../spec/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) §2.4–2.5 & §3, [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) §4.1 & §4.4, and [C20](../../spec/components/C20_chaos_verification_harness.md) Drill 12.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f6-t6`, `tf-p2-f9-t12` (C20 Drill 12 harness); containment parent: `tf-p4`.

##### Predecessors
- None.

##### Impediments
- `tf-p4-f7-d1` (`HG-07`) requires legacy opening lots CSV and CA sign-off from the solo operator.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 5 leaves (`tf-p4-f7-t1..t4`, `tf-p4-f7-d1`) complete `m0020` RBAC/BRIN, statutory estimators, FY lock + 8-file CA ZIP, Drill 12 re-verification, and `HG-07`.
- [ ] **Safety & Lint Compliance:** `ARCH-07`, `ARCH-09`, and `cargo clippy` pass cleanly.
- [ ] **No Reinvention:** Reuses `app-io`, `rust_xlsxwriter 0.107.0`, `zip 9.10.1`, `app-auth`, and `app-audit`.
- [ ] **Test & Contract Proof:** 4-role negative SQL suite, `409 ERR_TAX_UNRESOLVED_DIFFS`, `< 2 s` 8-file ZIP SHA-256 verification, and C20 Drill 12 live pass.
- [ ] **Clean Commit Readiness:** `git diff` clean across migrations, tax crate, gateway, and chaos harness.
- [ ] **Single Machine Verifier:** `cargo test -p tf-tax --all-targets && make check-migrations`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f7` from C21 & Database Pillar specs.

##### Decisions
- None yet — append with `bd update tf-p4-f7 --append-notes "Decision: ..."`.

---

#### `tf-p4-f7-t1` — Add m0020 SQL roles with BRIN indexes migration

- **Bead ID:** `tf-p4-f7-t1`
- **Parent:** `tf-p4-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C21`, Platform DB (`crates/app-migrations`)

##### Objective
Add `tf_tax_role`, `tf_live_role`, `tf_paper_role`, `tf_autofactory_role` RBAC grants/revokes (including `oms_orders` RLS for `tf_paper_role`) and monotonic `BRIN` indexes in `m0020_tf_chaos_ui_and_sql_roles.rs`.

##### Description
Provision all 4 roles matching [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) §4.4 verbatim (`tf_tax_role` R/W on 8 `tax_*` tables, read-only filtered `oms_fills` & C10 views, `REVOKE DELETE` on `tax_fy_snapshots`; `tf_autofactory_role` hard `REVOKE ALL` on certs/OMS/kill/tax + `INSERT` on `promotion_dossiers` only; `tf_paper_role` RLS `mode = 'PAPER'` on `oms_orders`; `tf_live_role` no `DELETE` on ledgers/fills/certs/tax) plus `USING brin (ts_ns) WITH (pages_per_range = 32, autosummarize = on)` indexes on append-only logs.

##### Context
Grounded in [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) §4.1 & §4.4 (`m0020`).

##### Priority
`P0`

##### Dependencies
- Hard blockers: `tf-p4-f6-t6`, `tf-p4-f4-t1`, `tf-p4-f3-t1`; containment parent: `tf-p4-f7`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 4 SQL roles, RLS policies, explicit `REVOKE ALL` walls, and `BRIN` indexes (`pages_per_range = 32`) implemented reversibly in `m0020`.
- [ ] **Safety & Lint Compliance:** Zero superuser fallback paths; `cargo clippy -p app-migrations --all-targets -- -D warnings` exits `0`.
- [ ] **No Reinvention:** Reuses `sea-orm-migration 2.0` raw SQL role helpers cleanly inside `m0020`.
- [ ] **Test & Contract Proof:** Integration test connects as each role verifying `permission denied` across forbidden tables, RLS enforcement on `tf_paper_role`, and `pg_indexes` confirming `brin` access methods.
- [ ] **Clean Commit Readiness:** `git diff` limited to `m0020` and RBAC integration test.
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p app-migrations --test m0020_four_role_rbac_and_brin`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f7-t1` from Database Pillar §4.1 & §4.4.

##### Decisions
- None yet — append with `bd update tf-p4-f7-t1 --append-notes "Decision: ..."`.

---

#### `tf-p4-f7-t2` — Implement ICAI turnover, Sec 44AB, loss set-off, 234B-C estimator

- **Bead ID:** `tf-p4-f7-t2`
- **Parent:** `tf-p4-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C21` (`crates/tf-tax`, `services/event-worker`)

##### Objective
Implement ICAI turnover, Sec 44AB threshold alerting, statutory 8-year loss set-off/carry-forward, and quarterly Advance Tax plus Sec 234B/234C interest estimators in `crates/tf-tax`.

##### Description
Add `src/business.rs` (`SPECULATIVE_INTRADAY` vs `NON_SPECULATIVE_FNO_MCX`, ITM physical delivery booking, Sec 36(1)(xv) STT deduction allowed in BP, 2022 revised ICAI `sum(|pnl|)` plus legacy option-sale toggle, Sec 44AB `₹10 Cr` / `₹2-3 Cr` / `< 6%` checks emitting C12 `P1` at `80%`/`95%`/`100%`), `src/setoff.rs` (`STCL` 8y, `LTCL` 8y, `Speculative` 4y, `Non-Speculative` 8y, Sec 139(1) guard), and `src/advance_tax.rs` (`₹10,000` Sec 208 floor, `15%/45%/75%/100%` safe harbors `12%/36%`, post-installment CG proviso, Rule 119A rounding, 234B/234C).

##### Context
Grounded in [C21](../../spec/components/C21_indian_itr_tax_accounting.md) §2.1 (`FR-C21-03..06`), §6.2, and [SUB-C21](../../spec/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) §2.4–2.5.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f7-t1`; containment parent: `tf-p4-f7`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** `business.rs`, `setoff.rs`, and `advance_tax.rs` implement every formula matching `SUB-C21` Walkthroughs 4–5 verbatim (`0 Paise` double-counting on ITM physical delivery).
- [ ] **Safety & Lint Compliance:** `ARCH-09` (zero `f32`/`f64`) and `ARCH-02` pass.
- [ ] **No Reinvention:** Wires into C11 Lane 2 nightly job (`CheckpointCursor::TaxReconcile`) and C12 `tf.alerts.emit.p1`.
- [ ] **Test & Contract Proof:** Unit tests verify exact Walkthrough 4 turnover (`₹75k`/`₹4.3L`/`₹2L`/`₹1.1L`), Walkthrough 5 set-off (`-₹3L` carry-forward), and `₹1,850` (234C) + `₹2,000` (234B) = `₹3,850.00`.
- [ ] **Clean Commit Readiness:** `git diff` limited to `crates/tf-tax/` and `services/event-worker/`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-tax --test icai_44ab_setoff_234bc`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f7-t2` from SUB-C21 §2.4–2.5.

##### Decisions
- None yet — append with `bd update tf-p4-f7-t2 --append-notes "Decision: ..."`.

---

#### `tf-p4-f7-t3` — Implement FY lock with signed 8-file CA ZIP exporter

- **Bead ID:** `tf-p4-f7-t3`
- **Parent:** `tf-p4-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C21` (`crates/tf-tax`, `services/api-gateway`)

##### Objective
Implement TOTP-gated FY lock (returning `409 ERR_TAX_UNRESOLVED_DIFFS` on unresolved diffs) and the SHA-256 signed 8-file `app-io`/`rust_xlsxwriter` CA ZIP exporter (`< 2 s`) at `truefill_tax_{pan_masked}_{fy}_v{ver}.zip`.

##### Description
Add `crates/tf-tax/src/export.rs` generating files `01`–`07` (UTF-8 RFC 4180 CRLF CSV + optional formatted Excel workbook via `rust_xlsxwriter 0.107.0`) plus `08_reconciliation_diffs_and_sha256_manifest.json` sealing exact SHA-256 digests and C10 rules hash in `tax_fy_snapshots` + `app-audit`. Wire `POST /api/v1/tax/fy/{fy_label}/lock` (`X-TOTP-Code`, blocking with RFC 7807 `409 ERR_TAX_UNRESOLVED_DIFFS` if any `MISSING_OPENING_LOT` or unresolved `> ₹1` diff exists) and `GET /api/v1/tax/fy/{fy_label}/export-pack`.

##### Context
Grounded in [C21](../../spec/components/C21_indian_itr_tax_accounting.md) §2.1 (`FR-C21-08`), §6.2, §6.4, [SUB-C21](../../spec/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) §3, and [API_DESIGN_AND_CONTRACTS.md](../../spec/pillars/API_DESIGN_AND_CONTRACTS.md) §2.3 (`ERR_TAX_UNRESOLVED_DIFFS`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f7-t2`; containment parent: `tf-p4-f7`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 8 CA pack files match `SUB-C21` §3 column schemas verbatim; `POST .../lock` enforces `X-TOTP-Code` + `409 ERR_TAX_UNRESOLVED_DIFFS`.
- [ ] **Safety & Lint Compliance:** `ARCH-06`, `ARCH-09`, and `cargo clippy -p tf-tax -p tf-api-gateway --all-targets -- -D warnings` pass.
- [ ] **No Reinvention:** Reuses `app-io`, `rust_xlsxwriter 0.107.0`, `zip 9.10.1` (`deflate`), `sha2 0.11`, `app-auth`, and `app-audit`.
- [ ] **Test & Contract Proof:** Integration test verifies unresolved diff returns `409 ERR_TAX_UNRESOLVED_DIFFS`, clean FY locks immutably, ZIP contains all 8 files with matching SHA-256 manifest, and export finishes in `< 2_000 ms`.
- [ ] **Clean Commit Readiness:** `make contracts` emits `0` drift.
- [ ] **Single Machine Verifier:** `cargo test -p tf-tax -p tf-api-gateway --test fy_lock_and_ca_zip_export`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f7-t3` from SUB-C21 §3 & API Pillar §2.3.

##### Decisions
- None yet — append with `bd update tf-p4-f7-t3 --append-notes "Decision: ..."`.

---

#### `tf-p4-f7-t4` — Verify C20 Drill 12 against live m0019 schema

- **Bead ID:** `tf-p4-f7-t4`
- **Parent:** `tf-p4-f7`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C20`, `C21` (`crates/tf-chaos`)

##### Objective
Re-verify C20 Drill 12 (`d12_fifo_tax_paper_guard.rs`) against the live `m0019` PostgreSQL 17 schema and `tf_tax_role`.

##### Description
Run Drill 12 against ephemeral `compose.test.yaml` migrated through `m0020`, proving `PAPER`/`SHADOW`, `Sim=255`, and `is_virtual_netting = true` fills fail with `SQLSTATE 23514` (`0` leaked rows + C12 `P0` `TAX_PAPER_CONTAMINATION_ATTEMPT`), cross-broker `Zerodha=2` buy `100` @ `₹1,400` -> `2:1` split -> `Dhan=1` sell `120` @ `₹900` computes exact `₹24,000.00` STCG @ `20%` with `80` shares remaining @ `₹700`, and `0 Paise` deviation vs golden fixture.

##### Context
Grounded in [C20](../../spec/components/C20_chaos_verification_harness.md) §6.5 (Drill 12), [SUB-C21](../../spec/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md) §2.1, and [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) Phase 4 Gate 4.

##### Priority
`P0`

##### Dependencies
- Hard blockers: `tf-p4-f7-t3`, `tf-p2-f9-t12`; containment parent: `tf-p4-f7`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** Drill 12 binds directly to live `m0019` `tax_*` tables and `m0020` `tf_tax_role` (zero mocked SQL stubs).
- [ ] **Safety & Lint Compliance:** `ARCH-03` confirms `tf-chaos` remains excluded from all 9 production binaries; exit code `4` loopback guard active.
- [ ] **No Reinvention:** Reuses existing `bins/tf-chaos-runner` and `compose.test.yaml`.
- [ ] **Test & Contract Proof:** `tf-chaos-runner --drill 12` exits `0` with `0` paper/virtual leaks, `₹24,000.00` STCG @ `20%`, and `0 Paise` diff.
- [ ] **Clean Commit Readiness:** Ephemeral containers torn down cleanly (`-v`).
- [ ] **Single Machine Verifier:** `cargo run -p tf-chaos-runner -- --drill 12 --seed 20261227`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f7-t4` from C20 Drill 12 & Phase 4 Gate 4.

##### Decisions
- None yet — append with `bd update tf-p4-f7-t4 --append-notes "Decision: ..."`.

---

#### `tf-p4-f7-d1` — Supply HG-07 legacy opening lots CSV confirming CA review

- **Bead ID:** `tf-p4-f7-d1`
- **Parent:** `tf-p4-f7`
- **Type:** `decision`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C21` / Solo Operator + CA (`HG-07`)

##### Objective
Record operator upload of legacy opening equity lots CSV (including pre-`2018-02-01` lots) and CA confirmation of the first generated FY pack (`HG-07`).

##### Description
Human-in-the-loop compliance gate: operator supplies real pre-TrueFill demat opening holdings via `POST /api/v1/tax/fy/{fy_label}/import-csv` (clearing `MISSING_OPENING_LOT` checks), sets `tax_entities.ca_profile_confirmed_at`, and records CA sign-off on the first `truefill_tax_{pan_masked}_{fy}_v1.zip` export pack (`01`–`08`) reconciling within `±₹1.00` of broker annual tax P&L.

##### Context
Human gate `HG-07` implementing `PRE-C21-03`, `PRE-C21-06`, and compliance scope notice in [C21](../../spec/components/C21_indian_itr_tax_accounting.md) §1.1 & §4.1.

##### Priority
`P0`

##### Dependencies
- Hard blockers: `tf-p4-f7-t3`, `tf-p4-f7-t4`; containment parent: `tf-p4-f7`.

##### Predecessors
- None.

##### Impediments
- Blocked on real operator opening holdings CSV and external CA review; never fabricated or auto-closed.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** Legacy opening lots imported cleanly (`0` `MISSING_OPENING_LOT` diffs) and `tax_entities.ca_profile_confirmed_at IS NOT NULL`.
- [ ] **Safety & Lint Compliance:** Zero raw PAN or unencrypted CSV committed to git (only salted `pan_hash` in DB).
- [ ] **No Reinvention:** Uses production `import-csv` and `export-pack` APIs.
- [ ] **Test & Contract Proof:** First exported ZIP manifest SHA-256 matches `tax_fy_snapshots.export_manifest_sha256` and CA review note recorded.
- [ ] **Clean Commit Readiness:** Decision recorded via `bd update tf-p4-f7-d1 --append-notes "Decision: ..."`.
- [ ] **Single Machine Verifier:** `tf-cli tax export --fy "$FY_LABEL" --pan "$PAN_ENTITY_ID" --verify-lock`

##### Activity Log
- `2026-12-27`: Created human gate `tf-p4-f7-d1` (`HG-07`).

##### Decisions
- None yet — append with `bd update tf-p4-f7-d1 --append-notes "Decision: ..."`.

---

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P4_f8_f9_ui4_cockpit_and_golive](P4_f8_f9_ui4_cockpit_and_golive.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
