//! Pre/post Union Budget `2024-07-23` STCG/LTCG rate splitting and Section 112A grandfathering
//! (`buy_date < 2018-02-01`), strictly excluding STT (`tf-p4-f6-t3`, `ARCH-09` 100% float-free).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::fifo::{GainClass, MatchedDisposal};
use crate::math::{TaxMathError, apply_bps_paise, value_paise_from_price_1e4};

/// Union Budget 2024 effective date (`2024-07-23`): STCG `15% -> 20%`, LTCG `10% -> 12.5%`,
/// Sec 112A exemption `₹1,00,000 -> ₹1,25,000`.
pub const BUDGET_2024_CUTOFF_YMD: (i32, u32, u32) = (2024, 7, 23);

/// Statutory Section 112A grandfathering cutoff (`buy_date < 2018-02-01`, i.e., `<= 2018-01-31`).
pub const SEC_112A_GRANDFATHER_CUTOFF_YMD: (i32, u32, u32) = (2018, 2, 1);

/// Pre-Budget 2024 (`<= 2024-07-22`) STCG 111A rate (`15.00% = 1_500 bps`).
pub const PRE_BUDGET_STCG_BPS: u16 = 1_500;
/// Post-Budget 2024 (`>= 2024-07-23`) STCG 111A rate (`20.00% = 2_000 bps`).
pub const POST_BUDGET_STCG_BPS: u16 = 2_000;
/// Pre-Budget 2024 (`<= 2024-07-22`) LTCG 112A rate (`10.00% = 1_000 bps`).
pub const PRE_BUDGET_LTCG_BPS: u16 = 1_000;
/// Post-Budget 2024 (`>= 2024-07-23`) LTCG 112A rate (`12.50% = 1_250 bps`).
pub const POST_BUDGET_LTCG_BPS: u16 = 1_250;

/// Legacy FY <= FY2023-24 Sec 112A annual exemption (`₹1,00,000 = 10_000_000` paise).
pub const PRE_BUDGET_LTCG_EXEMPTION_PAISE: i64 = 10_000_000;
/// FY2024-25 onwards single aggregate Sec 112A annual exemption (`₹1,25,000 = 12_500_000` paise).
pub const POST_BUDGET_LTCG_EXEMPTION_PAISE: i64 = 12_500_000;

/// Statutory maximum surcharge cap on listed equity capital gains (`15.00% = 1_500 bps`).
pub const CG_SURCHARGE_CAP_BPS: u16 = 1_500;
/// Health & Education Cess (`4.00% = 400 bps`).
pub const HEALTH_ED_CESS_BPS: u16 = 400;

/// Statutory charge kind checked by [`deductible_for_capital_gains`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TransferChargeKind {
    /// Brokerage fee (deductible under Sec 48).
    Brokerage,
    /// Exchange transaction charge (deductible).
    ExchangeTxn,
    /// SEBI turnover fee (deductible).
    SebiFee,
    /// Stamp duty (deductible).
    StampDuty,
    /// IPFT levy (deductible).
    Ipft,
    /// Depository Participant (DP) charge (deductible).
    DpCharges,
    /// GST on brokerage/exchange fees (deductible).
    Gst,
    /// Securities Transaction Tax — **STRICTLY NON-DEDUCTIBLE** under Sec 48 7th Proviso.
    Stt,
    /// Commodities Transaction Tax — non-deductible for CG.
    Ctt,
}

/// Returns `true` iff a charge is statutorily deductible for Schedule Capital Gains under Sec 48.
///
/// STT and CTT are strictly excluded (`false`).
#[must_use]
pub const fn deductible_for_capital_gains(kind: TransferChargeKind) -> bool {
    !matches!(kind, TransferChargeKind::Stt | TransferChargeKind::Ctt)
}

/// Fiscal-year rule window controlling the annual Section 112A exemption ceiling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaxRuleWindow {
    /// Pre-FY2024-25 (`₹1,00,000` annual LTCG exemption).
    PreBudget2024,
    /// FY2024-25 onwards (`₹1,25,000` single aggregate FY LTCG exemption).
    Budget2024,
}

