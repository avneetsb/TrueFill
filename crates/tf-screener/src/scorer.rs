//! Seven-factor integer basis-point (`bps`) composite scorer with deterministic `"TF_SCREENER_TIE_V1\0"`
//! BLAKE3 symbol-hash tie-breaking (`tf-p1-f10-t3`, zero `f32`/`f64`, zero registry coupling).

use serde::{Deserialize, Serialize};
use tf_core::instrument::InstrumentKey;

/// Domain-separation prefix for deterministic screener tie-breaking.
pub const SCREENER_TIE_BREAK_DOMAIN: &[u8] = b"TF_SCREENER_TIE_V1\0";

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
    /// Deterministic BLAKE3 tie-break hash (`u64::from_le_bytes(blake3("TF_SCREENER_TIE_V1\0" || id)[..8])`).
    pub tie_break_hash: u64,
}

/// Compute exact deterministic BLAKE3 tie-break hash for `canonical_id`.
#[must_use]
pub fn compute_tie_break_hash(canonical_id: &str) -> u64 {
    let mut hasher = blake3::Hasher::new();
    hasher.update(SCREENER_TIE_BREAK_DOMAIN);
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

/// Integer piecewise-linear ramp returning `0` if `val <= lo`, `10_000` if `val >= hi`,
/// else `floor((val - lo) * 10_000 / (hi - lo))` (Section 1).
#[must_use]
pub const fn clamp_lerp_i128(val: i128, lo: i128, hi: i128) -> i32 {
    if hi <= lo || val <= lo {
        return 0;
    }
    if val >= hi {
        return 10_000;
    }
    (((val - lo) * 10_000) / (hi - lo)) as i32
}

/// Inverted integer ramp: returns `10_000` if `val <= best_lo`, `0` if `val >= worst_hi`.
#[must_use]
pub const fn inv_lerp_i128(val: i128, best_lo: i128, worst_hi: i128) -> i32 {
    10_000 - clamp_lerp_i128(val, best_lo, worst_hi)
}

/// Symmetric/asymmetric integer tent ramp: `0 -> 10_000` on `[lo..peak]` and `10_000 -> 0` on `[peak..hi]`.
#[must_use]
pub const fn tent_bps_i128(val: i128, lo: i128, peak: i128, hi: i128) -> i32 {
    if val <= lo || val >= hi {
        0
    } else if val <= peak {
        clamp_lerp_i128(val, lo, peak)
    } else {
        inv_lerp_i128(val, peak, hi)
    }
}

/// canonical 7-factor integer basis-point breakdown (`2_500 / 2_000 / 1_500 / 1_500 / 1_000 / 1_000 / 500`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenerFactorScoresBps {
    /// `S_liq` (`25%` = `2_500` bps).
    pub s_liq: i32,
    /// `S_spread_l5` (`20%` = `2_000` bps).
    pub s_spread_l5: i32,
    /// `S_vol_trad` (`15%` = `1_500` bps).
    pub s_vol_trad: i32,
    /// `S_opt_chain` (`15%` = `1_500` bps).
    pub s_opt_chain: i32,
    /// `S_cap_fit` (`10%` = `1_000` bps).
    pub s_cap_fit: i32,
    /// `S_regime_fit` (`10%` = `1_000` bps).
    pub s_regime_fit: i32,
    /// `S_edge_probe` (`5%` = `500` bps; zero-tuning, isolated from search registry).
    pub s_edge_probe: i32,
}

#[inline]
const fn clamp_bps_i128(v: i32) -> i128 {
    if v < 0 {
        0
    } else if v > 10_000 {
        10_000
    } else {
        v as i128
    }
}

/// Compute exact integer composite score in `0..=10_000` bps (zero floating-point).
#[must_use]
pub const fn compute_screener_composite_bps(s: &ScreenerFactorScoresBps) -> i32 {
    let num = 2_500 * clamp_bps_i128(s.s_liq)
        + 2_000 * clamp_bps_i128(s.s_spread_l5)
        + 1_500 * clamp_bps_i128(s.s_vol_trad)
        + 1_500 * clamp_bps_i128(s.s_opt_chain)
        + 1_000 * clamp_bps_i128(s.s_cap_fit)
        + 1_000 * clamp_bps_i128(s.s_regime_fit)
        + 500 * clamp_bps_i128(s.s_edge_probe);
    (num / 10_000) as i32
}

/// Plain-English 4-pillar scoring weights presented in Paper `12.1` & `12.4` (`sum == 10_000` bps).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FourPillarWeightsBps {
    /// Liquidity (easy to buy & sell without slippage), default `3_500` (`35%`).
    pub liquidity_bps: i32,
    /// Healthy Volatility (enough daily range to profit), default `2_500` (`25%`).
    pub volatility_bps: i32,
    /// Tight Spreads (lower hidden trading cost), default `2_000` (`20%`).
    pub tight_spreads_bps: i32,
    /// Clean Trend (fewer false whipsaw reversals), default `2_000` (`20%`).
    pub clean_trend_bps: i32,
}

impl Default for FourPillarWeightsBps {
    fn default() -> Self {
        Self {
            liquidity_bps: 3_500,
            volatility_bps: 2_500,
            tight_spreads_bps: 2_000,
            clean_trend_bps: 2_000,
        }
    }
}

impl FourPillarWeightsBps {
    /// Total integer weight sum (must equal `10_000` bps = `100%`).
    #[must_use]
    pub const fn sum(self) -> i64 {
        self.liquidity_bps as i64
            + self.volatility_bps as i64
            + self.tight_spreads_bps as i64
            + self.clean_trend_bps as i64
    }

