# TrueFill Implementation Plan — Phase 2 (`tf-p2-f4`): C09 Unified Deterministic Kernel (`m0013`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p2-f4` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P2_F4["tf-p2-f4\n(Atomic Leaf Beads)"]
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P2_F4 f0
```

---
### Feature `tf-p2-f4` — Build C09 deterministic kernel

#### `tf-p2-f4` — Build C09 unified kernel
- **Bead ID:** `tf-p2-f4`
- **Parent:** `tf-p2`
- **Type:** `feature`
- **Estimated Effort:** `7 atomic tasks (~35 min total)`
- **Research Completed:** `yes`
- **Owning Component(s):** `C09` (`crates/tf-kernel`, `crates/arch-tests`, `services/trading-engine`, `bins/tf-cli`, `crates/app-migrations`)

##### Objective
Implement TrueFill's single pure deterministic 10-stage `step()` kernel, `ARCH-08` mandatory safety constructor, 4-stream `ChaCha8Rng` (`rand_chacha 0.10.1`), `TFWL` CRC32C binary WAL with JetStream mirror, 4× `rtrb 0.3.1` `SpscRing128` P-core shell, and `tf-cli replay bisect` verified over `5_000_000` events.

##### Description
Unifies Backtest, Train/RL, Optimize, Paper, and Live onto one exact compiled function `step(&mut KernelState, KernelEvent) -> SmallVec<[KernelCommand; 8]>` with zero ambient clocks, OS RNG, `HashMap`, or async I/O (`ARCH-01`). Guarantees `< 36.21 µs` p99 Cluster 2B order-dispatch budget, `< 10 µs` non-order tick latency, and `< 3.0 s` crash recovery.

##### Context
- Spec: [C09_unified_deterministic_kernel.md](../../spec/components/C09_unified_deterministic_kernel.md), [C09 Sub-Spec](../../spec/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md).

##### Priority
`P0`

##### Dependencies
- `tf-p2-f1` (C02 OMS), `tf-p2-f2` (C03 RMS), `tf-p2-f3` (C16 Policy), `tf-p2-f5-t1` (`tf-shm` `WatchdogShmRegion`), `tf-p2-f6-t3` (`CertCache`), `tf-p1-f1-t6` (C10 `Arc<RulesSnapshot>`).

##### Predecessors
- `tf-p2-f1-t7`, `tf-p2-f2-t5`, `tf-p2-f3-t4`, `tf-p2-f5-t1`, `tf-p2-f6-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f4`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-kernel --all-targets && cargo test -p arch-tests -- kernel_determinism`

##### Activity Log
- `2026-12-27`: Decomposed `tf-p2-f4` into 7 atomic task beads `tf-p2-f4-t1..t7`.

##### Decisions
- Built all 4 SPSC rings over pure-Rust `rtrb 0.3.1` padded to 128B (`SpscRing128`) so `tf-kernel` retains `#![forbid(unsafe_code)]`.

---

#### `tf-p2-f4-t1` — Add C09 m0013 kernel tables migration
- **Bead ID:** `tf-p2-f4-t1`
- **Parent:** `tf-p2-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C09` (`crates/app-migrations/src/m0013_tf_kernel_and_kill_switch.rs`)

##### Objective
Add the 3 C09 kernel persistence tables inside reversible SeaORM 2.0 migration `m0013_tf_kernel_and_kill_switch.rs`.

##### Description
Create `kernel_wal_segments` (`shard_id 0..99`, `kernel_version CHAR(64)`, `rng_seed`, `seq_start`, `seq_end >= seq_start`, `final_state_hash CHAR(64)`, `idx_kernel_wal_shard_date`), `kernel_checkpoints` (`clock_ns`, `full_state_hash`, `rolling_state_hash`, `sha256_hex`, `idx_kernel_cp_latest`), and `kernel_reconciliation_runs` (`wal_truncated_bytes`, `orphan_orders_cnt`, `ghost_orders_cnt`, `pos_mismatch_cnt`, `outcome CHECK IN ('READY','HALTED_MISMATCH','HALTED_KILLED')`). Drop cleanly in reverse order in `down()`.

##### Context
- Schema DDL: [C09_unified_deterministic_kernel.md](../../spec/components/C09_unified_deterministic_kernel.md) §6.3, [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) §2.2 row `m0013`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f3-t1` (sequential slot after `m0012`).

##### Predecessors
- `tf-p2-f3-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f4-t1`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p app-migrations -- m0013_kernel_tables`

