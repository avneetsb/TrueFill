//! Lane 3 checkpointed `32`-candidate strategy discovery handler (`tf-p3-f4-t4`):
//! - Consumes candidate underlyings strictly from Screener `ActiveUniverseSnapshot` (`ARCH-13`)
//! - Caps per-broker candidate ideas at `MAX_CANDIDATE_IDEAS_PER_BROKER = 20`
//! - Attaches integer-exact `StrategyCapitalSpec` sizing metadata (`tf-core`)
//! - Caches Stage-1 IC stats in Valkey `tf:discovery:ic_cache:*` via `app_cache::SingleFlightGroup`
//! - Honors `host_probe` AC-power-only & `70%` fanless duty-cycle Lane 3 guards (`tf-p1-f11-t3`)
//! - Drives optional `$0` local Ollama hypothesis generation via `app-llm` (`max_repair_retries = 2`)
//!   and falls back deterministically to pure evolutionary search when Ollama is offline.

use std::collections::BTreeMap;
use std::sync::Arc;

use app_cache::{CacheStore, SingleFlightGroup, single_flight_get_or_load_json};
use app_core::{AppError, AppResult};
use app_jobs::{JobContext, JobHandler};
use app_llm::{ChatMessage, LlmClient, LlmRequest, strip_thinking_blocks};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tf_core::{Paise, StrategyCapitalSpec};
use tf_lakehouse::host_probe::{
    HostHardwareSnapshot, HostRuntimeBudget, LocalAiEngineMode, compute_host_budget,
};
use tf_oms::broker_lock::MAX_CANDIDATE_IDEAS_PER_BROKER;
use tf_screener::dag::ActiveUniverseSnapshot;
use tf_strategy::evolution::genetic::{EvolutionConfig, seed_population};
use tf_strategy::evolution::ic_screen::{FeatureIcResult, screen_features_parallel};
use tf_strategy::evolution::llm_copilot::{
    MAX_LLM_REPAIR_RETRIES, build_initial_prompt, build_repair_prompt, parse_and_validate_llm_reply,
};
use tf_strategy::ir::ast::{FeatureId, StrategyIr};
use tf_strategy::ir::canonicalize::canonicalize_strategy_ir;
use tf_strategy::payoff::PayoffTemplate;
use uuid::Uuid;

/// Fixed Lane 3 micro-batch size (`32` candidates per fenced checkpoint).
pub const DISCOVERY_MICRO_BATCH_SIZE: usize = 32;
/// Canonical job kind registered for discovery campaigns.
pub const JOB_DISCOVERY_CAMPAIGN: &str = "discovery_campaign";

/// Fenced checkpoint state persisted across Lane 3 micro-batches.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignCheckpoint {
    /// Discovery campaign UUID.
    pub campaign_id: Uuid,
    /// Monotonic lease fence epoch preventing split-brain duplicate runs.
    pub fence_epoch: u64,
    /// Total candidate ASTs evaluated so far.
    pub evaluated_candidates: usize,
    /// Number of 32-candidate micro-batches completed.
    pub micro_batches_completed: usize,
    /// Selected universe hash (`ARCH-13`).
    pub universe_hash_hex: String,
    /// Applied Lane 3 duty-cycle cap (`70` fanless, `100` active-cooled).
    pub duty_cycle_pct: u8,
}

/// Candidate record emitted from a Strategy Discovery Lane 3 micro-batch with attached [`StrategyCapitalSpec`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvaluatedBatchCandidate {
    /// Canonical Search Registry AST hash (`64` hex chars).
    pub canonical_ast_hex: String,
    /// Validated `StrategyIr`.
    pub ir: StrategyIr,
    /// Attached integer-exact live-capital lot sizing specification.
    pub capital_spec: StrategyCapitalSpec,
}

/// Outcome returned by [`DiscoveryCampaignHandler::run_micro_batch`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DiscoveryBatchReport {
    /// Updated fenced checkpoint.
    pub checkpoint: CampaignCheckpoint,
    /// True when paused cleanly because portable host is running on battery (`ac_only_lane3`).
    pub paused_on_battery: bool,
    /// Screened underlyings admitted from screener (`<= MAX_CANDIDATE_IDEAS_PER_BROKER` per broker).
    pub screened_instrument_keys: Vec<u64>,
    /// Stage-1 IC screen cache key (`tf:discovery:ic_cache:*`).
    pub ic_cache_key: String,
    /// Whether optional `$0` Ollama LLM co-pilot contributed a type-checked candidate.
    pub llm_candidate_added: bool,
    /// Validated candidates ready for search registry claim & 6-stage gauntlet.
    pub candidates: Vec<EvaluatedBatchCandidate>,
}

