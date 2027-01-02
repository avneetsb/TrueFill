//! Autonomous Alpha Loop (`AutoFactory`) 7-stage resumable FSM (`tf-p4-f4-t2..t6`).
//!
//! Strictly obeys TrueFill's asymmetric governance doctrine (*human gas pedal, automatic brake*):
//! stops at opening an `OPEN` Promotion Dossier (`auto_approve_eligible = false`), never places
//! live orders, and never touches live broker secrets or Ed25519 signing keys (`ARCH-04`).

use std::sync::Arc;

use app_cache::CacheStore;
use app_events::{EventPublisher, publish_event};
use serde::{Deserialize, Serialize};
use tf_lakehouse::host_probe::{HostHardwareSnapshot, compute_host_budget};
use tf_ml::drift::{AblationInput, evaluate_ablation_gate};
use tf_oms::broker_lock::MAX_CANDIDATE_IDEAS_PER_BROKER;
use tf_regime::affinity::UnderservedRegimeReport;
use uuid::Uuid;

/// Nightly trial/GPU/LLM budget guard (`tf-p4-f4-t3`).
pub mod budget;
/// Bounded `autofactory_config` singleton schema & validation (`tf-p4-f4-t2`).
pub mod config;
/// Stage 1 underserved-regime `gap_score` objective selector (`tf-p4-f4-t3`).
pub mod gap_scorer;
/// `PAPER_SHADOW <= 10` slot tournament with 5-day grace & `0.05` hysteresis (`tf-p4-f4-t4`).
pub mod shadow_slots;
/// Stage 7 Approval Gates `PromotionDossierHandoff` compiler (`tf-p4-f4-t4`).
pub mod stage_dossier;

use budget::{BudgetTracker, BudgetVerdict};
use config::{AutoFactoryConfig, AutoFactoryError};
use gap_scorer::{DecaySignalBoost, SelectedObjective, select_nightly_objectives};
use shadow_slots::{ShadowSlot, ShadowSlotCandidate, admit_or_evict_shadow_slot};
use stage_dossier::{
    PromotionDossierHandoff, ShadowGraduationMetrics, compile_stage7_dossier_handoff,
};

/// Valkey key polled at every micro-batch boundary (`<= 5 s` pause independent of Kill Switch).
pub const CACHE_KEY_AUTONOMY_ENABLED: &str = "tf:autonomy_enabled";
/// NATS subject carrying alpha loop funnel progress events.
pub const SUBJECT_AUTOFACTORY_EVENTS: &str = "tf.autofactory.events";
/// NATS subject for Alerting `P3` nightly digests & `AUTOFACTORY_ZERO_WINNERS_REPORT`.
pub const SUBJECT_ALERT_P3: &str = "tf.alerts.emit.p3";
/// NATS subject for Alerting `P1` `GOVERNANCE_PROMOTION_DOSSIER_READY`.
pub const SUBJECT_ALERT_P1: &str = "tf.alerts.emit.p1";
/// Alert code emitted when pure noise / weak data yields `0` passing winners.
pub const ALERT_AUTOFACTORY_ZERO_WINNERS: &str = "AUTOFACTORY_ZERO_WINNERS_REPORT";
/// Alert code emitted when Stage 7 opens a Promotion Dossier.
pub const ALERT_GOVERNANCE_DOSSIER_READY: &str = "GOVERNANCE_PROMOTION_DOSSIER_READY";

/// Campaign lifecycle state (`m0018` `autofactory_campaigns.state CHECK` parity).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CampaignState {
    /// Awaiting nightly trigger.
    Idle,
    /// Stage 1 diagnosing regime gaps and data pipeline/search registry health.
    Diagnosing,
    /// Actively executing Stages 2–7.
    RunningCampaign,
    /// Preempted cleanly at `08:40 IST` (`< 08:45 IST` hard cutoff).
    PausedMarketHours,
    /// Paused cleanly via `tf:autonomy_enabled = "0"` (`<= 5 s`).
    PausedOperator,
    /// Stopped cleanly on reaching nightly trials / GPU / LLM budget.
    BudgetReached,
    /// Aborted because data pipeline data SLA `< 99.0%`.
    AbortedDataSla,
    /// Completed all 7 stages cleanly.
    Completed,
}

