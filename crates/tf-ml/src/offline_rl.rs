//! Pure-Rust Conservative Q-Learning (`CQL`) & Implicit Q-Learning (`IQL`, expectile `tau = 0.7`)
//! offline RL trainers with CVaR tail-risk penalty (`tf-p4-f10-t2`).
//!
//! Consumes sample-weighted replay transitions (`LIVE=10_000`, `PAPER=6_500`, `JOURNAL_CF=4_000` bps),
//! computes exact integer `shaped_reward_bps = net_pnl_bps - ((30 * cvar_tail_penalty_bps) / 100)`,
//! trains twin Q-networks + expectile V-network via `candle-core 0.11.1` / `candle-nn 0.11.1`,
//! exports `.safetensors` + JSON metadata, and verifies CPU vs Apple Metal parity (`<= 1e-4`).

use std::path::Path;

use candle_core::{D, Device, Result as CandleResult, Tensor};
use candle_nn::{AdamW, Linear, Module, Optimizer, ParamsAdamW, VarBuilder, VarMap, linear};
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::{CqlQNet, HIDDEN_DIM, MlError, NUM_ACTIONS, STATE_DIM, select_device};

/// Default IQL expectile parameter (`tau = 0.7`).
pub const IQL_EXPECTILE_TAU: f64 = 0.7;
/// Default CQL conservatism regularization weight (`alpha = 1.0`).
pub const OFFLINE_CQL_ALPHA: f64 = 1.0;
/// Default discount factor (`gamma = 0.98`).
pub const OFFLINE_RL_GAMMA: f64 = 0.98;
/// Default maximum allowed CPU vs Apple Metal Q-value parity delta (`1e-4`).
pub const MAX_CPU_METAL_PARITY_DELTA: f32 = 1e-4;

/// Offline RL algorithm variant matching `m0023` `rl_ope_evaluations.algorithm`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OfflineRlAlgorithm {
    /// Conservative Q-Learning (twin Q + alpha log-sum-exp OOD penalty).
    Cql,
    /// Implicit Q-Learning (twin Q + expectile V-network `tau = 0.7`).
    Iql,
}

/// Sample-weighted offline RL transition consumed from decision ledger `rl_replay_manifests`.
#[derive(Clone, Debug, PartialEq)]
pub struct WeightedOfflineTransition {
    /// 64D state vector.
    pub state: [f32; STATE_DIM],
    /// Discrete action id (`0..6`).
    pub action: u8,
    /// Net return in integer bps.
    pub net_pnl_bps: i32,
    /// CVaR tail-risk penalty in integer bps (`>= 0`).
    pub cvar_tail_penalty_bps: i32,
    /// 64D next state vector.
    pub next_state: [f32; STATE_DIM],
    /// Episode terminal flag.
    pub done: bool,
    /// Fixed provenance weight (`LIVE=10_000`, `PAPER=6_500`, `JOURNAL_CF=4_000` bps).
    pub source_weight_bps: u16,
}

/// Exact integer CVaR-penalized shaped reward:
/// `shaped_reward_bps = net_pnl_bps - ((30 * cvar_tail_penalty_bps) / 100)`.
#[inline]
#[must_use]
pub const fn shaped_reward_bps(net_pnl_bps: i32, cvar_tail_penalty_bps: i32) -> i32 {
    let penalty = if cvar_tail_penalty_bps > 0 {
        (30_i64 * (cvar_tail_penalty_bps as i64)) / 100_i64
    } else {
        0
    };
    net_pnl_bps.saturating_sub(penalty as i32)
}

/// Compact `64 -> 128 -> 128 -> 1` state-value network for Implicit Q-Learning (`IQL`).
pub struct IqlVNet {
    fc1: Linear,
    fc2: Linear,
    out: Linear,
}

impl IqlVNet {
    /// Initializes layers from the provided `VarBuilder`.
    pub fn new(vb: VarBuilder<'_>) -> CandleResult<Self> {
        Ok(Self {
            fc1: linear(STATE_DIM, HIDDEN_DIM, vb.pp("v_fc1"))?,
            fc2: linear(HIDDEN_DIM, HIDDEN_DIM, vb.pp("v_fc2"))?,
            out: linear(HIDDEN_DIM, 1, vb.pp("v_out"))?,
        })
    }

