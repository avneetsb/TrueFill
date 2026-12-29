# C14 — Experiment, Permutation & Search-Space Registry

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C14` |
| **Build Phase** | Phase 3 |
| **Primary Crates** | `crates/tf-ledger` (shared with [C08](C08_decision_ledger_post_exit_rl.md)) |
| **Helper Modules** | `tf_ledger::registry::{canonicalize,fingerprint,claim,memo,deadzone,counters,coverage}` |
| **Service Binaries** | `tf-research-worker` (`services/research-worker`: O(1) dedup, atomic claim, intermediate NVMe memoization); `tf-api-gateway` (`services/api-gateway`: 7D search-space coverage map, counter & audit APIs) |
| **Docker Containers / macOS `launchd` Daemons** | Native macOS `launchd`: `com.truefill.research-worker` (`QOS_CLASS_UTILITY`, E-Core + Metal); Docker: `truefill-api-gateway`, `truefill-db`, `truefill-redis` (`truefill-redis-cache` `allkeys-lru` for `tf:c14:fp:*`), `truefill-nats` |
| **SeaORM Migration ID(s)** | `m0017_tf_c14_registry_and_c15_compute.rs` (`registry_global_counters`, `fn_prevent_counter_decrement()` + `trg_prevent_counter_decrement`, `registry_holdout_touches`, `registry_trials`, `registry_memo_cache`) + `m0020_tf_c20_chaos_ui_and_sql_roles.rs` (4-role isolation blocking `UPDATE`/`DELETE` resets) |
| **Lint Policy** | `#![forbid(unsafe_code)]` (`[lints] workspace = true`: `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `await_holding_lock`, `exit`, `dbg_macro` = `"deny"`; `crates/arch-tests` **`ARCH-07`** enforces `trg_prevent_counter_decrement`) |
| **Deep Recursive Sub-Spec** | [C08 / C14 / C17 Sub-Spec — Decision Ledger Waterfall, Canonical Registry & AutoFactory Isolation](subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md) |
| **Implementation Plan & Beads** | [P3 — C15 Compute & C14 Registry](../implementation_plan/phase3/P3_f3_c14_permutation_registry.md) (`tf-p3-f3`) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Profitability Pillar** | **(A) Alpha Generation** (Primary) + **(D) Solo-Ops Automation** (Secondary) — per [Pillar 1](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) |
| **Scaffold Reuse** | `PostgreSQL 17`, `Valkey 8` (`tf:c14:*` O(1) cache), `Arrow/Parquet` (NVMe memoized tensors), `NATS JetStream` (`TF_GOVERNANCE_RISK`), `app-pools`, `app-audit`, `app-http`, `app-telemetry` |
| **Upstream Deps** | [C04 Strategy IR](C04_automated_strategy_discovery.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C10 Rules](C10_bitemporal_market_rules_ledger.md), [C13 Lakehouse](C13_medallion_data_pipeline.md) |
| **Downstream Users** | [C02 Optimizer](C02_oms_l5_simulator.md), [C04 Discovery](C04_automated_strategy_discovery.md), [C05 ML](C05_strategy_ml_runtime_management.md), [C06 Regime](C06_market_regime_engine.md), [C07 Position Mgmt](C07_position_management.md), [C17 AutoFactory](C17_autonomous_alpha_loop.md), [C18 Retirement](C18_lifecycle_broker_approval_gates.md), [UI](UI_operator_command_center.md) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Plain-English Problem Statement
When an automated research engine explores thousands of trading ideas overnight, two silent disasters destroy performance if it lacks a scientific memory:
1. **Wasted Redundant Compute:** Shuffling the order of conditions (`(RSI < 30) AND (Trend == Up)` versus `(Trend == Up) AND (RSI < 30)`), adding floating-point jitter (`0.30000000004` versus `0.3`), or re-testing ideas that already failed last month burns hours of CPU and Metal GPU time for zero new knowledge.
2. **Amnesia Overfitting (P-Hacking):** If you test 20,000 ideas across 10 nights but forget the 19,980 losers, standard statistics fool you into thinking your winning strategy survived a 20-trial test instead of a 20,000-trial search. Worse, a live strategy that failed and was retired by [C18](C18_lifecycle_broker_approval_gates.md) can be "rediscovered" next month as a zombie strategy.

**C14 is TrueFill's permanent scientific lab notebook.** It reduces every strategy [AST](../GLOSSARY.md) to a unique canonical shape, computes a cryptographic Blake3 composite fingerprint, skips duplicate or dead/retired experiments in under `0.5 ms`, caches expensive reusable data layers (bars, feature tensors, base signal streams) on NVMe, feeds explicit failure regions ("dead-zone priors") back into [C04](C04_automated_strategy_discovery.md) and [C02](C02_oms_l5_simulator.md), and maintains the **one strictly monotonic global trial counter `N`** powering [C04's DSR](../GLOSSARY.md) and [PBO](../GLOSSARY.md) anti-overfitting gauntlet.

### 1.2 Target User Stories & Operator Outcomes
- **Zero Duplicate Overnight Compute (Solo Operator):** [C17 AutoFactory](C17_autonomous_alpha_loop.md) skips every previously evaluated permutation, dead zone, and C18-retired zombie in O(1) time before spending a single millisecond on backtesting.
- **Fast Multi-Layer Iteration (Quant Researcher):** Test 50 different [C07](C07_position_management.md) pyramiding or option-rolling variants on top of one [C04](C04_automated_strategy_discovery.md) base strategy by loading the memoized base signal stream from NVMe instead of re-parsing years of raw L5 ticks 50 times.
- **Honest Multiple-Testing Audit (Risk Owner):** Inspect the immutable `cumulative_unique_trials_n` and `holdout_touches_count` counters per market universe to confirm that every promoted strategy passed [DSR](../GLOSSARY.md) penalized by *all* historical trials ever attempted.
- **Visual Search-Space Coverage Map (Operator):** Browse a 7-dimension heatmap in the [UI](UI_operator_command_center.md) showing which `(Asset × Timeframe × StrategyFamily × FeatureSet × MLModel × Regime × PositionMgmt)` cells are exhausted dead zones, winners, or high-value unexplored white space.

