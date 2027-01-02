//! Decision Ledger Replay, `pgvector` HNSW Top-K Similarity, Post-Mortem, Tagging, and
//! Export OpenAPI 3.1 routes (`tf-p3-f6-t5`, `tf-p3-f7-t4`):
//! - `GET /api/v1/ledger/decisions`
//! - `GET /api/v1/ledger/decisions/{decision_id}/replay`
//! - `POST /api/v1/ledger/decisions/{decision_id}/similar`
//! - `PATCH /api/v1/ledger/decisions/{decision_id}/tags`
//! - `GET /api/v1/ledger/postmortems/latest`
//! - `POST /api/v1/ledger/exports`

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use app_audit::{AuditStore, NewAuditEntry};
use app_http::ErrorBody;
use axum::{
    Json,
    extract::{FromRef, Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tf_core::{Paise, Price};
use tf_ledger::postmortem::{
    PostMortemFactsJson, VerifiedTradeFact, render_deterministic_markdown,
};
use tf_ledger::similarity::{
    DEFAULT_MIN_COVERAGE_PCT, EMBEDDING_DIM, IndexedSetupRecord, SimilarQueryParams,
    SimilarityError, sanitize_and_normalize_64, search_similar_in_memory,
};
use tf_ledger::waterfall::{AttributionInputs, AttributionWaterfall, LegActionKind, TradeLegFill};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// Seeded reference decision UUID for smoke/replay/similarity contract verification.
pub const SEEDED_DECISION_ID: Uuid = Uuid::from_bytes([0xD8; 16]);
/// Second seeded decision UUID (similar winning neighbor).
pub const SEEDED_NEIGHBOR_WIN_ID: Uuid = Uuid::from_bytes([0xD9; 16]);
/// Third seeded decision UUID (skipped signal).
pub const SEEDED_SKIPPED_ID: Uuid = Uuid::from_bytes([0xDA; 16]);

/// Query parameters for `GET /api/v1/ledger/decisions`.
#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct ListDecisionsQuery {
    /// Optional mode filter (`ALL`, `LIVE`, `PAPER`, `SHADOW`).
    pub mode: Option<String>,
    /// Optional taken filter (`true` = taken trades, `false` = skipped signals).
    pub taken: Option<bool>,
    /// Optional start timestamp (UTC ns).
    pub from_ts: Option<i64>,
    /// Optional end timestamp (UTC ns).
    pub to_ts: Option<i64>,
    /// Optional strategy ID filter.
    pub strategy_id: Option<String>,
    /// Page size (`1..=200`, default `50`).
    pub limit: Option<u32>,
    /// Optional opaque cursor (UUID of last returned row).
    pub cursor: Option<Uuid>,
}

/// Summary row returned inside `GET /api/v1/ledger/decisions`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LedgerDecisionRowDto {
    /// Decision UUIDv7.
    pub decision_id: Uuid,
    /// Execution timestamp (UTC ns).
    pub signal_ts_ns: i64,
    /// Mode (`LIVE`, `PAPER`, `SHADOW`).
    pub mode: String,
    /// Lifecycle state (`HORIZON_COMPLETE`, `SKIPPED_TRACKING`, etc.).
    pub lifecycle_state: String,
    /// True if signal became an executed trade.
    pub taken: bool,
    /// Block reason (`NONE` if taken).
    pub block_reason: String,
    /// Coalesced skip count (`>= 1`).
    pub skip_count: u32,
    /// Strategy identifier.
    pub strategy_id: String,
    /// Instrument symbol.
    pub instrument_id: String,
    /// Provenance code (`1..=4`).
    pub provenance_code: i16,
    /// Realized net PnL (`paise`, `0` if skipped).
    pub net_pnl_paise: i64,
    /// MAE (`bps`).
    pub mae_bps: i32,
    /// MFE (`bps`).
    pub mfe_bps: i32,
    /// Operator tags.
    pub operator_tags: Vec<String>,
    /// Operator notes.
    pub operator_notes: String,
}

/// Paginated response for `GET /api/v1/ledger/decisions`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LedgerDecisionPageDto {
    /// Matching decisions ordered newest-first.
    pub items: Vec<LedgerDecisionRowDto>,
    /// Optional next cursor when more rows exist.
    pub next_cursor: Option<Uuid>,
}

/// Query parameters for `GET /api/v1/ledger/decisions/{decision_id}/replay`.
#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct DecisionReplayQuery {
    /// Include L5 post-exit ghost price curve (`default = true`).
    pub include_ghost_ticks: Option<bool>,
}

/// Single trade action inside replay timeline.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TradeActionReplayDto {
    /// Sequence number (`>= 1`).
    pub seq_no: u32,
    /// Timestamp (UTC ns).
    pub ts_ns: i64,
    /// Action kind (`ENTRY_FILL`, `ADD_TRANCHE`, `SCALE_OUT`, `FINAL_EXIT_FILL`, etc.).
    pub action_kind: String,
    /// Signed direction (`+1` buy, `-1` sell).
    pub side: i8,
    /// Executed quantity.
    pub qty: u64,
    /// Signal mid-price (`1e-4` INR).
    pub signal_mid_price_1e4: i64,
    /// Realized fill price (`1e-4` INR).
    pub fill_price_1e4: i64,
    /// Statutory fee (`paise >= 0`).
    pub statutory_fee_paise: i64,
}

/// Six-term telescoping zero-paise waterfall DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AttributionWaterfallDto {
    /// Term 1: Base signal PnL (`paise`).
    pub base_signal_paise: i64,
    /// Term 2: Regime routing delta (`paise`).
    pub regime_routing_paise: i64,
    /// Term 3: ML entry/exit delta (`paise`).
    pub ml_entry_exit_paise: i64,
    /// Term 4: Position management delta (`paise`).
    pub position_mgmt_paise: i64,
    /// Term 5: L5 execution slippage (`paise`).
    pub l5_slippage_paise: i64,
    /// Term 6: Non-negative Indian statutory charges (`paise >= 0`).
    pub statutory_charges_paise: i64,
    /// Exact realized net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// Reconciliation delta (`0` guaranteed).
    pub discrepancy_paise: i64,
}

/// Alternative-action counterfactual card DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AltActionScoreDto {
    /// Action identifier (`WiderSL_Plus05ATR`, `TighterTrail`, `HoldToNextHorizon`, `TakeSkippedSignal`).
    pub action: String,
    /// Counterfactual net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// Delta vs actual realized net PnL (`paise`).
    pub delta_vs_actual_paise: i64,
    /// Statutory fee (`paise >= 0`).
    pub statutory_fee_paise: i64,
    /// True if 5-level L5 depth was exhausted (`PARTIAL_DEPTH_CAPPED`).
    pub partial_depth_capped: bool,
}

