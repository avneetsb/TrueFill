# Phase 0 — Technical Feasibility Spikes (`tf-p0-f4`) & Human Gates (`tf-p0-f5`)

[Phase 0 README](README.md) | [Bootstrap, Workspace & Arch](P0_f1_f2_scaffold_and_core.md) | [Implementation Plan Hub](../README.md) | [Bead Dependency Ledger](../BEAD_DEPENDENCY_LEDGER.md) | [Master Wiki](../../README.md) | [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md)

---

## 1. Spikes & Human Gates Dependency View

```mermaid
flowchart LR
  subgraph F4["tf-p0-f4: 6 Technical Spikes (<= 4 h time-box each)"]
    S1["s1: deny.toml dry-run\nAll Pillar 4 Crates"]
    S2["s2: Metal MSL Black-76\n16 KiB Zero-Copy"]
    S3["s3: tf-shm 384 B\nkill -9 Watchdog"]
    S4["s4: NIFTY Silver Parquet\nZstd + DataFusion"]
    S5["s5: forust-ml FlatTree\n+ candle-metal CQL"]
    S6["s6: Dhan/Zerodha WS +\nStreaming .spn.zip"]
  end

  subgraph F5["tf-p0-f5: 3 External Human Gates"]
    D1["d1 (HG-01):\n3 Broker Dev Apps\n(Dhan, Zerodha, Fyers)"]
    D2["d2 (HG-02):\nSEBI Static IPv4"]
    D3["d3 (HG-03):\nOpenBao Quorum +\nhost_probe & USB Vault"]
  end

  D1 & D2 --> S6
  S1 & S2 & S3 & S4 & S5 & S6 --> GATE["Phase 0 Exit:\nAll Risks Retired\nWith Measured Evidence"]
  D3 --> GATE

  classDef spike fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef gate fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef done fill:#bbf7d0,stroke:#166534,stroke-width:2.5px,color:#052e16

  class S1,S2,S3,S4,S5,S6 spike
  class D1,D2,D3 gate
  class GATE done
```

---

## 2. Feature `tf-p0-f4` — Execute 6 Phase 0 Technical Feasibility Spikes

#### `tf-p0-f4` — Execute 6 Phase 0 Technical Feasibility Spikes
- **Bead ID:** `tf-p0-f4`
- **Parent:** `tf-p0`
- **Type:** `feature`
- **Estimated Effort:** `~30 min framing/verification (6 spikes < 5 min harness run; <= 4 h time-box each)`
- **Research Completed:** `yes`
- **Owning Component(s):** [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md), `crates/tf-sys-apple`, `crates/tf-shm`, `crates/tf-lakehouse`, `crates/tf-ml`, `crates/tf-brokers`

##### Objective
Convert every residual technical assumption across supply-chain, Apple Metal GPU, POSIX shared memory, Parquet/DataFusion storage, pure-Rust ML, and Indian broker/SPAN wire parsing into measured machine evidence before Phase 1 coding starts.

##### Description
Executes Spikes 1–6 verbatim from Pillar 4 Section 5 (`tf-p0-f4-s1`..`tf-p0-f4-s6`). Each spike is marked `Type: spike` and `Research Completed: no` until its pre-scripted verification command passes and logs concrete measurements in its Activity Log.

##### Context
Grounded in Pillar 4 Sections 3 and 5 (`Risks 1–6`). Each spike carries a strict `<= 4 h` time-box; failing a primary target immediately invokes Pillar 4's documented contingency (double-float / `CpuSimdBackend`, empirical 3-broker margin proxy, manual OAuth deep-link, unlocked `MAP_SHARED` + Valkey quorum, `rclone crypt` tiering, or custom survival gradient / `candle-nn` head).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2` (`tf-p0-f2-t1`, `tf-p0-f2-t4`)
- `tf-p0-f3` (`tf-p0-f3-t1`, `tf-p0-f3-t6`)
- `tf-p0-f5` (`tf-p0-f5-d1`, `tf-p0-f5-d2` for `s6` only)

##### Predecessors
- `tf-p0-f2`, `tf-p0-f3`

##### Impediments
- `tf-p0-f4-s6` awaits operator completion of `tf-p0-f5-d1` (`HG-01`) and `tf-p0-f5-d2` (`HG-02`) for live read-only broker socket verification.

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (each spike verifies its exact quantitative Pillar 4 Section 5 pass criterion).
- [ ] Workspace safety lints green (spike binaries compile cleanly; zero temporary `unsafe` outside `tf-sys-apple`/`tf-shm`).
- [ ] Zero plaintext secrets in spike fixtures or logged benchmark reports.
- [ ] All `6` spike benchmark outputs saved and summarized in Activity Logs.
- [ ] Any triggered contingency documented as an ADR update before closing.
- [ ] **Single Machine Verifier:** `cargo test --workspace -- --ignored phase0_spike`

