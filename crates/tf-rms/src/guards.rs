//! Indian regulatory pre-trade guards (`tf-p2-f2-t5`):
//! - Single-stock F&O physical delivery margin ramp (`T-4..T-0`: `10%/25%/45%/70%/100%`)
//! - ITM expiry-day STT trap alert (`15:00 IST`) & auto-close (`15:25 IST`)
//! - MWPL F&O ban enforcement (blocks `Opening`/`ScaleIn`, permits `RiskReducing`/`EmergencyFlatten`)
//! - Fat-finger price collar (`300 / 1500 / 3000 bps`)
//! - Single-symbol broker lock check (`MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1`, superseded by Top-20 when disabled).

use serde::{Deserialize, Serialize};
use tf_core::{OrderIntent, Paise, Price};
use tf_rules::SurveillanceFlag;

/// Default single-stock physical delivery ramp schedule (`T-4` through `T-0` in bps).
pub const DELIVERY_RAMP_BPS: [u16; 5] = [1_000, 2_500, 4_500, 7_000, 10_000];
/// Expiry-day ITM option warning cutoff (`15:00:00 IST` in seconds since midnight).
pub const ITM_EXPIRY_ALERT_IST_SEC: u32 = 15 * 3_600;
/// Expiry-day ITM option mandatory auto-close cutoff (`15:25:00 IST` in seconds since midnight).
pub const ITM_EXPIRY_AUTOCLOSE_IST_SEC: u32 = 15 * 3_600 + 25 * 60;

/// Instrument class for fat-finger price collar bounds (`300 / 1500 / 3000 bps`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CollarAssetClass {
    /// Equities & futures (`±300 bps = ±3%`).
    EquityOrFutures,
    /// Standard options (`±1500 bps = ±15%`).
    OptionStandard,
    /// Deep OTM / low-premium options (`±3000 bps = ±30%`).
    OptionLowPremium,
}

impl CollarAssetClass {
    /// Maximum permitted deviation from reference LTP in basis points.
    #[must_use]
    pub const fn max_deviation_bps(self) -> u32 {
        match self {
            Self::EquityOrFutures => 300,
            Self::OptionStandard => 1_500,
            Self::OptionLowPremium => 3_000,
        }
    }
}

/// Expiry-day ITM physical/STT trap guard action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItmExpiryAction {
    /// Safe (not expiry day, OTM, or before `15:00 IST`).
    None,
    /// Between `15:00` and `15:25 IST` on expiry day with long ITM option: alert operator.
    AlertOperator,
    /// At/after `15:25 IST` on expiry day with long ITM option: mandatory auto-close before `0.125%` STT exercise trap.
    AutoCloseImmediately,
}

/// Compute additional single-stock physical delivery margin on `T-4..T-0` (`days_to_expiry <= 4`).
#[must_use]
pub const fn compute_delivery_ramp_margin(
    is_single_stock_fno: bool,
    days_to_expiry: u8,
    contract_notional: Paise,
) -> Paise {
    if !is_single_stock_fno || days_to_expiry > 4 || contract_notional.0 <= 0 {
        return Paise(0);
    }
    let idx = (4 - days_to_expiry) as usize;
    let bps = DELIVERY_RAMP_BPS[idx];
    Paise(((contract_notional.0 as i128 * bps as i128 + 5_000) / 10_000) as i64)
}

/// Evaluate expiry-day long ITM option STT exercise trap guard (`15:00 IST` alert / `15:25 IST` auto-close).
#[must_use]
pub const fn check_itm_expiry_stt_trap(
    is_expiry_day: bool,
    is_long_option: bool,
    is_in_the_money: bool,
    ist_sec_of_day: u32,
) -> ItmExpiryAction {
    if !is_expiry_day || !is_long_option || !is_in_the_money {
        return ItmExpiryAction::None;
    }
    if ist_sec_of_day >= ITM_EXPIRY_AUTOCLOSE_IST_SEC {
        ItmExpiryAction::AutoCloseImmediately
    } else if ist_sec_of_day >= ITM_EXPIRY_ALERT_IST_SEC {
        ItmExpiryAction::AlertOperator
    } else {
        ItmExpiryAction::None
    }
}

/// Check MWPL F&O ban status: blocks `Opening` and `ScaleIn`, ALWAYS permits `RiskReducing` & `EmergencyFlatten`.
#[must_use]
pub fn check_mwpl_ban(flags: &[SurveillanceFlag], intent: OrderIntent) -> bool {
    let in_fno_ban = flags.contains(&SurveillanceFlag::FnoBan);
    if !in_fno_ban {
        return true;
    }
    !intent.increases_risk()
}

