# RFC-0016: Underserved Regime Discovery Feedback Signal to C17 AutoFactory

- **Original ID:** `RFC-C06-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C06 Regime](../spec/components/C06_market_regime_engine.md)
- **Owning Spec Section:** [`RFC-C06-01` — Underserved Regime Discovery Feedback Signal to C17 AutoFactory](../spec/components/C06_market_regime_engine.md#rfc-c06-01--underserved-regime-discovery-feedback-signal-to-c17-autofactory)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Proposal:** Publish a weekly `UnderservedRegimeReport` exporting exact `(underlying, regime_id, regime_freq, active_strategy_coverage, max_active_affinity_lcb, diversification_weight)` tuples directly into [C17 AutoFactory Stage 1](../spec/components/C17_autonomous_alpha_loop.md), which computes the exact canonical `gap_score = regime_freq * (1.0 - active_strategy_coverage) * diversification_weight * capacity_fit` (skipping regimes with `regime_freq < 0.05`) to target C04 discovery campaigns where portfolio coverage is weakest.
