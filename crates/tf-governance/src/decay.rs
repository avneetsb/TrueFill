//! Approval gates automated live alpha-decay (`CUSUM` / Page-Hinkley) & EWMA slippage monitor
//! (`tf-p4-f5-t1`), hedge-safe wind-down ordering, and `180`-day search registry
//! retirement zombie postmortem builder (`tf-p4-f5-t2`).

use serde::{Deserialize, Serialize};
use tf_core::Paise;
use uuid::Uuid;

use crate::lifecycle::DeploymentStage;

/// Minimum live trades before CUSUM decay triggers (`cusum_min_trades = 15`).
pub const CUSUM_MIN_TRADES: u32 = 15;
/// CUSUM slack parameter `k = 0.50`.
pub const CUSUM_SLACK_K: f64 = 0.50;
/// CUSUM threshold entering `PROBATION` (`50%` clamp, `S_t >= 4.00`).
pub const CUSUM_PROBATION_THRESHOLD: f64 = 4.00;
/// CUSUM threshold entering `DRAIN_ONLY` (`S_t >= 6.00`).
pub const CUSUM_DRAIN_THRESHOLD: f64 = 6.00;
/// EWMA decay weight for realized slippage drift (`alpha = 0.15`).
pub const EWMA_SLIPPAGE_ALPHA: f64 = 0.15;
/// EWMA slippage drift threshold triggering `PROBATION` (`> 25%`).
pub const SLIPPAGE_DRIFT_PROBATION_PCT: f64 = 25.0;
/// EWMA slippage drift threshold triggering `DRAIN_ONLY` (`> 60%`).
pub const SLIPPAGE_DRIFT_DRAIN_PCT: f64 = 60.0;
/// Drawdown breach multiple of backtest max DD triggering `DRAIN_ONLY` (`1.5x`).
pub const DD_DRAIN_MULTIPLE: f64 = 1.50;
/// Hard wind-down deadline before escalating open legs to scoped `FLATTEN_ALL` (`3_600 s`).
pub const WIND_DOWN_DEADLINE_SECS: i64 = 3_600;
/// Search registry anti-zombie cooldown duration on retirement (`180` calendar days).
pub const REGISTRY_ZOMBIE_COOLDOWN_DAYS: i64 = 180;

/// Structured retirement reason codes matching `m0018` `retirement_postmortems.reason_code CHECK`.
pub const VALID_RETIREMENT_REASON_CODES: &[&str] = &[
    "ALPHA_DECAY",
    "SLIPPAGE_CROWDING",
    "REGULATORY_CHANGE",
    "DRAWDOWN_BREACH",
    "BROKER_INCOMPATIBILITY",
    "OPERATOR_MANUAL",
];

/// Validate a retirement reason code against the exact `m0018` SQL CHECK allowlist.
#[must_use]
pub fn is_valid_retirement_reason_code(code: &str) -> bool {
    VALID_RETIREMENT_REASON_CODES.contains(&code.trim())
}

/// Leg classification enforcing hedge-safe exit order (`ShortOption -> FutOrEq -> LongHedge`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[repr(u8)]
pub enum WindDownLegKind {
    /// Short options MUST be unwound first to eliminate naked gamma risk.
    ShortOption = 0,
    /// Futures / cash equity directional legs unwound second.
    FutOrEq = 1,
    /// Protective long option hedges unwound strictly LAST.
    LongHedge = 2,
}

/// Open position leg queued for wind-down during `DRAIN_ONLY`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindDownLeg {
    /// Instrument identifier.
    pub instrument_id: String,
    /// Safety priority tier (`0` = first, `2` = last).
    pub kind: WindDownLegKind,
    /// Open absolute quantity.
    pub qty: i64,
}

/// Order open legs deterministically in hedge-safe sequence:
/// `ShortOption -> FutOrEq -> LongHedge` (never closing a long hedge before its short leg).
#[must_use]
pub fn sort_legs_hedge_safe(legs: &[WindDownLeg]) -> Vec<WindDownLeg> {
    let mut ordered = legs.to_vec();
    ordered.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then_with(|| a.instrument_id.cmp(&b.instrument_id))
    });
    ordered
}