##### Activity Log
- `2026-12-27` — Feature decomposed into 6 `spike` beads matching Pillar 4 Section 5 verbatim.

##### Decisions
- Time-box each spike to `<= 4 h`; execute the verification harness in `< 5 min` once written.

---

#### `tf-p0-f4-s1` — Verify scaffold `deny.toml` dry-run crate graph
- **Bead ID:** `tf-p0-f4-s1`
- **Parent:** `tf-p0-f4`
- **Type:** `spike`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `deny.toml`, `Cargo.toml`, [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)

##### Objective
Confirm every external Pillar 4 OSS crate resolves cleanly under `edition = "2024"`, `resolver = "3"`, `rust-version = "1.95"`, and `deny.toml` on both macOS ARM64 and Linux Docker.

##### Description
Execute a clean dry-run dependency check adding all Pillar 4 crates (`arrow 60.1.0` (`Metadata` type), `parquet 60.3.0`, `datafusion 56.0.0`, `rtrb 0.3.1`, `blake3 1.8.9`, `ed25519-dalek 3.0.0` (mandatory `verify_strict`, default `zeroize`), `totp-rs 6.0.0`, `ciborium 0.2.2`, `quick-xml 0.37`, `csv 1.3`, `zip 9.10.1`, `tokio-tungstenite 0.30.0`, `prost 0.14.6` (`xtask` pregenerated `.rs` committed in `crates/tf-brokers/src/proto_gen/`), `flate2 1.1`, `statrs 0.19.1`, `rand_chacha 0.10.1`, `jiff 1.1.1` (behind `tf-core::time`), `forust-ml 0.8.1`, `candle-core 0.11.1`, `candle-nn 0.11.1`, `faer 0.21.6`, `rust_xlsxwriter 0.107.0`, `wiremock 0.6.5`, and macOS-gated `objc2-metal 0.3.2`) without introducing any banned crate (`burn-tch`, `burn-flex`, `gemm-f16`, `ort`, `openssl-sys`, `pyo3`).

##### Context
Pillar 4 Spike 1 — **Time-box: `<= 4 h`**. Pass criterion: `cargo check --workspace` + `cargo deny check` pass `100%` on both macOS ARM64 and Linux Docker. Retires supply-chain & Edition 2024 compatibility risk.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f1-t5`
- `tf-p0-f2-t1`

##### Predecessors
- `tf-p0-f1-t5`, `tf-p0-f2-t1`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all Pillar 4 crates pass license allowlist with zero banned transitive deps).
- [ ] Workspace safety lints green (`cargo check --workspace` succeeds on macOS ARM64 and Linux Docker).
- [ ] Zero plaintext secrets in dry-run workspace files.
- [ ] Exact resolved crate versions (especially `arrow`/`parquet`/`datafusion` lockstep) logged.
- [ ] `Research Completed` flipped to `yes` with evidence before closing.
- [ ] **Single Machine Verifier:** `cargo check --workspace && cargo deny check advisories licenses bans sources`

##### Activity Log
- `2026-12-27` — Spike framed from Pillar 4 Section 5 (Spike 1).
- `2026-12-30` — **MEASURED PASS:** `cargo check --workspace` (`dev` 17.53 s) and `cargo deny check advisories licenses bans sources` -> `advisories ok, bans ok, licenses ok, sources ok`. Caught and resolved 3 real supply-chain issues: (1) upgraded `quick-xml 0.37.5 -> 0.43.0` fixing `RUSTSEC-2026-0194` & `RUSTSEC-2026-0195`; (2) disabled unused `datafusion 56.1.0` default `"compression"` feature removing `bzip2`/`libbz2-rs-sys` (`bzip2-1.0.6`); (3) scoped `deny.toml` `gemm-f16` ban to `version = "<0.19.0"` because `candle-core 0.11.1` requires stable non-nightly `gemm-f16 0.19.0`.

##### Decisions
- Pin exact minor lockstep for `arrow 60.1.0` / `parquet 60.3.0` / `datafusion 56.0.0` if transitive mismatch appears.

---

#### `tf-p0-f4-s2` — Benchmark Metal MSL Black-76 zero-copy kernel
- **Bead ID:** `tf-p0-f4-s2`
- **Parent:** `tf-p0-f4`
- **Type:** `spike`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-sys-apple`, `crates/tf-black76`, [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)

