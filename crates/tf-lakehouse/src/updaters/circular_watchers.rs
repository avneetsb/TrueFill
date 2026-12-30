//! Four SSRF-hardened exchange & regulatory circular watchers (`#15` NSE, `#16` BSE, `#17` MCX,
//! `#18` SEBI) expanding TrueFill's autonomous external updater fleet from `14` to **`18` updaters**
//! (`tf-p1-f14-t5`).
//!
//! Computes canonical SHA-256 against `prior_sha256`; on mismatch, logs `DIFF_STAGED` for
//! `autonomous_rule_updater_runs`, stages candidate diffs into `historical_rule_change_events`
//! (`status = 'STAGED_REVIEW'`) using [`tf_rules::circular_pdf::extract_circular_pdf_drafts`],
//! and emits a redacted C12 `P1` alert — NEVER silently mutating live bi-temporal ledgers.

use app_notify::scrubber::SecretScrubber;
use app_notify::{Notification, NotifySeverity};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tf_rules::circular_pdf::{
    CircularPdfExtractionReport, CircularRuleDraftDiff, extract_circular_pdf_drafts,
};

/// Canonical IDs (`15..=18`) of the four autonomous regulatory/exchange circular watchers
/// bringing TrueFill's updater fleet from `14` to `18`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum CircularWatcherId {
    /// Updater `#15`: NSE circular watcher (lots, freeze qty, expiry shifts, F&O/surveillance).
    NseCircular = 15,
    /// Updater `#16`: BSE circular watcher (SENSEX/BANKEX lots, expiries, fees, surveillance).
    BseCircular = 16,
    /// Updater `#17`: MCX circular watcher (tender period, energy buffers, lot multipliers, CTT).
    McxCircular = 17,
    /// Updater `#18`: SEBI circular watcher (margin/ELM, True-to-Label fee, algo/OTR, CAS).
    SebiCircular = 18,
}

impl CircularWatcherId {
    /// All four circular watchers (`#15..=#18`).
    pub const ALL: [Self; 4] = [
        Self::NseCircular,
        Self::BseCircular,
        Self::McxCircular,
        Self::SebiCircular,
    ];

    /// Numeric updater ID (`15..=18`, matching `m0024` `CHECK (updater_id BETWEEN 1 AND 18)`).
    #[must_use]
    pub const fn updater_id(self) -> i16 {
        self as i16
    }

    /// Canonical `feed_source` matching `m0024` `autonomous_rule_updater_runs.feed_source`.
    #[must_use]
    pub const fn feed_source(self) -> &'static str {
        match self {
            Self::NseCircular => "NSE",
            Self::BseCircular => "BSE",
            Self::McxCircular => "MCX",
            Self::SebiCircular => "SEBI",
        }
    }

    /// Envoy `:3128` allowlisted host serving this watcher's circular feed.
    #[must_use]
    pub const fn allowlisted_host(self) -> &'static str {
        match self {
            Self::NseCircular => "nsearchives.nseindia.com",
            Self::BseCircular => "www.bseindia.com",
            Self::McxCircular => "www.mcxindia.com",
            Self::SebiCircular => "www.sebi.gov.in",
        }
    }
}

/// Outcome recorded into `m0024` `autonomous_rule_updater_runs.outcome`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WatcherRunOutcome {
    /// Fetched payload SHA-256 matches `prior_sha256` (`diff_count = 0`).
    NoChange,
    /// New or modified circular detected; candidate diffs staged (`status = 'STAGED_REVIEW'`).
    DiffStaged,
    /// Transient fetch/parse failure eligible for retry.
    FailedRetryable,
    /// Permanent payload rejection (e.g. oversized/corrupt PDF).
    FailedTerminal,
}

/// Staged rule diff row ready for `m0024` `historical_rule_change_events` (`status = 'STAGED_REVIEW'`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedCircularEvent {
    /// Watcher that captured this circular.
    pub watcher: CircularWatcherId,
    /// Source circular reference.
    pub source_circular_ref: String,
    /// 32-byte SHA-256 of raw payload.
    pub source_sha256: [u8; 32],
    /// Always `"STAGED_REVIEW"` (human-gated; never auto-applied).
    pub status: &'static str,
    /// Extracted structured diff from `circular_pdf`.
    pub diff: CircularRuleDraftDiff,
}

/// Complete audit output of a single watcher execution (`#15..=#18`).
#[derive(Clone, Debug)]
pub struct CircularWatcherRunResult {
    /// Watcher ID (`15..=18`).
    pub watcher: CircularWatcherId,
    /// Canonical SHA-256 of fetched bytes.
    pub fetched_sha256: [u8; 32],
    /// Prior SHA-256 compared against.
    pub prior_sha256: Option<[u8; 32]>,
    /// Run outcome (`NO_CHANGE`, `DIFF_STAGED`, `FAILED_RETRYABLE`, `FAILED_TERMINAL`).
    pub outcome: WatcherRunOutcome,
    /// Staged events for `historical_rule_change_events` (`status = 'STAGED_REVIEW'`).
    pub staged_events: Vec<StagedCircularEvent>,
    /// Optional C12 `P1` redacted operator alert (emitted whenever `outcome == DiffStaged`).
    pub p1_alert: Option<Notification>,
    /// Optional full PDF extraction report.
    pub pdf_report: Option<CircularPdfExtractionReport>,
    /// Guaranteed `false` — automated watchers NEVER silently mutate live bi-temporal ledgers.
    pub live_ledger_mutated: bool,
}

/// Total count of TrueFill autonomous external updaters (`14` base + `4` circular watchers).
pub const TOTAL_EXTERNAL_UPDATERS: usize = 18;

