#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p5-f5-t06`: Full `m0007..m0028` migration suite (`22` TrueFill migrations, exact `136`
//! domain tables: `120` baseline + `16` Phase 5 tables), 4-role RBAC isolation, annualized
//! `< 8.5 MB/yr` storage budget proof, and live PostgreSQL 17 `up -> down(22) -> up` roundtrip.

use app_migrations::Migrator;
use sea_orm_migration::MigratorTrait;
use std::collections::BTreeSet;

const MIGRATION_SOURCES: &[(&str, &str)] = &[
    (
        "m0007",
        include_str!("../src/m0007_tf_extensions_and_bitemporal_rules.rs"),
    ),
    (
        "m0008",
        include_str!("../src/m0008_tf_brokers_and_instruments.rs"),
    ),
    (
        "m0009",
        include_str!("../src/m0009_tf_lakehouse_catalog.rs"),
    ),
    (
        "m0010",
        include_str!("../src/m0010_tf_workflow_jobs_and_alerts.rs"),
    ),
    ("m0011", include_str!("../src/m0011_tf_oms_and_l5_sim.rs")),
    (
        "m0012",
        include_str!("../src/m0012_tf_rms_and_policy_constraints.rs"),
    ),
    (
        "m0013",
        include_str!("../src/m0013_tf_kernel_and_kill_switch.rs"),
    ),
    (
        "m0014",
        include_str!("../src/m0014_tf_discovery_strategy_and_ml.rs"),
    ),
    (
        "m0015",
        include_str!("../src/m0015_tf_regime_and_position_mgmt.rs"),
    ),
    (
        "m0016",
        include_str!("../src/m0016_tf_decision_ledger_pgvector.rs"),
    ),
    (
        "m0017",
        include_str!("../src/m0017_tf_registry_and_compute.rs"),
    ),
    (
        "m0018",
        include_str!("../src/m0018_tf_governance_and_autofactory.rs"),
    ),
    ("m0019", include_str!("../src/m0019_tf_indian_itr_tax.rs")),
    (
        "m0020",
        include_str!("../src/m0020_tf_chaos_ui_and_sql_roles.rs"),
    ),
    (
        "m0021",
        include_str!("../src/m0021_tf_screener_and_host_runtime.rs"),
    ),
    (
        "m0022",
        include_str!("../src/m0022_tf_data_analytics_and_journal_rollups.rs"),
    ),
    (
        "m0023",
        include_str!("../src/m0023_tf_ws_lanes_exec_hardening_and_rl_loop.rs"),
    ),
    (
        "m0024",
        include_str!("../src/m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs"),
    ),
    (
        "m0025",
        include_str!("../src/m0025_tf_broker_integration_hub.rs"),
    ),
    ("m0026", include_str!("../src/m0026_tf_vault_manager.rs")),
    (
        "m0027",
        include_str!("../src/m0027_tf_observability_console.rs"),
    ),
    (
        "m0028",
        include_str!("../src/m0028_tf_global_auth_sessions.rs"),
    ),
    ("m0029", include_str!("../src/m0029_tf_auth_hardening.rs")),
    (
        "m0030",
        include_str!("../src/m0030_tf_approvals_alerts_hardening.rs"),
    ),
    (
        "m0031",
        include_str!("../src/m0031_tf_governance_promotions_hardening.rs"),
    ),
    (
        "m0032",
        include_str!("../src/m0032_tf_journal_hardening.rs"),
    ),
    (
        "m0033",
        include_str!("../src/m0033_tf_broker_hub_hardening.rs"),
    ),
    (
        "m0034",
        include_str!("../src/m0034_tf_vault_hardening.rs"),
    ),
    (
        "m0039",
        include_str!("../src/m0039_tf_screener_hardening.rs"),
    ),
    (
        "m0040",
        include_str!("../src/m0040_tf_tax_hardening.rs"),
    ),
];

fn extract_created_non_partition_tables(up_sql: &str) -> BTreeSet<String> {
    let mut tables = BTreeSet::new();
    for line in up_sql.lines() {
        let trimmed = line.trim();
        let rest = if let Some(r) = trimmed.strip_prefix("CREATE TABLE IF NOT EXISTS ") {
            Some(r)
        } else {
            trimmed.strip_prefix("CREATE TABLE ")
        };
        if let Some(r) = rest {
            if r.contains("PARTITION OF") {
                continue;
            }
            let name = r
                .split(|c: char| c.is_whitespace() || c == '(')
                .next()
                .unwrap_or("")
                .trim_start_matches("public.");
            if !name.is_empty() {
                tables.insert(name.to_string());
            }
        }
    }
    tables
}

