//! Bi-temporal half-open interval primitives and exact integer lookup models for
//! contract specifications, statutory fee schedules, income-tax rules, surveillance lists,
//! issuer symbol lineage (`entity_id`), and Section 112A Jan 31, 2018 grandfathered FMV.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tf_core::round_half_up_u128;
use uuid::Uuid;

use crate::calendar::ist_date_sec_to_utc_ns;
use crate::{MarketSegment, RulesError, RulesExchange};

/// Exact point in bi-temporal space (`valid_at`, `known_at`), both in UTC nanoseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BiTemporalPoint {
    /// Real-world effective timestamp in UTC nanoseconds.
    pub effective_ts_ns: i64,
    /// Knowledge / announcement timestamp in UTC nanoseconds.
    pub knowledge_ts_ns: i64,
}

impl BiTemporalPoint {
    /// Backtest default: `as_of(event_ts, event_ts)` (strict zero look-ahead).
    #[inline]
    #[must_use]
    pub const fn as_of(event_ts_ns: i64) -> Self {
        Self {
            effective_ts_ns: event_ts_ns,
            knowledge_ts_ns: event_ts_ns,
        }
    }

    /// What-if / future circular preview: future `effective_ts_ns` under `knowledge_ts_ns`.
    #[inline]
    #[must_use]
    pub const fn what_if(effective_ts_ns: i64, knowledge_ts_ns: i64) -> Self {
        Self {
            effective_ts_ns,
            knowledge_ts_ns,
        }
    }
}

/// Half-open UTC nanosecond interval `[start_ns, end_ns)` (`end_ns == i64::MAX` means `infinity`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BiTemporalRange {
    /// Inclusive lower bound (UTC ns).
    pub start_ns: i64,
    /// Exclusive upper bound (UTC ns; `i64::MAX` represents PostgreSQL `'infinity'`).
    pub end_ns: i64,
}

impl BiTemporalRange {
    /// Constructs a validated half-open interval `[start_ns, end_ns)`.
    ///
    /// # Errors
    /// Returns [`RulesError::InvalidInterval`] when `end_ns <= start_ns`.
    pub const fn new(start_ns: i64, end_ns: i64) -> Result<Self, RulesError> {
        if end_ns <= start_ns {
            return Err(RulesError::InvalidInterval { start_ns, end_ns });
        }
        Ok(Self { start_ns, end_ns })
    }

    /// Constructs `[start_ns, infinity)` (`end_ns = i64::MAX`).
    #[inline]
    #[must_use]
    pub const fn unbounded_from(start_ns: i64) -> Self {
        Self {
            start_ns,
            end_ns: i64::MAX,
        }
    }

    /// Returns `true` iff `start_ns <= ts_ns < end_ns` (matches PostgreSQL `TSTZRANGE @>`).
    #[inline]
    #[must_use]
    pub const fn contains(self, ts_ns: i64) -> bool {
        ts_ns >= self.start_ns && ts_ns < self.end_ns
    }

    /// Returns `true` iff two half-open intervals overlap (`matches PostgreSQL &&`).
    /// Adjacent intervals `[a, b)` and `[b, c)` do NOT overlap!
    #[inline]
    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        self.start_ns < other.end_ns && other.start_ns < self.end_ns
    }
}

/// MCX deliverable commodity progressive tender-period margin schedule (`FR-C10-03`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct McxTenderSchedule {
    /// Progressive margin ramp in basis points (`[T-5: 2500, T-4: 5000, T-3: 7500, T-2: 10000]`).
    pub ramp_bps: [u16; 4],
    /// Mandatory auto-close IST string (default `"T-2 21:00"`).
    pub autoclose_ist: String,
}