/// Rate snapshot resolved for a disposal transfer date (matches `tax_rules_as_of`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferDateTaxRates {
    /// STCG Sec 111A rate in bps (`1500` or `2000`).
    pub stcg_111a_rate_bps: u16,
    /// LTCG Sec 112A rate in bps (`1000` or `1250`).
    pub ltcg_112a_rate_bps: u16,
    /// Surcharge cap in bps (`1500`).
    pub surcharge_cap_bps: u16,
    /// Health & education cess in bps (`400`).
    pub cess_bps: u16,
}

/// Computes Section 112A grandfathered cost of acquisition per share (`1e-4` INR):
/// `sec_112a_unit_cost = max(actual_cost, min(fmv_2018_01_31, sale_price))`
/// whenever `buy_date_ist < 2018-02-01` and `fmv_2018_01_31_1e4` is present.
///
/// Returns `(effective_unit_cost_1e4, grandfathered_applied)`.
#[must_use]
pub fn sec_112a_unit_cost_1e4(
    buy_date_ist: NaiveDate,
    actual_unit_cost_1e4: i64,
    sale_unit_price_1e4: i64,
    fmv_2018_01_31_1e4: Option<i64>,
) -> (i64, bool) {
    let cutoff = NaiveDate::from_ymd_opt(
        SEC_112A_GRANDFATHER_CUTOFF_YMD.0,
        SEC_112A_GRANDFATHER_CUTOFF_YMD.1,
        SEC_112A_GRANDFATHER_CUTOFF_YMD.2,
    )
    .unwrap_or_default();
    if buy_date_ist >= cutoff {
        return (actual_unit_cost_1e4, false);
    }
    let Some(fmv) = fmv_2018_01_31_1e4 else {
        return (actual_unit_cost_1e4, false);
    };
    let step_a = fmv.min(sale_unit_price_1e4);
    let step_b = actual_unit_cost_1e4.max(step_a);
    (step_b, step_b > actual_unit_cost_1e4)
}

/// Computes date-versioned STCG/LTCG rates as of `transfer_date_ist` (`RulesProvider::tax_rules_as_of`).
#[must_use]
pub fn tax_rules_as_of_date(transfer_date_ist: NaiveDate) -> TransferDateTaxRates {
    let cutoff = NaiveDate::from_ymd_opt(
        BUDGET_2024_CUTOFF_YMD.0,
        BUDGET_2024_CUTOFF_YMD.1,
        BUDGET_2024_CUTOFF_YMD.2,
    )
    .unwrap_or_default();
    if transfer_date_ist < cutoff {
        TransferDateTaxRates {
            stcg_111a_rate_bps: PRE_BUDGET_STCG_BPS,
            ltcg_112a_rate_bps: PRE_BUDGET_LTCG_BPS,
            surcharge_cap_bps: CG_SURCHARGE_CAP_BPS,
            cess_bps: HEALTH_ED_CESS_BPS,
        }
    } else {
        TransferDateTaxRates {
            stcg_111a_rate_bps: POST_BUDGET_STCG_BPS,
            ltcg_112a_rate_bps: POST_BUDGET_LTCG_BPS,
            surcharge_cap_bps: CG_SURCHARGE_CAP_BPS,
            cess_bps: HEALTH_ED_CESS_BPS,
        }
    }
}

/// Evaluated capital-gains disposal record ready for Schedule CG / Schedule 112A.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PricedDisposal {
    /// Original matched disposal.
    pub disposal: MatchedDisposal,
    /// Effective cost basis in paise (incorporating Sec 112A grandfathering when applicable).
    pub effective_cost_basis_paise: i64,
    /// True iff Jan 31, 2018 grandfathering increased cost basis above actual cost.
    pub grandfathered_applied: bool,
    /// Exact net capital gain/loss in paise (`sale - effective_cost - transfer_exp_excl_stt`).
    pub net_gain_paise: i64,
    /// Statutory rate in bps (`1500`/`2000` for STCG, `1000`/`1250` for LTCG).
    pub applied_rate_bps: u16,
}

