# C15 — Apple Silicon Compute & Execution Optimization Engine

[Home](../README.md) | [Architecture](../ARCHITECTURE.md) | [Lifecycle](../DEVELOPMENT_LIFECYCLE.md) | [Glossary](../GLOSSARY.md) | [ADRs & RFCs](../ADR_RFC_INDEX.md)

| Metadata | Value |
|---|---|
| **Component ID** | `C15` |
| **Build Phase** | Phase 3 (Hybrid native build profile prepared in Phase 0) |
| **Primary Crates** | `crates/tf-compute` (`100%` safe facade, `SpscRing128` via `rtrb`, portable `CpuSimdBackend`) + `crates/tf-sys-apple` (quarantined macOS ARM64 FFI leaf crate) |
| **Helper Modules** | `tf_compute::{backend,host_probe,metal,amx,cpu_simd,spsc,qos,memory_pressure,parity}` backed on macOS ARM64 by `tf_sys_apple::{page_alloc,metal,amx_blas,qos,memory_pressure}` |
| **Service Binaries** | Linked natively (`aarch64-apple-darwin`) into `tf-trading-engine`, `tf-market-ingestor`, `tf-watchdog`, `tf-research-worker`, and `tf-ml-service`; portable `CpuSimdBackend` linked into Linux CI & fallback container `tf-ml-service`; diagnostics exposed by `tf-api-gateway` |
| **Docker Containers / macOS `launchd` Daemons** | Native macOS `launchd` (`~/Library/LaunchAgents/`): `com.truefill.watchdog` (P-Core), `com.truefill.market-ingestor` (P-Core), `com.truefill.trading-engine` (P-Core), `com.truefill.research-worker` (E-Core + Metal), `com.truefill.ml-service` (E-Core + Metal + AMX); Docker: `truefill-ml-service` (`--profile linux-ml-only` fallback) + `compose.native.yaml` loopback infra (`truefill-db`, `truefill-redis`, `truefill-nats`, `truefill-openbao`, `truefill-api-gateway`) |
| **SeaORM Migration ID(s)** | `m0017_tf_c14_registry_and_c15_compute.rs` (`compute_parity_runs` hardware parity audit table) |
| **Lint Policy** | **`crates/tf-compute` stays strictly `#![forbid(unsafe_code)]`** (`[lints] workspace = true`; lock-free `SpscRing128` wraps pure-Rust safe-API **`rtrb 0.3.1`** inside `#[repr(C, align(128))]` with `0` workspace `unsafe` lines). macOS Metal (`objc2-metal 0.3.2`, `objc2 0.6`, `block2 0.6`), `Accelerate.framework` AMX BLAS, `pthread_set_qos_class_self_np`, `16_384`-byte `posix_memalign`, and GCD memory-pressure FFI are quarantined strictly inside audited leaf crate **`crates/tf-sys-apple`** (`~550` LOC) with `#![deny(unsafe_op_in_unsafe_fn)]`, `#![deny(clippy::undocumented_unsafe_blocks)]`, zero `pub unsafe fn` exports, and `crates/arch-tests` **`ARCH-02`** allowlist + **`ARCH-11`** (`Price`/`Paise` banned from Metal) |
| **Profitability Pillar** | **(D) Solo-Ops Automation** (Primary) + **(A) Alpha Generation** (Secondary) — per [Pillar 1](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) |
| **Scaffold Reuse** | Preserves `rust-app-scaffold v1.2.3` `ndarray 0.17`, Linux Docker Compose infra (`truefill-db`, `truefill-redis`, `truefill-nats`, `truefill-openbao`, `truefill-ingress`, `truefill-egress`, `Observability`, `truefill-ui`), `app-telemetry`, `app-audit`, and `100%` green Linux CI |
| **Deep Recursive Sub-Spec** | [SUB-C15-C20 — Apple Silicon Metal/AMX Compute & 14 Nightmare Chaos Drills](subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) \| [SUB-C22 — Screener Scoring, Storage & Portable Sync](subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md) |
| **Implementation Plan** | [P3 — C15 Compute & C14 Registry (`tf-p3-f1..f2`)](../implementation_plan/phase3/P3_f1_f2_c15_apple_silicon.md) \| [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md) |
| **Upstream Deps** | [C13 Lakehouse](C13_medallion_data_pipeline.md) (`16_384`-byte Arrow/Parquet NVMe buffers), [C11 Jobs](C11_resumable_job_workflow_engine.md) (Lane 3 throttle signals) |
| **Downstream Users** | [C01 Black-76](C01_broker_gateway_market_data.md), [C02 Parallel Runner](C02_oms_l5_simulator.md), [C04 Discovery](C04_automated_strategy_discovery.md), [C05 ML](C05_strategy_ml_runtime_management.md), [C06 Regime](C06_market_regime_engine.md), [C09 Kernel](C09_unified_deterministic_kernel.md), [C17 AutoFactory](C17_autonomous_alpha_loop.md), [C19 Watchdog](C19_failsafe_kill_switch.md) |

---

## 1. PRD — Plain-English Purpose & User Outcomes

### 1.1 Plain-English Problem Statement
Apple Silicon M-series workstations (M1/M2/M3/M4 Pro, Max, and Ultra) hold extraordinary computing hardware inside a quiet, low-power desktop: a **Metal GPU** sharing **Unified Memory** directly with the CPU (zero PCIe copy bottleneck), wide **ARM64 NEON SIMD** pipelines, dedicated **Apple AMX** ([AMX](../GLOSSARY.md)) matrix coprocessors, 5–7+ GB/s NVMe SSDs, and physically separate **Performance Cores (P-cores)** and **Efficiency Cores (E-cores)**.

However, Linux containers running inside Docker Desktop on macOS live behind a Linux virtual machine that **cannot see Metal GPU, cannot share Unified Memory pages, cannot call Apple `Accelerate.framework` / AMX, and adds virtualization timer jitter** to latency-critical trading loops.

**C15 bridges both worlds cleanly.** It implements a pure-Rust hexagonal `ComputeBackend` trait inside `crates/tf-compute`:
- On a local Apple Silicon Mac, compute-heavy and latency-sensitive workers (`trading-engine`, `market-ingestor`, `research-worker`, `ml-service`) run natively as `aarch64-apple-darwin` binaries talking to Docker Compose infra over `127.0.0.1`, unlocking Metal GPU, zero-copy `16_384`-byte page-aligned Arrow buffers, `Accelerate.framework` AMX BLAS, `128`-byte cache-line SPSC rings, and strict P-core versus E-core macOS QoS isolation.
- On Linux CI runners and cloud servers, the exact same crate compiles cleanly with `CpuSimdBackend`, guaranteeing 100% portable builds and automated **CPU-vs-Metal numerical parity verification**.

### 1.2 Target User Stories & Operator Outcomes
- **Massive Overnight Discovery Speed (Quant Researcher):** Price 100,000+ [Black-76](../GLOSSARY.md) option contracts per batch, sweep technical indicators across years of ticks, run Monte Carlo block bootstraps, and train [C05](C05_strategy_ml_runtime_management.md)/[C08](C08_decision_ledger_post_exit_rl.md) ML/RL models directly on the Metal GPU using zero-copy Unified Memory.
- **Jitter-Free Live Trading (Live Trader):** Pin [C09 Live Kernel](C09_unified_deterministic_kernel.md), [C01 WS Aggregator](C01_broker_gateway_market_data.md), and [C19 Watchdog](C19_failsafe_kill_switch.md) strictly to **Performance Cores** (`QOS_CLASS_USER_INTERACTIVE`) with `128`-byte cache-aligned lock-free rings, while [C11](C11_resumable_job_workflow_engine.md) Lane 3 compaction and research stay isolated on **Efficiency Cores** (`QOS_CLASS_UTILITY`).
- **Guaranteed Financial Precision (Cautious Engineer):** Use fast `f32` Metal shaders solely for high-volume screening, ML, and bootstraps, and force every surviving candidate through exact `i64` ([Fixed-Point Price](../GLOSSARY.md) `Price(i64)` scaled by `10_000`, `Paise(i64)`) and `f64` CPU verification before entering [C04](C04_automated_strategy_discovery.md)'s final gauntlet or live trading.

### 1.3 Success Metrics
| Outcome Metric | Concrete Target | Verification Method |
|---|---|---|
| Metal batched Black-76 throughput | `>= 100_000_000` option prices/sec on M-series Pro/Max class | Criterion benchmark on 250k-contract option chain |
| Live P-core SPSC ring handoff latency | `< 1.0 µs` p99.9 (`#[repr(C, align(128))]`, zero false sharing) | Pinned two-thread Apple Silicon micro-benchmark |
| Zero-copy Metal buffer rate | `>= 99.5%` of Arrow sweeps mapped via `newBufferWithBytesNoCopy` | `tf_c15_unaligned_copy_total` Prometheus ratio |
| Numerical parity (Metal vs CPU) | `100%` pass against Section 2.1 exact tolerance table | Startup self-test + CI parity test suite |
| Linux Docker CI compatibility | `100%` build & test pass via `CpuSimdBackend` | GitHub Actions `x86_64-unknown-linux-gnu` & `aarch64-unknown-linux-gnu` |

### 1.4 Solo-Maintainer & Consistent-Profitability Alignment
Under [Pillar 1 — Solo Profitability Mission & PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md), fixed infrastructure overhead directly taxes solo compounding: renting a dedicated cloud GPU cluster (`₹40,000–₹1,20,000/month`) would swallow `25%–50%` of annual net profits on a `₹25 Lakh` trading account before a single trade is won. C15 eliminates cloud GPU rent and maximizes solo execution edge on one local Apple Silicon workstation within `<= 15 min/day` ops:
1. **`$0` Cloud GPU Rent via Local Metal & AMX:** Batched Metal Black-76 (`>= 100M` prices/sec), zero-copy `16_384`-byte Unified Memory Arrow sweeps, `candle-core`/`candle-nn` Metal CQL Offline RL (`< 400 ms`/epoch), and `Accelerate.framework` AMX `f64` covariance (`< 0.8 ms`) deliver institutional overnight discovery speed for [C04](C04_automated_strategy_discovery.md), [C05](C05_strategy_ml_runtime_management.md), [C06](C06_market_regime_engine.md), and [C17](C17_autonomous_alpha_loop.md) at zero recurring compute fees.
2. **Sub-Microsecond Live Execution Isolation:** Pinning `tf-trading-engine`, `tf-market-ingestor`, and `tf-watchdog` strictly to Performance Cores (`QOS_CLASS_USER_INTERACTIVE = 0x21`) with `128`-byte cache-isolated `SpscRing128` (`< 1.0 µs` p99.9) protects [C09](C09_unified_deterministic_kernel.md)'s `< 36.21 µs` deterministic dispatch budget against expiry-day `250k ticks/s` bursts—preventing adverse L5 slippage leaks.
3. **Zero-Babysitting Thermal, VRAM & Parity Guardrails:** Hard `max_gpu_mem_pct = 50%` tiling (`256 MiB`), GCD `MEMORYPRESSURE_WARN/CRITICAL` automatic throttling, `< 50 ms` automatic fallback to `CpuSimdBackend`, and mandatory `i64`/`f64` Stage-B verification ensure overnight runs never OOM the workstation or silently corrupt Indian rupee accounting.

---

## 2. Requirements & Scope

### 2.1 Functional Requirements (`FR-C15-*`)
- **`FR-C15-01` — Hexagonal `ComputeBackend` Trait (6 Core Kernels + Diagnostics):** Expose one pure-Rust trait implemented by `MetalBackend` (`#[cfg(all(target_os = "macos", target_arch = "aarch64"))]`) and `CpuSimdBackend` (always compiled on all OS/architectures) providing:
  1. `price_black76_batch`: Batched European futures-option pricing & Greeks (`price, delta, gamma, vega, theta`) for C01/C04 — **including on-the-fly Black-76 L5 synthesis for the 2021–2024 cold archive** (`0 B` synthetic L5 stored on disk, keeping total 5-yr bootstrap `~29 GB`!).
  2. `screen_features_batch`: Vectorized indicator & microstructure feature sweeps (`EMA, RSI, ATR, OBI, VWAP, z-score`) over Structure-of-Arrays (SoA) Arrow columns for C02/C04 — powering **`ADR-C13-05` Gold feature virtualization** (recomputing trivial rolling indicators `EMA`, `RSI`, `ATR`, `VWAP`, `MACD`, `SuperTrend`, `Bollinger` on-the-fly in RAM / Metal GPU via DataFusion + `tf-compute` in **`< 15 ms/year`**, `0 B` on disk).
  3. `monte_carlo_bootstrap`: Deterministic stationary block-bootstrap equity/return path simulator using shared counter-based **Philox4x32-10** PRNG for C04.
  4. `matmul_cov_amx`: Exact `f64` symmetric covariance and factor projection (`cblas_dsyrk` / `cblas_dgemm` via `Accelerate.framework` on Apple Silicon AMX; portable `f64` BLAS on Linux) for C06 Regime / Portfolio Correlation.
  5. `train_step_metal`: Batched forward/backward optimizer step (`candle-core 0.11.1` + `candle-nn 0.11.1` with `metal` feature on macOS ARM64; `candle-core` CPU fallback on Linux; explicitly excluding `burn-tch` and `burn-flex` per [Pillar 4](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)) for C05 ML & C08 Offline RL.
  6. `infer_batch`: Batched model inference for C05 meta-labeling and C06 regime scoring.