### 1.3 Success Metrics
| Outcome Metric | Concrete Target | Verification Method |
|---|---|---|
| Pre-flight dedup lookup latency | `< 0.5 ms` p99 (Valkey hit) / `< 5.0 ms` p99 (Postgres fallback) | Criterion + live Valkey/Postgres benchmark |
| Commutative/associative semantic dedup rate | `100%` identical Blake3 hashes across equivalent AST rewrites | Exhaustive 7-pass property test suite |
| Concurrency double-run rate | `0` duplicate evaluations across 16 parallel workers | 16-thread atomic claim stress test |
| Global counter monotonicity | `0` decrements or resets possible (DB trigger enforced) | Negative SQL mutation test |
| Memoization speedup for C07 sweeps | `>= 5.0×` wall-clock speedup on 10 C07 variants over shared C04 base | End-to-end research-worker benchmark |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Under [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), promoting a single overfit strategy without honest multiple-testing penalties typically costs a `₹25 Lakh` solo account `₹1.0–₹2.5 Lakh` in slow live bleed over 60 days. C14 protects solo capital and multiplies workstation research throughput inside the `<= 15 min/day` / `<= 60 min/week` operator cadence through four mechanisms:
1. **Honest DSR Memory (Anti-P-Hacking Shield):** Database-trigger-locked `cumulative_unique_trials_n` (`trg_prevent_counter_decrement`) plus `max_holdout_touches = 1` guarantees every [C04](C04_automated_strategy_discovery.md) candidate faces [DSR](../GLOSSARY.md) `>= 0.95` penalized by **every** unique trial ever run on that dataset family, preventing curve-fit illusions from ever reaching [C18](C18_lifecycle_broker_approval_gates.md) live gates.
2. **Zero-Waste Overnight Compute Multiplier:** 7-pass RFC 8949 Deterministic CBOR canonicalization + `< 0.5 ms` Valkey dedup + `DeadZonePrior` hyperboxes + auto-scaled NVMe layer memoization (**`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`**, `~60%` smaller per `ADR-C13-05`, yielding `7 GiB` on `256 GB` free SSD, `15 GiB` on `512 GB` free SSD, up to `16 GiB` cap; `>= 5.0×` speedup on [C07](C07_position_management.md) sweeps) plus `90d` TTL pruning of verbose trade-trace memo blobs on pruned/losing trials (keeping **100% of BLAKE3 hashes, parameter vectors, and summary metrics forever**) let a single local or cloud host (M2 Air, M4 Pro, M5 Max, or any Linux/macOS VM) explore 5×–10× more genuinely novel alpha space overnight at `$0` cloud compute rent.
3. **180-Day Anti-Zombie Protection:** Live strategies retired by [C18](C18_lifecycle_broker_approval_gates.md) are stamped `RETIRED_WITH_REASON` in Postgres and `tf:c14:zombie:{canonical_ast_hex}` for `180` calendar days, preventing [C17 AutoFactory](C17_autonomous_alpha_loop.md) from rediscovering and wasting weekend operator review minutes on already-failed strategies.
4. **Surgical Rule/Kernel Invalidation Without Lineage Loss:** When [C10](C10_bitemporal_market_rules_ledger.md) fee circulars or [C09](C09_unified_deterministic_kernel.md) kernel versions advance, C14 flags affected rows `is_stale = true` and flushes Valkey keys automatically while keeping `global_n` strictly intact—zero manual cleanup scripts required.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C14-*`)
- **`FR-C14-01` — 7-Pass Deterministic AST Canonicalization:** Before hashing any candidate [C04](C04_automated_strategy_discovery.md) `StrategyIr` tree, execute **7 fixed, deterministic rewrite passes** in exact order:
  1. **`Pass 1 — FlattenAssociative`:** Flatten nested associative N-ary operations (`AND(AND(a, b), c) -> AND[a, b, c]`, `OR`, `ADD`, `MUL`).
  2. **`Pass 2 — EliminateDoubleNegAndDeadConst`:** Fold double negations (`NOT(NOT(x)) -> x`), evaluate constant sub-expressions (`AND(x, true) -> x`, `AND(x, false) -> false`, `OR(x, true) -> true`, `OR(x, false) -> x`), and prune unreachable dead branches.
  3. **`Pass 3 — NormalizeComparisons`:** Orient comparisons consistently so indicators precede numeric literals and lexicographically smaller operands precede larger ones (`30 < RSI(14)` -> `RSI(14) > 30`; `a >= b` -> `b <= a` when `key(b) < key(a)`).
  4. **`Pass 4 — QuantizeNumericParams`:** Snap every numeric literal and parameter to its declared `grid_step` (or `default_param_epsilon = 1e-6`) via `round(val / step) * step`, normalizing `-0.0` to `+0.0` so floating-point noise (`0.30000000004` vs `0.3`) collapses identically.
  5. **`Pass 5 — DeduplicateIdempotentOperands`:** Remove repeated operands inside `AND[...]` and `OR[...]` (`AND[a, a, b] -> AND[a, b]`), and simplify tautologies/contradictions (`AND[a, NOT(a)] -> false`, `OR[a, NOT(a)] -> true`).
  6. **`Pass 6 — SortCommutativeOperands`:** Sort operands of every commutative node (`AND`, `OR`, `ADD`, `MUL`, `EQ`, `NEQ`, `MIN`, `MAX`) lexicographically by their recursively computed canonical byte serialization so `(A AND B)` and `(B AND A)` yield identical trees.
  7. **`Pass 7 — StripMetadataAndCanonicalCbor`:** Strip all presentation metadata (UI node IDs, labels, author comments, creation timestamps), encode via **RFC 8949 Deterministic CBOR** (sorted map keys, minimal-length numeric encoding, definite-length containers), and hash with Blake3 (`domain = "truefill:c14:ast:v1"`) to produce `canonical_ast_hash: [u8; 32]`.
- **`FR-C14-02` — Exact Composite Experiment Fingerprint (Rule-Epoch, Rate-Limit & `MIS`-Only Bound):** Compute the immutable 32-byte Blake3 fingerprint (`domain = "truefill:c14:fp:v1"`) over the exact **12-field** deterministic concatenation binding [C13](C13_medallion_data_pipeline.md)'s `dataset_snapshot_hash`, [C10](C10_bitemporal_market_rules_ledger.md)'s `rules_snapshot_hash`, **`rules_epoch_id`** (covering 2021–2026 lot/expiry/STT/eligibility transitions so stale pre-Budget-2026 winners are **never** conflated with post-Budget-2026 `0.05%` FUT / `0.15%` OPT STT results), **`rate_limit_profile_hash`** (unified per-broker API quota & SEBI OTR `<= 35:1` / `20:1` target profile), and **`execution_product_mode`** (`'MIS_INTRADAY_ONLY'`):
  ```text
  fingerprint = blake3(
      "truefill:c14:fp:v1"
      || canonical_ast_hash
      || normalized_params_cbor
      || ml_spec_hash
      || regime_spec_hash
      || pos_mgmt_hash
      || rms_fee_spec_hash
      || dataset_snapshot_hash
      || rules_snapshot_hash
      || rules_epoch_id
      || rate_limit_profile_hash
      || execution_product_mode   // Strictly "MIS_INTRADAY_ONLY"
      || kernel_version
  )
  ```
- **`FR-C14-03` — O(1) Lookup & Atomic Concurrency Claim Protocol:**
  - Read-through Valkey key `tf:c14:fp:{blake3_hex}` first (`< 0.5 ms`). Valid terminal hits (`PASSED`, `FAILED`, `RETIRED_WITH_REASON`) with `is_stale == false` return immediately with zero compute spent.
  - On cache miss, execute atomic PostgreSQL claim `INSERT INTO registry_trials (...) VALUES (...) ON CONFLICT (fingerprint) DO NOTHING RETURNING trial_id` with a `claim_lease_ttl_sec` (`1_800s` = `30 min`) lease.
  - If `0` rows return and the existing row is `IN_FLIGHT` with `lease_expires_at < now()`, atomically steal the stale lease (`UPDATE ... WHERE verdict = 'IN_FLIGHT' AND lease_expires_at < now()`), incrementing `attempt_count` without double-incrementing `cumulative_unique_trials_n`.
- **`FR-C14-04` — Intermediate Computation Memoization, `90d` Trace-Blob TTL Pruning & Continuous Auto-Scaled LRU Disk Cap:** Cache expensive intermediate Arrow/Parquet tensors (`ResampledBars`, `FeatureTensor`, `BaseSignalStream`, `RegimeTrajectory`) on local NVMe keyed by `memo_key = blake3("truefill:c14:memo:v1" || dataset_snapshot_hash || layer_kind || layer_spec_hash || rules_snapshot_hash)`. Per **`ADR-C13-05`**, retain **100% of permutation BLAKE3 hashes, parameter vectors, and summary metrics forever**, while pruning verbose trade-trace memo blobs of **pruned/losing trials (`verdict = 'FAILED'`) after `90d`**. Enforce **continuous auto-scaled `max_memo_gb = clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`** (`~60%` smaller memo disk) via `host_probe` at startup (yielding **`7 GiB`** on `256 GB` free SSD, **`12 GiB`** on `400 GB` free SSD, **`15 GiB`** on `512 GB` free SSD, up to the **`16 GiB`** cap — works uniformly on M2 Air, M4 Pro, M5 Max, or any Linux/macOS cloud VM) via LRU eviction that deletes only rebuildable Parquet cache files—never touching `registry_trials` hashes/params/metrics or `registry_global_counters`.
- **`FR-C14-05` — Dead-Zone Pruning Priors & Anti-Zombie Enforcement (`cooldown_days = 180`):** Persist an explicit 9-variant `FailReason` enum for every rejected or retired trial (`NegativeAlpha`, `KilledBySlippageFees`, `FailedCpcv`, `FailedDsrOrPbo`, `FragileParamCliff`, `ExcessDrawdown`, `LowTradeCount`, `SyntheticShockFail`, `RetiredWithReason`). Aggregate contiguous parameter-space failures into `DeadZonePrior` hyperboxes fed back into C04 evolutionary search and C02 optimizers. Any `canonical_ast_hash` stamped `RETIRED_WITH_REASON(canonical_ast_hash, reason_code, cooldown_days = 180)` by [C18](C18_lifecycle_broker_approval_gates.md) is recorded with `zombie_cooldown_until_date = today_ist + cooldown_days` (`180` calendar days default, range `[30..3_650]`, mirrored in Valkey `tf:c14:zombie:{canonical_ast_hex}`) and automatically blocked across all minor parameter tweaks until the 180-day cooldown expires AND a new `feature_set_id` or `regime_spec_hash` (or explicit human TOTP override) is supplied.
- **`FR-C14-06` — Strictly Monotonic Global Multiple-Testing Counter (`N`) & Holdout Guard:** Maintain `cumulative_unique_trials_n` and `holdout_touches_count` per `(universe_key, dataset_family)` in PostgreSQL with a **database trigger (`trg_prevent_counter_decrement`)** that hard-blocks any decrement, reset, or row deletion. Atomically increment `cumulative_unique_trials_n` by `+1` **only once** upon finalizing a genuinely new trial (`IN_FLIGHT -> PASSED | FAILED`). **Loop 3 `rl_feedback_directives` Prior Guarantee (`m0023`):** When weekly Loop 3 `JournalLearningBrief` rows in `rl_feedback_directives` suggest discovery priors for C04/C17, they strictly bias candidate *ordering* — **never** skipping trials from counting, **never** decrementing or resetting `global_n`, and **never** consuming duplicate holdout tokens. **Exception (Zero-Tuning Probe):** [C22](C22_autonomous_instrument_screener.md) `S_edge_probe` uses zero parameter tuning (fixed parameterless edge probe for universe tiering) and **NEVER** increments `registry_global_counters.cumulative_unique_trials_n`. Enforce `holdout_touches_count <= max_holdout_touches` (default `1`) per candidate family per dataset snapshot. (Lakehouse storage budget cross-ref: **`~15 GB/yr` live / `~29 GB` 5-yr bootstrap** (`<= 45 GB` ceiling on `256 GB` SSD, incl. `< 120 MB/yr` permanent PG records; *prior `~14 GB/yr` / `~20 GB/yr` figures superseded*).)
- **`FR-C14-07` — Surgical Version Invalidation & 7-Dimension Coverage Matrix:** Track `dataset_snapshot_hash`, `rules_snapshot_hash`, and `kernel_version` as separate indexed columns so upgrading C03/C10 rules (notified via `tf.rules.snapshot.updated`) or fixing a C09 bug flags affected historical rows `is_stale = true` (invalidating their Valkey entries) without erasing lineage or reducing `cumulative_unique_trials_n`. Expose a SQL-aggregated 7-dimension Search-Space Coverage Matrix over `(underlying, timeframe_sec, strategy_family, feature_set_id, ml_model_family, regime_profile_id, pos_mgmt_family)` for C17 Stage 1 and UI heatmaps.

### 2.2 Non-Functional Requirements (`NFR-C14-*`)
| Metric | Exact Target | Verification Method |
|---|---|---|
| Valkey O(1) dedup lookup latency | `< 0.5 ms` p99 | Criterion + local Valkey 8 benchmark |
| PostgreSQL claim latency (cache miss) | `< 5.0 ms` p99 | SQLx pool benchmark at `5_000_000` trial rows |
| AST canonicalization speed | `< 50 µs` p99 for 64-node AST | Criterion micro-benchmark |
| Global counter integrity | Strictly monotonic (`NEW >= OLD` enforced by Postgres trigger) | Negative trigger test suite |
| Memoization cache disk safety | Usage never exceeds `max_memo_gb` for `> 60 seconds` | NVMe eviction watermark stress test |
| Concurrency safety | Zero duplicate evaluations across `16` concurrent `research-worker` threads | Multi-threaded atomic claim test |

### 2.3 Configuration Parameters & Strict Bounds
All parameters live under `[c14]` and are strictly validated on startup; out-of-range values abort startup cleanly (`ConfigValidationError`).

| Config Key | Type | Default | Unit | Valid Range `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `c14.default_param_epsilon` | `f64` | `1e-6` | raw unit | `[1e-9..1e-1]` | Used when a parameter omits explicit `grid_step`; values rounded via `round(v / eps) * eps` |
| `c14.claim_lease_ttl_sec` | `u32` | `1_800` | seconds | `[60..14_400]` | Exactly `30 min` default; stale `IN_FLIGHT` row eligible for takeover when `now() > lease_expires_at` |
| `c14.lease_heartbeat_sec` | `u32` | `300` | seconds | `[15..3_600]` | Must satisfy `lease_heartbeat_sec <= claim_lease_ttl_sec / 3` (startup invariant) |
| `c14.valkey_verdict_ttl_sec` | `u32` | `86_400` | seconds | `[300..604_800]` | Terminal verdicts cached for 24h in `tf:c14:fp:{blake3_hex}`; immediately purged on version invalidation |
| `c14.max_memo_gb` | `u32` | `clamp(floor(usable_free_disk_gb * 0.03), 2, 16)` | GiB | `[2..16]` | Continuous `host_probe` auto-scaled NVMe budget (`ADR-C13-05`: `7 GiB` @ `256 GB` free, `12 GiB` @ `400 GB` free, `15 GiB` @ `512 GB` free, `16 GiB` cap; `~60%` smaller); triggers LRU eviction (`90% -> 75%`) |
| `c14.memo_losing_trace_ttl_days` | `u16` | `90` | calendar days | `[30..365]` | Prunes verbose trade-trace memo blobs of pruned/losing trials after `90d`; **100% of BLAKE3 hashes, parameter vectors & summary metrics stay forever** |
| `c14.memo_evict_high_pct` | `u8` | `90` | percent | `[70..98]` | When disk usage `>= high_pct * max_memo_gb`, sweeper wakes immediately |
| `c14.memo_evict_low_pct` | `u8` | `75` | percent | `[50..85]` | Sweeper evicts oldest `last_accessed_at` files until usage `<= low_pct * max_memo_gb`; must be `< high_pct - 5` |
| `c14.max_holdout_touches` | `u16` | `1` | touches | `[1..3]` | Inclusive cap per `(candidate_family_id, dataset_snapshot_hash)`; touch `max + 1` hard-rejected (`HoldoutBudgetExhausted`) |
| `c14.deadzone_min_failures` | `u16` | `3` | trials | `[1..20]` | Contiguous failures in a parameter hyperbox required to emit hard-exclusion prior (`weight = 1.0`); `< min` emits soft weight `0.50` |
| `c14.zombie_default_cooldown_days` | `u16` | `180` | calendar days | `[30..3_650]` | Matches [C18](C18_lifecycle_broker_approval_gates.md) `tf.c18.retirement_cooldown_days = 180`; suppresses retired `canonical_ast_hash` re-entry until `today_ist > zombie_cooldown_until_date` |
| `c14.max_ast_nodes` | `u16` | `256` | nodes | `[16..1_024]` | ASTs strictly exceeding `max_ast_nodes` are rejected before canonicalization (`AstTooComplex`) |

