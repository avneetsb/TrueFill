//! Grounded Decision Ledger Post-Mortem Facts Generator & Deterministic Hallucination-Guard Verifier
//! (`tf-p3-f7-t3`).
//!
//! Computes exact integer [`PostMortemFactsJson`] first in Rust, asks `app-llm` for constrained
//! narrative formatting with at most `1` retry, verifies EVERY cited UUID and numeric token
//! within `postmortem_num_tolerance = 0.01`, and falls back deterministically to the pure-Rust
//! Markdown template with `hallucination_guard_passed = false` + `P3` alert code on violation.

use std::collections::BTreeSet;

use app_llm::{ChatMessage, LlmClient, LlmRequest};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Numeric verification tolerance (`0.01`, matching).
pub const POSTMORTEM_NUM_TOLERANCE: f64 = 0.01;
/// Maximum LLM retries after hallucination failure (`1`).
pub const POSTMORTEM_LLM_MAX_RETRIES: usize = 1;
/// Alert code emitted on `tf.alerts.emit.p3` when fallback fires.
pub const ALERT_LEDGER_POSTMORTEM_WEEKLY: &str = "LEDGER_POST_EXIT_WEEKLY_LLM_POSTMORTEM";

/// Single verified trade summary inside [`PostMortemFactsJson`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedTradeFact {
    /// Authoritative decision UUIDv7.
    pub decision_id: Uuid,
    /// Instrument symbol.
    pub instrument_id: String,
    /// Exact net PnL (`paise`).
    pub net_pnl_paise: i64,
    /// Exact post-exit regret (`paise >= 0`).
    pub exit_regret_paise: i64,
}

/// Authoritative pure-Rust facts payload computed BEFORE any LLM formatting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostMortemFactsJson {
    /// Cadence label (`DAILY_NSE_BSE`, `DAILY_MCX`, `WEEKLY`).
    pub cadence: String,
    /// Window label (e.g. `2026-12-30`).
    pub window_label: String,
    /// Total taken trades evaluated.
    pub taken_trades: u64,
    /// Total winning trades.
    pub winning_trades: u64,
    /// Total skipped signal rows.
    pub skipped_signals: u64,
    /// Cumulative net PnL (`paise`).
    pub total_net_pnl_paise: i64,
    /// Cumulative L5 slippage (`paise`).
    pub total_slippage_paise: i64,
    /// Cumulative statutory charges (`paise`).
    pub total_charges_paise: i64,
    /// Cumulative post-exit regret (`paise`).
    pub total_exit_regret_paise: i64,
    /// Cited trade highlights.
    pub highlights: Vec<VerifiedTradeFact>,
}

/// Specific violation caught by [`verify_postmortem_narrative`].
#[derive(Clone, Debug, PartialEq)]
pub enum HallucinationViolation {
    /// Narrative cited a UUID not present in [`PostMortemFactsJson`].
    UnknownDecisionId(String),
    /// Narrative contained a numeric token diverging `> 0.01` from all verified facts.
    UnverifiedNumber {
        /// Raw numeric string found in narrative.
        raw: String,
        /// Parsed numeric value.
        value: f64,
    },
}

/// Result returned by [`generate_grounded_postmortem`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostMortemArtifact {
    /// Final verified Markdown report (LLM-formatted or deterministic Rust fallback).
    pub markdown: String,
    /// True ONLY when LLM output passed every UUID & numeric check.
    pub hallucination_guard_passed: bool,
    /// True when deterministic Rust fallback template was emitted.
    pub used_deterministic_fallback: bool,
    /// Number of LLM candidates rejected by the hallucination guard.
    pub rejected_attempts: u32,
    /// Alert code to emit on `tf.alerts.emit.p3` when fallback was used.
    pub p3_alert_code: Option<String>,
    /// Authoritative facts backing the report.
    pub facts: PostMortemFactsJson,
}

