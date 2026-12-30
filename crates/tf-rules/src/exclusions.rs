//! Point-in-time intraday MIS & F&O exclusion checker rejecting `PCA`, `T2T`, `ASM`, `GSM`,
//! `ESM`, `FNO_BAN` (fresh openings), and non-F&O short-intraday ineligible symbols (`tf-p1-f14-t4`).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tf_core::OrderIntent;

use crate::RulesExchange;
use crate::calendar::{date_to_yyyymmdd, ist_date_sec_to_utc_ns};
use crate::lookup::{SurveillanceEntry, SurveillanceFlag};
use crate::seeds::fo_eligibility_2021_2026::FoMembershipInterval;

/// Direction of an intraday MIS equity or F&O order candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TradeDirection {
    /// Buy / long entry.
    Long,
    /// Sell / short entry.
    Short,
}

/// Deterministic reason a symbol is excluded from intraday MIS / F&O selection on a session date.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExclusionReason {
    /// Prompt Corrective Action restriction.
    PcaRestricted,
    /// Trade-to-Trade (100% delivery mandatory; intraday MIS illegal).
    TradeToTrade,
    /// Additional Surveillance Measure (Stage I/II+).
    AsmRestricted,
    /// Graded Surveillance Measure (Stage I/II+).
    GsmRestricted,
    /// Enhanced Surveillance Measure (Stage I/II).
    EsmRestricted,
    /// Exchange MWPL >= 95% F&O ban period (blocks fresh opening entries; risk-reducing allowed).
    FnoBanActive,
    /// Equity is not in the point-in-time F&O universe on this date (short-MIS or F&O ineligible).
    NotInPointInTimeFoUniverse,
}

/// Point-in-time intraday MIS / F&O eligibility & surveillance exclusion checker (`FR-C10-03`).
#[derive(Clone, Debug, Default)]
pub struct ExclusionChecker {
    surveillance: Vec<SurveillanceEntry>,
    fo_membership: Vec<FoMembershipInterval>,
    /// When `true`, blocks even ASM Stage 1 (strict intraday MIS safety default).
    pub block_asm_stage_1: bool,
}

impl ExclusionChecker {
    /// Constructs a new checker from surveillance entries and point-in-time F&O membership intervals.
    #[must_use]
    pub fn new(
        surveillance: Vec<SurveillanceEntry>,
        fo_membership: Vec<FoMembershipInterval>,
    ) -> Self {
        Self {
            surveillance,
            fo_membership,
            block_asm_stage_1: true,
        }
    }

    /// Returns `true` iff `symbol` is an active member of the point-in-time F&O universe on `trade_date`.
    #[must_use]
    pub fn is_active_fo_member(
        &self,
        exchange: RulesExchange,
        symbol: &str,
        trade_date: NaiveDate,
    ) -> bool {
        let ts_ns = ist_date_sec_to_utc_ns(trade_date, 9 * 3_600 + 15 * 60);
        self.fo_membership.iter().any(|m| {
            m.exchange == exchange
                && m.symbol == symbol
                && m.valid_range.contains(ts_ns)
                && m.known_range.contains(ts_ns)
        })
    }

