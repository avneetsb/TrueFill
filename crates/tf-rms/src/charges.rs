//! Exact 100% FLOAT-FREE (`ARCH-09`) `i128 -> Paise(i64)` Indian statutory charges calculator
//! across all 6 market segments (`tf-p2-f2-t6`).
//!
//! Zero `f32`, zero `f64`, and zero float literals anywhere in this module!
//! - Short-circuits immediately to [`ChargeBreakdown::ZERO`] when `is_virtual_netting == true`
//! - Flat ₹20 (`2_000 paise`) brokerage booked ONCE on first fill of `broker_order_id`
//! - Date-versioned STT/CTT rates (`2024-09-30` vs `2024-10-01` Budget 2024 switch + `0.125%` ITM exercise)
//! - `18%` GST (`1_800 bps`) strictly on `(brokerage + exchange_txn + sebi + ipft)`, excluding STT/CTT & Stamp Duty.

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, Paise, Price};

/// Statutory GST rate in basis points (`18.00% = 1_800 bps`).
pub const GST_RATE_BPS: i128 = 1_800;
/// Flat discount-broker brokerage per executed order (`₹20.00 = 2_000 paise`).
pub const FLAT_BROKERAGE_PAISE: i64 = 2_000;
/// Effective date of Finance (No. 2) Act 2024 F&O STT hike (`2024-10-01`).
pub const STT_HIKE_DATE_YYYYMMDD: u32 = 20241001;

/// Execution side for statutory charge asymmetry (STT on sell vs Stamp Duty on buy).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChargeSide {
    /// Buy fill (incurs Stamp Duty; equity delivery also incurs buy STT).
    Buy,
    /// Sell fill (incurs F&O / intraday / commodity STT or CTT).
    Sell,
}

/// Six Indian statutory market segments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChargeSegment {
    /// NSE/BSE Equity Delivery (`CNC`).
    EquityDelivery,
    /// NSE/BSE Equity Intraday (`MIS`).
    EquityIntraday,
    /// NSE/BSE Futures (`NFO`/`BFO`).
    Futures,
    /// NSE/BSE Options (`NFO`/`BFO`, normal buy/sell fill).
    Options,
    /// NSE/BSE ITM Option Exercise on expiry (`0.125%` on intrinsic value post-2019).
    OptionsExerciseItm,
    /// MCX Non-Agri Commodities Futures/Options (`CTT`).
    McxCommodity,
}

/// Inputs required to compute exact integer statutory charges for a single fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChargeRequest {
    /// Segment-locked broker (`Dhan`, `Zerodha`, `Fyers`).
    pub broker_id: BrokerId,
    /// Statutory market segment.
    pub segment: ChargeSegment,
    /// Fill side (`Buy` or `Sell`).
    pub side: ChargeSide,
    /// Trade civil date (`YYYYMMDD`) selecting exact historical STT schedule.
    pub trade_date_yyyymmdd: u32,
    /// Filled quantity (`> 0`).
    pub qty: u32,
    /// Fill execution price (`Price(i64)` in `1e-4` INR).
    pub price: Price,
    /// Intrinsic value per unit (`1e-4` INR) used strictly for `OptionsExerciseItm`.
    pub intrinsic_value_1e4: i64,
    /// True ONLY on the first fill of a `broker_order_id` (books flat ₹20 once per order).
    pub is_first_fill_of_order: bool,
    /// True for `RFC-C02-02` internal STP netting fills -> immediately returns `ChargeBreakdown::ZERO`.
    pub is_virtual_netting: bool,
}

