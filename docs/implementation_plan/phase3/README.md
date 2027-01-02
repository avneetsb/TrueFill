# TrueFill Phase 3 — Research, Discovery, Decision Ledger, Apple Silicon Compute (`tf-p3`)

[Implementation Plans](../README.md) | [Bead Dependency Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Master TrueFill Wiki](../../README.md) | [C15 + C14 Child Plan](P3_f1_f2_c15_apple_silicon.md) | [C04 + C07 + C08 + UI v3 Child Plan](P3_f4_f5_c04_strategy_and_c07_position.md) | [Backtest Hardening & Autotuner (`f9`)](P3_f9_backtest_hardening_and_compute_autotuner.md) | [Host Local AI Engines (`f10`)](P3_f10_host_local_ai_engines.md)

---

## 1. Phase 3 Overview & Scope Summary

Phase 3 delivers TrueFill's quantitative research speed layer, honest multiple-testing memory, automated causal strategy discovery, integer-exact position management, zero-paise decision ledger with post-exit counterfactual RL export, and UI v3 research cockpit views across SeaORM 2.0 migrations `m0014`–`m0017` (`14` PostgreSQL 17 tables total: `m0014` C04 = `3`, `m0015` C07 = `3`, `m0016` C08 = `3`, `m0017` C14+C15 = `5`).

| Child Plan File | Features | Leaves | Primary Components & Migrations |
|---|---|---|---|
| [P3_f1_f2_c15_apple_silicon.md](P3_f1_f2_c15_apple_silicon.md) | `tf-p3-f1`, `tf-p3-f2` | `10` (`5 + 5`) | [C15](../../spec/components/C15_apple_silicon_compute_engine.md) (`crates/tf-sys-apple`, `crates/tf-compute`, `m0017`, `5` `launchd` plists) |
| [P3_f3_c14_permutation_registry.md](P3_f3_c14_permutation_registry.md) | `tf-p3-f3` | `6` | [C14](../../spec/components/C14_permutation_search_registry.md) (`crates/tf-ledger::registry`, `m0017`, `ciborium 0.2.2` bytewise) |
| [P3_f4_f5_c04_strategy_and_c07_position.md](P3_f4_f5_c04_strategy_and_c07_position.md) | `tf-p3-f4`, `tf-p3-f5` | `11` (`6 + 5`) | [C04](../../spec/components/C04_automated_strategy_discovery.md) (`m0014`), [C07](../../spec/components/C07_position_management.md) (`m0015`) |
| [P3_f6_f7_f8_c08_ledger_and_ui3.md](P3_f6_f7_f8_c08_ledger_and_ui3.md) | `tf-p3-f6`, `tf-p3-f7`, `tf-p3-f8` | `18` (`6 + 7 + 5`) | [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md) (`m0016`, `m0022` rollups/counterfactuals/RL snapshots), [UI v3](../../spec/components/UI_operator_command_center.md) (Views 6–7) |
| [P3_f9_backtest_hardening_and_compute_autotuner.md](P3_f9_backtest_hardening_and_compute_autotuner.md) | `tf-p3-f9` | `6` | [C04](../../spec/components/C04_automated_strategy_discovery.md), [C09](../../spec/components/C09_unified_deterministic_kernel.md), [C15](../../spec/components/C15_apple_silicon_compute_engine.md) (shared features, 6-pillar gauntlet, stress matrix, Loop 1, 2s autotuner, multi-shard P-core) |
| [P3_f10_host_local_ai_engines.md](P3_f10_host_local_ai_engines.md) | `tf-p3-f10` | `4` | [C15](../../spec/components/C15_apple_silicon_compute_engine.md), [C04](../../spec/components/C04_automated_strategy_discovery.md), [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md), [C10](../../spec/components/C10_bitemporal_market_rules_ledger.md), [C17](../../spec/components/C17_autonomous_alpha_loop.md), [UI](../../spec/components/UI_operator_command_center.md) (host-native Splash/oMLX OpenAI-compatible, `Qwen3.6-35B-A3B-6bit`, Paper `14.10` / `09.7`) |
| **Total Phase 3** | **`10` features (`tf-p3-f1..f10`)** | **`55` atomic leaves** | **`66` total beads (`1` epic + `10` features + `55` leaves)** |

---

## 2. Phase 3 Feature Dependency DAG (`tf-p3-f1..f9`)

