//! Indian ITR Tax Engine OpenAPI 3.1 routes (`C21`, `m0019` + `m0040`, Paper `11.1–11.9`):
//! - `GET  /api/v1/tax/entities`
//! - `POST /api/v1/tax/entities`
//! - `PATCH /api/v1/tax/entities/{entity_code}`
//! - `GET  /api/v1/tax/fy/{fy_label}/summary`
//! - `POST /api/v1/tax/fy/{fy_label}/import-csv` (`50 MiB` S4 body-limit override; `text/csv` or `multipart/form-data`, `?preview=true`, `?opening_lots=true`)
//! - `POST /api/v1/tax/fy/{fy_label}/reconcile-diff`
//! - `GET  /api/v1/tax/fy/{fy_label}/diffs`
//! - `POST /api/v1/tax/fy/{fy_label}/diffs/{diff_id}/resolve`
//! - `GET  /api/v1/tax/fy/{fy_label}/tlh-radar`
//! - `GET  /api/v1/tax/fy/{fy_label}/expenses`
//! - `POST /api/v1/tax/fy/{fy_label}/expenses`
//! - `POST /api/v1/tax/fy/{fy_label}/challans`
//! - `POST /api/v1/tax/fy/{fy_label}/carry-forward-losses`
//! - `POST /api/v1/tax/fy/{fy_label}/ais-tis-reconcile` (`50 MiB` S4 body-limit override)
//! - `PATCH /api/v1/tax/fy/{fy_label}/settings`
//! - `POST /api/v1/tax/fy/{fy_label}/lock` (TOTP-gated; `409 ERR_TAX_UNRESOLVED_DIFFS` if blocking diffs remain)
//! - `POST /api/v1/tax/fy/{fy_label}/amend` (TOTP-gated; supersedes locked snapshot and unlocks next revision)
//! - `GET  /api/v1/tax/fy/{fy_label}/export-pack` (signed 8-file CA ZIP pack or single `?file=` member)
//!
//! Strictly float-free (`ARCH-09`), zero raw PAN persistence/egress, and fail-closed on
//! ambiguous lock state or invalid FY labels.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

use app_audit::{AuditStore, NewAuditEntry};
use app_cache::CacheStore;
use app_config::AppConfig;
use app_events::EventPublisher;
use app_http::{ERR_TOTP_REQUIRED_OR_INVALID, ERR_VALIDATION_FAILED, ErrorBody};
use app_pools::DbPool;
use axum::{
    Json,
    body::Bytes,
    extract::{DefaultBodyLimit, FromRef, Path, Query, State, rejection::BytesRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::{NaiveDate, Utc};
use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tf_rules::RulesSnapshotHandle;
use tf_tax::advance_tax::{
    AdvanceTaxInput, QuarterAdvanceTaxStatus, TlhOpportunity, estimate_advance_tax_and_interest,
    estimate_indian_slab_tax_paise, scan_tlh_radar,
};
use tf_tax::ais_tis_recon::{
    AisTisReconReport, TrueFillBookTotals, parse_and_reconcile_ais_tis_json,
};
use tf_tax::business::{
    BusinessBrokerBreakdown, BusinessExpense, BusinessTradeRow, Sec44abAlertLevel,
    compute_business_income, pair_business_fills_to_rows,
};
use tf_tax::entity_partition::{DEFAULT_ENTITY_CODE, EntityType, is_valid_indian_pan, mask_pan};
use tf_tax::export::{
    CaExportPackInput, CaPackExtendedMeta, ERR_TAX_UNRESOLVED_DIFFS, build_signed_ca_zip_pack_ext,
    count_blocking_unresolved_diffs, validate_fy_lock_preconditions,
};
use tf_tax::fifo::{FifoEngine, LiveFillOnly, MatchedDisposal};
use tf_tax::grandfather_112a::{CapitalGainsCalculator, TaxRuleWindow, compute_fy_capital_gains};
use tf_tax::math::{TaxRegime, validate_fy_label};
use tf_tax::pg_store::{
    DEFAULT_PRIMARY_ENTITY_UUID, DbAdvanceChallan, DbBusinessExpense, DbTaxEntity, DbTaxFySettings,
    DbTaxFySnapshot, DbTaxReconDiff, TaxPgRepository,
};
use tf_tax::reconcile::{
    BrokerCsvFormat, CsvImportError, MAX_CSV_IMPORT_BYTES, ReconDiffKind, TaxReconDiff,
    import_broker_csv, preview_broker_csv,
};
use tf_tax::setoff::{
    CurrentYearHeadIncomes, LossCarryForwardBucket, LossHead, compute_loss_setoff,
};
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// RFC 7807 error code returned when CSV/AIS-TIS upload exceeds `50 MiB` (`HTTP 413`).
pub const ERR_PAYLOAD_TOO_LARGE: &str = "ERR_PAYLOAD_TOO_LARGE";
/// RFC 7807 error code returned when mutating a locked FY without TOTP amendment (`HTTP 409`).
pub const ERR_TAX_FY_LOCKED: &str = "ERR_TAX_FY_LOCKED";
/// RFC 7807 error code returned when a tax entity or resource is not found (`HTTP 404`).
pub const ERR_TAX_NOT_FOUND: &str = "ERR_TAX_NOT_FOUND";
/// NATS subject emitted whenever a tax FY ledger is mutated, locked, or amended.
pub const NATS_TOPIC_TAX_FY_RECOMPUTED: &str = "tf.tax.fy_recomputed";

const TAX_TOTP_FAILS_KEY: &str = "tf:tax:totp_fails";
const TAX_TOTP_USED_PREFIX: &str = "tf:tax:totp_used:";
const TAX_SUMMARY_CACHE_PREFIX: &str = "tf:tax:fy_summary:";
const TAX_TOTP_LOCKOUT_THRESHOLD: u32 = 5;
const TAX_TOTP_LOCKOUT_SECS: u64 = 900;
const TAX_SUMMARY_CACHE_TTL_SECS: u64 = 30;

// ---------------------------------------------------------------------------
// DTOs (all monetary fields are exact integer paise; zero floats per ARCH-09)
// ---------------------------------------------------------------------------

/// Query params for `GET /api/v1/tax/fy/{fy_label}/summary` and related read routes.
#[derive(Clone, Debug, Default, Deserialize, IntoParams)]
pub struct TaxEntityQuery {
    /// Optional entity code partition (`PRIMARY`, `HUF_FAMILY`, ...). Defaults to `PRIMARY`.
    pub entity: Option<String>,
}

/// Query params for `POST /api/v1/tax/fy/{fy_label}/import-csv`.
#[derive(Clone, Debug, Default, Deserialize, IntoParams)]
pub struct ImportCsvQuery {
    /// Broker tradebook format (`DHAN`, `ZERODHA`, `FYERS`, or `NORMALIZED`).
    pub format: Option<String>,
    /// Optional entity code partition (`PRIMARY`, `HUF_FAMILY`, ...).
    pub entity: Option<String>,
    /// When `true`, returns a dry-run preview without mutating ledger state or PostgreSQL.
    pub preview: Option<bool>,
    /// When `true`, marks imported rows as historical opening delivery lots.
    pub opening_lots: Option<bool>,
}

/// Query params for `GET /api/v1/tax/fy/{fy_label}/diffs`.
#[derive(Clone, Debug, Default, Deserialize, IntoParams)]
pub struct TaxDiffsQuery {
    /// Optional entity code partition (`PRIMARY`, ...).
    pub entity: Option<String>,
    /// Optional status filter (`OPEN`, `RESOLVED`, or `ALL`).
    pub status: Option<String>,
}

/// Query params for `GET /api/v1/tax/fy/{fy_label}/export-pack`.
#[derive(Clone, Debug, Default, Deserialize, IntoParams)]
pub struct ExportPackQuery {
    /// Optional entity code partition (`PRIMARY`, ...).
    pub entity: Option<String>,
    /// Optional archive member filename to download individually (e.g. `manifest.json`).
    pub file: Option<String>,
}

/// Public masked PAN entity DTO (zero raw PANs ever exposed).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TaxEntityDto {
    /// Entity UUID.
    pub pan_entity_id: Uuid,
    /// Partition code (`PRIMARY`, `HUF_FAMILY`, ...).
    pub entity_code: String,
    /// Friendly display label.
    pub display_label: String,
    /// Masked PAN (`ABCDE****F`).
    pub masked_pan: String,
    /// OpenBao KVv2 secret reference path.
    pub openbao_secret_ref: String,
    /// Entity type (`INDIVIDUAL` or `HUF`).
    pub entity_type: String,
    /// Default income tax regime (`NEW_115BAC` or `OLD`).
    pub default_tax_regime: String,
    /// Whether operator opted out of Sec 44AD in prior 5 FYs.
    pub opted_out_44ad_prior_5y: bool,
    /// Taxpayer surcharge slab in bps (`0..=3700`).
    pub taxpayer_surcharge_slab_bps: u16,
    /// Whether CA profile confirmation timestamp is set.
    pub ca_profile_confirmed: bool,
}

/// Response for `GET /api/v1/tax/entities`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ListTaxEntitiesRespDto {
    /// Total registered entities.
    pub total: usize,
    /// Masked entity records.
    pub entities: Vec<TaxEntityDto>,
}

/// Request for `POST /api/v1/tax/entities`. Raw PAN is hashed+masked immediately and never stored.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct CreateTaxEntityReqDto {
    /// Partition code (`HUF_FAMILY`, `SPOUSE`, ...).
    pub entity_code: String,
    /// Friendly display label.
    pub display_label: String,
    /// Either a valid 10-char PAN (immediately hashed/masked, never persisted) or omit if supplying `masked_pan` + `pan_sha256_hex`.
    pub raw_pan: Option<String>,
    /// Pre-masked PAN (`ABCDE****F`) if caller does not send raw PAN.
    pub masked_pan: Option<String>,
    /// Optional 64-char SHA-256 hex digest when `raw_pan` is omitted.
    pub pan_sha256_hex: Option<String>,
    /// OpenBao secret reference path.
    pub openbao_secret_ref: String,
    /// Entity type (`INDIVIDUAL` or `HUF`).
    pub entity_type: String,
    /// Default tax regime (`NEW_115BAC` or `OLD`).
    pub default_tax_regime: String,
    /// Optional prior-5y 44AD opt-out flag.
    pub opted_out_44ad_prior_5y: Option<bool>,
    /// Optional surcharge slab in bps (`0..=3700`).
    pub taxpayer_surcharge_slab_bps: Option<u16>,
}

/// Request for `PATCH /api/v1/tax/entities/{entity_code}`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct UpdateTaxEntityReqDto {
    /// Optional updated display label.
    pub display_label: Option<String>,
    /// Optional updated default tax regime (`NEW_115BAC` or `OLD`).
    pub default_tax_regime: Option<String>,
    /// Optional updated 44AD opt-out flag.
    pub opted_out_44ad_prior_5y: Option<bool>,
    /// Optional updated surcharge slab in bps (`0..=3700`).
    pub taxpayer_surcharge_slab_bps: Option<u16>,
    /// When `true`, records CA confirmation timestamp.
    pub confirm_ca_profile: Option<bool>,
}

/// Preview row returned when `import-csv?preview=true`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct CsvPreviewRowDto {
    /// Format detected/applied.
    pub detected_format: String,
    /// Number of parsed valid rows.
    pub total_rows: usize,
    /// Rows that would be inserted (unique).
    pub would_insert: usize,
    /// Duplicate rows detected.
    pub duplicate_rows: usize,
    /// Estimated total brokerage (paise).
    pub brokerage_paise: i64,
    /// Estimated total STT/CTT (paise).
    pub stt_paise: i64,
    /// Invalid/malformed rows encountered.
    pub invalid_rows: usize,
    /// First row parse error if any.
    pub first_error: Option<String>,
}

/// Response returned by `POST /api/v1/tax/fy/{fy_label}/import-csv`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ImportCsvRespDto {
    /// Financial year label (`"FY2024-25"`).
    pub fy_label: String,
    /// Newly inserted unique fills.
    pub inserted: usize,
    /// Duplicate rows skipped by `dedup_sha256`.
    pub skipped_duplicates: usize,
    /// Newly detected discrepancies (`abs(delta_paise) > 100`).
    pub new_diffs: usize,
    /// Present when `?preview=true` was requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview: Option<CsvPreviewRowDto>,
}

/// Request payload for `POST /api/v1/tax/fy/{fy_label}/reconcile-diff`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct ReconcileDiffReqDto {
    /// Optional entity code partition.
    pub entity: Option<String>,
}

/// Response payload for `POST /api/v1/tax/fy/{fy_label}/reconcile-diff`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ReconcileDiffRespDto {
    /// Target FY label.
    pub fy_label: String,
    /// Total diffs evaluated.
    pub total_diffs: usize,
    /// Blocking unresolved diffs remaining.
    pub blocking_unresolved_diffs: usize,
    /// Non-blocking info/resolved diffs count.
    pub resolved_diffs: usize,
}

/// One reconciliation diff item (`GET /api/v1/tax/fy/{fy_label}/diffs`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TaxReconDiffDto {
    /// Diff UUID.
    pub diff_id: Uuid,
    /// Broker ID (`1` Dhan, `2` Zerodha, `3` Fyers).
    pub broker_id: i16,
    /// Diff kind (`AMOUNT_MISMATCH`, `MISSING_OPENING_LOT`, `MISSING_IN_BROKER`, etc.).
    pub diff_kind: String,
    /// Signed discrepancy in paise.
    pub delta_paise: i64,
    /// Structured JSON metadata (zero raw PAN).
    pub details_json: serde_json::Value,
    /// True once resolved by operator.
    pub resolved: bool,
    /// Resolution action (`ACCEPT_BROKER`, `KEEP_TRUEFILL`, etc.).
    pub resolution_action: Option<String>,
    /// Operator audit note.
    pub resolved_by_note: Option<String>,
}

/// Response payload for `GET /api/v1/tax/fy/{fy_label}/diffs`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ListTaxDiffsRespDto {
    /// Target FY label.
    pub fy_label: String,
    /// Blocking unresolved diff count.
    pub blocking_unresolved_diffs: usize,
    /// Returned diff records.
    pub diffs: Vec<TaxReconDiffDto>,
}

/// Request payload for `POST /api/v1/tax/fy/{fy_label}/diffs/{diff_id}/resolve`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ResolveDiffReqDto {
    /// Resolution action (`ACCEPT_BROKER`, `KEEP_TRUEFILL`, `MARK_REVIEWED`, `REIMPORTED`, `OPENING_LOT_ADDED`).
    pub action: String,
    /// Mandatory plain-English audit note.
    pub note: String,
    /// Optional entity code partition.
    pub entity: Option<String>,
}

/// Response payload for `POST /api/v1/tax/fy/{fy_label}/diffs/{diff_id}/resolve`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ResolveDiffRespDto {
    /// Resolved diff UUID.
    pub diff_id: Uuid,
    /// Target FY label.
    pub fy_label: String,
    /// Resolution action recorded.
    pub resolution_action: String,
    /// Remaining blocking unresolved diffs after resolution.
    pub blocking_unresolved_diffs: usize,
}

