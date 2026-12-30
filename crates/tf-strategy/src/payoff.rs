//! Family 6: Eight canonical Indian market `PayoffTemplate`s (`tf-p3-f4-t2`, `SUB-C04 §1.7`).
//!
//! Strictly enforces `ARCH-14` (`MIS`-only intraday cash equity flat by `15:10 IST`; zero
//! automated overnight `CNC`/`NRML` equity exposure) and `HedgeFirstBasket` tier ordering for
//! all multi-leg short-volatility payoffs.

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, Paise};

/// OMS dispatch mode required to execute a [`PayoffTemplate`] safely.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PayoffDispatchMode {
    /// Single-leg order (or freeze-qty split via `SplitOrder`).
    SingleOrSplit,
    /// Single-leg Black-76 target-delta option order.
    OptionsOrder,
    /// Multi-leg hedge-first basket (`Tier-1` protective/long legs fill before `Tier-2` short legs).
    HedgeFirstBasket,
}

/// C03 margin classification for a [`PayoffTemplate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PayoffMarginProfile {
    /// Cash equity strictly intraday `MIS`-only (flat by `15:10 IST`, zero CAS).
    IntradayMisOnly,
    /// Futures SPAN + Exposure margin (`200+` bps).
    SpanPlusExposure,
    /// Upfront long-option cash premium (`₹0` Exposure).
    UpfrontCashPremium,
    /// Defined-risk net debit spread.
    DefinedDebitSpread,
    /// Hedged short-volatility spread (`~52%` SPAN credit; zero naked short legs).
    HedgedSpreadOnly,
    /// Calendar/diagonal spread capturing term-structure & theta edge.
    CalendarTermSpread,
}

/// Eight canonical TrueFill payoff templates (`SUB-C04 §1.7`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[repr(u8)]
pub enum PayoffTemplate {
    /// 1: Cash equity strictly `MIS` intraday (long/short; flat by `15:10 IST`).
    EqDirectional = 1,
    /// 2: Front or next expiry Index, Stock, or MCX Futures.
    FutDirectional = 2,
    /// 3: Long `CE`/`PE` at target Black-76 `|Delta| = 0.50` `[0.25..0.75]`.
    SingleOptLong = 3,
    /// 4: Long ATM/ITM + Short OTM `d_width` strikes away.
    VerticalDebitSpread = 4,
    /// 5: Short OTM (`0.25 Delta`) + Long protective wing (`Tier-1` wing first).
    VerticalCreditSpread = 5,
    /// 6: Short OTM CE + Short OTM PE + 2 Long protective wings (`4` legs).
    IronCondor = 6,
    /// 7: Short `0.16 Delta` CE/PE + deep-OTM `0.03 Delta` tail wings (`4` legs).
    ShortStrangleHedged = 7,
    /// 8: Short front expiry + Long next expiry (`2` legs, long back-month first).
    CalendarDiagonalSpread = 8,
}

/// Static descriptor for a [`PayoffTemplate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayoffDescriptor {
    /// Template enum identifier.
    pub template: PayoffTemplate,
    /// Exact leg count (`1`, `2`, or `4`).
    pub leg_count: u8,
    /// Required C02 OMS dispatch primitive.
    pub dispatch_mode: PayoffDispatchMode,
    /// Required C03 margin classification.
    pub margin_profile: PayoffMarginProfile,
    /// Default segment-locked broker (`Zerodha = EQ`, `Dhan = F&O`, `Fyers = MCX`).
    pub default_broker: BrokerId,
    /// Whether intraday flat enforcement (`15:10 IST` EQ / `15:05 IST` F&O) applies.
    pub requires_intraday_mis_flat: bool,
}

/// Mandatory gauntlet output capital specification (`SUB-C04 §4.6`, exact integer paise).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryCapitalSpec {
    /// Segment-locked broker (`Dhan = 1`, `Zerodha = 2`, `Fyers = 3`).
    pub broker_id: BrokerId,
    /// C03 1-lot SPAN + Exposure (or cash equity) margin in exact paise (`> 0`).
    pub min_lot_margin_paise: Paise,
    /// SEBI 50:50 cash-collateral floor for `min_lot_margin_paise`.
    pub min_cash_component_paise: Paise,
    /// Drawdown buffer strictly `>= ceil(2.5 * max_dd_1_lot_paise)`.
    pub recommended_drawdown_buffer_paise: Paise,
    /// `min_lot_margin_paise + recommended_drawdown_buffer_paise`.
    pub min_required_broker_capital_paise: Paise,
    /// Incremental margin required for each additional lot/tranche step.
    pub scaling_step_margin_paise: Paise,
}

