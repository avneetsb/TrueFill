//! Three-tier storage-budget allocator (`TIER_A_FULL_L5`, `TIER_B_1S_L1`, `TIER_C_1M_BARS`),
//! anti-churn hysteresis (`min_dwell_days = 10`, `promote_margin_bps`), and hard pinning guard
//! for open positions, live certs, shadow slots, and operator pins (`RACE-20`, `tf-p1-f10-t4`).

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
    /// Active live certificate (immutable system pin).
    LiveCert,
    /// Active alpha loop shadow slot (immutable system pin).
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
    /// `true` when pinned count saturated or exceeded `>= 80%` of `tier_a_cap` -> emit Alerting `P1`
    /// `SCREENER_PINNED_SATURATION` while shedding ONLY unpinned symbols.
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

/// Output of [`plan_emergency_disk_squeeze`]: demotes ONLY unpinned Tier-B symbols
/// (lowest score first) into Tier-C while leaving ALL Tier-A and pinned symbols untouched.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmergencySqueezePlan {
    /// Updated allocation plan with unpinned Tier-B excess moved to Tier-C.
    pub plan: AllocationPlan,
    /// Canonical IDs demoted from Tier-B to Tier-C.
    pub demoted_from_tier_b: Vec<String>,
    /// Guaranteed `0`: zero Tier-A or pinned symbols are ever evicted by a disk squeeze.
    pub tier_a_evicted: usize,
}

/// Squeeze unpinned `TIER_B_1S_L1` members (lowest composite score first) down to `TIER_C_1M_BARS`
/// until `tier_b_count <= target_tier_b_cap`, protecting ALL Tier-A and pinned symbols.
#[must_use]
pub fn plan_emergency_disk_squeeze(
    plan: &AllocationPlan,
    target_tier_b_cap: usize,
) -> EmergencySqueezePlan {
    let mut members = plan.members.clone();
    let mut tier_b_indices: Vec<(usize, i32, InstrumentKey)> = members
        .iter()
        .enumerate()
        .filter(|(_, m)| m.tier == UniverseTier::TierB1sL1 && !m.pin_reason.is_pinned())
        .map(|(idx, m)| (idx, m.composite_score_bps, m.instrument_key))
        .collect();
    // Lowest score first so weakest unpinned Tier-B backups are shed first.
    tier_b_indices.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.cmp(&b.2)));

    let mut current_b = members
        .iter()
        .filter(|m| m.tier == UniverseTier::TierB1sL1)
        .count();
    let mut demoted = Vec::new();
    for (idx, _, _) in tier_b_indices {
        if current_b <= target_tier_b_cap {
            break;
        }
        members[idx].tier = UniverseTier::TierC1mBars;
        demoted.push(members[idx].canonical_id.clone());
        current_b = current_b.saturating_sub(1);
    }

    let tier_a_count = members
        .iter()
        .filter(|m| m.tier == UniverseTier::TierAFullL5)
        .count();
    let tier_b_count = current_b;
    let tier_c_count = members
        .iter()
        .filter(|m| m.tier == UniverseTier::TierC1mBars)
        .count();

    EmergencySqueezePlan {
        plan: AllocationPlan {
            members,
            emit_p1_pinned_saturation: plan.emit_p1_pinned_saturation,
            tier_a_count,
            tier_b_count,
            tier_c_count,
        },
        demoted_from_tier_b: demoted,
        tier_a_evicted: 0,
    }
}

/// Queued weekly Saturday `09:00 IST` swap proposal pairing an unpinned Tier-A incumbent with a
/// stronger eligible Tier-B challenger inside the same broker segment (`Paper 12.2`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedSwapCandidate {
    /// Outgoing Tier-A canonical instrument ID.
    pub out_canonical_id: String,
    /// Incoming Tier-B challenger canonical instrument ID.
    pub in_canonical_id: String,
    /// Shared broker segment label (e.g. `"Zerodha · Stocks"`).
    pub broker_segment: String,
    /// Outgoing incumbent score (bps).
    pub out_score_bps: i32,
    /// Incoming challenger score (bps).
    pub in_score_bps: i32,
    /// Net score improvement in integer bps (`in_score_bps - out_score_bps`).
    pub score_gain_bps: i32,
    /// Estimated daily storage delta in signed bytes.
    pub daily_bytes_delta: i64,
    /// Whether the outgoing incumbent holds an open position (blocks mid-week removal).
    pub out_has_open_position: bool,
}

/// Input metadata describing a symbol's segment & byte footprint for swap previewing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwapPreviewMeta {
    /// Canonical instrument ID.
    pub canonical_id: String,
    /// Broker segment label.
    pub broker_segment: String,
    /// Estimated daily storage bytes.
    pub est_daily_bytes: u64,
    /// Whether an open position currently sits on this symbol.
    pub has_open_position: bool,
}

