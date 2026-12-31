//! `api-gateway`: primary OpenAPI 3.1 REST microservice composing reusable `app-*` crates.

use app_audit::{
    AuditEntry, AuditStore, NewAuditEntry, NewTrashEntry, SeaOrmAuditStore, TrashRecord,
};
use app_auth::{
    AuthMiddlewareState, AuthPrincipal, AuthProvider, SESSION_COOKIE_NAME, SingleOwnerAuth,
    extract_session_token, require_auth_with_revocation, revoked_session_cache_key,
};
use app_cache::{CacheStore, PooledRedisCache, get_or_load_json, jittered_ttl, set_json};
use app_config::AppConfig;
use app_core::{AppError, PageRequest, RequestContext, validate_non_empty};
use app_db::ItemRepository;
use app_events::{EventPublisher, JetStreamPublisher, publish_event, subjects};
use app_http::{
    ApiError, DependencyStatus, ErrorBody, HealthStatus, RequestCorrelationId,
    hydrate_and_validate_config, render_metrics,
};
use app_io::{TabularFormat, export_records};
use app_jobs::{
    JobEngine, JobRecord, JobRegistry, JobRunRecord, JobSchedule, JobSpec, SeaOrmJobStore,
};
use app_notify::channels::LoopbackEmailAdapter;
use app_notify::dispatcher::{
    C12Dispatcher, DispatcherConfig, NotificationStore, SeaOrmNotificationStore,
};
use app_notify::scrubber::SecretScrubber;
use app_notify::two_way::{
    DEFAULT_OOB_KILL_URL, HttpOobKillForwarder, InMemoryNonceStore, TelegramCommandHandler,
    TelegramWebhookConfig,
};
use app_notify::{Notification, Notifier, NotifySeverity, build_notifier};
use app_pools::{
    AsyncTaskPool, DbPool, HttpClientPool, QueuePool, RedisPool, sea_orm::TransactionTrait,
};
use app_resilience::RateLimiter;
use app_secrets::check_openbao_health;
use app_storage::{BlobStore, LocalFsBlobStore};
use app_webhooks::verify_webhook_signature;
use axum::{
    Extension, Json, Router,
    extract::{ConnectInfo, Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header::SET_COOKIE},
    middleware as axum_middleware,
    response::IntoResponse,
    routing::get,
};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use chrono::{DateTime, Utc};
use metrics_exporter_prometheus::PrometheusHandle;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use utoipa::{IntoParams, OpenApi, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

mod middleware;
mod routes;
mod ws;
// FACTORY_ANCHOR:gateway_mods

#[derive(Clone)]
pub(crate) struct AppState {
    pub(crate) config: Arc<AppConfig>,
    auth: Arc<SingleOwnerAuth>,
    pub(crate) db: DbPool,
    items: ItemRepository,
    pub(crate) cache: Arc<dyn CacheStore>,
    pub(crate) events: Arc<dyn EventPublisher>,
    http: HttpClientPool,
    notifier: Arc<dyn Notifier>,
    pub(crate) audit: Arc<dyn AuditStore>,
    jobs: JobEngine,
    job_store: Arc<dyn app_jobs::JobStore>,
    storage: Arc<dyn BlobStore>,
    login_limiter: RateLimiter,
    pub(crate) async_pool: AsyncTaskPool,
    pub(crate) rules: Arc<tf_rules::RulesSnapshotHandle>,
    pub(crate) c12_dispatcher: Arc<C12Dispatcher>,
    pub(crate) telegram_handler: Arc<TelegramCommandHandler>,
    pub(crate) market_data_subs: ws::market_data::MarketDataSubRegistry,
    pub(crate) ui_stream_hub: ws::stream::UiStreamHub,
    pub(crate) screener: routes::screener::ScreenerGatewayState,
    pub(crate) analytics: routes::analytics::AnalyticsGatewayState,
    pub(crate) ws_lane_router: Arc<tf_brokers::ws_lanes::WsLaneRouter>,
    pub(crate) brokers_phase1: routes::brokers_phase1::BrokersPhase1State,
    pub(crate) oms: api_gateway::oms::OmsGatewayState,
    pub(crate) policies: api_gateway::policies::PoliciesGatewayState,
    pub(crate) oob_kill: api_gateway::oob_kill::OobKillGatewayState,
    pub(crate) governance: api_gateway::governance::GovernanceGatewayState,
    pub(crate) execution_protection:
        api_gateway::execution_protection::ExecutionProtectionGatewayState,
    pub(crate) chaos: api_gateway::chaos::ChaosScorecardsGatewayState,
    pub(crate) compute: api_gateway::compute::ComputeGatewayState,
    pub(crate) registry: api_gateway::registry::RegistryGatewayState,
    pub(crate) strategies: api_gateway::strategies::StrategiesGatewayState,
    pub(crate) positions: api_gateway::positions::PositionsGatewayState,
    pub(crate) ledger: api_gateway::ledger::LedgerGatewayState,
    pub(crate) journal: api_gateway::journal::JournalGatewayState,
    pub(crate) ai_engine: api_gateway::ai_engine::AiEngineGatewayState,
    pub(crate) ml: api_gateway::ml::MlGatewayState,
    pub(crate) tax: api_gateway::tax::TaxGatewayState,
    pub(crate) rl_closed_loop: api_gateway::rl_closed_loop::RlClosedLoopGatewayState,
    pub(crate) c27_auth: api_gateway::auth::AuthGatewayState,
    pub(crate) c25_vault: api_gateway::vault::VaultGatewayState,
    pub(crate) c24_brokers: api_gateway::brokers::BrokersHubGatewayState,
    pub(crate) c26_monitor: api_gateway::monitor::MonitorGatewayState,
    pub(crate) search_and_webhooks: api_gateway::search_and_webhooks::SearchAndWebhooksGatewayState,
    metrics: PrometheusHandle,
}

impl axum::extract::FromRef<AppState> for api_gateway::auth::AuthGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.c27_auth.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::vault::VaultGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.c25_vault.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::brokers::BrokersHubGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.c24_brokers.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::monitor::MonitorGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.c26_monitor.clone()
    }
}

impl axum::extract::FromRef<AppState>
    for api_gateway::search_and_webhooks::SearchAndWebhooksGatewayState
{
    fn from_ref(input: &AppState) -> Self {
        input.search_and_webhooks.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::tax::TaxGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.tax.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::rl_closed_loop::RlClosedLoopGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.rl_closed_loop.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::ml::MlGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.ml.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::ai_engine::AiEngineGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.ai_engine.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::ledger::LedgerGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.ledger.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::journal::JournalGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.journal.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::strategies::StrategiesGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.strategies.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::positions::PositionsGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.positions.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::compute::ComputeGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.compute.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::registry::RegistryGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.registry.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::chaos::ChaosScorecardsGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.chaos.clone()
    }
}

impl axum::extract::FromRef<AppState>
    for api_gateway::execution_protection::ExecutionProtectionGatewayState
{
    fn from_ref(input: &AppState) -> Self {
        input.execution_protection.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::oms::OmsGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.oms.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::policies::PoliciesGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.policies.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::oob_kill::OobKillGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.oob_kill.clone()
    }
}

