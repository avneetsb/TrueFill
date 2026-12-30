//! C17 `PAPER_SHADOW <= 10` slot tournament (`tf-p4-f4-t4`, `FR-C17-01` Stage 6):
//! - `shadow_priority_score = 0.40 * norm_dsr + 0.30 * diversification_weight + 0.20 * shadow_parity_score + 0.10 * capacity_fit`
//! - `5`-day incumbent grace period (overridden ONLY when `shadow_max_dd_bps > 1.50 * backtest_max_dd_bps`)
//! - `0.05` eviction hysteresis margin.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Incumbent grace period in trading days (`5`).
pub const SHADOW_GRACE_DAYS: u32 = 5;
/// Eviction priority hysteresis margin (`0.05`).
pub const SHADOW_EVICTION_HYSTERESIS: f64 = 0.05;
/// Shadow drawdown failure multiplier overriding grace period (`1.50x`).
pub const SHADOW_DD_FAILURE_MULT: f64 = 1.50;

/// Status of an `autofactory_shadow_slots` row (`m0018` CHECK parity).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ShadowSlotStatus {
    /// Actively paper-trading in `PAPER_SHADOW`.
    Active,
    /// Graduated to Stage 7 `OPEN` C18 Promotion Dossier.
    Graduated,
    /// Evicted by a stronger challenger after grace period + `0.05` hysteresis.
    EvictedLowRank,
    /// Failed shadow drawdown guard (`shadow_max_dd_bps > 1.50 * backtest_max_dd_bps`).
    ShadowFailed,
}

/// Inputs to the C17 Stage 6 `shadow_priority_score` ranking formula.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShadowSlotCandidate {
    /// Unique C14 trial UUID.
    pub trial_id: Uuid,
    /// Strategy identifier.
    pub strategy_id: String,
    /// Normalized Deflated Sharpe Ratio in `[0.0, 1.0]`.
    pub norm_dsr: f64,
    /// Portfolio diversification bonus in `[0.0, 1.0]`.
    pub diversification_weight: f64,
    /// Paper-vs-Sim parity score in `[0.0, 1.0]`.
    pub shadow_parity_score: f64,
    /// Capacity / margin fit in `[0.0, 1.0]`.
    pub capacity_fit: f64,
    /// Backtest reference max drawdown (`bps`).
    pub backtest_max_dd_bps: i64,
}

/// Active or historical slot entry inside the `PAPER_SHADOW` tournament.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShadowSlot {
    /// Trial UUID.
    pub trial_id: Uuid,
    /// Strategy identifier.
    pub strategy_id: String,
    /// Current slot status.
    pub status: ShadowSlotStatus,
    /// Trading days spent in `PAPER_SHADOW`.
    pub age_trading_days: u32,
    /// Realized shadow trades.
    pub shadow_trades: u32,
    /// Composite priority score in `[0.0, 1.0]`.
    pub shadow_priority_score: f64,
    /// Backtest max DD (`bps`).
    pub backtest_max_dd_bps: i64,
    /// Observed shadow max DD (`bps`).
    pub shadow_max_dd_bps: i64,
}

/// Outcome of admitting a challenger into the bounded `PAPER_SHADOW` pool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShadowAdmissionOutcome {
    /// Admitted into a free slot without eviction.
    AdmittedFreeSlot,
    /// Admitted by evicting a lower-ranked or DD-failed incumbent.
    AdmittedEvicted {
        /// Evicted incumbent trial ID.
        evicted_trial_id: Uuid,
        /// Evicted incumbent final status (`EvictedLowRank` or `ShadowFailed`).
        evicted_status: ShadowSlotStatus,
    },
    /// Rejected because all incumbents are either protected by grace or within `0.05` hysteresis.
    RejectedFull,
}

/// Exact Stage 6 priority formula in `[0.0, 1.0]`.
#[must_use]
pub fn compute_shadow_priority_score(c: &ShadowSlotCandidate) -> f64 {
    (0.40 * c.norm_dsr.clamp(0.0, 1.0)
        + 0.30 * c.diversification_weight.clamp(0.0, 1.0)
        + 0.20 * c.shadow_parity_score.clamp(0.0, 1.0)
        + 0.10 * c.capacity_fit.clamp(0.0, 1.0))
    .clamp(0.0, 1.0)
}

/// Returns `true` when an active slot breached `shadow_max_dd_bps > 1.50 * backtest_max_dd_bps`.
#[must_use]
pub fn is_shadow_dd_failed(slot: &ShadowSlot) -> bool {
    let limit = ((slot.backtest_max_dd_bps.max(1) as f64) * SHADOW_DD_FAILURE_MULT).round() as i64;
    slot.shadow_max_dd_bps > limit
}

/// Admit `candidate` into `slots` enforcing `max_slots` (`10`), `5`-day incumbent grace period,
/// DD-failure override (`> 1.50x`), and `0.05` eviction hysteresis.
pub fn admit_or_evict_shadow_slot(
    slots: &mut Vec<ShadowSlot>,
    candidate: ShadowSlotCandidate,
    max_slots: usize,
) -> ShadowAdmissionOutcome {
    // First mark any active slot that breached 1.50x DD as ShadowFailed immediately.
    for slot in slots.iter_mut() {
        if slot.status == ShadowSlotStatus::Active && is_shadow_dd_failed(slot) {
            slot.status = ShadowSlotStatus::ShadowFailed;
        }
    }

    let score = compute_shadow_priority_score(&candidate);
    let new_slot = ShadowSlot {
        trial_id: candidate.trial_id,
        strategy_id: candidate.strategy_id,
        status: ShadowSlotStatus::Active,
        age_trading_days: 0,
        shadow_trades: 0,
        shadow_priority_score: score,
        backtest_max_dd_bps: candidate.backtest_max_dd_bps,
        shadow_max_dd_bps: 0,
    };

    let active_count = slots
        .iter()
        .filter(|s| s.status == ShadowSlotStatus::Active)
        .count();
    if active_count < max_slots {
        slots.push(new_slot);
        return ShadowAdmissionOutcome::AdmittedFreeSlot;
    }

    // Find lowest-ranked active incumbent eligible for eviction (age >= 5 days AND score + 0.05 < challenger).
    let mut victim_idx: Option<usize> = None;
    let mut victim_score = f64::INFINITY;
    for (idx, slot) in slots.iter().enumerate() {
        if slot.status != ShadowSlotStatus::Active {
            continue;
        }
        if slot.age_trading_days >= SHADOW_GRACE_DAYS
            && score >= slot.shadow_priority_score + SHADOW_EVICTION_HYSTERESIS
            && slot.shadow_priority_score < victim_score
        {
            victim_score = slot.shadow_priority_score;
            victim_idx = Some(idx);
        }
    }

    if let Some(idx) = victim_idx {
        let evicted_trial_id = slots[idx].trial_id;
        slots[idx].status = ShadowSlotStatus::EvictedLowRank;
        slots.push(new_slot);
        return ShadowAdmissionOutcome::AdmittedEvicted {
            evicted_trial_id,
            evicted_status: ShadowSlotStatus::EvictedLowRank,
        };
    }

    ShadowAdmissionOutcome::RejectedFull
}
