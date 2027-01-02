#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Trade Journal hardening migration verification (`m0032`).

use sea_orm_migration::prelude::*;

#[test]
fn m0032_enforces_immutability_triggers_rls_and_reversibility() {
    let src = include_str!("../src/m0032_tf_journal_hardening.rs");
    let up = src.split("const M0032_DOWN_SQL").next().unwrap();
    let down = src.split("const M0032_DOWN_SQL").nth(1).unwrap();

    for required in [
        "embedding_version SMALLINT NOT NULL DEFAULT 1",
        "sealed_at TIMESTAMPTZ",
        "CREATE TABLE IF NOT EXISTS postmortem_reports",
        "CREATE TABLE IF NOT EXISTS journal_exports",
        "CREATE TABLE IF NOT EXISTS journal_statement_reconciliations",
        "tf_forbid_decision_ledger_financial_mutation",
        "tf_forbid_trade_actions_mutation",
        "tf_forbid_ttc_financial_mutation",
        "ERRCODE = 'insufficient_privilege'",
        "ALTER TABLE decision_ledger ENABLE ROW LEVEL SECURITY",
        "ALTER TABLE trade_actions ENABLE ROW LEVEL SECURITY",
        "ALTER TABLE post_exit_outcomes ENABLE ROW LEVEL SECURITY",
        "ALTER TABLE journal_period_rollups ENABLE ROW LEVEL SECURITY",
        "ALTER TABLE trade_timing_counterfactuals ENABLE ROW LEVEL SECURITY",
        "GRANT USAGE, SELECT ON SEQUENCE journal_period_rollups_rollup_id_seq TO tf_live_role",
    ] {
        assert!(up.contains(required), "m0032 up SQL missing: {required}");
    }

    assert!(!up.contains("DROP TABLE"), "m0032 up must not drop tables");
    assert!(down.contains("DROP TABLE IF EXISTS postmortem_reports"));
    assert!(down.contains("DROP TABLE IF EXISTS journal_exports"));
    assert!(down.contains("DROP TABLE IF EXISTS journal_statement_reconciliations"));
    assert!(down.contains("DROP TRIGGER IF EXISTS trg_decision_ledger_financial_immutable"));
    assert!(down.contains("DROP TRIGGER IF EXISTS trg_trade_actions_immutable"));
    assert!(down.contains("DROP TRIGGER IF EXISTS trg_ttc_financial_immutable"));
}

#[tokio::test]
#[ignore = "requires live PostgreSQL 17 instance (run with -- --ignored against truefill-db)"]
async fn live_m0032_immutability_trigger_and_rls_isolation() {
    use app_config::AppConfig;
    use app_migrations::Migrator;
    use app_pools::DbPool;
    use sea_orm::{ConnectionTrait, DatabaseBackend, Statement, TransactionTrait};
    use sea_orm_migration::MigratorTrait;

    let config = AppConfig::from_env_raw().expect("load AppConfig");
    let pool = DbPool::connect(&config).await.expect("connect PostgreSQL");
    let conn = pool.conn();

    Migrator::up(conn, None).await.expect("Migrator::up failed");

    let live_id = "01950000-0000-7000-8000-000000000001";
    let paper_id = "01950000-0000-7000-8000-000000000002";
    let zero_hash = vec![0x11_u8; 32];
    let vec_lit = format!("[{}]", vec!["0.1"; 64].join(","));

    // Insert a sealed LIVE row and a sealed PAPER row inside a rolled-back transaction
    let tx = conn.begin().await.expect("begin tx");
    let insert_sql = "INSERT INTO decision_ledger ( \
            decision_id, signal_ts_ns, mode, lifecycle_state, taken, block_reason, \
            skip_count, last_seen_ts_ns, strategy_id, strategy_ir_hash, broker_account_id, \
            instrument_key, instrument_id, cert_hash, provenance_code, pre_snapshot_json, \
            setup_embedding, base_signal_paise, regime_routing_paise, ml_entry_exit_paise, \
            position_mgmt_paise, l5_slippage_paise, statutory_charges_paise, net_pnl_paise, \
            sealed_at \
         ) VALUES ( \
            $1::uuid, 1767100000000000000, $2, 'HORIZON_COMPLETE', true, 'NONE', \
            1, 1767100000000000000, 'strat-test', $3, 'acct-1', \
            1001, 'NIFTYFUT', $3, 1, '{}'::jsonb, \
            $4::vector, 10000, 0, 0, 0, 500, 500, 9000, now() \
         )";
    tx.execute_raw(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        insert_sql,
        [
            live_id.into(),
            "LIVE".into(),
            zero_hash.clone().into(),
            vec_lit.clone().into(),
        ],
    ))
    .await
    .expect("insert live row");
    tx.execute_raw(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        insert_sql,
        [
            paper_id.into(),
            "PAPER".into(),
            zero_hash.into(),
            vec_lit.into(),
        ],
    ))
    .await
    .expect("insert paper row");

    // 1. Tag update on sealed row MUST succeed
    tx.execute_raw(Statement::from_sql_and_values(
        DatabaseBackend::Postgres,
        "UPDATE decision_ledger SET operator_tags = ARRAY['reviewed'] WHERE decision_id = $1::uuid",
        [live_id.into()],
    ))
    .await
    .expect("tag update allowed");

    // 2. Financial update on sealed row MUST fail with insufficient_privilege (42501)
    let _ = tx
        .execute_raw(Statement::from_string(
            DatabaseBackend::Postgres,
            "SAVEPOINT sp_fin".to_string(),
        ))
        .await;
    let err = tx
        .execute_raw(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE decision_ledger SET net_pnl_paise = 999999 WHERE decision_id = $1::uuid",
            [live_id.into()],
        ))
        .await
        .expect_err("financial update must fail");
    assert!(
        err.to_string().contains("immutable") || err.to_string().contains("42501"),
        "unexpected error: {err}"
    );
    let _ = tx
        .execute_raw(Statement::from_string(
            DatabaseBackend::Postgres,
            "ROLLBACK TO SAVEPOINT sp_fin".to_string(),
        ))
        .await;

    // 3. RLS check for tf_paper_role: MUST see ONLY PAPER row, NOT LIVE row
    tx.execute_raw(Statement::from_string(
        DatabaseBackend::Postgres,
        "SET LOCAL ROLE tf_paper_role".to_string(),
    ))
    .await
    .expect("set role tf_paper_role");
    let live_visible = tx
        .query_one_raw(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT count(*)::bigint AS c FROM decision_ledger WHERE decision_id = $1::uuid",
            [live_id.into()],
        ))
        .await
        .expect("query live")
        .expect("row")
        .try_get::<i64>("", "c")
        .expect("c");
    assert_eq!(live_visible, 0, "tf_paper_role must NOT see LIVE rows");
    let paper_visible = tx
        .query_one_raw(Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT count(*)::bigint AS c FROM decision_ledger WHERE decision_id = $1::uuid",
            [paper_id.into()],
        ))
        .await
        .expect("query paper")
        .expect("row")
        .try_get::<i64>("", "c")
        .expect("c");
    assert_eq!(paper_visible, 1, "tf_paper_role MUST see PAPER rows");

    tx.rollback().await.expect("rollback tx");
}
