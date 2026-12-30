//! Five-domain `PolicySet` v1 schema and deterministic BLAKE3 `policy_hash` (`tf-p2-f3-t2`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentId, Paise, Segment};

/// Schema version frozen for v1 `PolicySet` documents.
pub const POLICY_SCHEMA_VERSION_V1: u16 = 1;
/// Hard Top-20 ranked intraday `MIS` candidate ideas cap per segment-locked broker (`ADR-C16-05`).
pub const MAX_CANDIDATE_IDEAS_PER_BROKER: u8 = 20;
/// Default strict high-conviction selectivity floor (`75%` = `7_500 bps`).
pub const DEFAULT_MIN_CONVICTION_BPS: u16 = 7_500;
/// Default rolling pairwise correlation ceiling (`0.65` = `6_500 bps`).
pub const DEFAULT_MAX_PAIRWISE_CORR_BPS: u16 = 6_500;

/// Ordered execution autonomy rank (`ShadowOnly=0 < PaperOnly=1 < SemiAuto=2 < Auto=3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum AutonomyMode {
    /// Signals recorded only; zero execution.
    ShadowOnly = 0,
    /// Simulated L5 paper execution only.
    PaperOnly = 1,
    /// Live execution routed to Action Center human approval queue.
    SemiAuto = 2,
    /// Autonomous execution up to `auto_execute_max_notional`.
    Auto = 3,
}

/// Equity base computation rule for percentage-based sizing caps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum CapitalBaseMode {
    /// Shrinks and grows dynamically with live broker net equity.
    CompoundingLiveEquity = 0,
    /// Fixed configured notional baseline.
    Fixed = 1,
    /// Capped at live equity or high-watermark ceiling.
    HighWatermarkCapped = 2,
}

/// Half-open IST trading entry window `[start_sec_ist, end_sec_ist)` (`0..=86_400`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TimeWindowIst {
    /// Inclusive start second of IST day (`0..=86_399`).
    pub start_sec_ist: u32,
    /// Exclusive end second of IST day (`1..=86_400`).
    pub end_sec_ist: u32,
}

impl TimeWindowIst {
    /// Returns `true` iff `ist_sec_of_day` lies in `[start_sec_ist, end_sec_ist)`.
    #[must_use]
    pub const fn contains(self, ist_sec_of_day: u32) -> bool {
        ist_sec_of_day >= self.start_sec_ist && ist_sec_of_day < self.end_sec_ist
    }
}

/// Drawdown step-down sizing ladder tier (`RFC-C16-01`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DrawdownTier {
    /// Trigger when rolling drawdown from peak `>= drawdown_bps`.
    pub drawdown_bps: u16,
    /// Position size multiplier in basis points (`7_500 = 0.75x`, `5_000 = 0.50x`, `0 = halt`).
    pub size_multiplier_bps: u16,
}

/// Domain 1: Capital & Allocation rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapitalPolicy {
    /// Offline backtest/sim initial capital ONLY (ignored in Live).
    pub backtest_initial_capital_paise: Paise,
    /// Optional hard operator ceiling over C03 `LiveBrokerAccountState`.
    pub optional_max_deploy_cap_paise: Option<Paise>,
    /// Maximum ranked intraday `MIS` candidate ideas per segment-locked broker (`<= 20`).
    pub max_candidate_ideas_per_broker: u8,
    /// Strict high-conviction selectivity floor in bps (`[7_000..=9_500]`).
    pub min_conviction_bps: u16,
    /// Rolling pairwise intraday return correlation cap in bps (`[3_000..=9_000]`).
    pub max_pairwise_corr_bps: u16,
    /// Maximum capital allocated to any single broker.
    pub max_broker_allocation_paise: Paise,
    /// Maximum capital allocated to any single strategy.
    pub max_strategy_allocation_paise: Paise,
    /// Per-segment capital allocation ceilings (`BTreeMap` for canonical serialization).
    pub max_segment_allocation_paise: BTreeMap<Segment, Paise>,
    /// Mandatory unencumbered free cash buffer floor in bps (`[500..=9_000]`).
    pub min_free_cash_buffer_bps: u16,
    /// Equity base calculation rule.
    pub capital_base_mode: CapitalBaseMode,
    /// Maximum single order notional in paise.
    pub max_single_order_notional: Paise,
}

