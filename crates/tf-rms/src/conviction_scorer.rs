//! Deterministic Top-20 Regime-Conditioned Conviction Scorer (`tf-p2-f13-t6`, `ARCH-01` pure,
//! `ARCH-09` zero floats, `m0024` `broker_conviction_rankings` parity).
//!
//! Scores eligible non-excluded symbols per broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`) strictly
//! in integer basis points (`0..=10_000`) conditioned on:
//! - Live C06 regime alignment (`0..=10_000 bps`, weight `30%`)
//! - Volatility suitability (`0..=10_000 bps`, weight `20%`)
//! - Market structure trend/range alignment (`0..=10_000 bps`, weight `20%`)
//! - L5 orderbook liquidity depth score (`0..=10_000 bps`, weight `15%`)
//! - Post-Budget-2026 cost-hurdle edge (`net_edge_bps > 0`, weight `15%`)
//!
//! Tie-breaking is strictly deterministic `(conviction_bps DESC, instrument_key ASC)`, capped at
//! `TOP_20_MAX_CANDIDATES = 20` per broker so Backtest, Paper, and Live produce bit-exact rankings.

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentKey, Paise};

/// Maximum ranked candidate queue depth per broker (`ADR-C16-05`, superseding legacy `= 1`).
pub const TOP_20_MAX_CANDIDATES: usize = 20;

/// Raw factor inputs (all integer bps `0..=10_000`) for one candidate symbol on a broker.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConvictionCandidateInput {
    /// Owning broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Owning strategy ID.
    pub strategy_id: u32,
    /// Canonical instrument key.
    pub instrument_key: InstrumentKey,
    /// Underlying root ticker.
    pub underlying: String,
    /// Live C06 regime label (e.g. `"TREND_LOW_VOL"`, `"RANGE_MEAN_REV"`).
    pub regime_id: String,
    /// Whether the symbol passed C10 surveillance/exclusion checks (`false` -> filtered out).
    pub eligible_non_excluded: bool,
    /// C06 regime-to-strategy fit score (`0..=10_000 bps`).
    pub regime_fit_bps: u16,
    /// Volatility regime compatibility score (`0..=10_000 bps`).
    pub volatility_fit_bps: u16,
    /// Market structure (trend/range) alignment score (`0..=10_000 bps`).
    pub structure_alignment_bps: u16,
    /// L5 liquidity depth & spread quality score (`0..=10_000 bps`).
    pub liquidity_depth_bps: u16,
    /// Expected gross trade edge in bps.
    pub expected_gross_edge_bps: u16,
    /// Post-Budget-2026 statutory fee + slippage hurdle in bps.
    pub post_budget_2026_cost_hurdle_bps: u16,
    /// Pre-computed required intraday short/long margin in exact paise (`> 0`).
    pub required_margin_paise: Paise,
}

/// Ranked candidate row persisted to `broker_conviction_rankings` (`rank_pos 1..=20`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankedConvictionCandidate {
    /// Owning broker.
    pub broker_id: BrokerId,
    /// 1-indexed rank (`1..=20`, strictly decreasing conviction).
    pub rank_pos: u8,
    /// Owning strategy ID.
    pub strategy_id: u32,
    /// Canonical instrument key.
    pub instrument_key: InstrumentKey,
    /// Underlying ticker.
    pub underlying: String,
    /// Live C06 regime label.
    pub regime_id: String,
    /// Composite integer conviction score (`0..=10_000 bps`).
    pub conviction_bps: u16,
    /// Required margin in exact paise.
    pub required_margin_paise: Paise,
}

/// Compute exact integer composite conviction score (`0..=10_000 bps`, zero floats).
///
/// Candidates whose `expected_gross_edge_bps <= post_budget_2026_cost_hurdle_bps` or whose
/// `eligible_non_excluded == false` receive `0` (disqualified from Top-20 ranking).
#[must_use]
pub const fn compute_conviction_bps(input: &ConvictionCandidateInput) -> u16 {
    if !input.eligible_non_excluded || input.required_margin_paise.0 <= 0 {
        return 0;
    }
    if input.expected_gross_edge_bps <= input.post_budget_2026_cost_hurdle_bps {
        return 0;
    }
    let net_edge_bps = input.expected_gross_edge_bps - input.post_budget_2026_cost_hurdle_bps;
    // Scale net edge into 0..=10_000 bps (100 bps net edge = full 10_000 score).
    let edge_score = if net_edge_bps >= 100 {
        10_000_u32
    } else {
        (net_edge_bps as u32) * 100
    };

    let r = if input.regime_fit_bps > 10_000 {
        10_000_u32
    } else {
        input.regime_fit_bps as u32
    };
    let v = if input.volatility_fit_bps > 10_000 {
        10_000_u32
    } else {
        input.volatility_fit_bps as u32
    };
    let s = if input.structure_alignment_bps > 10_000 {
        10_000_u32
    } else {
        input.structure_alignment_bps as u32
    };
    let l = if input.liquidity_depth_bps > 10_000 {
        10_000_u32
    } else {
        input.liquidity_depth_bps as u32
    };

    // Weighted sum: 30% regime + 20% vol + 20% structure + 15% liquidity + 15% cost-adjusted edge = 100%.
    let weighted = (r * 30 + v * 20 + s * 20 + l * 15 + edge_score * 15) / 100;
    if weighted > 10_000 {
        10_000
    } else {
        weighted as u16
    }
}

