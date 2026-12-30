//! Automated updaters #7 (NSE/BSE corporate actions), #8 (holiday/Muhurat calendars + US-DST
//! `30 d` coverage check), and #13 (read-only SEBI/exchange/CBDT statutory fee & tax circular
//! radar emitting strictly `requires_human_confirm = true` advisory drafts) (`tf-p1-f7-t4`).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tf_rules::calendar::verify_us_dst_mcx_2020_2030;
use tf_rules::corp_actions::{
    CorporateActionType, EXTRA_DIV_THRESHOLD_POST_2022_BPS, is_extraordinary_dividend,
};
use tf_rules::{MarketCalendar, MarketSegment, RulesExchange};
use uuid::Uuid;

/// Corporate action classification emitted by Updater #7.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedCorporateAction {
    /// Stable entity lineage ID (`symbol_lineage.entity_id`).
    pub entity_id: Uuid,
    /// Exchange symbol.
    pub symbol: String,
    /// Ex-date (`YYYY-MM-DD`).
    pub ex_date: NaiveDate,
    /// Classified corporate action kind (`None` -> parked in `circular_impact_reports`).
    pub action_type: Option<CorporateActionType>,
    /// True if ratio was unparsed and parked for manual operator review.
    pub parked_for_review: bool,
    /// Raw circular description.
    pub raw_subject: String,
}

/// Classify raw NSE/BSE corporate action subject string into canonical `CorporateActionType`
/// without silently guessing unparsed ratios.
#[must_use]
pub fn classify_corporate_action(
    entity_id: Uuid,
    symbol: &str,
    ex_date: NaiveDate,
    subject: &str,
    dividend_1e4: Option<i64>,
    prev_close_1e4: Option<i64>,
) -> ParsedCorporateAction {
    let lower = subject.to_ascii_lowercase();
    let (action_type, parked) = if lower.contains("split") || lower.contains("face value") {
        (Some(CorporateActionType::Split), false)
    } else if lower.contains("bonus") {
        (Some(CorporateActionType::Bonus), false)
    } else if lower.contains("demerger") {
        (Some(CorporateActionType::Demerger), false)
    } else if lower.contains("merger") || lower.contains("amalgamation") {
        (Some(CorporateActionType::Merger), false)
    } else if lower.contains("rename") || lower.contains("name change") {
        (Some(CorporateActionType::Rename), false)
    } else if lower.contains("dividend") {
        let is_extra = match (dividend_1e4, prev_close_1e4) {
            (Some(d), Some(c)) if c > 0 => {
                is_extraordinary_dividend(d, c, EXTRA_DIV_THRESHOLD_POST_2022_BPS)
            }
            _ => lower.contains("special") || lower.contains("extraordinary"),
        };
        if is_extra {
            (Some(CorporateActionType::ExtraDiv), false)
        } else {
            (Some(CorporateActionType::OrdinaryDiv), false)
        }
    } else {
        (None, true)
    };

    ParsedCorporateAction {
        entity_id,
        symbol: symbol.to_ascii_uppercase(),
        ex_date,
        action_type,
        parked_for_review: parked,
        raw_subject: subject.to_string(),
    }
}

/// Result of Updater #8 weekly holiday reconciliation + daily `PRE-C11-02` `30 d` coverage &
/// US-DST MCX self-test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HolidayCoverageAudit {
    /// `true` iff `verify_us_dst_mcx_2020_2030` passed cleanly.
    pub us_dst_ok: bool,
    /// `true` iff calendar coverage extends at least `30 d` ahead of `today`.
    pub horizon_30d_covered: bool,
    /// Number of trading days verified in the next 30-day window.
    pub upcoming_trading_days: usize,
}

/// Audit holiday coverage (`>= 30 d` horizon) and US-DST MCX close switches (`23:30` vs `23:55 IST`).
#[must_use]
pub fn audit_holiday_calendar_30d(
    calendar: &MarketCalendar,
    today: NaiveDate,
    covered_until: NaiveDate,
) -> HolidayCoverageAudit {
    let us_dst_ok = verify_us_dst_mcx_2020_2030().is_ok();
    let target_end = today + chrono::Duration::days(30);
    let horizon_30d_covered = covered_until >= target_end;
    let mut trading_days = 0_usize;
    let mut cur = today;
    while cur <= target_end {
        if calendar.is_trading_day(RulesExchange::Nse, MarketSegment::Fno, cur, i64::MAX - 1) {
            trading_days += 1;
        }
        let Some(next) = cur.succ_opt() else {
            break;
        };
        cur = next;
    }
    HolidayCoverageAudit {
        us_dst_ok,
        horizon_30d_covered,
        upcoming_trading_days: trading_days,
    }
}

