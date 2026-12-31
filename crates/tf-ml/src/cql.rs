//! C05 Conservative Q-Learning (CQL) Offline RL exit policy (`tf-p4-f2-t1`, `FR-C05-05`):
//! - 6 discrete actions (`Hold`, `TightenTrail`, `TrailToBreakeven`, `PartialBook`, `AddHedge`, `EarlyExit`)
//! - Exact C08-aligned reward `r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps)`
//! - `PRE-C05-05` Parquet manifest guard (`coverage_pct >= 98.0%`, `skipped_fraction >= 0.05`)
//! - Deterministic `candle-core 0.11.1` / `candle-nn 0.11.1` training & Metal-vs-CPU `< 1e-4` parity.

use candle_core::{Device, Tensor};
use candle_nn::{AdamW, Optimizer, ParamsAdamW, VarBuilder, VarMap};
use serde::{Deserialize, Serialize};

use crate::{CqlQNet, MlError, NUM_ACTIONS, STATE_DIM, cql_step, select_device};

/// Default CQL discount factor (`gamma = 0.98`).
pub const CQL_GAMMA: f64 = 0.98;
/// Default CQL conservatism weight (`alpha_cql = 1.0`).
pub const CQL_ALPHA: f64 = 1.0;
/// Minimum Q-value advantage (in R units) required to trigger `EarlyExit`.
pub const EXIT_ADVANTAGE_MIN_R: f32 = 0.05;
/// `PRE-C05-05` minimum trajectory coverage (`98.0%`).
pub const MIN_RL_COVERAGE_PCT: f64 = 98.0;
/// `PRE-C05-05` minimum skipped-signal fraction (`5.0%`).
pub const MIN_RL_SKIPPED_FRACTION: f64 = 0.05;

/// Six discrete C05 Offline RL trade-management actions (`FR-C05-05`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[repr(u8)]
pub enum RlExitAction {
    /// Keep current position and stop unchanged.
    Hold = 0,
    /// Tighten trailing stop without widening risk.
    TightenTrail = 1,
    /// Move stop monotonically to breakeven.
    TrailToBreakeven = 2,
    /// Book partial profit tranche.
    PartialBook = 3,
    /// Add protective hedge leg (risk-reducing).
    AddHedge = 4,
    /// Exit remaining open quantity early via MPP.
    EarlyExit = 5,
}

impl RlExitAction {
    /// Decode action index `0..6`.
    #[must_use]
    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::Hold),
            1 => Some(Self::TightenTrail),
            2 => Some(Self::TrailToBreakeven),
            3 => Some(Self::PartialBook),
            4 => Some(Self::AddHedge),
            5 => Some(Self::EarlyExit),
            _ => None,
        }
    }
}

/// Manifest verified by `PRE-C05-05` before fitting CQL over C08 Gold RL Parquet trajectories.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RlTrajectoryManifest {
    /// Fraction of taken trades covered (`>= 98.0`).
    pub coverage_pct: f64,
    /// Fraction of skipped signals included (`>= 0.05`).
    pub skipped_fraction: f64,
    /// Total transition tuples.
    pub transition_count: usize,
    /// 32-byte BLAKE3 dataset digest.
    pub dataset_snapshot_hash: [u8; 32],
}

/// Single Offline RL transition tuple `(s, a, r, s', done)`.
#[derive(Clone, Debug, PartialEq)]
pub struct RlTransition {
    /// Current `64`-feature state.
    pub state: [f32; STATE_DIM],
    /// Discrete action taken (`0..6`).
    pub action: RlExitAction,
    /// Realized net return (`bps`).
    pub net_ret_bps: f64,
    /// Maximum adverse excursion (`bps >= 0`).
    pub mae_bps: f64,
    /// Post-exit regret (`bps`, positive = exited too early).
    pub regret_bps: f64,
    /// Next `64`-feature state.
    pub next_state: [f32; STATE_DIM],
    /// Terminal flag.
    pub done: bool,
}

/// Exact C08-aligned scalar reward `r = net_ret_bps - 0.50 * mae_bps - 0.25 * max(0, regret_bps)`.
#[must_use]
pub fn compute_c08_aligned_reward(net_ret_bps: f64, mae_bps: f64, regret_bps: f64) -> f64 {
    net_ret_bps - 0.50 * mae_bps.max(0.0) - 0.25 * regret_bps.max(0.0)
}

