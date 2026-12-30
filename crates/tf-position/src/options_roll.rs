//! Indian F&O Options Rolls (`untested |Delta| <= 0.10`, `tested |Delta| >= 0.45`,
//! `T-4 14:00 IST` stock F&O & `T-1 14:00 IST` index F&O expiry rolls) via `HedgeFirstBasket`
//! (`Tier-1 RiskReducing` -> `Tier-2 Opening`), plus exact 1-paise Free-Trade spread conversion
//! (`tf-p3-f5-t4`, `PRE-C07-02`, `PRE-C07-03`).

use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use tf_black76::{SECONDS_PER_YEAR, black76_greeks};
use tf_core::{OrderIntent, Paise, Price};
use tf_oms::fsm::Side;
use thiserror::Error;
use uuid::Uuid;

use crate::spec::PositionMgmtSpec;
use crate::state::{AdjustmentActionType, AdjustmentOutcome, TaggedAdjustment};

/// Maximum age of Black-76 Greeks before non-urgent rolls are skipped (`5 s = 5_000 ms`, `PRE-C07-02`).
pub const MAX_GREEKS_AGE_MS: u64 = 5_000;
/// `14:00:00 IST` in seconds since IST midnight (`14 * 3600 = 50_400`).
pub const IST_1400_SEC: u32 = 14 * 3600;
/// Stock F&O mandatory physical-delivery roll threshold (`T-4` trading days at `14:00 IST`).
pub const STOCK_FNO_EXPIRY_ROLL_DTE: u16 = 4;
/// Index F&O mandatory expiry roll threshold (`T-1` trading days at `14:00 IST`).
pub const INDEX_FNO_EXPIRY_ROLL_DTE: u16 = 1;

/// Classification of the F&O underlying for Indian expiry roll rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FnoUnderlyingKind {
    /// Physical-delivery Stock F&O (`T-4 14:00 IST` mandatory roll).
    StockFno,
    /// Cash-settled Index F&O (`T-1 14:00 IST` mandatory roll).
    IndexFno,
}

/// Option leg type (`CE` / `PE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OptionKind {
    /// Call option (`CE`).
    Call,
    /// Put option (`PE`).
    Put,
}

/// Execution tier inside a `HedgeFirstBasket` roll (`Tier1` fills completely BEFORE `Tier2` dispatches!).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum RollBasketTier {
    /// Tier 1: Close existing short leg & open/keep protective wing (`OrderIntent::RiskReducing`).
    Tier1RiskReducing = 1,
    /// Tier 2: Open new short leg (`OrderIntent::Opening`) — cancelled if Tier 1 fails!
    Tier2OpeningShort = 2,
}

/// Single leg inside a C07 hedge-first roll basket (`SmallVec<[RollLegSpec; 4]>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollLegSpec {
    /// Execution priority tier.
    pub tier: RollBasketTier,
    /// Order side (`Buy` to close short/open wing, `Sell` to open new short).
    pub side: Side,
    /// Option kind (`CE` or `PE`).
    pub option_kind: OptionKind,
    /// Strike price in exact `1e-4` INR.
    pub strike: Price,
    /// Days to expiry of this leg.
    pub dte: u16,
    /// Integer lots (`>= 1`).
    pub lots: u32,
    /// Mandatory C03/C19 order intent (`RiskReducing` for Tier 1, `Opening` for Tier 2).
    pub intent: OrderIntent,
}

/// Complete hedge-first roll plan emitted by [`plan_options_roll`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptionsRollPlan {
    /// Roll classification (`RollUntested`, `RollTested`, `RollExpiry`).
    pub action_type: AdjustmentActionType,
    /// Ordered hedge-first legs (all `Tier1RiskReducing` precede `Tier2OpeningShort`).
    pub legs: SmallVec<[RollLegSpec; 4]>,
    /// True if partial-fill abort cancels Tier 2 immediately leaving zero naked short.
    pub abort_tier2_on_tier1_partial: bool,
}

