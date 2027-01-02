# TrueFill Implementation Plan — Phase 3 (`tf-p3-f3`): C14 Permutation & Search Registry (`m0017`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p3-f3` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P3_F3["tf-p3-f3\n(Atomic Leaf Beads)"]
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P3_F3 f0
```

---
## 4. Feature `tf-p3-f3` — C14 Permutation & Search Registry (`m0017`)

#### `tf-p3-f3` — Implement C14 Permutation Search Registry

- **Bead ID:** `tf-p3-f3`
- **Parent:** `tf-p3`
- **Type:** `feature`
- **Estimated Effort:** `~30 min (6 atomic leaves)`
- **Research Completed:** `yes`
- **Owning Component(s):** [C14 Permutation & Search Registry](../../spec/components/C14_permutation_search_registry.md) (`crates/tf-ledger/src/registry/`, `m0017`)

##### Objective
Implement C14's anti-p-hacking trial registry: 4 PostgreSQL 17 tables + trigger-locked monotonic `cumulative_unique_trials_n`, 7-pass deterministic CBOR AST normalizer (`ciborium 0.2.2`, explicit `cmp_value_rfc8949` bytewise map key sort, optional `cbor2 1.0.6`), 9-dimension `blake3 1.8.9` fingerprint + `ON CONFLICT` 30-min lease claim, `host_probe`-driven LRU NVMe memo cache (`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB` w/ `90d` losing-trial trace pruning; C22 `edge_probe` strictly isolated from `global_n`) + Valkey O(1) read-through, `180 d` anti-zombie block + invalidation API, and 16-thread parallel dedup verification.

##### Description
Lives inside `crates/tf-ledger/src/registry/` (`#![forbid(unsafe_code)]`), supplying `ExperimentRegistry` to `tf-research-worker` and read/admin endpoints (`/api/v1/registry/*`) to `tf-api-gateway`.

##### Context
Grounded in [C14 Sections 6.1–6.6, 10](../../spec/components/C14_permutation_search_registry.md), [SUB-C04 Section 2.3](../../spec/subspecs/C04_causal_features_ir_and_gauntlet_math.md), and [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0017`).

##### Priority
`P1` (blocks `tf-p3-f4` and `tf-p3-f8`)

##### Dependencies
- `tf-p2-f4-t7` (C09 `kernel_version` hash contract).
- `tf-p1-f6-t6` (C13 `dataset_snapshot_hash` contract).

##### Predecessors
- `tf-p2-f4-t7`, `tf-p1-f6-t6`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger registry && cargo test -p arch-tests -- arch_07`

##### Activity Log
- `2026-12-27`: Feature `tf-p3-f3` created with 6 atomic leaves (`tf-p3-f3-t1..t6`).

##### Decisions
- PostgreSQL `ON CONFLICT` lease claim is authoritative; Valkey `tf:registry:fp:*` serves purely as an O(1) read-through cache for terminal verdicts (`ADR-C14-03`).

---

#### `tf-p3-f3-t1` — Add m0017 C14 Registry Tables

- **Bead ID:** `tf-p3-f3-t1`
- **Parent:** `tf-p3-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C14](../../spec/components/C14_permutation_search_registry.md) (`crates/app-migrations/src/m0017_tf_registry_and_compute.rs`)

##### Objective
Add all 4 C14 PostgreSQL 17 tables (`registry_global_counters`, `registry_holdout_touches`, `registry_trials`, `registry_memo_cache`), coverage/lease/LRU indexes, and the `fn_prevent_counter_decrement` + `trg_prevent_counter_decrement` anti-reset trigger to `m0017`.

##### Description
Extend `crates/app-migrations/src/m0017_tf_registry_and_compute.rs` with the exact DDL from [C14 Section 6.3](../../spec/components/C14_permutation_search_registry.md): `registry_global_counters`, `fn_prevent_counter_decrement()` (`BEFORE UPDATE OR DELETE`, raising `check_violation` on delete or decrement of `cumulative_unique_trials_n` / `holdout_touches_count`), `registry_holdout_touches` (`CHECK (touches_used <= max_touches_allowed)`), `registry_trials` (32B bytea hashes, 7 coverage dims, 9-variant `FailReason` check, `idx_registry_trials_coverage`, `idx_registry_trials_stale_lease`, `idx_registry_trials_ast_verdict`), and `registry_memo_cache` (`idx_registry_memo_lru`). Drop trigger and function before tables in `down()`.

##### Context
Enforces `ADR-C14-01` and `ARCH-07` at the database layer so no reset script can erase multiple-testing history.

##### Priority
`P1`

##### Dependencies
- `tf-p3-f2-t1` (extends `m0017` cleanly in one migration).

##### Predecessors
- `tf-p3-f2-t1`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no OpenAPI route).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p app-migrations m0017_anti_reset_trigger && cargo test -p arch-tests -- arch_07`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f3`.

##### Decisions
- Complete `m0017` with exactly 5 tables total (`4` C14 + `1` C15 `compute_parity_runs`).

---

#### `tf-p3-f3-t2` — Implement Seven-Pass CBOR AST Normalizer

- **Bead ID:** `tf-p3-f3-t2`
- **Parent:** `tf-p3-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C14](../../spec/components/C14_permutation_search_registry.md) (`crates/tf-ledger/src/registry/canonicalize.rs`)

