#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Unit & live PostgreSQL roundtrip checks for `m0039_tf_screener_hardening.rs`.

const M0039_SRC: &str = include_str!("../src/m0039_tf_screener_hardening.rs");

#[test]
fn m0039_screener_hardening_ddl_rbac_and_reversibility() {
    let mut parts = M0039_SRC.split("async fn down(");
    let up = parts.next().unwrap_or("");
    let down = parts.next().unwrap_or("");
    assert!(!down.is_empty(), "m0039 missing down()");

    for required_up in [
        "ADD COLUMN IF NOT EXISTS weights_json JSONB",
        "ADD COLUMN IF NOT EXISTS swap_decisions_json JSONB",
        "ADD COLUMN IF NOT EXISTS canonical_id TEXT",
        "ADD COLUMN IF NOT EXISTS broker_segment TEXT",
        "ADD COLUMN IF NOT EXISTS five_yr_bytes BIGINT",
        "ADD COLUMN IF NOT EXISTS pending_approval_lock BOOLEAN",
        "CREATE INDEX IF NOT EXISTS idx_active_universe_manual_excluded",
        "tf_autofactory_ro",
        "tf_autofactory_role",
        "tf_live_role",
    ] {
        assert!(
            up.contains(required_up),
            "m0039 up() missing: {required_up}"
        );
    }

    assert!(
        !up.contains("DROP TABLE") && !up.contains("TRUNCATE "),
        "m0039 up() must not contain destructive DDL"
    );

    for bad_float in ["DOUBLE PRECISION", "REAL ", " FLOAT"] {
        assert!(
            !up.contains(bad_float),
            "m0039 must not use floating-point SQL type `{bad_float}`"
        );
    }

    for required_down in [
        "DROP INDEX IF EXISTS idx_active_universe_manual_excluded",
        "DROP COLUMN IF EXISTS pending_approval_lock",
        "DROP COLUMN IF EXISTS five_yr_bytes",
        "DROP COLUMN IF EXISTS broker_segment",
        "DROP COLUMN IF EXISTS canonical_id",
        "DROP COLUMN IF EXISTS swap_decisions_json",
        "DROP COLUMN IF EXISTS weights_json",
    ] {
        assert!(
            down.contains(required_down),
            "m0039 down() missing: {required_down}"
        );
    }
}

#[tokio::test]
#[ignore = "requires live PostgreSQL 17 instance"]
async fn live_m0039_up_down_up_roundtrip() {
    use app_config::AppConfig;
    use app_migrations::Migrator;
    use app_pools::DbPool;
    use sea_orm_migration::MigratorTrait;

    let config = AppConfig::from_env_raw().expect("load AppConfig");
    let pool = DbPool::connect(&config).await.expect("connect PostgreSQL");
    let conn = pool.conn();

    Migrator::up(conn, None).await.expect("up failed");
    Migrator::down(conn, Some(1)).await.expect("down(1) failed");
    Migrator::up(conn, None).await.expect("re-up failed");
}