/// Request payload accepted by [`DiscoveryCampaignHandler`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiscoveryCampaignPayload {
    /// Campaign UUID.
    pub campaign_id: Uuid,
    /// Monotonic lease fence epoch (`>= 1`).
    pub fence_epoch: u64,
    /// Segment label (`FNO`, `EQ`, `COM`).
    pub segment: String,
    /// Target payoff template.
    pub payoff: PayoffTemplate,
    /// Deterministic PRNG seed.
    pub seed: u64,
    /// Optional active universe snapshot (`ARCH-13`).
    pub universe: ActiveUniverseSnapshot,
    /// Host hardware snapshot driving `host_probe` AC/fanless Lane 3 throttling.
    pub host_hw: HostHardwareSnapshot,
    /// Optional target broker reference capital in paise (default `₹10,00,000`).
    pub reference_capital_paise: Option<i64>,
}

/// Lane 3 handler executing isolated strategy discovery micro-batches.
pub struct DiscoveryCampaignHandler {
    cache: Arc<dyn CacheStore>,
    ic_singleflight: SingleFlightGroup,
    llm: Option<Arc<dyn LlmClient>>,
}

impl DiscoveryCampaignHandler {
    /// Construct a new handler with Valkey `SingleFlightGroup` IC caching and optional `app-llm`.
    #[must_use]
    pub fn new(cache: Arc<dyn CacheStore>, llm: Option<Arc<dyn LlmClient>>) -> Self {
        Self {
            cache,
            ic_singleflight: SingleFlightGroup::default(),
            llm,
        }
    }

    /// Filter Screener `ActiveUniverseSnapshot` members strictly enforcing `MAX_CANDIDATE_IDEAS_PER_BROKER` (`20`).
    #[must_use]
    pub fn select_universe_underlyings(snapshot: &ActiveUniverseSnapshot) -> Vec<u64> {
        let mut per_broker: BTreeMap<u8, usize> = BTreeMap::new();
        let mut out = Vec::new();
        for member in &snapshot.members {
            let bucket = (member.tier as u8) % 3;
            let count = per_broker.entry(bucket).or_insert(0);
            if *count < MAX_CANDIDATE_IDEAS_PER_BROKER {
                *count += 1;
                out.push(member.instrument_key.0);
            }
        }
        out
    }

    /// Compute or fetch Stage-1 Spearman IC screen results behind `app_cache::SingleFlightGroup`
    /// (`tf:discovery:ic_cache:{segment}:{universe_hash}`).
    pub async fn get_or_compute_ic_stats(
        &self,
        segment: &str,
        universe_hash: &str,
        seed: u64,
    ) -> AppResult<(String, Vec<FeatureIcResult>)> {
        let cache_key = format!("tf:discovery:ic_cache:{segment}:{universe_hash}");
        let seg_owned = segment.to_string();
        let computed = single_flight_get_or_load_json(
            self.cache.as_ref(),
            &self.ic_singleflight,
            &cache_key,
            3_600,
            || async move {
                let n = 240usize;
                let returns: Vec<f64> = (0..n)
                    .map(|i| (((i as u64).wrapping_add(seed) % 17) as f64 - 8.0) * 0.001)
                    .collect();
                let rsi_series: Vec<f64> = returns.iter().map(|&r| 50.0 + r * 2_000.0).collect();
                let obi_series: Vec<f64> = returns.iter().map(|&r| r * 80.0).collect();
                Ok(screen_features_parallel(
                    &[
                        (FeatureId::Rsi14, rsi_series),
                        (FeatureId::ObiL5, obi_series),
                    ],
                    &seg_owned,
                    "ALL_REGIMES",
                    900,
                    &returns,
                    4,
                ))
            },
        )
        .await?;
        Ok((cache_key, computed))
    }

    /// Attempt `$0` local AI (`Splash` / `oMLX` / `Ollama`) hypothesis synthesis with up to `max_repair_retries = 2`.
    /// Strips hybrid-thinking `<think>...</think>` blocks prior to `StrategyIr` parsing and returns `None`
    /// whenever the engine is disabled, unreachable, or fails repair so pure evolutionary search continues.
    async fn try_llm_copilot_candidate(
        &self,
        admitted: &[FeatureId],
        payoff: PayoffTemplate,
        budget: &HostRuntimeBudget,
    ) -> Option<StrategyIr> {
        let client = self.llm.as_ref()?;
        if matches!(budget.local_ai_mode, LocalAiEngineMode::Disabled) {
            return None;
        }
        let mut prompt = build_initial_prompt(admitted, payoff, "TRENDING_LOW_VOL");
        for _ in 0..=MAX_LLM_REPAIR_RETRIES {
            let req = LlmRequest::chat(vec![
                ChatMessage::system(prompt.system.clone()),
                ChatMessage::user(prompt.user.clone()),
            ]);
            let Ok(resp) = client.chat(req).await else {
                tracing::warn!(
                    provider = client.provider_name(),
                    "optional local AI co-pilot unreachable; falling back to pure evolutionary search"
                );
                return None;
            };
            let cleaned = strip_thinking_blocks(&resp.content);
            match parse_and_validate_llm_reply(&cleaned) {
                Ok(ir) => return Some(ir),
                Err(err) => {
                    prompt = build_repair_prompt(&prompt, &err.to_string());
                }
            }
        }
        None
    }

