# TrueFill — Master Public Packages & Libraries Registry

[Home](../../../README.md) | [Architecture](../../../ARCHITECTURE.md) | [Pillar 3: Scaffold Guide](../SCAFFOLD_INTEGRATION_GUIDE.md) | [Pillar 4: Rust Ecosystem](../RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Solo-Ops Runbook](../SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md) | [Implementation Plan](../../../implementation_plan/README.md) | [Bead Ledger](../../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)

| Metadata | Value |
|---|---|
| **Document ID** | `LIB-00` (`spec/pillars/libraries/README.md`) |
| **Verification Snapshot** | Live `crates.io`, `npmjs.com`, and `rust-app-scaffold v1.2.3` (commit `6a22eaa`) — December 2026 |
| **Rust Toolchain** | `1.100.1` (`rust-toolchain.toml`), `edition = "2024"`, `resolver = "3"`, `rust-version = "1.95"` |
| **License Policy** | 100% Free Permissive / Weak-Copyleft OSS (`cargo-deny` enforced; zero proprietary runtime fees) |
| **Authoritative Scope** | `106` total `.md` docs (incl. `context/*.md` & `design/paper/README.md`) · `102` Paper screens (`16` pages, `13` UI views, `93` semantic tokens, `20` shared components) · `24` components (`C01..C23 + UI`) · `3` segment-locked live brokers (`Dhan = 1` F&O, `Zerodha = 2` Cash EQ, `Fyers = 3` MCX COM; `Sim = 255`) · `22` workspace `crates/tf-*` (`20` safe + `2` unsafe; single shared pure-Rust feature pipeline in `crates/tf-strategy/src/features.rs`) · `18` migrations (`m0007..m0024`, `120` unique tables) · `93` ADRs · `58` RFCs · `26` races (`RACE-01..RACE-26`) · `14` `ARCH-*` (`ARCH-01..ARCH-14`) · `20` C20 Chaos Drills (`D01..D20`) · `18` external updaters · `~15 GB/yr` live / `~29 GB` 5-yr bootstrap (`<= 45 GB` cap on `256 GB` SSD) · `370` total beads (`298` atomic `< 5 min` tasks) |
| **Companion Deep Guides** | [LIB-01: Lakehouse, Compute & Apple Silicon](LIB_01_lakehouse_compute_and_apple_silicon.md) · [LIB-02: ML, Math & Statistics](LIB_02_ml_statistics_and_quant_math.md) · [LIB-03: Wire, Crypto, Time & Exports](LIB_03_brokers_wire_security_and_formats.md) · [LIB-04: Scaffold Crates & UI Packages](LIB_04_scaffold_runtime_ui_and_ops.md) |

---

## 1. Purpose, Scope, Out of Scope & Verified Preconditions

### 1.1 Plain-English Purpose
TrueFill compiles as a single, zero-Python Rust and TypeScript monorepo layered directly on top of **`rust-app-scaffold v1.2.3`** (commit `6a22eaa`). This document is the **single authoritative registry** for every public Rust crate and npm package added beyond the scaffold baseline. It locks exact verified December 2026 versions, enforces `deny.toml` license and ban gates, documents dual-semver crate isolation, records the `xtask` pregenerated Protobuf decision, and maps all 21 existing `app-*` scaffold crates so zero functionality is ever built twice.

> [!IMPORTANT]
> **Supersedes Earlier Draft Major Lines:** Earlier planning docs ([P03](../SCAFFOLD_INTEGRATION_GUIDE.md), [P04](../RUST_ECOSYSTEM_AND_FEASIBILITY.md), [C15](../../components/C15_apple_silicon_compute_engine.md)) cited pre-refresh major lines (`datafusion 47`, `arrow 55`, `forust-ml 0.4`, `candle 0.9`, `zip 2.6`, `ed25519-dalek 2.1`, `totp-rs 5.7`, `rust_xlsxwriter 0.84`, `tokio-tungstenite 0.26`, `prost 0.13`, `statrs 0.18`, `rand_chacha 0.9`). The live December 2026 crates.io and npmjs.com versions pinned in this registry govern actual `Cargo.toml` and `ui/package.json` implementation.

