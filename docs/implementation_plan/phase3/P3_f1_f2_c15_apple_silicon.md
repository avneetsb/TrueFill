# TrueFill Implementation Plan — Phase 3 (`tf-p3-f1`, `tf-p3-f2`): C15 Apple Silicon Compute (`tf-sys-apple` + `tf-compute`)

[Home](../../README.md) | [Plan Root](../README.md) | [Phase Index](README.md) | [Bead Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Architecture](../../ARCHITECTURE.md) | [Libraries Registry](../../spec/pillars/libraries/README.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)

> **Split Module:** Focused recursive slice containing `tf-p3-f1, tf-p3-f2` extracted cleanly from the original phase document to keep every file concise and reviewable.

## Module Feature Flow

```mermaid
flowchart LR
  TF_P3_F1["tf-p3-f1\n(Atomic Leaf Beads)"]
  TF_P3_F2["tf-p3-f2\n(Atomic Leaf Beads)"]
  TF_P3_F1 --> TF_P3_F2
  classDef f0 fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef f1 fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef f2 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  class TF_P3_F1 f0
  class TF_P3_F2 f1
```

---
## 2. Feature `tf-p3-f1` — Apple Silicon Quarantined FFI Leaf (`crates/tf-sys-apple`)

#### `tf-p3-f1` — Build Apple Silicon FFI Leaf

- **Bead ID:** `tf-p3-f1`
- **Parent:** `tf-p3`
- **Type:** `feature`
- **Estimated Effort:** `~25 min (5 atomic leaves)`
- **Research Completed:** `yes`
- **Owning Component(s):** [C15 Apple Silicon Compute Engine](../../spec/components/C15_apple_silicon_compute_engine.md) (`crates/tf-sys-apple`, `ARCH-02` allowlist leaf #1)

##### Objective
Implement the complete quarantined `crates/tf-sys-apple` (`~550` LOC) safe-API hardware wrapper exposing `16_384`-byte page-aligned buffers, `objc2-metal 0.3.2` (`objc2 0.6`, `block2 0.6`) Black-76 shaders with Dekker-Knuth double-float precision guard, `Accelerate.framework` (`accelerate-src 0.3.2`) AMX BLAS kernels, pthread QoS thread pinning, and GCD memory-pressure detection with zero `pub unsafe fn` exports and real, complete portable pure-Rust fallback implementations on Linux CI.

##### Description
Wraps macOS ARM64 system frameworks exclusively behind `#[cfg(all(target_os = "macos", target_arch = "aarch64"))]`, exporting 100% safe RAII handles consumed solely by `crates/tf-compute`. Every `unsafe` block includes an adjacent `// SAFETY:` proof and compiles under `#![deny(unsafe_op_in_unsafe_fn)]` and `#![deny(clippy::undocumented_unsafe_blocks)]`.

##### Context
Grounded in [C15 Section 6.1–6.6](../../spec/components/C15_apple_silicon_compute_engine.md), [NAMING_AND_TOPOLOGY_REGISTRY.md](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) (`tf-sys-apple` leaf #1 of 2), and [RUST_ECOSYSTEM_AND_FEASIBILITY.md](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) (Risk 1 & Risk 4).

##### Priority
`P1` (blocks `tf-p3-f2` and `tf-p3-f4`)

##### Dependencies
- `tf-p2` (Phase 2 exit; workspace `ARCH-02` allowlist and `tf-core` `TickL5` 256B `align(128)` layout locked).

##### Predecessors
- `tf-p2`

##### Impediments
- `none` (Metal compilation requires macOS runner; Linux CI uses complete zero-unsafe portable CPU fallback implementations).

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: pure FFI leaf crate, no DDL/API).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-sys-apple && cargo test -p arch-tests -- arch_02`

##### Activity Log
- `2026-12-27`: Feature `tf-p3-f1` created with 5 atomic leaves (`tf-p3-f1-t1..t5`).

##### Decisions
- Ban `burn-tch`, `burn-flex`, `gemm-f16`, and `ort`; use `objc2-metal 0.3.2` (`objc2 0.6`, `block2 0.6`) + `Accelerate.framework` (`accelerate-src 0.3.2`) strictly inside `crates/tf-sys-apple`.
- Expose zero `pub unsafe fn` items outside `crates/tf-sys-apple`.

---

#### `tf-p3-f1-t1` — Implement PageAlignedBuffer 16 KiB Allocator

- **Bead ID:** `tf-p3-f1-t1`
- **Parent:** `tf-p3-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C15 Apple Silicon Compute Engine](../../spec/components/C15_apple_silicon_compute_engine.md) (`crates/tf-sys-apple/src/page_alloc.rs`)