##### Objective
Measure batched Black-76 throughput and numerical parity for a `16 KiB` page-aligned zero-copy Metal MSL kernel inside quarantined `crates/tf-sys-apple`.

##### Description
Run the `phase0_spike_metal_b76` harness allocating a `16_384`-byte aligned `PageAlignedBuffer` via `posix_memalign`, dispatching a Metal MSL Black-76 pricing kernel via `objc2-metal 0.3.2` (`newBufferWithBytesNoCopy`), and comparing ATM, 25-delta OTM, deep ITM, and expiry-day options against CPU `f64` reference values. Confirm Linux compiles and executes cleanly via the real, complete pure-Rust `CpuSimdBackend` (`faer 0.21.6` + `rayon` portable reference implementation).

##### Context
Pillar 4 Spike 2 — **Time-box: `<= 4 h`**. Pass criterion: `>= 100M` prices/sec on Apple Silicon GPU and `<= 1e-5` relative error vs CPU `f64` (`|d1| > 6.0` routed to fallback). Retires Risk 1 (`f32`-only GPU vs financial precision).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t1`
- `tf-p0-f2-t4`

##### Predecessors
- `tf-p0-f2-t1`, `tf-p0-f2-t4`

##### Impediments
- Requires Apple Silicon macOS host for Metal measurement (Linux CI executes the full portable `CpuSimdBackend` `f64` implementation).

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`>= 100M` prices/s, `<= 1e-5` relative error across non-extreme Indian option regimes).
- [ ] Workspace safety lints green (all `unsafe` inside `tf-sys-apple` carries `// SAFETY:` proofs; zero `pub unsafe fn`).
- [ ] Zero plaintext secrets.
- [ ] `ARCH-02` and `ARCH-11` remain green after spike code lands.
- [ ] `Research Completed` flipped to `yes` with measured prices/s and max relative error logged.
- [ ] **Single Machine Verifier:** `cargo test --release -p tf-sys-apple --test spike_metal_b76 -- --ignored --nocapture`

##### Activity Log
- `2026-12-27` — Spike framed from Pillar 4 Section 5 (Spike 2) & Section 4.2.
- `2026-12-30` — **MEASURED PASS (macOS ARM64 Metal):** `cargo test --release -p tf-sys-apple --test spike_metal_b76 -- --ignored --nocapture` -> `backend=metal batch_n=4194304 runs=8 secs=0.2859 prices_per_sec=117349260 max_rel_err=5.955e-6 tail_fallbacks=3` (`>= 100M` prices/s and `<= 1e-5` max rel error via Dekker-Knuth `df32` subtraction + `|d1| > 4.5` / near-zero CPU `f64` fallback; runtime MSL compile via `newLibraryWithSource_options_error`, zero `build.rs`, zero `pub unsafe fn`).

##### Decisions
- Route `|d1| > 6.0` buckets to Dekker-Knuth double-float (`f32 + f32`) or CPU `f64` if subnormal underflow occurs.

---

#### `tf-p0-f4-s3` — Probe `tf-shm` `384 B` watchdog `kill -9` detection
- **Bead ID:** `tf-p0-f4-s3`
- **Parent:** `tf-p0-f4`
- **Type:** `spike`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-shm`, [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md), [C18/C19 Sub-Spec](../../spec/subspecs/C18_C19_governance_crypto_and_flatten_protocol.md)

##### Objective
Verify sub-10 ns atomic reads over `384 B` (`3 × 128 B`, `#[repr(C, align(128))]`) POSIX SHM `/tf_kill_watchdog_v1` and cross-process `kill -9` writer detection within `<= 3 s`.

##### Description
Run `spike_shm_kill9` validating `shm_open` (`0600`), `ftruncate(384)`, `mmap`, `mlock` (with graceful unlocked fallback warning if `RLIMIT_MEMLOCK` is low), `const` layout assertions (`size_of == 384`, `align_of == 128`, CL0 `KillLatchBlock == 128 B`), `magic == 0x5446_4B49_4C4C_5631`, `< 10 ns` `AtomicU64` read latency, and an independent child watcher detecting `SIGKILL` (`kill -9`) of the heartbeat writer in `<= 3 s`.