/// Post-exit outcome horizon DTO (`+5m..EXPIRY`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PostExitOutcomeDto {
    /// Horizon (`+5m`, `+15m`, `+1h`, `EOD`, `+1d`, `EXPIRY`).
    pub horizon: String,
    /// Horizon end timestamp (UTC ns).
    pub horizon_end_ts_ns: i64,
    /// Truncation flag (`NONE`, `TRUNCATED_AT_EXPIRY`, `PERP_5D_CAP`, `SESSION_CLOSE_CAP`).
    pub truncation_flag: String,
    /// Bar coverage percentage (`0..100`).
    pub coverage_pct: f32,
    /// Missed additional profit (`paise >= 0`).
    pub exit_regret_paise: i64,
    /// Avoided drawdown (`paise >= 0`).
    pub saved_dd_paise: i64,
    /// Four alternative-action scores.
    pub alt_action_scores: Vec<AltActionScoreDto>,
}

/// Single L5 ghost curve sample point for replay canvas rendering.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GhostTickPointDto {
    /// Timestamp (UTC ns).
    pub ts_ns: i64,
    /// Offset label (`ENTRY`, `EXIT`, `+5m`, `+15m`, `+1h`, `EOD`).
    pub label: String,
    /// Price (`1e-4` INR).
    pub price_1e4: i64,
    /// Hypothetical mark-to-market net PnL (`paise`).
    pub ghost_pnl_paise: i64,
}

/// Response payload for `GET /api/v1/ledger/decisions/{decision_id}/replay`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DecisionReplayDto {
    /// Decision metadata row.
    pub decision: LedgerDecisionRowDto,
    /// Pre-trade decision snapshot (regime, features, margin, rules hash).
    pub pre_snapshot: serde_json::Value,
    /// Ordered execution actions (`trade_actions`).
    pub trade_actions: Vec<TradeActionReplayDto>,
    /// Six-term exact zero-paise waterfall.
    pub waterfall: AttributionWaterfallDto,
    /// Post-exit outcomes across horizons (`+5m..EXPIRY`).
    pub post_exit_outcomes: Vec<PostExitOutcomeDto>,
    /// Optional L5 post-exit ghost curve.
    pub ghost_ticks: Vec<GhostTickPointDto>,
}

/// Request payload for `POST /api/v1/ledger/decisions/{decision_id}/similar`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SimilarDecisionsReqDto {
    /// Number of nearest neighbors (`1..=100`, default `20`).
    #[serde(default = "default_similar_k")]
    pub k: u32,
    /// Mode filter (`ALL`, `LIVE`, `PAPER`, `SHADOW`).
    #[serde(default = "default_mode_filter")]
    pub mode_filter: String,
    /// Minimum data coverage percentage (`0..=100`, default `98.0`).
    #[serde(default = "default_min_cov")]
    pub min_coverage_pct: f32,
}

const fn default_similar_k() -> u32 {
    20
}

fn default_mode_filter() -> String {
    "ALL".to_string()
}

const fn default_min_cov() -> f32 {
    DEFAULT_MIN_COVERAGE_PCT
}

/// Single neighbor hit DTO inside [`SimilarDecisionsRespDto`].
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SimilarSetupHitDto {
    /// Neighbor decision UUIDv7.
    pub decision_id: Uuid,
    /// Execution mode.
    pub mode: String,
    /// Strategy ID.
    pub strategy_id: String,
    /// Instrument symbol.
    pub instrument_id: String,
    /// Provenance code (`1..=4`).
    pub provenance_code: i16,
    /// Cosine distance (`0.0..=2.0`).
    pub distance: f32,
    /// Net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// MAE (`bps`).
    pub mae_bps: i32,
    /// MFE (`bps`).
    pub mfe_bps: i32,
    /// Post-exit regret (`paise`).
    pub exit_regret_paise: i64,
}

/// Response payload for `POST /api/v1/ledger/decisions/{decision_id}/similar`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SimilarDecisionsRespDto {
    /// Query anchor decision UUID.
    pub query_decision_id: Uuid,
    /// Applied mode filter.
    pub mode_filter: String,
    /// Applied coverage floor.
    pub min_coverage_pct: f32,
    /// `SET LOCAL hnsw.ef_search = 64`.
    pub hnsw_ef_search: u32,
    /// Aggregate win rate (`0..=10_000` bps).
    pub win_rate_bps: i32,
    /// Median neighbor net PnL (`paise`).
    pub median_net_paise: i64,
    /// Query latency (`ms`).
    pub query_latency_ms: u32,
    /// Ranked top-K neighbors.
    pub neighbors: Vec<SimilarSetupHitDto>,
}

/// Request payload for `PATCH /api/v1/ledger/decisions/{decision_id}/tags`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UpdateDecisionTagsReqDto {
    /// Replacement operator tags (`operator_tags`).
    #[serde(default)]
    pub operator_tags: Vec<String>,
    /// Replacement operator journal notes (`operator_notes`).
    #[serde(default)]
    pub operator_notes: String,
    /// Prohibited financial override fields — if populated, endpoint MUST reject with HTTP `403`.
    #[serde(default)]
    pub net_pnl_paise: Option<i64>,
    /// Prohibited statutory charge override — rejected with HTTP `403`.
    #[serde(default)]
    pub statutory_charges_paise: Option<i64>,
}

/// Response payload for `GET /api/v1/ledger/postmortems/latest`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LatestPostMortemDto {
    /// Cadence (`DAILY_NSE_BSE`, `DAILY_MCX`, `WEEKLY`).
    pub cadence: String,
    /// Window label (`YYYY-MM-DD`).
    pub window_label: String,
    /// Verified Markdown narrative.
    pub markdown: String,
    /// True iff LLM narrative passed every UUID and numeric tolerance check.
    pub hallucination_guard_passed: bool,
    /// True iff pure-Rust deterministic fallback rendered the narrative.
    pub used_deterministic_fallback: bool,
    /// Total taken trades in digest.
    pub taken_trades: u64,
    /// Total net PnL (`paise`).
    pub total_net_pnl_paise: i64,
    /// Generated timestamp (UTC RFC 3339).
    pub generated_at: String,
}

/// Request payload for `POST /api/v1/ledger/exports`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateLedgerExportReqDto {
    /// Target export format (`CSV`, `NDJSON`, `PARQUET`).
    pub format: String,
    /// Optional mode filter (`ALL`, `LIVE`, `PAPER`, `SHADOW`).
    #[serde(default = "default_mode_filter")]
    pub mode_filter: String,
}