/// Request payload for `POST /api/v1/tax/fy/{fy_label}/expenses`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AddTaxExpenseReqDto {
    /// Category (`DATA_FEED`, `VPS_INTERNET`, `HARDWARE_DEPR`, `ADVISORY_CA`, `SOFTWARE`, `OTHER`).
    pub category: String,
    /// Amount in exact integer paise (`> 0`).
    pub amount_paise: i64,
    /// Date incurred (`YYYY-MM-DD`).
    pub incurred_date_ist: String,
    /// Receipt SHA-256 hex digest.
    pub receipt_sha256: String,
    /// Audit notes.
    pub notes: String,
    /// Optional vendor name.
    pub vendor_name: Option<String>,
    /// Optional invoice reference string.
    pub invoice_ref: Option<String>,
    /// Optional status (`POSTED` or `DRAFT`).
    pub status: Option<String>,
    /// Optional entity code partition.
    pub entity: Option<String>,
}

/// Response payload for `POST /api/v1/tax/fy/{fy_label}/expenses`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AddTaxExpenseRespDto {
    /// Assigned expense UUID.
    pub expense_id: Uuid,
    /// Target FY label.
    pub fy_label: String,
    /// Recorded amount in paise.
    pub amount_paise: i64,
}

/// One business expense row (`GET /api/v1/tax/fy/{fy_label}/expenses`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TaxExpenseItemDto {
    /// Expense UUID.
    pub expense_id: Uuid,
    /// Expense category.
    pub category: String,
    /// Amount in paise.
    pub amount_paise: i64,
    /// Date incurred (`YYYY-MM-DD`).
    pub incurred_date_ist: String,
    /// Receipt SHA-256 hex digest.
    pub receipt_sha256: String,
    /// Vendor name.
    pub vendor_name: String,
    /// Invoice reference.
    pub invoice_ref: String,
    /// Status (`POSTED` or `DRAFT`).
    pub status: String,
    /// Audit notes.
    pub notes: String,
}

/// Response payload for `GET /api/v1/tax/fy/{fy_label}/expenses`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ListTaxExpensesRespDto {
    /// Target FY label.
    pub fy_label: String,
    /// Total posted deductible expenses in paise.
    pub total_posted_paise: i64,
    /// Expense rows.
    pub expenses: Vec<TaxExpenseItemDto>,
}

/// Request payload for `POST /api/v1/tax/fy/{fy_label}/challans`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AddChallanReqDto {
    /// Quarter (`1..=4`, or `5` for post-Mar-15 CG proviso payment by Mar 31).
    pub quarter: u8,
    /// Paid amount in exact integer paise (`> 0`).
    pub amount_paise: i64,
    /// Payment date (`YYYY-MM-DD`).
    pub paid_date_ist: String,
    /// Bank BSR code.
    pub bsr_code: String,
    /// Challan 280 serial number.
    pub challan_serial_no: String,
    /// Optional receipt SHA-256 hex digest.
    pub receipt_sha256: Option<String>,
    /// Optional notes.
    pub notes: Option<String>,
    /// Optional entity code partition.
    pub entity: Option<String>,
}

/// Response payload for `POST /api/v1/tax/fy/{fy_label}/challans`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AddChallanRespDto {
    /// Assigned challan UUID.
    pub challan_id: Uuid,
    /// Target FY label.
    pub fy_label: String,
    /// Quarter recorded.
    pub quarter: u8,
    /// Paid amount in paise.
    pub amount_paise: i64,
}

/// Request payload for `POST /api/v1/tax/fy/{fy_label}/carry-forward-losses`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AddCarryForwardLossReqDto {
    /// Source financial year start year (e.g. `2023`).
    pub origin_fy_start_year: i32,
    /// Loss head (`SPECULATIVE`, `NON_SPECULATIVE`, `STCL`, `LTCL`).
    pub head: String,
    /// Remaining unabsorbed loss amount in paise (`> 0`).
    pub remaining_paise: i64,
    /// True iff source FY return was filed within Sec 139(1) due date.
    pub filed_within_sec_139_1: bool,
    /// Optional entity code partition.
    pub entity: Option<String>,
}

/// Response payload for `POST /api/v1/tax/fy/{fy_label}/carry-forward-losses`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AddCarryForwardLossRespDto {
    /// Target FY label.
    pub fy_label: String,
    /// Origin FY start year.
    pub origin_fy_start_year: i32,
    /// Loss head.
    pub head: String,
    /// Recorded remaining paise.
    pub remaining_paise: i64,
    /// Whether eligible for set-off under Sec 139(3).
    pub eligible_for_setoff: bool,
}

/// Request payload for `PATCH /api/v1/tax/fy/{fy_label}/settings`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct UpdateTaxFySettingsReqDto {
    /// Optional entity code partition.
    pub entity: Option<String>,
    /// Legacy pre-2022 ICAI options sale-premium turnover toggle.
    pub icai_legacy_opt_prem: Option<bool>,
    /// Optional FY regime override (`NEW_115BAC` or `OLD`).
    pub tax_regime_override: Option<String>,
    /// Optional other slab income in paise (`>= 0`).
    pub other_slab_income_paise: Option<i64>,
    /// Whether return filed/planned on or before Sec 139(1) due date.
    pub filed_within_sec_139_1: Option<bool>,
    /// Digital transaction percentage in bps (`0..=10000`).
    pub digital_txn_pct_bps: Option<i32>,
    /// Monthly contract-note coverage JSON map.
    pub contract_notes_months_json: Option<serde_json::Value>,
}

/// Response payload for `PATCH /api/v1/tax/fy/{fy_label}/settings`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TaxFySettingsRespDto {
    /// Target FY label.
    pub fy_label: String,
    /// Active entity code.
    pub entity_code: String,
    /// Legacy pre-2022 ICAI toggle.
    pub icai_legacy_opt_prem: bool,
    /// Active regime override (`NEW_115BAC`, `OLD`, or `None`).
    pub tax_regime_override: Option<String>,
    /// Other slab income in paise.
    pub other_slab_income_paise: i64,
    /// Sec 139(1) timely filing toggle.
    pub filed_within_sec_139_1: bool,
    /// Digital transaction percentage in bps.
    pub digital_txn_pct_bps: i32,
    /// Contract note coverage JSON.
    pub contract_notes_months_json: serde_json::Value,
}

/// Request payload for TOTP-gated `POST /api/v1/tax/fy/{fy_label}/lock`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct LockFyReqDto {
    /// Operator audit justification.
    pub reason: String,
    /// Optional ITR-3 acknowledgement number recorded with the lock.
    pub itr_ack_number: Option<String>,
    /// Optional entity code partition.
    pub entity: Option<String>,
}

/// Response payload for `POST /api/v1/tax/fy/{fy_label}/lock`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct LockFyRespDto {
    /// Sealed snapshot UUID.
    pub snapshot_id: Uuid,
    /// Financial year label.
    pub fy_label: String,
    /// Monotonic snapshot version (`>= 1`).
    pub version_num: u32,
    /// Snapshot state (`LOCKED`).
    pub state: String,
    /// Export manifest SHA-256 hex digest.
    pub export_manifest_sha256: String,
    /// Canonical downloadable archive filename.
    pub archive_filename: String,
}

/// Request payload for TOTP-gated `POST /api/v1/tax/fy/{fy_label}/amend`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AmendFyReqDto {
    /// Mandatory audit justification for superseding the locked snapshot.
    pub reason: String,
    /// Optional entity code partition.
    pub entity: Option<String>,
}

/// Response payload for `POST /api/v1/tax/fy/{fy_label}/amend`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AmendFyRespDto {
    /// Superseded snapshot UUID (if one was active).
    pub superseded_snapshot_id: Option<Uuid>,
    /// Target FY label.
    pub fy_label: String,
    /// Previous locked version number.
    pub previous_version: u32,
    /// New editable revision state (`AMENDMENT_DRAFT`).
    pub state: String,
}

/// One informational TLH opportunity row (read-only; zero order buttons).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TlhOpportunityDto {
    /// ISIN.
    pub isin: String,
    /// Open quantity available to harvest.
    pub open_qty: i64,
    /// Holding class if sold today (`STCG` or `LTCG`).
    pub gain_class: String,
    /// Current cost basis in paise.
    pub cost_basis_paise: i64,
    /// Mark-to-market value in paise.
    pub market_value_paise: i64,
    /// Unrealized loss magnitude in paise (`> 0`).
    pub unrealized_loss_paise: i64,
    /// Estimated tax offset in paise.
    pub estimated_tax_offset_paise: i64,
}

/// Response payload for `GET /api/v1/tax/fy/{fy_label}/tlh-radar`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TlhRadarRespDto {
    /// Target FY label.
    pub fy_label: String,
    /// Active entity code.
    pub entity_code: String,
    /// Strictly informational disclaimer.
    pub informational_only: bool,
    /// Detected unrealized loss opportunities.
    pub opportunities: Vec<TlhOpportunityDto>,
}

/// Quarter advance tax status row.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AdvanceTaxQuarterDto {
    /// Quarter (`1..=4`).
    pub quarter: u8,
    /// Cumulative required percentage in bps (`1500`, `4500`, `7500`, `10000`).
    pub required_pct_bps: i64,
    /// Cumulative required amount in paise.
    pub cumulative_required_paise: i64,
    /// Cumulative paid amount in paise.
    pub cumulative_paid_paise: i64,
    /// Shortfall in paise (`0` when met).
    pub shortfall_paise: i64,
    /// Sec 234C interest in paise.
    pub sec_234c_interest_paise: i64,
}

/// Per-broker business turnover breakdown row.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct BrokerBreakdownDto {
    /// Broker ID (`1`, `2`, `3`).
    pub broker_id: i16,
    /// Broker display name.
    pub broker_name: String,
    /// Trade count.
    pub trade_count: usize,
    /// Net P&L in paise.
    pub net_pnl_paise: i64,
    /// ICAI turnover in paise.
    pub icai_turnover_paise: i64,
    /// Total brokerage & statutory charges in paise.
    pub charges_paise: i64,
}

/// Snapshot history row shown in Paper `11.6` manifest history.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TaxSnapshotSummaryDto {
    /// Snapshot UUID.
    pub snapshot_id: Uuid,
    /// Monotonic version number.
    pub version_num: u32,
    /// State (`LOCKED` or `SUPERSEDED_BY_AMENDMENT`).
    pub state: String,
    /// Export manifest SHA-256 hex digest.
    pub export_manifest_sha256: String,
    /// Archive size in bytes.
    pub pack_size_bytes: i64,
    /// Optional ITR-3 acknowledgement number.
    pub itr_ack_number: Option<String>,
    /// Lock timestamp (RFC 3339).
    pub locked_at_utc: String,
}

/// Response payload for `GET /api/v1/tax/fy/{fy_label}/summary`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TaxFySummaryRespDto {
    /// Target FY label.
    pub fy_label: String,
    /// Masked PAN label (zero raw PAN).
    pub pan_masked: String,
    /// Active entity code (`PRIMARY`, ...).
    pub entity_code: String,
    /// Net STCG pre-Budget (`<= 2024-07-22`, paise).
    pub stcg_pre_budget_paise: i64,
    /// Net STCG post-Budget (`>= 2024-07-23`, paise).
    pub stcg_post_budget_paise: i64,
    /// Net LTCG pre-Budget (paise).
    pub ltcg_pre_budget_paise: i64,
    /// Net LTCG post-Budget (paise).
    pub ltcg_post_budget_paise: i64,
    /// Total Schedule CG tax incl. surcharge & 4% cess (paise).
    pub total_cg_tax_paise: i64,
    /// Total ICAI business turnover (paise).
    pub total_icai_turnover_paise: i64,
    /// Speculative intraday equity net P&L (paise).
    pub speculative_net_pnl_paise: i64,
    /// Speculative intraday equity ICAI turnover (paise).
    pub speculative_icai_turnover_paise: i64,
    /// Non-speculative F&O/MCX net P&L (paise).
    pub non_speculative_net_pnl_paise: i64,
    /// Non-speculative F&O/MCX ICAI turnover (paise).
    pub non_speculative_icai_turnover_paise: i64,
    /// STT deducted under Sec 36(1)(xv) (paise).
    pub stt_deducted_36_1_xv_paise: i64,
    /// True iff Sec 44AB CA Tax Audit is triggered.
    pub tax_audit_required: bool,
    /// Sec 44AB alert tier (`CLEAR`, `WARN_80_PCT`, `WARN_95_PCT`, `MANDATORY_AUDIT_100_PCT`).
    pub sec_44ab_alert: String,
    /// Active Sec 44AB threshold in paise (`10 Cr` when digital >= 95%, else `1 Cr`).
    pub sec_44ab_threshold_paise: i64,
    /// Total recorded deductible business expenses (paise).
    pub total_expenses_paise: i64,
    /// Estimated Indian income tax slab liability on business + other income (paise).
    pub slab_tax_total_paise: i64,
    /// Total combined tax liability (CG + slab, paise).
    pub total_tax_liability_paise: i64,
    /// Total advance tax paid across challans (paise).
    pub total_advance_tax_paid_paise: i64,
    /// Total Sec 234B + 234C estimated interest (paise).
    pub total_advance_tax_interest_paise: i64,
    /// Count of unresolved blocking reconciliation diffs.
    pub blocking_unresolved_diffs: usize,
    /// Current lock version (`0` if unlocked).
    pub locked_version: u32,
    /// Active snapshot state (`DRAFT`, `LOCKED`, or `AMENDMENT_DRAFT`).
    pub snapshot_state: String,
    /// Latest manifest SHA-256 hex digest if computed/locked.
    pub last_manifest_sha256: Option<String>,
    /// Active tax regime (`NEW_115BAC` or `OLD`).
    pub active_tax_regime: String,
    /// Per-quarter advance tax schedule.
    pub advance_tax_quarters: Vec<AdvanceTaxQuarterDto>,
    /// Per-broker business turnover breakdown.
    pub broker_breakdowns: Vec<BrokerBreakdownDto>,
    /// Locked/superseded snapshot history.
    pub snapshots: Vec<TaxSnapshotSummaryDto>,
    /// Active FY settings.
    pub settings: TaxFySettingsRespDto,
    /// Latest AIS/TIS reconciliation summary if uploaded.
    pub ais_tis_reconciled_clean: Option<bool>,
}

/// AIS/TIS reconciliation response payload.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AisTisReconcileRespDto {
    /// Target FY label.
    pub fy_label: String,
    /// Active entity code.
    pub entity_code: String,
    /// Source JSON SHA-256 digest.
    pub source_sha256_hex: String,
    /// True iff zero variances exceed `±₹1.00`.
    pub reconciled_clean: bool,
    /// Full exception report JSON.
    pub report_json: serde_json::Value,
}