---

## 3. Out of Scope

- **Executing L5 Backtests or Computing Strategy Metrics:** Owned by [C02 OMS](C02_oms_l5_simulator.md) and [C09 Kernel](C09_unified_deterministic_kernel.md).
- **Designing Strategy Mutation Operators or Calculating DSR/PBO Equations:** Owned by [C04 Strategy Discovery](C04_automated_strategy_discovery.md) (C14 supplies the honest global counter `N` and dead-zone priors).
- **Recording Live Trade Execution Snapshots & Post-Exit Counterfactuals:** Owned by [C08 Decision Ledger](C08_decision_ledger_post_exit_rl.md).
- **Selecting Which Unexplored Cell to Research Tonight:** Owned by [C17 AutoFactory](C17_autonomous_alpha_loop.md) (C14 provides the Coverage Matrix query).

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Precondition | Exact Runtime / Startup Verification Check | Failure Action |
|---|---|---|---|
| `PRE-C14-01` | Every domain spec (`StrategyIr`, `MlSpec`, `RegimeSpec`, `PositionMgmtSpec`, `RmsFeeSpec`) serializes deterministically via RFC 8949 Canonical CBOR. | `tf-ledger` unit tests & CI golden-hash suite assert two serialized copies with shuffled `HashMap` insertion order produce identical Blake3 digests. | CI build fails; runtime rejects non-canonical NaN/Inf floats before hashing. |
| `PRE-C14-02` | C13 provides an immutable `dataset_snapshot_hash` (`[u8; 32]`) bound to C10's `rules_snapshot_hash` (`[u8; 32]`) before any research campaign starts. | C14 `claim_trial()` rejects all-zero hashes and verifies `dataset_snapshot_hash` exists in C13 `lakehouse_snapshots` with matching `rules_snapshot_hash`. | Return `RegistryError::InvalidDatasetOrRulesSnapshot` and block trial execution. |
| `PRE-C14-03` | PostgreSQL trigger `trg_prevent_counter_decrement` is active on `registry_global_counters`. | `research-worker` verifies trigger existence in `pg_trigger` on startup (`tgenabled = 'O'`). | Hard fail startup (`MissingIntegrityTriggerError`). |
| `PRE-C14-04` | `kernel_version` and C10 `rules_snapshot_hash` match the active compiled kernel and loaded bi-temporal rules snapshot. | Startup check verifies `kernel_version` (`blake3(git_sha \|\| Cargo.lock)`) against C09 and `rules_snapshot_hash` against C10 Valkey `tf:rules:snapshot:latest_hash`. | Refuse to claim trials until version stamps match. |
| `PRE-C14-05` | Local NVMe memo directory (`memo_root`) resides on a dedicated writable mount with atomic rename support (`rename(2)`). | Startup probe writes and atomically renames a 4 KiB sentinel file and checks free filesystem capacity against `max_memo_gb`. | Disable NVMe memo writes cleanly (continue Postgres-only dedup) + emit C12 P2 alert (`MEMO_FS_UNAVAILABLE`). |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All v1 functional and non-functional requirements (`FR-C14-01` through `FR-C14-07`, `NFR-C14-*`) are **100% specified** in this document, including all 7 AST canonicalization passes, the 12-field Blake3 composite fingerprint, the atomic PostgreSQL lease-claim protocol, all 9 `FailReason` variants, the NVMe LRU memoization cache, the anti-reset database triggers, monotonic `global_n` protection across Loop 3 `rl_feedback_directives` priors, and the 7-dimension coverage SQL query. Zero v1 gaps remain.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Behavioral Return-Sketch & Host-Locality Columns (Included in v1 DDL):** `registry_trials.return_sketch BYTEA` (supporting optional MinHash behavioral dedup per `RFC-C14-01`) and `registry_memo_cache.host_id TEXT NOT NULL DEFAULT 'local'` ship directly in v1 `m0017` DDL with zero future migration required.
- **Unrestricted Reset/Decrement of `global_n`:** Permanently prohibited by PostgreSQL trigger `trg_prevent_counter_decrement` (`ADR-C14-01`) and `ARCH-07`.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates & Module Layout
```text
crates/tf-ledger/src/registry/
├── mod.rs                # Public ExperimentRegistry facade
├── config.rs             # C14Config with strict [min..max] validation
├── canonicalize.rs       # 7-pass deterministic AST rewriter + RFC 8949 CBOR encoder
├── fingerprint.rs        # CompositeFingerprintInput + Blake3 domain-separated hasher
├── claim.rs              # Valkey O(1) lookup + PostgreSQL atomic ON CONFLICT lease manager
├── memo_cache.rs         # NVMe Arrow/Parquet intermediate store + LRU watermark sweeper
├── deadzone.rs           # 9-variant FailReason + DeadZonePrior hyperbox builder & anti-zombie check
├── counters.rs           # Strictly monotonic global trial N & holdout-touch guard
└── coverage.rs           # 7-dimension Search-Space Coverage Matrix SQL aggregator
```

### 6.2 Exact Rust Structs, Enums & Traits
```rust
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum FailReason {
    NegativeAlpha = 1,        // Raw OOS expectancy <= 0 before costs
    KilledBySlippageFees = 2, // Gross alpha > 0, net <= 0 after C02 L5 + C03 fees
    FailedCpcv = 3,           // Failed Combinatorial Purged Cross-Validation
    FailedDsrOrPbo = 4,       // Failed Deflated Sharpe Ratio(N) or PBO > cap
    FragileParamCliff = 5,    // Failed +/-20% parameter plateau stability check
    ExcessDrawdown = 6,       // Breached C16 drawdown or tail-loss limit
    LowTradeCount = 7,        // Insufficient trade sample size
    SyntheticShockFail = 8,   // Failed C01 Black-76 shock or 2x cost stress test
    RetiredWithReason = 9,    // Permanently retired from live by C18 (anti-zombie)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum TrialVerdict { InFlight = 1, Passed = 2, Failed = 3, RetiredWithReason = 4 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum MemoLayerKind { ResampledBars = 1, FeatureTensor = 2, BaseSignalStream = 3, RegimeTrajectory = 4 }

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CompositeFingerprintInput {
    pub canonical_ast_hash: [u8; 32], pub normalized_params_cbor: Vec<u8>,
    pub ml_spec_hash: [u8; 32], pub regime_spec_hash: [u8; 32],
    pub pos_mgmt_hash: [u8; 32], pub rms_fee_spec_hash: [u8; 32],
    pub dataset_snapshot_hash: [u8; 32], // C13 Blake3 Merkle snapshot hash
    pub rules_snapshot_hash: [u8; 32],   // C10 Blake3 bi-temporal rules snapshot hash
    pub rules_epoch_id: String,          // e.g. "POST_BUDGET_2026_04_01" (2021-2026 lot/expiry/STT/eligibility epoch)
    pub rate_limit_profile_hash: [u8; 32],// Unified broker API quota & OTR <= 35:1 (20:1 target) profile hash
    pub execution_product_mode: String,  // Strictly "MIS_INTRADAY_ONLY" (zero CNC/NRML/swing/BTST)
    pub kernel_version: String,          // C09/C18 blake3(git_sha || Cargo.lock) hex
}

impl CompositeFingerprintInput {
    pub fn compute_blake3(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"truefill:c14:fp:v1"); h.update(&self.canonical_ast_hash);
        h.update(&(self.normalized_params_cbor.len() as u64).to_le_bytes()); h.update(&self.normalized_params_cbor);
        h.update(&self.ml_spec_hash); h.update(&self.regime_spec_hash);
        h.update(&self.pos_mgmt_hash); h.update(&self.rms_fee_spec_hash);
        h.update(&self.dataset_snapshot_hash); h.update(&self.rules_snapshot_hash);
        h.update(&(self.kernel_version.len() as u32).to_le_bytes()); h.update(self.kernel_version.as_bytes());
        *h.finalize().as_bytes()
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ParamExclusionBound {
    pub param_name: String, pub min_val: f64, pub max_val: f64,
    pub fail_reason: FailReason, pub failure_count: u32, pub penalty_weight_f32: f32, // 1.0=hard, 0.25..0.75=soft
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DeadZonePrior {
    pub universe_key: String, pub strategy_family: String, pub ast_skeleton_hash: [u8; 32],
    pub is_zombie_retired: bool, pub bounds: Vec<ParamExclusionBound>,
}

#[derive(Debug, Clone)]
pub enum ClaimOutcome {
    Claimed { trial_id: Uuid, lease_expires_at_ns: i64 },
    CachedHit { trial_id: Uuid, verdict: TrialVerdict, fail_reason: Option<FailReason>, dsr: f32, max_dd_bps: i32 },
    BlockedZombieRetired { retired_trial_id: Uuid, reason_code: String, cooldown_until_date: chrono::NaiveDate, reason_detail: String },
    InFlightByPeer { owner: String, lease_expires_at_ns: i64 },
}

#[async_trait::async_trait]
pub trait ExperimentRegistry: Send + Sync {
    async fn claim_or_lookup(&self, input: &CompositeFingerprintInput, dims: &CoverageDims, worker_id: &str) -> Result<ClaimOutcome, RegistryError>;
    async fn renew_lease(&self, trial_id: Uuid, worker_id: &str) -> Result<i64, RegistryError>;
    async fn finalize_trial(&self, trial_id: Uuid, verdict: TrialVerdict, fail_reason: Option<FailReason>, metrics: &TrialMetrics) -> Result<u64, RegistryError>;
    async fn stamp_retired_zombie(&self, canonical_ast_hash: [u8; 32], c18_audit_id: Uuid, reason_code: &str, cooldown_days: u16, reason_detail: &str) -> Result<chrono::NaiveDate, RegistryError>;
    async fn fetch_dead_zone_priors(&self, universe_key: &str, strategy_family: &str) -> Result<Vec<DeadZonePrior>, RegistryError>;
    async fn touch_holdout(&self, universe_key: &str, candidate_family_id: &str, dataset_snapshot_hash: [u8; 32]) -> Result<u32, RegistryError>;
}
```

