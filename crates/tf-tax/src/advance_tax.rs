//! Quarterly Advance Tax (`Sec 208`, `15%/45%/75%/100%`, `12%/36%` safe harbors, post-installment
//! Capital Gains proviso), `Rule 119A` rounding, `Sec 234B`/`Sec 234C` interest estimators, and
//! Tax-Loss Harvesting (`TLH`) radar (`tf-p4-f7-t2`, `ARCH-09` 100% float-free).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::fifo::{FifoLot, GainClass, classify_equity_holding};
use crate::math::{
    TaxMathError, TaxRegime, apply_bps_paise, rule_119a_floor_100_inr_paise,
    value_paise_from_price_1e4,
};

/// Section 208 minimum assessed tax liability floor (`₹10,000 = 1_000_000` paise).
pub const SEC_208_ADVANCE_TAX_FLOOR_PAISE: i64 = 1_000_000;
/// Section 234B safe-harbor threshold (`90.00% = 9_000 bps`).
pub const SEC_234B_THRESHOLD_BPS: i64 = 9_000;
/// Section 234B & 234C monthly simple interest rate (`1.00% = 100 bps` per month).
pub const INTEREST_RATE_PER_MONTH_BPS: i64 = 100;

/// Cumulative quarterly Advance Tax targets and safe-harbor floors (bps).
/// Q1 (15 Jun): 15% target, 12% safe harbor, 3 months deferment.
/// Q2 (15 Sep): 45% target, 36% safe harbor, 3 months deferment.
/// Q3 (15 Dec): 75% target, 75% floor, 3 months deferment.
/// Q4 (15 Mar): 100% target, 100% floor, 1 month deferment.
pub const ADVANCE_TAX_QUARTERS: [(u8, i64, i64, i64); 4] = [
    (1, 1_500, 1_200, 3),
    (2, 4_500, 3_600, 3),
    (3, 7_500, 7_500, 3),
    (4, 10_000, 10_000, 1),
];

/// Input parameters for Advance Tax & Sections 234B/234C interest calculation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdvanceTaxInput {
    /// Total assessed tax on regular/business income excluding post-installment CG spikes (paise).
    pub non_cg_tax_paise: i64,
    /// Capital-gains tax arising in each of the 4 quarters (`[Q1, Q2, Q3, Q4]`, plus Q5 `16 Mar–31 Mar`
    /// folded into post-Q4 proviso) — enables statutory Sec 234C post-installment CG proviso!
    pub cg_tax_by_quarter_paise: [i64; 4],
    /// Capital-gains tax arising after March 15 (`16 Mar – 31 Mar`, payable by `31 Mar` without 234C).
    pub cg_tax_after_mar15_paise: i64,
    /// Total TDS/TCS credit available for the FY (paise).
    pub tds_tcs_credit_paise: i64,
    /// Cumulative advance tax actually paid on or before `[15 Jun, 15 Sep, 15 Dec, 15 Mar]` (paise).
    pub cumulative_paid_by_due_date_paise: [i64; 4],
    /// Total advance tax paid on or before March 31 of the FY (for Sec 234B and post-Mar-15 CG proviso).
    pub total_paid_by_mar31_paise: i64,
    /// Number of months from April 1 to ITR filing/self-assessment payment date for Sec 234B (`>= 1`).
    pub sec_234b_months: i64,
}

/// Per-quarter Advance Tax breakdown for `Sec 234C`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarterAdvanceTaxStatus {
    /// Quarter index (`1..=4`).
    pub quarter: u8,
    /// Cumulative target tax required by due date (paise).
    pub required_cumulative_paise: i64,
    /// Safe-harbor floor below which 234C triggers (paise).
    pub safe_harbor_floor_paise: i64,
    /// Cumulative advance tax paid by due date (paise).
    pub paid_cumulative_paise: i64,
    /// Shortfall after Rule 119A ₹100 floor rounding (paise).
    pub shortfall_rounded_paise: i64,
    /// `Sec 234C` interest for this quarter (paise).
    pub interest_234c_paise: i64,
}