/// Domain 2: Risk, Loss & Cool-Off Mandates.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RiskLossPolicy {
    /// Hard rupee risk ceiling per trade.
    pub max_risk_per_trade_paise: Paise,
    /// Hard percentage risk ceiling per trade in bps (`[10..=1_000]`).
    pub max_risk_per_trade_bps: u16,
    /// Daily realized + MTM loss ceiling in paise.
    pub max_daily_loss_paise: Paise,
    /// Daily loss ceiling in bps (`[25..=2_000]`).
    pub max_daily_loss_bps: u16,
    /// Rolling weekly loss ceiling in paise.
    pub max_weekly_loss_paise: Paise,
    /// Calendar monthly loss ceiling in paise.
    pub max_monthly_loss_paise: Paise,
    /// Maximum trailing drawdown from peak equity in bps (`[100..=5_000]`).
    pub max_trailing_drawdown_bps: u16,
    /// Consecutive losing closed trades triggering cool-off (`[1..=20]`).
    pub consec_loss_cooloff_trigger: u8,
    /// Cool-off duration in seconds evaluated on deterministic C09 Clock (`[300..=86_400]`).
    pub consec_loss_cooloff_secs: u32,
    /// Number of daily cool-off triggers that escalate to EOD lock (`[1..=5]`).
    pub cooloff_eod_after_triggers: u8,
    /// Maximum overnight exposure notional in paise.
    pub max_overnight_exposure_paise: Paise,
    /// Maximum naked short option notional in paise.
    pub max_naked_short_notional: Paise,
    /// When `true`, hard daily/DD breach trips C19 `FLATTEN_ALL`; otherwise `HALT_NEW_ENTRIES`.
    pub hard_loss_triggers_flatten: bool,
    /// Drawdown step-down sizing tiers sorted ascending by `drawdown_bps`.
    pub drawdown_step_down: Vec<DrawdownTier>,
    /// Regime-specific position sizing multipliers (`regime_id -> bps`, default `10_000 = 1.0x`).
    #[serde(default)]
    pub regime_multipliers: BTreeMap<u8, u16>,
}

/// Domain 3: Trade & Market-Behavior Rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeBehaviorPolicy {
    /// Maximum new `Opening` entries per trading day (`[1..=500]`).
    pub max_entries_per_day: u16,
    /// Maximum total non-exit orders (`Opening` + `ScaleIn`) per day (`[1..=2_000]`).
    pub max_total_orders_per_day: u16,
    /// Maximum new `Opening` entries in any rolling `3,600 s` window (`[1..=100]`).
    pub max_entries_per_hour: u16,
    /// Maximum simultaneous open positions (`[1..=100]`).
    pub max_concurrent_positions: u16,
    /// Sorted non-overlapping half-open IST entry windows.
    pub allowed_entry_windows_ist: Vec<TimeWindowIst>,
    /// Permitted market segments.
    pub allowed_segments: BTreeSet<Segment>,
    /// Permit expiry-day naked short option openings.
    pub allow_naked_short_expiry_day: bool,
    /// Permit non-expiry naked short option openings.
    pub allow_naked_short_non_expiry: bool,
    /// Permit overnight short option holds.
    pub allow_overnight_short_options: bool,
    /// Explicit instrument allowlist (`None` = universal set).
    pub instrument_allowlist: Option<BTreeSet<InstrumentId>>,
    /// Explicit instrument blocklist (always overrides allowlist).
    pub instrument_blocklist: BTreeSet<InstrumentId>,
    /// Explicit uppercase underlying symbol blocklist (e.g. `IDEA`, `YESBANK`).
    pub underlying_blocklist: BTreeSet<String>,
    /// Minimum cumulative opposing L5 top-5 depth quantity (`[1..=1_000_000]`).
    pub min_l5_top5_qty: u32,
    /// Maximum L5 top-of-book bid-ask spread in bps (`[1..=500]`).
    pub max_l5_spread_bps: u16,
}

/// Domain 4: Autonomy & Approval Thresholds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutonomyPolicy {
    /// Maximum permitted autonomy tier.
    pub execution_mode: AutonomyMode,
    /// Notional cutoff (`>=` routes to Action Center `RequireApproval`; `[0..=10_000_000_000]`).
    pub auto_execute_max_notional: Paise,
    /// Expiry TTL in seconds for queued Action Center approvals (`[10..=600]`).
    pub action_center_approval_ttl_secs: u32,
    /// Permit automatic `ScaleIn` pyramiding without Action Center confirmation.
    pub allow_pyramiding_auto: bool,
}

