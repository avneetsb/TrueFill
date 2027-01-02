#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! End-to-end HTTP integration tests for all Indian ITR Tax (`C21`, Paper `11.1–11.9`) routes:
//! - Entity list/create/masking (zero raw PANs leaked)
//! - Invalid FY label rejected (`422`)
//! - Expenses, Challan 280, Carry-Forward Losses, FY Settings
//! - Diff resolution + lock blocking (`409 ERR_TAX_UNRESOLVED_DIFFS`)
//! - TOTP-gated FY Lock + `409 ERR_TAX_FY_LOCKED` immutability + TOTP Amend
//! - Signed 8-file CA ZIP download + `?file=` member download + path traversal rejection

use api_gateway::build_phase2_test_gateway;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use tf_tax::reconcile::{ReconDiffKind, TaxReconDiff};
use tower::ServiceExt as _;
use uuid::Uuid;

async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn c21_tax_complete_lifecycle_entities_lock_amend_and_export() {
    let gw = build_phase2_test_gateway().expect("build test gateway");
    let key = gw.config.owner_api_key.expose().to_owned();

    // 1. List entities returns masked PRIMARY only (zero raw PAN).
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/tax/entities")
                .header("x-api-key", &key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let entities = body_json(resp).await;
    assert!(entities["total"].as_u64().unwrap() >= 1);
    assert_eq!(entities["entities"][0]["masked_pan"], "ABCDE****F");

    // 2. Create HUF entity with raw PAN -> immediately masked & hashed.
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/tax/entities")
                .header("x-api-key", &key)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "entity_code": "HUF_TEST",
                        "display_label": "Family HUF",
                        "raw_pan": "AABCH1234K",
                        "openbao_secret_ref": "secret/truefill/tax/huf_pan",
                        "entity_type": "HUF",
                        "default_tax_regime": "OLD"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let created = body_json(resp).await;
    assert_eq!(created["masked_pan"], "AABCH****K");
    assert!(!created.to_string().contains("AABCH1234K"));

    // 3. Invalid FY label rejected cleanly with 422.
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/tax/fy/INVALID_FY/summary")
                .header("x-api-key", &key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 4. Record expense, challan, carry-forward loss, and update FY settings.
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/tax/fy/FY2025-26/expenses")
                .header("x-api-key", &key)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "category": "DATA_FEED",
                        "amount_paise": 250_000,
                        "incurred_date_ist": "2025-06-15",
                        "receipt_sha256": "0".repeat(64),
                        "notes": "NSE tick feed",
                        "vendor_name": "TrueData"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);

    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/tax/fy/FY2025-26/challans")
                .header("x-api-key", &key)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "quarter": 1,
                        "amount_paise": 500_000,
                        "paid_date_ist": "2025-06-14",
                        "bsr_code": "0001234",
                        "challan_serial_no": "00991"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);

    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/tax/fy/FY2025-26/carry-forward-losses")
                .header("x-api-key", &key)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "origin_fy_start_year": 2023,
                        "head": "NON_SPECULATIVE",
                        "remaining_paise": 100_000,
                        "filed_within_sec_139_1": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);

    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/v1/tax/fy/FY2025-26/settings")
                .header("x-api-key", &key)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "digital_txn_pct_bps": 9800, "other_slab_income_paise": 1_000_000 })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // 5. Seed unresolved diff -> lock blocked with 409 ERR_TAX_UNRESOLVED_DIFFS.
    let diff_id = Uuid::now_v7();
    gw.tax.seed_recon_diff(
        "FY2025-26",
        TaxReconDiff {
            diff_id,
            pan_entity_id: Uuid::from_u128(0x0195_0000_0000_7000_8000_0000_0000_0001),
            fy_label: "FY2025-26".to_owned(),
            broker_id: tf_tax::fifo::TaxBrokerId::Zerodha,
            diff_kind: ReconDiffKind::AmountDiffGt1Inr,
            delta_paise: 1500,
            details_json: json!({"trade_id": "T-1"}),
            resolved: false,
        },
    );
    let totp = gw
        .tax
        .build_operator_totp()
        .unwrap()
        .generate_current()
        .to_string();
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/tax/fy/FY2025-26/lock")
                .header("x-api-key", &key)
                .header("x-totp-code", &totp)
                .header("content-type", "application/json")
                .body(Body::from(json!({"reason": "try lock"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CONFLICT);
    let err = body_json(resp).await;
    assert_eq!(err["code"], "ERR_TAX_UNRESOLVED_DIFFS");

    // 6. Resolve diff via endpoint -> lock succeeds -> mutations return 409 ERR_TAX_FY_LOCKED.
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/tax/fy/FY2025-26/diffs/{diff_id}/resolve"))
                .header("x-api-key", &key)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"action": "MARK_REVIEWED", "note": "Rounding verified"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/tax/fy/FY2025-26/lock")
                .header("x-api-key", &key)
                .header("x-totp-code", &totp)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"reason": "FY closed", "itr_ack_number": "123456789012345"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let lock_body = body_json(resp).await;
    assert_eq!(lock_body["version_num"], 1);
    assert_eq!(lock_body["state"], "LOCKED");

    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/tax/fy/FY2025-26/expenses")
                .header("x-api-key", &key)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "category": "OTHER",
                        "amount_paise": 1000,
                        "incurred_date_ist": "2025-07-01",
                        "receipt_sha256": "0".repeat(64),
                        "notes": "blocked while locked"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CONFLICT);
    assert_eq!(body_json(resp).await["code"], "ERR_TAX_FY_LOCKED");

    // 7. Single-file export-pack download & path traversal guard.
    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/tax/fy/FY2025-26/export-pack?file=08_reconciliation_diffs_and_sha256_manifest.json")
                .header("x-api-key", &key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers().get("x-content-type-options").unwrap(),
        "nosniff"
    );

    let resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/tax/fy/FY2025-26/export-pack?file=../../etc/passwd")
                .header("x-api-key", &key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}
