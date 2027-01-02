# RFC-0041: High-Conviction Selectivity Floor & Correlation-Capped Intraday Scaling

- **Original ID:** `RFC-C16-03`
- **Status:** Open (design note & graduation path)
- **Component:** [C16 Constraints](../spec/components/C16_user_constraints_policy_engine.md) · [SUB-C03-C16-PREMKT](../spec/subspecs/C03_C16_premarket_risk_mis_short_margins_and_top20_allocator_spec.md)
- **Owning Spec Section:** [`RFC-C16-03` — High-Conviction Selectivity Floor & Correlation-Capped Intraday Scaling](../spec/components/C16_user_constraints_policy_engine.md#rfc-c16-03--high-conviction-selectivity-floor--correlation-capped-intraday-scaling)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Formalize high-conviction selectivity (`min_conviction_bps` default `7_500`, configurable `[7_000..9_500]`) preferring `0–3` surgical trades over high-churn marginal entries, combined with rolling `20`-day `5m` return pairwise correlation capping (`<= 0.65`) across simultaneous broker allocations. Verify continuously via `broker_conviction_rankings` audits and C20 Chaos Drills `D19`/`D20`.