### 1.2 Scope vs Out of Scope
| In Scope (This Registry) | Out of Scope (Owning Document) |
|---|---|
| Exact verified `Cargo.toml` workspace delta (33 added external crates + `criterion` note) | Per-API integration code, failure modes, and benchmarks (`LIB-01` through `LIB-04`) |
| Exact `ui/package.json` delta (7 scaffold-pinned + 4 new OSS deps) | React 19 UI layout, routes, and PWA caching strategy ([UI Spec](../../components/UI_operator_command_center.md)) |
| `deny.toml` free-OSS allowlist, 6 explicit bans, and MSRV `1.95` / Edition `2024` audit | Internal `crates/tf-*` module APIs ([P08](../CODING_PRACTICES_AND_REPO_STRUCTURE.md)) |
| Zero-duplication reuse table for all 21 `app-*` scaffold crates | Container topology, Envoy egress, and macOS `launchd` plists ([P03](../SCAFFOLD_INTEGRATION_GUIDE.md)) |
| `xtask` pregenerated Protobuf workflow for Fyers TBT feeds | Broker wire packet offsets ([C01 Sub-Spec](../../subspecs/C01_broker_wire_protocols_and_black76_math.md)) |

### 1.3 Verified Preconditions
| ID | Precondition | Verification Source (Dec 2026) | Gate on Failure |
|---|---|---|---|
| `PRE-LIB-01` | Base repository matches `rust-app-scaffold v1.2.3` commit `6a22eaa` with all 21 `app-*` crates intact. | `git rev-parse --short HEAD` (`6a22eaa`) & `cargo metadata` | Stop bootstrap; rebase onto `v1.2.3` |
| `PRE-LIB-02` | Every added Rust crate version exists on `crates.io`, is not yanked, and has `MSRV <= 1.95.0`. | Live `crates.io` API metadata & `cargo-deny` check | Reject upgrade; hold prior verified pin |
| `PRE-LIB-03` | Every added npm package exists on `npmjs.com` under a permissive OSS license with React 19 / Vite 6 peer compatibility. | Live `npmjs.com` registry metadata & `npm ls` | Hard CI failure in `ui/` build |
| `PRE-LIB-04` | `deny.toml` permits only listed free OSS licenses with `wildcards = "deny"` and `unknown-git = "deny"`. | `cargo deny check licenses bans sources advisories` | Block merge immediately |
| `PRE-LIB-05` | All internal `crates/tf-*`, `services/*`, and `bins/*` declare `publish = false`. | `crates/arch-tests` `ARCH-12` metadata walk | Hard CI failure |

### 1.4 Scope Status & Explicit Exclusions (All Planned Capabilities Included in v1)
| Item | Status in v1 | Rationale | Integration Path |
|---|---|---|---|
| `cbor2 = "1.0.6"` (alternative CBOR codec) | Optional drop-in (`ciborium = "0.2.2"` active) | `ciborium` with `cmp_value_rfc8949` already satisfies RFC 8949 canonical AST dedup for C14. | Isolated behind `tf_ledger::cbor_codec` encoder/decoder helper |
| `cargo-mutants` (mutation testing gate) | **Active in v1 CI** | Proves safety-crate test strength beyond line coverage. | Scoped to `tf-oms`, `tf-rms`, `tf-governance`, `tf-constraints`, `tf-tax` (`>= 85%` kill rate) |
| `lopdf` + `pdf-extract` (circular PDF parser) | **Active in v1 (`C10`)** | Pure-Rust extraction of SEBI/NSE/BSE/MCX regulatory circulars across `18` automated updaters (`+4` circular watchers -> `m0024`). | Feeds read-only draft rows into `historical_rule_change_events` & `autonomous_rule_updater_runs` |
| `LinUCB`/Thompson Bandit + `DR-OPE` bootstrapper | **Active in v1 (`C05`/`C17`)** | Pure-Rust closed-loop RL + safety gate alongside `candle-core`/`candle-nn` `CQL`+`IQL`. | `crates/tf-ml` consuming shared `crates/tf-strategy/src/features.rs` |
| `sntpc` (NTP clock-skew probe) | **Active in v1 (`C01`/`C09`/`C19`)** | Enforces `> 250 ms` warn / `> 1,000 ms` hard-block live entry guard (`CLOCK_SKEW_BLOCK`). | Probed every `60 s` inside `market-ingestor` and `tf-cli doctor` |
| Python ML / PyO3 / ONNX Runtime (`ort`) | Excluded (banned in `deny.toml`) | Zero-Python production runtime eliminates feature drift and Conda ops. | Pure-Rust `forust-ml` + `candle-core` + `candle-nn` cover all v1 models |
| `protobuf-src` / system `protoc` in CI | Excluded | `xtask` pregenerated `.rs` files cut clean CI time and drop C++ build tools. | `cargo xtask gen-proto` reruns `prost-build 0.14.6` only when `.proto` changes |
| `burn-tch` / `burn-flex` / CUDA backends | Excluded (banned in `deny.toml`) | Transitive `zip 0.6.6` advisory, `gemm-f16` ARM64 asm failure, Apple-first host. | `ComputeBackend` trait accepts future accelerator crates without editing callers |

---

## 2. Package Architecture & Dual-Semver Isolation Map

