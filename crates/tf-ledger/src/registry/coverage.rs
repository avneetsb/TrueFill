//! Seven-dimension coverage matrix SQL/in-memory aggregator (`tf-p3-f3-t5`) computing all 5
//! canonical `cell_status` values (`UNEXPLORED`, `EXPLORING`, `EXHAUSTED_DEAD`, `WINNER_FOUND`,
//! `RETIRED_ONLY`) over active (`is_stale = false`) `registry_trials`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::registry::claim::{CoverageDimensions, RegistryTrialRow, TrialVerdict};

/// Exhaustion threshold: `>= 5` failed trials with `0` passes classifies a cell `EXHAUSTED_DEAD`.
pub const EXHAUSTED_DEAD_MIN_FAILS: usize = 5;

/// Five canonical coverage cell classifications (UI v3 `tf-p3-f8-t2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CellStatus {
    /// Zero active trials tested in this 7D cell.
    Unexplored,
    /// Trials in progress or `< 5` failed trials with no winner yet.
    Exploring,
    /// `>= 5` failed trials with zero winners -> dead zone!
    ExhaustedDead,
    /// At least one active passing winner discovered.
    WinnerFound,
    /// Only retired strategies remain (all under approval gates retirement / zombie cooldown).
    RetiredOnly,
}

/// Aggregated statistics for a single 7-dimension coverage coordinate cell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CoverageCell {
    /// Seven-dimension coordinate.
    pub dims: CoverageDimensions,
    /// Classified cell status.
    pub cell_status: CellStatus,
    /// Total active (`is_stale = false`) trials in this cell.
    pub total_trials: usize,
    /// Passing trials.
    pub passed_count: usize,
    /// Failed trials.
    pub failed_count: usize,
    /// In-flight trials.
    pub in_flight_count: usize,
    /// Retired trials.
    pub retired_count: usize,
    /// Best observed OOS Sharpe ratio in this cell.
    pub best_oos_sharpe: Option<f32>,
}

/// Full 7D coverage matrix response payload served by `GET /api/v1/registry/coverage`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CoverageMatrixReport {
    /// Aggregated cells (including explicitly registered `UNEXPLORED` target cells).
    pub cells: Vec<CoverageCell>,
    /// Count per [`CellStatus`].
    pub unexplored_cells: usize,
    /// Cells currently exploring.
    pub exploring_cells: usize,
    /// Exhausted dead-zone cells.
    pub exhausted_dead_cells: usize,
    /// Cells with at least one passing winner.
    pub winner_found_cells: usize,
    /// Retired-only cells.
    pub retired_only_cells: usize,
}

