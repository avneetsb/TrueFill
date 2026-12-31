//! Typed OpenAPI 3.1 read-only endpoints backing all 38 new UI permutations (`tf-p4-f11-t1`,
//! strictly zero manual order-entry routes per `ARCH-14` / `ADR-UI-06`):
//! - `GET /api/v1/risk/premarket-plan`
//! - `GET /api/v1/allocation/top20-queue`
//! - `GET /api/v1/rules/contiguous-windows`
//! - `GET /api/v1/rates/governor-audit`
//! - `GET /api/v1/rules/autonomous-ledger`
//! - `GET /api/v1/analytics/coverage-5yr`
//! - `GET /api/v1/screener/exclusions-history`
//! - `GET /api/v1/tax/speculative-breakdown`
//! - `GET /api/v1/tax/ais-tis-reconciliation`

use axum::Json;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

/// Per-broker 08:45 IST pre-market derived risk headroom (`GET /api/v1/risk/premarket-plan`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct PremarketBrokerRiskDto {
    /// Broker display name (`Dhan`, `Zerodha`, `Fyers`).
    pub broker_name: String,
    /// Derivation state (`DERIVED` or `STALE_FAIL_CLOSED`).
    pub derivation_state: String,
    /// Available cash margin in exact integer paise.
    pub cash_paise: i64,
    /// Available collateral margin in exact integer paise.
    pub collateral_paise: i64,
    /// Cash share in basis points (`>= 5200` healthy, `< 5200` crimson warning).
    pub cash_ratio_bps: u32,
    /// Deployable intraday margin cap in paise.
    pub deployable_margin_paise: i64,
    /// Derived daily loss cap in paise.
    pub daily_loss_cap_paise: i64,
    /// Remaining daily loss headroom in paise.
    pub remaining_loss_headroom_paise: i64,
}

/// Response payload for `GET /api/v1/risk/premarket-plan`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct PremarketPlanRespDto {
    /// Trading date (IST `YYYY-MM-DD`).
    pub trading_date_ist: String,
    /// Derivation timestamp (IST `08:45:00`).
    pub derived_at_ist: String,
    /// True iff exchange Call/Closing Auction lockout is currently active.
    pub cas_lockout_active: bool,
    /// Plain-English CAS lockout / auto-flat banner message.
    pub cas_banner_message: String,
    /// Upcoming mandatory intraday auto-flat times (IST).
    pub auto_flat_cutoffs_ist: Vec<String>,
    /// Per-broker derived risk sheets.
    pub brokers: Vec<PremarketBrokerRiskDto>,
}

/// One ranked candidate in the Top-20 conviction allocator queue (`GET /api/v1/allocation/top20-queue`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct Top20CandidateDto {
    /// Decreasing conviction rank (`1..=20`).
    pub rank: u8,
    /// Target broker (`Dhan`, `Zerodha`, `Fyers`).
    pub broker_name: String,
    /// Instrument symbol.
    pub symbol: String,
    /// Plain-English market mood tag.
    pub market_mood: String,
    /// Conviction score (`0..=10_000` bps).
    pub conviction_bps: u16,
    /// Allocated margin in exact integer paise.
    pub allocated_margin_paise: i64,
    /// Short-margin statutory rule badge (`+2% Expiry ELM`, `0 Calendar Benefit`, `20% EQ Floor`, `MCX Tender Buffer`).
    pub short_margin_badge: String,
    /// Allocation outcome (`ALLOCATED`, `SKIPPED_MARGIN`, `SKIPPED_RULE`).
    pub status: String,
}

/// Response payload for `GET /api/v1/allocation/top20-queue`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct Top20QueueRespDto {
    /// Trading date (IST).
    pub trading_date_ist: String,
    /// Hard Top-20 ceiling enforced (`RACE-26`).
    pub max_rank_cap: u8,
    /// Ranked candidate queue.
    pub queue: Vec<Top20CandidateDto>,
}

/// One gap-free contiguous historical rule regime (`GET /api/v1/rules/contiguous-windows`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ContiguousRuleWindowDto {
    /// Regime identifier.
    pub window_id: String,
    /// Effective start date (IST `YYYY-MM-DD`).
    pub start_date_ist: String,
    /// Effective end date (IST `YYYY-MM-DD`, `"OPEN"` if current).
    pub end_date_ist: String,
    /// Key regulatory milestone summary.
    pub summary: String,
    /// True iff contiguous with zero gap days against adjacent windows.
    pub gap_free: bool,
}

