//! Indian Income Tax statutory intra-year / inter-head loss set-off and carry-forward matrix
//! (`STCL 8y`, `LTCL 8y`, `Speculative 4y`, `Non-Speculative 8y`, `Sec 139(1)` timely-filing guard)
//! (`tf-p4-f7-t2`, `ARCH-09` 100% float-free).

use serde::{Deserialize, Serialize};

/// Carry-forward bucket head under Sections 70–74 of the Income Tax Act.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LossHead {
    /// Short-term capital loss (`8` AYs; offsets STCG and LTCG).
    Stcl,
    /// Long-term capital loss (`8` AYs; offsets LTCG **only**).
    Ltcl,
    /// Speculative intraday business loss (`4` AYs; offsets speculative business income **only**).
    Speculative,
    /// Non-speculative F&O/MCX business loss (`8` AYs; current-year offsets non-speculative/speculative/CG
    /// excluding salary; brought-forward offsets business income only).
    NonSpeculative,
}

impl LossHead {
    /// Maximum statutory carry-forward horizon in assessment years.
    #[must_use]
    pub const fn max_carry_forward_years(self) -> u8 {
        match self {
            Self::Speculative => 4,
            Self::Stcl | Self::Ltcl | Self::NonSpeculative => 8,
        }
    }
}

/// One brought-forward loss tranche from a prior FY.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LossCarryForwardBucket {
    /// Originating financial year start year (e.g. `2022` for `FY2022-23`).
    pub origin_fy_start_year: i32,
    /// Loss head.
    pub head: LossHead,
    /// Remaining positive loss magnitude in paise (`> 0`).
    pub remaining_loss_paise: i64,
    /// True iff original ITR was filed on or before the `Sec 139(1)` due date.
    pub filed_within_sec_139_1: bool,
}

/// Current-year income/loss inputs (signed paise; negative values represent current-year losses).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurrentYearHeadIncomes {
    /// Financial year start year (e.g. `2024` for `FY2024-25`).
    pub fy_start_year: i32,
    /// Current-year STCG (signed paise).
    pub stcg_paise: i64,
    /// Current-year LTCG (signed paise).
    pub ltcg_paise: i64,
    /// Current-year speculative intraday income/loss (signed paise).
    pub speculative_paise: i64,
    /// Current-year non-speculative F&O/MCX income/loss (signed paise).
    pub non_speculative_paise: i64,
    /// True iff current-year ITR will be filed on or before the `Sec 139(1)` due date.
    pub current_fy_filed_within_sec_139_1: bool,
}

/// Resulting net taxable heads after statutory set-off plus updated carry-forward ledger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetOffResult {
    /// Taxable STCG remaining (`>= 0`, paise).
    pub taxable_stcg_paise: i64,
    /// Taxable LTCG remaining (`>= 0`, paise).
    pub taxable_ltcg_paise: i64,
    /// Taxable speculative business income remaining (`>= 0`, paise).
    pub taxable_speculative_paise: i64,
    /// Taxable non-speculative business income remaining (`>= 0`, paise).
    pub taxable_non_speculative_paise: i64,
    /// Losses lapsed due to exceeding 4-year / 8-year horizon or belated `Sec 139(1)` filing.
    pub lapsed_loss_paise: i64,
    /// Surviving carry-forward buckets into the next FY.
    pub carry_forward_out: Vec<LossCarryForwardBucket>,
}

