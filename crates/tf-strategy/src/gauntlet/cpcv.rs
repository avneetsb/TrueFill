//! Stage 2: Combinatorial Purged Cross-Validation (`CPCV`, `N = 6, k = 2` -> `15` paths)
//! with holding-interval purge and `1.0%` post-test embargo (`tf-p3-f4-t5`, `SUB-C04 §4.2`).

use serde::{Deserialize, Serialize};
use tf_core::Provenance;

/// Number of chronological contiguous groups in C04 CPCV (`N = 6`).
pub const CPCV_N_GROUPS: usize = 6;
/// Number of held-out test groups per combinatorial path (`k = 2` -> `C(6, 2) = 15` paths).
pub const CPCV_K_TEST: usize = 2;
/// Exact combinatorial path count `C(6, 2) = 15`.
pub const CPCV_PATH_COUNT: usize = 15;
/// Embargo fraction (`1.0%` of total bars dropped immediately after each test block).
pub const CPCV_EMBARGO_FRACTION: f64 = 0.01;
/// Minimum required median OOS path annualized Sharpe (`>= 1.00`).
pub const CPCV_MIN_MEDIAN_SHARPE: f64 = 1.00;
/// Minimum required positive-Sharpe paths (`>= 12 / 15`).
pub const CPCV_MIN_POSITIVE_PATHS: usize = 12;

/// Single completed trade observation evaluated across the gauntlet stages.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GauntletTrade {
    /// Chronological entry bar index (`0..total_bars`).
    pub entry_bar: usize,
    /// Chronological exit bar index (`>= entry_bar`).
    pub exit_bar: usize,
    /// Decision UTC timestamp in nanoseconds (for `PIT` validation).
    pub decision_ts_ns: i64,
    /// Latest feature/rule availability timestamp (`<= decision_ts_ns` for valid PIT).
    pub as_of_ts_ns: i64,
    /// Net return of this trade as a decimal fraction of risk capital (e.g. `+0.0045` = `+45 bps`).
    pub net_return: f64,
    /// Gross return prior to transaction costs.
    pub gross_return: f64,
    /// Realized net P&L in exact paise (`i64`).
    pub net_pnl_paise: i64,
    /// Data origin provenance of the bar/tick (`LIVE_REAL=1`, `HIST_REAL=2`, `BACKFILL_SYNTH=3`, `FULL_SYNTH=4`).
    pub provenance: Provenance,
}

/// Output metrics of Stage-2 CPCV evaluation across all `15` paths.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CpcvResult {
    /// Annualized OOS Sharpe across each of the `15` combinatorial paths.
    pub path_sharpes: [f64; CPCV_PATH_COUNT],
    /// Annualized IS Sharpe on the corresponding purged+embargoed training sets.
    pub train_sharpes: [f64; CPCV_PATH_COUNT],
    /// Median OOS path Sharpe.
    pub median_sharpe: f64,
    /// Count of paths with strictly positive OOS Sharpe (`0..=15`).
    pub positive_paths: usize,
    /// Total training trades purged or embargoed across all 15 splits.
    pub purged_or_embargoed_trades: usize,
    /// True iff `median_sharpe >= 1.00 && positive_paths >= 12`.
    pub passed: bool,
}

/// Enumerate all `C(6, 2) = 15` canonical `(G_i, G_j)` test-group pairs (`0 <= i < j < 6`).
#[must_use]
pub const fn cpcv_test_pairs() -> [(usize, usize); CPCV_PATH_COUNT] {
    [
        (0, 1),
        (0, 2),
        (0, 3),
        (0, 4),
        (0, 5),
        (1, 2),
        (1, 3),
        (1, 4),
        (1, 5),
        (2, 3),
        (2, 4),
        (2, 5),
        (3, 4),
        (3, 5),
        (4, 5),
    ]
}

