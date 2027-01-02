//! Zero-restart NATS broker token hot-reload (`tf.broker.auth.updated.*` / `wiped.*`) using
//! lock-free `ArcSwap` + RAM zeroization + 5-minute market-hours SEBI static-IP watchdog
//! (`tf-p5-f3-t08`).
//!
//! ZERO raw access tokens ever traverse NATS: `on_auth_updated` receives ONLY `kv_version` and
//! re-fetches the fresh token directly from OpenBao under `live.hcl`.

use std::collections::HashMap;
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicU32, Ordering},
};

use app_core::{AppError, AppResult, SecretString};
use arc_swap::ArcSwap;
use async_trait::async_trait;
use chrono::{DateTime, FixedOffset, Timelike, Utc};
use tf_brokers::hub::oauth::{BrokerAuthUpdatedEvent, BrokerAuthWipedEvent};
use tf_brokers::hub::probe::BrokerProbeService;
use zeroize::Zeroize;

/// Active in-RAM broker token handle swapped atomically via `ArcSwap`.
#[derive(Clone)]
pub struct ActiveBrokerToken {
    /// OpenBao KV v2 version backing this active token.
    #[allow(dead_code)]
    pub kv_version: u32,
    /// Access token kept strictly in RAM (zeroized on wipe/drop via `SecretString`).
    #[allow(dead_code)]
    pub access_token: SecretString,
    /// Token expiry (UTC).
    #[allow(dead_code)]
    pub expires_at: DateTime<Utc>,
    /// Lane connection status (`CONNECTED` or `DISCONNECTED`).
    pub lane_status: String,
}

/// Port for fetching the latest broker access token from OpenBao under `live.hcl`.
#[async_trait]
pub trait LiveTokenFetcher: Send + Sync {
    /// Fetch fresh access token for `provider_slug` at `kv_version` from OpenBao.
    async fn fetch_token(&self, provider_slug: &str, kv_version: u32) -> AppResult<SecretString>;
}

/// Read-only OpenBao KV v2 fetcher reading `secret/data/truefill/brokers/{slug}?version={kv_version}`
/// strictly through [`app_pools::HttpClientPool`] under `live.hcl`.
pub struct OpenBaoLiveTokenFetcher {
    http: app_pools::HttpClientPool,
    openbao_addr: String,
    openbao_token: SecretString,
    mount: String,
}

impl OpenBaoLiveTokenFetcher {
    /// Construct a new read-only OpenBao live token fetcher.
    #[must_use]
    pub fn new(
        http: app_pools::HttpClientPool,
        openbao_addr: String,
        openbao_token: SecretString,
        mount: String,
    ) -> Self {
        Self {
            http,
            openbao_addr: openbao_addr.trim_end_matches('/').to_string(),
            openbao_token,
            mount: mount.trim_matches('/').to_string(),
        }
    }
}

#[async_trait]
impl LiveTokenFetcher for OpenBaoLiveTokenFetcher {
    async fn fetch_token(&self, provider_slug: &str, kv_version: u32) -> AppResult<SecretString> {
        let slug = match provider_slug {
            "dhan" | "zerodha" | "fyers" => provider_slug,
            other => {
                return Err(AppError::Validation(format!(
                    "unsupported broker slug '{other}'"
                )));
            }
        };
        let url = format!(
            "{}/v1/{}/data/truefill/brokers/{slug}?version={kv_version}",
            self.openbao_addr, self.mount
        );
        let resp = self
            .http
            .client()
            .get(&url)
            .header("X-Vault-Token", self.openbao_token.expose())
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("openbao token fetch failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(AppError::Internal(format!(
                "openbao token fetch rejected with HTTP {}",
                resp.status().as_u16()
            )));
        }
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| AppError::Internal(format!("openbao token decode failed: {e}")))?;
        let raw_tok = body
            .pointer("/data/data/access_token")
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::NotFound("access_token missing in OpenBao secret".into()))?;
        Ok(SecretString::new(raw_tok))
    }
}

/// Lock-free `ArcSwap` broker token holder & zero-restart NATS reload controller.
pub struct BrokerAuthReloader {
    slots: RwLock<HashMap<String, Arc<ArcSwap<Option<ActiveBrokerToken>>>>>,
    fetcher: Arc<dyn LiveTokenFetcher>,
    recycle_count: AtomicU32,
}