impl axum::extract::FromRef<AppState> for api_gateway::governance::GovernanceGatewayState {
    fn from_ref(input: &AppState) -> Self {
        input.governance.clone()
    }
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateItemRequest {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    metadata: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
struct ItemDto {
    id: Uuid,
    name: String,
    description: String,
    metadata: serde_json::Value,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, IntoParams)]
struct ListQuery {
    page: Option<u64>,
    per_page: Option<u64>,
}

#[derive(Debug, Serialize, ToSchema)]
struct ItemPageDto {
    items: Vec<ItemDto>,
    page: u64,
    per_page: u64,
    total: u64,
}

impl From<app_db::item::Model> for ItemDto {
    fn from(m: app_db::item::Model) -> Self {
        Self {
            id: m.id,
            name: m.name,
            description: m.description,
            metadata: m.metadata,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
struct ServiceNamesDto {
    api_gateway: String,
    event_worker: String,
    ml_service: String,
    migrator: String,
    ui: String,
}

#[derive(Debug, Serialize, ToSchema)]
struct PlatformMetaDto {
    project_name: String,
    service_name: String,
    environment: String,
    services: ServiceNamesDto,
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateJobRequest {
    name: String,
    kind: String,
    #[serde(default = "default_sched_type")]
    schedule_type: String,
    interval_secs: Option<u64>,
    cron_expr: Option<String>,
    #[serde(default)]
    payload: serde_json::Value,
    #[serde(default = "default_max_attempts")]
    max_attempts: i32,
}

fn default_sched_type() -> String {
    "once".to_string()
}

fn default_max_attempts() -> i32 {
    3
}

#[derive(Debug, Serialize, ToSchema)]
struct JobDto {
    id: Uuid,
    name: String,
    kind: String,
    status: String,
    schedule: String,
    progress_pct: i16,
    progress_message: String,
    attempts: i32,
    max_attempts: i32,
    cancel_requested: bool,
    last_error: Option<String>,
    next_run_at: Option<DateTime<Utc>>,
    last_run_at: Option<DateTime<Utc>>,
}

impl From<JobRecord> for JobDto {
    fn from(r: JobRecord) -> Self {
        let schedule = match r.schedule {
            JobSchedule::Once => "once".to_string(),
            JobSchedule::Interval { seconds } => format!("every {seconds}s"),
            JobSchedule::Cron { expression } => format!("cron({expression})"),
        };
        Self {
            id: r.id,
            name: r.name,
            kind: r.kind,
            status: r.status.as_str().to_string(),
            schedule,
            progress_pct: r.progress_pct,
            progress_message: r.progress_message,
            attempts: r.attempts,
            max_attempts: r.max_attempts,
            cancel_requested: r.cancel_requested,
            last_error: r.last_error,
            next_run_at: r.next_run_at,
            last_run_at: r.last_run_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
struct JobRunDto {
    id: Uuid,
    job_id: Uuid,
    status: String,
    attempt: i32,
    output: serde_json::Value,
    error_message: Option<String>,
    started_at: DateTime<Utc>,
    finished_at: Option<DateTime<Utc>>,
}

impl From<JobRunRecord> for JobRunDto {
    fn from(r: JobRunRecord) -> Self {
        Self {
            id: r.id,
            job_id: r.job_id,
            status: r.status.as_str().to_string(),
            attempt: r.attempt,
            output: r.output,
            error_message: r.error_message,
            started_at: r.started_at,
            finished_at: r.finished_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
struct JobCancelResponse {
    id: Uuid,
    cancelled: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
struct PutBlobRequest {
    key: String,
    content_base64: String,
}

#[derive(Debug, Serialize, ToSchema)]
struct BlobObjectDto {
    key: String,
    size_bytes: usize,
    content_base64: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
struct BlobListDto {
    keys: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
struct AlertmanagerAlert {
    status: String,
    #[serde(default)]
    labels: std::collections::HashMap<String, String>,
    #[serde(default)]
    annotations: std::collections::HashMap<String, String>,
}

#[derive(Debug, Deserialize, ToSchema)]
struct AlertmanagerWebhookPayload {
    status: String,
    #[serde(default)]
    receiver: Option<String>,
    #[serde(default)]
    alerts: Vec<AlertmanagerAlert>,
}

#[derive(Debug, Serialize, ToSchema)]
struct AlertWebhookAckDto {
    forwarded: usize,
    failed: usize,
    status: String,
}

#[derive(Debug, Deserialize, IntoParams)]
struct AuditQuery {
    entity_type: Option<String>,
    limit: Option<u64>,
}

#[derive(Debug, Serialize, ToSchema)]
struct AuditEntryDto {
    id: Uuid,
    actor: String,
    action: String,
    entity_type: String,
    entity_id: String,
    payload: serde_json::Value,
    created_at: DateTime<Utc>,
}

impl From<AuditEntry> for AuditEntryDto {
    fn from(a: AuditEntry) -> Self {
        Self {
            id: a.id,
            actor: a.actor,
            action: a.action,
            entity_type: a.entity_type,
            entity_id: a.entity_id,
            payload: a.payload,
            created_at: a.created_at,
        }
    }
}

#[derive(Debug, Deserialize, IntoParams)]
struct TrashQuery {
    include_restored: Option<bool>,
    limit: Option<u64>,
}

#[derive(Debug, Serialize, ToSchema)]
struct TrashRecordDto {
    id: Uuid,
    entity_type: String,
    entity_id: String,
    actor: String,
    snapshot: serde_json::Value,
    deleted_at: DateTime<Utc>,
    restored_at: Option<DateTime<Utc>>,
    expires_at: DateTime<Utc>,
}

impl From<TrashRecord> for TrashRecordDto {
    fn from(t: TrashRecord) -> Self {
        Self {
            id: t.id,
            entity_type: t.entity_type,
            entity_id: t.entity_id,
            actor: t.actor,
            snapshot: t.snapshot,
            deleted_at: t.deleted_at,
            restored_at: t.restored_at,
            expires_at: t.expires_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
struct RestoreTrashResponse {
    restored: bool,
    trash_id: Uuid,
    restored_entity_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, IntoParams)]
struct ExportQuery {
    format: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
struct WebhookVerifyRequest {
    timestamp_secs: i64,
    signature: String,
    payload: String,
}

#[derive(Debug, Serialize, ToSchema)]
struct WebhookVerifyDto {
    valid: bool,
    detail: String,
}

fn resolve_service_name(config: &AppConfig) -> String {
    if config.service_name == "app" {
        config.api_gateway_name.clone()
    } else {
        config.service_name.clone()
    }
}

#[derive(Debug, Deserialize, ToSchema)]
struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Debug, Serialize, ToSchema)]
struct AuthStatusDto {
    authenticated: bool,
    subject: String,
    method: String,
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Enterprise Rust Platform — API Gateway",
        version = "0.1.0",
        description = "OpenAPI 3.1 contract for the containerized pure-Rust API gateway."
    ),
    components(schemas(
        LoginRequest,
        AuthStatusDto,
        CreateItemRequest,
        ItemDto,
        ItemPageDto,
        CreateJobRequest,
        JobDto,
        JobRunDto,
        JobCancelResponse,
        PutBlobRequest,
        BlobObjectDto,
        BlobListDto,
        AlertmanagerAlert,
        AlertmanagerWebhookPayload,
        AlertWebhookAckDto,
        AuditEntryDto,
        TrashRecordDto,
        RestoreTrashResponse,
        WebhookVerifyRequest,
        WebhookVerifyDto,
        PlatformMetaDto,
        ServiceNamesDto,
        ErrorBody,
        HealthStatus,
        DependencyStatus,
        routes::rules::FeeEntryDto,
        routes::rules::TaxRulesDto,
        routes::rules::RulesAsOfDto,
        routes::rules::AmoEligibilityDto,
        routes::rules::ContiguousWindowDto,
        routes::rules::SessionStateDto,
        routes::rules::CircularImpactReportDto,
        routes::rules::RuleOverrideReq,
        routes::rules::RuleOverrideAckDto,
        routes::alerts_internal::AlertmanagerV4Alert,
        routes::alerts_internal::AlertmanagerV4Payload,
        routes::alerts_internal::AlertmanagerInternalAckDto,
        routes::webhooks_telegram::TelegramChatDto,
        routes::webhooks_telegram::TelegramUserDto,
        routes::webhooks_telegram::TelegramMessageDto,
        routes::webhooks_telegram::TelegramUpdateDto,
        routes::webhooks_telegram::TelegramWebhookReplyDto,
        routes::screener::ScreenerFactorsDto,
        routes::screener::ScreenerMemberDto,
        routes::screener::ScreenerUniverseDto,
        routes::screener::ScreenerScoreRowDto,
        routes::screener::ScreenerScoresDto,
        routes::screener::ScreenerRunAckDto,
        routes::screener::PinSymbolRequest,
        routes::screener::ScreenerPinAckDto,
        routes::analytics::CoverageDayCellDto,
        routes::analytics::CoverageSummaryDto,
        routes::analytics::SymbolCoverageDto,
        routes::analytics::AnalyticsGapDto,
        routes::analytics::GapBackfillAckDto,
        routes::analytics::OptionChainHealthDto,
        routes::analytics::ReadinessStageDto,
        routes::analytics::ReadinessGatesResponseDto,
        routes::analytics::FeedQualityDto,
        routes::analytics::StorageHealthDto,
        routes::analytics::ExportReportRequest,
        routes::analytics::AnalyticsExportReportDto,
        routes::analytics::WsLaneHealthRowDto,
        routes::ws_lanes::WsLaneShardSummaryDto,
        routes::ws_lanes::WsLanesStatusDto,
        routes::ws_lanes::RebalanceWsLanesRequest,
        routes::ws_lanes::RebalanceWsLanesAckDto,
        routes::storage_tiering::StorageTierBucketDto,
        routes::storage_tiering::StorageTieringBreakdownDto,
        routes::brokers_phase1::BrokerHealthDto,
        routes::brokers_phase1::ReconciliationDiffDto,
        routes::brokers_phase1::ManualAuthRequest,
        routes::brokers_phase1::ManualAuthAckDto,
        routes::brokers_phase1::ChainDepthLevelDto,
        routes::brokers_phase1::OptionLegDto,
        routes::brokers_phase1::OptionChainRowDto,
        routes::brokers_phase1::OptionChainResponseDto,
        routes::brokers_phase1::JobDlqItemDto,
        routes::brokers_phase1::JobDlqReplayAckDto,
        routes::brokers_phase1::HostStorageStatusDto,
        api_gateway::oms::OmsWebhookPayloadDto,
        api_gateway::oms::OmsWebhookAckDto,
        api_gateway::oms::PendingApprovalOrderDto,
        api_gateway::oms::ApprovalDecisionRequestDto,
        api_gateway::oms::ApprovalDecisionAckDto,
        api_gateway::policies::ActivePolicyResponseDto,
        api_gateway::policies::PolicyRuntimeStateDto,
        api_gateway::policies::PolicyDryRunRequestDto,
        api_gateway::policies::LooseningViolationDto,
        api_gateway::policies::LooseningReportDto,
        api_gateway::policies::ShadowedRuleWarningDto,
        api_gateway::policies::ImpactedDecisionDto,
        api_gateway::policies::PolicyDryRunReportDto,
        api_gateway::policies::ActivatePolicyRequestDto,
        api_gateway::policies::ActivatePolicyAckDto,
        api_gateway::oob_kill::OobKillTripRequestDto,
        api_gateway::oob_kill::KillLatchStatusDto,
        api_gateway::oob_kill::RearmPreflightRequestDto,
        api_gateway::oob_kill::RearmPreflightResponseDto,
        api_gateway::oob_kill::RearmConfirmRequestDto,
        api_gateway::oob_kill::RearmConfirmResponseDto,
        api_gateway::governance::MatrixCellDto,
        api_gateway::governance::GovernanceMatrixDto,
        api_gateway::governance::CreateDossierRequestDto,
        api_gateway::governance::DossierCheckDto,
        api_gateway::governance::PromotionDossierDto,
        api_gateway::governance::ApproveDossierRequestDto,
        api_gateway::governance::ApproveDossierAckDto,
        api_gateway::governance::RejectDossierRequestDto,
        api_gateway::governance::RejectDossierAckDto,
        api_gateway::governance::DeploymentTransitionRequestDto,
        api_gateway::governance::DeploymentTransitionAckDto,
        api_gateway::execution_protection::ProtectionAlertEvent,
        api_gateway::execution_protection::DisasterSlLinkDto,
        api_gateway::execution_protection::OtrGuardSnapshotDto,
        api_gateway::execution_protection::SlippageGuardSnapshotDto,
        api_gateway::execution_protection::MppCollarConfigDto,
        api_gateway::execution_protection::CloudDeadmanStatusDto,
        api_gateway::execution_protection::ExecutionProtectionSnapshotDto,
        api_gateway::execution_protection::ExecutionIncidentDto,
        api_gateway::execution_protection::ExecutionIncidentsPageDto,
        api_gateway::chaos::ChaosScorecardRowDto,
        api_gateway::chaos::ChaosScorecardsListDto,
        api_gateway::compute::ComputeParityRunDto,
        api_gateway::compute::ComputeStatusDto,
        api_gateway::registry::RegistryCoverageDimsDto,
        api_gateway::registry::RegistryCoverageCellDto,
        api_gateway::registry::RegistryCoverageMatrixDto,
        api_gateway::registry::RegistryGlobalCounterDto,
        api_gateway::registry::RegistryCountersListDto,
        api_gateway::registry::RegistryTrialDetailDto,
        api_gateway::registry::RegistryInvalidateRequestDto,
        api_gateway::registry::RegistryInvalidateAckDto,
        api_gateway::registry::RegistryMemoStatsDto,
        api_gateway::strategies::CreateDiscoveryCampaignReqDto,
        api_gateway::strategies::DiscoveryCampaignAckDto,
        api_gateway::strategies::StrategyIrDetailDto,
        api_gateway::strategies::DiscoveryCapitalSpecDto,
        api_gateway::strategies::StrategyGauntletReportDto,
        api_gateway::positions::PositionTrancheDto,
        api_gateway::positions::ManagedPositionTranchesDto,
        api_gateway::positions::AdjustmentAttributionBucketDto,
        api_gateway::positions::PositionAdjustmentAttributionDto,
        api_gateway::ledger::LedgerDecisionRowDto,
        api_gateway::ledger::LedgerDecisionPageDto,
        api_gateway::ledger::TradeActionReplayDto,
        api_gateway::ledger::AttributionWaterfallDto,
        api_gateway::ledger::AltActionScoreDto,
        api_gateway::ledger::PostExitOutcomeDto,
        api_gateway::ledger::GhostTickPointDto,
        api_gateway::ledger::DecisionReplayDto,
        api_gateway::ledger::SimilarDecisionsReqDto,
        api_gateway::ledger::SimilarSetupHitDto,
        api_gateway::ledger::SimilarDecisionsRespDto,
        api_gateway::ledger::UpdateDecisionTagsReqDto,
        api_gateway::ledger::LatestPostMortemDto,
        api_gateway::ledger::CreateLedgerExportReqDto,
        api_gateway::ledger::LedgerExportHandleDto,
        api_gateway::journal::JournalRollupRowDto,
        api_gateway::journal::JournalRollupsRespDto,
        api_gateway::journal::JournalCalendarDayDto,
        api_gateway::journal::JournalCalendarRespDto,
        api_gateway::journal::TimingCurvePointDto,
        api_gateway::journal::ItemizedCostBreakdownDto,
        api_gateway::journal::TimingCounterfactualRespDto,
        api_gateway::journal::ModelComparisonRowDto,
        api_gateway::journal::ModelComparisonRespDto,
        api_gateway::journal::StrategyComparisonRowDto,
        api_gateway::journal::StrategyComparisonRespDto,
        api_gateway::journal::RlEvolutionSnapshotDto,
        api_gateway::journal::RlEvolutionRespDto,
        api_gateway::journal::PatchJournalTradeTagsReqDto,
        api_gateway::journal::PatchJournalTradeTagsRespDto,
        api_gateway::ai_engine::RecommendedMlxTierDto,
        api_gateway::ai_engine::GuardrailedAiJobDto,
        api_gateway::ai_engine::LocalAiEngineConfigDto,
        api_gateway::ai_engine::ProbeAiEngineReqDto,
        api_gateway::ai_engine::ProbeAiEngineRespDto,
        api_gateway::ai_engine::UpdateAiEngineReqDto,
        api_gateway::governance::StartBrokerMigrationReqDto,
        api_gateway::governance::StartBrokerMigrationAckDto,
        api_gateway::ml::MlModelScorecardDto,
        api_gateway::ml::StrategyMlModelsRespDto,
        api_gateway::ml::MlDriftRespDto,
        api_gateway::ml::ClearFallbackReqDto,
        api_gateway::ml::ClearFallbackAckDto,
        api_gateway::ml::RegimeAffinityCellDto,
        api_gateway::ml::RegimeStateRespDto,
        api_gateway::ml::AutoFactoryConfigDto,
        api_gateway::ml::AutoFactoryStatusDto,
        api_gateway::ml::ShadowSlotDto,
        api_gateway::ml::FunnelStageCountDto,
        api_gateway::ml::AutoFactoryFunnelRespDto,
        api_gateway::ml::AutoFactoryToggleReqDto,
        api_gateway::ml::AutoFactoryToggleRespDto,
        api_gateway::tax::ImportCsvRespDto,
        api_gateway::tax::AddTaxExpenseReqDto,
        api_gateway::tax::AddTaxExpenseRespDto,
        api_gateway::tax::LockFyReqDto,
        api_gateway::tax::LockFyRespDto,
        api_gateway::tax::TaxFySummaryRespDto,
        api_gateway::rl_closed_loop::RlRollbackReqDto,
        api_gateway::rl_closed_loop::RlRollbackRespDto,
        api_gateway::rl_closed_loop::ReplayManifestMixDto,
        api_gateway::rl_closed_loop::ClosedLoopStatusRespDto,
        api_gateway::rl_closed_loop::RlOpeEvaluationDto,
        api_gateway::rl_closed_loop::RlOpeEvaluationsRespDto,
        api_gateway::rl_closed_loop::RlFeedbackDirectiveDto,
        api_gateway::rl_closed_loop::RlFeedbackDirectivesRespDto,
        api_gateway::permutations::PremarketBrokerRiskDto,
        api_gateway::permutations::PremarketPlanRespDto,
        api_gateway::permutations::Top20CandidateDto,
        api_gateway::permutations::Top20QueueRespDto,
        api_gateway::permutations::ContiguousRuleWindowDto,
        api_gateway::permutations::ContiguousWindowsRespDto,
        api_gateway::permutations::BrokerRateGovernorDto,
        api_gateway::permutations::RateGovernorAuditRespDto,
        api_gateway::permutations::AutonomousRuleLedgerEntryDto,
        api_gateway::permutations::AutonomousRulesLedgerRespDto,
        api_gateway::permutations::YearlyCoverageRowDto,
        api_gateway::permutations::WsLaneHealthCardDto,
        api_gateway::permutations::Coverage5YrRespDto,
        api_gateway::permutations::SymbolExclusionRowDto,
        api_gateway::permutations::ExclusionsHistoryRespDto,
        api_gateway::permutations::SpeculativeBreakdownRespDto,
        api_gateway::permutations::AisTisVarianceRowDto,
        api_gateway::permutations::AisTisReconciliationRespDto,
        api_gateway::auth::BootstrapStateResponse,
        api_gateway::auth::OwnerSetupRequest,
        api_gateway::auth::OwnerSetupResponse,
        api_gateway::auth::C27LoginRequest,
        api_gateway::auth::RecoveryLoginRequest,
        api_gateway::auth::UnlockSessionRequest,
        api_gateway::auth::ChangePasswordRequest,
        api_gateway::auth::CreateApiKeyRequest,
        api_gateway::auth::CreateApiKeyResponse,
        api_gateway::vault::VaultInitializeResponse,
        api_gateway::vault::VaultUnsealRequest,
        api_gateway::vault::VaultUnsealUsbRequest,
        api_gateway::vault::VaultSealRequest,
        api_gateway::vault::PutSecretRequest,
        api_gateway::vault::RollbackSecretRequest,
        api_gateway::vault::CreateSnapshotRequest,
        api_gateway::vault::VerifySnapshotRequest,
        api_gateway::brokers::TotpPreviewRequest,
        api_gateway::brokers::PutBrokerCredentialsRequest,
        api_gateway::brokers::CompleteManualOAuthRequest,
        api_gateway::brokers::SetExecutionModeRequest,
        api_gateway::monitor::SavedMonitorViewDto,
        api_gateway::monitor::CreateSavedViewRequest,
        api_gateway::monitor::IncidentBookmarkDto,
        api_gateway::monitor::CreateBookmarkRequest,
        api_gateway::monitor::SilenceAlertRequest,
        api_gateway::monitor::ExportBundleRequest,
        api_gateway::monitor::MonitorLogBatchFrame,
        api_gateway::search_and_webhooks::GlobalSearchHitDto,
        api_gateway::search_and_webhooks::InboundWebhookReceiptDto,
        routes::analytics::ControlPlaneReadinessCheckDto,
        // FACTORY_ANCHOR:gateway_openapi_schemas
    ))
)]
struct ApiDoc;

fn api_router() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(login))
        .routes(routes!(logout))
        .routes(routes!(me))
        .routes(routes!(platform_meta))
        .routes(routes!(list_items, create_item))
        .routes(routes!(export_items))
        .routes(routes!(get_item, update_item, delete_item))
        .routes(routes!(list_jobs, create_job))
        .routes(routes!(cancel_job))
        .routes(routes!(list_job_runs))
        .routes(routes!(list_blobs, put_blob))
        .routes(routes!(get_blob, delete_blob))
        .routes(routes!(receive_alertmanager_webhook))
        .routes(routes!(list_audit_logs))
        .routes(routes!(list_trash_entries))
        .routes(routes!(restore_trash_entry))
        .routes(routes!(verify_inbound_webhook))
        .merge(routes::rules::router())
        .merge(routes::alerts_internal::router())
        .merge(routes::webhooks_telegram::router())
        .merge(routes::screener::router())
        .merge(routes::analytics::router())
        .merge(routes::ws_lanes::router())
        .merge(routes::storage_tiering::router())
        .merge(routes::brokers_phase1::router())
        .merge(api_gateway::oms::router())
        .merge(api_gateway::policies::router())
        .merge(api_gateway::oob_kill::router())
        .merge(api_gateway::governance::router())
        .merge(api_gateway::execution_protection::router())
        .merge(api_gateway::chaos::router())
        .merge(api_gateway::compute::router())
        .merge(api_gateway::registry::router())
        .merge(api_gateway::strategies::router())
        .merge(api_gateway::positions::router())
        .merge(api_gateway::ledger::router())
        .merge(api_gateway::journal::router())
        .merge(api_gateway::ai_engine::router())
        .merge(api_gateway::ml::router())
        .merge(api_gateway::tax::router())
        .merge(api_gateway::rl_closed_loop::router())
        .merge(api_gateway::permutations::router())
        .merge(api_gateway::auth::router_main_supplement())
        .merge(api_gateway::vault::router())
        .merge(api_gateway::brokers::router())
        .merge(api_gateway::monitor::router())
        .merge(api_gateway::search_and_webhooks::router())
    // FACTORY_ANCHOR:gateway_routes
}

fn build_app(state: AppState, auth_mw_state: AuthMiddlewareState) -> Router {
    let service_name = resolve_service_name(&state.config);
    let project_name = state.config.project_name.clone();
    let timeout = std::time::Duration::from_secs(state.config.http_server_timeout_secs);
    let (router, mut api) = api_router().split_for_parts();
    api.info.title = format!("{project_name} — {service_name}");

    let openapi_json = Arc::new(api);
    let zt_bridge_state = api_gateway::zero_trust::ZeroTrustMiddlewareState {
        auth: state.c27_auth.clone(),
        config: Arc::clone(&state.config),
        strict_session_only: false,
    };
    let app: Router = router
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/metrics", get(metrics_handler))
        .route(
            "/ws/v1/market-data",
            get(ws::market_data::market_data_ws_handler),
        )
        .route("/ws/v1/stream", get(ws::stream::ui_stream_ws_handler))
        .route(
            "/openapi.json",
            get({
                let doc = Arc::clone(&openapi_json);
                move || {
                    let doc = Arc::clone(&doc);
                    async move { Json((*doc).clone()) }
                }
            }),
        )
        .layer(axum_middleware::from_fn_with_state(
            state.clone(),
            crate::middleware::idempotency::enforce_idempotency_key,
        ))
        .layer(axum_middleware::from_fn_with_state(
            state.clone(),
            crate::middleware::auth::enforce_csrf_token,
        ))
        .layer(axum_middleware::from_fn_with_state(
            auth_mw_state,
            require_auth_with_revocation,
        ))
        .layer(axum_middleware::from_fn_with_state(
            zt_bridge_state,
            api_gateway::zero_trust::zero_trust_bridge_middleware,
        ))
        .with_state(state);
    app_http::observe_router_with_timeout(app, service_name, timeout)
}

#[allow(clippy::print_stdout)]
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if std::env::args().any(|a| a == "--dump-openapi") {
        let (_, api) = api_router().split_for_parts();
        println!("{}", serde_json::to_string_pretty(&api)?);
        return Ok(());
    }
    let config = hydrate_and_validate_config("api-gateway").await?;
    SecretScrubber::self_test_canaries()?;
    let service_name = resolve_service_name(&config);
    let _log_guard = app_telemetry::init(&service_name, &config)?;
    let config = Arc::new(config);

    let db = DbPool::connect(&config).await?;
    let redis = RedisPool::connect(&config)?;
    let http = HttpClientPool::build(&config)?;
    let notifier = build_notifier(&config, http.clone());
    let queue = QueuePool::connect(&config).await?;
    let publisher = JetStreamPublisher::new(queue);
    publisher.ensure_stream(&config.nats_stream_name).await?;

    let async_pool = AsyncTaskPool::new(config.async_pool_max_concurrency);
    let job_store: Arc<dyn app_jobs::JobStore> = Arc::new(SeaOrmJobStore::new(db.clone()));
    let jobs = JobEngine::new(
        Arc::clone(&job_store),
        Arc::new(JobRegistry::new()),
        async_pool.clone(),
    );
    let storage: Arc<dyn BlobStore> = Arc::new(LocalFsBlobStore::new(&config.storage_local_dir));
    let audit: Arc<dyn AuditStore> = Arc::new(SeaOrmAuditStore::new(db.clone()));
    let cache: Arc<dyn CacheStore> = Arc::new(PooledRedisCache::new(redis, service_name.clone()));

    let concrete_auth = Arc::new(SingleOwnerAuth::from_config(&config));
    let auth_mw_state = AuthMiddlewareState {
        auth: concrete_auth.clone() as Arc<dyn AuthProvider>,
        revocation_cache: Some(Arc::clone(&cache)),
    };
    let rules_snapshot = tf_rules::seeds::build_seeded_2021_2026_snapshot()?;
    let rules = Arc::new(tf_rules::RulesSnapshotHandle::new(rules_snapshot));
    let c12_store: Arc<dyn NotificationStore> = Arc::new(SeaOrmNotificationStore::new(db.clone()));
    let c12_dispatcher = Arc::new(C12Dispatcher::new(
        c12_store,
        vec![Arc::new(LoopbackEmailAdapter::new("owner@truefill.local"))],
        DispatcherConfig::default(),
    ));
    let tg_allowed_id: i64 = 10_001;
    let telegram_handler = Arc::new(TelegramCommandHandler::new(
        TelegramWebhookConfig {
            webhook_secret: config.owner_api_key.clone(),
            allowed_chat_ids: vec![tg_allowed_id],
            allowed_user_ids: vec![tg_allowed_id],
            nonce_hmac_key: config.auth_signing_key.clone(),
            totp_seed: Some(config.auth_signing_key.clone()),
            oob_kill_url: DEFAULT_OOB_KILL_URL.to_string(),
        },
        Arc::new(InMemoryNonceStore::default()),
        Arc::new(HttpOobKillForwarder::new(
            http.clone(),
            DEFAULT_OOB_KILL_URL,
        )),
        Arc::clone(&audit),
        Some(Arc::clone(&c12_dispatcher)),
    ));
    let events: Arc<dyn EventPublisher> = Arc::new(publisher);
    let oms_state = api_gateway::oms::OmsGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&audit),
    );
    let policies_state = api_gateway::policies::PoliciesGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&events),
        Arc::clone(&audit),
        Arc::clone(&rules),
        Arc::clone(&c12_dispatcher),
    );
    let shm_latch = tf_shm::ShmKillLatch::open_existing("/tf_kill_watchdog_v1")
        .ok()
        .map(Arc::new);
    let oob_kill_state = api_gateway::oob_kill::OobKillGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&events),
        Arc::clone(&audit),
        shm_latch,
    );
    let cert_signer =
        api_gateway::governance::GovernanceGatewayState::default_local_signer(&config);
    let governance_state = api_gateway::governance::GovernanceGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&events),
        Arc::clone(&audit),
        cert_signer,
    );
    let execution_protection_state =
        api_gateway::execution_protection::ExecutionProtectionGatewayState::new(Arc::clone(
            &c12_dispatcher,
        ));
    let registry_state = api_gateway::registry::RegistryGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&audit),
    );
    let strategies_state = api_gateway::strategies::StrategiesGatewayState::new(Arc::clone(&audit));
    let positions_state = api_gateway::positions::PositionsGatewayState::new();
    let ledger_state = api_gateway::ledger::LedgerGatewayState::new(Arc::clone(&audit));
    let journal_state =
        api_gateway::journal::JournalGatewayState::new(Arc::clone(&audit), Arc::clone(&events));
    let ai_engine_state = api_gateway::ai_engine::AiEngineGatewayState::new(
        &config,
        http.clone(),
        Arc::clone(&audit),
    );
    let ml_state = api_gateway::ml::MlGatewayState::new(
        Arc::clone(&config),
        Arc::clone(&cache),
        Arc::clone(&events),
        Arc::clone(&audit),
    );
    let tax_state = api_gateway::tax::TaxGatewayState::new(Arc::clone(&config), Arc::clone(&audit));
    let rl_closed_loop_state = api_gateway::rl_closed_loop::RlClosedLoopGatewayState::new(
        Arc::clone(&audit),
        Arc::clone(&events),
    );
    let c27_auth_state = api_gateway::auth::AuthGatewayState::new(&config, Arc::clone(&cache))
        .with_legacy_auth(
            Arc::clone(&concrete_auth) as Arc<dyn AuthProvider>,
            Arc::clone(&cache),
        );
    let c25_vault_state = api_gateway::vault::VaultGatewayState::new(
        &config,
        c27_auth_state.clone(),
        std::env::temp_dir().join("truefill_vault_snapshots"),
    );
    let c24_brokers_state = api_gateway::brokers::BrokersHubGatewayState::new(
        &config,
        http.clone(),
        Arc::clone(&cache),
        Arc::clone(&events),
        c27_auth_state.clone(),
    );
    let c26_monitor_state =
        api_gateway::monitor::MonitorGatewayState::new(&config, http.clone(), Arc::clone(&cache));
    let search_and_webhooks_state =
        api_gateway::search_and_webhooks::SearchAndWebhooksGatewayState::new(
            c24_brokers_state.clone(),
            c25_vault_state.clone(),
            c26_monitor_state.clone(),
        );
    let state = AppState {
        config: Arc::clone(&config),
        auth: concrete_auth,
        items: ItemRepository::new(db.clone()),
        db,
        cache,
        events,
        http,
        notifier,
        audit,
        jobs,
        job_store,
        storage,
        login_limiter: RateLimiter::new(10, std::time::Duration::from_secs(60)),
        async_pool,
        rules,
        c12_dispatcher,
        telegram_handler,
        market_data_subs: ws::market_data::MarketDataSubRegistry::default(),
        ui_stream_hub: ws::stream::UiStreamHub::default(),
        screener: routes::screener::ScreenerGatewayState::default(),
        analytics: routes::analytics::AnalyticsGatewayState::default(),
        ws_lane_router: routes::ws_lanes::build_default_ws_lane_router(),
        brokers_phase1: routes::brokers_phase1::BrokersPhase1State::default(),
        oms: oms_state,
        policies: policies_state,
        oob_kill: oob_kill_state,
        governance: governance_state,
        execution_protection: execution_protection_state,
        chaos: api_gateway::chaos::ChaosScorecardsGatewayState::default(),
        compute: api_gateway::compute::ComputeGatewayState::new(),
        registry: registry_state,
        strategies: strategies_state,
        positions: positions_state,
        ledger: ledger_state,
        journal: journal_state,
        ai_engine: ai_engine_state,
        ml: ml_state,
        tax: tax_state,
        rl_closed_loop: rl_closed_loop_state,
        c27_auth: c27_auth_state,
        c25_vault: c25_vault_state,
        c24_brokers: c24_brokers_state,
        c26_monitor: c26_monitor_state,
        search_and_webhooks: search_and_webhooks_state,
        metrics: _log_guard.metrics.clone(),
    };