##### Activity Log
- `2026-12-27`: Created atomic bead for the 3 C09 kernel tables in `m0013`.

##### Decisions
- Co-located C09 and C19 tables inside `m0013` matching the exact repository migration map.

---

#### `tf-p2-f4-t2` — Implement pure 10-stage step pipeline
- **Bead ID:** `tf-p2-f4-t2`
- **Parent:** `tf-p2-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C09` (`crates/tf-kernel/src/{event,command,state,pipeline}.rs`)

##### Objective
Implement pure `tf_kernel::step(&mut KernelState, KernelEvent) -> SmallVec<[KernelCommand; 8]>` with exact `EventSortKey(ts_ns, prio 0..7, seq_id)` and immutable 10-stage ordering.

##### Description
Implement `KernelEvent` variants mapped strictly to priorities `0=KillLatch`, `1=Fill`, `2=OrderAckReject`, `3=CertPolicyUpdate`, `4=RulesSpanUpdate`, `5=Timer`, `6=TickL5`, `7=BarClose`. Implement `EventSortKey` total comparator, `BTreeMap`-only `KernelState` (zero `HashMap`), rolling BLAKE3 hash update (`b"TF_ROLL_V1"`), full canonical state hash (`b"TF_STATE_V1"`), and exact 10-stage pipeline: `C19 (<10 ns) -> C10 -> C02(In) -> C04 -> C06 -> C05 -> C07 -> C16 (<5 µs) -> C03 (<20 µs) -> C18 (<200 ns) -> C02(Out) -> C08` (stages C04/C05/C06/C07 accept pure trait slots ready for Phase 3–4 crates). Record `CLAMP_TS_AND_TAG` when `event.ts_ns < clock_ns`.

##### Context
- Spec: [C09_unified_deterministic_kernel.md](../../spec/components/C09_unified_deterministic_kernel.md) `FR-C09-01`, `FR-C09-02`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f1-t7`, `tf-p2-f2-t5`, `tf-p2-f3-t3`

##### Predecessors
- `tf-p2-f4-t1`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f4-t2`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-kernel --lib pipeline event state`

##### Activity Log
- `2026-12-27`: Created atomic bead for pure 10-stage `tf_kernel::step()`.

##### Decisions
- Enforced `SmallVec<[KernelCommand; 8]>` return buffer to achieve `0` heap allocations on standard `TickL5` events.

---

#### `tf-p2-f4-t3` — Enforce ARCH-08 mandatory Kernel constructor
- **Bead ID:** `tf-p2-f4-t3`
- **Parent:** `tf-p2-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C09` (`crates/tf-kernel/src/lib.rs`, `crates/arch-tests/tests/kernel_determinism.rs`)

##### Objective
Enforce compile-time `Kernel::new()` requiring all 5 safety inputs (`PolicySet`, `CertCache`, `&WatchdogShmRegion`, `Arc<RulesSnapshot>`, `SpanSnapshot`) and verify `ARCH-01`/`ARCH-08` `syn 2.0` AST guards.

##### Description
Implement `Kernel::new(config, policy, certs, watchdog_shm, rules, span) -> Result<Self, KernelInitError>` validating every input before arming. Expand `crates/arch-tests/tests/kernel_determinism.rs` using `syn::visit::Visit` to fail CI if any file inside `tf-kernel`, `tf-oms`, `tf-rms`, `tf-constraints`, or pure `tf-governance` modules references `SystemTime`, `Instant`, `Utc::now`, `Local::now`, `thread_rng`, `getrandom`, `fastrand`, `HashMap`, `HashSet`, `std::net`, `std::fs`, `std::env`, `std::process`, `tokio`, `reqwest`, `sqlx`, `async_nats`, or `redis`.

##### Context
- Spec: [C09_unified_deterministic_kernel.md](../../spec/components/C09_unified_deterministic_kernel.md) `FR-C09-08`, §6.2.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f4-t2`, `tf-p2-f5-t1`, `tf-p2-f6-t3`

##### Predecessors
- `tf-p2-f4-t2`, `tf-p2-f5-t1`, `tf-p2-f6-t3`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f4-t3`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p arch-tests -- kernel_determinism arch_08`

##### Activity Log
- `2026-12-27`: Created atomic bead for mandatory `Kernel::new()` constructor and `ARCH-01`/`ARCH-08` guards.

##### Decisions
- Made safety dependencies non-optional parameters so no caller can construct an unguarded `Kernel` even in test harnesses without explicit test fixtures.

---

