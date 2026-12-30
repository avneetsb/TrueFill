//! C21 Indian ITR Tax Engine OpenAPI 3.1 routes (`tf-p4-f6-t5`, `tf-p4-f7-t3`):
//! - `POST /api/v1/tax/fy/{fy_label}/import-csv` (`50 MiB` S4 body-limit override -> 413 `ERR_PAYLOAD_TOO_LARGE`)
//! - `GET /api/v1/tax/fy/{fy_label}/summary`
//! - `POST /api/v1/tax/fy/{fy_label}/expenses`
//! - `POST /api/v1/tax/fy/{fy_label}/lock` (TOTP-gated; `409 ERR_TAX_UNRESOLVED_DIFFS` if unresolved diffs remain)
//! - `GET /api/v1/tax/fy/{fy_label}/export-pack` (signed 8-file CA ZIP pack)

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

use app_audit::{AuditStore, NewAuditEntry};
use app_config::AppConfig;
use app_http::{ERR_TOTP_REQUIRED_OR_INVALID, ERR_VALIDATION_FAILED, ErrorBody};
use axum::{
    Json,
    body::Bytes,
    extract::{DefaultBodyLimit, FromRef, Path, Query, State, rejection::BytesRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::NaiveDate;
use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};
use tf_tax::advance_tax::{AdvanceTaxInput, estimate_advance_tax_and_interest};
use tf_tax::business::{BusinessExpense, BusinessTradeRow, compute_business_income};
use tf_tax::export::{
    CaExportPackInput, ERR_TAX_UNRESOLVED_DIFFS, build_signed_ca_zip_pack,
    count_blocking_unresolved_diffs, validate_fy_lock_preconditions,
};
use tf_tax::fifo::{FifoEngine, MatchedDisposal};
use tf_tax::grandfather_112a::{CapitalGainsCalculator, TaxRuleWindow, compute_fy_capital_gains};
use tf_tax::reconcile::{
    BrokerCsvFormat, CsvImportError, MAX_CSV_IMPORT_BYTES, TaxReconDiff, import_broker_csv,
};
use tf_tax::setoff::{CurrentYearHeadIncomes, compute_loss_setoff};
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// RFC 7807 error code returned when CSV upload exceeds `50 MiB` (`HTTP 413`).
pub const ERR_PAYLOAD_TOO_LARGE: &str = "ERR_PAYLOAD_TOO_LARGE";

/// Query params for `POST /api/v1/tax/fy/{fy_label}/import-csv`.
#[derive(Clone, Debug, Default, Deserialize, IntoParams)]
pub struct ImportCsvQuery {
    /// Broker tradebook format (`DHAN`, `ZERODHA`, `FYERS`, or `NORMALIZED`).
    pub format: Option<String>,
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

/// Request payload for TOTP-gated `POST /api/v1/tax/fy/{fy_label}/lock`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct LockFyReqDto {
    /// Operator audit justification.
    pub reason: String,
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

/// Response payload for `GET /api/v1/tax/fy/{fy_label}/summary`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TaxFySummaryRespDto {
    /// Target FY label.
    pub fy_label: String,
    /// Masked PAN label (zero raw PAN).
    pub pan_masked: String,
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
    /// True iff Sec 44AB CA Tax Audit is triggered.
    pub tax_audit_required: bool,
    /// Sec 44AB alert tier (`CLEAR`, `WARN_80_PCT`, `WARN_95_PCT`, `MANDATORY_AUDIT_100_PCT`).
    pub sec_44ab_alert: String,
    /// Total recorded deductible business expenses (paise).
    pub total_expenses_paise: i64,
    /// Total Sec 234B + 234C estimated interest (paise).
    pub total_advance_tax_interest_paise: i64,
    /// Count of unresolved blocking reconciliation diffs.
    pub blocking_unresolved_diffs: usize,
    /// Current lock version (`0` if unlocked).
    pub locked_version: u32,
}

#[derive(Clone, Debug)]
struct TaxFyLedger {
    pan_entity_id: Uuid,
    pan_masked: String,
    dedup_hashes: BTreeSet<[u8; 32]>,
    truefill_gross_by_trade_id: BTreeMap<String, i64>,
    fifo: FifoEngine,
    disposals: Vec<MatchedDisposal>,
    business_trades: Vec<BusinessTradeRow>,
    expenses: Vec<BusinessExpense>,
    recon_diffs: Vec<TaxReconDiff>,
    locked_version: u32,
    last_manifest_sha256: Option<String>,
}

impl Default for TaxFyLedger {
    fn default() -> Self {
        Self {
            pan_entity_id: Uuid::from_u128(0x0195_0000_0000_7000_8000_0000_0000_0001),
            pan_masked: "ABCDE****F".to_owned(),
            dedup_hashes: BTreeSet::new(),
            truefill_gross_by_trade_id: BTreeMap::new(),
            fifo: FifoEngine::new(),
            disposals: Vec::new(),
            business_trades: Vec::new(),
            expenses: Vec::new(),
            recon_diffs: Vec::new(),
            locked_version: 0,
            last_manifest_sha256: None,
        }
    }
}

/// Shared state backing C21 Indian ITR Tax routes.
#[derive(Clone)]
pub struct TaxGatewayState {
    config: Arc<AppConfig>,
    audit: Arc<dyn AuditStore>,
    signing_key: Arc<SigningKey>,
    ledgers: Arc<RwLock<BTreeMap<String, TaxFyLedger>>>,
}

impl TaxGatewayState {
    /// Creates a new tax gateway state seeded with deterministic `FY2024-25` / `FY2025-26` books.
    #[must_use]
    pub fn new(config: Arc<AppConfig>, audit: Arc<dyn AuditStore>) -> Self {
        let mut map = BTreeMap::new();
        map.insert("FY2024-25".to_owned(), TaxFyLedger::default());
        map.insert("FY2025-26".to_owned(), TaxFyLedger::default());
        let derived_key = blake3::derive_key(
            "truefill c21 ca pack ed25519 signer v1",
            config.owner_api_key.expose().as_bytes(),
        );
        Self {
            config,
            audit,
            signing_key: Arc::new(SigningKey::from_bytes(&derived_key)),
            ledgers: Arc::new(RwLock::new(map)),
        }
    }

    /// Seeds a TrueFill live gross-value record for CSV reconciliation tests.
    pub fn seed_truefill_trade_gross(&self, fy_label: &str, trade_id: &str, gross_paise: i64) {
        if let Ok(mut guard) = self.ledgers.write() {
            guard
                .entry(fy_label.to_owned())
                .or_default()
                .truefill_gross_by_trade_id
                .insert(trade_id.to_owned(), gross_paise);
        }
    }

    /// Seeds a reconciliation diff for testing FY lock blocking (`409 ERR_TAX_UNRESOLVED_DIFFS`).
    pub fn seed_recon_diff(&self, fy_label: &str, diff: TaxReconDiff) {
        if let Ok(mut guard) = self.ledgers.write() {
            guard
                .entry(fy_label.to_owned())
                .or_default()
                .recon_diffs
                .push(diff);
        }
    }

    /// Marks all reconciliation diffs for `fy_label` resolved (used after operator resolution).
    pub fn resolve_all_diffs(&self, fy_label: &str) {
        if let Ok(mut guard) = self.ledgers.write()
            && let Some(ledger) = guard.get_mut(fy_label)
        {
            for d in &mut ledger.recon_diffs {
                d.resolved = true;
            }
        }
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

    fn build_pack_input(
        &self,
        fy_label: &str,
        version_override: Option<u32>,
    ) -> Result<CaExportPackInput, Response> {
        let guard = self.ledgers.read().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "tax ledger lock poisoned",
                None,
            )
            .into_response()
        })?;
        let ledger = guard.get(fy_label).cloned().unwrap_or_default();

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
        let biz = compute_business_income(&ledger.business_trades, &ledger.expenses, false, false)
            .map_err(|e| {
                ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ERR_TAX_COMPUTE",
                    e.to_string(),
                    None,
                )
                .into_response()
            })?;
        let fy_start_year = fy_label
            .strip_prefix("FY")
            .and_then(|s| s.split('-').next())
            .and_then(|y| y.parse::<i32>().ok())
            .unwrap_or(2024);
        let setoff = compute_loss_setoff(
            CurrentYearHeadIncomes {
                fy_start_year,
                stcg_paise: cg.stcg_pre_budget_paise + cg.stcg_post_budget_paise,
                ltcg_paise: cg.ltcg_pre_budget_paise + cg.ltcg_post_budget_paise,
                speculative_paise: biz.speculative_net_pnl_paise,
                non_speculative_paise: biz.non_speculative_net_pnl_paise,
                current_fy_filed_within_sec_139_1: true,
            },
            &[],
        );
        let adv = estimate_advance_tax_and_interest(&AdvanceTaxInput {
            non_cg_tax_paise: 0,
            cg_tax_by_quarter_paise: [0, 0, 0, cg.total_cg_tax_paise],
            cg_tax_after_mar15_paise: 0,
            tds_tcs_credit_paise: 0,
            cumulative_paid_by_due_date_paise: [0, 0, 0, cg.total_cg_tax_paise],
            total_paid_by_mar31_paise: cg.total_cg_tax_paise,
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

        Ok(CaExportPackInput {
            pan_entity_id: ledger.pan_entity_id,
            pan_masked: ledger.pan_masked,
            fy_label: fy_label.to_owned(),
            version_num: version_override.unwrap_or_else(|| ledger.locked_version.max(1)),
            c10_rules_hash_hex: blake3::hash(b"truefill-c10-rules-v1").to_hex().to_string(),
            capital_gains: cg,
            business_trades: ledger.business_trades,
            business_expenses: ledger.expenses,
            business_summary: biz,
            setoff,
            advance_tax: adv,
            recon_diffs: ledger.recon_diffs,
        })
    }
}

