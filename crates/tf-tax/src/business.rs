//! Indian Business Income (`SPECULATIVE_INTRADAY` vs `NON_SPECULATIVE_FNO_MCX`), ITM physical
//! delivery booking, Section 36(1)(xv) STT deduction, 2022 revised ICAI absolute-profit turnover
//! (plus legacy option-sale toggle), and Section 44AB audit threshold alerting (`tf-p4-f7-t2`,
//! `ARCH-09` 100% float-free).

use std::collections::{BTreeMap, VecDeque};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::fifo::{BrokerSegment, LiveFillOnly, TaxBrokerId, TaxSide};
use crate::math::{TaxMathError, consume_fifo_tranche, value_paise_from_price_1e4};

/// Section 44AB digital (`>= 95%` digital receipts/payments) audit threshold: `₹10 Crore`.
pub const SEC_44AB_DIGITAL_LIMIT_PAISE: i64 = 10_000_000_000;
/// Section 44AD standard presumptive turnover threshold: `₹2 Crore`.
pub const SEC_44AD_STANDARD_LIMIT_PAISE: i64 = 2_000_000_000;
/// Section 44AD `<= 5%` cash turnover threshold: `₹3 Crore`.
pub const SEC_44AD_CASH_LTE5_LIMIT_PAISE: i64 = 3_000_000_000;
/// Section 44AD minimum presumptive profit floor for digital receipts (`6.00% = 600 bps`).
pub const SEC_44AD_MIN_PROFIT_DIGITAL_BPS: i64 = 600;

/// Business income head matching `m0019` `tax_business_pnl.business_head`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BusinessHead {
    /// Cash equity intraday (`Sec 43(5)` speculative business income).
    SpeculativeIntraday,
    /// NSE/BSE/MCX Futures & Options (`Sec 43(5)(d)/(e)` non-speculative business income).
    NonSpeculativeFnoMcx,
}

/// One closed intraday, F&O, or MCX business-income trade row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusinessTradeRow {
    /// Business head (`SPECULATIVE_INTRADAY` or `NON_SPECULATIVE_FNO_MCX`).
    pub business_head: BusinessHead,
    /// Instrument identifier.
    pub instrument_id: String,
    /// Close date (IST).
    pub close_date_ist: NaiveDate,
    /// Gross P&L in paise (positive = profit, negative = loss).
    pub gross_pnl_paise: i64,
    /// Option sale value in paise (only used when legacy pre-2022 ICAI option-sale toggle is enabled).
    pub option_sale_premium_paise: i64,
    /// STT / CTT paid on this trade (deductible under Sec 36(1)(xv) for Business Income!).
    pub stt_ctt_paise: i64,
    /// Other statutory charges + brokerage (paise, deductible).
    pub other_charges_paise: i64,
    /// True if settled via ITM physical delivery booking.
    pub is_itm_physical_delivery: bool,
}

/// Deductible trading business expense (`m0019` `tax_business_expenses`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusinessExpense {
    /// Category (`DATA_FEED`, `VPS_INTERNET`, `HARDWARE_DEPR`, `ADVISORY_CA`, `SOFTWARE`, `OTHER`).
    pub category: String,
    /// Amount in paise (`> 0`).
    pub amount_paise: i64,
    /// Date incurred (IST).
    pub incurred_date_ist: NaiveDate,
    /// Receipt SHA-256 hex digest.
    pub receipt_sha256: String,
    /// Audit notes.
    pub notes: String,
}

/// Section 44AB audit threshold alert tier (`80%`, `95%`, `100%` -> P1 alert).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Sec44abAlertLevel {
    /// Below `80%` of threshold and profit `>= 6%` (or no audit trigger).
    Clear,
    /// Reached `>= 80%` of ₹10 Cr digital threshold (`P1` early warning).
    Warn80Pct,
    /// Reached `>= 95%` of ₹10 Cr digital threshold (`P1` high urgency).
    Warn95Pct,
    /// Reached `>= 100%` of ₹10 Cr threshold or Sec 44AB(e)/`< 6%` mandatory CA audit trigger (`P1`).
    MandatoryAudit100Pct,
}

