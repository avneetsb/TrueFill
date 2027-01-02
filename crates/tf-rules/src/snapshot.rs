//! Immutable, sorted contiguous-slice `Arc<RulesSnapshot>` with canonical big-endian BLAKE3
//! `rules_snapshot_hash` (`< 100 ns` lookup, zero `HashMap`/`HashSet`, `ArcSwap` hot-reload)
//! and `T-7d / T-3d / T-1d` Upcoming Circular Radar.

use std::sync::Arc;

use arc_swap::ArcSwap;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tf_core::BrokerId;
use uuid::Uuid;

use crate::calendar::{
    ActiveSessionState, AmoEligibility, BrokerSessionWindow, MarketCalendar, MarketHoliday,
    MarketTriggerSpec, NS_PER_SEC, RulesCalendar, SessionPhase, date_to_yyyymmdd,
    ist_date_sec_to_utc_ns,
};
use crate::corp_actions::CorporateActionRecord;
use crate::lookup::{
    BiTemporalPoint, ContractRule, FeeSchedule, FeeScheduleEntry, GrandfatheredFmv,
    SurveillanceEntry, SurveillanceFlag, SymbolLineage, TaxRuleEntry, TaxRuleKind, TaxRuleSet,
    verify_tax_rule_continuity,
};
use crate::{MarketSegment, RulesError, RulesExchange};

/// Upcoming circular alert milestone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RadarMilestone {
    /// `(144h .. 168h]` before effective time (`Alerting P2`).
    TMinus7d,
    /// `(48h .. 72h]` before effective time (`Alerting P1`).
    TMinus3d,
    /// `(0h .. 24h]` before effective time (`Alerting P1`).
    TMinus1d,
}

/// Structured impact report produced by the `T-7d / T-3d / T-1d` Upcoming Circular Radar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CircularImpactReport {
    /// Exchange emitting the upcoming change.
    pub exchange: RulesExchange,
    /// Segment impacted.
    pub segment: MarketSegment,
    /// Underlying symbol impacted.
    pub underlying: String,
    /// Radar milestone bucket (`T-7d`, `T-3d`, or `T-1d`).
    pub milestone: RadarMilestone,
    /// UTC nanosecond effective start of the new rule.
    pub effective_from_ns: i64,
    /// Previous lot size (if a prior rule existed).
    pub old_lot_size: Option<u32>,
    /// New upcoming lot size.
    pub new_lot_size: u32,
    /// Signed percentage lot-size delta in integer basis points (`2000` = `+20.00%`).
    pub lot_delta_bps: i64,
    /// `true` if `|lot_delta_bps| >= 2000` (`>= 20%`) or expiry weekday changes.
    pub requires_governance_regate: bool,
    /// Circular citation.
    pub source_ref: String,
}

/// Read-only runtime rules contract consumed by broker gateway, OMS, RMS, position manager, kernel, data pipeline, tax engine, screener.
pub trait RulesProvider: RulesCalendar + Send + Sync {
    /// Canonical 32-byte BLAKE3 snapshot digest.
    fn snapshot_hash(&self) -> [u8; 32];
    /// Evaluates exchange-segment session phase at `utc_ts_ns`.
    fn session_phase(
        &self,
        exchange: RulesExchange,
        segment: MarketSegment,
        utc_ts_ns: i64,
    ) -> SessionPhase;
    /// Resolves MCX evening close in IST seconds since midnight (`84_600` or `86_100`).
    fn mcx_evening_close_ist_sec(&self, trading_date: NaiveDate) -> u32;
    /// Evaluates per-broker AMO eligibility at `utc_ts_ns`.
    fn amo_eligibility(
        &self,
        broker: BrokerId,
        exchange: RulesExchange,
        segment: MarketSegment,
        utc_ts_ns: i64,
    ) -> AmoEligibility;
    /// Resolves bi-temporal contract rule (preferring exact expiry series when provided).
    fn contract_rule_as_of(
        &self,
        exchange: RulesExchange,
        segment: MarketSegment,
        underlying: &str,
        expiry_series_yyyymmdd: Option<u32>,
        at: BiTemporalPoint,
    ) -> Option<&ContractRule>;
    /// Resolves active statutory fee schedule for `(exchange, segment)` at `at`.
    fn fee_schedule_as_of(
        &self,
        exchange: RulesExchange,
        segment: MarketSegment,
        at: BiTemporalPoint,
    ) -> Result<FeeSchedule, RulesError>;
    /// Resolves active Indian Income Tax rule set at `transfer_date` known at `knowledge_ts_ns`.
    fn tax_rules_as_of(
        &self,
        transfer_date: NaiveDate,
        knowledge_ts_ns: i64,
    ) -> Result<TaxRuleSet, RulesError>;
    /// Verifies gapless income-tax rule coverage across `[fy_start, fy_end]`.
    fn verify_tax_rule_continuity(
        &self,
        fy_start: NaiveDate,
        fy_end: NaiveDate,
        knowledge_ts_ns: i64,
    ) -> Result<(), RulesError>;
    /// Resolves verified Jan 31, 2018 grandfathered FMV (`1e-4` INR) for `isin`.
    fn fmv_2018_01_31(&self, isin: &str) -> Option<i64>;
    /// Returns `true` if `symbol` is under `FNO_BAN` on `trading_date`.
    fn is_fno_banned(&self, exchange: RulesExchange, symbol: &str, trading_date: NaiveDate)
    -> bool;
    /// Resolves immutable issuer `entity_id` for `(exchange, symbol)` at `at`.
    fn resolve_entity_id(
        &self,
        exchange: RulesExchange,
        symbol: &str,
        at: BiTemporalPoint,
    ) -> Option<Uuid>;
}