    let app = build_app(state, auth_mw_state);

    let listener = TcpListener::bind(&config.api_gateway_bind).await?;
    tracing::info!(bind = %config.api_gateway_bind, "api-gateway listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(app_http::shutdown_signal(service_name.clone()))
    .await?;
    Ok(())
}

async fn healthz(State(state): State<AppState>) -> impl IntoResponse {
    Json(HealthStatus {
        service: resolve_service_name(&state.config),
        status: "ok".to_string(),
        checks: Vec::new(),
    })
}

async fn readyz(State(state): State<AppState>) -> impl IntoResponse {
    let dep_timeout = std::time::Duration::from_secs(2);
    let db_fut = tokio::time::timeout(dep_timeout, state.db.ping());
    let redis_fut = tokio::time::timeout(dep_timeout, state.cache.ping());
    let openbao_fut = tokio::time::timeout(
        dep_timeout,
        check_openbao_health(
            &state.http,
            &state.config.openbao_addr,
            state.config.is_production(),
        ),
    );
    let (db_res, redis_res, openbao_res) = tokio::join!(db_fut, redis_fut, openbao_fut);

    let nats_ok = state.events.is_healthy();
    let checks = vec![
        to_status(
            "db",
            db_res.unwrap_or_else(|_| Err(AppError::Unavailable("db ping timeout".to_string()))),
        ),
        to_status(
            "redis",
            redis_res
                .unwrap_or_else(|_| Err(AppError::Unavailable("redis ping timeout".to_string()))),
        ),
        DependencyStatus {
            name: "nats".to_string(),
            ok: nats_ok,
            detail: (!nats_ok).then(|| "disconnected".to_string()),
        },
        to_status(
            "openbao",
            openbao_res
                .unwrap_or_else(|_| Err(AppError::Unavailable("openbao timeout".to_string()))),
        ),
    ];

    let all_ok = checks.iter().all(|c| c.ok);
    let status = if all_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        status,
        Json(HealthStatus {
            service: resolve_service_name(&state.config),
            status: if all_ok { "ok" } else { "degraded" }.to_string(),
            checks,
        }),
    )
}

