//! C12 `wiremock 0.6.5` integration tests proving `< 5 s` `P0` failover across
//! `Telegram -> PwaPush -> Ntfy -> EmailSmtp`, `P3` quiet-hours digest buffering, and zero
//! leaked secrets across all 8 `SCRUB-01..08` classes in persisted records and HTTP bodies.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use app_config::AppConfig;
use app_core::SecretString;
use app_notify::channels::{
    HttpNtfyAdapter, HttpPwaPushAdapter, HttpTelegramAdapter, LoopbackEmailAdapter,
};
use app_notify::dispatcher::{
    C12Dispatcher, C12Severity, DeliveryChannel, DeliveryStatus, DispatcherConfig,
    InMemoryNotificationStore, ScrubbedAlert,
};
use app_pools::HttpClientPool;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn test_http() -> HttpClientPool {
    let cfg = AppConfig::for_tests();
    HttpClientPool::build(&cfg).expect("http pool")
}

#[tokio::test]
async fn scenario_1_telegram_500_fails_over_to_pwa_under_5s() {
    let tg_server = MockServer::start().await;
    let pwa_server = MockServer::start().await;
    let ntfy_server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/sendMessage"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&tg_server)
        .await;
    Mock::given(method("POST"))
        .and(path("/push"))
        .respond_with(ResponseTemplate::new(200).insert_header("x-message-id", "pwa-msg-1"))
        .mount(&pwa_server)
        .await;

    let http = test_http();
    let store = Arc::new(InMemoryNotificationStore::default());
    let email = Arc::new(LoopbackEmailAdapter::new("owner@truefill.local"));
    let dispatcher = C12Dispatcher::new(
        store.clone(),
        vec![
            Arc::new(
                HttpTelegramAdapter::new(
                    http.clone(),
                    tg_server.uri(),
                    SecretString::new(
                        ["123456789", ":", "AAFakeTelegramBotSecretToken1234567"].concat(),
                    ),
                    77_001,
                )
                .with_loopback_for_tests(),
            ),
            Arc::new(
                HttpPwaPushAdapter::new(http.clone(), format!("{}/push", pwa_server.uri()), None)
                    .with_loopback_for_tests(),
            ),
            Arc::new(
                HttpNtfyAdapter::new(http, format!("{}/topic", ntfy_server.uri()))
                    .with_loopback_for_tests(),
            ),
            email,
        ],
        DispatcherConfig::default(),
    );

    let start = Instant::now();
    let alert = ScrubbedAlert::from_raw(
        "C01_ALL_FEEDS_DOWN_OPEN_POS",
        "C01",
        C12Severity::P0,
        None,
        true,
        "All market data feeds down",
        "Open position detected with zero active market feeds",
    );
    let report = dispatcher.dispatch(alert, true).await.expect("dispatch ok");

    assert!(
        start.elapsed() < Duration::from_secs(5),
        "failover took {:?}",
        start.elapsed()
    );
    assert_eq!(report.delivered_channel, Some(DeliveryChannel::PwaPush));

    let deliveries = store.deliveries().await;
    assert_eq!(deliveries.len(), 2);
    assert_eq!(deliveries[0].channel, DeliveryChannel::Telegram);
    assert_eq!(deliveries[0].status, DeliveryStatus::HttpError);
    assert!(!deliveries[0].is_failover);
    assert_eq!(deliveries[1].channel, DeliveryChannel::PwaPush);
    assert_eq!(deliveries[1].status, DeliveryStatus::Sent);
    assert!(deliveries[1].is_failover);
}

#[tokio::test]
async fn scenario_2_telegram_timeout_and_pwa_500_fail_over_to_ntfy_under_5s() {
    let tg_server = MockServer::start().await;
    let pwa_server = MockServer::start().await;
    let ntfy_server = MockServer::start().await;

    // Telegram stalls past primary timeout (3000 ms); PWA fails with HTTP 500; ntfy succeeds immediately.
    Mock::given(method("POST"))
        .and(path("/sendMessage"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_millis(3_500)))
        .mount(&tg_server)
        .await;
    Mock::given(method("POST"))
        .and(path("/push"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&pwa_server)
        .await;
    Mock::given(method("POST"))
        .and(path("/truefill-alerts"))
        .respond_with(ResponseTemplate::new(200).insert_header("x-message-id", "ntfy-42"))
        .mount(&ntfy_server)
        .await;

    let http = test_http();
    let store = Arc::new(InMemoryNotificationStore::default());
    let dispatcher = C12Dispatcher::new(
        store.clone(),
        vec![
            Arc::new(
                HttpTelegramAdapter::new(
                    http.clone(),
                    tg_server.uri(),
                    SecretString::new(
                        ["123456789", ":", "AAFakeTelegramBotSecretToken1234567"].concat(),
                    ),
                    77_001,
                )
                .with_loopback_for_tests(),
            ),
            Arc::new(
                HttpPwaPushAdapter::new(http.clone(), format!("{}/push", pwa_server.uri()), None)
                    .with_loopback_for_tests(),
            ),
            Arc::new(
                HttpNtfyAdapter::new(http, format!("{}/truefill-alerts", ntfy_server.uri()))
                    .with_loopback_for_tests(),
            ),
            Arc::new(LoopbackEmailAdapter::new("owner@truefill.local")),
        ],
        DispatcherConfig::default(),
    );

    let start = Instant::now();
    let alert = ScrubbedAlert::from_raw(
        "C19_KILL_SWITCH_TRIPPED",
        "C19",
        C12Severity::P0,
        None,
        true,
        "Kill switch tripped",
        "GLOBAL FLATTEN_ALL triggered",
    );
    let report = dispatcher.dispatch(alert, true).await.expect("dispatch ok");
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_secs(5),
        "3-stage P0 failover took {elapsed:?} (>= 5 s SLA)"
    );
    assert_eq!(report.delivered_channel, Some(DeliveryChannel::Ntfy));

    let deliveries = store.deliveries().await;
    assert_eq!(deliveries.len(), 3);
    assert_eq!(deliveries[0].status, DeliveryStatus::Timeout);
    assert_eq!(deliveries[1].status, DeliveryStatus::HttpError);
    assert_eq!(deliveries[2].channel, DeliveryChannel::Ntfy);
    assert_eq!(deliveries[2].status, DeliveryStatus::Sent);
}

