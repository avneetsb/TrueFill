//! C18 promotion dossier prerequisite checks & capital headroom guard (`tf-p2-f6-t4`).

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, Paise};
use uuid::Uuid;

use crate::cert::ArtifactHashes;
use crate::lifecycle::{DeploymentStage, can_transition};

/// Hard Top-20 ranked candidate ideas limit per segment-locked broker (`ADR-C16-05`).
pub const MAX_CANDIDATE_IDEAS_PER_BROKER: u8 = 20;
/// Maximum permitted age of `LiveBrokerAccountState` at dossier approval time (`5 s`).
pub const MAX_APPROVAL_CAPITAL_AGE_SECS: u64 = 5;
/// Minimum free cash headroom ratio (`20%` = `2_000 bps`) required on upward live promotion.
pub const MIN_APPROVAL_CASH_HEADROOM_BPS: u16 = 2_000;

/// Machine-checked prerequisite metrics submitted when compiling a promotion dossier.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DossierMetricsInput {
    /// Out-of-sample Sharpe ratio in bps (`>= 15_000` = `1.50` default floor).
    pub oos_sharpe_bps: i32,
    /// Completed paper/shadow trade count (`>= 30` minimum).
    pub completed_trades: u32,
    /// Realized maximum drawdown in bps (`<= 1_500` = `15%` max).
    pub max_drawdown_bps: u16,
    /// True if C14 Deflated Sharpe Ratio / PBO overfit audit passed.
    pub overfit_audit_passed: bool,
    /// True if C23 readiness stage `LiveTrading` is green.
    pub c23_readiness_green: bool,
}

/// Individual pass/fail line item inside `promotion_dossiers.checks_breakdown_json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DossierCheckResult {
    /// Machine check identifier.
    pub check_id: String,
    /// True if satisfied.
    pub passed: bool,
    /// Human-readable evidence detail.
    pub detail: String,
}

/// Compiled promotion dossier ready for human review and TOTP + OpenBao Ed25519 signing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledDossier {
    /// Unique dossier UUIDv7.
    pub dossier_id: Uuid,
    /// Target strategy UUID.
    pub strategy_id: Uuid,
    /// Segment-locked broker venue.
    pub broker_id: BrokerId,
    /// Broker account string ID.
    pub broker_account_id: String,
    /// Current stage.
    pub from_stage: DeploymentStage,
    /// Target stage.
    pub target_stage: DeploymentStage,
    /// True iff every machine check passed.
    pub machine_checks_passed: bool,
    /// Per-check pass/fail breakdown.
    pub checks: Vec<DossierCheckResult>,
    /// Pinned 4 artifact hashes.
    pub artifacts: ArtifactHashes,
    /// Requested capital ceiling in paise.
    pub capital_cap_paise: Paise,
    /// Requested max lots.
    pub max_lots: u32,
}

