//! Per-broker token-bucket rate budgets for `HIST_BACKFILL` (`tf-p1-f13-t5`):
//! - Zerodha `<= 2 req/s`
//! - Dhan `<= 3 req/s`
//! - Fyers `<= 4 req/s` (Standard) / `<= 7 req/s` (Prime)
//!
//! Strictly isolated from `EXEC_HOT` order-placement REST capacity and honors HTTP `429 Retry-After`
//! with capped full-jitter backoff.

use crate::ws_lanes::FyersPlanTier;
use std::collections::HashMap;
use tf_core::broker::BrokerId;

/// Hard REST `HIST_BACKFILL` ceiling for Zerodha (`2 req/s`).
pub const ZERODHA_BACKFILL_RPS: u32 = 2;
/// Hard REST `HIST_BACKFILL` ceiling for Dhan (`3 req/s`).
pub const DHAN_BACKFILL_RPS: u32 = 3;
/// Hard REST `HIST_BACKFILL` ceiling for Fyers Standard (`4 req/s`).
pub const FYERS_STANDARD_BACKFILL_RPS: u32 = 4;
/// Hard REST `HIST_BACKFILL` ceiling for Fyers Prime (`7 req/s`).
pub const FYERS_PRIME_BACKFILL_RPS: u32 = 7;

/// Return the hard `HIST_BACKFILL` REST requests-per-second ceiling for `(broker, tier)`.
#[must_use]
pub const fn backfill_rps_limit(broker: BrokerId, tier: FyersPlanTier) -> u32 {
    match (broker, tier) {
        (BrokerId::Zerodha, _) => ZERODHA_BACKFILL_RPS,
        (BrokerId::Dhan, _) => DHAN_BACKFILL_RPS,
        (BrokerId::Fyers, FyersPlanTier::Prime) => FYERS_PRIME_BACKFILL_RPS,
        (BrokerId::Fyers, _) => FYERS_STANDARD_BACKFILL_RPS,
        (BrokerId::Sim, _) => 100,
    }
}

/// Outcome of requesting one `HIST_BACKFILL` REST token from [`BrokerRateBudget`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetGrant {
    /// Request permitted immediately without borrowing from `EXEC_HOT` REST quota.
    Allowed,
    /// Caller MUST wait `wait_ms` milliseconds before retrying (bucket empty or `429` cooldown).
    RateLimited {
        /// Wait duration in milliseconds.
        wait_ms: u64,
    },
}

#[derive(Debug, Clone)]
struct TokenBucketState {
    rps_limit: u32,
    tokens_milli: u64, // scaled by 1_000 (1_000 = 1 full request token)
    last_refill_ms: u64,
    cooldown_until_ms: u64,
}

/// Isolated per-(broker, plan_tier) token bucket governing `HIST_BACKFILL` REST polling.
#[derive(Debug, Default)]
pub struct BrokerRateBudget {
    buckets: HashMap<(BrokerId, FyersPlanTier), TokenBucketState>,
}

impl BrokerRateBudget {
    /// Attempt to consume 1 `HIST_BACKFILL` REST token at monotonic timestamp `now_ms`.
    pub fn try_acquire(
        &mut self,
        broker: BrokerId,
        tier: FyersPlanTier,
        now_ms: u64,
    ) -> BudgetGrant {
        let rps = backfill_rps_limit(broker, tier).max(1);
        let cap_milli = u64::from(rps).saturating_mul(1_000);
        let bucket = self
            .buckets
            .entry((broker, tier))
            .or_insert_with(|| TokenBucketState {
                rps_limit: rps,
                tokens_milli: cap_milli,
                last_refill_ms: now_ms,
                cooldown_until_ms: 0,
            });

        if now_ms < bucket.cooldown_until_ms {
            return BudgetGrant::RateLimited {
                wait_ms: bucket.cooldown_until_ms - now_ms,
            };
        }

        // Refill linearly: rps tokens per 1_000 ms => `elapsed_ms * rps` milli-tokens.
        let elapsed_ms = now_ms.saturating_sub(bucket.last_refill_ms);
        if elapsed_ms > 0 {
            let added = elapsed_ms.saturating_mul(u64::from(bucket.rps_limit));
            bucket.tokens_milli = bucket.tokens_milli.saturating_add(added).min(cap_milli);
            bucket.last_refill_ms = now_ms;
        }

        if bucket.tokens_milli >= 1_000 {
            bucket.tokens_milli -= 1_000;
            BudgetGrant::Allowed
        } else {
            let deficit = 1_000 - bucket.tokens_milli;
            let wait_ms = deficit.div_ceil(u64::from(bucket.rps_limit)).max(1);
            BudgetGrant::RateLimited { wait_ms }
        }
    }