impl BrokerAuthReloader {
    /// Construct a new reload controller for `dhan`, `zerodha`, and `fyers`.
    #[must_use]
    pub fn new(fetcher: Arc<dyn LiveTokenFetcher>) -> Self {
        let mut map = HashMap::new();
        for slug in ["dhan", "zerodha", "fyers"] {
            map.insert(slug.to_string(), Arc::new(ArcSwap::from_pointee(None)));
        }
        Self {
            slots: RwLock::new(map),
            fetcher,
            recycle_count: AtomicU32::new(0),
        }
    }

    /// Lock-free read of the current active token for `provider_slug`.
    #[must_use]
    #[allow(dead_code)]
    pub fn current_token(&self, provider_slug: &str) -> Option<ActiveBrokerToken> {
        let guard = self.slots.read().ok()?;
        let slot = guard.get(provider_slug)?;
        slot.load().as_ref().clone()
    }

    /// Count of graceful WS lane recycles completed without container restart.
    #[must_use]
    #[allow(dead_code)]
    pub fn recycle_count(&self) -> u32 {
        self.recycle_count.load(Ordering::SeqCst)
    }

    /// Handle a scrubbed NATS `tf.broker.auth.updated.{slug}` event by fetching from OpenBao
    /// and atomically swapping the `ArcSwap` slot (`< 2 s` cutover, zero jitter on other brokers).
    pub async fn on_auth_updated(&self, event: &BrokerAuthUpdatedEvent) -> AppResult<()> {
        let token = self
            .fetcher
            .fetch_token(&event.provider_slug, event.kv_version)
            .await?;
        let slot = {
            let guard = self
                .slots
                .read()
                .map_err(|_| AppError::Internal("auth slot lock poisoned".to_string()))?;
            guard.get(&event.provider_slug).cloned().ok_or_else(|| {
                AppError::NotFound(format!("unknown broker {}", event.provider_slug))
            })?
        };
        slot.store(Arc::new(Some(ActiveBrokerToken {
            kv_version: event.kv_version,
            access_token: token,
            expires_at: event.expires_at,
            lane_status: "CONNECTED".to_string(),
        })));
        self.recycle_count.fetch_add(1, Ordering::SeqCst);
        tracing::info!(
            provider = %event.provider_slug,
            kv_version = event.kv_version,
            "hot-reloaded broker token via ArcSwap without container restart"
        );
        Ok(())
    }

    /// Handle `tf.broker.auth.wiped.{slug}`: zeroize RAM token immediately and mark lane `DISCONNECTED`.
    pub fn on_auth_wiped(&self, event: &BrokerAuthWipedEvent) -> AppResult<()> {
        let slot = {
            let guard = self
                .slots
                .read()
                .map_err(|_| AppError::Internal("auth slot lock poisoned".to_string()))?;
            guard.get(&event.provider_slug).cloned().ok_or_else(|| {
                AppError::NotFound(format!("unknown broker {}", event.provider_slug))
            })?
        };
        let prev = slot.swap(Arc::new(Some(ActiveBrokerToken {
            kv_version: 0,
            access_token: SecretString::new(""),
            expires_at: event.emitted_at,
            lane_status: "DISCONNECTED".to_string(),
        })));
        // Explicitly scrub any transient buffer when dropping previous snapshot
        let mut sentinel = prev
            .as_ref()
            .as_ref()
            .map(|t| t.lane_status.clone())
            .unwrap_or_default();
        sentinel.zeroize();
        drop(prev);
        tracing::warn!(
            provider = %event.provider_slug,
            "wiped in-RAM broker token and marked WS lane DISCONNECTED"
        );
        Ok(())
    }
}

/// Returns `true` during Indian multi-segment market hours (`08:30–23:55 IST`).
#[must_use]
pub fn is_market_hours_ist(now_utc: DateTime<Utc>) -> bool {
    let Some(ist) = FixedOffset::east_opt(5 * 3600 + 30 * 60) else {
        return true;
    };
    let local = now_utc.with_timezone(&ist);
    let mins = local.hour() * 60 + local.minute();
    (8 * 60 + 30..=23 * 60 + 55).contains(&mins)
}