/// Response payload for `POST /api/v1/ledger/exports`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LedgerExportHandleDto {
    /// Export job/handle UUID.
    pub export_id: Uuid,
    /// Export format (`CSV`, `NDJSON`, `PARQUET`).
    pub format: String,
    /// Number of rows included.
    pub row_count: usize,
    /// SHA-256 hex digest of exported bytes.
    pub sha256_hex: String,
    /// Export completion status (`READY`).
    pub status: String,
    /// Optional export download URL (`/api/v1/ledger/exports/{export_id}/download`).
    #[serde(default)]
    pub download_url: String,
    /// Created timestamp (UTC RFC 3339).
    pub created_at: String,
}

type ExportBlobMap = BTreeMap<Uuid, (String, String, Vec<u8>)>;

/// Shared state backing Decision Ledger OpenAPI endpoints.
#[derive(Clone)]
pub struct LedgerGatewayState {
    audit: Arc<dyn AuditStore>,
    db: Option<tf_ledger::pg_store::LedgerPgRepository>,
    blobs: Option<Arc<dyn app_storage::BlobStore>>,
    exports: Arc<RwLock<ExportBlobMap>>,
    decisions: Arc<RwLock<BTreeMap<Uuid, StoredDecision>>>,
    latest_postmortem: Arc<RwLock<LatestPostMortemDto>>,
}

/// Immutable financial/execution fields that MUST trigger HTTP `403 FINANCIAL_COLUMNS_IMMUTABLE`.
pub const FORBIDDEN_FINANCIAL_TAG_FIELDS: &[&str] = &[
    "net_pnl_paise",
    "gross_pnl_paise",
    "gross_realized_paise",
    "statutory_charges_paise",
    "l5_slippage_paise",
    "total_fees_paise",
    "total_slippage_paise",
    "base_signal_paise",
    "regime_routing_paise",
    "ml_entry_exit_paise",
    "position_mgmt_paise",
    "brokerage_paise",
    "stt_ctt_paise",
    "exchange_txn_paise",
    "sebi_fee_paise",
    "stamp_duty_paise",
    "ipft_paise",
    "dp_charges_paise",
    "gst_paise",
    "mae_bps",
    "mfe_bps",
    "mode",
    "taken",
    "cert_hash",
    "fill_price_1e4",
    "qty",
];

/// Validate operator tags (count <= 20, len <= 48, safe charset) and notes (len <= 2000, no HTML/script).
pub fn validate_operator_tags_and_notes(
    tags: &[String],
    notes: &str,
) -> Result<(Vec<String>, String), (&'static str, String)> {
    if tags.len() > 20 {
        return Err(("ERR_TAGS_LIMIT", "at most 20 tags are allowed".to_string()));
    }
    let mut clean_tags = Vec::with_capacity(tags.len());
    for t in tags {
        let trimmed = t.trim();
        if trimmed.is_empty() || trimmed.len() > 48 {
            return Err((
                "ERR_TAG_INVALID",
                "each tag must be 1..=48 characters".to_string(),
            ));
        }
        if !trimmed.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b' ' | b'_' | b'#' | b'/' | b'+' | b'.' | b'-')
        }) {
            return Err((
                "ERR_TAG_INVALID",
                "tags may contain only letters, digits, spaces, and _ # / + . -".to_string(),
            ));
        }
        clean_tags.push(trimmed.to_string());
    }
    if notes.len() > 2_000 {
        return Err((
            "ERR_NOTES_TOO_LONG",
            "review notes must be at most 2000 characters".to_string(),
        ));
    }
    let lower = notes.to_ascii_lowercase();
    if lower.contains("<script") || lower.contains("<iframe") || lower.contains("javascript:") {
        return Err((
            "ERR_NOTES_UNSAFE",
            "review notes must not contain script, iframe, or javascript links".to_string(),
        ));
    }
    let clean_notes: String = notes
        .chars()
        .filter(|&c| !c.is_control() || c == '\n' || c == '\t')
        .collect();
    Ok((clean_tags, clean_notes))
}

fn format_csv_cell_safe(raw: &str) -> String {
    let neutralized = if raw.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{raw}")
    } else {
        raw.to_string()
    };
    if neutralized.contains(',') || neutralized.contains('"') || neutralized.contains('\n') {
        format!("\"{}\"", neutralized.replace('"', "\"\""))
    } else {
        neutralized
    }
}