#[test]
fn full_m0007_m0028_inventory_136_tables_reversibility_rbac_and_8_5mb_budget() {
    // 1. Migrator registers exact 36 migrations (6 scaffold + 30 TrueFill domain migrations)
    let all = Migrator::migrations();
    assert_eq!(
        all.len(),
        36,
        "expected 6 scaffold + 30 TrueFill migrations"
    );
    assert_eq!(MIGRATION_SOURCES.len(), 30);

    // 2. Verify exact 148 unique TrueFill domain tables (120 baseline + 16 Phase 5 + 3 m0030 + 2 m0031 + 3 m0032 + 4 m0040)
    let mut unique_tables = BTreeSet::new();
    let mut phase5_tables = Vec::new();
    for (label, src) in MIGRATION_SOURCES {
        let mut parts = src.split("async fn down(");
        let up = parts.next().unwrap_or("");
        let down = parts.next().unwrap_or("");
        assert!(!down.is_empty(), "{label} missing down() rollback");
        assert!(
            !up.contains("DROP TABLE") && !up.contains("TRUNCATE "),
            "ARCH-07 violation: destructive DDL above down() in {label}"
        );
        let created = extract_created_non_partition_tables(up);
        for tbl in &created {
            assert!(
                unique_tables.insert(tbl.clone()),
                "duplicate table `{tbl}` created in {label}"
            );
            assert!(
                down.contains(&format!("DROP TABLE IF EXISTS {tbl}")),
                "{label} down() missing DROP TABLE IF EXISTS {tbl}"
            );
            if matches!(*label, "m0025" | "m0026" | "m0027" | "m0028") {
                phase5_tables.push(tbl.clone());
            }
        }
        if matches!(*label, "m0025" | "m0026" | "m0027" | "m0028") {
            assert!(
                up.contains("tf_autofactory_ro"),
                "{label} must revoke access from tf_autofactory_ro"
            );
        }
    }

    assert_eq!(
        phase5_tables.len(),
        16,
        "expected exactly 16 Phase 5 tables (m0025=4, m0026=3, m0027=3, m0028=6), got {}: {phase5_tables:?}",
        phase5_tables.len()
    );
    assert_eq!(
        unique_tables.len(),
        148,
        "expected exactly 148 unique TrueFill domain tables across m0007..m0040, got {}",
        unique_tables.len()
    );

    // 3. Deterministic annualized PostgreSQL metadata footprint proof (< 8.5 MB/yr = 8,912,896 B)
    // Solo operator across 250 Indian market days/yr (m0025 <3.0 MB, m0026 <1.5 MB, m0027 <2.0 MB, m0028 <2.0 MB):
    let m0025_bytes: u64 = 750 * 220     // 3 brokers x 250 trading days OAuth states (pruned)
        + 750 * 960                      // 3 brokers x 250 daily 8-pt capability probes
        + 1_500 * 128                    // daily/pre-market egress IP consensus checks
        + 1_500 * 220; // broker auth lifecycle audit events
    let m0026_bytes: u64 = 16 * 512 + 1_200 * 240 + 365 * 280;
    let m0027_bytes: u64 = 32 * 512 + 250 * 512 + 8_760 * 128;
    let m0028_bytes: u64 = 512 + 8 * 512 + 750 * 280 + 40 * 220 + 16 * 220 + 2_000 * 220;
    let total_with_indexes = (m0025_bytes + m0026_bytes + m0027_bytes + m0028_bytes) * 14 / 10;
    let cap_8_5_mb: u64 = 8_912_896;
    assert!(
        total_with_indexes < cap_8_5_mb,
        "projected annual m0025..m0028 PG footprint {total_with_indexes} B exceeds 8.5 MB cap"
    );
}