/// Domain 5: Offline Research & Discovery Budgets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResearchBudgetPolicy {
    /// Daily discovery/backtest trial budget.
    pub max_daily_trials: u32,
    /// Daily LLM spend ceiling in paise.
    pub max_daily_llm_spend_paise: Paise,
    /// Minimum out-of-sample Sharpe floor in bps (`15_000 = 1.50`).
    pub min_candidate_sharpe_bps: i32,
    /// Minimum completed trade count floor for candidate admission.
    pub min_candidate_trades: u32,
    /// Maximum acceptable candidate drawdown ceiling in bps.
    pub max_candidate_dd_bps: u16,
}

/// Complete 5-domain constraint rule applied at a single scope (`Global`, `Broker`, or `Strategy`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyRule {
    /// Capital & allocation domain.
    pub capital: CapitalPolicy,
    /// Risk, loss & cool-off domain.
    pub risk: RiskLossPolicy,
    /// Trade & market-behavior domain.
    pub behavior: TradeBehaviorPolicy,
    /// Autonomy & approval domain.
    pub autonomy: AutonomyPolicy,
    /// Research & discovery budget domain.
    pub research: ResearchBudgetPolicy,
}

/// Versioned, BLAKE3-hashed Trading Constitution (`PolicySet` v1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicySet {
    /// Frozen schema version (`1`).
    pub schema_version: u16,
    /// Monotonic policy version number (`>= 1`).
    pub version: u64,
    /// When `true`, rejects mid-session loosening edits (`ERR_C16_ANTI_TILT_ACTIVE`).
    pub anti_tilt_enabled: bool,
    /// Global baseline constitution.
    pub global: PolicyRule,
    /// Optional per-broker overrides (`Strictest-Wins`).
    pub by_broker: BTreeMap<BrokerId, PolicyRule>,
    /// Optional per-strategy overrides (`Strictest-Wins`).
    pub by_strategy: BTreeMap<u32, PolicyRule>,
    /// Canonical 32-byte BLAKE3 hash over all fields with `policy_hash` zeroed.
    pub policy_hash: [u8; 32],
}