/// Persistent CUSUM & EWMA slippage state stored in `strategy_broker_deployments.cusum_state_json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DecayMonitorState {
    /// Expected backtest/OOS mean R-multiple per trade (`mu_0`).
    pub expected_mean_r: f64,
    /// Expected backtest/OOS std dev of R-multiple (`sigma_0 > 0`).
    pub expected_std_r: f64,
    /// Expected baseline slippage per fill (`bps > 0`).
    pub baseline_slippage_bps: f64,
    /// Backtest reference max drawdown (`bps > 0`).
    pub backtest_max_dd_bps: i64,
    /// Total live trades observed.
    pub live_trade_count: u32,
    /// Running one-sided negative-alpha CUSUM statistic `S_t >= 0`.
    pub cusum_s_t: f64,
    /// Running EWMA realized slippage (`bps`).
    pub ewma_slippage_bps: f64,
    /// Observed live drawdown (`bps`).
    pub current_dd_bps: i64,
    /// Timestamp (`secs` UTC) when `DRAIN_ONLY` began (for `3_600 s` kill switch escalation).
    pub wind_down_started_at_secs: Option<i64>,
}

/// Action recommended by [`DecayMonitorState::record_trade`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DecayVerdict {
    /// Recommended target stage (`FullLive`/`ScaledLive` unchanged, `Probation`, or `DrainOnly`).
    pub target_stage: DeploymentStage,
    /// Applied capital cap multiplier (`0.50` in `Probation`, `0.0` in `DrainOnly`, `1.0` healthy).
    pub capital_cap_mult: f64,
    /// Alert priority (`None`, `Some("P1")`, or `Some("P0")`).
    pub alert_priority: Option<String>,
    /// Reason string when a brake fired.
    pub reason: Option<String>,
    /// True when `DRAIN_ONLY` exceeded `3_600 s` with remaining open legs -> call `/oob-kill/trip`.
    pub escalate_kill_switch_flatten: bool,
}

impl DecayMonitorState {
    /// Construct a new decay monitor calibrated to a strategy's backtest baseline.
    #[must_use]
    pub fn new(
        expected_mean_r: f64,
        expected_std_r: f64,
        baseline_slippage_bps: f64,
        backtest_max_dd_bps: i64,
    ) -> Self {
        Self {
            expected_mean_r,
            expected_std_r: expected_std_r.max(1e-6),
            baseline_slippage_bps: baseline_slippage_bps.max(0.1),
            backtest_max_dd_bps: backtest_max_dd_bps.max(1),
            live_trade_count: 0,
            cusum_s_t: 0.0,
            ewma_slippage_bps: baseline_slippage_bps.max(0.1),
            current_dd_bps: 0,
            wind_down_started_at_secs: None,
        }
    }

    /// Percentage drift of EWMA slippage above baseline (`(ewma - base) / base * 100`).
    #[must_use]
    pub fn slippage_drift_pct(&self) -> f64 {
        ((self.ewma_slippage_bps - self.baseline_slippage_bps) / self.baseline_slippage_bps) * 100.0
    }

    /// Incorporate one completed live trade (`realized_r`, `realized_slippage_bps`, `current_dd_bps`)
    /// and evaluate `PROBATION` / `DRAIN_ONLY` transitions.
    #[must_use]
    pub fn record_trade(
        &mut self,
        current_stage: DeploymentStage,
        realized_r: f64,
        realized_slippage_bps: f64,
        current_dd_bps: i64,
        now_secs: i64,
    ) -> DecayVerdict {
        self.live_trade_count = self.live_trade_count.saturating_add(1);
        self.current_dd_bps = current_dd_bps.max(0);
        let z_t = (self.expected_mean_r - realized_r) / self.expected_std_r;
        self.cusum_s_t = (self.cusum_s_t + z_t - CUSUM_SLACK_K).max(0.0);
        self.ewma_slippage_bps = EWMA_SLIPPAGE_ALPHA * realized_slippage_bps.max(0.0)
            + (1.0 - EWMA_SLIPPAGE_ALPHA) * self.ewma_slippage_bps;

        // Drawdown >= 1.5x backtest max DD always trips DRAIN_ONLY immediately (even < 15 trades).
        let dd_limit = ((self.backtest_max_dd_bps as f64) * DD_DRAIN_MULTIPLE).round() as i64;
        if self.current_dd_bps >= dd_limit {
            if self.wind_down_started_at_secs.is_none() {
                self.wind_down_started_at_secs = Some(now_secs);
            }
            return DecayVerdict {
                target_stage: DeploymentStage::DrainOnly,
                capital_cap_mult: 0.0,
                alert_priority: Some("P0".to_string()),
                reason: Some(format!(
                    "live DD {} bps >= 1.5x backtest max DD ({dd_limit} bps)",
                    self.current_dd_bps
                )),
                escalate_kill_switch_flatten: false,
            };
        }

        // Suppress CUSUM / slippage statistical triggers until cusum_min_trades (15) reached.
        if self.live_trade_count < CUSUM_MIN_TRADES {
            return DecayVerdict {
                target_stage: current_stage,
                capital_cap_mult: 1.0,
                alert_priority: None,
                reason: None,
                escalate_kill_switch_flatten: false,
            };
        }

        let slip_drift = self.slippage_drift_pct();
        if self.cusum_s_t >= CUSUM_DRAIN_THRESHOLD || slip_drift > SLIPPAGE_DRIFT_DRAIN_PCT {
            if self.wind_down_started_at_secs.is_none() {
                self.wind_down_started_at_secs = Some(now_secs);
            }
            return DecayVerdict {
                target_stage: DeploymentStage::DrainOnly,
                capital_cap_mult: 0.0,
                alert_priority: Some("P0".to_string()),
                reason: Some(format!(
                    "CUSUM S_t={:.2} / slippage_drift={slip_drift:.1}% breached DRAIN_ONLY",
                    self.cusum_s_t
                )),
                escalate_kill_switch_flatten: false,
            };
        }

        if self.cusum_s_t >= CUSUM_PROBATION_THRESHOLD || slip_drift > SLIPPAGE_DRIFT_PROBATION_PCT
        {
            return DecayVerdict {
                target_stage: DeploymentStage::Probation,
                capital_cap_mult: 0.50,
                alert_priority: Some("P1".to_string()),
                reason: Some(format!(
                    "CUSUM S_t={:.2} / slippage_drift={slip_drift:.1}% breached PROBATION (50% cap)",
                    self.cusum_s_t
                )),
                escalate_kill_switch_flatten: false,
            };
        }

        DecayVerdict {
            target_stage: current_stage,
            capital_cap_mult: 1.0,
            alert_priority: None,
            reason: None,
            escalate_kill_switch_flatten: false,
        }
    }

