#![forbid(unsafe_code)]
//! `tf-trading-engine` library surface exposing 4× `128 B`-aligned SPSC rings, bounded `5_000 µs`
//! ML inference bridge, RFC 4330 SNTP clock-skew probe, and SHM clean-shutdown guard (`tf-p2-f4-t6`).

/// Pure-Rust RFC 4330 SNTP v4 clock-skew probe (`tf-p2-f12-t6`).
pub mod clock_probe;
/// `5_000 µs` bounded ML inference WAL event bridge (`tf-p2-f4-t6`).
pub mod ml_client;
/// 4× `128 B`-aligned `rtrb` SPSC ring buffers (`tf-p2-f4-t6`).
pub mod rings;

use core::sync::atomic::Ordering;
use tf_shm::{ENGINE_STATE_SHUTDOWN_CLEAN, ShmKillLatch};

/// Hard maximum PostgreSQL pool connections permitted for `tf-trading-engine` (`DB_POOL_MAX_CONNECTIONS=8`).
pub const MAX_TRADING_ENGINE_DB_CONNECTIONS: u32 = 8;

/// Clamp `db_pool_max_connections` to `<= 8` for the async shell pool (`tf-p2-f4-t6`).
#[must_use]
pub const fn clamp_engine_db_pool_max(configured: u32) -> u32 {
    if configured == 0 || configured > MAX_TRADING_ENGINE_DB_CONNECTIONS {
        MAX_TRADING_ENGINE_DB_CONNECTIONS
    } else {
        configured
    }
}

/// Write `ENGINE_STATE_SHUTDOWN_CLEAN = 3` into `WatchdogShmRegion` so `tf-watchdog` recognizes
/// intentional post-close shutdown instead of triggering false-positive crash flattening.
pub fn mark_clean_shutdown(shm: &ShmKillLatch) {
    shm.region()
        .engine
        .engine_state
        .store(ENGINE_STATE_SHUTDOWN_CLEAN, Ordering::Release);
}

#[derive(Debug, sea_orm::FromQueryResult)]
struct CertRow {
    canonical_payload: Vec<u8>,
    ed25519_signature: Vec<u8>,
}

/// Load and strictly verify active `TRUEFILL-CERT-V1` certificates from PostgreSQL into a
/// zero-allocation `< 200 ns` [`tf_governance::cert_cache::CertCache`]. Fails closed if any active
/// certificate fails Ed25519 `verify_strict()`.
pub async fn load_verified_cert_cache_from_db(
    db: &app_pools::DbPool,
    verifying_keys: std::collections::BTreeMap<u32, tf_governance::ed25519_dalek::VerifyingKey>,
) -> app_core::AppResult<tf_governance::cert_cache::CertCache> {
    use sea_orm::{FromQueryResult as _, Statement};
    use tf_governance::cert::{CERT_CANONICAL_LEN, CERT_SIGNATURE_LEN};

    let backend = db.conn().get_database_backend();
    let mut cache = tf_governance::cert_cache::CertCache::new(verifying_keys);
    let stmt = Statement::from_string(
        backend,
        r#"
        SELECT c.canonical_payload, c.ed25519_signature
        FROM promotion_certificates c
        JOIN strategy_broker_deployments d
          ON d.active_cert_id = c.cert_id
        WHERE c.expires_at > NOW()
          AND NOT EXISTS (
              SELECT 1 FROM cert_revocations r WHERE r.cert_id = c.cert_id
          )
        "#
        .to_string(),
    );
    let rows = CertRow::find_by_statement(stmt)
        .all(db.conn())
        .await
        .map_err(|e| app_core::AppError::Database(format!("cert cache load failed: {e}")))?;

    for row in rows {
        let payload: [u8; CERT_CANONICAL_LEN] =
            row.canonical_payload.as_slice().try_into().map_err(|_| {
                app_core::AppError::Internal("cert canonical payload != 283 B".into())
            })?;
        let sig: [u8; CERT_SIGNATURE_LEN] = row
            .ed25519_signature
            .as_slice()
            .try_into()
            .map_err(|_| app_core::AppError::Internal("cert signature != 64 B".into()))?;
        let outcome = cache.load_verified(&payload, &sig);
        if outcome.emit_p0_tamper || !outcome.admitted {
            return Err(app_core::AppError::Forbidden(
                "fail-closed: active promotion certificate failed Ed25519 verify_strict()".into(),
            ));
        }
    }
    Ok(cache)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_db_pool_max_8_and_clean_shutdown_state_3() {
        assert_eq!(clamp_engine_db_pool_max(0), 8);
        assert_eq!(clamp_engine_db_pool_max(4), 4);
        assert_eq!(clamp_engine_db_pool_max(25), 8);

        let name = format!("/tfeng_{:x}", std::process::id());
        let shm = ShmKillLatch::create_new(&name, true).expect("create shm");
        shm.region().engine.engine_state.store(1, Ordering::Release);
        mark_clean_shutdown(&shm);
        let (_, _, _, state) = shm.read_engine_heartbeat();
        assert_eq!(state, ENGINE_STATE_SHUTDOWN_CLEAN);
    }
}