/// Complete Advance Tax & Sections 234B/234C estimation summary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdvanceTaxEstimate {
    /// Total assessed tax net of TDS/TCS (`>= 0`, paise).
    pub net_assessed_tax_paise: i64,
    /// True iff `net_assessed_tax_paise >= ₹10,000` (`Sec 208`).
    pub advance_tax_applicable: bool,
    /// Per-quarter `Sec 234C` schedules.
    pub quarters: Vec<QuarterAdvanceTaxStatus>,
    /// Total `Sec 234C` deferment interest (paise).
    pub total_sec_234c_interest_paise: i64,
    /// Total `Sec 234B` default interest (`< 90%` paid by March 31, paise).
    pub sec_234b_interest_paise: i64,
    /// Total combined `234B + 234C` interest (paise).
    pub total_interest_paise: i64,
}

/// Computes exact integer Advance Tax liability and Sections 234B/234C interest with
/// Rule 119A ₹100 floor rounding, Q1 `12%` / Q2 `36%` safe harbors, and the Sec 234C
/// post-installment Capital Gains proviso.
///
/// # Errors
/// Returns [`TaxMathError::Overflow`] on integer overflow.
pub fn estimate_advance_tax_and_interest(
    input: &AdvanceTaxInput,
) -> Result<AdvanceTaxEstimate, TaxMathError> {
    let total_cg: i64 = input
        .cg_tax_by_quarter_paise
        .iter()
        .copied()
        .fold(input.cg_tax_after_mar15_paise, i64::saturating_add);
    let gross_tax = input
        .non_cg_tax_paise
        .checked_add(total_cg)
        .ok_or(TaxMathError::Overflow)?;
    let net_assessed = gross_tax.saturating_sub(input.tds_tcs_credit_paise).max(0);

    if net_assessed < SEC_208_ADVANCE_TAX_FLOOR_PAISE {
        return Ok(AdvanceTaxEstimate {
            net_assessed_tax_paise: net_assessed,
            advance_tax_applicable: false,
            quarters: Vec::new(),
            total_sec_234c_interest_paise: 0,
            sec_234b_interest_paise: 0,
            total_interest_paise: 0,
        });
    }

    // Regular (non-CG) tax net of TDS forms the baseline for 15%/45%/75%/100% installments.
    // Capital gains occurring in quarter q are only required from quarter q onwards (Sec 234C proviso).
    let base_non_cg_net = input
        .non_cg_tax_paise
        .saturating_sub(input.tds_tcs_credit_paise)
        .max(0);
    let excess_tds = input
        .tds_tcs_credit_paise
        .saturating_sub(input.non_cg_tax_paise)
        .max(0);

    let mut cum_cg = 0_i64;
    let mut quarters = Vec::with_capacity(4);
    let mut total_234c = 0_i64;

    for (idx, &(q, target_bps, safe_bps, months)) in ADVANCE_TAX_QUARTERS.iter().enumerate() {
        cum_cg = cum_cg.saturating_add(input.cg_tax_by_quarter_paise[idx]);
        let cg_due_by_q = cum_cg.saturating_sub(excess_tds).max(0);

        let non_cg_target = apply_bps_paise(base_non_cg_net, target_bps)?;
        let non_cg_safe = apply_bps_paise(base_non_cg_net, safe_bps)?;

        // Under Sec 234C first proviso, CG realized up to quarter q must be paid in full by
        // remaining installments, while CG realized AFTER quarter q carries zero 234C penalty for q.
        let required_cum = non_cg_target.saturating_add(cg_due_by_q);
        let safe_floor = non_cg_safe.saturating_add(cg_due_by_q);
        let paid = input.cumulative_paid_by_due_date_paise[idx];

        let (shortfall_rounded, interest) = if paid >= safe_floor {
            (0, 0)
        } else {
            let raw_shortfall = required_cum.saturating_sub(paid).max(0);
            let rounded = rule_119a_floor_100_inr_paise(raw_shortfall);
            let monthly = apply_bps_paise(rounded, INTEREST_RATE_PER_MONTH_BPS)?;
            let q_interest = monthly.checked_mul(months).ok_or(TaxMathError::Overflow)?;
            (rounded, q_interest)
        };

        total_234c = total_234c
            .checked_add(interest)
            .ok_or(TaxMathError::Overflow)?;
        quarters.push(QuarterAdvanceTaxStatus {
            quarter: q,
            required_cumulative_paise: required_cum,
            safe_harbor_floor_paise: safe_floor,
            paid_cumulative_paise: paid,
            shortfall_rounded_paise: shortfall_rounded,
            interest_234c_paise: interest,
        });
    }

    // Sec 234B: triggers if advance tax paid by March 31 < 90% of net assessed tax.
    let threshold_90 = apply_bps_paise(net_assessed, SEC_234B_THRESHOLD_BPS)?;
    let sec_234b_interest = if input.total_paid_by_mar31_paise >= threshold_90 {
        0
    } else {
        let shortfall = net_assessed
            .saturating_sub(input.total_paid_by_mar31_paise)
            .max(0);
        let rounded = rule_119a_floor_100_inr_paise(shortfall);
        let monthly = apply_bps_paise(rounded, INTEREST_RATE_PER_MONTH_BPS)?;
        monthly
            .checked_mul(input.sec_234b_months.max(1))
            .ok_or(TaxMathError::Overflow)?
    };

    let total_interest = total_234c
        .checked_add(sec_234b_interest)
        .ok_or(TaxMathError::Overflow)?;

    Ok(AdvanceTaxEstimate {
        net_assessed_tax_paise: net_assessed,
        advance_tax_applicable: true,
        quarters,
        total_sec_234c_interest_paise: total_234c,
        sec_234b_interest_paise: sec_234b_interest,
        total_interest_paise: total_interest,
    })
}