#### `tf-p2-f4-t4` — Persist 4-stream ChaCha8Rng checkpoint state
- **Bead ID:** `tf-p2-f4-t4`
- **Parent:** `tf-p2-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C09` (`crates/tf-kernel/src/{prng,checkpoint}.rs`)

##### Objective
Implement BLAKE3-derived 4-stream `ChaCha8Rng` initialization and `word_pos: u128` checkpoint persistence so crash recovery reproduces identical random sequences.

##### Description
Seed 4 independent sub-streams (`set_stream(0..=3)`): `0=rng_sim_rtt`, `1=rng_sim_queue`, `2=rng_rms_peak`, `3=rng_strategy` from `blake3(run_id || user_seed.to_le_bytes())`. Serialize `CheckpointHeader` (`kernel_version`, `seq_id`, `clock_ns`, `full_state_hash`, `rolling_state_hash`, `[u128; 4]` `word_pos`) plus canonical `KernelState` via `postcard` with SHA-256 checksum. Reject mismatched `kernel_version` cleanly on restore so the recovery FSM falls back to full WAL replay.

##### Context
- Spec: [C09_unified_deterministic_kernel.md](../../spec/components/C09_unified_deterministic_kernel.md) `FR-C09-03`, `PRE-C09-02`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f4-t2`

##### Predecessors
- `tf-p2-f4-t2`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f4-t4`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-kernel --lib prng checkpoint`

##### Activity Log
- `2026-12-27`: Created atomic bead for 4-stream `ChaCha8Rng` checkpoint continuity.

##### Decisions
- Persisted exact `get_word_pos() -> u128` for all 4 streams inside every checkpoint header instead of re-deriving from event count.

---

#### `tf-p2-f4-t5` — Build TFWL binary WAL mirror
- **Bead ID:** `tf-p2-f4-t5`
- **Parent:** `tf-p2-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C09` (`crates/tf-kernel/src/{wal,recon}.rs`)

##### Objective
Implement the little-endian `TFWL` binary WAL frame codec with hardware `CRC32C`, `SYNC_CRITICAL` truncation recovery, and JetStream `TF_KERNEL_WAL` (`DiscardNew`) tail reconciliation.

##### Description
Encode exact 30-byte fixed header (`b"TFWL"`, `frame_len <= 16_777_216`, `seq_id`, `ts_ns`, Castagnoli `crc32c`, `flags: u16` carrying `version=1`, `HAS_STATE_HASH`, `ZSTD_PAYLOAD`, `priority 0..7`, `LATE_TICK_CLAMPED`), `postcard` payload, and optional 32-byte `state_hash_checkpoint` footer (every `10_000` events plus every `Fill`/`KillLatch`). Implement crash-tail `ftruncate` for torn EOF writes, halt in `HaltedMismatch` + `P0` on mid-file bit-rot, and mirror frames to NATS JetStream stream `TF_KERNEL_WAL` (`DiscardNew`, `Nats-Msg-Id: "{mode}:{shard_id}:{seq_id}"`).

##### Context
- Wire format & proof: [C09 Sub-Spec](../../spec/subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) §2.1–§2.4.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f4-t3`, `tf-p2-f4-t4`, `tf-p1-f2-t7` (NATS JetStream `app-events`).

##### Predecessors
- `tf-p2-f4-t3`, `tf-p2-f4-t4`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f4-t5`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-kernel --lib wal recon`

##### Activity Log
- `2026-12-27`: Created atomic bead for `TFWL` CRC32C WAL and JetStream `TF_KERNEL_WAL` mirror.

##### Decisions
- Used `SYNC_CRITICAL` (`fdatasync` on `KillLatch`/`Fill`/`OrderAckReject`/dispatch, `1 ms` group commit on ticks) to balance durability with low P-core jitter.

---

#### `tf-p2-f4-t6` — Build trading-engine P-core SPSC shell
- **Bead ID:** `tf-p2-f4-t6`
- **Parent:** `tf-p2-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C09` (`services/trading-engine/src/{main,spsc_bridge,ml_client}.rs`)

##### Objective
Wire `services/trading-engine` with 4× `rtrb 0.3.1` `SpscRing128` buffers, dedicated P-core kernel thread, `DB_POOL_MAX_CONNECTIONS=8`, `shutdown_signal` writing `SHUTDOWN_CLEAN=3`, and `5_000 µs` ML timeout WAL recording.

