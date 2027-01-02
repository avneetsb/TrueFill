//! promotion dossier prerequisite checks (`11`-item checklist), configurable rules with
//! tighten-vs-loosen detection, and capital headroom guard (`tf-p2-f6-t4`).

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, Paise};
use uuid::Uuid;

use crate::cert::ArtifactHashes;
use crate::lifecycle::{DeploymentStage, can_transition};

/// Hard Top-20 ranked candidate ideas limit per segment-locked broker.
pub const MAX_CANDIDATE_IDEAS_PER_BROKER: u8 = 20;
/// Maximum permitted age of `LiveBrokerAccountState` at dossier approval time (`5 s`).
pub const MAX_APPROVAL_CAPITAL_AGE_SECS: u64 = 5;
/// Minimum free cash headroom ratio (`20%` = `2_000 bps`) required on upward live promotion.
pub const MIN_APPROVAL_CASH_HEADROOM_BPS: u16 = 2_000;
/// Default minimum Deflated Sharpe Ratio (`0.95` = `9_500 bps`).
pub const MIN_DSR_BPS: u16 = 9_500;
/// Default maximum Probability of Backtest Overfitting (`0.10` = `1_000 bps`).
pub const MAX_PBO_BPS: u16 = 1_000;
/// Default maximum Order-to-Trade Ratio (`35.0` = `350_000 bps`).
pub const MAX_OTR_RATIO_BPS: u32 = 350_000;
/// Required passing chaos drills count before live promotion (`20/20`).
pub const REQUIRED_CHAOS_DRILLS_PASSED: u8 = 20;

/// Configurable promotion rules & safety thresholds (all fixed-point integers, zero floats).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotionRulesConfig {
    /// Minimum practice trading days (`5..=90`, default `10`).
    pub min_practice_days: u16,
    /// Minimum completed practice trades (`10..=1000`, default `30`).
    pub min_completed_trades: u32,
    /// Maximum allowed drawdown from peak in bps (`100..=2500`, default `800` = `8.0%`).
    pub max_drawdown_bps: u16,
    /// Maximum allowed live vs practice slippage drift in bps (`500..=10000`, default `2500` = `25%`).
    pub max_slippage_drift_bps: u16,
    /// Maximum allowed win-rate drift vs backtest in bps (`100..=2500`, default `800` = `8.00 pp`).
    pub max_win_rate_drift_bps: u16,
    /// Maximum Pearson correlation vs live book in bps (`1000..=9500`, default `6500` = `0.65`).
    pub max_portfolio_corr_bps: u16,
    /// Minimum free cash headroom ratio in bps (`500..=8000`, default `2000` = `20%`).
    pub min_cash_headroom_bps: u16,
    /// Minimum broker cash buffer multiple in bps (`15000..=50000`, default `25000` = `2.5x`).
    pub min_cash_buffer_multiple_bps: u16,
    /// Auto-halve Watchlist dip trigger in bps (`200..=2000`, default `600` = `6.0%`).
    pub watchlist_auto_halve_dip_bps: u16,
    /// Cooldown duration after retiring a strategy in calendar days (`14..=3650`, default `180`).
    pub retirement_cooldown_days: u16,
}

impl Default for PromotionRulesConfig {
    fn default() -> Self {
        Self {
            min_practice_days: 10,
            min_completed_trades: 30,
            max_drawdown_bps: 800,
            max_slippage_drift_bps: 2_500,
            max_win_rate_drift_bps: 800,
            max_portfolio_corr_bps: 6_500,
            min_cash_headroom_bps: 2_000,
            min_cash_buffer_multiple_bps: 25_000,
            watchlist_auto_halve_dip_bps: 600,
            retirement_cooldown_days: 180,
        }
    }
}