### 6.3 Exact PostgreSQL 17 DDL, Valkey, NATS & Parquet Contracts

#### PostgreSQL 17 DDL & Anti-Reset Trigger
```sql
CREATE TABLE registry_global_counters (
    universe_key                TEXT NOT NULL,
    dataset_family              TEXT NOT NULL,
    cumulative_unique_trials_n  BIGINT NOT NULL DEFAULT 0 CHECK (cumulative_unique_trials_n >= 0),
    holdout_touches_count       BIGINT NOT NULL DEFAULT 0 CHECK (holdout_touches_count >= 0),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (universe_key, dataset_family)
);

CREATE OR REPLACE FUNCTION fn_prevent_counter_decrement() RETURNS TRIGGER AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'C14 anti-reset invariant: deleting registry_global_counters rows is forbidden'
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.cumulative_unique_trials_n < OLD.cumulative_unique_trials_n THEN
        RAISE EXCEPTION 'C14 anti-reset invariant: cumulative_unique_trials_n cannot decrease (% -> %)',
            OLD.cumulative_unique_trials_n, NEW.cumulative_unique_trials_n
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.holdout_touches_count < OLD.holdout_touches_count THEN
        RAISE EXCEPTION 'C14 anti-reset invariant: holdout_touches_count cannot decrease (% -> %)',
            OLD.holdout_touches_count, NEW.holdout_touches_count
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_prevent_counter_decrement
    BEFORE UPDATE OR DELETE ON registry_global_counters
    FOR EACH ROW EXECUTE FUNCTION fn_prevent_counter_decrement();

CREATE TABLE registry_holdout_touches (
    candidate_family_id     TEXT NOT NULL,
    dataset_snapshot_hash   BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    touches_used            INTEGER NOT NULL DEFAULT 1 CHECK (touches_used >= 1),
    max_touches_allowed     INTEGER NOT NULL DEFAULT 1 CHECK (touches_used <= max_touches_allowed),
    last_touched_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (candidate_family_id, dataset_snapshot_hash)
);

CREATE TABLE registry_trials (
    trial_id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    fingerprint             BYTEA NOT NULL UNIQUE CHECK (octet_length(fingerprint) = 32),
    canonical_ast_hash      BYTEA NOT NULL CHECK (octet_length(canonical_ast_hash) = 32),
    ast_skeleton_hash       BYTEA NOT NULL CHECK (octet_length(ast_skeleton_hash) = 32),
    universe_key            TEXT NOT NULL,
    dataset_family          TEXT NOT NULL,
    dataset_snapshot_hash   BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    rules_snapshot_hash     BYTEA NOT NULL CHECK (octet_length(rules_snapshot_hash) = 32),
    kernel_version          TEXT NOT NULL,
    -- 7 Coverage Matrix Dimensions
    underlying              TEXT NOT NULL,
    timeframe_sec           INTEGER NOT NULL CHECK (timeframe_sec > 0),
    strategy_family         TEXT NOT NULL,
    feature_set_id          TEXT NOT NULL,
    ml_model_family         TEXT NOT NULL,
    regime_profile_id       TEXT NOT NULL,
    pos_mgmt_family         TEXT NOT NULL,
    -- Verdict & Concurrency Lease
    verdict                 TEXT NOT NULL CHECK (verdict IN ('IN_FLIGHT','PASSED','FAILED','RETIRED_WITH_REASON')),
    fail_reason             TEXT CHECK (fail_reason IS NULL OR fail_reason IN (
                                'NEGATIVE_ALPHA','KILLED_BY_SLIPPAGE_FEES','FAILED_CPCV',
                                'FAILED_DSR_OR_PBO','FRAGILE_PARAM_CLIFF','EXCESS_DRAWDOWN',
                                'LOW_TRADE_COUNT','SYNTHETIC_SHOCK_FAIL','RETIRED_WITH_REASON'
                            )),
    counted_in_global_n     BOOLEAN NOT NULL DEFAULT false,
    is_stale                BOOLEAN NOT NULL DEFAULT false,
    c18_reason_code         TEXT,
    zombie_cooldown_until   DATE,
    lease_owner             TEXT,
    lease_expires_at        TIMESTAMPTZ,
    attempt_count           INTEGER NOT NULL DEFAULT 1 CHECK (attempt_count >= 1),
    dsr_score               REAL,
    oos_sharpe              REAL,
    max_dd_bps              INTEGER,
    trade_count             INTEGER,
    params_json             JSONB NOT NULL,
    metrics_json            JSONB NOT NULL DEFAULT '{}',
    return_sketch           BYTEA,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    finalized_at            TIMESTAMPTZ
);

CREATE INDEX idx_registry_trials_ast_verdict ON registry_trials (canonical_ast_hash, verdict);
CREATE INDEX idx_registry_trials_coverage ON registry_trials (
    underlying, timeframe_sec, strategy_family, feature_set_id, ml_model_family, regime_profile_id, pos_mgmt_family
) WHERE is_stale = false;
CREATE INDEX idx_registry_trials_stale_lease ON registry_trials (lease_expires_at) WHERE verdict = 'IN_FLIGHT';

CREATE TABLE registry_memo_cache (
    memo_key                BYTEA PRIMARY KEY CHECK (octet_length(memo_key) = 32),
    dataset_snapshot_hash   BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    layer_kind              TEXT NOT NULL CHECK (layer_kind IN ('RESAMPLED_BARS','FEATURE_TENSOR','BASE_SIGNAL_STREAM','REGIME_TRAJECTORY')),
    layer_spec_hash         BYTEA NOT NULL CHECK (octet_length(layer_spec_hash) = 32),
    rules_snapshot_hash     BYTEA NOT NULL CHECK (octet_length(rules_snapshot_hash) = 32),
    host_id                 TEXT NOT NULL DEFAULT 'local',
    parquet_path            TEXT NOT NULL,
    blake3_file_checksum    BYTEA NOT NULL CHECK (octet_length(blake3_file_checksum) = 32),
    byte_size               BIGINT NOT NULL CHECK (byte_size > 0),
    last_accessed_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    evicted_at              TIMESTAMPTZ
);

CREATE INDEX idx_registry_memo_lru ON registry_memo_cache (last_accessed_at ASC) WHERE evicted_at IS NULL;
```

#### Search-Space Coverage Matrix SQL Aggregation Query
```sql
SELECT
    underlying,
    timeframe_sec,
    strategy_family,
    feature_set_id,
    ml_model_family,
    regime_profile_id,
    pos_mgmt_family,
    COUNT(*) FILTER (WHERE verdict <> 'IN_FLIGHT')                 AS total_trials,
    COUNT(*) FILTER (WHERE verdict = 'PASSED' AND NOT is_stale)    AS passed_trials,
    COUNT(*) FILTER (WHERE verdict = 'FAILED' AND NOT is_stale)    AS failed_trials,
    COUNT(*) FILTER (WHERE verdict = 'RETIRED_WITH_REASON')        AS retired_trials,
    COUNT(*) FILTER (WHERE is_stale)                               AS stale_trials,
    COALESCE(MAX(dsr_score) FILTER (WHERE verdict = 'PASSED' AND NOT is_stale), -99.0) AS best_dsr,
    CASE
        WHEN COUNT(*) = 0 THEN 'UNEXPLORED'
        WHEN COUNT(*) FILTER (WHERE verdict = 'PASSED' AND NOT is_stale) > 0 THEN 'WINNER_FOUND'
        WHEN COUNT(*) FILTER (WHERE verdict = 'RETIRED_WITH_REASON') > 0
             AND COUNT(*) FILTER (WHERE verdict = 'PASSED' AND NOT is_stale) = 0 THEN 'RETIRED_ONLY'
        WHEN COUNT(*) FILTER (WHERE verdict = 'FAILED' AND NOT is_stale) >= 25 THEN 'EXHAUSTED_DEAD'
        ELSE 'EXPLORING'
    END AS cell_status
FROM registry_trials
WHERE universe_key = $1
GROUP BY 1, 2, 3, 4, 5, 6, 7;
```

#### Valkey 8, NATS JetStream & NVMe Parquet Memo Layout
- **Valkey 8 Keyspace (`app-cache` Seam `S6` Rules):** All `tf:c14:*` keys reside strictly inside `truefill-redis-cache` (`1_792 MiB`, `allkeys-lru`), enforce payload size **`<= 1 MiB`** (large ASTs/metrics stay in PostgreSQL), apply **jittered TTL** (`base_ttl + uniform(0..10%)` to prevent synchronized expiry stampedes), and **forbid `KEYS`** commands (invalidations use indexed key sets + batched `UNLINK` or bounded `SCAN`).
  - `tf:c14:fp:{blake3_hex}` -> Hash `{trial_id, verdict, fail_reason, dsr, max_dd_bps, rules_snapshot_hash, kernel_version, is_stale}` (TTL `86_400s`, purged immediately on version invalidation).
  - `tf:c14:zombie:{canonical_ast_hex}` -> JSON `{c18_audit_id, reason_code, cooldown_until_date, reason_detail}` (TTL `cooldown_days * 86_400`, default `180` days = `15_552_000s` matching [C18](C18_lifecycle_broker_approval_gates.md) `tf.c18.retirement_cooldown_days = 180`; checked before claiming any permutation of a retired AST).
  - `tf:c14:global_n:{universe_key}:{dataset_family}` -> Cached read-only mirror of `cumulative_unique_trials_n` (refreshed atomically on every finalize; Postgres remains authoritative).
- **NATS JetStream Subjects:**
  - `tf.registry.events` — Publishes `TrialFinalized`, `ZombieStamped`, `VersionInvalidated`, `MemoEvicted`.
  - Consumes `tf.rules.snapshot.updated` from [C10](C10_bitemporal_market_rules_ledger.md) to trigger surgical `is_stale = true` invalidation when fee/expiry/lot rules change.
- **NVMe Memoization Parquet Layout:**
  - Directory: `{memo_root}/layer={layer_kind}/ds={dataset_snapshot_hex_12}/{memo_key_hex}.parquet` (written to `.tmp.{pid}` then atomically renamed, Zstd level 3, footer Blake3 verified on read).