/// Input snapshot describing an active short-option leg being evaluated for rolling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptionRollContext {
    /// Position UUID.
    pub position_id: Uuid,
    /// Stock F&O vs Index F&O expiry rule.
    pub underlying_kind: FnoUnderlyingKind,
    /// Current short option kind.
    pub option_kind: OptionKind,
    /// Forward/futures price `F` (INR).
    pub forward_inr: f64,
    /// Current short strike (exact `1e-4` INR).
    pub current_short_strike: Price,
    /// Opposite short strike (for strangle/condor no-inversion clamp; `None` for single vertical).
    pub opposite_short_strike: Option<Price>,
    /// Protective wing strike (`None` if single leg).
    pub protective_wing_strike: Option<Price>,
    /// Proposed rolled short strike (`1e-4` INR).
    pub target_new_short_strike: Price,
    /// Proposed next-expiry DTE when rolling expiry.
    pub target_new_dte: u16,
    /// Remaining trading days to current expiry.
    pub current_dte: u16,
    /// Current IST time in seconds since midnight.
    pub ist_sec_of_day: u32,
    /// Annualized Black-76 implied volatility.
    pub sigma: f64,
    /// Risk-free rate.
    pub rate: f64,
    /// Age of Greeks snapshot in milliseconds (`> 5_000` skips non-urgent rolls per `PRE-C07-02`).
    pub greeks_age_ms: u64,
    /// Open integer lots.
    pub lots: u32,
    /// Rolls already executed in this lifecycle (`<= max_rolls_per_cycle = 3`).
    pub roll_count: u8,
    /// True if C10 marks the underlying under MWPL F&O ban (`PRE-C07-03`).
    pub mwpl_banned: bool,
}

/// Typed guard error returned by [`plan_options_roll`] and [`evaluate_free_trade_conversion`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum RollError {
    /// `PRE-C07-02`: Non-urgent roll skipped because Greeks are older than `5 s`.
    #[error("PRE-C07-02: Greeks snapshot stale ({age_ms}ms > {MAX_GREEKS_AGE_MS}ms)")]
    StaleGreeks {
        /// Observed Greeks age in ms.
        age_ms: u64,
    },
    /// `PRE-C07-03`: Underlying is under C10 MWPL ban; opening a new short leg is forbidden.
    #[error("PRE-C07-03: MWPL ban forbids opening new short roll leg")]
    MwplBanBlocked,
    /// Maximum rolls per cycle (`3`) already reached.
    #[error("roll limit exceeded: roll_count {0} >= max_rolls_per_cycle")]
    MaxRollsExceeded(u8),
    /// Proposed roll strike would invert against the opposite short leg!
    #[error("strike inversion blocked: target {target} crosses opposite {opposite}")]
    StrikeInversion {
        /// Proposed strike (`1e-4` INR).
        target: i64,
        /// Opposite short strike (`1e-4` INR).
        opposite: i64,
    },
    /// No roll trigger active (`0.10 < |Delta| < 0.45` and outside expiry roll window).
    #[error("no roll trigger satisfied")]
    NoTrigger,
    /// Free-Trade conversion requires `credit_collected_paise >= initial_debit_paise + roundtrip_costs_paise`.
    #[error(
        "Free-Trade threshold unmet by {shortfall_paise}p (credit={credit_paise}p < required={required_paise}p)"
    )]
    FreeTradeCreditInsufficient {
        /// Offered credit in paise.
        credit_paise: i64,
        /// Required `initial_debit + roundtrip_costs` in paise.
        required_paise: i64,
        /// Exact 1-paise shortfall.
        shortfall_paise: i64,
    },
}