/// FY Schedule CG summary split cleanly across pre/post `2024-07-23` Budget windows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FyCapitalGainsSummary {
    /// Evaluated individual disposals.
    pub priced_disposals: Vec<PricedDisposal>,
    /// Net STCG on transfers `<= 2024-07-22` (`15%`).
    pub stcg_pre_budget_paise: i64,
    /// Net STCG on transfers `>= 2024-07-23` (`20%`).
    pub stcg_post_budget_paise: i64,
    /// Net LTCG on transfers `<= 2024-07-22` (`10%`).
    pub ltcg_pre_budget_paise: i64,
    /// Net LTCG on transfers `>= 2024-07-23` (`12.5%`).
    pub ltcg_post_budget_paise: i64,
    /// Annual Sec 112A exemption applied (higher-rate-first: post-Budget 12.5% first, then pre-Budget 10%).
    pub ltcg_exemption_applied_paise: i64,
    /// Portion of exemption applied to post-Budget 12.5% bucket.
    pub ltcg_exemption_post_budget_paise: i64,
    /// Portion of exemption applied to pre-Budget 10% bucket.
    pub ltcg_exemption_pre_budget_paise: i64,
    /// STCG tax before surcharge & cess (paise).
    pub stcg_tax_before_surcharge_paise: i64,
    /// LTCG tax before surcharge & cess (paise, after higher-rate-first exemption).
    pub ltcg_tax_before_surcharge_paise: i64,
    /// Surcharge applied (capped strictly at `15%` for equity CG).
    pub surcharge_paise: i64,
    /// `4%` Health & Education Cess on `(tax + surcharge)`.
    pub cess_paise: i64,
    /// Total Schedule CG tax liability (paise).
    pub total_cg_tax_paise: i64,
    /// Variance note when both pre-Budget and post-Budget positive LTCG exist in FY2024-25
    /// comparing higher-rate-first vs chronological exemption allocation (in paise).
    pub chronological_ca_variance_note: Option<String>,
    /// Chronological alternative LTCG tax minus higher-rate-first LTCG tax (paise, `>= 0`).
    pub chronological_variance_paise: i64,
}

/// Configuration for capital-gains tax calculation (surcharge slab + optional Market Rules FMV table).
#[derive(Clone, Debug, Default)]
pub struct CapitalGainsCalculator {
    /// Taxpayer base surcharge slab in bps (e.g. `0`, `1000`, `1500`, `2500` — equity CG caps at `1500`).
    pub taxpayer_surcharge_slab_bps: u16,
}

impl CapitalGainsCalculator {
    /// Creates a calculator with an explicit taxpayer surcharge slab (automatically capped at 15% on CG).
    #[must_use]
    pub const fn with_surcharge_bps(taxpayer_surcharge_slab_bps: u16) -> Self {
        Self {
            taxpayer_surcharge_slab_bps,
        }
    }

    /// Evaluates one [`MatchedDisposal`] applying exact `2024-07-23` rates and Sec 112A grandfathering.
    ///
    /// # Errors
    /// Propagates exact integer overflow errors.
    pub fn price_disposal(&self, d: &MatchedDisposal) -> Result<PricedDisposal, TaxMathError> {
        let rates = tax_rules_as_of_date(d.sell_date_ist);
        let applied_rate_bps = match d.gain_class {
            GainClass::Stcg111a => rates.stcg_111a_rate_bps,
            GainClass::Ltcg112a => rates.ltcg_112a_rate_bps,
        };

        let (effective_cost_basis_paise, grandfathered_applied) =
            if d.gain_class == GainClass::Ltcg112a && d.fmv_2018_01_31_1e4.is_some() {
                // Compute actual unit cost and sale unit price in 1e-4 INR for exact Sec 112A check.
                let actual_unit_1e4 = crate::math::unit_price_1e4_from_cost_paise(
                    d.actual_cost_basis_paise,
                    d.matched_qty,
                )?;
                let sale_unit_1e4 =
                    crate::math::unit_price_1e4_from_cost_paise(d.sale_value_paise, d.matched_qty)?;
                let (eff_unit_1e4, applied) = sec_112a_unit_cost_1e4(
                    d.buy_date_ist,
                    actual_unit_1e4,
                    sale_unit_1e4,
                    d.fmv_2018_01_31_1e4,
                );
                if applied {
                    let eff_total = value_paise_from_price_1e4(d.matched_qty, eff_unit_1e4)?;
                    (eff_total.max(d.actual_cost_basis_paise), true)
                } else {
                    (d.actual_cost_basis_paise, false)
                }
            } else {
                (d.actual_cost_basis_paise, false)
            };

        // STT is strictly excluded; only transfer_exp_excl_stt_paise reduces net capital gain!
        let net_gain_paise = d
            .sale_value_paise
            .checked_sub(effective_cost_basis_paise)
            .and_then(|v| v.checked_sub(d.transfer_exp_excl_stt_paise))
            .ok_or(TaxMathError::Overflow)?;

        Ok(PricedDisposal {
            disposal: d.clone(),
            effective_cost_basis_paise,
            grandfathered_applied,
            net_gain_paise,
            applied_rate_bps,
        })
    }
}

