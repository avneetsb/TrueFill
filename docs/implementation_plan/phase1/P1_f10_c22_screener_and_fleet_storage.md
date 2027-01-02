# TrueFill Implementation Plan — Phase 1 (`tf-p1-f10`, `tf-p1-f11`): C22 Dynamic Universe Screener & Single-Host `host_probe` Runtime (`m0021`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p1-f10` (C22 Dynamic Universe Screener, `m0021`, `crates/tf-screener`) and `tf-p1-f11` (Single-Host `host_probe` Runtime, `CompactL5Codec`, on-the-fly synth materializer, `host_session_locks` single-host safety lock, `tf-cli portable export/import`, and pluggable USB-C/Google Ultra storage remotes).

## Module Feature Flow

```mermaid
flowchart LR
  TF_P1_F10["tf-p1-f10\nScreener Screener (6 leaves)\nm0021 | 6 tables | 7-factor bps"]
  TF_P1_F11["tf-p1-f11\nhost_probe & Portable Vault\n(6 leaves | CompactL5 | Lock)"]
  TF_P1_F10 --> TF_P1_F11
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  class TF_P1_F10 f0
  class TF_P1_F11 f1
```

---
### Feature `tf-p1-f10` — Build C22 Dynamic Universe Screener (`m0021`)

#### `tf-p1-f10` — Build C22 Dynamic Universe Screener