fn format_inr_exact(paise: i64) -> String {
    let sign = if paise < 0 { "-" } else { "" };
    let abs = paise.unsigned_abs();
    let rupees = abs / 100;
    let frac = abs % 100;
    format!("{sign}{rupees}.{frac:02}")
}

/// Collect every exact allowed numeric figure from [`PostMortemFactsJson`] (rupees & counts).
#[must_use]
pub fn allowed_fact_numbers(facts: &PostMortemFactsJson) -> Vec<f64> {
    let mut vals = vec![
        facts.taken_trades as f64,
        facts.winning_trades as f64,
        facts.skipped_signals as f64,
        (facts.total_net_pnl_paise as f64) / 100.0,
        (facts.total_slippage_paise as f64) / 100.0,
        (facts.total_charges_paise as f64) / 100.0,
        (facts.total_exit_regret_paise as f64) / 100.0,
    ];
    for h in &facts.highlights {
        vals.push((h.net_pnl_paise as f64) / 100.0);
        vals.push((h.exit_regret_paise as f64) / 100.0);
    }
    vals
}

fn extract_uuids_and_numbers(text: &str) -> (Vec<String>, Vec<(String, f64)>) {
    let mut uuids = Vec::new();
    let mut numbers = Vec::new();
    let mut uuid_spans: Vec<(usize, usize)> = Vec::new();

    // 1. Scan standard 36-char ASCII hyphenated UUID substrings safely across UTF-8.
    let bytes = text.as_bytes();
    let mut i = 0_usize;
    while i + 36 <= bytes.len() {
        if text.is_char_boundary(i) && text.is_char_boundary(i + 36) {
            let candidate = &text[i..i + 36];
            if candidate.is_ascii() && Uuid::parse_str(candidate).is_ok() {
                uuids.push(candidate.to_ascii_lowercase());
                uuid_spans.push((i, i + 36));
                i += 36;
                continue;
            }
        }
        i += 1;
    }

    // 2. Scan numeric tokens outside UUID spans and ISO dates (YYYY-MM-DD).
    let in_uuid = |pos: usize| -> bool { uuid_spans.iter().any(|&(s, e)| pos >= s && pos < e) };

    let mut pos = 0_usize;
    while pos < bytes.len() {
        if in_uuid(pos) {
            pos += 1;
            continue;
        }
        let b = bytes[pos];
        let starts_num = b.is_ascii_digit()
            || ((b == b'-' || b == b'+')
                && pos + 1 < bytes.len()
                && bytes[pos + 1].is_ascii_digit()
                && (pos == 0 || !bytes[pos - 1].is_ascii_alphanumeric()));
        if !starts_num {
            pos += 1;
            continue;
        }
        // Skip numbers embedded inside identifier words like "NIFTY26"
        if pos > 0 && bytes[pos - 1].is_ascii_alphabetic() {
            pos += 1;
            continue;
        }
        let start = pos;
        if b == b'-' || b == b'+' {
            pos += 1;
        }
        let mut seen_dot = false;
        while pos < bytes.len() {
            let c = bytes[pos];
            if c.is_ascii_digit() || c == b',' {
                pos += 1;
            } else if c == b'.'
                && !seen_dot
                && pos + 1 < bytes.len()
                && bytes[pos + 1].is_ascii_digit()
            {
                seen_dot = true;
                pos += 1;
            } else {
                break;
            }
        }
        let raw = &text[start..pos];
        // Ignore YYYY-MM-DD date components (4 digits followed by -MM-DD)
        if raw.len() == 4
            && raw.bytes().all(|c| c.is_ascii_digit())
            && pos + 6 <= bytes.len()
            && bytes[pos] == b'-'
            && bytes[pos + 1].is_ascii_digit()
            && bytes[pos + 2].is_ascii_digit()
            && bytes[pos + 3] == b'-'
            && bytes[pos + 4].is_ascii_digit()
            && bytes[pos + 5].is_ascii_digit()
        {
            pos += 6;
            continue;
        }
        let cleaned: String = raw.chars().filter(|&c| c != ',').collect();
        if let Ok(val) = cleaned.parse::<f64>()
            && val.is_finite()
        {
            numbers.push((raw.to_string(), val));
        }
    }

    (uuids, numbers)
}

