//! 2021–2026+ Indian index (`NIFTY`, `BANKNIFTY`, `FINNIFTY`, `MIDCPNIFTY`, `NIFTYNXT50`,
//! `SENSEX`, `BANKEX`) & MCX (`GOLDM`, `SILVERM`, `CRUDEOILM`, `NATURALGAS`, `NATGASMINI`)
//! lot-size revisions and multi-lot coexistence loader (`tf-p1-f14-t2`).

use crate::lookup::{BiTemporalRange, ContractRule, McxTenderSchedule};
use crate::seeds::{HistoricalRuleChangeEvent, ist_midnight_ns, sha256_hex};
use crate::snapshot::RulesSnapshotBuilder;
use crate::{MarketSegment, RulesError, RulesExchange};

/// Returns all canonical 2021–2026+ contract lot-size & expiry-weekday bi-temporal rules
/// including multi-lot coexistence series overrides during Nov 2024 – Dec 2025 transitions
/// and BSE Oct 30, 2026 `SENSEX 20 -> 25` pre-staged notice for Jan 2027+.
///
/// # Errors
/// Returns [`RulesError::InvalidInterval`] if any static interval definition is malformed.
pub fn lot_size_rules_2021_2026() -> Result<Vec<ContractRule>, RulesError> {
    let t_2021 = ist_midnight_ns(2021, 1, 1);
    let t_2023_07 = ist_midnight_ns(2023, 7, 1);
    let t_2024_04_26 = ist_midnight_ns(2024, 4, 26);
    let t_2024_08_01 = ist_midnight_ns(2024, 8, 1);
    let t_2024_11_20 = ist_midnight_ns(2024, 11, 20);
    let t_2025_04_25 = ist_midnight_ns(2025, 4, 25);
    let t_2025_09_01 = ist_midnight_ns(2025, 9, 1);
    let t_2025_12_30 = ist_midnight_ns(2025, 12, 30);
    let t_2026_10_30 = ist_midnight_ns(2026, 10, 30);
    let t_2027_01_01 = ist_midnight_ns(2027, 1, 1);

    let mut rules = Vec::new();

    // Helper for index F&O rows
    let mut push_idx = |ex: RulesExchange,
                        sym: &str,
                        series: Option<u32>,
                        lot: u32,
                        strike_step: i64,
                        freeze: u32,
                        exp_wd: u8,
                        weekly: bool,
                        v0: i64,
                        v1: i64,
                        k0: i64,
                        src: &str|
     -> Result<(), RulesError> {
        rules.push(ContractRule {
            exchange: ex,
            segment: MarketSegment::Fno,
            underlying: sym.to_string(),
            expiry_series_yyyymmdd: series,
            lot_size: lot,
            tick_size_1e4: 500,
            strike_step_1e4: strike_step,
            freeze_qty: freeze,
            expiry_weekday: exp_wd,
            is_weekly_enabled: weekly,
            physical_delivery_ramp_bps: None,
            stock_fno_roll_cutoff_ist: None,
            mcx_tender_schedule: None,
            valid_range: BiTemporalRange::new(v0, v1)?,
            known_range: BiTemporalRange::unbounded_from(k0),
            source_ref: src.to_string(),
        });
        Ok(())
    };

    // NIFTY: 50 (2021) -> 25 (Apr 26, 2024) -> 75 (Nov 20, 2024, Thu weekly) -> 75 (Sep 1, 2025, Tue weekly) -> 65 (Dec 30, 2025 NSE/FAOP/70616)
    push_idx(
        RulesExchange::Nse,
        "NIFTY",
        None,
        50,
        500_000,
        1_800,
        4,
        true,
        t_2021,
        t_2024_04_26,
        t_2021,
        "NSE_NIFTY_LOT_50",
    )?;
    push_idx(
        RulesExchange::Nse,
        "NIFTY",
        None,
        25,
        500_000,
        1_800,
        4,
        true,
        t_2024_04_26,
        t_2024_11_20,
        t_2024_04_26,
        "NSE_FAOP_61394_LOT_25",
    )?;
    push_idx(
        RulesExchange::Nse,
        "NIFTY",
        None,
        75,
        500_000,
        1_800,
        4,
        true,
        t_2024_11_20,
        t_2025_09_01,
        t_2024_11_20,
        "SEBI_2024_NOV20_NIFTY_75",
    )?;
    push_idx(
        RulesExchange::Nse,
        "NIFTY",
        None,
        75,
        500_000,
        1_800,
        2,
        true,
        t_2025_09_01,
        t_2025_12_30,
        t_2025_09_01,
        "SEBI_2025_SEP01_NSE_TUE",
    )?;
    push_idx(
        RulesExchange::Nse,
        "NIFTY",
        None,
        65,
        500_000,
        1_800,
        2,
        true,
        t_2025_12_30,
        i64::MAX,
        t_2025_12_30,
        "NSE/FAOP/70616",
    )?;
    // Multi-lot coexistence example: pre-Nov-2024 quarterly NIFTY Dec 2024 / Mar 2025 legacy series retained lot=25 during transition
    push_idx(
        RulesExchange::Nse,
        "NIFTY",
        Some(20241226),
        25,
        500_000,
        1_800,
        4,
        false,
        t_2024_11_20,
        ist_midnight_ns(2024, 12, 27),
        t_2024_11_20,
        "NSE_COEXIST_NIFTY_DEC24_LOT_25",
    )?;
    push_idx(
        RulesExchange::Nse,
        "NIFTY",
        Some(20250327),
        25,
        500_000,
        1_800,
        4,
        false,
        t_2024_11_20,
        ist_midnight_ns(2025, 3, 28),
        t_2024_11_20,
        "NSE_COEXIST_NIFTY_MAR25_LOT_25",
    )?;

    // BANKNIFTY: 25 (2021) -> 15 (Jul 2023, Wed weekly) -> 30 (Nov 20, 2024, monthly only) -> 35 (Apr 25, 2025) -> 35 (Sep 1, 2025 Tue) -> 30 (Dec 30, 2025 NSE/FAOP/70616)
    push_idx(
        RulesExchange::Nse,
        "BANKNIFTY",
        None,
        25,
        1_000_000,
        900,
        4,
        true,
        t_2021,
        t_2023_07,
        t_2021,
        "NSE_BNF_LOT_25",
    )?;
    push_idx(
        RulesExchange::Nse,
        "BANKNIFTY",
        None,
        15,
        1_000_000,
        900,
        3,
        true,
        t_2023_07,
        t_2024_11_20,
        t_2023_07,
        "NSE_BNF_LOT_15",
    )?;
    push_idx(
        RulesExchange::Nse,
        "BANKNIFTY",
        None,
        30,
        1_000_000,
        900,
        3,
        false,
        t_2024_11_20,
        t_2025_04_25,
        t_2024_11_20,
        "SEBI_2024_NOV20_BNF_30",
    )?;
    push_idx(
        RulesExchange::Nse,
        "BANKNIFTY",
        None,
        35,
        1_000_000,
        900,
        3,
        false,
        t_2025_04_25,
        t_2025_09_01,
        t_2025_04_25,
        "NSE_2025_APR_BNF_35",
    )?;
    push_idx(
        RulesExchange::Nse,
        "BANKNIFTY",
        None,
        35,
        1_000_000,
        900,
        2,
        false,
        t_2025_09_01,
        t_2025_12_30,
        t_2025_09_01,
        "SEBI_2025_SEP01_NSE_TUE",
    )?;
    push_idx(
        RulesExchange::Nse,
        "BANKNIFTY",
        None,
        30,
        1_000_000,
        900,
        2,
        false,
        t_2025_12_30,
        i64::MAX,
        t_2025_12_30,
        "NSE/FAOP/70616",
    )?;
    // Multi-lot coexistence: legacy BANKNIFTY Dec 2024 quarterly series kept lot=15 while new Jan 2025 series had lot=30
    push_idx(
        RulesExchange::Nse,
        "BANKNIFTY",
        Some(20241224),
        15,
        1_000_000,
        900,
        3,
        false,
        t_2024_11_20,
        ist_midnight_ns(2024, 12, 25),
        t_2024_11_20,
        "NSE_COEXIST_BNF_DEC24_LOT_15",
    )?;

    // FINNIFTY: 40 (2021) -> 25 (Aug 2024) -> 65 (Nov 20, 2024, monthly) -> 60 (Dec 30, 2025 NSE/FAOP/70616)
    push_idx(
        RulesExchange::Nse,
        "FINNIFTY",
        None,
        40,
        500_000,
        1_800,
        2,
        true,
        t_2021,
        t_2024_08_01,
        t_2021,
        "NSE_FINNIFTY_LOT_40",
    )?;
    push_idx(
        RulesExchange::Nse,
        "FINNIFTY",
        None,
        25,
        500_000,
        1_800,
        2,
        true,
        t_2024_08_01,
        t_2024_11_20,
        t_2024_08_01,
        "NSE_FINNIFTY_LOT_25",
    )?;
    push_idx(
        RulesExchange::Nse,
        "FINNIFTY",
        None,
        65,
        500_000,
        1_800,
        2,
        false,
        t_2024_11_20,
        t_2025_12_30,
        t_2024_11_20,
        "SEBI_2024_NOV20_FINNIFTY_65",
    )?;
    push_idx(
        RulesExchange::Nse,
        "FINNIFTY",
        None,
        60,
        500_000,
        1_800,
        2,
        false,
        t_2025_12_30,
        i64::MAX,
        t_2025_12_30,
        "NSE/FAOP/70616",
    )?;

    // MIDCPNIFTY: 75 (2021) -> 50 (Apr 2024) -> 120 (Nov 20, 2024) -> 140 (Apr 2025) -> 140 (Sep 2025 Tue) -> 120 (Dec 30, 2025)
    push_idx(
        RulesExchange::Nse,
        "MIDCPNIFTY",
        None,
        75,
        250_000,
        2_800,
        1,
        true,
        t_2021,
        t_2024_04_26,
        t_2021,
        "NSE_MIDCP_LOT_75",
    )?;
    push_idx(
        RulesExchange::Nse,
        "MIDCPNIFTY",
        None,
        50,
        250_000,
        2_800,
        1,
        true,
        t_2024_04_26,
        t_2024_11_20,
        t_2024_04_26,
        "NSE_MIDCP_LOT_50",
    )?;
    push_idx(
        RulesExchange::Nse,
        "MIDCPNIFTY",
        None,
        120,
        250_000,
        2_800,
        1,
        false,
        t_2024_11_20,
        t_2025_04_25,
        t_2024_11_20,
        "SEBI_2024_NOV20_MIDCP_120",
    )?;
    push_idx(
        RulesExchange::Nse,
        "MIDCPNIFTY",
        None,
        140,
        250_000,
        2_800,
        1,
        false,
        t_2025_04_25,
        t_2025_09_01,
        t_2025_04_25,
        "NSE_2025_APR_MIDCP_140",
    )?;
    push_idx(
        RulesExchange::Nse,
        "MIDCPNIFTY",
        None,
        140,
        250_000,
        2_800,
        2,
        false,
        t_2025_09_01,
        t_2025_12_30,
        t_2025_09_01,
        "SEBI_2025_SEP01_NSE_TUE",
    )?;
    push_idx(
        RulesExchange::Nse,
        "MIDCPNIFTY",
        None,
        120,
        250_000,
        2_800,
        2,
        false,
        t_2025_12_30,
        i64::MAX,
        t_2025_12_30,
        "NSE/FAOP/70616",
    )?;

    // NIFTYNXT50: 10 (2021) -> 25 (Nov 20, 2024, unchanged in Dec 2025)
    push_idx(
        RulesExchange::Nse,
        "NIFTYNXT50",
        None,
        10,
        1_000_000,
        1_000,
        5,
        false,
        t_2021,
        t_2024_11_20,
        t_2021,
        "NSE_NXT50_LOT_10",
    )?;
    push_idx(
        RulesExchange::Nse,
        "NIFTYNXT50",
        None,
        25,
        1_000_000,
        1_000,
        2,
        false,
        t_2024_11_20,
        i64::MAX,
        t_2024_11_20,
        "SEBI_2024_NOV20_NXT50_25",
    )?;

    // SENSEX (BSE): 10 (2021, Fri) -> 20 (Nov 20, 2024, Tue) -> 20 (Sep 1, 2025, Thu) -> 25 (Jan 2027+, announced Oct 30, 2026)
    push_idx(
        RulesExchange::Bse,
        "SENSEX",
        None,
        10,
        1_000_000,
        1_000,
        5,
        true,
        t_2021,
        t_2024_11_20,
        t_2021,
        "BSE_SENSEX_LOT_10",
    )?;
    push_idx(
        RulesExchange::Bse,
        "SENSEX",
        None,
        20,
        1_000_000,
        1_000,
        2,
        true,
        t_2024_11_20,
        t_2025_09_01,
        t_2024_11_20,
        "SEBI_2024_NOV20_SENSEX_20",
    )?;
    push_idx(
        RulesExchange::Bse,
        "SENSEX",
        None,
        20,
        1_000_000,
        1_000,
        4,
        true,
        t_2025_09_01,
        t_2027_01_01,
        t_2025_09_01,
        "SEBI_2025_SEP01_BSE_THU",
    )?;
    push_idx(
        RulesExchange::Bse,
        "SENSEX",
        None,
        25,
        1_000_000,
        1_000,
        4,
        true,
        t_2027_01_01,
        i64::MAX,
        t_2026_10_30,
        "BSE_2026_OCT30_SENSEX_25",
    )?;

    // BANKEX (BSE): 15 (2021, Mon weekly) -> 30 (Nov 20, 2024, monthly)
    push_idx(
        RulesExchange::Bse,
        "BANKEX",
        None,
        15,
        1_000_000,
        900,
        1,
        true,
        t_2021,
        t_2024_11_20,
        t_2021,
        "BSE_BANKEX_LOT_15",
    )?;
    push_idx(
        RulesExchange::Bse,
        "BANKEX",
        None,
        30,
        1_000_000,
        900,
        4,
        false,
        t_2024_11_20,
        i64::MAX,
        t_2024_11_20,
        "SEBI_2024_NOV20_BANKEX_30",
    )?;

    // MCX Commodities (GOLDM=100g, SILVERM=5kg, CRUDEOILM=10 BBL, CRUDEOIL=100 BBL, NATURALGAS=1500, NATGASMINI=250, GOLD=1000g, SILVER=30kg)
    let mcx_tender = Some(McxTenderSchedule {
        ramp_bps: [2_500, 5_000, 7_500, 10_000],
        autoclose_ist: "T-2 21:00".to_string(),
    });
    for (sym, lot, tick, strike_step, freeze, deliverable) in [
        ("GOLDM", 100u32, 10_000i64, 1_000_000i64, 500u32, true),
        ("GOLD", 1_000, 10_000, 1_000_000, 100, true),
        ("SILVERM", 5, 10_000, 2_500_000, 600, true),
        ("SILVER", 30, 10_000, 2_500_000, 100, true),
        ("CRUDEOILM", 10, 10_000, 500_000, 500, false),
        ("CRUDEOIL", 100, 10_000, 500_000, 100, false),
        ("NATURALGAS", 1_500, 1_000, 50_000, 60, false),
        ("NATGASMINI", 250, 1_000, 50_000, 240, false),
    ] {
        rules.push(ContractRule {
            exchange: RulesExchange::Mcx,
            segment: MarketSegment::Com,
            underlying: sym.to_string(),
            expiry_series_yyyymmdd: None,
            lot_size: lot,
            tick_size_1e4: tick,
            strike_step_1e4: strike_step,
            freeze_qty: freeze,
            expiry_weekday: 5,
            is_weekly_enabled: false,
            physical_delivery_ramp_bps: None,
            stock_fno_roll_cutoff_ist: None,
            mcx_tender_schedule: if deliverable {
                mcx_tender.clone()
            } else {
                None
            },
            valid_range: BiTemporalRange::unbounded_from(t_2021),
            known_range: BiTemporalRange::unbounded_from(t_2021),
            source_ref: format!("MCX_BASELINE_{sym}"),
        });
    }

    Ok(rules)
}

