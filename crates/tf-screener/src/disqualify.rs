//! C22 hard disqualifier engine (`tf-p1-f10-t2`, `#![forbid(unsafe_code)]`, pure integer math).
//!
//! Rejects instruments failing C10 surveillance bans (`ASM`/`GSM`/`ESM`/`T2T`/`FNO_BAN`/
//! `MWPL >= 95%`), lot-margin feasibility against C16 capital caps, or liquidity/spread/depth
//! floors, while preserving [`DisqualifyAction::FreezeOpenOnly`] for already-pinned open
//! positions so exits are never blocked when a symbol enters a surveillance ban.

use serde::{Deserialize, Serialize};
use tf_core::Paise;
use tf_core::instrument::InstrumentKey;
use tf_rules::lookup::{SurveillanceEntry, SurveillanceFlag};

/// Hard disqualification reasons emitted by [`evaluate_disqualification`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DisqualifyReason {
    /// Active C10 surveillance restriction (`ASM`, `GSM`, `ESM`, `T2T`, `FNO_BAN`, or `MWPL >= 95%`).
    SurveillanceBan,
    /// Single-lot initial margin exceeds the C16 single-trade capital envelope.
    LotMarginInfeasible,
    /// 20-day average daily turnover below configured paise floor.
    AdvTurnoverBelowFloor,
    /// Median top-of-book spread exceeds maximum basis-point threshold.
    WideMedianSpreadBps,
    /// Median top-5 depth liquidity below configured paise floor.
    ShallowTop5Depth,
    /// Master metadata stale or zero traded volume over lookback window.
    StaleMasterOrZeroVolume,
}

/// Decision emitted by the hard disqualifier engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisqualifyAction {
    /// Instrument passed every hard gate and is eligible for 7-factor scoring.
    Eligible,
    /// Instrument failed a hard gate and must not receive Tier A/B discovery budget.
    Disqualified(DisqualifyReason),
    /// Instrument entered a surveillance ban while carrying an active open position:
    /// keep market-data subscription alive for exits only and forbid fresh entries.
    FreezeOpenOnly(DisqualifyReason),
}

/// Hard-gate configuration thresholds (strictly integer paise and bps — zero floating point).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisqualifierConfig {
    /// Maximum single-lot margin allowed (paise).
    pub max_single_trade_margin_paise: Paise,
    /// Minimum 20-day average daily turnover (paise).
    pub min_adv_turnover_paise: Paise,
    /// Maximum acceptable median spread in integer bps.
    pub max_median_spread_bps: u32,
    /// Minimum acceptable top-5 displayed depth value (paise).
    pub min_top5_depth_paise: Paise,
    /// MWPL hard ban cutoff in basis points (default `9_500` = `95%`).
    pub max_mwpl_bps: u16,
}

impl Default for DisqualifierConfig {
    fn default() -> Self {
        Self {
            max_single_trade_margin_paise: Paise(25_000_000), // ₹2.5L
            min_adv_turnover_paise: Paise(1_000_000_000),     // ₹1 Cr
            max_median_spread_bps: 35,
            min_top5_depth_paise: Paise(50_000_000), // ₹5L
            max_mwpl_bps: 9_500,
        }
    }
}

/// Per-instrument screening inputs evaluated by [`evaluate_disqualification`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisqualifierInput {
    /// Instrument key.
    pub instrument_key: InstrumentKey,
    /// Active C10 surveillance flags at `as_of_ts_ns`.
    pub surveillance_entries: Vec<SurveillanceEntry>,
    /// Current MWPL utilization in integer bps (`0..=10_000`).
    pub mwpl_bps: u16,
    /// Estimated 1-lot initial margin requirement (paise).
    pub one_lot_margin_paise: Paise,
    /// 20-day average daily turnover (paise).
    pub adv_turnover_paise: Paise,
    /// 20-day median top-of-book spread in integer bps.
    pub median_spread_bps: u32,
    /// 20-day median top-5 book depth value (paise).
    pub median_top5_depth_paise: Paise,
    /// Cumulative 20-day traded volume.
    pub lookback_volume: u64,
    /// `true` iff broker instrument master for this symbol is stale.
    pub master_stale: bool,
    /// `true` iff an active open live/paper position currently pins this symbol.
    pub has_open_position: bool,
}

fn has_blocking_surveillance(entries: &[SurveillanceEntry]) -> bool {
    entries.iter().any(|e| {
        matches!(
            e.flag,
            SurveillanceFlag::Asm1
                | SurveillanceFlag::Asm2
                | SurveillanceFlag::Gsm1
                | SurveillanceFlag::Gsm2
                | SurveillanceFlag::Esm1
                | SurveillanceFlag::Esm2
                | SurveillanceFlag::Pca
                | SurveillanceFlag::T2t
                | SurveillanceFlag::FnoBan
        )
    })
}

