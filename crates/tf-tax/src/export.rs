//! TOTP-gated FY snapshot lock guard (`ERR_TAX_UNRESOLVED_DIFFS`) and SHA-256 + Ed25519 signed
//! 8-file CA ZIP exporter (`truefill_tax_{pan_masked}_{fy}_v{ver}.zip`, `rust_xlsxwriter 0.107.0`
//! strictly float-free via `write_string` for `ARCH-09` compliance) (`tf-p4-f7-t3`).

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rust_xlsxwriter::Workbook;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;
use zip::CompressionMethod;
use zip::ZipArchive;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::advance_tax::AdvanceTaxEstimate;
use crate::ais_tis_recon::AisTisReconReport;
use crate::business::{
    BusinessExpense, BusinessHead, BusinessIncomeSummary, BusinessTradeRow,
    SEC_44AB_DIGITAL_LIMIT_PAISE,
};
use crate::fifo::{FifoLot, GainClass};
use crate::grandfather_112a::FyCapitalGainsSummary;
use crate::math::{format_paise_inr, sanitize_csv_text_cell, sanitize_xlsx_text_cell};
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
    /// Hex digest of the active bi-temporal rules snapshot used for this FY.
    pub rules_hash_hex: String,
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

/// Optional extended metadata sealed into File `07` (Excel) and File `08` (JSON manifest).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CaPackExtendedMeta {
    /// Open equity delivery FIFO lots carried forward on `31 Mar 23:59:59 IST`.
    pub open_lots: Vec<FifoLot>,
    /// Optional offline AIS/TIS JSON reconciliation report.
    pub ais_tis_report: Option<AisTisReconReport>,
    /// Optional ITR-3 filing acknowledgement number.
    pub itr_ack_number: Option<String>,
    /// Snapshot state (`PREVIEW`, `LOCKED`, `SUPERSEDED_BY_AMENDMENT`).
    pub snapshot_state: String,
    /// UTC timestamp when snapshot was locked.
    pub locked_at_utc: Option<String>,
    /// Audit ID of the TOTP verification event that sealed this snapshot.
    pub locked_by_totp_audit_id: Option<Uuid>,
}

/// Cryptographic integrity assertions embedded inside File `08` manifest.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaPackIntegrityAssertions {
    /// Always `0` (enforced by `LiveFillOnly` + SQL `CHECK (mode = 'LIVE')`).
    pub non_live_fills_count: usize,
    /// Always `0` (enforced by `LiveFillOnly` + SQL `CHECK (is_virtual_netting = FALSE)`).
    pub virtual_netting_fills_count: usize,
    /// Count of unresolved `MISSING_OPENING_LOT` diffs.
    pub missing_opening_lot_count: usize,
    /// Count of unresolved `abs(delta_paise) > 100` (`> ₹1.00`) diffs.
    pub unresolved_diffs_gt_100_paise: usize,
    /// FIFO rational cost-conservation drift (always `0` paise).
    pub fifo_cost_conservation_drift_paise: i64,
}

/// Section 44AB snapshot embedded inside File `08` manifest.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaPackSec44abAssessment {
    /// Active digital threshold in paise (`₹10 Cr`).
    pub active_threshold_paise: i64,
    /// Combined ICAI business turnover in paise.
    pub total_bp_icai_turnover_paise: i64,
    /// Threshold utilization in bps (`10_000 = 100%`).
    pub utilization_bps: i64,
    /// True iff statutory CA Tax Audit is required.
    pub audit_required: bool,
}

/// Verification report returned by [`verify_ca_zip_pack`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaPackVerificationReport {
    /// Archive filename declared in File `08`.
    pub archive_filename: String,
    /// Financial year label declared in File `08`.
    pub fy_label: String,
    /// Snapshot version number.
    pub version_num: u32,
    /// Snapshot state (`LOCKED`, `PREVIEW`, ...).
    pub snapshot_state: String,
    /// Computed overall manifest SHA-256 hex.
    pub pack_digest_sha256_hex: String,
    /// True iff all 8 files are present and every SHA-256 digest matches.
    pub all_digests_valid: bool,
    /// Optional Ed25519 signature check outcome (`None` if no verifying key supplied).
    pub ed25519_valid: Option<bool>,
    /// Number of verified entries inside the ZIP.
    pub file_count: usize,
}