    /// Evaluates point-in-time tradability for an intraday MIS / F&O candidate on `trade_date`.
    ///
    /// Risk-reducing and emergency-flatten exits are ALWAYS allowed even during `FNO_BAN`.
    ///
    /// # Errors
    /// Returns [`ExclusionReason`] if `PCA`, `T2T`, `ASM`, `GSM`, `ESM`, `FNO_BAN`, or
    /// missing point-in-time F&O eligibility blocks this candidate on `trade_date`.
    #[allow(clippy::too_many_arguments)]
    pub fn is_tradable_intraday_mis(
        &self,
        exchange: RulesExchange,
        symbol: &str,
        trade_date: NaiveDate,
        direction: TradeDirection,
        intent: OrderIntent,
        require_fo_membership_for_short: bool,
    ) -> Result<(), ExclusionReason> {
        // Exits and emergency flattens are NEVER blocked by surveillance or F&O ban rules.
        if matches!(
            intent,
            OrderIntent::RiskReducing | OrderIntent::EmergencyFlatten
        ) {
            return Ok(());
        }

        let ymd = date_to_yyyymmdd(trade_date);
        for row in &self.surveillance {
            if row.trading_date_yyyymmdd != ymd || row.exchange != exchange || row.symbol != symbol
            {
                continue;
            }
            match row.flag {
                SurveillanceFlag::Pca => return Err(ExclusionReason::PcaRestricted),
                SurveillanceFlag::T2t => return Err(ExclusionReason::TradeToTrade),
                SurveillanceFlag::Asm1 if self.block_asm_stage_1 => {
                    return Err(ExclusionReason::AsmRestricted);
                }
                SurveillanceFlag::Asm2 => return Err(ExclusionReason::AsmRestricted),
                SurveillanceFlag::Gsm1 | SurveillanceFlag::Gsm2 => {
                    return Err(ExclusionReason::GsmRestricted);
                }
                SurveillanceFlag::Esm1 | SurveillanceFlag::Esm2 => {
                    return Err(ExclusionReason::EsmRestricted);
                }
                SurveillanceFlag::FnoBan => return Err(ExclusionReason::FnoBanActive),
                SurveillanceFlag::Asm1 | SurveillanceFlag::CircuitBand => {}
            }
        }

        if require_fo_membership_for_short
            && direction == TradeDirection::Short
            && !self.is_active_fo_member(exchange, symbol, trade_date)
        {
            return Err(ExclusionReason::NotInPointInTimeFoUniverse);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seeds::fo_eligibility_2021_2026::fo_membership_intervals_2021_2026;

    #[test]
    fn blocks_pca_t2t_asm_gsm_fnoban_and_non_fo_shorts_while_allowing_exits() {
        let day = NaiveDate::from_ymd_opt(2025, 6, 10).expect("day");
        let ymd = date_to_yyyymmdd(day);
        let surv = vec![
            SurveillanceEntry {
                trading_date_yyyymmdd: ymd,
                exchange: RulesExchange::Nse,
                symbol: "PCA_STOCK".to_string(),
                flag: SurveillanceFlag::Pca,
                mwpl_bps: None,
                lower_band_1e4: None,
                upper_band_1e4: None,
            },
            SurveillanceEntry {
                trading_date_yyyymmdd: ymd,
                exchange: RulesExchange::Nse,
                symbol: "T2T_STOCK".to_string(),
                flag: SurveillanceFlag::T2t,
                mwpl_bps: None,
                lower_band_1e4: None,
                upper_band_1e4: None,
            },
            SurveillanceEntry {
                trading_date_yyyymmdd: ymd,
                exchange: RulesExchange::Nse,
                symbol: "ASM_STOCK".to_string(),
                flag: SurveillanceFlag::Asm2,
                mwpl_bps: None,
                lower_band_1e4: None,
                upper_band_1e4: None,
            },
            SurveillanceEntry {
                trading_date_yyyymmdd: ymd,
                exchange: RulesExchange::Nse,
                symbol: "RELIANCE".to_string(),
                flag: SurveillanceFlag::FnoBan,
                mwpl_bps: Some(9_650),
                lower_band_1e4: None,
                upper_band_1e4: None,
            },
        ];

        let checker = ExclusionChecker::new(
            surv,
            fo_membership_intervals_2021_2026().expect("membership"),
        );

        assert_eq!(
            checker.is_tradable_intraday_mis(
                RulesExchange::Nse,
                "PCA_STOCK",
                day,
                TradeDirection::Long,
                OrderIntent::Opening,
                true
            ),
            Err(ExclusionReason::PcaRestricted)
        );
        assert_eq!(
            checker.is_tradable_intraday_mis(
                RulesExchange::Nse,
                "T2T_STOCK",
                day,
                TradeDirection::Long,
                OrderIntent::Opening,
                true
            ),
            Err(ExclusionReason::TradeToTrade)
        );
        assert_eq!(
            checker.is_tradable_intraday_mis(
                RulesExchange::Nse,
                "ASM_STOCK",
                day,
                TradeDirection::Long,
                OrderIntent::Opening,
                true
            ),
            Err(ExclusionReason::AsmRestricted)
        );
        // F&O ban blocks new opening but allows RiskReducing & EmergencyFlatten
        assert_eq!(
            checker.is_tradable_intraday_mis(
                RulesExchange::Nse,
                "RELIANCE",
                day,
                TradeDirection::Short,
                OrderIntent::Opening,
                true
            ),
            Err(ExclusionReason::FnoBanActive)
        );
        assert!(
            checker
                .is_tradable_intraday_mis(
                    RulesExchange::Nse,
                    "RELIANCE",
                    day,
                    TradeDirection::Short,
                    OrderIntent::RiskReducing,
                    true
                )
                .is_ok()
        );

        // Point-in-time F&O universe check eliminates survivorship bias:
        // HDFC was tradable on 2023-06-01, NOT tradable after 2023-07-13 merger.
        let pre_merger = NaiveDate::from_ymd_opt(2023, 6, 1).expect("d");
        let post_merger = NaiveDate::from_ymd_opt(2023, 8, 1).expect("d");
        assert!(
            checker
                .is_tradable_intraday_mis(
                    RulesExchange::Nse,
                    "HDFC",
                    pre_merger,
                    TradeDirection::Short,
                    OrderIntent::Opening,
                    true
                )
                .is_ok()
        );
        assert_eq!(
            checker.is_tradable_intraday_mis(
                RulesExchange::Nse,
                "HDFC",
                post_merger,
                TradeDirection::Short,
                OrderIntent::Opening,
                true
            ),
            Err(ExclusionReason::NotInPointInTimeFoUniverse)
        );
    }
}