/// Evaluate all C22 hard disqualifier gates using pure integer arithmetic.
#[must_use]
pub fn evaluate_disqualification(
    input: &DisqualifierInput,
    cfg: &DisqualifierConfig,
) -> DisqualifyAction {
    if has_blocking_surveillance(&input.surveillance_entries) || input.mwpl_bps >= cfg.max_mwpl_bps
    {
        return if input.has_open_position {
            DisqualifyAction::FreezeOpenOnly(DisqualifyReason::SurveillanceBan)
        } else {
            DisqualifyAction::Disqualified(DisqualifyReason::SurveillanceBan)
        };
    }

    if input.master_stale || input.lookback_volume == 0 {
        return DisqualifyAction::Disqualified(DisqualifyReason::StaleMasterOrZeroVolume);
    }

    if input.one_lot_margin_paise.0 > cfg.max_single_trade_margin_paise.0 {
        return DisqualifyAction::Disqualified(DisqualifyReason::LotMarginInfeasible);
    }

    if input.adv_turnover_paise.0 < cfg.min_adv_turnover_paise.0 {
        return DisqualifyAction::Disqualified(DisqualifyReason::AdvTurnoverBelowFloor);
    }

    if input.median_spread_bps > cfg.max_median_spread_bps {
        return DisqualifyAction::Disqualified(DisqualifyReason::WideMedianSpreadBps);
    }

    if input.median_top5_depth_paise.0 < cfg.min_top5_depth_paise.0 {
        return DisqualifyAction::Disqualified(DisqualifyReason::ShallowTop5Depth);
    }

    DisqualifyAction::Eligible
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_rules::RulesExchange;

    fn base_input() -> DisqualifierInput {
        DisqualifierInput {
            instrument_key: InstrumentKey(101),
            surveillance_entries: Vec::new(),
            mwpl_bps: 4_000,
            one_lot_margin_paise: Paise(12_000_000),
            adv_turnover_paise: Paise(5_000_000_000),
            median_spread_bps: 8,
            median_top5_depth_paise: Paise(150_000_000),
            lookback_volume: 1_500_000,
            master_stale: false,
            has_open_position: false,
        }
    }

    fn ban_entry(flag: SurveillanceFlag) -> SurveillanceEntry {
        SurveillanceEntry {
            trading_date_yyyymmdd: 20261230,
            exchange: RulesExchange::Nse,
            symbol: "SAIL".to_string(),
            flag,
            mwpl_bps: Some(9_600),
            lower_band_1e4: None,
            upper_band_1e4: None,
        }
    }

    #[test]
    fn covers_every_disqualify_reason_and_pinned_freeze_open_only() {
        let cfg = DisqualifierConfig::default();
        assert_eq!(
            evaluate_disqualification(&base_input(), &cfg),
            DisqualifyAction::Eligible
        );

        // Surveillance ban without open position -> Disqualified; WITH open position -> FreezeOpenOnly!
        let mut banned = base_input();
        banned
            .surveillance_entries
            .push(ban_entry(SurveillanceFlag::FnoBan));
        assert_eq!(
            evaluate_disqualification(&banned, &cfg),
            DisqualifyAction::Disqualified(DisqualifyReason::SurveillanceBan)
        );
        banned.has_open_position = true;
        assert_eq!(
            evaluate_disqualification(&banned, &cfg),
            DisqualifyAction::FreezeOpenOnly(DisqualifyReason::SurveillanceBan)
        );

        // MWPL >= 95%
        let mut mwpl = base_input();
        mwpl.mwpl_bps = 9_600;
        assert_eq!(
            evaluate_disqualification(&mwpl, &cfg),
            DisqualifyAction::Disqualified(DisqualifyReason::SurveillanceBan)
        );

        // Lot margin infeasible
        let mut margin = base_input();
        margin.one_lot_margin_paise = Paise(30_000_000);
        assert_eq!(
            evaluate_disqualification(&margin, &cfg),
            DisqualifyAction::Disqualified(DisqualifyReason::LotMarginInfeasible)
        );

        // Low ADV turnover
        let mut adv = base_input();
        adv.adv_turnover_paise = Paise(500_000_000);
        assert_eq!(
            evaluate_disqualification(&adv, &cfg),
            DisqualifyAction::Disqualified(DisqualifyReason::AdvTurnoverBelowFloor)
        );

        // Wide spread
        let mut spread = base_input();
        spread.median_spread_bps = 45;
        assert_eq!(
            evaluate_disqualification(&spread, &cfg),
            DisqualifyAction::Disqualified(DisqualifyReason::WideMedianSpreadBps)
        );

        // Shallow depth
        let mut depth = base_input();
        depth.median_top5_depth_paise = Paise(10_000_000);
        assert_eq!(
            evaluate_disqualification(&depth, &cfg),
            DisqualifyAction::Disqualified(DisqualifyReason::ShallowTop5Depth)
        );

        // Stale master or zero volume
        let mut stale = base_input();
        stale.master_stale = true;
        assert_eq!(
            evaluate_disqualification(&stale, &cfg),
            DisqualifyAction::Disqualified(DisqualifyReason::StaleMasterOrZeroVolume)
        );
    }
}