/// Exact integer paise statutory charge breakdown (`ARCH-09` zero-float).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChargeBreakdown {
    /// Discount broker brokerage in paise.
    pub brokerage_paise: Paise,
    /// Securities / Commodities Transaction Tax (rounded to nearest rupee or exact paise per exchange rule).
    pub stt_ctt_paise: Paise,
    /// Exchange transaction charge (NSE/BSE/MCX) in paise.
    pub exchange_txn_paise: Paise,
    /// SEBI turnover fee (`₹10 / crore` = `100` in `1e-8` units) in paise.
    pub sebi_fee_paise: Paise,
    /// NSE/MCX Investor Protection Fund Trust (`IPFT`) fee in paise.
    pub ipft_paise: Paise,
    /// Indian Stamp Duty (BUY-side only) in paise.
    pub stamp_duty_paise: Paise,
    /// `18%` GST strictly on `(brokerage + exchange_txn + sebi + ipft)` in paise.
    pub gst_paise: Paise,
    /// Exact sum of all 7 statutory charge components in paise.
    pub total_paise: Paise,
}

impl ChargeBreakdown {
    /// Zero statutory charges (used for `is_virtual_netting == true` fills).
    pub const ZERO: Self = Self {
        brokerage_paise: Paise(0),
        stt_ctt_paise: Paise(0),
        exchange_txn_paise: Paise(0),
        sebi_fee_paise: Paise(0),
        ipft_paise: Paise(0),
        stamp_duty_paise: Paise(0),
        gst_paise: Paise(0),
        total_paise: Paise(0),
    };
}

/// Half-up integer scaling `round(turnover_paise * rate_1e8 / 100_000_000)`.
#[inline]
const fn apply_rate_1e8(turnover_paise: i128, rate_1e8: i128) -> i64 {
    if turnover_paise <= 0 || rate_1e8 <= 0 {
        return 0;
    }
    let denom: i128 = 100_000_000;
    ((turnover_paise * rate_1e8 + denom / 2) / denom) as i64
}