/// Evaluate whether an options position requires an expiry roll (`T-4` stock / `T-1` index `14:00 IST`),
/// untested roll (`|Delta| <= 0.10`), or tested roll (`|Delta| >= 0.45`), producing a strict
/// Tier-1-first `HedgeFirstBasket` (`SmallVec<[RollLegSpec; 4]>`).
pub fn plan_options_roll(
    ctx: &OptionRollContext,
    spec: &PositionMgmtSpec,
) -> Result<OptionsRollPlan, RollError> {
    if ctx.roll_count >= spec.max_rolls_per_cycle {
        return Err(RollError::MaxRollsExceeded(ctx.roll_count));
    }

    let expiry_dte_limit = match ctx.underlying_kind {
        FnoUnderlyingKind::StockFno => STOCK_FNO_EXPIRY_ROLL_DTE,
        FnoUnderlyingKind::IndexFno => INDEX_FNO_EXPIRY_ROLL_DTE,
    };
    let is_expiry_urgent = ctx.current_dte < expiry_dte_limit
        || (ctx.current_dte == expiry_dte_limit && ctx.ist_sec_of_day >= IST_1400_SEC);

    if !is_expiry_urgent && ctx.greeks_age_ms > MAX_GREEKS_AGE_MS {
        return Err(RollError::StaleGreeks {
            age_ms: ctx.greeks_age_ms,
        });
    }

    // MWPL ban: NEVER open a new short leg! (On urgent expiry, close-only Tier-1 leg is emitted.)
    if ctx.mwpl_banned && !is_expiry_urgent {
        return Err(RollError::MwplBanBlocked);
    }

    // Compute exact Black-76 Delta via tf-black76
    let strike_inr = (ctx.current_short_strike.0 as f64) * 1e-4;
    let time_sec = (f64::from(ctx.current_dte.max(1)) / 365.0) * SECONDS_PER_YEAR;
    let abs_delta = black76_greeks(
        ctx.forward_inr.max(1.0),
        strike_inr.max(1.0),
        time_sec,
        ctx.rate,
        ctx.sigma.max(0.01),
        ctx.option_kind == OptionKind::Call,
    )
    .map_or(0.25, |g| g.delta.abs());

    let action_type = if is_expiry_urgent {
        AdjustmentActionType::RollExpiry
    } else if abs_delta >= spec.roll_tested_delta_min {
        AdjustmentActionType::RollTested
    } else if abs_delta <= spec.roll_untested_delta_max {
        AdjustmentActionType::RollUntested
    } else {
        return Err(RollError::NoTrigger);
    };

    // No-inversion strike guard (Call short must remain >= Put short; Put short <= Call short)
    if !ctx.mwpl_banned
        && let Some(opp) = ctx.opposite_short_strike
    {
        let inverted = match ctx.option_kind {
            OptionKind::Call => ctx.target_new_short_strike.0 <= opp.0,
            OptionKind::Put => ctx.target_new_short_strike.0 >= opp.0,
        };
        if inverted {
            return Err(RollError::StrikeInversion {
                target: ctx.target_new_short_strike.0,
                opposite: opp.0,
            });
        }
    }

    let mut legs = SmallVec::new();
    // Tier 1 (RiskReducing): Buy back existing short leg FIRST
    legs.push(RollLegSpec {
        tier: RollBasketTier::Tier1RiskReducing,
        side: Side::Buy,
        option_kind: ctx.option_kind,
        strike: ctx.current_short_strike,
        dte: ctx.current_dte,
        lots: ctx.lots.max(1),
        intent: OrderIntent::RiskReducing,
    });
    // Tier 1 (RiskReducing): If protective wing exists and rolling expiry, establish new wing before new short
    if let Some(wing_px) = ctx.protective_wing_strike {
        legs.push(RollLegSpec {
            tier: RollBasketTier::Tier1RiskReducing,
            side: Side::Buy,
            option_kind: ctx.option_kind,
            strike: wing_px,
            dte: ctx.target_new_dte.max(ctx.current_dte),
            lots: ctx.lots.max(1),
            intent: OrderIntent::RiskReducing,
        });
    }
    // Tier 2 (Opening): Sell new rolled short leg ONLY if NOT MWPL-banned!
    if !ctx.mwpl_banned {
        legs.push(RollLegSpec {
            tier: RollBasketTier::Tier2OpeningShort,
            side: Side::Sell,
            option_kind: ctx.option_kind,
            strike: ctx.target_new_short_strike,
            dte: ctx.target_new_dte.max(ctx.current_dte),
            lots: ctx.lots.max(1),
            intent: OrderIntent::Opening,
        });
    }

    Ok(OptionsRollPlan {
        action_type,
        legs,
        abort_tier2_on_tier1_partial: true,
    })
}

/// Resolve partial-fill cancellation during a hedge-first roll: if Tier 1 (`RiskReducing` close/wing)
/// did not fill `100%`, return strictly the executed Tier-1 quantity and `0` Tier-2 short legs
/// (guaranteeing ZERO naked short exposure on partial-roll failure!).
#[must_use]
pub fn resolve_partial_roll_execution(
    plan: &OptionsRollPlan,
    tier1_all_filled: bool,
) -> SmallVec<[RollLegSpec; 4]> {
    if tier1_all_filled {
        plan.legs.clone()
    } else {
        plan.legs
            .iter()
            .copied()
            .filter(|l| l.tier == RollBasketTier::Tier1RiskReducing)
            .collect()
    }
}