```mermaid
flowchart TB
  subgraph SCAFF["rust-app-scaffold v1.2.3 (commit 6a22eaa)"]
    APP["21 app-* Crates\n(tokio 1.55, axum 0.8, sea-orm 2.0,\nndarray 0.17, rand_core 0.6, criterion 0.8)"]
    UI_BASE["ui/ Base Stack\n(react 19.0.0, vite 6.1.0,\ntailwindcss 4.0.6, vitest 5.1.2)"]
  end

  subgraph DELTA["TrueFill Verified Dec 2026 Delta"]
    L1["LIB-01: Lakehouse & Apple Silicon\ndatafusion 56 | arrow 60.1 | parquet 60.3 | zstd 0.13\nobjc2-metal 0.3.2 | accelerate-src | faer 0.21.6\nrtrb 0.3.1 | arc-swap 1.9.5 | smallvec 1.16.6 | dhat"]
    L2["LIB-02: Pure-Rust ML & Statistics\nforust-ml 0.8.1 | candle-core 0.11.1\ncandle-nn 0.11.1 | statrs 0.19.1\nrand_chacha 0.10.1 | libm 0.2"]
    L3["LIB-03: Wire, Crypto, Time & Exports\ntokio-tungstenite 0.30 | prost 0.14.6 | flate2 1.1\nquick-xml 0.37 | zip 9.10.1 | ciborium 0.2.2\nblake3 1.8.9 | ed25519-dalek 3.0 | totp-rs 6.0\njiff 1.1.1 | rust_xlsxwriter 0.107 | csv 1.3 | wiremock"]
    UI_ADD["4 New UI OSS Packages\nopenapi-fetch 0.17.0 | lightweight-charts 5.4.0\n@tanstack/react-virtual 3.15.4 | vite-plugin-pwa 2.0.0"]
  end

  subgraph GATE["Supply-Chain & Safety Gates"]
    DENY["deny.toml\n100% Free OSS | 6 Hard Bans\nwildcards = deny | yanked = deny"]
    ARCH["crates/arch-tests (ARCH-01..14)\n2-Crate unsafe Quarantine\n(tf-sys-apple, tf-shm)"]
  end

  APP --> L1 & L2 & L3
  UI_BASE --> UI_ADD
  L1 & L2 & L3 --> DENY
  L1 & L2 & L3 --> ARCH

  classDef scaff fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef l1 fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef l2 fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef l3 fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef gate fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337

  class APP,UI_BASE scaff
  class L1 l1
  class L2 l2
  class L3 l3
  class GATE,DENY,ARCH gate
```

---

## 3. Complete `Cargo.toml` Workspace Delta (Verified Dec 2026)

Append the block below directly after `rust-app-scaffold v1.2.3`'s pinned `[workspace.dependencies]` entries (`tokio 1.55`, `axum 0.8`, `tower-http 0.6`, `utoipa 6.0`, `reqwest 0.13`, `sea-orm 2.0`, `deadpool-redis 0.23`, `async-nats 0.53`, `ndarray 0.17`, `zeroize 1.9`, `chrono 0.4`, `criterion 0.8`, `proptest 1.6`, `syn 2.0`, `quote 1.0`, `argon2 0.5`, `hmac 0.13`, `sha2 0.11`, `subtle 2.6`). Do **not** duplicate scaffold entries.