/// Candidate unrealized-loss lot identified by the Tax-Loss Harvesting (`TLH`) radar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TlhOpportunity {
    /// ISIN of the open holding.
    pub isin: String,
    /// Open quantity available to harvest.
    pub qty: i64,
    /// Holding class if sold on `as_of_date_ist`.
    pub gain_class: GainClass,
    /// Current cost basis (paise).
    pub cost_basis_paise: i64,
    /// Mark-to-market value (paise).
    pub market_value_paise: i64,
    /// Unrealized loss magnitude (`> 0`, paise).
    pub unrealized_loss_paise: i64,
    /// Estimated tax offset savings in paise (at 20% STCG or 12.5% LTCG + 4% cess).
    pub estimated_tax_savings_paise: i64,
}

/// Scans open FIFO lots against current LTPs (`1e-4` INR) to surface deterministic
/// Tax-Loss Harvesting (`TLH`) candidates above `min_loss_paise` (pure integer math, zero floats).
///
/// # Errors
/// Returns [`TaxMathError::Overflow`] on integer overflow.
pub fn scan_tlh_radar(
    open_lots: &[FifoLot],
    ltp_1e4_by_isin: &std::collections::BTreeMap<String, i64>,
    as_of_date_ist: NaiveDate,
    min_loss_paise: i64,
) -> Result<Vec<TlhOpportunity>, TaxMathError> {
    let mut opps = Vec::new();
    for lot in open_lots {
        if lot.remaining_qty <= 0 {
            continue;
        }
        let Some(&ltp_1e4) = ltp_1e4_by_isin.get(&lot.isin) else {
            continue;
        };
        let mv = value_paise_from_price_1e4(lot.remaining_qty, ltp_1e4)?;
        let loss = lot.remaining_cost_paise.saturating_sub(mv);
        if loss < min_loss_paise || loss <= 0 {
            continue;
        }
        let gain_class = classify_equity_holding(lot.buy_date_ist, as_of_date_ist);
        let rate_bps = match gain_class {
            GainClass::Stcg111a => 2_080_i64, // 20% + 4% cess = 20.80%
            GainClass::Ltcg112a => 1_300_i64, // 12.5% + 4% cess = 13.00%
        };
        let est_savings = apply_bps_paise(loss, rate_bps)?;
        opps.push(TlhOpportunity {
            isin: lot.isin.clone(),
            qty: lot.remaining_qty,
            gain_class,
            cost_basis_paise: lot.remaining_cost_paise,
            market_value_paise: mv,
            unrealized_loss_paise: loss,
            estimated_tax_savings_paise: est_savings,
        });
    }
    opps.sort_by(|a, b| {
        b.unrealized_loss_paise
            .cmp(&a.unrealized_loss_paise)
            .then_with(|| a.isin.cmp(&b.isin))
    });
    Ok(opps)
}