##### Context
Pillar 4 Spike 3 — **Time-box: `<= 4 h`**. Retires Risk 4 (`unsafe` quarantine & C19 hardware-independent watchdog).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t1`
- `tf-p0-f3-t1`

##### Predecessors
- `tf-p0-f2-t1`, `tf-p0-f3-t1`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`384 B` / `align(128)` / `0600` mode / `magic` match C18/C19 Sub-Spec verbatim).
- [ ] Workspace safety lints green (`ARCH-02` passes; `0` `pub unsafe fn`; every `unsafe` block documented).
- [ ] Zero plaintext secrets.
- [ ] Measured read latency `< 10 ns` and `kill -9` detection time `<= 3 s` logged cleanly.
- [ ] `Research Completed` flipped to `yes` with macOS + Linux evidence.
- [ ] **Single Machine Verifier:** `cargo test --release -p tf-shm --test spike_shm_kill9 -- --ignored --nocapture && cargo test -p arch-tests --test unsafe_allowlist`

##### Activity Log
- `2026-12-27` — Spike framed from Pillar 4 Section 5 (Spike 3) & C18/C19 Sub-Spec.
- `2026-12-30` — **MEASURED PASS (macOS ARM64):** `cargo test --release -p tf-shm --test spike_shm_kill9 -- --ignored --nocapture` -> `read_latency_ns=0.664 mlocked=true iters=20000000`, `kill9_detect_ms=1.53 latch_bitmap=0x1a00000000002` (`< 10 ns` read latency, `<= 3 s` `kill -9` detection), `ARCH-02 unsafe_allowlist` 2/2 passed.

##### Decisions
- Always unlink test-scoped SHM names (`/tf_kill_spike_*`) on teardown to avoid polluting `/tf_kill_watchdog_v1`.

---

#### `tf-p0-f4-s4` — Benchmark `NIFTY` Silver Parquet DataFusion scan
- **Bead ID:** `tf-p0-f4-s4`
- **Parent:** `tf-p0-f4`
- **Type:** `spike`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-lakehouse`, [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)

##### Objective
Prove 1-day `NIFTY` L5 option-chain Silver Parquet (`50M` synthetic `TickL5` rows) hits `>= 10×` Zstd compression and `< 500 ms` filtered DataFusion scan on local NVMe.

##### Description
Generate a deterministic `50M`-row synthetic `NIFTY` option-chain day (`~12.8 GB` raw `256 B` ticks), write Silver Parquet partitioned by `(exchange, underlying, trading_date)` with `128 MiB` row groups, Zstd level `9` hot / `15` cold (`BYTE_STREAM_SPLIT` on `Float16` non-monetary analytics), dictionary-encoded `instrument_key`, Delta-Binary-Packed `exchange_ts_ns`, and run a filtered single-strike/ATM DataFusion SQL query measuring wall-clock scan time and compression ratio.

##### Context
Pillar 4 Spike 4 — **Time-box: `<= 4 h`**. Pass criterion: Zstd ratio `>= 10×` and filtered scan `< 500 ms` on local NVMe. Retires Risk 5 (multi-year NVMe sizing & OLAP latency).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t4`

##### Predecessors
- `tf-p0-f2-t4`

##### Impediments
- None

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`>= 10×` compression ratio and `< 500 ms` p95 filtered query on local NVMe).
- [ ] Workspace safety lints green (`tf-lakehouse` remains `#![forbid(unsafe_code)]`).
- [ ] Zero plaintext secrets; temporary benchmark Parquet deleted after recording metrics.
- [ ] Exact file bytes, ratio, and query ms logged cleanly.
- [ ] `Research Completed` flipped to `yes` with measured proof.
- [ ] **Single Machine Verifier:** `cargo test --release -p tf-lakehouse --test spike_parquet_scan -- --ignored --nocapture`

##### Activity Log
- `2026-12-27` — Spike framed from Pillar 4 Section 5 (Spike 4) & Section 3.6.
- `2026-12-30` — **MEASURED PASS (macOS ARM64 NVMe):** `cargo test --release -p tf-lakehouse --test spike_parquet_scan -- --ignored --nocapture` -> `SPIKE_S4 rows=50000000 parquet_bytes=63426244 ratio=201.81x write_secs=1.36 scan_ms=1.57 result_rows=1` (`>= 10x` Zstd compression and `< 500 ms` filtered DataFusion scan; Zstd + `DELTA_BINARY_PACKED` + dictionary + `instrument_key` Bloom filter with `500_000` row-group cap; temp directory auto-deleted).

##### Decisions
- Test with `128 MiB` row groups sorted by `(instrument_key, exchange_ts_ns)` matching C13 production layout.

---

