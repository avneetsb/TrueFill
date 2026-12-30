//! TOTP-gated FY snapshot lock guard (`ERR_TAX_UNRESOLVED_DIFFS`) and SHA-256 + Ed25519 signed
//! 8-file CA ZIP exporter (`truefill_tax_{pan_masked}_{fy}_v{ver}.zip`, `rust_xlsxwriter 0.107.0`
//! strictly float-free via `write_string` for `ARCH-09` compliance) (`tf-p4-f7-t3`).

use std::collections::BTreeMap;
use std::io::{Cursor, Write};

use ed25519_dalek::{Signer, SigningKey};
use rust_xlsxwriter::Workbook;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;
use zip::CompressionMethod;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::advance_tax::AdvanceTaxEstimate;
use crate::business::{BusinessExpense, BusinessHead, BusinessIncomeSummary, BusinessTradeRow};
use crate::fifo::GainClass;
use crate::grandfather_112a::FyCapitalGainsSummary;
use crate::math::format_paise_inr;
use crate::reconcile::{DIFF_THRESHOLD_PAISE, ReconDiffKind, TaxReconDiff};
use crate::setoff::SetOffResult;

/// RFC 7807 error code returned when FY lock is blocked by unresolved diffs (`HTTP 409`).
pub const ERR_TAX_UNRESOLVED_DIFFS: &str = "ERR_TAX_UNRESOLVED_DIFFS";

/// Canonical 8-file names inside `truefill_tax_{pan_masked}_{fy}_v{ver}.zip`.
pub const CA_PACK_FILENAMES: [&str; 8] = [
    "01_equity_delivery_stcg_111a.csv",
    "02_equity_delivery_ltcg_112a.csv",
    "03_business_speculative_intraday.csv",
    "04_business_non_speculative_fno_mcx.csv",
    "05_business_expenses_and_icai_44ab.csv",
    "06_loss_setoff_and_advance_tax_234bc.csv",
    "07_truefill_ca_schedules_workbook.xlsx",
    "08_reconciliation_diffs_and_sha256_manifest.json",
];

/// Errors raised when locking an FY snapshot or exporting the 8-file CA ZIP pack.
#[derive(Debug, Error)]
pub enum TaxExportError {
    /// FY lock blocked because unresolved `MISSING_OPENING_LOT` or `> ₹1.00` diffs remain.
    #[error(
        "ERR_TAX_UNRESOLVED_DIFFS: {unresolved_count} blocking reconciliation diff(s) prevent FY lock"
    )]
    UnresolvedDiffs {
        /// Number of blocking unresolved diffs.
        unresolved_count: usize,
    },
    /// Excel workbook generation failed.
    #[error("xlsx export error: {0}")]
    Xlsx(String),
    /// ZIP archive writing failed.
    #[error("zip export error: {0}")]
    Zip(String),
    /// JSON serialization failed.
    #[error("manifest json error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Full input bundle required to lock an FY and assemble the 8-file CA ZIP pack.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CaExportPackInput {
    /// Owning PAN entity UUID.
    pub pan_entity_id: Uuid,
    /// `SCRUB-08` masked PAN (`"ABCDE****F"` — zero raw PAN).
    pub pan_masked: String,
    /// Financial year label (`"FY2024-25"`).
    pub fy_label: String,
    /// Monotonic lock version (`>= 1`).
    pub version_num: u32,
    /// Hex digest of the active C10 bi-temporal rules snapshot used for this FY.
    pub c10_rules_hash_hex: String,
    /// Schedule CG & 112A summary.
    pub capital_gains: FyCapitalGainsSummary,
    /// Closed business-income trade rows.
    pub business_trades: Vec<BusinessTradeRow>,
    /// Deductible business expenses.
    pub business_expenses: Vec<BusinessExpense>,
    /// Aggregate Business Income & ICAI Sec 44AB summary.
    pub business_summary: BusinessIncomeSummary,
    /// Loss set-off & carry-forward result.
    pub setoff: SetOffResult,
    /// Advance tax & Sec 234B/234C estimate.
    pub advance_tax: AdvanceTaxEstimate,
    /// Reconciliation diffs for this FY.
    pub recon_diffs: Vec<TaxReconDiff>,
}