// ---------------------------------------------------------------------------
// Internal Ledger & Shared Gateway State
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct TaxFyLedger {
    pan_entity_id: Uuid,
    entity_code: String,
    pan_masked: String,
    dedup_hashes: BTreeSet<[u8; 32]>,
    truefill_gross_by_trade_id: BTreeMap<String, i64>,
    live_fills: Vec<LiveFillOnly>,
    fifo: FifoEngine,
    disposals: Vec<MatchedDisposal>,
    business_trades: Vec<BusinessTradeRow>,
    expenses: Vec<DbBusinessExpense>,
    recon_diffs: Vec<DbTaxReconDiff>,
    challans: Vec<DbAdvanceChallan>,
    carry_forward_losses: Vec<LossCarryForwardBucket>,
    settings: DbTaxFySettings,
    ais_tis_report: Option<AisTisReconReport>,
    ais_tis_source_sha256: Option<String>,
    snapshots: Vec<DbTaxFySnapshot>,
    locked_version: u32,
    amendment_in_progress: bool,
    last_manifest_sha256: Option<String>,
}

impl TaxFyLedger {
    fn for_entity(entity: &DbTaxEntity, fy_label: &str) -> Self {
        Self {
            pan_entity_id: entity.pan_entity_id,
            entity_code: entity.entity_code.clone(),
            pan_masked: entity.masked_pan.clone(),
            dedup_hashes: BTreeSet::new(),
            truefill_gross_by_trade_id: BTreeMap::new(),
            live_fills: Vec::new(),
            fifo: FifoEngine::new(),
            disposals: Vec::new(),
            business_trades: Vec::new(),
            expenses: Vec::new(),
            recon_diffs: Vec::new(),
            challans: Vec::new(),
            carry_forward_losses: Vec::new(),
            settings: DbTaxFySettings {
                pan_entity_id: entity.pan_entity_id,
                fy_label: fy_label.to_owned(),
                ..DbTaxFySettings::default()
            },
            ais_tis_report: None,
            ais_tis_source_sha256: None,
            snapshots: Vec::new(),
            locked_version: 0,
            amendment_in_progress: false,
            last_manifest_sha256: None,
        }
    }

    fn is_currently_locked(&self) -> bool {
        self.locked_version > 0 && !self.amendment_in_progress
    }

    fn snapshot_state_label(&self) -> &'static str {
        if self.is_currently_locked() {
            "LOCKED"
        } else if self.amendment_in_progress {
            "AMENDMENT_DRAFT"
        } else {
            "DRAFT"
        }
    }

    fn business_expenses(&self) -> Vec<BusinessExpense> {
        self.expenses
            .iter()
            .filter(|e| e.status != "DRAFT")
            .map(|e| e.expense.clone())
            .collect()
    }

    fn plain_diffs(&self) -> Vec<TaxReconDiff> {
        self.recon_diffs.iter().map(|d| d.diff.clone()).collect()
    }
}

impl Default for TaxFyLedger {
    fn default() -> Self {
        Self::for_entity(&default_primary_entity(), "FY2025-26")
    }
}

fn default_primary_entity() -> DbTaxEntity {
    DbTaxEntity {
        pan_entity_id: DEFAULT_PRIMARY_ENTITY_UUID,
        entity_code: DEFAULT_ENTITY_CODE.to_owned(),
        display_label: "Primary Trading Account".to_owned(),
        masked_pan: "ABCDE****F".to_owned(),
        pan_hash: Sha256::digest(b"ABCDE****F:primary").to_vec(),
        openbao_secret_ref: "secret/truefill/tax/primary_pan".to_owned(),
        entity_type: EntityType::Individual,
        default_tax_regime: TaxRegime::New115bac,
        ca_profile_confirmed_at: None,
        opted_out_44ad_prior_5y: false,
        taxpayer_surcharge_slab_bps: 0,
    }
}

fn ledger_key(entity_code: &str, fy_label: &str) -> String {
    format!("{}:{}", entity_code.trim().to_ascii_uppercase(), fy_label)
}

fn normalize_entity_code(raw: Option<&str>) -> String {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_ENTITY_CODE)
        .to_ascii_uppercase()
}

fn regime_to_str(r: TaxRegime) -> &'static str {
    match r {
        TaxRegime::New115bac => "NEW_115BAC",
        TaxRegime::Old => "OLD",
    }
}

fn parse_regime(raw: &str) -> Result<TaxRegime, &'static str> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "NEW_115BAC" | "NEW" => Ok(TaxRegime::New115bac),
        "OLD" => Ok(TaxRegime::Old),
        _ => Err("tax regime must be NEW_115BAC or OLD"),
    }
}

fn entity_type_to_str(t: EntityType) -> &'static str {
    match t {
        EntityType::Individual => "INDIVIDUAL",
        EntityType::Huf => "HUF",
    }
}

fn parse_entity_type(raw: &str) -> Result<EntityType, &'static str> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "INDIVIDUAL" => Ok(EntityType::Individual),
        "HUF" => Ok(EntityType::Huf),
        _ => Err("entity_type must be INDIVIDUAL or HUF"),
    }
}

fn loss_head_to_str(h: LossHead) -> &'static str {
    match h {
        LossHead::Speculative => "SPECULATIVE",
        LossHead::NonSpeculative => "NON_SPECULATIVE",
        LossHead::Stcl => "STCL",
        LossHead::Ltcl => "LTCL",
    }
}

fn parse_loss_head(raw: &str) -> Result<LossHead, &'static str> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "SPECULATIVE" => Ok(LossHead::Speculative),
        "NON_SPECULATIVE" => Ok(LossHead::NonSpeculative),
        "STCL" => Ok(LossHead::Stcl),
        "LTCL" => Ok(LossHead::Ltcl),
        _ => Err("head must be SPECULATIVE, NON_SPECULATIVE, STCL, or LTCL"),
    }
}

fn broker_name(broker_id: i16) -> &'static str {
    match broker_id {
        1 => "Dhan (F&O)",
        2 => "Zerodha (EQ)",
        3 => "Fyers (MCX)",
        _ => "Unknown",
    }
}

fn entity_to_dto(e: &DbTaxEntity) -> TaxEntityDto {
    TaxEntityDto {
        pan_entity_id: e.pan_entity_id,
        entity_code: e.entity_code.clone(),
        display_label: e.display_label.clone(),
        masked_pan: e.masked_pan.clone(),
        openbao_secret_ref: e.openbao_secret_ref.clone(),
        entity_type: entity_type_to_str(e.entity_type).to_owned(),
        default_tax_regime: regime_to_str(e.default_tax_regime).to_owned(),
        opted_out_44ad_prior_5y: e.opted_out_44ad_prior_5y,
        taxpayer_surcharge_slab_bps: e.taxpayer_surcharge_slab_bps,
        ca_profile_confirmed: e.ca_profile_confirmed_at.is_some(),
    }
}

fn fy_start_year_of(fy_label: &str) -> i32 {
    fy_label
        .strip_prefix("FY")
        .and_then(|s| s.split('-').next())
        .and_then(|y| y.parse::<i32>().ok())
        .unwrap_or(2025)
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn validate_fy_or_422(fy_label: &str) -> Result<(), Response> {
    validate_fy_label(fy_label).map(|_| ()).map_err(|e| {
        ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            e.to_string(),
            None,
        )
        .into_response()
    })
}

fn is_valid_masked_pan(masked: &str) -> bool {
    let b = masked.as_bytes();
    b.len() == 10
        && b[..5].iter().all(u8::is_ascii_uppercase)
        && &b[5..9] == b"****"
        && b[9].is_ascii_uppercase()
}

fn diff_kind_label(kind: ReconDiffKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(ToOwned::to_owned))
        .unwrap_or_else(|| "UNKNOWN".to_owned())
}

fn quarter_adv_to_dto(q: &QuarterAdvanceTaxStatus) -> AdvanceTaxQuarterDto {
    let required_pct_bps = match q.quarter {
        1 => 1_500,
        2 => 4_500,
        3 => 7_500,
        _ => 10_000,
    };
    AdvanceTaxQuarterDto {
        quarter: q.quarter,
        required_pct_bps,
        cumulative_required_paise: q.required_cumulative_paise,
        cumulative_paid_paise: q.paid_cumulative_paise,
        shortfall_paise: q.shortfall_rounded_paise,
        sec_234c_interest_paise: q.interest_234c_paise,
    }
}

fn broker_breakdown_to_dto(b: &BusinessBrokerBreakdown) -> BrokerBreakdownDto {
    let bid = b.broker_id as i16;
    BrokerBreakdownDto {
        broker_id: bid,
        broker_name: broker_name(bid).to_owned(),
        trade_count: b.closed_trades,
        net_pnl_paise: b.net_pnl_paise,
        icai_turnover_paise: b.icai_turnover_paise,
        charges_paise: b.stt_ctt_paise.saturating_add(b.other_charges_paise),
    }
}

/// Shared state backing Indian ITR Tax routes.
#[derive(Clone)]
pub struct TaxGatewayState {
    config: Arc<AppConfig>,
    audit: Arc<dyn AuditStore>,
    signing_key: Arc<SigningKey>,
    db: Option<DbPool>,
    repo: Option<TaxPgRepository>,
    cache: Option<Arc<dyn CacheStore>>,
    events: Option<Arc<dyn EventPublisher>>,
    auth_gateway: Option<crate::auth::AuthGatewayState>,
    rules: Option<Arc<RulesSnapshotHandle>>,
    stream_notifier: Option<crate::ml::StreamNotifyFn>,
    entities: Arc<RwLock<BTreeMap<String, DbTaxEntity>>>,
    ledgers: Arc<RwLock<BTreeMap<String, TaxFyLedger>>>,
}

impl TaxGatewayState {
    /// Creates a new tax gateway state seeded with deterministic `FY2024-25` / `FY2025-26` books.
    #[must_use]
    pub fn new(config: Arc<AppConfig>, audit: Arc<dyn AuditStore>) -> Self {
        let primary = default_primary_entity();
        let mut entities = BTreeMap::new();
        entities.insert(DEFAULT_ENTITY_CODE.to_owned(), primary.clone());

        let mut ledgers = BTreeMap::new();
        for fy in ["FY2024-25", "FY2025-26"] {
            ledgers.insert(
                ledger_key(DEFAULT_ENTITY_CODE, fy),
                TaxFyLedger::for_entity(&primary, fy),
            );
        }

        let derived_key = blake3::derive_key(
            "truefill tax ca pack ed25519 signer v1",
            config.owner_api_key.expose().as_bytes(),
        );
        Self {
            config,
            audit,
            signing_key: Arc::new(SigningKey::from_bytes(&derived_key)),
            db: None,
            repo: None,
            cache: None,
            events: None,
            auth_gateway: None,
            rules: None,
            stream_notifier: None,
            entities: Arc::new(RwLock::new(entities)),
            ledgers: Arc::new(RwLock::new(ledgers)),
        }
    }

