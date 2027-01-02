//! Screener hard disqualifier engine (`tf-p1-f10-t2`, `#![forbid(unsafe_code)]`, pure integer math).
//!
//! Rejects instruments failing market rules surveillance bans (`ASM`/`GSM`/`ESM`/`T2T`/`FNO_BAN`/
//! `MWPL >= 95%`), lot-margin feasibility against policy engine capital caps, or liquidity/spread/depth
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
    /// Active market rules surveillance restriction (`ASM`, `GSM`, `ESM`, `T2T`, `FNO_BAN`, or `MWPL >= 95%`).
    SurveillanceBan,
    /// Single-lot initial margin exceeds the policy engine single-trade capital envelope.
    LotMarginInfeasible,
    /// 20-day average daily turnover below configured paise floor.
    AdvTurnoverBelowFloor,
    /// Median top-of-book spread exceeds maximum basis-point threshold.
    WideMedianSpreadBps,
    /// Median top-5 depth liquidity below configured paise floor.
    ShallowTop5Depth,
    /// Master metadata stale or zero traded volume over lookback window.
    StaleMasterOrZeroVolume,
    /// Periodic Call Auction (PCA) permanent exclusion.
    PcaRestricted,
    /// Trade-to-Trade (BE/T2T) segment — intraday MIS illegal.
    T2tSegment,
    /// Additional Surveillance Measure (Stage I–IV) active.
    AsmStageActive,
    /// Graded Surveillance Measure active.
    GsmActive,
    /// Enhanced Surveillance Measure active.
    EsmActive,
    /// MCX agricultural contract permanent exclusion (early close & thin liquidity).
    McxAgriExcluded,
    /// Chronic F&O MWPL ban (`>= 3` ban days in trailing 60 trading days).
    ChronicMwplBan60d,
    /// Unresolved corporate action adjustment gap (split/bonus/demerger/rename).
    UnresolvedCorpActionGap,
    /// Insufficient trading history (fewer than `min_history_days`).
    InsufficientHistory,
    /// Explicit solo-operator manual exclusion (`MANUAL_EXCLUDE`).
    ManualExclude,
}

/// Returns `true` for regulatory, eligibility, margin, liquidity, or corporate-action
/// disqualifiers that an operator pin (`OPERATOR_PIN`) may NEVER override.
#[must_use]
pub const fn is_hard_non_overridable(reason: DisqualifyReason) -> bool {
    !matches!(reason, DisqualifyReason::ManualExclude)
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
    /// Maximum allowed F&O MWPL ban days in trailing 60 trading days (default `3`).
    pub max_chronic_mwpl_ban_days_60d: u8,
    /// Minimum trailing trading history days required (default `10`).
    pub min_history_days: u16,
}

impl Default for DisqualifierConfig {
    fn default() -> Self {
        Self {
            max_single_trade_margin_paise: Paise(25_000_000), // ₹2.5L
            min_adv_turnover_paise: Paise(1_000_000_000),     // ₹1 Cr
            max_median_spread_bps: 35,
            min_top5_depth_paise: Paise(50_000_000), // ₹5L
            max_mwpl_bps: 9_500,
            max_chronic_mwpl_ban_days_60d: 3,
            min_history_days: 10,
        }
    }
}

impl DisqualifierConfig {
    /// Canonical disqualifier preset for NSE/BSE Cash Equity (`EQ`):
    /// `₹50 Cr` turnover floor, `15 bps` median spread ceiling, `35%` of `deployable_cap_paise`.
    #[must_use]
    pub const fn for_segment_eq(deployable_cap_paise: i64) -> Self {
        let cap = (deployable_cap_paise as i128 * 3_500) / 10_000;
        Self {
            max_single_trade_margin_paise: Paise(cap as i64),
            min_adv_turnover_paise: Paise(50_000_000_000), // ₹50 Cr
            max_median_spread_bps: 15,
            min_top5_depth_paise: Paise(25_000_000), // ₹2.5L (5× ₹50k target lot)
            max_mwpl_bps: 9_500,
            max_chronic_mwpl_ban_days_60d: 3,
            min_history_days: 10,
        }
    }