```mermaid
flowchart TB
  P2["tf-p2: Phase 2 Exit\n(Deterministic Core, 20/20 Chaos Drills)"]
  P1L["tf-p1-f6-t6: C13 Lakehouse\n(Snapshot Hash, Arrow Reads)"]

  F1["tf-p3-f1: crates/tf-sys-apple\n(5 leaves | 16 KiB, Metal, AMX, QoS, GCD)"]
  F2["tf-p3-f2: C15 tf-compute + m0017 + launchd\n(5 leaves | faer, host_probe, 5-Kernel Parity)"]
  F3["tf-p3-f3: C14 Permutation Registry\n(6 leaves | 7-Pass CBOR, Trigger, 2-16 GiB LRU / 90d Prune)"]
  F4["tf-p3-f4: C04 Strategy Discovery\n(6 leaves | 7 Families, StrategyIr, 6-Stage Gauntlet)"]
  F5["tf-p3-f5: C07 Position Management\n(5 leaves | House-Money <= 1.0R, Rolls, Hedger)"]
  F6["tf-p3-f6: C08 Decision Ledger Core\n(6 leaves | m0016, 0-Paise Waterfall, Spill WAL, HNSW)"]
  F7["tf-p3-f7: C08 Counterfactual RL & Rollups\n(7 leaves | +5m..Expiry, Timing, RL Snapshots, /journal/*)"]
  F8["tf-p3-f8: UI v3 Research Views\n(5 leaves | Strategy Lab, 7D Matrix, Replay, Analytics)"]
  F9["tf-p3-f9: Backtest Hardening & Autotuner\n(6 leaves | Shared Features, 6-Pillar, Loop 1, P-Core)"]
  F10["tf-p3-f10: Host Local AI Engines\n(4 leaves | Splash/oMLX, Qwen3.6-35B, Paper 14.10)"]
  P4["Phase 4 Epic (tf-p4)\n(C05 ML, C06 Regime, C17, C21, UI v4)"]

  P2 --> F1
  P2 --> F3
  P2 --> F6
  P1L --> F2
  P1L --> F3
  F1 --> F2
  F2 --> F4
  F3 --> F4
  F4 --> F5
  F6 --> F7
  F3 --> F8
  F4 --> F8
  F7 --> F8
  F2 & F3 & F4 --> F9
  F2 & F4 --> F10
  F5 --> P4
  F7 --> P4
  F8 --> P4
  F9 --> P4
  F10 --> P4

  classDef ext fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef compute fill:#e0f2fe,stroke:#0369a1,stroke-width:2px,color:#0c4a6e
  classDef registry fill:#f3e8ff,stroke:#7e22ce,stroke-width:2px,color:#581c87
  classDef discovery fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef position fill:#fef3c7,stroke:#b45309,stroke-width:2px,color:#78350f
  classDef ledger fill:#dbeafe,stroke:#1d4ed8,stroke-width:2px,color:#1e3a8a
  classDef ui fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class P2,P1L,P4 ext
  class F1,F2 compute
  class F3 registry
  class F4 discovery
  class F5 position
  class F6,F7 ledger
  class F8 ui
```

---

## 3. Parallel Track Schedule

| Track | Features | Execution Ordering | Primary Host Target |
|---|---|---|---|
| **Track 3A — Apple Silicon Compute** | `tf-p3-f1` -> `tf-p3-f2` | `t1..t5` in `tf-sys-apple`, then `t1..t5` in `tf-compute` + `m0017` + `launchd` | Native `aarch64-apple-darwin` + Linux Docker CI (`faer 0.21.6`) |
| **Track 3B — Permutation Registry** | `tf-p3-f3` | Runs parallel with Track 3A after `tf-p2` + `tf-p1-f6-t6` | Docker PG17 + Valkey 8 (`allkeys-lru`) + NVMe memo root |
| **Track 3C — Discovery, Position** | `tf-p3-f4` -> `tf-p3-f5` | Starts once `tf-p3-f2` + `tf-p3-f3` finish; `tf-p3-f5` consumes C04 AST/signals | `tf-research-worker` (E-core + Metal) + `tf-trading-engine` |
| **Track 3D — Ledger, RL, UI v3** | `tf-p3-f6` -> `tf-p3-f7` -> `tf-p3-f8` | `tf-p3-f6` runs parallel with Track 3A/3B; `tf-p3-f8` joins `f3`, `f4`, `f7` | Docker PG17 + `pgvector` + `tf-event-worker` + `ui/` |

