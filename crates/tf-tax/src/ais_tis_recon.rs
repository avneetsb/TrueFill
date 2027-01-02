//! Offline Income Tax Portal AIS/TIS JSON + Dividend Reconciliation Helper (`tf-p4-f10-t9`,
//! promoted, `ARCH-09` 100% float-free, strictly zero outbound tax-portal HTTP).

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::reconcile::{DIFF_THRESHOLD_PAISE, MAX_CSV_IMPORT_BYTES};

/// Errors raised when parsing or reconciling an offline uploaded ITD AIS/TIS JSON file.
#[derive(Debug, Error)]
pub enum AisTisError {
    /// Uploaded JSON exceeded `50 MiB`.
    #[error("ERR_PAYLOAD_TOO_LARGE: AIS/TIS JSON {size} bytes exceeds {limit} bytes")]
    PayloadTooLarge {
        /// Observed size.
        size: usize,
        /// Hard limit (`50 MiB`).
        limit: usize,
    },
    /// Invalid JSON or missing required schema fields.
    #[error("invalid AIS/TIS JSON schema: {0}")]
    InvalidSchema(String),
    /// Entity partition mismatch between uploaded file and selected `entity_id`.
    #[error("AIS/TIS FY '{actual_fy}' does not match expected FY '{expected_fy}'")]
    FyMismatch {
        /// Expected FY.
        expected_fy: String,
        /// Observed FY in JSON.
        actual_fy: String,
    },
}

/// One dividend entry parsed from offline ITD AIS/TIS JSON (exact integer paise).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AisDividendEntry {
    /// Issuer symbol or ISIN.
    pub isin_or_issuer: String,
    /// Payment date (`YYYY-MM-DD`).
    pub payment_date_ist: String,
    /// Gross dividend reported in AIS (paise).
    pub gross_dividend_paise: i64,
    /// TDS deducted under Sec 194 reported in AIS (paise).
    pub tds_deducted_paise: i64,
}

/// Offline ITD AIS/TIS JSON payload uploaded by the operator (strict schema, exact paise).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AisTisDocument {
    /// Schema version (must start with `"ITD_AIS_TIS_"`).
    pub schema_version: String,
    /// Financial year label (e.g. `"FY2024-25"`).
    pub fy_label: String,
    /// Masked PAN label (never raw PAN).
    pub masked_pan: String,
    /// Dividend entries reported in AIS.
    #[serde(default)]
    pub dividends: Vec<AisDividendEntry>,
    /// Reported equity STCG summary (paise).
    pub reported_stcg_paise: i64,
    /// Reported equity LTCG summary (paise).
    pub reported_ltcg_paise: i64,
    /// Reported total TDS credits (paise).
    pub reported_tds_total_paise: i64,
    /// Reported F&O / derivatives turnover summary (paise).
    pub reported_fno_turnover_paise: i64,
}

/// Entity-scoped TrueFill tax engine ledger summary compared against the uploaded AIS/TIS JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrueFillBookTotals {
    /// Owning PAN entity UUID.
    pub pan_entity_id: Uuid,
    /// FY label (`"FY2024-25"`).
    pub fy_label: String,
    /// Booked gross dividends (paise).
    pub booked_dividends_paise: i64,
    /// Booked equity STCG (paise).
    pub booked_stcg_paise: i64,
    /// Booked equity LTCG (paise).
    pub booked_ltcg_paise: i64,
    /// Booked TDS credits (paise).
    pub booked_tds_total_paise: i64,
    /// Booked ICAI F&O turnover (paise).
    pub booked_fno_turnover_paise: i64,
}

/// One human-reviewable reconciliation exception exceeding `±₹1.00` (`±100 paise`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AisTisExceptionRow {
    /// Owning PAN entity UUID.
    pub pan_entity_id: Uuid,
    /// Reconciled category (`DIVIDENDS`, `STCG_EQUITY`, `LTCG_EQUITY`, `TDS_CREDITS`, `FNO_TURNOVER`).
    pub category: String,
    /// Value reported in ITD AIS/TIS (paise).
    pub ais_reported_paise: i64,
    /// Value computed in TrueFill books (paise).
    pub truefill_booked_paise: i64,
    /// Signed variance `ais_reported - truefill_booked` (paise).
    pub delta_paise: i64,
    /// Human-readable guidance for CA review.
    pub review_note: String,
}