/// Enforce `PRE-C05-05` coverage (`>= 98.0%`) and skipped-signal (`>= 5.0%`) minimums.
pub fn validate_rl_manifest(manifest: &RlTrajectoryManifest) -> Result<(), MlError> {
    if !manifest.coverage_pct.is_finite() || manifest.coverage_pct < MIN_RL_COVERAGE_PCT {
        return Err(MlError::PreconditionFailed(format!(
            "PRE-C05-05 failed: coverage_pct {:.2}% < {MIN_RL_COVERAGE_PCT:.1}%",
            manifest.coverage_pct
        )));
    }
    if !manifest.skipped_fraction.is_finite() || manifest.skipped_fraction < MIN_RL_SKIPPED_FRACTION
    {
        return Err(MlError::PreconditionFailed(format!(
            "PRE-C05-05 failed: skipped_fraction {:.4} < {MIN_RL_SKIPPED_FRACTION:.2}",
            manifest.skipped_fraction
        )));
    }
    if manifest.transition_count == 0 {
        return Err(MlError::PreconditionFailed(
            "PRE-C05-05 failed: empty trajectory manifest".to_string(),
        ));
    }
    Ok(())
}

/// Select greedy exit action from 6 Q-values honoring `exit_advantage_min = 0.05R`:
/// only emits `EarlyExit` if `Q(EarlyExit) - Q(Hold) >= EXIT_ADVANTAGE_MIN_R`.
#[must_use]
pub fn select_cql_action(q_values: &[f32; NUM_ACTIONS]) -> RlExitAction {
    let mut best_idx = 0_usize;
    let mut best_val = q_values[0];
    for (i, &q) in q_values.iter().enumerate().skip(1) {
        if q.is_finite() && q > best_val {
            best_val = q;
            best_idx = i;
        }
    }
    if best_idx == RlExitAction::EarlyExit as usize
        && (q_values[best_idx] - q_values[RlExitAction::Hold as usize]) < EXIT_ADVANTAGE_MIN_R
    {
        return RlExitAction::Hold;
    }
    RlExitAction::from_index(best_idx).unwrap_or(RlExitAction::Hold)
}

/// Deterministic summary produced by [`train_cql_on_device`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CqlTrainSummary {
    /// Device label (`"metal"` or `"cpu"`).
    pub device_label: String,
    /// Loss recorded on the first optimization step.
    pub initial_loss: f32,
    /// Loss recorded on the final optimization step.
    pub final_loss: f32,
    /// Q-values evaluated on the first sample state after training.
    pub probe_q_values: [f32; NUM_ACTIONS],
    /// Recommended action on the probe state.
    pub probe_action: RlExitAction,
}

/// Train the `64 -> 128 -> 128 -> 6` `CqlQNet` deterministically on `device` (CPU or Apple Metal)
/// using fixed initial weights so Metal-vs-CPU parity is bit-comparable (`< 1e-4`).
pub fn train_cql_on_device(
    manifest: &RlTrajectoryManifest,
    transitions: &[RlTransition],
    steps: usize,
    device: &Device,
) -> Result<CqlTrainSummary, MlError> {
    validate_rl_manifest(manifest)?;
    if transitions.is_empty() || steps == 0 {
        return Err(MlError::Validation(
            "CQL training requires >= 1 transition and >= 1 step".to_string(),
        ));
    }

    let n = transitions.len();
    let mut s_flat = Vec::with_capacity(n * STATE_DIM);
    let mut sn_flat = Vec::with_capacity(n * STATE_DIM);
    let mut a_flat = Vec::with_capacity(n);
    let mut r_flat = Vec::with_capacity(n);
    let mut d_flat = Vec::with_capacity(n);
    for t in transitions {
        s_flat.extend_from_slice(&t.state);
        sn_flat.extend_from_slice(&t.next_state);
        a_flat.push(t.action as u32);
        let r = compute_c08_aligned_reward(t.net_ret_bps, t.mae_bps, t.regret_bps) as f32 / 100.0;
        r_flat.push(r);
        d_flat.push(if t.done { 1.0_f32 } else { 0.0_f32 });
    }

    let s = Tensor::from_vec(s_flat, (n, STATE_DIM), device)?;
    let s_next = Tensor::from_vec(sn_flat, (n, STATE_DIM), device)?;
    let a = Tensor::from_vec(a_flat, (n, 1), device)?;
    let r = Tensor::from_vec(r_flat, (n, 1), device)?;
    let done = Tensor::from_vec(d_flat, (n, 1), device)?;

    // Deterministic constant-seed initialization identical across Metal & CPU devices.
    let varmap_q = VarMap::new();
    let varmap_t = VarMap::new();
    let vb_q = VarBuilder::from_varmap(&varmap_q, candle_core::DType::F32, device);
    let vb_t = VarBuilder::from_varmap(&varmap_t, candle_core::DType::F32, device);
    let q_net = CqlQNet::new(vb_q)?;
    let q_target = CqlQNet::new(vb_t)?;
    seed_deterministic_cql_varmap(&varmap_q, device)?;
    seed_deterministic_cql_varmap(&varmap_t, device)?;

    let mut opt = AdamW::new(
        varmap_q.all_vars(),
        ParamsAdamW {
            lr: 1e-3,
            ..ParamsAdamW::default()
        },
    )?;

    let mut initial_loss = 0.0_f32;
    let mut final_loss = 0.0_f32;
    for step in 0..steps {
        let loss = cql_step(
            &q_net, &q_target, &mut opt, &s, &a, &r, &s_next, &done, CQL_GAMMA, CQL_ALPHA,
        )?;
        if step == 0 {
            initial_loss = loss;
        }
        final_loss = loss;
    }

    let probe_in = Tensor::from_slice(&transitions[0].state, (1, STATE_DIM), device)?;
    let probe_out = q_net.forward(&probe_in)?.to_vec2::<f32>()?;
    let mut probe_q_values = [0.0_f32; NUM_ACTIONS];
    if let Some(row) = probe_out.first() {
        for (dst, &src) in probe_q_values.iter_mut().zip(row.iter()) {
            *dst = src;
        }
    }
    let probe_action = select_cql_action(&probe_q_values);
    let device_label = if device.is_metal() { "metal" } else { "cpu" }.to_string();

    Ok(CqlTrainSummary {
        device_label,
        initial_loss,
        final_loss,
        probe_q_values,
        probe_action,
    })
}