##### Objective
Implement RAII `PageAlignedBuffer` using `posix_memalign` aligned to `16_384` bytes (`APPLE_SILICON_PAGE_SIZE`) with `Send + Sync` `Arc` ownership so Metal `newBufferWithBytesNoCopy` achieves zero-copy Unified Memory mapping.

##### Description
Create `crates/tf-sys-apple/src/page_alloc.rs` defining `pub const APPLE_SILICON_PAGE_SIZE: usize = 16_384;` and `PageAlignedBuffer::alloc(len_bytes: usize) -> Result<Self, SysAppleError>` that rounds capacity up to an exact multiple of `16_384` bytes via `checked_next_multiple_of`, rejects `0` or overflowing lengths, allocates via `posix_memalign(&mut ptr, 16_384, cap)` on Unix (zero-initialized or explicit slice write), frees via `libc::free` in `Drop`, and provides safe `as_slice`/`as_mut_slice`/`capacity_bytes`/`is_page_aligned` accessors plus `Arc`-backed lifetime pinning (`into_shared_arc`). On non-macOS CI, maintain exact `16_384`-byte alignment invariants with zero raw pointers escaping.

##### Context
Apple Silicon VM page size is `16 KiB`; `4 KiB` x86 buffers force silent `memcpy` inside Metal (`ADR-C15-03`).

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
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no DDL/API).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-sys-apple page_alloc`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f1`.

##### Decisions
- Check `(ptr as usize) % 16_384 == 0 && cap % 16_384 == 0` on every allocation and return `SysAppleError::AllocationFailed` on non-zero `posix_memalign` errno.

---

#### `tf-p3-f1-t2` — Compile Metal Black-76 Batched Shader

- **Bead ID:** `tf-p3-f1-t2`
- **Parent:** `tf-p3-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C15 Apple Silicon Compute Engine](../../spec/components/C15_apple_silicon_compute_engine.md) (`crates/tf-sys-apple/build.rs`, `shaders/black76_batch.metal`, `src/metal.rs`)

##### Objective
Compile `shaders/black76_batch.metal` into a `.metallib` via `build.rs` and expose safe `objc2-metal 0.3.2` (`objc2 0.6`, `block2 0.6`) `MetalDevice`/`MetalPipeline` dispatch for batched Black-76 pricing + Delta/Gamma/Vega/Theta with a Dekker-Knuth double-float edge guard for `|d1| > 6.0`.

##### Description
Add `crates/tf-sys-apple/build.rs` detecting `aarch64-apple-darwin` to compile `shaders/black76_batch.metal` (`xcrun -sdk macosx metal` + `metallib`) and emit `TF_NATIVE_SIMD_ENABLED=true|false`. In `black76_batch.metal`, implement vectorized `f32` Black-76 pricing and 4 Greeks (`Delta`, `Gamma`, `Vega`, `Theta`) with `T <= 0` / `sigma <= 0` intrinsic clamps (zero `NaN`/`Inf`) and automatic Dekker-Knuth double-float (`f32 + f32`, `~48`-bit mantissa) normal-CDF branch when `fabs(d1) > 6.0`. In `src/metal.rs`, wrap `objc2-metal 0.3.2` `MTLDevice`, `newBufferWithBytesNoCopy` (rejecting unaligned inputs), and `addCompletedHandler` (`block2 0.6`) holding an `Arc<PageAlignedBuffer>` clone so Unified Memory cannot free before GPU completion. On Linux CI, compile the complete portable pure-Rust `f64` Black-76 + Greeks CPU implementation returning identical result types.

##### Context
Addresses [RUST_ECOSYSTEM_AND_FEASIBILITY.md](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) Risk 1 (deep-OTM `f32` CDF underflow beyond `6σ`) and `ADR-C15-02`.

##### Priority
`P1`

##### Dependencies
- `tf-p3-f1-t1`

##### Predecessors
- `tf-p3-f1-t1`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no DDL/API).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-sys-apple metal::tests`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f1`.

##### Decisions
- `Price`/`Paise` fixed-point newtypes are never accepted by `tf-sys-apple::metal` (verified by `ARCH-11`).

---

#### `tf-p3-f1-t3` — Wrap Accelerate AMX BLAS Kernels

- **Bead ID:** `tf-p3-f1-t3`
- **Parent:** `tf-p3-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C15 Apple Silicon Compute Engine](../../spec/components/C15_apple_silicon_compute_engine.md) (`crates/tf-sys-apple/src/amx_blas.rs`)