    /// Forward pass returning scalar state-value `V(s)` per batch row (`[B, 1]`).
    pub fn forward(&self, x: &Tensor) -> CandleResult<Tensor> {
        let h1 = self.fc1.forward(x)?.relu()?;
        let h2 = self.fc2.forward(&h1)?.relu()?;
        self.out.forward(&h2)
    }
}

/// Training hyperparameters for [`train_offline_rl_policy`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OfflineRlConfig {
    /// Algorithm (`Cql` or `Iql`).
    pub algorithm: OfflineRlAlgorithm,
    /// Number of optimization steps (`>= 1`).
    pub steps: usize,
    /// Learning rate for AdamW.
    pub learning_rate: f64,
    /// Discount factor (`gamma`).
    pub gamma: f64,
    /// CQL conservatism regularization weight (`alpha`).
    pub cql_alpha: f64,
    /// IQL expectile parameter (`tau = 0.7`).
    pub iql_tau: f64,
    /// Deterministic PRNG seed for weight initialization & parity verification.
    pub seed: u64,
}

impl Default for OfflineRlConfig {
    fn default() -> Self {
        Self {
            algorithm: OfflineRlAlgorithm::Iql,
            steps: 12,
            learning_rate: 1e-3,
            gamma: OFFLINE_RL_GAMMA,
            cql_alpha: OFFLINE_CQL_ALPHA,
            iql_tau: IQL_EXPECTILE_TAU,
            seed: 20_261_229,
        }
    }
}

/// Exportable JSON metadata accompanying `.safetensors` weights.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OfflineRlArtifactMeta {
    /// Trained algorithm (`CQL` or `IQL`).
    pub algorithm: OfflineRlAlgorithm,
    /// Deterministic seed used.
    pub seed: u64,
    /// Final training loss.
    pub final_loss: f32,
    /// Transition count consumed.
    pub transition_count: usize,
    /// 64-char BLAKE3 digest of exported `.safetensors` bytes (empty until exported).
    pub weights_blake3_hex: String,
    /// State dimension (`64`).
    pub state_dim: usize,
    /// Discrete action count (`6`).
    pub num_actions: usize,
}

/// Trained twin-Q (+ optional expectile-V) offline RL policy handle.
pub struct TrainedOfflinePolicy {
    varmap: VarMap,
    q1: CqlQNet,
    q2: CqlQNet,
    /// Training summary metadata.
    pub meta: OfflineRlArtifactMeta,
}

impl TrainedOfflinePolicy {
    /// Evaluates conservative `min(Q1(s), Q2(s))` action values on CPU/Metal for a single state.
    pub fn evaluate_q(
        &self,
        state: &[f32; STATE_DIM],
        device: &Device,
    ) -> Result<[f32; NUM_ACTIONS], MlError> {
        let x = Tensor::from_slice(state, (1, STATE_DIM), device)?;
        let q1 = self.q1.forward(&x)?;
        let q2 = self.q2.forward(&x)?;
        let q_min = q1.minimum(&q2)?.squeeze(0)?;
        let vec = q_min.to_vec1::<f32>()?;
        let mut out = [0.0_f32; NUM_ACTIONS];
        for (i, v) in vec.into_iter().take(NUM_ACTIONS).enumerate() {
            out[i] = v;
        }
        Ok(out)
    }

    /// Exports compact `.safetensors` weights + companion `.meta.json` and returns BLAKE3 hex hash.
    pub fn export_safetensors(
        &mut self,
        weights_path: &Path,
        meta_path: &Path,
    ) -> Result<String, MlError> {
        if let Some(parent) = weights_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| MlError::Validation(format!("create_dir_all failed: {e}")))?;
        }
        self.varmap.save(weights_path)?;
        let bytes = std::fs::read(weights_path)
            .map_err(|e| MlError::Validation(format!("read safetensors failed: {e}")))?;
        let digest_hex = blake3::hash(&bytes).to_hex().to_string();
        self.meta.weights_blake3_hex.clone_from(&digest_hex);
        let meta_json = serde_json::to_vec_pretty(&self.meta)?;
        std::fs::write(meta_path, meta_json)
            .map_err(|e| MlError::Validation(format!("write meta json failed: {e}")))?;
        Ok(digest_hex)
    }
}

