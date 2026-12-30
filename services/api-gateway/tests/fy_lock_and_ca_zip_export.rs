#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f7-t3`: Integration test for TOTP-gated `POST /api/v1/tax/fy/{fy_label}/lock`
//! (`409 ERR_TAX_UNRESOLVED_DIFFS` when unresolved diffs exist) and signed 8-file CA ZIP export
//! via `GET /api/v1/tax/fy/{fy_label}/export-pack` + `GET /summary` + `POST /expenses`.

use std::io::Cursor;

use api_gateway::build_phase2_test_gateway;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use tf_tax::export::CA_PACK_FILENAMES;
use tf_tax::fifo::TaxBrokerId;
use tf_tax::reconcile::{ReconDiffKind, TaxReconDiff};
use tower::ServiceExt as _;
use uuid::Uuid;
use zip::ZipArchive;

#[tokio::test]
async fn fy_lock_blocks_unresolved_diffs_and_exports_signed_8_file_ca_zip() {
    let gw = build_phase2_test_gateway().expect("gateway");
    let api_key = gw.config.owner_api_key.expose().to_string();

    // Seed an unresolved MISSING_OPENING_LOT diff -> lock MUST return 409 ERR_TAX_UNRESOLVED_DIFFS!
    gw.tax.seed_recon_diff(
        "FY2024-25",
        TaxReconDiff {
            diff_id: Uuid::from_u128(1001),
            pan_entity_id: Uuid::from_u128(1),
            fy_label: "FY2024-25".to_owned(),
            broker_id: TaxBrokerId::Dhan,
            diff_kind: ReconDiffKind::MissingOpeningLot,
            delta_paise: 0,
            details_json: serde_json::json!({"shortfall_qty": 15}),
            resolved: false,
        },
    );

    // 1. Missing TOTP -> 401 ERR_TOTP_REQUIRED_OR_INVALID
    let no_totp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/tax/fy/FY2024-25/lock")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"reason":"lock fy"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(no_totp.status(), StatusCode::UNAUTHORIZED);

    // 2. Valid TOTP with unresolved diff -> 409 ERR_TAX_UNRESOLVED_DIFFS!
    let totp = gw.tax.build_operator_totp().unwrap();
    let code = totp.generate_current().to_string();
    let conflict = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/tax/fy/FY2024-25/lock")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"reason":"lock fy"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    let err_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(conflict.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    assert_eq!(err_json["code"], "ERR_TAX_UNRESOLVED_DIFFS");

    // 3. Add a business expense & resolve diffs -> lock succeeds with version 1 + manifest SHA-256!
    let exp_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/tax/fy/FY2024-25/expenses")
                .header("x-api-key", &api_key)
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"category":"DATA_FEED","amount_paise":250000,"incurred_date_ist":"2024-10-01","receipt_sha256":"abc123","notes":"NSE feed"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(exp_resp.status(), StatusCode::CREATED);

    gw.tax.resolve_all_diffs("FY2024-25");
    let locked = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/tax/fy/FY2024-25/lock")
                .header("x-api-key", &api_key)
                .header("x-totp-code", &code)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"reason":"verified CA review"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(locked.status(), StatusCode::OK);
    let lock_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(locked.into_body(), 1024 * 1024).await.unwrap()).unwrap();
    assert_eq!(lock_json["state"], "LOCKED");
    assert_eq!(lock_json["version_num"], 1);
    assert_eq!(
        lock_json["export_manifest_sha256"].as_str().unwrap().len(),
        64
    );

    // 4. GET /export-pack returns valid 8-file CA ZIP!
    let zip_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/tax/fy/FY2024-25/export-pack")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(zip_resp.status(), StatusCode::OK);
    assert_eq!(zip_resp.headers()["content-type"], "application/zip");
    let zip_bytes = to_bytes(zip_resp.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap();
    let mut archive = ZipArchive::new(Cursor::new(zip_bytes.as_ref())).unwrap();
    assert_eq!(archive.len(), 8);
    for name in CA_PACK_FILENAMES {
        assert!(archive.by_name(name).is_ok(), "missing {name}");
    }

    // 5. GET /summary reflects locked_version == 1 and expense amount!
    let sum_resp = gw
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/tax/fy/FY2024-25/summary")
                .header("x-api-key", &api_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sum_resp.status(), StatusCode::OK);
    let sum_json: serde_json::Value =
        serde_json::from_slice(&to_bytes(sum_resp.into_body(), 1024 * 1024).await.unwrap())
            .unwrap();
    assert_eq!(sum_json["locked_version"], 1);
    assert_eq!(sum_json["total_expenses_paise"], 250_000);
    assert_eq!(sum_json["blocking_unresolved_diffs"], 0);
}