fn client_ip_key(
    headers: &HeaderMap,
    peer: Option<&SocketAddr>,
    trust_proxy_headers: bool,
) -> String {
    if trust_proxy_headers {
        // Use the rightmost proxy-appended entry so clients cannot spoof leftmost X-Forwarded-For values.
        if let Some(ip) = headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|raw| raw.split(',').next_back())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return ip.to_string();
        }
    }
    peer.map_or_else(|| "local".to_string(), |addr| addr.ip().to_string())
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Authenticated session issued", body = AuthStatusDto),
        (status = 401, description = "Invalid credentials", body = ErrorBody),
        (status = 429, description = "Rate limit exceeded", body = ErrorBody)
    )
)]
async fn login(
    State(state): State<AppState>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    req_headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let ip_key = client_ip_key(
        &req_headers,
        peer.as_ref().map(|Extension(ConnectInfo(addr))| addr),
        state.config.trust_proxy_headers,
    );
    let limit_key = format!("{ip_key}:{}", req.username);
    state.login_limiter.check(&limit_key).await?;
    let (token, principal) = state.auth.login_async(&req.username, &req.password).await?;
    let secure = if state.config.session_cookie_secure() {
        "; Secure"
    } else {
        ""
    };
    let cookie = format!(
        "{SESSION_COOKIE_NAME}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}{secure}",
        state.config.auth_session_ttl_secs
    );
    let csrf_token =
        crate::middleware::auth::derive_csrf_token(state.config.auth_signing_key.expose(), &token);
    let csrf_cookie = format!(
        "{}={csrf_token}; Path=/; SameSite=Strict; Max-Age={}{secure}",
        crate::middleware::auth::CSRF_COOKIE_NAME,
        state.config.auth_session_ttl_secs
    );
    let mut headers = HeaderMap::new();
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        headers.append(SET_COOKIE, val);
    }
    if let Ok(val) = HeaderValue::from_str(&csrf_cookie) {
        headers.append(SET_COOKIE, val);
    }
    if let Ok(val) = HeaderValue::from_str(&csrf_token) {
        headers.insert(crate::middleware::auth::CSRF_HEADER, val);
    }
    Ok((
        headers,
        Json(AuthStatusDto {
            authenticated: true,
            subject: principal.subject,
            method: principal.method,
        }),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    responses((status = 204, description = "Session cleared and revoked server-side"))
)]
async fn logout(State(state): State<AppState>, req_headers: HeaderMap) -> impl IntoResponse {
    if let Some(token) = extract_session_token(&req_headers) {
        let ttl = state.config.auth_session_ttl_secs.max(1);
        let key = revoked_session_cache_key(&token);
        if let Err(err) = state.cache.set_raw(&key, "1", ttl).await {
            tracing::warn!(error = %err, "failed to record session revocation in cache");
        }
    }
    let mut headers = HeaderMap::new();
    let secure = if state.config.session_cookie_secure() {
        "; Secure"
    } else {
        ""
    };
    let clear =
        format!("{SESSION_COOKIE_NAME}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{secure}");
    if let Ok(val) = HeaderValue::from_str(&clear) {
        headers.append(SET_COOKIE, val);
    }
    let clear_csrf = format!(
        "{}=; Path=/; SameSite=Strict; Max-Age=0{secure}",
        crate::middleware::auth::CSRF_COOKIE_NAME
    );
    if let Ok(val) = HeaderValue::from_str(&clear_csrf) {
        headers.append(SET_COOKIE, val);
    }
    (StatusCode::NO_CONTENT, headers)
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    responses((status = 200, description = "Current authenticated owner", body = AuthStatusDto))
)]
async fn me(
    State(state): State<AppState>,
    req_headers: HeaderMap,
    Extension(principal): Extension<AuthPrincipal>,
) -> impl IntoResponse {
    let mut headers = HeaderMap::new();
    if let Some(session_token) = extract_session_token(&req_headers) {
        let csrf = crate::middleware::auth::derive_csrf_token(
            state.config.auth_signing_key.expose(),
            &session_token,
        );
        if let Ok(val) = HeaderValue::from_str(&csrf) {
            headers.insert(crate::middleware::auth::CSRF_HEADER, val);
        }
    }
    (
        headers,
        Json(AuthStatusDto {
            authenticated: true,
            subject: principal.subject,
            method: principal.method,
        }),
    )
}