/// File `08_reconciliation_diffs_and_sha256_manifest.json` sealed inside the CA ZIP pack.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CaPackManifest {
    /// Canonical archive filename (`truefill_tax_{pan_masked}_{fy}_v{ver}.zip`).
    pub archive_filename: String,
    /// Owning entity UUID.
    pub pan_entity_id: Uuid,
    /// Masked PAN label (never raw PAN).
    pub pan_masked: String,
    /// FY label (`"FY2024-25"`).
    pub fy_label: String,
    /// Snapshot version number.
    pub version_num: u32,
    /// Sealed C10 rules hash hex.
    pub c10_rules_hash_hex: String,
    /// Exact SHA-256 hex digest of files `01..07`.
    pub file_sha256_hex: BTreeMap<String, String>,
    /// Overall deterministic SHA-256 hex over sorted `(filename, sha256)` pairs.
    pub pack_digest_sha256_hex: String,
    /// Optional Ed25519 signature hex over `pack_digest_sha256_hex`.
    pub ed25519_signature_hex: Option<String>,
    /// Reconciliation diffs included for CA transparency.
    pub recon_diffs: Vec<TaxReconDiff>,
    /// Optional CA review note for mid-FY Budget 2024 Sec 112A allocation variance.
    pub ca_review_notes: Vec<String>,
}

/// Result of locking an FY and building the signed 8-file CA ZIP pack.
#[derive(Clone, Debug)]
pub struct CaExportPackOutput {
    /// Canonical ZIP filename (`truefill_tax_{pan_masked}_{fy}_v{ver}.zip`).
    pub filename: String,
    /// Raw ZIP bytes ready for HTTP download (`application/zip`).
    pub zip_bytes: Vec<u8>,
    /// Parsed manifest sealed in `08_reconciliation_diffs_and_sha256_manifest.json`.
    pub manifest: CaPackManifest,
}

/// Returns count of unresolved blocking diffs (`MISSING_OPENING_LOT` or `abs(delta_paise) > 100`).
#[must_use]
pub fn count_blocking_unresolved_diffs(diffs: &[TaxReconDiff]) -> usize {
    diffs
        .iter()
        .filter(|d| {
            !d.resolved
                && (d.diff_kind == ReconDiffKind::MissingOpeningLot
                    || d.delta_paise.abs() > DIFF_THRESHOLD_PAISE
                    || d.diff_kind == ReconDiffKind::CorpActionMismatch)
        })
        .count()
}

/// Validates FY lock preconditions, blocking with [`TaxExportError::UnresolvedDiffs`]
/// (`ERR_TAX_UNRESOLVED_DIFFS`) if any blocking diff remains unresolved.
///
/// # Errors
/// Returns [`TaxExportError::UnresolvedDiffs`] when unresolved blocking diffs exist.
pub fn validate_fy_lock_preconditions(diffs: &[TaxReconDiff]) -> Result<(), TaxExportError> {
    let blocking = count_blocking_unresolved_diffs(diffs);
    if blocking > 0 {
        return Err(TaxExportError::UnresolvedDiffs {
            unresolved_count: blocking,
        });
    }
    Ok(())
}

/// Formats canonical CA ZIP filename (`truefill_tax_{pan_masked}_{fy}_v{ver}.zip`).
#[must_use]
pub fn ca_zip_filename(pan_masked: &str, fy_label: &str, version_num: u32) -> String {
    let clean_pan: String = pan_masked
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { 'X' })
        .collect();
    format!("truefill_tax_{clean_pan}_{fy_label}_v{version_num}.zip")
}