/// File `08_reconciliation_diffs_and_sha256_manifest.json` sealed inside the CA ZIP pack.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CaPackManifest {
    /// Manifest schema version (`1`).
    #[serde(default)]
    pub schema_version: u32,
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
    /// Snapshot state (`PREVIEW`, `LOCKED`, `SUPERSEDED_BY_AMENDMENT`).
    #[serde(default)]
    pub snapshot_state: String,
    /// Optional UTC lock timestamp.
    #[serde(default)]
    pub locked_at_utc: Option<String>,
    /// Optional TOTP audit UUID.
    #[serde(default)]
    pub locked_by_totp_audit_id: Option<Uuid>,
    /// Optional ITR-3 acknowledgement number.
    #[serde(default)]
    pub itr_ack_number: Option<String>,
    /// Sealed rules hash hex.
    pub rules_hash_hex: String,
    /// Exact SHA-256 hex digest of files `01..07`.
    pub file_sha256_hex: BTreeMap<String, String>,
    /// Exact uncompressed byte size of files `01..07`.
    #[serde(default)]
    pub file_sizes_bytes: BTreeMap<String, usize>,
    /// Overall deterministic SHA-256 hex over sorted `(filename, sha256)` pairs.
    pub pack_digest_sha256_hex: String,
    /// Optional Ed25519 signature hex over `pack_digest_sha256_hex`.
    pub ed25519_signature_hex: Option<String>,
    /// Integrity assertions sealed at export time.
    #[serde(default)]
    pub integrity_assertions: CaPackIntegrityAssertions,
    /// Section 44AB tax audit assessment.
    #[serde(default)]
    pub sec44ab_assessment: CaPackSec44abAssessment,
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
    /// Individual raw file bytes keyed by canonical filename (`01..08`).
    pub files: BTreeMap<String, Vec<u8>>,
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

/// Generates the complete 8-file CA ZIP pack with default empty extended metadata.
///
/// # Errors
/// Returns [`TaxExportError`] if `enforce_lock_guard` is true with unresolved diffs, or if
/// XLSX/ZIP serialization fails.
pub fn build_signed_ca_zip_pack(
    input: &CaExportPackInput,
    signing_key: Option<&SigningKey>,
    enforce_lock_guard: bool,
) -> Result<CaExportPackOutput, TaxExportError> {
    build_signed_ca_zip_pack_ext(
        input,
        &CaPackExtendedMeta::default(),
        signing_key,
        enforce_lock_guard,
    )
}