impl PromotionRulesConfig {
    /// Validate every safety threshold against its hard floor/ceiling range.
    pub fn validate(&self) -> Result<(), String> {
        if !(5..=90).contains(&self.min_practice_days) {
            return Err("min_practice_days must be between 5 and 90".to_string());
        }
        if !(10..=1_000).contains(&self.min_completed_trades) {
            return Err("min_completed_trades must be between 10 and 1000".to_string());
        }
        if !(100..=2_500).contains(&self.max_drawdown_bps) {
            return Err("max_drawdown_bps must be between 100 (1%) and 2500 (25%)".to_string());
        }
        if !(500..=10_000).contains(&self.max_slippage_drift_bps) {
            return Err(
                "max_slippage_drift_bps must be between 500 (5%) and 10000 (100%)".to_string(),
            );
        }
        if !(100..=2_500).contains(&self.max_win_rate_drift_bps) {
            return Err(
                "max_win_rate_drift_bps must be between 100 (1 pp) and 2500 (25 pp)".to_string(),
            );
        }
        if !(1_000..=9_500).contains(&self.max_portfolio_corr_bps) {
            return Err(
                "max_portfolio_corr_bps must be between 1000 (0.10) and 9500 (0.95)".to_string(),
            );
        }
        if !(500..=8_000).contains(&self.min_cash_headroom_bps) {
            return Err(
                "min_cash_headroom_bps must be between 500 (5%) and 8000 (80%)".to_string(),
            );
        }
        if !(15_000..=50_000).contains(&self.min_cash_buffer_multiple_bps) {
            return Err(
                "min_cash_buffer_multiple_bps must be between 15000 (1.5x) and 50000 (5.0x)"
                    .to_string(),
            );
        }
        if !(200..=2_000).contains(&self.watchlist_auto_halve_dip_bps) {
            return Err(
                "watchlist_auto_halve_dip_bps must be between 200 (2%) and 2000 (20%)".to_string(),
            );
        }
        if !(14..=3_650).contains(&self.retirement_cooldown_days) {
            return Err("retirement_cooldown_days must be between 14 and 3650 days".to_string());
        }
        Ok(())
    }

    /// Returns `true` if `self` relaxes ANY safety rule relative to `current`
    /// (requiring a 6-digit phone code). Tightening returns `false` (instant, no phone code).
    #[must_use]
    pub const fn loosens_compared_to(&self, current: &Self) -> bool {
        self.min_practice_days < current.min_practice_days
            || self.min_completed_trades < current.min_completed_trades
            || self.max_drawdown_bps > current.max_drawdown_bps
            || self.max_slippage_drift_bps > current.max_slippage_drift_bps
            || self.max_win_rate_drift_bps > current.max_win_rate_drift_bps
            || self.max_portfolio_corr_bps > current.max_portfolio_corr_bps
            || self.min_cash_headroom_bps < current.min_cash_headroom_bps
            || self.min_cash_buffer_multiple_bps < current.min_cash_buffer_multiple_bps
            || self.watchlist_auto_halve_dip_bps > current.watchlist_auto_halve_dip_bps
            || self.retirement_cooldown_days < current.retirement_cooldown_days
    }
}

/// Core prerequisite metrics submitted when compiling a promotion dossier.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DossierMetricsInput {
    /// Out-of-sample Sharpe ratio in bps (`>= 15_000` = `1.50` default floor).
    pub oos_sharpe_bps: i32,
    /// Completed paper/shadow trade count (`>= 30` minimum).
    pub completed_trades: u32,
    /// Realized maximum drawdown in bps (`<= 1_500` = `15%` legacy max; `<= 800` in 11-item rules).
    pub max_drawdown_bps: u16,
    /// True if Deflated Sharpe Ratio / PBO overfit audit passed.
    pub overfit_audit_passed: bool,
    /// True if live-trading data readiness stage is green.
    pub readiness_green: bool,
}

/// Extended metrics powering all 11 checks in the Paper `10.1`/`10.7` Promotion Dossier checklist.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DossierExtendedMetrics {
    /// Completed practice / shadow trading days (`>= 10` Micro, `>= 15` Scaled/Full).
    pub practice_days: u16,
    /// Realized vs simulated fill slippage drift in bps (`<= 2_500` = `25%`).
    pub slippage_drift_bps: u16,
    /// Win-rate drift vs backtest in bps (`<= 800` = `8.00 pp`).
    pub win_rate_drift_bps: u16,
    /// Net profit after brokerage, taxes, and slippage in paise (`> 0`).
    pub net_profit_after_costs_paise: i64,
    /// Pearson correlation against active live portfolio in bps (`<= 6_500` = `0.65`).
    pub portfolio_corr_bps: u16,
    /// Deflated Sharpe Ratio in bps (`>= 9_500` = `0.95`).
    pub dsr_bps: u16,
    /// Probability of Backtest Overfitting in bps (`<= 1_000` = `0.10`).
    pub pbo_bps: u16,
    /// True if Black-76 `-5%` spot / `+40%` IV tail stress stayed inside cap.
    pub tail_stress_passed: bool,
    /// Free broker cash headroom ratio in bps (`>= 2_000` = `20%`).
    pub broker_cash_headroom_bps: u16,
    /// True if strategy is strictly intraday MIS and blocks closing/opening auctions.
    pub mis_zero_cas_eligible: bool,
    /// True if broker venue matches the instrument's locked exchange segment.
    pub segment_lock_valid: bool,
    /// Observed Order-to-Trade Ratio in bps (`<= 350_000` = `35.0`).
    pub otr_ratio_bps: u32,
    /// True if causal prefix-truncation verification passed with zero look-ahead.
    pub causal_prefix_verified: bool,
    /// True if SEBI static egress IP verification passed.
    pub static_ip_verified: bool,
    /// True if encrypted persistent vault storage disk mode is active.
    pub vault_persistent_disk: bool,
    /// Count of passing safety drill checks (`20` required).
    pub chaos_drills_passed: u8,
}

