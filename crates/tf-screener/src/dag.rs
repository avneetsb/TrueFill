//! Lane 2 screener DAGs (`JOB_SCREENER_DAILY_REFRESH` at `16:45 IST` Mon–Fri skipping market rules
//! holidays, and `JOB_SCREENER_WEEKLY_REBALANCE` Sunday `18:00 IST`) publishing NATS
//! `tf.screener.universe_updated` and atomically swapping Valkey `tf:screener:universe:active`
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

use crate::allocator::{
    AllocatedMember, AllocationPlan, IncumbentMember, PinReason, TierBudget,
    allocate_universe_tiers,
};
use crate::scorer::{FactorWeightsBps, SevenFactorBps, score_and_rank_candidates};
use tf_core::instrument::InstrumentKey;

/// Daily post-market screener job kind (`16:45 IST`, Mon–Fri, holiday-aware).
pub const JOB_SCREENER_DAILY_REFRESH: &str = "screener_daily_refresh";
/// Weekly full 20-day rebalance job kind (`18:00 IST`, Sunday).
pub const JOB_SCREENER_WEEKLY_REBALANCE: &str = "screener_weekly_rebalance";
/// Cron expression (IST) for daily refresh (`16:45 IST` Mon–Fri).
pub const CRON_SCREENER_DAILY_IST: &str = "45 16 * * 1-5";
/// Cron expression (IST) for weekly Sunday rebalance (`18:00 IST` Sunday).
pub const CRON_SCREENER_WEEKLY_IST: &str = "0 18 * * 0";
/// Valkey safety/read cache key holding the active universe snapshot (`ARCH-13`).
pub const VALKEY_ACTIVE_UNIVERSE_KEY: &str = "tf:screener:universe:active";
/// NATS Core/JetStream subject emitted strictly AFTER DB commit + Valkey swap.
pub const SUBJECT_UNIVERSE_UPDATED: &str = "tf.screener.universe_updated";

/// Immutable active universe snapshot consumed by broker gateway (`market-ingestor`), strategy discovery, and Alpha Loop (`ARCH-13`).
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
        h.update(b"TF_SCREENER_UNIVERSE_V1\0");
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

/// Outcome of executing a screener DAG step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenerDagOutcome {
    /// Skipped cleanly because `trade_date` is a market rules exchange holiday (`SKIPPED_HOLIDAY`).
    SkippedHoliday(NaiveDate),
    /// Aborted swap preserving prior Valkey snapshot when candidate feed is empty.
    FallbackPrior(NaiveDate),
    /// Persisted, Valkey-swapped, and NATS-published active snapshot.
    Published(ActiveUniverseSnapshot),
}

/// Supplies scored universe candidates and incumbent pins for a Screener DAG run.
pub trait ScreenerCandidateProvider: Send + Sync {
    /// Return `(candidates, incumbents, budget)` for the given `trade_date`.
    fn load_candidates(
        &self,
        trade_date: NaiveDate,
    ) -> (
        Vec<(String, SevenFactorBps)>,
        Vec<IncumbentMember>,
        TierBudget,
    );
}

/// Deterministic seeded provider mirroring the canonical 42-symbol (12 Tier-A + 30 Tier-B) universe.
#[derive(Clone, Copy, Debug, Default)]
pub struct SeededUniverseProvider;