impl DiscoveryCapitalSpec {
    /// Construct a validated [`DiscoveryCapitalSpec`] strictly in checked `i128` paise,
    /// guaranteeing `recommended_drawdown_buffer_paise >= ceil(2.5 * max_dd_1_lot_paise)`
    /// and `min_cash_component_paise >= ceil(0.5 * min_lot_margin_paise)`.
    #[must_use]
    pub fn from_one_lot_metrics(
        broker_id: BrokerId,
        min_lot_margin_paise: Paise,
        max_dd_1_lot_paise: Paise,
    ) -> Self {
        let lot_m = i128::from(min_lot_margin_paise.0.max(1));
        let dd_m = i128::from(max_dd_1_lot_paise.0.max(0));
        // ceil(0.5 * lot_m)
        let cash_floor = (lot_m + 1) / 2;
        // ceil(2.5 * dd_m) = ceil(5 * dd_m / 2)
        let dd_buffer = (dd_m.saturating_mul(5) + 1) / 2;
        let min_required = lot_m.saturating_add(dd_buffer);
        Self {
            broker_id,
            min_lot_margin_paise: Paise(i64::try_from(lot_m).unwrap_or(i64::MAX)),
            min_cash_component_paise: Paise(i64::try_from(cash_floor).unwrap_or(i64::MAX)),
            recommended_drawdown_buffer_paise: Paise(i64::try_from(dd_buffer).unwrap_or(i64::MAX)),
            min_required_broker_capital_paise: Paise(
                i64::try_from(min_required).unwrap_or(i64::MAX),
            ),
            scaling_step_margin_paise: Paise(i64::try_from(lot_m).unwrap_or(i64::MAX)),
        }
    }

    /// Verify all mandatory `SUB-C04 §4.6` integer capital invariants hold.
    #[must_use]
    pub const fn satisfies_invariants(&self, max_dd_1_lot_paise: Paise) -> bool {
        let dd = max_dd_1_lot_paise.0 as i128;
        let min_buf = if dd <= 0 { 0 } else { (dd * 5 + 1) / 2 };
        self.min_lot_margin_paise.0 > 0
            && (self.min_cash_component_paise.0 as i128) * 2
                >= (self.min_lot_margin_paise.0 as i128)
            && (self.recommended_drawdown_buffer_paise.0 as i128) >= min_buf
            && (self.min_required_broker_capital_paise.0 as i128)
                >= (self.min_lot_margin_paise.0 as i128)
                    + (self.recommended_drawdown_buffer_paise.0 as i128)
    }
}

impl PayoffTemplate {
    /// All 8 canonical payoff templates in deterministic order.
    pub const ALL: [Self; 8] = [
        Self::EqDirectional,
        Self::FutDirectional,
        Self::SingleOptLong,
        Self::VerticalDebitSpread,
        Self::VerticalCreditSpread,
        Self::IronCondor,
        Self::ShortStrangleHedged,
        Self::CalendarDiagonalSpread,
    ];

