//! C06 correlation-capped (`<= 0.65`) & volatility-targeted (`12%`) portfolio allocator
//! backed by `faer 0.21.6` (or C15 `ComputeBackend::matmul_cov_amx` adapter) with Ledoit-Wolf
//! shrinkage (`delta_lw = 0.20`) and `PRE-C06-06` unapproved-to-Shadow enforcement (`tf-p4-f3-t5`).

use std::collections::BTreeMap;

use faer::Mat;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::RegimeError;

/// Ledoit-Wolf diagonal shrinkage weight (`0.20`).
pub const LEDOIT_WOLF_DELTA: f64 = 0.20;
/// Correlation threshold defining a correlated cluster (`0.65`).
pub const MAX_PORTFOLIO_CORR: f64 = 0.65;
/// Hard aggregate weight ceiling for any correlated cluster (`0.35`).
pub const MAX_CLUSTER_WEIGHT: f64 = 0.35;
/// Target annualized portfolio volatility (`12%`).
pub const TARGET_ANN_VOL: f64 = 0.12;
/// Trading days per Indian equity/F&O year (`252`).
pub const TRADING_DAYS_PER_YEAR: f64 = 252.0;

/// Pure deterministic covariance computation backend (implemented by [`FaerCovarianceBackend`]
/// and bridgeable to C15 `ComputeBackend::matmul_cov_amx`).
pub trait CovarianceBackend {
    /// Compute exact symmetric `cols × cols` sample covariance from row-major `rows × cols` matrix `x`.
    fn matmul_cov(
        &self,
        rows: usize,
        cols: usize,
        x: &[f64],
        out: &mut [f64],
    ) -> Result<(), RegimeError>;
}

/// Pure-Rust `faer 0.21.6` covariance backend (`ARCH-01` & `ARCH-02` compliant).
#[derive(Clone, Copy, Debug, Default)]
pub struct FaerCovarianceBackend;

impl CovarianceBackend for FaerCovarianceBackend {
    fn matmul_cov(
        &self,
        rows: usize,
        cols: usize,
        x: &[f64],
        out: &mut [f64],
    ) -> Result<(), RegimeError> {
        if rows < 2 || cols == 0 || x.len() != rows * cols || out.len() != cols * cols {
            return Err(RegimeError::DimensionMismatch(
                "covariance input/output dimensions invalid".to_string(),
            ));
        }
        // Center columns deterministically.
        let mut means = vec![0.0_f64; cols];
        for r in 0..rows {
            for c in 0..cols {
                means[c] += x[r * cols + c];
            }
        }
        for m in &mut means {
            *m /= rows as f64;
        }
        let centered = Mat::from_fn(rows, cols, |r, c| x[r * cols + c] - means[c]);
        let xtx = centered.transpose() * &centered;
        let denom = (rows - 1) as f64;
        for i in 0..cols {
            for j in 0..cols {
                let mut v = xtx[(i, j)] / denom;
                if i == j {
                    v = v.max(1e-12);
                }
                out[i * cols + j] = v;
            }
        }
        Ok(())
    }
}

/// Candidate strategy allocation input fed into [`allocate_portfolio`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrategyAllocationInput {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Current regime NIG affinity LCB score.
    pub affinity_lcb: f64,
    /// True ONLY when strategy holds an active C18 live certificate (`PRE-C06-06`).
    pub c18_approved_live: bool,
    /// Daily return history (length `T >= 2`, aligned across all strategies).
    pub daily_returns: Vec<f64>,
}

/// Allocation execution mode emitted per strategy (`PRE-C06-06`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AllocationMode {
    /// Live capital allocation permitted.
    Live,
    /// Shadow-only tracking (forced for unapproved strategies or non-positive affinity).
    Shadow,
}

/// Per-strategy portfolio allocation output.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrategyAllocationResult {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Assigned mode (`Shadow` forced whenever `!c18_approved_live`).
    pub mode: AllocationMode,
    /// Final portfolio weight in `[0.0, 1.0]`.
    pub weight: f64,
    /// Assigned correlation cluster ID (`0..M`).
    pub cluster_id: usize,
}

/// Full output returned by [`allocate_portfolio`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortfolioAllocation {
    /// Per-strategy results in input order.
    pub allocations: Vec<StrategyAllocationResult>,
    /// Applied volatility scale factor `k_vol = min(1.0, 0.12 / sigma_p)` (`<= 1.0`).
    pub k_vol: f64,
    /// Estimated ex-ante annualized portfolio volatility after scaling.
    pub annualized_portfolio_vol: f64,
    /// Maximum pairwise correlation observed among live-weighted strategies.
    pub max_live_pairwise_corr: f64,
    /// Aggregate weight per correlation cluster (each strictly `<= 0.35`).
    pub cluster_weights: BTreeMap<usize, f64>,
}