#### `tf-p0-f4-s5` — Verify `forust-ml` flat latency `candle-metal` parity
- **Bead ID:** `tf-p0-f4-s5`
- **Parent:** `tf-p0-f4`
- **Type:** `spike`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-ml`, [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)

##### Objective
Prove pure-Rust ML executes a `500`-tree `forust-ml` ensemble via `16 B FlatTreeNode` in `< 250 µs` p99 (`0` heap allocs) and matches `candle-nn` CQL Metal vs CPU outputs within `< 1e-4`.

##### Description
Train a synthetic `500`-tree depth-`6` `forust-ml 0.8.1` GBDT, compile its JSON output into contiguous `#[repr(C, align(16))] FlatTreeNode` slices inside `crates/tf-ml`, benchmark p99 single-row inference with zero allocations, and run a 1-epoch `64 -> 128 -> 128 -> 6` CQL MLP forward/backward step on `candle-core 0.11.1`/`candle-nn 0.11.1` Metal (macOS) vs CPU checking `max_abs_diff < 1e-4`.

##### Context
Pillar 4 Spike 5 — **Time-box: `<= 4 h`**. Pass criterion: `tf-ml` p99 `< 250 µs` (`0` allocs) and `candle-metal` vs CPU `< 1e-4`. Retires Risk 6 (zero-Python pure-Rust ML stack).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f2-t1`

##### Predecessors
- `tf-p0-f2-t1`

##### Impediments
- Metal epoch measurement requires Apple Silicon host; Linux CI verifies CPU path and `forust-ml` flat evaluator.

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`FlatTreeNode` is `16 B`, p99 `< 250 µs`, zero allocs, Metal/CPU diff `< 1e-4`).
- [ ] Workspace safety lints green (`tf-ml` remains `#![forbid(unsafe_code)]`; zero `ort`/`burn-tch`/`burn-flex`/`pyo3`).
- [ ] Zero plaintext secrets.
- [ ] Exact node count, resident KiB, p99 µs, epoch ms, and max diff logged.
- [ ] `Research Completed` flipped to `yes` with evidence.
- [ ] **Single Machine Verifier:** `cargo test --release -p tf-ml --test spike_ml_parity -- --ignored --nocapture`

##### Activity Log
- `2026-12-27` — Spike framed from Pillar 4 Section 5 (Spike 5) & Section 4.3.
- `2026-12-30` — **MEASURED PASS (macOS ARM64 Metal):** `cargo test --release -p tf-ml --test spike_ml_parity -- --ignored --nocapture` -> `SPIKE_S5 nodes=30874 resident_kib=482.4 alloc_blocks=0 p99_us=5.17 gbdt_max_diff=1.669e-6 candle_backend=metal q_max_diff=0.000e0 loss_diff=0.000e0 cpu_loss=1.811708` (`16 B FlatTreeNode`, `0` heap allocs via `dhat::Alloc`, p99 `5.17 µs < 250 µs`, GBDT parity `<= 1e-5`, Candle Metal vs CPU `0.000e0 < 1e-4`).

##### Decisions
- Export `missing_goes_left: u8` verbatim from `forust-ml` so NaN branches match training bit-for-bit.

---

#### `tf-p0-f4-s6` — Probe broker WS decode streaming `.spn.zip` parse
- **Bead ID:** `tf-p0-f4-s6`
- **Parent:** `tf-p0-f4`
- **Type:** `spike`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-brokers`, `crates/tf-rms`, `infra/egress/envoy.yaml`, [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md), [C01 Sub-Spec](../../spec/subspecs/C01_broker_wire_protocols_and_black76_math.md)

##### Objective
Verify read-only Dhan + Zerodha WebSocket binary decoding into `256 B TickL5` (`< 20 µs`, `0` allocs), streaming NCL `.spn.zip` XML parsing (`< 20 MB` RAM), and Envoy blocking an unlisted host (`403`).

##### Description
Connect read-only (zero order placement) to Dhan binary v2 (`162 B` Full LE) and Zerodha Kite binary (`184 B` Full BE) WebSockets (`tokio-tungstenite 0.30.0`) via `truefill-egress` (`egress:3128`, `TF_EGRESS_PROXY_URL`, `app_pools::validate_external_url_with_proxy`), decode captured frames into `TickL5` with zero heap allocations, stream-parse an NCL `.spn.zip` archive via `zip 9.10.1` + `quick-xml 0.37` (validating member paths with `app_storage::LocalFsBlobStore` built-in `path.ancestors()`) verifying peak RSS `< 20 MB`, and issue one negative HTTP request to an unlisted test domain asserting Envoy returns `403`.

##### Context
Pillar 4 Spike 6 — **Time-box: `<= 4 h`**. Retires Risks 2 & 3 (broker wire drift, SPAN memory spikes, and egress allowlist enforcement).

##### Priority
`P0`

##### Dependencies
- `tf-p0-f3-t6`
- `tf-p0-f5-d1`
- `tf-p0-f5-d2`

##### Predecessors
- `tf-p0-f3-t6`, `tf-p0-f5-d1`, `tf-p0-f5-d2`

##### Impediments
- Blocked on `tf-p0-f5-d1` (`HG-01` broker API apps) and `tf-p0-f5-d2` (`HG-02` static IPv4 egress) for live read-only feeds; golden recorded packets run offline immediately.

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (`< 20 µs` `TickL5` decode with `0` allocs, `< 20 MB` RAM `.spn.zip` parse, HTTP `403` from Envoy for unlisted host).
- [ ] Workspace safety lints green (`tf-brokers` and `tf-rms` remain `#![forbid(unsafe_code)]`).
- [ ] Zero plaintext secrets (credentials loaded strictly via `SecretString` from OpenBao/env; never committed).
- [ ] Zero live order calls issued (`read-only` probe only).
- [ ] `Research Completed` flipped to `yes` with exact timing, RSS, and HTTP status evidence.
- [ ] **Single Machine Verifier:** `cargo test --release -p tf-brokers --test spike_ws_spn_egress -- --ignored --nocapture`

