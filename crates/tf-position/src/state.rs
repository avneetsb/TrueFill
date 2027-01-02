//! Pure deterministic Position Manager `ManagedPosition`, `Tranche`, `RegimeDirective`, and decision ledger-tagged
//! `TaggedAdjustment` types (`tf-p3-f5-t2`, `ARCH-01`).

use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use tf_core::{InstrumentKey, OrderIntent, Paise, Price};
use uuid::Uuid;

/// Position lifecycle state matching `m0015` `managed_positions.state`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PositionLifecycleState {
    /// Initial open / pyramiding phase.
    Open,
    /// Partial profits realized; runner active with ratcheted stop.
    ScalingOut,
    /// Converted into a zero-risk Free-Trade spread (`credit >= debit + costs`).
    ConvertedFree,
    /// Position fully closed.
    Closed,
}

/// Position directional polarity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PositionSide {
    /// Long exposure (`stop < entry`).
    Long,
    /// Short exposure (`stop > entry`).
    Short,
}

/// regime safety directive gating position manager risk-increasing adjustments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RegimeDirective {
    /// Normal regime: adds, scale-outs, rolls, and hedges allowed.
    Normal,
    /// Regime drain mode: freeze all `ScaleIn`/`Opening` adds; protective exits stay active!
    DrainOnly,
    /// Regime crisis hedge mode: freeze all `ScaleIn`/`Opening` adds; exits/hedges stay active!
    HaltedHedge,
}

/// Action type matching `m0015` `position_adjustment_events.action_type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AdjustmentActionType {
    /// Pyramid tranche add (`ScaleIn`).
    AddTranche,
    /// Partial R-multiple profit booking (`RiskReducing`).
    ScaleOut,
    /// Combined stop-loss ratchet (`SL_UPDATE`, `source = HOUSE_MONEY`).
    MoveStop,
    /// Untested option leg roll (`|Delta| <= 0.10`).
    RollUntested,
    /// Tested option leg roll (`|Delta| >= 0.45`).
    RollTested,
    /// Indian F&O expiry roll (`T-4` stock / `T-1` index `14:00 IST`).
    RollExpiry,
    /// 1-paise exact Free-Trade spread conversion.
    ConvertFreeSpread,
    /// Cost-aware Whalley-Wilmott Delta/Gamma hedge (`position_action = DELTA_HEDGE`).
    DeltaHedge,
    /// Blocked adjustment emitted to decision ledger audit log.
    Rejected,
}

/// Outcome status matching `m0015` `position_adjustment_events.outcome`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AdjustmentOutcome {
    /// Adjustment accepted and emitted to kernel/OMS.
    Executed,
    /// Blocked by margin/SPAN check.
    BlockedRms,
    /// Blocked by user policy constraint.
    BlockedPolicy,
    /// Blocked by position manager safety guard (House-Money, anti-martingale, MWPL, stale Greeks, etc.).
    BlockedGuard,
}

/// Single filled tranche inside a [`ManagedPosition`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tranche {
    /// Tranche sequence number (`1..=5`).
    pub tranche_no: u8,
    /// Entry fill price in exact `1e-4` INR.
    pub entry_price: Price,
    /// Number of integer lots held in this tranche (`>= 1`).
    pub lots: u32,
    /// Units per lot (e.g. `75` for NIFTY, `1` for EQ).
    pub lot_size: u32,
    /// Whether this tranche is an averaging-down grid add (requires dual opt-in).
    pub is_grid_add: bool,
}

impl Tranche {
    /// Total integer quantity (`lots * lot_size`).
    #[must_use]
    pub const fn qty(self) -> u64 {
        (self.lots as u64).saturating_mul(self.lot_size as u64)
    }
}