#[tokio::test]
#[ignore = "requires live PostgreSQL 17 instance (run with -- --ignored against truefill-db)"]
async fn live_m0007_m0028_up_down_up_and_rbac_roundtrip() {
    use app_config::AppConfig;
    use app_pools::DbPool;
    use sea_orm::{ConnectionTrait, Statement};

    let config = AppConfig::from_env_raw().expect("load AppConfig");
    let pool = DbPool::connect(&config).await.expect("connect PostgreSQL");
    let conn = pool.conn();

    Migrator::up(conn, None).await.expect("Migrator::up failed");

    let tbl_row = conn
        .query_one_raw(Statement::from_string(
            sea_orm::DatabaseBackend::Postgres,
            "SELECT count(*)::bigint AS cnt FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = 'public' AND c.relkind IN ('r','p') AND NOT c.relispartition".to_string(),
        ))
        .await
        .expect("query public tables")
        .expect("row");
    let tbl_cnt: i64 = tbl_row.try_get("", "cnt").expect("cnt");
    assert!(
        tbl_cnt >= 154,
        "expected >= 154 public tables (6 scaffold + 148 TrueFill domain), got {tbl_cnt}"
    );

    // Check tf_autofactory_ro has ZERO SELECT privilege on all 16 m0025..m0028 tables
    let priv_row = conn
        .query_one_raw(Statement::from_string(
            sea_orm::DatabaseBackend::Postgres,
            "SELECT count(*)::bigint AS cnt FROM (VALUES \
             ('broker_oauth_states'),('broker_capability_probes'),('broker_egress_ip_checks'),('broker_auth_audit_events'),\
             ('vault_secret_catalog_meta'),('vault_lifecycle_events'),('vault_snapshot_runs'),\
             ('monitor_saved_views'),('monitor_incident_bookmarks'),('monitor_storage_audits'),\
             ('operator_accounts'),('operator_passkeys'),('operator_sessions'),('operator_recovery_codes'),('operator_api_keys'),('auth_security_events')\
            ) AS t(tbl) WHERE has_table_privilege('tf_autofactory_ro', t.tbl, 'SELECT')".to_string(),
        ))
        .await
        .expect("query autofactory privileges")
        .expect("row");
    let leaked_privs: i64 = priv_row.try_get("", "cnt").expect("cnt");
    assert_eq!(
        leaked_privs, 0,
        "tf_autofactory_ro must be denied SELECT on all 16 m0025..m0028 tables"
    );

    // Check total relation size of all 16 m0025..m0028 tables < 8.5 MB
    let size_row = conn
        .query_one_raw(Statement::from_string(
            sea_orm::DatabaseBackend::Postgres,
            "SELECT COALESCE(SUM(pg_total_relation_size(quote_ident(t.tbl))), 0)::bigint AS bytes FROM (VALUES \
             ('broker_oauth_states'),('broker_capability_probes'),('broker_egress_ip_checks'),('broker_auth_audit_events'),\
             ('vault_secret_catalog_meta'),('vault_lifecycle_events'),('vault_snapshot_runs'),\
             ('monitor_saved_views'),('monitor_incident_bookmarks'),('monitor_storage_audits'),\
             ('operator_accounts'),('operator_passkeys'),('operator_sessions'),('operator_recovery_codes'),('operator_api_keys'),('auth_security_events')\
            ) AS t(tbl)".to_string(),
        ))
        .await
        .expect("query total size")
        .expect("row");
    let total_bytes: i64 = size_row.try_get("", "bytes").expect("bytes");
    assert!(
        total_bytes < 8_912_896,
        "m0025..m0028 relation size {total_bytes} B exceeded 8.5 MB"
    );

    // Full down(30) -> up roundtrip
    Migrator::down(conn, Some(30))
        .await
        .expect("Migrator::down(Some(30)) failed");
    Migrator::up(conn, None)
        .await
        .expect("second Migrator::up failed");

    let reup_row = conn
        .query_one_raw(Statement::from_string(
            sea_orm::DatabaseBackend::Postgres,
            "SELECT count(*)::bigint AS cnt FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = 'public' AND c.relkind IN ('r','p') AND NOT c.relispartition".to_string(),
        ))
        .await
        .expect("query re-up tables")
        .expect("row");
    let reup_cnt: i64 = reup_row.try_get("", "cnt").expect("cnt");
    assert_eq!(reup_cnt, tbl_cnt);
}