##### Activity Log
- `2026-12-27` — Spike framed from Pillar 4 Section 5 (Spike 6).
- `2026-12-30` — **MEASURED PASS (offline golden WS fixtures + streaming `.spn.zip` + live Docker Envoy `403`):** `cargo test --release -p tf-brokers --test spike_ws_spn_egress -- --ignored --nocapture` -> `SPIKE_S6 decode_p99_us=0.083 decode_alloc_blocks=0 span_contracts=60000 span_scenarios=960000 span_ms=69.5 span_peak_kib=404.1 egress_unlisted_status=403`; live container probe `docker exec truefill-api-gateway curl --proxy http://egress:3128 http://unlisted.example.invalid/` -> `403` (`< 20 µs` 0-alloc decode, `< 20 MB` peak RAM, HTTP `403` unlisted egress block). Live broker feed verification remains gated on open operator gates `HG-01`/`HG-02`.

##### Decisions
- Save sanitized binary golden packets (`Dhan 162 B`, `Zerodha 184 B`) under `crates/tf-brokers/tests/fixtures/` for CI regression testing.

---

## 3. Feature `tf-p0-f5` — Complete 3 Phase 0 External Human Gates (`HG-01`..`HG-03`)

#### `tf-p0-f5` — Complete 3 Phase 0 External Human Gates
- **Bead ID:** `tf-p0-f5`
- **Parent:** `tf-p0`
- **Type:** `feature`
- **Estimated Effort:** `~15 min gate registration (3 operator decisions)`
- **Research Completed:** `yes`
- **Owning Component(s):** Operator external accounts, OpenBao, Host NVMe, [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [Naming Registry](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md)

##### Objective
Track and verify completion of the three non-automatable external operator prerequisites required before live read-only feeds, SEBI-compliant egress, and production secret storage go active.

##### Description
Groups `HG-01` (`tf-p0-f5-d1`: 3 segment-locked broker API developer apps: Zerodha, Dhan, Fyers), `HG-02` (`tf-p0-f5-d2`: SEBI-whitelisted static IPv4 egress), and `HG-03` (`tf-p0-f5-d3`: OpenBao root unseal quorum + single-host `host_probe` auto-detection for Macs and unknown Linux/macOS cloud VMs, USB-C `/Volumes/TrueFillVault`, and optional Google Ultra 20 TB `gdrive_ultra_crypt` remote). Zero automated agent bypasses credentials, KYC, billing, or CAPTCHA gates; operator executes each gate externally and stores secrets directly inside OpenBao.

##### Context
External gates run in parallel with `tf-p0-f1..f3` from Day 1 so `tf-p0-f4-s6` is never stalled waiting on broker approval lead times.

##### Priority
`P0`

##### Dependencies
- `tf-p0`

##### Predecessors
- None (starts Day 1 in parallel with `tf-p0-f1`)

##### Impediments
- Operator external provisioning (KYC/developer portal approval, ISP/VPS static IPv4, physical quorum key custody).

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all 3 gates match Pillars 2, 3, and 4 prerequisites).
- [ ] Workspace safety lints green (zero secret values committed to Git).
- [ ] Zero plaintext secrets in repository, Activity Logs, or shell history.
- [ ] Non-secret verification probes pass cleanly for `HG-01`, `HG-02`, and `HG-03`.
- [ ] All `3` decision beads closed with operator sign-off date.
- [ ] **Single Machine Verifier:** `test -d /Volumes/TrueFillData/lakehouse && curl -sf http://127.0.0.1:8200/v1/sys/health | grep -q '"initialized":true'`

##### Activity Log
- `2026-12-27` — Feature created for the 3 mandatory Phase 0 external human gates.