##### Objective
Wrap Apple `Accelerate.framework` `cblas_dsyrk` and `cblas_dgemm` in a safe, bounds-checked `AmxBlas` API returning exact `f64` symmetric covariance and matrix products accelerated by Apple AMX.

##### Description
Implement `crates/tf-sys-apple/src/amx_blas.rs` (~110 LOC) linking `Accelerate.framework` via `accelerate-src 0.3.2` and `cblas-sys` exclusively under `#[cfg(all(target_os = "macos", target_arch = "aarch64"))]`. Validate `rows > 0`, `cols > 0`, `x.len() == rows * cols`, and `out.len() == cols * cols` (plus `checked_mul` overflow checks) before entering FFI. Execute `cblas_dsyrk` (`CblasRowMajor`, `CblasUpper`, `CblasTrans`) scaled by `1.0 / (rows - 1) as f64`, mirror the upper triangle into the lower triangle, clamp diagonal variance `>= 1e-12` (`EC-C15-14`), and expose `dsyrk_cov` plus `dgemm`. Export `AmxBlas::is_available() -> bool` (`false` on Linux CI, where `dsyrk_cov` / `dgemm` execute the complete portable pure-Rust `faer 0.21.6` implementation).

##### Context
Enables `< 0.8 ms` `512 × 512` `f64` covariance matrix calculation for C06 Regime allocator while preserving zero-FFI `faer 0.21.6` parity on Linux.

##### Priority
`P1`

##### Dependencies
- `tf-p3-f1-t1`

##### Predecessors
- `tf-p3-f1-t1`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no DDL/API).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-sys-apple amx_blas`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f1`.

##### Decisions
- Clamp diagonal variance `>= 1e-12` inside the safe post-step to guarantee positive-definite covariance matrices for downstream Cholesky/HMM solvers.

---

#### `tf-p3-f1-t4` — Implement Thread QoS Pinning Wrapper

- **Bead ID:** `tf-p3-f1-t4`
- **Parent:** `tf-p3-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C15 Apple Silicon Compute Engine](../../spec/components/C15_apple_silicon_compute_engine.md) (`crates/tf-sys-apple/src/qos.rs`)

##### Objective
Implement safe `pin_current_thread_qos(role_code: u8) -> Result<(), SysAppleError>` wrapping `pthread_set_qos_class_self_np` with exact macOS QoS classes `0x21` (P-core), `0x19` (UserInitiated), and `0x11` (E-core Utility).

##### Description
Create `crates/tf-sys-apple/src/qos.rs` mapping role codes `1 -> QOS_CLASS_USER_INTERACTIVE (0x21)`, `2 -> QOS_CLASS_USER_INITIATED (0x19)`, `3 -> QOS_CLASS_UTILITY (0x11)`, rejecting any unknown role code with `SysAppleError::InvalidQosRole`. Call `pthread_set_qos_class_self_np(class, 0)` on macOS ARM64 with a `// SAFETY:` proof explaining thread-local invocation and no pointer arguments; return `Err(SysAppleError::QosPinFailed(rc))` on non-zero return. Compile as a safe `Ok(())` no-op on Linux CI.

##### Context
Protects C09 Live Kernel, C01 WS aggregator, and C19 watchdog (`0x21` P-cores) from C11 Lane 3 research sweeps (`0x11` E-cores).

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
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no DDL/API).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-sys-apple qos`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f1`.

##### Decisions
- Accept primitive `u8` role code in `tf-sys-apple` so domain enum `ThreadQosRole` stays owned by safe `crates/tf-compute`.

---

#### `tf-p3-f1-t5` — Wire GCD Memory Pressure Watcher

- **Bead ID:** `tf-p3-f1-t5`
- **Parent:** `tf-p3-f1`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C15 Apple Silicon Compute Engine](../../spec/components/C15_apple_silicon_compute_engine.md) (`crates/tf-sys-apple/src/memory_pressure.rs`)