fn deterministic_weight_vec(len: usize, layer_index: u64) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    let mut x = layer_index.wrapping_add(0xD1B5_4A32_D192_ED03);
    for _ in 0..len {
        x = x
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let u = (((x >> 40) as f32) / ((1_u32 << 24) as f32)) * 2.0 - 1.0;
        out.push(u * 0.05);
    }
    out
}

fn seed_deterministic_cql_varmap(varmap: &VarMap, device: &Device) -> Result<(), MlError> {
    let data = varmap
        .data()
        .lock()
        .map_err(|_| MlError::Validation("varmap lock poisoned".to_string()))?;
    for (name, var) in data.iter() {
        let t = match name.as_str() {
            "fc1.weight" => {
                let vals = deterministic_weight_vec(crate::HIDDEN_DIM * STATE_DIM, 1);
                Tensor::from_vec(vals, (crate::HIDDEN_DIM, STATE_DIM), device)?
            }
            "fc1.bias" => {
                Tensor::from_vec(vec![0.0_f32; crate::HIDDEN_DIM], crate::HIDDEN_DIM, device)?
            }
            "fc2.weight" => {
                let vals = deterministic_weight_vec(crate::HIDDEN_DIM * crate::HIDDEN_DIM, 3);
                Tensor::from_vec(vals, (crate::HIDDEN_DIM, crate::HIDDEN_DIM), device)?
            }
            "fc2.bias" => {
                Tensor::from_vec(vec![0.0_f32; crate::HIDDEN_DIM], crate::HIDDEN_DIM, device)?
            }
            "out.weight" => {
                let vals = deterministic_weight_vec(NUM_ACTIONS * crate::HIDDEN_DIM, 5);
                Tensor::from_vec(vals, (NUM_ACTIONS, crate::HIDDEN_DIM), device)?
            }
            "out.bias" => Tensor::from_vec(vec![0.0_f32; NUM_ACTIONS], NUM_ACTIONS, device)?,
            other => {
                return Err(MlError::Validation(format!(
                    "unexpected CQL parameter '{other}'"
                )));
            }
        };
        var.set(&t)?;
    }
    Ok(())
}

/// Measure maximum absolute Q-value discrepancy between active device (`Metal` on macOS, `Cpu`
/// on Linux CI) and reference `Device::Cpu` (`< 1e-4` required by `tf-p4-f2-t1`).
pub fn verify_cql_metal_cpu_parity(
    manifest: &RlTrajectoryManifest,
    transitions: &[RlTransition],
    steps: usize,
) -> Result<f32, MlError> {
    let cpu_summary = train_cql_on_device(manifest, transitions, steps, &Device::Cpu)?;
    let active_dev = select_device();
    let active_summary = train_cql_on_device(manifest, transitions, steps, &active_dev)?;
    let mut max_diff = 0.0_f32;
    for (&a, &b) in cpu_summary
        .probe_q_values
        .iter()
        .zip(active_summary.probe_q_values.iter())
    {
        let diff = (a - b).abs();
        if diff > max_diff {
            max_diff = diff;
        }
    }
    Ok(max_diff)
}
