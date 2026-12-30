//! Deterministic 5-year (`2021–2026+`) Indian historical market rules corpus seeds
//! (`lot_sizes_2021_2026`, `expiries_and_fees_2021_2026`, `fo_eligibility_2021_2026`).

/// 2021–2026+ expiry weekday shifts (Nov 2024 / Sep 2025) and Budget 2023/2024/2026 fee & tax seeds.
pub mod expiries_and_fees_2021_2026;
/// 2021–2026+ F&O stock membership intervals, Aug 2024 SEBI thresholds, and issuer lineage renames.
pub mod fo_eligibility_2021_2026;
/// 2021–2026+ Index & MCX lot sizes and multi-lot coexistence series loader.
pub mod lot_sizes_2021_2026;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::calendar::ist_date_sec_to_utc_ns;
use crate::snapshot::{RulesSnapshot, RulesSnapshotBuilder};
use crate::{RulesError, RulesExchange};

/// Audit record mirroring `m0024` `historical_rule_change_events`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoricalRuleChangeEvent {
    /// Rule domain (`LOT_SIZE`, `LOT_SIZE_BY_SERIES`, `EXPIRY_WEEKDAY`, `STT_CTT`, `EXCHANGE_TXN_FEE`, `FNO_ELIGIBILITY`, `CAS_WINDOW`).
    pub rule_domain: String,
    /// Owning exchange (`NSE`, `BSE`, `MCX`, `SEBI`).
    pub exchange: String,
    /// Target underlying symbol (if symbol-scoped).
    pub underlying: Option<String>,
    /// Optional expiry series date (`YYYYMMDD`) for multi-lot coexistence transitions.
    pub expiry_series_yyyymmdd: Option<u32>,
    /// Official circular / Finance Act reference.
    pub circular_ref: String,
    /// Canonical lowercase hex SHA-256 checksum of this event payload.
    pub source_sha256_hex: String,
    /// Effective start timestamp (UTC ns).
    pub effective_from_ns: i64,
    /// Announcement / knowledge timestamp (UTC ns).
    pub announced_at_ns: i64,
}

/// Converts `(year, month, day)` at `00:00:00 IST` into UTC nanoseconds.
#[must_use]
pub fn ist_midnight_ns(year: i32, month: u32, day: u32) -> i64 {
    let d = NaiveDate::from_ymd_opt(year, month, day).unwrap_or(NaiveDate::MIN);
    ist_date_sec_to_utc_ns(d, 0)
}

/// Computes canonical lowercase 64-char hex SHA-256 digest of a seed payload string.
#[must_use]
pub fn sha256_hex(input: &str) -> String {
    let digest = Sha256::digest(input.as_bytes());
    let mut out = String::with_capacity(64);
    for b in digest {
        use core::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Builds a fully seeded `2021–2026+` Indian [`RulesSnapshot`] combining lot sizes,
/// multi-lot coexistence series, expiry shifts, Budget 2023/2024/2026 fees & taxes,
/// SEBI True-to-Label exchange charges, issuer lineage, and Section 112A FMV entries.
///
/// # Errors
/// Returns [`RulesError`] if any seeded bi-temporal interval conflicts.
pub fn build_seeded_2021_2026_snapshot() -> Result<RulesSnapshot, RulesError> {
    let mut builder = RulesSnapshotBuilder::default();
    lot_sizes_2021_2026::seed_into_builder(&mut builder)?;
    expiries_and_fees_2021_2026::seed_into_builder(&mut builder)?;
    fo_eligibility_2021_2026::seed_into_builder(&mut builder)?;
    Ok(builder.build())
}

/// Helper converting [`RulesExchange`] to uppercase text.
#[must_use]
pub const fn exchange_label(ex: RulesExchange) -> &'static str {
    ex.as_str()
}