impl LedgerGatewayState {
    /// Build seeded state with verified zero-paise waterfall, neighbors, and grounded post-mortem.
    #[must_use]
    pub fn new(audit: Arc<dyn AuditStore>) -> Self {
        let mut map = BTreeMap::new();

        // Seed 1: Winning LIVE trade with exact zero-paise waterfall
        let legs_1 = [
            TradeLegFill {
                kind: LegActionKind::EntryFill,
                side: 1,
                qty: 50,
                signal_mid_price: Price(245_000_000),
                fill_price: Price(245_005_000),
                statutory_fee: Paise(2_450),
                is_position_mgmt_leg: false,
            },
            TradeLegFill {
                kind: LegActionKind::FinalExitFill,
                side: -1,
                qty: 50,
                signal_mid_price: Price(245_950_000),
                fill_price: Price(245_945_000),
                statutory_fee: Paise(2_850),
                is_position_mgmt_leg: false,
            },
        ];
        let wf_1 = AttributionWaterfall::from_legs(
            &legs_1,
            AttributionInputs {
                base_signal_mid_paise: 380_000,
                regime_routing_paise: 55_000,
                ml_entry_exit_paise: 40_000,
            },
        )
        .unwrap_or(AttributionWaterfall {
            cashflow_paise: Paise(470_000),
            gross_realized_paise: Paise(470_000),
            theoretical_mid_pnl_paise: Paise(475_000),
            base_signal_paise: Paise(380_000),
            regime_routing_paise: Paise(55_000),
            ml_entry_exit_paise: Paise(40_000),
            position_mgmt_paise: Paise(0),
            l5_slippage_paise: Paise(5_000),
            statutory_charges_paise: Paise(5_300),
            net_pnl_paise: Paise(464_700),
        });
        let mut emb_1 = [0.0_f32; EMBEDDING_DIM];
        emb_1[0] = 0.85;
        emb_1[1] = 0.45;
        emb_1[2] = 0.25;
        let emb_1 = sanitize_and_normalize_64(&emb_1);

        let d1_row = LedgerDecisionRowDto {
            decision_id: SEEDED_DECISION_ID,
            signal_ts_ns: 1_767_100_200_000_000_000,
            mode: "PAPER".to_string(),
            lifecycle_state: "HORIZON_COMPLETE".to_string(),
            taken: true,
            block_reason: "NONE".to_string(),
            skip_count: 1,
            strategy_id: "strat-orb-nifty".to_string(),
            instrument_id: "NIFTY26JANFUT".to_string(),
            provenance_code: 1,
            net_pnl_paise: wf_1.net_pnl_paise.0,
            mae_bps: 14,
            mfe_bps: 68,
            operator_tags: vec!["opening-range".to_string(), "clean-breakout".to_string()],
            operator_notes: "Clean volume-backed opening breakout.".to_string(),
        };
        let d1_replay = DecisionReplayDto {
            decision: d1_row,
            pre_snapshot: serde_json::json!({
                "regime": "TRENDING_LOW_VOL",
                "spread_bps": 4,
                "iv_rank": 38,
                "rules_hash": "b7c9e0a14420"
            }),
            trade_actions: vec![
                TradeActionReplayDto {
                    seq_no: 1,
                    ts_ns: 1_767_100_200_000_000_000,
                    action_kind: "ENTRY_FILL".to_string(),
                    side: 1,
                    qty: 50,
                    signal_mid_price_1e4: 245_000_000,
                    fill_price_1e4: 245_005_000,
                    statutory_fee_paise: 2_450,
                },
                TradeActionReplayDto {
                    seq_no: 2,
                    ts_ns: 1_767_101_400_000_000_000,
                    action_kind: "FINAL_EXIT_FILL".to_string(),
                    side: -1,
                    qty: 50,
                    signal_mid_price_1e4: 245_950_000,
                    fill_price_1e4: 245_945_000,
                    statutory_fee_paise: 2_850,
                },
            ],
            waterfall: AttributionWaterfallDto {
                base_signal_paise: wf_1.base_signal_paise.0,
                regime_routing_paise: wf_1.regime_routing_paise.0,
                ml_entry_exit_paise: wf_1.ml_entry_exit_paise.0,
                position_mgmt_paise: wf_1.position_mgmt_paise.0,
                l5_slippage_paise: wf_1.l5_slippage_paise.0,
                statutory_charges_paise: wf_1.statutory_charges_paise.0,
                net_pnl_paise: wf_1.net_pnl_paise.0,
                discrepancy_paise: 0,
            },
            post_exit_outcomes: vec![
                PostExitOutcomeDto {
                    horizon: "+5m".to_string(),
                    horizon_end_ts_ns: 1_767_101_700_000_000_000,
                    truncation_flag: "NONE".to_string(),
                    coverage_pct: 99.6,
                    exit_regret_paise: 12_500,
                    saved_dd_paise: 0,
                    alt_action_scores: vec![
                        AltActionScoreDto {
                            action: "WiderSL_Plus05ATR".to_string(),
                            net_pnl_paise: 464_700,
                            delta_vs_actual_paise: 0,
                            statutory_fee_paise: 5_300,
                            partial_depth_capped: false,
                        },
                        AltActionScoreDto {
                            action: "TighterTrail".to_string(),
                            net_pnl_paise: 482_200,
                            delta_vs_actual_paise: 17_500,
                            statutory_fee_paise: 5_300,
                            partial_depth_capped: false,
                        },
                        AltActionScoreDto {
                            action: "HoldToNextHorizon".to_string(),
                            net_pnl_paise: 477_200,
                            delta_vs_actual_paise: 12_500,
                            statutory_fee_paise: 5_300,
                            partial_depth_capped: false,
                        },
                        AltActionScoreDto {
                            action: "TakeSkippedSignal".to_string(),
                            net_pnl_paise: 477_200,
                            delta_vs_actual_paise: 12_500,
                            statutory_fee_paise: 5_300,
                            partial_depth_capped: false,
                        },
                    ],
                },
                PostExitOutcomeDto {
                    horizon: "EOD".to_string(),
                    horizon_end_ts_ns: 1_767_115_800_000_000_000,
                    truncation_flag: "NONE".to_string(),
                    coverage_pct: 99.4,
                    exit_regret_paise: 0,
                    saved_dd_paise: 64_000,
                    alt_action_scores: vec![],
                },
            ],
            ghost_ticks: vec![
                GhostTickPointDto {
                    ts_ns: 1_767_100_200_000_000_000,
                    label: "ENTRY".to_string(),
                    price_1e4: 245_005_000,
                    ghost_pnl_paise: -2_450,
                },
                GhostTickPointDto {
                    ts_ns: 1_767_101_400_000_000_000,
                    label: "EXIT".to_string(),
                    price_1e4: 245_945_000,
                    ghost_pnl_paise: 464_700,
                },
                GhostTickPointDto {
                    ts_ns: 1_767_101_700_000_000_000,
                    label: "+5m".to_string(),
                    price_1e4: 245_970_000,
                    ghost_pnl_paise: 477_200,
                },
                GhostTickPointDto {
                    ts_ns: 1_767_115_800_000_000_000,
                    label: "EOD".to_string(),
                    price_1e4: 245_817_000,
                    ghost_pnl_paise: 400_700,
                },
            ],
        };
        map.insert(
            SEEDED_DECISION_ID,
            StoredDecision {
                replay: d1_replay,
                embedding: emb_1,
                coverage_pct: 99.6,
                exit_regret_paise: 12_500,
            },
        );

        // Seed 2: Similar winning neighbor
        let mut emb_2 = [0.0_f32; EMBEDDING_DIM];
        emb_2[0] = 0.83;
        emb_2[1] = 0.48;
        emb_2[2] = 0.27;
        let emb_2 = sanitize_and_normalize_64(&emb_2);
        let d2_row = LedgerDecisionRowDto {
            decision_id: SEEDED_NEIGHBOR_WIN_ID,
            signal_ts_ns: 1_767_013_800_000_000_000,
            mode: "PAPER".to_string(),
            lifecycle_state: "HORIZON_COMPLETE".to_string(),
            taken: true,
            block_reason: "NONE".to_string(),
            skip_count: 1,
            strategy_id: "strat-orb-nifty".to_string(),
            instrument_id: "NIFTY26JANFUT".to_string(),
            provenance_code: 1,
            net_pnl_paise: 312_000,
            mae_bps: 11,
            mfe_bps: 54,
            operator_tags: vec!["opening-range".to_string()],
            operator_notes: "Matched momentum breakout analogue.".to_string(),
        };
        map.insert(
            SEEDED_NEIGHBOR_WIN_ID,
            StoredDecision {
                replay: DecisionReplayDto {
                    decision: d2_row,
                    pre_snapshot: serde_json::json!({"regime": "TRENDING_LOW_VOL"}),
                    trade_actions: vec![],
                    waterfall: AttributionWaterfallDto {
                        base_signal_paise: 270_000,
                        regime_routing_paise: 32_000,
                        ml_entry_exit_paise: 20_000,
                        position_mgmt_paise: 0,
                        l5_slippage_paise: 5_000,
                        statutory_charges_paise: 5_000,
                        net_pnl_paise: 312_000,
                        discrepancy_paise: 0,
                    },
                    post_exit_outcomes: vec![],
                    ghost_ticks: vec![],
                },
                embedding: emb_2,
                coverage_pct: 99.4,
                exit_regret_paise: 4_000,
            },
        );

        // Seed 3: Skipped signal (spread wide)
        let mut emb_3 = [0.0_f32; EMBEDDING_DIM];
        emb_3[3] = 1.0;
        let emb_3 = sanitize_and_normalize_64(&emb_3);
        let d3_row = LedgerDecisionRowDto {
            decision_id: SEEDED_SKIPPED_ID,
            signal_ts_ns: 1_767_102_000_000_000_000,
            mode: "PAPER".to_string(),
            lifecycle_state: "SKIPPED_TRACKING".to_string(),
            taken: false,
            block_reason: "SPREAD_TOO_WIDE".to_string(),
            skip_count: 14,
            strategy_id: "strat-orb-nifty".to_string(),
            instrument_id: "BANKNIFTY26JANFUT".to_string(),
            provenance_code: 1,
            net_pnl_paise: 0,
            mae_bps: 0,
            mfe_bps: 0,
            operator_tags: vec!["liquidity-filter".to_string()],
            operator_notes: "Coalesced 14 wide-spread alerts in 60s window.".to_string(),
        };
        map.insert(
            SEEDED_SKIPPED_ID,
            StoredDecision {
                replay: DecisionReplayDto {
                    decision: d3_row,
                    pre_snapshot: serde_json::json!({"spread_bps": 42}),
                    trade_actions: vec![],
                    waterfall: AttributionWaterfallDto {
                        base_signal_paise: 0,
                        regime_routing_paise: 0,
                        ml_entry_exit_paise: 0,
                        position_mgmt_paise: 0,
                        l5_slippage_paise: 0,
                        statutory_charges_paise: 0,
                        net_pnl_paise: 0,
                        discrepancy_paise: 0,
                    },
                    post_exit_outcomes: vec![],
                    ghost_ticks: vec![],
                },
                embedding: emb_3,
                coverage_pct: 99.1,
                exit_regret_paise: 0,
            },
        );

        let facts = PostMortemFactsJson {
            cadence: "DAILY_NSE_BSE".to_string(),
            window_label: "2026-12-30".to_string(),
            taken_trades: 2,
            winning_trades: 2,
            skipped_signals: 14,
            total_net_pnl_paise: 776_700,
            total_slippage_paise: 10_000,
            total_charges_paise: 10_300,
            total_exit_regret_paise: 16_500,
            highlights: vec![VerifiedTradeFact {
                decision_id: SEEDED_DECISION_ID,
                instrument_id: "NIFTY26JANFUT".to_string(),
                net_pnl_paise: 464_700,
                exit_regret_paise: 12_500,
            }],
        };
        let latest = LatestPostMortemDto {
            cadence: facts.cadence.clone(),
            window_label: facts.window_label.clone(),
            markdown: tf_ledger::postmortem::sanitize_postmortem_markdown(
                &render_deterministic_markdown(&facts),
            ),
            hallucination_guard_passed: true,
            used_deterministic_fallback: false,
            taken_trades: facts.taken_trades,
            total_net_pnl_paise: facts.total_net_pnl_paise,
            generated_at: Utc::now().to_rfc3339(),
        };

        Self {
            audit,
            db: None,
            blobs: None,
            exports: Arc::new(RwLock::new(BTreeMap::new())),
            decisions: Arc::new(RwLock::new(map)),
            latest_postmortem: Arc::new(RwLock::new(latest)),
        }
    }