---

## 4. Phase 3 Quantitative Exit Gates

All eight numeric gates below must pass with recorded CI evidence before opening Phase 4 (`tf-p4`):

| Gate | Quantitative Pass Criterion | Verifying Bead(s) |
|---|---|---|
| **G3-1: Feature Causality** | `100%` of C04 features across all 7 families pass prefix-truncation causality (`max_abs_diff <= 1e-12`, `0` repainting). | `tf-p3-f4-t2` |
| **G3-2: Edge Rediscovery** | C04 rediscovers `>= 9/10` planted-edge strategies (`SNR >= 1.5`) while rejecting `>= 990/1_000` (`>= 99%`) random-walk candidates. | `tf-p3-f4-t6` |
| **G3-3: CPU↔Metal Parity** | C15 passes all 5 kernels (Black-76 `<= 1e-5` rel, Indicators `<= 1e-5` rel, Bootstrap KS `p > 0.05`, AMX `<= 1e-12` abs, `infer_batch <= 1e-4` abs); batched Black-76 `>= 100M` prices/sec on Metal. | `tf-p3-f2-t4` |
| **G3-4: C14 Memoization Speed** | `>= 5.0×` speedup across `10` C07 variants sharing C04 base signals; `16`-thread claim test yields `1` `Claimed` + `15` skips + `global_n += 1`; `trg_prevent_counter_decrement` rejects decrements. | `tf-p3-f3-t4`, `tf-p3-f3-t6` |
| **G3-5: Zero-Paise Waterfall** | C08 telescoping attribution sums to exact `net_pnl_paise` (`0 paise` delta across `10_000` proptest trades and `1_000` mixed live/paper trades) enforced by SQL `chk_waterfall_exact_zero`. | `tf-p3-f6-t2`, `tf-p3-f6-t6` |
| **G3-6: `pgvector` HNSW SLA** | Top-20 cosine similarity query finishes in `< 50 ms` p99 at `1_000_000` rows (`ef_search = 64`, `>= 95%` recall@20). | `tf-p3-f6-t5` |
| **G3-7: Postgres Outage Durability** | `60 s` Postgres outage during `500` live/paper trades drops `0` executed trades, emits `0` duplicates on NVMe spill WAL replay, and never stalls C09. | `tf-p3-f6-t4`, `tf-p3-f6-t6` |
| **G3-8: House-Money Safety** | `50_000`-path C07 `proptest` proves worst-case combined stop loss `<= 1.0R` after costs; `allow_averaging_down = false` rejects `100%` of losing-position adds. | `tf-p3-f5-t2`, `tf-p3-f5-t5` |
| **G3-9: Host Local AI & Fallback** | `app-llm` discovers `/v1/models` on keyless loopback Splash/oMLX (`http://127.0.0.1:8000/v1`), strips `<think>…</think>` blocks before JSON parsing, bridges Dockerized workers via `host.docker.internal`, passes `make contracts` + `make ui-check` matching Paper `14.1` / `14.10` / `09.7`, and degrades cleanly to pure Rust when offline. | `tf-p3-f10-t1..t4` |

---

## 5. Phase 3 Epic Bead (`tf-p3`)

#### `tf-p3` — Deliver Phase 3 Compute, Registry, Discovery, Position, Ledger, UI

- **Bead ID:** `tf-p3`
- **Parent:** `tf-root`
- **Type:** `epic`
- **Estimated Effort:** `~275 min (10 features, 55 atomic leaves)`
- **Research Completed:** `yes`
- **Owning Component(s):** [C15](../../spec/components/C15_apple_silicon_compute_engine.md), [C14](../../spec/components/C14_permutation_search_registry.md), [C04](../../spec/components/C04_automated_strategy_discovery.md) ([Sub-Spec](../../spec/subspecs/C04_causal_features_ir_and_gauntlet_math.md)), [C07](../../spec/components/C07_position_management.md), [C08](../../spec/components/C08_decision_ledger_post_exit_rl.md), [UI v3](../../spec/components/UI_operator_command_center.md)

##### Objective
Deliver the full Phase 3 research, compute acceleration, permutation deduplication, causal strategy discovery, integer-exact position management, zero-paise decision ledger, post-exit counterfactual RL exporter, and UI v3 research cockpit views meeting all 8 quantitative exit gates (`G3-1..G3-8`).

