//! Cross-field bounds validator and shadowed-override warning detector (`tf-p2-f3-t2`).

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::schema::{POLICY_SCHEMA_VERSION_V1, PolicyRule, PolicySet};

/// Diagnostic emitted when a broker or strategy override declares a looser value than `global`
/// and is therefore shadowed under `Strictest-Wins` composition (`EC-C16-08`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShadowedRuleWarning {
    /// Override scope label (e.g. `"broker:1"`, `"strategy:7"`).
    pub scope: String,
    /// Dot-delimited field path.
    pub field_path: String,
    /// Declared value in the child scope.
    pub declared_value: String,
    /// Stricter effective value inherited from `global`.
    pub effective_value: String,
    /// Layer that shadowed the child override (`"global"`).
    pub shadowed_by: String,
}

/// Typed validation error returned by [`PolicySet::validate`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum PolicyValidationError {
    /// Unsupported `schema_version` (must equal `1`).
    #[error("unsupported policy schema_version {0}; expected 1")]
    UnsupportedSchemaVersion(u16),
    /// `version` must be `>= 1`.
    #[error("policy version must be >= 1")]
    InvalidVersion,
    /// `policy_hash` does not match canonical BLAKE3 digest.
    #[error("policy_hash mismatch against canonical serialized policy")]
    PolicyHashMismatch,
    /// Field value outside C16 §2.3 `[min..=max]` bounds.
    #[error("policy bound violated at {scope}.{field}: {detail}")]
    OutOfBounds {
        /// Scope label.
        scope: String,
        /// Field name.
        field: &'static str,
        /// Human-readable bound message.
        detail: String,
    },
    /// Loss hierarchy violated (`max_daily <= max_weekly <= max_monthly <= deployable_capital`).
    #[error("loss hierarchy violated at {scope}: {detail}")]
    InvalidLossHierarchy {
        /// Scope label.
        scope: String,
        /// Detailed comparison failure.
        detail: String,
    },
    /// Unsorted, empty, or overlapping `TimeWindowIst` entries.
    #[error("invalid entry time windows at {scope}: {detail}")]
    InvalidTimeWindows {
        /// Scope label.
        scope: String,
        /// Detailed ordering/overlap error.
        detail: String,
    },
    /// Unsorted or invalid `drawdown_step_down` tiers.
    #[error("invalid drawdown_step_down at {scope}: {detail}")]
    InvalidDrawdownLadder {
        /// Scope label.
        scope: String,
        /// Detailed tier error.
        detail: String,
    },
}

fn check_u16_range(
    scope: &str,
    field: &'static str,
    val: u16,
    min: u16,
    max: u16,
) -> Result<(), PolicyValidationError> {
    if !(min..=max).contains(&val) {
        return Err(PolicyValidationError::OutOfBounds {
            scope: scope.to_string(),
            field,
            detail: format!("got {val}, expected [{min}..={max}]"),
        });
    }
    Ok(())
}

fn check_u32_range(
    scope: &str,
    field: &'static str,
    val: u32,
    min: u32,
    max: u32,
) -> Result<(), PolicyValidationError> {
    if !(min..=max).contains(&val) {
        return Err(PolicyValidationError::OutOfBounds {
            scope: scope.to_string(),
            field,
            detail: format!("got {val}, expected [{min}..={max}]"),
        });
    }
    Ok(())
}

fn check_u8_range(
    scope: &str,
    field: &'static str,
    val: u8,
    min: u8,
    max: u8,
) -> Result<(), PolicyValidationError> {
    if !(min..=max).contains(&val) {
        return Err(PolicyValidationError::OutOfBounds {
            scope: scope.to_string(),
            field,
            detail: format!("got {val}, expected [{min}..={max}]"),
        });
    }
    Ok(())
}