    /// Canonical disqualifier preset for Index/Stock F&O:
    /// `₹250 Cr` turnover floor, `80 bps` ATM option spread ceiling, `35%` of `deployable_cap_paise`.
    #[must_use]
    pub const fn for_segment_fno(deployable_cap_paise: i64) -> Self {
        let cap = (deployable_cap_paise as i128 * 3_500) / 10_000;
        Self {
            max_single_trade_margin_paise: Paise(cap as i64),
            min_adv_turnover_paise: Paise(250_000_000_000), // ₹250 Cr
            max_median_spread_bps: 80,
            min_top5_depth_paise: Paise(50_000_000),
            max_mwpl_bps: 9_500,
            max_chronic_mwpl_ban_days_60d: 3,
            min_history_days: 10,
        }
    }

    /// Canonical disqualifier preset for MCX Non-Agri Commodities:
    /// `₹150 Cr` turnover floor, `15 bps` futures spread ceiling, `35%` of `deployable_cap_paise`.
    #[must_use]
    pub const fn for_segment_mcx(deployable_cap_paise: i64) -> Self {
        let cap = (deployable_cap_paise as i128 * 3_500) / 10_000;
        Self {
            max_single_trade_margin_paise: Paise(cap as i64),
            min_adv_turnover_paise: Paise(150_000_000_000), // ₹150 Cr
            max_median_spread_bps: 15,
            min_top5_depth_paise: Paise(50_000_000),
            max_mwpl_bps: 9_500,
            max_chronic_mwpl_ban_days_60d: 3,
            min_history_days: 10,
        }
    }
}

/// Per-instrument screening inputs evaluated by [`evaluate_disqualification`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisqualifierInput {
    /// Instrument key.
    pub instrument_key: InstrumentKey,
    /// Active market rules surveillance flags at `as_of_ts_ns`.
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

/// Evaluate all screener hard disqualifier gates using pure integer arithmetic.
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

/// Extended screener disqualifier input covering permanent `PCA`/`T2T`/`ASM`/`GSM`/`ESM`/
/// `MCX_AGRI` exclusions, chronic 60-day MWPL bans, unresolved corporate actions, history length,
/// manual excludes, and all `RACE-20` active-risk lock flags.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FullDisqualifierInput {
    /// Base screening input (surveillance flags, MWPL, margin, turnover, spread, depth, volume).
    pub base: DisqualifierInput,
    /// `true` iff contract is an MCX agricultural commodity (permanently excluded).
    pub is_mcx_agri: bool,
    /// Number of MWPL F&O ban days observed in trailing 60 trading days.
    pub mwpl_ban_days_60d: u8,
    /// `true` iff an unverified corporate action adjustment gap exists.
    pub unresolved_corp_action_gap: bool,
    /// Trailing trading sessions of verified Silver history available.
    pub history_days: u16,
    /// `true` iff operator explicitly excluded this symbol (`MANUAL_EXCLUDE`).
    pub manual_excluded: bool,
    /// `true` iff an active live certificate pins this symbol.
    pub has_active_cert: bool,
    /// `true` iff an active alpha loop paper-shadow slot pins this symbol.
    pub has_paper_shadow: bool,
    /// `true` iff an open pending approval order holds a lock on this symbol.
    pub has_pending_approval: bool,
}

impl FullDisqualifierInput {
    fn has_active_risk_lock(&self) -> bool {
        self.base.has_open_position
            || self.has_active_cert
            || self.has_paper_shadow
            || self.has_pending_approval
    }
}

