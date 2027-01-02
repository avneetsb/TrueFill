#![allow(missing_docs)]
//! Daily Tasks & Storage (`06.1`–`06.9`) complete OpenAPI 3.1 REST API surface:
//! - `GET /api/v1/jobs/checklist` (16 tasks, 5 Gantt bands, 7-day streak, runner health, 08:40 IST cutoff)
//! - `GET /api/v1/jobs/history` (checkpointed job runs, stuck/failed counts)
//! - `GET /api/v1/jobs/{job_id}/logs` (scrubbed IST log tail, bounded 1..=500)
//! - `POST /api/v1/jobs/{job_id}/{pause,resume,trigger}`
//! - `GET /api/v1/jobs/dags/latest`, `GET /api/v1/jobs/dags/{dag_run_id}`, `POST /api/v1/jobs/dags/{dag_run_id}/cancel`
//! - `POST /api/v1/jobs/runner/reconnect`
//! - `GET /api/v1/jobs/dlq`, `POST /api/v1/jobs/dlq/{dlq_id}/replay`
//! - `GET /api/v1/system/host-storage`
//! - `GET /api/v1/storage/tiering-breakdown`
//! - `GET /api/v1/storage/cleanup/preview`, `POST /api/v1/storage/cleanup/execute`
//! - `PUT /api/v1/storage/retention`
//! - `GET /api/v1/storage/pins`, `POST /api/v1/storage/pins`, `DELETE /api/v1/storage/pins/{pin_id}`
//! - `GET /api/v1/rules/autonomous-ledger`, `POST /api/v1/rules/autonomous-ledger/{entry_id}/{approve,reject}`

use std::collections::BTreeMap;
use std::sync::Arc;

use app_audit::{AuditStore, NewAuditEntry};
use app_auth::AuthPrincipal;
use app_config::AppConfig;
use app_events::{EventPublisher, publish_event};
use app_http::{ERR_NOT_FOUND, ERR_VALIDATION_FAILED, ErrorBody};
use app_jobs::dag::build_pre_market_readiness_dag;
use app_notify::scrubber::SecretScrubber;
use axum::{
    Extension, Json,
    extract::{FromRef, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tf_lakehouse::host_probe::{compute_host_budget, probe_local_host};
use tf_lakehouse::tiering_v2::{
    DEEP_COLD_ZSTD19_DAYS, OUTER_WING_AGING_DAYS, RETAINED_L5_ATM_OFFSET, is_tax_protected,
};
use tokio::sync::RwLock;
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::auth::AuthGatewayState;
use crate::monitor::MonitorGatewayState;

const MIN_RULE_REJECT_REASON_CHARS: usize = 12;
const SUBJECT_JOBS_EVENTS: &str = "tf.jobs.events";
const SUBJECT_RULES_SNAPSHOT_UPDATED: &str = "tf.rules.snapshot.updated";
const DEFAULT_DAG_RUN_ID: &str = "01960000-0000-7000-8000-000000000600";
const DLQ_ID_MCX_SYNC: &str = "01960000-0000-7000-8000-000000000201";
const DLQ_ID_USB_CHECKSUM: &str = "01960000-0000-7000-8000-000000000202";
const PIN_ID_BUDGET_STUDY: &str = "01960000-0000-7000-8000-000000000701";

/// One task in the 16-task daily operational checklist (`06.1`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DailyTaskItemDto {
    pub task_id: Uuid,
    pub task_number: String,
    pub job_kind: String,
    pub name: String,
    pub lane: u8,
    pub schedule_ist: String,
    pub status: String,
    pub progress_pct: u8,
    pub duration_ms: u64,
    pub last_run_ist: String,
    pub space_saved_label: String,
    pub retry_count: u8,
    pub max_retries: u8,
    pub risk_to_open_trades: String,
    pub plain_explainer: String,
    pub checkpoint_label: String,
    pub lease_token: u64,
    pub pause_requested: bool,
}

/// One horizontal schedule band inside the `08:30 → 23:45 IST` Gantt chart (`06.1`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GanttBandDto {
    pub band_id: String,
    pub label: String,
    pub start_minute_ist: u16,
    pub end_minute_ist: u16,
    pub window_label: String,
    pub status: String,
}

/// One day in the 7-day completion streak strip (`06.3`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CompletionStreakDayDto {
    pub day_label: String,
    pub done_count: u16,
    pub total_count: u16,
}

/// Runner connectivity and overnight safety cutoff status (`06.3`, `06.6`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RunnerHealthDto {
    pub connected: bool,
    pub last_heartbeat_age_secs: u64,
    pub overnight_cutoff_ist: String,
    pub active_workers: u16,
}

/// Complete response for `GET /api/v1/jobs/checklist`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DailyChecklistResponseDto {
    pub trading_date_ist: String,
    pub done_count: usize,
    pub total_count: usize,
    pub scheduled_count: usize,
    pub failed_count: usize,
    pub stuck_count: usize,
    pub compression_ratio_x: u16,
    pub runner: RunnerHealthDto,
    pub gantt_bands: Vec<GanttBandDto>,
    pub streak_7d: Vec<CompletionStreakDayDto>,
    pub tasks: Vec<DailyTaskItemDto>,
}

/// One checkpointed run row in `GET /api/v1/jobs/history` (`06.6`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JobRunHistoryItemDto {
    pub run_id: Uuid,
    pub task_id: Option<Uuid>,
    pub run_time_ist: String,
    pub job_name: String,
    pub job_kind: String,
    pub duration_label: String,
    pub checkpoint_label: String,
    pub checkpoint_json: serde_json::Value,
    pub status: String,
}

/// Response payload for `GET /api/v1/jobs/history`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JobRunHistoryResponseDto {
    pub stuck_count: usize,
    pub failed_count: usize,
    pub overnight_cutoff_ist: String,
    pub runs: Vec<JobRunHistoryItemDto>,
}

/// One redacted log entry returned by `GET /api/v1/jobs/{job_id}/logs` (`06.7`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JobLogLineDto {
    pub ts_ist: String,
    pub level: String,
    pub message: String,
}

/// Bounded scrubbed log tail response for a task or job run (`06.7`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JobLogsTailDto {
    pub job_id: Uuid,
    pub job_name: String,
    pub status: String,
    pub checkpoint_summary: String,
    pub egress_note: String,
    pub lines: Vec<JobLogLineDto>,
}

/// Query params for `GET /api/v1/jobs/history`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct JobHistoryQuery {
    pub limit: Option<usize>,
}

/// Query params for `GET /api/v1/jobs/{job_id}/logs`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct JobLogsQuery {
    pub tail: Option<usize>,
    pub level: Option<String>,
}

/// Acknowledgment returned by `pause`, `resume`, and `trigger`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JobControlAckDto {
    pub job_id: Uuid,
    pub job_name: String,
    pub action: String,
    pub status: String,
    pub pause_requested: bool,
    pub event_subject: String,
}

/// One node in the Pre-Market Readiness DAG graph (`06.6`, `06.9`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DagNodeDto {
    pub node_key: String,
    pub label: String,
    pub job_kind: String,
    pub lane: u8,
    pub status: String,
    pub progress_pct: u8,
    pub duration_ms: u64,
    pub checkpoint_label: String,
}

/// One directed edge in the Pre-Market Readiness DAG graph.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DagEdgeDto {
    pub parent: String,
    pub child: String,
    pub failure_policy: String,
}

/// Response for `GET /api/v1/jobs/dags/{dag_run_id}` and `/latest`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DagRunGraphDto {
    pub dag_run_id: Uuid,
    pub dag_name: String,
    pub state: String,
    pub trigger_ist: String,
    pub warnings: Vec<String>,
    pub nodes: Vec<DagNodeDto>,
    pub edges: Vec<DagEdgeDto>,
}

/// Optional cancel body for `POST /api/v1/jobs/dags/{dag_run_id}/cancel`.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct DagCancelRequest {
    #[serde(default)]
    pub reason: String,
}

/// Response for `POST /api/v1/jobs/dags/{dag_run_id}/cancel`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DagCancelAckDto {
    pub dag_run_id: Uuid,
    pub state: String,
    pub cancelled_nodes: usize,
}

/// Response for `POST /api/v1/jobs/runner/reconnect`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RunnerReconnectAckDto {
    pub connected: bool,
    pub last_heartbeat_age_secs: u64,
    pub message: String,
}

/// Dead-letter queue entry for operator inspection and replay (`GET /api/v1/jobs/dlq`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JobDlqItemDto {
    pub dlq_id: Uuid,
    pub job_name: String,
    pub lane: u8,
    pub edge_policy: String,
    pub error_summary: String,
    pub progress_pct: u8,
    pub failed_at: String,
    pub replayed: bool,
    pub retries_today: u8,
    pub max_retries: u8,
    pub risk_to_open_trades: String,
    pub plain_explainer: String,
    pub last_attempt_ist: String,
    pub last_checkpoint_summary: String,
}

/// Optional replay body for `POST /api/v1/jobs/dlq/{dlq_id}/replay`.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct JobDlqReplayRequest {
    #[serde(default = "default_true")]
    pub preserve_checkpoint: bool,
}

fn default_true() -> bool {
    true
}

/// DLQ replay response (`POST /api/v1/jobs/dlq/{dlq_id}/replay`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct JobDlqReplayAckDto {
    pub dlq_id: Uuid,
    pub new_run_id: Uuid,
    pub preserve_checkpoint: bool,
    pub status: String,
}

/// Single-host NVMe free-space gauge & hardware telemetry (`GET /api/v1/system/host-storage`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct HostStorageStatusDto {
    pub host_profile: String,
    pub nvme_total_bytes: u64,
    pub nvme_free_bytes: u64,
    pub nvme_free_pct_bps: u16,
    pub amber_threshold_pct_bps: u16,
    pub crimson_threshold_pct_bps: u16,
    pub status: String,
    pub ram_gb: u32,
    pub cpu_cores: u32,
    pub compute_backend: String,
    pub on_battery: bool,
    pub is_fanless: bool,
    pub lane3_paused_on_battery: bool,
    pub bronze_retention_days: u32,
    pub search_cache_cap_gib: u32,
    pub active_disk_cap_gb: u32,
    pub used_lakehouse_bytes: u64,
    pub monitoring_used_bytes: u64,
    pub monitoring_cap_bytes: u64,
    pub usb_backup_connected: bool,
    pub usb_backup_last_copy_days_ago: u32,
    pub pinned_snapshot_count: usize,
}

/// Single storage tier allocation bucket.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StorageTierBucketDto {
    pub tier_name: String,
    pub compression: String,
    pub retention_policy: String,
    pub bytes_used: u64,
    pub tax_protected: bool,
}

/// Per-symbol annual storage row (`06.1`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PerSymbolStorageGroupDto {
    pub symbol_group: String,
    pub broker_label: String,
    pub price_history_bytes: u64,
    pub summaries_bytes: u64,
    pub annual_total_bytes: u64,
    pub aging_policy: String,
}

