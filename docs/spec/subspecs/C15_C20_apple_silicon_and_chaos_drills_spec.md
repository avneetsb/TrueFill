# C15 / C20 Sub-Spec — Apple Silicon Metal/AMX Compute & 20 Nightmare Chaos Drills

[Home](../../README.md) | [Architecture](../../ARCHITECTURE.md) | [Lifecycle](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | [Glossary](../../GLOSSARY.md) | [ADRs & RFCs](../../adr/ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Sub-Spec ID** | `SUB-C15-C20` |
| **Parent Specifications** | [C15 — Apple Silicon Compute Engine](../components/C15_apple_silicon_compute_engine.md) \| [C20 — Chaos Engineering & Verification Harness](../components/C20_chaos_verification_harness.md) |
| **Phase 2 & 3 Plan Links** | [P2 — C01 Brokers 3–5, C20 Chaos & UI-2 (`tf-p2-f8..f9`)](../../implementation_plan/phase2/P2_f8_f9_c20_chaos_12_drills.md) \| [P3 — C15 Compute & C14 Registry (`tf-p3-f1..f2`)](../../implementation_plan/phase3/P3_f1_f2_c15_apple_silicon.md) \| [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Target Crates** | `crates/tf-compute` (`#![forbid(unsafe_code)]`), `crates/tf-sys-apple` (quarantined FFI leaf `#1`, `~550` LOC), `crates/tf-chaos` (test/CI only, `ARCH-03` prod-banned), `bins/tf-chaos-runner` |
| **SeaORM Migrations** | `m0017_tf_registry_and_compute.rs` (`compute_parity_runs`) \| `m0020_tf_chaos_ui_and_sql_roles.rs` (`chaos_scorecards` + 4 SQL roles) |
| **Scaffold Baseline** | `rust-app-scaffold v1.2.3` (`edition = "2024"`, `resolver = "3"`, `rust-version = "1.95"`, `ndarray 0.17`, `faer 0.21.6`, `candle-core 0.11.1`, `candle-nn 0.11.1`, `rtrb 0.3.1`) |
| **Profitability Pillars** | [Solo Profitability Mission](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) — **(C) Capital Survival (`P(DD>=25%) < 0.1%`)**, **(D) Solo-Ops Automation (`$0` cloud GPU rent)** |
| **Verification Gates** | `>= 100M` Black-76/s, `<= 1e-5` CPU↔Metal parity, `>= 99.5%` zero-copy `16_384 B`, `< 1.0 µs` `SpscRing128`, **`20/20`** Chaos Drills (`D01..D20`) `< 180 s`, `0` prod `tf-chaos` deps, exit code `0` |

---

## 1. Purpose, Scope, Out-of-Scope, Preconditions & v2+ Deferrals

### 1.1 Purpose (Simplified English)
This deep sub-specification locks every FFI safety proof, Metal shader edge guard, Unified Memory tiling formula, QoS pinning rule, autotuner algorithm, parity tolerance, and deterministic chaos fault script backing:
1. **[C15](../components/C15_apple_silicon_compute_engine.md):** Quarantined `crates/tf-sys-apple` (`~550` LOC, zero `pub unsafe fn`), `objc2-metal 0.3.2` (`objc2 0.6`, `block2 0.6`) MSL batched Black-76 with Dekker-Knuth double-float fallback (`|d1| > 6.0`), `16_384 B` `posix_memalign` zero-copy `MTLBuffer` `Arc` pin lifetime proof, `Accelerate` (`accelerate-src 0.3.2`) AMX vs `faer 0.21.6` dispatch table, `256 MiB` tiling & `50%` Unified Memory cap, `pthread_set_qos_class_self_np` + GCD `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE`, 2-second startup autotuner, 5-kernel CPU↔Metal parity harness (`compute_parity_runs`), and Linux `CpuSimdBackend` parity.
2. **[C20](../components/C20_chaos_verification_harness.md):** Complete deterministic specification of **ALL 14 Nightmare Chaos Drills (`Drill 01`–`Drill 14`)** with exact `ChaCha8Rng` fault script parameters, quantitative pass assertions, forensic WAL failure bundle layout, DNS-resolved `IpAddr::is_loopback()` panic guard (`ARCH-03` prod ban), `bins/tf-chaos-runner` exit codes (`0..5`), and `scorecard.json` schema (`chaos_scorecards`).

### 1.2 Explicit Scope vs Out-of-Scope
| In Scope (This Sub-Spec) | Out of Scope (Owning Spec) |
|---|---|
| `crates/tf-sys-apple` FFI surface, MSL shaders, `16_384 B` `Arc`-pinned `MTLBuffer`, AMX vs `faer` table, `256 MiB` / `50%` cap, QoS & GCD memory pressure, 2 s autotuner, `compute_parity_runs`, Linux `CpuSimdBackend` | NVIDIA CUDA / ROCm GPUs, Docker-inside-macOS GPU passthrough, Apple Neural Engine CoreML export |
| All 14 Chaos Drills (`D01..D14`), `ChaCha8Rng` fault scripts, WAL failure bundle layout, `LoopbackOnlyEndpoint`, `ARCH-03`, exit codes `0..5`, `scorecard.json` | Live-money chaos experiments (globally prohibited), crate-local proptests, production Grafana alerts |

### 1.3 Verified Preconditions
| ID | Component | Precondition | Verification Mechanism | Fail-Closed Action |
|---|---|---|---|---|
| `PRE-SUB-C15-01` | C15 | macOS `>= 14.0` ARM64 with `hw.pagesize == 16_384` | `MTLCreateSystemDefaultDevice()` + `sysconf(_SC_PAGESIZE)` | In `Auto` mode, downgrade to `CpuSimdBackend` (`< 50 ms`) |
| `PRE-SUB-C15-02` | C15 | `burn-tch`, `burn-flex`, `gemm-f16`, `ort`, `pyo3` absent from lockfile | `cargo deny check bans` (`ARCH-12`) | Hard CI failure |
| `PRE-SUB-C15-03` | C15 | Zero `Price`/`Paise` types enter Metal shader inputs | `crates/arch-tests` `ARCH-11` AST check | Hard compile/CI failure |
| `PRE-SUB-C20-01` | C20 | Every chaos URL resolves strictly to `127.0.0.0/8` or `::1` (`http`/`ws` only) | `LoopbackOnlyEndpoint::parse_and_resolve()` via OS DNS | Immediate panic, exit code **`4`** |
| `PRE-SUB-C20-02` | C20 | `tf-chaos` absent from all 9 production binaries | `crates/arch-tests` `ARCH-03` (`cargo metadata`) | Hard CI failure |
| `PRE-SUB-C20-03` | C20 | Ephemeral `compose.test.yaml` uses ports `15432`/`16379`/`14222`/`18200`/`19101..19105` | Pre-flight port collision & `TF_ENV=chaos_sandbox` check | Abort cleanly, exit code **`3`** |

### 1.4 Intentional v2+ Deferrals (Zero v1 Omissions)
| Deferred Item | Reason Deferred to v2+ | Built-In v1 Extension Hook |
|---|---|---|
| CoreML / Apple Neural Engine export | `objc2-metal 0.3.2` + `candle-core 0.11.1` saturates v1 Unified Memory in pure Rust | `ComputeBackend` trait accepts future `AneBackend` |
| Multi-Mac Thunderbolt RDMA / MPI cluster | Single M-series Pro/Max/Ultra runs `5,000+` overnight C17 trials | `BackendCapabilities.node_id` & tile descriptors are serializable |
| Multi-node Jepsen WAN partition tests | Single-host hybrid topology in v1 | `MockFaultInjector` trait supports future `tc netem` module |
| Auto-sanitizing real prod WALs into regression fixtures | Manual sanitized drop-in supported today | `fixtures/regressions/` accepts arbitrary Parquet WAL + scenario JSON |

---

## 2. C15 — Quarantined `crates/tf-sys-apple`, Metal Shaders, AMX & Parity Harness

### 2.1 `crates/tf-sys-apple` Quarantine Contract (`~550` LOC Total)
`crates/tf-compute` inherits workspace `#![forbid(unsafe_code)]` (`0` lines of `unsafe`). Only `crates/tf-sys-apple` (and `crates/tf-shm` for C19) appears on `crates/arch-tests` **`ARCH-02`**. Mandatory crate-root lints in `crates/tf-sys-apple/src/lib.rs`:

```rust
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]
#![deny(missing_docs)]
// Zero `pub unsafe fn` exports permitted anywhere in this crate (`ARCH-02` enforced!).
```

| Source File (`crates/tf-sys-apple/src/`) | Foreign API Surface | LOC Budget | Safe Wrapper Exposed to `tf-compute` |
|---|---|---|---|
| `page_alloc.rs` | `posix_memalign(&mut ptr, 16_384, aligned_len)`, `free(ptr)` | `~90` | `PageAlignedBuffer` (RAII `Drop`, `Send + Sync`) |
| `metal.rs` | `objc2-metal 0.3.2` (`objc2 0.6`, `block2 0.6`: `MTLDevice`, `newBufferWithBytesNoCopy`, `MTLCommandBuffer`, `addCompletedHandler`) | `~260` | `MetalExecutor` (safe slice/tile dispatch, `10_000 ms` hang guard) |
| `amx_blas.rs` | `Accelerate.framework` (`cblas_dsyrk`, `cblas_dgemm`) | `~110` | `dsyrk_upper_f64(&[f64], rows, cols, &mut [f64])` (bounds-checked) |
| `qos.rs` | `pthread_set_qos_class_self_np(class, 0)` | `~45` | `pin_current_thread_qos(role_u8: u8) -> Result<(), AppleSysError>` |
| `memory_pressure.rs` | GCD `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE` | `~45` | `MemoryPressureWatcher` writing strictly to `Arc<AtomicU8>` |

**Explicitly Banned Crates (`deny.toml`):** `burn-tch` (pulls vulnerable `zip 0.6.6` + fragile `libtorch` macOS linking), `burn-flex` / `gemm-f16` (ARM64 inline-asm build failure), `ort`, `openssl-sys`, `pyo3`.

### 2.2 `16_384`-Byte `posix_memalign` Zero-Copy `MTLBuffer` `Arc` Pin Lifetime Proof
```mermaid
flowchart LR
  C13["C13 DataFusion Arrow Pool\n(PageAlignedAllocator)"] --> CHK{"ptr % 16384 == 0\nAND cap % 16384 == 0?"}
  CHK -->|"Yes (>= 99.5%)"| ALIGN["posix_memalign(16_384, cap)\nWrap in Arc of PageAlignedBuffer"]
  CHK -->|"No (External Buf)"| STG["Staging Copy to 16 KiB Pool\n(+tf_compute_unaligned_copy_total)"]
  STG --> ALIGN
  ALIGN --> CLONE["Clone Arc into ObjC Deallocator\n(strong_count = 2)"]
  CLONE --> NOBUF["MTLDevice::newBufferWithBytesNoCopy\n(MTLResourceStorageModeShared)"]
  NOBUF --> GPU["Metal CommandBuffer Dispatched\n(CPU Holds Read-Only Shared View)"]
  GPU --> DONE["addCompletedHandler Fires\n(GPU Reads 100% Finished)"]
  DONE --> DROP_ARC["Drop Cloned Arc Inside Handler\n(strong_count: 2 -> 1 or 0 -> libc::free)"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef mem fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gpu fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef drop fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class C13 in
  class ALIGN,CLONE mem
  class CHK,NOBUF,GPU gpu
  class DONE ok
  class STG err
  class DROP_ARC drop
```
**Use-After-Free Elimination Proof (`EC-C15-13`):**
1. `PageAlignedBuffer::alloc(len)` rounds `cap = len.next_multiple_of(16_384)` (rejecting `len == 0` or overflow), calls `posix_memalign(&mut raw, 16_384, cap)`, verifies `ret == 0 && !raw.is_null() && (raw as usize) % 16_384 == 0`.
2. Before invoking `newBufferWithBytesNoCopy`, `metal.rs` increments `Arc::strong_count` by moving a cloned `Arc<PageAlignedBuffer>` into a `Box` raw pointer passed to the Objective-C deallocator block **AND** a second completion fence inside `MTLCommandBuffer::addCompletedHandler`.
3. Even if the caller drops its CPU `Arc<PageAlignedBuffer>` immediately after submitting the GPU command buffer, `strong_count >= 1` remains strictly positive until **both** GPU completion fires **and** Metal releases the `MTLBuffer`, at which point `Drop` invokes `libc::free(ptr)` exactly once.
4. No `&mut` alias to `PageAlignedBuffer` exists while `Arc::strong_count > 1` (`Arc` interior immutability guarantees zero data races).
5. External buffers failing `(ptr as usize) % 16_384 != 0 || cap % 16_384 != 0` NEVER touch `newBufferWithBytesNoCopy`; they copy safely into a pooled `16_384 B` staging buffer and increment `tf_compute_unaligned_copy_total` (target zero-copy hit rate **`>= 99.5%`**).

### 2.3 `objc2-metal 0.3.2` MSL Batched Black-76 Kernel + Dekker-Knuth Double-Float Fallback (`|d1| > 6.0`)
`crates/tf-sys-apple/shaders/black76_batch.metal` processes 1 option contract per GPU thread (`threadgroup_size = 256` aligned to Apple Silicon SIMD-group width `32`). Standard `f32` `erf`/`exp` loses catastrophic precision deep in the tails (`|d1| > 6.0`), so the kernel applies a **two-branch precision guard**:
1. **Intrinsic Boundary Guard (`EC-C15-12`):** If `T < 1e-7f` OR `sigma < 1e-5f` OR `F <= 0.0f` OR `K <= 0.0f`, return exact intrinsic payoff `max(0.0f, sign * (F - K)) * df`, step Delta (`0.0f` or `sign * df`), and `gamma = vega = theta = 0.0f`. Zero division-by-zero or `NaN`.
2. **Fast `f32` Branch (`|d1| <= 6.0f`):** Uses Cody/Abramowitz-Stegun polynomial `norm_cdf_f32` (`max |err| < 7.5e-8`) delivering `>= 100_000_000` prices/sec on M-series Pro/Max.
3. **Dekker-Knuth Double-Float Branch (`|d1| > 6.0f`):** Represents values as error-free two-float pairs `struct df32 { float hi; float lo; }` using `two_sum(a, b)` and `two_prod(a, b)` (FMA-assisted `fma(a, b, -p)`), preventing cancellation between `N(d1) * F` and `N(d2) * K` for deep OTM/ITM strikes (`0.1×F` to `10×F`):

```metal
struct df32 { float hi; float lo; };

inline df32 quick_two_sum(float a, float b) {
    float s = a + b;
    float e = b - (s - a);
    return { s, e };
}
inline df32 df_two_sum(float a, float b) {
    float s = a + b;
    float v = s - a;
    float e = (a - (s - v)) + (b - v);
    return { s, e };
}
inline df32 df_two_prod(float a, float b) {
    float p = a * b;
    float e = fma(a, b, -p); // Exact Apple Silicon hardware IEEE-754 FMA
    return { p, e };
}
// When |d1| > 6.0f: evaluate log(F/K), d1, d2, exp(-0.5*d1^2), and complementary tail erfc(|d|/sqrt(2))
// using df32 pairs (48-bit effective mantissa); fallback flag bits set if extreme |d1| > 12.0f forces CPU f64 recompute.
```
Sibling shaders in `crates/tf-sys-apple/shaders/`:
- **`feature_screen.metal`:** Structure-of-Arrays (`SoA`) sweeps for `EMA`, `RSI`, `ATR`, `OBI`, `VWAP`, and rolling z-score (`screen_min_batch = 4_096` cells).
- **`philox_bootstrap.metal`:** Stateless counter-based **Philox4x32-10** bijection `(seed, path_id, step_idx) -> [u32; 4]` bit-identical to Rust `tf_compute::cpu_simd::philox4x32_10` (`0` bit mismatches across `100_000` samples).

### 2.4 `Accelerate` (`accelerate-src 0.3.2`) AMX vs `faer 0.21.6` Dispatch Table & `256 MiB` / `50%` Unified Memory Tiling
| Workload / Matrix Class | macOS ARM64 (`Metal` / `AMX`) | Linux CI & Fallback (`CpuSimdBackend`) | Crossover / Tiling Rule | Parity Target |
|---|---|---|---|---|
| `price_black76_batch` | `black76_batch.metal` (`f32` + `df32`) | `rayon` + NEON/AVX2 `f64` | `>= black76_min_batch (2_048)` | `<= 1e-5` rel (`<= 1e-6` abs if `\|ref\| < 1e-2`) |
| `screen_features_batch` | `feature_screen.metal` (`f32` SoA) | `rayon` + `ndarray 0.17` `f64` | `>= screen_min_batch (4_096)` | `<= 1e-5` rel (post-warmup) |
| `monte_carlo_bootstrap` | `philox_bootstrap.metal` (`f32`) | `philox4x32_10` CPU `f64` | `>= bootstrap_min_paths (512)` | KS `p > 0.05`, mean/std `<= 1e-3` rel |
| `matmul_cov_amx` (`f64` cov/HMM) | `Accelerate` `cblas_dsyrk` / `cblas_dgemm` (AMX) | Pure-Rust **`faer 0.21.6`** SIMD `f64` | Always AMX on macOS for `cols >= 32`; `faer` below or on Linux | `<= 1e-12` max abs (`< 0.8 ms` `512×512`) |
| `train_step_metal` / `infer_batch` | `candle-core 0.11.1` + `candle-nn 0.11.1` (`metal`) | `candle-core 0.11.1` CPU | `infer_min_batch (1_024)`; live `batch == 1` **always CPU P-core** | `<= 1e-4` max abs logit/prob |
| Accounting (`Price(i64)`, `Paise(i64)`) | **BANNED (`ARCH-11`)** | CPU `i64` / `i128` only | Always CPU | Exact **`0`** discrepancy |

`matmul_cov_amx` mirrors upper triangle to lower triangle and clamps diagonal variance `>= 1e-12` (`EC-C15-14`).

**Single-Host Continuous Auto-Scaling Matrix (`crates/tf-compute::host_probe` / `tf-cli host detect` — Identical `< 36.21 µs` C09 Core & Math Accuracy on Every Host):**
Docker RAM = `clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)` -> writes `infra/.env.host-auto` (`TF_LOCAL_AI_ENGINE_MODE = auto`, preferring host-native **Splash**/**oMLX** on `127.0.0.1:8000` per `ADR-C15-05`; legacy `TF_OLLAMA_ENABLED` fallback for `--profile llm`). Active disk cap = `floor(usable_free_disk_gb * 0.65)`; Bronze = `7d` (`<= 300 GB`) / `14d` (`301–600 GB`) / `30d` (`> 600 GB`); C14 memo = **`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`** (`ADR-C13-05`, `~60%` smaller); active PG `< 2.5 GB` via `90d` offload (`C21` tax online `< 50 MB/yr`).

| Reference Host (Illustrative) | Hardware (RAM / Free Disk) | `infra/.env.host-auto` Docker RAM | Thermal Duty-Cycle & Battery Guard | Backend / VRAM Cap / Tile Size | C14 Memo Cap | Active Disk Cap, Headroom & Retention |
|---|---|---|---|---|---|---|
| **M2 Air** (fanless) | `24 GB` RAM, `256 GB` free SSD | **`5 GB`** (`OLLAMA=false`) | **`70%`** + **AC-only Lane 3 guard** | `Metal` / **`35%`** / **`64 MiB`** | **`7 GiB`** | `<= 125 GB` cap (**`>= 131 GB`** / `51%` free, `5+ yr`, `7d` Bronze, `90d` PG `< 2.5 GB`) |
| **M4 Pro** (active laptop) | `24 GB` RAM, `256 GB` free SSD | **`5 GB`** (`OLLAMA=false`) | **`90%`** (active-cooled) | `Metal` / **`40%`** / **`128 MiB`** | **`7 GiB`** | `<= 125 GB` cap (**`>= 131 GB`** / `51%` free, `5+ yr`, `7d` Bronze, `90d` PG `< 2.5 GB`) |
| **M5 Max** (desktop) | `128 GB` RAM, `512 GB` free SSD | **`16 GB`** (`OLLAMA=true`) | **`100%`** | `Metal` / **`50%`** / **`256–512 MiB`** | **`15 GiB`** | `<= 234 GB` (**`>= 278 GB`** / `54%` free, `10+ yr`, `14d` Bronze, `90d` PG `< 2.5 GB`) |
| **Unknown Linux Cloud VM** | e.g., `32 GB` RAM, `400 GB` free | **`7 GB`** (`OLLAMA=false`) | **`100%`** | **`CpuSimdBackend` + `faer 0.21.6`** | **`12 GiB`** | `<= 260 GB` cap (`10+ yr`, `14d` Bronze, `90d` PG `< 2.5 GB`) |

Every `tile_chunk_bytes` MUST be an exact multiple of `16_384` (rejected at startup otherwise).

### 2.5 QoS Pinning, GCD Memory-Pressure Callback, 2-Second Autotuner & Parity Harness
- **macOS `pthread_set_qos_class_self_np` Mapping (and Linux Parity):**
  - `ThreadQosRole::LiveHotPath (1)` (`tf-trading-engine`, `tf-market-ingestor`, `tf-watchdog`): `QOS_CLASS_USER_INTERACTIVE = 0x21` (P-cores) | Linux: `nice(0)` / `sched_setaffinity`.
  - `ThreadQosRole::InteractiveBackground (2)` (C11 Lanes 1–2 `tf-event-worker`): `QOS_CLASS_USER_INITIATED = 0x19` | Linux: `nice(0)`.
  - `ThreadQosRole::BatchResearch (3)` (C11 Lane 3 `tf-research-worker`, `tf-ml-service`): `QOS_CLASS_UTILITY = 0x11` (E-cores) | Linux: `nice(+10)`.
- **GCD `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE` State Machine:** Callback performs **zero heap allocations**, writing `0` (`NORMAL`), `1` (`WARN`), or `2` (`CRITICAL`) into `AtomicU8`:
  - `WARN`: Halve `tile_chunk_bytes` (`256 MiB -> 128 MiB`), purge idle `MTLBuffer` pool, refresh Valkey `tf:compute:pressure:{service} = "WARN"`, emit `tf.compute.telemetry`.
  - `CRITICAL`: Drain active GPU command buffers, set `metal_throttled = true`, refresh `tf:compute:pressure:{service} = "CRITICAL"`, publish `MemoryPressureChanged { level: Critical }` on `tf.compute.telemetry` (triggering immediate C11/C17 `PAUSE_LANE` on `tf.jobs.control.3`), fall back to bounded CPU streaming (`< 50 ms`), fire C12 `P1` (`COMPUTE_UNIFIED_MEM_CRITICAL`).
  - Recovery: Restore `100%` tile budget strictly after `NORMAL` holds continuously for `30 s`.
- **2-Second Startup Autotuner (`startup_autotune_budget_ms = 2_000`):** Runs binary-search timing sweep across `[256, 512, 1024, 2048, 4096, 8192, 16384]` for `black76`, `screen`, and `bootstrap` whenever Valkey `tf:compute:autotune:{chip_id}` misses (`TTL = 604_800 s` = `7 days`), aborting cleanly at `>= 2_000 ms` with already-measured thresholds retained.
- **5-Kernel Parity Harness (`m0017` `compute_parity_runs`):** Runs at startup (`<= 25 ms`) and CI across all 5 kernels (`black76_max_rel_err`, `indicator_max_rel_err`, `bootstrap_ks_pvalue`, `amx_cov_max_abs_err`, `infer_max_abs_err`). Any failure inserts `passed = false`, emits C12 `P1` (`METAL_PARITY_FAIL`), and switches atomically to `CpuSimdBackend`.
- **`SpscRing128<T>` (`rtrb 0.3.1`):** `#[repr(C, align(128))]` zero-unsafe wrapper powering all 4 C09 rings (`inbound_events: 65_536`, `outbound_exec: 4_096`, `outbound_persist: 32_768`, `outbound_metrics: 16_384`), paired with `256 B` `#[repr(C, align(128))] TickL5` (`< 1.0 µs` p99.9).

```mermaid
stateDiagram-v2
  [*] --> Probing : Boot (ComputeConfig validated)
  Probing --> CpuOnly : Linux CI / No Metal / ForceCpu
  Probing --> SelfTest : MTLDevice found (hw.pagesize == 16384)
  SelfTest --> DegradedCpu : Shader error or parity breach (+C12 P1)
  SelfTest --> Autotune : Parity PASS & Valkey cache miss
  SelfTest --> MetalActive : Parity PASS & Valkey cache hit
  Autotune --> MetalActive : <= 2000ms sweep cached (7d)
  MetalActive --> ThrottledWarn : GCD WARN (tile 256MiB -> 128MiB)
  ThrottledWarn --> MetalActive : NORMAL sustained 30s
  ThrottledWarn --> DegradedCpu : GCD CRITICAL (drain + C11 pause + C12 P1)
  MetalActive --> DegradedCpu : GPU hang > 10s or CRITICAL
  DegradedCpu --> SelfTest : Pressure cleared & operator re-check

  classDef init fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef tune fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef cpu fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class Probing,SelfTest init
  class Autotune tune
  class MetalActive ok
  class ThrottledWarn warn
  class DegradedCpu err
  class CpuOnly cpu
```

---

## 3. C20 — Complete 20 Nightmare Chaos Drills (`D01..D20`), Loopback Guard, Exit Codes & Scorecard

### 3.1 `LoopbackOnlyEndpoint` DNS Panic Guard & `ARCH-03` Prod Ban
- `LoopbackOnlyEndpoint::parse_and_resolve(url_str)` permits **only** schemes `"http"` and `"ws"` (rejecting `"https"`, `"wss"`), resolves host via OS DNS (`ToSocketAddrs`), verifies non-empty result, and **panics immediately (exit code `4`)** if **any** returned `IpAddr` fails `ip.is_loopback()` (`127.0.0.0/8` or `::1`). Defeats `/etc/hosts` aliases and DNS rebinding (`EC-C20-01`, `EC-C20-02`).
- `crates/arch-tests` **`ARCH-03`** inspects `cargo metadata` across all **9 production binaries** (`tf-trading-engine`, `tf-market-ingestor`, `tf-watchdog`, `tf-api-gateway`, `tf-event-worker`, `tf-research-worker`, `tf-ml-service`, `tf-migrator`, `tf-cli` prod paths) and fails CI immediately if `tf-chaos` appears anywhere in transitive dependencies.
- Isolated `compose.test.yaml` project `tf-chaos-<run_id>` uses non-colliding loopback ports: PG17 `15432`, Valkey `16379`, NATS `14222`, OpenBao `18200`, and 3 mock brokers `19101..19103` (`BrokerId`: `Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX).

### 3.2 Seeded `ChaCha8Rng` Determinism Contract
Every drill receives a deterministic `drill_seed: u64` derived from `tf.chaos.master_seed` (`20261227`) via `u64::from_le_bytes(blake3(master_seed.to_le_bytes() || drill_id.as_bytes())[0..8])` (default fixed drill seeds `1001..1014` when run individually). All mock latency jitter, packet shuffle permutations, partial fill splits, and flash-crash tick paths draw exclusively from **`rand_chacha::ChaCha8Rng::seed_from_u64(drill_seed)`**.

### 3.3 Complete Deterministic Specification of ALL 20 Nightmare Chaos Drills (`Drill 01`–`Drill 20`; `D13`/`D14` via `tf-p2-f9-t13`, `D15..D18` Exec/WS/RL/Storage v2, `D19`/`D20` CAS/MIS/Expiry/Rate-Limit)

| Drill | Seed & Timeout | Exact `ChaCha8Rng` Fault Script | Exact Setup Fixture | Quantitative Pass Assertions | `RACE` / Law |
|---|---|---|---|---|---|
| **01 — WS Drop Mid-Hedge-First Basket** | `1001` / `15 s` | `Dhan(1)`: `WsFaultAction::DisconnectImmediate` on trigger `"FILL:LEG_1_HEDGE"` + `RestFaultAction::DelayMs { delay_ms: 100 }` on calls `1..=5` | `NFO:NIFTY:OPT:20261231:245000000:CE` Long `150` + `242000000:CE` Short `150`; certified standby `Zerodha(2)` | `1.` `short_qty <= long_hedge_qty` every tick; `2.` Short routes to `Zerodha(2)` OR aborts safely; `3.` `0` naked SPAN spikes; `4.` C12 `P1` `SINGLE_BROKER_FAILOVER` emitted | `RACE-04` |
| **02 — HTTP 500 During `FLATTEN_ALL` + Illiquid Reject** | `1002` / `25 s` | `Zerodha(2)`: calls `1..=3` `HttpStatus { 500, "INTERNAL_OMS_TIMEOUT" }`; calls `4..=99` on `242000000:CE` `RejectMarketOrder { "ERR_ILLIQUID_MARKET_BLOCKED" }` | Iron Condor: Short `24200 CE` (`-3,600` > `1,800` freeze), Long `24500 CE` (`+3,600`), manual-closed `24000 PE` (`0`) | `1.` `tf:kill:global:all == FLATTEN_ALL(3)` + `tf.kill.latch`; `2.` `0`-qty leg skipped (`0` reverse); `3.` Short sliced `1,800 + 1,800` via `₹0.05` (`500`) tick-aligned step-limit (`-1%/-2%/-5%/circuit`) strictly before Long; `4.` Final `net_qty == 0`; `5.` C12 `P0` fired; `6.` Stays `KILLED_FAIL_CLOSED` | `RACE-05`, `RACE-06` |
| **03 — Duplicate & Shuffled Fill Flood** | `1003` / `10 s` | `Dhan(1)`: `WsFaultAction::DuplicateAndShuffleFills { duplicate_count: 5, shuffle_window: 3 }` + `2x` REST recon replay (`ChaCha8Rng` Fisher-Yates across 100 perms) | BUY `150` `NFO:NIFTY:FUT:20261231:0:FUT` @ `Price(24_350_0000)` with 22-char `client_order_id` & 18-char `broker_tag` | `1.` Final `net_qty == 150` (`0` duplicate bookings); `2.` `0 Paise` diff in C03 margin & C08 `AttributionWaterfall`; `3.` C02 FSM ends `OrderState::Filled` (`0` invalid transitions) | `RACE-02`, Law 4 |
| **04 — Ambiguous Order Timeout (`DropTcpAfterAccept`)** | `1004` / `12 s` | `Fyers(3)`: `POST /v1/orders` call `1..=1` `RestFaultAction::DropTcpAfterAccept` (books order, RSTs TCP before HTTP `200`) | BUY `75` `MCX:CRUDEOIL:FUT:20261218:0:FUT`, `client_order_id` `TF-L-...`, 18-char `broker_tag` `TFL...` | `1.` C02 enters `OrderState::Ambiguous` and polls `GET /order_book` matching exact 18-char `broker_tag` before any retry; `2.` Total broker orders `== 1`; `3.` Final `net_qty == 75` | `RACE-01` |
| **05 — `-5%` Flash Crash + Empty L5 Bid + Circuit Lock** | `1005` / `15 s` | `WsFaultAction::InjectFlashGap { drop_bps: -500, duration_secs: 90, wipe_l5_bids: true, lock_lower_circuit: true }` | Open Long & Short on `NSE:RELIANCE:EQ:PERP:0:EQ` & `NFO:NIFTY:FUT:20261231:0:FUT` | `1.` C06 BOCPD detects changepoint `<= 5` ticks; `2.` C16 blocks new `Opening` (`InvalidOrEmptyL5Book`); `3.` C03/C19 halts new risk; `4.` C02 L5 sim yields `0` phantom fills below circuit | Law 2, C06 |
| **06 — `kill -9` & `SIGSTOP` + `tf-watchdog`** | `1006` / `30 s` | Phase A: OS `SIGSTOP` on `trading-engine` (`watchdog_timeout_ms = 2_000`). Phase B: OS `kill -9`, reboot from checkpoint + `TFWL` WAL | `5` active working orders on `Dhan(1)` + `Zerodha(2)`; active C16 cool-off (`tf:policy:counters:*`) | `1.` `tf-watchdog` cancels `5/5` orders `< 5,000 ms`, trips SHM + Valkey + `tf.kill.latch` + C12 `P0` `KILL_SWITCH_WATCHDOG_DEADMAN_FIRED`; `2.` Reboot replays `< 3,000 ms` with bit-exact `state_hash` & preserved cool-off; `3.` Boots `KILLED_FAIL_CLOSED` | `RACE-07`, `RACE-08`, `RACE-17` |
| **07 — Tampered C18 `PromotionCert` DB Row** | `1007` / `10 s` | SQL `UPDATE promotion_certificates SET max_lots = 200, stage = 'FULL_LIVE'` + `tf.certs.updated`; flip 1 bit in `strategy_ir_hash` | OpenBao-signed 283 B `MICRO_LIVE` cert (`max_lots = 2`) for `(Strat_A, Zerodha(2))`; `50`-lot order | `1.` `verify_strict()` rejects (`InvalidEd25519Signature`); `2.` `0` orders dispatched; `3.` C12 `P0` tamper alert `< 500 ms`; `4.` 1-bit IR hash flip blocks (`ArtifactHashMismatch`) | `RACE-11`, Law 6 |
| **08 — 3-Broker Feed Blackout + `BACKFILL_SYNTH`** | `1008` / `30 s` | All 3 brokers (`Dhan`, `Zerodha`, `Fyers`): `WsFaultAction::SilentStallMs { duration_ms: 20_000 }` (`> feed_blackout_kill_secs = 15 s`), then restore | All 3 streaming `LIVE_REAL`; open short `NFO:NIFTY:OPT:20261231:242000000:PE` | `1.` C01 marks `3/3` `STALE`; `2.` C19 auto-trips at `15 s` + C12 `P0` `ALL_FEEDS_DOWN_OPEN_POS`; `3.` Gap ticks tagged strictly `BACKFILL_SYNTH (3)`; `4.` `0` orders during blackout | Law 2 |
| **09 — Expiry `T-1` Delivery & `15:00 IST` ITM STT Trap** | `1009` / `10 s` | `SimulatedClock` advances across `T-1 14:30 IST` and expiry `15:00 IST` | Long ITM `NFO:INFY:OPT:20261231:15000000:CE` (`T-1 14:00`) + Long ITM `NFO:NIFTY:OPT:20261231:240000000:CE` (`T-0 15:00`) | `1.` C03 blocks new `T-1` ITM stock option openings + fires `RMS_ITM_PHYS_SETTL_TRAP` (`P0`); `2.` C03/C07 closes long ITM `NIFTY CE` `< 15:15 IST` (avoids `0.125%` STT); `3.` Exact `stt_ctt_paise` verified | Law 4 |
| **10 — PostgreSQL 17 `60 s` Outage Live** | `1010` / `80 s` | `docker pause` PG17 for `60 s` while streaming `1,000 ticks/s` + `20` fills, then `docker unpause` | Active `Dhan(1)` + `Zerodha(2)` live session | `1.` C09 `p99 < 10 µs` (`0` dropped orders); `2.` C08 spills & flushes `20/20` rows `< 10 s` post-unpause (`0` lost/dup); `3.` C12 `P0` `INFRA_POSTGRES_DOWN` fires `< 2 s` while PG paused; `4.` C16 `PUT /api/v1/policies/activate` returns `503` | `RACE-16` |
| **11 — Pre-Market DAG Partial Auth Failure** | `1011` / `20 s` | `Fyers(3)`: `POST /v1/auth/totp` calls `1..=99` `HttpStatus { 401, "INVALID_TOTP" }`; cleared at `09:35 IST` | `08:30 IST` C11 DAG (`DEGRADED_CONTINUE` on per-broker auth, `BrokerId 1..3`) | `1.` DAG ends `DEGRADED_SUCCEEDED` (`2/3` healthy warmed `< 09:00 IST`); `2.` `Fyers(3)` `OFFLINE` (`0` leaked orders); `3.` C12 `P0` `BROKER_AUTH_FAIL_PRE_0905` names `Fyers(3)`; `4.` `09:35 IST` Lane 1 re-auth brings `Fyers(3)` `ONLINE` with `0` engine restart | Continuity #1, #3 |
| **12 — Cross-Broker FIFO, Virtual-Netting & Paper Guard** | `1012` / `15 s` | Concurrent `500` `PAPER`/`SHADOW` fills + `25` STP virtual transfers + direct SQL `INSERT` attempts with `mode='PAPER'` and `is_virtual_netting=TRUE` | PAN `ABCDE1234F`, ISIN `INE009A01021`: Buy `100 @ ₹1,400` (`Zerodha(2)` `2024-05-10`), `2:1` split (`2024-06-15`), Sell `120 @ ₹900` (`Zerodha(2)` `2024-08-05`) | `1.` Direct SQL inserts fail **`SQLSTATE 23514`**; `2.` `0` paper/shadow/STP rows in `tax_trade_fills`; `3.` FIFO cost `₹84,000`, sale `₹1,08,000`, STCG `₹24,000` @ post-`23 Jul 2024` **`20%`**, open `80 @ ₹700`; `4.` STT excluded from transfer expenses; `5.` 8-file CA pack **`0 Paise`** diff | `RACE-15`, `RACE-18`, Law 7 |
| **13 (`D13`) — Concurrent Second-Host Session Guard (`host_session_locks`) + `StaleBrokerCapital` (`> 30 s`)** | `1013` / `15 s` | Phase A: Host A holds active `host_session_locks` (`lock_epoch = 4`, `expires_at = now + 45s`); accidentally launch a second live `tf-market-ingestor` + `tf-trading-engine` with a different `host_fingerprint_hash`. Phase B: Pause mock `Dhan(1)` funds endpoint so `LiveBrokerAccountState` ages `> 30 s` while attempting `OrderIntent::Opening` | Single-host PG17 sandbox & mock broker `Dhan(1)` (`19101`) | `1.` Second host's `PRE-C01-07` lock fence rejects boot fail-closed as **`KILLED_FAIL_CLOSED: STALE_HOST_SESSION_LOCK`** (`0` live WS sockets opened, `0` orders dispatched, `lock_epoch` stays `4`) + C12 **`P0` `STALE_HOST_SESSION_LOCK`** `< 2 s`; `2.` Aged `> 30 s` `LiveBrokerAccountState` fails closed with **`BlockReason::StaleBrokerCapital`** + C12 **`P0` `STALE_BROKER_CAPITAL`** (`Opening`/`ScaleIn` blocked; `RiskReducing`/`EmergencyFlatten` still allowed) | **`RACE-19`**, Single-Host + Live-Capital Law |
| **14 (`D14`) — `256 GB` Disk-Cap Emergency Prune + Screener Position-Pinned Demotion Guard** | `1014` / `20 s` | Simulate `256 GB` free SSD (`host_probe`: `<= 125 GB` cap, `7 GiB` C14 memo, `7d` Bronze, `90d` PG offload `< 2.5 GB`) dropping to `18.5%` free (`< 20%` `DISK_CAP_WARNING`) then `14.2%` free (`< 15%`), **plus** submit a C22 `ActiveUniverseSnapshot` attempting to demote an open position (`NFO:NIFTY:OPT:20261231:245000000:CE`), a C18-certified strategy symbol, and a `PAPER_SHADOW` leg to `TIER_C_1M_BARS` | Verified `> 7d` Bronze partitions (`offsite_verified_at IS NOT NULL`), 1 unverified Bronze partition, 1 unpinned `> 180d` Tier-B L5 partition, 1 pinned `> 180d` Tier-B L5 partition, active Lane 3 sweep, 3 pinned contracts | `1.` C12 `P1` **`DISK_CAP_WARNING`** fires at `18.5%`; `2.` Only `offsite_verified_at IS NOT NULL` Bronze `> 7d`, expired `90d` losing-trial C14 trace blobs, and unpinned `> 180d` Tier-B L5 (rolled atomically to `CompactL1Summary` after BLAKE3 verify!) pruned (unverified Bronze, pinned `> 180d` Tier-B L5, Tier-A Silver & **`0` C21 rows** untouched); `3.` Lane 3 pauses immediately at `14.2%` (`>= 17.0%` hysteresis); `4.` All 3 pinned contracts remain hard-pinned in `TIER_A_FULL_L5` marked **`PENDING_DEMOTION`** (`0` unsubscribes, **`ARCH-13`** violation blocked + `P1` alert) | **`RACE-20`**, **`ARCH-13`**, Storage Law |
| **15–18 (`D15..D18`) — Execution Hardening, OTR `35:1`, 4-Lane WS & RL/Storage v2** | `1015..1018` / `15–25 s` | See full fault scripts in [C01/C13 WS Lanes & Storage v2](C01_segregated_ws_lanes_and_storage_v2_spec.md), [C02/C05/C17 Exec Hardening & RL](C02_C05_C17_exec_hardening_and_closed_loop_rl_spec.md), and [C20](../components/C20_chaos_verification_harness.md) | `oms_disaster_sl_links`, `oms_otr_and_slippage_guards`, `ws_lane_assignments`, `rl_replay_manifests`, Storage v2 fixtures | `1.` `D15`: `Disaster SL-L` cancel-before-exit & monotonic `sl_resize_seq` (`0` reversals); `2.` `D16`: `OTR 35:1` brake, slippage circuit & `wal_sanitizer`; `3.` `D17`: `< 50 ms` `QUORUM_PEER` failover watermark + 4-step reconnect barrier; `4.` `D18`: `DR-OPE`/5-regime/`ECE<=0.04` RL gate + `~14 GB/yr` Storage v2 | **`RACE-21..24`**, **`ADR-C13-06`** |
| **19 (`D19`) — CAS Window Boundary, PCA Exclusion & Broker Auto-Square-Off Preemption Drill** | `1019` / `15 s` | `SimulatedClock` injects `Opening`/`ScaleIn` signals at `09:05:00` (Pre-Open CAS), Special Pre-Open, `15:32:00` (CAS), `15:45:00` (Post-Close), `08:50:00` (MCX Pre-Open), plus equities flagged `PCA`/`T2T`/`ASM`/`GSM`; holds open `MIS` shorts into `15:00–15:10` & `22:55–23:00 IST` | `IntradayMisOrder` (`ARCH-14`, `product_type = 'MIS'`) across `Zerodha(2)` EQ, `Dhan(1)` F&O (std + expiry), `Fyers(3)` MCX; `m0024` | `1.` `0` orders accepted in ANY CAS/auction/post-close/MCX-pre-open window (`CallAuctionWindowBlocked`); `2.` `0` orders accepted on `PCA`/`T2T`/`ASM`/`GSM` equities (`SurveillanceStockExcluded`); `3.` Hard flat completes strictly inside `15:05–15:10 IST` (EQ/F&O, avoiding `20%` short-delivery auction penalty), `15:00–15:05 IST` (expiry F&O), and `22:55–23:00 IST` (MCX); `4.` `0` automated `NRML`/`CNC`/`MTF`/`BTST` orders constructed | **`ARCH-14`**, Zero-CAS Law |
| **20 (`D20`) — Expiry-Day `+2%` Short ELM, Calendar-Spread Relief Removal, `08:45 IST` Fetch Fail & Fyers 3-Strike Rate-Limit Surge Drill** | `1020` / `20 s` | Part A: Set `is_expiry_day = TRUE` on both `NIFTY` (index) and `INFY` (single-stock) calendar spreads & short options on `Dhan(1)`. Part B: Inject `HttpStatus { 503 }` on `Fyers(3)` `08:45 IST` funds fetch while `Zerodha(2)` & `Dhan(1)` succeed. Part C: Flood `Fyers(3)` Std (`200/min`, `100k/day`) past `80%` (`165/min`) alongside Top-20 signals (`6_800..9_200 bps`, pair corr `0.81`) | `premarket_broker_risk_plans`, `short_margin_audit_logs`, `broker_conviction_rankings`, `rate_limit_simulation_profiles`, `rate_limit_audit_snapshots` (`m0024`) | `1.` **`+2%` extra ELM** charged on ALL expiry short options AND **`calendar_relief_paise == 0`** for **BOTH** index and single-stock derivatives; `2.` `RACE-25` barrier holds **`0` live entries** when ANY broker fails `08:45 IST` fetch + fires C12 `P0` `PREMARKET_FUNDS_FETCH_FAIL`; `3.` Fyers `80%` per-min guard throttles openings cleanly (`ban_strike_count == 0`, exits preserved); `4.` `RACE-26` skips `< 7_500 bps` & corr `0.81 > 0.65`, reserving sequentially in strict decreasing `conviction_bps` order | **`RACE-25`**, **`RACE-26`**, [SUB-C03-C16](C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md) |

### 3.4 Forensic WAL Failure Bundle Layout & Teardown Flow
```text
artifacts/chaos/{run_id}/
├── scorecard.json                      # Atomic write: scorecard.json.tmp -> fsync -> rename
├── scorecard.md                        # Human-readable summary table
└── {drill_id}/                         # Saved automatically on ANY fail/timeout (all drills if keep_passing_artifacts=true)
    ├── scenario.json                   # Exact MockBrokerScenario + ChaCha8Rng seed for instant replay
    ├── wal.parquet                     # Captured C09 TFWL WAL segment decoded + raw checkpoint.bin
    ├── mock_{dhan|zerodha|fyers}.jsonl   # Full HTTP/WS request-response transcripts (3 live brokers)
    ├── alert_events.json                 # Scrubbed alerts emitted on tf.alerts.emit.*
    ├── pg_dump.sql                     # Relevant tables (cert/tax/jobs/kill_events)
    ├── assertion_diff.txt              # Exact expected vs actual diff & first divergent seq_id
    └── logs/                           # watchdog.log, engine_boot.log, latency_hist.json
```

```mermaid
flowchart TB
  CLI["bins/tf-chaos-runner\n(--all --seed 20261227)"] --> LOOP["LoopbackOnlyEndpoint Guard\n(DNS Resolve -> is_loopback() Panic)"]
  LOOP -->|"Fail"| EX4["Exit 4: LOOPBACK_GUARD_VIOLATION\n(Zero Sockets Opened)"]
  LOOP -->|"Pass"| PROV["Provision compose.test.yaml\n(tf-chaos-run_id: 15432/16379/14222/18200)"]
  PROV -->|"Unhealthy"| EX3["Exit 3: SANDBOX_INFRA_FAIL"]
  PROV -->|"Ready"| DRILLS["Run Drills 01..20\n(ChaCha8Rng + 3 Mock Brokers 19101..19103)"]
  DRILLS -->|"Assertion Fail"| B1["Bundle WAL + JSONL -> Exit 1"]
  DRILLS -->|"Timeout > Budget"| B5["Bundle WAL + JSONL -> Exit 5"]
  DRILLS -->|"20/20 PASS"| PAR["500k 3-Mode Replay + C15 Metal/CPU\n+ 20-Cut Prefix Causality"]
  PAR -->|"Hash / Err / Leak"| B2["Bundle seq_id Diff -> Exit 2"]
  PAR -->|"100% PASS"| EX0["Atomic scorecard.json -> Exit 0"]
  B1 & B5 & B2 & EX0 --> DROP["Rust Drop Guard + SIGINT/SIGTERM\n(docker compose down -v + Unlink SHM)"]

  classDef run fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef guard fill:#fef3c7,stroke:#b45309,stroke-width:2px,color:#78350f
  classDef proc fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef clean fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class CLI run
  class LOOP,PAR guard
  class PROV,DRILLS proc
  class EX4,EX3,B1,B5,B2 err
  class EX0 ok
  class DROP clean
```

### 3.5 `bins/tf-chaos-runner` Exit Codes (`0..5`) & `scorecard.json` / `chaos_scorecards` Schema
| Exit Code | Exact Meaning | Mandatory Negative CI Test Proof |
|---|---|---|
| `0` | All `20/20` drills (`D01..D20`) + `500k`-event 3-mode determinism + Metal/CPU parity + `20`-cut causality **PASS** | `20/20` consecutive runs (`0%` flake, `< 180 s`) |
| `1` | One or more assertions in Drills 01–20 failed | Deliberately break Drill 04 mock order count -> exit `1` |
| `2` | Determinism `state_hash` mismatch, `pnl_diff_paise != 0`, causality leak, or Metal error `> 1e-5` | Inject `1 Paise` skew -> exit `2` |
| `3` | Ephemeral sandbox (`compose.test.yaml` / PG / Valkey / NATS / OpenBao) failed provisioning/teardown | Point to closed PG port -> exit `3` |
| `4` | **`LoopbackOnlyEndpoint` safety violation** (non-loopback IP or `https://`/`wss://`) | Pass `https://api.kite.trade:443` or DNS alias -> exit `4` |
| `5` | Suite or drill exceeded hard timeout budget (`tf.chaos.suite_timeout_secs = 180`) | Force `--suite-timeout-secs 1` -> exit `5` |

```sql
-- crates/app-migrations/src/m0020_tf_chaos_ui_and_sql_roles.rs
CREATE TABLE chaos_scorecards (
    run_id          UUID PRIMARY KEY,
    kernel_version  TEXT NOT NULL,
    git_sha         TEXT NOT NULL,
    master_seed     BIGINT NOT NULL,
    overall_status  TEXT NOT NULL CHECK (overall_status IN ('PASS', 'FAIL')),
    ci_exit_code    SMALLINT NOT NULL CHECK (ci_exit_code BETWEEN 0 AND 5),
    drills_passed   SMALLINT NOT NULL,
    drills_total    SMALLINT NOT NULL,
    duration_ms     BIGINT NOT NULL,
    scorecard_json  JSONB NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

```json
{
  "schema_version": 1,
  "run_id": "01941234-c200-7000-8000-000000000020",
  "kernel_version": "0.1.0+a1b2c3d4",
  "git_sha": "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678",
  "master_seed": 20261227,
  "started_at_utc": "2026-12-27T18:30:00Z",
  "duration_ms": 142310,
  "overall_status": "PASS",
  "ci_exit_code": 0,
  "drills_passed": 20,
  "drills_total": 20,
  "determinism_checks": {
    "events_replayed": 500000,
    "backtest_state_hash": "7c9e6679742540de944be07fc1f90ae77c9e6679742540de944be07fc1f90ae7",
    "paper_state_hash": "7c9e6679742540de944be07fc1f90ae77c9e6679742540de944be07fc1f90ae7",
    "wal_replay_state_hash": "7c9e6679742540de944be07fc1f90ae77c9e6679742540de944be07fc1f90ae7",
    "pnl_diff_paise": 0,
    "passed": true
  },
  "metal_cpu_parity": {
    "status": "PASS",
    "max_abs_error": 0.0000023,
    "tolerance": 0.00001,
    "nan_count": 0
  },
  "causality_prefix_check": {
    "cut_points_tested": 20,
    "leakage_violations": 0,
    "passed": true
  },
  "drills": [
    {
      "drill_id": "DRILL_01",
      "name": "WS Drop Mid-Hedge-First Basket",
      "seed": 1001,
      "status": "PASS",
      "duration_ms": 4820,
      "timeout_ms": 15000,
      "assertions_passed": 4,
      "assertions_total": 4,
      "failure_reason": null,
      "artifact_bundle_path": null
    }
  ]
}
```
On Linux CI without Apple Metal, `metal_cpu_parity.status` records `"SKIPPED_NON_MACOS"` when `tf.chaos.allow_skip_metal_on_linux = true`; the macOS Apple Silicon release gate mandates `"PASS"`.

---

## 4. Traversal

- **Parent Specifications:** [C15 — Apple Silicon Compute Engine](../components/C15_apple_silicon_compute_engine.md) | [C20 — Chaos Engineering & Verification Harness](../components/C20_chaos_verification_harness.md)
- **Sibling Sub-Specs:** [C09 WAL & Replay](C09_kernel_wal_wire_format_and_replay_spec.md) | [C10–C13 Rules, Jobs, Alerts & Lakehouse](C10_C11_C12_C13_rules_jobs_alerts_lakehouse_spec.md) | [C18/C19 Governance & Flatten](C18_C19_governance_crypto_and_flatten_protocol.md) | [C21 ITR Tax Pack](C21_indian_itr_fifo_112a_and_ca_pack_spec.md) | [SUB-C22 Screener & Portable Sync](C22_screener_scoring_storage_and_fleet_sync_spec.md)
- **Implementation Plan:** [P2 — C01 Brokers 3–5, C20 Chaos & UI-2 (`tf-p2-f8..f9`)](../../implementation_plan/phase2/P2_f8_f9_c20_chaos_12_drills.md) | [P3 — C15 Compute & C14 Registry (`tf-p3-f1..f2`)](../../implementation_plan/phase3/P3_f1_f2_c15_apple_silicon.md) | [Bead Dependency Ledger](../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Rust Ecosystem & Feasibility](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Performance & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md) | [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md)
- **Root Docs:** [README.md](../../README.md) | [ARCHITECTURE.md](../../ARCHITECTURE.md) | [DEVELOPMENT_LIFECYCLE.md](../../lifecycle/DEVELOPMENT_LIFECYCLE.md) | [GLOSSARY.md](../../GLOSSARY.md) | [ADR_RFC_INDEX.md](../../adr/ADR_RFC_INDEX.md)
