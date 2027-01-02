#![forbid(unsafe_code)]
//! `tf-trading-engine` production P-core SPSC kernel daemon (`tf-p2-f4-t6`):
//! - Enforces `RACE-19` `host_session_locks` pre-flight check (`ARCH-13`)
//! - Caps async Postgres pool at `DB_POOL_MAX_CONNECTIONS <= 8`
//! - Instantiates 4× `128 B`-aligned `rtrb` SPSC rings (`65_536`, `4_096`, `32_768`, `16_384`)
//! - Bumps `/tf_kill_watchdog_v1` heartbeat (`<= 10 ms`) and writes `ENGINE_STATE_SHUTDOWN_CLEAN = 3`
//!   cleanly inside `shutdown_signal` handler.

use std::collections::BTreeMap;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use app_core::{AppError, AppResult};
use app_http::{hydrate_and_validate_config, shutdown_signal};
use app_pools::DbPool;
use sea_orm::{FromQueryResult, Statement};
use tf_constraints::PolicySet;
use tf_core::BrokerId;
use tf_governance::cert_cache::CertCache;
use tf_kernel::Kernel;
use tf_kernel::state::{KernelConfig, KernelRunMode};
use tf_rms::span::parser::SpanSnapshot;
use tf_shm::{ShmKillLatch, monotonic_now_ns};
use tf_trading_engine::rings::create_engine_rings;
use tf_trading_engine::{clamp_engine_db_pool_max, mark_clean_shutdown};
use uuid::Uuid;

const EX_CONFIG: u8 = 78;

#[derive(Debug, FromQueryResult)]
struct HostLockRow {
    host_fingerprint_hash: String,
    lock_epoch: i64,
}

/// Verify exclusive single-host ownership in PostgreSQL `host_session_locks` (`RACE-19`, `ARCH-13`).
async fn verify_host_session_lock(db: &DbPool, host_id: &str) -> AppResult<()> {
    let backend = db.conn().get_database_backend();
    let stmt = Statement::from_sql_and_values(
        backend,
        r#"
        SELECT host_fingerprint_hash, lock_epoch
        FROM host_session_locks
        WHERE lock_id = 1
          AND lock_state = 'ACTIVE'
          AND expires_at > NOW()
        LIMIT 1
        "#,
        [],
    );
    if let Some(row) = HostLockRow::find_by_statement(stmt)
        .one(db.conn())
        .await
        .map_err(|e| AppError::Database(format!("host_session_locks query failed: {e}")))?
        && row.host_fingerprint_hash != host_id
    {
        return Err(AppError::Conflict(format!(
            "STANDBY_LOCKED: host_session_locks held by '{}' at epoch {}",
            row.host_fingerprint_hash, row.lock_epoch
        )));
    }
    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!(error = %err, "tf-trading-engine fatal exit");
            ExitCode::from(EX_CONFIG)
        }
    }
}

async fn run() -> AppResult<()> {
    let mut cfg = hydrate_and_validate_config("tf-trading-engine")
        .await
        .map_err(|e| AppError::Config(e.to_string()))?;
    cfg.db_pool_max_connections = clamp_engine_db_pool_max(cfg.db_pool_max_connections);
    let _log_guard = app_telemetry::init("tf-trading-engine", &cfg)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let db = DbPool::connect(&cfg).await?;
    verify_host_session_lock(&db, "local-host").await?;

    let shm = match ShmKillLatch::open_existing("/tf_kill_watchdog_v1") {
        Ok(existing) => Arc::new(existing),
        Err(_) => Arc::new(
            ShmKillLatch::create_new("/tf_kill_watchdog_v1", false)
                .map_err(|e| AppError::Internal(format!("SHM create failed: {e}")))?,
        ),
    };
    let rules = Arc::new(
        tf_rules::seeds::build_seeded_2021_2026_snapshot()
            .map_err(|e| AppError::Internal(format!("rules seed failed: {e}")))?,
    );
    let span = SpanSnapshot {
        effective_date_yyyymmdd: 20261230,
        sha256_hex: "0".repeat(64),
        blake3_hex: "0".repeat(64),
        risk_arrays: BTreeMap::new(),
    };
    let cert_cache = tf_trading_engine::load_verified_cert_cache_from_db(&db, BTreeMap::new())
        .await
        .unwrap_or_else(|err| {
            tracing::warn!(error = %err, "cert cache load returned error; starting fail-closed empty");
            CertCache::new(BTreeMap::new())
        });
    let mut kernel = Kernel::new(
        KernelConfig {
            run_id: Uuid::now_v7(),
            user_seed: 20_261_230,
            run_mode: KernelRunMode::Paper,
            shard_id: 0,
            broker_account_id: "DHAN-FNO-01".to_string(),
            primary_broker: BrokerId::Dhan,
        },
        PolicySet::default_constitution(),
        cert_cache,
        shm.region(),
        rules,
        span,
    )
    .map_err(|e| AppError::Config(format!("Kernel::new failed: {e}")))?;

    let (mut kernel_end, _shell_end) = create_engine_rings();
    let engine_pid = std::process::id();
    let mut hb_seq = 0_u64;
    let mut tick_interval = tokio::time::interval(Duration::from_millis(10));
    let shutdown = shutdown_signal("tf-trading-engine".to_string());
    tokio::pin!(shutdown);

    tracing::info!(
        pid = engine_pid,
        db_max_conns = cfg.db_pool_max_connections,
        "tf-trading-engine P-core kernel loop armed"
    );

    loop {
        tokio::select! {
            _ = &mut shutdown => {
                mark_clean_shutdown(&shm);
                tracing::info!("tf-trading-engine wrote ENGINE_STATE_SHUTDOWN_CLEAN=3 and exited cleanly");
                break;
            }
            _ = tick_interval.tick() => {
                hb_seq = hb_seq.saturating_add(1);
                shm.write_engine_heartbeat(engine_pid, hb_seq, monotonic_now_ns());
                while let Ok(ev) = kernel_end.inbound_rx.inner.pop() {
                    let cmds = kernel.dispatch_noop(shm.region(), ev);
                    for cmd in cmds {
                        let _ = kernel_end.persist_tx.inner.push(cmd);
                    }
                }
            }
        }
    }
    Ok(())
}
