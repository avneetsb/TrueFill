//! Incremental pre-trade margin delta & hedge-close guard (`tf-p2-f2-t4`).
//!
//! Blocks closing a protective long option hedge before closing its dependent short legs if
//! releasing the hedge would push post-trade SPAN margin above available account margin
//! (`HedgeCloseViolatesMargin`).

use std::collections::BTreeMap;
use tf_core::{InstrumentKey, Paise};

use crate::span::calculator::{SpanMarginBreakdown, SpanPositionLeg, compute_portfolio_span};
use crate::span::parser::SpanRiskArray;

/// Rejection when closing a protective hedge would spike portfolio margin beyond free funds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncrementalMarginError {
    /// Closing the protective long leg would spike SPAN above `available_margin`.
    HedgeCloseViolatesMargin {
        /// Margin before closing the leg.
        before_margin: Paise,
        /// Margin after closing the leg.
        after_margin: Paise,
        /// Account available margin ceiling.
        available_margin: Paise,
    },
    /// Upfront long option buy premium exceeds available liquid cash (`InsufficientCashForOptionBuy`).
    InsufficientCashForOptionBuy {
        /// Required cash premium.
        required_cash: Paise,
        /// Available liquid cash.
        available_cash: Paise,
    },
}

/// Evaluate incremental post-trade margin impact of applying `candidate_delta` to `current_legs`.
pub fn evaluate_incremental_margin(
    current_legs: &[SpanPositionLeg],
    candidate_delta: &SpanPositionLeg,
    arrays: &BTreeMap<InstrumentKey, SpanRiskArray>,
    available_total_margin: Paise,
    available_liquid_cash: Paise,
) -> Result<SpanMarginBreakdown, IncrementalMarginError> {
    let before = compute_portfolio_span(current_legs, arrays);

    // Build post-trade portfolio by merging `candidate_delta` onto matching leg or appending.
    let mut after_legs = current_legs.to_vec();
    if let Some(existing) = after_legs
        .iter_mut()
        .find(|l| l.instrument_key == candidate_delta.instrument_key)
    {
        existing.signed_qty = existing
            .signed_qty
            .saturating_add(candidate_delta.signed_qty);
        existing.mark_price_1e4 = candidate_delta.mark_price_1e4;
    } else {
        after_legs.push(candidate_delta.clone());
    }
    after_legs.retain(|l| l.signed_qty != 0);

    let after = compute_portfolio_span(&after_legs, arrays);

    // Upfront liquid cash requirement for new long option buys.
    let added_option_buy_cash = after
        .long_option_buy_premium_cash
        .0
        .saturating_sub(before.long_option_buy_premium_cash.0);
    if added_option_buy_cash > 0 && added_option_buy_cash > available_liquid_cash.0 {
        return Err(IncrementalMarginError::InsufficientCashForOptionBuy {
            required_cash: Paise(added_option_buy_cash),
            available_cash: available_liquid_cash,
        });
    }

    // Hedge-close margin spike guard: closing a long option while short options remain open.
    if after.total_margin.0 > before.total_margin.0
        && after.total_margin.0 > available_total_margin.0
    {
        return Err(IncrementalMarginError::HedgeCloseViolatesMargin {
            before_margin: before.total_margin,
            after_margin: after.total_margin,
            available_margin: available_total_margin,
        });
    }

    Ok(after)
}