```toml
# ---------------------------------------------------------------------------
# TrueFill Verified Workspace Delta (Dec 2026 — crates.io / commit 6a22eaa)
# Append under [workspace.dependencies] AFTER rust-app-scaffold v1.2.3 deps.
# ---------------------------------------------------------------------------

# [LIB-01] Lakehouse, Arrow 60, Parquet & Dict Compression (Apache-2.0 / MIT, MSRV 1.95.0)
datafusion = "56.0.0"
arrow = "60.1.0"            # dedicated Metadata + DataType::Float16 (half::f16)
parquet = { version = "60.3.0", features = ["arrow", "zstd"] } # BYTE_STREAM_SPLIT + ZSTD(15)
zstd = "0.13"               # Trained 3 x 112 KiB/broker Bronze dicts (.bin.zst) + ZSTD(19) cold Silver/Gold (~15 GB/yr live / ~29 GB 5-yr bootstrap, <= 45 GB cap)

# [LIB-01] Apple Silicon Metal & AMX (isolated in crates/tf-sys-apple ONLY)
# Wire these three under [target.'cfg(target_os = "macos")'.dependencies]
objc2 = "0.6"
objc2-metal = "0.3.2"
block2 = "0.6"
accelerate-src = "0.3.2"

# [LIB-01] Portable Linear Algebra, Lock-Free SPSC, RCU & Zero-Alloc Gates
faer = "0.21.6"
rtrb = "0.3.1"
arc-swap = "1.9.5"
smallvec = "1.16.6"
dhat = "0.3.3"              # dev-dependency ONLY: 0-alloc P-core regression gate
# criterion = "0.8" is ALREADY pinned by rust-app-scaffold v1.2.3 (enable features = ["html_reports"] in benches)

# [LIB-02] Pure-Rust ML, Statistics & Deterministic PRNG
forust-ml = "0.8.1"
candle-core = "0.11.1"
candle-nn = "0.11.1"
statrs = "0.19.1"
rand_chacha = "0.10.1"
libm = "0.2"

# [LIB-03] Brokers, WebSockets, Protobuf & Compression
tokio-tungstenite = { version = "0.30.0", features = ["rustls-tls-webpki-roots"] }
prost = "0.14.6"            # Strictly Fyers fyers_tbt.proto ONLY (xtask pregenerated .rs)
prost-build = "0.14.6"      # Invoked ONLY from crates/xtask (never build.rs of tf-brokers)
flate2 = "1.1"

# [LIB-03] Exchange Archives, Streaming XML & Canonical CBOR
quick-xml = "0.37"
zip = { version = "9.10.1", default-features = false, features = ["deflate"] }
ciborium = "0.2.2"          # Optional drop-in alternative: cbor2 = "1.0.6" (not enabled in v1)

# [LIB-03] Hashing, Signatures, TOTP, Timezone, Tax Exports & Mock Servers
blake3 = "1.8.9"
ed25519-dalek = "3.0.0"
totp-rs = { version = "6.0.0", features = ["gen_secret"] }
jiff = "1.1.1"
rust_xlsxwriter = "0.107.0"
csv = "1.3"
wiremock = "0.6.5"          # dev-dependency ONLY: deterministic loopback HTTP/broker mocks
```

### 3.1 Dual-Semver Compatibility Rules (`rand_core` & Transitive Isolation)
Cargo resolves distinct semver-incompatible majors side-by-side cleanly **provided no public crate boundary exposes the foreign trait type**. TrueFill enforces exact isolation:

