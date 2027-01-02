# TrueFill Implementation Plan — Phase 4 (`tf-p4-f11`): Exhaustive UI Permutations (`102` Screens) & Zero-Manual-Trade Enforcement

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p4-f11` (OpenAPI 3.1 routes for all `38` new UI permutations + automated contract test rejecting `POST /api/v1/orders/manual`; UI shell upgrade stripping every manual trade button/ticket across Option Chain/Approvals/Home & wiring `08:45 IST` pre-market risk & CAS lockout banners; Trade Journal 13-screen permutation suite; Top-20 Conviction Queue, Pre-Market Risk Sheet, Contiguous Windows & Rate-Limit Governor, Autonomous 5-Yr Rules Ledger views; Data Analytics 5-Yr Coverage & 4-Lane WS Health, Symbol Picker Exclusions & F&O History, Speculative vs Non-Speculative Tax & AIS/TIS views; and Mobile/Tablet 8-screen responsive suite + Playwright E2E + visual regression matching all **`102` Paper screens** + `design/paper/README.md` sync).

## Module Feature Flow

```mermaid
flowchart LR
  T1["t1: 38 New OpenAPI 3.1\nRoutes & No-Manual Test"]
  T2["t2: UI Shell Upgrade &\nPre-Market/CAS Banners"]
  T3["t3: Trade Journal\n13-Screen Permutations"]
  T4["t4: Top-20, Risk Sheet,\nRate-Limit & 5-Yr Rules"]
  T5["t5: 5-Yr Analytics, Excl.,\nSpeculative Tax & AIS/TIS"]
  T6["t6: Mobile/Tablet 8-Screen\nE2E & 102 Paper Screens"]

  T1 --> T2 --> T3 --> T6
  T2 --> T4 --> T6
  T2 --> T5 --> T6

  classDef api fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef shell fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef view fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef qa fill:#f3e8ff,stroke:#7e22ce,stroke-width:2px,color:#581c87

  class T1 api
  class T2 shell
  class T3,T4,T5 view
  class T6 qa
