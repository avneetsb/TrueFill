//! Non-blocking ML runtime automatic fallback to base strategy discovery rules (`tf-p4-f2-t3`):
//! - Updates Valkey key `tf:ml:health:{strategy_id}` (`HEALTHY`, `WARN_PSI`, `FALLBACK_DEGRADED`)
//! - On `PSI >= 0.25`, `Brier_delta >= +0.05`, or `> 5_000 µs` inference timeout: reverts within `1`
//!   evaluation cycle to clean base strategy discovery (`size_final = min(1.0, rms_policy_max_mult)`), publishes
//!   `tf.ml.drift.alert` + `tf.alerts.emit.p1`, and latches until operator TOTP clear-fallback
//! - On artifact hash tamper: immediately latches fallback and publishes `tf.alerts.emit.p0`.

use std::sync::Arc;

use app_cache::CacheStore;
use app_core::AppResult;
use app_events::{EventPublisher, publish_event};
use serde::{Deserialize, Serialize};
use tf_ml::calibration::MlDecision;
use tf_ml::clamp::{
    BaseSignalEnvelope, ClampedMlDecision, ML_INFERENCE_TIMEOUT_US, apply_safety_clamp,
    base_discovery_fallback,
};
use tf_ml::drift::{DriftMonitor, DriftSnapshot, ModelHealthState};
use uuid::Uuid;

/// NATS subject carrying ML drift/fallback telemetry.
pub const SUBJECT_ML_DRIFT_ALERT: &str = "tf.ml.drift.alert";
/// `P1` alert subject emitted on drift/timeout auto-fallback.
pub const SUBJECT_ALERT_P1: &str = "tf.alerts.emit.p1";
/// `P0` alert subject emitted on model artifact hash tamper.
pub const SUBJECT_ALERT_P0: &str = "tf.alerts.emit.p0";

/// Build canonical Valkey health key `tf:ml:health:{strategy_id}`.
#[must_use]
pub fn health_cache_key(strategy_id: Uuid) -> String {
    format!("tf:ml:health:{strategy_id}")
}

/// Structured alert payload published onto `tf.ml.drift.alert` and `tf.alerts.emit.p1`/`p0`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MlDriftAlertPayload {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Hex-encoded 32-byte `ml_model_hash`.
    pub ml_model_hash_hex: String,
    /// Alert code (`ML_DRIFT_FALLBACK`, `ML_TIMEOUT_FALLBACK`, `ML_HASH_TAMPER`).
    pub code: String,
    /// Current health state (`HEALTHY`, `WARN_PSI`, `FALLBACK_DEGRADED`).
    pub health_state: ModelHealthState,
    /// Measured PSI.
    pub psi: f64,
    /// Measured rolling Brier delta.
    pub brier_delta: f64,
}

/// Outcome returned by [`ShadowInferenceCoordinator::evaluate_signal`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShadowEvalOutcome {
    /// Final clamped decision delivered to kernel (or clean base strategy discovery fallback).
    pub decision: ClampedMlDecision,
    /// Drift snapshot after incorporating this evaluation.
    pub drift: DriftSnapshot,
    /// True when a new fallback transition occurred and emitted alerts.
    pub fallback_triggered: bool,
}

/// Stateful per-strategy ML runtime shadow coordinator handling drift, timeouts, and hash tamper alerts.
pub struct ShadowInferenceCoordinator {
    strategy_id: Uuid,
    ml_model_hash_hex: String,
    monitor: DriftMonitor,
    cache: Arc<dyn CacheStore>,
    events: Arc<dyn EventPublisher>,
    alerted_fallback: bool,
}

impl ShadowInferenceCoordinator {
    /// Construct a new coordinator wired to Valkey `CacheStore` and NATS `EventPublisher`.
    #[must_use]
    pub fn new(
        strategy_id: Uuid,
        ml_model_hash_hex: impl Into<String>,
        monitor: DriftMonitor,
        cache: Arc<dyn CacheStore>,
        events: Arc<dyn EventPublisher>,
    ) -> Self {
        Self {
            strategy_id,
            ml_model_hash_hex: ml_model_hash_hex.into(),
            monitor,
            cache,
            events,
            alerted_fallback: false,
        }
    }