| Dual-Semver Pair | Scaffold Line | TrueFill Delta Line | Exact Isolation Guarantee |
|---|---|---|---|
| `rand_core` | `0.6.x` (via `argon2 0.5` / scaffold auth deps) | `0.9.x`+ (via `ed25519-dalek 3.0.0` & `rand_chacha 0.10.1`) | `tf-core`, `tf-kernel`, and `tf-governance` expose **only** `u64` seeds, `[u8; 32]` keys, and `[u8; 64]` signatures — never `rand_core::RngCore` or `CryptoRng` across crate boundaries. |
| `arrow` / `parquet` | Not in scaffold | `arrow 60.1.0` / `parquet 60.3.0` locked with `datafusion 56.0.0` | **Single** `arrow` major enforced in `tf-lakehouse`; never mix `arrow 55` with `datafusion 56`. |
| `chrono` / `jiff` | `chrono 0.4` (via `sea-orm 2.0` timestamps) | `jiff 1.1.1` (bundled IANA TZDB + strict US-DST parser) | All market calendar & MCX US-DST calls sit behind `tf-core::time`; conversion helpers accept/return `i64` Unix ns / `TradingDate(i32)`. |
| `zip` | Not in scaffold (`burn-tch`'s `zip 0.6.6` is banned) | `zip 9.10.1` (`default-features = false, features = ["deflate"]`) | Only `tf-lakehouse` / `tf-rules` parse `.spn.zip` and Bhavcopy ZIP archives; zero `bzip2`/`aes` C deps enabled. |

---

## 4. Complete `ui/package.json` Delta (React 19 + Vite 6)

Keep all 7 verified `rust-app-scaffold v1.2.3` UI dependencies untouched and add **only 4 new free-OSS npm packages**:

| Package | Version | Status | License | TrueFill Role |
|---|---|---|---|---|
| `react` | `19.0.0` | Existing (scaffold) | `MIT` | Core Operator Command Center SPA runtime |
| `vite` | `6.1.0` | Existing (scaffold) | `MIT` | Fast HMR dev server & production ES bundler |
| `tailwindcss` | `4.0.6` | Existing (scaffold) | `MIT` | Utility-first dark-mode trading desk styling |
| `@radix-ui/*` | Scaffold-pinned | Existing (scaffold) | `MIT` | Accessible dialogs, TOTP modals, kill-switch confirmation drawers |
| `lucide-react` | `0.577.0` | Existing (scaffold) | `ISC` | Crisp vector status, broker, and order-action icons |
| `openapi-typescript` | `7.6.1` | Existing (scaffold) | `MIT` | Generates `ui/src/api/schema.d.ts` from `docs/openapi/truefill.v1.json` |
| `vitest` | `5.1.2` | Existing (scaffold) | `MIT` | Unit & component test runner inside `ui/` |
| **`openapi-fetch`** | **`0.17.0`** | **NEW (1/4)** | `MIT` | Zero-overhead typed REST client binding `schema.d.ts` to `api-gateway` |
| **`lightweight-charts`** | **`5.4.0`** | **NEW (2/4)** | `Apache-2.0` | Canvas-rendered OHLC, option payoff, equity curve, and fill markers |
| **`@tanstack/react-virtual`** | **`3.15.4`** | **NEW (3/4)** | `MIT` | Virtualized rendering of `10k+` L5 ticks, orders, and ledger rows at `60 fps` |
| **`vite-plugin-pwa`** | **`2.0.0`** | **NEW (4/4)** | `MIT` | Offline shell manifest & `NetworkOnly` trading/kill-route Service Worker |

```json
{
  "dependencies": {
    "openapi-fetch": "0.17.0",
    "lightweight-charts": "5.4.0",
    "@tanstack/react-virtual": "3.15.4"
  },
  "devDependencies": {
    "vite-plugin-pwa": "2.0.0"
  }
}
```

> [!TIP]
> **Zero State-Library Bloat:** TrueFill intentionally omits Redux, Zustand, and heavy table suites. Live WebSocket frames (`150 ms` conflated `/ws/v1/stream`) update React 19 refs + `@tanstack/react-virtual` row windows directly while REST queries run through `openapi-fetch 0.17.0`. See [LIB-04](LIB_04_scaffold_runtime_ui_and_ops.md) for full wiring.

---

## 5. `deny.toml` License, Ban Matrix & MSRV `1.95` / Edition `2024` Audit

### 5.1 Complete `deny.toml` Policy (Inherited + 6 Hard Bans)
```toml
[advisories]
yanked = "deny"

[licenses]
allow = [
  "MIT",
  "Apache-2.0",
  "Apache-2.0 WITH LLVM-exception",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "ISC",
  "Zlib",
  "BSL-1.0",
  "Unicode-3.0",
  "CC0-1.0",
  "CDLA-Permissive-2.0",
  "MPL-2.0",
]

[bans]
wildcards = "deny"
allow-wildcard-paths = true   # Requires `publish = false` on every internal crate/service/bin
multiple-versions = "warn"    # Permits isolated rand_core 0.6 / 0.9+ dual-semver pairs
deny = [
  { name = "openssl-sys", reason = "Use pure-Rust rustls across reqwest 0.13 and tokio-tungstenite 0.30.0" },
  { name = "burn-tch", reason = "Pulls legacy zip 0.6.6 advisory and libtorch C++ dynamic-link friction" },
  { name = "burn-flex", reason = "gemm-f16 ARM64 inline-asm build failure on Apple Silicon" },
  { name = "gemm-f16", reason = "ARM64 inline-asm instability; replaced by faer 0.21.6 + Accelerate AMX" },
  { name = "ort", reason = "Zero ONNX C++ runtime; use pure-Rust forust-ml 0.8.1 + candle-core/nn 0.11.1" },
  { name = "pyo3", reason = "Zero Python interpreter allowed anywhere in live, research, ML, or tax binaries" },
]

[sources]
unknown-registry = "deny"
unknown-git = "deny"
```

### 5.2 Complete 33-Crate License, Platform, MSRV `1.95` & Edition Matrix
| Crate | Pinned Version | License (`deny.toml`) | MSRV / Rust `1.95` | Platform Scope | Owning Guide |
|---|---|---|---|---|---|
| `datafusion` | `56.0.0` | `Apache-2.0` (PASS) | `1.95.0` (Exact) | macOS ARM64 + Linux | [LIB-01](LIB_01_lakehouse_compute_and_apple_silicon.md) |
| `arrow` | `60.1.0` | `Apache-2.0` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-01](LIB_01_lakehouse_compute_and_apple_silicon.md) |
| `parquet` | `60.3.0` | `Apache-2.0` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-01](LIB_01_lakehouse_compute_and_apple_silicon.md) |
| `zstd` | `0.13` | `MIT` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-01](LIB_01_lakehouse_compute_and_apple_silicon.md) |
| `objc2` | `0.6` | `MIT` (PASS) | `<= 1.95` (PASS) | macOS `tf-sys-apple` | [LIB-01](LIB_01_lakehouse_compute_and_apple_silicon.md) |
| `objc2-metal` | `0.3.2` | `MIT` (PASS) | `<= 1.95` (PASS) | macOS `tf-sys-apple` | [LIB-01](LIB_01_lakehouse_compute_and_apple_silicon.md) |
| `block2` | `0.6` | `MIT` (PASS) | `<= 1.95` (PASS) | macOS `tf-sys-apple` | [LIB-01](LIB_01_lakehouse_compute_and_apple_silicon.md) |
| `accelerate-src` | `0.3.2` | `Apache-2.0 OR MIT` (PASS) | `<= 1.95` (PASS) | macOS `tf-sys-apple` | [LIB-01](LIB_01_lakehouse_compute_and_apple_silicon.md) |
| `faer` | `0.21.6` | `MIT` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-01](LIB_01_lakehouse_compute_and_apple_silicon.md) |
| `rtrb` | `0.3.1` | `MIT OR Apache-2.0` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-01](LIB_01_lakehouse_compute_and_apple_silicon.md) |
| `arc-swap` | `1.9.5` | `MIT OR Apache-2.0` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-01](LIB_01_lakehouse_compute_and_apple_silicon.md) |
| `smallvec` | `1.16.6` | `MIT OR Apache-2.0` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-01](LIB_01_lakehouse_compute_and_apple_silicon.md) |
| `dhat` | `0.3.3` | `MIT OR Apache-2.0` (PASS) | `<= 1.95` (PASS) | Dev-only gate | [LIB-01](LIB_01_lakehouse_compute_and_apple_silicon.md) |
| `forust-ml` | `0.8.1` | `MIT` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-02](LIB_02_ml_statistics_and_quant_math.md) |
| `candle-core` | `0.11.1` | `MIT OR Apache-2.0` (PASS) | `<= 1.95` (PASS) | Metal (macOS) / CPU | [LIB-02](LIB_02_ml_statistics_and_quant_math.md) |
| `candle-nn` | `0.11.1` | `MIT OR Apache-2.0` (PASS) | `<= 1.95` (PASS) | Metal (macOS) / CPU | [LIB-02](LIB_02_ml_statistics_and_quant_math.md) |
| `statrs` | `0.19.1` | `MIT` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-02](LIB_02_ml_statistics_and_quant_math.md) |
| `rand_chacha` | `0.10.1` | `MIT OR Apache-2.0` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-02](LIB_02_ml_statistics_and_quant_math.md) |
| `libm` | `0.2` | `MIT OR Apache-2.0` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-02](LIB_02_ml_statistics_and_quant_math.md) |
| `tokio-tungstenite` | `0.30.0` | `MIT` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-03](LIB_03_brokers_wire_security_and_formats.md) |
| `prost` | `0.14.6` | `Apache-2.0` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-03](LIB_03_brokers_wire_security_and_formats.md) |
| `prost-build` | `0.14.6` | `Apache-2.0` (PASS) | `<= 1.95` (PASS) | `crates/xtask` only | [LIB-03](LIB_03_brokers_wire_security_and_formats.md) |
| `flate2` | `1.1` | `MIT OR Apache-2.0` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-03](LIB_03_brokers_wire_security_and_formats.md) |
| `quick-xml` | `0.37` | `MIT` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-03](LIB_03_brokers_wire_security_and_formats.md) |
| `zip` | `9.10.1` | `MIT` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-03](LIB_03_brokers_wire_security_and_formats.md) |
| `ciborium` | `0.2.2` | `Apache-2.0` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-03](LIB_03_brokers_wire_security_and_formats.md) |
| `blake3` | `1.8.9` | `CC0-1.0 OR Apache-2.0` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-03](LIB_03_brokers_wire_security_and_formats.md) |
| `ed25519-dalek` | `3.0.0` | `BSD-3-Clause` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-03](LIB_03_brokers_wire_security_and_formats.md) |
| `totp-rs` | `6.0.0` | `MIT` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-03](LIB_03_brokers_wire_security_and_formats.md) |
| `jiff` | `1.1.1` | `Unlicense OR MIT` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-03](LIB_03_brokers_wire_security_and_formats.md) |
| `rust_xlsxwriter` | `0.107.0` | `MIT OR Apache-2.0` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-03](LIB_03_brokers_wire_security_and_formats.md) |
| `csv` | `1.3` | `Unlicense OR MIT` (PASS) | `<= 1.95` (PASS) | macOS ARM64 + Linux | [LIB-03](LIB_03_brokers_wire_security_and_formats.md) |
| `wiremock` | `0.6.5` | `MIT OR Apache-2.0` (PASS) | `<= 1.95` (PASS) | Dev-only mock server | [LIB-03](LIB_03_brokers_wire_security_and_formats.md) |