/// Aggregate FY Business Income & ICAI turnover summary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusinessIncomeSummary {
    /// Speculative intraday gross P&L (paise).
    pub speculative_gross_pnl_paise: i64,
    /// Speculative intraday net P&L after Sec 36(1)(xv) STT & charges (paise).
    pub speculative_net_pnl_paise: i64,
    /// Speculative ICAI turnover (`sum(|pnl|)`, paise).
    pub speculative_icai_turnover_paise: i64,
    /// Non-speculative F&O/MCX gross P&L (paise).
    pub non_speculative_gross_pnl_paise: i64,
    /// Non-speculative F&O/MCX net P&L after Sec 36(1)(xv) STT, charges & business expenses (paise).
    pub non_speculative_net_pnl_paise: i64,
    /// Non-speculative ICAI turnover (`sum(|pnl|)` or legacy `+ option_sale_premium`, paise).
    pub non_speculative_icai_turnover_paise: i64,
    /// Total combined ICAI turnover (paise).
    pub total_icai_turnover_paise: i64,
    /// Total STT/CTT deducted under Sec 36(1)(xv) (paise).
    pub total_stt_deducted_paise: i64,
    /// Total business expenses deducted (paise).
    pub total_expenses_deducted_paise: i64,
    /// Count of ITM physical-delivery booked rows.
    pub itm_physical_delivery_count: usize,
    /// Sec 44AB turnover utilization in basis points against ₹10 Cr digital limit.
    pub sec_44ab_utilization_bps: i64,
    /// True if digital presumptive profit `< 6%` with total income above basic exemption or loss claimed.
    pub below_6pct_profit_flag: bool,
    /// Sec 44AB alert tier (`80%` / `95%` / `100%`).
    pub sec_44ab_alert: Sec44abAlertLevel,
    /// True if statutory Section 44AB CA Tax Audit is required.
    pub tax_audit_required: bool,
    /// Optional P1 alert code emitted at `80%`, `95%`, or `100%`.
    pub emitted_p1_alert_code: Option<String>,
}

