//! Weekly `JournalLearningBrief` generator & strategy discovery prior bias contract (`tf-p4-f10-t5`,
//! `m0023` `rl_feedback_directives`).
//!
//! Aggregates verified passing `rl_ope_evaluations`, `trade_timing_counterfactuals`, and
//! `journal_period_rollups` into a BLAKE3-hashed JSON brief biasing discovery priors while
//! guaranteeing search registry `global_n` strictly increases monotonically (`global_n_after >= global_n_before`).

use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Target component matching `m0023` `rl_feedback_directives.target_component`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FeedbackTargetComponent {
    /// Strategy Discovery evolutionary search priors.
    StrategyDiscovery,
    /// Strategy ML feature/calibration priors.
    MlRuntime,
    /// L5 simulator calibration adjustments.
    OmsSimCal,
}

/// Errors raised when compiling or applying a weekly `JournalLearningBrief`.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum LearningBriefError {
    /// Rejected an unverified/failing OPE evaluation as input to strategy discovery search priors.
    #[error("cannot compile JournalLearningBrief from non-passing OPE evaluation {0}")]
    UnverifiedOpeEvaluation(Uuid),
    /// Rejected any candidate application that decreased or corrupted search registry `global_n`.
    #[error("Search registry global_n monotonicity violated: before={before} after={after}")]
    NonMonotonicGlobalN {
        /// Global trial counter before applying directive.
        before: i64,
        /// Global trial counter after applying directive.
        after: i64,
    },
    /// Invalid weight bounds in search prior adjustments.
    #[error("invalid prior weight delta_bps {0} (must be in -5000..=5000)")]
    InvalidPriorWeight(i32),
}

/// Summarized passing OPE evaluation fed into the weekly brief.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedOpeSummary {
    /// Evaluation UUID from `rl_ope_evaluations`.
    pub eval_id: Uuid,
    /// Whether all DR-OPE + 5-regime + ECE gates passed (MUST be `true`).
    pub passed_all_gates: bool,
    /// Lower confidence bound improvement over incumbent in integer bps.
    pub dr_ope_lcb_lift_bps: i32,
    /// Per-regime net edge in bps (`regime_name -> bps`).
    pub regime_edge_bps: BTreeMap<String, i32>,
}

/// Aggregated timing-drag & motif summary from decision ledger counterfactuals & period rollups.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeeklyJournalEvidence {
    /// Trading week ending Friday IST date.
    pub trading_week_end: NaiveDate,
    /// Top verified winning setup motifs (motif tag -> net edge bps).
    pub winning_motifs_bps: BTreeMap<String, i32>,
    /// Top verified losing / drag motifs (motif tag -> drag bps, negative).
    pub losing_motifs_bps: BTreeMap<String, i32>,
    /// Mean entry timing drag measured from bidirectional timing counterfactuals (bps).
    pub mean_entry_timing_drag_bps: i32,
    /// Mean exit timing drag measured from bidirectional timing counterfactuals (bps).
    pub mean_exit_timing_drag_bps: i32,
}

/// Prior weight bias applied cleanly to strategy discovery evolutionary search (strictly bounded, zero shortcutting
/// of search registry `global_n` registration or the 6-pillar anti-overfitting gauntlet).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryPriorBias {
    /// Motif / family key.
    pub motif_key: String,
    /// Bounded mutation/selection prior weight delta in bps (`[-5000, +5000]`).
    pub weight_delta_bps: i32,
}