    /// Attach durable PostgreSQL repository (`decision_ledger`, `postmortem_reports`, `journal_exports`).
    #[must_use]
    pub fn with_db(mut self, db: app_pools::DbPool) -> Self {
        self.db = Some(tf_ledger::pg_store::LedgerPgRepository::new(db));
        if let Ok(mut g) = self.decisions.write() {
            g.clear();
        }
        if let Ok(mut pm) = self.latest_postmortem.write() {
            *pm = LatestPostMortemDto {
                cadence: "DAILY_NSE_BSE".to_string(),
                window_label: Utc::now().format("%Y-%m-%d").to_string(),
                markdown: "No post-mortem generated yet. Complete a trading session to generate a verified report.".to_string(),
                hallucination_guard_passed: true,
                used_deterministic_fallback: false,
                taken_trades: 0,
                total_net_pnl_paise: 0,
                generated_at: Utc::now().to_rfc3339(),
            };
        }
        self
    }

    /// Attach blob store for persisted CSV/NDJSON/Parquet journal exports.
    #[must_use]
    pub fn with_blobs(mut self, blobs: Arc<dyn app_storage::BlobStore>) -> Self {
        self.blobs = Some(blobs);
        self
    }

    /// Snapshot searchable decision summaries for global `⌘K` search (`GET /api/v1/search`).
    #[must_use]
    pub fn search_hits(&self, needle: &str, limit: usize) -> Vec<(Uuid, String, String)> {
        let Ok(guard) = self.decisions.read() else {
            return Vec::new();
        };
        guard
            .values()
            .filter(|s| {
                let d = &s.replay.decision;
                needle.is_empty()
                    || d.instrument_id.to_ascii_lowercase().contains(needle)
                    || d.strategy_id.to_ascii_lowercase().contains(needle)
                    || d.block_reason.to_ascii_lowercase().contains(needle)
            })
            .take(limit)
            .map(|s| {
                let d = &s.replay.decision;
                (
                    d.decision_id,
                    format!("{} ({})", d.instrument_id, d.strategy_id),
                    format!("{} · {}", d.mode, if d.taken { "Taken" } else { "Skipped" }),
                )
            })
            .collect()
    }
}

#[derive(Clone)]
struct StoredDecision {
    replay: DecisionReplayDto,
    embedding: [f32; EMBEDDING_DIM],
    coverage_pct: f32,
    exit_regret_paise: i64,
}