### 6.4 Exact Internal & OpenAPI 3.1 Interfaces
| Endpoint / Internal RPC | Method | Request / Parameters | Response Payload | Auth / SLO |
|---|---|---|---|---|
| `/api/v1/registry/coverage` | `GET` | `universe_key, underlying?, strategy_family?, status?` | 7-dimension coverage matrix rows + unexplored white-space count | Operator JWT; `< 80 ms` p99 |
| `/api/v1/registry/counters` | `GET` | `universe_key?` | `cumulative_unique_trials_n`, `holdout_touches_count`, per-family touch table | Operator JWT; `< 15 ms` p99 |
| `/api/v1/registry/trials/{trial_id}` | `GET` | — | Full canonical AST hash, 9 fingerprint inputs, verdict, `FailReason`, metrics, staleness flags | Operator JWT; `< 20 ms` p99 |
| `/api/v1/registry/invalidate` | `POST` | `{dimension: KERNEL\|RULES\|DATASET, old_version, reason}` | Count of rows marked `is_stale = true` + Valkey keys purged (audited in `app-audit`) | Operator JWT + TOTP |
| `/api/v1/registry/memo/stats` | `GET` | — | Used GiB, `max_memo_gb`, hit ratio %, active layer counts, last LRU eviction timestamp | Operator JWT; `< 15 ms` p99 |

### 6.5 Cross-Cluster Integration & Handshake Matrix
| Peer Component | Direction | Exact Handshake Contract (Struct / NATS / Valkey / SQL / Parquet) | Invariants & Failure-Propagation Behavior |
|---|---|---|---|
| [C13 Lakehouse](C13_medallion_data_pipeline.md) & [C10 Rules](C10_bitemporal_market_rules_ledger.md) | Upstream -> C14 | Binds C13 `dataset_snapshot_hash` (`lakehouse_snapshots`) and C10 `rules_snapshot_hash` (`tf:rules:snapshot:latest_hash`) inside `CompositeFingerprintInput`; listens on `tf.rules.snapshot.updated` | Zero/unknown snapshot or C13↔C10 hash mismatch rejects `claim_or_lookup()` (`PRE-C14-02`); rule updates mark old trials `is_stale = true` without decrementing `global_n`. |
| [C04 Discovery](C04_automated_strategy_discovery.md) & [C02 OMS](C02_oms_l5_simulator.md) | Bidirectional | Receives `StrategyIr` for 7-pass canonicalization; returns `ClaimOutcome`, monotonic `cumulative_unique_trials_n` (`N` for DSR), `DeadZonePrior` hyperboxes, and NVMe memoized `BaseSignalStream` / `FeatureTensor` Parquet paths | If C14 is unreachable, C04 fails closed (`PRE-C04-02`) rather than substituting `N = 1`; single-shot holdout breach returns `HoldoutBudgetExhausted` + C12 P2. |
| [C05 ML](C05_strategy_ml_runtime_management.md), [C06 Regime](C06_market_regime_engine.md), [C07 Position Mgmt](C07_position_management.md) | Bidirectional | Fingerprints `ml_spec_hash`, `regime_spec_hash`, and `pos_mgmt_hash`; serves memoized `RegimeTrajectory` and `BaseSignalStream` so C07 parameter sweeps avoid re-parsing L5 ticks (`>= 5.0×` speedup) | Corrupted NVMe memo file fails Blake3 checksum (`EC-C14-10`), deletes safely, and rebuilds transparently from C13 without corrupting trial lineage. |
| [C17 AutoFactory](C17_autonomous_alpha_loop.md) | Bidirectional | Supplies 7-dimension Coverage Matrix SQL (Stage 1), `DeadZonePrior[]` (Stage 2), `< 0.5 ms` Valkey dedup & atomic Postgres claim (Stage 3), honest `global_n` (Stage 4), and `ABLATION_REJECTED_BLOAT` / `SHADOW_FAILED` tagging (Stages 5–6) | 16 concurrent `research-worker` tasks contending on one fingerprint yield exactly `1` `Claimed` lease (`30 min`) and `15` zero-CPU skips; `global_n` increments strictly once. |
| [C22 Instrument Screener](C22_autonomous_instrument_screener.md) | One-Way Read Only | Screener runs zero-parameter-tuning `S_edge_probe` for universe ranking | `S_edge_probe` **NEVER** increments `registry_global_counters.cumulative_unique_trials_n` or consumes holdout tokens. |
| [C18 Approval Gates](C18_lifecycle_broker_approval_gates.md) | Bidirectional | Supplies `cumulative_unique_trials_n` proof for Promotion Dossiers; receives `stamp_retired_zombie(canonical_ast_hash, c18_audit_id, reason_code, cooldown_days = 180)` upon `RETIRED` | Stamps `RETIRED_WITH_REASON` + `zombie_cooldown_until` (`180d`) in Postgres & Valkey `tf:c14:zombie:{canonical_ast_hex}`, blocking C17 zombie rediscovery automatically. |
| [C09 Kernel](C09_unified_deterministic_kernel.md) & [C15 Compute](C15_apple_silicon_compute_engine.md) | Upstream -> C14 | Stamps compiled `kernel_version` (`blake3(git_sha \|\| Cargo.lock)`) into every trial fingerprint; memoized Parquet files read via C15 `16_384`B page-aligned Arrow buffers | Kernel patch updates mark affected historical rows `is_stale = true` while preserving immutable lineage and monotonic `global_n`. |
| [C12 Alerts](C12_notification_alerting_engine.md) & [UI](UI_operator_command_center.md) | C14 -> Downstream | Emits `tf.alerts.emit.p2` (`HOLDOUT_PEEK_BLOCKED`, `MEMO_FS_UNAVAILABLE`) and `tf.alerts.emit.p3` (`C14_SEARCH_SPACE_SATURATION_MILESTONE`); serves 7D coverage heatmaps and counter APIs to UI | Valkey cold restart degrades smoothly to `< 5 ms` Postgres read-through with zero duplicate evaluations. |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

- **Execution Plan & Beads:** [P3 — C15 Compute & C14 Registry](../implementation_plan/phase3/P3_f3_c14_permutation_registry.md) (`tf-p3-f3`), [C08 / C14 / C17 Sub-Spec](subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md), and [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md).
- **Scaffold Seam `S6` (`app-cache`) Guardrails:** Cap every cached `tf:c14:*` entry at **`<= 1 MiB`**, apply **jittered TTL** on writes (`86_400 s` ± jitter for `tf:c14:fp:*`), and ban `KEYS` scans entirely (use deterministic key lookup + `UNLINK` batches on version invalidation).

#### Workspace Crate & Service File Map
C14 lives under `crates/tf-ledger/src/registry/` (`100% #![forbid(unsafe_code)]`), invoked natively by `services/research-worker` (`tf-research-worker` on Apple Silicon E-Cores) and exposed read-only/admin via `services/api-gateway` (`tf-api-gateway`):

```text
crates/tf-ledger/src/registry/
├── mod.rs                # Public ExperimentRegistry trait & Postgres/Valkey facade
├── config.rs             # C14Config strict [min..max] validator via app-config (figment 0.10)
├── canonicalize.rs       # 7-pass deterministic AST rewriter + ciborium 0.2.2 RFC 8949 Canonical CBOR (cmp_value_rfc8949; optional cbor2 1.0.6)
├── fingerprint.rs        # 12-field domain-separated blake3 1.8.9 hasher ("truefill:c14:fp:v1")
├── claim.rs              # Valkey O(1) read-through + PG17 INSERT ... ON CONFLICT 30-min lease manager
├── memo.rs               # NVMe Arrow 60.1.0 / Parquet 60.3.0 (Zstd) memo store, Blake3 checksum & 90%->75% LRU sweeper
├── deadzone.rs           # 9-variant FailReason, DeadZonePrior hyperboxes & 180d tf:c14:zombie:* guard
├── counters.rs           # Monotonic global_n (+1 once on finalize) & registry_holdout_touches guard
└── coverage.rs           # 7-dimension Search-Space Coverage Matrix SQL aggregator for C17 & UI

services/research-worker/src/c14/
├── registry_client.rs    # Wired to app-pools (tf_autofactory_role PG17 + truefill-redis-cache + NATS)
└── memo_sweeper.rs       # Background NVMe LRU eviction loop (auto-scaled: clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB + 90d losing-trace TTL prune) & C10 rules watcher
```

#### `deny.toml`-Verified OSS Crates & `rust-app-scaffold v1.2.3` Reuse
Every dependency inherits root `Cargo.toml` pins (`edition = "2024"`, `resolver = "3"`, `rust-version = "1.95"`, toolchain `1.100.1`) and complies strictly with [Pillar 4 — Rust Ecosystem & Feasibility](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md):
- **Canonical Wire & Hashing (`deny.toml` Verified):** **`ciborium 0.2.2`** (`Apache-2.0`, `cmp_value_rfc8949`; optional drop-in `cbor2 1.0.6`) for strict RFC 8949 Deterministic CBOR after Pass 6 sorted-key canonicalization (never hashing `Debug` strings or `serde_json`), and **`blake3 1.8.9`** (`CC0-1.0 OR Apache-2.0`) for domain-separated AST, 12-field composite fingerprint, and NVMe memo file checksums.
- **Storage, Cache & Memoization:** `sea-orm 2.0` (`app-db` + `app-pools`), `deadpool-redis 0.23` (`app-cache` targeting `truefill-redis-cache`), `async-nats 0.53` (`app-events`), `arrow 60.1.0` + `parquet 60.3.0` (`zstd` feature, `Apache-2.0`), `thiserror 2.0`, `proptest 1.6`, `criterion 0.8`.
- **Scaffold Foundation Crates (Zero Reinvention):**
  - `app-migrations`: Registers **`m0017_tf_c14_registry_and_c15_compute.rs`** (creating `registry_global_counters`, `fn_prevent_counter_decrement()` + `trg_prevent_counter_decrement`, `registry_holdout_touches`, `registry_trials`, `registry_memo_cache`, and 7D/stale-lease/LRU indexes) plus **`m0020_tf_c20_chaos_ui_and_sql_roles.rs`** (restricting `tf_live_role` and `tf_autofactory_role` so resets/deletes are impossible).
  - `app-pools` (**`ARCH-05`**): All Postgres/Valkey/NATS handles constructed strictly via `app-pools`.
  - `app-audit` & `app-auth`: Audits manual `/api/v1/registry/invalidate` and holdout exception calls behind single-use RFC 6238 TOTP.
  - `app-http` & `app-telemetry` (**`ARCH-06`**): Serves `/api/v1/registry/*` through `observe_router` + `--dump-openapi` with Prometheus gauges (`tf_c14_zombie_blocked_total`, `tf_c14_memo_corrupt_total`, hit rate, `global_n`).

