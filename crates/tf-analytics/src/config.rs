//! Strictly bounded integer configuration for analytics & 4-stage readiness gates
//! (`tf-p1-f12-t2`).

use serde::{Deserialize, Serialize};

use crate::dto::MAX_BPS;
use crate::error::AnalyticsError;

/// Validated `[analytics]` threshold configuration (all 20 documented parameters — zero floats).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyticsConfig {
    /// Minimum contiguous missing interval (seconds) recorded as a gap row (`[10..=600]`).
    pub min_gap_detect_secs: u32,
    /// Minimum Silver coverage required for `Backtesting` (`9_500 bps` = `95.0%`).
    pub backtesting_min_coverage_bps: u16,
    /// Minimum `LIVE_REAL + HIST_REAL` share required for `Backtesting` (`8_500 bps`).
    pub backtest_min_real_prov_bps: u16,
    /// Minimum `ATM ± 10` option-chain strike coverage (`9_000 bps` = `90.0%`).
    pub min_option_chain_atm10_bps: u16,
    /// Minimum trading-day history depth for Tier-A equity/index model training (`250`).
    pub train_min_days_tier_a: u16,
    /// Minimum trading-day history depth for MCX commodity model training (`180`).
    pub train_min_days_mcx: u16,
    /// Minimum coverage required for `ModelTraining` (`9_800 bps` = `98.0%`).
    pub train_min_coverage_bps: u16,
    /// Minimum `LIVE_REAL + HIST_REAL` share required for `ModelTraining` (`9_500 bps`).
    pub training_min_real_share_bps: u16,
    /// Minimum distinct market regimes required in model training window (`3`).
    pub train_min_distinct_regimes: u8,
    /// Minimum RL skipped-signal fraction (`500 bps` = `5.0%`).
    pub train_min_rl_skipped_bps: u16,
    /// Minimum connected live broker WebSocket feeds for `PaperTrading` (`2`).
    pub paper_min_ws_connected: u8,
    /// Strict upper bound on latest market tick age for `PaperTrading` (`3_000 ms`).
    pub paper_max_tick_age_ms: u32,
    /// Inclusive upper bound on `LiveBrokerAccountState` age (`30_000 ms`).
    pub live_max_capital_age_ms: u32,
    /// Minimum prior-day Tier-A coverage required for `LiveTrading` (`9_900 bps`).
    pub live_min_prev_day_cov_bps: u16,
    /// Soft warning threshold for SVI p95 IV residual (`150 bps`).
    pub max_svi_p95_residual_bps: u32,
    /// Cross-broker mid-price divergence alert threshold (`25 bps`).
    pub max_cross_broker_diff_bps: u32,
    /// Exchange-vs-local clock skew alert threshold (`250 ms`).
    pub max_clock_skew_ms: u32,
    /// Strikes per side around ATM audited for option-chain health (`10` => `ATM ± 10`).
    pub atm_wing_strikes: u8,
    /// Maximum unacknowledged `Float16` saturation events allowed (`0` in production).
    pub max_float16_sat_count: u32,
    /// Maximum allowed broker WebSocket heartbeat age for Paper/Live (`30 s`).
    pub max_ws_heartbeat_age_secs: u64,
    /// Valkey readiness snapshot TTL ceiling (`120 s` default).
    pub readiness_cache_ttl_secs: u64,
    /// Annualized Data Readiness PostgreSQL metadata footprint cap (`15 MB/yr`).
    pub max_pg_footprint_mb_yr: u32,
}

impl Default for AnalyticsConfig {
    fn default() -> Self {
        Self {
            min_gap_detect_secs: 60,
            backtesting_min_coverage_bps: 9_500,
            backtest_min_real_prov_bps: 8_500,
            min_option_chain_atm10_bps: 9_000,
            train_min_days_tier_a: 250,
            train_min_days_mcx: 180,
            train_min_coverage_bps: 9_800,
            training_min_real_share_bps: 9_500,
            train_min_distinct_regimes: 3,
            train_min_rl_skipped_bps: 500,
            paper_min_ws_connected: 2,
            paper_max_tick_age_ms: 3_000,
            live_max_capital_age_ms: 30_000,
            live_min_prev_day_cov_bps: 9_900,
            max_svi_p95_residual_bps: 150,
            max_cross_broker_diff_bps: 25,
            max_clock_skew_ms: 250,
            atm_wing_strikes: 10,
            max_float16_sat_count: 0,
            max_ws_heartbeat_age_secs: 30,
            readiness_cache_ttl_secs: 120,
            max_pg_footprint_mb_yr: 15,
        }
    }
}