/// Deterministically verify every cited UUID and numeric token in `narrative` against `facts`.
pub fn verify_postmortem_narrative(
    facts: &PostMortemFactsJson,
    narrative: &str,
    tolerance: f64,
) -> Result<(), Vec<HallucinationViolation>> {
    let allowed_ids: BTreeSet<String> = facts
        .highlights
        .iter()
        .map(|h| h.decision_id.to_string().to_ascii_lowercase())
        .collect();
    let allowed_nums = allowed_fact_numbers(facts);
    let (uuids, numbers) = extract_uuids_and_numbers(narrative);
    let mut violations = Vec::new();

    for id in uuids {
        if !allowed_ids.contains(&id) {
            violations.push(HallucinationViolation::UnknownDecisionId(id));
        }
    }
    for (raw, val) in numbers {
        let matched = allowed_nums
            .iter()
            .any(|&allowed| (allowed - val).abs() <= tolerance);
        if !matched {
            violations.push(HallucinationViolation::UnverifiedNumber { raw, value: val });
        }
    }

    if violations.is_empty() {
        Ok(())
    } else {
        Err(violations)
    }
}

/// Deterministically strip HTML tags, script/iframe blocks, `javascript:` URIs, inline event
/// handlers, and ASCII control characters from post-mortem Markdown prior to storage or rendering.
#[must_use]
pub fn sanitize_postmortem_markdown(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0_usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_control() && ch != '\n' && ch != '\t' {
            i += 1;
            continue;
        }
        if ch == '<' {
            // Skip entire <script>...</script> or <iframe...>...</iframe> blocks
            let rest: String = chars[i..].iter().collect();
            let lower = rest.to_ascii_lowercase();
            if lower.starts_with("<script") {
                if let Some(end) = lower.find("</script>") {
                    i += end + "</script>".len();
                    continue;
                }
                break;
            }
            if lower.starts_with("<iframe") {
                if let Some(end) = lower.find("</iframe>") {
                    i += end + "</iframe>".len();
                    continue;
                }
                break;
            }
            if let Some(close) = rest.find('>') {
                i += close + 1;
                continue;
            }
            i += 1;
            continue;
        }
        cleaned.push(ch);
        i += 1;
    }
    cleaned
        .replace("javascript:", "")
        .replace("JAVASCRIPT:", "")
        .replace("JavaScript:", "")
        .replace("onerror=", "")
        .replace("onload=", "")
        .replace("onclick=", "")
}

/// Compute deterministic 64-char BLAKE3 hex digest of serialized [`PostMortemFactsJson`].
#[must_use]
pub fn facts_hash_hex(facts: &PostMortemFactsJson) -> String {
    let bytes = serde_json::to_vec(facts).unwrap_or_default();
    blake3::hash(&bytes).to_hex().to_string()
}

/// Pure-Rust deterministic Markdown fallback rendered strictly from [`PostMortemFactsJson`].
#[must_use]
pub fn render_deterministic_markdown(facts: &PostMortemFactsJson) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# TrueFill Post-Mortem ({} — {})\n\n",
        facts.cadence, facts.window_label
    ));
    out.push_str(&format!(
        "- Trades taken: {} (Winners: {})\n- Skipped signals: {}\n- Net P&L: INR {}\n- Execution slippage: INR {}\n- Statutory charges: INR {}\n- Post-exit regret: INR {}\n\n## Trade Highlights\n",
        facts.taken_trades,
        facts.winning_trades,
        facts.skipped_signals,
        format_inr_exact(facts.total_net_pnl_paise),
        format_inr_exact(facts.total_slippage_paise),
        format_inr_exact(facts.total_charges_paise),
        format_inr_exact(facts.total_exit_regret_paise),
    ));
    for h in &facts.highlights {
        out.push_str(&format!(
            "- `{}` ({}): Net INR {}, Exit Regret INR {}\n",
            h.decision_id,
            h.instrument_id,
            format_inr_exact(h.net_pnl_paise),
            format_inr_exact(h.exit_regret_paise),
        ));
    }
    out
}

