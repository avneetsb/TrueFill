//! Pure-integer (`i128`) corporate action adjustment engine for Indian equities & F&O
//! (`SPLIT`, `BONUS`, `EXTRA_DIV`, `ORDINARY_DIV`, `RENAME`, `MERGER`, `DEMERGER`).
//!
//! Zero floating-point monetary arithmetic: all price, strike, lot, and extraordinary-dividend
//! checks use exact `i128` cross-multiplication and half-up rounding (`FR-C10-05`, `ARCH-09`).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::lookup::BiTemporalRange;
use crate::{RulesError, RulesExchange};

/// Default SEBI post-June-2022 extraordinary dividend threshold (`2.0% = 200 bps`).
pub const EXTRA_DIV_THRESHOLD_POST_2022_BPS: i64 = 200;
/// Historical pre-June-2022 extraordinary dividend threshold (`5.0% = 500 bps`).
pub const EXTRA_DIV_THRESHOLD_PRE_2022_BPS: i64 = 500;

/// Corporate action classification matching `m0007` `corporate_actions.action_type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CorporateActionType {
    /// Face-value split (`ratio_num : ratio_den`, e.g. `10:2 => F_adj = 5`).
    Split,
    /// Bonus share issue (`bonus_num : held_den`, e.g. `1:1 => F_adj = (1+1)/1 = 2`).
    Bonus,
    /// Extraordinary dividend (`dividend / decl_close >= threshold`) triggering F&O strike drop.
    ExtraDiv,
    /// Ordinary dividend (no F&O strike adjustment).
    OrdinaryDiv,
    /// Ticker symbol rename preserving `entity_id` (e.g. `ZOMATO -> ETERNAL`).
    Rename,
    /// Corporate merger into `target_isin`.
    Merger,
    /// Tax-neutral demerger (`Sec 47(vid)`) splitting cost basis by `demerged_cost_bps`.
    Demerger,
}

/// Persisted corporate action row (`corporate_actions`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorporateActionRecord {
    /// Immutable issuer entity UUID.
    pub entity_id: Uuid,
    /// Exchange (`NSE` or `BSE`).
    pub exchange: RulesExchange,
    /// Pre-action ticker symbol.
    pub symbol_old: String,
    /// Post-action ticker symbol.
    pub symbol_new: String,
    /// Parent ISIN.
    pub isin: String,
    /// Resulting target ISIN for `MERGER` / `DEMERGER`.
    pub target_isin: Option<String>,
    /// Ex-date (`YYYYMMDD`).
    pub ex_date_yyyymmdd: u32,
    /// Corporate action classification.
    pub action_type: CorporateActionType,
    /// Ratio numerator (`> 0`). For `SPLIT`: old face value; for `BONUS`: bonus shares issued.
    pub ratio_num: i64,
    /// Ratio denominator (`> 0`). For `SPLIT`: new face value; for `BONUS`: held shares base.
    pub ratio_den: i64,
    /// Dividend per share in fixed-point `1e-4` INR.
    pub dividend_1e4: i64,
    /// Declaration-day closing price in fixed-point `1e-4` INR.
    pub decl_close_1e4: i64,
    /// Optional demerged cost basis allocation in basis points (`0..=10_000`) to `target_isin`.
    pub demerged_cost_bps: Option<u16>,
    /// Whether NSE/BSE adjusted open F&O strikes/lots on `ex_date`.
    pub fno_adjusted: bool,
    /// Knowledge interval `[known_from, known_until)` in UTC ns.
    pub known_range: BiTemporalRange,
    /// Official exchange circular reference.
    pub source_ref: String,
}

/// Pure-integer corporate action adjustment outputs (`FR-C10-05`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorporateActionAdjustment {
    /// Issuer entity UUID.
    pub entity_id: Uuid,
    /// Adjusted equity price in `1e-4` INR (`P_adj`).
    pub adjusted_eq_price_1e4: i64,
    /// Adjusted equity quantity (`Q_adj`).
    pub adjusted_eq_qty: i64,
    /// Adjusted F&O option strike in `1e-4` INR (`K_new`, tick-rounded, `>= tick_size`).
    pub adjusted_fno_strike_1e4: i64,
    /// Adjusted F&O futures base price in `1e-4` INR (`F_base_new`).
    pub adjusted_fno_future_1e4: i64,
    /// Adjusted F&O lot size (`L_new`).
    pub adjusted_fno_lot_size: u32,
    /// Cost basis share (`0..=10_000` bps) moved to `target_isin` for `DEMERGER`.
    pub demerged_cost_bps: Option<u16>,
    /// Target ISIN if applicable.
    pub target_isin: Option<String>,
}