/// Bi-temporal contract specification (`bitemporal_contract_rules`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractRule {
    /// Exchange owning this underlying.
    pub exchange: RulesExchange,
    /// Segment (`EQ`, `FNO`, `COM`, `AGRI`).
    pub segment: MarketSegment,
    /// Canonical underlying symbol (e.g. `"NIFTY"`, `"BANKNIFTY"`, `"GOLDM"`).
    pub underlying: String,
    /// Optional explicit expiry date (`YYYYMMDD`) for multi-lot coexistence series overrides.
    pub expiry_series_yyyymmdd: Option<u32>,
    /// Market lot size (integer units).
    pub lot_size: u32,
    /// Tick size in fixed-point `1e-4` INR (`500` = `₹0.05`).
    pub tick_size_1e4: i64,
    /// Option strike step in `1e-4` INR (`500_000` = `₹50`, `1_000_000` = `₹100`).
    pub strike_step_1e4: i64,
    /// Single-order exchange freeze quantity.
    pub freeze_qty: u32,
    /// Expiry weekday (`1=Mon .. 5=Fri`).
    pub expiry_weekday: u8,
    /// Whether weekly contracts are permitted for this underlying in this effective window.
    pub is_weekly_enabled: bool,
    /// Physical delivery notional margin ramp (`[T-4, T-3, T-2, T-1, T-0]` in bps).
    pub physical_delivery_ramp_bps: Option<[u16; 5]>,
    /// Mandatory pre-delivery roll cutoff (default `"T-4 14:00"` stock F&O).
    pub stock_fno_roll_cutoff_ist: Option<String>,
    /// Optional MCX tender-period margin schedule.
    pub mcx_tender_schedule: Option<McxTenderSchedule>,
    /// Effective interval `[valid_from, valid_until)` in UTC ns.
    pub valid_range: BiTemporalRange,
    /// Knowledge interval `[known_from, known_until)` in UTC ns.
    pub known_range: BiTemporalRange,
    /// Official circular citation.
    pub source_ref: String,
}

/// Product / instrument classification for statutory fees (`m0007` `bitemporal_fee_schedules`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FeeInstrumentKind {
    /// Cash equity delivery (`CNC`).
    EqCnc,
    /// Cash equity intraday (`MIS`).
    EqMis,
    /// Futures (`FUT`).
    Fut,
    /// Options trade (`OPT`).
    Opt,
    /// Exercised ITM options (`OPT_EXERCISE`).
    OptExercise,
    /// Applies across all instrument kinds in the segment.
    All,
}

/// Trade side applicability for a statutory fee entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FeeSide {
    /// Buy side only (e.g., Indian Stamp Duty).
    Buy,
    /// Sell side only (e.g., F&O STT / CTT).
    Sell,
    /// Both buy and sell sides (e.g., EQ CNC STT, Exchange Txn, SEBI, IPFT).
    Both,
}

/// Statutory fee kind (`m0007` `bitemporal_fee_schedules.fee_kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FeeKind {
    /// Securities Transaction Tax.
    Stt,
    /// Commodities Transaction Tax.
    Ctt,
    /// Exchange transaction charge (SEBI True-to-Label flat rate from `2024-10-01`).
    ExchangeTxn,
    /// SEBI turnover fee (`₹10/Cr` non-agri, `₹0.50/Cr` agri).
    SebiFee,
    /// Uniform Indian Stamp Act duty (buy-side only).
    StampDuty,
    /// NSE Investor Protection Fund Trust levy.
    Ipft,
    /// Goods & Services Tax (`18%` on brokerage + exchange txn + SEBI + IPFT).
    Gst,
}

/// Option exercise STT tax base (`CONTRACT_VALUE` pre-`2019-09-01`, `INTRINSIC_VALUE` from `2019-09-01`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SttExerciseBase {
    /// Post-`2019-09-01` statutory intrinsic value base.
    IntrinsicValue,
    /// Pre-`2019-09-01` legacy full contract-value trap base.
    ContractValue,
}