/// Generate a grounded post-mortem via `app-llm` with at most `1` retry and deterministic fallback.
pub async fn generate_grounded_postmortem(
    llm: Option<&dyn LlmClient>,
    facts: PostMortemFactsJson,
) -> PostMortemArtifact {
    let Some(client) = llm else {
        return PostMortemArtifact {
            markdown: render_deterministic_markdown(&facts),
            hallucination_guard_passed: false,
            used_deterministic_fallback: true,
            rejected_attempts: 0,
            p3_alert_code: Some(ALERT_LEDGER_POSTMORTEM_WEEKLY.to_string()),
            facts,
        };
    };

    let facts_json = serde_json::to_string(&facts).unwrap_or_default();
    let max_attempts = 1 + POSTMORTEM_LLM_MAX_RETRIES;
    let mut rejected_attempts = 0_u32;

    for attempt in 0..max_attempts {
        let req = LlmRequest::chat(vec![
            ChatMessage::system(
                "Format the provided verified TrueFill trading facts into concise plain-English Markdown. \
                 Cite ONLY exact decision_id UUIDs and numbers present in the JSON without altering signs or rounding beyond 0.01.",
            ),
            ChatMessage::user(format!("Attempt {attempt}. Facts JSON: {facts_json}")),
        ]);
        match client.chat(req).await {
            Ok(resp) => {
                let cleaned =
                    sanitize_postmortem_markdown(&app_llm::strip_thinking_blocks(&resp.content));
                if verify_postmortem_narrative(&facts, &cleaned, POSTMORTEM_NUM_TOLERANCE).is_ok() {
                    return PostMortemArtifact {
                        markdown: cleaned,
                        hallucination_guard_passed: true,
                        used_deterministic_fallback: false,
                        rejected_attempts,
                        p3_alert_code: None,
                        facts,
                    };
                }
                rejected_attempts += 1;
            }
            Err(_) => {
                rejected_attempts += 1;
                break;
            }
        }
    }

    PostMortemArtifact {
        markdown: render_deterministic_markdown(&facts),
        hallucination_guard_passed: false,
        used_deterministic_fallback: true,
        rejected_attempts,
        p3_alert_code: Some(ALERT_LEDGER_POSTMORTEM_WEEKLY.to_string()),
        facts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::AppResult;
    use app_llm::{LlmResponse, TokenUsage};
    use async_trait::async_trait;

    struct StaticLlm {
        reply: String,
    }

    #[async_trait]
    impl LlmClient for StaticLlm {
        fn provider_name(&self) -> &str {
            "mock"
        }
        fn default_model(&self) -> &str {
            "mock-local"
        }
        async fn chat(&self, _req: LlmRequest) -> AppResult<LlmResponse> {
            Ok(LlmResponse {
                content: self.reply.clone(),
                model: "mock-local".to_string(),
                provider: "mock".to_string(),
                usage: TokenUsage::default(),
                tool_calls: Vec::new(),
            })
        }
    }

    fn sample_facts() -> PostMortemFactsJson {
        PostMortemFactsJson {
            cadence: "DAILY_NSE_BSE".to_string(),
            window_label: "2026-12-30".to_string(),
            taken_trades: 12,
            winning_trades: 8,
            skipped_signals: 45,
            total_net_pnl_paise: 145_250,
            total_slippage_paise: 8_420,
            total_charges_paise: 19_350,
            total_exit_regret_paise: 22_100,
            highlights: vec![
                VerifiedTradeFact {
                    decision_id: Uuid::from_bytes([0x11; 16]),
                    instrument_id: "NIFTYFUT".to_string(),
                    net_pnl_paise: 82_500,
                    exit_regret_paise: 12_000,
                },
                VerifiedTradeFact {
                    decision_id: Uuid::from_bytes([0x22; 16]),
                    instrument_id: "BANKNIFTYFUT".to_string(),
                    net_pnl_paise: -18_450,
                    exit_regret_paise: 3_100,
                },
            ],
        }
    }

    #[test]
    fn postmortem_hallucination_guard_rejects_100_of_100_mutated_outputs() {
        let facts = sample_facts();
        let clean = render_deterministic_markdown(&facts);
        assert_eq!(
            verify_postmortem_narrative(&facts, &clean, POSTMORTEM_NUM_TOLERANCE),
            Ok(())
        );

        let mut rejected = 0_usize;
        // 1..25: altered rupee amounts
        for i in 1..=25_i64 {
            let fake_val = 1452.50 + (i as f64) * 1.37;
            let mutated = clean.replace("1452.50", &format!("{fake_val:.2}"));
            if verify_postmortem_narrative(&facts, &mutated, POSTMORTEM_NUM_TOLERANCE).is_err() {
                rejected += 1;
            }
        }
        // 26..50: fake UUIDs
        for i in 1..=25_u8 {
            let fake_id = Uuid::from_bytes([0xA0 + i; 16]).to_string();
            let mutated = clean.replace(&facts.highlights[0].decision_id.to_string(), &fake_id);
            if verify_postmortem_narrative(&facts, &mutated, POSTMORTEM_NUM_TOLERANCE).is_err() {
                rejected += 1;
            }
        }
        // 51..75: flipped signs
        for i in 0..25_usize {
            let mutated = if i % 2 == 0 {
                clean.replace("1452.50", "-1452.50")
            } else {
                clean.replace("-184.50", "184.50")
            };
            if verify_postmortem_narrative(&facts, &mutated, POSTMORTEM_NUM_TOLERANCE).is_err() {
                rejected += 1;
            }
        }
        // 76..100: rounded > 0.01 tolerance
        for i in 1..=25_usize {
            let drift = 1452.50 + 0.02 + (i as f64) * 0.015;
            let mutated = clean.replace("1452.50", &format!("{drift:.3}"));
            if verify_postmortem_narrative(&facts, &mutated, POSTMORTEM_NUM_TOLERANCE).is_err() {
                rejected += 1;
            }
        }
        assert_eq!(rejected, 100, "MUST reject 100/100 mutated LLM outputs");
    }

    #[test]
    fn postmortem_sanitizer_strips_xss_scripts_iframes_and_handlers() {
        let dirty = "Review <script>alert(1)</script><iframe src=\"x\"></iframe>\
                     <img onerror=alert(2) src=x> [click](javascript:void(0)) OK\x07";
        let clean = sanitize_postmortem_markdown(dirty);
        assert!(!clean.to_ascii_lowercase().contains("<script"));
        assert!(!clean.to_ascii_lowercase().contains("<iframe"));
        assert!(!clean.to_ascii_lowercase().contains("javascript:"));
        assert!(!clean.to_ascii_lowercase().contains("onerror="));
        assert!(!clean.contains('\x07'));
        assert!(clean.contains("OK"));
    }

    #[tokio::test]
    async fn postmortem_falls_back_deterministically_after_max_retry_on_hallucination() {
        let facts = sample_facts();
        let bad_llm = StaticLlm {
            reply: "Net P&L was INR 999999.00 on 00000000-0000-0000-0000-000000000000".to_string(),
        };
        let art = generate_grounded_postmortem(Some(&bad_llm), facts.clone()).await;
        assert!(!art.hallucination_guard_passed);
        assert!(art.used_deterministic_fallback);
        assert_eq!(art.rejected_attempts, 2); // initial + 1 retry
        assert_eq!(
            art.p3_alert_code.as_deref(),
            Some(ALERT_LEDGER_POSTMORTEM_WEEKLY)
        );
        assert!(
            verify_postmortem_narrative(&facts, &art.markdown, POSTMORTEM_NUM_TOLERANCE).is_ok()
        );
    }
}
