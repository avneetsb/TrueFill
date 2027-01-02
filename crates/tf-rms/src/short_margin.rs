//! Exact SEBI + Broker Intraday Short-Margin Engine (`tf-p2-f13-t4`, `ARCH-01` pure,
//! `ARCH-09` zero floats `i128 -> Paise`, `m0024` `short_margin_audit_logs` parity).
//!
//! Enforces broker- and segment-specific SEBI short-margin rules:
//! - **Zerodha (`BrokerId::Zerodha`) EQ intraday short:** requires `max(VaR + ELM, 20% notional)`
//!   and rejects `T2T`/`PCA`/`ASM`/`GSM`/`ESM` stocks via `tf_rules::ExclusionChecker`.
//! - **Dhan (`BrokerId::Dhan`) F&O index & stock:** adds `+2%` (`200 bps`) Extreme Loss Margin
//!   (`ELM`) on expiry day for short options; enforces **zero calendar-spread margin benefit
//!   (`0 paise`)** on BOTH index and stock F&O per current SEBI rules; requires confirmed
//!   `HedgeLegFirst` long-leg fill before releasing short-leg dispatch.
//! - **Fyers (`BrokerId::Fyers`) MCX:** applies tender-period escalating margin ramps and
//!   energy-contract volatility buffers sourced from market rules.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, ClientOrderId, OrderIntent, Paise, Price};
use tf_rules::{ExclusionChecker, ExclusionReason, RulesExchange, TradeDirection};
use thiserror::Error;

/// SEBI minimum EQ intraday short margin floor (`20% = 2_000 bps` of notional).
pub const EQ_SHORT_MIN_MARGIN_BPS: u32 = 2_000;
/// SEBI expiry-day additional short option Extreme Loss Margin (`+2% = 200 bps`).
pub const FO_EXPIRY_SHORT_OPTION_ELM_BPS: u32 = 200;

/// Short-margin segment matching `short_margin_audit_logs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ShortMarginSegment {
    /// Cash equities (`Zerodha=2`).
    Eq,
    /// Index F&O (`Dhan=1`).
    FoIndex,
    /// Stock F&O (`Dhan=1`).
    FoStock,
    /// MCX commodities (`Fyers=3`).
    Mcx,
}

/// Errors / hard rejections returned by [`compute_short_margin_paise`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ShortMarginError {
    /// Invalid quantity or non-positive reference price.
    #[error("invalid short-margin input: {0}")]
    InvalidInput(String),
    /// Symbol excluded by market rules surveillance (`PCA`/`T2T`/`ASM`/`GSM`/`ESM`/`FNO_BAN`/non-F&O).
    #[error("symbol excluded from intraday short MIS: {0:?}")]
    ExcludedSymbol(ExclusionReason),
    /// Short F&O option requires confirmed Tier-1 `HedgeLegFirst` long fill before dispatch!
    #[error("HedgeLegFirst violation: protective long hedge fill not confirmed before short leg")]
    HedgeLegNotConfirmed,
    /// Calendar-spread offset requested on NSE/BSE F&O (strictly forbidden: must be `0 paise`).
    #[error("SEBI forbids calendar-spread margin benefit on {0:?}")]
    CalendarSpreadBenefitForbidden(ShortMarginSegment),
}