/// Emits idempotent SHA-256-keyed `historical_rule_change_events` for all seeded lot-size revisions.
///
/// # Errors
/// Returns [`RulesError`] if seed construction fails.
pub fn lot_size_change_events_2021_2026() -> Result<Vec<HistoricalRuleChangeEvent>, RulesError> {
    let rules = lot_size_rules_2021_2026()?;
    let mut events = Vec::with_capacity(rules.len());
    for r in rules {
        let domain = if r.expiry_series_yyyymmdd.is_some() {
            "LOT_SIZE_BY_SERIES"
        } else {
            "LOT_SIZE"
        };
        let payload = format!(
            "{}:{}:{}:{:?}:{}:{}:{}",
            domain,
            r.exchange.as_str(),
            r.underlying,
            r.expiry_series_yyyymmdd,
            r.lot_size,
            r.valid_range.start_ns,
            r.source_ref
        );
        events.push(HistoricalRuleChangeEvent {
            rule_domain: domain.to_string(),
            exchange: r.exchange.as_str().to_string(),
            underlying: Some(r.underlying),
            expiry_series_yyyymmdd: r.expiry_series_yyyymmdd,
            circular_ref: r.source_ref,
            source_sha256_hex: sha256_hex(&payload),
            effective_from_ns: r.valid_range.start_ns,
            announced_at_ns: r.known_range.start_ns,
        });
    }
    Ok(events)
}

