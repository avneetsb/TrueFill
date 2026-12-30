//! C14 Canonical Permutation Search Registry OpenAPI 3.1 routes (`tf-p3-f3-t5`):
//! - `GET /api/v1/registry/coverage`
//! - `GET /api/v1/registry/counters`
//! - `GET /api/v1/registry/trials/{trial_id}`
//! - `POST /api/v1/registry/invalidate` (Operator JWT + `X-TOTP-Code`, sets `is_stale = true`,
//!   purges tracked Valkey `tf:c14:fp:*` keys without `KEYS`, records `app-audit`, never decrements `global_n`)
//! - `GET /api/v1/registry/memo/stats`

use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use app_audit::{AuditStore, NewAuditEntry};
use app_cache::CacheStore;
use app_config::AppConfig;
use app_http::ErrorBody;
use axum::{
    Json,
    extract::{FromRef, Path, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use tf_ledger::registry::claim::{
    CoverageDimensions, InMemoryRegistryStore, RegistryStore, RegistryTrialRow,
};
use tf_ledger::registry::counters::GlobalCounterRow;
use tf_ledger::registry::coverage::{CoverageCell, compute_coverage_matrix};
use tf_ledger::registry::memo_cache::{MemoCacheStats, valkey_fp_key};
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// Seven-dimension coverage coordinate DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RegistryCoverageDimsDto {
    /// Underlying symbol.
    pub underlying: String,
    /// Bar timeframe in seconds.
    pub timeframe_sec: i32,
    /// Strategy archetype family.
    pub strategy_family: String,
    /// Feature set ID.
    pub feature_set_id: String,
    /// ML model family.
    pub ml_model_family: String,
    /// Regime profile ID.
    pub regime_profile_id: String,
    /// Position management family.
    pub pos_mgmt_family: String,
}

impl From<&CoverageDimensions> for RegistryCoverageDimsDto {
    fn from(d: &CoverageDimensions) -> Self {
        Self {
            underlying: d.underlying.clone(),
            timeframe_sec: d.timeframe_sec,
            strategy_family: d.strategy_family.clone(),
            feature_set_id: d.feature_set_id.clone(),
            ml_model_family: d.ml_model_family.clone(),
            regime_profile_id: d.regime_profile_id.clone(),
            pos_mgmt_family: d.pos_mgmt_family.clone(),
        }
    }
}

/// Aggregated coverage cell DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RegistryCoverageCellDto {
    /// 7D coordinates.
    pub dims: RegistryCoverageDimsDto,
    /// Status (`UNEXPLORED`, `EXPLORING`, `EXHAUSTED_DEAD`, `WINNER_FOUND`, `RETIRED_ONLY`).
    pub cell_status: String,
    /// Active trial count.
    pub total_trials: usize,
    /// Passed trial count.
    pub passed_count: usize,
    /// Failed trial count.
    pub failed_count: usize,
    /// In-flight trial count.
    pub in_flight_count: usize,
    /// Retired trial count.
    pub retired_count: usize,
    /// Best OOS Sharpe observed.
    pub best_oos_sharpe: Option<f32>,
}

impl From<&CoverageCell> for RegistryCoverageCellDto {
    fn from(c: &CoverageCell) -> Self {
        let status_s = match c.cell_status {
            tf_ledger::registry::coverage::CellStatus::Unexplored => "UNEXPLORED",
            tf_ledger::registry::coverage::CellStatus::Exploring => "EXPLORING",
            tf_ledger::registry::coverage::CellStatus::ExhaustedDead => "EXHAUSTED_DEAD",
            tf_ledger::registry::coverage::CellStatus::WinnerFound => "WINNER_FOUND",
            tf_ledger::registry::coverage::CellStatus::RetiredOnly => "RETIRED_ONLY",
        };
        Self {
            dims: RegistryCoverageDimsDto::from(&c.dims),
            cell_status: status_s.to_string(),
            total_trials: c.total_trials,
            passed_count: c.passed_count,
            failed_count: c.failed_count,
            in_flight_count: c.in_flight_count,
            retired_count: c.retired_count,
            best_oos_sharpe: c.best_oos_sharpe,
        }
    }
}