##### Objective
Implement RAII `MemoryPressureWatcher` wrapping macOS GCD `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE` that updates a lock-free `Arc<AtomicU8>` flag (`0 = NORMAL`, `1 = WARN`, `2 = CRITICAL`) with zero allocations inside the dispatch callback.

##### Description
Create `crates/tf-sys-apple/src/memory_pressure.rs` registering a `dispatch_source_create(DISPATCH_SOURCE_TYPE_MEMORYPRESSURE, 0, WARN | CRITICAL | NORMAL, queue)` handler on macOS ARM64 that writes `flag.store(level, Ordering::Release)` into a leaked-until-cancel-handler `Arc<AtomicU8>`, cancels and releases cleanly in `Drop`, and provides `current_level() -> u8` (`Ordering::Acquire`) plus `#[cfg(test)]` simulated level injection helper. On Linux CI, compile the complete portable `/proc/meminfo` (`MemAvailable` / `MemTotal`) + cgroup v2 `memory.current`/`memory.max` polling implementation updating the same `Arc<AtomicU8>` atomically.

##### Context
Enables `crates/tf-compute` to halve tile sizes on `WARN` and drain GPU buffers + pause C11 Lane 3 immediately on `CRITICAL` without risking macOS OOM kills.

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
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no DDL/API).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-sys-apple memory_pressure`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f1`.

##### Decisions
- Wait for GCD cancel handler synchronization (bounded `Arc` refcount) before returning from `Drop` to prevent use-after-free on shutdown.

---

---

## 3. Feature `tf-p3-f2` — C15 `crates/tf-compute`, `m0017` Parity Table, `launchd` Daemons

#### `tf-p3-f2` — Implement C15 Compute Engine Layer

- **Bead ID:** `tf-p3-f2`
- **Parent:** `tf-p3`
- **Type:** `feature`
- **Estimated Effort:** `~25 min (5 atomic leaves)`
- **Research Completed:** `yes`
- **Owning Component(s):** [C15 Apple Silicon Compute Engine](../../spec/components/C15_apple_silicon_compute_engine.md) (`crates/tf-compute`, `m0017`, `infra/launchd/`)

##### Objective
Build the 100% safe (`#![forbid(unsafe_code)]`) `crates/tf-compute` backend abstraction (`MetalBackend` + `faer 0.21.6` `CpuSimdBackend`), persist `compute_parity_runs` in `m0017`, implement the 2-second startup CPU-vs-Metal crossover autotuner (`256 MiB` tiling, `50%` cap), pass the 5-kernel `<= 1e-5` parity test suite, and author all 5 macOS `launchd` plist daemons.

##### Description
Connects quarantined `tf-sys-apple` into the rest of TrueFill through the 6-method `ComputeBackend` trait, `SpscRing128` (`rtrb 0.3.1` with `align(128)` padding), Valkey autotune cache `tf:compute:autotune:{chip_id}`, NATS `tf.compute.telemetry`, and hybrid native macOS deployment descriptors (`infra/launchd/com.truefill.*.plist`).