/// Immutable, deterministically sorted rules snapshot (`< 32 MiB`, `< 100 ns` lookup).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesSnapshot {
    /// Deterministic 32-byte BLAKE3 hash of all canonical sorted rule records.
    pub snapshot_hash: [u8; 32],
    /// Embedded market calendar & per-broker AMO windows.
    pub calendar: MarketCalendar,
    /// Sorted bi-temporal contract specifications (binary-searched by `(exchange, segment, underlying)`).
    pub contract_rules: Vec<ContractRule>,
    /// Sorted bi-temporal statutory fee schedules.
    pub fee_schedules: Vec<FeeScheduleEntry>,
    /// Sorted bi-temporal income-tax rules.
    pub tax_rules: Vec<TaxRuleEntry>,
    /// Sorted daily surveillance restrictions.
    pub surveillance: Vec<SurveillanceEntry>,
    /// Sorted bi-temporal issuer lineage records.
    pub symbol_lineage: Vec<SymbolLineage>,
    /// Sorted corporate actions.
    pub corporate_actions: Vec<CorporateActionRecord>,
    /// Sorted Section 112A Jan 31, 2018 grandfathered FMV table (binary-searched by `isin`).
    pub grandfathered_fmv: Vec<GrandfatheredFmv>,
}

/// Builder enforcing bi-temporal zero-overlap invariants (`SQLSTATE 23P01` parity) and
/// canonical sorting before computing `rules_snapshot_hash`.
#[derive(Clone, Debug)]
pub struct RulesSnapshotBuilder {
    calendar: MarketCalendar,
    contract_rules: Vec<ContractRule>,
    fee_schedules: Vec<FeeScheduleEntry>,
    tax_rules: Vec<TaxRuleEntry>,
    surveillance: Vec<SurveillanceEntry>,
    symbol_lineage: Vec<SymbolLineage>,
    corporate_actions: Vec<CorporateActionRecord>,
    grandfathered_fmv: Vec<GrandfatheredFmv>,
}

impl Default for RulesSnapshotBuilder {
    fn default() -> Self {
        Self::new(MarketCalendar::default())
    }
}

impl RulesSnapshotBuilder {
    /// Starts a builder from a base [`MarketCalendar`].
    #[must_use]
    pub fn new(calendar: MarketCalendar) -> Self {
        Self {
            calendar,
            contract_rules: Vec::new(),
            fee_schedules: Vec::new(),
            tax_rules: Vec::new(),
            surveillance: Vec::new(),
            symbol_lineage: Vec::new(),
            corporate_actions: Vec::new(),
            grandfathered_fmv: Vec::new(),
        }
    }

    /// Inserts a holiday record enforcing `ex_holidays_no_overlap`.
    ///
    /// # Errors
    /// Returns [`RulesError::OverlapRejected`] if an existing row overlaps on `known_range`.
    pub fn add_holiday(&mut self, row: MarketHoliday) -> Result<&mut Self, RulesError> {
        for existing in &self.calendar.holidays {
            if existing.exchange == row.exchange
                && existing.segment == row.segment
                && existing.trading_date_yyyymmdd == row.trading_date_yyyymmdd
                && existing.known_range.overlaps(row.known_range)
            {
                return Err(RulesError::OverlapRejected {
                    table: "market_holidays",
                    detail: format!(
                        "{:?}:{:?} {} overlaps known_range",
                        row.exchange, row.segment, row.trading_date_yyyymmdd
                    ),
                });
            }
        }
        self.calendar.holidays.push(row);
        Ok(self)
    }

    /// Inserts a broker AMO/MIS window enforcing `ex_broker_win_no_overlap`.
    ///
    /// # Errors
    /// Returns [`RulesError::OverlapRejected`] if an existing row overlaps on both `valid_range` and `known_range`.
    pub fn add_broker_window(&mut self, row: BrokerSessionWindow) -> Result<&mut Self, RulesError> {
        for existing in &self.calendar.broker_windows {
            if existing.broker_id == row.broker_id
                && existing.exchange == row.exchange
                && existing.segment == row.segment
                && existing.valid_range.overlaps(row.valid_range)
                && existing.known_range.overlaps(row.known_range)
            {
                return Err(RulesError::OverlapRejected {
                    table: "broker_session_windows",
                    detail: format!(
                        "{:?}:{:?}:{:?} overlaps valid/known range",
                        row.broker_id, row.exchange, row.segment
                    ),
                });
            }
        }
        self.calendar.broker_windows.push(row);
        Ok(self)
    }

    /// Replaces the default broker windows cleanly (useful for tests exercising `ex_broker_win_no_overlap`).
    pub fn clear_broker_windows(&mut self) -> &mut Self {
        self.calendar.broker_windows.clear();
        self
    }