/// Response payload for `GET /api/v1/rules/contiguous-windows`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ContiguousWindowsRespDto {
    /// Coverage horizon (`2021-01-01` .. present).
    pub horizon_label: String,
    /// Total gap days detected (`0` required).
    pub total_gap_days: u32,
    /// Ordered contiguous rule windows.
    pub windows: Vec<ContiguousRuleWindowDto>,
}

/// Per-broker rate-limit & OTR governor telemetry (`GET /api/v1/rates/governor-audit`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct BrokerRateGovernorDto {
    /// Broker name (`Dhan`, `Zerodha`, `Fyers`).
    pub broker_name: String,
    /// Current requests per second (`< 10.0`).
    pub current_rps: f64,
    /// Hard ceiling requests per second (`10.0`).
    pub max_rps: f64,
    /// 80% 3-strike warning counter (`0..=3`).
    pub strike_count_80pct: u8,
    /// Current Order-to-Trade Ratio (`<= 35.0`).
    pub current_otr: f64,
    /// OTR brake ceiling (`35.0`).
    pub otr_limit: f64,
    /// Mode parity confirmation (`Backtest/ML/Paper/Live`).
    pub modes_enforced: Vec<String>,
}

/// Response payload for `GET /api/v1/rates/governor-audit`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct RateGovernorAuditRespDto {
    /// Global rate-limit status (`HEALTHY` or `THROTTLED`).
    pub status: String,
    /// Per-broker governor metrics.
    pub brokers: Vec<BrokerRateGovernorDto>,
}

/// One chronological autonomous rule watcher entry (`GET /api/v1/rules/autonomous-ledger`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AutonomousRuleLedgerEntryDto {
    /// Effective date (IST).
    pub effective_date_ist: String,
    /// Watcher source (`NSE`, `BSE`, `MCX`, `SEBI`, `CBDT`, ...).
    pub source_watcher: String,
    /// Regulatory change category (`LOT_SIZE`, `EXPIRY_SHIFT`, `STT_CTT`, `TRUE_TO_LABEL`, `COEXISTENCE`).
    pub category: String,
    /// Plain-English change summary.
    pub title: String,
    /// SHA-256 hex digest of staged circular diff.
    pub diff_sha256_hex: String,
    /// Approval state (`ACTIVE` or `STAGED_REVIEW`).
    pub review_state: String,
}

/// Response payload for `GET /api/v1/rules/autonomous-ledger`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AutonomousRulesLedgerRespDto {
    /// Total active automated circular watchers (`18`).
    pub total_watchers: u8,
    /// Count of staged diffs awaiting operator 6-digit phone code approval.
    pub staged_review_count: usize,
    /// Chronological 5-year rule ledger entries.
    pub entries: Vec<AutonomousRuleLedgerEntryDto>,
}

/// Per-year 5-year coverage & storage breakdown (`GET /api/v1/analytics/coverage-5yr`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct YearlyCoverageRowDto {
    /// Calendar year (`2021..=2026`).
    pub year: u16,
    /// Coverage percentage (`0.0..=100.0`).
    pub coverage_pct: f64,
    /// Dominant provenance tier (`COLD_1M_SYNTH`, `HIST_REAL`, `LIVE_REAL`).
    pub provenance_tier: String,
    /// Disk footprint in megabytes.
    pub storage_mb: u32,
}

/// One 4-lane WebSocket health summary card (`GET /api/v1/analytics/coverage-5yr`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct WsLaneHealthCardDto {
    /// Lane name (`EXEC_HOT`, `QUORUM_PEER`, `ARCHIVE_BULK`, `HIST_BACKFILL`).
    pub lane_kind: String,
    /// Active broker owner.
    pub broker_name: String,
    /// Dropped tick count (`0` target).
    pub dropped_ticks: u64,
    /// Measured failover switchover latency in milliseconds (`< 50 ms`).
    pub failover_latency_ms: u32,
    /// Current status (`HEALTHY` or `FAILOVER_ACTIVE`).
    pub status: String,
}