    /// Check whether `DRAIN_ONLY` has exceeded `wind_down_deadline_secs = 3_600` with open legs
    /// still remaining -> escalates to scoped `FLATTEN_ALL` (`/oob-kill/trip`).
    #[must_use]
    pub const fn should_escalate_kill_switch_flatten(
        &self,
        now_secs: i64,
        open_leg_count: usize,
    ) -> bool {
        if open_leg_count == 0 {
            return false;
        }
        match self.wind_down_started_at_secs {
            Some(started) => now_secs.saturating_sub(started) >= WIND_DOWN_DEADLINE_SECS,
            None => false,
        }
    }
}

/// Immutable retirement postmortem & search registry `180`-day zombie handoff record (`tf-p4-f5-t2`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetirementPostmortemRecord {
    /// Postmortem UUID.
    pub postmortem_id: Uuid,
    /// Retired strategy UUID.
    pub strategy_id: Uuid,
    /// Canonical 32-byte Search Registry AST hash stamped as `RETIRED_WITH_REASON`.
    pub canonical_ast_hash: [u8; 32],
    /// Broker account ID.
    pub broker_account_id: String,
    /// Structured reason code (`ALPHA_DECAY`, `SLIPPAGE_CROWDING`, etc.).
    pub reason_code: String,
    /// Lifetime realized PnL (`paise`).
    pub lifetime_pnl_paise: Paise,
    /// Lifetime live trade count.
    pub lifetime_trades: u32,
    /// Cooldown expiration day (`today_epoch_days + 180`).
    pub registry_cooldown_until_epoch_days: i64,
    /// Valkey zombie lookup key (`tf:registry:zombie:{canonical_ast_hex}`).
    pub registry_zombie_cache_key: String,
}

/// Build an immutable [`RetirementPostmortemRecord`] and canonical Search Registry Valkey zombie key (`180 d`).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn seal_retirement_postmortem(
    postmortem_id: Uuid,
    strategy_id: Uuid,
    canonical_ast_hash: [u8; 32],
    broker_account_id: impl Into<String>,
    reason_code: impl Into<String>,
    lifetime_pnl_paise: Paise,
    lifetime_trades: u32,
    today_epoch_days: i64,
) -> RetirementPostmortemRecord {
    let hex = blake3::Hash::from_bytes(canonical_ast_hash).to_hex();
    RetirementPostmortemRecord {
        postmortem_id,
        strategy_id,
        canonical_ast_hash,
        broker_account_id: broker_account_id.into(),
        reason_code: reason_code.into(),
        lifetime_pnl_paise,
        lifetime_trades,
        registry_cooldown_until_epoch_days: today_epoch_days
            .saturating_add(REGISTRY_ZOMBIE_COOLDOWN_DAYS),
        registry_zombie_cache_key: format!("tf:registry:zombie:{hex}"),
    }
}