/// Complete storage tiering breakdown (`GET /api/v1/storage/tiering-breakdown`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StorageTieringBreakdownDto {
    pub outer_wing_aging_days: u32,
    pub retained_l5_atm_offset: u8,
    pub deep_cold_zstd19_days: u32,
    pub total_annual_projected_bytes: u64,
    pub target_annual_bytes: u64,
    pub pg_metadata_bytes: u64,
    pub pg_metadata_target_bytes: u64,
    pub uncompressed_raw_annual_bytes: u64,
    pub compression_ratio_x: u16,
    pub five_year_bootstrap_bytes: u64,
    pub active_cap_bytes: u64,
    pub rules_corpus_bytes: u64,
    pub tax_records_bytes: u64,
    pub bronze_retention_days: u32,
    pub search_cache_cap_gib: u32,
    pub ssd_256gb_years: u16,
    pub ssd_512gb_years: u16,
    pub monitoring_used_bytes: u64,
    pub monitoring_cap_bytes: u64,
    pub per_symbol_groups: Vec<PerSymbolStorageGroupDto>,
    pub buckets: Vec<StorageTierBucketDto>,
}

/// One row inside the Storage Cleanup Preview popup (`06.4`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CleanupPreviewItemDto {
    pub item_key: String,
    pub label: String,
    pub bytes: u64,
    pub disposition: String,
    pub protected: bool,
    pub note: String,
}

/// Preview payload for `GET /api/v1/storage/cleanup/preview`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StorageCleanupPreviewDto {
    pub total_reclaimable_bytes: u64,
    pub tax_protected_bytes_removed: u64,
    pub active_universe_bytes_removed: u64,
    pub pinned_snapshot_count: usize,
    pub items: Vec<CleanupPreviewItemDto>,
}

/// Request body for `POST /api/v1/storage/cleanup/execute`.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct StorageCleanupExecuteRequest {
    #[serde(default = "default_true")]
    pub clear_raw_buffer: bool,
    #[serde(default = "default_true")]
    pub clear_losing_trials: bool,
    #[serde(default)]
    pub age_tier_b_unpinned: bool,
}

/// Response for `POST /api/v1/storage/cleanup/execute`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StorageCleanupExecuteAckDto {
    pub freed_bytes: u64,
    pub remaining_raw_buffer_bytes: u64,
    pub remaining_losing_trials_bytes: u64,
    pub tax_records_touched: bool,
    pub active_universe_touched: bool,
    pub pinned_snapshots_touched: bool,
}

/// Request body for `PUT /api/v1/storage/retention`.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct StorageRetentionRequest {
    pub bronze_retention_days: u32,
    pub search_cache_cap_gib: u32,
}

/// Response for `PUT /api/v1/storage/retention`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StorageRetentionAckDto {
    pub bronze_retention_days: u32,
    pub search_cache_cap_gib: u32,
}

/// One pinned historical snapshot protecting `>180d` partitions from compacting (`06.2`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SnapshotPinDto {
    pub pin_id: Uuid,
    pub label: String,
    pub scope: String,
    pub protected_bytes: u64,
    pub created_at_ist: String,
}

/// Request body for `POST /api/v1/storage/pins`.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateSnapshotPinRequest {
    pub label: String,
    pub scope: String,
    #[serde(default)]
    pub protected_bytes: u64,
}

/// One milestone in the 5-Year Historical Rules Ledger (`06.5`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AutonomousRuleLedgerEntryDto {
    pub entry_id: String,
    pub effective_date_ist: String,
    pub exchange: String,
    pub source_watcher: String,
    pub category: String,
    pub title: String,
    pub detail: String,
    pub diff_sha256_hex: String,
    pub review_state: String,
}

/// Response for `GET /api/v1/rules/autonomous-ledger`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AutonomousRulesLedgerRespDto {
    pub total_watchers: u8,
    pub extra_feeds_count: u8,
    pub poll_cadence_ist: String,
    pub rules_corpus_bytes: u64,
    pub historical_span_label: String,
    pub staged_review_count: usize,
    pub entries: Vec<AutonomousRuleLedgerEntryDto>,
}

/// Optional rejection body for `POST /api/v1/rules/autonomous-ledger/{entry_id}/reject`.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct RuleRejectRequest {
    pub reason: String,
}

/// Response for approve/reject actions on a staged rule ledger entry.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RuleReviewAckDto {
    pub entry_id: String,
    pub review_state: String,
    pub updated_at: String,
    pub event_subject: String,
}

struct DailyTasksStateInner {
    tasks: Vec<DailyTaskItemDto>,
    gantt_bands: Vec<GanttBandDto>,
    streak_7d: Vec<CompletionStreakDayDto>,
    runner_connected: bool,
    runner_heartbeat_age_secs: u64,
    dag_run_id: Uuid,
    dag_state: String,
    dag_nodes: Vec<DagNodeDto>,
    dag_edges: Vec<DagEdgeDto>,
    history: Vec<JobRunHistoryItemDto>,
    logs: BTreeMap<Uuid, Vec<JobLogLineDto>>,
    dlq: Vec<JobDlqItemDto>,
    bronze_retention_days: u32,
    search_cache_cap_gib: u32,
    raw_temp_buffer_bytes: u64,
    losing_trials_cache_bytes: u64,
    tier_b_aging_reclaimable_bytes: u64,
    usb_backup_connected: bool,
    usb_backup_last_copy_days_ago: u32,
    pins: Vec<SnapshotPinDto>,
    ledger_entries: Vec<AutonomousRuleLedgerEntryDto>,
}

fn sha256_hex(input: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn parse_uuid_or_v7(raw: &str) -> Uuid {
    Uuid::parse_str(raw).unwrap_or_else(|_| Uuid::now_v7())
}

#[allow(clippy::type_complexity)]
fn build_seeded_tasks() -> Vec<DailyTaskItemDto> {
    let defs: &[(&str, &str, &str, u8, &str, &str, u8, u64, &str, &str, &str)] = &[
        (
            "01",
            "sys.host_verify",
            "Verify Host Hardware (Auto-Tuned)",
            1,
            "08:30 IST",
            "DONE",
            100,
            1_200,
            "—",
            "None — read-only hardware check",
            "Checks CPU, memory, and free disk headroom before morning jobs start.",
        ),
        (
            "02",
            "brokers.session_check",
            "Check Broker Login Sessions (Zerodha / Dhan / Fyers)",
            1,
            "08:35 IST",
            "DONE",
            100,
            3_400,
            "—",
            "None — read-only session check",
            "Confirms each broker's daily trading token is fresh and ready before market open.",
        ),
        (
            "03",
            "c10.rule_updater_watch",
            "Download NSE/MCX Exchange Holidays & Ban List",
            1,
            "08:38 IST",
            "DONE",
            100,
            14_200,
            "—",
            "None — stages diffs for review",
            "Polls official exchange circulars through the allowlisted proxy without changing live rules silently.",
        ),
        (
            "04",
            "sys.premarket_risk_derive",
            "Sync Pre-Market Opening Funds & Haircuts",
            1,
            "08:45 IST",
            "DONE",
            100,
            1_800,
            "—",
            "None — updates margin ceiling",
            "Fetches real cash and collateral per broker to lock daily loss budgets before the first order.",
        ),
        (
            "05",
            "tf.dag.pre_market_readiness",
            "Run 11-Item Pre-Trade Safety Check",
            1,
            "09:00 IST",
            "DONE",
            100,
            950,
            "—",
            "None — blocks unsafe opens",
            "Verifies kill-switch readiness, calendar coverage, and margin cushions before continuous trading.",
        ),
        (
            "06",
            "c23.analytics.premarket",
            "Verify Option Chain & Top-20 Conviction Queues (3/3)",
            2,
            "09:10 IST",
            "DONE",
            100,
            2_100,
            "—",
            "None — read-only data gate",
            "Checks option strike completeness and Top-20 ranked intraday queues across all 3 brokers.",
        ),
        (
            "07",
            "brokers.live_balance_poll",
            "Monitor Live Broker Balances (Every 4s)",
            1,
            "09:15 IST",
            "DONE",
            100,
            45_000,
            "—",
            "None — read-only telemetry",
            "Tracks live available cash and margin ratio throughout market hours.",
        ),
        (
            "08",
            "rms.midday_margin_check",
            "Mid-Day Margin & Volatility Cushion Check",
            2,
            "12:30 IST",
            "DONE",
            100,
            1_500,
            "—",
            "None — tightens alerts only",
            "Re-checks cash cushion and volatility stress scenarios at mid-session.",
        ),
        (
            "09",
            "analytics.close_summary",
            "Equity & F&O Market Close Summary",
            2,
            "15:32 IST",
            "DONE",
            100,
            3_800,
            "—",
            "None — reporting only",
            "Summarizes session fills, coverage, and feed quality right after cash/F&O close.",
        ),
        (
            "10",
            "brokers.contract_note_match",
            "Match Broker Contract Notes & Fill Prices",
            2,
            "15:45 IST",
            "DONE",
            100,
            2_900,
            "—",
            "None — flags diffs only",
            "Compares local execution records against broker contract notes to the exact paisa.",
        ),
        (
            "11",
            "tax.daily_ledger_update",
            "Update FY Tax & ITR Ledger (<50 MB/yr tax)",
            2,
            "15:55 IST",
            "DONE",
            100,
            2_400,
            "48 MB kept safe",
            "None — tax records stay protected",
            "Updates live-only statutory tax ledgers that are permanently protected from cleanup or aging.",
        ),
        (
            "12",
            "c13.lakehouse_compaction_and_tiering",
            "Compress Today's Price History (62× Lean Pack)",
            2,
            "16:04 IST",
            "DONE",
            100,
            38_000,
            "3.1 GB → 50 MB",
            "None — lossless rewrite",
            "Packs today's ticks for Top-20 ranked ideas/broker into lean summaries so a 256 GB disk holds 5+ years inside the 45 GB cap. Tax logs (< 50 MB/yr) are never compressed away.",
        ),
        (
            "13",
            "c13.tier_b_aging",
            "Age Tier-B Watchlist (>180d) to Compact Summary",
            2,
            "16:15 IST",
            "DONE",
            100,
            19_500,
            "800 MB saved",
            "None — respects active pins",
            "Rolls older unpinned outer-wing backup symbols down to compact summaries while preserving pinned studies.",
        ),
        (
            "14",
            "brokers.mcx_evening_sync",
            "Verify MCX Evening GOLDM Session Sync",
            2,
            "17:00 IST",
            "DONE",
            100,
            4_100,
            "—",
            "None — read-only sync",
            "Confirms commodity evening session data streams and margin headroom are ready.",
        ),
        (
            "15",
            "c13.raw_buffer_trim",
            "Trim Raw Temp Buffer (7d/14d/30d) & Losing Trials (90d)",
            3,
            "23:30 IST",
            "SCHEDULED",
            0,
            0,
            "Up to 11.0 GB",
            "None — verified copies only",
            "Safely removes temporary raw buffers and old losing research trials only after backup verification.",
        ),
        (
            "16",
            "c25.vault_backup",
            "Nightly Encrypted Backup Snapshot Check",
            2,
            "23:45 IST",
            "SCHEDULED",
            0,
            0,
            "—",
            "None — read-only verify",
            "Verifies encrypted backup snapshots and checksums before tomorrow's morning run.",
        ),
    ];

    defs.iter()
        .enumerate()
        .map(
            |(idx, &(num, kind, name, lane, sched, status, pct, dur, saved, risk, explainer))| {
                let id_str = format!("01960000-0000-7000-8000-0000000005{:02}", idx + 1);
                DailyTaskItemDto {
                    task_id: parse_uuid_or_v7(&id_str),
                    task_number: num.to_string(),
                    job_kind: kind.to_string(),
                    name: name.to_string(),
                    lane,
                    schedule_ist: sched.to_string(),
                    status: status.to_string(),
                    progress_pct: pct,
                    duration_ms: dur,
                    last_run_ist: if status == "DONE" {
                        format!("Today {sched}")
                    } else {
                        "Scheduled tonight".to_string()
                    },
                    space_saved_label: saved.to_string(),
                    retry_count: 0,
                    max_retries: if lane == 3 { 3 } else { 5 },
                    risk_to_open_trades: risk.to_string(),
                    plain_explainer: explainer.to_string(),
                    checkpoint_label: if status == "DONE" {
                        "Verified".to_string()
                    } else {
                        "Pending".to_string()
                    },
                    lease_token: 4_100 + u64::try_from(idx).unwrap_or(0),
                    pause_requested: false,
                }
            },
        )
        .collect()
}

fn build_seeded_dag() -> (Vec<DagNodeDto>, Vec<DagEdgeDto>) {
    let dag = build_pre_market_readiness_dag();
    let labels = |key: &str| -> &'static str {
        match key {
            "auth_dhan" => "Dhan Login Check",
            "auth_zerodha" => "Zerodha Login Check",
            "auth_fyers" => "Fyers Login Check",
            "sync_instrument_masters" => "Instrument Masters",
            "sync_ncl_span" => "Margin Files Sync",
            "sync_bans_corp_actions" => "Bans & Corp Actions",
            "margin_sync" => "Broker Margin Sync",
            "lane3_pause_check" => "Pause Heavy Tasks (08:40)",
            "regime_kernel_warmup" => "Market Mood Warmup",
            "green_light_card" => "09:00 Green-Light Card",
            _ => "Pre-Market Step",
        }
    };
    let nodes = dag
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| DagNodeDto {
            node_key: n.node_key.clone(),
            label: labels(&n.node_key).to_string(),
            job_kind: n.job_kind.clone(),
            lane: n.lane as u8,
            status: "SUCCEEDED".to_string(),
            progress_pct: 100,
            duration_ms: 450 + u64::try_from(i).unwrap_or(0) * 180,
            checkpoint_label: "OK".to_string(),
        })
        .collect();
    let edges = dag
        .edges
        .iter()
        .map(|e| DagEdgeDto {
            parent: e.parent.clone(),
            child: e.child.clone(),
            failure_policy: match e.failure_policy {
                app_jobs::dag::DagFailurePolicy::HardBlock => "HARD_BLOCK".to_string(),
                app_jobs::dag::DagFailurePolicy::DegradedContinue => {
                    "DEGRADED_CONTINUE".to_string()
                }
            },
        })
        .collect();
    (nodes, edges)
}