/// Computes exact integer FY business P&L, Sec 36(1)(xv) STT deductions, ICAI turnover
/// (2022 revised guidance `sum(|pnl|)` by default, or legacy `+ option_sale_premium`), and
/// Section 44AB audit threshold alerts.
///
/// # Errors
/// Returns [`TaxMathError::Overflow`] on integer overflow.
pub fn compute_business_income(
    rows: &[BusinessTradeRow],
    expenses: &[BusinessExpense],
    icai_legacy_opt_prem: bool,
    opted_out_sec_44ad_in_prior_5y: bool,
) -> Result<BusinessIncomeSummary, TaxMathError> {
    let mut spec_gross = 0_i64;
    let mut spec_net = 0_i64;
    let mut spec_turn = 0_i64;
    let mut non_spec_gross = 0_i64;
    let mut non_spec_net = 0_i64;
    let mut non_spec_turn = 0_i64;
    let mut total_stt = 0_i64;
    let mut itm_phys_count = 0_usize;

    for row in rows {
        // Sec 36(1)(xv): STT/CTT IS deductible for business income!
        let row_net = row
            .gross_pnl_paise
            .checked_sub(row.stt_ctt_paise)
            .and_then(|v| v.checked_sub(row.other_charges_paise))
            .ok_or(TaxMathError::Overflow)?;
        let abs_pnl = row.gross_pnl_paise.abs();
        let row_turnover = if icai_legacy_opt_prem {
            abs_pnl
                .checked_add(row.option_sale_premium_paise.max(0))
                .ok_or(TaxMathError::Overflow)?
        } else {
            abs_pnl
        };

        total_stt = total_stt
            .checked_add(row.stt_ctt_paise)
            .ok_or(TaxMathError::Overflow)?;
        if row.is_itm_physical_delivery {
            itm_phys_count += 1;
        }

        match row.business_head {
            BusinessHead::SpeculativeIntraday => {
                spec_gross = spec_gross
                    .checked_add(row.gross_pnl_paise)
                    .ok_or(TaxMathError::Overflow)?;
                spec_net = spec_net
                    .checked_add(row_net)
                    .ok_or(TaxMathError::Overflow)?;
                spec_turn = spec_turn
                    .checked_add(row_turnover)
                    .ok_or(TaxMathError::Overflow)?;
            }
            BusinessHead::NonSpeculativeFnoMcx => {
                non_spec_gross = non_spec_gross
                    .checked_add(row.gross_pnl_paise)
                    .ok_or(TaxMathError::Overflow)?;
                non_spec_net = non_spec_net
                    .checked_add(row_net)
                    .ok_or(TaxMathError::Overflow)?;
                non_spec_turn = non_spec_turn
                    .checked_add(row_turnover)
                    .ok_or(TaxMathError::Overflow)?;
            }
        }
    }

    let mut total_expenses = 0_i64;
    for exp in expenses {
        total_expenses = total_expenses
            .checked_add(exp.amount_paise.max(0))
            .ok_or(TaxMathError::Overflow)?;
    }
    non_spec_net = non_spec_net
        .checked_sub(total_expenses)
        .ok_or(TaxMathError::Overflow)?;

    let total_turn = spec_turn
        .checked_add(non_spec_turn)
        .ok_or(TaxMathError::Overflow)?;
    let util_bps =
        i64::try_from((i128::from(total_turn) * 10_000) / i128::from(SEC_44AB_DIGITAL_LIMIT_PAISE))
            .map_err(|_| TaxMathError::Overflow)?;

    // Check < 6% net profit against non-speculative + speculative turnover via exact i128 cross-multiply.
    let combined_net = spec_net.saturating_add(non_spec_net);
    let below_6pct_profit_flag = total_turn > 0
        && i128::from(combined_net) * 10_000
            < i128::from(total_turn) * i128::from(SEC_44AD_MIN_PROFIT_DIGITAL_BPS);

    // Mandatory CA audit if turnover > ₹10 Cr digital limit, OR Sec 44AB(e) triggered
    // (within ₹2–3 Cr presumptive window, opted out of 44AD within 5y, and profit < 6%).
    let audit_by_turnover = total_turn > SEC_44AB_DIGITAL_LIMIT_PAISE;
    let audit_by_44ad_opt_out = opted_out_sec_44ad_in_prior_5y
        && total_turn <= SEC_44AD_CASH_LTE5_LIMIT_PAISE
        && below_6pct_profit_flag;
    let tax_audit_required = audit_by_turnover || audit_by_44ad_opt_out;

    let (sec_44ab_alert, emitted_p1_alert_code) = if tax_audit_required || util_bps >= 10_000 {
        (
            Sec44abAlertLevel::MandatoryAudit100Pct,
            Some("TAX_SEC_44AB_AUDIT_100PCT".to_owned()),
        )
    } else if util_bps >= 9_500 {
        (
            Sec44abAlertLevel::Warn95Pct,
            Some("TAX_SEC_44AB_THRESHOLD_95PCT".to_owned()),
        )
    } else if util_bps >= 8_000 {
        (
            Sec44abAlertLevel::Warn80Pct,
            Some("TAX_SEC_44AB_THRESHOLD_80PCT".to_owned()),
        )
    } else {
        (Sec44abAlertLevel::Clear, None)
    };

    Ok(BusinessIncomeSummary {
        speculative_gross_pnl_paise: spec_gross,
        speculative_net_pnl_paise: spec_net,
        speculative_icai_turnover_paise: spec_turn,
        non_speculative_gross_pnl_paise: non_spec_gross,
        non_speculative_net_pnl_paise: non_spec_net,
        non_speculative_icai_turnover_paise: non_spec_turn,
        total_icai_turnover_paise: total_turn,
        total_stt_deducted_paise: total_stt,
        total_expenses_deducted_paise: total_expenses,
        itm_physical_delivery_count: itm_phys_count,
        sec_44ab_utilization_bps: util_bps,
        below_6pct_profit_flag,
        sec_44ab_alert,
        tax_audit_required,
        emitted_p1_alert_code,
    })
}