- **`FR-C15-02` — Adaptive CPU-vs-Metal Dispatch Crossover Thresholds:** Route small workloads to CPU/NEON to avoid Metal command-buffer submission overhead (~`40–80 µs`), and dispatch large workloads automatically to Metal GPU once input size `>=` crossover threshold:
  - `black76_min_batch = 2_048` contracts (`[256..65_536]`)
  - `screen_min_batch = 4_096` bar-feature cells (`[512..131_072]`)
  - `bootstrap_min_paths = 512` paths (`[64..16_384]`)
  - `infer_min_batch = 1_024` rows (`[128..32_768]`)
  Optionally refine exact per-chip thresholds via a bounded **2-second startup calibration** (`startup_autotune_enabled = true`, `startup_autotune_budget_ms = 2_000`), cached per hardware model string in Valkey `tf:c15:autotune:{chip_id}` for `7` days.
- **`FR-C15-03` — Zero-Copy `MTLResourceStorageModeShared` with `16_384`-Byte Apple Silicon Page Alignment (Aligned with C13):** Apple Silicon virtual memory uses **`16_384`-byte (16 KiB) pages** (`page_size = 16_384`). Provide a custom `PageAlignedAllocator` registered directly into [C13](C13_medallion_data_pipeline.md)'s embedded Apache DataFusion / Arrow `MemoryPool` so Silver/Gold Parquet reads (`ticks_l5_compact_v2`, Tier-B `> 180d` `ticks_l1_summary`, `bars`, `option_chains` with `Float16` non-monetary Greeks & `Int64` monetary prices/strikes/GEX, `regime_vectors`, `rl_trajectories`, `128 MiB` / `500k` row groups) land on exact `16_384`-byte boundaries with lengths padded to multiples of `16_384`. `MTLDevice::newBufferWithBytesNoCopy(..., MTLResourceStorageModeShared, ...)` then shares physical Unified Memory pages between CPU and Metal GPU with **zero bytes copied**. If an external buffer fails alignment (`ptr % 16_384 != 0 || len % 16_384 != 0`), copy safely into a pooled page-aligned staging buffer and increment `tf_c15_unaligned_copy_total`.
- **`FR-C15-04` — Apple Silicon 128-Byte Cache-Line SPSC Ring Buffer (Aligned with C01 & C09):** Provide a lock-free single-producer single-consumer ring buffer (`SpscRing128<T>`) with `#[repr(C, align(128))]` padding separating producer `head`, consumer `tail`, and payload slots so M-series 128-byte L1/L2 cache lines suffer zero false sharing. Align directly with [C01](C01_broker_gateway_market_data.md)'s exact 256-byte `#[repr(C, align(128))] TickL5` (2 cache lines) and power all **4 [C09](C09_unified_deterministic_kernel.md) SPSC rings**: `inbound_events` (`65_536` slots), `outbound_exec` (`4_096` slots), `outbound_persist` (`32_768` slots), and `outbound_metrics` (`16_384` slots).
- **`FR-C15-05` — macOS `pthread_set_qos_class_self_np` P-Core vs E-Core Thread Pinning (Aligned with C09 & C11):**
  - Pin latency-critical live threads ([C09](C09_unified_deterministic_kernel.md) Live Kernel, [C01](C01_broker_gateway_market_data.md) Multi-Broker WS Aggregator, [C19](C19_failsafe_kill_switch.md) Watchdog) to **`QOS_CLASS_USER_INTERACTIVE`** (`0x21`, relative priority `0`) so macOS XNU schedules them strictly onto **Performance Cores (P-cores)**.
  - Pin [C11](C11_resumable_job_workflow_engine.md) Lanes 1–2 interactive operational workers (`event-worker`, `CpuQosHint::UserInitiated`) to **`QOS_CLASS_USER_INITIATED`** (`0x19`, relative priority `0`).
  - Pin [C11](C11_resumable_job_workflow_engine.md) Lane 3 heavy research workers (`research-worker`, `CpuQosHint::UtilityECore`: [C17](C17_autonomous_alpha_loop.md) AutoFactory, [C13](C13_medallion_data_pipeline.md) compaction, [C08](C08_decision_ledger_post_exit_rl.md) post-exit batch) to **`QOS_CLASS_UTILITY`** (`0x11`, relative priority `0`) so XNU isolates them onto **Efficiency Cores (E-cores)**.
  - On Linux, map deterministically to `nice(0)` / real-time `sched_setaffinity` (live) vs `nice(+10)` (Lane 3).
- **`FR-C15-06` — `Accelerate.framework` AMX BLAS Integration:** On `aarch64-apple-darwin`, invoke Apple's `Accelerate.framework` (`cblas_dsyrk` for symmetric covariance matrices in C06, `cblas_dgemm` for factor/HMM projections) which hardware-dispatches onto the Apple Matrix Coprocessor (**AMX**) in full `f64` IEEE-754 precision.
- **`FR-C15-07` — Unified Memory Soft VRAM Ceiling & macOS Memory-Pressure Callback (Aligned with C11 & C17):** Cap total active Metal `MTLBuffer` allocations at `max_gpu_mem_pct` of physical Unified Memory (default `50%`, range `[20%..50%]` matching `TF_UNIFIED_MEM_CAP_PCT <= 50`) via bounded chunked tiling (`tile_chunk_bytes = 256 MiB`). Subscribe to macOS GCD `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE`:
  - `NORMAL`: `100%` tile budget active.
  - `WARN`: Immediately halve tile budget (`50%`), release idle pooled `MTLBuffer`s, refresh Valkey `tf:c15:pressure:{service_name} = "WARN"`, and publish `MemoryPressureChanged { level: Warn }` on `tf.compute.telemetry`.
  - `CRITICAL`: Drain active command buffers, set `metal_throttled = true`, refresh `tf:c15:pressure:{service_name} = "CRITICAL"`, publish `MemoryPressureChanged { level: Critical }` on `tf.compute.telemetry` so [C11](C11_resumable_job_workflow_engine.md) immediately emits `PAUSE_LANE` on `tf.jobs.control.3` and [C17](C17_autonomous_alpha_loop.md) pauses Lane 3 GPU dispatch after checkpointing its micro-batch, downgrade directly to bounded CPU streaming, and emit a C12 P1 alert (`C15_UNIFIED_MEM_CRITICAL`).
- **`FR-C15-08` — Two-Stage `f32` Metal Screening -> Mandatory `i64`/`f64` CPU Verification & Parity Matrix:** Never execute live orders, SPAN margin, fees, or final C04 gauntlet verdicts in `f32`. Every candidate screened on Metal `f32` MUST pass exact CPU `i64` (`Price(i64)`, `Paise(i64)`) and `f64` verification inside C09. Enforce the following exact **CPU-vs-Metal Parity Tolerance Table** during startup self-test and CI:

| Kernel / Math Domain | Metal Precision | CPU Reference | Exact Parity Pass Criterion |
|---|---|---|---|
| `price_black76_batch` (Price, Delta, Gamma, Vega, Theta) | `f32` | `f64` | Relative error `<= 1e-5` (or abs error `<= 1e-6` when `|ref| < 1e-2`) |
| `screen_features_batch` (`EMA, RSI, ATR, OBI, VWAP`) | `f32` | `f64` | Relative error `<= 1e-5` across all non-warmup bars |
| `monte_carlo_bootstrap` (seeded Philox4x32-10, `>= 10_000` paths) | `f32` | `f64` | Two-sample KS-test `p-value > 0.05` AND `|mean_rel_err| <= 1e-3` AND `|std_rel_err| <= 1e-3` |
| `matmul_cov_amx` (`cblas_dsyrk` / `cblas_dgemm`) | `f64` (AMX) | `f64` (CPU) | Max absolute elementwise delta `<= 1e-12` |
| `infer_batch` (C05/C06 neural/tree tensor batch) | `f32` | `f32`/`f64` | Max absolute logit/probability delta `<= 1e-4` |
| Financial Accounting (`Price(i64)`, `Paise(i64)`, C03 fees, C08 waterfall) | **FORBIDDEN** | `i64` / `i128` | Exact `0` discrepancy (CPU-only compile/runtime invariant) |

### 2.2 Non-Functional Requirements (`NFR-C15-*`)
| Metric | Exact Target | Verification Method |
|---|---|---|
| Startup self-test duration | `<= 25 ms` (parity check) + `<= 2_000 ms` (optional auto-tune) | Startup timing log + integration test |
| Batched Black-76 throughput (Metal) | `>= 100M` options/sec on M2/M3/M4 Pro/Max | Criterion benchmark |
| SPSC ring push/pop latency (P-core) | `< 1.0 µs` p99.9 (`< 120 ns` median) | Pinned 2-thread benchmark |
| AMX `512 × 512` `cblas_dsyrk` latency | `< 0.8 ms` p99 on Apple Silicon | Criterion AMX benchmark |
| Metal shader failure degradation | `0` service crashes; automatic fallback to `CpuSimdBackend` in `< 50 ms` | Fault-injected bad-shader startup drill |
| Native release SIMD verification | Startup warns via Prometheus metric `tf_c15_native_simd_active == 0` if compiled without `target-cpu=native` | Build script `build.rs` cfg check |

### 2.3 Configuration Parameters & Strict Bounds
All parameters live under `[c15]` and are hard-validated at startup (`ConfigValidationError` on out-of-range input).

| Config Key | Type | Default | Unit | Valid Range `[min..max]` | Exact Boundary Behavior |
|---|---|---|---|---|---|
| `c15.backend_mode` | `enum` | `Auto` | mode | `[Auto, ForceCpu, ForceMetal]` | `ForceMetal` fails startup if no Metal device present; `Auto` falls back cleanly to `CpuSimdBackend` |
| `c15.black76_min_batch` | `usize` | `2_048` | contracts | `[256..65_536]` | Batch size `< min` runs on CPU/NEON; `>= min` dispatches to Metal |
| `c15.screen_min_batch` | `usize` | `4_096` | cells | `[512..131_072]` | `bars * features >= min` dispatches to Metal; `< min` runs on CPU/NEON |
| `c15.bootstrap_min_paths` | `usize` | `512` | paths | `[64..16_384]` | `paths >= min` dispatches to Metal Philox kernel; `< min` runs on CPU |
| `c15.infer_min_batch` | `usize` | `1_024` | rows | `[128..32_768]` | Live single-tick inference (`batch == 1`) ALWAYS stays on CPU P-core (`< 50 µs`) |
| `c15.startup_autotune_enabled` | `bool` | `true` | flag | `[false, true]` | `false` skips calibration and uses configured static thresholds verbatim |
| `c15.startup_autotune_budget_ms` | `u32` | `2_000` | milliseconds | `[0..10_000]` | Calibration aborts cleanly once elapsed `>= budget_ms`, keeping already-measured thresholds |
| `c15.host_probe_auto_scale` | `bool` | `true` | flag | `[false, true]` | Runs `crates/tf-compute::host_probe` (`tf-cli host detect`) on boot to auto-detect `os`, `arch`, `total_ram_gb`, `p_cores`/`e_cores`/`vcpus`, `usable_free_disk_gb`, `has_metal_gpu`, `is_battery_powered`, `is_fanless_laptop`, `host_fingerprint_hash` and emit `infra/.env.host-auto`. |
| `c15.max_gpu_mem_pct` | `u8` | `auto` (`35`/`40`/`50`) | percent RAM | `[20..50]` | Continuous `host_probe` soft cap on macOS Apple Silicon (`35%` <= 24G fanless, `40%` <= 32G active, `50%` >= 64G; `0%` on `CpuSimdBackend` Linux VM). |
| `c15.tile_chunk_bytes` | `usize` | `auto` | bytes | `[16_777_216..536_870_912]` | Exact multiple of `16_384`; auto-scaled: `64 MiB` (<= 24G fanless), `128 MiB` (<= 32G active), `256–512 MiB` (>= 64G); halved under `WARN`. |
| `c15.local_ai_engine_mode` | `enum` | `ExternalHostOpenAi` | mode | `[ExternalHostOpenAi, DockerOllama, Disabled]` | Prefers host-native OpenAI-compatible **Splash** / **oMLX** (`http://127.0.0.1:8000/v1`, Docker `host.docker.internal:8000/v1`) without launching Docker Ollama (`ADR-C15-05`). |
| `c15.local_ai_base_url` | `string` | `http://127.0.0.1:8000/v1` | URL | Loopback / `host.docker.internal` / allowlisted HTTPS | Keyless loopback default for Splash and oMLX; Dockerized workers auto-bridge via `host.docker.internal:8000/v1`. |
| `c15.local_ai_strip_thinking` | `bool` | `true` | flag | `[false, true]` | Deterministically strips `<think>…</think>` blocks and extracts `reasoning_content` for hybrid-thinking `Qwen3.5`/`3.6` models before JSON Schema parsing. |
| `c15.local_ai_strict_json_schema` | `bool` | `true` | flag | `[false, true]` | Passes OpenAI `response_format` JSON Schema for C04 `StrategyIr`, C08 `PostMortemFactsJson`, and C10 circular drafts. |
| `c15.page_size_bytes` | `usize` | `16_384` | bytes (`16 KiB`) | `[4_096..65_536]` | Verified against OS `sysconf(_SC_PAGESIZE)` at startup; mismatched override rejected |
| `c15.thermal_duty_cycle_pct` | `u8` | `auto` (`70`/`90`/`100`) | percent | `[25..100]` | Continuous `host_probe` default: `70%` battery-powered fanless laptop (M2 Air), `90%` active-cooled laptop (M4 Pro), `100%` desktop/cloud VM (M5 Max, Linux cloud). |
| `c15.ac_only_lane3_on_battery` | `bool` | `auto` | flag | `[false, true]` | Enabled automatically when `is_battery_powered && is_fanless_laptop`; pauses/defers Lane 3 on battery until AC power returns. |

