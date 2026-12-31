#![forbid(unsafe_code)]
//! TrueFill pure-Rust `16 B FlatTreeNode` GBDT inference and `candle-nn` CQL MLP.

use candle_core::{D, Device, Result as CandleResult, Tensor};
use candle_nn::{AdamW, Linear, Module, Optimizer, VarBuilder, linear};
use forust_ml as _;
use ndarray as _;
use rand_chacha as _;
use serde::Deserialize;
use thiserror::Error;

/// Canonical feature vector dimension shared across C05 GBDT and CQL.
pub const STATE_DIM: usize = 64;

/// Hidden layer width for the compact `64 -> 128 -> 128 -> 6` CQL MLP.
pub const HIDDEN_DIM: usize = 128;

/// Discrete action count (`Hold`, `TightenTrail`, `TrailToBreakeven`, `PartialBook`, `AddHedge`, `EarlyExit`).
pub const NUM_ACTIONS: usize = 6;

/// Out-of-fold Isotonic/Platt probability calibration, Kelly sizing & quantile stops (`tf-p4-f1-t4`).
pub mod calibration;
/// Non-widening safety clamp & C09 `5_000 µs` ML WAL timeout bridge (`tf-p4-f1-t5`).
pub mod clamp;
/// Pure-Rust `faer` Contextual Bandit (`LinUCB` + Bayesian Thompson, `tf-p4-f10-t3`).
pub mod contextual_bandit;
/// Conservative Q-Learning (CQL) Offline RL exit policy & Metal/CPU parity (`tf-p4-f2-t1`).
pub mod cql;
/// Doubly-Robust Off-Policy Evaluation (`DR-OPE`), 5-regime matrix & `ECE <= 0.04` gate (`tf-p4-f10-t4`).
pub mod dr_ope_gate;
/// 10-bin Laplace PSI, 50-trade rolling Brier drift detector & ablation lift gate (`tf-p4-f2-t2`, `tf-p4-f2-t5`).
pub mod drift;
/// Zero-allocation `16 B FlatTreeNode` verified manifest loader (`tf-p4-f1-t3`).
pub mod gbdt_fast;
/// Pure-Rust `CQL` + `IQL` offline RL trainer with `-0.30 * CVaR` tail penalty (`tf-p4-f10-t2`).
pub mod offline_rl;
/// Triple-Barrier dataset provenance guard (`PRE-C05-01`) & concurrency uniqueness weights (`tf-p4-f1-t2`).
pub mod triple_barrier;