/// One bi-temporal statutory fee rate row (`rate_1e8`: `1.0% = 1_000_000`, `1 bp = 10_000`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeeScheduleEntry {
    /// Exchange.
    pub exchange: RulesExchange,
    /// Segment.
    pub segment: MarketSegment,
    /// Instrument kind.
    pub instrument_kind: FeeInstrumentKind,
    /// Applicable side.
    pub side: FeeSide,
    /// Statutory fee kind.
    pub fee_kind: FeeKind,
    /// Exact integer rate scaled by `1e8` (`0.15% = 150_000`, `0.00297% = 2_970`, `18% = 18_000_000`).
    pub rate_1e8: i64,
    /// Optional exercised option STT tax base.
    pub stt_exercise_base: Option<SttExerciseBase>,
    /// Whether 18% GST applies on top of this statutory fee.
    pub gst_taxable: bool,
    /// Effective interval `[valid_from, valid_until)` in UTC ns.
    pub valid_range: BiTemporalRange,
    /// Knowledge interval `[known_from, known_until)` in UTC ns.
    pub known_range: BiTemporalRange,
    /// Circular / Finance Act citation.
    pub source_ref: String,
}

/// Resolved point-in-time statutory fee schedule for one `(exchange, segment)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeeSchedule {
    /// Exchange.
    pub exchange: RulesExchange,
    /// Segment.
    pub segment: MarketSegment,
    /// Resolved fee rows active at the queried [`BiTemporalPoint`].
    pub entries: Vec<FeeScheduleEntry>,
}

impl FeeSchedule {
    /// Finds a specific fee rate (`rate_1e8`) matching `(instrument_kind, side, fee_kind)`.
    #[must_use]
    pub fn find_entry(
        &self,
        instrument_kind: FeeInstrumentKind,
        side: FeeSide,
        fee_kind: FeeKind,
    ) -> Option<&FeeScheduleEntry> {
        self.entries.iter().find(|e| {
            e.fee_kind == fee_kind
                && (e.instrument_kind == instrument_kind
                    || e.instrument_kind == FeeInstrumentKind::All)
                && (e.side == side || e.side == FeeSide::Both)
        })
    }

    /// Computes exact statutory fee in paise using `u128` half-up rounding (`turnover_paise * rate_1e8 / 1e8`).
    #[must_use]
    pub fn compute_fee_paise(turnover_paise: i64, rate_1e8: i64) -> i64 {
        if turnover_paise <= 0 || rate_1e8 <= 0 {
            return 0;
        }
        let num = (turnover_paise as u128).saturating_mul(rate_1e8 as u128);
        round_half_up_u128(num, 100_000_000).map_or(0, |p| p.0)
    }
}

/// Taxpayer scope for Indian income-tax rules (`bitemporal_tax_rules`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TaxRuleScope {
    /// Individual taxpayer.
    Individual,
    /// Hindu Undivided Family.
    Huf,
    /// Universal statutory rule.
    All,
}

/// Income-tax and audit rule key (`bitemporal_tax_rules.tax_rule_kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TaxRuleKind {
    /// Section 111A listed equity STCG rate in bps (`1500` <= 2024-07-22, `2000` >= 2024-07-23).
    Stcg111aRateBps,
    /// Section 112A listed equity LTCG rate in bps (`1000` <= 2024-07-22, `1250` >= 2024-07-23).
    Ltcg112aRateBps,
    /// Section 112A annual exemption in paise (`10_000_000` = ₹1L, `12_500_000` = ₹1.25L).
    Ltcg112aExemptionPaise,
    /// Maximum surcharge cap on capital gains in bps (`1500` = 15%).
    CgSurchargeCapBps,
    /// Health & Education Cess in bps (`400` = 4%).
    HealthEdCessBps,
    /// Section 44AB digital audit limit in paise (`10_000_000_000` = ₹10 Cr).
    Sec44abDigitalLimitPaise,
    /// Section 44AB non-digital audit limit in paise (`1_000_000_000` = ₹1 Cr).
    Sec44abNonDigitalLimitPaise,
    /// Section 44AD standard presumptive turnover limit in paise (`2_000_000_000` = ₹2 Cr).
    Sec44adStandardLimitPaise,
    /// Section 44AD `<= 5%` cash presumptive turnover limit in paise (`3_000_000_000` = ₹3 Cr).
    Sec44adCashLte5pctLimitPaise,
}

