# TrueFill — Phase 4 Implementation Plan (`tf-p4`)

[Plan Index](../README.md) | [Bead Dependency Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [TrueFill Home](../../README.md) | [Architecture](../../ARCHITECTURE.md) | [Lifecycle](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | [Database Pillar](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [API Pillar](../../spec/pillars/API_DESIGN_AND_CONTRACTS.md)

---

## 1. Phase 4 Overview

Phase 4 layers strategy-conditioned machine learning (**C05**), strictly causal dual-horizon market regime routing (**C06**), overnight autonomous discovery (**C17 AutoFactory**), automated live decay / retirement / broker migration (**C18**), live-only cross-broker Indian Income Tax accounting (**C21**), the final 10-view React 19 cockpit (**UI v4**), and full release-readiness verification (**`make release-gate`**, **`make restore-drill`**, **`scripts/pre-market-smoke.sh`**) onto the verified Phase 1–3 deterministic platform.

### Child Plan Documents

| Plan File | Features | Leaves (Tasks + Decisions) | Total Beads | Owning Components |
|---|---:|---:|---:|---|
| [P4_f1_f2_c05_strategy_ml.md](P4_f1_f2_c05_strategy_ml.md) | 2 (`tf-p4-f1..f2`) | 10 (`task`) | 12 | C05 (`forust-ml 0.8.1`, `candle 0.11.1`) |
| [P4_f3_f4_c06_regime_c17_autofactory.md](P4_f3_f4_c06_regime_c17_autofactory.md) | 2 (`tf-p4-f3..f4`) | 11 (`task`) | 13 | C06, C17 |
| [P4_f5_c18_decay_and_hg06.md](P4_f5_c18_decay_and_hg06.md) | 1 (`tf-p4-f5`) | 4 (`3` tasks + `1` decision `HG-06`) | 5 | C18 Decay & Live Gate |
| [P4_f6_f7_c21_indian_itr_tax.md](P4_f6_f7_c21_indian_itr_tax.md) | 2 (`tf-p4-f6..f7`) | 11 (`10` tasks + `1` decision `HG-07`) | 13 | C21 (`m0019`/`m0020`, `rust_xlsxwriter 0.107.0`) |
| [P4_f8_f9_ui4_cockpit_and_golive.md](P4_f8_f9_ui4_cockpit_and_golive.md) | 2 (`tf-p4-f8..f9`) | 9 (`8` tasks + `1` decision `HG-08`) | 11 | UI v4 (`nginx:8080`), Release Ops |
| [P4_f10_closed_loop_rl_ope_and_tax_complete.md](P4_f10_closed_loop_rl_ope_and_tax_complete.md) | 1 (`tf-p4-f10`) | 9 (`task`) | 10 | C08/C05/C06/C18 (`m0023` Closed-Loop RL, DR-OPE, `RACE-24`), C21 (`RFC-C21-01/02`) |
| [P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md](P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md) | 1 (`tf-p4-f11`) | 6 (`task`) | 7 | UI (`102` Paper screens, `38` new permutations, zero manual trade), C01/C03/C08/C10/C21/C22/C23 |
| **Phase 4 Rollup (incl. `tf-p4` epic)** | **11** | **60 (`57` tasks + `3` decisions)** | **72** | **C05, C06, C08, C10, C17, C18, C20, C21, C22, C23, UI v4 (`102` screens)** |

---

## 2. Phase 4 Feature Dependency DAG (`tf-p4-f1..f10`)

```mermaid
flowchart TB
  P3["Phase 3 Complete\n(tf-p3: C15, C14, C04, C07, C08, UI v3)"]

  subgraph T4A["Track 4A: C05 Strategy ML (m0014)"]
    F1["tf-p4-f1\nMl Schema, forust-ml,\n16B FlatTreeNode, Clamps"]
    F2["tf-p4-f2\nCQL Metal RL, PSI/Brier,\nFallback, Ablation Gate"]
  end

  subgraph T4B["Track 4B: C06 Regime Engine (m0015)"]
    F3["tf-p4-f3\nHMM Forward, BOCPD 0.85,\nNIG Affinity, AMX Alloc"]
  end

  subgraph T4C["Track 4C: C17 AutoFactory & C18 Decay (m0018)"]
    F4["tf-p4-f4\n7-Stage FSM, 10 Slots,\nTriple-Wall, 08:40 Stop"]
    F5["tf-p4-f5\nCUSUM Decay, 180d Zombie,\nMigration + HG-06"]
  end

  subgraph T4D["Track 4D: C21 Indian ITR Tax (m0019/m0020)"]
    F6["tf-p4-f6\nm0019 8 Tables, FIFO,\n112A, 50 MiB CSV"]
    F7["tf-p4-f7\nm0020 Roles/BRIN, ICAI,\nCA ZIP, Drill 12 + HG-07"]
  end

  subgraph T4E["Track 4E: Closed-Loop RL, UI v4 (102 Screens) & Final Release Gate (m0020/m0023/m0024)"]
    F8["tf-p4-f8\nUI 3 Tables, Views 8-10,\n60 fps 500-Sym Burst QA"]
    F10["tf-p4-f10\nWeighted RL, DR-OPE 95% LCB,\nRACE-24, PAN/AIS-TIS"]
    F11["tf-p4-f11\n38 New Permutations, 102 Screens\n& Zero Manual Trade Enforcement"]
    F9["tf-p4-f9\nrelease-gate, restore-drill,\nsmoke.sh + HG-08"]
  end

  P3 --> F1
  P3 --> F3
  P3 --> F6
  F1 --> F2
  F3 --> F2
  F2 --> F4
  F3 --> F4
  F4 --> F5
  F6 --> F7
  F2 --> F8
  F3 --> F8
  F4 --> F8
  F7 --> F8
  F2 & F5 & F7 --> F10
  F8 & F10 --> F11
  F5 --> F9
  F7 --> F9
  F11 --> F9

  classDef ext fill:#f1f5f9,stroke:#334155,stroke-width:2px,color:#0f172a
  classDef ml fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef reg fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef auto fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef tax fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef rel fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class P3 ext
  class F1,F2 ml
  class F3 reg
  class F4,F5 auto
  class F6,F7 tax
  class F8,F9 rel
```

---

## 3. Phase 4 Quantitative Exit Gates

All five quantitative gates from [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md#L196-L207) plus the final release triad must pass with quoted verifier output before closing `tf-p4`:

| Gate ID | Component Scope | Exact Measurable Pass Condition | Blocking Verifier / Human Gate |
|---|---|---|---|
| **P4-G1** | **C05 ML (`tf-p4-f1..f2`)** | `10_000`-tick Record-vs-Live feature parity (`delta <= 1e-12`); `< 250 µs` p99 `16 B FlatTreeNode` eval (`0` heap allocs); `0` risk-widening clamp violations; `PSI >= 0.25` / `Brier delta >= +0.05` triggers automatic fallback to base C04 + P1 alert; OOS ablation lift `>= +0.10` Sharpe with `enhanced_max_dd_bps <= raw_max_dd_bps` and `>= 50%` trade count. | `tf-p4-f1-t5`, `tf-p4-f2-t5` |
| **P4-G2** | **C06 Regime (`tf-p4-f3`)** | `0` future-leakage mismatches across prefix-truncation causality test; Adams-MacKay BOCPD (`P(r_t <= 2) >= 0.85`) bypasses `15 min` dwell within `<= 3` bars on synthetic flash crash; AMX/`faer 0.21.6` allocator enforces `max_portfolio_corr <= 0.65`, `max_cluster_weight <= 0.35`, `target_ann_vol = 0.12`, `k_vol <= 1.0`. | `tf-p4-f3-t5` |
| **P4-G3** | **C17 AutoFactory & C18 Lifecycle (`tf-p4-f4..f5`)** | Full 7-stage overnight dry run completes and preempts cleanly at `08:40 IST` (`< 08:45 IST` C11 hard cutoff); Triple-Wall isolation blocks all live broker/cert writes (`ARCH-04` + `tf_autofactory_role` + `tf_autofactory_nats` + OpenBao `autofactory.hcl`); pure-noise fixture outputs `0` winners; CUSUM `S_t >= 6.00` triggers `DRAIN_ONLY`; retirement stamps `180 d` C14 zombie; migration preserves `used(Old) + cap(New) <= C_global`. | `tf-p4-f4-t5`, `tf-p4-f4-t6`, `tf-p4-f5-d1` (`HG-06`) |
| **P4-G4** | **C21 Tax (`tf-p4-f6..f7`)** | `m0019` enforces `chk_tax_fills_live_only`, `chk_tax_fills_no_virtual_netting`, `broker_id IN (1..3)`; golden cross-broker FIFO + corporate actions (`0 Paise` drift via `round_half_even_i128`) + Sec 112A + pre/post `2024-07-23` Budget split matches reference within `±₹1.00`; FY lock rejects unresolved diffs with `409 ERR_TAX_UNRESOLVED_DIFFS`; signed 8-file CA ZIP exports in `< 2 s`; C20 Drill 12 passes live schema. | `tf-p4-f6-t6`, `tf-p4-f7-t3`, `tf-p4-f7-t4`, `tf-p4-f7-d1` (`HG-07`) |
| **P4-G5** | **UI v4 (`102` Screens) & Release (`tf-p4-f8..f9, f11`)** | Cockpit sustains `>= 60 fps` (`p95 < 16.6 ms`) under `500`-symbol conflated burst; **`102` Paper screens** verified with `0` manual trade controls (`POST /api/v1/orders/manual` rejected); `0` OpenAPI drift (`make contracts`); `make ui-check` and `make visual-qa` pass; `make release-gate` (`check`, `check-migrations` `m0007..m0024` `18` migrations / `120` tables, `contracts`, `parity`, `chaos` `20/20`, `cargo deny check`) exits `0`; `make restore-drill` and `scripts/pre-market-smoke.sh` pass; operator signs off `HG-08`. | `tf-p4-f8-t5`, `tf-p4-f11-t1..t6`, `tf-p4-f9-t1..t3`, `tf-p4-f9-d1` (`HG-08`) |

---

## 4. Phase 4 Epic Bead Specification

#### `tf-p4` — Deliver Phase 4 Intelligence, Tax, Cockpit Release

- **Bead ID:** `tf-p4`
- **Parent:** `tf-root`
- **Type:** `epic`
- **Estimated Effort:** `5.00 h` (rollup across 60 `< 5 min` atomic leaves)
- **Research Completed:** `yes`
- **Owning Component(s):** `C05`, `C06`, `C17`, `C18`, `C20`, `C21`, `UI v4` (`102` Paper screens)

##### Objective
Complete all Phase 4 capabilities across strategy-conditioned ML, causal regime routing, autonomous overnight discovery, live decay/migration governance, live-only Indian ITR tax accounting, the full **`102`-screen** zero-manual-trade React 19 cockpit, and release-readiness verification ending in operator `HG-08` sign-off.

##### Description
Decomposes Phase 4 into 11 feature beads (`tf-p4-f1..f11`) and 60 atomic leaves (`57` implementation/verification tasks plus `3` human decision gates `HG-06`, `HG-07`, `HG-08`) spanning migrations `m0014`, `m0015`, `m0018`, `m0019`, `m0020`, `m0023` (RL closed-loop tables), and consuming `m0024` (`18` migrations / `120` total tables), crates `tf-ml`, `tf-ledger`, `tf-regime`, `tf-governance`, `tf-tax`, services `ml-service`, `research-worker`, `api-gateway`, `event-worker`, and frontend `ui/`.

##### Context
Grounded in [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md), [C05](../../spec/components/C05_strategy_ml_runtime_management.md), [C06](../../spec/components/C06_market_regime_engine.md), [C17](../../spec/components/C17_autonomous_alpha_loop.md), [C18](../../spec/components/C18_lifecycle_broker_approval_gates.md), [C20](../../spec/components/C20_chaos_verification_harness.md), [C21](../../spec/components/C21_indian_itr_tax_accounting.md), [SUB-C21](../../spec/subspecs/C21_indian_itr_fifo_112a_and_ca_pack_spec.md), [UI](../../spec/components/UI_operator_command_center.md), [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md), and [API_DESIGN_AND_CONTRACTS.md](../../spec/pillars/API_DESIGN_AND_CONTRACTS.md).

##### Priority
`P0` (release-critical final delivery phase for autonomous multi-strategy operation)

##### Dependencies
- Hard blockers: `tf-p3` (containment parent: `tf-root`).

##### Predecessors
- `tf-p3-f8-t4` (Phase 3 exit gate sign-off and parity baseline).

##### Impediments
- Human gates `tf-p4-f5-d1` (`HG-06`), `tf-p4-f7-d1` (`HG-07`), and `tf-p4-f9-d1` (`HG-08`) require explicit operator/CA action and cannot be auto-closed.
- Apple Silicon Metal/AMX parity checks require macOS ARM64 hardware in addition to Linux CI `CpuSimdBackend`/`faer` fallback.

##### Status
`open`

##### Definition of Done
- [ ] **Implementation Scope:** All 11 features (`tf-p4-f1..f11`) and 60 child leaves are implemented across all Phase 4 plan documents with zero deferred v1 scope and zero v2+ deferrals.
- [ ] **Safety & Lint Compliance:** `make check` (`cargo clippy --workspace --all-targets -- -D warnings`, **`ARCH-01..ARCH-14`**, `cargo deny check`) passes with `#![forbid(unsafe_code)]` across all 20 safe domain crates (`22` total `tf-*`).
- [ ] **No Reinvention:** Reuses `rust-app-scaffold v1.2.3` (`app-ml`, `app-jobs`, `app-io`, `app-audit`, `app-auth`, `app-pools`, `app-telemetry`, `app-migrations`, `app_db::format_vector_literal`, `app_cache::SingleFlightGroup`; ports `api-gateway:3000`, `ml-service:3001`, `egress:3128`, `ui:8080 nginx`) and pinned OSS crates (`forust-ml 0.8.1`, `candle-core 0.11.1`, `candle-nn 0.11.1`, `ndarray 0.17`, `faer 0.21.6`, `statrs 0.19.1`, `rand_chacha 0.10.1`, `ed25519-dalek 3.0.0`, `ciborium 0.2.2`, `blake3 1.8.9`, `arrow 60.1.0`, `parquet 60.3.0`, `datafusion 56.0.0`, `zip 9.10.1`, `rust_xlsxwriter 0.107.0`) and UI packages (`openapi-fetch 0.17.0`, `lightweight-charts 5.4.0`, `@tanstack/react-virtual 3.15.4`, `vite-plugin-pwa 2.0.0`).
- [ ] **Test & Contract Proof:** All 5 Phase 4 exit gates (`P4-G1..P4-G5`), `make check-migrations` (`18` migrations / `120` tables), `make contracts`, `make parity`, `make chaos` (`20/20`), `make ui-check`, and `make visual-qa` (`102` screens) pass green.
- [ ] **Clean Commit Readiness:** `git status` clean, `make restore-drill` and `scripts/pre-market-smoke.sh` passed, and `HG-06`, `HG-07`, `HG-08` recorded.
- [ ] **Single Machine Verifier:** `make release-gate && make restore-drill && bash scripts/pre-market-smoke.sh --dry-run`

##### Activity Log
- `2026-12-27`: Created `tf-p4` epic plan in `implementation_plan/phase4/README.md` from verified TrueFill specifications.
- `2026-12-29`: Added `tf-p4-f10` ([`P4_f10_closed_loop_rl_ope_and_tax_complete.md`](P4_f10_closed_loop_rl_ope_and_tax_complete.md), `9` tasks covering closed-loop RL, `DR-OPE` 95% LCB, `RACE-24`, `RFC-C21-01/02`) and `tf-p4-f11` ([`P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md`](P4_f11_ui_exhaustive_permutations_and_no_manual_trade.md), `6` tasks covering `38` new UI permutations, zero manual trade enforcement, and **`102` Paper screens**), bringing Phase 4 to `11` features / `57` tasks / `3` decisions / `72` total beads.

##### Decisions
- None yet — append with `bd update tf-p4 --append-notes "Decision: ..."`.