    /// Inserts a contract rule enforcing `ex_contract_rules_no_overlap` (respecting `expiry_series_yyyymmdd` coexistence).
    ///
    /// # Errors
    /// Returns [`RulesError::OverlapRejected`] on conflicting `(exchange, segment, underlying, series, valid_range, known_range)`.
    pub fn add_contract_rule(&mut self, row: ContractRule) -> Result<&mut Self, RulesError> {
        for existing in &self.contract_rules {
            if existing.exchange == row.exchange
                && existing.segment == row.segment
                && existing.underlying == row.underlying
                && existing.expiry_series_yyyymmdd == row.expiry_series_yyyymmdd
                && existing.valid_range.overlaps(row.valid_range)
                && existing.known_range.overlaps(row.known_range)
            {
                return Err(RulesError::OverlapRejected {
                    table: "bitemporal_contract_rules",
                    detail: format!(
                        "{:?}:{:?}:{} ({:?}) overlaps valid/known range",
                        row.exchange, row.segment, row.underlying, row.expiry_series_yyyymmdd
                    ),
                });
            }
        }
        self.contract_rules.push(row);
        Ok(self)
    }

    /// Atomically closes `known_range.end_ns` on any currently-open conflicting contract rule at
    /// `supersede_ts_ns` and inserts the corrected revision (`[supersede_ts_ns, infinity)`).
    ///
    /// # Errors
    /// Returns [`RulesError::OverlapRejected`] if `supersede_ts_ns <= existing.known_range.start_ns`.
    pub fn supersede_contract_rule(
        &mut self,
        mut replacement: ContractRule,
        supersede_ts_ns: i64,
    ) -> Result<&mut Self, RulesError> {
        replacement.known_range = crate::lookup::BiTemporalRange::unbounded_from(supersede_ts_ns);
        for existing in &mut self.contract_rules {
            if existing.exchange == replacement.exchange
                && existing.segment == replacement.segment
                && existing.underlying == replacement.underlying
                && existing.expiry_series_yyyymmdd == replacement.expiry_series_yyyymmdd
                && existing.valid_range.overlaps(replacement.valid_range)
                && existing.known_range.end_ns == i64::MAX
            {
                if supersede_ts_ns <= existing.known_range.start_ns {
                    return Err(RulesError::OverlapRejected {
                        table: "bitemporal_contract_rules",
                        detail:
                            "supersede_ts_ns must strictly exceed existing known_range.start_ns"
                                .to_string(),
                    });
                }
                existing.known_range.end_ns = supersede_ts_ns;
            }
        }
        self.add_contract_rule(replacement)
    }

    /// Inserts a statutory fee schedule entry enforcing `ex_fee_sched_no_overlap`.
    ///
    /// # Errors
    /// Returns [`RulesError::OverlapRejected`] on conflicting ranges.
    pub fn add_fee_entry(&mut self, row: FeeScheduleEntry) -> Result<&mut Self, RulesError> {
        for existing in &self.fee_schedules {
            if existing.exchange == row.exchange
                && existing.segment == row.segment
                && existing.instrument_kind == row.instrument_kind
                && existing.side == row.side
                && existing.fee_kind == row.fee_kind
                && existing.valid_range.overlaps(row.valid_range)
                && existing.known_range.overlaps(row.known_range)
            {
                return Err(RulesError::OverlapRejected {
                    table: "bitemporal_fee_schedules",
                    detail: format!(
                        "{:?}:{:?}:{:?}:{:?}:{:?} overlaps valid/known range",
                        row.exchange, row.segment, row.instrument_kind, row.side, row.fee_kind
                    ),
                });
            }
        }
        self.fee_schedules.push(row);
        Ok(self)
    }

    /// Inserts an income-tax rule enforcing `ex_tax_rules_no_overlap`.
    ///
    /// # Errors
    /// Returns [`RulesError::OverlapRejected`] on conflicting ranges.
    pub fn add_tax_rule(&mut self, row: TaxRuleEntry) -> Result<&mut Self, RulesError> {
        for existing in &self.tax_rules {
            if existing.rule_scope == row.rule_scope
                && existing.tax_rule_kind == row.tax_rule_kind
                && existing.valid_range.overlaps(row.valid_range)
                && existing.known_range.overlaps(row.known_range)
            {
                return Err(RulesError::OverlapRejected {
                    table: "bitemporal_tax_rules",
                    detail: format!(
                        "{:?}:{:?} overlaps valid/known range",
                        row.rule_scope, row.tax_rule_kind
                    ),
                });
            }
        }
        self.tax_rules.push(row);
        Ok(self)
    }

    /// Inserts a symbol lineage entry enforcing `ex_symbol_lineage_no_overlap`.
    ///
    /// # Errors
    /// Returns [`RulesError::OverlapRejected`] on conflicting ranges.
    pub fn add_symbol_lineage(&mut self, row: SymbolLineage) -> Result<&mut Self, RulesError> {
        for existing in &self.symbol_lineage {
            if existing.exchange == row.exchange
                && existing.symbol == row.symbol
                && existing.valid_range.overlaps(row.valid_range)
                && existing.known_range.overlaps(row.known_range)
            {
                return Err(RulesError::OverlapRejected {
                    table: "symbol_lineage",
                    detail: format!(
                        "{:?}:{} overlaps valid/known range",
                        row.exchange, row.symbol
                    ),
                });
            }
        }
        self.symbol_lineage.push(row);
        Ok(self)
    }