/// One bi-temporal income-tax / statutory threshold record (`bitemporal_tax_rules`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxRuleEntry {
    /// Taxpayer scope.
    pub rule_scope: TaxRuleScope,
    /// Rule key.
    pub tax_rule_kind: TaxRuleKind,
    /// Exact integer value (bps or paise).
    pub value_i64: i64,
    /// Effective interval `[valid_from, valid_until)` in UTC ns.
    pub valid_range: BiTemporalRange,
    /// Knowledge interval `[known_from, known_until)` in UTC ns.
    pub known_range: BiTemporalRange,
    /// Finance Act citation.
    pub source_ref: String,
}

/// Resolved Indian Income Tax rule set at a transfer date (`FR-C10-04` / C21).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxRuleSet {
    /// Listed equity STCG rate (bps).
    pub stcg_111a_rate_bps: u16,
    /// Listed equity LTCG rate (bps).
    pub ltcg_112a_rate_bps: u16,
    /// Listed equity LTCG exemption (paise).
    pub ltcg_112a_exemption_paise: i64,
    /// Capital gains surcharge cap (bps).
    pub cg_surcharge_cap_bps: u16,
    /// Health & education cess (bps).
    pub health_ed_cess_bps: u16,
    /// Sec 44AB digital turnover threshold (paise).
    pub sec_44ab_digital_limit_paise: i64,
    /// Sec 44AB non-digital turnover threshold (paise).
    pub sec_44ab_non_digital_limit_paise: i64,
    /// Sec 44AD standard turnover threshold (paise).
    pub sec_44ad_standard_limit_paise: i64,
    /// Sec 44AD `<= 5%` cash turnover threshold (paise).
    pub sec_44ad_cash_lte5pct_limit_paise: i64,
}

/// Daily exchange surveillance restriction flag (`surveillance_lists`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SurveillanceFlag {
    /// MWPL >= 95% F&O ban period (fresh entries blocked, exits permitted).
    FnoBan,
    /// Additional Surveillance Measure Stage 1.
    Asm1,
    /// Additional Surveillance Measure Stage 2+.
    Asm2,
    /// Graded Surveillance Measure Stage 1.
    Gsm1,
    /// Graded Surveillance Measure Stage 2+.
    Gsm2,
    /// Enhanced Surveillance Measure Stage 1.
    Esm1,
    /// Enhanced Surveillance Measure Stage 2.
    Esm2,
    /// Prompt Corrective Action restriction.
    Pca,
    /// Trade-to-Trade (100% delivery mandatory, zero intraday MIS).
    T2t,
    /// Intraday circuit band metadata.
    CircuitBand,
}

/// Daily exchange surveillance entry (`surveillance_lists`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurveillanceEntry {
    /// Civil IST trading date (`YYYYMMDD`).
    pub trading_date_yyyymmdd: u32,
    /// Exchange.
    pub exchange: RulesExchange,
    /// Symbol.
    pub symbol: String,
    /// Active surveillance flag.
    pub flag: SurveillanceFlag,
    /// MWPL utilization in integer basis points (`9_500` = `95.00%`).
    pub mwpl_bps: Option<u32>,
    /// Lower circuit band in fixed-point `1e-4` INR.
    pub lower_band_1e4: Option<i64>,
    /// Upper circuit band in fixed-point `1e-4` INR.
    pub upper_band_1e4: Option<i64>,
}

/// Bi-temporal issuer lineage binding renamed tickers (`ZOMATO -> ETERNAL`) to one `entity_id`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolLineage {
    /// Immutable issuer identity UUID preserved across ticker renames.
    pub entity_id: Uuid,
    /// Exchange.
    pub exchange: RulesExchange,
    /// Symbol active during `valid_range`.
    pub symbol: String,
    /// 12-character Indian ISIN (`^IN[A-Z0-9]{10}$`).
    pub isin: String,
    /// Effective interval `[valid_from, valid_until)` in UTC ns.
    pub valid_range: BiTemporalRange,
    /// Knowledge interval `[known_from, known_until)` in UTC ns.
    pub known_range: BiTemporalRange,
}