---

## 3. Out of Scope

- **NVIDIA CUDA or ROCm GPU Backends:** Out of scope (TrueFill targets Apple Silicon Metal + portable CPU SIMD exclusively).
- **Docker-Inside-macOS GPU Passthrough:** Rejected (architecturally unsupported by macOS Docker Desktop Linux VMs).
- **Apple Neural Engine (ANE) CoreML Graph Compilers:** Deferred (pure-Rust Metal via `objc2-metal` + `candle-core`/`candle-nn` covers all ML/RL workloads without proprietary CoreML `.mlmodel` toolchains).
- **Trading Strategy Rules, Risk Margin Math, or Accounting Logic:** Owned by C03, C04, C05, C06, C08, and C09; C15 accelerates pure math kernels only.

---

## 4. Assumptions

### 4.1 Explicit Verified Preconditions & Runtime Checks
| ID | Precondition | Exact Runtime / Startup Verification Check | Failure Action |
|---|---|---|---|
| `PRE-C15-01` | Local workstation runs macOS `>= 14.0` (Sonoma+) on `aarch64-apple-darwin` when `MetalBackend` is selected. | Startup queries `MTLCreateSystemDefaultDevice()` and `sysctl hw.pagesize == 16384`. | If absent and `backend_mode == Auto`, downgrade cleanly to `CpuSimdBackend` + log warning. |
| `PRE-C15-02` | Pre-compiled `.metallib` / MSL shader bundle passes parity self-test before any research or pricing job executes. | `ComputeBackend::self_test()` executes reference Black-76 (`1024` contracts), indicators, and Philox bootstrap against `CpuSimdBackend`. | On any tolerance violation, disable `MetalBackend`, activate `CpuSimdBackend`, emit C12 P1 alert (`METAL_PARITY_FAIL`). |
| `PRE-C15-03` | Live `trading-engine` and `market-ingestor` binaries connect to Docker Compose infra over local loopback (`127.0.0.1`). | Startup validates Postgres, Valkey, and NATS RTT `< 2.0 ms` over `127.0.0.1`. | Fail readiness probe until infra loopback is healthy. |
| `PRE-C15-04` | Financial accounting integers (`Price(i64)`, `Paise(i64)`) are never passed into `f32` Metal kernels for final live or gauntlet accounting. | `ComputeBackend` trait accepts only `f32`/`f64` feature/pricing slices and forbids `Paise` in Metal shader structs at compile time. | Compile error (`rustc` type safety). |
| `PRE-C15-05` | Native macOS release builds enable Apple Silicon SIMD instructions (`-C target-cpu=native`: `neon`, `fp16`, `dotprod`, `lse`). | `build.rs` exports `TF_NATIVE_SIMD_ENABLED=true/false`; startup emits `tf_c15_native_simd_active` Prometheus gauge. | Startup banner warns operator clearly if running unoptimized portable build on Apple Silicon. |

---

## 5. Omissions & Planned Deferrals

### 5.1 Zero v1 Spec Omissions Confirmation
All v1 functional and non-functional requirements (`FR-C15-01` through `FR-C15-08`, `NFR-C15-*`) are **100% specified in v1**, including the full 6-method `ComputeBackend` Rust trait, exact CPU-vs-Metal crossover thresholds, the **2-second startup CPU-vs-Metal crossover auto-tuner (`autotune.rs`, promoted INTO v1)**, the **multi-shard P-core scaling harness (`benches/pcore_multi_shard.rs`, promoted INTO v1)**, `16_384`-byte page-aligned `MTLResourceStorageModeShared` Arrow allocation, `128`-byte aligned SPSC ring buffer, `pthread_set_qos_class_self_np` QoS pinning, `Accelerate.framework` `cblas_dsyrk`/`cblas_dgemm` AMX bridge, macOS memory-pressure callback, and the complete parity tolerance table.

### 5.2 Permanent Architectural Exclusions & v1 Scope Completion (Zero Deferrals)
- **Proprietary CoreML `.mlmodel` Toolchains & External CUDA/ROCm Backends:** Permanently excluded (pure-Rust Metal via `objc2-metal` + `candle-core`/`candle-nn` + portable `CpuSimdBackend` cover all workloads with zero `burn-tch`/`burn-flex`/`ort`/`pyo3` dependencies).
- **2-Second Startup Crossover Auto-Tuner & Multi-Shard P-Core Scaling Harness (Included in v1):** Both `autotune.rs` (bounded `<= 2_000 ms` binary search cached `7d` in Valkey `tf:c15:autotune:{chip_id}`) and the **multi-shard P-core scaling harness** (measuring p50/p99/p99.9 SPSC & C09 dispatch scaling across `1..P_cores` pinned `QOS_CLASS_USER_INTERACTIVE` shards with zero E-core bleed) ship directly inside **v1**.
- **Pluggable Backend Trait (`BackendCapabilities.node_id`):** Already built cleanly in v1 so future hardware backends require zero caller changes.

---

## 6. Architecture, Contracts & `rust-app-scaffold` Mapping

### 6.1 Exact Rust Crates & Module Layout
```text
crates/tf-compute/                    # 100% SAFE (#![forbid(unsafe_code)], [lints] workspace = true)
├── Cargo.toml                        # deps: tf-core, rtrb 0.3.1, ndarray 0.17, faer 0.21.6, candle-core 0.11.1, candle-nn 0.11.1, rayon; macOS-only: tf-sys-apple
└── src/
    ├── lib.rs                        # ComputeBackend trait + runtime backend factory + canonical re-exports
    ├── config.rs                     # C15Config + strict [min..max] validator
    ├── backend.rs                    # Adaptive CPU-vs-Metal crossover router & Stage-B verification hooks
    ├── metal.rs                      # Safe tiled MetalBackend wrapping tf_sys_apple::metal (cfg macOS ARM64)
    ├── amx.rs                        # Safe AMX f64 wrapper (tf_sys_apple::amx_blas on macOS; faer 0.21.6 on Linux/fallback)
    ├── cpu_simd.rs                   # Portable NEON/AVX2 + faer 0.21.6 + rayon reference implementation (Linux CI + small batches)
    ├── spsc.rs                       # Safe #[repr(C, align(128))] SpscRing128 wrapping rtrb 0.3.1 (0 workspace unsafe!)
    ├── qos.rs                        # Safe pin_current_thread_qos delegating to tf_sys_apple::qos (macOS) / nice (Linux)
    ├── memory_pressure.rs            # Safe AtomicU8 watcher + tile-budget throttle + tf.compute.telemetry emitter
    ├── autotune.rs                   # 2-second startup CPU-vs-Metal crossover micro-benchmark
    └── parity.rs                     # Automated startup & CI parity verifier against tolerance table

crates/tf-sys-apple/                  # QUARANTINED FFI LEAF #1 (~550 LOC, #![deny(unsafe_op_in_unsafe_fn)], ARCH-02 allowlist)
├── Cargo.toml                        # macOS-only deps: objc2 0.6, objc2-metal 0.3.2, block2 0.6, accelerate-src 0.3.2, cblas-sys; safe stub on Linux CI
├── build.rs                          # Detects aarch64-apple-darwin, compiles MSL -> .metallib, links Accelerate.framework, exports TF_NATIVE_SIMD_ENABLED
├── shaders/
│   ├── black76_batch.metal           # Vectorized f32 Black-76 price + Delta/Gamma/Vega/Theta (+ Dekker double-float edge guard)
│   ├── feature_screen.metal          # SoA EMA, RSI, ATR, OBI, VWAP sweeps
│   └── philox_bootstrap.metal        # Deterministic Philox4x32-10 stationary block bootstrap
└── src/
    ├── lib.rs                        # Zero pub unsafe fn exports; 100% RAII safe API to crates/tf-compute
    ├── page_alloc.rs                 # posix_memalign(16_384) + free -> RAII PageAlignedBuffer (Send + Sync via Arc)
    ├── metal.rs                      # objc2-metal MTLDevice, newBufferWithBytesNoCopy, Arc-pinned addCompletedHandler
    ├── amx_blas.rs                   # Accelerate.framework cblas_dsyrk / cblas_dgemm bounds-checked FFI bridge
    ├── qos.rs                        # pthread_set_qos_class_self_np (0x21 / 0x19 / 0x11) FFI wrapper
    └── memory_pressure.rs            # GCD DISPATCH_SOURCE_TYPE_MEMORYPRESSURE callback -> lock-free AtomicU8
```

