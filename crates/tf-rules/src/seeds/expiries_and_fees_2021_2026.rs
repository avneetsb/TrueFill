//! 2021–2026+ Indian expiry weekday transitions (Nov 2024 rationalization, Sep 2025 NSE Tuesday /
//! BSE Thursday alignment), Union Budget 2023/2024/2026 STT/CTT & income-tax transitions, and
//! SEBI Oct 1, 2024 True-to-Label flat exchange transaction fees strictly in integer `rate_1e8` / `bps`
//! (`tf-p1-f14-t3`).

use chrono::{Datelike, NaiveDate, Weekday};

use crate::calendar::{MarketCalendar, ist_date_sec_to_utc_ns};
use crate::lookup::{
    BiTemporalRange, FeeInstrumentKind, FeeKind, FeeScheduleEntry, FeeSide, SttExerciseBase,
    TaxRuleEntry, TaxRuleKind, TaxRuleScope,
};
use crate::seeds::ist_midnight_ns;
use crate::snapshot::RulesSnapshotBuilder;
use crate::{MarketSegment, RulesError, RulesExchange};

/// Resolves the statutory weekly expiry weekday (`1=Mon..5=Fri`) and weekly-contract eligibility
/// for an index across the three SEBI eras (`2021–2024-11-19`, `2024-11-20..2025-08-31`, `2025-09-01+`).
#[must_use]
pub fn index_expiry_rule_as_of(
    exchange: RulesExchange,
    underlying: &str,
    date: NaiveDate,
) -> (Weekday, bool) {
    let nov20_2024 = NaiveDate::from_ymd_opt(2024, 11, 20).unwrap_or(NaiveDate::MIN);
    let sep01_2025 = NaiveDate::from_ymd_opt(2025, 9, 1).unwrap_or(NaiveDate::MIN);

    if date >= sep01_2025 {
        match (exchange, underlying) {
            (RulesExchange::Nse, "NIFTY") => (Weekday::Tue, true),
            (RulesExchange::Nse, _) => (Weekday::Tue, false),
            (RulesExchange::Bse, "SENSEX") => (Weekday::Thu, true),
            (RulesExchange::Bse, _) => (Weekday::Thu, false),
            _ => (Weekday::Fri, false),
        }
    } else if date >= nov20_2024 {
        match (exchange, underlying) {
            (RulesExchange::Nse, "NIFTY") => (Weekday::Thu, true),
            (RulesExchange::Nse, "BANKNIFTY") => (Weekday::Wed, false),
            (RulesExchange::Nse, "FINNIFTY") => (Weekday::Tue, false),
            (RulesExchange::Nse, "MIDCPNIFTY") => (Weekday::Mon, false),
            (RulesExchange::Bse, "SENSEX") => (Weekday::Tue, true),
            (RulesExchange::Bse, "BANKEX") => (Weekday::Mon, false),
            _ => (Weekday::Thu, false),
        }
    } else {
        match (exchange, underlying) {
            (RulesExchange::Nse, "NIFTY") => (Weekday::Thu, true),
            (RulesExchange::Nse, "BANKNIFTY") => (Weekday::Wed, true),
            (RulesExchange::Nse, "FINNIFTY") => (Weekday::Tue, true),
            (RulesExchange::Nse, "MIDCPNIFTY") => (Weekday::Mon, true),
            (RulesExchange::Bse, "SENSEX") => (Weekday::Fri, true),
            (RulesExchange::Bse, "BANKEX") => (Weekday::Mon, true),
            _ => (Weekday::Thu, false),
        }
    }
}

/// Applies exchange holiday rollback (`PREV_TRADING_DAY`) recursively when a scheduled expiry
/// date lands on an exchange holiday or weekend.
#[must_use]
pub fn resolve_expiry_with_holiday_rollback(
    calendar: &MarketCalendar,
    exchange: RulesExchange,
    segment: MarketSegment,
    nominal_expiry: NaiveDate,
    knowledge_ts_ns: i64,
) -> NaiveDate {
    let mut d = nominal_expiry;
    for _ in 0..14 {
        if calendar.is_trading_day(exchange, segment, d, knowledge_ts_ns) {
            return d;
        }
        if let Some(prev) = d.pred_opt() {
            d = prev;
        } else {
            break;
        }
    }
    d
}

