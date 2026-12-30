//! Pure-Rust automated exchange circular PDF draft extractor (`tf-p1-f13-t7`, former `RFC-C10-02`).
//!
//! Parses downloaded NSE/NFO/BSE/MCX PDF circulars offline within hard safety bounds
//! (`<= 25 MiB` file size, `<= 100` pages, zero arbitrary execution, zero external AI required).
//! Extracts structured candidate rule diffs (lot sizes, freeze quantities, STT/stamp/GST changes,
//! expiry shifts) strictly as `DRAFT_REVIEW` reports — NEVER auto-mutating active bi-temporal
//! contract, fee, or tax ledgers until human operator approval with TOTP/CSRF.

use std::io::Read;
use std::sync::OnceLock;

use chrono::NaiveDate;
use flate2::read::ZlibDecoder;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// Maximum accepted exchange circular PDF size (`25 MiB`).
pub const MAX_CIRCULAR_PDF_BYTES: usize = 25 * 1024 * 1024;
/// Maximum accepted PDF page count (`100` pages).
pub const MAX_CIRCULAR_PDF_PAGES: usize = 100;
/// Maximum decompressed text stream size per PDF (`8 MiB`) to defeat zlib bombs.
const MAX_DECOMPRESSED_STREAM_BYTES: usize = 8 * 1024 * 1024;

/// Errors emitted by [`extract_circular_pdf_drafts`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum CircularPdfError {
    /// Input does not begin with a valid `%PDF-` header.
    #[error("input is not a valid PDF document")]
    NotAPdf,
    /// File size exceeded `25 MiB`.
    #[error("circular PDF exceeds 25 MiB limit ({0} bytes)")]
    FileTooLarge(usize),
    /// Page count exceeded `100` pages.
    #[error("circular PDF exceeds 100 page limit ({0} pages)")]
    TooManyPages(usize),
    /// Stream decompression failed or exceeded safety ceiling.
    #[error("circular PDF FlateDecode stream error: {0}")]
    StreamError(String),
}

/// Rule category detected inside an exchange/SEBI circular PDF.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CircularRuleDomain {
    /// Index/stock/MCX contract lot size revision.
    LotSize,
    /// Exchange order freeze quantity revision.
    FreezeQty,
    /// Statutory STT / CTT / Stamp / GST rate revision.
    StatutoryTaxFee,
    /// Weekly or monthly expiry weekday realignment.
    ExpiryShift,
}

/// Mandatory review lifecycle state for extracted circular drafts (strictly human-gated).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CircularDraftStatus {
    /// Parked awaiting solo-operator review + TOTP/CSRF commit (default for all PDF extractions).
    DraftReview,
}

/// Structured candidate rule diff extracted from an exchange circular PDF.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CircularRuleDraftDiff {
    /// Rule domain detected.
    pub domain: CircularRuleDomain,
    /// Target symbol or statutory scope (e.g. `NIFTY`, `BANKNIFTY`, `STT_OPTIONS_SELL`).
    pub symbol_or_scope: String,
    /// Optional parsed effective date (`YYYY-MM-DD`).
    pub effective_date: Option<NaiveDate>,
    /// Previous value text as cited in the circular.
    pub old_value: String,
    /// Proposed new value text as cited in the circular.
    pub proposed_value: String,
    /// 1-indexed page number where the clause was matched.
    pub page_number: usize,
    /// 1-indexed line number within the extracted page text.
    pub line_number: usize,
    /// Confidence score in integer basis points (`0..=10_000`).
    pub confidence_bps: u16,
    /// Always `DraftReview` — extractor never auto-commits live ledgers.
    pub status: CircularDraftStatus,
}

/// Complete human-gated extraction report ready for `circular_impact_reports` persistence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CircularPdfExtractionReport {
    /// Source circular identifier / URL filename.
    pub source_ref: String,
    /// Canonical SHA-256 digest (`32 B`) of the raw PDF bytes.
    pub source_sha256: [u8; 32],
    /// Count of pages detected (`<= 100`).
    pub page_count: usize,
    /// Always `DraftReview` (`requires_human_approval == true`).
    pub status: CircularDraftStatus,
    /// Strictly `false` — extractor NEVER auto-mutates `bitemporal_*` ledgers.
    pub auto_mutated_live_ledger: bool,
    /// Candidate rule diffs extracted from the PDF.
    pub candidate_diffs: Vec<CircularRuleDraftDiff>,
}