    /// Appends a daily surveillance restriction entry.
    pub fn add_surveillance(&mut self, row: SurveillanceEntry) -> &mut Self {
        self.surveillance.push(row);
        self
    }

    /// Appends a corporate action record.
    pub fn add_corporate_action(&mut self, row: CorporateActionRecord) -> &mut Self {
        self.corporate_actions.push(row);
        self
    }

    /// Appends a verified Jan 31, 2018 grandfathered FMV entry.
    pub fn add_grandfathered_fmv(&mut self, row: GrandfatheredFmv) -> &mut Self {
        self.grandfathered_fmv.push(row);
        self
    }

    /// Compiles all entries into canonically sorted contiguous slices and computes
    /// the deterministic 32-byte BLAKE3 `rules_snapshot_hash`.
    #[must_use]
    pub fn build(mut self) -> RulesSnapshot {
        self.calendar.holidays.sort_by(|a, b| {
            (
                a.exchange,
                a.segment,
                a.trading_date_yyyymmdd,
                a.known_range.start_ns,
                a.known_range.end_ns,
            )
                .cmp(&(
                    b.exchange,
                    b.segment,
                    b.trading_date_yyyymmdd,
                    b.known_range.start_ns,
                    b.known_range.end_ns,
                ))
        });
        self.calendar.broker_windows.sort_by(|a, b| {
            (
                a.broker_id,
                a.exchange,
                a.segment,
                a.valid_range.start_ns,
                a.known_range.start_ns,
            )
                .cmp(&(
                    b.broker_id,
                    b.exchange,
                    b.segment,
                    b.valid_range.start_ns,
                    b.known_range.start_ns,
                ))
        });
        self.contract_rules.sort_by(|a, b| {
            (
                a.exchange,
                a.segment,
                a.underlying.as_str(),
                a.expiry_series_yyyymmdd,
                a.valid_range.start_ns,
                a.known_range.start_ns,
            )
                .cmp(&(
                    b.exchange,
                    b.segment,
                    b.underlying.as_str(),
                    b.expiry_series_yyyymmdd,
                    b.valid_range.start_ns,
                    b.known_range.start_ns,
                ))
        });
        self.fee_schedules.sort_by(|a, b| {
            (
                a.exchange,
                a.segment,
                a.instrument_kind,
                a.side,
                a.fee_kind,
                a.valid_range.start_ns,
                a.known_range.start_ns,
            )
                .cmp(&(
                    b.exchange,
                    b.segment,
                    b.instrument_kind,
                    b.side,
                    b.fee_kind,
                    b.valid_range.start_ns,
                    b.known_range.start_ns,
                ))
        });
        self.tax_rules.sort_by(|a, b| {
            (
                a.rule_scope,
                a.tax_rule_kind,
                a.valid_range.start_ns,
                a.known_range.start_ns,
            )
                .cmp(&(
                    b.rule_scope,
                    b.tax_rule_kind,
                    b.valid_range.start_ns,
                    b.known_range.start_ns,
                ))
        });
        self.surveillance.sort_by(|a, b| {
            (
                a.trading_date_yyyymmdd,
                a.exchange,
                a.symbol.as_str(),
                a.flag,
            )
                .cmp(&(
                    b.trading_date_yyyymmdd,
                    b.exchange,
                    b.symbol.as_str(),
                    b.flag,
                ))
        });
        self.symbol_lineage.sort_by(|a, b| {
            (
                a.exchange,
                a.symbol.as_str(),
                a.valid_range.start_ns,
                a.known_range.start_ns,
            )
                .cmp(&(
                    b.exchange,
                    b.symbol.as_str(),
                    b.valid_range.start_ns,
                    b.known_range.start_ns,
                ))
        });
        self.corporate_actions.sort_by(|a, b| {
            (
                a.exchange,
                a.symbol_old.as_str(),
                a.ex_date_yyyymmdd,
                a.action_type,
                a.known_range.start_ns,
            )
                .cmp(&(
                    b.exchange,
                    b.symbol_old.as_str(),
                    b.ex_date_yyyymmdd,
                    b.action_type,
                    b.known_range.start_ns,
                ))
        });
        self.grandfathered_fmv
            .sort_by(|a, b| a.isin.as_str().cmp(b.isin.as_str()));

        let hash = compute_canonical_blake3(
            &self.calendar,
            &self.contract_rules,
            &self.fee_schedules,
            &self.tax_rules,
            &self.surveillance,
            &self.symbol_lineage,
            &self.corporate_actions,
            &self.grandfathered_fmv,
        );

        RulesSnapshot {
            snapshot_hash: hash,
            calendar: self.calendar,
            contract_rules: self.contract_rules,
            fee_schedules: self.fee_schedules,
            tax_rules: self.tax_rules,
            surveillance: self.surveillance,
            symbol_lineage: self.symbol_lineage,
            corporate_actions: self.corporate_actions,
            grandfathered_fmv: self.grandfathered_fmv,
        }
    }
}