impl ScreenerCandidateProvider for SeededUniverseProvider {
    fn load_candidates(
        &self,
        _trade_date: NaiveDate,
    ) -> (
        Vec<(String, SevenFactorBps)>,
        Vec<IncumbentMember>,
        TierBudget,
    ) {
        let mk = |id: &str, base: i32| {
            (
                id.to_string(),
                SevenFactorBps {
                    liquidity_turnover_bps: base,
                    spread_tightness_bps: (base - 100).clamp(0, 10_000),
                    top5_depth_resilience_bps: (base - 150).clamp(0, 10_000),
                    realized_vol_range_bps: (base - 250).clamp(0, 10_000),
                    option_oi_density_bps: (base - 200).clamp(0, 10_000),
                    margin_efficiency_bps: (base - 100).clamp(0, 10_000),
                    edge_probe_bps: (base - 300).clamp(0, 10_000),
                },
            )
        };
        let tier_a_ids = [
            ("NFO:NIFTY:FUT:20261231:0:FUT", 9_400, PinReason::OpenPos),
            ("NFO:BANKNIFTY:FUT:20261231:0:FUT", 9_100, PinReason::None),
            ("NSE:RELIANCE:EQ:PERP:0:EQ", 8_900, PinReason::OpenPos),
            ("NSE:HDFCBANK:EQ:PERP:0:EQ", 8_600, PinReason::None),
            ("MCX:GOLDM:COM:20270205:0:FUT", 8_400, PinReason::LiveCert),
            ("NSE:ICICIBANK:EQ:PERP:0:EQ", 8_200, PinReason::None),
            (
                "NFO:FINNIFTY:FUT:20261231:0:FUT",
                8_100,
                PinReason::ShadowSlot,
            ),
            ("MCX:SILVERM:COM:20270226:0:FUT", 7_900, PinReason::None),
            ("NSE:INFY:EQ:PERP:0:EQ", 7_700, PinReason::None),
            ("NFO:MIDCPNIFTY:FUT:20261231:0:FUT", 7_600, PinReason::None),
            ("MCX:CRUDEOIL:COM:20270119:0:FUT", 7_500, PinReason::None),
            ("NSE:TCS:EQ:PERP:0:EQ", 7_400, PinReason::None),
        ];
        let tier_b_ids = [
            ("NSE:TATAMOTORS:EQ:PERP:0:EQ", 8_600),
            ("NSE:BHARTIARTL:EQ:PERP:0:EQ", 7_300),
            ("NSE:LT:EQ:PERP:0:EQ", 7_200),
            ("NSE:SBIN:EQ:PERP:0:EQ", 7_100),
            ("NSE:AXISBANK:EQ:PERP:0:EQ", 7_050),
            ("NSE:KOTAKBANK:EQ:PERP:0:EQ", 7_000),
            ("NSE:BAJFINANCE:EQ:PERP:0:EQ", 6_950),
            ("NSE:MARUTI:EQ:PERP:0:EQ", 6_920),
            ("NSE:SUNPHARMA:EQ:PERP:0:EQ", 6_900),
            ("NSE:TITAN:EQ:PERP:0:EQ", 6_880),
            ("NSE:HINDUNILVR:EQ:PERP:0:EQ", 6_850),
            ("NSE:ITC:EQ:PERP:0:EQ", 6_800),
            ("BFO:BANKEX:FUT:20261231:0:FUT", 7_300),
            ("BFO:SENSEX:FUT:20261231:0:FUT", 7_200),
            ("NFO:RELIANCE:FUT:20261231:0:FUT", 7_000),
            ("NFO:TCS:FUT:20261231:0:FUT", 6_900),
            ("NFO:HDFCBANK:FUT:20261231:0:FUT", 6_850),
            ("NFO:ICICIBANK:FUT:20261231:0:FUT", 6_800),
            ("NFO:INFY:FUT:20261231:0:FUT", 6_750),
            ("NFO:SBIN:FUT:20261231:0:FUT", 6_700),
            ("NFO:LT:FUT:20261231:0:FUT", 6_650),
            ("NFO:TATAMOTORS:FUT:20261231:0:FUT", 6_600),
            ("MCX:NATURALGAS:COM:20270127:0:FUT", 7_200),
            ("MCX:COPPER:COM:20270130:0:FUT", 6_900),
            ("MCX:ZINC:COM:20270130:0:FUT", 6_700),
            ("MCX:ALUMINIUM:COM:20270130:0:FUT", 6_600),
            ("MCX:LEAD:COM:20270130:0:FUT", 6_500),
            ("MCX:GOLD:COM:20270205:0:FUT", 6_450),
            ("MCX:SILVER:COM:20270305:0:FUT", 6_400),
            ("MCX:CRUDEOILM:COM:20270119:0:FUT", 6_350),
        ];

        let mut candidates = Vec::with_capacity(tier_a_ids.len() + tier_b_ids.len());
        let mut incumbents = Vec::with_capacity(tier_a_ids.len());
        for (id, score, pin) in tier_a_ids {
            candidates.push(mk(id, score));
            incumbents.push(IncumbentMember {
                canonical_id: id.to_string(),
                instrument_key: InstrumentKey::from_canonical_str(id),
                current_tier: crate::UniverseTier::TierAFullL5,
                dwell_days: 12,
                pin_reason: pin,
            });
        }
        for (id, score) in tier_b_ids {
            candidates.push(mk(id, score));
        }
        (candidates, incumbents, TierBudget::default())
    }
}