- **Bead ID:** `tf-p1-f10`
- **Parent:** `tf-p1`
- **Type:** `feature`
- **Estimated Effort:** `~30 min` (`6` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C22 (`crates/tf-screener`, `crates/app-migrations`, `services/api-gateway`, `bins/tf-cli`, `ui/`)

##### Objective
Deliver the C22 dynamic universe screener and single-host runtime schema (`m0021`, 6 tables), `#![forbid(unsafe_code)]` hard disqualifier engine, 7-factor integer bps scorer with isolated zero-tuning `edge_probe`, 3-tier storage-budget allocator (`12` Tier-A = `4` Dhan F&O + `5` Zerodha EQ + `3` Fyers MCX; `30` Tier-B; **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `<= 45 GB` cap**, superseding prior `~14 GB/yr` / `~20 GB/yr` / `~32 GB/yr` estimates) with anti-churn hysteresis and position/cert/shadow pinning (`RACE-20`), C11 Lane 2 daily/weekly DAGs, REST/CLI APIs, and the **Symbol Picker** UI panel.

##### Description
Prevents TrueFill from blowing up `256 GB` / `512 GB` host SSDs or wasting broker WebSocket symbol slots by continuously ranking Indian NSE/NFO/BSE/MCX underlyings into `TIER_A_FULL_L5` (`12` cap: `4` Dhan F&O + `5` Zerodha EQ + `3` Fyers MCX), `TIER_B_1S_L1` (`30` cap), and `TIER_C_1M_BARS` strictly inside the active host's `host_probe` storage and subscription budgets (`~14 GB/yr` after `tf-p1-f13-t6`, `~38–55 MB/day`, reduced from `~20 GB/yr` / `~32 GB/yr`; `8+` yrs on `256 GB` / `15+` yrs on `512 GB` free SSD). Open positions, live C18 certificates, and C17 shadow slots are hard-pinned against demotion (`RACE-20`), while `edge_probe` never increments C14's `global_n`.

##### Context
Grounded in [C22 Autonomous Instrument Screener](../../spec/components/C22_autonomous_instrument_screener.md), [C22 Sub-Spec](../../spec/subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md), [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0021`: 6 tables), [CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md](../../spec/pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) (`RACE-19`, `RACE-20`), `ARCH-13` (C22 `ActiveUniverseSnapshot` subscription boundary), and `tf-p0-f2-t9` (`crates/tf-screener` skeleton).

##### Priority
`P0` (Critical path for bounded single-host storage, 3-broker C01 subscriptions, C04/C17 discovery, and `RACE-19`/`RACE-20` safety).

##### Dependencies
- `tf-p0-f2-t9` (`crates/tf-screener` skeleton and `infra/.env.host-auto`)
- `tf-p1-f1-t4` (C10 `Arc<RulesSnapshot>` surveillance bans and lot/freeze rules)
- `tf-p1-f2-t6` (C11 Lane 2 DAG scheduling)
- `tf-p1-f6-t1` (C13 `m0009` precedes `m0021`)

##### Predecessors
- `tf-p0`, `tf-p1-f1`, `tf-p1-f2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests` (`ARCH-01..ARCH-13`).
- [ ] Zero plaintext secrets in source, logs, migrations, or alerts (`SecretString` / `RedactedText`).
- [ ] Exact integer fixed-point money/price/bps types (`Price(i64)` `_1e4` / `Paise(i64)` `_paise` / `i32`/`i64` integer bps / `i128` intermediates) with zero `f32`/`f64` scoring or monetary math.
- [ ] Documentation links and inline Rustdoc (`///`) match canonical specs with zero broken cross-references.
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p tf-screener && cargo test -p arch-tests -- arch_13`

##### Activity Log
- `2026-12-28`: Feature bead created with 6 atomic leaves `tf-p1-f10-t1..t6`.

##### Decisions
- Scored exclusively in deterministic integer basis points (`bps`) with BLAKE3 symbol-hash tie-breaking so repeated runs produce bit-identical `ActiveUniverseSnapshot` rankings on any Mac or unknown Linux/macOS cloud VM.
- Kept `edge_probe` zero-tuning and strictly isolated from C14's `cumulative_unique_trials_n` (`global_n`).

---

#### `tf-p1-f10-t1` — Author C22 `m0021` Screener Host Runtime Migration

- **Bead ID:** `tf-p1-f10-t1`
- **Parent:** `tf-p1-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C22 (`crates/app-migrations/src/m0021_tf_screener_and_host_runtime.rs`)

##### Objective
Create reversible SeaORM 2.0 migration `m0021_tf_screener_and_host_runtime.rs` creating all 6 C22/host-runtime tables (`screener_runs`, `screener_scores`, `active_universe_members`, `screener_tier_budgets`, `host_runtime_profiles`, `host_session_locks`), RBAC grants, and clean `down()`.

##### Description
Register `m0021_tf_screener_and_host_runtime` at `// FACTORY_ANCHOR:migration_mods` and `// FACTORY_ANCHOR:migration_list`. Create:
1. `screener_runs` (`run_id UUID PK`, `run_kind CHECK IN ('DAILY','WEEKLY','MANUAL')`, `dataset_snapshot_hash BYTEA CHECK (octet_length = 32)`, `rules_snapshot_hash BYTEA CHECK (octet_length = 32)`, `universe_hash BYTEA`, `profile_code`, `status`).
2. `screener_scores` (`(run_id, instrument_key)` PK, `disqualified BOOL`, `disqualify_reason`, 7 integer bps factor columns, `edge_probe_bps INT`, `composite_score_bps INT`, `tie_break_hash BIGINT`).
3. `active_universe_members` (`instrument_key PK`, `tier CHECK IN ('TIER_A_FULL_L5','TIER_B_1S_L1','TIER_C_1M_BARS')`, `dwell_since DATE`, `pinned_reason CHECK IN ('NONE','OPEN_POS','LIVE_CERT','SHADOW_SLOT','OPERATOR_PIN')`, `run_id FK`).
4. `screener_tier_budgets` (`profile_code PK`, `tier_a_cap INT` default `12` (`4` Dhan F&O + `5` Zerodha EQ + `3` Fyers MCX), `tier_b_cap INT` default `30`, `tier_c_cap INT`, `max_disk_bytes BIGINT`, `max_ws_symbols INT`).
5. `host_runtime_profiles` (`host_id TEXT PK`, `os_arch TEXT`, `ram_total_mb INT`, `disk_total_gb INT`, `disk_free_gb INT`, `compute_backend CHECK IN ('METAL','CPU_SIMD')`, `ac_power_only_lane3 BOOL`, `detected_at TIMESTAMPTZ`).
6. `host_session_locks` (`lock_id SMALLINT PRIMARY KEY DEFAULT 1 CHECK (lock_id = 1)`, `holder_host_id TEXT REFERENCES host_runtime_profiles`, `lock_epoch BIGINT NOT NULL`, `lock_token UUID NOT NULL`, `acquired_at TIMESTAMPTZ`, `expires_at TIMESTAMPTZ`, `fenced_at TIMESTAMPTZ`).
Apply least-privilege RBAC grants (`tf_app_role` RW on screener tables; `tf_autofactory_role` SELECT-only on `active_universe_members`; zero write grant on `host_session_locks` for research roles). Verify reversible `down()`.

##### Context
Matches TrueFill `m0021` specification (`15th` of `17` migrations `m0007..m0023`; `96` base tables before `m0022`'s `104` and `m0023`'s `112` total) and `ARCH-07` reversible migration guard.

##### Priority
`P0`

##### Dependencies
- `tf-p1-f6-t1` (`m0009` baseline registered; sequentially appends `m0021` after `m0020` in full migration chain)

##### Predecessors
- `tf-p1-f6-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Follows `FACTORY_ANCHOR` placement rules and zero cross-service imports verified by `crates/arch-tests` (`ARCH-07`).
- [ ] Zero plaintext secrets in migrations or seed rows.
- [ ] Exact integer columns (`bps`, `BIGINT` bytes/epoch) with zero floating-point columns for scores or leases.
- [ ] Reversible `down()` verified cleanly alongside `up()`.
- [ ] **Single Machine Verifier:** `make check-migrations && psql "$DATABASE_URL" -Atc "SELECT count(*) FROM information_schema.tables WHERE table_schema='public' AND table_name IN ('screener_runs','screener_scores','active_universe_members','screener_tier_budgets','host_runtime_profiles','host_session_locks')" | grep -qx 6`

##### Activity Log
- `2026-12-28`: Task authored defining exact 6 `m0021` tables, singleton lock constraint, and RBAC grants.
- `2026-12-28`: Renamed migration to `m0021_tf_screener_and_host_runtime.rs` (`host_runtime_profiles`, `host_session_locks`).

##### Decisions
- Enforced `lock_id = 1` on `host_session_locks` so PostgreSQL physically forbids an accidental second host from connecting live brokers simultaneously.

---

#### `tf-p1-f10-t2` — Implement C22 Hard Disqualifier Engine

- **Bead ID:** `tf-p1-f10-t2`
- **Parent:** `tf-p1-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C22 (`crates/tf-screener/src/disqualify.rs`)

##### Objective
Implement the deterministic `#![forbid(unsafe_code)]` hard disqualifier engine inside `crates/tf-screener` rejecting instruments failing C10 surveillance bans (`ASM`/`GSM`/`ESM`/`T2T`/`MWPL`), C03/C16 lot-margin feasibility, or liquidity/spread/depth floors.

##### Description
Add `crates/tf-screener/src/disqualify.rs` consuming `Arc<RulesSnapshot>` (C10), lot-margin estimates (C03/C16 capital envelope), and rolling 20-day L5 stats. Reject with typed `DisqualifyReason`:
- `SurveillanceBan` (active C10 `ASM`, `GSM`, `ESM`, `T2T`, `FNO_BAN`, or `MWPL >= 95%`)
- `LotMarginInfeasible` (1-lot initial margin exceeds C16 single-trade capital cap)
- `AdvTurnoverBelowFloor` / `WideMedianSpreadBps` / `ShallowTop5Depth`
- `StaleMasterOrZeroVolume`
Preserve an explicit exemption flag returning `DisqualifyAction::FreezeOpenOnly` when an already-pinned live position enters a surveillance ban so exits remain unblocked while new entries halt.

##### Context
Guarantees C22 never allocates Tier A/B WebSocket slots or discovery budget to un-tradable or banned Indian securities.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t9` (`crates/tf-screener` skeleton)
- `tf-p1-f1-t4` (`Arc<RulesSnapshot>`)

##### Predecessors
- `tf-p0-f2-t9`, `tf-p1-f1-t4`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets.
- [ ] All spread/margin/turnover comparisons use exact integer `Price(i64)`/`Paise(i64)`/`bps` math with zero `f32`/`f64`.
- [ ] Unit tests cover every `DisqualifyReason` plus pinned-position `FreezeOpenOnly` behavior.
- [ ] **Single Machine Verifier:** `cargo test -p tf-screener disqualify::tests::`

##### Activity Log
- `2026-12-28`: Task authored covering C10 ban, C03/C16 margin feasibility, and liquidity floors.

##### Decisions
- Banned symbols carrying open positions transition to `FreezeOpenOnly` rather than being dropped from C01 market-data feeds.

---

#### `tf-p1-f10-t3` — Implement Seven-Factor Integer Bps Scorer

- **Bead ID:** `tf-p1-f10-t3`
- **Parent:** `tf-p1-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C22 (`crates/tf-screener/src/scorer.rs`, `crates/tf-screener/src/edge_probe.rs`)

##### Objective
Implement the 7-factor integer basis-point (`bps`) composite scorer, zero-tuning `edge_probe` (strictly isolated from C14 `global_n`), and deterministic BLAKE3 symbol-hash tie-breaker tests.

##### Description
Add `scorer.rs` computing exact integer bps scores across 7 canonical factors (liquidity turnover, bid-ask tightness, top-5 depth resilience, realized volatility range, option chain activity/OI density, margin capital efficiency, and `edge_probe` signal clarity) combined via integer `i128` weighted sum -> `i32` `composite_score_bps`. Add `edge_probe.rs` executing a fixed, non-tunable diagnostic probe (`0` parameter grid, `0` C14 registry writes, `0` calls to `increment_global_n`). Break exact score ties strictly by `u64::from_le_bytes(blake3("TF_SCREENER_TIE_V1\0" || canonical_id)[..8])` ascending.

##### Context
Ensures reproducible cross-Mac rankings and preserves C14 multiple-testing honesty (`ADR-C14-01`: `edge_probe` never inflates `global_n` and never leaks holdout returns).

##### Priority
`P0`

##### Dependencies
- `tf-p1-f10-t2` (hard disqualifier output)

##### Predecessors
- `tf-p1-f10-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Zero imports of `tf_ledger::registry` inside `crates/tf-screener` (proven via `cargo_metadata` / test check — zero `global_n` contamination).
- [ ] Zero plaintext secrets.
- [ ] Zero `f32`/`f64` arithmetic inside `scorer.rs` and `edge_probe.rs`.
- [ ] Determinism test proves identical ordering across shuffled input vectors and forced score ties.
- [ ] **Single Machine Verifier:** `cargo test -p tf-screener scorer::tests:: edge_probe::tests:: && ! grep -rn 'tf_ledger\|global_n' crates/tf-screener/src/`

##### Activity Log
- `2026-12-28`: Task authored with 7-factor integer bps math and zero-tuning `edge_probe`.

##### Decisions
- Enforced zero dependency edge from `tf-screener` to `tf-ledger::registry` so `edge_probe` can never touch C14 counters or holdout partitions.

---

#### `tf-p1-f10-t4` — Build Three-Tier Allocator With Pinning Guard

- **Bead ID:** `tf-p1-f10-t4`
- **Parent:** `tf-p1-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C22 (`crates/tf-screener/src/allocator.rs`, `crates/tf-screener/tests/race20_pinning.rs`)

##### Objective
Implement the 3-tier storage-budget allocator (`TIER_A_FULL_L5`, `TIER_B_1S_L1`, `TIER_C_1M_BARS`), anti-churn hysteresis (`min_dwell_days = 10`), and hard pinning for open positions, live C18 certs, and C17 shadow slots (`RACE-20` test).

##### Description
Allocate ranked instruments top-down into `TIER_A_FULL_L5` (full L5 Silver), `TIER_B_1S_L1` (1-second L1 quotes), and `TIER_C_1M_BARS` (1-minute bars) respecting `screener_tier_budgets.{tier_a_cap,tier_b_cap,tier_c_cap,max_ws_symbols}` for the active `NODE_PROFILE`. Enforce:
1. **Hard Pinning (`RACE-20`):** Any symbol with `OPEN_POS`, `LIVE_CERT`, `SHADOW_SLOT`, or `OPERATOR_PIN` cannot be demoted below `TIER_A_FULL_L5` (or `TIER_B_1S_L1` if configured cap-bound for shadow) even if its score drops or emergency disk pruning runs.
2. **Anti-Churn Hysteresis:** Unpinned incumbents remain in their current tier until `trading_days >= min_dwell_days (10)` AND a challenger exceeds the incumbent by `>= promote_margin_bps`.
3. **Emergency Cap Guard:** If pinned count alone approaches `tier_a_cap`, emit C12 `P1` `SCREENER_PINNED_SATURATION` and shed unpinned symbols only (never evict a pinned position).

##### Context
Directly prevents `RACE-20` (screener demotion dropping live-position ticks or breaking C07/C02 risk updates under disk pressure).

##### Priority
`P0`

##### Dependencies
- `tf-p1-f10-t1` (`screener_tier_budgets` & `active_universe_members`)
- `tf-p1-f10-t3` (deterministic bps scorer)

##### Predecessors
- `tf-p1-f10-t1`, `tf-p1-f10-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Zero cross-service imports verified by `crates/arch-tests`.
- [ ] Zero plaintext secrets.
- [ ] Exact integer capacity and dwell counters with zero float comparisons.
- [ ] `race20_pinning` integration test proves `0` pinned symbols demoted during simultaneous score collapse and `256 GB` emergency cap trim.
- [ ] **Single Machine Verifier:** `cargo test -p tf-screener allocator::tests:: && cargo test -p tf-screener --test race20_pinning`

##### Activity Log
- `2026-12-28`: Task authored with `min_dwell_days = 10` hysteresis and `RACE-20` pinning guard.

##### Decisions
- Pinned symbols are allocated *before* score-ranked challengers so cap saturation can only evict unpinned symbols.

---

#### `tf-p1-f10-t5` — Wire Daily Weekly Screener DAGs

- **Bead ID:** `tf-p1-f10-t5`
- **Parent:** `tf-p1-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C22, C11 (`crates/tf-screener/src/dag.rs`, `services/event-worker`)

##### Objective
Register the daily `16:45 IST` and weekly Sunday `18:00 IST` C11 Lane 2 screener DAGs publishing NATS `tf.screener.universe_updated` and updating Valkey `tf:screener:universe:active` with atomic swap.

##### Description
Add `JOB_SCREENER_DAILY_REFRESH` (`16:45 IST`, Mon–Fri skipping C10 holidays via `SKIPPED_HOLIDAY`) and `JOB_SCREENER_WEEKLY_REBALANCE` (`18:00 IST`, Sunday, full 20-day recalculation + dwell rollover) inside C11 Lane 2 using fenced `lease_token`. On successful DB commit to `screener_runs`/`screener_scores`/`active_universe_members`, atomically update Valkey safety/read cache `tf:screener:universe:active` (JSON `ActiveUniverseSnapshot` carrying `universe_hash`, `effective_date`, tier lists, and pinned reasons) and publish `tf.screener.universe_updated` on NATS JetStream/Core so C01 (`market-ingestor`), C04, and C17 pick up changes cleanly without restart.

##### Context
Connects C22 outputs directly to `ARCH-13` `ActiveUniverseSnapshot` subscribers (`C01`, `C04`, `C17`).

##### Priority
`P0`

##### Dependencies
- `tf-p1-f10-t4` (3-tier allocator)
- `tf-p1-f2-t6` (C11 Lane 2 DAG scheduler)

##### Predecessors
- `tf-p1-f10-t4`, `tf-p1-f2-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Uses `app-pools` (`ARCH-05`) and `app-jobs` fenced leases; zero raw pool construction.
- [ ] Zero plaintext secrets.
- [ ] Atomic DB commit precedes Valkey `SET` and NATS publish (no phantom universe events on rollback).
- [ ] Unit/integration tests verify holiday skip, daily `16:45 IST` / weekly `18:00 IST` cron expressions, and atomic `ActiveUniverseSnapshot` payload schema.
- [ ] **Single Machine Verifier:** `cargo test -p tf-screener dag::tests::`

##### Activity Log
- `2026-12-28`: Task authored registering daily `16:45 IST` and weekly Sunday `18:00 IST` Lane 2 DAGs.

##### Decisions
- Kept screener scheduling strictly on C11 Lane 2 (post-market, non-preemptive vs live Lane 1) using `tf-core::time` IST conversion.

---

#### `tf-p1-f10-t6` — Add Screener REST CLI UI Panel

- **Bead ID:** `tf-p1-f10-t6`
- **Parent:** `tf-p1-f10`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C22, UI (`services/api-gateway`, `bins/tf-cli`, `ui/src/views/ScreenerUniverse.tsx`)

##### Objective
Expose `api-gateway` `/api/v1/screener/*` OpenAPI 3.1 endpoints, `tf-cli screener` commands, and the **Symbol Picker** UI panel (plain-English labels, zero `C01..C23` in UI strings, styled from `design/paper/` — 64 full-page scrollable Paper artboards across 16 pages — per `ADR-UI-04`/`ADR-UI-05`, with pin/unpin and manual rerun controls).

##### Description
Add OpenAPI 3.1 routes via `observe_router` (`ARCH-06`):
- `GET /api/v1/screener/universe` (active tiers, `universe_hash`, pinned badges, dwell days)
- `GET /api/v1/screener/scores?run_id=...` (7-factor integer bps breakdown + disqualifier reasons)
- `POST /api/v1/screener/runs` (manual trigger, TOTP not required for read-only scoring)
- `POST /api/v1/screener/pins` / `DELETE /api/v1/screener/pins/{key}` (`OPERATOR_PIN` with `X-CSRF-Token` + audit log)
Add `tf-cli screener {status,list,explain,run,pin,unpin}`. Build `ui/src/views/ScreenerUniverse.tsx` (**Symbol Picker** — zero `C01..C23` codes in UI strings) showing Tier A (`12`: `4` Dhan F&O + `5` Zerodha EQ + `3` Fyers MCX), Tier B (`30`), and Tier C budget bars (`used / cap`), pinned lock icons (`OPEN_POS`, `LIVE_CERT`, `SHADOW_SLOT`, `OPERATOR_PIN`), 7-factor bps sparkline table, and regenerate `docs/openapi/truefill.v1.json` + `ui/src/api/schema.d.ts` via `make contracts`.

##### Context
Completes solo-operator visibility over which symbols consume SSD and broker WS budgets (`<= 1 min/week` governance review).

##### Priority
`P1`

##### Dependencies
- `tf-p1-f10-t5` (active universe + Valkey snapshot)
- `tf-p1-f8-t6` (`--dump-openapi` + `make contracts`)
- `tf-p1-f9-t1` (`ui/src/lib/api.ts`)

##### Predecessors
- `tf-p1-f10-t5`, `tf-p1-f8-t6`, `tf-p1-f9-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] All routes wrapped in `observe_router` (`ARCH-06`); zero drift from `make contracts`.
- [ ] Zero plaintext secrets; integer bps rendered without float rounding math in UI.
- [ ] `ScreenerUniverse.test.tsx`, CLI subcommand tests, and gateway route tests pass.
- [ ] **Single Machine Verifier:** `make contracts && cargo test -p tf-api-gateway screener && npm --prefix ui test -- --run src/views/ScreenerUniverse.test.tsx`

##### Activity Log
- `2026-12-28`: Task authored wiring REST `/api/v1/screener/*`, `tf-cli screener`, and UI Tier Manager panel.

##### Decisions
- Forbade unpinning `OPEN_POS`, `LIVE_CERT`, or `SHADOW_SLOT` via the UI (`409 ERR_PIN_PROTECTED`); operator pin toggle affects `OPERATOR_PIN` only.

---

---

### Feature `tf-p1-f11` — Build Single-Host `host_probe` Runtime, `CompactL5Codec` & Portable Vault

#### `tf-p1-f11` — Build Single-Host `host_probe` Runtime Layer

- **Bead ID:** `tf-p1-f11`
- **Parent:** `tf-p1`
- **Type:** `feature`
- **Estimated Effort:** `~30 min` (`6` atomic leaves `< 5 min` each)
- **Research Completed:** `yes`
- **Owning Component(s):** C13, C01, C09, C19, `tf-cli` (`crates/tf-lakehouse`, `crates/tf-governance`, `bins/tf-cli`, `infra/.env.host-auto`)

##### Objective
Deliver TrueFill's single-host bounded-storage architecture: bit-exact `CompactL5Codec` (`ticks_l5_compact_v2`, `<= 6.8 B/row`, target `~5.8 B/row`, `~17.2 GB/yr` Silver + `~2.8 GB/yr` Gold = `~20 GB/yr`, `~55–80 MB/day`, reduced from `~32 GB/yr`; `Float16` + `BYTE_STREAM_SPLIT` + `ZSTD(15)`, Tier-B `>180d` `CompactL1Summary` aging, Gold feature virtualization, `C14` memo `2–16 GiB` w/ `90d` losing-trial pruning), zero-disk on-the-fly `FULL_SYNTH`/`BACKFILL_SYNTH` streaming materializer + `3` Zstd `112 KiB` segment dictionaries, continuous `host_probe` auto-scaling for Macs **AND unknown Linux/macOS cloud VMs** (zero multi-Mac LAN peer sync!), `host_session_locks` accidental second-host guard (`RACE-19`), `tf-cli portable export/import`, and pluggable `StorageRemoteProfile` (`usb_vault_crypt` + optional Google Ultra 20 TB `gdrive_ultra_crypt`).

##### Description
Makes multi-year Indian L5 options/EQ/MCX tick recording and autonomous discovery feasible on any single host — `256 GB`/`512 GB` laptops, `128 GB` studios, or unknown Linux/macOS cloud VMs — with continuous `host_probe` auto-scaling, portable USB-C/cloud export/import, and zero split-brain execution risk.

##### Context
Grounded in auto-detected `infra/.env.host-auto` (`crates/tf-compute::host_probe` / `tf-cli host detect`), `m0021` `host_runtime_profiles` & `host_session_locks`, `ARCH-13`, `RACE-19`, and `HG-03` single-host vault updates.

##### Priority
`P0` (Required for `256 GB` SSD viability and `RACE-19` split-brain prevention).

##### Dependencies
- `tf-p0-f2-t9` (`infra/.env.host-auto`)
- `tf-p1-f6-t3` (C13 Silver Parquet writer)
- `tf-p1-f7-t6` (C13 `rclone crypt` backup harness)
- `tf-p1-f10-t1` (`m0021` `host_runtime_profiles` & `host_session_locks` tables)

##### Predecessors
- `tf-p1-f6`, `tf-p1-f7`, `tf-p1-f10-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] `ARCH-01..ARCH-13` pass cleanly (`arch_13` verifies `host_session_locks` pre-flight lock and C22 subscription boundary).
- [ ] Zero plaintext secrets in portable export/import archives, OpenBao snapshots, or `rclone` remote configs.
- [ ] `100,000`-tick `proptest` proves bit-exact `CompactL5Codec` round-trip at `<= 6.8 B/row`.
- [ ] `C21` tax tables permanently excluded from cold offload/pruning.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse compact_l5 synth_stream host_probe remote_profile && cargo test -p arch-tests -- arch_13`

##### Activity Log
- `2026-12-28`: Feature bead created with 6 atomic leaves `tf-p1-f11-t1..t6`.
- `2026-12-28`: Replaced multi-Mac LAN peer sync with single-host `host_probe` continuous auto-scaling + `host_session_locks` + `tf-cli portable export/import`.

##### Decisions
- Prioritized encrypted USB-C vault (`usb_vault_crypt` at `/Volumes/TrueFillVault`) ahead of optional Google Ultra 20 TB (`gdrive_ultra_crypt`) so TrueFill has zero permanent cloud vendor lock-in and zero multi-Mac LAN coupling.

---

#### `tf-p1-f11-t1` — Implement Bit-Exact `CompactL5Codec` v2

- **Bead ID:** `tf-p1-f11-t1`
- **Parent:** `tf-p1-f11`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13 (`crates/tf-lakehouse/src/silver_compact.rs`)

##### Objective
Implement `tf-lakehouse::silver::CompactL5Codec` (`ticks_l5_compact_v2`) with `FLAG_SUBTICK_EXACT = 0x0020`, verify `100,000`-tick bit-exact round-trip via `proptest`, and benchmark compression at `<= 6.8 B/row` (target `~5.8 B/row`).

##### Description
Encode `256 B` `TickL5` streams using per-instrument delta-of-delta timestamps, tick-stepped integer price deltas (`FLAG_SUBTICK_EXACT = 0x0020` escaping any off-tick `1e-4` INR price verbatim without loss), L5 book-diff bitmask encoding (unchanged depth levels take `0` value bits), and `ZSTD(9)`/`ZSTD(15)` Parquet framing (`BYTE_STREAM_SPLIT` + `Float16` non-monetary analytics only, zero floats for monetary fields; Tier-B `>180d` aged into `CompactL1Summary` per `ADR-C13-05`). Reject corrupt magic/version headers cleanly via `CompactCodecError`. Run a `100,000`-tick `proptest` asserting exact byte equality (`encode -> decode == original`, including crossed/sub-tick/outlier flags) and record compressed bytes/row (`<= 6.8 B/row`, target `~5.8 B/row`).

##### Context
Replaces bulky raw `256 B` tick rows on disk so multi-year Indian options archives fit inside `256 GB` / `512 GB` Mac SSD budgets without losing a single bit of replay accuracy.

##### Priority
`P0`

##### Dependencies
- `tf-p1-f6-t3` (Silver Parquet layout)

##### Predecessors
- `tf-p1-f6-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Zero `f32`/`f64` inside codec encoding/decoding.
- [ ] Zero plaintext secrets.
- [ ] `100,000`-tick `proptest` passes bit-exact round-trip including `FLAG_SUBTICK_EXACT = 0x0020` off-tick values.
- [ ] Benchmark output confirms `<= 6.8 B/row` (target `~5.8 B/row`) on realistic NIFTY L5 fixture.
- [ ] **Single Machine Verifier:** `cargo test --release -p tf-lakehouse compact_l5::tests::roundtrip_100k_and_ratio`

##### Activity Log
- `2026-12-28`: Task authored targeting `~5.8 B/row` (`<= 6.8 B/row` hard gate) with `FLAG_SUBTICK_EXACT = 0x0020`.

##### Decisions
- Used `FLAG_SUBTICK_EXACT = 0x0020` bitmask escape so rare corporate-action or CDS sub-tick prices preserve 100% bit exactness without inflating normal `₹0.05`-stepped ticks.

---

#### `tf-p1-f11-t2` — Build Zero-Disk Synth Stream & `3` Zstd Dicts

- **Bead ID:** `tf-p1-f11-t2`
- **Parent:** `tf-p1-f11`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13 (`crates/tf-lakehouse/src/synth_stream.rs`, `crates/tf-lakehouse/src/zstd_dict.rs`)

##### Objective
Implement the zero-disk on-the-fly streaming materializer for `FULL_SYNTH`/`BACKFILL_SYNTH` backed by compact `synth_gap_descriptors`, plus `3` `112 KiB` Bronze Zstd dictionaries (F&O, EQ, MCX) and `ZSTD(15)` cold compaction.

##### Description
Store only deterministic `synth_gap_descriptors` (seed, `instrument_key`, start/end `ns`, SVI param hash, provenance code `3`/`4`, C10 `rules_snapshot_hash`) instead of materializing gigabytes of synthetic `TickL5` rows to disk. Implement `SynthStreamReader` lazily yielding deterministic `TickL5` batches into DataFusion/C09 streams on read with `0` persistent synthetic Parquet bytes. Add `zstd_dict.rs` training bounded `112 KiB` dictionaries for each of the `3` active segment feeds (Dhan F&O, Zerodha EQ, Fyers MCX) for Bronze `.bin.zst` frames and promoting partitions older than `30 d` to `ZSTD(15)` cold compaction inside C11 Lane 2.

##### Context
Eliminates synthetic backfill storage bloat while preserving deterministic `0`-paise replay reproducibility.

##### Priority
`P0`

##### Dependencies
- `tf-p1-f11-t1` (`CompactL5Codec`)
- `tf-p1-f4-t3` (SVI smile math)

##### Predecessors
- `tf-p1-f11-t1`, `tf-p1-f4-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Zero plaintext secrets.
- [ ] Zero synthetic tick Parquet files written to disk during materialization (verified via temp-dir byte assertion).
- [ ] Dictionary size strictly `<= 114_688 B` (`112 KiB`); `ZSTD(15)` cold compaction verifies identical BLAKE3 decoded payload.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse synth_stream::tests:: zstd_dict::tests::`

##### Activity Log
- `2026-12-28`: Task authored with `synth_gap_descriptors`, `112 KiB` Bronze dicts, and `ZSTD(15)` cold compaction.

##### Decisions
- Seeded `SynthStreamReader` strictly from `(dataset_snapshot_hash, descriptor_id)` so repeated reads across any Mac node emit bit-identical ticks.

---

#### `tf-p1-f11-t3` — Implement Continuous `host_probe` Guards & Cold Offload

- **Bead ID:** `tf-p1-f11-t3`
- **Parent:** `tf-p1-f11`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13, C15, C11 (`crates/tf-lakehouse/src/host_probe.rs`, `infra/.env.host-auto`)

##### Objective
Implement continuous single-host `host_probe` auto-scaling (working identically on Apple Silicon Macs **AND unknown Linux/macOS cloud VMs**), emit auto-detected `infra/.env.host-auto` (`Docker RAM = clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`, `TF_OLLAMA_ENABLED = (total_ram_gb >= 64)`), enforce fanless thermal/AC-only Lane 3 guards when battery/fanless is detected, and implement cold offload jobs permanently excluding `C21` tax.

##### Description
Probe live host resources (`RAM`, `free_disk`, CPU cores, GPU/Metal availability, AC power & thermal headroom via `sysctl`/IOKit on macOS and `/proc`/`/sys` on Linux, with optional env overrides in CI) and compute continuous budgets — zero hardcoded Mac model names:
- Docker memory env: generate `infra/.env.host-auto` (`crates/tf-compute::host_probe` / `tf-cli host detect`) with `Docker RAM = clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)` and `TF_OLLAMA_ENABLED = (total_ram_gb >= 64)`.
- C14 memo cache: `clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB` (`2–16 GiB` w/ `90d` losing-trial trace pruning; `registry_trials` ledger rows kept permanently).
- Disk cap & retention: enforce `<= 45 GB` target bootstrap+live envelope (`<= 125 GB` hard local lakehouse ceiling on `256 GB` disks; **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap**, superseding prior `~14 GB/yr` estimate; `7d–30d` Bronze retention / `90d` PG cold offload keeping active PG `< 2.5 GB` scaled by `free_disk`).
- Compute backend: `MetalBackend` when Apple Metal is present, `CpuSimdBackend` on Linux/unknown VMs; pause Lane 3 on battery and apply `70%` duty-cycle throttle on fanless hosts.
Wire cold offload job archiving verified partitions before local prune (`offsite_verified_at IS NOT NULL`) and **permanently excluding all `C21` tax tables** (`tax_*`, `grandfathered_fmv_20180131`) from pruning or offload deletion.

##### Context
Protects any constrained laptop (`256 GB`) or unknown cloud VM from OOM/disk exhaustion/thermal throttling while guaranteeing statutory 8-year Indian ITR audit retention (`C21`).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t9` (`infra/.env.host-auto`)
- `tf-p1-f10-t1` (`host_runtime_profiles` table)
- `tf-p1-f11-t2` (cold compaction)

##### Predecessors
- `tf-p0-f2-t9`, `tf-p1-f10-t1`, `tf-p1-f11-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Zero plaintext secrets.
- [ ] `docker compose -f compose.yaml -f compose.native.yaml --env-file infra/.env.host-auto config -q` exits `0`.
- [ ] Unit tests prove `host_probe` handles both macOS Metal and unknown Linux VM inputs, enforces AC-only + `70%` fanless duty cycle, computes `clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB` (`90d` losing-trial trace pruning), and refuses to touch any `tax_*` or `grandfathered_fmv_20180131` table.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse host_probe::tests:: && docker compose -f compose.yaml -f compose.native.yaml --env-file infra/.env.host-auto config -q`

##### Activity Log
- `2026-12-28`: Task updated from fixed 3-Mac matrix to continuous single-host `host_probe` auto-scaling (Macs + unknown Linux/macOS cloud VMs) with permanent `C21` tax exclusion.

##### Decisions
- Hard-coded the `C21` tax exclusion allowlist inside `cold_offload.rs` so no misconfigured retention flag can ever prune statutory Indian tax records.

---

#### `tf-p1-f11-t4` — Wire `host_session_locks` Single-Host Guard (`RACE-19`)

- **Bead ID:** `tf-p1-f11-t4`
- **Parent:** `tf-p1-f11`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C01, C09, C19, `arch-tests` (`crates/tf-governance/src/host_lock.rs`, `crates/arch-tests/tests/screener_host_boundary.rs`)

##### Objective
Implement `host_session_locks` startup locking and periodic epoch verification in `C01`/`C09`/`C19` rejecting accidental second-host live startups (`RACE-19`), paired with the `ARCH-13` automated fitness test.

##### Description
Create `crates/tf-governance/src/host_lock.rs` acquiring/verifying the singleton `host_session_locks` row (`lock_epoch`, `lock_token`, `holder_host_id`, `expires_at`) using `SELECT ... FOR UPDATE` and monotonic epoch compare. Enforce pre-flight locking in `market-ingestor` (C01), `trading-engine` (C09), and `tf-watchdog` (C19): an accidental second host presenting a stale `lock_epoch`, mismatched `holder_host_id`, or expired lock refuses to open live broker sockets, refuses order dispatch, enters `STANDBY_LOCKED`, and emits C12 `P0` `HOST_SESSION_LOCK_CONFLICT`. Complete `ARCH-13` verification asserting both C22 `ActiveUniverseSnapshot` subscription boundary compliance and `host_session_locks` invocation across `C01`/`C09`/`C19`.

##### Context
Directly retires `RACE-19` (accidental second host simultaneously connecting live brokers and double-trading the same account).

##### Priority
`P0`

##### Dependencies
- `tf-p1-f10-t1` (`host_session_locks` singleton table)
- `tf-p0-f3-t4` (`ARCH-13` rule registration)
- `tf-p1-f5-t5` (`services/market-ingestor` boot hook)

##### Predecessors
- `tf-p1-f10-t1`, `tf-p0-f3-t4`, `tf-p1-f5-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] `ARCH-13` passes verifying both C22 subscription boundary and `host_session_locks` call sites.
- [ ] Zero plaintext secrets.
- [ ] Integration test proves stale `lock_epoch` transitions to `STANDBY_LOCKED` with `0` outbound broker calls and emits `HOST_SESSION_LOCK_CONFLICT` (`RACE-19`).
- [ ] **Single Machine Verifier:** `cargo test -p tf-governance host_lock::tests:: && cargo test -p arch-tests --test screener_host_boundary`

##### Activity Log
- `2026-12-28`: Task updated to single-host `host_session_locks` (`RACE-19`) and `ARCH-13` verification.

##### Decisions
- Failed closed (`STANDBY_LOCKED`) whenever PostgreSQL is unreachable at boot so a partitioned second host can never guess that it owns the session lock.

---

#### `tf-p1-f11-t5` — Build `tf-cli portable export/import` Bundle

- **Bead ID:** `tf-p1-f11-t5`
- **Parent:** `tf-p1-f11`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `bins/tf-cli`, OpenBao (`bins/tf-cli/src/portable.rs`)

##### Objective
Implement `tf-cli portable export` and `tf-cli portable import` executing encrypted, checksum-verified state portability via USB-C `/Volumes/TrueFillVault` (`usb_vault_crypt`) or optional Google Ultra 20 TB (`gdrive_ultra_crypt`) — with zero multi-Mac LAN peer sync.

##### Description
Implement the deterministic 6-step resumable CLI state machine:
1. `PRECHECK`: verify flat live positions (or explicit `--allow-open-pos` flag), OpenBao health, and target vault free disk.
2. `QUIESCE_SOURCE`: drain C11 Lane 2/3, flush C09 WAL checkpoint + C13 Bronze ring, and release `host_session_locks` cleanly on export.
3. `SNAPSHOT_OPENBAO`: export encrypted OpenBao Raft snapshot (`bao operator raft snapshot save`) + PostgreSQL `pg_dump` (excluding plaintext secrets; verifying BLAKE3 checksums).
4. `WRITE_BUNDLE` / `READ_BUNDLE`: stream immutable Silver/Gold/C21/WAL/snapshot bundle to/from `usb_vault_crypt` (`/Volumes/TrueFillVault`) or optional `gdrive_ultra_crypt`, verifying byte counts + BLAKE3 manifest.
5. `CLAIM_LOCK`: on import, bump `host_session_locks.lock_epoch += 1` binding `holder_host_id` to the newly running host (preventing accidental old-host restart).
6. `VERIFY_HOST`: run `host_probe` self-check, confirm OpenBao unsealed, `C21` row counts match, `make check-migrations` clean, and emit C12 `P2` portable-import receipt.

##### Context
Enables painless host replacement or laptop-to-cloud-VM move via encrypted USB-C vault or optional Google Ultra 20 TB without maintaining permanent multi-Mac LAN sync.

##### Priority
`P1`

##### Dependencies
- `tf-p1-f11-t3` (`host_probe` metadata)
- `tf-p1-f11-t4` (`host_session_locks` epoch bump)

##### Predecessors
- `tf-p1-f11-t3`, `tf-p1-f11-t4`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Zero plaintext secrets written to CLI logs, stdout, or unencrypted staging dirs.
- [ ] Non-interactive shell flags only; zero multi-Mac LAN/SSH peer coupling.
- [ ] Round-trip `export -> import` test validates all 6 steps, BLAKE3 checksum verification, and atomic `lock_epoch` increment.
- [ ] **Single Machine Verifier:** `cargo test -p tf-cli portable::tests::six_step_export_import_roundtrip`

##### Activity Log
- `2026-12-28`: Task replaced `tf-cli fleet handoff` with `tf-cli portable export/import` (`usb_vault_crypt` + optional `gdrive_ultra_crypt`).

##### Decisions
- Aborting between Steps 1–4 leaves original `host_session_locks` intact; only Step 5 commits ownership transfer atomically on import.

---

#### `tf-p1-f11-t6` — Build Pluggable Remotes Offboard Drill

- **Bead ID:** `tf-p1-f11-t6`
- **Parent:** `tf-p1-f11`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** C13, `tf-cli` (`crates/tf-lakehouse/src/remote_profile.rs`, `bins/tf-cli/src/archive.rs`)

##### Objective
Implement pluggable `StorageRemoteProfile` (`usb_vault_crypt` at `/Volumes/TrueFillVault`, optional Google Ultra 20 TB `gdrive_ultra_crypt`) and `tf-cli archive migrate-off-gdrive` verified by a zero-loss offboarding drill.

##### Description
Refactor `backup.rs` remote selection behind a typed `StorageRemoteProfile` trait/enum supporting:
- `usb_vault_crypt` (Tier-0 offline encrypted USB-C SSD `rclone crypt` vault at `/Volumes/TrueFillVault`)
- `gdrive_ultra_crypt` (optional Tier-1 Google Ultra 20 TB cloud `rclone crypt` remote; never mandatory)
Implement `tf-cli archive migrate-off-gdrive --target usb_vault_crypt` streaming all encrypted objects to the USB-C vault, recomputing full BLAKE3 equality against `lakehouse_partitions` (and confirming `C21` tax archives match), updating `offsite_remote_profile` pointers only after `100%` checksum verification, and requiring explicit `--confirm-purge` before deleting remote cloud copies.

##### Context
Guarantees zero cloud lock-in if the operator cancels Google Drive Ultra in the future while preserving `HG-03` Tier-0 USB-C durability (`usb_vault_crypt`).

##### Priority
`P1`

##### Dependencies
- `tf-p1-f7-t6` (`rclone crypt` sync & Sunday restore drill)
- `tf-p1-f11-t3` (cold offload `host_probe` wiring)

##### Predecessors
- `tf-p1-f7-t6`, `tf-p1-f11-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Compiles with zero warnings under `rust-app-scaffold v1.2.3` workspace lints (`unsafe_code = "forbid"`, zero `unwrap`/`expect`/`panic` outside `#[cfg(test)]`).
- [ ] Zero plaintext cloud tokens or `rclone` crypt passwords on disk or in Git (OpenBao/env `SecretString` only).
- [ ] Zero-loss offboarding drill test moves a fixture tree from mock `gdrive_ultra_crypt` -> `usb_vault_crypt`, proves `100%` BLAKE3 match, rejects mismatch without flipping pointers, and blocks purge without `--confirm-purge`.
- [ ] **Single Machine Verifier:** `cargo test -p tf-lakehouse remote_profile::tests:: && cargo test -p tf-cli archive::tests::migrate_off_gdrive_zero_loss`

##### Activity Log
- `2026-12-28`: Task updated removing `local_peer_m5` LAN peer sync; primary target is `usb_vault_crypt` (`/Volumes/TrueFillVault`) with optional Google Ultra 20 TB `gdrive_ultra_crypt`.

##### Decisions
- Kept `gdrive_ultra_crypt` strictly optional (`enabled = false` works out of the box using `usb_vault_crypt` at `/Volumes/TrueFillVault`).

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P1_f4_f5_c01_brokers_and_black76](P1_f4_f5_c01_brokers_and_black76.md) | [P1_f6_f7_c13_lakehouse_and_updaters](P1_f6_f7_c13_lakehouse_and_updaters.md) | [P1_f8_f9_api_gateway_and_ui1](P1_f8_f9_api_gateway_and_ui1.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