impl RulesSnapshot {
    /// Returns the canonical 64-character lowercase hex string for `snapshot_hash`.
    #[must_use]
    pub fn snapshot_hash_hex(&self) -> String {
        let mut out = String::with_capacity(64);
        for b in self.snapshot_hash {
            use core::fmt::Write as _;
            let _ = write!(&mut out, "{b:02x}");
        }
        out
    }

    /// Scans all current (`known_range.end_ns == i64::MAX`) contract rules whose
    /// `valid_range.start_ns` falls within `(now_ns, now_ns + horizon_days]` and classifies
    /// each into `T-7d`, `T-3d`, or `T-1d` radar impact reports.
    #[must_use]
    pub fn upcoming_circular_radar(
        &self,
        now_ns: i64,
        horizon_days: u32,
    ) -> Vec<CircularImpactReport> {
        let horizon_ns = i64::from(horizon_days) * 86_400 * NS_PER_SEC;
        let max_eff = now_ns.saturating_add(horizon_ns);
        let mut reports = Vec::new();

        for rule in &self.contract_rules {
            if rule.known_range.end_ns != i64::MAX {
                continue;
            }
            if rule.valid_range.start_ns <= now_ns || rule.valid_range.start_ns > max_eff {
                continue;
            }
            let lead_hours = (rule.valid_range.start_ns - now_ns) / (3_600 * NS_PER_SEC);
            let milestone = if lead_hours <= 24 {
                RadarMilestone::TMinus1d
            } else if lead_hours <= 72 {
                RadarMilestone::TMinus3d
            } else {
                RadarMilestone::TMinus7d
            };

            let prior = self.contract_rule_as_of(
                rule.exchange,
                rule.segment,
                &rule.underlying,
                rule.expiry_series_yyyymmdd,
                BiTemporalPoint::what_if(now_ns, now_ns),
            );
            let old_lot = prior.map(|p| p.lot_size);
            let lot_delta_bps = match old_lot {
                Some(old) if old > 0 => {
                    let diff = i128::from(rule.lot_size) - i128::from(old);
                    let bps = (diff * 10_000) / i128::from(old);
                    i64::try_from(bps).unwrap_or(0)
                }
                _ => 0,
            };
            let expiry_changed = prior.is_some_and(|p| p.expiry_weekday != rule.expiry_weekday);
            let requires_governance_regate = lot_delta_bps.abs() >= 2_000 || expiry_changed;

            reports.push(CircularImpactReport {
                exchange: rule.exchange,
                segment: rule.segment,
                underlying: rule.underlying.clone(),
                milestone,
                effective_from_ns: rule.valid_range.start_ns,
                old_lot_size: old_lot,
                new_lot_size: rule.lot_size,
                lot_delta_bps,
                requires_governance_regate,
                source_ref: rule.source_ref.clone(),
            });
        }
        reports.sort_by_key(|r| (r.effective_from_ns, r.exchange, r.segment));
        reports
    }

    /// Converts this immutable snapshot back into a mutable builder for applying an audited override.
    #[must_use]
    pub fn to_builder(&self) -> RulesSnapshotBuilder {
        RulesSnapshotBuilder {
            calendar: self.calendar.clone(),
            contract_rules: self.contract_rules.clone(),
            fee_schedules: self.fee_schedules.clone(),
            tax_rules: self.tax_rules.clone(),
            surveillance: self.surveillance.clone(),
            symbol_lineage: self.symbol_lineage.clone(),
            corporate_actions: self.corporate_actions.clone(),
            grandfathered_fmv: self.grandfathered_fmv.clone(),
        }
    }
}

impl RulesCalendar for RulesSnapshot {
    fn verify_coverage(&self, from: NaiveDate, to: NaiveDate) -> Result<(), RulesError> {
        self.calendar.verify_coverage(from, to)
    }

    fn next_fire_utc(
        &self,
        spec: &MarketTriggerSpec,
        after_ns: i64,
    ) -> Result<Option<i64>, RulesError> {
        self.calendar.next_fire_utc(spec, after_ns)
    }

    fn active_session_state(&self, now_ns: i64) -> ActiveSessionState {
        self.calendar.active_session_state(now_ns)
    }
}

impl RulesProvider for RulesSnapshot {
    fn snapshot_hash(&self) -> [u8; 32] {
        self.snapshot_hash
    }

    fn session_phase(
        &self,
        exchange: RulesExchange,
        segment: MarketSegment,
        utc_ts_ns: i64,
    ) -> SessionPhase {
        self.calendar
            .session_phase(exchange, segment, utc_ts_ns, utc_ts_ns)
    }

    fn mcx_evening_close_ist_sec(&self, trading_date: NaiveDate) -> u32 {
        MarketCalendar::mcx_evening_close_ist_sec(trading_date)
    }

    fn amo_eligibility(
        &self,
        broker: BrokerId,
        exchange: RulesExchange,
        segment: MarketSegment,
        utc_ts_ns: i64,
    ) -> AmoEligibility {
        self.calendar
            .amo_eligibility(broker, exchange, segment, utc_ts_ns, utc_ts_ns)
    }

