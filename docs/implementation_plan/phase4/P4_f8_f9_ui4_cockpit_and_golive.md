# TrueFill Implementation Plan — Phase 4 (`tf-p4-f8`, `tf-p4-f9`): UI v4 Cockpit, Release Gate & `HG-08`

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p4-f8, tf-p4-f9` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P4_F8["tf-p4-f8\n(Atomic Leaf Beads)"]
  TF_P4_F9["tf-p4-f9\n(Atomic Leaf Beads)"]
  TF_P4_F8 --> TF_P4_F9
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P4_F8 f0
  class TF_P4_F9 f1
```

---
### Feature `tf-p4-f8` — UI v4 `m0020` Tables, Views 8–10 & `60 fps` Visual QA

#### `tf-p4-f8` — Build UI v4 Tables, Views, Burst QA

- **Bead ID:** `tf-p4-f8`
- **Parent:** `tf-p4`
- **Type:** `feature`
- **Estimated Effort:** `25 min` (5 atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** `UI v4` (`ui/`, `crates/app-migrations`, `services/api-gateway`)

##### Objective
Deliver the 3 `m0020` UI tables (`ui_operator_preferences`, `ui_push_subscriptions`, `ui_saved_views`), **AI & Market Mood** (ML drift, regime affinity, strategy discovery funnel & shadow slots), **Tax & ITR** (ITR desk, TLH radar, CA ZIP download), **This Machine & Backup** (`host_probe` status, USB-C vault & optional Google Ultra 20 TB remote), and `60 fps` `500`-symbol conflation burst proof via `make ui-check` and `make visual-qa`.

##### Description
Completes the plain-English, non-technical React 19 + TypeScript 5 + Vite 6 + Tailwind v4 PWA cockpit (**zero `C01..C23` codes in UI strings**; styled from bundled `design/paper/` — `64` base boards expanded to **`102` Paper screens** in `tf-p4-f11`, high-detail plain-English progressive disclosure, `"6-Digit Phone Code (Authenticator App)"` — per `ADR-UI-04`/`ADR-UI-05`): `Home`, `Option Chain`, `Approvals & Alerts`, `Risk & Rules`, `Daily Tasks & Storage`, `Strategy Discovery`, `Trade Journal`, `AI & Market Mood`, `Live Promotions`, `Tax & ITR`, `Symbol Picker`, `This Machine & Backup`, and `Data Analytics` — with zero browser-side financial/risk/tax math, zero manual trade buttons, strict `NetworkOnly` Service Worker rules, and unbreakable Sticky Safety Header error isolation.

##### Context
Grounded in [UI_operator_command_center.md](../../spec/components/UI_operator_command_center.md) §2.1–2.2, §6.2–6.6, §10, and [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) Phase 4 Gate 5.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p3-f7-t4` (UI v3), `tf-p4-f2-t4` (ML APIs), `tf-p4-f3-t5` (Regime APIs), `tf-p4-f4-t4` (AutoFactory APIs), `tf-p4-f7-t3` (Tax APIs); containment parent: `tf-p4`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 5 leaves (`tf-p4-f8-t1..t5`) deliver `m0020` UI schema, Views 8 & 10, and `60 fps` / responsive QA.
- [ ] **Safety & Lint Compliance:** Strict TS (`noUncheckedIndexedAccess`, zero `any`), ESLint clean, zero browser financial math, and `0` secrets in `localStorage`/`sessionStorage`/`IndexedDB`.
- [ ] **No Reinvention:** Uses `openapi-fetch 0.17.0`, `lightweight-charts 5.4.0`, `ui/src/api/schema.d.ts` from `make contracts`, `@tanstack/react-virtual 3.15.4`, `vite-plugin-pwa 2.0.0`, and `shadcn/ui`.
- [ ] **Test & Contract Proof:** `make contracts` (`0` drift), `make ui-check`, and `make visual-qa` (`>= 60 fps`, `< 350 KiB` gzipped entry) pass.
- [ ] **Clean Commit Readiness:** `git diff` scoped to `m0020`, `services/api-gateway`, and `ui/`.
- [ ] **Single Machine Verifier:** `make contracts && make ui-check && make visual-qa`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f8` from UI specification.

##### Decisions
- None yet — append with `bd update tf-p4-f8 --append-notes "Decision: ..."`.

---

#### `tf-p4-f8-t1` — Add m0020 UI cockpit three-table migration

- **Bead ID:** `tf-p4-f8-t1`
- **Parent:** `tf-p4-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `UI v4` (`crates/app-migrations`)

##### Objective
Add the 3 UI cockpit tables (`ui_operator_preferences`, `ui_push_subscriptions`, `ui_saved_views`) to `crates/app-migrations/src/m0020_tf_chaos_ui_and_sql_roles.rs`.

##### Description
Implement reversible DDL matching [UI](../../spec/components/UI_operator_command_center.md) §6.3 verbatim: `ui_operator_preferences` (`default_mode IN ('PAPER', 'LIVE')`, `ws_conflation_ms BETWEEN 50 AND 1000`, `p0_audio_siren_enabled`, `colorblind_palette`, `pinned_underlyings`), `ui_push_subscriptions` (`auth_secret_enc BYTEA` OpenBao-encrypted, `ON DELETE CASCADE`), and `ui_saved_views` (`UNIQUE (operator_id, route_path, view_name)`).

##### Context
Grounded in [UI_operator_command_center.md](../../spec/components/UI_operator_command_center.md) §6.3 and [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0020`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f7-t1`; containment parent: `tf-p4-f8`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 3 UI tables and constraints match UI §6.3 verbatim in `m0020`.
- [ ] **Safety & Lint Compliance:** `cargo clippy -p app-migrations --all-targets -- -D warnings` exits `0`.
- [ ] **No Reinvention:** Reuses `sea-orm-migration 2.0` helpers cleanly inside `m0020`.
- [ ] **Test & Contract Proof:** `make check-migrations` passes `up -> down -> up` and rejects `ws_conflation_ms = 10` (`SQLSTATE 23514`).
- [ ] **Clean Commit Readiness:** `git diff` limited to `crates/app-migrations/`.
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p app-migrations --test m0020_ui_tables`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f8-t1` from UI §6.3.

##### Decisions
- None yet — append with `bd update tf-p4-f8-t1 --append-notes "Decision: ..."`.

---

#### `tf-p4-f8-t2` — Build ML drift with regime affinity UI views

- **Bead ID:** `tf-p4-f8-t2`
- **Parent:** `tf-p4-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `UI v4` (`ui/`)

##### Objective
Build **AI & Market Mood** ML drift and regime probability + Bayesian affinity heatmap panels inside lazy-loaded `ui/src/views/MlRegimeAutoFactory.tsx` (View 8 `/ml-autofactory`, shortcut `g 8`; plain-English UI labels, **zero `C01..C23` codes in UI strings**, `design/paper/` assets per `ADR-UI-04`/`ADR-UI-05`).

##### Description
Render Champion/Challenger shadow metrics, 10-bin PSI + Brier drift gauges with TOTP-gated `Clear Fallback` modal (`POST /api/v1/ml/models/{hash}/clear-fallback`), 6-Macro + 4-Intraday stacked area chart, `(Strategy x ML x Regime)` Bayesian Affinity heatmap, and BOCPD shock meter consuming `/api/v1/ml/*`, `/api/v1/regime/*`, and `1 s` WS `tf.regime.state`/`tf.ml.drift.alert` streams inside `WidgetErrorBoundary` wrappers.

##### Context
Grounded in [UI_operator_command_center.md](../../spec/components/UI_operator_command_center.md) §6.2 View 8 and §6.6.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f8-t1`, `tf-p4-f2-t4`, `tf-p4-f3-t5`, `tf-p3-f7-t4`; containment parent: `tf-p4-f8`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** ML Drift and Regime Affinity panels render strictly from typed `openapi-fetch 0.17.0` DTOs with zero client-side ML/regime math.
- [ ] **Safety & Lint Compliance:** Strict TS + ESLint clean; each chart isolated inside `WidgetErrorBoundary` leaving Sticky Kill Header active on forced throw.
- [ ] **No Reinvention:** Reuses `TotpConfirmModal`, `ConflatedStreamClient`, and `ui/src/api/schema.d.ts`.
- [ ] **Test & Contract Proof:** Vitest tests cover healthy/warn/fallback states, TOTP clear-fallback submission with `X-Idempotency-Key`, and forced widget crash containment.
- [ ] **Clean Commit Readiness:** `git diff` limited to `ui/src/views/` and associated tests.
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- MlRegimeAutoFactory`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f8-t2` from UI View 8 spec.

##### Decisions
- None yet — append with `bd update tf-p4-f8-t2 --append-notes "Decision: ..."`.

---

#### `tf-p4-f8-t3` — Build AutoFactory funnel with shadow slots UI view

- **Bead ID:** `tf-p4-f8-t3`
- **Parent:** `tf-p4-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `UI v4` (`ui/`)

##### Objective
Build **AI & Market Mood** / **Strategy Discovery** 7-stage AutoFactory Funnel, budget burn bars, ranked `<= 10` `PAPER_SHADOW` slots table, and independent `PAUSE AUTONOMY` toggle inside `ui/src/views/MlRegimeAutoFactory.tsx` (zero `C01..C23` codes in UI strings).

##### Description
Connect `GET /api/v1/autofactory/{status,shadow-slots}`, `GET /api/v1/autofactory/campaigns/{id}/funnel`, `PATCH /api/v1/autofactory/config` (showing RFC 7807 `422 ERR_BOUNDS_VIOLATION` cleanly), `POST /api/v1/autofactory/toggle` (backing Valkey `tf:autonomy_enabled` strictly independent of C19 Kill Switch), and `tf.autofactory.events` WS updates with clickable links into View 6/7/9.

##### Context
Grounded in [UI_operator_command_center.md](../../spec/components/UI_operator_command_center.md) §6.2 View 8 and [C17](../../spec/components/C17_autonomous_alpha_loop.md) §6.4.

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f8-t2`, `tf-p4-f4-t4`; containment parent: `tf-p4-f8`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** 7-stage funnel counts, nightly budget bars, `<= 10` shadow slot table, bounded budget editor, and `PAUSE AUTONOMY` master toggle wired end-to-end.
- [ ] **Safety & Lint Compliance:** Zero single-key mutation shortcuts; `PAUSE AUTONOMY` visually distinct from crimson C19 Kill Switch.
- [ ] **No Reinvention:** Reuses `openapi-fetch 0.17.0`, `WidgetErrorBoundary`, and existing layout primitives.
- [ ] **Test & Contract Proof:** Vitest confirms toggling `PAUSE AUTONOMY` dispatches `POST /api/v1/autofactory/toggle` with `X-CSRF-Token` + `X-Idempotency-Key` without tripping kill latch; `422` renders inline errors.
- [ ] **Clean Commit Readiness:** `git diff` scoped to `ui/src/views/`.
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- AutoFactoryFunnel`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f8-t3` from UI View 8 & C17 §6.4.

##### Decisions
- None yet — append with `bd update tf-p4-f8-t3 --append-notes "Decision: ..."`.

---

#### `tf-p4-f8-t4` — Build ITR Tax Desk, TLH radar, CA ZIP UI view

- **Bead ID:** `tf-p4-f8-t4`
- **Parent:** `tf-p4-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `UI v4` (`ui/`)

##### Objective
Build lazy-loaded **Tax & ITR** (`ui/src/views/ItrTaxDesk.tsx`, View 10 `/tax`, shortcut `g 0`, zero `C01..C23` codes in UI strings, `design/paper/` assets per `ADR-UI-04`/`ADR-UI-05`) covering STCG/LTCG KPIs, ICAI vs Sec 44AB gauge, Advance Tax schedule, March TLH Radar, 3-broker CSV recon diffs, TOTP FY lock, and 8-file CA ZIP download.

##### Description
Display strictly server-computed integer `Paise(i64)` values via `ui/src/format/money.ts` (`en-IN` lakh/crore grouping, zero tax math in TypeScript), wire `POST /api/v1/tax/fy/{fy}/import-csv` (with `beforeunload` guard and `50 MiB` `413` handling), `POST .../expenses`, `POST .../lock` (handling RFC 7807 `409 ERR_TAX_UNRESOLVED_DIFFS` by highlighting blocking `MISSING_OPENING_LOT` / `> ₹1` diff rows), and streaming `GET .../export-pack` download.

##### Context
Grounded in [UI_operator_command_center.md](../../spec/components/UI_operator_command_center.md) §6.2 View 10, §6.6, and §8.2 (`RACE-18`).

##### Priority
`P1`

##### Dependencies
- Hard blockers: `tf-p4-f8-t3`, `tf-p4-f7-t3`; containment parent: `tf-p4-f8`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All View 10 panels, CSV upload (`<= 50 MiB`), expense form, TOTP FY lock gate, and 8-file CA ZIP download match UI §6.2 View 10 verbatim.
- [ ] **Safety & Lint Compliance:** Strict TS + ESLint clean; zero `f64`/tax calculations inside `ui/src/views/ItrTaxDesk.tsx`; `money.ts` integer formatter used everywhere.
- [ ] **No Reinvention:** Reuses `TotpConfirmModal`, `money.ts`, and `openapi-fetch 0.17.0`.
- [ ] **Test & Contract Proof:** Vitest verifies `409 ERR_TAX_UNRESOLVED_DIFFS` highlights blocking rows and disables lock, `413` displays size limit cleanly, and `en-IN` formatting matches `12500050 -> ₹1,25,000.50`.
- [ ] **Clean Commit Readiness:** `git diff` scoped to `ui/src/views/ItrTaxDesk.tsx` and tests.
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- ItrTaxDesk`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f8-t4` from UI View 10 & `RACE-18`.

##### Decisions
- None yet — append with `bd update tf-p4-f8-t4 --append-notes "Decision: ..."`.

---

#### `tf-p4-f8-t5` — Verify 60 fps 500-symbol burst with ui-check visual-qa

- **Bead ID:** `tf-p4-f8-t5`
- **Parent:** `tf-p4-f8`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `UI v4` (`ui/`)

##### Objective
Verify sustained `>= 60 fps` under a `500`-symbol `10 Hz` conflated burst, `< 100 ms` Kill Switch dispatch, `< 350 KiB` cold gzipped bundle, `0` secrets in browser storage, and pass `make ui-check` plus `make visual-qa`.

##### Description
Run full UI verification matrix across Desktop (`1280px+`), iPad (`768x1024`), and Mobile PWA (`390x844`): Chromium trace confirming `>= 60 fps` (`p95 < 16.6 ms`, `< 300 MiB` JS heap) during 60 s `500`-symbol burst, `SafetyHeaderErrorBoundary` survival on forced child crash, `3,100 ms` `STALE DATA` ribbon trigger, `NetworkOnly` Service Worker test, and browser storage secret audit (`0` tokens).

##### Context
Grounded in [UI_operator_command_center.md](../../spec/components/UI_operator_command_center.md) §2.2 (`NFR-UI-01..06`), §10.1–10.5, and [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) Phase 4 Gate 5.

##### Priority
`P0`

##### Dependencies
- Hard blockers: `tf-p4-f8-t4`; containment parent: `tf-p4-f8`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All Playwright trace, responsive breakpoint, SW `NetworkOnly`, stale-data, and ErrorBoundary specs exist and execute cleanly.
- [ ] **Safety & Lint Compliance:** `make ui-check` (strict TS, ESLint, Vitest) passes with `0` warnings and `0` secrets in `localStorage`/`sessionStorage`/`IndexedDB`.
- [ ] **No Reinvention:** Reuses scaffold `Makefile` targets `make ui-check` and `make visual-qa`.
- [ ] **Test & Contract Proof:** `>= 60 fps` (`p95 < 16.6 ms`), `< 100 ms` p99 Kill dispatch, `< 350 KiB` initial gzipped bundle, `>= 44x44 px` pinned mobile `KILL` button, and `0` horizontal overflow across viewports.
- [ ] **Clean Commit Readiness:** No stray Playwright videos or temporary screenshots left untracked.
- [ ] **Single Machine Verifier:** `make ui-check && make visual-qa`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f8-t5` from UI §10 & Phase 4 Gate 5.

##### Decisions
- None yet — append with `bd update tf-p4-f8-t5 --append-notes "Decision: ..."`.

---

---

### Feature `tf-p4-f9` — Release Gate, Restore Drill, Smoke Test & `HG-08` Go-Live

#### `tf-p4-f9` — Execute Release Gate, Drills, HG-08

- **Bead ID:** `tf-p4-f9`
- **Parent:** `tf-p4`
- **Type:** `feature`
- **Estimated Effort:** `20 min` (4 atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** Platform Ops, `C20`, `C13`, `C18`, Solo Operator

##### Objective
Execute final production readiness gates (`make release-gate`, `make restore-drill`, `scripts/pre-market-smoke.sh`) and record explicit operator `HG-08` go-live approval for autonomous multi-strategy operation.

##### Description
Validates every compile-time, migration, contract, determinism/parity, 14-drill chaos, license, encrypted backup restoration, and pre-market operational check against the complete Phase 1–4 codebase immediately before closing `tf-p4`.

##### Context
Grounded in [SCAFFOLD_INTEGRATION_GUIDE.md](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) line 490 (`release-gate`), [RUST_ECOSYSTEM_AND_FEASIBILITY.md](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) line 341, [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) §5.4 (`make restore-drill`), and [CODING_PRACTICES_AND_REPO_STRUCTURE.md](../../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) line 137 (`pre-market-smoke.sh`).

##### Priority
`P0`

##### Dependencies
- Hard blockers: `tf-p4-f5-d1` (`HG-06`), `tf-p4-f7-d1` (`HG-07`), `tf-p4-f8-t5`; containment parent: `tf-p4`.

##### Predecessors
- None.

##### Impediments
- `tf-p4-f9-d1` (`HG-08`) requires explicit solo-operator go-live authorization.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 3 automated operational verifications (`tf-p4-f9-t1..t3`) pass and `HG-08` (`tf-p4-f9-d1`) is recorded.
- [ ] **Safety & Lint Compliance:** Zero failing checks across `ARCH-01..ARCH-13`, Clippy `-D warnings`, and `cargo deny check`.
- [ ] **No Reinvention:** Runs canonical `Makefile` and `scripts/` targets verbatim.
- [ ] **Test & Contract Proof:** Exit `0` quoted verbatim for `make release-gate`, `make restore-drill`, and `scripts/pre-market-smoke.sh --dry-run`.
- [ ] **Clean Commit Readiness:** Clean `git status` and archived scorecard JSON path logged.
- [ ] **Single Machine Verifier:** `make release-gate && make restore-drill && bash scripts/pre-market-smoke.sh --dry-run`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f9` release readiness feature.

##### Decisions
- None yet — append with `bd update tf-p4-f9 --append-notes "Decision: ..."`.

---

#### `tf-p4-f9-t1` — Execute make release-gate full suite

- **Bead ID:** `tf-p4-f9-t1`
- **Parent:** `tf-p4-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** Platform Release Gate (`Makefile`, `C20`)

##### Objective
Execute `make release-gate` covering `check`, `check-migrations`, `contracts`, `parity`, `chaos` (**`20/20` drills `D01..D20`**), and `cargo deny check` with exit code `0`.

##### Description
Run full blocking release gate against clean workspace state, verifying `m0007..m0024` round-trip (**`18` migrations, `120` tables**), `0` OpenAPI drift, 500k-event 3-mode WAL determinism + Metal/CPU parity + 20-cut causality, all **`20` C20 chaos drills (`D01..D20`, `< 240 s`)**, `ARCH-01..ARCH-14`, and `deny.toml` free-OSS license compliance (`burn-tch`/`burn-flex`/`gemm-f16`/`pyo3`/`openssl-sys` absent). Record `artifacts/chaos/<run_id>/scorecard.json`.

##### Context
Grounded in [SCAFFOLD_INTEGRATION_GUIDE.md](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) line 490 and [RUST_ECOSYSTEM_AND_FEASIBILITY.md](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) line 341.

##### Priority
`P0`

##### Dependencies
- Hard blockers: `tf-p4-f5-d1`, `tf-p4-f7-d1`, `tf-p4-f8-t5`; containment parent: `tf-p4-f9`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 6 sub-gates (`check`, `check-migrations`, `contracts`, `parity`, `chaos`, `cargo deny check`) execute end-to-end with zero skipped tests.
- [ ] **Safety & Lint Compliance:** `ARCH-01..ARCH-14` and `cargo clippy --workspace --all-targets -- -D warnings` exit `0`.
- [ ] **No Reinvention:** Runs repository's canonical `make release-gate` target directly.
- [ ] **Test & Contract Proof:** `chaos_scorecards` / `scorecard.json` records `overall_status = "PASS"`, `drills_passed = 20`, `ci_exit_code = 0`, `pnl_diff_paise = 0`.
- [ ] **Clean Commit Readiness:** `git status` clean with zero untracked build artifacts.
- [ ] **Single Machine Verifier:** `make release-gate && cargo deny check`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f9-t1` for final release gate execution.

##### Decisions
- None yet — append with `bd update tf-p4-f9-t1 --append-notes "Decision: ..."`.

---

#### `tf-p4-f9-t2` — Execute make restore-drill encrypted backup verification

- **Bead ID:** `tf-p4-f9-t2`
- **Parent:** `tf-p4-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C13`, Platform DB (`Makefile`)

##### Objective
Execute `make restore-drill` verifying encrypted `rclone crypt` PostgreSQL 17 and Parquet partition restoration with exact row-count, schema, and `blake3 1.8.9` checksum parity.

##### Description
Pull latest encrypted `pg_dump` (`tf_crypt:truefill-pg/`) and random sealed Parquet partition (`tf_crypt:truefill-lakehouse/`) from `usb_vault_crypt` (or optional Google Ultra 20 TB `gdrive_ultra_crypt`) into isolated ephemeral containers, validate `m0007..m0023` schema parity and checksums across `tax_fy_snapshots`, `promotion_certificates`, `registry_global_counters`, `bitemporal_tax_rules`, and `decision_ledger`, record pass result in `offsite_restore_drills` and `app-audit`, and tear down ephemeral resources.

##### Context
Grounded in [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) §5.4 (`make restore-drill`, `03:00` / `03:30 IST` weekly Sunday drill).

##### Priority
`P0`

##### Dependencies
- Hard blockers: `tf-p4-f9-t1`; containment parent: `tf-p4-f9`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** Both PostgreSQL encrypted dump restore and Parquet BLAKE3 partition restore execute against isolated ephemeral targets.
- [ ] **Safety & Lint Compliance:** Encryption keys fetched strictly from OpenBao (`secret/truefill/lakehouse/rclone_crypt`); zero plaintext secrets written to logs or disk.
- [ ] **No Reinvention:** Runs canonical `make restore-drill` without ad-hoc backup scripts.
- [ ] **Test & Contract Proof:** `0` checksum mismatches across critical PG tables and Parquet footer/row-count/BLAKE3; `offsite_restore_drills` records `PASS`.
- [ ] **Clean Commit Readiness:** Ephemeral restore container removed cleanly.
- [ ] **Single Machine Verifier:** `make restore-drill`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f9-t2` from Database Pillar §5.4.

##### Decisions
- None yet — append with `bd update tf-p4-f9-t2 --append-notes "Decision: ..."`.

---

#### `tf-p4-f9-t3` — Execute pre-market-smoke.sh dry-run verification

- **Bead ID:** `tf-p4-f9-t3`
- **Parent:** `tf-p4-f9`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** Platform Ops (`scripts/pre-market-smoke.sh`)

##### Objective
Execute `scripts/pre-market-smoke.sh --dry-run` confirming C10 calendar coverage, OpenBao unseal status, Envoy static-IP egress allowlist, Valkey dual-pool health, and OOB kill-path reachability.

##### Description
Run full dry-run pre-market readiness verification covering `C10::calendar_as_of(today)` presence (`PRE-C06-04`), OpenBao seal/transit key health, Envoy egress proxy allowlist (`egress:3128`), `api-gateway:3000`, `ml-service:3001`, `ui:8080` (`nginx`), `truefill-redis-safety` (`noeviction`) headroom, `OPTIONS /oob-kill/health` `< 20 ms` loopback reachability to `127.0.0.1:9199`, and `launchd`/Docker service probes without placing any broker orders.

##### Context
Grounded in [CODING_PRACTICES_AND_REPO_STRUCTURE.md](../../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) line 137 (`scripts/pre-market-smoke.sh`) and [UI](../../spec/components/UI_operator_command_center.md) `PRE-UI-03`.

##### Priority
`P0`

##### Dependencies
- Hard blockers: `tf-p4-f9-t2`; containment parent: `tf-p4-f9`.

##### Predecessors
- None.

##### Impediments
- None known.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** Every readiness probe in `scripts/pre-market-smoke.sh --dry-run` executes cleanly with zero orders placed.
- [ ] **Safety & Lint Compliance:** Non-interactive shell flags only; zero secrets echoed in stdout/stderr.
- [ ] **No Reinvention:** Reuses repository's canonical `scripts/pre-market-smoke.sh`.
- [ ] **Test & Contract Proof:** Exit `0` with green checks for C10 calendar, OpenBao, Envoy egress, dual Valkey pools, and `< 20 ms` `/oob-kill/health`.
- [ ] **Clean Commit Readiness:** `git status` clean after dry-run.
- [ ] **Single Machine Verifier:** `bash scripts/pre-market-smoke.sh --dry-run`

##### Activity Log
- `2026-12-27`: Created `tf-p4-f9-t3` from Coding Pillar line 137.

##### Decisions
- None yet — append with `bd update tf-p4-f9-t3 --append-notes "Decision: ..."`.

---

#### `tf-p4-f9-d1` — Approve HG-08 autonomous multi-strategy go-live release

- **Bead ID:** `tf-p4-f9-d1`
- **Parent:** `tf-p4-f9`
- **Type:** `decision`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** Solo Operator (`HG-08`), `C17`, `C18`, `C19`

##### Objective
Record final operator go-live authorization (`HG-08`) enabling autonomous multi-strategy operation with `autonomy_enabled` opt-in decision and C18-certified live allocations.

##### Description
Final Phase 4 human gate: after reviewing quoted green outputs from `tf-p4-f9-t1` (`make release-gate`), `tf-p4-f9-t2` (`make restore-drill`), `tf-p4-f9-t3` (`scripts/pre-market-smoke.sh --dry-run`), `HG-06`, and `HG-07`, operator explicitly authorizes autonomous multi-strategy production operation and records whether `autofactory_config.autonomy_enabled` transitions from default `false` to `true` (audited in `app-audit`).

##### Context
Final sovereign control gate `HG-08` completing Phase 4 in [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) and preserving TrueFill's solo-operator capital sovereignty principle.

##### Priority
`P0`

##### Dependencies
- Hard blockers: `tf-p4-f9-t1`, `tf-p4-f9-t2`, `tf-p4-f9-t3`; containment parent: `tf-p4-f9`.

##### Predecessors
- `tf-p4-f5-d1` (`HG-06`), `tf-p4-f7-d1` (`HG-07`).

##### Impediments
- Blocked on explicit solo-operator authorization; never auto-approved.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** Go-live decision, initial `autonomy_enabled` state, and verified `scorecard.json` / backup drill IDs recorded in `app-audit` and bead notes.
- [ ] **Safety & Lint Compliance:** `tf-cli certs verify --check-openbao` passes and C19 Kill Switch latch verified armed/healthy (`KILLED == false` only after explicit readiness check).
- [ ] **No Reinvention:** Uses standard `/api/v1/autofactory/toggle` and `tf-cli` operational commands.
- [ ] **Test & Contract Proof:** Quoted final green outputs from `tf-p4-f9-t1..t3` attached to decision note.
- [ ] **Clean Commit Readiness:** `bd update tf-p4-f9-d1 --append-notes "Decision: ..."` finalized and Phase 4 epic `tf-p4` ready to close.
- [ ] **Single Machine Verifier:** `tf-cli status --verify-live-readiness`

##### Activity Log
- `2026-12-27`: Created final human gate `tf-p4-f9-d1` (`HG-08`).

##### Decisions
- None yet — append with `bd update tf-p4-f9-d1 --append-notes "Decision: ..."`.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P4_f6_f7_c21_indian_itr_tax](P4_f6_f7_c21_indian_itr_tax.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