fn find_subslice(haystack: &[u8], needle: &[u8], start: usize) -> Option<usize> {
    if needle.is_empty() || start >= haystack.len() {
        return None;
    }
    haystack[start..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|pos| start + pos)
}

fn count_pdf_pages(pdf: &[u8]) -> usize {
    // Count `/Type /Page` (excluding `/Type /Pages`) occurrences in bounded PDF bytes.
    let text = String::from_utf8_lossy(pdf);
    let mut pages = 0_usize;
    let mut search = text.as_ref();
    while let Some(idx) = search.find("/Type") {
        let rest = search[idx + 5..].trim_start();
        if rest.starts_with("/Page") && !rest.starts_with("/Pages") {
            pages += 1;
        }
        search = &search[idx + 5..];
    }
    pages.max(1)
}

/// Extract readable ASCII text literals from PDF content operators (`( ... ) Tj` and `[...] TJ`)
/// plus plain-text fallback lines across uncompressed and `FlateDecode` PDF streams.
fn extract_pdf_text_pages(pdf: &[u8]) -> Result<Vec<String>, CircularPdfError> {
    let mut chunks: Vec<String> = Vec::new();
    let mut pos = 0_usize;

    while let Some(s_start) = find_subslice(pdf, b"stream", pos) {
        let header_slice_start = s_start.saturating_sub(256);
        let header_ctx = String::from_utf8_lossy(&pdf[header_slice_start..s_start]);
        let is_flate = header_ctx.contains("FlateDecode");

        let mut body_start = s_start + 6;
        if pdf.get(body_start) == Some(&b'\r') {
            body_start += 1;
        }
        if pdf.get(body_start) == Some(&b'\n') {
            body_start += 1;
        }

        let Some(s_end) = find_subslice(pdf, b"endstream", body_start) else {
            break;
        };
        let raw_stream = &pdf[body_start..s_end];
        let decoded_bytes = if is_flate {
            let trimmed = raw_stream
                .strip_suffix(b"\r\n")
                .or_else(|| raw_stream.strip_suffix(b"\n"))
                .unwrap_or(raw_stream);
            let mut decoder = ZlibDecoder::new(trimmed);
            let mut out = Vec::new();
            let mut limited = (&mut decoder).take((MAX_DECOMPRESSED_STREAM_BYTES as u64) + 1);
            limited
                .read_to_end(&mut out)
                .map_err(|e| CircularPdfError::StreamError(e.to_string()))?;
            if out.len() > MAX_DECOMPRESSED_STREAM_BYTES {
                return Err(CircularPdfError::StreamError(
                    "decompressed stream exceeded 8 MiB safety ceiling".into(),
                ));
            }
            out
        } else {
            raw_stream.to_vec()
        };

        let text = extract_tj_literals(&decoded_bytes);
        if !text.trim().is_empty() {
            chunks.push(text);
        }
        pos = s_end + 9;
    }

    if chunks.is_empty() {
        let fallback = extract_tj_literals(pdf);
        chunks.push(fallback);
    }
    Ok(chunks)
}

fn extract_tj_literals(content: &[u8]) -> String {
    let mut lines = Vec::new();
    let mut i = 0_usize;
    let mut current = String::new();
    while i < content.len() {
        if content[i] == b'(' {
            i += 1;
            let mut depth = 1_usize;
            while i < content.len() && depth > 0 {
                let b = content[i];
                if b == b'\\' && i + 1 < content.len() {
                    i += 1;
                    match content[i] {
                        b'n' => current.push('\n'),
                        b'r' => {}
                        b't' => current.push(' '),
                        other => current.push(other as char),
                    }
                } else if b == b'(' {
                    depth += 1;
                    current.push('(');
                } else if b == b')' {
                    depth -= 1;
                    if depth > 0 {
                        current.push(')');
                    }
                } else if b.is_ascii_graphic() || b == b' ' {
                    current.push(b as char);
                }
                i += 1;
            }
            if !current.trim().is_empty() {
                lines.push(current.trim().to_string());
                current.clear();
            }
        } else {
            i += 1;
        }
    }
    lines.join("\n")
}

fn lot_size_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)\b([A-Z]{3,12})\s+lot\s*size\b.*?(\d+)\s*(?:to|->|revised to)\s*(\d+)")
            .unwrap_or_else(|_| unreachable!())
    })
}

