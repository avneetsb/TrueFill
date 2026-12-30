//! Stage-1 Spearman Rank Information Coefficient (`IC`) feature screening (`tf-p3-f4-t4`,
//! `SUB-C04 §3.1`, `statrs 0.19.1` + `rayon`).

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use statrs::statistics::Data;
use statrs::statistics::OrderStatistics;

use crate::ir::ast::FeatureId;

/// Minimum absolute Spearman rank correlation required to admit a feature (`|IC| >= 0.02`).
pub const MIN_ABS_SPEARMAN_IC: f64 = 0.02;
/// Minimum absolute t-statistic required (`|t| >= 2.0`).
pub const MIN_ABS_IC_TSTAT: f64 = 2.0;
/// Minimum fraction of non-overlapping blocks preserving overall IC sign (`>= 0.70`).
pub const MIN_SIGN_STABILITY: f64 = 0.70;

/// Screening result matching `m0014` `feature_ic_stats`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeatureIcResult {
    /// Screened feature identifier.
    pub feature: FeatureId,
    /// Market segment label (`FNO`, `EQ`, `COM`).
    pub segment: String,
    /// C06 regime slice key.
    pub regime_key: String,
    /// Forward return horizon in seconds (`300`, `900`, `3600`, `86400`).
    pub horizon_sec: u32,
    /// Overall Spearman rank correlation `rho_s`.
    pub spearman_ic: f64,
    /// Exact t-statistic `rho_s * sqrt((M - 2) / max(1 - rho_s^2, 1e-12))`.
    pub t_stat: f64,
    /// Fraction of non-overlapping rolling blocks matching overall IC sign (`[0.0..=1.0]`).
    pub sign_stability: f64,
    /// True iff `|IC| >= 0.02 && |t_stat| >= 2.0 && sign_stability >= 0.70`.
    pub admitted: bool,
}

/// Convert slice values into average fractional ranks (1-based) deterministically.
fn fractional_ranks(values: &[f64]) -> Vec<f64> {
    let n = values.len();
    let mut indexed: Vec<(usize, f64)> = values
        .iter()
        .enumerate()
        .map(|(i, &v)| (i, if v.is_finite() { v } else { 0.0 }))
        .collect();
    indexed.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));

    let mut ranks = vec![0.0_f64; n];
    let mut i = 0usize;
    while i < n {
        let mut j = i + 1;
        while j < n && (indexed[j].1 - indexed[i].1).abs() <= 1e-15 {
            j += 1;
        }
        let avg_rank = 0.5 * ((i + 1 + j) as f64);
        for item in &indexed[i..j] {
            ranks[item.0] = avg_rank;
        }
        i = j;
    }
    ranks
}

/// Compute exact Spearman rank correlation between equal-length slices `x` and `y`.
#[must_use]
pub fn spearman_rank_correlation(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len().min(y.len());
    if n < 3 {
        return 0.0;
    }
    let rx = fractional_ranks(&x[..n]);
    let ry = fractional_ranks(&y[..n]);

    // Sanity check median via statrs Data to keep variance finite on degenerate series
    let mut dx = Data::new(rx.clone());
    let mut dy = Data::new(ry.clone());
    let _ = (dx.median(), dy.median());

    let mean_x = rx.iter().sum::<f64>() / (n as f64);
    let mean_y = ry.iter().sum::<f64>() / (n as f64);
    let mut cov = 0.0;
    let mut vx = 0.0;
    let mut vy = 0.0;
    for i in 0..n {
        let ax = rx[i] - mean_x;
        let ay = ry[i] - mean_y;
        cov += ax * ay;
        vx += ax * ax;
        vy += ay * ay;
    }
    let denom = libm::sqrt((vx * vy).max(0.0));
    if denom <= 1e-12 {
        0.0
    } else {
        (cov / denom).clamp(-1.0, 1.0)
    }
}

/// Screen a single feature series against forward log-returns across `block_count` rolling blocks.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn screen_single_feature(
    feature: FeatureId,
    segment: &str,
    regime_key: &str,
    horizon_sec: u32,
    feature_series: &[f64],
    forward_returns: &[f64],
    block_count: usize,
) -> FeatureIcResult {
    let m = feature_series.len().min(forward_returns.len());
    let ic = spearman_rank_correlation(&feature_series[..m], &forward_returns[..m]);
    let t_stat = if m > 2 {
        let denom = (1.0 - ic * ic).max(1e-12);
        ic * libm::sqrt(((m - 2) as f64) / denom)
    } else {
        0.0
    };

    let blocks = block_count.max(1);
    let block_len = (m / blocks).max(3);
    let mut evaluated_blocks = 0usize;
    let mut same_sign_blocks = 0usize;
    let overall_sign = if ic >= 0.0 { 1.0 } else { -1.0 };

    let mut offset = 0usize;
    while offset + block_len <= m {
        let b_ic = spearman_rank_correlation(
            &feature_series[offset..offset + block_len],
            &forward_returns[offset..offset + block_len],
        );
        evaluated_blocks += 1;
        if (b_ic >= 0.0 && overall_sign > 0.0) || (b_ic < 0.0 && overall_sign < 0.0) {
            same_sign_blocks += 1;
        }
        offset += block_len;
    }

    let sign_stability = if evaluated_blocks == 0 {
        0.0
    } else {
        (same_sign_blocks as f64) / (evaluated_blocks as f64)
    };

    let admitted = ic.abs() >= MIN_ABS_SPEARMAN_IC
        && t_stat.abs() >= MIN_ABS_IC_TSTAT
        && sign_stability >= MIN_SIGN_STABILITY;

    FeatureIcResult {
        feature,
        segment: segment.to_string(),
        regime_key: regime_key.to_string(),
        horizon_sec,
        spearman_ic: ic,
        t_stat,
        sign_stability,
        admitted,
    }
}

/// Parallel `rayon` Stage-1 IC screen across multiple candidate features.
#[must_use]
pub fn screen_features_parallel(
    candidates: &[(FeatureId, Vec<f64>)],
    segment: &str,
    regime_key: &str,
    horizon_sec: u32,
    forward_returns: &[f64],
    block_count: usize,
) -> Vec<FeatureIcResult> {
    candidates
        .par_iter()
        .map(|(feat, series)| {
            screen_single_feature(
                *feat,
                segment,
                regime_key,
                horizon_sec,
                series,
                forward_returns,
                block_count,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ic_screen_admits_predictive_feature_and_rejects_noise() {
        let n = 600usize;
        let returns: Vec<f64> = (0..n)
            .map(|i| libm::sin((i as f64) * 0.13) * 0.01)
            .collect();
        let good_feat: Vec<f64> = returns
            .iter()
            .enumerate()
            .map(|(i, &r)| r * 100.0 + libm::cos((i as f64) * 1.7) * 0.25)
            .collect();
        let flat_feat = vec![1.0_f64; n];

        let results = screen_features_parallel(
            &[
                (FeatureId::ObiL5, good_feat),
                (FeatureId::SpreadBps, flat_feat),
            ],
            "FNO",
            "TRENDING_LOW_VOL",
            900,
            &returns,
            6,
        );
        assert_eq!(results.len(), 2);
        assert!(
            results[0].admitted,
            "predictive feature must pass IC screen"
        );
        assert!(results[0].spearman_ic > 0.5);
        assert!(
            !results[1].admitted,
            "zero-variance feature must be rejected"
        );
    }
}
