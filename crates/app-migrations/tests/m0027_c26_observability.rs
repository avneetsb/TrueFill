#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p5-f4-t01`: Verify `m0027` C26 observability metadata-only migration (3 tables,
//! `cap_bytes DEFAULT 1374389534`, zero raw log storage, 4-role RBAC, and clean `down()`).

const M0027_SRC: &str = include_str!("../src/m0027_tf_c26_observability_console.rs");

#[test]
fn m0027_c26_observability_metadata_schema_rbac_and_down_verified() {
    let up = M0027_SRC.split("async fn down(").next().unwrap_or("");
    for required in [
        "CREATE TABLE IF NOT EXISTS monitor_saved_views",
        "CREATE TABLE IF NOT EXISTS monitor_incident_bookmarks",
        "CHECK (kind IN ('log_filter', 'trace_id', 'metric_window'))",
        "CREATE TABLE IF NOT EXISTS monitor_storage_audits",
        "prometheus_bytes",
        "nats_tf_logs_bytes",
        "zstd_archive_bytes",
        "tempo_bytes",
        "total_bytes",
        "cap_bytes          BIGINT NOT NULL DEFAULT 1374389534",
        "within_cap",
        "FROM tf_autofactory_ro, tf_autofactory_role, tf_research_ro",
    ] {
        assert!(
            up.contains(required),
            "missing m0027 DDL fragment: {required}"
        );
    }

    // Zero raw log lines or raw metric sample tables
    for forbidden in ["raw_logs", "log_lines", "metric_samples", "trace_spans"] {
        assert!(
            !up.to_ascii_lowercase().contains(forbidden),
            "forbidden raw telemetry table `{forbidden}` found in m0027"
        );
    }

    assert!(!up.contains("DROP TABLE") && !up.contains("TRUNCATE "));

    let down = M0027_SRC.split("async fn down(").nth(1).unwrap_or("");
    assert!(down.contains("DROP TABLE IF EXISTS monitor_storage_audits;"));
    assert!(down.contains("DROP TABLE IF EXISTS monitor_incident_bookmarks;"));
    assert!(down.contains("DROP TABLE IF EXISTS monitor_saved_views;"));
}
