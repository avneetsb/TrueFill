//! Strictly bounded integer configuration for C23 analytics & 4-stage readiness gates (`tf-p1-f12-t2`).

use serde::{Deserialize, Serialize};

use crate::dto::MAX_BPS;
use crate::error::AnalyticsError;

/// Validated C23 threshold configuration (integer bps, counts, and seconds — zero floats).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyticsConfig {
    /// Minimum Silver coverage required for `Backtesting` (`9_800 bps` = `98.0%`).
    pub backtesting_min_coverage_bps: u16,
    /// Minimum `LIVE_REAL + HIST_REAL` share required for `ModelTraining` (`9_800 bps` = `98.0%`).
    pub training_min_real_share_bps: u16,
    /// Minimum `ATM ± 10` option-chain strike coverage (`9_500 bps` = `95.0%`).
    pub min_option_chain_atm10_bps: u16,
    /// Maximum unacknowledged `Float16` saturation events allowed (`0` in production).
    pub max_float16_sat_count: u32,
    /// Maximum allowed broker WebSocket heartbeat age for Paper/Live (`30 s`).
    pub max_ws_heartbeat_age_secs: u64,
    /// Valkey readiness snapshot TTL ceiling (`3_600 s` default).
    pub readiness_cache_ttl_secs: u64,
}

impl Default for AnalyticsConfig {
    fn default() -> Self {
        Self {
            backtesting_min_coverage_bps: 9_800,
            training_min_real_share_bps: 9_800,
            min_option_chain_atm10_bps: 9_500,
            max_float16_sat_count: 0,
            max_ws_heartbeat_age_secs: 30,
            readiness_cache_ttl_secs: 3_600,
        }
    }
}

impl AnalyticsConfig {
    /// Validate all threshold bounds at startup, rejecting out-of-range bps or zero TTLs.
    pub fn validate(&self) -> Result<(), AnalyticsError> {
        if self.backtesting_min_coverage_bps > MAX_BPS || self.backtesting_min_coverage_bps < 5_000
        {
            return Err(AnalyticsError::InvalidConfig(
                "backtesting_min_coverage_bps must be in 5000..=10000".into(),
            ));
        }
        if self.training_min_real_share_bps > MAX_BPS || self.training_min_real_share_bps < 5_000 {
            return Err(AnalyticsError::InvalidConfig(
                "training_min_real_share_bps must be in 5000..=10000".into(),
            ));
        }
        if self.min_option_chain_atm10_bps > MAX_BPS || self.min_option_chain_atm10_bps < 5_000 {
            return Err(AnalyticsError::InvalidConfig(
                "min_option_chain_atm10_bps must be in 5000..=10000".into(),
            ));
        }
        if self.max_ws_heartbeat_age_secs == 0 || self.max_ws_heartbeat_age_secs > 300 {
            return Err(AnalyticsError::InvalidConfig(
                "max_ws_heartbeat_age_secs must be in 1..=300".into(),
            ));
        }
        if self.readiness_cache_ttl_secs == 0 || self.readiness_cache_ttl_secs > 86_400 {
            return Err(AnalyticsError::InvalidConfig(
                "readiness_cache_ttl_secs must be in 1..=86400".into(),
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

        let bad_bps = AnalyticsConfig {
            backtesting_min_coverage_bps: 10_001,
            ..ok
        };
        assert!(bad_bps.validate().is_err());

        let bad_ttl = AnalyticsConfig {
            readiness_cache_ttl_secs: 0,
            ..ok
        };
        assert!(bad_ttl.validate().is_err());

        let bad_hb = AnalyticsConfig {
            max_ws_heartbeat_age_secs: 999,
            ..ok
        };
        assert!(bad_hb.validate().is_err());
    }
}
