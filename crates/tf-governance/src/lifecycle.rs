//! 9-stage `DeploymentStage` lifecycle FSM (`tf-p2-f6-t4`, `tf-p2-f6-t5`).

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Exact 9-stage strategy×broker deployment lifecycle (`m0018` CHECK constraint parity).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[repr(u8)]
pub enum DeploymentStage {
    /// Paper/shadow simulation only (no live capital).
    PaperShadow = 0,
    /// Dossier compiled and awaiting human TOTP approval.
    PendingGate = 1,
    /// Small initial live capital allocation (`<= 10%`).
    MicroLive = 2,
    /// Intermediate scaled live allocation (`<= 50%`).
    ScaledLive = 3,
    /// Full authorized strategy capital allocation.
    FullLive = 4,
    /// CUSUM decay or drawdown probation (`0.50x` cap).
    Probation = 5,
    /// Wind-down mode: zero new openings, only risk-reducing exits permitted.
    DrainOnly = 6,
    /// Demoted back to paper shadow after probation breach or manual halt.
    DemotedToShadow = 7,
    /// Permanently retired with sealed postmortem (`m0018` `retirement_postmortems`).
    Retired = 8,
}

/// All 9 stages in canonical order for exhaustive `9 × 9 = 81` FSM testing.
pub const ALL_DEPLOYMENT_STAGES: [DeploymentStage; 9] = [
    DeploymentStage::PaperShadow,
    DeploymentStage::PendingGate,
    DeploymentStage::MicroLive,
    DeploymentStage::ScaledLive,
    DeploymentStage::FullLive,
    DeploymentStage::Probation,
    DeploymentStage::DrainOnly,
    DeploymentStage::DemotedToShadow,
    DeploymentStage::Retired,
];

impl DeploymentStage {
    /// Canonical SQL/API string matching `m0018` `strategy_broker_deployments.stage CHECK`.
    #[must_use]
    pub const fn as_sql(self) -> &'static str {
        match self {
            Self::PaperShadow => "PAPER_SHADOW",
            Self::PendingGate => "PENDING_GATE",
            Self::MicroLive => "MICRO_LIVE",
            Self::ScaledLive => "SCALED_LIVE",
            Self::FullLive => "FULL_LIVE",
            Self::Probation => "PROBATION",
            Self::DrainOnly => "DRAIN_ONLY",
            Self::DemotedToShadow => "DEMOTED_TO_SHADOW",
            Self::Retired => "RETIRED",
        }
    }

    /// Parse SQL/API stage string.
    #[must_use]
    pub fn parse_sql(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "PAPER_SHADOW" => Some(Self::PaperShadow),
            "PENDING_GATE" => Some(Self::PendingGate),
            "MICRO_LIVE" => Some(Self::MicroLive),
            "SCALED_LIVE" => Some(Self::ScaledLive),
            "FULL_LIVE" => Some(Self::FullLive),
            "PROBATION" => Some(Self::Probation),
            "DRAIN_ONLY" => Some(Self::DrainOnly),
            "DEMOTED_TO_SHADOW" => Some(Self::DemotedToShadow),
            "RETIRED" => Some(Self::Retired),
            _ => None,
        }
    }

    /// Returns `true` iff this stage authorizes opening new live exposure.
    #[must_use]
    pub const fn allows_live_opening(self) -> bool {
        matches!(
            self,
            Self::MicroLive | Self::ScaledLive | Self::FullLive | Self::Probation
        )
    }

    /// Returns `true` if moving `self -> target` is a safety brake / downward transition
    /// (zero-TOTP permitted per approval gates decision).
    #[must_use]
    pub const fn is_downward_brake(self, target: Self) -> bool {
        matches!(
            target,
            Self::Probation | Self::DrainOnly | Self::DemotedToShadow | Self::Retired
        ) && !matches!(self, Self::Retired)
    }

    /// Returns `true` if `self -> target` requires human TOTP + OpenBao signed certificate.
    #[must_use]
    pub const fn requires_totp_cert(self, target: Self) -> bool {
        matches!(
            (self, target),
            (Self::PendingGate, Self::MicroLive)
                | (Self::MicroLive, Self::ScaledLive)
                | (Self::ScaledLive, Self::FullLive)
                | (
                    Self::Probation,
                    Self::MicroLive | Self::ScaledLive | Self::FullLive
                )
        )
    }
}

impl TryFrom<u8> for DeploymentStage {
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::PaperShadow),
            1 => Ok(Self::PendingGate),
            2 => Ok(Self::MicroLive),
            3 => Ok(Self::ScaledLive),
            4 => Ok(Self::FullLive),
            5 => Ok(Self::Probation),
            6 => Ok(Self::DrainOnly),
            7 => Ok(Self::DemotedToShadow),
            8 => Ok(Self::Retired),
            other => Err(other),
        }
    }
}

/// Lifecycle transition validation error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("illegal approval gates deployment stage transition: {from:?} -> {to:?}")]
pub struct IllegalStageTransition {
    /// Current stage.
    pub from: DeploymentStage,
    /// Attempted next stage.
    pub to: DeploymentStage,
}

/// Validate whether `(from -> to)` is a permitted lifecycle transition.
///
/// Key safety invariants:
/// - `Retired` is strictly absorbing (zero outgoing transitions).
/// - No skipping stages on upward promotion (`PaperShadow` cannot jump directly to `FullLive`).
/// - Emergency downward brakes (`DrainOnly`, `Retired`) are reachable from any non-retired stage.
pub const fn can_transition(from: DeploymentStage, to: DeploymentStage) -> bool {
    use DeploymentStage::{
        DemotedToShadow, DrainOnly, FullLive, MicroLive, PaperShadow, PendingGate, Probation,
        Retired, ScaledLive,
    };
    match (from, to) {
        // Retired is strictly absorbing.
        (Retired, _) => false,
        // Upward promotion pipeline (strictly staged, no stage-skipping).
        (PaperShadow, PendingGate | DrainOnly | Retired) => true,
        (PendingGate, MicroLive | PaperShadow | DrainOnly | Retired) => true,
        (MicroLive, ScaledLive | Probation | DrainOnly | DemotedToShadow | Retired) => true,
        (ScaledLive, FullLive | Probation | DrainOnly | DemotedToShadow | Retired) => true,
        (FullLive, Probation | DrainOnly | DemotedToShadow | Retired) => true,
        // Probation can recover (with TOTP cert) or brake downward.
        (Probation, MicroLive | ScaledLive | FullLive | DrainOnly | DemotedToShadow | Retired) => {
            true
        }
        // DrainOnly winds down to DemotedToShadow or Retired once flat.
        (DrainOnly, DemotedToShadow | Retired) => true,
        // DemotedToShadow must re-enter PaperShadow/PendingGate or Retire.
        (DemotedToShadow, PaperShadow | PendingGate | Retired) => true,
        _ => false,
    }
}

/// Checked transition guard returning `Ok(to)` or [`IllegalStageTransition`].
pub const fn validate_transition(
    from: DeploymentStage,
    to: DeploymentStage,
) -> Result<DeploymentStage, IllegalStageTransition> {
    if can_transition(from, to) {
        Ok(to)
    } else {
        Err(IllegalStageTransition { from, to })
    }
}