/// Pure market & rule context for [`compute_short_margin_paise`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortMarginMarketCtx<'a> {
    /// Client order ID audited to `short_margin_audit_logs`.
    pub client_order_id: ClientOrderId,
    /// Target broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Short-margin segment.
    pub segment: ShortMarginSegment,
    /// Exchange for market rules exclusion lookup.
    pub exchange: RulesExchange,
    /// Uppercase underlying/symbol ticker.
    pub symbol: &'a str,
    /// Civil IST trading date.
    pub trade_date: NaiveDate,
    /// Short quantity in units/shares (`> 0`).
    pub qty: u32,
    /// Reference/underlying spot or contract price (`1e-4` INR).
    pub price_1e4: Price,
    /// Base SPAN + exposure margin in paise (for F&O/MCX; `0` for EQ).
    pub base_span_margin_paise: Paise,
    /// EQ exchange VaR rate in bps (used for `max(VaR + ELM, 20%)`).
    pub eq_var_bps: u32,
    /// EQ exchange ELM rate in bps.
    pub eq_elm_bps: u32,
    /// True when today is the contract's expiry day (`+2%` ELM for short F&O options).
    pub is_expiry_day: bool,
    /// True when contract is a short option leg (subject to `+2%` expiry ELM & `HedgeLegFirst`).
    pub is_short_option: bool,
    /// True when Tier-1 protective long hedge fill has been confirmed on exchange.
    pub hedge_leg_confirmed: bool,
    /// True when F&O naked short is explicitly disallowed (default `true` requiring hedge).
    pub require_hedge_leg_first: bool,
    /// MCX tender-period escalating buffer in bps (0 outside tender window).
    pub mcx_tender_buffer_bps: u32,
    /// MCX energy-contract volatility buffer in bps (e.g. CRUDEOIL / NATURALGAS).
    pub mcx_energy_vol_buffer_bps: u32,
    /// Requested calendar-spread benefit in paise (MUST be `0` for EQ, FoIndex, FoStock!).
    pub requested_calendar_spread_benefit_paise: Paise,
    /// Deterministic evaluation timestamp (UTC ns).
    pub evaluated_at_ns: i64,
}

/// Persisted audit record emitted by [`compute_short_margin_paise`] (`short_margin_audit_logs`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortMarginAudit {
    /// Audited client order ID.
    pub client_order_id: ClientOrderId,
    /// Owning broker.
    pub broker_id: BrokerId,
    /// Short-margin segment.
    pub segment: ShortMarginSegment,
    /// Human/machine-readable rule identifier applied.
    pub rule_applied: &'static str,
    /// Base margin required in exact paise.
    pub base_margin_paise: Paise,
    /// Additional `+2%` expiry-day ELM in exact paise (`0` when not expiry short option).
    pub expiry_elm_paise: Paise,
    /// MCX tender + energy volatility buffer in exact paise (`0` for non-MCX).
    pub tender_buffer_paise: Paise,
    /// Calendar-spread margin benefit applied (`ALWAYS 0` for `Eq`, `FoIndex`, `FoStock`!).
    pub calendar_spread_benefit_paise: Paise,
    /// Total net short margin required in exact paise.
    pub total_required_margin_paise: Paise,
    /// Whether `HedgeLegFirst` confirmation was verified.
    pub hedge_leg_verified: bool,
    /// Evaluation timestamp (UTC ns).
    pub evaluated_at_ns: i64,
}