    /// Report a hash tamper: latches fallback, writes Valkey health state,
    /// and emits a `P0` alert on `tf.alerts.emit.p0` + `tf.ml.drift.alert`.
    pub async fn report_hash_tamper(&mut self) -> AppResult<DriftSnapshot> {
        self.monitor.latch_fallback();
        let snap = self.monitor.evaluate();
        self.persist_health(&snap).await;
        let payload = MlDriftAlertPayload {
            strategy_id: self.strategy_id,
            ml_model_hash_hex: self.ml_model_hash_hex.clone(),
            code: "ML_HASH_TAMPER".to_string(),
            health_state: snap.health_state,
            psi: snap.psi,
            brier_delta: snap.brier_delta,
        };
        let _ = publish_event(
            self.events.as_ref(),
            SUBJECT_ML_DRIFT_ALERT,
            self.strategy_id,
            &payload,
        )
        .await;
        let _ = publish_event(
            self.events.as_ref(),
            SUBJECT_ALERT_P0,
            self.strategy_id,
            &payload,
        )
        .await;
        self.alerted_fallback = true;
        Ok(snap)
    }

    /// Evaluate one signal with automatic `1`-cycle fallback on drift (`PSI >= 0.25` /
    /// `Brier >= +0.05`) or inference timeout (`> 5_000 µs`).
    pub async fn evaluate_signal(
        &mut self,
        base: BaseSignalEnvelope,
        ml_candidate: Option<&MlDecision>,
        elapsed_us: u64,
        rms_policy_max_mult: f64,
    ) -> AppResult<ShadowEvalOutcome> {
        let mut reason_code = "ML_DRIFT_FALLBACK";
        if elapsed_us > ML_INFERENCE_TIMEOUT_US || ml_candidate.is_none() {
            self.monitor.latch_fallback();
            reason_code = "ML_TIMEOUT_FALLBACK";
        } else if let Some(ml) = ml_candidate {
            self.monitor.record_signal_prob(ml.calibrated_prob);
        }

        let snap = self.monitor.evaluate();
        self.persist_health(&snap).await;

        let mut fallback_triggered = false;
        let decision = match snap.health_state {
            ModelHealthState::FallbackDegraded => {
                if !self.alerted_fallback {
                    let payload = MlDriftAlertPayload {
                        strategy_id: self.strategy_id,
                        ml_model_hash_hex: self.ml_model_hash_hex.clone(),
                        code: reason_code.to_string(),
                        health_state: snap.health_state,
                        psi: snap.psi,
                        brier_delta: snap.brier_delta,
                    };
                    let _ = publish_event(
                        self.events.as_ref(),
                        SUBJECT_ML_DRIFT_ALERT,
                        self.strategy_id,
                        &payload,
                    )
                    .await;
                    let _ = publish_event(
                        self.events.as_ref(),
                        SUBJECT_ALERT_P1,
                        self.strategy_id,
                        &payload,
                    )
                    .await;
                    self.alerted_fallback = true;
                    fallback_triggered = true;
                }
                base_discovery_fallback(base, rms_policy_max_mult)
            }
            ModelHealthState::WarnPsi => {
                let cap = rms_policy_max_mult.min(snap.health_state.max_size_multiplier());
                match ml_candidate {
                    Some(ml) => apply_safety_clamp(base, ml, cap),
                    None => base_discovery_fallback(base, rms_policy_max_mult),
                }
            }
            ModelHealthState::Healthy => match ml_candidate {
                Some(ml) => apply_safety_clamp(base, ml, rms_policy_max_mult),
                None => base_discovery_fallback(base, rms_policy_max_mult),
            },
        };

        Ok(ShadowEvalOutcome {
            decision,
            drift: snap,
            fallback_triggered,
        })
    }

    /// Record a realized trade outcome into the 50-trade rolling Brier monitor.
    pub fn record_outcome(&mut self, predicted_prob: f64, outcome_win: bool) {
        self.monitor
            .record_trade_outcome(predicted_prob, outcome_win);
    }

    /// Clear fallback latch strictly after operator TOTP reset.
    pub async fn clear_fallback(&mut self) -> DriftSnapshot {
        self.monitor.clear_fallback_latch();
        self.alerted_fallback = false;
        let snap = self.monitor.evaluate();
        self.persist_health(&snap).await;
        snap
    }

    async fn persist_health(&self, snap: &DriftSnapshot) {
        let key = health_cache_key(self.strategy_id);
        let _ = self
            .cache
            .set_raw(&key, snap.health_state.as_sql_str(), 86_400)
            .await;
    }
}