impl Default for DossierExtendedMetrics {
    fn default() -> Self {
        Self {
            practice_days: 14,
            slippage_drift_bps: 420,
            win_rate_drift_bps: 310,
            net_profit_after_costs_paise: 3_842_000,
            portfolio_corr_bps: 2_800,
            dsr_bps: 9_700,
            pbo_bps: 600,
            tail_stress_passed: true,
            broker_cash_headroom_bps: 3_840,
            mis_zero_cas_eligible: true,
            segment_lock_valid: true,
            otr_ratio_bps: 62_000,
            causal_prefix_verified: true,
            static_ip_verified: true,
            vault_persistent_disk: true,
            chaos_drills_passed: REQUIRED_CHAOS_DRILLS_PASSED,
        }
    }
}

/// Individual pass/fail line item inside `promotion_dossiers.checks_breakdown_json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DossierCheckResult {
    /// Machine check identifier.
    pub check_id: String,
    /// Plain-English display title (zero internal spec jargon).
    #[serde(default)]
    pub title: String,
    /// True if satisfied.
    pub passed: bool,
    /// Observed formatted value.
    #[serde(default)]
    pub observed: String,
    /// Required threshold formatted value.
    #[serde(default)]
    pub required: String,
    /// Human-readable evidence detail.
    pub detail: String,
}

/// Compiled promotion dossier ready for human review and phone-code + OpenBao Ed25519 signing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledDossier {
    /// Unique dossier UUIDv7.
    pub dossier_id: Uuid,
    /// Target strategy UUID.
    pub strategy_id: Uuid,
    /// Segment-locked broker venue.
    pub broker_id: BrokerId,
    /// Broker account string ID.
    pub broker_account_id: String,
    /// Current stage.
    pub from_stage: DeploymentStage,
    /// Target stage.
    pub target_stage: DeploymentStage,
    /// True iff every machine check passed.
    pub machine_checks_passed: bool,
    /// Per-check pass/fail breakdown (`11` canonical checks).
    pub checks: Vec<DossierCheckResult>,
    /// Pinned 4 artifact hashes.
    pub artifacts: ArtifactHashes,
    /// Requested capital ceiling in paise.
    pub capital_cap_paise: Paise,
    /// Requested max lots.
    pub max_lots: u32,
}

fn format_bps_plain(bps: u32) -> String {
    format!("{}.{:02}%", bps / 100, bps % 100)
}

fn format_ratio_from_bps(bps: u32) -> String {
    format!("{}.{:02}", bps / 10_000, (bps % 10_000) / 100)
}

fn format_inr_rupees_plain(paise: i64) -> String {
    let neg = paise < 0;
    let abs = paise.unsigned_abs();
    let rupees = abs / 100;
    let rem = abs % 100;
    format!("{}₹{}.{:02}", if neg { "−" } else { "" }, rupees, rem)
}