/// Exact integer cross-multiplication check for extraordinary dividend threshold
/// (`dividend_1e4 * 10_000 >= decl_close_1e4 * threshold_bps`, zero float division).
#[inline]
#[must_use]
pub const fn is_extraordinary_dividend(
    dividend_1e4: i64,
    decl_close_1e4: i64,
    threshold_bps: i64,
) -> bool {
    if dividend_1e4 <= 0 || decl_close_1e4 <= 0 || threshold_bps <= 0 {
        return false;
    }
    let lhs = (dividend_1e4 as i128) * 10_000;
    let rhs = (decl_close_1e4 as i128) * (threshold_bps as i128);
    lhs >= rhs
}

/// Computes exact `i128` corporate-action adjustments for equity price/qty and F&O strike/future/lot.
///
/// # Errors
/// Returns [`RulesError::InvalidCorporateAction`] on non-positive ratios, zero tick size,
/// or out-of-range `demerged_cost_bps`.
#[allow(clippy::too_many_arguments)]
pub fn adjust_corporate_action(
    record: &CorporateActionRecord,
    raw_eq_price_1e4: i64,
    raw_eq_qty: i64,
    old_strike_1e4: i64,
    old_future_1e4: i64,
    old_lot_size: u32,
    tick_size_1e4: i64,
) -> Result<CorporateActionAdjustment, RulesError> {
    if record.ratio_num <= 0 || record.ratio_den <= 0 {
        return Err(RulesError::InvalidCorporateAction(format!(
            "ratio must be > 0, got {}/{}",
            record.ratio_num, record.ratio_den
        )));
    }
    if tick_size_1e4 <= 0 {
        return Err(RulesError::InvalidCorporateAction(format!(
            "tick_size_1e4 must be > 0, got {tick_size_1e4}"
        )));
    }
    if let Some(bps) = record.demerged_cost_bps
        && bps > 10_000
    {
        return Err(RulesError::InvalidCorporateAction(format!(
            "demerged_cost_bps out of range 0..=10000: {bps}"
        )));
    }

    let threshold_bps = if record.ex_date_yyyymmdd < 20220601 {
        EXTRA_DIV_THRESHOLD_PRE_2022_BPS
    } else {
        EXTRA_DIV_THRESHOLD_POST_2022_BPS
    };

    let (adj_eq_price, adj_eq_qty, adj_strike, adj_fut, adj_lot) = match record.action_type {
        CorporateActionType::Split => {
            // F_adj = ratio_num / ratio_den (e.g., 10:2 -> 5/1)
            let f_num = i128::from(record.ratio_num);
            let f_den = i128::from(record.ratio_den);
            let eq_px = div_round_half_up_i128(i128::from(raw_eq_price_1e4) * f_den, f_num)?;
            let eq_qty = div_round_half_up_i128(i128::from(raw_eq_qty) * f_num, f_den)?;
            let k_raw = div_round_half_up_i128(i128::from(old_strike_1e4) * f_den, f_num)?;
            let f_raw = div_round_half_up_i128(i128::from(old_future_1e4) * f_den, f_num)?;
            let lot = div_round_half_up_i128(i128::from(old_lot_size) * f_num, f_den)?;
            (
                i64_from_i128(eq_px)?,
                i64_from_i128(eq_qty)?,
                round_to_tick_floor(i64_from_i128(k_raw)?, tick_size_1e4),
                round_to_tick_floor(i64_from_i128(f_raw)?, tick_size_1e4),
                u32::try_from(lot.max(1))
                    .map_err(|_| RulesError::InvalidCorporateAction("lot overflow".to_string()))?,
            )
        }
        CorporateActionType::Bonus => {
            // F_adj = (bonus_num + held_den) / held_den (e.g., 1:1 -> 2/1)
            let f_num = i128::from(record.ratio_num) + i128::from(record.ratio_den);
            let f_den = i128::from(record.ratio_den);
            let eq_px = div_round_half_up_i128(i128::from(raw_eq_price_1e4) * f_den, f_num)?;
            let eq_qty = div_round_half_up_i128(i128::from(raw_eq_qty) * f_num, f_den)?;
            let k_raw = div_round_half_up_i128(i128::from(old_strike_1e4) * f_den, f_num)?;
            let f_raw = div_round_half_up_i128(i128::from(old_future_1e4) * f_den, f_num)?;
            let lot = div_round_half_up_i128(i128::from(old_lot_size) * f_num, f_den)?;
            (
                i64_from_i128(eq_px)?,
                i64_from_i128(eq_qty)?,
                round_to_tick_floor(i64_from_i128(k_raw)?, tick_size_1e4),
                round_to_tick_floor(i64_from_i128(f_raw)?, tick_size_1e4),
                u32::try_from(lot.max(1))
                    .map_err(|_| RulesError::InvalidCorporateAction("lot overflow".to_string()))?,
            )
        }
        CorporateActionType::ExtraDiv => {
            let qualifies = is_extraordinary_dividend(
                record.dividend_1e4,
                record.decl_close_1e4,
                threshold_bps,
            );
            if qualifies {
                let adj_k = round_to_tick_floor(
                    old_strike_1e4.saturating_sub(record.dividend_1e4),
                    tick_size_1e4,
                );
                let adj_f = round_to_tick_floor(
                    old_future_1e4.saturating_sub(record.dividend_1e4),
                    tick_size_1e4,
                );
                let eq_px = if raw_eq_price_1e4 > record.dividend_1e4 {
                    raw_eq_price_1e4 - record.dividend_1e4
                } else {
                    tick_size_1e4
                };
                (eq_px, raw_eq_qty, adj_k, adj_f, old_lot_size)
            } else {
                (
                    raw_eq_price_1e4,
                    raw_eq_qty,
                    old_strike_1e4,
                    old_future_1e4,
                    old_lot_size,
                )
            }
        }
        CorporateActionType::OrdinaryDiv
        | CorporateActionType::Rename
        | CorporateActionType::Merger => (
            raw_eq_price_1e4,
            raw_eq_qty,
            old_strike_1e4,
            old_future_1e4,
            old_lot_size,
        ),
        CorporateActionType::Demerger => {
            let bps = i128::from(record.demerged_cost_bps.unwrap_or(0));
            let parent_bps = 10_000 - bps;
            let adj_px = div_round_half_up_i128(i128::from(raw_eq_price_1e4) * parent_bps, 10_000)?;
            (
                i64_from_i128(adj_px)?,
                raw_eq_qty,
                old_strike_1e4,
                old_future_1e4,
                old_lot_size,
            )
        }
    };

    Ok(CorporateActionAdjustment {
        entity_id: record.entity_id,
        adjusted_eq_price_1e4: adj_eq_price,
        adjusted_eq_qty: adj_eq_qty,
        adjusted_fno_strike_1e4: adj_strike,
        adjusted_fno_future_1e4: adj_fut,
        adjusted_fno_lot_size: adj_lot,
        demerged_cost_bps: record.demerged_cost_bps,
        target_isin: record.target_isin.clone(),
    })
}

