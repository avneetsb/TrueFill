//! C15 Apple Silicon / Portable CPU Compute Engine status & 5-kernel parity self-test routes
//! (`tf-p3-f2-t4`, `GET /api/v1/system/compute/status`, `POST /api/v1/system/compute/self-test`).

use std::sync::{Arc, RwLock};

use axum::{
    Json,
    extract::{FromRef, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use tf_compute::{
    ComputeBackend, ComputeParityReport, MetalBackend, UnifiedMemoryBudget,
    run_five_kernel_parity_self_test,
};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// Serialized parity self-test summary matching `m0017` `compute_parity_runs`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ComputeParityRunDto {
    /// Parity run UUID.
    pub run_id: Uuid,
    /// UTC ISO-8601 recorded timestamp.
    pub recorded_at: String,
    /// Service name invoking self-test.
    pub service_name: String,
    /// Host chip / architecture identifier.
    pub chip_id: String,
    /// Effective backend (`METAL` or `CPU_SIMD`).
    pub backend_active: String,
    /// Kernel 1: Black-76 max relative error (`<= 1e-5`).
    pub black76_max_rel_err: f64,
    /// Kernel 2: Indicator max relative error (`<= 1e-5`).
    pub indicator_max_rel_err: f64,
    /// Kernel 3: `10_000`-path Philox4x32-10 KS p-value (`> 0.05`).
    pub bootstrap_ks_pvalue: f64,
    /// Kernel 4: AMX vs `faer` covariance max absolute error (`<= 1e-12`).
    pub amx_cov_max_abs_err: f64,
    /// Kernel 5: Batched inference max absolute error (`<= 1e-4`).
    pub infer_max_abs_err: f64,
    /// Zero-copy alignment violation counter (`0`).
    pub unaligned_copy_total: u64,
    /// Overall parity pass flag.
    pub passed: bool,
    /// Optional C12 `P1` alert code on parity mismatch.
    pub p1_alert_code: Option<String>,
}

impl From<&ComputeParityReport> for ComputeParityRunDto {
    fn from(r: &ComputeParityReport) -> Self {
        Self {
            run_id: r.run_id,
            recorded_at: r.recorded_at.to_rfc3339(),
            service_name: r.service_name.clone(),
            chip_id: r.chip_id.clone(),
            backend_active: r.backend_active.as_sql_str().to_string(),
            black76_max_rel_err: r.black76_max_rel_err,
            indicator_max_rel_err: r.indicator_max_rel_err,
            bootstrap_ks_pvalue: r.bootstrap_ks_pvalue,
            amx_cov_max_abs_err: r.amx_cov_max_abs_err,
            infer_max_abs_err: r.infer_max_abs_err,
            unaligned_copy_total: r.unaligned_copy_total,
            passed: r.passed,
            p1_alert_code: r.p1_alert_code.clone(),
        }
    }
}

/// Response payload for `GET /api/v1/system/compute/status`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ComputeStatusDto {
    /// Host chip / architecture identifier.
    pub chip_id: String,
    /// Active compute backend (`METAL` or `CPU_SIMD`).
    pub backend_active: String,
    /// Configured unified memory cap percentage (`<= 50`).
    pub unified_mem_cap_pct: u8,
    /// Active compute tile size in bytes (`<= 256 MiB`).
    pub active_tile_bytes: usize,
    /// Zero-copy alignment violation counter (`0`).
    pub unaligned_copy_total: u64,
    /// Latest recorded 5-kernel parity run, if executed.
    pub last_parity_run: Option<ComputeParityRunDto>,
}

/// Shared gateway state for C15 compute status and self-test verification.
#[derive(Clone)]
pub struct ComputeGatewayState {
    chip_id: String,
    backend: Arc<MetalBackend>,
    last_parity: Arc<RwLock<Option<ComputeParityRunDto>>>,
}

impl Default for ComputeGatewayState {
    fn default() -> Self {
        Self::new()
    }
}

impl ComputeGatewayState {
    /// Construct default C15 compute gateway state probing current host hardware.
    #[must_use]
    pub fn new() -> Self {
        Self {
            chip_id: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
            backend: Arc::new(MetalBackend::new()),
            last_parity: Arc::new(RwLock::new(None)),
        }
    }
}

/// OpenAPI 3.1 router exposing `/api/v1/system/compute/{status,self-test}`.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    ComputeGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_compute_status))
        .routes(routes!(run_compute_self_test))
}

#[utoipa::path(
    get,
    path = "/api/v1/system/compute/status",
    tag = "system",
    responses(
        (status = 200, description = "Current C15 compute backend status, memory budget, and latest parity run", body = ComputeStatusDto)
    )
)]
async fn get_compute_status(State(state): State<ComputeGatewayState>) -> impl IntoResponse {
    let budget =
        UnifiedMemoryBudget::new(32 * 1024 * 1024 * 1024, 50).unwrap_or(UnifiedMemoryBudget {
            total_unified_mem_bytes: 32 * 1024 * 1024 * 1024,
            cap_pct: 50,
            base_tile_bytes: tf_compute::DEFAULT_TILE_BYTES,
        });
    let dir = budget.evaluate_pressure(0);
    let last_parity_run = state.last_parity.read().ok().and_then(|g| g.clone());
    (
        StatusCode::OK,
        Json(ComputeStatusDto {
            chip_id: state.chip_id.clone(),
            backend_active: state.backend.backend_kind().as_sql_str().to_string(),
            unified_mem_cap_pct: budget.cap_pct,
            active_tile_bytes: dir.active_tile_bytes,
            unaligned_copy_total: state.backend.unaligned_copy_total(),
            last_parity_run,
        }),
    )
}

#[utoipa::path(
    post,
    path = "/api/v1/system/compute/self-test",
    tag = "system",
    responses(
        (status = 200, description = "Executes 5-kernel CPU <-> Metal parity self-test and records result", body = ComputeParityRunDto)
    )
)]
async fn run_compute_self_test(State(state): State<ComputeGatewayState>) -> impl IntoResponse {
    let report = run_five_kernel_parity_self_test("api-gateway", &state.chip_id, &state.backend);
    let dto = ComputeParityRunDto::from(&report);
    if let Ok(mut guard) = state.last_parity.write() {
        *guard = Some(dto.clone());
    }
    (StatusCode::OK, Json(dto))
}