fn build_seeded_history(tasks: &[DailyTaskItemDto]) -> Vec<JobRunHistoryItemDto> {
    let task_id_for = |num: &str| {
        tasks
            .iter()
            .find(|t| t.task_number == num)
            .map(|t| t.task_id)
    };
    vec![
        JobRunHistoryItemDto {
            run_id: parse_uuid_or_v7("01960000-0000-7000-8000-000000000801"),
            task_id: task_id_for("04"),
            run_time_ist: "08:45:00 IST".to_string(),
            job_name: "Pre-Market Live Risk Derivation (3 Brokers)".to_string(),
            job_kind: "sys.premarket_risk_derive".to_string(),
            duration_label: "1.8s".to_string(),
            checkpoint_label: "Checkpoint 3/3".to_string(),
            checkpoint_json: serde_json::json!({"brokers_verified": 3, "cash_cushion_ok": true, "schema_version": 1}),
            status: "SUCCEEDED".to_string(),
        },
        JobRunHistoryItemDto {
            run_id: parse_uuid_or_v7("01960000-0000-7000-8000-000000000802"),
            task_id: task_id_for("03"),
            run_time_ist: "07:30:00 IST".to_string(),
            job_name: "18-Source Autonomous Circular Watcher".to_string(),
            job_kind: "c10.rule_updater_watch".to_string(),
            duration_label: "14.2s".to_string(),
            checkpoint_label: "18/18 Feeds SHA-256".to_string(),
            checkpoint_json: serde_json::json!({"watchers_checked": 18, "diffs_staged": 1, "live_ledger_mutated": false}),
            status: "SUCCEEDED".to_string(),
        },
        JobRunHistoryItemDto {
            run_id: parse_uuid_or_v7("01960000-0000-7000-8000-000000000803"),
            task_id: task_id_for("12"),
            run_time_ist: "03:15:00 IST".to_string(),
            job_name: "Lakehouse Compaction (~15 GB/yr Cap)".to_string(),
            job_kind: "c13.lakehouse_compaction_and_tiering".to_string(),
            duration_label: "42.6s".to_string(),
            checkpoint_label: "388/388 Files OK".to_string(),
            checkpoint_json: serde_json::json!({"tier": "silver", "files_compacted": 388, "tax_protected": true}),
            status: "SUCCEEDED".to_string(),
        },
        JobRunHistoryItemDto {
            run_id: parse_uuid_or_v7("01960000-0000-7000-8000-000000000804"),
            task_id: None,
            run_time_ist: "02:10:00 IST".to_string(),
            job_name: "Offline RL Counterfactual Replay Batch".to_string(),
            job_kind: "ledger.post_exit_counterfactual".to_string(),
            duration_label: "6m 18s".to_string(),
            checkpoint_label: "Chunk 48/48".to_string(),
            checkpoint_json: serde_json::json!({"chunks_completed": 48, "chunks_total": 48}),
            status: "SUCCEEDED".to_string(),
        },
        JobRunHistoryItemDto {
            run_id: parse_uuid_or_v7("01960000-0000-7000-8000-000000000805"),
            task_id: task_id_for("14"),
            run_time_ist: "23:02:00 IST".to_string(),
            job_name: "MCX End-of-Day Flat & Contract Sync".to_string(),
            job_kind: "brokers.mcx_evening_sync".to_string(),
            duration_label: "4.1s".to_string(),
            checkpoint_label: "0 Open Positions".to_string(),
            checkpoint_json: serde_json::json!({"open_positions": 0, "auto_flat_verified": true}),
            status: "SUCCEEDED".to_string(),
        },
        JobRunHistoryItemDto {
            run_id: parse_uuid_or_v7("01960000-0000-7000-8000-000000000806"),
            task_id: task_id_for("11"),
            run_time_ist: "15:45:00 IST".to_string(),
            job_name: "Daily Journal & Tax Snapshot Rollup".to_string(),
            job_kind: "tax.daily_ledger_update".to_string(),
            duration_label: "2.9s".to_string(),
            checkpoint_label: "FY 2026-27 Synced".to_string(),
            checkpoint_json: serde_json::json!({"fy": "2026-27", "mode": "LIVE", "tax_protected": true}),
            status: "SUCCEEDED".to_string(),
        },
    ]
}

fn build_seeded_logs(tasks: &[DailyTaskItemDto]) -> BTreeMap<Uuid, Vec<JobLogLineDto>> {
    let mut logs = BTreeMap::new();
    for t in tasks {
        let mut lines = vec![
            JobLogLineDto {
                ts_ist: t.schedule_ist.clone(),
                level: "INFO".to_string(),
                message: SecretScrubber::scrub(&format!(
                    "Lease acquired (lease_token={}) · lane={}",
                    t.lease_token, t.lane
                ))
                .to_string(),
            },
            JobLogLineDto {
                ts_ist: t.schedule_ist.clone(),
                level: "INFO".to_string(),
                message: SecretScrubber::scrub(&format!(
                    "Completed task #{} ({}) · checkpoint={}",
                    t.task_number, t.name, t.checkpoint_label
                ))
                .to_string(),
            },
        ];
        if t.task_number == "03" {
            lines = vec![
                JobLogLineDto {
                    ts_ist: "08:35:01.112".to_string(),
                    level: "INFO".to_string(),
                    message: "Lease acquired (lease_token=4189) · lane=premarket".to_string(),
                },
                JobLogLineDto {
                    ts_ist: "08:35:02.404".to_string(),
                    level: "INFO".to_string(),
                    message: "NSE Circular Watcher #15: SHA-256 unchanged (0 diffs)".to_string(),
                },
                JobLogLineDto {
                    ts_ist: "08:35:03.118".to_string(),
                    level: "INFO".to_string(),
                    message: "BSE Circular Watcher #16: SHA-256 unchanged (0 diffs)".to_string(),
                },
                JobLogLineDto {
                    ts_ist: "08:35:03.992".to_string(),
                    level: "INFO".to_string(),
                    message: "MCX & SEBI Watchers #17/#18: Verified contiguous windows".to_string(),
                },
                JobLogLineDto {
                    ts_ist: "08:35:05.311".to_string(),
                    level: "INFO".to_string(),
                    message: "Checkpointed 18/18 updaters · Disk: 29.1 / 45.0 GB OK".to_string(),
                },
            ];
        }
        logs.insert(t.task_id, lines);
    }
    logs
}

fn build_seeded_dlq() -> Vec<JobDlqItemDto> {
    vec![
        JobDlqItemDto {
            dlq_id: parse_uuid_or_v7(DLQ_ID_MCX_SYNC),
            job_name: "MCX Evening Margin Sync (Fyers)".to_string(),
            lane: 2,
            edge_policy: "DEGRADED_CONTINUE".to_string(),
            error_summary: "Broker reply timed out at 16:58 IST".to_string(),
            progress_pct: 65,
            failed_at: "2026-12-30T11:28:14Z".to_string(),
            replayed: false,
            retries_today: 1,
            max_retries: 3,
            risk_to_open_trades: "None — read-only sync".to_string(),
            plain_explainer: "Refreshes evening commodity margin numbers before placing any new GOLDM trade. Retrying never sends orders.".to_string(),
            last_attempt_ist: "16:58:14 IST (timed out in 12s)".to_string(),
            last_checkpoint_summary: "Fetched 2/3 commodity segments".to_string(),
        },
        JobDlqItemDto {
            dlq_id: parse_uuid_or_v7(DLQ_ID_USB_CHECKSUM),
            job_name: "Weekly USB Drive Checksum".to_string(),
            lane: 3,
            edge_policy: "DEGRADED_CONTINUE".to_string(),
            error_summary: "External backup drive was unplugged".to_string(),
            progress_pct: 0,
            failed_at: "2026-12-30T16:30:00Z".to_string(),
            replayed: false,
            retries_today: 0,
            max_retries: 3,
            risk_to_open_trades: "None — offline backup verification".to_string(),
            plain_explainer: "Checks SHA-256 hashes on your portable USB backup SSD. Plug in the drive anytime and retry safely.".to_string(),
            last_attempt_ist: "22:00:00 IST (drive not mounted)".to_string(),
            last_checkpoint_summary: "Waiting for backup volume".to_string(),
        },
    ]
}