fn freeze_qty_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)\b([A-Z]{3,12})\s+freeze\s*(?:qty|quantity)\b.*?(\d+)\s*(?:to|->|revised to)\s*(\d+)",
        )
        .unwrap_or_else(|_| unreachable!())
    })
}

fn tax_rate_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)\b(STT|CTT|STAMP|GST)\b.*?(\d+(?:\.\d+)?%)\s*(?:to|->|revised to)\s*(\d+(?:\.\d+)?%)",
        )
        .unwrap_or_else(|_| unreachable!())
    })
}

fn expiry_shift_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)\b(NIFTY|BANKNIFTY|SENSEX|FINNIFTY|NSE|BSE)\b.*?\bexpiry\b.*?\b(Monday|Tuesday|Wednesday|Thursday|Friday)\b\s*(?:to|->|shifted to)\s*\b(Monday|Tuesday|Wednesday|Thursday|Friday)\b",
        )
        .unwrap_or_else(|_| unreachable!())
    })
}

fn iso_date_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(20\d{2}-\d{2}-\d{2})\b").unwrap_or_else(|_| unreachable!()))
}

/// Extract structured `DRAFT_REVIEW` rule diffs from an exchange/SEBI circular PDF strictly
/// offline within `<= 25 MiB` / `<= 100` pages.
pub fn extract_circular_pdf_drafts(
    source_ref: &str,
    pdf_bytes: &[u8],
) -> Result<CircularPdfExtractionReport, CircularPdfError> {
    if pdf_bytes.len() > MAX_CIRCULAR_PDF_BYTES {
        return Err(CircularPdfError::FileTooLarge(pdf_bytes.len()));
    }
    if !pdf_bytes.starts_with(b"%PDF-") {
        return Err(CircularPdfError::NotAPdf);
    }
    let page_count = count_pdf_pages(pdf_bytes);
    if page_count > MAX_CIRCULAR_PDF_PAGES {
        return Err(CircularPdfError::TooManyPages(page_count));
    }

    let mut hasher = Sha256::new();
    hasher.update(pdf_bytes);
    let source_sha256: [u8; 32] = hasher.finalize().into();

    let pages = extract_pdf_text_pages(pdf_bytes)?;
    let mut diffs = Vec::new();
    let date_re = iso_date_regex();

    for (p_idx, page_text) in pages.iter().enumerate() {
        let page_number = p_idx + 1;
        let page_effective = date_re
            .captures(page_text)
            .and_then(|c| c.get(1))
            .and_then(|m| NaiveDate::parse_from_str(m.as_str(), "%Y-%m-%d").ok());

        for (l_idx, line) in page_text.lines().enumerate() {
            let line_number = l_idx + 1;
            let eff = date_re
                .captures(line)
                .and_then(|c| c.get(1))
                .and_then(|m| NaiveDate::parse_from_str(m.as_str(), "%Y-%m-%d").ok())
                .or(page_effective);

            if let Some(cap) = lot_size_regex().captures(line) {
                diffs.push(CircularRuleDraftDiff {
                    domain: CircularRuleDomain::LotSize,
                    symbol_or_scope: cap[1].to_ascii_uppercase(),
                    effective_date: eff,
                    old_value: cap[2].to_string(),
                    proposed_value: cap[3].to_string(),
                    page_number,
                    line_number,
                    confidence_bps: 9_200,
                    status: CircularDraftStatus::DraftReview,
                });
            }
            if let Some(cap) = freeze_qty_regex().captures(line) {
                diffs.push(CircularRuleDraftDiff {
                    domain: CircularRuleDomain::FreezeQty,
                    symbol_or_scope: cap[1].to_ascii_uppercase(),
                    effective_date: eff,
                    old_value: cap[2].to_string(),
                    proposed_value: cap[3].to_string(),
                    page_number,
                    line_number,
                    confidence_bps: 9_000,
                    status: CircularDraftStatus::DraftReview,
                });
            }
            if let Some(cap) = tax_rate_regex().captures(line) {
                diffs.push(CircularRuleDraftDiff {
                    domain: CircularRuleDomain::StatutoryTaxFee,
                    symbol_or_scope: cap[1].to_ascii_uppercase(),
                    effective_date: eff,
                    old_value: cap[2].to_string(),
                    proposed_value: cap[3].to_string(),
                    page_number,
                    line_number,
                    confidence_bps: 9_500,
                    status: CircularDraftStatus::DraftReview,
                });
            }
            if let Some(cap) = expiry_shift_regex().captures(line) {
                diffs.push(CircularRuleDraftDiff {
                    domain: CircularRuleDomain::ExpiryShift,
                    symbol_or_scope: cap[1].to_ascii_uppercase(),
                    effective_date: eff,
                    old_value: cap[2].to_string(),
                    proposed_value: cap[3].to_string(),
                    page_number,
                    line_number,
                    confidence_bps: 9_300,
                    status: CircularDraftStatus::DraftReview,
                });
            }
        }
    }

    Ok(CircularPdfExtractionReport {
        source_ref: source_ref.to_string(),
        source_sha256,
        page_count,
        status: CircularDraftStatus::DraftReview,
        auto_mutated_live_ledger: false,
        candidate_diffs: diffs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::ZlibEncoder;
    use std::io::Write;

    fn build_flate_pdf(lines: &[&str], page_markers: usize) -> Vec<u8> {
        let mut content = String::from("BT\n");
        for l in lines {
            content.push('(');
            content.push_str(l);
            content.push_str(") Tj\n");
        }
        content.push_str("ET\n");

        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
        enc.write_all(content.as_bytes()).expect("zlib write");
        let compressed = enc.finish().expect("zlib finish");

        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.7\n");
        for _ in 0..page_markers {
            pdf.extend_from_slice(b"1 0 obj << /Type /Page >> endobj\n");
        }
        pdf.extend_from_slice(b"2 0 obj << /Filter /FlateDecode >>\nstream\n");
        pdf.extend_from_slice(&compressed);
        pdf.extend_from_slice(b"\nendstream\nendobj\n%%EOF\n");
        pdf
    }

    #[test]
    fn extracts_flate_pdf_drafts_strictly_as_draft_review_and_enforces_bounds() {
        let pdf = build_flate_pdf(
            &[
                "NSE Circular 2026-11-01: NIFTY lot size revised from 75 to 65 effective 2026-11-01",
                "BANKNIFTY freeze quantity revised from 900 to 600 effective 2026-11-01",
                "Union Budget 2026 STT revised from 0.10% to 0.15% effective 2026-04-01",
                "NIFTY weekly expiry shifted from Thursday to Tuesday effective 2025-09-01",
            ],
            2,
        );

        let report = extract_circular_pdf_drafts("NSE/FAOP/65123.pdf", &pdf).expect("extract");
        assert_eq!(report.page_count, 2);
        assert_eq!(report.status, CircularDraftStatus::DraftReview);
        assert!(!report.auto_mutated_live_ledger);
        assert_eq!(report.candidate_diffs.len(), 4);
        assert_eq!(
            report.candidate_diffs[0].domain,
            CircularRuleDomain::LotSize
        );
        assert_eq!(report.candidate_diffs[0].symbol_or_scope, "NIFTY");
        assert_eq!(report.candidate_diffs[0].old_value, "75");
        assert_eq!(report.candidate_diffs[0].proposed_value, "65");
        assert_eq!(
            report.candidate_diffs[1].domain,
            CircularRuleDomain::FreezeQty
        );
        assert_eq!(
            report.candidate_diffs[2].domain,
            CircularRuleDomain::StatutoryTaxFee
        );
        assert_eq!(
            report.candidate_diffs[3].domain,
            CircularRuleDomain::ExpiryShift
        );
        assert!(
            report
                .candidate_diffs
                .iter()
                .all(|d| d.status == CircularDraftStatus::DraftReview)
        );

        // Enforce non-PDF rejection, >100 page rejection, and >25 MiB rejection.
        assert_eq!(
            extract_circular_pdf_drafts("bad.txt", b"not a pdf"),
            Err(CircularPdfError::NotAPdf)
        );
        let too_many = build_flate_pdf(&["hello"], 101);
        assert_eq!(
            extract_circular_pdf_drafts("big_pages.pdf", &too_many),
            Err(CircularPdfError::TooManyPages(101))
        );
        let oversized = vec![b'0'; MAX_CIRCULAR_PDF_BYTES + 1];
        assert!(matches!(
            extract_circular_pdf_drafts("huge.pdf", &oversized),
            Err(CircularPdfError::FileTooLarge(_))
        ));
    }
}
