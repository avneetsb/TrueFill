#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f1-t1`: Verify `m0014` ML tables (`ml_models`, `ml_drift_metrics`,
//! `ml_shadow_comparisons`), single-champion partial unique index, and clean `down()` order.

const M0014_SRC: &str = include_str!("../src/m0014_tf_discovery_strategy_and_ml.rs");

#[test]
fn m0014_ml_single_champion_and_tables_schema_verified() {
    let up_section = M0014_SRC.split("async fn down(").next().unwrap_or("");
    for required in [
        "CREATE TABLE IF NOT EXISTS ml_models",
        "ml_model_hash         BYTEA PRIMARY KEY CHECK (octet_length(ml_model_hash) = 32)",
        "CHECK (model_family IN ('META_GBDT', 'QUANTILE_MAE_MFE', 'EXEC_TIMING', 'SURVIVAL_CQL'))",
        "CHECK (role IN ('TRAINING', 'CHALLENGER', 'CHAMPION', 'FALLBACK_DEGRADED', 'RETIRED'))",
        "feature_schema_hash   BYTEA NOT NULL CHECK (octet_length(feature_schema_hash) = 32)",
        "dataset_snapshot_hash BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32)",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_one_champion_per_strat_family",
        "ON ml_models (strategy_id, model_family) WHERE role = 'CHAMPION'",
        "CREATE TABLE IF NOT EXISTS ml_drift_metrics",
        "CHECK (health_state IN ('HEALTHY', 'WARN_PSI', 'FALLBACK_DEGRADED'))",
        "PRIMARY KEY (ts, ml_model_hash)",
        "CREATE TABLE IF NOT EXISTS ml_shadow_comparisons",
        "champion_hash        BYTEA NOT NULL REFERENCES ml_models(ml_model_hash)",
        "challenger_hash      BYTEA NOT NULL REFERENCES ml_models(ml_model_hash)",
    ] {
        assert!(
            up_section.contains(required),
            "missing required m0014 ML Runtime DDL fragment: {required}"
        );
    }

    let down_section = M0014_SRC.split("async fn down(").nth(1).unwrap_or("");
    let shadow_pos = down_section
        .find("DROP TABLE IF EXISTS ml_shadow_comparisons;")
        .unwrap();
    let drift_pos = down_section
        .find("DROP TABLE IF EXISTS ml_drift_metrics;")
        .unwrap();
    let models_pos = down_section
        .find("DROP TABLE IF EXISTS ml_models;")
        .unwrap();
    let catalog_pos = down_section
        .find("DROP TABLE IF EXISTS strategy_catalog;")
        .unwrap();
    assert!(shadow_pos < models_pos);
    assert!(drift_pos < models_pos);
    assert!(models_pos < catalog_pos);
}