/// Full offline AIS/TIS reconciliation report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AisTisReconReport {
    /// Owning entity UUID.
    pub pan_entity_id: Uuid,
    /// Target FY label.
    pub fy_label: String,
    /// Total dividend entries parsed from AIS.
    pub dividend_entry_count: usize,
    /// Sum of AIS gross dividends (paise).
    pub ais_total_dividends_paise: i64,
    /// Sum of AIS dividend TDS (paise).
    pub ais_dividend_tds_paise: i64,
    /// Exceptions where `abs(delta_paise) > 100` (`> ₹1.00`).
    pub exceptions: Vec<AisTisExceptionRow>,
    /// True iff zero exceptions exceed the `±₹1.00` tolerance.
    pub reconciled_clean: bool,
}

/// Parses an offline uploaded AIS/TIS JSON byte slice (`<= 50 MiB`, strict schema check)
/// and reconciles dividends, STCG, LTCG, TDS credits, and F&O turnover against entity-scoped
/// TrueFill tax engine books with exact `i64` paise arithmetic and `±₹1.00` (`±100 paise`) tolerance.
///
/// # Errors
/// Returns [`AisTisError`] on oversized payload, invalid JSON/schema, or FY mismatch.
pub fn parse_and_reconcile_ais_tis_json(
    json_bytes: &[u8],
    books: &TrueFillBookTotals,
) -> Result<AisTisReconReport, AisTisError> {
    if json_bytes.is_empty() || json_bytes.len() > MAX_CSV_IMPORT_BYTES {
        return Err(AisTisError::PayloadTooLarge {
            size: json_bytes.len(),
            limit: MAX_CSV_IMPORT_BYTES,
        });
    }
    let json_text = std::str::from_utf8(json_bytes)
        .map_err(|e| AisTisError::InvalidSchema(format!("invalid UTF-8 JSON payload: {e}")))?;
    let trimmed = json_text.trim_start();
    if !trimmed.starts_with('{') {
        return Err(AisTisError::InvalidSchema(
            "expected JSON object root for AIS/TIS document".to_string(),
        ));
    }
    let doc: AisTisDocument =
        serde_json::from_str(trimmed).map_err(|e| AisTisError::InvalidSchema(e.to_string()))?;
    if !doc.schema_version.starts_with("ITD_AIS_TIS_") {
        return Err(AisTisError::InvalidSchema(format!(
            "unsupported schema_version '{}'; expected prefix 'ITD_AIS_TIS_'",
            doc.schema_version
        )));
    }
    if doc.fy_label != books.fy_label {
        return Err(AisTisError::FyMismatch {
            expected_fy: books.fy_label.clone(),
            actual_fy: doc.fy_label,
        });
    }

    let ais_dividends: i64 = doc
        .dividends
        .iter()
        .map(|d| d.gross_dividend_paise)
        .fold(0_i64, i64::saturating_add);
    let ais_div_tds: i64 = doc
        .dividends
        .iter()
        .map(|d| d.tds_deducted_paise)
        .fold(0_i64, i64::saturating_add);

    let checks: [(&str, i64, i64, &str); 5] = [
        (
            "DIVIDENDS",
            ais_dividends,
            books.booked_dividends_paise,
            "Verify corporate dividend bank credits & Sec 194 TDS in Form 26AS.",
        ),
        (
            "STCG_EQUITY",
            doc.reported_stcg_paise,
            books.booked_stcg_paise,
            "Check off-market demat transfers or missing broker CSV tradebooks.",
        ),
        (
            "LTCG_EQUITY",
            doc.reported_ltcg_paise,
            books.booked_ltcg_paise,
            "Verify Sec 112A Jan 31, 2018 grandfathering FMV and corporate-action lineage.",
        ),
        (
            "TDS_CREDITS",
            doc.reported_tds_total_paise,
            books.booked_tds_total_paise,
            "Reconcile TDS credits against Form 26AS before filing ITR-3.",
        ),
        (
            "FNO_TURNOVER",
            doc.reported_fno_turnover_paise,
            books.booked_fno_turnover_paise,
            "Compare 2022 revised ICAI absolute-profit turnover vs broker contract summary.",
        ),
    ];

    let mut exceptions = Vec::new();
    for (cat, ais_val, book_val, note) in checks {
        let delta = ais_val.saturating_sub(book_val);
        if delta.abs() > DIFF_THRESHOLD_PAISE {
            exceptions.push(AisTisExceptionRow {
                pan_entity_id: books.pan_entity_id,
                category: cat.to_owned(),
                ais_reported_paise: ais_val,
                truefill_booked_paise: book_val,
                delta_paise: delta,
                review_note: note.to_owned(),
            });
        }
    }

    Ok(AisTisReconReport {
        pan_entity_id: books.pan_entity_id,
        fy_label: books.fy_label.clone(),
        dividend_entry_count: doc.dividends.len(),
        ais_total_dividends_paise: ais_dividends,
        ais_dividend_tds_paise: ais_div_tds,
        reconciled_clean: exceptions.is_empty(),
        exceptions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ais_tis_offline_json_flags_gt_1_inr_variance_and_passes_within_tolerance() {
        let entity_id = Uuid::from_u128(1);
        let doc = AisTisDocument {
            schema_version: "ITD_AIS_TIS_V1".to_owned(),
            fy_label: "FY2024-25".to_owned(),
            masked_pan: "ABCDE****F".to_owned(),
            dividends: vec![
                AisDividendEntry {
                    isin_or_issuer: "INE002A01018".to_owned(),
                    payment_date_ist: "2024-08-20".to_owned(),
                    gross_dividend_paise: 150_000, // ₹1,500.00
                    tds_deducted_paise: 15_000,    // ₹150.00
                },
                AisDividendEntry {
                    isin_or_issuer: "INE467B01029".to_owned(),
                    payment_date_ist: "2024-11-12".to_owned(),
                    gross_dividend_paise: 250_000, // ₹2,500.00
                    tds_deducted_paise: 25_000,    // ₹250.00
                },
            ],
            reported_stcg_paise: 2_400_050, // ₹24,000.50 (+₹0.50 tolerance -> clean)
            reported_ltcg_paise: 5_000_000, // ₹50,000.00
            reported_tds_total_paise: 40_000, // ₹400.00
            reported_fno_turnover_paise: 900_000, // ₹9,000.00 (+₹200 diff -> flagged!)
        };
        let bytes = serde_json::to_vec(&doc).unwrap();

        let books = TrueFillBookTotals {
            pan_entity_id: entity_id,
            fy_label: "FY2024-25".to_owned(),
            booked_dividends_paise: 400_000,
            booked_stcg_paise: 2_400_000,
            booked_ltcg_paise: 5_000_000,
            booked_tds_total_paise: 40_000,
            booked_fno_turnover_paise: 880_000, // ₹200 variance > ₹1.00
        };

        let report = parse_and_reconcile_ais_tis_json(&bytes, &books).unwrap();
        assert_eq!(report.dividend_entry_count, 2);
        assert_eq!(report.ais_total_dividends_paise, 400_000);
        assert_eq!(report.ais_dividend_tds_paise, 40_000);
        assert!(!report.reconciled_clean);
        assert_eq!(report.exceptions.len(), 1);
        assert_eq!(report.exceptions[0].category, "FNO_TURNOVER");
        assert_eq!(report.exceptions[0].delta_paise, 20_000);

        // Matching within ±₹1.00 yields zero exceptions!
        let mut clean_books = books;
        clean_books.booked_fno_turnover_paise = 899_900; // ₹1.00 exact boundary
        let clean_report = parse_and_reconcile_ais_tis_json(&bytes, &clean_books).unwrap();
        assert!(clean_report.reconciled_clean);
        assert!(clean_report.exceptions.is_empty());
    }
}