##### Description
Executes 8 coordinated features (`tf-p3-f1..f8`) decomposed into 41 `< 5 min` atomic leaves across SeaORM 2.0 migrations `m0014`–`m0017` (`14` PostgreSQL 17 tables):
- **Track 3A (`tf-p3-f1`, `tf-p3-f2`):** Quarantined `crates/tf-sys-apple` (`16_384 B` `PageAlignedBuffer`, `objc2-metal 0.3.2` / `objc2 0.6` / `block2 0.6` Black-76 with Dekker-Knuth double-float, `accelerate-src 0.3.2` AMX BLAS, QoS pinning, GCD memory pressure), safe `crates/tf-compute` (`ComputeBackend` + `faer 0.21.6`), `m0017` `compute_parity_runs`, 2-second crossover autotuner, 5-kernel parity suite, and 5 macOS `launchd` plists (`ml-service:3001`).
- **Track 3B (`tf-p3-f3`):** C14 `m0017` 4-table registry + `trg_prevent_counter_decrement`, 7-pass CBOR AST normalizer (`ciborium 0.2.2` + `cmp_value_rfc8949`, optional `cbor2 1.0.6`), 9-dimension `blake3 1.8.9` fingerprint + `ON CONFLICT` 30-min lease claim, `host_probe`-driven LRU memo cache (`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB` w/ `90d` losing-trial trace pruning) + Valkey read-through (`app_cache::SingleFlightGroup`), `180 d` anti-zombie block + invalidation API, and 16-thread dedup race test.
- **Track 3C (`tf-p3-f4`, `tf-p3-f5`):** C04 `m0014` 3-table catalog, 7 causal feature families + prefix-truncation test, typed dimensional `StrategyIr` EBNF checker, evolutionary (`rand_chacha 0.10.1`, `statrs 0.19.1`) + optional `$0` Ollama generator, 6-stage CPCV/WFO/DSR(`global_n`)/PBO/`2x` cost gauntlet, planted-edge + `1_000` random-walk gate, plus C07 `m0015` 3-table position engine with House-Money `<= 1.0R` pyramiding, scale-outs, F&O expiry rolls, free-trade spread conversion, and cost-aware Delta/Gamma hedging.
- **Track 3D (`tf-p3-f6`, `tf-p3-f7`, `tf-p3-f8`):** C08 `m0016` 3-table monthly-partitioned (`T`, `T+1`, `T+2` + `DEFAULT`; C11 extends rolling to `T+3`) ledger + `vector(64)` HNSW (`app_db::format_vector_literal`), 6-term telescoping zero-paise waterfall, skip coalescing + non-blocking `outbound_persist`, NVMe spill WAL (`60 s` outage tolerance), `pgvector` `< 50 ms` similarity endpoint, `+5m..Expiry` counterfactual L5 replay job, C13 Gold RL Parquet exporter (`Reward_RL`, `arrow 60.1.0` `Metadata`, `parquet 60.3.0`, `datafusion 56.0.0`), grounded Ollama post-mortem + hallucination verifier, replay API, and UI v3 Strategy Lab, 7D coverage, Decision Replay, and HNSW views (`openapi-fetch 0.17.0`, `lightweight-charts 5.4.0`, `@tanstack/react-virtual 3.15.4`, `vite-plugin-pwa 2.0.0`).