```

---
### Feature `tf-p4-f11` — Deliver Exhaustive UI Permutations (`102` Screens) & Zero-Manual-Trade Enforcement

#### `tf-p4-f11` — Build UI Exhaustive Permutations and No Manual Trade

- **Bead ID:** `tf-p4-f11`
- **Parent:** `tf-p4`
- **Type:** `feature`
- **Estimated Effort:** `~30 min` (`6` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** UI, C01, C03, C08, C10, C16, C21, C22, C23 (`services/api-gateway`, `ui/src/*`, `design/paper/README.md`)

##### Objective
Expose OpenAPI 3.1 API contracts for all `38` new operator UI permutations, remove every manual order-entry button/ticket/route across the application (`POST /api/v1/orders/manual` rejected by contract test & `ARCH-14`), deliver the complete plain-English React 19 UI suite covering Journal 13-screen permutations, Top-20 Conviction Queue, `08:45 IST` Pre-Market Risk Sheet, Contiguous Windows, Rate-Limit Governor, Autonomous 5-Yr Rules Ledger, 5-Yr Coverage & 4-Lane WS Health, Symbol Exclusions & F&O History, Speculative vs Non-Speculative Tax & AIS/TIS reconciliation, and the 8-screen Mobile/Tablet responsive suite — verified visually against all **`102` Paper screens** with `design/paper/README.md` synced.

##### Description
Brings TrueFill's Operator Command Center from `64` initial Paper boards to the full `102`-screen specification (`+38` permutation screens covering every period/grouping/counterfactual/exclusion/risk/regulatory/tax/responsive state) with zero internal `C01..C23` codes exposed to users and zero discretionary manual trade buttons anywhere in the DOM or API surface. Every numeric field renders strictly from typed OpenAPI integer DTOs (`Paise(i64)` / `Price(i64)` / `bps`) with zero trading or risk calculations in TypeScript.

##### Context
Grounded in [UI Operator Command Center](../../spec/components/UI_operator_command_center.md), [API_DESIGN_AND_CONTRACTS.md](../../spec/pillars/API_DESIGN_AND_CONTRACTS.md), [design/paper/README.md](../../design/paper/README.md), [P1_f14](../phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md), [P2_f13](../phase2/P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md), [P4_f8_f9](P4_f8_f9_ui4_cockpit_and_golive.md), and [P4_f10](P4_f10_closed_loop_rl_ope_and_tax_complete.md).

##### Priority
`P0` (Required final UI parity, zero-manual-trade guarantee, and `102`-screen visual verification before `HG-08` go-live).

##### Dependencies
- `tf-p2-f13` (`IntradayMisOrder`, `ARCH-14`, `08:45 IST` risk plan, CAS gate, Top-20 queue, rate-limit simulator)
- `tf-p4-f10` (Closed-loop RL learnings, DR-OPE, PAN partitioning, AIS/TIS JSON reconciliation)
- `tf-p4-f8` (UI v4 base Views 8–10, `60 fps` 500-symbol burst QA harness)

##### Predecessors
- `tf-p2-f13`, `tf-p4-f10`, `tf-p4-f8`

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
- [ ] **Single Machine Verifier:** `make contracts && cargo test -p tf-api-gateway no_manual_trade && make ui-check && make visual-qa`

##### Activity Log
- `2026-12-29`: Feature bead `tf-p4-f11` created with 6 atomic leaves `tf-p4-f11-t1..t6` (`38` new permutations, zero manual trade enforcement, Journal 13-screen suite, Top-20/Risk/Rules/Rate-Limit views, Tax/Exclusions/Coverage views, Mobile/Tablet 8-screen E2E & `102` Paper screens sync).

##### Decisions
- Enforced zero manual trade buttons/routes across both OpenAPI contract tests (`404`/`405` on `POST /api/v1/orders/manual`) and Playwright DOM assertions (only `EMERGENCY STOP` flatten/halt remains operator-triggerable).

---

#### `tf-p4-f11-t1` — Add OpenAPI 3.1 Routes for 38 Permutations & Zero-Manual-Trade Contract Test

- **Bead ID:** `tf-p4-f11-t1`
- **Parent:** `tf-p4-f11`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01, C03, C08, C10, C21, C22, C23 (`services/api-gateway/src/routes/*`, `services/api-gateway/tests/no_manual_trade_contract.rs`)

##### Objective
Register typed OpenAPI 3.1 read/query routes backing all **`38` new UI permutations** via `observe_router` (`ARCH-06`), regenerate TypeScript SDK via `make contracts`, and add an automated contract test asserting `POST /api/v1/orders/manual` (and any discretionary manual-order alias) is strictly absent and rejected.

##### Description
Expose paginated, zero-secret (`RedactedText`) OpenAPI 3.1 handlers for:
- **Journal permutations:** daily/weekly/monthly/yearly (FY & Calendar toggles), 8-axis groupings (broker, strategy, symbol, segment, mood, day-hour, playbook, tag), per-trade counterfactual timing, model-vs-strategy comparison, and RL learning snapshots.
- **Pre-Market Risk, Top-20 & Governor:** `GET /api/v1/risk/premarket-plan`, `GET /api/v1/allocation/top20-queue`, `GET /api/v1/rules/contiguous-windows`, `GET /api/v1/rates/governor-audit`, `GET /api/v1/rules/autonomous-ledger`.
- **Coverage, Exclusions & Tax:** `GET /api/v1/analytics/coverage-5yr`, `GET /api/v1/screener/exclusions-history`, `GET /api/v1/tax/speculative-breakdown`, and `GET /api/v1/tax/ais-tis-reconciliation`.
In `no_manual_trade_contract.rs`, dump OpenAPI JSON, assert zero paths matching `manual.*order` / `place-manual` / `quick-trade`, and send live test requests to `POST /api/v1/orders/manual` asserting strict rejection (`404`/`405`) plus `ARCH-14` parity.

##### Context
Guarantees `0` drift between backend DTOs and frontend `openapi-fetch` clients while mathematically verifying zero manual order API surface.

##### Priority
`P0` (Blocks `tf-p4-f11-t2..t6`).

##### Dependencies
- `tf-p2-f13-t3` (`IntradayMisOrder` & `ARCH-14`)
- `tf-p2-f13-t6` (Top-20 conviction queue API DTOs)
- `tf-p2-f13-t7` (Unified rate-limit audit snapshots)
- `tf-p1-f14-t5` (18-updater autonomous rules ledger)
- `tf-p4-f10-t7` (Closed-loop RL REST endpoints)

##### Predecessors
- `tf-p2-f13-t3`, `tf-p2-f13-t6`, `tf-p2-f13-t7`, `tf-p1-f14-t5`, `tf-p4-f10-t7`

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
- [ ] **Single Machine Verifier:** `make contracts && cargo test -p tf-api-gateway --test no_manual_trade_contract`

##### Activity Log
- `2026-12-29`: Leaf created adding OpenAPI 3.1 routes for all 38 new UI permutations and automated zero-manual-trade contract test.

##### Decisions
- Enforced strict read-only query semantics on all 38 permutation routes so UI inspection screens never introduce mutation paths into OMS or risk state.

---

#### `tf-p4-f11-t2` — Upgrade UI Shell (Remove Manual Trade Buttons & Wire Pre-Market/CAS Banners)

- **Bead ID:** `tf-p4-f11-t2`
- **Parent:** `tf-p4-f11`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** UI (`ui/src/shell/*`, `ui/src/views/OptionChain.tsx`, `ui/src/views/Approvals.tsx`, `ui/src/views/Home.tsx`)

##### Objective
Audit and remove every manual trade button, order ticket, or `Buy Call` / `Sell Call` quick-action across **Option Chain**, **Approvals**, and **Home**, and wire live `08:45 IST` pre-market risk-plan status and **CAS lockout** banners into the sticky `SafetyHeader` shell.

##### Description
Replace any manual order-entry controls with read-only analytical inspection panels (*"Automated Only — Intraday MIS"* badge), keeping only operator governance approvals (`6-Digit Phone Code (Authenticator App)` for promotions/rule-diff approvals) and `EMERGENCY STOP` kill/flatten. Add two real-time shell banners sourced from `premarket-plan` and `cas_gate` WebSocket/REST streams:
1. **`08:45 IST` Pre-Market Risk Banner:** displays live per-broker derivation status (`DERIVED` / `STALE_FAIL_CLOSED` per Zerodha/Dhan/Fyers) and remaining daily loss headroom.
2. **CAS Window Lockout Banner:** displays clear plain-English countdown when exchange Call/Closing Auction lockouts pause new openings, alongside upcoming `15:00` / `15:05` / `22:55 IST` auto-flat timers.

##### Context
Aligns the live operator UI strictly with TrueFill's autonomous, zero-manual-order, intraday-`MIS`-only architecture.

##### Priority
`P0` (Mandatory UI safety cleanup gating `tf-p4-f11-t3..t6`).

##### Dependencies
- `tf-p4-f11-t1` (OpenAPI routes & no-manual contract test)
- `tf-p4-f8-t2` (UI v4 base view shell)

##### Predecessors
- `tf-p4-f11-t1`, `tf-p4-f8-t2`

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
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- shell_no_manual_trade`

##### Activity Log
- `2026-12-29`: Leaf created removing manual trade buttons/tickets across Option Chain/Approvals/Home and wiring `08:45 IST` pre-market risk & CAS lockout banners.

##### Decisions
- Preserved plain-English zero-jargon labels (no `C01..C23`, `RACE-*`, or `ADR-*` identifiers rendered in visible user copy).

---

#### `tf-p4-f11-t3` — Build Trade Journal 13-Screen Permutation Suite

- **Bead ID:** `tf-p4-f11-t3`
- **Parent:** `tf-p4-f11`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** UI, C08 (`ui/src/views/journal/*`)

##### Objective
Implement the complete **13-screen Trade Journal permutation suite** covering Daily/Weekly/Monthly/Yearly (`FY` + Calendar toggles), Broker/Strategy/Symbol/Mood/Day-Hour/Playbook groupings, Per-Trade Counterfactuals, Model vs Strategy comparisons, and RL Learnings evolution views.

##### Description
Wire modular lazy-loaded sub-views using shared `ChartCard`, `DataTableFrame`, `SegmentedControl`, `DateRangePicker`, `SelectDropdown`, and `TooltipPopover` components consuming `make contracts` typed DTOs:
1. Period rollups: Daily, Weekly, Monthly, Yearly (`FY` Apr–Mar and Calendar Jan–Dec toggle).
2. Grouping breakdowns: Broker, Strategy, Symbol, Market Mood, Day-of-Week × Hour heatmap, Playbook/Tag.
3. Deep inspection: Per-Trade Counterfactuals (`+5m..Expiry`, entry/exit earlier vs later rupees), Model vs Strategy side-by-side table, and RL Learnings timeline showing `DR-OPE` 95% LCB & `ECE <= 0.04` gates.
Preserve null `"—"` handling, Indian Rupee `tnum` formatting (`Paise(i64)`), zero-paise fee/slippage waterfall display, and virtualized scrolling (`@tanstack/react-virtual 3.15.4`).

##### Context
Delivers the core analytical learning loop for the solo operator across every historical timeframe and execution dimension.

##### Priority
`P1` (Core `13`-screen subset of the `102` Paper screens).

##### Dependencies
- `tf-p4-f11-t1` (Journal permutation OpenAPI routes)
- `tf-p4-f11-t2` (Upgraded UI shell)
- `tf-p4-f10-t7` (Closed-loop RL REST endpoints)

##### Predecessors
- `tf-p4-f11-t1`, `tf-p4-f11-t2`, `tf-p4-f10-t7`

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
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- journal_permutations`

##### Activity Log
- `2026-12-29`: Leaf created for Trade Journal 13-screen permutation suite.

##### Decisions
- Reused existing 20 shared components from `design/paper/components/` with zero custom un-tokenized styles.

---

#### `tf-p4-f11-t4` — Build Top-20 Queue, Pre-Market Risk Sheet, Rate-Limit Governor & 5-Yr Rules Views

- **Bead ID:** `tf-p4-f11-t4`
- **Parent:** `tf-p4-f11`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** UI, C03, C10, C16 (`ui/src/views/risk/*`, `ui/src/views/rules/*`)

##### Objective
Deliver plain-English operator views for the **Top-20 Conviction Queue**, **`08:45 IST` Pre-Market Risk Sheet**, **Contiguous Trading Windows & Rate-Limit Governor**, and **Autonomous 5-Year Rules Ledger** (showing all `18` watchers & SHA-256 staged diffs).

##### Description
Build four focused panels wired strictly to typed read-only APIs:
1. **Top-20 Conviction Queue:** decreasing-conviction table (`rank 1..20`) per broker showing market mood tag, allocated margin rupees, short-margin rule badge (`+2%` expiry ELM, `0` calendar benefit, `20%` EQ floor, MCX tender buffer), and skip reason (`SKIPPED_MARGIN`, `SKIPPED_RULE`).
2. **Pre-Market Risk Sheet (`08:45 IST`):** live cash vs collateral `50:50` split, daily loss cap, deployable rupees, and `STALE_FAIL_CLOSED` broker isolation alerts.
3. **Contiguous Windows & Rate-Limit Governor:** gap-free historical rule regimes (`2021–2026`) alongside live Zerodha/Dhan/Fyers `< 10/s` token usage, `80%` 3-strike meter, and `OTR 35:1` headroom gauges across Backtest/ML/Paper/Live.
4. **Autonomous 5-Year Rules Ledger:** chronological timeline of lot sizes, multi-lot coexistence, Nov 2024/Sep 2025 expiry shifts, Budget 2023/2024/2026 STT/CTT/True-to-Label updates, and `18`-updater `STAGED_REVIEW` diff drawer with TOTP approval link.

##### Context
Surfaces every new Phase 1 (`tf-p1-f14`) and Phase 2 (`tf-p2-f13`) risk, margin, allocation, and regulatory automation layer in plain trader English.

##### Priority
`P1` (Core operational transparency views for autonomous trading).

##### Dependencies
- `tf-p4-f11-t1` (OpenAPI routes)
- `tf-p4-f11-t2` (Upgraded UI shell)
- `tf-p2-f13-t6` (Top-20 conviction queue)
- `tf-p2-f13-t7` (Unified rate-limit audit snapshots)
- `tf-p1-f14-t6` (Contiguous windows verifier)

##### Predecessors
- `tf-p4-f11-t1`, `tf-p4-f11-t2`, `tf-p2-f13-t6`, `tf-p2-f13-t7`, `tf-p1-f14-t6`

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
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- risk_top20_rules_views`

##### Activity Log
- `2026-12-29`: Leaf created for Top-20 Conviction Queue, Pre-Market Risk Sheet, Contiguous Windows & Rate-Limit Governor, and Autonomous 5-Yr Rules Ledger views.

##### Decisions
- Kept rule-diff approval strictly gated behind `6-Digit Phone Code (Authenticator App)` modal reusing `ModalShell` rather than one-click silent commits.

---

#### `tf-p4-f11-t5` — Build 5-Yr Coverage/4-Lane WS, Exclusions & Speculative Tax/AIS-TIS Views

- **Bead ID:** `tf-p4-f11-t5`
- **Parent:** `tf-p4-f11`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** UI, C21, C22, C23 (`ui/src/views/analytics/*`, `ui/src/views/screener/*`, `ui/src/views/tax/*`)

##### Objective
Deliver the **Data Analytics 5-Year Coverage & 4-Lane WS Health** view, **Symbol Picker Exclusions & F&O History** panel, and **Speculative vs Non-Speculative Tax & AIS/TIS Reconciliation** views completing all desktop permutations.

##### Description
Extend three existing views cleanly without duplicating shells:
1. **Data Analytics (View 13):** add 2021–2026 coverage heatmap (`COLD_1M_SYNTH` vs `HIST_REAL` vs `LIVE_REAL`), `~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap) storage gauge bars, and 4-lane WS health cards (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL` zero-drop & `< 50 ms` failover telemetry).
2. **Symbol Picker (View 11):** add interactive **Exclusions & F&O History** drawer showing exact `PCA`, `T2T`, `ASM`, `GSM`, `FO_BAN`, and Aug 2024 eligibility timestamps explaining why any symbol is filtered out.
3. **Tax & ITR (View 10):** add **Speculative (Intraday EQ) vs Non-Speculative (F&O / MCX)** segregation cards, family PAN selector (`RFC-C21-01`), and offline **AIS/TIS JSON reconciliation** variance viewer (`±₹1.00` highlight, `RFC-C21-02`).

##### Context
Completes the desktop screen parity matching all updated Paper boards for Views 10, 11, and 13.

##### Priority
`P1` (Required for `102`-screen visual verification in `tf-p4-f11-t6`).

##### Dependencies
- `tf-p4-f11-t1` (OpenAPI routes)
- `tf-p4-f11-t2` (Upgraded UI shell)
- `tf-p4-f8-t4` (Base ITR Tax Desk view)
- `tf-p4-f10-t9` (C21 AIS/TIS JSON reconciliation backend)
- `tf-p1-f14-t4` (F&O eligibility & PCA/T2T/ASM/GSM exclusion table)

##### Predecessors
- `tf-p4-f11-t1`, `tf-p4-f11-t2`, `tf-p4-f8-t4`, `tf-p4-f10-t9`, `tf-p1-f14-t4`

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
- [ ] **Single Machine Verifier:** `npm --prefix ui run test -- analytics_exclusions_tax_views`

##### Activity Log
- `2026-12-29`: Leaf created for Data Analytics 5-Yr Coverage & 4-Lane WS Health, Symbol Picker Exclusions & F&O History, and Speculative vs Non-Speculative Tax & AIS/TIS views.

##### Decisions
- Distinguished `COLD_1M_SYNTH`, `HIST_REAL`, and `LIVE_REAL` provenance badges using colorblind-safe blue/orange/neutral tokens from `design/paper/tokens.json`.

---

#### `tf-p4-f11-t6` — Deliver Mobile/Tablet 8-Screen Suite, Playwright E2E, `102`-Screen Visual QA & README Sync

- **Bead ID:** `tf-p4-f11-t6`
- **Parent:** `tf-p4-f11`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** UI, Design (`ui/e2e/permutations_102.spec.ts`, `ui/src/responsive/*`, `design/paper/README.md`)

##### Objective
Deliver the **8-screen Mobile (`390px`) & Tablet (`768px`) responsive suite**, verify zero manual trade controls + full interactive flows in **Playwright E2E**, pass visual regression matching all **`102` Paper screens**, and sync `design/paper/README.md` catalog counts/links verbatim.

##### Description
Implement responsive mobile/tablet layouts across Home, Approvals, Alerts, Pre-Market Risk, Top-20 Queue, Journal Summary, Data Health, and Emergency Stop drawer using `MobileBottomNav` (`4` thumb-friendly tabs, `height: fit-content` zero clipped sections). Add Playwright E2E (`permutations_102.spec.ts`) asserting:
1. All desktop (`1440px`), tablet (`768px`), and mobile (`390px`) routes render with zero console/page errors and zero horizontal overflow.
2. Zero DOM elements contain manual trade actions (`Buy Call`, `Sell Call`, `Place Manual Order`, `Quick Trade`).
3. Screenshot diffs match all **`102` exported Paper screens** (`64` base + `38` new permutations) within configured tolerance (`make visual-qa`).
Sync `design/paper/README.md` catalog tables, screen totals (`102`), storage metrics (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap), and Top-20/no-manual-trade descriptors cleanly.

##### Context
Final UI exit-gate verification closing Feature `tf-p4-f11` before `tf-p4-f9-d1` (`HG-08`) autonomous go-live approval.

##### Priority
`P0` (Exit-gate proof for `tf-p4-f11` and `102`-screen visual parity).

##### Dependencies
- `tf-p4-f11-t2` (UI shell upgrade)
- `tf-p4-f11-t3` (Journal 13-screen suite)
- `tf-p4-f11-t4` (Top-20, Risk Sheet, Rate-Limit, 5-Yr Rules views)
- `tf-p4-f11-t5` (5-Yr Coverage/WS, Exclusions, Tax/AIS-TIS views)
- `tf-p4-f8-t5` (UI v4 `60 fps` & visual QA harness)

##### Predecessors
- `tf-p4-f11-t2`, `tf-p4-f11-t3`, `tf-p4-f11-t4`, `tf-p4-f11-t5`, `tf-p4-f8-t5`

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
- [ ] **Single Machine Verifier:** `npx --prefix ui playwright test e2e/permutations_102.spec.ts && make ui-check && make visual-qa`

##### Activity Log
- `2026-12-29`: Leaf created for Mobile/Tablet 8-screen responsive suite, Playwright E2E, `102`-screen visual QA, and `design/paper/README.md` sync.

##### Decisions
- Kept screenshot comparison anchored to full-page scrollable height (`fullPage: true`) matching `ADR-UI-05` so zero clipped overflow sections escape visual QA.

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Upstream Input:** [P1_f14_c10_5yr_historical_rules_and_auto_updater.md](../phase1/P1_f14_c10_5yr_historical_rules_and_auto_updater.md) | [P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md](../phase2/P2_f13_premarket_risk_mis_short_top20_and_ratelimits.md) | [P4_f8_f9_ui4_cockpit_and_golive.md](P4_f8_f9_ui4_cockpit_and_golive.md) | [P4_f10_closed_loop_rl_ope_and_tax_complete.md](P4_f10_closed_loop_rl_ope_and_tax_complete.md)