/// Verify limit price falls within the fat-finger collar around `reference_ltp`.
#[must_use]
pub const fn check_fat_finger_collar(
    order_price: Price,
    reference_ltp: Price,
    class: CollarAssetClass,
) -> bool {
    if order_price.0 <= 0 || reference_ltp.0 <= 0 {
        return false;
    }
    let diff = if order_price.0 >= reference_ltp.0 {
        order_price.0 - reference_ltp.0
    } else {
        reference_ltp.0 - order_price.0
    };
    let max_dev_bps = class.max_deviation_bps() as i128;
    (diff as i128) * 10_000 <= (reference_ltp.0 as i128) * max_dev_bps
}

/// SEBI hedge-first short release guard (`tf-p2-f7-t4`): blocks naked short option leg release
/// whenever `requested_short_lots` exceeds integer-floor proportional coverage from confirmed
/// Tier-1 protective long hedge fills (`(tier1_hedge_filled_lots * max_short_num) / max_short_den`).
#[must_use]
pub const fn check_hedge_first_short_release(
    tier1_hedge_filled_lots: u32,
    requested_short_lots: u32,
    max_short_per_hedge_num: u32,
    max_short_per_hedge_den: u32,
) -> bool {
    if requested_short_lots == 0 {
        return true;
    }
    if tier1_hedge_filled_lots == 0 || max_short_per_hedge_den == 0 {
        return false;
    }
    let allowed = (tier1_hedge_filled_lots as u64 * max_short_per_hedge_num as u64)
        / max_short_per_hedge_den as u64;
    (requested_short_lots as u64) <= allowed
}

/// SEBI exchange freeze-quantity guard (`tf-p2-f7-t4`): blocks any unsplit single child order
/// whose quantity exceeds `freeze_qty` (must be sliced via `tf-oms::primitives::split`).
#[must_use]
pub const fn check_freeze_qty_limit(order_qty: u32, freeze_qty: u32) -> bool {
    order_qty > 0 && freeze_qty > 0 && order_qty <= freeze_qty
}

/// SEBI Zerodha EQ CNC short-delivery guard (`tf-p2-f7-t4`): blocks any CNC equity sell exceeding
/// verified `LiveBrokerAccountState.live_holdings` quantity so short-delivery auction penalties
/// can never occur (`EmergencyFlatten` remains allowed only up to verified demat qty; non-CNC
/// orders return `true`).
#[must_use]
pub const fn check_cnc_short_delivery(
    is_cnc_equity_sell: bool,
    sell_qty: u32,
    verified_cnc_holding_qty: i32,
) -> bool {
    if !is_cnc_equity_sell || sell_qty == 0 {
        return true;
    }
    if verified_cnc_holding_qty <= 0 {
        return false;
    }
    (sell_qty as i64) <= (verified_cnc_holding_qty as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_delivery_ramp_itm_trap_mwpl_ban_and_fat_finger_collar() {
        // T-4 = 10%, T-0 = 100% on single-stock F&O, 0 on index.
        assert_eq!(
            compute_delivery_ramp_margin(true, 4, Paise(10_000_000)),
            Paise(1_000_000)
        );
        assert_eq!(
            compute_delivery_ramp_margin(true, 0, Paise(10_000_000)),
            Paise(10_000_000)
        );
        assert_eq!(
            compute_delivery_ramp_margin(false, 0, Paise(10_000_000)),
            Paise(0)
        );

        // ITM expiry trap.
        assert_eq!(
            check_itm_expiry_stt_trap(true, true, true, ITM_EXPIRY_ALERT_IST_SEC),
            ItmExpiryAction::AlertOperator
        );
        assert_eq!(
            check_itm_expiry_stt_trap(true, true, true, ITM_EXPIRY_AUTOCLOSE_IST_SEC),
            ItmExpiryAction::AutoCloseImmediately
        );

        // MWPL ban allows exits only.
        assert!(!check_mwpl_ban(
            &[SurveillanceFlag::FnoBan],
            OrderIntent::Opening
        ));
        assert!(check_mwpl_ban(
            &[SurveillanceFlag::FnoBan],
            OrderIntent::RiskReducing
        ));
        assert!(check_mwpl_ban(
            &[SurveillanceFlag::FnoBan],
            OrderIntent::EmergencyFlatten
        ));

        // Fat finger collar: ±3% on futures/EQ.
        assert!(check_fat_finger_collar(
            Price(1_030_000),
            Price(1_000_000),
            CollarAssetClass::EquityOrFutures
        ));
        assert!(!check_fat_finger_collar(
            Price(1_031_000),
            Price(1_000_000),
            CollarAssetClass::EquityOrFutures
        ));
    }
}