fn validate_rule(scope: &str, rule: &PolicyRule) -> Result<(), PolicyValidationError> {
    let cap = &rule.capital;
    let risk = &rule.risk;
    let beh = &rule.behavior;
    let auto = &rule.autonomy;

    if cap.backtest_initial_capital_paise.0 <= 0 {
        return Err(PolicyValidationError::OutOfBounds {
            scope: scope.to_string(),
            field: "capital.backtest_initial_capital_paise",
            detail: "must be > 0".to_string(),
        });
    }
    if let Some(opt_cap) = cap.optional_max_deploy_cap_paise
        && opt_cap.0 <= 0
    {
        return Err(PolicyValidationError::OutOfBounds {
            scope: scope.to_string(),
            field: "capital.optional_max_deploy_cap_paise",
            detail: "must be > 0 when present".to_string(),
        });
    }
    check_u8_range(
        scope,
        "capital.max_candidate_ideas_per_broker",
        cap.max_candidate_ideas_per_broker,
        1,
        20,
    )?;
    check_u16_range(
        scope,
        "capital.min_conviction_bps",
        cap.min_conviction_bps,
        7_000,
        9_500,
    )?;
    check_u16_range(
        scope,
        "capital.max_pairwise_corr_bps",
        cap.max_pairwise_corr_bps,
        3_000,
        9_000,
    )?;
    check_u16_range(
        scope,
        "capital.min_free_cash_buffer_bps",
        cap.min_free_cash_buffer_bps,
        500,
        9_000,
    )?;

    check_u16_range(
        scope,
        "risk.max_risk_per_trade_bps",
        risk.max_risk_per_trade_bps,
        10,
        1_000,
    )?;
    check_u16_range(
        scope,
        "risk.max_daily_loss_bps",
        risk.max_daily_loss_bps,
        25,
        2_000,
    )?;
    check_u16_range(
        scope,
        "risk.max_trailing_drawdown_bps",
        risk.max_trailing_drawdown_bps,
        100,
        5_000,
    )?;
    check_u8_range(
        scope,
        "risk.consec_loss_cooloff_trigger",
        risk.consec_loss_cooloff_trigger,
        1,
        20,
    )?;
    check_u32_range(
        scope,
        "risk.consec_loss_cooloff_secs",
        risk.consec_loss_cooloff_secs,
        300,
        86_400,
    )?;
    check_u8_range(
        scope,
        "risk.cooloff_eod_after_triggers",
        risk.cooloff_eod_after_triggers,
        1,
        5,
    )?;

    let deployable_cap = cap
        .optional_max_deploy_cap_paise
        .unwrap_or(cap.backtest_initial_capital_paise)
        .0;
    if risk.max_daily_loss_paise.0 <= 0
        || risk.max_daily_loss_paise.0 > risk.max_weekly_loss_paise.0
        || risk.max_weekly_loss_paise.0 > risk.max_monthly_loss_paise.0
        || risk.max_monthly_loss_paise.0 > deployable_cap
    {
        return Err(PolicyValidationError::InvalidLossHierarchy {
            scope: scope.to_string(),
            detail: format!(
                "expected 0 < daily({}) <= weekly({}) <= monthly({}) <= deployable_cap({deployable_cap})",
                risk.max_daily_loss_paise.0,
                risk.max_weekly_loss_paise.0,
                risk.max_monthly_loss_paise.0
            ),
        });
    }

    // Drawdown step-down ladder must be strictly increasing by drawdown_bps and valid multipliers.
    let mut prev_dd: Option<u16> = None;
    for tier in &risk.drawdown_step_down {
        if tier.size_multiplier_bps > 10_000 {
            return Err(PolicyValidationError::InvalidDrawdownLadder {
                scope: scope.to_string(),
                detail: format!(
                    "size_multiplier_bps {} exceeds 10_000",
                    tier.size_multiplier_bps
                ),
            });
        }
        if let Some(p) = prev_dd
            && tier.drawdown_bps <= p
        {
            return Err(PolicyValidationError::InvalidDrawdownLadder {
                scope: scope.to_string(),
                detail: format!(
                    "drawdown_bps must be strictly ascending ({p} then {})",
                    tier.drawdown_bps
                ),
            });
        }
        prev_dd = Some(tier.drawdown_bps);
    }

    check_u16_range(
        scope,
        "behavior.max_entries_per_day",
        beh.max_entries_per_day,
        1,
        500,
    )?;
    check_u16_range(
        scope,
        "behavior.max_total_orders_per_day",
        beh.max_total_orders_per_day,
        1,
        2_000,
    )?;
    check_u16_range(
        scope,
        "behavior.max_entries_per_hour",
        beh.max_entries_per_hour,
        1,
        100,
    )?;
    check_u16_range(
        scope,
        "behavior.max_concurrent_positions",
        beh.max_concurrent_positions,
        1,
        100,
    )?;
    check_u32_range(
        scope,
        "behavior.min_l5_top5_qty",
        beh.min_l5_top5_qty,
        1,
        1_000_000,
    )?;
    check_u16_range(
        scope,
        "behavior.max_l5_spread_bps",
        beh.max_l5_spread_bps,
        1,
        500,
    )?;

    // Non-overlapping sorted IST time windows.
    let mut prev_end: Option<u32> = None;
    for w in &beh.allowed_entry_windows_ist {
        if w.start_sec_ist >= w.end_sec_ist || w.end_sec_ist > 86_400 {
            return Err(PolicyValidationError::InvalidTimeWindows {
                scope: scope.to_string(),
                detail: format!(
                    "window [{}, {}) must satisfy start < end <= 86400",
                    w.start_sec_ist, w.end_sec_ist
                ),
            });
        }
        if let Some(pe) = prev_end
            && w.start_sec_ist < pe
        {
            return Err(PolicyValidationError::InvalidTimeWindows {
                scope: scope.to_string(),
                detail: format!(
                    "overlapping or unsorted windows: previous end {pe} > next start {}",
                    w.start_sec_ist
                ),
            });
        }
        prev_end = Some(w.end_sec_ist);
    }

    if !(0..=10_000_000_000_i64).contains(&auto.auto_execute_max_notional.0) {
        return Err(PolicyValidationError::OutOfBounds {
            scope: scope.to_string(),
            field: "autonomy.auto_execute_max_notional",
            detail: format!(
                "got {}, expected [0..=10_000_000_000]",
                auto.auto_execute_max_notional.0
            ),
        });
    }
    check_u32_range(
        scope,
        "autonomy.action_center_approval_ttl_secs",
        auto.action_center_approval_ttl_secs,
        10,
        600,
    )?;

    Ok(())
}

