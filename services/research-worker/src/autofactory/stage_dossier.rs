//! Stage 7 Approval Gates `PromotionDossierHandoff` compiler (`tf-p4-f4-t4`, Stage 7):
//! Strictly opens `status = "OPEN"` dossiers with `auto_approve_eligible = false` and 4 BLAKE3
//! artifact hashes; NEVER signs certificates or places live orders (`ARCH-04`).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::config::AutoFactoryConfig;

/// Shadow performance & risk metrics checked before Stage 7 opens a Promotion Dossier.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShadowGraduationMetrics {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Target broker account ID (`DHAN-01`, `ZERODHA-01`, `FYERS-01`).
    pub broker_account_id: String,
    /// 32-byte canonical Strategy IR BLAKE3 hash.
    pub strategy_ir_hash: [u8; 32],
    /// 32-byte ML model BLAKE3 hash (all zeros if raw strategy discovery).
    pub ml_model_hash: [u8; 32],
    /// 32-byte Position Mgmt Spec BLAKE3 hash.
    pub position_mgmt_hash: [u8; 32],
    /// 32-byte Policy Engine PolicySet BLAKE3 hash.
    pub policy_hash: [u8; 32],
    /// Trading days completed in `PAPER_SHADOW` (`>= 10`).
    pub shadow_days: u16,
    /// Completed shadow trades (`>= 30`).
    pub shadow_trades: u16,
    /// Observed slippage drift vs sim (`<= 25.0%`).
    pub slippage_drift_pct: f64,
    /// Observed win-rate drift vs backtest (`<= 8.0` percentage points).
    pub win_rate_drift_pp: f64,
    /// Deflated Sharpe Ratio (`>= 0.95`).
    pub dsr: f64,
    /// Probability of Backtest Overfitting (`<= 0.10`).
    pub pbo: f64,
    /// Maximum pairwise portfolio correlation (`<= 0.65`).
    pub max_portfolio_corr: f64,
    /// Target broker unencumbered cash headroom (`>= 20.0%`).
    pub broker_cash_headroom_pct: f64,
}

/// Immutable Gate-1 Promotion Dossier payload handed off by AutoFactory Stage 7.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PromotionDossierHandoff {
    /// Newly generated dossier UUIDv7.
    pub dossier_id: Uuid,
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Target broker account ID.
    pub broker_account_id: String,
    /// Source stage (`"PAPER_SHADOW"`).
    pub from_stage: String,
    /// Requested human-gated stage (`"MICRO_LIVE"`).
    pub target_stage: String,
    /// Always `"OPEN"` — human operator TOTP approval is mandatory.
    pub status: String,
    /// Always `false` — AutoFactory can NEVER self-approve live capital.
    pub auto_approve_eligible: bool,
    /// Hex-encoded 4-tuple of BLAKE3-256 hashes bound into `TRUEFILL-CERT-V1`.
    pub artifact_hashes_hex: [String; 4],
    /// Machine prerequisite check breakdown.
    pub machine_checks_passed: bool,
}

/// Evaluate all 8 Stage 7 / Gate-1 graduation prerequisites and compile an `OPEN` dossier.
#[must_use]
pub fn compile_stage7_dossier_handoff(
    cfg: &AutoFactoryConfig,
    m: &ShadowGraduationMetrics,
) -> Option<PromotionDossierHandoff> {
    let passed = m.shadow_days >= cfg.min_shadow_days
        && m.shadow_trades >= cfg.min_shadow_trades
        && m.slippage_drift_pct <= 25.0
        && m.win_rate_drift_pp <= 8.0
        && m.dsr >= 0.95
        && m.pbo <= 0.10
        && m.max_portfolio_corr <= 0.65
        && m.broker_cash_headroom_pct >= 20.0;
    if !passed {
        return None;
    }

    Some(PromotionDossierHandoff {
        dossier_id: Uuid::now_v7(),
        strategy_id: m.strategy_id,
        broker_account_id: m.broker_account_id.clone(),
        from_stage: "PAPER_SHADOW".to_string(),
        target_stage: "MICRO_LIVE".to_string(),
        status: "OPEN".to_string(),
        auto_approve_eligible: false,
        artifact_hashes_hex: [
            blake3::Hash::from_bytes(m.strategy_ir_hash)
                .to_hex()
                .to_string(),
            blake3::Hash::from_bytes(m.ml_model_hash)
                .to_hex()
                .to_string(),
            blake3::Hash::from_bytes(m.position_mgmt_hash)
                .to_hex()
                .to_string(),
            blake3::Hash::from_bytes(m.policy_hash).to_hex().to_string(),
        ],
        machine_checks_passed: true,
    })
}
