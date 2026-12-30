//! Indian Business Income (`SPECULATIVE_INTRADAY` vs `NON_SPECULATIVE_FNO_MCX`), ITM physical
//! delivery booking, Section 36(1)(xv) STT deduction, 2022 revised ICAI absolute-profit turnover
//! (plus legacy option-sale toggle), and Section 44AB audit threshold alerting (`tf-p4-f7-t2`,
//! `ARCH-09` 100% float-free).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::math::TaxMathError;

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

/// Section 44AB audit threshold alert tier (`80%`, `95%`, `100%` -> C12 P1 alert).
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
    /// Optional C12 P1 alert code emitted at `80%`, `95%`, or `100%`.
    pub c12_p1_alert_code: Option<String>,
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

    let (sec_44ab_alert, c12_p1_alert_code) = if tax_audit_required || util_bps >= 10_000 {
        (
            Sec44abAlertLevel::MandatoryAudit100Pct,
            Some("C21_SEC_44AB_AUDIT_100PCT".to_owned()),
        )
    } else if util_bps >= 9_500 {
        (
            Sec44abAlertLevel::Warn95Pct,
            Some("C21_SEC_44AB_THRESHOLD_95PCT".to_owned()),
        )
    } else if util_bps >= 8_000 {
        (
            Sec44abAlertLevel::Warn80Pct,
            Some("C21_SEC_44AB_THRESHOLD_80PCT".to_owned()),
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
        c12_p1_alert_code,
    })
}
