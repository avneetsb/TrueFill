//! Strictly Read-Only Chaos Scorecards API (`tf-p2-f8-t1`, `ARCH-03` / `ARCH-06`).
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

/// Shared read-only gateway state for chaos scorecards.
#[derive(Clone)]
pub struct ChaosScorecardsGatewayState {
    /// In-memory mirrored CI scorecards (hydrated from Postgres / seeded with 20-drill baseline).
    pub scorecards: Arc<RwLock<Vec<ChaosScorecardRowDto>>>,
    db: Option<app_pools::DbPool>,
}

impl Default for ChaosScorecardsGatewayState {
    fn default() -> Self {
        let drills: Vec<serde_json::Value> = [
            (
                "D01",
                "Kill <100ms",
                "Emergency Stop Dispatch & Hedge-Safe Cancel",
                1001,
                4820,
                4,
            ),
            (
                "D02",
                "WS Failover",
                "HTTP 500 During Flatten + Illiquid Reject",
                1002,
                6140,
                6,
            ),
            (
                "D03",
                "Broker 429",
                "Duplicate & Shuffled Fill Flood",
                1003,
                2210,
                3,
            ),
            (
                "D04",
                "Vault Seal",
                "Ambiguous Order Timeout Recovery",
                1004,
                3490,
                3,
            ),
            (
                "D05",
                "Static IP Drift",
                "Flash Crash -5% + Empty L5 Bid Book",
                1005,
                5120,
                4,
            ),
            (
                "D06",
                "Cash <52%",
                "Crash Recovery & Dead-Man Watchdog",
                1006,
                8450,
                3,
            ),
            (
                "D07",
                "Stale Quote",
                "Tampered Promotion Cert Rejection",
                1007,
                1980,
                4,
            ),
            (
                "D08",
                "PG Restart",
                "3-Broker Feed Blackout & Recovery",
                1008,
                7200,
                4,
            ),
            (
                "D09",
                "NATS Restart",
                "Expiry-Day ITM Physical Delivery Guard",
                1009,
                2650,
                3,
            ),
            (
                "D10",
                "Disk Full",
                "Database 60s Outage Lossless Spill",
                1010,
                14320,
                4,
            ),
            (
                "D11",
                "CAS Lockout",
                "Pre-Market Partial Broker Auth Failure",
                1011,
                5890,
                4,
            ),
            (
                "D12",
                "Expiry ELM",
                "Cross-Broker FIFO Tax & Paper Guard",
                1012,
                4120,
                6,
            ),
            (
                "D13",
                "Orphan Cancel",
                "Second-Host Lock & Stale Capital Guard",
                1013,
                3910,
                4,
            ),
            (
                "D14",
                "50k Log Storm",
                "SSD Cap Emergency Prune & Pin Guard",
                1014,
                6780,
                6,
            ),
            (
                "D15",
                "Refresh Reuse",
                "Stop-Loss Cancel-Before-Exit Race",
                1015,
                3340,
                4,
            ),
            (
                "D16",
                "USB Restore",
                "Order-to-Trade 35:1 Brake & Slippage",
                1016,
                4050,
                4,
            ),
            (
                "D17",
                "Clock Skew",
                "4-Lane Feed Failover Watermark Barrier",
                1017,
                5430,
                4,
            ),
            (
                "D18",
                "PDF Spoof",
                "Closed-Loop Safety Gate & Tiered Storage",
                1018,
                6190,
                5,
            ),
            (
                "D19",
                "GPU Fallback",
                "Auction Lockout & Auto-Square-Off Window",
                1019,
                3620,
                4,
            ),
            (
                "D20",
                "OOM Guard",
                "Expiry +2% Margin & Rate-Limit Surge",
                1020,
                5810,
                4,
            ),
        ]
        .into_iter()
        .map(
            |(drill_id, short_label, name, seed, duration_ms, assertions)| {
                serde_json::json!({
                    "drill_id": drill_id,
                    "short_label": short_label,
                    "name": name,
                    "seed": seed,
                    "status": "PASS",
                    "duration_ms": duration_ms,
                    "assertions_passed": assertions,
                    "assertions_total": assertions,
                })
            },
        )
        .collect();

        let seeded = ChaosScorecardRowDto {
            run_id: Uuid::parse_str("01960000-0000-7000-8000-000000002020")
                .unwrap_or_else(|_| Uuid::now_v7()),
            kernel_version: "0.1.0".to_string(),
            git_sha: "edd0ad1".to_string(),
            master_seed: 20_261_227,
            overall_status: "PASS".to_string(),
            ci_exit_code: 0,
            drills_passed: 20,
            drills_total: 20,
            duration_ms: 101_520,
            scorecard_json: serde_json::json!({
                "schema_version": 1,
                "drills": drills,
                "schedule": "Every Sunday 04:00 IST in Practice sandbox"
            }),
            created_at: "2026-12-27T22:30:00Z".to_string(),
        };
        Self {
            scorecards: Arc::new(RwLock::new(vec![seeded])),
            db: None,
        }
    }
}

impl ChaosScorecardsGatewayState {
    /// Attach a PostgreSQL pool for read-only loading from `chaos_scorecards` (`m0020`).
    #[must_use]
    pub fn with_db(mut self, db: app_pools::DbPool) -> Self {
        self.db = Some(db);
        if let Ok(mut g) = self.scorecards.write() {
            g.clear();
        }
        self
    }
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
        (status = 200, description = "Read-only list of CI chaos verification scorecards", body = ChaosScorecardsListDto)
    )
)]
async fn list_chaos_scorecards(
    State(state): State<ChaosScorecardsGatewayState>,
    Query(query): Query<ChaosScorecardsQuery>,
) -> impl IntoResponse {
    let limit = query.limit.unwrap_or(10).clamp(1, 50);
    if let Some(db) = &state.db {
        use app_pools::sea_orm::{FromQueryResult, Statement};
        #[derive(Debug, FromQueryResult)]
        struct Row {
            run_id: Uuid,
            kernel_version: String,
            git_sha: String,
            master_seed: i64,
            overall_status: String,
            ci_exit_code: i16,
            drills_passed: i16,
            drills_total: i16,
            duration_ms: i64,
            scorecard_json: serde_json::Value,
            created_at: chrono::DateTime<chrono::Utc>,
        }
        let backend = db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            "SELECT run_id, kernel_version, git_sha, master_seed, overall_status, ci_exit_code, drills_passed, drills_total, duration_ms, scorecard_json, created_at FROM chaos_scorecards ORDER BY created_at DESC LIMIT $1",
            [i64::try_from(limit).unwrap_or(10).into()],
        );
        if let Ok(db_rows) = Row::find_by_statement(stmt).all(db.conn()).await
            && !db_rows.is_empty()
        {
            let total = db_rows.len();
            let scorecards = db_rows
                .into_iter()
                .map(|r| ChaosScorecardRowDto {
                    run_id: r.run_id,
                    kernel_version: r.kernel_version,
                    git_sha: r.git_sha,
                    master_seed: r.master_seed,
                    overall_status: r.overall_status,
                    ci_exit_code: r.ci_exit_code,
                    drills_passed: r.drills_passed,
                    drills_total: r.drills_total,
                    duration_ms: r.duration_ms,
                    scorecard_json: r.scorecard_json,
                    created_at: r.created_at.to_rfc3339(),
                })
                .collect();
            return (
                StatusCode::OK,
                Json(ChaosScorecardsListDto { scorecards, total }),
            );
        }
    }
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
