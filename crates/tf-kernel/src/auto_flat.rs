//! Deterministic Kernel Intraday Hard Auto-Flat Coordinator (`tf-p2-f13-t5`, `ARCH-01` pure).
//!
//! Enforces strict broker-isolated intraday square-off ahead of exchange closing auctions
//! and broker RMS auto-square-off fees:
//! - `15:00 IST`: Dhan F&O (`BrokerId::Dhan`) — cancels working entries and flattens open F&O
//!   positions strictly **short-leg-first** (preserving protective long hedges until shorts close)
//!   using escalating collared MPP limit prices (`mpp_collar`).
//! - `15:05 IST`: Zerodha EQ (`BrokerId::Zerodha`) — cancels working entries and flattens MIS equities.
//! - `22:55 IST`: Fyers MCX (`BrokerId::Fyers`, US-DST aware via market rules/jiff) — flattens intraday MCX legs.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentKey, OrderIntent, Price};
use tf_oms::fsm::Side;
use tf_oms::mpp_collar::compute_emergency_flatten_mpp_price;
use tf_rules::calendar::{MarketCalendar, hms, utc_ns_to_ist_date_sec};

/// Hard Dhan F&O auto-flat trigger (`15:00:00 IST`).
pub const DHAN_FNO_AUTO_FLAT_IST_SEC: u32 = hms(15, 0, 0);
/// Hard Zerodha EQ auto-flat trigger (`15:05:00 IST`).
pub const ZERODHA_EQ_AUTO_FLAT_IST_SEC: u32 = hms(15, 5, 0);
/// Hard Fyers MCX auto-flat trigger (`22:55:00 IST`, well ahead of both `23:30 EDT` and `23:55 EST` closes).
pub const FYERS_MCX_AUTO_FLAT_IST_SEC: u32 = hms(22, 55, 0);

/// Open intraday position leg evaluated by [`plan_intraday_auto_flat`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenAutoFlatLeg {
    /// Owning broker.
    pub broker_id: BrokerId,
    /// Canonical instrument key.
    pub instrument_key: InstrumentKey,
    /// Signed open net quantity (`< 0` = short leg closed FIRST; `> 0` = long hedge/position closed SECOND).
    pub net_qty: i32,
    /// Latest LTP (`1e-4` INR).
    pub ltp_1e4: Price,
    /// Best opposing quote (`1e-4` INR).
    pub best_opp_1e4: Price,
    /// Exchange tick size (`1e-4` INR).
    pub tick_size_1e4: i64,
    /// DPR lower bound (`1e-4` INR).
    pub circuit_low_1e4: Price,
    /// DPR upper bound (`1e-4` INR).
    pub circuit_high_1e4: Price,
}

/// Ordered auto-flat execution command emitted by kernel clock step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoFlatOrderInstruction {
    /// Owning broker.
    pub broker_id: BrokerId,
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Priority wave (`1 = short leg cover first`, `2 = long hedge/equity close second`).
    pub wave: u8,
    /// Closing side (`Buy` to cover short, `Sell` to close long).
    pub close_side: Side,
    /// Strictly `OrderIntent::EmergencyFlatten` (always exempt from CAS lockout!).
    pub intent: OrderIntent,
    /// Quantity to close (`== abs(net_qty)`).
    pub qty: u32,
    /// Collared MPP limit price (never blind `MARKET`).
    pub limit_price: Price,
}

/// Complete deterministic auto-flat plan for a broker at `utc_ts_ns`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoFlatPlan {
    /// True when the broker has hit or passed its mandatory auto-flat cutoff.
    pub triggered: bool,
    /// Whether all working entry orders on this broker must be cancelled immediately.
    pub cancel_working_entries: bool,
    /// True when US DST (EDT) is active for MCX session-end awareness.
    pub mcx_us_dst_active: bool,
    /// Ordered wave-1 (shorts first) then wave-2 (longs second) MPP flatten orders.
    pub flatten_orders: Vec<AutoFlatOrderInstruction>,
}