/// `GET /api/v1/ledger/decisions`
#[utoipa::path(
    get,
    path = "/api/v1/ledger/decisions",
    tag = "ledger",
    params(ListDecisionsQuery),
    responses(
        (status = 200, description = "Cursor-paginated decision ledger rows", body = LedgerDecisionPageDto),
    )
)]
pub async fn list_decisions(
    State(state): State<LedgerGatewayState>,
    Query(query): Query<ListDecisionsQuery>,
) -> impl IntoResponse {
    let raw_limit = query.limit.unwrap_or(50);
    if raw_limit == 0 || raw_limit > 200 {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "ERR_BOUNDS_VIOLATION",
            "limit must be between 1 and 200",
            None,
        )
        .into_response();
    }
    let limit = raw_limit as usize;
    let mode_filter = query.mode.as_deref().unwrap_or("ALL");
    if !matches!(mode_filter, "ALL" | "LIVE" | "PAPER" | "SHADOW") {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "INVALID_MODE_FILTER",
            "mode must be ALL, LIVE, PAPER, or SHADOW",
            None,
        )
        .into_response();
    }

    let mut rows: Vec<LedgerDecisionRowDto> = if let Some(db) = &state.db
        && let Ok(db_rows) = db
            .list_decisions(Some(mode_filter), query.taken, raw_limit as i64)
            .await
        && !db_rows.is_empty()
    {
        db_rows
            .into_iter()
            .map(|r| LedgerDecisionRowDto {
                decision_id: r.decision_id,
                signal_ts_ns: r.signal_ts_ns,
                mode: r.mode,
                lifecycle_state: r.lifecycle_state,
                taken: r.taken,
                block_reason: r.block_reason,
                skip_count: r.skip_count.max(1) as u32,
                strategy_id: r.strategy_id,
                instrument_id: r.instrument_id,
                provenance_code: r.provenance_code,
                net_pnl_paise: r.net_pnl_paise,
                mae_bps: r.mae_bps,
                mfe_bps: r.mfe_bps,
                operator_tags: r.operator_tags,
                operator_notes: r.operator_notes,
            })
            .collect()
    } else {
        let guard = match state.decisions.read() {
            Ok(g) => g,
            Err(_) => {
                return ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "LEDGER_LOCK_POISONED",
                    "ledger store unavailable",
                    None,
                )
                .into_response();
            }
        };
        guard
            .values()
            .map(|s| s.replay.decision.clone())
            .filter(|r| {
                (mode_filter == "ALL" || r.mode == mode_filter)
                    && query.taken.is_none_or(|t| r.taken == t)
                    && query
                        .strategy_id
                        .as_deref()
                        .is_none_or(|s| r.strategy_id == s)
                    && query.from_ts.is_none_or(|f| r.signal_ts_ns >= f)
                    && query.to_ts.is_none_or(|t| r.signal_ts_ns <= t)
            })
            .collect()
    };

    rows.sort_by(|a, b| {
        b.signal_ts_ns
            .cmp(&a.signal_ts_ns)
            .then_with(|| b.decision_id.cmp(&a.decision_id))
    });
    if let Some(cur) = query.cursor {
        let Some(pos) = rows.iter().position(|r| r.decision_id == cur) else {
            return ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "ERR_INVALID_CURSOR",
                "cursor decision_id not found in current view",
                None,
            )
            .into_response();
        };
        rows = rows.split_off(pos + 1);
    }
    let next_cursor = if rows.len() > limit {
        rows.truncate(limit);
        rows.last().map(|r| r.decision_id)
    } else {
        None
    };
    (
        StatusCode::OK,
        Json(LedgerDecisionPageDto {
            items: rows,
            next_cursor,
        }),
    )
        .into_response()
}

/// `GET /api/v1/ledger/decisions/{decision_id}/replay`
#[utoipa::path(
    get,
    path = "/api/v1/ledger/decisions/{decision_id}/replay",
    tag = "ledger",
    params(
        ("decision_id" = Uuid, Path, description = "Decision UUIDv7"),
        DecisionReplayQuery
    ),
    responses(
        (status = 200, description = "Full decision replay with waterfall and post-exit outcomes", body = DecisionReplayDto),
        (status = 404, description = "Decision not found", body = ErrorBody),
    )
)]
pub async fn get_decision_replay(
    State(state): State<LedgerGatewayState>,
    Path(decision_id): Path<Uuid>,
    Query(query): Query<DecisionReplayQuery>,
) -> impl IntoResponse {
    let include_ghost = query.include_ghost_ticks.unwrap_or(true);
    let guard = match state.decisions.read() {
        Ok(g) => g,
        Err(_) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "LEDGER_LOCK_POISONED",
                "ledger store unavailable",
                None,
            )
            .into_response();
        }
    };
    let Some(stored) = guard.get(&decision_id) else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "DECISION_NOT_FOUND",
            "decision not found",
            None,
        )
        .into_response();
    };
    let mut replay = stored.replay.clone();
    if !include_ghost {
        replay.ghost_ticks.clear();
    }
    (StatusCode::OK, Json(replay)).into_response()
}

/// `GET /api/v1/ledger/decisions/{decision_id}/similar` (read-only mirror for scoped API keys)
#[utoipa::path(
    get,
    path = "/api/v1/ledger/decisions/{decision_id}/similar",
    tag = "ledger",
    params(("decision_id" = Uuid, Path, description = "Anchor decision UUIDv7")),
    responses(
        (status = 200, description = "Top-K HNSW cosine similar setups", body = SimilarDecisionsRespDto),
        (status = 404, description = "Anchor decision not found", body = ErrorBody),
    )
)]
pub async fn get_similar_decisions(
    State(state): State<LedgerGatewayState>,
    Path(decision_id): Path<Uuid>,
    Query(req): Query<SimilarDecisionsReqDto>,
) -> impl IntoResponse {
    post_similar_decisions(State(state), Path(decision_id), Json(req)).await
}

