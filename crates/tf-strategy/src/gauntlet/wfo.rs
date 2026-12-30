//! Stage 3: Walk-Forward Optimization (`WFO`, `180d` train / `60d` OOS test stepped by `60d`,
//! `WFE = ann_oos / max(ann_is, 1e-6) >= 0.50`, `tf-p3-f4-t5`, `SUB-C04 §4.3`).

use serde::{Deserialize, Serialize};

use crate::gauntlet::cpcv::GauntletTrade;

/// Default WFO in-sample window length (trading days / bars-per-day scaled).
pub const WFO_TRAIN_DAYS: usize = 180;
/// Default WFO out-of-sample window length (`60` trading days).
pub const WFO_TEST_DAYS: usize = 60;
/// Minimum required Walk-Forward Efficiency (`>= 0.50`).
pub const WFO_MIN_EFFICIENCY: f64 = 0.50;

/// Single rolling walk-forward split summary.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WfoWindowStat {
    /// Window index.
    pub window_idx: usize,
    /// Annualized in-sample return.
    pub ann_return_is: f64,
    /// Annualized out-of-sample return.
    pub ann_return_oos: f64,
}

/// Output of Stage-3 Walk-Forward Optimization evaluation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WfoResult {
    /// Per-window IS vs OOS annualized return stats.
    pub windows: Vec<WfoWindowStat>,
    /// Mean annualized IS return across windows.
    pub mean_ann_is: f64,
    /// Mean annualized OOS return across windows.
    pub mean_ann_oos: f64,
    /// Walk-Forward Efficiency `mean_ann_oos / max(mean_ann_is, 1e-6)`.
    pub wfo_efficiency: f64,
    /// True iff `wfo_efficiency >= 0.50` and `mean_ann_oos > 0.0`.
    pub passed: bool,
}

/// Evaluate rolling `train_bars / test_bars` stepped by `test_bars` over chronological trades.
#[must_use]
pub fn evaluate_wfo(
    trades: &[GauntletTrade],
    total_bars: usize,
    train_bars: usize,
    test_bars: usize,
) -> WfoResult {
    let tr = train_bars.max(1);
    let te = test_bars.max(1);
    let mut windows = Vec::new();
    let mut start = 0usize;
    let mut idx = 0usize;

    while start + tr + te <= total_bars {
        let is_end = start + tr;
        let oos_end = is_end + te;

        let mut is_sum = 0.0;
        let mut is_cnt = 0usize;
        let mut oos_sum = 0.0;
        let mut oos_cnt = 0usize;

        for t in trades {
            if t.entry_bar >= start && t.exit_bar < is_end {
                is_sum += t.net_return;
                is_cnt += 1;
            } else if t.entry_bar >= is_end && t.entry_bar < oos_end {
                oos_sum += t.net_return;
                oos_cnt += 1;
            }
        }

        let ann_is = if is_cnt > 0 {
            (is_sum / (is_cnt as f64)) * 252.0
        } else {
            0.0
        };
        let ann_oos = if oos_cnt > 0 {
            (oos_sum / (oos_cnt as f64)) * 252.0
        } else {
            0.0
        };
        windows.push(WfoWindowStat {
            window_idx: idx,
            ann_return_is: ann_is,
            ann_return_oos: ann_oos,
        });
        idx += 1;
        start += te;
    }

    if windows.is_empty() {
        // Fallback single 75/25 chronological split when horizon < train + test
        let split = (total_bars * 3) / 4;
        let is_vals: Vec<f64> = trades
            .iter()
            .filter(|t| t.entry_bar < split)
            .map(|t| t.net_return)
            .collect();
        let oos_vals: Vec<f64> = trades
            .iter()
            .filter(|t| t.entry_bar >= split)
            .map(|t| t.net_return)
            .collect();
        let ann_is = if is_vals.is_empty() {
            0.0
        } else {
            (is_vals.iter().sum::<f64>() / (is_vals.len() as f64)) * 252.0
        };
        let ann_oos = if oos_vals.is_empty() {
            0.0
        } else {
            (oos_vals.iter().sum::<f64>() / (oos_vals.len() as f64)) * 252.0
        };
        windows.push(WfoWindowStat {
            window_idx: 0,
            ann_return_is: ann_is,
            ann_return_oos: ann_oos,
        });
    }

    let n = windows.len() as f64;
    let mean_ann_is = windows.iter().map(|w| w.ann_return_is).sum::<f64>() / n;
    let mean_ann_oos = windows.iter().map(|w| w.ann_return_oos).sum::<f64>() / n;
    let wfo_efficiency = if mean_ann_is <= 1e-6 {
        0.0
    } else {
        mean_ann_oos / mean_ann_is
    };
    let passed = mean_ann_oos > 0.0 && wfo_efficiency >= WFO_MIN_EFFICIENCY;

    WfoResult {
        windows,
        mean_ann_is,
        mean_ann_oos,
        wfo_efficiency,
        passed,
    }
}
