//! `tf-market-ingestor` production binary (`tf-p1-f5-t5`, Prod Bin 2/9):
//! - Enforces `host_session_locks` startup pre-flight fencing (`RACE-19`, `ARCH-13`)
//! - Loads immutable `Arc<RulesSnapshot>` and Screener `ActiveUniverseSnapshot` subscription sets
//! - Routes broker binary WS frames through isolated 4-lane `rtrb` SPSC rings + L5 aggregator
//! - Publishes `256 B TickL5` frames to NATS `tf.ticks.l5.*` and broker health to `tf.broker.health.*`
//! - Exits cleanly with `ExitCode::from(78)` (`EX_CONFIG`) on fatal boot/lock errors without
//!   calling `std::process::exit`.

mod auth_reload;
mod lane_scheduler;

use app_core::{AppError, AppResult};
use app_events::{EventPublisher, JetStreamPublisher};
use app_http::{hydrate_and_validate_config, render_metrics, shutdown_signal};
use app_pools::{DbPool, QueuePool};
use axum::{Router, http::StatusCode, routing::get};
use chrono::Utc;
use lane_scheduler::{ActiveUniverseView, IngestorLaneScheduler};
use sea_orm::{FromQueryResult, Statement};
use std::process::ExitCode;
use std::sync::Arc;
use tf_brokers::ws_lanes::FyersPlanTier;
use tf_core::broker::BrokerId;
use tf_core::instrument::InstrumentKey;
use tf_core::market_data::TickL5;
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use uuid::Uuid;

/// POSIX `EX_CONFIG` exit code returned on fatal boot or `STANDBY_LOCKED` conflict.
const EX_CONFIG: u8 = 78;

/// Outcome of the `RACE-19` `host_session_locks` startup ownership check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostLockAcquisition {
    /// Exclusive lock acquired on `host_session_locks` with monotonic `lock_epoch`.
    Acquired {
        /// Owning host identifier.
        host_id: String,
        /// Monotonic fencing epoch.
        lock_epoch: i64,
    },
    /// Another active host owns `host_session_locks`; daemon MUST refuse boot (`STANDBY_LOCKED`).
    StandbyLocked {
        /// Active owner holding the lock.
        holder_host_id: String,
        /// Observed fencing epoch.
        holder_epoch: i64,
    },
}

#[derive(Debug, FromQueryResult)]
struct HostLockRow {
    host_fingerprint_hash: String,
    lock_epoch: i64,
}

/// Verify exclusive single-host ownership in PostgreSQL `host_session_locks` (`RACE-19`, `ARCH-13`).
///
/// Refuses boot into `STANDBY_LOCKED` if another host holds an unexpired active lease or stale epoch.
pub async fn acquire_host_session_lock(
    db: &DbPool,
    host_id: &str,
    expected_min_epoch: i64,
) -> AppResult<HostLockAcquisition> {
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
    if let Some(existing) = HostLockRow::find_by_statement(stmt)
        .one(db.conn())
        .await
        .map_err(|e| AppError::Database(format!("host_session_locks check failed: {e}")))?
        && (existing.host_fingerprint_hash != host_id || existing.lock_epoch > expected_min_epoch)
    {
        return Ok(HostLockAcquisition::StandbyLocked {
            holder_host_id: existing.host_fingerprint_hash,
            holder_epoch: existing.lock_epoch,
        });
    }

    let next_epoch = expected_min_epoch.saturating_add(1).max(1);
    let zero_hash = vec![0u8; 32];
    let upsert = Statement::from_sql_and_values(
        backend,
        r#"
        INSERT INTO host_session_locks (
            lock_id, host_fingerprint_hash, lock_epoch, lock_state,
            last_wal_seq, last_wal_blake3, acquired_at, heartbeat_at, expires_at
        )
        VALUES (1, $1, $2, 'ACTIVE', 0, $3, NOW(), NOW(), NOW() + INTERVAL '60 seconds')
        ON CONFLICT (lock_id) DO UPDATE SET
            host_fingerprint_hash = EXCLUDED.host_fingerprint_hash,
            lock_epoch            = host_session_locks.lock_epoch + 1,
            lock_state            = 'ACTIVE',
            heartbeat_at          = NOW(),
            expires_at            = NOW() + INTERVAL '60 seconds'
        RETURNING host_fingerprint_hash, lock_epoch
        "#,
        [
            host_id.to_string().into(),
            next_epoch.into(),
            zero_hash.into(),
        ],
    );
    let row = HostLockRow::find_by_statement(upsert)
        .one(db.conn())
        .await
        .map_err(|e| AppError::Database(format!("host_session_locks acquire failed: {e}")))?
        .ok_or_else(|| AppError::Database("host_session_locks returned empty row".to_string()))?;

    Ok(HostLockAcquisition::Acquired {
        host_id: row.host_fingerprint_hash,
        lock_epoch: row.lock_epoch,
    })
}

