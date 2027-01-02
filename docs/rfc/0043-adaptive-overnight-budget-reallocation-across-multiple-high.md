# RFC-0043: Adaptive Overnight Budget Reallocation Across Multiple High-Value Gaps

- **Original ID:** `RFC-C17-02`
- **Status:** Open (design note & graduation path)
- **Component:** [C17 AutoFactory](../spec/components/C17_autonomous_alpha_loop.md)
- **Owning Spec Section:** [`RFC-C17-02` — Adaptive Overnight Budget Reallocation Across Multiple High-Value Gaps](../spec/components/C17_autonomous_alpha_loop.md#rfc-c17-02--adaptive-overnight-budget-reallocation-across-multiple-high-value-gaps)
- **Registry:** [Master ADR & RFC Registry](../adr/ADR_RFC_INDEX.md)

## Proposal Record

- **Problem:** Splitting `max_trials_per_night = 5_000` equally across 3 objectives wastes budget if Objective 1 proves completely barren (`0%` coarse pass rate after `500` trials) while Objective 2 shows strong IC candidates.
- **Proposal:** Introduce a bounded multi-armed bandit reallocation rule at `25%` and `50%` nightly budget checkpoints that shifts up to `50%` of remaining trials toward objectives with non-zero Stage 3→4 conversion while guaranteeing every selected objective receives a minimum exploration floor of `500` trials.
