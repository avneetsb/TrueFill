//! Seven-factor integer basis-point (`bps`) composite scorer with deterministic `"TF_C22_TIE_V1\0"`
//! BLAKE3 symbol-hash tie-breaking (`tf-p1-f10-t3`, zero `f32`/`f64`, zero C14 registry coupling).

use serde::{Deserialize, Serialize};
use tf_core::instrument::InstrumentKey;

/// Domain-separation prefix for deterministic C22 tie-breaking.
pub const C22_TIE_BREAK_DOMAIN: &[u8] = b"TF_C22_TIE_V1\0";

/// Seven canonical integer bps factors (`0..=10_000` each) per screened instrument.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SevenFactorBps {
    /// 1. Liquidity turnover factor (`0..=10_000` bps).
    pub liquidity_turnover_bps: i32,
    /// 2. Bid-ask tightness factor (`0..=10_000` bps).
    pub spread_tightness_bps: i32,
    /// 3. Top-5 depth resilience factor (`0..=10_000` bps).
    pub top5_depth_resilience_bps: i32,
    /// 4. Realized volatility range factor (`0..=10_000` bps).
    pub realized_vol_range_bps: i32,
    /// 5. Option chain activity / OI density factor (`0..=10_000` bps).
    pub option_oi_density_bps: i32,
    /// 6. Margin capital efficiency factor (`0..=10_000` bps).
    pub margin_efficiency_bps: i32,
    /// 7. Zero-tuning `edge_probe` signal clarity factor (`0..=10_000` bps).
    pub edge_probe_bps: i32,
}

/// Seven integer factor weights summing to `10_000` bps (`100%`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactorWeightsBps {
    /// Weight 1: liquidity turnover.
    pub liquidity_turnover: i32,
    /// Weight 2: spread tightness.
    pub spread_tightness: i32,
    /// Weight 3: top-5 depth resilience.
    pub top5_depth_resilience: i32,
    /// Weight 4: realized volatility range.
    pub realized_vol_range: i32,
    /// Weight 5: option chain activity / OI density.
    pub option_oi_density: i32,
    /// Weight 6: margin capital efficiency.
    pub margin_efficiency: i32,
    /// Weight 7: `edge_probe` signal clarity.
    pub edge_probe: i32,
}

impl Default for FactorWeightsBps {
    fn default() -> Self {
        Self {
            liquidity_turnover: 2_000,
            spread_tightness: 1_800,
            top5_depth_resilience: 1_400,
            realized_vol_range: 1_400,
            option_oi_density: 1_200,
            margin_efficiency: 1_200,
            edge_probe: 1_000,
        }
    }
}

impl FactorWeightsBps {
    /// Total integer weight sum (canonical default = `10_000`).
    #[must_use]
    pub const fn sum(self) -> i64 {
        self.liquidity_turnover as i64
            + self.spread_tightness as i64
            + self.top5_depth_resilience as i64
            + self.realized_vol_range as i64
            + self.option_oi_density as i64
            + self.margin_efficiency as i64
            + self.edge_probe as i64
    }
}

/// Scored and deterministically tie-broken instrument candidate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoredCandidate {
    /// Canonical 6-part instrument ID string.
    pub canonical_id: String,
    /// Deterministic BLAKE3 `InstrumentKey`.
    pub instrument_key: InstrumentKey,
    /// Individual 7 factor bps values.
    pub factors: SevenFactorBps,
    /// Weighted `i128` composite integer score in `0..=10_000` bps.
    pub composite_score_bps: i32,
    /// Deterministic BLAKE3 tie-break hash (`u64::from_le_bytes(blake3("TF_C22_TIE_V1\0" || id)[..8])`).
    pub tie_break_hash: u64,
}