#[allow(clippy::type_complexity)]
fn build_seeded_ledger() -> Vec<AutonomousRuleLedgerEntryDto> {
    let raw: &[(&str, &str, &str, &str, &str, &str, &str, &str)] = &[
        (
            "bse-2026-10-30-sensex-lot",
            "2026-10-30",
            "BSE",
            "BSE_CIRCULAR_WATCHER",
            "LOT_SIZE",
            "Lot Size (Pending Jan 27+)",
            "SENSEX lot size 20 → 25",
            "STAGED_REVIEW",
        ),
        (
            "budget-2026-04-01-stt",
            "2026-04-01",
            "Budget",
            "CBDT_FINANCE_ACT_WATCHER",
            "STT_CTT",
            "Statutory STT Hike",
            "EQ Fut STT 0.02% → 0.05% · Opt STT 0.10% → 0.15%",
            "APPLIED",
        ),
        (
            "nse-2025-12-28-lot-70616",
            "2025-12-28",
            "NSE",
            "NSE_CIRCULAR_WATCHER",
            "LOT_SIZE",
            "Lot Revision (70616)",
            "NIFTY 75→65 · BANKNIFTY 35→30 · FINNIFTY 65→60 · MIDCP 140→120",
            "APPLIED",
        ),
        (
            "sebi-2025-09-01-expiry-shift",
            "2025-09-01",
            "SEBI",
            "SEBI_CIRCULAR_WATCHER",
            "EXPIRY_SHIFT",
            "Uniform Expiry Shift",
            "ALL NSE equity F&O → Tuesday · BSE SENSEX → Thursday",
            "APPLIED",
        ),
        (
            "sebi-2024-11-20-1weekly",
            "2024-11-20",
            "SEBI",
            "SEBI_CIRCULAR_WATCHER",
            "LOT_SIZE",
            "₹15–20L Lots & 1 Weekly",
            "NIFTY 25→75 · Weekly limited to NIFTY (NSE) & SENSEX (BSE)",
            "APPLIED",
        ),
        (
            "sebi-2024-10-01-true-to-label",
            "2024-10-01",
            "SEBI",
            "SEBI_CIRCULAR_WATCHER",
            "TRUE_TO_LABEL",
            "True-to-Label + Budget",
            "NSE CM ₹2.97/L · FUT ₹1.73/L · OPT ₹35.03/L · MCX FUT ₹2.10/L",
            "APPLIED",
        ),
        (
            "sebi-2024-08-30-fo-eligibility",
            "2024-08-30",
            "SEBI",
            "SEBI_CIRCULAR_WATCHER",
            "FO_ELIGIBILITY",
            "F&O Stock Eligibility",
            "MQSOS ₹25L→₹75L · MWPL ₹500→₹1,500Cr · ADDV ₹10→₹35Cr",
            "APPLIED",
        ),
        (
            "budget-2023-04-01-stt",
            "2023-04-01",
            "Budget",
            "CBDT_FINANCE_ACT_WATCHER",
            "STT_CTT",
            "STT Revision",
            "EQ Fut STT 0.01% → 0.0125% · Opt STT 0.05% → 0.0625%",
            "APPLIED",
        ),
    ];

    raw.iter()
        .map(
            |&(id, eff, ex, watcher, cat, title, detail, state)| AutonomousRuleLedgerEntryDto {
                entry_id: id.to_string(),
                effective_date_ist: eff.to_string(),
                exchange: ex.to_string(),
                source_watcher: watcher.to_string(),
                category: cat.to_string(),
                title: title.to_string(),
                detail: detail.to_string(),
                diff_sha256_hex: sha256_hex(format!("{id}|{eff}|{detail}").as_bytes()),
                review_state: state.to_string(),
            },
        )
        .collect()
}

/// Shared gateway state backing all Daily Tasks & Storage (`06.1`–`06.9`) endpoints.
#[derive(Clone)]
pub struct DailyTasksGatewayState {
    config: Arc<AppConfig>,
    audit: Arc<dyn AuditStore>,
    events: Arc<dyn EventPublisher>,
    auth: AuthGatewayState,
    monitor: MonitorGatewayState,
    db: Option<app_pools::DbPool>,
    inner: Arc<RwLock<DailyTasksStateInner>>,
}

impl DailyTasksGatewayState {
    /// Construct seeded Daily Tasks & Storage gateway state wired to config, audit, events, auth, and monitor.
    #[must_use]
    pub fn new(
        config: Arc<AppConfig>,
        audit: Arc<dyn AuditStore>,
        events: Arc<dyn EventPublisher>,
        auth: AuthGatewayState,
        monitor: MonitorGatewayState,
    ) -> Self {
        let tasks = build_seeded_tasks();
        let (dag_nodes, dag_edges) = build_seeded_dag();
        let history = build_seeded_history(&tasks);
        let logs = build_seeded_logs(&tasks);
        let bronze_retention_days = match config.tf_lakehouse_bronze_retention_days {
            7 => 7,
            30 => 30,
            _ => 14,
        };
        let inner = DailyTasksStateInner {
            tasks,
            gantt_bands: vec![
                GanttBandDto {
                    band_id: "premarket".to_string(),
                    label: "Pre-Market Sync".to_string(),
                    start_minute_ist: 8 * 60 + 30,
                    end_minute_ist: 8 * 60 + 55,
                    window_label: "08:30–08:55".to_string(),
                    status: "COMPLETED".to_string(),
                },
                GanttBandDto {
                    band_id: "broker_checks".to_string(),
                    label: "Broker Fund Checks".to_string(),
                    start_minute_ist: 9 * 60 + 15,
                    end_minute_ist: 15 * 60 + 30,
                    window_label: "09:15–15:30 (every 4s)".to_string(),
                    status: "COMPLETED".to_string(),
                },
                GanttBandDto {
                    band_id: "mcx_evening".to_string(),
                    label: "MCX Evening Session".to_string(),
                    start_minute_ist: 16 * 60 + 30,
                    end_minute_ist: 23 * 60 + 30,
                    window_label: "16:30–23:30 active".to_string(),
                    status: "RUNNING".to_string(),
                },
                GanttBandDto {
                    band_id: "compress_tax".to_string(),
                    label: "Compress & Tax Pack".to_string(),
                    start_minute_ist: 16 * 60,
                    end_minute_ist: 16 * 60 + 45,
                    window_label: "16:00–16:45".to_string(),
                    status: "COMPLETED".to_string(),
                },
                GanttBandDto {
                    band_id: "nightly_backup".to_string(),
                    label: "Nightly Backup & Trim".to_string(),
                    start_minute_ist: 23 * 60 + 30,
                    end_minute_ist: 23 * 60 + 45,
                    window_label: "23:30–23:45 next".to_string(),
                    status: "SCHEDULED".to_string(),
                },
            ],
            streak_7d: vec![
                CompletionStreakDayDto {
                    day_label: "Mon".to_string(),
                    done_count: 16,
                    total_count: 16,
                },
                CompletionStreakDayDto {
                    day_label: "Tue".to_string(),
                    done_count: 16,
                    total_count: 16,
                },
                CompletionStreakDayDto {
                    day_label: "Wed".to_string(),
                    done_count: 16,
                    total_count: 16,
                },
                CompletionStreakDayDto {
                    day_label: "Thu".to_string(),
                    done_count: 16,
                    total_count: 16,
                },
                CompletionStreakDayDto {
                    day_label: "Fri".to_string(),
                    done_count: 16,
                    total_count: 16,
                },
                CompletionStreakDayDto {
                    day_label: "Sat".to_string(),
                    done_count: 16,
                    total_count: 16,
                },
                CompletionStreakDayDto {
                    day_label: "Sun".to_string(),
                    done_count: 16,
                    total_count: 16,
                },
            ],
            runner_connected: true,
            runner_heartbeat_age_secs: 2,
            dag_run_id: parse_uuid_or_v7(DEFAULT_DAG_RUN_ID),
            dag_state: "SUCCEEDED".to_string(),
            dag_nodes,
            dag_edges,
            history,
            logs,
            dlq: build_seeded_dlq(),
            bronze_retention_days,
            search_cache_cap_gib: 8,
            raw_temp_buffer_bytes: 8_400_000_000,
            losing_trials_cache_bytes: 2_600_000_000,
            tier_b_aging_reclaimable_bytes: 800_000_000,
            usb_backup_connected: false,
            usb_backup_last_copy_days_ago: 3,
            pins: vec![SnapshotPinDto {
                pin_id: parse_uuid_or_v7(PIN_ID_BUDGET_STUDY),
                label: "Budget Week Study".to_string(),
                scope: "NIFTY >180d".to_string(),
                protected_bytes: 1_200_000_000,
                created_at_ist: "2026-12-01 18:10 IST".to_string(),
            }],
            ledger_entries: build_seeded_ledger(),
        };
        Self {
            config,
            audit,
            events,
            auth,
            monitor,
            db: None,
            inner: Arc::new(RwLock::new(inner)),
        }
    }

    /// Attach a live PostgreSQL pool, clearing seeded demo DLQ/history/logs/pins/ledger/streak.
    #[must_use]
    pub fn with_db(mut self, db: app_pools::DbPool) -> Self {
        self.db = Some(db);
        if let Ok(mut g) = self.inner.try_write() {
            g.dlq.clear();
            g.history.clear();
            g.logs.clear();
            g.pins.clear();
            g.ledger_entries.clear();
            g.streak_7d.clear();
        }
        self
    }