##### Objective
Implement the 7-pass deterministic AST canonicalizer emitting RFC 8949 Deterministic CBOR (`ciborium 0.2.2` with explicit `cmp_value_rfc8949` bytewise map key sort, optional `cbor2 1.0.6`) and domain-separated `blake3 1.8.9` `canonical_ast_hash` (`"truefill:registry:ast:v1"`) with `5_000`-case `proptest` equivalence verification.

##### Description
Create `crates/tf-ledger/src/registry/canonicalize.rs` executing in strict order: (1) `FlattenAssociative` (`AND/OR/ADD/MUL`), (2) `EliminateDoubleNegAndDeadConst` (rejecting tautologies `A OR NOT A` and contradictions `A AND NOT A`), (3) `NormalizeComparisons` (`Ind < Lit`), (4) `QuantizeNumericParams` (`grid_step`, `-0.0 -> +0.0`), (5) `DeduplicateIdempotentOperands`, (6) `SortCommutativeOperands` (lexicographic CBOR bytes), (7) `StripMetadataAndCanonicalCbor` via `ciborium 0.2.2` (explicit `cmp_value_rfc8949` bytewise map key sort, optional `cbor2 1.0.6`) + `blake3 1.8.9`. Enforce `max_ast_nodes = 256` and `< 50 µs` p99 for `64`-node ASTs.

##### Context
Matches [SUB-C04 Section 2.3](../../spec/subspecs/C04_causal_features_ir_and_gauntlet_math.md) worked equivalence trace and `ADR-C14-02`.

##### Priority
`P1`

##### Dependencies
- `tf-p2`

##### Predecessors
- `tf-p2`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: pure library module).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger registry::canonicalize`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f3`.

##### Decisions
- Reject degenerate tautologies and contradictions before inserting into `registry_trials` so `global_n` never inflates on nonsense ASTs.

---

#### `tf-p3-f3-t3` — Implement Nine-Dimension Fingerprint Lease Claim

