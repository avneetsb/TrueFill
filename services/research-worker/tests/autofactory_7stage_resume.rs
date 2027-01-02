#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f4-t2`: Verify alpha loop 7-stage resumable FSM kill-and-resume with `0` lost search registry lineage
//! and `tf:autonomy_enabled = "0"` immediate pause across Stages 1–5.

use std::collections::BTreeMap;
use std::sync::Arc;

use app_cache::{CacheStore, InMemoryCache};
use app_events::RecordingPublisher;
use tf_lakehouse::host_probe::HostHardwareSnapshot;
use tf_ml::drift::AblationInput;
use tf_regime::affinity::build_underserved_report;
use tf_research_worker::autofactory::budget::BudgetTracker;
use tf_research_worker::autofactory::config::AutoFactoryConfig;
use tf_research_worker::autofactory::shadow_slots::ShadowSlotCandidate;
use tf_research_worker::autofactory::stage_dossier::ShadowGraduationMetrics;
use tf_research_worker::autofactory::{
    AutoFactoryCheckpoint, CACHE_KEY_AUTONOMY_ENABLED, CampaignState, StartupPreconditions,
    SyntheticStageCandidate, run_autofactory_cycle,
};
use uuid::Uuid;

fn ac_host() -> HostHardwareSnapshot {
    HostHardwareSnapshot {
        os: "macos".to_string(),
        arch: "aarch64".to_string(),
        total_ram_gb: 64,
        total_disk_gb: 1_000,
        free_disk_gb: 500,
        cpu_cores: 16,
        has_metal: true,
        on_battery: false,
        is_fanless: false,
    }
}

fn sample_preconditions(hm: (u8, u8)) -> StartupPreconditions {
    StartupPreconditions {
        lakehouse_data_sla_pct: 99.6,
        registry_trigger_active: true,
        db_role_is_autofactory: true,
        screener_universe_count: 18,
        host_hw: ac_host(),
        current_ist_hm: hm,
    }
}

fn winning_candidate(seed: u8) -> SyntheticStageCandidate {
    let strat_id = Uuid::from_bytes([seed; 16]);
    SyntheticStageCandidate {
        trial_id: Uuid::from_bytes([seed.wrapping_add(10); 16]),
        strategy_id: strat_id.to_string(),
        strategy_ir_hash: [seed; 32],
        position_mgmt_hash: [seed.wrapping_add(1); 32],
        passed_discovery_gauntlet: true,
        ablation: AblationInput {
            raw_oos_sharpe: 1.40,
            enhanced_oos_sharpe: 1.65,
            raw_max_dd_bps: 700,
            enhanced_max_dd_bps: 610,
            raw_trade_count: 100,
            enhanced_trade_count: 80,
            min_sharpe_lift: 0.10,
        },
        shadow_candidate: ShadowSlotCandidate {
            trial_id: Uuid::from_bytes([seed.wrapping_add(10); 16]),
            strategy_id: strat_id.to_string(),
            norm_dsr: 0.96,
            diversification_weight: 0.85,
            shadow_parity_score: 0.92,
            capacity_fit: 0.90,
            backtest_max_dd_bps: 650,
        },
        graduation: Some(ShadowGraduationMetrics {
            strategy_id: strat_id,
            broker_account_id: "DHAN-FNO-01".to_string(),
            strategy_ir_hash: [seed; 32],
            ml_model_hash: [seed.wrapping_add(2); 32],
            position_mgmt_hash: [seed.wrapping_add(1); 32],
            policy_hash: [seed.wrapping_add(3); 32],
            shadow_days: 12,
            shadow_trades: 36,
            slippage_drift_pct: 12.0,
            win_rate_drift_pp: 3.5,
            dsr: 0.97,
            pbo: 0.06,
            max_portfolio_corr: 0.42,
            broker_cash_headroom_pct: 35.0,
        }),
    }
}

#[tokio::test]
async fn autofactory_7stage_resume_and_autonomy_pause_preserve_lineage() {
    let cfg = AutoFactoryConfig::default(); // autonomy_enabled defaults to false
    assert!(!cfg.autonomy_enabled);

    let cache: Arc<dyn CacheStore> = Arc::new(InMemoryCache::default());
    let events = Arc::new(RecordingPublisher::default());
    let mut freqs = BTreeMap::new();
    freqs.insert("TRENDING_LOW_VOL".to_string(), 0.40);
    freqs.insert("RANGE_HIGH_VOL".to_string(), 0.25);
    let report = build_underserved_report(&freqs, &[], 2);

    let mut cp = AutoFactoryCheckpoint {
        campaign_id: Uuid::from_bytes([0x01; 16]),
        current_stage: 1,
        state: CampaignState::Idle,
        objectives: Vec::new(),
        trials_evaluated: 0,
        gauntlet_passed: 0,
        ablation_passed: 0,
        dossiers_opened: 0,
        shadow_slots: Vec::new(),
        budget: BudgetTracker::default(),
    };

    // 1. With autonomy_enabled = "0", Stage 2..7 pauses immediately before evaluating trials
    cache
        .set_raw(CACHE_KEY_AUTONOMY_ENABLED, "0", 3_600)
        .await
        .unwrap();
    let paused = run_autofactory_cycle(
        &cfg,
        &sample_preconditions((22, 30)),
        &report,
        &[],
        &[winning_candidate(1), winning_candidate(2)],
        &mut cp,
        Arc::clone(&cache),
        events.clone(),
    )
    .await
    .unwrap();
    assert_eq!(paused.state, CampaignState::PausedOperator);
    assert_eq!(paused.trials_evaluated, 0);
    assert_eq!(cp.current_stage, 2);

    // 2. Enable autonomy ("1"), run 1st half (simulating mid-campaign crash), serialize/deserialize
    //    checkpoint JSON, then resume 2nd half with 0 lost lineage
    cache
        .set_raw(CACHE_KEY_AUTONOMY_ENABLED, "1", 3_600)
        .await
        .unwrap();
    let first = run_autofactory_cycle(
        &cfg,
        &sample_preconditions((22, 45)),
        &report,
        &[],
        &[winning_candidate(1)],
        &mut cp,
        Arc::clone(&cache),
        events.clone(),
    )
    .await
    .unwrap();
    assert_eq!(first.trials_evaluated, 1);
    assert_eq!(first.dossiers_opened, 1);

    let serialized = serde_json::to_string(&cp).unwrap();
    let mut restored: AutoFactoryCheckpoint = serde_json::from_str(&serialized).unwrap();
    restored.state = CampaignState::RunningCampaign;
    let second = run_autofactory_cycle(
        &cfg,
        &sample_preconditions((23, 15)),
        &report,
        &[],
        &[winning_candidate(2)],
        &mut restored,
        Arc::clone(&cache),
        events.clone(),
    )
    .await
    .unwrap();
    assert_eq!(second.state, CampaignState::Completed);
    assert_eq!(second.trials_evaluated, 2);
    assert_eq!(second.dossiers_opened, 2);
    assert!(second.dossiers[0].status == "OPEN" && !second.dossiers[0].auto_approve_eligible);
}