#[utoipa::path(
    get,
    path = "/api/v1/meta",
    responses((status = 200, description = "Platform and microservice naming metadata", body = PlatformMetaDto))
)]
async fn platform_meta(State(state): State<AppState>) -> Json<PlatformMetaDto> {
    Json(PlatformMetaDto {
        project_name: state.config.project_name.clone(),
        service_name: resolve_service_name(&state.config),
        environment: state.config.app_env.clone(),
        services: ServiceNamesDto {
            api_gateway: state.config.api_gateway_name.clone(),
            event_worker: state.config.event_worker_name.clone(),
            ml_service: state.config.ml_service_name.clone(),
            migrator: state.config.migrator_name.clone(),
            ui: state.config.ui_name.clone(),
        },
    })
}

fn to_status(name: &str, res: app_core::AppResult<()>) -> DependencyStatus {
    match res {
        Ok(()) => DependencyStatus {
            name: name.to_string(),
            ok: true,
            detail: None,
        },
        Err(err) => DependencyStatus {
            name: name.to_string(),
            ok: false,
            detail: Some(err.public_message()),
        },
    }
}

async fn metrics_handler(State(state): State<AppState>) -> impl IntoResponse {
    render_metrics(&state.metrics)
}

#[utoipa::path(
    get,
    path = "/api/v1/items",
    params(ListQuery),
    responses((status = 200, description = "Paginated items", body = ItemPageDto))
)]
async fn list_items(
    State(state): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<Json<ItemPageDto>, ApiError> {
    let page_req = PageRequest {
        page: q.page.unwrap_or(1),
        per_page: q.per_page.unwrap_or(20),
    };
    let res = state
        .async_pool
        .run_bounded(state.items.list(page_req))
        .await??;
    Ok(Json(ItemPageDto {
        items: res.items.into_iter().map(ItemDto::from).collect(),
        page: res.page,
        per_page: res.per_page,
        total: res.total,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/items",
    request_body = CreateItemRequest,
    responses(
        (status = 201, description = "Item created", body = ItemDto),
        (status = 400, description = "Validation error", body = ErrorBody)
    )
)]
async fn create_item(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthPrincipal>,
    req_corr: Option<Extension<RequestCorrelationId>>,
    Json(payload): Json<CreateItemRequest>,
) -> Result<(StatusCode, Json<ItemDto>), ApiError> {
    let mut ctx = RequestContext::new(resolve_service_name(&state.config));
    if let Some(Extension(rid)) = req_corr
        && let Some(parsed) = rid.as_uuid()
    {
        ctx.correlation_id = parsed;
    }
    let name = validate_non_empty("name", &payload.name, 255)?;
    let metadata = if payload.metadata.is_null() {
        serde_json::json!({})
    } else {
        payload.metadata
    };
    let model = state
        .async_pool
        .run_bounded(state.items.create(name, payload.description, metadata))
        .await??;
    let dto = ItemDto::from(model);

    if let Err(err) = state
        .audit
        .append_audit(NewAuditEntry {
            actor: principal.subject,
            action: "item.created".to_string(),
            entity_type: "item".to_string(),
            entity_id: dto.id.to_string(),
            payload: serde_json::json!({ "name": dto.name }),
        })
        .await
    {
        tracing::warn!(error = %err, item_id = %dto.id, "audit log failed on item create");
    }

    if let Err(err) = set_json(
        state.cache.as_ref(),
        &format!("item:{}", dto.id),
        &dto,
        jittered_ttl(state.config.redis_default_ttl_secs),
    )
    .await
    {
        tracing::warn!(error = %err, item_id = %dto.id, "cache warm failed after item creation");
    }

    if let Err(err) = publish_event(
        state.events.as_ref(),
        subjects::ITEM_CREATED,
        ctx.correlation_id,
        &dto,
    )
    .await
    {
        tracing::warn!(error = %err, item_id = %dto.id, "event publish failed after item creation");
    }

    Ok((StatusCode::CREATED, Json(dto)))
}

#[utoipa::path(
    get,
    path = "/api/v1/items/{id}",
    params(("id" = Uuid, Path, description = "Item UUID")),
    responses(
        (status = 200, description = "Item found", body = ItemDto),
        (status = 404, description = "Item not found", body = ErrorBody)
    )
)]
async fn get_item(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ItemDto>, ApiError> {
    let key = format!("item:{id}");
    let items = state.items.clone();
    let async_pool = state.async_pool.clone();
    let dto = get_or_load_json(
        state.cache.as_ref(),
        &key,
        state.config.redis_default_ttl_secs,
        || async move {
            let found = async_pool
                .run_bounded(items.find_by_id(id))
                .await??
                .ok_or_else(|| AppError::NotFound(format!("item {id} not found")))?;
            Ok(ItemDto::from(found))
        },
    )
    .await?;
    Ok(Json(dto))
}

#[utoipa::path(
    put,
    path = "/api/v1/items/{id}",
    params(("id" = Uuid, Path, description = "Item UUID")),
    request_body = CreateItemRequest,
    responses(
        (status = 200, description = "Item updated", body = ItemDto),
        (status = 404, description = "Item not found", body = ErrorBody)
    )
)]
async fn update_item(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthPrincipal>,
    Path(id): Path<Uuid>,
    Json(payload): Json<CreateItemRequest>,
) -> Result<Json<ItemDto>, ApiError> {
    let name = validate_non_empty("name", &payload.name, 255)?;
    let metadata = if payload.metadata.is_null() {
        serde_json::json!({})
    } else {
        payload.metadata
    };
    let updated = state
        .async_pool
        .run_bounded(state.items.update(id, name, payload.description, metadata))
        .await??
        .ok_or_else(|| AppError::NotFound(format!("item {id} not found")))?;
    let dto = ItemDto::from(updated);
    if let Err(err) = state.cache.del(&format!("item:{id}")).await {
        tracing::warn!(error = %err, item_id = %id, "cache invalidation failed after item update");
    }
    if let Err(err) = state
        .audit
        .append_audit(NewAuditEntry {
            actor: principal.subject,
            action: "item.updated".to_string(),
            entity_type: "item".to_string(),
            entity_id: id.to_string(),
            payload: serde_json::json!({ "name": dto.name }),
        })
        .await
    {
        tracing::warn!(error = %err, item_id = %id, "audit log failed on item update");
    }
    Ok(Json(dto))
}

#[utoipa::path(
    delete,
    path = "/api/v1/items/{id}",
    params(("id" = Uuid, Path, description = "Item UUID")),
    responses((status = 204, description = "Deleted"), (status = 404, description = "Not found"))
)]
async fn delete_item(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthPrincipal>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let tx = state
        .db
        .conn()
        .begin()
        .await
        .map_err(|e| AppError::Database(format!("begin delete tx failed: {e}")))?;
    let existing = ItemRepository::find_by_id_with_conn(&tx, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("item {id} not found")))?;
    let snapshot = serde_json::json!({
        "id": existing.id,
        "name": existing.name,
        "description": existing.description,
        "metadata": existing.metadata,
    });
    SeaOrmAuditStore::move_to_trash_with_conn(
        &tx,
        NewTrashEntry {
            entity_type: "item".to_string(),
            entity_id: id.to_string(),
            actor: principal.subject.clone(),
            snapshot,
            retention_days: 30,
        },
    )
    .await?;
    let removed = ItemRepository::delete_with_conn(&tx, id).await?;
    if !removed {
        return Err(ApiError::new(AppError::NotFound(format!(
            "item {id} not found"
        ))));
    }
    SeaOrmAuditStore::append_audit_with_conn(
        &tx,
        NewAuditEntry {
            actor: principal.subject,
            action: "item.deleted".to_string(),
            entity_type: "item".to_string(),
            entity_id: id.to_string(),
            payload: serde_json::json!({ "name": existing.name }),
        },
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| AppError::Database(format!("commit delete tx failed: {e}")))?;
    if let Err(err) = state.cache.del(&format!("item:{id}")).await {
        tracing::warn!(error = %err, item_id = %id, "cache invalidation failed after item deletion");
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/jobs",
    responses((status = 200, description = "Recent background and scheduled jobs", body = Vec<JobDto>))
)]
async fn list_jobs(State(state): State<AppState>) -> Result<Json<Vec<JobDto>>, ApiError> {
    let items = state.jobs.list(100).await?;
    Ok(Json(items.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/jobs",
    request_body = CreateJobRequest,
    responses(
        (status = 201, description = "Job enqueued (executed by event-worker scheduler)", body = JobDto),
        (status = 400, description = "Validation error", body = ErrorBody)
    )
)]
async fn create_job(
    State(state): State<AppState>,
    Json(req): Json<CreateJobRequest>,
) -> Result<(StatusCode, Json<JobDto>), ApiError> {
    let name = validate_non_empty("name", &req.name, 255)?;
    let kind = validate_non_empty("kind", &req.kind, 128)?;
    let extra_kinds: &[&str] = &[
        // FACTORY_ANCHOR:gateway_job_kinds
    ];
    if !app_jobs::BUILTIN_SYSTEM_JOB_KINDS.contains(&kind.as_str())
        && !extra_kinds.contains(&kind.as_str())
    {
        return Err(ApiError::new(AppError::Validation(format!(
            "unknown background job kind '{kind}'"
        ))));
    }
    let schedule = app_jobs::parse_job_schedule(
        Some(req.schedule_type.as_str()),
        req.interval_secs,
        req.cron_expr.as_deref(),
    )?;
    let payload = if req.payload.is_null() {
        serde_json::json!({})
    } else {
        req.payload
    };
    let rec = state
        .job_store
        .create(JobSpec {
            name,
            kind,
            schedule,
            payload,
            max_attempts: req.max_attempts.clamp(1, 20),
        })
        .await?;
    app_telemetry::record_event("jobs_enqueued_total", "kind", rec.kind.clone());
    Ok((StatusCode::CREATED, Json(rec.into())))
}

#[utoipa::path(
    post,
    path = "/api/v1/jobs/{id}/cancel",
    params(("id" = Uuid, Path, description = "Job UUID")),
    responses((status = 200, description = "Cancellation request result", body = JobCancelResponse))
)]
async fn cancel_job(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<JobCancelResponse>, ApiError> {
    let cancelled = state.jobs.cancel(id).await?;
    Ok(Json(JobCancelResponse { id, cancelled }))
}

#[utoipa::path(
    get,
    path = "/api/v1/jobs/{id}/runs",
    params(("id" = Uuid, Path, description = "Job UUID")),
    responses((status = 200, description = "Job execution run history", body = Vec<JobRunDto>))
)]
async fn list_job_runs(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<JobRunDto>>, ApiError> {
    let runs = state.jobs.runs(id, 50).await?;
    Ok(Json(runs.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    get,
    path = "/api/v1/blobs",
    responses((status = 200, description = "List stored blob keys", body = BlobListDto))
)]
async fn list_blobs(State(state): State<AppState>) -> Result<Json<BlobListDto>, ApiError> {
    let keys = state.storage.list("").await?;
    Ok(Json(BlobListDto { keys }))
}

#[utoipa::path(
    post,
    path = "/api/v1/blobs",
    request_body = PutBlobRequest,
    responses(
        (status = 201, description = "Blob stored", body = BlobObjectDto),
        (status = 400, description = "Validation error", body = ErrorBody)
    )
)]
async fn put_blob(
    State(state): State<AppState>,
    Json(req): Json<PutBlobRequest>,
) -> Result<(StatusCode, Json<BlobObjectDto>), ApiError> {
    let key = validate_non_empty("key", &req.key, 255)?;
    let bytes = BASE64
        .decode(&req.content_base64)
        .map_err(|e| AppError::Validation(format!("invalid base64 payload: {e}")))?;
    if bytes.len() > 1024 * 1024 {
        return Err(ApiError::new(AppError::Validation(
            "blob exceeds 1 MiB JSON upload limit".to_string(),
        )));
    }
    let size_bytes = bytes.len();
    state.storage.put(&key, bytes).await?;
    Ok((
        StatusCode::CREATED,
        Json(BlobObjectDto {
            key,
            size_bytes,
            content_base64: None,
        }),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/blobs/{*key}",
    params(("key" = String, Path, description = "Blob key (supports nested slash paths)")),
    responses(
        (status = 200, description = "Blob retrieved", body = BlobObjectDto),
        (status = 404, description = "Blob not found", body = ErrorBody)
    )
)]
async fn get_blob(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<BlobObjectDto>, ApiError> {
    let data = state
        .storage
        .get(&key)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("blob '{key}' not found")))?;
    let size_bytes = data.len();
    Ok(Json(BlobObjectDto {
        key,
        size_bytes,
        content_base64: Some(BASE64.encode(data)),
    }))
}

