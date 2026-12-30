//! Stage 5a: Parameter Plateau Stability (`±10% / ±20%` single-axis perturbations + `20` seeded
//! Latin-hypercube joint draws, `retention >= 0.70`, `tf-p3-f4-t5`, `SUB-C04 §4.5`).

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

/// Minimum required plateau Sharpe retention ratio (`70%`).
pub const MIN_PLATEAU_RETENTION: f64 = 0.70;
/// Number of seeded Latin-hypercube joint perturbation draws (`SUB-C04 §4.5`).
pub const LATIN_HYPERCUBE_DRAWS: usize = 20;

/// Stage-5a plateau test summary.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlateauResult {
    /// Unperturbed baseline Sharpe.
    pub base_sharpe: f64,
    /// Mean Sharpe across all single-axis and Latin-hypercube perturbations.
    pub mean_perturbed_sharpe: f64,
    /// Worst Sharpe observed across the `±10%` neighborhood.
    pub min_10pct_sharpe: f64,
    /// Overall retention ratio `mean_perturbed / base`.
    pub plateau_retention: f64,
    /// True iff `plateau_retention >= 0.70 && (min_10pct_sharpe / base) >= 0.70`.
    pub passed: bool,
}

/// Evaluate parameter plateau smoothness across `{-20%, -10%, +10%, +20%}` per dimension
/// plus `20` deterministic Latin-hypercube joint draws within `[-20%, +20%]`.
pub fn evaluate_parameter_plateau<F>(
    base_params: &[f64],
    base_sharpe: f64,
    seed: u64,
    mut eval_sharpe: F,
) -> PlateauResult
where
    F: FnMut(&[f64]) -> f64,
{
    if base_sharpe <= 1e-9 || base_params.is_empty() {
        return PlateauResult {
            base_sharpe,
            mean_perturbed_sharpe: base_sharpe,
            min_10pct_sharpe: base_sharpe,
            plateau_retention: if base_sharpe > 0.0 { 1.0 } else { 0.0 },
            passed: base_sharpe > 0.0,
        };
    }

    let mut all_scores = Vec::with_capacity(base_params.len() * 4 + LATIN_HYPERCUBE_DRAWS);
    let mut min_10pct = f64::INFINITY;
    let mut scratch = base_params.to_vec();

    // Single-axis {-20%, -10%, +10%, +20%}
    for dim in 0..base_params.len() {
        let orig = base_params[dim];
        for &mult in &[0.80, 0.90, 1.10, 1.20] {
            scratch[dim] = orig * mult;
            let sr = eval_sharpe(&scratch);
            all_scores.push(sr);
            if ((mult - 0.90).abs() < 1e-9 || (mult - 1.10).abs() < 1e-9) && sr < min_10pct {
                min_10pct = sr;
            }
        }
        scratch[dim] = orig;
    }

    // 20 seeded Latin-hypercube joint draws across [-20%, +20%]
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0x51A7_E400);
    let strata = LATIN_HYPERCUBE_DRAWS;
    let mut perms: Vec<Vec<usize>> = (0..base_params.len())
        .map(|_| {
            let mut p: Vec<usize> = (0..strata).collect();
            for i in (1..strata).rev() {
                let j = (rng.next_u32() as usize) % (i + 1);
                p.swap(i, j);
            }
            p
        })
        .collect();

    #[allow(clippy::needless_range_loop)]
    for draw in 0..strata {
        for (dim, &orig) in base_params.iter().enumerate() {
            let stratum = perms[dim][draw] as f64;
            let u = (rng.next_u64() >> 11) as f64 * (1.0 / ((1_u64 << 53) as f64));
            let frac = (stratum + u) / (strata as f64); // [0, 1)
            let mult = 0.80 + 0.40 * frac;
            scratch[dim] = orig * mult;
        }
        all_scores.push(eval_sharpe(&scratch));
    }
    let _ = &mut perms;

    let mean_perturbed = all_scores.iter().sum::<f64>() / (all_scores.len().max(1) as f64);
    let plateau_retention = mean_perturbed / base_sharpe;
    let min_10_ratio = min_10pct / base_sharpe;
    let passed =
        plateau_retention >= MIN_PLATEAU_RETENTION && min_10_ratio >= MIN_PLATEAU_RETENTION;

    PlateauResult {
        base_sharpe,
        mean_perturbed_sharpe: mean_perturbed,
        min_10pct_sharpe: min_10pct,
        plateau_retention,
        passed,
    }
}
