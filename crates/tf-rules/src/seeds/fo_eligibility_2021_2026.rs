//! 2021–2026+ NSE F&O stock membership intervals (zero survivorship bias), Aug 30, 2024
//! SEBI enhanced eligibility thresholds (`MQSOS`, `MWPL`, `ADDV`, 16th-of-month PSF cadence),
//! issuer symbol renames (`ZOMATO -> ETERNAL`), and verified Jan 31, 2018 FMV samples
//! (`tf-p1-f14-t4`).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::lookup::{BiTemporalRange, GrandfatheredFmv, SymbolLineage};
use crate::seeds::ist_midnight_ns;
use crate::snapshot::RulesSnapshotBuilder;
use crate::{RulesError, RulesExchange};

/// SEBI single-stock F&O eligibility thresholds (integer paise — zero floats).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SebiFoEligibilityThresholds {
    /// Median Quarter-Sigma Order Size in paise (`₹25L` pre-Aug-2024 -> `₹75L` post-Aug-2024).
    pub mqsos_paise: i64,
    /// Market-Wide Position Limit in paise (`₹500Cr` -> `₹1,500Cr`).
    pub mwpl_paise: i64,
    /// Average Daily Delivery Value in paise (`₹10Cr` -> `₹35Cr`).
    pub addv_paise: i64,
    /// Day-of-month PSF review cadence (`16` post-Aug-30-2024).
    pub psf_review_day_of_month: u8,
}

/// Returns SEBI single-stock F&O entry/retention thresholds active on `effective_ts_ns`.
#[must_use]
pub fn sebi_fo_thresholds_as_of(effective_ts_ns: i64) -> SebiFoEligibilityThresholds {
    let aug30_2024 = ist_midnight_ns(2024, 8, 30);
    if effective_ts_ns >= aug30_2024 {
        SebiFoEligibilityThresholds {
            mqsos_paise: 750_000_000,      // ₹75 Lakh
            mwpl_paise: 1_500_000_000_000, // ₹1,500 Crore
            addv_paise: 35_000_000_000,    // ₹35 Crore
            psf_review_day_of_month: 16,
        }
    } else {
        SebiFoEligibilityThresholds {
            mqsos_paise: 250_000_000,    // ₹25 Lakh
            mwpl_paise: 500_000_000_000, // ₹500 Crore
            addv_paise: 10_000_000_000,  // ₹10 Crore
            psf_review_day_of_month: 1,
        }
    }
}

/// Point-in-time F&O stock membership interval (`active_fno_membership`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoMembershipInterval {
    /// Persistent issuer entity UUID.
    pub entity_id: Uuid,
    /// Exchange (`NSE`).
    pub exchange: RulesExchange,
    /// Symbol active during this membership interval.
    pub symbol: String,
    /// 12-character ISIN.
    pub isin: String,
    /// Effective F&O membership window `[included_from, excluded_at)`.
    pub valid_range: BiTemporalRange,
    /// Knowledge window.
    pub known_range: BiTemporalRange,
    /// Official NSE circular reference.
    pub circular_ref: String,
    /// Reason if excluded (e.g., `"SEBI_AUG2024_PSF_EXIT"`, `"MERGER_DELIST"`).
    pub exit_reason: Option<String>,
}

/// Deterministic issuer UUIDs for canonical NSE stocks & rename tests.
#[must_use]
pub fn deterministic_entity_uuid(isin: &str) -> Uuid {
    let hash = blake3::hash(isin.as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&hash.as_bytes()[..16]);
    Uuid::from_bytes(bytes)
}