/// Compute annualized Sharpe ratio from trade/period return slice (`sqrt(252)` scaling).
#[must_use]
pub fn annualized_sharpe(returns: &[f64]) -> f64 {
    if returns.len() < 2 {
        return 0.0;
    }
    let n = returns.len() as f64;
    let mean = returns.iter().copied().sum::<f64>() / n;
    let var = returns
        .iter()
        .map(|&r| {
            let d = r - mean;
            d * d
        })
        .sum::<f64>()
        / ((returns.len() - 1) as f64);
    let std = libm::sqrt(var.max(0.0));
    if std <= 1e-12 {
        if mean > 1e-12 {
            10.0
        } else if mean < -1e-12 {
            -10.0
        } else {
            0.0
        }
    } else {
        (mean / std) * libm::sqrt(252.0)
    }
}

/// Compute exact median of a non-empty `f64` slice deterministically.
#[must_use]
pub fn median_f64(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        0.5 * (sorted[mid - 1] + sorted[mid])
    }
}

/// Evaluate Stage-2 CPCV (`N = 6, k = 2`, `15` paths) with holding-interval purge and `1%` embargo.
#[must_use]
pub fn evaluate_cpcv(trades: &[GauntletTrade], total_bars: usize) -> CpcvResult {
    let bars = total_bars.max(CPCV_N_GROUPS);
    let group_len = (bars / CPCV_N_GROUPS).max(1);
    let embargo_bars = libm::ceil((bars as f64) * CPCV_EMBARGO_FRACTION) as usize;
    let pairs = cpcv_test_pairs();

    let mut path_sharpes = [0.0_f64; CPCV_PATH_COUNT];
    let mut train_sharpes = [0.0_f64; CPCV_PATH_COUNT];
    let mut purged_total = 0usize;

    let group_bounds = |g: usize| -> (usize, usize) {
        let start = g * group_len;
        let end = if g + 1 == CPCV_N_GROUPS {
            bars
        } else {
            (g + 1) * group_len
        };
        (start, end)
    };

    for (path_idx, &(gi, gj)) in pairs.iter().enumerate() {
        let (si, ei) = group_bounds(gi);
        let (sj, ej) = group_bounds(gj);
        let mut oos_returns = Vec::new();
        let mut is_returns = Vec::new();

        for t in trades {
            let in_test_i = t.entry_bar >= si && t.entry_bar < ei;
            let in_test_j = t.entry_bar >= sj && t.entry_bar < ej;
            if in_test_i || in_test_j {
                oos_returns.push(t.net_return);
                continue;
            }
            // Purge rule: drop training trades whose holding interval overlaps test block [s, e)
            let overlaps_i = t.entry_bar < ei && t.exit_bar >= si;
            let overlaps_j = t.entry_bar < ej && t.exit_bar >= sj;
            // Embargo rule: drop training trades entering inside [e, e + embargo_bars)
            let embargoed_i = t.entry_bar >= ei && t.entry_bar < ei.saturating_add(embargo_bars);
            let embargoed_j = t.entry_bar >= ej && t.entry_bar < ej.saturating_add(embargo_bars);
            if overlaps_i || overlaps_j || embargoed_i || embargoed_j {
                purged_total += 1;
                continue;
            }
            is_returns.push(t.net_return);
        }

        path_sharpes[path_idx] = annualized_sharpe(&oos_returns);
        train_sharpes[path_idx] = annualized_sharpe(&is_returns);
    }

    let median_sharpe = median_f64(&path_sharpes);
    let positive_paths = path_sharpes.iter().filter(|&&sr| sr > 0.0).count();
    let passed =
        median_sharpe >= CPCV_MIN_MEDIAN_SHARPE && positive_paths >= CPCV_MIN_POSITIVE_PATHS;

    CpcvResult {
        path_sharpes,
        train_sharpes,
        median_sharpe,
        positive_paths,
        purged_or_embargoed_trades: purged_total,
        passed,
    }
}