---

## 6. `xtask` Pregenerated Protobuf Decision (Zero `protoc` in Normal Builds)

Broker feed schemas such as Fyers `fyers_tbt.proto` change rarely (quarterly at most). Running `prost-build` inside `crates/tf-brokers/build.rs` would force every developer laptop, Docker builder, and GitHub Actions runner to install C++ `protoc` or compile `protobuf-src` from scratch.

```mermaid
flowchart LR
  subgraph RARE["Rare Schema Update (Operator Only)"]
    PROTO["crates/tf-brokers/proto/\nfyers_tbt.proto"] --> XTASK["cargo xtask gen-proto\n(runs prost-build 0.14.6)"]
    XTASK --> GEN["Committed Generated Rust\ncrates/tf-brokers/src/proto_gen/*.rs"]
  end

  subgraph NORM["Every Normal Dev & CI Build (Zero C++ protoc)"]
    GEN --> PROST["prost = 0.14.6 (Pure Rust)\nCompiles in tf-brokers (< 1 s)"]
    PROST --> BIN["market-ingestor & trading-engine\n(Identical ARM64 + Linux Builds)"]
  end

  subgraph CHECK["CI Drift Guard"]
    DIFF["xtask check-proto-header\nChecks SHA-256 of .proto\nvs proto_gen/.proto.sha256"]
  end

  PROTO -. "verified on PR" .-> DIFF
  GEN -. "verified on PR" .-> DIFF

  classDef rare fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef norm fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef chk fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a

  class PROTO,XTASK,GEN rare
  class PROST,BIN norm
  class DIFF chk
```