/// Live managed position state (`SmallVec` `<= 5` tranches, zero heap allocs on hot path).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagedPosition {
    /// Unique managed position UUID.
    pub position_id: Uuid,
    /// Owning strategy UUID.
    pub strategy_id: Uuid,
    /// Canonical Position Manager `PositionMgmtSpec` BLAKE3 hash.
    pub spec_hash: [u8; 32],
    /// Underlying instrument key.
    pub instrument_key: InstrumentKey,
    /// Directional polarity (`Long` or `Short`).
    pub side: PositionSide,
    /// Current lifecycle state.
    pub state: PositionLifecycleState,
    /// Initial `1.0R` maximum allowed position loss in exact positive integer paise (`> 0`).
    pub initial_1r_paise: Paise,
    /// Current unified stop-loss price in exact `1e-4` INR.
    pub combined_stop: Price,
    /// Worst-case locked stop-out risk in exact paise (`<= initial_1r_paise` under House-Money!).
    pub locked_risk_paise: Paise,
    /// Cumulative realized partial profit/loss in exact paise (positive = profit banked).
    pub realized_partial_pnl_paise: Paise,
    /// True ONLY once exchange-resident Disaster SL-L / combined stop update is confirmed.
    pub stop_lock_confirmed: bool,
    /// Active open tranches (`<= 5` stack-allocated).
    pub tranches: SmallVec<[Tranche; 5]>,
    /// Number of options rolls completed in this position lifecycle (`<= 3`).
    pub roll_count: u8,
    /// Highest completed scale-out stage (`0`, `1`, `2`).
    pub scale_out_stage_done: u8,
}

impl ManagedPosition {
    /// Total currently open integer lots across all tranches.
    #[must_use]
    pub fn open_lots(&self) -> u32 {
        self.tranches
            .iter()
            .fold(0_u32, |acc, t| acc.saturating_add(t.lots))
    }

    /// Lot size of the position (`1` fallback if empty).
    #[must_use]
    pub fn lot_size(&self) -> u32 {
        self.tranches.first().map_or(1, |t| t.lot_size.max(1))
    }

    /// Volume-weighted average entry price in `1e-4` INR computed strictly in `i128`.
    #[must_use]
    pub fn avg_entry_price(&self) -> Price {
        let mut numer = 0_i128;
        let mut denom = 0_i128;
        for t in &self.tranches {
            let q = i128::from(t.qty());
            numer = numer.saturating_add(i128::from(t.entry_price.0).saturating_mul(q));
            denom = denom.saturating_add(q);
        }
        if denom <= 0 {
            Price(0)
        } else {
            Price(i64::try_from(numer / denom).unwrap_or(0))
        }
    }

    /// Unrealized P&L at `mark_price` in exact integer paise (`i128 -> Paise(i64)`).
    #[must_use]
    pub fn unrealized_pnl_paise(&self, mark_price: Price) -> Paise {
        let mut total = 0_i128;
        for t in &self.tranches {
            let diff_1e4 = match self.side {
                PositionSide::Long => i128::from(mark_price.0) - i128::from(t.entry_price.0),
                PositionSide::Short => i128::from(t.entry_price.0) - i128::from(mark_price.0),
            };
            // price is 1e-4 INR; 1 INR = 100 paise -> divide by 100
            let tranche_paise = diff_1e4.saturating_mul(i128::from(t.qty())) / 100_i128;
            total = total.saturating_add(tranche_paise);
        }
        Paise(i64::try_from(total).unwrap_or(if total > 0 { i64::MAX } else { i64::MIN }))
    }
}

/// Canonical adjustment emitted by position manager into Kernel Step 7 and decision ledger `trade_actions` (`tf.ledger.events`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TaggedAdjustment {
    /// Target position UUID.
    pub position_id: Uuid,
    /// Discrete position manager action type.
    pub action_type: AdjustmentActionType,
    /// Mandatory RMS/kill switch order intent classification.
    pub order_intent: OrderIntent,
    /// Execution/block outcome.
    pub outcome: AdjustmentOutcome,
    /// Order lot quantity (`0` for pure stop-loss updates or rejected events).
    pub order_lots: u32,
    /// Optional updated combined stop price (`1e-4` INR).
    pub new_combined_stop: Option<Price>,
    /// Estimated round-trip execution + statutory cost in exact integer paise.
    pub est_cost_paise: Paise,
    /// Optional rejection diagnostic when `outcome != Executed`.
    pub reject_reason: Option<String>,
    /// Decision ledger `trade_actions.payload_json` attribution metadata (`source`, `position_action`, etc.).
    pub ledger_payload: serde_json::Value,
}