/// Returns seeded 2021–2026+ F&O stock membership intervals capturing additions, exclusions,
/// mergers (`HDFC -> HDFCBANK`), and renames (`ZOMATO -> ETERNAL`) with zero survivorship bias.
///
/// # Errors
/// Returns [`RulesError::InvalidInterval`] if any static interval is malformed.
pub fn fo_membership_intervals_2021_2026() -> Result<Vec<FoMembershipInterval>, RulesError> {
    let t_2021 = ist_midnight_ns(2021, 1, 1);
    let t_2023_07_13 = ist_midnight_ns(2023, 7, 13);
    let t_2024_11_29 = ist_midnight_ns(2024, 11, 29);
    let t_2025_04_09 = ist_midnight_ns(2025, 4, 9);
    let t_2025_01_31 = ist_midnight_ns(2025, 1, 31);

    let zomato_id = deterministic_entity_uuid("INE758T01015");
    let hdfc_id = deterministic_entity_uuid("INE001A01036");

    let mut rows = vec![
        // Persistent Tier-1 blue-chip F&O names (2021..infinity)
        FoMembershipInterval {
            entity_id: deterministic_entity_uuid("INE002A01018"),
            exchange: RulesExchange::Nse,
            symbol: "RELIANCE".to_string(),
            isin: "INE002A01018".to_string(),
            valid_range: BiTemporalRange::unbounded_from(t_2021),
            known_range: BiTemporalRange::unbounded_from(t_2021),
            circular_ref: "NSE_FO_CORE_2021".to_string(),
            exit_reason: None,
        },
        FoMembershipInterval {
            entity_id: deterministic_entity_uuid("INE040A01034"),
            exchange: RulesExchange::Nse,
            symbol: "HDFCBANK".to_string(),
            isin: "INE040A01034".to_string(),
            valid_range: BiTemporalRange::unbounded_from(t_2021),
            known_range: BiTemporalRange::unbounded_from(t_2021),
            circular_ref: "NSE_FO_CORE_2021".to_string(),
            exit_reason: None,
        },
        FoMembershipInterval {
            entity_id: deterministic_entity_uuid("INE009A01021"),
            exchange: RulesExchange::Nse,
            symbol: "INFY".to_string(),
            isin: "INE009A01021".to_string(),
            valid_range: BiTemporalRange::unbounded_from(t_2021),
            known_range: BiTemporalRange::unbounded_from(t_2021),
            circular_ref: "NSE_FO_CORE_2021".to_string(),
            exit_reason: None,
        },
        FoMembershipInterval {
            entity_id: deterministic_entity_uuid("INE467B01029"),
            exchange: RulesExchange::Nse,
            symbol: "TCS".to_string(),
            isin: "INE467B01029".to_string(),
            valid_range: BiTemporalRange::unbounded_from(t_2021),
            known_range: BiTemporalRange::unbounded_from(t_2021),
            circular_ref: "NSE_FO_CORE_2021".to_string(),
            exit_reason: None,
        },
        FoMembershipInterval {
            entity_id: deterministic_entity_uuid("INE090A01021"),
            exchange: RulesExchange::Nse,
            symbol: "ICICIBANK".to_string(),
            isin: "INE090A01021".to_string(),
            valid_range: BiTemporalRange::unbounded_from(t_2021),
            known_range: BiTemporalRange::unbounded_from(t_2021),
            circular_ref: "NSE_FO_CORE_2021".to_string(),
            exit_reason: None,
        },
        FoMembershipInterval {
            entity_id: deterministic_entity_uuid("INE062A01020"),
            exchange: RulesExchange::Nse,
            symbol: "SBIN".to_string(),
            isin: "INE062A01020".to_string(),
            valid_range: BiTemporalRange::unbounded_from(t_2021),
            known_range: BiTemporalRange::unbounded_from(t_2021),
            circular_ref: "NSE_FO_CORE_2021".to_string(),
            exit_reason: None,
        },
        // Delisted via merger: HDFC exited F&O on Jul 13, 2023
        FoMembershipInterval {
            entity_id: hdfc_id,
            exchange: RulesExchange::Nse,
            symbol: "HDFC".to_string(),
            isin: "INE001A01036".to_string(),
            valid_range: BiTemporalRange::new(t_2021, t_2023_07_13)?,
            known_range: BiTemporalRange::unbounded_from(t_2021),
            circular_ref: "NSE_FAOP_57422_HDFC_MERGER".to_string(),
            exit_reason: Some("MERGER_INTO_HDFCBANK".to_string()),
        },
        // Excluded post Aug 2024 SEBI enhanced eligibility review (example: METROPOLIS exited Jan 31, 2025)
        FoMembershipInterval {
            entity_id: deterministic_entity_uuid("INE112L01020"),
            exchange: RulesExchange::Nse,
            symbol: "METROPOLIS".to_string(),
            isin: "INE112L01020".to_string(),
            valid_range: BiTemporalRange::new(t_2021, t_2025_01_31)?,
            known_range: BiTemporalRange::unbounded_from(t_2021),
            circular_ref: "NSE_FAOP_SEBI_PSF_EXIT_2025".to_string(),
            exit_reason: Some("SEBI_AUG2024_PSF_EXIT".to_string()),
        },
        // Added Nov 29, 2024 as ZOMATO, then renamed to ETERNAL on Apr 9, 2025 under the SAME entity_id!
        FoMembershipInterval {
            entity_id: zomato_id,
            exchange: RulesExchange::Nse,
            symbol: "ZOMATO".to_string(),
            isin: "INE758T01015".to_string(),
            valid_range: BiTemporalRange::new(t_2024_11_29, t_2025_04_09)?,
            known_range: BiTemporalRange::unbounded_from(t_2024_11_29),
            circular_ref: "NSE_FO_ADD_NOV2024_ZOMATO".to_string(),
            exit_reason: Some("RENAMED_TO_ETERNAL".to_string()),
        },
        FoMembershipInterval {
            entity_id: zomato_id,
            exchange: RulesExchange::Nse,
            symbol: "ETERNAL".to_string(),
            isin: "INE758T01015".to_string(),
            valid_range: BiTemporalRange::unbounded_from(t_2025_04_09),
            known_range: BiTemporalRange::unbounded_from(t_2025_04_09),
            circular_ref: "NSE_RENAME_2025_ZOMATO_TO_ETERNAL".to_string(),
            exit_reason: None,
        },
    ];
    rows.sort_by(|a, b| (a.exchange, a.symbol.as_str()).cmp(&(b.exchange, b.symbol.as_str())));
    Ok(rows)
}