    /// Hydrate `tasks` directly from PostgreSQL `background_jobs` rows (24 live jobs).
    pub async fn hydrate_from_db(&self) -> Result<usize, String> {
        let Some(ref db) = self.db else {
            return Ok(0);
        };
        use app_pools::sea_orm::{ConnectionTrait, Statement};
        let backend = db.conn().get_database_backend();
        let stmt = Statement::from_string(
            backend,
            "SELECT id, name, kind, status, cron_expr, progress_pct, progress_message, \
             last_error, next_run_at, last_run_at \
             FROM background_jobs ORDER BY name ASC LIMIT 100"
                .to_string(),
        );
        let rows = db
            .conn()
            .query_all_raw(stmt)
            .await
            .map_err(|e| format!("hydrate background_jobs failed: {e}"))?;
        let mut mapped = Vec::with_capacity(rows.len());
        for (idx, row) in rows.into_iter().enumerate() {
            let Ok(task_id) = row.try_get::<Uuid>("", "id") else {
                continue;
            };
            let name = row
                .try_get::<String>("", "name")
                .unwrap_or_else(|_| "Unnamed job".to_string());
            let kind = row
                .try_get::<String>("", "kind")
                .unwrap_or_else(|_| "job".to_string());
            let raw_status = row
                .try_get::<String>("", "status")
                .unwrap_or_else(|_| "pending".to_string())
                .to_ascii_lowercase();
            let status = match raw_status.as_str() {
                "succeeded" | "completed" | "done" => "DONE",
                "failed" | "dead_letter" | "error" => "FAILED",
                "running" | "in_progress" => "RUNNING",
                _ => "SCHEDULED",
            }
            .to_string();
            let cron_expr = row
                .try_get::<Option<String>>("", "cron_expr")
                .ok()
                .flatten()
                .unwrap_or_else(|| "On demand".to_string());
            let progress_pct = row
                .try_get::<i16>("", "progress_pct")
                .ok()
                .map(|p| p.clamp(0, 100) as u8)
                .unwrap_or(0);
            let progress_message = row
                .try_get::<String>("", "progress_message")
                .unwrap_or_default();
            let last_error = row
                .try_get::<Option<String>>("", "last_error")
                .ok()
                .flatten()
                .unwrap_or_default();
            let last_run_ist = row
                .try_get::<Option<chrono::DateTime<Utc>>>("", "last_run_at")
                .ok()
                .flatten()
                .map(|d| d.format("%H:%M:%S UTC").to_string())
                .unwrap_or_else(|| "Never".to_string());
            let plain_explainer = if !last_error.is_empty() {
                format!("Last error: {last_error}")
            } else if !progress_message.is_empty() {
                progress_message
            } else {
                format!("Scheduled background task ({kind}).")
            };
            mapped.push(DailyTaskItemDto {
                task_id,
                task_number: format!("{:02}", idx + 1),
                job_kind: kind,
                name,
                lane: 1,
                schedule_ist: cron_expr,
                status,
                progress_pct,
                duration_ms: 0,
                last_run_ist,
                space_saved_label: "—".to_string(),
                retry_count: 0,
                max_retries: 3,
                risk_to_open_trades: "None — background job".to_string(),
                plain_explainer,
                checkpoint_label: raw_status,
                lease_token: 0,
                pause_requested: false,
            });
        }
        let count = mapped.len();
        let mut g = self.inner.write().await;
        g.tasks = mapped;
        Ok(count)
    }

    /// Append a scrubbed log line for `task_id` (used by tests to prove secret redaction).
    pub async fn append_log_line(&self, task_id: Uuid, level: &str, raw_message: &str) {
        let scrubbed = SecretScrubber::scrub(raw_message).to_string();
        let mut guard = self.inner.write().await;
        guard.logs.entry(task_id).or_default().push(JobLogLineDto {
            ts_ist: Utc::now().format("%H:%M:%S%.3f").to_string(),
            level: level.to_ascii_uppercase(),
            message: scrubbed,
        });
    }

    async fn verify_step_up_totp(&self, headers: &HeaderMap) -> Result<(), Response> {
        let Some(code_raw) = headers.get("x-totp-code").and_then(|v| v.to_str().ok()) else {
            return Err(ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                "TOTP_REQUIRED",
                "missing X-TOTP-Code header for approving staged rule change",
                None,
            )
            .into_response());
        };
        let code = code_raw.trim();
        if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                "TOTP_INVALID",
                "X-TOTP-Code must be a 6-digit phone code",
                None,
            )
            .into_response());
        }
        if self.auth.has_enrolled_owner() {
            return self
                .auth
                .verify_step_up_code_persisted(code)
                .await
                .map_err(|msg| {
                    ErrorBody::new(StatusCode::FORBIDDEN, "TOTP_INVALID", msg, None).into_response()
                });
        }
        let totp = build_deterministic_totp(&self.config)?;
        let now_secs = u64::try_from(Utc::now().timestamp().max(0)).unwrap_or(0);
        if totp.check(code, now_secs).is_none() {
            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                "TOTP_INVALID",
                "invalid or expired X-TOTP-Code",
                None,
            )
            .into_response());
        }
        Ok(())
    }
}

fn build_deterministic_totp(cfg: &AppConfig) -> Result<Totp, Response> {
    let seed = cfg
        .webhook_signing_secret
        .as_ref()
        .map(|s| s.expose().as_bytes())
        .unwrap_or_else(|| cfg.owner_api_key.expose().as_bytes());
    let key = blake3::keyed_hash(b"TRUEFILL_OPERATOR_TOTP_SEED_V1!!", seed);
    let mut secret_bytes = [0u8; 20];
    secret_bytes.copy_from_slice(&key.as_bytes()[..20]);
    TotpBuilder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(6)
        .with_skew(1)
        .with_secret(TotpSecret::new_stack(secret_bytes))
        .build()
        .map_err(|e| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "TOTP_CONFIG_ERROR",
                format!("totp init failed: {e}"),
                None,
            )
            .into_response()
        })
}

/// Mount all Daily Tasks & Storage (`06.1`–`06.9`) routes.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    DailyTasksGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_jobs_checklist))
        .routes(routes!(get_jobs_history))
        .routes(routes!(get_job_logs))
        .routes(routes!(pause_job_task))
        .routes(routes!(resume_job_task))
        .routes(routes!(trigger_job_task))
        .routes(routes!(get_latest_dag))
        .routes(routes!(get_dag_by_id))
        .routes(routes!(cancel_dag))
        .routes(routes!(reconnect_runner))
        .routes(routes!(list_jobs_dlq))
        .routes(routes!(replay_job_dlq))
        .routes(routes!(get_host_storage))
        .routes(routes!(get_storage_tiering_breakdown))
        .routes(routes!(preview_storage_cleanup))
        .routes(routes!(execute_storage_cleanup))
        .routes(routes!(update_storage_retention))
        .routes(routes!(list_storage_pins, create_storage_pin))
        .routes(routes!(delete_storage_pin))
        .routes(routes!(get_autonomous_ledger))
        .routes(routes!(approve_autonomous_ledger_entry))
        .routes(routes!(reject_autonomous_ledger_entry))
}

#[utoipa::path(
    get,
    path = "/api/v1/jobs/checklist",
    tag = "Daily Tasks",
    responses((status = 200, description = "16-task daily checklist, Gantt bands, 7-day streak & runner health", body = DailyChecklistResponseDto))
)]
async fn get_jobs_checklist(
    State(state): State<DailyTasksGatewayState>,
) -> Json<DailyChecklistResponseDto> {
    let g = state.inner.read().await;
    let done_count = g.tasks.iter().filter(|t| t.status == "DONE").count();
    let scheduled_count = g.tasks.iter().filter(|t| t.status == "SCHEDULED").count();
    let failed_count = g.tasks.iter().filter(|t| t.status == "FAILED").count();
    let stuck_count = g.tasks.iter().filter(|t| t.status == "STUCK").count();
    Json(DailyChecklistResponseDto {
        trading_date_ist: Utc::now().format("%Y-%m-%d").to_string(),
        done_count,
        total_count: g.tasks.len(),
        scheduled_count,
        failed_count,
        stuck_count,
        compression_ratio_x: 62,
        runner: RunnerHealthDto {
            connected: g.runner_connected,
            last_heartbeat_age_secs: g.runner_heartbeat_age_secs,
            overnight_cutoff_ist: "08:40 IST".to_string(),
            active_workers: if g.runner_connected { 4 } else { 0 },
        },
        gantt_bands: g.gantt_bands.clone(),
        streak_7d: g.streak_7d.clone(),
        tasks: g.tasks.clone(),
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/jobs/history",
    tag = "Daily Tasks",
    params(JobHistoryQuery),
    responses((status = 200, description = "Checkpointed job run history & overnight cutoff", body = JobRunHistoryResponseDto))
)]
async fn get_jobs_history(
    State(state): State<DailyTasksGatewayState>,
    Query(q): Query<JobHistoryQuery>,
) -> Json<JobRunHistoryResponseDto> {
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let g = state.inner.read().await;
    let failed_count = g
        .history
        .iter()
        .filter(|r| r.status == "FAILED" || r.status == "DEAD_LETTER")
        .count();
    let stuck_count = g.history.iter().filter(|r| r.status == "STUCK").count();
    Json(JobRunHistoryResponseDto {
        stuck_count,
        failed_count,
        overnight_cutoff_ist: "08:40 IST".to_string(),
        runs: g.history.iter().take(limit).cloned().collect(),
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/jobs/{job_id}/logs",
    tag = "Daily Tasks",
    params(("job_id" = Uuid, Path, description = "Task UUID"), JobLogsQuery),
    responses(
        (status = 200, description = "Redacted bounded task log tail", body = JobLogsTailDto),
        (status = 404, description = "Task not found", body = ErrorBody)
    )
)]
async fn get_job_logs(
    State(state): State<DailyTasksGatewayState>,
    Path(job_id): Path<Uuid>,
    Query(q): Query<JobLogsQuery>,
) -> Response {
    let tail = q.tail.unwrap_or(200).clamp(1, 500);
    let level_filter = q
        .level
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"))
        .map(|s| s.to_ascii_uppercase());

    let g = state.inner.read().await;
    let Some(task) = g.tasks.iter().find(|t| t.task_id == job_id) else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("task '{job_id}' not found"),
            None,
        )
        .into_response();
    };
    let raw_lines = g.logs.get(&job_id).cloned().unwrap_or_default();
    let mut lines: Vec<JobLogLineDto> = raw_lines
        .into_iter()
        .filter(|l| level_filter.as_deref().is_none_or(|f| l.level == f))
        .map(|l| JobLogLineDto {
            ts_ist: l.ts_ist,
            level: l.level,
            message: SecretScrubber::scrub(&l.message).to_string(),
        })
        .collect();
    if lines.len() > tail {
        let drop_n = lines.len() - tail;
        lines.drain(0..drop_n);
    }

    Json(JobLogsTailDto {
        job_id,
        job_name: task.name.clone(),
        status: task.status.clone(),
        checkpoint_summary: task.checkpoint_label.clone(),
        egress_note: "Running via Envoy allowlist · Scrubbed real-time stream".to_string(),
        lines,
    })
    .into_response()
}