/// Generates the complete 8-file CA ZIP pack (files `01..06` UTF-8 RFC 4180 CRLF CSV,
/// `07` formatted Excel workbook via `rust_xlsxwriter`, and `08` SHA-256 + Ed25519 manifest).
///
/// # Errors
/// Returns [`TaxExportError`] if `enforce_lock_guard` is true with unresolved diffs, or if
/// XLSX/ZIP serialization fails.
pub fn build_signed_ca_zip_pack(
    input: &CaExportPackInput,
    signing_key: Option<&SigningKey>,
    enforce_lock_guard: bool,
) -> Result<CaExportPackOutput, TaxExportError> {
    if enforce_lock_guard {
        validate_fy_lock_preconditions(&input.recon_diffs)?;
    }

    let f01 = render_cg_csv(&input.capital_gains, GainClass::Stcg111a);
    let f02 = render_cg_csv(&input.capital_gains, GainClass::Ltcg112a);
    let f03 = render_business_csv(&input.business_trades, BusinessHead::SpeculativeIntraday);
    let f04 = render_business_csv(&input.business_trades, BusinessHead::NonSpeculativeFnoMcx);
    let f05 = render_expenses_and_44ab_csv(&input.business_expenses, &input.business_summary);
    let f06 = render_setoff_and_advance_tax_csv(&input.setoff, &input.advance_tax);
    let f07 = render_ca_xlsx(input)?;

    let payloads: [(&str, Vec<u8>); 7] = [
        (CA_PACK_FILENAMES[0], f01.into_bytes()),
        (CA_PACK_FILENAMES[1], f02.into_bytes()),
        (CA_PACK_FILENAMES[2], f03.into_bytes()),
        (CA_PACK_FILENAMES[3], f04.into_bytes()),
        (CA_PACK_FILENAMES[4], f05.into_bytes()),
        (CA_PACK_FILENAMES[5], f06.into_bytes()),
        (CA_PACK_FILENAMES[6], f07),
    ];

    let mut file_sha256_hex = BTreeMap::new();
    let mut pack_hasher = Sha256::new();
    pack_hasher.update(input.c10_rules_hash_hex.as_bytes());
    pack_hasher.update(b"|");
    for (name, bytes) in &payloads {
        let digest_hex = sha256_hex(bytes);
        pack_hasher.update(name.as_bytes());
        pack_hasher.update(b":");
        pack_hasher.update(digest_hex.as_bytes());
        pack_hasher.update(b"\n");
        file_sha256_hex.insert((*name).to_owned(), digest_hex);
    }
    let pack_digest_sha256_hex = encode_hex(&pack_hasher.finalize());
    let ed25519_signature_hex = signing_key.map(|sk| {
        let sig = sk.sign(pack_digest_sha256_hex.as_bytes());
        encode_hex(&sig.to_bytes())
    });

    let mut ca_review_notes = Vec::new();
    if let Some(note) = &input.capital_gains.chronological_ca_variance_note {
        ca_review_notes.push(note.clone());
    }
    if input.business_summary.tax_audit_required {
        ca_review_notes.push(
            "Section 44AB Tax Audit Flagged: CA audit report (Form 3CB/3CD) required.".to_owned(),
        );
    }

    let archive_filename = ca_zip_filename(&input.pan_masked, &input.fy_label, input.version_num);
    let manifest = CaPackManifest {
        archive_filename: archive_filename.clone(),
        pan_entity_id: input.pan_entity_id,
        pan_masked: input.pan_masked.clone(),
        fy_label: input.fy_label.clone(),
        version_num: input.version_num,
        c10_rules_hash_hex: input.c10_rules_hash_hex.clone(),
        file_sha256_hex,
        pack_digest_sha256_hex,
        ed25519_signature_hex,
        recon_diffs: input.recon_diffs.clone(),
        ca_review_notes,
    };
    let f08 = serde_json::to_vec_pretty(&manifest)?;

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, bytes) in &payloads {
            zip.start_file(*name, opts)
                .map_err(|e| TaxExportError::Zip(e.to_string()))?;
            zip.write_all(bytes)
                .map_err(|e| TaxExportError::Zip(e.to_string()))?;
        }
        zip.start_file(CA_PACK_FILENAMES[7], opts)
            .map_err(|e| TaxExportError::Zip(e.to_string()))?;
        zip.write_all(&f08)
            .map_err(|e| TaxExportError::Zip(e.to_string()))?;
        zip.finish()
            .map_err(|e| TaxExportError::Zip(e.to_string()))?;
    }

    Ok(CaExportPackOutput {
        filename: archive_filename,
        zip_bytes: cursor.into_inner(),
        manifest,
    })
}

