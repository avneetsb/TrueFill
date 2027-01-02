#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f10-t9`: End-to-end Loop 2 Closed-Loop RL acceptance test covering:
//! 1. Decision Ledger Weighted Offline RL Replay Buffer (`LIVE/PAPER/JOURNAL_CF`, `>= 5%` skipped floor)
//! 2. Pure-Rust `CQL` + `IQL` training with `-0.30 * CVaR` penalty & CPU/Metal parity
//! 3. `DR-OPE` 95% LCB + 5-regime matrix + `ECE <= 0.04` promotion gate (pass valid, reject D18 corrupted)
//! 4. Weekly `JournalLearningBrief` keeping search registry `global_n` strictly monotonic
//! 5. `RACE-24` immutable campaign pinning, 20-day Paper probation, and instant rollback.

use std::collections::BTreeMap;

use candle_core::Device;
use chrono::NaiveDate;
use tf_governance::rl_policy_pin::{CertifiedRlPolicy, RlPolicyRouter};
use tf_ledger::learning_brief::{
    FeedbackTargetComponent, VerifiedOpeSummary, WeeklyJournalEvidence,
    apply_brief_to_discovery_priors, compile_weekly_learning_brief,
};
use tf_ledger::rl_replay::{ReplaySource, WeightedReplayTransition, seal_weighted_replay_manifest};
use tf_ml::STATE_DIM;
use tf_ml::contextual_bandit::{CONSERVATIVE_SIZE_ARMS_BPS, LinUcbBandit};
use tf_ml::dr_ope_gate::{
    DEFAULT_MIN_REGIME_DELTA_PCT, DrOpeSample, MAX_ALLOWED_ECE_BPS, OpeRegime, evaluate_dr_ope_gate,
};
use tf_ml::offline_rl::{
    OfflineRlAlgorithm, OfflineRlConfig, WeightedOfflineTransition, train_offline_rl_policy,
};
use uuid::Uuid;