/// Resolves the active expiry date in the week of `ref_date` (or monthly last weekday if weekly discontinued)
/// with holiday rollback applied.
#[must_use]
pub fn active_expiry_date(
    calendar: &MarketCalendar,
    exchange: RulesExchange,
    underlying: &str,
    ref_date: NaiveDate,
) -> NaiveDate {
    let (target_wd, _weekly) = index_expiry_rule_as_of(exchange, underlying, ref_date);
    let diff = (i64::from(target_wd.num_days_from_monday())
        - i64::from(ref_date.weekday().num_days_from_monday())
        + 7)
        % 7;
    let nominal = ref_date + chrono::Duration::days(diff);
    let know_ns = ist_date_sec_to_utc_ns(ref_date, 9 * 3_600);
    resolve_expiry_with_holiday_rollback(calendar, exchange, MarketSegment::Fno, nominal, know_ns)
}

/// Returns complete bi-temporal Indian statutory fee schedule entries (`2018-01-01` through `2026+`)
/// covering pre-Sept-2019 `CONTRACT_VALUE` exercise STT, Budget 2023, Oct 1 2024 Budget 2024 +
/// SEBI True-to-Label flat exchange txn charges, and Apr 1 2026 Union Budget 2026 (`0.05%` FUT /
/// `0.15%` OPT STT) strictly in integer `rate_1e8`.
///
/// # Errors
/// Returns [`RulesError::InvalidInterval`] if any static interval is malformed.
pub fn fee_schedule_entries_2021_2026() -> Result<Vec<FeeScheduleEntry>, RulesError> {
    let t_2018 = ist_midnight_ns(2018, 1, 1);
    let t_2019_09_01 = ist_midnight_ns(2019, 9, 1);
    let t_2023_04_01 = ist_midnight_ns(2023, 4, 1);
    let t_2024_10_01 = ist_midnight_ns(2024, 10, 1);
    let t_2026_04_01 = ist_midnight_ns(2026, 4, 1);

    let mut out = Vec::new();
    let mut add = |ex: RulesExchange,
                   seg: MarketSegment,
                   kind: FeeInstrumentKind,
                   side: FeeSide,
                   fee_kind: FeeKind,
                   rate_1e8: i64,
                   stt_base: Option<SttExerciseBase>,
                   gst_taxable: bool,
                   v0: i64,
                   v1: i64,
                   src: &str|
     -> Result<(), RulesError> {
        out.push(FeeScheduleEntry {
            exchange: ex,
            segment: seg,
            instrument_kind: kind,
            side,
            fee_kind,
            rate_1e8,
            stt_exercise_base: stt_base,
            gst_taxable,
            valid_range: BiTemporalRange::new(v0, v1)?,
            known_range: BiTemporalRange::unbounded_from(t_2018),
            source_ref: src.to_string(),
        });
        Ok(())
    };

    for ex in [RulesExchange::Nse, RulesExchange::Bse] {
        // Equity STT (CNC 0.10% both, MIS 0.025% sell)
        add(
            ex,
            MarketSegment::Eq,
            FeeInstrumentKind::EqCnc,
            FeeSide::Both,
            FeeKind::Stt,
            100_000,
            None,
            false,
            t_2018,
            i64::MAX,
            "FINANCE_ACT_EQ_CNC_STT",
        )?;
        add(
            ex,
            MarketSegment::Eq,
            FeeInstrumentKind::EqMis,
            FeeSide::Sell,
            FeeKind::Stt,
            25_000,
            None,
            false,
            t_2018,
            i64::MAX,
            "FINANCE_ACT_EQ_MIS_STT",
        )?;

        // F&O Futures STT: 0.01% -> 0.0125% (Budget 2023) -> 0.02% (Budget 2024 Oct 1) -> 0.05% (Budget 2026 Apr 1)
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::Fut,
            FeeSide::Sell,
            FeeKind::Stt,
            10_000,
            None,
            false,
            t_2018,
            t_2023_04_01,
            "PRE_2023_FUT_STT",
        )?;
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::Fut,
            FeeSide::Sell,
            FeeKind::Stt,
            12_500,
            None,
            false,
            t_2023_04_01,
            t_2024_10_01,
            "UNION_BUDGET_2023_FUT_STT",
        )?;
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::Fut,
            FeeSide::Sell,
            FeeKind::Stt,
            20_000,
            None,
            false,
            t_2024_10_01,
            t_2026_04_01,
            "UNION_BUDGET_2024_FUT_STT",
        )?;
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::Fut,
            FeeSide::Sell,
            FeeKind::Stt,
            50_000,
            None,
            false,
            t_2026_04_01,
            i64::MAX,
            "UNION_BUDGET_2026_FUT_STT",
        )?;

        // F&O Options Sell STT: 0.05% -> 0.0625% (Budget 2023) -> 0.10% (Budget 2024 Oct 1) -> 0.15% (Budget 2026 Apr 1)
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::Opt,
            FeeSide::Sell,
            FeeKind::Stt,
            50_000,
            None,
            false,
            t_2018,
            t_2023_04_01,
            "PRE_2023_OPT_STT",
        )?;
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::Opt,
            FeeSide::Sell,
            FeeKind::Stt,
            62_500,
            None,
            false,
            t_2023_04_01,
            t_2024_10_01,
            "UNION_BUDGET_2023_OPT_STT",
        )?;
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::Opt,
            FeeSide::Sell,
            FeeKind::Stt,
            100_000,
            None,
            false,
            t_2024_10_01,
            t_2026_04_01,
            "UNION_BUDGET_2024_OPT_STT",
        )?;
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::Opt,
            FeeSide::Sell,
            FeeKind::Stt,
            150_000,
            None,
            false,
            t_2026_04_01,
            i64::MAX,
            "UNION_BUDGET_2026_OPT_STT",
        )?;

        // F&O Exercised ITM Options STT: CONTRACT_VALUE pre-2019-09-01 (0.125%), INTRINSIC_VALUE from 2019-09-01 (0.125% -> 0.15% Budget 2026)
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::OptExercise,
            FeeSide::Buy,
            FeeKind::Stt,
            125_000,
            Some(SttExerciseBase::ContractValue),
            false,
            t_2018,
            t_2019_09_01,
            "PRE_2019_EX_CONTRACT_VAL",
        )?;
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::OptExercise,
            FeeSide::Buy,
            FeeKind::Stt,
            125_000,
            Some(SttExerciseBase::IntrinsicValue),
            false,
            t_2019_09_01,
            t_2026_04_01,
            "FINANCE_ACT_2019_EX_INTRINSIC",
        )?;
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::OptExercise,
            FeeSide::Buy,
            FeeKind::Stt,
            150_000,
            Some(SttExerciseBase::IntrinsicValue),
            false,
            t_2026_04_01,
            i64::MAX,
            "UNION_BUDGET_2026_EX_INTRINSIC",
        )?;

        // Exchange Transaction Charges (pre-Oct-2024 legacy slab midpoint -> Oct 1, 2024 SEBI True-to-Label flat)
        let (eq_pre, eq_post, fut_pre, fut_post, opt_pre, opt_post) = match ex {
            RulesExchange::Nse => (3_250, 2_970, 1_900, 1_730, 50_000, 35_030),
            RulesExchange::Bse => (3_750, 3_750, 0, 0, 32_500, 32_500),
            RulesExchange::Mcx => (0, 0, 0, 0, 0, 0),
        };
        add(
            ex,
            MarketSegment::Eq,
            FeeInstrumentKind::All,
            FeeSide::Both,
            FeeKind::ExchangeTxn,
            eq_pre,
            None,
            true,
            t_2018,
            t_2024_10_01,
            "PRE_TTL_EQ_TXN",
        )?;
        add(
            ex,
            MarketSegment::Eq,
            FeeInstrumentKind::All,
            FeeSide::Both,
            FeeKind::ExchangeTxn,
            eq_post,
            None,
            true,
            t_2024_10_01,
            i64::MAX,
            "SEBI_TTL_2024_EQ_TXN",
        )?;
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::Fut,
            FeeSide::Both,
            FeeKind::ExchangeTxn,
            fut_pre,
            None,
            true,
            t_2018,
            t_2024_10_01,
            "PRE_TTL_FUT_TXN",
        )?;
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::Fut,
            FeeSide::Both,
            FeeKind::ExchangeTxn,
            fut_post,
            None,
            true,
            t_2024_10_01,
            i64::MAX,
            "SEBI_TTL_2024_FUT_TXN",
        )?;
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::Opt,
            FeeSide::Both,
            FeeKind::ExchangeTxn,
            opt_pre,
            None,
            true,
            t_2018,
            t_2024_10_01,
            "PRE_TTL_OPT_TXN",
        )?;
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::Opt,
            FeeSide::Both,
            FeeKind::ExchangeTxn,
            opt_post,
            None,
            true,
            t_2024_10_01,
            i64::MAX,
            "SEBI_TTL_2024_OPT_TXN",
        )?;

        // SEBI fee (₹10/Cr = 100), Stamp Duty (buy-side only), GST 18%
        for seg in [MarketSegment::Eq, MarketSegment::Fno] {
            add(
                ex,
                seg,
                FeeInstrumentKind::All,
                FeeSide::Both,
                FeeKind::SebiFee,
                100,
                None,
                true,
                t_2018,
                i64::MAX,
                "SEBI_TURNOVER_FEE",
            )?;
            add(
                ex,
                seg,
                FeeInstrumentKind::All,
                FeeSide::Both,
                FeeKind::Gst,
                18_000_000,
                None,
                false,
                t_2018,
                i64::MAX,
                "GST_18PCT",
            )?;
        }
        add(
            ex,
            MarketSegment::Eq,
            FeeInstrumentKind::EqCnc,
            FeeSide::Buy,
            FeeKind::StampDuty,
            15_000,
            None,
            false,
            t_2018,
            i64::MAX,
            "STAMP_ACT_EQ_CNC",
        )?;
        add(
            ex,
            MarketSegment::Eq,
            FeeInstrumentKind::EqMis,
            FeeSide::Buy,
            FeeKind::StampDuty,
            3_000,
            None,
            false,
            t_2018,
            i64::MAX,
            "STAMP_ACT_EQ_MIS",
        )?;
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::Fut,
            FeeSide::Buy,
            FeeKind::StampDuty,
            2_000,
            None,
            false,
            t_2018,
            i64::MAX,
            "STAMP_ACT_FUT",
        )?;
        add(
            ex,
            MarketSegment::Fno,
            FeeInstrumentKind::Opt,
            FeeSide::Buy,
            FeeKind::StampDuty,
            3_000,
            None,
            false,
            t_2018,
            i64::MAX,
            "STAMP_ACT_OPT",
        )?;
    }

    // NSE IPFT (₹10/Cr EQ & FUT = 100, ₹50/Cr OPT = 500)
    add(
        RulesExchange::Nse,
        MarketSegment::Eq,
        FeeInstrumentKind::All,
        FeeSide::Both,
        FeeKind::Ipft,
        100,
        None,
        true,
        t_2018,
        i64::MAX,
        "NSE_IPFT_EQ",
    )?;
    add(
        RulesExchange::Nse,
        MarketSegment::Fno,
        FeeInstrumentKind::Fut,
        FeeSide::Both,
        FeeKind::Ipft,
        100,
        None,
        true,
        t_2018,
        i64::MAX,
        "NSE_IPFT_FUT",
    )?;
    add(
        RulesExchange::Nse,
        MarketSegment::Fno,
        FeeInstrumentKind::Opt,
        FeeSide::Both,
        FeeKind::Ipft,
        500,
        None,
        true,
        t_2018,
        i64::MAX,
        "NSE_IPFT_OPT",
    )?;

    // MCX COM (Non-Agri CTT, SEBI True-to-Label exchange txn, SEBI fee, Stamp Duty, GST)
    add(
        RulesExchange::Mcx,
        MarketSegment::Com,
        FeeInstrumentKind::Fut,
        FeeSide::Sell,
        FeeKind::Ctt,
        10_000,
        None,
        false,
        t_2018,
        i64::MAX,
        "MCX_CTT_FUT",
    )?;
    add(
        RulesExchange::Mcx,
        MarketSegment::Com,
        FeeInstrumentKind::Opt,
        FeeSide::Sell,
        FeeKind::Ctt,
        50_000,
        None,
        false,
        t_2018,
        i64::MAX,
        "MCX_CTT_OPT",
    )?;
    add(
        RulesExchange::Mcx,
        MarketSegment::Com,
        FeeInstrumentKind::OptExercise,
        FeeSide::Buy,
        FeeKind::Ctt,
        10_000,
        Some(SttExerciseBase::IntrinsicValue),
        false,
        t_2018,
        i64::MAX,
        "MCX_CTT_OPT_EX",
    )?;
    add(
        RulesExchange::Mcx,
        MarketSegment::Com,
        FeeInstrumentKind::Fut,
        FeeSide::Both,
        FeeKind::ExchangeTxn,
        2_600,
        None,
        true,
        t_2018,
        t_2024_10_01,
        "MCX_PRE_TTL_FUT",
    )?;
    add(
        RulesExchange::Mcx,
        MarketSegment::Com,
        FeeInstrumentKind::Fut,
        FeeSide::Both,
        FeeKind::ExchangeTxn,
        2_100,
        None,
        true,
        t_2024_10_01,
        i64::MAX,
        "SEBI_TTL_2024_MCX_FUT",
    )?;
    add(
        RulesExchange::Mcx,
        MarketSegment::Com,
        FeeInstrumentKind::Opt,
        FeeSide::Both,
        FeeKind::ExchangeTxn,
        50_000,
        None,
        true,
        t_2018,
        t_2024_10_01,
        "MCX_PRE_TTL_OPT",
    )?;
    add(
        RulesExchange::Mcx,
        MarketSegment::Com,
        FeeInstrumentKind::Opt,
        FeeSide::Both,
        FeeKind::ExchangeTxn,
        41_800,
        None,
        true,
        t_2024_10_01,
        i64::MAX,
        "SEBI_TTL_2024_MCX_OPT",
    )?;
    add(
        RulesExchange::Mcx,
        MarketSegment::Com,
        FeeInstrumentKind::All,
        FeeSide::Both,
        FeeKind::SebiFee,
        100,
        None,
        true,
        t_2018,
        i64::MAX,
        "SEBI_MCX_NONAGRI",
    )?;
    add(
        RulesExchange::Mcx,
        MarketSegment::Com,
        FeeInstrumentKind::Fut,
        FeeSide::Buy,
        FeeKind::StampDuty,
        2_000,
        None,
        false,
        t_2018,
        i64::MAX,
        "STAMP_ACT_MCX_FUT",
    )?;
    add(
        RulesExchange::Mcx,
        MarketSegment::Com,
        FeeInstrumentKind::Opt,
        FeeSide::Buy,
        FeeKind::StampDuty,
        3_000,
        None,
        false,
        t_2018,
        i64::MAX,
        "STAMP_ACT_MCX_OPT",
    )?;
    add(
        RulesExchange::Mcx,
        MarketSegment::Com,
        FeeInstrumentKind::All,
        FeeSide::Both,
        FeeKind::Gst,
        18_000_000,
        None,
        false,
        t_2018,
        i64::MAX,
        "GST_18PCT",
    )?;
    add(
        RulesExchange::Mcx,
        MarketSegment::Agri,
        FeeInstrumentKind::All,
        FeeSide::Both,
        FeeKind::SebiFee,
        5,
        None,
        true,
        t_2018,
        i64::MAX,
        "SEBI_MCX_AGRI",
    )?;

    Ok(out)
}