#### Ordered Implementation Steps (Phase 3)
1. Land reversible SeaORM migration `m0017_tf_c14_registry_and_c15_compute.rs` with `trg_prevent_counter_decrement` verified by `make check-migrations` and `ARCH-07`.
2. Build `canonicalize.rs` (all 7 passes + `ciborium 0.2.2` canonical CBOR + degenerate constant rejection) and `fingerprint.rs` (`blake3 1.8.9` 12-field composite) with `5_000`-case `proptest` equivalence proof.
3. Build `claim.rs` (Valkey `tf:c14:fp:*` read-through + PG17 `INSERT ... ON CONFLICT DO NOTHING` `30 min` lease + stale takeover) and `counters.rs` (single atomic `+1` `global_n` + `registry_holdout_touches`).
4. Build `deadzone.rs` (9-variant `FailReason`, `DeadZonePrior` hyperboxes, `180d` `tf:c14:zombie:*`) and `memo.rs` (atomic `.tmp.{pid} -> fsync -> rename`, Blake3 read verify, `90% -> 75%` LRU sweeper).
5. Build `coverage.rs` (7-dimension SQL aggregation) and wire `/api/v1/registry/*` endpoints in `tf-api-gateway` plus `tf.rules.snapshot.updated` invalidation listener in `tf-research-worker`.

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 7-Pass Canonicalization, O(1) Dedup & Memoized Evaluation Pipeline
```mermaid
flowchart LR
  REQ["Candidate Experiment\n(C02 | C04 | C05 | C07 | C17)"] --> CAN["7-Pass AST Canonicalizer\n(Flatten -> Fold -> NormCmp -> Quantize\n-> Dedup -> Sort -> RFC8949 CBOR)"]
  CAN --> FP["Blake3 Composite Fingerprint\n(12-Field Domain-Separated Hash)"]
  FP --> ZMB{"Valkey Zombie Check\n(tf:c14:zombie:canonical_ast_hex)"}
  ZMB -->|"RETIRED_WITH_REASON"| BLK["Block Anti-Zombie\n(0 CPU Spent)"]
  ZMB -->|"Clean"| VK{"Valkey O(1) Lookup\n(tf:c14:fp:hex)"}
  VK -->|"HIT (Valid)"| HIT["Return Cached Verdict\n(<0.5ms, 0 CPU)"]
  VK -->|"MISS"| CLM["Atomic Postgres Claim\n(ON CONFLICT DO NOTHING\n30-Min Lease)"]
  CLM -->|"Peer Active"| SKIP["Skip to Next Candidate"]
  CLM -->|"Lease Owned"| MEMO{"NVMe Memo Cache\n(Bars | Features | Signals)"}
  MEMO -->|"Cache Hit"| DELTA["Execute Only Delta Layer\n(e.g., C07 Pyramid Sweep)"]
  MEMO -->|"Cache Miss"| FULL["Full C02/C09/C15 Eval\n+ Atomic Write Memo Parquet"]
  DELTA --> FIN["Finalize Verdict + FailReason\n+ Atomic +1 Global N (Once)"]
  FULL --> FIN
  FIN --> MAP["Update Dead-Zone Priors\n& 7D Coverage Matrix"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef block fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef hit fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef run fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef out fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class REQ,CAN,FP in
  class ZMB,VK,CLM,MEMO gate
  class BLK block
  class HIT,SKIP hit
  class DELTA,FULL run
  class FIN,MAP out
```

### 7.2 Trial Verdict & Concurrency State Machine
```mermaid
stateDiagram-v2
  [*] --> FINGERPRINTED : 7-pass AST + 12-field Blake3 computed
  FINGERPRINTED --> SKIPPED_DUPLICATE : Valid cache/DB hit (0 CPU)
  FINGERPRINTED --> BLOCKED_ZOMBIE : canonical_ast_hash retired by C18
  FINGERPRINTED --> IN_FLIGHT : Atomic INSERT claim succeeded (30m lease)
  IN_FLIGHT --> IN_FLIGHT : Heartbeat renew OR stale lease takeover
  IN_FLIGHT --> PASSED : Survived C04 gauntlet (+1 global N once)
  IN_FLIGHT --> FAILED : Tagged with FailReason 1..8 (+1 global N once)
  PASSED --> RETIRED_WITH_REASON : C18 retires live strategy (FailReason=9)
  PASSED --> STALE_NEEDS_REVERIFY : kernel / rules / data version invalidated
  FAILED --> STALE_NEEDS_REVERIFY : Bug fix invalidated old run
  SKIPPED_DUPLICATE --> [*]
  BLOCKED_ZOMBIE --> [*]
  RETIRED_WITH_REASON --> [*]

  classDef init fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef run fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef pass fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef bad fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef skip fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef stale fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class FINGERPRINTED init
  class IN_FLIGHT run
  class PASSED pass
  class FAILED,BLOCKED_ZOMBIE,RETIRED_WITH_REASON bad
  class SKIPPED_DUPLICATE skip
  class STALE_NEEDS_REVERIFY stale
```

### 7.3 Parallel Multi-Worker Atomic Claim & Stale Lease Takeover Sequence
```mermaid
sequenceDiagram
  autonumber
  participant W1 as Research Worker 1
  participant W2 as Research Worker 2
  participant VK as Valkey (tf:c14:fp:*)
  participant PG as PostgreSQL 17

  rect rgb(219, 234, 254)
    par Concurrent Same Candidate
      W1->>VK: HGETALL tf:c14:fp:{hex}
      W2->>VK: HGETALL tf:c14:fp:{hex}
    end
    VK-->>W1: MISS
    VK-->>W2: MISS
  end
  rect rgb(254, 243, 199)
    W1->>PG: INSERT registry_trials ... ON CONFLICT DO NOTHING RETURNING trial_id
    W2->>PG: INSERT registry_trials ... ON CONFLICT DO NOTHING RETURNING trial_id
    PG-->>W1: RETURNING trial_id (Lease 30m Owned!)
    PG-->>W2: 0 rows -> SELECT shows IN_FLIGHT (lease active)
    W2->>W2: Skip cleanly to next candidate (0 wasted compute)
  end
  alt W1 Finishes Normally
    rect rgb(220, 252, 231)
      W1->>PG: BEGIN; UPDATE verdict, counted_in_global_n=true; UPDATE global_n += 1; COMMIT
      W1->>VK: HSET tf:c14:fp:{hex} (TTL 24h)
    end
  else W1 Crashes (Lease Expires After 30m)
    rect rgb(255, 228, 230)
      W2->>PG: UPDATE registry_trials SET lease_owner=W2, attempt_count+=1 WHERE verdict=IN_FLIGHT AND lease_expires_at < now()
      PG-->>W2: Lease Stolen Safely (global_n NOT double-counted!)
    end
  end
```