##### Description
Instantiate `inbound_events` (`65_536`), `outbound_exec` (`4_096`), `outbound_persist` (`32_768`), and `outbound_metrics` (`16_384` drop-oldest) over `rtrb 0.3.1` aligned to 128B (`const_assert!(align_of == 128)`). Pin the synchronous kernel thread on a P-core (`QOS_CLASS_USER_INTERACTIVE` via `tf-sys-apple` or portable no-op on Linux), enforce `DB_POOL_MAX_CONNECTIONS=8` on the async Postgres shell pool (`app-pools`), bump `/tf_kill_watchdog_v1` heartbeat every `<= 10 ms`, write `ENGINE_STATE_SHUTDOWN_CLEAN = 3` cleanly inside `shutdown_signal` handler, and bound remote ML requests (`ml-service:3001`) at `5_000 µs` logging exact `MlResponse`/`MlTimeout` into `TFWL`.

##### Context
- Spec: [C09_unified_deterministic_kernel.md](../../spec/components/C09_unified_deterministic_kernel.md) `FR-C09-06`, `FR-C09-07`, `NFR-C09-06`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f4-t5`, `tf-p2-f5-t1` (`WatchdogShmRegion`), `tf-p0-f2-t8` (Phase 0 workspace `tf-compute` / `SpscRing128`).

##### Predecessors
- `tf-p2-f4-t5`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f4-t6`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p trading-engine --all-targets`

##### Activity Log
- `2026-12-27`: Created atomic bead for `services/trading-engine` P-core shell and 4× `rtrb 0.3.1` rings.

##### Decisions
- Capped `DB_POOL_MAX_CONNECTIONS=8` on the outer Tokio shell so background persistence can never exhaust Postgres connections shared with `api-gateway` or `event-worker`.

---

#### `tf-p2-f4-t7` — Add tf-cli replay bisect determinism
- **Bead ID:** `tf-p2-f4-t7`
- **Parent:** `tf-p2-f4`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `C09` (`bins/tf-cli/src/replay.rs`, `crates/tf-kernel/tests/determinism_5m.rs`, `crates/tf-kernel/benches/kernel_full_dispatch.rs`)

##### Objective
Implement `tf-cli replay` and `tf-cli replay bisect` subcommands plus the `5_000_000`-event bit-exact determinism test and `< 36.21 µs` Cluster 2B latency benchmark.

##### Description
Add `tf-cli replay verify --wal <file>` (checks every CRC32C and `state_hash_checkpoint`), `tf-cli replay counterfactual`, and `tf-cli replay bisect --wal <file>` (`RFC-C09-02` binary search locating a 1-bp divergence across 5M events in `<= 9` checkpoint steps / `< 10 s`). Write `determinism_5m.rs` replaying `5_000_000` events 10 times asserting identical BLAKE3 `state_hash` and `0 paise` PnL diff across `Backtest`, `Paper`, and `WAL Replay`, and Criterion bench `kernel_full_dispatch` verifying `< 36.21 µs` p99 (`0` heap allocs/`TickL5`).

##### Context
- Spec: [C09_unified_deterministic_kernel.md](../../spec/components/C09_unified_deterministic_kernel.md) `RFC-C09-02`, `NFR-C09-01..05`.

##### Priority
`P0`

##### Dependencies
- `tf-p2-f4-t6`

##### Predecessors
- `tf-p2-f4-t6`

##### Impediments
- None.

##### Status
`open`

##### Definition of Done
- [ ] Code/spec/migration matches exact component contracts (zero drift against `spec/components/` & `spec/pillars/`)
- [ ] Zero workspace `unsafe` violations (`crates/arch-tests` `ARCH-01..ARCH-13` pass; `unsafe` quarantined to `tf-sys-apple` & `tf-shm`)
- [ ] Unit, property, golden, or integration tests pass cleanly with zero warnings (`-D warnings`)
- [ ] Zero placeholder stubs, zero hardcoded secrets, zero silent fallbacks (`unwrap`/`expect`/`panic` denied)
- [ ] Clean commit ready for Beads closure (`bd close tf-p2-f4-t7`) — no unapproved pushes
- [ ] **Single Machine Verifier:** `cargo test -p tf-kernel --test determinism_5m && cargo bench -p tf-kernel -- kernel_full_dispatch --test`

##### Activity Log
- `2026-12-27`: Created atomic bead for `tf-cli replay bisect` and 5M-event determinism test.

##### Decisions
- Kept fast `100k`-event smoke run in default `cargo test` and full `5M × 10` matrix runnable in CI via `--ignored` / `make parity`.

---

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P2_f5_f6_c19_kill_and_c18_certs](P2_f5_f6_c19_kill_and_c18_certs.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