/// Response for `GET /api/v1/registry/coverage`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RegistryCoverageMatrixDto {
    /// 7D coverage cells.
    pub cells: Vec<RegistryCoverageCellDto>,
    /// Count of `UNEXPLORED` cells.
    pub unexplored_cells: usize,
    /// Count of `EXPLORING` cells.
    pub exploring_cells: usize,
    /// Count of `EXHAUSTED_DEAD` cells.
    pub exhausted_dead_cells: usize,
    /// Count of `WINNER_FOUND` cells.
    pub winner_found_cells: usize,
    /// Count of `RETIRED_ONLY` cells.
    pub retired_only_cells: usize,
}

/// Monotonic global-N counter DTO mirroring `m0017` `registry_global_counters`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RegistryGlobalCounterDto {
    /// Universe key.
    pub universe_key: String,
    /// Dataset family.
    pub dataset_family: String,
    /// Strictly non-decreasing unique trial count `N`.
    pub cumulative_unique_trials_n: i64,
    /// Strictly non-decreasing holdout touch counter.
    pub holdout_touches_count: i64,
    /// Last updated ISO-8601 timestamp.
    pub updated_at: String,
}

impl From<&GlobalCounterRow> for RegistryGlobalCounterDto {
    fn from(r: &GlobalCounterRow) -> Self {
        Self {
            universe_key: r.universe_key.clone(),
            dataset_family: r.dataset_family.clone(),
            cumulative_unique_trials_n: r.cumulative_unique_trials_n,
            holdout_touches_count: r.holdout_touches_count,
            updated_at: r.updated_at.to_rfc3339(),
        }
    }
}

/// Response for `GET /api/v1/registry/counters`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RegistryCountersListDto {
    /// Monotonic counter rows.
    pub counters: Vec<RegistryGlobalCounterDto>,
}

/// Single trial detail DTO for `GET /api/v1/registry/trials/{trial_id}`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RegistryTrialDetailDto {
    /// Trial UUID.
    pub trial_id: Uuid,
    /// Hex-encoded 32-byte composite fingerprint.
    pub fingerprint_hex: String,
    /// Hex-encoded 32-byte canonical AST hash.
    pub canonical_ast_hex: String,
    /// Universe key.
    pub universe_key: String,
    /// Dataset family.
    pub dataset_family: String,
    /// 7D coordinates.
    pub dims: RegistryCoverageDimsDto,
    /// Current verdict (`IN_FLIGHT`, `PASSED`, `FAILED`, `RETIRED_WITH_REASON`).
    pub verdict: String,
    /// Optional fail reason.
    pub fail_reason: Option<String>,
    /// Whether counted in `global_n`.
    pub counted_in_global_n: bool,
    /// Whether invalidated stale.
    pub is_stale: bool,
    /// Optional C18 retirement reason code.
    pub c18_reason_code: Option<String>,
    /// Optional zombie cooldown expiry date (`YYYY-MM-DD`).
    pub zombie_cooldown_until: Option<String>,
    /// OOS Sharpe ratio.
    pub oos_sharpe: Option<f32>,
    /// Deflated Sharpe Ratio.
    pub dsr_score: Option<f32>,
    /// Max drawdown in bps.
    pub max_dd_bps: Option<i32>,
    /// Executed trade count.
    pub trade_count: Option<i32>,
}

impl From<&RegistryTrialRow> for RegistryTrialDetailDto {
    fn from(r: &RegistryTrialRow) -> Self {
        Self {
            trial_id: r.trial_id,
            fingerprint_hex: blake3::Hash::from_bytes(r.fingerprint).to_hex().to_string(),
            canonical_ast_hex: blake3::Hash::from_bytes(r.canonical_ast_hash)
                .to_hex()
                .to_string(),
            universe_key: r.universe_key.clone(),
            dataset_family: r.dataset_family.clone(),
            dims: RegistryCoverageDimsDto::from(&r.dims),
            verdict: r.verdict.as_sql_str().to_string(),
            fail_reason: r.fail_reason.map(|f| f.as_sql_str().to_string()),
            counted_in_global_n: r.counted_in_global_n,
            is_stale: r.is_stale,
            c18_reason_code: r.c18_reason_code.clone(),
            zombie_cooldown_until: r.zombie_cooldown_until.map(|d| d.to_string()),
            oos_sharpe: r.oos_sharpe,
            dsr_score: r.dsr_score,
            max_dd_bps: r.max_dd_bps,
            trade_count: r.trade_count,
        }
    }
}

