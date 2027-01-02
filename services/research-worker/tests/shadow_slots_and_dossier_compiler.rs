#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f4-t4`: Verify `PAPER_SHADOW <= 10` slot tournament (`5`-day grace, `0.05` hysteresis,
//! `> 1.50x` DD `SHADOW_FAILED`) and Stage 7 `OPEN` approval gates dossier compiler (`auto_approve_eligible = false`).

use tf_research_worker::autofactory::config::AutoFactoryConfig;
use tf_research_worker::autofactory::shadow_slots::{
    SHADOW_GRACE_DAYS, ShadowAdmissionOutcome, ShadowSlot, ShadowSlotCandidate, ShadowSlotStatus,
    admit_or_evict_shadow_slot,
};
use tf_research_worker::autofactory::stage_dossier::{
    ShadowGraduationMetrics, compile_stage7_dossier_handoff,
};
use uuid::Uuid;

fn make_cand(id: u8, score_level: f64) -> ShadowSlotCandidate {
    ShadowSlotCandidate {
        trial_id: Uuid::from_bytes([id; 16]),
        strategy_id: format!("strat-{id}"),
        norm_dsr: score_level,
        diversification_weight: score_level,
        shadow_parity_score: score_level,
        capacity_fit: score_level,
        backtest_max_dd_bps: 500,
    }
}

#[test]
fn shadow_slots_grace_hysteresis_dd_failure_and_stage7_dossier() {
    let mut slots: Vec<ShadowSlot> = Vec::new();

    // Fill 10 active slots with priority 0.70, age = 2 days (< 5-day grace)
    for i in 1..=10_u8 {
        let out = admit_or_evict_shadow_slot(&mut slots, make_cand(i, 0.70), 10);
        assert_eq!(out, ShadowAdmissionOutcome::AdmittedFreeSlot);
    }
    for s in &mut slots {
        s.age_trading_days = SHADOW_GRACE_DAYS - 1;
    }

    // 11th challenger with priority 0.95 is rejected while all 10 incumbents are within 5-day grace
    assert_eq!(
        admit_or_evict_shadow_slot(&mut slots, make_cand(11, 0.95), 10),
        ShadowAdmissionOutcome::RejectedFull
    );

    // Advance slot 0 past 5-day grace; challenger with +0.03 margin (< 0.05 hysteresis) still rejected
    slots[0].age_trading_days = SHADOW_GRACE_DAYS;
    assert_eq!(
        admit_or_evict_shadow_slot(&mut slots, make_cand(12, 0.73), 10),
        ShadowAdmissionOutcome::RejectedFull
    );

    // Challenger with +0.10 margin (>= 0.05 hysteresis) evicts slot 0 cleanly
    let evicted = admit_or_evict_shadow_slot(&mut slots, make_cand(13, 0.80), 10);
    assert!(matches!(
        evicted,
        ShadowAdmissionOutcome::AdmittedEvicted {
            evicted_status: ShadowSlotStatus::EvictedLowRank,
            ..
        }
    ));

    // Incumbent breaching > 1.50x backtest DD (751 > 750 bps) immediately transitions to ShadowFailed
    // even inside grace period, freeing a slot for challenger #14
    slots[1].age_trading_days = 1;
    slots[1].shadow_max_dd_bps = 751;
    assert_eq!(
        admit_or_evict_shadow_slot(&mut slots, make_cand(14, 0.65), 10),
        ShadowAdmissionOutcome::AdmittedFreeSlot
    );
    assert_eq!(slots[1].status, ShadowSlotStatus::ShadowFailed);

    // Stage 7 dossier compiler emits OPEN dossier with 4 BLAKE3 hashes & auto_approve_eligible=false
    let cfg = AutoFactoryConfig::default();
    let mut grad = ShadowGraduationMetrics {
        strategy_id: Uuid::from_bytes([0x99; 16]),
        broker_account_id: "DHAN-FNO-01".to_string(),
        strategy_ir_hash: [0x11; 32],
        ml_model_hash: [0x22; 32],
        position_mgmt_hash: [0x33; 32],
        policy_hash: [0x44; 32],
        shadow_days: 10,
        shadow_trades: 30,
        slippage_drift_pct: 18.0,
        win_rate_drift_pp: 4.0,
        dsr: 0.96,
        pbo: 0.08,
        max_portfolio_corr: 0.55,
        broker_cash_headroom_pct: 25.0,
    };
    let dossier = compile_stage7_dossier_handoff(&cfg, &grad).unwrap();
    assert_eq!(dossier.status, "OPEN");
    assert!(!dossier.auto_approve_eligible);
    assert_eq!(dossier.artifact_hashes_hex.len(), 4);
    assert!(dossier.artifact_hashes_hex.iter().all(|h| h.len() == 64));

    // Dropping cash headroom below 20% blocks graduation
    grad.broker_cash_headroom_pct = 19.5;
    assert!(compile_stage7_dossier_handoff(&cfg, &grad).is_none());
}