##### Context
Grounded in [C15 Sections 6.1–6.6, 10](../../spec/components/C15_apple_silicon_compute_engine.md), [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0017`), and [NAMING_AND_TOPOLOGY_REGISTRY.md](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) (Section 4.3 `launchd` daemons).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f1`
- `tf-p1-f6-t6` (C13 Arrow/Parquet reader integrating `PageAlignedAllocator`).

##### Predecessors
- `tf-p3-f1`, `tf-p1-f6-t6`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched.
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-compute && make check-migrations && cargo test -p arch-tests -- arch_11`

##### Activity Log
- `2026-12-27`: Feature `tf-p3-f2` created with 5 atomic leaves (`tf-p3-f2-t1..t5`).

##### Decisions
- `crates/tf-compute` inherits `unsafe_code = "forbid"`; SPSC rings wrap `rtrb 0.3.1` in `#[repr(C, align(128))]` with zero workspace `unsafe`.

---

#### `tf-p3-f2-t1` — Add m0017 compute_parity_runs DDL Table

- **Bead ID:** `tf-p3-f2-t1`
- **Parent:** `tf-p3-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C15](../../spec/components/C15_apple_silicon_compute_engine.md) (`crates/app-migrations/src/m0017_tf_registry_and_compute.rs`)

##### Objective
Create `m0017_tf_registry_and_compute.rs` registered at `FACTORY_ANCHOR` markers with the reversible `compute_parity_runs` PostgreSQL 17 audit table and its `CHECK (backend_active IN ('METAL','CPU_SIMD'))` constraint.

##### Description
Add the C15 `compute_parity_runs` table (`run_id UUID PK`, `recorded_at`, `service_name`, `chip_id`, `backend_active`, `black76_max_rel_err`, `indicator_max_rel_err`, `bootstrap_ks_pvalue`, `amx_cov_max_abs_err`, `infer_max_abs_err`, `passed`) inside `crates/app-migrations/src/m0017_tf_registry_and_compute.rs` with clean `down()` drop and register the migration module in `crates/app-migrations/src/lib.rs`. Leave C14 table creation in the same migration file cleanly scoped for `tf-p3-f3-t1`.

##### Context
Exact DDL specified verbatim in [C15 Section 6.3](../../spec/components/C15_apple_silicon_compute_engine.md) and [DATABASE_AND_SCHEMA_DESIGN.md](../../spec/pillars/DATABASE_AND_SCHEMA_DESIGN.md) (`m0017`).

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
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no OpenAPI route).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `make check-migrations && cargo test -p app-migrations m0017_compute_parity_runs`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f2`.

##### Decisions
- Use `TIMESTAMPTZ NOT NULL DEFAULT now()` and `ON CONFLICT DO NOTHING` patterns strictly compliant with `make check-migrations`.

---

#### `tf-p3-f2-t2` — Implement ComputeBackend Trait With faer

- **Bead ID:** `tf-p3-f2-t2`
- **Parent:** `tf-p3-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C15](../../spec/components/C15_apple_silicon_compute_engine.md) (`crates/tf-compute/src/{lib,backend,cpu_simd,amx,metal,spsc,qos}.rs`)

##### Objective
Implement the 100% safe 6-method `ComputeBackend` trait (`price_black76_batch`, `screen_features_batch`, `monte_carlo_bootstrap`, `matmul_cov_amx`, `train_step_metal`, `infer_batch`), portable `faer 0.21.6` + `rayon` `CpuSimdBackend` (with stateless `Philox4x32-10`), `MetalBackend` adapter, and `SpscRing128<T>` (`rtrb 0.3.1`).

##### Description
Create `crates/tf-compute` inheriting `[lints] workspace = true` (`unsafe_code = "forbid"`). Implement `SpscRing128<T>` wrapping `rtrb 0.3.1` inside `#[repr(C, align(128))] CachePadded128<T>` with compile-time `align_of == 128` assertions. Implement `CpuSimdBackend` using `faer 0.21.6` for `f64` covariance, `rayon` for batched Black-76 (`f64` reference) + SoA indicators, and stateless `Philox4x32-10` PRNG (`RFC-C15-02`). Wire `MetalBackend` (macOS ARM64) using `tf-sys-apple` + `candle-core 0.11.1` / `candle-nn 0.11.1` with automatic fallback to `CpuSimdBackend` (`< 50 ms`) on shader/device errors, and wrap `pin_current_thread_qos`.

##### Context
Guarantees dual-architecture parity (`aarch64-apple-darwin` Metal/AMX and `x86_64-unknown-linux-gnu` `CpuSimdBackend`) with zero workspace `unsafe` in `tf-compute`.

##### Priority
`P1`

##### Dependencies
- `tf-p3-f1-t2`, `tf-p3-f1-t3`, `tf-p3-f1-t4`, `tf-p3-f1-t5`, `tf-p1-f6-t6`

##### Predecessors
- `tf-p3-f1-t2`, `tf-p3-f1-t3`, `tf-p3-f1-t4`, `tf-p3-f1-t5`, `tf-p1-f6-t6`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached.
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly.
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: library crate, no DDL/API).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `cargo test -p tf-compute --lib && cargo test -p arch-tests -- arch_02 arch_11`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f2`.

##### Decisions
- Share identical `Philox4x32-10` bijection between `CpuSimdBackend` and Metal shaders (`RFC-C15-02`) for reproducible Monte Carlo bootstraps.

---

#### `tf-p3-f2-t3` — Build Startup CPU-Metal Crossover Autotuner

- **Bead ID:** `tf-p3-f2-t3`
- **Parent:** `tf-p3-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C15](../../spec/components/C15_apple_silicon_compute_engine.md) (`crates/tf-compute/src/autotune.rs`, `src/memory_pressure.rs`)