/// Returns complete bi-temporal Indian Income Tax rules (`2018-01-01` through `2026+`)
/// including the exact `2024-07-23` Union Budget split (`STCG 15%->20%`, `LTCG 10%->12.5%`,
/// `₹1L -> ₹1.25L` exemption, Sec 44AB/44AD thresholds).
///
/// # Errors
/// Returns [`RulesError::InvalidInterval`] if any static interval is malformed.
pub fn tax_rule_entries_2021_2026() -> Result<Vec<TaxRuleEntry>, RulesError> {
    let t_2018 = ist_midnight_ns(2018, 1, 1);
    let t_2023_04_01 = ist_midnight_ns(2023, 4, 1);
    let t_2024_07_23 = ist_midnight_ns(2024, 7, 23);

    let mut out = Vec::new();
    let mut add =
        |kind: TaxRuleKind, val: i64, v0: i64, v1: i64, src: &str| -> Result<(), RulesError> {
            out.push(TaxRuleEntry {
                rule_scope: TaxRuleScope::All,
                tax_rule_kind: kind,
                value_i64: val,
                valid_range: BiTemporalRange::new(v0, v1)?,
                known_range: BiTemporalRange::unbounded_from(t_2018),
                source_ref: src.to_string(),
            });
            Ok(())
        };

    // Sec 111A STCG: 15% (<= 2024-07-22) -> 20% (>= 2024-07-23)
    add(
        TaxRuleKind::Stcg111aRateBps,
        1_500,
        t_2018,
        t_2024_07_23,
        "PRE_BUDGET_2024_STCG",
    )?;
    add(
        TaxRuleKind::Stcg111aRateBps,
        2_000,
        t_2024_07_23,
        i64::MAX,
        "FINANCE_NO2_ACT_2024_STCG",
    )?;

    // Sec 112A LTCG: 10% -> 12.5%; Exemption ₹1,00,000 -> ₹1,25,000
    add(
        TaxRuleKind::Ltcg112aRateBps,
        1_000,
        t_2018,
        t_2024_07_23,
        "PRE_BUDGET_2024_LTCG",
    )?;
    add(
        TaxRuleKind::Ltcg112aRateBps,
        1_250,
        t_2024_07_23,
        i64::MAX,
        "FINANCE_NO2_ACT_2024_LTCG",
    )?;
    add(
        TaxRuleKind::Ltcg112aExemptionPaise,
        10_000_000,
        t_2018,
        t_2024_07_23,
        "PRE_BUDGET_2024_EXEMPT",
    )?;
    add(
        TaxRuleKind::Ltcg112aExemptionPaise,
        12_500_000,
        t_2024_07_23,
        i64::MAX,
        "FINANCE_NO2_ACT_2024_EXEMPT",
    )?;

    // Surcharge cap (15%) & Health/Ed Cess (4%)
    add(
        TaxRuleKind::CgSurchargeCapBps,
        1_500,
        t_2018,
        i64::MAX,
        "IT_ACT_CG_SURCHARGE_CAP",
    )?;
    add(
        TaxRuleKind::HealthEdCessBps,
        400,
        t_2018,
        i64::MAX,
        "IT_ACT_HEALTH_ED_CESS",
    )?;

    // Sec 44AB & 44AD turnover thresholds
    add(
        TaxRuleKind::Sec44abDigitalLimitPaise,
        10_000_000_000,
        t_2018,
        i64::MAX,
        "SEC_44AB_DIGITAL_10CR",
    )?;
    add(
        TaxRuleKind::Sec44abNonDigitalLimitPaise,
        1_000_000_000,
        t_2018,
        i64::MAX,
        "SEC_44AB_NONDIGITAL_1CR",
    )?;
    add(
        TaxRuleKind::Sec44adStandardLimitPaise,
        2_000_000_000,
        t_2018,
        i64::MAX,
        "SEC_44AD_STD_2CR",
    )?;
    add(
        TaxRuleKind::Sec44adCashLte5pctLimitPaise,
        2_000_000_000,
        t_2018,
        t_2023_04_01,
        "SEC_44AD_PRE2023_2CR",
    )?;
    add(
        TaxRuleKind::Sec44adCashLte5pctLimitPaise,
        3_000_000_000,
        t_2023_04_01,
        i64::MAX,
        "FINANCE_ACT_2023_44AD_3CR",
    )?;

    Ok(out)
}