/// Applies statutory Sections 70/71/72/73/74/80 intra-year and brought-forward loss set-off rules.
#[must_use]
pub fn compute_loss_setoff(
    curr: CurrentYearHeadIncomes,
    brought_forward: &[LossCarryForwardBucket],
) -> SetOffResult {
    let mut stcg = curr.stcg_paise;
    let mut ltcg = curr.ltcg_paise;
    let mut spec = curr.speculative_paise;
    let mut non_spec = curr.non_speculative_paise;

    // 1. Current-year intra-head & permitted inter-head set-off (Sec 70 & Sec 71):
    //    - STCL offsets LTCG; LTCL CANNOT offset STCG.
    if stcg < 0 && ltcg > 0 {
        let offset = (-stcg).min(ltcg);
        stcg += offset;
        ltcg -= offset;
    }
    //    - Non-speculative business loss (Sec 71) offsets speculative profit, then STCG, then LTCG.
    if non_spec < 0 {
        if spec > 0 {
            let offset = (-non_spec).min(spec);
            non_spec += offset;
            spec -= offset;
        }
        if non_spec < 0 && stcg > 0 {
            let offset = (-non_spec).min(stcg);
            non_spec += offset;
            stcg -= offset;
        }
        if non_spec < 0 && ltcg > 0 {
            let offset = (-non_spec).min(ltcg);
            non_spec += offset;
            ltcg -= offset;
        }
    }
    // Speculative loss CANNOT offset non-speculative/STCG/LTCG!

    // 2. Brought-forward losses (FIFO by origin_fy_start_year), enforcing 4y/8y expiry & Sec 139(1).
    let mut sorted_bf: Vec<LossCarryForwardBucket> = brought_forward.to_vec();
    sorted_bf.sort_by_key(|b| b.origin_fy_start_year);

    let mut lapsed = 0_i64;
    let mut surviving = Vec::new();

    for mut b in sorted_bf {
        if b.remaining_loss_paise <= 0 {
            continue;
        }
        let age = curr.fy_start_year.saturating_sub(b.origin_fy_start_year);
        let expired = age <= 0 || age > i32::from(b.head.max_carry_forward_years());
        if !b.filed_within_sec_139_1 || expired {
            lapsed = lapsed.saturating_add(b.remaining_loss_paise);
            continue;
        }

        match b.head {
            LossHead::Stcl => {
                if stcg > 0 {
                    let use_amt = b.remaining_loss_paise.min(stcg);
                    stcg -= use_amt;
                    b.remaining_loss_paise -= use_amt;
                }
                if b.remaining_loss_paise > 0 && ltcg > 0 {
                    let use_amt = b.remaining_loss_paise.min(ltcg);
                    ltcg -= use_amt;
                    b.remaining_loss_paise -= use_amt;
                }
            }
            LossHead::Ltcl => {
                if ltcg > 0 {
                    let use_amt = b.remaining_loss_paise.min(ltcg);
                    ltcg -= use_amt;
                    b.remaining_loss_paise -= use_amt;
                }
            }
            LossHead::Speculative => {
                if spec > 0 {
                    let use_amt = b.remaining_loss_paise.min(spec);
                    spec -= use_amt;
                    b.remaining_loss_paise -= use_amt;
                }
            }
            LossHead::NonSpeculative => {
                // Sec 72: brought-forward non-speculative loss offsets business income (speculative or non-speculative).
                if non_spec > 0 {
                    let use_amt = b.remaining_loss_paise.min(non_spec);
                    non_spec -= use_amt;
                    b.remaining_loss_paise -= use_amt;
                }
                if b.remaining_loss_paise > 0 && spec > 0 {
                    let use_amt = b.remaining_loss_paise.min(spec);
                    spec -= use_amt;
                    b.remaining_loss_paise -= use_amt;
                }
            }
        }

        if b.remaining_loss_paise > 0 {
            if age < i32::from(b.head.max_carry_forward_years()) {
                surviving.push(b);
            } else {
                lapsed = lapsed.saturating_add(b.remaining_loss_paise);
            }
        }
    }

    // 3. Append unabsorbed current-year losses ONLY if filed within Sec 139(1) due date (Sec 80).
    let curr_losses = [
        (LossHead::Stcl, (-stcg).max(0)),
        (LossHead::Ltcl, (-ltcg).max(0)),
        (LossHead::Speculative, (-spec).max(0)),
        (LossHead::NonSpeculative, (-non_spec).max(0)),
    ];
    for (head, loss_paise) in curr_losses {
        if loss_paise > 0 {
            if curr.current_fy_filed_within_sec_139_1 {
                surviving.push(LossCarryForwardBucket {
                    origin_fy_start_year: curr.fy_start_year,
                    head,
                    remaining_loss_paise: loss_paise,
                    filed_within_sec_139_1: true,
                });
            } else {
                lapsed = lapsed.saturating_add(loss_paise);
            }
        }
    }

    SetOffResult {
        taxable_stcg_paise: stcg.max(0),
        taxable_ltcg_paise: ltcg.max(0),
        taxable_speculative_paise: spec.max(0),
        taxable_non_speculative_paise: non_spec.max(0),
        lapsed_loss_paise: lapsed,
        carry_forward_out: surviving,
    }
}