### 6.2 Exact Rust Structs, Enums & Traits
```rust
use rtrb::{Consumer, Producer, RingBuffer};

pub const APPLE_SILICON_PAGE_SIZE: usize = 16_384; // 16 KiB VM page size
pub const APPLE_SILICON_CACHE_LINE: usize = 128;   // 128-byte L1/L2 cache line

/// Cache-line isolated wrapper preventing false sharing on Apple Silicon 128-byte L1/L2 lines.
#[repr(C, align(128))]
pub struct CachePadded128<T>(pub T);

/// Safe (#![forbid(unsafe_code)]) lock-free SPSC channel aligned to Apple Silicon 128-byte cache lines.
/// Wraps audited pure-Rust `rtrb 0.3.1` with zero workspace `unsafe`, powering all 4 C09 SPSC rings:
/// inbound_events (65_536, carrying C01's 256B #[repr(C, align(128))] TickL5),
/// outbound_exec (4_096), outbound_persist (32_768 -> C08 WAL/Ledger & C12), and outbound_metrics (16_384).
#[repr(C, align(128))]
pub struct SpscProducer128<T>(CachePadded128<Producer<T>>);

#[repr(C, align(128))]
pub struct SpscConsumer128<T>(CachePadded128<Consumer<T>>);

#[repr(C, align(128))]
pub struct SpscRing128<T> {
    pub tx: SpscProducer128<T>,
    pub rx: SpscConsumer128<T>,
}

impl<T> SpscRing128<T> {
    pub fn bounded(capacity: usize) -> Self {
        let (tx, rx) = RingBuffer::<T>::new(capacity);
        Self { tx: SpscProducer128(CachePadded128(tx)), rx: SpscConsumer128(CachePadded128(rx)) }
    }

    pub fn split(self) -> (SpscProducer128<T>, SpscConsumer128<T>) {
        (self.tx, self.rx)
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ComputeTelemetryEvent {
    pub service_name: String,          // "research-worker" | "ml-service" | "trading-engine"
    pub chip_id: String,
    pub event_kind: String,            // "MEMORY_PRESSURE_CHANGED" | "METAL_FALLBACK" | "PARITY_FLIP" | "THERMAL_THROTTLE"
    pub pressure_level: MemoryPressureLevel,
    pub gpu_mem_bytes: u64,
    pub max_gpu_budget_bytes: u64,
    pub ts_ns: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ThreadQosRole {
    /// C09 Live Kernel, C01 WS Aggregator, C19 Watchdog -> QOS_CLASS_USER_INTERACTIVE (P-Cores)
    LiveHotPath = 1,
    /// C11 Lane 1-2 Event Worker -> QOS_CLASS_USER_INITIATED
    InteractiveBackground = 2,
    /// C11 Lane 3 Research, C13 Compaction, C08 Post-Exit, C17 AutoFactory -> QOS_CLASS_UTILITY (E-Cores)
    BatchResearch = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MemoryPressureLevel { Normal = 0, Warn = 1, Critical = 2 }

#[derive(Debug, Clone)]
pub struct BackendCapabilities {
    pub backend_name: String,       // "MetalBackend(Apple M3 Max)" | "CpuSimdBackend(x86_64)"
    pub chip_id: String,
    pub total_unified_mem_bytes: u64,
    pub max_gpu_budget_bytes: u64,
    pub p_core_count: u16,
    pub e_core_count: u16,
    pub page_size_bytes: usize,     // 16_384 on Apple Silicon
    pub native_simd_enabled: bool,
    pub amx_accelerate_available: bool,
    pub metal_active: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ComputeStats {
    pub dispatched_to_metal: bool,
    pub zero_copy_mapped: bool,
    pub tiles_executed: u32,
    pub elapsed_us: u64,
}

pub trait ComputeBackend: Send + Sync {
    fn capabilities(&self) -> &BackendCapabilities;
    fn self_test(&self) -> Result<ParityReport, ComputeError>;

    fn price_black76_batch(
        &self,
        inputs: &Black76BatchInput,
        out: &mut Black76BatchOutput,
    ) -> Result<ComputeStats, ComputeError>;

    fn screen_features_batch(
        &self,
        bars: &ArrowSoaView,
        specs: &[FeatureSpec],
        out: &mut FeatureMatrixMut,
    ) -> Result<ComputeStats, ComputeError>;

    fn monte_carlo_bootstrap(
        &self,
        returns_bps: &[f32],
        cfg: &BootstrapConfig,
        seed: u64,
    ) -> Result<BootstrapResult, ComputeError>;

    /// Exact f64 covariance via Apple Accelerate.framework cblas_dsyrk / cblas_dgemm (AMX) or pure-Rust faer 0.21.6 BLAS.
    fn matmul_cov_amx(
        &self,
        matrix_x_centered: &[f64],
        rows: usize,
        cols: usize,
        out_cov_upper: &mut [f64],
    ) -> Result<ComputeStats, ComputeError>;

    fn train_step_metal(
        &self,
        batch: &TensorBatchView,
        weights: &mut ModelWeightsHandle,
        opt: &OptimizerConfig,
    ) -> Result<TrainStepMetrics, ComputeError>;

    fn infer_batch(
        &self,
        model: &ModelWeightsHandle,
        features: &FeatureMatrixView,
        out_preds: &mut [f32],
    ) -> Result<ComputeStats, ComputeError>;
}

/// 100% safe QoS pinning wrapper in `crates/tf-compute` (#![forbid(unsafe_code)]).
/// Delegates macOS `pthread_set_qos_class_self_np` FFI strictly to quarantined `crates/tf-sys-apple`.
pub fn pin_current_thread_qos(role: ThreadQosRole) -> Result<(), ComputeError> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        return tf_sys_apple::qos::pin_current_thread_qos(role as u8)
            .map_err(ComputeError::QosPinFailed);
    }
    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    {
        let _ = role;
        Ok(())
    }
}
```

### 6.3 Exact PostgreSQL 17 DDL, Valkey, NATS & Memory Contracts
C15 is a pure in-process compute library with zero transactional business tables; it persists operational calibration telemetry in Valkey and NATS, and logs hardware parity/fallback audit events in `app-audit`:
- **PostgreSQL 17 Audit Table (via `app-audit`):**
  ```sql
  CREATE TABLE compute_parity_runs (
      run_id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
      recorded_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
      service_name            TEXT NOT NULL,
      chip_id                 TEXT NOT NULL,
      backend_active          TEXT NOT NULL CHECK (backend_active IN ('METAL','CPU_SIMD')),
      black76_max_rel_err     DOUBLE PRECISION NOT NULL,
      indicator_max_rel_err   DOUBLE PRECISION NOT NULL,
      bootstrap_ks_pvalue     DOUBLE PRECISION NOT NULL,
      amx_cov_max_abs_err     DOUBLE PRECISION NOT NULL,
      infer_max_abs_err       DOUBLE PRECISION NOT NULL,
      passed                  BOOLEAN NOT NULL
  );
  ```
- **Valkey 8 Keyspace:**
  - `tf:c15:autotune:{chip_id}` -> JSON `{black76_min_batch, screen_min_batch, bootstrap_min_paths, infer_min_batch, calibrated_at_ns}` (TTL `604_800s` = `7 days`).
  - `tf:c15:pressure:{service_name}` -> String `NORMAL | WARN | CRITICAL` (TTL `60s`, refreshed by memory-pressure watcher).
- **NATS JetStream Subjects:**
  - `tf.compute.telemetry` — Emits `ComputeTelemetryEvent` (`MEMORY_PRESSURE_CHANGED`, `METAL_FALLBACK`, `PARITY_FLIP`, `THERMAL_THROTTLE`); consumed directly by [C11](C11_resumable_job_workflow_engine.md) Lane 3 supervisor and [C17](C17_autonomous_alpha_loop.md) Stage 3 runner to pause Lane 3 GPU sweeps immediately on `MEMORYPRESSURE_CRITICAL`.
  - `tf.alerts.emit.p1` — Fires redacted [C12](C12_notification_alerting_engine.md) `AlertEnvelope`s on `C15_METAL_DEVICE_RESET`, `C15_THERMAL_CRITICAL_THROTTLE`, `C15_UNIFIED_MEM_CRITICAL`, and `METAL_PARITY_FAIL`.
- **Zero-Copy Arrow Buffer Alignment Contract (C13 <-> C15):**
  - Every `PageAlignedBuffer` allocated by `PageAlignedAllocator` inside [C13](C13_medallion_data_pipeline.md) DataFusion/Arrow Parquet reads satisfies `(ptr as usize) % 16_384 == 0` and `capacity_bytes % 16_384 == 0`, backed by `MTLResourceStorageModeShared` with a release callback holding an `Arc` reference to the underlying Arrow buffer until the Metal command buffer completion handler fires.

### 6.4 Exact Internal & OpenAPI 3.1 Interfaces
| Endpoint / Internal Interface | Method | Request / Parameters | Response Payload | Auth / SLO |
|---|---|---|---|---|
| `/api/v1/system/compute/status` | `GET` | — | `BackendCapabilities`, active crossover thresholds, live VRAM used vs `max_gpu_mem_pct`, current `MemoryPressureLevel`, last parity report | Operator JWT; `< 15 ms` |
| `/api/v1/system/compute/self-test` | `POST` | `{re_autotune: bool}` | Fresh `ParityReport` across all 5 kernel tolerances + updated Valkey auto-tune entry | Operator JWT; `< 2.5 s` |
| Prometheus `/metrics` | `GET` | — | `tf_c15_gpu_mem_bytes`, `tf_c15_unaligned_copy_total`, `tf_c15_metal_dispatch_total`, `tf_c15_parity_flip_total`, `tf_c15_native_simd_active`, `tf_c15_memory_pressure_level` | Internal scrape |