**Operational Rules:**
1. **`prost-build = "0.14.6"`** lives **only** under `crates/xtask/Cargo.toml` — never in `crates/tf-brokers/Cargo.toml`.
2. When Fyers updates `fyers_tbt.proto`, the operator runs `cargo xtask gen-proto` once locally, reviews the diff in `crates/tf-brokers/src/proto_gen/`, updates `proto_gen/.proto.sha256`, and commits both files together.
3. Normal `cargo build`, `cargo test`, and Docker `rust:1.100-slim-bookworm` builds require **zero `protoc` binary** and **zero `protobuf-src` C++ compilation**, saving `2–4 min` per clean image build.
4. `crates/arch-tests` verifies `proto_gen/.proto.sha256` matches the vendored `.proto` file SHA-256 on every pull request so stale generated decoders cannot slip through.

---

## 7. Zero-Duplication Reuse Summary — All 21 Scaffold `app-*` Crates

Full API patterns for each crate live in [LIB-04: Scaffold Crates & UI Packages](LIB_04_scaffold_runtime_ui_and_ops.md). Never add a duplicate external crate when a scaffold `app-*` crate already provides the capability.

| # | Scaffold Crate | Action | Capability Reused (Do NOT Re-Add External Dup) | Primary TrueFill Consumers |
|---|---|---|---|---|
| 1 | `app-core` | Reuse As-Is | `AppError`, request/correlation IDs, pagination | All `services/*` (`tf-core` owns money types) |
| 2 | `app-config` | Reuse As-Is | `figment 0.10` layered TOML + env validation | All 9 production binaries |
| 3 | `app-telemetry` | Reuse As-Is | `tracing 0.1`, `metrics 0.25`, `opentelemetry 0.33`, OTLP `:4318` | All 9 production binaries |
| 4 | `app-pools` | Reuse As-Is | Bounded PG17, Valkey 8, NATS, `reqwest 0.13` (`rustls`) pools | `ARCH-05` enforced everywhere |
| 5 | `app-secrets` | Wrap | OpenBao KV v2 + Transit Ed25519 + lease renewer | `tf-brokers`, `tf-governance` |
| 6 | `app-db` | Reuse As-Is | `sea-orm 2.0` managers & tx helpers (4 SQL RBAC roles) | `api-gateway`, `event-worker`, `migrator` |
| 7 | `app-migrations` | Extend at Anchor | Reversible `m0001..m0006` + TrueFill `m0007..m0024` (18 migrations, 120 unique tables) | `services/migrator` |
| 8 | `app-cache` | Reuse As-Is | `deadpool-redis 0.23` RESP3 typed Valkey client | All `tf:*` keys & kill-state mirrors |
| 9 | `app-events` | Reuse As-Is | `async-nats 0.53` Core + JetStream stream setup | 7 NATS streams (`tf.*`) |
| 10 | `app-http` | Reuse As-Is | `axum 0.8`, `tower-http 0.6`, `utoipa 6.0`, `observe_router` | `api-gateway`, `ml-service`, `/oob-kill/trip` |
| 11 | `app-ml` | Wrap | Model registry DTOs & scaffold-pinned `ndarray 0.17` | `tf-ml`, `services/ml-service` |
| 12 | `app-jobs` | Extend In-Place | `SKIP LOCKED`, fenced `lease_token`, DAGs, Lanes 1–3, DLQ | C11 (`event-worker`, `research-worker`) |
| 13 | `app-auth` | Reuse As-Is | `argon2 0.5`, session JWT, single-use RFC 6238 TOTP | C16, C18, C19 re-arm, C21 FY lock |
| 14 | `app-storage` | Reuse As-Is | Checksummed manifest, auto-detected `infra/.env.host-auto` & pluggable `rclone` remotes (`usb_vault_crypt`, optional `gdrive_ultra_crypt`) | C13 cold backups & offline portable switch |
| 15 | `app-notify` | Extend In-Place | `RedactedText` 8-class scrubber, P0 direct-fire, Telegram 2-way | C12 alert router |
| 16 | `app-llm` | Extend In-Place | Keyless loopback `openai_compatible` client (`Splash`/`oMLX`, primary `$0` path, `ADR-C15-05`) + legacy Ollama (`--profile llm`) + pure-Rust `off` mode | C04 hypotheses, C08 post-mortems, C10 rule parsing |
| 17 | `app-io` | Reuse As-Is | Streaming RFC 4180 CSV / JSON / ZIP helpers | C21 8-file CA pack, C08 exports |
| 18 | `app-audit` | Reuse As-Is | Hash-chained immutable operator audit trail | C16, C18, C19, C21 state transitions |
| 19 | `app-webhooks` | Reuse As-Is | `hmac 0.13` + `sha2 0.11` + `subtle 2.6` (`±30 s` replay guard) | C02 TradingView / Chartink ingress |
| 20 | `app-resilience` | Reuse As-Is | Circuit breakers & jittered read-only retries | Read-only REST calls (never orders) |
| 21 | `app-testkit` | Reuse As-Is | Ephemeral PG/Valkey/NATS/OpenBao test harnesses | Tier 4 tests & C20 chaos runner |