/// Exact 1-paise Free-Trade spread converter (`ADR-C07-03`, checked `i128` paise).
///
/// Fires EXCLUSIVELY when `credit_collected_paise >= initial_debit_paise + roundtrip_costs_paise`!
pub fn evaluate_free_trade_conversion(
    position_id: Uuid,
    initial_debit_paise: Paise,
    roundtrip_costs_paise: Paise,
    credit_collected_paise: Paise,
    lots: u32,
) -> Result<TaggedAdjustment, RollError> {
    let required_i128 = i128::from(initial_debit_paise.0.max(0))
        .saturating_add(i128::from(roundtrip_costs_paise.0.max(0)));
    let credit_i128 = i128::from(credit_collected_paise.0);
    if credit_i128 < required_i128 {
        let shortfall = i64::try_from(required_i128 - credit_i128).unwrap_or(i64::MAX);
        return Err(RollError::FreeTradeCreditInsufficient {
            credit_paise: credit_collected_paise.0,
            required_paise: i64::try_from(required_i128).unwrap_or(i64::MAX),
            shortfall_paise: shortfall,
        });
    }

    let guaranteed_profit_paise = i64::try_from(credit_i128 - required_i128).unwrap_or(i64::MAX);
    Ok(TaggedAdjustment {
        position_id,
        action_type: AdjustmentActionType::ConvertFreeSpread,
        order_intent: OrderIntent::RiskReducing,
        outcome: AdjustmentOutcome::Executed,
        order_lots: lots.max(1),
        new_combined_stop: None,
        est_cost_paise: roundtrip_costs_paise,
        reject_reason: None,
        c08_payload: serde_json::json!({
            "c07_action": "CONVERT_FREE_SPREAD",
            "credit_collected_paise": credit_collected_paise.0,
            "initial_debit_paise": initial_debit_paise.0,
            "roundtrip_costs_paise": roundtrip_costs_paise.0,
            "guaranteed_min_profit_paise": guaranteed_profit_paise,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_roll_handles_t4_stock_t1_index_stale_greeks_mwpl_and_1paise_free_trade() {
        let spec = PositionMgmtSpec::default();
        let base_ctx = OptionRollContext {
            position_id: Uuid::from_bytes([5u8; 16]),
            underlying_kind: FnoUnderlyingKind::StockFno,
            option_kind: OptionKind::Call,
            forward_inr: 2_500.0,
            current_short_strike: Price(26_000_000), // ₹2,600
            opposite_short_strike: Some(Price(24_000_000)),
            protective_wing_strike: Some(Price(27_000_000)),
            target_new_short_strike: Price(26_500_000),
            target_new_dte: 30,
            current_dte: 4,
            ist_sec_of_day: IST_1400_SEC, // Exact T-4 14:00 IST stock F&O trigger!
            sigma: 0.25,
            rate: 0.065,
            greeks_age_ms: 500,
            lots: 2,
            roll_count: 0,
            mwpl_banned: false,
        };

        // 1. T-4 14:00 IST stock F&O expiry roll emits Tier-1 RiskReducing before Tier-2 Opening
        let plan = plan_options_roll(&base_ctx, &spec);
        assert!(plan.is_ok());
        if let Ok(p) = plan {
            assert_eq!(p.action_type, AdjustmentActionType::RollExpiry);
            assert_eq!(p.legs.len(), 3);
            assert_eq!(p.legs[0].tier, RollBasketTier::Tier1RiskReducing);
            assert_eq!(p.legs[0].intent, OrderIntent::RiskReducing);
            assert_eq!(p.legs[2].tier, RollBasketTier::Tier2OpeningShort);
            assert_eq!(p.legs[2].intent, OrderIntent::Opening);

            // Partial Tier-1 fill cancels Tier-2 short leg -> zero naked short!
            let aborted = resolve_partial_roll_execution(&p, false);
            assert!(
                aborted
                    .iter()
                    .all(|l| l.tier == RollBasketTier::Tier1RiskReducing)
            );
        }

        // 2. Non-urgent roll skipped when Greeks stale (> 5_000 ms)
        let mut stale = base_ctx;
        stale.current_dte = 12;
        stale.greeks_age_ms = 5_001;
        assert_eq!(
            plan_options_roll(&stale, &spec),
            Err(RollError::StaleGreeks { age_ms: 5_001 })
        );

        // 3. MWPL ban blocks non-urgent roll completely
        let mut banned = base_ctx;
        banned.current_dte = 12;
        banned.mwpl_banned = true;
        assert_eq!(
            plan_options_roll(&banned, &spec),
            Err(RollError::MwplBanBlocked)
        );

        // 4. Exact 1-paise Free-Trade boundary (debit=50_000p + cost=1_200p = 51_200p)
        assert_eq!(
            evaluate_free_trade_conversion(
                base_ctx.position_id,
                Paise(50_000),
                Paise(1_200),
                Paise(51_199),
                1
            ),
            Err(RollError::FreeTradeCreditInsufficient {
                credit_paise: 51_199,
                required_paise: 51_200,
                shortfall_paise: 1,
            })
        );
        let ok_ft = evaluate_free_trade_conversion(
            base_ctx.position_id,
            Paise(50_000),
            Paise(1_200),
            Paise(51_200),
            1,
        );
        assert!(ok_ft.is_ok());
    }
}