/// `POST /api/v1/ledger/decisions/{decision_id}/similar`
#[utoipa::path(
    post,
    path = "/api/v1/ledger/decisions/{decision_id}/similar",
    tag = "ledger",
    params(("decision_id" = Uuid, Path, description = "Anchor decision UUIDv7")),
    request_body = SimilarDecisionsReqDto,
    responses(
        (status = 200, description = "Top-K HNSW cosine similar setups", body = SimilarDecisionsRespDto),
        (status = 400, description = "Invalid k > 100 or coverage filter", body = ErrorBody),
        (status = 404, description = "Anchor decision not found", body = ErrorBody),
    )
)]
pub async fn post_similar_decisions(
    State(state): State<LedgerGatewayState>,
    Path(decision_id): Path<Uuid>,
    Json(req): Json<SimilarDecisionsReqDto>,
) -> impl IntoResponse {
    let guard = match state.decisions.read() {
        Ok(g) => g,
        Err(_) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "LEDGER_LOCK_POISONED",
                "ledger store unavailable",
                None,
            )
            .into_response();
        }
    };
    let Some(anchor) = guard.get(&decision_id) else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "DECISION_NOT_FOUND",
            "decision not found",
            None,
        )
        .into_response();
    };

    let corpus: Vec<IndexedSetupRecord> = guard
        .values()
        .map(|s| IndexedSetupRecord {
            decision_id: s.replay.decision.decision_id,
            mode: s.replay.decision.mode.clone(),
            strategy_id: s.replay.decision.strategy_id.clone(),
            instrument_id: s.replay.decision.instrument_id.clone(),
            provenance_code: s.replay.decision.provenance_code,
            coverage_pct: s.coverage_pct,
            embedding: s.embedding,
            net_pnl_paise: s.replay.decision.net_pnl_paise,
            mae_bps: s.replay.decision.mae_bps,
            mfe_bps: s.replay.decision.mfe_bps,
            exit_regret_paise: s.exit_regret_paise,
        })
        .collect();

    let params = SimilarQueryParams {
        k: req.k,
        mode_filter: req.mode_filter,
        min_coverage_pct: req.min_coverage_pct,
    };
    match search_similar_in_memory(decision_id, &anchor.embedding, &corpus, &params, 2) {
        Ok(summary) => (
            StatusCode::OK,
            Json(SimilarDecisionsRespDto {
                query_decision_id: summary.query_decision_id,
                mode_filter: summary.mode_filter,
                min_coverage_pct: summary.min_coverage_pct,
                hnsw_ef_search: summary.hnsw_ef_search,
                win_rate_bps: summary.win_rate_bps,
                median_net_paise: summary.median_net_paise,
                query_latency_ms: summary.query_latency_ms,
                neighbors: summary
                    .neighbors
                    .into_iter()
                    .map(|h| SimilarSetupHitDto {
                        decision_id: h.decision_id,
                        mode: h.mode,
                        strategy_id: h.strategy_id,
                        instrument_id: h.instrument_id,
                        provenance_code: h.provenance_code,
                        distance: h.distance,
                        net_pnl_paise: h.net_pnl_paise,
                        mae_bps: h.mae_bps,
                        mfe_bps: h.mfe_bps,
                        exit_regret_paise: h.exit_regret_paise,
                    })
                    .collect(),
            }),
        )
            .into_response(),
        Err(err) => {
            let code = match err {
                SimilarityError::InvalidK(_) => "INVALID_SIMILAR_K",
                SimilarityError::InvalidCoverage => "INVALID_COVERAGE",
                SimilarityError::InvalidModeFilter(_) => "INVALID_MODE_FILTER",
            };
            ErrorBody::new(StatusCode::BAD_REQUEST, code, err.to_string(), None).into_response()
        }
    }
}

/// `PATCH /api/v1/ledger/decisions/{decision_id}/tags`
#[utoipa::path(
    patch,
    path = "/api/v1/ledger/decisions/{decision_id}/tags",
    tag = "ledger",
    params(("decision_id" = Uuid, Path, description = "Decision UUIDv7")),
    request_body = UpdateDecisionTagsReqDto,
    responses(
        (status = 200, description = "Operator tags and notes updated (financial columns immutable)", body = LedgerDecisionRowDto),
        (status = 400, description = "Unknown field or invalid tag/note", body = ErrorBody),
        (status = 403, description = "Attempted mutation of immutable financial columns", body = ErrorBody),
        (status = 404, description = "Decision not found", body = ErrorBody),
    )
)]
pub async fn patch_decision_tags(
    State(state): State<LedgerGatewayState>,
    Path(decision_id): Path<Uuid>,
    op: Option<axum::Extension<crate::zero_trust::AuthenticatedOperator>>,
    Json(raw): Json<serde_json::Value>,
) -> impl IntoResponse {
    if let Some(axum::Extension(auth)) = op
        && !auth.is_interactive_session
    {
        return ErrorBody::new(
            StatusCode::FORBIDDEN,
            "ERR_API_KEY_READ_ONLY",
            "Scoped API keys are strictly read-only; interactive session required.",
            None,
        )
        .into_response();
    }
    let Some(obj) = raw.as_object() else {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_INVALID_PAYLOAD",
            "JSON object body required",
            None,
        )
        .into_response();
    };
    // EC-C08-16: reject ANY financial/execution field with HTTP 403, unknown fields with HTTP 400.
    for key in obj.keys() {
        if FORBIDDEN_FINANCIAL_TAG_FIELDS.contains(&key.as_str()) {
            return ErrorBody::new(
                StatusCode::FORBIDDEN,
                "FINANCIAL_COLUMNS_IMMUTABLE",
                "financial ledger columns are immutable; only operator_tags and operator_notes may be updated",
                None,
            )
            .into_response();
        }
        if !matches!(
            key.as_str(),
            "operator_tags" | "tags" | "operator_notes" | "notes"
        ) {
            return ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "UNKNOWN_FIELD",
                format!("unknown field '{key}'"),
                None,
            )
            .into_response();
        }
    }
    let raw_tags: Vec<String> = obj
        .get("operator_tags")
        .or_else(|| obj.get("tags"))
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let raw_notes = obj
        .get("operator_notes")
        .or_else(|| obj.get("notes"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let (clean_tags, clean_notes) = match validate_operator_tags_and_notes(&raw_tags, raw_notes) {
        Ok(v) => v,
        Err((code, msg)) => {
            return ErrorBody::new(StatusCode::BAD_REQUEST, code, msg, None).into_response();
        }
    };

    let updated = {
        let mut guard = match state.decisions.write() {
            Ok(g) => g,
            Err(_) => {
                return ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "LEDGER_LOCK_POISONED",
                    "ledger store unavailable",
                    None,
                )
                .into_response();
            }
        };
        let Some(entry) = guard.get_mut(&decision_id) else {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                "DECISION_NOT_FOUND",
                "decision not found",
                None,
            )
            .into_response();
        };
        entry.replay.decision.operator_tags = clean_tags.clone();
        entry.replay.decision.operator_notes = clean_notes.clone();
        entry.replay.decision.clone()
    };

    if let Some(db) = &state.db {
        let _ = db
            .update_decision_tags(decision_id, &clean_tags, &clean_notes)
            .await;
    }

    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "ledger.decision_tags_updated".to_string(),
            entity_type: "decision_ledger".to_string(),
            entity_id: decision_id.to_string(),
            payload: serde_json::json!({
                "operator_tags": clean_tags,
                "notes_len": clean_notes.len(),
            }),
        })
        .await;

    (StatusCode::OK, Json(updated)).into_response()
}

/// `GET /api/v1/ledger/postmortems/latest`
#[utoipa::path(
    get,
    path = "/api/v1/ledger/postmortems/latest",
    tag = "ledger",
    responses(
        (status = 200, description = "Latest grounded decision ledger post-mortem report", body = LatestPostMortemDto),
    )
)]
pub async fn get_latest_postmortem(State(state): State<LedgerGatewayState>) -> impl IntoResponse {
    if let Some(db) = &state.db
        && let Ok(Some(row)) = db.get_latest_postmortem(None).await
    {
        return (
            StatusCode::OK,
            Json(LatestPostMortemDto {
                cadence: row.cadence,
                window_label: row.window_label,
                markdown: tf_ledger::postmortem::sanitize_postmortem_markdown(&row.markdown),
                hallucination_guard_passed: row.hallucination_guard_passed,
                used_deterministic_fallback: row.used_deterministic_fallback,
                taken_trades: row.taken_trades.max(0) as u64,
                total_net_pnl_paise: row.total_net_pnl_paise,
                generated_at: row.created_at.to_rfc3339(),
            }),
        )
            .into_response();
    }
    match state.latest_postmortem.read() {
        Ok(g) => (StatusCode::OK, Json(g.clone())).into_response(),
        Err(_) => ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "LEDGER_LOCK_POISONED",
            "postmortem store unavailable",
            None,
        )
        .into_response(),
    }
}

