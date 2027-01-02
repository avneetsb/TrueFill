# LIB-02 — Deep Integration Guide: ML, Statistics & Quant Math

[Home](../../../README.md) | [Libraries Index](README.md) | [Pillar 4: Rust Ecosystem](../RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [Coding Practices](../CODING_PRACTICES_AND_REPO_STRUCTURE.md) | [Bead Dependency Ledger](../../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)

| Metadata | Value |
|---|---|
| **Guide ID** | `LIB-02` |
| **Scope** | Pure-Rust GBDT, Apple Metal **`CQL`+`IQL` Offline RL**, **`LinUCB`/Thompson Contextual Bandit + `DR-OPE` Bootstrapper**, Shared `crates/tf-strategy/src/features.rs`, N-D Arrays, Distributions, Deterministic PRNG, Pure-Rust `libm`, Property Testing |
| **Target Crates** | `crates/tf-ml`, `crates/tf-regime`, `crates/tf-black76`, `crates/tf-kernel`, `crates/tf-oms`, `crates/tf-constraints`, `crates/tf-tax`, `services/ml-service` |
| **Related Components** | [C01](../../components/C01_broker_gateway_market_data.md) \| [C02](../../components/C02_oms_l5_simulator.md) \| [C04](../../components/C04_automated_strategy_discovery.md) \| [C05](../../components/C05_strategy_ml_runtime_management.md) \| [C06](../../components/C06_market_regime_engine.md) \| [C08](../../components/C08_decision_ledger_post_exit_rl.md) \| [C09](../../components/C09_unified_deterministic_kernel.md) \| [C15](../../components/C15_apple_silicon_compute_engine.md) \| [C16](../../components/C16_user_constraints_policy_engine.md) \| [C21](../../components/C21_indian_itr_tax_accounting.md) |
| **Workspace Policy** | `#![forbid(unsafe_code)]`, `ARCH-01` (determinism), `ARCH-09` (float-free money), `ARCH-11` (no `Paise` in Metal), `ARCH-12` (`cargo deny`), Zero Python |
| **Pin Notice** | Pins below (`forust-ml 0.8.1`, `candle-* 0.11.1`, `statrs 0.19.1`, `rand_chacha 0.10.1`) supersede earlier Pillar 4 baseline notes (`0.4`, `0.9`, `0.18`, `0.9`). |

---

## 0. Architecture Map — Zero-Python ML, Statistics & Determinism Stack

```mermaid
flowchart LR
  subgraph DATA["Scaffold & Feature Bridge"]
    ND["ndarray 0.17\n(scaffold-pinned from app-ml)"]
    C08["C08 Parquet Gold Store\n(64D state_vec, >= 98% cov)"]
  end
  subgraph TRAIN["Offline Training (services/ml-service)"]
    FM["forust-ml 0.8.1 (MIT)\nGradientBooster + Matrix\nSquared / Log / Quantile Loss"]
    CN["candle-core + candle-nn 0.11.1\nCQL MLP 64->128->128->6\n(Metal macOS / CPU Linux)"]
  end
  subgraph HOT["Deterministic Live & Replay Path (0 Alloc)"]
    FT["crates/tf-ml FlatTreeNode\n16B align(16), < 250 us p99\nmissing_goes_left parity"]
    ST["statrs 0.19.1\nStudent-t (C06 HMM) +\nNormal CDF/Inv (Black-76, DSR)"]
    LM["libm 0.2 (pure Rust)\n0 ULP macOS/Linux drift"]
    RC["rand_chacha 0.10.1\n4-Stream ChaCha8Rng\n(word_pos checkpoint)"]
  end
  subgraph VER["Property Verification"]
    PT["proptest 1.6\nBlack-76, 11-State FSM,\nStrictest-Wins, i128, FIFO"]
  end
  C08 --> ND --> FM & CN
  FM -->|"JSON -> BFS compile"| FT
  CN -->|"parity < 1e-4 vs CPU"| FT
  ST --> LM
  FT & LM & RC --> PT

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ml fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef kern fill:#dcfce7,stroke:#15803d,stroke-width:1.5px,color:#14532d
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class ND,C08 in
  class FM,CN ml
  class FT,LM,RC kern
  class ST neutral
  class PT gate
```

---

## 1. `forust-ml = "0.8.1"` (`MIT`) — Histogram GBDT to `16 B` Zero-Alloc `FlatTreeNode`

```toml
# services/ml-service/Cargo.toml (offline training only — never linked into tf-kernel)
[dependencies]
forust-ml  = { version = "0.8.1", default-features = false }
ndarray    = "0.17"
serde      = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
blake3     = "1.8.9"
```

### 1.1 Training, `Matrix::new` Column-Major Trap & JSON Export

> **Critical Layout Trap:** `forust_ml::Matrix::new(&data, nrows, ncols)` expects **column-major (Fortran order)** flat storage where column `j` occupies `data[j * nrows .. (j + 1) * nrows]`. Passing row-major C-order slices silently scrambles every split without returning an error.

```rust
use forust_ml::{GradientBooster, Matrix, ObjectiveType};

pub fn train_meta_and_quantile(
    x_col_major: &[f64], nrows: usize, ncols: usize,
    y_meta: &[f64], y_mae_bps: &[f64], out_dir: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(ncols, 64);
    let x = Matrix::new(x_col_major, nrows, ncols);

    let mut meta = GradientBooster::default()
        .set_objective_type(ObjectiveType::LogLoss)
        .set_iterations(500).set_learning_rate(0.05)
        .set_max_depth(6).set_l2(1.0).set_subsample(0.8);
    meta.fit_unweighted(&x, y_meta, None)?;
    meta.save_booster(&out_dir.join("meta_logloss.json").to_string_lossy())?;

    let mut mae_q75 = GradientBooster::default()
        .set_objective_type(ObjectiveType::QuantileLoss { quantile: Some(0.75) })
        .set_iterations(500).set_learning_rate(0.05).set_max_depth(6).set_l2(1.0);
    mae_q75.fit_unweighted(&x, y_mae_bps, None)?;
    mae_q75.save_booster(&out_dir.join("mae_q75.json").to_string_lossy())?;

    let reloaded = GradientBooster::load_booster(&out_dir.join("meta_logloss.json").to_string_lossy())?;
    let _preds = reloaded.predict(&x, false);
    Ok(())
}
```

Use `ObjectiveType::SquaredLoss` for continuous expected-return baselines (bps regression).

### 1.2 Compiler into `16 B #[repr(C, align(16))] FlatTreeNode` (`crates/tf-ml`)

```rust
#[repr(C, align(16))] // 8 nodes per 128 B Apple Silicon cache line; 0 unsafe, 0 heap alloc
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlatTreeNode {
    pub split_value: f32,      // Internal: threshold; Leaf (feature_idx == u16::MAX): score
    pub left_child: u32,       // Index into flat nodes slice
    pub right_child: u32,      // Index into flat nodes slice
    pub feature_idx: u16,      // 0..64 internal; u16::MAX sentinel marks leaf
    pub missing_goes_left: u8, // 1 = NaN routes left_child, 0 = NaN routes right_child
    pub _pad: u8,              // Strictly 0x00 for deterministic BLAKE3 ml_model_hash
}

const _: () = assert!(core::mem::size_of::<FlatTreeNode>() == 16);
const _: () = assert!(core::mem::align_of::<FlatTreeNode>() == 16);

#[inline(always)]
pub fn eval_ensemble(nodes: &[FlatTreeNode], roots: &[u32], base: f32, x: &[f32; 64]) -> f32 {
    let mut acc = base;
    for &root in roots {
        let mut idx = root as usize;
        loop {
            let n = nodes[idx];
            if n.feature_idx == u16::MAX { acc += n.split_value; break; }
            let v = x[n.feature_idx as usize];
            let left = if v.is_nan() { n.missing_goes_left != 0 } else { v < n.split_value };
            idx = if left { n.left_child } else { n.right_child } as usize;
        }
    }
    acc
}
```

- **Exact `missing_goes_left` NaN Parity:** Because `NaN < split_value` evaluates to `false`, omitting `if v.is_nan()` silently routes every missing feature right even when `forust-ml` learned `missing_goes_left = true`. CI checks `1_000` NaN-injected fixtures asserting `abs(eval_ensemble - forust_predict) <= 1e-5`, and load-time validation enforces `child > idx && child < nodes.len()` and `feature_idx < 64` (zero cycles, zero OOB panics).
- **Custom Survival Objective / `candle-nn` Fallback:** `forust-ml 0.8.1` lacks a native Cox partial-likelihood objective. Either expand trades into discrete horizon windows (`1..=10` bars) trained with `ObjectiveType::LogLoss` for hazard probability `h_t`, OR train a discrete-time survival MLP directly in `candle-nn 0.11.1` on Metal GPU — zero Python or C++ LightGBM.

| Failure Mode / Benchmark | Root Cause / Profile | Fix / Measured Result |
|---|---|---|
| AUC stuck near `~0.50` | Row-major slice passed to `Matrix::new` | Explicit Fortran transpose via `rows_to_forust_col_major` |
| NaN drift vs `forust-ml` | Skipped `missing_goes_left` check | Branch on `v.is_nan()` using JSON `missing_node == left_child` |
| Unstable `ml_model_hash` | Uninitialized `_pad` or `-0.0_f32` | Force `_pad = 0x00`; normalize `-0.0` to `+0.0` before BLAKE3 |
| **Inference (`500` trees × depth `6`)** | `~28_000` nodes = `448 KiB` (M-series `16 MiB` L2) | **`40–120 µs` p99**, `0` allocs (under C05 `< 250 µs` budget) |

---

## 2. `candle-core = "0.11.1"` + `candle-nn = "0.11.1"` (`MIT OR Apache-2.0`) — Metal **`CQL`+`IQL`** & Pure-Rust **`LinUCB`/Thompson + `DR-OPE`**

### 2.0 3-Loop Closed-Loop RL Integration Path (`m0023`, `ADR-C05-04`, `ADR-C17-04`)
- **Single Shared Feature Pipeline:** All offline training and live inference call `crates/tf-strategy/src/features.rs` (`max_abs_delta <= 1e-12` parity; `feature_schema_hash` pinned in `rl_replay_manifests`).
- **`CQL` + `IQL` Offline RL (`candle-core 0.11.1` / `candle-nn 0.11.1`):** Trains over weighted replay buffer (`LIVE = 1.00`, `PAPER = 0.65`, `JOURNAL_CF = 0.40`, mandatory `skipped_fraction_bps >= 500`) using `r = net_ret_bps - 0.50*mae_bps - 0.25*max(0, regret_bps) - 0.30*cvar_tail_penalty_bps` on Metal GPU (`< 400 ms`/1M epoch) with deterministic CPU parity check (`< 1e-4`).
- **Pure-Rust `LinUCB` / Thompson Contextual Bandit (`crates/tf-ml::bandit`):** Maintains ridge-regularized covariance matrices (`faer 0.21.6` / `ndarray 0.17`) + `rand_chacha 0.10.1` posterior sampling for bounded parameter/sleeve weighting strictly inside C18-approved caps.
- **Pure-Rust `DR-OPE` Bootstrapper (`crates/tf-ml::dr_ope`):** Runs `2,000` seeded stratified bootstrap resamples computing Doubly-Robust Off-Policy Evaluation point estimate + `95%` lower confidence bound (`dr_ope_lcb95_bps > 0` required), 5-regime matrix (`min_regime_delta_pct >= -5.0`), and calibration `ECE <= 0.04` stored in `rl_ope_evaluations`, gating `20d` Paper probation + human TOTP promotion (`POST /api/v1/rl/rollback/{policy_id}` instant revert).

```toml
# services/ml-service/Cargo.toml — pure CPU on Linux CI, Metal on Apple Silicon
[dependencies]
candle-core = "0.11.1"
candle-nn   = "0.11.1"

[target.'cfg(target_os = "macos")'.dependencies]
candle-core = { version = "0.11.1", features = ["metal"] }
candle-nn   = { version = "0.11.1", features = ["metal"] }
```

### 2.1 Compact CQL MLP (`64 -> 128 -> 128 -> 6`) & C08 `Reward_RL` Alignment

Aligned verbatim with [C08](../../components/C08_decision_ledger_post_exit_rl.md):
\[r_{\text{RL}} = \text{net\_ret\_bps} - 0.50 \cdot \text{mae\_bps} - 0.25 \cdot \max(0,\;\text{regret\_bps})\]
Discrete actions (`NUM_ACTIONS = 6`): `0=Hold`, `1=TightenTrail`, `2=TrailToBreakeven`, `3=PartialBook`, `4=AddHedge`, `5=EarlyExit` (canonical across C05, `SUB-C05-C06-C07`, P0, P4, and Pillar 4).

```rust
use candle_core::{DType, Device, Result, Tensor, D};
use candle_nn::{linear, AdamW, Linear, Module, Optimizer, VarBuilder, VarMap};

pub const STATE_DIM: usize = 64;
pub const HIDDEN_DIM: usize = 128;
pub const NUM_ACTIONS: usize = 6;

pub struct CqlQNet { fc1: Linear, fc2: Linear, out: Linear }
impl CqlQNet {
    pub fn new(vb: VarBuilder<'_>) -> Result<Self> {
        Ok(Self {
            fc1: linear(STATE_DIM, HIDDEN_DIM, vb.pp("fc1"))?,
            fc2: linear(HIDDEN_DIM, HIDDEN_DIM, vb.pp("fc2"))?,
            out: linear(HIDDEN_DIM, NUM_ACTIONS, vb.pp("out"))?,
        })
    }
    pub fn forward(&self, x: &Tensor) -> Result<Tensor> {
        self.out.forward(&self.fc2.forward(&self.fc1.forward(x)?.relu()?)?.relu()?)
    }
}

#[inline]
pub fn reward_rl(net_ret_bps: f32, mae_bps: f32, regret_bps: f32) -> f32 {
    net_ret_bps - 0.50 * mae_bps - 0.25 * regret_bps.max(0.0)
}

pub fn select_device() -> Result<Device> {
    #[cfg(target_os = "macos")]
    if let Ok(dev) = Device::new_metal(0) { return Ok(dev); }
    Ok(Device::Cpu)
}

pub fn cql_step(
    q_net: &CqlQNet, q_target: &CqlQNet, opt: &mut AdamW,
    s: &Tensor, a: &Tensor, r: &Tensor, s_next: &Tensor, done: &Tensor,
    gamma: f64, alpha_cql: f64,
) -> Result<f32> {
    let q_all = q_net.forward(s)?;
    let q_sa = q_all.gather(a, 1)?;
    let next_max = q_target.forward(s_next)?.detach().max_keepdim(1)?;
    let target = (r + ((1.0 - done)? * (gamma * &next_max)?)?)?;
    let td_loss = ((&q_sa - &target)?.sqr()?.mean_all()? * 0.5)?;
    // Numerically stabilized LogSumExp across the 6 discrete actions
    let m = q_all.max_keepdim(D::Minus1)?;
    let lse = (m.clone() + q_all.broadcast_sub(&m)?.exp()?.sum_keepdim(D::Minus1)?.log()?)?;
    let total = (td_loss + (alpha_cql * (lse.mean_all()? - q_sa.mean_all()?)?)?)?;
    let scalar = total.to_scalar::<f32>()?;
    opt.backward_step(&total)?;
    Ok(scalar)
}
```

### 2.2 CPU-vs-Metal Parity Gate & Artifact Pinning

```mermaid
flowchart LR
  C08P["C08 Parquet RL\n(100k-2M rows, 64D)"] --> ND["ndarray 0.17\nBatch Loader (f32)"]
  ND --> MTL["Device::new_metal(0)\nTrain 64->128->128->6\n(< 400 ms / 1M epoch)"]
  MTL --> EXP["Export safetensors\n(99.5 KiB weights)"]
  EXP --> CPU["Reload on Device::Cpu\nScore 256 fixed fixtures"]
  CPU --> CHK{"max |Q_mtl - Q_cpu|\n< 1e-4 ?"}
  CHK -->|"PASS"| C18["Pin blake3(bytes) in\nGovernance TRUEFILL-CERT-V1"]
  CHK -->|"FAIL"| STOP["Reject Artifact +\nAlert P1 Drift Alert"]

  classDef in fill:#dbeafe,stroke:#1d4ed8,stroke-width:1.5px,color:#1e3a8a
  classDef ml fill:#f3e8ff,stroke:#7e22ce,stroke-width:1.5px,color:#581c87
  classDef gate fill:#fef3c7,stroke:#b45309,stroke-width:1.5px,color:#78350f
  classDef ok fill:#dcfce7,stroke:#15803d,stroke-width:2px,color:#14532d
  classDef err fill:#ffe4e6,stroke:#be123c,stroke-width:2px,color:#881337
  classDef neutral fill:#f1f5f9,stroke:#334155,stroke-width:1.5px,color:#0f172a

  class C08P,ND in
  class MTL,EXP ml
  class CPU neutral
  class CHK gate
  class C18 ok
  class STOP err
```

```rust
#[cfg(all(test, target_os = "macos"))]
#[test]
fn cql_metal_cpu_parity_under_1e4() -> candle_core::Result<()> {
    let (cpu, metal) = (Device::Cpu, Device::new_metal(0)?);
    let vmap = VarMap::new();
    let net_cpu = CqlQNet::new(VarBuilder::from_varmap(&vmap, DType::F32, &cpu))?;
    let x = Tensor::randn(0.0_f32, 1.0, (256, STATE_DIM), &cpu)?;
    let q_cpu = net_cpu.forward(&x)?.to_vec2::<f32>()?;
    let mtl_tensors = vmap.data().lock().expect("lock").iter()
        .map(|(k, v)| Ok((k.clone(), v.to_device(&metal)?)))
        .collect::<candle_core::Result<std::collections::HashMap<_, _>>>()?;
    let net_mtl = CqlQNet::new(VarBuilder::from_tensors(mtl_tensors, DType::F32, &metal))?;
    let q_mtl = net_mtl.forward(&x.to_device(&metal)?)?.to_vec2::<f32>()?;
    let max_diff = q_cpu.iter().flatten().zip(q_mtl.iter().flatten())
        .map(|(a, b)| (a - b).abs()).fold(0.0_f32, f32::max);
    assert!(max_diff < 1e-4, "Metal vs CPU drift: {max_diff}");
    Ok(())
}
```

### 2.3 Banned ML Crates (`deny.toml` + `ARCH-12`) & Unified Memory Limits

| Banned Crate | Concrete Defect in TrueFill / Scaffold `v1.2.3` | Pure-Rust Replacement |
|---|---|---|
| `burn-tch` | Transitive `zip 0.6.6` advisory + `libtorch` C++ link friction on ARM64 | `candle-core` + `candle-nn` (`metal`) |
| `burn-flex` / `gemm-f16` | Apple Silicon ARM64 `f16` inline-asm build failure | `ndarray 0.17` + `faer` + `Accelerate` AMX |
| `ort` (ONNX Runtime) | Heavy C++ binary, extra export step, cross-OS provider skew | Native `FlatTreeNode` + `candle` safetensors |
| `pyo3` | Breaks Zero-Python rule; introduces GIL and train/serve feature drift | Pure-Rust `tf-strategy` + `tf-ml` |

- **Gotchas:** Metal lacks native IEEE `f64`; never pass `Price(i64)` or `Paise(i64)` to GPU (`ARCH-11`). Schedule CQL epochs strictly on C11 Lane 3 (`23:55–08:40 IST`) capped at `TF_UNIFIED_MEM_CAP_PCT = 50`; `25_478` `f32` params (`99.5 KiB`) run `1M` rows in **`< 400 ms`/epoch**.

---

## 3. `ndarray = "0.17"` (`MIT OR Apache-2.0`) — Scaffold-Pinned Matrix Bridge

Pinned by `rust-app-scaffold v1.2.3` (`app-ml`), `ndarray` bridges Arrow/Parquet record batches to `forust-ml::Matrix` (Fortran order) and `candle_core::Tensor` (C order):

```rust
use ndarray::Array2;

pub fn rows_to_forust_col_major(row_major: &Array2<f32>) -> Vec<f64> {
    let (nrows, ncols) = row_major.dim();
    let mut out = Vec::with_capacity(nrows * ncols);
    for col in 0..ncols { for row in 0..nrows { out.push(row_major[[row, col]] as f64); } }
    out
}

pub fn ndarray_to_candle(arr: &Array2<f32>, dev: &candle_core::Device) -> candle_core::Result<candle_core::Tensor> {
    let std = arr.as_standard_layout(); // Guards Fortran-order arrays where as_slice() == None
    candle_core::Tensor::from_slice(std.as_slice().expect("contiguous"), std.dim(), dev)
}
```

---

## 4. `statrs = "0.19.1"` (`MIT`) — Student-t HMM, Normal CDF/Inverse & DSR Checks

```toml
# crates/tf-regime/Cargo.toml and crates/tf-strategy/Cargo.toml
[dependencies]
statrs = { version = "0.19.1", default-features = false }
```

- **C06 HMM & BOCPD:** `StudentsT::new(mu, sigma, 5.0)` supplies heavy-tailed log-densities (`ln_pdf`) and predictive CDFs resilient to `10–20σ` overnight gaps.
- **Black-76 & C04/C14 DSR:** `Normal::standard()` cross-checks `tf-black76`'s Cody `erfc` (`<= 1e-12` error) and computes `inverse_cdf` for Bailey & Lopez de Prado expected max Sharpe under `N` trials.

```rust
use statrs::distribution::{Continuous, ContinuousCDF, Normal, StudentsT};

pub fn student_t_ln_pdf(x: f64, mu: f64, sigma: f64, nu: f64) -> Option<f64> {
    if !x.is_finite() || !mu.is_finite() || sigma < 1e-6 || nu <= 0.0 { return None; }
    let lp = StudentsT::new(mu, sigma, nu).ok()?.ln_pdf(x);
    lp.is_finite().then_some(lp)
}

pub fn dsr_expected_max_sr(n_trials: f64, sr_std: f64) -> f64 {
    if n_trials < 2.0 || sr_std <= 0.0 { return 0.0; }
    let norm = Normal::standard();
    let p1 = (1.0 - 1.0 / n_trials).clamp(1e-12, 1.0 - 1e-12);
    let p2 = (1.0 - 1.0 / (n_trials * core::f64::consts::E)).clamp(1e-12, 1.0 - 1e-12);
    let gamma = 0.577_215_664_901_532_9_f64;
    sr_std * ((1.0 - gamma) * norm.inverse_cdf(p1) + gamma * norm.inverse_cdf(p2))
}
```

- **Gotchas:** Floor `sigma >= 1e-6` so `StudentsT::new` never errors on collapsed variance; clamp probabilities to `[1e-12, 1.0 - 1e-12]` before `inverse_cdf`. Keep `statrs` outside `tf-kernel` (`libm 0.2` handles kernel math).

---

## 5. `rand_chacha = "0.10.1"` (`MIT OR Apache-2.0`) — 4-Stream Deterministic PRNG

```toml
# crates/tf-kernel/Cargo.toml — keep isolated from scaffold's transitive rand_core 0.6!
[dependencies]
rand_chacha = { version = "0.10.1", default-features = false }
rand_core   = { version = "0.9", default-features = false } # Verify lockstep via cargo tree in Spike 1
blake3      = "1.8.9"
```

> **Dual-Semver Separation Note:** Scaffold crates (`app-auth`, `sqlx`, `uuid`) may pull `rand_core 0.6` transitively. Never mix `rand_core 0.6` traits with `rand_chacha 0.10.1`; confirm exact `rand_core` minor via `cargo tree -p rand_chacha` during Phase 0 Spike 1.

```rust
use blake3::Hasher;
use rand_chacha::ChaCha8Rng;
use rand_core::SeedableRng;

pub const RNG_STREAM_SIM_RTT: u64   = 0; // C02 empirical RTT CDF draw
pub const RNG_STREAM_SIM_QUEUE: u64 = 1; // C02 stochastic passive queue fill draw
pub const RNG_STREAM_RMS_PEAK: u64  = 2; // C03 4 daily SEBI peak-margin snapshot times
pub const RNG_STREAM_STRATEGY: u64  = 3; // C04 equal-score tie-breaking

pub fn init_kernel_rng_streams(run_id: &[u8; 16], user_seed: u64) -> [ChaCha8Rng; 4] {
    let mut h = Hasher::new();
    h.update(run_id);
    h.update(&user_seed.to_le_bytes());
    let seed: [u8; 32] = *h.finalize().as_bytes();
    core::array::from_fn(|id| {
        let mut r = ChaCha8Rng::from_seed(seed);
        r.set_stream(id as u64);
        r
    })
}

pub fn checkpoint_pos(s: &[ChaCha8Rng; 4]) -> [u128; 4] { core::array::from_fn(|i| s[i].get_word_pos()) }
pub fn restore_streams(run_id: &[u8; 16], seed: u64, pos: [u128; 4]) -> [ChaCha8Rng; 4] {
    let mut s = init_kernel_rng_streams(run_id, seed);
    for (i, p) in pos.into_iter().enumerate() { s[i].set_word_pos(p); }
    s
}
```

- **Isolation Guarantee:** Enabling `oms.sim.stochastic_queue` advances only stream `1`; streams `0`, `2`, and `3` stay bit-identical. C01 Brownian-bridge backfill uses a separate seed `blake3(b"TF_BRIDGE_V1\0" || instrument_key || gap_start_ns || gap_end_ns)`. `ARCH-01` bans `thread_rng`, `rand::rng`, `rand::random`, `getrandom`, `fastrand`, and `Uuid::new_v4`.

---

## 6. `libm = "0.2"` (`MIT OR Apache-2.0`) — Cross-OS Deterministic Transcendental Math

macOS `libSystem` and Linux `glibc libm` can differ by `1 ULP` on `exp`/`log`/`pow`/`erfc`, breaking cross-OS BLAKE3 `state_hash` replay parity ([C09](../../components/C09_unified_deterministic_kernel.md)). Gate pure-Rust `libm` via Cargo feature `deterministic-libm` (enabled by default in `tf-black76` and `tf-kernel`):

```toml
# crates/tf-black76/Cargo.toml and crates/tf-kernel/Cargo.toml
[features]
default = ["deterministic-libm"]
deterministic-libm = ["dep:libm"]

[dependencies]
libm = { version = "0.2", optional = true }
```

```rust
#[inline(always)]
pub fn det_exp(x: f64) -> f64 {
    #[cfg(feature = "deterministic-libm")] { libm::exp(x) }
    #[cfg(not(feature = "deterministic-libm"))] { x.exp() }
}

#[inline(always)]
pub fn det_ln(x: f64) -> f64 {
    #[cfg(feature = "deterministic-libm")] { libm::log(x) }
    #[cfg(not(feature = "deterministic-libm"))] { x.ln() }
}

#[inline(always)]
pub fn det_norm_cdf(x: f64) -> f64 {
    // Eliminates platform erfc drift across aarch64-apple-darwin and x86_64-linux
    #[cfg(feature = "deterministic-libm")]
    { 0.5 * libm::erfc(-x * core::f64::consts::FRAC_1_SQRT_2) }
    #[cfg(not(feature = "deterministic-libm"))]
    { statrs::distribution::Normal::standard().cdf(x) }
}
```

Overhead is `~2–6 ns` per call (`0 ULP` drift across OSes). Normalize `-0.0` to `+0.0` before hashing floats into BLAKE3, and never feed money amounts into `libm` (`ARCH-09`).

---

## 7. `proptest = "1.6"` (`MIT OR Apache-2.0`) — Five Financial Property-Test Recipes

| # | Crate | Exact Property Invariant |
|---|---|---|
| `1` | `tf-black76` | **Put-Call Parity:** `abs((call - put) - exp(-r*T)*(F - K)) <= 1e-8 * F` across `F,K in [50..100_000]`, `T in [1e-4..2.0]`, `sigma in [0.05..2.5]`. |
| `2` | `tf-oms` | **11-State FSM Rank Monotonicity:** Rank `rho(next) >= rho(prev)` across `Created(0)..Filled/Cancelled/Rejected/Expired(7)`, terminal rank `7` absorbing, `0 <= filled_qty <= qty`, `filled_qty % lot_size == 0`. |
| `3` | `tf-constraints` | **C16 `Strictest-Wins` Lattice:** `a ⊗ b == b ⊗ a`, `(a ⊗ b) ⊗ c == a ⊗ (b ⊗ c)`, and `a ⊗ a == a` across caps, booleans, and sets. |
| `4` | `tf-rms` / `tf-position` | **`i128` Rounding Conservation:** Banker's `round_half_even_i128` split across `1..=16` partial slices sums to exact `total_paise` (`0 paise` drift). |
| `5` | `tf-tax` | **C21 FIFO Conservation:** Across buy/sell/split/bonus/demerger streams, `realized_qty + open_qty == adjusted_bought_qty` and `consumed_cost + open_cost == total_cost`. |

```rust
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn black76_put_call_parity(
        f in 50.0_f64..100_000.0, k in 50.0_f64..100_000.0,
        t in 1e-4_f64..2.0, sigma in 0.05_f64..2.5, r in 0.0_f64..0.15,
    ) {
        let rhs = libm::exp(-r * t) * (f - k);
        let lhs = tf_black76::price(f, k, t, r, sigma, true) - tf_black76::price(f, k, t, r, sigma, false);
        prop_assert!((lhs - rhs).abs() <= 1e-8 * f);
    }

    #[test]
    fn i128_round_half_even_conserves_paise(
        total in 1_i128..1_000_000_000,
        slices in prop::collection::vec(1_u32..50, 1..=16),
    ) {
        let (mut rem_c, mut rem_q, mut used) = (total, slices.iter().map(|&q| q as i128).sum::<i128>(), 0_i128);
        for q in slices {
            let qi = q as i128;
            let num = rem_c.checked_mul(qi).expect("i128");
            let (d, r) = (num / rem_q, num % rem_q);
            let share = if r * 2 > rem_q || (r * 2 == rem_q && (d & 1) == 1) { d + 1 } else { d };
            rem_c -= share; rem_q -= qi; used += share;
        }
        prop_assert_eq!((rem_q, rem_c, used), (0, 0, total));
    }
}
```

Commit `proptest-regressions/` to Git so CI replays discovered counterexamples deterministically.

---

## 8. Consolidated Matrix & Traversal

| Crate | Pin | License | Hot Path | Budget / Proof |
|---|---|---|---|---|
| `forust-ml` | `0.8.1` | `MIT` | No (`ml-service`) | JSON -> `FlatTreeNode` (`448 KiB` L2, **`40–120 µs` p99**, `0` alloc) |
| `candle-core` / `candle-nn` | `0.11.1` | `MIT OR Apache-2.0` | No (`ml-service`) | CQL `64->128->128->6` (`< 400 ms`/1M epoch, `< 1e-4` Metal/CPU) |
| `ndarray` | `0.17` | `MIT OR Apache-2.0` | Offline / `app-ml` | Explicit Fortran transpose for `forust-ml::Matrix` |
| `statrs` | `0.19.1` | `MIT` | Offline / C06 / C04 | Finite-guarded Student-t (`df=5`) & Normal CDF/inverse DSR |
| `rand_chacha` | `0.10.1` | `MIT OR Apache-2.0` | Yes (`tf-kernel`) | 4-stream `ChaCha8Rng` + `get_word_pos()`; separate from `rand_core 0.6` |
| `libm` | `0.2` | `MIT OR Apache-2.0` | Yes (`tf-kernel`) | Pure-Rust math; `0 ULP` macOS/Linux drift (`~2–6 ns`) |
| `proptest` | `1.6` | `MIT OR Apache-2.0` | Dev-only | 5 formal property suites (`512` cases, seeds committed) |

- **Siblings & Index:** [Libraries Index](README.md) | [LIB-03: Brokers, Wire, Security & Formats](LIB_03_brokers_wire_security_and_formats.md)
- **Pillars & Sub-Specs:** [Pillar 4](../RUST_ECOSYSTEM_AND_FEASIBILITY.md) | [C05/C06/C07 Math](../../subspecs/C05_C06_C07_ml_regime_position_math.md) | [C09 WAL & RNG](../../subspecs/C09_kernel_wal_wire_format_and_replay_spec.md) | [P4 C05 ML](../../../implementation_plan/phase4/P4_f1_f2_c05_strategy_ml.md) | [P4 C06/C17](../../../implementation_plan/phase4/P4_f3_f4_c06_regime_c17_autofactory.md) | [P4 C18/HG-06](../../../implementation_plan/phase4/P4_f5_c18_decay_and_hg06.md) | [Bead Dependency Ledger](../../../implementation_plan/BEAD_DEPENDENCY_LEDGER.md)