    /// Attaches PostgreSQL pool and repository for durable hydration and writes.
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.repo = Some(TaxPgRepository::new(db.clone()));
        self.db = Some(db);
        self
    }

    /// Attaches Valkey cache for FY summary caching and TOTP replay/lockout protection.
    #[must_use]
    pub fn with_cache(mut self, cache: Arc<dyn CacheStore>) -> Self {
        self.cache = Some(cache);
        self
    }

    /// Attaches NATS event publisher for `tf.tax.fy_recomputed`.
    #[must_use]
    pub fn with_events(mut self, events: Arc<dyn EventPublisher>) -> Self {
        self.events = Some(events);
        self
    }

    /// Attaches global auth gateway for unified C27 step-up TOTP verification.
    #[must_use]
    pub fn with_auth_gateway(mut self, auth: crate::auth::AuthGatewayState) -> Self {
        self.auth_gateway = Some(auth);
        self
    }

    /// Attaches bi-temporal market rules snapshot handle.
    #[must_use]
    pub fn with_rules(mut self, rules: Arc<RulesSnapshotHandle>) -> Self {
        self.rules = Some(rules);
        self
    }

    /// Attaches live UI WebSocket stream notifier for pushing `tf.tax.fy_recomputed` frames.
    #[must_use]
    pub fn with_stream_notifier(mut self, notifier: crate::ml::StreamNotifyFn) -> Self {
        self.stream_notifier = Some(notifier);
        self
    }

    /// Hydrates entities, fills, expenses, recon diffs, challans, carry-forward losses, settings,
    /// AIS/TIS reports, and locked snapshots from PostgreSQL on startup.
    pub async fn hydrate_from_db(&self) -> Result<(), String> {
        let Some(repo) = &self.repo else {
            return Ok(());
        };
        let _ = repo
            .ensure_default_primary_entity()
            .await
            .map_err(|e| format!("ensure default tax entity failed: {e}"))?;
        let entities = repo
            .list_entities()
            .await
            .map_err(|e| format!("list tax entities failed: {e}"))?;

        if let Ok(mut eg) = self.entities.write() {
            eg.clear();
            for e in &entities {
                eg.insert(e.entity_code.clone(), e.clone());
            }
        }

        let fys = ["FY2024-25", "FY2025-26", "FY2026-27"];
        for entity in &entities {
            let all_fills = repo
                .list_fills_for_entity(entity.pan_entity_id)
                .await
                .unwrap_or_default();
            for fy in fys {
                let mut ledger = TaxFyLedger::for_entity(entity, fy);
                for (f, fy_lbl, _dedup, _broker, _hash, _charges) in &all_fills {
                    if fy_lbl == fy {
                        let _ = ledger.fifo.apply_fill(f).map(|out| {
                            ledger.disposals.extend(out.disposals);
                        });
                        ledger.live_fills.push(f.clone());
                    }
                }
                if let Ok((rows, _)) = pair_business_fills_to_rows(&ledger.live_fills) {
                    ledger.business_trades = rows;
                }
                if let Ok(exps) = repo.list_expenses(entity.pan_entity_id, fy).await {
                    ledger.expenses = exps;
                }
                if let Ok(diffs) = repo.list_recon_diffs(entity.pan_entity_id, fy).await {
                    ledger.recon_diffs = diffs;
                }
                if let Ok(challans) = repo.list_challans(entity.pan_entity_id, fy).await {
                    ledger.challans = challans;
                }
                if let Ok(cfl) = repo.list_carry_forward_losses(entity.pan_entity_id).await {
                    ledger.carry_forward_losses = cfl;
                }
                if let Ok(settings) = repo.get_fy_settings(entity.pan_entity_id, fy).await {
                    ledger.settings = settings;
                }
                if let Ok(Some(report)) = repo.get_ais_tis_recon(entity.pan_entity_id, fy).await {
                    ledger.ais_tis_report = Some(report);
                }
                if let Ok(snaps) = repo.list_snapshots(entity.pan_entity_id, fy).await {
                    if let Some(active) = snaps.iter().find(|s| s.state == "LOCKED") {
                        ledger.locked_version = active.version_num;
                        ledger.last_manifest_sha256 = Some(active.export_manifest_sha256.clone());
                    } else if let Some(max_v) = snaps.iter().map(|s| s.version_num).max() {
                        ledger.locked_version = max_v;
                        ledger.amendment_in_progress = true;
                    }
                    ledger.snapshots = snaps;
                }
                if let Ok(mut lg) = self.ledgers.write() {
                    lg.insert(ledger_key(&entity.entity_code, fy), ledger);
                }
            }
        }
        Ok(())
    }

    /// Seeds a TrueFill live gross-value record for CSV reconciliation tests.
    pub fn seed_truefill_trade_gross(&self, fy_label: &str, trade_id: &str, gross_paise: i64) {
        if let Ok(mut guard) = self.ledgers.write() {
            guard
                .entry(ledger_key(DEFAULT_ENTITY_CODE, fy_label))
                .or_default()
                .truefill_gross_by_trade_id
                .insert(trade_id.to_owned(), gross_paise);
        }
    }

    /// Seeds a reconciliation diff for testing FY lock blocking (`409 ERR_TAX_UNRESOLVED_DIFFS`).
    pub fn seed_recon_diff(&self, fy_label: &str, diff: TaxReconDiff) {
        if let Ok(mut guard) = self.ledgers.write() {
            guard
                .entry(ledger_key(DEFAULT_ENTITY_CODE, fy_label))
                .or_default()
                .recon_diffs
                .push(DbTaxReconDiff {
                    diff,
                    resolution_action: None,
                    resolved_by_note: None,
                    resolved_at: None,
                });
        }
    }

    /// Marks all reconciliation diffs for `fy_label` resolved (used after operator resolution).
    pub fn resolve_all_diffs(&self, fy_label: &str) {
        if let Ok(mut guard) = self.ledgers.write()
            && let Some(ledger) = guard.get_mut(&ledger_key(DEFAULT_ENTITY_CODE, fy_label))
        {
            for d in &mut ledger.recon_diffs {
                d.diff.resolved = true;
                d.resolution_action = Some("MARK_REVIEWED".to_owned());
                d.resolved_at = Some(Utc::now());
            }
        }
    }

    /// Returns masked entity list for sibling routers (`permutations.rs`).
    #[must_use]
    pub fn list_entity_codes(&self) -> Vec<String> {
        self.entities
            .read()
            .map(|g| g.keys().cloned().collect())
            .unwrap_or_else(|_| vec![DEFAULT_ENTITY_CODE.to_owned()])
    }

    /// Computes live speculative vs non-speculative totals for `permutations.rs`.
    #[must_use]
    pub fn compute_speculative_breakdown(
        &self,
        fy_label: &str,
        entity_code: &str,
    ) -> (i64, i64, i64, i64, i64) {
        let code = normalize_entity_code(Some(entity_code));
        let ledger = self
            .ledgers
            .read()
            .ok()
            .and_then(|g| g.get(&ledger_key(&code, fy_label)).cloned())
            .unwrap_or_default();
        let exps = ledger.business_expenses();
        let biz = compute_business_income(
            &ledger.business_trades,
            &exps,
            ledger.settings.icai_legacy_opt_prem,
            false,
        )
        .ok();
        match biz {
            Some(b) => (
                b.speculative_net_pnl_paise,
                b.speculative_icai_turnover_paise,
                b.non_speculative_net_pnl_paise,
                b.non_speculative_icai_turnover_paise,
                b.total_stt_deducted_paise,
            ),
            None => (0, 0, 0, 0, 0),
        }
    }

    /// Returns cached AIS/TIS report if uploaded (`permutations.rs`).
    #[must_use]
    pub fn get_ais_tis_report(
        &self,
        fy_label: &str,
        entity_code: &str,
    ) -> Option<AisTisReconReport> {
        let code = normalize_entity_code(Some(entity_code));
        self.ledgers.read().ok().and_then(|g| {
            g.get(&ledger_key(&code, fy_label))
                .and_then(|l| l.ais_tis_report.clone())
        })
    }

    /// Returns unresolved tax reconciliation diff snippets for global command palette search.
    #[must_use]
    pub fn unresolved_diff_search_hits(&self) -> Vec<(String, String, String)> {
        let Ok(guard) = self.ledgers.read() else {
            return Vec::new();
        };
        let mut hits = Vec::new();
        for (key, ledger) in guard.iter() {
            let count = count_blocking_unresolved_diffs(&ledger.plain_diffs());
            if count > 0 {
                let fy = key.split(':').nth(1).unwrap_or("FY2025-26");
                hits.push((
                    format!("Tax Diffs: {fy} ({})", ledger.entity_code),
                    format!("{count} unresolved broker vs TrueFill variance(s)"),
                    format!("/tax?fy={fy}&entity={}", ledger.entity_code),
                ));
            }
        }
        hits
    }

    /// Builds deterministic operator TOTP verifier matching `governance` & `ml` routes.
    pub fn build_operator_totp(&self) -> Result<Totp, String> {
        let seed_material = self.config.owner_api_key.expose().as_bytes();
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

    /// Unified C27 step-up TOTP verification with replay guard and 5-strike lockout.
    async fn verify_totp_step_up(&self, totp_code: &str) -> Result<(), Response> {
        let format_ok = totp_code.len() == 6 && totp_code.bytes().all(|b| b.is_ascii_digit());
        let now_sec = u64::try_from(Utc::now().timestamp().max(0)).unwrap_or(0);
        let step = now_sec / 30;

        if let Some(cache) = &self.cache {
            let fails = cache
                .get_raw(TAX_TOTP_FAILS_KEY)
                .await
                .ok()
                .flatten()
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(0);
            if fails >= TAX_TOTP_LOCKOUT_THRESHOLD {
                return Err(ErrorBody::new(
                    StatusCode::TOO_MANY_REQUESTS,
                    ERR_TOTP_REQUIRED_OR_INVALID,
                    "too many failed verification codes; wait 15 minutes before retrying",
                    None,
                )
                .into_response());
            }
        }

        let valid = if !format_ok {
            false
        } else if let Some(auth) = &self.auth_gateway
            && auth.has_enrolled_owner()
        {
            auth.verify_step_up_code_persisted(totp_code).await.is_ok()
        } else {
            let totp = self.build_operator_totp().map_err(|e| {
                ErrorBody::new(StatusCode::INTERNAL_SERVER_ERROR, "ERR_INTERNAL", e, None)
                    .into_response()
            })?;
            totp.check_current(totp_code).is_some()
        };

        if !valid {
            if let Some(cache) = &self.cache {
                let prior = cache
                    .get_raw(TAX_TOTP_FAILS_KEY)
                    .await
                    .ok()
                    .flatten()
                    .and_then(|s| s.parse::<u32>().ok())
                    .unwrap_or(0);
                let _ = cache
                    .set_raw(
                        TAX_TOTP_FAILS_KEY,
                        &(prior.saturating_add(1)).to_string(),
                        TAX_TOTP_LOCKOUT_SECS,
                    )
                    .await;
            }
            return Err(ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "valid 6-digit phone code required for this action",
                None,
            )
            .into_response());
        }

        // Prevent replay within the same 30s window when cache is attached.
        if let Some(cache) = &self.cache {
            let replay_key = format!("{TAX_TOTP_USED_PREFIX}{step}");
            if cache.get_raw(&replay_key).await.ok().flatten().is_some() {
                return Err(ErrorBody::new(
                    StatusCode::UNAUTHORIZED,
                    ERR_TOTP_REQUIRED_OR_INVALID,
                    "verification code already used; wait for the next 30-second code",
                    None,
                )
                .into_response());
            }
            let _ = cache.set_raw(&replay_key, "1", 90).await;
            let _ = cache.del(TAX_TOTP_FAILS_KEY).await;
        }
        Ok(())
    }

    async fn publish_fy_recomputed(
        &self,
        entity_code: &str,
        fy_label: &str,
        pan_entity_id: Uuid,
        event: &str,
    ) {
        if let Some(cache) = &self.cache {
            let _ = cache
                .del(&format!(
                    "{TAX_SUMMARY_CACHE_PREFIX}{pan_entity_id}:{fy_label}"
                ))
                .await;
        }
        let payload = serde_json::json!({
            "event": event,
            "entity_code": entity_code,
            "fy_label": fy_label,
            "pan_entity_id": pan_entity_id,
            "ts_utc": Utc::now().to_rfc3339(),
        });
        if let Some(events) = &self.events
            && let Ok(bytes) = serde_json::to_vec(&payload)
        {
            let _ = events
                .publish_raw(NATS_TOPIC_TAX_FY_RECOMPUTED, bytes)
                .await;
        }
        if let Some(notifier) = &self.stream_notifier {
            notifier(
                NATS_TOPIC_TAX_FY_RECOMPUTED,
                &format!("{entity_code}:{fy_label}"),
                payload,
            );
        }
        metrics::counter!("tf_c21_fy_mutations_total", "event" => event.to_owned()).increment(1);
    }

    fn resolve_entity(&self, entity_code: &str) -> DbTaxEntity {
        self.entities
            .read()
            .ok()
            .and_then(|g| g.get(entity_code).cloned())
            .unwrap_or_else(default_primary_entity)
    }

    fn get_or_init_ledger(&self, entity_code: &str, fy_label: &str) -> TaxFyLedger {
        let key = ledger_key(entity_code, fy_label);
        if let Ok(g) = self.ledgers.read()
            && let Some(l) = g.get(&key)
        {
            return l.clone();
        }
        let entity = self.resolve_entity(entity_code);
        let ledger = TaxFyLedger::for_entity(&entity, fy_label);
        if let Ok(mut g) = self.ledgers.write() {
            g.insert(key, ledger.clone());
        }
        ledger
    }

    fn build_pack_input(
        &self,
        entity_code: &str,
        fy_label: &str,
        version_override: Option<u32>,
    ) -> Result<(CaExportPackInput, TaxFyLedger), Response> {
        let ledger = self.get_or_init_ledger(entity_code, fy_label);
        let entity = self.resolve_entity(entity_code);
        let expenses = ledger.business_expenses();
        let plain_diffs = ledger.plain_diffs();

        let cg = compute_fy_capital_gains(
            &ledger.disposals,
            &CapitalGainsCalculator::default(),
            TaxRuleWindow::Budget2024,
        )
        .map_err(|e| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_TAX_COMPUTE",
                e.to_string(),
                None,
            )
            .into_response()
        })?;
        let biz = compute_business_income(
            &ledger.business_trades,
            &expenses,
            ledger.settings.icai_legacy_opt_prem,
            entity.opted_out_44ad_prior_5y,
        )
        .map_err(|e| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_TAX_COMPUTE",
                e.to_string(),
                None,
            )
            .into_response()
        })?;
        let fy_start_year = fy_start_year_of(fy_label);
        let setoff = compute_loss_setoff(
            CurrentYearHeadIncomes {
                fy_start_year,
                stcg_paise: cg.stcg_pre_budget_paise + cg.stcg_post_budget_paise,
                ltcg_paise: cg.ltcg_pre_budget_paise + cg.ltcg_post_budget_paise,
                speculative_paise: biz.speculative_net_pnl_paise,
                non_speculative_paise: biz.non_speculative_net_pnl_paise,
                current_fy_filed_within_sec_139_1: ledger.settings.filed_within_sec_139_1,
            },
            &ledger.carry_forward_losses,
        );

        let active_regime = ledger
            .settings
            .tax_regime_override
            .unwrap_or(entity.default_tax_regime);
        let taxable_slab_income = setoff
            .taxable_speculative_paise
            .saturating_add(setoff.taxable_non_speculative_paise)
            .saturating_add(ledger.settings.other_slab_income_paise)
            .max(0);
        let slab = estimate_indian_slab_tax_paise(
            taxable_slab_income,
            active_regime,
            fy_start_year,
            entity.taxpayer_surcharge_slab_bps,
        )
        .map_err(|e| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_TAX_COMPUTE",
                e.to_string(),
                None,
            )
            .into_response()
        })?;

        let mut paid_by_q = [0_i64; 4];
        let mut total_paid = 0_i64;
        for ch in &ledger.challans {
            total_paid = total_paid.saturating_add(ch.amount_paise);
            let idx = usize::from(ch.quarter.clamp(1, 4) - 1);
            for slot in &mut paid_by_q[idx..] {
                *slot = slot.saturating_add(ch.amount_paise);
            }
        }
        let default_paid_by_q = if ledger.challans.is_empty() {
            [
                0,
                0,
                0,
                cg.total_cg_tax_paise
                    .saturating_add(slab.total_slab_tax_paise),
            ]
        } else {
            paid_by_q
        };
        let total_paid_by_mar31 = if ledger.challans.is_empty() {
            cg.total_cg_tax_paise
                .saturating_add(slab.total_slab_tax_paise)
        } else {
            total_paid
        };
        let adv = estimate_advance_tax_and_interest(&AdvanceTaxInput {
            non_cg_tax_paise: slab.total_slab_tax_paise,
            cg_tax_by_quarter_paise: [0, 0, 0, cg.total_cg_tax_paise],
            cg_tax_after_mar15_paise: 0,
            tds_tcs_credit_paise: 0,
            cumulative_paid_by_due_date_paise: default_paid_by_q,
            total_paid_by_mar31_paise: total_paid_by_mar31,
            sec_234b_months: 1,
        })
        .map_err(|e| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_TAX_COMPUTE",
                e.to_string(),
                None,
            )
            .into_response()
        })?;

        let rules_hash_hex = self
            .rules
            .as_ref()
            .map(|r| r.load().snapshot_hash_hex())
            .unwrap_or_else(|| blake3::hash(b"truefill-rules-v1").to_hex().to_string());

        let input = CaExportPackInput {
            pan_entity_id: ledger.pan_entity_id,
            pan_masked: ledger.pan_masked.clone(),
            fy_label: fy_label.to_owned(),
            version_num: version_override.unwrap_or_else(|| ledger.locked_version.max(1)),
            rules_hash_hex,
            capital_gains: cg,
            business_trades: ledger.business_trades.clone(),
            business_expenses: expenses,
            business_summary: biz,
            setoff,
            advance_tax: adv,
            recon_diffs: plain_diffs,
        };
        Ok((input, ledger))
    }

    fn compute_summary_dto(
        &self,
        entity_code: &str,
        fy_label: &str,
    ) -> Result<TaxFySummaryRespDto, Response> {
        let (pack, ledger) = self.build_pack_input(entity_code, fy_label, None)?;
        let entity = self.resolve_entity(entity_code);
        let blocking = count_blocking_unresolved_diffs(&pack.recon_diffs);
        let alert_label = serde_json::to_value(pack.business_summary.sec_44ab_alert)
            .ok()
            .and_then(|v| v.as_str().map(ToOwned::to_owned))
            .unwrap_or_else(|| "CLEAR".to_owned());
        let sec_44ab_threshold_paise = if ledger.settings.digital_txn_pct_bps >= 9_500 {
            100_000_000_000 // ₹10 Cr
        } else {
            10_000_000_000 // ₹1 Cr
        };
        let active_regime = ledger
            .settings
            .tax_regime_override
            .unwrap_or(entity.default_tax_regime);
        let taxable_slab = pack
            .setoff
            .taxable_speculative_paise
            .saturating_add(pack.setoff.taxable_non_speculative_paise)
            .saturating_add(ledger.settings.other_slab_income_paise)
            .max(0);
        let slab = estimate_indian_slab_tax_paise(
            taxable_slab,
            active_regime,
            fy_start_year_of(fy_label),
            entity.taxpayer_surcharge_slab_bps,
        )
        .map_err(|e| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_TAX_COMPUTE",
                e.to_string(),
                None,
            )
            .into_response()
        })?;
        let total_advance_tax_paid_paise = ledger
            .challans
            .iter()
            .fold(0_i64, |acc, c| acc.saturating_add(c.amount_paise));
        let broker_breakdowns = pair_business_fills_to_rows(&ledger.live_fills)
            .map(|(_, br)| br)
            .unwrap_or_default();
        let snapshots = ledger
            .snapshots
            .iter()
            .map(|s| TaxSnapshotSummaryDto {
                snapshot_id: s.snapshot_id,
                version_num: s.version_num,
                state: s.state.clone(),
                export_manifest_sha256: s.export_manifest_sha256.clone(),
                pack_size_bytes: s.pack_size_bytes,
                itr_ack_number: s.itr_ack_number.clone(),
                locked_at_utc: s.locked_at.to_rfc3339(),
            })
            .collect();

        let _ = Sec44abAlertLevel::Clear;
        Ok(TaxFySummaryRespDto {
            fy_label: fy_label.to_owned(),
            pan_masked: pack.pan_masked,
            entity_code: ledger.entity_code.clone(),
            stcg_pre_budget_paise: pack.capital_gains.stcg_pre_budget_paise,
            stcg_post_budget_paise: pack.capital_gains.stcg_post_budget_paise,
            ltcg_pre_budget_paise: pack.capital_gains.ltcg_pre_budget_paise,
            ltcg_post_budget_paise: pack.capital_gains.ltcg_post_budget_paise,
            total_cg_tax_paise: pack.capital_gains.total_cg_tax_paise,
            total_icai_turnover_paise: pack.business_summary.total_icai_turnover_paise,
            speculative_net_pnl_paise: pack.business_summary.speculative_net_pnl_paise,
            speculative_icai_turnover_paise: pack.business_summary.speculative_icai_turnover_paise,
            non_speculative_net_pnl_paise: pack.business_summary.non_speculative_net_pnl_paise,
            non_speculative_icai_turnover_paise: pack
                .business_summary
                .non_speculative_icai_turnover_paise,
            stt_deducted_36_1_xv_paise: pack.business_summary.total_stt_deducted_paise,
            tax_audit_required: pack.business_summary.tax_audit_required,
            sec_44ab_alert: alert_label,
            sec_44ab_threshold_paise,
            total_expenses_paise: pack.business_summary.total_expenses_deducted_paise,
            slab_tax_total_paise: slab.total_slab_tax_paise,
            total_tax_liability_paise: pack
                .capital_gains
                .total_cg_tax_paise
                .saturating_add(slab.total_slab_tax_paise),
            total_advance_tax_paid_paise,
            total_advance_tax_interest_paise: pack.advance_tax.total_interest_paise,
            blocking_unresolved_diffs: blocking,
            locked_version: ledger.locked_version,
            snapshot_state: ledger.snapshot_state_label().to_owned(),
            last_manifest_sha256: ledger.last_manifest_sha256.clone(),
            active_tax_regime: regime_to_str(active_regime).to_owned(),
            advance_tax_quarters: pack
                .advance_tax
                .quarters
                .iter()
                .map(quarter_adv_to_dto)
                .collect(),
            broker_breakdowns: broker_breakdowns
                .iter()
                .map(broker_breakdown_to_dto)
                .collect(),
            snapshots,
            settings: TaxFySettingsRespDto {
                fy_label: fy_label.to_owned(),
                entity_code: ledger.entity_code.clone(),
                icai_legacy_opt_prem: ledger.settings.icai_legacy_opt_prem,
                tax_regime_override: ledger
                    .settings
                    .tax_regime_override
                    .map(|r| regime_to_str(r).to_owned()),
                other_slab_income_paise: ledger.settings.other_slab_income_paise,
                filed_within_sec_139_1: ledger.settings.filed_within_sec_139_1,
                digital_txn_pct_bps: ledger.settings.digital_txn_pct_bps,
                contract_notes_months_json: ledger.settings.contract_notes_months_json.clone(),
            },
            ais_tis_reconciled_clean: ledger.ais_tis_report.as_ref().map(|r| r.reconciled_clean),
        })
    }
}

