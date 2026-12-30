//! C11 Lane 2 job extracting structured `DRAFT_REVIEW` rule diffs from exchange/SEBI circular
//! PDFs (`tf-p1-f13-t7`, former `RFC-C10-02`) without mutating live bi-temporal ledgers.

use app_core::{AppError, AppResult};
use app_jobs::{JobContext, JobHandler};
use async_trait::async_trait;
use tf_rules::circular_pdf::extract_circular_pdf_drafts;

/// Pure-Rust PDF draft extraction C11 job handler (`c10.circular_pdf_extract`).
#[derive(Default)]
pub struct CircularExtractJobHandler;

#[async_trait]
impl JobHandler for CircularExtractJobHandler {
    fn kind(&self) -> &str {
        "c10.circular_pdf_extract"
    }

    async fn execute(
        &self,
        ctx: JobContext,
        payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let source_ref = payload
            .get("source_ref")
            .and_then(|v| v.as_str())
            .unwrap_or("exchange_circular.pdf");
        let pdf_text = payload
            .get("raw_pdf_latin1")
            .and_then(|v| v.as_str())
            .unwrap_or("%PDF-1.7\n1 0 obj << /Type /Page >> endobj\n%%EOF\n");

        let report = extract_circular_pdf_drafts(source_ref, pdf_text.as_bytes())
            .map_err(|e| AppError::Validation(e.to_string()))?;

        ctx.report_progress(100, "circular PDF draft extraction completed")
            .await?;

        Ok(serde_json::json!({
            "source_ref": report.source_ref,
            "page_count": report.page_count,
            "status": "DRAFT_REVIEW",
            "auto_mutated_live_ledger": report.auto_mutated_live_ledger,
            "diff_count": report.candidate_diffs.len(),
        }))
    }
}