/// Compiled BLAKE3-hashed `JournalLearningBrief` persisted in `rl_feedback_directives`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalLearningBrief {
    /// Directive UUID.
    pub directive_id: Uuid,
    /// Verified OPE evaluation UUID.
    pub source_eval_id: Uuid,
    /// Trading week ending date.
    pub trading_week_end: NaiveDate,
    /// Primary target component (`STRATEGY_DISCOVERY`).
    pub target_component: FeedbackTargetComponent,
    /// Search registry `global_n` snapshot prior to discovery run.
    pub global_n_before: i64,
    /// Search registry `global_n` snapshot after discovery run (`>= global_n_before`).
    pub global_n_after: i64,
    /// Recommended bounded search priors for strategy discovery mutation/selection.
    pub discovery_priors: Vec<DiscoveryPriorBias>,
    /// Per-regime observed edge summary (bps).
    pub regime_edge_bps: BTreeMap<String, i32>,
    /// Timing-drag diagnostic notes (entry & exit bps).
    pub mean_entry_timing_drag_bps: i32,
    /// Exit timing drag diagnostic (bps).
    pub mean_exit_timing_drag_bps: i32,
    /// Deterministic BLAKE3 hex digest sealing the structured brief payload.
    pub brief_blake3_hex: String,
}

/// Compiles a verified weekly [`JournalLearningBrief`] from passing OPE & journal evidence.
///
/// # Errors
/// Returns [`LearningBriefError::UnverifiedOpeEvaluation`] if `ope.passed_all_gates == false`.
pub fn compile_weekly_learning_brief(
    ope: &VerifiedOpeSummary,
    evidence: &WeeklyJournalEvidence,
    target_component: FeedbackTargetComponent,
    registry_global_n_before: i64,
) -> Result<JournalLearningBrief, LearningBriefError> {
    if !ope.passed_all_gates {
        return Err(LearningBriefError::UnverifiedOpeEvaluation(ope.eval_id));
    }

    let mut priors = Vec::new();
    for (motif, &edge_bps) in &evidence.winning_motifs_bps {
        if edge_bps > 0 {
            let delta = (edge_bps * 5).clamp(250, 3_000);
            priors.push(DiscoveryPriorBias {
                motif_key: motif.clone(),
                weight_delta_bps: delta,
            });
        }
    }
    for (motif, &drag_bps) in &evidence.losing_motifs_bps {
        if drag_bps < 0 {
            let delta = (drag_bps * 5).clamp(-3_000, -250);
            priors.push(DiscoveryPriorBias {
                motif_key: motif.clone(),
                weight_delta_bps: delta,
            });
        }
    }
    priors.sort_by(|a, b| a.motif_key.cmp(&b.motif_key));

    let payload_for_hash = serde_json::json!({
        "source_eval_id": ope.eval_id,
        "trading_week_end": evidence.trading_week_end.to_string(),
        "target_component": target_component,
        "discovery_priors": &priors,
        "regime_edge_bps": &ope.regime_edge_bps,
        "mean_entry_timing_drag_bps": evidence.mean_entry_timing_drag_bps,
        "mean_exit_timing_drag_bps": evidence.mean_exit_timing_drag_bps,
    });
    let hash = blake3::hash(payload_for_hash.to_string().as_bytes())
        .to_hex()
        .to_string();

    Ok(JournalLearningBrief {
        directive_id: Uuid::now_v7(),
        source_eval_id: ope.eval_id,
        trading_week_end: evidence.trading_week_end,
        target_component,
        global_n_before: registry_global_n_before,
        global_n_after: registry_global_n_before,
        discovery_priors: priors,
        regime_edge_bps: ope.regime_edge_bps.clone(),
        mean_entry_timing_drag_bps: evidence.mean_entry_timing_drag_bps,
        mean_exit_timing_drag_bps: evidence.mean_exit_timing_drag_bps,
        brief_blake3_hex: hash,
    })
}

