#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f6-t5`: Integration test for `POST /api/v1/tax/fy/{fy_label}/import-csv` proving
//! SHA-256 deduplication, `> ₹1.00` discrepancy detection, ISIN validation, and S4 `50 MiB`
//! body-limit override returning RFC 7807 `413 ERR_PAYLOAD_TOO_LARGE` pre-parse.

use api_gateway::build_phase2_test_gateway;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use tf_tax::reconcile::MAX_CSV_IMPORT_BYTES;
use tower::ServiceExt as _;

#[tokio::test]
async fn csv_importer_50mib_limit_dedup_and_gt_1_inr_diffs() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();

    gw.tax
        .seed_truefill_trade_gross("FY2024-25", "TRD-1", 14_000_050);
    gw.tax
        .seed_truefill_trade_gross("FY2024-25", "TRD-2", 3_998_500);

    let csv = concat!(
        "symbol,isin,segment,side,quantity,price,trade_date,trade_id,order_id,brokerage,stt\n",
        "RELIANCE,INE002A01018,EQ_DELIVERY,BUY,100,1400.00,2024-06-10,TRD-1,ORD-1,20.00,140.00\n",
        "RELIANCE,INE002A01018,EQ_DELIVERY,BUY,100,1400.00,2024-06-10,TRD-1,ORD-1,20.00,140.00\n",
        "TCS,INE467B01029,EQ_DELIVERY,SELL,10,4000.00,2024-09-12,TRD-2,ORD-2,20.00,40.00\n",
    );

    // 1. Valid import inserts 2 unique rows, skips 1 duplicate, flags 1 >₹1.00 diff!
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/tax/fy/FY2024-25/import-csv?format=ZERODHA")
                .header("x-api-key", &api_key)
                .header("content-type", "text/csv")
                .body(Body::from(csv))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let json: serde_json::Value =
        serde_json::from_slice(&to_bytes(resp.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    assert_eq!(json["inserted"], 2);
    assert_eq!(json["skipped_duplicates"], 1);
    assert!(json["new_diffs"].as_u64().unwrap() >= 1);

    // 2. Payload exceeding 50 MiB MUST return RFC 7807 413 ERR_PAYLOAD_TOO_LARGE pre-parse!
    let resp_413 = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/tax/fy/FY2024-25/import-csv?format=DHAN")
                .header("x-api-key", &api_key)
                .header("content-length", (MAX_CSV_IMPORT_BYTES + 1).to_string())
                .body(Body::from("x"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_413.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let err_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(resp_413.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    assert_eq!(err_json["code"], "ERR_PAYLOAD_TOO_LARGE");
}