### 6.5 Cross-Cluster Integration & Handshake Matrix
| Peer Component | Direction | Exact Handshake Contract (Struct / NATS / Valkey / Memory) | Invariants & Failure-Propagation Behavior |
|---|---|---|---|
| [C01 Market Data](C01_broker_gateway_market_data.md) | Bidirectional | Shares 256-byte `#[repr(C, align(128))] TickL5` across `SpscRing128` (`QOS_CLASS_USER_INTERACTIVE` P-core); accelerates batched Black-76 option pricing & Greeks (`price_black76_batch`) | Compile-time `size_of::<TickL5>() == 256 && align_of::<TickL5>() == 128`; Metal failure falls back cleanly to `CpuSimdBackend` within `50 ms`. |
| [C09 Kernel](C09_unified_deterministic_kernel.md) & [C19 Watchdog](C19_failsafe_kill_switch.md) | C15 -> Downstream | Provides `SpscRing128` for all 4 C09 rings (`inbound_events: 65_536`, `outbound_exec: 4_096`, `outbound_persist: 32_768`, `outbound_metrics: 16_384`) and `pin_current_thread_qos(LiveHotPath)` (`0x21` P-core); enforces CPU-only `i64`/`f64` accounting | Live kernel never calls Metal GPU (`0` f32 accounting) and maintains `< 1.0 µs` p99.9 SPSC ring handoff isolated from E-core background work. |
| [C13 Lakehouse](C13_medallion_data_pipeline.md) | Upstream -> C15 | Registers `16_384`-byte `PageAlignedAllocator` into C13 DataFusion/Arrow `MemoryPool` for `silver/ticks_l5`, `silver/bars`, `gold/option_chains`, `gold/features`, and `gold/rl_trajectories` reads | `>= 99.5%` zero-copy `MTLResourceStorageModeShared` mapping; unaligned external buffers stage safely without UB and increment `tf_c15_unaligned_copy_total`. |
| [C11 Jobs](C11_resumable_job_workflow_engine.md) & [C17 AutoFactory](C17_autonomous_alpha_loop.md) | Bidirectional | Pins C11 Lanes 1–2 (`0x19` `UserInitiated`) and Lane 3 / C17 (`0x11` `QOS_CLASS_UTILITY` E-core); publishes `ComputeTelemetryEvent` on `tf.compute.telemetry` and `tf:c15:pressure:{service_name}` | On `MEMORYPRESSURE_CRITICAL`, C15 drains GPU buffers, C11 issues `PAUSE_LANE` on `tf.jobs.control.3`, and C17 checkpoints Stage 3 immediately; at `08:40`/`08:45 IST` Unified Memory is freed cleanly. |
| [C02 OMS](C02_oms_l5_simulator.md), [C04 Discovery](C04_automated_strategy_discovery.md), [C05 ML](C05_strategy_ml_runtime_management.md), [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | C15 -> Downstream | Executes `screen_features_batch`, `monte_carlo_bootstrap` (Philox4x32-10), `train_step_metal`, and `infer_batch` using Valkey `tf:c15:autotune:{chip_id}` crossover thresholds | Stage A `f32` Metal screening survivors MUST pass Stage B exact `i64`/`f64` CPU verification in C09/C04; any parity flip rejects candidate (`tf_c15_parity_flip_total`). |
| [C06 Regime](C06_market_regime_engine.md) | C15 -> Downstream | Dispatches `matmul_cov_amx` (`cblas_dsyrk` / `cblas_dgemm` via `Accelerate.framework` AMX in full `f64`, max abs error `<= 1e-12`) for portfolio covariance and HMM projections | Mirrors upper triangle to lower triangle and clamps diagonal variance `>= 1e-12` (`EC-C15-14`) to guarantee positive-definite regime solvers. |
| [C12 Alerts](C12_notification_alerting_engine.md) | C15 -> Downstream | Emits `tf.alerts.emit.p1` (`C15_UNIFIED_MEM_CRITICAL`, `C15_THERMAL_CRITICAL_THROTTLE`, `C15_METAL_DEVICE_RESET`, `METAL_PARITY_FAIL`) and writes `compute_parity_runs` audit rows | Zero silent GPU degradation; operator is paged immediately while `CpuSimdBackend` keeps research and live pipelines running. |

### 6.6 Technical Implementation Plan, Code Structure & Scaffold v1.2.3 Integration

- **Deep Sub-Spec & Phase Beads:** FFI safety proofs, Dekker-Knuth double-float edge guards, `16_384 B` `Arc`-pinned `MTLBuffer` lifetimes, and 5-kernel parity tables live in [SUB-C15-C20](subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md). Tracked by [P3 — C15 Compute & C14 Registry (`tf-p3-f1..f2`)](../implementation_plan/phase3/P3_f1_f2_c15_apple_silicon.md) and the [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md).

#### `deny.toml`-Verified OSS Crate Stack & Explicit Exclusion of `burn-tch` / `burn-flex`
Aligned verbatim with [Pillar 4 — Rust Ecosystem & Feasibility](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) and `rust-app-scaffold v1.2.3`'s `Cargo.toml` (`edition = "2024"`, `resolver = "3"`, `rust-version = "1.95"`, toolchain `1.100.1`):
- **Explicitly Banned in `deny.toml` (`[bans.deny]`):** **`burn-tch`** (pulls security-flagged legacy `zip 0.6.6` conflicting with `zip 9.10.1` plus fragile `libtorch` C++ linking on macOS ARM64) and **`burn-flex` / `gemm-f16`** (breaks ARM64 inline-assembly compilation on Apple Silicon as verified in `rust-app-scaffold/Cargo.toml`), plus `ort`, `openssl-sys`, and `pyo3`.
- **Selected Free OSS Compute Stack (`100% deny.toml` compliant):**
  - **Metal Tensors & Offline RL / ML (`train_step_metal`, `infer_batch`):** **`candle-core 0.11.1`** + **`candle-nn 0.11.1`** (`MIT OR Apache-2.0`, `metal` feature gated to `aarch64-apple-darwin`, pure CPU on Linux CI).
  - **Custom Metal Shaders (`price_black76_batch`, `screen_features_batch`, `monte_carlo_bootstrap`):** **`objc2-metal 0.3.2`** (`objc2 0.6`, `block2 0.6`, `MIT`) exclusively inside quarantined `crates/tf-sys-apple` compiling `.metal` shaders in `build.rs`.
  - **CPU N-D Arrays & Portable Linear Algebra:** Scaffold-pinned **`ndarray 0.17`** (`MIT OR Apache-2.0`) paired with **`Accelerate.framework`** (`accelerate-src 0.3.2` + `cblas-sys` AMX inside `crates/tf-sys-apple` on macOS) and **`faer 0.21.6`** (`MIT`, `100%` pure-Rust SIMD BLAS for Linux CI and fallback).
  - **Lock-Free SPSC Concurrency (Zero Workspace `unsafe`):** **`rtrb 0.3.1`** (`MIT OR Apache-2.0`) wrapped inside `crates/tf-compute::spsc` with `#[repr(C, align(128))]` padding (`0` `unsafe` lines in our workspace).
  - **Parallelism & Benchmarks:** `rayon`, `criterion 0.8`, `thiserror 2.0`, `app-telemetry`, `app-audit`.

#### Audited Two-Crate `unsafe` Quarantine & `rust-app-scaffold` Hybrid Wiring
- **Strict `crates/tf-sys-apple` Quarantine (`~550` LOC Total):** `crates/tf-compute` inherits `[lints] workspace = true` (`unsafe_code = "forbid"`). Only `crates/tf-sys-apple` (and `crates/tf-shm` for C19) appears on `crates/arch-tests` **`ARCH-02`**'s allowlist, strictly enforcing `#![deny(unsafe_op_in_unsafe_fn)]`, `#![deny(clippy::undocumented_unsafe_blocks)]`, zero `pub unsafe fn` exports, and explicit `// SAFETY:` proofs over all four foreign surfaces: `posix_memalign(16_384)` (`~90` LOC), `objc2-metal` (`~260` LOC), `Accelerate.framework` (`~110` LOC), and `pthread_set_qos_class_self_np` + GCD `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE` (`~90` LOC). **`ARCH-11`** verifies `Price`/`Paise` never enter Metal shader inputs and `tf-kernel` holds zero direct Cargo dependency on `tf-sys-apple`.
- **Hybrid Native Overlay & `launchd` Integration ([Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md)):**
  - `make native-build` compiles all 5 native `aarch64-apple-darwin` daemons (`tf-watchdog`, `tf-market-ingestor`, `tf-trading-engine`, `tf-research-worker`, `tf-ml-service`) plus `tf-cli` with `RUSTFLAGS="-C target-cpu=native"`.
  - `make native-up` boots Docker infra via `docker compose -f compose.yaml -f compose.native.yaml up -d` (loopback-only `127.0.0.1` ports; disabling Linux `truefill-ml-service` under `--profile linux-ml-only`) and bootstraps `com.truefill.{watchdog,market-ingestor,trading-engine,research-worker,ml-service}` in `~/Library/LaunchAgents/`.
  - `app-migrations` registers `compute_parity_runs` inside **`m0017_tf_c14_registry_and_c15_compute.rs`**.

#### Ordered Implementation Steps (Phase 0 Spike -> Phase 3 Full Release)
1. **Phase 0 Spike (Spike 2):** Scaffold `crates/tf-sys-apple` + `crates/tf-compute` stubs, pass `ARCH-02`/`ARCH-11` + `cargo deny check` on macOS ARM64 & Linux Docker, and verify `16_384`-byte `PageAlignedBuffer` + Metal Black-76 `>= 100M/s` & `<= 1e-5` parity.
2. Implement `tf_compute::spsc` (`SpscRing128` via `rtrb 0.3.1` with `const` `align_of == 128` assertions) and `tf_compute::qos` (`0x21` / `0x19` / `0x11` pinning).
3. Implement `tf_compute::amx` (`Accelerate` `cblas_dsyrk`/`cblas_dgemm` + `faer 0.21.6` portable fallback with `<= 1e-12` parity) and `tf_compute::cpu_simd` (NEON/AVX2 + Philox4x32-10 reference).
4. Implement `tf_compute::metal` (MSL Black-76 with Dekker double-float `|d1| > 6.0` edge guard, feature sweep, Philox4x32-10 bootstrap, `candle-core`/`candle-nn` Metal `train_step_metal`/`infer_batch`, `256 MiB` tiling, `Arc`-pinned completion handlers).
5. Implement `memory_pressure.rs`, `autotune.rs` (`tf:c15:autotune:{chip_id}`), `parity.rs` (`compute_parity_runs`), and `/api/v1/system/compute/*` in `tf-api-gateway`.

---

## 7. Detailed Flows & Component Lifecycle

### 7.1 Hybrid Backend Dispatch, Zero-Copy Memory & Two-Stage Verification Flow
```mermaid
flowchart TB
  CALL["Callers: C01 Black-76 | C02 Sweep |\nC04 Discovery | C05 ML | C06 Regime"] --> DISP{"Batch >= Crossover\nAND Metal Healthy?"}
  DISP -->|"Small Batch / Linux /\nCRITICAL Pressure"| CPU["CpuSimdBackend\n(NEON / AVX2 Auto-Vectorized)"]
  DISP -->|"Large Batch (macOS ARM64)"| ALIGN{"16_384B Page-Aligned\nArrow Buffer?"}
  ALIGN -->|"Yes (>=99.5%)"| ZC["Zero-Copy MTLBuffer\n(MTLResourceStorageModeShared)"]
  ALIGN -->|"No"| STG["Pooled 16KiB Staging Copy\n(+tf_c15_unaligned_copy_total)"]
  ZC --> TILE["Tiled Metal Dispatch\n(VRAM <= max_gpu_mem_pct 50%)"]
  STG --> TILE
  CALL -->|"C06 Covariance / HMM"| AMX["Accelerate.framework\n(cblas_dsyrk / cblas_dgemm on AMX f64)"]
  TILE -->|"f32 Screening Survivors"| VER["Mandatory CPU i64/f64 Final Verification\n(C09 Kernel Exact Arithmetic)"]
  CPU --> VER
  AMX --> VER
  VER -->|"Parity Flip Detected"| REJ["Reject Candidate\n(+tf_c15_parity_flip_total)"]
  VER -->|"Exact Match"| OK["Pass to C04 Gauntlet / C09 Live"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef mac fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef cpu fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class CALL in
  class DISP,ALIGN,VER gate
  class ZC,STG,TILE,AMX mac
  class CPU cpu
  class REJ err
  class OK ok
```

### 7.2 Apple Silicon P-Core vs E-Core QoS & 128-Byte Cache-Line Isolation
```mermaid
flowchart LR
  subgraph PCORE["Performance Cores (QOS_CLASS_USER_INTERACTIVE = 0x21)"]
    T1["C01 Multi-Broker WS Aggregator\n(256B TickL5 align 128)"] -->|"inbound_events SpscRing128\n(65536 slots, <1us)"| T2["C09 Live Kernel\n(i64 Fixed-Point + 4 SPSC Rings)"]
    T2 -->|"outbound_persist (32768)"| T3["C08 Async WAL & C12 Emitter"]
    T2 -->|"outbound_exec (4096)"| T5["C01 Broker Order Router"]
    T4["C19 Dead-Man Watchdog"]
  end
  subgraph ECORE["Efficiency Cores (QOS_CLASS_UTILITY = 0x11)"]
    E1["C11 Lane 3 Compaction"]
    E2["C08 Post-Exit Batch"]
    E3["C17 Overnight AutoFactory"]
  end
  subgraph UM["Unified Memory (16_384B Pages, Soft Cap <= 50% RAM)"]
    G1["Metal GPU Shaders\n(Black-76 | Screening | Philox MC | ML/RL)"]
    A1["Apple AMX Coprocessor\n(Accelerate cblas_dsyrk / dgemm)"]
  end

  E3 -. "newBufferWithBytesNoCopy" .-> G1
  E3 -. "f64 Covariance" .-> A1
  T2 -. "Zero Preemption Guarantee" .-> E3

  classDef p fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef e fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef u fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87

  class T1,T2,T3,T4,T5 p
  class E1,E2,E3 e
  class G1,A1 u
```

### 7.3 Backend Lifecycle & Memory-Pressure State Machine
```mermaid
stateDiagram-v2
  [*] --> PROBING : Service startup
  PROBING --> CPU_ONLY : Linux / No Metal / ForceCpu
  PROBING --> SELF_TESTING : Metal device detected
  SELF_TESTING --> DEGRADED_CPU : Shader compile fail or parity breach (+C12 P1)
  SELF_TESTING --> AUTOTUNING : Parity passed & autotune cache stale
  SELF_TESTING --> METAL_ACTIVE : Parity passed & Valkey autotune hit
  AUTOTUNING --> METAL_ACTIVE : 2s calibration finished & cached
  METAL_ACTIVE --> METAL_THROTTLED_WARN : macOS MEMORYPRESSURE_WARN (tile = 50%)
  METAL_THROTTLED_WARN --> METAL_ACTIVE : Pressure returns NORMAL for 30s
  METAL_THROTTLED_WARN --> DEGRADED_CPU : macOS MEMORYPRESSURE_CRITICAL (+C12 P1)
  METAL_ACTIVE --> DEGRADED_CPU : GPU hang/timeout or CRITICAL pressure
  DEGRADED_CPU --> SELF_TESTING : Operator re-enable / pressure cleared

  classDef init fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef tune fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef warn fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef deg fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef cpu fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class PROBING,SELF_TESTING init
  class AUTOTUNING tune
  class METAL_ACTIVE ok
  class METAL_THROTTLED_WARN warn
  class DEGRADED_CPU deg
  class CPU_ONLY cpu
```

### 7.4 State Transition & Guard Table
| From State | To State | Trigger | Guard Condition | Side Effects |
|---|---|---|---|---|
| `[*]` | `PROBING` | Binary boot | `C15Config` passes strict `[min..max]` bounds | Detect OS/arch, `hw.pagesize`, P/E cores, RAM |
| `PROBING` | `SELF_TESTING` | Metal found | `backend_mode != ForceCpu` AND `MTLDevice` initialized | Compile/load `.metallib`, verify `page_size == 16_384` |
| `SELF_TESTING` | `DEGRADED_CPU` | Self-test error | Any tolerance breach in Parity Table OR shader compile error | Log `compute_parity_runs(passed=false)`, emit C12 P1, activate `CpuSimdBackend` |
| `SELF_TESTING` | `AUTOTUNING` | Self-test OK | `startup_autotune_enabled == true` AND Valkey `tf:c15:autotune:{chip_id}` miss | Run bounded `<= 2_000 ms` crossover sweep, cache result in `tf:c15:autotune:{chip_id}` for 7d |
| `METAL_ACTIVE` | `METAL_THROTTLED_WARN` | GCD callback | `DISPATCH_MEMORYPRESSURE_WARN` fired | Halve `tile_chunk_bytes`, purge idle `MTLBuffer` pool, publish `tf.compute.telemetry` |
| `METAL_THROTTLED_WARN` | `DEGRADED_CPU` | GCD callback | `DISPATCH_MEMORYPRESSURE_CRITICAL` fired | Drain in-flight GPU buffers, publish `MEMORYPRESSURE_CRITICAL` on `tf.compute.telemetry` (triggering C11/C17 immediate Lane 3 pause), switch to bounded CPU streaming, C12 P1 alert |
| `METAL_THROTTLED_WARN` | `METAL_ACTIVE` | Recovery timer | `MEMORYPRESSURE_NORMAL` sustained continuously for `30s` | Restore `100%` `tile_chunk_bytes` smoothly |

---

## 8. Comprehensive Edge Cases & Failure Modes

### 8.1 Exhaustive Failure Mode & Recovery Matrix
| ID | Edge Case / Failure Mode | Exact Detection Signal | Deterministic Handling & Mitigation | Recovery Procedure & Owner |
|---|---|---|---|---|
| `EC-C15-01` | **Small option batch (`< 2_048`) runs slower on Metal than CPU** | Dispatch size `< black76_min_batch` | Automatically route to `CpuSimdBackend` (NEON) avoiding ~60 µs Metal command-buffer overhead. | Automatic; tuned per chip by startup calibration (`tf-compute`). |
| `EC-C15-02` | **Incoming Arrow buffer is only 64-byte aligned, not `16_384`-byte page-aligned** | `(ptr as usize) % 16_384 != 0 \|\| len % 16_384 != 0` | Copy safely into pooled `16_384`-byte aligned staging buffer (never pass unaligned pointer to `newBufferWithBytesNoCopy`), increment `tf_c15_unaligned_copy_total`. | Investigate upstream Arrow allocator to restore zero-copy (`C13` / `C15`). |
| `EC-C15-03` | **`f32` Metal screening winner flips rank/pass when re-checked in `i64`/`f64` CPU** | Stage B CPU verification disagrees with Stage A Metal verdict | Reject candidate cleanly, record `tf_c15_parity_flip_total += 1`, log exact input seed and feature delta; never let `f32` noise pass C04 gauntlet. | Automatic safety gate (`C04` / `C15`). |
| `EC-C15-04` | **Massive multi-year sweep exceeds `max_gpu_mem_pct` (`50%` of Unified Memory)** | Tile planner calculates `required_bytes > max_gpu_budget_bytes` | Slice Arrow table into bounded `tile_chunk_bytes` (`256 MiB`) chunks, executing sequentially and releasing each tile before mapping next. | Zero OOM risk to macOS desktop, Postgres, or live trading (`tf-compute`). |
| `EC-C15-05` | **macOS fires `MEMORYPRESSURE_CRITICAL` during overnight Metal job** | GCD `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE` callback | Immediately drain in-flight GPU buffers, publish `MEMORYPRESSURE_CRITICAL` on `tf.compute.telemetry` (triggering C11/C17 immediate Lane 3 pause), transition to `DEGRADED_CPU`, and fire C12 P1 alert (`C15_UNIFIED_MEM_CRITICAL`). | Live `trading-engine` P-core untouched; resumes Metal once pressure returns `NORMAL` (`C11` / `C15` / `C17`). |
| `EC-C15-06` | **macOS OS upgrade breaks `.metallib` shader compilation** | Startup `MTLLibrary` load or `self_test()` error | Downgrade directly to `CpuSimdBackend` within `50 ms`, log exact Metal compiler diagnostic, and emit C12 P1 alert (`METAL_SHADER_COMPILE_FAIL`). | Research continues safely on CPU until shader patched (`engineer`). |
| `EC-C15-07` | **Metal GPU command buffer hangs (`> 10s` per tile) due to driver bug** | Command buffer completion watchdog timer (`10_000 ms`) | Cancel/abandon GPU batch, mark `MetalBackend` unhealthy (`DEGRADED_CPU`), replay failed tile cleanly on `CpuSimdBackend`, emit C12 P1 alert. | Zero stuck overnight C17 campaign (`research-worker`). |
| `EC-C15-08` | **False sharing degrades live SPSC ring latency on M-series 128B cache lines** | Criterion p99.9 regression test `> 1.0 µs` or `align_of::<SpscRing128<_>>() != 128` | Compile-time `const_assert!(align_of::<CachePadded128<AtomicUsize>>() == 128)` and `align_of::<TickL5>() == 128`. | Build-time guarantee (`tf-compute` / `tf-core`). |
| `EC-C15-09` | **Native macOS binary accidentally built without `-C target-cpu=native`** | `build.rs` emits `TF_NATIVE_SIMD_ENABLED=false` | Emit clear startup warning banner + set `tf_c15_native_simd_active = 0` Prometheus alert so operator rebuilds with `--profile release-apple-silicon`. | Operator runs `cargo build --profile release-apple-silicon`. |
| `EC-C15-10` | **Background C11 Lane 3 thread preempts live C09 kernel during morning overlap** | `pthread_set_qos_class_self_np` enforcement + C11/C17 preemption | Live threads pinned to `QOS_CLASS_USER_INTERACTIVE` (P-cores), Lane 3 pinned to `QOS_CLASS_UTILITY` (E-cores), C17 soft-stops at `08:40 IST`, and C11 enforces hard Lane 3 preemption at `08:45 IST` (`30 s` grace). | Double hardware + scheduler isolation (`C11` / `C15` / `C17`). |
| `EC-C15-11` | **8-hour summer overnight Metal sweep triggers Apple Silicon thermal throttling** | Moving-average throughput drops `> 25%` or `thermal_duty_cycle_pct < 100` | Apply configured inter-batch duty-cycle cooldown sleep (`[25..100]%`) and expose `tf_c15_throughput_ops_sec` telemetry to Grafana. | Hardware stays thermally stable across overnight runs (`research-worker`). |
| `EC-C15-12` | **Extreme Black-76 edge input (`T = 0` at expiry or `sigma = 0` or deep OTM `K = 10*F`) produces `NaN` in `f32` shader** | Shader intrinsic boundary guard (`T < 1e-7`, `sigma < 1e-5`) | Return exact intrinsic payoff `max(0, ±(F - K))`, zero Gamma/Vega/Theta, and step Delta (`0` or `±1`) matching CPU reference bit-for-bit without dividing by zero. | Zero `NaN` pollution in option chain screens (`tf-compute`). |
| `EC-C15-13` | **Arrow buffer dropped on CPU while Metal GPU command buffer is still reading it (Use-After-Free)** | Safety contract in `crates/tf-sys-apple/src/metal.rs` | `MTLBuffer` deallocator closure captures `Arc<PageAlignedBuffer>` and drops it **only** inside `addCompletedHandler` after GPU signals completion. | Memory-safe zero-copy lifetime guarantee (`tf-sys-apple` / `tf-compute`). |
| `EC-C15-14` | **Non-symmetric or non-positive-definite covariance matrix passed to C06 from `cblas_dsyrk`** | `cblas_dsyrk` writes upper triangle only; collinear assets yield tiny `-1e-15` eigenvalue | Mirror upper triangle deterministically into lower triangle and clamp diagonal variance `>= 1e-12` before returning to C06 HMM/portfolio solver. | Numerically stable regime math (`tf-compute`). |
| `EC-C15-15` | **Linux CI runner tries to compile macOS-only `objc2-metal` or `Accelerate.framework` FFI** | Conditional compilation `#[cfg(all(target_os = "macos", target_arch = "aarch64"))]` | Cargo target-specific `[target.'cfg(all(target_os = "macos", target_arch = "aarch64"))'.dependencies]` excludes macOS crates completely on Linux; `CpuSimdBackend` builds with zero warnings. | 100% green Linux Docker CI (`Cargo.toml`). |

### 8.2 Race Conditions, Continuity Checks & Performance/Integrity Bounds

#### Mapped System Race Conditions ([Concurrency & Continuity Pillar](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md))
| Race ID | Scenario Affecting C15 | Exact Concurrency & Integrity Defense | Verification Proof |
|---|---|---|---|
| **`RACE-14`** | Overnight `08:40`/`08:45 IST` Lane 3 preemption fires while Metal command buffers hold Unified Memory tiles | `metal.rs` drains active command buffers synchronously on cancellation token, drops `Arc<PageAlignedBuffer>` inside `addCompletedHandler`, and releases `100%` of GPU memory strictly before `08:45 IST` so live trading boots with zero VRAM contention. | `08:40`/`08:45 IST` preemption & GPU-drain drill |
| **`RACE-05` / `RACE-07`** | High-load E-core research threatens P-core live kill-latch reads (`< 10 ns`) or `tf-watchdog` `CLOCK_MONOTONIC` heartbeat (`<= 10 ms`) | Hardware QoS isolation (`QOS_CLASS_USER_INTERACTIVE = 0x21` P-cores vs `QOS_CLASS_UTILITY = 0x11` E-cores) plus `128`-byte cache-line isolation across `SpscRing128` (`rtrb`) and `/tf_kill_watchdog_v1` eliminates cross-core cache bouncing and priority inversion. | P-core isolation under max Lane 3 Metal load (`C09` p99.9 `< 25 µs`) |
| **`RACE-13`** | Remote `tf-ml-service` Metal GPU batch latency spikes past `5 ms` during live trading | Live `tf-trading-engine` invokes Metal inference only asynchronously with a `5_000 µs` deadline (`Timer::MlTimeout` recorded in `TFWL` WAL); single-tick `tf-ml` GBDT (`batch == 1`) stays strictly on CPU P-core (`< 250 µs`). | C09 ML timeout WAL determinism parity test |

#### Continuity Proofs & Performance / Data-Integrity Bounds ([Perf & Integrity Pillar](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md))
- **Memory-Pressure, Thermal & Driver-Hang Continuity:** GCD `MEMORYPRESSURE_WARN` halves `tile_chunk_bytes` (`256 MiB -> 128 MiB`) and flushes idle `MTLBuffer`s; `MEMORYPRESSURE_CRITICAL` drains GPU buffers, updates `tf:c15:pressure:{service}`, emits `tf.compute.telemetry` (triggering C11 `PAUSE_LANE` on `tf.jobs.control.3`), falls back to `DEGRADED_CPU` in `< 50 ms`, and fires C12 `P1`. A `10_000 ms` command-buffer hang watchdog or shader compile failure downgrades identically without crashing `tf-research-worker` or `tf-ml-service`.
- **Exact Workstation RAM, VRAM, Bandwidth & Parity Envelopes:**
- **Single-Host Unknown-Hardware Auto-Detection (`crates/tf-compute::host_probe` / `tf-cli host detect`):** TrueFill runs on **ONE machine at a time** (M2 Air, M4 Pro, M5 Max, or any future unknown Linux/macOS cloud VM) — zero hardcoded multi-Mac cluster assumptions. `host_probe` reads `os`, `arch`, `total_ram_gb`, `p_cores`/`e_cores`/`vcpus`, `usable_free_disk_gb`, `has_metal_gpu`, `is_battery_powered`, `is_fanless_laptop`, and `host_fingerprint_hash`, then computes continuous scaling envelopes written to `infra/.env.host-auto`:
  - **Docker Infra RAM:** `clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`; **Local AI Engine (`ADR-C15-05`):** decoupled from Docker Ollama via `LocalAiEngineMode` (`ExternalHostOpenAi` default for host **Splash** / **oMLX** on `:8000/v1`, `DockerOllama` optional legacy `--profile llm`, or `Disabled` pure Rust) with hardware-tiered shared MLX checkpoints (`>= 64 GB -> Qwen3.6-35B-A3B-6bit`, `36–63 GB -> Qwen3.6-35B-A3B-4bit`, `16–35 GB -> Qwen3.5-9B-Instruct-4bit`).
  - **Compute Backend:** `MetalBackend` + `Accelerate AMX` on macOS Apple Silicon (VRAM soft cap `35%/40%/50%`, tiles `64/128/256–512 MiB`); automatic **`CpuSimdBackend` + `faer 0.21.6`** on any unknown Linux cloud VM.
  - **Thermal / Battery:** `70%` duty + AC-only Lane 3 on battery-powered fanless laptops (`M2 Air`), `90%` on active-cooled laptops (`M4 Pro`), `100%` on desktops/cloud VMs (`M5 Max`, Linux cloud).
  - **Storage & Memo (`~15 GB/yr` live / `~29 GB` 5-yr bootstrap, `<= 45 GB` ceiling on `256 GB` SSD):** `active_disk_cap_gb = min(45, floor(usable_free_disk_gb * 0.65))` on `256 GB` SSDs (scaling proportionally above `512 GB`), Bronze retention `7d` (`<= 300 GB`) / `14d` (`301–600 GB`) / `30d` (`> 600 GB`), **Top-20 intraday `MIS` universe (`<= 52` active symbols: `20` Zerodha EQ + `4` Dhan Index Chains + `16` Dhan Stock F&O + `12` Fyers MCX)**, **on-the-fly Black-76 L5 synthesis for 2021–2024 cold archive**, `< 120 MB/yr` permanent PG records, C14 memo **`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`** (`~60%` smaller), cold `>180d` `ZSTD(19)` compaction + `>90d` `ATM ± 6` outer-wing aging *(superseding prior `~14 GB/yr` / `~20 GB/yr` estimates)*.

| Reference Host (Illustrative Outputs) | Docker RAM (`infra/.env.host-auto`) | Local AI Engine (`ADR-C15-05`) | Thermal & Battery | Compute Backend / VRAM Cap / Tile | C14 Memo Cap | Active Disk Cap (`0.65×`), Bronze & PG Offload |
|---|---|---|---|---|---|---|
| **M2 Air** (`24 GB`, `256 GB` free, fanless) | `5 GB` | `oMLX` optional (`Qwen3.5-9B-4bit`, `~5.5 GB`) | **`70%`** + AC-only Lane 3 | `Metal` / `35%` / `64 MiB` | **`7 GiB`** | `<= 125 GB` cap (`>= 131 GB` / `51%` free, `8+ yrs`, `7d` Bronze, `< 120 MB/yr` permanent PG) |
| **M4 Pro** (`24–48 GB`, `256 GB` free, active) | `5–11 GB` | `Splash`/`oMLX` (`Qwen3.6-35B-4bit` on `>= 36 GB`, else `9B-4bit`) | **`90%`** (active-cooled) | `Metal` / `40%` / `128 MiB` | **`7 GiB`** | `<= 125 GB` cap (`>= 131 GB` / `51%` free, `8+ yrs`, `7d` Bronze, `< 120 MB/yr` permanent PG) |
| **M5 Max** (`128 GB`, `512 GB` free, desktop) | `16 GB` | **`Splash` + DFlash2 / `oMLX`** (`Qwen3.6-35B-A3B-6bit`, `~28 GB`) | **`100%`** | `Metal` / `50%` / `256–512 MiB` | **`15 GiB`** | `<= 234 GB` (`>= 278 GB` / `54%` free, `16+ yrs`, `14d` Bronze, `< 120 MB/yr` permanent PG) |
| **Unknown Linux Cloud VM** (`vCPUs`, e.g., `32 GB` / `400 GB` free) | `7 GB` | Optional `openai_compatible` or `Disabled` (pure Rust) | **`100%`** | **`CpuSimdBackend` + `faer 0.21.6`** | **`12 GiB`** | `<= 260 GB` cap (`16+ yrs`, `14d` Bronze, `< 120 MB/yr` permanent PG) |

  *Parity Guarantee:* Only concurrency, tile size, Docker RAM cap, and thermal/battery pacing scale with `host_probe` — live [C09](C09_unified_deterministic_kernel.md) **`< 36.21 µs`** core latency, fixed-point `i64`/`i128` accounting, and `<= 1e-5` / `<= 1e-12` CPU↔Metal/AMX numerical accuracy remain **100% identical** on every host.
  - **Zero-Copy & Burst Bandwidth Proof:** `250_000 ticks/s × 256 B = 64.0 MB/s` (`< 0.032%` of `200–800 GB/s` Unified Memory bandwidth). `inbound_events` `SpscRing128` (`65_536 × 256 B = 16.0 MiB`) absorbs `262.14 ms` of peak burst at `>= 10_000_000 ops/s` (`< 1.0 µs` p99.9). `PageAlignedAllocator` enforces `16_384`-byte alignment achieving `>= 99.5%` zero-copy `MTLResourceStorageModeShared`.
  - **Conservation Law 3 (Numerical & Precision Integrity):** Metal Black-76 (`>= 100M` prices/sec) holds `<= 1e-5` rel error vs CPU `f64` (with Dekker-Knuth double-float `f32+f32` or CPU `f64` fallback on `|d1| > 6.0` extreme OTM edge cases); AMX `cblas_dsyrk`/`cblas_dgemm` holds `<= 1e-12` max abs error (`< 0.8 ms` for `512 × 512`); `candle-metal` holds `<= 1e-4` abs error (`< 400 ms`/epoch); `0` `Price`/`Paise` accounting ever enters `f32` (`ARCH-11`).

---

## 9. ADRs & RFCs

### `ADR-C15-01` — Hybrid Native macOS ARM64 Workers + Docker Compose Stateful Infrastructure
- **Status:** Accepted (v1)
- **Context:** `rust-app-scaffold` ships a clean Docker Compose stack for Postgres, Valkey, NATS, OpenBao, Envoy, Prometheus, and UI, yet macOS Docker Desktop runs Linux inside a VM that strips access to Apple Metal GPU, Unified Memory zero-copy, and Apple AMX/Accelerate while adding network/timer jitter.
- **Decision:** Keep all stateful infrastructure and UI inside Docker Compose, and execute the four compute/latency Rust services (`trading-engine`, `market-ingestor`, `research-worker`, `ml-service`) natively as `aarch64-apple-darwin` host processes communicating over `127.0.0.1`, while maintaining full portable Linux container builds via `CpuSimdBackend` for CI and cloud deployment.
- **Alternatives Considered:** (1) Pure Docker on macOS (rejected: forfeits 10×–30× Metal/AMX speed and P-core determinism). (2) Native Homebrew installation of Postgres/Valkey/NATS/OpenBao (rejected: loses `rust-app-scaffold` reproducibility and clean container isolation).
- **Consequences:** Peak Apple Silicon performance locally with zero sacrifice to CI or Linux portability.

### `ADR-C15-02` — `f32` Metal GPU Screening Paired with Mandatory `i64`/`f64` CPU Final Verification
- **Status:** Accepted (v1)
- **Context:** Apple Metal GPUs execute `f32` arithmetic at massive throughput (`10–30+ TFLOPS` on Pro/Max/Ultra) but do not offer native hardware `f64` compute pipelines. Conversely, Indian rupee accounting, L5 fills, and statistical edge verification demand exact `i64` / `f64` math.
- **Decision:** Restrict Metal `f32` kernels strictly to high-volume screening, batched Black-76 surfaces, Monte Carlo bootstraps, and ML/RL tensors; mandate that every candidate advancing into C04's final gauntlet or C09 execution is verified strictly in exact `i64` / `f64` CPU arithmetic.
- **Alternatives Considered:** (1) Software double-single (`f32+f32`) emulation on Metal (rejected: 6×–10× slower and fragile across Metal shader optimizer versions). (2) Trusting `f32` PnL directly (rejected: unacceptable rounding error on INR financial accounting).
- **Consequences:** Blazing research speed AND exact 0-paise financial integrity.

### `ADR-C15-03` — `16_384`-Byte Page-Aligned Arrow Buffers and `128`-Byte Cache-Line SPSC Rings
- **Status:** Accepted (v1)
- **Context:** Standard x86 assumptions (`4_096`-byte pages and `64`-byte cache lines) fail silently on Apple Silicon: `newBufferWithBytesNoCopy` rejects 4 KiB-aligned buffers (forcing full `memcpy`s), and 64-byte-padded atomics still share a single 128-byte M-series cache line, causing severe cross-core bounce latency.
- **Decision:** Enforce `16_384`-byte page alignment (`PageAlignedAllocator`) for Arrow/Metal zero-copy shared buffers and `#[repr(C, align(128))]` on both `SpscRing128` atomics and `TickL5` payloads.
- **Alternatives Considered:** (1) Standard 64-byte Arrow allocation + copy to `MTLBuffer` (rejected: doubles peak Unified Memory consumption and stalls memory bandwidth).
- **Consequences:** True zero-copy CPU↔GPU Unified Memory sharing and sub-microsecond P-core SPSC ring handoff.

### `ADR-C15-04` — Automatic Unknown-Host Hardware Detection & Continuous Scaling (`Metal` vs `CpuSimdBackend`)
- **Status:** Accepted (v1)
- **Context:** TrueFill runs on **one machine at a time** — today across personal Macs (`M2 Air` `24 GB`/`256 GB` fanless, `M4 Pro` `24 GB`/`256 GB`, `M5 Max` `128 GB`/`512 GB`), and potentially tomorrow on an unknown Linux or macOS cloud VM. Hardcoded named 3-Mac profile enums and static Compose overrides break silently whenever hardware changes or moves to the cloud.
- **Decision:** Replace static named profiles with **`crates/tf-compute::host_probe` (`tf-cli host detect`)**, probing `os`, `arch`, `total_ram_gb`, `p_cores`/`e_cores`/`vcpus`, `usable_free_disk_gb`, `has_metal_gpu`, `is_battery_powered`, `is_fanless_laptop`, and `host_fingerprint_hash` at boot/setup. Compute continuous scaling formulas and write `infra/.env.host-auto`:
  - **Docker Infra RAM:** `clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`, `TF_LOCAL_AI_ENGINE_MODE` (`ExternalHostOpenAi` default for host **Splash**/**oMLX** per `ADR-C15-05`; `TF_OLLAMA_ENABLED` retained strictly as legacy `--profile llm` fallback flag).
  - **Compute Backend:** `MetalBackend` + `Accelerate AMX` on macOS Apple Silicon (VRAM soft cap `35%/40%/50%`, tiles `64/128/256–512 MiB`); automatic **`CpuSimdBackend` + `faer 0.21.6`** on any unknown Linux cloud VM.
  - **Thermal / Battery:** `70%` duty + AC-only Lane 3 on battery-powered fanless laptops, `90%` on active-cooled laptops, `100%` on desktops/cloud VMs.
  - **Storage & Memo:** `active_disk_cap_gb = floor(usable_free_disk_gb * 0.65)`, Bronze `7d` (`<= 300 GB`) / `14d` (`301–600 GB`) / `30d` (`> 600 GB`), C14 memo **`clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`**, active PG `< 2.5 GB` via `90d` offload (`C21` tax permanently online `< 50 MB/yr`).
  Core C09 `< 36.21 µs` execution, `i64`/`i128` accounting, and Metal/CPU parity tolerances stay **100% identical** on every host.
- **Alternatives Considered:** (1) Hardcoded 3-Mac profile enums — rejected (breaks on unknown future cloud VMs and adds manual setup); (2) Single fixed RAM/disk limit — rejected (thrashes `24 GB` laptops or starves `128 GB` desktops).
- **Consequences:** Zero-config single-host portability across macOS laptops, desktops, and Linux cloud VMs with zero swap, zero fanless battery drain, and identical backtest/live determinism.

### `ADR-C15-05` — Host-Native OpenAI-Compatible Local AI Engines (`Splash` & `oMLX`) With Shared MLX Checkpoints Over Mandatory Docker Ollama
- **Status:** Accepted (v1 — tracked by [`tf-p3-f10`](../implementation_plan/phase3/P3_f10_host_local_ai_engines.md))
- **Context:** Running `truefill-ollama` inside Docker Desktop forces Linux VM indirection, drops Apple Silicon speculative-decoding & tiered KV-cache performance, and previously gated local AI strictly on `total_ram_gb >= 64`. Meanwhile, native Apple Silicon engines **Splash** (`M3+`, custom Metal kernels + **DFlash2** speculative decoding) and **oMLX** (all Apple Silicon Macs, MLX continuous batching + RAM/SSD tiered KV cache) expose keyless OpenAI-compatible HTTP endpoints (`http://127.0.0.1:8000/v1`) with superior `response_format` JSON Schema and tool-calling support.
- **Decision:** Standardize on host-native OpenAI-compatible inference as the primary optional local AI path (`$0/day`, strictly off the live trading hot path, zero access to broker keys):
  - **Shared Checkpoint Tiers (zero duplicate weights on disk):**
    - `>= 64 GB` (e.g. `128 GB M5 Max`): **`mlx-community/Qwen3.6-35B-A3B-6bit`** (`~28 GB`; paired on Splash with `incoai/Qwen3.6-35B-A3B-DFlash2`, `~224 tok/s`).
    - `36–63 GB`: `mlx-community/Qwen3.6-35B-A3B-4bit` (`~20 GB`; alt pure-code/JSON: `mlx-community/Qwen3-Coder-30B-A3B-Instruct-4bit`, `~18 GB`).
    - `16–35 GB`: `mlx-community/Qwen3.5-9B-Instruct-4bit` (`~5.5 GB`, ideal on **oMLX** without Docker Ollama overhead).
  - **Docker-to-Host Bridge & Presets:** Extend `app-llm` with presets (`splash`, `omlx`, `openai_compatible`, `ollama`, `disabled`, `memory`), `/v1/models` discovery, `probe_health()`, and deterministic `<think>…</think>` stripping + `reasoning_content` extraction prior to JSON parsing. Add `extra_hosts: ["host.docker.internal:host-gateway"]` + `LLM_*` passthrough to `event-worker` and `api-gateway` in `compose.native.yaml`. Expose `GET/PUT /api/v1/system/ai-engine` and `POST /api/v1/system/ai-engine/probe` (SSRF-safe loopback/host-gateway check) powering Paper `14.1`, `14.10`, and `09.7`.
  - **Cloud Subscription / Gemini Key Scope:** Do **not** integrate consumer subscription OAuth tokens (restricted partner pilot / ToS violation risk). **Skip official Gemini API key integration for now** per operator decision; keep `max_llm_usd_per_day = 0.0` default.
- **Alternatives Considered:** (1) Keeping Docker `truefill-ollama` as the sole local engine (rejected: slower decode, VM overhead, misses JSON Schema parity, unnecessary RAM lockout on `24–32 GB` Macs). (2) Scraping/proxying consumer Google AI Ultra session tokens (rejected: violates ToS and risks account suspension).
- **Consequences:** Much faster off-market C04/C08/C10/C17 inference on Apple Silicon, zero duplicate model weights between Splash and oMLX, zero Docker Ollama bloat, and preserved 100% pure-Rust fallback whenever any host engine is closed or on battery.

### `RFC-C15-01` — Adaptive 2-Second Startup CPU-vs-Metal Crossover Auto-Tuner (Promoted Into v1)
- **Status:** Promoted into **v1 Scope** (`crates/tf-compute/src/autotune.rs`).
- **Implementation:** On first startup for a given `chip_id`, runs a bounded `<= 2_000 ms` binary-search micro-benchmark across sizes `[256, 512, 1024, 2048, 4096, 8192, 16384]` for Black-76, feature screening, and bootstrap kernels, caching the measured crossover points in Valkey `tf:c15:autotune:{chip_id}` for 7 days. Paired in v1 with the **multi-shard P-core scaling harness** verifying `1..P_cores` jitter-free scaling (`< 1.0 µs` SPSC p99.9).

### `RFC-C15-02` — Shared Deterministic Philox4x32-10 Counter-Based PRNG Across Metal and Rust CPU
- **Problem:** Standard stateful PRNGs (MT19937, Xoshiro) cannot execute identically across thousands of parallel GPU threads and sequential CPU threads, making Monte Carlo parity debugging difficult.
- **Proposal:** Standardize on the stateless counter-based **Philox4x32-10** bijection `(seed, path_id, step_idx) -> [u32; 4]` implemented identically in `crates/tf-sys-apple/shaders/philox_bootstrap.metal` and Rust `crates/tf-compute/src/cpu_simd.rs`, guaranteeing bit-identical random streams across both backends regardless of thread scheduling order.

### `RFC-C15-03` — Battery/Thermal-Aware Cooperative Research Yield & Dynamic Tile Scaling
- **Problem:** Long overnight or mobile Lane 3 sweeps on battery-powered fanless or active-cooled laptops detected by `host_probe` can drain battery unexpectedly or trigger `ThermalState::Serious` throttling before reaching `MEMORYPRESSURE_CRITICAL`.
- **Proposal:** Poll macOS `IOPSCopyPowerSourcesInfo` (battery vs AC) and `NSProcessInfo.thermalState` every `5 s` inside `tf-compute::memory_pressure`. When `is_battery_powered && is_fanless_laptop`, battery unplug immediately emits `PAUSE_LANE` to C11 Lane 3; on `ThermalState::Serious`, dynamically step down `tile_chunk_bytes` (`256 -> 128 -> 64 MiB`) and apply `thermal_duty_cycle_pct` cooldowns (`70%` / `90%`), restoring nominal speed once `Nominal` holds for `120 s`.

---

## 10. Verification & Acceptance Criteria

### 10.1 Unit & Mathematical Invariant Tests
- [ ] **Alignment Compile-Time Assertions:** Assert `align_of::<SpscRing128<TickL5>>() == 128`, `size_of::<TickL5>() == 256`, `align_of::<TickL5>() == 128`, and `PageAlignedBuffer::alloc(100_000)` yields `(ptr % 16_384 == 0)` and `(cap % 16_384 == 0)`.
- [ ] **Black-76 Boundary & Intrinsic Test:** Verify zero `NaN`/`Inf` outputs across `T = 0`, `sigma = 0`, deep ITM/OTM strikes (`0.1×F` to `10×F`), matching CPU `f64` reference within `<= 1e-5` relative error.
- [ ] **Philox4x32-10 Cross-Backend Bit-Identity Test:** Confirm `100_000` generated uniforms from Metal shader match Rust CPU `philox4x32_10(seed, path, step)` bit-for-bit (`0` bit mismatches).

### 10.2 Integration & Contract Tests
- [ ] **Full 5-Kernel Parity Suite:** Execute `self_test()` on Apple Silicon and confirm: Black-76 `<= 1e-5` rel, Indicators `<= 1e-5` rel, Monte Carlo KS-test `p > 0.05` (`10_000` paths), AMX `cblas_dsyrk` `<= 1e-12` abs, `infer_batch` `<= 1e-4` abs.
- [ ] **Linux CI Portability Test:** Build and run `cargo test -p tf-compute` inside standard Linux Docker container (`CpuSimdBackend`) with zero warnings and 100% test pass.
- [ ] **Zero-Copy Verification Test:** Run a 512 MiB Arrow feature sweep on macOS ARM64 and confirm `zero_copy_mapped == true` with `tf_c15_unaligned_copy_total == 0`.

### 10.3 Performance, Scale & Parity Benchmarks
- [ ] **Black-76 Metal Throughput Benchmark:** Price `250_000` option contracts on M-series Pro/Max class and confirm `>= 100_000_000` prices/sec (`>= 5×` faster than `CpuSimdBackend`).
- [ ] **128B SPSC Ring P-Core Benchmark:** Stream `10_000_000` `TickL5` messages across two `QOS_CLASS_USER_INTERACTIVE` P-core threads; verify p99.9 handoff `< 1.0 µs`.
- [ ] **AMX Covariance Benchmark:** Compute `512 × 512` `f64` covariance matrix from `2_000` daily bars via `cblas_dsyrk` in `< 0.8 ms` p99.

### 10.4 Fault-Injection & Operational Drills
- [ ] **Memory-Pressure Throttle Drill:** Inject simulated `MEMORYPRESSURE_WARN` then `MEMORYPRESSURE_CRITICAL` signals during a 4 GiB sweep; verify tile size halves on `WARN`, clean fallback to `DEGRADED_CPU` + C12 P1 alert on `CRITICAL`, and zero crash or OOM.
- [ ] **Corrupted Shader Graceful Downgrade Drill:** Supply an intentionally broken shader binary in staging; confirm automatic downgrade to `CpuSimdBackend` within `50 ms` and C12 P1 alert emitted while research tasks finish cleanly.
- [ ] **P-Core Isolation Under Lane 3 Load Drill:** Run max-load `QOS_CLASS_UTILITY` E-core + Metal sweep concurrently with live `QOS_CLASS_USER_INTERACTIVE` C09 kernel replay; assert C09 p99.9 tick latency remains `< 25 µs`.

### 10.5 Component Definition of Done (DoD)
Aligned with the 8-gate universal contract in [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md), `C15` is complete only when all 8 gates pass with recorded evidence:
1. **Gate 1 — Spec Parity:** All 6 `ComputeBackend` methods, `[c15]` crossover/VRAM/page bounds, `SpscRing128` (`rtrb 0.3.1`), `ThreadQosRole` (`0x21`/`0x19`/`0x11`), `m0017` `compute_parity_runs` table, Valkey keys (`tf:c15:autotune:*`, `tf:c15:pressure:*`), and NATS `tf.compute.telemetry` match this specification 1:1.
2. **Gate 2 — Code Hygiene:** `cargo fmt --all -- --check` clean; zero `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `exit()`, or `await_holding_lock`; `crates/tf-compute` has `0` lines of `unsafe`; every `unsafe` block inside `crates/tf-sys-apple` carries a verified `// SAFETY:` proof and zero `pub unsafe fn` exports.
3. **Gate 3 — Static, Arch & Deny Gates:** `cargo clippy --workspace --all-targets -- -D warnings` clean (`0` warnings); `cargo test -p arch-tests` passes (`ARCH-02` two-crate `unsafe` allowlist, `ARCH-11` no `Price`/`Paise` in Metal, `ARCH-12` layer hygiene); `cargo deny check` green (explicitly verifying `burn-tch`, `burn-flex`, `gemm-f16`, `ort`, `pyo3` absent) on both `aarch64-apple-darwin` and Linux CI.
4. **Gate 4 — Unit, Property & Causality Tests:** `const` assertions (`align_of::<SpscRing128<_>>() == 128`, `size_of::<TickL5>() == 256`, `page_size == 16_384`), Black-76 intrinsic/edge-case tests (`T = 0`, `sigma = 0`, `|d1| > 6.0`), Philox4x32-10 bit-identity (`0` mismatches), and all 5 parity tolerances pass `100%`.
5. **Gate 5 — Real-Infra Integration Tests:** Passes on native Apple Silicon (`scripts/verify-native-arm64.sh`, `>= 99.5%` zero-copy `newBufferWithBytesNoCopy`, Valkey `7d` autotune cache, PG17 `compute_parity_runs`, ASan FFI sweep) AND Linux Docker CI (`CpuSimdBackend` + `faer 0.21.6`).
6. **Gate 6 — Benchmarks & Latency SLAs:** `criterion 0.8` confirms Metal Black-76 `>= 100M` prices/sec, `SpscRing128` `< 1.0 µs` p99.9 (`>= 10M` ops/s, `0` allocs via `dhat`), and AMX `512 × 512` `cblas_dsyrk` `< 0.8 ms` p99 with `tf_c15_native_simd_active == 1`.
7. **Gate 7 — Docs & OpenAPI Contracts:** `scripts/dump-and-diff-openapi.sh` + `make contracts` yield `0` diff for `/api/v1/system/compute/*` and `/api/v1/system/ai-engine*`; `compose.native.yaml` + `infra/launchd/com.truefill.*.plist` match [Pillar 2](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) & [Pillar 3](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md); ADRs/RFCs synced in [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md).
8. **Gate 8 — Solo-Ops Runbook, Metrics & Alert Wiring:** Prometheus gauges (`tf_c15_gpu_mem_bytes`, `tf_c15_unaligned_copy_total`, `tf_c15_parity_flip_total`, `tf_c15_memory_pressure_level`, `tf_c15_native_simd_active`), C12 `P1` alerts, GCD `MEMORYPRESSURE_CRITICAL` throttle drill, corrupted-shader `< 50 ms` fallback drill, and P-core isolation drill pass `100%`.

---

## 11. Traversal

- **Previous:** [C14 — Permutation & Search Registry](C14_permutation_search_registry.md) | **Next:** [C16 — User Constraints & Policy Engine](C16_user_constraints_policy_engine.md)
- **Deep Recursive Sub-Spec:** [SUB-C15-C20 — Apple Silicon Metal/AMX Compute & 14 Nightmare Chaos Drills](subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md) | [SUB-C22 — Screener Scoring, Storage & Portable Sync](subspecs/C22_screener_scoring_storage_and_fleet_sync_spec.md)
- **Implementation Plan:** [P3 — C15 Compute & C14 Registry (`tf-p3-f1..f2`)](../implementation_plan/phase3/P3_f1_f2_c15_apple_silicon.md) | [Bead Dependency Ledger](../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
- **Home:** [README.md](../README.md) | **Architecture:** [ARCHITECTURE.md](../ARCHITECTURE.md) | **Lifecycle:** [DEVELOPMENT_LIFECYCLE.md](../DEVELOPMENT_LIFECYCLE.md) | **Glossary:** [GLOSSARY.md](../GLOSSARY.md) | **ADRs & RFCs:** [ADR_RFC_INDEX.md](../ADR_RFC_INDEX.md)
- **Cross-Cutting Pillars:** [Solo Profitability PRD](../pillars/PRD_SOLO_PROFITABILITY_MISSION.md) | [Naming & Topology Registry](../pillars/NAMING_AND_TOPOLOGY_REGISTRY.md) | [Scaffold Integration Guide](../pillars/SCAFFOLD_INTEGRATION_GUIDE.md) | [Rust Ecosystem & Feasibility](../pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Libraries Registry](../pillars/libraries/README.md) | [Solo-Ops Runbook](../pillars/SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Database & Schema Design](../pillars/DATABASE_AND_SCHEMA_DESIGN.md) | [Coding Practices & Repo Structure](../pillars/CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Performance & Data Integrity](../pillars/PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Concurrency & Continuity](../pillars/CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
- **Connected Components:** [C01 Black-76](C01_broker_gateway_market_data.md) | [C02 OMS](C02_oms_l5_simulator.md) | [C04 Discovery](C04_automated_strategy_discovery.md) | [C05 ML](C05_strategy_ml_runtime_management.md) | [C06 Regime](C06_market_regime_engine.md) | [C08 Ledger](C08_decision_ledger_post_exit_rl.md) | [C09 Kernel](C09_unified_deterministic_kernel.md) | [C11 Jobs](C11_resumable_job_workflow_engine.md) | [C12 Alerts](C12_notification_alerting_engine.md) | [C13 Lakehouse](C13_medallion_data_pipeline.md) | [C14 Registry](C14_permutation_search_registry.md) | [C17 AutoFactory](C17_autonomous_alpha_loop.md) | [C19 Kill Switch](C19_failsafe_kill_switch.md) | [C22 Screener](C22_autonomous_instrument_screener.md)

---

## Paper UI Permutation Design Captures

### 12.5 · This Machine — Cloud Linux VM / Unknown Host Auto-Detected Mode

![12.5 · This Machine — Cloud Linux VM / Unknown Host Auto-Detected Mode](../design/paper/screens/12-this-machine-and-backup/12-5-this-machine-cloud-linux-auto-mode.png)

### 12.6 · This Machine — Encrypted Backup Vault, Portable Transfer & Restore Drill

![12.6 · This Machine — Encrypted Backup Vault, Portable Transfer & Restore Drill](../design/paper/screens/12-this-machine-and-backup/12-6-this-machine-vault-backup-restore-drill.png)