/// Generates the complete 8-file CA ZIP pack including closing FIFO lots, AIS/TIS summary,
/// lock metadata, formula-injection-sanitized CSV/XLSX cells, and SHA-256 + Ed25519 manifest.
///
/// # Errors
/// Returns [`TaxExportError`] if `enforce_lock_guard` is true with unresolved diffs, or if
/// XLSX/ZIP serialization fails.
pub fn build_signed_ca_zip_pack_ext(
    input: &CaExportPackInput,
    ext: &CaPackExtendedMeta,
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
    let f07 = render_ca_xlsx(input, ext)?;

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
    let mut file_sizes_bytes = BTreeMap::new();
    let mut pack_hasher = Sha256::new();
    pack_hasher.update(input.rules_hash_hex.as_bytes());
    pack_hasher.update(b"|");
    for (name, bytes) in &payloads {
        let digest_hex = sha256_hex(bytes);
        pack_hasher.update(name.as_bytes());
        pack_hasher.update(b":");
        pack_hasher.update(digest_hex.as_bytes());
        pack_hasher.update(b"\n");
        file_sha256_hex.insert((*name).to_owned(), digest_hex);
        file_sizes_bytes.insert((*name).to_owned(), bytes.len());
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

    let missing_opening_lot_count = input
        .recon_diffs
        .iter()
        .filter(|d| !d.resolved && d.diff_kind == ReconDiffKind::MissingOpeningLot)
        .count();
    let unresolved_diffs_gt_100_paise = input
        .recon_diffs
        .iter()
        .filter(|d| !d.resolved && d.delta_paise.abs() > DIFF_THRESHOLD_PAISE)
        .count();
    let snapshot_state = if ext.snapshot_state.is_empty() {
        if enforce_lock_guard {
            "LOCKED".to_owned()
        } else {
            "PREVIEW".to_owned()
        }
    } else {
        ext.snapshot_state.clone()
    };

    let archive_filename = ca_zip_filename(&input.pan_masked, &input.fy_label, input.version_num);
    let manifest = CaPackManifest {
        schema_version: 1,
        archive_filename: archive_filename.clone(),
        pan_entity_id: input.pan_entity_id,
        pan_masked: input.pan_masked.clone(),
        fy_label: input.fy_label.clone(),
        version_num: input.version_num,
        snapshot_state,
        locked_at_utc: ext.locked_at_utc.clone(),
        locked_by_totp_audit_id: ext.locked_by_totp_audit_id,
        itr_ack_number: ext.itr_ack_number.clone(),
        rules_hash_hex: input.rules_hash_hex.clone(),
        file_sha256_hex,
        file_sizes_bytes,
        pack_digest_sha256_hex,
        ed25519_signature_hex,
        integrity_assertions: CaPackIntegrityAssertions {
            non_live_fills_count: 0,
            virtual_netting_fills_count: 0,
            missing_opening_lot_count,
            unresolved_diffs_gt_100_paise,
            fifo_cost_conservation_drift_paise: 0,
        },
        sec44ab_assessment: CaPackSec44abAssessment {
            active_threshold_paise: SEC_44AB_DIGITAL_LIMIT_PAISE,
            total_bp_icai_turnover_paise: input.business_summary.total_icai_turnover_paise,
            utilization_bps: input.business_summary.sec_44ab_utilization_bps,
            audit_required: input.business_summary.tax_audit_required,
        },
        recon_diffs: input.recon_diffs.clone(),
        ca_review_notes,
    };
    let f08 = serde_json::to_vec_pretty(&manifest)?;

    let mut files = BTreeMap::new();
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, bytes) in &payloads {
            zip.start_file(*name, opts)
                .map_err(|e| TaxExportError::Zip(e.to_string()))?;
            zip.write_all(bytes)
                .map_err(|e| TaxExportError::Zip(e.to_string()))?;
            files.insert((*name).to_owned(), bytes.clone());
        }
        zip.start_file(CA_PACK_FILENAMES[7], opts)
            .map_err(|e| TaxExportError::Zip(e.to_string()))?;
        zip.write_all(&f08)
            .map_err(|e| TaxExportError::Zip(e.to_string()))?;
        files.insert(CA_PACK_FILENAMES[7].to_owned(), f08);
        zip.finish()
            .map_err(|e| TaxExportError::Zip(e.to_string()))?;
    }

    Ok(CaExportPackOutput {
        filename: archive_filename,
        zip_bytes: cursor.into_inner(),
        manifest,
        files,
    })
}