/// Seven-stage resumable FSM cursor persisted in `autofactory_campaigns.checkpoint_cursor_json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutoFactoryCheckpoint {
    /// Campaign UUID.
    pub campaign_id: Uuid,
    /// Current stage `1..=7`.
    pub current_stage: u8,
    /// Current campaign state.
    pub state: CampaignState,
    /// Selected Stage 1 objectives (`<= 3`).
    pub objectives: Vec<SelectedObjective>,
    /// Cumulative trials evaluated in this campaign.
    pub trials_evaluated: u32,
    /// Cumulative candidates surviving 6-stage gauntlet.
    pub gauntlet_passed: u32,
    /// Cumulative candidates passing ML Runtime Stage 5 ablation.
    pub ablation_passed: u32,
    /// Cumulative Stage 7 `OPEN` dossiers emitted.
    pub dossiers_opened: u32,
    /// Active shadow slots snapshot (`<= max_shadow_slots`).
    pub shadow_slots: Vec<ShadowSlot>,
    /// Cumulative spent budget.
    pub budget: BudgetTracker,
}

/// Startup precondition telemetry (..05`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StartupPreconditions {
    /// Lakehouse SLA percentage (`>= 99.0` required).
    pub lakehouse_data_sla_pct: f64,
    /// True iff search registry monotonic anti-reset trigger is armed.
    pub registry_trigger_active: bool,
    /// True iff DB connection runs as `tf_autofactory_role`.
    pub db_role_is_autofactory: bool,
    /// Number of universe underlyings admitted (`<= MAX_CANDIDATE_IDEAS_PER_BROKER` per broker).
    pub screener_universe_count: usize,
    /// Host hardware snapshot driving `host_probe` AC/fanless guards.
    pub host_hw: HostHardwareSnapshot,
    /// Current IST clock formatted as `(hour, minute)` (e.g. `(8, 40)` triggers `PAUSED_MARKET_HOURS`).
    pub current_ist_hm: (u8, u8),
}

/// Candidate outcome evaluated inside Stages 2–6 of an AutoFactory run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SyntheticStageCandidate {
    /// unique trial UUID.
    pub trial_id: Uuid,
    /// Strategy identifier.
    pub strategy_id: String,
    /// 32-byte canonical AST hash.
    pub strategy_ir_hash: [u8; 32],
    /// 32-byte position-mgmt spec hash.
    pub position_mgmt_hash: [u8; 32],
    /// Whether the candidate survived 6-stage gauntlet (false for pure random walk!).
    pub passed_discovery_gauntlet: bool,
    /// Stage 5 ML runtime ablation metrics.
    pub ablation: AblationInput,
    /// Shadow slot admission metrics.
    pub shadow_candidate: ShadowSlotCandidate,
    /// Optional Stage 7 graduation metrics once `shadow_days >= 10 && shadow_trades >= 30`.
    pub graduation: Option<ShadowGraduationMetrics>,
}

/// Nightly digest emitted to `tf.alerts.emit.p3`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutoFactoryNightlyDigest {
    /// Campaign UUID.
    pub campaign_id: Uuid,
    /// Final campaign state.
    pub state: CampaignState,
    /// Alert code (`AUTOFACTORY_NIGHTLY_DIGEST` or `AUTOFACTORY_ZERO_WINNERS_REPORT`).
    pub alert_code: String,
    /// Total trials executed.
    pub trials_evaluated: u32,
    /// Candidates passing gauntlet.
    pub gauntlet_passed: u32,
    /// Candidates passing ML runtime ablation.
    pub ablation_passed: u32,
    /// `OPEN` approval gates dossiers opened for human TOTP review.
    pub dossiers_opened: u32,
    /// Emitted dossiers.
    pub dossiers: Vec<PromotionDossierHandoff>,
}

/// Parse `"HH:MM"` into `(hour, minute)`.
#[must_use]
pub fn parse_hh_mm(raw: &str) -> Option<(u8, u8)> {
    let (h, m) = raw.trim().split_once(':')?;
    let hour: u8 = h.parse().ok()?;
    let min: u8 = m.parse().ok()?;
    (hour < 24 && min < 60).then_some((hour, min))
}

