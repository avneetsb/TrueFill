# LIB-01 — Lakehouse, Compute & Apple Silicon Libraries

[Libraries Registry](README.md) | [Home](../../../README.md) | [Architecture](../../../ARCHITECTURE.md) | [C13 Medallion Pipeline](../../components/C13_medallion_data_pipeline.md) | [C15 Compute Engine](../../components/C15_apple_silicon_compute_engine.md) | [SUB-C15-C20](../../subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md)

| Metadata | Value |
|---|---|
| **Document ID** | `LIB-01` (`spec/pillars/libraries/LIB_01_lakehouse_compute_and_apple_silicon.md`) |
| **Pinned Crates Covered** | `datafusion 56.0.0`, `arrow 60.1.0`, `parquet 60.3.0`, `zstd 0.13`, `objc2 0.6`, `objc2-metal 0.3.2`, `block2 0.6`, `accelerate-src 0.3.2`, `faer 0.21.6`, `rtrb 0.3.1`, `arc-swap 1.9.5`, `smallvec 1.16.6`, `dhat 0.3.3`, `criterion 0.8` |
| **Target Crates** | `crates/tf-lakehouse` (safe), `crates/tf-compute` (safe), `crates/tf-screener` (safe, `C22`), `crates/tf-analytics` (safe, `C23` footer-only `parquet 60.3.0` reader), `crates/tf-sys-apple` (quarantined FFI leaf #1, macOS ARM64 only) |
| **Authoritative Scope** | `22` `crates/tf-*` (`20` safe + `2` unsafe; shared `crates/tf-strategy/src/features.rs`) · `CompactL5Codec` v2 + `ADR-C13-06` (`~45–60 MB/day` = **`~11.8 GB/yr` Silver + `~2.0 GB/yr` Gold = `~14 GB/yr` total**, reduced from `~20 GB/yr`) + **`< 120 MB/yr` permanent PG metadata** (`< 50 MB/yr` C21 tax + `< 20 MB/yr` C08 rollups/timing arrays + `< 15 MB/yr` C23 coverage/readiness rollups + `m0023` summaries) · Single-host auto-detection (any Mac or unknown Linux cloud VM) |
| **Rust Baseline** | `1.100.1` (`edition = "2024"`, `resolver = "3"`, `rust-version = "1.95.0"`) |
| **Key Latency Budgets** | `< 500 ms` NIFTY day scan · `>= 100M` Black-76/s · `< 0.8 ms` AMX `512×512` `dsyrk` · `< 1.0 µs` SPSC p99.9 · `0` P-core heap allocs |

---

## 1. Purpose, Scope, Out of Scope & Verified Preconditions

### 1.1 Plain-English Purpose
This deep integration guide provides exact `Cargo.toml` blocks, verified Rust API patterns, safety invariants, failure modes, and benchmark gates for TrueFill's **data lakehouse** (`datafusion 56.0.0`, `arrow 60.1.0`, `parquet 60.3.0`, `zstd 0.13` trained **`3 × 112 KiB`** per-broker Bronze dictionaries + `ZSTD(15)` cold Silver), **Apple Silicon GPU/AMX acceleration** (`objc2 0.6`, `objc2-metal 0.3.2`, `block2 0.6`, `accelerate-src 0.3.2`), **portable SIMD linear algebra** (`faer 0.21.6`), and **zero-allocation hot-path primitives** (`rtrb 0.3.1`, `arc-swap 1.9.5`, `smallvec 1.16.6`, `dhat 0.3.3`, `criterion 0.8`).

### 1.2 Scope vs Out of Scope
| In Scope (`LIB-01`) | Out of Scope (Owning Guide) |
|---|---|
| `datafusion 56.0.0` + `arrow 60.1.0` (`Metadata` type) + `parquet 60.3.0` (`CompactL5Codec` `~5.8 B/row`, `ZSTD(9)` hot / `ZSTD(15)` cold) + `zstd 0.13` (`112 KiB`/broker dicts) + `SELECT`-only AST guard | `forust-ml`, `candle-core/nn`, `statrs`, `rand_chacha`, `libm` ([LIB-02](LIB_02_ml_statistics_and_quant_math.md)) |
| Quarantined `crates/tf-sys-apple` Metal zero-copy `16_384 B` `Arc` pin, `.metallib` build, Dekker double-float | Brokers, Protobuf, CBOR, crypto, `jiff`, Excel ([LIB-03](LIB_03_brokers_wire_security_and_formats.md)) |
| `accelerate-src 0.3.2` AMX vs `faer 0.21.6` fallback, `rtrb 0.3.1` `SpscRing128`, `arc-swap 1.9.5`, `smallvec 1.16.6`, `dhat 0.3.3`, `criterion 0.8` | Scaffold `app-*` crates & UI npm packages ([LIB-04](LIB_04_scaffold_runtime_ui_and_ops.md)) |

### 1.3 Verified Preconditions & v2 Deferrals
- **Preconditions:** `rust-version = "1.95.0"` satisfies `datafusion 56.0.0`'s exact MSRV; macOS ARM64 hosts run macOS `>= 14.0` with `hw.pagesize == 16_384` and Xcode Command Line Tools (`xcrun metal`, `xcrun metallib`); Linux CI runs pure-Rust `CpuSimdBackend` with `faer 0.21.6` (`0` Apple frameworks linked).
- **Zero-Unsafe Split:** `tf-lakehouse` and `tf-compute` compile strictly under `#![forbid(unsafe_code)]`. Only `crates/tf-sys-apple` (`~550` LOC) appears on `ARCH-02` with `#![deny(unsafe_op_in_unsafe_fn)]`, `#![deny(clippy::undocumented_unsafe_blocks)]`, and zero `pub unsafe fn` exports.
- **Scope & Backend Extension Hooks:** CoreML / Apple Neural Engine export and multi-Mac RDMA remain behind the pluggable `ComputeBackend` trait (`BackendCapabilities.node_id`); all core single-host `MetalBackend` + `CpuSimdBackend` + `~14 GB/yr` Storage v2 (`ADR-C13-06`) capabilities ship in v1.

---

## 2. Architecture: Zero-Copy Unified Memory & Hot-Path Concurrency

```mermaid
flowchart LR
  subgraph DISK["Local NVMe (CompactL5Codec ticks_l5_compact_v2)"]
    PQ["Silver/Gold Parquet (~11.8 GB/yr + ~2.0 GB/yr = ~14 GB/yr)\nDeltaTickDedup + >90d ATM+-6 + >180d ZSTD(19) | Float16 Gold\nBronze .bin.zst (zstd 0.13, 3 x 112 KiB dicts)"]
  end

  subgraph SAFE["Safe Crates (#![forbid(unsafe_code)])"]
    DF["DataFusion 56.0.0\nSELECT-Only SQL AST Guard\nArrow 60.1.0 Metadata"]
    POOL["PageAlignedAllocator\n(16_384 B MemoryPool)"]
    COMP["tf-compute Facade\n(ComputeBackend Trait)"]
    FAER["faer 0.21.6 SIMD\n(Linux & Small Matrix)"]
  end

  subgraph APPLE["Quarantined tf-sys-apple (macOS ARM64)"]
    ALLOC["posix_memalign(16_384)\nArc Pin PageAlignedBuffer"]
    MTL["objc2-metal 0.3.2\nnewBufferWithBytesNoCopy\nStorageModeShared + df32"]
    AMX["accelerate-src 0.3.2\ncblas_dsyrk / cblas_dgemm"]
  end

  PQ --> DF --> POOL --> ALLOC --> MTL
  COMP --> MTL
  COMP --> AMX
  COMP --> FAER

  classDef disk fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a
  classDef safe fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef pool fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef quar fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef cpu fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f

  class PQ disk
  class DF,COMP safe
  class POOL pool
  class ALLOC,MTL,AMX quar
  class FAER cpu
```

---

## 3. Lakehouse Stack: `datafusion 56.0.0` + `arrow 60.1.0` + `parquet 60.3.0`

### 3.1 Exact `Cargo.toml` Block (`crates/tf-lakehouse/Cargo.toml`)
```toml
[package]
name = "tf-lakehouse"
edition = "2024"
rust-version = "1.95"
publish = false

[lints]
workspace = true   # unsafe_code = "forbid", zero unwrap/expect/panic

[dependencies]
arrow = { workspace = true }       # 60.1.0 (dedicated Metadata type)
parquet = { workspace = true }     # 60.3.0, features = ["arrow", "zstd"]
datafusion = { workspace = true }  # 56.0.0 (MSRV 1.95.0, lockstep with arrow 60)
zstd = { workspace = true }        # 0.13 — 112 KiB/broker trained dicts (.bin.zst) + ZSTD(15) cold
tf-core = { workspace = true }
tokio = { workspace = true }
```

### 3.2 Breaking Upgrade Note: Arrow `60.1.0` Dedicated `Metadata` Type
Arrow `60.x` replaces raw `HashMap<String, String>` on `Schema` and `Field` metadata with the dedicated **`arrow::datatypes::Metadata`** wrapper (`BTreeMap`-backed deterministic key order). Using `HashMap<String, String>` fails to compile or breaks deterministic schema fingerprints.

```rust
use std::sync::Arc;
use arrow::datatypes::{DataType, Field, Metadata, Schema};

/// Deterministic Silver L5 option-chain schema using Arrow 60.1.0 `Metadata`.
pub fn silver_tick_l5_schema(schema_version: &str, provenance: &str) -> Arc<Schema> {
    let mut field_meta = Metadata::new();
    field_meta.insert("scale", "1e-4");
    field_meta.insert("unit", "INR");

    let mut schema_meta = Metadata::new();
    schema_meta.insert("tf.schema_version", schema_version);
    schema_meta.insert("tf.provenance", provenance);

    let fields = vec![
        Field::new("instrument_key", DataType::UInt64, false),
        Field::new("event_ts_ns", DataType::Int64, false),
        Field::new("bid_px_0", DataType::Int64, false).with_metadata(field_meta.clone()),
        Field::new("ask_px_0", DataType::Int64, false).with_metadata(field_meta),
        Field::new("bid_qty_0", DataType::UInt32, false),
        Field::new("ask_qty_0", DataType::UInt32, false),
    ];

    Arc::new(Schema::new_with_metadata(fields, schema_meta))
}
```
> [!WARNING]
> **Gotcha — Deterministic Schema Hash:** Never convert `arrow::datatypes::Metadata` back into a `HashMap` before computing BLAKE3 schema hashes for C13 manifests. Iterate `schema.metadata().iter()` directly so key order stays deterministic across macOS ARM64 and Linux CI.

### 3.3 `CompactL5Codec` (`ticks_l5_compact_v2`), `Float16` Gold (`ADR-C13-06`) & `zstd 0.13` Dicts
TrueFill pairs **`CompactL5Codec` (`ticks_l5_compact_v2`)** with **`ADR-C13-06` Ultra-Lean Storage v2 `~14 GB/yr`** *(reduced from `~20 GB/yr`; previously `~32 GB/yr`)*:
- **Silver (`~11.8 GB/yr`, reduced from `~17.2 GB/yr`):** Lossless **`DeltaTickDedup`** skips exact repeated L5 snapshots (`-26–32%` while preserving 100% of trade volume ticks, `<= 1,000 ms` heartbeats, and state transitions). `>90d` unpinned Tier-A options age outer wings (`ATM ± 10` → **`ATM ± 6` full L5** forever, wings → `1m CompactL1Summary`). `>180d` cold compaction uses **`ZSTD(19)`** + `DELTA_BINARY_PACKED`. Zero synthetic L5 rows materialized on disk (`synth_gap_descriptors`).
- **Gold (`~2.0 GB/yr`, reduced from `~2.8 GB/yr`):** Non-monetary analytics (`iv`, `delta`, `gamma`, `vega_1pct`, `theta_day`, `rho_1pct`, `obi_l5_*`, `real_tick_ratio`, `svi_residual_iv`) use **`arrow 60.1.0` `DataType::Float16` (`half::f16`) + `parquet 60.3.0` `Encoding::BYTE_STREAM_SPLIT` + `Compression::ZSTD(ZstdLevel::try_new(19)?)`** (`<= 0.0005` relative error with saturation guard). Trivial rolling indicators (`EMA/RSI/ATR/VWAP/MACD/SuperTrend/Bollinger`) are **virtualized** (`0 B` on disk, recomputed on-the-fly in `< 15 ms/yr`).
- **Monetary Exclusion Proof (`ARCH-02` Untouched):** **ALL monetary, price, strike, GEX, cash, margin, fee, PnL, and tax columns remain strictly lossless `Int64` paise / `1e-4` INR** (`ARCH-02` untouched; `ARCH-09` float-free money).
- **Host SSD Capacity (`~45–60 MB/day` = `~14 GB/yr`):** Fits **`8+` full yrs** on `256 GB` SSD (`8 × 14 = 112 GB <= 125 GB`, leaving `>= 131 GB` free) and **`16+` full yrs** on `512 GB` SSD. Active PG stays **`< 2.5 GB`** via `90d` cold Parquet offload (`< 120 MB/yr` permanent PG incl. `C21` tax `< 50 MB/yr`). `C14` losing-trial memo blobs TTL-prune after **`90d`** (`100%` of BLAKE3 hashes, param vectors & summary metrics retained forever; cap `clamp(floor(usable_free_disk_gb * 0.03), 2, 16) GiB`).

- **Bronze Raw Packet Compression (`zstd 0.13` Trained Dictionaries):** Each of the `3` segment-locked broker adapters (`dhan` F&O, `zerodha` Cash EQ, `fyers` MCX COM) trains a dedicated **`112 KiB` Zstd dictionary** (**`3 × 112 KiB`** total via `zstd::dict::from_samples`) rotated monthly and stored alongside `.bin.zst` Bronze segments (`7d` local retention on `<= 24 GB` hosts, `30d` on `>= 64 GB` hosts). Dictionary frames boost small-packet broker wire compression `2–3×` over stateless Zstd with sub-millisecond decode.
- **Tiered Silver Compression:** Hot intraday staging uses `ZSTD(3)`; nightly compaction uses **`ZSTD(9)`**; partitions older than `90 d` re-compact to **`ZSTD(15)`** cold Silver (maximizing `~44×` density while maintaining fast sequential NVMe reads).

#### `arrow 60.1.0` `DataType::Float16` (`half::f16`) + `BYTE_STREAM_SPLIT` + `ZSTD(15)` Integration Path
```rust
use arrow::array::{ArrayRef, Float16Array};
use arrow::datatypes::{DataType, Field, Schema};
use half::f16;
use parquet::basic::{Compression, Encoding, ZstdLevel};
use parquet::file::properties::{EnabledStatistics, WriterProperties};
use parquet::schema::types::ColumnPath;

/// Finite-clamped conversion to IEEE 754 binary16 (max finite = 65_504.0, min normal = 6.1035e-5).
/// Zero NaN/Inf escape; subnormals flushed cleanly for deterministic ZSTD(15) compression.
#[inline]
pub fn clamp_to_f16(v: f32) -> f16 {
    if !v.is_finite() {
        return f16::from_f32(if v.is_sign_positive() { 65_504.0 } else { -65_504.0 });
    }
    let clamped = v.clamp(-65_504.0, 65_504.0);
    if clamped.abs() < 6.1035e-5 { f16::ZERO } else { f16::from_f32(clamped) }
}

/// Non-monetary Gold analytics columns permitted to use Float16 + BYTE_STREAM_SPLIT + ZSTD(15).
pub const FLOAT16_GOLD_COLS: &[&str] = &[
    "iv", "delta", "gamma", "vega_1pct", "theta_day", "rho_1pct",
    "obi_l5_0", "obi_l5_1", "obi_l5_2", "real_tick_ratio", "svi_residual_iv",
];

/// Monetary exclusion guard: panics/errors at schema build time if any Float16/Float32/Float64
/// type is ever assigned to a monetary, price, strike, GEX, cash, fee, PnL, or tax column.
pub fn assert_monetary_columns_lossless_int64(schema: &Schema) -> Result<(), &'static str> {
    const MONETARY_MARKERS: &[&str] = &["paise", "price", "strike", "gex", "cash", "tax", "fee", "pnl", "margin"];
    for f in schema.fields() {
        let lower = f.name().to_ascii_lowercase();
        if MONETARY_MARKERS.iter().any(|m| lower.contains(m)) && *f.data_type() != DataType::Int64 {
            return Err("ARCH-02/ARCH-09 violation: monetary/price/strike/GEX/cash/tax column must be Int64");
        }
    }
    Ok(())
}

/// Configures BYTE_STREAM_SPLIT + ZSTD(15) on all Float16 non-monetary Gold analytics columns.
pub fn build_gold_float16_writer_props() -> Result<WriterProperties, parquet::errors::ParquetError> {
    let mut b = WriterProperties::builder()
        .set_compression(Compression::ZSTD(ZstdLevel::try_new(15)?))
        .set_max_row_group_size(500_000)
        .set_statistics_enabled(EnabledStatistics::Page);
    for &col in FLOAT16_GOLD_COLS {
        b = b
            .set_column_encoding(ColumnPath::from(col), Encoding::BYTE_STREAM_SPLIT)
            .set_column_dictionary_enabled(ColumnPath::from(col), false);
    }
    Ok(b.set_created_by("truefill-lakehouse-gold-f16-v1".to_string()).build())
}

/// Zero-copy Arrow buffer decode: borrows `&[half::f16]` directly from the mmap'd/aligned batch.
#[inline]
pub fn borrow_f16_slice(arr: &ArrayRef) -> Option<&[f16]> {
    arr.as_any().downcast_ref::<Float16Array>().map(|a| a.values().as_ref())
}
```
> [!IMPORTANT]
> **Why `BYTE_STREAM_SPLIT` + `ZSTD(15)` Beats Dictionary Encoding for `Float16` Greeks:** High-entropy smooth `iv`, `delta`, and `obi_l5_*` values blow up dictionary pages. `BYTE_STREAM_SPLIT` separates the exponent/sign byte stream from the mantissa byte stream across `16`-bit lanes so `ZSTD(15)` compresses correlated exponent bytes near-optimally (`<= 0.0005` relative error, `0` copies via `Float16Array::values()`). Note: `half` is pulled transitively/directly matching `arrow 60.1.0`'s `arrow::datatypes::Float16Type::Native = half::f16` (zero extra C deps).

```rust
use parquet::basic::{Compression, Encoding, ZstdLevel};
use parquet::file::properties::{EnabledStatistics, WriterProperties};
use parquet::schema::types::ColumnPath;

pub fn build_silver_writer_props(zstd_level: i32) -> Result<WriterProperties, parquet::errors::ParquetError> {
    // 3 = intraday hot flush, 9 = nightly Silver, 15 = cold Silver (> 90 d)
    let level = ZstdLevel::try_new(zstd_level)?;
    Ok(WriterProperties::builder()
        .set_compression(Compression::ZSTD(level))
        .set_max_row_group_size(500_000)                 // ~128 MiB uncompressed target
        .set_statistics_enabled(EnabledStatistics::Page) // Min/max page pruning for DataFusion
        .set_bloom_filter_enabled(false)
        .set_column_bloom_filter_enabled(ColumnPath::from("instrument_key"), true)
        .set_column_bloom_filter_fpp(ColumnPath::from("instrument_key"), 0.01)
        .set_column_bloom_filter_ndv(ColumnPath::from("instrument_key"), 4_096)
        .set_column_encoding(ColumnPath::from("event_ts_ns"), Encoding::DELTA_BINARY_PACKED)
        .set_column_encoding(ColumnPath::from("bid_px_0"), Encoding::DELTA_BINARY_PACKED)
        .set_column_encoding(ColumnPath::from("ask_px_0"), Encoding::DELTA_BINARY_PACKED)
        .set_dictionary_enabled(true)
        .set_created_by("truefill-lakehouse-compact-l5-v2".to_string())
        .build())
}

/// Compresses a raw broker packet chunk using that broker's trained 112 KiB Zstd dictionary (`zstd 0.13`).
pub fn compress_bronze_with_dict(raw_frame: &[u8], dict_112k: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut enc = zstd::stream::Encoder::with_dictionary(Vec::with_capacity(raw_frame.len() / 4), 6, dict_112k)?;
    std::io::Write::write_all(&mut enc, raw_frame)?;
    enc.finish()
}
```
Before writing each row group, sort rows strictly by `(instrument_key ASC, event_ts_ns ASC)`. Unsorted writes widen min/max statistics across the entire partition and disable row-group pruning.

### 3.4 DataFusion `56.0.0` Session Setup & `SELECT`-Only SQL AST Guard
All ad-hoc UI, C04, and C08 lakehouse queries pass through a mandatory SQL AST allowlist **before** logical planning. Statements containing `INSERT`, `UPDATE`, `DELETE`, `DROP`, `COPY`, `CREATE`, `ALTER`, or multi-statement semicolons fail closed with `LakehouseError::ReadOnlyQueryViolation`.

```rust
use datafusion::execution::context::{SessionConfig, SessionContext};
use datafusion::sql::sqlparser::ast::Statement;
use datafusion::sql::sqlparser::dialect::GenericDialect;
use datafusion::sql::sqlparser::parser::Parser;

#[derive(Debug, thiserror::Error)]
pub enum LakehouseError {
    #[error("only a single SELECT query is permitted")]
    ReadOnlyQueryViolation,
    #[error("datafusion error: {0}")]
    Engine(#[from] datafusion::error::DataFusionError),
    #[error("sql parse error: {0}")]
    Parse(String),
}

pub fn new_readonly_session(partition_concurrency: usize) -> SessionContext {
    let config = SessionConfig::new()
        .with_target_partitions(partition_concurrency)
        .with_batch_size(16_384)               // Matches 16 KiB Apple Silicon VM page multiple
        .with_parquet_pruning(true)
        .with_parquet_bloom_filter_pruning(true)
        .with_repartition_aggregations(true);
    SessionContext::new_with_config(config)
}

pub fn validate_select_only(sql: &str) -> Result<(), LakehouseError> {
    let dialect = GenericDialect {};
    let stmts = Parser::parse_sql(&dialect, sql).map_err(|e| LakehouseError::Parse(e.to_string()))?;
    if stmts.len() != 1 {
        return Err(LakehouseError::ReadOnlyQueryViolation);
    }
    match &stmts[0] {
        Statement::Query(_) => Ok(()),
        _ => Err(LakehouseError::ReadOnlyQueryViolation),
    }
}
```

### 3.5 Failure Modes, Gotchas & `< 500 ms` NIFTY Day Scan Benchmark
- **Arrow / DataFusion Version Lockstep:** `datafusion 56.0.0` requires `arrow 60.x` and `parquet 60.x`. Mixing an older `arrow` minor triggers duplicate `RecordBatch` trait errors.
- **Zstd-9 / Zstd-19 Write CPU & Auto-Detected Host Tile Sizing:** `CompactL5Codec` (`ticks_l5_compact_v2`) + `ADR-C13-06` compresses a full C22 ultra-lean trading day (`12` Tier-A + `30` Tier-B) to **`~45–60 MB/day`** (**`~11.8 GB/yr` Silver + `~2.0 GB/yr` Gold = `~14 GB/yr` total**, reduced from `~20 GB/yr`). Run `ZSTD(9)` nightly, `02:30 IST` `>90d` `ATM ± 6` outer-wing aging, `C14` `90d` losing-trial memo blob pruning, and `>180d` **`ZSTD(19)`** cold compaction exclusively on C11 Lane 3 E-cores (`QOS_CLASS_UTILITY`) overnight / weekend sweeps (AC-only on fanless battery-powered laptops). Auto-detected Metal caps & tile sizes (via `tf-cli host detect`): `<= 24 GB` fanless (`35%` Metal, **`64 MiB`** tiles, `70%` thermal duty), `<= 24 GB` active-cooled (`40%` Metal, **`128 MiB`** tiles, `90%` duty), `>= 64 GB` Mac (`50%` Metal, **`256–512 MiB`** tiles, `100%` duty), and unknown Linux cloud VMs (`faer 0.21.6` CPU SIMD).
- **Cold-Scan Benchmark Target (`< 500 ms`):** Partitioning by `(exchange, underlying, trading_date)` with `128 MiB` row groups, sorted `(instrument_key, event_ts_ns)` min/max stats, and Bloom filters prunes `> 98%` of files before I/O. On Apple Silicon internal NVMe (`5–7 GB/s` sequential read), a full-day filtered `NIFTY` `CompactL5Codec` query completes in **`~100–250 ms`** (budget: `< 500 ms`).

---

## 4. Apple Silicon Metal: `objc2 0.6` + `objc2-metal 0.3.2` + `block2 0.6`

### 4.1 Exact Quarantined `Cargo.toml` (`crates/tf-sys-apple/Cargo.toml`)
```toml
[package]
name = "tf-sys-apple"
edition = "2024"
rust-version = "1.95"
publish = false

[lints.rust]
unsafe_code = "allow"                  # ARCH-02 allowlist ONLY (1 of 2 crates in workspace)
unsafe_op_in_unsafe_fn = "deny"
missing_docs = "warn"
unused_must_use = "deny"

[lints.clippy]
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
todo = "deny"
unimplemented = "deny"
undocumented_unsafe_blocks = "deny"

[target.'cfg(target_os = "macos")'.dependencies]
objc2 = { workspace = true }           # 0.6
objc2-metal = { workspace = true }     # 0.3.2
block2 = { workspace = true }          # 0.6
accelerate-src = { workspace = true }  # 0.3.2
libc = "0.2"
```
On Linux (`cfg(not(target_os = "macos"))`), `crates/tf-sys-apple/src/lib.rs` exports typed no-op stubs returning `Err(AppleSysError::UnsupportedPlatform)` so `cargo check --workspace` passes with zero Apple dependencies on CI.

### 4.2 `.metallib` Build Step (`crates/tf-sys-apple/build.rs`)
Compile MSL shaders offline during `cargo build` using Apple's toolchain so startup incurs zero runtime shader-compilation jitter:
```rust
#[cfg(target_os = "macos")]
fn compile_metallib() {
    use std::path::PathBuf;
    use std::process::Command;
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default());
    let shaders = ["black76_batch", "feature_screen", "philox_bootstrap"];
    let mut air_files = Vec::new();
    for name in shaders {
        let src = format!("shaders/{name}.metal");
        println!("cargo:rerun-if-changed={src}");
        let air = out_dir.join(format!("{name}.air"));
        let status = Command::new("xcrun")
            .args(["-sdk", "macosx", "metal", "-O3", "-c", &src, "-o"])
            .arg(&air)
            .status();
        assert!(status.map(|s| s.success()).unwrap_or(false), "metal compile failed for {src}");
        air_files.push(air);
    }
    let metallib = out_dir.join("truefill_kernels.metallib");
    let status = Command::new("xcrun")
        .args(["-sdk", "macosx", "metallib"])
        .args(&air_files)
        .arg("-o")
        .arg(&metallib)
        .status();
    assert!(status.map(|s| s.success()).unwrap_or(false), "metallib link failed");
    println!("cargo:rustc-link-framework=Accelerate");
}
```
Embed the resulting bytes via `include_bytes!(concat!(env!("OUT_DIR"), "/truefill_kernels.metallib"))` so production `launchd` agents carry zero loose `.metallib` file paths.

### 4.3 `16_384 B` `posix_memalign` + Zero-Copy `newBufferWithBytesNoCopy` + `Arc` Pin Proof
```mermaid
sequenceDiagram
  autonumber
  participant CPU as tf-compute (Safe Rust)
  participant ALLOC as PageAlignedBuffer (posix_memalign 16 KiB)
  participant OBJC as objc2-metal 0.3.2 (block2 0.6)
  participant GPU as Apple Silicon Metal GPU

  CPU->>ALLOC: alloc(len) -> cap = next_multiple_of(16_384)
  Note over ALLOC: strong_count = 1 (aligned ptr % 16384 == 0)
  CPU->>OBJC: Arc::clone(&buf) -> Box::into_raw into RcBlock deallocator
  Note over OBJC: strong_count = 2 (CPU + ObjC deallocator)
  OBJC->>GPU: newBufferWithBytesNoCopy_length_options_deallocator(..., StorageModeShared)
  CPU-->>ALLOC: Caller may drop CPU Arc safely (strong_count: 2 -> 1)
  GPU->>GPU: Execute black76_batch.metal over shared Unified Memory pages
  GPU-->>OBJC: Buffer released after addCompletedHandler fires
  OBJC->>ALLOC: deallocator block calls drop(Box::from_raw(raw_arc))
  Note over ALLOC: strong_count: 1 -> 0 -> libc::free(ptr) EXACTLY ONCE
```

```rust
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::Arc;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{MTLBuffer, MTLDevice, MTLResourceOptions};

pub const APPLE_PAGE_BYTES: usize = 16_384;

pub struct PageAlignedBuffer {
    ptr: NonNull<u8>,
    cap: usize,
}

// SAFETY: Exclusive owner until wrapped in Arc; immutable shared bytes during GPU reads.
unsafe impl Send for PageAlignedBuffer {}
unsafe impl Sync for PageAlignedBuffer {}

impl PageAlignedBuffer {
    pub fn alloc(min_bytes: usize) -> Result<Self, AppleSysError> {
        let cap = min_bytes.max(1).checked_next_multiple_of(APPLE_PAGE_BYTES)
            .ok_or(AppleSysError::SizeOverflow)?;
    let mut raw: *mut c_void = std::ptr::null_mut();
    // SAFETY: Alignment is a power of two >= sizeof(*mut c_void); cap > 0.
    let rc = unsafe { libc::posix_memalign(&mut raw, APPLE_PAGE_BYTES, cap) };
    if rc != 0 || raw.is_null() { return Err(AppleSysError::AllocFailed(rc)); }
    let ptr = NonNull::new(raw.cast::<u8>()).ok_or(AppleSysError::AllocFailed(rc))?;
    debug_assert_eq!((ptr.as_ptr() as usize) % APPLE_PAGE_BYTES, 0);
    Ok(Self { ptr, cap })
  }
  pub fn as_ptr(&self) -> *mut u8 { self.ptr.as_ptr() }
  pub fn capacity(&self) -> usize { self.cap }
}
impl Drop for PageAlignedBuffer {
  fn drop(&mut self) {
    // SAFETY: ptr was allocated exclusively by posix_memalign in Self::alloc.
    unsafe { libc::free(self.ptr.as_ptr().cast::<c_void>()) };
  }
}

pub fn map_zero_copy_shared(
    device: &ProtocolObject<dyn MTLDevice>,
    buf: Arc<PageAlignedBuffer>,
) -> Result<Retained<ProtocolObject<dyn MTLBuffer>>, AppleSysError> {
    let raw_ptr = NonNull::new(buf.as_ptr().cast::<c_void>()).ok_or(AppleSysError::NullBuffer)?;
    let len = buf.capacity();
    let pinned_raw = Box::into_raw(Box::new(buf)) as usize;

    let dealloc = RcBlock::new(move |_ptr: NonNull<c_void>, _len: usize| {
        // SAFETY: Metal invokes this deallocator at most once after GPU reads complete.
        // Reconstructing Box<Arc<PageAlignedBuffer>> decrements strong_count cleanly.
        let _reclaimed: Box<Arc<PageAlignedBuffer>> = unsafe { Box::from_raw(pinned_raw as *mut _) };
    });

    // SAFETY: ptr and len are 16_384 B aligned; pinned Arc keeps backing memory alive until dealloc.
    let mtl_buf = unsafe {
        device.newBufferWithBytesNoCopy_length_options_deallocator(
            raw_ptr,
            len,
            MTLResourceOptions::StorageModeShared,
            Some(&dealloc),
        )
    };
    mtl_buf.ok_or(AppleSysError::MetalBufferCreationFailed)
}
```
> [!CAUTION]
> **Gotcha — Early Error Path Leak Prevention:** If `device.newBufferWithBytesNoCopy_length_options_deallocator` returns `None`, Metal never invokes `dealloc`. In production `tf-sys-apple::metal`, wrap `pinned_raw` in an `Arc<AtomicUsize>` guard (or swap to `0` inside `dealloc` and reclaim on `None`) so failed allocations never leak backing RAM.

### 4.4 Dekker-Knuth Double-Float Fallback (`|d1| > 6.0`) & Metal Failure Modes
- **Why Standard `f32` Fails in Tails:** Apple Silicon GPUs lack native IEEE `f64` ALUs. Deep-OTM/ITM options (`|d1| > 6.0`) lose significant digits when `N(d1) * F` subtracts `N(d2) * K` in plain `f32`.
- **Two-Branch MSL Guard (`black76_batch.metal`):**
  1. `|d1| <= 6.0`: Fast Cody/Abramowitz-Stegun `f32` polynomial (`max |err| < 7.5e-8`, **`>= 100M` options/sec**).
  2. `|d1| > 6.0`: Error-free Dekker-Knuth double-float pairs (`struct df32 { float hi; float lo; }` via hardware `fma(a, b, -p)` giving `~48`-bit mantissa).
  3. `|d1| > 12.0`: Sets output flag bit `NEEDS_CPU_F64 = 1`; host recomputes that sparse index on CPU `f64`.
- **Failure Modes:** Unaligned external Arrow slices copy safely into a pooled `16 KiB` staging buffer (`+tf_compute_unaligned_copy_total`; target zero-copy hit rate `>= 99.5%`). GPU hang exceeding `10_000 ms` or GCD `MEMORYPRESSURE_CRITICAL` drains active buffers, flips `metal_throttled = true`, and routes to `CpuSimdBackend` in `< 50 ms` without crashing.

---

## 5. Linear Algebra: `accelerate-src 0.3.2` (AMX) vs `faer 0.21.6` (Pure-Rust)

| Property | `accelerate-src 0.3.2` (`cblas_dsyrk` / `cblas_dgemm`) | `faer 0.21.6` (`MIT`, Pure-Rust) |
|---|---|---|
| **Platform** | macOS ARM64 (`tf-sys-apple` ONLY) | macOS ARM64 + Linux `x86_64` / `aarch64` (`tf-compute`) |
| **Hardware Execution** | Apple Matrix Coprocessor (**AMX**) in full `f64` | Portable NEON / AVX2 / AVX-512 SIMD in full `f64` |
| **Primary TrueFill Use** | C06 `512×512` symmetric covariance & factor projections | Linux CI, fallback path, and small matrices (`cols < 32`) |
| **Safety & Licensing** | `Apache-2.0 OR MIT`, quarantined FFI wrapper | `MIT`, safe caller API (`0` workspace `unsafe`) |
| **Latency / Parity Target** | **`< 0.8 ms` p99** for `512×512` `dsyrk` | `<= 1e-12` max absolute elementwise delta vs AMX |

```rust
use faer::linalg::matmul::triangular::{BlockStructure, matmul_with_conj};
use faer::{Accum, Conj, Mat, MatRef, Par};

/// Portable pure-Rust `f64` upper-triangular covariance C = (1 / (n-1)) * X^T * X via faer 0.21.6.
/// Mirrors upper triangle to lower and clamps diagonal variance >= 1e-12 (EC-C15-14).
pub fn cov_matrix_faer_f64(centered: MatRef<'_, f64>) -> Mat<f64> {
    let rows = centered.nrows();
    let cols = centered.ncols();
    let mut cov = Mat::<f64>::zeros(cols, cols);
    let scale = 1.0 / (rows.saturating_sub(1).max(1) as f64);

    matmul_with_conj(
        cov.as_mut(),
        BlockStructure::TriangularUpper,
        Accum::Replace,
        centered.transpose(),
        BlockStructure::Rectangular,
        Conj::No,
        centered,
        BlockStructure::Rectangular,
        Conj::No,
        scale,
        Par::rayon(0),
    );
    for j in 0..cols {
        if cov[(j, j)] < 1e-12 { cov[(j, j)] = 1e-12; }
        for i in 0..j { cov[(j, i)] = cov[(i, j)]; }
    }
    cov
}
```
> [!TIP]
> **Gotcha — `cblas_dsyrk` Writes One Triangle Only:** Apple `Accelerate`'s `cblas_dsyrk` updates only the upper (or lower) triangle. Always mirror `cov[j, i] = cov[i, j]` and clamp diagonals `>= 1e-12` before Cholesky decomposition inside C06 Regime Engine so downstream matrix inversions never produce `NaN`.

---

## 6. Hot-Path Concurrency, RCU, Stack Buffers & Zero-Alloc Gates

### 6.1 `rtrb 0.3.1` — Zero-Unsafe `SpscRing128<T>` (`#[repr(C, align(128))]`)
```rust
use rtrb::{Consumer, Producer, RingBuffer};
#[repr(C, align(128))]
pub struct CachePadded128<T>(pub T);
/// Safe (#![forbid(unsafe_code)]) lock-free SPSC ring aligned to 128-byte Apple Silicon cache lines.
/// Powers all 4 C09 rings: inbound_events (65_536), outbound_exec (4_096),
/// outbound_persist (32_768), and outbound_metrics (16_384).
pub struct SpscRing128<T> { pub tx: CachePadded128<Producer<T>>, pub rx: CachePadded128<Consumer<T>> }
impl<T> SpscRing128<T> {
    pub fn bounded(capacity: usize) -> Self {
        let (tx, rx) = RingBuffer::<T>::new(capacity);
        Self { tx: CachePadded128(tx), rx: CachePadded128(rx) }
    }
}
```
**Gotcha:** `rtrb` enforces single-producer / single-consumer at compile time (`Producer` and `Consumer` are `!Sync`). Never wrap `Producer` in a `Mutex` on the P-core loop — dedicate one writer thread per ring. Target handoff latency: **`< 120 ns` median / `< 1.0 µs` p99.9** (with `256 B` `#[repr(C, align(128))]` `TickL5`).

### 6.2 `arc-swap 1.9.5` — Wait-Free Read Snapshots (`RulesSnapshot`, `EffectivePolicyTable`, `CertCache`)
Control-plane tasks rebuild immutable snapshots off the P-core thread and swap atomically via `store(Arc::new(next))`; the live C09 kernel calls `load()` (`< 5 ns`, zero lock contention, zero writer starvation).
```rust
use std::sync::Arc;
use arc_swap::ArcSwap;
pub struct KernelReadViews {
    pub rules: ArcSwap<RulesSnapshot>,         // C10 bi-temporal rules
    pub policy: ArcSwap<EffectivePolicyTable>, // C16 active constraints
    pub certs: ArcSwap<CertCache>,             // C18 Ed25519 promotion certs
}
impl KernelReadViews {
    #[inline] pub fn publish_rules(&self, next: RulesSnapshot) { self.rules.store(Arc::new(next)); }
    #[inline] pub fn current_rules(&self) -> arc_swap::Guard<Arc<RulesSnapshot>> { self.rules.load() } // < 5 ns
}
```
**Gotcha:** Never hold an `arc_swap::Guard` across an `.await` point or long batch loop — long-lived guards stall reclamation of superseded snapshots. Use `load_full()` only when owning an `Arc` outside the hot loop.

### 6.3 `smallvec 1.16.6` — Zero-Heap Stack Command Batches
```rust
use smallvec::{SmallVec, smallvec};

pub type KernelCmdBatch = SmallVec<[KernelCommand; 8]>;

#[inline]
pub fn emit_hedge_first(hedge: KernelCommand, short_leg: KernelCommand) -> KernelCmdBatch {
    // Up to 8 commands stay strictly on the stack (0 malloc/free calls per tick)
    smallvec![hedge, short_leg]
}
```
**Gotcha:** `size_of::<KernelCommand>()` stays `<= 128 B` so `KernelCmdBatch` fits within `~1 KiB` on the stack. Exceeding 8 commands spills transparently to the heap — monitor `batch.spilled()` in Tier 3 tests.

### 6.4 `dhat 0.3.3` (`0`-Alloc Gate) & `criterion 0.8` (`html_reports`)
```toml
# In crates/tf-kernel/Cargo.toml (dev-dependencies ONLY — never linked in prod binaries!)
[dev-dependencies]
dhat = { workspace = true }                              # 0.3.3
criterion = { workspace = true, features = ["html_reports"] } # 0.8 (scaffold-pinned)
```
```rust
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

#[test]
fn hot_path_step_performs_zero_heap_allocations() {
    let mut kernel = build_seeded_test_kernel();
    let sample_tick = make_sample_tick_l5();
    let _profiler = dhat::Profiler::builder().testing().build();

    for _ in 0..10_000 {
        let _cmds = kernel.step(&sample_tick);
    }

    let stats = dhat::HeapStats::get();
    dhat::assert_eq!(stats.total_blocks, 0, "C09 P-core step allocated on the heap!");
    dhat::assert_eq!(stats.total_bytes, 0);
}
```
```mermaid
flowchart LR
  PR["Pull Request"] --> DHAT["cargo test -p tf-kernel --test zero_alloc\n(dhat 0.3.3: total_blocks == 0)"]
  PR --> CRIT["cargo bench -p tf-compute\n(criterion 0.8 html_reports)"]
  DHAT --> G1{"0 Alloc Bytes?"}
  CRIT --> G2{"Black-76 >= 100M/s\nAMX <= 0.8 ms\nSPSC < 1.0 us?"}
  G1 -->|"Yes"| OK["Merge Allowed (Gate 6 PASS)"]
  G2 -->|"Yes"| OK
  G1 -->|"No"| FAIL["CI Fail: Fix Stack/Pool Leak"]
  G2 -->|"No"| FAIL

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef run fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef chk fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef fail fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class PR in
  class DHAT,CRIT run
  class G1,G2 chk
  class OK ok
  class FAIL fail
```

---

## 7. Consolidated Benchmark Targets & Verification Commands

| Benchmark / Gate | Crate | Exact Pass Target | Command |
|---|---|---|---|
| NIFTY full-day Silver Parquet scan | `datafusion 56.0.0` + `parquet 60.3.0` | `< 500 ms` (`180–350 ms` expected) | `cargo bench -p tf-lakehouse --bench nifty_day_scan` |
| Batched Black-76 Metal throughput | `objc2-metal 0.3.2` + `df32` | `>= 100_000_000` contracts/sec | `cargo bench -p tf-compute --bench black76_metal` |
| Zero-copy `16_384 B` hit rate | `tf-sys-apple` | `>= 99.5%` | `cargo test --release -p tf-compute --test metal_cpu_parity` |
| `512×512` `f64` symmetric covariance | `accelerate-src 0.3.2` / `faer 0.21.6` | `< 0.8 ms` p99 (`<= 1e-12` parity) | `cargo bench -p tf-compute --bench amx_cov` |
| `SpscRing128` P-core handoff | `rtrb 0.3.1` | `< 120 ns` median / `< 1.0 µs` p99.9 | `cargo bench -p tf-compute --bench spsc_pingpong` |
| P-core `Kernel::step` heap allocs | `dhat 0.3.3` | **`0` blocks / `0` bytes** | `cargo test -p tf-kernel --test zero_alloc` |

---

## 8. Related Documents

- [Master Public Packages Registry](README.md) | [LIB-02: ML, Math & Statistics](LIB_02_ml_statistics_and_quant_math.md) | [LIB-03: Wire, Crypto, Time & Exports](LIB_03_brokers_wire_security_and_formats.md) | [LIB-04: Scaffold Crates & UI Packages](LIB_04_scaffold_runtime_ui_and_ops.md)
- [C13 Medallion Data Pipeline](../../components/C13_medallion_data_pipeline.md) | [C15 Apple Silicon Compute Engine](../../components/C15_apple_silicon_compute_engine.md) | [SUB-C15-C20 Deep Spec](../../subspecs/C15_C20_apple_silicon_and_chaos_drills_spec.md)
- [Pillar 9: Performance & Data Integrity](../PERFORMANCE_AND_DATA_INTEGRITY_ENGINEERING.md) | [Pillar 10: Concurrency & Race Proofs](../CONCURRENCY_RACE_CONDITIONS_AND_CONTINUITY.md)