/// Mounts all Indian ITR Tax routes with the `50 MiB` S4 body-limit override on `import-csv`
/// and `ais-tis-reconcile`.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    TaxGatewayState: FromRef<S>,
{
    let upload_router: OpenApiRouter<S> = OpenApiRouter::new()
        .routes(routes!(import_csv))
        .routes(routes!(reconcile_ais_tis_upload))
        .layer(DefaultBodyLimit::max(MAX_CSV_IMPORT_BYTES));

    OpenApiRouter::new()
        .merge(upload_router)
        .routes(routes!(list_entities))
        .routes(routes!(create_entity))
        .routes(routes!(update_entity))
        .routes(routes!(get_tax_summary))
        .routes(routes!(reconcile_diff))
        .routes(routes!(list_diffs))
        .routes(routes!(resolve_diff))
        .routes(routes!(get_tlh_radar))
        .routes(routes!(list_expenses))
        .routes(routes!(add_tax_expense))
        .routes(routes!(add_challan))
        .routes(routes!(add_carry_forward_loss))
        .routes(routes!(update_fy_settings))
        .routes(routes!(lock_fy))
        .routes(routes!(amend_fy))
        .routes(routes!(export_ca_pack))
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

#[utoipa::path(
    get,
    path = "/api/v1/tax/entities",
    tag = "Tax",
    responses((status = 200, description = "List masked tax entities", body = ListTaxEntitiesRespDto))
)]
async fn list_entities(State(state): State<TaxGatewayState>) -> Response {
    let entities: Vec<TaxEntityDto> = state
        .entities
        .read()
        .map(|g| g.values().map(entity_to_dto).collect())
        .unwrap_or_default();
    (
        StatusCode::OK,
        Json(ListTaxEntitiesRespDto {
            total: entities.len(),
            entities,
        }),
    )
        .into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/tax/entities",
    tag = "Tax",
    request_body = CreateTaxEntityReqDto,
    responses(
        (status = 201, description = "Masked tax entity created (raw PAN never persisted)", body = TaxEntityDto),
        (status = 422, description = "Invalid entity or PAN details", body = ErrorBody)
    )
)]
async fn create_entity(
    State(state): State<TaxGatewayState>,
    Json(req): Json<CreateTaxEntityReqDto>,
) -> Response {
    let code = req.entity_code.trim().to_ascii_uppercase();
    if code.is_empty()
        || code.len() > 32
        || !code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "entity_code must be 1..=32 alphanumeric/underscore/hyphen characters",
            None,
        )
        .into_response();
    }
    let entity_type = match parse_entity_type(&req.entity_type) {
        Ok(t) => t,
        Err(msg) => {
            return ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_VALIDATION_FAILED,
                msg,
                None,
            )
            .into_response();
        }
    };
    let regime = match parse_regime(&req.default_tax_regime) {
        Ok(r) => r,
        Err(msg) => {
            return ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_VALIDATION_FAILED,
                msg,
                None,
            )
            .into_response();
        }
    };
    let surcharge_bps = req.taxpayer_surcharge_slab_bps.unwrap_or(0);
    if surcharge_bps > 3_700 {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "taxpayer_surcharge_slab_bps must be between 0 and 3700",
            None,
        )
        .into_response();
    }

    let (masked_pan, pan_hash) = if let Some(raw) = req.raw_pan.as_deref() {
        let normalized = raw.trim().to_ascii_uppercase();
        if !is_valid_indian_pan(&normalized) {
            return ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_VALIDATION_FAILED,
                "invalid Indian PAN format (expected 5 letters + 4 digits + 1 letter)",
                None,
            )
            .into_response();
        }
        (
            mask_pan(&normalized),
            Sha256::digest(normalized.as_bytes()).to_vec(),
        )
    } else if let Some(masked) = req.masked_pan.as_deref() {
        let normalized = masked.trim().to_ascii_uppercase();
        if !is_valid_masked_pan(&normalized) {
            return ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_VALIDATION_FAILED,
                "masked_pan must match ABCDE****F format",
                None,
            )
            .into_response();
        }
        let digest = req
            .pan_sha256_hex
            .as_deref()
            .filter(|h| h.len() == 64)
            .map(|h| h.as_bytes().to_vec())
            .unwrap_or_else(|| Sha256::digest(format!("{normalized}:{code}").as_bytes()).to_vec());
        (normalized, digest)
    } else {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "provide either raw_pan (immediately masked+hashed) or masked_pan",
            None,
        )
        .into_response();
    };

    let entity = DbTaxEntity {
        pan_entity_id: Uuid::now_v7(),
        entity_code: code.clone(),
        display_label: req.display_label.trim().to_owned(),
        masked_pan,
        pan_hash,
        openbao_secret_ref: req.openbao_secret_ref.trim().to_owned(),
        entity_type,
        default_tax_regime: regime,
        ca_profile_confirmed_at: None,
        opted_out_44ad_prior_5y: req.opted_out_44ad_prior_5y.unwrap_or(false),
        taxpayer_surcharge_slab_bps: surcharge_bps,
    };

    if let Some(repo) = &state.repo {
        let profile = tf_tax::entity_partition::TaxEntityProfile {
            pan_entity_id: entity.pan_entity_id,
            entity_code: entity.entity_code.clone(),
            display_label: entity.display_label.clone(),
            masked_pan: entity.masked_pan.clone(),
            pan_hash: {
                let mut arr = [0u8; 32];
                let take = entity.pan_hash.len().min(32);
                arr[..take].copy_from_slice(&entity.pan_hash[..take]);
                arr
            },
            openbao_secret_ref: entity.openbao_secret_ref.clone(),
            entity_type: entity.entity_type,
            default_tax_regime: entity.default_tax_regime,
        };
        if let Err(err) = repo.insert_entity(&profile).await {
            return ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_VALIDATION_FAILED,
                format!("could not persist tax entity: {err}"),
                None,
            )
            .into_response();
        }
    }

    if let Ok(mut g) = state.entities.write() {
        g.insert(code.clone(), entity.clone());
    }
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_owned(),
            action: "tax.entity.create".to_owned(),
            entity_type: "tax_entities".to_owned(),
            entity_id: entity.pan_entity_id.to_string(),
            payload: serde_json::json!({
                "entity_code": entity.entity_code,
                "masked_pan": entity.masked_pan,
                "entity_type": entity_type_to_str(entity.entity_type),
            }),
        })
        .await;

    (StatusCode::CREATED, Json(entity_to_dto(&entity))).into_response()
}

#[utoipa::path(
    patch,
    path = "/api/v1/tax/entities/{entity_code}",
    tag = "Tax",
    params(("entity_code" = String, Path, description = "Tax entity code")),
    request_body = UpdateTaxEntityReqDto,
    responses(
        (status = 200, description = "Tax entity profile updated", body = TaxEntityDto),
        (status = 404, description = "Entity not found", body = ErrorBody)
    )
)]
async fn update_entity(
    State(state): State<TaxGatewayState>,
    Path(entity_code): Path<String>,
    Json(req): Json<UpdateTaxEntityReqDto>,
) -> Response {
    let code = entity_code.trim().to_ascii_uppercase();
    let mut entity = {
        let Ok(g) = state.entities.read() else {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "tax entity lock poisoned",
                None,
            )
            .into_response();
        };
        let Some(existing) = g.get(&code) else {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_TAX_NOT_FOUND,
                format!("tax entity {code} not found"),
                None,
            )
            .into_response();
        };
        existing.clone()
    };

    if let Some(label) = req.display_label.as_deref() {
        entity.display_label = label.trim().to_owned();
    }
    if let Some(regime_str) = req.default_tax_regime.as_deref() {
        match parse_regime(regime_str) {
            Ok(r) => entity.default_tax_regime = r,
            Err(msg) => {
                return ErrorBody::new(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    ERR_VALIDATION_FAILED,
                    msg,
                    None,
                )
                .into_response();
            }
        }
    }
    if let Some(opted_out) = req.opted_out_44ad_prior_5y {
        entity.opted_out_44ad_prior_5y = opted_out;
    }
    if let Some(bps) = req.taxpayer_surcharge_slab_bps {
        if bps > 3_700 {
            return ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_VALIDATION_FAILED,
                "taxpayer_surcharge_slab_bps must be between 0 and 3700",
                None,
            )
            .into_response();
        }
        entity.taxpayer_surcharge_slab_bps = bps;
    }
    if req.confirm_ca_profile == Some(true) {
        entity.ca_profile_confirmed_at = Some(Utc::now());
    }

    if let Some(repo) = &state.repo
        && let Err(err) = repo
            .update_entity_profile(
                entity.pan_entity_id,
                entity.default_tax_regime,
                entity.opted_out_44ad_prior_5y,
                entity.taxpayer_surcharge_slab_bps,
                req.confirm_ca_profile == Some(true),
            )
            .await
    {
        return ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_INTERNAL",
            format!("failed updating tax entity: {err}"),
            None,
        )
        .into_response();
    }

    if let Ok(mut g) = state.entities.write() {
        g.insert(code.clone(), entity.clone());
    }
    state
        .publish_fy_recomputed(&code, "FY2025-26", entity.pan_entity_id, "entity_updated")
        .await;
    (StatusCode::OK, Json(entity_to_dto(&entity))).into_response()
}

/// Extracts raw CSV/JSON payload from either raw body or `multipart/form-data` (`file` field).
async fn extract_upload_bytes(headers: &HeaderMap, raw: Bytes) -> Bytes {
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !ct.to_ascii_lowercase().starts_with("multipart/form-data") {
        return raw;
    }
    // Extract boundary cleanly without floating-point or panics.
    let Some(boundary) = ct.split(';').find_map(|part| {
        let p = part.trim();
        p.strip_prefix("boundary=")
            .map(|b| b.trim_matches('"').to_owned())
    }) else {
        return raw;
    };
    let delim = format!("--{boundary}");
    let text = String::from_utf8_lossy(&raw);
    for section in text.split(&delim) {
        if let Some(idx) = section.find("\r\n\r\n") {
            let hdr = &section[..idx].to_ascii_lowercase();
            if hdr.contains("filename=") || hdr.contains("name=\"file\"") {
                let body = section[idx + 4..]
                    .trim_end_matches("\r\n")
                    .trim_end_matches("--");
                return Bytes::from(body.as_bytes().to_vec());
            }
        }
    }
    raw
}