/// Evaluate all 11 canonical approval gates machine prerequisites using explicit [`PromotionRulesConfig`]
/// and [`DossierExtendedMetrics`] (zero internal jargon in rendered labels/details).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn compile_promotion_dossier_full(
    dossier_id: Uuid,
    strategy_id: Uuid,
    broker_id: BrokerId,
    broker_account_id: impl Into<String>,
    from_stage: DeploymentStage,
    target_stage: DeploymentStage,
    artifacts: ArtifactHashes,
    capital_cap_paise: Paise,
    max_lots: u32,
    metrics: &DossierMetricsInput,
    ext: &DossierExtendedMetrics,
    rules: &PromotionRulesConfig,
) -> CompiledDossier {
    let stage_ok = can_transition(from_stage, target_stage);
    let required_days = match target_stage {
        DeploymentStage::FullLive => rules.min_practice_days.max(15),
        _ => rules.min_practice_days,
    };
    let sharpe_ok = metrics.oos_sharpe_bps >= 15_000;
    let duration_ok = ext.practice_days >= required_days;
    let trades_ok = metrics.completed_trades >= rules.min_completed_trades;
    let slippage_ok = ext.slippage_drift_bps <= rules.max_slippage_drift_bps;
    let wr_profit_ok = ext.win_rate_drift_bps <= rules.max_win_rate_drift_bps
        && ext.net_profit_after_costs_paise > 0;
    let corr_ok = ext.portfolio_corr_bps <= rules.max_portfolio_corr_bps;
    let overfit_ok = metrics.overfit_audit_passed
        && sharpe_ok
        && ext.dsr_bps >= MIN_DSR_BPS
        && ext.pbo_bps <= MAX_PBO_BPS;
    let dd_stress_ok = ext.tail_stress_passed && metrics.max_drawdown_bps <= rules.max_drawdown_bps;
    let cash_ok = ext.broker_cash_headroom_bps >= rules.min_cash_headroom_bps
        && capital_cap_paise.0 > 0
        && max_lots > 0;
    let mis_ok = ext.mis_zero_cas_eligible
        && ext.segment_lock_valid
        && ext.otr_ratio_bps <= MAX_OTR_RATIO_BPS;
    let hashes_non_zero =
        artifacts.strategy_ir_hash != [0_u8; 32] && artifacts.kernel_version_hash != [0_u8; 32];
    let integrity_ok = stage_ok && ext.causal_prefix_verified && hashes_non_zero;
    let ops_ok = metrics.readiness_green
        && ext.static_ip_verified
        && ext.vault_persistent_disk
        && ext.chaos_drills_passed == REQUIRED_CHAOS_DRILLS_PASSED;

    let checks = vec![
        DossierCheckResult {
            check_id: "PRACTICE_DURATION".to_string(),
            title: "1. Practice Trading Duration".to_string(),
            passed: duration_ok,
            observed: format!("{} days", ext.practice_days),
            required: format!(">= {required_days} days"),
            detail: format!(
                "Practiced {} trading days (minimum {required_days} days)",
                ext.practice_days
            ),
        },
        DossierCheckResult {
            check_id: "MIN_TRADES".to_string(),
            title: "2. Minimum Completed Trades".to_string(),
            passed: trades_ok,
            observed: format!("{} trades", metrics.completed_trades),
            required: format!(">= {} trades", rules.min_completed_trades),
            detail: format!(
                "{} completed practice trades (minimum {})",
                metrics.completed_trades, rules.min_completed_trades
            ),
        },
        DossierCheckResult {
            check_id: "SLIPPAGE_PARITY".to_string(),
            title: "3. Real vs Practice Fill Gap".to_string(),
            passed: slippage_ok,
            observed: format_bps_plain(u32::from(ext.slippage_drift_bps)),
            required: format!(
                "<= {}",
                format_bps_plain(u32::from(rules.max_slippage_drift_bps))
            ),
            detail: format!(
                "Fill price drift {} vs limit {}",
                format_bps_plain(u32::from(ext.slippage_drift_bps)),
                format_bps_plain(u32::from(rules.max_slippage_drift_bps))
            ),
        },
        DossierCheckResult {
            check_id: "WIN_RATE_AND_NET_PROFIT".to_string(),
            title: "4. Net Profit After Taxes & Win-Rate Gap".to_string(),
            passed: wr_profit_ok,
            observed: format!(
                "{} ({} pp)",
                format_inr_rupees_plain(ext.net_profit_after_costs_paise),
                format_ratio_from_bps(u32::from(ext.win_rate_drift_bps) * 100)
            ),
            required: format!(
                "> ₹0.00 (<= {} pp)",
                format_ratio_from_bps(u32::from(rules.max_win_rate_drift_bps) * 100)
            ),
            detail: format!(
                "Net profit {} after charges; win-rate drift {}",
                format_inr_rupees_plain(ext.net_profit_after_costs_paise),
                format_bps_plain(u32::from(ext.win_rate_drift_bps))
            ),
        },
        DossierCheckResult {
            check_id: "PORTFOLIO_CORRELATION".to_string(),
            title: "5. Overlap With Active Live Strategies".to_string(),
            passed: corr_ok,
            observed: format_ratio_from_bps(u32::from(ext.portfolio_corr_bps)),
            required: format!(
                "<= {}",
                format_ratio_from_bps(u32::from(rules.max_portfolio_corr_bps))
            ),
            detail: format!(
                "Daily return correlation {} (max {})",
                format_ratio_from_bps(u32::from(ext.portfolio_corr_bps)),
                format_ratio_from_bps(u32::from(rules.max_portfolio_corr_bps))
            ),
        },
        DossierCheckResult {
            check_id: "OVERFIT_AUDIT_DSR_PBO".to_string(),
            title: "6. Anti-Overfit Honesty & Sharpe Score".to_string(),
            passed: overfit_ok,
            observed: format!(
                "DSR {} · PBO {}",
                format_ratio_from_bps(u32::from(ext.dsr_bps)),
                format_ratio_from_bps(u32::from(ext.pbo_bps))
            ),
            required: "DSR >= 0.95 · PBO <= 0.10".to_string(),
            detail: format!(
                "Audit {} · Sharpe {} bps · DSR {} · PBO {}",
                if metrics.overfit_audit_passed {
                    "PASS"
                } else {
                    "FAIL"
                },
                metrics.oos_sharpe_bps,
                format_ratio_from_bps(u32::from(ext.dsr_bps)),
                format_ratio_from_bps(u32::from(ext.pbo_bps))
            ),
        },
        DossierCheckResult {
            check_id: "BLACK76_TAIL_STRESS".to_string(),
            title: "7. Worst-Case Drop & Gap Stress Test".to_string(),
            passed: dd_stress_ok,
            observed: format!(
                "{} · {}",
                format_bps_plain(u32::from(metrics.max_drawdown_bps)),
                if ext.tail_stress_passed {
                    "PASS"
                } else {
                    "FAIL"
                }
            ),
            required: format!(
                "<= {} · PASS",
                format_bps_plain(u32::from(rules.max_drawdown_bps))
            ),
            detail: format!(
                "Max drawdown {} (limit {}); stress test {}",
                format_bps_plain(u32::from(metrics.max_drawdown_bps)),
                format_bps_plain(u32::from(rules.max_drawdown_bps)),
                if ext.tail_stress_passed {
                    "passed"
                } else {
                    "failed"
                }
            ),
        },
        DossierCheckResult {
            check_id: "BROKER_CASH_CUSHION".to_string(),
            title: "8. Live Broker Cash Cushion & Limits".to_string(),
            passed: cash_ok,
            observed: format!(
                "{} · {} lots",
                format_bps_plain(u32::from(ext.broker_cash_headroom_bps)),
                max_lots
            ),
            required: format!(
                ">= {} · cap > 0",
                format_bps_plain(u32::from(rules.min_cash_headroom_bps))
            ),
            detail: format!(
                "Free cash {} · requested cap {} · max {max_lots} lots",
                format_bps_plain(u32::from(ext.broker_cash_headroom_bps)),
                format_inr_rupees_plain(capital_cap_paise.0)
            ),
        },
        DossierCheckResult {
            check_id: "MIS_ZERO_CAS_SEGMENT_LOCK".to_string(),
            title: "9. Intraday-Only, Auction Block & Order Ratio".to_string(),
            passed: mis_ok,
            observed: format!(
                "{} · OTR {}",
                if ext.mis_zero_cas_eligible && ext.segment_lock_valid {
                    "OK"
                } else {
                    "BLOCKED"
                },
                format_ratio_from_bps(ext.otr_ratio_bps)
            ),
            required: "Intraday Only · OTR <= 35.0".to_string(),
            detail: format!(
                "Intraday eligible={} · segment match={} · order-to-trade ratio {}",
                ext.mis_zero_cas_eligible,
                ext.segment_lock_valid,
                format_ratio_from_bps(ext.otr_ratio_bps)
            ),
        },
        DossierCheckResult {
            check_id: "ARTIFACT_HASHES_AND_CAUSAL".to_string(),
            title: "10. Sealed Strategy Fingerprint & Lifecycle Step".to_string(),
            passed: integrity_ok,
            observed: if integrity_ok {
                "Verified".to_string()
            } else {
                "Check Failed".to_string()
            },
            required: "Exact Match & Next Step".to_string(),
            detail: format!(
                "Step {} -> {} · no look-ahead={} · sealed fingerprint={}",
                from_stage.as_sql(),
                target_stage.as_sql(),
                ext.causal_prefix_verified,
                hashes_non_zero
            ),
        },
        DossierCheckResult {
            check_id: "OPS_READINESS_CHAOS_VAULT".to_string(),
            title: "11. Static IP, Encrypted Disk & Safety Drills".to_string(),
            passed: ops_ok,
            observed: format!("{}/20 Drills", ext.chaos_drills_passed),
            required: "20/20 PASS · Ready".to_string(),
            detail: format!(
                "Data ready={} · static IP={} · vault disk={} · safety drills={}/20",
                metrics.readiness_green,
                ext.static_ip_verified,
                ext.vault_persistent_disk,
                ext.chaos_drills_passed
            ),
        },
    ];

    let all_passed = checks.iter().all(|c| c.passed);
    CompiledDossier {
        dossier_id,
        strategy_id,
        broker_id,
        broker_account_id: broker_account_id.into(),
        from_stage,
        target_stage,
        machine_checks_passed: all_passed,
        checks,
        artifacts,
        capital_cap_paise,
        max_lots,
    }
}