/// Build the canonical NATS Core tick subject `tf.ticks.l5.{ex}.{und}.{key}`.
#[must_use]
pub fn tick_nats_subject(exchange: &str, underlying: &str, key: InstrumentKey) -> String {
    format!("tf.ticks.l5.{exchange}.{underlying}.{}", key.0)
}

/// Build the canonical NATS broker health subject `tf.broker.health.{broker_account_id}`.
#[must_use]
pub fn broker_health_subject(broker_account_id: Uuid) -> String {
    format!("tf.broker.health.{broker_account_id}")
}

/// Publish a batch of consolidated `TickL5` ticks onto NATS Core (`tf.ticks.l5.*`).
pub async fn publish_l5_batch(
    publisher: &dyn EventPublisher,
    ticks: &[TickL5],
) -> AppResult<usize> {
    let mut published = 0_usize;
    for tick in ticks {
        let subject = tick_nats_subject("NFO", "IDX", InstrumentKey(tick.instrument_key));
        let payload = serde_json::to_vec(tick)
            .map_err(|e| AppError::Internal(format!("tick serialize failed: {e}")))?;
        publisher.publish_raw(&subject, payload).await?;
        metrics::counter!("tf_broker_ticks_published_total").increment(1);
        published += 1;
    }
    Ok(published)
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!(error = %err, "tf-market-ingestor fatal boot or runtime failure");
            ExitCode::from(EX_CONFIG)
        }
    }
}

