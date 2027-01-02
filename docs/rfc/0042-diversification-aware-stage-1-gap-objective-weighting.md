# RFC-0042: Diversification-Aware Stage 1 Gap Objective Weighting

- **Original ID:** `RFC-C17-01`
- **Status:** Open (design note & graduation path)
- **Component:** [C17 AutoFactory](../spec/components/C17_autonomous_alpha_loop.md)
- **Owning Spec Section:** [`RFC-C17-01` — Diversification-Aware Stage 1 Gap Objective Weighting](../spec/components/C17_autonomous_alpha_loop.md#rfc-c17-01--diversification-aware-stage-1-gap-objective-weighting)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** Ranking Stage 1 gaps purely by regime frequency can cause AutoFactory to propose ten slight variations of NIFTY trend-following instead of building an uncorrelated multi-regime book (e.g., NIFTY mean-reversion + MCX crude momentum + negative-GEX gamma scalp).
- **Proposal:** Weight every Stage 1 cell by `diversification_weight = 1.0 - max_abs_corr_with_live_portfolio` (and extend to include active Stage 6 shadow slots in the correlation matrix so two near-duplicate candidates never crowd the same night).