/// Evaluate all deterministic C18 machine prerequisites and produce a [`CompiledDossier`].
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn compile_promotion_dossier(
    dossier_id: Uuid,
    strategy_id: Uuid,
    broker_id: BrokerId,
    broker_account_id: impl Into<String>,
    from_stage: DeploymentStage,
    target_stage: DeploymentStage,
    artifacts: ArtifactHashes,
    capital_cap_paise: Paise,
    max_lots: u32,
    metrics: &DossierMetricsInput,
) -> CompiledDossier {
    let stage_ok = can_transition(from_stage, target_stage);
    let sharpe_ok = metrics.oos_sharpe_bps >= 15_000;
    let trades_ok = metrics.completed_trades >= 30;
    let dd_ok = metrics.max_drawdown_bps <= 1_500;
    let cap_ok = capital_cap_paise.0 > 0 && max_lots > 0;

    let checks = vec![
        DossierCheckResult {
            check_id: "STAGE_FSM_VALID".to_string(),
            passed: stage_ok,
            detail: format!("transition {:?} -> {:?}", from_stage, target_stage),
        },
        DossierCheckResult {
            check_id: "OOS_SHARPE_FLOOR".to_string(),
            passed: sharpe_ok,
            detail: format!("oos_sharpe_bps={} (min 15000)", metrics.oos_sharpe_bps),
        },
        DossierCheckResult {
            check_id: "MIN_TRADES".to_string(),
            passed: trades_ok,
            detail: format!("completed_trades={} (min 30)", metrics.completed_trades),
        },
        DossierCheckResult {
            check_id: "MAX_DRAWDOWN_CAP".to_string(),
            passed: dd_ok,
            detail: format!("max_drawdown_bps={} (max 1500)", metrics.max_drawdown_bps),
        },
        DossierCheckResult {
            check_id: "OVERFIT_AUDIT".to_string(),
            passed: metrics.overfit_audit_passed,
            detail: "C14 DSR/PBO audit status".to_string(),
        },
        DossierCheckResult {
            check_id: "DATA_READINESS".to_string(),
            passed: metrics.c23_readiness_green,
            detail: "C23 LiveTrading readiness gate".to_string(),
        },
        DossierCheckResult {
            check_id: "CAPITAL_AND_LOTS_POSITIVE".to_string(),
            passed: cap_ok,
            detail: format!("cap={} paise, max_lots={max_lots}", capital_cap_paise.0),
        },
    ];

    let all_passed = checks.iter().all(|c| c.passed);
    CompiledDossier {
        dossier_id,
        strategy_id,
        broker_id,
        broker_account_id: broker_account_id.into(),
        from_stage,
        target_stage,
        machine_checks_passed: all_passed,
        checks,
        artifacts,
        capital_cap_paise,
        max_lots,
    }
}

/// Live C03 capital headroom and Top-20 broker idea check executed at dossier approval time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalMarginVerdict {
    /// Fresh `LiveBrokerAccountState` (`<= 5 s`) and `>= 20%` cash headroom confirmed.
    Cleared,
    /// Snapshot age exceeded `5 s` (`409 ERR_DOSSIER_STALE_MARGIN`).
    StaleBrokerCapital {
        /// Observed age in seconds.
        age_secs: u64,
    },
    /// Free cash headroom below `20%` (`2_000 bps`, `409 ERR_DOSSIER_STALE_MARGIN`).
    InsufficientCashHeadroom {
        /// Observed free cash ratio in bps.
        headroom_bps: u16,
    },
    /// Broker active ranked ideas cap (`20`) reached.
    BrokerIdeaLimitReached {
        /// Active candidate count.
        active_ideas: u8,
    },
}

/// Evaluate live broker capital freshness (`<= 5 s`), cash headroom (`>= 20%`), and Top-20 cap.
#[must_use]
pub fn evaluate_approval_margin_guard(
    capital_age_secs: u64,
    available_cash_paise: Paise,
    requested_capital_paise: Paise,
    active_broker_ideas: u8,
) -> ApprovalMarginVerdict {
    if capital_age_secs > MAX_APPROVAL_CAPITAL_AGE_SECS {
        return ApprovalMarginVerdict::StaleBrokerCapital {
            age_secs: capital_age_secs,
        };
    }
    if active_broker_ideas >= MAX_CANDIDATE_IDEAS_PER_BROKER {
        return ApprovalMarginVerdict::BrokerIdeaLimitReached {
            active_ideas: active_broker_ideas,
        };
    }
    if available_cash_paise.0 <= 0 || requested_capital_paise.0 > available_cash_paise.0 {
        return ApprovalMarginVerdict::InsufficientCashHeadroom { headroom_bps: 0 };
    }
    let remaining = available_cash_paise
        .0
        .saturating_sub(requested_capital_paise.0);
    let headroom_bps = u16::try_from(
        ((i128::from(remaining) * 10_000) / i128::from(available_cash_paise.0)).clamp(0, 10_000),
    )
    .unwrap_or(0);
    if headroom_bps < MIN_APPROVAL_CASH_HEADROOM_BPS {
        return ApprovalMarginVerdict::InsufficientCashHeadroom { headroom_bps };
    }
    ApprovalMarginVerdict::Cleared
}