/// Deterministic Xavier-style seeding of all `VarMap` variables using `ChaCha8Rng`
/// so CPU and Apple Metal start from bit-identical weights!
fn seed_varmap_deterministic(varmap: &VarMap, seed: u64, device: &Device) -> Result<(), MlError> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let data = varmap
        .data()
        .lock()
        .map_err(|_| MlError::Validation("varmap lock poisoned".to_owned()))?;
    let mut names: Vec<String> = data.keys().cloned().collect();
    names.sort();
    for name in names {
        if let Some(var) = data.get(&name) {
            let elem_count = var.elem_count();
            let shape = var.shape().clone();
            let mut vals = Vec::with_capacity(elem_count);
            for _ in 0..elem_count {
                let u = (rng.next_u32() as f64) / (u32::MAX as f64);
                vals.push(((u - 0.5) * 0.08) as f32);
            }
            let tensor = Tensor::from_vec(vals, shape, device)?;
            var.set(&tensor)?;
        }
    }
    Ok(())
}

/// Trains a pure-Rust `CQL` or `IQL` twin-Q policy on sample-weighted replay transitions with
/// `-0.30 * cvar_tail_penalty_bps` reward shaping.
pub fn train_offline_rl_policy(
    transitions: &[WeightedOfflineTransition],
    cfg: &OfflineRlConfig,
    device: &Device,
) -> Result<TrainedOfflinePolicy, MlError> {
    if transitions.is_empty() {
        return Err(MlError::Validation("empty offline RL batch".to_owned()));
    }
    if cfg.steps == 0 {
        return Err(MlError::Validation("steps must be >= 1".to_owned()));
    }

    let n = transitions.len();
    let mut s_buf = Vec::with_capacity(n * STATE_DIM);
    let mut ns_buf = Vec::with_capacity(n * STATE_DIM);
    let mut a_buf = Vec::with_capacity(n);
    let mut r_buf = Vec::with_capacity(n);
    let mut d_buf = Vec::with_capacity(n);
    let mut w_buf = Vec::with_capacity(n);

    for t in transitions {
        if usize::from(t.action) >= NUM_ACTIONS {
            return Err(MlError::Validation(format!(
                "action {} out of range 0..{NUM_ACTIONS}",
                t.action
            )));
        }
        if !t.state.iter().all(|v| v.is_finite()) || !t.next_state.iter().all(|v| v.is_finite()) {
            return Err(MlError::Validation(
                "non-finite float in offline RL transition".to_owned(),
            ));
        }
        s_buf.extend_from_slice(&t.state);
        ns_buf.extend_from_slice(&t.next_state);
        a_buf.push(u32::from(t.action));
        // Scale bps into R-like decimal units (/ 100.0) after exact integer CVaR shaping!
        r_buf.push(shaped_reward_bps(t.net_pnl_bps, t.cvar_tail_penalty_bps) as f32 / 100.0);
        d_buf.push(if t.done { 1.0_f32 } else { 0.0_f32 });
        w_buf.push(f32::from(t.source_weight_bps) / 10_000.0);
    }

    let s = Tensor::from_vec(s_buf, (n, STATE_DIM), device)?;
    let ns = Tensor::from_vec(ns_buf, (n, STATE_DIM), device)?;
    let a = Tensor::from_vec(a_buf, (n, 1), device)?;
    let r = Tensor::from_vec(r_buf, (n, 1), device)?;
    let done = Tensor::from_vec(d_buf, (n, 1), device)?;
    let w = Tensor::from_vec(w_buf, (n, 1), device)?;

    let varmap = VarMap::new();
    let vb = VarBuilder::from_varmap(&varmap, candle_core::DType::F32, device);
    let q1 = CqlQNet::new(vb.pp("q1"))?;
    let q2 = CqlQNet::new(vb.pp("q2"))?;
    let v_net = IqlVNet::new(vb.pp("vnet"))?;
    seed_varmap_deterministic(&varmap, cfg.seed, device)?;

    let mut opt = AdamW::new(
        varmap.all_vars(),
        ParamsAdamW {
            lr: cfg.learning_rate,
            ..Default::default()
        },
    )?;

    let mut final_loss = 0.0_f32;
    for _ in 0..cfg.steps {
        let q1_all = q1.forward(&s)?;
        let q2_all = q2.forward(&s)?;
        let q1_sa = q1_all.gather(&a, 1)?;
        let q2_sa = q2_all.gather(&a, 1)?;

        let loss = match cfg.algorithm {
            OfflineRlAlgorithm::Cql => {
                let next_q = q1
                    .forward(&ns)?
                    .minimum(&q2.forward(&ns)?)?
                    .detach()
                    .max_keepdim(1)?;
                let target = (&r + ((1.0 - &done)? * (cfg.gamma * &next_q)?)?)?;
                let td1 = ((&q1_sa - &target)?.sqr()? * &w)?.mean_all()?;
                let td2 = ((&q2_sa - &target)?.sqr()? * &w)?.mean_all()?;

                let cql_pen1 = cql_logsumexp_penalty(&q1_all, &q1_sa, &w)?;
                let cql_pen2 = cql_logsumexp_penalty(&q2_all, &q2_sa, &w)?;
                let td_sum = ((td1 + td2)? * 0.5)?;
                let pen_sum = (((cql_pen1 + cql_pen2)? * 0.5)? * cfg.cql_alpha)?;
                (td_sum + pen_sum)?
            }
            OfflineRlAlgorithm::Iql => {
                // 1. Expectile regression loss on V(s) against detached min(Q1(s,a), Q2(s,a))
                let q_min_sa = q1_sa.minimum(&q2_sa)?.detach();
                let v_s = v_net.forward(&s)?;
                let diff = (&q_min_sa - &v_s)?;
                let tau_pos = diff.ge(0.0_f32)?.to_dtype(candle_core::DType::F32)?;
                let exp_weight =
                    ((&tau_pos * cfg.iql_tau)? + ((1.0 - &tau_pos)? * (1.0 - cfg.iql_tau))?)?;
                let v_loss = ((diff.sqr()? * exp_weight)? * &w)?.mean_all()?;

                // 2. Bellman backup using detached V(s') (zero OOD action query!)
                let v_next = v_net.forward(&ns)?.detach();
                let target = (&r + ((1.0 - &done)? * (cfg.gamma * &v_next)?)?)?;
                let q1_loss = ((&q1_sa - &target)?.sqr()? * &w)?.mean_all()?;
                let q2_loss = ((&q2_sa - &target)?.sqr()? * &w)?.mean_all()?;
                (v_loss + ((q1_loss + q2_loss)? * 0.5)?)?
            }
        };

        final_loss = loss.to_scalar::<f32>()?;
        if !final_loss.is_finite() {
            return Err(MlError::Validation("non-finite offline RL loss".to_owned()));
        }
        opt.backward_step(&loss)?;
    }

    Ok(TrainedOfflinePolicy {
        varmap,
        q1,
        q2,
        meta: OfflineRlArtifactMeta {
            algorithm: cfg.algorithm,
            seed: cfg.seed,
            final_loss,
            transition_count: n,
            weights_blake3_hex: String::new(),
            state_dim: STATE_DIM,
            num_actions: NUM_ACTIONS,
        },
    })
}

