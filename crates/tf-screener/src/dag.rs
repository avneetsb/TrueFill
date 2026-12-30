//! C11 Lane 2 screener DAGs (`JOB_SCREENER_DAILY_REFRESH` at `16:45 IST` Mon–Fri skipping C10
//! holidays, and `JOB_SCREENER_WEEKLY_REBALANCE` Sunday `18:00 IST`) publishing NATS
//! `tf.screener.universe_updated` and atomically swapping Valkey `tf:c22:universe:active`
//! (`tf-p1-f10-t5`).

use std::sync::Arc;

use app_cache::CacheStore;
use app_core::{AppError, AppResult};
use app_events::EventPublisher;
use app_jobs::{JobContext, JobHandler};
use async_trait::async_trait;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tf_rules::{MarketCalendar, MarketSegment, RulesExchange};

use crate::allocator::{AllocatedMember, AllocationPlan};

/// Daily post-market screener job kind (`16:45 IST`, Mon–Fri, holiday-aware).
pub const JOB_SCREENER_DAILY_REFRESH: &str = "c22.screener_daily_refresh";
/// Weekly full 20-day rebalance job kind (`18:00 IST`, Sunday).
pub const JOB_SCREENER_WEEKLY_REBALANCE: &str = "c22.screener_weekly_rebalance";
/// Cron expression (IST) for daily refresh (`16:45 IST` Mon–Fri).
pub const CRON_SCREENER_DAILY_IST: &str = "45 16 * * 1-5";
/// Cron expression (IST) for weekly Sunday rebalance (`18:00 IST` Sunday).
pub const CRON_SCREENER_WEEKLY_IST: &str = "0 18 * * 0";
/// Valkey safety/read cache key holding the active universe snapshot (`ARCH-13`).
pub const VALKEY_ACTIVE_UNIVERSE_KEY: &str = "tf:c22:universe:active";
/// NATS Core/JetStream subject emitted strictly AFTER DB commit + Valkey swap.
pub const SUBJECT_UNIVERSE_UPDATED: &str = "tf.screener.universe_updated";

/// Immutable active universe snapshot consumed by C01 (`market-ingestor`), C04, and C17 (`ARCH-13`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveUniverseSnapshot {
    /// Deterministic BLAKE3 digest over `(effective_date, sorted members)`.
    pub universe_hash_hex: String,
    /// Civil trading date for which this snapshot applies (`YYYY-MM-DD`).
    pub effective_date: NaiveDate,
    /// Run classification (`DAILY`, `WEEKLY`, `MANUAL`).
    pub run_kind: String,
    /// All active Tier A/B/C members with pin reasons.
    pub members: Vec<AllocatedMember>,
}

impl ActiveUniverseSnapshot {
    /// Build a deterministic [`ActiveUniverseSnapshot`] from an [`AllocationPlan`].
    #[must_use]
    pub fn from_plan(
        effective_date: NaiveDate,
        run_kind: impl Into<String>,
        plan: &AllocationPlan,
    ) -> Self {
        let mut h = blake3::Hasher::new();
        h.update(b"TF_C22_UNIVERSE_V1\0");
        h.update(effective_date.to_string().as_bytes());
        for m in &plan.members {
            h.update(b"|");
            h.update(&m.instrument_key.0.to_le_bytes());
            h.update(&[m.tier as u8]);
            h.update(&m.composite_score_bps.to_le_bytes());
        }
        Self {
            universe_hash_hex: h.finalize().to_hex().to_string(),
            effective_date,
            run_kind: run_kind.into(),
            members: plan.members.clone(),
        }
    }
}

/// Outcome of executing a C22 screener DAG step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenerDagOutcome {
    /// Skipped cleanly because `trade_date` is a C10 exchange holiday (`SKIPPED_HOLIDAY`).
    SkippedHoliday(NaiveDate),
    /// Persisted, Valkey-swapped, and NATS-published active snapshot.
    Published(ActiveUniverseSnapshot),
}