/// Loads all 2021–2026+ index & MCX lot-size and multi-lot coexistence rules into `builder`.
///
/// # Errors
/// Returns [`RulesError`] on any overlap violation.
pub fn seed_into_builder(builder: &mut RulesSnapshotBuilder) -> Result<(), RulesError> {
    for rule in lot_size_rules_2021_2026()? {
        builder.add_contract_rule(rule)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lookup::BiTemporalPoint;
    use crate::snapshot::RulesProvider;

    #[test]
    fn resolves_nifty_banknifty_sensex_mcx_and_multilot_coexistence() {
        let mut b = RulesSnapshotBuilder::default();
        seed_into_builder(&mut b).expect("seed lots");
        let snap = b.build();

        // NIFTY timeline: 50 (2023) -> 25 (May 2024) -> 75 (Dec 2024 new series) -> 65 (Jan 2026)
        assert_eq!(
            snap.contract_rule_as_of(
                RulesExchange::Nse,
                MarketSegment::Fno,
                "NIFTY",
                None,
                BiTemporalPoint::as_of(ist_midnight_ns(2023, 6, 15))
            )
            .map(|r| r.lot_size),
            Some(50)
        );
        assert_eq!(
            snap.contract_rule_as_of(
                RulesExchange::Nse,
                MarketSegment::Fno,
                "NIFTY",
                None,
                BiTemporalPoint::as_of(ist_midnight_ns(2024, 5, 10))
            )
            .map(|r| r.lot_size),
            Some(25)
        );
        // Same day Dec 5, 2024: new weekly series = 75, legacy Dec 26 2024 coexistence series = 25!
        let dec5_2024 = BiTemporalPoint::as_of(ist_midnight_ns(2024, 12, 5));
        assert_eq!(
            snap.contract_rule_as_of(
                RulesExchange::Nse,
                MarketSegment::Fno,
                "NIFTY",
                None,
                dec5_2024
            )
            .map(|r| r.lot_size),
            Some(75)
        );
        assert_eq!(
            snap.contract_rule_as_of(
                RulesExchange::Nse,
                MarketSegment::Fno,
                "NIFTY",
                Some(20241226),
                dec5_2024
            )
            .map(|r| r.lot_size),
            Some(25)
        );
        assert_eq!(
            snap.contract_rule_as_of(
                RulesExchange::Nse,
                MarketSegment::Fno,
                "NIFTY",
                None,
                BiTemporalPoint::as_of(ist_midnight_ns(2026, 2, 1))
            )
            .map(|r| r.lot_size),
            Some(65)
        );

        // SENSEX BSE notice Oct 30, 2026 for Jan 2027+ is invisible in June 2026 knowledge, visible in Nov 2026 what-if!
        let jan10_2027 = ist_midnight_ns(2027, 1, 10);
        assert!(
            snap.contract_rule_as_of(
                RulesExchange::Bse,
                MarketSegment::Fno,
                "SENSEX",
                None,
                BiTemporalPoint::what_if(jan10_2027, ist_midnight_ns(2026, 6, 1))
            )
            .is_none()
        );
        assert_eq!(
            snap.contract_rule_as_of(
                RulesExchange::Bse,
                MarketSegment::Fno,
                "SENSEX",
                None,
                BiTemporalPoint::what_if(jan10_2027, ist_midnight_ns(2026, 11, 1))
            )
            .map(|r| r.lot_size),
            Some(25)
        );

        // MCX mini lots
        for (sym, expected) in [
            ("GOLDM", 100u32),
            ("SILVERM", 5),
            ("CRUDEOILM", 10),
            ("NATURALGAS", 1_500),
            ("NATGASMINI", 250),
        ] {
            assert_eq!(
                snap.contract_rule_as_of(
                    RulesExchange::Mcx,
                    MarketSegment::Com,
                    sym,
                    None,
                    BiTemporalPoint::as_of(ist_midnight_ns(2026, 5, 1))
                )
                .map(|r| r.lot_size),
                Some(expected)
            );
        }

        let events = lot_size_change_events_2021_2026().expect("events");
        assert!(events.len() >= 25);
        assert!(events.iter().all(|e| e.source_sha256_hex.len() == 64));
    }
}