#[utoipa::path(
    post,
    path = "/api/v1/tax/fy/{fy_label}/import-csv",
    tag = "Tax",
    params(
        ("fy_label" = String, Path, description = "Financial year label (e.g. FY2024-25)"),
        ImportCsvQuery
    ),
    request_body(content = String, content_type = "text/csv", description = "Normalized or broker tradebook CSV payload (max 50 MiB)"),
    responses(
        (status = 200, description = "CSV tradebook imported & reconciled (or previewed when ?preview=true)", body = ImportCsvRespDto),
        (status = 409, description = "FY is locked; amend with phone code before importing", body = ErrorBody),
        (status = 413, description = "Payload exceeded 50 MiB limit", body = ErrorBody),
        (status = 422, description = "Invalid CSV schema, FY label, or ISIN", body = ErrorBody)
    )
)]
async fn import_csv(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    Query(query): Query<ImportCsvQuery>,
    headers: HeaderMap,
    body_res: Result<Bytes, BytesRejection>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    let entity_code = normalize_entity_code(query.entity.as_deref());

    if let Some(len) = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<usize>().ok())
        && len > MAX_CSV_IMPORT_BYTES
    {
        return ErrorBody::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            ERR_PAYLOAD_TOO_LARGE,
            format!("CSV upload {len} bytes exceeds 50 MiB limit"),
            None,
        )
        .into_response();
    }

    let raw_bytes = match body_res {
        Ok(b) => b,
        Err(rej) => {
            if rej.status() == StatusCode::PAYLOAD_TOO_LARGE {
                return ErrorBody::new(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    ERR_PAYLOAD_TOO_LARGE,
                    "CSV upload exceeds 50 MiB body limit",
                    None,
                )
                .into_response();
            }
            return ErrorBody::new(
                StatusCode::BAD_REQUEST,
                ERR_VALIDATION_FAILED,
                rej.body_text(),
                None,
            )
            .into_response();
        }
    };
    let bytes = extract_upload_bytes(&headers, raw_bytes).await;

    if bytes.len() > MAX_CSV_IMPORT_BYTES {
        return ErrorBody::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            ERR_PAYLOAD_TOO_LARGE,
            format!("CSV upload {} bytes exceeds 50 MiB limit", bytes.len()),
            None,
        )
        .into_response();
    }

    let format = match query
        .format
        .as_deref()
        .unwrap_or("NORMALIZED")
        .to_ascii_uppercase()
        .as_str()
    {
        "DHAN" => BrokerCsvFormat::Dhan,
        "ZERODHA" => BrokerCsvFormat::Zerodha,
        "FYERS" => BrokerCsvFormat::Fyers,
        _ => BrokerCsvFormat::Normalized,
    };

    let key = ledger_key(&entity_code, &fy_label);
    let current_ledger = state.get_or_init_ledger(&entity_code, &fy_label);

    // Dry-run preview mode (zero state mutation).
    if query.preview == Some(true) {
        return match preview_broker_csv(
            &bytes,
            format,
            current_ledger.pan_entity_id,
            &fy_label,
            &current_ledger.dedup_hashes,
        ) {
            Ok(p) => (
                StatusCode::OK,
                Json(ImportCsvRespDto {
                    fy_label,
                    inserted: 0,
                    skipped_duplicates: p.duplicates,
                    new_diffs: 0,
                    preview: Some(CsvPreviewRowDto {
                        detected_format: format!("{format:?}"),
                        total_rows: p
                            .fills_found
                            .saturating_add(p.duplicates)
                            .saturating_add(p.invalid_rows),
                        would_insert: p.fills_found,
                        duplicate_rows: p.duplicates,
                        brokerage_paise: p.brokerage_paise,
                        stt_paise: p.stt_paise,
                        invalid_rows: p.invalid_rows,
                        first_error: p.first_error,
                    }),
                }),
            )
                .into_response(),
            Err(err) => ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_VALIDATION_FAILED,
                err.to_string(),
                None,
            )
            .into_response(),
        };
    }

    if current_ledger.is_currently_locked() {
        return ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_TAX_FY_LOCKED,
            format!("{fy_label} is locked; start an amendment with your 6-digit phone code before importing"),
            None,
        )
        .into_response();
    }

    let (pan, report, persisted_fills, new_missing_diffs) = {
        let mut guard = match state.ledgers.write() {
            Ok(g) => g,
            Err(_) => {
                return ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ERR_INTERNAL",
                    "tax ledger lock poisoned",
                    None,
                )
                .into_response();
            }
        };
        let entity = state.resolve_entity(&entity_code);
        let ledger = guard
            .entry(key)
            .or_insert_with(|| TaxFyLedger::for_entity(&entity, &fy_label));
        let pan = ledger.pan_entity_id;
        let tf_gross = ledger.truefill_gross_by_trade_id.clone();

        let report = match import_broker_csv(
            &bytes,
            format,
            pan,
            &fy_label,
            &mut ledger.dedup_hashes,
            &tf_gross,
        ) {
            Ok(r) => r,
            Err(CsvImportError::PayloadTooLarge { size, limit }) => {
                return ErrorBody::new(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    ERR_PAYLOAD_TOO_LARGE,
                    format!("CSV payload {size} bytes exceeds {limit} bytes"),
                    None,
                )
                .into_response();
            }
            Err(err) => {
                return ErrorBody::new(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    ERR_VALIDATION_FAILED,
                    err.to_string(),
                    None,
                )
                .into_response();
            }
        };

        let mut new_missing_diffs = Vec::new();
        let opening_lots = query.opening_lots.unwrap_or(false);
        let mut persisted_fills = Vec::new();
        for row in &report.imported_rows {
            ledger.live_fills.push(row.fill.clone());
            persisted_fills.push((
                row.fill.clone(),
                row.exchange_trade_id.clone(),
                row.order_id.clone(),
                row.fy_label.clone(),
                row.dedup_sha256,
                row.charges.clone(),
            ));
            if let Ok(out) = ledger.fifo.apply_fill(&row.fill) {
                ledger.disposals.extend(out.disposals);
                for missing in out.missing_opening_lots {
                    let d = TaxReconDiff {
                        diff_id: Uuid::now_v7(),
                        pan_entity_id: missing.pan_entity_id,
                        fy_label: fy_label.clone(),
                        broker_id: missing.broker_id,
                        diff_kind: ReconDiffKind::MissingOpeningLot,
                        delta_paise: 0,
                        details_json: serde_json::json!({
                            "isin": missing.isin,
                            "shortfall_qty": missing.shortfall_qty,
                            "opening_lots_flag": opening_lots,
                        }),
                        resolved: false,
                    };
                    new_missing_diffs.push(d.clone());
                    ledger.recon_diffs.push(DbTaxReconDiff {
                        diff: d,
                        resolution_action: None,
                        resolved_by_note: None,
                        resolved_at: None,
                    });
                }
            }
        }
        for d in &report.diffs {
            ledger.recon_diffs.push(DbTaxReconDiff {
                diff: d.clone(),
                resolution_action: None,
                resolved_by_note: None,
                resolved_at: None,
            });
        }
        if let Ok((biz_rows, _)) = pair_business_fills_to_rows(&ledger.live_fills) {
            ledger.business_trades = biz_rows;
        }
        (pan, report, persisted_fills, new_missing_diffs)
    };

    if let Some(repo) = &state.repo {
        for (fill, ex_tid, oid, flbl, dedup, charges) in &persisted_fills {
            let _ = repo
                .insert_live_fill(
                    fill,
                    "BROKER_CSV",
                    "NSE",
                    ex_tid,
                    oid,
                    flbl,
                    dedup,
                    charges.clone(),
                )
                .await;
        }
        for d in report.diffs.iter().chain(new_missing_diffs.iter()) {
            let _ = repo.upsert_recon_diff(d).await;
        }
    }

    state
        .publish_fy_recomputed(&entity_code, &fy_label, pan, "csv_imported")
        .await;

    (
        StatusCode::OK,
        Json(ImportCsvRespDto {
            fy_label,
            inserted: report.inserted,
            skipped_duplicates: report.skipped_duplicates,
            new_diffs: report.new_diffs.saturating_add(new_missing_diffs.len()),
            preview: None,
        }),
    )
        .into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/tax/fy/{fy_label}/reconcile-diff",
    tag = "Tax",
    params(("fy_label" = String, Path, description = "Financial year label")),
    request_body = ReconcileDiffReqDto,
    responses((status = 200, description = "Reconciliation summary recomputed", body = ReconcileDiffRespDto))
)]
async fn reconcile_diff(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    Json(req): Json<ReconcileDiffReqDto>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    let entity_code = normalize_entity_code(req.entity.as_deref());
    let ledger = state.get_or_init_ledger(&entity_code, &fy_label);
    let plain = ledger.plain_diffs();
    let blocking = count_blocking_unresolved_diffs(&plain);
    let resolved = plain.iter().filter(|d| d.resolved).count();
    state
        .publish_fy_recomputed(&entity_code, &fy_label, ledger.pan_entity_id, "reconciled")
        .await;

    (
        StatusCode::OK,
        Json(ReconcileDiffRespDto {
            fy_label,
            total_diffs: plain.len(),
            blocking_unresolved_diffs: blocking,
            resolved_diffs: resolved,
        }),
    )
        .into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/tax/fy/{fy_label}/diffs",
    tag = "Tax",
    params(
        ("fy_label" = String, Path, description = "Financial year label"),
        TaxDiffsQuery
    ),
    responses((status = 200, description = "Reconciliation diffs for FY", body = ListTaxDiffsRespDto))
)]
async fn list_diffs(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    Query(query): Query<TaxDiffsQuery>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    let entity_code = normalize_entity_code(query.entity.as_deref());
    let ledger = state.get_or_init_ledger(&entity_code, &fy_label);
    let filter = query
        .status
        .as_deref()
        .unwrap_or("ALL")
        .to_ascii_uppercase();
    let diffs: Vec<TaxReconDiffDto> = ledger
        .recon_diffs
        .iter()
        .filter(|d| match filter.as_str() {
            "OPEN" => !d.diff.resolved,
            "RESOLVED" => d.diff.resolved,
            _ => true,
        })
        .map(|d| TaxReconDiffDto {
            diff_id: d.diff.diff_id,
            broker_id: d.diff.broker_id as i16,
            diff_kind: diff_kind_label(d.diff.diff_kind),
            delta_paise: d.diff.delta_paise,
            details_json: d.diff.details_json.clone(),
            resolved: d.diff.resolved,
            resolution_action: d.resolution_action.clone(),
            resolved_by_note: d.resolved_by_note.clone(),
        })
        .collect();
    let blocking = count_blocking_unresolved_diffs(&ledger.plain_diffs());
    (
        StatusCode::OK,
        Json(ListTaxDiffsRespDto {
            fy_label,
            blocking_unresolved_diffs: blocking,
            diffs,
        }),
    )
        .into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/tax/fy/{fy_label}/diffs/{diff_id}/resolve",
    tag = "Tax",
    params(
        ("fy_label" = String, Path, description = "Financial year label"),
        ("diff_id" = Uuid, Path, description = "Reconciliation diff UUID")
    ),
    request_body = ResolveDiffReqDto,
    responses(
        (status = 200, description = "Diff resolved with audit trail", body = ResolveDiffRespDto),
        (status = 404, description = "Diff not found", body = ErrorBody),
        (status = 409, description = "FY is locked", body = ErrorBody),
        (status = 422, description = "Invalid action or empty note", body = ErrorBody)
    )
)]
async fn resolve_diff(
    State(state): State<TaxGatewayState>,
    Path((fy_label, diff_id)): Path<(String, Uuid)>,
    Json(req): Json<ResolveDiffReqDto>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    let allowed_actions = [
        "ACCEPT_BROKER",
        "KEEP_TRUEFILL",
        "MARK_REVIEWED",
        "REIMPORTED",
        "OPENING_LOT_ADDED",
    ];
    let action = req.action.trim().to_ascii_uppercase();
    if !allowed_actions.contains(&action.as_str()) || req.note.trim().is_empty() {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "invalid resolution action or empty audit note",
            None,
        )
        .into_response();
    }
    let entity_code = normalize_entity_code(req.entity.as_deref());
    let key = ledger_key(&entity_code, &fy_label);

    let (pan_entity_id, blocking) = {
        let mut guard = match state.ledgers.write() {
            Ok(g) => g,
            Err(_) => {
                return ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ERR_INTERNAL",
                    "tax ledger lock poisoned",
                    None,
                )
                .into_response();
            }
        };
        let Some(ledger) = guard.get_mut(&key) else {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_TAX_NOT_FOUND,
                "diff not found",
                None,
            )
            .into_response();
        };
        if ledger.is_currently_locked() {
            return ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_TAX_FY_LOCKED,
                format!("{fy_label} is locked; amend before resolving diffs"),
                None,
            )
            .into_response();
        }
        let Some(item) = ledger
            .recon_diffs
            .iter_mut()
            .find(|d| d.diff.diff_id == diff_id)
        else {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_TAX_NOT_FOUND,
                format!("diff {diff_id} not found"),
                None,
            )
            .into_response();
        };
        item.diff.resolved = true;
        item.resolution_action = Some(action.clone());
        item.resolved_by_note = Some(req.note.trim().to_owned());
        item.resolved_at = Some(Utc::now());
        (
            ledger.pan_entity_id,
            count_blocking_unresolved_diffs(&ledger.plain_diffs()),
        )
    };

    if let Some(repo) = &state.repo {
        let _ = repo
            .resolve_recon_diff(diff_id, &action, req.note.trim())
            .await;
    }
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_owned(),
            action: "tax.diff.resolve".to_owned(),
            entity_type: "tax_recon_diffs".to_owned(),
            entity_id: diff_id.to_string(),
            payload: serde_json::json!({
                "fy_label": fy_label,
                "action": action,
                "note": req.note.trim(),
            }),
        })
        .await;
    state
        .publish_fy_recomputed(&entity_code, &fy_label, pan_entity_id, "diff_resolved")
        .await;

    (
        StatusCode::OK,
        Json(ResolveDiffRespDto {
            diff_id,
            fy_label,
            resolution_action: action,
            blocking_unresolved_diffs: blocking,
        }),
    )
        .into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/tax/fy/{fy_label}/tlh-radar",
    tag = "Tax",
    params(
        ("fy_label" = String, Path, description = "Financial year label"),
        TaxEntityQuery
    ),
    responses((status = 200, description = "Read-only Tax-Loss Harvesting radar (zero order buttons)", body = TlhRadarRespDto))
)]
async fn get_tlh_radar(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    Query(query): Query<TaxEntityQuery>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    let entity_code = normalize_entity_code(query.entity.as_deref());
    let _ledger = state.get_or_init_ledger(&entity_code, &fy_label);
    let as_of = Utc::now().date_naive();
    let opps: Vec<TlhOpportunity> =
        scan_tlh_radar(&[], &BTreeMap::new(), as_of, 10_000).unwrap_or_default();
    let opportunities = opps
        .into_iter()
        .map(|o| TlhOpportunityDto {
            isin: o.isin,
            open_qty: o.qty,
            gain_class: format!("{:?}", o.gain_class),
            cost_basis_paise: o.cost_basis_paise,
            market_value_paise: o.market_value_paise,
            unrealized_loss_paise: o.unrealized_loss_paise,
            estimated_tax_offset_paise: o.estimated_tax_savings_paise,
        })
        .collect();
    (
        StatusCode::OK,
        Json(TlhRadarRespDto {
            fy_label,
            entity_code,
            informational_only: true,
            opportunities,
        }),
    )
        .into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/tax/fy/{fy_label}/summary",
    tag = "Tax",
    params(
        ("fy_label" = String, Path, description = "Financial year label"),
        TaxEntityQuery
    ),
    responses(
        (status = 200, description = "FY Indian tax summary", body = TaxFySummaryRespDto),
        (status = 422, description = "Invalid FY label", body = ErrorBody)
    )
)]
async fn get_tax_summary(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    Query(query): Query<TaxEntityQuery>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    let entity_code = normalize_entity_code(query.entity.as_deref());
    let entity = state.resolve_entity(&entity_code);
    let cache_key = format!(
        "{TAX_SUMMARY_CACHE_PREFIX}{}:{fy_label}",
        entity.pan_entity_id
    );
    if let Some(cache) = &state.cache
        && let Ok(Some(cached)) = cache.get_raw(&cache_key).await
        && let Ok(dto) = serde_json::from_str::<TaxFySummaryRespDto>(&cached)
    {
        return (StatusCode::OK, Json(dto)).into_response();
    }

    let dto = match state.compute_summary_dto(&entity_code, &fy_label) {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    if let Some(cache) = &state.cache
        && let Ok(raw) = serde_json::to_string(&dto)
    {
        let _ = cache
            .set_raw(&cache_key, &raw, TAX_SUMMARY_CACHE_TTL_SECS)
            .await;
    }
    (StatusCode::OK, Json(dto)).into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/tax/fy/{fy_label}/expenses",
    tag = "Tax",
    params(
        ("fy_label" = String, Path, description = "Financial year label"),
        TaxEntityQuery
    ),
    responses((status = 200, description = "List recorded business expenses", body = ListTaxExpensesRespDto))
)]
async fn list_expenses(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    Query(query): Query<TaxEntityQuery>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    let entity_code = normalize_entity_code(query.entity.as_deref());
    let ledger = state.get_or_init_ledger(&entity_code, &fy_label);
    let total_posted_paise = ledger
        .expenses
        .iter()
        .filter(|e| e.status != "DRAFT")
        .fold(0_i64, |acc, e| acc.saturating_add(e.expense.amount_paise));
    let expenses = ledger
        .expenses
        .iter()
        .map(|e| TaxExpenseItemDto {
            expense_id: e.expense_id,
            category: e.expense.category.clone(),
            amount_paise: e.expense.amount_paise,
            incurred_date_ist: e.expense.incurred_date_ist.to_string(),
            receipt_sha256: e.expense.receipt_sha256.clone(),
            vendor_name: e.vendor_name.clone(),
            invoice_ref: e.invoice_ref.clone(),
            status: e.status.clone(),
            notes: e.expense.notes.clone(),
        })
        .collect();
    (
        StatusCode::OK,
        Json(ListTaxExpensesRespDto {
            fy_label,
            total_posted_paise,
            expenses,
        }),
    )
        .into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/tax/fy/{fy_label}/expenses",
    tag = "Tax",
    params(("fy_label" = String, Path, description = "Financial year label")),
    request_body = AddTaxExpenseReqDto,
    responses(
        (status = 201, description = "Business expense recorded", body = AddTaxExpenseRespDto),
        (status = 409, description = "FY is locked", body = ErrorBody),
        (status = 422, description = "Invalid expense fields", body = ErrorBody)
    )
)]
async fn add_tax_expense(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    Json(req): Json<AddTaxExpenseReqDto>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    let allowed = [
        "DATA_FEED",
        "VPS_INTERNET",
        "HARDWARE_DEPR",
        "ADVISORY_CA",
        "SOFTWARE",
        "OTHER",
    ];
    if !allowed.contains(&req.category.as_str()) || req.amount_paise <= 0 {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "invalid expense category or non-positive amount_paise",
            None,
        )
        .into_response();
    }
    let Ok(incurred) = NaiveDate::parse_from_str(&req.incurred_date_ist, "%Y-%m-%d") else {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "incurred_date_ist must be YYYY-MM-DD",
            None,
        )
        .into_response();
    };
    let entity_code = normalize_entity_code(req.entity.as_deref());
    let current = state.get_or_init_ledger(&entity_code, &fy_label);
    if current.is_currently_locked() {
        return ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_TAX_FY_LOCKED,
            format!("{fy_label} is locked; amend before adding expenses"),
            None,
        )
        .into_response();
    }

    let status = req
        .status
        .as_deref()
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| s == "DRAFT" || s == "POSTED")
        .unwrap_or_else(|| "POSTED".to_owned());
    let expense_id = Uuid::now_v7();
    let row = DbBusinessExpense {
        expense_id,
        pan_entity_id: current.pan_entity_id,
        fy_label: fy_label.clone(),
        expense: BusinessExpense {
            category: req.category.clone(),
            amount_paise: req.amount_paise,
            incurred_date_ist: incurred,
            receipt_sha256: req.receipt_sha256.clone(),
            notes: req.notes.clone(),
        },
        vendor_name: req.vendor_name.unwrap_or_default(),
        invoice_ref: req.invoice_ref.unwrap_or_default(),
        status,
    };

    if let Ok(mut g) = state.ledgers.write() {
        let entity = state.resolve_entity(&entity_code);
        g.entry(ledger_key(&entity_code, &fy_label))
            .or_insert_with(|| TaxFyLedger::for_entity(&entity, &fy_label))
            .expenses
            .push(row.clone());
    }
    if let Some(repo) = &state.repo {
        let _ = repo
            .insert_expense(
                row.expense_id,
                row.pan_entity_id,
                &row.fy_label,
                &row.expense,
                &row.vendor_name,
                &row.invoice_ref,
                &row.status,
            )
            .await;
    }
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_owned(),
            action: "tax.expense.add".to_owned(),
            entity_type: "tax_business_expenses".to_owned(),
            entity_id: expense_id.to_string(),
            payload: serde_json::json!({
                "fy_label": fy_label,
                "category": req.category,
                "amount_paise": req.amount_paise,
            }),
        })
        .await;
    state
        .publish_fy_recomputed(
            &entity_code,
            &fy_label,
            current.pan_entity_id,
            "expense_added",
        )
        .await;

    (
        StatusCode::CREATED,
        Json(AddTaxExpenseRespDto {
            expense_id,
            fy_label,
            amount_paise: req.amount_paise,
        }),
    )
        .into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/tax/fy/{fy_label}/challans",
    tag = "Tax",
    params(("fy_label" = String, Path, description = "Financial year label")),
    request_body = AddChallanReqDto,
    responses(
        (status = 201, description = "Advance tax Challan 280 recorded", body = AddChallanRespDto),
        (status = 409, description = "FY is locked", body = ErrorBody),
        (status = 422, description = "Invalid challan input", body = ErrorBody)
    )
)]
async fn add_challan(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    Json(req): Json<AddChallanReqDto>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    if !(1..=5).contains(&req.quarter) || req.amount_paise <= 0 {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "quarter must be 1..=5 and amount_paise must be > 0",
            None,
        )
        .into_response();
    }
    let Ok(paid_date) = NaiveDate::parse_from_str(&req.paid_date_ist, "%Y-%m-%d") else {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "paid_date_ist must be YYYY-MM-DD",
            None,
        )
        .into_response();
    };
    let entity_code = normalize_entity_code(req.entity.as_deref());
    let current = state.get_or_init_ledger(&entity_code, &fy_label);
    if current.is_currently_locked() {
        return ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_TAX_FY_LOCKED,
            format!("{fy_label} is locked; amend before recording challans"),
            None,
        )
        .into_response();
    }
    let challan_id = Uuid::now_v7();
    let row = DbAdvanceChallan {
        challan_id,
        pan_entity_id: current.pan_entity_id,
        fy_label: fy_label.clone(),
        quarter: req.quarter,
        amount_paise: req.amount_paise,
        paid_date_ist: paid_date,
        bsr_code: req.bsr_code.trim().to_owned(),
        challan_serial_no: req.challan_serial_no.trim().to_owned(),
        receipt_sha256: req.receipt_sha256.unwrap_or_default(),
        notes: req.notes.unwrap_or_default(),
    };
    if let Ok(mut g) = state.ledgers.write() {
        let entity = state.resolve_entity(&entity_code);
        g.entry(ledger_key(&entity_code, &fy_label))
            .or_insert_with(|| TaxFyLedger::for_entity(&entity, &fy_label))
            .challans
            .push(row.clone());
    }
    if let Some(repo) = &state.repo {
        let _ = repo.insert_challan(&row).await;
    }
    state
        .publish_fy_recomputed(
            &entity_code,
            &fy_label,
            current.pan_entity_id,
            "challan_added",
        )
        .await;
    (
        StatusCode::CREATED,
        Json(AddChallanRespDto {
            challan_id,
            fy_label,
            quarter: req.quarter,
            amount_paise: req.amount_paise,
        }),
    )
        .into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/tax/fy/{fy_label}/carry-forward-losses",
    tag = "Tax",
    params(("fy_label" = String, Path, description = "Financial year label")),
    request_body = AddCarryForwardLossReqDto,
    responses(
        (status = 201, description = "Prior-year loss bucket recorded", body = AddCarryForwardLossRespDto),
        (status = 409, description = "FY is locked", body = ErrorBody),
        (status = 422, description = "Invalid loss bucket", body = ErrorBody)
    )
)]
async fn add_carry_forward_loss(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    Json(req): Json<AddCarryForwardLossReqDto>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    let head = match parse_loss_head(&req.head) {
        Ok(h) => h,
        Err(msg) => {
            return ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_VALIDATION_FAILED,
                msg,
                None,
            )
            .into_response();
        }
    };
    if req.remaining_paise <= 0 || req.origin_fy_start_year < 2015 {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "remaining_paise must be > 0 and origin_fy_start_year >= 2015",
            None,
        )
        .into_response();
    }
    let entity_code = normalize_entity_code(req.entity.as_deref());
    let current = state.get_or_init_ledger(&entity_code, &fy_label);
    if current.is_currently_locked() {
        return ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_TAX_FY_LOCKED,
            format!("{fy_label} is locked; amend before updating prior losses"),
            None,
        )
        .into_response();
    }
    let bucket = LossCarryForwardBucket {
        origin_fy_start_year: req.origin_fy_start_year,
        head,
        remaining_loss_paise: req.remaining_paise,
        filed_within_sec_139_1: req.filed_within_sec_139_1,
    };
    if let Ok(mut g) = state.ledgers.write() {
        let entity = state.resolve_entity(&entity_code);
        g.entry(ledger_key(&entity_code, &fy_label))
            .or_insert_with(|| TaxFyLedger::for_entity(&entity, &fy_label))
            .carry_forward_losses
            .push(bucket.clone());
    }
    if let Some(repo) = &state.repo {
        let _ = repo
            .upsert_carry_forward_loss(current.pan_entity_id, &bucket, "")
            .await;
    }
    state
        .publish_fy_recomputed(&entity_code, &fy_label, current.pan_entity_id, "loss_added")
        .await;
    (
        StatusCode::CREATED,
        Json(AddCarryForwardLossRespDto {
            fy_label,
            origin_fy_start_year: req.origin_fy_start_year,
            head: loss_head_to_str(head).to_owned(),
            remaining_paise: req.remaining_paise,
            eligible_for_setoff: req.filed_within_sec_139_1,
        }),
    )
        .into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/tax/fy/{fy_label}/ais-tis-reconcile",
    tag = "Tax",
    params(
        ("fy_label" = String, Path, description = "Financial year label"),
        TaxEntityQuery
    ),
    request_body(content = String, content_type = "application/json", description = "Offline AIS/TIS JSON export (max 50 MiB)"),
    responses(
        (status = 200, description = "Offline AIS/TIS JSON reconciled against TrueFill books", body = AisTisReconcileRespDto),
        (status = 409, description = "FY is locked", body = ErrorBody),
        (status = 413, description = "Payload exceeded 50 MiB limit", body = ErrorBody),
        (status = 422, description = "Invalid AIS/TIS JSON", body = ErrorBody)
    )
)]
async fn reconcile_ais_tis_upload(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    Query(query): Query<TaxEntityQuery>,
    headers: HeaderMap,
    body_res: Result<Bytes, BytesRejection>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    let raw_bytes = match body_res {
        Ok(b) => b,
        Err(rej) => {
            let status = if rej.status() == StatusCode::PAYLOAD_TOO_LARGE {
                StatusCode::PAYLOAD_TOO_LARGE
            } else {
                StatusCode::BAD_REQUEST
            };
            let code = if status == StatusCode::PAYLOAD_TOO_LARGE {
                ERR_PAYLOAD_TOO_LARGE
            } else {
                ERR_VALIDATION_FAILED
            };
            return ErrorBody::new(status, code, rej.body_text(), None).into_response();
        }
    };
    let bytes = extract_upload_bytes(&headers, raw_bytes).await;
    if bytes.len() > MAX_CSV_IMPORT_BYTES {
        return ErrorBody::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            ERR_PAYLOAD_TOO_LARGE,
            "AIS/TIS JSON upload exceeds 50 MiB limit",
            None,
        )
        .into_response();
    }
    let entity_code = normalize_entity_code(query.entity.as_deref());
    let (pack, current) = match state.build_pack_input(&entity_code, &fy_label, None) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    if current.is_currently_locked() {
        return ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_TAX_FY_LOCKED,
            format!("{fy_label} is locked; amend before re-reconciling AIS/TIS"),
            None,
        )
        .into_response();
    }
    let source_sha256_hex = encode_hex(&Sha256::digest(&bytes));
    let books = TrueFillBookTotals {
        pan_entity_id: current.pan_entity_id,
        fy_label: fy_label.clone(),
        booked_dividends_paise: 0,
        booked_stcg_paise: pack
            .capital_gains
            .stcg_pre_budget_paise
            .saturating_add(pack.capital_gains.stcg_post_budget_paise),
        booked_ltcg_paise: pack
            .capital_gains
            .ltcg_pre_budget_paise
            .saturating_add(pack.capital_gains.ltcg_post_budget_paise),
        booked_tds_total_paise: 0,
        booked_fno_turnover_paise: pack.business_summary.non_speculative_icai_turnover_paise,
    };
    let report = match parse_and_reconcile_ais_tis_json(&bytes, &books) {
        Ok(r) => r,
        Err(err) => {
            return ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_VALIDATION_FAILED,
                err.to_string(),
                None,
            )
            .into_response();
        }
    };
    let report_json = serde_json::to_value(&report).unwrap_or_else(|_| serde_json::json!({}));
    if let Ok(mut g) = state.ledgers.write() {
        let entity = state.resolve_entity(&entity_code);
        let entry = g
            .entry(ledger_key(&entity_code, &fy_label))
            .or_insert_with(|| TaxFyLedger::for_entity(&entity, &fy_label));
        entry.ais_tis_report = Some(report.clone());
        entry.ais_tis_source_sha256 = Some(source_sha256_hex.clone());
    }
    if let Some(repo) = &state.repo {
        let _ = repo
            .upsert_ais_tis_recon(
                &report,
                "AIS_TIS_V1",
                books.booked_stcg_paise,
                books.booked_ltcg_paise,
                books.booked_tds_total_paise,
                books.booked_fno_turnover_paise,
            )
            .await;
    }
    state
        .publish_fy_recomputed(
            &entity_code,
            &fy_label,
            current.pan_entity_id,
            "ais_tis_reconciled",
        )
        .await;

    (
        StatusCode::OK,
        Json(AisTisReconcileRespDto {
            fy_label,
            entity_code,
            source_sha256_hex,
            reconciled_clean: report.reconciled_clean,
            report_json,
        }),
    )
        .into_response()
}