/// Loads all fee & income-tax seed entries into `builder`.
///
/// # Errors
/// Returns [`RulesError`] on any overlap violation.
pub fn seed_into_builder(builder: &mut RulesSnapshotBuilder) -> Result<(), RulesError> {
    for fee in fee_schedule_entries_2021_2026()? {
        builder.add_fee_entry(fee)?;
    }
    for tax in tax_rule_entries_2021_2026()? {
        builder.add_tax_rule(tax)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lookup::{BiTemporalPoint, verify_fee_schedule_continuity};
    use crate::snapshot::RulesProvider;

    #[test]
    fn expiry_shifts_nov2024_and_sep2025_and_budget_2023_2024_2026_fees_exact() {
        assert_eq!(
            index_expiry_rule_as_of(
                RulesExchange::Nse,
                "BANKNIFTY",
                NaiveDate::from_ymd_opt(2024, 6, 1).expect("d")
            ),
            (Weekday::Wed, true)
        );
        assert_eq!(
            index_expiry_rule_as_of(
                RulesExchange::Nse,
                "BANKNIFTY",
                NaiveDate::from_ymd_opt(2025, 1, 15).expect("d")
            ),
            (Weekday::Wed, false)
        );
        assert_eq!(
            index_expiry_rule_as_of(
                RulesExchange::Nse,
                "NIFTY",
                NaiveDate::from_ymd_opt(2025, 9, 5).expect("d")
            ),
            (Weekday::Tue, true)
        );
        assert_eq!(
            index_expiry_rule_as_of(
                RulesExchange::Bse,
                "SENSEX",
                NaiveDate::from_ymd_opt(2025, 9, 5).expect("d")
            ),
            (Weekday::Thu, true)
        );

        let mut b = RulesSnapshotBuilder::default();
        seed_into_builder(&mut b).expect("seed fees/tax");
        let snap = b.build();

        // Check OPT STT progression: 0.05% (2022) -> 0.0625% (Jul 2023) -> 0.10% (Nov 2024) -> 0.15% (Apr 2026 Budget 2026!)
        for (date, expected_rate) in [
            (ist_midnight_ns(2022, 6, 1), 50_000i64),
            (ist_midnight_ns(2023, 7, 1), 62_500),
            (ist_midnight_ns(2024, 11, 1), 100_000),
            (ist_midnight_ns(2026, 4, 2), 150_000),
        ] {
            let sched = snap
                .fee_schedule_as_of(
                    RulesExchange::Nse,
                    MarketSegment::Fno,
                    BiTemporalPoint::as_of(date),
                )
                .expect("sched");
            let opt_stt = sched
                .find_entry(FeeInstrumentKind::Opt, FeeSide::Sell, FeeKind::Stt)
                .expect("opt stt");
            assert_eq!(opt_stt.rate_1e8, expected_rate);
        }

        // Check FUT STT jump to 0.05% (50_000) on Apr 1, 2026 & True-to-Label 0.00173% (1_730)
        let b26 = snap
            .fee_schedule_as_of(
                RulesExchange::Nse,
                MarketSegment::Fno,
                BiTemporalPoint::as_of(ist_midnight_ns(2026, 4, 2)),
            )
            .expect("b26");
        assert_eq!(
            b26.find_entry(FeeInstrumentKind::Fut, FeeSide::Sell, FeeKind::Stt)
                .map(|e| e.rate_1e8),
            Some(50_000)
        );
        assert_eq!(
            b26.find_entry(FeeInstrumentKind::Fut, FeeSide::Both, FeeKind::ExchangeTxn)
                .map(|e| e.rate_1e8),
            Some(1_730)
        );

        // Check pre-2019-09-01 CONTRACT_VALUE vs post-2019-09-01 INTRINSIC_VALUE exercise STT
        let pre19 = snap
            .fee_schedule_as_of(
                RulesExchange::Nse,
                MarketSegment::Fno,
                BiTemporalPoint::as_of(ist_midnight_ns(2019, 8, 15)),
            )
            .expect("pre19");
        assert_eq!(
            pre19
                .find_entry(FeeInstrumentKind::OptExercise, FeeSide::Buy, FeeKind::Stt)
                .and_then(|e| e.stt_exercise_base),
            Some(SttExerciseBase::ContractValue)
        );

        // Check 2024-07-23 Budget split on STCG/LTCG/Exemption & full FY continuity
        let pre_b24 = snap
            .tax_rules_as_of(
                NaiveDate::from_ymd_opt(2024, 7, 22).expect("d"),
                ist_midnight_ns(2024, 7, 22),
            )
            .expect("pre_b24");
        let post_b24 = snap
            .tax_rules_as_of(
                NaiveDate::from_ymd_opt(2024, 7, 23).expect("d"),
                ist_midnight_ns(2024, 7, 23),
            )
            .expect("post_b24");
        assert_eq!(pre_b24.stcg_111a_rate_bps, 1_500);
        assert_eq!(post_b24.stcg_111a_rate_bps, 2_000);
        assert_eq!(pre_b24.ltcg_112a_rate_bps, 1_000);
        assert_eq!(post_b24.ltcg_112a_rate_bps, 1_250);
        assert_eq!(pre_b24.ltcg_112a_exemption_paise, 10_000_000);
        assert_eq!(post_b24.ltcg_112a_exemption_paise, 12_500_000);

        snap.verify_tax_rule_continuity(
            NaiveDate::from_ymd_opt(2024, 4, 1).expect("s"),
            NaiveDate::from_ymd_opt(2025, 3, 31).expect("e"),
            ist_midnight_ns(2025, 4, 1),
        )
        .expect("FY2024-25 tax continuity gapless");
        verify_fee_schedule_continuity(
            &snap.fee_schedules,
            RulesExchange::Nse,
            MarketSegment::Fno,
            FeeInstrumentKind::Opt,
            FeeKind::Stt,
            ist_midnight_ns(2021, 1, 1),
            ist_midnight_ns(2026, 12, 31),
            ist_midnight_ns(2026, 12, 31),
        )
        .expect("2021-2026 OPT STT gapless");
    }
}