/// Errors returned when compiling, verifying, calibrating, or training C05 ML models.
#[derive(Debug, Error)]
pub enum MlError {
    /// Failed to parse `forust-ml` JSON dump.
    #[error("invalid booster json: {0}")]
    Json(#[from] serde_json::Error),
    /// Tree node references invalid child index or feature index.
    #[error("invalid tree node invariant: {0}")]
    InvalidTree(&'static str),
    /// Dataset origin violated `PRE-C05-01` (must equal `C09_RECORD_L5`).
    #[error("PRE-C05-01 invalid dataset origin '{0}'; expected C09_RECORD_L5")]
    InvalidDatasetOrigin(String),
    /// Compiled model BLAKE3 hash diverged from signed manifest (`PRE-C05-02`).
    #[error("PRE-C05-02 compiled ml_model_hash mismatch (possible artifact tamper)")]
    HashMismatch,
    /// Feature schema digest diverged from active C04/C06 pipeline (`PRE-C05-03`).
    #[error("PRE-C05-03 feature_schema_hash mismatch")]
    FeatureSchemaMismatch,
    /// Calibration knots violated monotonicity or `[0, 1]` bounds (`PRE-C05-04`).
    #[error("PRE-C05-04 invalid calibration: {0}")]
    InvalidCalibration(String),
    /// Precondition failed (e.g. `PRE-C05-05` coverage or skipped fraction).
    #[error("ML precondition failed: {0}")]
    PreconditionFailed(String),
    /// Generic validation error.
    #[error("ML validation error: {0}")]
    Validation(String),
    /// Underlying `candle-core` tensor error.
    #[error("candle tensor error: {0}")]
    Candle(#[from] candle_core::Error),
}

/// Cache-aligned `16 B` flat decision-tree node (`8` nodes per `128 B` Apple Silicon cache line).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlatTreeNode {
    /// Split threshold for internal nodes; leaf weight when `feature_idx == u16::MAX`.
    pub split_value: f32,
    /// Left child index into `FlatEnsemble::nodes`.
    pub left_child: u32,
    /// Right child index into `FlatEnsemble::nodes`.
    pub right_child: u32,
    /// Feature index `0..64`, or `u16::MAX` sentinel marking a leaf node.
    pub feature_idx: u16,
    /// `1` if `NaN` routes to `left_child`, `0` if `NaN` routes to `right_child`.
    pub missing_goes_left: u8,
    /// Explicit zero padding for deterministic BLAKE3 hashing.
    pub _pad: u8,
}

const _: () = {
    assert!(core::mem::size_of::<FlatTreeNode>() == 16);
    assert!(core::mem::align_of::<FlatTreeNode>() == 16);
};

#[derive(Deserialize)]
struct ForustBoosterJson {
    base_score: f64,
    trees: Vec<ForustTreeJson>,
}

#[derive(Deserialize)]
struct ForustTreeJson {
    nodes: Vec<ForustNodeJson>,
}

#[derive(Deserialize)]
struct ForustNodeJson {
    weight_value: f32,
    split_value: f64,
    split_feature: usize,
    missing_node: usize,
    left_child: usize,
    #[allow(dead_code)]
    right_child: usize,
    is_leaf: bool,
}

/// Contiguous zero-allocation compiled GBDT ensemble.
#[derive(Clone, Debug)]
pub struct FlatEnsemble {
    /// Baseline logit/score offset added once per row.
    pub base_score: f32,
    /// Flattened nodes for all trees in contiguous memory.
    pub nodes: Vec<FlatTreeNode>,
    /// Starting index inside `nodes` for each tree.
    pub roots: Vec<u32>,
}

impl FlatEnsemble {
    /// Compile a `forust-ml 0.8.1` `json_dump()` string into contiguous `16 B FlatTreeNode` slices.
    pub fn from_forust_json(json: &str) -> Result<Self, MlError> {
        let parsed: ForustBoosterJson = serde_json::from_str(json)?;
        let mut nodes = Vec::new();
        let mut roots = Vec::with_capacity(parsed.trees.len());

        for tree in parsed.trees {
            let base =
                u32::try_from(nodes.len()).map_err(|_| MlError::InvalidTree("too many nodes"))?;
            let tree_len = tree.nodes.len();
            if tree_len == 0 {
                return Err(MlError::InvalidTree("empty tree"));
            }
            roots.push(base);
            for (local_idx, n) in tree.nodes.iter().enumerate() {
                if n.is_leaf {
                    nodes.push(FlatTreeNode {
                        split_value: n.weight_value,
                        left_child: 0,
                        right_child: 0,
                        feature_idx: u16::MAX,
                        missing_goes_left: 0,
                        _pad: 0,
                    });
                } else {
                    if n.split_feature >= STATE_DIM {
                        return Err(MlError::InvalidTree("feature_idx out of range"));
                    }
                    if n.left_child <= local_idx
                        || n.right_child <= local_idx
                        || n.left_child >= tree_len
                        || n.right_child >= tree_len
                    {
                        return Err(MlError::InvalidTree("child index out of bounds or cyclic"));
                    }
                    let missing_goes_left = u8::from(n.missing_node == n.left_child);
                    nodes.push(FlatTreeNode {
                        split_value: n.split_value as f32,
                        left_child: base + n.left_child as u32,
                        right_child: base + n.right_child as u32,
                        feature_idx: n.split_feature as u16,
                        missing_goes_left,
                        _pad: 0,
                    });
                }
            }
        }

        Ok(Self {
            base_score: parsed.base_score as f32,
            nodes,
            roots,
        })
    }

    /// Zero-allocation hot-path evaluation across a 64-feature state row.
    #[inline]
    #[must_use]
    pub fn eval_row(&self, x: &[f32; STATE_DIM]) -> f32 {
        let mut acc = self.base_score;
        for &root in &self.roots {
            let mut idx = root as usize;
            loop {
                let n = self.nodes[idx];
                if n.feature_idx == u16::MAX {
                    acc += n.split_value;
                    break;
                }
                let v = x[n.feature_idx as usize];
                let go_left = if v.is_nan() {
                    n.missing_goes_left != 0
                } else {
                    v < n.split_value
                };
                idx = if go_left { n.left_child } else { n.right_child } as usize;
            }
        }
        acc
    }
}

/// Compact `64 -> 128 -> 128 -> 6` CQL Q-network (`candle-nn`).
pub struct CqlQNet {
    fc1: Linear,
    fc2: Linear,
    out: Linear,
}

impl CqlQNet {
    /// Initialize layers from the provided `VarBuilder`.
    pub fn new(vb: VarBuilder<'_>) -> CandleResult<Self> {
        Ok(Self {
            fc1: linear(STATE_DIM, HIDDEN_DIM, vb.pp("fc1"))?,
            fc2: linear(HIDDEN_DIM, HIDDEN_DIM, vb.pp("fc2"))?,
            out: linear(HIDDEN_DIM, NUM_ACTIONS, vb.pp("out"))?,
        })
    }

    /// Forward pass returning Q-values for all `6` discrete actions.
    pub fn forward(&self, x: &Tensor) -> CandleResult<Tensor> {
        let h1 = self.fc1.forward(x)?.relu()?;
        let h2 = self.fc2.forward(&h1)?.relu()?;
        self.out.forward(&h2)
    }
}

/// Execute one Conservative Q-Learning (CQL) optimization step returning scalar loss.
#[allow(clippy::too_many_arguments)]
pub fn cql_step(
    q_net: &CqlQNet,
    q_target: &CqlQNet,
    opt: &mut AdamW,
    s: &Tensor,
    a: &Tensor,
    r: &Tensor,
    s_next: &Tensor,
    done: &Tensor,
    gamma: f64,
    alpha_cql: f64,
) -> CandleResult<f32> {
    let q_all = q_net.forward(s)?;
    let q_sa = q_all.gather(a, 1)?;
    let next_max = q_target.forward(s_next)?.detach().max_keepdim(1)?;
    let target = (r + ((1.0 - done)? * (gamma * &next_max)?)?)?;
    let td_loss = ((&q_sa - &target)?.sqr()?.mean_all()? * 0.5)?;
    let m = q_all.max_keepdim(D::Minus1)?;
    let lse = (m.clone()
        + q_all
            .broadcast_sub(&m)?
            .exp()?
            .sum_keepdim(D::Minus1)?
            .log()?)?;
    let total = (td_loss + (alpha_cql * (lse.mean_all()? - q_sa.mean_all()?)?)?)?;
    let scalar = total.to_scalar::<f32>()?;
    opt.backward_step(&total)?;
    Ok(scalar)
}

/// Prefer Apple Metal GPU on macOS, falling back cleanly to CPU.
#[must_use]
pub fn select_device() -> Device {
    #[cfg(target_os = "macos")]
    if let Ok(dev) = Device::new_metal(0) {
        return dev;
    }
    Device::Cpu
}

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-ml"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_tree_node_layout_exact() {
        assert_eq!(crate_name(), "tf-ml");
        assert_eq!(core::mem::size_of::<FlatTreeNode>(), 16);
        assert_eq!(core::mem::align_of::<FlatTreeNode>(), 16);
    }
}