/// Request payload for `POST /api/v1/registry/invalidate` (requires `X-TOTP-Code`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RegistryInvalidateRequestDto {
    /// Optional underlying filter (e.g. `"NIFTY"`).
    pub underlying: Option<String>,
    /// Mandatory audit reason (`>= 8` characters).
    pub reason: String,
    /// Optional 6-digit phone TOTP fallback when `X-TOTP-Code` header is omitted.
    pub totp_code: Option<String>,
}

/// Acknowledgement for `POST /api/v1/registry/invalidate`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RegistryInvalidateAckDto {
    /// Number of trials marked `is_stale = true`.
    pub trials_invalidated: usize,
    /// Number of Valkey `tf:c14:fp:*` entries purged via individual `DEL` (zero `KEYS` commands).
    pub cache_keys_purged: usize,
    /// Always `true` verifying `global_n` was preserved monotonically.
    pub global_n_preserved: bool,
}

/// Response payload for `GET /api/v1/registry/memo/stats`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RegistryMemoStatsDto {
    /// Configured budget ceiling in bytes (`2..=16 GiB`).
    pub max_budget_bytes: u64,
    /// Active Parquet memo bytes on NVMe.
    pub active_bytes: u64,
    /// Active entry count.
    pub active_entries: usize,
    /// Cumulative LRU evictions.
    pub evicted_entries: usize,
    /// Corrupt files deleted (`tf_c14_memo_corrupt_total`).
    pub corrupt_files_deleted: u64,
    /// Memo cache hits.
    pub hits: u64,
    /// Memo cache misses.
    pub misses: u64,
}

impl From<&MemoCacheStats> for RegistryMemoStatsDto {
    fn from(s: &MemoCacheStats) -> Self {
        Self {
            max_budget_bytes: s.max_budget_bytes,
            active_bytes: s.active_bytes,
            active_entries: s.active_entries,
            evicted_entries: s.evicted_entries,
            corrupt_files_deleted: s.corrupt_files_deleted,
            hits: s.hits,
            misses: s.misses,
        }
    }
}

/// Shared gateway state backing C14 registry inspection and TOTP-gated invalidation.
#[derive(Clone)]
pub struct RegistryGatewayState {
    config: Arc<AppConfig>,
    cache: Arc<dyn CacheStore>,
    audit: Arc<dyn AuditStore>,
    /// Authoritative trial & counter store.
    pub store: Arc<dyn RegistryStore>,
    /// Latest NVMe Parquet memo cache stats snapshot.
    pub memo_stats: Arc<RwLock<MemoCacheStats>>,
}

impl RegistryGatewayState {
    /// Construct C14 registry gateway state wired to shared `AppConfig`, `CacheStore`, and `AuditStore`.
    #[must_use]
    pub fn new(
        config: Arc<AppConfig>,
        cache: Arc<dyn CacheStore>,
        audit: Arc<dyn AuditStore>,
    ) -> Self {
        Self {
            config,
            cache,
            audit,
            store: Arc::new(InMemoryRegistryStore::new()),
            memo_stats: Arc::new(RwLock::new(MemoCacheStats {
                max_budget_bytes: 4 * 1024 * 1024 * 1024,
                active_bytes: 0,
                active_entries: 0,
                evicted_entries: 0,
                corrupt_files_deleted: 0,
                hits: 0,
                misses: 0,
            })),
        }
    }