    fn contract_rule_as_of(
        &self,
        exchange: RulesExchange,
        segment: MarketSegment,
        underlying: &str,
        expiry_series_yyyymmdd: Option<u32>,
        at: BiTemporalPoint,
    ) -> Option<&ContractRule> {
        // 1. Series-specific multi-lot coexistence lookup first when expiry_series_yyyymmdd is set.
        if let Some(series) = expiry_series_yyyymmdd
            && let Some(rule) = find_contract_in_sorted(
                &self.contract_rules,
                exchange,
                segment,
                underlying,
                Some(series),
                at,
            )
        {
            return Some(rule);
        }
        // 2. Fallback to underlying-wide default (`expiry_series_yyyymmdd == None`).
        find_contract_in_sorted(
            &self.contract_rules,
            exchange,
            segment,
            underlying,
            None,
            at,
        )
    }

    fn fee_schedule_as_of(
        &self,
        exchange: RulesExchange,
        segment: MarketSegment,
        at: BiTemporalPoint,
    ) -> Result<FeeSchedule, RulesError> {
        let start = self
            .fee_schedules
            .partition_point(|e| (e.exchange, e.segment) < (exchange, segment));
        let mut matched = Vec::new();
        for entry in &self.fee_schedules[start..] {
            if entry.exchange != exchange || entry.segment != segment {
                break;
            }
            if entry.valid_range.contains(at.effective_ts_ns)
                && entry.known_range.contains(at.knowledge_ts_ns)
            {
                matched.push(entry.clone());
            }
        }
        if matched.is_empty() {
            return Err(RulesError::MissingFeeSchedule {
                exchange,
                segment,
                ts_ns: at.effective_ts_ns,
            });
        }
        Ok(FeeSchedule {
            exchange,
            segment,
            entries: matched,
        })
    }

    fn tax_rules_as_of(
        &self,
        transfer_date: NaiveDate,
        knowledge_ts_ns: i64,
    ) -> Result<TaxRuleSet, RulesError> {
        let eff_ns = ist_date_sec_to_utc_ns(transfer_date, 12 * 3_600);
        let lookup_kind = |kind: TaxRuleKind| -> Result<i64, RulesError> {
            self.tax_rules
                .iter()
                .find(|r| {
                    r.tax_rule_kind == kind
                        && r.valid_range.contains(eff_ns)
                        && r.known_range.contains(knowledge_ts_ns)
                })
                .map(|r| r.value_i64)
                .ok_or_else(|| {
                    RulesError::MissingTaxRuleWindow(format!("missing {kind:?} on {transfer_date}"))
                })
        };

        Ok(TaxRuleSet {
            stcg_111a_rate_bps: u16::try_from(lookup_kind(TaxRuleKind::Stcg111aRateBps)?)
                .map_err(|_| RulesError::MissingTaxRuleWindow("stcg bps overflow".to_string()))?,
            ltcg_112a_rate_bps: u16::try_from(lookup_kind(TaxRuleKind::Ltcg112aRateBps)?)
                .map_err(|_| RulesError::MissingTaxRuleWindow("ltcg bps overflow".to_string()))?,
            ltcg_112a_exemption_paise: lookup_kind(TaxRuleKind::Ltcg112aExemptionPaise)?,
            cg_surcharge_cap_bps: u16::try_from(lookup_kind(TaxRuleKind::CgSurchargeCapBps)?)
                .map_err(|_| RulesError::MissingTaxRuleWindow("surcharge overflow".to_string()))?,
            health_ed_cess_bps: u16::try_from(lookup_kind(TaxRuleKind::HealthEdCessBps)?)
                .map_err(|_| RulesError::MissingTaxRuleWindow("cess overflow".to_string()))?,
            sec_44ab_digital_limit_paise: lookup_kind(TaxRuleKind::Sec44abDigitalLimitPaise)?,
            sec_44ab_non_digital_limit_paise: lookup_kind(
                TaxRuleKind::Sec44abNonDigitalLimitPaise,
            )?,
            sec_44ad_standard_limit_paise: lookup_kind(TaxRuleKind::Sec44adStandardLimitPaise)?,
            sec_44ad_cash_lte5pct_limit_paise: lookup_kind(
                TaxRuleKind::Sec44adCashLte5pctLimitPaise,
            )?,
        })
    }

    fn verify_tax_rule_continuity(
        &self,
        fy_start: NaiveDate,
        fy_end: NaiveDate,
        knowledge_ts_ns: i64,
    ) -> Result<(), RulesError> {
        verify_tax_rule_continuity(&self.tax_rules, fy_start, fy_end, knowledge_ts_ns)
    }

    fn fmv_2018_01_31(&self, isin: &str) -> Option<i64> {
        let idx = self
            .grandfathered_fmv
            .binary_search_by(|r| r.isin.as_str().cmp(isin))
            .ok()?;
        Some(self.grandfathered_fmv[idx].fmv_high_1e4)
    }

    fn is_fno_banned(
        &self,
        exchange: RulesExchange,
        symbol: &str,
        trading_date: NaiveDate,
    ) -> bool {
        let ymd = date_to_yyyymmdd(trading_date);
        self.surveillance
            .binary_search_by(|e| {
                (
                    e.trading_date_yyyymmdd,
                    e.exchange,
                    e.symbol.as_str(),
                    e.flag,
                )
                    .cmp(&(ymd, exchange, symbol, SurveillanceFlag::FnoBan))
            })
            .is_ok()
    }