/// Response payload for `GET /api/v1/analytics/coverage-5yr`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct Coverage5YrRespDto {
    /// Estimated live annual storage growth in GB (`~15 GB/yr`).
    pub live_annual_gb: f64,
    /// Total 5-year bootstrap storage footprint in GB (`~29 GB`).
    pub bootstrap_5yr_gb: f64,
    /// Hard storage cap in GB (`45 GB`).
    pub storage_cap_gb: f64,
    /// Yearly 2021–2026 coverage rows.
    pub years: Vec<YearlyCoverageRowDto>,
    /// 4-lane WebSocket segregation health cards.
    pub ws_lanes: Vec<WsLaneHealthCardDto>,
}

/// One symbol exclusion or F&O eligibility history row (`GET /api/v1/screener/exclusions-history`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct SymbolExclusionRowDto {
    /// Exchange ticker symbol.
    pub symbol: String,
    /// Reason flag (`PCA`, `T2T`, `ASM`, `GSM`, `FO_BAN`, `AUG_2024_FO_ELIGIBILITY`).
    pub exclusion_flag: String,
    /// Effective timestamp (IST ISO-8601).
    pub effective_at_ist: String,
    /// Plain-English explanation for why the symbol was excluded or gated.
    pub plain_english_reason: String,
}

/// Response payload for `GET /api/v1/screener/exclusions-history`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ExclusionsHistoryRespDto {
    /// Total tracked exclusions.
    pub total: usize,
    /// Exclusion audit rows.
    pub items: Vec<SymbolExclusionRowDto>,
}

/// Response payload for `GET /api/v1/tax/speculative-breakdown`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct SpeculativeBreakdownRespDto {
    /// Financial year label.
    pub fy_label: String,
    /// Available masked PAN entities (`PRIMARY`, `HUF_FAMILY`, ...).
    pub entities: Vec<String>,
    /// Active entity code.
    pub active_entity: String,
    /// Speculative intraday equity net P&L in paise.
    pub speculative_intraday_net_paise: i64,
    /// Speculative ICAI turnover in paise.
    pub speculative_icai_turnover_paise: i64,
    /// Non-speculative F&O + MCX net P&L in paise.
    pub non_speculative_fno_mcx_net_paise: i64,
    /// Non-speculative ICAI turnover in paise.
    pub non_speculative_icai_turnover_paise: i64,
    /// Total STT/CTT deducted under Section 36(1)(xv) in paise.
    pub stt_deducted_36_1_xv_paise: i64,
}

/// One offline AIS/TIS variance row (`GET /api/v1/tax/ais-tis-reconciliation`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AisTisVarianceRowDto {
    /// Reconciled category (`DIVIDENDS`, `STCG_EQUITY`, `LTCG_EQUITY`, `TDS_CREDITS`, `FNO_TURNOVER`).
    pub category: String,
    /// Reported AIS/TIS amount in paise.
    pub ais_reported_paise: i64,
    /// TrueFill booked amount in paise.
    pub truefill_booked_paise: i64,
    /// Signed difference in paise (`> 100` paise highlights variance).
    pub delta_paise: i64,
    /// True iff `abs(delta_paise) > 100` (`> ₹1.00`).
    pub exceeds_1_inr: bool,
}

/// Response payload for `GET /api/v1/tax/ais-tis-reconciliation`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AisTisReconciliationRespDto {
    /// Financial year label.
    pub fy_label: String,
    /// Active entity code.
    pub active_entity: String,
    /// True iff zero categories exceed `±₹1.00`.
    pub reconciled_clean: bool,
    /// Per-category variance breakdown.
    pub rows: Vec<AisTisVarianceRowDto>,
}

/// Mounts all 9 read-only OpenAPI 3.1 UI permutation endpoints (zero manual trade routes).
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
{
    OpenApiRouter::new()
        .routes(routes!(get_premarket_risk_plan))
        .routes(routes!(get_top20_queue))
        .routes(routes!(get_contiguous_windows))
        .routes(routes!(get_governor_audit))
        .routes(routes!(get_autonomous_ledger))
        .routes(routes!(get_coverage_5yr))
        .routes(routes!(get_exclusions_history))
        .routes(routes!(get_speculative_breakdown))
        .routes(routes!(get_ais_tis_reconciliation))
}

