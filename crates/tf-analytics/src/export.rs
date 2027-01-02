//! Deterministic read-only JSON / RFC-4180 CSV audit report generator with BLAKE3 digest
//! and CSV formula-injection neutralization via `app-io`.

use app_io::encode_csv;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::dto::ReadinessSnapshot;
use crate::error::AnalyticsError;

/// Supported audit report serialization formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    /// Structured JSON report.
    Json,
    /// Formula-safe RFC-4180 CSV spreadsheet.
    Csv,
}

impl ExportFormat {
    /// Parse a case-insensitive export format string (`json` or `csv`).
    pub fn parse(raw: &str) -> Result<Self, AnalyticsError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "json" => Ok(Self::Json),
            "csv" => Ok(Self::Csv),
            other => Err(AnalyticsError::InvalidExport(format!(
                "unsupported export format '{other}' (expected json or csv)"
            ))),
        }
    }

    /// Lowercase format name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Csv => "csv",
        }
    }
}

/// Optional gap row included in exported audit reports.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportGapRow {
    /// Gap identifier.
    pub gap_id: String,
    /// Trading date (`YYYY-MM-DD`).
    pub trade_date: String,
    /// Symbol display identifier.
    pub symbol: String,
    /// Gap classification label.
    pub gap_kind: String,
    /// Severity (`P0`, `P1`, `P2`, `INFO`).
    pub severity: String,
    /// Current lifecycle status.
    pub status: String,
}

/// Optional per-symbol coverage row included in exported audit reports.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportCoverageRow {
    /// Trading date (`YYYY-MM-DD`).
    pub trade_date: String,
    /// Symbol display identifier.
    pub symbol: String,
    /// Integer coverage ratio in bps (`0..=10_000`).
    pub coverage_bps: u16,
    /// Compressed bytes on disk.
    pub bytes_compressed: u64,
}

/// Options controlling which sections are included in the generated audit report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportReportOptions<'a> {
    /// Target format (`json` or `csv`).
    pub format: ExportFormat,
    /// Human-readable window label (e.g. `Last 90 Days`, `Full FY`).
    pub window_label: &'a str,
    /// Generation timestamp (UTC).
    pub generated_at: DateTime<Utc>,
    /// Include 4-stage readiness evaluations.
    pub include_readiness: bool,
    /// Include open & resolved gap log rows.
    pub include_gaps: bool,
    /// Include daily coverage rows.
    pub include_coverage: bool,
}

/// Built deterministic audit report paired with its BLAKE3 content digest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuiltAuditReport {
    /// Format (`json` or `csv`).
    pub format: String,
    /// Suggested download filename.
    pub filename: String,
    /// Window label embedded in metadata.
    pub window_label: String,
    /// Generation timestamp (RFC-3339).
    pub generated_at: String,
    /// Total exported data rows.
    pub row_count: usize,
    /// Lowercase hex BLAKE3 digest of `content`.
    pub report_blake3_hex: String,
    /// Serialized report content (zero formula-injection risk in CSV mode).
    pub content: String,
}