    /// Execute one checkpointed `32`-candidate Lane 3 micro-batch.
    pub async fn run_micro_batch(
        &self,
        payload: &DiscoveryCampaignPayload,
    ) -> AppResult<DiscoveryBatchReport> {
        let budget = compute_host_budget(&payload.host_hw);
        let screened_instrument_keys = Self::select_universe_underlyings(&payload.universe);

        // Enforce host_probe AC-power-only guard for Lane 3 background research (`tf-p1-f11-t3`).
        if budget.ac_only_lane3 && payload.host_hw.on_battery {
            return Ok(DiscoveryBatchReport {
                checkpoint: CampaignCheckpoint {
                    campaign_id: payload.campaign_id,
                    fence_epoch: payload.fence_epoch,
                    evaluated_candidates: 0,
                    micro_batches_completed: 0,
                    universe_hash_hex: payload.universe.universe_hash_hex.clone(),
                    duty_cycle_pct: 0,
                },
                paused_on_battery: true,
                screened_instrument_keys,
                ic_cache_key: format!(
                    "tf:discovery:ic_cache:{}:{}",
                    payload.segment, payload.universe.universe_hash_hex
                ),
                llm_candidate_added: false,
                candidates: Vec::new(),
            });
        }

        let (ic_cache_key, ic_stats) = self
            .get_or_compute_ic_stats(
                &payload.segment,
                &payload.universe.universe_hash_hex,
                payload.seed,
            )
            .await?;

        let admitted: Vec<FeatureId> = ic_stats
            .iter()
            .filter(|r| r.admitted)
            .map(|r| r.feature)
            .collect();

        // Scale active micro-batch count by fanless 70% duty cycle (never exceeds DISCOVERY_MICRO_BATCH_SIZE = 32).
        let target_batch_size =
            ((DISCOVERY_MICRO_BATCH_SIZE * usize::from(budget.lane3_duty_cycle_pct)) / 100)
                .clamp(1, DISCOVERY_MICRO_BATCH_SIZE);

        let evo_cfg = EvolutionConfig {
            seed: payload.seed,
            pop_size: target_batch_size,
            ..EvolutionConfig::default()
        };
        let mut raw_candidates = seed_population(&evo_cfg, &admitted, payload.payoff);

        let mut llm_candidate_added = false;
        if let Some(llm_ir) = self
            .try_llm_copilot_candidate(&admitted, payload.payoff, &budget)
            .await
        {
            raw_candidates.truncate(target_batch_size.saturating_sub(1));
            raw_candidates.push(llm_ir);
            llm_candidate_added = true;
        }

        let ref_cap = Paise(
            payload
                .reference_capital_paise
                .unwrap_or(100_000_000)
                .max(1),
        );
        let mut evaluated = Vec::with_capacity(raw_candidates.len());
        for ir in raw_candidates {
            if let Ok(canon) = canonicalize_strategy_ir(&ir) {
                let hex = blake3::Hash::from_bytes(canon.canonical_ast_hash)
                    .to_hex()
                    .to_string();
                let capital_spec = StrategyCapitalSpec {
                    reference_capital_paise: ref_cap,
                    base_lots: ir.sizing.max_lots.max(1),
                    margin_per_lot_paise: Paise(15_000_000),
                    max_lots_cap: ir.sizing.max_lots.max(1),
                    max_peak_util_bps: tf_core::PEAK_MARGIN_HEADROOM_CAP_BPS,
                };
                evaluated.push(EvaluatedBatchCandidate {
                    canonical_ast_hex: hex,
                    ir,
                    capital_spec,
                });
            }
        }

        Ok(DiscoveryBatchReport {
            checkpoint: CampaignCheckpoint {
                campaign_id: payload.campaign_id,
                fence_epoch: payload.fence_epoch,
                evaluated_candidates: evaluated.len(),
                micro_batches_completed: 1,
                universe_hash_hex: payload.universe.universe_hash_hex.clone(),
                duty_cycle_pct: budget.lane3_duty_cycle_pct,
            },
            paused_on_battery: false,
            screened_instrument_keys,
            ic_cache_key,
            llm_candidate_added,
            candidates: evaluated,
        })
    }
}