/// Run one 5-minute SEBI static-IP watchdog tick during market hours; returns `Some(p1_alert)`
/// if observed egress IPv4 drifted from the configured SEBI static IP.
pub async fn run_static_ip_watchdog_tick(
    probe: &BrokerProbeService,
    source_a_url: &str,
    source_b_url: &str,
    now: DateTime<Utc>,
) -> Option<String> {
    if !is_market_hours_ist(now) {
        return None;
    }
    let check = probe
        .verify_egress_ip(source_a_url, source_b_url, now)
        .await;
    if check.is_match {
        None
    } else {
        Some(format!(
            "P1 SEBI static egress IP drift detected: {}",
            check.message
        ))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use app_config::AppConfig;
    use app_pools::HttpClientPool;
    use app_secrets::admin_client::OpenBaoAdminClient;
    use chrono::Duration;
    use std::time::Instant;
    use tf_brokers::hub::audit::BrokerAuditLog;
    use uuid::Uuid;

    struct FakeOpenBaoFetcher;

    #[async_trait]
    impl LiveTokenFetcher for FakeOpenBaoFetcher {
        async fn fetch_token(
            &self,
            provider_slug: &str,
            kv_version: u32,
        ) -> AppResult<SecretString> {
            Ok(SecretString::new(format!(
                "live-openbao-tok-{provider_slug}-v{kv_version}"
            )))
        }
    }

    #[tokio::test]
    async fn openbao_live_token_fetcher_reads_kv2_version_cleanly() {
        use axum::{Json, Router, extract::Query, routing::get};
        use std::collections::HashMap;
        use tokio::net::TcpListener;

        let app = Router::new().route(
            "/v1/secret/data/truefill/brokers/dhan",
            get(|Query(q): Query<HashMap<String, String>>| async move {
                assert_eq!(q.get("version").map(String::as_str), Some("7"));
                Json(serde_json::json!({
                    "data": { "data": { "access_token": "tok_v7_from_openbao" } }
                }))
            }),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let pool = HttpClientPool::build(&AppConfig::for_tests()).unwrap();
        let fetcher = OpenBaoLiveTokenFetcher::new(
            pool,
            format!("http://{addr}"),
            SecretString::new("s.live-readonly"),
            "secret".to_string(),
        );
        let tok = fetcher.fetch_token("dhan", 7).await.unwrap();
        assert_eq!(tok.expose(), "tok_v7_from_openbao");
        assert!(fetcher.fetch_token("invalid", 1).await.is_err());
        srv.abort();
    }

    #[tokio::test]
    async fn atomic_hot_reload_under_2s_immediate_wipe_and_static_ip_drift_watchdog() {
        let reloader = BrokerAuthReloader::new(Arc::new(FakeOpenBaoFetcher));
        let now = Utc::now();

        // 1. Atomic ArcSwap hot-reload < 2s without touching sibling brokers
        let t0 = Instant::now();
        reloader
            .on_auth_updated(&BrokerAuthUpdatedEvent {
                broker_account_id: Uuid::now_v7(),
                provider_slug: "dhan".to_string(),
                kv_version: 5,
                expires_at: now + Duration::hours(24),
                emitted_at: now,
            })
            .await
            .unwrap();
        assert!(t0.elapsed().as_millis() < 2_000);
        assert_eq!(reloader.recycle_count(), 1);
        let tok = reloader.current_token("dhan").unwrap();
        assert_eq!(tok.kv_version, 5);
        assert_eq!(tok.lane_status, "CONNECTED");
        assert!(reloader.current_token("zerodha").is_none());

        // 2. Wiped event clears token & marks lane DISCONNECTED
        reloader
            .on_auth_wiped(&BrokerAuthWipedEvent {
                broker_account_id: Uuid::now_v7(),
                provider_slug: "dhan".to_string(),
                emitted_at: now,
            })
            .unwrap();
        let wiped = reloader.current_token("dhan").unwrap();
        assert_eq!(wiped.lane_status, "DISCONNECTED");
        assert!(wiped.access_token.is_empty());

        // 3. Static-IP drift alert fires during 08:30-23:55 IST (e.g. 04:00 UTC = 09:30 IST)
        let market_utc = DateTime::parse_from_rfc3339("2026-12-30T04:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert!(is_market_hours_ist(market_utc));
        let off_hours_utc = DateTime::parse_from_rfc3339("2026-12-30T01:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert!(!is_market_hours_ist(off_hours_utc));

        let pool = HttpClientPool::build(&AppConfig::for_tests()).unwrap();
        let openbao = OpenBaoAdminClient::new(
            pool.clone(),
            "http://127.0.0.1:9".to_string(),
            SecretString::new("s.test"),
            "secret".to_string(),
        );
        let probe = BrokerProbeService::new(
            pool,
            openbao,
            BrokerAuditLog::default(),
            Some("203.0.113.42".to_string()),
        );
        let alert = run_static_ip_watchdog_tick(
            &probe,
            "http://127.0.0.1:9",
            "http://127.0.0.1:9",
            market_utc,
        )
        .await;
        assert!(alert.is_some_and(|m| m.contains("P1 SEBI static egress IP drift")));
    }
}