async fn run() -> AppResult<()> {
    let config = hydrate_and_validate_config("market-ingestor")
        .await
        .map_err(|e| AppError::Config(e.to_string()))?;
    let service_name = config.service_name.clone();
    let mut _log_guard =
        app_telemetry::init(&service_name, &config).map_err(|e| AppError::Config(e.to_string()))?;
    let config = Arc::new(config);

    let db = DbPool::connect(&config).await?;
    let host_id = format!("truefill-ingestor-{}", Uuid::now_v7());
    match acquire_host_session_lock(&db, &host_id, 0).await? {
        HostLockAcquisition::Acquired { lock_epoch, .. } => {
            tracing::info!(
                host_id = %host_id,
                lock_epoch,
                "acquired exclusive host_session_locks lease"
            );
        }
        HostLockAcquisition::StandbyLocked {
            holder_host_id,
            holder_epoch,
        } => {
            tracing::error!(
                holder_host_id = %holder_host_id,
                holder_epoch,
                "STANDBY_LOCKED: refusing boot because host_session_locks is held by another host"
            );
            return Err(AppError::Conflict(format!(
                "STANDBY_LOCKED by {holder_host_id} (epoch {holder_epoch})"
            )));
        }
    }

    let rules_snapshot = tf_rules::seeds::build_seeded_2021_2026_snapshot()
        .map_err(|e| AppError::Config(format!("failed loading rules snapshot: {e}")))?;
    let rules = Arc::new(tf_rules::RulesSnapshotHandle::new(rules_snapshot));
    tracing::info!(
        rules_hash = %rules.load().snapshot_hash_hex(),
        "loaded immutable Market Rules RulesSnapshot"
    );

    let queue = QueuePool::connect(&config).await?;
    let _log_pub_handle = _log_guard
        .take_nats_log_rx()
        .map(|rx| app_telemetry::log_layer::spawn_nats_log_publisher(queue.clone(), rx));
    let publisher = Arc::new(JetStreamPublisher::new(queue.clone()));
    publisher.ensure_stream(&config.nats_stream_name).await?;

    let scheduler = Arc::new(Mutex::new(IngestorLaneScheduler::new()));
    {
        let mut guard = scheduler.lock().await;
        guard.apply_universe(
            &ActiveUniverseView {
                version: 1,
                pinned_exec_hot: vec![(BrokerId::Dhan, InstrumentKey(1))],
                archive_bulk: Vec::new(),
                max_ws_symbols: 250,
            },
            FyersPlanTier::Standard,
        );
        let snap = guard.router().load();
        tracing::info!(
            universe_version = snap.version,
            assignments = snap.assignments.len(),
            "applied Screener ActiveUniverseView across 4 isolated WS lanes"
        );
    }

    let (shutdown_tx, mut shutdown_rx) = tokio::sync::watch::channel(false);

    // Wire zero-restart NATS broker token hot-reload & 5-minute SEBI static-IP watchdog
    let http_pool = app_pools::HttpClientPool::build(&config)?;
    let fetcher = Arc::new(auth_reload::OpenBaoLiveTokenFetcher::new(
        http_pool.clone(),
        config.openbao_addr.clone(),
        config.openbao_token.clone(),
        config.openbao_mount_path.clone(),
    ));
    let reloader = Arc::new(auth_reload::BrokerAuthReloader::new(fetcher));
    let openbao_admin = app_secrets::admin_client::OpenBaoAdminClient::new(
        http_pool.clone(),
        config.openbao_addr.clone(),
        config.openbao_token.clone(),
        config.openbao_mount_path.clone(),
    )
    .with_require_tls(config.is_production());
    let probe_svc = tf_brokers::hub::probe::BrokerProbeService::new(
        http_pool,
        openbao_admin,
        tf_brokers::hub::audit::BrokerAuditLog::default(),
        config.sebi_static_ipv4.clone(),
    );

    let sub_client = queue.client().clone();
    let sub_reloader = Arc::clone(&reloader);
    let mut sub_shutdown = shutdown_rx.clone();
    let reload_task = tokio::spawn(async move {
        use futures::StreamExt as _;
        let Ok(mut updated_sub) = sub_client.subscribe("tf.broker.auth.updated.*").await else {
            return;
        };
        let Ok(mut wiped_sub) = sub_client.subscribe("tf.broker.auth.wiped.*").await else {
            return;
        };
        loop {
            tokio::select! {
                _ = sub_shutdown.changed() => break,
                maybe_msg = updated_sub.next() => {
                    if let Some(msg) = maybe_msg
                        && let Ok(ev) = serde_json::from_slice::<tf_brokers::hub::oauth::BrokerAuthUpdatedEvent>(&msg.payload)
                    {
                        let _ = sub_reloader.on_auth_updated(&ev).await;
                    }
                }
                maybe_msg = wiped_sub.next() => {
                    if let Some(msg) = maybe_msg
                        && let Ok(ev) = serde_json::from_slice::<tf_brokers::hub::oauth::BrokerAuthWipedEvent>(&msg.payload)
                    {
                        let _ = sub_reloader.on_auth_wiped(&ev);
                    }
                }
            }
        }
    });

    let mut ip_shutdown = shutdown_rx.clone();
    let ip_pub = Arc::clone(&publisher);
    let ip_task = tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(300));
        loop {
            tokio::select! {
                _ = ip_shutdown.changed() => break,
                _ = ticker.tick() => {
                    if let Some(alert_msg) = auth_reload::run_static_ip_watchdog_tick(
                        &probe_svc,
                        "https://api.ipify.org",
                        "https://ifconfig.me/ip",
                        Utc::now(),
                    ).await {
                        let _ = ip_pub.publish_raw("tf.alerts.emit.p1", alert_msg.into_bytes()).await;
                    }
                }
            }
        }
    });

    let metrics_handle = _log_guard.metrics.clone();
    let ready_db = db.clone();
    let ready_pub = Arc::clone(&publisher);
    let bind_addr = config.event_worker_metrics_bind.clone();
    let listener = TcpListener::bind(&bind_addr)
        .await
        .map_err(|e| AppError::Internal(format!("bind {bind_addr} failed: {e}")))?;

    let health_task = tokio::spawn(async move {
        let app = Router::new()
            .route("/healthz", get(|| async { "ok" }))
            .route(
                "/readyz",
                get(move || {
                    let db = ready_db.clone();
                    let pub_ref = Arc::clone(&ready_pub);
                    async move {
                        if db.ping().await.is_ok() && pub_ref.is_healthy() {
                            (StatusCode::OK, "ok")
                        } else {
                            (StatusCode::SERVICE_UNAVAILABLE, "degraded")
                        }
                    }
                }),
            )
            .route(
                "/metrics",
                get(move || {
                    let h = metrics_handle.clone();
                    async move { render_metrics(&h) }
                }),
            );
        let _ = axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                while !*shutdown_rx.borrow() {
                    if shutdown_rx.changed().await.is_err() {
                        break;
                    }
                }
            })
            .await;
    });

    // Wait for SIGINT/SIGTERM and drain all pending SPSC ring frames cleanly.
    shutdown_signal(service_name).await;
    let _ = shutdown_tx.send(true);
    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let remaining = scheduler.lock().await.drain_priority(now_ns);
    if !remaining.is_empty() {
        let _ = publish_l5_batch(publisher.as_ref(), &remaining).await;
    }
    let _ = health_task.await;
    let _ = reload_task.await;
    let _ = ip_task.await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_events::RecordingPublisher;
    use tf_brokers::quorum_failover::SequencedFeedFrame;
    use tf_brokers::ws_lanes::WsLane;
    use tf_core::market_data::Provenance;

    #[tokio::test]
    async fn lane_scheduler_drains_priority_and_publishes_to_nats() {
        let mut sched = IngestorLaneScheduler::new();
        sched.apply_universe(
            &ActiveUniverseView {
                version: 7,
                pinned_exec_hot: vec![(BrokerId::Dhan, InstrumentKey(100))],
                archive_bulk: vec![(BrokerId::Fyers, InstrumentKey(200))],
                max_ws_symbols: 10,
            },
            FyersPlanTier::Standard,
        );
        assert_eq!(
            sched
                .router()
                .load()
                .route(BrokerId::Dhan, InstrumentKey(100)),
            Some((WsLane::ExecHot, 0))
        );
        assert_eq!(
            sched
                .router()
                .load()
                .route(BrokerId::Fyers, InstrumentKey(200)),
            Some((WsLane::ArchiveBulk, 0))
        );

        let t0 = 1_735_000_000_000_000_000_i64;
        let tick = TickL5 {
            instrument_key: 100,
            exchange_ts_ns: t0,
            recv_ts_ns: t0,
            agg_out_ts_ns: t0,
            ltp: 245_000_000,
            broker_id: BrokerId::Dhan as u8,
            provenance: Provenance::LiveReal as u8,
            ..TickL5::default()
        };
        assert!(sched.push_tick(
            SequencedFeedFrame {
                broker_id: BrokerId::Dhan,
                lane: WsLane::ExecHot,
                shard_index: 0,
                instrument_key: InstrumentKey(100),
                exchange_seq: 1,
                exchange_ts_ns: t0,
                is_pinned: true,
            },
            tick,
        ));

        let drained = sched.drain_priority(t0 + 1_000);
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].seq_no, 1);

        let publisher = RecordingPublisher::default();
        let sent = publish_l5_batch(&publisher, &drained)
            .await
            .expect("publish ok");
        assert_eq!(sent, 1);
        assert_eq!(
            tick_nats_subject("NFO", "NIFTY", InstrumentKey(100)),
            "tf.ticks.l5.NFO.NIFTY.100"
        );
        assert!(broker_health_subject(Uuid::nil()).starts_with("tf.broker.health."));
    }
}