/// Return the mandatory auto-flat trigger second in IST for `broker_id`.
#[must_use]
pub const fn auto_flat_trigger_ist_sec(broker_id: BrokerId) -> u32 {
    match broker_id {
        BrokerId::Dhan | BrokerId::Sim => DHAN_FNO_AUTO_FLAT_IST_SEC,
        BrokerId::Zerodha => ZERODHA_EQ_AUTO_FLAT_IST_SEC,
        BrokerId::Fyers => FYERS_MCX_AUTO_FLAT_IST_SEC,
    }
}

/// Determine whether US DST (EDT, `23:30 IST` close) is active on `date` for MCX awareness.
#[must_use]
pub fn is_mcx_us_dst_active(date: NaiveDate) -> bool {
    MarketCalendar::mcx_evening_close_ist_sec(date) == hms(23, 30, 0)
}

/// Evaluate the deterministic kernel intraday auto-flat trigger for `broker_id` at `utc_ts_ns`.
///
/// When triggered:
/// - Cancels all working entry orders on `broker_id`.
/// - Emits wave-1 Buy-to-cover orders for ALL short legs (`net_qty < 0`) strictly BEFORE
///   wave-2 Sell-to-close orders for protective long hedges/positions (`net_qty > 0`),
///   using escalating collared MPP limit prices (`mpp_collar`).
#[must_use]
pub fn plan_intraday_auto_flat(
    broker_id: BrokerId,
    utc_ts_ns: i64,
    open_legs: &[OpenAutoFlatLeg],
    escalation_attempt: usize,
) -> AutoFlatPlan {
    let (date, ist_sec) = utc_ns_to_ist_date_sec(utc_ts_ns);
    let mcx_us_dst_active = is_mcx_us_dst_active(date);
    let trigger = auto_flat_trigger_ist_sec(broker_id);

    if ist_sec < trigger {
        return AutoFlatPlan {
            triggered: false,
            cancel_working_entries: false,
            mcx_us_dst_active,
            flatten_orders: Vec::new(),
        };
    }

    let mut shorts = Vec::new();
    let mut longs = Vec::new();
    for leg in open_legs
        .iter()
        .filter(|l| l.broker_id == broker_id && l.net_qty != 0)
    {
        let (wave, close_side) = if leg.net_qty < 0 {
            (1_u8, Side::Buy)
        } else {
            (2_u8, Side::Sell)
        };
        let qty = leg.net_qty.unsigned_abs();
        let Ok(limit_price) = compute_emergency_flatten_mpp_price(
            close_side,
            leg.ltp_1e4,
            leg.best_opp_1e4,
            leg.tick_size_1e4,
            escalation_attempt,
            leg.circuit_low_1e4,
            leg.circuit_high_1e4,
        ) else {
            continue;
        };
        let instr = AutoFlatOrderInstruction {
            broker_id,
            instrument_key: leg.instrument_key,
            wave,
            close_side,
            intent: OrderIntent::EmergencyFlatten,
            qty,
            limit_price,
        };
        if wave == 1 {
            shorts.push(instr);
        } else {
            longs.push(instr);
        }
    }

    shorts.sort_by_key(|o| o.instrument_key.0);
    longs.sort_by_key(|o| o.instrument_key.0);
    shorts.extend(longs);

    AutoFlatPlan {
        triggered: true,
        cancel_working_entries: true,
        mcx_us_dst_active,
        flatten_orders: shorts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_rules::calendar::ist_date_sec_to_utc_ns;

    #[test]
    fn enforces_1500_dhan_short_first_1505_zerodha_and_2255_us_dst_fyers_auto_flat() {
        let summer = NaiveDate::from_ymd_opt(2026, 7, 15).expect("summer");
        let winter = NaiveDate::from_ymd_opt(2026, 1, 15).expect("winter");

        let legs = vec![
            OpenAutoFlatLeg {
                broker_id: BrokerId::Dhan,
                instrument_key: InstrumentKey(10),
                net_qty: 75, // Protective long hedge -> wave 2!
                ltp_1e4: Price(1_000_000),
                best_opp_1e4: Price(999_000),
                tick_size_1e4: 500,
                circuit_low_1e4: Price(800_000),
                circuit_high_1e4: Price(1_200_000),
            },
            OpenAutoFlatLeg {
                broker_id: BrokerId::Dhan,
                instrument_key: InstrumentKey(20),
                net_qty: -75, // Short option -> wave 1 FIRST!
                ltp_1e4: Price(2_000_000),
                best_opp_1e4: Price(2_001_000),
                tick_size_1e4: 500,
                circuit_low_1e4: Price(1_600_000),
                circuit_high_1e4: Price(2_400_000),
            },
            OpenAutoFlatLeg {
                broker_id: BrokerId::Zerodha,
                instrument_key: InstrumentKey(30),
                net_qty: 100,
                ltp_1e4: Price(15_000_000),
                best_opp_1e4: Price(14_995_000),
                tick_size_1e4: 500,
                circuit_low_1e4: Price(12_000_000),
                circuit_high_1e4: Price(18_000_000),
            },
            OpenAutoFlatLeg {
                broker_id: BrokerId::Fyers,
                instrument_key: InstrumentKey(40),
                net_qty: -2,
                ltp_1e4: Price(60_000_000),
                best_opp_1e4: Price(60_010_000),
                tick_size_1e4: 10_000,
                circuit_low_1e4: Price(55_000_000),
                circuit_high_1e4: Price(65_000_000),
            },
        ];

        // 14:59:59 IST -> Dhan not yet triggered.
        let before_dhan = plan_intraday_auto_flat(
            BrokerId::Dhan,
            ist_date_sec_to_utc_ns(summer, hms(14, 59, 59)),
            &legs,
            0,
        );
        assert!(!before_dhan.triggered);

        // 15:00:00 IST -> Dhan triggers short-first (key 20 wave=1 Buy before key 10 wave=2 Sell);
        // Zerodha is NOT yet triggered at 15:00!
        let at_1500_dhan = plan_intraday_auto_flat(
            BrokerId::Dhan,
            ist_date_sec_to_utc_ns(summer, hms(15, 0, 0)),
            &legs,
            1,
        );
        assert!(at_1500_dhan.triggered);
        assert!(at_1500_dhan.cancel_working_entries);
        assert_eq!(at_1500_dhan.flatten_orders.len(), 2);
        assert_eq!(
            at_1500_dhan.flatten_orders[0].instrument_key,
            InstrumentKey(20)
        );
        assert_eq!(at_1500_dhan.flatten_orders[0].wave, 1);
        assert_eq!(at_1500_dhan.flatten_orders[0].close_side, Side::Buy);
        assert_eq!(
            at_1500_dhan.flatten_orders[1].instrument_key,
            InstrumentKey(10)
        );
        assert_eq!(at_1500_dhan.flatten_orders[1].wave, 2);
        assert_eq!(at_1500_dhan.flatten_orders[1].close_side, Side::Sell);

        assert!(
            !plan_intraday_auto_flat(
                BrokerId::Zerodha,
                ist_date_sec_to_utc_ns(summer, hms(15, 0, 0)),
                &legs,
                0,
            )
            .triggered
        );

        // 15:05:00 IST -> Zerodha EQ auto-flat triggers!
        let at_1505_zerodha = plan_intraday_auto_flat(
            BrokerId::Zerodha,
            ist_date_sec_to_utc_ns(summer, hms(15, 5, 0)),
            &legs,
            0,
        );
        assert!(at_1505_zerodha.triggered);
        assert_eq!(at_1505_zerodha.flatten_orders.len(), 1);
        assert_eq!(
            at_1505_zerodha.flatten_orders[0].intent,
            OrderIntent::EmergencyFlatten
        );

        // 22:55:00 IST -> Fyers MCX auto-flat triggers with accurate US-DST detection!
        let fyers_summer = plan_intraday_auto_flat(
            BrokerId::Fyers,
            ist_date_sec_to_utc_ns(summer, hms(22, 55, 0)),
            &legs,
            0,
        );
        assert!(fyers_summer.triggered);
        assert!(fyers_summer.mcx_us_dst_active);
        assert_eq!(fyers_summer.flatten_orders.len(), 1);

        let fyers_winter = plan_intraday_auto_flat(
            BrokerId::Fyers,
            ist_date_sec_to_utc_ns(winter, hms(22, 55, 0)),
            &legs,
            0,
        );
        assert!(fyers_winter.triggered);
        assert!(!fyers_winter.mcx_us_dst_active);
    }
}
