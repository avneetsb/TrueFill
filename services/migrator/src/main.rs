//! `migrator`: one-shot container running versioned SeaORM migrations against PostgreSQL.

use app_config::AppConfig;
use app_migrations::Migrator;
use app_pools::{DbPool, HttpClientPool};
use app_secrets::{OpenBaoClient, hydrate_config_secrets};
use sea_orm_migration::MigratorTrait;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut config = AppConfig::from_env_raw()?;
    if config.openbao_hydrate {
        let http = HttpClientPool::build(&config)?;
        let secrets = OpenBaoClient::new(&config, http);
        let _ = hydrate_config_secrets(&mut config, &secrets).await?;
    }
    config.validate()?;
    let service_name = if config.service_name == "app" {
        config.migrator_name.clone()
    } else {
        config.service_name.clone()
    };
    let _log_guard = app_telemetry::init(&service_name, &config)?;

    let db = DbPool::connect(&config).await?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => {
            tracing::info!("applying database migrations");
            Migrator::up(db.conn(), None).await?;
            tracing::info!("database migrations completed");
        }
        [flag, n] if flag == "--down" => {
            let steps: u32 = n
                .parse()
                .map_err(|e| anyhow::anyhow!("invalid --down step count '{n}': {e}"))?;
            tracing::info!(steps, "rolling back database migrations");
            Migrator::down(db.conn(), Some(steps)).await?;
            tracing::info!(steps, "database rollback completed");
        }
        [flag] if flag == "--status" => {
            Migrator::status(db.conn()).await?;
        }
        other => {
            anyhow::bail!(
                "unsupported migrator args {other:?}; expected [], [--down <N>], or [--status]"
            );
        }
    }
    Ok(())
}