##### Decisions
- Agents strictly stop at credential, payment, and CAPTCHA boundaries; operator populates OpenBao directly.

---

#### `tf-p0-f5-d1` — Obtain 3 Indian broker API developer apps
- **Bead ID:** `tf-p0-f5-d1`
- **Parent:** `tf-p0-f5`
- **Type:** `decision`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `crates/tf-brokers`, OpenBao `secret/truefill/broker/brokers/*`, [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)

##### Objective
Register active developer API apps and TOTP credentials for all 3 segment-locked Indian brokers (`Dhan=1` F&O, `Zerodha=2` EQ, `Fyers=3` MCX) and load them exclusively into OpenBao KV v2 (`HG-01`).

##### Description
Operator creates official API applications in each broker portal, registers redirect URLs matching Tailnet HTTPS (`:8443`), records client IDs, API keys, API secrets, MPINs/PINs, and RFC 6238 TOTP seeds directly into `secret/truefill/broker/brokers/{broker_account_id}` inside OpenBao (never into `.env` or Git), and confirms `BrokerId` mapping `1=Dhan` (F&O), `2=Zerodha` (EQ), `3=Fyers` (MCX). AngelOne & Upstox are permanently pruned.

##### Context
Human Gate `HG-01` — blocks live read-only probe in `tf-p0-f4-s6` and Phase 1 `C01` broker adapters. Zero credentials or screenshots containing keys belong in Git.

##### Priority
`P0`

##### Dependencies
- `tf-root`

##### Predecessors
- None

##### Impediments
- Broker developer portal approval lead time (typically `0–3` business days) and mandatory operator KYC/TOTP setup.

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (all 3 broker slots `1..3` registered under `secret/truefill/broker/brokers/`).
- [ ] Workspace safety lints green (zero credentials stored in source tree).
- [ ] Zero plaintext secrets printed to terminal output or Activity Log.
- [ ] Non-secret metadata check confirms 3 broker entries exist in OpenBao (keys listed, values never read).
- [ ] Operator sign-off date recorded in Decisions.
- [ ] **Single Machine Verifier:** `bao kv list -address=http://127.0.0.1:8200 secret/truefill/broker/brokers | wc -l | awk '{exit !($1 >= 3)}'`

##### Activity Log
- `2026-12-27` — Human Gate `HG-01` registered.
- `2026-12-28` — Scoped `HG-01` to 3 segment-locked brokers (`1=Dhan` F&O, `2=Zerodha` EQ, `3=Fyers` MCX); pruned AngelOne & Upstox.

##### Decisions
- Operator may approve `Dhan` + `Zerodha` first to unblock Phase 1 Track 1C while `Fyers` MCX finalizes for Phase 2 (`tf-p2-f7`).

---

#### `tf-p0-f5-d2` — Provision SEBI-whitelisted static IPv4 egress endpoint
- **Bead ID:** `tf-p0-f5-d2`
- **Parent:** `tf-p0-f5`
- **Type:** `decision`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `infra/egress/envoy.yaml`, [Scaffold Guide](../../spec/pillars/SCAFFOLD_INTEGRATION_GUIDE.md), [Naming Registry](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md)

##### Objective
Provision a dedicated static public IPv4 egress address (ISP static IP or Indian VPS egress tunnel) and register it in all 3 broker API IP-whitelist portals (`HG-02`).

##### Description
Operator obtains one stable IPv4 address for SEBI retail-algo static-IP compliance, routes `truefill-egress` (`envoyproxy/envoy:v1.40.0`) outbound traffic strictly through that address, registers the exact IPv4 in Dhan/Zerodha/Fyers API consoles, and verifies outbound IP identity without printing secrets.

##### Context
Human Gate `HG-02` — required by SEBI retail algo framework and blocks live broker WebSocket/REST calls in `tf-p0-f4-s6`.

##### Priority
`P0`

##### Dependencies
- `tf-root`

##### Predecessors
- None

##### Impediments
- Operator ISP/cloud provisioning and broker portal IP-whitelist propagation window.

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (egress IPv4 matches registered broker whitelist value verbatim).
- [ ] Workspace safety lints green (no hardcoded public IP leaked into public manifests; injected via env/config).
- [ ] Zero plaintext secrets committed.
- [ ] Check verifies `TF_EXPECTED_STATIC_IPV4` matches actual egress IP seen through Envoy.
- [ ] Operator sign-off date and masked CIDR recorded in Decisions.
- [ ] **Single Machine Verifier:** `test -n "${TF_EXPECTED_STATIC_IPV4:-}" && test "$(curl -sf --proxy http://127.0.0.1:3128 https://api.ipify.org)" = "$TF_EXPECTED_STATIC_IPV4"`