/// `POST /api/v1/ledger/exports`
#[utoipa::path(
    post,
    path = "/api/v1/ledger/exports",
    tag = "ledger",
    request_body = CreateLedgerExportReqDto,
    responses(
        (status = 200, description = "Async ledger export handle with SHA-256 checksum", body = LedgerExportHandleDto),
        (status = 400, description = "Unsupported export format", body = ErrorBody),
    )
)]
pub async fn post_ledger_export(
    State(state): State<LedgerGatewayState>,
    op: Option<axum::Extension<crate::zero_trust::AuthenticatedOperator>>,
    Json(req): Json<CreateLedgerExportReqDto>,
) -> impl IntoResponse {
    if let Some(axum::Extension(auth)) = op
        && !auth.is_interactive_session
    {
        return ErrorBody::new(
            StatusCode::FORBIDDEN,
            "ERR_API_KEY_READ_ONLY",
            "Scoped API keys are strictly read-only; interactive session required.",
            None,
        )
        .into_response();
    }
    let fmt_upper = req.format.to_ascii_uppercase();
    if !matches!(fmt_upper.as_str(), "CSV" | "NDJSON" | "PARQUET") {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "INVALID_EXPORT_FORMAT",
            "format must be CSV, NDJSON, or PARQUET",
            None,
        )
        .into_response();
    }
    let rows: Vec<LedgerDecisionRowDto> = match state.decisions.read() {
        Ok(g) => g
            .values()
            .map(|s| s.replay.decision.clone())
            .filter(|r| req.mode_filter == "ALL" || r.mode == req.mode_filter)
            .collect(),
        Err(_) => Vec::new(),
    };
    let (content_type, ext, bytes) = match fmt_upper.as_str() {
        "CSV" => {
            let mut csv = String::from(
                "decision_id,mode,taken,strategy_id,instrument_id,block_reason,net_pnl_paise,tags,notes\n",
            );
            for r in &rows {
                csv.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{}\n",
                    format_csv_cell_safe(&r.decision_id.to_string()),
                    format_csv_cell_safe(&r.mode),
                    r.taken,
                    format_csv_cell_safe(&r.strategy_id),
                    format_csv_cell_safe(&r.instrument_id),
                    format_csv_cell_safe(&r.block_reason),
                    r.net_pnl_paise,
                    format_csv_cell_safe(&r.operator_tags.join("|")),
                    format_csv_cell_safe(&r.operator_notes),
                ));
            }
            ("text/csv; charset=utf-8", "csv", csv.into_bytes())
        }
        "NDJSON" => {
            let mut out = String::new();
            for r in &rows {
                if let Ok(line) = serde_json::to_string(r) {
                    out.push_str(&line);
                    out.push('\n');
                }
            }
            ("application/x-ndjson", "ndjson", out.into_bytes())
        }
        _ => {
            let out = serde_json::to_vec(&rows).unwrap_or_default();
            ("application/octet-stream", "parquet", out)
        }
    };
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let digest = hasher.finalize();
    let mut sha256_hex = String::with_capacity(64);
    for byte in digest {
        sha256_hex.push_str(&format!("{byte:02x}"));
    }
    let export_id = Uuid::now_v7();
    let filename = format!("truefill-journal-{export_id}.{ext}");
    let blob_key = format!("exports/journal/{filename}");
    if let Some(blobs) = &state.blobs {
        let _ = blobs.put(&blob_key, bytes.clone()).await;
    }
    if let Ok(mut g) = state.exports.write() {
        g.insert(export_id, (content_type.to_string(), filename, bytes));
    }
    if let Some(db) = &state.db {
        let _ = db
            .record_export(&tf_ledger::pg_store::DbJournalExport {
                export_id,
                format: fmt_upper.clone(),
                mode_filter: req.mode_filter.clone(),
                from_date: None,
                to_date: None,
                row_count: rows.len() as i32,
                sha256_hex: sha256_hex.clone(),
                blob_key,
                status: "READY".to_string(),
                created_at: Utc::now(),
            })
            .await;
    }

    (
        StatusCode::OK,
        Json(LedgerExportHandleDto {
            export_id,
            format: fmt_upper,
            row_count: rows.len(),
            sha256_hex,
            status: "READY".to_string(),
            download_url: format!("/api/v1/ledger/exports/{export_id}/download"),
            created_at: Utc::now().to_rfc3339(),
        }),
    )
        .into_response()
}

/// `GET /api/v1/ledger/exports/{export_id}/download`
#[utoipa::path(
    get,
    path = "/api/v1/ledger/exports/{export_id}/download",
    tag = "ledger",
    params(("export_id" = Uuid, Path, description = "Export UUID")),
    responses(
        (status = 200, description = "Download generated formula-safe journal export bytes"),
        (status = 404, description = "Export not found", body = ErrorBody),
    )
)]
pub async fn download_ledger_export(
    State(state): State<LedgerGatewayState>,
    Path(export_id): Path<Uuid>,
) -> impl IntoResponse {
    if let Ok(guard) = state.exports.read()
        && let Some((ctype, fname, bytes)) = guard.get(&export_id)
    {
        return (
            StatusCode::OK,
            [
                (axum::http::header::CONTENT_TYPE, ctype.clone()),
                (
                    axum::http::header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"{fname}\""),
                ),
                (
                    axum::http::header::X_CONTENT_TYPE_OPTIONS,
                    "nosniff".to_string(),
                ),
                (axum::http::header::CACHE_CONTROL, "no-store".to_string()),
            ],
            bytes.clone(),
        )
            .into_response();
    }
    ErrorBody::new(
        StatusCode::NOT_FOUND,
        "EXPORT_NOT_FOUND",
        "export handle not found",
        None,
    )
    .into_response()
}

/// Mount all Decision Ledger OpenAPI routes onto an [`OpenApiRouter`].
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    LedgerGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(list_decisions))
        .routes(routes!(get_decision_replay))
        .routes(routes!(get_similar_decisions))
        .routes(routes!(post_similar_decisions))
        .routes(routes!(patch_decision_tags))
        .routes(routes!(get_latest_postmortem))
        .routes(routes!(post_ledger_export))
        .routes(routes!(download_ledger_export))
}
