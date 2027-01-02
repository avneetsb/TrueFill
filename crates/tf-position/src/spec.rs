//! Position Manager `PositionMgmtSpec` with deterministic RFC 8949 CBOR + BLAKE3 `spec_hash` (`tf-p3-f5-t2`,
//! `m0015` `position_mgmt_specs`).

use serde::{Deserialize, Serialize};
use tf_ledger::registry::canonicalize::{CanonicalizeError, encode_rfc8949_cbor};

/// Domain-separation tag for canonical Position Manager `PositionMgmtSpec` hashes.
pub const POSITION_SPEC_DOMAIN: &[u8] = b"truefill:position:pos-spec:v1";

/// Pyramiding trigger mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PyramidStyle {
    /// Standard upright winner pyramid (`1.0× -> 0.5× -> 0.25×`).
    Upright,
    /// Strict House-Money lock (`locked_risk_paise <= 1.0R`).
    HouseMoney,
    /// Structure + ML confirmation gated House-Money add.
    StructureMlConfirmed,
}

/// Canonical position-management specification pinned into search registry & approval gates certificates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PositionMgmtSpec {
    /// Human-readable spec name.
    pub name: String,
    /// Pyramiding mode.
    pub pyramid_style: PyramidStyle,
    /// Hard anti-martingale guard (`false` by default — blocks `100%` of losing-position adds!).
    pub allow_averaging_down: bool,
    /// Tranche size weights in bps (`1.0× -> 0.5× -> 0.25×` = `[10_000, 5_000, 2_500]`).
    pub pyramid_weights_bps: [u16; 3],
    /// Maximum open tranches (`<= 5`).
    pub max_tranches: u8,
    /// Scale-out stage 1 trigger in tenths of R (`15` = `+1.5R`) & close fraction bps (`3_300` = `33%`).
    pub scale_out_stage1_r_tenths: u16,
    /// Scale-out stage 1 close percentage in bps (`3_300`).
    pub scale_out_stage1_bps: u16,
    /// Scale-out stage 2 trigger in tenths of R (`30` = `+3.0R`).
    pub scale_out_stage2_r_tenths: u16,
    /// Scale-out stage 2 close percentage in bps (`3_300`).
    pub scale_out_stage2_bps: u16,
    /// Maximum options rolls allowed per position lifecycle (`3`).
    pub max_rolls_per_cycle: u8,
    /// Untested roll trigger `|Delta| <= 0.10`.
    pub roll_untested_delta_max: f64,
    /// Tested roll trigger `|Delta| >= 0.45`.
    pub roll_tested_delta_min: f64,
    /// Whalley-Wilmott cost-band scalar `k_cost`.
    pub hedge_k_cost: f64,
    /// Minimum Delta deadband floor (`min_delta_band`, e.g. `0.10`).
    pub hedge_min_delta_band: f64,
}

impl Default for PositionMgmtSpec {
    fn default() -> Self {
        Self {
            name: "house_money_default_v1".to_string(),
            pyramid_style: PyramidStyle::HouseMoney,
            allow_averaging_down: false,
            pyramid_weights_bps: [10_000, 5_000, 2_500],
            max_tranches: 3,
            scale_out_stage1_r_tenths: 15,
            scale_out_stage1_bps: 3_300,
            scale_out_stage2_r_tenths: 30,
            scale_out_stage2_bps: 3_300,
            max_rolls_per_cycle: 3,
            roll_untested_delta_max: 0.10,
            roll_tested_delta_min: 0.45,
            hedge_k_cost: 0.35,
            hedge_min_delta_band: 0.10,
        }
    }
}

impl PositionMgmtSpec {
    /// Encode into strict RFC 8949 Deterministic CBOR and compute domain-separated BLAKE3 `spec_hash`.
    pub fn canonical_spec_hash(&self) -> Result<[u8; 32], CanonicalizeError> {
        let cbor = encode_rfc8949_cbor(self)?;
        let mut h = blake3::Hasher::new();
        h.update(POSITION_SPEC_DOMAIN);
        h.update(&cbor);
        Ok(*h.finalize().as_bytes())
    }
}