fn div_round_half_up_i128(num: i128, den: i128) -> Result<i128, RulesError> {
    if den <= 0 {
        return Err(RulesError::InvalidCorporateAction(
            "denominator must be > 0".to_string(),
        ));
    }
    if num >= 0 {
        Ok((num + den / 2) / den)
    } else {
        Ok((num - den / 2) / den)
    }
}

fn i64_from_i128(v: i128) -> Result<i64, RulesError> {
    i64::try_from(v)
        .map_err(|_| RulesError::InvalidCorporateAction(format!("integer overflow: {v}")))
}

fn round_to_tick_floor(price_1e4: i64, tick_size_1e4: i64) -> i64 {
    if price_1e4 <= tick_size_1e4 {
        return tick_size_1e4;
    }
    let rem = price_1e4 % tick_size_1e4;
    let rounded = if rem * 2 >= tick_size_1e4 {
        price_1e4 + (tick_size_1e4 - rem)
    } else {
        price_1e4 - rem
    };
    rounded.max(tick_size_1e4)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_record(action_type: CorporateActionType) -> CorporateActionRecord {
        CorporateActionRecord {
            entity_id: Uuid::nil(),
            exchange: RulesExchange::Nse,
            symbol_old: "INFY".to_string(),
            symbol_new: "INFY".to_string(),
            isin: "INE009A01021".to_string(),
            target_isin: None,
            ex_date_yyyymmdd: 20250615,
            action_type,
            ratio_num: 1,
            ratio_den: 1,
            dividend_1e4: 0,
            decl_close_1e4: 0,
            demerged_cost_bps: None,
            fno_adjusted: true,
            known_range: BiTemporalRange::unbounded_from(0),
            source_ref: "NSE_CA_TEST".to_string(),
        }
    }

    #[test]
    fn split_10_to_2_and_bonus_1_to_1_adjust_strike_and_lot_exact() {
        let mut split = sample_record(CorporateActionType::Split);
        split.ratio_num = 10;
        split.ratio_den = 2;
        let res = adjust_corporate_action(
            &split, 10_000_000, // ₹1000.00
            100, 10_000_000, 10_050_000, 300, 500, // ₹0.05 tick
        )
        .expect("split");
        assert_eq!(res.adjusted_eq_price_1e4, 2_000_000);
        assert_eq!(res.adjusted_eq_qty, 500);
        assert_eq!(res.adjusted_fno_strike_1e4, 2_000_000);
        assert_eq!(res.adjusted_fno_future_1e4, 2_010_000);
        assert_eq!(res.adjusted_fno_lot_size, 1_500);

        let mut bonus = sample_record(CorporateActionType::Bonus);
        bonus.ratio_num = 1;
        bonus.ratio_den = 1;
        let bres = adjust_corporate_action(
            &bonus, 14_000_000, // ₹1400.00
            50, 14_000_000, 14_050_000, 400, 500,
        )
        .expect("bonus");
        assert_eq!(bres.adjusted_eq_price_1e4, 7_000_000);
        assert_eq!(bres.adjusted_eq_qty, 100);
        assert_eq!(bres.adjusted_fno_strike_1e4, 7_000_000);
        assert_eq!(bres.adjusted_fno_lot_size, 800);
    }

    #[test]
    fn extra_div_integer_cross_multiply_boundary_exact() {
        // Exactly 2.00% post-June-2022 qualifies; 1.99% does not.
        assert!(is_extraordinary_dividend(200_000, 10_000_000, 200));
        assert!(!is_extraordinary_dividend(199_999, 10_000_000, 200));
        // Pre-June-2022 required 5.00%
        assert!(!is_extraordinary_dividend(400_000, 10_000_000, 500));
        assert!(is_extraordinary_dividend(500_000, 10_000_000, 500));

        let mut div = sample_record(CorporateActionType::ExtraDiv);
        div.dividend_1e4 = 450_000; // ₹45.00
        div.decl_close_1e4 = 15_000_000; // ₹1500.00 (3.0% >= 2.0%)
        let dres = adjust_corporate_action(&div, 15_000_000, 100, 15_000_000, 15_100_000, 400, 500)
            .expect("extra div");
        assert_eq!(dres.adjusted_fno_strike_1e4, 14_550_000);
        assert_eq!(dres.adjusted_fno_future_1e4, 14_650_000);
        assert_eq!(dres.adjusted_fno_lot_size, 400);
    }

    #[test]
    fn demerger_cost_split_and_validation() {
        let mut dm = sample_record(CorporateActionType::Demerger);
        dm.target_isin = Some("INE758E01017".to_string());
        dm.demerged_cost_bps = Some(468); // 4.68% to demerged entity
        let res = adjust_corporate_action(&dm, 25_000_000, 100, 25_000_000, 25_000_000, 250, 500)
            .expect("demerger");
        assert_eq!(res.adjusted_eq_price_1e4, 23_830_000);
        assert_eq!(res.demerged_cost_bps, Some(468));

        dm.demerged_cost_bps = Some(10_001);
        assert!(
            adjust_corporate_action(&dm, 25_000_000, 100, 25_000_000, 25_000_000, 250, 500)
                .is_err()
        );
    }
}