/// Aggregate active (`is_stale == false`) trials + optional planned target cells into a
/// deterministic 7-dimension [`CoverageMatrixReport`].
#[must_use]
pub fn compute_coverage_matrix(
    trials: &[RegistryTrialRow],
    planned_cells: &[CoverageDimensions],
) -> CoverageMatrixReport {
    let mut grouped: BTreeMap<CoverageDimensions, Vec<&RegistryTrialRow>> = BTreeMap::new();
    for dims in planned_cells {
        grouped.entry(dims.clone()).or_default();
    }
    for t in trials {
        if !t.is_stale {
            grouped.entry(t.dims.clone()).or_default().push(t);
        }
    }

    let mut cells = Vec::with_capacity(grouped.len());
    let mut unexplored_cells = 0_usize;
    let mut exploring_cells = 0_usize;
    let mut exhausted_dead_cells = 0_usize;
    let mut winner_found_cells = 0_usize;
    let mut retired_only_cells = 0_usize;

    for (dims, rows) in grouped {
        let mut passed_count = 0_usize;
        let mut failed_count = 0_usize;
        let mut in_flight_count = 0_usize;
        let mut retired_count = 0_usize;
        let mut best_oos_sharpe: Option<f32> = None;

        for r in &rows {
            match r.verdict {
                TrialVerdict::Passed => passed_count += 1,
                TrialVerdict::Failed => failed_count += 1,
                TrialVerdict::InFlight => in_flight_count += 1,
                TrialVerdict::RetiredWithReason => retired_count += 1,
            }
            if let Some(sh) = r.oos_sharpe {
                best_oos_sharpe = Some(best_oos_sharpe.map_or(sh, |cur| cur.max(sh)));
            }
        }

        let total_trials = rows.len();
        let cell_status = if total_trials == 0 {
            unexplored_cells += 1;
            CellStatus::Unexplored
        } else if passed_count > 0 {
            winner_found_cells += 1;
            CellStatus::WinnerFound
        } else if retired_count == total_trials {
            retired_only_cells += 1;
            CellStatus::RetiredOnly
        } else if in_flight_count == 0 && failed_count >= EXHAUSTED_DEAD_MIN_FAILS {
            exhausted_dead_cells += 1;
            CellStatus::ExhaustedDead
        } else {
            exploring_cells += 1;
            CellStatus::Exploring
        };

        cells.push(CoverageCell {
            dims,
            cell_status,
            total_trials,
            passed_count,
            failed_count,
            in_flight_count,
            retired_count,
            best_oos_sharpe,
        });
    }

    CoverageMatrixReport {
        cells,
        unexplored_cells,
        exploring_cells,
        exhausted_dead_cells,
        winner_found_cells,
        retired_only_cells,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::claim::FailReason;
    use chrono::Utc;
    use uuid::Uuid;

    fn mk_dims(fam: &str) -> CoverageDimensions {
        CoverageDimensions {
            underlying: "NIFTY".to_string(),
            timeframe_sec: 300,
            strategy_family: fam.to_string(),
            feature_set_id: "F7".to_string(),
            ml_model_family: "GBDT".to_string(),
            regime_profile_id: "TREND".to_string(),
            pos_mgmt_family: "HOUSE_MONEY".to_string(),
        }
    }

    fn mk_row(fam: &str, verdict: TrialVerdict, i: u8) -> RegistryTrialRow {
        RegistryTrialRow {
            trial_id: Uuid::now_v7(),
            fingerprint: [i; 32],
            canonical_ast_hash: [i; 32],
            ast_skeleton_hash: [i; 32],
            universe_key: "NIFTY_FNO".to_string(),
            dataset_family: "SILVER_L5".to_string(),
            dataset_snapshot_hash: [1; 32],
            rules_snapshot_hash: [2; 32],
            kernel_version: "0.1.0".to_string(),
            dims: mk_dims(fam),
            verdict,
            fail_reason: if verdict == TrialVerdict::Failed {
                Some(FailReason::NegativeAlpha)
            } else {
                None
            },
            counted_in_global_n: verdict != TrialVerdict::InFlight,
            is_stale: false,
            governance_reason_code: None,
            zombie_cooldown_until: None,
            lease_owner: None,
            lease_expires_at: None,
            attempt_count: 1,
            dsr_score: Some(0.5),
            oos_sharpe: Some(1.2),
            max_dd_bps: Some(300),
            trade_count: Some(50),
            params_json: serde_json::json!({}),
            metrics_json: serde_json::json!({}),
            created_at: Utc::now(),
            finalized_at: None,
        }
    }

    #[test]
    fn coverage_matrix_emits_all_five_cell_statuses() {
        let mut trials = Vec::new();
        // EXPLORING
        trials.push(mk_row("EXP", TrialVerdict::InFlight, 1));
        // EXHAUSTED_DEAD (5 fails)
        for i in 0..5_u8 {
            trials.push(mk_row("DEAD", TrialVerdict::Failed, 10 + i));
        }
        // WINNER_FOUND
        trials.push(mk_row("WIN", TrialVerdict::Passed, 20));
        // RETIRED_ONLY
        trials.push(mk_row("RET", TrialVerdict::RetiredWithReason, 30));

        let planned = vec![mk_dims("UNEX")];
        let report = compute_coverage_matrix(&trials, &planned);
        assert_eq!(report.unexplored_cells, 1);
        assert_eq!(report.exploring_cells, 1);
        assert_eq!(report.exhausted_dead_cells, 1);
        assert_eq!(report.winner_found_cells, 1);
        assert_eq!(report.retired_only_cells, 1);
    }
}
