//! Three-tier storage-budget allocator (`TIER_A_FULL_L5`, `TIER_B_1S_L1`, `TIER_C_1M_BARS`),
//! anti-churn hysteresis (`min_dwell_days = 10`, `promote_margin_bps`), and hard pinning guard
//! for open positions, live C18 certs, shadow slots, and operator pins (`RACE-20`, `tf-p1-f10-t4`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tf_core::instrument::InstrumentKey;

use crate::UniverseTier;
use crate::scorer::ScoredCandidate;

/// Default minimum trading-day dwell time before an unpinned incumbent can be demoted.
pub const DEFAULT_MIN_DWELL_DAYS: u32 = 10;
/// Default challenger score lead required to displace a matured unpinned incumbent (`300 bps`).
pub const DEFAULT_PROMOTE_MARGIN_BPS: i32 = 300;

/// Pin reason protecting an active symbol from demotion (`m0021` `active_universe_members`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PinReason {
    /// Unpinned — eligible for normal hysteresis rotation.
    None,
    /// Open live or paper position (immutable system pin).
    OpenPos,
    /// Active live C18 certificate (immutable system pin).
    LiveCert,
    /// Active C17 shadow slot (immutable system pin).
    ShadowSlot,
    /// Explicit solo-operator pin toggled via UI/CLI.
    OperatorPin,
}

impl PinReason {
    /// Returns `true` for any hard pin (`!= None`).
    #[must_use]
    pub const fn is_pinned(self) -> bool {
        !matches!(self, Self::None)
    }

    /// Returns `true` for system-owned pins (`OPEN_POS`, `LIVE_CERT`, `SHADOW_SLOT`) that UI
    /// unpin requests must reject with `409 ERR_PIN_PROTECTED`.
    #[must_use]
    pub const fn is_system_protected(self) -> bool {
        matches!(self, Self::OpenPos | Self::LiveCert | Self::ShadowSlot)
    }
}

/// Active host tier budget caps (`m0021` `screener_tier_budgets`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TierBudget {
    /// Tier A (`TIER_A_FULL_L5`) capacity (default `12`: 4 Dhan F&O + 5 Zerodha EQ + 3 Fyers MCX).
    pub tier_a_cap: usize,
    /// Tier B (`TIER_B_1S_L1`) capacity (default `30`).
    pub tier_b_cap: usize,
    /// Tier C (`TIER_C_1M_BARS`) capacity.
    pub tier_c_cap: usize,
    /// Anti-churn minimum dwell trading days (`10`).
    pub min_dwell_days: u32,
    /// Challenger lead margin required to displace an unpinned incumbent (bps).
    pub promote_margin_bps: i32,
}

impl Default for TierBudget {
    fn default() -> Self {
        Self {
            tier_a_cap: crate::MAX_TIER_A_UNDERLYINGS,
            tier_b_cap: crate::MAX_TIER_B_UNDERLYINGS,
            tier_c_cap: 200,
            min_dwell_days: DEFAULT_MIN_DWELL_DAYS,
            promote_margin_bps: DEFAULT_PROMOTE_MARGIN_BPS,
        }
    }
}

/// Existing membership state carried into the next rebalance cycle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncumbentMember {
    /// Canonical 6-part instrument ID.
    pub canonical_id: String,
    /// Instrument key.
    pub instrument_key: InstrumentKey,
    /// Previous assigned tier.
    pub current_tier: UniverseTier,
    /// Consecutive trading days held in `current_tier`.
    pub dwell_days: u32,
    /// Hard pin reason (`None` if unpinned).
    pub pin_reason: PinReason,
}

/// Resulting member emitted in an [`AllocationPlan`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllocatedMember {
    /// Canonical 6-part instrument ID.
    pub canonical_id: String,
    /// Instrument key.
    pub instrument_key: InstrumentKey,
    /// Newly assigned tier.
    pub tier: UniverseTier,
    /// Composite score in integer bps.
    pub composite_score_bps: i32,
    /// Active pin reason.
    pub pin_reason: PinReason,
    /// Updated dwell day count.
    pub dwell_days: u32,
}