    /// Stable canonical uppercase identifier matching `strategy_catalog.payoff_template`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EqDirectional => "EQ_DIRECTIONAL",
            Self::FutDirectional => "FUT_DIRECTIONAL",
            Self::SingleOptLong => "SINGLE_OPT_LONG",
            Self::VerticalDebitSpread => "VERTICAL_DEBIT_SPREAD",
            Self::VerticalCreditSpread => "VERTICAL_CREDIT_SPREAD",
            Self::IronCondor => "IRON_CONDOR",
            Self::ShortStrangleHedged => "SHORT_STRANGLE_HEDGED",
            Self::CalendarDiagonalSpread => "CALENDAR_DIAGONAL_SPREAD",
        }
    }

    /// Return the static execution & margin descriptor for this payoff template.
    #[must_use]
    pub const fn descriptor(self) -> PayoffDescriptor {
        match self {
            Self::EqDirectional => PayoffDescriptor {
                template: self,
                leg_count: 1,
                dispatch_mode: PayoffDispatchMode::SingleOrSplit,
                margin_profile: PayoffMarginProfile::IntradayMisOnly,
                default_broker: BrokerId::Zerodha,
                requires_intraday_mis_flat: true,
            },
            Self::FutDirectional => PayoffDescriptor {
                template: self,
                leg_count: 1,
                dispatch_mode: PayoffDispatchMode::SingleOrSplit,
                margin_profile: PayoffMarginProfile::SpanPlusExposure,
                default_broker: BrokerId::Dhan,
                requires_intraday_mis_flat: true,
            },
            Self::SingleOptLong => PayoffDescriptor {
                template: self,
                leg_count: 1,
                dispatch_mode: PayoffDispatchMode::OptionsOrder,
                margin_profile: PayoffMarginProfile::UpfrontCashPremium,
                default_broker: BrokerId::Dhan,
                requires_intraday_mis_flat: true,
            },
            Self::VerticalDebitSpread => PayoffDescriptor {
                template: self,
                leg_count: 2,
                dispatch_mode: PayoffDispatchMode::HedgeFirstBasket,
                margin_profile: PayoffMarginProfile::DefinedDebitSpread,
                default_broker: BrokerId::Dhan,
                requires_intraday_mis_flat: true,
            },
            Self::VerticalCreditSpread => PayoffDescriptor {
                template: self,
                leg_count: 2,
                dispatch_mode: PayoffDispatchMode::HedgeFirstBasket,
                margin_profile: PayoffMarginProfile::HedgedSpreadOnly,
                default_broker: BrokerId::Dhan,
                requires_intraday_mis_flat: true,
            },
            Self::IronCondor => PayoffDescriptor {
                template: self,
                leg_count: 4,
                dispatch_mode: PayoffDispatchMode::HedgeFirstBasket,
                margin_profile: PayoffMarginProfile::HedgedSpreadOnly,
                default_broker: BrokerId::Dhan,
                requires_intraday_mis_flat: true,
            },
            Self::ShortStrangleHedged => PayoffDescriptor {
                template: self,
                leg_count: 4,
                dispatch_mode: PayoffDispatchMode::HedgeFirstBasket,
                margin_profile: PayoffMarginProfile::HedgedSpreadOnly,
                default_broker: BrokerId::Dhan,
                requires_intraday_mis_flat: true,
            },
            Self::CalendarDiagonalSpread => PayoffDescriptor {
                template: self,
                leg_count: 2,
                dispatch_mode: PayoffDispatchMode::HedgeFirstBasket,
                margin_profile: PayoffMarginProfile::CalendarTermSpread,
                default_broker: BrokerId::Dhan,
                requires_intraday_mis_flat: true,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_payoff_templates_and_capital_spec_match_subspec() {
        assert_eq!(PayoffTemplate::ALL.len(), 8);
        assert_eq!(
            PayoffTemplate::EqDirectional.descriptor().margin_profile,
            PayoffMarginProfile::IntradayMisOnly
        );
        assert_eq!(
            PayoffTemplate::IronCondor.descriptor().dispatch_mode,
            PayoffDispatchMode::HedgeFirstBasket
        );
        assert_eq!(PayoffTemplate::IronCondor.descriptor().leg_count, 4);

        // Worked SUB-C04 §4.6 example: NIFTY 1-lot Iron Condor on Dhan
        let spec = DiscoveryCapitalSpec::from_one_lot_metrics(
            BrokerId::Dhan,
            Paise(5_500_000),
            Paise(1_200_000),
        );
        assert_eq!(spec.min_cash_component_paise, Paise(2_750_000));
        assert_eq!(spec.recommended_drawdown_buffer_paise, Paise(3_000_000));
        assert_eq!(spec.min_required_broker_capital_paise, Paise(8_500_000));
        assert!(spec.satisfies_invariants(Paise(1_200_000)));
    }
}