fn collect_shadowed_warnings(
    scope: &str,
    global: &PolicyRule,
    child: &PolicyRule,
    out: &mut Vec<ShadowedRuleWarning>,
) {
    let mut push = |field: &str, declared: String, effective: String| {
        out.push(ShadowedRuleWarning {
            scope: scope.to_string(),
            field_path: field.to_string(),
            declared_value: declared,
            effective_value: effective,
            shadowed_by: "global".to_string(),
        });
    };

    if child.capital.max_broker_allocation_paise > global.capital.max_broker_allocation_paise {
        push(
            "capital.max_broker_allocation_paise",
            child.capital.max_broker_allocation_paise.0.to_string(),
            global.capital.max_broker_allocation_paise.0.to_string(),
        );
    }
    if child.capital.max_strategy_allocation_paise > global.capital.max_strategy_allocation_paise {
        push(
            "capital.max_strategy_allocation_paise",
            child.capital.max_strategy_allocation_paise.0.to_string(),
            global.capital.max_strategy_allocation_paise.0.to_string(),
        );
    }
    if child.capital.max_single_order_notional > global.capital.max_single_order_notional {
        push(
            "capital.max_single_order_notional",
            child.capital.max_single_order_notional.0.to_string(),
            global.capital.max_single_order_notional.0.to_string(),
        );
    }
    if child.capital.min_free_cash_buffer_bps < global.capital.min_free_cash_buffer_bps {
        push(
            "capital.min_free_cash_buffer_bps",
            child.capital.min_free_cash_buffer_bps.to_string(),
            global.capital.min_free_cash_buffer_bps.to_string(),
        );
    }
    if child.risk.max_daily_loss_paise > global.risk.max_daily_loss_paise {
        push(
            "risk.max_daily_loss_paise",
            child.risk.max_daily_loss_paise.0.to_string(),
            global.risk.max_daily_loss_paise.0.to_string(),
        );
    }
    if child.risk.max_risk_per_trade_paise > global.risk.max_risk_per_trade_paise {
        push(
            "risk.max_risk_per_trade_paise",
            child.risk.max_risk_per_trade_paise.0.to_string(),
            global.risk.max_risk_per_trade_paise.0.to_string(),
        );
    }
    if child.risk.consec_loss_cooloff_secs < global.risk.consec_loss_cooloff_secs {
        push(
            "risk.consec_loss_cooloff_secs",
            child.risk.consec_loss_cooloff_secs.to_string(),
            global.risk.consec_loss_cooloff_secs.to_string(),
        );
    }
    if child.behavior.max_entries_per_day > global.behavior.max_entries_per_day {
        push(
            "behavior.max_entries_per_day",
            child.behavior.max_entries_per_day.to_string(),
            global.behavior.max_entries_per_day.to_string(),
        );
    }
    if child.behavior.max_l5_spread_bps > global.behavior.max_l5_spread_bps {
        push(
            "behavior.max_l5_spread_bps",
            child.behavior.max_l5_spread_bps.to_string(),
            global.behavior.max_l5_spread_bps.to_string(),
        );
    }
    if child.behavior.min_l5_top5_qty < global.behavior.min_l5_top5_qty {
        push(
            "behavior.min_l5_top5_qty",
            child.behavior.min_l5_top5_qty.to_string(),
            global.behavior.min_l5_top5_qty.to_string(),
        );
    }
    if child.behavior.allow_naked_short_expiry_day && !global.behavior.allow_naked_short_expiry_day
    {
        push(
            "behavior.allow_naked_short_expiry_day",
            "true".to_string(),
            "false".to_string(),
        );
    }
    if child.autonomy.execution_mode > global.autonomy.execution_mode {
        push(
            "autonomy.execution_mode",
            format!("{:?}", child.autonomy.execution_mode),
            format!("{:?}", global.autonomy.execution_mode),
        );
    }
    if child.autonomy.auto_execute_max_notional > global.autonomy.auto_execute_max_notional {
        push(
            "autonomy.auto_execute_max_notional",
            child.autonomy.auto_execute_max_notional.0.to_string(),
            global.autonomy.auto_execute_max_notional.0.to_string(),
        );
    }
}