/// Per-broker turnover, P&L, and charge breakdown for Paper `11.1` / `11.5`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusinessBrokerBreakdown {
    /// Broker identifier (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: TaxBrokerId,
    /// Closed trade rows attributed to this broker.
    pub closed_trades: usize,
    /// Total ICAI turnover (paise).
    pub icai_turnover_paise: i64,
    /// Gross P&L (paise).
    pub gross_pnl_paise: i64,
    /// Total STT/CTT deducted (paise).
    pub stt_ctt_paise: i64,
    /// Other statutory charges & brokerage (paise).
    pub other_charges_paise: i64,
    /// Net P&L after charges (paise).
    pub net_pnl_paise: i64,
}

#[derive(Clone, Debug)]
struct OpenBusinessLeg {
    side: TaxSide,
    remaining_qty: i64,
    remaining_value_paise: i64,
    remaining_stt_paise: i64,
    remaining_other_charges_paise: i64,
}

/// Pairs non-`EQ_DELIVERY` validated live fills (`EqIntraday`, `FoFut`, `FoOpt`, `McxFut`, `McxOpt`)
/// per `(pan_entity_id, broker_id, segment, instrument_id)` using exact integer FIFO matching into
/// [`BusinessTradeRow`]s plus per-broker breakdowns.
///
/// # Errors
/// Returns [`TaxMathError::Overflow`] on integer overflow.
pub fn pair_business_fills_to_rows(
    fills: &[LiveFillOnly],
) -> Result<(Vec<BusinessTradeRow>, Vec<BusinessBrokerBreakdown>), TaxMathError> {
    let mut indices: Vec<usize> = (0..fills.len()).collect();
    indices.sort_by_key(|&i| {
        (
            fills[i].inner().trade_ts_utc_secs,
            fills[i].inner().fill_seq,
        )
    });

    let mut open_legs: BTreeMap<
        (Uuid, TaxBrokerId, BrokerSegment, String),
        VecDeque<OpenBusinessLeg>,
    > = BTreeMap::new();
    let mut rows = Vec::new();
    let mut by_broker: BTreeMap<TaxBrokerId, BusinessBrokerBreakdown> = BTreeMap::new();

    for idx in indices {
        let f = fills[idx].inner();
        let business_head = match f.segment {
            BrokerSegment::EqDelivery => continue,
            BrokerSegment::EqIntraday => BusinessHead::SpeculativeIntraday,
            BrokerSegment::FoFut
            | BrokerSegment::FoOpt
            | BrokerSegment::McxFut
            | BrokerSegment::McxOpt => BusinessHead::NonSpeculativeFnoMcx,
        };

        let key = (
            f.pan_entity_id,
            f.broker_id,
            f.segment,
            f.instrument_id.clone(),
        );
        let queue = open_legs.entry(key).or_default();

        let mut rem_qty = f.qty;
        let mut rem_val = value_paise_from_price_1e4(f.qty, f.price_1e4)?;
        let mut rem_stt = f.stt_paise;
        let mut rem_other = f.transfer_exp_excl_stt_paise;
        let is_opt = matches!(f.segment, BrokerSegment::FoOpt | BrokerSegment::McxOpt);

        while rem_qty > 0 {
            let Some(front) = queue.front_mut() else {
                break;
            };
            if front.side == f.side {
                break;
            }
            let matched = rem_qty.min(front.remaining_qty);
            let (open_val, open_val_left) =
                consume_fifo_tranche(front.remaining_value_paise, front.remaining_qty, matched)?;
            let (open_stt, open_stt_left) =
                consume_fifo_tranche(front.remaining_stt_paise, front.remaining_qty, matched)?;
            let (open_oth, open_oth_left) = consume_fifo_tranche(
                front.remaining_other_charges_paise,
                front.remaining_qty,
                matched,
            )?;

            let (close_val, close_val_left) = consume_fifo_tranche(rem_val, rem_qty, matched)?;
            let (close_stt, close_stt_left) = consume_fifo_tranche(rem_stt, rem_qty, matched)?;
            let (close_oth, close_oth_left) = consume_fifo_tranche(rem_other, rem_qty, matched)?;

            let (gross_pnl, opt_sale_prem) = match front.side {
                TaxSide::Buy => (
                    close_val
                        .checked_sub(open_val)
                        .ok_or(TaxMathError::Overflow)?,
                    if is_opt { close_val } else { 0 },
                ),
                TaxSide::Sell => (
                    open_val
                        .checked_sub(close_val)
                        .ok_or(TaxMathError::Overflow)?,
                    if is_opt { open_val } else { 0 },
                ),
            };
            let tot_stt = open_stt
                .checked_add(close_stt)
                .ok_or(TaxMathError::Overflow)?;
            let tot_oth = open_oth
                .checked_add(close_oth)
                .ok_or(TaxMathError::Overflow)?;
            let net_pnl = gross_pnl
                .checked_sub(tot_stt)
                .and_then(|v| v.checked_sub(tot_oth))
                .ok_or(TaxMathError::Overflow)?;

            rows.push(BusinessTradeRow {
                business_head,
                instrument_id: f.instrument_id.clone(),
                close_date_ist: f.trade_date_ist,
                gross_pnl_paise: gross_pnl,
                option_sale_premium_paise: opt_sale_prem,
                stt_ctt_paise: tot_stt,
                other_charges_paise: tot_oth,
                is_itm_physical_delivery: false,
            });

            let entry = by_broker
                .entry(f.broker_id)
                .or_insert(BusinessBrokerBreakdown {
                    broker_id: f.broker_id,
                    closed_trades: 0,
                    icai_turnover_paise: 0,
                    gross_pnl_paise: 0,
                    stt_ctt_paise: 0,
                    other_charges_paise: 0,
                    net_pnl_paise: 0,
                });
            entry.closed_trades = entry.closed_trades.saturating_add(1);
            entry.icai_turnover_paise = entry.icai_turnover_paise.saturating_add(gross_pnl.abs());
            entry.gross_pnl_paise = entry.gross_pnl_paise.saturating_add(gross_pnl);
            entry.stt_ctt_paise = entry.stt_ctt_paise.saturating_add(tot_stt);
            entry.other_charges_paise = entry.other_charges_paise.saturating_add(tot_oth);
            entry.net_pnl_paise = entry.net_pnl_paise.saturating_add(net_pnl);

            front.remaining_qty -= matched;
            front.remaining_value_paise = open_val_left;
            front.remaining_stt_paise = open_stt_left;
            front.remaining_other_charges_paise = open_oth_left;
            if front.remaining_qty == 0 {
                queue.pop_front();
            }

            rem_qty -= matched;
            rem_val = close_val_left;
            rem_stt = close_stt_left;
            rem_other = close_oth_left;
        }

        if rem_qty > 0 {
            queue.push_back(OpenBusinessLeg {
                side: f.side,
                remaining_qty: rem_qty,
                remaining_value_paise: rem_val,
                remaining_stt_paise: rem_stt,
                remaining_other_charges_paise: rem_other,
            });
        }
    }

    Ok((rows, by_broker.into_values().collect()))
}
