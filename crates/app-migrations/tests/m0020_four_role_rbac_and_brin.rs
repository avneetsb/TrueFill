#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f7-t1`: Verify `m0020` 4-role SQL RBAC isolation (`tf_tax_role`, `tf_live_role`,
//! `tf_paper_role`, `tf_autofactory_role`), `oms_orders` RLS policy for `tf_paper_role`,
//! hard REVOKE walls, and monotonic BRIN indexes (`pages_per_range = 32, autosummarize = on`).

const M0020_SRC: &str = include_str!("../src/m0020_tf_c20_chaos_ui_and_sql_roles.rs");

#[test]
fn m0020_four_role_rbac_rls_and_brin_verified() {
    let up = M0020_SRC.split("async fn down(").next().unwrap_or("");
    for required in [
        "CREATE ROLE tf_live_role NOLOGIN",
        "CREATE ROLE tf_paper_role NOLOGIN",
        "CREATE ROLE tf_autofactory_role NOLOGIN",
        "CREATE ROLE tf_tax_role NOLOGIN",
        "REVOKE DELETE ON decision_ledger, oms_fills, kill_switch_events, promotion_certificates FROM tf_live_role;",
        "REVOKE ALL ON",
        "FROM tf_paper_role;",
        "GRANT SELECT, INSERT ON promotion_dossiers TO tf_autofactory_role;",
        "FROM tf_autofactory_role;",
        "REVOKE DELETE ON tax_fy_snapshots FROM tf_tax_role;",
        "ALTER TABLE oms_orders ENABLE ROW LEVEL SECURITY;",
        "CREATE POLICY paper_role_only ON oms_orders FOR ALL TO tf_paper_role",
        "USING (mode = 'PAPER') WITH CHECK (mode = 'PAPER');",
        "USING brin (created_ts_ns) WITH (pages_per_range = 32, autosummarize = on)",
        "USING brin (ts_ns) WITH (pages_per_range = 32, autosummarize = on)",
        "USING brin (signal_ts_ns) WITH (pages_per_range = 32, autosummarize = on)",
    ] {
        assert!(
            up.contains(required),
            "missing required m0020 RBAC/BRIN DDL fragment: {required}"
        );
    }

    let down = M0020_SRC.split("async fn down(").nth(1).unwrap_or("");
    for required in [
        "DROP POLICY IF EXISTS paper_role_only ON oms_orders;",
        "ALTER TABLE oms_orders DISABLE ROW LEVEL SECURITY;",
        "REVOKE ALL ON ALL TABLES IN SCHEMA public FROM tf_live_role, tf_paper_role, tf_autofactory_role, tf_tax_role;",
        "DROP INDEX IF EXISTS idx_brin_oms_orders_created_ts;",
        "DROP TABLE IF EXISTS chaos_scorecards;",
    ] {
        assert!(
            down.contains(required),
            "missing required m0020 down() cleanup fragment: {required}"
        );
    }
}