### 7.4 State Transition & Guard Table
| From State | To State | Trigger | Guard Condition | Atomic Side Effects |
|---|---|---|---|---|
| `[*]` | `FINGERPRINTED` | Candidate submitted | `ast_nodes <= 256`, finite quantized params, valid `dataset_snapshot_hash` | Produce 32B `canonical_ast_hash` + 32B `fingerprint` |
| `FINGERPRINTED` | `BLOCKED_ZOMBIE` | Anti-zombie lookup | `canonical_ast_hash` exists in `tf:c14:zombie:*` or `verdict='RETIRED_WITH_REASON'` | Increment `tf_c14_zombie_blocked_total`; zero CPU spent |
| `FINGERPRINTED` | `SKIPPED_DUPLICATE` | Valkey / DB lookup | Exact `fingerprint` hit with `verdict IN (PASSED, FAILED)` AND `is_stale = false` | Return cached metrics & verdict; zero CPU spent |
| `FINGERPRINTED` | `IN_FLIGHT` | Atomic SQL `INSERT` | `ON CONFLICT (fingerprint) DO NOTHING RETURNING trial_id` returns 1 row | Set `lease_owner`, `lease_expires_at = now() + 30m`, `counted_in_global_n = false` |
| `IN_FLIGHT` | `IN_FLIGHT` | Stale lease expiry | `verdict = 'IN_FLIGHT' AND lease_expires_at < now()` | Swap `lease_owner`, bump `attempt_count`, extend lease `30m`; `global_n` untouched |
| `IN_FLIGHT` | `PASSED` | C04 gauntlet passed | Caller matches `lease_owner`, `counted_in_global_n = false` | Single DB tx: set `verdict='PASSED'`, `counted_in_global_n=true`, `global_n += 1`, populate Valkey |
| `IN_FLIGHT` | `FAILED` | Gauntlet rejected | Valid `FailReason` (1..8), caller matches `lease_owner`, `counted_in_global_n = false` | Single DB tx: set `verdict='FAILED'`, `fail_reason`, `global_n += 1`, update `DeadZonePrior`, populate Valkey |
| `PASSED` | `RETIRED_WITH_REASON` | C18 retirement event | Valid signed `c18_audit_id` + `reason_code` + `cooldown_days` (`180` default) | Stamp `verdict='RETIRED_WITH_REASON'`, `fail_reason='RETIRED_WITH_REASON'`, `zombie_cooldown_until`, write `tf:c14:zombie:{canonical_ast_hex}` (`TTL = cooldown_days * 86_400`) |
| `PASSED \| FAILED` | `STALE_NEEDS_REVERIFY` | Version invalidation | Operator/release bumps `kernel_version`, C10 `rules_snapshot_hash`, or C13 `dataset_snapshot_hash` | Set `is_stale = true`, purge affected Valkey keys; `global_n` strictly preserved |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Exhaustive Failure Mode & Recovery Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C14-01` | **16 parallel `research-worker` threads submit identical candidate simultaneously** | PostgreSQL unique index on `registry_trials(fingerprint)` | Exactly 1 thread receives `RETURNING trial_id`; 15 peers observe active `IN_FLIGHT` and move immediately to other candidates. | Automatic; `global_n` increments by exactly `1` (`research-worker`). |
| `EC-C14-02` | **Worker process OOMs or gets `SIGKILL`ed mid-backtest while holding lease** | `verdict = 'IN_FLIGHT' AND lease_expires_at < now()` (`30 min` TTL) | Next worker atomically steals stale lease (`attempt_count += 1`); `counted_in_global_n` flag ensures `global_n` is never incremented on crashed attempts. | Automatic on lease expiry (`research-worker`). |
| `EC-C14-03` | **Floating-point representation noise (`0.30000000004` vs `0.3` or `-0.0` vs `+0.0`)** | Pass 4 `QuantizeNumericParams` in `canonicalize.rs` | Snap to `grid_step` (or `1e-6`), convert `-0.0 -> +0.0` before RFC 8949 CBOR encoding so fingerprints match `100%`. | Automatic (`tf-ledger`). |
| `EC-C14-04` | **Shuffled commutative/nested AST (`(B AND (C AND A))` vs `(A AND B AND C)`)** | Passes 1, 5, 6 (`FlattenAssociative`, `Deduplicate`, `SortCommutative`) | Produce byte-identical canonical CBOR and identical `canonical_ast_hash`. | Automatic (`tf-ledger`). |
| `EC-C14-05` | **C17 tries to rediscover a live strategy previously retired by C18** | Valkey `tf:c14:zombie:{canonical_ast_hex}` or Postgres `RETIRED_WITH_REASON` + `zombie_cooldown_until >= today_ist` check | Hard-block before lease claim (`ClaimOutcome::BlockedZombieRetired`), honoring C18's `cooldown_days = 180` across minor parameter tweaks; post-cooldown still requires new `feature_set_id` / `regime_spec_hash` or operator TOTP override. | Automatic anti-zombie shield (`C14` / `C18`). |
| `EC-C14-06` | **C03/C10 fee or lot rule change invalidates past backtest net PnL** | C10 `rules_snapshot_hash` or `kernel_version` mismatch | Mark affected rows `is_stale = true` and flush their Valkey `tf:c14:fp:*` keys; preserve historical records and NEVER decrement `global_n`. | Selective re-verification queue in C11 Lane 3 (`operator`). |
| `EC-C14-07` | **Manual/accidental SQL attempt to reset or decrement `cumulative_unique_trials_n`** | PostgreSQL `trg_prevent_counter_decrement` `BEFORE UPDATE OR DELETE` trigger | Database aborts statement with `check_violation` error; audit log records attempted tamper. | Zero data loss; honest DSR preserved (`PostgreSQL`). |
| `EC-C14-08` | **Candidate family attempts second peek at untouched holdout dataset** | `registry_holdout_touches` `CHECK (touches_used <= max_touches_allowed)` | Hard-reject with `RegistryError::HoldoutBudgetExhausted`; emit C12 P2 alert (`HOLDOUT_PEEK_BLOCKED`). | Requires explicit signed operator audit exception if ever intentionally increased (`C18` / operator). |
| `EC-C14-09` | **Memoization Parquet cache fills NVMe near auto-scaled `max_memo_gb` (`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`)** | Disk usage monitor crosses `memo_evict_high_pct` (`90%`) or losing-trial trace blob exceeds `90d` TTL | Sweeper prunes verbose trade-trace memo blobs of pruned/losing trials (`> 90d`) first, then LRU-deletes oldest `last_accessed_at` Parquet files until `<= 75%` of `max_memo_gb`; **100% of Postgres BLAKE3 hashes, parameter vectors, summary metrics & `global_n` remain untouched**. | Automatic; evicted layer transparently rebuilt on next cache miss (`research-worker`). |
| `EC-C14-10` | **NVMe memoization Parquet file corrupted on disk (bit rot / partial crash write)** | Blake3 file checksum mismatch on read (`blake3_file_checksum`) | Delete corrupted file, mark `evicted_at = now()`, fall back to full computation, and rewrite fresh atomic `.tmp -> rename` cache file. | Automatic self-healing; increment `tf_c14_memo_corrupt_total` (`research-worker`). |
| `EC-C14-11` | **Valkey restarts cold (empty RAM) during overnight C17 campaign** | Valkey `MISS` on every key | Falls back to PostgreSQL `registry_trials` (`< 5 ms`), repopulating `tf:c14:fp:*` and `tf:c14:zombie:*` on read-through. | Automatic warm-up; zero duplicate runs (`research-worker`). |
| `EC-C14-12` | **Valkey contains stale cached verdict after version invalidation** | Invalidation transaction publishes `VersionInvalidated` on `tf.registry.events` + issues Valkey `UNLINK` batch | Every Valkey entry also embeds `kernel_version` and `rules_snapshot_hash`; reader validates exact match before trusting cache hit. | Automatic double-guard against stale reads (`tf-ledger`). |
| `EC-C14-13` | **AST mutator produces degenerate tautology (`RSI > 30 OR RSI <= 30`) or contradiction (`A AND NOT A`)** | Pass 2 & Pass 5 fold tree to constant `true` or `false` | Canonicalizer rejects constant-folded AST with `RegistryError::DegenerateConstantAst` before claiming a trial or incrementing `global_n`. | Automatic pruning of useless mutations (`tf-ledger`). |
| `EC-C14-14` | **Long-running CPCV trial exceeds 30-minute lease while still healthy** | Worker heartbeat timer (`lease_heartbeat_sec = 300s`) | Worker invokes `renew_lease()` every 5 minutes, extending `lease_expires_at` by `30 min`; if worker truly hangs, heartbeat stops and lease safely expires. | Automatic liveness tracking (`research-worker`). |
| `EC-C14-15` | **Dead-zone hyperbox over-prunes an entire strategy family after 1 unlucky noisy trial** | `deadzone_min_failures = 3` threshold check | Single isolated cliff failure emits soft penalty (`0.50`), not hard exclusion; hard exclusion (`1.0`) activates only after `>= 3` contiguous failures or `RetiredWithReason`. | Prevents premature abandonment of valid neighborhoods (`C04` / `C14`). |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped System Race Conditions ([Concurrency & Continuity Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Scenario Affecting C14 | Exact Concurrency & Integrity Defense | Verification Proof |
|---|---|---|---|
| **`RACE-10`** | 16 parallel `tf-research-worker` threads submit algebraically equivalent ASTs simultaneously on a Valkey cache miss | All 16 canonicalize via 7-pass CBOR to the identical 32B BLAKE3 `fingerprint` and race on `INSERT INTO registry_trials ... ON CONFLICT (fingerprint) DO NOTHING RETURNING trial_id` (`1_800 s` lease). Exactly `1` thread wins; `15` skip (`0` wasted GPU/CPU); `global_n` increments strictly by `+1` once on finalize (`counted_in_global_n = false -> true`). | C14 16-thread concurrency stress test (`evaluations == 1`, `delta(global_n) == 1`) |
| **`RACE-09`** | Crashed or paused C11 research worker wakes after lease expiry while a peer already stole the job | C14 pairs C11's monotonic `lease_token` fencing with `finalize_trial()` verifying `lease_owner` + `counted_in_global_n = false`; stale lease takeovers bump `attempt_count` without double-counting `global_n`. | Stale lease takeover drill (`global_n == 1`, never `2`) |
| **`RACE-14`** | Overnight `08:40`/`08:45 IST` Lane 3 preemption (`SIGTERM`/`SIGKILL`) interrupts an in-progress NVMe memo Parquet write | Every memo artifact writes to `{memo_key_hex}.parquet.tmp.{pid}` -> `sync_all()` -> atomic POSIX `rename()` -> `fsync(parent_dir)` before committing `registry_memo_cache`. Startup sweeps orphan `.tmp.*` files; corrupted reads fail Blake3 verification and rebuild transparently. | C13/C14 `SIGKILL` + bit-rot recovery drill (`0` corrupt cache files) |

#### Continuity Proofs & Performance / Data-Integrity Bounds ([Perf & Integrity Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **Cold-Cache & Crash Continuity:** Cold `truefill-redis-cache` restart degrades to `< 5.0 ms` PostgreSQL read-through while warming `tf:c14:fp:*` and `tf:c14:zombie:*`. Version invalidation embeds `kernel_version` + `rules_snapshot_hash` inside Valkey hashes AND purges via `UNLINK`, preventing stale hits even if a pub/sub invalidation message lags.
- **Exact Memory, Storage & Latency Envelopes:**
  - **AST Canonicalization:** `< 50 µs` p99 for `64`-node ASTs (hard cap `max_ast_nodes = 256`).
  - **Dedup & Claim SLAs:** `< 0.5 ms` p99 Valkey hit (`~300 MiB` working set inside `truefill-redis-cache` `1_792 MiB` `allkeys-lru` pool); `< 5.0 ms` p99 PostgreSQL atomic claim at `5_000_000` rows (`~8 GiB` 5-year PG footprint).
  - **Bounded Auto-Scaled NVMe Memo Cache (`ADR-C13-05`):** Compute `c14.max_memo_gb = clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB` dynamically via `host_probe` (`7 GiB` on `256 GB` free SSD, `12 GiB` on `400 GB` free SSD, `15 GiB` on `512 GB` free SSD, up to `16 GiB` hard cap — `~60%` smaller memo disk) under the host lakehouse memo directory. Verbose trade-trace memo blobs of **pruned/losing trials** prune automatically after **`90d`** while keeping **100% of permutation BLAKE3 hashes, parameter vectors, and summary metrics forever**. LRU sweeper triggers at `90%` and trims to `75%` within `<= 60 s` without touching PostgreSQL lineage; delivers `>= 5.0×` speedup on multi-variant [C07](C07_position_management.md) sweeps over `16_384`-byte page-aligned Arrow reads.
  - **Conservation Law 6 (Cryptographic Lineage):** Unbroken BLAKE3 hash binding (`C10 rules_snapshot_hash` + `C13 dataset_snapshot_hash` + `C09 kernel_version` -> 12-field C14 `fingerprint` + trigger-locked `cumulative_unique_trials_n` -> C18 `PromotionDossier` / `283 B` Ed25519 cert).

---

## 9. ADRs & RFCs

### `ADR-C14-01` — Strictly Monotonic Global Trial Counter `N` Enforced by PostgreSQL Trigger
- **Status:** Accepted (v1)
- **Context:** Per-campaign or resettable trial counters make it trivially easy for an autonomous overnight loop to quietly p-hack over months, deploying lucky noise that collapses on live capital.
- **Decision:** Persist `cumulative_unique_trials_n` per `(universe_key, dataset_family)` in PostgreSQL with a `BEFORE UPDATE OR DELETE` trigger (`trg_prevent_counter_decrement`) that makes decrementing, resetting, or deleting the counter impossible at the database layer. Feed this exact `N` directly into C04's Deflated Sharpe Ratio (DSR).
- **Alternatives Considered:** (1) Per-night campaign counter (rejected: hides cumulative selection bias). (2) Application-level check only (rejected: vulnerable to ad-hoc cleanup scripts).
- **Consequences:** Mathematically honest multiple-testing discipline across the entire lifetime of the dataset.

### `ADR-C14-02` — 7-Pass Canonical AST Hashing with Explicit Version-Dimension Columns
- **Status:** Accepted (v1)
- **Context:** Hashing raw JSON strategy specs fails on key order, float jitter, and commutative clauses (`A AND B` vs `B AND A`), while omitting engine/rule/dataset versions conflates obsolete trials from buggy builds with valid trials.
- **Decision:** Run 7 deterministic AST normalization passes into RFC 8949 Deterministic CBOR before Blake3 hashing, and bind C13's `dataset_snapshot_hash`, C10's `rules_snapshot_hash`, and C09's `kernel_version` both inside the 12-field composite fingerprint and as indexed Postgres columns.
- **Alternatives Considered:** (1) SHA-256 of pretty-printed JSON (rejected: low dedup rate). (2) Deleting old rows on engine upgrade (rejected: destroys lineage and breaks global `N`).
- **Consequences:** `100%` semantic duplicate detection on algebraic equivalents plus surgical `is_stale` invalidation without data loss.

### `ADR-C14-03` — Atomic PostgreSQL Lease Claim Paired with Valkey O(1) Read-Through Cache
- **Status:** Accepted (v1)
- **Context:** Checking Valkey alone creates race windows when 16 parallel workers submit identical candidates simultaneously, while querying PostgreSQL on every cache hit adds avoidable round-trip latency during massive sweeps.
- **Decision:** Use Valkey (`tf:c14:fp:{blake3_hex}`) purely as a `< 0.5 ms` read-through cache for immutable terminal verdicts, and enforce concurrency exclusivity strictly through PostgreSQL `INSERT ... ON CONFLICT (fingerprint) DO NOTHING RETURNING trial_id` with a 30-minute renewable lease.
- **Alternatives Considered:** (1) Valkey Redlock as sole authority (rejected: loses durability across Redis/Valkey restarts and complicates atomic `global_n` transactions).
- **Consequences:** Sub-millisecond dedup on hits AND ACID single-execution guarantee across crashes and parallel workers.

### `RFC-C14-01` — Behavioral Return-Stream Correlation Deduplication (MinHash / Sketch)
- **Problem:** Two syntactically distinct ASTs (e.g., `EMA(10) > EMA(20)` versus `MACD(10, 20) > 0` or `RSI(14) < 30` versus `StochK(14) < 20`) produce different `canonical_ast_hash` values yet may generate `> 0.95` correlated daily return streams.
- **Proposal:** On every `PASSED` trial, compute a compact 128-byte signed-return MinHash / SimHash sketch stored in `registry_trials.return_sketch`. Flag candidates whose cosine similarity with an existing winner exceeds `0.92` as `BEHAVIORAL_NEAR_DUPLICATE`, warning C17 before consuming a scarce Stage 6 shadow slot.
- **Target:** v1 Phase 4 (optional config flag, default off).

### `RFC-C14-02` — Cross-Dataset Warm-Start Transfer of Dead-Zone Priors
- **Problem:** When the quarterly C13 Lakehouse data snapshot rolls forward (new `dataset_snapshot_hash`), exact fingerprints change even though deeply broken regions (`KILLED_BY_SLIPPAGE_FEES`, `NEGATIVE_ALPHA`) rarely turn profitable overnight.
- **Proposal:** Allow C04/C17 to inherit prior-snapshot `DeadZonePrior` hyperboxes at a decayed initial penalty weight (`0.50` instead of `1.0`) for the first 30 days after a snapshot roll, permitting selective re-probing while still avoiding the worst dead zones first.

---

## 10. Verification & Acceptance Criteria

### 10.1 Unit & Mathematical Invariant Tests
- [ ] **7-Pass Canonicalization Property Suite:** `5_000` randomized AST equivalences (commutative permutations, nested `AND/OR`, double negations, dead constants, flipped inequalities, float jitter `±1e-8`, `-0.0`, shuffled metadata) produce `100%` identical `canonical_ast_hash` and composite `fingerprint`.
- [ ] **Degenerate AST Rejection Test:** Tautologies (`A OR NOT A`) and contradictions (`A AND NOT A`) are rejected cleanly without touching `global_n`.
- [ ] **12-Field Sensitivity Test:** Mutating any single field among the 12 `CompositeFingerprintInput` fields (including C13 `dataset_snapshot_hash`, C10 `rules_snapshot_hash`, `rules_epoch_id`, `rate_limit_profile_hash`, `execution_product_mode`, or `kernel_version`) changes the Blake3 fingerprint `100%` of the time.

### 10.2 Integration & Contract Tests
- [ ] **16-Thread Concurrency Claim Test:** Launch `16` concurrent worker tasks submitting the exact same candidate fingerprint; assert exactly `1` receives `Claimed`, `15` skip cleanly, and `cumulative_unique_trials_n` increments by exactly `1`.
- [ ] **Anti-Reset Trigger Negative Test:** Attempt `UPDATE registry_global_counters SET cumulative_unique_trials_n = 0` and `DELETE FROM registry_global_counters`; assert PostgreSQL rejects both with `check_violation`.
- [ ] **Anti-Zombie (`cooldown_days = 180`) & Holdout Guard Test:** Stamp a strategy `RETIRED_WITH_REASON` from C18 (`cooldown_days = 180`) and verify C17 re-submission returns `BlockedZombieRetired` with exact `cooldown_until_date` and Valkey `tf:c14:zombie:{canonical_ast_hex}` TTL; attempt a 2nd holdout touch when `max_holdout_touches = 1` and verify `HoldoutBudgetExhausted`.
- [ ] **7D Coverage Matrix SQL Test:** Insert `500` mixed `PASSED`, `FAILED`, `RETIRED_WITH_REASON`, and `is_stale` trials across 7 dimensions and verify exact `cell_status` classification (`UNEXPLORED`, `EXPLORING`, `EXHAUSTED_DEAD`, `WINNER_FOUND`, `RETIRED_ONLY`).

### 10.3 Performance, Scale & Parity Benchmarks
- [ ] **Valkey O(1) Lookup Benchmark:** Verify `< 0.5 ms` p99 over `100_000` cached fingerprints in Valkey 8.
- [ ] **Postgres Claim Benchmark:** Seed `5_000_000` rows in `registry_trials`; verify atomic miss-claim completes in `< 5.0 ms` p99.
- [ ] **Memoization Speedup Benchmark:** Execute `10` distinct [C07](C07_position_management.md) pyramiding/rolling specs over a shared 3-year [C04](C04_automated_strategy_discovery.md) base signal stream; verify `>= 5.0×` speedup vs uncached recomputation and bit-identical PnL outputs.

### 10.4 Fault-Injection & Operational Drills
- [ ] **Stale Lease Crash Takeover Drill:** Claim a trial with a simulated `2s` test TTL, kill worker before finalize, wait `3s`, confirm peer steals lease, finalizes trial, and `cumulative_unique_trials_n` equals `1` (never `2`).
- [ ] **NVMe LRU Eviction & Bit-Rot Drill:** Set `max_memo_gb = 1` in staging, write `1.2 GiB` of memo files, confirm sweeper trims usage to `<= 0.75 GiB` while leaving `registry_trials` untouched; corrupt 1 byte in an active Parquet cache file and confirm automatic Blake3 detection + clean rebuild.

### 10.5 Component Definition of Done (DoD)
Aligned with the 8-gate universal contract in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md), `C14` is complete only when all 8 gates pass with recorded evidence:
1. **Gate 1 — Spec Parity:** All 7 canonicalization passes, 12-field `CompositeFingerprintInput`, 9 `FailReason` variants, `[c14]` bounds, `m0017` DDL tables + `trg_prevent_counter_decrement`, Valkey keys (`tf:c14:fp:*`, `tf:c14:zombie:*`, `tf:c14:global_n:*`), and NATS `tf.registry.events` match this specification 1:1.
2. **Gate 2 — Code Hygiene:** `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` `RegistryError`; structured `tracing` spans carry `strategy_id`, `mode`, `trial_id`, and `fingerprint_prefix`.
3. **Gate 3 — Static, Arch & Deny Gates:** `cargo clippy --workspace --all-targets -- -D warnings` clean (`0` warnings); `cargo test -p arch-tests` passes (`ARCH-02` `#![forbid(unsafe_code)]`, `ARCH-05` `app-pools`, `ARCH-06` `observe_router`/`--dump-openapi`, `ARCH-07` `trg_prevent_counter_decrement` presence); `cargo deny check` green (`ciborium 0.2.2`, `blake3 1.8.9`, `arrow 60.1.0`, `parquet 60.3.0`) on macOS ARM64 & Linux.
4. **Gate 4 — Unit, Property & Causality Tests:** `5_000`-case `proptest` AST equivalence suite (`100%` identical hashes), degenerate tautology/contradiction rejection, and 12-field mutation sensitivity tests pass `100%`.
5. **Gate 5 — Real-Infra Integration Tests:** Passes against real Docker `PostgreSQL 17` (`m0017` `up -> down -> up`, 16-thread `RACE-10` atomic claim, negative SQL `trg_prevent_counter_decrement` check, `180d` anti-zombie & `max_holdout_touches = 1`, 7D coverage matrix), `Valkey 8`, and NVMe Parquet memo store.
6. **Gate 6 — Benchmarks & Latency SLAs:** `criterion 0.8` verifies `< 50 µs` p99 AST canonicalization, `< 0.5 ms` p99 Valkey hit, `< 5.0 ms` p99 Postgres claim at `5M` rows, and `>= 5.0×` memoized C07 sweep speedup.
7. **Gate 7 — Docs & OpenAPI Contracts:** `scripts/dump-and-diff-openapi.sh` + `make contracts` yield `0` diff for `/api/v1/registry/*` endpoints and UI heatmap types; ADRs/RFCs synced in [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md).
8. **Gate 8 — Solo-Ops Runbook, Metrics & Alert Wiring:** Prometheus metrics (`tf_c14_zombie_blocked_total`, `tf_c14_memo_corrupt_total`, memo GiB, dedup hit ratio), C12 `P2`/`P3` alerts (`HOLDOUT_PEEK_BLOCKED`, `MEMO_FS_UNAVAILABLE`), stale-lease takeover drill, and NVMe LRU/bit-rot drills pass `100%`.

