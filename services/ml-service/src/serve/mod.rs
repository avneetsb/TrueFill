//! Shadow inference & non-blocking C04 auto-fallback bridge inside `ml-service`.

/// Automatic `FallbackDegraded` latch, Valkey `tf:c05:health:{strategy_id}` state, and NATS
/// `tf.ml.drift.alert` + `tf.alerts.emit.p1`/`p0` publisher (`tf-p4-f2-t3`).
pub mod shadow_server;