    /// Validates that each pillar weight is in `0..=10_000` and total equals `10_000` bps.
    ///
    /// # Errors
    /// Returns a plain-English validation message when weights are out of range or unbalanced.
    pub fn validate(self) -> Result<(), String> {
        for (name, val) in [
            ("Liquidity", self.liquidity_bps),
            ("Healthy Volatility", self.volatility_bps),
            ("Tight Spreads", self.tight_spreads_bps),
            ("Clean Trend", self.clean_trend_bps),
        ] {
            if !(0..=10_000).contains(&val) {
                return Err(format!("{name} weight must be between 0% and 100%"));
            }
        }
        if self.sum() != 10_000 {
            return Err("Total scoring weights must equal exactly 100%".to_string());
        }
        Ok(())
    }

    /// Maps balanced 4-pillar integer weights onto the 7-factor integer scorer weights,
    /// guaranteeing an exact sum of `10_000` bps with zero floating-point drift.
    #[must_use]
    pub const fn to_seven_factor_weights(self) -> FactorWeightsBps {
        let liq_turn = (self.liquidity_bps * 50) / 100;
        let top5_dep = (self.liquidity_bps * 25) / 100;
        let opt_oi = self.liquidity_bps - liq_turn - top5_dep;
        let vol = (self.volatility_bps * 60) / 100;
        let margin = self.volatility_bps - vol;
        let spread = self.tight_spreads_bps;
        let edge = self.clean_trend_bps;
        let used = liq_turn + top5_dep + opt_oi + vol + margin + spread + edge;
        FactorWeightsBps {
            liquidity_turnover: liq_turn + (10_000 - used),
            spread_tightness: spread,
            top5_depth_resilience: top5_dep,
            realized_vol_range: vol,
            option_oi_density: opt_oi,
            margin_efficiency: margin,
            edge_probe: edge,
        }
    }
}

/// Validate a 7-factor weight vector (`0..=10_000` each, exact sum `10_000`).
///
/// # Errors
/// Returns a validation error when any weight is out of bounds or the sum is not `10_000`.
pub fn validate_seven_factor_weights(w: FactorWeightsBps) -> Result<(), String> {
    for (name, val) in [
        ("liquidity_turnover", w.liquidity_turnover),
        ("spread_tightness", w.spread_tightness),
        ("top5_depth_resilience", w.top5_depth_resilience),
        ("realized_vol_range", w.realized_vol_range),
        ("option_oi_density", w.option_oi_density),
        ("margin_efficiency", w.margin_efficiency),
        ("edge_probe", w.edge_probe),
    ] {
        if !(0..=10_000).contains(&val) {
            return Err(format!("{name} weight must be within 0..=10000 bps"));
        }
    }
    if w.sum() != 10_000 {
        return Err("Seven-factor weights must sum to exactly 10000 bps".to_string());
    }
    Ok(())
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

    #[test]
    fn screener_golden_numeric_examples_and_four_pillar_weights() {
        // Golden vector 1: NIFTY = 9_175 bps
        let nifty = ScreenerFactorScoresBps {
            s_liq: 9_800,
            s_spread_l5: 9_600,
            s_vol_trad: 8_200,
            s_opt_chain: 9_900,
            s_cap_fit: 9_000,
            s_regime_fit: 8_500,
            s_edge_probe: 6_800,
        };
        assert_eq!(compute_screener_composite_bps(&nifty), 9_175);

        // Golden vector 2: RELIANCE = 7_810 bps
        let reliance = ScreenerFactorScoresBps {
            s_liq: 8_400,
            s_spread_l5: 8_100,
            s_vol_trad: 7_200,
            s_opt_chain: 7_600,
            s_cap_fit: 8_200,
            s_regime_fit: 7_400,
            s_edge_probe: 6_200,
        };
        assert_eq!(compute_screener_composite_bps(&reliance), 7_810);

        // Golden vector 3: CRUDEOIL = 7_560 bps
        let crudeoil = ScreenerFactorScoresBps {
            s_liq: 7_900,
            s_spread_l5: 7_400,
            s_vol_trad: 8_600,
            s_opt_chain: 6_800,
            s_cap_fit: 6_900,
            s_regime_fit: 7_800,
            s_edge_probe: 6_500,
        };
        assert_eq!(compute_screener_composite_bps(&crudeoil), 7_560);

        // Integer ramp helpers
        assert_eq!(clamp_lerp_i128(50, 100, 200), 0);
        assert_eq!(clamp_lerp_i128(150, 100, 200), 5_000);
        assert_eq!(clamp_lerp_i128(250, 100, 200), 10_000);
        assert_eq!(inv_lerp_i128(100, 100, 200), 10_000);
        assert_eq!(inv_lerp_i128(200, 100, 200), 0);
        assert_eq!(tent_bps_i128(2_800, 1_200, 2_800, 6_500), 10_000);
        assert_eq!(tent_bps_i128(1_000, 1_200, 2_800, 6_500), 0);
        assert_eq!(tent_bps_i128(7_000, 1_200, 2_800, 6_500), 0);

        // 4-pillar weights validation & exact integer conversion
        let w = FourPillarWeightsBps::default();
        assert!(w.validate().is_ok());
        let seven = w.to_seven_factor_weights();
        assert_eq!(seven.sum(), 10_000);
        assert!(validate_seven_factor_weights(seven).is_ok());

        let bad = FourPillarWeightsBps {
            liquidity_bps: 4_000,
            ..w
        };
        assert!(bad.validate().is_err());
    }
}