/// Verified Jan 31, 2018 highest traded price (`Sec 112A` grandfathering FMV).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrandfatheredFmv {
    /// 12-character ISIN.
    pub isin: String,
    /// Issuer entity UUID.
    pub entity_id: Uuid,
    /// Exchange (`NSE` or `BSE`).
    pub exchange: RulesExchange,
    /// Symbol on `2018-01-31`.
    pub symbol_on_date: String,
    /// Highest traded price on `2018-01-31` in `1e-4` INR.
    pub fmv_high_1e4: i64,
    /// Bhavcopy verification citation.
    pub source_ref: String,
}

/// Verifies gapless effective-range coverage for a fee key across `[start_ns, end_ns)` (`PRE-C10-05`).
///
/// # Errors
/// Returns [`RulesError::MissingFeeSchedule`] if any gap exists in `[start_ns, end_ns)`.
#[allow(clippy::too_many_arguments)]
pub fn verify_fee_schedule_continuity(
    entries: &[FeeScheduleEntry],
    exchange: RulesExchange,
    segment: MarketSegment,
    instrument_kind: FeeInstrumentKind,
    fee_kind: FeeKind,
    start_ns: i64,
    end_ns: i64,
    knowledge_ts_ns: i64,
) -> Result<(), RulesError> {
    let mut ranges: Vec<BiTemporalRange> = entries
        .iter()
        .filter(|e| {
            e.exchange == exchange
                && e.segment == segment
                && (e.instrument_kind == instrument_kind
                    || e.instrument_kind == FeeInstrumentKind::All)
                && e.fee_kind == fee_kind
                && e.known_range.contains(knowledge_ts_ns)
                && e.valid_range.end_ns > start_ns
                && e.valid_range.start_ns < end_ns
        })
        .map(|e| e.valid_range)
        .collect();
    ranges.sort_unstable_by_key(|r| (r.start_ns, r.end_ns));

    let mut covered_until = start_ns;
    for r in ranges {
        if r.start_ns > covered_until {
            return Err(RulesError::MissingFeeSchedule {
                exchange,
                segment,
                ts_ns: covered_until,
            });
        }
        if r.end_ns > covered_until {
            covered_until = r.end_ns;
        }
        if covered_until >= end_ns {
            return Ok(());
        }
    }
    Err(RulesError::MissingFeeSchedule {
        exchange,
        segment,
        ts_ns: covered_until,
    })
}