impl AnalyticsConfig {
    /// Validate all threshold bounds at startup, rejecting out-of-range values cleanly.
    pub fn validate(&self) -> Result<(), AnalyticsError> {
        if !(10..=600).contains(&self.min_gap_detect_secs) {
            return Err(AnalyticsError::InvalidConfig(
                "min_gap_detect_secs must be in 10..=600".into(),
            ));
        }
        if !(8_000..=MAX_BPS).contains(&self.backtesting_min_coverage_bps) {
            return Err(AnalyticsError::InvalidConfig(
                "backtesting_min_coverage_bps must be in 8000..=10000".into(),
            ));
        }
        if !(5_000..=MAX_BPS).contains(&self.backtest_min_real_prov_bps) {
            return Err(AnalyticsError::InvalidConfig(
                "backtest_min_real_prov_bps must be in 5000..=10000".into(),
            ));
        }
        if !(7_000..=MAX_BPS).contains(&self.min_option_chain_atm10_bps) {
            return Err(AnalyticsError::InvalidConfig(
                "min_option_chain_atm10_bps must be in 7000..=10000".into(),
            ));
        }
        if !(100..=1_000).contains(&self.train_min_days_tier_a) {
            return Err(AnalyticsError::InvalidConfig(
                "train_min_days_tier_a must be in 100..=1000".into(),
            ));
        }
        if !(60..=1_000).contains(&self.train_min_days_mcx) {
            return Err(AnalyticsError::InvalidConfig(
                "train_min_days_mcx must be in 60..=1000".into(),
            ));
        }
        if !(9_000..=MAX_BPS).contains(&self.train_min_coverage_bps) {
            return Err(AnalyticsError::InvalidConfig(
                "train_min_coverage_bps must be in 9000..=10000".into(),
            ));
        }
        if !(8_000..=MAX_BPS).contains(&self.training_min_real_share_bps) {
            return Err(AnalyticsError::InvalidConfig(
                "training_min_real_share_bps must be in 8000..=10000".into(),
            ));
        }
        if !(2..=6).contains(&self.train_min_distinct_regimes) {
            return Err(AnalyticsError::InvalidConfig(
                "train_min_distinct_regimes must be in 2..=6".into(),
            ));
        }
        if !(500..=5_000).contains(&self.train_min_rl_skipped_bps) {
            return Err(AnalyticsError::InvalidConfig(
                "train_min_rl_skipped_bps must be in 500..=5000".into(),
            ));
        }
        if !(1..=3).contains(&self.paper_min_ws_connected) {
            return Err(AnalyticsError::InvalidConfig(
                "paper_min_ws_connected must be in 1..=3".into(),
            ));
        }
        if !(500..=15_000).contains(&self.paper_max_tick_age_ms) {
            return Err(AnalyticsError::InvalidConfig(
                "paper_max_tick_age_ms must be in 500..=15000".into(),
            ));
        }
        if !(5_000..=60_000).contains(&self.live_max_capital_age_ms) {
            return Err(AnalyticsError::InvalidConfig(
                "live_max_capital_age_ms must be in 5000..=60000".into(),
            ));
        }
        if !(9_500..=MAX_BPS).contains(&self.live_min_prev_day_cov_bps) {
            return Err(AnalyticsError::InvalidConfig(
                "live_min_prev_day_cov_bps must be in 9500..=10000".into(),
            ));
        }
        if !(25..=500).contains(&self.max_svi_p95_residual_bps) {
            return Err(AnalyticsError::InvalidConfig(
                "max_svi_p95_residual_bps must be in 25..=500".into(),
            ));
        }
        if !(5..=200).contains(&self.max_cross_broker_diff_bps) {
            return Err(AnalyticsError::InvalidConfig(
                "max_cross_broker_diff_bps must be in 5..=200".into(),
            ));
        }
        if !(25..=2_000).contains(&self.max_clock_skew_ms) {
            return Err(AnalyticsError::InvalidConfig(
                "max_clock_skew_ms must be in 25..=2000".into(),
            ));
        }
        if !(4..=16).contains(&self.atm_wing_strikes) {
            return Err(AnalyticsError::InvalidConfig(
                "atm_wing_strikes must be in 4..=16".into(),
            ));
        }
        if self.max_ws_heartbeat_age_secs == 0 || self.max_ws_heartbeat_age_secs > 300 {
            return Err(AnalyticsError::InvalidConfig(
                "max_ws_heartbeat_age_secs must be in 1..=300".into(),
            ));
        }
        if !(15..=86_400).contains(&self.readiness_cache_ttl_secs) {
            return Err(AnalyticsError::InvalidConfig(
                "readiness_cache_ttl_secs must be in 15..=86400".into(),
            ));
        }
        if !(5..=50).contains(&self.max_pg_footprint_mb_yr) {
            return Err(AnalyticsError::InvalidConfig(
                "max_pg_footprint_mb_yr must be in 5..=50".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_default_and_rejects_out_of_range_bounds() {
        let ok = AnalyticsConfig::default();
        assert!(ok.validate().is_ok());
        assert_eq!(ok.readiness_cache_ttl_secs, 120);
        assert_eq!(ok.backtesting_min_coverage_bps, 9_500);
        assert_eq!(ok.max_pg_footprint_mb_yr, 15);

        assert!(
            AnalyticsConfig {
                backtesting_min_coverage_bps: 10_001,
                ..ok
            }
            .validate()
            .is_err()
        );
        assert!(
            AnalyticsConfig {
                readiness_cache_ttl_secs: 0,
                ..ok
            }
            .validate()
            .is_err()
        );
        assert!(
            AnalyticsConfig {
                max_ws_heartbeat_age_secs: 999,
                ..ok
            }
            .validate()
            .is_err()
        );
        assert!(
            AnalyticsConfig {
                min_gap_detect_secs: 5,
                ..ok
            }
            .validate()
            .is_err()
        );
        assert!(
            AnalyticsConfig {
                atm_wing_strikes: 20,
                ..ok
            }
            .validate()
            .is_err()
        );
        assert!(
            AnalyticsConfig {
                max_pg_footprint_mb_yr: 100,
                ..ok
            }
            .validate()
            .is_err()
        );
    }
}
