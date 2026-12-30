//! Strictly Read-Only C20 Chaos Scorecards API (`tf-p2-f8-t1`, `ARCH-03` / `ARCH-06`).
//!
//! Exposes `GET /api/v1/chaos/scorecards` with ZERO fault-injection endpoints and ZERO
//! Cargo dependency on `tf-chaos`.

use std::sync::{Arc, RwLock};

use axum::{
    Json,
    extract::{FromRef, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// Read-only CI chaos scorecard summary matching `m0020` `chaos_scorecards`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ChaosScorecardRowDto {
    /// Chaos run UUID.
    pub run_id: Uuid,
    /// Kernel crate version.
    pub kernel_version: String,
    /// Git SHA tested.
    pub git_sha: String,
    /// Deterministic master PRNG seed.
    pub master_seed: i64,
    /// Overall status (`PASS` or `FAIL`).
    pub overall_status: String,
    /// Exact CI exit code (`0..=5`).
    pub ci_exit_code: i16,
    /// Number of drills passed.
    pub drills_passed: i16,
    /// Total drills executed (20 for full D01..D20 exam).
    pub drills_total: i16,
    /// Wall-clock duration in milliseconds.
    pub duration_ms: i64,
    /// Structured scorecard JSON payload.
    pub scorecard_json: serde_json::Value,
    /// ISO-8601 creation timestamp.
    pub created_at: String,
}

/// Paginated response for `GET /api/v1/chaos/scorecards`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ChaosScorecardsListDto {
    /// Latest chaos scorecards (newest first).
    pub scorecards: Vec<ChaosScorecardRowDto>,
    /// Total persisted scorecards.
    pub total: usize,
}

/// Query filters for `GET /api/v1/chaos/scorecards`.
#[derive(Debug, Deserialize, IntoParams)]
pub struct ChaosScorecardsQuery {
    /// Maximum rows to return (`1..=50`, default `10`).
    pub limit: Option<usize>,
}

/// Shared read-only gateway state for C20 chaos scorecards.
#[derive(Clone, Default)]
pub struct ChaosScorecardsGatewayState {
    /// In-memory mirrored CI scorecards (hydrated from Postgres / seeded in dev).
    pub scorecards: Arc<RwLock<Vec<ChaosScorecardRowDto>>>,
}

/// Strictly read-only OpenAPI 3.1 router for `/api/v1/chaos/scorecards`.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    ChaosScorecardsGatewayState: FromRef<S>,
{
    OpenApiRouter::new().routes(routes!(list_chaos_scorecards))
}

#[utoipa::path(
    get,
    path = "/api/v1/chaos/scorecards",
    tag = "governance",
    params(ChaosScorecardsQuery),
    responses(
        (status = 200, description = "Read-only list of C20 CI chaos verification scorecards", body = ChaosScorecardsListDto)
    )
)]
async fn list_chaos_scorecards(
    State(state): State<ChaosScorecardsGatewayState>,
    Query(query): Query<ChaosScorecardsQuery>,
) -> impl IntoResponse {
    let limit = query.limit.unwrap_or(10).clamp(1, 50);
    let rows = state
        .scorecards
        .read()
        .map(|v| v.clone())
        .unwrap_or_default();
    let total = rows.len();
    let scorecards: Vec<ChaosScorecardRowDto> = rows.into_iter().rev().take(limit).collect();
    (
        StatusCode::OK,
        Json(ChaosScorecardsListDto { scorecards, total }),
    )
}