/// Verifies gapless coverage across all 9 statutory Indian income-tax rule kinds across
/// `[fy_start, fy_end]` (`PRE-C10-05` / `PRE-C21-01`).
///
/// # Errors
/// Returns [`RulesError::MissingTaxRuleWindow`] if any required tax rule has a gap in the FY.
pub fn verify_tax_rule_continuity(
    entries: &[TaxRuleEntry],
    fy_start: NaiveDate,
    fy_end: NaiveDate,
    knowledge_ts_ns: i64,
) -> Result<(), RulesError> {
    if fy_end < fy_start {
        return Err(RulesError::MissingTaxRuleWindow(format!(
            "invalid FY bounds {fy_start}..{fy_end}"
        )));
    }
    let start_ns = ist_date_sec_to_utc_ns(fy_start, 0);
    let end_ns = ist_date_sec_to_utc_ns(fy_end, 86_399) + 1_000_000_000;
    let required = [
        TaxRuleKind::Stcg111aRateBps,
        TaxRuleKind::Ltcg112aRateBps,
        TaxRuleKind::Ltcg112aExemptionPaise,
        TaxRuleKind::CgSurchargeCapBps,
        TaxRuleKind::HealthEdCessBps,
        TaxRuleKind::Sec44abDigitalLimitPaise,
        TaxRuleKind::Sec44abNonDigitalLimitPaise,
        TaxRuleKind::Sec44adStandardLimitPaise,
        TaxRuleKind::Sec44adCashLte5pctLimitPaise,
    ];
    for kind in required {
        let mut ranges: Vec<BiTemporalRange> = entries
            .iter()
            .filter(|e| {
                e.tax_rule_kind == kind
                    && e.known_range.contains(knowledge_ts_ns)
                    && e.valid_range.end_ns > start_ns
                    && e.valid_range.start_ns < end_ns
            })
            .map(|e| e.valid_range)
            .collect();
        ranges.sort_unstable_by_key(|r| (r.start_ns, r.end_ns));

        let mut covered = start_ns;
        for r in ranges {
            if r.start_ns > covered {
                return Err(RulesError::MissingTaxRuleWindow(format!(
                    "gap for {kind:?} at ns={covered}"
                )));
            }
            if r.end_ns > covered {
                covered = r.end_ns;
            }
        }
        if covered < end_ns {
            return Err(RulesError::MissingTaxRuleWindow(format!(
                "incomplete coverage for {kind:?} ended at ns={covered} < {end_ns}"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_open_intervals_allow_adjacency_and_reject_overlap() {
        let a = BiTemporalRange::new(100, 200).expect("a");
        let b = BiTemporalRange::new(200, 300).expect("b");
        let c = BiTemporalRange::new(199, 250).expect("c");

        assert!(a.contains(100));
        assert!(!a.contains(200));
        assert!(b.contains(200));
        assert!(!a.overlaps(b));
        assert!(a.overlaps(c));
        assert!(BiTemporalRange::new(200, 200).is_err());
    }

    #[test]
    fn statutory_fee_integer_rounding_is_exact() {
        // Turnover ₹10,00,000 = 100_000_000 paise; Budget 2026 OPT STT 0.15% (150_000 / 1e8)
        // Exact fee = ₹1,500.00 = 150_000 paise.
        assert_eq!(
            FeeSchedule::compute_fee_paise(100_000_000, 150_000),
            150_000
        );
        // NSE EQ True-to-Label 0.00297% (2_970 / 1e8) on ₹1,00,000 (10_000_000 paise) = ₹2.97 = 297 paise
        assert_eq!(FeeSchedule::compute_fee_paise(10_000_000, 2_970), 297);
    }

    #[test]
    fn fee_continuity_detects_missing_gap() {
        let e1 = FeeScheduleEntry {
            exchange: RulesExchange::Nse,
            segment: MarketSegment::Fno,
            instrument_kind: FeeInstrumentKind::Opt,
            side: FeeSide::Sell,
            fee_kind: FeeKind::Stt,
            rate_1e8: 100_000,
            stt_exercise_base: None,
            gst_taxable: false,
            valid_range: BiTemporalRange::new(1_000, 2_000).expect("r1"),
            known_range: BiTemporalRange::unbounded_from(0),
            source_ref: "BUDGET_2024".to_string(),
        };
        let e2 = FeeScheduleEntry {
            valid_range: BiTemporalRange::new(2_500, 4_000).expect("r2"),
            rate_1e8: 150_000,
            ..e1.clone()
        };
        assert!(
            verify_fee_schedule_continuity(
                &[e1.clone(), e2],
                RulesExchange::Nse,
                MarketSegment::Fno,
                FeeInstrumentKind::Opt,
                FeeKind::Stt,
                1_000,
                4_000,
                1_500
            )
            .is_err()
        );
        let e2_adj = FeeScheduleEntry {
            valid_range: BiTemporalRange::new(2_000, 4_000).expect("r2_adj"),
            ..e1.clone()
        };
        assert!(
            verify_fee_schedule_continuity(
                &[e1, e2_adj],
                RulesExchange::Nse,
                MarketSegment::Fno,
                FeeInstrumentKind::Opt,
                FeeKind::Stt,
                1_000,
                4_000,
                1_500
            )
            .is_ok()
        );
    }
}