- **Bead ID:** `tf-p3-f3-t3`
- **Parent:** `tf-p3-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C14](../../spec/components/C14_permutation_search_registry.md) (`crates/tf-ledger/src/registry/{fingerprint,claim,counters}.rs`)

##### Objective
Implement the 9-field BLAKE3 `CompositeFingerprintInput` hasher (`"truefill:registry:fp:v1"`), atomic PostgreSQL `INSERT ... ON CONFLICT (fingerprint) DO NOTHING RETURNING trial_id` `30 min` renewable lease claimer, stale-lease takeover, and `touch_holdout()` single-shot counter guard.

##### Description
Build `fingerprint.rs` hashing all 9 dimensions (`canonical_ast_hash`, `normalized_params_cbor`, `ml_spec_hash`, `regime_spec_hash`, `pos_mgmt_hash`, `rms_fee_spec_hash`, C13 `dataset_snapshot_hash`, C10 `rules_snapshot_hash`, C09 `kernel_version`) with explicit length prefixes. Build `claim.rs` performing atomic `ON CONFLICT` claims (`lease_expires_at = now() + interval '30 minutes'`), `renew_lease`, stale-lease takeover (`WHERE verdict = 'IN_FLIGHT' AND lease_expires_at < now()`), and transactional `finalize_trial` setting `counted_in_global_n = true` and incrementing `cumulative_unique_trials_n` strictly once. Build `counters.rs` enforcing `max_holdout_touches = 1` in `registry_holdout_touches`.

##### Context
Eliminates duplicate compute (`RACE-10`) and crash double-counting under C11 Lane 3 parallel workers.

##### Priority
`P1`

##### Dependencies
- `tf-p3-f3-t1`, `tf-p3-f3-t2`, `tf-p1-f6-t6`, `tf-p2-f4-t7`

##### Predecessors
- `tf-p3-f3-t1`, `tf-p3-f3-t2`, `tf-p1-f6-t6`, `tf-p2-f4-t7`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no DDL/API change).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger registry::fingerprint registry::claim registry::counters`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f3`.

##### Decisions
- Fail closed (`PRE-C14-02`) on zero/unknown `dataset_snapshot_hash` or `rules_snapshot_hash`; never substitute local `N = 1`.

---

#### `tf-p3-f3-t4` — Build Profile-Driven LRU Memoization Cache

- **Bead ID:** `tf-p3-f3-t4`
- **Parent:** `tf-p3-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C14](../../spec/components/C14_permutation_search_registry.md) (`crates/tf-ledger/src/registry/memo_cache.rs`)

##### Objective
Implement the bounded `host_probe`-driven NVMe Parquet memoization cache (`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`; `90%` trigger -> `75%` trim watermark + `90d` losing-trial trace blob pruning, atomic `.tmp.{pid}` rename, BLAKE3 footer check) paired with Valkey O(1) read-through (`app-cache` `S6`, `tf:registry:fp:{blake3_hex}`, `<= 1 MiB`, `86_400 s ± 10%` jittered TTL, no `KEYS`).

##### Description
Create `memo_cache.rs` storing intermediate `MemoLayerKind` partitions (`ResampledBars`, `FeatureTensor`, `BaseSignalStream`, `RegimeTrajectory`) at `{memo_root}/layer={layer_kind}/ds={dataset_snapshot_hex_12}/{memo_key_hex}.parquet` compressed with Zstd level 3. On read, verify `blake3 1.8.9` file checksum (`EC-C14-10`: delete corrupt file, increment `tf_registry_memo_corrupt_total`, return miss so caller rebuilds transparently). Run LRU eviction over `registry_memo_cache` (`idx_registry_memo_lru`) trimming from `90%` down to `75%` of the dynamic `host_probe` budget (`max_memo_gib = clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`) and prune losing-trial trace blobs older than `90 d` (`ADR-C13-05`) without touching `registry_trials` ledger rows. Wire `app-cache` (`S6`: `app_cache::get_or_load_json` + `app_cache::SingleFlightGroup`, `<= 1 MiB` value cap, `±10%` jittered TTL, **no `KEYS`** / `arch-tests::no_dangerous_redis_commands` / batched `UNLINK` invalidations) Valkey O(1) read-through for `tf:registry:fp:*` and `tf:registry:global_n:*` degrading cleanly to Postgres `< 5 ms` on cache miss.

##### Context
Delivers `>= 5.0×` speedup on C07 position-management sweeps reusing C04 base signal streams (Exit Gate `G3-4`).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f3-t3`

##### Predecessors
- `tf-p3-f3-t3`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no DDL/API change).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger registry::memo_cache`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f3`.

##### Decisions
- Put `tf:registry:fp:*` strictly inside `truefill-redis-cache` (`allkeys-lru`), never competing with `truefill-redis-safety` (`noeviction`).

---

#### `tf-p3-f3-t5` — Expose Anti-Zombie Block Invalidation API

- **Bead ID:** `tf-p3-f3-t5`
- **Parent:** `tf-p3-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C14](../../spec/components/C14_permutation_search_registry.md) (`crates/tf-ledger/src/registry/{deadzone,coverage}.rs`, `services/api-gateway`)

