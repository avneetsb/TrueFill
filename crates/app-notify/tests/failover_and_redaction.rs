//! Alerting `wiremock 0.6.5` integration tests proving `< 5 s` `P0` failover across
//! `Telegram -> PwaPush -> Ntfy -> EmailSmtp`, `P3` quiet-hours digest buffering, and zero
//! leaked secrets across all 8 `SCRUB-01..08` classes in persisted records and HTTP bodies.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use app_config::AppConfig;
use app_core::SecretString;
use app_notify::channels::{
    HttpNtfyAdapter, HttpPwaPushAdapter, HttpTelegramAdapter, LoopbackEmailAdapter,
};
use app_notify::dispatcher::{
    AlertDispatcher, AlertSeverity, DeliveryChannel, DeliveryStatus, DispatcherConfig,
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
    let dispatcher = AlertDispatcher::new(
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
        "ALL_FEEDS_DOWN_OPEN_POS",
        "BROKER",
        AlertSeverity::P0,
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
    let dispatcher = AlertDispatcher::new(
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
        "KILL_SWITCH_TRIPPED",
        "KILL_SWITCH",
        AlertSeverity::P0,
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
    let dispatcher = AlertDispatcher::new(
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
        "AUTOFACTORY_OVERNIGHT_SUMMARY",
        "AUTOFACTORY",
        AlertSeverity::P3,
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
        "BROKER_AUTH_FAIL_PRE_0905",
        "BROKER",
        AlertSeverity::P0,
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

#[tokio::test]
async fn scenario_4_list_ack_all_mute_p0_conflict_routes_and_test_failover() {
    use app_notify::dispatcher::{NotificationFilter, NotificationRouteRule};

    let store = Arc::new(InMemoryNotificationStore::default());
    let dispatcher = AlertDispatcher::new(
        store.clone(),
        vec![Arc::new(LoopbackEmailAdapter::new("owner@truefill.local"))],
        DispatcherConfig::default(),
    );

    // 1. Seeded 4 default routes exist.
    let routes = dispatcher.list_routes().await.expect("routes");
    assert_eq!(routes.len(), 4);
    assert!(
        routes
            .iter()
            .any(|r| r.rule_key == "urgent_risk" && r.bypass_quiet_hours)
    );

    // 2. Dispatch P0 and P2 alerts.
    let p0_rep = dispatcher
        .dispatch(
            ScrubbedAlert::from_raw(
                "KILL_LATCH",
                "KILL_SWITCH",
                AlertSeverity::P0,
                None,
                true,
                "Emergency Stop active",
                "Trading halted safely",
            ),
            false,
        )
        .await
        .expect("p0");
    let p2_rep = dispatcher
        .dispatch(
            ScrubbedAlert::from_raw(
                "BROKER_BALANCE_SYNC",
                "BROKER",
                AlertSeverity::P2,
                None,
                false,
                "Morning funds synced",
                "All 3 brokers healthy",
            ),
            false,
        )
        .await
        .expect("p2");

    // 3. Unacked P0 CANNOT be muted; P2 CAN be muted.
    let mute_p0 = dispatcher.set_muted(p0_rep.notif_id, true).await;
    assert!(mute_p0.is_err(), "unacked P0 must reject mute");
    let mute_p2 = dispatcher
        .set_muted(p2_rep.notif_id, true)
        .await
        .expect("mute p2")
        .expect("exists");
    assert!(mute_p2.muted);

    // 4. Filter unacked only and test ack_all.
    let unacked = dispatcher
        .list_notifications(&NotificationFilter {
            severity: None,
            unacked_only: true,
            limit: 20,
            offset: 0,
        })
        .await
        .expect("list");
    assert_eq!(unacked.len(), 2);
    let acked_count = dispatcher.ack_all("owner").await.expect("ack_all");
    assert_eq!(acked_count, 2);
    assert!(
        dispatcher
            .list_notifications(&NotificationFilter {
                unacked_only: true,
                limit: 20,
                ..Default::default()
            })
            .await
            .expect("empty unacked")
            .is_empty()
    );

    // 5. Upsert route preserves bypass_quiet_hours on P0 even if caller passes false.
    dispatcher
        .upsert_route(&NotificationRouteRule {
            rule_key: "urgent_risk".to_string(),
            display_name: "Urgent Risk / Emergency Stop".to_string(),
            description: "Always bypasses quiet hours".to_string(),
            severity: AlertSeverity::P0,
            primary_channels: vec!["TELEGRAM".to_string(), "PWA_PUSH".to_string()],
            backup_channels: vec!["NTFY".to_string()],
            enabled: true,
            bypass_quiet_hours: false,
            quiet_hours_start_ist: "23:30".to_string(),
            quiet_hours_end_ist: "08:15".to_string(),
        })
        .await
        .expect("upsert");
    let updated = dispatcher.list_routes().await.expect("routes");
    assert!(
        updated
            .iter()
            .find(|r| r.rule_key == "urgent_risk")
            .expect("urgent_risk")
            .bypass_quiet_hours
    );

    // 6. Synthetic failover drill succeeds cleanly and records delivery attempt.
    let drill = dispatcher.test_failover().await.expect("failover drill");
    assert_eq!(drill.delivered_channel, Some(DeliveryChannel::EmailSmtp));
    assert!(
        !dispatcher
            .recent_deliveries(10)
            .await
            .expect("deliveries")
            .is_empty()
    );
}