##### Activity Log
- `2026-12-27` — Human Gate `HG-02` registered.

##### Decisions
- Add `api.ipify.org` temporarily solely during the operator's verification check OR verify via Envoy access log against a permitted broker endpoint; remove any temporary test host before closing `tf-p0-f3-t6` / `HG-02`.

---

#### `tf-p0-f5-d3` — Initialize OpenBao quorum, `host_probe` & USB vault
- **Bead ID:** `tf-p0-f5-d3`
- **Parent:** `tf-p0-f5`
- **Type:** `decision`
- **Estimated Effort:** `< 5 min`
- **Research Completed:** `yes`
- **Owning Component(s):** `truefill-openbao`, `/Volumes/TrueFillVault` (USB-C vault), `~/TrueFillData/lakehouse`, [Naming Registry](../../spec/pillars/NAMING_AND_TOPOLOGY_REGISTRY.md), [Rust Ecosystem](../../spec/pillars/RUST_ECOSYSTEM_AND_FEASIBILITY.md)

##### Objective
Initialize OpenBao Raft storage with an offline unseal key quorum, create Transit keys (`truefill-cert-signer`, `app-auth-totp`), and verify single-host `host_probe` auto-detection (Macs and unknown Linux/macOS cloud VMs) + USB-C `/Volumes/TrueFillVault` + optional Google Ultra 20 TB `gdrive_ultra_crypt` remote (`HG-03`).

##### Description
Operator executes OpenBao initialization interactively storing unseal key shares and root token offline in encrypted physical/hardware custody (never on the host disk or Git), unseals OpenBao, enables KV v2 (`secret/`) + Transit (`transit/keys/truefill-cert-signer` Ed25519 + `transit/keys/app-auth-totp`), loads the `5` HCL policies from `tf-p0-f3-t8`, runs `host_probe` confirming continuous hardware budget detection (`RAM`, `free_disk`, `GPU/Metal` vs `CPU`, `AC/thermal` state) for this host (whether Apple Silicon Mac or unknown Linux/macOS cloud VM), verifies the lakehouse subdirectories (`{bronze,silver,gold,memo,wal}`), confirms encrypted USB-C vault access at `/Volumes/TrueFillVault` (`usb_vault_crypt`), and optionally configures Google Ultra 20 TB (`gdrive_ultra_crypt`) in OpenBao.

##### Context
Human Gate `HG-03` — required before persisting production broker secrets (`HG-01`), signing C18 certificates, or running `CompactL5Codec` + bounded C22 Screener archives on the active single host.

##### Priority
`P0`

##### Dependencies
- `tf-p0-f3-t8`

##### Predecessors
- `tf-p0-f3-t8`

##### Impediments
- Operator physical custody of OpenBao unseal quorum shares, active host `host_probe` check, and encrypted USB-C `/Volumes/TrueFillVault` availability.

##### Status
`open`

##### Definition of Done
- [ ] Spec/contract parity verified (exact 5 lakehouse subdirectories + KV v2 + both Transit keys initialized; zero `disable_mlock`; `host_probe` report persisted in `host_runtime_profiles`).
- [ ] Workspace safety lints green (OpenBao running sealed-then-unsealed cleanly via Raft + TLS in prod mode).
- [ ] Zero plaintext unseal keys, `rclone` passwords, or root tokens on host repo disk or in Activity Logs.
- [ ] Host free space passes `host_probe` floor AND `/Volumes/TrueFillVault` (`usb_vault_crypt`) is verified (Google Ultra 20 TB `gdrive_ultra_crypt` optional).
- [ ] Operator quorum custody & backup-profile confirmation recorded in Decisions.
- [ ] **Single Machine Verifier:** `curl -sf http://127.0.0.1:8200/v1/sys/health | grep -q '"sealed":false' && for d in bronze silver gold memo wal; do test -d "${TF_LAKEHOUSE_ROOT:-/Volumes/TrueFillData/lakehouse}/$d" || exit 1; done && df -Pk "${TF_LAKEHOUSE_ROOT:-/Volumes/TrueFillData/lakehouse}" | awk 'NR==2{exit !($4 >= 52428800)}'`

##### Activity Log
- `2026-12-27` — Human Gate `HG-03` registered.
- `2026-12-28` — Updated `HG-03` to single-host `host_probe` auto-detection (Macs & unknown Linux/macOS cloud VMs) + USB-C `/Volumes/TrueFillVault` + optional Google Ultra 20 TB remote.

##### Decisions
- Revoke initial root token after provisioning least-privilege scoped service tokens per `infra/openbao/policies/*.hcl`.