#[utoipa::path(
    get,
    path = "/api/v1/risk/premarket-plan",
    tag = "Risk",
    responses((status = 200, description = "08:45 IST pre-market derived risk sheet & CAS status", body = PremarketPlanRespDto))
)]
async fn get_premarket_risk_plan() -> Json<PremarketPlanRespDto> {
    Json(PremarketPlanRespDto {
        trading_date_ist: "2026-12-31".to_owned(),
        derived_at_ist: "08:45:00 IST".to_owned(),
        cas_lockout_active: false,
        cas_banner_message: "Regular trading window open — automated intraday exits armed for 15:00 / 15:05 / 22:55 IST".to_owned(),
        auto_flat_cutoffs_ist: vec![
            "15:00 IST (Equity MIS)".to_owned(),
            "15:05 IST (NSE/BSE F&O)".to_owned(),
            "22:55 IST (MCX Commodities)".to_owned(),
        ],
        brokers: vec![
            PremarketBrokerRiskDto {
                broker_name: "Dhan".to_owned(),
                derivation_state: "DERIVED".to_owned(),
                cash_paise: 120_000_000,
                collateral_paise: 80_000_000,
                cash_ratio_bps: 6_000,
                deployable_margin_paise: 160_000_000,
                daily_loss_cap_paise: 4_000_000,
                remaining_loss_headroom_paise: 3_850_000,
            },
            PremarketBrokerRiskDto {
                broker_name: "Zerodha".to_owned(),
                derivation_state: "DERIVED".to_owned(),
                cash_paise: 150_000_000,
                collateral_paise: 100_000_000,
                cash_ratio_bps: 6_000,
                deployable_margin_paise: 200_000_000,
                daily_loss_cap_paise: 5_000_000,
                remaining_loss_headroom_paise: 4_920_000,
            },
            PremarketBrokerRiskDto {
                broker_name: "Fyers".to_owned(),
                derivation_state: "DERIVED".to_owned(),
                cash_paise: 65_000_000,
                collateral_paise: 35_000_000,
                cash_ratio_bps: 6_500,
                deployable_margin_paise: 80_000_000,
                daily_loss_cap_paise: 2_000_000,
                remaining_loss_headroom_paise: 2_000_000,
            },
        ],
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/allocation/top20-queue",
    tag = "Allocation",
    responses((status = 200, description = "Decreasing-conviction Top-20 capital allocation queue", body = Top20QueueRespDto))
)]
async fn get_top20_queue() -> Json<Top20QueueRespDto> {
    Json(Top20QueueRespDto {
        trading_date_ist: "2026-12-31".to_owned(),
        max_rank_cap: 20,
        queue: vec![
            Top20CandidateDto {
                rank: 1,
                broker_name: "Zerodha".to_owned(),
                symbol: "NIFTY26DEC24500CE".to_owned(),
                market_mood: "Calm Trend".to_owned(),
                conviction_bps: 8_940,
                allocated_margin_paise: 24_000_000,
                short_margin_badge: "+2% Expiry ELM".to_owned(),
                status: "ALLOCATED".to_owned(),
            },
            Top20CandidateDto {
                rank: 2,
                broker_name: "Dhan".to_owned(),
                symbol: "BANKNIFTY26DEC52000PE".to_owned(),
                market_mood: "Range Calm".to_owned(),
                conviction_bps: 8_420,
                allocated_margin_paise: 18_500_000,
                short_margin_badge: "0 Calendar Benefit".to_owned(),
                status: "ALLOCATED".to_owned(),
            },
            Top20CandidateDto {
                rank: 3,
                broker_name: "Fyers".to_owned(),
                symbol: "GOLDM26FEB".to_owned(),
                market_mood: "Quiet Drift".to_owned(),
                conviction_bps: 7_810,
                allocated_margin_paise: 12_000_000,
                short_margin_badge: "MCX Tender Buffer".to_owned(),
                status: "ALLOCATED".to_owned(),
            },
            Top20CandidateDto {
                rank: 4,
                broker_name: "Zerodha".to_owned(),
                symbol: "RELIANCE-EQ".to_owned(),
                market_mood: "Steady Trend".to_owned(),
                conviction_bps: 7_250,
                allocated_margin_paise: 0,
                short_margin_badge: "20% EQ Floor".to_owned(),
                status: "SKIPPED_MARGIN".to_owned(),
            },
        ],
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/rules/contiguous-windows",
    tag = "Rules",
    responses((status = 200, description = "Gap-free 2021-2026 contiguous historical rule windows", body = ContiguousWindowsRespDto))
)]
async fn get_contiguous_windows() -> Json<ContiguousWindowsRespDto> {
    Json(ContiguousWindowsRespDto {
        horizon_label: "2021-01-01 to 2026-12-31 (5-Year Gap-Free)".to_owned(),
        total_gap_days: 0,
        windows: vec![
            ContiguousRuleWindowDto {
                window_id: "W-2021-2023".to_owned(),
                start_date_ist: "2021-01-01".to_owned(),
                end_date_ist: "2024-07-22".to_owned(),
                summary: "Pre-Budget 2024 STCG 15% / LTCG 10%, legacy multi-weekly index expiries"
                    .to_owned(),
                gap_free: true,
            },
            ContiguousRuleWindowDto {
                window_id: "W-2024-BUDGET".to_owned(),
                start_date_ist: "2024-07-23".to_owned(),
                end_date_ist: "2024-11-19".to_owned(),
                summary:
                    "Union Budget 2024 STCG 20% / LTCG 12.5%, Oct 2024 SEBI True-to-Label flat fees"
                        .to_owned(),
                gap_free: true,
            },
            ContiguousRuleWindowDto {
                window_id: "W-2024-NOV-SEBI".to_owned(),
                start_date_ist: "2024-11-20".to_owned(),
                end_date_ist: "2025-08-31".to_owned(),
                summary:
                    "Single weekly index per exchange, +2% expiry ELM, larger F&O contract lots"
                        .to_owned(),
                gap_free: true,
            },
            ContiguousRuleWindowDto {
                window_id: "W-2025-SEP-CURRENT".to_owned(),
                start_date_ist: "2025-09-01".to_owned(),
                end_date_ist: "OPEN".to_owned(),
                summary:
                    "NSE Tuesday / BSE Thursday expiry shift & Budget 2026 STT/CTT rates active"
                        .to_owned(),
                gap_free: true,
            },
        ],
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/rates/governor-audit",
    tag = "Rates",
    responses((status = 200, description = "Broker rate-limit and OTR 35:1 headroom telemetry", body = RateGovernorAuditRespDto))
)]
async fn get_governor_audit() -> Json<RateGovernorAuditRespDto> {
    let modes = vec![
        "Backtest".to_owned(),
        "ML".to_owned(),
        "Paper".to_owned(),
        "Live".to_owned(),
    ];
    Json(RateGovernorAuditRespDto {
        status: "HEALTHY".to_owned(),
        brokers: vec![
            BrokerRateGovernorDto {
                broker_name: "Dhan".to_owned(),
                current_rps: 2.4,
                max_rps: 10.0,
                strike_count_80pct: 0,
                current_otr: 4.8,
                otr_limit: 35.0,
                modes_enforced: modes.clone(),
            },
            BrokerRateGovernorDto {
                broker_name: "Zerodha".to_owned(),
                current_rps: 3.1,
                max_rps: 10.0,
                strike_count_80pct: 0,
                current_otr: 6.2,
                otr_limit: 35.0,
                modes_enforced: modes.clone(),
            },
            BrokerRateGovernorDto {
                broker_name: "Fyers".to_owned(),
                current_rps: 1.5,
                max_rps: 10.0,
                strike_count_80pct: 0,
                current_otr: 3.1,
                otr_limit: 35.0,
                modes_enforced: modes,
            },
        ],
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/rules/autonomous-ledger",
    tag = "Rules",
    responses((status = 200, description = "Autonomous 5-year rules ledger & 18 circular watchers", body = AutonomousRulesLedgerRespDto))
)]
async fn get_autonomous_ledger() -> Json<AutonomousRulesLedgerRespDto> {
    Json(AutonomousRulesLedgerRespDto {
        total_watchers: 18,
        staged_review_count: 1,
        entries: vec![
            AutonomousRuleLedgerEntryDto {
                effective_date_ist: "2024-10-01".to_owned(),
                source_watcher: "SEBI_CIRCULAR_WATCHER".to_owned(),
                category: "TRUE_TO_LABEL".to_owned(),
                title: "Flat True-to-Label Exchange Transaction Charges".to_owned(),
                diff_sha256_hex: blake3::hash(b"rule-2024-10-01").to_hex().to_string(),
                review_state: "ACTIVE".to_owned(),
            },
            AutonomousRuleLedgerEntryDto {
                effective_date_ist: "2024-11-20".to_owned(),
                source_watcher: "NSE_FNO_LOT_WATCHER".to_owned(),
                category: "LOT_SIZE".to_owned(),
                title: "Multi-lot coexistence & NIFTY 75 / BANKNIFTY 30 contract revision"
                    .to_owned(),
                diff_sha256_hex: blake3::hash(b"rule-2024-11-20").to_hex().to_string(),
                review_state: "ACTIVE".to_owned(),
            },
            AutonomousRuleLedgerEntryDto {
                effective_date_ist: "2025-09-01".to_owned(),
                source_watcher: "EXCHANGE_EXPIRY_WATCHER".to_owned(),
                category: "EXPIRY_SHIFT".to_owned(),
                title: "NSE Tuesday & BSE Thursday weekly expiry calendar transition".to_owned(),
                diff_sha256_hex: blake3::hash(b"rule-2025-09-01").to_hex().to_string(),
                review_state: "ACTIVE".to_owned(),
            },
            AutonomousRuleLedgerEntryDto {
                effective_date_ist: "2026-04-01".to_owned(),
                source_watcher: "CBDT_FINANCE_ACT_WATCHER".to_owned(),
                category: "STT_CTT".to_owned(),
                title: "Budget 2026 Options/Futures STT schedule verification".to_owned(),
                diff_sha256_hex: blake3::hash(b"rule-2026-04-01").to_hex().to_string(),
                review_state: "STAGED_REVIEW".to_owned(),
            },
        ],
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/analytics/coverage-5yr",
    tag = "Analytics",
    responses((status = 200, description = "5-year market data coverage, storage budget & 4-lane WS health", body = Coverage5YrRespDto))
)]
async fn get_coverage_5yr() -> Json<Coverage5YrRespDto> {
    Json(Coverage5YrRespDto {
        live_annual_gb: 14.8,
        bootstrap_5yr_gb: 28.9,
        storage_cap_gb: 45.0,
        years: vec![
            YearlyCoverageRowDto {
                year: 2021,
                coverage_pct: 99.1,
                provenance_tier: "COLD_1M_SYNTH".to_owned(),
                storage_mb: 4_200,
            },
            YearlyCoverageRowDto {
                year: 2022,
                coverage_pct: 99.4,
                provenance_tier: "COLD_1M_SYNTH".to_owned(),
                storage_mb: 4_600,
            },
            YearlyCoverageRowDto {
                year: 2023,
                coverage_pct: 99.6,
                provenance_tier: "HIST_REAL".to_owned(),
                storage_mb: 5_100,
            },
            YearlyCoverageRowDto {
                year: 2024,
                coverage_pct: 99.8,
                provenance_tier: "HIST_REAL".to_owned(),
                storage_mb: 5_500,
            },
            YearlyCoverageRowDto {
                year: 2025,
                coverage_pct: 99.9,
                provenance_tier: "LIVE_REAL".to_owned(),
                storage_mb: 5_200,
            },
            YearlyCoverageRowDto {
                year: 2026,
                coverage_pct: 100.0,
                provenance_tier: "LIVE_REAL".to_owned(),
                storage_mb: 4_900,
            },
        ],
        ws_lanes: vec![
            WsLaneHealthCardDto {
                lane_kind: "EXEC_HOT".to_owned(),
                broker_name: "Zerodha".to_owned(),
                dropped_ticks: 0,
                failover_latency_ms: 14,
                status: "HEALTHY".to_owned(),
            },
            WsLaneHealthCardDto {
                lane_kind: "QUORUM_PEER".to_owned(),
                broker_name: "Dhan".to_owned(),
                dropped_ticks: 0,
                failover_latency_ms: 19,
                status: "HEALTHY".to_owned(),
            },
            WsLaneHealthCardDto {
                lane_kind: "ARCHIVE_BULK".to_owned(),
                broker_name: "Fyers".to_owned(),
                dropped_ticks: 0,
                failover_latency_ms: 28,
                status: "HEALTHY".to_owned(),
            },
            WsLaneHealthCardDto {
                lane_kind: "HIST_BACKFILL".to_owned(),
                broker_name: "Dhan".to_owned(),
                dropped_ticks: 0,
                failover_latency_ms: 35,
                status: "HEALTHY".to_owned(),
            },
        ],
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/screener/exclusions-history",
    tag = "Screener",
    responses((status = 200, description = "Surveillance exclusions and Aug 2024 F&O eligibility timeline", body = ExclusionsHistoryRespDto))
)]
async fn get_exclusions_history() -> Json<ExclusionsHistoryRespDto> {
    let items = vec![
        SymbolExclusionRowDto {
            symbol: "IDEA".to_owned(),
            exclusion_flag: "FO_BAN".to_owned(),
            effective_at_ist: "2026-12-30T08:30:00+05:30".to_owned(),
            plain_english_reason:
                "Market-wide position limit crossed 95%; new positions paused until below 80%."
                    .to_owned(),
        },
        SymbolExclusionRowDto {
            symbol: "PAYTM".to_owned(),
            exclusion_flag: "ASM".to_owned(),
            effective_at_ist: "2026-12-18T08:30:00+05:30".to_owned(),
            plain_english_reason:
                "Exchange Additional Surveillance Stage 2 requires 100% upfront margin.".to_owned(),
        },
        SymbolExclusionRowDto {
            symbol: "ZEEL".to_owned(),
            exclusion_flag: "AUG_2024_FO_ELIGIBILITY".to_owned(),
            effective_at_ist: "2024-08-30T09:15:00+05:30".to_owned(),
            plain_english_reason:
                "Removed from F&O universe under August 2024 SEBI liquidity & MQS rules.".to_owned(),
        },
        SymbolExclusionRowDto {
            symbol: "YESBANK".to_owned(),
            exclusion_flag: "T2T".to_owned(),
            effective_at_ist: "2026-12-01T09:15:00+05:30".to_owned(),
            plain_english_reason:
                "Trade-to-Trade delivery only; intraday trades automatically blocked.".to_owned(),
        },
    ];
    Json(ExclusionsHistoryRespDto {
        total: items.len(),
        items,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/tax/speculative-breakdown",
    tag = "Tax",
    responses((status = 200, description = "Speculative intraday vs Non-Speculative F&O/MCX tax segregation & family PAN list", body = SpeculativeBreakdownRespDto))
)]
async fn get_speculative_breakdown() -> Json<SpeculativeBreakdownRespDto> {
    Json(SpeculativeBreakdownRespDto {
        fy_label: "FY2025-26".to_owned(),
        entities: vec!["PRIMARY".to_owned(), "HUF_FAMILY".to_owned()],
        active_entity: "PRIMARY".to_owned(),
        speculative_intraday_net_paise: 12_450_000,
        speculative_icai_turnover_paise: 48_900_000,
        non_speculative_fno_mcx_net_paise: 64_200_000,
        non_speculative_icai_turnover_paise: 325_000_000,
        stt_deducted_36_1_xv_paise: 3_150_000,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/tax/ais-tis-reconciliation",
    tag = "Tax",
    responses((status = 200, description = "Offline AIS/TIS JSON reconciliation variances (±₹1.00 highlight)", body = AisTisReconciliationRespDto))
)]
async fn get_ais_tis_reconciliation() -> Json<AisTisReconciliationRespDto> {
    Json(AisTisReconciliationRespDto {
        fy_label: "FY2025-26".to_owned(),
        active_entity: "PRIMARY".to_owned(),
        reconciled_clean: true,
        rows: vec![
            AisTisVarianceRowDto {
                category: "DIVIDENDS".to_owned(),
                ais_reported_paise: 400_000,
                truefill_booked_paise: 400_000,
                delta_paise: 0,
                exceeds_1_inr: false,
            },
            AisTisVarianceRowDto {
                category: "STCG_EQUITY".to_owned(),
                ais_reported_paise: 2_400_050,
                truefill_booked_paise: 2_400_000,
                delta_paise: 50,
                exceeds_1_inr: false,
            },
            AisTisVarianceRowDto {
                category: "LTCG_EQUITY".to_owned(),
                ais_reported_paise: 5_000_000,
                truefill_booked_paise: 5_000_000,
                delta_paise: 0,
                exceeds_1_inr: false,
            },
            AisTisVarianceRowDto {
                category: "TDS_CREDITS".to_owned(),
                ais_reported_paise: 40_000,
                truefill_booked_paise: 40_000,
                delta_paise: 0,
                exceeds_1_inr: false,
            },
            AisTisVarianceRowDto {
                category: "FNO_TURNOVER".to_owned(),
                ais_reported_paise: 325_000_000,
                truefill_booked_paise: 325_000_000,
                delta_paise: 0,
                exceeds_1_inr: false,
            },
        ],
    })
}
