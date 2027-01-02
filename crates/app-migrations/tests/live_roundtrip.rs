#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Live PostgreSQL 17 round-trip verifier for all 18 TrueFill domain migrations (`m0007..m0024`).
//!
//! Run against a live PostgreSQL instance configured via `.env` / `DATABASE_URL`:
//! `cargo test -p app-migrations --test live_roundtrip -- --ignored --nocapture`

use app_config::AppConfig;
use app_migrations::Migrator;
use app_pools::DbPool;
use sea_orm::{ConnectionTrait, Statement};
use sea_orm_migration::MigratorTrait;

#[tokio::test]
#[ignore = "requires live PostgreSQL 17 instance (e.g. truefill-db)"]
async fn m0007_to_m0024_live_up_down_up_roundtrip() {
    let config = AppConfig::from_env_raw().expect("load AppConfig");
    let pool = DbPool::connect(&config)
        .await
        .expect("connect to PostgreSQL");
    let conn = pool.conn();

    // 1. Apply all migrations up through m0024.
    Migrator::up(conn, None).await.expect("Migrator::up failed");

    // 2. Assert all 6 bi-temporal EXCLUDE USING gist constraints exist.
    let gist_row = conn
        .query_one_raw(Statement::from_string(
            sea_orm::DatabaseBackend::Postgres,
            "SELECT count(*)::bigint AS cnt FROM pg_constraint WHERE contype = 'x' AND conname LIKE 'ex_%_no_overlap'".to_string(),
        ))
        .await
        .expect("query gist constraints")
        .expect("row");
    let gist_cnt: i64 = gist_row.try_get("", "cnt").expect("cnt");
    assert_eq!(
        gist_cnt, 6,
        "expected 6 Market Rules EXCLUDE USING gist constraints"
    );

    // 3. Assert all 4 TrueFill least-privilege SQL roles exist.
    let role_row = conn
        .query_one_raw(Statement::from_string(
            sea_orm::DatabaseBackend::Postgres,
            "SELECT count(*)::bigint AS cnt FROM pg_roles WHERE rolname IN ('tf_live_role','tf_paper_role','tf_autofactory_role','tf_tax_role')".to_string(),
        ))
        .await
        .expect("query roles")
        .expect("row");
    let role_cnt: i64 = role_row.try_get("", "cnt").expect("cnt");
    assert_eq!(role_cnt, 4, "expected 4 TrueFill SQL roles");

    // 4. Assert RLS policies on oms_orders exist.
    let rls_row = conn
        .query_one_raw(Statement::from_string(
            sea_orm::DatabaseBackend::Postgres,
            "SELECT count(*)::bigint AS cnt FROM pg_policies WHERE tablename = 'oms_orders' AND policyname IN ('paper_role_only','live_role_all')".to_string(),
        ))
        .await
        .expect("query rls policies")
        .expect("row");
    let rls_cnt: i64 = rls_row.try_get("", "cnt").expect("cnt");
    assert_eq!(rls_cnt, 2, "expected 2 RLS policies on oms_orders");

    // 5. Assert >= 126 top-level non-partition tables in public (6 scaffold + 120 TrueFill domain).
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
        tbl_cnt >= 126,
        "expected >= 126 non-partition public tables (scaffold + 120 TrueFill), got {tbl_cnt}"
    );

    // 6. Roll back all 18 TrueFill domain migrations (m0024 -> m0007) back to m0006.
    Migrator::down(conn, Some(18))
        .await
        .expect("Migrator::down(Some(18)) failed");

    let after_down_row = conn
        .query_one_raw(Statement::from_string(
            sea_orm::DatabaseBackend::Postgres,
            "SELECT count(*)::bigint AS cnt FROM pg_constraint WHERE contype = 'x' AND conname LIKE 'ex_%_no_overlap'".to_string(),
        ))
        .await
        .expect("query post-down gist")
        .expect("row");
    let after_down_cnt: i64 = after_down_row.try_get("", "cnt").expect("cnt");
    assert_eq!(
        after_down_cnt, 0,
        "expected 0 market rules gist constraints after down(18)"
    );

    // 7. Re-apply all 18 TrueFill migrations cleanly (up -> down -> up idempotency proof).
    Migrator::up(conn, None)
        .await
        .expect("second Migrator::up failed");

    let after_reup_row = conn
        .query_one_raw(Statement::from_string(
            sea_orm::DatabaseBackend::Postgres,
            "SELECT count(*)::bigint AS cnt FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = 'public' AND c.relkind IN ('r','p') AND NOT c.relispartition".to_string(),
        ))
        .await
        .expect("query post-reup tables")
        .expect("row");
    let after_reup_cnt: i64 = after_reup_row.try_get("", "cnt").expect("cnt");
    assert_eq!(
        after_reup_cnt, tbl_cnt,
        "table count must match identically after down(18) -> up"
    );

    #[allow(clippy::print_stdout)]
    {
        println!(
            "MIGRATION_ROUNDTRIP_OK tables={after_reup_cnt} gist_constraints={gist_cnt} roles={role_cnt} rls_policies={rls_cnt}"
        );
    }
}