### 10.6 Strategy Discovery Coverage Paper UI Reference Screens (`64` Artboards / `16` Pages)
Full gallery in [C04](C04_automated_strategy_discovery.md#106-strategy-discovery-paper-ui-reference-screens-64-artboards--16-pages); key search-coverage & zero-winner views:

![Strategy Discovery — Full-Page Backtest Results & Coverage Heatmap](../design/paper/screens/06-strategy-discovery/06-1-strategy-discovery-full-page-backtest-results.png)
![Strategy Discovery — Edge Cases & Zero Winners](../design/paper/screens/06-strategy-discovery/06-2-strategy-discovery-edge-cases-zero-winners.png)

---

## 11. Traversal

- **Previous:** [C13 — Medallion Data Pipeline](C13_medallion_data_pipeline.md) | **Next:** [C15 — Apple Silicon Compute Engine](C15_apple_silicon_compute_engine.md)
- **Deep Recursive Sub-Spec:** [C08 / C14 / C17 Sub-Spec — Decision Ledger Waterfall, Canonical Registry & AutoFactory Isolation](subspecs/C08_C14_C17_ledger_registry_autofactory_spec.md)
- **Implementation Plan & Beads:** [P3 — C15 Compute & C14 Registry](../implementation_plan/phase3/P3_f3_c14_permutation_registry.md) (`tf-p3-f3`) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem & Feasibility](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Performance & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Connected Components:** [C02 OMS](C02_oms_l5_simulator.md) | [C04 Discovery](C04_automated_strategy_discovery.md) | [C05 ML](C05_strategy_ml_runtime_management.md) | [C06 Regime](C06_market_regime_engine.md) | [C07 Position Mgmt](C07_position_management.md) | [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C10 Rules](C10_bitemporal_market_rules_ledger.md) | [C13 Lakehouse](C13_medallion_data_pipeline.md) | [C15 Compute](C15_apple_silicon_compute_engine.md) | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | [C18 Gates](C18_lifecycle_broker_approval_gates.md) | [C22 Instrument Screener](C22_autonomous_instrument_screener.md) | [UI Cockpit](UI_operator_command_center.md)