/// Computes full FY Schedule CG tax liability across pre/post `2024-07-23` windows, applying
/// the single aggregate Sec 112A exemption (`₹1,25,000` in FY2024-25+) higher-rate-first
/// with an explicit CA variance note when both pre- and post-Budget LTCG buckets are positive.
///
/// # Errors
/// Propagates exact integer overflow errors.
pub fn compute_fy_capital_gains(
    disposals: &[MatchedDisposal],
    calc: &CapitalGainsCalculator,
    window: TaxRuleWindow,
) -> Result<FyCapitalGainsSummary, TaxMathError> {
    let mut priced = Vec::with_capacity(disposals.len());
    let mut stcg_pre = 0_i64;
    let mut stcg_post = 0_i64;
    let mut ltcg_pre = 0_i64;
    let mut ltcg_post = 0_i64;

    for d in disposals {
        let p = calc.price_disposal(d)?;
        match (d.gain_class, p.applied_rate_bps) {
            (GainClass::Stcg111a, PRE_BUDGET_STCG_BPS) => {
                stcg_pre = stcg_pre
                    .checked_add(p.net_gain_paise)
                    .ok_or(TaxMathError::Overflow)?;
            }
            (GainClass::Stcg111a, _) => {
                stcg_post = stcg_post
                    .checked_add(p.net_gain_paise)
                    .ok_or(TaxMathError::Overflow)?;
            }
            (GainClass::Ltcg112a, PRE_BUDGET_LTCG_BPS) => {
                ltcg_pre = ltcg_pre
                    .checked_add(p.net_gain_paise)
                    .ok_or(TaxMathError::Overflow)?;
            }
            (GainClass::Ltcg112a, _) => {
                ltcg_post = ltcg_post
                    .checked_add(p.net_gain_paise)
                    .ok_or(TaxMathError::Overflow)?;
            }
        }
        priced.push(p);
    }

    // Intra-head STCG netting across Budget windows (losses offset higher-rate gains first).
    let (taxable_stcg_pre, taxable_stcg_post) = net_two_buckets(stcg_pre, stcg_post);
    let stcg_tax = apply_bps_paise(taxable_stcg_pre, i64::from(PRE_BUDGET_STCG_BPS))?
        .checked_add(apply_bps_paise(
            taxable_stcg_post,
            i64::from(POST_BUDGET_STCG_BPS),
        )?)
        .ok_or(TaxMathError::Overflow)?;

    // Intra-head LTCG netting across Budget windows (losses offset higher-rate 12.5% gains first).
    let (net_ltcg_pre, net_ltcg_post) = net_two_buckets(ltcg_pre, ltcg_post);
    let max_exemption = match window {
        TaxRuleWindow::PreBudget2024 => PRE_BUDGET_LTCG_EXEMPTION_PAISE,
        TaxRuleWindow::Budget2024 => POST_BUDGET_LTCG_EXEMPTION_PAISE,
    };

    // Higher-rate-first exemption allocation: apply against 12.5% post-Budget first, remainder against 10%.
    let ex_post = net_ltcg_post.min(max_exemption);
    let ex_rem = max_exemption - ex_post;
    let ex_pre = net_ltcg_pre.min(ex_rem);
    let ex_total = ex_post + ex_pre;

    let ltcg_tax_higher_first =
        apply_bps_paise(net_ltcg_post - ex_post, i64::from(POST_BUDGET_LTCG_BPS))?
            .checked_add(apply_bps_paise(
                net_ltcg_pre - ex_pre,
                i64::from(PRE_BUDGET_LTCG_BPS),
            )?)
            .ok_or(TaxMathError::Overflow)?;

    // Chronological comparison note when both pre-Budget (10%) and post-Budget (12.5%) positive LTCG exist.
    let (chronological_ca_variance_note, chronological_variance_paise) = if net_ltcg_pre > 0
        && net_ltcg_post > 0
    {
        let chrono_ex_pre = net_ltcg_pre.min(max_exemption);
        let chrono_ex_post = net_ltcg_post.min(max_exemption - chrono_ex_pre);
        let ltcg_tax_chrono = apply_bps_paise(
            net_ltcg_post - chrono_ex_post,
            i64::from(POST_BUDGET_LTCG_BPS),
        )?
        .checked_add(apply_bps_paise(
            net_ltcg_pre - chrono_ex_pre,
            i64::from(PRE_BUDGET_LTCG_BPS),
        )?)
        .ok_or(TaxMathError::Overflow)?;
        let variance = (ltcg_tax_chrono - ltcg_tax_higher_first).max(0);
        let note = format!(
            "CA Review Note: Sec 112A ₹{} exemption applied higher-rate-first (12.5% post-2024-07-23 before 10% pre-2024-07-23). Chronological allocation would add ₹{} tax.",
            crate::math::format_paise_inr(max_exemption),
            crate::math::format_paise_inr(variance),
        );
        (Some(note), variance)
    } else {
        (None, 0)
    };

    let base_tax = stcg_tax
        .checked_add(ltcg_tax_higher_first)
        .ok_or(TaxMathError::Overflow)?;
    // Statutory 15% surcharge cap on Sec 111A & Sec 112A capital gains.
    let effective_surcharge_bps = calc.taxpayer_surcharge_slab_bps.min(CG_SURCHARGE_CAP_BPS);
    let surcharge_paise = apply_bps_paise(base_tax, i64::from(effective_surcharge_bps))?;
    let tax_plus_surcharge = base_tax
        .checked_add(surcharge_paise)
        .ok_or(TaxMathError::Overflow)?;
    let cess_paise = apply_bps_paise(tax_plus_surcharge, i64::from(HEALTH_ED_CESS_BPS))?;
    let total_cg_tax_paise = tax_plus_surcharge
        .checked_add(cess_paise)
        .ok_or(TaxMathError::Overflow)?;

    Ok(FyCapitalGainsSummary {
        priced_disposals: priced,
        stcg_pre_budget_paise: stcg_pre,
        stcg_post_budget_paise: stcg_post,
        ltcg_pre_budget_paise: ltcg_pre,
        ltcg_post_budget_paise: ltcg_post,
        ltcg_exemption_applied_paise: ex_total,
        ltcg_exemption_post_budget_paise: ex_post,
        ltcg_exemption_pre_budget_paise: ex_pre,
        stcg_tax_before_surcharge_paise: stcg_tax,
        ltcg_tax_before_surcharge_paise: ltcg_tax_higher_first,
        surcharge_paise,
        cess_paise,
        total_cg_tax_paise,
        chronological_ca_variance_note,
        chronological_variance_paise,
    })
}

/// Nets two rate buckets within the same gain head (losses offset positive gains in the other bucket).
const fn net_two_buckets(pre: i64, post: i64) -> (i64, i64) {
    if pre >= 0 && post >= 0 {
        (pre, post)
    } else if pre < 0 && post > 0 {
        let rem = post + pre;
        if rem > 0 { (0, rem) } else { (0, 0) }
    } else if post < 0 && pre > 0 {
        let rem = pre + post;
        if rem > 0 { (rem, 0) } else { (0, 0) }
    } else {
        (0, 0)
    }
}