    fn resolve_entity_id(
        &self,
        exchange: RulesExchange,
        symbol: &str,
        at: BiTemporalPoint,
    ) -> Option<Uuid> {
        let start = self
            .symbol_lineage
            .partition_point(|e| (e.exchange, e.symbol.as_str()) < (exchange, symbol));
        for row in &self.symbol_lineage[start..] {
            if row.exchange != exchange || row.symbol != symbol {
                break;
            }
            if row.valid_range.contains(at.effective_ts_ns)
                && row.known_range.contains(at.knowledge_ts_ns)
            {
                return Some(row.entity_id);
            }
        }
        None
    }
}

fn find_contract_in_sorted<'a>(
    sorted: &'a [ContractRule],
    exchange: RulesExchange,
    segment: MarketSegment,
    underlying: &str,
    expiry_series_yyyymmdd: Option<u32>,
    at: BiTemporalPoint,
) -> Option<&'a ContractRule> {
    let start = sorted.partition_point(|r| {
        (
            r.exchange,
            r.segment,
            r.underlying.as_str(),
            r.expiry_series_yyyymmdd,
        ) < (exchange, segment, underlying, expiry_series_yyyymmdd)
    });
    for row in &sorted[start..] {
        if row.exchange != exchange
            || row.segment != segment
            || row.underlying != underlying
            || row.expiry_series_yyyymmdd != expiry_series_yyyymmdd
        {
            break;
        }
        if row.valid_range.contains(at.effective_ts_ns)
            && row.known_range.contains(at.knowledge_ts_ns)
        {
            return Some(row);
        }
    }
    None
}

/// Lock-free hot-swappable `ArcSwap<RulesSnapshot>` handle used by `api-gateway`, `trading-engine`,
/// `market-ingestor`, and `research-worker`.
#[derive(Debug)]
pub struct RulesSnapshotHandle {
    inner: ArcSwap<RulesSnapshot>,
}

impl RulesSnapshotHandle {
    /// Creates a new handle initialized with `snapshot`.
    #[must_use]
    pub fn new(snapshot: RulesSnapshot) -> Self {
        Self {
            inner: ArcSwap::from_pointee(snapshot),
        }
    }

    /// Lock-free read of the current [`Arc<RulesSnapshot>`].
    #[inline]
    #[must_use]
    pub fn load(&self) -> Arc<RulesSnapshot> {
        self.inner.load_full()
    }