/// Checks CPU vs active hardware device (`select_device()`) Q-value parity (`<= 1e-4`).
pub fn verify_cpu_metal_parity(
    transitions: &[WeightedOfflineTransition],
    cfg: &OfflineRlConfig,
) -> Result<f32, MlError> {
    let cpu_policy = train_offline_rl_policy(transitions, cfg, &Device::Cpu)?;
    let accel_dev = select_device();
    let accel_policy = train_offline_rl_policy(transitions, cfg, &accel_dev)?;

    let probe = &transitions[0].state;
    let q_cpu = cpu_policy.evaluate_q(probe, &Device::Cpu)?;
    let q_accel = accel_policy.evaluate_q(probe, &accel_dev)?;

    let mut max_delta = 0.0_f32;
    for i in 0..NUM_ACTIONS {
        let d = (q_cpu[i] - q_accel[i]).abs();
        if !d.is_finite() {
            return Err(MlError::Validation("non-finite parity Q value".to_owned()));
        }
        if d > max_delta {
            max_delta = d;
        }
    }
    Ok(max_delta)
}

fn cql_logsumexp_penalty(q_all: &Tensor, q_sa: &Tensor, w: &Tensor) -> CandleResult<Tensor> {
    let m = q_all.max_keepdim(D::Minus1)?;
    let lse = (m.clone()
        + q_all
            .broadcast_sub(&m)?
            .exp()?
            .sum_keepdim(D::Minus1)?
            .log()?)?;
    ((lse - q_sa)? * w)?.mean_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_batch() -> Vec<WeightedOfflineTransition> {
        let mut out = Vec::new();
        for i in 0..24_usize {
            let mut s = [0.0_f32; STATE_DIM];
            let mut ns = [0.0_f32; STATE_DIM];
            s[i % STATE_DIM] = 1.0;
            s[(i + 7) % STATE_DIM] = -0.35;
            ns[(i + 1) % STATE_DIM] = 0.8;
            let weight = match i % 3 {
                0 => 10_000,
                1 => 6_500,
                _ => 4_000,
            };
            out.push(WeightedOfflineTransition {
                state: s,
                action: (i % NUM_ACTIONS) as u8,
                net_pnl_bps: if i % 2 == 0 { 120 } else { -45 },
                cvar_tail_penalty_bps: 100,
                next_state: ns,
                done: i % 4 == 3,
                source_weight_bps: weight,
            });
        }
        out
    }

    #[test]
    fn cvar_reward_shaping_cql_iql_safetensors_and_cpu_metal_parity() {
        // Exact integer CVaR tail penalty: 120 - ((30 * 100) / 100) = 90 bps
        assert_eq!(shaped_reward_bps(120, 100), 90);
        assert_eq!(shaped_reward_bps(-45, 200), -105);

        let batch = sample_batch();

        // Train CQL
        let cql_cfg = OfflineRlConfig {
            algorithm: OfflineRlAlgorithm::Cql,
            steps: 6,
            ..Default::default()
        };
        let mut cql_pol = train_offline_rl_policy(&batch, &cql_cfg, &Device::Cpu).unwrap();
        assert!(cql_pol.meta.final_loss.is_finite());

        // Train IQL (tau = 0.7) + export safetensors + JSON metadata
        let iql_cfg = OfflineRlConfig {
            algorithm: OfflineRlAlgorithm::Iql,
            steps: 6,
            ..Default::default()
        };
        let mut iql_pol = train_offline_rl_policy(&batch, &iql_cfg, &Device::Cpu).unwrap();
        assert!(iql_pol.meta.final_loss.is_finite());

        let tmp = std::env::temp_dir().join(format!("tf_offline_rl_{}", uuid::Uuid::now_v7()));
        let w_path = tmp.join("iql_policy.safetensors");
        let m_path = tmp.join("iql_policy.meta.json");
        let hash = iql_pol.export_safetensors(&w_path, &m_path).unwrap();
        assert_eq!(hash.len(), 64);
        assert!(w_path.exists());
        assert!(m_path.exists());

        let w2 = tmp.join("cql_policy.safetensors");
        let m2 = tmp.join("cql_policy.meta.json");
        let hash2 = cql_pol.export_safetensors(&w2, &m2).unwrap();
        assert_eq!(hash2.len(), 64);

        // CPU vs Metal parity <= 1e-4
        let parity_delta = verify_cpu_metal_parity(&batch, &iql_cfg).unwrap();
        assert!(
            parity_delta <= MAX_CPU_METAL_PARITY_DELTA,
            "CPU vs Metal parity delta {parity_delta} > {MAX_CPU_METAL_PARITY_DELTA}"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