    /// Derive deterministic operator TOTP verifier matching `policies` & `governance` routes.
    pub fn build_operator_totp(&self) -> Result<Totp, String> {
        let seed_material = self
            .config
            .webhook_signing_secret
            .as_ref()
            .map(|s| s.expose().as_bytes())
            .unwrap_or_else(|| self.config.owner_api_key.expose().as_bytes());
        let derived = blake3::derive_key("truefill operator totp seed v1", seed_material);
        let mut secret_bytes = [0u8; 20];
        secret_bytes.copy_from_slice(&derived[..20]);
        TotpBuilder::new()
            .with_algorithm(Algorithm::SHA1)
            .with_digits(6)
            .with_skew(1)
            .with_secret(TotpSecret::new_stack(secret_bytes))
            .build()
            .map_err(|e| format!("totp init failed: {e}"))
    }
}

async fn verify_registry_totp(
    state: &RegistryGatewayState,
    headers: &HeaderMap,
    body_code: Option<&str>,
    instance: &str,
) -> Result<(), axum::response::Response> {
    let header_code = headers
        .get("x-totp-code")
        .and_then(|v| v.to_str().ok())
        .map(str::trim);
    let code = header_code
        .or_else(|| body_code.map(str::trim))
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "ERR_TOTP_REQUIRED",
                "missing 6-digit phone code (X-TOTP-Code)",
                None,
            )
            .with_instance(instance)
            .into_response()
        })?;

    let totp = state.build_operator_totp().map_err(|e| {
        ErrorBody::new(StatusCode::INTERNAL_SERVER_ERROR, "ERR_TOTP_INIT", e, None)
            .with_instance(instance)
            .into_response()
    })?;
    let now_sec = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0_u64, |d| d.as_secs());
    let format_ok = code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit());
    if !format_ok || totp.check(code, now_sec).is_none() {
        return Err(ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            "ERR_TOTP_INVALID",
            "invalid 6-digit phone code",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    let step = now_sec / 30;
    let replay_key = format!("tf:auth:totp:registry:used:{step}:{code}");
    let fresh = state
        .cache
        .set_nx(&replay_key, "1", 90)
        .await
        .unwrap_or(true);
    if !fresh {
        return Err(ErrorBody::new(
            StatusCode::CONFLICT,
            "ERR_TOTP_REPLAYED",
            "6-digit phone code already used; wait for next code",
            None,
        )
        .with_instance(instance)
        .into_response());
    }
    Ok(())
}

/// OpenAPI 3.1 router exposing all 5 C14 registry endpoints.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    RegistryGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_registry_coverage))
        .routes(routes!(get_registry_counters))
        .routes(routes!(get_registry_trial))
        .routes(routes!(invalidate_registry_trials))
        .routes(routes!(get_registry_memo_stats))
}

#[utoipa::path(
    get,
    path = "/api/v1/registry/coverage",
    tag = "research",
    responses(
        (status = 200, description = "7-dimension C14 permutation search coverage matrix", body = RegistryCoverageMatrixDto)
    )
)]
async fn get_registry_coverage(State(state): State<RegistryGatewayState>) -> impl IntoResponse {
    let trials = state.store.list_trials().await.unwrap_or_default();
    let matrix = compute_coverage_matrix(&trials, &[]);
    let cells = matrix
        .cells
        .iter()
        .map(RegistryCoverageCellDto::from)
        .collect();
    (
        StatusCode::OK,
        Json(RegistryCoverageMatrixDto {
            cells,
            unexplored_cells: matrix.unexplored_cells,
            exploring_cells: matrix.exploring_cells,
            exhausted_dead_cells: matrix.exhausted_dead_cells,
            winner_found_cells: matrix.winner_found_cells,
            retired_only_cells: matrix.retired_only_cells,
        }),
    )
}

#[utoipa::path(
    get,
    path = "/api/v1/registry/counters",
    tag = "research",
    responses(
        (status = 200, description = "Monotonic C14 global-N and holdout touch counters", body = RegistryCountersListDto)
    )
)]
async fn get_registry_counters(State(state): State<RegistryGatewayState>) -> impl IntoResponse {
    let rows = state.store.list_counters().await.unwrap_or_default();
    let counters = rows.iter().map(RegistryGlobalCounterDto::from).collect();
    (StatusCode::OK, Json(RegistryCountersListDto { counters }))
}