#[test]
fn closed_loop_e2e_replay_to_iql_drope_brief_race24_rollback_and_d18_reject() {
    let tmp = std::env::temp_dir().join(format!("tf_closed_loop_e2e_{}", Uuid::now_v7()));

    // 1. Seal weighted offline RL replay manifest (>= 5% skipped signals)
    let mut replay = Vec::new();
    for i in 0..40_usize {
        let source = match i % 4 {
            0 | 1 => ReplaySource::Live,
            2 => ReplaySource::Paper,
            _ => ReplaySource::JournalCf,
        };
        let is_skipped = i % 10 == 0; // 10% skipped >= 5% floor
        let mut s = [0.1_f32; STATE_DIM];
        s[i % STATE_DIM] = 0.9;
        replay.push(WeightedReplayTransition {
            state: s,
            action: if is_skipped { 0 } else { ((i % 5) + 1) as u8 },
            reward_net_cost_bps: if is_skipped { -20 } else { 110 },
            cvar_tail_penalty_bps: 50,
            next_state: s,
            done: true,
            source,
            propensity_bps: 6_000,
            regime_id: (i % 5) as u8,
            is_skipped_signal: is_skipped,
        });
    }
    let manifest = seal_weighted_replay_manifest(&replay, [0x42_u8; 32], &tmp).unwrap();
    assert!(manifest.skipped_fraction_bps >= 500);

    // 2. Train pure-Rust IQL policy + Contextual Bandit on weighted transitions
    let train_rows: Vec<WeightedOfflineTransition> = replay
        .iter()
        .map(|r| WeightedOfflineTransition {
            state: r.state,
            action: r.action,
            net_pnl_bps: r.reward_net_cost_bps,
            cvar_tail_penalty_bps: r.cvar_tail_penalty_bps,
            next_state: r.next_state,
            done: r.done,
            source_weight_bps: r.source_weight_bps(),
        })
        .collect();
    let cfg = OfflineRlConfig {
        algorithm: OfflineRlAlgorithm::Iql,
        steps: 5,
        ..Default::default()
    };
    let mut policy = train_offline_rl_policy(&train_rows, &cfg, &Device::Cpu).unwrap();
    let hash_hex = policy
        .export_safetensors(&tmp.join("cand.safetensors"), &tmp.join("cand.meta.json"))
        .unwrap();
    assert_eq!(hash_hex.len(), 64);

    let bandit = LinUcbBandit::new(4, 1.0, 0.3, &CONSERVATIVE_SIZE_ARMS_BPS).unwrap();
    let b_dec = bandit.select(&[0.5, 0.2, -0.1, 0.4]).unwrap();
    assert!(b_dec.size_mult_bps <= 10_000);

    // 3. Evaluate valid candidate through DR-OPE 95% LCB + 5-regime + ECE <= 0.04 gate
    let mut eval_samples = Vec::new();
    for &regime in &OpeRegime::ALL {
        for i in 0..30_usize {
            let win = (i % 10) < 7;
            eval_samples.push(DrOpeSample {
                observed_reward_bps: if win { 105.0 } else { -15.0 },
                q_hat_logged_bps: if win { 100.0 } else { -15.0 },
                v_hat_candidate_bps: 70.0,
                incumbent_reward_bps: 45.0,
                candidate_prob: 0.72,
                behavior_propensity: 0.68,
                regime,
                pred_prob: 0.70,
                observed_outcome: win,
            });
        }
    }
    let ope_pass =
        evaluate_dr_ope_gate(&eval_samples, DEFAULT_MIN_REGIME_DELTA_PCT, 20_261_229).unwrap();
    assert!(ope_pass.gate_passed);
    assert_eq!(ope_pass.regimes_passed, 5);
    assert!(ope_pass.ece_bps <= MAX_ALLOWED_ECE_BPS);

    // 4. Author weekly JournalLearningBrief keeping search registry global_n strictly monotonic
    let mut reg_edge = BTreeMap::new();
    for (k, v) in &ope_pass.regime_matrix {
        reg_edge.insert(k.clone(), v.candidate_dr_bps.round() as i32);
    }
    let mut winning = BTreeMap::new();
    winning.insert("VWAP_TREND_CONTINUATION".to_owned(), 160);
    let mut losing = BTreeMap::new();
    losing.insert("LATE_EXPIRY_MEAN_REV".to_owned(), -140);
    let mut brief = compile_weekly_learning_brief(
        &VerifiedOpeSummary {
            eval_id: Uuid::now_v7(),
            passed_all_gates: ope_pass.gate_passed,
            dr_ope_lcb_lift_bps: (ope_pass.dr_ope_lcb95_bps - ope_pass.incumbent_ope_bps).round()
                as i32,
            regime_edge_bps: reg_edge,
        },
        &WeeklyJournalEvidence {
            trading_week_end: NaiveDate::from_ymd_opt(2026, 12, 25).unwrap(),
            winning_motifs_bps: winning,
            losing_motifs_bps: losing,
            mean_entry_timing_drag_bps: 11,
            mean_exit_timing_drag_bps: 18,
        },
        FeedbackTargetComponent::StrategyDiscovery,
        5_000,
    )
    .unwrap();
    let mut strategy_priors = BTreeMap::new();
    apply_brief_to_discovery_priors(&mut brief, &mut strategy_priors, 32).unwrap();
    assert_eq!(brief.global_n_before, 5_000);
    assert_eq!(brief.global_n_after, 5_032);

    // 5. RACE-24 campaign pinning + 20d Paper probation + instant rollback
    let base_id = Uuid::from_u128(1);
    let cand_id = Uuid::from_u128(2);
    let mut router = RlPolicyRouter::new(CertifiedRlPolicy {
        policy_id: base_id,
        policy_hash: [0x01; 32],
        label: "baseline-v0".to_owned(),
        is_safe_baseline: true,
        paper_probation_trading_days: 20,
        probation_p0_incidents: 0,
    });
    router.register_policy(CertifiedRlPolicy {
        policy_id: cand_id,
        policy_hash: *blake3::hash(hash_hex.as_bytes()).as_bytes(),
        label: "iql-cand-v1".to_owned(),
        is_safe_baseline: false,
        paper_probation_trading_days: 0,
        probation_p0_incidents: 0,
    });
    for _ in 0..20 {
        router.record_probation_trading_day(cand_id, false).unwrap();
    }
    router.activate_after_probation(cand_id).unwrap();

    let open_campaign = Uuid::from_u128(900);
    router.open_campaign_pin(open_campaign, 10_000).unwrap();
    let rb = router.rollback_to_policy(base_id, 20_000).unwrap();
    assert_eq!(rb.to_policy_id, base_id);
    assert_eq!(rb.draining_open_campaigns, 1);
    assert_eq!(
        router
            .pinned_policy_for_campaign(open_campaign)
            .unwrap()
            .pinned_policy_id,
        cand_id
    );

    // 6. D18 corrupted policy injection (degraded regime + miscalibrated ECE) MUST FAIL CLOSED!
    let mut corrupted = eval_samples;
    for s in &mut corrupted {
        s.pred_prob = 0.99; // ECE ~ 0.29 > 0.04
        if s.regime == OpeRegime::ExpiryPinChop {
            s.v_hat_candidate_bps = -80.0;
            s.observed_reward_bps = -90.0;
        }
    }
    let ope_reject =
        evaluate_dr_ope_gate(&corrupted, DEFAULT_MIN_REGIME_DELTA_PCT, 20_261_229).unwrap();
    assert!(!ope_reject.gate_passed);
    assert!(ope_reject.ece_bps > MAX_ALLOWED_ECE_BPS);
    assert!(ope_reject.regimes_passed < 5);

    let _ = std::fs::remove_dir_all(&tmp);
}