/// Seeds issuer symbol lineage (incl. `ZOMATO -> ETERNAL`) and baseline Section 112A
/// Jan 31, 2018 grandfathered FMV rows into `builder`.
///
/// # Errors
/// Returns [`RulesError`] on any overlap violation.
pub fn seed_into_builder(builder: &mut RulesSnapshotBuilder) -> Result<(), RulesError> {
    let t_2021 = ist_midnight_ns(2021, 1, 1);
    let t_2025_04_09 = ist_midnight_ns(2025, 4, 9);
    let zomato_id = deterministic_entity_uuid("INE758T01015");

    builder.add_symbol_lineage(SymbolLineage {
        entity_id: zomato_id,
        exchange: RulesExchange::Nse,
        symbol: "ZOMATO".to_string(),
        isin: "INE758T01015".to_string(),
        valid_range: BiTemporalRange::new(t_2021, t_2025_04_09)?,
        known_range: BiTemporalRange::unbounded_from(t_2021),
    })?;
    builder.add_symbol_lineage(SymbolLineage {
        entity_id: zomato_id,
        exchange: RulesExchange::Nse,
        symbol: "ETERNAL".to_string(),
        isin: "INE758T01015".to_string(),
        valid_range: BiTemporalRange::unbounded_from(t_2025_04_09),
        known_range: BiTemporalRange::unbounded_from(t_2025_04_09),
    })?;

    for (sym, isin, fmv_high_1e4) in [
        ("RELIANCE", "INE002A01018", 9_775_000i64),
        ("INFY", "INE009A01021", 11_760_000),
        ("TCS", "INE467B01029", 31_580_000),
        ("HDFCBANK", "INE040A01034", 20_140_000),
    ] {
        let eid = deterministic_entity_uuid(isin);
        builder.add_symbol_lineage(SymbolLineage {
            entity_id: eid,
            exchange: RulesExchange::Nse,
            symbol: sym.to_string(),
            isin: isin.to_string(),
            valid_range: BiTemporalRange::unbounded_from(t_2021),
            known_range: BiTemporalRange::unbounded_from(t_2021),
        })?;
        builder.add_grandfathered_fmv(GrandfatheredFmv {
            isin: isin.to_string(),
            entity_id: eid,
            exchange: RulesExchange::Nse,
            symbol_on_date: sym.to_string(),
            fmv_high_1e4,
            source_ref: "NSE_BHAVCOPY_20180131".to_string(),
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lookup::BiTemporalPoint;
    use crate::snapshot::RulesProvider;

    #[test]
    fn sebi_aug2024_thresholds_and_zomato_eternal_lineage_preserve_entity_id() {
        let pre = sebi_fo_thresholds_as_of(ist_midnight_ns(2024, 8, 29));
        let post = sebi_fo_thresholds_as_of(ist_midnight_ns(2024, 8, 30));
        assert_eq!(pre.mqsos_paise, 250_000_000);
        assert_eq!(post.mqsos_paise, 750_000_000);
        assert_eq!(post.mwpl_paise, 1_500_000_000_000);
        assert_eq!(post.addv_paise, 35_000_000_000);
        assert_eq!(post.psf_review_day_of_month, 16);

        let mut b = RulesSnapshotBuilder::default();
        seed_into_builder(&mut b).expect("seed");
        let snap = b.build();

        let id_old = snap
            .resolve_entity_id(
                RulesExchange::Nse,
                "ZOMATO",
                BiTemporalPoint::as_of(ist_midnight_ns(2025, 1, 10)),
            )
            .expect("zomato");
        let id_new = snap
            .resolve_entity_id(
                RulesExchange::Nse,
                "ETERNAL",
                BiTemporalPoint::as_of(ist_midnight_ns(2025, 5, 10)),
            )
            .expect("eternal");
        assert_eq!(id_old, id_new);
        assert_eq!(snap.fmv_2018_01_31("INE002A01018"), Some(9_775_000));
    }
}