impl PolicySet {
    /// Validate schema version, BLAKE3 hash integrity, all C16 §2.3 bounds, loss hierarchy,
    /// time-window ordering, and return any shadowed override warnings.
    pub fn validate(&self) -> Result<Vec<ShadowedRuleWarning>, PolicyValidationError> {
        if self.schema_version != POLICY_SCHEMA_VERSION_V1 {
            return Err(PolicyValidationError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        if self.version == 0 {
            return Err(PolicyValidationError::InvalidVersion);
        }
        if self.policy_hash != self.compute_canonical_hash() {
            return Err(PolicyValidationError::PolicyHashMismatch);
        }

        validate_rule("global", &self.global)?;

        let mut warnings = Vec::new();
        for (broker, rule) in &self.by_broker {
            let scope = format!("broker:{}", *broker as u8);
            validate_rule(&scope, rule)?;
            collect_shadowed_warnings(&scope, &self.global, rule, &mut warnings);
        }
        for (strat_id, rule) in &self.by_strategy {
            let scope = format!("strategy:{strat_id}");
            validate_rule(&scope, rule)?;
            collect_shadowed_warnings(&scope, &self.global, rule, &mut warnings);
        }
        Ok(warnings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::TimeWindowIst;
    use tf_core::Paise;

    #[test]
    fn validates_default_constitution_and_detects_shadowed_overrides() {
        let mut p = PolicySet::default_constitution();
        let warnings = p.validate().expect("default constitution valid");
        assert!(warnings.is_empty());

        let mut looser_strat = p.global.clone();
        looser_strat.capital.max_strategy_allocation_paise = Paise(100_000_000);
        p.by_strategy.insert(7, looser_strat);
        p = p.with_computed_hash();

        let warnings = p.validate().expect("shadowed override still valid");
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].scope, "strategy:7");
        assert_eq!(
            warnings[0].field_path,
            "capital.max_strategy_allocation_paise"
        );
    }

    #[test]
    fn rejects_invalid_loss_hierarchy_overlapping_windows_and_hash_tamper() {
        let mut bad_loss = PolicySet::default_constitution();
        bad_loss.global.risk.max_daily_loss_paise = Paise(20_000_000);
        bad_loss.global.risk.max_weekly_loss_paise = Paise(12_500_000);
        bad_loss = bad_loss.with_computed_hash();
        assert!(matches!(
            bad_loss.validate(),
            Err(PolicyValidationError::InvalidLossHierarchy { .. })
        ));

        let mut bad_win = PolicySet::default_constitution();
        bad_win.global.behavior.allowed_entry_windows_ist = vec![
            TimeWindowIst {
                start_sec_ist: 33_600,
                end_sec_ist: 40_000,
            },
            TimeWindowIst {
                start_sec_ist: 39_000,
                end_sec_ist: 45_000,
            },
        ];
        bad_win = bad_win.with_computed_hash();
        assert!(matches!(
            bad_win.validate(),
            Err(PolicyValidationError::InvalidTimeWindows { .. })
        ));

        let mut tampered = PolicySet::default_constitution();
        tampered.global.risk.max_daily_loss_paise = Paise(4_000_000);
        assert_eq!(
            tampered.validate(),
            Err(PolicyValidationError::PolicyHashMismatch)
        );
    }
}