/// Compute exact integer (`i128 -> Paise`) SEBI + broker intraday short margin across
/// EQ (`Zerodha=2`), F&O index/stock (`Dhan=1`), and MCX (`Fyers=3`).
pub fn compute_short_margin_paise(
    intent: OrderIntent,
    ctx: &ShortMarginMarketCtx<'_>,
    exclusions: &ExclusionChecker,
) -> Result<ShortMarginAudit, ShortMarginError> {
    if ctx.qty == 0 || ctx.price_1e4.0 <= 0 {
        return Err(ShortMarginError::InvalidInput(
            "qty and price_1e4 must be strictly positive".to_string(),
        ));
    }

    // Notional in exact paise: ceil((qty * price_1e4) / 100) — conservative upward rounding.
    let notional_paise_i128 =
        (i128::from(ctx.qty) * i128::from(ctx.price_1e4.0) + 99_i128) / 100_i128;

    match ctx.segment {
        ShortMarginSegment::Eq => {
            // Check market rules surveillance exclusions (T2T, PCA, ASM, GSM, ESM, non-F&O short).
            exclusions
                .is_tradable_intraday_mis(
                    ctx.exchange,
                    ctx.symbol,
                    ctx.trade_date,
                    TradeDirection::Short,
                    intent,
                    false,
                )
                .map_err(ShortMarginError::ExcludedSymbol)?;

            // Zerodha EQ intraday short: max(VaR + ELM, 20% of notional), zero calendar spread benefit.
            let var_plus_elm_bps = ctx.eq_var_bps.saturating_add(ctx.eq_elm_bps);
            let eff_bps = var_plus_elm_bps.max(EQ_SHORT_MIN_MARGIN_BPS);
            let base_i128 = (notional_paise_i128 * i128::from(eff_bps) + 9_999_i128) / 10_000_i128;
            let base = Paise(i64::try_from(base_i128).unwrap_or(i64::MAX));

            Ok(ShortMarginAudit {
                client_order_id: ctx.client_order_id,
                broker_id: ctx.broker_id,
                segment: ctx.segment,
                rule_applied: "SEBI_EQ_SHORT_MAX_VAR_ELM_20PCT",
                base_margin_paise: base,
                expiry_elm_paise: Paise(0),
                tender_buffer_paise: Paise(0),
                calendar_spread_benefit_paise: Paise(0),
                total_required_margin_paise: base,
                hedge_leg_verified: true,
                evaluated_at_ns: ctx.evaluated_at_ns,
            })
        }
        ShortMarginSegment::FoIndex | ShortMarginSegment::FoStock => {
            // Enforce Market Rules F&O ban / surveillance exclusions.
            exclusions
                .is_tradable_intraday_mis(
                    ctx.exchange,
                    ctx.symbol,
                    ctx.trade_date,
                    TradeDirection::Short,
                    intent,
                    false,
                )
                .map_err(ShortMarginError::ExcludedSymbol)?;

            // Hard-deny calendar spread benefit on BOTH index and stock F&O (always 0 paise).
            if ctx.requested_calendar_spread_benefit_paise.0 > 0 {
                return Err(ShortMarginError::CalendarSpreadBenefitForbidden(
                    ctx.segment,
                ));
            }

            // Require confirmed HedgeLegFirst long fill before releasing short option leg.
            if intent.increases_risk()
                && ctx.is_short_option
                && ctx.require_hedge_leg_first
                && !ctx.hedge_leg_confirmed
            {
                return Err(ShortMarginError::HedgeLegNotConfirmed);
            }

            let base_i128 = i128::from(ctx.base_span_margin_paise.0.max(0));
            let expiry_elm_i128 = if ctx.is_expiry_day && ctx.is_short_option {
                (notional_paise_i128 * i128::from(FO_EXPIRY_SHORT_OPTION_ELM_BPS) + 9_999_i128)
                    / 10_000_i128
            } else {
                0
            };
            let total_i128 = base_i128.saturating_add(expiry_elm_i128);

            Ok(ShortMarginAudit {
                client_order_id: ctx.client_order_id,
                broker_id: ctx.broker_id,
                segment: ctx.segment,
                rule_applied: if ctx.is_expiry_day && ctx.is_short_option {
                    "SEBI_FO_SHORT_EXPIRY_PLUS_2PCT_ELM_ZERO_CAL_SPREAD"
                } else {
                    "SEBI_FO_SHORT_ZERO_CAL_SPREAD_HEDGE_FIRST"
                },
                base_margin_paise: Paise(i64::try_from(base_i128).unwrap_or(i64::MAX)),
                expiry_elm_paise: Paise(i64::try_from(expiry_elm_i128).unwrap_or(i64::MAX)),
                tender_buffer_paise: Paise(0),
                calendar_spread_benefit_paise: Paise(0), // Strictly 0 paise for both index & stock F&O!
                total_required_margin_paise: Paise(i64::try_from(total_i128).unwrap_or(i64::MAX)),
                hedge_leg_verified: !ctx.is_short_option
                    || !ctx.require_hedge_leg_first
                    || ctx.hedge_leg_confirmed,
                evaluated_at_ns: ctx.evaluated_at_ns,
            })
        }
        ShortMarginSegment::Mcx => {
            let base_i128 = i128::from(ctx.base_span_margin_paise.0.max(0));
            let combined_buf_bps = ctx
                .mcx_tender_buffer_bps
                .saturating_add(ctx.mcx_energy_vol_buffer_bps);
            let buf_i128 =
                (notional_paise_i128 * i128::from(combined_buf_bps) + 9_999_i128) / 10_000_i128;
            let cal_benefit = ctx
                .requested_calendar_spread_benefit_paise
                .0
                .max(0)
                .min(ctx.base_span_margin_paise.0.max(0));
            let total_i128 = base_i128
                .saturating_add(buf_i128)
                .saturating_sub(i128::from(cal_benefit))
                .max(0);

            Ok(ShortMarginAudit {
                client_order_id: ctx.client_order_id,
                broker_id: ctx.broker_id,
                segment: ctx.segment,
                rule_applied: "MCX_TENDER_AND_ENERGY_VOL_BUFFER",
                base_margin_paise: Paise(i64::try_from(base_i128).unwrap_or(i64::MAX)),
                expiry_elm_paise: Paise(0),
                tender_buffer_paise: Paise(i64::try_from(buf_i128).unwrap_or(i64::MAX)),
                calendar_spread_benefit_paise: Paise(cal_benefit),
                total_required_margin_paise: Paise(i64::try_from(total_i128).unwrap_or(i64::MAX)),
                hedge_leg_verified: true,
                evaluated_at_ns: ctx.evaluated_at_ns,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_rules::calendar::date_to_yyyymmdd;
    use tf_rules::lookup::{SurveillanceEntry, SurveillanceFlag};

    #[test]
    fn enforces_eq_20pct_floor_t2t_exclusion_fo_2pct_expiry_elm_zero_cal_spread_and_mcx_buffers() {
        let day = NaiveDate::from_ymd_opt(2026, 7, 15).expect("day");
        let cid: ClientOrderId = "TF-L-20456-01-00000501".parse().expect("cid");
        let surv = vec![SurveillanceEntry {
            trading_date_yyyymmdd: date_to_yyyymmdd(day),
            exchange: RulesExchange::Nse,
            symbol: "T2T_EXCL".to_string(),
            flag: SurveillanceFlag::T2t,
            mwpl_bps: None,
            lower_band_1e4: None,
            upper_band_1e4: None,
        }];
        let checker = ExclusionChecker::new(surv, Vec::new());

        // 1. Zerodha EQ short: VaR+ELM = 14% < 20% -> floors at 20% of ₹1,00,000 = ₹20,000 (2_000_000 paise).
        let eq_ctx = ShortMarginMarketCtx {
            client_order_id: cid,
            broker_id: BrokerId::Zerodha,
            segment: ShortMarginSegment::Eq,
            exchange: RulesExchange::Nse,
            symbol: "RELIANCE",
            trade_date: day,
            qty: 100,
            price_1e4: Price(10_000_000), // ₹1,000 -> notional ₹1,00,000
            base_span_margin_paise: Paise(0),
            eq_var_bps: 1_050,
            eq_elm_bps: 350,
            is_expiry_day: false,
            is_short_option: false,
            hedge_leg_confirmed: true,
            require_hedge_leg_first: false,
            mcx_tender_buffer_bps: 0,
            mcx_energy_vol_buffer_bps: 0,
            requested_calendar_spread_benefit_paise: Paise(0),
            evaluated_at_ns: 1_000,
        };
        let eq_audit =
            compute_short_margin_paise(OrderIntent::Opening, &eq_ctx, &checker).expect("eq short");
        assert_eq!(eq_audit.total_required_margin_paise, Paise(2_000_000));
        assert_eq!(eq_audit.calendar_spread_benefit_paise, Paise(0));

        // Excluded T2T stock rejected!
        let mut t2t_ctx = eq_ctx.clone();
        t2t_ctx.symbol = "T2T_EXCL";
        assert_eq!(
            compute_short_margin_paise(OrderIntent::Opening, &t2t_ctx, &checker),
            Err(ShortMarginError::ExcludedSymbol(
                ExclusionReason::TradeToTrade
            ))
        );

        // 2. Dhan F&O Index & Stock: +2% expiry ELM, 0 paise calendar spread benefit, HedgeLegFirst!
        let mut fo_ctx = ShortMarginMarketCtx {
            client_order_id: cid,
            broker_id: BrokerId::Dhan,
            segment: ShortMarginSegment::FoIndex,
            exchange: RulesExchange::Nse,
            symbol: "NIFTY",
            trade_date: day,
            qty: 75,
            price_1e4: Price(240_000_000), // ₹24,000 spot -> notional ₹18,00,000 (180_000_000 paise)
            base_span_margin_paise: Paise(12_000_000), // ₹1,20,000
            eq_var_bps: 0,
            eq_elm_bps: 0,
            is_expiry_day: true,
            is_short_option: true,
            hedge_leg_confirmed: false, // Unconfirmed -> rejected!
            require_hedge_leg_first: true,
            mcx_tender_buffer_bps: 0,
            mcx_energy_vol_buffer_bps: 0,
            requested_calendar_spread_benefit_paise: Paise(0),
            evaluated_at_ns: 2_000,
        };
        assert_eq!(
            compute_short_margin_paise(OrderIntent::Opening, &fo_ctx, &checker),
            Err(ShortMarginError::HedgeLegNotConfirmed)
        );

        fo_ctx.hedge_leg_confirmed = true;
        // Attempting calendar-spread benefit on FoIndex or FoStock is rejected!
        fo_ctx.requested_calendar_spread_benefit_paise = Paise(500_000);
        assert_eq!(
            compute_short_margin_paise(OrderIntent::Opening, &fo_ctx, &checker),
            Err(ShortMarginError::CalendarSpreadBenefitForbidden(
                ShortMarginSegment::FoIndex
            ))
        );
        fo_ctx.segment = ShortMarginSegment::FoStock;
        assert_eq!(
            compute_short_margin_paise(OrderIntent::Opening, &fo_ctx, &checker),
            Err(ShortMarginError::CalendarSpreadBenefitForbidden(
                ShortMarginSegment::FoStock
            ))
        );

        // Zero calendar spread + confirmed hedge -> adds exact +2% expiry ELM (₹36,000 = 3_600_000 paise)!
        fo_ctx.requested_calendar_spread_benefit_paise = Paise(0);
        let fo_audit =
            compute_short_margin_paise(OrderIntent::Opening, &fo_ctx, &checker).expect("fo short");
        assert_eq!(fo_audit.expiry_elm_paise, Paise(3_600_000));
        assert_eq!(fo_audit.calendar_spread_benefit_paise, Paise(0));
        assert_eq!(fo_audit.total_required_margin_paise, Paise(15_600_000));
        assert!(fo_audit.hedge_leg_verified);

        // 3. Fyers MCX: applies tender + energy volatility buffer (5% + 3% = 8% of ₹6,00,000 = ₹48,000).
        let mcx_ctx = ShortMarginMarketCtx {
            client_order_id: cid,
            broker_id: BrokerId::Fyers,
            segment: ShortMarginSegment::Mcx,
            exchange: RulesExchange::Mcx,
            symbol: "CRUDEOIL",
            trade_date: day,
            qty: 100,
            price_1e4: Price(60_000_000), // ₹6,000 -> notional ₹6,00,000 (60_000_000 paise)
            base_span_margin_paise: Paise(8_000_000),
            eq_var_bps: 0,
            eq_elm_bps: 0,
            is_expiry_day: false,
            is_short_option: false,
            hedge_leg_confirmed: true,
            require_hedge_leg_first: false,
            mcx_tender_buffer_bps: 500,
            mcx_energy_vol_buffer_bps: 300,
            requested_calendar_spread_benefit_paise: Paise(0),
            evaluated_at_ns: 3_000,
        };
        let mcx_audit =
            compute_short_margin_paise(OrderIntent::Opening, &mcx_ctx, &checker).expect("mcx");
        assert_eq!(mcx_audit.tender_buffer_paise, Paise(4_800_000));
        assert_eq!(mcx_audit.total_required_margin_paise, Paise(12_800_000));
    }
}