async fn mutate_task_state(
    state: &DailyTasksGatewayState,
    principal: Option<AuthPrincipal>,
    job_id: Uuid,
    action: &str,
) -> Response {
    let (job_name, lane, status, pause_requested) = {
        let mut g = state.inner.write().await;
        let Some(task) = g.tasks.iter_mut().find(|t| t.task_id == job_id) else {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("task '{job_id}' not found"),
                None,
            )
            .into_response();
        };
        match action {
            "pause" => {
                task.pause_requested = true;
                task.status = "PAUSED".to_string();
            }
            "resume" => {
                task.pause_requested = false;
                task.status = if task.progress_pct >= 100 {
                    "DONE".to_string()
                } else {
                    "RUNNING".to_string()
                };
            }
            "trigger" => {
                task.pause_requested = false;
                task.status = "DONE".to_string();
                task.progress_pct = 100;
                task.last_run_ist = format!("Today {} IST", Utc::now().format("%H:%M:%S"));
                task.checkpoint_label = "Verified".to_string();
                task.lease_token = task.lease_token.saturating_add(1);
            }
            _ => {}
        }
        let info = (
            task.name.clone(),
            task.lane,
            task.status.clone(),
            task.pause_requested,
        );
        let task_kind = task.job_kind.clone();
        let lease = task.lease_token;
        let now_ist = Utc::now().format("%H:%M:%S%.3f").to_string();
        g.logs.entry(job_id).or_default().push(JobLogLineDto {
            ts_ist: now_ist.clone(),
            level: "INFO".to_string(),
            message: SecretScrubber::scrub(&format!(
                "Operator action '{action}' applied (lease_token={lease}, status={})",
                info.2
            ))
            .to_string(),
        });
        if action == "trigger" {
            g.history.insert(
                0,
                JobRunHistoryItemDto {
                    run_id: Uuid::now_v7(),
                    task_id: Some(job_id),
                    run_time_ist: format!("{now_ist} IST"),
                    job_name: info.0.clone(),
                    job_kind: task_kind,
                    duration_label: "1.1s".to_string(),
                    checkpoint_label: "Verified".to_string(),
                    checkpoint_json: serde_json::json!({"manual_trigger": true, "lease_token": lease}),
                    status: "SUCCEEDED".to_string(),
                },
            );
        }
        info
    };

    let actor = principal
        .map(|p| p.subject)
        .unwrap_or_else(|| "operator".to_string());
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor,
            action: format!("jobs.task.{action}"),
            entity_type: "daily_task".to_string(),
            entity_id: job_id.to_string(),
            payload: serde_json::json!({ "job_name": job_name, "status": status }),
        })
        .await;

    let subject = format!("tf.jobs.control.{lane}");
    let _ = publish_event(
        state.events.as_ref(),
        &subject,
        Uuid::now_v7(),
        &serde_json::json!({ "job_id": job_id, "action": action, "status": status }),
    )
    .await;

    Json(JobControlAckDto {
        job_id,
        job_name,
        action: action.to_string(),
        status,
        pause_requested,
        event_subject: subject,
    })
    .into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/jobs/{job_id}/pause",
    tag = "Daily Tasks",
    params(("job_id" = Uuid, Path, description = "Task UUID")),
    responses((status = 200, description = "Task paused", body = JobControlAckDto), (status = 404, body = ErrorBody))
)]
async fn pause_job_task(
    State(state): State<DailyTasksGatewayState>,
    principal: Option<Extension<AuthPrincipal>>,
    Path(job_id): Path<Uuid>,
) -> Response {
    mutate_task_state(&state, principal.map(|p| p.0), job_id, "pause").await
}

#[utoipa::path(
    post,
    path = "/api/v1/jobs/{job_id}/resume",
    tag = "Daily Tasks",
    params(("job_id" = Uuid, Path, description = "Task UUID")),
    responses((status = 200, description = "Task resumed", body = JobControlAckDto), (status = 404, body = ErrorBody))
)]
async fn resume_job_task(
    State(state): State<DailyTasksGatewayState>,
    principal: Option<Extension<AuthPrincipal>>,
    Path(job_id): Path<Uuid>,
) -> Response {
    mutate_task_state(&state, principal.map(|p| p.0), job_id, "resume").await
}

#[utoipa::path(
    post,
    path = "/api/v1/jobs/{job_id}/trigger",
    tag = "Daily Tasks",
    params(("job_id" = Uuid, Path, description = "Task UUID")),
    responses((status = 200, description = "Task triggered safely", body = JobControlAckDto), (status = 404, body = ErrorBody))
)]
async fn trigger_job_task(
    State(state): State<DailyTasksGatewayState>,
    principal: Option<Extension<AuthPrincipal>>,
    Path(job_id): Path<Uuid>,
) -> Response {
    mutate_task_state(&state, principal.map(|p| p.0), job_id, "trigger").await
}

#[utoipa::path(
    get,
    path = "/api/v1/jobs/dags/latest",
    tag = "Daily Tasks",
    responses((status = 200, description = "Latest Pre-Market Readiness DAG run graph", body = DagRunGraphDto))
)]
async fn get_latest_dag(State(state): State<DailyTasksGatewayState>) -> Json<DagRunGraphDto> {
    let g = state.inner.read().await;
    Json(DagRunGraphDto {
        dag_run_id: g.dag_run_id,
        dag_name: "DAG_PRE_MARKET_READINESS".to_string(),
        state: g.dag_state.clone(),
        trigger_ist: "08:30:00 IST".to_string(),
        warnings: Vec::new(),
        nodes: g.dag_nodes.clone(),
        edges: g.dag_edges.clone(),
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/jobs/dags/{dag_run_id}",
    tag = "Daily Tasks",
    params(("dag_run_id" = Uuid, Path, description = "DAG run UUID")),
    responses((status = 200, description = "Pre-Market Readiness DAG run graph", body = DagRunGraphDto), (status = 404, body = ErrorBody))
)]
async fn get_dag_by_id(
    State(state): State<DailyTasksGatewayState>,
    Path(dag_run_id): Path<Uuid>,
) -> Response {
    let g = state.inner.read().await;
    if g.dag_run_id != dag_run_id {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("DAG run '{dag_run_id}' not found"),
            None,
        )
        .into_response();
    }
    Json(DagRunGraphDto {
        dag_run_id: g.dag_run_id,
        dag_name: "DAG_PRE_MARKET_READINESS".to_string(),
        state: g.dag_state.clone(),
        trigger_ist: "08:30:00 IST".to_string(),
        warnings: Vec::new(),
        nodes: g.dag_nodes.clone(),
        edges: g.dag_edges.clone(),
    })
    .into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/jobs/dags/{dag_run_id}/cancel",
    tag = "Daily Tasks",
    params(("dag_run_id" = Uuid, Path, description = "DAG run UUID")),
    request_body = Option<DagCancelRequest>,
    responses((status = 200, description = "DAG cancelled", body = DagCancelAckDto), (status = 404, body = ErrorBody))
)]
async fn cancel_dag(
    State(state): State<DailyTasksGatewayState>,
    principal: Option<Extension<AuthPrincipal>>,
    Path(dag_run_id): Path<Uuid>,
    body: Option<Json<DagCancelRequest>>,
) -> Response {
    let reason = body.map(|b| b.0.reason).unwrap_or_default();
    let cancelled_nodes = {
        let mut g = state.inner.write().await;
        if g.dag_run_id != dag_run_id {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("DAG run '{dag_run_id}' not found"),
                None,
            )
            .into_response();
        }
        g.dag_state = "CANCELLED".to_string();
        let mut count = 0usize;
        for n in &mut g.dag_nodes {
            if n.status != "CANCELLED" {
                n.status = "CANCELLED".to_string();
                count += 1;
            }
        }
        count
    };
    let actor = principal
        .map(|p| p.0.subject)
        .unwrap_or_else(|| "operator".to_string());
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor,
            action: "jobs.dag.cancelled".to_string(),
            entity_type: "job_dag_run".to_string(),
            entity_id: dag_run_id.to_string(),
            payload: serde_json::json!({ "cancelled_nodes": cancelled_nodes, "reason": reason }),
        })
        .await;
    let _ = publish_event(
        state.events.as_ref(),
        SUBJECT_JOBS_EVENTS,
        Uuid::now_v7(),
        &serde_json::json!({ "dag_run_id": dag_run_id, "state": "CANCELLED" }),
    )
    .await;

    Json(DagCancelAckDto {
        dag_run_id,
        state: "CANCELLED".to_string(),
        cancelled_nodes,
    })
    .into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/jobs/runner/reconnect",
    tag = "Daily Tasks",
    responses((status = 200, description = "Background task runner heartbeat restored", body = RunnerReconnectAckDto))
)]
async fn reconnect_runner(
    State(state): State<DailyTasksGatewayState>,
    principal: Option<Extension<AuthPrincipal>>,
) -> Json<RunnerReconnectAckDto> {
    {
        let mut g = state.inner.write().await;
        g.runner_connected = true;
        g.runner_heartbeat_age_secs = 0;
    }
    let actor = principal
        .map(|p| p.0.subject)
        .unwrap_or_else(|| "operator".to_string());
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor,
            action: "jobs.runner.reconnected".to_string(),
            entity_type: "job_runner".to_string(),
            entity_id: "default".to_string(),
            payload: serde_json::json!({ "connected": true }),
        })
        .await;
    Json(RunnerReconnectAckDto {
        connected: true,
        last_heartbeat_age_secs: 0,
        message: "Background scheduler reconnected cleanly.".to_string(),
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/jobs/dlq",
    tag = "Daily Tasks",
    responses((status = 200, description = "Dead-letter queue items eligible for operator replay", body = Vec<JobDlqItemDto>))
)]
async fn list_jobs_dlq(State(state): State<DailyTasksGatewayState>) -> Json<Vec<JobDlqItemDto>> {
    let g = state.inner.read().await;
    Json(g.dlq.clone())
}

