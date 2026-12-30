#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f3-t1`: Verify `m0015` C06 regime tables (`regime_history`, `regime_affinity_matrix`,
//! `regime_transitions`) constraints, `m0020` BRIN index, and clean `down()` order.

const M0015_SRC: &str = include_str!("../src/m0015_tf_c06_regime_and_c07_position_mgmt.rs");
const M0020_SRC: &str = include_str!("../src/m0020_tf_c20_chaos_ui_and_sql_roles.rs");

#[test]
fn m0015_c06_regime_tables_and_brin_constraints_verified() {
    let up_section = M0015_SRC.split("async fn down(").next().unwrap_or("");
    for required in [
        "CREATE TABLE IF NOT EXISTS regime_history",
        "macro_probs         REAL[] NOT NULL CHECK (array_length(macro_probs, 1) = 6)",
        "intraday_probs      REAL[] NOT NULL CHECK (array_length(intraday_probs, 1) = 4)",
        "PRIMARY KEY (ts_ns, underlying_key)",
        "CREATE TABLE IF NOT EXISTS regime_affinity_matrix",
        "ml_model_hash BYTEA NOT NULL CHECK (octet_length(ml_model_hash) = 32)",
        "PRIMARY KEY (strategy_id, ml_model_hash, regime_key)",
        "CREATE TABLE IF NOT EXISTS regime_transitions",
        "horizon             TEXT NOT NULL CHECK (horizon IN ('MACRO', 'INTRADAY'))",
    ] {
        assert!(
            up_section.contains(required),
            "missing required m0015 C06 DDL fragment: {required}"
        );
    }

    assert!(
        M0020_SRC.contains("idx_brin_regime_history_ts")
            && M0020_SRC.contains("ON regime_history USING brin (ts_ns)"),
        "missing BRIN index on regime_history(ts_ns)"
    );

    let down_section = M0015_SRC.split("async fn down(").nth(1).unwrap_or("");
    for drop_stmt in [
        "DROP TABLE IF EXISTS regime_transitions;",
        "DROP TABLE IF EXISTS regime_affinity_matrix;",
        "DROP TABLE IF EXISTS regime_history;",
    ] {
        assert!(
            down_section.contains(drop_stmt),
            "missing down() statement: {drop_stmt}"
        );
    }
}