/// Compute Ledoit-Wolf shrunk covariance, enforce correlation cluster cap (`Corr > 0.65 -> sum w <= 0.35`),
/// scale by `k_vol = min(1.0, 0.12 / sigma_p)` (further capped by `tail_weight_cap <= 1.0`),
/// and force every unapproved strategy to `AllocationMode::Shadow` (`PRE-C06-06`).
pub fn allocate_portfolio(
    backend: &dyn CovarianceBackend,
    strategies: &[StrategyAllocationInput],
    tail_weight_cap: f64,
) -> Result<PortfolioAllocation, RegimeError> {
    let m = strategies.len();
    if m == 0 {
        return Ok(PortfolioAllocation {
            allocations: Vec::new(),
            k_vol: 1.0,
            annualized_portfolio_vol: 0.0,
            max_live_pairwise_corr: 0.0,
            cluster_weights: BTreeMap::new(),
        });
    }

    let t = strategies[0].daily_returns.len();
    if t < 2 || strategies.iter().any(|s| s.daily_returns.len() != t) {
        return Err(RegimeError::DimensionMismatch(
            "all strategies must supply aligned daily_returns of length >= 2".to_string(),
        ));
    }

    // 1. Pack T × M return matrix and compute sample covariance via backend (AMX / faer).
    let mut x = vec![0.0_f64; t * m];
    for (c, s) in strategies.iter().enumerate() {
        for (r, &ret) in s.daily_returns.iter().enumerate() {
            x[r * m + c] = if ret.is_finite() { ret } else { 0.0 };
        }
    }
    let mut cov = vec![0.0_f64; m * m];
    backend.matmul_cov(t, m, &x, &mut cov)?;

    // 2. Apply Ledoit-Wolf diagonal shrinkage (delta_lw = 0.20) toward scaled identity.
    let avg_var = (0..m).map(|i| cov[i * m + i]).sum::<f64>() / (m as f64);
    for i in 0..m {
        for j in 0..m {
            let target = if i == j { avg_var.max(1e-12) } else { 0.0 };
            cov[i * m + j] =
                (1.0 - LEDOIT_WOLF_DELTA) * cov[i * m + j] + LEDOIT_WOLF_DELTA * target;
        }
    }

    // 3. Build correlation matrix & connected components where Corr_ij > MAX_PORTFOLIO_CORR (0.65).
    let mut corr = vec![0.0_f64; m * m];
    for i in 0..m {
        let si = cov[i * m + i].max(1e-12).sqrt();
        for j in 0..m {
            let sj = cov[j * m + j].max(1e-12).sqrt();
            corr[i * m + j] = (cov[i * m + j] / (si * sj)).clamp(-1.0, 1.0);
        }
    }

    let mut parent: Vec<usize> = (0..m).collect();
    fn find_root(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    }
    for i in 0..m {
        for j in (i + 1)..m {
            if corr[i * m + j] > MAX_PORTFOLIO_CORR {
                let ri = find_root(&mut parent, i);
                let rj = find_root(&mut parent, j);
                if ri != rj {
                    parent[rj] = ri;
                }
            }
        }
    }
    let cluster_ids: Vec<usize> = (0..m).map(|i| find_root(&mut parent, i)).collect();

    // 4. Raw weights strictly for C18-approved strategies with positive affinity (PRE-C06-06).
    let mut weights = vec![0.0_f64; m];
    let mut sum_raw = 0.0_f64;
    for (i, s) in strategies.iter().enumerate() {
        if s.c18_approved_live && s.affinity_lcb.is_finite() && s.affinity_lcb > 0.0 {
            let vol = cov[i * m + i].max(1e-12).sqrt();
            let raw = s.affinity_lcb / vol;
            weights[i] = raw;
            sum_raw += raw;
        }
    }
    if sum_raw > 0.0 {
        for w in &mut weights {
            *w /= sum_raw;
        }
    }

    // 5. Enforce hard correlated cluster cap (sum w_c <= MAX_CLUSTER_WEIGHT = 0.35).
    let mut cluster_totals: BTreeMap<usize, f64> = BTreeMap::new();
    for i in 0..m {
        *cluster_totals.entry(cluster_ids[i]).or_insert(0.0) += weights[i];
    }
    for (cid, &tot) in &cluster_totals {
        if tot > MAX_CLUSTER_WEIGHT {
            let scale = MAX_CLUSTER_WEIGHT / tot;
            for i in 0..m {
                if cluster_ids[i] == *cid {
                    weights[i] *= scale;
                }
            }
        }
    }

    // 6. Compute portfolio variance w^T Sigma w and scale uniformly by k_vol = min(1.0, 0.12 / sigma_p).
    let mut port_var_daily = 0.0_f64;
    for i in 0..m {
        for j in 0..m {
            port_var_daily += weights[i] * weights[j] * cov[i * m + j];
        }
    }
    let sigma_p_ann = (port_var_daily.max(0.0) * TRADING_DAYS_PER_YEAR).sqrt();
    let base_k_vol = if sigma_p_ann > 1e-12 {
        (TARGET_ANN_VOL / sigma_p_ann).min(1.0)
    } else {
        1.0
    };
    let tail_cap = tail_weight_cap.clamp(0.0, 1.0);
    let k_vol = base_k_vol.min(tail_cap).clamp(0.0, 1.0);
    for w in &mut weights {
        *w *= k_vol;
    }

    let mut final_cluster_weights: BTreeMap<usize, f64> = BTreeMap::new();
    let mut max_live_pairwise_corr = 0.0_f64;
    for i in 0..m {
        if weights[i] > 0.0 {
            *final_cluster_weights.entry(cluster_ids[i]).or_insert(0.0) += weights[i];
            for j in (i + 1)..m {
                if weights[j] > 0.0 && corr[i * m + j] > max_live_pairwise_corr {
                    max_live_pairwise_corr = corr[i * m + j];
                }
            }
        }
    }

    let allocations = strategies
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mode = if s.c18_approved_live && weights[i] > 0.0 {
                AllocationMode::Live
            } else {
                AllocationMode::Shadow
            };
            StrategyAllocationResult {
                strategy_id: s.strategy_id,
                mode,
                weight: if mode == AllocationMode::Live {
                    weights[i]
                } else {
                    0.0
                },
                cluster_id: cluster_ids[i],
            }
        })
        .collect();

    Ok(PortfolioAllocation {
        allocations,
        k_vol,
        annualized_portfolio_vol: sigma_p_ann * k_vol,
        max_live_pairwise_corr,
        cluster_weights: final_cluster_weights,
    })
}