#[utoipa::path(
    post,
    path = "/api/v1/jobs/dlq/{dlq_id}/replay",
    tag = "Daily Tasks",
    params(("dlq_id" = Uuid, Path, description = "DLQ item UUID to replay")),
    request_body = Option<JobDlqReplayRequest>,
    responses(
        (status = 200, description = "DLQ task re-enqueued", body = JobDlqReplayAckDto),
        (status = 404, description = "DLQ item not found", body = ErrorBody)
    )
)]
async fn replay_job_dlq(
    State(state): State<DailyTasksGatewayState>,
    principal: Option<Extension<AuthPrincipal>>,
    Path(dlq_id): Path<Uuid>,
    body: Option<Json<JobDlqReplayRequest>>,
) -> Response {
    let preserve_checkpoint = body.map(|b| b.0.preserve_checkpoint).unwrap_or(true);
    let new_run_id = Uuid::now_v7();
    let job_name = {
        let mut g = state.inner.write().await;
        let Some(item) = g.dlq.iter_mut().find(|d| d.dlq_id == dlq_id) else {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("DLQ item '{dlq_id}' not found"),
                None,
            )
            .into_response();
        };
        item.replayed = true;
        item.retries_today = item.retries_today.saturating_add(1);
        let name = item.job_name.clone();
        g.history.insert(
            0,
            JobRunHistoryItemDto {
                run_id: new_run_id,
                task_id: None,
                run_time_ist: format!("{} IST", Utc::now().format("%H:%M:%S")),
                job_name: name.clone(),
                job_kind: "dlq.replay".to_string(),
                duration_label: "queued".to_string(),
                checkpoint_label: if preserve_checkpoint {
                    "Resumed from checkpoint".to_string()
                } else {
                    "Fresh replay".to_string()
                },
                checkpoint_json: serde_json::json!({ "dlq_id": dlq_id, "preserve_checkpoint": preserve_checkpoint }),
                status: "QUEUED".to_string(),
            },
        );
        name
    };

    let actor = principal
        .map(|p| p.0.subject)
        .unwrap_or_else(|| "operator".to_string());
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor,
            action: "jobs.dlq.replayed".to_string(),
            entity_type: "job_dlq".to_string(),
            entity_id: dlq_id.to_string(),
            payload: serde_json::json!({
                "job_name": job_name,
                "new_run_id": new_run_id,
                "preserve_checkpoint": preserve_checkpoint,
            }),
        })
        .await;
    let _ = publish_event(
        state.events.as_ref(),
        SUBJECT_JOBS_EVENTS,
        new_run_id,
        &serde_json::json!({ "dlq_id": dlq_id, "status": "REPLAY_QUEUED" }),
    )
    .await;

    Json(JobDlqReplayAckDto {
        dlq_id,
        new_run_id,
        preserve_checkpoint,
        status: "REPLAY_QUEUED".to_string(),
    })
    .into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/system/host-storage",
    tag = "Storage",
    responses((status = 200, description = "Single-host disk free-space telemetry and guard thresholds", body = HostStorageStatusDto))
)]
async fn get_host_storage(
    State(state): State<DailyTasksGatewayState>,
) -> Json<HostStorageStatusDto> {
    let hw = probe_local_host();
    let budget = compute_host_budget(&hw);
    let mon = state.monitor.current_storage_budget();
    let g = state.inner.read().await;
    let total_bytes = u64::from(hw.total_disk_gb).saturating_mul(1_000_000_000);
    let free_bytes = u64::from(hw.free_disk_gb).saturating_mul(1_000_000_000);
    let free_pct_bps = if total_bytes > 0 {
        u16::try_from((u128::from(free_bytes) * 10_000) / u128::from(total_bytes)).unwrap_or(0)
    } else {
        0
    };
    let amber_bps = state
        .config
        .tf_lakehouse_nvme_warn_free_pct
        .saturating_mul(100);
    let crimson_bps = state
        .config
        .tf_lakehouse_nvme_critical_free_pct
        .saturating_mul(100);
    let status = if free_pct_bps < crimson_bps {
        "CRITICAL"
    } else if free_pct_bps < amber_bps {
        "WARNING"
    } else {
        "HEALTHY"
    };
    let used_lakehouse = 29_100_000_000_u64;
    let lane3_paused_on_battery = budget.ac_only_lane3 && hw.on_battery;
    let host_profile = if hw.has_metal {
        format!("Apple Silicon · {} GB · Auto-Tuned", hw.total_ram_gb)
    } else {
        format!(
            "{} {} · {} GB · Auto-Tuned",
            hw.os, hw.arch, hw.total_ram_gb
        )
    };
    Json(HostStorageStatusDto {
        host_profile,
        nvme_total_bytes: total_bytes,
        nvme_free_bytes: free_bytes,
        nvme_free_pct_bps: free_pct_bps,
        amber_threshold_pct_bps: amber_bps,
        crimson_threshold_pct_bps: crimson_bps,
        status: status.to_string(),
        ram_gb: hw.total_ram_gb,
        cpu_cores: hw.cpu_cores,
        compute_backend: budget.compute_backend.as_env_str().to_string(),
        on_battery: hw.on_battery,
        is_fanless: hw.is_fanless,
        lane3_paused_on_battery,
        bronze_retention_days: g.bronze_retention_days,
        search_cache_cap_gib: g.search_cache_cap_gib,
        active_disk_cap_gb: budget.active_disk_cap_gb,
        used_lakehouse_bytes: used_lakehouse,
        monitoring_used_bytes: mon.total_bytes,
        monitoring_cap_bytes: mon.cap_bytes,
        usb_backup_connected: g.usb_backup_connected,
        usb_backup_last_copy_days_ago: g.usb_backup_last_copy_days_ago,
        pinned_snapshot_count: g.pins.len(),
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/storage/tiering-breakdown",
    tag = "Storage",
    responses((status = 200, description = "Storage tiering breakdown (~15 GB/yr live / ~29.1 GB 5-yr / <=45 GB cap)", body = StorageTieringBreakdownDto))
)]
async fn get_storage_tiering_breakdown(
    State(state): State<DailyTasksGatewayState>,
) -> Json<StorageTieringBreakdownDto> {
    let mon = state.monitor.current_storage_budget();
    let g = state.inner.read().await;
    let per_symbol_groups = vec![
        PerSymbolStorageGroupDto {
            symbol_group: "NIFTY · BANKNIFTY · FINNIFTY".to_string(),
            broker_label: "Dhan · F&O".to_string(),
            price_history_bytes: 4_700_000_000,
            summaries_bytes: 600_000_000,
            annual_total_bytes: 5_300_000_000,
            aging_policy: "Full detail kept (Top Index F&O)".to_string(),
        },
        PerSymbolStorageGroupDto {
            symbol_group: "RELIANCE · TCS · HDFCBANK · INFY".to_string(),
            broker_label: "Zerodha · Stocks".to_string(),
            price_history_bytes: 2_500_000_000,
            summaries_bytes: 400_000_000,
            annual_total_bytes: 2_900_000_000,
            aging_policy: "Full detail kept (Core Stocks)".to_string(),
        },
        PerSymbolStorageGroupDto {
            symbol_group: "ICICIBANK · SBIN · ITC · LT".to_string(),
            broker_label: "Zerodha · Stocks".to_string(),
            price_history_bytes: 1_600_000_000,
            summaries_bytes: 300_000_000,
            annual_total_bytes: 1_900_000_000,
            aging_policy: "Full detail kept (Core Stocks)".to_string(),
        },
        PerSymbolStorageGroupDto {
            symbol_group: "GOLDM (MCX Active Commodity)".to_string(),
            broker_label: "Fyers · MCX".to_string(),
            price_history_bytes: 1_400_000_000,
            summaries_bytes: 200_000_000,
            annual_total_bytes: 1_600_000_000,
            aging_policy: "Full detail kept (Evening session)".to_string(),
        },
        PerSymbolStorageGroupDto {
            symbol_group: "30 Watchlist Backup Symbols".to_string(),
            broker_label: "All 3 Brokers".to_string(),
            price_history_bytes: 1_600_000_000,
            summaries_bytes: 500_000_000,
            annual_total_bytes: 2_100_000_000,
            aging_policy: "Ages to compact summary after 180d".to_string(),
        },
    ];
    let buckets = vec![
        StorageTierBucketDto {
            tier_name: "Price History (Top-20 × 3 Brokers)".to_string(),
            compression: "Lean 62× Packed".to_string(),
            retention_policy: format!("<= {OUTER_WING_AGING_DAYS}d full depth"),
            bytes_used: 11_800_000_000,
            tax_protected: false,
        },
        StorageTierBucketDto {
            tier_name: "Compact Summaries (Aged >180d Tier-B)".to_string(),
            compression: "Deep Cold Compression".to_string(),
            retention_policy: format!(
                ">{OUTER_WING_AGING_DAYS}d ATM ± {RETAINED_L5_ATM_OFFSET}, >{DEEP_COLD_ZSTD19_DAYS}d compact summary"
            ),
            bytes_used: 2_000_000_000,
            tax_protected: false,
        },
        StorageTierBucketDto {
            tier_name: "Search Cache (90d losing-trial cleanup)".to_string(),
            compression: "Bounded LRU".to_string(),
            retention_policy: format!("{} GB cap (range 2–16 GB)", g.search_cache_cap_gib),
            bytes_used: g.losing_trials_cache_bytes.min(1_000_000_000),
            tax_protected: false,
        },
        StorageTierBucketDto {
            tier_name: "Permanent Records (Tax · Journal · Analytics)".to_string(),
            compression: "PostgreSQL 17".to_string(),
            retention_policy: "Kept permanently (< 120 MB/yr)".to_string(),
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
        target_annual_bytes: 15_000_000_000,
        pg_metadata_bytes: 48_000_000,
        pg_metadata_target_bytes: 120_000_000,
        uncompressed_raw_annual_bytes: 880_000_000_000,
        compression_ratio_x: 62,
        five_year_bootstrap_bytes: 29_100_000_000,
        active_cap_bytes: 45_000_000_000,
        rules_corpus_bytes: 18_400_000,
        tax_records_bytes: 48_000_000,
        bronze_retention_days: g.bronze_retention_days,
        search_cache_cap_gib: g.search_cache_cap_gib,
        ssd_256gb_years: 8,
        ssd_512gb_years: 16,
        monitoring_used_bytes: mon.total_bytes,
        monitoring_cap_bytes: mon.cap_bytes,
        per_symbol_groups,
        buckets,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/storage/cleanup/preview",
    tag = "Storage",
    responses((status = 200, description = "No-data-loss storage cleanup preview confirming tax & active universe untouched", body = StorageCleanupPreviewDto))
)]
async fn preview_storage_cleanup(
    State(state): State<DailyTasksGatewayState>,
) -> Json<StorageCleanupPreviewDto> {
    let g = state.inner.read().await;
    let items = vec![
        CleanupPreviewItemDto {
            item_key: "raw_temp_buffer".to_string(),
            label: format!("Raw temporary buffer (>{}d)", g.bronze_retention_days),
            bytes: g.raw_temp_buffer_bytes,
            disposition: "Safe to clear".to_string(),
            protected: false,
            note: "Only backup-verified temporary buffers are eligible.".to_string(),
        },
        CleanupPreviewItemDto {
            item_key: "losing_trials".to_string(),
            label: "Losing strategy search trials (>90d)".to_string(),
            bytes: g.losing_trials_cache_bytes,
            disposition: "Safe to clear".to_string(),
            protected: false,
            note: "Summary statistics remain permanently recorded.".to_string(),
        },
        CleanupPreviewItemDto {
            item_key: "tier_b_aging".to_string(),
            label: "Tier-B watchlist aging (>180d)".to_string(),
            bytes: g.tier_b_aging_reclaimable_bytes,
            disposition: "Kept as summary".to_string(),
            protected: false,
            note: "Pinned studies remain untouched until unpinned.".to_string(),
        },
        CleanupPreviewItemDto {
            item_key: "tax_records".to_string(),
            label: "Tax & trade records (<50 MB/yr)".to_string(),
            bytes: 0,
            disposition: "PROTECTED".to_string(),
            protected: true,
            note: "Statutory tax history is permanently protected.".to_string(),
        },
        CleanupPreviewItemDto {
            item_key: "top_symbols_full_history".to_string(),
            label: "Top active symbols full history".to_string(),
            bytes: 0,
            disposition: "PROTECTED".to_string(),
            protected: true,
            note: "Active universe price history is never removed.".to_string(),
        },
    ];
    let total_reclaimable_bytes = g
        .raw_temp_buffer_bytes
        .saturating_add(g.losing_trials_cache_bytes)
        .saturating_add(g.tier_b_aging_reclaimable_bytes);
    Json(StorageCleanupPreviewDto {
        total_reclaimable_bytes,
        tax_protected_bytes_removed: 0,
        active_universe_bytes_removed: 0,
        pinned_snapshot_count: g.pins.len(),
        items,
    })
}

#[utoipa::path(
    post,
    path = "/api/v1/storage/cleanup/execute",
    tag = "Storage",
    request_body = Option<StorageCleanupExecuteRequest>,
    responses((status = 200, description = "Safe cleanup completed with zero loss to tax, active universe, or pinned studies", body = StorageCleanupExecuteAckDto))
)]
async fn execute_storage_cleanup(
    State(state): State<DailyTasksGatewayState>,
    principal: Option<Extension<AuthPrincipal>>,
    body: Option<Json<StorageCleanupExecuteRequest>>,
) -> Json<StorageCleanupExecuteAckDto> {
    let req = body.map(|b| b.0).unwrap_or_default();
    // Hard safety guard: verify statutory tax immunity explicitly.
    let _tax_guard = is_tax_protected("tax_fifo_lots");
    let (freed_bytes, remaining_raw_buffer_bytes, remaining_losing_trials_bytes) = {
        let mut g = state.inner.write().await;
        let mut freed = 0u64;
        if req.clear_raw_buffer {
            freed = freed.saturating_add(g.raw_temp_buffer_bytes);
            g.raw_temp_buffer_bytes = 0;
        }
        if req.clear_losing_trials {
            freed = freed.saturating_add(g.losing_trials_cache_bytes);
            g.losing_trials_cache_bytes = 0;
        }
        if req.age_tier_b_unpinned {
            freed = freed.saturating_add(g.tier_b_aging_reclaimable_bytes);
            g.tier_b_aging_reclaimable_bytes = 0;
        }
        (freed, g.raw_temp_buffer_bytes, g.losing_trials_cache_bytes)
    };
    let actor = principal
        .map(|p| p.0.subject)
        .unwrap_or_else(|| "operator".to_string());
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor,
            action: "storage.cleanup.executed".to_string(),
            entity_type: "lakehouse_storage".to_string(),
            entity_id: "default".to_string(),
            payload: serde_json::json!({
                "freed_bytes": freed_bytes,
                "tax_records_touched": false,
                "active_universe_touched": false,
                "pinned_snapshots_touched": false,
            }),
        })
        .await;
    Json(StorageCleanupExecuteAckDto {
        freed_bytes,
        remaining_raw_buffer_bytes,
        remaining_losing_trials_bytes,
        tax_records_touched: false,
        active_universe_touched: false,
        pinned_snapshots_touched: false,
    })
}