/// Compute same-segment weekly Saturday review swap previews where an eligible Tier-B challenger
/// outperforms an unpinned Tier-A incumbent by at least `min_gain_bps` (default `300 bps`).
#[must_use]
pub fn compute_weekly_swap_preview(
    plan: &AllocationPlan,
    meta: &BTreeMap<String, SwapPreviewMeta>,
    min_gain_bps: i32,
) -> Vec<QueuedSwapCandidate> {
    let mut best_in_by_seg: BTreeMap<String, (&AllocatedMember, &SwapPreviewMeta)> =
        BTreeMap::new();
    let mut worst_out_by_seg: BTreeMap<String, (&AllocatedMember, &SwapPreviewMeta)> =
        BTreeMap::new();

    for m in &plan.members {
        let Some(info) = meta.get(&m.canonical_id) else {
            continue;
        };
        if m.tier == UniverseTier::TierB1sL1 {
            let replace = best_in_by_seg.get(&info.broker_segment).is_none_or(|cur| {
                m.composite_score_bps > cur.0.composite_score_bps
                    || (m.composite_score_bps == cur.0.composite_score_bps
                        && m.instrument_key < cur.0.instrument_key)
            });
            if replace {
                best_in_by_seg.insert(info.broker_segment.clone(), (m, info));
            }
        } else if m.tier == UniverseTier::TierAFullL5 && !m.pin_reason.is_pinned() {
            let replace = worst_out_by_seg
                .get(&info.broker_segment)
                .is_none_or(|cur| {
                    m.composite_score_bps < cur.0.composite_score_bps
                        || (m.composite_score_bps == cur.0.composite_score_bps
                            && m.instrument_key > cur.0.instrument_key)
                });
            if replace {
                worst_out_by_seg.insert(info.broker_segment.clone(), (m, info));
            }
        }
    }

    let mut out = Vec::new();
    for (seg, (inc, inc_meta)) in worst_out_by_seg {
        if let Some((chal, chal_meta)) = best_in_by_seg.get(&seg) {
            let gain = chal.composite_score_bps - inc.composite_score_bps;
            if gain >= min_gain_bps {
                let delta = i64::try_from(chal_meta.est_daily_bytes).unwrap_or(i64::MAX)
                    - i64::try_from(inc_meta.est_daily_bytes).unwrap_or(i64::MAX);
                out.push(QueuedSwapCandidate {
                    out_canonical_id: inc.canonical_id.clone(),
                    in_canonical_id: chal.canonical_id.clone(),
                    broker_segment: seg,
                    out_score_bps: inc.composite_score_bps,
                    in_score_bps: chal.composite_score_bps,
                    score_gain_bps: gain,
                    daily_bytes_delta: delta,
                    out_has_open_position: inc_meta.has_open_position,
                });
            }
        }
    }
    out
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

    #[test]
    fn emergency_disk_squeeze_and_weekly_swap_preview() {
        let budget = TierBudget {
            tier_a_cap: 1,
            tier_b_cap: 3,
            tier_c_cap: 5,
            min_dwell_days: 10,
            promote_margin_bps: 300,
        };
        let ranked = score_and_rank_candidates(
            &[
                mk_cand("NSE:TCS:EQ:PERP:0:EQ", 7_400),
                mk_cand("NSE:TATAMOTORS:EQ:PERP:0:EQ", 8_600),
                mk_cand("NSE:BHARTIARTL:EQ:PERP:0:EQ", 7_300),
                mk_cand("NSE:LT:EQ:PERP:0:EQ", 7_000),
            ],
            FactorWeightsBps::default(),
        );
        let inc = vec![IncumbentMember {
            canonical_id: "NSE:TCS:EQ:PERP:0:EQ".to_string(),
            instrument_key: InstrumentKey::from_canonical_str("NSE:TCS:EQ:PERP:0:EQ"),
            current_tier: UniverseTier::TierAFullL5,
            dwell_days: 12,
            pin_reason: PinReason::None,
        }];
        let plan = allocate_universe_tiers(
            &ranked,
            &inc,
            TierBudget {
                min_dwell_days: 15,
                ..budget
            },
        );

        let mut meta = BTreeMap::new();
        meta.insert(
            "NSE:TCS:EQ:PERP:0:EQ".to_string(),
            SwapPreviewMeta {
                canonical_id: "NSE:TCS:EQ:PERP:0:EQ".to_string(),
                broker_segment: "Zerodha · Stocks".to_string(),
                est_daily_bytes: 3_100_000,
                has_open_position: false,
            },
        );
        meta.insert(
            "NSE:TATAMOTORS:EQ:PERP:0:EQ".to_string(),
            SwapPreviewMeta {
                canonical_id: "NSE:TATAMOTORS:EQ:PERP:0:EQ".to_string(),
                broker_segment: "Zerodha · Stocks".to_string(),
                est_daily_bytes: 3_500_000,
                has_open_position: false,
            },
        );
        let swaps = compute_weekly_swap_preview(&plan, &meta, 300);
        assert_eq!(swaps.len(), 1);
        assert_eq!(swaps[0].out_canonical_id, "NSE:TCS:EQ:PERP:0:EQ");
        assert_eq!(swaps[0].in_canonical_id, "NSE:TATAMOTORS:EQ:PERP:0:EQ");
        assert_eq!(swaps[0].score_gain_bps, 1_200);
        assert_eq!(swaps[0].daily_bytes_delta, 400_000);

        let squeezed = plan_emergency_disk_squeeze(&plan, 1);
        assert_eq!(squeezed.tier_a_evicted, 0);
        assert_eq!(squeezed.plan.tier_a_count, 1);
        assert_eq!(squeezed.plan.tier_b_count, 1);
        assert_eq!(squeezed.demoted_from_tier_b.len(), 2);
        assert_eq!(squeezed.demoted_from_tier_b[0], "NSE:LT:EQ:PERP:0:EQ");
    }
}