/// Compute exact `i128 -> Paise(i64)` statutory charges with zero floating-point arithmetic (`ARCH-09`).
#[must_use]
pub const fn compute_statutory_charges(req: &ChargeRequest) -> ChargeBreakdown {
    if req.is_virtual_netting || req.qty == 0 || req.price.0 <= 0 {
        return ChargeBreakdown::ZERO;
    }

    // Turnover in exact paise: (qty * price_1e4 + 50) / 100.
    let turnover_paise: i128 = (req.qty as i128 * req.price.0 as i128 + 50) / 100;

    // 1. Brokerage: flat ₹20 once per order (0 on Equity Delivery for Dhan/Zerodha/Fyers,
    //    or min(₹20, 0.03%) on Equity Intraday).
    let brokerage: i64 = if !req.is_first_fill_of_order {
        0
    } else {
        match req.segment {
            ChargeSegment::EquityDelivery => 0,
            ChargeSegment::EquityIntraday => {
                let pct_3bps = apply_rate_1e8(turnover_paise, 30_000);
                if pct_3bps < FLAT_BROKERAGE_PAISE {
                    pct_3bps
                } else {
                    FLAT_BROKERAGE_PAISE
                }
            }
            ChargeSegment::Futures
            | ChargeSegment::Options
            | ChargeSegment::OptionsExerciseItm
            | ChargeSegment::McxCommodity => {
                let _ = req.broker_id;
                FLAT_BROKERAGE_PAISE
            }
        }
    };

    // 2. Date-versioned STT / CTT (`rate_1e8` where `100_000 = 0.1%`, `10_000 = 0.01%`).
    let post_oct_2024 = req.trade_date_yyyymmdd >= STT_HIKE_DATE_YYYYMMDD;
    let stt_ctt: i64 = match (req.segment, req.side) {
        (ChargeSegment::EquityDelivery, _) => apply_rate_1e8(turnover_paise, 100_000), // 0.10% both sides
        (ChargeSegment::EquityIntraday, ChargeSide::Sell) => apply_rate_1e8(turnover_paise, 25_000), // 0.025% sell
        (ChargeSegment::Futures, ChargeSide::Sell) => {
            // Pre 2024-10-01: 0.0125% (12_500); Post 2024-10-01: 0.02% (20_000).
            let rate = if post_oct_2024 { 20_000 } else { 12_500 };
            apply_rate_1e8(turnover_paise, rate)
        }
        (ChargeSegment::Options, ChargeSide::Sell) => {
            // Pre 2024-10-01: 0.0625% (62_500); Post 2024-10-01: 0.10% (100_000).
            let rate = if post_oct_2024 { 100_000 } else { 62_500 };
            apply_rate_1e8(turnover_paise, rate)
        }
        (ChargeSegment::OptionsExerciseItm, _) => {
            // Post-2019: 0.125% (125_000) on intrinsic value.
            let intrinsic_base = (req.qty as i128 * req.intrinsic_value_1e4 as i128 + 50) / 100;
            apply_rate_1e8(intrinsic_base, 125_000)
        }
        (ChargeSegment::McxCommodity, ChargeSide::Sell) => apply_rate_1e8(turnover_paise, 10_000), // 0.01% CTT
        _ => 0,
    };

    // 3. Exchange transaction charge (`rate_1e8`, NSE/MCX true-to-label flat slabs).
    let exch_rate_1e8: i128 = match req.segment {
        ChargeSegment::EquityDelivery | ChargeSegment::EquityIntraday => 2_970, // 0.00297%
        ChargeSegment::Futures => 1_730,                                        // 0.00173%
        ChargeSegment::Options | ChargeSegment::OptionsExerciseItm => 35_030,   // 0.03503%
        ChargeSegment::McxCommodity => 2_100,                                   // 0.00210%
    };
    let exchange_txn = apply_rate_1e8(turnover_paise, exch_rate_1e8);

    // 4. SEBI turnover fee (`₹10 / crore` = `0.0001%` = `100` in `1e-8` units).
    let sebi_fee = apply_rate_1e8(turnover_paise, 100);

    // 5. IPFT charge (`₹10 / crore` on EQ/Futures = `100`, `₹50 / crore` on Options = `500`, `₹5 / crore` MCX = `50`).
    let ipft_rate_1e8: i128 = match req.segment {
        ChargeSegment::EquityDelivery | ChargeSegment::EquityIntraday | ChargeSegment::Futures => {
            100
        }
        ChargeSegment::Options | ChargeSegment::OptionsExerciseItm => 500,
        ChargeSegment::McxCommodity => 50,
    };
    let ipft = apply_rate_1e8(turnover_paise, ipft_rate_1e8);

    // 6. Stamp Duty (BUY-side ONLY).
    let stamp_rate_1e8: i128 = match (req.segment, req.side) {
        (ChargeSegment::EquityDelivery, ChargeSide::Buy) => 15_000, // 0.015%
        (ChargeSegment::EquityIntraday, ChargeSide::Buy) => 3_000,  // 0.003%
        (ChargeSegment::Futures, ChargeSide::Buy) => 2_000,         // 0.002%
        (ChargeSegment::Options, ChargeSide::Buy) => 3_000,         // 0.003%
        (ChargeSegment::McxCommodity, ChargeSide::Buy) => 2_000,    // 0.002%
        _ => 0,
    };
    let stamp_duty = apply_rate_1e8(turnover_paise, stamp_rate_1e8);

    // 7. 18% GST strictly on (brokerage + exchange_txn + sebi + ipft) — NEVER on STT/CTT or Stamp Duty!
    let gst_base =
        (brokerage as i128) + (exchange_txn as i128) + (sebi_fee as i128) + (ipft as i128);
    let gst = ((gst_base * GST_RATE_BPS + 5_000) / 10_000) as i64;

    let total = brokerage + stt_ctt + exchange_txn + sebi_fee + ipft + stamp_duty + gst;

    ChargeBreakdown {
        brokerage_paise: Paise(brokerage),
        stt_ctt_paise: Paise(stt_ctt),
        exchange_txn_paise: Paise(exchange_txn),
        sebi_fee_paise: Paise(sebi_fee),
        ipft_paise: Paise(ipft),
        stamp_duty_paise: Paise(stamp_duty),
        gst_paise: Paise(gst),
        total_paise: Paise(total),
    }
}