    /// Record an upstream HTTP `429 Retry-After` response, adding deterministic jitter backoff.
    pub fn record_http_429(
        &mut self,
        broker: BrokerId,
        tier: FyersPlanTier,
        now_ms: u64,
        retry_after_secs: u64,
        jitter_seed: u64,
    ) -> u64 {
        let base_ms = retry_after_secs.clamp(1, 300).saturating_mul(1_000);
        let jitter_ms = (jitter_seed.wrapping_mul(2_654_435_761) >> 16) % 500;
        let cooldown_ms = base_ms.saturating_add(jitter_ms);
        let rps = backfill_rps_limit(broker, tier).max(1);
        let bucket = self
            .buckets
            .entry((broker, tier))
            .or_insert_with(|| TokenBucketState {
                rps_limit: rps,
                tokens_milli: 0,
                last_refill_ms: now_ms,
                cooldown_until_ms: 0,
            });
        bucket.tokens_milli = 0;
        bucket.cooldown_until_ms = now_ms.saturating_add(cooldown_ms);
        cooldown_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_exact_per_broker_backfill_rps_and_429_cooldown() {
        let mut budget = BrokerRateBudget::default();

        // Zerodha <= 2 req/s
        assert_eq!(
            budget.try_acquire(BrokerId::Zerodha, FyersPlanTier::Default, 1_000),
            BudgetGrant::Allowed
        );
        assert_eq!(
            budget.try_acquire(BrokerId::Zerodha, FyersPlanTier::Default, 1_000),
            BudgetGrant::Allowed
        );
        assert!(matches!(
            budget.try_acquire(BrokerId::Zerodha, FyersPlanTier::Default, 1_000),
            BudgetGrant::RateLimited { wait_ms } if wait_ms >= 500
        ));
        // After 500 ms, 1 token has refilled (2 req/s).
        assert_eq!(
            budget.try_acquire(BrokerId::Zerodha, FyersPlanTier::Default, 1_500),
            BudgetGrant::Allowed
        );

        // Dhan <= 3 req/s
        for _ in 0..3 {
            assert_eq!(
                budget.try_acquire(BrokerId::Dhan, FyersPlanTier::Default, 2_000),
                BudgetGrant::Allowed
            );
        }
        assert!(matches!(
            budget.try_acquire(BrokerId::Dhan, FyersPlanTier::Default, 2_000),
            BudgetGrant::RateLimited { .. }
        ));

        // Fyers Standard <= 4 req/s vs Prime <= 7 req/s
        for _ in 0..4 {
            assert_eq!(
                budget.try_acquire(BrokerId::Fyers, FyersPlanTier::Standard, 3_000),
                BudgetGrant::Allowed
            );
        }
        assert!(matches!(
            budget.try_acquire(BrokerId::Fyers, FyersPlanTier::Standard, 3_000),
            BudgetGrant::RateLimited { .. }
        ));

        for _ in 0..7 {
            assert_eq!(
                budget.try_acquire(BrokerId::Fyers, FyersPlanTier::Prime, 3_000),
                BudgetGrant::Allowed
            );
        }
        assert!(matches!(
            budget.try_acquire(BrokerId::Fyers, FyersPlanTier::Prime, 3_000),
            BudgetGrant::RateLimited { .. }
        ));

        // HTTP 429 Retry-After pauses further calls until cooldown expires.
        let cd = budget.record_http_429(BrokerId::Dhan, FyersPlanTier::Default, 5_000, 3, 42);
        assert!((3_000..3_500).contains(&cd));
        assert!(matches!(
            budget.try_acquire(BrokerId::Dhan, FyersPlanTier::Default, 6_000),
            BudgetGrant::RateLimited { .. }
        ));
    }
}
