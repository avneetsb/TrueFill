#![forbid(unsafe_code)]
//! `tf-research-worker` standalone C11 Lane 3 daemon (`tf-p3-f4-t4`, `ARCH-04` isolated).

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use app_cache::{CacheStore, PooledRedisCache};
use app_core::{AppError, AppResult};
use app_http::{hydrate_and_validate_config, shutdown_signal};
use app_jobs::{JobEngine, JobRegistry, SeaOrmJobStore};
use app_llm::{LlmClient, OllamaLlmClient};
use app_pools::{AsyncTaskPool, DbPool, HttpClientPool, RedisPool};
use tf_research_worker::c04_handler::C04DiscoveryCampaignHandler;

const EX_CONFIG: u8 = 78;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!(error = %err, "tf-research-worker fatal exit");
            ExitCode::from(EX_CONFIG)
        }
    }
}

async fn run() -> AppResult<()> {
    let cfg = hydrate_and_validate_config("tf-research-worker")
        .await
        .map_err(|e| AppError::Config(e.to_string()))?;
    let _log_guard = app_telemetry::init("tf-research-worker", &cfg)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let db = DbPool::connect(&cfg).await?;
    let redis = RedisPool::connect(&cfg)?;
    let cache: Arc<dyn CacheStore> = Arc::new(PooledRedisCache::new(redis, "truefill"));
    let http = HttpClientPool::build(&cfg)?;

    let llm: Option<Arc<dyn LlmClient>> =
        if cfg.llm_provider.eq_ignore_ascii_case("ollama") && !cfg.llm_base_url.trim().is_empty() {
            Some(Arc::new(OllamaLlmClient::new(
                http,
                cfg.llm_base_url.clone(),
                cfg.llm_model.clone(),
            )))
        } else {
            None
        };

    let mut registry = JobRegistry::new();
    registry.register(Arc::new(C04DiscoveryCampaignHandler::new(cache, llm)));

    let store = Arc::new(SeaOrmJobStore::new(db));
    let async_pool = AsyncTaskPool::new(cfg.async_pool_max_concurrency.min(4));
    let engine = JobEngine::new(store, Arc::new(registry), async_pool);

    let (sched_tx, sched_rx) = tokio::sync::watch::channel(false);
    let handle = engine.spawn_scheduler(
        Duration::from_secs(5),
        2,
        Duration::from_secs(600),
        sched_rx,
    );

    tracing::info!("tf-research-worker C11 Lane 3 scheduler started (ARCH-04 isolated)");
    shutdown_signal("tf-research-worker".to_string()).await;
    let _ = sched_tx.send(true);
    let _ = handle.await;
    Ok(())
}