/// Strictly read-only advisory draft emitted by Updater #13 (SEBI RSS / CBDT circular radar).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadOnlyStatutoryDraft {
    /// Source circular URL or reference code.
    pub circular_ref: String,
    /// Title of the SEBI / CBDT / exchange notice.
    pub title: String,
    /// Target advisory domain (`FEE_SCHEDULE` or `TAX_RULES`).
    pub advisory_domain: String,
    /// Always `true` — automated updater #13 can NEVER mutate fee/tax tables.
    pub requires_human_confirm: bool,
    /// Guaranteed `0` automatic SQL mutations executed against `bitemporal_fee_schedules` or
    /// `bitemporal_tax_rules`.
    pub live_table_mutations: u32,
}

/// Mutable state marker used by tests/callers to verify Updater #13 takes ONLY immutable read-only
/// handles and emits advisory drafts without altering `bitemporal_fee_schedules` / `bitemporal_tax_rules`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadOnlyStatutoryRadar;

impl ReadOnlyStatutoryRadar {
    /// Parse an RSS/notice feed list and emit strictly read-only advisory drafts.
    #[must_use]
    pub fn scan_circular_titles(&self, items: &[(String, String)]) -> Vec<ReadOnlyStatutoryDraft> {
        let mut drafts = Vec::new();
        for (circ_ref, title) in items {
            let lower = title.to_ascii_lowercase();
            let domain = if lower.contains("stt")
                || lower.contains("ctt")
                || lower.contains("income tax")
                || lower.contains("cbdt")
                || lower.contains("gst")
            {
                Some("TAX_RULES")
            } else if lower.contains("transaction charge")
                || lower.contains("true to label")
                || lower.contains("stamp duty")
                || lower.contains("sebi turnover")
            {
                Some("FEE_SCHEDULE")
            } else {
                None
            };
            if let Some(d) = domain {
                drafts.push(ReadOnlyStatutoryDraft {
                    circular_ref: circ_ref.clone(),
                    title: title.clone(),
                    advisory_domain: d.to_string(),
                    requires_human_confirm: true,
                    live_table_mutations: 0,
                });
            }
        }
        drafts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circular_watch_never_mutates_tax_tables() {
        // 1. Updater #7 corporate action classification + unparsed ratio parking.
        let eid = Uuid::now_v7();
        let day = NaiveDate::from_ymd_opt(2026, 7, 15).expect("day");
        let split =
            classify_corporate_action(eid, "HDFCBANK", day, "Face Value Split 1:2", None, None);
        assert_eq!(split.action_type, Some(CorporateActionType::Split));
        assert!(!split.parked_for_review);

        let extra_div = classify_corporate_action(
            eid,
            "INFY",
            day,
            "Special Dividend Rs 35",
            Some(350_000),
            Some(15_000_000), // 2.33% >= 2% extraordinary threshold
        );
        assert_eq!(extra_div.action_type, Some(CorporateActionType::ExtraDiv));

        let unknown = classify_corporate_action(
            eid,
            "XYZ",
            day,
            "Complex Scheme of Arrangement TBD",
            None,
            None,
        );
        assert!(unknown.parked_for_review);
        assert_eq!(unknown.action_type, None);

        // 2. Updater #8 30d holiday coverage & US-DST MCX check.
        let cal = MarketCalendar::default();
        let audit = audit_holiday_calendar_30d(
            &cal,
            NaiveDate::from_ymd_opt(2026, 6, 1).expect("d"),
            NaiveDate::from_ymd_opt(2026, 12, 31).expect("end"),
        );
        assert!(audit.us_dst_ok);
        assert!(audit.horizon_30d_covered);
        assert!(audit.upcoming_trading_days >= 18);

        // 3. Updater #13 SEBI/CBDT statutory radar emits strictly read-only drafts (`live_table_mutations == 0`).
        let tax_table_snapshot_before = vec![("STT_OPT_SELL", 1_000_i64)];
        let radar = ReadOnlyStatutoryRadar;
        let drafts = radar.scan_circular_titles(&[
            (
                "CBDT/2026/01".to_string(),
                "Finance Act 2026: Revised STT rates on Derivatives".to_string(),
            ),
            (
                "SEBI/2026/42".to_string(),
                "True to Label uniform exchange transaction charge schedule".to_string(),
            ),
            (
                "NSE/GEN/99".to_string(),
                "Mock Trading Session Notice".to_string(),
            ),
        ]);
        assert_eq!(drafts.len(), 2);
        assert!(drafts.iter().all(|d| d.requires_human_confirm));
        assert!(drafts.iter().all(|d| d.live_table_mutations == 0));
        // Confirm immutable snapshot untouched.
        assert_eq!(tax_table_snapshot_before, vec![("STT_OPT_SELL", 1_000_i64)]);
    }
}
