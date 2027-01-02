#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f4-t6`: Verify simulated-clock `08:40 IST` (`< 08:45 IST`) cooperative preemption
//! transitioning cleanly to `PAUSED_MARKET_HOURS` AND pure-noise random-walk run producing
//! `gauntlet_passed == 0`, `dossiers_opened == 0`, and `AUTOFACTORY_ZERO_WINNERS_REPORT` on `tf.alerts.emit.p3`.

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
use tf_research_worker::autofactory::{
    ALERT_AUTOFACTORY_ZERO_WINNERS, AutoFactoryCheckpoint, CACHE_KEY_AUTONOMY_ENABLED,
    CampaignState, SUBJECT_ALERT_P3, StartupPreconditions, SyntheticStageCandidate,
    is_market_hours_preemption_due, run_autofactory_cycle,
};
use uuid::Uuid;

fn host_ac() -> HostHardwareSnapshot {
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

fn noise_candidate(i: u8) -> SyntheticStageCandidate {
    SyntheticStageCandidate {
        trial_id: Uuid::from_bytes([i; 16]),
        strategy_id: format!("noise-{i}"),
        strategy_ir_hash: [i; 32],
        position_mgmt_hash: [i; 32],
        passed_discovery_gauntlet: false, // Pure random-walk fails 6-stage gauntlet (0 threshold relaxation)
        ablation: AblationInput {
            raw_oos_sharpe: -0.05,
            enhanced_oos_sharpe: -0.02,
            raw_max_dd_bps: 1_200,
            enhanced_max_dd_bps: 1_250,
            raw_trade_count: 40,
            enhanced_trade_count: 35,
            min_sharpe_lift: 0.10,
        },
        shadow_candidate: ShadowSlotCandidate {
            trial_id: Uuid::from_bytes([i; 16]),
            strategy_id: format!("noise-{i}"),
            norm_dsr: 0.10,
            diversification_weight: 0.20,
            shadow_parity_score: 0.10,
            capacity_fit: 0.50,
            backtest_max_dd_bps: 1_200,
        },
        graduation: None,
    }
}

#[tokio::test]
async fn preemption_at_0840_ist_and_pure_noise_zero_winners_verified() {
    assert!(!is_market_hours_preemption_due((8, 39), "08:40"));
    assert!(is_market_hours_preemption_due((8, 40), "08:40"));
    assert!(is_market_hours_preemption_due((9, 15), "08:40"));
    assert!(!is_market_hours_preemption_due((22, 0), "08:40"));

    let cfg = AutoFactoryConfig::default();
    let cache: Arc<dyn CacheStore> = Arc::new(InMemoryCache::default());
    cache
        .set_raw(CACHE_KEY_AUTONOMY_ENABLED, "1", 3_600)
        .await
        .unwrap();
    let events = Arc::new(RecordingPublisher::default());
    let mut freqs = BTreeMap::new();
    freqs.insert("TRENDING_LOW_VOL".to_string(), 0.50);
    let report = build_underserved_report(&freqs, &[], 2);

    // (a) Clock at 08:40 IST preempts cleanly into PAUSED_MARKET_HOURS
    let pre_0840 = StartupPreconditions {
        lakehouse_data_sla_pct: 99.8,
        registry_trigger_active: true,
        db_role_is_autofactory: true,
        screener_universe_count: 12,
        host_hw: host_ac(),
        current_ist_hm: (8, 40),
    };
    let mut cp_preempt = AutoFactoryCheckpoint {
        campaign_id: Uuid::from_bytes([0xA1; 16]),
        current_stage: 3,
        state: CampaignState::RunningCampaign,
        objectives: Vec::new(),
        trials_evaluated: 12,
        gauntlet_passed: 0,
        ablation_passed: 0,
        dossiers_opened: 0,
        shadow_slots: Vec::new(),
        budget: BudgetTracker::default(),
    };
    let d_preempt = run_autofactory_cycle(
        &cfg,
        &pre_0840,
        &report,
        &[],
        &[noise_candidate(1)],
        &mut cp_preempt,
        Arc::clone(&cache),
        events.clone(),
    )
    .await
    .unwrap();
    assert_eq!(d_preempt.state, CampaignState::PausedMarketHours);

    // (b) Pure random-walk run at 23:00 IST outputs strictly 0 winners & AUTOFACTORY_ZERO_WINNERS_REPORT
    let pre_night = StartupPreconditions {
        current_ist_hm: (23, 0),
        ..pre_0840
    };
    let mut cp_noise = AutoFactoryCheckpoint {
        campaign_id: Uuid::from_bytes([0xB2; 16]),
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
    let noise_batch: Vec<SyntheticStageCandidate> = (1..=32_u8).map(noise_candidate).collect();
    let d_noise = run_autofactory_cycle(
        &cfg,
        &pre_night,
        &report,
        &[],
        &noise_batch,
        &mut cp_noise,
        Arc::clone(&cache),
        events.clone(),
    )
    .await
    .unwrap();
    assert_eq!(d_noise.state, CampaignState::Completed);
    assert_eq!(d_noise.trials_evaluated, 32);
    assert_eq!(d_noise.gauntlet_passed, 0);
    assert_eq!(d_noise.dossiers_opened, 0);
    assert_eq!(d_noise.alert_code, ALERT_AUTOFACTORY_ZERO_WINNERS);

    let published = events.events.lock().await;
    assert!(published.iter().any(|(s, _)| s == SUBJECT_ALERT_P3));
}