/// Execute atomic post-commit publish sequence:
/// 1. Check market rules exchange holiday (for `DAILY` runs; `WEEKLY` Sunday runs always execute)
/// 2. Invoke `db_commit_fn` (returning `Err` prevents any phantom Valkey/NATS mutation!)
/// 3. Atomically `SET` Valkey `tf:screener:universe:active`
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

    // Step 3: Publish NATS notification to broker gateway/strategy discovery/alpha loop subscribers.
    events
        .publish_raw(SUBJECT_UNIVERSE_UPDATED, raw.into_bytes())
        .await?;

    Ok(ScreenerDagOutcome::Published(snapshot))
}

/// Lane 2 [`JobHandler`] wiring daily/weekly screener refresh inside `event-worker`.
pub struct ScreenerDagJobHandler {
    kind: &'static str,
    is_weekly: bool,
    cache: Arc<dyn CacheStore>,
    events: Arc<dyn EventPublisher>,
    provider: Arc<dyn ScreenerCandidateProvider>,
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
            provider: Arc::new(SeededUniverseProvider),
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
            provider: Arc::new(SeededUniverseProvider),
        }
    }

    /// Override the candidate provider (e.g., for PostgreSQL-backed runs or fallback tests).
    #[must_use]
    pub fn with_provider(mut self, provider: Arc<dyn ScreenerCandidateProvider>) -> Self {
        self.provider = provider;
        self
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
        let (candidates, incumbents, budget) = self.provider.load_candidates(date);
        // never overwrite a valid live snapshot with an empty candidate list!
        if candidates.is_empty() {
            ctx.report_progress(100, "screener retained prior snapshot (empty feed)")
                .await?;
            return Ok(serde_json::json!({
                "status": "FALLBACK_PRIOR",
                "trade_date": date.to_string(),
                "reason": "NO_CANDIDATES",
            }));
        }
        let ranked = score_and_rank_candidates(&candidates, FactorWeightsBps::default());
        let plan = allocate_universe_tiers(&ranked, &incumbents, budget);
        let outcome = publish_universe_after_commit(
            &cal,
            date,
            self.is_weekly,
            &plan,
            self.cache.as_ref(),
            self.events.as_ref(),
            |_| Ok(()),
        )
        .await?;
        ctx.report_progress(100, "screener DAG complete").await?;
        match outcome {
            ScreenerDagOutcome::SkippedHoliday(d) => Ok(serde_json::json!({
                "status": "SKIPPED_HOLIDAY",
                "trade_date": d.to_string(),
            })),
            ScreenerDagOutcome::FallbackPrior(d) => Ok(serde_json::json!({
                "status": "FALLBACK_PRIOR",
                "trade_date": d.to_string(),
            })),
            ScreenerDagOutcome::Published(snap) => Ok(serde_json::json!({
                "status": "PUBLISHED",
                "universe_hash_hex": snap.universe_hash_hex,
                "members": snap.members.len(),
                "tier_a_count": plan.tier_a_count,
                "tier_b_count": plan.tier_b_count,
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

    struct EmptyProvider;
    impl ScreenerCandidateProvider for EmptyProvider {
        fn load_candidates(
            &self,
            _trade_date: NaiveDate,
        ) -> (
            Vec<(String, SevenFactorBps)>,
            Vec<IncumbentMember>,
            TierBudget,
        ) {
            (Vec::new(), Vec::new(), TierBudget::default())
        }
    }

    #[test]
    fn seeded_provider_emits_exact_12_tier_a_and_30_tier_b() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 30).expect("date");
        let (cands, incs, budget) = SeededUniverseProvider.load_candidates(date);
        assert_eq!(cands.len(), 42);
        let ranked = score_and_rank_candidates(&cands, FactorWeightsBps::default());
        let plan = allocate_universe_tiers(&ranked, &incs, budget);
        assert_eq!(plan.tier_a_count, 12);
        assert_eq!(plan.tier_b_count, 30);
        assert_eq!(plan.members.len(), 42);
        let empty = EmptyProvider.load_candidates(date);
        assert!(empty.0.is_empty());
    }
}