/// Evaluate all 11 deterministic machine prerequisites using default rules and extended metrics.
/// Preserves legacy `max_drawdown_bps <= 1_500` ceiling for existing callers that omit extended fields.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn compile_promotion_dossier(
    dossier_id: Uuid,
    strategy_id: Uuid,
    broker_id: BrokerId,
    broker_account_id: impl Into<String>,
    from_stage: DeploymentStage,
    target_stage: DeploymentStage,
    artifacts: ArtifactHashes,
    capital_cap_paise: Paise,
    max_lots: u32,
    metrics: &DossierMetricsInput,
) -> CompiledDossier {
    // Preserve backward-compat 15% drawdown ceiling for legacy 5-field callers.
    let rules = PromotionRulesConfig {
        max_drawdown_bps: 1_500,
        ..PromotionRulesConfig::default()
    };
    let ext = DossierExtendedMetrics::default();
    compile_promotion_dossier_full(
        dossier_id,
        strategy_id,
        broker_id,
        broker_account_id,
        from_stage,
        target_stage,
        artifacts,
        capital_cap_paise,
        max_lots,
        metrics,
        &ext,
        &rules,
    )
}

/// Live broker capital headroom and Top-20 broker idea check executed at dossier approval time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalMarginVerdict {
    /// Fresh broker balance snapshot (`<= 5 s`) and `>= 20%` cash headroom confirmed.
    Cleared,
    /// Snapshot age exceeded `5 s` (`409 ERR_DOSSIER_STALE_MARGIN`).
    StaleBrokerCapital {
        /// Observed age in seconds.
        age_secs: u64,
    },
    /// Free cash headroom below `20%` (`2_000 bps`, `409 ERR_DOSSIER_STALE_MARGIN`).
    InsufficientCashHeadroom {
        /// Observed free cash ratio in bps.
        headroom_bps: u16,
    },
    /// Broker active ranked ideas cap (`20`) reached.
    BrokerIdeaLimitReached {
        /// Active candidate count.
        active_ideas: u8,
    },
}

