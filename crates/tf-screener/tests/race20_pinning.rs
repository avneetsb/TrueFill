//! `RACE-20` pinning guard integration test (`tf-p1-f10-t4`):
//! Proves `0` pinned symbols (`OPEN_POS`, `LIVE_CERT`, `SHADOW_SLOT`, `OPERATOR_PIN`) are ever
//! demoted during simultaneous score collapse and `256 GB` emergency cap trimming, while unpinned
//! symbols are shed and `SCREENER_PINNED_SATURATION` P1 alert fires when pins approach `tier_a_cap`.

use tf_core::instrument::InstrumentKey;
use tf_screener::UniverseTier;
use tf_screener::allocator::{IncumbentMember, PinReason, TierBudget, allocate_universe_tiers};
use tf_screener::scorer::{FactorWeightsBps, SevenFactorBps, score_and_rank_candidates};

fn factors(bps: i32) -> SevenFactorBps {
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
fn race20_zero_pinned_evictions_under_score_collapse_and_emergency_cap_trim() {
    let pinned_specs = [
        ("NFO:NIFTY:FUT:20261231:0:FUT", PinReason::OpenPos),
        ("NFO:BANKNIFTY:FUT:20261231:0:FUT", PinReason::LiveCert),
        ("MCX:CRUDEOIL:COM:20270119:0:FUT", PinReason::ShadowSlot),
        ("NSE:RELIANCE:EQ:PERP:0:EQ", PinReason::OperatorPin),
    ];

    // All 4 pinned symbols suffer severe score collapse (100 bps) while 6 fresh unpinned
    // challengers score 9_900 bps, AND emergency disk trim shrinks tier_a_cap from 12 down to 5!
    let mut candidates = Vec::new();
    let mut incumbents = Vec::new();
    for (id, reason) in pinned_specs {
        candidates.push((id.to_string(), factors(100)));
        incumbents.push(IncumbentMember {
            canonical_id: id.to_string(),
            instrument_key: InstrumentKey::from_canonical_str(id),
            current_tier: UniverseTier::TierAFullL5,
            dwell_days: 30, // Mature dwell — only the hard pin protects them!
            pin_reason: reason,
        });
    }
    for i in 0..6 {
        candidates.push((format!("NSE:CHAL{i}:EQ:PERP:0:EQ"), factors(9_900)));
    }

    let ranked = score_and_rank_candidates(&candidates, FactorWeightsBps::default());
    let emergency_budget = TierBudget {
        tier_a_cap: 5, // 4/5 = 80% pinned -> triggers SCREENER_PINNED_SATURATION P1
        tier_b_cap: 3,
        tier_c_cap: 10,
        min_dwell_days: 10,
        promote_margin_bps: 300,
    };

    let plan = allocate_universe_tiers(&ranked, &incumbents, emergency_budget);
    assert!(plan.emit_p1_pinned_saturation);
    assert_eq!(plan.tier_a_count, 5);

    // Every single pinned symbol MUST remain in TIER_A_FULL_L5 (0 demotions!).
    for (id, expected_reason) in pinned_specs {
        let member = plan
            .members
            .iter()
            .find(|m| m.canonical_id == id)
            .expect("pinned member present");
        assert_eq!(member.tier, UniverseTier::TierAFullL5);
        assert_eq!(member.pin_reason, expected_reason);
    }
}