/// Returns `true` when `current_ist_hm` has reached or passed the `08:40 IST` soft-stop cutoff
/// during Indian pre-market/market hours (`08:40..=15:35 IST`).
#[must_use]
pub fn is_market_hours_preemption_due(current_ist_hm: (u8, u8), preempt_ist: &str) -> bool {
    let (cut_h, cut_m) = parse_hh_mm(preempt_ist).unwrap_or((8, 40));
    let cur_mins = u16::from(current_ist_hm.0) * 60 + u16::from(current_ist_hm.1);
    let cut_mins = u16::from(cut_h) * 60 + u16::from(cut_m);
    let market_end_mins = 15 * 60 + 35;
    cur_mins >= cut_mins && cur_mins <= market_end_mins
}

/// Verify..05` startup gates before advancing Stages 1–7.
pub fn check_startup_preconditions(
    pre: &StartupPreconditions,
) -> Result<(), (CampaignState, String)> {
    if pre.lakehouse_data_sla_pct < 99.0 {
        return Err((
            CampaignState::AbortedDataSla,
            format!(
                "failed: Data pipeline data SLA {:.2}% < 99.0%",
                pre.lakehouse_data_sla_pct
            ),
        ));
    }
    if !pre.registry_trigger_active {
        return Err((
            CampaignState::Idle,
            "failed: Search registry monotonic anti-reset trigger inactive".to_string(),
        ));
    }
    if !pre.db_role_is_autofactory {
        return Err((
            CampaignState::Idle,
            "failed: DB session not running as tf_autofactory_role".to_string(),
        ));
    }
    if pre.screener_universe_count == 0
        || pre.screener_universe_count > MAX_CANDIDATE_IDEAS_PER_BROKER * 3
    {
        return Err((
            CampaignState::Idle,
            format!(
                "failed: universe count {} out of bounds",
                pre.screener_universe_count
            ),
        ));
    }
    let hw_budget = compute_host_budget(&pre.host_hw);
    if hw_budget.ac_only_lane3 && pre.host_hw.on_battery {
        return Err((
            CampaignState::PausedOperator,
            "paused: portable host running on battery (ac_only_lane3)".to_string(),
        ));
    }
    Ok(())
}

/// Check Valkey `tf:autonomy_enabled` at micro-batch boundary (`<= 5 s` operator pause).
pub async fn is_autonomy_enabled(cache: &dyn CacheStore, cfg: &AutoFactoryConfig) -> bool {
    match cache.get_raw(CACHE_KEY_AUTONOMY_ENABLED).await {
        Ok(Some(v)) => matches!(v.trim(), "1" | "true" | "TRUE"),
        _ => cfg.autonomy_enabled,
    }
}

