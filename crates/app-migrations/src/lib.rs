//! SeaORM database migrations covering OLTP, time-series, vector embeddings, and OLAP views.

use sea_orm_migration::prelude::*;

mod m0001_create_items;
mod m0002_create_telemetry_timeseries;
mod m0003_create_embeddings_vector;
mod m0004_create_olap_views;
mod m0005_create_jobs_tables;
mod m0006_create_audit_logs;
mod m0007_tf_extensions_and_bitemporal_rules;
mod m0008_tf_brokers_and_instruments;
mod m0009_tf_lakehouse_catalog;
mod m0010_tf_workflow_jobs_and_alerts;
mod m0011_tf_oms_and_l5_sim;
mod m0012_tf_rms_and_policy_constraints;
mod m0013_tf_kernel_and_kill_switch;
mod m0014_tf_discovery_strategy_and_ml;
mod m0015_tf_regime_and_position_mgmt;
mod m0016_tf_decision_ledger_pgvector;
mod m0017_tf_registry_and_compute;
mod m0018_tf_governance_and_autofactory;
mod m0019_tf_indian_itr_tax;
mod m0020_tf_chaos_ui_and_sql_roles;
mod m0021_tf_screener_and_host_runtime;
mod m0022_tf_data_analytics_and_journal_rollups;
mod m0023_tf_ws_lanes_exec_hardening_and_rl_loop;
mod m0024_tf_historical_rules_premarket_risk_and_top20_allocator;
mod m0025_tf_broker_integration_hub;
mod m0026_tf_vault_manager;
mod m0027_tf_observability_console;
mod m0028_tf_global_auth_sessions;
mod m0029_tf_auth_hardening;
mod m0030_tf_approvals_alerts_hardening;
mod m0031_tf_governance_promotions_hardening;
mod m0032_tf_journal_hardening;
mod m0033_tf_broker_hub_hardening;
mod m0034_tf_vault_hardening;
mod m0039_tf_screener_hardening;
mod m0040_tf_tax_hardening;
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
            Box::new(m0007_tf_extensions_and_bitemporal_rules::Migration),
            Box::new(m0008_tf_brokers_and_instruments::Migration),
            Box::new(m0009_tf_lakehouse_catalog::Migration),
            Box::new(m0010_tf_workflow_jobs_and_alerts::Migration),
            Box::new(m0011_tf_oms_and_l5_sim::Migration),
            Box::new(m0012_tf_rms_and_policy_constraints::Migration),
            Box::new(m0013_tf_kernel_and_kill_switch::Migration),
            Box::new(m0014_tf_discovery_strategy_and_ml::Migration),
            Box::new(m0015_tf_regime_and_position_mgmt::Migration),
            Box::new(m0016_tf_decision_ledger_pgvector::Migration),
            Box::new(m0017_tf_registry_and_compute::Migration),
            Box::new(m0018_tf_governance_and_autofactory::Migration),
            Box::new(m0019_tf_indian_itr_tax::Migration),
            Box::new(m0020_tf_chaos_ui_and_sql_roles::Migration),
            Box::new(m0021_tf_screener_and_host_runtime::Migration),
            Box::new(m0022_tf_data_analytics_and_journal_rollups::Migration),
            Box::new(m0023_tf_ws_lanes_exec_hardening_and_rl_loop::Migration),
            Box::new(m0024_tf_historical_rules_premarket_risk_and_top20_allocator::Migration),
            Box::new(m0025_tf_broker_integration_hub::Migration),
            Box::new(m0026_tf_vault_manager::Migration),
            Box::new(m0027_tf_observability_console::Migration),
            Box::new(m0028_tf_global_auth_sessions::Migration),
            Box::new(m0029_tf_auth_hardening::Migration),
            Box::new(m0030_tf_approvals_alerts_hardening::Migration),
            Box::new(m0031_tf_governance_promotions_hardening::Migration),
            Box::new(m0032_tf_journal_hardening::Migration),
            Box::new(m0033_tf_broker_hub_hardening::Migration),
            Box::new(m0034_tf_vault_hardening::Migration),
            Box::new(m0039_tf_screener_hardening::Migration),
            Box::new(m0040_tf_tax_hardening::Migration),
            // FACTORY_ANCHOR:migration_list
        ]
    }
}
