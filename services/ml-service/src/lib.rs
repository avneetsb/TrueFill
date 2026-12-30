#![forbid(unsafe_code)]
//! `ml-service`: Pure-Rust C05 strategy-conditioned ML training (`forust-ml 0.8.1` GBDT,
//! quantile MAE/MFE stops, `candle-nn 0.11.1` Metal/CPU CQL Offline RL) and shadow serving
//! with non-blocking automatic base-C04 fallback (`tf-p4-f1`, `tf-p4-f2`).

use app_config::AppConfig;
use app_core::{AppError, AppResult};

/// Shadow inference & non-blocking drift/timeout auto-fallback bridge (`tf-p4-f2-t3`).
pub mod serve;
/// Pure-Rust `forust-ml 0.8.1` & `candle-nn 0.11.1` training pipelines (`tf-p4-f1-t2`, `tf-p4-f2-t1`).
pub mod train;

/// Hard maximum PostgreSQL pool connections permitted for `ml-service` (`tf-p4-f1-t2`).
pub const ML_SERVICE_MAX_DB_CONNECTIONS: u32 = 6;

/// Enforce the `DB_POOL_MAX_CONNECTIONS <= 6` cap for `ml-service` (`C05 §6.6`).
pub fn validate_ml_service_db_pool_cap(config: &AppConfig) -> AppResult<()> {
    if config.db_pool_max_connections > ML_SERVICE_MAX_DB_CONNECTIONS {
        return Err(AppError::Validation(format!(
            "ml-service DB_POOL_MAX_CONNECTIONS={} exceeds hard ceiling {}",
            config.db_pool_max_connections, ML_SERVICE_MAX_DB_CONNECTIONS
        )));
    }
    Ok(())
}