##### Objective
Implement the `180`-day anti-zombie block (`stamp_retired_zombie`, `tf:registry:zombie:{canonical_ast_hex}`), `DeadZonePrior` hyperbox builder, 7D coverage matrix SQL aggregator, and `/api/v1/registry/{coverage,counters,trials/{trial_id},invalidate,memo/stats}` OpenAPI 3.1 endpoints.

##### Description
Build `deadzone.rs` implementing `stamp_retired_zombie` (default `cooldown_days = 180`, TTL `15_552_000 s` in Valkey, returning `ClaimOutcome::BlockedZombieRetired` on re-submission) and `fetch_dead_zone_priors`. Build `coverage.rs` executing the exact 7-dimension SQL aggregation (`UNEXPLORED`, `EXPLORING`, `EXHAUSTED_DEAD`, `WINNER_FOUND`, `RETIRED_ONLY`). Wire all 5 OpenAPI 3.1 routes in `services/api-gateway` through `observe_router` (`POST /api/v1/registry/invalidate` requires Operator JWT + `X-TOTP-Code`, sets `is_stale = true`, purges Valkey `tf:registry:fp:*`, records `app-audit`, and never decrements `global_n`). Subscribe `tf-research-worker` to `tf.rules.snapshot.updated` for surgical rule invalidation.

##### Context
Connects C14 directly to C18 retirement cooldown (`180 d`), C04/C17 search steering, and UI v3 `tf-p3-f8-t2`.

##### Priority
`P1`

##### Dependencies
- `tf-p3-f3-t3`

##### Predecessors
- `tf-p3-f3-t3`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger registry::deadzone registry::coverage && make contracts`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f3`.

##### Decisions
- `POST /api/v1/registry/invalidate` strictly forbids deleting rows or touching `registry_global_counters`.

---

#### `tf-p3-f3-t6` — Verify Sixteen-Thread Parallel Dedup Race

- **Bead ID:** `tf-p3-f3-t6`
- **Parent:** `tf-p3-f3`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C14](../../spec/components/C14_permutation_search_registry.md) (`crates/tf-ledger/tests/registry_dedup_race.rs`)

##### Objective
Write and pass real-Postgres + Valkey integration tests covering 16-thread concurrent lease claims, stale-lease crash takeover, `trg_prevent_counter_decrement` negative checks, `180 d` anti-zombie rejection, and `max_holdout_touches = 1` enforcement.

##### Description
Create `crates/tf-ledger/tests/registry_dedup_race.rs` against ephemeral Docker PG17 + Valkey 8 (`app-testkit`):
1. Spawn `16` concurrent tokio tasks calling `claim_or_lookup` on identical fingerprint; assert exactly `1` `Claimed`, `15` `InFlightByPeer`/`CachedHit`, and `cumulative_unique_trials_n` increments strictly by `1`.
2. Claim with `2 s` test TTL, drop owner, sleep `3 s`, steal lease from peer, finalize, assert `global_n == 1`.
3. Execute `UPDATE registry_global_counters SET cumulative_unique_trials_n = 0` and `DELETE FROM registry_global_counters`; assert PostgreSQL rejects both with `check_violation`.
4. Stamp `RETIRED_WITH_REASON` (`cooldown_days = 180`), assert re-submission returns `BlockedZombieRetired`; assert second `touch_holdout()` returns `HoldoutBudgetExhausted`.
5. Seed `500` trials across 7 dimensions and verify all 5 `cell_status` values.

##### Context
Proves Phase 3 Exit Gate `G3-4` (`RACE-10`) and [C14 Section 10.2–10.4](../../spec/components/C14_permutation_search_registry.md).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f3-t3`, `tf-p3-f3-t4`, `tf-p3-f3-t5`

##### Predecessors
- `tf-p3-f3-t3`, `tf-p3-f3-t4`, `tf-p3-f3-t5`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: integration test only).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-ledger --test registry_dedup_race -- --nocapture`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f3`.

##### Decisions
- Run the 16-thread claim barrier using `tokio::sync::Barrier` so all tasks collide on `INSERT ... ON CONFLICT` simultaneously.

---

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P3_f1_f2_c15_apple_silicon](P3_f1_f2_c15_apple_silicon.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