##### Objective
Implement the bounded `<= 2_000 ms` startup CPU-vs-Metal crossover autotuner sweeping `[256..16_384]`, enforce `256 MiB` tiling + `50%` Unified Memory cap, and persist thresholds in Valkey `tf:compute:autotune:{chip_id}` (`7 d` TTL).

##### Description
Add `crates/tf-compute/src/autotune.rs` running binary-search micro-benchmarks across `[256, 512, 1024, 2048, 4096, 8192, 16384]` for Black-76, feature screening, and bootstrap kernels within a hard `2_000 ms` wall budget, writing `{black76_min_batch, screen_min_batch, bootstrap_min_paths, infer_min_batch, calibrated_at_ns}` to Valkey (`app-cache` / `app_cache::SingleFlightGroup`) key `tf:compute:autotune:{chip_id}` (TTL `604_800 s`). Implement `memory_pressure.rs` enforcing `tile_bytes <= 256 MiB` (halved on `WARN`, fallback to `DEGRADED_CPU` + `tf.compute.telemetry` + `tf.alerts.emit.p1` on `CRITICAL`) and `max_gpu_budget_bytes = total_unified_mem_bytes * 50 / 100`.

##### Context
Implements `RFC-C15-01` and [C15 Section 6.3](../../spec/components/C15_apple_silicon_compute_engine.md) VRAM/thermal safeguards driven continuously by single-host **`host_probe`** (working identically on Apple Silicon Macs **AND unknown Linux/macOS cloud VMs** — zero hardcoded Mac model matrix):
- `MetalBackend` (macOS Apple Silicon when Metal GPU is detected): Unified Memory cap `<= 50%`, `256 MiB` tiling, auto-detected `infra/.env.host-auto` (`crates/tf-compute::host_probe` / `tf-cli host detect`, `Docker RAM = clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`, `TF_LOCAL_AI_ENGINE_MODE = auto` probing host-native **Splash**/**oMLX** per `ADR-C15-05` + `tf-p3-f10`), AC-power-only + `70%` duty-cycle throttle automatically engaged when battery/fanless is detected.
- `CpuSimdBackend` (Linux Docker CI & unknown Linux/macOS cloud VMs without Metal): pure-Rust `faer 0.21.6` + deterministic `Philox4x32-10`, C14 memo cache `clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB` (`2–16 GiB` w/ `90d` losing-trial trace pruning).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f2-t1`, `tf-p3-f2-t2`

##### Predecessors
- `tf-p3-f2-t1`, `tf-p3-f2-t2`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-compute autotune memory_pressure`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f2`.

##### Decisions
- Respect `TF_UNIFIED_MEM_CAP_PCT` env bound (`<= 50`) at startup; hard-fail if configured above `50%`.

---

#### `tf-p3-f2-t4` — Verify Five-Kernel CPU-Metal Parity Suite

- **Bead ID:** `tf-p3-f2-t4`
- **Parent:** `tf-p3-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C15](../../spec/components/C15_apple_silicon_compute_engine.md) (`crates/tf-compute/src/parity.rs`, `services/api-gateway`)

##### Objective
Implement `parity.rs` and the 5-kernel CPU↔Metal parity test suite (`Black-76 <= 1e-5` rel, `Indicators <= 1e-5` rel, `Bootstrap KS p > 0.05`, `AMX cov <= 1e-12` abs, `infer_batch <= 1e-4` abs), logging results to `compute_parity_runs` and wiring `/api/v1/system/compute/{status,self-test}`.

##### Description
Write `crates/tf-compute/src/parity.rs` executing all 5 tolerance checks including deep-OTM (`|d1| > 6.0`, `T = 0`, `sigma = 0`) cases, `10_000`-path Philox4x32-10 bit-identity verification, and `compute_parity_runs` persistence. Add `/api/v1/system/compute/status` (`GET`) and `/api/v1/system/compute/self-test` (`POST`) in `services/api-gateway` through `observe_router`. Include a Linux-CI test asserting `CpuSimdBackend` passes `self_test()` with `0` warnings and zero-copy assertion test gated to macOS ARM64 (`tf_compute_unaligned_copy_total == 0`).

##### Context
Satisfies Phase 3 Exit Gate `G3-3` and [C15 Section 10.2](../../spec/components/C15_apple_silicon_compute_engine.md).

##### Priority
`P1`

##### Dependencies
- `tf-p3-f2-t3`

##### Predecessors
- `tf-p3-f2-t3`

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
- [ ] **Single Machine Verifier:** `cargo test -p tf-compute --test parity_suite && make contracts`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f2`.

##### Decisions
- On any parity failure during startup `self_test()`, automatically fall back to `CpuSimdBackend`, record `passed = false` in `compute_parity_runs`, and emit `tf.alerts.emit.p1` (`METAL_PARITY_FAIL`).

---

#### `tf-p3-f2-t5` — Author Five macOS launchd Plist Daemons

- **Bead ID:** `tf-p3-f2-t5`
- **Parent:** `tf-p3-f2`
- **Type:** `task`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** [C15](../../spec/components/C15_apple_silicon_compute_engine.md) (`infra/launchd/com.truefill.*.plist`)

##### Objective
Create all 5 macOS `launchd` user-agent plist files under `infra/launchd/` matching [NAMING_AND_TOPOLOGY_REGISTRY.md](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) Section 4.3 (`watchdog`, `market-ingestor`, `trading-engine`, `research-worker`, `ml-service`) with exact `ProcessType`, `KeepAlive`, and `ThrottleInterval` policies.

##### Description
Author:
1. `infra/launchd/com.truefill.watchdog.plist` (`/usr/local/bin/tf-watchdog`, `Interactive`, `ThrottleInterval = 1`, boots first).
2. `infra/launchd/com.truefill.market-ingestor.plist` (`/usr/local/bin/tf-market-ingestor`, `Interactive`, `ThrottleInterval = 2`).
3. `infra/launchd/com.truefill.trading-engine.plist` (`/usr/local/bin/tf-trading-engine`, `Interactive`, `ThrottleInterval = 5`, fail-closed env).
4. `infra/launchd/com.truefill.research-worker.plist` (`/usr/local/bin/tf-research-worker`, `Background`, `ThrottleInterval = 10`, E-core + Metal).
5. `infra/launchd/com.truefill.ml-service.plist` (`/usr/local/bin/tf-ml-service`, `Background`, `ThrottleInterval = 10`, `127.0.0.1:3001` matching `rust-app-scaffold v1.2.3` `ml-service:3001`).
Validate all 5 XML property lists via `xmllint` (or `plutil -lint` on macOS) and assert zero hardcoded secrets in `EnvironmentVariables`.

##### Context
Completes `ADR-C15-01` hybrid native macOS ARM64 execution pairing with `compose.native.yaml`.

##### Priority
`P2`

##### Dependencies
- `tf-p3-f2-t2`

##### Predecessors
- `tf-p3-f2-t2`

##### Impediments
- `none`

##### Status
`open`

##### Definition of Done
- [ ] Reuses existing scaffold/workspace primitives with zero duplicate implementations or shadow paths.
- [ ] Zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `thiserror 2.0` typed errors and structured `tracing` fields attached (`N/A`: XML plist config files, no Rust code).
- [ ] `cargo clippy -D warnings`, `cargo fmt --check`, `cargo deny check`, and applicable `crates/arch-tests` (`ARCH-01..ARCH-13`) pass cleanly (`N/A`: config-only change).
- [ ] Reversible SeaORM migrations pass `make check-migrations` (if DDL touched) and OpenAPI/TS SDK passes `make contracts` (if API touched); mark N/A inline when not touched (`N/A`: no DDL/API).
- [ ] Scoped unit/property/integration tests pass with zero regressions and no unrequested files modified.
- [ ] **Single Machine Verifier:** `xmllint --noout infra/launchd/com.truefill.*.plist && test "$(ls -1 infra/launchd/com.truefill.*.plist | wc -l | tr -d ' ')" -eq 5`

##### Activity Log
- `2026-12-27`: Leaf created under `tf-p3-f2`.

##### Decisions
- Inject secrets strictly via OpenBao at runtime; plist files carry only non-secret `TF_*` loopback URLs and paths.

---

---

## Navigation

- **Phase Index:** [README.md](README.md) | **Master Ledger:** [BEAD_DEPENDENCY_LEDGER.md](../BEAD_DEPENDENCY_LEDGER.md)
- **Sibling Slice(s):** [P3_f3_c14_permutation_registry](P3_f3_c14_permutation_registry.md)
- **Engineering Deep-Dives:** [Libraries Registry](../../spec/pillars/libraries/README.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Solo Runbook](../../spec/pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