/// Output of [`allocate_universe_tiers`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllocationPlan {
    /// All assigned universe members ordered by tier then score.
    pub members: Vec<AllocatedMember>,
    /// `true` when pinned count saturated or exceeded `>= 80%` of `tier_a_cap` -> emit C12 `P1`
    /// `C22_PINNED_SATURATION` while shedding ONLY unpinned symbols.
    pub emit_p1_pinned_saturation: bool,
    /// Count of Tier A members.
    pub tier_a_count: usize,
    /// Count of Tier B members.
    pub tier_b_count: usize,
    /// Count of Tier C members.
    pub tier_c_count: usize,
}

/// Allocate deterministically ranked candidates into Tier A / B / C respecting hard pins
/// (`RACE-20`) and anti-churn hysteresis (`min_dwell_days`, `promote_margin_bps`).
///
/// Pinned symbols are ALWAYS allocated BEFORE unpinned challengers, so even during simultaneous
/// score collapse and `256 GB` emergency cap trims, `0` pinned symbols are ever evicted from Tier A.
#[must_use]
pub fn allocate_universe_tiers(
    ranked: &[ScoredCandidate],
    incumbents: &[IncumbentMember],
    budget: TierBudget,
) -> AllocationPlan {
    let score_by_key: BTreeMap<InstrumentKey, &ScoredCandidate> =
        ranked.iter().map(|c| (c.instrument_key, c)).collect();
    let inc_by_key: BTreeMap<InstrumentKey, &IncumbentMember> =
        incumbents.iter().map(|i| (i.instrument_key, i)).collect();

    let mut assigned_keys: BTreeSet<InstrumentKey> = BTreeSet::new();
    let mut tier_a: Vec<AllocatedMember> = Vec::new();
    let mut tier_b: Vec<AllocatedMember> = Vec::new();
    let mut tier_c: Vec<AllocatedMember> = Vec::new();

    // Pass 1 (RACE-20 Hard Pinning): allocate ALL pinned incumbents to Tier A first — NEVER evict!
    let mut pinned_incumbents: Vec<&IncumbentMember> = incumbents
        .iter()
        .filter(|i| i.pin_reason.is_pinned())
        .collect();
    pinned_incumbents.sort_by_key(|i| i.instrument_key);

    for inc in pinned_incumbents {
        let score = score_by_key
            .get(&inc.instrument_key)
            .map_or(0, |c| c.composite_score_bps);
        tier_a.push(AllocatedMember {
            canonical_id: inc.canonical_id.clone(),
            instrument_key: inc.instrument_key,
            tier: UniverseTier::TierAFullL5,
            composite_score_bps: score,
            pin_reason: inc.pin_reason,
            dwell_days: inc.dwell_days.saturating_add(1),
        });
        assigned_keys.insert(inc.instrument_key);
    }

    let pinned_a_count = tier_a.len();
    let saturation_threshold = ((budget.tier_a_cap * 80) / 100).max(1);
    let emit_p1_pinned_saturation = pinned_a_count >= saturation_threshold;

    // Pass 2 (Anti-Churn Hysteresis for unpinned Tier A incumbents): retain incumbents whose
    // dwell_days < min_dwell_days OR whose best unallocated challenger does not lead by promote_margin_bps.
    let best_challenger_score = ranked
        .iter()
        .find(|c| {
            !assigned_keys.contains(&c.instrument_key)
                && inc_by_key
                    .get(&c.instrument_key)
                    .is_none_or(|inc| inc.current_tier != UniverseTier::TierAFullL5)
        })
        .map_or(i32::MIN, |c| c.composite_score_bps);

    let mut unpinned_a_incumbents: Vec<(&IncumbentMember, i32)> = incumbents
        .iter()
        .filter(|i| !i.pin_reason.is_pinned() && i.current_tier == UniverseTier::TierAFullL5)
        .filter_map(|i| {
            score_by_key
                .get(&i.instrument_key)
                .map(|c| (i, c.composite_score_bps))
        })
        .collect();
    unpinned_a_incumbents.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.0.instrument_key.cmp(&b.0.instrument_key))
    });

    for (inc, score) in unpinned_a_incumbents {
        if tier_a.len() >= budget.tier_a_cap {
            break;
        }
        let protected_by_dwell = inc.dwell_days < budget.min_dwell_days;
        let protected_by_margin =
            best_challenger_score < score.saturating_add(budget.promote_margin_bps);
        if protected_by_dwell || protected_by_margin {
            tier_a.push(AllocatedMember {
                canonical_id: inc.canonical_id.clone(),
                instrument_key: inc.instrument_key,
                tier: UniverseTier::TierAFullL5,
                composite_score_bps: score,
                pin_reason: PinReason::None,
                dwell_days: inc.dwell_days.saturating_add(1),
            });
            assigned_keys.insert(inc.instrument_key);
        }
    }

    // Pass 3: Fill remaining Tier A, Tier B, and Tier C slots top-down from deterministic ranking.
    for cand in ranked {
        if assigned_keys.contains(&cand.instrument_key) {
            continue;
        }
        let prev = inc_by_key.get(&cand.instrument_key).copied();
        let target_tier = if tier_a.len() < budget.tier_a_cap {
            UniverseTier::TierAFullL5
        } else if tier_b.len() < budget.tier_b_cap {
            UniverseTier::TierB1sL1
        } else if tier_c.len() < budget.tier_c_cap {
            UniverseTier::TierC1mBars
        } else {
            continue;
        };

        let dwell = match prev {
            Some(i) if i.current_tier == target_tier => i.dwell_days.saturating_add(1),
            _ => 1,
        };
        let member = AllocatedMember {
            canonical_id: cand.canonical_id.clone(),
            instrument_key: cand.instrument_key,
            tier: target_tier,
            composite_score_bps: cand.composite_score_bps,
            pin_reason: PinReason::None,
            dwell_days: dwell,
        };
        match target_tier {
            UniverseTier::TierAFullL5 => tier_a.push(member),
            UniverseTier::TierB1sL1 => tier_b.push(member),
            UniverseTier::TierC1mBars => tier_c.push(member),
        }
        assigned_keys.insert(cand.instrument_key);
    }

    let tier_a_count = tier_a.len();
    let tier_b_count = tier_b.len();
    let tier_c_count = tier_c.len();
    let mut members = Vec::with_capacity(tier_a_count + tier_b_count + tier_c_count);
    members.extend(tier_a);
    members.extend(tier_b);
    members.extend(tier_c);

    AllocationPlan {
        members,
        emit_p1_pinned_saturation,
        tier_a_count,
        tier_b_count,
        tier_c_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scorer::{FactorWeightsBps, SevenFactorBps, score_and_rank_candidates};

    fn mk_cand(id: &str, bps: i32) -> (String, SevenFactorBps) {
        (
            id.to_string(),
            SevenFactorBps {
                liquidity_turnover_bps: bps,
                spread_tightness_bps: bps,
                top5_depth_resilience_bps: bps,
                realized_vol_range_bps: bps,
                option_oi_density_bps: bps,
                margin_efficiency_bps: bps,
                edge_probe_bps: bps,
            },
        )
    }

    #[test]
    fn hysteresis_min_dwell_10_and_promote_margin() {
        let budget = TierBudget {
            tier_a_cap: 1,
            tier_b_cap: 2,
            tier_c_cap: 5,
            min_dwell_days: 10,
            promote_margin_bps: 300,
        };
        let ranked = score_and_rank_candidates(
            &[
                mk_cand("NSE:INCUMBENT:EQ:PERP:0:EQ", 7_000),
                mk_cand("NSE:CHALLENGER:EQ:PERP:0:EQ", 8_500),
            ],
            FactorWeightsBps::default(),
        );

        // Dwell = 5 (< 10) -> incumbent stays in Tier A despite challenger scoring +1_500 bps!
        let inc_young = IncumbentMember {
            canonical_id: "NSE:INCUMBENT:EQ:PERP:0:EQ".to_string(),
            instrument_key: InstrumentKey::from_canonical_str("NSE:INCUMBENT:EQ:PERP:0:EQ"),
            current_tier: UniverseTier::TierAFullL5,
            dwell_days: 5,
            pin_reason: PinReason::None,
        };
        let p1 = allocate_universe_tiers(&ranked, std::slice::from_ref(&inc_young), budget);
        assert_eq!(p1.members[0].canonical_id, "NSE:INCUMBENT:EQ:PERP:0:EQ");
        assert_eq!(p1.members[0].tier, UniverseTier::TierAFullL5);

        // Dwell = 10 AND challenger leads by >= 300 bps -> challenger takes Tier A!
        let mut inc_mature = inc_young;
        inc_mature.dwell_days = 10;
        let p2 = allocate_universe_tiers(&ranked, &[inc_mature], budget);
        assert_eq!(p2.members[0].canonical_id, "NSE:CHALLENGER:EQ:PERP:0:EQ");
        assert_eq!(p2.members[0].tier, UniverseTier::TierAFullL5);
    }
}