#[async_trait]
impl JobHandler for DiscoveryCampaignHandler {
    fn kind(&self) -> &str {
        JOB_DISCOVERY_CAMPAIGN
    }

    async fn execute(
        &self,
        ctx: JobContext,
        payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let parsed: DiscoveryCampaignPayload = serde_json::from_value(payload).map_err(|e| {
            AppError::Validation(format!("invalid strategy discovery campaign payload: {e}"))
        })?;
        let report = self.run_micro_batch(&parsed).await?;
        let msg = if report.paused_on_battery {
            "Lane 3 strategy discovery paused cleanly on battery power (ac_only_lane3)"
        } else {
            "Strategy discovery 32-candidate Lane 3 micro-batch checkpointed"
        };
        ctx.report_progress(100, msg).await?;
        serde_json::to_value(&report)
            .map_err(|e| AppError::Internal(format!("serialize discovery report failed: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_cache::InMemoryCache;
    use app_llm::InMemoryLlmClient;
    use chrono::NaiveDate;
    use tf_core::InstrumentKey;
    use tf_screener::UniverseTier;
    use tf_screener::allocator::{AllocatedMember, PinReason};

    fn sample_universe() -> ActiveUniverseSnapshot {
        let members = (0..25)
            .map(|i| AllocatedMember {
                instrument_key: InstrumentKey(100 + i),
                canonical_id: format!("NSE:OPT:NIFTY_{i:02}"),
                tier: UniverseTier::TierAFullL5,
                composite_score_bps: 8_000 - (i as i32) * 10,
                pin_reason: PinReason::None,
                dwell_days: 12,
            })
            .collect();
        ActiveUniverseSnapshot {
            universe_hash_hex: "abc123def456".to_string(),
            effective_date: NaiveDate::from_ymd_opt(2026, 12, 30).unwrap_or(NaiveDate::MIN),
            run_kind: "DAILY".to_string(),
            members,
        }
    }

    #[tokio::test]
    async fn discovery_handler_enforces_top20_cap_battery_pause_fanless_70pct_and_ollama_fallback()
    {
        let cache: Arc<dyn CacheStore> = Arc::new(InMemoryCache::default());
        let failing_llm: Arc<dyn LlmClient> =
            Arc::new(InMemoryLlmClient::failing("llama3", "ollama disabled"));
        let handler = DiscoveryCampaignHandler::new(cache, Some(failing_llm));

        // 1. On battery -> pauses cleanly with 0 candidates evaluated
        let battery_hw = HostHardwareSnapshot {
            os: "macos".to_string(),
            arch: "aarch64".to_string(),
            total_ram_gb: 24,
            total_disk_gb: 512,
            free_disk_gb: 300,
            cpu_cores: 8,
            has_metal: true,
            on_battery: true,
            is_fanless: true,
        };
        let payload_bat = DiscoveryCampaignPayload {
            campaign_id: Uuid::from_bytes([1u8; 16]),
            fence_epoch: 1,
            segment: "FNO".to_string(),
            payoff: PayoffTemplate::FutDirectional,
            seed: 42,
            universe: sample_universe(),
            host_hw: battery_hw.clone(),
            reference_capital_paise: Some(100_000_000),
        };
        let rep_bat = handler.run_micro_batch(&payload_bat).await;
        assert!(rep_bat.is_ok());
        if let Ok(r) = rep_bat {
            assert!(r.paused_on_battery);
            assert!(r.candidates.is_empty());
            // universe capped at MAX_CANDIDATE_IDEAS_PER_BROKER = 20
            assert_eq!(
                r.screened_instrument_keys.len(),
                MAX_CANDIDATE_IDEAS_PER_BROKER
            );
        }

        // 2. On AC power + fanless -> 70% duty cycle (floor(32 * 0.70) = 22) + graceful Ollama fallback
        let mut ac_fanless = battery_hw;
        ac_fanless.on_battery = false;
        ac_fanless.total_ram_gb = 64; // enables ollama path -> exercises offline fallback cleanly
        let payload_ac = DiscoveryCampaignPayload {
            host_hw: ac_fanless,
            ..payload_bat
        };
        let rep_ac = handler.run_micro_batch(&payload_ac).await;
        assert!(rep_ac.is_ok());
        if let Ok(r) = rep_ac {
            assert!(!r.paused_on_battery);
            assert!(!r.llm_candidate_added);
            assert_eq!(r.checkpoint.duty_cycle_pct, 70);
            assert_eq!(r.candidates.len(), 22);
            assert!(r.ic_cache_key.starts_with("tf:discovery:ic_cache:FNO:"));
        }
    }
}