fn render_cg_csv(cg: &FyCapitalGainsSummary, class: GainClass) -> String {
    let mut out = String::from(
        "isin,buy_date_ist,sell_date_ist,qty,holding_days,sale_value_inr,effective_cost_inr,transfer_exp_excl_stt_inr,net_gain_inr,applied_rate_bps,grandfathered\r\n",
    );
    for p in &cg.priced_disposals {
        if p.disposal.gain_class != class {
            continue;
        }
        let line = format!(
            "{},{},{},{},{},{},{},{},{},{},{}\r\n",
            p.disposal.isin,
            p.disposal.buy_date_ist,
            p.disposal.sell_date_ist,
            p.disposal.matched_qty,
            p.disposal.holding_days,
            format_paise_inr(p.disposal.sale_value_paise),
            format_paise_inr(p.effective_cost_basis_paise),
            format_paise_inr(p.disposal.transfer_exp_excl_stt_paise),
            format_paise_inr(p.net_gain_paise),
            p.applied_rate_bps,
            p.grandfathered_applied,
        );
        out.push_str(&line);
    }
    out
}

fn render_business_csv(rows: &[BusinessTradeRow], head: BusinessHead) -> String {
    let mut out = String::from(
        "instrument_id,close_date_ist,gross_pnl_inr,stt_ctt_deducted_inr,other_charges_inr,itm_physical_delivery\r\n",
    );
    for r in rows {
        if r.business_head != head {
            continue;
        }
        let line = format!(
            "{},{},{},{},{},{}\r\n",
            r.instrument_id,
            r.close_date_ist,
            format_paise_inr(r.gross_pnl_paise),
            format_paise_inr(r.stt_ctt_paise),
            format_paise_inr(r.other_charges_paise),
            r.is_itm_physical_delivery,
        );
        out.push_str(&line);
    }
    out
}

fn render_expenses_and_44ab_csv(
    expenses: &[BusinessExpense],
    summary: &BusinessIncomeSummary,
) -> String {
    let mut out = String::from("kind,category_or_metric,date_or_flag,amount_inr,reference\r\n");
    out.push_str(&format!(
        "SUMMARY,TOTAL_ICAI_TURNOVER,{},{},UTIL_BPS={}\r\n",
        summary.tax_audit_required,
        format_paise_inr(summary.total_icai_turnover_paise),
        summary.sec_44ab_utilization_bps,
    ));
    out.push_str(&format!(
        "SUMMARY,TOTAL_STT_DEDUCTED_36_1_XV,true,{},NON_SPEC_NET={}\r\n",
        format_paise_inr(summary.total_stt_deducted_paise),
        format_paise_inr(summary.non_speculative_net_pnl_paise),
    ));
    for exp in expenses {
        out.push_str(&format!(
            "EXPENSE,{},{},{},{}\r\n",
            exp.category,
            exp.incurred_date_ist,
            format_paise_inr(exp.amount_paise),
            exp.receipt_sha256,
        ));
    }
    out
}

fn render_setoff_and_advance_tax_csv(setoff: &SetOffResult, adv: &AdvanceTaxEstimate) -> String {
    let mut out = String::from("section,metric,amount_inr,notes\r\n");
    out.push_str(&format!(
        "SETOFF,TAXABLE_STCG,{},post_setoff\r\n",
        format_paise_inr(setoff.taxable_stcg_paise),
    ));
    out.push_str(&format!(
        "SETOFF,TAXABLE_LTCG,{},post_setoff\r\n",
        format_paise_inr(setoff.taxable_ltcg_paise),
    ));
    out.push_str(&format!(
        "SETOFF,TAXABLE_SPECULATIVE,{},post_setoff\r\n",
        format_paise_inr(setoff.taxable_speculative_paise),
    ));
    out.push_str(&format!(
        "SETOFF,TAXABLE_NON_SPECULATIVE,{},post_setoff\r\n",
        format_paise_inr(setoff.taxable_non_speculative_paise),
    ));
    out.push_str(&format!(
        "SETOFF,LAPSED_LOSS,{},expired_or_belated_139_1\r\n",
        format_paise_inr(setoff.lapsed_loss_paise),
    ));
    out.push_str(&format!(
        "ADVANCE_TAX,NET_ASSESSED_TAX,{},applicable={}\r\n",
        format_paise_inr(adv.net_assessed_tax_paise),
        adv.advance_tax_applicable,
    ));
    out.push_str(&format!(
        "ADVANCE_TAX,SEC_234B_INTEREST,{},default_interest\r\n",
        format_paise_inr(adv.sec_234b_interest_paise),
    ));
    out.push_str(&format!(
        "ADVANCE_TAX,SEC_234C_INTEREST,{},deferment_interest\r\n",
        format_paise_inr(adv.total_sec_234c_interest_paise),
    ));
    out
}

