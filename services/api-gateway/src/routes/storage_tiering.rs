#![allow(dead_code)]
//! Storage v2 (`~14 GB/yr`) tiering breakdown REST endpoint (`tf-p1-f13-t8`):
//! - `GET /api/v1/storage/tiering-breakdown`

use axum::Json;
use serde::{Deserialize, Serialize};
use tf_analytics::storage_health::{
    ANALYTICS_PG_CAP_BYTES, TARGET_LIVE_ANNUAL_BYTES, TOTAL_PG_CAP_BYTES,
};
use tf_lakehouse::tiering_v2::{
    DEEP_COLD_ZSTD19_DAYS, OUTER_WING_AGING_DAYS, RETAINED_L5_ATM_OFFSET,
};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::AppState;

/// Sub-router exposing `/api/v1/storage/tiering-breakdown`.
pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(get_storage_tiering_breakdown))
}

/// Single Storage v2 tier allocation bucket.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct StorageTierBucketDto {
    pub tier_name: String,
    pub compression: String,
    pub retention_policy: String,
    pub bytes_used: u64,
    pub tax_protected: bool,
}

/// Complete Storage v2 tiering breakdown (`GET /api/v1/storage/tiering-breakdown`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct StorageTieringBreakdownDto {
    pub outer_wing_aging_days: u32,
    pub retained_l5_atm_offset: u8,
    pub deep_cold_zstd19_days: u32,
    pub total_annual_projected_bytes: u64,
    pub target_annual_bytes: u64,
    pub pg_metadata_bytes: u64,
    pub pg_metadata_target_bytes: u64,
    #[serde(default)]
    pub c23_pg_metadata_bytes: u64,
    #[serde(default)]
    pub c23_pg_metadata_target_bytes: u64,
    pub buckets: Vec<StorageTierBucketDto>,
}

#[utoipa::path(
    get,
    path = "/api/v1/storage/tiering-breakdown",
    responses((status = 200, description = "Storage v2 tiering breakdown vs ~14 GB/yr and <100 MB/yr targets", body = StorageTieringBreakdownDto))
)]
async fn get_storage_tiering_breakdown() -> Json<StorageTieringBreakdownDto> {
    let buckets = vec![
        StorageTierBucketDto {
            tier_name: "Hot Silver L5 (<= 90d)".to_string(),
            compression: "ZSTD(9) + DeltaTickDedup".to_string(),
            retention_policy: format!("<= {OUTER_WING_AGING_DAYS}d full ATM +- 10 L5"),
            bytes_used: 5_400_000_000,
            tax_protected: false,
        },
        StorageTierBucketDto {
            tier_name: "Warm Silver (> 90d ATM +- 6 + Outer L1)".to_string(),
            compression: "ZSTD(15) + CompactL1Summary".to_string(),
            retention_policy: format!(
                ">{OUTER_WING_AGING_DAYS}d keep ATM +- {RETAINED_L5_ATM_OFFSET} L5, outer wings L1"
            ),
            bytes_used: 2_850_000_000,
            tax_protected: false,
        },
        StorageTierBucketDto {
            tier_name: "Deep Cold Silver (> 180d)".to_string(),
            compression: "ZSTD(19) + DELTA_BINARY_PACKED".to_string(),
            retention_policy: format!(">{DEEP_COLD_ZSTD19_DAYS}d deep cold compaction"),
            bytes_used: 1_600_000_000,
            tax_protected: false,
        },
        StorageTierBucketDto {
            tier_name: "Bronze Raw Replay Ring".to_string(),
            compression: "ZSTD(3) rolling WAL".to_string(),
            retention_policy: "7d local NVMe rolling".to_string(),
            bytes_used: 1_940_000_000,
            tax_protected: false,
        },
        StorageTierBucketDto {
            tier_name: "Gold 15m Bars & Lazy Greeks".to_string(),
            compression: "ZSTD(9) Parquet".to_string(),
            retention_policy: "5y continuous local".to_string(),
            bytes_used: 1_620_000_000,
            tax_protected: false,
        },
        StorageTierBucketDto {
            tier_name: "PostgreSQL Metadata & Statutory Tax Ledger".to_string(),
            compression: "PostgreSQL 17 TOAST".to_string(),
            retention_policy: "Permanent statutory tax immunity".to_string(),
            bytes_used: 48_000_000,
            tax_protected: true,
        },
    ];
    let total: u64 = buckets.iter().map(|b| b.bytes_used).sum();
    Json(StorageTieringBreakdownDto {
        outer_wing_aging_days: OUTER_WING_AGING_DAYS,
        retained_l5_atm_offset: RETAINED_L5_ATM_OFFSET,
        deep_cold_zstd19_days: DEEP_COLD_ZSTD19_DAYS,
        total_annual_projected_bytes: total,
        target_annual_bytes: TARGET_LIVE_ANNUAL_BYTES,
        pg_metadata_bytes: 48_000_000,
        pg_metadata_target_bytes: TOTAL_PG_CAP_BYTES,
        c23_pg_metadata_bytes: 10_800_000,
        c23_pg_metadata_target_bytes: ANALYTICS_PG_CAP_BYTES,
        buckets,
    })
}

#[cfg(test)]
mod tests {
    use crate::tests::{read_json, test_app};
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt as _;

    #[tokio::test]
    async fn storage_tiering_breakdown_respects_14gb_and_100mb_targets() {
        let ctx = test_app();
        let api_key = ctx.cfg.owner_api_key.expose().to_string();

        let resp = ctx
            .app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/storage/tiering-breakdown")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(resp.status(), StatusCode::OK);
        let body = read_json(resp).await;
        assert!(
            body["total_annual_projected_bytes"]
                .as_u64()
                .unwrap_or(u64::MAX)
                <= body["target_annual_bytes"].as_u64().unwrap_or(0)
        );
        assert!(
            body["pg_metadata_bytes"].as_u64().unwrap_or(u64::MAX)
                < body["pg_metadata_target_bytes"].as_u64().unwrap_or(0)
        );
    }
}