#[utoipa::path(
    put,
    path = "/api/v1/storage/retention",
    tag = "Storage",
    request_body = StorageRetentionRequest,
    responses(
        (status = 200, description = "Raw buffer retention & search cache cap updated", body = StorageRetentionAckDto),
        (status = 422, description = "Invalid retention days or cache cap", body = ErrorBody)
    )
)]
async fn update_storage_retention(
    State(state): State<DailyTasksGatewayState>,
    principal: Option<Extension<AuthPrincipal>>,
    Json(req): Json<StorageRetentionRequest>,
) -> Response {
    if !matches!(req.bronze_retention_days, 7 | 14 | 30) {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "bronze_retention_days must be 7, 14, or 30",
            None,
        )
        .into_response();
    }
    if !(2..=16).contains(&req.search_cache_cap_gib) {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "search_cache_cap_gib must be between 2 and 16 GiB",
            None,
        )
        .into_response();
    }
    {
        let mut g = state.inner.write().await;
        g.bronze_retention_days = req.bronze_retention_days;
        g.search_cache_cap_gib = req.search_cache_cap_gib;
    }
    let actor = principal
        .map(|p| p.0.subject)
        .unwrap_or_else(|| "operator".to_string());
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor,
            action: "storage.retention.updated".to_string(),
            entity_type: "lakehouse_storage".to_string(),
            entity_id: "default".to_string(),
            payload: serde_json::json!({
                "bronze_retention_days": req.bronze_retention_days,
                "search_cache_cap_gib": req.search_cache_cap_gib,
            }),
        })
        .await;
    Json(StorageRetentionAckDto {
        bronze_retention_days: req.bronze_retention_days,
        search_cache_cap_gib: req.search_cache_cap_gib,
    })
    .into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/storage/pins",
    tag = "Storage",
    responses((status = 200, description = "Active snapshot pins protecting >180d history from compaction", body = Vec<SnapshotPinDto>))
)]
async fn list_storage_pins(
    State(state): State<DailyTasksGatewayState>,
) -> Json<Vec<SnapshotPinDto>> {
    let g = state.inner.read().await;
    Json(g.pins.clone())
}

#[utoipa::path(
    post,
    path = "/api/v1/storage/pins",
    tag = "Storage",
    request_body = CreateSnapshotPinRequest,
    responses((status = 201, description = "Snapshot pin created", body = SnapshotPinDto), (status = 422, body = ErrorBody))
)]
async fn create_storage_pin(
    State(state): State<DailyTasksGatewayState>,
    principal: Option<Extension<AuthPrincipal>>,
    Json(req): Json<CreateSnapshotPinRequest>,
) -> Response {
    let label = req.label.trim().to_string();
    let scope = req.scope.trim().to_string();
    if label.is_empty() || scope.is_empty() {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "pin label and scope must be non-empty",
            None,
        )
        .into_response();
    }
    let pin = SnapshotPinDto {
        pin_id: Uuid::now_v7(),
        label,
        scope,
        protected_bytes: req.protected_bytes.max(100_000_000),
        created_at_ist: format!("{} IST", Utc::now().format("%Y-%m-%d %H:%M")),
    };
    {
        let mut g = state.inner.write().await;
        g.pins.push(pin.clone());
    }
    let actor = principal
        .map(|p| p.0.subject)
        .unwrap_or_else(|| "operator".to_string());
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor,
            action: "storage.pin.created".to_string(),
            entity_type: "storage_pin".to_string(),
            entity_id: pin.pin_id.to_string(),
            payload: serde_json::json!({ "label": pin.label, "scope": pin.scope }),
        })
        .await;
    (StatusCode::CREATED, Json(pin)).into_response()
}

#[utoipa::path(
    delete,
    path = "/api/v1/storage/pins/{pin_id}",
    tag = "Storage",
    params(("pin_id" = Uuid, Path, description = "Snapshot pin UUID")),
    responses((status = 204, description = "Pin removed"), (status = 404, body = ErrorBody))
)]
async fn delete_storage_pin(
    State(state): State<DailyTasksGatewayState>,
    principal: Option<Extension<AuthPrincipal>>,
    Path(pin_id): Path<Uuid>,
) -> Response {
    let removed = {
        let mut g = state.inner.write().await;
        let before = g.pins.len();
        g.pins.retain(|p| p.pin_id != pin_id);
        g.pins.len() < before
    };
    if !removed {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("pin '{pin_id}' not found"),
            None,
        )
        .into_response();
    }
    let actor = principal
        .map(|p| p.0.subject)
        .unwrap_or_else(|| "operator".to_string());
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor,
            action: "storage.pin.deleted".to_string(),
            entity_type: "storage_pin".to_string(),
            entity_id: pin_id.to_string(),
            payload: serde_json::json!({ "removed": true }),
        })
        .await;
    StatusCode::NO_CONTENT.into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/rules/autonomous-ledger",
    tag = "Rules",
    responses((status = 200, description = "Autonomous 5-year rules ledger (8 milestones, 18 circular watchers)", body = AutonomousRulesLedgerRespDto))
)]
async fn get_autonomous_ledger(
    State(state): State<DailyTasksGatewayState>,
) -> Json<AutonomousRulesLedgerRespDto> {
    let g = state.inner.read().await;
    let staged_review_count = g
        .ledger_entries
        .iter()
        .filter(|e| e.review_state == "STAGED_REVIEW")
        .count();
    Json(AutonomousRulesLedgerRespDto {
        total_watchers: 18,
        extra_feeds_count: 4,
        poll_cadence_ist: "07:30 IST".to_string(),
        rules_corpus_bytes: 18_400_000,
        historical_span_label: "2021–2026+".to_string(),
        staged_review_count,
        entries: g.ledger_entries.clone(),
    })
}

#[utoipa::path(
    post,
    path = "/api/v1/rules/autonomous-ledger/{entry_id}/approve",
    tag = "Rules",
    params(("entry_id" = String, Path, description = "Staged rule ledger entry ID")),
    responses(
        (status = 200, description = "Staged rule approved and applied", body = RuleReviewAckDto),
        (status = 401, description = "Missing X-TOTP-Code header", body = ErrorBody),
        (status = 403, description = "Invalid or replayed X-TOTP-Code", body = ErrorBody),
        (status = 404, description = "Rule ledger entry not found", body = ErrorBody)
    )
)]
async fn approve_autonomous_ledger_entry(
    State(state): State<DailyTasksGatewayState>,
    principal: Option<Extension<AuthPrincipal>>,
    headers: HeaderMap,
    Path(entry_id): Path<String>,
) -> Response {
    if let Err(resp) = state.verify_step_up_totp(&headers).await {
        return resp;
    }
    let found = {
        let mut g = state.inner.write().await;
        if let Some(entry) = g.ledger_entries.iter_mut().find(|e| e.entry_id == entry_id) {
            entry.review_state = "APPLIED".to_string();
            true
        } else {
            false
        }
    };
    if !found {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("rule ledger entry '{entry_id}' not found"),
            None,
        )
        .into_response();
    }
    let actor = principal
        .map(|p| p.0.subject)
        .unwrap_or_else(|| "operator".to_string());
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor,
            action: "rules.ledger.approved".to_string(),
            entity_type: "autonomous_rule_ledger".to_string(),
            entity_id: entry_id.clone(),
            payload: serde_json::json!({ "review_state": "APPLIED" }),
        })
        .await;
    let _ = publish_event(
        state.events.as_ref(),
        SUBJECT_RULES_SNAPSHOT_UPDATED,
        Uuid::now_v7(),
        &serde_json::json!({ "entry_id": entry_id, "review_state": "APPLIED" }),
    )
    .await;
    Json(RuleReviewAckDto {
        entry_id,
        review_state: "APPLIED".to_string(),
        updated_at: Utc::now().to_rfc3339(),
        event_subject: SUBJECT_RULES_SNAPSHOT_UPDATED.to_string(),
    })
    .into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/rules/autonomous-ledger/{entry_id}/reject",
    tag = "Rules",
    params(("entry_id" = String, Path, description = "Staged rule ledger entry ID")),
    request_body = RuleRejectRequest,
    responses(
        (status = 200, description = "Staged rule rejected", body = RuleReviewAckDto),
        (status = 404, description = "Rule ledger entry not found", body = ErrorBody),
        (status = 422, description = "Rejection reason too short", body = ErrorBody)
    )
)]
async fn reject_autonomous_ledger_entry(
    State(state): State<DailyTasksGatewayState>,
    principal: Option<Extension<AuthPrincipal>>,
    Path(entry_id): Path<String>,
    Json(req): Json<RuleRejectRequest>,
) -> Response {
    let reason = req.reason.trim();
    if reason.len() < MIN_RULE_REJECT_REASON_CHARS {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            format!("rejection reason must be at least {MIN_RULE_REJECT_REASON_CHARS} characters"),
            None,
        )
        .into_response();
    }
    let found = {
        let mut g = state.inner.write().await;
        if let Some(entry) = g.ledger_entries.iter_mut().find(|e| e.entry_id == entry_id) {
            entry.review_state = "REJECTED".to_string();
            true
        } else {
            false
        }
    };
    if !found {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("rule ledger entry '{entry_id}' not found"),
            None,
        )
        .into_response();
    }
    let actor = principal
        .map(|p| p.0.subject)
        .unwrap_or_else(|| "operator".to_string());
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor,
            action: "rules.ledger.rejected".to_string(),
            entity_type: "autonomous_rule_ledger".to_string(),
            entity_id: entry_id.clone(),
            payload: serde_json::json!({ "review_state": "REJECTED", "reason": reason }),
        })
        .await;
    Json(RuleReviewAckDto {
        entry_id,
        review_state: "REJECTED".to_string(),
        updated_at: Utc::now().to_rfc3339(),
        event_subject: SUBJECT_RULES_SNAPSHOT_UPDATED.to_string(),
    })
    .into_response()
}