---

## 8. Verification Gate & Maintenance Workflow

```mermaid
flowchart LR
  ADD["Update Version Pin in\nCargo.toml or ui/package.json"] --> DENY["cargo deny check\n(licenses, bans, yanked, sources)"]
  DENY --> ARCH["cargo test -p arch-tests\n(ARCH-01..14 + proto SHA-256)"]
  ARCH --> DUAL["Dual-OS Build & Parity\nmacOS ARM64 + Linux x86_64"]
  DUAL --> LOCK["Commit Cargo.lock + package-lock.json\n(Hashed into C09 kernel_version)"]

  classDef step fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef gate fill:#ffe4e6,stroke:#be123c,stroke-width:1.5px,color:#881337
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d

  class ADD step
  class DENY,ARCH gate
  class DUAL,LOCK ok
```

Before promoting any dependency upgrade into `main`, execute:
```bash
cargo deny check all
cargo test -p arch-tests
cargo xtask check-proto-header
npm --prefix ui audit --omit=dev && npm --prefix ui test -- --run
```

---

## 9. Related Documents

- **Ops Tooling & Pluggable Storage (`LIB-04`):** Auto-detected single-host Compose env file (`infra/.env.host-auto`, generated by `crates/tf-compute::host_probe` / `tf-cli host detect`, `Docker RAM = clamp(round(total_ram_gb * 0.22), 3 GB, 16 GB)`, `TF_LOCAL_AI_ENGINE_MODE = auto` probing host-native `Splash`/`oMLX` on `127.0.0.1:8000` with optional legacy Ollama fallback and pure-Rust `off` mode) and zero-lock-in `rclone crypt` remotes (`usb_vault_crypt` at `/Volumes/TrueFillVault`, and optional `gdrive_ultra_crypt`) for offline portable machine switching (`tf-cli portable export/import`) are documented in [LIB-04](LIB_04_scaffold_runtime_ui_and_ops.md).
- **Library Deep Guides:** [LIB-01: Lakehouse, Compute & Apple Silicon](LIB_01_lakehouse_compute_and_apple_silicon.md) | [LIB-02: ML, Math & Statistics](LIB_02_ml_statistics_and_quant_math.md) | [LIB-03: Wire, Crypto, Time & Exports](LIB_03_brokers_wire_security_and_formats.md) | [LIB-04: Scaffold Crates & UI Packages](LIB_04_scaffold_runtime_ui_and_ops.md)
- **Operations & Recovery:** [Solo-Ops Runbook & Disaster Recovery](../SOLO_OPS_RUNBOOK_AND_DISASTER_RECOVERY.md)
- **Ecosystem & Scaffold Pillars:** [Pillar 4: Rust Ecosystem & Feasibility](../RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Pillar 3: Scaffold Integration Guide](../SCAFFOLD_INTEGRATION_GUIDE.md)
- **Master Wiki & Plan:** [README](../../../README.md) | [ARCHITECTURE](../../../ARCHITECTURE.md) | [Implementation Plan](../../../implementation_plan/README.md) | [Bead Dependency Ledger](../../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