#[utoipa::path(
    patch,
    path = "/api/v1/tax/fy/{fy_label}/settings",
    tag = "Tax",
    params(("fy_label" = String, Path, description = "Financial year label")),
    request_body = UpdateTaxFySettingsReqDto,
    responses(
        (status = 200, description = "FY tax settings updated", body = TaxFySettingsRespDto),
        (status = 409, description = "FY is locked", body = ErrorBody),
        (status = 422, description = "Invalid settings value", body = ErrorBody)
    )
)]
async fn update_fy_settings(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    Json(req): Json<UpdateTaxFySettingsReqDto>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    let entity_code = normalize_entity_code(req.entity.as_deref());
    let current = state.get_or_init_ledger(&entity_code, &fy_label);
    if current.is_currently_locked() {
        return ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_TAX_FY_LOCKED,
            format!("{fy_label} is locked; amend before changing settings"),
            None,
        )
        .into_response();
    }
    let mut s = current.settings.clone();
    if let Some(v) = req.icai_legacy_opt_prem {
        s.icai_legacy_opt_prem = v;
    }
    if let Some(raw_regime) = req.tax_regime_override.as_deref() {
        match parse_regime(raw_regime) {
            Ok(r) => s.tax_regime_override = Some(r),
            Err(msg) => {
                return ErrorBody::new(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    ERR_VALIDATION_FAILED,
                    msg,
                    None,
                )
                .into_response();
            }
        }
    }
    if let Some(other) = req.other_slab_income_paise {
        if other < 0 {
            return ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_VALIDATION_FAILED,
                "other_slab_income_paise must be >= 0",
                None,
            )
            .into_response();
        }
        s.other_slab_income_paise = other;
    }
    if let Some(v) = req.filed_within_sec_139_1 {
        s.filed_within_sec_139_1 = v;
    }
    if let Some(bps) = req.digital_txn_pct_bps {
        if !(0..=10_000).contains(&bps) {
            return ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_VALIDATION_FAILED,
                "digital_txn_pct_bps must be between 0 and 10000",
                None,
            )
            .into_response();
        }
        s.digital_txn_pct_bps = bps;
    }
    if let Some(json) = req.contract_notes_months_json {
        s.contract_notes_months_json = json;
    }
    if let Ok(mut g) = state.ledgers.write() {
        let entity = state.resolve_entity(&entity_code);
        g.entry(ledger_key(&entity_code, &fy_label))
            .or_insert_with(|| TaxFyLedger::for_entity(&entity, &fy_label))
            .settings = s.clone();
    }
    if let Some(repo) = &state.repo {
        let _ = repo.upsert_fy_settings(&s).await;
    }
    state
        .publish_fy_recomputed(
            &entity_code,
            &fy_label,
            current.pan_entity_id,
            "settings_updated",
        )
        .await;
    (
        StatusCode::OK,
        Json(TaxFySettingsRespDto {
            fy_label,
            entity_code,
            icai_legacy_opt_prem: s.icai_legacy_opt_prem,
            tax_regime_override: s.tax_regime_override.map(|r| regime_to_str(r).to_owned()),
            other_slab_income_paise: s.other_slab_income_paise,
            filed_within_sec_139_1: s.filed_within_sec_139_1,
            digital_txn_pct_bps: s.digital_txn_pct_bps,
            contract_notes_months_json: s.contract_notes_months_json,
        }),
    )
        .into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/tax/fy/{fy_label}/lock",
    tag = "Tax",
    params(("fy_label" = String, Path, description = "Financial year label")),
    request_body = LockFyReqDto,
    responses(
        (status = 200, description = "FY locked and SHA-256 manifest sealed", body = LockFyRespDto),
        (status = 401, description = "Missing or invalid X-TOTP-Code", body = ErrorBody),
        (status = 409, description = "Unresolved reconciliation diffs block FY lock", body = ErrorBody)
    )
)]
async fn lock_fy(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    headers: HeaderMap,
    Json(req): Json<LockFyReqDto>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    let totp_code = headers
        .get("x-totp-code")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    if let Err(resp) = state.verify_totp_step_up(totp_code).await {
        return resp;
    }
    let entity_code = normalize_entity_code(req.entity.as_deref());
    let current = state.get_or_init_ledger(&entity_code, &fy_label);
    let plain_diffs = current.plain_diffs();
    if let Err(err) = validate_fy_lock_preconditions(&plain_diffs) {
        return ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_TAX_UNRESOLVED_DIFFS,
            err.to_string(),
            None,
        )
        .into_response();
    }
    let next_ver = current.locked_version.saturating_add(1);
    let (pack_input, _) = match state.build_pack_input(&entity_code, &fy_label, Some(next_ver)) {
        Ok(p) => p,
        Err(resp) => return resp,
    };
    let snapshot_id = Uuid::now_v7();
    let totp_audit_id = Uuid::now_v7();
    let now_utc = Utc::now();
    let meta = CaPackExtendedMeta {
        open_lots: Vec::new(),
        ais_tis_report: current.ais_tis_report.clone(),
        itr_ack_number: req.itr_ack_number.clone(),
        snapshot_state: "LOCKED".to_owned(),
        locked_at_utc: Some(now_utc.to_rfc3339()),
        locked_by_totp_audit_id: Some(totp_audit_id),
    };
    let pack =
        match build_signed_ca_zip_pack_ext(&pack_input, &meta, Some(&state.signing_key), true) {
            Ok(p) => p,
            Err(err) => {
                return ErrorBody::new(
                    StatusCode::CONFLICT,
                    ERR_TAX_UNRESOLVED_DIFFS,
                    err.to_string(),
                    None,
                )
                .into_response();
            }
        };
    let snap = DbTaxFySnapshot {
        snapshot_id,
        pan_entity_id: current.pan_entity_id,
        fy_label: fy_label.clone(),
        version_num: next_ver,
        state: "LOCKED".to_owned(),
        summary_json: serde_json::json!({
            "manifest_sha256": pack.manifest.pack_digest_sha256_hex,
            "reason": req.reason,
        }),
        export_manifest_sha256: pack.manifest.pack_digest_sha256_hex.clone(),
        locked_by_totp_audit_id: totp_audit_id,
        itr_ack_number: req.itr_ack_number,
        amendment_reason: None,
        pack_size_bytes: i64::try_from(pack.zip_bytes.len()).unwrap_or(0),
        locked_at: now_utc,
    };

    if let Ok(mut g) = state.ledgers.write() {
        let entity = state.resolve_entity(&entity_code);
        let entry = g
            .entry(ledger_key(&entity_code, &fy_label))
            .or_insert_with(|| TaxFyLedger::for_entity(&entity, &fy_label));
        entry.locked_version = next_ver;
        entry.amendment_in_progress = false;
        entry.last_manifest_sha256 = Some(pack.manifest.pack_digest_sha256_hex.clone());
        entry.snapshots.insert(0, snap.clone());
    }
    if let Some(repo) = &state.repo {
        let _ = repo.insert_locked_snapshot(&snap).await;
    }

    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_owned(),
            action: "tax.fy.lock".to_owned(),
            entity_type: "tax_fy_snapshots".to_owned(),
            entity_id: snapshot_id.to_string(),
            payload: serde_json::json!({
                "fy_label": fy_label,
                "entity_code": entity_code,
                "version_num": next_ver,
                "manifest_sha256": pack.manifest.pack_digest_sha256_hex,
                "reason": req.reason,
            }),
        })
        .await;
    state
        .publish_fy_recomputed(&entity_code, &fy_label, current.pan_entity_id, "fy_locked")
        .await;

    (
        StatusCode::OK,
        Json(LockFyRespDto {
            snapshot_id,
            fy_label,
            version_num: next_ver,
            state: "LOCKED".to_owned(),
            export_manifest_sha256: pack.manifest.pack_digest_sha256_hex,
            archive_filename: pack.filename,
        }),
    )
        .into_response()
}