/// Build a deterministic JSON or CSV audit report signed with a BLAKE3 content digest.
pub fn build_audit_report(
    opts: &ExportReportOptions<'_>,
    stages: &[ReadinessSnapshot],
    gaps: &[ExportGapRow],
    coverage: &[ExportCoverageRow],
) -> Result<BuiltAuditReport, AnalyticsError> {
    let inc_stages = if opts.include_readiness { stages } else { &[] };
    let inc_gaps = if opts.include_gaps { gaps } else { &[] };
    let inc_cov = if opts.include_coverage { coverage } else { &[] };
    let row_count = inc_stages.len() + inc_gaps.len() + inc_cov.len();

    let (filename, content) = match opts.format {
        ExportFormat::Json => {
            let payload = serde_json::json!({
                "report_version": "TF-ANALYTICS-EXPORT-V1",
                "window_label": opts.window_label,
                "generated_at": opts.generated_at.to_rfc3339(),
                "stages": inc_stages,
                "gaps": inc_gaps,
                "coverage": inc_cov,
            });
            let text = serde_json::to_string_pretty(&payload)
                .map_err(|e| AnalyticsError::InvalidExport(e.to_string()))?;
            ("truefill-data-readiness-report.json".to_string(), text)
        }
        ExportFormat::Csv => {
            let headers = vec![
                "section".to_string(),
                "id_or_stage".to_string(),
                "date_or_verdict".to_string(),
                "metric_bps_or_severity".to_string(),
                "detail".to_string(),
            ];
            let mut rows = Vec::with_capacity(row_count);
            for s in inc_stages {
                rows.push(vec![
                    "READINESS".to_string(),
                    format!("{:?}", s.stage),
                    format!("{:?}", s.verdict),
                    s.coverage_bps.to_string(),
                    s.blocking_reasons.join(" | "),
                ]);
            }
            for g in inc_gaps {
                rows.push(vec![
                    "GAP".to_string(),
                    g.gap_id.clone(),
                    g.trade_date.clone(),
                    g.severity.clone(),
                    format!("{} {} ({})", g.symbol, g.gap_kind, g.status),
                ]);
            }
            for c in inc_cov {
                rows.push(vec![
                    "COVERAGE".to_string(),
                    c.symbol.clone(),
                    c.trade_date.clone(),
                    c.coverage_bps.to_string(),
                    format!("{} bytes", c.bytes_compressed),
                ]);
            }
            (
                "truefill-data-readiness-report.csv".to_string(),
                encode_csv(&headers, &rows),
            )
        }
    };

    let report_blake3_hex = blake3::hash(content.as_bytes()).to_hex().to_string();
    Ok(BuiltAuditReport {
        format: opts.format.as_str().to_string(),
        filename,
        window_label: opts.window_label.to_string(),
        generated_at: opts.generated_at.to_rfc3339(),
        row_count,
        report_blake3_hex,
        content,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dto::{PipelineStage, ReadinessVerdict};
    use uuid::Uuid;

    #[test]
    fn csv_neutralizes_formula_injection_and_emits_blake3_digest() {
        let now = Utc::now();
        let stages = vec![ReadinessSnapshot {
            eval_id: Uuid::now_v7(),
            stage: PipelineStage::Backtesting,
            verdict: ReadinessVerdict::Pass,
            coverage_bps: 9_960,
            checks: Vec::new(),
            blocking_reasons: vec!["=CMD|'/C calc'!A0".to_string()],
            evaluated_at: now,
            expires_at: now,
            snapshot_hash: [0u8; 32],
        }];
        let gaps = vec![ExportGapRow {
            gap_id: "g-1".to_string(),
            trade_date: "2026-12-29".to_string(),
            symbol: "@EVIL".to_string(),
            gap_kind: "BROKER_WS_DISCONNECT".to_string(),
            severity: "P1".to_string(),
            status: "OPEN".to_string(),
        }];
        let cov = vec![ExportCoverageRow {
            trade_date: "2026-12-30".to_string(),
            symbol: "NIFTY".to_string(),
            coverage_bps: 9_990,
            bytes_compressed: 42_000,
        }];
        let report = build_audit_report(
            &ExportReportOptions {
                format: ExportFormat::Csv,
                window_label: "Last 90 Days",
                generated_at: now,
                include_readiness: true,
                include_gaps: true,
                include_coverage: true,
            },
            &stages,
            &gaps,
            &cov,
        )
        .expect("csv export");
        assert_eq!(report.row_count, 3);
        assert_eq!(report.report_blake3_hex.len(), 64);
        assert!(report.content.contains("'=CMD"));
        assert!(!report.content.contains(",=CMD"));
        assert!(ExportFormat::parse("xlsx").is_err());
    }
}
