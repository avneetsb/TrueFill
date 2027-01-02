#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::field_reassign_with_default
)]
//! Exhaustive tests for 11-item Promotion Dossier checklist, tighten-vs-loosen rules config,
//! and retirement reason validation.

use tf_core::{BrokerId, Paise};
use tf_governance::cert::ArtifactHashes;
use tf_governance::decay::{VALID_RETIREMENT_REASON_CODES, is_valid_retirement_reason_code};
use tf_governance::dossier::{
    DossierExtendedMetrics, DossierMetricsInput, PromotionRulesConfig,
    compile_promotion_dossier_full,
};
use tf_governance::lifecycle::DeploymentStage;
use uuid::Uuid;

fn base_hashes() -> ArtifactHashes {
    ArtifactHashes {
        strategy_ir_hash: [0x11; 32],
        ml_model_hash: [0x22; 32],
        position_mgmt_hash: [0x33; 32],
        kernel_version_hash: [0x44; 32],
    }
}

fn base_metrics() -> DossierMetricsInput {
    DossierMetricsInput {
        oos_sharpe_bps: 21_500,
        completed_trades: 44,
        max_drawdown_bps: 420,
        overfit_audit_passed: true,
        readiness_green: true,
    }
}

#[test]
fn all_11_dossier_checks_fail_individually_and_pass_when_clean() {
    let rules = PromotionRulesConfig::default();
    let baseline = compile_promotion_dossier_full(
        Uuid::now_v7(),
        Uuid::now_v7(),
        BrokerId::Dhan,
        "DHAN-FNO-01",
        DeploymentStage::PendingGate,
        DeploymentStage::MicroLive,
        base_hashes(),
        Paise(50_000_000),
        2,
        &base_metrics(),
        &DossierExtendedMetrics::default(),
        &rules,
    );
    assert_eq!(baseline.checks.len(), 11);
    assert!(baseline.machine_checks_passed);

    // 1. Practice duration
    let mut e1 = DossierExtendedMetrics::default();
    e1.practice_days = 9;
    let d1 = compile_promotion_dossier_full(
        Uuid::now_v7(),
        Uuid::now_v7(),
        BrokerId::Dhan,
        "DHAN-FNO-01",
        DeploymentStage::PendingGate,
        DeploymentStage::MicroLive,
        base_hashes(),
        Paise(50_000_000),
        2,
        &base_metrics(),
        &e1,
        &rules,
    );
    assert!(!d1.machine_checks_passed);
    assert!(!d1.checks[0].passed);

    // 2. Min trades
    let mut m2 = base_metrics();
    m2.completed_trades = 29;
    let d2 = compile_promotion_dossier_full(
        Uuid::now_v7(),
        Uuid::now_v7(),
        BrokerId::Dhan,
        "DHAN-FNO-01",
        DeploymentStage::PendingGate,
        DeploymentStage::MicroLive,
        base_hashes(),
        Paise(50_000_000),
        2,
        &m2,
        &DossierExtendedMetrics::default(),
        &rules,
    );
    assert!(!d2.machine_checks_passed);
    assert!(!d2.checks[1].passed);

    // 3. Slippage drift
    let mut e3 = DossierExtendedMetrics::default();
    e3.slippage_drift_bps = 2_600;
    let d3 = compile_promotion_dossier_full(
        Uuid::now_v7(),
        Uuid::now_v7(),
        BrokerId::Dhan,
        "DHAN-FNO-01",
        DeploymentStage::PendingGate,
        DeploymentStage::MicroLive,
        base_hashes(),
        Paise(50_000_000),
        2,
        &base_metrics(),
        &e3,
        &rules,
    );
    assert!(!d3.checks[2].passed);

    // 4. Net profit / win-rate drift
    let mut e4 = DossierExtendedMetrics::default();
    e4.net_profit_after_costs_paise = -100;
    let d4 = compile_promotion_dossier_full(
        Uuid::now_v7(),
        Uuid::now_v7(),
        BrokerId::Dhan,
        "DHAN-FNO-01",
        DeploymentStage::PendingGate,
        DeploymentStage::MicroLive,
        base_hashes(),
        Paise(50_000_000),
        2,
        &base_metrics(),
        &e4,
        &rules,
    );
    assert!(!d4.checks[3].passed);

    // 5. Portfolio correlation
    let mut e5 = DossierExtendedMetrics::default();
    e5.portfolio_corr_bps = 6_600;
    let d5 = compile_promotion_dossier_full(
        Uuid::now_v7(),
        Uuid::now_v7(),
        BrokerId::Dhan,
        "DHAN-FNO-01",
        DeploymentStage::PendingGate,
        DeploymentStage::MicroLive,
        base_hashes(),
        Paise(50_000_000),
        2,
        &base_metrics(),
        &e5,
        &rules,
    );
    assert!(!d5.checks[4].passed);

    // 6. DSR/PBO overfit
    let mut e6 = DossierExtendedMetrics::default();
    e6.dsr_bps = 9_400;
    let d6 = compile_promotion_dossier_full(
        Uuid::now_v7(),
        Uuid::now_v7(),
        BrokerId::Dhan,
        "DHAN-FNO-01",
        DeploymentStage::PendingGate,
        DeploymentStage::MicroLive,
        base_hashes(),
        Paise(50_000_000),
        2,
        &base_metrics(),
        &e6,
        &rules,
    );
    assert!(!d6.checks[5].passed);

    // 7. Tail stress & drawdown
    let mut e7 = DossierExtendedMetrics::default();
    e7.tail_stress_passed = false;
    let d7 = compile_promotion_dossier_full(
        Uuid::now_v7(),
        Uuid::now_v7(),
        BrokerId::Dhan,
        "DHAN-FNO-01",
        DeploymentStage::PendingGate,
        DeploymentStage::MicroLive,
        base_hashes(),
        Paise(50_000_000),
        2,
        &base_metrics(),
        &e7,
        &rules,
    );
    assert!(!d7.checks[6].passed);

    // 8. Cash headroom
    let mut e8 = DossierExtendedMetrics::default();
    e8.broker_cash_headroom_bps = 1_900;
    let d8 = compile_promotion_dossier_full(
        Uuid::now_v7(),
        Uuid::now_v7(),
        BrokerId::Dhan,
        "DHAN-FNO-01",
        DeploymentStage::PendingGate,
        DeploymentStage::MicroLive,
        base_hashes(),
        Paise(50_000_000),
        2,
        &base_metrics(),
        &e8,
        &rules,
    );
    assert!(!d8.checks[7].passed);

    // 9. MIS / Zero-CAS / OTR
    let mut e9 = DossierExtendedMetrics::default();
    e9.mis_zero_cas_eligible = false;
    let d9 = compile_promotion_dossier_full(
        Uuid::now_v7(),
        Uuid::now_v7(),
        BrokerId::Dhan,
        "DHAN-FNO-01",
        DeploymentStage::PendingGate,
        DeploymentStage::MicroLive,
        base_hashes(),
        Paise(50_000_000),
        2,
        &base_metrics(),
        &e9,
        &rules,
    );
    assert!(!d9.checks[8].passed);

    // 10. Artifact hash & causal integrity
    let mut h10 = base_hashes();
    h10.strategy_ir_hash = [0_u8; 32];
    let d10 = compile_promotion_dossier_full(
        Uuid::now_v7(),
        Uuid::now_v7(),
        BrokerId::Dhan,
        "DHAN-FNO-01",
        DeploymentStage::PendingGate,
        DeploymentStage::MicroLive,
        h10,
        Paise(50_000_000),
        2,
        &base_metrics(),
        &DossierExtendedMetrics::default(),
        &rules,
    );
    assert!(!d10.checks[9].passed);

    // 11. Ops readiness & 20/20 safety drills
    let mut e11 = DossierExtendedMetrics::default();
    e11.chaos_drills_passed = 19;
    let d11 = compile_promotion_dossier_full(
        Uuid::now_v7(),
        Uuid::now_v7(),
        BrokerId::Dhan,
        "DHAN-FNO-01",
        DeploymentStage::PendingGate,
        DeploymentStage::MicroLive,
        base_hashes(),
        Paise(50_000_000),
        2,
        &base_metrics(),
        &e11,
        &rules,
    );
    assert!(!d11.checks[10].passed);
}

#[test]
fn promotion_rules_tighten_vs_loosen_and_retirement_reasons() {
    let base = PromotionRulesConfig::default();
    assert!(base.validate().is_ok());

    let tighter = PromotionRulesConfig {
        min_practice_days: 20,
        min_completed_trades: 60,
        max_drawdown_bps: 600,
        ..base
    };
    assert!(tighter.validate().is_ok());
    assert!(!tighter.loosens_compared_to(&base));

    let looser_days = PromotionRulesConfig {
        min_practice_days: 5,
        ..base
    };
    assert!(looser_days.loosens_compared_to(&base));

    let looser_cooldown = PromotionRulesConfig {
        retirement_cooldown_days: 30,
        ..base
    };
    assert!(looser_cooldown.loosens_compared_to(&base));

    let invalid = PromotionRulesConfig {
        min_practice_days: 2,
        ..base
    };
    assert!(invalid.validate().is_err());

    for code in VALID_RETIREMENT_REASON_CODES {
        assert!(is_valid_retirement_reason_code(code));
    }
    assert!(!is_valid_retirement_reason_code("ARBITRARY_REASON"));
}