/// Score, filter (`>= min_conviction_bps`), deterministically sort by
/// `(conviction_bps DESC, instrument_key ASC)`, and truncate strictly to the Top-20 queue
/// for `broker_id`.
#[must_use]
pub fn rank_top20_for_broker(
    broker_id: BrokerId,
    candidates: &[ConvictionCandidateInput],
    min_conviction_bps: u16,
) -> Vec<RankedConvictionCandidate> {
    let mut scored: Vec<(u16, &ConvictionCandidateInput)> = candidates
        .iter()
        .filter(|c| c.broker_id == broker_id)
        .filter_map(|c| {
            let score = compute_conviction_bps(c);
            (score > 0 && score >= min_conviction_bps).then_some((score, c))
        })
        .collect();

    // Deterministic tie-break: conviction_bps DESC, instrument_key ASC.
    scored.sort_by(|(sa, a), (sb, b)| {
        sb.cmp(sa)
            .then_with(|| a.instrument_key.0.cmp(&b.instrument_key.0))
    });
    scored.truncate(TOP_20_MAX_CANDIDATES);

    scored
        .into_iter()
        .enumerate()
        .map(|(idx, (score, c))| RankedConvictionCandidate {
            broker_id,
            rank_pos: (idx + 1) as u8,
            strategy_id: c.strategy_id,
            instrument_key: c.instrument_key,
            underlying: c.underlying.clone(),
            regime_id: c.regime_id.clone(),
            conviction_bps: score,
            required_margin_paise: c.required_margin_paise,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_candidate(
        key: u64,
        regime_fit: u16,
        gross_edge: u16,
        eligible: bool,
    ) -> ConvictionCandidateInput {
        ConvictionCandidateInput {
            broker_id: BrokerId::Dhan,
            strategy_id: 1,
            instrument_key: InstrumentKey(key),
            underlying: format!("SYM{key}"),
            regime_id: "TREND_LOW_VOL".to_string(),
            eligible_non_excluded: eligible,
            regime_fit_bps: regime_fit,
            volatility_fit_bps: 8_000,
            structure_alignment_bps: 8_000,
            liquidity_depth_bps: 8_500,
            expected_gross_edge_bps: gross_edge,
            post_budget_2026_cost_hurdle_bps: 20,
            required_margin_paise: Paise(5_000_000),
        }
    }

    #[test]
    fn ranks_top20_deterministically_excludes_sub_hurdle_and_breaks_ties_by_instrument_key() {
        let mut inputs = Vec::new();
        // 25 eligible symbols + 1 excluded + 1 failing post-Budget-2026 cost hurdle.
        for i in 1..=25_u64 {
            // Intentional tie between keys 10 and 20!
            let fit = if i == 10 || i == 20 {
                9_500
            } else {
                7_000 + (i as u16) * 50
            };
            inputs.push(mk_candidate(i, fit, 90, true));
        }
        inputs.push(mk_candidate(99, 10_000, 120, false)); // Excluded -> score 0
        inputs.push(mk_candidate(100, 10_000, 15, true)); // Below 20 bps hurdle -> score 0

        let ranked = rank_top20_for_broker(BrokerId::Dhan, &inputs, 7_000);
        assert_eq!(ranked.len(), 20);
        // Rank 1 and Rank 2 are tied keys 10 and 20 -> instrument_key ASC puts 10 BEFORE 20!
        assert_eq!(ranked[0].rank_pos, 1);
        assert_eq!(ranked[0].instrument_key, InstrumentKey(10));
        assert_eq!(ranked[1].rank_pos, 2);
        assert_eq!(ranked[1].instrument_key, InstrumentKey(20));
        assert_eq!(ranked[0].conviction_bps, ranked[1].conviction_bps);

        // Strictly monotonic non-increasing conviction across all 20 ranks.
        for w in ranked.windows(2) {
            assert!(w[0].conviction_bps >= w[1].conviction_bps);
            if w[0].conviction_bps == w[1].conviction_bps {
                assert!(w[0].instrument_key.0 < w[1].instrument_key.0);
            }
        }
        assert!(ranked.iter().all(|r| r.instrument_key != InstrumentKey(99)));
        assert!(
            ranked
                .iter()
                .all(|r| r.instrument_key != InstrumentKey(100))
        );
    }
}