#[utoipa::path(
    post,
    path = "/api/v1/tax/fy/{fy_label}/amend",
    tag = "Tax",
    params(("fy_label" = String, Path, description = "Financial year label")),
    request_body = AmendFyReqDto,
    responses(
        (status = 200, description = "Locked snapshot superseded and FY reopened for amendment revision", body = AmendFyRespDto),
        (status = 401, description = "Missing or invalid X-TOTP-Code", body = ErrorBody),
        (status = 409, description = "FY is not currently locked", body = ErrorBody),
        (status = 422, description = "Reason is required", body = ErrorBody)
    )
)]
async fn amend_fy(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    headers: HeaderMap,
    Json(req): Json<AmendFyReqDto>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    if req.reason.trim().is_empty() {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "amendment reason is required",
            None,
        )
        .into_response();
    }
    let totp_code = headers
        .get("x-totp-code")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    if let Err(resp) = state.verify_totp_step_up(totp_code).await {
        return resp;
    }
    let entity_code = normalize_entity_code(req.entity.as_deref());
    let key = ledger_key(&entity_code, &fy_label);

    let (pan_entity_id, prev_ver, superseded_id) = {
        let mut g = match state.ledgers.write() {
            Ok(g) => g,
            Err(_) => {
                return ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ERR_INTERNAL",
                    "tax ledger lock poisoned",
                    None,
                )
                .into_response();
            }
        };
        let entity = state.resolve_entity(&entity_code);
        let entry = g
            .entry(key)
            .or_insert_with(|| TaxFyLedger::for_entity(&entity, &fy_label));
        if !entry.is_currently_locked() {
            return ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_VALIDATION_FAILED,
                format!("{fy_label} is not currently locked"),
                None,
            )
            .into_response();
        }
        let mut sup_id = None;
        for snap in &mut entry.snapshots {
            if snap.state == "LOCKED" {
                snap.state = "SUPERSEDED_BY_AMENDMENT".to_owned();
                snap.amendment_reason = Some(req.reason.trim().to_owned());
                sup_id = Some(snap.snapshot_id);
            }
        }
        entry.amendment_in_progress = true;
        (entry.pan_entity_id, entry.locked_version, sup_id)
    };

    if let Some(repo) = &state.repo
        && let Some(sid) = superseded_id
    {
        let _ = repo.supersede_snapshot(sid, req.reason.trim()).await;
    }
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_owned(),
            action: "tax.fy.amend".to_owned(),
            entity_type: "tax_fy_snapshots".to_owned(),
            entity_id: superseded_id.unwrap_or(pan_entity_id).to_string(),
            payload: serde_json::json!({
                "fy_label": fy_label,
                "entity_code": entity_code,
                "previous_version": prev_ver,
                "reason": req.reason.trim(),
            }),
        })
        .await;
    state
        .publish_fy_recomputed(&entity_code, &fy_label, pan_entity_id, "fy_amended")
        .await;

    (
        StatusCode::OK,
        Json(AmendFyRespDto {
            superseded_snapshot_id: superseded_id,
            fy_label,
            previous_version: prev_ver,
            state: "AMENDMENT_DRAFT".to_owned(),
        }),
    )
        .into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/tax/fy/{fy_label}/export-pack",
    tag = "Tax",
    params(
        ("fy_label" = String, Path, description = "Financial year label"),
        ExportPackQuery
    ),
    responses(
        (status = 200, description = "Signed 8-file CA ZIP pack (or single ?file= member)", content_type = "application/zip"),
        (status = 404, description = "Requested archive member not found", body = ErrorBody)
    )
)]
async fn export_ca_pack(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    Query(query): Query<ExportPackQuery>,
) -> Response {
    if let Err(resp) = validate_fy_or_422(&fy_label) {
        return resp;
    }
    let entity_code = normalize_entity_code(query.entity.as_deref());
    let (pack_input, ledger) = match state.build_pack_input(&entity_code, &fy_label, None) {
        Ok(p) => p,
        Err(resp) => return resp,
    };
    let meta = CaPackExtendedMeta {
        open_lots: Vec::new(),
        ais_tis_report: ledger.ais_tis_report.clone(),
        itr_ack_number: ledger
            .snapshots
            .first()
            .and_then(|s| s.itr_ack_number.clone()),
        snapshot_state: ledger.snapshot_state_label().to_owned(),
        locked_at_utc: ledger.snapshots.first().map(|s| s.locked_at.to_rfc3339()),
        locked_by_totp_audit_id: ledger.snapshots.first().map(|s| s.locked_by_totp_audit_id),
    };
    let pack =
        match build_signed_ca_zip_pack_ext(&pack_input, &meta, Some(&state.signing_key), false) {
            Ok(p) => p,
            Err(err) => {
                return ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ERR_TAX_EXPORT",
                    err.to_string(),
                    None,
                )
                .into_response();
            }
        };

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, max-age=0"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    if let Ok(digest) = HeaderValue::from_str(&pack.manifest.pack_digest_sha256_hex) {
        headers.insert("x-truefill-manifest-sha256", digest);
    }
    if let Some(sig) = &pack.manifest.ed25519_signature_hex
        && let Ok(hv) = HeaderValue::from_str(sig)
    {
        headers.insert("x-truefill-signature-hex", hv);
    }

    if let Some(wanted) = query
        .file
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        // Reject path traversal cleanly.
        if wanted.contains("..") || wanted.contains('/') || wanted.contains('\\') {
            return ErrorBody::new(
                StatusCode::BAD_REQUEST,
                ERR_VALIDATION_FAILED,
                "invalid archive member filename",
                None,
            )
            .into_response();
        }
        let Some(content) = pack.files.get(wanted) else {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_TAX_NOT_FOUND,
                format!("archive member {wanted} not found"),
                None,
            )
            .into_response();
        };
        let content_type = if wanted.ends_with(".csv") {
            "text/csv; charset=utf-8"
        } else if wanted.ends_with(".json") {
            "application/json"
        } else if wanted.ends_with(".xlsx") {
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
        } else {
            "application/octet-stream"
        };
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
        if let Ok(disp) = HeaderValue::from_str(&format!("attachment; filename=\"{wanted}\"")) {
            headers.insert(header::CONTENT_DISPOSITION, disp);
        }
        return (StatusCode::OK, headers, content.clone()).into_response();
    }

    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/zip"),
    );
    if let Ok(disp) = HeaderValue::from_str(&format!("attachment; filename=\"{}\"", pack.filename))
    {
        headers.insert(header::CONTENT_DISPOSITION, disp);
    }
    (StatusCode::OK, headers, pack.zip_bytes).into_response()
}
