//! Integration tests for read-only OMS/alerting execution-protection endpoints and P0–P2 alert
//! severity mapping (`tf-p2-f12-t8`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use api_gateway::build_phase2_test_gateway;
use api_gateway::execution_protection::{ProtectionAlertEvent, map_protection_event_severity};
use app_notify::dispatcher::AlertSeverity;
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use tf_core::{BrokerId, ClientOrderId, InstrumentKey, Price, Segment};
use tf_oms::disaster_sl::build_disaster_sl_order;
use tf_oms::fsm::Side;
use tf_oms::otr_brake::OtrActionKind;
use tf_oms::slippage_breaker::ExecutionIncidentKind;
use tower::ServiceExt as _;

async fn read_json(resp: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .expect("read body");
    serde_json::from_slice(&bytes).expect("parse json")
}

#[tokio::test]
async fn execution_protection_snapshot_incidents_pagination_redaction_and_alert_mapping() {
    // 1. Verify exact Alerting P0–P2 mapping contract.
    assert_eq!(
        map_protection_event_severity(ProtectionAlertEvent::DisasterSlFailure),
        AlertSeverity::P0
    );
    assert_eq!(
        map_protection_event_severity(ProtectionAlertEvent::OrphanHedgeTimeout),
        AlertSeverity::P0
    );
    assert_eq!(
        map_protection_event_severity(ProtectionAlertEvent::ExternalDeadmanBlackout),
        AlertSeverity::P0
    );
    assert_eq!(
        map_protection_event_severity(ProtectionAlertEvent::Otr35HardTrip),
        AlertSeverity::P1
    );
    assert_eq!(
        map_protection_event_severity(ProtectionAlertEvent::SlippageBreakerTrip),
        AlertSeverity::P1
    );
    assert_eq!(
        map_protection_event_severity(ProtectionAlertEvent::NtpSkewBlock1000Ms),
        AlertSeverity::P1
    );
    assert_eq!(
        map_protection_event_severity(ProtectionAlertEvent::Otr25Warning),
        AlertSeverity::P2
    );
    assert_eq!(
        map_protection_event_severity(ProtectionAlertEvent::NtpSkewWarn250Ms),
        AlertSeverity::P2
    );
    assert_eq!(
        map_protection_event_severity(ProtectionAlertEvent::ChaseStep2Escalation),
        AlertSeverity::P2
    );

    let gw = build_phase2_test_gateway().expect("gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();

    // Seed active Disaster SL-L, OTR counter, and 3 mapped alerts (P0, P1, P2) with canary secrets.
    let sl_cid: ClientOrderId = "TF-L-20456-01-00000777".parse().expect("cid");
    let sl_spec = build_disaster_sl_order(
        sl_cid,
        Side::Buy,
        75,
        Price(1_900_000),
        500,
        100,
        Price(1_500_000),
        Price(2_500_000),
    )
    .expect("sl spec");
    gw.execution_protection
        .disaster_sl
        .write()
        .expect("lock")
        .arm_on_entry_fill(BrokerId::Dhan, 1, InstrumentKey(42), 75, &sl_spec, 1, 1_000)
        .expect("arm");

    gw.execution_protection
        .otr_brake
        .write()
        .expect("lock")
        .record_action(
            BrokerId::Dhan,
            InstrumentKey(42),
            Segment::Opt,
            OtrActionKind::NewOrder,
            Price(1_000_000),
            Price(400_000), // options ±40% exempt!
        );

    let raw_secret =
        "disaster SL attach failed api_secret=dhan_live_secret_987654321 pan ABCDE1234F";
    let sev0 = gw
        .execution_protection
        .record_protection_alert(
            ProtectionAlertEvent::DisasterSlFailure,
            ExecutionIncidentKind::DisasterSlRace,
            Some(BrokerId::Dhan),
            raw_secret,
        )
        .await;
    assert_eq!(sev0, AlertSeverity::P0);

    let sev1 = gw
        .execution_protection
        .record_protection_alert(
            ProtectionAlertEvent::Otr35HardTrip,
            ExecutionIncidentKind::OtrBrake,
            Some(BrokerId::Dhan),
            "OTR reached 35:1 on NIFTY",
        )
        .await;
    assert_eq!(sev1, AlertSeverity::P1);

    let sev2 = gw
        .execution_protection
        .record_protection_alert(
            ProtectionAlertEvent::NtpSkewWarn250Ms,
            ExecutionIncidentKind::ClockSkewBlock,
            None,
            "NTP skew 310ms > 250ms warning",
        )
        .await;
    assert_eq!(sev2, AlertSeverity::P2);

    // 2. Unauthenticated call is rejected (401).
    let unauth = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/oms/execution-protection")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // 3. Authenticated GET /api/v1/oms/execution-protection returns live protection state.
    let snap_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/oms/execution-protection")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(snap_resp.status(), StatusCode::OK);
    let snap_json = read_json(snap_resp).await;
    assert_eq!(
        snap_json["disaster_sl_links"]
            .as_array()
            .expect("arr")
            .len(),
        1
    );
    assert_eq!(snap_json["otr_guards"][0]["options_exempt_hits"], 1);
    assert_eq!(snap_json["reconnect_barrier_state"], "BARRIER_OPEN");
    assert_eq!(snap_json["cloud_deadman"]["liveness"], "HEALTHY");

    // 4. Authenticated GET /api/v1/oms/incidents returns paginated & strictly scrubbed rows!
    let inc_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/oms/incidents?page=1&per_page=10")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(inc_resp.status(), StatusCode::OK);
    let inc_json = read_json(inc_resp).await;
    assert_eq!(inc_json["total"], 3);
    let serialized = inc_json.to_string();
    assert!(!serialized.contains("dhan_live_secret_987654321"));
    assert!(!serialized.contains("ABCDE1234F"));
    assert!(serialized.contains("[REDACTED:"));

    // Filter by severity=P0 returns strictly the P0 row.
    let p0_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/oms/incidents?severity=P0")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("resp");
    assert_eq!(p0_resp.status(), StatusCode::OK);
    let p0_json = read_json(p0_resp).await;
    assert_eq!(p0_json["total"], 1);
    assert_eq!(p0_json["items"][0]["severity"], "P0");
}