    /// Atomically swaps in a freshly compiled [`RulesSnapshot`], returning the previous snapshot.
    #[must_use]
    pub fn swap(&self, next: RulesSnapshot) -> Arc<RulesSnapshot> {
        self.inner.swap(Arc::new(next))
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_canonical_blake3(
    calendar: &MarketCalendar,
    contracts: &[ContractRule],
    fees: &[FeeScheduleEntry],
    taxes: &[TaxRuleEntry],
    surv: &[SurveillanceEntry],
    lineage: &[SymbolLineage],
    corp: &[CorporateActionRecord],
    fmv: &[GrandfatheredFmv],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"TF_RULES_SNAPSHOT_V1\0");
    h.update(&calendar.max_covered_yyyymmdd.to_be_bytes());
    h.update(&calendar.amo_safety_buffer_sec.to_be_bytes());
    h.update(&calendar.preopen_guard_sec.to_be_bytes());

    h.update(&(calendar.holidays.len() as u64).to_be_bytes());
    for row in &calendar.holidays {
        h.update(row.exchange.as_str().as_bytes());
        h.update(row.segment.as_str().as_bytes());
        h.update(&row.trading_date_yyyymmdd.to_be_bytes());
        h.update(&row.known_range.start_ns.to_be_bytes());
        h.update(&row.known_range.end_ns.to_be_bytes());
    }

    h.update(&(contracts.len() as u64).to_be_bytes());
    for c in contracts {
        h.update(c.exchange.as_str().as_bytes());
        h.update(c.segment.as_str().as_bytes());
        h.update(c.underlying.as_bytes());
        h.update(&c.expiry_series_yyyymmdd.unwrap_or(0).to_be_bytes());
        h.update(&c.lot_size.to_be_bytes());
        h.update(&c.tick_size_1e4.to_be_bytes());
        h.update(&c.strike_step_1e4.to_be_bytes());
        h.update(&c.freeze_qty.to_be_bytes());
        h.update(&[c.expiry_weekday, u8::from(c.is_weekly_enabled)]);
        h.update(&c.valid_range.start_ns.to_be_bytes());
        h.update(&c.valid_range.end_ns.to_be_bytes());
        h.update(&c.known_range.start_ns.to_be_bytes());
        h.update(&c.known_range.end_ns.to_be_bytes());
    }

    h.update(&(fees.len() as u64).to_be_bytes());
    for f in fees {
        h.update(f.exchange.as_str().as_bytes());
        h.update(f.segment.as_str().as_bytes());
        h.update(&f.rate_1e8.to_be_bytes());
        h.update(&[u8::from(f.gst_taxable)]);
        h.update(&f.valid_range.start_ns.to_be_bytes());
        h.update(&f.valid_range.end_ns.to_be_bytes());
        h.update(&f.known_range.start_ns.to_be_bytes());
        h.update(&f.known_range.end_ns.to_be_bytes());
    }

    h.update(&(taxes.len() as u64).to_be_bytes());
    for t in taxes {
        h.update(&t.value_i64.to_be_bytes());
        h.update(&t.valid_range.start_ns.to_be_bytes());
        h.update(&t.valid_range.end_ns.to_be_bytes());
        h.update(&t.known_range.start_ns.to_be_bytes());
        h.update(&t.known_range.end_ns.to_be_bytes());
    }

    h.update(&(surv.len() as u64).to_be_bytes());
    for s in surv {
        h.update(&s.trading_date_yyyymmdd.to_be_bytes());
        h.update(s.exchange.as_str().as_bytes());
        h.update(s.symbol.as_bytes());
    }

    h.update(&(lineage.len() as u64).to_be_bytes());
    for l in lineage {
        h.update(l.entity_id.as_bytes());
        h.update(l.exchange.as_str().as_bytes());
        h.update(l.symbol.as_bytes());
        h.update(l.isin.as_bytes());
        h.update(&l.valid_range.start_ns.to_be_bytes());
        h.update(&l.valid_range.end_ns.to_be_bytes());
    }

    h.update(&(corp.len() as u64).to_be_bytes());
    for ca in corp {
        h.update(ca.entity_id.as_bytes());
        h.update(&ca.ex_date_yyyymmdd.to_be_bytes());
        h.update(&ca.ratio_num.to_be_bytes());
        h.update(&ca.ratio_den.to_be_bytes());
        h.update(&ca.dividend_1e4.to_be_bytes());
    }

    h.update(&(fmv.len() as u64).to_be_bytes());
    for g in fmv {
        h.update(g.isin.as_bytes());
        h.update(&g.fmv_high_1e4.to_be_bytes());
    }

    *h.finalize().as_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lookup::BiTemporalRange;

    fn mk_contract(underlying: &str, lot: u32, v0: i64, v1: i64) -> ContractRule {
        ContractRule {
            exchange: RulesExchange::Nse,
            segment: MarketSegment::Fno,
            underlying: underlying.to_string(),
            expiry_series_yyyymmdd: None,
            lot_size: lot,
            tick_size_1e4: 500,
            strike_step_1e4: 500_000,
            freeze_qty: 1_800,
            expiry_weekday: 2,
            is_weekly_enabled: true,
            physical_delivery_ramp_bps: None,
            stock_fno_roll_cutoff_ist: None,
            mcx_tender_schedule: None,
            valid_range: BiTemporalRange::new(v0, v1).expect("range"),
            known_range: BiTemporalRange::unbounded_from(0),
            source_ref: "TEST".to_string(),
        }
    }

    #[test]
    fn blake3_hash_is_order_invariant_and_arcswap_reloads() {
        let r1 = mk_contract("NIFTY", 75, 1_000, 2_000);
        let r2 = mk_contract("NIFTY", 65, 2_000, i64::MAX);
        let r3 = mk_contract("BANKNIFTY", 30, 1_000, i64::MAX);

        let mut b1 = RulesSnapshotBuilder::default();
        b1.add_contract_rule(r1.clone()).expect("r1");
        b1.add_contract_rule(r2.clone()).expect("r2");
        b1.add_contract_rule(r3.clone()).expect("r3");
        let s1 = b1.build();

        let mut b2 = RulesSnapshotBuilder::default();
        b2.add_contract_rule(r3).expect("r3");
        b2.add_contract_rule(r2).expect("r2");
        b2.add_contract_rule(r1).expect("r1");
        let s2 = b2.build();

        assert_eq!(s1.snapshot_hash, s2.snapshot_hash);
        assert_eq!(s1.snapshot_hash_hex().len(), 64);

        let handle = RulesSnapshotHandle::new(s1);
        let snap = handle.load();
        assert_eq!(
            snap.contract_rule_as_of(
                RulesExchange::Nse,
                MarketSegment::Fno,
                "NIFTY",
                None,
                BiTemporalPoint::as_of(1_500)
            )
            .map(|c| c.lot_size),
            Some(75)
        );
        assert_eq!(
            snap.contract_rule_as_of(
                RulesExchange::Nse,
                MarketSegment::Fno,
                "NIFTY",
                None,
                BiTemporalPoint::as_of(2_500)
            )
            .map(|c| c.lot_size),
            Some(65)
        );
    }

    #[test]
    fn upcoming_circular_radar_classifies_milestones_and_governance_regate() {
        let now = 1_000_000 * NS_PER_SEC;
        let in_2_days = now + 2 * 86_400 * NS_PER_SEC;
        let mut b = RulesSnapshotBuilder::default();
        b.add_contract_rule(mk_contract("NIFTY", 25, 0, in_2_days))
            .expect("old");
        b.add_contract_rule(mk_contract("NIFTY", 75, in_2_days, i64::MAX))
            .expect("new");
        let snap = b.build();

        let reports = snap.upcoming_circular_radar(now, 7);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].milestone, RadarMilestone::TMinus3d);
        assert_eq!(reports[0].old_lot_size, Some(25));
        assert_eq!(reports[0].new_lot_size, 75);
        assert_eq!(reports[0].lot_delta_bps, 20_000); // +200%
        assert!(reports[0].requires_governance_regate);
    }
}