/// Compute exact deterministic BLAKE3 tie-break hash for `canonical_id`.
#[must_use]
pub fn compute_tie_break_hash(canonical_id: &str) -> u64 {
    let mut hasher = blake3::Hasher::new();
    hasher.update(C22_TIE_BREAK_DOMAIN);
    hasher.update(canonical_id.as_bytes());
    let digest = hasher.finalize();
    let b = digest.as_bytes();
    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

/// Compute exact `i128` weighted composite integer score (`0..=10_000` bps) with zero floats.
#[must_use]
pub fn compute_composite_bps(factors: &SevenFactorBps, weights: FactorWeightsBps) -> i32 {
    let denom = i128::from(weights.sum().max(1));
    let clamp = |v: i32| i128::from(v.clamp(0, 10_000));
    let weighted = clamp(factors.liquidity_turnover_bps) * i128::from(weights.liquidity_turnover)
        + clamp(factors.spread_tightness_bps) * i128::from(weights.spread_tightness)
        + clamp(factors.top5_depth_resilience_bps) * i128::from(weights.top5_depth_resilience)
        + clamp(factors.realized_vol_range_bps) * i128::from(weights.realized_vol_range)
        + clamp(factors.option_oi_density_bps) * i128::from(weights.option_oi_density)
        + clamp(factors.margin_efficiency_bps) * i128::from(weights.margin_efficiency)
        + clamp(factors.edge_probe_bps) * i128::from(weights.edge_probe);
    (weighted / denom).clamp(0, 10_000) as i32
}

/// Score and sort candidates deterministically: highest `composite_score_bps` first, breaking
/// exact ties strictly by `tie_break_hash` ascending (then `canonical_id` ascending).
#[must_use]
pub fn score_and_rank_candidates(
    candidates: &[(String, SevenFactorBps)],
    weights: FactorWeightsBps,
) -> Vec<ScoredCandidate> {
    let mut ranked: Vec<ScoredCandidate> = candidates
        .iter()
        .map(|(canonical_id, factors)| ScoredCandidate {
            canonical_id: canonical_id.clone(),
            instrument_key: InstrumentKey::from_canonical_str(canonical_id),
            factors: factors.clone(),
            composite_score_bps: compute_composite_bps(factors, weights),
            tie_break_hash: compute_tie_break_hash(canonical_id),
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.composite_score_bps
            .cmp(&a.composite_score_bps)
            .then_with(|| a.tie_break_hash.cmp(&b.tie_break_hash))
            .then_with(|| a.canonical_id.cmp(&b.canonical_id))
    });
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_factors(bps: i32) -> SevenFactorBps {
        SevenFactorBps {
            liquidity_turnover_bps: bps,
            spread_tightness_bps: bps,
            top5_depth_resilience_bps: bps,
            realized_vol_range_bps: bps,
            option_oi_density_bps: bps,
            margin_efficiency_bps: bps,
            edge_probe_bps: bps,
        }
    }

    #[test]
    fn deterministic_ranking_across_shuffled_inputs_and_forced_ties() {
        let weights = FactorWeightsBps::default();
        assert_eq!(weights.sum(), 10_000);

        let c1 = (
            "NFO:NIFTY:FUT:20261231:0:FUT".to_string(),
            flat_factors(8_500),
        );
        let c2 = (
            "NFO:BANKNIFTY:FUT:20261231:0:FUT".to_string(),
            flat_factors(8_500),
        );
        let c3 = ("NSE:RELIANCE:EQ:PERP:0:EQ".to_string(), flat_factors(9_200));
        let c4 = (
            "MCX:CRUDEOIL:COM:20270119:0:FUT".to_string(),
            flat_factors(8_500),
        );

        let r1 =
            score_and_rank_candidates(&[c1.clone(), c2.clone(), c3.clone(), c4.clone()], weights);
        let r2 = score_and_rank_candidates(&[c4, c2, c1, c3], weights);
        assert_eq!(r1, r2, "ranking must be invariant to input order");
        assert_eq!(r1[0].canonical_id, "NSE:RELIANCE:EQ:PERP:0:EQ");
        assert_eq!(r1[0].composite_score_bps, 9_200);
        // Forced 3-way tie at 8_500 bps must be ordered strictly by tie_break_hash ascending!
        assert!(r1[1].tie_break_hash < r1[2].tie_break_hash);
        assert!(r1[2].tie_break_hash < r1[3].tie_break_hash);
    }
}