/// Renders a formatted multi-sheet Excel workbook strictly using `write_string` so `ARCH-09`
/// float-free exact integer verification passes with zero `f32`/`f64` types or literals!
fn render_ca_xlsx(input: &CaExportPackInput) -> Result<Vec<u8>, TaxExportError> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name("Summary")
        .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;

    let summary_rows: [(&str, String); 11] = [
        ("FY Label", input.fy_label.clone()),
        ("Masked PAN", input.pan_masked.clone()),
        ("Version", input.version_num.to_string()),
        (
            "STCG Pre-Budget (INR)",
            format_paise_inr(input.capital_gains.stcg_pre_budget_paise),
        ),
        (
            "STCG Post-Budget (INR)",
            format_paise_inr(input.capital_gains.stcg_post_budget_paise),
        ),
        (
            "LTCG Pre-Budget (INR)",
            format_paise_inr(input.capital_gains.ltcg_pre_budget_paise),
        ),
        (
            "LTCG Post-Budget (INR)",
            format_paise_inr(input.capital_gains.ltcg_post_budget_paise),
        ),
        (
            "Total CG Tax Incl Surcharge & Cess (INR)",
            format_paise_inr(input.capital_gains.total_cg_tax_paise),
        ),
        (
            "Total ICAI Turnover (INR)",
            format_paise_inr(input.business_summary.total_icai_turnover_paise),
        ),
        (
            "Sec 44AB Audit Required",
            input.business_summary.tax_audit_required.to_string(),
        ),
        (
            "Total Sec 234B+234C Interest (INR)",
            format_paise_inr(input.advance_tax.total_interest_paise),
        ),
    ];

    ws.write_string(0, 0, "Metric")
        .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
    ws.write_string(0, 1, "Exact INR / Value")
        .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
    for (idx, (k, v)) in summary_rows.iter().enumerate() {
        let row = u32::try_from(idx + 1).unwrap_or(u32::MAX);
        ws.write_string(row, 0, *k)
            .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
        ws.write_string(row, 1, v)
            .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
    }

    let cg_ws = wb.add_worksheet();
    cg_ws
        .set_name("Schedule_CG_112A")
        .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
    let headers = [
        "ISIN",
        "Class",
        "Buy Date",
        "Sell Date",
        "Qty",
        "Sale INR",
        "Cost INR",
        "Net Gain INR",
        "Rate BPS",
    ];
    for (col_idx, h) in headers.iter().enumerate() {
        let col = u16::try_from(col_idx).unwrap_or(u16::MAX);
        cg_ws
            .write_string(0, col, *h)
            .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
    }
    for (idx, p) in input.capital_gains.priced_disposals.iter().enumerate() {
        let row = u32::try_from(idx + 1).unwrap_or(u32::MAX);
        let class_str = match p.disposal.gain_class {
            GainClass::Stcg111a => "STCG_111A",
            GainClass::Ltcg112a => "LTCG_112A",
        };
        let vals = [
            p.disposal.isin.clone(),
            class_str.to_owned(),
            p.disposal.buy_date_ist.to_string(),
            p.disposal.sell_date_ist.to_string(),
            p.disposal.matched_qty.to_string(),
            format_paise_inr(p.disposal.sale_value_paise),
            format_paise_inr(p.effective_cost_basis_paise),
            format_paise_inr(p.net_gain_paise),
            p.applied_rate_bps.to_string(),
        ];
        for (col_idx, val) in vals.iter().enumerate() {
            let col = u16::try_from(col_idx).unwrap_or(u16::MAX);
            cg_ws
                .write_string(row, col, val)
                .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
        }
    }

    wb.save_to_buffer()
        .map_err(|e| TaxExportError::Xlsx(e.to_string()))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    encode_hex(&h.finalize())
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}