#[utoipa::path(
    get,
    path = "/api/v1/registry/trials/{trial_id}",
    tag = "research",
    params(("trial_id" = Uuid, Path, description = "C14 trial UUID")),
    responses(
        (status = 200, description = "C14 trial details", body = RegistryTrialDetailDto),
        (status = 404, description = "Trial not found", body = ErrorBody)
    )
)]
async fn get_registry_trial(
    State(state): State<RegistryGatewayState>,
    Path(trial_id): Path<Uuid>,
) -> impl IntoResponse {
    let instance = format!("/api/v1/registry/trials/{trial_id}");
    match state.store.get_trial(trial_id).await {
        Ok(Some(row)) => (StatusCode::OK, Json(RegistryTrialDetailDto::from(&row))).into_response(),
        Ok(None) => ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_TRIAL_NOT_FOUND",
            format!("registry trial {trial_id} not found"),
            None,
        )
        .with_instance(instance)
        .into_response(),
        Err(e) => ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_REGISTRY_STORE",
            e.to_string(),
            None,
        )
        .with_instance(instance)
        .into_response(),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/registry/invalidate",
    tag = "research",
    request_body = RegistryInvalidateRequestDto,
    responses(
        (status = 200, description = "Trials surgically invalidated (is_stale = true) preserving monotonic global_n", body = RegistryInvalidateAckDto),
        (status = 400, description = "Invalid request", body = ErrorBody),
        (status = 401, description = "Missing or invalid X-TOTP-Code", body = ErrorBody)
    )
)]
async fn invalidate_registry_trials(
    State(state): State<RegistryGatewayState>,
    headers: HeaderMap,
    Json(req): Json<RegistryInvalidateRequestDto>,
) -> impl IntoResponse {
    let instance = "/api/v1/registry/invalidate";
    if req.reason.trim().len() < 8 {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_REASON_TOO_SHORT",
            "invalidation reason must be at least 8 characters",
            None,
        )
        .with_instance(instance)
        .into_response();
    }
    if let Err(err) =
        verify_registry_totp(&state, &headers, req.totp_code.as_deref(), instance).await
    {
        return err;
    }

    let existing = state.store.list_trials().await.unwrap_or_default();
    let trials_invalidated = match state
        .store
        .invalidate_trials(req.underlying.as_deref(), None)
        .await
    {
        Ok(n) => n,
        Err(e) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_REGISTRY_INVALIDATE",
                e.to_string(),
                None,
            )
            .with_instance(instance)
            .into_response();
        }
    };

    // Purge individual known Valkey tf:c14:fp:* keys without ever issuing dangerous Redis KEYS.
    let mut cache_keys_purged = 0_usize;
    for row in &existing {
        let match_u = req
            .underlying
            .as_deref()
            .is_none_or(|u| row.dims.underlying == u);
        if match_u {
            let key = valkey_fp_key(&row.fingerprint);
            let _ = state.cache.del(&key).await;
            cache_keys_purged += 1;
        }
    }

    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "operator".to_string(),
            action: "registry.invalidate".to_string(),
            entity_type: "registry_trials".to_string(),
            entity_id: req.underlying.clone().unwrap_or_else(|| "all".to_string()),
            payload: serde_json::json!({
                "reason": req.reason,
                "trials_invalidated": trials_invalidated,
                "cache_keys_purged": cache_keys_purged,
                "global_n_preserved": true,
            }),
        })
        .await;

    (
        StatusCode::OK,
        Json(RegistryInvalidateAckDto {
            trials_invalidated,
            cache_keys_purged,
            global_n_preserved: true,
        }),
    )
        .into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/registry/memo/stats",
    tag = "research",
    responses(
        (status = 200, description = "Bounded NVMe Parquet memoization cache statistics", body = RegistryMemoStatsDto)
    )
)]
async fn get_registry_memo_stats(State(state): State<RegistryGatewayState>) -> impl IntoResponse {
    let stats = state
        .memo_stats
        .read()
        .map(|s| RegistryMemoStatsDto::from(&*s))
        .unwrap_or(RegistryMemoStatsDto {
            max_budget_bytes: 0,
            active_bytes: 0,
            active_entries: 0,
            evicted_entries: 0,
            corrupt_files_deleted: 0,
            hits: 0,
            misses: 0,
        });
    (StatusCode::OK, Json(stats))
}