/// Exact integer Indian income-tax slab breakdown (`NEW_115BAC` or `OLD` regime, zero floats).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlabTaxBreakdown {
    /// Base slab tax before surcharge and cess (paise).
    pub base_tax_paise: i64,
    /// Surcharge applied (paise; capped at `25%` New Regime / `37%` Old Regime).
    pub surcharge_paise: i64,
    /// `4%` Health & Education Cess on `(base_tax + surcharge)` (paise).
    pub cess_paise: i64,
    /// Total slab tax liability (paise).
    pub total_slab_tax_paise: i64,
}

/// Computes exact integer Indian income-tax slab liability (`fy_start_year >= 2025` uses Union
/// Budget 2025 Sec 115BAC slabs: `0-4L 0%`, `4-8L 5%`, `8-12L 10%`, `12-16L 15%`, `16-20L 20%`,
/// `20-24L 25%`, `>24L 30%`; `fy_start_year <= 2024` uses FY2024-25 Sec 115BAC slabs).
///
/// # Errors
/// Returns [`TaxMathError::Overflow`] on integer overflow.
pub fn estimate_indian_slab_tax_paise(
    taxable_slab_income_paise: i64,
    regime: TaxRegime,
    fy_start_year: i32,
    surcharge_slab_bps: u16,
) -> Result<SlabTaxBreakdown, TaxMathError> {
    if taxable_slab_income_paise <= 0 {
        return Ok(SlabTaxBreakdown {
            base_tax_paise: 0,
            surcharge_paise: 0,
            cess_paise: 0,
            total_slab_tax_paise: 0,
        });
    }

    // Slabs encoded as (upper_bound_paise_inclusive_or_i64_max, rate_bps).
    const NEW_2025_SLABS: [(i64, i64); 7] = [
        (40_000_000, 0),
        (80_000_000, 500),
        (120_000_000, 1_000),
        (160_000_000, 1_500),
        (200_000_000, 2_000),
        (240_000_000, 2_500),
        (i64::MAX, 3_000),
    ];
    const NEW_2024_SLABS: [(i64, i64); 6] = [
        (30_000_000, 0),
        (70_000_000, 500),
        (100_000_000, 1_000),
        (120_000_000, 1_500),
        (150_000_000, 2_000),
        (i64::MAX, 3_000),
    ];
    const OLD_SLABS: [(i64, i64); 4] = [
        (25_000_000, 0),
        (50_000_000, 500),
        (100_000_000, 2_000),
        (i64::MAX, 3_000),
    ];

    let slabs: &[(i64, i64)] = match regime {
        TaxRegime::New115bac if fy_start_year >= 2025 => &NEW_2025_SLABS,
        TaxRegime::New115bac => &NEW_2024_SLABS,
        TaxRegime::Old => &OLD_SLABS,
    };

    let mut base_tax = 0_i64;
    let mut prev_cap = 0_i64;
    for &(cap, rate_bps) in slabs {
        if taxable_slab_income_paise <= prev_cap {
            break;
        }
        let slice = taxable_slab_income_paise.min(cap) - prev_cap;
        if rate_bps > 0 {
            let tax_slice = apply_bps_paise(slice, rate_bps)?;
            base_tax = base_tax
                .checked_add(tax_slice)
                .ok_or(TaxMathError::Overflow)?;
        }
        prev_cap = cap;
    }

    let cap_bps: u16 = match regime {
        TaxRegime::New115bac => 2_500,
        TaxRegime::Old => 3_700,
    };
    let eff_surcharge_bps = surcharge_slab_bps.min(cap_bps);
    let surcharge_paise = apply_bps_paise(base_tax, i64::from(eff_surcharge_bps))?;
    let subtotal = base_tax
        .checked_add(surcharge_paise)
        .ok_or(TaxMathError::Overflow)?;
    let cess_paise = apply_bps_paise(subtotal, 400)?;
    let total_slab_tax_paise = subtotal
        .checked_add(cess_paise)
        .ok_or(TaxMathError::Overflow)?;

    Ok(SlabTaxBreakdown {
        base_tax_paise: base_tax,
        surcharge_paise,
        cess_paise,
        total_slab_tax_paise,
    })
}