impl PolicySet {
    /// Compute the deterministic canonical BLAKE3 `policy_hash` over sorted `BTreeMap`/`BTreeSet`
    /// JSON representation with `policy_hash` zeroed.
    #[must_use]
    pub fn compute_canonical_hash(&self) -> [u8; 32] {
        #[derive(Serialize)]
        struct CanonicalPayload<'a> {
            schema_version: u16,
            version: u64,
            anti_tilt_enabled: bool,
            global: &'a PolicyRule,
            by_broker: &'a BTreeMap<BrokerId, PolicyRule>,
            by_strategy: &'a BTreeMap<u32, PolicyRule>,
        }
        let payload = CanonicalPayload {
            schema_version: self.schema_version,
            version: self.version,
            anti_tilt_enabled: self.anti_tilt_enabled,
            global: &self.global,
            by_broker: &self.by_broker,
            by_strategy: &self.by_strategy,
        };
        let bytes = serde_json::to_vec(&payload).unwrap_or_default();
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"TF_C16_POLICY_V1\0");
        hasher.update(&bytes);
        *hasher.finalize().as_bytes()
    }

    /// Populate `self.policy_hash` from [`Self::compute_canonical_hash`] and return `self`.
    #[must_use]
    pub fn with_computed_hash(mut self) -> Self {
        self.policy_hash = self.compute_canonical_hash();
        self
    }

    /// Return a safe, C16-spec-compliant default Trading Constitution (`version = 1`).
    #[must_use]
    pub fn default_constitution() -> Self {
        let mut seg_caps = BTreeMap::new();
        seg_caps.insert(Segment::Eq, Paise(100_000_000));
        seg_caps.insert(Segment::Fut, Paise(150_000_000));
        seg_caps.insert(Segment::Opt, Paise(150_000_000));
        seg_caps.insert(Segment::Com, Paise(100_000_000));

        let mut allowed_segments = BTreeSet::new();
        allowed_segments.insert(Segment::Eq);
        allowed_segments.insert(Segment::Fut);
        allowed_segments.insert(Segment::Opt);
        allowed_segments.insert(Segment::Com);

        let mut underlying_blocklist = BTreeSet::new();
        underlying_blocklist.insert("IDEA".to_string());
        underlying_blocklist.insert("YESBANK".to_string());

        let global = PolicyRule {
            capital: CapitalPolicy {
                backtest_initial_capital_paise: Paise(250_000_000), // ₹25,00,000
                optional_max_deploy_cap_paise: Some(Paise(250_000_000)),
                max_candidate_ideas_per_broker: MAX_CANDIDATE_IDEAS_PER_BROKER,
                min_conviction_bps: DEFAULT_MIN_CONVICTION_BPS,
                max_pairwise_corr_bps: DEFAULT_MAX_PAIRWISE_CORR_BPS,
                max_broker_allocation_paise: Paise(150_000_000),
                max_strategy_allocation_paise: Paise(75_000_000),
                max_segment_allocation_paise: seg_caps,
                min_free_cash_buffer_bps: 2_000,
                capital_base_mode: CapitalBaseMode::CompoundingLiveEquity,
                max_single_order_notional: Paise(50_000_000),
            },
            risk: RiskLossPolicy {
                max_risk_per_trade_paise: Paise(2_500_000),
                max_risk_per_trade_bps: 100,
                max_daily_loss_paise: Paise(5_000_000),
                max_daily_loss_bps: 200,
                max_weekly_loss_paise: Paise(12_500_000),
                max_monthly_loss_paise: Paise(25_000_000),
                max_trailing_drawdown_bps: 800,
                consec_loss_cooloff_trigger: 3,
                consec_loss_cooloff_secs: 7_200,
                cooloff_eod_after_triggers: 2,
                max_overnight_exposure_paise: Paise(50_000_000),
                max_naked_short_notional: Paise(0),
                hard_loss_triggers_flatten: false,
                drawdown_step_down: vec![
                    DrawdownTier {
                        drawdown_bps: 300,
                        size_multiplier_bps: 7_500,
                    },
                    DrawdownTier {
                        drawdown_bps: 500,
                        size_multiplier_bps: 5_000,
                    },
                ],
                regime_multipliers: BTreeMap::new(),
            },
            behavior: TradeBehaviorPolicy {
                max_entries_per_day: 15,
                max_total_orders_per_day: 60,
                max_entries_per_hour: 5,
                max_concurrent_positions: 8,
                allowed_entry_windows_ist: vec![TimeWindowIst {
                    start_sec_ist: 33_600, // 09:20:00 IST
                    end_sec_ist: 53_100,   // 14:45:00 IST
                }],
                allowed_segments,
                allow_naked_short_expiry_day: false,
                allow_naked_short_non_expiry: false,
                allow_overnight_short_options: false,
                instrument_allowlist: None,
                instrument_blocklist: BTreeSet::new(),
                underlying_blocklist,
                min_l5_top5_qty: 500,
                max_l5_spread_bps: 25,
            },
            autonomy: AutonomyPolicy {
                execution_mode: AutonomyMode::Auto,
                auto_execute_max_notional: Paise(20_000_000), // ₹2,00,000
                action_center_approval_ttl_secs: 60,
                allow_pyramiding_auto: true,
            },
            research: ResearchBudgetPolicy {
                max_daily_trials: 25_000,
                max_daily_llm_spend_paise: Paise(50_000),
                min_candidate_sharpe_bps: 15_000,
                min_candidate_trades: 100,
                max_candidate_dd_bps: 1_500,
            },
        };

        Self {
            schema_version: POLICY_SCHEMA_VERSION_V1,
            version: 1,
            anti_tilt_enabled: true,
            global,
            by_broker: BTreeMap::new(),
            by_strategy: BTreeMap::new(),
            policy_hash: [0u8; 32],
        }
        .with_computed_hash()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_hash_is_deterministic_and_sensitive_to_mutations() {
        let p1 = PolicySet::default_constitution();
        let p2 = PolicySet::default_constitution();
        assert_eq!(p1.policy_hash, p2.policy_hash);
        assert_ne!(p1.policy_hash, [0u8; 32]);

        let mut p3 = p1.clone();
        p3.global.risk.max_daily_loss_paise = Paise(4_000_000);
        let h3 = p3.compute_canonical_hash();
        assert_ne!(p1.policy_hash, h3);
    }

    #[test]
    fn time_window_is_half_open_interval() {
        let w = TimeWindowIst {
            start_sec_ist: 33_600,
            end_sec_ist: 53_100,
        };
        assert!(!w.contains(33_599));
        assert!(w.contains(33_600));
        assert!(w.contains(53_099));
        assert!(!w.contains(53_100));
    }
}