fn specific_surveillance_reason(entries: &[SurveillanceEntry]) -> Option<DisqualifyReason> {
    for e in entries {
        match e.flag {
            SurveillanceFlag::Pca => return Some(DisqualifyReason::PcaRestricted),
            SurveillanceFlag::T2t => return Some(DisqualifyReason::T2tSegment),
            SurveillanceFlag::Asm1 | SurveillanceFlag::Asm2 => {
                return Some(DisqualifyReason::AsmStageActive);
            }
            SurveillanceFlag::Gsm1 | SurveillanceFlag::Gsm2 => {
                return Some(DisqualifyReason::GsmActive);
            }
            SurveillanceFlag::Esm1 | SurveillanceFlag::Esm2 => {
                return Some(DisqualifyReason::EsmActive);
            }
            SurveillanceFlag::FnoBan => return Some(DisqualifyReason::SurveillanceBan),
            SurveillanceFlag::CircuitBand => {}
        }
    }
    None
}

/// Evaluate all hard disqualifier gates with specific reason codes and `RACE-20`
/// `FreezeOpenOnly` preservation whenever active risk or a pending approval holds a lock.
#[must_use]
pub fn evaluate_full_disqualification(
    input: &FullDisqualifierInput,
    cfg: &DisqualifierConfig,
) -> DisqualifyAction {
    let locked = input.has_active_risk_lock();
    let protect_if_locked = |reason: DisqualifyReason| {
        if locked {
            DisqualifyAction::FreezeOpenOnly(reason)
        } else {
            DisqualifyAction::Disqualified(reason)
        }
    };

    if input.is_mcx_agri {
        return protect_if_locked(DisqualifyReason::McxAgriExcluded);
    }
    if let Some(reason) = specific_surveillance_reason(&input.base.surveillance_entries) {
        return protect_if_locked(reason);
    }
    if input.mwpl_ban_days_60d >= cfg.max_chronic_mwpl_ban_days_60d {
        return protect_if_locked(DisqualifyReason::ChronicMwplBan60d);
    }
    if input.base.mwpl_bps >= cfg.max_mwpl_bps {
        return protect_if_locked(DisqualifyReason::SurveillanceBan);
    }
    if input.manual_excluded {
        return protect_if_locked(DisqualifyReason::ManualExclude);
    }
    if input.unresolved_corp_action_gap {
        return protect_if_locked(DisqualifyReason::UnresolvedCorpActionGap);
    }
    if input.history_days < cfg.min_history_days {
        return DisqualifyAction::Disqualified(DisqualifyReason::InsufficientHistory);
    }
    if input.base.master_stale || input.base.lookback_volume == 0 {
        return DisqualifyAction::Disqualified(DisqualifyReason::StaleMasterOrZeroVolume);
    }
    if input.base.one_lot_margin_paise.0 > cfg.max_single_trade_margin_paise.0 {
        return DisqualifyAction::Disqualified(DisqualifyReason::LotMarginInfeasible);
    }
    if input.base.adv_turnover_paise.0 < cfg.min_adv_turnover_paise.0 {
        return DisqualifyAction::Disqualified(DisqualifyReason::AdvTurnoverBelowFloor);
    }
    if input.base.median_spread_bps > cfg.max_median_spread_bps {
        return DisqualifyAction::Disqualified(DisqualifyReason::WideMedianSpreadBps);
    }
    if input.base.median_top5_depth_paise.0 < cfg.min_top5_depth_paise.0 {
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

    #[test]
    fn full_disqualification_checks_all_gates_and_segment_presets() {
        let deployable_cap_paise = 250_000_000_i64; // ₹25,00,000
        let eq_cfg = DisqualifierConfig::for_segment_eq(deployable_cap_paise);
        assert_eq!(eq_cfg.max_single_trade_margin_paise, Paise(87_500_000)); // ₹8.75L (35%)
        assert_eq!(eq_cfg.min_adv_turnover_paise, Paise(50_000_000_000)); // ₹50 Cr
        assert_eq!(eq_cfg.max_median_spread_bps, 15);

        let fno_cfg = DisqualifierConfig::for_segment_fno(deployable_cap_paise);
        assert_eq!(fno_cfg.min_adv_turnover_paise, Paise(250_000_000_000)); // ₹250 Cr
        assert_eq!(fno_cfg.max_median_spread_bps, 80);

        let mcx_cfg = DisqualifierConfig::for_segment_mcx(deployable_cap_paise);
        assert_eq!(mcx_cfg.min_adv_turnover_paise, Paise(150_000_000_000)); // ₹150 Cr
        assert_eq!(mcx_cfg.max_median_spread_bps, 15);

        let mut clean = FullDisqualifierInput {
            base: base_input(),
            is_mcx_agri: false,
            mwpl_ban_days_60d: 0,
            unresolved_corp_action_gap: false,
            history_days: 20,
            manual_excluded: false,
            has_active_cert: false,
            has_paper_shadow: false,
            has_pending_approval: false,
        };
        clean.base.adv_turnover_paise = Paise(100_000_000_000);
        assert_eq!(
            evaluate_full_disqualification(&clean, &eq_cfg),
            DisqualifyAction::Eligible
        );

        // PCA, T2T, ASM, GSM, ESM, MCX Agri, Chronic MWPL, Corp Action, History, Manual Exclude
        let mut pca = clean.clone();
        pca.base
            .surveillance_entries
            .push(ban_entry(SurveillanceFlag::Pca));
        assert_eq!(
            evaluate_full_disqualification(&pca, &eq_cfg),
            DisqualifyAction::Disqualified(DisqualifyReason::PcaRestricted)
        );
        assert!(is_hard_non_overridable(DisqualifyReason::PcaRestricted));

        let mut t2t = clean.clone();
        t2t.base
            .surveillance_entries
            .push(ban_entry(SurveillanceFlag::T2t));
        assert_eq!(
            evaluate_full_disqualification(&t2t, &eq_cfg),
            DisqualifyAction::Disqualified(DisqualifyReason::T2tSegment)
        );

        let mut asm = clean.clone();
        asm.base
            .surveillance_entries
            .push(ban_entry(SurveillanceFlag::Asm2));
        asm.has_pending_approval = true;
        assert_eq!(
            evaluate_full_disqualification(&asm, &eq_cfg),
            DisqualifyAction::FreezeOpenOnly(DisqualifyReason::AsmStageActive)
        );

        let mut agri = clean.clone();
        agri.is_mcx_agri = true;
        assert_eq!(
            evaluate_full_disqualification(&agri, &mcx_cfg),
            DisqualifyAction::Disqualified(DisqualifyReason::McxAgriExcluded)
        );

        let mut chronic = clean.clone();
        chronic.mwpl_ban_days_60d = 3;
        assert_eq!(
            evaluate_full_disqualification(&chronic, &fno_cfg),
            DisqualifyAction::Disqualified(DisqualifyReason::ChronicMwplBan60d)
        );

        let mut corp = clean.clone();
        corp.unresolved_corp_action_gap = true;
        assert_eq!(
            evaluate_full_disqualification(&corp, &eq_cfg),
            DisqualifyAction::Disqualified(DisqualifyReason::UnresolvedCorpActionGap)
        );

        let mut hist = clean.clone();
        hist.history_days = 5;
        assert_eq!(
            evaluate_full_disqualification(&hist, &eq_cfg),
            DisqualifyAction::Disqualified(DisqualifyReason::InsufficientHistory)
        );

        let mut manual = clean;
        manual.manual_excluded = true;
        assert_eq!(
            evaluate_full_disqualification(&manual, &eq_cfg),
            DisqualifyAction::Disqualified(DisqualifyReason::ManualExclude)
        );
        assert!(!is_hard_non_overridable(DisqualifyReason::ManualExclude));
    }
}