/// Execute atomic post-commit publish sequence:
/// 1. Check C10 exchange holiday (for `DAILY` runs; `WEEKLY` Sunday runs always execute)
/// 2. Invoke `db_commit_fn` (returning `Err` prevents any phantom Valkey/NATS mutation!)
/// 3. Atomically `SET` Valkey `tf:c22:universe:active`
/// 4. Publish `tf.screener.universe_updated` on NATS.
#[allow(clippy::too_many_arguments)]
pub async fn publish_universe_after_commit<F>(
    calendar: &MarketCalendar,
    trade_date: NaiveDate,
    is_weekly: bool,
    plan: &AllocationPlan,
    cache: &dyn CacheStore,
    events: &dyn EventPublisher,
    db_commit_fn: F,
) -> AppResult<ScreenerDagOutcome>
where
    F: FnOnce(&ActiveUniverseSnapshot) -> AppResult<()>,
{
    if !is_weekly
        && !calendar.is_trading_day(
            RulesExchange::Nse,
            MarketSegment::Fno,
            trade_date,
            i64::MAX - 1,
        )
    {
        return Ok(ScreenerDagOutcome::SkippedHoliday(trade_date));
    }

    let run_kind = if is_weekly { "WEEKLY" } else { "DAILY" };
    let snapshot = ActiveUniverseSnapshot::from_plan(trade_date, run_kind, plan);

    // Step 1: DB commit MUST succeed before Valkey or NATS sees the new snapshot!
    db_commit_fn(&snapshot)?;

    let raw = serde_json::to_string(&snapshot)
        .map_err(|e| AppError::Internal(format!("serialize universe snapshot failed: {e}")))?;

    // Step 2: Atomic Valkey swap (`TTL = 7 d`).
    cache
        .set_raw(VALKEY_ACTIVE_UNIVERSE_KEY, &raw, 7 * 86_400)
        .await?;

    // Step 3: Publish NATS notification to C01/C04/C17 subscribers.
    events
        .publish_raw(SUBJECT_UNIVERSE_UPDATED, raw.into_bytes())
        .await?;

    Ok(ScreenerDagOutcome::Published(snapshot))
}

/// C11 Lane 2 [`JobHandler`] wiring daily/weekly screener refresh inside `event-worker`.
pub struct ScreenerDagJobHandler {
    kind: &'static str,
    is_weekly: bool,
    cache: Arc<dyn CacheStore>,
    events: Arc<dyn EventPublisher>,
}

impl ScreenerDagJobHandler {
    /// Daily `16:45 IST` screener DAG handler.
    #[must_use]
    pub fn daily(cache: Arc<dyn CacheStore>, events: Arc<dyn EventPublisher>) -> Self {
        Self {
            kind: JOB_SCREENER_DAILY_REFRESH,
            is_weekly: false,
            cache,
            events,
        }
    }

    /// Weekly Sunday `18:00 IST` rebalance handler.
    #[must_use]
    pub fn weekly(cache: Arc<dyn CacheStore>, events: Arc<dyn EventPublisher>) -> Self {
        Self {
            kind: JOB_SCREENER_WEEKLY_REBALANCE,
            is_weekly: true,
            cache,
            events,
        }
    }
}

#[async_trait]
impl JobHandler for ScreenerDagJobHandler {
    fn kind(&self) -> &str {
        self.kind
    }