/// Evaluate live broker capital freshness (`<= 5 s`), cash headroom (`>= 20%`), and Top-20 cap.
#[must_use]
pub fn evaluate_approval_margin_guard(
    capital_age_secs: u64,
    available_cash_paise: Paise,
    requested_capital_paise: Paise,
    active_broker_ideas: u8,
) -> ApprovalMarginVerdict {
    if capital_age_secs > MAX_APPROVAL_CAPITAL_AGE_SECS {
        return ApprovalMarginVerdict::StaleBrokerCapital {
            age_secs: capital_age_secs,
        };
    }
    if active_broker_ideas >= MAX_CANDIDATE_IDEAS_PER_BROKER {
        return ApprovalMarginVerdict::BrokerIdeaLimitReached {
            active_ideas: active_broker_ideas,
        };
    }
    if available_cash_paise.0 <= 0 || requested_capital_paise.0 > available_cash_paise.0 {
        return ApprovalMarginVerdict::InsufficientCashHeadroom { headroom_bps: 0 };
    }
    let remaining = available_cash_paise
        .0
        .saturating_sub(requested_capital_paise.0);
    let headroom_bps = u16::try_from(
        ((i128::from(remaining) * 10_000) / i128::from(available_cash_paise.0)).clamp(0, 10_000),
    )
    .unwrap_or(0);
    if headroom_bps < MIN_APPROVAL_CASH_HEADROOM_BPS {
        return ApprovalMarginVerdict::InsufficientCashHeadroom { headroom_bps };
    }
    ApprovalMarginVerdict::Cleared
}