#[tokio::test]
async fn scenario_3_p3_quiet_hours_buffered_and_zero_secrets_leak_across_all_8_classes() {
    let tg_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/sendMessage"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&tg_server)
        .await;

    let http = test_http();
    let store = Arc::new(InMemoryNotificationStore::default());
    let dispatcher = C12Dispatcher::new(
        store.clone(),
        vec![Arc::new(
            HttpTelegramAdapter::new(
                http,
                tg_server.uri(),
                SecretString::new(
                    ["123456789", ":", "AAFakeTelegramBotSecretToken1234567"].concat(),
                ),
                77_001,
            )
            .with_loopback_for_tests(),
        )],
        DispatcherConfig::default(),
    );

    // 1. P3 alert during quiet hours stays buffered with 0 HTTP requests.
    let p3 = ScrubbedAlert::from_raw(
        "C17_AUTOFACTORY_OVERNIGHT_SUMMARY",
        "C17",
        C12Severity::P3,
        None,
        false,
        "Overnight summary",
        "3 strategies survived gauntlet",
    );
    let p3_rep = dispatcher.dispatch(p3, true).await.expect("p3 buffered");
    assert!(p3_rep.buffered_for_digest);
    assert!(
        tg_server
            .received_requests()
            .await
            .expect("reqs")
            .is_empty()
    );
    assert_eq!(store.digest_entries().await.len(), 1);
    assert_eq!(
        store.digest_entries().await[0].digest_bucket,
        "MORNING_DEFERRED"
    );

    // 2. P0 alert packed with all 8 secret classes -> 0 raw secrets survive in store OR HTTP body.
    let canary_probes = [
        "SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c",
        "CAESIJ4FakeOpenBaoServiceToken1234567890",
        "AAFakeTelegramBotSecretToken1234567",
        "dhan_ultra_secret_99887766",
        "JBSWY3DPEHPK3PXPJBSWY3DP",
        "482910",
        "IFakeEd25519KeyMaterialHere9999",
        "ABCDE1234F",
    ];
    let hostile_payload = [
        "Authorization: Bearer ",
        "eyJhbGciOiJIUzI1NiJ9",
        ".",
        "eyJzdWIiOiJvd25lciJ9",
        ".",
        "SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c ",
        "vault=",
        "hvs",
        ".CAESIJ4FakeOpenBaoServiceToken1234567890 ",
        "tg=",
        "bot123456789",
        ":",
        "AAFakeTelegramBotSecretToken1234567 ",
        "api_secret=dhan_ultra_secret_99887766 ",
        "totp_seed=JBSWY3DPEHPK3PXPJBSWY3DP ",
        "mpin=482910 ",
        "-----BEGIN ",
        "PRIVATE KEY-----\nMC4CAQAwBQYDK2VwBCIEIFakeEd25519KeyMaterialHere9999\n-----END ",
        "PRIVATE KEY----- ",
        "pan=ABCDE1234F",
    ]
    .concat();
    let p0 = ScrubbedAlert::from_raw(
        "C01_AUTH_FAIL_PRE_0905",
        "C01",
        C12Severity::P0,
        None,
        true,
        "Auth failure with raw trace",
        &hostile_payload,
    );
    let p0_rep = dispatcher.dispatch(p0, false).await.expect("p0 ok");
    assert_eq!(p0_rep.delivered_channel, Some(DeliveryChannel::Telegram));

    // Check persisted notification rows.
    let rows = store.notifications().await;
    let persisted = rows
        .iter()
        .find(|r| r.notif_id == p0_rep.notif_id)
        .expect("persisted row");
    let persisted_text = format!(
        "{} {}",
        persisted.title_redacted.as_str(),
        persisted.body_md_redacted.as_str()
    );

    // Check captured wiremock outbound HTTP request body.
    let reqs = tg_server.received_requests().await.expect("reqs");
    assert_eq!(reqs.len(), 1);
    let http_body = String::from_utf8_lossy(&reqs[0].body);

    for (idx, probe) in canary_probes.iter().enumerate() {
        assert!(
            !persisted_text.contains(probe),
            "canary probe index {idx} survived in persisted notifications row"
        );
        assert!(
            !http_body.contains(probe),
            "canary probe index {idx} survived in outbound Telegram HTTP request"
        );
    }
}