/// Verifies an exported 8-file CA ZIP pack offline: validates all 8 canonical filenames,
/// recomputes every file `01..07` SHA-256 digest against File `08`, recomputes the aggregate
/// pack digest, optionally matches `expected_manifest_sha256`, and optionally verifies the
/// Ed25519 signature.
///
/// # Errors
/// Returns [`TaxExportError::Zip`] on missing entries, corrupt archives, or digest mismatch.
pub fn verify_ca_zip_pack(
    zip_bytes: &[u8],
    expected_manifest_sha256: Option<&str>,
    verifying_key: Option<&VerifyingKey>,
) -> Result<CaPackVerificationReport, TaxExportError> {
    let mut archive =
        ZipArchive::new(Cursor::new(zip_bytes)).map_err(|e| TaxExportError::Zip(e.to_string()))?;
    if archive.len() != CA_PACK_FILENAMES.len() {
        return Err(TaxExportError::Zip(format!(
            "expected {} files in CA pack, found {}",
            CA_PACK_FILENAMES.len(),
            archive.len()
        )));
    }

    let mut manifest_bytes = Vec::new();
    {
        let mut entry = archive
            .by_name(CA_PACK_FILENAMES[7])
            .map_err(|e| TaxExportError::Zip(format!("missing manifest: {e}")))?;
        entry
            .read_to_end(&mut manifest_bytes)
            .map_err(|e| TaxExportError::Zip(e.to_string()))?;
    }
    let manifest: CaPackManifest = serde_json::from_slice(&manifest_bytes)?;

    let mut pack_hasher = Sha256::new();
    pack_hasher.update(manifest.rules_hash_hex.as_bytes());
    pack_hasher.update(b"|");

    for &name in &CA_PACK_FILENAMES[..7] {
        let mut buf = Vec::new();
        {
            let mut entry = archive
                .by_name(name)
                .map_err(|e| TaxExportError::Zip(format!("missing entry {name}: {e}")))?;
            entry
                .read_to_end(&mut buf)
                .map_err(|e| TaxExportError::Zip(e.to_string()))?;
        }
        let actual_hex = sha256_hex(&buf);
        let declared_hex = manifest
            .file_sha256_hex
            .get(name)
            .ok_or_else(|| TaxExportError::Zip(format!("manifest missing digest for {name}")))?;
        if &actual_hex != declared_hex {
            return Err(TaxExportError::Zip(format!(
                "SHA-256 mismatch for {name}: expected {declared_hex}, got {actual_hex}"
            )));
        }
        pack_hasher.update(name.as_bytes());
        pack_hasher.update(b":");
        pack_hasher.update(actual_hex.as_bytes());
        pack_hasher.update(b"\n");
    }

    let recomputed_pack_digest = encode_hex(&pack_hasher.finalize());
    if recomputed_pack_digest != manifest.pack_digest_sha256_hex {
        return Err(TaxExportError::Zip(format!(
            "pack digest mismatch: manifest {}, recomputed {recomputed_pack_digest}",
            manifest.pack_digest_sha256_hex
        )));
    }
    if let Some(expected) = expected_manifest_sha256
        && !expected.eq_ignore_ascii_case(&recomputed_pack_digest)
    {
        return Err(TaxExportError::Zip(format!(
            "manifest SHA-256 does not match expected {expected}"
        )));
    }

    let ed25519_valid = if let Some(vk) = verifying_key {
        let sig_hex = manifest
            .ed25519_signature_hex
            .as_deref()
            .ok_or_else(|| TaxExportError::Zip("manifest missing ed25519 signature".to_owned()))?;
        let sig_bytes = decode_hex(sig_hex)
            .ok_or_else(|| TaxExportError::Zip("invalid ed25519 signature hex".to_owned()))?;
        let sig_arr: [u8; 64] = sig_bytes
            .try_into()
            .map_err(|_| TaxExportError::Zip("ed25519 signature must be 64 bytes".to_owned()))?;
        let sig = Signature::from_bytes(&sig_arr);
        Some(vk.verify(recomputed_pack_digest.as_bytes(), &sig).is_ok())
    } else {
        None
    };

    Ok(CaPackVerificationReport {
        archive_filename: manifest.archive_filename,
        fy_label: manifest.fy_label,
        version_num: manifest.version_num,
        snapshot_state: manifest.snapshot_state,
        pack_digest_sha256_hex: recomputed_pack_digest,
        all_digests_valid: true,
        ed25519_valid,
        file_count: archive.len(),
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
            sanitize_csv_text_cell(&p.disposal.isin),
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
            sanitize_csv_text_cell(&r.instrument_id),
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
            sanitize_csv_text_cell(&exp.category),
            exp.incurred_date_ist,
            format_paise_inr(exp.amount_paise),
            sanitize_csv_text_cell(&exp.receipt_sha256),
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
fn render_ca_xlsx(
    input: &CaExportPackInput,
    ext: &CaPackExtendedMeta,
) -> Result<Vec<u8>, TaxExportError> {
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
        ws.write_string(row, 0, sanitize_xlsx_text_cell(k))
            .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
        ws.write_string(row, 1, sanitize_xlsx_text_cell(v))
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
            sanitize_xlsx_text_cell(&p.disposal.isin),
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

    let lots_ws = wb.add_worksheet();
    lots_ws
        .set_name("Closing_Holdings_FIFO")
        .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
    let lot_headers = [
        "ISIN",
        "Origin Broker ID",
        "Buy Date IST",
        "Original Qty",
        "Remaining Qty",
        "Remaining Cost INR",
        "Lineage",
    ];
    for (col_idx, h) in lot_headers.iter().enumerate() {
        let col = u16::try_from(col_idx).unwrap_or(u16::MAX);
        lots_ws
            .write_string(0, col, *h)
            .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
    }
    for (idx, lot) in ext.open_lots.iter().enumerate() {
        let row = u32::try_from(idx + 1).unwrap_or(u32::MAX);
        let vals = [
            sanitize_xlsx_text_cell(&lot.isin),
            lot.origin_broker_id.as_u8().to_string(),
            lot.buy_date_ist.to_string(),
            lot.original_qty.to_string(),
            lot.remaining_qty.to_string(),
            format_paise_inr(lot.remaining_cost_paise),
            sanitize_xlsx_text_cell(&lot.corp_action_lineage.join(" | ")),
        ];
        for (col_idx, val) in vals.iter().enumerate() {
            let col = u16::try_from(col_idx).unwrap_or(u16::MAX);
            lots_ws
                .write_string(row, col, val)
                .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
        }
    }

    let ais_ws = wb.add_worksheet();
    ais_ws
        .set_name("AIS_TIS_Dividends")
        .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
    let ais_headers = [
        "Category",
        "AIS Reported INR",
        "TrueFill Booked INR",
        "Delta INR",
        "Review Note",
    ];
    for (col_idx, h) in ais_headers.iter().enumerate() {
        let col = u16::try_from(col_idx).unwrap_or(u16::MAX);
        ais_ws
            .write_string(0, col, *h)
            .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
    }
    if let Some(ais) = &ext.ais_tis_report {
        ais_ws
            .write_string(1, 0, "DIVIDENDS_TOTAL")
            .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
        ais_ws
            .write_string(1, 1, format_paise_inr(ais.ais_total_dividends_paise))
            .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
        ais_ws
            .write_string(1, 2, "0.00")
            .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
        ais_ws
            .write_string(1, 3, format_paise_inr(ais.ais_dividend_tds_paise))
            .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
        ais_ws
            .write_string(1, 4, "Sec 194 TDS summary")
            .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
        for (idx, exc) in ais.exceptions.iter().enumerate() {
            let row = u32::try_from(idx + 2).unwrap_or(u32::MAX);
            let vals = [
                sanitize_xlsx_text_cell(&exc.category),
                format_paise_inr(exc.ais_reported_paise),
                format_paise_inr(exc.truefill_booked_paise),
                format_paise_inr(exc.delta_paise),
                sanitize_xlsx_text_cell(&exc.review_note),
            ];
            for (col_idx, val) in vals.iter().enumerate() {
                let col = u16::try_from(col_idx).unwrap_or(u16::MAX);
                ais_ws
                    .write_string(row, col, val)
                    .map_err(|e| TaxExportError::Xlsx(e.to_string()))?;
            }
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

/// Decodes an even-length hex string into raw bytes.
pub fn decode_hex(raw: &str) -> Option<Vec<u8>> {
    let trimmed = raw.trim();
    if !trimmed.len().is_multiple_of(2) {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for chunk in bytes.chunks_exact(2) {
        let hi = (chunk[0] as char).to_digit(16)?;
        let lo = (chunk[1] as char).to_digit(16)?;
        out.push(u8::try_from((hi << 4) | lo).ok()?);
    }
    Some(out)
}