/// Execute or resume the 7-stage AutoFactory FSM from `checkpoint` (supporting mid-stage crash
/// recovery with zero lost search registry lineage, `08:40 IST` preemption, `<= 5 s` autonomy pause, and
/// pure-noise `0`-winner reporting).
#[allow(clippy::too_many_arguments)]
pub async fn run_autofactory_cycle(
    cfg: &AutoFactoryConfig,
    pre: &StartupPreconditions,
    report: &UnderservedRegimeReport,
    decay_boosts: &[DecaySignalBoost],
    candidates: &[SyntheticStageCandidate],
    checkpoint: &mut AutoFactoryCheckpoint,
    cache: Arc<dyn CacheStore>,
    events: Arc<dyn EventPublisher>,
) -> Result<AutoFactoryNightlyDigest, AutoFactoryError> {
    cfg.validate()?;
    let mut opened_dossiers = Vec::new();

    if let Err((abort_state, reason)) = check_startup_preconditions(pre) {
        checkpoint.state = abort_state;
        let digest = AutoFactoryNightlyDigest {
            campaign_id: checkpoint.campaign_id,
            state: abort_state,
            alert_code: ALERT_AUTOFACTORY_ZERO_WINNERS.to_string(),
            trials_evaluated: checkpoint.trials_evaluated,
            gauntlet_passed: checkpoint.gauntlet_passed,
            ablation_passed: checkpoint.ablation_passed,
            dossiers_opened: checkpoint.dossiers_opened,
            dossiers: opened_dossiers,
        };
        let _ = publish_event(
            events.as_ref(),
            SUBJECT_AUTOFACTORY_EVENTS,
            checkpoint.campaign_id,
            &serde_json::json!({ "stage": checkpoint.current_stage, "state": abort_state, "reason": reason }),
        )
        .await;
        return Ok(digest);
    }

    // Stage 1: Diagnose underserved regimes
    if checkpoint.current_stage <= 1 {
        checkpoint.current_stage = 1;
        checkpoint.state = CampaignState::Diagnosing;
        checkpoint.objectives =
            select_nightly_objectives(report, decay_boosts, cfg.max_objectives_per_night);
        checkpoint.current_stage = 2;
        checkpoint.state = CampaignState::RunningCampaign;
    }

    // Stages 2..=7 with micro-batch autonomy pause, 08:40 IST preemption, and budget guards
    for cand in candidates {
        if !is_autonomy_enabled(cache.as_ref(), cfg).await {
            checkpoint.state = CampaignState::PausedOperator;
            break;
        }
        if is_market_hours_preemption_due(pre.current_ist_hm, &cfg.preempt_before_open_ist) {
            checkpoint.state = CampaignState::PausedMarketHours;
            break;
        }
        match checkpoint.budget.record_trial(cfg, 0.005, 0.0) {
            BudgetVerdict::Allowed => {}
            BudgetVerdict::Reached(_) => {
                checkpoint.state = CampaignState::BudgetReached;
                break;
            }
        }

        // Stage 2 & 3: discovery + evaluation
        checkpoint.current_stage = 3;
        checkpoint.trials_evaluated = checkpoint.trials_evaluated.saturating_add(1);

        // Stage 4: 6-stage anti-overfitting gauntlet
        checkpoint.current_stage = 4;
        if !cand.passed_discovery_gauntlet {
            continue;
        }
        checkpoint.gauntlet_passed = checkpoint.gauntlet_passed.saturating_add(1);

        // Stage 5: ML Runtime OOS Sharpe ablation gate (>= +0.10, DD <= raw, trades >= 50%)
        checkpoint.current_stage = 5;
        let ablation_verdict = evaluate_ablation_gate(cand.ablation);
        if !ablation_verdict.keep_ml_overlay {
            // Keep base strategy discovery without ML bloat; do not inflate ablation_passed counter
            continue;
        }
        checkpoint.ablation_passed = checkpoint.ablation_passed.saturating_add(1);

        // Stage 6: PAPER_SHADOW <= max_shadow_slots tournament
        checkpoint.current_stage = 6;
        let _ = admit_or_evict_shadow_slot(
            &mut checkpoint.shadow_slots,
            cand.shadow_candidate.clone(),
            usize::from(cfg.max_shadow_slots),
        );

        // Stage 7: Compile OPEN Promotion Dossier (strictly human TOTP gated!)
        checkpoint.current_stage = 7;
        if let Some(grad) = &cand.graduation
            && let Some(handoff) = compile_stage7_dossier_handoff(cfg, grad)
        {
            checkpoint.dossiers_opened = checkpoint.dossiers_opened.saturating_add(1);
            let _ = publish_event(
                events.as_ref(),
                SUBJECT_ALERT_P1,
                handoff.dossier_id,
                &serde_json::json!({
                    "alert_code": ALERT_GOVERNANCE_DOSSIER_READY,
                    "dossier": handoff,
                }),
            )
            .await;
            opened_dossiers.push(handoff);
        }
    }

    if checkpoint.state == CampaignState::RunningCampaign {
        checkpoint.state = CampaignState::Completed;
    }

    let alert_code = if checkpoint.gauntlet_passed == 0 && checkpoint.dossiers_opened == 0 {
        ALERT_AUTOFACTORY_ZERO_WINNERS.to_string()
    } else {
        "AUTOFACTORY_NIGHTLY_DIGEST".to_string()
    };

    let digest = AutoFactoryNightlyDigest {
        campaign_id: checkpoint.campaign_id,
        state: checkpoint.state,
        alert_code: alert_code.clone(),
        trials_evaluated: checkpoint.trials_evaluated,
        gauntlet_passed: checkpoint.gauntlet_passed,
        ablation_passed: checkpoint.ablation_passed,
        dossiers_opened: checkpoint.dossiers_opened,
        dossiers: opened_dossiers,
    };

    let _ = publish_event(
        events.as_ref(),
        SUBJECT_ALERT_P3,
        checkpoint.campaign_id,
        &digest,
    )
    .await;

    Ok(digest)
}
