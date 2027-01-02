# ADR-0072: Top-20 Ranked Conviction Ideas Per Broker, Capital-Allocated in Decreasing Conviction Order

- **Original ID:** `ADR-C16-05`
- **Status:** Accepted
- **Component:** [C16 Constraints](../spec/components/C16_user_constraints_policy_engine.md) · [SUB-C03-C16-PREMKT](../spec/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md)
- **Owning Spec Section:** [`ADR-C16-05` — Top-20 Ranked Conviction Ideas Per Broker, Capital-Allocated in Decreasing Conviction Order with Live Regime & Structure Weighting](../spec/components/C16_user_constraints_policy_engine.md#adr-c16-05--top-20-ranked-conviction-ideas-per-broker-capital-allocated-in-decreasing-conviction-order-with-live-regime--structure-weighting)
- **Registry:** [Master ADR & RFC Registry](ADR_RFC_INDEX.md)

## Decision Record

- **Context:** A hard `1`-symbol lock per broker discards uncorrelated `>= 75%` high-conviction intraday setups during strong trend/dispersion regimes while creating idle capital drag once the first trade settles into low risk.
- **Decision:** Replace `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` with **`MAX_CANDIDATE_IDEAS_PER_BROKER = 20`** (`broker_conviction_rankings`, `RACE-26`, `m0024`) over pure intraday `MIS` (`IntradayMisOrder`, `ARCH-14`). Score every eligible idea per broker via `conviction_bps = f(strategy_edge, ml_prob, live_regime_compatibility, live_market_structure_alignment, post_budget2026_net_expectancy)` and enforce a strict **`min_conviction_bps = 7_500` (`75%`)** floor. Allocate sequentially inside single-threaded `C09::step()` in strict decreasing `conviction_bps` order respecting `08:45 IST` `premarket_broker_risk_plans` (`RACE-25`: `allocatable_margin`, `daily_max_loss` headroom, `per_trade_risk_budget`), pairwise correlation cap (`<= 0.65`), and unified broker/SEBI rate-limit budgets.
- **Alternatives Considered:** Static equal-weight splitting across 20 signals (rejected: dilutes Rank-1 alpha into mediocre Rank-18 trades) or keeping `MAX_ACTIVE_UNDERLYINGS_PER_BROKER = 1` (rejected: misses uncorrelated high-conviction setups).
- **Consequences:** Concentrates capital into highest-conviction post-Budget-2026 setups while preserving diversification (`<= 0.65` corr) and zero race double-spends (`RACE-26`). Full specification in [SUB-C03-C16-PREMARKET-MIS-TOP20](../spec/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md).