#[utoipa::path(
    delete,
    path = "/api/v1/blobs/{*key}",
    params(("key" = String, Path, description = "Blob key (supports nested slash paths)")),
    responses((status = 204, description = "Blob deleted"), (status = 404, description = "Not found"))
)]
async fn delete_blob(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<StatusCode, ApiError> {
    let deleted = state.storage.delete(&key).await?;
    if !deleted {
        return Err(ApiError::new(AppError::NotFound(format!(
            "blob '{key}' not found"
        ))));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/alerts/webhook",
    request_body = AlertmanagerWebhookPayload,
    responses(
        (status = 200, description = "Alertmanager batch processed and forwarded", body = AlertWebhookAckDto),
        (status = 401, description = "Unauthorized", body = ErrorBody)
    )
)]
async fn receive_alertmanager_webhook(
    State(state): State<AppState>,
    Json(payload): Json<AlertmanagerWebhookPayload>,
) -> Result<Json<AlertWebhookAckDto>, ApiError> {
    let mut forwarded = 0usize;
    let mut failed = 0usize;
    let receiver = payload.receiver.as_deref().unwrap_or("owner-notify");

    for alert in &payload.alerts {
        let name = alert
            .labels
            .get("alertname")
            .map(String::as_str)
            .unwrap_or("UnnamedAlert");
        let service = alert
            .labels
            .get("service")
            .or_else(|| alert.labels.get("job"))
            .map(String::as_str)
            .unwrap_or("platform");
        let severity = match alert
            .labels
            .get("severity")
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("critical") => NotifySeverity::Critical,
            Some("warning") => NotifySeverity::Warning,
            _ => NotifySeverity::Info,
        };
        let summary = alert
            .annotations
            .get("summary")
            .or_else(|| alert.annotations.get("description"))
            .cloned()
            .unwrap_or_else(|| format!("alert status: {} (receiver: {receiver})", alert.status));
        let notification = Notification {
            title: format!("[{}] {name} ({service})", alert.status.to_ascii_uppercase()),
            message: summary,
            severity,
        };
        match state.notifier.send(&notification).await {
            Ok(()) => forwarded += 1,
            Err(err) => {
                failed += 1;
                tracing::warn!(
                    alert = name,
                    service,
                    error = %err,
                    "failed to forward alertmanager notification"
                );
            }
        }
    }

    tracing::info!(
        batch_status = %payload.status,
        receiver,
        forwarded,
        failed,
        "alertmanager webhook batch processed"
    );
    if failed > 0 && forwarded == 0 {
        return Err(ApiError::new(AppError::Upstream(format!(
            "failed to forward all {failed} alertmanager notification(s)"
        ))));
    }
    Ok(Json(AlertWebhookAckDto {
        forwarded,
        failed,
        status: if failed == 0 {
            "ok".to_string()
        } else {
            "partial".to_string()
        },
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/items/export",
    params(ExportQuery),
    responses(
        (status = 200, description = "Exported items in csv, json, or ndjson format", content_type = "text/plain"),
        (status = 400, description = "Unsupported format", body = ErrorBody)
    )
)]
async fn export_items(
    State(state): State<AppState>,
    Query(q): Query<ExportQuery>,
) -> Result<impl IntoResponse, ApiError> {
    const MAX_EXPORT_ROWS: u64 = 10_000;
    let raw_fmt = q.format.as_deref().unwrap_or("json");
    let fmt = TabularFormat::parse(raw_fmt)?;
    let (rows, truncated) = state
        .async_pool
        .run_bounded(state.items.list_for_export(MAX_EXPORT_ROWS))
        .await??;
    let all_dtos: Vec<ItemDto> = rows.into_iter().map(ItemDto::from).collect();
    let exported_count = all_dtos.len();
    let body = export_records(fmt, &all_dtos)?;
    let ext = match fmt {
        TabularFormat::Csv => "csv",
        TabularFormat::Json => "json",
        TabularFormat::Ndjson => "ndjson",
    };
    let mut headers = HeaderMap::new();
    if let Ok(val) = HeaderValue::from_str(fmt.content_type()) {
        headers.insert(axum::http::header::CONTENT_TYPE, val);
    }
    if let Ok(val) = HeaderValue::from_str(&exported_count.to_string()) {
        headers.insert("x-exported-rows", val);
    }
    if truncated {
        headers.insert("x-export-truncated", HeaderValue::from_static("true"));
        if let Ok(val) = HeaderValue::from_str(&MAX_EXPORT_ROWS.to_string()) {
            headers.insert("x-export-limit", val);
        }
    }
    if let Ok(val) = HeaderValue::from_str(&format!("attachment; filename=\"items.{ext}\"")) {
        headers.insert(axum::http::header::CONTENT_DISPOSITION, val);
    }
    Ok((headers, body))
}

#[utoipa::path(
    get,
    path = "/api/v1/audit",
    params(AuditQuery),
    responses((status = 200, description = "Immutable audit log entries", body = Vec<AuditEntryDto>))
)]
async fn list_audit_logs(
    State(state): State<AppState>,
    Query(q): Query<AuditQuery>,
) -> Result<Json<Vec<AuditEntryDto>>, ApiError> {
    let entries = state
        .audit
        .list_audit(q.limit.unwrap_or(100), q.entity_type.as_deref())
        .await?;
    Ok(Json(entries.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    get,
    path = "/api/v1/trash",
    params(TrashQuery),
    responses((status = 200, description = "Soft-deleted records in trash bin", body = Vec<TrashRecordDto>))
)]
async fn list_trash_entries(
    State(state): State<AppState>,
    Query(q): Query<TrashQuery>,
) -> Result<Json<Vec<TrashRecordDto>>, ApiError> {
    let entries = state
        .audit
        .list_trash(q.limit.unwrap_or(100), q.include_restored.unwrap_or(false))
        .await?;
    Ok(Json(entries.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/trash/{id}/restore",
    params(("id" = Uuid, Path, description = "Trash entry UUID")),
    responses(
        (status = 200, description = "Trash entry restored", body = RestoreTrashResponse),
        (status = 404, description = "Trash entry not found or already restored", body = ErrorBody)
    )
)]
async fn restore_trash_entry(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthPrincipal>,
    Path(id): Path<Uuid>,
) -> Result<Json<RestoreTrashResponse>, ApiError> {
    let tx = state
        .db
        .conn()
        .begin()
        .await
        .map_err(|e| AppError::Database(format!("begin restore tx failed: {e}")))?;
    let entry = SeaOrmAuditStore::restore_from_trash_with_conn(&tx, id)
        .await?
        .ok_or_else(|| {
            AppError::NotFound(format!("trash entry {id} not found, expired, or restored"))
        })?;
    if entry.entity_type != "item" {
        return Err(ApiError::new(AppError::Validation(format!(
            "restore not supported for entity_type '{}'",
            entry.entity_type
        ))));
    }
    let original_id = entry
        .snapshot
        .get("id")
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
        .or_else(|| Uuid::parse_str(&entry.entity_id).ok())
        .unwrap_or_else(Uuid::now_v7);
    if ItemRepository::find_by_id_with_conn(&tx, original_id)
        .await?
        .is_some()
    {
        return Err(ApiError::new(AppError::Conflict(format!(
            "item {original_id} already exists"
        ))));
    }
    let name = entry
        .snapshot
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("restored-item")
        .to_string();
    let description = entry
        .snapshot
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let metadata = entry
        .snapshot
        .get("metadata")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    let created =
        ItemRepository::create_with_id_and_conn(&tx, original_id, name, description, metadata)
            .await?;
    SeaOrmAuditStore::append_audit_with_conn(
        &tx,
        NewAuditEntry {
            actor: principal.subject,
            action: "item.restored".to_string(),
            entity_type: "item".to_string(),
            entity_id: created.id.to_string(),
            payload: serde_json::json!({ "trash_id": id }),
        },
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| AppError::Database(format!("commit restore tx failed: {e}")))?;
    if let Err(err) = state.cache.del(&format!("item:{}", created.id)).await {
        tracing::warn!(error = %err, item_id = %created.id, "cache invalidation failed after trash restore");
    }
    Ok(Json(RestoreTrashResponse {
        restored: true,
        trash_id: id,
        restored_entity_id: Some(created.id),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/webhooks/verify",
    request_body = WebhookVerifyRequest,
    responses((status = 200, description = "HMAC-SHA256 signature verification outcome", body = WebhookVerifyDto))
)]
async fn verify_inbound_webhook(
    State(state): State<AppState>,
    Json(req): Json<WebhookVerifyRequest>,
) -> Json<WebhookVerifyDto> {
    let Some(secret) = state
        .config
        .webhook_signing_secret
        .as_ref()
        .or(state.config.notify_webhook_secret.as_ref())
    else {
        return Json(WebhookVerifyDto {
            valid: false,
            detail: "webhook signing secret is not configured (set WEBHOOK_SIGNING_SECRET)"
                .to_string(),
        });
    };
    match verify_webhook_signature(
        secret,
        req.timestamp_secs,
        &req.signature,
        req.payload.as_bytes(),
        300,
    ) {
        Ok(()) => Json(WebhookVerifyDto {
            valid: true,
            detail: "signature verified within 300s window".to_string(),
        }),
        Err(err) => Json(WebhookVerifyDto {
            valid: false,
            detail: err.public_message(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_audit::InMemoryAuditStore;
    use app_cache::InMemoryCache;
    use app_core::SecretString;
    use app_events::RecordingPublisher;
    use app_jobs::InMemoryJobStore;
    use app_notify::RecordingNotifier;
    use app_notify::dispatcher::InMemoryNotificationStore;
    use app_storage::InMemoryBlobStore;
    use app_webhooks::sign_webhook_payload;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use metrics_exporter_prometheus::PrometheusBuilder;
    use tower::ServiceExt as _;

    pub(crate) struct TestCtx {
        pub(crate) app: Router,
        pub(crate) cfg: Arc<AppConfig>,
        pub(crate) state: AppState,
        pub(crate) c12_store: Arc<InMemoryNotificationStore>,
        notifier: Arc<RecordingNotifier>,
        audit: Arc<InMemoryAuditStore>,
    }

    pub(crate) fn test_app() -> TestCtx {
        let mut cfg = AppConfig::for_tests();
        cfg.service_name = "api-gateway".to_string();
        cfg.webhook_signing_secret = Some(SecretString::new("whsec-gateway-router-test-key"));
        let cfg = Arc::new(cfg);

        let db = DbPool::disconnected_for_tests();
        let http = HttpClientPool::build(&cfg).expect("http pool");
        let notifier = Arc::new(RecordingNotifier::default());
        let audit = Arc::new(InMemoryAuditStore::default());
        let cache: Arc<dyn CacheStore> = Arc::new(InMemoryCache::default());
        let job_store: Arc<dyn app_jobs::JobStore> = Arc::new(InMemoryJobStore::default());
        let async_pool = AsyncTaskPool::new(4);
        let jobs = JobEngine::new(
            Arc::clone(&job_store),
            Arc::new(JobRegistry::new()),
            async_pool.clone(),
        );
        let concrete_auth = Arc::new(SingleOwnerAuth::from_config(&cfg));
        let auth_mw_state = AuthMiddlewareState {
            auth: concrete_auth.clone() as Arc<dyn AuthProvider>,
            revocation_cache: Some(Arc::clone(&cache)),
        };
        let recorder = PrometheusBuilder::new().build_recorder();
        let rules_snapshot =
            tf_rules::seeds::build_seeded_2021_2026_snapshot().expect("seeded C10 snapshot");
        let c12_store = Arc::new(InMemoryNotificationStore::default());
        let c12_dispatcher = Arc::new(C12Dispatcher::new(
            c12_store.clone(),
            vec![Arc::new(LoopbackEmailAdapter::new("owner@truefill.local"))],
            DispatcherConfig::default(),
        ));
        let telegram_handler = Arc::new(TelegramCommandHandler::new(
            TelegramWebhookConfig {
                webhook_secret: cfg.owner_api_key.clone(),
                allowed_chat_ids: vec![10_001],
                allowed_user_ids: vec![10_001],
                nonce_hmac_key: cfg.auth_signing_key.clone(),
                totp_seed: Some(cfg.auth_signing_key.clone()),
                oob_kill_url: DEFAULT_OOB_KILL_URL.to_string(),
            },
            Arc::new(InMemoryNonceStore::default()),
            Arc::new(HttpOobKillForwarder::new(
                http.clone(),
                DEFAULT_OOB_KILL_URL,
            )),
            audit.clone(),
            Some(Arc::clone(&c12_dispatcher)),
        ));
        let events: Arc<dyn EventPublisher> = Arc::new(RecordingPublisher::default());
        let audit_dyn: Arc<dyn AuditStore> = audit.clone();
        let rules = Arc::new(tf_rules::RulesSnapshotHandle::new(rules_snapshot));
        let oms_state = api_gateway::oms::OmsGatewayState::new(
            Arc::clone(&cfg),
            Arc::clone(&cache),
            Arc::clone(&audit_dyn),
        );
        let policies_state = api_gateway::policies::PoliciesGatewayState::new(
            Arc::clone(&cfg),
            Arc::clone(&cache),
            Arc::clone(&events),
            Arc::clone(&audit_dyn),
            Arc::clone(&rules),
            Arc::clone(&c12_dispatcher),
        );
        let oob_kill_state = api_gateway::oob_kill::OobKillGatewayState::new(
            Arc::clone(&cfg),
            Arc::clone(&cache),
            Arc::clone(&events),
            Arc::clone(&audit_dyn),
            None,
        );
        let cert_signer =
            api_gateway::governance::GovernanceGatewayState::default_local_signer(&cfg);
        let governance_state = api_gateway::governance::GovernanceGatewayState::new(
            Arc::clone(&cfg),
            Arc::clone(&cache),
            Arc::clone(&events),
            Arc::clone(&audit_dyn),
            cert_signer,
        );
        let execution_protection_state =
            api_gateway::execution_protection::ExecutionProtectionGatewayState::new(Arc::clone(
                &c12_dispatcher,
            ));
        let registry_state = api_gateway::registry::RegistryGatewayState::new(
            Arc::clone(&cfg),
            Arc::clone(&cache),
            Arc::clone(&audit_dyn),
        );
        let strategies_state =
            api_gateway::strategies::StrategiesGatewayState::new(Arc::clone(&audit_dyn));
        let positions_state = api_gateway::positions::PositionsGatewayState::new();
        let ledger_state = api_gateway::ledger::LedgerGatewayState::new(Arc::clone(&audit_dyn));
        let journal_state = api_gateway::journal::JournalGatewayState::new(
            Arc::clone(&audit_dyn),
            Arc::clone(&events),
        );
        let ai_engine_state = api_gateway::ai_engine::AiEngineGatewayState::new(
            &cfg,
            http.clone(),
            Arc::clone(&audit_dyn),
        );
        let ml_state = api_gateway::ml::MlGatewayState::new(
            Arc::clone(&cfg),
            Arc::clone(&cache),
            Arc::clone(&events),
            Arc::clone(&audit_dyn),
        );
        let tax_state =
            api_gateway::tax::TaxGatewayState::new(Arc::clone(&cfg), Arc::clone(&audit_dyn));
        let rl_closed_loop_state = api_gateway::rl_closed_loop::RlClosedLoopGatewayState::new(
            Arc::clone(&audit_dyn),
            Arc::clone(&events),
        );
        let c27_auth_state = api_gateway::auth::AuthGatewayState::new(&cfg, Arc::clone(&cache))
            .with_legacy_auth(
                Arc::clone(&concrete_auth) as Arc<dyn AuthProvider>,
                Arc::clone(&cache),
            );
        let c25_vault_state = api_gateway::vault::VaultGatewayState::new(
            &cfg,
            c27_auth_state.clone(),
            std::env::temp_dir().join(format!("tf_main_test_snaps_{}", Uuid::now_v7())),
        );
        let c24_brokers_state = api_gateway::brokers::BrokersHubGatewayState::new(
            &cfg,
            http.clone(),
            Arc::clone(&cache),
            Arc::clone(&events),
            c27_auth_state.clone(),
        );
        let c26_monitor_state =
            api_gateway::monitor::MonitorGatewayState::new(&cfg, http.clone(), Arc::clone(&cache));
        let search_and_webhooks_state =
            api_gateway::search_and_webhooks::SearchAndWebhooksGatewayState::new(
                c24_brokers_state.clone(),
                c25_vault_state.clone(),
                c26_monitor_state.clone(),
            );
        let state = AppState {
            config: Arc::clone(&cfg),
            auth: concrete_auth,
            items: ItemRepository::new(db.clone()),
            db,
            cache,
            events,
            http,
            notifier: notifier.clone(),
            audit: audit_dyn,
            jobs,
            job_store,
            storage: Arc::new(InMemoryBlobStore::default()),
            login_limiter: RateLimiter::new(10, std::time::Duration::from_secs(60)),
            async_pool,
            rules,
            c12_dispatcher,
            telegram_handler,
            market_data_subs: ws::market_data::MarketDataSubRegistry::default(),
            ui_stream_hub: ws::stream::UiStreamHub::default(),
            screener: routes::screener::ScreenerGatewayState::default(),
            analytics: routes::analytics::AnalyticsGatewayState::default(),
            ws_lane_router: routes::ws_lanes::build_default_ws_lane_router(),
            brokers_phase1: routes::brokers_phase1::BrokersPhase1State::default(),
            oms: oms_state,
            policies: policies_state,
            oob_kill: oob_kill_state,
            governance: governance_state,
            execution_protection: execution_protection_state,
            chaos: api_gateway::chaos::ChaosScorecardsGatewayState::default(),
            compute: api_gateway::compute::ComputeGatewayState::new(),
            registry: registry_state,
            strategies: strategies_state,
            positions: positions_state,
            ledger: ledger_state,
            journal: journal_state,
            ai_engine: ai_engine_state,
            ml: ml_state,
            tax: tax_state,
            rl_closed_loop: rl_closed_loop_state,
            c27_auth: c27_auth_state,
            c25_vault: c25_vault_state,
            c24_brokers: c24_brokers_state,
            c26_monitor: c26_monitor_state,
            search_and_webhooks: search_and_webhooks_state,
            metrics: recorder.handle(),
        };
        TestCtx {
            app: build_app(state.clone(), auth_mw_state),
            cfg,
            state,
            c12_store,
            notifier,
            audit,
        }
    }

    pub(crate) async fn read_json(resp: axum::response::Response) -> serde_json::Value {
        let bytes = to_bytes(resp.into_body(), 1024 * 1024)
            .await
            .expect("body bytes");
        serde_json::from_slice(&bytes).expect("valid json")
    }

    #[tokio::test]
    async fn healthz_and_openapi_contract_parity() {
        let ctx = test_app();
        let h = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/healthz")
                    .header("x-request-id", "req-test-123")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(h.status(), StatusCode::OK);
        assert_eq!(
            h.headers()
                .get("x-request-id")
                .and_then(|v| v.to_str().ok()),
            Some("req-test-123")
        );
        assert_eq!(
            h.headers()
                .get("x-content-type-options")
                .and_then(|v| v.to_str().ok()),
            Some("nosniff")
        );

        let o = ctx
            .app
            .oneshot(
                Request::builder()
                    .uri("/openapi.json")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(o.status(), StatusCode::OK);
        let doc = read_json(o).await;
        for path in [
            "/api/v1/auth/login",
            "/api/v1/auth/logout",
            "/api/v1/auth/me",
            "/api/v1/meta",
            "/api/v1/items",
            "/api/v1/items/export",
            "/api/v1/jobs",
            "/api/v1/blobs",
            "/api/v1/alerts/webhook",
            "/api/v1/audit",
            "/api/v1/trash",
            "/api/v1/webhooks/verify",
        ] {
            assert!(
                doc["paths"].get(path).is_some(),
                "openapi missing path {path}"
            );
        }
    }

    #[tokio::test]
    async fn auth_login_me_logout_revocation_and_rate_limit() {
        let ctx = test_app();
        let unauth = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/meta")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        let login_body = serde_json::json!({
            "username": ctx.cfg.owner_username,
            "password": ctx.cfg.owner_password.expose(),
        })
        .to_string();
        let login_resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(login_body))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(login_resp.status(), StatusCode::OK);
        let set_cookie = login_resp
            .headers()
            .get(SET_COOKIE)
            .and_then(|v| v.to_str().ok())
            .expect("Set-Cookie header")
            .to_string();
        assert!(set_cookie.contains("HttpOnly"));
        let token = set_cookie
            .split(';')
            .next()
            .and_then(|kv| kv.strip_prefix(&format!("{SESSION_COOKIE_NAME}=")))
            .expect("session cookie token")
            .to_string();

        let me_ok = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/me")
                    .header("authorization", format!("Bearer {token}"))
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(me_ok.status(), StatusCode::OK);

        let logout_resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/logout")
                    .header("authorization", format!("Bearer {token}"))
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(logout_resp.status(), StatusCode::NO_CONTENT);

        let me_revoked = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/me")
                    .header("authorization", format!("Bearer {token}"))
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(me_revoked.status(), StatusCode::UNAUTHORIZED);

        // Exhaust 10 login attempts per minute and confirm 11th returns 429 + Retry-After.
        let bad_body = r#"{"username":"brute","password":"wrong"}"#;
        for _ in 0..10 {
            let r = ctx
                .app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/v1/auth/login")
                        .header("content-type", "application/json")
                        .body(Body::from(bad_body))
                        .expect("req"),
                )
                .await
                .expect("resp");
            assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        }
        let limited = ctx
            .app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(bad_body))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(limited.headers().get("retry-after").is_some());
    }

    #[tokio::test]
    async fn cookie_mutation_rejects_cross_origin_csrf() {
        let ctx = test_app();
        let (token, _) = ctx
            .cfg
            .owner_password
            .expose()
            .pipe(|pw| SingleOwnerAuth::from_config(&ctx.cfg).login(&ctx.cfg.owner_username, pw))
            .expect("login");

        let resp = ctx
            .app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/jobs")
                    .header("host", "localhost:8080")
                    .header("origin", "https://evil.example")
                    .header("cookie", format!("{SESSION_COOKIE_NAME}={token}"))
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"name":"x","kind":"sys.noop"}"#))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    }

    trait Pipe: Sized {
        fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
            f(self)
        }
    }
    impl<T> Pipe for T {}

    #[tokio::test]
    async fn jobs_crud_cancel_runs_and_validation() {
        let ctx = test_app();
        let api_key = ctx.cfg.owner_api_key.expose().to_string();

        let bad_kind = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/jobs")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"typo","kind":"sys.does_not_exist","schedule_type":"once"}"#,
                    ))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(bad_kind.status(), StatusCode::BAD_REQUEST);

        let created = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/jobs")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"nightly","kind":"sys.ensure_partitions","schedule_type":"interval","interval_secs":3600}"#,
                    ))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(created.status(), StatusCode::CREATED);
        let id = read_json(created).await["id"]
            .as_str()
            .expect("uuid")
            .to_string();

        let listed = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/jobs")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(listed.status(), StatusCode::OK);
        assert!(
            read_json(listed)
                .await
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r["id"].as_str() == Some(&id)))
        );

        let runs = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/jobs/{id}/runs"))
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(runs.status(), StatusCode::OK);
        assert_eq!(read_json(runs).await, serde_json::json!([]));

        let cancelled = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/jobs/{id}/cancel"))
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(cancelled.status(), StatusCode::OK);
        assert_eq!(read_json(cancelled).await["cancelled"], true);

        let bad_sched = ctx
            .app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/jobs")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"bad","kind":"k","schedule_type":"cron","cron_expr":"not-a-cron"}"#,
                    ))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(bad_sched.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn blobs_nested_key_round_trip_and_validation() {
        let ctx = test_app();
        let api_key = ctx.cfg.owner_api_key.expose().to_string();
        let b64 = BASE64.encode(b"hello nested blob");

        let put_body = serde_json::json!({
            "key": "docs/2026/report.txt",
            "content_base64": b64,
        })
        .to_string();
        let put_resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/blobs")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(put_body))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(put_resp.status(), StatusCode::CREATED);

        let list_resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/blobs")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(list_resp.status(), StatusCode::OK);
        let list_json = read_json(list_resp).await;
        assert!(
            list_json["keys"]
                .as_array()
                .is_some_and(|ks| ks.iter().any(|k| k == "docs/2026/report.txt"))
        );

        let get_resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/blobs/docs/2026/report.txt")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(get_resp.status(), StatusCode::OK);
        assert_eq!(
            read_json(get_resp).await["content_base64"].as_str(),
            Some(b64.as_str())
        );

        let del_resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/v1/blobs/docs/2026/report.txt")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(del_resp.status(), StatusCode::NO_CONTENT);

        let missing = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/blobs/docs/2026/report.txt")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);

        let bad_b64 = ctx
            .app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/blobs")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"key":"bad.bin","content_base64":"!!!not-b64!!!"}"#,
                    ))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(bad_b64.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn alertmanager_webhook_forwards_with_severity_via_apikey_header() {
        let ctx = test_app();
        let api_key = ctx.cfg.owner_api_key.expose().to_string();
        let payload = serde_json::json!({
            "status": "firing",
            "receiver": "owner-notify",
            "alerts": [
                {
                    "status": "firing",
                    "labels": { "alertname": "ServiceDown", "service": "ml-service", "severity": "critical" },
                    "annotations": { "summary": "ml-service unreachable" }
                },
                {
                    "status": "firing",
                    "labels": { "alertname": "BackgroundJobFailures", "job": "event-worker", "severity": "warning" },
                    "annotations": { "description": "job failed" }
                }
            ]
        })
        .to_string();

        let resp = ctx
            .app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/alerts/webhook")
                    .header("authorization", format!("ApiKey {api_key}"))
                    .header("content-type", "application/json")
                    .body(Body::from(payload))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(resp.status(), StatusCode::OK);
        let ack = read_json(resp).await;
        assert_eq!(ack["forwarded"], 2);
        assert_eq!(ack["failed"], 0);
        assert_eq!(ack["status"], "ok");

        let sent = ctx.notifier.sent.lock().await;
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[0].severity, NotifySeverity::Critical);
        assert_eq!(sent[1].severity, NotifySeverity::Warning);
    }

    #[tokio::test]
    async fn audit_and_trash_listing_returns_seeded_entries() {
        let ctx = test_app();
        let api_key = ctx.cfg.owner_api_key.expose().to_string();
        ctx.audit
            .append_audit(NewAuditEntry {
                actor: "owner".to_string(),
                action: "item.created".to_string(),
                entity_type: "item".to_string(),
                entity_id: "i-1".to_string(),
                payload: serde_json::json!({ "name": "alpha" }),
            })
            .await
            .expect("seed audit");
        ctx.audit
            .move_to_trash(NewTrashEntry {
                entity_type: "item".to_string(),
                entity_id: "i-2".to_string(),
                actor: "owner".to_string(),
                snapshot: serde_json::json!({ "name": "deleted" }),
                retention_days: 30,
            })
            .await
            .expect("seed trash");

        let audit_resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/audit?entity_type=item")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(audit_resp.status(), StatusCode::OK);
        assert_eq!(
            read_json(audit_resp).await.as_array().map(Vec::len),
            Some(1)
        );

        let trash_resp = ctx
            .app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/trash")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(trash_resp.status(), StatusCode::OK);
        assert_eq!(
            read_json(trash_resp).await.as_array().map(Vec::len),
            Some(1)
        );
    }

    #[tokio::test]
    async fn inbound_webhook_verify_accepts_valid_and_rejects_tampered() {
        let ctx = test_app();
        let api_key = ctx.cfg.owner_api_key.expose().to_string();
        let secret = ctx.cfg.webhook_signing_secret.as_ref().expect("wh secret");
        let now = Utc::now().timestamp();
        let raw_payload = r#"{"event":"order.paid","id":"42"}"#;
        let sig = sign_webhook_payload(secret, now, raw_payload.as_bytes()).expect("sign");

        let ok_body = serde_json::json!({
            "timestamp_secs": now,
            "signature": sig,
            "payload": raw_payload,
        })
        .to_string();
        let ok_resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/webhooks/verify")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(ok_body))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(ok_resp.status(), StatusCode::OK);
        assert_eq!(read_json(ok_resp).await["valid"], true);

        let tampered_body = serde_json::json!({
            "timestamp_secs": now,
            "signature": sig,
            "payload": r#"{"event":"order.paid","id":"99"}"#,
        })
        .to_string();
        let bad_resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/webhooks/verify")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(tampered_body))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(bad_resp.status(), StatusCode::OK);
        assert_eq!(read_json(bad_resp).await["valid"], false);

        let stale = now - 600;
        let stale_sig = sign_webhook_payload(secret, stale, raw_payload.as_bytes()).expect("sign");
        let stale_body = serde_json::json!({
            "timestamp_secs": stale,
            "signature": stale_sig,
            "payload": raw_payload,
        })
        .to_string();
        let stale_resp = ctx
            .app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/webhooks/verify")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(stale_body))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(stale_resp.status(), StatusCode::OK);
        assert_eq!(read_json(stale_resp).await["valid"], false);
    }

    #[tokio::test]
    async fn verify_forward_bridges_single_owner_session_and_honors_logout_revocation() {
        let ctx = test_app();
        let login_body = serde_json::json!({
            "username": ctx.cfg.owner_username,
            "password": ctx.cfg.owner_password.expose(),
        })
        .to_string();
        let login_resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(login_body))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(login_resp.status(), StatusCode::OK);
        let set_cookie = login_resp
            .headers()
            .get(SET_COOKIE)
            .and_then(|v| v.to_str().ok())
            .expect("Set-Cookie header")
            .to_string();
        let cookie_pair = set_cookie.split(';').next().expect("cookie kv").to_string();
        let token = cookie_pair
            .strip_prefix(&format!("{SESSION_COOKIE_NAME}="))
            .expect("session cookie token")
            .to_string();

        // Valid app_session cookie -> 200 OK + X-TrueFill-Operator header for Caddy forward_auth
        let vf_ok = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/verify-forward")
                    .header("cookie", &cookie_pair)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(vf_ok.status(), StatusCode::OK);
        assert_eq!(
            vf_ok
                .headers()
                .get("x-truefill-operator")
                .and_then(|v| v.to_str().ok()),
            Some(ctx.cfg.owner_username.as_str())
        );

        // Logout revokes the token server-side -> verify-forward must fail closed with 401
        let logout_resp = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/logout")
                    .header("authorization", format!("Bearer {token}"))
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(logout_resp.status(), StatusCode::NO_CONTENT);

        let vf_revoked = ctx
            .app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/verify-forward")
                    .header("cookie", &cookie_pair)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(vf_revoked.status(), StatusCode::UNAUTHORIZED);
    }
}