/// Evaluate fetched circular bytes for watcher `watcher` against `prior_sha256`:
/// - Identical SHA-256 -> `NoChange`, `0` staged events, `None` alert.
/// - Changed SHA-256 -> extract PDF drafts (if `%PDF-`), stage as `STAGED_REVIEW`, scrub & build
///   a C12 `P1` operator notification carrying source ref & effective date, with ZERO live mutations.
#[must_use]
pub fn evaluate_circular_watcher_payload(
    watcher: CircularWatcherId,
    circular_ref: &str,
    fetched_bytes: &[u8],
    prior_sha256: Option<[u8; 32]>,
) -> CircularWatcherRunResult {
    let mut h = Sha256::new();
    h.update(fetched_bytes);
    let fetched_sha256: [u8; 32] = h.finalize().into();

    if prior_sha256 == Some(fetched_sha256) {
        return CircularWatcherRunResult {
            watcher,
            fetched_sha256,
            prior_sha256,
            outcome: WatcherRunOutcome::NoChange,
            staged_events: Vec::new(),
            p1_alert: None,
            pdf_report: None,
            live_ledger_mutated: false,
        };
    }

    let mut staged_events = Vec::new();
    let mut pdf_report = None;
    if fetched_bytes.starts_with(b"%PDF-") {
        match extract_circular_pdf_drafts(circular_ref, fetched_bytes) {
            Ok(report) => {
                for diff in &report.candidate_diffs {
                    staged_events.push(StagedCircularEvent {
                        watcher,
                        source_circular_ref: circular_ref.to_string(),
                        source_sha256: fetched_sha256,
                        status: "STAGED_REVIEW",
                        diff: diff.clone(),
                    });
                }
                pdf_report = Some(report);
            }
            Err(_) => {
                return CircularWatcherRunResult {
                    watcher,
                    fetched_sha256,
                    prior_sha256,
                    outcome: WatcherRunOutcome::FailedTerminal,
                    staged_events: Vec::new(),
                    p1_alert: None,
                    pdf_report: None,
                    live_ledger_mutated: false,
                };
            }
        }
    }

    let eff_summary = staged_events
        .first()
        .and_then(|e| e.diff.effective_date)
        .map(|d| d.to_string())
        .unwrap_or_else(|| "pending-review".to_string());
    let raw_body = format!(
        "Watcher #{} ({}) detected circular change '{}' ({} staged diffs, effective {}). Review in Command Center before applying.",
        watcher.updater_id(),
        watcher.feed_source(),
        circular_ref,
        staged_events.len(),
        eff_summary
    );
    let scrubbed_body = SecretScrubber::scrub(&raw_body);
    let alert = Notification {
        severity: NotifySeverity::Critical,
        title: format!(
            "[P1] {} Circular Change Staged: {}",
            watcher.feed_source(),
            circular_ref
        ),
        message: scrubbed_body.as_str().to_string(),
    };

    CircularWatcherRunResult {
        watcher,
        fetched_sha256,
        prior_sha256,
        outcome: WatcherRunOutcome::DiffStaged,
        staged_events,
        p1_alert: Some(alert),
        pdf_report,
        live_ledger_mutated: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_pdf(line: &str) -> Vec<u8> {
        format!(
            "%PDF-1.7\n1 0 obj << /Type /Page >> endobj\n2 0 obj << >>\nstream\nBT ({line}) Tj ET\nendstream\nendobj\n%%EOF\n"
        )
        .into_bytes()
    }

    #[test]
    fn four_circular_watchers_sha256_diff_staging_and_p1_alert() {
        assert_eq!(TOTAL_EXTERNAL_UPDATERS, 18);
        assert_eq!(CircularWatcherId::ALL.len(), 4);
        assert_eq!(CircularWatcherId::NseCircular.updater_id(), 15);
        assert_eq!(CircularWatcherId::SebiCircular.updater_id(), 18);

        let pdf = sample_pdf(
            "NSE Circular 2026-11-15: NIFTY lot size revised from 75 to 65 effective 2026-11-15",
        );

        // 1. First fetch (prior_sha256 = None) -> DIFF_STAGED + STAGED_REVIEW + P1 alert + 0 live mutations!
        let r1 = evaluate_circular_watcher_payload(
            CircularWatcherId::NseCircular,
            "NSE/FAOP/66001.pdf",
            &pdf,
            None,
        );
        assert_eq!(r1.outcome, WatcherRunOutcome::DiffStaged);
        assert!(!r1.live_ledger_mutated);
        assert_eq!(r1.staged_events.len(), 1);
        assert_eq!(r1.staged_events[0].status, "STAGED_REVIEW");
        let alert = r1.p1_alert.as_ref().expect("P1 alert emitted");
        assert_eq!(alert.severity, NotifySeverity::Critical);
        assert!(alert.title.contains("[P1] NSE"));

        // 2. Identical payload on next poll -> NO_CHANGE and zero redundant alerts.
        let r2 = evaluate_circular_watcher_payload(
            CircularWatcherId::NseCircular,
            "NSE/FAOP/66001.pdf",
            &pdf,
            Some(r1.fetched_sha256),
        );
        assert_eq!(r2.outcome, WatcherRunOutcome::NoChange);
        assert!(r2.staged_events.is_empty());
        assert!(r2.p1_alert.is_none());

        // 3. Verify all 4 feeds map cleanly to Envoy allowlisted hosts.
        for w in CircularWatcherId::ALL {
            assert!(!w.allowlisted_host().is_empty());
            assert!((15..=18).contains(&w.updater_id()));
        }
    }
}