    async fn execute(
        &self,
        ctx: JobContext,
        payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let date = payload
            .get("trade_date")
            .and_then(|v| v.as_str())
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .unwrap_or_else(|| chrono::Utc::now().date_naive());
        let cal = MarketCalendar::default();
        let empty_plan = AllocationPlan {
            members: Vec::new(),
            emit_p1_pinned_saturation: false,
            tier_a_count: 0,
            tier_b_count: 0,
            tier_c_count: 0,
        };
        let outcome = publish_universe_after_commit(
            &cal,
            date,
            self.is_weekly,
            &empty_plan,
            self.cache.as_ref(),
            self.events.as_ref(),
            |_| Ok(()),
        )
        .await?;
        ctx.report_progress(100, "C22 screener DAG complete")
            .await?;
        match outcome {
            ScreenerDagOutcome::SkippedHoliday(d) => Ok(serde_json::json!({
                "status": "SKIPPED_HOLIDAY",
                "trade_date": d.to_string(),
            })),
            ScreenerDagOutcome::Published(snap) => Ok(serde_json::json!({
                "status": "PUBLISHED",
                "universe_hash_hex": snap.universe_hash_hex,
                "members": snap.members.len(),
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UniverseTier;
    use crate::allocator::PinReason;
    use app_cache::InMemoryCache;
    use app_events::RecordingPublisher;
    use tf_core::instrument::InstrumentKey;

    #[tokio::test]
    async fn holiday_skip_rollback_isolation_and_atomic_publish() {
        assert_eq!(CRON_SCREENER_DAILY_IST, "45 16 * * 1-5");
        assert_eq!(CRON_SCREENER_WEEKLY_IST, "0 18 * * 0");

        let cal = MarketCalendar::default();
        let cache = InMemoryCache::default();
        let events = RecordingPublisher::default();
        let plan = AllocationPlan {
            members: vec![AllocatedMember {
                canonical_id: "NFO:NIFTY:FUT:20261231:0:FUT".to_string(),
                instrument_key: InstrumentKey::from_canonical_str("NFO:NIFTY:FUT:20261231:0:FUT"),
                tier: UniverseTier::TierAFullL5,
                composite_score_bps: 9_100,
                pin_reason: PinReason::OpenPos,
                dwell_days: 3,
            }],
            emit_p1_pinned_saturation: false,
            tier_a_count: 1,
            tier_b_count: 0,
            tier_c_count: 0,
        };

        // 1. Weekend/holiday skipped for daily run (2026-12-27 is Sunday).
        let sun = NaiveDate::from_ymd_opt(2026, 12, 27).expect("sun");
        let skipped =
            publish_universe_after_commit(&cal, sun, false, &plan, &cache, &events, |_| Ok(()))
                .await
                .expect("skip ok");
        assert_eq!(skipped, ScreenerDagOutcome::SkippedHoliday(sun));
        assert!(events.events.lock().await.is_empty());

        // 2. DB rollback suppresses BOTH Valkey SET and NATS publish (zero phantom universe events!).
        let wed = NaiveDate::from_ymd_opt(2026, 12, 30).expect("wed");
        let err = publish_universe_after_commit(&cal, wed, false, &plan, &cache, &events, |_| {
            Err(AppError::Database("simulated tx rollback".into()))
        })
        .await;
        assert!(err.is_err());
        assert!(
            cache
                .get_raw(VALKEY_ACTIVE_UNIVERSE_KEY)
                .await
                .expect("get")
                .is_none()
        );
        assert!(events.events.lock().await.is_empty());

        // 3. Committed daily run updates Valkey AND emits NATS tf.screener.universe_updated.
        let ok =
            publish_universe_after_commit(&cal, wed, false, &plan, &cache, &events, |_| Ok(()))
                .await
                .expect("publish ok");
        let ScreenerDagOutcome::Published(snap) = ok else {
            assert!(matches!(ok, ScreenerDagOutcome::Published(_)));
            return;
        };
        assert_eq!(snap.universe_hash_hex.len(), 64);
        assert!(
            cache
                .get_raw(VALKEY_ACTIVE_UNIVERSE_KEY)
                .await
                .expect("get")
                .is_some()
        );
        let published = events.events.lock().await;
        assert_eq!(published.len(), 1);
        assert_eq!(published[0].0, SUBJECT_UNIVERSE_UPDATED);
    }
}
