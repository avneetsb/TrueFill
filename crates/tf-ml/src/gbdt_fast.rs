//! Zero-allocation `16 B FlatTreeNode` evaluator and `PRE-C05-02` BLAKE3-256 `ml_model_hash`
//! verification (`tf-p4-f1-t3`, `#![forbid(unsafe_code)]`, `ARCH-01` pure deterministic).

use serde::{Deserialize, Serialize};

use crate::{FlatEnsemble, FlatTreeNode, MlError, STATE_DIM};

/// Domain separator bound into `PRE-C05-02` compiled GBDT artifact hashes.
pub const FLAT_ENSEMBLE_HASH_DOMAIN: &str = "truefill:c05:flat_gbdt:v1";

/// Serializable manifest paired with a compiled [`FlatEnsemble`] for tamper-proof loading.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlatEnsembleManifest {
    /// Expected 32-byte BLAKE3-256 hash (`ml_model_hash`).
    pub ml_model_hash: [u8; 32],
    /// Expected 32-byte BLAKE3 feature-schema hash (`PRE-C05-03`).
    pub feature_schema_hash: [u8; 32],
    /// Number of trees compiled.
    pub tree_count: usize,
    /// Total contiguous `16 B` nodes.
    pub node_count: usize,
}

/// Verified zero-allocation compiled GBDT runtime handle.
#[derive(Clone, Debug)]
pub struct VerifiedFlatEnsemble {
    /// Verified manifest.
    pub manifest: FlatEnsembleManifest,
    /// Contiguous `16 B`-aligned tree ensemble.
    pub ensemble: FlatEnsemble,
}

/// Compute canonical deterministic BLAKE3-256 hash over a [`FlatEnsemble`].
#[must_use]
pub fn compute_ensemble_hash(ensemble: &FlatEnsemble) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(FLAT_ENSEMBLE_HASH_DOMAIN.as_bytes());
    hasher.update(&ensemble.base_score.to_le_bytes());
    hasher.update(&(ensemble.roots.len() as u64).to_le_bytes());
    for &root in &ensemble.roots {
        hasher.update(&root.to_le_bytes());
    }
    hasher.update(&(ensemble.nodes.len() as u64).to_le_bytes());
    for node in &ensemble.nodes {
        hasher.update(&node.split_value.to_le_bytes());
        hasher.update(&node.left_child.to_le_bytes());
        hasher.update(&node.right_child.to_le_bytes());
        hasher.update(&node.feature_idx.to_le_bytes());
        hasher.update(&[node.missing_goes_left, node._pad]);
    }
    *hasher.finalize().as_bytes()
}

/// Build a signed manifest for a compiled [`FlatEnsemble`].
#[must_use]
pub fn build_manifest(
    ensemble: &FlatEnsemble,
    feature_schema_hash: [u8; 32],
) -> FlatEnsembleManifest {
    FlatEnsembleManifest {
        ml_model_hash: compute_ensemble_hash(ensemble),
        feature_schema_hash,
        tree_count: ensemble.roots.len(),
        node_count: ensemble.nodes.len(),
    }
}

/// Verify `PRE-C05-02` (`ml_model_hash` integrity) and `PRE-C05-03` (`feature_schema_hash` exact
/// match) before admitting a compiled ensemble onto the live C09 evaluation path.
pub fn load_verified_ensemble(
    ensemble: FlatEnsemble,
    manifest: &FlatEnsembleManifest,
    expected_feature_schema_hash: &[u8; 32],
) -> Result<VerifiedFlatEnsemble, MlError> {
    if &manifest.feature_schema_hash != expected_feature_schema_hash {
        return Err(MlError::FeatureSchemaMismatch);
    }
    let computed = compute_ensemble_hash(&ensemble);
    if computed != manifest.ml_model_hash {
        return Err(MlError::HashMismatch);
    }
    if ensemble.roots.len() != manifest.tree_count || ensemble.nodes.len() != manifest.node_count {
        return Err(MlError::InvalidTree(
            "manifest tree/node count mismatch against compiled ensemble",
        ));
    }
    Ok(VerifiedFlatEnsemble {
        manifest: manifest.clone(),
        ensemble,
    })
}

/// Deterministically synthesize a balanced depth-`depth` `FlatEnsemble` with `num_trees` trees
/// for benchmarking (`500` trees × depth `6` = `63,500` nodes = `~1.0 MiB`, or depth `5` = `~496 KiB`)
/// and unit/zero-alloc testing without requiring external weight files.
#[must_use]
pub fn build_synthetic_ensemble(num_trees: usize, depth: u32, seed: u64) -> FlatEnsemble {
    let nodes_per_tree = (1_usize << (depth + 1)) - 1;
    let internal_count = (1_usize << depth) - 1;
    let mut nodes = Vec::with_capacity(num_trees * nodes_per_tree);
    let mut roots = Vec::with_capacity(num_trees);
    let mut state = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);

    for t in 0..num_trees {
        let base = nodes.len() as u32;
        roots.push(base);
        for local in 0..nodes_per_tree {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            if local < internal_count {
                let left = (2 * local + 1) as u32;
                let right = (2 * local + 2) as u32;
                let feature_idx = (((state >> 32) as usize + t + local) % STATE_DIM) as u16;
                let threshold = ((((state >> 16) & 0xFFFF) as f32) / 65_535.0) * 2.0 - 1.0;
                nodes.push(FlatTreeNode {
                    split_value: threshold,
                    left_child: base + left,
                    right_child: base + right,
                    feature_idx,
                    missing_goes_left: u8::from((state & 1) == 0),
                    _pad: 0,
                });
            } else {
                let weight = ((((state >> 16) & 0xFFFF) as f32) / 65_535.0 - 0.5) * 0.02;
                nodes.push(FlatTreeNode {
                    split_value: weight,
                    left_child: 0,
                    right_child: 0,
                    feature_idx: u16::MAX,
                    missing_goes_left: 0,
                    _pad: 0,
                });
            }
        }
    }

    FlatEnsemble {
        base_score: 0.0,
        nodes,
        roots,
    }
}

impl VerifiedFlatEnsemble {
    /// Zero-allocation inference returning raw logit/margin score.
    #[inline]
    #[must_use]
    pub fn eval_row(&self, x: &[f32; STATE_DIM]) -> f32 {
        self.ensemble.eval_row(x)
    }

    /// Zero-allocation logistic probability `sigmoid(eval_row(x))` in `[0.0, 1.0]`.
    #[inline]
    #[must_use]
    pub fn predict_proba(&self, x: &[f32; STATE_DIM]) -> f32 {
        let z = self.ensemble.eval_row(x).clamp(-20.0, 20.0);
        1.0 / (1.0 + (-z).exp())
    }
}