##### Context
Aligned with [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) Phase 3, [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0014..m0017`), [RUST_ECOSYSTEM_AND_FEASIBILITY.md](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md), [API_DESIGN_AND_CONTRACTS.md](../../spec/pillars/API_DESIGN_AND_CONTRACTS.md), and [CODING_PRACTICES_AND_REPO_STRUCTURE.md](../../spec/pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md). Child plan files: [P3_f1_f2_c15_apple_silicon.md](P3_f1_f2_c15_apple_silicon.md) and [P3_f4_f5_c04_strategy_and_c07_position.md](P3_f4_f5_c04_strategy_and_c07_position.md).

##### Priority
`P1` (critical path unlocking Phase 4 ML, Regime, AutoFactory, and Tax Desk)

##### Dependencies
- Hard external dependency: `tf-p2` (100% green deterministic core, `20/20` C20 chaos drills `D01..D20`, `ARCH-14` `MIS`-only & zero-manual-trade, `m0024` `18` migrations / `120` tables, micro-live reconciliation).
- Cross-phase data-plane dependency: `tf-p1-f6-t6` (C13 Medallion Lakehouse snapshot hashes & Arrow Parquet reads).

##### Predecessors
- `tf-p0` (Bootstrap, 6 spikes, `ARCH-01..ARCH-13`; `ARCH-14` lands in `tf-p2-f13-t3`).
- `tf-p1` (C10 incl. 5-yr rules & `18` updaters, C11, C12, C01 Dhan+Zerodha, C13 `~15 GB/yr` live / `~29 GB` 5-yr bootstrap, UI v1).
- `tf-p2` (C03, C16, C02, C09, C18, C19, Fyers MCX + `LiveBrokerAccountState` + Top-20 `RACE-26` + `08:45 IST` `RACE-25` + `IntradayMisOrder`/`ARCH-14` + SEBI guards, C20 `20/20` drills `D01..D20`, UI v2).

##### Impediments
- `none` (specs locked; `burn-tch`/`burn-flex`/`ort`/`pyo3` explicitly banned in `deny.toml`).

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-14`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched.
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `make check && make contracts && cargo test -p tf-compute -p tf-ledger -p tf-strategy -p tf-position && cargo test -p arch-tests`

##### Activity Log
- `2026-12-27`: Epic `tf-p3` created in recursive Beads implementation plan (`8` features, `41` atomic leaves).
- `2026-12-29`: Extended `tf-p3-f7` (`t5..t7`) and `tf-p3-f8` (`t5`) consuming `m0022` C08 rollup/timing/RL tables, and added `tf-p3-f9` ([`P3_f9_backtest_hardening_and_compute_autotuner.md`](P3_f9_backtest_hardening_and_compute_autotuner.md), `6` leaves), bringing Phase 3 to `9` features / `51` atomic leaves / `61` total beads.
- `2026-12-31`: Added `tf-p3-f10` ([`P3_f10_host_local_ai_engines.md`](P3_f10_host_local_ai_engines.md), `4` leaves) for host-native OpenAI-compatible **Splash** and **oMLX** local AI engines (`ADR-C15-05`, shared `mlx-community/Qwen3.6-35B-A3B-6bit` checkpoint, live Paper `14.1`/`14.10`/`09.7`), bringing Phase 3 to `10` features / `55` atomic leaves / `66` total beads.

##### Decisions
- Pure-Rust ML/GPU stack (`objc2 0.6`, `objc2-metal 0.3.2`, `block2 0.6`, `candle-core 0.11.1`, `candle-nn 0.11.1`, `faer 0.21.6`, `accelerate-src 0.3.2`, `rtrb 0.3.1`, `ciborium 0.2.2` with explicit `cmp_value_rfc8949` bytewise map key sort / optional `cbor2 1.0.6`, `statrs 0.19.1`, `rand_chacha 0.10.1`, `blake3 1.8.9`, `arrow 60.1.0`, `parquet 60.3.0`, `datafusion 56.0.0`); `burn-tch`, `burn-flex`, `gemm-f16`, `ort`, and `pyo3` remain banned.
- `unsafe` stays quarantined strictly to `crates/tf-sys-apple` (and Phase 2's `crates/tf-shm`); all other Phase 3 crates enforce `#![forbid(unsafe_code)]`.

---

## 6. Navigation & Cross-Links

- **Parent Plan Hub:** [implementation_plan/README.md](../README.md)
- **Dependency Ledger:** [implementation_plan/BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Child Plan 1:** [P3_f1_f2_c15_apple_silicon.md](P3_f1_f2_c15_apple_silicon.md) (`tf-p3-f1..f3`, `16` leaves)
- **Child Plan 2:** [P3_f4_f5_c04_strategy_and_c07_position.md](P3_f4_f5_c04_strategy_and_c07_position.md) (`tf-p3-f4..f8`, `25` leaves)
- **Child Plan 3:** [P3_f9_backtest_hardening_and_compute_autotuner.md](P3_f9_backtest_hardening_and_compute_autotuner.md) (`tf-p3-f9`, `6` leaves)
- **Child Plan 4:** [P3_f10_host_local_ai_engines.md](P3_f10_host_local_ai_engines.md) (`tf-p3-f10`, `4` leaves)
- **Master Wiki Root:** [README.md](../../README.md) | [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md)