/// Mounts all C21 Indian ITR Tax routes with the `50 MiB` S4 body-limit override on `import-csv`.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    TaxGatewayState: FromRef<S>,
{
    let import_router: OpenApiRouter<S> = OpenApiRouter::new()
        .routes(routes!(import_csv))
        .layer(DefaultBodyLimit::max(MAX_CSV_IMPORT_BYTES));

    OpenApiRouter::new()
        .merge(import_router)
        .routes(routes!(get_tax_summary))
        .routes(routes!(add_tax_expense))
        .routes(routes!(lock_fy))
        .routes(routes!(export_ca_pack))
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
        (status = 200, description = "CSV tradebook imported & reconciled", body = ImportCsvRespDto),
        (status = 413, description = "Payload exceeded 50 MiB limit", body = ErrorBody),
        (status = 422, description = "Invalid CSV schema or ISIN", body = ErrorBody)
    )
)]
async fn import_csv(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    Query(query): Query<ImportCsvQuery>,
    headers: HeaderMap,
    body_res: Result<Bytes, BytesRejection>,
) -> Response {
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

    let bytes = match body_res {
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
    let ledger = guard.entry(fy_label.clone()).or_default();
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

    for row in &report.imported_rows {
        if let Ok(out) = ledger.fifo.apply_fill(&row.fill) {
            ledger.disposals.extend(out.disposals);
            for missing in out.missing_opening_lots {
                ledger.recon_diffs.push(TaxReconDiff {
                    diff_id: Uuid::now_v7(),
                    pan_entity_id: missing.pan_entity_id,
                    fy_label: fy_label.clone(),
                    broker_id: missing.broker_id,
                    diff_kind: tf_tax::reconcile::ReconDiffKind::MissingOpeningLot,
                    delta_paise: 0,
                    details_json: serde_json::json!({
                        "isin": missing.isin,
                        "shortfall_qty": missing.shortfall_qty,
                    }),
                    resolved: false,
                });
            }
        }
    }
    ledger.recon_diffs.extend(report.diffs);

    (
        StatusCode::OK,
        Json(ImportCsvRespDto {
            fy_label,
            inserted: report.inserted,
            skipped_duplicates: report.skipped_duplicates,
            new_diffs: report.new_diffs,
        }),
    )
        .into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/tax/fy/{fy_label}/summary",
    tag = "Tax",
    params(("fy_label" = String, Path, description = "Financial year label")),
    responses((status = 200, description = "FY Indian tax summary", body = TaxFySummaryRespDto))
)]
async fn get_tax_summary(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
) -> Response {
    let pack = match state.build_pack_input(&fy_label, None) {
        Ok(p) => p,
        Err(resp) => return resp,
    };
    let locked_version = state
        .ledgers
        .read()
        .ok()
        .and_then(|g| g.get(&fy_label).map(|l| l.locked_version))
        .unwrap_or(0);
    let blocking = count_blocking_unresolved_diffs(&pack.recon_diffs);
    let alert_label = serde_json::to_value(pack.business_summary.sec_44ab_alert)
        .ok()
        .and_then(|v| v.as_str().map(ToOwned::to_owned))
        .unwrap_or_else(|| "CLEAR".to_owned());

    (
        StatusCode::OK,
        Json(TaxFySummaryRespDto {
            fy_label,
            pan_masked: pack.pan_masked,
            stcg_pre_budget_paise: pack.capital_gains.stcg_pre_budget_paise,
            stcg_post_budget_paise: pack.capital_gains.stcg_post_budget_paise,
            ltcg_pre_budget_paise: pack.capital_gains.ltcg_pre_budget_paise,
            ltcg_post_budget_paise: pack.capital_gains.ltcg_post_budget_paise,
            total_cg_tax_paise: pack.capital_gains.total_cg_tax_paise,
            total_icai_turnover_paise: pack.business_summary.total_icai_turnover_paise,
            tax_audit_required: pack.business_summary.tax_audit_required,
            sec_44ab_alert: alert_label,
            total_expenses_paise: pack.business_summary.total_expenses_deducted_paise,
            total_advance_tax_interest_paise: pack.advance_tax.total_interest_paise,
            blocking_unresolved_diffs: blocking,
            locked_version,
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
        (status = 422, description = "Invalid expense fields", body = ErrorBody)
    )
)]
async fn add_tax_expense(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
    Json(req): Json<AddTaxExpenseReqDto>,
) -> Response {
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
    let expense_id = Uuid::now_v7();
    if let Ok(mut g) = state.ledgers.write() {
        g.entry(fy_label.clone())
            .or_default()
            .expenses
            .push(BusinessExpense {
                category: req.category.clone(),
                amount_paise: req.amount_paise,
                incurred_date_ist: incurred,
                receipt_sha256: req.receipt_sha256,
                notes: req.notes,
            });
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
    let totp_code = headers
        .get("x-totp-code")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    let totp = match state.build_operator_totp() {
        Ok(t) => t,
        Err(e) => {
            return ErrorBody::new(StatusCode::INTERNAL_SERVER_ERROR, "ERR_INTERNAL", e, None)
                .into_response();
        }
    };
    if totp_code.len() != 6 || totp.check_current(totp_code).is_none() {
        return ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            ERR_TOTP_REQUIRED_OR_INVALID,
            "valid 6-digit X-TOTP-Code header required for FY lock",
            None,
        )
        .into_response();
    }

    let next_ver = {
        let g = match state.ledgers.read() {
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
        let ledger = g.get(&fy_label).cloned().unwrap_or_default();
        if let Err(err) = validate_fy_lock_preconditions(&ledger.recon_diffs) {
            return ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_TAX_UNRESOLVED_DIFFS,
                err.to_string(),
                None,
            )
            .into_response();
        }
        ledger.locked_version + 1
    };

    let pack_input = match state.build_pack_input(&fy_label, Some(next_ver)) {
        Ok(p) => p,
        Err(resp) => return resp,
    };
    let pack = match build_signed_ca_zip_pack(&pack_input, Some(&state.signing_key), true) {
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

    if let Ok(mut g) = state.ledgers.write() {
        let entry = g.entry(fy_label.clone()).or_default();
        entry.locked_version = next_ver;
        entry.last_manifest_sha256 = Some(pack.manifest.pack_digest_sha256_hex.clone());
    }

    let snapshot_id = Uuid::now_v7();
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_owned(),
            action: "tax.fy.lock".to_owned(),
            entity_type: "tax_fy_snapshots".to_owned(),
            entity_id: snapshot_id.to_string(),
            payload: serde_json::json!({
                "fy_label": fy_label,
                "version_num": next_ver,
                "manifest_sha256": pack.manifest.pack_digest_sha256_hex,
                "reason": req.reason,
            }),
        })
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
    get,
    path = "/api/v1/tax/fy/{fy_label}/export-pack",
    tag = "Tax",
    params(("fy_label" = String, Path, description = "Financial year label")),
    responses(
        (status = 200, description = "Signed 8-file CA ZIP pack", content_type = "application/zip")
    )
)]
async fn export_ca_pack(
    State(state): State<TaxGatewayState>,
    Path(fy_label): Path<String>,
) -> Response {
    let pack_input = match state.build_pack_input(&fy_label, None) {
        Ok(p) => p,
        Err(resp) => return resp,
    };
    let pack = match build_signed_ca_zip_pack(&pack_input, Some(&state.signing_key), false) {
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
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/zip"),
    );
    if let Ok(disp) = HeaderValue::from_str(&format!("attachment; filename=\"{}\"", pack.filename))
    {
        headers.insert(header::CONTENT_DISPOSITION, disp);
    }
    if let Ok(digest) = HeaderValue::from_str(&pack.manifest.pack_digest_sha256_hex) {
        headers.insert("x-truefill-manifest-sha256", digest);
    }

    (StatusCode::OK, headers, pack.zip_bytes).into_response()
}