/// Applies strategy discovery prior weights cleanly and advances search registry `global_n` monotonically by the exact
/// number of generated candidates registered in search registry (`candidates_registered >= 0`).
///
/// # Errors
/// Returns [`LearningBriefError::NonMonotonicGlobalN`] if `global_n_after < global_n_before`,
/// or [`LearningBriefError::InvalidPriorWeight`] if any prior weight is out of `[-5000, 5000]`.
pub fn apply_brief_to_discovery_priors(
    brief: &mut JournalLearningBrief,
    base_weights_bps: &mut BTreeMap<String, i32>,
    candidates_registered_in_registry: i64,
) -> Result<(), LearningBriefError> {
    if candidates_registered_in_registry < 0 {
        return Err(LearningBriefError::NonMonotonicGlobalN {
            before: brief.global_n_before,
            after: brief
                .global_n_before
                .saturating_add(candidates_registered_in_registry),
        });
    }
    for p in &brief.discovery_priors {
        if !(-5_000..=5_000).contains(&p.weight_delta_bps) {
            return Err(LearningBriefError::InvalidPriorWeight(p.weight_delta_bps));
        }
        let entry = base_weights_bps
            .entry(p.motif_key.clone())
            .or_insert(10_000);
        *entry = (*entry + p.weight_delta_bps).clamp(1_000, 25_000);
    }
    let next_n = brief
        .global_n_after
        .saturating_add(candidates_registered_in_registry);
    if next_n < brief.global_n_before {
        return Err(LearningBriefError::NonMonotonicGlobalN {
            before: brief.global_n_before,
            after: next_n,
        });
    }
    brief.global_n_after = next_n;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_verified_weekly_brief_biases_discovery_priors_and_keeps_global_n_monotonic() {
        let mut regime_edge = BTreeMap::new();
        regime_edge.insert("LOW_VOL_RANGE".to_owned(), 42);
        regime_edge.insert("HIGH_VOL_TREND_UP".to_owned(), 85);

        let failed_ope = VerifiedOpeSummary {
            eval_id: Uuid::from_u128(1),
            passed_all_gates: false,
            dr_ope_lcb_lift_bps: -12,
            regime_edge_bps: regime_edge.clone(),
        };
        let mut winning = BTreeMap::new();
        winning.insert("ORB_NIFTY_BREAKOUT".to_owned(), 180);
        let mut losing = BTreeMap::new();
        losing.insert("LATE_EXPIRY_CHOP_REVERSAL".to_owned(), -210);

        let evidence = WeeklyJournalEvidence {
            trading_week_end: NaiveDate::from_ymd_opt(2026, 12, 25).unwrap(),
            winning_motifs_bps: winning,
            losing_motifs_bps: losing,
            mean_entry_timing_drag_bps: 14,
            mean_exit_timing_drag_bps: 22,
        };

        // Must reject unverified OPE!
        assert!(matches!(
            compile_weekly_learning_brief(
                &failed_ope,
                &evidence,
                FeedbackTargetComponent::StrategyDiscovery,
                1_250
            ),
            Err(LearningBriefError::UnverifiedOpeEvaluation(_))
        ));

        let passed_ope = VerifiedOpeSummary {
            passed_all_gates: true,
            dr_ope_lcb_lift_bps: 38,
            ..failed_ope
        };
        let mut brief = compile_weekly_learning_brief(
            &passed_ope,
            &evidence,
            FeedbackTargetComponent::StrategyDiscovery,
            1_250,
        )
        .unwrap();
        assert_eq!(brief.brief_blake3_hex.len(), 64);
        assert_eq!(brief.discovery_priors.len(), 2);

        let mut strategy_priors = BTreeMap::new();
        strategy_priors.insert("ORB_NIFTY_BREAKOUT".to_owned(), 10_000);
        strategy_priors.insert("LATE_EXPIRY_CHOP_REVERSAL".to_owned(), 10_000);

        // Negative global_n progression rejected!
        assert!(apply_brief_to_discovery_priors(&mut brief, &mut strategy_priors, -1).is_err());

        // Valid discovery batch registering 64 candidates increments global_n monotonically!
        apply_brief_to_discovery_priors(&mut brief, &mut strategy_priors, 64).unwrap();
        assert_eq!(brief.global_n_before, 1_250);
        assert_eq!(brief.global_n_after, 1_314);
        assert!(strategy_priors["ORB_NIFTY_BREAKOUT"] > 10_000);
        assert!(strategy_priors["LATE_EXPIRY_CHOP_REVERSAL"] < 10_000);
    }
}
