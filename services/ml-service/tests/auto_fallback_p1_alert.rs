#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f2-t3`: Verify automatic non-blocking fallback to base strategy discovery rules within 1 evaluation
//! cycle on PSI drift, inference timeout (`> 5_000 µs`), and hash tamper (`P0` vs `P1` alerts +
//! Valkey `tf:ml:health:{strategy_id}` latch).

use std::sync::Arc;

use app_cache::{CacheStore, InMemoryCache};
use app_events::RecordingPublisher;
use ml_service::serve::shadow_server::{
    SUBJECT_ALERT_P0, SUBJECT_ALERT_P1, SUBJECT_ML_DRIFT_ALERT, ShadowInferenceCoordinator,
    health_cache_key,
};
use tf_core::Price;
use tf_ml::calibration::{ExecStyle, MlDecision, Side};
use tf_ml::clamp::{BaseSignalEnvelope, ML_INFERENCE_TIMEOUT_US};
use tf_ml::drift::{DriftMonitor, ModelHealthState, PSI_BIN_COUNT, PSI_MIN_SIGNALS};
use uuid::Uuid;

fn sample_base() -> BaseSignalEnvelope {
    BaseSignalEnvelope {
        side: Side::Buy,
        entry_price: Price(245_000_000),
        base_sl_1e4: Price(244_000_000),
        base_tp_1e4: Price(247_000_000),
    }
}

fn sample_ml(prob: f64) -> MlDecision {
    MlDecision {
        calibrated_prob: prob,
        size_multiplier: 0.60,
        proposed_sl_1e4: Price(244_250_000),
        proposed_tp_1e4: Price(247_200_000),
        exec_style: ExecStyle::StepInLimit,
        mae_q75_bps: 25.0,
        mfe_q75_bps: 85.0,
    }
}

#[tokio::test]
async fn drift_timeout_and_tamper_auto_fallback_emits_exact_alerts_and_latches_valkey() {
    let strat_id = Uuid::from_bytes([0x55_u8; 16]);
    let cache: Arc<dyn CacheStore> = Arc::new(InMemoryCache::default());
    let events = Arc::new(RecordingPublisher::default());
    let monitor = DriftMonitor::new("meta-v1", [0.1_f64; PSI_BIN_COUNT], 0.16);
    let mut coord = ShadowInferenceCoordinator::new(
        strat_id,
        "aa".repeat(32),
        monitor,
        Arc::clone(&cache),
        events.clone(),
    );

    // 1. Inject 50 severely drifted signals -> PSI >= 0.25 triggers FallbackDegraded on 50th eval
    let mut triggered = false;
    for _ in 0..PSI_MIN_SIGNALS {
        let out = coord
            .evaluate_signal(sample_base(), Some(&sample_ml(0.98)), 120, 0.90)
            .await
            .unwrap();
        if out.fallback_triggered {
            triggered = true;
            assert!(out.decision.fell_back_to_base);
            assert!((out.decision.size_final - 0.90).abs() < 1e-12);
            assert_eq!(out.drift.health_state, ModelHealthState::FallbackDegraded);
        }
    }
    assert!(triggered, "expected PSI drift to trigger 1-cycle fallback");

    // Valkey key latched to FALLBACK_DEGRADED
    let cached = cache.get_raw(&health_cache_key(strat_id)).await.unwrap();
    assert_eq!(cached.as_deref(), Some("FALLBACK_DEGRADED"));

    // NATS received tf.ml.drift.alert + tf.alerts.emit.p1
    {
        let published = events.events.lock().await;
        assert!(published.iter().any(|(s, _)| s == SUBJECT_ML_DRIFT_ALERT));
        assert!(published.iter().any(|(s, _)| s == SUBJECT_ALERT_P1));
    }

    // 2. Clear latch, then verify > 5_000 us timeout triggers instant fallback + P1
    let cleared = coord.clear_fallback().await;
    assert_eq!(cleared.health_state, ModelHealthState::Healthy);
    let timeout_out = coord
        .evaluate_signal(
            sample_base(),
            Some(&sample_ml(0.55)),
            ML_INFERENCE_TIMEOUT_US + 50,
            1.0,
        )
        .await
        .unwrap();
    assert!(timeout_out.fallback_triggered);
    assert!(timeout_out.decision.fell_back_to_base);

    // 3. Hash tamper emits P0 alert on tf.alerts.emit.p0
    let tamper_snap = coord.report_hash_tamper().await.unwrap();
    assert_eq!(tamper_snap.health_state, ModelHealthState::FallbackDegraded);
    let published = events.events.lock().await;
    assert!(published.iter().any(|(s, _)| s == SUBJECT_ALERT_P0));
}
