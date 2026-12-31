//! SeaORM database migrations covering OLTP, time-series, vector embeddings, and OLAP views.

use sea_orm_migration::prelude::*;

mod m0001_create_items;
mod m0002_create_telemetry_timeseries;
mod m0003_create_embeddings_vector;
mod m0004_create_olap_views;
mod m0005_create_jobs_tables;
mod m0006_create_audit_logs;
mod m0007_tf_extensions_and_c10_bitemporal_rules;
mod m0008_tf_c01_brokers_and_instruments;
mod m0009_tf_c13_lakehouse_catalog;
mod m0010_tf_c11_jobs_and_c12_alerts;
mod m0011_tf_c02_oms_and_l5_sim;
mod m0012_tf_c03_rms_and_c16_constraints;
mod m0013_tf_c09_kernel_and_c19_kill_switch;
mod m0014_tf_c04_strategy_and_c05_ml;
mod m0015_tf_c06_regime_and_c07_position_mgmt;
mod m0016_tf_c08_decision_ledger_pgvector;
mod m0017_tf_c14_registry_and_c15_compute;
mod m0018_tf_c18_governance_and_c17_autofactory;
mod m0019_tf_c21_indian_itr_tax;
mod m0020_tf_c20_chaos_ui_and_sql_roles;
mod m0021_tf_c22_screener_and_host_runtime;
mod m0022_tf_c23_data_analytics_and_journal_rollups;
mod m0023_tf_ws_lanes_exec_hardening_and_rl_loop;
mod m0024_tf_historical_rules_premarket_risk_and_top20_allocator;
mod m0025_tf_c24_broker_integration_hub;
mod m0026_tf_c25_vault_manager;
mod m0027_tf_c26_observability_console;
mod m0028_tf_c27_global_auth_sessions;
// FACTORY_ANCHOR:migration_mods

/// Root workspace migrator executed by the `migrator` microservice container.
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m0001_create_items::Migration),
            Box::new(m0002_create_telemetry_timeseries::Migration),
            Box::new(m0003_create_embeddings_vector::Migration),
            Box::new(m0004_create_olap_views::Migration),
            Box::new(m0005_create_jobs_tables::Migration),
            Box::new(m0006_create_audit_logs::Migration),
            Box::new(m0007_tf_extensions_and_c10_bitemporal_rules::Migration),
            Box::new(m0008_tf_c01_brokers_and_instruments::Migration),
            Box::new(m0009_tf_c13_lakehouse_catalog::Migration),
            Box::new(m0010_tf_c11_jobs_and_c12_alerts::Migration),
            Box::new(m0011_tf_c02_oms_and_l5_sim::Migration),
            Box::new(m0012_tf_c03_rms_and_c16_constraints::Migration),
            Box::new(m0013_tf_c09_kernel_and_c19_kill_switch::Migration),
            Box::new(m0014_tf_c04_strategy_and_c05_ml::Migration),
            Box::new(m0015_tf_c06_regime_and_c07_position_mgmt::Migration),
            Box::new(m0016_tf_c08_decision_ledger_pgvector::Migration),
            Box::new(m0017_tf_c14_registry_and_c15_compute::Migration),
            Box::new(m0018_tf_c18_governance_and_c17_autofactory::Migration),
            Box::new(m0019_tf_c21_indian_itr_tax::Migration),
            Box::new(m0020_tf_c20_chaos_ui_and_sql_roles::Migration),
            Box::new(m0021_tf_c22_screener_and_host_runtime::Migration),
            Box::new(m0022_tf_c23_data_analytics_and_journal_rollups::Migration),
            Box::new(m0023_tf_ws_lanes_exec_hardening_and_rl_loop::Migration),
            Box::new(m0024_tf_historical_rules_premarket_risk_and_top20_allocator::Migration),
            Box::new(m0025_tf_c24_broker_integration_hub::Migration),
            Box::new(m0026_tf_c25_vault_manager::Migration),
            Box::new(m0027_tf_c26_observability_console::Migration),
            Box::new(m0028_tf_c27_global_auth_sessions::Migration),
            // FACTORY_ANCHOR:migration_list
        ]
    }
}
